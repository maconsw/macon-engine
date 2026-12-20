//! Gradient của hình chữ nhật trên adapter thật (WP-GRAD): ảnh GPU so với golden CPU 8 ô ở 4 scale, các ca
//! thêm (tham chiếu tính tại chỗ bằng `sample`), phương án lùi (trần stop của khung, ngân sách) và bộ đếm
//! bộ nhớ của buffer paint. Module con của `tests/offscreen.rs` (tệp đã có trong danh sách test GPU của CI).
//!
//! Tham chiếu CPU (`reference`) dựng lại đúng phép ghép của `paint_rect.wgsl`: SDF bo góc và độ phủ như
//! `rect.wgsl`, màu gradient lấy từ `LinearGradient::sample`/`RadialGradient::sample` tại tâm pixel, viền
//! trộn với gradient ở premultiplied, rồi hợp lên nền trong Linear RGB và mã hoá sRGB 8 bit như golden CPU
//! (`src/graphics/golden_cpu.rs`).
//!
//! Cùng tham chiếu đó kiểm cả đường màu đặc (`rect.wgsl`) với toạ độ phân số ở `Msaa::Off` và `Msaa::X4` (issue #131,
//! `fractional_solid_rects_cover_from_the_pixel_centre`, `fractional_solid_rects_cover_alike_far_from_the_origin`,
//! `fractional_solid_rects_draw_the_same_at_off_and_x4`).

use macon_engine::display_list::{DisplayList, RectPrimitive, ViewportPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::graphics::gradient::{
    GradientStop, LinearGradient, Paint, RadialGradient, Spread,
};
use macon_engine::graphics::msaa::Msaa;
use macon_engine::offscreen::{Image, OffscreenConfig, OffscreenRenderer};
use macon_engine::profile::ProfileLevel;
use macon_engine::{Error, ResourceBudget};

use super::BACKGROUND;
use crate::common::golden::{self, golden_path, read_png};
use crate::common::{self, renderer};

/// Ngẫu nhiên GPU 2.000 ca (WP-GRAD 4.3): dùng tham chiếu CPU của module này.
#[path = "paint_random.rs"]
mod random;

const SCALES: [(f32, &str); 4] = [(1.0, "1x"), (1.25, "1_25x"), (1.5, "1_5x"), (2.0, "2x")];
/// Dung sai golden (như golden hiện có): 3/255 mỗi kênh, 0 pixel ngoài dung sai.
const TOLERANCE: u8 = 3;
const CELL_W: f32 = 40.0;
const CELL_H: f32 = 24.0;
const COLS: usize = 4;
const ROWS: usize = 2;
const GRID: Size = Size::new(CELL_W * COLS as f32, CELL_H * ROWS as f32);
const RED: Color = Color::rgb(1.0, 0.0, 0.0);
const GREEN: Color = Color::rgb(0.0, 1.0, 0.0);
const BLUE: Color = Color::rgb(0.0, 0.0, 1.0);
const TRANSPARENT: Color = Color::new(0.0, 0.0, 0.0, 0.0);

fn pt(x: f32, y: f32) -> Point {
    Point::new(x, y)
}

fn stop(offset: f32, color: Color) -> GradientStop {
    GradientStop::new(offset, color)
}

fn linear(from: Point, to: Point, stops: Vec<GradientStop>, spread: Spread) -> Paint {
    Paint::Linear(LinearGradient::new(from, to, stops, spread).expect("linear gradient"))
}

fn radial(center: Point, radius: f32, stops: Vec<GradientStop>, spread: Spread) -> Paint {
    Paint::Radial(RadialGradient::new(center, radius, stops, spread).expect("radial gradient"))
}

/// Tám ô của golden CPU, toạ độ cục bộ của ô (dp). Bản sao NGUYÊN VĂN của `gradient_cells` trong
/// `src/graphics/golden_cpu.rs` (mô-đun chỉ-test của crate, không gọi được từ đây): đổi một bên phải đổi
/// bên kia, nếu không test này so với golden của cảnh khác và đỏ.
fn golden_cells() -> Vec<Paint> {
    let transparent_red = Color::new(1.0, 0.0, 0.0, 0.0);
    vec![
        linear(
            pt(8.0, 0.0),
            pt(32.0, 0.0),
            vec![stop(0.0, RED), stop(1.0, BLUE)],
            Spread::Clamp,
        ),
        linear(
            pt(4.0, 0.0),
            pt(36.0, 0.0),
            vec![stop(0.0, transparent_red), stop(1.0, BLUE)],
            Spread::Clamp,
        ),
        linear(
            pt(0.0, 0.0),
            pt(40.0, 0.0),
            vec![
                stop(0.0, RED),
                stop(0.4, RED),
                stop(0.4, GREEN),
                stop(0.7, GREEN),
                stop(0.7, BLUE),
                stop(1.0, BLUE),
            ],
            Spread::Clamp,
        ),
        linear(
            pt(0.0, 0.0),
            pt(14.0, 8.0),
            vec![stop(0.0, Color::BLACK), stop(1.0, Color::WHITE)],
            Spread::Repeat,
        ),
        linear(
            pt(10.0, 0.0),
            pt(20.0, 0.0),
            vec![
                stop(0.0, Color::rgb(1.0, 1.0, 0.0)),
                stop(1.0, Color::rgb(1.0, 0.0, 1.0)),
            ],
            Spread::Reflect,
        ),
        radial(
            pt(20.0, 12.0),
            14.0,
            vec![stop(0.0, Color::WHITE), stop(1.0, Color::BLACK)],
            Spread::Clamp,
        ),
        radial(
            pt(20.0, 12.0),
            6.0,
            vec![stop(0.0, RED), stop(1.0, Color::rgb(1.0, 1.0, 0.0))],
            Spread::Repeat,
        ),
        radial(
            pt(20.0, 12.0),
            8.0,
            vec![
                stop(0.0, BLUE),
                stop(0.5, Color::new(0.0, 1.0, 1.0, 0.5)),
                stop(1.0, Color::new(0.0, 1.0, 1.0, 0.0)),
            ],
            Spread::Reflect,
        ),
    ]
}

/// `paint` dời theo `by` (toạ độ gradient là tuyệt đối, cùng hệ với hình).
fn translated(paint: &Paint, by: Point) -> Paint {
    let add = |p: Point| pt(p.x + by.x, p.y + by.y);
    match paint {
        Paint::Linear(g) => linear(add(g.start()), add(g.end()), g.stops().to_vec(), g.spread()),
        Paint::Radial(g) => radial(add(g.center()), g.radius(), g.stops().to_vec(), g.spread()),
        other => other.clone(),
    }
}

/// Màu stop đầu (màu lùi đại diện của gradient).
fn first_color(paint: &Paint) -> Color {
    match paint {
        Paint::Linear(g) => g.stops()[0].color,
        Paint::Radial(g) => g.stops()[0].color,
        Paint::Solid(c) => *c,
        _ => Color::BLACK,
    }
}

fn cell_rect(index: usize) -> Rect {
    Rect::new(
        pt(
            (index % COLS) as f32 * CELL_W,
            (index / COLS) as f32 * CELL_H,
        ),
        Size::new(CELL_W, CELL_H),
    )
}

/// Mỗi ô một hình đúng bằng ô, gradient (cục bộ của ô) dời theo gốc ô.
fn cell_shapes(cells: &[Paint]) -> Vec<RectPrimitive> {
    cells
        .iter()
        .enumerate()
        .map(|(i, paint)| {
            let rect = cell_rect(i);
            RectPrimitive::new(rect, first_color(paint)).with_paint(translated(paint, rect.origin))
        })
        .collect()
}

fn list_of(shapes: &[RectPrimitive]) -> DisplayList {
    let mut list = DisplayList::new();
    for shape in shapes {
        list.push_rect(shape.clone());
    }
    list
}

/// Cùng các hình nhưng bỏ gradient (tô `fill`): ảnh mong đợi của phương án lùi.
fn without_paint(shapes: &[RectPrimitive]) -> Vec<RectPrimitive> {
    shapes
        .iter()
        .map(|s| {
            let mut s = s.clone();
            s.paint = None;
            s
        })
        .collect()
}

// ---------------------------------------------------------------- tham chiếu CPU

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb8(l: f32) -> u8 {
    let l = l.clamp(0.0, 1.0);
    let s = if l <= 0.003_130_8 {
        l * 12.92
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round() as u8
}

/// Màu sRGB alpha thẳng → Linear RGB premultiplied, không kẹp (như `instance::linear_rgba` rồi nhân alpha
/// trong shader).
fn premultiplied(c: Color) -> [f32; 4] {
    let a = c.a;
    [
        srgb_to_linear(c.r) * a,
        srgb_to_linear(c.g) * a,
        srgb_to_linear(c.b) * a,
        a,
    ]
}

/// `rounded_box_distance` của `rect.wgsl`.
fn rounded_box_distance(p: [f32; 2], half: [f32; 2], radius: f32) -> f32 {
    let q = [p[0].abs() - half[0] + radius, p[1].abs() - half[1] + radius];
    let outside = (q[0].max(0.0).powi(2) + q[1].max(0.0).powi(2)).sqrt();
    outside + q[0].max(q[1]).min(0.0) - radius
}

/// Màu premultiplied của `shape` tại tâm pixel `px` (pixel vật lý), như `fs_paint`.
fn shape_color(shape: &RectPrimitive, scale: f32, px: [f32; 2]) -> [f32; 4] {
    let (x, y) = (shape.rect.origin.x * scale, shape.rect.origin.y * scale);
    let (w, h) = (
        shape.rect.size.width * scale,
        shape.rect.size.height * scale,
    );
    let local = [px[0] - (x + w * 0.5), px[1] - (y + h * 0.5)];
    let outer = rounded_box_distance(
        local,
        [w * 0.5, h * 0.5],
        shape.effective_corner_radius() * scale,
    );
    let outer_cover = (0.5 - outer).clamp(0.0, 1.0);
    let dp = pt(px[0] / scale, px[1] / scale);
    let mut color = match shape.paint.as_deref() {
        Some(Paint::Linear(g)) => g.sample(dp),
        Some(Paint::Radial(g)) => g.sample(dp),
        _ => premultiplied(shape.fill),
    };
    if let Some(border) = shape.border {
        let inner = (0.5 - (outer + shape.effective_border_width() * scale)).clamp(0.0, 1.0);
        let b = premultiplied(border.color);
        color = std::array::from_fn(|i| b[i] * (1.0 - inner) + color[i] * inner);
    }
    color.map(|c| c * outer_cover)
}

/// Ảnh tham chiếu của `shapes` (vẽ theo thứ tự, trộn premultiplied) trên nền `clear`, mã hoá như đích
/// `Rgba8UnormSrgb`: byte RGB là `enc(Linear premultiplied)`, byte A là alpha (CHƯA đổi sang alpha thẳng).
fn reference(shapes: &[RectPrimitive], size: Size, scale: f32, clear: Color) -> Image {
    let width = (size.width * scale).ceil() as u32;
    let height = (size.height * scale).ceil() as u32;
    let background = premultiplied(clear);
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let px = [x as f32 + 0.5, y as f32 + 0.5];
            let mut dst = background;
            for shape in shapes {
                let c = shape_color(shape, scale, px);
                dst = std::array::from_fn(|i| c[i] + dst[i] * (1.0 - c[3]));
            }
            rgba.extend_from_slice(&[
                linear_to_srgb8(dst[0]),
                linear_to_srgb8(dst[1]),
                linear_to_srgb8(dst[2]),
                (dst[3].clamp(0.0, 1.0) * 255.0).round() as u8,
            ]);
        }
    }
    Image {
        width,
        height,
        rgba,
    }
}

