//! `HeadlessRunner` + `InputScript` qua API công khai, chỉ dùng CPU (app không vẽ nên không cần
//! adapter GPU). Máy không có font hệ thống thì `HeadlessRunner::run` trả `Error::Font`: test in
//! `SKIPPED` và qua, trừ khi đặt `MACON_REQUIRE_GPU`.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use macon_engine::Error;
use macon_engine::geometry::{Point, Size};
use macon_engine::headless::{HeadlessConfig, HeadlessRunner, InputScript, TimeMode, run};
use std::collections::HashSet;

use macon_engine::input::{ButtonState, Key, Modifiers, NamedKey, PhysicalKey, PointerButton};
use macon_engine::platform::{App, Context, PlatformEvent};

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn config(duration: Duration) -> HeadlessConfig {
    HeadlessConfig::new(Size::new(64.0, 48.0))
        .with_time(TimeMode::Virtual)
        .with_duration(Some(duration))
}

/// Ghi lại mọi sự kiện app nhận; `exit` khi thấy `TextInput("!")`.
struct Log(Arc<Mutex<Vec<PlatformEvent>>>);

impl App for Log {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        if event == PlatformEvent::TextInput("!".into()) {
            ctx.exit();
        }
        self.0.lock().unwrap().push(event);
    }
}

