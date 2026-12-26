//! Quyết định của `web.rs` về `<canvas>` của trang, tách ra để test được trên native (`web.rs` chỉ biên dịch cho `wasm32`).

use std::collections::VecDeque;
use std::time::Duration;

use winit::error::EventLoopError;

use crate::error::Error;
use crate::geometry::Point;
use crate::runtime::event::PlatformEvent;
use crate::runtime::input::{PinchPhase, ScrollDelta};
use crate::time::Instant;

/// Giá trị `touch-action` phải đặt lên canvas, biết giá trị đang khai trong thuộc tính `style` của nó (rỗng: chưa khai).
/// `None`: trang đã tự chọn.
pub(super) fn touch_action(inline: &str) -> Option<&'static str> {
    inline.is_empty().then_some("none")
}

/// Panic có ghi được lên canvas đang mang `data-macon-state` này không. `stopped`: ứng dụng đã bị thả, panic là của mã khác.
pub(super) fn panic_may_report(state: Option<&str>) -> bool {
    !matches!(state, Some("failed" | "stopped"))
}

/// Trạng thái phải ghi khi ứng dụng đã bị thả, biết trạng thái canvas đang mang. `None`: giữ nguyên lỗi đã ghi.
pub(super) fn end_state(state: Option<&str>) -> Option<&'static str> {
    (state != Some("failed")).then_some("stopped")
}

/// Lỗi mà `run_on_canvas` trả ngay có ghi được lên canvas đang mang trạng thái này không. Không, khi trạng thái là của một
/// lần chạy khác còn sống.
pub(super) fn may_write_start_error(state: Option<&str>) -> bool {
    !matches!(state, Some("starting" | "ready"))
}

/// Lỗi khi winit không cho tạo vòng lặp. Câu của winit cho lần chạy lại quá sớm ("EventLoop can't be recreated") không nói
/// trang phải làm gì.
pub(super) fn event_loop_error(error: &EventLoopError) -> Error {
    Error::EventLoop(match error {
        EventLoopError::RecreationAttempt => "an application of this wasm module is still running or stopping, and a \
             module runs one canvas at a time: wait until its canvas has data-macon-state=\"stopped\", then start again \
             (after a panic, reload the page)"
            .into(),
        other => other.to_string(),
    })
}

/// Khoảng giữa hai lần hỏi canvas không có diện tích còn ở trong trang không.
const DETACH_CHECK: Duration = Duration::from_secs(5);

/// Phát hiện canvas bị gỡ khỏi trang mà trang không gọi `stop_on_canvas`. Canvas bị gỡ thì `ResizeObserver` báo cỡ 0, nhưng canvas
/// bị ẩn cũng vậy: hỏi `isConnected` cách quãng, hai lần liền không còn trong trang mới dừng, để canvas đang được chuyển chỗ
/// không bị dừng.
#[derive(Default)]
pub(super) struct DetachWatch {
    check_at: Option<Instant>,
    /// Lần hỏi trước canvas đã rời trang.
    away: bool,
}

impl DetachWatch {
    /// Cỡ canvas vừa đổi; có diện tích thì nó còn trong trang.
    pub(super) fn resized(&mut self, has_area: bool, now: Instant) {
        if has_area {
            *self = Self::default();
        } else if self.check_at.is_none() {
            self.check_at = Some(now + DETACH_CHECK);
        }
    }

    /// Lúc vòng lặp phải thức để gọi `check`.
    pub(super) fn deadline(&self) -> Option<Instant> {
        self.check_at
    }

    /// `true`, đúng một lần: phải dừng ứng dụng. Chỉ gọi `connected` khi đã tới hạn.
    pub(super) fn check(&mut self, now: Instant, connected: impl FnOnce() -> bool) -> bool {
        if self.check_at.is_none_or(|at| now < at) {
            return false;
        }
        let away = !connected();
        let gone = away && self.away;
        self.away = away;
        self.check_at = (!gone).then(|| now + DETACH_CHECK);
        gone
    }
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

/// Điều mà một sự kiện `wheel` mang nhưng winit không chuyển.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Wheel {
    /// `offsetX`, `offsetY`; `None` nếu không đọc được.
    pub(super) at: Option<(f64, f64)>,
    /// `ctrlKey`. Chrome, Edge và Firefox báo cú chụm trên touchpad bằng cờ này dù không ai giữ Ctrl.
    pub(super) ctrl: bool,
}

