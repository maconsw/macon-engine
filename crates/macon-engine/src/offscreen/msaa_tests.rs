//! Vẽ 4 mẫu offscreen (WP-MSAA b3, `changes/WP-MSAA.md` 3.3, 3.4, mục 5): đường D vẽ lớp chính vào MỘT attachment 4 mẫu của
//! pool rồi resolve vào đích 1 mẫu trong cùng pass; số pass, submit; đường lùi của kế hoạch; ảnh so với `Off`; clip. Khung có
//! viewport hoặc `R` (b5) có thêm `msaa_scene_tests`. Bật bằng cấu hình công khai (`OffscreenConfig::with_msaa`, b6).
//!
//! Test đơn vị của crate trên adapter phần mềm, như `submit_tests`. Mỗi test bật `test_watchdog` ở dòng đầu. Test clip
//! dò scissor 4 mẫu của chính device của bộ vẽ bằng phép dò dùng chung (`gpu::msaa_probe_tests::scissor_probe`) và bỏ
//! qua phần 4 mẫu theo đúng quy tắc 3.9 (`SKIPPED-CAPABILITY: msaa-scissor-leak`).

use super::msaa_random_tests::length_px;
use super::*;
use crate::display_list::{ClipGroup, ClipShape, RectPrimitive, TextPrimitive, ViewportPrimitive};
use crate::geometry::{Point, Rect};
use crate::gpu::damage_tests::FONT;
use crate::gpu::msaa_probe_tests::scissor_probe::{
    Leak, PixelRect, SRGB_RESOLVE, Verdict, classify_scene, line, probe_scissor,
};
use crate::gpu::{MSAA_SAMPLES, PlanFault, TargetDesc, TargetUsage};
use crate::graphics::effect::BoxShadow;
use crate::graphics::gradient::{GradientStop, LinearGradient, Paint, RadialGradient, Spread};
use crate::text::TextStyle;

const AREA: Size = Size::new(160.0, 96.0);
const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];
const BACKGROUND: Color = Color::rgb(0.12, 0.14, 0.18);

