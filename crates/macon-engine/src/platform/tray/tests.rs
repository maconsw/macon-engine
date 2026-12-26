//! Khay với phần nối giả: không cần khay thật, chạy ở mọi máy.

use std::pin::pin;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::task::{Context, Waker};
use std::time::Duration;

use super::worker::{Backend, Changes, Desired, Refused, Shared, Sink, drive};
use super::*;

const LIMIT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, PartialEq)]
enum Call {
    Create(String, TrayMenu),
    Apply(String, TrayMenu, Changes),
    ShowMenu,
    MenuClosed,
    Remove,
}

/// Hệ điều hành giả: ghi lại mọi lời gọi.
#[derive(Default)]
struct World {
    calls: Mutex<Vec<Call>>,
    sink: Mutex<Option<Sink>>,
    /// Số lần cập nhật kế tiếp bị từ chối.
    refuse: Mutex<usize>,
    /// Lần dựng kế tiếp hỏng.
    broken: Mutex<bool>,
    /// Có thì menu mở tới khi nhận được một tin.
    menu: Mutex<Option<Receiver<()>>>,
}

impl World {
    fn log(&self, call: Call) {
        self.calls.lock().unwrap().push(call);
    }

    fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap().clone()
    }

    fn sink(&self) -> Sink {
        self.sink.lock().unwrap().clone().unwrap()
    }

    /// Chờ tới khi các lời gọi thoả `ready`, rồi trả chúng.
    fn wait(&self, what: &str, ready: impl Fn(&[Call]) -> bool) -> Vec<Call> {
        for _ in 0..LIMIT.as_millis() {
            let calls = self.calls();
            if ready(&calls) {
                return calls;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("chờ mãi không thấy: {what}; có {:?}", self.calls());
    }

    fn create(self: &Arc<Self>, desired: &Desired, sink: Sink) -> Result<Fake, TrayError> {
        if *self.broken.lock().unwrap() {
            return Err(TrayError::Unavailable("broken".into()));
        }
        *self.sink.lock().unwrap() = Some(sink);
        self.log(Call::Create(desired.tooltip.clone(), desired.menu.clone()));
        Ok(Fake(self.clone()))
    }

    fn tray(self: &Arc<Self>, on_event: impl FnMut(TrayEvent) + Send + 'static) -> Tray {
        self.try_tray(config(), on_event).unwrap()
    }

    fn try_tray(
        self: &Arc<Self>,
        config: TrayConfig,
        on_event: impl FnMut(TrayEvent) + Send + 'static,
    ) -> Result<Tray, TrayError> {
        let world = self.clone();
        Tray::with_backend(config, on_event, move |desired, sink| {
            world.create(desired, sink)
        })
    }
}

struct Fake(Arc<World>);

impl Backend for Fake {
    fn block_on(future: impl Future<Output = ()>) {
        pollster::block_on(future);
    }

    fn apply(&mut self, desired: &Desired, changes: Changes) -> Result<(), Refused> {
        let mut refuse = self.0.refuse.lock().unwrap();
        if *refuse > 0 {
            *refuse -= 1;
            return Err(Refused);
        }
        self.0.log(Call::Apply(
            desired.tooltip.clone(),
            desired.menu.clone(),
            changes,
        ));
        Ok(())
    }

    fn show_menu(&mut self) {
        self.0.log(Call::ShowMenu);
        if let Some(open) = &*self.0.menu.lock().unwrap() {
            open.recv_timeout(LIMIT).unwrap();
        }
        self.0.log(Call::MenuClosed);
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        self.0.log(Call::Remove);
    }
}

fn icon(width: u32, height: u32) -> DecodedImage {
    let bytes = width as usize * height as usize * 4;
    DecodedImage::from_rgba8(width, height, vec![0x80; bytes]).unwrap()
}

fn menu() -> TrayMenu {
    TrayMenu::new()
        .item("open", "Open")
        .check_item("mute", "Mute", false)
        .separator()
        .disabled_item("Running")
}

fn config() -> TrayConfig {
    TrayConfig::new("org.example.App", icon(16, 16))
        .with_tooltip("first")
        .with_menu(menu())
}

fn chosen(id: &str) -> TrayEvent {
    TrayEvent::MenuItem {
        id: id.into(),
        activation_token: None,
    }
}

const ACTIVATED: TrayEvent = TrayEvent::Activated {
    activation_token: None,
};

const TOOLTIP: Changes = Changes {
    icon: false,
    tooltip: true,
    menu: false,
};

const MENU: Changes = Changes {
    icon: false,
    tooltip: false,
    menu: true,
};

fn removals(calls: &[Call]) -> usize {
    calls.iter().filter(|call| **call == Call::Remove).count()
}

/// Hàm gọi lại gửi mọi sự kiện vào kênh.
fn recorder() -> (impl FnMut(TrayEvent) + Send + 'static, Receiver<TrayEvent>) {
    let (send, receive) = channel();
    (move |event| send.send(event).unwrap(), receive)
}

/// Hàm gọi lại dừng ở mỗi sự kiện tới khi test cho đi tiếp.
struct Gate {
    entered: Receiver<TrayEvent>,
    go: Sender<()>,
}

fn gate() -> (impl FnMut(TrayEvent) + Send + 'static, Gate) {
    let (enter, entered) = channel();
    let (go, wait) = channel();
    let on_event = move |event| {
        enter.send(event).unwrap();
        wait.recv_timeout(LIMIT).unwrap();
    };
    (on_event, Gate { entered, go })
}

fn invalid<T: std::fmt::Debug>(result: Result<T, TrayError>) -> bool {
    matches!(result, Err(TrayError::InvalidConfig(_)))
}

#[test]
fn a_bad_config_is_refused_before_the_thread_starts() {
    let bad_icon = |w, h| TrayConfig::new("org.example.App", icon(w, h));
    for config in [
        TrayConfig::new("", icon(16, 16)),
        TrayConfig::new("Trình xem", icon(16, 16)),
        bad_icon(15, 15),
        bad_icon(257, 257),
        bad_icon(32, 16),
        config().with_menu(TrayMenu::new().item("", "Open")),
        config().with_menu(TrayMenu::new().item("a", "A").check_item("a", "B", true)),
    ] {
        let world = Arc::new(World::default());
        let result = world.try_tray(config.clone(), |_| {});
        assert!(invalid(result.map(|_| ())), "{config:?}");
        assert_eq!(world.calls(), []);
        // Cùng lỗi ở hàm công khai, trên mọi nền tảng.
        assert!(invalid(Tray::new(config, |_| {}).map(|_| ())));
    }
}

#[test]
fn good_configs_are_accepted() {
    for edge in [16, 17, 256] {
        let world = Arc::new(World::default());
        let config = TrayConfig::new("org.example.App", icon(edge, edge));
        assert!(world.try_tray(config, |_| {}).is_ok(), "{edge}");
    }
}

#[test]
fn a_bad_update_is_refused_and_changes_nothing() {
    let world = Arc::new(World::default());
    let tray = world.tray(|_| {});
    assert!(invalid(tray.set_icon(icon(15, 15))));
    assert!(invalid(tray.set_menu(TrayMenu::new().item("", "x"))));
    tray.set_tooltip("next").unwrap();
    let calls = world.wait("cập nhật", |calls| calls.len() > 1);
    assert_eq!(calls[1], Call::Apply("next".into(), menu(), TOOLTIP));
}

#[test]
fn the_icon_appears_with_the_config_and_goes_away_on_drop() {
    let world = Arc::new(World::default());
    let tray = world.tray(|_| {});
    assert_eq!(world.calls(), [Call::Create("first".into(), menu())]);
    drop(tray);
    assert_eq!(world.calls()[1..], [Call::Remove]);
}

#[test]
fn a_failed_start_is_reported() {
    let world = Arc::new(World::default());
    *world.broken.lock().unwrap() = true;
    let result = world.try_tray(config(), |_| {}).map(|_| ());
    assert_eq!(result, Err(TrayError::Unavailable("broken".into())));

    let create = |_: &Desired, _: Sink| -> Result<Fake, TrayError> { panic!("cố ý") };
    let result = Tray::with_backend(config(), |_| {}, create).map(|_| ());
    assert!(
        matches!(result, Err(TrayError::Unavailable(_))),
        "{result:?}"
    );
}

#[test]
fn many_updates_apply_only_the_last_value() {
    let world = Arc::new(World::default());
    let (on_event, gate) = gate();
    let tray = world.tray(on_event);
    world.sink().event(ACTIVATED);
    gate.entered.recv_timeout(LIMIT).unwrap();
    for i in 1..=1000 {
        tray.set_tooltip(format!("{i}")).unwrap();
    }
    gate.go.send(()).unwrap();
    world.wait("cập nhật", |calls| calls.len() > 1);
    drop(tray);
    assert_eq!(
        world.calls()[1..],
        [Call::Apply("1000".into(), menu(), TOOLTIP), Call::Remove]
    );
}

#[test]
fn events_arrive_in_order_and_none_is_lost() {
    let world = Arc::new(World::default());
    let (on_event, events) = recorder();
    let _tray = world.tray(on_event);
    let sink = world.sink();
    let sent: Vec<_> = (0..100).map(|i| chosen(&i.to_string())).collect();
    for event in &sent {
        sink.event(event.clone());
    }
    let got: Vec<_> = sent
        .iter()
        .map(|_| events.recv_timeout(LIMIT).unwrap())
        .collect();
    assert_eq!(got, sent);
}

#[test]
fn an_open_menu_is_never_replaced() {
    let world = Arc::new(World::default());
    let (close, open) = channel();
    *world.menu.lock().unwrap() = Some(open);
    let tray = world.tray(|_| {});
    world.sink().request_menu();
    world.wait("menu mở", |calls| calls.contains(&Call::ShowMenu));
    let next = TrayMenu::new().item("other", "Other");
    tray.set_menu(next.clone()).unwrap();
    tray.set_tooltip("later").unwrap();
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(world.calls().last(), Some(&Call::ShowMenu));
    close.send(()).unwrap();
    let calls = world.wait("áp menu mới", |calls| calls.len() > 3);
    let both = Changes {
        tooltip: true,
        ..MENU
    };
    assert_eq!(
        calls[1..],
        [
            Call::ShowMenu,
            Call::MenuClosed,
            Call::Apply("later".into(), next, both)
        ]
    );
}

/// Windows gửi lựa chọn vào hàng đợi thông điệp ngay trước khi menu đóng. Thay menu trước khi vòng thông điệp chạy lại thì mất
/// lựa chọn đó.
#[test]
fn the_message_loop_runs_between_closing_the_menu_and_replacing_it() {
    let world = Arc::new(World::default());
    let desired = Desired {
        id: "a".into(),
        icon: icon(16, 16),
        tooltip: String::new(),
        menu: menu(),
    };
    let shared = Shared::new(desired.clone());
    let backend = world.create(&desired, shared.sink()).unwrap();
    let create = |desired: &Desired, sink: Sink| world.create(desired, sink);
    let mut on_event = |_| {};
    let mut run = pin!(drive(&shared, backend, &create, &mut on_event));
    let mut poll = || run.as_mut().poll(&mut Context::from_waker(Waker::noop()));

    let (close, open) = channel();
    *world.menu.lock().unwrap() = Some(open);
    shared.sink().request_menu();
    let updater = {
        let (world, shared) = (world.clone(), shared.clone());
        std::thread::spawn(move || {
            world.wait("menu mở", |calls| calls.contains(&Call::ShowMenu));
            shared.update(|_, changes| changes.menu = true).unwrap();
            close.send(()).unwrap();
        })
    };
    assert!(poll().is_pending());
    updater.join().unwrap();
    assert_eq!(world.calls().last(), Some(&Call::MenuClosed));
    assert!(poll().is_pending());
    assert_eq!(
        world.calls().last(),
        Some(&Call::Apply(String::new(), menu(), MENU))
    );
}

#[test]
fn the_menu_opens_with_the_latest_items() {
    let world = Arc::new(World::default());
    let (on_event, gate) = gate();
    let tray = world.tray(on_event);
    world.sink().event(ACTIVATED);
    gate.entered.recv_timeout(LIMIT).unwrap();
    world.sink().request_menu();
    let next = TrayMenu::new().item("other", "Other");
    tray.set_menu(next.clone()).unwrap();
    gate.go.send(()).unwrap();
    let calls = world.wait("menu mở", |calls| calls.contains(&Call::ShowMenu));
    assert_eq!(calls[1], Call::Apply("first".into(), next, MENU));
}

#[test]
fn an_empty_menu_does_not_open() {
    let world = Arc::new(World::default());
    let (on_event, events) = recorder();
    let tray = world
        .try_tray(config().with_menu(TrayMenu::new()), on_event)
        .unwrap();
    world.sink().request_menu();
    world.sink().event(ACTIVATED);
    events.recv_timeout(LIMIT).unwrap();
    drop(tray);
    assert_eq!(world.calls()[1..], [Call::Remove]);
}

/// `muda` tự đảo dấu khi bấm; dấu là của ứng dụng.
#[test]
fn choosing_a_check_item_restores_the_mark_of_the_application() {
    let world = Arc::new(World::default());
    let (on_event, events) = recorder();
    let tray = world.tray(on_event);
    world.sink().event(chosen("mute"));
    assert_eq!(events.recv_timeout(LIMIT).unwrap(), chosen("mute"));
    let calls = world.wait("đặt lại dấu", |calls| calls.len() > 1);
    assert_eq!(calls[1], Call::Apply("first".into(), menu(), MENU));

    // Mục thường không có dấu: không dựng lại menu.
    world.sink().event(chosen("open"));
    events.recv_timeout(LIMIT).unwrap();
    drop(tray);
    assert_eq!(world.calls()[2..], [Call::Remove]);
}

#[test]
fn a_new_mark_set_while_handling_the_click_applies_once() {
    let world = Arc::new(World::default());
    let (on_event, gate) = gate();
    let tray = world.tray(on_event);
    world.sink().event(chosen("mute"));
    gate.entered.recv_timeout(LIMIT).unwrap();
    let next = TrayMenu::new().check_item("mute", "Mute", true);
    tray.set_menu(next.clone()).unwrap();
    gate.go.send(()).unwrap();
    world.wait("áp menu", |calls| calls.len() > 1);
    drop(tray);
    assert_eq!(
        world.calls()[1..],
        [Call::Apply("first".into(), next, MENU), Call::Remove]
    );
}

#[test]
fn a_refused_update_rebuilds_the_icon_once_from_the_latest_state() {
    let world = Arc::new(World::default());
    let tray = world.tray(|_| {});
    *world.refuse.lock().unwrap() = 1;
    tray.set_tooltip("second").unwrap();
    world.wait("dựng lại", |calls| calls.len() > 2);
    tray.set_tooltip("third").unwrap();
    let calls = world.wait("cập nhật", |calls| calls.len() > 3);
    assert_eq!(
        calls[1..],
        [
            Call::Remove,
            Call::Create("second".into(), menu()),
            Call::Apply("third".into(), menu(), TOOLTIP),
        ]
    );
}

#[test]
fn a_tray_that_cannot_be_rebuilt_is_closed() {
    let world = Arc::new(World::default());
    let (on_event, gate) = gate();
    let tray = world.tray(on_event);
    *world.refuse.lock().unwrap() = 1;
    *world.broken.lock().unwrap() = true;
    tray.set_tooltip("second").unwrap();
    let stopped = TrayEvent::Stopped {
        error: TrayError::Unavailable("broken".into()),
    };
    assert_eq!(gate.entered.recv_timeout(LIMIT).unwrap(), stopped);
    // Ứng dụng còn đang xử lý tin đó: icon đã gỡ, và khay đã đóng.
    assert_eq!(removals(&world.calls()), 1);
    assert_eq!(tray.set_tooltip("third"), Err(TrayError::Closed));
    world.sink().event(ACTIVATED);
    gate.go.send(()).unwrap();
    // Tin cuối cùng: hàm của ứng dụng bị thả, kênh đóng.
    assert!(gate.entered.recv_timeout(LIMIT).is_err());
    wait_closed(&tray);
}

#[test]
fn a_panic_while_handling_the_stop_stays_in_the_tray() {
    let world = Arc::new(World::default());
    let tray = world.tray(|_| panic!("cố ý"));
    *world.refuse.lock().unwrap() = 1;
    *world.broken.lock().unwrap() = true;
    tray.set_tooltip("second").unwrap();
    wait_closed(&tray);
    drop(tray);
    assert_eq!(removals(&world.calls()), 1);
}

/// Chờ luồng khay kết thúc hẳn.
fn wait_closed(tray: &Tray) {
    for _ in 0..LIMIT.as_millis() {
        if tray.set_tooltip("x") == Err(TrayError::Closed) {
            assert_eq!(tray.set_menu(menu()), Err(TrayError::Closed));
            assert_eq!(tray.set_icon(icon(16, 16)), Err(TrayError::Closed));
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("khay không đóng");
}

#[test]
fn the_callback_may_update_and_drop_the_tray() {
    let world = Arc::new(World::default());
    let slot: Arc<Mutex<Option<Tray>>> = Arc::default();
    let (done, finished) = channel();
    let tray = world.tray({
        let slot = slot.clone();
        move |_| {
            let tray = slot.lock().unwrap().take().unwrap();
            tray.set_tooltip("from the callback").unwrap();
            tray.set_menu(TrayMenu::new()).unwrap();
            tray.set_icon(icon(32, 32)).unwrap();
            drop(tray); // chờ chính mình thì hết 1 giây mới về
            done.send(()).unwrap();
        }
    });
    *slot.lock().unwrap() = Some(tray);
    world.sink().event(ACTIVATED);
    finished
        .recv_timeout(super::worker::CLOSE_LIMIT / 2)
        .expect("thả trong hàm gọi lại không được chờ");
    world.wait("gỡ", |calls| removals(calls) == 1);
}

#[test]
fn a_panicking_callback_closes_only_the_tray() {
    let world = Arc::new(World::default());
    let tray = world.tray(|_| panic!("cố ý"));
    world.sink().event(ACTIVATED);
    world.wait("gỡ", |calls| removals(calls) == 1);
    wait_closed(&tray);
    drop(tray);
    assert_eq!(removals(&world.calls()), 1);
}

#[test]
fn dropping_with_an_open_menu_returns_and_the_icon_goes_later() {
    let world = Arc::new(World::default());
    let (close, open) = channel();
    *world.menu.lock().unwrap() = Some(open);
    let (on_event, events) = recorder();
    let tray = world.tray(on_event);
    world.sink().request_menu();
    world.wait("menu mở", |calls| calls.contains(&Call::ShowMenu));
    world.sink().event(chosen("open"));
    drop(tray);
    assert_eq!(removals(&world.calls()), 0);
    close.send(()).unwrap();
    world.wait("gỡ", |calls| removals(calls) == 1);
    // Khay đã thả: lựa chọn còn trong hàng không tới ứng dụng nữa (kênh đóng, không có tin).
    assert!(events.recv_timeout(LIMIT).is_err());
}

#[test]
fn two_trays_keep_their_events_apart() {
    let worlds = [Arc::new(World::default()), Arc::new(World::default())];
    let (first, first_events) = recorder();
    let (second, second_events) = recorder();
    let one = worlds[0].tray(first);
    let two = worlds[1].tray(second);
    worlds[1].sink().event(chosen("two"));
    worlds[0].sink().event(chosen("one"));
    assert_eq!(first_events.recv_timeout(LIMIT).unwrap(), chosen("one"));
    assert_eq!(second_events.recv_timeout(LIMIT).unwrap(), chosen("two"));
    drop(one);
    two.set_tooltip("still here").unwrap();
    worlds[1].wait("cập nhật", |calls| calls.len() > 1);
    assert_eq!(removals(&worlds[1].calls()), 0);
}

#[test]
fn availability_is_reported_only_when_it_changes() {
    let world = Arc::new(World::default());
    let (on_event, events) = recorder();
    let _tray = world.tray(on_event);
    let sink = world.sink();
    for available in [true, false, false, true, true] {
        sink.available(available);
    }
    sink.event(ACTIVATED);
    let got: Vec<_> = (0..3)
        .map(|_| events.recv_timeout(LIMIT).unwrap())
        .collect();
    assert_eq!(
        got,
        [
            TrayEvent::AvailabilityChanged { available: false },
            TrayEvent::AvailabilityChanged { available: true },
            ACTIVATED
        ]
    );
}

#[test]
fn nul_never_reaches_the_system() {
    let world = Arc::new(World::default());
    let tray = world
        .try_tray(config().with_tooltip("a\0b"), |_| {})
        .unwrap();
    tray.set_tooltip("c\0d").unwrap();
    let calls = world.wait("cập nhật", |calls| calls.len() > 1);
    assert_eq!(calls[0], Call::Create("ab".into(), menu()));
    assert_eq!(calls[1], Call::Apply("cd".into(), menu(), TOOLTIP));
}

#[test]
fn a_tray_can_be_shared_between_threads() {
    fn shared<T: Send + Sync>() {}
    shared::<Tray>();
}

/// Vòng thông điệp Win32 thật với icon giả: lệnh từ luồng khác đánh thức nó, hai khay cùng lúc.
#[cfg(windows)]
#[test]
fn the_win32_message_loop_serves_updates_from_other_threads() {
    struct Looped(Fake);
    impl Backend for Looped {
        fn block_on(future: impl Future<Output = ()>) {
            SystemBackend::block_on(future);
        }
        fn apply(&mut self, desired: &Desired, changes: Changes) -> Result<(), Refused> {
            self.0.apply(desired, changes)
        }
    }
    let worlds = [Arc::new(World::default()), Arc::new(World::default())];
    let trays = worlds.each_ref().map(|world| {
        let world = world.clone();
        Tray::with_backend(
            config(),
            |_| {},
            move |desired, sink| world.create(desired, sink).map(Looped),
        )
        .unwrap()
    });
    for (world, tray) in worlds.iter().zip(&trays) {
        for text in ["a", "b", "c"] {
            tray.set_tooltip(text).unwrap();
            world.wait(
                text,
                |calls| matches!(calls.last(), Some(Call::Apply(last, ..)) if last == text),
            );
        }
    }
    drop(trays);
    for world in &worlds {
        assert_eq!(removals(&world.calls()), 1);
    }
}

/// Sự kiện thật của `tray-icon` và `muda` đi qua hàm nhận toàn cục tới đúng khay, đúng việc.
#[cfg(windows)]
mod windows_routes {
    use tray_icon::menu::{MenuEvent, MenuId};
    use tray_icon::{MouseButton, MouseButtonState, Rect, TrayIconEvent, TrayIconId};

    use super::super::rules::menu_id;
    use super::super::windows::{Registration, on_icon_event, on_menu_event};
    use super::*;

    /// Một khay giả có chỗ nhận sự kiện thật.
    struct Routed {
        world: Arc<World>,
        events: Receiver<TrayEvent>,
        route: Registration,
        _tray: Tray,
    }

    impl Routed {
        fn new() -> Self {
            let world = Arc::new(World::default());
            let (on_event, events) = recorder();
            let tray = world.tray(on_event);
            let route = Registration::new(world.sink());
            Self {
                world,
                events,
                route,
                _tray: tray,
            }
        }

        fn click(&self, button: MouseButton, button_state: MouseButtonState) {
            on_icon_event(TrayIconEvent::Click {
                id: TrayIconId::new(&self.route.0),
                position: Default::default(),
                rect: Rect::default(),
                button,
                button_state,
                activation_token: None,
            });
        }

        fn double_click(&self, button: MouseButton) {
            on_icon_event(TrayIconEvent::DoubleClick {
                id: TrayIconId::new(&self.route.0),
                position: Default::default(),
                rect: Rect::default(),
                button,
            });
        }

        fn choose(&self, item: &str) -> bool {
            on_menu_event(&MenuEvent {
                id: MenuId(menu_id(&self.route.0, item)),
            })
        }

        /// Mọi sự kiện đã tới ứng dụng, và số lần menu mở. Gửi thẳng một dấu mốc vào khay, không qua phần định tuyến.
        fn received(&self) -> (Vec<TrayEvent>, usize) {
            self.world.sink().event(chosen("mốc"));
            let next = || self.events.recv_timeout(LIMIT).unwrap();
            let events = std::iter::repeat_with(next)
                .take_while(|event| *event != chosen("mốc"))
                .collect();
            let calls = self.world.calls();
            let menus = calls.iter().filter(|call| **call == Call::ShowMenu);
            (events, menus.count())
        }
    }

    use MouseButton::{Left, Middle, Right};
    use MouseButtonState::{Down, Up};

    #[test]
    fn a_left_click_activates_only_its_own_tray() {
        let (one, two) = (Routed::new(), Routed::new());
        two.click(Left, Down);
        two.click(Left, Up);
        assert_eq!(one.received(), (vec![], 0));
        assert_eq!(two.received(), (vec![ACTIVATED], 0));
    }

    #[test]
    fn a_right_click_opens_only_its_own_menu() {
        let (one, two) = (Routed::new(), Routed::new());
        one.click(Right, Down);
        one.click(Right, Up);
        assert_eq!(one.received(), (vec![], 1));
        assert_eq!(two.received(), (vec![], 0));
    }

    /// Windows gửi: nhấn, nhả, nhấp đúp, nhả.
    #[test]
    fn a_double_click_activates_once() {
        let tray = Routed::new();
        tray.click(Left, Down);
        tray.click(Left, Up);
        tray.double_click(Left);
        tray.click(Left, Up);
        assert_eq!(tray.received(), (vec![ACTIVATED], 0));
    }

    #[test]
    fn other_buttons_do_nothing() {
        let tray = Routed::new();
        tray.click(Middle, Down);
        tray.click(Middle, Up);
        tray.double_click(Middle);
        tray.double_click(Right);
        assert_eq!(tray.received(), (vec![], 0));
    }

    #[test]
    fn a_menu_choice_reaches_only_its_own_tray() {
        let (one, two) = (Routed::new(), Routed::new());
        assert!(two.choose("open"));
        assert!(one.choose("quit"));
        assert!(two.choose("quit"));
        assert_eq!(one.received(), (vec![chosen("quit")], 0));
        assert_eq!(two.received(), (vec![chosen("open"), chosen("quit")], 0));
    }

    #[test]
    fn a_menu_of_the_application_is_left_to_it() {
        let tray = Routed::new();
        let id = MenuId("open".into());
        assert!(!on_menu_event(&MenuEvent { id }));
        assert_eq!(tray.received(), (vec![], 0));
    }

    #[test]
    fn a_removed_tray_gets_nothing_and_the_other_goes_on() {
        let (mut one, two) = (Routed::new(), Routed::new());
        let old = std::mem::replace(&mut one.route, Registration::new(one.world.sink()));
        let id = old.0.clone();
        drop(old);
        on_icon_event(TrayIconEvent::Click {
            id: TrayIconId::new(&id),
            position: Default::default(),
            rect: Rect::default(),
            button: Left,
            button_state: Up,
            activation_token: None,
        });
        // Vẫn là mục của engine: không chuyển cho ứng dụng.
        assert!(on_menu_event(&MenuEvent {
            id: MenuId(menu_id(&id, "open")),
        }));
        two.click(Left, Up);
        assert_eq!(one.received(), (vec![], 0));
        assert_eq!(two.received(), (vec![ACTIVATED], 0));
    }
}

/// Icon và menu thật của Windows: dựng, cập nhật, gỡ. Máy không có Explorer thì `tray-icon` từ chối cập nhật và engine dựng lại, nên
/// test này qua ở cả hai nơi. Nó không chứng minh icon hiện ra: việc đó cần người xem.
#[cfg(windows)]
#[test]
fn a_real_windows_icon_is_created_updated_and_removed() {
    struct Real(SystemBackend, Arc<World>);
    impl Backend for Real {
        fn block_on(future: impl Future<Output = ()>) {
            SystemBackend::block_on(future);
        }
        fn apply(&mut self, desired: &Desired, changes: Changes) -> Result<(), Refused> {
            self.0.apply(desired, changes)?;
            let (tooltip, menu) = (desired.tooltip.clone(), desired.menu.clone());
            self.1.log(Call::Apply(tooltip, menu, changes));
            Ok(())
        }
    }
    impl Drop for Real {
        fn drop(&mut self) {
            self.1.log(Call::Remove);
        }
    }
    let world = Arc::new(World::default());
    let (on_event, events) = recorder();
    let tray = {
        let world = world.clone();
        Tray::with_backend(config(), on_event, move |desired, sink| {
            let real = SystemBackend::create(desired, sink)?;
            world.log(Call::Create(desired.tooltip.clone(), desired.menu.clone()));
            Ok(Real(real, world.clone()))
        })
        .unwrap()
    };
    let next = TrayMenu::new().item("other", "Other & more");
    tray.set_icon(icon(32, 32)).unwrap();
    tray.set_menu(next.clone()).unwrap();
    tray.set_tooltip("second").unwrap();
    // Áp thẳng hay dựng lại đều phải tới trạng thái cuối.
    world.wait("trạng thái cuối", |calls| {
        matches!(calls.last(), Some(Call::Create(text, menu) | Call::Apply(text, menu, _))
            if text == "second" && *menu == next)
    });
    drop(tray);
    let calls = world.wait("gỡ", |calls| calls.last() == Some(&Call::Remove));
    let created = calls.iter().filter(|call| matches!(call, Call::Create(..)));
    assert_eq!(created.count(), removals(&calls));
    // Không có tin nào, kể cả `Stopped`.
    assert!(events.recv_timeout(LIMIT).is_err());
}
