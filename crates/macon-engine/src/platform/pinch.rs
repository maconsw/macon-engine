//! Chụm hai ngón (`WindowConfig::with_pinch`): theo dõi mọi ngón đang chạm và đổi cặp ngón đầu thành `PlatformEvent::Pinch`.
//! Luật đầy đủ: `changes/ISSUE-459-PINCH.md`.

use winit::dpi::PhysicalPosition;
use winit::event::TouchPhase;

use crate::geometry::Point;
use crate::runtime::event::PlatformEvent;
use crate::runtime::input::PinchPhase;

use super::input::physical_to_dp;

/// Khoảng cách nhỏ nhất (pixel) giữa hai ngón khi tính hệ số: hai ngón báo trùng một chỗ không được cho hệ số vô hạn.
const MIN_SPREAD: f64 = 1.0;

/// Các ngón đang chạm. Hai ngón chạm sớm nhất là cặp đang chụm; ngón khác chỉ được nhớ chỗ, để thế vào khi một ngón của cặp nhấc.
#[derive(Debug, Default)]
pub(super) struct Fingers {
    /// Mã và chỗ của từng ngón, theo thứ tự chạm. Giữ pixel vật lý: dp của cùng một chỗ đổi theo tỷ lệ màn hình.
    down: Vec<(u64, PhysicalPosition<f64>)>,
    pinch: Option<Pinch>,
}

/// Cử chỉ đang diễn ra.
#[derive(Debug)]
struct Pinch {
    /// Khoảng cách hai ngón lúc bắt đầu (pixel).
    spread: f64,
    /// Tỷ lệ màn hình lúc bắt đầu.
    scale_factor: f64,
    /// Tâm và hệ số đã báo.
    last: (Point, f32),
}

impl Fingers {
    /// Có ngón nào khác `finger` đang chạm hay không.
    pub(super) fn has_other(&self, finger: u64) -> bool {
        self.down.iter().any(|(id, _)| *id != finger)
    }

    /// Sự kiện chụm phải phát khi ngón `finger` đổi `phase` ở `at`.
    pub(super) fn touched(
        &mut self,
        phase: TouchPhase,
        finger: u64,
        at: PhysicalPosition<f64>,
        scale_factor: f64,
    ) -> Vec<PlatformEvent> {
        let known = self.down.iter().position(|(id, _)| *id == finger);
        if phase == TouchPhase::Moved {
            let Some(index) = known else {
                return Vec::new();
            };
            self.down[index].1 = at;
            return self.moved(scale_factor);
        }
        let mut events = Vec::new();
        // Chỗ nhấc ngón bị bỏ qua: ngón trượt đi một chút lúc rời màn hình không được làm nội dung nhảy.
        if let Some(index) = known {
            self.down.remove(index);
            if index < 2 {
                events.extend(self.end());
            }
        }
        if phase == TouchPhase::Started {
            self.down.push((finger, at));
        }
        events.extend(self.begin(scale_factor));
        events
    }

