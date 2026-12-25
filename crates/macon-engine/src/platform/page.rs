//! Quyết định của `web.rs` về `<canvas>` của trang, tách ra để test được trên native (`web.rs` chỉ biên dịch cho `wasm32`).

use std::collections::VecDeque;

use crate::geometry::Point;

/// Giá trị `touch-action` phải đặt lên canvas, biết giá trị đang khai trong thuộc tính `style` của nó (rỗng: chưa khai).
/// `None`: trang đã tự chọn.
pub(super) fn touch_action(inline: &str) -> Option<&'static str> {
    inline.is_empty().then_some("none")
}

/// Panic có ghi được lên canvas đang mang `data-macon-state` này không.
pub(super) fn panic_may_report(state: Option<&str>) -> bool {
    state != Some("failed")
}

/// Chỗ con trỏ (dp) của một lần cuộn. `at` là `offsetX`, `offsetY` (pixel CSS, tức dp) mà chính sự kiện `wheel` mang;
/// `None` hoặc số không hữu hạn: giữ chỗ đã biết. Chỗ đã biết có thể cũ: trang trượt dưới con trỏ đứng yên, hoặc trang vừa mở
/// với con trỏ nằm sẵn trên canvas, thì chưa có `CursorMoved` nào cho chỗ mới.
pub(super) fn wheel_position(known: Point, at: Option<(f64, f64)>) -> Point {
    match at {
        Some((x, y)) if x.is_finite() && y.is_finite() => Point::new(x as f32, y as f32),
        _ => known,
    }
}

/// `WheelEvent.DOM_DELTA_PAGE`.
const DELTA_PAGE: u32 = 2;

/// Chỗ của các lần `wheel` mà winit chưa chuyển tới. winit xếp hàng sự kiện khi vòng lặp bận hoặc ở `ControlFlow::Poll`, và
/// chuyển đúng thứ tự; mỗi `WindowEvent::MouseWheel` phải lấy đúng một lượt, kể cả khi engine bỏ sự kiện đó.
#[derive(Default)]
pub(super) struct WheelQueue(VecDeque<Option<(f64, f64)>>);

impl WheelQueue {
    /// Trình duyệt vừa báo một lần cuộn. Cuộn theo trang bị winit bỏ nên không có lượt.
    pub(super) fn heard(&mut self, delta_mode: u32, at: Option<(f64, f64)>) {
        if delta_mode != DELTA_PAGE {
            self.0.push_back(at);
        }
    }

    /// Chỗ của lần cuộn mà winit đang chuyển; `None` nếu không đọc được.
    pub(super) fn next(&mut self) -> Option<(f64, f64)> {
        self.0.pop_front().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_canvas_without_its_own_touch_action_takes_the_gestures() {
        assert_eq!(touch_action(""), Some("none"));
        assert_eq!(touch_action("pan-y"), None, "trang đã chọn");
    }

    /// Panic sau là hệ quả của panic đầu (wasm không tháo ngăn xếp): giữ lý do đầu tiên.
    #[test]
    fn only_the_first_failure_is_written_to_the_page() {
        for state in [None, Some("starting"), Some("ready")] {
            assert!(panic_may_report(state), "{state:?}");
        }
        assert!(!panic_may_report(Some("failed")));
    }

    #[test]
    fn a_wheel_happens_where_its_own_event_says() {
        let known = Point::new(10.0, 20.0);
        let at = |x, y| wheel_position(known, Some((x, y)));
        assert_eq!(at(300.5, 40.25), Point::new(300.5, 40.25));
        assert_eq!(at(0.0, 0.0), Point::new(0.0, 0.0), "góc canvas là chỗ thật");
        assert_eq!(wheel_position(known, None), known);
        assert_eq!(at(f64::NAN, 1.0), known);
        assert_eq!(at(1.0, f64::INFINITY), known);
    }

    /// Vòng lặp đang bận hay ở `ControlFlow::Poll` thì winit xếp hàng nhiều lần cuộn rồi mới chuyển.
    #[test]
    fn queued_wheels_keep_their_own_places() {
        let mut queue = WheelQueue::default();
        queue.heard(0, Some((1.0, 2.0)));
        queue.heard(1, None);
        queue.heard(0, Some((3.0, 4.0)));
        assert_eq!(queue.next(), Some((1.0, 2.0)));
        assert_eq!(queue.next(), None, "lần không đọc được chỗ vẫn chiếm lượt");
        assert_eq!(queue.next(), Some((3.0, 4.0)));
        assert_eq!(queue.next(), None);
    }

    /// winit không chuyển lần cuộn theo trang: giữ chỗ của nó thì mọi lần sau lệch một nhịp.
    #[test]
    fn a_wheel_that_winit_drops_takes_no_turn() {
        let mut queue = WheelQueue::default();
        queue.heard(2, Some((1.0, 2.0)));
        assert_eq!(queue.next(), None);
        queue.heard(2, Some((1.0, 2.0)));
        queue.heard(0, Some((3.0, 4.0)));
        assert_eq!(queue.next(), Some((3.0, 4.0)));
    }
}
