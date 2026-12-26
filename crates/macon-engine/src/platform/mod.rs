//! Cửa sổ và vòng lặp sự kiện. Event-driven: chỉ vẽ khi có `RedrawRequested`.

use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex};
use std::task::Poll;
use std::time::Duration;

use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{Ime, StartCause, WindowEvent};
use winit::event_loop::{
    ActiveEventLoop, ControlFlow, EventLoop, EventLoopBuilder, EventLoopProxy,
};
use winit::window::{Window, WindowAttributes, WindowId};

mod alarm;
#[cfg(target_os = "android")]
pub mod android;
mod clipboard;
mod file_drop;
mod gpu_slot;
mod input;
mod maintenance;
mod menu;
mod opening;
#[cfg(any(test, target_arch = "wasm32"))]
mod page;
mod pinch;
mod release;
mod safe_area;
mod suspend;
mod teardown;
mod theme;
mod touch;
#[cfg(feature = "tray")]
pub mod tray;
#[cfg(target_arch = "wasm32")]
mod web;
mod window_frame;
#[cfg(test)]
#[cfg(any(windows, target_os = "linux"))]
mod window_loss_tests;
mod window_options;

use self::alarm::Alarm;
use self::file_drop::FileDrop;
use self::gpu_slot::{GpuHost, GpuSlot, connected, serve_gpu};
use self::menu::MenuQueue;
use self::opening::{ANSWER_LIMIT, Opening};
use self::safe_area::SafeArea;
use self::suspend::SuspendHost;
use self::teardown::{Opened, StopHost, opened, serve_stop, serve_turn};
#[cfg(target_arch = "wasm32")]
pub use self::web::{run_on_canvas, stop_on_canvas};
use crate::error::Error;
use crate::geometry::{Color, Point, Size};
use crate::gpu::{CreateError, Renderer, abandon_release};
use crate::memory::MemoryLedger;
use crate::profile::{FrameAttemptOutcome, FrameProfiler, TextCounters};
use crate::resource::ResourceStats;
use crate::runtime::clipboard::{
    ClipboardBackend, EventOrigin, apply_clipboard, read_clipboard_files,
};
pub use crate::runtime::context::Context;
use crate::runtime::event::sanitize_preedit_cursor;
pub use crate::runtime::event::{App, PlatformEvent, RedrawMode, WindowConfig};
use crate::runtime::frame::FrameOutcome;
use crate::runtime::input::{ButtonState, Modifiers, PointerButton, TextDedup};
use crate::runtime::loop_state::{Commands, LoopState, fire_due, settle};
use crate::runtime::resources::texture_turn;
use crate::runtime::scheduler::{Proxy, Timers, Waker};
use crate::runtime::title::apply_title;
pub use crate::runtime::window::{SystemTheme, WindowCommand, WindowFrame};
use crate::text::TextSystem;
use crate::time::{Clock, Instant, SystemClock};
use touch::{TOUCH_IS_POINTER, TOUCH_LOST_SILENTLY, TouchPointer};
use window_frame::{FrameState, FrameWindow, Reaction, has_area};
#[cfg(target_arch = "wasm32")]
use winit::platform::web::WindowExtWebSys;

/// IME khi mở cửa sổ: bật (giữ hành vi từ trước `Context::set_ime_allowed`).
const DEFAULT_IME_ALLOWED: bool = true;

/// Hệ điều hành di động: cửa sổ phủ màn hình.
const MOBILE: bool = cfg!(any(target_os = "android", target_os = "ios"));

/// Android huỷ cửa sổ gốc ngay sau `suspended`, nên mọi bề mặt phải được thả trước khi callback đó trả về (hợp đồng của
/// winit). iOS giữ nguyên cửa sổ: chỉ ngừng vẽ.
const SUSPEND_DROPS_SURFACE: bool = cfg!(target_os = "android");

/// Focus khi chưa nhận `WindowEvent::Focused` nào: coi là có (ADR 0016 QĐ-8), dùng cho cổng clipboard.
const DEFAULT_FOCUSED: bool = true;

/// Áp lệnh `set_ime_allowed`: trả `Some(giá trị mới)` chỉ khi khác giá trị hiện tại (và ghi nhận nó),
/// `None` nếu không có lệnh hoặc không đổi, để không gọi winit thừa.
fn ime_change(current: &mut bool, requested: Option<bool>) -> Option<bool> {
    let allowed = requested.filter(|allowed| allowed != current)?;
    *current = allowed;
    Some(allowed)
}

/// Đưa `event` cho `app` qua `ctx` rồi áp lệnh clipboard của nó (ghi, rồi đọc theo cổng cử chỉ + focus).
/// Trả các lệnh còn lại và phản hồi `ClipboardText`, `ClipboardFiles` phải phát sau sự kiện này. App đã gọi `exit` thì vẫn ghi
/// (hợp đồng đã chọn) nhưng KHÔNG đọc: phản hồi sẽ bị bỏ, nên không chạm backend vô ích. Dùng chung với vòng
/// lặp mô phỏng trong test, nên cổng clipboard và thứ tự phát được test trên chính mã này.
///
/// `None`: app đã gọi `exit` ở một sự kiện trước nên KHÔNG được gọi nữa (winit phát nốt hàng đợi sau `exit()`).
/// Đây là chỗ duy nhất của đường cửa sổ gọi `App::event`, nên kiểm ở đây chặn mọi callback. Vòng lặp đang bị trang cho dừng
/// (`LoopState::leave`) thì lần gọi này là lần cuối, như thể app gọi `exit` trong đó.
fn deliver_to_app(
    app: &mut impl App,
    event: PlatformEvent,
    mut ctx: Context<'_>,
    clipboard: &mut impl ClipboardBackend,
    focused: bool,
    loop_state: &LoopState,
) -> Option<(Commands, Vec<PlatformEvent>)> {
    if loop_state.has_exited() {
        return None;
    }
    let origin = EventOrigin::of(&event);
    app.event(event, &mut ctx);
    let mut commands = ctx.commands;
    commands.exit |= loop_state.is_leaving();
    let reply = apply_clipboard(
        clipboard,
        commands.clipboard_write.take(),
        commands.clipboard_read && !commands.exit,
        origin,
        focused,
    );
    let files = read_clipboard_files(
        clipboard,
        commands.clipboard_files && !commands.exit,
        origin,
        focused,
    );
    Some((commands, reply.into_iter().chain(files).collect()))
}

/// Phát lần lượt `events`, dừng ngay sau sự kiện đầu tiên làm app thoát (`dispatch` trả `true`): các sự
/// kiện còn lại không được phát. Trả `true` nếu app đã thoát. Dùng cho mọi chuỗi sự kiện sinh ra từ một
/// lần đánh thức của winit (vd. phím rồi `TextInput`) để "app gọi `exit` thì không nhận thêm sự kiện" đúng cả giữa các sự
/// kiện của chuỗi. Nhiều hẹn đến hạn cùng lúc theo cùng luật, ở `fire_due`.
fn dispatch_in_order(
    events: impl IntoIterator<Item = PlatformEvent>,
    dispatch: impl FnMut(PlatformEvent) -> bool,
) -> bool {
    events.into_iter().any(dispatch)
}

/// Phát sự kiện đầu của một callback (`first` trả `true` nếu app đã thoát) rồi mới chạy việc nối tiếp
/// `then` (vd. xử lý `wake` đang chờ ở `resumed`). App đã thoát thì `then` KHÔNG chạy, để "app gọi `exit` thì
/// không nhận thêm sự kiện" đúng cả với `Woken`. Trả `true` nếu app đã thoát.
/// `target` được truyền vào cả hai bước để chúng cùng mượn được một đối tượng (vòng lặp).
fn dispatch_then<T>(
    target: &mut T,
    first: impl FnOnce(&mut T) -> bool,
    then: impl FnOnce(&mut T),
) -> bool {
    let exited = first(target);
    if !exited {
        then(target);
    }
    exited
}

/// Việc phải làm với cửa sổ (được tạo ẩn, issue #252) sau một sự kiện.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reveal {
    /// Giữ nguyên: đã hiện rồi, chưa thử vẽ khung nào, hoặc app đang thoát.
    Keep,
    /// Hiện cửa sổ.
    Show,
    /// Hiện cửa sổ rồi xin một khung: khung đầu bị bỏ vì cửa sổ chưa thấy được.
    ShowAndRedraw,
}

/// Quyết định hiện cửa sổ sau khi xử lý xong một sự kiện. `attempt`: kết quả lần thử khung, `None` nếu sự kiện
/// không phải `RedrawRequested`. Lần thử đầu tiên LUÔN hiện cửa sổ, kể cả khi lỗi hay app không vẽ gì: cửa sổ
/// ẩn có thể không bao giờ nhận `RedrawRequested` nữa (xem `dispatch_start`), chờ lần sau là ẩn mãi.
fn reveal_after(shown: &mut bool, attempt: Option<FrameAttemptOutcome>, exit: bool) -> Reveal {
    let Some(attempt) = attempt else {
        return Reveal::Keep;
    };
    if *shown || exit {
        return Reveal::Keep;
    }
    *shown = true;
    if attempt == FrameAttemptOutcome::SkippedHidden {
        Reveal::ShowAndRedraw
    } else {
        Reveal::Show
    }
}

/// Chuỗi sự kiện đầu tiên khi vừa có cửa sổ (còn ẩn): `Resized`, `wake` đang chờ (`drain`), rồi khung đầu. Khung
/// đầu phát THẲNG, không qua `request_redraw`: trên Windows winit phát `RedrawRequested` từ `WM_PAINT`, mà hệ
/// điều hành không gửi `WM_PAINT` cho cửa sổ ẩn. App thoát ở bước nào thì các bước sau không phát.
fn dispatch_start<T>(
    target: &mut T,
    resized: PlatformEvent,
    dispatch: impl Fn(&mut T, PlatformEvent) -> bool,
    drain: impl FnOnce(&mut T),
) {
    dispatch_then(
        target,
        |target| dispatch(target, resized),
        |target| {
            drain(target);
            // App thoát ở `Woken` thì `dispatch` tự bỏ qua (`LoopState::has_exited`).
            dispatch(target, PlatformEvent::RedrawRequested);
        },
    );
}

/// Phát các sự kiện do engine sinh ra NGAY SAU một sự kiện, theo thứ tự cố định: phản hồi clipboard của
/// chính sự kiện đó, rồi `Frame` của khung vừa vẽ (nếu có), rồi `drag_release` (lần nhả nút chính khi app vừa bắt đầu
/// kéo cửa sổ). Mỗi sự kiện được phát đầy đủ (kể cả phản hồi
/// của riêng nó) trước sự kiện kế tiếp, nên các phản hồi clipboard luôn đến theo đúng thứ tự yêu cầu: phản
/// hồi của callback `RedrawRequested` đến trước `Frame`, phản hồi của callback `Frame` đến sau nó. Sự kiện
/// không mang mã yêu cầu, nên thứ tự này là thứ duy nhất phân biệt các phản hồi. `dispatch` trả `true` khi
/// ứng dụng đã thoát; khi đó dừng ngay, không phát gì thêm, và hàm trả `true`.
fn dispatch_follow_ups(
    clipboard_replies: Vec<PlatformEvent>,
    frame: Option<FrameOutcome>,
    drag_release: Option<PlatformEvent>,
    dispatch: impl FnMut(PlatformEvent) -> bool,
) -> bool {
    dispatch_in_order(
        clipboard_replies
            .into_iter()
            .chain(frame.map(PlatformEvent::Frame))
            .chain(drag_release),
        dispatch,
    )
}

/// Lần nhả nút chính tổng hợp, phát khi vừa bắt đầu kéo cửa sổ (xem `FrameState::run`).
fn drag_release(position: Point) -> PlatformEvent {
    PlatformEvent::PointerButton {
        button: PointerButton::Primary,
        state: ButtonState::Released,
        position,
    }
}

/// Phần cửa sổ ở cuối một lượt phát: chạy lệnh của app, hoặc dọn menu nếu app thoát. Trả `None` nếu app thoát, còn
/// không thì việc kéo cửa sổ có vừa bắt đầu hay không.
fn finish_turn<W: FrameWindow>(
    frame: &mut FrameState,
    menu: &MenuQueue<W>,
    window: &Arc<W>,
    command: Option<WindowCommand>,
    shown: bool,
    exit: bool,
) -> Option<bool> {
    if exit {
        // Menu chưa kịp mở thì thôi: đang thoát mà bật menu là giữ ứng dụng lại.
        menu.cancel();
        // Đang trong vòng lặp riêng của Windows (vd. hẹn giờ gọi `exit` lúc menu mở) thì winit chỉ thoát khi nó kết thúc.
        if shown {
            window.leave_modal();
        }
        return None;
    }
    Some(frame.command(&menu.window(window), command, shown))
}

/// Phía vòng lặp của một `user_event`. Tách khỏi winit để test chạy đúng `serve_message` mà cửa sổ dùng.
trait MessageHost {
    type Window: FrameWindow;
    fn menu(&self) -> &MenuQueue<Self::Window>;
    /// Xử lý bộ vẽ đang mở và yêu cầu từ `Proxy`.
    fn take_requests(&mut self);
    /// Ứng dụng đang thoát.
    fn leaving(&self) -> bool;
    /// Phát các hẹn đến hạn, rồi phần việc theo giờ của engine.
    fn serve_deadlines(&mut self);
    /// Đặt chuông theo hẹn gần nhất.
    fn set_alarm(&mut self);
}

/// Một `user_event`. Trong vòng lặp riêng của Windows (menu, kéo cửa sổ) không có `new_events`: lời đánh thức của chuông xử
/// lý hẹn đến hạn ở đây. Lúc khác thì `new_events` vừa chạy, thường không còn gì đến hạn.
fn serve_message(host: &mut impl MessageHost) {
    host.menu().drop_stale();
    host.take_requests();
    if !host.leaving() {
        host.serve_deadlines();
    }
    host.set_alarm();
}

/// Cỡ vùng client của `window` (dp), để dò dải mép dưới con trỏ (không có khi thu nhỏ). Cỡ để vẽ hoặc báo ứng dụng thì
/// dùng `FrameState::physical_size`.
fn client_size(window: &Window) -> Size {
    physical_to_logical(window.inner_size(), window.scale_factor())
}

/// Ghi nhận `WindowEvent::Resized(reported)`: thu nhỏ hay không vào `loop_state`, phóng to hay không vào `frame`. Trả cỡ
/// vật lý phải dùng thay cho `reported`, và `MaximizedChanged` phải phát trước `Resized` (nếu có).
fn window_resized(
    frame: &mut FrameState,
    loop_state: &mut LoopState,
    window: &impl FrameWindow,
    reported: PhysicalSize<u32>,
    now: Instant,
) -> (PhysicalSize<u32>, Option<PlatformEvent>) {
    let (physical, maximized) = frame.resized(window, reported);
    loop_state.set_minimized(!has_area(physical), now);
    loop_state.set_window_size((physical.width, physical.height));
    (physical, maximized)
}

/// Đổi kích thước vật lý sang dp.
fn physical_to_logical(physical: PhysicalSize<u32>, scale_factor: f64) -> Size {
    Size::new(
        (f64::from(physical.width) / scale_factor) as f32,
        (f64::from(physical.height) / scale_factor) as f32,
    )
}

/// Thông điệp của `run` trên Android.
const ANDROID_NEEDS_APP: &str =
    "platform::run cannot start on Android: call platform::android::run with the AndroidApp";

/// Vì sao `run` không mở được cửa sổ trên đích này, nếu không mở được. Nhận `bool` để test được trên máy host.
fn run_refusal(web: bool, android: bool) -> Option<&'static str> {
    if web {
        Some(crate::error::WEB_UNSUPPORTED)
    } else {
        android.then_some(ANDROID_NEEDS_APP)
    }
}

/// Mở cửa sổ và chạy vòng lặp tới khi `App` gọi `exit` hoặc cửa sổ đóng.
///
/// Trên `wasm32` trả `Error::EventLoop` ngay: trình duyệt không cho chặn luồng (ADR 0018 QĐ-12). Trang web dùng
/// `run_on_canvas` (chỉ có trên `wasm32`). Trên Android cũng trả `Error::EventLoop` ngay: vòng lặp ở đó cần
/// `AndroidApp`, dùng `platform::android::run`.
///
/// Trả `Error::Unsupported` nếu `config.msaa` là `Msaa::X4` mà adapter không vẽ được 4 mẫu ở định dạng của bề mặt cửa sổ
/// (xem [`WindowConfig::with_msaa`]). GPU lỗi lúc tạo bộ vẽ: `Error::Budget` nếu hết bộ nhớ GPU, `Error::DeviceLost` nếu
/// mất thiết bị, còn lại `Error::Device`.
///
/// Trả `Error::InvalidSize` ngay nếu `config.min_size` có cạnh âm hoặc không hữu hạn, hoặc `config.icon` không vuông hay có cạnh
/// ngoài khoảng 16 đến 256 pixel. Trả `Error::Window` ngay nếu `config.app_id` sai quy tắc (xem [`WindowConfig::with_app_id`]).
pub fn run(config: WindowConfig, app: impl App) -> Result<(), Error> {
    // `cfg!` (không phải `#[cfg]`): phần dưới vẫn được biên dịch trên wasm32 và Android nên không sinh cảnh báo mã
    // chết. Trên Android, `EventLoop::new()` của winit panic khi thiếu `AndroidApp`.
    if let Some(why) = run_refusal(cfg!(target_arch = "wasm32"), cfg!(target_os = "android")) {
        return Err(Error::EventLoop(why.into()));
    }
    run_on(EventLoop::builder(), config, app)
}

