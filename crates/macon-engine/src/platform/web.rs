//! Cửa sổ trên trình duyệt (ADR 0018 E-W1, chỉ `wasm32`): gắn vào một `<canvas>` có sẵn trong trang, chạy vòng lặp của
//! trình duyệt, báo trạng thái ra trang, và dừng theo lời của trang. Kiểu của `web-sys` lấy qua `wgpu` (cùng bản mà `wgpu` và `winit` dùng).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Once;

use wgpu::web_sys::js_sys::Reflect;
use wgpu::web_sys::wasm_bindgen::JsCast;
use wgpu::web_sys::wasm_bindgen::closure::Closure;
use wgpu::web_sys::{self, HtmlCanvasElement, WheelEvent};
use winit::event_loop::{ControlFlow, EventLoop};
use winit::platform::web::{EventLoopExtWebSys, WindowAttributesExtWebSys, WindowExtWebSys};
use winit::window::Window;

use super::{App, Runner, WindowConfig};
use crate::error::Error;
use crate::platform::page::{
    Wheel, WheelQueue, end_state, event_loop_error, may_write_start_error, panic_may_report,
    touch_action,
};
use crate::runtime::scheduler::Proxy;
use crate::text::TextSystem;

/// Thuộc tính của canvas mà trang đọc được trạng thái của ứng dụng.
const STATE: &str = "data-macon-state";
/// Thuộc tính của canvas mang thông điệp lỗi khi trạng thái là `failed`.
const ERROR: &str = "data-macon-error";