/// Ảnh alpha thẳng (`Image` của bộ vẽ) đổi lại sang byte premultiplied của đích: `enc(dec(c) · a)`.
fn to_premultiplied(image: &Image) -> Image {
    let mut rgba = image.rgba.clone();
    for p in rgba.chunks_mut(4) {
        let a = f32::from(p[3]) / 255.0;
        for c in &mut p[..3] {
            *c = linear_to_srgb8(srgb_to_linear(f32::from(*c) / 255.0) * a);
        }
    }
    Image {
        width: image.width,
        height: image.height,
        rgba,
    }
}

/// Kênh được so ở một pixel.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Channels {
    All,
    /// Chỉ alpha (RGB alpha thẳng bị phóng đại lượng tử khi alpha nhỏ).
    Alpha,
    /// Không so: tâm pixel nằm ĐÚNG trên điểm gián đoạn của gradient (xem `on_discontinuity`).
    None,
}

/// So từng pixel: lệch tối đa mỗi kênh `<= tolerance`, 0 pixel ngoài dung sai, trên các kênh `channels(x,
/// y, pixel tham chiếu)` chọn. In số đo (kể cả số pixel không so); lỗi in tối đa 12 pixel lệch đầu tiên.
/// Trả số pixel không so (`Channels::None`).
fn compare(
    label: &str,
    image: &Image,
    expected: &Image,
    tolerance: u8,
    channels: impl Fn(u32, u32, &[u8]) -> Channels,
) -> usize {
    assert_eq!(
        (image.width, image.height),
        (expected.width, expected.height),
        "{label}: kích thước"
    );
    let mut worst = 0;
    let mut bad = Vec::new();
    let mut unchecked = Vec::new();
    for (i, (a, b)) in image
        .rgba
        .chunks(4)
        .zip(expected.rgba.chunks(4))
        .enumerate()
    {
        let (x, y) = (i as u32 % image.width, i as u32 / image.width);
        let range = match channels(x, y, b) {
            Channels::All => 0..4,
            Channels::Alpha => 3..4,
            Channels::None => {
                unchecked.push(format!("({x},{y}) gpu {a:?} ref {b:?}"));
                continue;
            }
        };
        let diff = range.map(|c| a[c].abs_diff(b[c])).max().unwrap_or(0);
        worst = worst.max(diff);
        if diff > tolerance {
            bad.push(format!("({x},{y}) gpu {a:?} ref {b:?}"));
        }
    }
    eprintln!(
        "MEASURED {label}: max channel diff {worst}/255, {} pixels over {tolerance}, {} pixels on a \
         discontinuity not compared {unchecked:?}",
        bad.len(),
        unchecked.len()
    );
    assert!(
        bad.is_empty(),
        "{label}: {} pixel lệch quá {tolerance}/255: {:?}",
        bad.len(),
        &bad[..bad.len().min(12)]
    );
    unchecked.len()
}

/// Tâm pixel `(x, y)` (pixel vật lý, scale `scale`) có nằm ĐÚNG (trong số học chính xác) trên một điểm
/// gián đoạn màu của gradient ô `cell` (toạ độ cục bộ của ô `index`) không: chỗ nối của `Repeat` (`t`
/// nguyên) hoặc chuyển cứng (hai stop trùng offset). Ở đó màu là một trong hai phía tuỳ cách làm tròn của
/// từng bộ tính (golden CPU tính toạ độ `f32`, GPU tính `t` bằng `f32`), nên không có giá trị đúng để so.
/// `t` tính bằng `f64` từ tâm pixel; ngưỡng 1e-9 ≪ khoảng cách tới điểm gián đoạn của mọi pixel khác trong
/// các ô golden (hữu tỉ mẫu nhỏ, ≥ 1e-3).
fn on_discontinuity(cells: &[Paint], scale: f32, x: u32, y: u32) -> bool {
    let dp = (
        (f64::from(x) + 0.5) / f64::from(scale),
        (f64::from(y) + 0.5) / f64::from(scale),
    );
    let col = ((dp.0 / f64::from(CELL_W)) as usize).min(COLS - 1);
    let row = ((dp.1 / f64::from(CELL_H)) as usize).min(ROWS - 1);
    let local = (
        dp.0 - col as f64 * f64::from(CELL_W),
        dp.1 - row as f64 * f64::from(CELL_H),
    );
    let (t, stops, spread) = match &cells[row * COLS + col] {
        Paint::Linear(g) => {
            let (sx, sy) = (f64::from(g.start().x), f64::from(g.start().y));
            let (dx, dy) = (f64::from(g.end().x) - sx, f64::from(g.end().y) - sy);
            let t = ((local.0 - sx) * dx + (local.1 - sy) * dy) / (dx * dx + dy * dy);
            (t, g.stops(), g.spread())
        }
        Paint::Radial(g) => {
            let d = (local.0 - f64::from(g.center().x)).hypot(local.1 - f64::from(g.center().y));
            (d / f64::from(g.radius()), g.stops(), g.spread())
        }
        _ => return false,
    };
    const EPS: f64 = 1e-9;
    if spread == Spread::Repeat && (t - t.round()).abs() < EPS {
        return true;
    }
    let local_t = match spread {
        Spread::Repeat => t - t.floor(),
        Spread::Reflect => {
            let m = t.rem_euclid(2.0);
            if m > 1.0 { 2.0 - m } else { m }
        }
        _ => t,
    };
    stops
        .windows(2)
        .any(|w| w[0].offset == w[1].offset && (local_t - f64::from(w[0].offset)).abs() < EPS)
}

