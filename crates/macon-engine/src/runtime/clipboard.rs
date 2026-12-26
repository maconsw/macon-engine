//! Clipboard: văn bản (ADR 0016 QĐ-8) và đọc danh sách tệp. Kiểu lỗi, giới hạn byte, cổng cử chỉ người dùng + focus và logic
//! áp lệnh sau `App::event`. Hàm thuần, không biết `winit` hay clipboard của hệ điều hành: phần gọi OS nằm
//! ở `platform`, headless dùng clipboard trong bộ nhớ, nên mọi quy tắc test được trên mọi nền.
//!
//! Hợp đồng:
//! - Ghi là lệnh hoãn (`Context::set_clipboard_text`), áp sau `event`, lần gọi cuối thắng, chỉ áp khi cửa
//!   sổ đang focus. Lỗi ghi của hệ điều hành không được báo (ADR 0016 mục 9.1, Q5).
//! - Đọc là yêu cầu (`Context::request_clipboard_text`); kết quả đến bằng `PlatformEvent::ClipboardText`
//!   ngay sau sự kiện hiện tại. Chỉ phục vụ khi yêu cầu được gửi trong lúc xử lý `Key` hoặc `PointerButton`
//!   (nhấn hoặc nhả) VÀ cửa sổ đang focus; ngược lại `Err(ClipboardError::NotAllowed)` mà không chạm
//!   clipboard.
//! - Phản hồi đọc đến theo thứ tự yêu cầu (xem `platform::dispatch_follow_ups`): sau sự kiện đã xin và trước
//!   `Frame` của khung đó.
//! - Danh sách tệp (`Context::request_clipboard_files`, `PlatformEvent::ClipboardFiles`) chỉ đọc, theo cùng cổng; xin cả hai trong một
//!   sự kiện thì văn bản tới trước.
//! - Không log nội dung; `Debug` của lỗi và của lệnh đang chờ không chứa nội dung.

use std::fmt;
use std::path::PathBuf;

use crate::runtime::event::PlatformEvent;

/// Số byte UTF-8 tối đa của văn bản clipboard, áp cho cả ghi lẫn đọc: 16 MiB (ADR 0016 QĐ-8, chủ dự án chốt).
///
/// Phạm vi khi đọc: giới hạn dữ liệu trả cho ứng dụng, không phải lượng backend hệ điều hành đọc hay cấp
/// phát. Engine nhận trọn chuỗi từ backend rồi mới so độ dài (`TooLarge`, bỏ nội dung); chi phí đọc của
/// backend với clipboard lớn hơn giới hạn chưa đo.
pub const MAX_CLIPBOARD_TEXT_BYTES: usize = 16 * 1024 * 1024;

/// Lỗi clipboard, nhận trong `PlatformEvent::ClipboardText` hoặc từ `Context::set_clipboard_text`.
///
/// Không biến thể nào chứa nội dung clipboard (kể cả `Debug`); `Os` chỉ mang thông điệp lỗi của hệ điều
/// hành.
///
/// `#[non_exhaustive]`: bên ngoài crate `match` phải có nhánh `_`, để thêm biến thể sau này không phá mã dùng.
///
/// ```compile_fail
/// // Liệt kê MỌI biến thể mà không có nhánh `_`: phải KHÔNG biên dịch được (enum là `#[non_exhaustive]`).
/// use macon_engine::clipboard::ClipboardError;
///
/// fn describe(error: ClipboardError) -> &'static str {
///     match error {
///         ClipboardError::Unavailable => "unavailable",
///         ClipboardError::NotAllowed => "not allowed",
///         ClipboardError::NotText => "not text",
///         ClipboardError::NoFiles => "no files",
///         ClipboardError::TooLarge { .. } => "too large",
///         ClipboardError::Os(_) => "os",
///     }
/// }
/// ```
///
/// Cách viết đúng: luôn có nhánh `_`.
///
/// ```
/// use macon_engine::clipboard::ClipboardError;
///
/// fn should_retry(error: &ClipboardError) -> bool {
///     match error {
///         ClipboardError::Os(_) | ClipboardError::Unavailable => true,
///         _ => false,
///     }
/// }
/// assert!(!should_retry(&ClipboardError::NotAllowed));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ClipboardError {
    /// Không mở được clipboard của hệ thống (vd. Linux không có display X11).
    Unavailable,
    /// Đọc ngoài cử chỉ người dùng (`Key`/`PointerButton`) hoặc khi cửa sổ không focus.
    NotAllowed,
    /// Clipboard không có văn bản (kể cả văn bản rỗng).
    NotText,
    /// **Experimental.** The clipboard holds no files. Only for [`PlatformEvent::ClipboardFiles`].
    NoFiles,
    /// Văn bản dài hơn [`MAX_CLIPBOARD_TEXT_BYTES`]. Khi đọc, nội dung đã được backend trả về trọn vẹn rồi mới
    /// bị bỏ: trần giới hạn dữ liệu trả cho ứng dụng, không giới hạn lượng backend đọc.
    TooLarge {
        /// Độ dài thật (byte UTF-8).
        len: usize,
    },
    /// Lỗi khác của hệ điều hành; chuỗi là thông điệp lỗi, KHÔNG chứa nội dung clipboard.
    Os(String),
}

