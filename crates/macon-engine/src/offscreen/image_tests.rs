//! Ảnh (`Primitive::Image`, WP-IMG) trên adapter thật: bảng vẽ hay bỏ của `changes/WP-IMG.md` 2.1, pixel so với tham chiếu
//! CPU `f64`, ngân sách, vẽ lại vì atlas glyph đầy, MSAA và số lượt vẽ; damage khi texture đổi (bảng 2.2) và đường vẽ của
//! `R` khi đó.

use super::*;
use crate::damage::model::Rng;
use crate::damage::{FullReason, PixelBox};
use crate::display_list::{
    ClipGroup, ClipShape, ImagePrimitive, ImageSampling, SegmentKey, SegmentPrimitive,
    TextPrimitive, ViewportPrimitive,
};
use crate::geometry::{Point, Rect};
use crate::gpu::damage_tests::{FONT, damage_mask};
use crate::gpu::{Fault, FaultPoint, PathCaps, arm_fault};
use crate::graphics::texture::{
    PixelRegion, TextureStatus, linear_to_srgb, srgb_to_linear, upload_pixels,
};
use crate::profile::RenderPath;
use crate::text::TextStyle;

const TRANSPARENT: Color = Color::new(0.0, 0.0, 0.0, 0.0);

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

fn solid(texel: [u8; 4]) -> DecodedImage {
    DecodedImage::from_rgba8(4, 4, texel.repeat(16)).expect("image")
}

fn list_of(images: &[ImagePrimitive]) -> DisplayList {
    let mut list = DisplayList::new();
    for image in images {
        list.push_image(*image);
    }
    list
}

/// Bộ đếm `(images_skipped, over_budget)`.
fn skipped(r: &OffscreenRenderer) -> (u64, u64) {
    let d = r.resource_stats().diagnostics;
    (d.images_skipped, d.over_budget)
}

// --- I07: bảng 2.1 ---------------------------------------------------------------------------------------------------

/// Trạng thái texture (hàng của bảng 2.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    P,
    PU,
    R,
    PE,
    F,
    D,
    X,
}

/// Mọi cách tới mỗi trạng thái: `(trạng thái, số cách)`.
const STATES: [(State, u32); 7] = [
    (State::P, 2),
    (State::PU, 2),
    (State::R, 2),
    (State::PE, 3),
    (State::F, 3),
    (State::D, 3),
    (State::X, 1),
];

const TEXEL: [u8; 4] = [200, 100, 50, 255];

impl State {
    fn drawable(self) -> bool {
        matches!(self, State::P | State::PU | State::R)
    }

    /// Texture của `r` (với `X`: của `other`) ở trạng thái này, tới bằng cách thứ `way`.
    fn reach(
        self,
        r: &mut OffscreenRenderer,
        other: &mut OffscreenRenderer,
        way: u32,
    ) -> TextureHandle {
        let publish = |r: &mut OffscreenRenderer| {
            r.render(
                &DisplayList::new(),
                Size::new(1.0, 1.0),
                1.0,
                Color::BLACK,
                None,
            )
            .expect("render");
        };
        let first = solid(if self == State::PU || (self, way) == (State::R, 1) {
            [1, 2, 3, 255]
        } else {
            TEXEL
        });
        let update = |r: &mut OffscreenRenderer, texture| {
            r.update_texture(texture, (0, 0), &solid(TEXEL))
                .expect("update");
        };
        // Ca trước có thể còn giữ kết quả.
        r.gpu.textures.withhold_results(false);
        match self {
            State::P => {
                let texture = r.create_texture(&first).expect("create");
                if way == 1 {
                    // Kết quả chưa tới lúc vẽ: texture còn `Pending` thật khi dựng instance.
                    r.gpu.textures.withhold_results(true);
                }
                texture
            }
            State::PU => {
                let texture = r.create_texture(&first).expect("create");
                publish(r);
                update(r, texture);
                if way == 1 {
                    r.gpu.textures.withhold_results(true);
                }
                texture
            }
            State::R => {
                let texture = r.create_texture(&first).expect("create");
                if way == 1 {
                    update(r, texture);
                }
                publish(r);
                texture
            }
            State::PE => match way {
                0 | 1 => {
                    let fault = [Fault::OutOfMemory, Fault::BrokenTexture][way as usize];
                    arm_fault(FaultPoint::Make, fault);
                    r.create_texture(&first).expect("accepted")
                }
                _ => {
                    let texture = r.create_texture(&first).expect("create");
                    publish(r);
                    arm_fault(FaultPoint::ApplyAfterWrite, Fault::Validation);
                    update(r, texture);
                    texture
                }
            },
            State::F => {
                let texture = State::PE.reach(r, other, way);
                publish(r);
                texture
            }
            State::D => {
                let from = [State::P, State::R, State::F][way as usize];
                let texture = from.reach(r, other, 0);
                r.destroy_texture(texture).expect("destroy");
                texture
            }
            State::X => other.create_texture(&first).expect("create"),
        }
    }
}

/// Cách vẽ (cột của bảng 2.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum How {
    Fits,
    EmptySource(PixelRegion),
    Tight,
    Hidden(Hidden),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hidden {
    EmptyRect,
    NotFinite,
    Opacity,
    OffTarget,
    Clipped,
}

/// Chỗ đặt ảnh.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Root,
    Segment,
    Clip,
    Viewport,
    /// Clip trong segment trong viewport.
    Nested,
}

impl Place {
    fn in_viewport(self) -> bool {
        matches!(self, Place::Viewport | Place::Nested)
    }

    /// Danh sách có `image` ở chỗ này. `image.rect` tính theo gốc của đích; `clip` là clip của chỗ đặt có clip.
    fn list(self, mut image: ImagePrimitive, clip: Rect) -> DisplayList {
        const CORNER: f32 = 2.0;
        let clipped = |content: DisplayList, clip: Rect| {
            let mut list = DisplayList::new();
            list.push_clip(ClipGroup::new(ClipShape::Rect(clip), content).expect("clip"));
            list
        };
        let segment = |content: DisplayList| {
            let mut list = DisplayList::new();
            list.push_segment(SegmentPrimitive::new(SegmentKey(7), content));
            list
        };
        let viewport = |content: DisplayList| {
            let mut list = DisplayList::new();
            list.push_viewport(ViewportPrimitive::new(
                rect(CORNER, CORNER, 12.0, 12.0),
                Color::BLACK,
                content,
            ));
            list
        };
        let moved = |r: Rect| {
            rect(
                r.origin.x - CORNER,
                r.origin.y - CORNER,
                r.size.width,
                r.size.height,
            )
        };
        if self.in_viewport() {
            image.rect = moved(image.rect);
        }
        let content = list_of(&[image]);
        match self {
            Place::Root => content,
            Place::Segment => segment(content),
            Place::Clip => clipped(content, clip),
            Place::Viewport => viewport(content),
            Place::Nested => viewport(segment(clipped(content, moved(clip)))),
        }
    }
}

const SIDE: u32 = 16;
/// Đích của ảnh trong ma trận: [4, 12)².
const DEST: Rect = Rect::new(Point::new(4.0, 4.0), Size::new(8.0, 8.0));