/// Bộ vẽ phần mềm và mặc định (như golden hiện có), hoặc `None` (đã in `SKIPPED`).
fn renderers() -> Option<[(&'static str, OffscreenRenderer); 2]> {
    Some([("software", renderer(true)?), ("default", renderer(false)?)])
}

// ---------------------------------------------------------------- golden CPU

/// 4.2: 8 ô của golden CPU (`tests/golden/cpu/gradient_*.png`) ở 4 scale. Biên ô rơi đúng biên pixel ở
/// cả 4 scale (40 × 24 dp), nên ảnh GPU so thẳng với PNG đã lưu: ≤ 3/255, 0 pixel ngoài dung sai. Chạy ở `Msaa::Off` và
/// `Msaa::X4` (WP-MSAA 6.1).
///
/// Ngoại lệ duy nhất: pixel có tâm nằm ĐÚNG trên chỗ nối `Repeat`/chuyển cứng (`on_discontinuity`): không
/// có màu đúng để so. Số pixel đó được tính trước bằng số học (ô 3, đường chéo `14x + 8y` với tâm pixel
/// `(i + 0,5) / scale`: `t` nguyên chỉ xảy ra ở 1,25×, tại 4 pixel `7i + 4j = 157` trong ô; ô 2 và ô 6
/// không có pixel nào) và được khẳng định đúng bằng số đó, để ngoại lệ không nuốt pixel nào khác.
#[test]
fn gradient_rects_match_the_cpu_golden_at_every_scale() {
    let _watchdog = common::watchdog!(300);
    let Some(mut renderers) = golden::renderers() else {
        return;
    };
    let cells = golden_cells();
    let list = list_of(&cell_shapes(&cells));
    let expected_unchecked = [0, 4, 0, 0];
    for ((scale, name), expected_unchecked) in SCALES.into_iter().zip(expected_unchecked) {
        let expected = read_png(&golden_path(&format!("cpu/gradient_{name}.png")));
        for r in &mut renderers {
            let label = r.label();
            let image = r.render(&list, GRID, scale, BACKGROUND, None);
            assert_eq!(
                r.r.resource_stats().diagnostics.effects_skipped,
                0,
                "{label}: không gradient nào được lùi"
            );
            let unchecked = compare(
                &format!("gradient_{name} {label}"),
                &image,
                &expected,
                TOLERANCE,
                |x, y, _| {
                    if on_discontinuity(&cells, scale, x, y) {
                        Channels::None
                    } else {
                        Channels::All
                    }
                },
            );
            assert_eq!(unchecked, expected_unchecked, "gradient_{name} {label}");
        }
    }
}

/// Các ca thêm của 4.2, mỗi ô một ca (tham chiếu tính tại chỗ): 32 stop; stop trùng ở giữa và ở hai đầu;
/// mọi stop cùng offset (hàm bậc); stop không phủ `[0, 1]`; gradient rất ngắn (`|d|` = 1e-3 dp); bán kính rất
/// nhỏ (1e-3 dp); `Reflect` chéo nhiều stop có alpha; hình bo góc có viền (trộn viền ở premultiplied).
fn extra_cells() -> Vec<RectPrimitive> {
    let thirty_two = (0..32)
        .map(|i| {
            let f = i as f32 / 31.0;
            stop(f, Color::new(f, (f * 7.0).fract(), 1.0 - f, 1.0))
        })
        .collect();
    let paints = [
        linear(pt(2.0, 0.0), pt(38.0, 0.0), thirty_two, Spread::Clamp),
        linear(
            // Đầu, giữa và cuối không rơi đúng tâm pixel ở scale nào (tâm pixel là `(i + 0,5) / scale`).
            pt(6.3, 0.0),
            pt(33.7, 0.0),
            vec![
                stop(0.0, RED),
                stop(0.0, GREEN),
                stop(0.5, GREEN),
                stop(0.5, BLUE),
                stop(1.0, BLUE),
                stop(1.0, Color::WHITE),
            ],
            Spread::Clamp,
        ),
        linear(
            pt(0.0, 0.0),
            pt(40.0, 0.0),
            vec![stop(0.5, RED), stop(0.5, BLUE)],
            Spread::Clamp,
        ),
        linear(
            pt(0.0, 0.0),
            pt(40.0, 0.0),
            vec![stop(0.3, RED), stop(0.6, BLUE)],
            Spread::Clamp,
        ),
        linear(
            pt(20.1, 0.0),
            pt(20.101, 0.0),
            vec![stop(0.0, GREEN), stop(1.0, RED)],
            Spread::Clamp,
        ),
        radial(
            pt(20.0, 12.0),
            0.001,
            vec![stop(0.0, Color::WHITE), stop(1.0, BLUE)],
            Spread::Clamp,
        ),
        linear(
            pt(3.0, 2.0),
            pt(11.0, 9.0),
            vec![
                stop(0.0, Color::new(1.0, 0.5, 0.0, 1.0)),
                stop(0.3, Color::new(0.2, 0.9, 0.4, 0.6)),
                stop(0.8, Color::new(0.1, 0.1, 0.9, 0.3)),
                stop(1.0, Color::new(0.9, 0.9, 0.9, 1.0)),
            ],
            Spread::Reflect,
        ),
        radial(
            pt(20.0, 12.0),
            12.0,
            vec![
                stop(0.0, Color::new(1.0, 1.0, 0.0, 0.4)),
                stop(1.0, Color::new(1.0, 0.0, 0.5, 1.0)),
            ],
            Spread::Clamp,
        ),
    ];
    let mut shapes = cell_shapes(&paints);
    // Ô cuối: bo góc và viền nửa trong suốt (dải viền trộn viền với gradient).
    let last = shapes.pop().expect("8 ô");
    shapes.push(
        last.rounded(9.0)
            .bordered(3.0, Color::new(0.0, 0.6, 1.0, 0.7)),
    );
    shapes
}

#[test]
fn extra_gradient_cases_match_the_cpu_reference_at_every_scale() {
    let _watchdog = common::watchdog!(300);
    let Some(mut renderers) = renderers() else {
        return;
    };
    let shapes = extra_cells();
    let list = list_of(&shapes);
    for (scale, name) in SCALES {
        let expected = reference(&shapes, GRID, scale, BACKGROUND);
        for (label, r) in &mut renderers {
            let image = r
                .render(&list, GRID, scale, BACKGROUND, None)
                .expect("render");
            compare(
                &format!("extra_{name} {label}"),
                &image,
                &expected,
                TOLERANCE,
                |_, _, _| Channels::All,
            );
        }
    }
}

/// G-10: hai stop cùng màu (thay cho "1 stop", API từ chối < 2 stop) cho đúng ảnh màu đặc cùng màu, lệch
/// ≤ 1/255 (hai pipeline khác nhau nên không đòi bằng tuyệt đối).
#[test]
fn two_equal_stops_draw_like_a_solid_fill() {
    let _watchdog = common::watchdog!();
    let Some(mut renderers) = renderers() else {
        return;
    };
    let color = Color::new(0.8, 0.3, 0.6, 0.9);
    assert!(
        LinearGradient::new(
            pt(0.0, 0.0),
            pt(1.0, 0.0),
            vec![stop(0.0, color)],
            Spread::Clamp
        )
        .is_err(),
        "1 stop bị từ chối lúc dựng"
    );
    let rect = Rect::new(pt(8.0, 6.0), Size::new(60.0, 30.0));
    let mut solid = DisplayList::new();
    solid.push_rect(RectPrimitive::new(rect, color).rounded(6.0));
    let mut flat = DisplayList::new();
    flat.push_rect(
        RectPrimitive::new(rect, BLUE)
            .rounded(6.0)
            .with_paint(linear(
                pt(0.0, 0.0),
                pt(50.0, 30.0),
                vec![stop(0.0, color), stop(1.0, color)],
                Spread::Repeat,
            )),
    );
    for scale in [1.0, 1.25, 1.5, 2.0] {
        for (label, r) in &mut renderers {
            let a = r
                .render(&solid, GRID, scale, BACKGROUND, None)
                .expect("render");
            let b = r
                .render(&flat, GRID, scale, BACKGROUND, None)
                .expect("render");
            compare(&format!("flat {scale} {label}"), &b, &a, 1, |_, _, _| {
                Channels::All
            });
        }
    }
}

/// 2.5: gradient trong suốt một phần trên đích trong suốt. Ảnh trả về là alpha thẳng (chia alpha trên
/// CPU); so alpha ở mọi pixel và RGB (đổi lại sang premultiplied) ở pixel có `a >= 0,25` (lượng tử 8 bit
/// bị phóng đại khi chia alpha nhỏ).
#[test]
fn translucent_gradients_on_a_transparent_target() {
    let _watchdog = common::watchdog!();
    let Some(mut renderers) = renderers() else {
        return;
    };
    let cells = golden_cells();
    let shapes = cell_shapes(&[cells[1].clone(), cells[7].clone()]);
    let list = list_of(&shapes);
    let size = Size::new(CELL_W * 2.0, CELL_H);
    for (scale, name) in SCALES {
        let expected = reference(&shapes, size, scale, TRANSPARENT);
        for (label, r) in &mut renderers {
            let image = r
                .render(&list, size, scale, TRANSPARENT, None)
                .expect("render");
            compare(
                &format!("translucent_{name} {label}"),
                &to_premultiplied(&image),
                &expected,
                TOLERANCE,
                |_, _, reference| {
                    if reference[3] < 64 {
                        Channels::Alpha
                    } else {
                        Channels::All
                    }
                },
            );
        }
    }
}

/// 2.6 ngoài miền chính xác: toạ độ cực lớn cho màu hữu hạn; `Clamp` cho đúng màu đầu mút; `Repeat` cho
/// một màu của gradient (đỏ↔lục: `lin(r) + lin(g) ≈ 1`, lam 0; NaN hay màu lạ sẽ lệch).
#[test]
fn extreme_gradient_coordinates_stay_finite_and_clamp_to_the_right_end() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer(true) else {
        return;
    };
    let red_green = || vec![stop(0.0, RED), stop(1.0, GREEN)];
    let cells = [
        // Điểm đầu rất xa về +x: mọi pixel ở trước điểm đầu ⇒ đỏ.
        linear(
            pt(1.0e7, 0.0),
            pt(1.0e7 + 10.0, 0.0),
            red_green(),
            Spread::Clamp,
        ),
        // Điểm cuối rất xa về −x: mọi pixel ở sau điểm cuối ⇒ lục.
        linear(
            pt(-1.0e7 - 10.0, 0.0),
            pt(-1.0e7, 0.0),
            red_green(),
            Spread::Clamp,
        ),
        // Tâm rất xa: mọi pixel ngoài bán kính ⇒ lục.
        radial(pt(1.0e9, -1.0e9), 5.0, red_green(), Spread::Clamp),
        // Lặp với chu kỳ rất ngắn và gốc rất xa: một màu bất kỳ của gradient.
        linear(
            pt(-3.0e6, 1.0e6),
            pt(-3.0e6 + 0.37, 1.0e6 + 0.11),
            red_green(),
            Spread::Repeat,
        ),
    ];
    let mut list = DisplayList::new();
    for (i, paint) in cells.iter().enumerate() {
        // Toạ độ tuyệt đối: không dời theo ô.
        list.push_rect(RectPrimitive::new(cell_rect(i), BLUE).with_paint(paint.clone()));
    }
    for (scale, _) in SCALES {
        let image = r
            .render(&list, GRID, scale, BACKGROUND, None)
            .expect("render");
        let px = |x: u32, y: u32| {
            let i = ((y * image.width + x) * 4) as usize;
            [image.rgba[i], image.rgba[i + 1], image.rgba[i + 2]]
        };
        let near = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 1);
        let cell_w = (CELL_W * scale) as u32;
        let cell_h = (CELL_H * scale) as u32;
        for y in 0..cell_h {
            for x in 0..cell_w {
                assert!(near(px(x, y), [255, 0, 0]), "ô 0 ({x},{y}) {:?}", px(x, y));
                assert!(
                    near(px(cell_w + x, y), [0, 255, 0]),
                    "ô 1 {:?}",
                    px(cell_w + x, y)
                );
                assert!(near(px(2 * cell_w + x, y), [0, 255, 0]), "ô 2");
                let [r8, g8, b8] = px(3 * cell_w + x, y);
                let sum =
                    srgb_to_linear(f32::from(r8) / 255.0) + srgb_to_linear(f32::from(g8) / 255.0);
                assert!(
                    b8 == 0 && (sum - 1.0).abs() < 0.03,
                    "ô 3 ({x},{y}) scale {scale}: {:?}",
                    [r8, g8, b8]
                );
            }
        }
    }
}

