//! Lượt vẽ gặp lỗi GPU ở từng chặng (issue #202, bảng ở `changes/FIX-202.md`): `render` phải trả đúng loại `Err`, không
//! panic, không trả ảnh; byte GPU đang giữ về giá trị trước lượt; lượt kế tiếp vẽ đúng (hoặc báo mất device, nếu lỗi là
//! mất device). Lỗi tiêm bằng `gpu::frame_fault`, không cần GPU hết bộ nhớ thật.

use std::panic::{AssertUnwindSafe, catch_unwind};

use super::msaa_budget_tests::{BACKGROUND, SIZE, rects, renderer};
use super::path_tests::{polygon, pt};
use super::*;
use crate::display_list::{PathPrimitive, RectPrimitive, TextPrimitive, ViewportPrimitive};
use crate::geometry::{Point, Rect};
use crate::gpu::frame_fault::{FrameFault, Stage, arm, disarm};
use crate::gpu::{MSAA_SAMPLES, RETRY_AFTER_FRAMES};
use crate::graphics::gradient::{GradientStop, LinearGradient, Spread};
use crate::graphics::path::FillRule;
use crate::text::TextStyle;

/// Font chỉ có emoji màu (CBDT): glyph cần atlas màu.
const EMOJI: &[u8] = include_bytes!("../../tests/fonts/MaconTestEmoji.ttf");

const FAULTS: [FrameFault; 3] = [
    FrameFault::OutOfMemory,
    FrameFault::Validation,
    FrameFault::Lost,
];

/// Chặng có ở mọi cấu hình.
const COMMON: [Stage; 8] = [
    Stage::Target,
    Stage::Viewport,
    Stage::ColorAtlas,
    Stage::Instances,
    Stage::Paint,
    Stage::Path,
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

const PLAIN: Setup = Setup {
    samples: 1,
    retained: false,
    level: ProfileLevel::Counters,
    legacy_timer: false,
};

/// Cảnh dùng mọi loại tài nguyên của bộ vẽ: hình, path gradient, viewport, emoji (atlas màu). Path có cạnh xiên: ảnh 1 mẫu
/// và ảnh 4 mẫu khác nhau.
fn scene() -> DisplayList {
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
        Rect::new(Point::new(2.0, 2.0), Size::new(6.0, 6.0)),
        Color::rgb(1.0, 0.0, 0.0),
    ));
    list.push_viewport(ViewportPrimitive::new(
        Rect::new(Point::new(5.0, 40.0), Size::new(40.0, 30.0)),
        Color::rgb(0.0, 0.0, 1.0),
        content,
    ));
    list.push_text(TextPrimitive::new(
        Point::new(110.0, 40.0),
        "😀",
        Color::WHITE,
        TextStyle::new(24.0),
    ));
    list
}

/// Bộ vẽ của `setup`; `run` đã kiểm máy có adapter.
fn new_renderer(setup: Setup) -> Result<OffscreenRenderer, String> {
    let mut r = renderer(setup.samples, setup.retained).ok_or("không tạo được bộ vẽ")?;
    r.set_profile_level(setup.level);
    if setup.legacy_timer {
        check(r.set_gpu_timing(true), || {
            "không bật được timer cũ dù adapter có timestamp query".into()
        })?;
    }
    Ok(r)
}

/// ADAPTER (không phải device của engine) có `TIMESTAMP_QUERY` không. Hỏi thẳng adapter mà `renderer` dùng: engine quên
/// xin tính năng, hay không tạo timer nữa, thì ca timer phải đỏ chứ không được bỏ qua. `None`: không có adapter.
fn adapter_has_timestamps() -> Option<bool> {
    renderer(1, false)?;
    let _gpu = lock_gpu();
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        force_fallback_adapter: true,
        ..Default::default()
    }))
    .expect("bộ vẽ vừa dùng adapter này");
    Some(adapter.features().contains(wgpu::Features::TIMESTAMP_QUERY))
}

fn frame(r: &mut OffscreenRenderer, text: &mut TextSystem) -> Result<Image, Error> {
    let size = Size::new(SIZE.0 as f32, SIZE.1 as f32);
    r.render(&scene(), size, 1.0, BACKGROUND, Some(text))
}

fn check(ok: bool, what: impl FnOnce() -> String) -> Result<(), String> {
    if ok { Ok(()) } else { Err(what()) }
}

/// `Err` có đúng loại và phần đầu thông báo của `fault` không.
fn expect_error(result: Result<Image, Error>, fault: FrameFault) -> Result<(), String> {
    let ok = match (&result, fault) {
        (Err(Error::Budget(m)), FrameFault::OutOfMemory) => m.starts_with("GPU out of memory"),
        (Err(Error::Device(m)), FrameFault::Validation) => m.starts_with("GPU validation error"),
        (Err(Error::Device(m)), FrameFault::Lost) => m.starts_with("thiết bị GPU đã mất"),
        _ => false,
    };
    check(ok, || {
        format!("sai kết quả: {:?}", result.map(|_| "một ảnh"))
    })
}

/// Ảnh của bộ vẽ chưa gặp lỗi.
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
            let mut healthy = new_renderer(Setup { samples, ..setup })?;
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

