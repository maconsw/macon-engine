//! Texture của ứng dụng qua API công khai của `Context`, chạy headless trên adapter phần mềm (WP-T3, T52–T55).
//! Ma trận đầy đủ trạng thái × lời gọi nằm trong crate (`src/gpu/service_tests.rs`); ở đây chỉ dùng thứ ứng dụng thấy.
//! Không biên dịch cho `wasm32`: ở đó không có hai hàm `*_blocking`.
#![cfg(not(target_arch = "wasm32"))]

mod common;

use std::time::Duration;

use macon_engine::geometry::{Color, Size};
use macon_engine::graphics::image::DecodedImage;
use macon_engine::graphics::texture::{TextureHandle, TextureStatus};
use macon_engine::headless::{HeadlessConfig, TimeMode, run};
use macon_engine::platform::{App, Context, PlatformEvent};
use macon_engine::{Error, ResourceBudget};

/// Byte mà bộ vẽ giữ khi chưa vẽ gì: atlas glyph 2048² một byte mỗi pixel (`resource_snapshot.rs` ghim cùng số này).
const ATLAS: u64 = 2048 * 2048;

/// Gọi `f(bước, ctx)` ở `Resized` đầu tiên (bước 0) rồi ở mỗi hẹn giờ; thoát sau bước `last`. Khung chỉ xoá nền. Ghi mọi
/// `TextureStatus`.
struct Steps<'a, F> {
    step: usize,
    last: usize,
    f: F,
    events: &'a mut Vec<(TextureHandle, TextureStatus)>,
}

impl<F: FnMut(usize, &mut Context)> App for Steps<'_, F> {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::RedrawRequested => ctx.clear(Color::BLACK),
            PlatformEvent::TextureStatus { texture, status } => self.events.push((texture, status)),
            PlatformEvent::Resized { .. } | PlatformEvent::Timer(_) => {
                (self.f)(self.step, ctx);
                if self.step == self.last {
                    ctx.exit();
                } else {
                    ctx.set_timer_after(Duration::from_millis(1))
                        .expect("timer");
                }
                self.step += 1;
            }
            _ => {}
        }
    }
}

/// Chạy hết các bước; trả (số khung vẽ được, các sự kiện texture). `None` khi máy không có adapter.
fn run_steps(
    last: usize,
    f: impl FnMut(usize, &mut Context),
) -> Option<(u32, Vec<(TextureHandle, TextureStatus)>)> {
    // Kiểm adapter trước: lời gọi tạo texture trả `NoAdapter` cho `f`, không cho `run`.
    common::renderer(true)?;
    let config = HeadlessConfig::new(Size::new(8.0, 8.0))
        .with_time(TimeMode::Virtual)
        .with_duration(Some(Duration::from_secs(10)))
        .with_prefer_software(true);
    let (mut events, mut frames, mut steps) = (Vec::new(), 0, 0);
    let mut f = f;
    let app = Steps {
        step: 0,
        last,
        f: |step, ctx: &mut Context| {
            steps += 1;
            f(step, ctx);
        },
        events: &mut events,
    };
    run(config, app, |_| frames += 1).expect("the run ends normally");
    assert_eq!(steps, last + 1, "every step ran");
    Some((frames, events))
}

fn image(width: u32, height: u32) -> DecodedImage {
    let texels = (width * height) as usize;
    DecodedImage::from_rgba8(width, height, [10, 20, 30, 255].repeat(texels)).expect("image")
}

/// T64 (S5 của `changes/WP-T4.md`): `Context::resource_stats` là ảnh chụp lúc bắt đầu sự kiện, nên việc tạo và huỷ
/// texture trong một sự kiện chỉ thấy từ sự kiện sau.
#[test]
fn stats_snapshot_is_taken_before_the_event() {
    let _watchdog = common::watchdog!();
    let fields = |ctx: &Context| {
        let stats = ctx.resource_stats();
        (
            stats.textures,
            stats.texture_bytes,
            stats.pending_release_bytes,
        )
    };
    let mut texture = None;
    run_steps(2, |step, ctx| match step {
        0 => {
            texture = Some(ctx.create_texture(&image(3, 2)).expect("created"));
            assert_eq!(fields(ctx), (0, 0, 0), "created in this event");
        }
        1 => {
            assert_eq!(fields(ctx), (1, 24, 0), "created in an earlier event");
            ctx.destroy_texture(texture.expect("step 0")).expect("live");
            assert_eq!(fields(ctx), (1, 24, 0), "destroyed in this event");
        }
        _ => assert_eq!(fields(ctx), (0, 0, 24), "no frame since the destroy"),
    });
}

