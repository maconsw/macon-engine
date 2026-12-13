//! E3.3: cửa sổ được luồng nền đánh thức (`Proxy::wake`) và hẹn khung theo thời gian.
//!
//! `cargo run --example runtime_window`. Đóng cửa sổ để thoát. Cửa sổ thật không chạy được trên CI
//! (chỉ build ở đó); kiểm tay trên máy có màn hình là BLOCKED, không phải điều kiện xong E3.
//!
//! - Luồng nền gọi `wake` mỗi 500 ms (nhiều `wake` gộp thành một `Woken`): mỗi `Woken` đổi màu nền.
//! - Sau 1 giây kể từ khi cửa sổ có kích thước, một hẹn `request_redraw_after` vẽ thêm một khung.
//! - Không có sự kiện thì không vẽ khung nào (`OnDemand`).
//! - Mỗi lần nhấn phím (không tính sự kiện lặp khi giữ phím), tiêu đề cửa sổ đổi bằng `Context::set_title` (có chữ Việt có dấu). Cần kiểm tay:
//!   xác nhận tiêu đề hiển thị đúng trên cửa sổ thật (CI không có màn hình).

use std::time::Duration;

use macon_engine::geometry::{Color, Size};
use macon_engine::input::ButtonState;
use macon_engine::platform::{self, App, Context, PlatformEvent, WindowConfig};

#[derive(Default)]
struct RuntimeWindow {
    started: bool,
    wakes: u32,
    frames: u32,
    key_presses: u32,
}

impl RuntimeWindow {
    fn colour(&self) -> Color {
        if self.wakes.is_multiple_of(2) {
            Color::rgb(0.10, 0.35, 0.60)
        } else {
            Color::rgb(0.60, 0.25, 0.10)
        }
    }
}

impl App for RuntimeWindow {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::CloseRequested => ctx.exit(),
            PlatformEvent::Resized { .. } => {
                if !self.started {
                    self.started = true;
                    let proxy = ctx.proxy();
                    std::thread::spawn(move || {
                        // `wake` lỗi nghĩa là vòng lặp đã đóng: luồng nền dừng, không panic.
                        while proxy.wake().is_ok() {
                            std::thread::sleep(Duration::from_millis(500));
                        }
                    });
                    match ctx.request_redraw_after(Duration::from_secs(1)) {
                        Ok(_) => println!("hẹn một khung sau 1 giây"),
                        Err(e) => eprintln!("không hẹn được khung: {e}"),
                    }
                }
                ctx.request_redraw();
            }
            PlatformEvent::Key {
                state: ButtonState::Pressed,
                repeat: false,
                ..
            } => {
                self.key_presses += 1;
                ctx.set_title(format!(
                    "Macon runtime_window — đã nhấn phím {} lần (Tiếng Việt: ệ ữ ơ)",
                    self.key_presses
                ));
            }
            PlatformEvent::Woken => {
                self.wakes += 1;
                println!("Woken #{}", self.wakes);
                ctx.request_redraw();
            }
            PlatformEvent::RedrawRequested => {
                self.frames += 1;
                println!("khung {}", self.frames);
                ctx.clear(self.colour());
            }
            _ => {}
        }
    }
}

fn main() -> Result<(), macon_engine::Error> {
    platform::run(
        WindowConfig::new("Macon runtime_window", Size::new(640.0, 360.0)),
        RuntimeWindow::default(),
    )
}