/// Bộ vẽ phần mềm; `samples` là số mẫu xin cho lớp chính.
fn renderer(samples: u32, retained: bool) -> Option<OffscreenRenderer> {
    let config = OffscreenConfig::new()
        .with_prefer_software(true)
        .with_retained_target(retained)
        .with_msaa(if samples == 1 { Msaa::Off } else { Msaa::X4 });
    // Các test dùng hàm này nói về đường F và ngân sách của nó; P và C có oracle riêng (`partial_tests`).
    match OffscreenRenderer::new(config) {
        Ok(mut renderer) => {
            renderer.gpu.path_caps = crate::gpu::PathCaps::default();
            Some(renderer)
        }
        Err(e @ Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
            eprintln!("SKIPPED: {e}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

/// Bộ vẽ 1 mẫu và bộ vẽ 4 mẫu.
fn pair(retained: bool) -> Option<(OffscreenRenderer, OffscreenRenderer)> {
    Some((renderer(1, retained)?, renderer(MSAA_SAMPLES, retained)?))
}

fn text_system() -> TextSystem {
    TextSystem::with_font_data(FONT.to_vec()).expect("font thử")
}

fn attempt(
    r: &mut OffscreenRenderer,
    level: ProfileLevel,
    list: &DisplayList,
    scale: f32,
    text: &mut TextSystem,
) -> (Image, FrameWork) {
    attempt_on(r, level, list, scale, BACKGROUND, text)
}

fn attempt_on(
    r: &mut OffscreenRenderer,
    level: ProfileLevel,
    list: &DisplayList,
    scale: f32,
    background: Color,
    text: &mut TextSystem,
) -> (Image, FrameWork) {
    let (result, work) = r.render_attempt(
        1,
        level,
        list,
        AREA,
        scale,
        background,
        Some(text),
        &Instant::now,
    );
    // Khẳng định trước khi lấy ảnh: lỗi validation của wgpu (vd. pipeline sai số mẫu, I-8) là đỏ ở `assert!` (kit
    // WP-MSAA), không ở `expect`.
    assert!(result.is_ok(), "render: {:?}", result.as_ref().err());
    (result.expect("đã khẳng định ở trên"), work)
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

fn stops(colors: &[Color]) -> Vec<GradientStop> {
    let last = (colors.len() - 1) as f32;
    colors
        .iter()
        .enumerate()
        .map(|(i, &c)| GradientStop::new(i as f32 / last, c))
        .collect()
}

/// Cảnh đường D dùng mọi pipeline của lớp chính trừ ghép viewport: hình đặc bo góc có viền, gradient tuyến tính và
/// xuyên tâm, bóng ngoài và trong, chữ.
pub(super) fn direct_scene() -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(
        RectPrimitive::new(rect(4.3, 4.6, 40.0, 24.0), Color::rgb(0.2, 0.5, 0.9))
            .rounded(7.0)
            .bordered(1.5, Color::rgb(0.95, 0.9, 0.3)),
    );
    let linear = LinearGradient::new(
        Point::new(50.0, 4.0),
        Point::new(90.0, 28.0),
        stops(&[Color::rgb(1.0, 0.2, 0.1), Color::rgb(0.1, 0.3, 1.0)]),
        Spread::Clamp,
    )
    .expect("gradient");
    list.push_rect(
        RectPrimitive::new(rect(50.0, 4.0, 40.0, 24.0), Color::WHITE)
            .rounded(4.0)
            .with_paint(Paint::Linear(linear)),
    );
    let radial = RadialGradient::new(
        Point::new(116.0, 16.0),
        18.0,
        stops(&[Color::WHITE, Color::rgb(0.1, 0.6, 0.3)]),
        Spread::Reflect,
    )
    .expect("gradient");
    list.push_rect(
        RectPrimitive::new(rect(96.5, 4.5, 40.0, 24.0), Color::WHITE)
            .with_paint(Paint::Radial(radial)),
    );
    list.push_rect(
        RectPrimitive::new(rect(12.0, 40.0, 36.0, 20.0), Color::rgb(0.9, 0.9, 0.95))
            .rounded(5.0)
            .with_shadow(BoxShadow::new(
                Point::new(2.0, 4.0),
                3.0,
                Color::new(0.0, 0.0, 0.0, 0.6),
            ))
            .with_inner_shadow(BoxShadow::new(
                Point::new(0.0, 1.0),
                2.0,
                Color::new(0.3, 0.0, 0.2, 0.5),
            )),
    );
    list.push_text(TextPrimitive::new(
        Point::new(60.0, 40.0),
        "Đặng Thị Hồng 4x",
        Color::WHITE,
        TextStyle::new(14.0),
    ));
    list
}

/// Cảnh có `m` viewport 12 × 12 dp trên một hình nền.
fn viewport_scene(m: usize) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        rect(0.0, 60.0, 30.0, 10.0),
        Color::WHITE,
    ));
    for i in 0..m {
        let mut content = DisplayList::new();
        content.push_rect(
            RectPrimitive::new(rect(2.0, 2.0, 6.0, 6.0), Color::rgb(1.0, 0.0, 0.0)).rounded(2.0),
        );
        list.push_viewport(ViewportPrimitive::new(
            rect(i as f32 * 15.0, 0.0, 12.0, 12.0),
            Color::rgb(0.0, 0.0, 1.0),
            content,
        ));
    }
    list
}

/// Byte ảnh của hai bộ vẽ phải bằng nhau: khung 1 mẫu của bộ vẽ 4 mẫu (I-7).
fn same(off: &Image, x4: &Image, what: &str) {
    assert_eq!((off.width, off.height), (x4.width, x4.height), "{what}");
    assert_eq!(
        off.max_channel_diff(x4),
        Some(0),
        "{what}: khác ảnh Off từng byte"
    );
}

/// Hai pixel của ảnh đọc về có thể do hai texel lệch nhau tối đa MỘT mã mỗi kênh không. Texel chứa màu đã nhân alpha;
/// `read_back` chia alpha (`straight_channel`) nên ở nền trong suốt một mã của texel thành nhiều mã trong ảnh. Nền đục:
/// texel là chính pixel của ảnh. Dùng chung với bộ ngẫu nhiên b8 (`msaa_random_tests`).
pub(super) fn one_texel_code_apart(a: [u8; 4], b: [u8; 4]) -> bool {
    a[3].abs_diff(b[3]) <= 1
        && (0..3).all(|c| {
            (0..=255_u8)
                .filter(|&code| straight_channel(code, a[3]) == a[c])
                .any(|code| {
                    (code.saturating_sub(1)..=code.saturating_add(1))
                        .any(|near| straight_channel(near, b[3]) == b[c])
                })
        })
}

/// So ảnh 4 mẫu với ảnh `Off`: mỗi pixel lệch tối đa một mã ở texel (trần của kế hoạch, 2.4 và 6.2; nguyên nhân ở
/// `x4_random_layers_match_off_within_one_texel_code`). Trả số pixel khác byte và lệch lớn nhất trong ảnh.
pub(super) fn close(off: &Image, x4: &Image, what: &str) -> (usize, u8) {
    assert_eq!((off.width, off.height), (x4.width, x4.height), "{what}");
    let (mut differing, mut max) = (0, 0);
    for y in 0..off.height {
        for x in 0..off.width {
            let (a, b) = (off.pixel(x, y), x4.pixel(x, y));
            if a == b {
                continue;
            }
            assert!(
                one_texel_code_apart(a, b),
                "{what}: pixel ({x}, {y}) lệch hơn một mã texel: Off {a:?}, 4 mẫu {b:?}"
            );
            differing += 1;
            max = (0..4).fold(max, |m, c| m.max(a[c].abs_diff(b[c])));
        }
    }
    (differing, max)
}

/// Adapter không có 4 mẫu ở định dạng đích (móc test; adapter thật nào cũng có): cấu hình `X4` là `Error::Unsupported` nêu
/// tên adapter và định dạng, ở offscreen và ở headless (khung đầu); `Off` không hỏi khả năng nên vẫn vẽ.
#[test]
fn x4_without_adapter_support_is_unsupported_and_off_still_draws() {
    use crate::headless::{HeadlessConfig, TimeMode, run};
    use crate::platform::{Context, PlatformEvent};

    struct OneFrame;
    impl crate::platform::App for OneFrame {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            match event {
                PlatformEvent::Resized { .. } => ctx.request_redraw(),
                PlatformEvent::RedrawRequested => {
                    ctx.clear(Color::WHITE);
                    ctx.exit();
                }
                _ => {}
            }
        }
    }
    /// Gỡ móc kể cả khi test đỏ.
    struct Unhook;
    impl Drop for Unhook {
        fn drop(&mut self) {
            OffscreenRenderer::pretend_no_msaa(false);
        }
    }

    let _watchdog = crate::gpu::test_watchdog();
    let Some(supported) = renderer(MSAA_SAMPLES, false) else {
        return;
    };
    let adapter = supported.adapter_name().to_owned();
    OffscreenRenderer::pretend_no_msaa(true);
    let _unhook = Unhook;
    let offscreen = |msaa| {
        let config = OffscreenConfig::new()
            .with_prefer_software(true)
            .with_msaa(msaa);
        OffscreenRenderer::new(config).map(|_| ())
    };
    let headless = |msaa| {
        let config = HeadlessConfig::new(AREA)
            .with_time(TimeMode::Virtual)
            .with_prefer_software(true)
            .with_max_events(100)
            .with_msaa(msaa);
        let mut frames = 0;
        run(config, OneFrame, |_| frames += 1).map(|()| frames)
    };
    assert_eq!(offscreen(Msaa::Off), Ok(()));
    assert_eq!(headless(Msaa::Off), Ok(1));
    for error in [offscreen(Msaa::X4), headless(Msaa::X4).map(|_| ())] {
        assert!(
            matches!(&error, Err(Error::Unsupported(detail))
                if detail.contains(&adapter) && detail.contains("Rgba8UnormSrgb")),
            "{error:?}"
        );
    }
}