/// Tâm VÀ bán kính cùng lớn, điểm đầu xa của gradient tuyến tính dài (toạ độ tuyệt đối, không dời theo ô):
/// ảnh GPU khớp tham chiếu tính bằng `sample` ≤ 3/255 ở mọi pixel, bốn scale, hai bộ vẽ. Gồm `Clamp`
/// ngoài bán kính (`1e20/1e19`, `t ≈ 10`: stop cuối) và trong bán kính (`t ≈ 0,4`), `Repeat`/`Reflect` với
/// `t` không nguyên (pha cách chỗ nối ≥ 0,06 ở mọi pixel). Không có chuyển cứng nên không loại pixel nào.
#[test]
fn large_center_and_radius_match_the_cpu_reference() {
    let _watchdog = common::watchdog!(300);
    let Some(mut renderers) = renderers() else {
        return;
    };
    let stops = || {
        vec![
            stop(0.0, Color::new(0.9, 0.1, 0.1, 1.0)),
            stop(0.3, Color::new(0.1, 0.8, 0.2, 0.6)),
            stop(0.7, Color::new(0.2, 0.3, 0.9, 1.0)),
            stop(1.0, Color::new(0.95, 0.9, 0.1, 0.8)),
        ]
    };
    let paints = [
        radial(pt(1.0e20, 0.0), 1.0e19, stops(), Spread::Clamp),
        radial(pt(1.0e20, 0.0), 2.0e19, stops(), Spread::Reflect),
        radial(pt(0.0, 1.0e12), 2.5e12, stops(), Spread::Clamp),
        radial(pt(1.0e6, 2.5e5), 1.3e5, stops(), Spread::Repeat),
        radial(pt(1.0e20, -7.0e19), 3.0e19, stops(), Spread::Repeat),
        linear(pt(1.0e20, 0.0), pt(8.5e19, 0.0), stops(), Spread::Reflect),
        linear(pt(1.0e6, 2.0e5), pt(8.8e5, 2.0e5), stops(), Spread::Repeat),
        radial(pt(1.0e12, -1.0e12), 5.0e11, stops(), Spread::Reflect),
    ];
    let shapes: Vec<RectPrimitive> = paints
        .iter()
        .enumerate()
        .map(|(i, paint)| RectPrimitive::new(cell_rect(i), BLUE).with_paint(paint.clone()))
        .collect();
    let list = list_of(&shapes);
    for (scale, name) in SCALES {
        let expected = reference(&shapes, GRID, scale, BACKGROUND);
        for (label, r) in &mut renderers {
            let image = r
                .render(&list, GRID, scale, BACKGROUND, None)
                .expect("render");
            assert_eq!(r.resource_stats().diagnostics.effects_skipped, 0, "{label}");
            compare(
                &format!("large_{name} {label}"),
                &image,
                &expected,
                TOLERANCE,
                |_, _, _| Channels::All,
            );
        }
    }
}

// ---------------------------------------------------------------- màu đặc, toạ độ phân số (issue #131)

/// Một phần 1024 pixel vật lý. Mép hình là bội của nó: số `f32` chính xác qua mọi phép tính của shader và tham chiếu
/// (đổi dp ở scale 1 và 2, nửa cạnh, tâm, hiệu với tâm pixel), và không là bội của 1/256 nên đỉnh quad (mép ∓ 1 px)
/// rơi giữa hai nút lưới snap 1/256 px của rasterizer D3D.
const FRACTION_Q: f32 = 1.0 / 1024.0;
/// Ô của một hình (pixel vật lý), số cột của lưới, số dạng hình và số bản của mỗi dạng.
const FRACTION_TILE: (u32, u32) = (32, 24);
const FRACTION_COLS: u32 = 6;
const FRACTION_VARIANTS: u32 = 8;
const FRACTION_COPIES: u32 = 3;
/// Cỡ ảnh (pixel vật lý): `6 × 4` ô.
const FRACTION_IMAGE: (u32, u32) = (
    FRACTION_TILE.0 * FRACTION_COLS,
    FRACTION_TILE.1 * FRACTION_VARIANTS * FRACTION_COPIES / FRACTION_COLS,
);