impl fmt::Display for ClipboardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable => f.write_str("system clipboard is unavailable"),
            Self::NotAllowed => f.write_str(
                "clipboard read is only allowed while handling a key or pointer button event \
                 of a focused window",
            ),
            Self::NotText => f.write_str("clipboard has no text"),
            Self::NoFiles => f.write_str("clipboard has no files"),
            Self::TooLarge { len } => write!(
                f,
                "clipboard text is {len} bytes, more than the {MAX_CLIPBOARD_TEXT_BYTES}-byte limit"
            ),
            Self::Os(message) => write!(f, "clipboard error: {message}"),
        }
    }
}

impl std::error::Error for ClipboardError {}

/// `Err(TooLarge)` nếu `len` byte vượt [`MAX_CLIPBOARD_TEXT_BYTES`].
pub(crate) fn check_text_len(len: usize) -> Result<(), ClipboardError> {
    if len > MAX_CLIPBOARD_TEXT_BYTES {
        return Err(ClipboardError::TooLarge { len });
    }
    Ok(())
}

/// Clipboard thật (hệ điều hành, ở `platform`) hoặc giả (bộ nhớ, ở headless và test).
pub(crate) trait ClipboardBackend {
    /// Đọc văn bản. Có thể trả chuỗi rỗng hoặc dài quá giới hạn: [`apply_clipboard`] chuẩn hoá. Trần
    /// [`MAX_CLIPBOARD_TEXT_BYTES`] chỉ áp SAU khi backend đã trả trọn chuỗi, nên không chặn lượng backend
    /// đọc hay cấp phát (chưa đo chi phí đó).
    fn get_text(&mut self) -> Result<String, ClipboardError>;
    /// Ghi văn bản (đã kiểm độ dài).
    fn set_text(&mut self, text: String) -> Result<(), ClipboardError>;
    /// Đọc danh sách tệp; có thể rỗng. Mặc định cho clipboard chỉ có văn bản.
    fn get_files(&mut self) -> Result<Vec<PathBuf>, ClipboardError> {
        Err(ClipboardError::NoFiles)
    }
}

/// Clipboard trong bộ nhớ của headless: bắt đầu rỗng, không bao giờ chạm clipboard của hệ thống.
#[derive(Debug, Default)]
pub(crate) struct MemoryClipboard {
    text: String,
}

impl ClipboardBackend for MemoryClipboard {
    fn get_text(&mut self) -> Result<String, ClipboardError> {
        Ok(self.text.clone())
    }

    fn set_text(&mut self, text: String) -> Result<(), ClipboardError> {
        self.text = text;
        Ok(())
    }
}

/// Văn bản chờ ghi. `Debug` chỉ in độ dài, để `Debug` của `Commands` không lộ nội dung.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct PendingWrite(pub(crate) String);

impl fmt::Debug for PendingWrite {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PendingWrite")
            .field("len", &self.0.len())
            .finish()
    }
}

