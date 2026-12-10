//! Cửa sổ và vòng lặp sự kiện. Event-driven: chỉ vẽ khi có `RedrawRequested`.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::{Ime, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::{Window, WindowId};

mod input;

use crate::display_list::DisplayList;
use crate::error::Error;
use crate::geometry::{Color, Point, Rect, Size};
use crate::render::Renderer;
use crate::runtime::input::{
    ButtonState, CursorIcon, Key, Modifiers, PointerButton, ScrollDelta, TextDedup, key_text,
};
use crate::runtime::scheduler::{Proxy, TimerId, TimerKind, Timers, Waker};
use crate::runtime::time::{Clock, SystemClock};
use crate::text::{TextStyle, TextSystem};

/// Cấu hình cửa sổ.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowConfig {
    /// Tiêu đề cửa sổ.
    pub title: String,
    /// Kích thước vùng client ban đầu (dp).
    pub size: Size,
}

/// Sự kiện nền tảng, theo kiểu của Macon.
///
/// Enum này sẽ còn được thêm biến thể (đã có `Woken`, `Timer` từ E3.1), nên bên ngoài crate `match` phải có
/// nhánh `_`; thêm biến thể mới không phải thay đổi phá vỡ.
///
/// ```compile_fail
/// // Liệt kê MỌI biến thể hiện có mà không có nhánh `_`: phải KHÔNG biên dịch được (enum là
/// // `#[non_exhaustive]`), nếu không thì thêm biến thể sẽ làm vỡ mã của người dùng crate.
/// use macon_engine::platform::PlatformEvent;
///
/// fn handle(event: PlatformEvent) {
///     match event {
///         PlatformEvent::CloseRequested => {}
///         PlatformEvent::Resized { .. } => {}
///         PlatformEvent::RedrawRequested => {}
///         PlatformEvent::PointerMoved { .. } => {}
///         PlatformEvent::PointerLeft => {}
///         PlatformEvent::PointerButton { .. } => {}
///         PlatformEvent::Scroll { .. } => {}
///         PlatformEvent::Key { .. } => {}
///         PlatformEvent::TextInput(_) => {}
///         PlatformEvent::ImeEnabled => {}
///         PlatformEvent::ImeDisabled => {}
///         PlatformEvent::ImePreedit { .. } => {}
///         PlatformEvent::ModifiersChanged(_) => {}
///         PlatformEvent::FocusChanged(_) => {}
///     }
/// }
/// ```
///
/// Cách viết đúng: luôn có nhánh `_`.
///
/// ```
/// use macon_engine::platform::PlatformEvent;
///
/// fn handle(event: PlatformEvent) -> bool {
///     match event {
///         PlatformEvent::CloseRequested => true,
///         _ => false,
///     }
/// }
/// assert!(handle(PlatformEvent::CloseRequested));
/// ```
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum PlatformEvent {
    /// Người dùng yêu cầu đóng cửa sổ.
    CloseRequested,
    /// Kích thước (dp) hoặc hệ số DPI đổi.
    Resized {
        /// Kích thước vùng client mới (dp).
        size: Size,
        /// Số pixel vật lý trên một dp.
        scale_factor: f32,
    },
    /// Cần vẽ khung mới.
    RedrawRequested,
    /// Con trỏ chuột di chuyển trong cửa sổ.
    PointerMoved {
        /// Vị trí (dp).
        position: Point,
    },
    /// Con trỏ chuột rời cửa sổ.
    PointerLeft,
    /// Nhấn hoặc nhả nút chuột.
    PointerButton {
        /// Nút.
        button: PointerButton,
        /// Nhấn hay nhả.
        state: ButtonState,
        /// Vị trí con trỏ lúc đó (dp); gốc (0, 0) nếu chưa nhận `PointerMoved` nào.
        position: Point,
    },
    /// Cuộn (con lăn, touchpad).
    Scroll {
        /// Độ cuộn.
        delta: ScrollDelta,
        /// Vị trí con trỏ lúc đó (dp).
        position: Point,
    },
    /// Nhấn hoặc nhả phím.
    Key {
        /// Phím logic.
        key: Key,
        /// Nhấn hay nhả.
        state: ButtonState,
        /// Sự kiện do giữ phím lặp lại.
        repeat: bool,
        /// Phím bổ trợ đang giữ.
        modifiers: Modifiers,
    },
    /// Văn bản được gõ (từ phím sinh ký tự hoặc IME commit). Văn bản đang soạn là `ImePreedit`.
    TextInput(String),
    /// IME bật cho cửa sổ (vd. bắt đầu một phiên gõ Telex).
    ImeEnabled,
    /// IME tắt: ứng dụng phải xoá văn bản đang soạn (preedit) nếu còn.
    ImeDisabled,
    /// Văn bản IME đang soạn, chưa commit (vd. chữ gạch chân khi gõ Telex). Mỗi sự kiện thay
    /// toàn bộ preedit trước đó; `text` rỗng nghĩa là hết soạn (thường ngay trước `TextInput`).
    ///
    /// `cursor` đã được kiểm: khoảng byte hợp lệ nằm trong `text`, đầu ≤ cuối, cả hai ở ranh giới
    /// ký tự; khoảng sai bị bỏ (thành `None`), không panic. Báo vị trí ô nhập cho IME bằng
    /// [`Context::set_ime_cursor_area`] để cửa sổ gợi ý nằm đúng chỗ.
    ImePreedit {
        /// Văn bản đang soạn.
        text: String,
        /// Khoảng byte (đầu, cuối) trong `text` của con trỏ; `None` là ẩn con trỏ.
        cursor: Option<(usize, usize)>,
    },
    /// Phím bổ trợ đổi.
    ModifiersChanged(Modifiers),
    /// Cửa sổ nhận hoặc mất focus.
    FocusChanged(bool),
    /// Một luồng khác gọi `Proxy::wake`. Nhiều lần `wake` trước khi vòng lặp xử lý gộp thành một.
    Woken,
    /// Một hẹn giờ đặt bằng `Context::set_timer_after/at` đã đến hạn (chạy một lần).
    Timer(TimerId),
}

