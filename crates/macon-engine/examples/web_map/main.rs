//! Bản đồ 2D trong trang web: trang gửi dữ liệu JSON vào, ứng dụng vẽ, kéo để dịch, cuộn để phóng quanh con trỏ, bấm một lô thì
//! trang nhận mã của lô. Cách dựng, chạy và danh sách kiểm tay: `README.md` cạnh tệp này.
//!
//! Native, với vài lô dựng sẵn: `cargo run -p macon-engine --example web_map`.

mod map;

use macon_engine::geometry::{Color, Size};
use macon_engine::platform::{App, Context, PlatformEvent, WindowConfig};

use map::{Inbox, Map, Outcome};

const SIZE: Size = Size::new(960.0, 540.0);
const BACKGROUND: Color = Color::rgb(0.86, 0.88, 0.84);

/// `clicked` nhận mã của lô vừa bấm, `None` khi bấm chỗ trống.
struct WebMap<F> {
    map: Map,
    inbox: Inbox,
    clicked: F,
}

impl<F: FnMut(Option<&str>)> App for WebMap<F> {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::CloseRequested => ctx.exit(),
            PlatformEvent::RedrawRequested => {
                ctx.clear(BACKGROUND);
                ctx.draw(self.map.scene());
                return;
            }
            // Sự kiện đầu tiên của ứng dụng luôn là `Resized`.
            PlatformEvent::Resized { .. } => self.inbox.connect(ctx.proxy()),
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
        if let Some(lots) = self.inbox.take() {
            self.map.set_lots(lots);
            ctx.request_redraw();
        }
    }
}

fn app<F: FnMut(Option<&str>)>(inbox: Inbox, clicked: F) -> WebMap<F> {
    WebMap {
        map: Map::new(SIZE),
        inbox,
        clicked,
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), macon_engine::Error> {
    const LOTS: &str = r#"{"lots":[
        {"id":"A-1","x":0,"y":0,"w":12,"h":20,"state":"free"},
        {"id":"A-2","x":13,"y":0,"w":12,"h":20,"state":"held"},
        {"id":"A-3","x":26,"y":0,"w":18,"h":20,"state":"sold"},
        {"id":"B-1","x":0,"y":28,"w":25,"h":14,"state":"free"},
        {"id":"B-2","x":26,"y":28,"w":18,"h":14,"state":"free"}
    ]}"#;
    let inbox = Inbox::default();
    if let Err(reason) = inbox.send(LOTS) {
        eprintln!("{reason}");
    }
    let clicked = |id: Option<&str>| println!("bấm: {}", id.unwrap_or("(chỗ trống)"));
    let config = WindowConfig::new("Macon web_map", SIZE).with_pinch(true);
    macon_engine::platform::run(config, app(inbox, clicked))
}

#[cfg(target_arch = "wasm32")]
fn main() -> Result<(), macon_engine::Error> {
    let config = WindowConfig::new("Bản đồ lô đất", SIZE).with_pinch(true);
    let app = app(page::inbox(), page::clicked);
    macon_engine::platform::run_on_canvas("macon", config, app)
}

/// Hai hàm mà trang gọi được. `wasm-bindgen` lấy qua `wgpu`, đúng bản engine dùng; ứng dụng thật khai nó trực tiếp và viết
/// `#[wasm_bindgen]` không kèm đường dẫn.
#[cfg(target_arch = "wasm32")]
mod page {
    use std::cell::RefCell;

    use wgpu::web_sys::console;
    use wgpu::web_sys::js_sys::{Error, Function};
    use wgpu::web_sys::wasm_bindgen::JsValue;
    use wgpu::web_sys::wasm_bindgen::prelude::wasm_bindgen;

    use super::map::Inbox;

    thread_local! {
        static INBOX: Inbox = Inbox::default();
        static ON_CLICK: RefCell<Option<Function>> = const { RefCell::new(None) };
    }

    pub fn inbox() -> Inbox {
        INBOX.with(Inbox::clone)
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

    pub fn clicked(id: Option<&str>) {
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