/// S1–S4: mọi ô của bảng 2.1 (`model.cell`), mọi cách tới mỗi trạng thái, ở năm chỗ đặt, `R` tắt và bật: vẽ hay không
/// (theo pixel), `images_skipped`, `over_budget`, `render` trả gì; và ảnh chết không làm khung sau hỏng toàn khung.
#[test]
fn image_draw_matrix_matches_the_contract() {
    let _watchdog = crate::gpu::test_watchdog();
    let area = Size::new(SIDE as f32, SIDE as f32);
    let hows = [
        How::Fits,
        How::EmptySource(PixelRegion {
            x: 4,
            y: 0,
            width: 9,
            height: 4,
        }),
        How::EmptySource(PixelRegion {
            x: 0,
            y: 1,
            width: 4,
            height: 0,
        }),
        How::Tight,
        How::Hidden(Hidden::EmptyRect),
        How::Hidden(Hidden::NotFinite),
        How::Hidden(Hidden::Opacity),
        How::Hidden(Hidden::OffTarget),
        How::Hidden(Hidden::Clipped),
    ];
    let mut cells = 0;
    for retained in [false, true] {
        let (Some(mut r), Some(mut other)) = (renderer_with(retained, Msaa::Off), renderer())
        else {
            return;
        };
        for (state, ways) in STATES {
            for way in 0..ways {
                for place in [
                    Place::Root,
                    Place::Segment,
                    Place::Clip,
                    Place::Viewport,
                    Place::Nested,
                ] {
                    for how in hows {
                        let has_clip = matches!(place, Place::Clip | Place::Nested);
                        if how == How::Hidden(Hidden::Clipped) && !has_clip {
                            continue;
                        }
                        let case = format!("{state:?}/{way} {how:?} {place:?} R={retained}");
                        let texture = state.reach(&mut r, &mut other, way);
                        let mut image = ImagePrimitive::new(texture, DEST);
                        let mut clip = rect(3.0, 3.0, 10.0, 10.0);
                        match how {
                            How::Fits | How::Tight => {}
                            How::EmptySource(source) => image.source = Some(source),
                            How::Hidden(Hidden::EmptyRect) => image.rect.size.width = 0.0,
                            How::Hidden(Hidden::NotFinite) => image.rect.origin.x = f32::NAN,
                            How::Hidden(Hidden::Opacity) => image.opacity = f32::NAN,
                            How::Hidden(Hidden::OffTarget) => image.rect.origin.x = 40.0,
                            How::Hidden(Hidden::Clipped) => clip = rect(12.0, 3.0, 2.0, 10.0),
                        }
                        let list = place.list(image, clip);
                        if how == How::Tight {
                            // Ảnh trả về, instance ghép của viewport nếu có, và instance của ảnh: thiếu đúng một byte.
                            let instances = 64 * (1 + u64::from(place.in_viewport()));
                            let bytes = u64::from(SIDE * SIDE * 4) + instances - 1;
                            r.set_budget(ResourceBudget::new(1 << 30, bytes));
                        }
                        let before = skipped(&r);
                        let result = r.render(&list, area, 1.0, Color::BLACK, None);
                        let after = skipped(&r);
                        r.set_budget(ResourceBudget::default());
                        let counted = (after.0 - before.0, after.1 - before.1);
                        let (drawn, expected) = match (how, state.drawable()) {
                            (How::Hidden(_), _) => (false, (0, 0)),
                            (How::Fits, true) => (true, (0, 0)),
                            (How::Tight, true) => (false, (1, 1)),
                            _ => (false, (1, 0)),
                        };
                        assert_eq!(counted, expected, "{case}");
                        if expected.1 > 0 {
                            assert!(matches!(result, Err(Error::Budget(_))), "{case}");
                        } else {
                            let output = result.unwrap_or_else(|e| panic!("{case}: {e}"));
                            check_solid(&output, drawn, &case);
                            if how == How::Fits {
                                // S4: khung sau cùng danh sách không hỏng toàn khung vì ảnh chết. Lần vẽ thêm đầu tiên
                                // tách khỏi danh sách và ngân sách của ca trước.
                                for _ in 0..2 {
                                    r.render(&list, area, 1.0, Color::BLACK, None)
                                        .unwrap_or_else(|e| panic!("{case}: {e}"));
                                }
                                assert_eq!(r.last_damage().full, None, "{case}");
                            }
                        }
                        if state != State::D {
                            let owner = if state == State::X {
                                &mut other
                            } else {
                                &mut r
                            };
                            owner.destroy_texture(texture).expect("destroy");
                        }
                        cells += 1;
                    }
                }
            }
        }
    }
    // Mỗi cách: 8 kiểu vẽ ở năm chỗ, thêm "ngoài clip" ở hai chỗ có clip.
    assert_eq!(cells, 2 * 16 * (8 * 5 + 2));
}

/// Ảnh ra có [`DEST`] màu [`TEXEL`] (`drawn`) hay toàn nền đen.
fn check_solid(output: &Image, drawn: bool, case: &str) {
    for y in 0..SIDE {
        for x in 0..SIDE {
            let inside = (4..12).contains(&x) && (4..12).contains(&y);
            let want = if drawn && inside {
                TEXEL
            } else {
                [0, 0, 0, 255]
            };
            let got = output.pixel(x, y);
            let near = got.iter().zip(want).all(|(g, w)| g.abs_diff(w) <= 1);
            assert!(near, "{case}: ({x}, {y}) = {got:?}, cần {want:?}");
        }
    }
}

// --- I10: tham chiếu CPU ----------------------------------------------------------------------------------------------

/// Texture của tham chiếu: texel premultiplied tuyến tính, từ đúng byte được tải lên.
struct Texels {
    width: u32,
    height: u32,
    rgba: Vec<[f64; 4]>,
}

impl Texels {
    fn new(image: &DecodedImage) -> Self {
        let upload = upload_pixels(image).expect("upload");
        let rgba = upload
            .bytes()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&[r, g, b, a]| {
                let [r, g, b] = [r, g, b].map(|c| srgb_to_linear(f64::from(c) / 255.0));
                [r, g, b, f64::from(a) / 255.0]
            })
            .collect();
        Self {
            width: image.width(),
            height: image.height(),
            rgba,
        }
    }
}

/// Mẫu của một trục ở pixel `p`: hai texel và trọng số texel thứ hai. `None`: `Nearest` quá gần ngưỡng để so (G4).
fn axis(
    (source, texels): (u32, u32),
    (start, pixels): (f64, f64),
    sampling: ImageSampling,
    p: u32,
) -> Option<(u32, u32, f64)> {
    let (first, len) = (f64::from(source), f64::from(texels));
    let t = first + (f64::from(p) + 0.5 - start) * len / pixels;
    match sampling {
        ImageSampling::Nearest => {
            let biased = t + 1.0 / 256.0;
            if (biased - biased.round()).abs() < 1.0 / 1024.0 {
                return None;
            }
            let texel = biased.floor().clamp(first, first + len - 1.0) as u32;
            Some((texel, texel, 0.0))
        }
        ImageSampling::Linear => {
            let u = t.clamp(first + 0.5, first + len - 0.5) - 0.5;
            let low = u.floor();
            let last = source + texels - 1;
            Some((low as u32, (low as u32 + 1).min(last), u - low))
        }
    }
}

/// Mẫu premultiplied tuyến tính đã nhân opacity ở pixel `(x, y)` trong đích, và sai số cho phép mỗi kênh: trọng số lọc của
/// phần cứng có 8 bit phân số mỗi trục, nên lệch tối đa 1/256 biên độ của bốn texel mỗi trục.
fn sample(
    texels: &Texels,
    image: &ImagePrimitive,
    (origin, size): ([f64; 2], [f64; 2]),
    (x, y): (u32, u32),
) -> Option<([f64; 4], [f64; 4])> {
    let source = image.source.unwrap_or(PixelRegion {
        x: 0,
        y: 0,
        width: texels.width,
        height: texels.height,
    });
    let across = axis(
        (source.x, source.width),
        (origin[0], size[0]),
        image.sampling,
        x,
    )?;
    let down = axis(
        (source.y, source.height),
        (origin[1], size[1]),
        image.sampling,
        y,
    )?;
    let at = |x: u32, y: u32| texels.rgba[(y * texels.width + x) as usize];
    let corners = [
        at(across.0, down.0),
        at(across.1, down.0),
        at(across.0, down.1),
        at(across.1, down.1),
    ];
    let opacity = f64::from(image.opacity);
    let mut color = [0.0; 4];
    let mut slack = [0.0; 4];
    for c in 0..4 {
        let [a, b, d, e] = corners.map(|corner| corner[c]);
        let top = a + (b - a) * across.2;
        let bottom = d + (e - d) * across.2;
        let range = a.max(b).max(d).max(e) - a.min(b).min(d).min(e);
        color[c] = (top + (bottom - top) * down.2) * opacity;
        slack[c] = range * opacity * 2.0 / 256.0 + 1e-4;
    }
    Some((color, slack))
}

/// Texel lẫn lộn: đục, trong suốt và alpha lẻ; `opaque`: chỉ đục.
fn mixed(width: u32, height: u32, opaque: bool) -> DecodedImage {
    let rgba = (0..width * height)
        .flat_map(|i| {
            let alpha = [255, 0, 40, 128, 200, 254, 90][(i % 7) as usize];
            let alpha = if opaque { 255 } else { alpha };
            [
                (i * 37) as u8,
                (i * 91) as u8,
                255_u32.wrapping_sub(i * 13) as u8,
                alpha,
            ]
        })
        .collect();
    DecodedImage::from_rgba8(width, height, rgba).expect("image")
}

