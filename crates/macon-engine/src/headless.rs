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
use crate::resource::ResourceBudget;
use crate::runtime::context::Context;
use crate::runtime::event::{App, PlatformEvent};
use crate::runtime::loop_state::{Commands, LoopState, due_events, settle};
use crate::runtime::scheduler::{Proxy, Timers, Waker};
use crate::runtime::time::{Clock, ManualClock, SystemClock};
use crate::text::TextSystem;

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
///
/// `#[non_exhaustive]`: bên ngoài crate không dựng bằng struct literal (kể cả `..mặc định`); dùng
/// `HeadlessConfig::new(size)`, để thêm trường sau này không làm hỏng mã dùng.
///
/// ```compile_fail,E0639
/// use macon_engine::headless::HeadlessConfig;
///
/// let size = macon_engine::geometry::Size::new(1.0, 1.0);
///
/// let _ = HeadlessConfig { scale_factor: 2.0, ..HeadlessConfig::new(size) };
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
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
    ///
    /// Đổi từng trường bằng các hàm `with_*`:
    ///
    /// ```
    /// use std::time::Duration;
    /// use macon_engine::geometry::Size;
    /// use macon_engine::headless::{HeadlessConfig, TimeMode};
    ///
    /// let config = HeadlessConfig::new(Size::new(320.0, 200.0))
    ///     .with_scale_factor(2.0)
    ///     .with_time(TimeMode::Virtual)
    ///     .with_duration(Some(Duration::from_secs(3)))
    ///     .with_prefer_software(true)
    ///     .with_max_events(500);
    /// assert_eq!(config.size, Size::new(320.0, 200.0));
    /// assert_eq!(config.scale_factor, 2.0);
    /// assert_eq!(config.time, TimeMode::Virtual);
    /// assert_eq!(config.duration, Some(Duration::from_secs(3)));
    /// assert!(config.prefer_software);
    /// assert_eq!(config.max_events, 500);
    /// ```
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

    /// Đặt hệ số tỉ lệ (ảnh có `ceil(size * scale_factor)` pixel).
    #[must_use]
    pub const fn with_scale_factor(mut self, scale_factor: f32) -> Self {
        self.scale_factor = scale_factor;
        self
    }

    /// Đặt đồng hồ thật hay ảo.
    #[must_use]
    pub const fn with_time(mut self, time: TimeMode) -> Self {
        self.time = time;
        self
    }

    /// Đặt thời lượng chạy tối đa; `None` là chạy tới khi app `exit`.
    #[must_use]
    pub const fn with_duration(mut self, duration: Option<Duration>) -> Self {
        self.duration = duration;
        self
    }

    /// Đặt có ép dùng adapter phần mềm (WARP/lavapipe) hay không.
    #[must_use]
    pub const fn with_prefer_software(mut self, prefer_software: bool) -> Self {
        self.prefer_software = prefer_software;
        self
    }

    /// Đặt số sự kiện tối đa phát cho app; vượt thì `Error::Budget`.
    #[must_use]
    pub const fn with_max_events(mut self, max_events: u64) -> Self {
        self.max_events = max_events;
        self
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
        budget: None,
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
    /// Ngân sách app đặt bằng `Context::set_budget`; áp cho bộ vẽ ngay khi nó có (tạo lười ở khung đầu).
    budget: Option<ResourceBudget>,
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
        // Số liệu thật của bộ vẽ offscreen (0 khi chưa vẽ khung nào: bộ vẽ tạo lười).
        if let Some(renderer) = &self.renderer {
            ctx.stats = renderer.resource_stats();
        }
        self.app.event(event, &mut ctx);
        let mut commands = ctx.into_commands();
        if let Some(budget) = commands.budget {
            self.budget = Some(budget);
            if let Some(renderer) = &mut self.renderer {
                renderer.set_budget(budget);
            }
        }
        if settle(is_redraw, &mut commands) {
            let renderer = match &mut self.renderer {
                Some(renderer) => renderer,
                none => {
                    let mut created = OffscreenRenderer::new(OffscreenConfig {
                        prefer_software: self.config.prefer_software,
                    })?;
                    if let Some(budget) = self.budget {
                        created.set_budget(budget);
                    }
                    none.insert(created)
                }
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
    use crate::runtime::conformance::{self, Ticker};
    use crate::runtime::event::RedrawMode;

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
    fn virtual_ten_seconds_runs_to_the_end() {
        let ticker = Ticker::default();
        let log = ticker.log.clone();
        if run_or_skip(virtual_config(Duration::from_secs(10)), ticker).is_none() {
            return;
        }
        // Ticker tự dừng hẹn sau TICKS nhịp; 10 s ảo vẫn kết thúc đúng hạn.
        assert_eq!(log.lock().unwrap().len(), conformance::expected().len());
    }

    /// Chứng minh "thời gian ảo không ngủ" bằng đồng hồ ảo, không bằng đồng hồ tường: chờ 10 s ảo
    /// chỉ đẩy đồng hồ tới hẹn và trả về ngay.
    #[test]
    fn virtual_pacer_jumps_to_the_deadline_instead_of_sleeping() {
        let pacer = VirtualPacer(ManualClock::new());
        let deadline = pacer.now() + Duration::from_secs(10);
        pacer.wait(Some(deadline), &Wake::default());
        assert_eq!(pacer.now(), deadline);
    }

    /// Gọi `set_ime_allowed` ở mọi sự kiện (cả hai giá trị) rồi thoát ở sự kiện đầu.
    struct TogglesIme;
    impl App for TogglesIme {
        fn event(&mut self, _event: PlatformEvent, ctx: &mut Context) {
            ctx.set_ime_allowed(false);
            ctx.set_ime_allowed(true);
            ctx.set_ime_allowed(false);
            ctx.exit();
        }
    }

    #[test]
    fn set_ime_allowed_is_accepted_and_ignored_in_headless() {
        // Không vẽ (`run_or_skip` panic nếu có khung) và không lỗi: lệnh IME bị bỏ qua.
        run_or_skip(virtual_config(Duration::from_secs(1)), TogglesIme);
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

    fn font_skip(r: &Result<(), Error>) -> bool {
        matches!(r, Err(Error::Font(_))) && std::env::var_os("MACON_REQUIRE_GPU").is_none()
    }

    #[test]
    fn virtual_app_that_always_requests_a_frame_is_stopped_by_max_events() {
        let config = HeadlessConfig {
            max_events: 1_000,
            ..virtual_config(Duration::from_secs(1))
        };
        let r = run(config, AlwaysRedraw, |_| {});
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
        let r = run(config, ZeroTimer, |_| {});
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
            // Trần sự kiện cao hơn nhiều so với số khung chạy được trong 100 ms (không bao giờ chạm
            // khi `duration` dừng đúng), nhưng hữu hạn: nếu `duration` hỏng thì test thất bại có tất
            // định bằng `Error::Budget` thay vì treo hay phụ thuộc đồng hồ tường.
            max_events: 100_000_000,
            ..HeadlessConfig::new(conformance::size())
        };
        let started = Instant::now();
        let r = run(config, AlwaysRedraw, |_| {});
        if font_skip(&r) {
            return;
        }
        // Chỉ `duration` mới dừng được vòng lặp này.
        r.unwrap();
        assert!(started.elapsed() >= Duration::from_millis(100));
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
        let r = run(
            virtual_config(Duration::from_secs(1)),
            Burst(n.clone()),
            |_| {},
        );
        if font_skip(&r) {
            return;
        }
        r.unwrap();
        assert_eq!(*n.lock().unwrap(), 500);
    }

    /// P2-g: `Context::set_budget` có hiệu lực ở headless (áp cho `OffscreenRenderer`), không bị bỏ qua.
    struct TinyBudget {
        asked: bool,
    }
    impl App for TinyBudget {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            match event {
                PlatformEvent::Resized { .. } if !self.asked => {
                    self.asked = true;
                    ctx.set_budget(crate::resource::ResourceBudget {
                        max_gpu_bytes: 1,
                        max_cpu_bytes: 1,
                    });
                    ctx.request_redraw();
                }
                PlatformEvent::RedrawRequested => {
                    ctx.clear(Color::BLACK);
                    ctx.exit();
                }
                _ => {}
            }
        }
    }

    #[test]
    fn set_budget_is_applied_by_the_headless_driver() {
        let config = HeadlessConfig {
            prefer_software: true,
            ..virtual_config(Duration::from_secs(1))
        };
        match run(config, TinyBudget { asked: false }, |_| {}) {
            Err(Error::Budget(_)) => {}
            Err(Error::Font(_)) | Err(Error::NoAdapter(_))
                if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {}
            other => {
                panic!("ngân sách 1 byte phải làm khung thất bại bằng Error::Budget: {other:?}")
            }
        }
    }

    /// Ghi lại `gpu_bytes_held` mà app thấy ở mỗi sự kiện.
    struct SeesStats(Arc<Mutex<Vec<u64>>>);
    impl App for SeesStats {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            self.0
                .lock()
                .unwrap()
                .push(ctx.resource_stats().gpu_bytes_held);
            if matches!(event, PlatformEvent::Resized { .. }) {
                ctx.request_redraw();
            }
            if matches!(event, PlatformEvent::RedrawRequested) {
                ctx.clear(Color::BLACK);
                ctx.request_redraw();
            }
        }
    }

    #[test]
    fn headless_context_reports_real_resource_stats_after_the_first_frame() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let config = HeadlessConfig {
            prefer_software: true,
            max_events: 6,
            ..virtual_config(Duration::from_secs(1))
        };
        let _ = run(config, SeesStats(seen.clone()), |_| {});
        let seen = seen.lock().unwrap();
        if seen.len() < 3 {
            assert!(
                std::env::var_os("MACON_REQUIRE_GPU").is_none(),
                "không có khung nào: {seen:?}"
            );
            return;
        }
        assert_eq!(seen[0], 0, "trước khung đầu chưa có bộ vẽ");
        assert!(
            seen.last().copied().unwrap() > 0,
            "sau khung đầu phải thấy atlas: {seen:?}"
        );
    }

    /// E-TXT2: font qua `Context`. Có hiệu lực ngay trong cùng sự kiện, và nạp font không đổi sans.
    #[test]
    fn app_can_load_fonts_and_set_generics_through_the_context() {
        use crate::text::{FontConfig, FontFamily, TextStyle};
        const MONO: &[u8] = include_bytes!("../tests/fonts/MaconTestMono.ttf");
        // Primary phủ `a-m`, Fallback One phủ `n-z`: "nnnn" chỉ vẽ đúng khi One là dự phòng.
        const PRIMARY: &[u8] = include_bytes!("../tests/fonts/MaconTestPrimary.ttf");
        const ONE: &[u8] = include_bytes!("../tests/fonts/MaconTestFallbackOne.ttf");
        // Họ có sẵn trên máy dev/CI thường gặp; chỉ dùng để thử `system_font` qua `Context`.
        const KNOWN_FAMILIES: &[&str] = &[
            "Segoe UI",
            "Consolas",
            "Arial",
            "DejaVu Sans",
            "Liberation Sans",
            "Noto Sans",
            "Helvetica",
        ];

        #[derive(Default)]
        struct Probe(Arc<Mutex<Vec<String>>>);
        impl App for Probe {
            fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
                if !matches!(event, PlatformEvent::Resized { .. }) {
                    return;
                }
                let sans = TextStyle::new(16.0);
                let mono = TextStyle::new(16.0).family(FontFamily::Monospace);
                let sans_before = ctx.measure_text("iiii MMMM", &sans);
                let id = ctx.load_font(MONO.to_vec()).expect("load mono");
                let mut log = self.0.lock().unwrap();
                // Nạp xong chưa đổi sans (hệ thống có font hệ thống).
                log.push(format!(
                    "sans_same={}",
                    ctx.measure_text("iiii MMMM", &sans) == sans_before
                ));
                log.push(format!(
                    "by_name={}",
                    ctx.font_by_name("MaconTestMono") == Some(id)
                ));
                log.push(format!("is_mono={:?}", ctx.is_monospace(id)));
                ctx.set_generic(FontFamily::Monospace, id)
                    .expect("set generic");
                let narrow = ctx.measure_text("iiii", &mono);
                let wide = ctx.measure_text("MMMM", &mono);
                log.push(format!(
                    "mono_equal={}",
                    narrow == wide && narrow.width > 0.0
                ));
                log.push(format!(
                    "sans_still_same={}",
                    ctx.measure_text("iiii MMMM", &sans) == sans_before
                ));
                // `set_font_config` phải đổi kết quả thấy được: glyph thiếu ở font yêu cầu lấy từ
                // font dự phòng của app. Đo "nnnn" ở font Primary (không có `n`) trước và sau khi
                // đặt Fallback One làm dự phòng; sau đó phải đúng bằng chính font One.
                let primary = ctx.load_font(PRIMARY.to_vec()).expect("load primary");
                let one = ctx.load_font(ONE.to_vec()).expect("load one");
                let in_primary = TextStyle::new(16.0).family(FontFamily::Font(primary));
                let in_one = TextStyle::new(16.0).family(FontFamily::Font(one));
                let before = ctx.measure_text("nnnn", &in_primary);
                let config = FontConfig::default().with_fallback(vec![one]);
                log.push(format!("config_ok={}", ctx.set_font_config(config).is_ok()));
                let after = ctx.measure_text("nnnn", &in_primary);
                log.push(format!("fallback_changes={}", before != after));
                log.push(format!(
                    "fallback_is_one={}",
                    after == ctx.measure_text("nnnn", &in_one) && after.width > 0.0
                ));
                log.push(format!(
                    "missing={}",
                    ctx.system_font("No Such Family 7f3a").is_none()
                ));
                // Ca có font: ít nhất một họ quen thuộc cho `Some(id)`, ổn định, `font_by_name`
                // khớp và `is_monospace` trả `Some`.
                let found = KNOWN_FAMILIES
                    .iter()
                    .find_map(|name| ctx.system_font(name).map(|id| (*name, id)));
                match found {
                    Some((name, id)) => {
                        log.push("known_family=found".to_owned());
                        log.push(format!(
                            "system_font_stable={}",
                            ctx.system_font(name) == Some(id)
                                && ctx.font_by_name(name) == Some(id)
                                && ctx.is_monospace(id).is_some()
                        ));
                    }
                    None => log.push("known_family=none".to_owned()),
                }
                ctx.exit();
            }
        }

        let log = Arc::new(Mutex::new(Vec::new()));
        if run_or_skip(virtual_config(Duration::from_secs(1)), Probe(log.clone())).is_none() {
            return;
        }
        let log = log.lock().unwrap();
        for expected in [
            "sans_same=true",
            "by_name=true",
            "is_mono=Some(true)",
            "mono_equal=true",
            "sans_still_same=true",
            "config_ok=true",
            "fallback_changes=true",
            "fallback_is_one=true",
            "missing=true",
        ] {
            assert!(
                log.iter().any(|l| l == expected),
                "{expected} not in {log:?}"
            );
        }
        // Ca thiếu font tách riêng: máy không có họ quen thuộc nào thì không kiểm `Some(id)`.
        // Windows luôn có Segoe UI nên ở đó thiếu là lỗi; nơi khác thì chỉ báo.
        if log.iter().any(|l| l == "known_family=found") {
            assert!(
                log.iter().any(|l| l == "system_font_stable=true"),
                "system_font không ổn định: {log:?}"
            );
        } else {
            if cfg!(windows) {
                panic!("Windows phải có ít nhất một họ quen thuộc: {log:?}");
            }
            eprintln!("known_family=none: máy không có họ quen thuộc nào, bỏ qua kiểm Some(id)");
        }
    }

    /// E-TXT2: `FontId` do `Context::load_font` cấp vẽ được qua `Context::draw`, và chữ thật sự dùng
    /// font đó (không rơi sang font dự phòng) mà bộ vẽ không bỏ glyph nào.
    ///
    /// `Context` không có kênh `GlyphReport`, nên "không dùng dự phòng" được kiểm bằng ảnh: font thử
    /// nghiệm có advance 600 cho mọi ký tự nhưng hình `i` hẹp hơn hình `M`, nên bề rộng mực của
    /// "iiii" và "MMMM" chỉ ra đúng các giá trị dưới đây khi dùng đúng font; font sans hệ thống
    /// (dự phòng) cho "iiii" hẹp hơn nhiều so với "MMMM".
    #[test]
    fn font_loaded_through_the_context_draws_with_that_font() {
        use crate::display_list::{DisplayList, TextPrimitive};
        use crate::geometry::Point;
        use crate::text::{FontFamily, TextStyle};
        const MONO: &[u8] = include_bytes!("../tests/fonts/MaconTestMono.ttf");

        struct Draws {
            list: Option<DisplayList>,
            diagnostics: Arc<Mutex<Vec<crate::Diagnostics>>>,
        }
        impl App for Draws {
            fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
                match event {
                    PlatformEvent::Resized { .. } => {
                        let id = ctx.load_font(MONO.to_vec()).expect("load mono");
                        let style = TextStyle::new(20.0).family(FontFamily::Font(id));
                        let mut list = DisplayList::new();
                        for (y, text) in [(10.0, "iiii"), (60.0, "MMMM")] {
                            list.push_text(TextPrimitive::new(
                                Point::new(10.0, y),
                                text,
                                Color::WHITE,
                                style,
                            ));
                        }
                        self.list = Some(list);
                        ctx.request_redraw();
                    }
                    PlatformEvent::RedrawRequested => {
                        let mut log = self.diagnostics.lock().unwrap();
                        log.push(ctx.resource_stats().diagnostics);
                        ctx.draw(self.list.clone().expect("list built on Resized"));
                        // Khung thứ hai để đọc `Diagnostics` sau khi khung đầu đã vẽ chữ.
                        if log.len() < 2 {
                            ctx.request_redraw();
                        } else {
                            ctx.exit();
                        }
                    }
                    _ => {}
                }
            }
        }

        let diagnostics = Arc::new(Mutex::new(Vec::new()));
        let app = Draws {
            list: None,
            diagnostics: diagnostics.clone(),
        };
        let mut images = Vec::new();
        let config = HeadlessConfig {
            prefer_software: true,
            ..virtual_config(Duration::from_secs(1))
        };
        match run(config, app, |image| images.push(image.clone())) {
            Ok(()) => {}
            Err(Error::Font(_)) | Err(Error::NoAdapter(_))
                if std::env::var_os("MACON_REQUIRE_GPU").is_none() =>
            {
                eprintln!("SKIPPED: no GPU adapter or system fonts");
                return;
            }
            Err(e) => panic!("{e}"),
        }
        assert!(!images.is_empty(), "app phải vẽ ít nhất một khung");
        let image = &images[0];
        // Bề rộng mực (pixel) của các điểm sáng trong dải hàng [y0, y1).
        let ink_width = |y0: u32, y1: u32| {
            let mut range: Option<(u32, u32)> = None;
            for y in y0..y1.min(image.height) {
                for x in 0..image.width {
                    if image.pixel(x, y)[0] > 64 {
                        range = Some(range.map_or((x, x), |(a, b)| (a.min(x), b.max(x))));
                    }
                }
            }
            range.map_or(0, |(a, b)| b - a + 1)
        };
        // 20 dp, advance 12 px: "iiii" = 3 x 12 + 160/1000 x 20 = 39,2; "MMMM" = 3 x 12 + 8 = 44.
        let narrow = ink_width(0, 50);
        let wide = ink_width(50, 100);
        assert!((38..=41).contains(&narrow), "ink của iiii = {narrow}");
        assert!((43..=46).contains(&wide), "ink của MMMM = {wide}");
        // Mẫu đầu lấy trước `ctx.draw` của khung đầu (bộ vẽ chưa tồn tại, bộ đếm mặc định bằng 0) nên
        // không có giá trị chứng minh: phải có callback `RedrawRequested` thứ hai, mẫu của nó lấy sau
        // khi khung đầu đã vẽ chữ.
        let seen = diagnostics.lock().unwrap();
        assert!(
            seen.len() >= 2,
            "cần callback RedrawRequested thứ hai để đọc Diagnostics của khung đầu: {seen:?}"
        );
        let after_first = &seen[1];
        assert_eq!(
            (
                after_first.glyphs_dropped,
                after_first.glyphs_unsupported,
                after_first.texts_skipped
            ),
            (0, 0, 0),
            "bộ vẽ không được bỏ glyph nào: {after_first:?}"
        );
    }
}