/// Phần chung của `run` và `android::run`: dựng vòng lặp winit từ `builder` rồi chạy `app` trên đó.
fn run_on(
    #[cfg_attr(not(windows), allow(unused_mut))] mut builder: EventLoopBuilder<()>,
    config: WindowConfig,
    app: impl App,
) -> Result<(), Error> {
    config.check()?;
    let menu = MenuQueue::default();
    // Menu hệ thống của Windows phải mở ngoài handler sự kiện, nếu không hẹn giờ đứng (issue #297).
    #[cfg(windows)]
    menu.hook(&mut builder);
    let event_loop = builder
        .build()
        .map_err(|e| Error::EventLoop(e.to_string()))?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let text = TextSystem::new()?;
    let mut runner = Runner::new(&event_loop, Window::default_attributes(), config, app, text)?;
    // Hàng chờ đã gắn móc ở trên thay cho hàng chờ chưa nối của `Runner::new`.
    if cfg!(windows) {
        menu.connect(Box::new(WinitWaker(Mutex::new(event_loop.create_proxy()))));
    }
    runner.menu = menu;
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

/// Cho `Opening`: việc bất đồng bộ có tiến triển thì vòng lặp nhận một `user_event`. Vòng lặp đã đóng thì bỏ qua.
impl std::task::Wake for WinitWaker {
    fn wake(self: Arc<Self>) {
        Waker::wake(&*self);
    }
}

/// Bộ vẽ đang được tạo bất đồng bộ.
type OpeningRenderer = Opening<Result<Renderer, CreateError>>;

/// Đóng ứng dụng chờ luồng thả GPU tối đa chừng này (issue #311). Số tạm, chưa đo trên driver thật.
const CLOSE_LIMIT: Duration = Duration::from_secs(5);

#[cfg(test)]
thread_local! {
    /// Móc test: thay `CLOSE_LIMIT` trên luồng này.
    static TEST_CLOSE_LIMIT: std::cell::Cell<Option<Duration>> = const { std::cell::Cell::new(None) };
}

fn close_limit() -> Duration {
    #[cfg(test)]
    if let Some(limit) = TEST_CLOSE_LIMIT.get() {
        return limit;
    }
    CLOSE_LIMIT
}

struct Gfx {
    window: Arc<Window>,
    /// Bộ vẽ; tạm vắng từ lúc GPU mất tới lúc tạo lại được.
    gpu: GpuSlot<Renderer>,
}

/// Đóng ứng dụng mà không để driver treo giữ cửa sổ (issue #311). Nằm ở `Drop` để mọi lối ra khỏi `run_on` đi qua đây, kể cả
/// panic của ứng dụng, và để giữ thứ tự huỷ của [`Runner`]: ứng dụng trước, GPU sau, cửa sổ cuối cùng.
impl Drop for Gfx {
    fn drop(&mut self) {
        let window = &self.window;
        // winit panic nếu đã mất kết nối tới máy chủ X; panic ở đây sẽ thay kết quả của `run`, hoặc abort nếu đang có panic khác.
        let hide = || drop(catch_unwind(AssertUnwindSafe(|| window.set_visible(false))));
        let closed = self.gpu.close(SystemClock.now(), close_limit(), hide);
        // Lần thả đã quá hạn từ trước (`RELEASE_LIMIT`) cũng còn có thể đang giữ khoá GPU.
        abandon_release();
        let why = match closed {
            Poll::Ready(Ok(())) => return,
            Poll::Ready(Err(why)) => why,
            Poll::Pending => "the driver is not responding".into(),
        };
        // Không `eprintln!`: nó panic khi stderr đã đóng.
        let _ = writeln!(
            std::io::stderr(),
            "macon-engine: closing without releasing the GPU: {why}"
        );
    }
}

struct Runner<A: App> {
    config: WindowConfig,
    /// Thuộc tính gốc của cửa sổ, trước khi áp `config` (web: canvas của trang).
    attributes: WindowAttributes,
    app: A,
    text: TextSystem,
    /// Sổ cái bộ nhớ của vòng lặp; `Context` mượn nó, cache của engine đăng ký vào nó.
    memory: MemoryLedger,
    pointer: Point,
    modifiers: Modifiers,
    text_dedup: TextDedup,
    held_keys: input::HeldKeys,
    /// Trạng thái IME đã áp lên cửa sổ (khởi đầu `DEFAULT_IME_ALLOWED`).
    ime_allowed: bool,
    /// Theo `WindowEvent::Focused` cuối cùng (khởi đầu `DEFAULT_FOCUSED`); cổng ghi/đọc clipboard.
    focused: bool,
    /// Clipboard của hệ điều hành; giữ suốt vòng đời cửa sổ.
    clipboard: clipboard::SystemClipboard,
    loop_state: LoopState,
    /// Kéo, phóng to và nút đang giữ của cửa sổ.
    frame: FrameState,
    /// Ngón đang đóng vai con trỏ (Windows, di động và web, xem `TOUCH_IS_POINTER`).
    touch: TouchPointer,
    /// Tệp đang kéo từ hệ thống vào cửa sổ.
    files: FileDrop,
    /// Vùng an toàn (chỉ di động khác 0) và giá trị đã báo ứng dụng.
    safe_area: SafeArea,
    /// Theme của hệ thống, cũng là giá trị ứng dụng đã biết; `None` là không biết.
    system_theme: Option<SystemTheme>,
    timers: Timers,
    /// Giữ hẹn giờ chạy khi Windows chạy vòng lặp riêng (người dùng giữ thanh tiêu đề, kéo mép cửa sổ).
    alarm: Alarm,
    /// Menu hệ thống đang chờ mở; chưa nối waker (web) thì mở ngay.
    menu: MenuQueue<Window>,
    proxy: Proxy,
    /// Tiêu đề đã áp lên cửa sổ gần nhất (ban đầu là `config.title`); chỉ gọi hệ điều hành khi đổi.
    last_title: Option<String>,
    /// Id khung và `FrameStats` của cửa sổ (ADR 0017 QĐ-14.1).
    profiler: FrameProfiler,
    state: Option<Gfx>,
    /// Cửa sổ đang chờ bộ vẽ được tạo bất đồng bộ (chỉ web; native tạo xong ngay). `state` là `None`: bộ vẽ đầu tiên; có
    /// `state`: bộ vẽ thay cái đã mất GPU.
    opening: Option<(Arc<Window>, OpeningRenderer)>,
    /// Đánh thức vòng lặp để hỏi lại `opening`.
    task_waker: std::task::Waker,
    /// Cửa sổ đã được hiện chưa (tạo ẩn; xem `reveal_after`).
    shown: bool,
    error: Option<Error>,
    /// Canvas của trang: còn để báo lỗi khi winit không tạo được cửa sổ trên nó.
    #[cfg(target_arch = "wasm32")]
    canvas: Option<wgpu::web_sys::HtmlCanvasElement>,
    /// Chỗ con trỏ mà sự kiện cuộn của trình duyệt mang theo (winit không chuyển nó).
    #[cfg(target_arch = "wasm32")]
    wheel: Option<web::WheelPosition>,
    /// Canvas có thể đã bị gỡ khỏi trang mà trang không báo.
    #[cfg(target_arch = "wasm32")]
    detach: page::DetachWatch,
    /// CUỐI CÙNG: báo trang ứng dụng đã dừng khi mọi trường trên, kể cả `app` và GPU, đã bị thả xong.
    #[cfg(target_arch = "wasm32")]
    _ended: Option<web::Ended>,
}

impl<A: App> Runner<A> {
    /// Trạng thái ban đầu của vòng lặp, chưa có cửa sổ (nó được tạo ở `resumed`).
    fn new(
        event_loop: &EventLoop<()>,
        attributes: WindowAttributes,
        config: WindowConfig,
        app: A,
        mut text: TextSystem,
    ) -> Result<Self, Error> {
        // Sổ cái bộ nhớ của vòng lặp (ADR 0017 QĐ-12): cache chữ đăng ký ngay, pool viewport khi có bộ vẽ.
        let memory = MemoryLedger::new();
        text.attach_memory(&memory)
            .map_err(|e| Error::Budget(e.to_string()))?;
        let waker = || WinitWaker(Mutex::new(event_loop.create_proxy()));
        Ok(Self {
            last_title: Some(config.title.clone()),
            frame: FrameState::new(config.frame, config.resizable),
            touch: TouchPointer::new(config.pinch),
            files: FileDrop::default(),
            safe_area: SafeArea::default(),
            system_theme: None,
            config,
            attributes,
            app,
            text,
            memory,
            pointer: Point::default(),
            modifiers: Modifiers::default(),
            text_dedup: TextDedup::default(),
            held_keys: input::HeldKeys::for_platform(),
            ime_allowed: DEFAULT_IME_ALLOWED,
            focused: DEFAULT_FOCUSED,
            clipboard: clipboard::SystemClipboard::default(),
            loop_state: LoopState::default(),
            timers: Timers::default(),
            // Chỉ Windows có vòng lặp riêng làm `ControlFlow::WaitUntil` đứng (issue #230).
            alarm: Alarm::new(cfg!(windows).then(|| Box::new(waker()) as _)),
            menu: MenuQueue::default(),
            proxy: Proxy::new(waker()),
            profiler: FrameProfiler::default(),
            state: None,
            opening: None,
            task_waker: Arc::new(waker()).into(),
            shown: false,
            error: None,
            #[cfg(target_arch = "wasm32")]
            canvas: None,
            #[cfg(target_arch = "wasm32")]
            wheel: None,
            #[cfg(target_arch = "wasm32")]
            detach: page::DetachWatch::default(),
            #[cfg(target_arch = "wasm32")]
            _ended: None,
        })
    }

    fn create_window(&self, event_loop: &ActiveEventLoop) -> Result<Arc<Window>, Error> {
        // Tạo ẩn: hiện ngay thì người dùng thấy khung trắng suốt lúc khởi tạo GPU (issue #252). Khởi tạo lỗi thì
        // cửa sổ bị huỷ và `run` trả lỗi, không có gì để hiện.
        let attributes = self
            .attributes
            .clone()
            .with_visible(false)
            .with_title(self.config.title.clone());
        let attributes = window_options::apply(attributes, &self.config)?;
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .map_err(|e| Error::Window(e.to_string()))?,
        );
        window.set_ime_allowed(DEFAULT_IME_ALLOWED);
        Ok(window)
    }

    /// Cửa sổ và bộ vẽ, chặn luồng tới khi GPU sẵn sàng (native).
    fn create(&self, event_loop: &ActiveEventLoop) -> Result<Gfx, Error> {
        let window = self.create_window(event_loop)?;
        let gpu = GpuSlot::new(self.create_renderer(&window, true).map_err(|e| e.error)?);
        Ok(Gfx { window, gpu })
    }

    /// Bộ vẽ mới cho `window`, chặn luồng (native); bộ vẽ cũ của nó phải đã bị thả. `accept_software`: chỉ còn card phần
    /// mềm cũng nhận.
    fn create_renderer(
        &self,
        window: &Arc<Window>,
        accept_software: bool,
    ) -> Result<Renderer, CreateError> {
        let size = self.frame.physical_size(&**window);
        self.attach(Renderer::new(
            window.clone(),
            (size.width, size.height),
            self.config.msaa,
            accept_software,
        )?)
    }

    /// Như `create_renderer` nhưng không chặn luồng (web, ADR 0018 QĐ-3): lần gọi đầu bắt đầu việc tạo, các lần sau hỏi lại
    /// chính việc đó. `Pending`: `task_waker` đánh thức vòng lặp khi có tiến triển. Quá `ANSWER_LIMIT` mà trình duyệt chưa
    /// trả lời thì việc tạo hỏng với `Error::Device`.
    fn poll_renderer(
        &mut self,
        window: &Arc<Window>,
        accept_software: bool,
    ) -> Poll<Result<Renderer, CreateError>> {
        let (window, mut opening) = self.opening.take().unwrap_or_else(|| {
            let size = self.frame.physical_size(&**window);
            let renderer = Renderer::open(
                window.clone(),
                (size.width, size.height),
                self.config.msaa,
                accept_software,
            );
            let opening = Opening::new(renderer, self.task_waker.clone(), SystemClock.now());
            (window.clone(), opening)
        });
        match opening.poll(SystemClock.now()) {
            Some(answer) => {
                let created = answer.unwrap_or_else(|_| {
                    let seconds = ANSWER_LIMIT.as_secs();
                    let message =
                        format!("the browser did not answer the GPU request within {seconds} s");
                    Err(Error::Device(message).into())
                });
                Poll::Ready(created.and_then(|renderer| self.attach(renderer)))
            }
            None => {
                self.opening = Some((window, opening));
                Poll::Pending
            }
        }
    }

    /// Nối bộ vẽ vừa tạo vào sổ bộ nhớ và vòng lặp; hỏng thì bỏ nó (`connected`).
    fn attach(&self, renderer: Renderer) -> Result<Renderer, CreateError> {
        connected(renderer, cfg!(target_arch = "wasm32"), |renderer| {
            self.connect(renderer)
        })
    }

    fn connect(&self, renderer: &mut Renderer) -> Result<(), CreateError> {
        renderer
            .attach_memory(&self.memory)
            .map_err(|e| Error::Budget(e.to_string()))?;
        if self.config.damage_rendering {
            renderer
                .enable_damage_rendering()
                .map_err(|e| Error::Budget(e.to_string()))?;
        }
        // Mất device lúc rảnh: đánh thức vòng lặp để `drain_proxy` báo ngay. Vòng lặp đã đóng thì `Proxy` bỏ qua.
        let proxy = self.proxy.clone();
        renderer.on_device_lost(move || proxy.device_lost());
        // Web không có hẹn bảo trì: callback GPU xong tự đánh thức vòng lặp. Nơi khác thì không, chỉ hẹn mới thức.
        if cfg!(target_arch = "wasm32") {
            let proxy = self.proxy.clone();
            renderer.on_gpu_done(move || proxy.gpu_done());
        }
        Ok(())
    }

    /// Bộ vẽ của cửa sổ; `None` khi chưa có cửa sổ hoặc GPU đang mất.
    fn renderer_mut(&mut self) -> Option<&mut Renderer> {
        self.state.as_mut()?.gpu.renderer_mut()
    }

    /// Lúc phải thức để bỏ cuộc với yêu cầu GPU chưa được trả lời. Đang treo thì không có: `serve_gpu` không hỏi lại, hẹn
    /// đã qua sẽ làm vòng lặp quay bận.
    fn opening_deadline(&self) -> Option<Instant> {
        let (_, opening) = self.opening.as_ref()?;
        (!self.loop_state.is_suspended()).then(|| opening.deadline())
    }

    /// Đếm lại hạn chờ GPU: thời gian trang bị treo không tính.
    fn restart_opening(&mut self, now: Instant) {
        if let Some((_, opening)) = &mut self.opening {
            opening.restart(now);
        }
    }

    /// Gắn vào canvas rồi xin GPU mà không chặn luồng (web, ADR 0018 QĐ-3). `App` chưa nhận gì tới khi có bộ vẽ.
    fn open(&mut self, event_loop: &ActiveEventLoop) {
        let window = match self.create_window(event_loop) {
            Ok(window) => window,
            Err(e) => {
                #[cfg(target_arch = "wasm32")]
                web::failed(self.canvas.as_ref(), &e);
                return self.start(event_loop, Err(e));
            }
        };
        #[cfg(target_arch = "wasm32")]
        web::opening(&window);
        self.finish_opening(event_loop, window);
    }

    /// Hỏi lại việc tạo bộ vẽ đầu tiên đang chờ (nếu có). Việc thay bộ vẽ đã mất GPU do `serve_gpu` hỏi.
    fn poll_opening(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_none()
            && let Some((window, _)) = &self.opening
        {
            let window = window.clone();
            self.finish_opening(event_loop, window);
        }
    }

    /// Đẩy việc tạo bộ vẽ đầu tiên đi tiếp; xong thì chạy `App`, trừ khi trang đã xin dừng trong lúc đợi.
    fn finish_opening(&mut self, event_loop: &ActiveEventLoop, window: Arc<Window>) {
        let Poll::Ready(renderer) = self.poll_renderer(&window, true) else {
            return;
        };
        let answer = renderer.map(GpuSlot::new).map_err(|e| e.error);
        match opened(self.proxy.stop_requested(), answer) {
            Opened::Run(gpu) => {
                #[cfg(target_arch = "wasm32")]
                web::opened(&window);
                self.start(event_loop, Ok(Gfx { window, gpu }));
            }
            Opened::Failed(error) => {
                #[cfg(target_arch = "wasm32")]
                web::failed(window.canvas().as_ref(), &error);
                self.start(event_loop, Err(error));
            }
            Opened::Stopped(gpu) => {
                // `Gfx::drop` đóng bộ vẽ.
                drop(gpu.map(|gpu| Gfx { window, gpu }));
                event_loop.exit();
            }
        }
    }

    /// Có cửa sổ và bộ vẽ: phát chuỗi sự kiện đầu tiên cho `App`. Không có: ghi lỗi và dừng vòng lặp.
    fn start(&mut self, event_loop: &ActiveEventLoop, created: Result<Gfx, Error>) {
        match created {
            Ok(gfx) => {
                let physical = self.frame.physical_size(&*gfx.window);
                let scale = gfx.window.scale_factor();
                let size = physical_to_logical(physical, scale);
                let scale_factor = scale as f32;
                self.system_theme = theme::read(&gfx.window);
                self.state = Some(gfx);
                // Sự kiện trước lúc này bị bỏ: canvas mất trong lúc chờ GPU chỉ thấy được ở đây.
                #[cfg(target_arch = "wasm32")]
                self.detach.resized(has_area(physical), SystemClock.now());
                self.read_safe_area(scale);
                // `wake` đến trước khi có cửa sổ được giữ lại; xử lý ngay sau `Resized`.
                dispatch_start(
                    self,
                    PlatformEvent::Resized { size, scale_factor },
                    |runner, event| runner.dispatch_event(event_loop, event),
                    |runner| runner.drain_proxy(event_loop),
                );
            }
            Err(e) => {
                self.error = Some(e);
                event_loop.exit();
            }
        }
    }

    /// Cho cache của engine (chữ, pool viewport) đuổi về dưới hạn mức hiện tại của sổ, đồng bộ.
    fn fit_engine_caches(&mut self) {
        self.text.fit_memory();
        if let Some(renderer) = self.renderer_mut() {
            renderer.fit_memory();
        }
    }

    /// Áp mức áp lực theo trạng thái hiển thị của cửa sổ lúc `now` (`Hidden` chỉ sau khi ẩn liên tục
    /// `HIDDEN_LONG`; bảng trạng thái ở `LoopState::sync_hidden`). Đổi mức thì cache của engine đuổi
    /// ngay, rồi app nhận `PlatformEvent::MemoryPressure` trong cùng lần xử lý. Trả về lúc vòng lặp
    /// phải thức để áp `Hidden` (`None` khi chưa có cửa sổ: chưa có cửa sổ thì không theo dõi ẩn/hiện).
    /// App đã thoát (`exit`, kể cả ngay trong `MemoryPressure` này) thì không phát gì và trả `None`:
    /// app gọi `exit` thì không nhận thêm sự kiện.
    fn update_pressure(&mut self, event_loop: &ActiveEventLoop, now: Instant) -> Option<Instant> {
        self.state.as_ref()?;
        if event_loop.exiting() {
            return None;
        }
        let sync = self.loop_state.sync_hidden(&mut self.memory, now);
        if let Some(level) = sync.changed {
            self.fit_engine_caches();
            if self.dispatch_event(event_loop, PlatformEvent::MemoryPressure(level)) {
                return None;
            }
        }
        sync.wake_at
    }

    /// Như `dispatch_event` nhưng bỏ kết quả thoát: CHỈ dùng khi sự kiện là việc cuối của callback winit
    /// (không còn gì để bỏ qua sau `exit`). Còn việc nối tiếp thì dùng `dispatch_event` và `dispatch_then`.
    fn dispatch(&mut self, event_loop: &ActiveEventLoop, event: PlatformEvent) {
        self.dispatch_event(event_loop, event);
    }

    /// Phát một sự kiện, áp lệnh của app, rồi phát các sự kiện theo sau (xem `dispatch_follow_ups`).
    /// Trả `true` nếu app đã yêu cầu thoát (khi đó không phát gì thêm, kể cả ở các callback sau).
    fn dispatch_event(&mut self, event_loop: &ActiveEventLoop, event: PlatformEvent) -> bool {
        let is_redraw_event = event == PlatformEvent::RedrawRequested;
        // Cache bị drop mà chưa hủy đăng ký: trả hạn mức trước khi app chạy.
        self.memory.sweep_orphans();
        let stats = self
            .state
            .as_ref()
            .map_or_else(ResourceStats::default, |gfx| gfx.gpu.stats());
        // Lần thử khung bắt đầu ở đầu dispatch `RedrawRequested`, TRƯỚC khi app được gọi (QĐ-14.1).
        let renderer = self.state.as_mut().and_then(|gfx| gfx.gpu.renderer_mut());
        let attempt = match renderer {
            Some(renderer) if is_redraw_event => {
                let level = self.profiler.level();
                let id = self
                    .profiler
                    .begin(Instant::now, TextCounters::read(Some(&self.text), level));
                renderer.begin_attempt(id, level);
                Some(id)
            }
            _ => None,
        };
        let mut ctx = Context::new(
            &mut self.text,
            &mut self.memory,
            &mut self.timers,
            &self.proxy,
            SystemClock.now(),
        );
        ctx.stats = stats;
        ctx.frame_stats = self.profiler.last();
        ctx.frame_attempt = attempt;
        ctx.safe_area = self.safe_area.current();
        ctx.system_theme = self.system_theme;
        ctx.resources = self.state.as_mut().map(|gfx| gfx.gpu.resources());
        // Ghi/đọc clipboard ngay sau `event`; kết quả đọc (nếu có) phát sau (xem `dispatch_follow_ups`).
        // App đã thoát từ trước: dừng, không vẽ (lần thử khung vừa mở, nếu có, bị bỏ).
        let Some((mut commands, clipboard_replies)) = deliver_to_app(
            &mut self.app,
            event,
            ctx,
            &mut self.clipboard,
            self.focused,
            &self.loop_state,
        ) else {
            return true;
        };
        let render = settle(is_redraw_event, &mut commands);
        self.loop_state.app_released(&commands);
        if let Some(profile) = commands.memory_profile.take()
            && profile != self.memory.memory_profile()
        {
            self.memory.set_memory_profile(profile);
        }
        // Hạn mức có thể vừa giảm trong callback (app đăng ký cache cùng loại, đổi trọng số, đổi hồ
        // sơ): cache của engine cắt về hạn mức mới ngay, trước khung kế tiếp. Không vượt thì gần như
        // không tốn gì.
        self.fit_engine_caches();
        if let Some(level) = commands.profile_level {
            self.profiler.set_level(level);
        }
        let Some(gfx) = self.state.as_mut() else {
            return false;
        };
        if let Some(budget) = commands.budget {
            gfx.gpu.set_budget(budget);
        }
        if let Some(icon) = commands.cursor
            && let Some(icon) = self.frame.app_cursor(icon)
        {
            gfx.window.set_cursor(icon);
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
        let window_command = commands.window.take();
        let physical = self.frame.physical_size(&*gfx.window);
        let mut needs_redraw = false;
        let mut frame_report = None;
        let mut attempt_outcome = FrameAttemptOutcome::NotDrawn;
        if render && let Some(renderer) = gfx.gpu.renderer_mut() {
            let (frame, outcome) = renderer.render(
                commands.clear.unwrap_or(Color::BLACK),
                &commands.list.unwrap_or_default(),
                &mut self.text,
                gfx.window.scale_factor() as f32,
                (physical.width, physical.height),
            );
            attempt_outcome = outcome;
            // Atlas glyph vừa xoá, hoặc có path bị hoãn mà van còn cho xin khung (WP-PATH I-P11).
            needs_redraw = frame.wants_redraw() || renderer.wants_path_frame();
            let told = self.loop_state.frame_refused(
                renderer.refused(),
                attempt_outcome,
                SystemClock.now(),
            );
            if told && frame.should_report() {
                frame_report = Some(frame);
            }
            // Đối chiếu cache chữ với sổ mỗi khung (phần dựng lười).
            self.text.reconcile_memory();
        }
        if attempt.is_some()
            && let Some(renderer) = gfx.gpu.renderer_mut()
        {
            let work = renderer.end_attempt();
            let level = self.profiler.attempt_level();
            let text = TextCounters::read(Some(&self.text), level);
            self.profiler
                .finish(attempt_outcome, work, text, Instant::now);
            self.loop_state.frame_attempted(attempt_outcome);
        }
        let renderer = gfx.gpu.renderer();
        // GPU đang mất: vòng liên tục ngừng, và lời xin khung bị bỏ (có GPU lại thì engine tự xin một khung).
        let has_gpu = renderer.is_some();
        self.loop_state
            .set_surface_stalled(renderer.is_none_or(Renderer::surface_stalled));
        let outcome = self.loop_state.apply(
            &Commands {
                clear: None,
                list: None,
                ..commands
            },
            has_area(physical),
            needs_redraw,
        );
        let reveal = reveal_after(
            &mut self.shown,
            attempt.map(|_| attempt_outcome),
            outcome.exit,
        );
        // Hiện TRƯỚC khi xin khung: yêu cầu vẽ lúc cửa sổ còn ẩn có thể bị mất trên Windows.
        if reveal != Reveal::Keep {
            gfx.window.set_visible(true);
        }
        if has_gpu && (outcome.request_redraw || reveal == Reveal::ShowAndRedraw) {
            gfx.window.request_redraw();
        }
        let Some(dragged) = finish_turn(
            &mut self.frame,
            &self.menu,
            &gfx.window,
            window_command,
            self.shown,
            outcome.exit,
        ) else {
            event_loop.exit();
            return true;
        };
        let release = dragged.then(|| drag_release(self.pointer));
        // Menu sắp mở: hẹn ứng dụng vừa đặt ở lần này phải có chuông.
        if self.menu.is_pending() {
            self.arm_alarm(event_loop.exiting());
        }
        let cancelled = self.touch.before_menu(self.menu.is_pending());
        // Báo kết quả khung SAU khi vòng lặp đã cập nhật trạng thái; `Frame` không tự vẽ (xem `settle`).
        dispatch_follow_ups(clipboard_replies, frame_report, release, |event| {
            self.dispatch_event(event_loop, event)
        }) || dispatch_in_order(cancelled, |event| self.dispatch_event(event_loop, event))
    }
}

impl<A: App> Runner<A> {
    /// Đặt hình con trỏ rồi giao sự kiện của `reaction` (luôn do CHUỘT gây ra, xem `TouchPointer::mouse_event`). Trả `true`
    /// nếu app đã thoát.
    fn react(&mut self, event_loop: &ActiveEventLoop, reaction: Reaction) -> bool {
        if let Some(cursor) = reaction.cursor
            && let Some(gfx) = self.state.as_ref()
        {
            gfx.window.set_cursor(cursor);
        }
        let event = self.touch.mouse_event(reaction.event);
        dispatch_in_order(event, |event| self.dispatch_event(event_loop, event))
    }

    /// Đọc lại vùng an toàn, trước mỗi `Resized` để `Context` trong đó đã có giá trị mới. Desktop và web không đọc gì.
    fn read_safe_area(&mut self, scale: f64) {
        let Some(gfx) = &self.state else {
            return;
        };
        let active = MOBILE && !self.loop_state.is_suspended();
        self.safe_area.refresh(active, || {
            let size = self.frame.physical_size(&*gfx.window);
            safe_area::read(&gfx.window, (size.width, size.height), scale)
        });
    }

    /// Đọc lại vùng an toàn và phát `SafeAreaChanged` nếu nó khác lần báo trước. winit không có sự kiện nào cho việc này, nhưng
    /// trên Android thay đổi đánh thức vòng lặp, nên hỏi ở cuối mỗi lượt là đủ.
    fn announce_safe_area(&mut self, event_loop: &ActiveEventLoop) {
        let Some(gfx) = &self.state else {
            return;
        };
        let scale = gfx.window.scale_factor();
        self.read_safe_area(scale);
        if !event_loop.exiting()
            && !self.loop_state.is_suspended()
            && let Some(event) = self.safe_area.take_change()
        {
            self.dispatch(event_loop, event);
        }
    }

    /// Xử lý yêu cầu từ `Proxy`. Chưa có cửa sổ thì giữ lại (không xoá) tới `resumed`.
    fn drain_proxy(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_none() {
            return;
        }
        let requests = self.proxy.take();
        if requests.redraw {
            self.request_frame();
        }
        if requests.gpu_done
            && !event_loop.exiting()
            && let Some(renderer) = self.renderer_mut()
        {
            renderer.drain_progress();
        }
        // Mất device mà chưa khung nào báo: phát đúng một `Frame`. App đang thoát thì không phát.
        if requests.device_lost
            && !event_loop.exiting()
            && let Some(renderer) = self.renderer_mut()
            && let Some(lost) = renderer.take_loss_report()
            && self.dispatch_event(event_loop, PlatformEvent::Frame(lost))
        {
            return;
        }
        if requests.woken {
            self.dispatch(event_loop, PlatformEvent::Woken);
        }
    }

    /// Bắn các hẹn đến hạn (`fire_due`): hẹn "báo" thành `Timer(id)`, hẹn redraw và khung bị từ chối gộp thành một khung.
    fn fire_due_timers(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_none() {
            return;
        }
        let now = SystemClock.now();
        // Trước khi phát: ứng dụng xin khung trong các sự kiện này thì không bị giữ nữa.
        let held = self.loop_state.take_held_redraw(now);
        // Một hẹn làm app thoát thì các hẹn cùng đến hạn còn lại không được phát, và không xin khung.
        let redraw = fire_due(
            self,
            |runner| &mut runner.timers,
            now,
            |runner, event| runner.dispatch_event(event_loop, event),
        );
        if redraw.is_some_and(|redraw| redraw || held) {
            self.request_frame();
        }
    }

    /// Lúc phải thức để trả byte target mà GPU đã xong (`maintenance`).
    fn maintenance_deadline(&mut self, exiting: bool) -> Option<Instant> {
        maintenance::deadline(self.renderer_mut(), exiting, SystemClock.now())
    }

    /// Chạy hẹn bảo trì nếu đã tới; ứng dụng không nhận sự kiện nào.
    fn maintain(&mut self, exiting: bool) {
        maintenance::serve(self.renderer_mut(), exiting, SystemClock.now());
    }

    /// Đặt chuông theo hẹn gần nhất hiện tại (hẹn giờ của app, mốc "ẩn lâu", bảo trì).
    fn arm_alarm(&mut self, exiting: bool) {
        let timer = earliest(self.timers.next_deadline(), self.next_gpu_attempt());
        let timer = earliest(timer, self.maintenance_deadline(exiting));
        let next = self
            .loop_state
            .alarm_deadline(timer, self.memory.memory_pressure());
        self.alarm.set(next);
    }

    /// Lúc phải thức để thử tạo lại GPU đã mất; đang treo thì không có.
    fn next_gpu_attempt(&self) -> Option<Instant> {
        self.state.as_ref()?.gpu.next_attempt()
    }

    /// Cửa sổ vừa được focus hoặc hiện lại: GPU mất mà engine đã thôi thử thì thử thêm một lần.
    fn nudge_gpu(&mut self) {
        if let Some(gfx) = self.state.as_mut() {
            gfx.gpu.nudge(SystemClock.now());
        }
    }

    /// Canvas đã rời trang mà trang không gọi `stop_on_canvas` thì tự xin dừng.
    #[cfg(target_arch = "wasm32")]
    fn watch_canvas(&mut self) {
        let in_page = || self.canvas.as_ref().is_some_and(|c| c.is_connected());
        if self.detach.check(SystemClock.now(), in_page) {
            // Vòng lặp đang chạy nên `Proxy` chưa đóng.
            let _ = self.proxy.stop();
        }
    }

    /// Thay bộ vẽ nếu GPU đã mất (`serve_gpu`). Gọi giữa hai sự kiện.
    fn serve_gpu(&mut self, event_loop: &ActiveEventLoop) {
        serve_gpu(&mut self.host(event_loop));
    }

    /// Vòng lặp này nhìn từ `gpu_slot`, `suspend` và `serve_message`.
    fn host<'r>(&'r mut self, event_loop: &'r ActiveEventLoop) -> WindowHost<'r, A> {
        WindowHost {
            runner: self,
            event_loop,
        }
    }

    /// Xin một khung ngoài lượt xử lý sự kiện (hẹn giờ, `Proxy`, GPU vừa có lại); cửa sổ đang ẩn thì giữ lại
    /// (`LoopState::admit_redraw`). GPU đang mất thì bỏ: có lại thì engine tự xin một khung.
    fn request_frame(&mut self) {
        let Some(gfx) = self.state.as_ref() else {
            return;
        };
        if gfx.gpu.renderer().is_none() {
            return;
        }
        let physical = gfx.window.inner_size();
        let drawable = physical.width > 0 && physical.height > 0;
        if self.loop_state.admit_redraw(true, drawable) {
            gfx.window.request_redraw();
        }
    }
}

/// Vòng lặp cửa sổ nhìn từ việc thay bộ vẽ, treo và chạy lại, và từ một `user_event`.
struct WindowHost<'r, A: App> {
    runner: &'r mut Runner<A>,
    event_loop: &'r ActiveEventLoop,
}

