//! Ảnh (`Primitive::Image`, WP-IMG) trên adapter thật: bảng vẽ hay bỏ của `changes/WP-IMG.md` 2.1, pixel so với tham chiếu
//! CPU `f64`, ngân sách, vẽ lại vì atlas glyph đầy, MSAA và số lượt vẽ.

use super::*;
use crate::display_list::{
    ClipGroup, ClipShape, ImagePrimitive, ImageSampling, SegmentKey, SegmentPrimitive,
    TextPrimitive, ViewportPrimitive,
};
use crate::geometry::{Point, Rect};
use crate::gpu::damage_tests::FONT;
use crate::gpu::{Fault, FaultPoint, arm_fault};
use crate::graphics::texture::{PixelRegion, linear_to_srgb, srgb_to_linear, upload_pixels};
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
                            // Gốc làm tròn, cỡ làm tròn lên (G1), tính lại ở đây.
                            let grid = |r: Rect| {
                                let start = [r.origin.x, r.origin.y].map(|v| (v * scale).round());
                                let size =
                                    [r.size.width, r.size.height].map(|v| (v * scale).ceil());
                                (start.map(f64::from), size.map(f64::from))
                            };
                            let inside = |(start, size): ([f64; 2], [f64; 2]), x: u32, y: u32| {
                                let p = [f64::from(x), f64::from(y)];
                                (0..2).all(|i| p[i] >= start[i] && p[i] < start[i] + size[i])
                            };
                            for y in 0..output.height {
                                for x in 0..output.width {
                                    let visible = inside(grid(area), x, y)
                                        && (!clipped || inside(grid(clip), x, y));
                                    let expected = if visible {
                                        sample(&texels, &image, grid(area), (x, y))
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
                        }
                    }
                }
            }
        }
    }
    println!("MEASURED image reference: {compared} pixel, {near_ties} bỏ qua gần ngưỡng");
    assert!(near_ties * 100 < compared, "bỏ qua quá nhiều pixel");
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
