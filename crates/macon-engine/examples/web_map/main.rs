//! Bản đồ 2D trong trang web: trang gửi dữ liệu JSON vào, ứng dụng vẽ, kéo để dịch, cuộn để phóng quanh con trỏ, bấm một lô thì
//! trang nhận mã của lô. Trang gỡ rồi mở lại bản đồ được, và nạp font cho nhãn tiếng Việt. Cách dựng, chạy và danh sách kiểm tay:
//! `README.md` cạnh tệp này.
//!
//! Native, với vài lô dựng sẵn: `cargo run -p macon-engine --example web_map`.

mod map;

use macon_engine::geometry::{Color, Size};
use macon_engine::platform::{App, Context, PlatformEvent};
use macon_engine::text::FontFamily;

use map::{Connection, Inbox, Map, Outcome};

const SIZE: Size = Size::new(960.0, 540.0);
const BACKGROUND: Color = Color::rgb(0.86, 0.88, 0.84);

/// `clicked` nhận mã của lô vừa bấm, `None` khi bấm chỗ trống.
struct WebMap<F> {
    map: Map,
    inbox: Inbox,
    /// Có từ sự kiện đầu tiên. Ứng dụng chưa từng chạy (`startMap` hỏng) thì không có, nên không cắt thư của bản đồ đang chạy.
    connection: Option<Connection>,
    clicked: F,
}

impl<F> WebMap<F> {
    /// Font của trang tới lúc nào cũng được; tới rồi thì nhãn hiện ra.
    fn load_font(&mut self, bytes: Vec<u8>, ctx: &mut Context) {
        // Trên web font nạp đầu tiên tự thành font mặc định; cửa sổ native có font hệ thống nên phải gán.
        let loaded = ctx
            .load_font(bytes)
            .and_then(|font| ctx.set_generic(FontFamily::SansSerif, font));
        match loaded {
            Ok(()) => {
                self.map.has_font = true;
                ctx.request_redraw();
            }
            // Bản đồ vẫn chạy, chỉ không có nhãn.
            Err(error) => report(&format!("không nạp được font: {error}")),
        }
    }
}

impl<F: FnMut(Option<&str>)> App for WebMap<F> {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            // Sự kiện cuối khi trang gỡ bản đồ: thư trong hộp để dành cho lần mở sau.
            PlatformEvent::CloseRequested => {
                ctx.exit();
                return;
            }
            PlatformEvent::RedrawRequested => {
                ctx.clear(BACKGROUND);
                let mut list = self.map.scene();
                for label in self.map.labels(|text, style| ctx.measure_text(text, style)) {
                    list.push_text(label);
                }
                ctx.draw(list);
                return;
            }
            // Sự kiện đầu tiên của ứng dụng luôn là `Resized`.
            PlatformEvent::Resized { .. } if self.connection.is_none() => {
                self.connection = Some(self.inbox.connect(ctx.proxy()));
            }
            _ => {}
        }
        match self.map.event(&event) {
            Outcome::Nothing => {}
            Outcome::Redraw => ctx.request_redraw(),
            Outcome::Clicked(id) => {
                ctx.request_redraw();
                (self.clicked)(id.as_deref());
            }
        }
        // `Inbox::send` đánh thức bằng `Woken`; gói gửi trước khi ứng dụng chạy được lấy ở `Resized`.
        if let Some(data) = self.inbox.take() {
            self.map.set_data(data);
            ctx.request_redraw();
        }
        if let Some(bytes) = self.inbox.take_font() {
            self.load_font(bytes, ctx);
        }
    }
}

fn app<F: FnMut(Option<&str>)>(inbox: Inbox, clicked: F) -> WebMap<F> {
    WebMap {
        map: Map::new(SIZE),
        inbox,
        connection: None,
        clicked,
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn report(message: &str) {
    eprintln!("{message}");
}

#[cfg(target_arch = "wasm32")]
use page::report;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), macon_engine::Error> {
    const LOTS: &str = r#"{"lots":[
        {"id":"A-1","x":0,"y":0,"w":12,"h":20,"state":"free"},
        {"id":"A-2","x":13,"y":0,"w":12,"h":20,"state":"held"},
        {"id":"A-3","x":26,"y":0,"w":18,"h":20,"state":"sold"},
        {"id":"B-1","x":0,"y":28,"w":25,"h":14,"state":"free"},
        {"id":"B-2","x":26,"y":28,"w":18,"h":14,"state":"free"}
    ],"labels":[
        {"text":"Bến Suối · Trạm y tế","x":22,"y":24,"size":3}
    ]}"#;
    const FONT: &[u8] = include_bytes!("../../tests/fonts/BeVietnamPro-Regular.ttf");
    let inbox = Inbox::default();
    for sent in [inbox.send(LOTS).map(drop), inbox.send_font(FONT.to_vec())] {
        if let Err(reason) = sent {
            report(&reason);
        }
    }
    let clicked = |id: Option<&str>| println!("bấm: {}", id.unwrap_or("(chỗ trống)"));
    let config = macon_engine::platform::WindowConfig::new("Macon web_map", SIZE).with_pinch(true);
    macon_engine::platform::run(config, app(inbox, clicked))
}

