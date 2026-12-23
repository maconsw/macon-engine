//! Ánh xạ input của winit sang kiểu của Macon (chỗ DUY NHẤT đổi kiểu winit thành input của engine).

use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseButton as WinitButton, MouseScrollDelta};
use winit::keyboard::{
    Key as WinitKey, KeyCode, ModifiersState, NamedKey as WinitNamed, NativeKeyCode,
    PhysicalKey as WinitPhysical,
};
use winit::window::CursorIcon as WinitCursor;

use crate::geometry::{Point, Rect};
use crate::runtime::event::PlatformEvent;
use crate::runtime::input::{
    ButtonState, CursorIcon, Key, Modifiers, NamedKey, PhysicalKey, PointerButton, ScrollDelta,
    TextDedup, key_text,
};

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

/// Các trường của `winit::event::KeyEvent` sang `PlatformEvent::Key`: chỗ DUY NHẤT ghép phím
/// logic, phím vật lý và trạng thái của một lần gõ (`KeyEvent` có trường riêng nên không dựng
/// được ngoài winit; hàm nhận thẳng các trường để test được bằng dữ liệu giả).
pub(crate) fn map_key_event(
    state: ElementState,
    logical_key: &WinitKey,
    physical_key: WinitPhysical,
    repeat: bool,
    modifiers: Modifiers,
) -> PlatformEvent {
    PlatformEvent::Key {
        key: map_key(logical_key),
        physical: map_physical(physical_key),
        state: map_state(state),
        // Lần nhả không bao giờ là lặp. winit 0.30 trên Windows tính cờ bằng XOR hai bit của
        // `lParam` cả cho `WM_KEYUP`, nên có lần nhả tới với `repeat = true` (issue #346).
        repeat: repeat && state == ElementState::Pressed,
        modifiers,
        // `keyboard_events` đặt chữ (sau `TextDedup`); riêng hàm này không biết lần gõ có chữ không.
        text: None,
    }
}

/// Các trường của một `WindowEvent::KeyboardInput` mà engine dùng (`KeyEvent` không dựng được ngoài winit).
#[derive(Debug, Clone, Copy)]
pub(crate) struct KeyInput<'a> {
    pub(crate) state: ElementState,
    pub(crate) logical_key: &'a WinitKey,
    pub(crate) physical_key: WinitPhysical,
    pub(crate) text: Option<&'a str>,
    pub(crate) repeat: bool,
    pub(crate) is_synthetic: bool,
}

/// Các phím người dùng đã nhấn ở cửa sổ khác và còn giữ lúc cửa sổ nhận focus. winit báo chúng bằng một lần
/// NHẤN giả (Windows, X11); chúng không phải phím hay chữ gửi cho app, nên lần nhấn giả và mọi lần lặp thật
/// sau đó bị bỏ tới khi phím được nhả. Lần nhả (kể cả nhả giả lúc mất focus) luôn được phát, nếu không phím
/// nhấn trong app sẽ kẹt. Modifier không phụ thuộc vào đây: nó đến từ `ModifiersChanged`.
///
/// Phím được so theo phím vật lý. Trên Windows, winit 0.30 báo giả Enter bàn số và cụm mũi tên/Home/End/
/// PageUp/PageDown/Insert/Delete bằng phím vật lý khác (Enter chính, phím bàn số), nên lần lặp thật của các
/// phím này không khớp và vẫn được phát.
#[derive(Debug)]
pub(crate) struct HeldKeys {
    keys: Vec<WinitPhysical>,
    /// Lần lặp thật đầu tiên của phím giữ từ trước có mang `repeat = true` không. Windows có, nên ở đó lần
    /// nhấn `repeat = false` chắc chắn là lần nhấn mới. X11 thì không (winit 0.30, `xinput2` đặt lại
    /// `held_key_press` lúc mất focus), nên ở đó mọi lần nhấn trước lần nhả đều coi là lặp.
    first_repeat_is_flagged: bool,
}

impl HeldKeys {
    pub(crate) fn new(first_repeat_is_flagged: bool) -> Self {
        Self {
            keys: Vec::new(),
            first_repeat_is_flagged,
        }
    }

    /// Theo cách nền tảng đang chạy báo lần lặp đầu tiên.
    pub(crate) fn for_platform() -> Self {
        Self::new(cfg!(windows))
    }

    /// Ghi nhận `input`; `true` nếu nó thuộc phím giữ từ trước nên không được phát.
    fn swallows(&mut self, input: &KeyInput<'_>) -> bool {
        let key = input.physical_key;
        let held = self.keys.contains(&key);
        match input.state {
            ElementState::Pressed if input.is_synthetic => {
                if !held {
                    self.keys.push(key);
                }
                true
            }
            ElementState::Pressed if held && (input.repeat || !self.first_repeat_is_flagged) => {
                true
            }
            // Lần nhả, hoặc lần nhấn mới thật: phím không còn là phím giữ từ trước.
            _ => {
                self.keys.retain(|held| *held != key);
                false
            }
        }
    }

    /// Quên mọi phím: cửa sổ mất focus, hoặc IME đang nhận phím nên lần nhả có thể không tới.
    pub(crate) fn clear(&mut self) {
        self.keys.clear();
    }
}