/// Ứng dụng nhận sự kiện nền tảng.
pub trait App {
    /// Xử lý một sự kiện; dùng `ctx` để yêu cầu vẽ, xoá màu hoặc thoát.
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context);
}

/// Khi nào vẽ khung mới.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RedrawMode {
    /// Chỉ vẽ khi ứng dụng gọi `request_redraw` hoặc hệ điều hành yêu cầu (mặc định cho UI).
    /// Không có sự kiện thì không vẽ khung nào.
    #[default]
    OnDemand,
    /// Vẽ lại ngay sau mỗi khung (animation, viewport), nhịp theo vsync. Tạm dừng khi cửa sổ bị
    /// che hoặc có kích thước 0, tự tiếp tục khi hiện lại.
    Continuous,
}

/// Trạng thái quyết định có yêu cầu khung tiếp theo hay không. Tách khỏi winit để test bằng bộ
/// đếm khung mà không cần cửa sổ.
#[derive(Debug, Default)]
pub(crate) struct LoopState {
    mode: RedrawMode,
    occluded: bool,
    /// Bề mặt đã lỗi liên tiếp quá `MAX_FRAME_RETRIES` lần: ngừng tự vẽ liên tục cho tới khi một
    /// sự kiện bên ngoài (resize, input...) gây ra khung mới và nó thành công.
    surface_stalled: bool,
}

/// Việc vòng lặp phải làm sau khi ứng dụng xử lý xong một sự kiện.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Outcome {
    pub(crate) request_redraw: bool,
    pub(crate) exit: bool,
}

impl LoopState {
    /// Áp lệnh của ứng dụng. `drawable`: cửa sổ có kích thước khác 0. `needs_redraw`: renderer
    /// yêu cầu vẽ lại (atlas glyph vừa xoá).
    pub(crate) fn apply(
        &mut self,
        commands: &Commands,
        drawable: bool,
        needs_redraw: bool,
    ) -> Outcome {
        if let Some(mode) = commands.mode {
            self.mode = mode;
        }
        let continuous = self.wants_continuous_frame(drawable);
        Outcome {
            request_redraw: !commands.exit && (commands.redraw || needs_redraw || continuous),
            exit: commands.exit,
        }
    }

    pub(crate) fn is_continuous(&self) -> bool {
        self.mode == RedrawMode::Continuous
    }

    fn wants_continuous_frame(&self, drawable: bool) -> bool {
        self.mode == RedrawMode::Continuous && !self.occluded && !self.surface_stalled && drawable
    }

