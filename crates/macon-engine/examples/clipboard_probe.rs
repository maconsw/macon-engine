//! Kiểm tay clipboard (văn bản, danh sách tệp), kéo thả tệp và mã ứng dụng trên cửa sổ thật (ADR 0016 QĐ-8, issue #467).
//! Cần màn hình; CI chỉ biên dịch.
//!
//! Phím (khi cửa sổ có focus):
//! - `C`: chép chuỗi Việt tổ hợp (NFD) vào clipboard; dán sang Notepad để xem.
//! - `L`: chép chuỗi 10 MiB (ASCII, chữ `a` lặp).
//! - `V` hoặc nhả chuột giữa: xin đọc clipboard; in độ dài, thời gian từ lúc xin tới lúc nhận và kết quả
//!   so khớp từng byte với chuỗi NFD / chuỗi hẹn giờ / mẫu 10 MiB của probe (thời gian ghi riêng khỏi
//!   dòng đối chiếu mẫu 10 MiB). KHÔNG in nội dung clipboard (nó có thể là
//!   dữ liệu riêng tư không liên quan tới probe); xem phần "Quyền riêng tư" dưới.
//! - `F`: xin danh sách tệp đã chép trong trình quản lý tệp; hiện số tệp, console in đường dẫn.
//! - `T`: xin đọc từ hẹn giờ 1 s sau (không phải cử chỉ): phải in `NotAllowed`.
//! - `W`: hẹn giờ 8 s rồi chép chuỗi `GHI-TU-HEN-GIO` (không phải cử chỉ, nhưng ghi không cần cử chỉ).
//!   Nhấn `W`, chuyển sang cửa sổ khác trước 8 s, đến hạn thì probe in `ghi từ hẹn giờ khi focus=false`
//!   và clipboard KHÔNG đổi (lệnh ghi lúc không focus bị bỏ); giữ focus thì clipboard thành
//!   `GHI-TU-HEN-GIO`.
//! - `Esc` hoặc đóng cửa sổ: thoát.
//!
//! Kéo tệp vào cửa sổ: mỗi sự kiện một dòng, console in đường dẫn. Mã ứng dụng trên Linux: `dev.macon.ClipboardProbe`. Các bước:
//! `changes/ISSUE-467-DESKTOP.md`.
//!
//! Kết quả hiện ngay trong cửa sổ (và vẫn in ra console): dòng phím ở trên cùng, 12 dòng kết quả mới nhất
//! (dòng mới ở dưới; xanh = đạt, đỏ = sai/lỗi, xám = thông tin) và chuỗi clipboard vừa đọc (tối đa 120 ký
//! tự, cắt có `…`) để thấy dấu tiếng Việt. Màu chỉ là gợi ý theo kỳ vọng của từng bước; tiêu chí đạt vẫn là
//! bảng trong `docs/research/clipboard-windows.md`.
//!
//! Quyền riêng tư: clipboard có thể chứa bất cứ thứ gì người dùng vừa chép. Probe chỉ hiện nội dung trong
//! cửa sổ khi nó đúng là chuỗi mẫu của probe (NFD hoặc `GHI-TU-HEN-GIO`); nội dung khác chỉ hiện độ dài
//! ("nội dung khác"). Console chỉ in độ dài, thời gian và kết quả so khớp, trừ đường dẫn tệp
//! của `F` và của lần kéo thả. Hex 64 byte đầu chỉ được in khi
//! người chạy bật rõ ràng bằng đối số `--hex` hoặc biến môi trường `MACON_PROBE_HEX=1`: chế độ đó IN NỘI
//! DUNG CLIPBOARD ra terminal, đừng dùng khi clipboard có dữ liệu riêng tư và đừng dán dòng đó vào tài liệu.
//!
//! Chạy: `cargo run -p macon-engine --example clipboard_probe`. Kết quả ghi vào
//! `docs/research/clipboard-windows.md`.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use macon_engine::clipboard::ClipboardError;
use macon_engine::display_list::{DisplayList, RectPrimitive, TextPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::input::{ButtonState, Key, NamedKey, PointerButton};
use macon_engine::platform::{self, App, Context, PlatformEvent, WindowConfig};
use macon_engine::scheduler::TimerId;
use macon_engine::text::TextStyle;

/// "Tiếng Việt tổ hợp" dạng NFD: chữ cơ sở + dấu tổ hợp.
const NFD: &str = "Tie\u{302}\u{301}ng Vie\u{323}\u{302}t to\u{302}\u{309} ho\u{31b}\u{323}p";

/// Kích thước chuỗi lớn để đo dán (10 MiB, dưới giới hạn 16 MiB).
const LARGE_BYTES: usize = 10 * 1024 * 1024;

/// `text` có đúng là mẫu 10 MiB mà phím `L` chép (`LARGE_BYTES` chữ `a`) không? Không cấp phát thêm 10 MiB.
fn is_large_sample(text: &str) -> bool {
    text.len() == LARGE_BYTES && text.bytes().all(|b| b == b'a')
}

/// Chuỗi ghi từ hẹn giờ (phím `W`); khác `NFD` để thấy clipboard có đổi hay không.
const TIMER_MARK: &str = "GHI-TU-HEN-GIO";

/// Độ trễ của phím `W`: đủ để người dùng chuyển focus sang cửa sổ khác.
const WRITE_DELAY: Duration = Duration::from_secs(8);

/// Số dòng kết quả giữ và vẽ trong cửa sổ.
const LOG_LINES: usize = 12;

/// Số ký tự tối đa của chuỗi clipboard vừa đọc khi vẽ.
const SHOWN_CHARS: usize = 120;

/// Số ký tự tối đa của một dòng kết quả khi vẽ (dòng dài hơn bị cắt có `…`).
const LINE_CHARS: usize = 100;

/// Kích thước cửa sổ probe (dp).
const WINDOW: Size = Size::new(820.0, 420.0);

/// Màu của một dòng kết quả: theo kỳ vọng của bước đang kiểm.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tone {
    /// Đúng kỳ vọng (xanh).
    Pass,
    /// Sai kỳ vọng hoặc lỗi (đỏ).
    Fail,
    /// Chỉ là thông tin (xám).
    Info,
}