/// Một lần gõ của winit (các trường của `KeyEvent`) sang các sự kiện gửi ứng dụng, theo thứ tự:
/// `Key`, rồi `TextInput` nếu lần gõ sinh văn bản chưa trùng với IME. `Key::text` là đúng chuỗi của
/// `TextInput` đó (sau `TextDedup`), `None` nếu không có: đó là nguồn của `TextInput` mà app đọc.
/// Nhánh `KeyboardInput` của `Runner::window_event` chỉ chuyển các trường vào đây, nên test hàm này
/// phủ cả việc phím vật lý đi thẳng từ winit (không đoán lại từ phím logic). `None`: phím giữ từ trước khi
/// cửa sổ nhận focus, không phát gì (xem [`HeldKeys`]).
pub(crate) fn keyboard_events(
    input: KeyInput<'_>,
    modifiers: Modifiers,
    dedup: &mut TextDedup,
    held: &mut HeldKeys,
) -> Option<(PlatformEvent, Option<PlatformEvent>)> {
    if held.swallows(&input) {
        return None;
    }
    let KeyInput {
        state,
        logical_key,
        physical_key,
        text,
        repeat,
        is_synthetic: _,
    } = input;
    let mapped = map_state(state);
    let text = (mapped == ButtonState::Pressed)
        .then(|| key_text(text, modifiers))
        .flatten()
        .and_then(|text| dedup.accept_key(text));
    if mapped == ButtonState::Released {
        dedup.key_released();
    }
    let key = map_key_event(state, logical_key, physical_key, repeat, modifiers);
    Some(match text {
        Some(text) => (
            key.with_text(text.clone()),
            Some(PlatformEvent::TextInput(text)),
        ),
        None => (key, None),
    })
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
        WinitNamed::Insert => NamedKey::Insert,
        WinitNamed::ContextMenu => NamedKey::ContextMenu,
        WinitNamed::Pause => NamedKey::Pause,
        WinitNamed::PrintScreen => NamedKey::PrintScreen,
        WinitNamed::ScrollLock => NamedKey::ScrollLock,
        WinitNamed::CapsLock => NamedKey::CapsLock,
        WinitNamed::NumLock => NamedKey::NumLock,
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
        WinitNamed::F13 => NamedKey::F13,
        WinitNamed::F14 => NamedKey::F14,
        WinitNamed::F15 => NamedKey::F15,
        WinitNamed::F16 => NamedKey::F16,
        WinitNamed::F17 => NamedKey::F17,
        WinitNamed::F18 => NamedKey::F18,
        WinitNamed::F19 => NamedKey::F19,
        WinitNamed::F20 => NamedKey::F20,
        WinitNamed::F21 => NamedKey::F21,
        WinitNamed::F22 => NamedKey::F22,
        WinitNamed::F23 => NamedKey::F23,
        WinitNamed::F24 => NamedKey::F24,
        _ => return None,
    })
}

/// Phím vật lý của winit sang [`PhysicalKey`]. Một `match` (O(1)), không cấp phát.
///
/// Phím winit có tên mà engine chưa đặt tên ra `Unnamed(thứ tự)`; phím winit không nhận ra ra
/// `Unidentified(mã quét gốc)`, giữ nguyên mã (không bao giờ trùng `Unnamed`: hai biến thể riêng).
pub(crate) fn map_physical(key: WinitPhysical) -> PhysicalKey {
    match key {
        WinitPhysical::Code(code) => map_code(code),
        WinitPhysical::Unidentified(native) => PhysicalKey::Unidentified(native_code(native)),
    }
}

/// Mã quét gốc, không đổi. `0` là mã dành cho "thiếu mã hoặc mã 0 của nguồn": hệ điều hành không
/// báo mã (`NativeKeyCode::Unidentified`) ra `0`, và mã gốc đúng bằng `0` (vd. `Xkb(0)`) cũng ra
/// `0`; hai trường hợp này không phân biệt được. Phân biệt chỉ có giá trị với mã khác `0` trong
/// cùng một nguồn.
fn native_code(native: NativeKeyCode) -> u32 {
    match native {
        NativeKeyCode::Unidentified => 0,
        NativeKeyCode::Windows(code) | NativeKeyCode::MacOS(code) => u32::from(code),
        NativeKeyCode::Xkb(code) | NativeKeyCode::Android(code) => code,
    }
}

