//! In sự kiện input ra console để kiểm tay: click, cuộn, phím, gõ chữ (kể cả tiếng Việt).
//! Con trỏ đổi theo bốn dải dọc bằng nhau, từ trái: bàn tay, chữ I, đổi cỡ cột (↔), đổi cỡ hàng (↕). Đóng cửa sổ hoặc nhấn Esc để thoát.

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
                let icon = match position.x / WIDTH_DP {
                    x if x < 0.25 => CursorIcon::Pointer,
                    x if x < 0.5 => CursorIcon::Text,
                    x if x < 0.75 => CursorIcon::ColResize,
                    _ => CursorIcon::RowResize,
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
        WindowConfig::new("Macon input", Size::new(WIDTH_DP, 300.0)),
        InputApp,
    )
}
