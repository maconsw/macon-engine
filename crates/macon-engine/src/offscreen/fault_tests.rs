//! Lượt vẽ gặp lỗi GPU ở từng chặng (issue #202, bảng ở `changes/FIX-202.md`): `render` phải trả đúng loại `Err`, không
//! panic, không trả ảnh; byte GPU đang giữ về giá trị trước lượt; lượt kế tiếp vẽ đúng (hoặc báo mất device, nếu lỗi là
//! mất device). Lỗi tiêm bằng `gpu::frame_fault`, không cần GPU hết bộ nhớ thật. Mỗi chặng chạy ở hai trạng thái
//! ([`Start`]): bộ vẽ mới, và bộ vẽ đã vẽ đúng một khung nên đang giữ viewport, atlas, `R`, attachment, timer.

use std::panic::{AssertUnwindSafe, catch_unwind};

use super::msaa_budget_tests::{BACKGROUND, SIZE, rects, renderer};
use super::path_tests::{polygon, pt};
use super::scene3d_tests::{scene3d, small_scene};
use super::*;
use crate::display_list::{
    ClipGroup, ClipShape, ImagePrimitive, PathPrimitive, RectPrimitive, TextPrimitive,
    ViewportPrimitive,
};
use crate::geometry::{Point, Rect};
use crate::gpu::frame_fault::{FrameFault, Stage, arm, disarm};
use crate::gpu::{MSAA_SAMPLES, RETRY_AFTER_FRAMES};
use crate::graphics::effect::BoxShadow;
use crate::graphics::gradient::{GradientStop, LinearGradient, Paint, Spread};
use crate::graphics::path::FillRule;
use crate::graphics::quads::{Camera2d, QuadGroupPrimitive};
use crate::graphics::scene3d::tests::cube;
use crate::profile::SceneTargetState;
use crate::text::TextStyle;

/// Font chỉ có emoji màu (CBDT): glyph cần atlas màu.
const EMOJI: &[u8] = include_bytes!("../../tests/fonts/MaconTestEmoji.ttf");

const FAULTS: [FrameFault; 3] = [
    FrameFault::OutOfMemory,
    FrameFault::Validation,
    FrameFault::Lost,
];

/// Chặng có ở mọi cấu hình.
const COMMON: [Stage; 10] = [
    Stage::Target,
    Stage::Viewport,
    Stage::ColorAtlas,
    Stage::Instances,
    Stage::Paint,
    Stage::Clip,
    Stage::Path,
    Stage::Mapping,
    Stage::Submit,
    Stage::Readback,
];

/// Bộ vẽ của một ca.
#[derive(Debug, Clone, Copy)]
struct Setup {
    samples: u32,
    retained: bool,
    level: ProfileLevel,
    legacy_timer: bool,
}

impl Setup {
    /// Có đo thời gian GPU không (vòng của profiler hay timer cũ).
    fn timed(self) -> bool {
        self.legacy_timer || self.level == ProfileLevel::GpuTimings
    }
}

const PLAIN: Setup = Setup {
    samples: 1,
    retained: false,
    level: ProfileLevel::Counters,
    legacy_timer: false,
};

/// Số render pass của [`scene`]: viewport và lớp chính.
const PASSES: u32 = 2;

/// Trạng thái của bộ vẽ khi lỗi tới.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Start {
    /// Lỗi ở lượt vẽ đầu tiên.
    Cold,
    /// Đã vẽ xong một khung ([`warm_frame`]).
    Warm,
}

/// Cảnh dùng mọi loại tài nguyên của bộ vẽ: hình, path gradient, viewport, emoji (atlas màu). Path có cạnh xiên: ảnh 1 mẫu
/// và ảnh 4 mẫu khác nhau.
fn scene() -> DisplayList {
    scene_with(Some(Size::new(40.0, 30.0)), true)
}