impl Tone {
    fn color(self) -> Color {
        match self {
            Self::Pass => Color::rgb(0.35, 0.85, 0.45),
            Self::Fail => Color::rgb(1.0, 0.4, 0.4),
            Self::Info => Color::rgb(0.68, 0.68, 0.72),
        }
    }

    fn tag(self) -> &'static str {
        match self {
            Self::Pass => "ĐẠT",
            Self::Fail => "SAI",
            Self::Info => "...",
        }
    }
}

/// Chuỗi probe vừa chép thành công (để biết lần đọc sau KỲ VỌNG đọc ra gì).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Written {
    Nfd,
    Large,
    Timer,
}

/// Cắt `text` còn tối đa `max` ký tự (đếm `char`, không phải cụm grapheme), thêm `…` nếu bị cắt; ký tự
/// điều khiển (xuống dòng, tab...) đổi thành dấu cách để một dòng vẽ không vỡ.
fn shorten(text: &str, max: usize) -> String {
    let mut out: String = text
        .chars()
        .take(max)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    if text.chars().nth(max).is_some() {
        out.push('…');
    }
    out
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

#[derive(Default)]
struct Probe {
    requested_at: Option<Instant>,
    /// Hẹn giờ của `T` (đọc) và của `W` (ghi); `Timer` nào đến thì làm việc tương ứng.
    read_timer: Option<TimerId>,
    write_timer: Option<TimerId>,
    /// Lần đọc đang chờ do `T` (hẹn giờ, không phải cử chỉ): kỳ vọng `NotAllowed`.
    read_from_timer: bool,
    /// `FocusChanged` cuối cùng; chưa nhận thì coi là có focus (như engine).
    focused: Option<bool>,
    /// Chuỗi probe vừa chép; xoá khi mất focus (lúc đó chương trình khác có thể đổi clipboard).
    last_write: Option<Written>,
    /// Các dòng kết quả mới nhất, dòng mới ở cuối.
    log: VecDeque<(Tone, String)>,
    /// Chuỗi clipboard vừa đọc để vẽ: chỉ khi là chuỗi mẫu của probe (xem `displayable`).
    last_read: Option<String>,
    /// Bật bằng `--hex` hoặc `MACON_PROBE_HEX=1`: in hex 64 byte đầu của clipboard ra console.
    hex: bool,
}

/// Bật chế độ hex? Chỉ khi người chạy đưa `--hex` hoặc đặt `MACON_PROBE_HEX=1` (chính xác `1`).
fn hex_enabled(args: impl IntoIterator<Item = String>, env: Option<&str>) -> bool {
    env == Some("1") || args.into_iter().any(|arg| arg == "--hex")
}

/// Hex của tối đa 64 byte đầu của `text`, cách nhau dấu cách.
fn hex_head(text: &str) -> String {
    let head: Vec<String> = text
        .as_bytes()
        .iter()
        .take(64)
        .map(|b| format!("{b:02x}"))
        .collect();
    head.join(" ")
}

/// Dòng hiển thị trong cửa sổ cho văn bản vừa đọc: nội dung chỉ khi nó là chuỗi mẫu của probe, còn lại chỉ
/// độ dài. Trả `(nội dung hoặc mô tả, có phải nội dung thật không)`.
fn displayable(text: &str) -> (String, bool) {
    if text == NFD || text == TIMER_MARK {
        (shorten(text, SHOWN_CHARS), true)
    } else {
        (
            format!("(nội dung khác, {} byte, không hiển thị)", text.len()),
            false,
        )
    }
}

impl Probe {
    /// Thêm một dòng vào cửa sổ (không in console) và xin vẽ lại.
    fn push(&mut self, ctx: &mut Context, tone: Tone, text: impl AsRef<str>) {
        if self.log.len() == LOG_LINES {
            self.log.pop_front();
        }
        self.log
            .push_back((tone, shorten(text.as_ref(), LINE_CHARS)));
        ctx.request_redraw();
    }

    /// In console và thêm vào cửa sổ cùng một dòng.
    fn note(&mut self, ctx: &mut Context, tone: Tone, text: String) {
        println!("{text}");
        self.push(ctx, tone, text);
    }

    fn copy(&mut self, ctx: &mut Context, text: String, written: Written) {
        let len = text.len();
        match ctx.set_clipboard_text(text) {
            Ok(()) => {
                self.last_write = Some(written);
                self.note(
                    ctx,
                    Tone::Info,
                    format!("chép {len} byte (áp sau sự kiện này)"),
                );
            }
            Err(error) => self.note(ctx, Tone::Fail, format!("không chép được: {error}")),
        }
    }

    fn request(&mut self, ctx: &mut Context, from_timer: bool) {
        self.requested_at = Some(Instant::now());
        self.read_from_timer = from_timer;
        ctx.request_clipboard_text();
    }

    /// Màu của dòng "đúng chuỗi X: `matched`": đúng thì xanh; sai thì đỏ nếu probe vừa chép chính chuỗi X,
    /// còn không là xám (clipboard có thể đến từ chương trình khác, vd. Notepad).
    fn match_tone(&self, matched: bool, written: Written) -> Tone {
        match (matched, self.last_write == Some(written)) {
            (true, _) => Tone::Pass,
            (false, true) => Tone::Fail,
            (false, false) => Tone::Info,
        }
    }

    fn on_clipboard(&mut self, ctx: &mut Context, result: Result<String, ClipboardError>) {
        let elapsed = self.requested_at.take().map(|at| at.elapsed());
        let from_timer = std::mem::take(&mut self.read_from_timer);
        let ms = elapsed.map_or_else(
            || "?".to_string(),
            |e| format!("{:.1} ms", e.as_secs_f64() * 1e3),
        );
        match result {
            Ok(text) => {
                let is_nfd = text == NFD;
                let is_timer = text == TIMER_MARK;
                println!(
                    "dán {} byte sau {elapsed:?}; đúng chuỗi NFD đã chép: {is_nfd}; đúng chuỗi hẹn giờ: {is_timer}",
                    text.len(),
                );
                if self.hex {
                    // Chỉ khi người chạy bật `--hex`/`MACON_PROBE_HEX=1`: đây là nội dung clipboard.
                    println!("hex đầu (nội dung clipboard): {}", hex_head(&text));
                }
                // Thời gian đọc ghi RIÊNG khỏi việc đối chiếu nội dung. Dán 10 MiB phải dưới 1 s (tiêu chí
                // E-TXT4); chỉ tính khi nội dung ĐÚNG là mẫu 10 MiB của `L`, chuỗi khác chỉ là thông tin.
                let is_large = is_large_sample(&text);
                let time_tone = match (is_large, elapsed) {
                    (true, Some(e)) if e < Duration::from_secs(1) => Tone::Pass,
                    (true, _) => Tone::Fail,
                    (false, _) => Tone::Info,
                };
                self.push(ctx, time_tone, format!("dán {} byte sau {ms}", text.len()));
                if is_large || self.last_write == Some(Written::Large) {
                    println!("đúng mẫu 10 MiB đã chép: {is_large}");
                    let tone = self.match_tone(is_large, Written::Large);
                    self.push(ctx, tone, format!("đúng mẫu 10 MiB đã chép: {is_large}"));
                }
                let tone = self.match_tone(is_nfd, Written::Nfd);
                self.push(ctx, tone, format!("đúng chuỗi NFD đã chép: {is_nfd}"));
                let tone = self.match_tone(is_timer, Written::Timer);
                self.push(ctx, tone, format!("đúng chuỗi hẹn giờ: {is_timer}"));
                if from_timer {
                    // `T` kỳ vọng `NotAllowed`; đọc được nội dung là cổng cử chỉ hỏng.
                    self.push(
                        ctx,
                        Tone::Fail,
                        "đọc từ hẹn giờ mà được: kỳ vọng NotAllowed",
                    );
                }
                self.last_read = Some(displayable(&text).0);
            }
            Err(error) => {
                println!("không dán được sau {elapsed:?}: {error:?}");
                let name = match &error {
                    ClipboardError::NotAllowed => "NotAllowed".to_string(),
                    ClipboardError::NotText => "NotText".to_string(),
                    other => format!("{other:?}"),
                };
                let (tone, note) = match (&error, from_timer) {
                    (ClipboardError::NotAllowed, true) => (Tone::Pass, "đúng kỳ vọng của T"),
                    (ClipboardError::NotAllowed, false) => (Tone::Fail, "kỳ vọng đọc được"),
                    // Vừa chép văn bản mà đọc ra không có văn bản thì sai; còn không là kỳ vọng của
                    // clipboard ảnh/rỗng (bước 8, 9).
                    (ClipboardError::NotText, _) if self.last_write.is_some() => {
                        (Tone::Fail, "vừa chép văn bản mà đọc ra NotText")
                    }
                    (ClipboardError::NotText, _) => {
                        (Tone::Pass, "đúng kỳ vọng khi clipboard là ảnh/rỗng")
                    }
                    _ => (Tone::Fail, "lỗi không kỳ vọng"),
                };
                self.push(ctx, tone, format!("{name} sau {ms}: {note}"));
                self.last_read = None;
            }
        }
        ctx.request_redraw();
    }

    /// Cửa sổ chỉ hiện số tệp; đường dẫn in ra console.
    fn on_files(&mut self, ctx: &mut Context, what: &str, paths: &[PathBuf]) {
        self.note(ctx, Tone::Info, format!("{what}: {} tệp", paths.len()));
        for path in paths {
            println!("  {}", path.display());
        }
    }

    fn build_list(&self) -> DisplayList {
        let mut list = DisplayList::new();
        let style = TextStyle::new(14.0);
        let head_color = Color::rgb(0.9, 0.9, 0.92);
        let gray = Tone::Info.color();
        let keys = [
            (
                10.0,
                "Phím: C chép chuỗi Việt NFD · L chép 10 MiB · V hoặc nhả chuột giữa: dán · F: đọc tệp · T: đọc từ hẹn giờ 1 s (kỳ vọng NotAllowed)",
            ),
            (
                30.0,
                "W: hẹn giờ 8 s rồi chép GHI-TU-HEN-GIO (chuyển focus trước 8 s để thử) · Esc: thoát",
            ),
        ];
        for (y, line) in keys {
            list.push_text(TextPrimitive::new(
                Point::new(12.0, y),
                line,
                head_color,
                style,
            ));
        }
        list.push_rect(RectPrimitive::new(rect(12.0, 54.0, 796.0, 1.0), gray));
        if self.log.is_empty() {
            list.push_text(TextPrimitive::new(
                Point::new(12.0, 62.0),
                "(chưa có kết quả: nhấn một phím ở trên khi cửa sổ có focus)",
                gray,
                style,
            ));
        }
        for (i, (tone, text)) in self.log.iter().enumerate() {
            let y = 62.0 + 20.0 * i as f32;
            list.push_rect(RectPrimitive::new(
                rect(12.0, y + 1.0, 4.0, 16.0),
                tone.color(),
            ));
            list.push_text(TextPrimitive::new(
                Point::new(24.0, y),
                format!("[{}] {text}", tone.tag()),
                tone.color(),
                style,
            ));
        }
        list.push_rect(RectPrimitive::new(rect(12.0, 308.0, 796.0, 1.0), gray));
        list.push_text(TextPrimitive::new(
            Point::new(12.0, 316.0),
            "Clipboard vừa đọc (tối đa 120 ký tự):",
            gray,
            style,
        ));
        let (shown, color) = match &self.last_read {
            Some(text) => (text.as_str(), Color::WHITE),
            None => ("(chưa đọc được văn bản)", gray),
        };
        list.push_text(TextPrimitive::new(
            Point::new(12.0, 340.0),
            shown,
            color,
            TextStyle::new(18.0).wrapped(796.0),
        ));
        list
    }
}

impl App for Probe {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::CloseRequested => ctx.exit(),
            PlatformEvent::Resized { .. } => ctx.request_redraw(),
            PlatformEvent::RedrawRequested => {
                ctx.clear(Color::rgb(0.12, 0.12, 0.14));
                ctx.draw(self.build_list());
            }
            PlatformEvent::FocusChanged(focused) => {
                self.focused = Some(focused);
                if !focused {
                    self.last_write = None;
                }
                self.note(ctx, Tone::Info, format!("focus: {focused}"));
            }
            PlatformEvent::Key {
                key,
                state: ButtonState::Pressed,
                ..
            } => match key {
                Key::Named(NamedKey::Escape) => ctx.exit(),
                Key::Character(c) => match c.to_lowercase().as_str() {
                    "c" => self.copy(ctx, NFD.to_string(), Written::Nfd),
                    "l" => self.copy(ctx, "a".repeat(LARGE_BYTES), Written::Large),
                    "v" => self.request(ctx, false),
                    "f" => ctx.request_clipboard_files(),
                    "t" => match ctx.set_timer_after(Duration::from_secs(1)) {
                        Ok(id) => {
                            self.read_timer = Some(id);
                            self.push(ctx, Tone::Info, "hẹn đọc sau 1 s (kỳ vọng NotAllowed)");
                        }
                        Err(error) => {
                            self.note(ctx, Tone::Fail, format!("không hẹn được: {error}"))
                        }
                    },
                    "w" => match ctx.set_timer_after(WRITE_DELAY) {
                        Ok(id) => {
                            self.write_timer = Some(id);
                            self.note(
                                ctx,
                                Tone::Info,
                                format!(
                                    "hẹn chép {TIMER_MARK:?} sau {}s: chuyển focus sang cửa sổ khác ngay",
                                    WRITE_DELAY.as_secs()
                                ),
                            );
                        }
                        Err(error) => {
                            self.note(ctx, Tone::Fail, format!("không hẹn được: {error}"))
                        }
                    },
                    _ => {}
                },
                _ => {}
            },
            PlatformEvent::PointerButton {
                button: PointerButton::Middle,
                state: ButtonState::Released,
                ..
            } => self.request(ctx, false),
            PlatformEvent::Timer(id) if self.write_timer == Some(id) => {
                self.write_timer = None;
                let focused = self.focused.unwrap_or(true);
                self.note(
                    ctx,
                    Tone::Info,
                    format!("ghi từ hẹn giờ khi focus={focused}"),
                );
                self.copy(ctx, TIMER_MARK.to_string(), Written::Timer);
                if !focused {
                    // Lệnh ghi lúc không focus bị bỏ: clipboard KHÔNG đổi, đừng kỳ vọng đọc ra chuỗi hẹn giờ.
                    self.last_write = None;
                    self.push(
                        ctx,
                        Tone::Info,
                        "không focus: lệnh ghi bị bỏ, clipboard không đổi",
                    );
                }
            }
            PlatformEvent::Timer(id) if self.read_timer == Some(id) => {
                self.read_timer = None;
                self.request(ctx, true);
            }
            PlatformEvent::ClipboardText(result) => self.on_clipboard(ctx, result),
            PlatformEvent::ClipboardFiles(Ok(paths)) => self.on_files(ctx, "clipboard", &paths),
            PlatformEvent::ClipboardFiles(Err(error)) => {
                self.note(ctx, Tone::Info, format!("không đọc được tệp: {error:?}"));
            }
            PlatformEvent::FilesHovered { paths, .. } => self.on_files(ctx, "rê vào", &paths),
            PlatformEvent::FilesDropped { paths, .. } => self.on_files(ctx, "thả", &paths),
            PlatformEvent::FilesHoverCancelled => self.note(ctx, Tone::Info, "rê ra".into()),
            _ => {}
        }
    }
}

fn main() -> Result<(), macon_engine::Error> {
    let hex = hex_enabled(
        std::env::args().skip(1),
        std::env::var("MACON_PROBE_HEX").ok().as_deref(),
    );
    if hex {
        println!(
            "CẢNH BÁO: chế độ hex bật, probe sẽ in 64 byte đầu của clipboard ra terminal này."
        );
    }
    platform::run(
        WindowConfig::new("Macon clipboard probe", WINDOW).with_app_id("dev.macon.ClipboardProbe"),
        Probe {
            hex,
            ..Probe::default()
        },
    )
}
