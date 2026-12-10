//! Mở một cửa sổ và xoá màu. Đóng cửa sổ để thoát.

use macon_engine::geometry::{Color, Size};
use macon_engine::platform::{self, App, Context, PlatformEvent, WindowConfig};

struct ClearApp;

impl App for ClearApp {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::CloseRequested => ctx.exit(),
            PlatformEvent::RedrawRequested => ctx.clear(Color::rgb(0.10, 0.35, 0.60)),
            PlatformEvent::Resized { size, scale_factor } => {
                println!(
                    "resized: {}x{} dp @ {scale_factor}x",
                    size.width, size.height
                );
                ctx.request_redraw();
            }
            _ => {}
        }
    }
}

fn main() -> Result<(), macon_engine::Error> {
    platform::run(
        WindowConfig {
            title: "Macon window".into(),
            size: Size::new(800.0, 600.0),
        },
        ClearApp,
    )
}