/// [`scene`] với viewport cỡ `viewport` (`None`: không có), có emoji hay không.
fn scene_with(viewport: Option<Size>, emoji: bool) -> DisplayList {
    let mut list = rects(5);
    let stops = vec![
        GradientStop::new(0.0, Color::rgb(1.0, 0.1, 0.1)),
        GradientStop::new(1.0, Color::rgb(0.1, 0.2, 1.0)),
    ];
    let ramp =
        LinearGradient::new(pt(70.0, 0.0), pt(100.0, 0.0), stops, Spread::Clamp).expect("gradient");
    list.push_path(
        PathPrimitive::fill(
            polygon(&[[70.0, 20.0], [100.0, 27.0], [78.0, 50.0]]),
            FillRule::NonZero,
            Color::WHITE,
        )
        .with_paint(ramp),
    );
    let mut content = DisplayList::new();
    content.push_rect(RectPrimitive::new(
        Rect::new(Point::new(110.0, 2.0), Size::new(16.0, 12.0)),
        Color::rgb(0.2, 0.9, 0.4),
    ));
    let shape = ClipShape::rounded_rect(
        Rect::new(Point::new(110.0, 2.0), Size::new(16.0, 12.0)),
        5.0,
    );
    list.push_clip(ClipGroup::new(shape, content).expect("clip"));
    if let Some(size) = viewport {
        let mut content = DisplayList::new();
        content.push_rect(RectPrimitive::new(
            Rect::new(Point::new(2.0, 2.0), Size::new(6.0, 6.0)),
            Color::rgb(1.0, 0.0, 0.0),
        ));
        list.push_viewport(ViewportPrimitive::new(
            Rect::new(Point::new(5.0, 40.0), size),
            Color::rgb(0.0, 0.0, 1.0),
            content,
        ));
    }
    if emoji {
        list.push_text(TextPrimitive::new(
            Point::new(110.0, 40.0),
            "😀",
            Color::WHITE,
            TextStyle::new(24.0),
        ));
    }
    list
}

fn full_size() -> Size {
    Size::new(SIZE.0 as f32, SIZE.1 as f32)
}

/// Khung vẽ trước lỗi ở [`Start::Warm`]: giữ được nhiều tài nguyên nhất mà lượt [`scene`] kế tiếp vẫn phải tạo mới tài
/// nguyên của `stage`.
fn warm_frame(stage: Stage) -> (DisplayList, Size) {
    match stage {
        Stage::Viewport => (scene_with(Some(Size::new(30.0, 20.0)), true), full_size()),
        Stage::ColorAtlas => (scene_with(Some(Size::new(40.0, 30.0)), false), full_size()),
        // Một pass: set ban đầu đủ, chưa phải nới.
        Stage::LegacyTimer => (scene_with(None, true), full_size()),
        // Đổi cỡ thì tạo lại attachment (và bỏ `R`: khung đổi cỡ vẽ thẳng).
        Stage::Attachment => (scene(), Size::new(SIZE.0 as f32, SIZE.1 as f32 / 2.0)),
        _ => (scene(), full_size()),
    }
}

/// Bộ vẽ của `setup`; `run` đã kiểm máy có adapter. `None`: `setup` cần timer mà chính adapter của bộ vẽ này không có
/// timestamp query, lý do duy nhất được bỏ qua ca. Engine quên xin tính năng, hay không tạo timer nữa, thì ca phải đỏ.
fn new_renderer(setup: Setup) -> Result<Option<OffscreenRenderer>, String> {
    let mut r = renderer(setup.samples, setup.retained).ok_or("không tạo được bộ vẽ")?;
    r.set_profile_level(setup.level);
    if setup.timed() && !r.adapter_timestamps {
        return Ok(None);
    }
    if setup.legacy_timer {
        check(r.set_gpu_timing(true), || {
            "không bật được timer cũ dù adapter có timestamp query".into()
        })?;
    }
    Ok(Some(r))
}

