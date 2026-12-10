//! Input thô theo kiểu của Macon (không lộ `winit`). Vị trí và delta cuộn tính bằng dp.

use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseButton as WinitButton, MouseScrollDelta};
use winit::keyboard::{Key as WinitKey, ModifiersState, NamedKey as WinitNamed};
use winit::window::CursorIcon as WinitCursor;

use crate::geometry::{Point, Rect};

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

pub(crate) fn physical_to_dp(position: PhysicalPosition<f64>, scale_factor: f64) -> Point {
    Point::new(
        (position.x / scale_factor) as f32,
        (position.y / scale_factor) as f32,
    )
}

/// Vùng IME (dp) sang pixel vật lý: chỗ DUY NHẤT đổi đơn vị cho `set_ime_cursor_area`. Không làm
/// tròn (winit nhận f64; hệ điều hành tự làm tròn).
pub(crate) fn ime_area_to_physical(
    area: Rect,
    scale_factor: f64,
) -> (PhysicalPosition<f64>, PhysicalSize<f64>) {
    (
        PhysicalPosition::new(
            f64::from(area.origin.x) * scale_factor,
            f64::from(area.origin.y) * scale_factor,
        ),
        PhysicalSize::new(
            f64::from(area.size.width) * scale_factor,
            f64::from(area.size.height) * scale_factor,
        ),
    )
}

pub(crate) fn map_state(state: ElementState) -> ButtonState {
    match state {
        ElementState::Pressed => ButtonState::Pressed,
        ElementState::Released => ButtonState::Released,
    }
}

pub(crate) fn map_button(button: WinitButton) -> PointerButton {
    match button {
        WinitButton::Left => PointerButton::Primary,
        WinitButton::Right => PointerButton::Secondary,
        WinitButton::Middle => PointerButton::Middle,
        WinitButton::Back => PointerButton::Back,
        WinitButton::Forward => PointerButton::Forward,
        WinitButton::Other(id) => PointerButton::Other(id),
    }
}

pub(crate) fn map_scroll(delta: MouseScrollDelta, scale_factor: f64) -> ScrollDelta {
    match delta {
        MouseScrollDelta::LineDelta(x, y) => ScrollDelta::Lines { x, y },
        MouseScrollDelta::PixelDelta(position) => {
            let dp = physical_to_dp(position, scale_factor);
            ScrollDelta::Points { x: dp.x, y: dp.y }
        }
    }
}

pub(crate) fn map_modifiers(state: ModifiersState) -> Modifiers {
    Modifiers {
        shift: state.shift_key(),
        ctrl: state.control_key(),
        alt: state.alt_key(),
        logo: state.super_key(),
    }
}

pub(crate) fn map_key(key: &WinitKey) -> Key {
    match key {
        WinitKey::Named(named) => map_named(*named).map_or(Key::Unidentified, Key::Named),
        WinitKey::Character(text) => Key::Character(text.to_string()),
        _ => Key::Unidentified,
    }
}

fn map_named(key: WinitNamed) -> Option<NamedKey> {
    Some(match key {
        WinitNamed::Enter => NamedKey::Enter,
        WinitNamed::Escape => NamedKey::Escape,
        WinitNamed::Tab => NamedKey::Tab,
        WinitNamed::Backspace => NamedKey::Backspace,
        WinitNamed::Delete => NamedKey::Delete,
        WinitNamed::Space => NamedKey::Space,
        WinitNamed::ArrowUp => NamedKey::ArrowUp,
        WinitNamed::ArrowDown => NamedKey::ArrowDown,
        WinitNamed::ArrowLeft => NamedKey::ArrowLeft,
        WinitNamed::ArrowRight => NamedKey::ArrowRight,
        WinitNamed::Home => NamedKey::Home,
        WinitNamed::End => NamedKey::End,
        WinitNamed::PageUp => NamedKey::PageUp,
        WinitNamed::PageDown => NamedKey::PageDown,
        WinitNamed::F1 => NamedKey::F1,
        WinitNamed::F2 => NamedKey::F2,
        WinitNamed::F3 => NamedKey::F3,
        WinitNamed::F4 => NamedKey::F4,
        WinitNamed::F5 => NamedKey::F5,
        WinitNamed::F6 => NamedKey::F6,
        WinitNamed::F7 => NamedKey::F7,
        WinitNamed::F8 => NamedKey::F8,
        WinitNamed::F9 => NamedKey::F9,
        WinitNamed::F10 => NamedKey::F10,
        WinitNamed::F11 => NamedKey::F11,
        WinitNamed::F12 => NamedKey::F12,
        _ => return None,
    })
}

