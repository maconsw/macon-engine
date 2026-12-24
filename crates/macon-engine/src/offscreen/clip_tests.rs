//! Clip bo góc (`ClipShape::RoundedRect`, WP-CLIP c2) trên adapter thật: mọi loại lệnh, mép so với hình bo góc, hình trên
//! lưới, damage khi đổi bán kính, thiếu ngân sách và vòng đời buffer. Golden ở `tests/clip.rs`.
//!
//! Mỗi test vẽ ở 1 mẫu trước. Phần 4 mẫu theo `changes/WP-CLIP.md` 7.4: ca mà MẶT NẠ cắt chạy trên mọi adapter, kể cả
//! adapter lọt scissor, vì pixel lọt vẫn nhân mặt nạ của chính nó.

use std::sync::Arc;

use super::*;
use crate::display_list::{
    ClipGroup, ClipShape, ImagePrimitive, PathPrimitive, RectPrimitive, SegmentKey,
    SegmentPrimitive, TextPrimitive, ViewportPrimitive,
};
use crate::geometry::{Point, Rect};
use crate::gpu::MAPPED_BYTES;
use crate::gpu::damage_tests::FONT;
use crate::gpu::msaa_probe_tests::scissor_probe::{Verdict, line, probe_scissor};
use crate::graphics::clip_ref::{ShapePx, center};
use crate::graphics::effect::BoxShadow;
use crate::graphics::gradient::{GradientStop, LinearGradient, Paint, Spread};
use crate::graphics::path::FillRule;
use crate::graphics::texture::{linear_to_srgb, srgb_to_linear};
use crate::text::TextStyle;

use super::path_tests::polygon;

/// Font chỉ có emoji màu (CBDT).
const EMOJI: &[u8] = include_bytes!("../../tests/fonts/MaconTestEmoji.ttf");

const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];
const AREA: Size = Size::new(64.0, 56.0);
const PAGE: Color = Color::rgb(0.2, 0.45, 0.7);
const INK: Color = Color::rgb(0.95, 0.75, 0.1);
/// Hình clip chung của các ca (dp): lệch lưới ở mọi scale.
const CARD: [f32; 4] = [8.3, 7.6, 46.4, 38.9];
const RADIUS: f32 = 13.0;

fn renderer(retained: bool, msaa: Msaa) -> Option<OffscreenRenderer> {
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

fn rect([x, y, w, h]: [f32; 4]) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

fn fill(area: [f32; 4], color: Color) -> RectPrimitive {
    RectPrimitive::new(rect(area), color)
}

fn only(primitive: RectPrimitive) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(primitive);
    list
}

fn clipped(shape: ClipShape, content: DisplayList) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_clip(ClipGroup::new(shape, content).expect("clip"));
    list
}

fn rounded(area: [f32; 4], radius: f32, content: DisplayList) -> DisplayList {
    clipped(ClipShape::rounded_rect(rect(area), radius), content)
}

/// Vẽ phải thành công; trả ảnh và bộ đếm của lần thử.
fn draw(
    r: &mut OffscreenRenderer,
    list: &DisplayList,
    (size, scale, clear): (Size, f32, Color),
    text: Option<&mut TextSystem>,
) -> (Image, FrameWork) {
    let level = ProfileLevel::Counters;
    let (result, work) = r.render_attempt(1, level, list, size, scale, clear, text, &Instant::now);
    assert!(result.is_ok(), "render: {:?}", result.as_ref().err());
    (result.expect("đã khẳng định ở trên"), work)
}

/// Kết quả dò scissor 4 mẫu trên device của `r`.
fn verdict(r: &OffscreenRenderer) -> Verdict {
    let _gpu = crate::gpu::lock_gpu();
    probe_scissor(&r.gpu.core.device, &r.gpu.core.queue, FORMAT).verdict
}

/// `below + (above − below) · m` ở tuyến tính, theo mã sRGB: một lệnh nhân mặt nạ `m`.
fn masked(below: [u8; 4], above: [u8; 4], m: f64) -> [f64; 3] {
    std::array::from_fn(|c| {
        let linear = |code: u8| srgb_to_linear(f64::from(code) / 255.0);
        let (b, a) = (linear(below[c]), linear(above[c]));
        linear_to_srgb(b + (a - b) * m) * 255.0
    })
}