fn draw(
    r: &mut OffscreenRenderer,
    text: &mut TextSystem,
    list: &DisplayList,
    size: Size,
) -> Result<Image, Error> {
    // Số cặp của khung trước không được tính cho khung này.
    if let Some(timer) = &mut r.gpu.timer {
        timer.last_resolved = 0;
    }
    r.render(list, size, 1.0, BACKGROUND, Some(text))
}

fn frame(r: &mut OffscreenRenderer, text: &mut TextSystem) -> Result<Image, Error> {
    draw(r, text, &scene(), full_size())
}

/// Khung vừa vẽ xong có `passes` pass và timer của `setup` đã đo đủ chúng, trong chính khung đó. Không xét giá trị thời
/// gian (adapter có thể trả 0).
fn check_timed(setup: Setup, r: &OffscreenRenderer, passes: u32) -> Result<(), String> {
    if setup.legacy_timer {
        let pairs = r.gpu.timer.as_ref().map(|t| t.last_resolved);
        check(pairs == Some(passes), || {
            format!("timer cũ đo {pairs:?} pass, khung có {passes}")
        })?;
    }
    if setup.level == ProfileLevel::GpuTimings {
        let sample = r
            .gpu
            .gpu_groups
            .map(|(id, times)| (id, times.passes.iter().sum::<u32>()));
        let expected = Some((r.last_frame_stats().frame_attempt_id, passes));
        check(sample == expected, || {
            format!("mẫu (lần thử, số pass) của profiler là {sample:?}, phải là {expected:?}")
        })?;
    }
    Ok(())
}

fn check(ok: bool, what: impl FnOnce() -> String) -> Result<(), String> {
    if ok { Ok(()) } else { Err(what()) }
}

/// `Err` có đúng loại và phần đầu thông báo của `fault` không.
fn expect_error(result: Result<Image, Error>, fault: FrameFault) -> Result<(), String> {
    let ok = match (&result, fault) {
        (Err(Error::Budget(m)), FrameFault::OutOfMemory) => m.starts_with("GPU out of memory"),
        (Err(Error::Device(m)), FrameFault::Validation) => m.starts_with("GPU validation error"),
        (Err(Error::DeviceLost(m)), FrameFault::Lost) => m.starts_with("Destroyed"),
        _ => false,
    };
    check(ok, || {
        format!("sai kết quả: {:?}", result.map(|_| "một ảnh"))
    })
}

/// Ảnh của bộ vẽ chưa gặp lỗi, không đo thời gian (ảnh không phụ thuộc timer).
struct References {
    /// Vẽ 1 mẫu.
    single: Image,
    /// Vẽ ở số mẫu của ca.
    full: Image,
}

impl References {
    fn new(setup: Setup) -> Result<Self, String> {
        let image = |samples| {
            let mut text = TextSystem::with_font_data(EMOJI.to_vec()).map_err(|e| e.to_string())?;
            let mut healthy = renderer(samples, setup.retained).ok_or("không tạo được bộ vẽ")?;
            frame(&mut healthy, &mut text).map_err(|e| format!("ảnh đối chiếu: {e}"))
        };
        let (single, full) = (image(1)?, image(setup.samples)?);
        let same = single.max_channel_diff(&full) == Some(0);
        check(same == (setup.samples == 1), || {
            "ảnh đối chiếu 1 mẫu và nhiều mẫu phải khác nhau, cùng số mẫu thì giống".into()
        })?;
        Ok(Self { single, full })
    }
}

