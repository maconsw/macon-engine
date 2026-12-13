//! Cửa sổ và vòng lặp sự kiện. Event-driven: chỉ vẽ khi có `RedrawRequested`.

use std::sync::{Arc, Mutex};
use std::time::Instant;

use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::{Ime, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::{Window, WindowId};

mod input;

use crate::error::Error;
use crate::geometry::{Color, Point, Size};
use crate::gpu::Renderer;
use crate::profile::{FrameAttemptOutcome, FrameProfiler, TextCounters};
use crate::resource::ResourceStats;
pub use crate::runtime::context::Context;
use crate::runtime::event::sanitize_preedit_cursor;
pub use crate::runtime::event::{App, PlatformEvent, RedrawMode, WindowConfig};
use crate::runtime::input::{Modifiers, TextDedup};
use crate::runtime::loop_state::{Commands, LoopState, due_events, settle};
use crate::runtime::scheduler::{Proxy, Timers, Waker};
use crate::runtime::time::{Clock, SystemClock};
use crate::runtime::title::apply_title;
use crate::text::TextSystem;

/// IME khi mở cửa sổ: bật (giữ hành vi từ trước `Context::set_ime_allowed`).
const DEFAULT_IME_ALLOWED: bool = true;

/// Áp lệnh `set_ime_allowed`: trả `Some(giá trị mới)` chỉ khi khác giá trị hiện tại (và ghi nhận nó),
/// `None` nếu không có lệnh hoặc không đổi, để không gọi winit thừa.
fn ime_change(current: &mut bool, requested: Option<bool>) -> Option<bool> {
    let allowed = requested.filter(|allowed| allowed != current)?;
    *current = allowed;
    Some(allowed)
}

/// Đổi kích thước vật lý sang dp.
fn physical_to_logical(physical: PhysicalSize<u32>, scale_factor: f64) -> Size {
    Size::new(
        (f64::from(physical.width) / scale_factor) as f32,
        (f64::from(physical.height) / scale_factor) as f32,
    )
}

/// Mở cửa sổ và chạy vòng lặp tới khi `App` gọi `exit` hoặc cửa sổ đóng.
pub fn run(config: WindowConfig, app: impl App) -> Result<(), Error> {
    let event_loop = EventLoop::new().map_err(|e| Error::EventLoop(e.to_string()))?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let text = TextSystem::new()?;
    let proxy = Proxy::new(WinitWaker(Mutex::new(event_loop.create_proxy())));
    let mut runner = Runner {
        last_title: Some(config.title.clone()),
        config,
        app,
        text,
        pointer: Point::default(),
        modifiers: Modifiers::default(),
        text_dedup: TextDedup::default(),
        ime_allowed: DEFAULT_IME_ALLOWED,
        loop_state: LoopState::default(),
        timers: Timers::default(),
        proxy,
        profiler: FrameProfiler::default(),
        state: None,
        error: None,
    };
    let result = event_loop
        .run_app(&mut runner)
        .map_err(|e| Error::EventLoop(e.to_string()));
    runner.proxy.close();
    result?;
    runner.error.map_or(Ok(()), Err)
}

/// Đánh thức vòng lặp winit. Bọc `Mutex` để `Send + Sync` không phụ thuộc nền tảng.
struct WinitWaker(Mutex<EventLoopProxy<()>>);

impl Waker for WinitWaker {
    fn wake(&self) -> bool {
        self.0
            .lock()
            .map(|proxy| proxy.send_event(()).is_ok())
            .unwrap_or(false)
    }
}

struct Gfx {
    window: Arc<Window>,
    renderer: Renderer,
}

struct Runner<A: App> {
    config: WindowConfig,
    app: A,
    text: TextSystem,
    pointer: Point,
    modifiers: Modifiers,
    text_dedup: TextDedup,
    /// Trạng thái IME đã áp lên cửa sổ (khởi đầu `DEFAULT_IME_ALLOWED`).
    ime_allowed: bool,
    loop_state: LoopState,
    timers: Timers,
    proxy: Proxy,
    /// Tiêu đề đã áp lên cửa sổ gần nhất (ban đầu là `config.title`); chỉ gọi hệ điều hành khi đổi.
    last_title: Option<String>,
    /// Id khung và `FrameStats` của cửa sổ (ADR 0017 QĐ-14.1).
    profiler: FrameProfiler,
    state: Option<Gfx>,
    error: Option<Error>,
}

impl<A: App> Runner<A> {
    fn create(&self, event_loop: &ActiveEventLoop) -> Result<Gfx, Error> {
        let attributes = Window::default_attributes()
            .with_title(self.config.title.clone())
            .with_inner_size(LogicalSize::new(
                f64::from(self.config.size.width),
                f64::from(self.config.size.height),
            ));
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .map_err(|e| Error::Window(e.to_string()))?,
        );
        window.set_ime_allowed(DEFAULT_IME_ALLOWED);
        let size = window.inner_size();
        let renderer = Renderer::new(window.clone(), (size.width, size.height))?;
        Ok(Gfx { window, renderer })
    }

    fn dispatch(&mut self, event_loop: &ActiveEventLoop, event: PlatformEvent) {
        let is_redraw_event = event == PlatformEvent::RedrawRequested;
        let stats = self
            .state
            .as_ref()
            .map_or_else(ResourceStats::default, |gfx| gfx.renderer.stats());
        // Lần thử khung bắt đầu ở đầu dispatch `RedrawRequested`, TRƯỚC khi app được gọi (QĐ-14.1).
        let attempt = match self.state.as_mut() {
            Some(gfx) if is_redraw_event => {
                let level = self.profiler.level();
                let id = self
                    .profiler
                    .begin(Instant::now, TextCounters::read(Some(&self.text), level));
                gfx.renderer.begin_attempt(id, level);
                Some(id)
            }
            _ => None,
        };
        let mut ctx = Context::new(
            &mut self.text,
            &mut self.timers,
            &self.proxy,
            SystemClock.now(),
        );
        ctx.stats = stats;
        ctx.frame_stats = self.profiler.last();
        ctx.frame_attempt = attempt;
        self.app.event(event, &mut ctx);
        let mut commands = ctx.commands;
        let render = settle(is_redraw_event, &mut commands);
        if let Some(level) = commands.profile_level {
            self.profiler.set_level(level);
        }
        let Some(gfx) = self.state.as_mut() else {
            return;
        };
        if let Some(budget) = commands.budget {
            gfx.renderer.set_budget(budget);
        }
        if let Some(icon) = commands.cursor {
            gfx.window.set_cursor(input::map_cursor(icon));
        }
        apply_title(&mut self.last_title, commands.title.take(), |title| {
            gfx.window.set_title(title);
        });
        if let Some(allowed) = ime_change(&mut self.ime_allowed, commands.ime_allowed) {
            gfx.window.set_ime_allowed(allowed);
        }
        if let Some(area) = commands.ime_area {
            let (position, size) = input::ime_area_to_physical(area, gfx.window.scale_factor());
            gfx.window.set_ime_cursor_area(position, size);
        }
        let physical = gfx.window.inner_size();
        let mut needs_redraw = false;
        let mut frame_report = None;
        let mut attempt_outcome = FrameAttemptOutcome::NotDrawn;
        if render {
            let (frame, outcome) = gfx.renderer.render(
                commands.clear.unwrap_or(Color::BLACK),
                &commands.list.unwrap_or_default(),
                &mut self.text,
                gfx.window.scale_factor() as f32,
                (physical.width, physical.height),
            );
            attempt_outcome = outcome;
            needs_redraw = frame.wants_redraw();
            if frame.should_report() {
                frame_report = Some(frame);
            }
        }
        if attempt.is_some() {
            let work = gfx.renderer.end_attempt();
            let level = self.profiler.attempt_level();
            let text = TextCounters::read(Some(&self.text), level);
            self.profiler
                .finish(attempt_outcome, work, text, Instant::now);
        }
        let drawable = physical.width > 0 && physical.height > 0;
        self.loop_state
            .set_surface_stalled(gfx.renderer.surface_stalled());
        let outcome = self.loop_state.apply(
            &Commands {
                clear: None,
                list: None,
                ..commands
            },
            drawable,
            needs_redraw,
        );
        if outcome.request_redraw {
            gfx.window.request_redraw();
        }
        if outcome.exit {
            event_loop.exit();
        } else if let Some(frame) = frame_report {
            // Báo kết quả khung SAU khi vòng lặp đã cập nhật trạng thái; `Frame` không tự vẽ (xem `settle`).
            self.dispatch(event_loop, PlatformEvent::Frame(frame));
        }
    }
}