/// Một lệnh của mỗi loại, mực phủ qua ít nhất một góc của [`CARD`].
fn kinds(r: &mut OffscreenRenderer) -> Vec<(&'static str, DisplayList)> {
    let wide = [2.0, 2.0, 60.0, 52.0];
    let stops = vec![
        GradientStop::new(0.0, Color::rgb(0.9, 0.3, 0.2)),
        GradientStop::new(1.0, Color::rgb(0.9, 0.8, 0.3)),
    ];
    let ramp = LinearGradient::new(
        Point::new(0.0, 0.0),
        Point::new(64.0, 0.0),
        stops,
        Spread::Clamp,
    )
    .expect("gradient");
    let clear = Color::new(0.0, 0.0, 0.0, 0.0);
    let shadow = |spread| BoxShadow::new(Point::new(0.0, 0.0), 3.0, INK).with_spread(spread);
    let text = |s: &str, size: f32| {
        let mut list = DisplayList::new();
        list.push_text(TextPrimitive::new(
            Point::new(1.0, -6.0),
            s,
            INK,
            TextStyle::new(size),
        ));
        list
    };
    let mut path = DisplayList::new();
    path.push_path(PathPrimitive::fill(
        polygon(&[[1.0, 3.0], [62.0, 1.0], [60.0, 54.0], [3.0, 52.0]]),
        FillRule::NonZero,
        INK,
    ));
    let pixels = DecodedImage::from_rgba8(1, 1, vec![240, 190, 40, 255]).expect("image");
    let texture = r.create_texture(&pixels).expect("texture");
    let mut image = DisplayList::new();
    image.push_image(ImagePrimitive::new(texture, rect(wide)));
    let mut viewport = DisplayList::new();
    viewport.push_viewport(ViewportPrimitive::new(
        rect(wide),
        Color::rgb(0.8, 0.2, 0.3),
        only(fill([0.0, 0.0, 30.0, 60.0], INK)),
    ));
    vec![
        ("hình", only(fill(wide, INK))),
        (
            "gradient",
            only(fill(wide, INK).with_paint(Paint::Linear(ramp))),
        ),
        (
            "bóng ngoài",
            only(fill([20.0, 20.0, 24.0, 16.0], clear).with_shadow(shadow(16.0))),
        ),
        (
            "bóng trong",
            only(fill(wide, clear).with_inner_shadow(shadow(18.0))),
        ),
        ("chữ", text("HM", 60.0)),
        ("chữ màu", text("😀", 60.0)),
        ("path", path),
        ("ảnh", image),
        ("viewport", viewport),
    ]
}

/// T10 (V3): mỗi loại lệnh trong clip bo góc cho đúng `nền + (không clip − nền) · M` ở MỌI pixel, ở 1 và 4 mẫu. Mỗi loại
/// phải có pixel bị cắt hẳn, pixel mép và pixel giữ nguyên, nên một pipeline quên mặt nạ là đỏ.
#[test]
fn every_primitive_kind_is_clipped() {
    let _watchdog = crate::gpu::test_watchdog();
    for msaa in [Msaa::Off, Msaa::X4] {
        let Some(mut r) = renderer(false, msaa) else {
            return;
        };
        let mut plain = TextSystem::with_font_data(FONT.to_vec()).expect("font");
        let mut emoji = TextSystem::with_font_data(EMOJI.to_vec()).expect("font");
        for (name, content) in kinds(&mut r) {
            for scale in SCALES {
                let case = format!("{name}, {msaa:?}, {scale}");
                let text = if name == "chữ màu" {
                    &mut emoji
                } else {
                    &mut plain
                };
                let frame = (AREA, scale, PAGE);
                let (empty, _) = draw(&mut r, &DisplayList::new(), frame, None);
                let (whole, _) = draw(&mut r, &content, frame, Some(text));
                let list = rounded(CARD, RADIUS, content.clone());
                let (got, _) = draw(&mut r, &list, frame, Some(text));
                let shape = ShapePx::from_dp(CARD, RADIUS, scale);
                let (mut gone, mut edge, mut kept) = (0, 0, 0);
                for y in 0..got.height {
                    for x in 0..got.width {
                        let m = shape.mask(center(i64::from(x), i64::from(y)));
                        let (b, a) = (empty.pixel(x, y), whole.pixel(x, y));
                        let p = got.pixel(x, y);
                        let want = masked(b, a, m);
                        for c in 0..3 {
                            assert!(
                                (f64::from(p[c]) - want[c]).abs() <= 2.0,
                                "{case} ({x},{y}): {p:?}, cần {want:?}, M = {m}"
                            );
                        }
                        if (0..3).any(|c| a[c].abs_diff(b[c]) > 20) {
                            gone += usize::from(m == 0.0);
                            edge += usize::from(m > 0.2 && m < 0.8);
                            kept += usize::from(m == 1.0);
                        }
                    }
                }
                assert!(
                    gone > 0 && edge > 0 && kept > 0,
                    "{case}: cảnh không chạm góc ({gone}, {edge}, {kept})"
                );
            }
        }
        assert_eq!(r.gpu.clip.created(), 8, "{msaa:?}: mỗi loại một pipeline");
    }
}