/// T52 (V15): vòng đời đầy đủ qua chín mục công khai; cập nhật liền nhau gộp một sự kiện; byte rời số liệu sau khi huỷ.
#[test]
fn public_texture_round_trip() {
    let _watchdog = common::watchdog!();
    let (mut handles, mut held) = (Vec::new(), 0);
    let ran = run_steps(3, |step, ctx| match step {
        0 => {
            assert_eq!(
                ctx.max_texture_dimension(),
                None,
                "asking creates no renderer"
            );
            let texture = ctx.create_texture(&image(3, 2)).expect("created");
            let info = ctx.texture_info(texture).expect("live");
            assert_eq!((info.width, info.height, info.bytes), (3, 2, 24));
            assert_eq!(info.status, TextureStatus::Pending);
            assert!(ctx.max_texture_dimension().is_some_and(|side| side >= 2048));
            for x in 0..2 {
                ctx.update_texture(texture, (x, 1), &image(1, 1))
                    .expect("updated");
            }
            assert_eq!(ctx.texture_status(texture), Ok(TextureStatus::Pending));
            handles.push(texture);
        }
        1 => {
            assert_eq!(ctx.texture_status(handles[0]), Ok(TextureStatus::Ready));
            let texture = ctx.create_texture_blocking(&image(4, 4)).expect("created");
            assert_eq!(ctx.texture_status(texture), Ok(TextureStatus::Ready));
            ctx.update_texture_blocking(texture, (0, 0), &image(4, 1))
                .expect("updated");
            assert_eq!(ctx.texture_status(texture), Ok(TextureStatus::Ready));
            handles.push(texture);
            ctx.request_redraw();
        }
        2 => {
            held = ctx.resource_stats().gpu_bytes_held;
            for &texture in &handles {
                ctx.destroy_texture(texture).expect("live");
                let again = ctx.destroy_texture(texture);
                assert!(matches!(again, Err(Error::InvalidHandle(_))), "{again:?}");
            }
            ctx.request_redraw();
        }
        _ => assert_eq!(ctx.resource_stats().gpu_bytes_held, held - 24 - 64),
    });
    let Some((frames, events)) = ran else { return };
    assert_eq!(frames, 2);
    let ready = |texture| (texture, TextureStatus::Ready);
    assert_eq!(events, [ready(handles[0]), ready(handles[1])]);
}