    fn set_surface_stalled(&mut self, stalled: bool) {
        self.surface_stalled = stalled;
    }

    /// Ghi nhận cửa sổ bị che/hiện lại. Trả về `true` nếu cần đá lại vòng vẽ liên tục.
    fn set_occluded(&mut self, occluded: bool) -> bool {
        self.occluded = occluded;
        !occluded && self.mode == RedrawMode::Continuous
    }
}

/// Các lệnh ứng dụng ghi lại trong `App::event`.
#[derive(Debug, Default)]
pub(crate) struct Commands {
    pub(crate) redraw: bool,
    pub(crate) exit: bool,
    pub(crate) clear: Option<Color>,
    pub(crate) list: Option<DisplayList>,
    pub(crate) cursor: Option<CursorIcon>,
    pub(crate) mode: Option<RedrawMode>,
    pub(crate) ime_area: Option<Rect>,
}

/// Quyết định có vẽ khung theo lệnh của ứng dụng không, và chuẩn hoá lệnh. Trả về `true` nếu phải
/// vẽ khung này.
pub(crate) fn settle(is_redraw_event: bool, commands: &mut Commands) -> bool {
    let wants_draw = commands.clear.is_some() || commands.list.is_some();
    if wants_draw && !is_redraw_event {
        // Lệnh vẽ ngoài RedrawRequested: không present ở đây; hẹn một khung để vẽ đúng chỗ.
        commands.redraw = true;
        return false;
    }
    wants_draw
}

/// Công cụ ứng dụng dùng trong `App::event`. Các lệnh có hiệu lực sau khi `event` trả về.
pub struct Context<'a> {
    text: &'a mut TextSystem,
    timers: &'a mut Timers,
    proxy: &'a Proxy,
    now: Instant,
    commands: Commands,
}

impl<'a> Context<'a> {
    /// Dựng `Context` cho một lần `App::event` (dùng chung với đường headless).
    pub(crate) fn new(
        text: &'a mut TextSystem,
        timers: &'a mut Timers,
        proxy: &'a Proxy,
        now: Instant,
    ) -> Self {
        Self {
            text,
            timers,
            proxy,
            now,
            commands: Commands::default(),
        }
    }

    /// Lấy các lệnh ứng dụng đã ghi.
    pub(crate) fn into_commands(self) -> Commands {
        self.commands
    }
}