fn map_code(code: KeyCode) -> PhysicalKey {
    use PhysicalKey as P;
    match code {
        KeyCode::KeyA => P::KeyA,
        KeyCode::KeyB => P::KeyB,
        KeyCode::KeyC => P::KeyC,
        KeyCode::KeyD => P::KeyD,
        KeyCode::KeyE => P::KeyE,
        KeyCode::KeyF => P::KeyF,
        KeyCode::KeyG => P::KeyG,
        KeyCode::KeyH => P::KeyH,
        KeyCode::KeyI => P::KeyI,
        KeyCode::KeyJ => P::KeyJ,
        KeyCode::KeyK => P::KeyK,
        KeyCode::KeyL => P::KeyL,
        KeyCode::KeyM => P::KeyM,
        KeyCode::KeyN => P::KeyN,
        KeyCode::KeyO => P::KeyO,
        KeyCode::KeyP => P::KeyP,
        KeyCode::KeyQ => P::KeyQ,
        KeyCode::KeyR => P::KeyR,
        KeyCode::KeyS => P::KeyS,
        KeyCode::KeyT => P::KeyT,
        KeyCode::KeyU => P::KeyU,
        KeyCode::KeyV => P::KeyV,
        KeyCode::KeyW => P::KeyW,
        KeyCode::KeyX => P::KeyX,
        KeyCode::KeyY => P::KeyY,
        KeyCode::KeyZ => P::KeyZ,
        KeyCode::Digit0 => P::Digit0,
        KeyCode::Digit1 => P::Digit1,
        KeyCode::Digit2 => P::Digit2,
        KeyCode::Digit3 => P::Digit3,
        KeyCode::Digit4 => P::Digit4,
        KeyCode::Digit5 => P::Digit5,
        KeyCode::Digit6 => P::Digit6,
        KeyCode::Digit7 => P::Digit7,
        KeyCode::Digit8 => P::Digit8,
        KeyCode::Digit9 => P::Digit9,
        KeyCode::Backquote => P::Backquote,
        KeyCode::Minus => P::Minus,
        KeyCode::Equal => P::Equal,
        KeyCode::BracketLeft => P::BracketLeft,
        KeyCode::BracketRight => P::BracketRight,
        KeyCode::Backslash => P::Backslash,
        KeyCode::Semicolon => P::Semicolon,
        KeyCode::Quote => P::Quote,
        KeyCode::Comma => P::Comma,
        KeyCode::Period => P::Period,
        KeyCode::Slash => P::Slash,
        KeyCode::IntlBackslash => P::IntlBackslash,
        KeyCode::IntlRo => P::IntlRo,
        KeyCode::IntlYen => P::IntlYen,
        KeyCode::Space => P::Space,
        KeyCode::Enter => P::Enter,
        KeyCode::Tab => P::Tab,
        KeyCode::Backspace => P::Backspace,
        KeyCode::Escape => P::Escape,
        KeyCode::CapsLock => P::CapsLock,
        KeyCode::ContextMenu => P::ContextMenu,
        KeyCode::ShiftLeft => P::ShiftLeft,
        KeyCode::ShiftRight => P::ShiftRight,
        KeyCode::ControlLeft => P::ControlLeft,
        KeyCode::ControlRight => P::ControlRight,
        KeyCode::AltLeft => P::AltLeft,
        KeyCode::AltRight => P::AltRight,
        KeyCode::SuperLeft => P::SuperLeft,
        KeyCode::SuperRight => P::SuperRight,
        KeyCode::Insert => P::Insert,
        KeyCode::Delete => P::Delete,
        KeyCode::Home => P::Home,
        KeyCode::End => P::End,
        KeyCode::PageUp => P::PageUp,
        KeyCode::PageDown => P::PageDown,
        KeyCode::ArrowUp => P::ArrowUp,
        KeyCode::ArrowDown => P::ArrowDown,
        KeyCode::ArrowLeft => P::ArrowLeft,
        KeyCode::ArrowRight => P::ArrowRight,
        KeyCode::PrintScreen => P::PrintScreen,
        KeyCode::ScrollLock => P::ScrollLock,
        KeyCode::Pause => P::Pause,
        KeyCode::NumLock => P::NumLock,
        KeyCode::Numpad0 => P::Numpad0,
        KeyCode::Numpad1 => P::Numpad1,
        KeyCode::Numpad2 => P::Numpad2,
        KeyCode::Numpad3 => P::Numpad3,
        KeyCode::Numpad4 => P::Numpad4,
        KeyCode::Numpad5 => P::Numpad5,
        KeyCode::Numpad6 => P::Numpad6,
        KeyCode::Numpad7 => P::Numpad7,
        KeyCode::Numpad8 => P::Numpad8,
        KeyCode::Numpad9 => P::Numpad9,
        KeyCode::NumpadAdd => P::NumpadAdd,
        KeyCode::NumpadSubtract => P::NumpadSubtract,
        KeyCode::NumpadMultiply => P::NumpadMultiply,
        KeyCode::NumpadDivide => P::NumpadDivide,
        KeyCode::NumpadDecimal => P::NumpadDecimal,
        KeyCode::NumpadComma => P::NumpadComma,
        KeyCode::NumpadEnter => P::NumpadEnter,
        KeyCode::NumpadEqual => P::NumpadEqual,
        KeyCode::F1 => P::F1,
        KeyCode::F2 => P::F2,
        KeyCode::F3 => P::F3,
        KeyCode::F4 => P::F4,
        KeyCode::F5 => P::F5,
        KeyCode::F6 => P::F6,
        KeyCode::F7 => P::F7,
        KeyCode::F8 => P::F8,
        KeyCode::F9 => P::F9,
        KeyCode::F10 => P::F10,
        KeyCode::F11 => P::F11,
        KeyCode::F12 => P::F12,
        KeyCode::F13 => P::F13,
        KeyCode::F14 => P::F14,
        KeyCode::F15 => P::F15,
        KeyCode::F16 => P::F16,
        KeyCode::F17 => P::F17,
        KeyCode::F18 => P::F18,
        KeyCode::F19 => P::F19,
        KeyCode::F20 => P::F20,
        KeyCode::F21 => P::F21,
        KeyCode::F22 => P::F22,
        KeyCode::F23 => P::F23,
        KeyCode::F24 => P::F24,
        other => match unnamed_index(other) {
            0 => P::Unidentified(0),
            index => P::Unnamed(index),
        },
    }
}

