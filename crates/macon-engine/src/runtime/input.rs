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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
}

/// Phím theo nghĩa logic (đã tính bố cục bàn phím).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    /// Phím có tên.
    Named(NamedKey),
    /// Phím sinh ký tự.
    Character(String),
    /// Phím chưa hỗ trợ.
    Unidentified,
}

/// Hình con trỏ chuột.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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