/// Toạ độ `whole + frac / 1024` pixel vật lý, tính theo đơn vị [`FRACTION_Q`].
const fn q(whole: u32, frac: u32) -> u32 {
    whole * 1024 + frac
}

/// Gốc (pixel vật lý) của ô `index` trong lưới.
fn fraction_tile_origin(index: u32) -> (u32, u32) {
    (
        (index % FRACTION_COLS) * FRACTION_TILE.0,
        (index / FRACTION_COLS) * FRACTION_TILE.1,
    )
}

/// 8 dạng hình × 3 bản, toạ độ cho trước ở pixel vật lý rồi chia `scale` (1 hoặc 2: phép chia chính xác). Bản thứ `k`
/// của dạng `v` nằm ở ô `v + 8k`: dời nguyên pixel, nên cùng vị trí so với lưới pixel nhưng đỉnh ở toạ độ tuyệt đối khác.
/// Mép trái/trên `…+1022/1024` và phải/dưới `…+2/1024` đặt tâm pixel ngoài cạnh cách cạnh `0,5 − 2/1024`: độ phủ 2/1024,
/// trong đoạn tuyến tính của sRGB trên nền đen (mã ≈ 6). Có bo góc, viền (mép trong cũng phân số), hình mảnh 2 px, bán
/// kính bị kẹp (viên thuốc), mép lẻ (`333`, `701`, gần nửa pixel `514`, `510`).
fn fraction_shapes(scale: f32) -> Vec<RectPrimitive> {
    fraction_shapes_at(scale, 0)
}

/// Như [`fraction_shapes`], mọi hình dời sang phải `shift` pixel vật lý (nguyên; mép vẫn là số `f32` chính xác khi
/// `shift + 192 < 4096`).
fn fraction_shapes_at(scale: f32, shift: u32) -> Vec<RectPrimitive> {
    let white = Color::WHITE;
    let cyan = Color::rgb(0.0, 0.8, 1.0);
    let edges = [q(4, 1022), q(3, 1022), q(27, 2), q(20, 2)];
    type Variant = ([u32; 4], f32, Option<(f32, Color)>, Color);
    let variants: [Variant; FRACTION_VARIANTS as usize] = [
        (edges, 0.0, None, white),
        (edges, 5.25, None, white),
        (edges, 0.0, Some((1.0, cyan)), white),
        (edges, 4.5, Some((2.25, cyan)), white),
        (
            [q(4, 333), q(3, 701), q(26, 514), q(19, 510)],
            3.3,
            Some((1.5, Color::rgb(0.9, 0.1, 0.0))),
            white,
        ),
        (
            [q(8, 1022), q(4, 2), q(10, 2), q(21, 1022)],
            0.75,
            None,
            white,
        ),
        (
            [q(2, 1022), q(6, 2), q(29, 2), q(17, 1022)],
            100.0,
            Some((1.0, Color::rgb(0.3, 0.0, 0.0))),
            Color::rgb(0.0, 0.0, 1.0),
        ),
        (
            [q(5, 1), q(2, 3), q(25, 1023), q(21, 1021)],
            7.0,
            Some((3.0, Color::rgb(1.0, 1.0, 0.0))),
            Color::rgb(0.0, 0.02, 0.5),
        ),
    ];
    let dp = |physical: f32| physical / scale;
    let mut shapes = Vec::new();
    for copy in 0..FRACTION_COPIES {
        for (v, &(edges, radius, border, fill)) in (0..).zip(&variants) {
            let (ox, oy) = fraction_tile_origin(v + copy * FRACTION_VARIANTS);
            let [l, t, r, b] = edges.map(|e| e as f32 * FRACTION_Q);
            let rect = Rect::new(
                pt(dp((shift + ox) as f32 + l), dp(oy as f32 + t)),
                Size::new(dp(r - l), dp(b - t)),
            );
            let mut shape = RectPrimitive::new(rect, fill).rounded(dp(radius));
            if let Some((width, color)) = border {
                shape = shape.bordered(dp(width), color);
            }
            shapes.push(shape);
        }
    }
    shapes
}

/// Byte của ô `index` (từng hàng nối nhau).
fn fraction_tile(image: &Image, index: u32) -> Vec<u8> {
    let (ox, oy) = fraction_tile_origin(index);
    let row = (FRACTION_TILE.0 * 4) as usize;
    (oy..oy + FRACTION_TILE.1)
        .flat_map(|y| {
            let start = ((y * image.width + ox) * 4) as usize;
            image.rgba[start..start + row].iter().copied()
        })
        .collect()
}

/// Cặp bộ vẽ phần mềm `Off` và `X4` của các test #131. Vẽ qua [`common::MsaaRenderer::render`]: khung `X4` hạ xuống 1
/// mẫu (`effects_degraded`, hay đỉnh target tạm không chứa attachment 4 mẫu) là lỗi, nên phép so `X4` với `Off` không
/// xanh giả. Adapter không vẽ được 4 mẫu (`Error::Unsupported` khi tạo bộ vẽ `X4`): `SKIPPED-CAPABILITY`, `None`. Không
/// có adapter: `skip_required`, `None`.
fn software_off_and_x4() -> Option<(common::MsaaRenderer, common::MsaaRenderer)> {
    let off = common::MsaaRenderer::new(true, Msaa::Off)?;
    let config = OffscreenConfig::new()
        .with_prefer_software(true)
        .with_msaa(Msaa::X4);
    let r = match OffscreenRenderer::new(config) {
        Ok(r) => r,
        Err(Error::Unsupported(reason)) => {
            common::skip_capability(&format!(
                "test={} adapter=\"{}\" không vẽ được Msaa::X4: {reason}",
                off.test,
                off.r.adapter_name()
            ));
            return None;
        }
        Err(Error::NoAdapter(reason)) => {
            common::skip_required(&format!("no GPU adapter ({reason})"));
            return None;
        }
        Err(e) => panic!("unexpected error: {e}"),
    };
    // Cùng dạng dòng với `common::renderer_with` (bước "Không được xanh giả" của CI đếm dòng này).
    eprintln!("adapter (prefer_software=true): {}", r.adapter_name());
    let x4 = common::MsaaRenderer {
        test: off.test.clone(),
        msaa: Msaa::X4,
        prefer_software: true,
        r,
    };
    Some((off, x4))
}

