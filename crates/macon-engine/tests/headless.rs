//! E3.2: `headless::run` với GPU thật (adapter phần mềm để ổn định). Cần adapter; thiếu thì
//! `skip_required` (với `MACON_REQUIRE_GPU` là lỗi).

mod common;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::{renderer, skip_required as skip};
use macon_engine::Error;
use macon_engine::display_list::{DisplayList, RectPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::headless::{HeadlessConfig, HeadlessRunner, InputScript, TimeMode, run};
use macon_engine::offscreen::Image;
use macon_engine::platform::{App, Context, PlatformEvent};
use macon_engine::profile::{FrameAttemptOutcome, FrameReport, FrameStats};

const SIZE: Size = Size::new(64.0, 48.0);
const PERIOD: Duration = Duration::from_millis(16);
const TICKS: u32 = 62; // 62 * 16 ms = 992 ms trong 1 s ảo

fn config(time: TimeMode, duration: Option<Duration>) -> HeadlessConfig {
    HeadlessConfig::new(SIZE)
        .with_time(time)
        .with_duration(duration)
        .with_prefer_software(true)
}

/// Khung thứ `frame` (1-based): ô vuông đỏ dịch sang phải 1 dp mỗi khung.
fn scene(frame: u32) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        Rect::new(Point::new(frame as f32, 10.0), Size::new(12.0, 12.0)),
        Color::rgb(1.0, 0.0, 0.0),
    ));
    list
}

/// Hẹn mỗi 16 ms; vẽ `scene(n)` ở khung thứ n.
struct Animation {
    ticks: u32,
    frames: u32,
}

impl App for Animation {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::Resized { .. } => {
                ctx.set_timer_after(PERIOD).unwrap();
            }
            PlatformEvent::Timer(_) => {
                self.ticks += 1;
                ctx.request_redraw();
                if self.ticks < TICKS {
                    ctx.set_timer_after(PERIOD).unwrap();
                }
            }
            PlatformEvent::RedrawRequested => {
                self.frames += 1;
                ctx.draw(scene(self.frames));
            }
            _ => {}
        }
    }
}

#[test]
fn virtual_animation_matches_directly_rendered_frames() {
    let _watchdog = common::watchdog!();
    let Some(mut direct) = renderer(true) else {
        return;
    };
    let mut images: Vec<Image> = Vec::new();
    let started = Instant::now();
    let cfg = config(TimeMode::Virtual, Some(Duration::from_secs(1)));
    match run(
        cfg,
        Animation {
            ticks: 0,
            frames: 0,
        },
        |image| images.push(image.clone()),
    ) {
        Ok(()) => {}
        Err(Error::NoAdapter(reason)) => return skip(&reason),
        Err(e) => panic!("{e}"),
    }
    // 1 s ảo chạy nhanh (không ngủ thật 1 s cho mỗi khung).
    assert!(
        started.elapsed() < Duration::from_secs(30),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(images.len(), TICKS as usize);
    for (i, image) in images.iter().enumerate() {
        let expected = direct
            .render(&scene(i as u32 + 1), SIZE, 1.0, Color::BLACK, None)
            .unwrap();
        assert_eq!(image, &expected, "khung {}", i + 1);
    }
}

#[test]
fn two_parallel_headless_runs_do_not_deadlock() {
    let _watchdog = common::watchdog!();
    if renderer(true).is_none() {
        return;
    }
    let handles: Vec<_> = (0..2)
        .map(|_| {
            std::thread::spawn(|| {
                let mut frames = 0;
                let cfg = config(TimeMode::Virtual, Some(Duration::from_millis(400)));
                run(
                    cfg,
                    Animation {
                        ticks: 0,
                        frames: 0,
                    },
                    |_| frames += 1,
                )
                .map(|()| frames)
            })
        })
        .collect();
    for handle in handles {
        assert_eq!(handle.join().unwrap().unwrap(), 400 / 16);
    }
}

/// Vẽ khung đầu (tạo renderer) rồi chờ `wake`; báo cho luồng chính khi đã vẽ xong và đang chờ.
struct WaitingAfterDraw {
    drew: Arc<AtomicBool>,
}

impl App for WaitingAfterDraw {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::Resized { .. } => ctx.draw(scene(1)),
            PlatformEvent::RedrawRequested => {
                self.drew.store(true, Ordering::SeqCst);
                let proxy = ctx.proxy();
                *PROXY.lock().unwrap() = Some(proxy);
            }
            PlatformEvent::Woken => ctx.exit(),
            _ => {}
        }
    }
}

