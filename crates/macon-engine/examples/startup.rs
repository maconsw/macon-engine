//! P2.6: thời gian khởi động cửa sổ. In một dòng: mili giây từ trước `platform::run` tới
//!  - `Resized` (cửa sổ + adapter + device + surface đã tạo, `resumed` xong),
//!  - `RedrawRequested` đầu tiên (sự kiện vẽ khung 1),
//!  - `RedrawRequested` thứ hai (khung 1 đã được trình bày).
//!
//! `cargo run --release --example startup` (chạy lặp nhiều lần bằng vòng shell; lần đầu sau khi build
//! có thể chậm hơn vì bộ nhớ đệm trình biên dịch shader của driver).

use std::time::Instant;

use macon_engine::geometry::{Color, Size};
use macon_engine::platform::{self, App, Context, PlatformEvent, WindowConfig};

struct Startup {
    started: Instant,
    resized: Option<f64>,
    first: Option<f64>,
}

impl Startup {
    fn ms(&self) -> f64 {
        self.started.elapsed().as_secs_f64() * 1000.0
    }
}

impl App for Startup {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::Resized { .. } => {
                self.resized.get_or_insert(self.ms());
                ctx.request_redraw();
            }
            PlatformEvent::RedrawRequested => {
                ctx.clear(Color::rgb(0.1, 0.3, 0.5));
                match self.first {
                    None => {
                        self.first = Some(self.ms());
                        ctx.request_redraw();
                    }
                    Some(first) => {
                        println!(
                            "resized {:.1} ms | khung 1 (sự kiện) {first:.1} ms | khung 1 đã trình bày {:.1} ms",
                            self.resized.unwrap_or(f64::NAN),
                            self.ms()
                        );
                        ctx.exit();
                    }
                }
            }
            PlatformEvent::CloseRequested => ctx.exit(),
            _ => {}
        }
    }
}

fn main() -> Result<(), macon_engine::Error> {
    platform::run(
        WindowConfig {
            title: "Macon startup".into(),
            size: Size::new(800.0, 600.0),
        },
        Startup {
            started: Instant::now(),
            resized: None,
            first: None,
        },
    )
}