thread_local! {
    /// Lần chạy còn sống: id canvas của nó, và đường đưa lời xin dừng vào vòng lặp. `winit` chỉ cho một vòng lặp mỗi module wasm.
    static RUNNING: RefCell<Option<(String, Proxy)>> = const { RefCell::new(None) };
    /// Id canvas mà móc panic ghi lỗi lên: của lần chạy gần nhất.
    static PANIC_CANVAS: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Runs `app` on the page's `<canvas id="canvas_id">`, drawing with WebGPU. `wasm32` only.
/// **Experimental**: may change in a later release. Only start-up and the first scene have been tried, in Chrome on Windows.
///
/// Returns at once; the loop then runs on browser events until the `App` calls `exit` or the page calls [`stop_on_canvas`].
/// The GPU is requested asynchronously: the `App` receives its first event (`Resized`) once the GPU is ready, and page events
/// before that are dropped. `config.size` sets the CSS size of the canvas (in its `style`; a page that wants its own layout
/// overrides it with `!important`), `config.title` becomes the `alt` attribute; `config.frame`, `config.min_size`,
/// `config.resizable` and `config.icon` have no effect.
///
/// The page watches the `data-macon-state` attribute of the canvas: `starting`, then `ready` or `failed` (with
/// `data-macon-error`), and `stopped` once the application has ended and has been dropped. `failed` is never replaced by
/// `stopped`. Errors are also written to the browser console. A GPU request that the browser does not answer within 30
/// seconds is `failed`. A panic of the `App` or the engine is `failed` too: the first call installs a panic hook
/// (`std::panic::set_hook`) for the whole wasm module, which then calls the hook that was there before; an `App` that later
/// installs its own hook without calling the previous one loses this. After a panic the page must be reloaded: no
/// application can be stopped or started in that module any more. An error returned by this function is also written as
/// `failed`, unless the canvas carries the state of an application that is still alive. The text in `data-macon-error` is for
/// people; page code should not parse it. The page must ignore unknown values of `data-macon-state`.
///
/// One wasm module runs one canvas at a time. To run again, on the same canvas or another one, wait for `stopped`.
///
/// GPU loss: the engine requests a new device, also asynchronously, and reports it as on native (`GpuRestored`,
/// `GpuUnavailable`); `data-macon-state` stays `ready` and the recovery log goes to the console. A page that enters the
/// back/forward cache stops drawing; when it returns, the `App` receives `Resized` and drawing continues.
///
/// Touch: the first finger acts as the primary mouse button; two fingers can pinch after [`WindowConfig::with_pinch`]. So that the browser does not take a drag as a page scroll, the
/// canvas gets `touch-action: none`, unless its `style` attribute already sets `touch-action` (a value from a stylesheet is
/// overridden). Not available on the web yet: system fonts (load one with `Context::load_font` before drawing text), IME,
/// clipboard. A GPU error of one frame is reported on the next frame, not on that frame.
///
/// # Errors
/// `Error::InvalidSize` if `config.min_size` or `config.icon` is invalid (see [`WindowConfig`]); `Error::Window` if the page
/// has no canvas with that id; `Error::EventLoop` if an application of this module is still running or stopping. Errors while
/// creating the GPU (including no answer) come after the function has returned, so they are only on the page and in the console.
pub fn run_on_canvas(
    canvas_id: &str,
    config: WindowConfig,
    app: impl App + 'static,
) -> Result<(), Error> {
    let started = start(canvas_id, config, app);
    if let Err(error) = &started {
        // Trạng thái của một lần chạy còn sống trên chính canvas này: không đè lên nó.
        let canvas = find_canvas(canvas_id)
            .ok()
            .filter(|canvas| may_write_start_error(canvas.get_attribute(STATE).as_deref()));
        failed(canvas.as_ref(), error);
    }
    started
}

fn start(canvas_id: &str, config: WindowConfig, app: impl App + 'static) -> Result<(), Error> {
    config.check()?;
    let canvas = find_canvas(canvas_id)?;
    let event_loop = EventLoop::new().map_err(|e| event_loop_error(&e))?;
    // Sau `EventLoop::new`: lần gọi thứ hai khi ứng dụng còn chạy dừng ở đó, không đụng tới id của lần chạy ấy.
    PANIC_CANVAS.set(canvas_id.to_owned());
    watch_panics();
    event_loop.set_control_flow(ControlFlow::Wait);
    let attributes = Window::default_attributes().with_canvas(Some(canvas.clone()));
    // Trình duyệt không cho đọc font hệ thống (ADR 0018 QĐ-6).
    let text = TextSystem::deterministic();
    let mut runner = Runner::new(&event_loop, attributes, config, app, text)?;
    keep_gestures(&canvas);
    runner.wheel = Some(WheelPosition::watch(&canvas));
    runner._ended = Some(Ended(canvas.clone()));
    runner.canvas = Some(canvas);
    // TRƯỚC `spawn_app`: nó chạy `resumed` ngay trong lời gọi, và ứng dụng có thể đã kết thúc ở đó.
    RUNNING.set(Some((canvas_id.to_owned(), runner.proxy.clone())));
    event_loop.spawn_app(runner);
    Ok(())
}

/// Stops the application that [`run_on_canvas`] started on `<canvas id="canvas_id">` and releases its GPU device. `wasm32`
/// only. **Experimental**: may change in a later release.
///
/// Returns at once. Before the page calls `run_on_canvas` again it must wait until `data-macon-state` on the canvas is
/// `stopped`, or `failed` if the application had failed. The application receives [`PlatformEvent::CloseRequested`] as its
/// last event, whether or not it calls `exit`, and is then dropped; it cannot refuse. An application whose first GPU request
/// is still pending receives nothing, and the canvas goes from `starting` to `stopped` without `ready`. A pending GPU request
/// is waited for, up to 30 seconds, so that its device can be destroyed.
///
/// The page may remove the canvas before or after this call, and may call this from a function that the application calls. A
/// canvas that leaves the page without this call is noticed after 5 to 10 seconds and stopped in the same way; to use that
/// canvas again, wait for `stopped` and call `run_on_canvas` again. A manual check or a test that waits a fixed time should
/// allow 12 seconds. A canvas that is only hidden keeps running.
///
/// The `style`, `alt`, `tabindex` and `touch-action` values that the engine set on the canvas stay, and what the canvas shows
/// afterwards is up to the browser. The memory of the wasm module is reused by the next application but never shrinks.
///
/// Returns `true` if such an application is running or already stopping; calling again is harmless. Returns `false` if there
/// is none, including after a panic, when only reloading the page helps.
///
/// [`PlatformEvent::CloseRequested`]: super::PlatformEvent::CloseRequested
pub fn stop_on_canvas(canvas_id: &str) -> bool {
    // Chép ra khỏi `RefCell` trước khi gọi vào vòng lặp.
    let proxy = RUNNING.with_borrow(|running| {
        let (id, proxy) = running.as_ref()?;
        (id == canvas_id).then(|| proxy.clone())
    });
    let Some(proxy) = proxy else {
        return false;
    };
    // `Err`: vòng lặp đang thoát.
    let _ = proxy.stop();
    true
}

/// Bị thả sau mọi thứ khác của ứng dụng (trường cuối của `Runner`): báo trang rằng canvas dùng lại được. Không ghi ở
/// `ApplicationHandler::exiting`, vì `App::drop` chạy sau đó còn có thể panic.
pub(super) struct Ended(HtmlCanvasElement);

impl Drop for Ended {
    fn drop(&mut self) {
        drop(RUNNING.take());
        if let Some(state) = end_state(self.0.get_attribute(STATE).as_deref()) {
            set_state(&self.0, state);
        }
    }
}

fn find_canvas(id: &str) -> Result<HtmlCanvasElement, Error> {
    web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id(id))
        .and_then(|element| element.dyn_into().ok())
        .ok_or_else(|| Error::Window(format!("the page has no <canvas id=\"{id}\">")))
}

