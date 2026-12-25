//! `HeadlessRunner` + `InputScript` qua API công khai, chỉ dùng CPU (app không vẽ nên không cần
//! adapter GPU). Máy không có font hệ thống thì `HeadlessRunner::run` trả `Error::Font`: test in
//! `SKIPPED` và qua, trừ khi đặt `MACON_REQUIRE_GPU`. Riêng module `texture_failure` tạo texture thật nên cần adapter
//! (phần mềm là đủ).

#[cfg(not(target_arch = "wasm32"))]
mod common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use macon_engine::Error;
use macon_engine::geometry::{EdgeInsets, Point, Size};
use macon_engine::headless::{HeadlessConfig, HeadlessRunner, InputScript, TimeMode, run};
use std::collections::HashSet;

use macon_engine::input::{ButtonState, Key, Modifiers, NamedKey, PhysicalKey, PointerButton};
use macon_engine::platform::{App, Context, PlatformEvent, SystemTheme, WindowCommand};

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

fn key_at(physical: PhysicalKey, key: Key, state: ButtonState) -> PlatformEvent {
    PlatformEvent::key_with_physical(key, physical, state, false, Modifiers::default())
}

/// Kịch bản mà đường cửa sổ không thể phát bị từ chối bằng `Error::InvalidEvent` trước khi app nhận
/// bất cứ gì. Kiểm tra chạy trước khi dựng hệ thống chữ, nên test này chạy cả trên máy không có font.
/// Các ca hợp lệ (phát nguyên văn qua driver) ở unit test của `headless`, dùng
/// `TextSystem::deterministic` để luôn chạy.
#[test]
fn scripts_the_window_path_cannot_emit_are_rejected_before_any_event() {
    let c = |s: &str| Key::Character(s.into());
    let press = key_at(PhysicalKey::KeyA, c("a"), ButtonState::Pressed).with_text("a");
    let text = PlatformEvent::TextInput("a".into());
    let scripts = [
        // Commit "a" ngay sau chữ "a" của phím: đường cửa sổ nuốt nó (quy tắc b).
        InputScript::new()
            .with(ms(10), press.clone())
            .unwrap()
            .with(ms(10), text.clone())
            .unwrap()
            .with_ime_commit(ms(10), "a")
            .unwrap(),
        // Commit đứng ngay sau lần nhấn báo chữ: không thể là chữ của phím (quy tắc b).
        InputScript::new()
            .with(ms(10), press.clone())
            .unwrap()
            .with_ime_commit(ms(10), "a")
            .unwrap(),
        // Commit "a" rồi phím báo chữ "a": đường cửa sổ đã bỏ chữ của phím (quy tắc d).
        InputScript::new()
            .with_ime_commit(ms(10), "a")
            .unwrap()
            .with(ms(10), press.clone())
            .unwrap()
            .with(ms(10), text.clone())
            .unwrap(),
        // Chữ của phím ở mốc khác lần nhấn (quy tắc a).
        InputScript::new()
            .with(ms(10), press.clone())
            .unwrap()
            .with(ms(20), text.clone())
            .unwrap(),
    ];
    for script in scripts {
        let log = Arc::new(Mutex::new(Vec::new()));
        let r = HeadlessRunner::new(config(ms(100)))
            .with_script(script)
            .run(Log(log.clone()), |_| {});
        assert!(matches!(r, Err(Error::InvalidEvent(_))), "{r:?}");
        assert!(log.lock().unwrap().is_empty());
    }
    // Ctrl+C với chữ bị từ chối ngay khi thêm (quy tắc c, bộ lọc chung với đường cửa sổ).
    let ctrl = Modifiers {
        ctrl: true,
        ..Modifiers::default()
    };
    let ctrl_c = PlatformEvent::key(c("c"), ButtonState::Pressed, false, ctrl).with_text("c");
    assert!(matches!(
        InputScript::new().with(ms(10), ctrl_c),
        Err(Error::InvalidEvent(_))
    ));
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

/// Gửi lệnh cửa sổ ở mọi sự kiện.
struct Commander(Log);

impl App for Commander {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        ctx.window_command(WindowCommand::Drag);
        ctx.window_command(WindowCommand::ToggleMaximize);
        self.0.event(event, ctx);
    }
}