/// Cổng b3: khung đi D ở 4 mẫu tạo đúng MỘT texture, là attachment 4 mẫu cỡ đích của pool, dùng lại nó ở khung sau, và
/// pass duy nhất của khung vẽ ở 4 mẫu; `Off` không tạo gì. Ảnh (đã resolve) khớp ảnh `Off`: nền đục, mỗi pixel lệch tối
/// đa 1/255 (`close`; home1 đo 0 pixel lệch).
#[test]
fn x4_draws_into_one_attachment_and_matches_off() {
    let _watchdog = crate::gpu::test_watchdog();
    let list = direct_scene();
    for scale in SCALES {
        let Some((mut off, mut x4)) = pair(false) else {
            return;
        };
        let (mut text_off, mut text_x4) = (text_system(), text_system());
        let physical = ((AREA.width * scale) as u32, (AREA.height * scale) as u32);
        for frame in 0..3 {
            let what = format!("scale {scale} khung {frame}");
            let (a, off_work) = attempt(
                &mut off,
                ProfileLevel::Counters,
                &list,
                scale,
                &mut text_off,
            );
            let (b, x4_work) = attempt(&mut x4, ProfileLevel::Counters, &list, scale, &mut text_x4);
            println!(
                "MEASURED msaa b3 scale={scale} frame={frame} off_created={} x4_created={} \
                 x4_peak_bytes={} x4_samples={:?}",
                off_work.targets_created,
                x4_work.targets_created,
                x4_work.transient_peak_bytes,
                x4.gpu.drawn_samples,
            );
            assert_eq!(off_work.targets_created, 0, "{what}: Off không có target");
            assert_eq!(
                x4_work.targets_created,
                u64::from(frame == 0),
                "{what}: số attachment tạo mới"
            );
            let targets: Vec<TargetDesc> = x4.gpu.msaa_targets();
            assert_eq!(targets.len(), 1, "{what}: {targets:?}");
            assert_eq!(
                (targets[0].size, targets[0].samples),
                (physical, MSAA_SAMPLES),
                "{what}"
            );
            let bytes = u64::from(physical.0) * u64::from(physical.1) * 4 * 4;
            assert_eq!(x4.gpu.pool_bytes(), (0, bytes, bytes), "{what}: byte pool");
            assert_eq!(x4_work.transient_peak_bytes, bytes, "{what}: đỉnh");
            let stats = x4.resource_stats();
            assert_eq!(
                (stats.viewport_textures, stats.viewport_textures_created),
                (0, 0),
                "{what}: attachment không tính là texture viewport"
            );
            assert_eq!(x4.gpu.drawn_samples, [MSAA_SAMPLES], "{what}");
            assert_eq!(off.gpu.drawn_samples, [1], "{what}");
            assert!(off.gpu.msaa_targets().is_empty(), "{what}");
            let (differing, max) = close(&a, &b, &what);
            println!("MEASURED msaa b3 image {what}: {differing} pixel khác Off, lệch {max}/255");
        }
    }
}

/// Nền trong suốt: pass 4 mẫu của lớp chính và của viewport resolve vào đích của nó bằng pipeline 4 mẫu (I-8), không có lỗi
/// wgpu và cho ảnh của `Off`. Nền trong suốt là cần thiết: ở nền đục, đích không được vẽ làm `debug_assert` của `read_back` ("nền
/// xoá đục") panic trước, và test không thấy được lỗi hay ảnh.
#[test]
fn x4_resolves_and_stays_valid_on_a_transparent_target() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some((mut off, mut x4)) = pair(false) else {
        return;
    };
    let (mut text_off, mut text_x4) = (text_system(), text_system());
    let clear = Color::new(0.0, 0.0, 0.0, 0.0);
    let level = ProfileLevel::Counters;
    for (what, list, samples) in [
        ("đường D, 4 mẫu", direct_scene(), vec![MSAA_SAMPLES]),
        ("viewport, 4 mẫu", viewport_scene(1), vec![MSAA_SAMPLES; 2]),
    ] {
        let (a, _) = attempt_on(&mut off, level, &list, 1.0, clear, &mut text_off);
        let (b, _) = attempt_on(&mut x4, level, &list, 1.0, clear, &mut text_x4);
        assert!(a.rgba.iter().any(|&v| v != 0), "{what}: ảnh Off trống");
        close(&a, &b, what);
        assert_eq!(x4.gpu.drawn_samples, samples, "{what}");
    }
}

