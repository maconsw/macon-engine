//! T31–T49 của `changes/WP-T3.md`: bộ vẽ tạo lười của headless, thứ tự ngân sách so với lời gọi texture, và lượt phát
//! `PlatformEvent::TextureStatus`; T56, số đo qua API công khai.

use std::time::Duration;

use super::resources::{CLOSE_PANICS, CREATIONS, HeadlessResources, NO_ADAPTER, Restore};
use super::{HeadlessConfig, InputScript, TimeMode, VirtualPacer, drive_with};
use crate::display_list::{DisplayList, Primitive, RectPrimitive, ViewportPrimitive};
use crate::error::Error;
use crate::geometry::{Color, Point, Rect, Size};
use crate::graphics::image::DecodedImage;
use crate::graphics::scene3d::tests::{cube, handle};
use crate::graphics::scene3d::{Camera3d, Light3d, MeshStatus, Object3d, Scene3dPrimitive};
use crate::graphics::texture::{TextureFailure, TextureHandle, TextureStatus};
use crate::memory::MemoryLedger;
use crate::offscreen::{
    Fault, FaultPoint, Image, OffscreenConfig, OffscreenRenderer, REFUSE_DROP, arm_fault,
};
use crate::resource::ResourceBudget;
use crate::runtime::conformance;
use crate::runtime::context::Context;
use crate::runtime::event::{App, PlatformEvent};
use crate::runtime::frame::FrameOutcome;
use crate::runtime::resources::tests::{foreign_handle, pixel, with_context};
use crate::runtime::resources::{TextureTurns, texture_turn};
use crate::text::TextSystem;
use crate::time::{Instant, ManualClock};

fn software() -> OffscreenConfig {
    OffscreenConfig::new().with_prefer_software(true)
}