#[test]
fn scripts_may_carry_maximized_and_window_commands_do_nothing_headless() {
    let press = PlatformEvent::PointerButton {
        button: PointerButton::Primary,
        state: ButtonState::Pressed,
        position: Point::new(1.0, 1.0),
    };
    let maximized = PlatformEvent::MaximizedChanged(true);
    let script = InputScript::new()
        .with(ms(5), press.clone())
        .unwrap()
        .with(ms(10), maximized.clone())
        .unwrap();
    let log = Arc::new(Mutex::new(Vec::new()));
    let runner = HeadlessRunner::new(config(ms(100))).with_script(script);
    if finish(runner.run(Commander(Log(log.clone())), |_| {})).is_none() {
        return;
    }
    // Không lần nhả tổng hợp, không `MaximizedChanged` nào do lệnh sinh ra.
    assert_eq!(log.lock().unwrap()[1..], [press, maximized]);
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

/// Ghi sự kiện cùng giá trị `Context::safe_area_insets` lúc nhận.
struct Insets<'a>(&'a mut Vec<(PlatformEvent, EdgeInsets)>);

impl App for Insets<'_> {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        self.0.push((event, ctx.safe_area_insets()));
    }
}

#[test]
fn scripted_safe_area_reaches_the_context_and_stays() {
    let changed = |insets| PlatformEvent::SafeAreaChanged { insets };
    let first = EdgeInsets::new(0.0, 24.0, 0.0, 48.0);
    let second = EdgeInsets::new(48.0, 0.0, 0.0, 0.0);
    let script = InputScript::new()
        .with(ms(1), PlatformEvent::PointerLeft)
        .and_then(|s| s.with(ms(2), changed(first)))
        .and_then(|s| s.with(ms(3), PlatformEvent::PointerLeft))
        .and_then(|s| s.with(ms(4), changed(second)))
        .unwrap();
    let mut seen = Vec::new();
    let runner = HeadlessRunner::new(config(ms(10))).with_script(script);
    if finish(runner.run(Insets(&mut seen), |_| {})).is_none() {
        return;
    }
    assert!(matches!(seen[0].0, PlatformEvent::Resized { .. }));
    assert_eq!(seen[0].1, EdgeInsets::ZERO);
    assert_eq!(
        seen[1..],
        [
            (PlatformEvent::PointerLeft, EdgeInsets::ZERO),
            (changed(first), first),
            (PlatformEvent::PointerLeft, first),
            (changed(second), second),
        ]
    );
}

#[test]
fn invalid_safe_area_insets_are_rejected_by_the_script() {
    for bad in [-1.0, f32::NAN, f32::INFINITY] {
        for edge in 0..4 {
            let mut edges = [0.0; 4];
            edges[edge] = bad;
            let [left, top, right, bottom] = edges;
            let insets = EdgeInsets::new(left, top, right, bottom);
            let mut script = InputScript::new();
            let r = script.push(ms(1), PlatformEvent::SafeAreaChanged { insets });
            assert!(
                matches!(r, Err(Error::InvalidEvent(_))),
                "{insets:?}: {r:?}"
            );
            assert!(script.is_empty());
        }
    }
}

/// Ghi sự kiện cùng giá trị `Context::system_theme` lúc nhận.
struct Themes<'a>(&'a mut Vec<(PlatformEvent, Option<SystemTheme>)>);

impl App for Themes<'_> {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        self.0.push((event, ctx.system_theme()));
    }
}

#[test]
fn scripted_system_theme_reaches_the_context_and_stays() {
    let changed = |theme| PlatformEvent::SystemThemeChanged { theme };
    let (dark, light) = (SystemTheme::Dark, SystemTheme::Light);
    let script = InputScript::new()
        .with(ms(0), changed(dark))
        .and_then(|s| s.with(ms(1), PlatformEvent::PointerLeft))
        .and_then(|s| s.with(ms(2), changed(dark)))
        .and_then(|s| s.with(ms(3), changed(light)))
        .and_then(|s| s.with(ms(4), PlatformEvent::PointerLeft))
        .unwrap();
    let mut seen = Vec::new();
    let runner = HeadlessRunner::new(config(ms(10))).with_script(script);
    if finish(runner.run(Themes(&mut seen), |_| {})).is_none() {
        return;
    }
    assert!(matches!(seen[0].0, PlatformEvent::Resized { .. }));
    assert_eq!(seen[0].1, None, "chưa có gì trong kịch bản: không biết");
    assert_eq!(
        seen[1..],
        [
            (changed(dark), Some(dark)),
            (PlatformEvent::PointerLeft, Some(dark)),
            (changed(dark), Some(dark)),
            (changed(light), Some(light)),
            (PlatformEvent::PointerLeft, Some(light)),
        ]
    );
}

