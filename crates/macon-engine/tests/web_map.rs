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
use macon_engine::text::{TextStyle, TextSystem};

use map::{
    Connection, Data, Inbox, LABEL_SIZES, Map, Outcome, State, View, check_font, label_size,
    parse_data,
};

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
    map.set_data(parse_data(LOTS).expect("dữ liệu mẫu"));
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
    let data = parse_data(LOTS).expect("hợp lệ");
    let lots = &data.lots;
    assert_eq!(lots.len(), 3);
    assert_eq!(lots[1].id, "right");
    assert_eq!((lots[1].x, lots[1].w), (60.0, 40.0));
    let states: Vec<State> = lots.iter().map(|lot| lot.state).collect();
    assert_eq!(states, [State::Free, State::Sold, State::Held]);
    assert!(data.labels.is_empty(), "gói không có nhãn vẫn đọc được");
    assert_eq!(parse_data(r#"{"lots":[]}"#), Ok(Data::default()));
}

#[test]
fn bad_page_data_is_refused_with_a_reason() {
    let lot = |fields: &str| format!(r#"{{"lots":[{{{fields}}}]}}"#);
    let label = |fields: &str| format!(r#"{{"lots":[],"labels":[{{{fields}}}]}}"#);
    let cases = [
        (r#"{"lots":[],"labels":7}"#.to_owned(), "labels"),
        (
            label(r#""x":0,"y":0,"size":1"#),
            "nhãn thứ 1: thiếu chuỗi `text`",
        ),
        (label(r#""text":"a","y":0,"size":1"#), "nhãn thứ 1: `x`"),
        (label(r#""text":"a","x":0,"y":0,"size":-1"#), "`size`"),
        (label(r#""text":"a","x":0,"y":0,"size":0"#), "`size`"),
        (label(r#""text":"a","x":0,"y":0,"size":NaN"#), "JSON"),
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
        let reason = parse_data(&json).expect_err(&json);
        assert!(reason.contains(expected), "{json}: {reason}");
    }
}

/// Mã là thứ duy nhất trang nhận lại và là thứ giữ lô đang chọn: hai lô cùng mã thì không phân biệt được.
#[test]
fn a_repeated_id_is_refused_and_names_both_lots() {
    let lot = |id: &str| format!(r#"{{"id":"{id}","x":0,"y":0,"w":1,"h":1,"state":"free"}}"#);
    let json = format!(r#"{{"lots":[{},{},{}]}}"#, lot("a"), lot("b"), lot("a"));
    assert_eq!(
        parse_data(&json),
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
    map.set_data(parse_data(LOTS).expect("dữ liệu mẫu"));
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
    map.set_data(parse_data(one).expect("hợp lệ"));
    assert_eq!(map.selected.as_deref(), Some("left"));
    assert_eq!(view(&map), before);
    map.set_data(Data::default());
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
    connection: Option<Connection>,
    received: Vec<usize>,
    woken: usize,
    report: std::rc::Rc<std::cell::RefCell<(Vec<usize>, usize)>>,
}

impl App for Receiver {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::Resized { .. } => {
                self.connection = Some(self.inbox.connect(ctx.proxy()));
            }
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
        if let Some(data) = self.inbox.take() {
            self.received.push(data.lots.len());
        }
        *self.report.borrow_mut() = (self.received.clone(), self.woken);
    }
}

/// Chạy `Receiver` 50 ms (thời gian ảo) với hai cú bấm; trả số lô của từng gói nó nhận và số lần `Woken`.
fn run(inbox: &Inbox) -> (Vec<usize>, usize) {
    let report = std::rc::Rc::default();
    let app = Receiver {
        inbox: inbox.clone(),
        connection: None,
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
    report.take()
}

const ONE: &str = r#"{"lots":[{"id":"a","x":0,"y":0,"w":1,"h":1,"state":"free"}]}"#;

#[test]
fn data_reaches_the_app_before_it_starts_and_again_while_it_runs() {
    let inbox = Inbox::default();
    assert_eq!(inbox.send(ONE), Ok(1), "gửi được khi ứng dụng chưa chạy");
    assert_eq!(run(&inbox), (vec![1, 3, 3], 2));
}

/// Issue #459: bản đồ đã gỡ thì trang vẫn gửi được, và lần mở sau nhận gói đó.
#[test]
fn data_sent_while_the_map_is_away_waits_for_the_next_run() {
    let inbox = Inbox::default();
    assert_eq!(run(&inbox), (vec![3, 3], 2));
    assert_eq!(inbox.send(ONE), Ok(1), "đang gỡ");
    inbox.send_font(FONT.to_vec()).expect("đang gỡ");
    assert_eq!(run(&inbox), (vec![1, 3, 3], 2));
    assert_eq!(inbox.take_font().as_deref(), Some(FONT));
    assert_eq!(inbox.take_font(), None);
}

const FONT: &[u8] = include_bytes!("fonts/BeVietnamPro-Regular.ttf");

/// Hệ thống chữ như trên web: chỉ có font mà trang gửi.
fn web_text() -> TextSystem {
    let mut text = TextSystem::deterministic();
    text.load_font(FONT.to_vec()).expect("font hợp lệ");
    text
}

/// 12 nguyên âm có 6 thanh, và `đ`; cả chữ hoa là 146 ký tự.
const LETTERS: &str = "aàảãáạăằẳẵắặâầẩẫấậeèẻẽéẹêềểễếệiìỉĩíịoòỏõóọôồổỗốộơờởỡớợuùủũúụưừửữứựyỳỷỹýỵđ";

/// Như `LETTERS` ở dạng tổ hợp (NFD), dấu theo thứ tự chuẩn: móc, nặng, mũ hay trăng, rồi thanh còn lại.
fn decomposed_letters() -> String {
    let vowels = [
        ("a", ""),
        ("a", "\u{306}"),
        ("a", "\u{302}"),
        ("e", ""),
        ("e", "\u{302}"),
        ("i", ""),
        ("o", ""),
        ("o", "\u{302}"),
        ("o\u{31b}", ""),
        ("u", ""),
        ("u\u{31b}", ""),
        ("y", ""),
    ];
    let mut letters = String::from("đ");
    for (base, hat) in vowels {
        for tone in ["", "\u{300}", "\u{309}", "\u{303}", "\u{301}"] {
            letters.extend([base, hat, tone]);
        }
        letters.extend([base, "\u{323}", hat]);
    }
    letters
}

#[test]
fn vietnamese_labels_have_every_glyph() {
    let all = format!("{LETTERS}{}", LETTERS.to_uppercase());
    assert_eq!(all.chars().count(), 146);
    let decomposed = decomposed_letters();
    let texts = [
        all,
        "Bến Suối · Trạm y tế".to_owned(),
        format!("{decomposed}{}", decomposed.to_uppercase()),
        "Be\u{302}\u{301}n Suo\u{302}\u{301}i · Tra\u{323}m y te\u{302}\u{301}".to_owned(),
    ];
    let mut system = web_text();
    for size in LABEL_SIZES {
        for text in &texts {
            let layout = system
                .layout_text(text, &TextStyle::new(size), &[])
                .expect("dàn được");
            let report = layout.glyph_report();
            assert!(report.glyphs > 0);
            assert_eq!(report.missing, 0, "{size} dp: {text}");
        }
    }
}

#[test]
fn the_label_size_moves_in_steps() {
    let mut last = 0.0;
    let mut seen = Vec::new();
    for step in 0..200 {
        // Từ 0,01 tới 200 dp mỗi mét, cả phạm vi phóng của bản đồ.
        let scale = 0.01 * 20_000_f64.powf(f64::from(step) / 199.0);
        let size = label_size(4.0, scale);
        assert!(LABEL_SIZES.contains(&size), "{size}");
        assert!(size >= last, "tỷ lệ {scale}: {last} rồi {size}");
        if size > last {
            seen.push(size);
        }
        last = size;
    }
    assert_eq!(seen, LABEL_SIZES);
    assert_eq!(label_size(4.0, 4.0), 16.0, "đúng bậc");
    assert_eq!(label_size(4.0, 4.9), 16.0, "không vượt cỡ đúng");
}

fn labelled_map() -> Map {
    let mut map = map();
    let json = r#"{"lots":[],"labels":[
        {"text":"Bến Suối · Trạm y tế","x":100,"y":80,"size":4},
        {"text":"Bờ sông","x":-9000,"y":0,"size":4}
    ]}"#;
    map.set_data(parse_data(json).expect("hợp lệ"));
    map.has_font = true;
    map
}

#[test]
fn a_label_stays_centred_on_its_place_at_every_zoom() {
    let mut map = labelled_map();
    let mut system = web_text();
    for step in 0..200 {
        let scale = 0.01 * 20_000_f64.powf(f64::from(step) / 199.0);
        // Chỗ của nhãn thứ nhất luôn ở (300, 200).
        map.view = Some(View {
            scale,
            origin: (300.0 - 100.0 * scale, 200.0 - 80.0 * scale),
        });
        let shown = map.labels(|text, style| system.measure(text, style));
        let label = &shown[0];
        assert_eq!(label.text, "Bến Suối · Trạm y tế");
        let size = system.measure(&label.text, &label.style);
        let x = label.origin.x + size.width / 2.0;
        let y = label.origin.y + size.height / 2.0;
        assert!(
            (x - 300.0).abs() <= 0.5 && (y - 200.0).abs() <= 0.5,
            "tỷ lệ {scale}: ({x}, {y})"
        );
        // Nhãn thứ hai cách 9.100 m: chỉ còn trong cửa sổ khi thu rất nhỏ.
        assert_eq!(shown.len() == 2, scale * 9100.0 < 330.0, "tỷ lệ {scale}");
    }
}

#[test]
fn a_map_without_a_font_draws_no_label() {
    let mut map = labelled_map();
    map.has_font = false;
    assert!(map.labels(|_, _| panic!("không được đo")).is_empty());
    map.has_font = true;
    map.view = None;
    assert!(map.labels(|_, _| panic!("không được đo")).is_empty());
}

#[test]
fn only_ttf_and_otf_bytes_are_taken_as_a_font() {
    assert_eq!(check_font(FONT), Ok(()));
    assert_eq!(check_font(b"OTTO...."), Ok(()));
    for woff in [b"wOFF....", b"wOF2...."] {
        assert!(check_font(woff).expect_err("WOFF").contains("WOFF"));
    }
    for other in [&b"<!doctype html>"[..], b"", b"\0\x01"] {
        let reason = check_font(other).expect_err("không phải font");
        assert!(reason.contains("không phải tệp font"), "{reason}");
    }
    let inbox = Inbox::default();
    assert!(inbox.send_font(b"<html>".to_vec()).is_err());
    assert_eq!(inbox.take_font(), None);
}