/// Vẽ khung của [`warm_frame`] và kiểm bộ vẽ đang giữ thật những gì ca `stage` cần, để ca không đạt rỗng.
fn warm_up(
    setup: Setup,
    stage: Stage,
    r: &mut OffscreenRenderer,
    text: &mut TextSystem,
) -> Result<(), String> {
    let (list, size) = warm_frame(stage);
    // Chặng `Scene`: `R` chỉ được bật sau khung này, nên lượt lỗi phải cấp nó trong khi mọi thứ khác đã có.
    let with_scene = setup.retained && stage != Stage::Scene;
    if setup.retained != with_scene {
        r.set_retained_target(with_scene);
    }
    draw(r, text, &list, size).map_err(|e| format!("khung trước lỗi: {e}"))?;
    let held = r.resource_stats();
    if setup.retained != with_scene {
        r.set_retained_target(setup.retained);
    }
    let ok = (stage == Stage::LegacyTimer || held.viewport_textures > 0)
        && (stage == Stage::ColorAtlas || held.glyph_cache_entries > 0)
        && with_scene == (held.scene_target_bytes > 0);
    check(ok, || {
        format!("khung trước lỗi không để lại đủ tài nguyên: {held:?}")
    })?;
    let drawn = &r.gpu.drawn_samples;
    check(
        !drawn.is_empty() && drawn.iter().all(|&n| n == setup.samples),
        || format!("khung trước lỗi vẽ {drawn:?} mẫu"),
    )?;
    let passes = if stage == Stage::LegacyTimer {
        1
    } else {
        PASSES
    };
    check_timed(setup, r, passes)
}

/// Một ca trên `r`, bộ vẽ mới của `setup` ([`new_renderer`]). Lượt vẽ không tới `stage` là lỗi của ca.
fn case(
    mut r: OffscreenRenderer,
    setup: Setup,
    references: &References,
    start: Start,
    stage: Stage,
    fault: FrameFault,
) -> Result<(), String> {
    let mut text = TextSystem::with_font_data(EMOJI.to_vec()).map_err(|e| e.to_string())?;
    let before = r.resource_stats();
    if start == Start::Warm {
        warm_up(setup, stage, &mut r, &mut text)?;
    }
    // Lượt lỗi có TẠO attachment không: bộ vẽ mới, cỡ đích vừa đổi, hay viewport cỡ mới (mỗi cỡ pass một attachment).
    let fresh_attachment =
        start == Start::Cold || matches!(stage, Stage::Attachment | Stage::Viewport);
    // `R` có từ khung trước, đúng cỡ, là tài nguyên phải GIỮ (chỉ thành Cũ). Mọi thứ khác về như bộ vẽ mới.
    let kept_scene = if start == Start::Cold || stage == Stage::Attachment {
        0
    } else {
        r.resource_stats().scene_target_bytes
    };

    arm(stage, fault, r.gpu.textures.health());
    let result = catch_unwind(AssertUnwindSafe(|| frame(&mut r, &mut text)));
    let unused = disarm();
    // Panic trước: nó có thể xảy ra trước khi lượt vẽ tới `stage`.
    let result = result.map_err(|panic| {
        let message = panic
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| panic.downcast_ref::<&str>().map(|s| (*s).to_owned()));
        format!("panic: {}", message.unwrap_or_default())
    })?;
    check(!unused, || "lượt vẽ không tới chặng này".into())?;
    expect_error(result, fault)?;
    check(
        r.last_frame_stats().outcome == FrameAttemptOutcome::Failed,
        || "lần thử phải Failed".into(),
    )?;
    let lost =
        fault == FrameFault::Lost || (stage, fault) == (Stage::Submit, FrameFault::OutOfMemory);
    let after = r.resource_stats();
    // Device mất trước khi lượt chọn đường vẽ thì `R` bị thả ngay trong lượt, không đợi lượt sau.
    let scene_ok = after.scene_target_bytes == kept_scene || lost && after.scene_target_bytes == 0;
    check(scene_ok, || {
        format!(
            "`R` giữ {} byte sau lỗi, phải là {kept_scene}",
            after.scene_target_bytes
        )
    })?;
    // Kiểm trạng thái, không chỉ ảnh: bộ vẽ chưa có đường vẽ một phần, nên ảnh đúng cả khi nội dung cũ bị coi là còn dùng được.
    let state = r.last_frame_stats().scene_target;
    let expected = if after.scene_target_bytes > 0 {
        SceneTargetState::Stale
    } else {
        SceneTargetState::Absent
    };
    check(state == expected, || {
        format!("`R` sau lỗi là {state:?}, phải là {expected:?}")
    })?;
    let expected = before.gpu_bytes_held + after.scene_target_bytes;
    check(after.gpu_bytes_held == expected, || {
        format!(
            "byte GPU đang giữ sau lỗi: {}, phải là {expected}",
            after.gpu_bytes_held
        )
    })?;
    check(after.glyph_cache_entries == 0, || {
        format!("còn nhớ {} glyph", after.glyph_cache_entries)
    })?;
    check(after.viewport_textures == 0, || {
        format!("còn {} texture viewport", after.viewport_textures)
    })?;

    if lost {
        for _ in 0..2 {
            expect_error(frame(&mut r, &mut text), FrameFault::Lost)
                .map_err(|e| format!("lượt sau khi mất device: {e}"))?;
        }
        let held = r.resource_stats().scene_target_bytes;
        return check(held == 0, || {
            format!("`R` còn {held} byte trên device đã mất")
        });
    }
    // MỌI lượt sau lỗi, kể cả lượt đầu, phải ra đúng ảnh. Lượt lỗi vừa TẠO attachment: `RETRY_AFTER_FRAMES` lượt kế vẽ 1
    // mẫu (`AttachmentRetry`), rồi vẽ lại ở số mẫu của ca. Attachment có từ trước: không phải lỗi cấp, không chờ. `R` thử
    // lại cùng nhịp.
    let single = if fresh_attachment {
        RETRY_AFTER_FRAMES
    } else {
        0
    };
    for i in 0..RETRY_AFTER_FRAMES + 2 {
        let image = frame(&mut r, &mut text).map_err(|e| format!("lượt {i} sau lỗi: {e}"))?;
        let (samples, reference) = if i < single {
            (1, &references.single)
        } else {
            (setup.samples, &references.full)
        };
        let drawn = &r.gpu.drawn_samples;
        check(*drawn == [samples; PASSES as usize], || {
            format!("lượt {i} sau lỗi phải vẽ {PASSES} pass {samples} mẫu, được {drawn:?}")
        })?;
        check_timed(setup, &r, PASSES).map_err(|e| format!("lượt {i} sau lỗi: {e}"))?;
        let diff = image.max_channel_diff(reference);
        check(diff == Some(0), || {
            format!("ảnh của lượt {i} sau lỗi lệch {diff:?} so với bộ vẽ chưa gặp lỗi")
        })?;
    }
    Ok(())
}

