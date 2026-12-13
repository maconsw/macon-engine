//! Ánh xạ input của winit sang kiểu của Macon (chỗ DUY NHẤT đổi kiểu winit thành input của engine).

use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseButton as WinitButton, MouseScrollDelta};
use winit::keyboard::{Key as WinitKey, ModifiersState, NamedKey as WinitNamed};
use winit::window::CursorIcon as WinitCursor;

use crate::geometry::{Point, Rect};
use crate::runtime::input::{
    ButtonState, CursorIcon, Key, Modifiers, NamedKey, PointerButton, ScrollDelta,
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

pub(crate) fn map_cursor(icon: CursorIcon) -> WinitCursor {
    match icon {
        CursorIcon::Default => WinitCursor::Default,
        CursorIcon::Pointer => WinitCursor::Pointer,
        CursorIcon::Text => WinitCursor::Text,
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

    #[test]
    fn cursor_maps() {
        assert_eq!(map_cursor(CursorIcon::Text), WinitCursor::Text);
        assert_eq!(map_cursor(CursorIcon::Default), WinitCursor::Default);
    }
}
