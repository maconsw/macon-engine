//! Cảm ứng thành sự kiện con trỏ (Windows, Android, iOS, web): ngón chạm đầu tiên đóng vai nút chính của chuột. Ứng dụng bật
//! chụm thì ngón thứ hai huỷ vai đó và mở cử chỉ của `pinch.rs`.

use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, TouchPhase};
use winit::keyboard::{Key, NamedKey};

use crate::geometry::Point;
use crate::runtime::event::PlatformEvent;
#[cfg(any(test, target_arch = "wasm32"))]
use crate::runtime::input::ScrollDelta;
use crate::runtime::input::{ButtonState, Modifiers, PointerButton};

use super::input::{KeyInput, physical_to_dp};
#[cfg(any(test, target_arch = "wasm32"))]
use super::page::wheel_pinch;
use super::pinch::Fingers;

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
///
/// Ứng dụng bật chụm (`fingers` có giá trị) thì ngón chỉ thành con trỏ khi không còn ngón nào khác trên màn hình, và ngón thứ hai huỷ
/// con trỏ như hệ thống huỷ. Không bao giờ vừa giữ nút vừa chụm.
#[derive(Debug, Default)]
pub(super) struct TouchPointer {
    /// Mã của ngón và vị trí cuối đã báo (dp).
    active: Option<(u64, Point)>,
    /// `None`: ứng dụng không bật chụm.
    fingers: Option<Fingers>,
}

impl TouchPointer {
    /// `pinch`: `WindowConfig::pinch`.
    pub(super) fn new(pinch: bool) -> Self {
        Self {
            active: None,
            fingers: pinch.then(Fingers::default),
        }
    }

    /// Sự kiện phải phát cho một `WindowEvent::Touch`; `at` là pixel vật lý.
    pub(super) fn touched(
        &mut self,
        phase: TouchPhase,
        finger: u64,
        at: PhysicalPosition<f64>,
        scale_factor: f64,
    ) -> Vec<PlatformEvent> {
        let Some(fingers) = &mut self.fingers else {
            return self.event(phase, finger, physical_to_dp(at, scale_factor));
        };
        let joins = phase == TouchPhase::Started && fingers.has_other(finger);
        let pinch = fingers.touched(phase, finger, at, scale_factor);
        let mut events = if joins {
            self.cancel_pointer()
        } else {
            self.event(phase, finger, physical_to_dp(at, scale_factor))
        };
        events.extend(pinch);
        events
    }

    /// Sự kiện con trỏ phải phát cho ngón `finger` ở `at` (dp).
    fn event(&mut self, phase: TouchPhase, finger: u64, at: Point) -> Vec<PlatformEvent> {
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
            return self.cancel_pointer();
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

    /// Bỏ lần chạm hoặc cú chụm đang dở (hệ thống huỷ, hoặc ứng dụng bị treo giữa chừng). Không có thì không phát gì.
    pub(super) fn cancel(&mut self) -> Vec<PlatformEvent> {
        let mut events = self.cancel_pointer();
        events.extend(self.fingers.as_mut().and_then(Fingers::clear));
        events
    }

    /// Sự kiện cho một lần cuộn kèm `ctrl` trên web. `None`: ứng dụng không bật chụm, lần cuộn vẫn là `Scroll`. Hai ngón đang
    /// chụm thì bỏ lần cuộn: một cú chụm chen vào giữa sẽ làm `Started` và `Ended` lồng nhau.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub(super) fn ctrl_wheel(&self, delta: ScrollDelta, at: Point) -> Option<Vec<PlatformEvent>> {
        let fingers = self.fingers.as_ref()?;
        if fingers.is_pinching() {
            return Some(Vec::new());
        }
        Some(wheel_pinch(delta, at).into())
    }