/// Không có `touch-action: none`, trình duyệt coi cú kéo ngón là cuộn hay thu phóng trang và huỷ con trỏ giữa chừng.
fn keep_gestures(canvas: &HtmlCanvasElement) {
    let style = canvas.style();
    let inline = style.get_property_value("touch-action").unwrap_or_default();
    if let Some(value) = touch_action(&inline) {
        // Tên và giá trị là hằng hợp lệ nên lời gọi không lỗi.
        let _ = style.set_property("touch-action", value);
    }
}

/// Nghe `wheel` của canvas để biết con trỏ ở đâu lúc cuộn, và lần cuộn có phải cú chụm không. Phải gắn trước khi winit tạo cửa sổ: trình duyệt gọi các hàm nghe
/// theo thứ tự gắn, nên chỗ mới có sẵn khi `WindowEvent::MouseWheel` của cùng sự kiện tới. Thả ra thì gỡ hàm nghe.
pub(super) struct WheelPosition {
    canvas: HtmlCanvasElement,
    queue: Rc<RefCell<WheelQueue>>,
    listener: Closure<dyn FnMut(WheelEvent)>,
}

impl WheelPosition {
    fn watch(canvas: &HtmlCanvasElement) -> Self {
        let queue = Rc::new(RefCell::new(WheelQueue::default()));
        let heard = Rc::clone(&queue);
        let listener = Closure::<dyn FnMut(WheelEvent)>::new(move |event: WheelEvent| {
            // Đọc độ cuộn TRƯỚC `delta_mode`: Firefox đổi đơn vị từ pixel sang dòng nếu `deltaMode` được hỏi trước, và winit
            // đọc cùng sự kiện này ngay sau đây.
            let _ = (event.delta_x(), event.delta_y());
            let wheel = Wheel {
                at: offset(&event),
                ctrl: event.ctrl_key(),
            };
            heard.borrow_mut().heard(event.delta_mode(), wheel);
        });
        // Tên sự kiện và hàm nghe hợp lệ nên lời gọi không lỗi.
        let _ = canvas.add_event_listener_with_callback("wheel", listener.as_ref().unchecked_ref());
        Self {
            canvas: canvas.clone(),
            queue,
            listener,
        }
    }