/// V11, G2, G3: mọi pixel của ảnh bằng công thức `f64` độc lập, ở bốn scale, hai cách lấy mẫu, cả texture và một vùng,
/// texture đục và có alpha, opacity 1 và 0,4, có và không có clip, trên nền đục và nền trong suốt.
#[test]
fn image_pixels_match_the_cpu_reference() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let source = PixelRegion {
        x: 2,
        y: 1,
        width: 5,
        height: 4,
    };
    let area = rect(3.3, 2.6, 21.0, 13.7);
    let clip = rect(6.0, 5.0, 11.0, 9.0);
    let (mut compared, mut near_ties) = (0_u32, 0_u32);
    for opaque in [true, false] {
        let pixels = mixed(9, 7, opaque);
        let texels = Texels::new(&pixels);
        let texture = r.create_texture(&pixels).expect("create");
        for scale in [1.0_f32, 1.25, 1.5, 2.0] {
            for sampling in [ImageSampling::Linear, ImageSampling::Nearest] {
                for source in [None, Some(source)] {
                    for (opacity, clipped) in [(1.0, false), (0.4, false), (0.4, true)] {
                        for clear in [Color::WHITE, TRANSPARENT] {
                            let mut image = ImagePrimitive::new(texture, area)
                                .with_sampling(sampling)
                                .with_opacity(opacity);
                            image.source = source;
                            let mut list = list_of(&[image]);
                            if clipped {
                                let group = ClipGroup::new(ClipShape::Rect(clip), list);
                                list = DisplayList::new();
                                list.push_clip(group.expect("clip"));
                            }
                            let output = r
                                .render(&list, Size::new(28.0, 20.0), scale, clear, None)
                                .expect("render");
                            let case = format!("{image:?} scale {scale} clip {clipped} {clear:?}");
                            let clip = clipped.then_some(clip);
                            let (same, near) = compare_with_reference(
                                &output,
                                (&texels, &image),
                                (area, clip, scale),
                                clear,
                                &case,
                            );
                            compared += same;
                            near_ties += near;
                        }
                    }
                }
            }
        }
    }
    println!("MEASURED image reference: {compared} pixel, {near_ties} bỏ qua gần ngưỡng");
    assert!(near_ties * 100 < compared, "bỏ qua quá nhiều pixel");
}

/// Gốc làm tròn, cỡ làm tròn lên (G1), tính lại ở đây: `(gốc, cỡ)` theo pixel vật lý. Phần dư tới 1/256 px trên một
/// số nguyên là sai số `f32`, không tính (issue #240).
fn pixel_grid(r: Rect, scale: f32) -> ([f64; 2], [f64; 2]) {
    let start = [r.origin.x, r.origin.y].map(|v| f64::from((v * scale).round()));
    let size =
        [r.size.width, r.size.height].map(|v| (f64::from(v * scale) - 1.0 / 256.0).ceil().max(1.0));
    (start, size)
}

/// Cỡ của [`pixel_grid`] bỏ sai số `f32` như engine (issue #240).
#[test]
fn pixel_grid_ignores_f32_error_above_an_integer() {
    let r = Rect::new(Point::new(0.0, 0.0), crate::geometry::Size::new(25.0, 10.0));
    assert_eq!(pixel_grid(r, 1.2), ([0.0, 0.0], [30.0, 12.0]));
}

/// So mọi pixel của `output` (một ảnh `image` ở `area`, trong `clip` nếu có) với tham chiếu; panic ở pixel đầu tiên lệch.
/// Trả số pixel đã so và số pixel bỏ qua vì gần ngưỡng của `Nearest`.
fn compare_with_reference(
    output: &Image,
    (texels, image): (&Texels, &ImagePrimitive),
    (area, clip, scale): (Rect, Option<Rect>, f32),
    clear: Color,
    case: &str,
) -> (u32, u32) {
    let inside = |(start, size): ([f64; 2], [f64; 2]), x: u32, y: u32| {
        let p = [f64::from(x), f64::from(y)];
        (0..2).all(|i| p[i] >= start[i] && p[i] < start[i] + size[i])
    };
    let dest = pixel_grid(area, scale);
    let clip = clip.map(|clip| pixel_grid(clip, scale));
    let (mut compared, mut near_ties) = (0, 0);
    for y in 0..output.height {
        for x in 0..output.width {
            let visible = inside(dest, x, y) && clip.is_none_or(|clip| inside(clip, x, y));
            let expected = if visible {
                sample(texels, image, dest, (x, y))
            } else {
                Some(([0.0; 4], [0.0; 4]))
            };
            let Some(expected) = expected else {
                near_ties += 1;
                continue;
            };
            compared += 1;
            let got = output.pixel(x, y);
            if let Err(why) = matches_reference(got, expected, clear) {
                panic!("{case}: ({x}, {y}) = {got:?}: {why}");
            }
        }
    }
    (compared, near_ties)
}

/// G1–G4 (I27): 600 ảnh ngẫu nhiên, seed cố định, so với tham chiếu CPU `f64`: cỡ texture, vùng nguồn (kể cả tràn mép
/// texture), đích lẻ (kể cả lọt ra ngoài đích vẽ), scale, opacity, cách lấy mẫu, clip và nền. Một phần tư số ca có tỉ lệ
/// nguyên trên lưới pixel (cỡ đích nguyên), gồm ảnh 1:1 phải đọc đúng tâm texel. Độ dời của `Nearest` do
/// [`nearest_bias_is_one_part_in_256`] giữ: ca ngẫu nhiên ở đây không đủ để bắt nó.
#[test]
fn random_images_match_the_cpu_reference() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    const TARGET: Size = Size::new(32.0, 24.0);
    let (mut compared, mut near_ties) = (0_u32, 0_u32);
    // Số ca: vùng nguồn tràn texture, đích lọt ra ngoài đích vẽ, clip cắt đích, tỉ lệ nguyên.
    let mut covered = [0_u32; 4];
    for seed in 0..600_u64 {
        let mut rng = Rng::new(seed ^ 0x127);
        // Số thực đều trong `[low, high)`, bước 1/1000 của khoảng.
        let between = |rng: &mut Rng, low: f32, high: f32| {
            low + (high - low) * rng.below(1000) as f32 / 1000.0
        };
        let (width, height) = (1 + rng.below(16) as u32, 1 + rng.below(16) as u32);
        let pixels = mixed(width, height, rng.chance(1, 2));
        let texels = Texels::new(&pixels);
        let texture = r.create_texture(&pixels).expect("create");
        let source = rng.chance(2, 3).then(|| {
            let (x, y) = (
                rng.below(width as usize) as u32,
                rng.below(height as usize) as u32,
            );
            PixelRegion {
                x,
                y,
                width: 1 + rng.below(width as usize) as u32,
                height: 1 + rng.below(height as usize) as u32,
            }
        });
        // Tham chiếu tự kẹp vùng vào texture, không dùng mã sản phẩm.
        let clamped = source.map(|s| PixelRegion {
            width: s.width.min(width - s.x),
            height: s.height.min(height - s.y),
            ..s
        });
        covered[0] += u32::from(source != clamped);
        let exact = seed % 4 == 0;
        let (scale, area) = if exact {
            let scale = [1.0, 2.0][rng.below(2)];
            let (w, h) = clamped.map_or((width, height), |s| (s.width, s.height));
            // Cỡ đích nguyên, gốc trên lưới pixel. Nửa số ca: số texel x `factor` / 2 (0,5x tới 3x, gồm 1:1); nửa còn lại
            // cỡ bất kỳ tới 48 px.
            let factor = rng.chance(1, 2).then(|| 1 + rng.below(6) as u32);
            let [w, h] = [w, h].map(|v| match factor {
                Some(factor) => (v * factor).div_ceil(2) as f32 / scale,
                None => (1 + rng.below(48)) as f32 / scale,
            });
            let [x, y] = [0, 1].map(|_| (rng.below(24) as f32 - 8.0) / scale);
            (scale, rect(x, y, w, h))
        } else {
            let scale = between(&mut rng, 0.75, 2.5);
            let area = rect(
                between(&mut rng, -10.0, 28.0),
                between(&mut rng, -10.0, 20.0),
                between(&mut rng, 0.5, 40.0),
                between(&mut rng, 0.5, 30.0),
            );
            (scale, area)
        };
        covered[3] += u32::from(exact);
        let clip = rng.chance(1, 3).then(|| {
            rect(
                between(&mut rng, -4.0, 24.0),
                between(&mut rng, -4.0, 16.0),
                between(&mut rng, 1.0, 24.0),
                between(&mut rng, 1.0, 18.0),
            )
        });
        let sampling = [ImageSampling::Linear, ImageSampling::Nearest][rng.below(2)];
        let opacity = if rng.chance(1, 2) {
            1.0
        } else {
            between(&mut rng, 0.0, 1.0)
        };
        let clear = [Color::WHITE, TRANSPARENT][rng.below(2)];
        let mut image = ImagePrimitive::new(texture, area)
            .with_sampling(sampling)
            .with_opacity(opacity);
        image.source = source;
        let mut list = list_of(&[image]);
        if let Some(clip) = clip {
            let group = ClipGroup::new(ClipShape::Rect(clip), list);
            list = DisplayList::new();
            list.push_clip(group.expect("clip"));
        }
        let output = r.render(&list, TARGET, scale, clear, None).expect("render");
        let case =
            format!("hạt {seed}: {width}x{height} {image:?} scale {scale} clip {clip:?} {clear:?}");

        let (start, size) = pixel_grid(area, scale);
        let limit = [f64::from(output.width), f64::from(output.height)];
        covered[1] += u32::from((0..2).any(|i| start[i] < 0.0 || start[i] + size[i] > limit[i]));
        covered[2] += u32::from(clip.is_some_and(|clip| {
            let (from, len) = pixel_grid(clip, scale);
            (0..2).any(|i| from[i] > start[i] || from[i] + len[i] < start[i] + size[i])
        }));

        image.source = clamped;
        let (same, near) = compare_with_reference(
            &output,
            (&texels, &image),
            (area, clip, scale),
            clear,
            &case,
        );
        compared += same;
        near_ties += near;
        r.destroy_texture(texture).expect("destroy");
    }
    println!(
        "MEASURED random image reference: {compared} pixel, {near_ties} bỏ qua gần ngưỡng, ca {covered:?}"
    );
    assert!(near_ties * 100 < compared, "bỏ qua quá nhiều pixel");
    assert!(
        covered.iter().all(|&n| n >= 50),
        "thiếu loại ca: {covered:?}"
    );
}