/// I-2: số pass, submit, lô vẽ và byte instance không phụ thuộc số mẫu: khung D, khung có viewport và khung có `R`
/// (cả ba vẽ ở 4 mẫu thật), ở ba mức đo.
#[test]
fn x4_keeps_passes_and_submits() {
    let _watchdog = crate::gpu::test_watchdog();
    for (name, retained, list, passes, samples) in [
        ("đường D", false, direct_scene(), 1, vec![MSAA_SAMPLES]),
        (
            "4 viewport",
            false,
            viewport_scene(4),
            5,
            vec![MSAA_SAMPLES; 5],
        ),
        ("R", true, direct_scene(), 1, vec![MSAA_SAMPLES]),
    ] {
        let Some((mut off, mut x4)) = pair(retained) else {
            return;
        };
        let (mut text_off, mut text_x4) = (text_system(), text_system());
        for level in [
            ProfileLevel::Off,
            ProfileLevel::Counters,
            ProfileLevel::GpuTimings,
        ] {
            let (_, a) = attempt(&mut off, level, &list, 1.0, &mut text_off);
            let (_, b) = attempt(&mut x4, level, &list, 1.0, &mut text_x4);
            let counts = |w: &FrameWork| {
                (
                    w.passes,
                    w.submits,
                    w.batches,
                    w.instance_bytes,
                    w.buffers_created,
                    w.render_path,
                )
            };
            println!(
                "MEASURED msaa b3 counts scene=\"{name}\" level={level:?} off={:?} x4={:?} samples={:?}",
                counts(&a),
                counts(&b),
                x4.gpu.drawn_samples
            );
            assert_eq!(x4.gpu.drawn_samples, samples, "{name} {level:?}: số mẫu");
            assert_eq!(counts(&b), counts(&a), "{name} {level:?}");
            assert_eq!((b.passes, b.submits), (passes, 1), "{name} {level:?}");
        }
    }
}

/// 3.4: pass lớp chính bị `validate` từ chối ở khung 4 mẫu ⇒ bản phát hành lùi về D và 1 mẫu cho CẢ khung: kế hoạch lùi
/// không có attachment nào (đỉnh byte như `Off`), ảnh giống từng byte `Off`. Khung kế (không lỗi) lại vẽ 4 mẫu. Khung không
/// viewport, có viewport, và có `R`.
#[test]
fn x4_rejected_root_falls_back_to_one_sample() {
    let _watchdog = crate::gpu::test_watchdog();
    for (name, retained, list, passes) in [
        ("đường D", false, direct_scene(), 1),
        ("viewport", false, viewport_scene(2), 3),
        ("R", true, direct_scene(), 1),
    ] {
        let Some((mut off, mut x4)) = pair(retained) else {
            return;
        };
        let (mut text_off, mut text_x4) = (text_system(), text_system());
        let level = ProfileLevel::Counters;
        let (expected, off_work) = attempt(&mut off, level, &list, 1.0, &mut text_off);
        x4.gpu.plan_fault = Some(PlanFault::Root);
        let (image, work) = attempt(&mut x4, level, &list, 1.0, &mut text_x4);
        assert_eq!(x4.gpu.plan_fallbacks, 1, "{name}");
        assert_eq!(
            x4.gpu.drawn_samples,
            vec![1; passes],
            "{name}: kế hoạch lùi vẽ 1 mẫu"
        );
        assert_eq!(
            work.transient_peak_bytes, off_work.transient_peak_bytes,
            "{name}: kế hoạch lùi không có attachment"
        );
        same(&expected, &image, name);
        let (image, _) = attempt(&mut x4, level, &list, 1.0, &mut text_x4);
        assert_eq!(
            x4.gpu.drawn_samples,
            vec![MSAA_SAMPLES; passes],
            "{name}: khung kế vẽ 4 mẫu"
        );
        close(&expected, &image, name);
    }
}

/// 3.4: pass của MỘT viewport bị từ chối ⇒ chỉ viewport đó bị bỏ (như `Off` ở cùng lỗi); viewport còn lại và lớp chính giữ 4
/// mẫu, và attachment của cỡ không còn ai dùng không nằm lại trong kế hoạch (K10: kế hoạch lùi phải hợp lệ).
#[test]
fn x4_rejected_viewport_keeps_the_other_passes() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some((mut off, mut x4)) = pair(false) else {
        return;
    };
    let (mut text_off, mut text_x4) = (text_system(), text_system());
    // Viewport đầu có cỡ riêng, hai cái sau cùng cỡ.
    let mut list = DisplayList::new();
    list.push_viewport(ViewportPrimitive::new(
        rect(60.0, 20.0, 20.0, 10.0),
        Color::rgb(0.1, 0.7, 0.2),
        DisplayList::new(),
    ));
    for primitive in viewport_scene(2).iter() {
        list.push(primitive.clone());
    }
    let level = ProfileLevel::Counters;
    for r in [&mut off, &mut x4] {
        r.gpu.plan_fault = Some(PlanFault::FirstViewport);
    }
    let (a, _) = attempt(&mut off, level, &list, 1.0, &mut text_off);
    let (b, work) = attempt(&mut x4, level, &list, 1.0, &mut text_x4);
    assert_eq!(x4.gpu.plan_fallbacks, 1);
    assert_eq!(x4.gpu.drawn_samples, [MSAA_SAMPLES; 3]);
    let skipped = |r: &OffscreenRenderer| r.resource_stats().diagnostics.viewports_skipped;
    assert_eq!((skipped(&off), skipped(&x4)), (1, 1));
    let side = 12 * 12 * 4;
    assert_eq!(
        work.transient_peak_bytes,
        2 * side + 160 * 96 * 4 * 4,
        "đỉnh: hai texture viewport và attachment lớp chính"
    );
    close(&a, &b, "bỏ một viewport");
}