/// T11 (V1): hình phủ kín trong clip bo góc bằng chính `RectPrimitive` bo góc cùng cỡ, lệch tối đa 1 mã.
#[test]
fn rounded_clip_matches_a_rounded_rect_edge() {
    let _watchdog = crate::gpu::test_watchdog();
    for msaa in [Msaa::Off, Msaa::X4] {
        let Some(mut r) = renderer(false, msaa) else {
            return;
        };
        for scale in SCALES {
            for (area, radius) in [
                (CARD, RADIUS),
                (CARD, 0.0),
                ([10.0, 9.0, 31.0, 31.0], 99.0),
                ([4.7, 20.1, 52.3, 9.4], 4.0),
            ] {
                let frame = (AREA, scale, PAGE);
                let inside = only(fill([0.0, 0.0, 64.0, 56.0], INK));
                let (got, _) = draw(&mut r, &rounded(area, radius, inside), frame, None);
                let (want, _) = draw(&mut r, &only(fill(area, INK).rounded(radius)), frame, None);
                let diff = got.max_channel_diff(&want);
                assert!(
                    diff.is_some_and(|d| d <= 1),
                    "{msaa:?}, {scale}, {area:?} r {radius}: lệch {diff:?}"
                );
            }
        }
    }
}

/// T11, ca mặt nạ `f32` dương NGOÀI hộp (V5, 7.4): scissor phải cắt hẳn hàng `y = 3` và cột `x = 3`. Adapter lọt scissor ở
/// 4 mẫu: các pixel đó nằm giữa nền và nền ghép với độ phủ `2^-9`, sai thêm tối đa 1 mã.
#[test]
fn a_mask_outside_the_box_is_cut_by_the_scissor() {
    let _watchdog = crate::gpu::test_watchdog();
    let size = Size::new(16.0, 16.0);
    let side = 32_763.994;
    assert_eq!(side, 32_764.0 - 3.0 / 512.0);
    for msaa in [Msaa::Off, Msaa::X4] {
        let Some(mut r) = renderer(false, msaa) else {
            return;
        };
        let list = rounded(
            [4.0, 4.0, side, side],
            0.0,
            only(fill([0.0, 0.0, 16.0, 16.0], Color::WHITE)),
        );
        let (got, _) = draw(&mut r, &list, (size, 1.0, Color::BLACK), None);
        assert_eq!(r.gpu.clip.created(), 1, "ca này phải đi qua mặt nạ");
        let limit = if msaa == Msaa::Off {
            0.0
        } else {
            match verdict(&r) {
                Verdict::Clean => 0.0,
                Verdict::KnownLeak => {
                    masked([0; 4], [255; 4], f64::from(2.0_f32.powi(-9)))[0] + 1.0
                }
                Verdict::Other(detail) => panic!("scissor 4 mẫu lệch kiểu lạ: {detail}"),
            }
        };
        let mut leaked = 0;
        for (y, x) in (0..16).flat_map(|y| (0..16).map(move |x| (y, x))) {
            let p = got.pixel(x, y)[0];
            if x >= 5 && y >= 5 {
                assert_eq!(p, 255, "({x},{y})");
            } else if x < 4 || y < 4 {
                let edge = x == 3 || y == 3;
                let limit = if edge { limit } else { 0.0 };
                assert!(f64::from(p) <= limit, "{msaa:?} ({x},{y}): {p} > {limit}");
                leaked += usize::from(p > 0);
            }
        }
        line(&format!(
            "MEASURED clip-mask-outside-box {msaa:?} leaked={leaked} limit={limit:.2}"
        ));
    }
}