static PROXY: Mutex<Option<macon_engine::scheduler::Proxy>> = Mutex::new(None);

#[test]
fn waiting_headless_does_not_hold_the_gpu_lock() {
    let _watchdog = common::watchdog!(60);
    let Some(mut other) = renderer(true) else {
        return;
    };
    let drew = Arc::new(AtomicBool::new(false));
    let drew_in = drew.clone();
    let loop_thread = std::thread::spawn(move || {
        let cfg = config(TimeMode::Real, None);
        run(cfg, WaitingAfterDraw { drew: drew_in }, |_| {})
    });
    let deadline = Instant::now() + Duration::from_secs(30);
    while !drew.load(Ordering::SeqCst) {
        assert!(Instant::now() < deadline, "headless không vẽ khung đầu");
        std::thread::sleep(Duration::from_millis(10));
    }
    // Headless đang chờ `wake`; nếu nó giữ khoá GPU thì dòng này treo (watchdog sẽ bắt).
    other
        .render(&scene(2), SIZE, 1.0, Color::BLACK, None)
        .unwrap();
    let proxy = PROXY.lock().unwrap().take().expect("proxy");
    proxy.wake().unwrap();
    loop_thread.join().unwrap().unwrap();
    // Sau khi vòng lặp kết thúc, `wake` trả lỗi, không panic.
    assert_eq!(proxy.wake(), Err(Error::EventLoop("closed".into())));
}

/// Vẽ một khung mỗi lần nhận `Resized` (khung đầu và khung sau `Resized` của kịch bản).
struct DrawOnResize;

impl App for DrawOnResize {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::Resized { .. } => ctx.request_redraw(),
            PlatformEvent::RedrawRequested => ctx.draw(scene(1)),
            _ => {}
        }
    }
}

#[test]
fn scripted_resize_changes_the_size_of_later_frames() {
    let _watchdog = common::watchdog!();
    if renderer(true).is_none() {
        return;
    }
    let script = InputScript::new()
        .with(
            Duration::from_millis(10),
            PlatformEvent::Resized {
                size: Size::new(32.0, 24.0),
                scale_factor: 1.5,
            },
        )
        .unwrap();
    let mut sizes: Vec<(u32, u32)> = Vec::new();
    let cfg = config(TimeMode::Virtual, Some(Duration::from_millis(100)));
    match HeadlessRunner::new(cfg)
        .with_script(script)
        .run(DrawOnResize, |image| {
            sizes.push((image.width, image.height))
        }) {
        Ok(()) => {}
        Err(Error::NoAdapter(reason)) => return skip(&reason),
        Err(e) => panic!("{e}"),
    }
    // Khung đầu ở 64x48 dp, tỉ lệ 1; khung sau `Resized` ở 32x24 dp, tỉ lệ 1,5 = 48x36 pixel.
    assert_eq!(sizes, vec![(64, 48), (48, 36)]);
}