/// Pixel `got` (sRGB, alpha thẳng) có phải ảnh `color` ± `slack` trên nền trắng đục hay nền trong suốt không.
fn matches_reference(
    got: [u8; 4],
    (color, slack): ([f64; 4], [f64; 4]),
    clear: Color,
) -> Result<(), String> {
    if clear == Color::WHITE {
        for c in 0..3 {
            let want = color[c] + 1.0 - color[3];
            let slack = slack[c] + slack[3];
            let code = |v: f64| linear_to_srgb(v.clamp(0.0, 1.0)) * 255.0;
            let (low, high) = (code(want - slack) - 1.0, code(want + slack) + 1.0);
            if !(low..=high).contains(&f64::from(got[c])) {
                return Err(format!("kênh {c} ngoài [{low:.2}, {high:.2}]"));
            }
        }
        return if got[3] == 255 {
            Ok(())
        } else {
            Err("nền đục mất alpha".into())
        };
    }
    let alpha = f64::from(got[3]) / 255.0;
    if (alpha - color[3]).abs() > slack[3] + 1.0 / 255.0 {
        return Err(format!("alpha, cần {:.4}", color[3]));
    }
    for c in 0..3 {
        // Hai lần làm tròn 8 bit (premultiplied, rồi thẳng), mỗi lần tối đa nửa mã, dốc nhất 0,009 mỗi mã.
        let premultiplied = srgb_to_linear(f64::from(got[c]) / 255.0) * alpha;
        if (premultiplied - color[c]).abs() > slack[c] + 0.014 {
            return Err(format!("kênh {c}, cần {:.4} premultiplied", color[c]));
        }
    }
    Ok(())
}

/// Shader dùng đúng độ dời 1/256 của `Nearest`, trên cả hai trục: tâm pixel hụt biên texel 1/258 thì sang texel sau, hụt
/// 1/254 thì không. Độ dời nhỏ hơn 1/258 hay lớn hơn 1/254 đều làm test đỏ.
#[test]
fn nearest_bias_is_one_part_in_256() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    // (số texel, số pixel, pixel, texel cần lấy): (51 + ½)·5/129 = 2 − 1/258; (11 + ½)·11/127 = 1 + ... − 1/254.
    for (texels, pixels, pixel, want) in [(5_u32, 129_u32, 51_u32, 2_u8), (11, 127, 11, 0)] {
        for vertical in [false, true] {
            let turn = |along, across| {
                if vertical {
                    (across, along)
                } else {
                    (along, across)
                }
            };
            let level = |texel: u8| 20 * (texel + 1);
            let (width, height) = turn(texels, 1);
            let rgba = (0..texels as u8)
                .flat_map(|i| [level(i), level(i), level(i), 255])
                .collect();
            let strip = DecodedImage::from_rgba8(width, height, rgba).expect("image");
            let texture = r.create_texture(&strip).expect("create");
            let (w, h) = turn(pixels, 1);
            let area = rect(0.0, 0.0, w as f32, h as f32);
            let image = ImagePrimitive::new(texture, area).with_sampling(ImageSampling::Nearest);
            let output = r
                .render(&list_of(&[image]), area.size, 1.0, Color::BLACK, None)
                .expect("render");
            let (x, y) = turn(pixel, 0);
            let got = output.pixel(x, y)[0];
            assert!(
                got.abs_diff(level(want)) <= 1,
                "{texels} texel ra {pixels} pixel, dọc {vertical}: {got}, cần texel {want}"
            );
        }
    }
}

// --- I14, I15: đếm ----------------------------------------------------------------------------------------------------

/// S4: ngân sách CPU vừa đúng `n` instance thì vẽ đủ; bớt một byte thì ảnh trên cùng bị bỏ, đếm một lần ở cả hai bộ đếm và
/// `render` trả `Error::Budget`; nới ngân sách thì vẽ lại đủ.
#[test]
fn image_over_budget_is_counted_and_reported() {
    let _watchdog = crate::gpu::test_watchdog();
    let area = Size::new(SIDE as f32, SIDE as f32);
    for retained in [false, true] {
        let Some(mut r) = renderer_with(retained, Msaa::Off) else {
            return;
        };
        let texture = r.create_texture(&solid(TEXEL)).expect("create");
        for n in 1..=3_u64 {
            let list = list_of(&vec![ImagePrimitive::new(texture, DEST); n as usize]);
            let exact = u64::from(SIDE * SIDE * 4) + 64 * n;
            let case = format!("{n} ảnh, R={retained}");
            for (bytes, over) in [(exact, 0), (exact - 1, 1), (u64::MAX, 0)] {
                r.set_budget(ResourceBudget::new(1 << 30, bytes));
                let before = skipped(&r);
                let result = r.render(&list, area, 1.0, Color::BLACK, None);
                let after = skipped(&r);
                assert_eq!(
                    (after.0 - before.0, after.1 - before.1),
                    (over, over),
                    "{case}, {bytes} byte"
                );
                match result {
                    Ok(output) => {
                        assert_eq!(over, 0, "{case}, {bytes} byte: phải là lỗi");
                        check_solid(&output, true, &case);
                    }
                    Err(e) => {
                        assert!(matches!(e, Error::Budget(_)), "{case}: {e}");
                        assert_eq!(over, 1, "{case}, {bytes} byte: {e}");
                    }
                }
            }
        }
    }
}

/// S4, D1: ảnh bị bỏ vì ngân sách làm khung đó và khung sau hỏng toàn khung. Khung bị bỏ không ghi hộp của ảnh, nên nếu
/// không thì khung sau (cùng danh sách, đủ ngân sách) vẽ lại ảnh mà damage rỗng.
#[test]
fn image_dropped_for_budget_is_followed_by_a_full_redraw() {
    let _watchdog = crate::gpu::test_watchdog();
    for retained in [false, true] {
        let Some(mut r) = renderer_with(retained, Msaa::Off) else {
            return;
        };
        let case = format!("R={retained}");
        let texture = r.create_texture(&solid(TEXEL)).expect("create");
        let list = list_of(&[ImagePrimitive::new(texture, DEST)]);
        check_solid(&draw(&mut r, &list, &case), true, &case);

        r.set_budget(ResourceBudget::new(
            1 << 30,
            u64::from(SIDE * SIDE * 4) + 63,
        ));
        let result = r.render(&list, AREA, 1.0, Color::BLACK, None);
        assert!(matches!(result, Err(Error::Budget(_))), "{case}");
        assert_eq!(r.last_damage().full, Some(FullReason::Dropped), "{case}");

        r.set_budget(ResourceBudget::new(1 << 30, u64::MAX));
        check_solid(&draw(&mut r, &list, &case), true, &case);
        assert_eq!(
            r.last_damage().full,
            Some(FullReason::PreviousDropped),
            "{case}"
        );
    }
}