/// T12 (V2): bán kính 0 trên lưới pixel cho đúng ảnh, đúng byte instance và số lượt vẽ của `ClipShape::Rect`, không tạo
/// pipeline có clip. Cả hai bên chỉ dùng scissor nên phần 4 mẫu so được trên mọi adapter.
#[test]
fn zero_radius_on_grid_equals_rect_clip() {
    let _watchdog = crate::gpu::test_watchdog();
    for msaa in [Msaa::Off, Msaa::X4] {
        let Some(mut r) = renderer(false, msaa) else {
            return;
        };
        for scale in SCALES {
            let area = [8.0, 4.0, 40.0, 36.0];
            let content = || only(fill([1.0, 1.0, 60.0, 50.0], INK).rounded(9.0));
            let frame = (AREA, scale, PAGE);
            let soft = draw(&mut r, &rounded(area, 0.0, content()), frame, None);
            let hard = clipped(ClipShape::Rect(rect(area)), content());
            let hard = draw(&mut r, &hard, frame, None);
            assert!(soft.0 == hard.0, "{msaa:?} {scale}: ảnh khác");
            let counts = |w: &FrameWork| (w.instance_bytes, w.batches, w.buffers_created);
            assert_eq!(counts(&soft.1), counts(&hard.1), "{msaa:?} {scale}");
        }
        assert_eq!(r.gpu.clip.created(), 0, "{msaa:?}");
    }
}

/// T08 (V7), phần bộ đếm: list không có clip bo góc không tạo pipeline, buffer hay byte nào của clip bo góc. Phần ảnh là
/// phép A/B `rt1_ab` với `main` (`changes/WP-CLIP-baseline.md`).
#[test]
fn lists_without_rounded_clips_are_unchanged() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(false, Msaa::Off) else {
        return;
    };
    let content = || only(fill([1.0, 1.0, 60.0, 50.0], INK));
    let mut list = content();
    list.push_clip(ClipGroup::new(ClipShape::Rect(rect(CARD)), content()).expect("clip"));
    let (_, work) = draw(&mut r, &list, (AREA, 1.0, PAGE), None);
    assert_eq!(
        (work.instance_bytes, work.buffers_created, work.batches),
        (128, 1, 2)
    );
    assert_eq!(r.gpu.clip.created(), 0);
}

/// Segment dùng chung `Arc` trong một clip bo góc.
fn card_with(content: &Arc<DisplayList>, radius: f32) -> DisplayList {
    let mut inner = DisplayList::new();
    inner.push_segment(SegmentPrimitive::new(SegmentKey(5), Arc::clone(content)));
    rounded([8.0, 8.0, 40.0, 32.0], radius, inner)
}

