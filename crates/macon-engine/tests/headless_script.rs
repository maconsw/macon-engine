//! `HeadlessRunner` + `InputScript` qua API công khai, chỉ dùng CPU (app không vẽ nên không cần
//! adapter GPU). Máy không có font hệ thống thì `HeadlessRunner::run` trả `Error::Font`: test in
//! `SKIPPED` và qua, trừ khi đặt `MACON_REQUIRE_GPU`.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use macon_engine::Error;
use macon_engine::geometry::Size;
use macon_engine::headless::{HeadlessConfig, HeadlessRunner, InputScript, TimeMode, run};
use macon_engine::input::{ButtonState, Key, Modifiers, NamedKey};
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
    PlatformEvent::Key {
        key,
        state,
        repeat: false,
        modifiers: Modifiers::default(),
    }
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
    let script = InputScript::new()
        .with(ms(30), enter.clone())
        .unwrap()
        .with(ms(5), focus.clone())
        .unwrap();
    let runner = HeadlessRunner::new(config(ms(100))).with_script(script);
    if finish(runner.run(Log(log.clone()), |_| {})).is_none() {
        return;
    }
    assert_eq!(log.lock().unwrap()[1..], [focus, enter]);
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