/// Bộ vẽ phần mềm độc lập; `None` (in `SKIPPED`) nếu máy không có adapter, trừ khi `MACON_REQUIRE_GPU`.
fn standalone() -> Option<OffscreenRenderer> {
    match OffscreenRenderer::new(software()) {
        Ok(renderer) => Some(renderer),
        Err(e @ Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
            println!("SKIPPED: {e}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

/// Gọi `f(bước, ctx)` ở mỗi sự kiện, trừ khung và `TextureStatus`: bước 0 là `Resized` đầu, sau đó mỗi bước một hẹn giờ; `last` là bước cuối.
struct Steps<F> {
    step: usize,
    last: usize,
    f: F,
}

impl<F: FnMut(usize, &mut Context)> App for &mut Steps<F> {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        if event == PlatformEvent::RedrawRequested {
            ctx.clear(Color::BLACK);
            return;
        }
        if matches!(event, PlatformEvent::TextureStatus { .. }) {
            return;
        }
        (self.f)(self.step, ctx);
        if self.step == self.last {
            ctx.exit();
        } else {
            ctx.set_timer_after(Duration::from_millis(50))
                .expect("timer");
        }
        self.step += 1;
    }
}

/// Chạy tới hết bước `last`; trả (số khung vẽ được, số lần thử tạo bộ vẽ).
fn run_steps(last: usize, f: impl FnMut(usize, &mut Context)) -> (u32, u32) {
    let mut config = HeadlessConfig::new(Size::new(8.0, 8.0));
    config.time = TimeMode::Virtual;
    config.prefer_software = true;
    config.duration = Some(Duration::from_secs(10));
    let created = CREATIONS.with(std::cell::Cell::get);
    let mut frames = 0;
    let mut app = Steps { step: 0, last, f };
    drive_with(
        config,
        InputScript::new(),
        &mut app,
        |_| frames += 1,
        &VirtualPacer(ManualClock::new()),
        || Ok(TextSystem::deterministic()),
    )
    .expect("the run ends normally");
    assert_eq!(app.step, last + 1, "mọi bước đã chạy");
    (frames, CREATIONS.with(std::cell::Cell::get) - created)
}

fn create(ctx: &mut Context) -> Result<TextureHandle, Error> {
    ctx.service()?.create_texture(&pixel())
}

fn status(ctx: &mut Context, texture: TextureHandle) -> Result<TextureStatus, Error> {
    ctx.service()?.texture_status(texture)
}

/// T31 (V8, H1, hàng H0 của hai hàm tạo).
#[test]
fn headless_first_resource_call_creates_the_renderer() {
    let _watchdog = crate::offscreen::test_watchdog();
    let Some(empty) = standalone() else { return };
    for (blocking, want) in [
        (false, TextureStatus::Pending),
        (true, TextureStatus::Ready),
    ] {
        // Các cột số của hợp đồng: so với một bộ vẽ mới chưa có texture nào.
        let mut resources = HeadlessResources::new(software());
        let texture = with_context(Some(&mut resources), |ctx| {
            let service = ctx.service().expect("headless always has one");
            if blocking {
                service.create_texture_blocking(&pixel())
            } else {
                service.create_texture(&pixel())
            }
        })
        .expect("created");
        let renderer = resources.renderer.as_mut().expect("created lazily");
        let change = renderer
            .observe_texture(texture)
            .since(empty.observe_texture(texture).before_create());
        assert_eq!(change, (Some(1), 1, 4, 0, false, 0));
        assert_eq!(renderer.texture_status(texture), Ok(want));
        let reports = renderer.flush_resources();
        assert_eq!(reports, Ok(vec![(texture, TextureStatus::Ready)]));
    }

    // Qua `App::event`: lỗi tạo không dính lại, bộ vẽ dùng chung cho mọi sự kiện sau, không cần vẽ khung nào.
    NO_ADAPTER.with(|n| n.set(1));
    let mut texture = None;
    let ran = run_steps(1, |step, ctx| {
        if step == 0 {
            assert_eq!(ctx.resource_stats().gpu_bytes_held, 0);
            let refused = create(ctx);
            assert!(matches!(refused, Err(Error::NoAdapter(_))), "{refused:?}");
            texture = Some(create(ctx).expect("the second attempt succeeds"));
        }
        let texture = texture.expect("created at step 0");
        // Lượt phát giữa hai bước đã phân giải lần tạo.
        let want = if step == 0 {
            TextureStatus::Pending
        } else {
            TextureStatus::Ready
        };
        assert_eq!(status(ctx, texture), Ok(want));
        if step == 1 {
            assert!(ctx.resource_stats().gpu_bytes_held >= 4);
            let service = ctx.service().expect("service");
            assert!(service.max_texture_dimension().is_some());
            service.destroy_texture(texture).expect("live");
        }
    });
    assert_eq!(ran, (0, 2), "một lần hỏng, một lần được");
}

/// T32 (V8, H1, hàng H0 của các lời gọi khác).
#[test]
fn headless_queries_do_not_create_the_renderer() {
    let ran = run_steps(1, |_, ctx| {
        let (img, texture) = (pixel(), foreign_handle());
        let service = ctx.service().expect("headless always has one");
        let results = [
            service.update_texture(texture, (0, 0), &img),
            service.update_texture_blocking(texture, (0, 0), &img),
            service.destroy_texture(texture),
            service.texture_info(texture).map(drop),
            service.texture_status(texture).map(drop),
        ];
        for (i, result) in results.into_iter().enumerate() {
            assert!(
                matches!(result, Err(Error::InvalidHandle(_))),
                "{i}: {result:?}"
            );
        }
        assert_eq!(service.max_texture_dimension(), None);
        assert_eq!(ctx.resource_stats().gpu_bytes_held, 0);
    });
    assert_eq!(ran, (0, 0));
}

/// T33 (V8, H1): thiếu adapter là lỗi của chính lời gọi, không dừng lần chạy, và lần sau thử lại.
#[test]
fn headless_create_reports_a_missing_adapter() {
    NO_ADAPTER.with(|n| n.set(4));
    let ran = run_steps(1, |_, ctx| {
        let first = create(ctx).map(drop);
        let service = ctx.service().expect("headless always has one");
        let second = service.create_texture_blocking(&pixel()).map(drop);
        for result in [first, second] {
            assert!(matches!(result, Err(Error::NoAdapter(_))), "{result:?}");
        }
    });
    assert_eq!(ran, (0, 4));
}

/// T34 (H2): bộ vẽ tạo trong `App::event` có đúng các cache trong sổ của runner như bộ vẽ tạo ở khung đầu, và khung sau
/// dùng lại chính nó.
#[test]
fn headless_lazy_renderer_joins_the_runner_ledger() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let caches = |ctx: &Context| {
        let mut names: Vec<_> = ctx
            .memory_stats()
            .caches
            .iter()
            .map(|c| (c.name, c.instance))
            .collect();
        names.sort_unstable();
        names
    };
    let mut lazy = Vec::new();
    let ran = run_steps(2, |step, ctx| {
        if step == 0 {
            create(ctx).expect("created");
        }
        lazy.push(caches(ctx));
        if step == 1 {
            ctx.draw(DisplayList::new());
        }
    });
    assert_eq!(ran, (1, 1), "khung vẽ bằng chính bộ vẽ đã tạo");
    let mut drawn = Vec::new();
    let ran = run_steps(1, |step, ctx| {
        drawn.push(caches(ctx));
        if step == 0 {
            ctx.draw(DisplayList::new());
        }
    });
    assert_eq!(ran, (1, 1));
    let names = |list: &[(&'static str, u64)]| list.iter().map(|c| c.0).collect::<Vec<_>>();
    assert!(
        lazy[1].len() > lazy[0].len(),
        "sự kiện kế tiếp đã thấy cache"
    );
    assert_eq!(names(&lazy[1]), names(&drawn[1]));
    assert_eq!(lazy[2], lazy[1], "vẽ khung không đăng ký lại");
}

const TIGHT: ResourceBudget = ResourceBudget {
    max_gpu_bytes: 1,
    max_cpu_bytes: 1 << 20,
};

fn accepted(ctx: &mut Context) -> bool {
    match create(ctx) {
        Ok(_) => true,
        Err(Error::Budget(_)) => false,
        Err(other) => panic!("{other:?}"),
    }
}

/// T35 (V7a).
#[test]
fn budget_raise_takes_effect_in_the_next_event() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let mut seen = Vec::new();
    run_steps(2, |step, ctx| {
        if step == 0 {
            seen.push(accepted(ctx));
            ctx.set_budget(TIGHT);
        } else {
            seen.push(accepted(ctx));
            ctx.set_budget(ResourceBudget::default());
            seen.push(accepted(ctx));
        }
    });
    assert_eq!(seen, [true, false, false, true, true]);
}

/// T36 (V7b).
#[test]
fn budget_cut_takes_effect_in_the_next_event() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let mut seen = Vec::new();
    let mut first = None;
    run_steps(1, |step, ctx| {
        if step == 0 {
            first = Some(create(ctx).expect("created"));
            ctx.set_budget(TIGHT);
        }
        seen.push(accepted(ctx));
        // Texture đã có không bị thu hồi khi ngân sách giảm: lượt phát giữa hai bước vẫn đưa nó tới `Ready`.
        let first = first.expect("created at step 0");
        let expected = [TextureStatus::Pending, TextureStatus::Ready][step];
        assert_eq!(status(ctx, first), Ok(expected));
    });
    assert_eq!(seen, [true, false]);
}

/// T37 (V7c): gọi `set_budget` trước hay sau `create` trong cùng một sự kiện cho cùng kết quả.
#[test]
fn budget_call_order_inside_an_event_is_irrelevant() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let run = |budget_first: bool| {
        let mut seen = Vec::new();
        run_steps(3, |step, ctx| {
            let budget = [
                ResourceBudget::default(),
                TIGHT,
                ResourceBudget::default(),
                TIGHT,
            ][step];
            if budget_first {
                ctx.set_budget(budget);
            }
            seen.push(accepted(ctx));
            if !budget_first {
                ctx.set_budget(budget);
            }
        });
        seen
    };
    assert_eq!(run(true), [true, true, false, true]);
    assert_eq!(run(false), run(true));
}

/// T38 (V7d): các luật trên giữ cả khi chính lời gọi đó tạo bộ vẽ.
#[test]
fn budget_order_holds_before_the_lazy_renderer() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    // Đặt trong cùng sự kiện: chưa có hiệu lực, dù bộ vẽ được tạo sau lời gọi `set_budget`.
    let mut seen = Vec::new();
    let ran = run_steps(1, |step, ctx| {
        if step == 0 {
            ctx.set_budget(TIGHT);
        }
        seen.push(accepted(ctx));
    });
    assert_eq!((seen, ran), (vec![true, false], (0, 1)));
    // Đặt ở sự kiện trước, khi chưa có bộ vẽ: áp cho bộ vẽ lúc nó được tạo.
    let mut seen = Vec::new();
    let ran = run_steps(2, |step, ctx| match step {
        0 => ctx.set_budget(TIGHT),
        1 => {
            seen.push(accepted(ctx));
            ctx.set_budget(ResourceBudget::default());
        }
        _ => seen.push(accepted(ctx)),
    });
    assert_eq!((seen, ran), (vec![false, true], (0, 1)));
}

/// Số đo P2 của `changes/WP-T3.md` (không phải cổng CI, cần máy rảnh), qua `Context::service`.
/// `cargo test --release -p macon-engine --lib texture_service_overhead_timing -- --ignored --nocapture`.
#[test]
#[ignore = "đo, chạy tay (release)"]
fn texture_service_overhead_timing() {
    texture_overhead("texture_service_overhead", |ctx, img| {
        let texture = ctx.service().and_then(|s| s.create_texture(img));
        ctx.service()
            .and_then(|s| s.destroy_texture(texture.expect("create")))
            .expect("destroy");
    });
}

/// T56, số đo P2 của `changes/WP-T3.md`, qua API công khai của `Context`.
/// `cargo test --release -p macon-engine --lib public_texture_call_overhead_timing -- --ignored --nocapture`.
#[test]
#[ignore = "đo, chạy tay (release)"]
fn public_texture_call_overhead_timing() {
    texture_overhead("public_texture_call_overhead", |ctx, img| {
        let texture = ctx.create_texture(img).expect("create");
        ctx.destroy_texture(texture).expect("destroy");
    });
}

