//! Clipboard văn bản qua headless (ADR 0016 QĐ-8): ghi/đọc bằng `Context`, kết quả là
//! `PlatformEvent::ClipboardText`, cổng cử chỉ người dùng. Chỉ dùng CPU (app không vẽ) và clipboard trong bộ
//! nhớ của headless: KHÔNG chạm clipboard của hệ thống. Máy không có font hệ thống thì `HeadlessRunner::run`
//! trả `Error::Font`: test in `SKIPPED` và qua, trừ khi đặt `MACON_REQUIRE_GPU`.
//!
//! Các test ở đây kiểm điểm vào công khai (`HeadlessRunner`) nên có thể bị bỏ qua như trên. Hành vi của
//! driver chạy trên MỌI máy ở các test `clipboard_*` trong `src/headless.rs` (`TextSystem::deterministic`,
//! clipboard đếm lời gọi): chỉ ở đó mới kiểm được "đã thoát thì backend không bị đọc".

use std::sync::{Arc, Mutex};
use std::time::Duration;

use macon_engine::Error;
use macon_engine::clipboard::{ClipboardError, MAX_CLIPBOARD_TEXT_BYTES};
use macon_engine::geometry::{Point, Size};
use macon_engine::headless::{HeadlessConfig, HeadlessRunner, InputScript, TimeMode};
use macon_engine::input::{ButtonState, Key, Modifiers, NamedKey, PointerButton};
use macon_engine::platform::{App, Context, PlatformEvent};

/// "Tiếng Việt tổ hợp" dạng NFD (chữ cơ sở + dấu tổ hợp): byte phải giữ nguyên, không bị chuẩn hoá.
const NFD: &str = "Tie\u{302}\u{301}ng Vie\u{323}\u{302}t to\u{302}\u{309} ho\u{31b}\u{323}p";

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn config() -> HeadlessConfig {
    HeadlessConfig::new(Size::new(64.0, 48.0))
        .with_time(TimeMode::Virtual)
        .with_duration(Some(Duration::from_secs(1)))
}

fn key(state: ButtonState) -> PlatformEvent {
    PlatformEvent::key(
        Key::Named(NamedKey::Insert),
        state,
        false,
        Modifiers::default(),
    )
}

fn middle_button(state: ButtonState) -> PlatformEvent {
    PlatformEvent::PointerButton {
        button: PointerButton::Middle,
        state,
        position: Point::new(3.0, 4.0),
    }
}

type Handler = Box<dyn FnMut(&PlatformEvent, &mut Context)>;

/// Ghi lại mọi sự kiện rồi giao cho `handler`.
struct Recorder {
    log: Arc<Mutex<Vec<PlatformEvent>>>,
    handler: Handler,
}

impl App for Recorder {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        (self.handler)(&event, ctx);
        self.log.lock().unwrap().push(event);
    }
}

