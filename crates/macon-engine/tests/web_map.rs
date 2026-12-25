//! Phần không phụ thuộc trình duyệt của ví dụ `web_map` (`examples/web_map/map.rs`): đọc dữ liệu của trang, bấm trúng, kéo, phóng,
//! đổi cỡ, và đường gửi dữ liệu vào vòng lặp đang chạy. Không cần GPU.

#[path = "../examples/web_map/map.rs"]
mod map;

use std::time::Duration;

use macon_engine::display_list::Primitive;
use macon_engine::geometry::{Color, Point, Size};
use macon_engine::headless::{HeadlessConfig, HeadlessRunner, InputScript, TimeMode};
use macon_engine::input::{ButtonState, PinchPhase, PointerButton, ScrollDelta};
use macon_engine::platform::{App, Context, PlatformEvent};

use map::{Inbox, Map, Outcome, State, View, parse_lots};

const SIZE: Size = Size::new(800.0, 600.0);

/// Ba lô; `over` nằm đè lên góc của `left`.
const LOTS: &str = r#"{"lots":[
    {"id":"left","x":0,"y":0,"w":40,"h":40,"state":"free"},
    {"id":"right","x":60,"y":0,"w":40,"h":40,"state":"sold"},
    {"id":"over","x":20,"y":20,"w":30,"h":30,"state":"held"}
]}"#;

/// Bản đồ có khung nhìn biết trước: 1 m là 2 dp, gốc ở (100, 50).
fn map() -> Map {
    let mut map = Map::new(SIZE);
    map.set_lots(parse_lots(LOTS).expect("dữ liệu mẫu"));
    map.view = Some(View {
        scale: 2.0,
        origin: (100.0, 50.0),
    });
    map
}

fn view(map: &Map) -> View {
    map.view.expect("đã có dữ liệu")
}

fn at(x: f32, y: f32) -> Point {
    Point::new(x, y)
}

fn button(state: ButtonState, position: Point) -> PlatformEvent {
    PlatformEvent::PointerButton {
        button: PointerButton::Primary,
        state,
        position,
    }
}

fn press(position: Point) -> PlatformEvent {
    button(ButtonState::Pressed, position)
}

fn release(position: Point) -> PlatformEvent {
    button(ButtonState::Released, position)
}

fn moved(position: Point) -> PlatformEvent {
    PlatformEvent::PointerMoved { position }
}

fn click(map: &mut Map, position: Point) -> Outcome {
    assert_eq!(map.event(&press(position)), Outcome::Nothing);
    map.event(&release(position))
}

fn clicked(id: &str) -> Outcome {
    Outcome::Clicked(Some(id.to_owned()))
}

/// Hai điểm bản đồ trùng nhau, bỏ qua sai số làm tròn.
#[track_caller]
fn same_place(a: (f64, f64), b: (f64, f64)) {
    let gap = (a.0 - b.0).hypot(a.1 - b.1);
    assert!(gap < 1e-3, "{a:?} khác {b:?}");
}