/// Thứ tự engine cấp cho phím winit có tên nhưng chưa có tên trong [`PhysicalKey`]: cố định, khác
/// nhau từng phím, từ `1`. Phím winit thêm ở bản sau (enum `#[non_exhaustive]`) ra `0` (không có
/// trong bảng; thành `Unidentified(0)`) cho tới khi được thêm vào bảng.
fn unnamed_index(code: KeyCode) -> u32 {
    match code {
        KeyCode::Convert => 1,
        KeyCode::KanaMode => 2,
        KeyCode::Lang1 => 3,
        KeyCode::Lang2 => 4,
        KeyCode::Lang3 => 5,
        KeyCode::Lang4 => 6,
        KeyCode::Lang5 => 7,
        KeyCode::NonConvert => 8,
        KeyCode::Help => 9,
        KeyCode::NumpadBackspace => 10,
        KeyCode::NumpadClear => 11,
        KeyCode::NumpadClearEntry => 12,
        KeyCode::NumpadHash => 13,
        KeyCode::NumpadMemoryAdd => 14,
        KeyCode::NumpadMemoryClear => 15,
        KeyCode::NumpadMemoryRecall => 16,
        KeyCode::NumpadMemoryStore => 17,
        KeyCode::NumpadMemorySubtract => 18,
        KeyCode::NumpadParenLeft => 19,
        KeyCode::NumpadParenRight => 20,
        KeyCode::NumpadStar => 21,
        KeyCode::Fn => 22,
        KeyCode::FnLock => 23,
        KeyCode::BrowserBack => 24,
        KeyCode::BrowserFavorites => 25,
        KeyCode::BrowserForward => 26,
        KeyCode::BrowserHome => 27,
        KeyCode::BrowserRefresh => 28,
        KeyCode::BrowserSearch => 29,
        KeyCode::BrowserStop => 30,
        KeyCode::Eject => 31,
        KeyCode::LaunchApp1 => 32,
        KeyCode::LaunchApp2 => 33,
        KeyCode::LaunchMail => 34,
        KeyCode::MediaPlayPause => 35,
        KeyCode::MediaSelect => 36,
        KeyCode::MediaStop => 37,
        KeyCode::MediaTrackNext => 38,
        KeyCode::MediaTrackPrevious => 39,
        KeyCode::Power => 40,
        KeyCode::Sleep => 41,
        KeyCode::AudioVolumeDown => 42,
        KeyCode::AudioVolumeMute => 43,
        KeyCode::AudioVolumeUp => 44,
        KeyCode::WakeUp => 45,
        KeyCode::Meta => 46,
        KeyCode::Hyper => 47,
        KeyCode::Turbo => 48,
        KeyCode::Abort => 49,
        KeyCode::Resume => 50,
        KeyCode::Suspend => 51,
        KeyCode::Again => 52,
        KeyCode::Copy => 53,
        KeyCode::Cut => 54,
        KeyCode::Find => 55,
        KeyCode::Open => 56,
        KeyCode::Paste => 57,
        KeyCode::Props => 58,
        KeyCode::Select => 59,
        KeyCode::Undo => 60,
        KeyCode::Hiragana => 61,
        KeyCode::Katakana => 62,
        KeyCode::F25 => 63,
        KeyCode::F26 => 64,
        KeyCode::F27 => 65,
        KeyCode::F28 => 66,
        KeyCode::F29 => 67,
        KeyCode::F30 => 68,
        KeyCode::F31 => 69,
        KeyCode::F32 => 70,
        KeyCode::F33 => 71,
        KeyCode::F34 => 72,
        KeyCode::F35 => 73,
        _ => 0,
    }
}