/// Chạy mọi ca của `stages` × [`FAULTS`], in kết quả từng ca, và đỏ nếu có ca sai hay không tới chặng của nó. Chỉ bỏ qua
/// khi máy không có adapter (`renderer` in `SKIPPED`; `MACON_REQUIRE_GPU` thì đỏ), hay từng ca mà [`new_renderer`] trả
/// `None` (`SKIPPED-CAPABILITY`).
fn run(setup: Setup, start: Start, stages: &[Stage]) {
    if renderer(1, false).is_none() {
        return;
    }
    let references = References::new(setup).expect("ảnh đối chiếu");
    let mut failed = Vec::new();
    for &stage in stages {
        for fault in FAULTS {
            let name = format!("{start:?} {stage:?} {fault:?}");
            let result = new_renderer(setup).and_then(|r| {
                r.map(|r| case(r, setup, &references, start, stage, fault))
                    .transpose()
            });
            match result {
                Ok(Some(())) => eprintln!("{name}: đạt"),
                Ok(None) => {
                    eprintln!("SKIPPED-CAPABILITY: adapter has no TIMESTAMP_QUERY ({name})");
                }
                Err(e) => failed.push(format!("{name}: {e}")),
            }
        }
    }
    assert!(failed.is_empty(), "{setup:?}\n{}", failed.join("\n"));
}