/// T13: cùng `Arc`, cùng hộp, chỉ bán kính đổi: damage khác rỗng, và ảnh giữ `R` bằng ảnh vẽ mới từng byte. Khung không đổi
/// thì damage rỗng.
#[test]
fn radius_change_damages_an_unchanged_segment() {
    let _watchdog = crate::gpu::test_watchdog();
    let (Some(mut kept), Some(mut fresh)) = (renderer(true, Msaa::Off), renderer(false, Msaa::Off))
    else {
        return;
    };
    let content = Arc::new(only(fill([0.0, 0.0, 64.0, 56.0], INK)));
    let frame = (AREA, 1.0, PAGE);
    let mut last = None;
    for (step, radius) in [12.0, 12.0, 4.0, 4.0, 15.5].into_iter().enumerate() {
        let list = card_with(&content, radius);
        let (a, _) = draw(&mut kept, &list, frame, None);
        let (b, _) = draw(&mut fresh, &list, frame, None);
        assert!(a == b, "khung {step}: ảnh giữ R khác ảnh vẽ mới");
        let damage = kept.last_damage();
        if let Some(last) = last {
            assert!(damage.full.is_none(), "khung {step}: {:?}", damage.full);
            assert_eq!(damage.px > 0, last != radius, "khung {step}: damage");
        }
        last = Some(radius);
    }
    let sharp = draw(&mut fresh, &card_with(&content, 0.0), frame, None).0;
    let round = draw(&mut fresh, &card_with(&content, 12.0), frame, None).0;
    assert!(sharp != round, "đối chứng: bán kính phải thấy được");
}

/// T14: thiếu đúng 1 byte cho bản ghi clip thì `Error::Budget`, đếm một lần; đủ byte thì vẽ được.
#[test]
fn rounded_clip_over_budget_is_reported() {
    let _watchdog = crate::gpu::test_watchdog();
    // Ảnh đọc về, rồi bản ghi clip (256 B, xin trước) và một hình (64 B). Hình bị bỏ cũng tăng `over_budget`, nên chỉ
    // `rects_dropped` phân biệt ca thiếu cho bản ghi với ca thiếu cho hình.
    let pixels = 64 * 56 * 4;
    let content = Arc::new(only(fill([0.0, 0.0, 64.0, 56.0], INK)));
    let list = card_with(&content, 12.0);
    for retained in [false, true] {
        let Some(mut r) = renderer(retained, Msaa::Off) else {
            return;
        };
        for (bytes, over, rects) in [(256 + 64, 0, 0), (255, 1, 0), (256 + 63, 1, 1)] {
            r.set_budget(ResourceBudget::new(1 << 30, pixels + bytes));
            let before = r.resource_stats().diagnostics;
            let result = r.render(&list, AREA, 1.0, PAGE, None);
            let after = r.resource_stats().diagnostics;
            assert_eq!(
                (
                    after.over_budget - before.over_budget,
                    after.rects_dropped - before.rects_dropped
                ),
                (over, rects),
                "R={retained}, {bytes} byte"
            );
            match result {
                Ok(_) => assert_eq!(over, 0, "R={retained}, {bytes} byte: phải là lỗi"),
                Err(e) => {
                    assert!(matches!(e, Error::Budget(_)), "R={retained}: {e}");
                    assert_ne!(over, 0, "R={retained}, {bytes} byte: {e}");
                }
            }
        }
    }
}

/// T14, damage: cảnh tĩnh, ngân sách đủ, thiếu, đủ, đủ. Khung thiếu và khung ngay sau nó vẽ toàn khung (góc bo trở lại),
/// khung thứ tư không có damage.
#[test]
fn a_clip_lost_to_the_budget_comes_back_with_a_full_frame() {
    let _watchdog = crate::gpu::test_watchdog();
    let (Some(mut kept), Some(mut fresh)) = (renderer(true, Msaa::Off), renderer(false, Msaa::Off))
    else {
        return;
    };
    let content = Arc::new(only(fill([0.0, 0.0, 64.0, 56.0], INK)));
    let list = card_with(&content, 12.0);
    let want = draw(&mut fresh, &list, (AREA, 1.0, PAGE), None).0;
    let enough = 64 * 56 * 4 + 256 + 64;
    for (step, (bytes, ok, full, px)) in [
        (enough, true, true, true),
        (enough - 65, false, true, true),
        (enough, true, true, true),
        (enough, true, false, false),
    ]
    .into_iter()
    .enumerate()
    {
        kept.set_budget(ResourceBudget::new(1 << 30, bytes));
        let result = kept.render(&list, AREA, 1.0, PAGE, None);
        assert_eq!(result.is_ok(), ok, "khung {step}: {:?}", result.err());
        if let Ok(image) = result {
            assert!(image == want, "khung {step}: ảnh khác ảnh vẽ mới");
        }
        let damage = kept.last_damage();
        assert_eq!(damage.full.is_some(), full, "khung {step}");
        assert_eq!(damage.px > 0, px, "khung {step}");
    }
}

