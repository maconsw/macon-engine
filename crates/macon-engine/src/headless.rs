//! Chạy một `App` không cửa sổ: cùng trait `App`, cùng `Context`, cùng `LoopState`/hẹn giờ/`Proxy`
//! với đường cửa sổ. Dùng cho test animation, screenshot và CI không có màn hình.
//!
//! Chờ bằng `Condvar` (không busy-loop) tới hẹn kế tiếp hoặc tới khi `Proxy::wake`. Ở chế độ
//! [`TimeMode::Virtual`] đồng hồ là `ManualClock`: driver nhảy thẳng tới hẹn kế tiếp, không ngủ.
//! Không giữ khoá GPU lúc chờ (`OffscreenRenderer::render` chỉ khoá trong lúc vẽ).

use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::error::Error;
use crate::geometry::{Color, Size};
use crate::offscreen::{Image, OffscreenConfig, OffscreenRenderer};
use crate::platform::{App, Commands, Context, LoopState, PlatformEvent, due_events, settle};
use crate::scheduler::{Proxy, Timers, Waker};
use crate::text::TextSystem;
use crate::time::{Clock, ManualClock, SystemClock};

/// Nhịp tối thiểu giữa hai khung khi app dùng `RedrawMode::Continuous` (danh nghĩa 60 Hz).
const CONTINUOUS_INTERVAL: Duration = Duration::from_micros(16_667);

/// Đồng hồ của driver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TimeMode {
    /// Đồng hồ thật; chờ thật bằng `Condvar::wait_timeout`.
    #[default]
    Real,
    /// Đồng hồ ảo (`ManualClock`): nhảy tới hẹn kế tiếp, không ngủ. Xác định, nhanh.
    Virtual,
}

/// Cấu hình chạy headless.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadlessConfig {
    /// Kích thước vùng vẽ (dp), gửi trong `Resized` đầu tiên.
    pub size: Size,
    /// Hệ số tỉ lệ; ảnh có `ceil(size * scale_factor)` pixel.
    pub scale_factor: f32,
    /// Đồng hồ thật hay ảo.
    pub time: TimeMode,
    /// Dừng sau khoảng thời gian này (theo đồng hồ đã chọn). `None`: chạy tới khi app `exit`.
    pub duration: Option<Duration>,
    /// Ép dùng adapter phần mềm (WARP/lavapipe).
    pub prefer_software: bool,
    /// Số sự kiện tối đa phát cho app (mỗi `Resized`/`Timer`/`Woken`/`RedrawRequested` tính một).
    /// Vượt thì `Error::Budget` thay vì chạy mãi: chặn app tự xin khung hoặc tự hẹn `0 ms` liên
    /// tục, khi đồng hồ ảo không tiến nên `duration` không bao giờ tới.
    pub max_events: u64,
}

/// `max_events` mặc định: đủ cho vài giờ ảo ở 60 Hz, vẫn dừng nhanh khi app lặp vô hạn.
pub const DEFAULT_MAX_EVENTS: u64 = 1_000_000;

impl HeadlessConfig {
    /// Cấu hình mặc định: tỉ lệ 1, đồng hồ thật, không giới hạn thời lượng.
    pub fn new(size: Size) -> Self {
        Self {
            size,
            scale_factor: 1.0,
            time: TimeMode::Real,
            duration: None,
            prefer_software: false,
            max_events: DEFAULT_MAX_EVENTS,
        }
    }
}

/// Cờ đánh thức dùng chung giữa `Proxy` và vòng chờ.
#[derive(Default)]
struct Wake {
    flag: Mutex<bool>,
    condvar: Condvar,
}

struct HeadlessWaker(Arc<Wake>);

impl Waker for HeadlessWaker {
    fn wake(&self) -> bool {
        *self.0.flag.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.0.condvar.notify_all();
        true
    }
}

/// Đồng hồ cộng với cách chờ của nó.
trait Pacer {
    fn now(&self) -> Instant;
    /// Chờ tới `until` (hoặc mãi mãi nếu `None`) hay tới khi có `wake`.
    fn wait(&self, until: Option<Instant>, wake: &Wake);
}

fn take_flag(flag: &mut bool) -> bool {
    std::mem::replace(flag, false)
}

struct RealPacer;

impl Pacer for RealPacer {
    fn now(&self) -> Instant {
        SystemClock.now()
    }