/// Tạo rồi huỷ một ảnh 1×1: A gọi thẳng `OffscreenRenderer`, B là `call`, trên cùng một bộ vẽ. Mỗi cặp là ABBA; in trung vị
/// các hiệu B − A và khoảng tin cậy 95 % theo thứ hạng.
fn texture_overhead(name: &str, call: impl Fn(&mut Context, &DecodedImage)) {
    const CALLS: u32 = 64;
    const PAIRS: usize = 401;
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let img = pixel();
    let mut resources = HeadlessResources::new(software());
    println!(
        "adapter: {}",
        resources
            .renderer_or_create()
            .expect("renderer")
            .adapter_name()
    );
    let per_call = |start: Instant| start.elapsed().as_secs_f64() * 1e6 / f64::from(CALLS);
    let settle = |resources: &mut HeadlessResources| {
        // Khung giữa hai mẫu (không tính giờ) để byte về.
        let renderer = resources.renderer_or_create().expect("renderer");
        renderer
            .render(
                &DisplayList::new(),
                Size::new(8.0, 8.0),
                1.0,
                Color::BLACK,
                None,
            )
            .expect("frame");
    };
    let direct = |resources: &mut HeadlessResources| {
        let renderer = resources.renderer_or_create().expect("renderer");
        let start = Instant::now();
        for _ in 0..CALLS {
            let texture = renderer.create_texture(&img).expect("create");
            renderer.destroy_texture(texture).expect("destroy");
        }
        let us = per_call(start);
        settle(resources);
        us
    };
    let through = |resources: &mut HeadlessResources| {
        let us = with_context(Some(&mut *resources), |ctx| {
            let start = Instant::now();
            for _ in 0..CALLS {
                call(ctx, &img);
            }
            per_call(start)
        });
        settle(resources);
        us
    };
    let mut pair = || {
        let a1 = direct(&mut resources);
        let b1 = through(&mut resources);
        let b2 = through(&mut resources);
        let a2 = direct(&mut resources);
        (a1.midpoint(a2), b1.midpoint(b2))
    };
    for _ in 0..10 {
        pair();
    }
    let samples: Vec<(f64, f64)> = (0..PAIRS).map(|_| pair()).collect();
    let sorted = |f: fn(&(f64, f64)) -> f64| {
        let mut v: Vec<f64> = samples.iter().map(f).collect();
        v.sort_by(f64::total_cmp);
        v
    };
    let (a, b, diff) = (sorted(|s| s.0), sorted(|s| s.1), sorted(|s| s.1 - s.0));
    // Hạng của khoảng tin cậy 95 % cho trung vị của 401 mẫu: 200 ± 1,96·√401/2.
    let (low, high) = (diff[180], diff[220]);
    println!(
        "{name}: direct p50 {:.3} us, context p50 {:.3} us, median difference {:.3} us, \
         95% CI [{low:.3}, {high:.3}] us ({PAIRS} ABBA pairs)",
        a[PAIRS / 2],
        b[PAIRS / 2],
        diff[PAIRS / 2],
    );
}

/// Chạy `f` ở mọi sự kiện, đồng hồ ảo, tới hết một giây hoặc `max_events`; trả (kết quả, sự kiện đã nhận, số khung vẽ được).
fn run_events(
    max_events: u64,
    f: impl FnMut(&PlatformEvent, &mut Context),
) -> (Result<(), Error>, Vec<PlatformEvent>, u32) {
    run_script(InputScript::new(), max_events, f)
}

/// Như [`run_events`], kèm kịch bản.
fn run_script(
    script: InputScript,
    max_events: u64,
    f: impl FnMut(&PlatformEvent, &mut Context),
) -> (Result<(), Error>, Vec<PlatformEvent>, u32) {
    run_for(Duration::from_secs(1), script, max_events, f)
}

/// Như [`run_script`], tới hết `duration`.
fn run_for(
    duration: Duration,
    script: InputScript,
    max_events: u64,
    f: impl FnMut(&PlatformEvent, &mut Context),
) -> (Result<(), Error>, Vec<PlatformEvent>, u32) {
    struct Logged<F>(Vec<PlatformEvent>, F);
    impl<F: FnMut(&PlatformEvent, &mut Context)> App for &mut Logged<F> {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            (self.1)(&event, ctx);
            self.0.push(event);
        }
    }
    let config = HeadlessConfig::new(Size::new(8.0, 8.0))
        .with_time(TimeMode::Virtual)
        .with_prefer_software(true)
        .with_duration(Some(duration))
        .with_max_events(max_events);
    let mut app = Logged(Vec::new(), f);
    let mut frames = 0;
    let ran = drive_with(
        config,
        script,
        &mut app,
        |_| frames += 1,
        &VirtualPacer(ManualClock::new()),
        || Ok(TextSystem::deterministic()),
    );
    (ran, app.0, frames)
}

/// Các sự kiện texture trong `events`.
fn statuses(events: &[PlatformEvent]) -> Vec<(TextureHandle, TextureStatus)> {
    let status = |event: &PlatformEvent| match event {
        PlatformEvent::TextureStatus { texture, status } => Some((*texture, *status)),
        _ => None,
    };
    events.iter().filter_map(status).collect()
}

/// Tên ngắn của từng sự kiện, theo thứ tự.
fn kinds(events: &[PlatformEvent]) -> Vec<&'static str> {
    let kind = |event: &PlatformEvent| match event {
        PlatformEvent::Resized { .. } => "Resized",
        PlatformEvent::Timer(_) => "Timer",
        PlatformEvent::TextureStatus { .. } => "Texture",
        PlatformEvent::RedrawRequested => "Redraw",
        PlatformEvent::Frame(FrameOutcome::GpuError(Error::DeviceLost(_))) => "Lost",
        PlatformEvent::GpuRestored => "Restored",
        PlatformEvent::GpuUnavailable(_) => "Unavailable",
        other => panic!("{other:?}"),
    };
    events.iter().map(kind).collect()
}

fn update(ctx: &mut Context, texture: TextureHandle) {
    let service = ctx.service().expect("a renderer");
    service
        .update_texture(texture, (0, 0), &pixel())
        .expect("accepted");
}

const FAILED: TextureStatus = TextureStatus::Failed(TextureFailure::Validation);

/// T40 (V15, E1): mỗi lần chuyển một sự kiện, gộp các cập nhật của cùng một callback; đọc trạng thái không sinh sự kiện.
#[test]
fn headless_sends_one_event_per_transition() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let mut texture = None;
    let mut step = 0;
    let (ran, events, _) = run_events(1_000, |event, ctx| {
        if let PlatformEvent::TextureStatus { texture, status } = event {
            assert_eq!(self::status(ctx, *texture), Ok(*status), "lúc phát");
            return;
        }
        match step {
            0 => {
                let made = create(ctx).expect("created");
                update(ctx, made);
                update(ctx, made);
                assert_eq!(status(ctx, made), Ok(TextureStatus::Pending));
                texture = Some(made);
            }
            1 => update(ctx, texture.expect("made")),
            2 => assert_eq!(
                status(ctx, texture.expect("made")),
                Ok(TextureStatus::Ready)
            ),
            3 => {
                arm_fault(FaultPoint::ApplyAfterWrite, Fault::Validation);
                update(ctx, texture.expect("made"));
            }
            4 => assert_eq!(status(ctx, texture.expect("made")), Ok(FAILED)),
            _ => return,
        }
        step += 1;
        ctx.set_timer_after(Duration::from_millis(10))
            .expect("timer");
    });
    ran.expect("the run ends normally");
    let texture = texture.expect("made");
    let ready = (texture, TextureStatus::Ready);
    assert_eq!(statuses(&events), [ready, ready, (texture, FAILED)]);
}