/// `InputScript::with_texture_failure` (macon-ui#110). Không biên dịch cho `wasm32`: ở đó không có hai hàm `*_blocking`.
#[cfg(not(target_arch = "wasm32"))]
mod texture_failure {
    use macon_engine::graphics::image::DecodedImage;
    use macon_engine::graphics::texture::{TextureFailure, TextureHandle, TextureStatus};
    use macon_engine::headless::MAX_SCRIPT_EVENTS;

    use super::*;

    const OOM: TextureStatus = TextureStatus::Failed(TextureFailure::OutOfMemory);
    const INVALID: TextureStatus = TextureStatus::Failed(TextureFailure::Validation);
    const LOST: TextureStatus = TextureStatus::Failed(TextureFailure::DeviceLost);

    struct Each<'a, F>(&'a mut Vec<PlatformEvent>, F);

    impl<F: FnMut(&PlatformEvent, &mut Context)> App for Each<'_, F> {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            if let PlatformEvent::TextureStatus { texture, status } = event {
                let now = ctx.texture_status(texture);
                // GPU đang mất thì mọi lời hỏi trả `DeviceLost`, dù sự kiện mang trạng thái nào.
                let lost = matches!(now, Err(Error::DeviceLost(_)));
                assert!(lost || now == Ok(status), "lúc phát: {now:?}, {status:?}");
            }
            (self.1)(&event, ctx);
            self.0.push(event);
        }
    }

    /// Chạy `f` ở mọi sự kiện; trả các sự kiện đã nhận. `None` khi máy không có adapter hay font.
    fn run_each(
        script: Result<InputScript, Error>,
        f: impl FnMut(&PlatformEvent, &mut Context),
    ) -> Option<Vec<PlatformEvent>> {
        // Kiểm adapter trước: lời gọi tạo texture trả `NoAdapter` cho `f`, không cho `run`.
        common::renderer(true)?;
        let mut events = Vec::new();
        let runner = HeadlessRunner::new(config(ms(100)).with_prefer_software(true))
            .with_script(script.expect("a valid script"));
        finish(runner.run(Each(&mut events, f), |_| {}))?;
        Some(events)
    }

    fn image(width: u32, height: u32) -> DecodedImage {
        let texels = (width * height) as usize;
        DecodedImage::from_rgba8(width, height, [10, 20, 30, 255].repeat(texels)).expect("image")
    }

    fn create(ctx: &mut Context) -> TextureHandle {
        let texture = ctx.create_texture(&image(2, 2)).expect("accepted");
        assert_eq!(ctx.texture_status(texture), Ok(TextureStatus::Pending));
        texture
    }

    fn statuses(events: &[PlatformEvent]) -> Vec<(TextureHandle, TextureStatus)> {
        let status = |event: &PlatformEvent| match event {
            PlatformEvent::TextureStatus { texture, status } => Some((*texture, *status)),
            _ => None,
        };
        events.iter().filter_map(status).collect()
    }

    /// Mốc 0 ở đầu kịch bản trúng texture tạo ngay ở `Resized` đầu; app không nhận sự kiện nào cho bước này.
    #[test]
    fn a_failure_at_time_zero_hits_a_texture_created_in_the_first_event() {
        let _watchdog = common::watchdog!();
        let script = InputScript::new()
            .with_texture_failure(Duration::ZERO, TextureFailure::OutOfMemory)
            .inspect(|script| assert_eq!(script.len(), 1));
        let mut made = Vec::new();
        let Some(events) = run_each(script, |event, ctx| {
            if matches!(event, PlatformEvent::Resized { .. }) {
                made = vec![create(ctx), create(ctx)];
            }
        }) else {
            return;
        };
        assert_eq!(
            statuses(&events),
            [(made[0], OOM), (made[1], TextureStatus::Ready)]
        );
        assert_eq!(events.len(), 3, "{events:?}");
    }

    /// Chỉ các bước đứng đầu kịch bản được nạp sớm: sau một sự kiện, kể cả cùng mốc 0, thì theo thứ tự kịch bản.
    #[test]
    fn a_failure_after_another_event_waits_for_its_turn() {
        let _watchdog = common::watchdog!();
        let script = InputScript::new()
            .with(Duration::ZERO, PlatformEvent::FocusChanged(true))
            .and_then(|s| s.with_texture_failure(Duration::ZERO, TextureFailure::Validation))
            .and_then(|s| s.with(ms(10), PlatformEvent::FocusChanged(false)));
        let mut made = Vec::new();
        let Some(events) = run_each(script, |event, ctx| {
            if !matches!(event, PlatformEvent::TextureStatus { .. }) {
                made.push(create(ctx));
            }
        }) else {
            return;
        };
        assert_eq!(
            statuses(&events),
            [
                (made[0], TextureStatus::Ready),
                (made[1], TextureStatus::Ready),
                (made[2], INVALID)
            ]
        );
    }

    /// Nhiều bước: mỗi bước một thao tác, theo thứ tự; cập nhật cũng tiêu một bước.
    #[test]
    fn failures_hit_creates_and_updates_in_order_one_each() {
        let _watchdog = common::watchdog!();
        let script = InputScript::new()
            .with_texture_failure(ms(10), TextureFailure::Validation)
            .and_then(|s| s.with_texture_failure(ms(10), TextureFailure::OutOfMemory))
            .and_then(|s| s.with(ms(10), PlatformEvent::FocusChanged(true)))
            .and_then(|s| s.with_texture_failure(ms(20), TextureFailure::OutOfMemory))
            .and_then(|s| s.with(ms(20), PlatformEvent::FocusChanged(false)));
        let mut made = Vec::new();
        let Some(events) = run_each(script, |event, ctx| match event {
            PlatformEvent::Resized { .. } => made.push(create(ctx)),
            PlatformEvent::FocusChanged(true) => {
                made.extend([create(ctx), create(ctx), create(ctx)]);
            }
            PlatformEvent::FocusChanged(false) => ctx
                .update_texture(made[0], (0, 0), &image(1, 1))
                .expect("accepted"),
            _ => {}
        }) else {
            return;
        };
        assert_eq!(
            statuses(&events),
            [
                (made[0], TextureStatus::Ready),
                (made[1], INVALID),
                (made[2], OOM),
                (made[3], TextureStatus::Ready),
                (made[0], OOM)
            ]
        );
    }

    /// Bản blocking trả `Err` như lỗi GPU thật (ADR 0013 QĐ-9).
    #[test]
    fn blocking_calls_return_the_injected_failure() {
        let _watchdog = common::watchdog!();
        let script = InputScript::new()
            .with_texture_failure(Duration::ZERO, TextureFailure::OutOfMemory)
            .and_then(|s| s.with_texture_failure(Duration::ZERO, TextureFailure::Validation))
            .and_then(|s| s.with_texture_failure(ms(10), TextureFailure::OutOfMemory))
            .and_then(|s| s.with(ms(10), PlatformEvent::FocusChanged(true)));
        let mut texture = None;
        run_each(script, |event, ctx| match event {
            PlatformEvent::Resized { .. } => {
                let first = ctx.create_texture_blocking(&image(2, 2));
                assert!(matches!(first, Err(Error::Budget(_))), "{first:?}");
                let second = ctx.create_texture_blocking(&image(2, 2));
                assert!(matches!(second, Err(Error::Device(_))), "{second:?}");
                texture = Some(ctx.create_texture_blocking(&image(2, 2)).expect("created"));
            }
            PlatformEvent::FocusChanged(_) => {
                let texture = texture.expect("created");
                let updated = ctx.update_texture_blocking(texture, (0, 0), &image(1, 1));
                assert!(matches!(updated, Err(Error::Budget(_))), "{updated:?}");
                assert_eq!(ctx.texture_status(texture), Ok(OOM));
            }
            _ => {}
        });
    }

    /// Lời gọi bị từ chối ngay không tiêu bước nào.
    #[test]
    fn a_refused_call_does_not_use_up_the_failure() {
        let _watchdog = common::watchdog!();
        let script =
            InputScript::new().with_texture_failure(Duration::ZERO, TextureFailure::Validation);
        let mut made = Vec::new();
        let Some(events) = run_each(script, |event, ctx| {
            if matches!(event, PlatformEvent::Resized { .. }) {
                let refused = ctx.create_texture(&image(1, 100_000));
                assert!(refused.is_err(), "{refused:?}");
                made = vec![create(ctx), create(ctx)];
            }
        }) else {
            return;
        };
        assert_eq!(
            statuses(&events),
            [(made[0], INVALID), (made[1], TextureStatus::Ready)]
        );
    }

    /// Bước chưa dùng sống qua lần thay bộ vẽ; lời gọi lúc GPU đang mất không tiêu nó.
    #[test]
    fn an_unused_failure_survives_a_gpu_loss() {
        let _watchdog = common::watchdog!();
        let script = InputScript::new()
            .with_texture_failure(ms(10), TextureFailure::OutOfMemory)
            .and_then(|s| s.with_gpu_loss(ms(10)));
        let mut made = Vec::new();
        let Some(events) = run_each(script, |event, ctx| match event {
            PlatformEvent::Resized { .. } => made.push(create(ctx)),
            PlatformEvent::Frame(_) => {
                let refused = ctx.create_texture(&image(2, 2));
                assert!(matches!(refused, Err(Error::DeviceLost(_))), "{refused:?}");
            }
            PlatformEvent::GpuRestored => made.extend([create(ctx), create(ctx)]),
            _ => {}
        }) else {
            return;
        };
        assert_eq!(
            statuses(&events),
            [
                (made[0], TextureStatus::Ready),
                (made[1], OOM),
                (made[2], TextureStatus::Ready)
            ]
        );
    }

    /// Mất GPU sau khi thao tác đã được nhận: lỗi tiêm giữ nguyên, thao tác còn tốt thành `DeviceLost`.
    #[test]
    fn a_later_gpu_loss_keeps_the_injected_failure() {
        let _watchdog = common::watchdog!();
        let script = InputScript::new()
            .with_texture_failure(ms(10), TextureFailure::OutOfMemory)
            .and_then(|s| s.with(ms(10), PlatformEvent::FocusChanged(true)))
            .and_then(|s| s.with_gpu_loss(ms(10)));
        let mut made = Vec::new();
        let Some(events) = run_each(script, |event, ctx| {
            if matches!(event, PlatformEvent::FocusChanged(_)) {
                made = vec![create(ctx), create(ctx)];
            }
        }) else {
            return;
        };
        assert_eq!(statuses(&events), [(made[0], OOM), (made[1], LOST)]);
    }

    /// Không cần adapter: các lỗi khi dựng kịch bản.
    #[test]
    fn device_lost_and_a_full_script_are_refused() {
        let lost = InputScript::new().with_texture_failure(ms(1), TextureFailure::DeviceLost);
        assert!(
            matches!(&lost, Err(Error::InvalidEvent(why)) if why.contains("with_gpu_loss")),
            "{lost:?}"
        );
        let mut full = InputScript::new();
        for _ in 0..MAX_SCRIPT_EVENTS {
            full.push(ms(1), PlatformEvent::FocusChanged(true)).unwrap();
        }
        let over = full.with_texture_failure(ms(1), TextureFailure::OutOfMemory);
        assert!(matches!(over.map(|s| s.len()), Err(Error::Budget(_))));
    }

    /// Bước này là một mục của kịch bản, nên không được tách `Key` khỏi `TextInput` của nó (quy tắc a).
    #[test]
    fn a_failure_between_a_key_and_its_text_is_refused() {
        let press = key(Key::Character("a".into()), ButtonState::Pressed).with_text("a");
        let script = InputScript::new()
            .with(ms(1), press)
            .and_then(|s| s.with_texture_failure(ms(1), TextureFailure::Validation))
            .and_then(|s| s.with(ms(1), PlatformEvent::TextInput("a".into())))
            .unwrap();
        let ran = HeadlessRunner::new(config(ms(10)))
            .with_script(script)
            .run(Log(Arc::default()), |_| {});
        assert!(matches!(ran, Err(Error::InvalidEvent(_))), "{ran:?}");
    }
}