/// Chạy `script` với `handler`; trả nhật ký sự kiện, hoặc `None` nếu máy không có font (CI đặt
/// `MACON_REQUIRE_GPU` thì là lỗi).
fn run(
    script: InputScript,
    handler: impl FnMut(&PlatformEvent, &mut Context) + 'static,
) -> Option<Vec<PlatformEvent>> {
    let log = Arc::new(Mutex::new(Vec::new()));
    let app = Recorder {
        log: log.clone(),
        handler: Box::new(handler),
    };
    let result = HeadlessRunner::new(config())
        .with_script(script)
        .run(app, |_| panic!("app này không được vẽ"));
    match result {
        Ok(()) => Some(log.lock().unwrap().clone()),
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

/// Các kết quả clipboard trong nhật ký, theo thứ tự.
fn replies(log: &[PlatformEvent]) -> Vec<Result<String, ClipboardError>> {
    log.iter()
        .filter_map(|event| match event {
            PlatformEvent::ClipboardText(result) => Some(result.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn write_then_read_in_a_key_gesture_returns_the_exact_nfd_bytes_right_after_the_event() {
    let script = InputScript::new()
        .with(ms(10), key(ButtonState::Pressed))
        .unwrap();
    let Some(log) = run(script, |event, ctx| {
        if matches!(event, PlatformEvent::Key { .. }) {
            ctx.set_clipboard_text(NFD).unwrap();
            ctx.request_clipboard_text();
        }
    }) else {
        return;
    };
    let index = log
        .iter()
        .position(|e| matches!(e, PlatformEvent::Key { .. }))
        .unwrap();
    // Kết quả đến NGAY sau sự kiện đã xin.
    match &log[index + 1] {
        PlatformEvent::ClipboardText(Ok(text)) => assert_eq!(text.as_bytes(), NFD.as_bytes()),
        other => panic!("{other:?}"),
    }
    assert_eq!(replies(&log).len(), 1, "{log:?}");
}

#[test]
fn reading_an_empty_clipboard_gives_not_text() {
    let script = InputScript::new()
        .with(ms(5), key(ButtonState::Released))
        .unwrap();
    let Some(log) = run(script, |event, ctx| {
        if matches!(event, PlatformEvent::Key { .. }) {
            ctx.request_clipboard_text();
        }
    }) else {
        return;
    };
    assert_eq!(replies(&log), [Err(ClipboardError::NotText)]);
}

#[test]
fn reads_outside_a_gesture_are_not_allowed_even_after_a_write() {
    // Hẹn giờ 5 ms (không phải cử chỉ) ghi rồi xin đọc; `TextInput` ở 10 ms (không phải cử chỉ) xin đọc;
    // nhả chuột giữa ở 20 ms (cử chỉ) đọc được văn bản hẹn giờ đã ghi (headless luôn có focus).
    let script = InputScript::new()
        .with(ms(10), PlatformEvent::TextInput("v".into()))
        .unwrap()
        .with(ms(20), middle_button(ButtonState::Released))
        .unwrap();
    let Some(log) = run(script, |event, ctx| match event {
        PlatformEvent::Resized { .. } => {
            ctx.set_timer_after(ms(5)).unwrap();
        }
        PlatformEvent::Timer(_) => {
            ctx.set_clipboard_text("từ hẹn giờ").unwrap();
            ctx.request_clipboard_text();
        }
        PlatformEvent::TextInput(_) | PlatformEvent::PointerButton { .. } => {
            ctx.request_clipboard_text();
        }
        _ => {}
    }) else {
        return;
    };
    assert_eq!(
        replies(&log),
        [
            Err(ClipboardError::NotAllowed),
            Err(ClipboardError::NotAllowed),
            Ok("từ hẹn giờ".to_string()),
        ],
        "{log:?}"
    );
}

#[test]
fn a_read_requested_inside_clipboard_text_gets_no_reply() {
    let script = InputScript::new()
        .with(ms(5), key(ButtonState::Pressed))
        .unwrap()
        .with(ms(6), key(ButtonState::Released))
        .unwrap();
    // App sai: xin đọc lại mỗi lần nhận kết quả. Không được thành vòng lặp tới `max_events`.
    let Some(log) = run(script, |event, ctx| {
        if matches!(
            event,
            PlatformEvent::Key { .. } | PlatformEvent::ClipboardText(_)
        ) {
            ctx.request_clipboard_text();
        }
    }) else {
        return;
    };
    assert_eq!(
        replies(&log),
        [Err(ClipboardError::NotText), Err(ClipboardError::NotText)],
        "một kết quả cho mỗi phím"
    );
}

#[test]
fn exit_in_the_same_event_drops_the_reply() {
    let script = InputScript::new()
        .with(ms(5), key(ButtonState::Pressed))
        .unwrap();
    let Some(log) = run(script, |event, ctx| {
        if matches!(event, PlatformEvent::Key { .. }) {
            ctx.request_clipboard_text();
            ctx.exit();
        }
    }) else {
        return;
    };
    assert!(replies(&log).is_empty(), "{log:?}");
    // Backend là chi tiết nội bộ: việc "không đọc" được kiểm ở `src/headless.rs` bằng backend đếm lời gọi.
}

#[test]
fn too_large_write_is_rejected_synchronously_and_keeps_the_previous_command() {
    let script = InputScript::new()
        .with(ms(5), key(ButtonState::Pressed))
        .unwrap();
    let errors = Arc::new(Mutex::new(Vec::new()));
    let seen = errors.clone();
    let Some(log) = run(script, move |event, ctx| {
        if matches!(event, PlatformEvent::Key { .. }) {
            ctx.set_clipboard_text("giữ lại").unwrap();
            let len = MAX_CLIPBOARD_TEXT_BYTES + 1;
            seen.lock()
                .unwrap()
                .push(ctx.set_clipboard_text("x".repeat(len)));
            ctx.request_clipboard_text();
        }
    }) else {
        return;
    };
    assert_eq!(
        *errors.lock().unwrap(),
        [Err(ClipboardError::TooLarge {
            len: MAX_CLIPBOARD_TEXT_BYTES + 1
        })]
    );
    assert_eq!(replies(&log), [Ok("giữ lại".to_string())]);
}

#[test]
fn clipboard_text_cannot_be_scripted() {
    let result = InputScript::new().with(ms(1), PlatformEvent::ClipboardText(Ok("giả".into())));
    assert!(matches!(result, Err(Error::InvalidEvent(_))), "{result:?}");
}