/// Lỗi GPU thật không tiêu lỗi của kịch bản: lỗi đó còn cho thao tác kế tiếp.
#[test]
fn a_real_gpu_failure_does_not_use_up_a_scripted_one() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let script = InputScript::new()
        .with_texture_failure(Duration::ZERO, TextureFailure::OutOfMemory)
        .expect("valid");
    let mut made = Vec::new();
    let (ran, events, _) = run_script(script, 100, |event, ctx| {
        if matches!(event, PlatformEvent::Resized { .. }) {
            arm_fault(FaultPoint::Make, Fault::Validation);
            made.extend((0..3).map(|_| create(ctx).expect("accepted")));
        }
    });
    ran.expect("the run ends normally");
    let scripted = TextureStatus::Failed(TextureFailure::OutOfMemory);
    assert_eq!(
        statuses(&events),
        [
            (made[0], FAILED),
            (made[1], scripted),
            (made[2], TextureStatus::Ready)
        ]
    );
}

/// T41 (V8, E3).
#[test]
fn headless_app_that_never_draws_gets_its_event() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let mut made = None;
    let (ran, events, frames) = run_events(1_000, |event, ctx| {
        if matches!(event, PlatformEvent::Resized { .. }) {
            made = Some(create(ctx).expect("created"));
        }
    });
    ran.expect("the run ends normally");
    assert_eq!(kinds(&events), ["Resized", "Texture"]);
    let made = made.expect("made");
    assert_eq!(statuses(&events), [(made, TextureStatus::Ready)]);
    assert_eq!(frames, 0);
}

/// T42 (V15, E2): huỷ khi còn chờ, và huỷ khi báo cáo đã ở trong lượt đang phát.
#[test]
fn destroy_while_pending_sends_no_event() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let mut live = Vec::new();
    let (ran, events, _) = run_events(1_000, |event, ctx| match event {
        PlatformEvent::Resized { .. } => {
            let gone = create(ctx).expect("created");
            ctx.service()
                .expect("a renderer")
                .destroy_texture(gone)
                .expect("live");
            live = (0..2).map(|_| create(ctx).expect("created")).collect();
        }
        PlatformEvent::TextureStatus { texture, .. } => {
            live.retain(|t| t != texture);
            for other in live.drain(..) {
                let service = ctx.service().expect("a renderer");
                service.destroy_texture(other).expect("live");
            }
        }
        _ => {}
    });
    ran.expect("the run ends normally");
    assert_eq!(kinds(&events), ["Resized", "Texture"]);
}

/// T43 (E4): cập nhật ở mỗi sự kiện sinh lượt mới, không kéo dài lượt đang phát: việc cùng mốc vẫn chen được vào. Cập nhật
/// mãi thì chạm `max_events`, không treo.
#[test]
fn handler_that_updates_does_not_starve_the_loop() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let (ran, events, frames) = run_events(20, |event, ctx| match event {
        PlatformEvent::Resized { .. } => {
            create(ctx).expect("created");
            ctx.request_redraw();
        }
        PlatformEvent::TextureStatus { texture, .. } => {
            update(ctx, *texture);
            ctx.set_timer_after(Duration::ZERO).expect("timer");
        }
        PlatformEvent::RedrawRequested => ctx.clear(Color::BLACK),
        _ => {}
    });
    assert!(matches!(ran, Err(Error::Budget(_))), "{ran:?}");
    assert_eq!(events.len(), 20);
    assert_eq!(
        kinds(&events)[..7],
        [
            "Resized", "Texture", "Redraw", "Timer", "Texture", "Timer", "Texture"
        ]
    );
    assert_eq!(frames, 1);
}

/// T44 (E1, E4), ví dụ ở mục 4.2: callback của texture thứ nhất đổi texture chưa phát thì sự kiện của nó, trong chính lượt
/// này, mang trạng thái mới; đổi texture đã phát thì sự kiện mới để lượt sau.
#[test]
fn handler_that_settles_another_texture_sends_its_new_status() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let mut made = Vec::new();
    let mut seen = Vec::new();
    let (ran, events, _) = run_events(1_000, |event, ctx| match event {
        PlatformEvent::Resized { .. } => {
            made = (0..2).map(|_| create(ctx).expect("created")).collect();
        }
        PlatformEvent::TextureStatus { texture, .. } => {
            seen.push(*texture);
            let service = ctx.service().expect("a renderer");
            if seen.len() == 1 {
                let other = made.iter().find(|t| *t != texture).expect("two textures");
                arm_fault(FaultPoint::ApplyAfterWrite, Fault::Validation);
                let updated = service.update_texture_blocking(*other, (0, 0), &pixel());
                assert!(matches!(updated, Err(Error::Device(_))), "{updated:?}");
                ctx.set_timer_after(Duration::ZERO).expect("timer");
            } else if seen.len() == 2 {
                service
                    .update_texture_blocking(seen[0], (0, 0), &pixel())
                    .expect("updated");
            }
        }
        _ => {}
    });
    ran.expect("the run ends normally");
    assert_eq!(
        kinds(&events),
        ["Resized", "Texture", "Texture", "Timer", "Texture"]
    );
    let (first, other) = (seen[0], seen[1]);
    assert_ne!(first, other);
    let ready = (first, TextureStatus::Ready);
    assert_eq!(statuses(&events), [ready, (other, FAILED), ready]);
}

/// T45 (H1, E2), hai trạng thái N và H0: lượt phát không có bộ vẽ không phát gì và không tạo bộ vẽ.
#[test]
fn turn_without_a_renderer_sends_nothing() {
    fn none(_: &mut ()) -> Option<&mut dyn TextureTurns> {
        None
    }
    fn turns(resources: &mut HeadlessResources) -> Option<&mut dyn TextureTurns> {
        Some(resources)
    }
    let created = CREATIONS.with(std::cell::Cell::get);
    assert!(!texture_turn(&mut (), none, |(), event| panic!(
        "{event:?}"
    )));
    let mut resources = HeadlessResources::new(software());
    let again = texture_turn(&mut resources, turns, |_, event| panic!("{event:?}"));
    assert!(!again && resources.renderer.is_none());
    let gone = foreign_handle();
    with_context(Some(&mut resources), |ctx| {
        assert!(matches!(status(ctx, gone), Err(Error::InvalidHandle(_))));
    });
    let (ran, events, frames) = run_events(1_000, |_, _| {});
    ran.expect("the run ends normally");
    assert_eq!((kinds(&events), frames), (vec!["Resized"], 0));
    assert_eq!(CREATIONS.with(std::cell::Cell::get), created);
}

/// T47 (E3): lượt phát xếp theo mốc của callback và dấu tạo lúc callback trả về: sau hẹn mà callback đặt cùng mốc, trước
/// khung nó xin, trước hẹn có mốc muộn hơn. Khung vẽ trước lượt phát không nuốt sự kiện.
#[test]
fn texture_event_order_with_timers_and_frames() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let (ran, events, frames) = run_events(1_000, |event, ctx| match event {
        PlatformEvent::Resized { .. } => {
            ctx.set_timer_after(Duration::from_millis(1))
                .expect("timer");
            create(ctx).expect("created");
            ctx.request_redraw();
            ctx.set_timer_after(Duration::ZERO).expect("timer");
        }
        PlatformEvent::RedrawRequested => {
            let drawn = create(ctx).expect("created");
            assert_eq!(status(ctx, drawn), Ok(TextureStatus::Pending));
            ctx.clear(Color::BLACK);
        }
        _ => {}
    });
    ran.expect("the run ends normally");
    assert_eq!(
        kinds(&events),
        ["Resized", "Timer", "Texture", "Redraw", "Texture", "Timer"]
    );
    assert_eq!(frames, 1);
}