const MSAA_RETAINED: Setup = Setup {
    samples: MSAA_SAMPLES,
    retained: true,
    ..PLAIN
};

const PROFILED: Setup = Setup {
    level: ProfileLevel::GpuTimings,
    ..PLAIN
};

const BENCHMARK: Setup = Setup {
    legacy_timer: true,
    ..PLAIN
};

#[test]
fn a_gpu_fault_at_any_stage_is_an_error_and_the_next_frame_recovers() {
    let _watchdog = crate::gpu::test_watchdog();
    run(PLAIN, Start::Cold, &COMMON);
}

#[test]
fn a_gpu_fault_on_a_warm_renderer_drops_its_caches_and_recovers() {
    let _watchdog = crate::gpu::test_watchdog();
    run(PLAIN, Start::Warm, &COMMON);
}

#[test]
fn a_gpu_fault_with_msaa_and_a_retained_target_is_an_error() {
    let _watchdog = crate::gpu::test_watchdog();
    let stages = [&COMMON[..], &[Stage::Scene, Stage::Attachment]].concat();
    run(MSAA_RETAINED, Start::Cold, &stages);
}

#[test]
fn a_gpu_fault_on_a_warm_msaa_renderer_keeps_only_the_retained_target() {
    let _watchdog = crate::gpu::test_watchdog();
    let stages = [&COMMON[..], &[Stage::Scene, Stage::Attachment]].concat();
    run(MSAA_RETAINED, Start::Warm, &stages);
}

#[test]
fn a_gpu_fault_while_creating_a_timer_is_an_error() {
    let _watchdog = crate::gpu::test_watchdog();
    run(PROFILED, Start::Cold, &[Stage::FrameTimer]);
}

#[test]
fn a_gpu_fault_while_growing_the_benchmark_timer_is_an_error() {
    let _watchdog = crate::gpu::test_watchdog();
    run(BENCHMARK, Start::Cold, &[Stage::LegacyTimer]);
}

/// Timer đã đo được một khung, rồi lỗi ở chặng khác: vòng cũ bị bỏ, vòng mới phải đo lại từ lượt đầu tiên.
#[test]
fn a_running_profiler_timer_measures_again_after_a_gpu_fault() {
    let _watchdog = crate::gpu::test_watchdog();
    run(PROFILED, Start::Warm, &[Stage::Instances, Stage::Submit]);
}

/// Như trên cho timer cũ, thêm lỗi lúc nới set đang dùng.
#[test]
fn a_running_benchmark_timer_measures_again_after_a_gpu_fault() {
    let _watchdog = crate::gpu::test_watchdog();
    run(
        BENCHMARK,
        Start::Warm,
        &[Stage::LegacyTimer, Stage::Instances, Stage::Submit],
    );
}

