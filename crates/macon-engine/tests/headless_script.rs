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
    // Lần nhấn báo trước chữ của nó (`text`), như đường cửa sổ.
    let press = |s: &str| key(c(s), ButtonState::Pressed).with_text(s);
    // Dấu '!' làm app thoát nên 'x' không tới.
    assert_eq!(
        log[1..],
        [
            press("h"),
            PlatformEvent::TextInput("h".into()),
            key(c("h"), ButtonState::Released),
            press("i"),
            PlatformEvent::TextInput("i".into()),
            key(c("i"), ButtonState::Released),
            press("!"),
            PlatformEvent::TextInput("!".into()),
        ]
    );
    assert!(matches!(log[0], PlatformEvent::Resized { .. }));
    assert_eq!(
        text_sources(&log),
        [
            ("h".to_owned(), true),
            ("i".to_owned(), true),
            ("!".to_owned(), true)
        ]
    );
}

/// Nguồn của từng `TextInput` theo quy tắc ở tài liệu `PlatformEvent::TextInput`, đọc từ sự kiện
/// app đã nhận: `true` nếu là chữ của phím (tới ngay sau `Key` có `text` bằng nó), `false` nếu
/// độc lập (IME commit).
fn text_sources(events: &[PlatformEvent]) -> Vec<(String, bool)> {
    let mut announced: Option<String> = None;
    let mut sources = Vec::new();
    for event in events {
        match event {
            PlatformEvent::Key { text, .. } => announced.clone_from(text),
            PlatformEvent::TextInput(text) => {
                let from_key = announced.take().as_ref() == Some(text);
                sources.push((text.clone(), from_key));
            }
            PlatformEvent::ClipboardText(_) => {}
            _ => announced = None,
        }
    }
    sources
}

/// Chạy `script` và trả các sự kiện app nhận sau `Resized` đầu tiên; `None` nếu thiếu font.
fn delivered(script: InputScript) -> Option<Vec<PlatformEvent>> {
    let log = Arc::new(Mutex::new(Vec::new()));
    let runner = HeadlessRunner::new(config(ms(100))).with_script(script);
    finish(runner.run(Log(log.clone()), |_| {}))?;
    let log = log.lock().unwrap();
    assert!(matches!(log[0], PlatformEvent::Resized { .. }), "{log:?}");
    Some(log[1..].to_vec())
}

fn key_at(physical: PhysicalKey, key: Key, state: ButtonState) -> PlatformEvent {
    PlatformEvent::key_with_physical(key, physical, state, false, Modifiers::default())
}

#[test]
fn an_ime_commit_right_after_a_textless_key_press_is_independent_text() {
    // Kịch bản của Codex u6-r4: phím chốt chữ do IME xử lý (`Key::Unidentified`, không chữ), rồi
    // commit "ấ" NGAY SAU, cùng mốc, trước lần nhả.
    let press = key_at(PhysicalKey::KeyS, Key::Unidentified, ButtonState::Pressed);
    let release = key_at(PhysicalKey::KeyS, Key::Unidentified, ButtonState::Released);
    let script = InputScript::new()
        .with(ms(10), press.clone())
        .unwrap()
        .with_ime_commit(ms(10), "ấ")
        .unwrap()
        .with(ms(10), release.clone())
        .unwrap();
    let Some(events) = delivered(script) else {
        return;
    };
    assert_eq!(
        events,
        [press, PlatformEvent::TextInput("ấ".into()), release]
    );
    assert_eq!(text_sources(&events), [("ấ".to_owned(), false)]);
}

#[test]
fn an_ime_commit_right_after_key_text_is_independent_and_the_key_text_is_not_lost() {
    // Phím sinh chữ "a" (báo trước, rồi `TextInput("a")`), rồi commit "ấ" ngay sau, trước lần nhả.
    let c = |s: &str| Key::Character(s.into());
    let press = key_at(PhysicalKey::KeyA, c("a"), ButtonState::Pressed).with_text("a");
    let release = key_at(PhysicalKey::KeyA, c("a"), ButtonState::Released);
    let script = InputScript::new()
        .with(ms(10), press.clone())
        .unwrap()
        .with(ms(10), PlatformEvent::TextInput("a".into()))
        .unwrap()
        .with_ime_commit(ms(10), "ấ")
        .unwrap()
        .with(ms(10), release.clone())
        .unwrap();
    let Some(events) = delivered(script) else {
        return;
    };
    assert_eq!(
        events,
        [
            press,
            PlatformEvent::TextInput("a".into()),
            PlatformEvent::TextInput("ấ".into()),
            release,
        ]
    );
    assert_eq!(
        text_sources(&events),
        [("a".to_owned(), true), ("ấ".to_owned(), false)]
    );
}