/// T48 (V16, E5): `Ready` không tự xin khung. Revision và damage: `window_turn_matches_the_contract`.
#[test]
fn ready_event_requests_no_frame() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let (ran, events, frames) = run_events(1_000, |event, ctx| match event {
        PlatformEvent::Resized { .. } => ctx.request_redraw(),
        PlatformEvent::RedrawRequested => {
            ctx.clear(Color::BLACK);
            create(ctx).expect("created");
        }
        _ => {}
    });
    ran.expect("the run ends normally");
    assert_eq!(kinds(&events), ["Resized", "Redraw", "Texture"]);
    assert_eq!(frames, 1);
}

/// T49 (V15, L1): mất device giữa một lần tạo. Texture còn chờ báo `Failed(DeviceLost)` đúng một lần, texture đã `Ready`
/// không có sự kiện mới, và kết quả đó tới giữa lúc báo mất và `GpuRestored`. Hàng L, LP, LD của bảng 3.3: `window_turn_matches_the_contract`.
#[test]
fn device_loss_reports_pending_textures_once() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let mut pending = Vec::new();
    let mut ready = None;
    let (ran, events, _) = run_events(1_000, |event, ctx| match event {
        PlatformEvent::Resized { .. } => {
            ready = Some(create(ctx).expect("created"));
            ctx.set_timer_after(Duration::from_millis(10))
                .expect("timer");
        }
        PlatformEvent::Timer(_) if pending.is_empty() => {
            pending.push(create(ctx).expect("created"));
            arm_fault(FaultPoint::ApplyAfterWrite, Fault::DeviceLost);
            // Mất device trong chính lời gọi: lần cập nhật đã được nhận hay bị từ chối đều hợp lệ, lần tạo thì còn chờ.
            let service = ctx.service().expect("a renderer");
            let _ = service.update_texture(pending[0], (0, 0), &pixel());
            assert!(matches!(create(ctx), Err(Error::DeviceLost(_))));
            ctx.set_timer_after(Duration::from_millis(10))
                .expect("timer");
        }
        _ => {}
    });
    ran.expect("the run ends normally");
    let lost = TextureStatus::Failed(TextureFailure::DeviceLost);
    let ready = ready.expect("made");
    assert_eq!(
        statuses(&events),
        [(ready, TextureStatus::Ready), (pending[0], lost)]
    );
    assert_eq!(
        kinds(&events),
        [
            "Resized", "Texture", "Timer", "Lost", "Texture", "Restored", "Redraw", "Timer"
        ]
    );
}

/// Phần headless của T50: cùng ứng dụng, cùng chuỗi sự kiện như vòng lặp cửa sổ mô phỏng.
#[test]
fn headless_sends_the_conformance_texture_events() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let mut app = conformance::TextureApp::default();
    let (ran, _, _) = run_events(1_000, |event, ctx| app.event(event.clone(), ctx));
    ran.expect("the run ends normally");
    assert_eq!(app.log, conformance::expected_textures());
}

fn losses(at_ms: &[u64]) -> InputScript {
    at_ms.iter().fold(InputScript::new(), |script, at| {
        script
            .with_gpu_loss(Duration::from_millis(*at))
            .expect("room")
    })
}

/// Issue #299: chưa có bộ vẽ thì ứng dụng vẫn nhận đúng chuỗi sự kiện của cửa sổ, và không có adapter nào được hỏi tới.
#[test]
fn a_scripted_gpu_loss_without_a_renderer_needs_no_adapter() {
    let created = CREATIONS.with(std::cell::Cell::get);
    let mut during = None;
    let (ran, events, frames) = run_script(losses(&[10]), 100, |event, ctx| {
        if matches!(event, PlatformEvent::Frame(_)) {
            during = Some(create(ctx));
        }
    });
    ran.expect("the run ends normally");
    assert_eq!(kinds(&events), ["Resized", "Lost", "Restored", "Redraw"]);
    assert_eq!(frames, 0);
    assert!(
        matches!(during, Some(Err(Error::DeviceLost(_)))),
        "{during:?}"
    );
    assert_eq!(CREATIONS.with(std::cell::Cell::get), created);
}

/// Issue #299: texture chết cùng bộ vẽ, kết quả còn chờ tới trước `GpuRestored`, và ứng dụng nạp lại được ngay trong sự kiện đó.
#[test]
fn a_scripted_gpu_loss_kills_textures_until_the_app_reloads_them() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let mut old = None;
    let mut new = None;
    let (ran, events, frames) = run_script(losses(&[20]), 100, |event, ctx| match event {
        PlatformEvent::Resized { .. } => {
            ctx.set_timer_after(Duration::from_millis(20))
                .expect("timer");
            old = Some(create(ctx).expect("created"));
        }
        PlatformEvent::RedrawRequested => ctx.draw(DisplayList::new()),
        PlatformEvent::Frame(_) => {
            assert!(matches!(create(ctx), Err(Error::DeviceLost(_))));
        }
        PlatformEvent::GpuRestored => {
            let old = old.expect("made");
            assert!(matches!(status(ctx, old), Err(Error::InvalidHandle(_))));
            new = Some(create(ctx).expect("the new GPU works"));
        }
        _ => {}
    });
    ran.expect("the run ends normally");
    assert_eq!(
        kinds(&events),
        [
            "Resized", "Texture", "Lost", "Restored", "Timer", "Texture", "Redraw"
        ]
    );
    assert_eq!(frames, 1);
    let ready = |t: Option<TextureHandle>| (t.expect("made"), TextureStatus::Ready);
    assert_eq!(statuses(&events), [ready(old), ready(new)]);
}