/// D1, D2: texture đổi chỉ làm hỏng chỗ của chính ảnh dùng nó. Ảnh ở gốc đổi thì hộp của viewport đứng cạnh không
/// hỏng, và ngược lại.
#[test]
fn texture_change_damages_only_the_places_that_use_it() {
    let _watchdog = crate::gpu::test_watchdog();
    for retained in [false, true] {
        let Some(mut r) = renderer_with(retained, Msaa::Off) else {
            return;
        };
        let outer = r.create_texture(&solid(OLD)).expect("create");
        let inner = r.create_texture(&solid(OLD)).expect("create");
        let mut list = list_of(&[ImagePrimitive::new(outer, rect(0.0, 0.0, 2.0, 2.0))]);
        list.push_viewport(ViewportPrimitive::new(
            rect(4.0, 4.0, 8.0, 8.0),
            Color::BLACK,
            list_of(&[ImagePrimitive::new(inner, rect(0.0, 0.0, 8.0, 8.0))]),
        ));
        draw(&mut r, &list, "khung đầu");

        for (texture, want, name) in [
            (outer, PixelBox::new(0, 0, 2, 2), "ảnh ở gốc"),
            (inner, PixelBox::new(3, 3, 13, 13), "ảnh trong viewport"),
        ] {
            let case = format!("{name} R={retained}");
            r.update_texture(texture, (0, 0), &solid(TEXEL))
                .expect("update");
            draw(&mut r, &list, &case);
            assert_damage(&r, &[want.expect("box")], &case);
        }
    }
}

/// S3: khung vẽ lại vì atlas glyph đầy chỉ đếm ảnh bị bỏ của lần vẽ sau.
#[test]
fn atlas_redraw_counts_skipped_images_once() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let mut system = TextSystem::with_font_data(FONT.to_vec()).expect("font");
    let texture = r.create_texture(&solid(TEXEL)).expect("create");
    r.destroy_texture(texture).expect("destroy");
    let mut list = list_of(&[ImagePrimitive::new(texture, DEST); 3]);
    list.push_text(TextPrimitive::new(
        Point::new(20.0, 2.0),
        "Đ",
        Color::WHITE,
        TextStyle::new(14.0),
    ));
    r.gpu.fill_glyph_atlas();
    let before = skipped(&r);
    r.render(
        &list,
        Size::new(48.0, 32.0),
        1.0,
        Color::BLACK,
        Some(&mut system),
    )
    .expect("render");
    assert_eq!(r.gpu.attempt_draws.len(), 2, "khung phải được vẽ lại");
    assert_eq!(skipped(&r), (before.0 + 3, before.1));
}

// --- I16, I18 ---------------------------------------------------------------------------------------------------------

/// Ảnh ở vị trí lẻ, chồng nhau, có clip, hai cách lấy mẫu, vùng nguồn, alpha và opacity.
fn varied_scene(opaque: TextureHandle, alpha: TextureHandle) -> DisplayList {
    let mut list = list_of(&[
        ImagePrimitive::new(opaque, rect(1.3, 2.7, 25.5, 17.2)),
        ImagePrimitive::new(alpha, rect(10.6, 8.1, 30.0, 14.9)).with_opacity(0.7),
        ImagePrimitive::new(opaque, rect(-4.2, 15.0, 19.0, 30.0))
            .with_sampling(ImageSampling::Nearest)
            .with_source(PixelRegion {
                x: 3,
                y: 2,
                width: 4,
                height: 3,
            }),
    ]);
    let content = list_of(&[ImagePrimitive::new(alpha, rect(18.0, 3.0, 26.0, 26.0))
        .with_sampling(ImageSampling::Nearest)]);
    let clip = ClipShape::Rect(rect(20.4, 6.6, 13.3, 17.1));
    list.push_clip(ClipGroup::new(clip, content).expect("clip"));
    list
}

/// M1: `Msaa::X4` cho ảnh bằng `Off` từng byte; `Msaa::Auto` vẽ khung chỉ có ảnh ở 1 mẫu.
#[test]
fn image_msaa_equals_one_sample() {
    let _watchdog = crate::gpu::test_watchdog();
    let mut baseline: Option<Vec<Image>> = None;
    for (msaa, samples) in [(Msaa::Off, 1), (Msaa::Auto, 1), (Msaa::X4, 4)] {
        let Some(mut r) = renderer_with(false, msaa) else {
            return;
        };
        let opaque = r.create_texture(&mixed(9, 7, true)).expect("create");
        let alpha = r.create_texture(&mixed(9, 7, false)).expect("create");
        let list = varied_scene(opaque, alpha);
        let mut images = Vec::new();
        for scale in [1.0, 1.25, 1.5, 2.0] {
            for clear in [Color::rgb(0.2, 0.5, 0.8), TRANSPARENT] {
                let size = Size::new(48.0, 36.0);
                images.push(r.render(&list, size, scale, clear, None).expect("render"));
                assert_eq!(r.gpu.drawn_samples, [samples], "{msaa:?}");
            }
        }
        assert_eq!(skipped(&r), (0, 0));
        match &baseline {
            None => baseline = Some(images),
            Some(off) => {
                for (i, (a, b)) in off.iter().zip(&images).enumerate() {
                    assert!(
                        a == b,
                        "{msaa:?} khác Off ở ảnh {i}: {:?}",
                        a.max_channel_diff(b)
                    );
                }
            }
        }
    }
}

/// B1, P1 (phần đếm): 1.000 ảnh, 8 texture. Xếp nhóm theo texture: 8 lượt vẽ; xen kẽ: 1.000 lượt.
#[test]
fn image_batch_count_follows_texture_runs() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let textures: Vec<_> = (0..8_u8)
        .map(|i| {
            r.create_texture(&solid([i * 30, 9, 9, 255]))
                .expect("create")
        })
        .collect();
    let mut images = Vec::new();
    for grouped in [true, false] {
        let list = list_of(
            &(0..1000_usize)
                .map(|i| {
                    let texture = if grouped { i / 125 } else { i % 8 };
                    let at = rect((i % 40) as f32, (i / 40) as f32, 1.0, 1.0);
                    ImagePrimitive::new(textures[texture], at)
                })
                .collect::<Vec<_>>(),
        );
        let output = r
            .render(&list, Size::new(40.0, 25.0), 1.0, Color::BLACK, None)
            .expect("render");
        let stats = r.last_frame_stats();
        assert_eq!(stats.batches, if grouped { 8 } else { 1000 });
        assert_eq!(stats.instance_bytes, 64 * 1000);
        for i in 0..1000_u32 {
            let texture = if grouped { i / 125 } else { i % 8 };
            let red = output.pixel(i % 40, i / 40)[0];
            assert!(red.abs_diff(texture as u8 * 30) <= 1, "ảnh {i}: {red}");
        }
        images.push(output);
    }
    assert!(images[0] != images[1]);
}

// --- Damage theo texture (i3) -----------------------------------------------------------------------------------------

/// Màu của texture trước khi đổi.
const OLD: [u8; 4] = [20, 40, 220, 255];
const AREA: Size = Size::new(SIDE as f32, SIDE as f32);

/// Vẽ `list` lên đích [`SIDE`]² nền đen, phải thành công.
fn draw(r: &mut OffscreenRenderer, list: &DisplayList, case: &str) -> Image {
    r.render(list, AREA, 1.0, Color::BLACK, None)
        .unwrap_or_else(|e| panic!("{case}: {e}"))
}

/// Damage của khung vừa vẽ là đúng `want` (trước gộp), không toàn khung, và mọi hộp là do texture đổi.
fn assert_damage(r: &OffscreenRenderer, want: &[PixelBox], case: &str) {
    let damage = r.last_damage();
    assert_eq!((damage.full, &damage.raw[..]), (None, want), "{case}");
    let stats = r.last_frame_stats();
    let texture_rects = stats.resource_damage_rects as usize;
    assert_eq!(texture_rects, want.len(), "{case}");
    assert!(!stats.full_redraw, "{case}");
    assert_eq!(stats.damage_px, damage.px, "{case}");
}

/// Hộp phải hỏng khi texture của ảnh ở `place` đổi: hộp của ảnh, hoặc hộp ghép của viewport (nới 1 px).
fn dirty_box(place: Place) -> PixelBox {
    let (from, to) = if place.in_viewport() {
        (1, 15)
    } else {
        (4, 12)
    };
    PixelBox::new(from, from, to, to).expect("box")
}