/// T17: 300 khung đổi bán kính mỗi khung, ba tập, một viewport có clip: mỗi khung thêm đúng một buffer mỗi pass và 256 byte
/// mỗi bản ghi; từ khung 2 không tạo pipeline và phần giữ không tăng; ngân sách vừa đủ một khung thì khung nào cũng đủ.
#[test]
fn clip_buffers_do_not_accumulate() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(false, Msaa::Off) else {
        return;
    };
    let scene = |radius: Option<f32>| {
        let group = |area: [f32; 4], content: DisplayList| match radius {
            Some(radius) => rounded(area, radius, content),
            None => clipped(ClipShape::Rect(rect(area)), content),
        };
        let ink = || only(fill([0.0, 0.0, 64.0, 56.0], INK));
        let mut list = group([2.0, 2.0, 20.0, 20.0], ink());
        for part in [group([30.0, 2.0, 20.0, 20.0], ink()), {
            let mut viewport = DisplayList::new();
            viewport.push_viewport(ViewportPrimitive::new(
                rect([4.0, 28.0, 40.0, 24.0]),
                Color::WHITE,
                group([3.0, 3.0, 20.0, 16.0], ink()),
            ));
            viewport
        }] {
            for primitive in part.iter() {
                list.push(primitive.clone());
            }
        }
        list
    };
    let frame = (AREA, 1.0, PAGE);
    let (_, plain) = draw(&mut r, &scene(None), frame, None);
    assert_eq!(r.gpu.clip.created(), 0);
    // Đích và buffer đọc về, rồi byte instance của đúng một khung.
    let bytes = 64 * 56 * 4 + plain.instance_bytes + 3 * 256;
    r.set_budget(ResourceBudget::new(1 << 30, bytes));
    let mut held = None;
    for i in 0..300_u32 {
        let radius = 2.0 + i as f32 / 64.0;
        let (_, work) = draw(&mut r, &scene(Some(radius)), frame, None);
        assert_eq!(
            work.buffers_created,
            plain.buffers_created + 2,
            "khung {i}: buffer"
        );
        assert_eq!(
            work.instance_bytes,
            plain.instance_bytes + 3 * 256,
            "khung {i}: byte"
        );
        let now = (
            r.resource_stats().gpu_bytes_held,
            r.gpu.clip.created(),
            work.targets_created,
        );
        if i > 0 {
            assert_eq!(*held.get_or_insert(now), now, "khung {i}: phần giữ");
        }
    }
    // Hình và ghép viewport, đều ở 1 mẫu; clip trong viewport chỉ có hình.
    assert_eq!(r.gpu.clip.created(), 1);
}

/// #367: mỗi bản ghi clip chỉ ghi 96 byte mà shader đọc vào buffer, không ghi phần đệm tới bước 256. Cảnh P4: 200 thẻ.
#[test]
fn clip_records_write_only_the_bytes_the_shader_reads() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(false, Msaa::Off) else {
        return;
    };
    let mut written = |radius: Option<f32>| {
        let mut list = DisplayList::new();
        for i in 0..200_u8 {
            let (x, y) = (f32::from(i % 20) * 12.0, f32::from(i / 20) * 12.0);
            let area = [x, y, 10.0, 10.0];
            let content = only(fill(area, INK));
            let card = match radius {
                Some(radius) => rounded(area, radius, content),
                None => clipped(ClipShape::Rect(rect(area)), content),
            };
            for primitive in card.iter() {
                list.push(primitive.clone());
            }
        }
        let before = MAPPED_BYTES.get();
        let (_, work) = draw(&mut r, &list, (Size::new(240.0, 120.0), 1.0, PAGE), None);
        (MAPPED_BYTES.get() - before, work.instance_bytes)
    };
    let (plain, plain_size) = written(None);
    let (clip, clip_size) = written(Some(3.0));
    // Cỡ buffer (P3) không đổi: 256 byte mỗi bản ghi.
    assert_eq!(clip_size - plain_size, 200 * 256);
    assert_eq!(clip - plain, 200 * 96);
}