/// Lưới 3D (ADR 0020 QĐ-4) ở headless: lần tạo đầu tạo bộ vẽ, đọc hay huỷ thì không; lưới chết cùng GPU, và ứng dụng tạo lại
/// được ngay trong `GpuRestored`. Cảnh còn giữ tay cầm cũ vẫn vẽ, vật bị bỏ và đếm.
#[test]
fn a_gpu_loss_kills_meshes_until_the_app_creates_them_again() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let mut old = None;
    let mut new = None;
    let mut counts = Vec::new();
    let mut lost_calls = 0;
    let (ran, _, frames) = run_script(losses(&[20]), 100, |event, ctx| match event {
        PlatformEvent::Resized { .. } => {
            let created = CREATIONS.with(std::cell::Cell::get);
            assert!(matches!(
                ctx.mesh_status(handle(0)),
                Err(Error::InvalidHandle(_))
            ));
            assert!(matches!(
                ctx.destroy_mesh(handle(0)),
                Err(Error::InvalidHandle(_))
            ));
            assert_eq!(CREATIONS.with(std::cell::Cell::get), created);
            let mesh = ctx.create_mesh(&cube(1.0)).expect("created");
            assert_eq!(CREATIONS.with(std::cell::Cell::get), created + 1);
            assert_eq!(ctx.mesh_status(mesh), Ok(MeshStatus::Ready));
            old = Some(mesh);
        }
        PlatformEvent::Frame(_) if new.is_none() => {
            lost_calls += 1;
            let mesh = old.expect("made");
            let lost = Err(Error::DeviceLost("simulated".into()));
            assert_eq!(ctx.create_mesh(&cube(1.0)), lost);
            assert_eq!(
                ctx.mesh_status(mesh),
                Err(Error::DeviceLost("simulated".into()))
            );
        }
        PlatformEvent::GpuRestored => {
            let mesh = old.expect("made");
            for result in [ctx.mesh_status(mesh).map(drop), ctx.destroy_mesh(mesh)] {
                assert!(matches!(result, Err(Error::InvalidHandle(_))), "{result:?}");
            }
            new = Some(ctx.create_mesh(&cube(1.0)).expect("the new GPU works"));
        }
        PlatformEvent::RedrawRequested => {
            let up = [0.0, 1.0, 0.0];
            let camera = Camera3d::new([3.0, 2.0, 4.0], [0.0; 3], up, 0.8, 0.1, 100.0);
            let cell = Rect::new(Point::new(0.0, 0.0), Size::new(32.0, 32.0));
            let objects: Vec<_> = [old, new]
                .into_iter()
                .flatten()
                .map(|mesh| Object3d::new(mesh, Color::WHITE))
                .collect();
            let light = Light3d::new(up, 0.5, 0.5);
            let mut list = DisplayList::new();
            list.push(Primitive::Scene3d(Scene3dPrimitive::new(
                cell,
                camera.expect("camera"),
                light,
                objects,
            )));
            ctx.draw(list);
            // Khung thứ hai đọc bộ đếm của khung thứ nhất.
            if counts.len() < 2 {
                ctx.request_redraw();
            }
            let d = ctx.resource_stats().diagnostics;
            counts.push((d.mesh_draws_skipped, d.scenes_skipped, d.over_budget));
        }
        _ => {}
    });
    ran.expect("the run ends normally");
    assert_eq!(lost_calls, 1);
    assert!(frames >= 2, "{frames}");
    assert_eq!(counts[0], (0, 0, 0));
    assert_eq!(counts[1], (1, 0, 0), "tay cầm cũ bị bỏ, lưới mới được vẽ");
}

/// Issue #299: mất nhiều lần, mỗi lần một bộ vẽ mới; cache của bộ vẽ cũ rời sổ của runner. App thoát giữa chừng thì không có
/// bộ vẽ mới.
#[test]
fn scripted_gpu_losses_repeat_and_stop_when_the_app_exits() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let mut caches = Vec::new();
    let mut buffers = Vec::new();
    let created = CREATIONS.with(std::cell::Cell::get);
    let (ran, events, frames) =
        run_script(
            losses(&[10, 20, 30, 40, 50]),
            100,
            |event, ctx| match event {
                PlatformEvent::RedrawRequested => {
                    let mut list = DisplayList::new();
                    let rect = Rect::new(Point::new(1.0, 1.0), Size::new(4.0, 4.0));
                    list.push_rect(RectPrimitive::new(rect, Color::WHITE));
                    ctx.draw(list);
                }
                PlatformEvent::Resized { .. } => ctx.request_redraw(),
                PlatformEvent::Frame(_) => caches.push(ctx.memory_stats().caches.len()),
                PlatformEvent::GpuRestored => buffers.push(ctx.resource_stats().buffers_created),
                _ => {}
            },
        );
    ran.expect("the run ends normally");
    assert_eq!(events.len(), 2 + 5 * 3);
    assert_eq!(frames, 6);
    assert_eq!(CREATIONS.with(std::cell::Cell::get) - created, 6);
    assert!(caches.iter().all(|n| *n == caches[0]), "{caches:?}");
    // Bộ đếm nối tiếp qua các bộ vẽ: mỗi khung cộng thêm.
    assert!(buffers[0] > 0, "{buffers:?}");
    assert!(buffers.is_sorted_by(|a, b| a < b), "{buffers:?}");

    let created = CREATIONS.with(std::cell::Cell::get);
    let (ran, events, _) = run_script(losses(&[10]), 100, |event, ctx| match event {
        PlatformEvent::Resized { .. } => {
            create(ctx).expect("created");
        }
        PlatformEvent::Frame(_) => ctx.exit(),
        _ => {}
    });
    ran.expect("the run ends normally");
    assert_eq!(kinds(&events), ["Resized", "Texture", "Lost"]);
    assert_eq!(CREATIONS.with(std::cell::Cell::get) - created, 1);
}

/// Issue #299: texture còn chờ kết quả lúc GPU mất được báo hỏng đúng một lần, giữa lúc báo mất và `GpuRestored`.
#[test]
fn a_scripted_gpu_loss_reports_pending_textures_before_the_new_gpu() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let at = Duration::from_millis(10);
    // Cùng mốc: lần mất đi trước lượt phát của texture vừa tạo.
    let script = InputScript::new()
        .with(at, PlatformEvent::FocusChanged(true))
        .and_then(|script| script.with_gpu_loss(at))
        .expect("room");
    let mut pending = None;
    let (ran, events, _) = run_script(script, 100, |event, ctx| {
        if matches!(event, PlatformEvent::FocusChanged(_)) {
            pending = Some(create(ctx).expect("created"));
        }
    });
    ran.expect("the run ends normally");
    let lost = TextureStatus::Failed(TextureFailure::DeviceLost);
    assert_eq!(statuses(&events), [(pending.expect("made"), lost)]);
    assert_eq!(
        kinds(&events[2..]),
        ["Lost", "Texture", "Restored", "Redraw"]
    );
}

/// Issue #299: ngân sách ứng dụng đã đặt áp cho bộ vẽ mới trước khi nó nhận `GpuRestored`.
#[test]
fn a_scripted_gpu_loss_keeps_the_budget() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let mut checked = false;
    let (ran, _, _) = run_script(losses(&[10]), 100, |event, ctx| match event {
        PlatformEvent::Resized { .. } => {
            create(ctx).expect("created");
            ctx.set_budget(TIGHT);
        }
        PlatformEvent::GpuRestored => {
            assert!(!accepted(ctx), "ngân sách mặc định thì nhận");
            checked = true;
        }
        _ => {}
    });
    ran.expect("the run ends normally");
    assert!(checked);
}

/// Huỷ device thật của bộ vẽ (tạo nó nếu chưa có); không để lại texture nào còn chờ.
fn lose(ctx: &mut Context) {
    let texture = create(ctx).expect("created");
    arm_fault(FaultPoint::ApplyAfterWrite, Fault::DeviceLost);
    let service = ctx.service().expect("a renderer");
    let _ = service.update_texture(texture, (0, 0), &pixel());
    service.destroy_texture(texture).expect("always allowed");
    assert!(matches!(create(ctx), Err(Error::DeviceLost(_))));
}

fn timer(ctx: &mut Context, ms: u64) {
    ctx.set_timer_after(Duration::from_millis(ms))
        .expect("timer");
}