/// `init()` của trang chạy hàm này đúng một lần cho mỗi module, nên nó không mở bản đồ: trang gọi `startMap` mỗi lần mở.
#[cfg(target_arch = "wasm32")]
fn main() {}

/// Các hàm mà trang gọi được. `wasm-bindgen` lấy qua `wgpu`, đúng bản engine dùng; ứng dụng thật khai nó trực tiếp và viết
/// `#[wasm_bindgen]` không kèm đường dẫn.
#[cfg(target_arch = "wasm32")]
mod page {
    use std::cell::RefCell;

    use wgpu::web_sys::console;
    use wgpu::web_sys::js_sys::{Error, Function};
    use wgpu::web_sys::wasm_bindgen::JsValue;
    use wgpu::web_sys::wasm_bindgen::prelude::wasm_bindgen;

    use macon_engine::platform::{WindowConfig, run_on_canvas, stop_on_canvas};

    use super::SIZE;
    use super::map::Inbox;

    thread_local! {
        static INBOX: Inbox = Inbox::default();
        static ON_CLICK: RefCell<Option<Function>> = const { RefCell::new(None) };
    }

    fn inbox() -> Inbox {
        INBOX.with(Inbox::clone)
    }

    /// Mở bản đồ trên `<canvas id="canvas_id">`. Ném `Error` nếu không mở được, kể cả khi bản đồ trước chưa `stopped`.
    #[wasm_bindgen(js_name = startMap, wasm_bindgen = wgpu::web_sys::wasm_bindgen)]
    pub fn start_map(canvas_id: &str) -> Result<(), JsValue> {
        let config = WindowConfig::new("Bản đồ lô đất", SIZE).with_pinch(true);
        run_on_canvas(canvas_id, config, super::app(inbox(), clicked))
            .map_err(|error| Error::new(&error.to_string()).into())
    }

    /// Gỡ bản đồ và trả GPU. Trả về ngay; canvas mang `data-macon-state="stopped"` khi đã gỡ xong. `false`: không có gì để gỡ.
    #[wasm_bindgen(js_name = stopMap, wasm_bindgen = wgpu::web_sys::wasm_bindgen)]
    pub fn stop_map(canvas_id: &str) -> bool {
        stop_on_canvas(canvas_id)
    }

    /// Đưa byte của một tệp TTF hoặc OTF cho nhãn; gọi lại sau mỗi `startMap`. Ném `Error` nếu đó không phải font dùng được.
    #[wasm_bindgen(js_name = setFont, wasm_bindgen = wgpu::web_sys::wasm_bindgen)]
    pub fn set_font(bytes: Vec<u8>) -> Result<(), JsValue> {
        inbox()
            .send_font(bytes)
            .map_err(|reason| Error::new(&reason).into())
    }

    pub fn report(message: &str) {
        console::error_1(&message.into());
    }

    /// Thay dữ liệu của bản đồ; gọi bao nhiêu lần cũng được. Trả số lô; JSON sai thì ném `Error` và giữ dữ liệu cũ.
    #[wasm_bindgen(js_name = setLots, wasm_bindgen = wgpu::web_sys::wasm_bindgen)]
    pub fn set_lots(json: &str) -> Result<usize, JsValue> {
        inbox()
            .send(json)
            .map_err(|reason| Error::new(&reason).into())
    }

    /// Đặt hàm nhận mã của lô vừa bấm (`null` khi bấm chỗ trống).
    #[wasm_bindgen(js_name = onLotClick, wasm_bindgen = wgpu::web_sys::wasm_bindgen)]
    pub fn on_lot_click(callback: Function) {
        ON_CLICK.set(Some(callback));
    }

    fn clicked(id: Option<&str>) {
        // Chép ra trước khi gọi: hàm của trang có thể gọi lại `onLotClick` hay `setLots`.
        let Some(callback) = ON_CLICK.with_borrow(Option::clone) else {
            return;
        };
        let id = id.map_or(JsValue::NULL, JsValue::from_str);
        if let Err(error) = callback.call1(&JsValue::NULL, &id) {
            console::error_1(&error);
        }
    }
}
