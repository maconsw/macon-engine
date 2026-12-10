//! In sự kiện input ra console để kiểm tay: click, cuộn, phím, gõ chữ (kể cả tiếng Việt).
//! Con trỏ đổi thành bàn tay khi ở nửa trái cửa sổ, chữ I ở nửa phải. Đóng cửa sổ hoặc nhấn Esc để thoát.

use macon_engine::geometry::{Color, Size};
use macon_engine::input::{CursorIcon, Key, NamedKey};
use macon_engine::platform::{self, App, Context, PlatformEvent, WindowConfig};

const WIDTH_DP: f32 = 600.0;

struct InputApp;

impl App for InputApp {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match &event {
            PlatformEvent::CloseRequested => ctx.exit(),
            PlatformEvent::Key {
                key: Key::Named(NamedKey::Escape),
                ..
            } => ctx.exit(),
            PlatformEvent::PointerMoved { position } => {
                let icon = if position.x < WIDTH_DP / 2.0 {
                    CursorIcon::Pointer
                } else {
                    CursorIcon::Text
                };
                ctx.set_cursor(icon);
            }
            PlatformEvent::Resized { .. } => ctx.request_redraw(),
            PlatformEvent::RedrawRequested => ctx.clear(Color::rgb(0.12, 0.12, 0.14)),
            _ => {}
        }
        if !matches!(
            event,
            PlatformEvent::RedrawRequested | PlatformEvent::PointerMoved { .. }
        ) {
            println!("{event:?}");
        }
    }
}

fn main() -> Result<(), macon_engine::Error> {
    platform::run(
        WindowConfig {
            title: "Macon input".into(),
            size: Size::new(WIDTH_DP, 300.0),
        },
        InputApp,
    )
}