pub(crate) fn map_cursor(icon: CursorIcon) -> WinitCursor {
    match icon {
        CursorIcon::Default => WinitCursor::Default,
        CursorIcon::Pointer => WinitCursor::Pointer,
        CursorIcon::Text => WinitCursor::Text,
        CursorIcon::ColResize => WinitCursor::ColResize,
        CursorIcon::RowResize => WinitCursor::RowResize,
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

    /// Một `KeyboardInput` qua `keyboard_events`; trả tên các sự kiện app nhận.
    fn typed(
        held: &mut HeldKeys,
        code: KeyCode,
        state: ElementState,
        repeat: bool,
        is_synthetic: bool,
    ) -> &'static str {
        let input = KeyInput {
            state,
            logical_key: &WinitKey::Character("a".into()),
            physical_key: WinitPhysical::Code(code),
            text: (state == ElementState::Pressed).then_some("a"),
            repeat,
            is_synthetic,
        };
        let mut dedup = TextDedup::default();
        match keyboard_events(input, Modifiers::default(), &mut dedup, held) {
            None => "không",
            Some((_, None)) => "Key",
            Some((_, Some(_))) => "Key+Text",
        }
    }

    const DOWN: ElementState = ElementState::Pressed;
    const UP: ElementState = ElementState::Released;

    #[test]
    fn a_release_is_never_a_repeat() {
        // winit 0.30 trên Windows tính `repeat` từ hai bit của `lParam`, cả cho `WM_KEYUP` (issue #346).
        let input = KeyInput {
            state: UP,
            logical_key: &WinitKey::Character("a".into()),
            physical_key: WinitPhysical::Code(KeyCode::KeyA),
            text: None,
            repeat: true,
            is_synthetic: false,
        };
        let mut dedup = TextDedup::default();
        let mut held = HeldKeys::new(true);
        let (event, text) =
            keyboard_events(input, Modifiers::default(), &mut dedup, &mut held).expect("lần nhả");
        assert!(
            matches!(
                event,
                PlatformEvent::Key {
                    state: ButtonState::Released,
                    repeat: false,
                    ..
                }
            ),
            "{event:?}"
        );
        assert_eq!(text, None);
    }

    #[test]
    fn only_the_synthetic_press_is_dropped() {
        for flagged in [true, false] {
            let mut held = HeldKeys::new(flagged);
            let a = KeyCode::KeyA;
            assert_eq!(typed(&mut held, a, DOWN, false, false), "Key+Text");
            assert_eq!(typed(&mut held, a, DOWN, true, false), "Key+Text");
            assert_eq!(
                typed(&mut held, a, UP, false, true),
                "Key",
                "bỏ lần nhả giả thì phím kẹt sau khi mất focus"
            );
            assert_eq!(
                typed(&mut held, a, DOWN, false, true),
                "không",
                "phím giữ từ cửa sổ khác không phải phím của app"
            );
        }
    }

    #[test]
    fn a_key_held_before_focus_types_nothing_until_it_is_released() {
        // X11 (`flagged = false`): lần lặp thật đầu tiên mang `repeat = false` (issue #245).
        for flagged in [true, false] {
            let mut held = HeldKeys::new(flagged);
            let a = KeyCode::KeyA;
            assert_eq!(typed(&mut held, a, DOWN, false, true), "không");
            assert_eq!(
                typed(&mut held, a, DOWN, flagged, false),
                "không",
                "lần lặp thật đầu tiên, flagged = {flagged}"
            );
            assert_eq!(typed(&mut held, a, DOWN, true, false), "không");
            // Phím khác vẫn gõ được trong lúc đó.
            assert_eq!(
                typed(&mut held, KeyCode::KeyB, DOWN, false, false),
                "Key+Text"
            );
            assert_eq!(typed(&mut held, a, DOWN, true, false), "không");
            assert_eq!(typed(&mut held, a, UP, false, false), "Key");
            assert_eq!(typed(&mut held, a, DOWN, false, false), "Key+Text");
            assert_eq!(typed(&mut held, a, DOWN, true, false), "Key+Text");
        }
    }

    #[test]
    fn an_unflagged_press_is_a_new_press_where_repeats_are_always_flagged() {
        // Windows: lần nhả có thể không khớp phím vật lý của lần nhấn giả (Enter bàn số, cụm mũi tên/Home/End/
        // PageUp/PageDown/Insert/Delete), nên phím còn ghi là giữ. Lần nhấn mới (`repeat = false`) vẫn phải tới app, và các lần lặp của nó cũng vậy.
        let mut held = HeldKeys::new(true);
        let enter = KeyCode::Enter;
        assert_eq!(typed(&mut held, enter, DOWN, false, true), "không");
        assert_eq!(typed(&mut held, enter, DOWN, false, false), "Key+Text");
        assert_eq!(typed(&mut held, enter, DOWN, true, false), "Key+Text");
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
        // Phím mở rộng (E-KEY): không còn rơi về `Unidentified`.
        for (winit, expected) in [
            (WinitNamed::Insert, NamedKey::Insert),
            (WinitNamed::ContextMenu, NamedKey::ContextMenu),
            (WinitNamed::Pause, NamedKey::Pause),
            (WinitNamed::PrintScreen, NamedKey::PrintScreen),
            (WinitNamed::ScrollLock, NamedKey::ScrollLock),
            (WinitNamed::CapsLock, NamedKey::CapsLock),
            (WinitNamed::NumLock, NamedKey::NumLock),
            (WinitNamed::F13, NamedKey::F13),
            (WinitNamed::F14, NamedKey::F14),
            (WinitNamed::F15, NamedKey::F15),
            (WinitNamed::F16, NamedKey::F16),
            (WinitNamed::F17, NamedKey::F17),
            (WinitNamed::F18, NamedKey::F18),
            (WinitNamed::F19, NamedKey::F19),
            (WinitNamed::F20, NamedKey::F20),
            (WinitNamed::F21, NamedKey::F21),
            (WinitNamed::F22, NamedKey::F22),
            (WinitNamed::F23, NamedKey::F23),
            (WinitNamed::F24, NamedKey::F24),
        ] {
            assert_eq!(
                map_key(&WinitKey::Named(winit)),
                Key::Named(expected),
                "{winit:?}"
            );
        }
        // Phím có tên nhưng engine chưa hỗ trợ vẫn là `Unidentified`.
        assert_eq!(
            map_key(&WinitKey::Named(WinitNamed::Shift)),
            Key::Unidentified
        );
        assert_eq!(
            map_key(&WinitKey::Character("Đ".into())),
            Key::Character("Đ".into())
        );
        assert_eq!(map_key(&WinitKey::Dead(None)), Key::Unidentified);
    }

    /// Mọi `KeyCode` có tên trong `PhysicalKey`, theo đúng thứ tự khai báo của `PhysicalKey`.
    const NAMED_CODES: &[(KeyCode, PhysicalKey)] = {
        use PhysicalKey as P;
        &[
            (KeyCode::KeyA, P::KeyA),
            (KeyCode::KeyB, P::KeyB),
            (KeyCode::KeyC, P::KeyC),
            (KeyCode::KeyD, P::KeyD),
            (KeyCode::KeyE, P::KeyE),
            (KeyCode::KeyF, P::KeyF),
            (KeyCode::KeyG, P::KeyG),
            (KeyCode::KeyH, P::KeyH),
            (KeyCode::KeyI, P::KeyI),
            (KeyCode::KeyJ, P::KeyJ),
            (KeyCode::KeyK, P::KeyK),
            (KeyCode::KeyL, P::KeyL),
            (KeyCode::KeyM, P::KeyM),
            (KeyCode::KeyN, P::KeyN),
            (KeyCode::KeyO, P::KeyO),
            (KeyCode::KeyP, P::KeyP),
            (KeyCode::KeyQ, P::KeyQ),
            (KeyCode::KeyR, P::KeyR),
            (KeyCode::KeyS, P::KeyS),
            (KeyCode::KeyT, P::KeyT),
            (KeyCode::KeyU, P::KeyU),
            (KeyCode::KeyV, P::KeyV),
            (KeyCode::KeyW, P::KeyW),
            (KeyCode::KeyX, P::KeyX),
            (KeyCode::KeyY, P::KeyY),
            (KeyCode::KeyZ, P::KeyZ),
            (KeyCode::Digit0, P::Digit0),
            (KeyCode::Digit1, P::Digit1),
            (KeyCode::Digit2, P::Digit2),
            (KeyCode::Digit3, P::Digit3),
            (KeyCode::Digit4, P::Digit4),
            (KeyCode::Digit5, P::Digit5),
            (KeyCode::Digit6, P::Digit6),
            (KeyCode::Digit7, P::Digit7),
            (KeyCode::Digit8, P::Digit8),
            (KeyCode::Digit9, P::Digit9),
            (KeyCode::Backquote, P::Backquote),
            (KeyCode::Minus, P::Minus),
            (KeyCode::Equal, P::Equal),
            (KeyCode::BracketLeft, P::BracketLeft),
            (KeyCode::BracketRight, P::BracketRight),
            (KeyCode::Backslash, P::Backslash),
            (KeyCode::Semicolon, P::Semicolon),
            (KeyCode::Quote, P::Quote),
            (KeyCode::Comma, P::Comma),
            (KeyCode::Period, P::Period),
            (KeyCode::Slash, P::Slash),
            (KeyCode::IntlBackslash, P::IntlBackslash),
            (KeyCode::IntlRo, P::IntlRo),
            (KeyCode::IntlYen, P::IntlYen),
            (KeyCode::Space, P::Space),
            (KeyCode::Enter, P::Enter),
            (KeyCode::Tab, P::Tab),
            (KeyCode::Backspace, P::Backspace),
            (KeyCode::Escape, P::Escape),
            (KeyCode::CapsLock, P::CapsLock),
            (KeyCode::ContextMenu, P::ContextMenu),
            (KeyCode::ShiftLeft, P::ShiftLeft),
            (KeyCode::ShiftRight, P::ShiftRight),
            (KeyCode::ControlLeft, P::ControlLeft),
            (KeyCode::ControlRight, P::ControlRight),
            (KeyCode::AltLeft, P::AltLeft),
            (KeyCode::AltRight, P::AltRight),
            (KeyCode::SuperLeft, P::SuperLeft),
            (KeyCode::SuperRight, P::SuperRight),
            (KeyCode::Insert, P::Insert),
            (KeyCode::Delete, P::Delete),
            (KeyCode::Home, P::Home),
            (KeyCode::End, P::End),
            (KeyCode::PageUp, P::PageUp),
            (KeyCode::PageDown, P::PageDown),
            (KeyCode::ArrowUp, P::ArrowUp),
            (KeyCode::ArrowDown, P::ArrowDown),
            (KeyCode::ArrowLeft, P::ArrowLeft),
            (KeyCode::ArrowRight, P::ArrowRight),
            (KeyCode::PrintScreen, P::PrintScreen),
            (KeyCode::ScrollLock, P::ScrollLock),
            (KeyCode::Pause, P::Pause),
            (KeyCode::NumLock, P::NumLock),
            (KeyCode::Numpad0, P::Numpad0),
            (KeyCode::Numpad1, P::Numpad1),
            (KeyCode::Numpad2, P::Numpad2),
            (KeyCode::Numpad3, P::Numpad3),
            (KeyCode::Numpad4, P::Numpad4),
            (KeyCode::Numpad5, P::Numpad5),
            (KeyCode::Numpad6, P::Numpad6),
            (KeyCode::Numpad7, P::Numpad7),
            (KeyCode::Numpad8, P::Numpad8),
            (KeyCode::Numpad9, P::Numpad9),
            (KeyCode::NumpadAdd, P::NumpadAdd),
            (KeyCode::NumpadSubtract, P::NumpadSubtract),
            (KeyCode::NumpadMultiply, P::NumpadMultiply),
            (KeyCode::NumpadDivide, P::NumpadDivide),
            (KeyCode::NumpadDecimal, P::NumpadDecimal),
            (KeyCode::NumpadComma, P::NumpadComma),
            (KeyCode::NumpadEnter, P::NumpadEnter),
            (KeyCode::NumpadEqual, P::NumpadEqual),
            (KeyCode::F1, P::F1),
            (KeyCode::F2, P::F2),
            (KeyCode::F3, P::F3),
            (KeyCode::F4, P::F4),
            (KeyCode::F5, P::F5),
            (KeyCode::F6, P::F6),
            (KeyCode::F7, P::F7),
            (KeyCode::F8, P::F8),
            (KeyCode::F9, P::F9),
            (KeyCode::F10, P::F10),
            (KeyCode::F11, P::F11),
            (KeyCode::F12, P::F12),
            (KeyCode::F13, P::F13),
            (KeyCode::F14, P::F14),
            (KeyCode::F15, P::F15),
            (KeyCode::F16, P::F16),
            (KeyCode::F17, P::F17),
            (KeyCode::F18, P::F18),
            (KeyCode::F19, P::F19),
            (KeyCode::F20, P::F20),
            (KeyCode::F21, P::F21),
            (KeyCode::F22, P::F22),
            (KeyCode::F23, P::F23),
            (KeyCode::F24, P::F24),
        ]
    };

    /// Mọi `KeyCode` còn lại của winit (chưa có tên trong `PhysicalKey`). Cùng `NAMED_CODES` là các
    /// biến thể của `KeyCode` ở phiên bản winit ghi trong `Cargo.lock`
    /// (`key_code_tables_were_written_for_the_locked_winit`).
    ///
    /// Giới hạn: `KeyCode` là `#[non_exhaustive]` và winit không cho liệt kê biến thể lúc chạy, nên
    /// KHÔNG có cách tự động phát hiện biến thể mới; chỉ bắt được việc nâng phiên bản winit.
    const UNNAMED_CODES: &[KeyCode] = &[
        KeyCode::Convert,
        KeyCode::KanaMode,
        KeyCode::Lang1,
        KeyCode::Lang2,
        KeyCode::Lang3,
        KeyCode::Lang4,
        KeyCode::Lang5,
        KeyCode::NonConvert,
        KeyCode::Help,
        KeyCode::NumpadBackspace,
        KeyCode::NumpadClear,
        KeyCode::NumpadClearEntry,
        KeyCode::NumpadHash,
        KeyCode::NumpadMemoryAdd,
        KeyCode::NumpadMemoryClear,
        KeyCode::NumpadMemoryRecall,
        KeyCode::NumpadMemoryStore,
        KeyCode::NumpadMemorySubtract,
        KeyCode::NumpadParenLeft,
        KeyCode::NumpadParenRight,
        KeyCode::NumpadStar,
        KeyCode::Fn,
        KeyCode::FnLock,
        KeyCode::BrowserBack,
        KeyCode::BrowserFavorites,
        KeyCode::BrowserForward,
        KeyCode::BrowserHome,
        KeyCode::BrowserRefresh,
        KeyCode::BrowserSearch,
        KeyCode::BrowserStop,
        KeyCode::Eject,
        KeyCode::LaunchApp1,
        KeyCode::LaunchApp2,
        KeyCode::LaunchMail,
        KeyCode::MediaPlayPause,
        KeyCode::MediaSelect,
        KeyCode::MediaStop,
        KeyCode::MediaTrackNext,
        KeyCode::MediaTrackPrevious,
        KeyCode::Power,
        KeyCode::Sleep,
        KeyCode::AudioVolumeDown,
        KeyCode::AudioVolumeMute,
        KeyCode::AudioVolumeUp,
        KeyCode::WakeUp,
        KeyCode::Meta,
        KeyCode::Hyper,
        KeyCode::Turbo,
        KeyCode::Abort,
        KeyCode::Resume,
        KeyCode::Suspend,
        KeyCode::Again,
        KeyCode::Copy,
        KeyCode::Cut,
        KeyCode::Find,
        KeyCode::Open,
        KeyCode::Paste,
        KeyCode::Props,
        KeyCode::Select,
        KeyCode::Undo,
        KeyCode::Hiragana,
        KeyCode::Katakana,
        KeyCode::F25,
        KeyCode::F26,
        KeyCode::F27,
        KeyCode::F28,
        KeyCode::F29,
        KeyCode::F30,
        KeyCode::F31,
        KeyCode::F32,
        KeyCode::F33,
        KeyCode::F34,
        KeyCode::F35,
    ];

    #[test]
    fn physical_named_codes_map_one_to_one() {
        assert_eq!(NAMED_CODES.len(), 121);
        for &(code, expected) in NAMED_CODES {
            assert_eq!(
                map_physical(WinitPhysical::Code(code)),
                expected,
                "{code:?}"
            );
        }
    }

    #[test]
    fn physical_unnamed_codes_get_distinct_engine_indexes() {
        assert_eq!(UNNAMED_CODES.len(), 73);
        for &code in UNNAMED_CODES {
            let PhysicalKey::Unnamed(index) = map_physical(WinitPhysical::Code(code)) else {
                panic!("{code:?} phải là Unnamed");
            };
            assert_ne!(index, 0, "{code:?}: thiếu trong bảng unnamed_index");
        }
    }

    /// Phiên bản winit trong `Cargo.lock` (tệp khoá ở gốc workspace).
    fn locked_winit_version() -> String {
        let lock = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.lock"));
        let mut lines = lock.lines();
        while let Some(line) = lines.next() {
            if line.trim() == "name = \"winit\"" {
                let version = lines.next().expect("dòng version sau name");
                return version
                    .trim()
                    .strip_prefix("version = \"")
                    .and_then(|v| v.strip_suffix('"'))
                    .expect("version = \"..\"")
                    .to_owned();
            }
        }
        panic!("Cargo.lock không có winit");
    }

    #[test]
    fn key_code_tables_were_written_for_the_locked_winit() {
        // `KeyCode` là `#[non_exhaustive]`, không liệt kê được lúc chạy: bảng `NAMED_CODES`,
        // `UNNAMED_CODES`, `map_code` và `unnamed_index` được viết tay theo đúng phiên bản này.
        // Test này chỉ bắt việc nâng winit; khi nó đỏ, đối chiếu `KeyCode` của bản mới với các
        // bảng đó (biến thể mới sẽ ra `Unidentified(0)` cho tới khi được thêm vào).
        assert_eq!(
            locked_winit_version(),
            "0.30.13",
            "winit đổi phiên bản: rà lại biến thể `KeyCode` mới rồi cập nhật bảng và hằng này"
        );
    }

    #[test]
    fn physical_mapping_is_injective_over_the_listed_winit_codes() {
        // Hai phím khác nhau (trong các bảng liệt kê) không bao giờ ra cùng `PhysicalKey`: ghép
        // nhấn/nhả không nhầm phím. Không có phím nào rơi về `Unidentified` (tức là thiếu bảng).
        let all: Vec<PhysicalKey> = NAMED_CODES
            .iter()
            .map(|&(code, _)| code)
            .chain(UNNAMED_CODES.iter().copied())
            .map(|code| map_physical(WinitPhysical::Code(code)))
            .collect();
        assert_eq!(all.len(), NAMED_CODES.len() + UNNAMED_CODES.len());
        assert!(
            all.iter()
                .all(|key| !matches!(key, PhysicalKey::Unidentified(_)))
        );
        let distinct: std::collections::HashSet<PhysicalKey> = all.iter().copied().collect();
        assert_eq!(distinct.len(), all.len());
    }

    #[test]
    fn physical_native_codes_pass_through_without_the_engine_bit() {
        let native = |code| map_physical(WinitPhysical::Unidentified(code));
        assert_eq!(
            native(NativeKeyCode::Windows(0xE05F)),
            PhysicalKey::Unidentified(0xE05F)
        );
        assert_eq!(
            native(NativeKeyCode::MacOS(0x7F)),
            PhysicalKey::Unidentified(0x7F)
        );
        assert_eq!(
            native(NativeKeyCode::Xkb(300)),
            PhysicalKey::Unidentified(300)
        );
        assert_eq!(
            native(NativeKeyCode::Android(42)),
            PhysicalKey::Unidentified(42)
        );
        // Mã gốc giữ nguyên kể cả bit cao: không va chạm với mã khác và không với `Unnamed`.
        assert_eq!(
            native(NativeKeyCode::Xkb(0x8000_0005)),
            PhysicalKey::Unidentified(0x8000_0005)
        );
        assert_ne!(
            native(NativeKeyCode::Xkb(5)),
            native(NativeKeyCode::Xkb(0x8000_0005))
        );
        assert_eq!(
            native(NativeKeyCode::Android(u32::MAX)),
            PhysicalKey::Unidentified(u32::MAX)
        );
        assert_ne!(
            native(NativeKeyCode::Xkb(5)),
            map_physical(WinitPhysical::Code(KeyCode::Lang3)) // Unnamed(5)
        );
        assert_eq!(
            native(NativeKeyCode::Unidentified),
            PhysicalKey::Unidentified(0)
        );
    }

    #[test]
    fn key_event_translation_keeps_each_field_in_its_own_slot() {
        let shift = Modifiers {
            shift: true,
            ..Modifiers::default()
        };
        let none = Modifiers::default();
        let bang = WinitKey::Character("!".into());
        let one = WinitKey::Character("1".into());
        let digit1 = || WinitPhysical::Code(KeyCode::Digit1);
        // Shift+1: nhấn ra "!", rồi nhả sau khi thả Shift ra "1"; cùng phím vật lý `Digit1`.
        assert_eq!(
            map_key_event(ElementState::Pressed, &bang, digit1(), false, shift),
            PlatformEvent::Key {
                key: Key::Character("!".into()),
                physical: PhysicalKey::Digit1,
                state: ButtonState::Pressed,
                repeat: false,
                modifiers: shift,
                text: None,
            }
        );
        assert_eq!(
            map_key_event(ElementState::Released, &one, digit1(), false, none),
            PlatformEvent::Key {
                key: Key::Character("1".into()),
                physical: PhysicalKey::Digit1,
                state: ButtonState::Released,
                repeat: false,
                modifiers: none,
                text: None,
            }
        );
        // `repeat` đi thẳng, phím lặp vẫn có phím vật lý.
        assert_eq!(
            map_key_event(ElementState::Pressed, &one, digit1(), true, none),
            PlatformEvent::Key {
                key: Key::Character("1".into()),
                physical: PhysicalKey::Digit1,
                state: ButtonState::Pressed,
                repeat: true,
                modifiers: none,
                text: None,
            }
        );
        // AZERTY: phím ở vị trí Q của US ra "a" logic, `KeyQ` vật lý (không suy từ phím logic).
        assert_eq!(
            map_key_event(
                ElementState::Pressed,
                &WinitKey::Character("a".into()),
                WinitPhysical::Code(KeyCode::KeyQ),
                false,
                none
            ),
            PlatformEvent::Key {
                key: Key::Character("a".into()),
                physical: PhysicalKey::KeyQ,
                state: ButtonState::Pressed,
                repeat: false,
                modifiers: none,
                text: None,
            }
        );
        // Phím logic không nhận ra nhưng vật lý có tên, và ngược lại (mã quét gốc).
        assert_eq!(
            map_key_event(
                ElementState::Pressed,
                &WinitKey::Named(WinitNamed::Shift),
                WinitPhysical::Code(KeyCode::ShiftLeft),
                false,
                none
            ),
            PlatformEvent::Key {
                key: Key::Unidentified,
                physical: PhysicalKey::ShiftLeft,
                state: ButtonState::Pressed,
                repeat: false,
                modifiers: none,
                text: None,
            }
        );
        assert_eq!(
            map_key_event(
                ElementState::Released,
                &WinitKey::Named(WinitNamed::Enter),
                WinitPhysical::Unidentified(NativeKeyCode::Windows(0xE05F)),
                false,
                none
            ),
            PlatformEvent::Key {
                key: Key::Named(NamedKey::Enter),
                physical: PhysicalKey::Unidentified(0xE05F),
                state: ButtonState::Released,
                repeat: false,
                modifiers: none,
                text: None,
            }
        );
    }

    #[test]
    fn physical_ignores_shift_and_layout() {
        // Cùng vị trí phím, phím logic khác nhau (Shift, AZERTY): phím vật lý như nhau.
        assert_eq!(
            map_physical(WinitPhysical::Code(KeyCode::Digit1)),
            PhysicalKey::Digit1
        );
        assert_eq!(
            map_key(&WinitKey::Character("!".into())),
            Key::Character("!".into())
        );
        assert_eq!(
            map_key(&WinitKey::Character("1".into())),
            Key::Character("1".into())
        );
        assert_eq!(
            map_physical(WinitPhysical::Code(KeyCode::KeyQ)),
            PhysicalKey::KeyQ
        );
    }

    #[test]
    fn cursor_maps() {
        for (icon, expected) in [
            (CursorIcon::Default, WinitCursor::Default),
            (CursorIcon::Pointer, WinitCursor::Pointer),
            (CursorIcon::Text, WinitCursor::Text),
            (CursorIcon::ColResize, WinitCursor::ColResize),
            (CursorIcon::RowResize, WinitCursor::RowResize),
        ] {
            assert_eq!(map_cursor(icon), expected, "{icon:?}");
        }
    }
}