/// Issue #131: đường màu đặc (`rect.wgsl`) tính toạ độ so với tâm hình từ tâm pixel (`position.xy`), không từ varying
/// nội suy giữa các đỉnh, nên độ phủ không phụ thuộc vị trí đỉnh sau rasterizer. Cảnh [`fraction_shapes`] trên nền đen
/// đục, ở scale 1 và 2, `Msaa::Off` và `Msaa::X4`:
///
/// 1. so với tham chiếu CPU tại tâm pixel (`reference`): ≤ 3/255, 0 pixel ngoài dung sai. Ở đoạn tuyến tính của sRGB một
///    đơn vị độ phủ đáng ≈ 3.300 mã, nên lệch toạ độ 1/512 px (snap đỉnh 1/256 của D3D, CI #130) đổi pixel mép
///    `2/1024` thành mã 0 hoặc ≈ 13 thay vì ≈ 6. Chỉ adapter snap đỉnh (WARP) mới lộ kiểu lệch này;
/// 2. ba bản của mỗi dạng (dời nguyên pixel) giống nhau từng byte: không có gì phụ thuộc toạ độ tuyệt đối của đỉnh;
/// 3. ảnh `X4` giống ảnh `Off` từng byte: fragment chạy một lần mỗi pixel tại tâm ở cả hai. Khung `X4` phải thật sự
///    vẽ ở 4 mẫu ([`software_off_and_x4`]).
///
/// Trên llvmpipe ba khẳng định này vẫn qua nếu `fs_main` đọc lại varying `local` (đột biến, đo 2026-12-21): ở toạ độ nhỏ
/// varying đủ chính xác. Đột biến đó bị [`fractional_solid_rects_cover_alike_far_from_the_origin`] bắt.
#[test]
fn fractional_solid_rects_cover_from_the_pixel_centre() {
    let _watchdog = common::watchdog!(300);
    let Some((mut off, mut x4)) = software_off_and_x4() else {
        return;
    };
    for scale in [1.0_f32, 2.0] {
        let shapes = fraction_shapes(scale);
        let list = list_of(&shapes);
        let size = Size::new(
            FRACTION_IMAGE.0 as f32 / scale,
            FRACTION_IMAGE.1 as f32 / scale,
        );
        let expected = reference(&shapes, size, scale, Color::BLACK);
        let linear_segment = linear_segment_pixels(&expected);
        eprintln!("MEASURED rect131 scale={scale} linear_segment_pixels={linear_segment}");
        assert!(
            linear_segment >= 100,
            "scale {scale}: cảnh phải có pixel ở đoạn tuyến tính"
        );
        // Số đo của cả ba khẳng định được in trước khi khẳng định, để một lần đỏ cho thấy đủ cả ba.
        let mut images = Vec::new();
        let mut moved = Vec::new();
        for (label, r) in [("Off", &mut off), ("X4", &mut x4)] {
            let image = r.render(&list, size, scale, Color::BLACK, None);
            for v in 0..FRACTION_VARIANTS {
                let first = fraction_tile(&image, v);
                for copy in 1..FRACTION_COPIES {
                    if fraction_tile(&image, v + copy * FRACTION_VARIANTS) != first {
                        moved.push(format!("{label} dạng {v} bản {copy}"));
                    }
                }
            }
            images.push((label, image));
        }
        let differing = differing_pixels(&images[0].1, &images[1].1);
        eprintln!(
            "MEASURED rect131 scale={scale} copies_differing={} x4_vs_off_differing={}",
            moved.len(),
            differing.len()
        );
        for (label, image) in &images {
            compare(
                &format!("rect131 {scale} {label}"),
                image,
                &expected,
                TOLERANCE,
                |_, _, _| Channels::All,
            );
        }
        assert!(
            moved.is_empty(),
            "scale {scale}: bản dời nguyên pixel khác bản 0 (phụ thuộc vị trí đỉnh): {moved:?}"
        );
        assert!(
            differing.is_empty(),
            "scale {scale}: X4 khác Off ở {} pixel: {:?}",
            differing.len(),
            &differing[..differing.len().min(12)]
        );
    }
}

/// Dời ngang (pixel vật lý) của bản xa ở [`fractional_solid_rects_cover_alike_far_from_the_origin`]: mép vẫn là số `f32`
/// chính xác, còn `ulp` của toạ độ tuyệt đối ở `[2048; 4096)` là 2^-12 px.
const FAR_SHIFT: u32 = 3072;

/// Issue #131, bất biến "độ phủ không phụ thuộc vị trí đỉnh" ở toạ độ tuyệt đối lớn: cảnh [`fraction_shapes`] vẽ hai lần
/// trong một ảnh, ở `x = 0` và dời [`FAR_SHIFT`] pixel; hai khối giống nhau từng byte, ở scale 1 và 2, `Msaa::Off` và
/// `Msaa::X4`. Với toạ độ dyadic, `position.xy − (rect.xy + half_size)` chính xác ở cả hai chỗ. Varying nội suy giữa các
/// đỉnh (`local` trước #131) mang sai số làm tròn cỡ `ulp` của toạ độ tuyệt đối, đủ đổi mã ở pixel mép trong đoạn tuyến
/// tính của sRGB.
#[test]
fn fractional_solid_rects_cover_alike_far_from_the_origin() {
    let _watchdog = common::watchdog!(300);
    let Some((mut off, mut x4)) = software_off_and_x4() else {
        return;
    };
    let width = FAR_SHIFT + FRACTION_IMAGE.0;
    for scale in [1.0_f32, 2.0] {
        let mut shapes = fraction_shapes(scale);
        shapes.extend(fraction_shapes_at(scale, FAR_SHIFT));
        let list = list_of(&shapes);
        let size = Size::new(width as f32 / scale, FRACTION_IMAGE.1 as f32 / scale);
        for (label, r) in [("Off", &mut off), ("X4", &mut x4)] {
            let image = r.render(&list, size, scale, Color::BLACK, None);
            assert_eq!(
                (image.width, image.height),
                (width, FRACTION_IMAGE.1),
                "kích thước"
            );
            let pixel = |x: u32, y: u32| {
                let i = ((y * width + x) * 4) as usize;
                &image.rgba[i..i + 4]
            };
            let mut linear_segment = 0;
            let mut differing = Vec::new();
            for y in 0..FRACTION_IMAGE.1 {
                for x in 0..FRACTION_IMAGE.0 {
                    let (near, far) = (pixel(x, y), pixel(FAR_SHIFT + x, y));
                    if near[..3].iter().any(|c| (1..=10).contains(c)) {
                        linear_segment += 1;
                    }
                    if near != far {
                        differing.push(format!("({x},{y}) gần {near:?} xa {far:?}"));
                    }
                }
            }
            eprintln!(
                "MEASURED rect131 far scale={scale} {label} linear_segment_pixels={linear_segment} \
                 far_vs_near_differing={}",
                differing.len()
            );
            assert!(
                linear_segment >= 100,
                "scale {scale} {label}: cảnh phải có pixel ở đoạn tuyến tính"
            );
            assert!(
                differing.is_empty(),
                "scale {scale} {label}: bản dời {FAR_SHIFT} px khác bản gốc ở {} pixel: {:?}",
                differing.len(),
                &differing[..differing.len().min(12)]
            );
        }
    }
}

/// Pixel khác nhau của ảnh `Off` và ảnh `X4` (toạ độ và hai giá trị).
fn differing_pixels(off: &Image, x4: &Image) -> Vec<String> {
    assert_eq!((off.width, off.height), (x4.width, x4.height), "kích thước");
    // `zip` dừng ở buffer ngắn hơn: độ dài phải đúng `rộng × cao × 4` thì mới so được mọi pixel.
    let bytes = off.width as usize * off.height as usize * 4;
    assert_eq!(
        (off.rgba.len(), x4.rgba.len()),
        (bytes, bytes),
        "độ dài RGBA của ảnh Off và X4"
    );
    off.rgba
        .chunks(4)
        .zip(x4.rgba.chunks(4))
        .enumerate()
        .filter(|(_, (off_pixel, x4_pixel))| off_pixel != x4_pixel)
        .map(|(i, (off_pixel, x4_pixel))| {
            let (x, y) = (i as u32 % off.width, i as u32 / off.width);
            format!("({x},{y}) Off {off_pixel:?} X4 {x4_pixel:?}")
        })
        .collect()
}

/// Số pixel của `image` có kênh màu trong đoạn tuyến tính của sRGB (mã 1..=10): nơi lệch độ phủ nhỏ bị phóng đại.
fn linear_segment_pixels(image: &Image) -> usize {
    image
        .rgba
        .chunks(4)
        .filter(|p| p[..3].iter().any(|c| (1..=10).contains(c)))
        .count()
}

/// Cỡ ảnh (pixel vật lý) của [`near_edge_shapes`]: chia hết cho 2 và 3 nên cỡ dp ở scale 1,5 là số nguyên.
const NEAR_EDGE_IMAGE: (u32, u32) = (252, 96);

/// 24 hình 58–59 × 12–13 px, toạ độ KHÔNG là bội của luỹ thừa 2 nhỏ (nội suy varying không còn chính xác như ở
/// [`fraction_shapes`]). Mỗi mép đặt tâm pixel ngay ngoài cạnh có độ phủ `ε ∈ [0,0005; 0,0029]` (mã 2–10 trên nền đen),
/// nên mỗi hình có ≈ 140 pixel mép ở đoạn tuyến tính của sRGB; nửa số hình có viền 1 px (mép trong cũng vậy, ở kênh đỏ),
/// một phần ba bo góc 2,3 px.
fn near_edge_shapes(scale: f32) -> Vec<RectPrimitive> {
    let cyan = Color::rgb(0.0, 0.8, 1.0);
    let dp = |physical: f32| physical / scale;
    (0..24_u32)
        .map(|k| {
            let eps = |j: u32| 0.0005 + 0.0001 * ((k * 4 + j) % 25) as f32;
            let (x0, y0) = ((2 + (k % 4) * 62) as f32, (2 + (k / 4) * 15) as f32);
            let (left, top) = (x0 + 1.0 - eps(0), y0 + 1.0 - eps(1));
            let (right, bottom) = (x0 + 58.0 + eps(2), y0 + 12.0 + eps(3));
            let rect = Rect::new(
                pt(dp(left), dp(top)),
                Size::new(dp(right - left), dp(bottom - top)),
            );
            let radius = if k % 3 == 1 { 2.3 } else { 0.0 };
            let shape = RectPrimitive::new(rect, Color::WHITE).rounded(dp(radius));
            if k % 2 == 1 {
                shape.bordered(dp(1.0), cyan)
            } else {
                shape
            }
        })
        .collect()
}

