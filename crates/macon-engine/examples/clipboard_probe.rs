//! Kiểm tay clipboard văn bản trên cửa sổ thật (ADR 0016 QĐ-8). Cần màn hình; CI chỉ biên dịch.
//!
//! Phím (khi cửa sổ có focus):
//! - `C`: chép chuỗi Việt tổ hợp (NFD) vào clipboard; dán sang Notepad để xem.
//! - `L`: chép chuỗi 10 MiB (ASCII).
//! - `V` hoặc nhả chuột giữa: xin đọc clipboard; in độ dài, thời gian từ lúc xin tới lúc nhận, và hex của
//!   tối đa 64 byte đầu (để so byte với chuỗi đã chép từ Notepad).
//! - `T`: xin đọc từ hẹn giờ 1 s sau (không phải cử chỉ): phải in `NotAllowed`.
//! - `W`: hẹn giờ 8 s rồi chép chuỗi `GHI-TU-HEN-GIO` (không phải cử chỉ, nhưng ghi không cần cử chỉ).
//!   Nhấn `W`, chuyển sang cửa sổ khác trước 8 s, đến hạn thì probe in `ghi từ hẹn giờ khi focus=false`
//!   và clipboard KHÔNG đổi (lệnh ghi lúc không focus bị bỏ); giữ focus thì clipboard thành
//!   `GHI-TU-HEN-GIO`.
//! - `Esc` hoặc đóng cửa sổ: thoát.
//!
//! Chạy: `cargo run -p macon-engine --example clipboard_probe`. Kết quả ghi vào
//! `docs/research/clipboard-windows.md`.

use std::time::{Duration, Instant};

use macon_engine::geometry::{Color, Size};
use macon_engine::input::{ButtonState, Key, NamedKey, PointerButton};
use macon_engine::platform::{self, App, Context, PlatformEvent, WindowConfig};
use macon_engine::scheduler::TimerId;

/// "Tiếng Việt tổ hợp" dạng NFD: chữ cơ sở + dấu tổ hợp.
const NFD: &str = "Tie\u{302}\u{301}ng Vie\u{323}\u{302}t to\u{302}\u{309} ho\u{31b}\u{323}p";

/// Kích thước chuỗi lớn để đo dán (10 MiB, dưới giới hạn 16 MiB).
const LARGE_BYTES: usize = 10 * 1024 * 1024;

/// Chuỗi ghi từ hẹn giờ (phím `W`); khác `NFD` để thấy clipboard có đổi hay không.
const TIMER_MARK: &str = "GHI-TU-HEN-GIO";

/// Độ trễ của phím `W`: đủ để người dùng chuyển focus sang cửa sổ khác.
const WRITE_DELAY: Duration = Duration::from_secs(8);

#[derive(Default)]
struct Probe {
    requested_at: Option<Instant>,
    /// Hẹn giờ của `T` (đọc) và của `W` (ghi); `Timer` nào đến thì làm việc tương ứng.
    read_timer: Option<TimerId>,
    write_timer: Option<TimerId>,
    /// `FocusChanged` cuối cùng; chưa nhận thì coi là có focus (như engine).
    focused: Option<bool>,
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
            PlatformEvent::FocusChanged(focused) => {
                self.focused = Some(focused);
                println!("focus: {focused}");
            }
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
                    "t" => match ctx.set_timer_after(Duration::from_secs(1)) {
                        Ok(id) => self.read_timer = Some(id),
                        Err(error) => println!("không hẹn được: {error}"),
                    },
                    "w" => match ctx.set_timer_after(WRITE_DELAY) {
                        Ok(id) => {
                            self.write_timer = Some(id);
                            println!(
                                "hẹn chép {TIMER_MARK:?} sau {}s: chuyển focus sang cửa sổ khác ngay",
                                WRITE_DELAY.as_secs()
                            );
                        }
                        Err(error) => println!("không hẹn được: {error}"),
                    },
                    _ => {}
                },
                _ => {}
            },
            PlatformEvent::PointerButton {
                button: PointerButton::Middle,
                state: ButtonState::Released,
                ..
            } => self.request(ctx),
            PlatformEvent::Timer(id) if self.write_timer == Some(id) => {
                self.write_timer = None;
                println!("ghi từ hẹn giờ khi focus={}", self.focused.unwrap_or(true));
                Self::copy(ctx, TIMER_MARK.to_string());
            }
            PlatformEvent::Timer(id) if self.read_timer == Some(id) => {
                self.read_timer = None;
                self.request(ctx);
            }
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
                            "dán {} byte sau {elapsed:?}; đúng chuỗi NFD đã chép: {}; đúng chuỗi hẹn giờ: {}; hex đầu: {}",
                            text.len(),
                            text == NFD,
                            text == TIMER_MARK,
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
