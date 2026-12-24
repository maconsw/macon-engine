//! Cảm ứng thành sự kiện con trỏ (Android, iOS, web): ngón chạm đầu tiên đóng vai nút chính của chuột.

use winit::event::TouchPhase;

use crate::geometry::Point;
use crate::runtime::event::PlatformEvent;
use crate::runtime::input::{ButtonState, PointerButton};

/// Đổi sự kiện chạm thành sự kiện con trỏ hay không. Bật trên nền tảng di động và web (winit web báo chạm bằng
/// `WindowEvent::Touch`, không kèm sự kiện chuột); trên desktop native, cảm ứng vẫn chưa được hỗ trợ (issue #242).
pub(super) const TOUCH_IS_POINTER: bool = touch_is_pointer(
    cfg!(any(target_os = "android", target_os = "ios")),
    cfg!(target_arch = "wasm32"),
);

const fn touch_is_pointer(mobile: bool, web: bool) -> bool {
    mobile || web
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
    fn touch_becomes_the_pointer_on_mobile_and_web_only() {
        assert!(touch_is_pointer(true, false), "di động");
        assert!(touch_is_pointer(false, true), "web");
        assert!(!touch_is_pointer(false, false), "desktop");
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
}