/// Như [`fractional_solid_rects_cover_from_the_pixel_centre`] với toạ độ thường (không dyadic), scale 1 và 1,5: ảnh `X4`
/// giống ảnh `Off` từng byte, và cả hai ≤ 3/255 so với tham chiếu CPU. `position.xy` và trường `flat` giống từng bit ở hai
/// đường raster 1 và 4 mẫu. Trên llvmpipe test này KHÔNG bắt đột biến đọc lại varying `local` (đo 2026-12-21: 0 pixel
/// `X4` khác `Off`); nó giữ kết quả đúng với toạ độ không dyadic.
#[test]
fn fractional_solid_rects_draw_the_same_at_off_and_x4() {
    let _watchdog = common::watchdog!(300);
    let Some((mut off, mut x4)) = software_off_and_x4() else {
        return;
    };
    for scale in [1.0_f32, 1.5] {
        let shapes = near_edge_shapes(scale);
        let list = list_of(&shapes);
        let size = Size::new(
            NEAR_EDGE_IMAGE.0 as f32 / scale,
            NEAR_EDGE_IMAGE.1 as f32 / scale,
        );
        let expected = reference(&shapes, size, scale, Color::BLACK);
        let linear_segment = linear_segment_pixels(&expected);
        let a = off.render(&list, size, scale, Color::BLACK, None);
        let b = x4.render(&list, size, scale, Color::BLACK, None);
        let differing = differing_pixels(&a, &b);
        eprintln!(
            "MEASURED rect131 near-edge scale={scale} linear_segment_pixels={linear_segment} \
             x4_vs_off_differing={}",
            differing.len()
        );
        assert!(
            linear_segment >= 1000,
            "scale {scale}: cảnh phải có pixel ở đoạn tuyến tính"
        );
        for (label, image) in [("Off", &a), ("X4", &b)] {
            compare(
                &format!("rect131 near-edge {scale} {label}"),
                image,
                &expected,
                TOLERANCE,
                |_, _, _| Channels::All,
            );
        }
        assert!(
            differing.is_empty(),
            "scale {scale}: X4 khác Off ở {} pixel: {:?}",
            differing.len(),
            &differing[..differing.len().min(12)]
        );
    }
}

// ---------------------------------------------------------------- bộ đếm bộ nhớ

fn counting_renderer() -> Option<OffscreenRenderer> {
    super::profiled_renderer(ProfileLevel::Counters)
}

fn eight_stops(seed: usize) -> Vec<GradientStop> {
    (0..8)
        .map(|s| {
            let f = s as f32 / 7.0;
            stop(f, Color::rgb(f, (seed % 7) as f32 / 7.0, 1.0 - f))
        })
        .collect()
}

/// 4.2 bộ đếm bộ nhớ (ngân sách ≤ 20 B/stop + 16 B/gradient): 1.000 hình × 8 stop với 1.000 `Arc` khác
/// nhau ⇒ byte paint đúng 176.000; cùng một gradient (một `Arc`) ⇒ 176. Byte paint nằm trong
/// `FrameStats::instance_bytes` (instance 64 B mỗi hình cộng buffer paint).
#[test]
fn paint_buffer_bytes_are_exact() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = counting_renderer() else {
        return;
    };
    let rect = |i: usize| {
        Rect::new(
            pt((i % 40) as f32 * 4.0, (i / 40) as f32 * 2.0),
            Size::new(4.0, 2.0),
        )
    };
    let mut distinct = DisplayList::new();
    let mut shared = DisplayList::new();
    let mut solid = DisplayList::new();
    let one = linear(pt(0.0, 0.0), pt(160.0, 0.0), eight_stops(0), Spread::Clamp);
    let template = RectPrimitive::new(rect(0), RED).with_paint(one);
    for i in 0..1_000 {
        let paint = linear(pt(0.0, 0.0), pt(160.0, 0.0), eight_stops(i), Spread::Clamp);
        distinct.push_rect(RectPrimitive::new(rect(i), RED).with_paint(paint));
        let mut copy = template.clone();
        copy.rect = rect(i);
        shared.push_rect(copy);
        solid.push_rect(RectPrimitive::new(rect(i), RED));
    }
    let size = Size::new(160.0, 50.0);
    let mut frame = |list: &DisplayList| {
        r.render(list, size, 1.0, BACKGROUND, None).expect("render");
        r.last_frame_stats()
    };
    let base = frame(&solid);
    assert_eq!(base.instance_bytes, 1_000 * 64);
    assert_eq!(base.effects_skipped, 0);
    let many = frame(&distinct);
    assert_eq!(many.instance_bytes - base.instance_bytes, 176_000);
    assert_eq!(many.effects_skipped, 0);
    assert_eq!(many.bytes_uploaded, many.instance_bytes, "không có chữ");
    let one = frame(&shared);
    assert_eq!(one.instance_bytes - base.instance_bytes, 176);
    // Hình màu đặc: một buffer instance; hình gradient: buffer instance gradient + buffer paint.
    assert_eq!(base.buffers_created, 1);
    assert_eq!((many.buffers_created, one.buffers_created), (2, 2));
}

/// Buffer paint mỗi lớp (G-7): lớp chính và lớp viewport đều có gradient ⇒ hai buffer paint. Mỗi lớp có
/// một hình màu đặc và một hình gradient: so với cùng cảnh toàn màu đặc, mỗi lớp thêm đúng hai buffer
/// (instance gradient và buffer paint).
#[test]
fn each_layer_with_gradients_gets_its_own_paint_buffer() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = counting_renderer() else {
        return;
    };
    let gradient = || linear(pt(0.0, 0.0), pt(40.0, 0.0), eight_stops(1), Spread::Clamp);
    let scene = |with_paint: bool| {
        let shape = |x: f32| {
            let s = RectPrimitive::new(Rect::new(pt(x, 4.0), Size::new(20.0, 10.0)), GREEN);
            if with_paint {
                s.with_paint(gradient())
            } else {
                s
            }
        };
        let mut content = DisplayList::new();
        content.push_rect(RectPrimitive::new(
            Rect::new(pt(0.0, 0.0), Size::new(10.0, 10.0)),
            RED,
        ));
        content.push_rect(shape(10.0));
        let mut list = DisplayList::new();
        list.push_rect(RectPrimitive::new(
            Rect::new(pt(0.0, 30.0), Size::new(10.0, 10.0)),
            RED,
        ));
        list.push_rect(shape(30.0));
        list.push_viewport(ViewportPrimitive::new(
            Rect::new(pt(80.0, 0.0), Size::new(60.0, 40.0)),
            BLUE,
            content,
        ));
        list
    };
    let size = Size::new(160.0, 48.0);
    let mut buffers = |list: &DisplayList| {
        let before = r.resource_stats().buffers_created;
        r.render(list, size, 1.0, BACKGROUND, None).expect("render");
        let stats = r.last_frame_stats();
        assert_eq!(
            stats.buffers_created,
            r.resource_stats().buffers_created - before
        );
        (stats.buffers_created, stats.passes)
    };
    let (solid, passes) = buffers(&scene(false));
    assert_eq!(passes, 2);
    let (painted, _) = buffers(&scene(true));
    assert_eq!(
        painted - solid,
        4,
        "2 lớp × (instance gradient + buffer paint)"
    );
}

// ---------------------------------------------------------------- phương án lùi

/// Hình 2 × 2 dp ở hàng dưới của lưới, gradient `count` stop với bảng stop riêng (không dedupe).
fn filler_shape(i: usize, count: usize) -> RectPrimitive {
    let last = (count - 1) as f32;
    let stops = (0..count)
        .map(|s| {
            stop(
                s as f32 / last,
                Color::rgb((i % 3) as f32 / 2.0, 0.5, s as f32 / last),
            )
        })
        .collect();
    RectPrimitive::new(Rect::new(pt(0.0, 40.0), Size::new(2.0, 2.0)), RED).with_paint(linear(
        pt(0.0, 0.0),
        pt(4.0, 0.0),
        stops,
        Spread::Reflect,
    ))
}