impl<A: App> Runner<A> {
    /// Xử lý yêu cầu từ `Proxy`. Chưa có cửa sổ thì giữ lại (không xoá) tới `resumed`.
    fn drain_proxy(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_none() {
            return;
        }
        let requests = self.proxy.take();
        if requests.redraw
            && let Some(gfx) = self.state.as_ref()
        {
            gfx.window.request_redraw();
        }
        if requests.woken {
            self.dispatch(event_loop, PlatformEvent::Woken);
        }
    }

    /// Lấy các hẹn đến hạn: hẹn "báo" thành `Timer(id)`, hẹn redraw gộp thành một khung.
    fn fire_due_timers(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_none() {
            return;
        }
        let (events, redraw) = due_events(&mut self.timers, SystemClock.now());
        for event in events {
            self.dispatch(event_loop, event);
        }
        if redraw && let Some(gfx) = self.state.as_ref() {
            gfx.window.request_redraw();
        }
    }
}

/// Điều khiển vòng lặp khi rảnh: ngủ tới hẹn kế tiếp, hoặc ngủ hẳn nếu không có hẹn.
fn control_flow(next_deadline: Option<Instant>) -> ControlFlow {
    next_deadline.map_or(ControlFlow::Wait, ControlFlow::WaitUntil)
}

impl<A: App> ApplicationHandler for Runner<A> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }
        match self.create(event_loop) {
            Ok(gfx) => {
                let size = physical_to_logical(gfx.window.inner_size(), gfx.window.scale_factor());
                let scale_factor = gfx.window.scale_factor() as f32;
                gfx.window.request_redraw();
                self.state = Some(gfx);
                self.dispatch(event_loop, PlatformEvent::Resized { size, scale_factor });
                // `wake` đến trước khi có cửa sổ được giữ lại; xử lý ngay bây giờ.
                self.drain_proxy(event_loop);
            }
            Err(e) => {
                self.error = Some(e);
                event_loop.exit();
            }
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, _event: ()) {
        self.drain_proxy(event_loop);
    }

    fn new_events(&mut self, event_loop: &ActiveEventLoop, _cause: StartCause) {
        self.fire_due_timers(event_loop);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        event_loop.set_control_flow(control_flow(self.timers.next_deadline()));
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(gfx) = self.state.as_mut() else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => self.dispatch(event_loop, PlatformEvent::CloseRequested),
            WindowEvent::Resized(physical) => {
                gfx.renderer.resize(physical.width, physical.height);
                let scale = gfx.window.scale_factor();
                let size = physical_to_logical(physical, scale);
                let scale_factor = scale as f32;
                self.dispatch(event_loop, PlatformEvent::Resized { size, scale_factor });
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                let physical = gfx.window.inner_size();
                let size = physical_to_logical(physical, scale_factor);
                self.dispatch(
                    event_loop,
                    PlatformEvent::Resized {
                        size,
                        scale_factor: scale_factor as f32,
                    },
                );
            }
            WindowEvent::RedrawRequested => {
                self.dispatch(event_loop, PlatformEvent::RedrawRequested)
            }
            WindowEvent::Occluded(occluded) => {
                if self.loop_state.set_occluded(occluded) {
                    gfx.window.request_redraw();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.pointer = input::physical_to_dp(position, gfx.window.scale_factor());
                let position = self.pointer;
                self.dispatch(event_loop, PlatformEvent::PointerMoved { position });
            }
            WindowEvent::CursorLeft { .. } => self.dispatch(event_loop, PlatformEvent::PointerLeft),
            WindowEvent::MouseInput { state, button, .. } => {
                let event = PlatformEvent::PointerButton {
                    button: input::map_button(button),
                    state: input::map_state(state),
                    position: self.pointer,
                };
                self.dispatch(event_loop, event);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let event = PlatformEvent::Scroll {
                    delta: input::map_scroll(delta, gfx.window.scale_factor()),
                    position: self.pointer,
                };
                self.dispatch(event_loop, event);
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = input::map_modifiers(modifiers.state());
                let modifiers = self.modifiers;
                self.dispatch(event_loop, PlatformEvent::ModifiersChanged(modifiers));
            }
            WindowEvent::Focused(focused) => {
                self.dispatch(event_loop, PlatformEvent::FocusChanged(focused));
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let (key_event, text) = input::keyboard_events(
                    event.state,
                    &event.logical_key,
                    event.physical_key,
                    event.text.as_deref(),
                    event.repeat,
                    self.modifiers,
                    &mut self.text_dedup,
                );
                self.dispatch(event_loop, key_event);
                if let Some(text) = text {
                    self.dispatch(event_loop, text);
                }
            }
            WindowEvent::Ime(Ime::Commit(text)) => {
                if let Some(text) = self.text_dedup.accept_ime(text) {
                    self.dispatch(event_loop, PlatformEvent::TextInput(text));
                }
            }
            WindowEvent::Ime(ime) => {
                if let Some(event) = map_ime(ime) {
                    self.dispatch(event_loop, event);
                }
            }
            _ => {}
        }
    }
}