    /// Lần cuộn mà winit đang chuyển (chỗ tính bằng pixel CSS, gốc ở góc canvas). Gọi đúng một lần cho mỗi `WindowEvent::MouseWheel`.
    pub(super) fn next(&self) -> Wheel {
        self.queue.borrow_mut().next()
    }
}

impl Drop for WheelPosition {
    fn drop(&mut self) {
        let listener = self.listener.as_ref().unchecked_ref();
        let _ = self
            .canvas
            .remove_event_listener_with_callback("wheel", listener);
    }
}

/// `offsetX`, `offsetY` nguyên phần lẻ, như winit đọc cho `CursorMoved`; hàm có sẵn của `web-sys` làm tròn thành số nguyên.
fn offset(event: &WheelEvent) -> Option<(f64, f64)> {
    let read = |name: &str| Reflect::get(event, &name.into()).ok()?.as_f64();
    Some((read("offsetX")?, read("offsetY")?))
}

/// Ghi trạng thái của ứng dụng lên canvas.
fn set_state(canvas: &HtmlCanvasElement, state: &str) {
    // Tên thuộc tính là hằng hợp lệ nên lời gọi không lỗi.
    let _ = canvas.set_attribute(STATE, state);
}

/// Canvas đã có, GPU đang được xin. Lỗi của lần chạy trước trên cùng canvas không còn nghĩa.
pub(super) fn opening(window: &Window) {
    if let Some(canvas) = window.canvas() {
        let _ = canvas.remove_attribute(ERROR);
        set_state(&canvas, "starting");
    }
}

/// Bộ vẽ đã sẵn sàng.
pub(super) fn opened(window: &Window) {
    if let Some(canvas) = window.canvas() {
        set_state(&canvas, "ready");
    }
}

/// Khởi tạo thất bại; `canvas` là `None` khi trang không có canvas để ghi.
pub(super) fn failed(canvas: Option<&HtmlCanvasElement>, error: &Error) {
    log_error(error);
    let Some(canvas) = canvas else { return };
    write_failure(canvas, &error.to_string());
}

fn write_failure(canvas: &HtmlCanvasElement, message: &str) {
    let _ = canvas.set_attribute(ERROR, message);
    set_state(canvas, "failed");
}

/// Panic trên `wasm32` dừng ứng dụng mà không in gì (`stderr` không đi đâu) và trang vẫn mang trạng thái cũ. Móc panic ghi
/// ra console và đặt `failed`, rồi gọi móc đã có trước đó. Cài một lần cho cả module: mỗi lần chạy lại chỉ đổi `PANIC_CANVAS`.
/// Canvas được tìm lại theo id: móc phải `Send`, phần tử DOM thì không.
fn watch_panics() {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let message = format!("the application panicked: {info}");
            web_sys::console::error_1(&format!("macon-engine: {message}").into());
            // Vòng lặp của winit kẹt từ đây (wasm không tháo ngăn xếp): không còn gì để dừng. `try_`: panic trong móc là hỏng hẳn.
            RUNNING.with(|running| {
                if let Ok(mut running) = running.try_borrow_mut() {
                    *running = None;
                }
            });
            let id = PANIC_CANVAS.with(|id| id.try_borrow().map(|id| id.clone()));
            if let Ok(id) = id
                && let Ok(canvas) = find_canvas(&id)
                && panic_may_report(canvas.get_attribute(STATE).as_deref())
            {
                write_failure(&canvas, &message);
            }
            previous(info);
        }));
    });
}

/// Cảnh báo ra console của trình duyệt (nhật ký phục hồi GPU).
pub(super) fn warn(message: &str) {
    web_sys::console::warn_1(&message.into());
}

/// `stderr` không đi đâu trên `wasm32-unknown-unknown`: lỗi phải ra console.
fn log_error(error: &Error) {
    web_sys::console::error_1(&format!("macon-engine: {error}").into());
}
