//! Cảm ứng thành sự kiện con trỏ (Windows, Android, iOS, web): ngón chạm đầu tiên đóng vai nút chính của chuột.

use winit::event::{ElementState, TouchPhase};
use winit::keyboard::{Key, NamedKey};

use crate::geometry::Point;
use crate::runtime::event::PlatformEvent;
use crate::runtime::input::{ButtonState, Modifiers, PointerButton};

use super::input::KeyInput;

/// Đổi sự kiện chạm thành sự kiện con trỏ hay không. Bật trên nền tảng di động, web và Windows: ở đó winit báo chạm (và
/// bút, trên Windows) bằng `WindowEvent::Touch`, không kèm sự kiện chuột. Linux và macOS: chưa hỗ trợ.
pub(super) const TOUCH_IS_POINTER: bool = touch_is_pointer(
    cfg!(any(target_os = "android", target_os = "ios")),
    cfg!(target_arch = "wasm32"),
    cfg!(windows),
);

/// Hệ thống có thể lấy mất ngón mà không báo hay không. winit trên Windows bỏ `WM_POINTERCAPTURECHANGED` nên không bao giờ
/// phát `TouchPhase::Cancelled`; nơi khác winit tự báo huỷ.
pub(super) const TOUCH_LOST_SILENTLY: bool = cfg!(windows);

const fn touch_is_pointer(mobile: bool, web: bool, windows: bool) -> bool {
    mobile || web || windows
}

/// Ngón đang đóng vai con trỏ. Các ngón khác bị bỏ qua tới khi ngón này rời màn hình; ngón còn lại không thế chỗ nó, chỉ
/// một lần chạm mới mới thành con trỏ.
///
/// Chuỗi sự kiện của một lần chạm:
/// - chạm: `PointerMoved`, rồi nhấn nút chính;
/// - kéo: `PointerMoved` khi vị trí đổi;
/// - nhấc: `PointerMoved` nếu vị trí đổi, nhả nút chính, rồi `PointerLeft` (không còn gì trỏ vào cửa sổ);
/// - hệ thống huỷ: `PointerLeft` TRƯỚC, rồi mới nhả nút chính, để ứng dụng phân biệt với một lần bấm.
#[derive(Debug, Default)]
pub(super) struct TouchPointer {
    /// Mã của ngón và vị trí cuối đã báo (dp).
    active: Option<(u64, Point)>,
}

impl TouchPointer {
    /// Sự kiện phải phát cho ngón `finger` ở `at` (dp).
    pub(super) fn event(
        &mut self,
        phase: TouchPhase,
        finger: u64,
        at: Point,
    ) -> Vec<PlatformEvent> {
        let Some((active, last)) = self.active else {
            if phase != TouchPhase::Started {
                return Vec::new();
            }
            self.active = Some((finger, at));
            return vec![moved(at), primary(ButtonState::Pressed, at)];
        };
        if finger != active {
            return Vec::new();
        }
        if phase == TouchPhase::Cancelled {
            return self.cancel();
        }
        let mut events = Vec::new();
        if at != last {
            events.push(moved(at));
        }
        self.active = Some((finger, at));
        if phase == TouchPhase::Ended {
            self.active = None;
            events.extend([
                primary(ButtonState::Released, at),
                PlatformEvent::PointerLeft,
            ]);
        }
        events
    }

    /// Bỏ lần chạm đang dở (hệ thống huỷ, hoặc ứng dụng bị treo giữa chừng). Không có thì không phát gì.
    pub(super) fn cancel(&mut self) -> Vec<PlatformEvent> {
        self.active.take().map_or_else(Vec::new, |(_, at)| {
            vec![
                PlatformEvent::PointerLeft,
                primary(ButtonState::Released, at),
            ]
        })
    }

    /// Sự kiện phải phát khi cửa sổ nhận hoặc mất focus. `lost_silently` (xem `TOUCH_LOST_SILENTLY`): mất focus thì huỷ lần
    /// chạm đang dở TRƯỚC `FocusChanged`, vì lần nhấc ngón có thể không tới, và ngón kẹt lại sẽ chặn mọi lần chạm sau.
    pub(super) fn focus_changed(
        &mut self,
        focused: bool,
        lost_silently: bool,
    ) -> Vec<PlatformEvent> {
        let mut events = if !focused && lost_silently {
            self.cancel()
        } else {
            Vec::new()
        };
        events.push(PlatformEvent::FocusChanged(focused));
        events
    }