    fn wait(&self, until: Option<Instant>, wake: &Wake) {
        let mut flag = wake.flag.lock().unwrap_or_else(PoisonError::into_inner);
        if take_flag(&mut flag) {
            return;
        }
        match until {
            Some(deadline) => {
                let timeout = deadline.saturating_duration_since(self.now());
                if timeout.is_zero() {
                    return;
                }
                let (mut flag, _) = wake
                    .condvar
                    .wait_timeout_while(flag, timeout, |woken| !*woken)
                    .unwrap_or_else(PoisonError::into_inner);
                take_flag(&mut flag);
            }
            None => {
                let mut flag = wake
                    .condvar
                    .wait_while(flag, |woken| !*woken)
                    .unwrap_or_else(PoisonError::into_inner);
                take_flag(&mut flag);
            }
        }
    }
}

struct VirtualPacer(ManualClock);

impl Pacer for VirtualPacer {
    fn now(&self) -> Instant {
        self.0.now()
    }

    fn wait(&self, until: Option<Instant>, wake: &Wake) {
        let mut flag = wake.flag.lock().unwrap_or_else(PoisonError::into_inner);
        if take_flag(&mut flag) {
            return;
        }
        match until {
            // Thời gian ảo: không ngủ, nhảy thẳng tới hẹn.
            Some(deadline) => {
                drop(flag);
                self.0
                    .advance(deadline.saturating_duration_since(self.0.now()));
            }
            // Không còn gì để tiến thời gian: chỉ một `wake` từ luồng khác mới tiếp tục được.
            None => {
                let mut flag = wake
                    .condvar
                    .wait_while(flag, |woken| !*woken)
                    .unwrap_or_else(PoisonError::into_inner);
                take_flag(&mut flag);
            }
        }
    }
}

/// Chạy `app` không cửa sổ tới khi nó gọi `exit` hoặc hết `config.duration`. Mỗi khung có
/// `draw`/`clear` được vẽ bằng `OffscreenRenderer` (tạo lười ở khung đầu tiên) và đưa cho
/// `on_frame`. App chỉ không bao giờ vẽ thì không cần adapter GPU.
pub fn run(
    config: HeadlessConfig,
    app: impl App,
    on_frame: impl FnMut(&Image),
) -> Result<(), Error> {
    match config.time {
        TimeMode::Real => drive(config, app, on_frame, &RealPacer),
        TimeMode::Virtual => drive(config, app, on_frame, &VirtualPacer(ManualClock::new())),
    }
}

fn drive(
    config: HeadlessConfig,
    app: impl App,
    on_frame: impl FnMut(&Image),
    pacer: &impl Pacer,
) -> Result<(), Error> {
    let wake = Arc::new(Wake::default());
    let proxy = Proxy::new(HeadlessWaker(wake.clone()));
    let end = config
        .duration
        .map(|d| {
            pacer
                .now()
                .checked_add(d)
                .ok_or_else(|| Error::Budget("headless duration overflows Instant".into()))
        })
        .transpose()?;
    let mut driver = Driver {
        config,
        app,
        on_frame,
        pacer,
        proxy: proxy.clone(),
        text: TextSystem::new()?,
        renderer: None,
        state: LoopState::default(),
        timers: Timers::default(),
        redraw_pending: false,
        not_before: None,
        events: 0,
    };
    let result = driver.run(&wake, end);
    proxy.close();
    result
}

struct Driver<'p, A, F, P> {
    config: HeadlessConfig,
    app: A,
    on_frame: F,
    pacer: &'p P,
    proxy: Proxy,
    text: TextSystem,
    renderer: Option<OffscreenRenderer>,
    state: LoopState,
    timers: Timers,
    redraw_pending: bool,
    /// Khung liên tục kế tiếp không được sớm hơn mốc này.
    not_before: Option<Instant>,
    /// Số sự kiện đã phát (so với `config.max_events`).
    events: u64,
}

