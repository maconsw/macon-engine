//! Đếm khung vẽ thật: in `frame N @ T ms` mỗi lần `RedrawRequested`.
//!
//! `cargo run --example frames` (theo sự kiện: đứng yên thì không in thêm dòng nào)
//! `cargo run --example frames -- --continuous` (liên tục, nhịp vsync)
//! Thoát bằng cách đóng cửa sổ hoặc nhấn Esc. Di chuột/nhấn phím lên cửa sổ không được sinh khung.

use std::time::Instant;

use macon_engine::geometry::{Color, Size};
use macon_engine::input::{Key, NamedKey};
use macon_engine::platform::{self, App, Context, PlatformEvent, RedrawMode, WindowConfig};

struct Frames {
    continuous: bool,
    started: Instant,
    count: u32,
}

impl App for Frames {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::CloseRequested => ctx.exit(),
            PlatformEvent::Key {
                key: Key::Named(NamedKey::Escape),
                ..
            } => ctx.exit(),
            PlatformEvent::Resized { .. } => {
                if self.continuous {
                    ctx.set_redraw_mode(RedrawMode::Continuous);
                }
                ctx.request_redraw();
            }
            PlatformEvent::RedrawRequested => {
                self.count += 1;
                println!(
                    "frame {} @ {} ms",
                    self.count,
                    self.started.elapsed().as_millis()
                );
                ctx.clear(Color::rgb(0.1, 0.3, 0.5));
            }
            _ => {}
        }
    }
}

fn main() -> Result<(), macon_engine::Error> {
    let continuous = std::env::args().any(|a| a == "--continuous");
    platform::run(
        WindowConfig {
            title: "Macon frames".into(),
            size: Size::new(400.0, 300.0),
        },
        Frames {
            continuous,
            started: Instant::now(),
            count: 0,
        },
    )
}
