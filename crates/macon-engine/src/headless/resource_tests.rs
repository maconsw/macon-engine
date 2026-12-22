//! T31–T39 của `changes/WP-T3.md`: bộ vẽ tạo lười của headless, và thứ tự ngân sách so với lời gọi texture.

use std::time::Duration;

use super::resources::{CREATIONS, HeadlessResources, NO_ADAPTER};
use super::{HeadlessConfig, InputScript, TimeMode, VirtualPacer, drive_with};
use crate::display_list::DisplayList;
use crate::error::Error;
use crate::geometry::{Color, Size};
use crate::graphics::texture::{TextureHandle, TextureStatus};
use crate::offscreen::{OffscreenConfig, OffscreenRenderer};
use crate::resource::ResourceBudget;
use crate::runtime::context::Context;
use crate::runtime::event::{App, PlatformEvent};
use crate::runtime::resources::tests::{foreign_handle, pixel, with_context};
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

/// Gọi `f(bước, ctx)` ở mỗi sự kiện: bước 0 là `Resized` đầu, sau đó mỗi bước một hẹn giờ; `last` là bước cuối.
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
        assert_eq!(status(ctx, texture), Ok(TextureStatus::Pending));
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
        // Texture đã có không bị thu hồi khi ngân sách giảm.
        let first = first.expect("created at step 0");
        assert_eq!(status(ctx, first), Ok(TextureStatus::Pending));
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

/// Số đo P2 của `changes/WP-T3.md` (không phải cổng CI, cần máy rảnh): tạo rồi huỷ một ảnh 1×1, A gọi thẳng
/// `OffscreenRenderer`, B qua `Context::service`, trên cùng một bộ vẽ. Mỗi cặp là ABBA; in trung vị các hiệu B − A và
/// khoảng tin cậy 95 % theo thứ hạng.
/// `cargo test --release -p macon-engine --lib texture_service_overhead_timing -- --ignored --nocapture`.
#[test]
#[ignore = "đo, chạy tay (release)"]
fn texture_service_overhead_timing() {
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
    let service = |resources: &mut HeadlessResources| {
        let us = with_context(Some(&mut *resources), |ctx| {
            let start = Instant::now();
            for _ in 0..CALLS {
                let texture = ctx
                    .service()
                    .and_then(|s| s.create_texture(&img))
                    .expect("create");
                ctx.service()
                    .and_then(|s| s.destroy_texture(texture))
                    .expect("destroy");
            }
            per_call(start)
        });
        settle(resources);
        us
    };
    let mut pair = || {
        let a1 = direct(&mut resources);
        let b1 = service(&mut resources);
        let b2 = service(&mut resources);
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
        "texture_service_overhead: direct p50 {:.3} us, service p50 {:.3} us, median difference {:.3} us, \
         95% CI [{low:.3}, {high:.3}] us ({PAIRS} ABBA pairs)",
        a[PAIRS / 2],
        b[PAIRS / 2],
        diff[PAIRS / 2],
    );
}