/// Sự kiện đang xử lý thuộc loại nào, xét theo clipboard. Tính TRƯỚC khi đưa sự kiện cho app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EventOrigin {
    /// Cử chỉ người dùng: `Key` hoặc `PointerButton`, cả nhấn lẫn nhả (menu "Dán" thường chạy khi nhả chuột).
    Gesture,
    /// Chính `PlatformEvent::ClipboardText` hoặc `ClipboardFiles`: yêu cầu đọc trong lúc này bị bỏ qua (không phát sự kiện),
    /// để app đọc lại ở mỗi lần nhận kết quả không thành vòng lặp vô hạn.
    Response,
    /// Mọi sự kiện khác (hẹn giờ, `TextInput`, di chuột, cuộn, ...).
    Other,
}

impl EventOrigin {
    /// Loại của `event`.
    pub(crate) fn of(event: &PlatformEvent) -> Self {
        match event {
            PlatformEvent::Key { .. } | PlatformEvent::PointerButton { .. } => Self::Gesture,
            PlatformEvent::ClipboardText(_) | PlatformEvent::ClipboardFiles(_) => Self::Response,
            _ => Self::Other,
        }
    }
}

/// Áp lệnh clipboard của một sự kiện: ghi trước (nếu `focused`), rồi đọc nếu có yêu cầu. Trả sự kiện
/// `ClipboardText` phải phát ngay sau sự kiện này, hoặc `None` nếu không có yêu cầu đọc (hoặc yêu cầu
/// gửi trong chính `ClipboardText`).
///
/// Ghi rồi đọc trong cùng sự kiện thì đọc thấy văn bản vừa ghi khi `backend` ghi thành công. Lỗi ghi bị
/// bỏ qua, không báo (ADR 0016 Q5): khi đó, nếu đọc đủ điều kiện (`Gesture` và `focused`), đọc trả nội
/// dung `backend` đang giữ, có thể là nội dung cũ; engine không hứa gì hơn. Không focus thì lệnh ghi bị bỏ
/// và đọc cùng sự kiện cũng bị từ chối (`NotAllowed`, cùng cổng `Gesture && focused`), nên không thấy nội
/// dung cũ. Đọc bị từ chối thì không gọi `backend`. Kết quả đọc rỗng thành `NotText`, dài quá giới hạn
/// thành `TooLarge` (nội dung bị bỏ ngay).
pub(crate) fn apply_clipboard(
    backend: &mut impl ClipboardBackend,
    write: Option<PendingWrite>,
    read: bool,
    origin: EventOrigin,
    focused: bool,
) -> Option<PlatformEvent> {
    if let Some(PendingWrite(text)) = write
        && focused
    {
        // Không báo lỗi ghi của hệ điều hành ở E-TXT4 (ADR 0016 mục 9.1, Q5).
        let _ = backend.set_text(text);
    }
    gated(read, origin, focused, || read_text(backend)).map(PlatformEvent::ClipboardText)
}

/// Như phần đọc của [`apply_clipboard`], cho danh sách tệp: sự kiện `ClipboardFiles` phải phát, hoặc `None`. Gọi sau
/// `apply_clipboard`, để lệnh ghi của cùng sự kiện đã áp.
pub(crate) fn read_clipboard_files(
    backend: &mut impl ClipboardBackend,
    read: bool,
    origin: EventOrigin,
    focused: bool,
) -> Option<PlatformEvent> {
    let files = || {
        let files = backend.get_files()?;
        if files.is_empty() {
            return Err(ClipboardError::NoFiles);
        }
        Ok(files)
    };
    gated(read, origin, focused, files).map(PlatformEvent::ClipboardFiles)
}

/// Cổng đọc: chỉ gọi `get` trong một cử chỉ của cửa sổ có focus. `None` là không có gì để trả lời.
fn gated<T>(
    read: bool,
    origin: EventOrigin,
    focused: bool,
    get: impl FnOnce() -> Result<T, ClipboardError>,
) -> Option<Result<T, ClipboardError>> {
    if !read || origin == EventOrigin::Response {
        return None;
    }
    Some(if origin == EventOrigin::Gesture && focused {
        get()
    } else {
        Err(ClipboardError::NotAllowed)
    })
}