/// Atlas glyph đầy giữa khung: lần thử vẽ hai lần, CẢ HAI ở 4 mẫu (đọc từ texture thật của từng lần vẽ, kể cả lần bị
/// bỏ), mà chỉ tạo một attachment: lần vẽ lại vẽ vào đúng ô mà lần đầu đã được cấp. Ảnh giống `Off`.
#[test]
fn x4_redraw_after_a_full_atlas_reuses_the_attachment() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some((mut off, mut x4)) = pair(false) else {
        return;
    };
    let (mut text_off, mut text_x4) = (text_system(), text_system());
    let list = direct_scene();
    off.gpu.fill_glyph_atlas();
    x4.gpu.fill_glyph_atlas();
    let (a, off_work) = attempt(&mut off, ProfileLevel::Counters, &list, 1.0, &mut text_off);
    let (b, x4_work) = attempt(&mut x4, ProfileLevel::Counters, &list, 1.0, &mut text_x4);
    assert_eq!((off_work.passes, x4_work.passes), (2, 2), "hai lần vẽ");
    assert_eq!(x4_work.submits, 1);
    let samples = |r: &OffscreenRenderer| -> Vec<Vec<u32>> {
        let draws = r.gpu.attempt_draws.iter();
        draws
            .map(|passes| passes.iter().map(|pass| pass.samples).collect())
            .collect()
    };
    assert_eq!(samples(&off), [[1], [1]], "Off: hai lần vẽ");
    assert_eq!(
        samples(&x4),
        [[MSAA_SAMPLES], [MSAA_SAMPLES]],
        "cả lần vẽ bị bỏ lẫn lần vẽ lại ở 4 mẫu"
    );
    let slots: Vec<_> = x4.gpu.attempt_draws.iter().map(|d| d[0].slot).collect();
    assert!(slots[0].is_some(), "vẽ vào ô của pool: {slots:?}");
    assert_eq!(slots[0], slots[1], "lần vẽ lại dùng ô đã cấp");
    assert_eq!(x4_work.targets_created, 1, "một attachment cho hai lần vẽ");
    close(&a, &b, "vẽ lại vì atlas đầy");
}

// ---------------------------------------------------------------------------- ảnh 4 mẫu so với Off (2.4)

/// Số ô mỗi scale của bộ ngẫu nhiên, và cạnh ô (dp: biên ô rơi đúng biên pixel ở mọi scale).
const TILES: usize = 500;
const TILE_COLS: usize = 25;
const TILE: f32 = 24.0;
const CANVAS: Size = Size::new(600.0, 480.0);

/// PRNG tất định (xorshift64*), như các test ngẫu nhiên khác của crate.
struct Rng(u64);

impl Rng {
    fn unit(&mut self) -> f32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 40) as f32 / (1_u64 << 24) as f32
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }

    fn color(&mut self, alpha: f32) -> Color {
        Color::new(self.unit(), self.unit(), self.unit(), alpha)
    }
}

/// Một hình ngẫu nhiên trong ô gốc `(x, y)`: màu đặc, gradient, hay chỉ có bóng (nền trong suốt); bo góc, viền, alpha và
/// bóng ngẫu nhiên.
fn random_shape(rng: &mut Rng, x: f32, y: f32) -> RectPrimitive {
    let (w, h) = (rng.range(3.0, 20.0), rng.range(3.0, 20.0));
    let (left, top) = (
        x + rng.unit() * (TILE - 2.0 - w) + 1.0,
        y + rng.unit() * (TILE - 2.0 - h) + 1.0,
    );
    let alpha = if rng.unit() < 0.3 {
        1.0
    } else {
        rng.range(0.03, 1.0)
    };
    let mut shape = RectPrimitive::new(rect(left, top, w, h), rng.color(alpha));
    if rng.unit() < 0.6 {
        shape = shape.rounded(rng.range(0.0, 10.0));
    }
    if rng.unit() < 0.3 {
        let alpha = rng.unit();
        shape = shape.bordered(rng.range(0.25, 3.0), rng.color(alpha));
    }
    if rng.unit() < 0.3 {
        let (a, b) = (rng.range(0.2, 1.0), rng.range(0.2, 1.0));
        let gradient = LinearGradient::new(
            Point::new(left, top),
            Point::new(left + w, top + h),
            stops(&[rng.color(a), rng.color(b)]),
            Spread::Clamp,
        )
        .expect("gradient");
        shape = shape.with_paint(Paint::Linear(gradient));
    }
    if rng.unit() < 0.4 {
        let alpha = rng.range(0.05, 1.0);
        shape = shape.with_shadow(BoxShadow::new(
            Point::new(rng.range(-2.0, 2.0), rng.range(-2.0, 2.0)),
            rng.range(0.0, 3.0),
            rng.color(alpha),
        ));
    }
    shape
}