    /// Đang giữa `Started` và `Ended`.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub(super) const fn is_pinching(&self) -> bool {
        self.pinch.is_some()
    }

    /// Quên mọi ngón. Trả `Ended` nếu đang chụm.
    pub(super) fn clear(&mut self) -> Option<PlatformEvent> {
        self.down.clear();
        self.end()
    }

    fn moved(&mut self, scale_factor: f64) -> Vec<PlatformEvent> {
        let Some((center, spread)) = self.pair(scale_factor) else {
            return Vec::new();
        };
        let Some(pinch) = &mut self.pinch else {
            return Vec::new();
        };
        // Tâm cũ tính bằng dp của tỷ lệ cũ, ứng dụng không so được với tâm mới: bắt đầu lại.
        if pinch.scale_factor != scale_factor {
            return self
                .end()
                .into_iter()
                .chain(self.begin(scale_factor))
                .collect();
        }
        let now = (center, (spread / pinch.spread) as f32);
        if now == pinch.last {
            return Vec::new();
        }
        pinch.last = now;
        vec![event(PinchPhase::Moved, now)]
    }

    /// Bắt đầu chụm nếu đủ hai ngón và chưa bắt đầu.
    fn begin(&mut self, scale_factor: f64) -> Option<PlatformEvent> {
        if self.pinch.is_some() {
            return None;
        }
        let (center, spread) = self.pair(scale_factor)?;
        let last = (center, 1.0);
        self.pinch = Some(Pinch {
            spread,
            scale_factor,
            last,
        });
        Some(event(PinchPhase::Started, last))
    }

    fn end(&mut self) -> Option<PlatformEvent> {
        let pinch = self.pinch.take()?;
        Some(event(PinchPhase::Ended, pinch.last))
    }

    /// Tâm (dp) và khoảng cách (pixel) của cặp ngón đầu.
    fn pair(&self, scale_factor: f64) -> Option<(Point, f64)> {
        let [(_, a), (_, b), ..] = self.down[..] else {
            return None;
        };
        let middle = PhysicalPosition::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        let spread = (a.x - b.x).hypot(a.y - b.y).max(MIN_SPREAD);
        Some((physical_to_dp(middle, scale_factor), spread))
    }
}