/// Đổi sự kiện IME của winit sang `PlatformEvent`. `Commit` trả `None`: nó đi qua `TextDedup`
/// để không trùng với `KeyEvent.text` (xem `WindowEvent::Ime(Ime::Commit)` ở `window_event`).
fn map_ime(ime: Ime) -> Option<PlatformEvent> {
    match ime {
        Ime::Enabled => Some(PlatformEvent::ImeEnabled),
        Ime::Disabled => Some(PlatformEvent::ImeDisabled),
        Ime::Preedit(text, cursor) => {
            let cursor = sanitize_preedit_cursor(&text, cursor);
            Some(PlatformEvent::ImePreedit { text, cursor })
        }
        Ime::Commit(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::display_list::DisplayList;
    use crate::resource::ResourceBudget;
    use crate::runtime::frame::FrameOutcome;
    use crate::runtime::loop_state::Outcome;
    use crate::runtime::scheduler::TimerId;

    fn preedit(text: &str, cursor: Option<(usize, usize)>) -> Option<PlatformEvent> {
        map_ime(Ime::Preedit(text.into(), cursor))
    }

    fn cursor_of(event: Option<PlatformEvent>) -> Option<(usize, usize)> {
        match event {
            Some(PlatformEvent::ImePreedit { cursor, .. }) => cursor,
            other => panic!("not a preedit: {other:?}"),
        }
    }

    #[test]
    fn preedit_cursor_at_between_and_outside_characters() {
        // "Việ": V(1) i(1) ê(2)... dùng chuỗi có ký tự nhiều byte: "aêb" = a(0) ê(1..3) b(3..4).
        let text = "aêb";
        for (cursor, want) in [
            (Some((0, 0)), Some((0, 0))), // đầu chuỗi
            (Some((1, 1)), Some((1, 1))), // trước ê
            (Some((3, 3)), Some((3, 3))), // sau ê, giữa hai ký tự
            (Some((4, 4)), Some((4, 4))), // cuối chuỗi
            (Some((1, 3)), Some((1, 3))), // chọn đúng ê
            (None, None),                 // ẩn con trỏ
            (Some((2, 2)), None),         // giữa hai byte của ê
            (Some((1, 2)), None),         // cuối rơi vào giữa ê
            (Some((3, 1)), None),         // đầu > cuối
            (Some((0, 5)), None),         // vượt độ dài
            (Some((9, 9)), None),         // hoàn toàn ngoài
            (Some((usize::MAX, usize::MAX)), None),
        ] {
            assert_eq!(cursor_of(preedit(text, cursor)), want, "{cursor:?}");
        }
        // Chuỗi rỗng: chỉ (0, 0) hợp lệ.
        assert_eq!(cursor_of(preedit("", Some((0, 0)))), Some((0, 0)));
        assert_eq!(cursor_of(preedit("", Some((0, 1)))), None);
        // Cursor sai không làm mất văn bản đang soạn.
        assert_eq!(
            preedit("aêb", Some((2, 2))),
            Some(PlatformEvent::ImePreedit {
                text: "aêb".into(),
                cursor: None
            })
        );
    }

    /// Mô phỏng phiên Telex: gõ `a`, `a` (→ â), `s` (→ ấ), rồi commit.
    #[test]
    fn simulated_telex_session_preedit_then_commit() {
        let mut dedup = TextDedup::default();
        let mut events = Vec::new();
        for ime in [
            Ime::Enabled,
            Ime::Preedit("a".into(), Some((1, 1))),
            Ime::Preedit("â".into(), Some((2, 2))),
            Ime::Preedit("ấ".into(), Some((3, 3))),
            Ime::Preedit(String::new(), None), // hết soạn, ngay trước commit
        ] {
            events.extend(map_ime(ime));
        }
        let committed = match Ime::Commit("ấ".into()) {
            Ime::Commit(text) => dedup.accept_ime(text),
            _ => unreachable!(),
        };
        assert_eq!(
            events,
            vec![
                PlatformEvent::ImeEnabled,
                PlatformEvent::ImePreedit {
                    text: "a".into(),
                    cursor: Some((1, 1))
                },
                PlatformEvent::ImePreedit {
                    text: "â".into(),
                    cursor: Some((2, 2))
                },
                PlatformEvent::ImePreedit {
                    text: "ấ".into(),
                    cursor: Some((3, 3))
                },
                PlatformEvent::ImePreedit {
                    text: String::new(),
                    cursor: None
                },
            ]
        );
        assert_eq!(committed.as_deref(), Some("ấ"));
    }

    #[test]
    fn simulated_cancel_clears_preedit_without_commit() {
        let events: Vec<_> = [
            Ime::Enabled,
            Ime::Preedit("â".into(), Some((2, 2))),
            Ime::Preedit(String::new(), None), // người dùng huỷ (Esc)
            Ime::Disabled,
        ]
        .into_iter()
        .filter_map(map_ime)
        .collect();
        assert_eq!(
            events.last(),
            Some(&PlatformEvent::ImeDisabled),
            "{events:?}"
        );
        assert!(events.contains(&PlatformEvent::ImePreedit {
            text: String::new(),
            cursor: None
        }));
        // Không có TextInput nào sinh ra từ phiên bị huỷ.
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, PlatformEvent::TextInput(_)))
        );
    }

    struct NoWake;
    impl Waker for NoWake {
        fn wake(&self) -> bool {
            true
        }
    }

    #[test]
    fn set_ime_cursor_area_validates_and_records_the_last_call() {
        use crate::geometry::Rect;
        let mut text = TextSystem::deterministic();
        let mut timers = Timers::default();
        let proxy = Proxy::new(NoWake);
        let mut ctx = Context::new(&mut text, &mut timers, &proxy, Instant::now());
        let ok = Rect::new(Point::new(5.0, 6.0), Size::new(0.0, 18.0)); // caret rộng 0
        assert!(ctx.set_ime_cursor_area(ok).is_ok());
        for bad in [
            Rect::new(Point::new(f32::NAN, 0.0), Size::new(1.0, 1.0)),
            Rect::new(Point::new(0.0, f32::INFINITY), Size::new(1.0, 1.0)),
            Rect::new(Point::new(0.0, 0.0), Size::new(-1.0, 1.0)),
            Rect::new(Point::new(0.0, 0.0), Size::new(1.0, f32::NAN)),
        ] {
            assert!(
                matches!(ctx.set_ime_cursor_area(bad), Err(Error::InvalidSize(_))),
                "{bad:?}"
            );
        }
        // Lỗi không xoá vùng hợp lệ đã đặt.
        assert_eq!(ctx.into_commands().ime_area, Some(ok));
    }

    #[test]
    fn set_title_last_call_wins_and_is_sanitized() {
        let mut text = TextSystem::deterministic();
        let mut timers = Timers::default();
        let proxy = Proxy::new(NoWake);
        let mut ctx = Context::new(&mut text, &mut timers, &proxy, Instant::now());
        ctx.set_title("đầu tiên");
        ctx.set_title(String::from("cuối\x1b[0m\ncùng"));
        assert_eq!(
            ctx.into_commands().title.as_deref(),
            Some("cuối[0mcùng"),
            "lần gọi cuối thắng và đã được lọc"
        );
        // Không gọi thì không có lệnh.
        let ctx = Context::new(&mut text, &mut timers, &proxy, Instant::now());
        assert_eq!(ctx.into_commands().title, None);
    }

    #[test]
    fn set_title_commands_apply_only_on_change() {
        use crate::runtime::title::apply_title;
        let mut text = TextSystem::deterministic();
        let mut timers = Timers::default();
        let proxy = Proxy::new(NoWake);
        let mut last = Some("Macon".to_string());
        let mut applied = Vec::new();
        for title in ["Macon", "Tiếng Việt", "Tiếng Việt", "Macon"] {
            let mut ctx = Context::new(&mut text, &mut timers, &proxy, Instant::now());
            ctx.set_title(title);
            let mut commands = ctx.into_commands();
            apply_title(&mut last, commands.title.take(), |t| {
                applied.push(t.to_string());
            });
        }
        assert_eq!(applied, ["Tiếng Việt", "Macon"]);
    }

    #[test]
    fn set_ime_allowed_records_the_last_call_and_is_absent_by_default() {
        let mut text = TextSystem::deterministic();
        let mut timers = Timers::default();
        let proxy = Proxy::new(NoWake);
        let ctx = Context::new(&mut text, &mut timers, &proxy, Instant::now());
        assert_eq!(
            ctx.into_commands().ime_allowed,
            None,
            "không gọi: không có lệnh"
        );

        let mut ctx = Context::new(&mut text, &mut timers, &proxy, Instant::now());
        ctx.set_ime_allowed(false);
        assert_eq!(ctx.commands.ime_allowed, Some(false));
        ctx.set_ime_allowed(true);
        ctx.set_ime_allowed(false);
        ctx.set_ime_allowed(true);
        assert_eq!(
            ctx.into_commands().ime_allowed,
            Some(true),
            "lần cuối thắng"
        );
    }

    #[test]
    fn ime_allowed_is_applied_only_when_the_value_changes() {
        const { assert!(DEFAULT_IME_ALLOWED, "mặc định giữ IME bật") };
        let mut current = DEFAULT_IME_ALLOWED;
        assert_eq!(ime_change(&mut current, None), None, "không gọi: không đổi");
        assert_eq!(ime_change(&mut current, Some(true)), None, "trùng mặc định");
        assert_eq!(ime_change(&mut current, Some(false)), Some(false));
        assert!(!current);
        assert_eq!(ime_change(&mut current, Some(false)), None, "đã tắt rồi");
        assert_eq!(ime_change(&mut current, None), None);
        assert_eq!(ime_change(&mut current, Some(true)), Some(true));
        assert!(current);
    }

    #[test]
    fn ime_enabled_and_disabled_map_to_events() {
        assert_eq!(map_ime(Ime::Enabled), Some(PlatformEvent::ImeEnabled));
        assert_eq!(map_ime(Ime::Disabled), Some(PlatformEvent::ImeDisabled));
    }

    #[test]
    fn ime_preedit_keeps_text_and_cursor() {
        // Telex: gõ "Viet" + "e" + "j" → đang soạn "Việ", con trỏ ở cuối (byte 5: "ệ" 3 byte).
        assert_eq!(
            map_ime(Ime::Preedit("Việ".into(), Some((5, 5)))),
            Some(PlatformEvent::ImePreedit {
                text: "Việ".into(),
                cursor: Some((5, 5)),
            })
        );
        assert_eq!(
            map_ime(Ime::Preedit("ê".into(), None)),
            Some(PlatformEvent::ImePreedit {
                text: "ê".into(),
                cursor: None,
            })
        );
    }

    #[test]
    fn ime_empty_preedit_means_composition_cleared() {
        assert_eq!(
            map_ime(Ime::Preedit(String::new(), None)),
            Some(PlatformEvent::ImePreedit {
                text: String::new(),
                cursor: None,
            })
        );
    }

    #[test]
    fn ime_commit_is_left_to_text_dedup() {
        assert_eq!(map_ime(Ime::Commit("ê".into())), None);
    }

    #[test]
    fn physical_to_logical_divides_by_scale() {
        let size = physical_to_logical(PhysicalSize::new(1500, 750), 1.5);
        assert_eq!(size, Size::new(1000.0, 500.0));
    }

    #[test]
    fn minimized_is_zero_logical() {
        let size = physical_to_logical(PhysicalSize::new(0, 0), 2.0);
        assert_eq!(size, Size::new(0.0, 0.0));
    }

    #[test]
    fn commands_default_to_nothing() {
        let commands = Commands::default();
        assert!(!commands.redraw && !commands.exit);
        assert!(commands.clear.is_none() && commands.list.is_none());
    }

    fn commands(f: impl FnOnce(&mut Commands)) -> Commands {
        let mut commands = Commands::default();
        f(&mut commands);
        commands
    }

    #[test]
    fn on_demand_requests_nothing_without_a_command() {
        let mut state = LoopState::default();
        let outcome = state.apply(&Commands::default(), true, false);
        assert_eq!(
            outcome,
            Outcome {
                request_redraw: false,
                exit: false
            }
        );
    }

    #[test]
    fn explicit_request_and_renderer_request_are_honoured() {
        let mut state = LoopState::default();
        assert!(
            state
                .apply(&commands(|c| c.redraw = true), true, false)
                .request_redraw
        );
        assert!(state.apply(&Commands::default(), true, true).request_redraw);
    }

    #[test]
    fn continuous_requests_only_when_visible_and_drawable() {
        let mut state = LoopState::default();
        let go = commands(|c| c.mode = Some(RedrawMode::Continuous));
        assert!(state.apply(&go, true, false).request_redraw);
        assert!(
            !state
                .apply(&Commands::default(), false, false)
                .request_redraw
        ); // size 0
        assert!(!state.set_occluded(true));
        assert!(
            !state
                .apply(&Commands::default(), true, false)
                .request_redraw
        ); // bị che
        assert!(state.set_occluded(false)); // hiện lại → đá lại vòng vẽ
        assert!(
            state
                .apply(&Commands::default(), true, false)
                .request_redraw
        );
    }

    #[test]
    fn exit_wins_over_redraw() {
        let mut state = LoopState::default();
        let outcome = state.apply(
            &commands(|c| {
                c.exit = true;
                c.redraw = true;
                c.mode = Some(RedrawMode::Continuous);
            }),
            true,
            true,
        );
        assert_eq!(
            outcome,
            Outcome {
                request_redraw: false,
                exit: true
            }
        );
    }

    // --- Đếm khung bằng vòng lặp mô phỏng, dùng đúng `LoopState` của vòng lặp thật. ---

    use crate::runtime::input::{ButtonState, Key, NamedKey, PhysicalKey, PointerButton};

    struct NoWaker;
    impl Waker for NoWaker {
        fn wake(&self) -> bool {
            true
        }
    }

    /// Chạy `script` rồi tiếp tục trả `RedrawRequested` chừng nào `LoopState` còn yêu cầu, tối đa
    /// `max_frames` khung. Trả về số `RedrawRequested` đã phát. `None` nếu máy không có font.
    fn count_frames(app: impl App, script: Vec<PlatformEvent>, max_frames: u32) -> Option<u32> {
        count_frames_and_renders(app, script, max_frames).map(|(frames, _)| frames)
    }

    /// Như `count_frames` nhưng trả thêm số lần thực sự vẽ+present (`settle` cho phép vẽ).
    fn count_frames_and_renders(
        mut app: impl App,
        script: Vec<PlatformEvent>,
        max_frames: u32,
    ) -> Option<(u32, u32)> {
        let mut text = match TextSystem::new() {
            Ok(text) => text,
            Err(e) => {
                // CI đặt MACON_REQUIRE_GPU để thiếu font là lỗi, không phải bỏ qua im lặng.
                assert!(
                    std::env::var_os("MACON_REQUIRE_GPU").is_none(),
                    "MACON_REQUIRE_GPU set but no system fonts: {e}"
                );
                eprintln!("SKIPPED: {e}");
                return None;
            }
        };
        let mut state = LoopState::default();
        let clock = crate::runtime::time::ManualClock::new();
        let mut timers = Timers::default();
        let proxy = Proxy::new(NoWaker);
        let mut queue: std::collections::VecDeque<_> = script.into();
        let (mut frames, mut renders, mut redraw_pending) = (0, 0, false);
        loop {
            let event = if redraw_pending && frames < max_frames {
                redraw_pending = false;
                PlatformEvent::RedrawRequested
            } else if let Some(event) = queue.pop_front() {
                event
            } else {
                break;
            };
            let is_redraw = event == PlatformEvent::RedrawRequested;
            if is_redraw {
                frames += 1;
            }
            let mut ctx = Context::new(&mut text, &mut timers, &proxy, clock.now());
            app.event(event, &mut ctx);
            let mut commands = ctx.commands;
            if settle(is_redraw, &mut commands) {
                renders += 1;
            }
            let outcome = state.apply(&commands, true, false);
            redraw_pending |= outcome.request_redraw;
            if outcome.exit {
                break;
            }
        }
        Some((frames, renders))
    }

    fn noisy_input(count: usize) -> Vec<PlatformEvent> {
        (0..count)
            .map(|i| match i % 5 {
                0 => PlatformEvent::PointerMoved {
                    position: Point::new(i as f32, 1.0),
                },
                1 => PlatformEvent::PointerButton {
                    button: PointerButton::Primary,
                    state: ButtonState::Pressed,
                    position: Point::default(),
                },
                2 => PlatformEvent::key(
                    Key::Named(NamedKey::Tab),
                    ButtonState::Pressed,
                    false,
                    Modifiers::default(),
                ),
                3 => PlatformEvent::TextInput("ữ".into()),
                _ => PlatformEvent::FocusChanged(i % 2 == 0),
            })
            .collect()
    }

    /// Ứng dụng không bao giờ yêu cầu vẽ.
    struct Idle;
    impl App for Idle {
        fn event(&mut self, _event: PlatformEvent, _ctx: &mut Context) {}
    }

    /// Yêu cầu vẽ đúng một lần cho mỗi sự kiện phím.
    struct RedrawOnKey;
    impl App for RedrawOnKey {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            if matches!(event, PlatformEvent::Key { .. }) {
                ctx.request_redraw();
            }
        }
    }

    /// Bật vẽ liên tục ở sự kiện đầu tiên, tắt sau `stop_after` khung.
    struct Animation {
        frames: u32,
        stop_after: u32,
    }
    impl App for Animation {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            match event {
                PlatformEvent::RedrawRequested => {
                    self.frames += 1;
                    if self.frames == self.stop_after {
                        ctx.set_redraw_mode(RedrawMode::OnDemand);
                    }
                }
                _ => ctx.set_redraw_mode(RedrawMode::Continuous),
            }
        }
    }

    #[test]
    fn idle_draws_zero_frames_for_any_amount_of_input() {
        let frames = count_frames(Idle, noisy_input(1000), 1000);
        assert!(matches!(frames, None | Some(0)), "{frames:?}");
    }

    #[test]
    fn on_demand_draws_exactly_one_frame_per_request() {
        // 1000 sự kiện, 200 trong đó là phím → đúng 200 khung.
        let frames = count_frames(RedrawOnKey, noisy_input(1000), 1000);
        assert!(matches!(frames, None | Some(200)), "{frames:?}");
    }

    #[test]
    fn continuous_draws_every_frame_until_switched_off() {
        let app = Animation {
            frames: 0,
            stop_after: 60,
        };
        let frames = count_frames(app, vec![PlatformEvent::FocusChanged(true)], 10_000);
        assert!(matches!(frames, None | Some(60)), "{frames:?}");
    }

    #[test]
    fn continuous_never_stops_by_itself() {
        let app = Animation {
            frames: 0,
            stop_after: u32::MAX,
        };
        let frames = count_frames(app, vec![PlatformEvent::FocusChanged(true)], 500);
        assert!(matches!(frames, None | Some(500)), "{frames:?}");
    }

    #[test]
    fn dropped_frame_after_surface_loss_is_redrawn_in_on_demand_mode() {
        use crate::gpu::recovery_after;
        // OnDemand: không ai yêu cầu vẽ; chỉ có kết quả của renderer (mất bề mặt) mới đòi khung mới.
        let mut state = LoopState::default();
        let recovery = recovery_after(&wgpu::CurrentSurfaceTexture::Lost, 0);
        let outcome = state.apply(&Commands::default(), true, recovery.redraw);
        assert!(
            outcome.request_redraw,
            "khung bị bỏ vì mất bề mặt phải được vẽ lại, không để màn hình trống tới sự kiện sau"
        );
    }

    /// Vẽ (clear + draw) ở MỌI sự kiện, kể cả chuột/phím.
    struct DrawsOnEveryEvent;
    impl App for DrawsOnEveryEvent {
        fn event(&mut self, _event: PlatformEvent, ctx: &mut Context) {
            ctx.clear(Color::BLACK);
            ctx.draw(DisplayList::new());
        }
    }

    #[test]
    fn drawing_commands_are_only_rendered_during_redraw_requested() {
        let mut cmds = Commands {
            clear: Some(Color::WHITE),
            ..Commands::default()
        };
        assert!(
            !settle(false, &mut cmds),
            "clear ngoài RedrawRequested không được present"
        );
        let mut cmds = Commands {
            list: Some(DisplayList::new()),
            ..Commands::default()
        };
        assert!(
            !settle(false, &mut cmds),
            "draw ngoài RedrawRequested không được present"
        );
        let mut cmds = Commands {
            clear: Some(Color::WHITE),
            ..Commands::default()
        };
        assert!(settle(true, &mut cmds), "trong RedrawRequested thì vẽ");
    }

    #[test]
    fn drawing_outside_redraw_requested_is_not_swallowed_but_scheduled() {
        let mut cmds = Commands {
            list: Some(DisplayList::new()),
            ..Commands::default()
        };
        settle(false, &mut cmds);
        assert!(
            cmds.redraw,
            "ứng dụng muốn vẽ → hẹn một RedrawRequested để vẽ đúng chỗ"
        );
        // Không có lệnh vẽ thì không tự hẹn.
        let mut cmds = Commands::default();
        settle(false, &mut cmds);
        assert!(!cmds.redraw);
    }

    #[test]
    fn input_events_never_present_a_frame_by_themselves() {
        let result = count_frames_and_renders(DrawsOnEveryEvent, noisy_input(100), 1000);
        if let Some((frames, renders)) = result {
            // Mỗi lần present phải ứng với một RedrawRequested thật.
            assert_eq!(renders, frames, "frames={frames} renders={renders}");
        }
    }

    /// Mô phỏng một bề mặt LUÔN lỗi với `failure`: số khung `RedrawRequested` được vẽ trước khi vòng
    /// lặp tự dừng (tối đa 1000). Phản ánh đúng logic của `Renderer::render`.
    fn frames_until_quiet(mode: RedrawMode, failure: &wgpu::CurrentSurfaceTexture) -> u32 {
        use crate::gpu::recovery_after;
        let mut state = LoopState::default();
        let mut failed = 0;
        let mut frames = 0;
        let mut pending = state
            .apply(
                &Commands {
                    mode: Some(mode),
                    redraw: true,
                    ..Commands::default()
                },
                true,
                false,
            )
            .request_redraw;
        while pending && frames < 1000 {
            frames += 1;
            let recovery = recovery_after(failure, failed);
            failed += 1;
            state.set_surface_stalled(failed >= crate::gpu::MAX_FRAME_RETRIES);
            pending = state
                .apply(&Commands::default(), true, recovery.redraw)
                .request_redraw;
        }
        frames
    }

    #[test]
    fn a_permanently_failing_surface_never_causes_an_endless_retry_loop() {
        use crate::gpu::MAX_FRAME_RETRIES;
        let failures = [
            ("Lost", wgpu::CurrentSurfaceTexture::Lost),
            ("Outdated", wgpu::CurrentSurfaceTexture::Outdated),
            ("Timeout", wgpu::CurrentSurfaceTexture::Timeout),
            ("Validation", wgpu::CurrentSurfaceTexture::Validation),
            ("Occluded", wgpu::CurrentSurfaceTexture::Occluded),
        ];
        for mode in [RedrawMode::OnDemand, RedrawMode::Continuous] {
            for (name, failure) in &failures {
                let frames = frames_until_quiet(mode, failure);
                assert!(
                    frames <= MAX_FRAME_RETRIES + 1,
                    "{mode:?}/{name}: {frames} khung liên tiếp trên bề mặt luôn lỗi (giới hạn {})",
                    MAX_FRAME_RETRIES + 1
                );
            }
        }
    }

    // --- Hẹn giờ trong vòng lặp mô phỏng (đồng hồ ảo, dùng đúng `due_events`/`LoopState`). ---

    /// Vòng lặp mô phỏng có thời gian ảo. `step` phát một sự kiện; `advance` tiến đồng hồ rồi xử lý
    /// hẹn đến hạn như `new_events` của vòng lặp thật.
    struct TimedSim<A: App> {
        app: A,
        text: TextSystem,
        state: LoopState,
        clock: crate::runtime::time::ManualClock,
        timers: Timers,
        proxy: Proxy,
        frames: u32,
        timer_events: Vec<TimerId>,
        redraw_pending: bool,
    }

    impl<A: App> TimedSim<A> {
        fn new(app: A) -> Option<Self> {
            let text = match TextSystem::new() {
                Ok(text) => text,
                Err(e) => {
                    assert!(
                        std::env::var_os("MACON_REQUIRE_GPU").is_none(),
                        "MACON_REQUIRE_GPU set but no system fonts: {e}"
                    );
                    eprintln!("SKIPPED: {e}");
                    return None;
                }
            };
            Some(Self {
                app,
                text,
                state: LoopState::default(),
                clock: crate::runtime::time::ManualClock::new(),
                timers: Timers::default(),
                proxy: Proxy::new(NoWaker),
                frames: 0,
                timer_events: Vec::new(),
                redraw_pending: false,
            })
        }

        fn deliver(&mut self, event: PlatformEvent) {
            let is_redraw = event == PlatformEvent::RedrawRequested;
            if is_redraw {
                self.frames += 1;
            }
            if let PlatformEvent::Timer(id) = event {
                self.timer_events.push(id);
            }
            let mut ctx = Context::new(
                &mut self.text,
                &mut self.timers,
                &self.proxy,
                self.clock.now(),
            );
            self.app.event(event, &mut ctx);
            let mut commands = ctx.commands;
            settle(is_redraw, &mut commands);
            let outcome = self.state.apply(&commands, true, false);
            self.redraw_pending |= outcome.request_redraw;
        }

        /// Phát các khung đang chờ (tối đa `cap` để vòng liên tục không treo test).
        fn pump(&mut self, cap: u32) {
            let mut n = 0;
            while self.redraw_pending && n < cap {
                self.redraw_pending = false;
                self.deliver(PlatformEvent::RedrawRequested);
                n += 1;
            }
        }

        fn step(&mut self, event: PlatformEvent) {
            self.deliver(event);
            self.pump(10);
        }

        fn advance(&mut self, by: Duration) {
            self.clock.advance(by);
            let (events, redraw) = due_events(&mut self.timers, self.clock.now());
            for event in events {
                self.deliver(event);
            }
            self.redraw_pending |= redraw;
            self.pump(10);
        }
    }

    fn resized() -> PlatformEvent {
        PlatformEvent::Resized {
            size: Size::new(100.0, 100.0),
            scale_factor: 1.0,
        }
    }

    /// Hẹn một khung sau `delay` ngay ở `Resized` đầu tiên.
    struct FrameAfter {
        delay: Duration,
        count: usize,
    }
    impl App for FrameAfter {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            if matches!(event, PlatformEvent::Resized { .. }) {
                for _ in 0..self.count {
                    ctx.request_redraw_after(self.delay).unwrap();
                }
            }
        }
    }

    #[test]
    fn redraw_timer_gives_exactly_one_frame_at_its_deadline() {
        let app = FrameAfter {
            delay: Duration::from_millis(50),
            count: 1,
        };
        let Some(mut sim) = TimedSim::new(app) else {
            return;
        };
        sim.step(resized());
        assert_eq!(sim.frames, 0, "hẹn giờ chưa đến hạn thì không vẽ");
        sim.advance(Duration::from_millis(49));
        assert_eq!(sim.frames, 0, "không bao giờ sớm");
        sim.advance(Duration::from_millis(1));
        assert_eq!(sim.frames, 1);
        sim.advance(Duration::from_secs(10));
        assert_eq!(sim.frames, 1, "hẹn giờ chạy một lần; rảnh sau đó = 0 khung");
        assert_eq!(sim.timers.next_deadline(), None);
    }

    #[test]
    fn many_redraw_timers_due_together_give_one_frame() {
        let app = FrameAfter {
            delay: Duration::from_millis(20),
            count: 50,
        };
        let Some(mut sim) = TimedSim::new(app) else {
            return;
        };
        sim.step(resized());
        sim.advance(Duration::from_millis(20));
        assert_eq!(sim.frames, 1);
    }

    /// Hẹn một khung rồi huỷ ngay.
    struct ScheduleThenCancel;
    impl App for ScheduleThenCancel {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            if matches!(event, PlatformEvent::Resized { .. }) {
                let id = ctx.request_redraw_after(Duration::from_millis(5)).unwrap();
                assert!(ctx.cancel_timer(id));
                assert!(!ctx.cancel_timer(id));
            }
        }
    }

    #[test]
    fn cancelled_redraw_timer_draws_nothing() {
        let Some(mut sim) = TimedSim::new(ScheduleThenCancel) else {
            return;
        };
        sim.step(resized());
        sim.advance(Duration::from_secs(1));
        assert_eq!(sim.frames, 0);
    }

    /// Hẹn một `Timer` và nhớ id.
    struct NotifyApp {
        id: Option<TimerId>,
    }
    impl App for NotifyApp {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            if matches!(event, PlatformEvent::Resized { .. }) {
                self.id = Some(ctx.set_timer_after(Duration::from_millis(30)).unwrap());
            }
        }
    }

    #[test]
    fn notify_timer_delivers_its_own_id_once_without_a_frame() {
        let Some(mut sim) = TimedSim::new(NotifyApp { id: None }) else {
            return;
        };
        sim.step(resized());
        sim.advance(Duration::from_millis(29));
        assert!(sim.timer_events.is_empty());
        sim.advance(Duration::from_millis(1));
        let id = sim.app.id.unwrap();
        assert_eq!(sim.timer_events, vec![id]);
        sim.advance(Duration::from_secs(5));
        assert_eq!(sim.timer_events, vec![id], "một lần");
        assert_eq!(sim.frames, 0, "hẹn báo không tự vẽ");
    }

    /// Hẹn giờ lỗi (tràn) phải trả lỗi cho app, không panic, không hẹn gì.
    struct Overflow {
        result: Option<Result<TimerId, Error>>,
    }
    impl App for Overflow {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            if matches!(event, PlatformEvent::Resized { .. }) {
                self.result = Some(ctx.request_redraw_after(Duration::MAX));
            }
        }
    }

    #[test]
    fn timer_overflow_is_reported_to_the_app() {
        let Some(mut sim) = TimedSim::new(Overflow { result: None }) else {
            return;
        };
        sim.step(resized());
        assert!(matches!(sim.app.result, Some(Err(Error::Budget(_)))));
        assert_eq!(sim.timers.next_deadline(), None);
    }

    #[test]
    fn idle_loop_sleeps_until_next_deadline_or_forever() {
        let clock = crate::runtime::time::ManualClock::new();
        assert!(matches!(control_flow(None), ControlFlow::Wait));
        let deadline = clock.now() + Duration::from_millis(7);
        assert!(matches!(
            control_flow(Some(deadline)),
            ControlFlow::WaitUntil(d) if d == deadline
        ));
    }

    #[test]
    fn timer_events_do_not_break_continuous_or_idle_rules() {
        let Some(mut sim) = TimedSim::new(Idle) else {
            return;
        };
        sim.step(resized());
        for event in noisy_input(500) {
            sim.step(event);
        }
        sim.step(PlatformEvent::Woken);
        sim.advance(Duration::from_secs(60));
        assert_eq!(sim.frames, 0, "idle = 0 khung kể cả khi Woken");
    }

    #[test]
    fn window_simulation_gets_the_conformance_event_sequence() {
        use crate::runtime::conformance::*;
        let ticker = Ticker::default();
        let log = ticker.log.clone();
        let Some(mut sim) = TimedSim::new(ticker) else {
            return;
        };
        sim.step(PlatformEvent::Resized {
            size: size(),
            scale_factor: 1.0,
        });
        for _ in 0..TICKS {
            sim.advance(PERIOD);
        }
        sim.advance(Duration::from_secs(1));
        assert_eq!(*log.lock().unwrap(), expected());
    }

    /// Vẽ lại vô điều kiện mỗi lần nhận `Frame` (kiểu app sai) và đếm số `Frame` nhận được.
    struct DrawOnFrame {
        frames_seen: u32,
    }
    impl App for DrawOnFrame {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            if matches!(event, PlatformEvent::Frame(_)) {
                self.frames_seen += 1;
                ctx.draw(DisplayList::new());
            }
        }
    }

    #[test]
    fn frame_event_alone_does_not_generate_a_frame() {
        let Some(mut sim) = TimedSim::new(Idle) else {
            return;
        };
        sim.step(resized());
        let before = sim.frames;
        sim.step(PlatformEvent::Frame(FrameOutcome::ResourceExhausted));
        assert_eq!(sim.frames, before, "Frame không tự sinh khung");
    }

    #[test]
    fn drawing_inside_frame_event_schedules_exactly_one_redraw() {
        let Some(mut sim) = TimedSim::new(DrawOnFrame { frames_seen: 0 }) else {
            return;
        };
        sim.step(resized());
        let before = sim.frames;
        sim.step(PlatformEvent::Frame(FrameOutcome::ResourceExhausted));
        // Lệnh vẽ ngoài RedrawRequested chỉ hẹn một khung; sim không phát thêm `Frame` nên dừng ở đó.
        assert_eq!(sim.frames, before + 1);
        assert_eq!(sim.app.frames_seen, 1);
    }

    #[test]
    fn set_budget_is_recorded_as_a_command_and_stats_are_readable() {
        let mut text = match TextSystem::new() {
            Ok(text) => text,
            Err(_) => return,
        };
        let mut timers = Timers::default();
        let proxy = Proxy::new(NoWaker);
        let mut ctx = Context::new(&mut text, &mut timers, &proxy, Instant::now());
        assert_eq!(ctx.resource_stats(), ResourceStats::default());
        let budget = ResourceBudget {
            max_gpu_bytes: 123,
            max_cpu_bytes: 456,
        };
        ctx.set_budget(ResourceBudget::default());
        ctx.set_budget(budget);
        assert_eq!(
            ctx.into_commands().budget,
            Some(budget),
            "lần gọi cuối thắng"
        );
    }

    // --- Định danh khung (ADR 0017 QĐ-14.1): mô hình tham chiếu, đồng hồ giả, không GPU. ---

    /// Bề mặt/bộ vẽ giả cho MỘT `RedrawRequested`.
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Surface {
        /// Lấy được texture, vẽ, present.
        Present,
        /// Present nhưng atlas glyph tràn: `NeedsRetry(AtlasReset)`.
        AtlasOverflow,
        /// Lấy texture lỗi.
        Fails(SurfaceFailure),
        /// App không gọi `draw`/`clear` ở khung này.
        AppSkips,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum SurfaceFailure {
        Lost,
        Outdated,
        Timeout,
        Occluded,
    }

    impl SurfaceFailure {
        fn texture(self) -> wgpu::CurrentSurfaceTexture {
            match self {
                Self::Lost => wgpu::CurrentSurfaceTexture::Lost,
                Self::Outdated => wgpu::CurrentSurfaceTexture::Outdated,
                Self::Timeout => wgpu::CurrentSurfaceTexture::Timeout,
                Self::Occluded => wgpu::CurrentSurfaceTexture::Occluded,
            }
        }
    }

    /// Kết quả của bộ vẽ giả, tính bằng ĐÚNG các hàm ánh xạ mà `Renderer::render` dùng.
    fn fake_render(
        surface: Surface,
        failed_before: u32,
    ) -> (FrameOutcome, crate::profile::FrameAttemptOutcome) {
        use crate::gpu::{
            drawn_outcome, presented_attempt_outcome, surface_attempt_outcome,
            surface_failure_outcome,
        };
        match surface {
            Surface::Present | Surface::AtlasOverflow => {
                let overflow = surface == Surface::AtlasOverflow;
                let outcome = drawn_outcome(overflow, overflow, 0);
                let attempt = presented_attempt_outcome(&outcome);
                (outcome, attempt)
            }
            Surface::Fails(failure) => {
                let texture = failure.texture();
                (
                    surface_failure_outcome(&texture, failed_before),
                    surface_attempt_outcome(&texture),
                )
            }
            Surface::AppSkips => unreachable!("app không vẽ thì không gọi bộ vẽ"),
        }
    }

    /// "FakeHost": ghi id do engine cấp ở mỗi sự kiện và `frame_stats()` thấy được; vẽ trừ khi kịch bản
    /// bảo bỏ. Luôn xin khung kế tiếp cho tới hết kịch bản.
    #[derive(Default)]
    struct IdRecorder {
        /// Kịch bản còn lại (theo thứ tự `RedrawRequested`).
        script: std::collections::VecDeque<Surface>,
        /// Bản ghi mỗi `RedrawRequested`: (id app nhận, `frame_stats().frame_attempt_id` lúc đó).
        redraws: Vec<(Option<u64>, u64)>,
        /// Id thấy ở sự kiện KHÁC `RedrawRequested`.
        other_ids: Vec<Option<u64>>,
        current: Option<Surface>,
    }

    impl App for IdRecorder {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            if event != PlatformEvent::RedrawRequested {
                self.other_ids.push(ctx.frame_attempt_id());
                ctx.request_redraw();
                return;
            }
            self.redraws
                .push((ctx.frame_attempt_id(), ctx.frame_stats().frame_attempt_id));
            self.current = self.script.pop_front();
            if self.current != Some(Surface::AppSkips) {
                ctx.draw(DisplayList::new());
            }
            if !self.script.is_empty() {
                ctx.request_redraw();
            }
        }
    }

    /// Chạy `script` qua vòng lặp mô phỏng giống `Runner::dispatch`: lần thử bắt đầu trước app, kết thúc sau
    /// bộ vẽ; `NeedsRetry` xin thêm khung qua `LoopState`. Trả `FrameStats` của từng lần thử và app.
    fn run_attempts(script: &[Surface]) -> (Vec<crate::profile::FrameStats>, IdRecorder) {
        use crate::profile::{FrameProfiler, FrameWork, ProfileLevel, TextCounters};
        let mut text = TextSystem::deterministic();
        let clock = crate::runtime::time::ManualClock::new();
        let mut timers = Timers::default();
        let proxy = Proxy::new(NoWaker);
        let mut state = LoopState::default();
        let mut profiler = FrameProfiler::new(ProfileLevel::Timings);
        let mut app = IdRecorder {
            script: script.iter().copied().collect(),
            ..IdRecorder::default()
        };
        let mut all = Vec::new();
        let mut failed = 0;
        let mut pending = std::collections::VecDeque::from([PlatformEvent::FocusChanged(true)]);
        let mut redraw = false;
        while all.len() < 50 {
            let event = if let Some(event) = pending.pop_front() {
                event
            } else if std::mem::take(&mut redraw) {
                PlatformEvent::RedrawRequested
            } else {
                break;
            };
            let is_redraw = event == PlatformEvent::RedrawRequested;
            let attempt =
                is_redraw.then(|| profiler.begin(|| clock.now(), TextCounters::default()));
            let mut ctx = Context::new(&mut text, &mut timers, &proxy, clock.now());
            ctx.frame_stats = profiler.last();
            ctx.frame_attempt = attempt;
            app.event(event, &mut ctx);
            let mut commands = ctx.into_commands();
            let render = settle(is_redraw, &mut commands);
            let mut needs_redraw = false;
            if attempt.is_some() {
                let outcome = if render {
                    let surface = app.current.expect("kịch bản còn bước");
                    let (frame, outcome) = fake_render(surface, failed);
                    failed = if matches!(surface, Surface::Fails(_)) {
                        failed + 1
                    } else {
                        0
                    };
                    needs_redraw = frame.wants_redraw();
                    outcome
                } else {
                    crate::profile::FrameAttemptOutcome::NotDrawn
                };
                clock.advance(Duration::from_millis(16));
                let work = FrameWork {
                    passes: u32::from(outcome.presented()),
                    ..FrameWork::default()
                };
                all.push(profiler.finish(outcome, work, TextCounters::default(), || clock.now()));
            }
            redraw |= state.apply(&commands, true, needs_redraw).request_redraw;
        }
        (all, app)
    }

    #[test]
    fn frame_ids_follow_attempts_not_presents() {
        use crate::profile::FrameAttemptOutcome as A;
        use Surface::*;
        use SurfaceFailure as F;
        let script = [
            Present,
            Fails(F::Lost),
            Present,
            Fails(F::Outdated),
            Fails(F::Timeout),
            Present,
            Fails(F::Occluded),
            AtlasOverflow,
            Present, // khung thử lại sau atlas tràn là một RedrawRequested MỚI
            AppSkips,
            Present,
        ];
        let (all, app) = run_attempts(&script);
        let want = [
            (A::Presented, Some(1)),
            (A::SurfaceLost, None),
            (A::Presented, Some(2)),
            (A::SurfaceOutdated, None),
            (A::SurfaceTimeout, None),
            (A::Presented, Some(3)),
            (A::SkippedHidden, None),
            (A::PresentedNeedsRetry, Some(4)),
            (A::Presented, Some(5)),
            (A::NotDrawn, None),
            (A::Presented, Some(6)),
        ];
        let got: Vec<_> = all
            .iter()
            .map(|s| (s.outcome, s.presented_frame_id))
            .collect();
        assert_eq!(got, want);
        // `frame_attempt_id` tăng đúng 1 mỗi lần thử, kể cả bị bỏ/lỗi/thử lại.
        let ids: Vec<u64> = all.iter().map(|s| s.frame_attempt_id).collect();
        assert_eq!(ids, (1..=script.len() as u64).collect::<Vec<_>>());
        // App (FakeHost) nhận đúng id của lần thử đang chạy, và `frame_stats()` là lần thử trước đó.
        let seen: Vec<_> = app.redraws.iter().map(|(id, _)| *id).collect();
        assert_eq!(seen, ids.iter().map(|&id| Some(id)).collect::<Vec<_>>());
        let previous: Vec<u64> = app.redraws.iter().map(|(_, last)| *last).collect();
        assert_eq!(previous, (0..script.len() as u64).collect::<Vec<_>>());
        // Ngoài `RedrawRequested` không có id.
        assert!(app.other_ids.iter().all(Option::is_none));
        assert!(!app.other_ids.is_empty());
        // Khoảng present chỉ có ở lần present có lần present đo được trước đó, bỏ qua lần thử không present.
        assert_eq!(all[0].present_interval_ns, None);
        assert_eq!(all[2].present_interval_ns, Some(32_000_000));
        assert!(all[1].present_interval_ns.is_none());
    }

    #[test]
    fn report_of_the_simulated_run_counts_outcomes_and_presents() {
        use crate::profile::{FrameAttemptOutcome as A, FrameReport};
        use Surface::*;
        let (all, _) = run_attempts(&[Present, Fails(SurfaceFailure::Lost), AppSkips, Present]);
        let report = FrameReport::from_stats(&all);
        assert_eq!((report.attempts, report.presented), (4, 2));
        assert_eq!(report.missing_attempts, 0);
        assert_eq!(
            report.outcomes,
            vec![(A::Presented, 2), (A::NotDrawn, 1), (A::SurfaceLost, 1)]
        );
        assert_eq!(report.frame_ns.map(|p| p.count), Some(2));
    }

    /// Ghi lại mọi sự kiện mà ứng dụng nhận được.
    #[derive(Default)]
    struct Recorder(Vec<PlatformEvent>);
    impl App for Recorder {
        fn event(&mut self, event: PlatformEvent, _ctx: &mut Context) {
            self.0.push(event);
        }
    }

    /// Đưa từng sự kiện vào `app` qua `App::event`, như `Runner::dispatch` làm, không cần cửa sổ.
    fn deliver(app: &mut impl App, events: impl IntoIterator<Item = PlatformEvent>) {
        let mut text = TextSystem::deterministic();
        let mut timers = Timers::default();
        let proxy = Proxy::new(NoWaker);
        let clock = crate::runtime::time::ManualClock::new();
        for event in events {
            let mut ctx = Context::new(&mut text, &mut timers, &proxy, clock.now());
            app.event(event, &mut ctx);
        }
    }

    #[test]
    fn keyboard_input_reaches_the_app_with_the_winit_physical_key() {
        use winit::event::ElementState;
        use winit::keyboard::{Key as WinitKey, KeyCode, PhysicalKey as WinitPhysical};

        // AZERTY: phím ở vị trí Q của US ra "a" logic. Nếu nhánh `KeyboardInput` dựng sự kiện bằng
        // `PlatformEvent::key(..)` (đoán theo bố cục US) thì `physical` sẽ là `KeyA`, không phải `KeyQ`.
        let a = WinitKey::Character("a".into());
        let mut dedup = TextDedup::default();
        let mut app = Recorder::default();
        for (state, text) in [
            (ElementState::Pressed, Some("a")),
            (ElementState::Released, None),
        ] {
            let (key, text) = input::keyboard_events(
                state,
                &a,
                WinitPhysical::Code(KeyCode::KeyQ),
                text,
                false,
                Modifiers::default(),
                &mut dedup,
            );
            deliver(&mut app, std::iter::once(key).chain(text));
        }
        let key = |state| PlatformEvent::Key {
            key: Key::Character("a".into()),
            physical: PhysicalKey::KeyQ,
            state,
            repeat: false,
            modifiers: Modifiers::default(),
        };
        assert_eq!(
            app.0,
            [
                key(ButtonState::Pressed),
                PlatformEvent::TextInput("a".into()),
                key(ButtonState::Released),
            ]
        );
    }
}