impl<A: App> GpuHost for WindowHost<'_, A> {
    type Renderer = Renderer;

    fn slot(&mut self) -> Option<&mut GpuSlot<Renderer>> {
        Some(&mut self.runner.state.as_mut()?.gpu)
    }

    fn now(&self) -> Instant {
        SystemClock.now()
    }

    fn exiting(&self) -> bool {
        self.event_loop.exiting()
    }

    fn create(&mut self, accept_software: bool) -> Poll<Result<Renderer, CreateError>> {
        let Some(gfx) = self.runner.state.as_ref() else {
            return Poll::Ready(Err(Error::Window("no window".into()).into()));
        };
        let window = gfx.window.clone();
        let created = if cfg!(target_arch = "wasm32") {
            self.runner.poll_renderer(&window, accept_software)
        } else {
            Poll::Ready(self.runner.create_renderer(&window, accept_software))
        };
        if matches!(created, Poll::Ready(Ok(_))) {
            self.runner.loop_state.surface_renewed();
        }
        created
    }

    fn dispatch(&mut self, event: PlatformEvent) -> bool {
        self.runner.dispatch_event(self.event_loop, event)
    }

    fn request_frame(&mut self) {
        self.runner.request_frame();
    }
}

impl<A: App> StopHost for WindowHost<'_, A> {
    fn stop_requested(&self) -> bool {
        self.runner.proxy.stop_requested()
    }

    fn opening(&self) -> bool {
        self.runner.opening.is_some()
    }

    fn running(&self) -> bool {
        self.runner.state.is_some()
    }

    fn ended(&self) -> bool {
        self.event_loop.exiting()
    }

    fn tell_app(&mut self) {
        self.runner.loop_state.leave();
        self.runner
            .dispatch(self.event_loop, PlatformEvent::CloseRequested);
    }

    fn leave(&mut self) {
        self.event_loop.exit();
    }
}

impl<A: App> SuspendHost for WindowHost<'_, A> {
    fn mark_suspended(&mut self, suspended: bool, now: Instant) -> bool {
        self.runner.state.is_some() && self.runner.loop_state.set_suspended(suspended, now)
    }

    fn cancel_touch(&mut self) -> Vec<PlatformEvent> {
        self.runner.touch.cancel()
    }

    fn restart_opening(&mut self, now: Instant) {
        self.runner.restart_opening(now);
    }

    fn measure(&mut self, now: Instant) -> Option<((u32, u32), PlatformEvent)> {
        let scale = self.runner.state.as_ref()?.window.scale_factor();
        self.runner.read_safe_area(scale);
        let window = &self.runner.state.as_ref()?.window;
        let physical = self.runner.frame.physical_size(&**window);
        self.runner
            .loop_state
            .set_minimized(!has_area(physical), now);
        let resized = PlatformEvent::Resized {
            size: physical_to_logical(physical, scale),
            scale_factor: scale as f32,
        };
        Some(((physical.width, physical.height), resized))
    }

    fn update_pressure(&mut self, now: Instant) {
        self.runner.update_pressure(self.event_loop, now);
    }

    fn arm_alarm(&mut self) {
        self.runner.arm_alarm(self.event_loop.exiting());
    }
}

impl<A: App> MessageHost for WindowHost<'_, A> {
    type Window = Window;

    fn menu(&self) -> &MenuQueue<Window> {
        &self.runner.menu
    }

    fn take_requests(&mut self) {
        self.runner.poll_opening(self.event_loop);
        if !serve_stop(self) {
            self.runner.drain_proxy(self.event_loop);
        }
    }

    fn leaving(&self) -> bool {
        self.event_loop.exiting()
    }

    fn serve_deadlines(&mut self) {
        self.runner.fire_due_timers(self.event_loop);
        self.runner.maintain(self.event_loop.exiting());
        self.runner
            .update_pressure(self.event_loop, SystemClock.now());
        self.runner.serve_gpu(self.event_loop);
    }

    fn set_alarm(&mut self) {
        self.runner.arm_alarm(self.event_loop.exiting());
    }
}

/// Mốc sớm hơn trong hai mốc, bỏ qua mốc không có.
fn earliest(a: Option<Instant>, b: Option<Instant>) -> Option<Instant> {
    a.into_iter().chain(b).min()
}

/// Điều khiển vòng lặp khi rảnh: ngủ tới hẹn kế tiếp, hoặc ngủ hẳn nếu không có hẹn.
fn control_flow(next_deadline: Option<Instant>) -> ControlFlow {
    next_deadline.map_or(ControlFlow::Wait, ControlFlow::WaitUntil)
}

impl<A: App> ApplicationHandler for Runner<A> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            suspend::resume(&mut self.host(event_loop));
            return;
        }
        // Web: đang chờ bộ vẽ đầu tiên, `user_event` đi tiếp.
        if self.opening.is_some() {
            self.restart_opening(SystemClock.now());
            return;
        }
        if cfg!(target_arch = "wasm32") {
            self.open(event_loop);
        } else {
            let created = self.create(event_loop);
            self.start(event_loop, created);
        }
    }

    /// Chỉ di động (và web) phát sự kiện này; desktop thì không bao giờ.
    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        suspend::suspend(&mut self.host(event_loop), SUSPEND_DROPS_SURFACE);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, _event: ()) {
        serve_message(&mut self.host(event_loop));
    }

    fn new_events(&mut self, event_loop: &ActiveEventLoop, _cause: StartCause) {
        self.fire_due_timers(event_loop);
        self.maintain(event_loop.exiting());
        // Cửa sổ vừa ẩn đủ `HIDDEN_LONG` (vòng lặp thức dậy ở mốc `hidden_wakeup`): áp `Hidden`.
        self.update_pressure(event_loop, SystemClock.now());
        // Một thông điệp của lượt này có thể mở vòng lặp riêng của Windows (issue #230).
        self.arm_alarm(event_loop.exiting());
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // Bộ vẽ đầu tiên (web) quá hạn chờ thì không có `user_event` nào: hỏi lại ở lượt thức này.
        self.poll_opening(event_loop);
        #[cfg(target_arch = "wasm32")]
        self.watch_canvas();
        if let Some(event) = self.files.flush() {
            self.dispatch(event_loop, event);
        }
        // Trước lượt phát texture bên dưới: texture ứng dụng tạo khi nhận `GpuRestored` được báo ngay trong lượt này.
        serve_turn(&mut self.host(event_loop));
        // Trước mốc ngủ bên dưới: ứng dụng có thể hẹn giờ khi nhận `SafeAreaChanged`.
        self.announce_safe_area(event_loop);
        // Mốc "ẩn lâu" có thể đã qua GIỮA `new_events` và lúc này (app xử lý lâu): áp `Hidden` ngay
        // trước khi ngủ, không để "quá hạn mà chưa áp" đi kèm "không có lịch thức". Đọc hẹn giờ SAU
        // bước này vì app có thể hẹn giờ khi nhận `MemoryPressure`.
        let hidden = self.update_pressure(event_loop, SystemClock.now());
        // SAU `MemoryPressure`: ứng dụng có thể tạo texture khi nhận nó. Báo cáo sinh trong lượt này chờ lượt sau, nên vòng
        // lặp thức lại ngay thay vì phát tiếp ở đây: sự kiện của hệ điều hành không bị chặn (E4, G-5).
        let again = !event_loop.exiting()
            && texture_turn(
                self,
                |runner| Some(runner.renderer_mut()?.texture_turns()),
                |runner, event| runner.dispatch_event(event_loop, event),
            );
        let next = earliest(self.timers.next_deadline(), hidden);
        let next = earliest(next, self.next_gpu_attempt());
        let next = earliest(next, self.opening_deadline());
        #[cfg(target_arch = "wasm32")]
        let next = earliest(next, self.detach.deadline());
        let next = earliest(next, self.loop_state.held_until());
        let next = earliest(next, self.maintenance_deadline(event_loop.exiting()));
        event_loop.set_control_flow(control_flow(if again {
            Some(SystemClock.now())
        } else {
            next
        }));
        // Từ đây winit tự ngủ tới hẹn; `new_events` đặt lại chuông trước khi có thông điệp nào được chuyển.
        self.alarm.set(None);
    }

    /// Web: `run_on_canvas` đã trả về từ lâu, nên `Proxy` được đóng ở đây, trước khi winit thả `self`: huỷ device làm callback
    /// "mất device" chạy, và `App::drop` có thể gọi vào trang. Native đóng nó ở `run_on`.
    #[cfg(target_arch = "wasm32")]
    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.proxy.close();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        // Trước mọi lối bỏ sự kiện: lần cuộn bị bỏ (vd. GPU chưa sẵn sàng) cũng phải lấy lượt của nó.
        #[cfg(target_arch = "wasm32")]
        let wheel = match (&event, &self.wheel) {
            (WindowEvent::MouseWheel { .. }, Some(wheel)) => wheel.next(),
            _ => page::Wheel::default(),
        };
        let files = self.files.window_event(&event);
        if dispatch_in_order(files, |event| self.dispatch_event(event_loop, event)) {
            return;
        }
        let Some(gfx) = self.state.as_mut() else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => self.dispatch(event_loop, PlatformEvent::CloseRequested),
            WindowEvent::Resized(reported) => {
                let now = SystemClock.now();
                let was_hidden = self.loop_state.is_hidden();
                let (physical, maximized) = window_resized(
                    &mut self.frame,
                    &mut self.loop_state,
                    &*gfx.window,
                    reported,
                    now,
                );
                #[cfg(target_arch = "wasm32")]
                self.detach.resized(has_area(physical), now);
                if let Some(renderer) = gfx.gpu.renderer_mut() {
                    renderer.resize(physical.width, physical.height);
                }
                let scale = gfx.window.scale_factor();
                let size = physical_to_logical(physical, scale);
                let scale_factor = scale as f32;
                if was_hidden && !self.loop_state.is_hidden() {
                    self.nudge_gpu();
                }
                self.read_safe_area(scale);
                self.update_pressure(event_loop, now);
                // `exit` ở `MemoryPressure` vừa phát thì không phát `Resized`; ở `MaximizedChanged` cũng vậy.
                if !event_loop.exiting() {
                    let resized = PlatformEvent::Resized { size, scale_factor };
                    let events = maximized.into_iter().chain([resized]);
                    dispatch_in_order(events, |event| self.dispatch_event(event_loop, event));
                }
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                let physical = self.frame.physical_size(&*gfx.window);
                let size = physical_to_logical(physical, scale_factor);
                self.read_safe_area(scale_factor);
                self.dispatch(
                    event_loop,
                    PlatformEvent::Resized {
                        size,
                        scale_factor: scale_factor as f32,
                    },
                );
            }
            // Không có bề mặt để vẽ; `suspend::resume` luôn xin một khung.
            WindowEvent::RedrawRequested if self.loop_state.is_suspended() => {}
            WindowEvent::RedrawRequested => {
                // GPU đang mất thì không có khung nào để vẽ.
                let redraw = gfx.gpu.renderer().map(|_| PlatformEvent::RedrawRequested);
                let events = self
                    .frame
                    .before_redraw(&*gfx.window)
                    .into_iter()
                    .chain(redraw);
                dispatch_in_order(events, |event| self.dispatch_event(event_loop, event));
            }
            WindowEvent::Occluded(occluded) => {
                let now = SystemClock.now();
                let was_hidden = self.loop_state.is_hidden();
                let resume = self.loop_state.set_occluded(occluded, now);
                if let Some(renderer) = gfx.gpu.renderer()
                    && (resume || (!occluded && renderer.has_deferred_paths()))
                {
                    gfx.window.request_redraw();
                }
                if was_hidden && !self.loop_state.is_hidden() {
                    self.nudge_gpu();
                }
                self.update_pressure(event_loop, now);
            }
            WindowEvent::CursorMoved { position, .. } => {
                if self.frame.is_drag_echo(position) {
                    return;
                }
                self.pointer = input::physical_to_dp(position, gfx.window.scale_factor());
                let reaction = self
                    .frame
                    .pointer_moved(self.pointer, || client_size(&gfx.window));
                self.react(event_loop, reaction);
            }
            WindowEvent::CursorLeft { .. } => {
                let reaction = self.frame.pointer_left();
                self.react(event_loop, reaction);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let (button, state) = (input::map_button(button), input::map_state(state));
                let position = self.pointer;
                let size = || client_size(&gfx.window);
                let (reaction, deliver) =
                    self.frame
                        .button(&*gfx.window, button, state, position, size);
                if !self.react(event_loop, reaction) && deliver {
                    let event = PlatformEvent::PointerButton {
                        button,
                        state,
                        position,
                    };
                    self.dispatch(event_loop, event);
                }
            }
            WindowEvent::Touch(touch) if TOUCH_IS_POINTER => {
                let scale = gfx.window.scale_factor();
                // Không đụng `self.pointer`: đó là chỗ của con trỏ chuột. Trên Windows chuột không nhúc nhích khi chạm, và
                // winit không báo lại vị trí của nó, nên bấm chuột ngay sau khi chạm sẽ rơi vào chỗ vừa chạm.
                let events = self
                    .touch
                    .touched(touch.phase, touch.id, touch.location, scale);
                dispatch_in_order(events, |event| self.dispatch_event(event_loop, event));
            }
            WindowEvent::MouseWheel { .. } if self.frame.is_on_edge() => {}
            WindowEvent::MouseWheel { delta, .. } => {
                let delta = input::map_scroll(delta, gfx.window.scale_factor());
                #[cfg(target_arch = "wasm32")]
                {
                    self.pointer = page::wheel_position(self.pointer, wheel.at);
                    if wheel.ctrl
                        && let Some(events) = self.touch.ctrl_wheel(delta, self.pointer)
                    {
                        dispatch_in_order(events, |event| self.dispatch_event(event_loop, event));
                        return;
                    }
                }
                let event = PlatformEvent::Scroll {
                    delta,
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
                // Cập nhật trước khi phát: lệnh clipboard trong chính `FocusChanged` thấy trạng thái mới.
                self.focused = focused;
                self.frame.focused(focused);
                // Chỉ lúc MẤT focus: trên Windows lần nhấn giả có thể tới trước `Focused(true)`.
                if !focused {
                    self.held_keys.clear();
                } else {
                    self.nudge_gpu();
                }
                let events = self.touch.focus_changed(focused, TOUCH_LOST_SILENTLY);
                dispatch_in_order(events, |event| self.dispatch_event(event_loop, event));
            }
            WindowEvent::ThemeChanged(theme) => {
                if let Some(event) = theme::changed(&mut self.system_theme, theme) {
                    self.dispatch(event_loop, event);
                }
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic,
                ..
            } => {
                let key_input = input::KeyInput {
                    state: event.state,
                    logical_key: &event.logical_key,
                    physical_key: event.physical_key,
                    text: event.text.as_deref(),
                    repeat: event.repeat,
                    is_synthetic,
                };
                // Trước `keyboard_events`: phím bị nuốt vẫn mở menu.
                let cancelled =
                    self.touch
                        .before_key(&key_input, self.modifiers, TOUCH_LOST_SILENTLY);
                if dispatch_in_order(cancelled, |event| self.dispatch_event(event_loop, event)) {
                    return;
                }
                let Some((key_event, text)) = input::keyboard_events(
                    key_input,
                    self.modifiers,
                    &mut self.text_dedup,
                    &mut self.held_keys,
                ) else {
                    return;
                };
                // `exit` ở `Key` (hoặc ở phản hồi `ClipboardText` của nó) thì không phát `TextInput`.
                let events = std::iter::once(key_event).chain(text);
                dispatch_in_order(events, |event| self.dispatch_event(event_loop, event));
            }
            WindowEvent::Ime(ime) => {
                if let Some(event) = ime_event(ime, &mut self.text_dedup, &mut self.held_keys) {
                    self.dispatch(event_loop, event);
                }
            }
            _ => {}
        }
        // Ứng dụng có thể vừa hẹn giờ, và trong vòng lặp riêng của Windows không có `about_to_wait` để thấy hẹn đó.
        self.arm_alarm(event_loop.exiting());
    }
}