#[test]
fn the_page_data_becomes_lots() {
    let lots = parse_lots(LOTS).expect("hợp lệ");
    assert_eq!(lots.len(), 3);
    assert_eq!(lots[1].id, "right");
    assert_eq!((lots[1].x, lots[1].w), (60.0, 40.0));
    let states: Vec<State> = lots.iter().map(|lot| lot.state).collect();
    assert_eq!(states, [State::Free, State::Sold, State::Held]);
    assert_eq!(parse_lots(r#"{"lots":[]}"#), Ok(Vec::new()));
}

#[test]
fn bad_page_data_is_refused_with_a_reason() {
    let lot = |fields: &str| format!(r#"{{"lots":[{{{fields}}}]}}"#);
    let cases = [
        ("{".to_owned(), "JSON"),
        ("{}".to_owned(), "lots"),
        (lot(r#""id":"a""#), "`x`"),
        (
            lot(r#""id":7,"x":0,"y":0,"w":1,"h":1,"state":"free""#),
            "`id`",
        ),
        (
            lot(r#""id":"a","x":0,"y":0,"w":0,"h":1,"state":"free""#),
            "`w`",
        ),
        (
            lot(r#""id":"a","x":0,"y":0,"w":1,"h":-1,"state":"free""#),
            "`h`",
        ),
        (
            lot(r#""id":"a","x":1e9,"y":0,"w":1,"h":1,"state":"free""#),
            "`x`",
        ),
        (
            lot(r#""id":"a","x":0,"y":0,"w":1,"h":1,"state":"x""#),
            "`state`",
        ),
    ];
    for (json, expected) in cases {
        let reason = parse_lots(&json).expect_err(&json);
        assert!(reason.contains(expected), "{json}: {reason}");
    }
}

/// Mã là thứ duy nhất trang nhận lại và là thứ giữ lô đang chọn: hai lô cùng mã thì không phân biệt được.
#[test]
fn a_repeated_id_is_refused_and_names_both_lots() {
    let lot = |id: &str| format!(r#"{{"id":"{id}","x":0,"y":0,"w":1,"h":1,"state":"free"}}"#);
    let json = format!(r#"{{"lots":[{},{},{}]}}"#, lot("a"), lot("b"), lot("a"));
    assert_eq!(
        parse_lots(&json),
        Err("lô thứ 3: mã \"a\" trùng với lô thứ 1".to_owned())
    );
}

#[test]
fn a_click_reports_the_topmost_lot_under_the_pointer() {
    let mut map = map();
    assert_eq!(click(&mut map, at(110.0, 60.0)), clicked("left"));
    assert_eq!(map.selected.as_deref(), Some("left"));
    // Cạnh trái thuộc lô, cạnh phải thì không.
    assert_eq!(click(&mut map, at(220.0, 60.0)), clicked("right"));
    assert_eq!(click(&mut map, at(300.0, 60.0)), Outcome::Clicked(None));
    assert_eq!(map.selected, None, "bấm chỗ trống thì bỏ chọn");
    // (30, 30) m nằm trong cả `left` lẫn `over`; `over` vẽ sau.
    assert_eq!(click(&mut map, at(160.0, 110.0)), clicked("over"));
}

/// Lô đang chọn được vẽ trên cùng, nên chỗ chồng nhau thuộc về nó.
#[test]
fn a_click_on_an_overlap_reports_the_selected_lot_drawn_on_top() {
    let mut map = map();
    let overlap = at(160.0, 110.0);
    click(&mut map, at(110.0, 60.0));
    assert_eq!(click(&mut map, overlap), clicked("left"));
    // Ngoài lô đang chọn thì vẫn là lô vẽ sau cùng tại đó.
    assert_eq!(click(&mut map, at(190.0, 140.0)), clicked("over"));
    assert_eq!(click(&mut map, overlap), clicked("over"));
}

#[test]
fn only_the_primary_button_clicks() {
    let mut map = map();
    for state in [ButtonState::Pressed, ButtonState::Released] {
        let event = PlatformEvent::PointerButton {
            button: PointerButton::Secondary,
            state,
            position: at(110.0, 60.0),
        };
        assert_eq!(map.event(&event), Outcome::Nothing);
    }
}

#[test]
fn a_shaky_click_is_still_a_click_and_does_not_move_the_map() {
    let mut map = map();
    let before = view(&map);
    map.event(&press(at(110.0, 60.0)));
    assert_eq!(map.event(&moved(at(112.0, 62.0))), Outcome::Nothing);
    assert_eq!(map.event(&release(at(112.0, 62.0))), clicked("left"));
    assert_eq!(view(&map), before);
}

#[test]
fn a_drag_carries_the_grabbed_place_and_clicks_nothing() {
    let mut map = map();
    let grabbed = view(&map).to_map(at(110.0, 60.0));
    map.event(&press(at(110.0, 60.0)));
    // Bước đầu còn dưới ngưỡng: quãng đó phải được tính lại khi thành kéo.
    map.event(&moved(at(113.0, 60.0)));
    for to in [at(150.0, 90.0), at(-40.0, 700.0), at(111.0, 61.0)] {
        assert_eq!(map.event(&moved(to)), Outcome::Redraw);
        same_place(view(&map).to_map(to), grabbed);
    }
    // Nhả gần chỗ nhấn vẫn không phải là bấm.
    assert_eq!(map.event(&release(at(111.0, 61.0))), Outcome::Nothing);
    let after = view(&map);
    assert_eq!(map.event(&moved(at(400.0, 400.0))), Outcome::Nothing);
    assert_eq!(view(&map), after, "đã nhả thì không kéo nữa");
}

#[test]
fn a_cancelled_press_never_clicks() {
    for cancel in [
        PlatformEvent::PointerLeft,
        PlatformEvent::FocusChanged(false),
    ] {
        let mut map = map();
        map.event(&press(at(110.0, 60.0)));
        map.event(&cancel);
        assert_eq!(map.event(&release(at(110.0, 60.0))), Outcome::Nothing);
    }
}

#[test]
fn the_wheel_zooms_around_the_pointer() {
    let pointer = at(333.0, 222.0);
    let scroll = |delta| PlatformEvent::Scroll {
        delta,
        position: pointer,
    };
    let up = [
        ScrollDelta::Points { x: 0.0, y: 100.0 },
        ScrollDelta::Lines { x: 0.0, y: 3.0 },
    ];
    for delta in up {
        let mut map = map();
        let under = view(&map).to_map(pointer);
        assert_eq!(map.event(&scroll(delta)), Outcome::Redraw);
        assert!(view(&map).scale > 2.0, "đẩy con lăn ra xa thì phóng to");
        same_place(view(&map).to_map(pointer), under);
    }
    let mut map = map();
    let under = view(&map).to_map(pointer);
    for (y, limit) in [(-5000.0, 0.01), (5000.0, 200.0)] {
        for _ in 0..5 {
            map.event(&scroll(ScrollDelta::Points { x: 0.0, y }));
        }
        assert_eq!(view(&map).scale, limit);
    }
    // Chạm giới hạn cũng không làm bản đồ trôi.
    same_place(view(&map).to_map(pointer), under);
    let sideways = ScrollDelta::Points { x: 50.0, y: 0.0 };
    assert_eq!(map.event(&scroll(sideways)), Outcome::Nothing);
}

#[test]
fn a_pinch_keeps_the_held_place_between_the_fingers() {
    let mut map = map();
    let start = at(300.0, 200.0);
    let held = view(&map).to_map(start);
    // Ngón đầu đã nhấn; engine huỷ lần nhấn đó trước khi báo chụm.
    map.event(&press(at(250.0, 200.0)));
    map.event(&PlatformEvent::PointerLeft);
    assert_eq!(map.event(&release(at(250.0, 200.0))), Outcome::Nothing);

    let started = PlatformEvent::pinch(PinchPhase::Started, start, 1.0);
    assert_eq!(map.event(&started), Outcome::Nothing);
    for (center, scale) in [(start, 2.0), (at(500.0, 90.0), 2.0), (at(40.0, 400.0), 0.5)] {
        let moved = PlatformEvent::pinch(PinchPhase::Moved, center, scale);
        assert_eq!(map.event(&moved), Outcome::Redraw);
        assert_eq!(view(&map).scale, 2.0 * f64::from(scale));
        same_place(view(&map).to_map(center), held);
    }
    let before = view(&map);
    let end = at(40.0, 400.0);
    assert_eq!(
        map.event(&PlatformEvent::pinch(PinchPhase::Ended, end, 0.5)),
        Outcome::Nothing
    );
    map.event(&PlatformEvent::pinch(PinchPhase::Moved, at(0.0, 0.0), 9.0));
    assert_eq!(view(&map), before, "đã kết thúc thì không nhảy");
}

/// Trình duyệt báo từng ngón một, nên kéo hai ngón cho hệ số nhích lên rồi về 1 ở mỗi khung.
#[test]
fn dragging_two_fingers_at_the_zoom_limit_does_not_shrink_the_map() {
    let mut map = map();
    map.view = Some(View {
        scale: 200.0,
        origin: (0.0, 0.0),
    });
    let held = view(&map).to_map(at(300.0, 200.0));
    map.event(&PlatformEvent::pinch(
        PinchPhase::Started,
        at(300.0, 200.0),
        1.0,
    ));
    for step in 1..=50_u8 {
        let x = 300.0 + 4.0 * f32::from(step);
        map.event(&PlatformEvent::pinch(
            PinchPhase::Moved,
            at(x - 2.0, 200.0),
            1.05,
        ));
        map.event(&PlatformEvent::pinch(PinchPhase::Moved, at(x, 200.0), 1.0));
    }
    assert_eq!(view(&map).scale, 200.0);
    same_place(view(&map).to_map(at(500.0, 200.0)), held);
}

#[test]
fn resizing_keeps_the_middle_and_a_new_dpi_changes_nothing() {
    let mut map = map();
    let middle = view(&map).to_map(at(400.0, 300.0));
    let resized = |size, scale_factor| PlatformEvent::Resized { size, scale_factor };
    let small = Size::new(500.0, 200.0);
    assert_eq!(map.event(&resized(small, 1.0)), Outcome::Redraw);
    same_place(view(&map).to_map(at(250.0, 100.0)), middle);
    let before = view(&map);
    assert_eq!(map.event(&resized(small, 1.5)), Outcome::Redraw);
    assert_eq!(view(&map), before);
}

#[test]
fn the_first_data_is_fitted_once_the_canvas_has_a_size() {
    let mut map = Map::new(Size::new(0.0, 0.0));
    map.set_lots(parse_lots(LOTS).expect("dữ liệu mẫu"));
    assert_eq!(map.view, None);
    assert!(map.scene().is_empty());
    map.event(&PlatformEvent::Resized {
        size: SIZE,
        scale_factor: 1.0,
    });
    // Bản đồ rộng 100 m, cao 50 m: tâm nằm giữa cửa sổ, cả hai mép ở trong.
    same_place(view(&map).to_map(at(400.0, 300.0)), (50.0, 25.0));
    let (left, top) = view(&map).to_map(at(0.0, 0.0));
    let (right, bottom) = view(&map).to_map(at(SIZE.width, SIZE.height));
    assert!(left < 0.0 && top < 0.0 && right > 100.0 && bottom > 50.0);
}

#[test]
fn new_data_keeps_the_view_and_the_selection_that_still_exists() {
    let mut map = map();
    let before = view(&map);
    click(&mut map, at(110.0, 60.0));
    let one = r#"{"lots":[{"id":"left","x":5,"y":5,"w":9,"h":9,"state":"sold"}]}"#;
    map.set_lots(parse_lots(one).expect("hợp lệ"));
    assert_eq!(map.selected.as_deref(), Some("left"));
    assert_eq!(view(&map), before);
    map.set_lots(Vec::new());
    assert_eq!(map.selected, None);
    assert_eq!(view(&map), before);
}

#[test]
fn the_scene_draws_what_is_visible_with_the_selection_on_top() {
    let mut map = map();
    click(&mut map, at(110.0, 60.0));
    let rects = |map: &Map| -> Vec<(Point, Size, Color)> {
        map.scene()
            .iter()
            .map(|primitive| match primitive {
                Primitive::Rect(rect) => (rect.rect.origin, rect.rect.size, rect.fill),
                other => panic!("chỉ có hình chữ nhật: {other:?}"),
            })
            .collect()
    };
    let drawn = rects(&map);
    assert_eq!(drawn.len(), 3);
    let left = (at(100.0, 50.0), Size::new(80.0, 80.0), State::Free.color());
    assert_eq!(drawn[2], left, "lô đang chọn vẽ sau cùng");
    // Đẩy bản đồ sang trái tới khi chỉ còn `right` trong cửa sổ.
    map.view = Some(View {
        scale: 2.0,
        origin: (-110.0, 50.0),
    });
    let drawn = rects(&map);
    assert_eq!(drawn.len(), 1);
    assert_eq!(drawn[0].0, at(10.0, 50.0));
}

/// Ứng dụng không vẽ: ghi số lô sau mỗi gói, và gửi gói kế tiếp từ trong vòng lặp như trang làm trong hàm nhận cú bấm.
struct Receiver {
    inbox: Inbox,
    received: Vec<usize>,
    woken: usize,
    report: std::rc::Rc<std::cell::RefCell<(Vec<usize>, usize)>>,
}

impl App for Receiver {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::Resized { .. } => self.inbox.connect(ctx.proxy()),
            PlatformEvent::Woken => self.woken += 1,
            PlatformEvent::PointerButton { .. } => {
                // Gói hỏng không thay gói tốt đang chờ, và hai gói liền nhau chỉ còn gói sau.
                assert_eq!(self.inbox.send(r#"{"lots":[]}"#), Ok(0));
                assert_eq!(self.inbox.send(LOTS), Ok(3));
                assert!(self.inbox.send("{").is_err());
                return;
            }
            _ => {}
        }
        if let Some(lots) = self.inbox.take() {
            self.received.push(lots.len());
        }
        *self.report.borrow_mut() = (self.received.clone(), self.woken);
    }
}

#[test]
fn data_reaches_the_app_before_it_starts_and_again_while_it_runs() {
    let inbox = Inbox::default();
    let one = r#"{"lots":[{"id":"a","x":0,"y":0,"w":1,"h":1,"state":"free"}]}"#;
    assert_eq!(inbox.send(one), Ok(1), "gửi được khi ứng dụng chưa chạy");
    let report = std::rc::Rc::default();
    let app = Receiver {
        inbox: inbox.clone(),
        received: Vec::new(),
        woken: 0,
        report: std::rc::Rc::clone(&report),
    };
    let mut script = InputScript::new();
    for ms in [10, 20] {
        script
            .push(Duration::from_millis(ms), press(at(1.0, 1.0)))
            .expect("kịch bản hợp lệ");
    }
    let config = HeadlessConfig::new(Size::new(64.0, 48.0))
        .with_time(TimeMode::Virtual)
        .with_duration(Some(Duration::from_millis(50)));
    HeadlessRunner::new(config)
        .with_script(script)
        .run(app, |_image| {})
        .expect("không vẽ nên không cần GPU");
    assert_eq!(*report.borrow(), (vec![1, 3, 3], 2));
    let closed = inbox.send(one).expect_err("vòng lặp đã đóng");
    assert!(closed.contains("đã dừng"), "{closed}");
}