/// Một lần cuộn kèm `ctrl` ở `center` thành trọn một cú chụm: trình duyệt không cho biết lúc ngón tay chạm và rời touchpad.
/// Chrome và Edge gửi `deltaY = -100 * ln(hệ số)`. Chặn mỗi lần ở 25 dp (1,28 lần) để một nấc con lăn thật (100 dp) không phóng vọt.
pub(super) fn wheel_pinch(delta: ScrollDelta, center: Point) -> [PlatformEvent; 3] {
    const DP_PER_LINE: f32 = 10.0;
    let dp = match delta {
        ScrollDelta::Lines { y, .. } => y * DP_PER_LINE,
        ScrollDelta::Points { y, .. } => y,
    };
    let scale = (dp.clamp(-25.0, 25.0) / 100.0).exp();
    let event = |phase, scale| PlatformEvent::Pinch {
        phase,
        center,
        scale,
    };
    [
        event(PinchPhase::Started, 1.0),
        event(PinchPhase::Moved, scale),
        event(PinchPhase::Ended, scale),
    ]
}

/// Các lần `wheel` mà winit chưa chuyển tới. winit xếp hàng sự kiện khi vòng lặp bận hoặc ở `ControlFlow::Poll`, và
/// chuyển đúng thứ tự; mỗi `WindowEvent::MouseWheel` phải lấy đúng một lượt, kể cả khi engine bỏ sự kiện đó.
#[derive(Default)]
pub(super) struct WheelQueue(VecDeque<Wheel>);

impl WheelQueue {
    /// Trình duyệt vừa báo một lần cuộn. Cuộn theo trang bị winit bỏ nên không có lượt.
    pub(super) fn heard(&mut self, delta_mode: u32, wheel: Wheel) {
        if delta_mode != DELTA_PAGE {
            self.0.push_back(wheel);
        }
    }

    /// Lần cuộn mà winit đang chuyển.
    pub(super) fn next(&mut self) -> Wheel {
        self.0.pop_front().unwrap_or_default()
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
        assert!(!panic_may_report(Some("stopped")), "không còn ứng dụng");
    }

    #[test]
    fn an_application_that_ends_is_stopped_unless_it_failed() {
        for state in [None, Some("starting"), Some("ready")] {
            assert_eq!(end_state(state), Some("stopped"), "{state:?}");
        }
        assert_eq!(end_state(Some("failed")), None);
    }

    /// Canvas thứ hai, hay lần chạy lại quá sớm, không được đè trạng thái của lần chạy còn sống; canvas đã dừng thì phải báo.
    #[test]
    fn a_start_error_never_overwrites_a_live_run() {
        for state in [None, Some("stopped"), Some("failed")] {
            assert!(may_write_start_error(state), "{state:?}");
        }
        for state in [Some("starting"), Some("ready")] {
            assert!(!may_write_start_error(state), "{state:?}");
        }
    }

    /// Issue #459: trang chạy lại quá sớm phải đọc được là cần đợi gì. Lỗi khác giữ nguyên câu của winit.
    #[test]
    fn a_start_that_comes_too_early_says_what_to_wait_for() {
        let text = event_loop_error(&EventLoopError::RecreationAttempt).to_string();
        assert!(text.contains("data-macon-state=\"stopped\""), "{text}");
        assert!(text.contains("one canvas at a time"), "{text}");
        assert!(!text.contains("recreated"), "{text}");
        assert!(!text.contains("  "), "{text}");

        let other = EventLoopError::ExitFailure(3);
        assert_eq!(
            event_loop_error(&other),
            Error::EventLoop(other.to_string())
        );
    }

    /// Đồng hồ giả của `DetachWatch`: hỏi mỗi giây trong `seconds` giây, trả giây mà nó đòi dừng và số lần đã hỏi trang.
    fn watch(
        watch: &mut DetachWatch,
        start: Instant,
        seconds: std::ops::Range<u64>,
        connected: bool,
    ) -> (Vec<u64>, u32) {
        let mut asked = 0;
        let stops = seconds
            .filter(|second| {
                watch.check(start + Duration::from_secs(*second), || {
                    asked += 1;
                    connected
                })
            })
            .collect();
        (stops, asked)
    }