const PLACES: [Place; 5] = [
    Place::Root,
    Place::Segment,
    Place::Clip,
    Place::Viewport,
    Place::Nested,
];

/// Danh sách có một ảnh `texture` ở `place`.
fn placed(place: Place, texture: TextureHandle) -> DisplayList {
    place.list(
        ImagePrimitive::new(texture, DEST),
        rect(3.0, 3.0, 10.0, 10.0),
    )
}

/// Việc xảy ra giữa hai khung (hàng của bảng 2.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Between {
    Nothing,
    Ready,
    Update,
    Failed,
    Destroy,
    UpdateThenEarlyError,
}

/// I20, D1, D2: mọi ô của bảng 2.2 (`model.change`), thêm chỗ đặt trong clip và lồng, `R` tắt và bật: damage đúng bằng hộp
/// phải hỏng, ảnh ra đúng, và khung sau đó lại rỗng.
#[test]
fn texture_damage_matches_the_contract() {
    let _watchdog = crate::gpu::test_watchdog();
    for retained in [false, true] {
        let Some(mut r) = renderer_with(retained, Msaa::Off) else {
            return;
        };
        for place in PLACES {
            for between in [
                Between::Nothing,
                Between::Ready,
                Between::Update,
                Between::Failed,
                Between::Destroy,
                Between::UpdateThenEarlyError,
            ] {
                let case = format!("{between:?} {place:?} R={retained}");
                let late = matches!(between, Between::Ready | Between::Failed);
                if between == Between::Failed {
                    // Hỏng muộn: vẽ được khi còn `Pending` (texture thật vẫn hợp lệ), kết quả tới sau khung.
                    arm_fault(FaultPoint::Make, Fault::OutOfMemory);
                }
                let first = if between == Between::Ready || between == Between::Nothing {
                    TEXEL
                } else {
                    OLD
                };
                let texture = r.create_texture(&solid(first)).expect("create");
                let list = placed(place, texture);
                r.gpu.textures.withhold_results(late);
                let before = draw(&mut r, &list, &case);
                r.gpu.textures.withhold_results(false);
                let middle = before.pixel(8, 8);
                let near = middle.iter().zip(first).all(|(a, b)| a.abs_diff(b) <= 1);
                assert!(near, "{case}: khung đầu phải vẽ ảnh, có {middle:?}");

                let update = |r: &mut OffscreenRenderer| {
                    r.update_texture(texture, (0, 0), &solid(TEXEL))
                        .expect("update");
                };
                match between {
                    Between::Nothing | Between::Ready | Between::Failed => {}
                    Between::Update => update(&mut r),
                    Between::Destroy => r.destroy_texture(texture).expect("destroy"),
                    Between::UpdateThenEarlyError => {
                        update(&mut r);
                        let none = Size::new(0.0, 0.0);
                        let early = r.render(&list, none, 1.0, Color::BLACK, None);
                        assert!(matches!(early, Err(Error::InvalidSize(_))), "{case}");
                    }
                }
                let reused = r.gpu.damage_reused();
                let after = draw(&mut r, &list, &case);
                let changed = !matches!(between, Between::Nothing | Between::Ready);
                let want = [dirty_box(place)];
                assert_damage(&r, if changed { &want } else { &[] }, &case);
                let gone = matches!(between, Between::Failed | Between::Destroy);
                check_solid(&after, !gone, &case);
                if place == Place::Segment {
                    assert_eq!(r.gpu.damage_reused() - reused, 1, "{case}: nhánh dùng lại");
                }

                let again = draw(&mut r, &list, &case);
                assert_damage(&r, &[], &case);
                assert!(after == again, "{case}");
                if between != Between::Destroy {
                    r.destroy_texture(texture).expect("destroy");
                }
            }
        }
    }
}

/// I21, V16, D1: ảnh đang hiện mà texture sang `Failed` (OOM hay validation, khi tạo hay khi cập nhật): khung sau là nền ở
/// chỗ của nó, đúng hộp của nó hỏng, và ảnh được đếm là bỏ ở mọi khung sau đó mà không làm hỏng gì thêm.
#[test]
fn failed_texture_returns_to_the_background() {
    let _watchdog = crate::gpu::test_watchdog();
    for retained in [false, true] {
        let Some(mut r) = renderer_with(retained, Msaa::Off) else {
            return;
        };
        for place in PLACES {
            for (point, fault) in [
                (FaultPoint::Make, Fault::OutOfMemory),
                (FaultPoint::Make, Fault::Validation),
                (FaultPoint::ApplyAfterWrite, Fault::OutOfMemory),
                (FaultPoint::ApplyAfterWrite, Fault::Validation),
            ] {
                let case = format!("{point:?} {fault:?} {place:?} R={retained}");
                r.gpu.textures.withhold_results(true);
                if point == FaultPoint::Make {
                    arm_fault(point, fault);
                }
                let texture = r.create_texture(&solid(TEXEL)).expect("accepted");
                let list = placed(place, texture);
                if point == FaultPoint::ApplyAfterWrite {
                    draw(&mut r, &list, &case);
                    arm_fault(point, fault);
                    r.update_texture(texture, (0, 0), &solid(TEXEL))
                        .expect("accepted");
                }
                let shown = draw(&mut r, &list, &case);
                check_solid(&shown, true, &case);

                r.gpu.textures.withhold_results(false);
                for damage in [&[dirty_box(place)][..], &[]] {
                    let before = skipped(&r);
                    let output = draw(&mut r, &list, &case);
                    assert_damage(&r, damage, &case);
                    check_solid(&output, false, &case);
                    assert_eq!(skipped(&r), (before.0 + 1, before.1), "{case}");
                }
                r.destroy_texture(texture).expect("destroy");
            }
        }
    }
}

