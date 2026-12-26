//! Nhóm tứ giác và camera (`Primitive::Quads`, ADR 0023) trên adapter thật: ảnh so với tham chiếu CPU, thứ tự vẽ, clip, byte
//! tải lên, damage và đường vẽ lại một phần, ngân sách, tay cầm chết, mất device.

use super::*;
use crate::display_list::{ClipGroup, ClipShape, RectPrimitive, TextPrimitive, ViewportPrimitive};
use crate::geometry::{Point, Rect};
use crate::gpu::damage_tests::FONT;
use crate::gpu::frame_fault::{FrameFault, Stage, arm, disarm};
use crate::graphics::quads::{Camera2d, Quad, QuadEdges, QuadGroupHandle, QuadGroupPrimitive};
use crate::graphics::texture::{linear_to_srgb, srgb_to_linear};
use crate::profile::RenderPath;
use crate::text::TextStyle;

mod edges;
mod look;
mod seamless;

const SIZE: Size = Size::new(96.0, 64.0);
const RED: Color = Color::rgb(1.0, 0.0, 0.0);
const BLUE: Color = Color::rgb(0.0, 0.0, 1.0);

fn renderer_with(retained: bool, msaa: Msaa) -> Option<OffscreenRenderer> {
    let config = OffscreenConfig::new()
        .with_prefer_software(true)
        .with_profile_level(ProfileLevel::Counters)
        .with_retained_target(retained)
        .with_msaa(msaa);
    match OffscreenRenderer::new(config) {
        Ok(renderer) => Some(renderer),
        Err(e @ Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
            eprintln!("SKIPPED: {e}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

fn renderer() -> Option<OffscreenRenderer> {
    renderer_with(false, Msaa::Off)
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

fn full() -> Rect {
    Rect::new(Point::new(0.0, 0.0), SIZE)
}

fn list_of(quads: QuadGroupPrimitive) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_quads(quads);
    list
}

fn draw(r: &mut OffscreenRenderer, list: &DisplayList) -> Image {
    r.render(list, SIZE, 1.0, Color::WHITE, None)
        .expect("render")
}

/// Bộ đếm `(quad_groups_skipped, over_budget)`.
fn skipped(r: &OffscreenRenderer) -> (u64, u64) {
    let d = r.resource_stats().diagnostics;
    (d.quad_groups_skipped, d.over_budget)
}

/// Lưới lô đất xoay, màu và độ đục khác nhau, quanh `origin`.
fn lots(columns: usize, rows: usize, origin: [f64; 2]) -> Vec<Quad> {
    (0..columns * rows)
        .map(|i| {
            let (x, y) = ((i % columns) as f64, (i / columns) as f64);
            let shade = |k: usize| (i * k % 11) as f32 / 10.0;
            let alpha = if i % 3 == 0 { 0.6 } else { 1.0 };
            let color = Color::new(shade(3), shade(5), shade(7), alpha);
            let center = [origin[0] + x * 12.0, origin[1] + y * 9.0];
            Quad::new(center, [10.0, 7.0], color).with_rotation(i as f32 * 0.37)
        })
        .collect()
}

/// Diện tích phần của đa giác lồi `corners` nằm trong ô 1 px có tâm `p`: cắt lần lượt theo bốn cạnh của ô, rồi công thức dây giày.
fn area_in_pixel(corners: &[[f64; 2]; 4], p: [f64; 2]) -> f64 {
    let mut shape: Vec<[f64; 2]> = corners.iter().map(|c| [c[0] - p[0], c[1] - p[1]]).collect();
    for (axis, sign) in [(0, 1.0), (0, -1.0), (1, 1.0), (1, -1.0)] {
        // Dương: ở phía trong của cạnh này.
        let inside = |v: [f64; 2]| 0.5 - sign * v[axis];
        let mut kept = Vec::new();
        for (i, &b) in shape.iter().enumerate() {
            let a = shape[(i + shape.len() - 1) % shape.len()];
            let (da, db) = (inside(a), inside(b));
            if (da > 0.0) != (db > 0.0) {
                let t = da / (da - db);
                kept.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
            }
            if db > 0.0 {
                kept.push(b);
            }
        }
        shape = kept;
    }
    let next = shape.iter().cycle().skip(1);
    let twice: f64 = shape
        .iter()
        .zip(next)
        .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
        .sum();
    twice.abs() / 2.0
}

/// Tuỳ chọn của lệnh vẽ trong ảnh tham chiếu; mặc định là tắt hết.
#[derive(Debug, Clone, Copy, Default)]
struct Look {
    /// Cỡ nhỏ nhất (dp).
    min_size: f64,
    /// Bề rộng (dp) và màu viền.
    outline: Option<(f64, Color)>,
    seamless: bool,
    /// Cạnh có viền của tứ giác thứ `i`; `None`: đủ bốn cạnh.
    edges: Option<fn(usize) -> QuadEdges>,
}

/// Ảnh tham chiếu của `quads` trên nền `clear` đục: độ phủ là diện tích của tứ giác trong ô pixel, trộn tuyến tính, `f64`.
fn reference(quads: &[Quad], view: Rect, camera: &Camera2d, scale: f32, clear: Color) -> Image {
    reference_with(quads, view, camera, scale, clear, Look::default())
}

/// Tứ giác đã đặt lên ảnh tham chiếu, tính bằng px.
struct Placed {
    at: [f64; 2],
    half: [f64; 2],
    /// `(sin, cos)` của góc trên màn.
    turn: (f64, f64),
    color: [f64; 3],
    alpha: f64,
    /// Có viền không, theo trục: phía âm rồi phía dương.
    bordered: [[bool; 2]; 2],
}

impl Placed {
    /// Diện tích trong ô pixel tâm `p` của cả hình.
    fn area(&self, p: [f64; 2]) -> f64 {
        self.area_between(p, self.half.map(|h| [-h, h]))
    }

    /// Diện tích trong ô pixel tâm `p` của hình chữ nhật có hai mép trên mỗi trục cục bộ là `sides`.
    fn area_between(&self, p: [f64; 2], sides: [[f64; 2]; 2]) -> f64 {
        if sides.iter().any(|[low, high]| low >= high) {
            return 0.0;
        }
        let (sin, cos) = self.turn;
        let corners = [[0, 0], [1, 0], [1, 1], [0, 1]].map(|c: [usize; 2]| {
            let v = [sides[0][c[0]], sides[1][c[1]]];
            [
                self.at[0] + v[0] * cos - v[1] * sin,
                self.at[1] + v[0] * sin + v[1] * cos,
            ]
        });
        area_in_pixel(&corners, p)
    }

    /// Vị trí của `p` theo hai trục của hình.
    fn local(&self, p: [f64; 2]) -> [f64; 2] {
        let (sin, cos) = self.turn;
        let d = [p[0] - self.at[0], p[1] - self.at[1]];
        [d[0] * cos + d[1] * sin, d[1] * cos - d[0] * sin]
    }

    /// Độ phủ không khe theo từng trục ở pixel tâm `p` (ADR 0023 mục 6): 1 tới 1/16 px ngoài cạnh, rồi giảm thẳng về 0.
    fn closed_cover(&self, p: [f64; 2]) -> [f64; 2] {
        let local = self.local(p);
        [0, 1].map(|axis: usize| {
            let side = 2.0 * self.half[axis];
            let band = 1.0 - 0.5 * (side - 1.0).clamp(0.0, 1.0);
            let past = local[axis].abs() - self.half[axis] - 1.0 / 16.0;
            1.0 - (past / band).clamp(0.0, 1.0)
        })
    }

    /// Độ phủ của cả hình và của phần ruột trong viền rộng `width` px, ở pixel tâm `p` (ADR 0023 mục 7 và 8).
    fn covers(&self, p: [f64; 2], width: f64, seamless: bool) -> (f64, f64) {
        // Ruột: lùi vào ở cạnh có viền, giữ nguyên ở cạnh không viền.
        let core = [0, 1].map(|axis: usize| {
            let inset = self.bordered[axis].map(|on| if on { width } else { 0.0 });
            [inset[0] - self.half[axis], self.half[axis] - inset[1]]
        });
        if !(seamless && self.alpha >= 1.0 && self.half[0] * self.half[1] > 0.0) {
            return (self.area(p), self.area_between(p, core));
        }
        let along = self.closed_cover(p);
        let local = self.local(p);
        if core.iter().any(|[low, high]| low >= high) {
            return (along[0] * along[1], 0.0);
        }
        // Qua cạnh không viền, hình coi như kéo dài mãi; dải mờ của cạnh đó làm nhạt cả ruột lẫn viền.
        let endless = [0, 1].map(|axis: usize| {
            let [low, high] = self.bordered[axis];
            let [from, to] = core[axis];
            [if low { from } else { -1e3 }, if high { to } else { 1e3 }]
        });
        let (mut edge, mut open) = (1.0, 1.0);
        for axis in 0..2 {
            if self.bordered[axis][usize::from(local[axis] > 0.0)] {
                edge *= along[axis];
            } else {
                open *= along[axis];
            }
        }
        (edge * open, self.area_between(p, endless).min(edge) * open)
    }
}

/// Như [`reference`], với các tuỳ chọn `look` (ADR 0023 mục 6, 7 và 8).
fn reference_with(
    quads: &[Quad],
    view: Rect,
    camera: &Camera2d,
    scale: f32,
    clear: Color,
    look: Look,
) -> Image {
    let s = f64::from(scale);
    let (width, height) = ((SIZE.width * scale) as u32, (SIZE.height * scale) as u32);
    let linear =
        |c: Color| [c.r, c.g, c.b].map(|v| srgb_to_linear((f64::from(v) * 255.0).round() / 255.0));
    let mut rgba = Vec::new();
    let placed: Vec<_> = quads
        .iter()
        .enumerate()
        .map(|(i, quad)| {
            // Vị trí tính lại từ định nghĩa, `f64`, không qua `to_screen` (nó trả `f32`).
            let (sin, cos) = f64::from(camera.rotation).sin_cos();
            let d = [0, 1].map(|a| quad.center[a] - camera.center[a]);
            let middle = [
                f64::from(view.origin.x) + f64::from(view.size.width) / 2.0,
                f64::from(view.origin.y) + f64::from(view.size.height) / 2.0,
            ];
            let at = [
                (middle[0] + camera.zoom * (d[0] * cos - d[1] * sin)) * s,
                (middle[1] + camera.zoom * (d[0] * sin + d[1] * cos)) * s,
            ];
            let turn = f64::from(quad.rotation) + f64::from(camera.rotation);
            let hidden = quad.size.contains(&0.0);
            let half = quad.size.map(|v| {
                let side = f64::from(v) * camera.zoom;
                let least = if hidden { 0.0 } else { look.min_size };
                side.max(least) / 2.0 * s
            });
            let alpha = (f64::from(quad.color.a) * 255.0).round() / 255.0;
            let edges = look.edges.map_or(QuadEdges::ALL, |edges| edges(i));
            let bordered = [
                [QuadEdges::LEFT, QuadEdges::RIGHT],
                [QuadEdges::TOP, QuadEdges::BOTTOM],
            ];
            Placed {
                at,
                half,
                turn: turn.sin_cos(),
                color: linear(quad.color),
                alpha,
                bordered: bordered.map(|pair| pair.map(|edge| edges.contains(edge))),
            }
        })
        .collect();
    for y in 0..height {
        for x in 0..width {
            let p = [f64::from(x) + 0.5, f64::from(y) + 0.5];
            let mut pixel = linear(clear);
            for quad in &placed {
                let far = quad.half[0] + quad.half[1] + 3.0;
                if (0..2).any(|axis| (p[axis] - quad.at[axis]).abs() > far) {
                    continue;
                }
                let (width, ink) = look.outline.unwrap_or((0.0, Color::BLACK));
                let ink_alpha = (f64::from(ink.a) * 255.0).round() / 255.0;
                let (cover, core) = quad.covers(p, width * s, look.seamless);
                let core = if look.outline.is_some() {
                    core.min(cover)
                } else {
                    cover
                };
                let ink = linear(ink);
                for (channel, out) in pixel.iter_mut().enumerate() {
                    let fill = quad.color[channel];
                    // Viền phủ lên màu hình; alpha của hình giữ nguyên.
                    let edge = fill + (ink[channel] - fill) * ink_alpha;
                    let own = fill * core + edge * (cover - core);
                    *out = *out * (1.0 - cover * quad.alpha) + own * quad.alpha;
                }
            }
            rgba.extend(pixel.map(|c| (linear_to_srgb(c) * 255.0).round() as u8));
            rgba.push(255);
        }
    }
    Image {
        width,
        height,
        rgba,
    }
}

/// Camera dịch, phóng, xoay, tỷ lệ màn hình, toạ độ bản đồ lớn và tứ giác nhỏ hơn 1 px: ảnh khớp tham chiếu, ở 1 và 4 mẫu.
#[test]
fn quad_pixels_match_the_cpu_reference() {
    for (msaa, samples) in [(Msaa::Off, 1), (Msaa::X4, 4)] {
        let Some(r) = renderer_with(false, msaa) else {
            return;
        };
        check_pixels(r, samples);
    }
}

fn check_pixels(mut r: OffscreenRenderer, samples: u32) {
    let far = [1_200_345.5, 602_100.25];
    for (origin, camera, scale) in [
        ([0.0, 0.0], Camera2d::new([30.0, 20.0], 1.0), 1.0),
        ([0.0, 0.0], Camera2d::new([41.3, 17.7], 2.6), 1.5),
        (
            [0.0, 0.0],
            Camera2d::new([30.0, 20.0], 1.4).with_rotation(0.7),
            1.0,
        ),
        ([0.0, 0.0], Camera2d::new([30.0, 20.0], 0.08), 2.0),
        (
            far,
            Camera2d::new([far[0] + 30.013, far[1] + 20.007], 5.0),
            1.0,
        ),
    ] {
        let quads = lots(7, 6, origin);
        let group = r.create_quads(&quads).expect("create");
        let list = list_of(QuadGroupPrimitive::new(group, full(), camera));
        let image = r
            .render(&list, SIZE, scale, Color::WHITE, None)
            .expect("render");
        let expected = reference(&quads, full(), &camera, scale, Color::WHITE);
        let diff = image.max_channel_diff(&expected);
        assert!(
            diff.is_some_and(|d| d <= 2),
            "{camera:?} x{scale}, {samples} mẫu: {diff:?}"
        );
        assert_eq!(r.gpu.drawn_samples, [samples]);
        let blank = Color::WHITE;
        assert_ne!(
            expected.max_channel_diff(&reference(&[], full(), &camera, scale, blank)),
            Some(0),
            "{camera:?}: tham chiếu phải có hình"
        );
        r.destroy_quads(group).expect("destroy");
    }
    // Hình 0,3 × 0,2 px đứng rời nhau: không chồng nhiều lớp, vì mỗi lớp thêm một lần làm tròn 8 bit.
    let mut quads = lots(7, 6, [0.0, 0.0]);
    for quad in &mut quads {
        quad.size = [0.3, 0.2];
    }
    let group = r.create_quads(&quads).expect("create");
    let camera = Camera2d::new([30.3, 20.1], 1.0).with_rotation(0.5);
    let list = list_of(QuadGroupPrimitive::new(group, full(), camera));
    let image = r
        .render(&list, SIZE, 1.0, Color::BLACK, None)
        .expect("render");
    let diff = image.max_channel_diff(&reference(&quads, full(), &camera, 1.0, Color::BLACK));
    assert!(diff.is_some_and(|d| d <= 2), "{samples} mẫu: {diff:?}");
    assert_eq!(skipped(&r), (0, 0));
}

/// Tứ giác có cạnh dưới 1 px không nhấp nháy khi dịch: tổng độ phủ luôn bằng diện tích của nó, ở mọi góc, ở 1 và 4 mẫu.
#[test]
fn small_quads_keep_their_area_when_they_move() {
    for msaa in [Msaa::Off, Msaa::X4] {
        let Some(mut r) = renderer_with(false, msaa) else {
            return;
        };
        for size in [[0.5, 0.5], [0.1, 0.1], [30.0, 0.2], [0.5, 3.0]] {
            for turn in [0.0, 0.3, std::f32::consts::FRAC_PI_4] {
                let quad = Quad::new([0.0, 0.0], size, Color::WHITE).with_rotation(turn);
                let group = r.create_quads(&[quad]).expect("create");
                for shift in [[0.0, 0.0], [0.5, 0.5], [0.5, 0.0], [0.27, 0.61]] {
                    let camera = Camera2d::new(shift, 1.0);
                    let list = list_of(QuadGroupPrimitive::new(group, full(), camera));
                    let image = r
                        .render(&list, SIZE, 1.0, Color::BLACK, None)
                        .expect("render");
                    let light = |code: &[u8]| srgb_to_linear(f64::from(code[0]) / 255.0);
                    let total: f64 = image.rgba.chunks(4).map(light).sum();
                    let area = f64::from(size[0]) * f64::from(size[1]);
                    // Phần cộng thêm: làm tròn 8 bit của vài pixel rất tối.
                    assert!(
                        (total - area).abs() < 0.03 * area + 1e-3,
                        "{msaa:?} {size:?} xoay {turn} dịch {shift:?}: {total} thay vì {area}"
                    );
                }
                r.destroy_quads(group).expect("destroy");
            }
        }
    }
}

/// Hình đặt trước nằm dưới, hình và chữ đặt sau nằm trên; trong nhóm, tứ giác sau đè tứ giác trước.
#[test]
fn quads_keep_the_drawing_order() {
    let Some(mut r) = renderer() else { return };
    let quads = [
        Quad::new([0.0, 0.0], [40.0, 40.0], RED),
        Quad::new([10.0, 0.0], [20.0, 40.0], BLUE),
    ];
    let group = r.create_quads(&quads).expect("create");
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(full(), Color::rgb(0.0, 1.0, 0.0)));
    let camera = Camera2d::new([0.0, 0.0], 1.0);
    list.push_quads(QuadGroupPrimitive::new(group, full(), camera));
    let under = draw(&mut r, &list);
    // Tâm bản đồ ở (48, 32): đỏ từ x = 28, xanh dương từ 48 tới 68.
    assert_eq!(under.pixel(10, 32), [0, 255, 0, 255]);
    assert_eq!(under.pixel(35, 32), [255, 0, 0, 255]);
    assert_eq!(under.pixel(58, 32), [0, 0, 255, 255]);
    list.push_rect(RectPrimitive::new(rect(30.0, 28.0, 8.0, 8.0), Color::BLACK));
    let mut system = TextSystem::with_font_data(FONT.to_vec()).expect("font");
    let style = TextStyle::new(16.0);
    list.push_text(TextPrimitive::new(
        Point::new(50.0, 20.0),
        "M",
        Color::WHITE,
        style,
    ));
    let over = r
        .render(&list, SIZE, 1.0, Color::WHITE, Some(&mut system))
        .expect("render");
    assert_eq!(over.pixel(34, 32), [0, 0, 0, 255]);
    let light = (48..68)
        .flat_map(|x| (12..52).map(move |y| (x, y)))
        .filter(|&(x, y)| over.pixel(x, y)[0] > 200)
        .count();
    assert!(light > 5, "chữ trắng trên tứ giác xanh: {light} pixel");
}

/// Nhóm chỉ vẽ trong `rect` của nó, trong clip cha (cả bo góc), và vẽ được trong viewport.
#[test]
fn quads_stay_inside_their_view_and_clips() {
    let Some(mut r) = renderer() else { return };
    let group = r
        .create_quads(&[Quad::new([0.0, 0.0], [500.0, 500.0], RED)])
        .expect("create");
    let camera = Camera2d::new([0.0, 0.0], 1.0);
    let (red, white) = ([255, 0, 0, 255], [255; 4]);
    let view = QuadGroupPrimitive::new(group, rect(10.0, 10.0, 40.0, 40.0), camera);
    let image = draw(&mut r, &list_of(view));
    assert_eq!(
        [(9, 30), (10, 30), (49, 30), (50, 30)].map(|(x, y)| image.pixel(x, y)),
        [white, red, red, white]
    );
    for msaa in [Msaa::Off, Msaa::X4] {
        let Some(mut r) = renderer_with(false, msaa) else {
            return;
        };
        let group = r
            .create_quads(&[Quad::new([0.0, 0.0], [500.0, 500.0], RED)])
            .expect("create");
        let everything = QuadGroupPrimitive::new(group, full(), camera);
        let shape = ClipShape::rounded_rect(rect(20.0, 10.0, 40.0, 40.0), 16.0);
        let mut list = DisplayList::new();
        list.push_clip(ClipGroup::new(shape, list_of(everything)).expect("clip"));
        let image = draw(&mut r, &list);
        assert_eq!(image.pixel(40, 30), red, "{msaa:?}");
        assert_eq!(image.pixel(21, 11), white, "{msaa:?}: góc bo");
        assert_eq!(image.pixel(70, 30), white, "{msaa:?}");
        let mut list = DisplayList::new();
        list.push_viewport(ViewportPrimitive::new(
            rect(8.0, 8.0, 30.0, 30.0),
            BLUE,
            list_of(QuadGroupPrimitive::new(
                group,
                rect(5.0, 5.0, 10.0, 10.0),
                camera,
            )),
        ));
        let image = draw(&mut r, &list);
        assert_eq!(image.pixel(18, 18), red, "{msaa:?}");
        assert_eq!(image.pixel(30, 30), [0, 0, 255, 255], "{msaa:?}");
    }
}

/// Byte mỗi khung khi chỉ đổi camera không phụ thuộc số tứ giác; cập nhật tải đúng phần đổi.
#[test]
fn camera_moves_upload_the_same_bytes_for_any_group_size() {
    let Some(mut r) = renderer() else { return };
    let mut per_frame = Vec::new();
    for count in [10, 100_000] {
        let before = r.gpu.quad_bytes_uploaded();
        let quads = lots(count / 10, 10, [0.0, 0.0]);
        let group = r.create_quads(&quads).expect("create");
        let created = r.gpu.quad_bytes_uploaded();
        assert_eq!(created - before, 28 * count as u64);
        for step in 0..3 {
            let camera = Camera2d::new([f64::from(step), 5.0], 1.0 + f64::from(step))
                .with_rotation(step as f32);
            draw(
                &mut r,
                &list_of(QuadGroupPrimitive::new(group, full(), camera)),
            );
            let stats = r.last_frame_stats();
            per_frame.push((stats.instance_bytes, stats.batches, stats.buffers_created));
        }
        assert_eq!(r.gpu.quad_bytes_uploaded(), created, "khung không ghi nhóm");
        r.set_quad_colors(group, 4, &[RED, BLUE, RED])
            .expect("colors");
        assert_eq!(r.gpu.quad_bytes_uploaded() - created, 12);
        r.update_quads(group, 8, &quads[8..10]).expect("update");
        assert_eq!(r.gpu.quad_bytes_uploaded() - created, 12 + 56);
        r.destroy_quads(group).expect("destroy");
    }
    assert_eq!(per_frame, [(256, 1, 1); 6]);
}

/// Đổi màu và hình của vài tứ giác cho ảnh như nhóm tạo mới với nội dung đó, qua ranh giới khối ghi.
#[test]
fn updates_draw_like_a_fresh_group() {
    let Some(mut r) = renderer() else { return };
    let mut quads = lots(200, 100, [0.0, 0.0]);
    let camera = Camera2d::new([960.0, 740.0], 1.0);
    let group = r.create_quads(&quads).expect("create");
    let first = 16_380;
    let colors: Vec<Color> = (0..20)
        .map(|i| Color::rgb(i as f32 / 20.0, 1.0, 0.0))
        .collect();
    for (quad, color) in quads[first..].iter_mut().zip(&colors) {
        quad.color = *color;
    }
    r.set_quad_colors(group, first, &colors).expect("colors");
    // Đoạn dài hơn một khối, đổi cả vị trí và góc.
    for quad in &mut quads[100..17_000] {
        quad.center[0] += 3.0;
        quad.rotation += 0.5;
    }
    r.update_quads(group, 100, &quads[100..17_000])
        .expect("update");
    let updated = draw(
        &mut r,
        &list_of(QuadGroupPrimitive::new(group, full(), camera)),
    );
    let fresh = r.create_quads(&quads).expect("create");
    let expected = draw(
        &mut r,
        &list_of(QuadGroupPrimitive::new(fresh, full(), camera)),
    );
    assert_eq!(updated.max_channel_diff(&expected), Some(0));
    let cpu = reference(&quads, full(), &camera, 1.0, Color::WHITE);
    assert!(updated.max_channel_diff(&cpu).is_some_and(|d| d <= 2));
}

/// Danh sách không đổi mà nhóm đổi: chỉ ô của nhóm hỏng, và vẽ lại một phần cho ảnh như vẽ cả khung.
#[test]
fn a_changed_group_damages_only_its_view() {
    let Some(mut r) = renderer_with(true, Msaa::Off) else {
        return;
    };
    let group = r.create_quads(&lots(4, 4, [0.0, 0.0])).expect("create");
    let view = rect(8.0, 8.0, 24.0, 16.0);
    let mut list = list_of(QuadGroupPrimitive::new(
        group,
        view,
        Camera2d::new([12.0, 9.0], 1.0),
    ));
    list.push_rect(RectPrimitive::new(rect(20.0, 4.0, 60.0, 8.0), BLUE));
    for _ in 0..3 {
        draw(&mut r, &list);
    }
    assert_eq!(r.last_damage().px_merged, 0, "không đổi gì");
    type Change = fn(&mut OffscreenRenderer, QuadGroupHandle) -> Result<(), Error>;
    let changes: [(&str, Change); 4] = [
        ("màu", |r, g| r.set_quad_colors(g, 0, &[RED; 16])),
        ("cạnh", |r, g| {
            r.set_quad_edges(g, 2, &[QuadEdges::TOP; 3])
        }),
        ("hình", |r, g| {
            r.update_quads(g, 3, &lots(1, 2, [10.0, 10.0]))
        }),
        ("huỷ", OffscreenRenderer::destroy_quads),
    ];
    for (name, change) in changes {
        change(&mut r, group).expect(name);
        let image = draw(&mut r, &list);
        let damage = r.last_damage();
        assert_eq!(damage.full, None, "{name}");
        assert_eq!(damage.px_merged, 24 * 16, "{name}");
        let path = r.last_frame_stats().render_path;
        assert_eq!(path, Some(RenderPath::RetainedPartial), "{name}");
        r.set_retained_target(false);
        let whole = draw(&mut r, &list);
        assert_eq!(image.max_channel_diff(&whole), Some(0), "{name}");
        r.set_retained_target(true);
        for _ in 0..3 {
            draw(&mut r, &list);
        }
    }
}

/// Tay cầm chết, tay cầm của bộ vẽ khác và camera sai: bỏ lệnh, đếm, khung vẫn vẽ. Ô không nhìn thấy: không đếm.
#[test]
fn groups_that_cannot_be_drawn_are_counted() {
    let (Some(mut r), Some(mut other)) = (renderer(), renderer()) else {
        return;
    };
    let quads = [Quad::new([0.0, 0.0], [10.0, 10.0], RED)];
    let camera = Camera2d::new([0.0, 0.0], 1.0);
    let live = r.create_quads(&quads).expect("create");
    let dead = r.create_quads(&quads).expect("create");
    r.destroy_quads(dead).expect("destroy");
    let foreign = other.create_quads(&quads).expect("create");
    let mut expected = 0;
    for (group, rect, camera, counted) in [
        (dead, full(), camera, 1),
        (foreign, full(), camera, 1),
        (live, full(), Camera2d::new([0.0, 0.0], 0.0), 1),
        (live, full(), Camera2d::new([1e300, 0.0], 1.0), 1),
        (dead, rect(200.0, 0.0, 10.0, 10.0), camera, 0),
        (live, rect(0.0, 0.0, 0.0, 10.0), camera, 0),
        (live, rect(f32::NAN, 0.0, 10.0, 10.0), camera, 0),
    ] {
        let image = draw(
            &mut r,
            &list_of(QuadGroupPrimitive::new(group, rect, camera)),
        );
        expected += counted;
        assert_eq!(skipped(&r), (expected, 0), "{group:?} {rect:?} {camera:?}");
        assert_eq!(image.pixel(48, 32), [255; 4]);
    }
    for group in [dead, foreign] {
        for result in [
            r.update_quads(group, 0, &quads),
            r.set_quad_colors(group, 0, &[RED]),
            r.set_quad_edges(group, 0, &[QuadEdges::TOP]),
            r.set_quad_edges(group, 0, &[]),
            r.destroy_quads(group),
        ] {
            assert!(matches!(result, Err(Error::InvalidHandle(_))), "{result:?}");
        }
    }
}

/// Dữ liệu sai bị từ chối trước khi ghi gì.
#[test]
fn invalid_calls_change_nothing() {
    let Some(mut r) = renderer() else { return };
    let good = Quad::new([0.0, 0.0], [10.0, 10.0], RED);
    let bad = Quad::new([f64::NAN, 0.0], [1.0, 1.0], RED);
    let group = r.create_quads(&[good, good]).expect("create");
    let (held, uploaded) = (
        r.resource_stats().gpu_bytes_held,
        r.gpu.quad_bytes_uploaded(),
    );
    for result in [
        r.create_quads(&[]).map(drop),
        r.create_quads(&[good, bad]).map(drop),
        r.update_quads(group, 0, &[good, bad]),
        r.update_quads(group, 1, &[good, good]),
        r.set_quad_colors(group, 2, &[RED]),
        r.set_quad_colors(group, usize::MAX, &[RED]),
        r.set_quad_edges(group, 2, &[QuadEdges::TOP]),
        r.set_quad_edges(group, 1, &[QuadEdges::ALL; 2]),
        r.set_quad_edges(group, usize::MAX, &[QuadEdges::TOP]),
    ] {
        assert!(matches!(result, Err(Error::InvalidSize(_))), "{result:?}");
    }
    assert_eq!(r.update_quads(group, 2, &[]), Ok(()));
    assert_eq!(r.set_quad_edges(group, 2, &[]), Ok(()));
    assert_eq!(r.resource_stats().gpu_bytes_held, held);
    assert_eq!(r.gpu.quad_bytes_uploaded(), uploaded);
}

/// Byte của nhóm tính vào ngân sách, và byte đã huỷ dùng lại được.
#[test]
fn groups_count_against_the_budget() {
    let Some(mut r) = renderer() else { return };
    let quads = lots(100, 100, [0.0, 0.0]);
    let held = r.resource_stats().gpu_bytes_held;
    let bytes = 28 * quads.len() as u64;
    r.set_budget(ResourceBudget::new(held + bytes, u64::MAX));
    let group = r.create_quads(&quads).expect("vừa khít");
    assert_eq!(r.resource_stats().gpu_bytes_held, held + bytes);
    let second = r.create_quads(&quads);
    assert!(matches!(second, Err(Error::Budget(_))), "{second:?}");
    assert_eq!(r.resource_stats().gpu_bytes_held, held + bytes);
    r.destroy_quads(group).expect("destroy");
    r.create_quads(&quads).expect("lấy lại byte đã huỷ");
    assert_eq!(r.resource_stats().gpu_bytes_held, held + bytes);
}

/// Đích của khung thiếu chỗ thì lấy lại byte của nhóm vừa huỷ.
#[test]
fn a_frame_takes_the_bytes_of_a_destroyed_group() {
    let Some(mut r) = renderer() else { return };
    let empty = DisplayList::new();
    draw(&mut r, &empty);
    let group = r.create_quads(&lots(100, 100, [0.0, 0.0])).expect("create");
    let held = r.resource_stats().gpu_bytes_held;
    // Đích và buffer đọc về cần hơn 100 byte, và ít hơn 280.000 byte của nhóm.
    r.set_budget(ResourceBudget::new(held + 100, u64::MAX));
    let refused = r.render(&empty, SIZE, 1.0, Color::WHITE, None);
    assert!(matches!(refused, Err(Error::Budget(_))), "{refused:?}");
    r.destroy_quads(group).expect("destroy");
    draw(&mut r, &empty);
}

/// Mất device: mọi lời gọi là `DeviceLost`, huỷ vẫn được.
#[test]
fn a_lost_device_ends_the_groups() {
    let Some(mut r) = renderer() else { return };
    let quads = [Quad::new([0.0, 0.0], [10.0, 10.0], RED)];
    let group = r.create_quads(&quads).expect("create");
    r.simulate_device_lost();
    for result in [
        r.create_quads(&quads).map(drop),
        r.update_quads(group, 0, &quads),
        r.set_quad_colors(group, 0, &[RED]),
        r.set_quad_edges(group, 0, &[QuadEdges::TOP]),
    ] {
        assert!(matches!(result, Err(Error::DeviceLost(_))), "{result:?}");
    }
    assert_eq!(r.destroy_quads(group), Ok(()));
}

/// Khung không vẽ nhóm nào (kể cả khi kho có nhóm, hay ô nằm ngoài đích) không tạo pipeline của nhóm.
#[test]
fn frames_without_quads_create_nothing_for_them() {
    let Some(mut r) = renderer() else { return };
    let group = r
        .create_quads(&[Quad::new([0.0, 0.0], [10.0, 10.0], RED)])
        .expect("create");
    let camera = Camera2d::new([0.0, 0.0], 1.0);
    let hidden = rect(500.0, 0.0, 10.0, 10.0);
    let mut list = list_of(QuadGroupPrimitive::new(group, hidden, camera));
    list.push_rect(RectPrimitive::new(rect(1.0, 1.0, 9.0, 9.0), BLUE));
    draw(&mut r, &list);
    assert!(!r.gpu.quad_pipeline_created());
    assert_eq!(r.last_frame_stats().buffers_created, 1);
    draw(
        &mut r,
        &list_of(QuadGroupPrimitive::new(group, full(), camera)),
    );
    assert!(r.gpu.quad_pipeline_created());
}

/// Khung gặp lỗi GPU bỏ pipeline tạo lười của nhóm; nhóm còn nguyên và khung sau vẽ đúng, kể cả trong clip bo góc.
#[test]
fn a_failed_frame_drops_the_pipeline_and_keeps_the_group() {
    let Some(mut r) = renderer() else { return };
    let group = r.create_quads(&lots(4, 3, [0.0, 0.0])).expect("create");
    let mut list = list_of(QuadGroupPrimitive::new(
        group,
        full(),
        Camera2d::new([0.0, 0.0], 1.0),
    ));
    let shape = ClipShape::rounded_rect(rect(8.0, 8.0, 60.0, 40.0), 10.0);
    list.push_clip(ClipGroup::new(shape, list.clone()).expect("clip"));
    let good = draw(&mut r, &list);
    arm(
        Stage::Submit,
        FrameFault::Validation,
        r.gpu.textures.health(),
    );
    let failed = r
        .render(&list, SIZE, 1.0, Color::WHITE, None)
        .map(|_| "một ảnh");
    assert!(!disarm(), "khung phải gặp lỗi tiêm");
    assert!(matches!(failed, Err(Error::Device(_))), "{failed:?}");
    assert!(!r.gpu.quad_pipeline_created());
    assert_eq!(draw(&mut r, &list).max_channel_diff(&good), Some(0));
}