/// T53 (V9, V15): lỗi của từng lời gọi, và lời gọi bị từ chối không đổi texture.
#[test]
fn public_texture_errors_match_the_contract() {
    let _watchdog = common::watchdog!();
    let foreign = {
        let Some(mut other) = common::renderer(true) else {
            return;
        };
        other.create_texture(&image(1, 1)).expect("created")
    };
    let refuses = |ctx: &mut Context, texture: TextureHandle, when: &str| {
        let results = [
            ctx.update_texture(texture, (0, 0), &image(1, 1)),
            ctx.update_texture_blocking(texture, (0, 0), &image(1, 1)),
            ctx.destroy_texture(texture),
            ctx.texture_info(texture).map(drop),
            ctx.texture_status(texture).map(drop),
        ];
        for (call, result) in results.iter().enumerate() {
            assert!(
                matches!(result, Err(Error::InvalidHandle(_))),
                "{when}, {call}: {result:?}"
            );
        }
    };
    let mut live = None;
    let ran = run_steps(1, |step, ctx| {
        if step == 0 {
            refuses(ctx, foreign, "no renderer yet");
            assert_eq!(ctx.max_texture_dimension(), None);
            let texture = ctx.create_texture(&image(2, 2)).expect("created");
            refuses(ctx, foreign, "another renderer's");
            let gone = ctx.create_texture(&image(1, 1)).expect("created");
            ctx.destroy_texture(gone).expect("live");
            refuses(ctx, gone, "destroyed");
            live = Some(texture);
            return;
        }
        let texture = live.expect("created at step 0");
        let before = ctx.texture_info(texture).expect("live");
        assert_eq!(before.status, TextureStatus::Ready);
        let side = ctx.max_texture_dimension().expect("a renderer");
        let results = [
            ctx.create_texture(&image(side + 1, 1)).map(drop),
            ctx.create_texture_blocking(&image(1, side + 1)).map(drop),
            ctx.update_texture(texture, (1, 0), &image(2, 1)),
            ctx.update_texture_blocking(texture, (0, 2), &image(1, 1)),
        ];
        for (call, result) in results.iter().enumerate() {
            assert!(
                matches!(result, Err(Error::InvalidSize(_))),
                "{call}: {result:?}"
            );
        }
        assert_eq!(ctx.texture_info(texture), Ok(before), "nothing changed");
    });
    let Some((_, events)) = ran else { return };
    assert_eq!(events.len(), 1, "only the live texture: {events:?}");
}

/// Có tạo được ảnh 16×16 (1.024 byte) không; tạo được thì huỷ ngay.
fn fits(ctx: &mut Context) -> bool {
    match ctx.create_texture(&image(16, 16)) {
        Ok(texture) => {
            ctx.destroy_texture(texture).expect("live");
            true
        }
        Err(Error::Budget(_)) => false,
        Err(other) => panic!("{other:?}"),
    }
}

/// T54 (V7a–V7d): `set_budget` có hiệu lực từ sự kiện sau, không phụ thuộc thứ tự trong sự kiện, kể cả khi chưa có bộ vẽ.
/// Trần đặt đúng biên của ảnh 1.024 byte, và thiếu một byte.
#[test]
fn public_budget_order_in_one_event() {
    let _watchdog = common::watchdog!();
    let budget = |bytes| ResourceBudget::new(ATLAS + bytes, 1 << 20);
    let (exact, short) = (budget(1024), budget(1023));
    // (a), (b): nâng rồi hạ, và ngược lại. (c): gọi `set_budget` trước hay sau lời gọi tạo.
    for budget_first in [true, false] {
        let mut seen = Vec::new();
        let ran = run_steps(3, |step, ctx| {
            let next = [short, exact, short, exact][step];
            if budget_first {
                ctx.set_budget(next);
            }
            seen.push(fits(ctx));
            if !budget_first {
                ctx.set_budget(next);
            }
        });
        if ran.is_none() {
            return;
        }
        assert_eq!(
            seen,
            [true, false, true, false],
            "budget first: {budget_first}"
        );
    }
    // (d): ngân sách đặt khi chưa có bộ vẽ áp cho bộ vẽ mà lời gọi tạo ở sự kiện sau dựng nên.
    for (next, expected) in [(exact, true), (short, false)] {
        let mut seen = Vec::new();
        run_steps(1, |step, ctx| match step {
            0 => ctx.set_budget(next),
            _ => seen.push(fits(ctx)),
        });
        assert_eq!(seen, [expected]);
    }
}

/// T55 (V8): tạo texture ngay ở sự kiện đầu, trước mọi khung; sự kiện vẫn tới khi ứng dụng không vẽ gì.
#[test]
fn public_create_in_the_first_event_before_any_frame() {
    let _watchdog = common::watchdog!();
    let mut created = None;
    let ran = run_steps(1, |step, ctx| {
        if step == 0 {
            created = Some(ctx.create_texture(&image(1, 1)).expect("created"));
        }
    });
    let Some((frames, events)) = ran else { return };
    assert_eq!(frames, 0);
    let texture = created.expect("created at step 0");
    assert_eq!(events, [(texture, TextureStatus::Ready)]);
}