pub(crate) fn map_cursor(icon: CursorIcon) -> WinitCursor {
    match icon {
        CursorIcon::Default => WinitCursor::Default,
        CursorIcon::Pointer => WinitCursor::Pointer,
        CursorIcon::Text => WinitCursor::Text,
    }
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
    use crate::geometry::Size;

    #[test]
    fn ime_area_converts_dp_to_physical_once() {
        let area = Rect::new(Point::new(10.5, 20.0), Size::new(100.0, 18.0));
        for scale in [1.0, 1.25, 1.5, 2.0, 3.0] {
            let (p, s) = ime_area_to_physical(area, scale);
            assert_eq!((p.x, p.y), (10.5 * scale, 20.0 * scale), "scale {scale}");
            assert_eq!(
                (s.width, s.height),
                (100.0 * scale, 18.0 * scale),
                "scale {scale}"
            );
        }
        // Đổi ngược lại về dp (`physical_to_dp`) khôi phục vùng ban đầu.
        let (p, _) = ime_area_to_physical(area, 1.25);
        assert_eq!(physical_to_dp(p, 1.25), area.origin);
    }

    #[test]
    fn position_divides_by_scale() {
        for (scale, expected) in [(1.0, 300.0), (1.25, 240.0), (1.5, 200.0), (2.0, 150.0)] {
            let p = physical_to_dp(PhysicalPosition::new(300.0, 150.0 * scale), scale);
            assert_eq!(p.x, expected as f32, "scale {scale}");
            assert_eq!(p.y, 150.0, "scale {scale}");
        }
    }

    #[test]
    fn buttons_and_states_map() {
        assert_eq!(map_button(WinitButton::Left), PointerButton::Primary);
        assert_eq!(map_button(WinitButton::Right), PointerButton::Secondary);
        assert_eq!(map_button(WinitButton::Other(7)), PointerButton::Other(7));
        assert_eq!(map_state(ElementState::Pressed), ButtonState::Pressed);
        assert_eq!(map_state(ElementState::Released), ButtonState::Released);
    }

    #[test]
    fn scroll_pixels_are_converted_to_dp_but_lines_are_not() {
        assert_eq!(
            map_scroll(MouseScrollDelta::LineDelta(0.0, 3.0), 2.0),
            ScrollDelta::Lines { x: 0.0, y: 3.0 }
        );
        assert_eq!(
            map_scroll(
                MouseScrollDelta::PixelDelta(PhysicalPosition::new(0.0, 30.0)),
                1.5
            ),
            ScrollDelta::Points { x: 0.0, y: 20.0 }
        );
    }

    #[test]
    fn modifiers_map() {
        let state = ModifiersState::SHIFT | ModifiersState::CONTROL;
        assert_eq!(
            map_modifiers(state),
            Modifiers {
                shift: true,
                ctrl: true,
                alt: false,
                logo: false
            }
        );
    }

    #[test]
    fn keys_map() {
        assert_eq!(
            map_key(&WinitKey::Named(WinitNamed::Enter)),
            Key::Named(NamedKey::Enter)
        );
        assert_eq!(
            map_key(&WinitKey::Named(WinitNamed::F12)),
            Key::Named(NamedKey::F12)
        );
        assert_eq!(
            map_key(&WinitKey::Named(WinitNamed::CapsLock)),
            Key::Unidentified
        );
        assert_eq!(
            map_key(&WinitKey::Character("Đ".into())),
            Key::Character("Đ".into())
        );
        assert_eq!(map_key(&WinitKey::Dead(None)), Key::Unidentified);
    }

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

    #[test]
    fn cursor_maps() {
        assert_eq!(map_cursor(CursorIcon::Text), WinitCursor::Text);
        assert_eq!(map_cursor(CursorIcon::Default), WinitCursor::Default);
    }
}