    /// Sự kiện phải phát ở cuối một lượt mà menu hệ thống đang chờ mở (`menu_pending`) hay không: menu lấy mất ngón đang
    /// chạm, nên lần chạm bị huỷ trước khi menu mở.
    pub(super) fn before_menu(&mut self, menu_pending: bool) -> Vec<PlatformEvent> {
        if menu_pending {
            self.cancel()
        } else {
            Vec::new()
        }
    }

    /// Sự kiện phải phát trước phím `key`, kể cả khi phím đó bị nuốt. Alt+Space: winit báo phím rồi Windows mới mở menu hệ
    /// thống, nên đây là chỗ cuối cùng để huỷ lần chạm. `lost_silently`: xem `TOUCH_LOST_SILENTLY`.
    pub(super) fn before_key(
        &mut self,
        key: &KeyInput<'_>,
        modifiers: Modifiers,
        lost_silently: bool,
    ) -> Vec<PlatformEvent> {
        let opens_menu = key.state == ElementState::Pressed
            && !key.is_synthetic
            && modifiers.alt
            && *key.logical_key == Key::Named(NamedKey::Space);
        self.before_menu(lost_silently && opens_menu)
    }

    /// Sự kiện `event` của CHUỘT còn phải phát hay không. Ngón đang đóng vai con trỏ thì bỏ `PointerLeft` của chuột: ứng
    /// dụng sẽ hiểu nhầm là lần chạm bị huỷ. Lần chạm nào cũng tự kết thúc bằng `PointerLeft`, nên hover không kẹt.
    pub(super) fn mouse_event(&self, event: Option<PlatformEvent>) -> Option<PlatformEvent> {
        event.filter(|event| self.active.is_none() || *event != PlatformEvent::PointerLeft)
    }
}

fn moved(position: Point) -> PlatformEvent {
    PlatformEvent::PointerMoved { position }
}

