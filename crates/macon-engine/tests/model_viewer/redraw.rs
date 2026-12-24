//! Luật xin khung: trạng thái đổi thì xin đúng một khung, đứng yên thì không xin.

use glam::DVec3;

use super::viewer::orbit::{Orbit, View};
use super::viewer::pick::Aabb;
use super::viewer::redraw::Redraw;

#[test]
fn the_first_frame_is_wanted_once() {
    let mut r = Redraw::new();
    assert!(r.wants_frame(&1));
    assert!(!r.wants_frame(&1), "khung đã xin, chưa vẽ");
    r.drawn(1);
    for _ in 0..100 {
        assert!(!r.wants_frame(&1), "đứng yên");
    }
}

#[test]
fn many_changes_before_a_frame_share_one_request() {
    let mut r = Redraw::new();
    r.drawn(0);
    assert!(r.wants_frame(&1));
    assert!(!r.wants_frame(&2));
    assert!(!r.wants_frame(&3));
    r.drawn(3);
    assert!(!r.wants_frame(&3));
    assert!(r.wants_frame(&4));
}

#[test]
fn a_change_the_frame_did_not_show_asks_again() {
    let mut r = Redraw::new();
    assert!(r.wants_frame(&1));
    // Khung vẽ trạng thái 1, trong lúc đó trạng thái đã thành 2.
    r.drawn(1);
    assert!(r.wants_frame(&2));
}

#[test]
fn a_frame_the_system_asked_for_also_counts() {
    let mut r = Redraw::new();
    r.drawn(5);
    assert!(!r.wants_frame(&5));
}

#[test]
fn invalidate_asks_again_for_the_same_state() {
    let mut r = Redraw::new();
    r.drawn(1);
    r.invalidate();
    assert!(r.wants_frame(&1));
    // Khung đang chờ có thể đã mất cùng thiết bị: phải xin lại được, nếu không cửa sổ đứng hình.
    r.invalidate();
    assert!(r.wants_frame(&1));
    assert!(!r.wants_frame(&1));
}

/// Vòng sự kiện thu nhỏ: sau mỗi sự kiện hỏi có cần khung không, có thì vẽ ngay.
struct Loop {
    orbit: Orbit,
    selected: Option<usize>,
    redraw: Redraw<(View, Option<usize>)>,
    frames: usize,
}

impl Loop {
    fn step(&mut self, event: impl FnOnce(&mut Orbit, &mut Option<usize>)) -> usize {
        event(&mut self.orbit, &mut self.selected);
        let state = (self.orbit.view(), self.selected);
        let before = self.frames;
        if self.redraw.wants_frame(&state) {
            self.frames += 1;
            self.redraw.drawn(state);
        }
        self.frames - before
    }
}

#[test]
fn only_events_that_change_the_picture_draw_a_frame() {
    let bounds = Aabb {
        min: DVec3::splat(-1.0),
        max: DVec3::ONE,
    };
    let mut app = Loop {
        orbit: Orbit::fit(bounds, (320, 200)).unwrap(),
        selected: None,
        redraw: Redraw::new(),
        frames: 0,
    };
    assert_eq!(app.step(|_, _| {}), 1, "khung đầu");
    assert_eq!(app.step(|_, _| {}), 0, "chuột di không kéo");
    assert_eq!(app.step(|o, _| o.rotate(0.1, 0.0)), 1);
    assert_eq!(app.step(|o, _| o.pan(3.0, 0.0, 200)), 1);
    assert_eq!(app.step(|_, s| *s = Some(2)), 1, "chọn vật");
    assert_eq!(app.step(|_, s| *s = Some(2)), 0, "bấm lại vật đang chọn");
    assert_eq!(app.step(|o, _| o.zoom(1.0e-20)), 1);
    assert_eq!(app.step(|o, _| o.zoom(0.5)), 0, "đã gần hết mức");
    assert_eq!(app.step(|o, _| o.rotate(0.0, 9.0)), 1);
    assert_eq!(app.step(|o, _| o.rotate(0.0, 9.0)), 0, "đã tới cực");
    // NaN lọt vào trạng thái thì khác chính nó và sẽ xin khung mãi.
    assert_eq!(app.step(|o, _| o.rotate(f32::NAN, 0.0)), 0);
    assert_eq!(app.step(|o, _| o.pan(0.0, f32::NAN, 200)), 0);
    assert_eq!(app.step(|_, _| {}), 0);
}