/// Issue #291: device mất thật thì có bộ vẽ mới, theo thứ tự sự kiện của cửa sổ, và ứng dụng nạp lại được texture.
#[test]
fn a_lost_gpu_is_recreated_and_the_app_reloads_its_textures() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let created = CREATIONS.with(std::cell::Cell::get);
    let (mut old, mut new) = (None, None);
    let (ran, events, frames) = run_events(100, |event, ctx| match event {
        PlatformEvent::Resized { .. } => {
            old = Some(create(ctx).expect("created"));
            timer(ctx, 10);
        }
        PlatformEvent::Timer(_) => lose(ctx),
        PlatformEvent::GpuRestored => {
            let gone = status(ctx, old.expect("made"));
            assert!(matches!(gone, Err(Error::InvalidHandle(_))), "{gone:?}");
            new = Some(create(ctx).expect("the new GPU works"));
        }
        PlatformEvent::RedrawRequested => ctx.clear(Color::BLACK),
        _ => {}
    });
    ran.expect("the run ends normally");
    assert_eq!(
        kinds(&events),
        [
            "Resized", "Texture", "Timer", "Lost", "Restored", "Texture", "Redraw"
        ]
    );
    assert_eq!(frames, 1);
    let ready = |t: Option<TextureHandle>| (t.expect("made"), TextureStatus::Ready);
    assert_eq!(statuses(&events), [ready(old), ready(new)]);
    assert_eq!(CREATIONS.with(std::cell::Cell::get) - created, 2);
}

/// Issue #291: khung gặp device đã mất không kết thúc lần chạy; mỗi lần mất báo đúng một lần, và khung sau có ảnh.
#[test]
fn a_gpu_lost_in_a_frame_does_not_end_the_run() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let mut lost = false;
    let (ran, events, frames) = run_events(100, |event, ctx| match event {
        PlatformEvent::Resized { .. } => ctx.request_redraw(),
        PlatformEvent::RedrawRequested => {
            if !std::mem::replace(&mut lost, true) {
                lose(ctx);
            }
            ctx.clear(Color::BLACK);
        }
        _ => {}
    });
    ran.expect("the run ends normally");
    assert_eq!(
        kinds(&events),
        ["Resized", "Redraw", "Lost", "Restored", "Redraw"]
    );
    assert_eq!(frames, 1);
}

/// Issue #291: các lần thử theo lịch của cửa sổ. Lúc chờ, hẹn giờ vẫn tới, khung thì không; texture trả lỗi mất device, bộ
/// đếm giữ nguyên, và ngân sách đặt lúc đó áp cho bộ vẽ mới. Lần mất theo kịch bản rơi vào lúc này không có gì để mất.
#[test]
fn recovery_retries_on_schedule_while_the_app_keeps_running() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let (mut lost_at, mut restored_at) = (None, None);
    let mut buffers = 0;
    let mut waited = 0;
    let (ran, events, frames) = run_for(
        Duration::from_millis(1_500),
        losses(&[500]),
        100,
        |event, ctx| match event {
            PlatformEvent::Resized { .. } => ctx.request_redraw(),
            PlatformEvent::RedrawRequested => {
                let rect = Rect::new(Point::new(1.0, 1.0), Size::new(4.0, 4.0));
                let mut list = DisplayList::new();
                list.push_rect(RectPrimitive::new(rect, Color::WHITE));
                ctx.draw(list);
                if lost_at.is_none() {
                    timer(ctx, 10);
                }
            }
            PlatformEvent::Timer(_) if lost_at.is_none() => {
                buffers = ctx.resource_stats().buffers_created;
                lose(ctx);
                NO_ADAPTER.with(|n| n.set(2));
                lost_at = Some(ctx.now);
                timer(ctx, 300);
            }
            PlatformEvent::Timer(_) => {
                waited += 1;
                ctx.request_redraw();
                assert!(matches!(create(ctx), Err(Error::DeviceLost(_))));
                let service = ctx.service().expect("headless always has one");
                assert_eq!(service.destroy_texture(foreign_handle()), Ok(()));
                assert_eq!(service.max_texture_dimension(), None);
                let stats = ctx.resource_stats();
                assert_eq!(stats.gpu_bytes_held, 0);
                assert!(buffers > 0 && stats.buffers_created >= buffers, "{stats:?}");
                ctx.set_budget(TIGHT);
            }
            PlatformEvent::GpuRestored => {
                restored_at = Some(ctx.now);
                assert!(!accepted(ctx), "ngân sách mặc định thì nhận");
                assert!(ctx.resource_stats().buffers_created >= buffers);
                ctx.set_budget(ResourceBudget::default());
            }
            _ => {}
        },
    );
    ran.expect("the run ends normally");
    assert_eq!(
        kinds(&events),
        [
            "Resized", "Redraw", "Timer", "Lost", "Timer", "Restored", "Redraw"
        ]
    );
    assert_eq!((waited, frames), (1, 2));
    let waited = restored_at.expect("restored") - lost_at.expect("lost");
    assert_eq!(waited, Duration::from_secs(1), "lần thử thứ ba");
}

/// Issue #291: hết lượt thử thì ứng dụng nhận `GpuUnavailable` một lần, rồi `run` trả chính lỗi đó: không cửa sổ nào để
/// người dùng quay lại, và lần chạy không có ảnh không được coi là thành công.
#[test]
fn a_run_ends_with_the_error_when_the_gpu_does_not_come_back() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let created = CREATIONS.with(std::cell::Cell::get);
    let (ran, events, _) = run_for(
        Duration::from_secs(60),
        InputScript::new(),
        100,
        |event, ctx| {
            if matches!(event, PlatformEvent::Resized { .. }) {
                lose(ctx);
                NO_ADAPTER.with(|n| n.set(5));
            }
        },
    );
    assert!(matches!(ran, Err(Error::NoAdapter(_))), "{ran:?}");
    assert_eq!(kinds(&events), ["Resized", "Lost", "Unavailable"]);
    let error = ran.expect_err("checked above");
    assert_eq!(events.last(), Some(&PlatformEvent::GpuUnavailable(error)));
    assert_eq!(CREATIONS.with(std::cell::Cell::get) - created, 6);
}

/// Issue #291: ứng dụng làm mất GPU mãi thì lần thứ tư trong 5 phút là lần cuối.
#[test]
fn a_gpu_lost_again_and_again_ends_the_run() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let (ran, events, _) = run_events(100, |event, ctx| {
        if matches!(
            event,
            PlatformEvent::Resized { .. } | PlatformEvent::GpuRestored
        ) {
            lose(ctx);
        }
    });
    assert!(matches!(ran, Err(Error::DeviceLost(_))), "{ran:?}");
    assert_eq!(
        kinds(&events),
        [
            "Resized",
            "Lost",
            "Restored",
            "Lost",
            "Restored",
            "Lost",
            "Restored",
            "Lost",
            "Unavailable"
        ]
    );
}

/// Issue #291: hết `duration` lúc còn chờ GPU là lỗi, không phải một lần chạy tốt. Ứng dụng tự thoát thì vẫn là `Ok`, và
/// không có bộ vẽ mới.
#[test]
fn a_run_that_ends_without_a_gpu_reports_the_loss_unless_the_app_exits() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    for exits in [false, true] {
        let created = CREATIONS.with(std::cell::Cell::get);
        let (ran, events, _) = run_for(
            Duration::from_millis(100),
            InputScript::new(),
            100,
            |event, ctx| match event {
                PlatformEvent::Resized { .. } => {
                    lose(ctx);
                    NO_ADAPTER.with(|n| n.set(1));
                }
                PlatformEvent::Frame(_) if exits => ctx.exit(),
                _ => {}
            },
        );
        NO_ADAPTER.with(|n| n.set(0));
        assert_eq!(kinds(&events), ["Resized", "Lost"]);
        let created = CREATIONS.with(std::cell::Cell::get) - created;
        if exits {
            assert_eq!((ran, created), (Ok(()), 1));
        } else {
            assert!(matches!(ran, Err(Error::DeviceLost(_))), "{ran:?}");
            assert_eq!(created, 2);
        }
    }
}