    #[test]
    fn a_hidden_canvas_is_never_stopped() {
        let start = Instant::now();
        let mut hidden = DetachWatch::default();
        hidden.resized(false, start);
        assert_eq!(watch(&mut hidden, start, 0..501, true), (vec![], 100));
        assert!(hidden.deadline().is_some(), "ẩn rồi mới bị gỡ vẫn thấy");
        assert_eq!(watch(&mut hidden, start, 501..520, false).0, [510]);
    }

    #[test]
    fn a_canvas_away_for_two_checks_stops() {
        let start = Instant::now();
        let mut away = DetachWatch::default();
        away.resized(false, start);
        assert_eq!(away.deadline(), Some(start + DETACH_CHECK));
        // Cỡ 0 báo lại không dời hạn.
        away.resized(false, start + Duration::from_secs(4));
        assert_eq!(watch(&mut away, start, 0..100, false), (vec![10], 2));
        assert_eq!(away.deadline(), None, "đã đòi dừng thì thôi thức");
    }

    #[test]
    fn a_canvas_that_comes_back_between_checks_stays() {
        let start = Instant::now();
        let mut moved = DetachWatch::default();
        moved.resized(false, start);
        assert_eq!(watch(&mut moved, start, 0..6, false), (vec![], 1));
        assert_eq!(watch(&mut moved, start, 6..11, true), (vec![], 1));
        assert_eq!(watch(&mut moved, start, 11..16, false), (vec![], 1));
    }

    #[test]
    fn a_canvas_with_an_area_is_not_checked() {
        let start = Instant::now();
        let mut shown = DetachWatch::default();
        assert_eq!(watch(&mut shown, start, 0..100, false), (vec![], 0));
        shown.resized(false, start);
        assert_eq!(watch(&mut shown, start, 0..6, false).1, 1);
        shown.resized(true, start);
        assert_eq!(shown.deadline(), None);
        assert_eq!(watch(&mut shown, start, 6..100, false), (vec![], 0));
        shown.resized(false, start);
        assert_eq!(
            watch(&mut shown, start, 0..6, false),
            (vec![], 1),
            "đếm lại"
        );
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
        let pinch = Wheel {
            ctrl: true,
            ..wheel(3.0, 4.0)
        };
        queue.heard(0, wheel(1.0, 2.0));
        queue.heard(1, Wheel::default());
        queue.heard(0, pinch);
        assert_eq!(queue.next(), wheel(1.0, 2.0));
        assert_eq!(
            queue.next().at,
            None,
            "lần không đọc được chỗ vẫn chiếm lượt"
        );
        assert_eq!(queue.next(), pinch);
        assert_eq!(queue.next(), Wheel::default());
    }

    /// winit không chuyển lần cuộn theo trang: giữ chỗ của nó thì mọi lần sau lệch một nhịp.
    #[test]
    fn a_wheel_that_winit_drops_takes_no_turn() {
        let mut queue = WheelQueue::default();
        queue.heard(2, wheel(1.0, 2.0));
        assert_eq!(queue.next(), Wheel::default());
        queue.heard(2, wheel(1.0, 2.0));
        queue.heard(0, wheel(3.0, 4.0));
        assert_eq!(queue.next(), wheel(3.0, 4.0));
    }

    fn wheel(x: f64, y: f64) -> Wheel {
        Wheel {
            at: Some((x, y)),
            ctrl: false,
        }
    }

    #[test]
    fn a_ctrl_wheel_is_one_whole_pinch_around_the_pointer() {
        let center = Point::new(7.0, 8.0);
        let scale = |delta| {
            let events = wheel_pinch(delta, center);
            let parts = events.map(|event| match event {
                PlatformEvent::Pinch {
                    phase,
                    center: at,
                    scale,
                } if at == center => (phase, scale),
                other => panic!("{other:?}"),
            });
            let [
                (PinchPhase::Started, 1.0),
                (PinchPhase::Moved, scale),
                (PinchPhase::Ended, last),
            ] = parts
            else {
                panic!("{parts:?}");
            };
            assert_eq!(scale, last);
            scale
        };
        let points = |y| scale(ScrollDelta::Points { x: 0.0, y });
        assert!((points(10.0) - 1.105).abs() < 1e-3, "phóng to");
        assert!((points(10.0) * points(-10.0) - 1.0).abs() < 1e-6);
        // Con lăn thật: một nấc ở Chrome (100 dp) và ở Firefox (3 dòng) đều chạm trần.
        assert_eq!(points(100.0), points(25.0));
        assert_eq!(scale(ScrollDelta::Lines { x: 0.0, y: 3.0 }), points(25.0));
    }
}