/// Đọc và chuẩn hoá: rỗng thành `NotText`, quá giới hạn thành `TooLarge`.
fn read_text(backend: &mut impl ClipboardBackend) -> Result<String, ClipboardError> {
    let text = backend.get_text()?;
    if text.is_empty() {
        return Err(ClipboardError::NotText);
    }
    check_text_len(text.len())?;
    Ok(text)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::geometry::Point;
    use crate::memory::MemoryLedger;
    use crate::runtime::context::Context;
    use crate::runtime::input::{ButtonState, Key, Modifiers, NamedKey, PointerButton};
    use crate::runtime::scheduler::{Proxy, TimerKind, Timers, Waker};
    use crate::text::TextSystem;
    use crate::time::Instant;

    const SECRET: &str = "mật-khẩu-bí-mật-42";

    /// Clipboard giả có đếm lời gọi và kết quả đọc đặt trước.
    #[derive(Default)]
    struct Fake {
        stored: Option<String>,
        read: Option<Result<String, ClipboardError>>,
        gets: usize,
        sets: usize,
    }

    impl ClipboardBackend for Fake {
        fn get_text(&mut self) -> Result<String, ClipboardError> {
            self.gets += 1;
            match self.read.clone() {
                Some(result) => result,
                None => self.stored.clone().ok_or(ClipboardError::NotText),
            }
        }

        fn set_text(&mut self, text: String) -> Result<(), ClipboardError> {
            self.sets += 1;
            self.stored = Some(text);
            Err(ClipboardError::Os("lỗi ghi giả".into()))
        }
    }

    fn reply(event: Option<PlatformEvent>) -> Result<String, ClipboardError> {
        match event {
            Some(PlatformEvent::ClipboardText(result)) => result,
            other => panic!("không phải ClipboardText: {other:?}"),
        }
    }

    fn key(state: ButtonState) -> PlatformEvent {
        PlatformEvent::key(
            Key::Named(NamedKey::Insert),
            state,
            false,
            Modifiers::default(),
        )
    }

    fn button(state: ButtonState) -> PlatformEvent {
        PlatformEvent::PointerButton {
            button: PointerButton::Middle,
            state,
            position: Point::default(),
        }
    }

    #[test]
    fn only_key_and_pointer_button_presses_and_releases_are_gestures() {
        for event in [
            key(ButtonState::Pressed),
            key(ButtonState::Released),
            button(ButtonState::Pressed),
            button(ButtonState::Released),
        ] {
            assert_eq!(EventOrigin::of(&event), EventOrigin::Gesture, "{event:?}");
        }
        let timer = Timers::default()
            .after(Instant::now(), Duration::ZERO, TimerKind::Notify)
            .unwrap();
        for event in [
            PlatformEvent::Timer(timer),
            PlatformEvent::TextInput("v".into()),
            PlatformEvent::PointerMoved {
                position: Point::default(),
            },
            PlatformEvent::FocusChanged(true),
            PlatformEvent::Woken,
            PlatformEvent::RedrawRequested,
            PlatformEvent::ImePreedit {
                text: "â".into(),
                cursor: None,
            },
        ] {
            assert_eq!(EventOrigin::of(&event), EventOrigin::Other, "{event:?}");
        }
        assert_eq!(
            EventOrigin::of(&PlatformEvent::ClipboardText(Err(ClipboardError::NotText))),
            EventOrigin::Response
        );
    }

    #[test]
    fn read_in_a_gesture_with_focus_returns_the_text() {
        let mut fake = Fake {
            stored: Some("Tiếng Việt".into()),
            ..Fake::default()
        };
        let got = apply_clipboard(&mut fake, None, true, EventOrigin::Gesture, true);
        assert_eq!(reply(got), Ok("Tiếng Việt".to_string()));
        assert_eq!(fake.gets, 1);
    }

    #[test]
    fn read_outside_a_gesture_or_without_focus_is_not_allowed_and_never_touches_the_clipboard() {
        for (origin, focused) in [
            (EventOrigin::Other, true),
            (EventOrigin::Other, false),
            (EventOrigin::Gesture, false),
        ] {
            let mut fake = Fake {
                stored: Some(SECRET.into()),
                ..Fake::default()
            };
            let got = apply_clipboard(&mut fake, None, true, origin, focused);
            assert_eq!(
                reply(got),
                Err(ClipboardError::NotAllowed),
                "{origin:?} {focused}"
            );
            assert_eq!(
                fake.gets, 0,
                "{origin:?} {focused}: không được đọc clipboard"
            );
        }
    }

    #[test]
    fn no_request_means_no_event() {
        let mut fake = Fake::default();
        assert_eq!(
            apply_clipboard(&mut fake, None, false, EventOrigin::Gesture, true),
            None
        );
        assert_eq!(fake.gets, 0);
    }

    #[test]
    fn read_requested_while_handling_clipboard_text_is_dropped() {
        let mut fake = Fake {
            stored: Some("x".into()),
            ..Fake::default()
        };
        for focused in [true, false] {
            assert_eq!(
                apply_clipboard(&mut fake, None, true, EventOrigin::Response, focused),
                None
            );
        }
        assert_eq!(fake.gets, 0);
    }

    /// Clipboard giả chỉ có danh sách tệp, đếm lời gọi.
    struct Files(Result<Vec<PathBuf>, ClipboardError>, usize);

    impl ClipboardBackend for Files {
        fn get_text(&mut self) -> Result<String, ClipboardError> {
            Err(ClipboardError::NotText)
        }

        fn set_text(&mut self, _text: String) -> Result<(), ClipboardError> {
            Ok(())
        }

        fn get_files(&mut self) -> Result<Vec<PathBuf>, ClipboardError> {
            self.1 += 1;
            self.0.clone()
        }
    }

    #[test]
    fn files_pass_the_same_gate_as_text() {
        let list = vec![PathBuf::from("a"), PathBuf::from("b")];
        let mut files = Files(Ok(list.clone()), 0);
        for (origin, focused) in [
            (EventOrigin::Gesture, false),
            (EventOrigin::Other, true),
            (EventOrigin::Other, false),
        ] {
            assert_eq!(
                read_clipboard_files(&mut files, true, origin, focused),
                Some(PlatformEvent::ClipboardFiles(Err(
                    ClipboardError::NotAllowed
                ))),
                "{origin:?} {focused}"
            );
        }
        for (read, origin) in [(false, EventOrigin::Gesture), (true, EventOrigin::Response)] {
            assert_eq!(read_clipboard_files(&mut files, read, origin, true), None);
        }
        assert_eq!(files.1, 0, "bị từ chối thì không chạm clipboard");
        assert_eq!(
            read_clipboard_files(&mut files, true, EventOrigin::Gesture, true),
            Some(PlatformEvent::ClipboardFiles(Ok(list)))
        );
        assert_eq!(files.1, 1);
        let answer = PlatformEvent::ClipboardFiles(Err(ClipboardError::NoFiles));
        assert_eq!(EventOrigin::of(&answer), EventOrigin::Response);
    }

    #[test]
    fn no_files_and_os_errors_reach_the_app() {
        let os = ClipboardError::Os("mã 5".into());
        for (read, told) in [
            (Ok(Vec::new()), ClipboardError::NoFiles),
            (Err(os.clone()), os),
        ] {
            let mut files = Files(read, 0);
            assert_eq!(
                read_clipboard_files(&mut files, true, EventOrigin::Gesture, true),
                Some(PlatformEvent::ClipboardFiles(Err(told)))
            );
        }
        let mut memory = MemoryClipboard::default();
        assert_eq!(memory.get_files(), Err(ClipboardError::NoFiles));
    }

    #[test]
    fn write_applies_only_with_focus_and_os_write_errors_are_not_reported() {
        let mut fake = Fake::default();
        let write = || Some(PendingWrite("chép".into()));
        // Không focus: không ghi.
        assert_eq!(
            apply_clipboard(&mut fake, write(), false, EventOrigin::Gesture, false),
            None
        );
        assert_eq!((fake.sets, fake.stored.as_deref()), (0, None));
        // Có focus: ghi (kể cả ngoài cử chỉ); `Fake` trả lỗi ghi nhưng không có sự kiện nào.
        assert_eq!(
            apply_clipboard(&mut fake, write(), false, EventOrigin::Other, true),
            None
        );
        assert_eq!((fake.sets, fake.stored.as_deref()), (1, Some("chép")));
    }

    #[test]
    fn write_then_read_in_the_same_event_reads_the_new_text() {
        let mut fake = Fake {
            stored: Some("cũ".into()),
            ..Fake::default()
        };
        let got = apply_clipboard(
            &mut fake,
            Some(PendingWrite("mới".into())),
            true,
            EventOrigin::Gesture,
            true,
        );
        assert_eq!(reply(got), Ok("mới".to_string()));
    }

    /// Clipboard từ chối ghi và giữ nguyên nội dung cũ (vd. tiến trình khác đang giữ clipboard).
    struct RejectsWrites {
        stored: String,
    }

    impl ClipboardBackend for RejectsWrites {
        fn get_text(&mut self) -> Result<String, ClipboardError> {
            Ok(self.stored.clone())
        }

        fn set_text(&mut self, _text: String) -> Result<(), ClipboardError> {
            Err(ClipboardError::Os("bận".into()))
        }
    }

    #[test]
    fn write_then_read_after_a_rejected_write_returns_the_old_text_without_reporting_the_write_error()
     {
        let mut backend = RejectsWrites {
            stored: "cũ".into(),
        };
        let got = apply_clipboard(
            &mut backend,
            Some(PendingWrite("mới".into())),
            true,
            EventOrigin::Gesture,
            true,
        );
        // Hợp đồng chỉ hứa "thấy văn bản vừa ghi" khi ghi thành công; ở đây đọc thấy nội dung cũ và
        // không có lỗi ghi nào (ADR 0016 Q5).
        assert_eq!(reply(got), Ok("cũ".to_string()));
    }

    #[test]
    fn write_then_read_without_focus_drops_the_write_and_is_not_allowed() {
        let mut fake = Fake {
            stored: Some("cũ".into()),
            ..Fake::default()
        };
        let got = apply_clipboard(
            &mut fake,
            Some(PendingWrite("mới".into())),
            true,
            EventOrigin::Gesture,
            false,
        );
        assert_eq!(reply(got), Err(ClipboardError::NotAllowed));
        assert_eq!((fake.sets, fake.gets), (0, 0));
        assert_eq!(fake.stored.as_deref(), Some("cũ"));
    }

    #[test]
    fn empty_oversized_and_os_errors_are_normalised() {
        let cases = [
            (Ok(String::new()), Err(ClipboardError::NotText)),
            (
                Ok("a".repeat(MAX_CLIPBOARD_TEXT_BYTES + 1)),
                Err(ClipboardError::TooLarge {
                    len: MAX_CLIPBOARD_TEXT_BYTES + 1,
                }),
            ),
            (
                Err(ClipboardError::Os("bận".into())),
                Err(ClipboardError::Os("bận".into())),
            ),
            (
                Err(ClipboardError::Unavailable),
                Err(ClipboardError::Unavailable),
            ),
        ];
        for (read, want) in cases {
            let mut fake = Fake {
                read: Some(read),
                ..Fake::default()
            };
            let got = reply(apply_clipboard(
                &mut fake,
                None,
                true,
                EventOrigin::Gesture,
                true,
            ));
            assert_eq!(got, want);
        }
        // Đúng giới hạn vẫn nhận.
        let exact = "a".repeat(MAX_CLIPBOARD_TEXT_BYTES);
        let mut fake = Fake {
            read: Some(Ok(exact.clone())),
            ..Fake::default()
        };
        let got = apply_clipboard(&mut fake, None, true, EventOrigin::Gesture, true);
        assert_eq!(reply(got).map(|t| t.len()), Ok(exact.len()));
    }

    #[test]
    fn memory_clipboard_starts_empty_and_keeps_exact_bytes() {
        let mut memory = MemoryClipboard::default();
        let got = apply_clipboard(&mut memory, None, true, EventOrigin::Gesture, true);
        assert_eq!(reply(got), Err(ClipboardError::NotText), "rỗng lúc đầu");
        // NFD: "e" + dấu mũ tổ hợp + dấu nặng tổ hợp; byte phải giữ nguyên, không bị chuẩn hoá.
        let nfd = "Tie\u{302}\u{301}ng Vie\u{323}\u{302}t";
        let got = apply_clipboard(
            &mut memory,
            Some(PendingWrite(nfd.into())),
            true,
            EventOrigin::Gesture,
            true,
        );
        assert_eq!(
            reply(got).map(String::into_bytes),
            Ok(nfd.as_bytes().to_vec())
        );
    }

    #[test]
    fn debug_of_errors_and_pending_write_never_contains_the_text() {
        let oversized = format!("{SECRET}{}", "x".repeat(MAX_CLIPBOARD_TEXT_BYTES));
        let mut fake = Fake {
            read: Some(Ok(oversized)),
            ..Fake::default()
        };
        let error = reply(apply_clipboard(
            &mut fake,
            None,
            true,
            EventOrigin::Gesture,
            true,
        ))
        .unwrap_err();
        let not_allowed = reply(apply_clipboard(
            &mut Fake {
                stored: Some(SECRET.into()),
                ..Fake::default()
            },
            None,
            true,
            EventOrigin::Other,
            true,
        ))
        .unwrap_err();
        for text in [
            format!("{error:?}"),
            error.to_string(),
            format!("{not_allowed:?}"),
            not_allowed.to_string(),
            format!("{:?}", PendingWrite(SECRET.into())),
        ] {
            assert!(!text.contains(SECRET), "{text}");
            assert!(!text.contains("mật"), "{text}");
        }
        assert_eq!(
            format!("{:?}", PendingWrite(SECRET.into())),
            format!("PendingWrite {{ len: {} }}", SECRET.len())
        );
    }

    struct NoWake;
    impl Waker for NoWake {
        fn wake(&self) -> bool {
            true
        }
    }

    #[test]
    fn context_last_write_wins_and_too_large_is_rejected_synchronously() {
        let mut text = TextSystem::deterministic();
        let mut memory = MemoryLedger::new();
        let mut timers = Timers::default();
        let proxy = Proxy::new(NoWake);
        let mut ctx = Context::new(&mut text, &mut memory, &mut timers, &proxy, Instant::now());
        assert_eq!(ctx.set_clipboard_text("đầu"), Ok(()));
        assert_eq!(ctx.set_clipboard_text(String::from("cuối")), Ok(()));
        // Quá giới hạn: lỗi ngay, lệnh hợp lệ trước đó giữ nguyên.
        let len = MAX_CLIPBOARD_TEXT_BYTES + 1;
        assert_eq!(
            ctx.set_clipboard_text("a".repeat(len)),
            Err(ClipboardError::TooLarge { len })
        );
        assert_eq!(
            ctx.into_commands().clipboard_write,
            Some(PendingWrite("cuối".into()))
        );
        // Đúng giới hạn: nhận.
        let mut ctx = Context::new(&mut text, &mut memory, &mut timers, &proxy, Instant::now());
        assert_eq!(
            ctx.set_clipboard_text("b".repeat(MAX_CLIPBOARD_TEXT_BYTES)),
            Ok(())
        );
        assert_eq!(
            ctx.into_commands().clipboard_write.map(|w| w.0.len()),
            Some(MAX_CLIPBOARD_TEXT_BYTES)
        );
    }

    #[test]
    fn context_records_last_write_and_read_request() {
        let mut text = TextSystem::deterministic();
        let mut memory = MemoryLedger::new();
        let mut timers = Timers::default();
        let proxy = Proxy::new(NoWake);
        let ctx = Context::new(&mut text, &mut memory, &mut timers, &proxy, Instant::now());
        let commands = ctx.into_commands();
        assert_eq!(
            (commands.clipboard_write, commands.clipboard_read),
            (None, false)
        );

        let mut ctx = Context::new(&mut text, &mut memory, &mut timers, &proxy, Instant::now());
        ctx.set_clipboard_text("một").unwrap();
        ctx.set_clipboard_text("hai").unwrap();
        ctx.request_clipboard_text();
        ctx.request_clipboard_text();
        let commands = ctx.into_commands();
        assert_eq!(commands.clipboard_write, Some(PendingWrite("hai".into())));
        assert!(commands.clipboard_read);
    }
}
