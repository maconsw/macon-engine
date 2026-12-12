//! Input thô theo kiểu của Macon (không lộ `winit`). Vị trí và delta cuộn tính bằng dp.

/// Trạng thái nút hoặc phím.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonState {
    /// Vừa nhấn.
    Pressed,
    /// Vừa nhả.
    Released,
}

/// Nút chuột.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerButton {
    /// Nút chính (mặc định là nút trái).
    Primary,
    /// Nút phụ (mặc định là nút phải).
    Secondary,
    /// Nút giữa.
    Middle,
    /// Nút lùi.
    Back,
    /// Nút tiến.
    Forward,
    /// Nút khác.
    Other(u16),
}

/// Độ cuộn của một sự kiện. Dương theo `y` = con lăn đẩy ra xa người dùng (nội dung cuộn lên).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScrollDelta {
    /// Theo dòng (con lăn chuột).
    Lines {
        /// Ngang.
        x: f32,
        /// Dọc.
        y: f32,
    },
    /// Theo dp (touchpad).
    Points {
        /// Ngang (dp).
        x: f32,
        /// Dọc (dp).
        y: f32,
    },
}

/// Phím bổ trợ đang giữ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    /// Shift.
    pub shift: bool,
    /// Ctrl.
    pub ctrl: bool,
    /// Alt.
    pub alt: bool,
    /// Phím logo (Windows/Command).
    pub logo: bool,
}

/// Phím có tên. Phím khác tạm thời là `Key::Unidentified`; bổ sung khi có nhu cầu.
///
/// `#[non_exhaustive]`: sẽ còn thêm phím, nên bên ngoài crate `match` phải có nhánh `_`; thêm phím mới
/// không phải thay đổi phá vỡ.
///
/// ```compile_fail,E0004
/// // Liệt kê MỌI phím hiện có mà không có nhánh `_`: phải KHÔNG biên dịch được (enum là
/// // `#[non_exhaustive]`), nếu không thì thêm phím mới sẽ làm vỡ mã của người dùng crate.
/// use macon_engine::input::NamedKey;
///
/// fn name(key: NamedKey) -> &'static str {
///     match key {
///         NamedKey::Enter => "enter",
///         NamedKey::Escape => "escape",
///         NamedKey::Tab => "tab",
///         NamedKey::Backspace => "backspace",
///         NamedKey::Delete => "delete",
///         NamedKey::Space => "space",
///         NamedKey::ArrowUp => "up",
///         NamedKey::ArrowDown => "down",
///         NamedKey::ArrowLeft => "left",
///         NamedKey::ArrowRight => "right",
///         NamedKey::Home => "home",
///         NamedKey::End => "end",
///         NamedKey::PageUp => "page-up",
///         NamedKey::PageDown => "page-down",
///         NamedKey::Insert => "insert",
///         NamedKey::ContextMenu => "context-menu",
///         NamedKey::Pause => "pause",
///         NamedKey::PrintScreen => "print-screen",
///         NamedKey::ScrollLock => "scroll-lock",
///         NamedKey::CapsLock => "caps-lock",
///         NamedKey::NumLock => "num-lock",
///         NamedKey::F1 => "f1",
///         NamedKey::F2 => "f2",
///         NamedKey::F3 => "f3",
///         NamedKey::F4 => "f4",
///         NamedKey::F5 => "f5",
///         NamedKey::F6 => "f6",
///         NamedKey::F7 => "f7",
///         NamedKey::F8 => "f8",
///         NamedKey::F9 => "f9",
///         NamedKey::F10 => "f10",
///         NamedKey::F11 => "f11",
///         NamedKey::F12 => "f12",
///         NamedKey::F13 => "f13",
///         NamedKey::F14 => "f14",
///         NamedKey::F15 => "f15",
///         NamedKey::F16 => "f16",
///         NamedKey::F17 => "f17",
///         NamedKey::F18 => "f18",
///         NamedKey::F19 => "f19",
///         NamedKey::F20 => "f20",
///         NamedKey::F21 => "f21",
///         NamedKey::F22 => "f22",
///         NamedKey::F23 => "f23",
///         NamedKey::F24 => "f24",
///     }
/// }
/// ```
///
/// Cách viết đúng: luôn có nhánh `_`.
///
/// ```
/// use macon_engine::input::NamedKey;
///
/// fn is_enter(key: NamedKey) -> bool {
///     match key {
///         NamedKey::Enter => true,
///         _ => false,
///     }
/// }
/// assert!(is_enter(NamedKey::Enter));
/// assert!(!is_enter(NamedKey::Insert));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
#[allow(missing_docs)] // Tên phím tự giải thích.
pub enum NamedKey {
    Enter,
    Escape,
    Tab,
    Backspace,
    Delete,
    Space,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    Home,
    End,
    PageUp,
    PageDown,
    Insert,
    ContextMenu,
    Pause,
    PrintScreen,
    ScrollLock,
    CapsLock,
    NumLock,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    F13,
    F14,
    F15,
    F16,
    F17,
    F18,
    F19,
    F20,
    F21,
    F22,
    F23,
    F24,
}