/// I23, D3: mọi cách một lần thử lỗi trước khi vẽ, một hay nhiều lần, xen giữa các lần đổi: khung thành công kế tiếp vẫn
/// thấy mọi thay đổi. Lần thử ở mức `Off` thì bỏ bản ghi, nên khung ghi kế tiếp là toàn khung.
#[test]
fn texture_change_survives_a_failed_attempt() {
    let _watchdog = crate::gpu::test_watchdog();
    let size = |r: &mut OffscreenRenderer, list: &DisplayList| {
        r.render(list, Size::new(0.0, 4.0), 1.0, Color::BLACK, None)
    };
    let font = |r: &mut OffscreenRenderer, list: &DisplayList| {
        let mut list = list.clone();
        list.push_text(TextPrimitive::new(
            Point::new(1.0, 1.0),
            "a",
            Color::WHITE,
            TextStyle::new(8.0),
        ));
        r.render(&list, AREA, 1.0, Color::BLACK, None)
    };
    let budget = |r: &mut OffscreenRenderer, list: &DisplayList| {
        r.set_budget(ResourceBudget::new(1 << 30, 16));
        let result = r.render(list, AREA, 1.0, Color::BLACK, None);
        r.set_budget(ResourceBudget::default());
        result
    };
    type Attempt<'a> = &'a dyn Fn(&mut OffscreenRenderer, &DisplayList) -> Result<Image, Error>;
    let attempts: [(&str, Attempt<'_>); 3] =
        [("cỡ", &size), ("thiếu font", &font), ("ngân sách", &budget)];
    for retained in [false, true] {
        let Some(mut r) = renderer_with(retained, Msaa::Off) else {
            return;
        };
        for place in PLACES {
            for (name, attempt) in attempts {
                let case = format!("{name} {place:?} R={retained}");
                let texture = r.create_texture(&solid(OLD)).expect("create");
                let list = placed(place, texture);
                draw(&mut r, &list, &case);
                r.update_texture(texture, (0, 0), &solid([9, 9, 9, 255]))
                    .expect("update");
                assert!(attempt(&mut r, &list).is_err(), "{case}");
                assert!(attempt(&mut r, &list).is_err(), "{case}");
                r.update_texture(texture, (0, 0), &solid(TEXEL))
                    .expect("update");
                assert!(attempt(&mut r, &list).is_err(), "{case}");
                let output = draw(&mut r, &list, &case);
                assert_damage(&r, &[dirty_box(place)], &case);
                check_solid(&output, true, &case);

                r.update_texture(texture, (0, 0), &solid(OLD))
                    .expect("update");
                r.set_profile_level(ProfileLevel::Off);
                draw(&mut r, &list, &case);
                r.set_profile_level(ProfileLevel::Counters);
                draw(&mut r, &list, &case);
                assert!(r.last_damage().full.is_some(), "{case}: sau mức Off");
                assert_eq!(r.last_frame_stats().resource_damage_rects, 0, "{case}");
                r.destroy_texture(texture).expect("destroy");
            }
        }
    }
}

/// Lần thử lỗi SAU khi damage đã tính: nó đã dùng hết dấu của texture, nên khung kế tiếp có damage rỗng. Khung đó vẫn phải đi
/// đường F, dù đường C được phép: `R` Cũ vì lỗi scope. Đối chứng: bỏ việc đánh dấu Cũ thì chính khung đó chép `R` (C).
#[test]
fn a_failure_after_the_damage_is_followed_by_a_full_redraw() {
    use crate::gpu::{MUTATION, Mutation};

    let _watchdog = crate::gpu::test_watchdog();
    for place in [Place::Root, Place::Segment, Place::Clip] {
        for (mutation, want) in [
            (Mutation::None, RenderPath::RetainedFull),
            (Mutation::NoStaleOnScopeError, RenderPath::RetainedCopyOnly),
        ] {
            let case = format!("{place:?} {mutation:?}");
            let Some(mut r) = renderer_with(true, Msaa::Off) else {
                return;
            };
            r.gpu.path_caps = PathCaps {
                partial: false,
                copy_only: true,
            };
            let texture = r.create_texture(&solid(OLD)).expect("create");
            let list = placed(place, texture);
            draw(&mut r, &list, &case);
            draw(&mut r, &list, &case);
            let path = r.last_frame_stats().render_path;
            assert_eq!(path, Some(RenderPath::RetainedCopyOnly), "{case}: tiền đề");

            r.update_texture(texture, (0, 0), &solid(TEXEL))
                .expect("update");
            MUTATION.with(|c| c.set(mutation));
            OffscreenRenderer::force_scope_error();
            let _ = r.render(&list, AREA, 1.0, Color::BLACK, None);
            MUTATION.with(|c| c.set(Mutation::None));
            assert_damage(&r, &[dirty_box(place)], &case);

            let output = draw(&mut r, &list, &case);
            assert_damage(&r, &[], &case);
            let path = r.last_frame_stats().render_path;
            assert_eq!(path, Some(want), "{case}");
            check_solid(&output, true, &case);
        }
    }
}

/// Đường P và C chỉ đúng khi mọi pixel đổi nằm trong damage. Bật chúng cho sản phẩm (E-D3b) là một quyết định phải đi cùng
/// bằng chứng. Đổi mặc định của `PathCaps` mà chưa đủ các việc sau thì đỏ ở đây:
/// - đường P vẽ đúng vùng hỏng và xoá nền trong vùng đó (P của E-D3a vẽ lại cả danh sách lên nội dung cũ);
/// - lần thử lỗi SAU khi tính damage đã dùng hết dấu của texture: khung kế tiếp có damage rỗng dù `R` có thể còn ảnh cũ, nên
///   [`a_failure_after_the_damage_is_followed_by_a_full_redraw`] phải giữ xanh khi P cũng bật;
/// - [`texture_change_never_selects_the_copy_path`] và [`random_image_frames_match_a_full_redraw`] chạy với năng lực thật, ở
///   cả ảnh trong viewport;
/// - kế hoạch bỏ một nút (viewport, lớp, ô 3D) sau khi damage đã tính thì `R` không được giữ là Hợp lệ, và kế hoạch C bị từ chối
///   thì khung D thay nó vẽ đủ mọi nút: `content_lost_by_the_plan_is_never_copied`, `a_rejected_copy_plan_redraws_every_node`
///   (`scene3d_tests/damage_tests.rs`). Hai test đó mới chạy với lớp một tầng: PR #379 đổi cách vẽ lớp, nên gộp nó xong phải chạy
///   lại chúng và thêm ca cho mọi loại nút mới của nó; đường P phải lùi về F khi kế hoạch bỏ nút.
#[test]
fn partial_and_copy_paths_stay_off_until_they_are_proven() {
    let off = PathCaps {
        partial: false,
        copy_only: false,
    };
    assert_eq!(PathCaps::default(), off, "xem điều kiện ở đầu test này");
}

/// I25, V14, D1: `R` Hợp lệ và danh sách không đổi thì đường C được chọn (đối chứng: năng lực ép có hiệu lực); texture đổi,
/// hỏng hay bị huỷ thì không bao giờ C, và ảnh ra đúng. Đường P ép cũng được chọn khi cập nhật, với damage phủ ảnh. Ca
/// viewport: [`random_image_frames_match_a_full_redraw`] và [`texture_damage_matches_the_contract`].
#[test]
fn texture_change_never_selects_the_copy_path() {
    let _watchdog = crate::gpu::test_watchdog();
    let area = Size::new(64.0, 64.0);
    for place in [Place::Root, Place::Segment, Place::Clip] {
        for partial in [false, true] {
            for between in [Between::Update, Between::Failed, Between::Destroy] {
                // P giả của E-D3a vẽ lại cả danh sách lên `R` mà không xoá nền: chỉ đúng khi ảnh đục vẫn còn.
                if partial && between != Between::Update {
                    continue;
                }
                let case = format!("{between:?} {place:?} P={partial}");
                let Some(mut r) = renderer_with(true, Msaa::Off) else {
                    return;
                };
                r.gpu.path_caps = PathCaps {
                    partial,
                    copy_only: true,
                };
                let texture = r.create_texture(&solid(OLD)).expect("create");
                let list = placed(place, texture);
                let frame = |r: &mut OffscreenRenderer| {
                    let image = r
                        .render(&list, area, 1.0, Color::BLACK, None)
                        .unwrap_or_else(|e| panic!("{case}: {e}"));
                    (image, r.last_frame_stats().render_path)
                };
                let (shown, path) = frame(&mut r);
                assert_eq!(path, Some(RenderPath::RetainedFull), "{case}");
                let (copied, path) = frame(&mut r);
                assert_eq!(path, Some(RenderPath::RetainedCopyOnly), "{case}");
                assert!(shown == copied, "{case}");

                match between {
                    Between::Update => r
                        .update_texture(texture, (0, 0), &solid(TEXEL))
                        .expect("update"),
                    Between::Destroy => r.destroy_texture(texture).expect("destroy"),
                    _ => {
                        arm_fault(FaultPoint::ApplyAfterWrite, Fault::Validation);
                        r.update_texture(texture, (0, 0), &solid(TEXEL))
                            .expect("accepted");
                    }
                }
                let (after, path) = frame(&mut r);
                let want = if partial {
                    RenderPath::RetainedPartial
                } else {
                    RenderPath::RetainedFull
                };
                assert_eq!(path, Some(want), "{case}");
                assert_eq!(r.last_damage().raw, [dirty_box(place)], "{case}");
                let color = if between == Between::Update {
                    TEXEL
                } else {
                    [0, 0, 0, 255]
                };
                for (x, y) in [(4, 4), (8, 8), (11, 11)] {
                    let got = after.pixel(x, y);
                    let near = got.iter().zip(color).all(|(a, b)| a.abs_diff(b) <= 1);
                    assert!(near, "{case}: ({x}, {y}) = {got:?}");
                }
                assert_eq!(after.pixel(20, 20), [0, 0, 0, 255], "{case}");
                let (copied, path) = frame(&mut r);
                assert_eq!(path, Some(RenderPath::RetainedCopyOnly), "{case}");
                assert!(after == copied, "{case}");
            }
        }
    }
}

// --- I26: chuỗi ngẫu nhiên --------------------------------------------------------------------------------------------

/// Một trong hai bộ vẽ chạy cùng chuỗi việc: bộ được thử có `R`, ghi damage và được phép đi đường C; bộ
/// đối chiếu không có `R`, không ghi gì, luôn vẽ thẳng toàn bộ. Tay cầm khác nhau, nên mỗi bên có danh sách riêng.
struct Twin {
    r: OffscreenRenderer,
    textures: [TextureHandle; 2],
    lists: Vec<DisplayList>,
}

impl Twin {
    fn new(mut r: OffscreenRenderer) -> Self {
        let textures = [OLD, TEXEL].map(|c| r.create_texture(&solid(c)).expect("create"));
        let mut twin = Self {
            r,
            textures,
            lists: Vec::new(),
        };
        twin.rebuild();
        twin
    }

    /// Ba danh sách: ảnh ở gốc, trong segment, trong viewport (hai texture); đổi từ danh sách này sang danh sách kia thì
    /// phép so theo segment cũng làm việc. Segment của hai danh sách đầu là cùng một `Arc`.
    fn rebuild(&mut self) {
        let [a, b] = self.textures;
        let shared = std::sync::Arc::new(list_of(&[
            ImagePrimitive::new(b, rect(12.0, 1.0, 6.5, 5.0)).with_opacity(0.5),
            ImagePrimitive::new(a, rect(15.0, 3.0, 6.0, 6.0)),
        ]));
        let block = |images: &[ImagePrimitive]| {
            ViewportPrimitive::new(rect(2.0, 12.0, 14.0, 9.0), Color::BLACK, list_of(images))
        };
        let segment = || SegmentPrimitive::new(SegmentKey(1), std::sync::Arc::clone(&shared));
        let mut first = list_of(&[ImagePrimitive::new(a, rect(1.0, 1.0, 8.0, 8.0))]);
        first.push_segment(segment());
        let mut second = list_of(&[ImagePrimitive::new(b, rect(3.0, 2.0, 7.0, 7.0))]);
        second.push_segment(segment());
        second.push_viewport(block(&[ImagePrimitive::new(a, rect(1.0, 1.0, 5.0, 5.0))]));
        let mut third = DisplayList::new();
        third.push_viewport(block(&[
            ImagePrimitive::new(b, rect(6.0, 2.0, 6.0, 6.0)),
            ImagePrimitive::new(a, rect(0.0, 0.0, 4.0, 4.0)).with_opacity(0.0),
        ]));
        self.lists = vec![first, second, third];
    }
}

/// Pixel đầu tiên khác nhau giữa hai ảnh mà `mask` không phủ.
fn changed_outside(before: &Image, now: &Image, mask: &[bool]) -> Option<usize> {
    let (old, new) = (before.rgba.as_chunks::<4>().0, now.rgba.as_chunks::<4>().0);
    (0..mask.len()).find(|&i| old[i] != new[i] && !mask[i])
}

/// D1, D2, D3 trên mã thật, seed cố định: 40 chuỗi 60 việc (cập nhật, cập nhật hỏng, huỷ rồi tạo lại, giữ hay thả kết quả GPU,
/// lần thử lỗi, vẽ ở mức `Off`, vẽ). Mỗi khung bằng từng byte ảnh vẽ thẳng, và mọi pixel khác khung đã ghi trước đó nằm trong
/// damage. Không có gì có thể đổi thì damage rỗng.
#[test]
fn random_image_frames_match_a_full_redraw() {
    let _watchdog = crate::gpu::test_watchdog();
    let area = Size::new(24.0, 24.0);
    let (mut copies, mut texture_only, mut destroyed, mut quiet) = (0, 0, 0, 0);
    let (Some(r), Some(d)) = (renderer_with(true, Msaa::Off), renderer()) else {
        return;
    };
    let mut twins = [Twin::new(r), Twin::new(d)];
    twins[1].r.set_profile_level(ProfileLevel::Off);
    for seed in 0..40_u64 {
        let mut rng = Rng::new(seed ^ 0x1A6E);
        // Khung trước đã ghi: danh sách và ảnh. Texture có thể đổi từ đó; kết quả hỏng còn bị giữ.
        let mut last: Option<(usize, Image)> = None;
        let (mut touched, mut withheld, mut failing) = (true, false, false);
        let mut shown = 0;
        for step in 0..60 {
            let case = format!("hạt {seed} bước {step}");
            let slot = rng.below(2);
            let color = [rng.below(256) as u8, rng.below(256) as u8, 90, 255];
            let op = rng.below(12);
            match op {
                0 | 1 => {
                    let accepted = twins.each_mut().map(|t| {
                        let texture = t.textures[slot];
                        t.r.update_texture(texture, (0, 0), &solid(color)).is_ok()
                    });
                    assert_eq!(accepted[0], accepted[1], "{case}");
                    touched |= accepted[0];
                }
                2 => {
                    // Texture đã hỏng thì lời gọi bị từ chối và lỗi tiêm còn nguyên: chỉ tiêm khi nó còn nhận.
                    let status = twins[0].r.texture_info(twins[0].textures[slot]);
                    if matches!(status.expect("live").status, TextureStatus::Failed(_)) {
                        continue;
                    }
                    for t in &mut twins {
                        arm_fault(FaultPoint::ApplyAfterWrite, Fault::Validation);
                        t.r.update_texture(t.textures[slot], (0, 0), &solid(color))
                            .expect("accepted");
                    }
                    (touched, failing) = (true, true);
                }
                3 => {
                    for t in &mut twins {
                        t.r.destroy_texture(t.textures[slot]).expect("destroy");
                    }
                    if step % 2 == 0 {
                        // Một khung vẽ danh sách cũ với tay cầm chết, trước khi có danh sách mới.
                        twins[0].r.gpu.path_caps.copy_only = true;
                        let [now, direct] = twins.each_mut().map(|t| {
                            t.r.render(&t.lists[shown], area, 1.0, Color::BLACK, None)
                                .unwrap_or_else(|e| panic!("{case}: {e}"))
                        });
                        assert!(now == direct, "{case}: tay cầm chết khác ảnh vẽ thẳng");
                        if let Some((list, before)) = &last {
                            let damage = twins[0].r.last_damage();
                            let mask = damage_mask(&damage, (24, 24))
                                .unwrap_or_else(|e| panic!("{case}: {e}"));
                            let outside = changed_outside(before, &now, &mask);
                            assert_eq!(outside, None, "{case}: ngoài {:?}", damage.raw);
                            if *list == shown {
                                assert_eq!(damage.full, None, "{case}");
                                destroyed += u32::from(*before != now);
                            }
                        }
                    }
                    for t in &mut twins {
                        t.textures[slot] = t.r.create_texture(&solid(color)).expect("create");
                        t.rebuild();
                    }
                    (touched, last) = (true, None);
                }
                4 => {
                    withheld = !withheld;
                    for t in &mut twins {
                        t.r.gpu.textures.withhold_results(withheld);
                    }
                }
                5 => {
                    for t in &mut twins {
                        let none = Size::new(0.0, 0.0);
                        let early = t.r.render(&t.lists[shown], none, 1.0, Color::BLACK, None);
                        assert!(early.is_err(), "{case}");
                    }
                }
                6 => {
                    twins[0].r.set_profile_level(ProfileLevel::Off);
                    let [a, b] = twins.each_mut().map(|t| {
                        t.r.render(&t.lists[shown], area, 1.0, Color::BLACK, None)
                            .unwrap_or_else(|e| panic!("{case}: {e}"))
                    });
                    twins[0].r.set_profile_level(ProfileLevel::Counters);
                    assert!(a == b, "{case}: mức Off");
                    last = None;
                }
                _ => {
                    if rng.chance(1, 3) {
                        shown = rng.below(3);
                    }
                    twins[0].r.gpu.path_caps.copy_only = true;
                    let [now, direct] = twins.each_mut().map(|t| {
                        t.r.render(&t.lists[shown], area, 1.0, Color::BLACK, None)
                            .unwrap_or_else(|e| panic!("{case}: {e}"))
                    });
                    let r = &twins[0].r;
                    let stats = r.last_frame_stats();
                    assert!(
                        now == direct,
                        "{case}: {:?} khác ảnh vẽ thẳng",
                        stats.render_path
                    );
                    copies += u32::from(stats.render_path == Some(RenderPath::RetainedCopyOnly));
                    let damage = r.last_damage();
                    let mask =
                        damage_mask(&damage, (24, 24)).unwrap_or_else(|e| panic!("{case}: {e}"));
                    if let Some((list, before)) = &last {
                        let outside = changed_outside(before, &now, &mask);
                        assert_eq!(outside, None, "{case}: pixel đổi ngoài {:?}", damage.raw);
                        if *list == shown {
                            assert_eq!(damage.full, None, "{case}");
                            texture_only += u32::from(*before != now);
                            if !touched {
                                assert_eq!(damage.raw, [], "{case}");
                                quiet += 1;
                            }
                        }
                    }
                    last = Some((shown, now));
                    failing &= withheld;
                    touched = failing;
                }
            }
        }
        for t in &mut twins {
            t.r.gpu.textures.withhold_results(false);
        }
    }
    let counts = [copies, texture_only, destroyed, quiet];
    eprintln!("đường C, chỉ texture đổi, chỉ texture huỷ, không gì đổi: {counts:?}");
    assert!(
        copies > 50 && texture_only > 50 && destroyed > 20 && quiet > 50,
        "{counts:?}"
    );
}