#[test]
fn an_ime_commit_right_before_the_key_of_the_same_text_is_independent_text() {
    // Thứ tự ngược: commit "ê" tới TRƯỚC, rồi phím có cùng chữ. Đường cửa sổ bỏ chữ trùng của phím
    // (`TextDedup`), nên lần nhấn có `text: None` và không có `TextInput` thứ hai.
    let c = |s: &str| Key::Character(s.into());
    let press = key_at(PhysicalKey::KeyE, c("ê"), ButtonState::Pressed);
    let release = key_at(PhysicalKey::KeyE, c("ê"), ButtonState::Released);
    let script = InputScript::new()
        .with_ime_commit(ms(10), "ê")
        .unwrap()
        .with(ms(10), press.clone())
        .unwrap()
        .with(ms(10), release.clone())
        .unwrap();
    let Some(events) = delivered(script) else {
        return;
    };
    assert_eq!(
        events,
        [PlatformEvent::TextInput("ê".into()), press, release]
    );
    assert_eq!(text_sources(&events), [("ê".to_owned(), false)]);
}

/// Chữ "a" của một lần nhấn: nhấn có `text`, `TextInput("a")` theo sau, và lần nhả.
fn a_press_text_release() -> (PlatformEvent, PlatformEvent, PlatformEvent) {
    let c = Key::Character("a".into());
    (
        key_at(PhysicalKey::KeyA, c.clone(), ButtonState::Pressed).with_text("a"),
        PlatformEvent::TextInput("a".into()),
        key_at(PhysicalKey::KeyA, c, ButtonState::Released),
    )
}

#[test]
fn an_ime_commit_of_the_key_text_right_after_the_key_is_swallowed_like_the_window_path() {
    // Đường cửa sổ: `KeyEvent.text = "a"` tới trước, `Ime::Commit("a")` ngay sau: commit bị `TextDedup`
    // bỏ. Headless làm y vậy, cùng mốc hay khác mốc, chừng nào chưa có lần nhả ở giữa.
    for commit_at in [ms(10), ms(11)] {
        let (press, text, release) = a_press_text_release();
        let script = InputScript::new()
            .with(ms(10), press.clone())
            .unwrap()
            .with(ms(10), text.clone())
            .unwrap()
            .with_ime_commit(commit_at, "a")
            .unwrap()
            .with(ms(12), release.clone())
            .unwrap();
        assert_eq!(script.len(), 4);
        let Some(events) = delivered(script) else {
            return;
        };
        assert_eq!(events, [press, text, release], "commit tại {commit_at:?}");
        assert_eq!(text_sources(&events), [("a".to_owned(), true)]);
    }
}

#[test]
fn an_ime_commit_of_the_key_text_after_the_release_is_independent_text() {
    // Lần nhả bắt đầu lần gõ mới (`key_released`): commit "a" tới sau đó là văn bản độc lập, cả
    // khi nó cùng mốc với lần nhả (thứ tự thêm quyết định) và khi `type_text` sinh sẵn lần nhả.
    let (press, text, release) = a_press_text_release();
    let script = InputScript::new()
        .with(ms(10), press.clone())
        .unwrap()
        .with(ms(10), text.clone())
        .unwrap()
        .with(ms(10), release.clone())
        .unwrap()
        .with_ime_commit(ms(10), "a")
        .unwrap();
    let Some(events) = delivered(script) else {
        return;
    };
    assert_eq!(
        events,
        [press, text, release, PlatformEvent::TextInput("a".into())]
    );
    assert_eq!(
        text_sources(&events),
        [("a".to_owned(), true), ("a".to_owned(), false)]
    );

    let Some(typed) = delivered(
        InputScript::new()
            .type_text(ms(10), "a", ms(1))
            .unwrap()
            .with_ime_commit(ms(10), "a")
            .unwrap(),
    ) else {
        return;
    };
    assert_eq!(
        text_sources(&typed),
        [("a".to_owned(), true), ("a".to_owned(), false)]
    );
}

#[test]
fn an_ime_commit_of_other_text_after_key_text_and_repeated_commits_are_all_delivered() {
    // Khác chuỗi: không trùng. Hai commit liên tiếp cùng chuỗi (cùng nguồn IME): không trùng.
    let (press, text, release) = a_press_text_release();
    let script = InputScript::new()
        .with(ms(10), press.clone())
        .unwrap()
        .with(ms(10), text.clone())
        .unwrap()
        .with_ime_commit(ms(10), "ấ")
        .unwrap()
        .with_ime_commit(ms(10), "ấ")
        .unwrap()
        .with(ms(11), release.clone())
        .unwrap();
    let Some(events) = delivered(script) else {
        return;
    };
    let commit = PlatformEvent::TextInput("ấ".into());
    assert_eq!(events, [press, text, commit.clone(), commit, release]);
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