/// Phím theo nghĩa logic (đã tính bố cục bàn phím).
///
/// `#[non_exhaustive]`: sẽ còn thêm biến thể (vd. phím chết), nên bên ngoài crate `match` phải có
/// nhánh `_`.
///
/// ```compile_fail,E0004
/// // Liệt kê MỌI biến thể hiện có mà không có nhánh `_`: phải KHÔNG biên dịch được.
/// use macon_engine::input::Key;
///
/// fn is_named(key: &Key) -> bool {
///     match key {
///         Key::Named(_) => true,
///         Key::Character(_) => false,
///         Key::Unidentified => false,
///     }
/// }
/// ```
///
/// Cách viết đúng: luôn có nhánh `_`.
///
/// ```
/// use macon_engine::input::{Key, NamedKey};
///
/// fn is_named(key: &Key) -> bool {
///     match key {
///         Key::Named(_) => true,
///         _ => false,
///     }
/// }
/// assert!(is_named(&Key::Named(NamedKey::Enter)));
/// assert!(!is_named(&Key::Character("a".into())));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Key {
    /// Phím có tên.
    Named(NamedKey),
    /// Phím sinh ký tự.
    Character(String),
    /// Phím chưa hỗ trợ.
    Unidentified,
}

/// Hình con trỏ chuột.
///
/// `#[non_exhaustive]`: sẽ còn thêm hình (vd. đổi cỡ), nên bên ngoài crate `match` phải có nhánh `_`.
///
/// ```compile_fail,E0004
/// // Liệt kê MỌI hình hiện có mà không có nhánh `_`: phải KHÔNG biên dịch được.
/// use macon_engine::input::CursorIcon;
///
/// fn name(icon: CursorIcon) -> &'static str {
///     match icon {
///         CursorIcon::Default => "default",
///         CursorIcon::Pointer => "pointer",
///         CursorIcon::Text => "text",
///     }
/// }
/// ```
///
/// Cách viết đúng: luôn có nhánh `_`.
///
/// ```
/// use macon_engine::input::CursorIcon;
///
/// fn is_text(icon: CursorIcon) -> bool {
///     match icon {
///         CursorIcon::Text => true,
///         _ => false,
///     }
/// }
/// assert!(is_text(CursorIcon::Text));
/// assert!(!is_text(CursorIcon::default()));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum CursorIcon {
    /// Mũi tên.
    #[default]
    Default,
    /// Bàn tay (liên kết, nút).
    Pointer,
    /// Chữ I (văn bản).
    Text,
}

/// Văn bản nhập từ một lần nhấn phím, hoặc `None` nếu đó là phím điều khiển/tổ hợp phím tắt.
/// Ctrl (không kèm Alt) và logo là phím tắt; Ctrl+Alt giữ lại vì AltGr được báo như vậy.
pub(crate) fn key_text(text: Option<&str>, modifiers: Modifiers) -> Option<String> {
    let text = text?;
    let is_shortcut = (modifiers.ctrl && !modifiers.alt) || modifiers.logo;
    if is_shortcut || text.is_empty() || text.chars().any(char::is_control) {
        return None;
    }
    Some(text.to_owned())
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TextSource {
    Key,
    Ime,
}

/// Chặn `TextInput` trùng khi cùng một lần gõ tới cả từ `KeyEvent.text` lẫn `Ime::Commit`.
/// Chỉ chặn khi hai nguồn *khác nhau* báo cùng chuỗi liên tiếp, nên gõ "aa" bằng phím vẫn ra hai.
/// Thứ tự thật giữa hai nguồn trên Windows CHƯA kiểm; bộ lọc xử lý cả hai thứ tự.
#[derive(Debug, Default)]
pub(crate) struct TextDedup {
    last: Option<(TextSource, String)>,
}

impl TextDedup {
    pub(crate) fn accept_key(&mut self, text: String) -> Option<String> {
        self.accept(TextSource::Key, text)
    }

    pub(crate) fn accept_ime(&mut self, text: String) -> Option<String> {
        self.accept(TextSource::Ime, text)
    }

    /// Một lần nhấn phím kết thúc: lần sau là lần gõ mới.
    pub(crate) fn key_released(&mut self) {
        self.last = None;
    }

    fn accept(&mut self, source: TextSource, text: String) -> Option<String> {
        if let Some((last_source, last_text)) = &self.last
            && *last_source != source
            && *last_text == text
        {
            self.last = None;
            return None;
        }
        self.last = Some((source, text.clone()));
        Some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_text_filters_controls_and_shortcuts() {
        let none = Modifiers::default();
        assert_eq!(key_text(Some("ữ"), none), Some("ữ".into()));
        assert_eq!(key_text(Some("\r"), none), None); // Enter
        assert_eq!(key_text(Some("\u{8}"), none), None); // Backspace
        assert_eq!(key_text(None, none), None);
        let ctrl = Modifiers { ctrl: true, ..none };
        assert_eq!(key_text(Some("c"), ctrl), None);
        let altgr = Modifiers {
            ctrl: true,
            alt: true,
            ..none
        };
        assert_eq!(key_text(Some("€"), altgr), Some("€".into()));
    }

    #[test]
    fn dedup_drops_same_text_from_second_source_in_either_order() {
        let mut dedup = TextDedup::default();
        assert_eq!(dedup.accept_key("ê".into()), Some("ê".into()));
        assert_eq!(dedup.accept_ime("ê".into()), None);

        let mut dedup = TextDedup::default();
        assert_eq!(dedup.accept_ime("ê".into()), Some("ê".into()));
        assert_eq!(dedup.accept_key("ê".into()), None);
    }

    #[test]
    fn dedup_keeps_repeated_text_from_same_source_and_resets_on_release() {
        let mut dedup = TextDedup::default();
        assert_eq!(dedup.accept_key("a".into()), Some("a".into()));
        assert_eq!(dedup.accept_key("a".into()), Some("a".into())); // gõ "aa"
        dedup.key_released();
        assert_eq!(dedup.accept_ime("a".into()), Some("a".into())); // lần gõ mới
    }
}