    fn cancel_pointer(&mut self) -> Vec<PlatformEvent> {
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

    use crate::runtime::input::PinchPhase;

    /// Như `touched`, ở tỷ lệ 1, y = 5.
    fn touch_at(
        touch: &mut TouchPointer,
        phase: TouchPhase,
        finger: u64,
        x: f64,
    ) -> Vec<PlatformEvent> {
        touch.touched(phase, finger, PhysicalPosition::new(x, 5.0), 1.0)
    }

    fn pinch(phase: PinchPhase, x: f32, scale: f32) -> PlatformEvent {
        PlatformEvent::Pinch {
            phase,
            center: Point::new(x, 5.0),
            scale,
        }
    }

    /// Ngón 0 ở x = 10, ngón 1 ở x = 30.
    fn pinching() -> TouchPointer {
        let mut touch = TouchPointer::new(true);
        touch_at(&mut touch, Started, 0, 10.0);
        assert_eq!(
            touch_at(&mut touch, Started, 1, 30.0),
            [
                PlatformEvent::PointerLeft,
                button(Released, 10.0),
                pinch(PinchPhase::Started, 20.0, 1.0),
            ]
        );
        touch
    }

    /// Mọi dãy `length` bước của ba ngón: chạm, di chuyển, nhấc, huỷ, theo thứ tự bất kỳ (kể cả thứ tự vô lý), xen lẫn mất focus.
    fn every_sequence(length: u32, mut check: impl FnMut(&[(Option<TouchPhase>, u64)])) {
        let mut choices = vec![(None, 0)];
        for finger in 0..3 {
            choices.extend([Started, Moved, Ended, Cancelled].map(|phase| (Some(phase), finger)));
        }
        for number in 0..choices.len().pow(length) {
            let mut rest = number;
            let steps: Vec<_> = (0..length)
                .map(|_| {
                    let choice = choices[rest % choices.len()];
                    rest /= choices.len();
                    choice
                })
                .collect();
            check(&steps);
        }
    }

    /// Bước thứ `i` của `every_sequence`: mỗi lần một chỗ khác.
    fn play(
        touch: &mut TouchPointer,
        i: usize,
        step: (Option<TouchPhase>, u64),
    ) -> Vec<PlatformEvent> {
        match step {
            (Some(phase), finger) => touch_at(touch, phase, finger, (i * i * 7 + 3) as f64),
            (None, _) => touch.focus_changed(false, true),
        }
    }

    #[test]
    fn without_pinch_every_sequence_acts_as_before() {
        every_sequence(4, |steps| {
            let (mut touch, mut before) = (TouchPointer::new(false), TouchPointer::default());
            for (i, &step) in steps.iter().enumerate() {
                let expected = match step {
                    (Some(phase), finger) => {
                        before.event(phase, finger, Point::new((i * i * 7 + 3) as f32, 5.0))
                    }
                    (None, _) => before.focus_changed(false, true),
                };
                let events = play(&mut touch, i, step);
                assert_eq!(events, expected, "{steps:?}");
                let pinched = |event: &PlatformEvent| matches!(event, PlatformEvent::Pinch { .. });
                assert!(!events.iter().any(pinched), "{steps:?}");
            }
        });
    }

    #[test]
    fn any_order_of_fingers_keeps_the_press_and_the_pinch_paired_and_apart() {
        every_sequence(5, |steps| {
            let mut touch = TouchPointer::new(true);
            let (mut held, mut pinching) = (false, false);
            let mut down = std::collections::BTreeSet::new();
            for (i, &step) in steps.iter().enumerate() {
                match step {
                    (Some(Started), finger) => {
                        down.insert(finger);
                    }
                    (Some(Moved), _) => {}
                    (Some(_), finger) => {
                        down.remove(&finger);
                    }
                    (None, _) => down.clear(),
                }
                for event in play(&mut touch, i, step) {
                    match event {
                        PlatformEvent::PointerButton { state, .. } => {
                            assert_eq!(held, state == Released, "{steps:?}");
                            held = !held;
                        }
                        PlatformEvent::Pinch { phase, scale, .. } => {
                            assert_eq!(pinching, phase != PinchPhase::Started, "{steps:?}");
                            pinching = phase != PinchPhase::Ended;
                            assert!(scale.is_finite() && scale > 0.0, "{steps:?}");
                            assert!(phase != PinchPhase::Started || scale == 1.0, "{steps:?}");
                        }
                        _ => {}
                    }
                    assert!(!(held && pinching), "{steps:?}");
                }
                assert_eq!(pinching, down.len() >= 2, "{steps:?}");
                assert!(!held || down.len() == 1, "{steps:?}");
            }
        });
    }

    #[test]
    fn a_tap_and_a_drag_stay_pointer_events_when_pinch_is_on() {
        let mut touch = TouchPointer::new(true);
        let steps = [(Started, 1.0), (Moved, 2.0), (Ended, 2.0)];
        assert_eq!(
            steps.map(|(phase, x)| touch_at(&mut touch, phase, 7, x)),
            [
                vec![moved(1.0), button(Pressed, 1.0)],
                vec![moved(2.0)],
                vec![button(Released, 2.0), PlatformEvent::PointerLeft],
            ]
        );
    }

    /// winit trên Windows báo bút lơ lửng là `Moved` với cùng mã như lúc chạm, không có `Started` trước.
    #[test]
    fn a_hovering_pen_reports_nothing_before_and_after_its_stroke() {
        for pinch in [false, true] {
            let mut touch = TouchPointer::new(pinch);
            let steps = [
                (Moved, 1.0),
                (Started, 2.0),
                (Moved, 3.0),
                (Ended, 3.0),
                (Moved, 4.0),
            ];
            assert_eq!(
                steps.map(|(phase, x)| touch_at(&mut touch, phase, 7, x)),
                [
                    vec![],
                    vec![moved(2.0), button(Pressed, 2.0)],
                    vec![moved(3.0)],
                    vec![button(Released, 3.0), PlatformEvent::PointerLeft],
                    vec![],
                ],
                "chụm: {pinch}"
            );
        }
    }

    /// Bút lơ lửng cạnh một ngón đang chạm không phải là ngón thứ hai.
    #[test]
    fn a_hovering_pen_does_not_start_a_pinch() {
        let mut touch = TouchPointer::new(true);
        touch_at(&mut touch, Started, 0, 10.0);
        assert_eq!(touch_at(&mut touch, Moved, 7, 30.0), []);
        assert_eq!(touch_at(&mut touch, Moved, 0, 12.0), [moved(12.0)]);
    }

    #[test]
    fn a_touch_is_reported_in_dp_at_the_current_display_scale() {
        for pinch in [false, true] {
            let mut touch = TouchPointer::new(pinch);
            let mut at =
                |phase, x, y, scale| touch.touched(phase, 7, PhysicalPosition::new(x, y), scale);
            assert_eq!(
                at(Started, 15.0, 7.5, 1.5),
                [moved(10.0), button(Pressed, 10.0)]
            );
            // Cửa sổ sang màn hình khác giữa lúc chạm.
            assert_eq!(at(Moved, 40.0, 10.0, 2.0), [moved(20.0)]);
        }
    }

    #[test]
    fn the_finger_left_after_a_pinch_never_clicks() {
        for (first, last) in [(0, 1), (1, 0)] {
            let mut touch = pinching();
            assert_eq!(
                touch_at(&mut touch, Ended, first, 90.0),
                [pinch(PinchPhase::Ended, 20.0, 1.0)]
            );
            assert_eq!(touch_at(&mut touch, Moved, last, 60.0), []);
            assert_eq!(touch_at(&mut touch, Ended, last, 60.0), []);
            assert_eq!(
                touch_at(&mut touch, Started, 5, 4.0),
                [moved(4.0), button(Pressed, 4.0)],
                "hết ngón thì lần chạm sau lại là con trỏ"
            );
        }
    }

    #[test]
    fn losing_focus_ends_a_pinch_only_where_the_system_takes_fingers_silently() {
        let mut touch = pinching();
        assert_eq!(
            touch.focus_changed(false, true),
            [
                pinch(PinchPhase::Ended, 20.0, 1.0),
                PlatformEvent::FocusChanged(false),
            ]
        );
        assert_eq!(touch_at(&mut touch, Moved, 1, 50.0), []);

        let mut touch = pinching();
        let events = touch.focus_changed(false, false);
        assert_eq!(events, [PlatformEvent::FocusChanged(false)]);
        assert_eq!(
            touch_at(&mut touch, Moved, 1, 50.0),
            [pinch(PinchPhase::Moved, 30.0, 2.0)]
        );
    }

    #[test]
    fn a_menu_about_to_open_ends_the_pinch() {
        let ended = [pinch(PinchPhase::Ended, 20.0, 1.0)];
        assert_eq!(pinching().before_menu(true), ended);
    }

    const WHEEL: ScrollDelta = ScrollDelta::Points { x: 0.0, y: 10.0 };

    #[test]
    fn a_ctrl_wheel_stays_a_scroll_without_pinch() {
        let mut touch = TouchPointer::new(false);
        assert_eq!(touch.ctrl_wheel(WHEEL, Point::new(3.0, 5.0)), None);
        touch_at(&mut touch, Started, 0, 10.0);
        touch_at(&mut touch, Started, 1, 30.0);
        assert_eq!(touch.ctrl_wheel(WHEEL, Point::new(3.0, 5.0)), None);
    }

    #[test]
    fn a_ctrl_wheel_during_a_pinch_is_dropped() {
        let at = Point::new(3.0, 5.0);
        let whole = Some(wheel_pinch(WHEEL, at).to_vec());
        assert_eq!(TouchPointer::new(true).ctrl_wheel(WHEEL, at), whole);

        let mut touch = pinching();
        assert_eq!(touch.ctrl_wheel(WHEEL, at), Some(Vec::new()));
        assert_eq!(
            touch_at(&mut touch, Moved, 1, 50.0),
            [pinch(PinchPhase::Moved, 30.0, 2.0)],
            "cú chụm của hai ngón đi tiếp"
        );
        touch_at(&mut touch, Ended, 1, 50.0);
        assert_eq!(touch.ctrl_wheel(WHEEL, at), whole);
    }
}