/// Mục 2.4, lệch của ảnh 4 mẫu so với `Off` khi không có clip: 2.000 ô ngẫu nhiên (1..3 hình chồng nhau: màu đặc, gradient,
/// bóng, bo góc, viền, alpha) ở 4 scale, nền đục và nền trong suốt. Mỗi pixel lệch tối đa MỘT mã ở texel của đích.
///
/// Nguyên nhân đo được trên llvmpipe (mục 10, b3), TRƯỚC issue #131: `rect.wgsl` khi đó lấy độ phủ từ varying nội suy
/// `local`; hai đường raster 1 và 4 mẫu nội suy nó theo hai cách làm tròn, lệch nhau tới cỡ `1e-4` px. Pixel mà giá trị sau
/// khi trộn nằm sát ranh làm tròn 8 bit thì rơi sang mã bên cạnh: một mã. Nền đục: texel là pixel của ảnh, lệch 1/255. Nền
/// trong suốt: `read_back` chia alpha, một mã của texel thành 2/255 trở lên khi alpha nhỏ; đó là 8 pixel lệch 2/255 của 2.4.
/// Gradient và bóng chỉ đọc `position.xy` và trường `flat` (giống nhau từng bit ở hai số mẫu) nên cảnh không có hình màu
/// đặc không lệch. Từ #131 `rect.wgsl` cũng chỉ đọc `position.xy` và trường `flat` (`changes/RECT-LOCAL-131.md`); trần một
/// mã vẫn giữ.
#[test]
fn x4_random_layers_match_off_within_one_texel_code() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some((mut off, mut x4)) = pair(false) else {
        return;
    };
    let mut rng = Rng(0x5eed_0b03_4a4a_0001);
    for scale in SCALES {
        let mut list = DisplayList::new();
        for i in 0..TILES {
            let (x, y) = ((i % TILE_COLS) as f32 * TILE, (i / TILE_COLS) as f32 * TILE);
            for _ in 0..1 + (rng.unit() * 3.0) as usize {
                list.push_rect(random_shape(&mut rng, x, y));
            }
        }
        for (name, clear) in [
            ("đục", BACKGROUND),
            ("trong suốt", Color::new(0.0, 0.0, 0.0, 0.0)),
        ] {
            let a = off.render(&list, CANVAS, scale, clear, None).expect("Off");
            let b = x4.render(&list, CANVAS, scale, clear, None).expect("4 mẫu");
            assert_eq!(x4.gpu.drawn_samples, [MSAA_SAMPLES]);
            assert_eq!(x4.last_frame_stats().effects_skipped, 0, "vẽ đủ hiệu ứng");
            let (differing, max) = close(&a, &b, &format!("scale {scale} nền {name}"));
            println!(
                "MEASURED msaa b3 random scale={scale} background=\"{name}\" pixels={} differing={differing} \
                 max_image_diff={max}",
                a.width * a.height
            );
            if clear.a == 1.0 {
                assert!(max <= 1, "nền đục: texel là pixel của ảnh");
            }
        }
    }
}

/// Như trên khi có hai lần resolve nối nhau (b5): mỗi viewport vẽ 25 ô ngẫu nhiên ở 4 mẫu, resolve vào texture của nó, rồi
/// được ghép (tint `1` và `0,5`) vào lớp chính 4 mẫu cùng các hình khác, resolve vào `R` rồi chép ra đích. Nền viewport đục
/// hay trong suốt. Mỗi pixel vẫn lệch `Off` tối đa một mã ở texel.
#[test]
fn x4_random_viewports_match_off_within_one_texel_code() {
    const SIDE: f32 = TILE * 5.0;
    let _watchdog = crate::gpu::test_watchdog();
    let Some((mut off, mut x4)) = pair(true) else {
        return;
    };
    let mut rng = Rng(0x5eed_0b05_4a4a_0001);
    for scale in SCALES {
        let mut list = DisplayList::new();
        for v in 0..20 {
            let mut content = DisplayList::new();
            for i in 0..25 {
                let (x, y) = ((i % 5) as f32 * TILE, (i / 5) as f32 * TILE);
                for _ in 0..1 + (rng.unit() * 3.0) as usize {
                    content.push_rect(random_shape(&mut rng, x, y));
                }
            }
            let alpha = if v % 2 == 0 { 1.0 } else { rng.unit() };
            let (x, y) = ((v % 5) as f32 * SIDE, (v / 5) as f32 * SIDE);
            let area = rect(x, y, SIDE, SIDE);
            list.push_viewport(ViewportPrimitive::new(area, rng.color(alpha), content));
        }
        for i in 0..TILES / 2 {
            let (x, y) = ((i % TILE_COLS) as f32 * TILE, (i / TILE_COLS) as f32 * TILE);
            list.push_rect(random_shape(&mut rng, x, y));
        }
        for tint in [1.0, 0.5] {
            crate::gpu::set_test_blit_tint([1.0, 1.0, 1.0, tint]);
            for (name, clear) in [
                ("đục", BACKGROUND),
                ("trong suốt", Color::new(0.0, 0.0, 0.0, 0.0)),
            ] {
                let a = off.render(&list, CANVAS, scale, clear, None).expect("Off");
                let b = x4.render(&list, CANVAS, scale, clear, None).expect("4 mẫu");
                assert_eq!(x4.gpu.drawn_samples, [MSAA_SAMPLES; 21]);
                assert_eq!(x4.last_frame_stats().effects_skipped, 0, "vẽ đủ hiệu ứng");
                let what = format!("viewport, scale {scale}, tint {tint}, nền {name}");
                let (differing, max) = close(&a, &b, &what);
                println!(
                    "MEASURED msaa b5 random viewports scale={scale} tint={tint} background=\"{name}\" \
                     pixels={} differing={differing} max_image_diff={max}",
                    a.width * a.height
                );
            }
        }
    }
    crate::gpu::set_test_blit_tint([1.0; 4]);
}

/// Phép so `one_texel_code_apart` đúng ở các ca tính tay của 2.4: 161 và 160 với alpha 186 ra 186 và 184 (một mã texel);
/// lệch hai mã texel, hay lệch alpha hai mã, bị từ chối.
#[test]
fn one_texel_code_becomes_two_image_codes_on_a_transparent_target() {
    assert_eq!(
        (straight_channel(161, 186), straight_channel(160, 186)),
        (186, 184)
    );
    assert!(one_texel_code_apart(
        [61, 186, 157, 186],
        [61, 184, 157, 186]
    ));
    let two = straight_channel(159, 186);
    assert!(!one_texel_code_apart(
        [61, 186, 157, 186],
        [61, two, 157, 186]
    ));
    assert!(one_texel_code_apart([10, 20, 30, 255], [10, 21, 30, 255]));
    assert!(!one_texel_code_apart([10, 20, 30, 255], [10, 22, 30, 255]));
    assert!(!one_texel_code_apart([0, 0, 0, 200], [0, 0, 0, 202]));
}

