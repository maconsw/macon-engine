//! Kiểm tay clipboard văn bản trên cửa sổ thật (ADR 0016 QĐ-8). Cần màn hình; CI chỉ biên dịch.
//!
//! Phím (khi cửa sổ có focus):
//! - `C`: chép chuỗi Việt tổ hợp (NFD) vào clipboard; dán sang Notepad để xem.
//! - `L`: chép chuỗi 10 MiB (ASCII).
//! - `V` hoặc nhả chuột giữa: xin đọc clipboard; in độ dài, thời gian từ lúc xin tới lúc nhận, và hex của
//!   tối đa 64 byte đầu (để so byte với chuỗi đã chép từ Notepad).
//! - `T`: xin đọc từ hẹn giờ 1 s sau (không phải cử chỉ): phải in `NotAllowed`.
//! - `Esc` hoặc đóng cửa sổ: thoát.
//!
//! Chạy: `cargo run -p macon-engine --example clipboard_probe`. Kết quả ghi vào
//! `docs/research/clipboard-windows.md`.

use std::time::{Duration, Instant};

use macon_engine::geometry::{Color, Size};
use macon_engine::input::{ButtonState, Key, NamedKey, PointerButton};
use macon_engine::platform::{self, App, Context, PlatformEvent, WindowConfig};

/// "Tiếng Việt tổ hợp" dạng NFD: chữ cơ sở + dấu tổ hợp.
const NFD: &str = "Tie\u{302}\u{301}ng Vie\u{323}\u{302}t to\u{302}\u{309} ho\u{31b}\u{323}p";

/// Kích thước chuỗi lớn để đo dán (10 MiB, dưới giới hạn 16 MiB).
const LARGE_BYTES: usize = 10 * 1024 * 1024;

#[derive(Default)]
struct Probe {
    requested_at: Option<Instant>,
}

impl Probe {
    fn copy(ctx: &mut Context, text: String) {
        let len = text.len();
        match ctx.set_clipboard_text(text) {
            Ok(()) => println!("chép {len} byte (áp sau sự kiện này)"),
            Err(error) => println!("không chép được: {error}"),
        }
    }

    fn request(&mut self, ctx: &mut Context) {
        self.requested_at = Some(Instant::now());
        ctx.request_clipboard_text();
    }
}

impl App for Probe {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::CloseRequested => ctx.exit(),
            PlatformEvent::Resized { .. } => ctx.request_redraw(),
            PlatformEvent::RedrawRequested => ctx.clear(Color::rgb(0.12, 0.12, 0.14)),
            PlatformEvent::FocusChanged(focused) => println!("focus: {focused}"),
            PlatformEvent::Key {
                key,
                state: ButtonState::Pressed,
                ..
            } => match key {
                Key::Named(NamedKey::Escape) => ctx.exit(),
                Key::Character(c) => match c.to_lowercase().as_str() {
                    "c" => Self::copy(ctx, NFD.to_string()),
                    "l" => Self::copy(ctx, "a".repeat(LARGE_BYTES)),
                    "v" => self.request(ctx),
                    "t" => {
                        if let Err(error) = ctx.set_timer_after(Duration::from_secs(1)) {
                            println!("không hẹn được: {error}");
                        }
                    }
                    _ => {}
                },
                _ => {}
            },
            PlatformEvent::PointerButton {
                button: PointerButton::Middle,
                state: ButtonState::Released,
                ..
            } => self.request(ctx),
            PlatformEvent::Timer(_) => self.request(ctx),
            PlatformEvent::ClipboardText(result) => {
                let elapsed = self.requested_at.take().map(|at| at.elapsed());
                match result {
                    Ok(text) => {
                        let head: Vec<String> = text
                            .as_bytes()
                            .iter()
                            .take(64)
                            .map(|b| format!("{b:02x}"))
                            .collect();
                        println!(
                            "dán {} byte sau {elapsed:?}; đúng chuỗi NFD đã chép: {}; hex đầu: {}",
                            text.len(),
                            text == NFD,
                            head.join(" ")
                        );
                    }
                    Err(error) => println!("không dán được sau {elapsed:?}: {error:?}"),
                }
            }
            _ => {}
        }
    }
}

fn main() -> Result<(), macon_engine::Error> {
    platform::run(
        WindowConfig::new("Macon clipboard probe", Size::new(480.0, 240.0)),
        Probe::default(),
    )
}