#[test]
fn scripted_resize_to_an_invalid_size_fails_the_next_frame_with_an_error() {
    let _watchdog = common::watchdog!();
    if renderer(true).is_none() {
        return;
    }
    // `InputScript::push` không kiểm kích thước; khung vẽ sau đó trả `Error::InvalidSize`, không panic.
    let bad = [
        (Size::new(0.0, 0.0), 1.0),
        (Size::new(-5.0, 10.0), 1.0),
        (Size::new(f32::NAN, 10.0), 1.0),
        (Size::new(32.0, 24.0), 0.0),
        (Size::new(32.0, 24.0), f32::NAN),
    ];
    for (size, scale_factor) in bad {
        let script = InputScript::new()
            .with(
                Duration::from_millis(10),
                PlatformEvent::Resized { size, scale_factor },
            )
            .unwrap();
        let cfg = config(TimeMode::Virtual, Some(Duration::from_millis(100)));
        match HeadlessRunner::new(cfg)
            .with_script(script)
            .run(DrawOnResize, |_| {})
        {
            Err(Error::InvalidSize(_)) => {}
            Err(Error::NoAdapter(reason)) => return skip(&reason),
            other => panic!("{size:?} x{scale_factor}: cần Error::InvalidSize, được {other:?}"),
        }
    }
}

/// Nhật ký mỗi `RedrawRequested`: id app nhận và `frame_stats()` app thấy.
type FrameLog = Arc<Mutex<Vec<(Option<u64>, FrameStats)>>>;

/// Vẽ ở lần thử lẻ, bỏ ở lần thử chẵn; ghi id app nhận và `frame_stats()` ở mỗi `RedrawRequested`.
struct AlternateDraw {
    frames: u32,
    log: FrameLog,
}

impl App for AlternateDraw {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::RedrawRequested => {
                self.frames += 1;
                self.log
                    .lock()
                    .unwrap()
                    .push((ctx.frame_attempt_id(), ctx.frame_stats()));
                if self.frames % 2 == 1 {
                    ctx.draw(scene(self.frames));
                }
                if self.frames == 7 {
                    ctx.exit();
                } else {
                    ctx.request_redraw();
                }
            }
            PlatformEvent::Resized { .. } => ctx.request_redraw(),
            _ => {}
        }
    }
}

/// ADR 0017 QĐ-14.1 qua `HeadlessRunner` có vẽ thật: id lần thử tăng mỗi `RedrawRequested`, id present
/// chỉ tăng ở lần vẽ, app nhận đúng id do engine cấp.
#[test]
fn headless_frame_ids_with_real_drawing() {
    let _watchdog = common::watchdog!();
    let log = Arc::new(Mutex::new(Vec::new()));
    let app = AlternateDraw {
        frames: 0,
        log: log.clone(),
    };
    let mut images = 0;
    match run(
        config(TimeMode::Virtual, Some(Duration::from_secs(1))),
        app,
        |_| images += 1,
    ) {
        Ok(()) => {}
        Err(Error::NoAdapter(reason)) => return skip(&reason),
        Err(e) => panic!("{e}"),
    }
    assert_eq!(images, 4);
    let log = log.lock().unwrap();
    assert_eq!(log.len(), 7);
    // Lần thử k thấy `frame_stats()` của lần thử k − 1.
    let finished: Vec<FrameStats> = log[1..].iter().map(|(_, s)| *s).collect();
    for (k, (id, last)) in log.iter().enumerate() {
        assert_eq!(*id, Some(k as u64 + 1));
        assert_eq!(last.frame_attempt_id, k as u64);
    }
    let got: Vec<_> = finished
        .iter()
        .map(|s| (s.outcome, s.presented_frame_id))
        .collect();
    assert_eq!(
        got,
        [
            (FrameAttemptOutcome::Presented, Some(1)),
            (FrameAttemptOutcome::NotDrawn, None),
            (FrameAttemptOutcome::Presented, Some(2)),
            (FrameAttemptOutcome::NotDrawn, None),
            (FrameAttemptOutcome::Presented, Some(3)),
            (FrameAttemptOutcome::NotDrawn, None),
        ]
    );
    assert!(finished[0].primitives == 1 && finished[0].passes == 1);
    assert_eq!(finished[1].passes, 0, "không vẽ thì không có pass");
    let report = FrameReport::from_stats(&finished);
    assert_eq!((report.attempts, report.presented), (6, 3));
}