/// Một `WindowEvent::Ime` sang sự kiện gửi ứng dụng (commit qua `TextDedup`, còn lại qua `map_ime`). Trong lúc
/// IME soạn chữ, winit trên X11 không báo lần nhả phím, nên soạn hay commit thì quên các phím giữ từ trước:
/// nếu không, lần nhấn kế tiếp của phím đó sẽ bị nuốt.
fn ime_event(ime: Ime, dedup: &mut TextDedup, held: &mut input::HeldKeys) -> Option<PlatformEvent> {
    if matches!(ime, Ime::Preedit(..) | Ime::Commit(_)) {
        held.clear();
    }
    match ime {
        Ime::Commit(text) => ime_commit_event(dedup, text),
        ime => map_ime(ime),
    }
}

/// `Ime::Commit(text)` sang `TextInput` độc lập (không `Key` nào báo trước nó), qua `TextDedup`:
/// `None` nếu đúng chuỗi đó vừa tới từ `KeyEvent.text` (khi đó nó đã tới dưới dạng chữ của phím).
fn ime_commit_event(dedup: &mut TextDedup, text: String) -> Option<PlatformEvent> {
    dedup.accept_ime(text).map(PlatformEvent::TextInput)
}

/// Đổi sự kiện IME của winit sang `PlatformEvent`. `Commit` trả `None`: nó đi qua `TextDedup`
/// để không trùng với `KeyEvent.text` (xem `ime_commit_event`).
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
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Duration;

    use super::window_frame::tests::{FakeWindow, ICONIC, windows_custom};
    use super::*;
    use crate::display_list::DisplayList;
    use crate::geometry::EdgeInsets;
    use crate::memory::MemoryPressure;
    use crate::resource::ResourceBudget;
    use crate::runtime::frame::FrameOutcome;
    use crate::runtime::loop_state::{HiddenSync, Outcome};
    use crate::runtime::resources::tests::CpuTextures;
    use crate::runtime::scheduler::{TimerId, TimerKind};

    /// `run` từ chối web (chưa hỗ trợ) và Android (vòng lặp cần `AndroidApp`, đi qua `platform::android::run`).
    #[test]
    fn run_refuses_the_targets_it_cannot_start_on() {
        assert_eq!(run_refusal(false, false), None);
        assert_eq!(
            run_refusal(true, false),
            Some(crate::error::WEB_UNSUPPORTED)
        );
        assert_eq!(run_refusal(false, true), Some(ANDROID_NEEDS_APP));
    }

    /// Khoá lời hứa "desktop không đổi": công tắc của đường di động phải tắt ngoài Android và iOS. Riêng chạm thành con trỏ
    /// cũng bật trên Windows (issue #242).
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[test]
    fn the_desktop_keeps_the_mobile_switches_off() {
        // So cả mảng để thông báo lỗi chỉ ra công tắc nào bật (và tránh lint `assertions_on_constants`).
        assert_eq!(
            [TOUCH_IS_POINTER, MOBILE, SUSPEND_DROPS_SURFACE],
            [cfg!(windows), false, false]
        );
    }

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
            Ime::Commit(text) => ime_commit_event(&mut dedup, text),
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
        assert_eq!(committed, Some(PlatformEvent::TextInput("ấ".into())));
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
        let mut memory = MemoryLedger::new();
        let mut timers = Timers::default();
        let proxy = Proxy::new(NoWake);
        let mut ctx = Context::new(&mut text, &mut memory, &mut timers, &proxy, Instant::now());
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
        let mut memory = MemoryLedger::new();
        let mut timers = Timers::default();
        let proxy = Proxy::new(NoWake);
        let mut ctx = Context::new(&mut text, &mut memory, &mut timers, &proxy, Instant::now());
        ctx.set_title("đầu tiên");
        ctx.set_title(String::from("cuối\x1b[0m\ncùng"));
        assert_eq!(
            ctx.into_commands().title.as_deref(),
            Some("cuối[0mcùng"),
            "lần gọi cuối thắng và đã được lọc"
        );
        // Không gọi thì không có lệnh.
        let ctx = Context::new(&mut text, &mut memory, &mut timers, &proxy, Instant::now());
        assert_eq!(ctx.into_commands().title, None);
    }

    #[test]
    fn window_command_records_the_last_call_and_is_absent_by_default() {
        let mut text = TextSystem::deterministic();
        let mut memory = MemoryLedger::new();
        let mut timers = Timers::default();
        let proxy = Proxy::new(NoWake);
        let mut ctx = Context::new(&mut text, &mut memory, &mut timers, &proxy, Instant::now());
        assert_eq!(ctx.commands.window, None, "không gọi: không có lệnh");
        ctx.window_command(WindowCommand::Minimize);
        ctx.window_command(WindowCommand::show_menu(Point::new(3.0, 4.0)));
        assert_eq!(
            ctx.into_commands().window,
            Some(WindowCommand::ShowMenu {
                position: Point::new(3.0, 4.0)
            }),
            "lần cuối thắng"
        );
    }

    #[test]
    fn set_title_commands_apply_only_on_change() {
        use crate::runtime::title::apply_title;
        let mut text = TextSystem::deterministic();
        let mut memory = MemoryLedger::new();
        let mut timers = Timers::default();
        let proxy = Proxy::new(NoWake);
        let mut last = Some("Macon".to_string());
        let mut applied = Vec::new();
        for title in ["Macon", "Tiếng Việt", "Tiếng Việt", "Macon"] {
            let mut ctx = Context::new(&mut text, &mut memory, &mut timers, &proxy, Instant::now());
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
        let mut memory = MemoryLedger::new();
        let mut timers = Timers::default();
        let proxy = Proxy::new(NoWake);
        let ctx = Context::new(&mut text, &mut memory, &mut timers, &proxy, Instant::now());
        assert_eq!(
            ctx.into_commands().ime_allowed,
            None,
            "không gọi: không có lệnh"
        );

        let mut ctx = Context::new(&mut text, &mut memory, &mut timers, &proxy, Instant::now());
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

    // --- Clipboard qua vòng lặp mô phỏng: dùng đúng `deliver_to_app` và `dispatch_follow_ups` của cửa sổ. ---

    use crate::runtime::clipboard::ClipboardError;

    /// Clipboard giả có đếm số lần đọc.
    struct CountingClipboard {
        text: String,
        gets: usize,
    }

    impl ClipboardBackend for CountingClipboard {
        fn get_text(&mut self) -> Result<String, ClipboardError> {
            self.gets += 1;
            Ok(self.text.clone())
        }

        fn set_text(&mut self, text: String) -> Result<(), ClipboardError> {
            self.text = text;
            Ok(())
        }
    }

    /// Ứng dụng xin đọc clipboard ở các sự kiện thuộc `requests` (so theo tên biến thể); `exit_on` là các
    /// sự kiện mà nó gọi `exit`. Ghi lại mọi sự kiện đã nhận.
    struct ClipApp {
        requests: &'static [&'static str],
        /// Như `requests`, cho danh sách tệp.
        file_requests: &'static [&'static str],
        exit_on: &'static [&'static str],
        /// Trang gọi `stop_on_canvas` từ trong hàm mà app gọi ra ở các sự kiện này.
        stop_on: &'static [&'static str],
        /// Lệnh cửa sổ gửi ở sự kiện có tên tương ứng.
        window_commands: Vec<(&'static str, WindowCommand)>,
        seen: Vec<PlatformEvent>,
        /// `Context::safe_area_insets` ở từng sự kiện của `seen`.
        insets: Vec<EdgeInsets>,
    }

    impl ClipApp {
        fn new(requests: &'static [&'static str], exit_on: &'static [&'static str]) -> Self {
            Self {
                requests,
                file_requests: &[],
                exit_on,
                stop_on: &[],
                window_commands: Vec::new(),
                seen: Vec::new(),
                insets: Vec::new(),
            }
        }
    }

    fn kind(event: &PlatformEvent) -> &'static str {
        match event {
            PlatformEvent::RedrawRequested => "Redraw",
            PlatformEvent::Frame(_) => "Frame",
            PlatformEvent::ClipboardText(_) => "Clipboard",
            PlatformEvent::ClipboardFiles(_) => "Files",
            PlatformEvent::Key { .. } => "Key",
            PlatformEvent::PointerButton {
                button: PointerButton::Primary,
                state: ButtonState::Released,
                ..
            } => "Release",
            PlatformEvent::PointerButton { .. } => "Button",
            PlatformEvent::MaximizedChanged(_) => "Maximized",
            PlatformEvent::FocusChanged(_) => "Focus",
            PlatformEvent::TextInput(_) => "Text",
            PlatformEvent::Resized { .. } => "Resized",
            PlatformEvent::SafeAreaChanged { .. } => "SafeArea",
            PlatformEvent::Woken => "Woken",
            PlatformEvent::Timer(_) => "Timer",
            PlatformEvent::CloseRequested => "Close",
            _ => "Other",
        }
    }

    impl App for ClipApp {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            let name = kind(&event);
            if self.requests.contains(&name) {
                ctx.request_clipboard_text();
            }
            if self.file_requests.contains(&name) {
                ctx.request_clipboard_files();
            }
            if self.exit_on.contains(&name) {
                ctx.exit();
            }
            if self.stop_on.contains(&name) {
                ctx.proxy().stop().expect("vòng lặp đang chạy");
            }
            for &(on, command) in &self.window_commands {
                if on == name {
                    ctx.window_command(command);
                }
            }
            self.insets.push(ctx.safe_area_insets());
            self.seen.push(event);
        }
    }

    /// Vòng lặp mô phỏng cửa sổ cho clipboard: cùng `deliver_to_app`/`dispatch_follow_ups` với
    /// `Runner::dispatch`, chỉ thay GPU bằng kết quả khung đặt trước.
    struct ClipboardSim {
        app: ClipApp,
        text: TextSystem,
        memory: MemoryLedger,
        timers: Timers,
        proxy: Proxy,
        loop_state: LoopState,
        clipboard: CountingClipboard,
        /// Như `Runner::focused`: khởi đầu `DEFAULT_FOCUSED`.
        focused: bool,
        /// Kết quả khung mà "bộ vẽ" báo sau mỗi `RedrawRequested`.
        frame: Option<FrameOutcome>,
        window: Arc<FakeWindow>,
        /// Như `Runner::menu`; `posted` đếm lời đánh thức đang nằm trong hàng thông điệp.
        menu: MenuQueue<FakeWindow>,
        posted: Arc<AtomicU32>,
        /// Mốc chuông đặt lần cuối (`Runner::alarm`).
        alarm: Option<Instant>,
        frame_state: FrameState,
        /// Kết quả lần thử khung mà "bộ vẽ" báo cho mỗi `RedrawRequested`.
        attempt: FrameAttemptOutcome,
        /// Như `Runner::shown`.
        shown: bool,
        /// Các lần `reveal_after` đòi hiện cửa sổ, kèm số sự kiện app đã nhận lúc đó.
        reveals: Vec<(Reveal, usize)>,
        /// Như `Runner::safe_area`.
        safe_area: SafeArea,
        /// Như `Runner::opening` và `Runner::state` có hay không.
        opening: bool,
        running: bool,
        /// Vòng lặp đã được cho thoát.
        ended: bool,
    }

    impl StopHost for ClipboardSim {
        fn stop_requested(&self) -> bool {
            self.proxy.stop_requested()
        }

        fn opening(&self) -> bool {
            self.opening
        }

        fn running(&self) -> bool {
            self.running
        }

        fn ended(&self) -> bool {
            self.ended || self.loop_state.has_exited()
        }

        /// Như `WindowHost::tell_app`.
        fn tell_app(&mut self) {
            self.loop_state.leave();
            self.dispatch(PlatformEvent::CloseRequested);
        }

        fn leave(&mut self) {
            self.ended = true;
        }
    }

    struct Post(Arc<AtomicU32>);
    impl Waker for Post {
        fn wake(&self) -> bool {
            self.0.fetch_add(1, Ordering::SeqCst);
            true
        }
    }

    // `FakeWindow` ghi lời gọi bằng `RefCell`; `Arc` chỉ để giống `Arc<Window>` của đường cửa sổ.
    #[allow(clippy::arc_with_non_send_sync)]
    impl ClipboardSim {
        fn new(app: ClipApp, clipboard_text: &str) -> Self {
            let menu = MenuQueue::default();
            let posted = Arc::new(AtomicU32::new(0));
            menu.connect(Box::new(Post(Arc::clone(&posted))));
            Self {
                menu,
                posted,
                alarm: None,
                app,
                text: TextSystem::deterministic(),
                memory: MemoryLedger::new(),
                timers: Timers::default(),
                proxy: Proxy::new(NoWaker),
                loop_state: LoopState::default(),
                clipboard: CountingClipboard {
                    text: clipboard_text.into(),
                    gets: 0,
                },
                focused: DEFAULT_FOCUSED,
                frame: None,
                window: Arc::new(FakeWindow::default()),
                frame_state: FrameState::default(),
                attempt: FrameAttemptOutcome::Presented,
                shown: false,
                reveals: Vec::new(),
                safe_area: SafeArea::default(),
                opening: false,
                running: false,
                ended: false,
            }
        }

        /// Như `Runner::dispatch_event`. Trả `true` nếu app đã thoát.
        fn dispatch(&mut self, event: PlatformEvent) -> bool {
            let is_redraw = event == PlatformEvent::RedrawRequested;
            let mut ctx = Context::new(
                &mut self.text,
                &mut self.memory,
                &mut self.timers,
                &self.proxy,
                Instant::now(),
            );
            ctx.safe_area = self.safe_area.current();
            let Some((mut commands, reply)) = deliver_to_app(
                &mut self.app,
                event,
                ctx,
                &mut self.clipboard,
                self.focused,
                &self.loop_state,
            ) else {
                return true;
            };
            settle(is_redraw, &mut commands);
            let drawable = has_area(self.frame_state.physical_size(&*self.window));
            let exit = self.loop_state.apply(&commands, drawable, false).exit;
            let reveal = reveal_after(&mut self.shown, is_redraw.then_some(self.attempt), exit);
            if reveal != Reveal::Keep {
                self.reveals.push((reveal, self.app.seen.len()));
                self.window.calls.borrow_mut().push("show".into());
            }
            let Some(dragged) = finish_turn(
                &mut self.frame_state,
                &self.menu,
                &self.window,
                commands.window,
                self.shown,
                exit,
            ) else {
                return true;
            };
            let frame = if is_redraw { self.frame.clone() } else { None };
            let release = dragged.then(|| drag_release(Point::default()));
            // Tách mượn: `dispatch_follow_ups` gọi lại `self.dispatch`.
            dispatch_follow_ups(reply, frame, release, |event| self.dispatch(event))
        }

        /// Chuyển hết lời đánh thức đang chờ như winit trên Windows. `modal`: Windows đang chạy vòng lặp riêng, nên
        /// móc thông điệp không được gọi.
        fn deliver_posted(&mut self, modal: bool) {
            while self.posted.load(Ordering::SeqCst) > 0 {
                self.posted.fetch_sub(1, Ordering::SeqCst);
                if !modal {
                    self.menu.show_pending();
                }
                // Đúng hàm của `Runner::user_event`.
                serve_message(self);
            }
        }

        /// Một hẹn của app đến hạn và chuông reo.
        fn ring(&mut self) {
            self.timers
                .after(Instant::now(), Duration::ZERO, TimerKind::Notify)
                .unwrap();
            self.posted.fetch_add(1, Ordering::SeqCst);
        }

        /// Như nhánh `WindowEvent::MouseInput` với nút trái.
        fn left(&mut self, state: ButtonState) {
            let button = PointerButton::Primary;
            let position = Point::default();
            let size = || Size::new(100.0, 100.0);
            let (_, deliver) =
                self.frame_state
                    .button(&*self.window, button, state, position, size);
            if deliver {
                self.dispatch(PlatformEvent::PointerButton {
                    button,
                    state,
                    position,
                });
            }
        }

        /// Như nhánh `WindowEvent::Resized`, với cỡ mà cửa sổ giả đang báo.
        fn resized(&mut self) -> bool {
            let (physical, maximized) = window_resized(
                &mut self.frame_state,
                &mut self.loop_state,
                &*self.window,
                self.window.size.get(),
                Instant::now(),
            );
            let resized = PlatformEvent::Resized {
                size: physical_to_logical(physical, 1.0),
                scale_factor: 1.0,
            };
            dispatch_in_order(maximized.into_iter().chain([resized]), |event| {
                self.dispatch(event)
            })
        }

        /// Như nhánh `WindowEvent::KeyboardInput`: `Key` rồi `TextInput` (nếu phím sinh ra văn bản), dùng
        /// cùng `dispatch_in_order`. Trả `true` nếu app đã thoát.
        fn key_with_text(&mut self, key: PlatformEvent, text: &str) -> bool {
            let events = [key, PlatformEvent::TextInput(text.into())];
            dispatch_in_order(events, |event| self.dispatch(event))
        }

        /// Như `Runner::resumed` (sau khi có cửa sổ), bằng cùng `dispatch_start`: `Resized`, `wake` đang chờ, rồi
        /// khung đầu. Trả `true` nếu app đã thoát.
        fn resume(&mut self) -> bool {
            self.running = true;
            let resized = PlatformEvent::Resized {
                size: Size::new(100.0, 100.0),
                scale_factor: 1.0,
            };
            dispatch_start(self, resized, Self::dispatch, |sim| {
                if sim.proxy.take().woken {
                    sim.dispatch(PlatformEvent::Woken);
                }
            });
            self.loop_state.has_exited()
        }

        /// Như nhánh `WindowEvent::Focused`: ghi nhận focus TRƯỚC khi phát.
        fn focus(&mut self, focused: bool) {
            self.focused = focused;
            self.dispatch(PlatformEvent::FocusChanged(focused));
        }

        fn kinds(&self) -> Vec<&'static str> {
            self.app.seen.iter().map(kind).collect()
        }

        fn replies(&self) -> Vec<Result<String, ClipboardError>> {
            self.app
                .seen
                .iter()
                .filter_map(|event| match event {
                    PlatformEvent::ClipboardText(result) => Some(result.clone()),
                    _ => None,
                })
                .collect()
        }
    }

    impl MessageHost for ClipboardSim {
        type Window = FakeWindow;

        fn menu(&self) -> &MenuQueue<FakeWindow> {
            &self.menu
        }

        fn take_requests(&mut self) {
            if self.proxy.take().woken {
                self.dispatch(PlatformEvent::Woken);
            }
        }

        fn leaving(&self) -> bool {
            self.loop_state.has_exited()
        }

        fn serve_deadlines(&mut self) {
            fire_due(self, |sim| &mut sim.timers, Instant::now(), Self::dispatch);
        }

        fn set_alarm(&mut self) {
            self.alarm = self.timers.next_deadline();
        }
    }

    fn key_press() -> PlatformEvent {
        PlatformEvent::key(
            Key::Named(NamedKey::Insert),
            ButtonState::Pressed,
            false,
            Modifiers::default(),
        )
    }

    fn middle_release() -> PlatformEvent {
        PlatformEvent::PointerButton {
            button: PointerButton::Middle,
            state: ButtonState::Released,
            position: Point::default(),
        }
    }

    #[test]
    fn resized_already_sees_the_safe_area_that_is_announced_after_it() {
        let bars = EdgeInsets::new(0.0, 24.0, 0.0, 48.0);
        let mut sim = ClipboardSim::new(ClipApp::new(&[], &[]), "");
        // Như nhánh `WindowEvent::Resized`: đọc trước khi phát.
        sim.safe_area.refresh(true, || Some(bars));
        sim.resized();
        // Như `about_to_wait`, hai lượt liền nhau.
        for _ in 0..2 {
            sim.safe_area.refresh(true, || Some(bars));
            if let Some(event) = sim.safe_area.take_change() {
                sim.dispatch(event);
            }
        }
        assert_eq!(sim.kinds(), ["Resized", "SafeArea"]);
        assert_eq!(sim.app.insets, [bars, bars]);
    }

    #[test]
    fn clipboard_replies_follow_request_order_when_redraw_and_frame_both_ask() {
        // Cả callback `RedrawRequested` lẫn callback `Frame` xin đọc (cả hai là `NotAllowed`, sự kiện không
        // có mã yêu cầu): phản hồi của `RedrawRequested` phải đến TRƯỚC `Frame`, của `Frame` đến sau nó.
        let app = ClipApp::new(&["Redraw", "Frame"], &[]);
        let mut sim = ClipboardSim::new(app, "bí mật");
        sim.frame = Some(FrameOutcome::ResourceExhausted);
        assert!(!sim.dispatch(PlatformEvent::RedrawRequested));
        assert_eq!(sim.kinds(), ["Redraw", "Clipboard", "Frame", "Clipboard"]);
        assert_eq!(
            sim.replies(),
            [
                Err(ClipboardError::NotAllowed),
                Err(ClipboardError::NotAllowed)
            ]
        );
        assert_eq!(
            sim.clipboard.gets, 0,
            "không phải cử chỉ: không đọc clipboard"
        );
    }

    #[test]
    fn text_then_files_answer_one_event_before_the_next() {
        for (exit_on, seen) in [
            (&[][..], &["Key", "Clipboard", "Files", "Text"][..]),
            (&["Clipboard"], &["Key", "Clipboard"]),
            (&["Files"], &["Key", "Clipboard", "Files"]),
        ] {
            let mut app = ClipApp::new(&["Key"], exit_on);
            // Xin lại trong chính phản hồi thì bị bỏ qua, không thành vòng lặp.
            app.file_requests = &["Key", "Clipboard", "Files"];
            let mut sim = ClipboardSim::new(app, "dán");
            sim.key_with_text(key_press(), "v");
            assert_eq!(sim.kinds(), seen, "{exit_on:?}");
        }
    }

    #[test]
    fn clipboard_reply_of_redraw_still_arrives_when_frame_exits() {
        // Callback `Frame` xin đọc rồi thoát: phản hồi của `RedrawRequested` đã đến trước `Frame`; yêu cầu của
        // chính `Frame` không có phản hồi vì app đã thoát.
        let app = ClipApp::new(&["Redraw", "Frame"], &["Frame"]);
        let mut sim = ClipboardSim::new(app, "x");
        sim.frame = Some(FrameOutcome::ResourceExhausted);
        assert!(sim.dispatch(PlatformEvent::RedrawRequested), "app đã thoát");
        assert_eq!(sim.kinds(), ["Redraw", "Clipboard", "Frame"]);
    }

    #[test]
    fn exit_in_the_clipboard_reply_stops_before_frame() {
        let app = ClipApp::new(&["Redraw"], &["Clipboard"]);
        let mut sim = ClipboardSim::new(app, "x");
        sim.frame = Some(FrameOutcome::ResourceExhausted);
        assert!(sim.dispatch(PlatformEvent::RedrawRequested));
        assert_eq!(
            sim.kinds(),
            ["Redraw", "Clipboard"],
            "không phát Frame sau khi thoát"
        );
    }

    #[test]
    fn exit_in_key_skips_the_text_input_and_the_read() {
        // `Key` vừa xin đọc vừa thoát: không phát `TextInput` của cùng phím, và lượt đọc đồng bộ không chạy
        // (phản hồi sẽ bị bỏ nên không chạm backend).
        let app = ClipApp::new(&["Key"], &["Key"]);
        let mut sim = ClipboardSim::new(app, "bí mật");
        assert!(sim.key_with_text(key_press(), "v"), "app đã thoát");
        assert_eq!(sim.kinds(), ["Key"]);
        assert_eq!(sim.clipboard.gets, 0, "đã thoát: không đọc clipboard");
    }

    #[test]
    fn exit_in_the_clipboard_reply_skips_the_text_input() {
        // `Key` xin đọc, phản hồi `ClipboardText` thoát: `TextInput` của cùng phím không được phát.
        let app = ClipApp::new(&["Key"], &["Clipboard"]);
        let mut sim = ClipboardSim::new(app, "dán");
        assert!(sim.key_with_text(key_press(), "v"), "app đã thoát");
        assert_eq!(sim.kinds(), ["Key", "Clipboard"]);
        assert_eq!(sim.clipboard.gets, 1);
    }

    #[test]
    fn key_then_text_input_both_arrive_when_the_app_stays() {
        // Đối chứng: không thoát thì chuỗi phát đủ, phản hồi đến giữa `Key` và `TextInput`.
        let app = ClipApp::new(&["Key"], &[]);
        let mut sim = ClipboardSim::new(app, "dán");
        assert!(!sim.key_with_text(key_press(), "v"));
        assert_eq!(sim.kinds(), ["Key", "Clipboard", "Text"]);
    }

    #[test]
    fn pending_wake_is_delivered_after_resized_when_the_app_stays() {
        // Đối chứng: `wake` đến trước khi có cửa sổ được xử lý ngay sau `Resized`.
        let mut sim = ClipboardSim::new(ClipApp::new(&[], &[]), "x");
        sim.proxy.wake().unwrap();
        assert!(!sim.resume());
        assert_eq!(sim.kinds(), ["Resized", "Woken", "Redraw"]);
    }

    #[test]
    fn first_frame_is_drawn_at_start_without_waiting_for_the_os() {
        // Issue #252: cửa sổ còn ẩn, mà Windows không gửi `WM_PAINT` (nguồn của `RedrawRequested`) cho cửa sổ ẩn.
        let mut sim = ClipboardSim::new(ClipApp::new(&[], &[]), "x");
        assert!(!sim.resume());
        assert_eq!(sim.kinds(), ["Resized", "Redraw"]);
        assert_eq!(sim.reveals, [(Reveal::Show, 2)], "hiện sau khung đầu");
        assert!(!sim.dispatch(PlatformEvent::RedrawRequested));
        assert_eq!(sim.reveals.len(), 1, "chỉ hiện một lần");
    }

    #[test]
    fn window_is_shown_before_the_first_frame_error_reaches_the_app() {
        // App có thể mở hộp thoại lỗi ngay trong `Frame`: khi đó cửa sổ phải hiện rồi.
        let mut sim = ClipboardSim::new(ClipApp::new(&[], &["Frame"]), "x");
        sim.attempt = FrameAttemptOutcome::Failed;
        sim.frame = Some(FrameOutcome::ResourceExhausted);
        assert!(sim.resume(), "app thoát ở Frame");
        assert_eq!(sim.kinds(), ["Resized", "Redraw", "Frame"]);
        assert_eq!(sim.reveals, [(Reveal::Show, 2)]);
    }

    #[test]
    fn app_that_exits_at_start_never_shows_the_window() {
        for (exit_on, seen) in [
            (&["Resized"][..], &["Resized"][..]),
            (&["Woken"], &["Resized", "Woken"]),
            (&["Redraw"], &["Resized", "Woken", "Redraw"]),
        ] {
            let mut sim = ClipboardSim::new(ClipApp::new(&[], exit_on), "x");
            sim.proxy.wake().unwrap();
            assert!(sim.resume(), "app thoát ở {exit_on:?}");
            assert_eq!(sim.kinds(), seen);
            assert_eq!(sim.reveals, [], "thoát ở {exit_on:?}: không nháy cửa sổ");
        }
    }

    #[test]
    fn every_first_attempt_shows_the_window() {
        use FrameAttemptOutcome as A;
        // Khung không present được vẫn phải hiện: cửa sổ ẩn có thể không bao giờ nhận `RedrawRequested` nữa.
        for (attempt, expected) in [
            (A::Presented, Reveal::Show),
            (A::PresentedNeedsRetry, Reveal::Show),
            (A::PresentedWithError, Reveal::Show),
            (A::NotDrawn, Reveal::Show),
            (A::SkippedHidden, Reveal::ShowAndRedraw),
            (A::SkippedNoDamage, Reveal::Show),
            (A::SurfaceLost, Reveal::Show),
            (A::SurfaceOutdated, Reveal::Show),
            (A::SurfaceTimeout, Reveal::Show),
            (A::Failed, Reveal::Show),
        ] {
            let mut shown = false;
            assert_eq!(reveal_after(&mut shown, None, false), Reveal::Keep);
            assert_eq!(
                reveal_after(&mut shown, Some(attempt), false),
                expected,
                "{attempt:?}"
            );
            assert_eq!(
                reveal_after(&mut shown, Some(attempt), false),
                Reveal::Keep,
                "{attempt:?}: chỉ hiện một lần"
            );
        }
    }

    #[test]
    fn exit_in_resized_drops_the_pending_wake() {
        // `wake` đang chờ + `exit` ở `Resized` của `resumed`: không phát `Woken` (app đã thoát).
        let mut sim = ClipboardSim::new(ClipApp::new(&[], &["Resized"]), "x");
        sim.proxy.wake().unwrap();
        assert!(sim.resume(), "app đã thoát");
        assert_eq!(sim.kinds(), ["Resized"], "không phát Woken sau exit");
    }

    #[test]
    fn events_buffered_by_winit_are_dropped_after_exit() {
        // winit phát nốt hàng đợi sau `exit` (vd. `Focused` sinh lúc tạo cửa sổ): mỗi sự kiện là một callback
        // riêng, nên `dispatch_in_order`/`dispatch_then` không chặn được (issue #231).
        let mut sim = ClipboardSim::new(ClipApp::new(&[], &["Resized"]), "x");
        assert!(sim.resume(), "app đã thoát");
        sim.focus(true);
        assert!(sim.key_with_text(key_press(), "v"), "vẫn báo đã thoát");
        assert!(sim.dispatch(PlatformEvent::RedrawRequested));
        assert_eq!(sim.kinds(), ["Resized"], "không sự kiện nào sau exit");
    }

    #[test]
    fn a_window_drag_releases_the_button_after_the_other_follow_ups() {
        let mut app = ClipApp::new(&["Button"], &[]);
        app.window_commands = vec![("Button", WindowCommand::Drag)];
        let mut sim = ClipboardSim::new(app, "x");
        sim.shown = true;
        sim.left(ButtonState::Pressed);
        assert_eq!(sim.kinds(), ["Button", "Clipboard", "Release"]);
        sim.left(ButtonState::Released);
        assert_eq!(sim.kinds().len(), 3, "lần nhả thật bị nuốt");
        sim.left(ButtonState::Pressed);
        assert_eq!(sim.kinds()[3..], ["Button", "Clipboard", "Release"]);
        assert_eq!(sim.window.take(), ["drag", "drag"]);
    }

    #[test]
    fn a_refused_window_drag_leaves_the_real_release_to_the_app() {
        let mut app = ClipApp::new(&[], &[]);
        app.window_commands = vec![("Button", WindowCommand::Drag)];
        let mut sim = ClipboardSim::new(app, "x");
        sim.shown = true;
        sim.window.refuses_drag.set(true);
        sim.left(ButtonState::Pressed);
        assert_eq!(sim.kinds(), ["Button"]);
        sim.left(ButtonState::Released);
        assert_eq!(sim.kinds(), ["Button", "Release"]);
    }

    #[test]
    fn window_commands_are_dropped_when_the_app_exits() {
        let mut app = ClipApp::new(&[], &["Focus"]);
        app.window_commands = vec![("Focus", WindowCommand::Minimize)];
        let mut sim = ClipboardSim::new(app, "x");
        sim.shown = true;
        sim.focus(true);
        assert_eq!(sim.window.take(), ["leave modal"]);
    }

    /// Issue #459: `CloseRequested` là sự kiện cuối. Kể cả phản hồi clipboard mà app xin ngay trong đó cũng không tới.
    #[test]
    fn a_stop_reaches_the_app_as_its_last_event() {
        let mut sim = ClipboardSim::new(ClipApp::new(&["Close"], &["Close"]), "x");
        sim.resume();
        assert!(!serve_stop(&mut sim), "chưa ai xin dừng");
        sim.proxy.stop().expect("vòng lặp đang chạy");
        assert!(serve_stop(&mut sim));
        assert!(sim.ended);
        assert!(
            sim.dispatch(PlatformEvent::Woken),
            "winit phát nốt hàng đợi"
        );
        assert_eq!(sim.kinds(), ["Resized", "Redraw", "Close"]);
    }

    #[test]
    fn an_app_cannot_refuse_a_stop() {
        let mut sim = ClipboardSim::new(ClipApp::new(&["Close"], &[]), "x");
        sim.resume();
        sim.proxy.stop().expect("vòng lặp đang chạy");
        assert!(serve_stop(&mut sim), "app không gọi `exit`");
        assert!(sim.ended && sim.loop_state.has_exited());
        assert!(sim.dispatch(PlatformEvent::Woken));
        assert_eq!(sim.kinds(), ["Resized", "Redraw", "Close"]);
    }

    #[test]
    fn stopping_twice_is_harmless() {
        let mut sim = ClipboardSim::new(ClipApp::new(&[], &[]), "x");
        sim.resume();
        for _ in 0..2 {
            sim.proxy.stop().expect("vòng lặp đang chạy");
        }
        assert!(serve_stop(&mut sim));
        sim.proxy.stop().expect("đang dừng");
        assert!(!serve_stop(&mut sim));
        assert_eq!(sim.kinds(), ["Resized", "Redraw", "Close"]);
    }

    /// Ca (a): app chưa nhận gì thì cũng không nhận `CloseRequested`, và vòng lặp đợi GPU trả lời rồi mới thoát.
    #[test]
    fn a_stop_while_the_gpu_opens_never_reaches_the_app() {
        let mut sim = ClipboardSim::new(ClipApp::new(&[], &[]), "x");
        sim.opening = true;
        sim.proxy.wake().expect("vòng lặp đang chạy");
        sim.proxy.stop().expect("vòng lặp đang chạy");
        assert!(!serve_stop(&mut sim));
        assert!(!sim.ended, "còn đợi GPU");
        assert_eq!(
            opened(sim.proxy.stop_requested(), Ok::<_, Error>("GPU")),
            Opened::Stopped(Some("GPU"))
        );
        sim.opening = false;
        assert!(serve_stop(&mut sim));
        assert!(sim.ended);
        assert_eq!(sim.kinds(), [""; 0]);
    }

    /// Trang gọi `stop_on_canvas` từ trong hàm mà app đang gọi: callback đó chạy xong rồi `CloseRequested` mới tới.
    #[test]
    fn a_stop_from_inside_a_callback_waits_for_it() {
        let mut app = ClipApp::new(&[], &[]);
        app.stop_on = &["Key"];
        let mut sim = ClipboardSim::new(app, "x");
        sim.resume();
        assert!(!sim.dispatch(key_press()), "callback chạy trọn");
        assert_eq!(sim.kinds(), ["Resized", "Redraw", "Key"]);
        assert!(serve_stop(&mut sim));
        assert_eq!(sim.kinds(), ["Resized", "Redraw", "Key", "Close"]);
    }

    /// App tự thoát trong chính callback mà trang xin dừng: không có `CloseRequested` nào sau `exit`.
    #[test]
    fn an_app_that_exits_in_the_stopping_callback_hears_nothing_more() {
        let mut app = ClipApp::new(&[], &["Key"]);
        app.stop_on = &["Key"];
        let mut sim = ClipboardSim::new(app, "x");
        sim.resume();
        assert!(sim.dispatch(key_press()));
        assert!(!serve_stop(&mut sim));
        assert_eq!(sim.kinds(), ["Resized", "Redraw", "Key"]);
    }

    /// Ứng dụng xin menu khi nhận `Woken`, `Timer` và khi đổi focus; `exit_on` như ở `ClipApp`.
    fn menu_sim(exit_on: &'static [&'static str]) -> ClipboardSim {
        let menu = WindowCommand::show_menu(Point::new(3.0, 4.0));
        let mut app = ClipApp::new(&[], exit_on);
        app.window_commands = vec![("Woken", menu), ("Timer", menu), ("Focus", menu)];
        let mut sim = ClipboardSim::new(app, "x");
        sim.shown = true;
        sim
    }

    #[test]
    fn a_menu_request_opens_from_the_next_message_of_the_main_loop() {
        let mut sim = menu_sim(&[]);
        sim.focus(true);
        assert!(sim.window.take().is_empty(), "menu mở ngay trong handler");
        sim.deliver_posted(false);
        assert_eq!(sim.window.take(), ["menu 3 4"]);
        // Xin từ chính `user_event` ở vòng lặp ngoài cũng vậy.
        sim.dispatch(PlatformEvent::Woken);
        sim.deliver_posted(false);
        assert_eq!(sim.window.take(), ["menu 3 4"]);
    }

    #[test]
    fn a_menu_request_made_inside_a_windows_loop_does_not_pop_up_later() {
        let mut sim = menu_sim(&[]);
        // Alt+Space hoặc kéo cửa sổ đang diễn ra.
        sim.dispatch(PlatformEvent::Woken);
        sim.deliver_posted(true);
        // Vòng lặp riêng kết thúc, vòng lặp ngoài nhận thông điệp kế tiếp.
        sim.menu.show_pending();
        assert!(sim.window.take().is_empty(), "menu bật ra muộn");
        // Lời xin sau đó vẫn mở như thường.
        sim.focus(true);
        sim.deliver_posted(false);
        assert_eq!(sim.window.take(), ["menu 3 4"]);
    }

    #[test]
    fn exit_leaves_the_windows_loop_and_drops_the_waiting_menu() {
        let mut sim = menu_sim(&["Woken"]);
        sim.focus(true);
        assert!(sim.dispatch(PlatformEvent::Woken));
        sim.deliver_posted(false);
        assert_eq!(sim.window.take(), ["leave modal"]);
    }

    #[test]
    fn a_timer_that_exits_inside_a_windows_loop_ends_that_loop() {
        let mut sim = menu_sim(&["Timer"]);
        // Hai hẹn cùng đến hạn: hẹn sau không được phát nữa.
        sim.ring();
        sim.ring();
        sim.deliver_posted(true);
        assert_eq!(sim.kinds(), ["Timer"]);
        assert_eq!(sim.window.take(), ["leave modal"]);
    }

    #[test]
    fn a_timer_asking_for_a_menu_during_a_drag_opens_nothing_later() {
        let mut sim = menu_sim(&[]);
        sim.app
            .window_commands
            .push(("Button", WindowCommand::Drag));
        sim.left(ButtonState::Pressed);
        sim.ring();
        sim.deliver_posted(true);
        assert_eq!(sim.kinds(), ["Button", "Release", "Timer"]);
        // Thả chuột: vòng lặp ngoài chạy lại.
        sim.menu.show_pending();
        assert_eq!(sim.window.take(), ["drag"], "menu bật ra muộn");
        // Cùng hẹn đó ở vòng lặp ngoài thì mở menu.
        sim.ring();
        sim.deliver_posted(false);
        assert_eq!(sim.window.take(), ["menu 3 4"]);
    }

    #[test]
    fn the_alarm_follows_the_next_timer_inside_a_windows_loop() {
        let mut sim = menu_sim(&[]);
        let later = Instant::now() + Duration::from_secs(3600);
        sim.timers.at(later, TimerKind::Notify).unwrap();
        sim.ring();
        sim.deliver_posted(true);
        assert_eq!(sim.kinds(), ["Timer"]);
        assert_eq!(sim.alarm, Some(later));
    }

    #[test]
    fn exit_before_the_window_is_shown_does_not_touch_it() {
        let mut sim = menu_sim(&["Woken"]);
        sim.shown = false;
        assert!(sim.dispatch(PlatformEvent::Woken));
        assert!(sim.window.take().is_empty());
    }

    /// Chạy lúc khởi động với một `wake` đang chờ; trả các lời gọi tới cửa sổ, kể cả sau sự kiện focus kế tiếp.
    fn window_calls_at_start(
        commands: &[(&'static str, WindowCommand)],
        exit_on: &'static [&'static str],
    ) -> Vec<String> {
        let mut app = ClipApp::new(&[], exit_on);
        app.window_commands = commands.to_vec();
        let mut sim = ClipboardSim::new(app, "x");
        sim.proxy.wake().unwrap();
        sim.resume();
        sim.focus(true);
        sim.window.take()
    }

    #[test]
    fn window_commands_sent_while_hidden_run_once_after_the_window_is_shown() {
        // Chạy lúc còn ẩn thì trên Windows `Maximize` nháy cửa sổ trắng (issue #252), `Minimize` mất lúc hiện.
        for (command, call) in [
            (WindowCommand::Maximize, "maximized true"),
            (WindowCommand::Minimize, "minimize"),
        ] {
            for on in ["Resized", "Woken", "Redraw"] {
                assert_eq!(
                    window_calls_at_start(&[(on, command)], &[]),
                    ["show", call],
                    "{command:?} ở {on}"
                );
            }
        }
    }

    #[test]
    fn the_last_window_command_sent_while_hidden_wins() {
        let maximize = ("Resized", WindowCommand::Maximize);
        for on in ["Woken", "Redraw"] {
            assert_eq!(
                window_calls_at_start(&[maximize, (on, WindowCommand::Minimize)], &[]),
                ["show", "minimize"],
                "lệnh sau ở {on}"
            );
        }
    }

    #[test]
    fn window_commands_sent_while_hidden_are_dropped_when_the_app_exits() {
        for exit_on in [&["Resized"][..], &["Woken"], &["Redraw"]] {
            let calls = window_calls_at_start(&[("Resized", WindowCommand::Maximize)], exit_on);
            assert!(calls.is_empty(), "thoát ở {exit_on:?}: {calls:?}");
        }
    }

    #[test]
    fn maximized_changed_comes_right_before_resized() {
        let mut sim = ClipboardSim::new(ClipApp::new(&[], &[]), "x");
        sim.window.maximized.set(true);
        assert!(!sim.resized());
        assert!(!sim.resized());
        assert_eq!(sim.kinds(), ["Maximized", "Resized", "Resized"]);

        let mut sim = ClipboardSim::new(ClipApp::new(&[], &["Maximized"]), "x");
        sim.window.maximized.set(true);
        assert!(sim.resized(), "app đã thoát");
        assert_eq!(sim.kinds(), ["Maximized"], "không phát Resized sau exit");
    }

    #[test]
    fn a_minimized_custom_window_on_windows_counts_as_hidden() {
        let mut sim = ClipboardSim::new(ClipApp::new(&[], &[]), "x");
        sim.frame_state = windows_custom();
        sim.window.maximized.set(true);
        sim.resized();
        sim.window.iconify(ICONIC);
        sim.resized();
        assert_eq!(
            sim.app.seen.last(),
            Some(&PlatformEvent::Resized {
                size: Size::new(0.0, 0.0),
                scale_factor: 1.0
            }),
            "như cửa sổ có khung hệ thống"
        );
        let wakeup = |sim: &ClipboardSim| {
            sim.loop_state
                .hidden_wakeup(crate::memory::MemoryPressure::Normal)
        };
        assert!(wakeup(&sim).is_some(), "đang đếm giờ ẩn lâu");

        sim.window.reopen(true);
        sim.resized();
        assert!(wakeup(&sim).is_none(), "đã hiện lại");
        assert_eq!(
            sim.kinds(),
            ["Maximized", "Resized", "Resized", "Resized"],
            "thu nhỏ rồi mở lại không phát MaximizedChanged"
        );
    }

    #[test]
    fn exit_still_writes_but_does_not_read() {
        // Hợp đồng đã chọn: ghi khi thoát vẫn áp; chỉ lượt đọc bị bỏ qua.
        struct WriteExit;
        impl App for WriteExit {
            fn event(&mut self, _event: PlatformEvent, ctx: &mut Context) {
                ctx.set_clipboard_text("ghi").unwrap();
                ctx.request_clipboard_text();
                ctx.exit();
            }
        }
        let mut text = TextSystem::deterministic();
        let mut timers = Timers::default();
        let proxy = Proxy::new(NoWaker);
        let mut backend = CountingClipboard {
            text: "cũ".into(),
            gets: 0,
        };
        let mut memory = MemoryLedger::new();
        let ctx = Context::new(&mut text, &mut memory, &mut timers, &proxy, Instant::now());
        let running = LoopState::default();
        let (_, reply) = deliver_to_app(
            &mut WriteExit,
            key_press(),
            ctx,
            &mut backend,
            true,
            &running,
        )
        .expect("app chưa thoát");
        assert_eq!(reply, []);
        assert_eq!(backend.gets, 0);
        assert_eq!(backend.text, "ghi");
    }

    #[test]
    fn clipboard_reply_alone_is_not_followed_by_frame_without_one() {
        // Không phải `RedrawRequested` thì không có `Frame`; chỉ có phản hồi.
        let app = ClipApp::new(&["Key"], &[]);
        let mut sim = ClipboardSim::new(app, "Tiếng Việt");
        sim.frame = Some(FrameOutcome::ResourceExhausted);
        sim.dispatch(key_press());
        assert_eq!(sim.kinds(), ["Key", "Clipboard"]);
        assert_eq!(sim.replies(), [Ok("Tiếng Việt".to_string())]);
    }

    #[test]
    fn window_counts_as_focused_until_the_first_focus_event() {
        // ADR 0016 QĐ-8: chưa nhận `FocusChanged` nào thì coi là có focus (cổng clipboard mở).
        let app = ClipApp::new(&["Key"], &[]);
        let mut sim = ClipboardSim::new(app, "dán");
        sim.dispatch(key_press());
        assert_eq!(sim.replies(), [Ok("dán".to_string())]);
        assert_eq!(sim.clipboard.gets, 1);
    }

    #[test]
    fn lost_focus_blocks_gesture_reads_without_touching_the_clipboard() {
        let app = ClipApp::new(&["Key", "Button"], &[]);
        let mut sim = ClipboardSim::new(app, "bí mật");
        sim.focus(false);
        sim.dispatch(key_press());
        sim.dispatch(middle_release());
        assert_eq!(
            sim.replies(),
            [
                Err(ClipboardError::NotAllowed),
                Err(ClipboardError::NotAllowed)
            ],
            "mất focus: cả phím lẫn chuột đều bị từ chối"
        );
        assert_eq!(sim.clipboard.gets, 0, "backend không được gọi");
        // Có focus lại: cùng cử chỉ đọc được.
        sim.focus(true);
        sim.dispatch(key_press());
        sim.dispatch(middle_release());
        assert_eq!(sim.clipboard.gets, 2);
        assert_eq!(
            &sim.replies()[2..],
            [Ok("bí mật".to_string()), Ok("bí mật".to_string())]
        );
    }

    /// Số đo P1 của `changes/WP-T3.md` (không phải cổng CI): thời gian một sự kiện không đụng texture đi hết đường giao của
    /// cửa sổ (`Context::new`, ứng dụng, `LoopState::apply`, sự kiện theo sau, một lượt phát texture không có việc). 401 mẫu, mỗi mẫu 1.000 sự kiện. Chạy:
    /// `cargo test --release -p macon-engine --lib context_event_overhead_timing -- --ignored --nocapture`.
    #[test]
    #[ignore = "đo, chạy tay (release)"]
    fn context_event_overhead_timing() {
        const EVENTS: u32 = 1_000;
        let mut sim = ClipboardSim::new(ClipApp::new(&[], &[]), "");
        let mut textures = CpuTextures::new();
        let mut sample = || {
            sim.app.seen.clear();
            let start = Instant::now();
            for _ in 0..EVENTS {
                std::hint::black_box(sim.dispatch(std::hint::black_box(PlatformEvent::Woken)));
                let idle = std::hint::black_box(&mut textures);
                std::hint::black_box(texture_turn(idle, |t| Some(t), |_, _| true));
            }
            let ns = start.elapsed().as_secs_f64() * 1e9 / f64::from(EVENTS);
            assert_eq!(sim.app.seen.len(), EVENTS as usize);
            ns
        };
        // Khởi động: cấp phát của `seen`.
        for _ in 0..20 {
            sample();
        }
        let mut ns: Vec<f64> = (0..401).map(|_| sample()).collect();
        ns.sort_by(f64::total_cmp);
        println!(
            "context_event_overhead: p50 {:.1} ns p95 {:.1} ns per event ({} samples)",
            ns[200],
            ns[380],
            ns.len()
        );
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
        let now = Instant::now();
        assert!(!state.set_occluded(true, now));
        assert!(
            !state
                .apply(&Commands::default(), true, false)
                .request_redraw
        ); // bị che
        assert!(state.set_occluded(false, now)); // hiện lại → đá lại vòng vẽ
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
        let mut memory = MemoryLedger::new();
        let mut state = LoopState::default();
        let clock = crate::time::ManualClock::new();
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
            let mut ctx = Context::new(&mut text, &mut memory, &mut timers, &proxy, clock.now());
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

    /// Issue #229: app theo sự kiện xin khung ở MỌI `RedrawRequested`. Cửa sổ ẩn thì không khung nào present nên không có gì
    /// chặn nhịp: vòng lặp phải giữ lời xin lại, rồi xin đúng một khung khi cửa sổ hiện ra.
    #[test]
    fn a_hidden_window_keeps_one_redraw_request_until_it_is_shown() {
        // Số khung vòng lặp xin (tối đa 1000) khi app xin lại ở mỗi khung.
        let spin = |state: &mut LoopState, drawable: bool| {
            (0..1000)
                .take_while(|_| {
                    let ask = commands(|c| c.redraw = true);
                    state.apply(&ask, drawable, false).request_redraw
                })
                .count()
        };
        let quiet = Commands::default();
        let now = Instant::now();

        let mut state = LoopState::default();
        state.set_minimized(true, now);
        assert_eq!(spin(&mut state, false), 0, "thu nhỏ");
        assert!(!state.apply(&quiet, false, true).request_redraw, "bộ vẽ");
        // Mở lại: `Resized` có cỡ thật, app không xin gì thêm.
        state.set_minimized(false, now);
        assert!(state.apply(&quiet, true, false).request_redraw, "mở lại");
        assert!(!state.apply(&quiet, true, false).request_redraw, "một lần");

        assert!(!state.set_occluded(true, now));
        assert_eq!(spin(&mut state, true), 0, "bị che");
        // Hết bị che nhưng còn thu nhỏ: chưa có gì để vẽ, lời xin được giữ tiếp.
        state.set_minimized(true, now);
        assert!(!state.set_occluded(false, now));
        state.set_minimized(false, now);
        assert!(!state.set_occluded(true, now));
        assert!(state.set_occluded(false, now), "hiện lại");
        state.frame_attempted(FrameAttemptOutcome::Presented);
        assert!(!state.apply(&quiet, true, false).request_redraw, "một lần");

        // Ẩn mà không ai xin khung thì hiện lại không vẽ thừa.
        assert!(!state.set_occluded(true, now));
        assert!(!state.set_occluded(false, now));
    }

    /// Issue #271: lời xin đã giao cho winit lúc cửa sổ còn hiện, nhưng cửa sổ ẩn trước khi khung được vẽ. Nó phải còn khi
    /// cửa sổ hiện lại, đúng một lần, dù `RedrawRequested` không tới, tới lúc đã ẩn, hay tới trước tin báo ẩn.
    #[test]
    fn a_redraw_request_accepted_just_before_hiding_is_kept() {
        const SKIPPED: FrameAttemptOutcome = FrameAttemptOutcome::SkippedHidden;
        let now = Instant::now();
        let quiet = Commands::default();
        // Lần thử bị bỏ (nếu có) xảy ra trước hay sau tin báo ẩn.
        for (before, after) in [(false, false), (false, true), (true, false)] {
            for minimize in [false, true] {
                let case = format!("trước {before}, sau {after}, thu nhỏ {minimize}");
                let mut state = LoopState::default();
                let ask = commands(|c| c.redraw = true);
                assert!(state.apply(&ask, true, false).request_redraw, "{case}");
                if before {
                    state.frame_attempted(SKIPPED);
                    // Chưa biết là ẩn: xin lại ngay thì vòng lặp quay bận.
                    assert!(!state.apply(&quiet, true, false).request_redraw, "{case}");
                }
                if minimize {
                    state.set_minimized(true, now);
                } else {
                    assert!(!state.set_occluded(true, now), "{case}");
                }
                if after {
                    state.frame_attempted(SKIPPED);
                }
                for _ in 0..10 {
                    let asked = state.apply(&quiet, !minimize, false).request_redraw;
                    assert!(!asked, "đang ẩn: {case}");
                }
                let resumed = if minimize {
                    state.set_minimized(false, now);
                    state.apply(&quiet, true, false).request_redraw
                } else {
                    state.set_occluded(false, now)
                };
                assert!(resumed, "hiện lại: {case}");
                state.frame_attempted(FrameAttemptOutcome::Presented);
                for _ in 0..10 {
                    let asked = state.apply(&quiet, true, false).request_redraw;
                    assert!(!asked, "một lần: {case}");
                }
                // Khung đã vẽ thì ẩn rồi hiện không vẽ thừa.
                assert!(!state.set_occluded(true, now), "{case}");
                assert!(!state.set_occluded(false, now), "{case}");
            }
        }
    }

    /// `exit` lúc Windows đang chạy vòng lặp kéo: hẹn quá hạn không còn được lấy ra, nên đặt chuông cho nó thì chuông reo
    /// ngay, đánh thức, đặt lại, quay bận CPU tới khi thả chuột.
    #[test]
    fn no_alarm_after_the_app_has_exited() {
        let overdue = Instant::now();
        let mut state = LoopState::default();
        state.set_minimized(true, overdue);
        let level = MemoryPressure::Normal;
        assert_eq!(state.alarm_deadline(Some(overdue), level), Some(overdue));
        state.apply(&commands(|c| c.exit = true), true, false);
        assert_eq!(
            state.alarm_deadline(Some(overdue), level),
            None,
            "hẹn của app"
        );
        assert_eq!(state.alarm_deadline(None, level), None, "mốc ẩn lâu");
    }

    /// Cửa sổ `Custom` thu nhỏ trên Windows vẫn báo `inner_size` khác 0 (160 x 28): trạng thái thu nhỏ phải tự chặn.
    #[test]
    fn a_minimized_window_holds_the_redraw_request_even_with_a_nonzero_size() {
        let now = Instant::now();
        let mut state = LoopState::default();
        state.set_minimized(true, now);
        assert!(!state.admit_redraw(true, true), "còn thu nhỏ");
        state.set_minimized(false, now);
        assert!(state.admit_redraw(false, true), "lời xin được giữ");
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

    // --- Hẹn giờ trong vòng lặp mô phỏng (đồng hồ ảo, dùng đúng `fire_due`/`LoopState`). ---

    /// Vòng lặp mô phỏng có thời gian ảo. `step` phát một sự kiện; `advance` tiến đồng hồ rồi xử lý
    /// hẹn đến hạn như `new_events` của vòng lặp thật.
    struct TimedSim<A: App> {
        app: A,
        text: TextSystem,
        memory: MemoryLedger,
        state: LoopState,
        clock: crate::time::ManualClock,
        timers: Timers,
        proxy: Proxy,
        frames: u32,
        timer_events: Vec<TimerId>,
        redraw_pending: bool,
        /// Thay cho bộ vẽ của cửa sổ trong các lời gọi texture.
        textures: Option<CpuTextures>,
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
                memory: MemoryLedger::new(),
                state: LoopState::default(),
                clock: crate::time::ManualClock::new(),
                timers: Timers::default(),
                proxy: Proxy::new(NoWaker),
                frames: 0,
                timer_events: Vec::new(),
                redraw_pending: false,
                textures: None,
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
                &mut self.memory,
                &mut self.timers,
                &self.proxy,
                self.clock.now(),
            );
            ctx.resources = self.textures.as_mut().map(|t| t as _);
            self.app.event(event, &mut ctx);
            let mut commands = ctx.commands;
            settle(is_redraw, &mut commands);
            let outcome = self.state.apply(&commands, true, false);
            self.redraw_pending |= outcome.request_redraw;
        }

        /// Các lượt phát của `about_to_wait` tới khi vòng lặp được ngủ; trả số lượt.
        fn wait(&mut self) -> u32 {
            let mut turns = 1;
            while texture_turn(
                self,
                |sim| sim.textures.as_mut().map(|t| t as _),
                |sim, event| {
                    sim.deliver(event);
                    false
                },
            ) {
                turns += 1;
                assert!(turns < 100, "the loop never sleeps");
            }
            turns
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
            let now = self.clock.now();
            let redraw = fire_due(
                self,
                |sim| &mut sim.timers,
                now,
                |sim, event| {
                    sim.deliver(event);
                    sim.state.has_exited()
                },
            );
            self.redraw_pending |= redraw == Some(true);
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

    /// Hai hẹn "báo" và một hẹn khung cùng quá hạn; nhận hẹn đầu thì huỷ hai hẹn sau.
    #[derive(Default)]
    struct CancelTheRest {
        first: Option<TimerId>,
        rest: Vec<TimerId>,
        cancelled: Vec<bool>,
    }
    impl App for CancelTheRest {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            let after = Duration::from_millis;
            match event {
                PlatformEvent::Resized { .. } => {
                    self.first = Some(ctx.set_timer_after(after(10)).unwrap());
                    self.rest = vec![
                        ctx.set_timer_after(after(20)).unwrap(),
                        ctx.request_redraw_after(after(20)).unwrap(),
                    ];
                }
                PlatformEvent::Timer(_) => {
                    for id in self.rest.drain(..) {
                        self.cancelled.push(ctx.cancel_timer(id));
                        assert!(!ctx.cancel_timer(id), "huỷ lần hai");
                    }
                }
                _ => {}
            }
        }
    }

    /// `cancel_timer` có hiệu lực ngay cả với hẹn đã đến hạn cùng loạt mà chưa phát, như ở headless.
    #[test]
    fn cancelling_a_timer_due_in_the_same_turn_stops_it() {
        let Some(mut sim) = TimedSim::new(CancelTheRest::default()) else {
            return;
        };
        sim.step(resized());
        sim.advance(Duration::from_millis(50));
        assert_eq!(sim.timer_events, vec![sim.app.first.unwrap()]);
        assert_eq!(sim.app.cancelled, vec![true, true]);
        assert_eq!(sim.frames, 0, "hẹn khung đã huỷ thì không vẽ");
        assert_eq!(sim.timers.next_deadline(), None);
    }

    /// Mỗi hẹn đến hạn đặt ngay một hẹn 0 ms.
    #[derive(Default)]
    struct RearmNow {
        rearmed: Vec<TimerId>,
    }
    impl App for RearmNow {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            match event {
                PlatformEvent::Resized { .. } => {
                    for ms in [10, 20] {
                        ctx.set_timer_after(Duration::from_millis(ms)).unwrap();
                    }
                }
                PlatformEvent::Timer(_) => self
                    .rearmed
                    .push(ctx.set_timer_after(Duration::ZERO).unwrap()),
                _ => {}
            }
        }
    }

    /// Hẹn đặt trong lúc phát chờ lượt sau: vòng lặp không quay mãi, hẹn cũ không bị chen.
    #[test]
    fn a_timer_set_while_timers_fire_waits_for_the_next_turn() {
        let Some(mut sim) = TimedSim::new(RearmNow::default()) else {
            return;
        };
        sim.step(resized());
        sim.advance(Duration::from_millis(20));
        assert_eq!(sim.timer_events.len(), 2);
        let rearmed = sim.app.rearmed.clone();
        sim.advance(Duration::ZERO);
        assert_eq!(sim.timer_events[2..], rearmed[..]);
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
        let clock = crate::time::ManualClock::new();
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

    /// T50 của `changes/WP-T3.md` (V15, E3): cùng ứng dụng, cùng chuỗi như `headless_sends_the_conformance_texture_events`.
    /// Lần cập nhật trong lúc phát chờ lượt thứ hai (E4).
    #[test]
    fn window_simulation_matches_headless_texture_events() {
        use crate::runtime::conformance::*;
        let Some(mut sim) = TimedSim::new(TextureApp::default()) else {
            return;
        };
        sim.textures = Some(CpuTextures::new());
        sim.step(PlatformEvent::Resized {
            size: size(),
            scale_factor: 1.0,
        });
        assert_eq!(sim.wait(), 2);
        sim.advance(PERIOD);
        assert_eq!(sim.wait(), 1);
        assert_eq!(sim.app.log, expected_textures());
        assert_eq!(sim.frames, 0);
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

    /// 7.1 R0-MEM (3), Q8 "ẩn lâu": bị che hoặc thu nhỏ LIÊN TỤC `HIDDEN_LONG` ⇒ áp lực `Hidden` (một
    /// lần), hạn mức hạ (GPU Layer về 0) và cache của engine về dưới hạn mức trong cùng lần xử lý; hiện
    /// lại ⇒ `Normal`. Thời gian ảo (`ManualClock`), không ngủ.
    #[test]
    fn occlusion_and_minimize_raise_memory_pressure_once() {
        use crate::memory::{CacheDesc, CacheKind, MemoryPressure};
        use crate::runtime::loop_state::HIDDEN_LONG;
        use crate::text::TextStyle;
        let clock = crate::time::ManualClock::new();
        let mut memory = MemoryLedger::new();
        let mut text = TextSystem::with_font_data(
            include_bytes!("../../tests/fonts/BeVietnamPro-Regular.ttf").to_vec(),
        )
        .unwrap();
        text.attach_memory(&memory).unwrap();
        for i in 0..20 {
            text.measure(&format!("dòng {i}"), &TextStyle::new(14.0));
        }
        // Một cache GPU Layer đang giữ byte (như pool viewport hay `R`).
        let layer = memory
            .register_cache(CacheDesc::new("layer", CacheKind::GpuLayer))
            .unwrap();
        assert!(memory.try_reserve(&layer, 1 << 20).is_granted());
        let mut state = LoopState::default();
        let none = HiddenSync {
            changed: None,
            wake_at: None,
        };
        assert_eq!(state.sync_hidden(&mut memory, clock.now()), none);

        state.set_occluded(true, clock.now());
        let deadline = clock.now() + HIDDEN_LONG;
        assert_eq!(
            state.hidden_wakeup(memory.memory_pressure()),
            Some(deadline)
        );
        // Chưa đủ "ẩn lâu": chưa đổi mức, cache GPU còn nguyên, vẫn hẹn thức đúng mốc.
        clock.advance(HIDDEN_LONG - Duration::from_millis(1));
        assert_eq!(
            state.sync_hidden(&mut memory, clock.now()),
            HiddenSync {
                changed: None,
                wake_at: Some(deadline),
            }
        );
        assert_eq!(memory.cache_quota(&layer), 64 << 20);
        // Đã qua mốc mà chưa đồng bộ: mốc thức VẪN còn (thức ngay), không bị bỏ vì "đã qua".
        clock.advance(Duration::from_millis(1));
        assert_eq!(clock.now(), deadline);
        assert_eq!(
            state.hidden_wakeup(memory.memory_pressure()),
            Some(deadline)
        );
        // Vòng lặp thức dậy: áp `Hidden`, hết mốc chờ.
        assert_eq!(
            state.sync_hidden(&mut memory, clock.now()),
            HiddenSync {
                changed: Some(MemoryPressure::Hidden),
                wake_at: None,
            }
        );
        assert_eq!(memory.kind_limit(CacheKind::GpuLayer), Some(0));
        assert_eq!(memory.cache_quota(&layer), 0);
        text.fit_memory();
        let stats = memory.memory_stats();
        let kind = stats.kind(CacheKind::TextLayout).unwrap();
        assert!(kind.held <= kind.limit.unwrap(), "cache chữ ≤ L_k");
        // Thu nhỏ khi đang bị che: không đổi mức, không phát lại.
        state.set_minimized(true, clock.now());
        assert_eq!(state.sync_hidden(&mut memory, clock.now()), none);
        state.set_occluded(false, clock.now());
        assert_eq!(state.sync_hidden(&mut memory, clock.now()), none);
        state.set_minimized(false, clock.now());
        assert_eq!(
            state.sync_hidden(&mut memory, clock.now()),
            HiddenSync {
                changed: Some(MemoryPressure::Normal),
                wake_at: None,
            }
        );
        assert_eq!(memory.kind_limit(CacheKind::GpuLayer), Some(64 << 20));
        memory.unregister_cache(layer).unwrap();
    }

    /// Q8 "ẩn lâu": che thoáng qua (hiện lại trước `HIDDEN_LONG`) không bao giờ thành `Hidden` và huỷ
    /// đếm; ẩn lại thì đếm từ đầu. Chuyển giữa "bị che" và "thu nhỏ" mà không hiện lại vẫn là ẩn liên
    /// tục, tính từ lần ẩn đầu. Thời gian ảo.
    #[test]
    fn brief_hiding_never_raises_hidden_pressure_and_showing_resets_the_count() {
        use crate::memory::MemoryPressure;
        use crate::runtime::loop_state::HIDDEN_LONG;
        let clock = crate::time::ManualClock::new();
        let almost = HIDDEN_LONG - Duration::from_millis(1);
        let mut state = LoopState::default();
        // Che gần đủ ngưỡng rồi hiện lại: không áp lực, không còn mốc chờ.
        state.set_occluded(true, clock.now());
        clock.advance(almost);
        assert_eq!(state.memory_pressure(clock.now()), MemoryPressure::Normal);
        state.set_occluded(false, clock.now());
        assert_eq!(state.hidden_wakeup(MemoryPressure::Normal), None);
        clock.advance(HIDDEN_LONG);
        assert_eq!(state.memory_pressure(clock.now()), MemoryPressure::Normal);
        // Che lại: đếm từ lúc che lại, không cộng dồn lần trước.
        state.set_occluded(true, clock.now());
        let restart = clock.now();
        clock.advance(almost);
        assert_eq!(state.memory_pressure(clock.now()), MemoryPressure::Normal);
        assert_eq!(
            state.hidden_wakeup(MemoryPressure::Normal),
            Some(restart + HIDDEN_LONG)
        );
        // Thu nhỏ rồi hết bị che (vẫn thu nhỏ): vẫn ẩn liên tục từ `restart`.
        state.set_minimized(true, clock.now());
        state.set_occluded(false, clock.now());
        assert_eq!(
            state.hidden_wakeup(MemoryPressure::Normal),
            Some(restart + HIDDEN_LONG)
        );
        clock.advance(Duration::from_millis(1));
        assert_eq!(state.memory_pressure(clock.now()), MemoryPressure::Hidden);
        // Hiện lại: `Normal` ngay.
        state.set_minimized(false, clock.now());
        assert_eq!(state.memory_pressure(clock.now()), MemoryPressure::Normal);
    }

    /// splitmix64 tự viết, hạt giống cố định (mô hình "ẩn lâu").
    struct HiddenRng(u64);

    impl HiddenRng {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }

        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }
    }

    /// Việc của `about_to_wait` với bộ hẹn giờ "ẩn lâu": trả về mốc thức của nó.
    type BeforeSleep = fn(&LoopState, &mut MemoryLedger, Instant) -> Option<Instant>;

    /// `about_to_wait` thật (`Runner::update_pressure`): đồng bộ (áp nếu đã quá hạn) rồi lấy mốc thức.
    fn real_before_sleep(
        state: &LoopState,
        memory: &mut MemoryLedger,
        now: Instant,
    ) -> Option<Instant> {
        state.sync_hidden(memory, now).wake_at
    }

    /// Đột biến tái hiện lỗi cũ: không áp trước khi ngủ, bỏ mốc khi mốc đã qua `now`.
    fn old_before_sleep(
        state: &LoopState,
        memory: &mut MemoryLedger,
        now: Instant,
    ) -> Option<Instant> {
        state
            .hidden_wakeup(memory.memory_pressure())
            .filter(|&at| at > now)
    }

    /// Độ phủ của một lần chạy mô hình, để chắc chuỗi ngẫu nhiên thật sự đi qua các nhánh khó.
    #[derive(Debug, Default)]
    struct HiddenCoverage {
        /// Số lần `Hidden` được áp.
        applied: u32,
        /// Số lần chính `about_to_wait` áp `Hidden` (mốc trôi qua giữa hai callback).
        applied_before_sleep: u32,
        /// Số lần hiện lại khi đang ẩn mà chưa áp.
        shown_before_expiry: u32,
    }

    /// Mô hình tham chiếu cho bộ hẹn giờ "ẩn lâu" với thời gian ảo: chuỗi ngẫu nhiên (hạt `seed`) gồm sự
    /// kiện che/thu nhỏ, `new_events` do sự kiện khác, `about_to_wait` và bước thời gian (kể cả khi
    /// vòng lặp đang thức, như app xử lý lâu), theo đúng thứ tự callback của `Runner`. Đang ngủ thì
    /// "hệ điều hành" thức vòng lặp ở mốc nó hẹn. Bất biến sau mọi bước, so với trạng thái ẩn tham
    /// chiếu (tính độc lập với `LoopState`):
    /// - vòng lặp đang ngủ, cửa sổ ẩn liên tục từ `t` mà `Hidden` chưa áp ⇒ có lịch thức
    ///   `≤ now + phần dư` (phần dư = `t + HIDDEN_LONG - now`, 0 nếu đã quá hạn);
    /// - `Hidden` đang áp ⇒ cửa sổ đã ẩn liên tục ít nhất `HIDDEN_LONG` (không áp sớm, không giữ sau
    ///   khi hiện lại);
    /// - vòng lặp không thức liên tục (lịch thức đã qua ngay sau khi vừa thức vì nó).
    ///
    /// `Err` mô tả bước vi phạm đầu tiên.
    fn run_hidden_model(
        seed: u64,
        steps: u32,
        before_sleep: BeforeSleep,
    ) -> Result<HiddenCoverage, String> {
        use crate::memory::MemoryPressure;
        use crate::runtime::loop_state::HIDDEN_LONG;
        let clock = crate::time::ManualClock::new();
        let mut memory = MemoryLedger::new();
        let mut state = LoopState::default();
        let mut rng = HiddenRng(seed);
        let mut coverage = HiddenCoverage::default();
        let (mut occluded, mut minimized) = (false, false);
        // Lúc bắt đầu ẩn liên tục theo mô hình tham chiếu.
        let mut ref_since: Option<Instant> = None;
        // `Some(wake)`: vòng lặp đang ngủ tới `wake` (`None` bên trong = ngủ hẳn). `None`: đang thức.
        let mut asleep: Option<Option<Instant>> = None;
        let sync = |state: &LoopState, memory: &mut MemoryLedger, coverage: &mut HiddenCoverage| {
            let changed = state.sync_hidden(memory, clock.now()).changed;
            if changed == Some(MemoryPressure::Hidden) {
                coverage.applied += 1;
            }
        };
        for step in 0..steps {
            match rng.below(8) {
                kind @ (0 | 1) => {
                    // Che/thu nhỏ đổi: winit thức vòng lặp (`new_events`) rồi phát `window_event`.
                    if asleep.take().is_some() {
                        sync(&state, &mut memory, &mut coverage);
                    }
                    let value = rng.below(2) == 0;
                    let now = clock.now();
                    if kind == 0 {
                        occluded = value;
                        state.set_occluded(value, now);
                    } else {
                        minimized = value;
                        state.set_minimized(value, now);
                    }
                    if occluded || minimized {
                        ref_since.get_or_insert(now);
                    } else {
                        if ref_since.is_some() && memory.memory_pressure() != MemoryPressure::Hidden
                        {
                            coverage.shown_before_expiry += 1;
                        }
                        ref_since = None;
                    }
                    sync(&state, &mut memory, &mut coverage);
                }
                2 => {
                    // Sự kiện khác (input, `wake`...): chỉ `new_events`.
                    if asleep.take().is_some() {
                        sync(&state, &mut memory, &mut coverage);
                    }
                }
                3 | 4 => {
                    // `about_to_wait` (chỉ khi đang thức): quyết định ngủ tới đâu.
                    if asleep.is_none() {
                        let before = memory.memory_pressure();
                        asleep = Some(before_sleep(&state, &mut memory, clock.now()));
                        if before != MemoryPressure::Hidden
                            && memory.memory_pressure() == MemoryPressure::Hidden
                        {
                            coverage.applied += 1;
                            coverage.applied_before_sleep += 1;
                        }
                    }
                }
                _ => {
                    // Thời gian trôi; nhiều bước quanh mốc `HIDDEN_LONG` để chạm biên.
                    let millis = [1, 1_000, 10_000, 29_999, 30_000, 30_001, 45_000];
                    let by = Duration::from_millis(millis[rng.below(7) as usize]);
                    let target = clock.now() + by;
                    let mut wakes = 0;
                    while let Some(Some(wake)) = asleep
                        && wake <= target
                    {
                        // Hệ điều hành thức vòng lặp ở mốc: `new_events` rồi `about_to_wait`.
                        let now = clock.now().max(wake);
                        clock.advance(now - clock.now());
                        sync(&state, &mut memory, &mut coverage);
                        asleep = Some(before_sleep(&state, &mut memory, now));
                        wakes += 1;
                        if wakes > 2 {
                            return Err(format!("seed {seed} bước {step}: vòng lặp thức liên tục"));
                        }
                    }
                    clock.advance(target - clock.now());
                }
            }
            let now = clock.now();
            let applied = memory.memory_pressure() == MemoryPressure::Hidden;
            if let (Some(since), Some(wake), false) = (ref_since, asleep, applied) {
                let remaining = (since + HIDDEN_LONG).saturating_duration_since(now);
                if !wake.is_some_and(|at| at <= now + remaining) {
                    return Err(format!(
                        "seed {seed} bước {step}: ẩn {:?} (phần dư {remaining:?}) mà chưa áp \
                         `Hidden` và lịch thức là {:?}",
                        now - since,
                        wake.map(|at| at.saturating_duration_since(now)),
                    ));
                }
            }
            if applied && !ref_since.is_some_and(|since| now - since >= HIDDEN_LONG) {
                return Err(format!(
                    "seed {seed} bước {step}: `Hidden` đang áp mà chưa ẩn đủ lâu"
                ));
            }
        }
        Ok(coverage)
    }

    /// Q8 "ẩn lâu", mô hình tham chiếu ngẫu nhiên: mọi thứ tự callback và bước thời gian (kể cả mốc
    /// trôi qua giữa `new_events` và `about_to_wait`) giữ bất biến của `run_hidden_model`.
    #[test]
    fn hidden_timer_never_leaves_an_expired_deadline_without_a_wakeup() {
        let mut total = HiddenCoverage::default();
        for seed in 0..64 {
            let coverage = run_hidden_model(seed, 2_000, real_before_sleep).unwrap();
            total.applied += coverage.applied;
            total.applied_before_sleep += coverage.applied_before_sleep;
            total.shown_before_expiry += coverage.shown_before_expiry;
        }
        assert!(total.applied > 0, "{total:?}");
        assert!(
            total.applied_before_sleep > 0,
            "chưa chạm mốc giữa hai callback: {total:?}"
        );
        assert!(total.shown_before_expiry > 0, "{total:?}");
    }

    /// Đột biến: `about_to_wait` cũ (không áp, bỏ mốc đã qua) phải bị mô hình bắt.
    #[test]
    fn hidden_timer_model_catches_the_old_about_to_wait() {
        let caught = (0..64).any(|seed| run_hidden_model(seed, 2_000, old_before_sleep).is_err());
        assert!(caught, "mô hình không bắt được lỗi cũ");
    }

    #[test]
    fn set_budget_is_recorded_as_a_command_and_stats_are_readable() {
        let mut text = match TextSystem::new() {
            Ok(text) => text,
            Err(_) => return,
        };
        let mut memory = MemoryLedger::new();
        let mut timers = Timers::default();
        let proxy = Proxy::new(NoWaker);
        let mut ctx = Context::new(&mut text, &mut memory, &mut timers, &proxy, Instant::now());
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
        let mut memory = MemoryLedger::new();
        let clock = crate::time::ManualClock::new();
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
            let mut ctx = Context::new(&mut text, &mut memory, &mut timers, &proxy, clock.now());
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
        let mut memory = MemoryLedger::new();
        let mut timers = Timers::default();
        let proxy = Proxy::new(NoWaker);
        let clock = crate::time::ManualClock::new();
        for event in events {
            let mut ctx = Context::new(&mut text, &mut memory, &mut timers, &proxy, clock.now());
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
            let (key, text) = real_key(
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
        let key = |state, text: Option<&str>| PlatformEvent::Key {
            key: Key::Character("a".into()),
            physical: PhysicalKey::KeyQ,
            state,
            repeat: false,
            modifiers: Modifiers::default(),
            text: text.map(str::to_owned),
        };
        assert_eq!(
            app.0,
            [
                key(ButtonState::Pressed, Some("a")),
                PlatformEvent::TextInput("a".into()),
                key(ButtonState::Released, None),
            ]
        );
    }

    /// `input::keyboard_events` cho một phím thật khi không có phím nào giữ từ trước.
    fn real_key(
        state: winit::event::ElementState,
        logical_key: &winit::keyboard::Key,
        physical_key: winit::keyboard::PhysicalKey,
        text: Option<&str>,
        repeat: bool,
        modifiers: Modifiers,
        dedup: &mut TextDedup,
    ) -> (PlatformEvent, Option<PlatformEvent>) {
        let input = input::KeyInput {
            state,
            logical_key,
            physical_key,
            text,
            repeat,
            is_synthetic: false,
        };
        let mut held = input::HeldKeys::for_platform();
        input::keyboard_events(input, modifiers, dedup, &mut held)
            .expect("phím thật luôn được phát")
    }

    #[test]
    fn composing_with_an_ime_forgets_keys_held_before_focus() {
        use winit::event::ElementState::Pressed;
        use winit::keyboard::{Key as WinitKey, KeyCode, PhysicalKey as WinitPhysical};
        for ime in [Ime::Preedit("a".into(), None), Ime::Commit("ấ".into())] {
            let mut dedup = TextDedup::default();
            // Như X11: không có cờ lặp để nhận ra lần nhấn mới.
            let mut held = input::HeldKeys::new(false);
            let a = WinitKey::Character("a".into());
            let press = |is_synthetic| input::KeyInput {
                state: Pressed,
                logical_key: &a,
                physical_key: WinitPhysical::Code(KeyCode::KeyA),
                text: Some("a"),
                repeat: false,
                is_synthetic,
            };
            let none = Modifiers::default();
            for is_synthetic in [true, false] {
                let events =
                    input::keyboard_events(press(is_synthetic), none, &mut dedup, &mut held);
                assert!(events.is_none(), "{is_synthetic} {events:?}");
            }
            assert!(ime_event(ime, &mut dedup, &mut held).is_some());
            // Lần nhả bị nuốt trong lúc soạn; lần nhấn mới vẫn phải gõ được.
            let events = input::keyboard_events(press(false), none, &mut dedup, &mut held);
            assert!(matches!(events, Some((_, Some(_)))), "{events:?}");
        }
    }

    /// Một bước của đường cửa sổ: một `KeyboardInput` (trạng thái, phím logic, `KeyEvent.text`) hoặc
    /// một `Ime::Commit`.
    enum WinitStep {
        Key(
            winit::event::ElementState,
            winit::keyboard::Key,
            Option<&'static str>,
        ),
        Commit(&'static str),
    }

    /// Chạy `steps` qua ĐÚNG hai hàm mà `Runner::window_event` dùng (`input::keyboard_events`,
    /// `ime_commit_event`) với một `TextDedup` chung, giao cho app; trả các sự kiện app nhận.
    fn window_path(steps: Vec<WinitStep>) -> Vec<PlatformEvent> {
        use winit::keyboard::{KeyCode, PhysicalKey as WinitPhysical};
        let mut dedup = TextDedup::default();
        let mut app = Recorder::default();
        for step in steps {
            let events: Vec<PlatformEvent> = match step {
                WinitStep::Key(state, logical, text) => {
                    let (key, text) = real_key(
                        state,
                        &logical,
                        WinitPhysical::Code(KeyCode::KeyE),
                        text,
                        false,
                        Modifiers::default(),
                        &mut dedup,
                    );
                    std::iter::once(key).chain(text).collect()
                }
                WinitStep::Commit(text) => ime_commit_event(&mut dedup, text.to_owned())
                    .into_iter()
                    .collect(),
            };
            deliver(&mut app, events);
        }
        app.0
    }

    /// Nguồn của từng `TextInput` theo quy tắc ở tài liệu `PlatformEvent::TextInput`: `true` nếu là
    /// chữ của phím (ngay sau `Key` có `text` bằng nó), `false` nếu độc lập.
    fn text_sources(events: &[PlatformEvent]) -> Vec<(String, bool)> {
        let mut announced: Option<String> = None;
        let mut out = Vec::new();
        for event in events {
            match event {
                PlatformEvent::Key { text, .. } => announced.clone_from(text),
                PlatformEvent::TextInput(text) => {
                    let from_key = announced.take().as_ref() == Some(text);
                    out.push((text.clone(), from_key));
                }
                _ => announced = None,
            }
        }
        out
    }

    fn winit_key_event(logical: &Key, state: ButtonState, text: Option<&str>) -> PlatformEvent {
        let event = PlatformEvent::key_with_physical(
            logical.clone(),
            PhysicalKey::KeyE,
            state,
            false,
            Modifiers::default(),
        );
        match text {
            Some(text) => event.with_text(text),
            None => event,
        }
    }

    #[test]
    fn ime_commit_right_after_a_textless_ime_key_is_independent_text() {
        use winit::event::ElementState::{Pressed, Released};
        use winit::keyboard::{Key as WinitKey, NamedKey as WinitNamed};
        // Kịch bản của Codex u6-r4: phím chốt chữ tới dưới dạng `VK_PROCESSKEY` (không chữ), rồi
        // `Ime::Commit("ấ")` tới NGAY SAU. Lần nhấn báo `text: None`, nên commit là văn bản độc lập.
        let process = || WinitKey::Named(WinitNamed::Process);
        let events = window_path(vec![
            WinitStep::Key(Pressed, process(), None),
            WinitStep::Commit("ấ"),
            WinitStep::Key(Released, process(), None),
        ]);
        assert_eq!(
            events,
            [
                winit_key_event(&Key::Unidentified, ButtonState::Pressed, None),
                PlatformEvent::TextInput("ấ".into()),
                winit_key_event(&Key::Unidentified, ButtonState::Released, None),
            ]
        );
        assert_eq!(text_sources(&events), [("ấ".to_owned(), false)]);
    }

    #[test]
    fn key_text_then_the_same_ime_commit_arrives_once_from_the_key() {
        use winit::event::ElementState::{Pressed, Released};
        use winit::keyboard::Key as WinitKey;
        let e = || WinitKey::Character("ê".into());
        let ch = Key::Character("ê".into());
        // `KeyEvent.text` tới trước, commit cùng chuỗi ngay sau: commit bị bỏ (TextDedup), chữ có
        // nguồn là phím.
        let events = window_path(vec![
            WinitStep::Key(Pressed, e(), Some("ê")),
            WinitStep::Commit("ê"),
            WinitStep::Key(Released, e(), None),
        ]);
        assert_eq!(
            events,
            [
                winit_key_event(&ch, ButtonState::Pressed, Some("ê")),
                PlatformEvent::TextInput("ê".into()),
                winit_key_event(&ch, ButtonState::Released, None),
            ]
        );
        assert_eq!(text_sources(&events), [("ê".to_owned(), true)]);
    }

    #[test]
    fn ime_commit_then_the_same_key_text_arrives_once_as_independent_text() {
        use winit::event::ElementState::{Pressed, Released};
        use winit::keyboard::Key as WinitKey;
        let e = || WinitKey::Character("ê".into());
        let ch = Key::Character("ê".into());
        // Thứ tự ngược: commit tới trước, `KeyEvent.text` cùng chuỗi ngay sau bị bỏ, và lần nhấn báo
        // `text: None` (không có `TextInput` nào của nó), nên chữ duy nhất là văn bản độc lập.
        let events = window_path(vec![
            WinitStep::Commit("ê"),
            WinitStep::Key(Pressed, e(), Some("ê")),
            WinitStep::Key(Released, e(), None),
        ]);
        assert_eq!(
            events,
            [
                PlatformEvent::TextInput("ê".into()),
                winit_key_event(&ch, ButtonState::Pressed, None),
                winit_key_event(&ch, ButtonState::Released, None),
            ]
        );
        assert_eq!(text_sources(&events), [("ê".to_owned(), false)]);
    }

    #[test]
    fn a_different_ime_commit_right_after_key_text_is_independent_text() {
        use winit::event::ElementState::Pressed;
        use winit::keyboard::Key as WinitKey;
        // Chuỗi khác nhau thì không phải trùng: cả hai tới, chữ của phím rồi commit độc lập.
        let events = window_path(vec![
            WinitStep::Key(Pressed, WinitKey::Character("a".into()), Some("a")),
            WinitStep::Commit("ấ"),
        ]);
        assert_eq!(
            text_sources(&events),
            [("a".to_owned(), true), ("ấ".to_owned(), false)]
        );
    }

    #[test]
    fn repeated_key_text_then_the_same_commit_keeps_both_keys_and_drops_the_commit() {
        use winit::event::ElementState::Pressed;
        use winit::keyboard::{Key as WinitKey, KeyCode, PhysicalKey as WinitPhysical};
        // Giữ phím "a" (lặp cùng nguồn: không trùng), rồi commit "a": commit bị bỏ.
        let mut dedup = TextDedup::default();
        let a = WinitKey::Character("a".into());
        let mut events = Vec::new();
        for repeat in [false, true] {
            let (key, text) = real_key(
                Pressed,
                &a,
                WinitPhysical::Code(KeyCode::KeyA),
                Some("a"),
                repeat,
                Modifiers::default(),
                &mut dedup,
            );
            events.push(key);
            events.extend(text);
        }
        events.extend(ime_commit_event(&mut dedup, "a".into()));
        assert_eq!(
            text_sources(&events),
            [("a".to_owned(), true), ("a".to_owned(), true)]
        );
        assert_eq!(events.len(), 4, "{events:?}");
    }

    #[test]
    fn shortcut_text_never_reaches_the_app() {
        use winit::event::ElementState::Pressed;
        use winit::keyboard::{Key as WinitKey, KeyCode, PhysicalKey as WinitPhysical};
        // Ctrl, Logo và Alt (trừ macOS) là phím tắt: lần nhấn `text: None`, không `TextInput`. Ctrl+Alt là
        // AltGr: giữ chữ. Trên bố cục có AltGr, winit bỏ cả Ctrl và Alt: ca `none`.
        // Cùng bộ lọc mà `InputScript::push` dùng (`key_text_allowed`).
        let none = Modifiers::default();
        let ctrl = Modifiers { ctrl: true, ..none };
        let logo = Modifiers { logo: true, ..none };
        let altgr = Modifiers { alt: true, ..ctrl };
        let alt = Modifiers { alt: true, ..none };
        let shift_alt = Modifiers { shift: true, ..alt };
        let macos = cfg!(target_os = "macos");
        for (modifiers, text, expected) in [
            (ctrl, "c", None),
            (logo, "a", None),
            (alt, "f", macos.then_some("f")),
            (shift_alt, "F", macos.then_some("F")),
            (altgr, "€", Some("€")),
            (none, "€", Some("€")),
            (none, "a", Some("a")),
        ] {
            let mut dedup = TextDedup::default();
            let (key, input) = real_key(
                Pressed,
                &WinitKey::Character(text.into()),
                WinitPhysical::Code(KeyCode::KeyC),
                Some(text),
                false,
                modifiers,
                &mut dedup,
            );
            let PlatformEvent::Key { text: reported, .. } = &key else {
                panic!("{key:?}");
            };
            assert_eq!(reported.as_deref(), expected, "{modifiers:?}");
            assert_eq!(
                input,
                expected.map(|t| PlatformEvent::TextInput(t.into())),
                "{modifiers:?}"
            );
            assert_eq!(
                crate::runtime::input::key_text_allowed(text, modifiers),
                expected.is_some()
            );
        }
    }

    /// Bộ kiểm văn bản của headless (`InputScript::check_text`) nhận ĐÚNG những chuỗi mà đường cửa
    /// sổ có thể phát, không hơn không kém. Vét cạn mọi chuỗi winit tới 6 bước (nhấn "a" có chữ, phím
    /// IME không chữ, nhả, commit "a", commit "ấ") qua đúng hai hàm của `Runner::window_event`, rồi
    /// mọi kịch bản tới 4 sự kiện cùng mốc.
    ///
    /// Mỗi sự kiện kịch bản là MỘT sự kiện nền tảng mà app nhận; commit bị nuốt không tới app nên
    /// không có trong kịch bản, và kịch bản không ngầm chứa nó. Vì vậy chỉ đối chiếu các chuỗi winit
    /// không có commit bị nuốt. Không có nó, mỗi bước phát ít nhất một sự kiện, nên 4 bước là đủ cho
    /// kịch bản 4 sự kiện. (Có nó thì `K(a, a)`, `TI(a)`, `C(a)` phát được khi IME commit "a" hai
    /// lần, lần đầu bị nuốt; headless từ chối kịch bản đó theo quy tắc (b): người viết tưởng commit
    /// đầu được phát.)
    #[test]
    fn headless_text_checks_accept_exactly_what_the_window_path_emits() {
        use crate::headless::InputScript;
        use std::collections::HashSet;
        use std::time::Duration;
        use winit::event::ElementState::{Pressed, Released};
        use winit::keyboard::{
            Key as WinitKey, KeyCode, NamedKey as WinitNamed, PhysicalKey as WinitPhysical,
        };

        /// Một sự kiện app nhận, kèm nguồn thật (chữ của phím hay commit).
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        enum Tok {
            /// Nhấn có `text: Some("a")`.
            KeyA,
            /// Nhấn có `text: None`.
            KeyNone,
            Release,
            /// `TextInput("a")` là chữ của phím (trong kịch bản: thêm bằng `with`).
            TextA,
            /// `TextInput("a")` từ commit (trong kịch bản: `with_ime_commit`).
            CommitA,
            /// `TextInput("ấ")` từ commit.
            CommitB,
        }
        const ALL: [Tok; 6] = [
            Tok::KeyA,
            Tok::KeyNone,
            Tok::Release,
            Tok::TextA,
            Tok::CommitA,
            Tok::CommitB,
        ];
        const MAX_SCRIPT: usize = 4;

        let mut emitted: HashSet<Vec<Tok>> = HashSet::new();
        for len in 0..=MAX_SCRIPT as u32 {
            'sequence: for code in 0..5usize.pow(len) {
                let mut dedup = TextDedup::default();
                let mut out = Vec::new();
                let mut rest = code;
                for _ in 0..len {
                    let step = rest % 5;
                    rest /= 5;
                    let (state, logical, text) = match step {
                        0 => (Pressed, WinitKey::Character("a".into()), Some("a")),
                        1 => (Pressed, WinitKey::Named(WinitNamed::Process), None),
                        2 => (Released, WinitKey::Character("a".into()), None),
                        _ => {
                            let commit = if step == 3 { "a" } else { "ấ" };
                            let Some(event) = ime_commit_event(&mut dedup, commit.to_owned())
                            else {
                                // Commit bị nuốt: không có sự kiện kịch bản nào ứng với nó.
                                continue 'sequence;
                            };
                            assert_eq!(event, PlatformEvent::TextInput(commit.into()));
                            out.push(if step == 3 {
                                Tok::CommitA
                            } else {
                                Tok::CommitB
                            });
                            continue;
                        }
                    };
                    let (key, text) = real_key(
                        state,
                        &logical,
                        WinitPhysical::Code(KeyCode::KeyA),
                        text,
                        false,
                        Modifiers::default(),
                        &mut dedup,
                    );
                    out.push(match key {
                        PlatformEvent::Key {
                            state: ButtonState::Released,
                            ..
                        } => Tok::Release,
                        PlatformEvent::Key { text: Some(t), .. } => {
                            assert_eq!(t, "a");
                            Tok::KeyA
                        }
                        PlatformEvent::Key { text: None, .. } => Tok::KeyNone,
                        other => panic!("{other:?}"),
                    });
                    if let Some(text) = text {
                        assert_eq!(text, PlatformEvent::TextInput("a".into()));
                        out.push(Tok::TextA);
                    }
                }
                if out.len() <= MAX_SCRIPT {
                    emitted.insert(out);
                }
            }
        }

        // Kịch bản cùng mốc từ một chuỗi ký hiệu. `TextInput` trần không ngay sau lần nhấn báo nó là
        // văn bản độc lập: trên đường cửa sổ chỉ có thể là commit, nên đối chiếu như `CommitA`.
        let script_of = |toks: &[Tok]| {
            let mut script = InputScript::new();
            let key = |state| {
                PlatformEvent::key(
                    Key::Character("a".into()),
                    state,
                    false,
                    Modifiers::default(),
                )
            };
            for tok in toks {
                script = match tok {
                    Tok::KeyA => {
                        script.with(Duration::ZERO, key(ButtonState::Pressed).with_text("a"))
                    }
                    Tok::KeyNone => script.with(Duration::ZERO, key(ButtonState::Pressed)),
                    Tok::Release => script.with(Duration::ZERO, key(ButtonState::Released)),
                    Tok::TextA => script.with(Duration::ZERO, PlatformEvent::TextInput("a".into())),
                    Tok::CommitA => script.with_ime_commit(Duration::ZERO, "a"),
                    Tok::CommitB => script.with_ime_commit(Duration::ZERO, "ấ"),
                }
                .unwrap();
            }
            script
        };
        let as_emitted = |toks: &[Tok]| {
            let mut out = Vec::new();
            let mut i = 0;
            while let Some(&tok) = toks.get(i) {
                if tok == Tok::KeyA && toks.get(i + 1) == Some(&Tok::TextA) {
                    out.extend([Tok::KeyA, Tok::TextA]);
                    i += 2;
                    continue;
                }
                out.push(if tok == Tok::TextA { Tok::CommitA } else { tok });
                i += 1;
            }
            out
        };
        let mut checked = 0;
        let mut accepted = 0;
        let mut candidates: Vec<Vec<Tok>> = vec![Vec::new()];
        for _ in 0..MAX_SCRIPT {
            let longer: Vec<Vec<Tok>> = candidates
                .iter()
                .filter(|c| c.len() == candidates.last().map_or(0, Vec::len))
                .flat_map(|c| {
                    ALL.iter().map(move |t| {
                        let mut next = c.clone();
                        next.push(*t);
                        next
                    })
                })
                .collect();
            candidates.extend(longer);
        }
        for toks in &candidates {
            let ok = script_of(toks).check_text().is_ok();
            let possible = emitted.contains(&as_emitted(toks));
            assert_eq!(
                ok, possible,
                "kịch bản {toks:?}: headless nhận = {ok}, đường cửa sổ phát được = {possible}"
            );
            checked += 1;
            accepted += usize::from(ok);
        }
        // 1 + 6 + 36 + 216 + 1296 kịch bản; cả hai phía đều không tầm thường (riêng các chuỗi chỉ
        // gồm nhấn không chữ, nhả và commit "ấ" đã là 121 kịch bản hợp lệ).
        assert_eq!(checked, 1555);
        assert!(accepted > 100 && checked - accepted > 100, "{accepted}");
    }

    /// Như `headless_text_checks_accept_exactly_what_the_window_path_emits` nhưng với phím bổ trợ và
    /// loại phím: lần nhấn `text: None` chỉ có thể đưa `TextDedup` về rỗng nếu chữ của nó qua được bộ lọc
    /// chữ (đường cửa sổ gọi `accept_key` SAU bộ lọc). Ctrl+C, Logo và mũi tên giữ trạng thái; AltGr
    /// (Ctrl+Alt) và phím thường có chữ bị bỏ thì làm trạng thái về rỗng; phím nhả luôn làm về rỗng.
    #[test]
    fn headless_text_checks_follow_the_window_path_through_shortcuts_and_non_text_keys() {
        use crate::headless::InputScript;
        use crate::runtime::input::NamedKey;
        use std::collections::HashSet;
        use std::time::Duration;
        use winit::event::ElementState::{Pressed, Released};
        use winit::keyboard::{
            Key as WinitKey, KeyCode, NamedKey as WinitNamed, PhysicalKey as WinitPhysical,
        };

        /// Một sự kiện (hay cặp `Key` có chữ + `TextInput`) mà app nhận.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        enum Tok {
            /// Nhấn "a" không phím bổ trợ, có chữ (cặp).
            KeyA,
            /// Nhấn "a" không phím bổ trợ, `text: None`.
            NoneA,
            /// Ctrl+C, `text: None`.
            CtrlC,
            /// Logo+"a", `text: None`.
            LogoA,
            /// AltGr (Ctrl+Alt) + "a", có chữ (cặp).
            AltGrA,
            /// AltGr + "a", `text: None`.
            AltGrNone,
            /// Mũi tên trái, `text: None`.
            Arrow,
            Release,
            /// `TextInput("a")` từ commit.
            CommitA,
        }
        const ALL: [Tok; 9] = [
            Tok::KeyA,
            Tok::NoneA,
            Tok::CtrlC,
            Tok::LogoA,
            Tok::AltGrA,
            Tok::AltGrNone,
            Tok::Arrow,
            Tok::Release,
            Tok::CommitA,
        ];
        const MAX: usize = 4;
        let none = Modifiers::default();
        let ctrl = Modifiers { ctrl: true, ..none };
        let logo = Modifiers { logo: true, ..none };
        let altgr = Modifiers { alt: true, ..ctrl };

        // Đường cửa sổ: chín bước winit, mỗi bước ra đúng một `Tok` (hoặc commit bị nuốt).
        let mut emitted: HashSet<Vec<Tok>> = HashSet::new();
        let steps = 9usize;
        for len in 0..=MAX as u32 {
            'sequence: for code in 0..steps.pow(len) {
                let mut dedup = TextDedup::default();
                let mut out = Vec::new();
                let mut rest = code;
                for _ in 0..len {
                    let step = rest % steps;
                    rest /= steps;
                    let a = || WinitKey::Character("a".into());
                    let (state, logical, text, modifiers) = match step {
                        0 => (Pressed, a(), Some("a"), none),
                        1 => (Pressed, a(), None, none),
                        2 => (Pressed, WinitKey::Character("c".into()), Some("c"), ctrl),
                        3 => (Pressed, a(), Some("a"), logo),
                        4 => (Pressed, a(), Some("a"), altgr),
                        5 => (Pressed, a(), None, altgr),
                        6 => (Pressed, WinitKey::Named(WinitNamed::ArrowLeft), None, none),
                        7 => (Released, a(), None, none),
                        _ => {
                            let Some(event) = ime_commit_event(&mut dedup, "a".to_owned()) else {
                                continue 'sequence;
                            };
                            assert_eq!(event, PlatformEvent::TextInput("a".into()));
                            out.push(Tok::CommitA);
                            continue;
                        }
                    };
                    let (key, input) = real_key(
                        state,
                        &logical,
                        WinitPhysical::Code(KeyCode::KeyA),
                        text,
                        false,
                        modifiers,
                        &mut dedup,
                    );
                    let PlatformEvent::Key {
                        key: logical,
                        state,
                        modifiers,
                        text,
                        ..
                    } = key
                    else {
                        panic!("{key:?}");
                    };
                    assert_eq!(
                        input,
                        text.as_ref().map(|t| PlatformEvent::TextInput(t.clone()))
                    );
                    out.push(match (state, logical, modifiers, text.is_some()) {
                        (ButtonState::Released, ..) => Tok::Release,
                        (_, Key::Named(NamedKey::ArrowLeft), ..) => Tok::Arrow,
                        (_, _, m, _) if m == logo => Tok::LogoA,
                        (_, _, m, _) if m == ctrl => Tok::CtrlC,
                        (_, _, m, true) if m == altgr => Tok::AltGrA,
                        (_, _, m, false) if m == altgr => Tok::AltGrNone,
                        (_, _, _, true) => Tok::KeyA,
                        (_, _, _, false) => Tok::NoneA,
                    });
                }
                emitted.insert(out);
            }
        }

        let script_of = |toks: &[Tok]| {
            let mut script = InputScript::new();
            let press = |key: Key, modifiers| {
                PlatformEvent::key(key, ButtonState::Pressed, false, modifiers)
            };
            let character = |c: &str| Key::Character(c.into());
            let at = Duration::ZERO;
            for tok in toks {
                script = match tok {
                    Tok::KeyA | Tok::AltGrA => {
                        let modifiers = if *tok == Tok::KeyA { none } else { altgr };
                        script
                            .with(at, press(character("a"), modifiers).with_text("a"))
                            .and_then(|s| s.with(at, PlatformEvent::TextInput("a".into())))
                    }
                    Tok::NoneA => script.with(at, press(character("a"), none)),
                    Tok::CtrlC => script.with(at, press(character("c"), ctrl)),
                    Tok::LogoA => script.with(at, press(character("a"), logo)),
                    Tok::AltGrNone => script.with(at, press(character("a"), altgr)),
                    Tok::Arrow => script.with(at, press(Key::Named(NamedKey::ArrowLeft), none)),
                    Tok::Release => script.with(
                        at,
                        PlatformEvent::key(character("a"), ButtonState::Released, false, none),
                    ),
                    Tok::CommitA => script.with_ime_commit(at, "a"),
                }
                .unwrap();
            }
            script
        };

        let mut candidates: Vec<Vec<Tok>> = vec![Vec::new()];
        let mut frontier = candidates.clone();
        for _ in 0..MAX {
            frontier = frontier
                .iter()
                .flat_map(|c| {
                    ALL.iter().map(move |t| {
                        let mut next = c.clone();
                        next.push(*t);
                        next
                    })
                })
                .collect();
            candidates.extend(frontier.iter().cloned());
        }
        let mut accepted = 0;
        for toks in &candidates {
            let ok = script_of(toks).check_text().is_ok();
            let possible = emitted.contains(toks);
            assert_eq!(
                ok, possible,
                "kịch bản {toks:?}: headless nhận = {ok}, đường cửa sổ phát được = {possible}"
            );
            accepted += usize::from(ok);
        }
        assert_eq!(candidates.len(), 1 + 9 + 81 + 729 + 6561);
        assert!(
            accepted > 1000 && candidates.len() - accepted > 1000,
            "{accepted}"
        );

        // Ca báo cáo: commit "a", một lần nhấn `text: None`, rồi "a" có chữ.
        let after_commit = |between: Tok| {
            script_of(&[Tok::CommitA, between, Tok::KeyA])
                .check_text()
                .is_ok()
        };
        for kept in [Tok::CtrlC, Tok::LogoA, Tok::Arrow] {
            assert!(
                !after_commit(kept),
                "{kept:?} giữ trạng thái: chữ 'a' bị bỏ"
            );
        }
        for reset in [Tok::AltGrNone, Tok::NoneA, Tok::Release] {
            assert!(after_commit(reset), "{reset:?} đưa trạng thái về rỗng");
        }
    }
}