impl Context<'_> {
    /// Yêu cầu một khung `RedrawRequested` nữa.
    pub fn request_redraw(&mut self) {
        self.commands.redraw = true;
    }

    /// Tay cầm để luồng nền gọi `Proxy::wake`/`request_redraw`. Lấy ở sự kiện đầu rồi đưa cho luồng.
    pub fn proxy(&self) -> Proxy {
        self.proxy.clone()
    }

    /// Hẹn một khung `RedrawRequested` sau `delay`. Hẹn redraw cùng đến hạn gộp thành một khung.
    /// Lỗi `Error::Budget` nếu tràn `Instant` hoặc quá nhiều hẹn đang chờ. Huỷ bằng `cancel_timer`.
    pub fn request_redraw_after(&mut self, delay: Duration) -> Result<TimerId, Error> {
        self.timers.after(self.now, delay, TimerKind::Redraw)
    }

    /// Hẹn một khung `RedrawRequested` tại `deadline` (đã qua thì ở vòng lặp kế tiếp).
    pub fn request_redraw_at(&mut self, deadline: Instant) -> Result<TimerId, Error> {
        self.timers.at(deadline, TimerKind::Redraw)
    }

    /// Hẹn một `PlatformEvent::Timer(id)` sau `delay` (một lần; muốn lặp thì hẹn lại).
    pub fn set_timer_after(&mut self, delay: Duration) -> Result<TimerId, Error> {
        self.timers.after(self.now, delay, TimerKind::Notify)
    }

    /// Hẹn một `PlatformEvent::Timer(id)` tại `deadline`.
    pub fn set_timer_at(&mut self, deadline: Instant) -> Result<TimerId, Error> {
        self.timers.at(deadline, TimerKind::Notify)
    }

    /// Huỷ hẹn giờ chưa bắn, có hiệu lực ngay. `false` nếu id lạ, đã bắn hoặc đã huỷ.
    pub fn cancel_timer(&mut self, id: TimerId) -> bool {
        self.timers.cancel(id)
    }

    /// Đổi chế độ vẽ; giữ nguyên cho tới khi đổi lại. Mặc định `OnDemand`.
    pub fn set_redraw_mode(&mut self, mode: RedrawMode) {
        self.commands.mode = Some(mode);
    }

    /// Thoát vòng lặp.
    pub fn exit(&mut self) {
        self.commands.exit = true;
    }

    /// Đặt display list cho khung hiện tại (vẽ trên màu xoá, mặc định đen). Hợp đồng: chỉ được
    /// present trong `RedrawRequested`, vào cuối xử lý sự kiện đó; gọi lần cuối thắng; nếu không gọi
    /// `draw`/`clear` thì giữ khung trước. Gọi ở sự kiện khác không present mà tự hẹn một
    /// `RedrawRequested`.
    pub fn draw(&mut self, list: DisplayList) {
        self.commands.list = Some(list);
    }

    /// Xoá khung hiện tại bằng `color` rồi present; cùng hợp đồng với [`Context::draw`].
    pub fn clear(&mut self, color: Color) {
        self.commands.clear = Some(color);
    }

    /// Đặt hình con trỏ chuột.
    pub fn set_cursor(&mut self, icon: CursorIcon) {
        self.commands.cursor = Some(icon);
    }

    /// Báo vùng (dp, gốc ở góc trên-trái cửa sổ) của con trỏ/ô đang nhập để hệ điều hành đặt cửa
    /// sổ gợi ý của IME cạnh đó. Đổi sang pixel vật lý đúng một lần ở ranh giới nền tảng. Gọi lại
    /// mỗi khi con trỏ đổi chỗ; lần gọi cuối trong một sự kiện thắng.
    ///
    /// Headless: KHÔNG làm gì (không có IME); hợp lệ để gọi, chỉ kiểm tham số. Lỗi
    /// `Error::InvalidSize` nếu toạ độ không hữu hạn hoặc kích thước âm (không áp dụng gì).
    pub fn set_ime_cursor_area(&mut self, area: Rect) -> Result<(), Error> {
        let finite = [
            area.origin.x,
            area.origin.y,
            area.size.width,
            area.size.height,
        ]
        .iter()
        .all(|v| v.is_finite());
        if !finite || area.size.width < 0.0 || area.size.height < 0.0 {
            return Err(Error::InvalidSize(format!(
                "IME cursor area must be finite with non-negative size: {area:?}"
            )));
        }
        self.commands.ime_area = Some(area);
        Ok(())
    }

    /// Kích thước (dp) của `text` khi dàn theo `style`.
    pub fn measure_text(&mut self, text: &str, style: &TextStyle) -> Size {
        self.text.measure(text, style)
    }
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
        config,
        app,
        text,
        pointer: Point::default(),
        modifiers: Modifiers::default(),
        text_dedup: TextDedup::default(),
        loop_state: LoopState::default(),
        timers: Timers::default(),
        proxy,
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
    loop_state: LoopState,
    timers: Timers,
    proxy: Proxy,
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
        window.set_ime_allowed(true);
        let renderer = Renderer::new(window.clone())?;
        Ok(Gfx { window, renderer })
    }

    fn dispatch(&mut self, event_loop: &ActiveEventLoop, event: PlatformEvent) {
        let is_redraw_event = event == PlatformEvent::RedrawRequested;
        let mut ctx = Context {
            text: &mut self.text,
            timers: &mut self.timers,
            proxy: &self.proxy,
            now: SystemClock.now(),
            commands: Commands::default(),
        };
        self.app.event(event, &mut ctx);
        let mut commands = ctx.commands;
        let render = settle(is_redraw_event, &mut commands);
        let Some(gfx) = self.state.as_mut() else {
            return;
        };
        if let Some(icon) = commands.cursor {
            gfx.window.set_cursor(input::map_cursor(icon));
        }
        if let Some(area) = commands.ime_area {
            let (position, size) = input::ime_area_to_physical(area, gfx.window.scale_factor());
            gfx.window.set_ime_cursor_area(position, size);
        }
        let physical = gfx.window.inner_size();
        let mut needs_redraw = false;
        if render {
            needs_redraw = gfx
                .renderer
                .render(
                    commands.clear.unwrap_or(Color::BLACK),
                    &commands.list.unwrap_or_default(),
                    &mut self.text,
                    gfx.window.scale_factor() as f32,
                    (physical.width, physical.height),
                )
                .wants_redraw();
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

/// Lấy các hẹn đến hạn tại `now`: các `Timer(id)` cần phát và có cần một khung redraw không.
pub(crate) fn due_events(timers: &mut Timers, now: Instant) -> (Vec<PlatformEvent>, bool) {
    let due = timers.take_due(now);
    let events = due.notify.into_iter().map(PlatformEvent::Timer).collect();
    (events, due.redraw)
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
                let state = input::map_state(event.state);
                let text = (state == ButtonState::Pressed)
                    .then(|| key_text(event.text.as_deref(), self.modifiers))
                    .flatten()
                    .and_then(|text| self.text_dedup.accept_key(text));
                if state == ButtonState::Released {
                    self.text_dedup.key_released();
                }
                let key_event = PlatformEvent::Key {
                    key: input::map_key(&event.logical_key),
                    state,
                    repeat: event.repeat,
                    modifiers: self.modifiers,
                };
                self.dispatch(event_loop, key_event);
                if let Some(text) = text {
                    self.dispatch(event_loop, PlatformEvent::TextInput(text));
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

/// Giữ `cursor` nếu là khoảng byte hợp lệ trong `text` (đầu ≤ cuối ≤ độ dài, cả hai ở ranh giới
/// ký tự), ngược lại bỏ (`None`): IME gửi offset sai không được làm app cắt chuỗi giữa ký tự.
pub(crate) fn sanitize_preedit_cursor(
    text: &str,
    cursor: Option<(usize, usize)>,
) -> Option<(usize, usize)> {
    let (start, end) = cursor?;
    (start <= end
        && end <= text.len()
        && text.is_char_boundary(start)
        && text.is_char_boundary(end))
    .then_some((start, end))
}

/// App và chuỗi sự kiện chuẩn dùng chung cho test "đường cửa sổ mô phỏng" và "headless" nhận cùng
/// một chuỗi sự kiện.
#[cfg(test)]
pub(crate) mod conformance {
    use super::*;

    pub(crate) const TICKS: u32 = 62;
    pub(crate) const PERIOD: Duration = Duration::from_millis(16);

    pub(crate) fn size() -> Size {
        Size::new(100.0, 100.0)
    }

    /// Hẹn lại mỗi 16 ms (một lần mỗi lần, không có hẹn lặp) và xin một khung cho mỗi nhịp.
    #[derive(Default)]
    pub(crate) struct Ticker {
        pub(crate) log: Arc<Mutex<Vec<String>>>,
        pub(crate) ticks: u32,
    }

    impl App for Ticker {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            self.log.lock().unwrap().push(format!("{event:?}"));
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
                _ => {}
            }
        }
    }

    /// Chuỗi sự kiện kỳ vọng: `Resized`, rồi mỗi nhịp một `Timer(id)` theo sau là `RedrawRequested`.
    pub(crate) fn expected() -> Vec<String> {
        let resized = PlatformEvent::Resized {
            size: size(),
            scale_factor: 1.0,
        };
        let mut out = vec![format!("{resized:?}")];
        for id in 0..TICKS {
            out.push(format!("Timer(TimerId({id}))"));
            out.push("RedrawRequested".to_string());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    use crate::runtime::input::{ButtonState, Key, NamedKey, PointerButton};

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
            let mut ctx = Context {
                text: &mut text,
                timers: &mut timers,
                proxy: &proxy,
                now: clock.now(),
                commands: Commands::default(),
            };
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
                2 => PlatformEvent::Key {
                    key: Key::Named(NamedKey::Tab),
                    state: ButtonState::Pressed,
                    repeat: false,
                    modifiers: Modifiers::default(),
                },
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
        use crate::render::recovery_after;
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
        use crate::render::recovery_after;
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
            state.set_surface_stalled(failed >= crate::render::MAX_FRAME_RETRIES);
            pending = state
                .apply(&Commands::default(), true, recovery.redraw)
                .request_redraw;
        }
        frames
    }

    #[test]
    fn a_permanently_failing_surface_never_causes_an_endless_retry_loop() {
        use crate::render::MAX_FRAME_RETRIES;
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
            let mut ctx = Context {
                text: &mut self.text,
                timers: &mut self.timers,
                proxy: &self.proxy,
                now: self.clock.now(),
                commands: Commands::default(),
            };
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
        use super::conformance::*;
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
}