/// #493: lượt lỗi không để lại pipeline nào mà một lượt vẽ có thể đã tạo (chúng có thể hỏng, và wgpu không cho hỏi); lượt
/// sau tạo lại và vẽ đúng ảnh cũ. Cảnh dùng mọi loại pipeline tạo lười; pipeline hiệu ứng:
/// `effect_draw::tests::a_failed_frame_drops_the_effect_pipelines`.
#[test]
fn a_failed_frame_keeps_no_pipeline_made_in_a_frame() {
    let _watchdog = crate::gpu::test_watchdog();
    let early = ["rect", "text", "color text", "viewport"];
    let lazy = [
        "thin rect",
        "gradient",
        "path",
        "shadow",
        "image",
        "quads",
        "quad edges",
        "clip",
        "3d",
    ];
    let at = |x, y, w, h| Rect::new(Point::new(x, y), Size::new(w, h));
    for samples in [1, MSAA_SAMPLES] {
        let Some(mut r) = renderer(samples, false) else {
            return;
        };
        let mut text = TextSystem::with_font_data(EMOJI.to_vec()).expect("font");
        let mut list = scene();
        let stops = vec![
            GradientStop::new(0.0, Color::rgb(0.0, 1.0, 0.0)),
            GradientStop::new(1.0, Color::rgb(0.0, 0.0, 1.0)),
        ];
        let ramp = LinearGradient::new(pt(50.0, 0.0), pt(66.0, 0.0), stops, Spread::Clamp)
            .expect("gradient");
        list.push_rect(
            RectPrimitive::new(at(50.0, 40.0, 16.0, 8.0), Color::WHITE)
                .with_paint(Paint::Linear(ramp)),
        );
        list.push_rect(
            RectPrimitive::new(at(50.0, 52.0, 16.0, 8.0), Color::WHITE)
                .with_shadow(BoxShadow::new(pt(2.0, 2.0), 2.0, Color::BLACK)),
        );
        list.push_rect(RectPrimitive::new(at(50.0, 65.0, 16.0, 0.5), Color::WHITE));
        let pixels = DecodedImage::from_rgba8(1, 1, vec![255; 4]).expect("ảnh");
        let texture = r.create_texture(&pixels).expect("texture");
        list.push_image(ImagePrimitive::new(texture, at(70.0, 55.0, 8.0, 8.0)));
        let quad = Quad::new([0.0, 0.0], [6.0, 4.0], Color::rgb(0.9, 0.4, 0.1));
        let group = r.create_quads(&[quad]).expect("nhóm");
        let camera = Camera2d::new([0.0, 0.0], 1.0);
        list.push_quads(QuadGroupPrimitive::new(
            group,
            at(80.0, 55.0, 12.0, 12.0),
            camera,
        ));
        r.set_quad_edges(group, 0, &[QuadEdges::TOP]).expect("cạnh");
        list.push_quads(
            QuadGroupPrimitive::new(group, at(80.0, 40.0, 12.0, 12.0), camera)
                .with_outline(1.0, Color::WHITE),
        );
        let mesh = r.create_mesh(&cube(1.0)).expect("lưới");
        list.push(scene3d(small_scene(mesh, at(95.0, 60.0, 20.0, 16.0), 0.3)));

        let before = draw(&mut r, &mut text, &list, full_size()).expect("khung đầu");
        let mut used = if samples == 1 {
            Vec::new()
        } else {
            early.to_vec()
        };
        used.extend(lazy);
        assert_eq!(r.gpu.pipelines_made_in_frames(), used, "{samples} mẫu");
        OffscreenRenderer::force_scope_error();
        draw(&mut r, &mut text, &list, full_size()).expect("chỉ cờ lỗi được tiêm");
        let kept = r.gpu.pipelines_made_in_frames();
        assert!(kept.is_empty(), "{samples} mẫu, còn giữ {kept:?}");
        let after = draw(&mut r, &mut text, &list, full_size()).expect("khung sau lỗi");
        assert_eq!(after.max_channel_diff(&before), Some(0), "{samples} mẫu");
        assert_eq!(r.gpu.pipelines_made_in_frames(), used, "{samples} mẫu");
    }
}

/// Device mất sau khi đã đọc xong byte: không lệnh nào báo lỗi nữa, chỉ callback biết. Không được trả ảnh.
#[test]
fn a_device_lost_after_the_readback_returns_no_image() {
    let _watchdog = crate::gpu::test_watchdog();
    if renderer(1, false).is_none() {
        return;
    }
    let references = References::new(PLAIN).expect("ảnh đối chiếu");
    for start in [Start::Cold, Start::Warm] {
        let r = new_renderer(PLAIN)
            .expect("bộ vẽ")
            .expect("PLAIN không cần timer");
        let (stage, fault) = (Stage::Returned, FrameFault::Lost);
        if let Err(e) = case(r, PLAIN, &references, start, stage, fault) {
            panic!("{start:?}: {e}");
        }
    }
}