/// Một ca. Lượt vẽ không tới `stage` là lỗi của ca.
fn case(
    setup: Setup,
    references: &References,
    stage: Stage,
    fault: FrameFault,
) -> Result<(), String> {
    let mut text = TextSystem::with_font_data(EMOJI.to_vec()).map_err(|e| e.to_string())?;
    let mut r = new_renderer(setup)?;
    let before = r.resource_stats();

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
    let after = r.resource_stats();
    check(after.gpu_bytes_held == before.gpu_bytes_held, || {
        format!(
            "byte GPU đang giữ: {} trước lượt, {} sau lỗi",
            before.gpu_bytes_held, after.gpu_bytes_held
        )
    })?;
    check(after.viewport_textures == 0, || {
        format!("còn {} texture viewport", after.viewport_textures)
    })?;

    if fault == FrameFault::Lost || (stage, fault) == (Stage::Submit, FrameFault::OutOfMemory) {
        for _ in 0..2 {
            expect_error(frame(&mut r, &mut text), FrameFault::Lost)
                .map_err(|e| format!("lượt sau khi mất device: {e}"))?;
        }
        return Ok(());
    }
    // MỌI lượt sau lỗi, kể cả lượt đầu, phải ra đúng ảnh. Bộ vẽ còn mới nên lượt lỗi nào cũng là lượt vừa tạo attachment:
    // `RETRY_AFTER_FRAMES` lượt kế vẽ 1 mẫu (`AttachmentRetry`), rồi vẽ lại ở số mẫu của ca. `R` thử lại cùng nhịp.
    for i in 0..RETRY_AFTER_FRAMES + 2 {
        let image = frame(&mut r, &mut text).map_err(|e| format!("lượt {i} sau lỗi: {e}"))?;
        let (samples, reference) = if i < RETRY_AFTER_FRAMES {
            (1, &references.single)
        } else {
            (setup.samples, &references.full)
        };
        let drawn = &r.gpu.drawn_samples;
        check(drawn.iter().all(|&n| n == samples), || {
            format!("lượt {i} sau lỗi phải vẽ {samples} mẫu, được {drawn:?}")
        })?;
        let diff = image.max_channel_diff(reference);
        check(diff == Some(0), || {
            format!("ảnh của lượt {i} sau lỗi lệch {diff:?} so với bộ vẽ chưa gặp lỗi")
        })?;
    }
    Ok(())
}

/// Chạy mọi ca của `stages` × [`FAULTS`], in kết quả từng ca, và đỏ nếu có ca sai hay không tới chặng của nó. Chỉ bỏ qua
/// khi máy không có adapter (`renderer` in `SKIPPED`; `MACON_REQUIRE_GPU` thì đỏ).
fn run(setup: Setup, stages: &[Stage]) {
    if renderer(1, false).is_none() {
        return;
    }
    let references = References::new(setup).expect("ảnh đối chiếu");
    let mut failed = Vec::new();
    for &stage in stages {
        for fault in FAULTS {
            let name = format!("{stage:?} {fault:?}");
            match case(setup, &references, stage, fault) {
                Ok(()) => eprintln!("{name}: đạt"),
                Err(e) => failed.push(format!("{name}: {e}")),
            }
        }
    }
    assert!(failed.is_empty(), "{setup:?}\n{}", failed.join("\n"));
}

/// Như [`run`] cho chặng của timer GPU: chỉ được bỏ qua khi chính adapter không có timestamp query.
fn run_timer(setup: Setup, stage: Stage) {
    match adapter_has_timestamps() {
        Some(true) => run(setup, &[stage]),
        Some(false) => eprintln!("SKIPPED-CAPABILITY: adapter has no TIMESTAMP_QUERY ({stage:?})"),
        None => {}
    }
}

#[test]
fn a_gpu_fault_at_any_stage_is_an_error_and_the_next_frame_recovers() {
    let _watchdog = crate::gpu::test_watchdog();
    run(PLAIN, &COMMON);
}

#[test]
fn a_gpu_fault_with_msaa_and_a_retained_target_is_an_error() {
    let _watchdog = crate::gpu::test_watchdog();
    let setup = Setup {
        samples: MSAA_SAMPLES,
        retained: true,
        ..PLAIN
    };
    let stages = [&COMMON[..], &[Stage::Scene, Stage::Attachment]].concat();
    run(setup, &stages);
}

#[test]
fn a_gpu_fault_while_creating_a_timer_is_an_error() {
    let _watchdog = crate::gpu::test_watchdog();
    let profiled = Setup {
        level: ProfileLevel::GpuTimings,
        ..PLAIN
    };
    run_timer(profiled, Stage::FrameTimer);
}

#[test]
fn a_gpu_fault_while_growing_the_benchmark_timer_is_an_error() {
    let _watchdog = crate::gpu::test_watchdog();
    let benchmark = Setup {
        legacy_timer: true,
        ..PLAIN
    };
    run_timer(benchmark, Stage::LegacyTimer);
}

/// Device mất sau khi đã đọc xong byte: không lệnh nào báo lỗi nữa, chỉ callback biết. Không được trả ảnh.
#[test]
fn a_device_lost_after_the_readback_returns_no_image() {
    let _watchdog = crate::gpu::test_watchdog();
    if renderer(1, false).is_none() {
        return;
    }
    let references = References::new(PLAIN).expect("ảnh đối chiếu");
    if let Err(e) = case(PLAIN, &references, Stage::Returned, FrameFault::Lost) {
        panic!("{e}");
    }
}