/// `Some(())` nếu chạy được; `None` nếu máy không có font (CI đặt `MACON_REQUIRE_GPU` thì là lỗi).
fn finish(result: Result<(), Error>) -> Option<()> {
    match result {
        Ok(()) => Some(()),
        Err(Error::Font(reason)) => {
            assert!(
                std::env::var_os("MACON_REQUIRE_GPU").is_none(),
                "MACON_REQUIRE_GPU set but no system fonts: {reason}"
            );
            eprintln!("SKIPPED: {reason}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

fn key(key: Key, state: ButtonState) -> PlatformEvent {
    PlatformEvent::key(key, state, false, Modifiers::default())
}

#[test]
fn typed_text_reaches_the_app_as_key_text_key_per_character() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let script = InputScript::new().type_text(ms(10), "hi!x", ms(2)).unwrap();
    let runner = HeadlessRunner::new(config(Duration::from_secs(1))).with_script(script);
    if finish(runner.run(Log(log.clone()), |_| panic!("app này không được vẽ"))).is_none() {
        return;
    }
    let log = log.lock().unwrap();
    let c = |s: &str| Key::Character(s.into());
    // Dấu '!' làm app thoát nên 'x' không tới.
    assert_eq!(
        log[1..],
        [
            key(c("h"), ButtonState::Pressed),
            PlatformEvent::TextInput("h".into()),
            key(c("h"), ButtonState::Released),
            key(c("i"), ButtonState::Pressed),
            PlatformEvent::TextInput("i".into()),
            key(c("i"), ButtonState::Released),
            key(c("!"), ButtonState::Pressed),
            PlatformEvent::TextInput("!".into()),
        ]
    );
    assert!(matches!(log[0], PlatformEvent::Resized { .. }));
}

#[test]
fn scripted_keys_and_pointer_events_are_delivered_unchanged() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let enter = key(Key::Named(NamedKey::Enter), ButtonState::Pressed);
    let focus = PlatformEvent::FocusChanged(true);
    let moved = PlatformEvent::PointerMoved {
        position: Point::new(12.5, 7.0),
    };
    let click = PlatformEvent::PointerButton {
        button: PointerButton::Secondary,
        state: ButtonState::Pressed,
        position: Point::new(12.5, 7.0),
    };
    // Thêm lệch thứ tự mốc: kịch bản tự sắp, nội dung từng sự kiện giữ nguyên.
    let script = InputScript::new()
        .with(ms(30), enter.clone())
        .unwrap()
        .with(ms(20), click.clone())
        .unwrap()
        .with(ms(10), moved.clone())
        .unwrap()
        .with(ms(5), focus.clone())
        .unwrap();
    let runner = HeadlessRunner::new(config(ms(100))).with_script(script);
    if finish(runner.run(Log(log.clone()), |_| {})).is_none() {
        return;
    }
    assert_eq!(log.lock().unwrap()[1..], [focus, moved, click, enter]);
}

/// Ghép nhấn/nhả như một ứng dụng: theo phím vật lý và (để đối chiếu) theo phím logic.
#[derive(Default)]
struct Held {
    by_physical: HashSet<PhysicalKey>,
    /// `Key` không băm được: danh sách nhỏ là đủ.
    by_logical: Vec<Key>,
    /// Mọi sự kiện phím theo thứ tự nhận: `(phím logic, phím vật lý, trạng thái)`.
    seen: Vec<(Key, PhysicalKey, ButtonState)>,
}

struct TrackHeld(Arc<Mutex<Held>>);

impl App for TrackHeld {
    fn event(&mut self, event: PlatformEvent, _ctx: &mut Context) {
        if let PlatformEvent::Key {
            key,
            physical,
            state,
            ..
        } = event
        {
            let mut held = self.0.lock().unwrap();
            held.seen.push((key.clone(), physical, state));
            match state {
                ButtonState::Pressed => {
                    held.by_physical.insert(physical);
                    held.by_logical.push(key);
                }
                ButtonState::Released => {
                    held.by_physical.remove(&physical);
                    held.by_logical.retain(|k| *k != key);
                }
            }
        }
    }
}

#[test]
fn shift_released_first_still_pairs_press_and_release_by_physical_key() {
    // Nhấn Shift+1 ("!"), thả Shift trước, rồi nhả phím 1 ("1"): kịch bản kẹt phím của u6-r3.
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    let none = Modifiers::default();
    let script = InputScript::new()
        .with_key(
            ms(1),
            Key::Unidentified,
            PhysicalKey::ShiftLeft,
            ButtonState::Pressed,
            none,
        )
        .unwrap()
        .with(ms(1), PlatformEvent::ModifiersChanged(shift))
        .unwrap()
        .with_key(
            ms(2),
            Key::Character("!".into()),
            PhysicalKey::Digit1,
            ButtonState::Pressed,
            shift,
        )
        .unwrap()
        .with_key(
            ms(3),
            Key::Unidentified,
            PhysicalKey::ShiftLeft,
            ButtonState::Released,
            shift,
        )
        .unwrap()
        .with(ms(3), PlatformEvent::ModifiersChanged(none))
        .unwrap()
        .with_key(
            ms(4),
            Key::Character("1".into()),
            PhysicalKey::Digit1,
            ButtonState::Released,
            none,
        )
        .unwrap();
    let held = Arc::new(Mutex::new(Held::default()));
    let runner = HeadlessRunner::new(config(ms(20))).with_script(script);
    if finish(runner.run(TrackHeld(held.clone()), |_| {})).is_none() {
        return;
    }
    let held = held.lock().unwrap();
    // Từng sự kiện đến app với đúng phím vật lý (không phải `Unidentified(0)` cho cả bốn).
    assert_eq!(
        held.seen,
        [
            (
                Key::Unidentified,
                PhysicalKey::ShiftLeft,
                ButtonState::Pressed
            ),
            (
                Key::Character("!".into()),
                PhysicalKey::Digit1,
                ButtonState::Pressed
            ),
            (
                Key::Unidentified,
                PhysicalKey::ShiftLeft,
                ButtonState::Released
            ),
            (
                Key::Character("1".into()),
                PhysicalKey::Digit1,
                ButtonState::Released
            ),
        ]
    );
    assert!(held.by_physical.is_empty(), "{:?}", held.by_physical);
    // Ghép theo phím logic thì "!" kẹt lại: đây là lỗi mà phím vật lý sửa.
    assert!(held.by_logical.contains(&Key::Character("!".into())));
}

#[test]
fn engine_owned_events_are_rejected() {
    for event in [PlatformEvent::RedrawRequested, PlatformEvent::Woken] {
        let r = InputScript::new().with(Duration::ZERO, event);
        assert!(matches!(r, Err(Error::InvalidEvent(_))), "{r:?}");
    }
    let mut script = InputScript::default();
    assert!(script.push(ms(1), PlatformEvent::Woken).is_err());
    assert!(script.is_empty());
}

#[test]
fn headless_run_and_an_empty_runner_see_the_same_events() {
    let a = Arc::new(Mutex::new(Vec::new()));
    let b = Arc::new(Mutex::new(Vec::new()));
    if finish(run(config(ms(50)), Log(a.clone()), |_| {})).is_none() {
        return;
    }
    finish(HeadlessRunner::new(config(ms(50))).run(Log(b.clone()), |_| {})).unwrap();
    assert_eq!(*a.lock().unwrap(), *b.lock().unwrap());
}

fn preedit(text: &str, cursor: Option<(usize, usize)>) -> PlatformEvent {
    PlatformEvent::ImePreedit {
        text: text.into(),
        cursor,
    }
}

#[test]
fn preedit_with_an_invalid_cursor_is_rejected_by_the_script() {
    // "aêb": a(0) ê(1..3) b(3..4), độ dài 4 byte.
    for (text, cursor) in [
        ("é", (1, 2)),   // đầu ở giữa ký tự (é là 2 byte)
        ("é", (0, 1)),   // cuối ở giữa ký tự
        ("aêb", (2, 2)), // cả hai ở giữa ê
        ("abc", (0, 4)), // vượt độ dài
        ("abc", (4, 4)), // vượt độ dài, rỗng
        ("abc", (2, 1)), // đầu > cuối
        ("", (0, 1)),    // chuỗi rỗng, vượt độ dài
    ] {
        let event = preedit(text, Some(cursor));
        let r = InputScript::new().with(Duration::ZERO, event.clone());
        assert!(matches!(r, Err(Error::InvalidEvent(_))), "{event:?}: {r:?}");
        let mut script = InputScript::new();
        assert!(script.push(Duration::ZERO, event).is_err());
        assert!(script.is_empty(), "kịch bản phải giữ nguyên khi bị từ chối");
    }
}

#[test]
fn preedit_with_a_valid_cursor_is_delivered_unchanged() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let cases = [
        preedit("aêb", None),
        preedit("aêb", Some((0, 0))), // đầu chuỗi
        preedit("aêb", Some((1, 3))), // bao trọn ê
        preedit("aêb", Some((4, 4))), // cuối chuỗi
        preedit("", Some((0, 0))),    // hết soạn
    ];
    let mut script = InputScript::new();
    for (i, event) in cases.iter().enumerate() {
        script.push(ms(1 + i as u64), event.clone()).unwrap();
    }
    let runner = HeadlessRunner::new(config(ms(100))).with_script(script);
    if finish(runner.run(Log(log.clone()), |_| {})).is_none() {
        return;
    }
    assert_eq!(log.lock().unwrap()[1..], cases);
}