/// Issue #291: vẽ rồi `exit` ngay trong khung đó (kiểu chụp một ảnh) mà khung mất GPU thì không có ảnh và ứng dụng chưa
/// được báo, nên `run` phải trả lỗi.
#[test]
fn exiting_from_the_frame_that_loses_the_gpu_is_still_an_error() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let (ran, events, frames) = run_events(100, |event, ctx| match event {
        PlatformEvent::Resized { .. } => ctx.request_redraw(),
        PlatformEvent::RedrawRequested => {
            lose(ctx);
            ctx.draw(DisplayList::new());
            ctx.exit();
        }
        _ => {}
    });
    assert!(matches!(ran, Err(Error::DeviceLost(_))), "{ran:?}");
    assert_eq!(kinds(&events), ["Resized", "Redraw"]);
    assert_eq!(frames, 0);
}

/// Issue #291 (như #311 ở cửa sổ): wgpu panic lúc thả bộ vẽ đã mất GPU thành lỗi của lần chạy, và không device nào được tạo nữa.
#[test]
fn a_panic_while_releasing_the_lost_gpu_ends_the_run_with_an_error() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let created = CREATIONS.with(std::cell::Cell::get);
    let (ran, events, _) = run_events(100, |event, ctx| {
        if matches!(event, PlatformEvent::Resized { .. }) {
            lose(ctx);
            CLOSE_PANICS.with(|p| p.set(true));
        }
    });
    CLOSE_PANICS.with(|p| p.set(false));
    assert!(matches!(ran, Err(Error::Device(_))), "{ran:?}");
    assert_eq!(kinds(&events), ["Resized", "Lost", "Unavailable"]);
    assert_eq!(CREATIONS.with(std::cell::Cell::get) - created, 1);
}

/// Issue #390: GPU không trả lời thì `OffscreenRenderer::release` để rò device chứ không huỷ nó, và báo lỗi.
#[test]
fn a_renderer_device_that_may_not_be_dropped_is_leaked() {
    let _watchdog = crate::offscreen::test_watchdog();
    let Some(renderer) = standalone() else {
        return;
    };
    let canary = renderer.device_canary();
    REFUSE_DROP.set(true);
    assert_eq!(renderer.release(), Err("refused by a test".into()));
    assert!(canary.upgrade().is_some(), "device đã bị huỷ");
}

/// Issue #390: việc thả trả `Err` (không panic) cũng là lỗi của lần chạy, và không device nào được tạo nữa.
#[test]
fn a_refused_release_of_the_lost_gpu_ends_the_run_with_an_error() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let created = CREATIONS.with(std::cell::Cell::get);
    let (ran, events, _) = run_events(100, |event, ctx| {
        if matches!(event, PlatformEvent::Resized { .. }) {
            lose(ctx);
            REFUSE_DROP.set(true);
        }
    });
    assert!(
        matches!(&ran, Err(Error::Device(why)) if why.contains("refused by a test")),
        "{ran:?}"
    );
    assert_eq!(kinds(&events), ["Resized", "Lost", "Unavailable"]);
    assert_eq!(CREATIONS.with(std::cell::Cell::get) - created, 1);
}

/// Issue #291: đang chạy bằng card thật mà chỉ còn card phần mềm thì chờ tiếp; chỉ lần thử cuối mới nhận nó. Vốn chạy bằng
/// card phần mềm thì nhận ngay (các test ở trên).
#[test]
fn only_the_last_attempt_replaces_a_real_card_with_a_software_one() {
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let mut resources = HeadlessResources::new(software());
    resources.renderer_or_create().expect("created");
    let start = Instant::now();
    let lost = Error::DeviceLost("test".into());
    assert_eq!(resources.discard(lost, start), Ok(()));
    let card = resources.card.as_mut().expect("the lost card");
    assert!(card.software, "bộ vẽ phần mềm: {card}");
    card.software = false;
    let mut attempts = 0;
    loop {
        attempts += 1;
        let at = resources.next_attempt().expect("another attempt");
        match resources.try_restore(|| at) {
            Restore::Waiting => {}
            Restore::Restored => break,
            Restore::GaveUp(e) => panic!("{e}"),
        }
    }
    assert_eq!(attempts, 5);
    assert_eq!(resources.lost(), None);
}

/// Issue #291, ADR 0014 9.13.6: mất rồi thay nhiều lần thì device cũ bị huỷ TRƯỚC khi có device mới, ảnh giống từng byte, và byte
/// đang giữ (của bộ vẽ lẫn của sổ) không tăng dần.
#[test]
fn repeated_losses_release_the_old_gpu_and_draw_the_same_image() {
    const ROUNDS: u32 = 50;
    let _watchdog = crate::offscreen::test_watchdog();
    if standalone().is_none() {
        return;
    }
    let area = Rect::new(Point::new(1.5, 2.5), Size::new(9.0, 8.0));
    let mut content = DisplayList::new();
    content.push_rect(RectPrimitive::new(area, Color::WHITE).rounded(3.0));
    let mut list = content.clone();
    list.push_viewport(ViewportPrimitive::new(
        area,
        Color::rgb(0.0, 0.0, 1.0),
        content,
    ));
    let ledger = MemoryLedger::new();
    let draw = |resources: &mut HeadlessResources| -> Image {
        resources.renderer_or_create().expect("a renderer");
        resources
            .attach_memory(&ledger)
            .expect("bộ vẽ cũ đã rời sổ");
        let renderer = resources.renderer.as_mut().expect("created");
        renderer
            .render(&list, Size::new(16.0, 16.0), 1.0, Color::BLACK, None)
            .expect("drawn")
    };
    let mut resources = HeadlessResources::new(software());
    let want = draw(&mut resources);
    let held = resources.stats().gpu_bytes_held;
    let kinds = ledger.memory_stats().kinds;
    let mut now = Instant::now();
    for round in 1..=ROUNDS {
        let canary = resources.renderer.as_ref().expect("live").device_canary();
        with_context(Some(&mut resources), lose);
        let reason = resources.broken().expect("lost");
        assert_eq!(resources.discard(reason, now), Ok(()), "lần {round}");
        assert!(
            canary.upgrade().is_none(),
            "lần {round}: còn ai giữ device cũ"
        );
        assert_eq!(resources.try_restore(|| now), Restore::Restored);
        assert!(draw(&mut resources) == want, "lần {round}: ảnh khác");
        assert_eq!(resources.stats().gpu_bytes_held, held, "lần {round}");
        assert_eq!(ledger.memory_stats().kinds, kinds, "lần {round}");
        // Đủ thưa để giới hạn số lần mất không chặn.
        now += Duration::from_secs(600);
    }

    // Vật canh thấy được chỗ rò.
    let renderer = resources.renderer.as_ref().expect("live");
    let (canary, leak) = (renderer.device_canary(), renderer.leaked_device());
    with_context(Some(&mut resources), lose);
    let reason = resources.broken().expect("lost");
    assert_eq!(resources.discard(reason, now), Ok(()));
    assert!(canary.upgrade().is_some(), "vật canh không phát hiện rò");
    drop(leak);
    assert!(canary.upgrade().is_none());
}
