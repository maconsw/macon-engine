//! Cửa sổ trên trình duyệt (ADR 0018 E-W1, chỉ `wasm32`): gắn vào một `<canvas>` có sẵn trong trang, chạy vòng lặp của
//! trình duyệt, báo trạng thái khởi tạo ra trang. Kiểu của `web-sys` lấy qua `wgpu` (cùng bản mà `wgpu` và `winit` dùng).

use std::cell::RefCell;
use std::rc::Rc;

use wgpu::web_sys::js_sys::Reflect;
use wgpu::web_sys::wasm_bindgen::JsCast;
use wgpu::web_sys::wasm_bindgen::closure::Closure;
use wgpu::web_sys::{self, HtmlCanvasElement, WheelEvent};
use winit::event_loop::{ControlFlow, EventLoop};
use winit::platform::web::{EventLoopExtWebSys, WindowAttributesExtWebSys, WindowExtWebSys};
use winit::window::Window;

use super::{App, Runner, WindowConfig};
use crate::error::Error;
use crate::platform::page::{Wheel, WheelQueue, panic_may_report, touch_action};
use crate::text::TextSystem;

/// Thuộc tính của canvas mà trang đọc được trạng thái khởi tạo.
const STATE: &str = "data-macon-state";
/// Thuộc tính của canvas mang thông điệp lỗi khi trạng thái là `failed`.
const ERROR: &str = "data-macon-error";

/// Chạy `app` trên `<canvas id="canvas_id">` của trang, vẽ bằng WebGPU. Chỉ có trên `wasm32`.
/// **Experimental**: có thể đổi ở bản sau. Mới thử khởi tạo và cảnh đầu trong Chrome trên Windows.
///
/// Hàm trả về ngay; vòng lặp chạy tiếp theo sự kiện của trình duyệt tới khi `App` gọi `exit`. GPU được xin bất đồng bộ:
/// `App` nhận sự kiện đầu tiên (`Resized`) khi GPU đã sẵn sàng, sự kiện của trang trước lúc đó bị bỏ. `config.size` đặt cỡ
/// CSS của canvas (trong `style`; trang muốn canvas theo bố cục của mình thì đè bằng `!important`), `config.title` thành thuộc tính `alt`; `config.frame`, `config.min_size`,
/// `config.resizable` và `config.icon` không có tác dụng.
///
/// Trang theo dõi thuộc tính `data-macon-state` của canvas: `starting`, rồi `ready` hoặc `failed` (kèm
/// `data-macon-error`). Lỗi cũng được ghi ra console của trình duyệt. Trình duyệt không trả lời yêu cầu GPU trong 30 giây
/// thì là `failed`. Panic của `App` hay engine cũng là `failed`: hàm đặt một móc panic (`std::panic::set_hook`) cho cả
/// module wasm, móc đó gọi tiếp móc đã có; `App` đặt móc mới sau đó mà không gọi móc cũ thì mất phần này. Lỗi mà hàm trả ngay cũng ghi `failed`, trừ khi canvas đã mang trạng thái của lần chạy khác. Chữ trong `data-macon-error` chỉ để người đọc, mã của
/// trang không nên phân tích nó. Trang phải bỏ qua giá trị `data-macon-state` lạ.
///
/// Mất GPU: engine tự xin lại, cũng bất đồng bộ, và báo như trên native (`GpuRestored`, `GpuUnavailable`); thuộc tính
/// `data-macon-state` giữ `ready`, nhật ký phục hồi ra console. Trang vào bộ nhớ lùi/tới của trình duyệt thì ngừng vẽ, trở lại thì nhận `Resized` rồi vẽ
/// tiếp.
///
/// Chạm: ngón đầu tiên đóng vai nút chính của chuột; hai ngón chụm được khi bật [`WindowConfig::with_pinch`]. Để cú kéo không bị trình duyệt lấy làm cuộn trang, canvas được đặt
/// `touch-action: none`, trừ khi thuộc tính `style` của nó đã khai `touch-action` (khai ở stylesheet thì bị đè). Chưa có trên web: font hệ thống (nạp bằng `Context::load_font` trước
/// khi vẽ chữ), IME, clipboard, gỡ khỏi trang. Lỗi
/// GPU của một khung được báo ở khung sau đó, không phải ở chính khung đó.
///
/// # Errors
/// `Error::InvalidSize` nếu `config.min_size` hoặc `config.icon` không hợp lệ (xem [`WindowConfig`]); `Error::Window` nếu trang không có canvas nào mang id đó; `Error::EventLoop` nếu trang đã có một vòng lặp. Lỗi khởi
/// tạo GPU (kể cả không được trả lời) tới sau khi hàm đã trả về nên chỉ có ở trang và console.
pub fn run_on_canvas(
    canvas_id: &str,
    config: WindowConfig,
    app: impl App + 'static,
) -> Result<(), Error> {
    let started = start(canvas_id, config, app);
    if let Err(error) = &started {
        // Canvas đã mang trạng thái là của một lần chạy khác trên trang: không đè lên nó.
        let canvas = find_canvas(canvas_id)
            .ok()
            .filter(|canvas| !canvas.has_attribute(STATE));
        failed(canvas.as_ref(), error);
    }
    started
}

fn start(canvas_id: &str, config: WindowConfig, app: impl App + 'static) -> Result<(), Error> {
    config.check()?;
    let canvas = find_canvas(canvas_id)?;
    let event_loop = EventLoop::new().map_err(|e| Error::EventLoop(e.to_string()))?;
    // Sau `EventLoop::new`: lần gọi thứ hai dừng ở đó, không móc chồng.
    watch_panics(canvas_id.to_owned());
    event_loop.set_control_flow(ControlFlow::Wait);
    let attributes = Window::default_attributes().with_canvas(Some(canvas.clone()));
    // Trình duyệt không cho đọc font hệ thống (ADR 0018 QĐ-6).
    let text = TextSystem::deterministic();
    let mut runner = Runner::new(&event_loop, attributes, config, app, text)?;
    keep_gestures(&canvas);
    runner.wheel = Some(WheelPosition::watch(&canvas));
    runner.canvas = Some(canvas);
    event_loop.spawn_app(runner);
    Ok(())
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

/// Ghi trạng thái khởi tạo lên canvas.
fn set_state(canvas: &HtmlCanvasElement, state: &str) {
    // Tên thuộc tính là hằng hợp lệ nên lời gọi không lỗi.
    let _ = canvas.set_attribute(STATE, state);
}

/// Canvas đã có, GPU đang được xin.
pub(super) fn opening(window: &Window) {
    if let Some(canvas) = window.canvas() {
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
/// ra console và đặt `failed`, rồi gọi móc đã có trước đó. Canvas được tìm lại theo id: móc phải `Send`, phần tử DOM thì không.
fn watch_panics(canvas_id: String) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = format!("the application panicked: {info}");
        web_sys::console::error_1(&format!("macon-engine: {message}").into());
        if let Ok(canvas) = find_canvas(&canvas_id)
            && panic_may_report(canvas.get_attribute(STATE).as_deref())
        {
            write_failure(&canvas, &message);
        }
        previous(info);
    }));
}

/// Cảnh báo ra console của trình duyệt (nhật ký phục hồi GPU).
pub(super) fn warn(message: &str) {
    web_sys::console::warn_1(&message.into());
}

/// `stderr` không đi đâu trên `wasm32-unknown-unknown`: lỗi phải ra console.
fn log_error(error: &Error) {
    web_sys::console::error_1(&format!("macon-engine: {error}").into());
}