fn event(phase: PinchPhase, (center, scale): (Point, f32)) -> PlatformEvent {
    PlatformEvent::Pinch {
        phase,
        center,
        scale,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use PinchPhase as Phase;
    use TouchPhase::{Cancelled, Ended, Moved, Started};

    fn pinch(phase: Phase, x: f32, y: f32, scale: f32) -> PlatformEvent {
        event(phase, (Point::new(x, y), scale))
    }

    /// Phát từng bước `(pha, ngón, x, y)` ở tỷ lệ 1 và trả sự kiện của mỗi bước.
    fn run(
        fingers: &mut Fingers,
        steps: &[(TouchPhase, u64, f64, f64)],
    ) -> Vec<Vec<PlatformEvent>> {
        steps
            .iter()
            .map(|&(phase, finger, x, y)| {
                fingers.touched(phase, finger, PhysicalPosition::new(x, y), 1.0)
            })
            .collect()
    }

    /// Ngón 1 ở (0, 0), ngón 2 ở (100, 0).
    fn pinching() -> Fingers {
        let mut fingers = Fingers::default();
        let steps = run(
            &mut fingers,
            &[(Started, 1, 0.0, 0.0), (Started, 2, 100.0, 0.0)],
        );
        assert_eq!(steps, [vec![], vec![pinch(Phase::Started, 50.0, 0.0, 1.0)]]);
        fingers
    }

    #[test]
    fn spreading_scales_from_where_the_pinch_started() {
        let steps = run(
            &mut pinching(),
            &[
                (Moved, 2, 200.0, 0.0),
                (Moved, 1, 100.0, 0.0),
                (Moved, 1, 150.0, 0.0),
            ],
        );
        assert_eq!(
            steps,
            [
                vec![pinch(Phase::Moved, 100.0, 0.0, 2.0)],
                vec![pinch(Phase::Moved, 150.0, 0.0, 1.0)],
                vec![pinch(Phase::Moved, 175.0, 0.0, 0.5)],
            ]
        );
    }

    /// Hệ điều hành báo từng ngón một: sau khi cả hai đã dịch như nhau, hệ số phải về đúng 1.
    #[test]
    fn two_fingers_moving_together_only_move_the_center() {
        let steps = run(
            &mut pinching(),
            &[(Moved, 2, 130.0, 40.0), (Moved, 1, 30.0, 40.0)],
        );
        assert_eq!(steps[1], [pinch(Phase::Moved, 80.0, 40.0, 1.0)]);
    }

    /// Android báo mọi ngón mỗi khi một ngón di chuyển.
    #[test]
    fn a_pair_that_did_not_move_reports_nothing() {
        let steps = run(
            &mut pinching(),
            &[(Moved, 1, 0.0, 0.0), (Moved, 9, 5.0, 5.0)],
        );
        assert_eq!(steps, [vec![], vec![]]);
    }

    #[test]
    fn lifting_either_finger_ends_without_a_jump() {
        for (phase, finger) in [(Ended, 1), (Ended, 2), (Cancelled, 1), (Cancelled, 2)] {
            let other = 3 - finger;
            let steps = run(
                &mut pinching(),
                &[
                    (Moved, 2, 200.0, 0.0),
                    (phase, finger, 999.0, 999.0),
                    (Moved, other, 300.0, 300.0),
                    (Ended, other, 300.0, 300.0),
                ],
            );
            assert_eq!(
                steps[1..],
                [vec![pinch(Phase::Ended, 100.0, 0.0, 2.0)], vec![], vec![]],
                "{phase:?} ngón {finger}"
            );
        }
    }

    #[test]
    fn a_finger_put_back_starts_a_new_pinch() {
        let steps = run(
            &mut pinching(),
            &[(Ended, 1, 0.0, 0.0), (Started, 3, 100.0, 60.0)],
        );
        assert_eq!(steps[1], [pinch(Phase::Started, 100.0, 30.0, 1.0)]);
    }

    #[test]
    fn a_third_finger_waits_and_then_takes_the_free_place() {
        let mut fingers = pinching();
        let steps = run(
            &mut fingers,
            &[
                (Started, 3, 100.0, 80.0),
                (Moved, 3, 100.0, 100.0),
                (Ended, 1, 0.0, 0.0),
                (Moved, 3, 100.0, 200.0),
            ],
        );
        assert_eq!(
            steps,
            [
                vec![],
                vec![],
                vec![
                    pinch(Phase::Ended, 50.0, 0.0, 1.0),
                    pinch(Phase::Started, 100.0, 50.0, 1.0),
                ],
                vec![pinch(Phase::Moved, 100.0, 100.0, 2.0)],
            ]
        );
        let steps = run(
            &mut pinching(),
            &[(Started, 3, 9.0, 9.0), (Ended, 3, 9.0, 9.0)],
        );
        assert_eq!(steps, [vec![], vec![]], "ngón thứ ba nhấc lên");
    }

    #[test]
    fn a_new_display_scale_restarts_the_pinch_in_new_dp() {
        let mut fingers = pinching();
        let mut at_two = |x: f64| fingers.touched(Moved, 2, PhysicalPosition::new(x, 0.0), 2.0);
        assert_eq!(
            at_two(120.0),
            [
                pinch(Phase::Ended, 50.0, 0.0, 1.0),
                pinch(Phase::Started, 30.0, 0.0, 1.0),
            ]
        );
        assert_eq!(at_two(240.0), [pinch(Phase::Moved, 60.0, 0.0, 2.0)]);
    }

    #[test]
    fn fingers_on_the_same_spot_keep_the_scale_finite() {
        let mut fingers = Fingers::default();
        let steps = run(
            &mut fingers,
            &[
                (Started, 1, 10.0, 0.0),
                (Started, 2, 10.0, 0.0),
                (Moved, 2, 14.0, 0.0),
                (Moved, 2, 10.0, 0.0),
            ],
        );
        assert_eq!(
            steps[1..],
            [
                vec![pinch(Phase::Started, 10.0, 0.0, 1.0)],
                vec![pinch(Phase::Moved, 12.0, 0.0, 4.0)],
                vec![pinch(Phase::Moved, 10.0, 0.0, 1.0)],
            ]
        );
    }

    #[test]
    fn clearing_ends_the_pinch_once_and_forgets_the_fingers() {
        let mut fingers = pinching();
        assert_eq!(fingers.clear(), Some(pinch(Phase::Ended, 50.0, 0.0, 1.0)));
        assert_eq!(fingers.clear(), None);
        let steps = run(
            &mut fingers,
            &[
                (Moved, 1, 5.0, 5.0),
                (Ended, 2, 5.0, 5.0),
                (Started, 3, 5.0, 5.0),
            ],
        );
        assert_eq!(steps, [vec![], vec![], vec![]]);
    }
}