/// Nhấn hoặc nhả nút chính.
fn primary(state: ButtonState, position: Point) -> PlatformEvent {
    PlatformEvent::PointerButton {
        button: PointerButton::Primary,
        state,
        position,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use TouchPhase::{Cancelled, Ended, Moved, Started};
    use winit::keyboard::{KeyCode, PhysicalKey};

    fn moved(x: f32) -> PlatformEvent {
        PlatformEvent::PointerMoved {
            position: Point::new(x, 5.0),
        }
    }

    fn button(state: ButtonState, x: f32) -> PlatformEvent {
        PlatformEvent::PointerButton {
            button: PointerButton::Primary,
            state,
            position: Point::new(x, 5.0),
        }
    }

    /// Phát từng bước `(pha, ngón, x)` và trả sự kiện của mỗi bước.
    fn run(steps: &[(TouchPhase, u64, f32)]) -> Vec<Vec<PlatformEvent>> {
        let mut touch = TouchPointer::default();
        steps
            .iter()
            .map(|&(phase, finger, x)| touch.event(phase, finger, Point::new(x, 5.0)))
            .collect()
    }

    use ButtonState::{Pressed, Released};

    #[test]
    fn touch_becomes_the_pointer_on_mobile_web_and_windows_only() {
        assert!(touch_is_pointer(true, false, false), "di động");
        assert!(touch_is_pointer(false, true, false), "web");
        assert!(touch_is_pointer(false, false, true), "Windows");
        assert!(!touch_is_pointer(false, false, false), "Linux, macOS");
    }

    #[test]
    fn a_tap_is_a_press_and_a_release_and_then_the_pointer_leaves() {
        assert_eq!(
            run(&[(Started, 7, 1.0), (Ended, 7, 1.0)]),
            [
                vec![moved(1.0), button(Pressed, 1.0)],
                vec![button(Released, 1.0), PlatformEvent::PointerLeft],
            ]
        );
    }

    #[test]
    fn a_drag_moves_the_pointer_and_releases_where_the_finger_lifts() {
        assert_eq!(
            run(&[(Started, 0, 1.0), (Moved, 0, 2.0), (Ended, 0, 3.0)])[1..],
            [
                vec![moved(2.0)],
                vec![
                    moved(3.0),
                    button(Released, 3.0),
                    PlatformEvent::PointerLeft
                ],
            ]
        );
    }

    /// Android báo mọi ngón mỗi khi một ngón di chuyển.
    #[test]
    fn a_finger_that_did_not_move_reports_nothing() {
        let steps = run(&[(Started, 0, 1.0), (Moved, 0, 1.0), (Moved, 0, 2.0)]);
        assert_eq!(steps[1..], [vec![], vec![moved(2.0)]]);
    }

    #[test]
    fn a_second_finger_never_becomes_the_pointer_while_it_stays_down() {
        assert_eq!(
            run(&[
                (Started, 0, 1.0),
                (Started, 1, 8.0),
                (Moved, 1, 9.0),
                (Ended, 0, 1.0),
                (Moved, 1, 10.0),
                (Ended, 1, 10.0),
                (Started, 1, 4.0),
            ]),
            [
                vec![moved(1.0), button(Pressed, 1.0)],
                vec![],
                vec![],
                vec![button(Released, 1.0), PlatformEvent::PointerLeft],
                vec![],
                vec![],
                vec![moved(4.0), button(Pressed, 4.0)],
            ]
        );
    }

    #[test]
    fn a_cancelled_touch_leaves_before_it_releases() {
        assert_eq!(
            run(&[(Started, 0, 1.0), (Cancelled, 0, 6.0), (Cancelled, 1, 6.0)])[1..],
            [
                vec![PlatformEvent::PointerLeft, button(Released, 1.0)],
                vec![],
            ]
        );
    }

    #[test]
    fn cancel_ends_the_touch_in_progress_once() {
        let mut touch = TouchPointer::default();
        assert_eq!(touch.cancel(), []);
        touch.event(Started, 3, Point::new(2.0, 5.0));
        assert_eq!(
            touch.cancel(),
            [PlatformEvent::PointerLeft, button(Released, 2.0)]
        );
        assert_eq!(touch.cancel(), []);
        // Ngón đó nhấc lên sau khi đã huỷ: không nhả lần thứ hai.
        assert_eq!(touch.event(Ended, 3, Point::new(2.0, 5.0)), []);
    }

    /// Ngón `3` đang chạm ở x = 2.
    fn touching() -> TouchPointer {
        let mut touch = TouchPointer::default();
        touch.event(Started, 3, Point::new(2.0, 5.0));
        touch
    }

    #[test]
    fn losing_focus_cancels_a_touch_the_system_may_take_silently() {
        let mut touch = touching();
        assert_eq!(
            touch.focus_changed(false, true),
            [
                PlatformEvent::PointerLeft,
                button(Released, 2.0),
                PlatformEvent::FocusChanged(false),
            ]
        );
        // Ngón cũ không bao giờ báo nhấc; lần chạm mới (mã khác) vẫn thành con trỏ.
        assert_eq!(
            touch.event(Started, 4, Point::new(6.0, 5.0)),
            [moved(6.0), button(Pressed, 6.0)]
        );
    }

    /// Chạm vào cửa sổ chưa có focus: focus có thể tới sau lần chạm, lần bấm vẫn còn.
    #[test]
    fn gaining_focus_keeps_the_touch() {
        let mut touch = touching();
        assert_eq!(
            touch.focus_changed(true, true),
            [PlatformEvent::FocusChanged(true)]
        );
        assert_eq!(
            touch.event(Ended, 3, Point::new(2.0, 5.0)),
            [button(Released, 2.0), PlatformEvent::PointerLeft]
        );
    }

    #[test]
    fn losing_focus_keeps_the_touch_where_the_system_reports_cancels() {
        let mut touch = touching();
        assert_eq!(
            touch.focus_changed(false, false),
            [PlatformEvent::FocusChanged(false)]
        );
        assert_eq!(
            touch.event(Ended, 3, Point::new(2.0, 5.0)),
            [button(Released, 2.0), PlatformEvent::PointerLeft]
        );
    }

    #[test]
    fn a_menu_about_to_open_cancels_the_touch_once() {
        let mut touch = touching();
        assert_eq!(touch.before_menu(false), [], "không có menu nào chờ");
        assert_eq!(
            touch.before_menu(true),
            [PlatformEvent::PointerLeft, button(Released, 2.0)]
        );
        // Chính hai sự kiện đó được phát khi menu vẫn còn chờ.
        assert_eq!(touch.before_menu(true), []);
    }

    /// Chuột rời cửa sổ, hoặc vào dải đổi cỡ của khung tự vẽ, khi ngón còn chạm.
    #[test]
    fn the_mouse_leaving_does_not_cancel_a_touch() {
        let left = || Some(PlatformEvent::PointerLeft);
        let mut touch = touching();
        assert_eq!(touch.mouse_event(left()), None);
        // Ngón thứ hai nhấc lên không kết thúc lần chạm.
        assert_eq!(touch.event(Ended, 4, Point::new(8.0, 5.0)), []);
        assert_eq!(touch.mouse_event(left()), None);
        // Ngón nhấc: ứng dụng vẫn nhận đủ, và từ đây chuột rời thì báo như thường.
        assert_eq!(
            touch.event(Ended, 3, Point::new(2.0, 5.0)),
            [button(Released, 2.0), PlatformEvent::PointerLeft]
        );
        assert_eq!(touch.mouse_event(left()), left());
    }

    #[test]
    fn a_cancelled_touch_still_leaves_after_the_mouse_left() {
        let mut touch = touching();
        assert_eq!(touch.mouse_event(Some(PlatformEvent::PointerLeft)), None);
        assert_eq!(
            touch.cancel(),
            [PlatformEvent::PointerLeft, button(Released, 2.0)]
        );
    }

    #[test]
    fn only_the_mouse_leaving_is_dropped_and_only_during_a_touch() {
        let left = Some(PlatformEvent::PointerLeft);
        assert_eq!(TouchPointer::default().mouse_event(left.clone()), left);
        // Chuột rê vẫn tới ứng dụng: ngón kẹt (hệ thống lấy mất mà không báo) không được làm chuột chết theo.
        assert_eq!(touching().mouse_event(Some(moved(9.0))), Some(moved(9.0)));
        assert_eq!(touching().mouse_event(None), None);
    }

    const ALT: Modifiers = Modifiers {
        shift: false,
        ctrl: false,
        alt: true,
        logo: false,
    };

    fn key(state: ElementState, code: KeyCode, logical_key: &Key) -> KeyInput<'_> {
        KeyInput {
            state,
            logical_key,
            physical_key: PhysicalKey::Code(code),
            text: None,
            repeat: false,
            is_synthetic: false,
        }
    }

    #[test]
    fn alt_space_cancels_a_touch_the_system_may_take_silently() {
        let space = Key::Named(NamedKey::Space);
        let press = key(ElementState::Pressed, KeyCode::Space, &space);
        let mut touch = touching();
        assert_eq!(
            touch.before_key(&press, ALT, true),
            [PlatformEvent::PointerLeft, button(Released, 2.0)]
        );
        // Phím lặp khi còn giữ: không nhả lần thứ hai.
        assert_eq!(touch.before_key(&press, ALT, true), []);
    }

    #[test]
    fn a_key_that_opens_no_menu_keeps_the_touch() {
        let space = Key::Named(NamedKey::Space);
        let a = Key::Character("a".into());
        let press = key(ElementState::Pressed, KeyCode::Space, &space);
        let release = key(ElementState::Released, KeyCode::Space, &space);
        let letter = key(ElementState::Pressed, KeyCode::KeyA, &a);
        let synthetic = KeyInput {
            is_synthetic: true,
            ..press
        };
        for (name, key, modifiers, lost_silently) in [
            ("không giữ Alt", press, Modifiers::default(), true),
            ("nhả Space", release, ALT, true),
            ("Alt+A", letter, ALT, true),
            ("phím winit tự dựng khi nhận focus", synthetic, ALT, true),
            ("nơi hệ thống tự báo huỷ", press, ALT, false),
        ] {
            let mut touch = touching();
            assert_eq!(
                touch.before_key(&key, modifiers, lost_silently),
                [],
                "{name}"
            );
            assert_eq!(
                touch.event(Ended, 3, Point::new(2.0, 5.0)),
                [button(Released, 2.0), PlatformEvent::PointerLeft],
                "{name}"
            );
        }
    }
}