/// 3.3: attachment chỉ mang cờ `TRANSIENT` khi adapter báo cờ đó tiết kiệm bộ nhớ thật; byte trong sổ tính đủ trong cả hai
/// trường hợp (QĐ-10). Mỗi lượt kiểm đúng texture mà pass vừa vẽ gắn vào (usage của wgpu và mô tả của ô sở hữu nó), không
/// kiểm cả pool: ô của lượt trước còn rảnh trong pool, nên "có ô nào đó đúng cờ" vẫn đúng khi pass dùng nhầm ô. Cờ bật
/// thì khung vẫn hợp lệ với wgpu (`Clear`, `Discard`, resolve; lỗi validation làm `render` trả lỗi) và ảnh không đổi.
#[test]
fn x4_attachment_is_transient_only_when_it_saves_memory() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some((mut off, mut x4)) = pair(false) else {
        return;
    };
    let (mut text_off, mut text_x4) = (text_system(), text_system());
    let list = direct_scene();
    let (expected, _) = attempt(&mut off, ProfileLevel::Counters, &list, 1.0, &mut text_off);
    let saves = x4.gpu.core.device.adapter_info().transient_saves_memory;
    let mut bytes = Vec::new();
    let mut previous: Option<(bool, u64)> = None;
    for forced in [None, Some(true), Some(false)] {
        if let Some(enabled) = forced {
            x4.gpu.set_transient_attachments(enabled);
        }
        let (image, work) = attempt(&mut x4, ProfileLevel::Counters, &list, 1.0, &mut text_x4);
        let transient = forced.unwrap_or(saves == Some(true));
        let targets = x4.gpu.msaa_targets();
        println!(
            "MEASURED msaa b3 transient adapter_saves={saves:?} forced={forced:?} targets={targets:?} \
             draws={:?} peak={}",
            x4.gpu.attempt_draws, work.transient_peak_bytes
        );
        let (usage, wgpu_usage) = if transient {
            (
                TargetUsage::ATTACHMENT.union(TargetUsage::TRANSIENT),
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TRANSIENT_ATTACHMENT,
            )
        } else {
            (
                TargetUsage::ATTACHMENT,
                wgpu::TextureUsages::RENDER_ATTACHMENT,
            )
        };
        let draws = &x4.gpu.attempt_draws;
        assert!(
            draws.len() == 1 && draws[0].len() == 1,
            "{forced:?}: một lần vẽ, một pass: {draws:?}"
        );
        let pass = draws[0][0];
        assert_eq!(
            (pass.samples, pass.usage),
            (MSAA_SAMPLES, wgpu_usage),
            "{forced:?}: texture thật của pass"
        );
        assert!(pass.slot.is_some(), "{forced:?}: pass vẽ vào ô của pool");
        let (serial, desc) = pass.slot.expect("đã khẳng định ở trên");
        assert_eq!(desc.usage, usage, "{forced:?}: mô tả của ô pass vẽ vào");
        if let Some((before, old)) = previous
            && before != transient
        {
            assert_ne!(serial, old, "{forced:?}: cờ đổi mà vẫn dùng ô cũ");
        }
        previous = Some((transient, serial));
        if forced.is_none() {
            assert_eq!(targets.len(), 1, "{targets:?}");
        }
        bytes.push(work.transient_peak_bytes);
        close(&expected, &image, &format!("TRANSIENT {transient}"));
    }
    assert_eq!(bytes, [bytes[0]; 3], "byte không phụ thuộc cờ");
    assert_eq!(bytes[0], 160 * 96 * 4 * 4);
}

// --------------------------------------------------------------------------------------- clip (3.9)

/// Ô clip (dp) của các cảnh clip: lệch lưới pixel, ở gốc đích (không có hàng/cột kề), chạm mép trái, chạm mép
/// phải-dưới, và một hình nhỏ.
pub(super) const CLIPS: [Rect; 5] = [
    Rect::new(Point::new(10.4, 10.5), Size::new(40.0, 30.0)),
    Rect::new(Point::new(0.0, 0.0), Size::new(24.0, 24.0)),
    Rect::new(Point::new(0.0, 40.0), Size::new(30.0, 16.0)),
    Rect::new(Point::new(120.0, 64.0), Size::new(40.0, 32.0)),
    Rect::new(Point::new(77.3, 51.7), Size::new(3.0, 3.0)),
];

/// Vùng pixel của clip `r`: gốc làm tròn, cỡ [`length_px`] (quy tắc của `tests/clip.rs`), cắt theo đích.
pub(super) fn clip_pixels(r: Rect, scale: f32, (width, height): (u32, u32)) -> PixelRect {
    let x = (r.origin.x * scale).round() as u32;
    let y = (r.origin.y * scale).round() as u32;
    PixelRect::new(
        x,
        y,
        (length_px(r.size.width, scale) as u32).min(width - x),
        (length_px(r.size.height, scale) as u32).min(height - y),
    )
}

/// Hình trắng phủ cả đích trong một clip `r`, trên nền đen.
fn clip_scene(r: Rect) -> DisplayList {
    let mut content = DisplayList::new();
    content.push_rect(RectPrimitive::new(
        rect(-8.0, -8.0, AREA.width + 16.0, AREA.height + 16.0),
        Color::WHITE,
    ));
    let mut list = DisplayList::new();
    list.push_clip(ClipGroup::new(ClipShape::Rect(r), content).expect("clip"));
    list
}