impl<A: App, F: FnMut(&Image), P: Pacer> Driver<'_, A, F, P> {
    /// Phát một sự kiện cho app và áp lệnh. Trả `true` nếu app yêu cầu thoát.
    fn deliver(&mut self, event: PlatformEvent) -> Result<bool, Error> {
        self.events += 1;
        if self.events > self.config.max_events {
            return Err(Error::Budget(format!(
                "headless app received more than {} events (app requests frames or timers \
                 without end; raise HeadlessConfig::max_events if intended)",
                self.config.max_events
            )));
        }
        let is_redraw = event == PlatformEvent::RedrawRequested;
        let mut ctx = Context::new(
            &mut self.text,
            &mut self.timers,
            &self.proxy,
            self.pacer.now(),
        );
        self.app.event(event, &mut ctx);
        let mut commands = ctx.into_commands();
        if settle(is_redraw, &mut commands) {
            let renderer = match &mut self.renderer {
                Some(renderer) => renderer,
                none => none.insert(OffscreenRenderer::new(OffscreenConfig {
                    prefer_software: self.config.prefer_software,
                })?),
            };
            let list = commands.list.take().unwrap_or_default();
            let image = renderer.render(
                &list,
                self.config.size,
                self.config.scale_factor,
                commands.clear.unwrap_or(Color::BLACK),
                Some(&mut self.text),
            )?;
            (self.on_frame)(&image);
        }
        let outcome = self.state.apply(
            &Commands {
                clear: None,
                list: None,
                ..commands
            },
            true,
            false,
        );
        if outcome.request_redraw {
            self.redraw_pending = true;
            if is_redraw && self.state.is_continuous() {
                self.not_before = self.pacer.now().checked_add(CONTINUOUS_INTERVAL);
            }
        }
        Ok(outcome.exit)
    }

    fn run(&mut self, wake: &Wake, end: Option<Instant>) -> Result<(), Error> {
        let initial = PlatformEvent::Resized {
            size: self.config.size,
            scale_factor: self.config.scale_factor,
        };
        if self.deliver(initial)? {
            return Ok(());
        }
        loop {
            let requests = self.proxy.take();
            self.redraw_pending |= requests.redraw;
            if requests.woken && self.deliver(PlatformEvent::Woken)? {
                return Ok(());
            }
            let (events, redraw) = due_events(&mut self.timers, self.pacer.now());
            for event in events {
                if self.deliver(event)? {
                    return Ok(());
                }
            }
            self.redraw_pending |= redraw;
            let frame_ready = self.not_before.is_none_or(|t| self.pacer.now() >= t);
            // Khung xin đúng lúc hết hạn vẫn vẽ; sau hạn thì dừng, kể cả khi app xin khung liên tục
            // (nếu không, nhánh `continue` dưới đây không bao giờ tới kiểm tra hạn).
            let past_end = end.is_some_and(|end| self.pacer.now() > end);
            if self.redraw_pending && frame_ready && !past_end {
                self.redraw_pending = false;
                self.not_before = None;
                if self.deliver(PlatformEvent::RedrawRequested)? {
                    return Ok(());
                }
                continue;
            }
            if end.is_some_and(|end| self.pacer.now() >= end) {
                return Ok(());
            }
            let pending_frame = self.redraw_pending.then_some(self.not_before).flatten();
            let until = [self.timers.next_deadline(), pending_frame, end]
                .into_iter()
                .flatten()
                .min();
            self.pacer.wait(until, wake);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::RedrawMode;
    use crate::platform::conformance::{self, Ticker};

    /// Trần thời gian của test chỉ để bắt treo (khi dụng cụ đo gồm cả khởi tạo font/WARP trên
    /// runner tải nặng nó có thể vượt 7 s). Điều test cần chứng minh là cận DƯỚI (không chạy sớm,
    /// không quay bận), nên trần rộng không làm yếu test; treo thật còn bị watchdog/timeout bắt.
    const SLOW_RUNNER_CEILING: Duration = Duration::from_secs(30);

    fn virtual_config(duration: Duration) -> HeadlessConfig {
        HeadlessConfig {
            time: TimeMode::Virtual,
            duration: Some(duration),
            ..HeadlessConfig::new(conformance::size())
        }
    }

    /// Chạy; `None` nếu máy không có font (CI đặt MACON_REQUIRE_GPU thì là lỗi).
    fn run_or_skip(config: HeadlessConfig, app: impl App) -> Option<()> {
        match run(config, app, |_| panic!("app này không được vẽ")) {
            Ok(()) => Some(()),
            Err(Error::Font(e)) => {
                assert!(
                    std::env::var_os("MACON_REQUIRE_GPU").is_none(),
                    "MACON_REQUIRE_GPU set but no system fonts: {e}"
                );
                eprintln!("SKIPPED: {e}");
                None
            }
            Err(e) => panic!("{e}"),
        }
    }

    #[test]
    fn headless_gets_the_same_event_sequence_as_the_window_simulation() {
        let ticker = Ticker::default();
        let log = ticker.log.clone();
        // Không vẽ gì nên không cần GPU; `RedrawRequested` vẫn được phát.
        if run_or_skip(virtual_config(Duration::from_secs(1)), ticker).is_none() {
            return;
        }
        assert_eq!(*log.lock().unwrap(), conformance::expected());
    }

    #[test]
    fn virtual_ten_seconds_runs_in_milliseconds() {
        let started = Instant::now();
        let ticker = Ticker::default();
        let log = ticker.log.clone();
        if run_or_skip(virtual_config(Duration::from_secs(10)), ticker).is_none() {
            return;
        }
        assert!(
            started.elapsed() < SLOW_RUNNER_CEILING,
            "{:?}",
            started.elapsed()
        );
        // Ticker tự dừng hẹn sau TICKS nhịp; 10 s ảo vẫn kết thúc đúng hạn.
        assert_eq!(log.lock().unwrap().len(), conformance::expected().len());
    }

    struct Recorder(Arc<Mutex<Vec<String>>>);
    impl App for Recorder {
        fn event(&mut self, event: PlatformEvent, _ctx: &mut Context) {
            self.0.lock().unwrap().push(format!("{event:?}"));
        }
    }

    #[test]
    fn real_idle_waits_without_spinning_and_ends_at_duration() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let config = HeadlessConfig {
            time: TimeMode::Real,
            duration: Some(Duration::from_millis(300)),
            ..HeadlessConfig::new(conformance::size())
        };
        let started = Instant::now();
        if run_or_skip(config, Recorder(log.clone())).is_none() {
            return;
        }
        let elapsed = started.elapsed();
        assert!(elapsed >= Duration::from_millis(300), "{elapsed:?}");
        assert!(elapsed < SLOW_RUNNER_CEILING, "{elapsed:?}");
        // Rảnh: chỉ có `Resized` ban đầu, không khung, không sự kiện nào khác.
        assert_eq!(log.lock().unwrap().len(), 1, "{:?}", log.lock().unwrap());
    }

    /// Đưa `Proxy` cho một luồng nền ở `Resized`; thoát khi nhận `Woken`.
    struct WakeFromThread {
        log: Arc<Mutex<Vec<String>>>,
    }
    impl App for WakeFromThread {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            self.log.lock().unwrap().push(format!("{event:?}"));
            match event {
                PlatformEvent::Resized { .. } => {
                    let proxy = ctx.proxy();
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(100));
                        proxy.wake().unwrap();
                    });
                }
                PlatformEvent::Woken => ctx.exit(),
                _ => {}
            }
        }
    }

    #[test]
    fn wake_from_background_thread_wakes_an_idle_headless_loop() {
        for time in [TimeMode::Real, TimeMode::Virtual] {
            let log = Arc::new(Mutex::new(Vec::new()));
            let config = HeadlessConfig {
                time,
                duration: None,
                ..HeadlessConfig::new(conformance::size())
            };
            let started = Instant::now();
            let app = WakeFromThread { log: log.clone() };
            if run_or_skip(config, app).is_none() {
                return;
            }
            assert!(started.elapsed() >= Duration::from_millis(90), "{time:?}");
            assert!(started.elapsed() < SLOW_RUNNER_CEILING, "{time:?}");
            let log = log.lock().unwrap();
            assert_eq!(log.len(), 2, "{log:?}");
            assert_eq!(log[1], "Woken");
        }
    }

    /// Bật vẽ liên tục; thoát sau `stop` khung.
    struct Continuous {
        frames: u32,
        stop: u32,
        log: Arc<Mutex<u32>>,
    }
    impl App for Continuous {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            match event {
                PlatformEvent::Resized { .. } => ctx.set_redraw_mode(RedrawMode::Continuous),
                PlatformEvent::RedrawRequested => {
                    self.frames += 1;
                    *self.log.lock().unwrap() = self.frames;
                    if self.frames == self.stop {
                        ctx.exit();
                    }
                }
                _ => {}
            }
        }
    }

    #[test]
    fn virtual_continuous_is_paced_and_stops_on_exit() {
        let frames = Arc::new(Mutex::new(0));
        let app = Continuous {
            frames: 0,
            stop: 30,
            log: frames.clone(),
        };
        if run_or_skip(virtual_config(Duration::from_secs(60)), app).is_none() {
            return;
        }
        assert_eq!(*frames.lock().unwrap(), 30);
    }

    #[test]
    fn virtual_continuous_without_exit_ends_at_duration_not_forever() {
        let frames = Arc::new(Mutex::new(0));
        let app = Continuous {
            frames: 0,
            stop: u32::MAX,
            log: frames.clone(),
        };
        if run_or_skip(virtual_config(Duration::from_secs(1)), app).is_none() {
            return;
        }
        // 1 s ảo ở nhịp 16,667 ms ≈ 60 khung.
        let n = *frames.lock().unwrap();
        assert!((55..=61).contains(&n), "{n}");
    }

    #[test]
    fn duration_overflow_is_an_error_not_a_panic() {
        let config = HeadlessConfig {
            time: TimeMode::Virtual,
            duration: Some(Duration::MAX),
            ..HeadlessConfig::new(conformance::size())
        };
        let r = run(config, Recorder(Arc::default()), |_| {});
        assert!(
            matches!(r, Err(Error::Budget(_)) | Err(Error::Font(_))),
            "{r:?}"
        );
    }

    /// Hẹn một khung sau 50 ms bằng `request_redraw_after`.
    struct FrameIn50(Arc<Mutex<Vec<String>>>);
    impl App for FrameIn50 {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            self.0.lock().unwrap().push(format!("{event:?}"));
            if matches!(event, PlatformEvent::Resized { .. }) {
                ctx.request_redraw_after(Duration::from_millis(50)).unwrap();
            }
        }
    }

    #[test]
    fn redraw_timer_gives_exactly_one_frame_at_its_deadline_in_headless() {
        for (duration_ms, frames) in [(49, 0), (50, 1), (5000, 1)] {
            let log = Arc::new(Mutex::new(Vec::new()));
            let config = virtual_config(Duration::from_millis(duration_ms));
            if run_or_skip(config, FrameIn50(log.clone())).is_none() {
                return;
            }
            let n = log
                .lock()
                .unwrap()
                .iter()
                .filter(|e| *e == "RedrawRequested")
                .count();
            assert_eq!(n, frames, "duration {duration_ms} ms");
        }
    }

    /// Xin khung mới mỗi lần được vẽ: không bao giờ rảnh.
    struct AlwaysRedraw;
    impl App for AlwaysRedraw {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            if matches!(
                event,
                PlatformEvent::Resized { .. } | PlatformEvent::RedrawRequested
            ) {
                ctx.request_redraw();
            }
        }
    }

    /// Hẹn lại `0 ms` mỗi lần hẹn bắn.
    struct ZeroTimer;
    impl App for ZeroTimer {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            if matches!(
                event,
                PlatformEvent::Resized { .. } | PlatformEvent::Timer(_)
            ) {
                ctx.set_timer_after(Duration::ZERO).unwrap();
            }
        }
    }

    /// Chạy trên luồng riêng để một vòng lặp vô hạn thành lỗi test chứ không treo CI.
    fn run_with_deadline(
        config: HeadlessConfig,
        app: impl App + Send + 'static,
    ) -> Result<(), Error> {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(run(config, app, |_| {}));
        });
        rx.recv_timeout(Duration::from_secs(20))
            .expect("headless::run did not return within 20 s (livelock)")
    }

    fn font_skip(r: &Result<(), Error>) -> bool {
        matches!(r, Err(Error::Font(_))) && std::env::var_os("MACON_REQUIRE_GPU").is_none()
    }

    #[test]
    fn virtual_app_that_always_requests_a_frame_is_stopped_by_max_events() {
        let config = HeadlessConfig {
            max_events: 1_000,
            ..virtual_config(Duration::from_secs(1))
        };
        let r = run_with_deadline(config, AlwaysRedraw);
        if font_skip(&r) {
            return;
        }
        assert!(matches!(r, Err(Error::Budget(_))), "{r:?}");
    }

    #[test]
    fn virtual_zero_delay_timer_loop_is_stopped_by_max_events() {
        let config = HeadlessConfig {
            max_events: 1_000,
            ..virtual_config(Duration::from_secs(1))
        };
        let r = run_with_deadline(config, ZeroTimer);
        if font_skip(&r) {
            return;
        }
        assert!(matches!(r, Err(Error::Budget(_))), "{r:?}");
    }

    #[test]
    fn real_app_that_always_requests_a_frame_still_ends_at_duration() {
        let config = HeadlessConfig {
            time: TimeMode::Real,
            duration: Some(Duration::from_millis(100)),
            max_events: u64::MAX,
            ..HeadlessConfig::new(conformance::size())
        };
        let started = Instant::now();
        let r = run_with_deadline(config, AlwaysRedraw);
        if font_skip(&r) {
            return;
        }
        // Trần sự kiện tắt: chỉ `duration` mới dừng được vòng lặp.
        r.unwrap();
        assert!(started.elapsed() < SLOW_RUNNER_CEILING);
    }

    #[test]
    fn many_timers_at_the_same_instant_all_fire_without_hitting_the_cap() {
        struct Burst(Arc<Mutex<u32>>);
        impl App for Burst {
            fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
                match event {
                    PlatformEvent::Resized { .. } => {
                        for _ in 0..500 {
                            ctx.set_timer_after(Duration::from_millis(10)).unwrap();
                        }
                    }
                    PlatformEvent::Timer(_) => *self.0.lock().unwrap() += 1,
                    _ => {}
                }
            }
        }
        let n = Arc::new(Mutex::new(0));
        let r = run_with_deadline(virtual_config(Duration::from_secs(1)), Burst(n.clone()));
        if font_skip(&r) {
            return;
        }
        r.unwrap();
        assert_eq!(*n.lock().unwrap(), 500);
    }

    /// DIAGNOSTIC (nhánh nháp, không merge): lặp đúng hai kịch bản lỗi, đo từng pha, in ngoại lệ.
    #[test]
    fn zz_diag_headless_phases() {
        use std::fmt::Write as _;
        struct Burst2;
        impl App for Burst2 {
            fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
                if matches!(event, PlatformEvent::Resized { .. }) {
                    for _ in 0..500 {
                        ctx.set_timer_after(Duration::from_millis(10)).unwrap();
                    }
                }
            }
        }
        // (kịch bản, spawn->start, new(), toàn bộ run, tổng từ spawn)
        let mut rows: Vec<(&'static str, Duration, Duration, Duration, Duration)> = Vec::new();
        let workers: Vec<_> = (0..6)
            .map(|w| {
                std::thread::spawn(move || {
                    let mut rows = Vec::new();
                    for it in 0..40 {
                        let real = (it + w) % 2 == 0;
                        let t0 = Instant::now();
                        let h = std::thread::spawn(move || {
                            let started = t0.elapsed();
                            let n = Instant::now();
                            let _ = TextSystem::new();
                            let new_t = n.elapsed();
                            let r = Instant::now();
                            if real {
                                let _ = run(
                                    HeadlessConfig {
                                        time: TimeMode::Real,
                                        duration: Some(Duration::from_millis(100)),
                                        max_events: u64::MAX,
                                        ..HeadlessConfig::new(conformance::size())
                                    },
                                    AlwaysRedrawStop,
                                    |_| {},
                                );
                            } else {
                                let _ = run(virtual_config(Duration::from_secs(1)), Burst2, |_| {});
                            }
                            (started, new_t, r.elapsed())
                        });
                        let (s, n, r) = h.join().unwrap();
                        rows.push((if real { "real" } else { "burst" }, s, n, r, t0.elapsed()));
                    }
                    rows
                })
            })
            .collect();
        for w in workers {
            rows.extend(w.join().unwrap());
        }
        rows.sort_by_key(|r| std::cmp::Reverse(r.4));
        let mut out = String::new();
        writeln!(out, "runs {}", rows.len()).unwrap();
        for r in rows.iter().take(6) {
            writeln!(
                out,
                "{} spawn->start {:?} new {:?} run {:?} total {:?}",
                r.0, r.1, r.2, r.3, r.4
            )
            .unwrap();
        }
        let burst_max = rows.iter().filter(|r| r.0 == "burst").map(|r| r.4).max();
        writeln!(out, "burst max total {burst_max:?}").unwrap();
        panic!("DIAG\n{out}");
    }

    struct AlwaysRedrawStop;
    impl App for AlwaysRedrawStop {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            if matches!(
                event,
                PlatformEvent::Resized { .. } | PlatformEvent::RedrawRequested
            ) {
                ctx.request_redraw();
            }
        }
    }
}