/// 2.048 gradient 32 stop, mỗi gradient một bảng stop riêng: đúng 65.536 stop, bằng trần của khung.
fn at_cap_shapes() -> Vec<RectPrimitive> {
    (0..2_048).map(|i| filler_shape(i, 32)).collect()
}

/// X4 (a): tổng stop của khung đúng bằng trần ⇒ mọi gradient được vẽ; ba gradient thêm sau đó vượt trần
/// ⇒ tô `fill`: ảnh bằng đúng ảnh của cùng list mà ba hình đó không có gradient, `effects_skipped` = 3
/// (`FrameStats` và `Diagnostics`), `over_budget` không đổi, `render` `Ok`.
#[test]
fn gradients_over_the_frame_stop_cap_fall_back_to_fill() {
    let _watchdog = common::watchdog!(300);
    let Some(mut r) = counting_renderer() else {
        return;
    };
    let at_cap = at_cap_shapes();
    r.render(&list_of(&at_cap), GRID, 1.0, BACKGROUND, None)
        .expect("render");
    assert_eq!(
        r.last_frame_stats().effects_skipped,
        0,
        "đúng bằng trần: vẽ hết"
    );
    let over: Vec<RectPrimitive> = cell_shapes(&golden_cells()[..3]);
    let mut painted = at_cap.clone();
    painted.extend(over.iter().cloned());
    let mut fallback = at_cap;
    fallback.extend(without_paint(&over));
    let before = r.resource_stats().diagnostics;
    let image = r
        .render(&list_of(&painted), GRID, 1.0, BACKGROUND, None)
        .expect("lùi không phải lỗi");
    let after = r.resource_stats().diagnostics;
    assert_eq!(r.last_frame_stats().effects_skipped, 3);
    assert_eq!(after.effects_skipped - before.effects_skipped, 3);
    assert_eq!(after.over_budget, before.over_budget);
    assert_eq!(after.rects_dropped, before.rects_dropped);
    let expected = r
        .render(&list_of(&fallback), GRID, 1.0, BACKGROUND, None)
        .expect("render");
    assert_eq!(image.max_channel_diff(&expected), Some(0));
}

/// Trần stop đúng từng stop qua API công khai, với gradient nhỏ nhất (2 stop) đứng cuối khung:
/// 2.047 × 32 + 30 + 2 = 65.536 (đúng trần) ⇒ vẽ hết; 2.047 × 32 + 31 + 2 = 65.537 (trần + 1) ⇒ đúng gradient
/// 2 stop cuối lùi về `fill` (`effects_skipped` = 1, ảnh bằng ảnh của cùng list mà hình đó không có
/// gradient). Bắt trần lệch một ở cả hai phía (65.535 và 65.537) bằng bộ đếm và ảnh.
#[test]
fn frame_stop_cap_is_exact_for_a_two_stop_gradient() {
    let _watchdog = common::watchdog!(300);
    let Some(mut r) = counting_renderer() else {
        return;
    };
    let last = cell_shapes(&golden_cells()[..1]);
    let solid = without_paint(&last);
    // 2.047 gradient 32 stop, một gradient `tail` stop, rồi `end`.
    let frame = |tail: usize, end: &[RectPrimitive]| {
        let mut shapes: Vec<RectPrimitive> = (0..2_047).map(|i| filler_shape(i, 32)).collect();
        shapes.push(filler_shape(2_047, tail));
        shapes.extend(end.iter().cloned());
        list_of(&shapes)
    };
    let mut draw = |list: &DisplayList| {
        let image = r
            .render(list, GRID, 1.0, BACKGROUND, None)
            .expect("lùi không phải lỗi");
        (image, r.last_frame_stats().effects_skipped)
    };
    let (at_cap, skipped) = draw(&frame(30, &last));
    assert_eq!(skipped, 0, "65.534 + 2 = trần: vẽ hết");
    let (at_cap_solid, _) = draw(&frame(30, &solid));
    assert_ne!(
        at_cap.max_channel_diff(&at_cap_solid),
        Some(0),
        "đúng trần: gradient 2 stop được vẽ"
    );
    let (over, skipped) = draw(&frame(31, &last));
    assert_eq!(
        skipped, 1,
        "65.535 + 2 = trần + 1: gradient 2 stop cuối lùi"
    );
    let (expected, _) = draw(&frame(31, &solid));
    assert_eq!(over.max_channel_diff(&expected), Some(0));
}

/// X4 (b): ngân sách CPU vừa quad (64 B) nhưng không vừa quad + dữ liệu gradient ⇒ tô `fill`, `render`
/// `Ok`, `over_budget` không tăng. Nới ngân sách ⇒ khung sau có gradient; với `R` bật, ảnh bằng ảnh vẽ mới
/// từ đầu. Đường `R` hiện vẽ lại toàn khung mỗi lần nên phần này không phân biệt được việc khung lùi có
/// được đánh dấu "thiếu" hay không; damage của khung lùi được kiểm ở test thư viện
/// (`offscreen::paint_tests`).
#[test]
fn gradient_over_budget_falls_back_and_recovers() {
    let _watchdog = common::watchdog!();
    let config = OffscreenConfig::new()
        .with_prefer_software(true)
        .with_retained_target(true)
        .with_profile_level(ProfileLevel::Counters);
    let mut r = match OffscreenRenderer::new(config) {
        Ok(r) => r,
        Err(Error::NoAdapter(reason)) => {
            common::skip_required(&format!("no GPU adapter ({reason})"));
            return;
        }
        Err(e) => panic!("{e}"),
    };
    let Some(mut fresh) = renderer(true) else {
        return;
    };
    let shapes = cell_shapes(&golden_cells()[..1]);
    let list = list_of(&shapes);
    let solid = list_of(&without_paint(&shapes));
    let size = Size::new(CELL_W, CELL_H);
    // `render` giữ phía CPU đúng `rộng × cao × 4` byte ảnh; phần còn lại là chỗ cho instance.
    let pixels = (CELL_W * CELL_H * 4.0) as u64;
    let paint_bytes = 16 + 2 * 20;
    let tight = ResourceBudget::new(1 << 30, pixels + 64 + paint_bytes - 1);
    r.set_budget(tight);
    let low = r
        .render(&list, size, 1.0, BACKGROUND, None)
        .expect("lùi không phải lỗi");
    let stats = r.resource_stats().diagnostics;
    assert_eq!(r.last_frame_stats().effects_skipped, 1);
    assert_eq!((stats.effects_skipped, stats.over_budget), (1, 0));
    let expected_low = fresh
        .render(&solid, size, 1.0, BACKGROUND, None)
        .expect("render");
    assert_eq!(low.max_channel_diff(&expected_low), Some(0));
    // Ngân sách đủ (kể cả `pixels + 64 + paint_bytes` đúng bằng): khung sau vẽ gradient.
    r.set_budget(ResourceBudget::new(1 << 30, pixels + 64 + paint_bytes));
    let expected = fresh
        .render(&list, size, 1.0, BACKGROUND, None)
        .expect("render");
    for frame in 0..3 {
        let image = r
            .render(&list, size, 1.0, BACKGROUND, None)
            .expect("render");
        assert_eq!(r.last_frame_stats().effects_skipped, 0, "khung {frame}");
        assert_eq!(image.max_channel_diff(&expected), Some(0), "khung {frame}");
    }
    assert_eq!(r.resource_stats().diagnostics.effects_skipped, 1);
    assert_ne!(
        low.max_channel_diff(&expected),
        Some(0),
        "ảnh lùi phải khác ảnh gradient (nếu không, test không phân biệt được)"
    );
    // Quad cũng không vừa: hình bị bỏ như hình màu đặc, không đếm `effects_skipped`.
    r.set_budget(ResourceBudget::new(1 << 30, pixels + 63));
    assert!(matches!(
        r.render(&list, size, 1.0, BACKGROUND, None),
        Err(Error::Budget(_))
    ));
    let d = r.resource_stats().diagnostics;
    assert_eq!(
        (d.effects_skipped, d.rects_dropped, d.over_budget),
        (1, 1, 1)
    );
}