/// Vẽ mọi cảnh clip ở mọi scale bằng `r` và đối chiếu từng pixel với ô clip (`classify_scene`: trong là trắng, ngoài là
/// đen; chỉ chấp nhận lọt ở hàng kề trên và cột kề trái với mức phủ 1..3 mẫu). Trả pixel lọt và số cảnh.
fn check_clips(r: &mut OffscreenRenderer, samples: u32) -> (Leak, usize) {
    let mut leak = Leak::default();
    let mut scenes = 0;
    for scale in SCALES {
        for clip in CLIPS {
            let image = r
                .render(&clip_scene(clip), AREA, scale, Color::BLACK, None)
                .expect("render");
            assert_eq!(r.gpu.drawn_samples, [samples], "{clip:?} scale {scale}");
            let size = (image.width, image.height);
            classify_scene(
                image.rgba.as_chunks::<4>().0,
                size,
                clip_pixels(clip, scale, size),
                SRGB_RESOLVE,
                &mut leak,
            )
            .unwrap_or_else(|e| panic!("{samples} mẫu, {clip:?} scale {scale}: {e}"));
            scenes += 1;
        }
    }
    (leak, scenes)
}

/// Phép dò scissor trên chính device của `r` (cùng adapter với bộ vẽ, trong lượt này).
pub(super) fn probe(r: &OffscreenRenderer) -> (Verdict, Leak) {
    let _gpu = crate::gpu::lock_gpu();
    let report = probe_scissor(&r.gpu.core.device, &r.gpu.core.queue, FORMAT);
    (report.verdict, report.leak)
}

/// Clip đúng từng pixel ở 4 mẫu trên đường D. `Off` phải đúng trước. Adapter có scissor 4 mẫu sạch: khung 4 mẫu cũng
/// phải đúng từng pixel. Adapter lọt (dò được trong chính lượt này): bỏ qua phần 4 mẫu bằng đúng một dòng
/// `SKIPPED-CAPABILITY: msaa-scissor-leak` (3.9); test đi kèm `x4_scissor_leak_is_only_the_top_row_and_left_column` kiểm
/// chính các cảnh đó. Kết quả dò khác là đỏ.
#[test]
fn x4_clips_are_exact_on_the_direct_path() {
    const TEST: &str = "offscreen::msaa_tests::x4_clips_are_exact_on_the_direct_path";
    let _watchdog = crate::gpu::test_watchdog();
    let Some((mut off, mut x4)) = pair(false) else {
        return;
    };
    let (leak, scenes) = check_clips(&mut off, 1);
    assert_eq!(
        leak,
        Leak::default(),
        "Off: {scenes} cảnh clip đúng từng pixel"
    );
    let adapter = x4.adapter_name().to_owned();
    match probe(&x4) {
        (Verdict::Clean, _) => {
            let (leak, scenes) = check_clips(&mut x4, MSAA_SAMPLES);
            assert_eq!(leak, Leak::default(), "4 mẫu: {scenes} cảnh clip");
            line(&format!(
                "PASS msaa-scissor-exact test={TEST} adapter=\"{adapter}\" scenes={scenes}"
            ));
        }
        (Verdict::KnownLeak, leak) => line(&format!(
            "SKIPPED-CAPABILITY: msaa-scissor-leak test={TEST} skipped=exact-clip-at-4-samples \
             adapter=\"{adapter}\" probe=known-leak top_row={} left_column={} corner={} values={} \
             evidence: (1) probe ran in this run on the device of the renderer; (2) this line; (3) \
             offscreen::msaa_tests::x4_scissor_leak_is_only_the_top_row_and_left_column must pass in the same \
             run; (4) all {scenes} clip scenes are exact at 1 sample, asserted before the probe",
            leak.top_row,
            leak.left_column,
            leak.corner,
            leak.values_text()
        )),
        (Verdict::Other(detail), _) => panic!("{adapter}: scissor 4 mẫu lệch kiểu lạ: {detail}"),
    }
}

/// Bằng chứng 3 của 3.9 cho các cảnh mà `x4_clips_are_exact_on_the_direct_path` bỏ qua: ở 4 mẫu, mọi pixel sai của
/// chúng nằm ở hàng kề trên hoặc cột kề trái của ô clip, với mức phủ 1..3 mẫu. Adapter sạch: không pixel nào sai. Adapter
/// lọt: phải thấy cả hàng trên lẫn cột trái (test không rỗng).
#[test]
fn x4_scissor_leak_is_only_the_top_row_and_left_column() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut x4) = renderer(MSAA_SAMPLES, false) else {
        return;
    };
    let (verdict, _) = probe(&x4);
    let (leak, scenes) = check_clips(&mut x4, MSAA_SAMPLES);
    line(&format!(
        "MEASURED msaa-engine-clip adapter=\"{}\" probe={verdict:?} scenes={scenes} top_row={} left_column={} \
         corner={} values={}",
        x4.adapter_name(),
        leak.top_row,
        leak.left_column,
        leak.corner,
        leak.values_text()
    ));
    match verdict {
        Verdict::Clean => assert_eq!(leak, Leak::default()),
        Verdict::KnownLeak => assert!(leak.top_row > 0 && leak.left_column > 0, "{leak:?}"),
        Verdict::Other(detail) => panic!("scissor 4 mẫu lệch kiểu lạ: {detail}"),
    }
}

/// Cỡ của [`clip_pixels`] bỏ sai số `f32` như engine (issue #240).
#[test]
fn clip_pixels_ignores_f32_error_above_an_integer() {
    let got = clip_pixels(
        Rect::new(Point::new(0.0, 0.0), Size::new(25.0, 10.0)),
        1.2,
        (100, 100),
    );
    assert_eq!(got, PixelRect::new(0, 0, 30, 12));
}
