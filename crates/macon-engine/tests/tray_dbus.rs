//! Khay trên Linux với `ksni` thật và một desktop giả trên D-Bus riêng (`dbus-run-session`), không chạm desktop của máy.
//!
//! Máy thiếu `dbus-run-session` thì test ĐỎ, không bỏ qua.
#![cfg(all(feature = "tray", target_os = "linux"))]

use std::collections::HashMap;
use std::process::Command;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use macon_engine::graphics::image::DecodedImage;
use macon_engine::platform::tray::{Tray, TrayConfig, TrayError, TrayEvent, TrayMenu};
use pollster::block_on;
use zbus::{OwnedVariant, Variant};

mod common;

const LIMIT: Duration = Duration::from_secs(10);
const ITEM: (&str, &str) = ("/StatusNotifierItem", "org.kde.StatusNotifierItem");
const MENU: (&str, &str) = ("/MenuBar", "com.canonical.dbusmenu");

/// Chạy test `name` (bị `#[ignore]`) của chính tệp này trong một tiến trình con.
fn run_child(command: &mut Command, name: &str) {
    let output = command
        .args([name, "--exact", "--ignored", "--nocapture"])
        .output()
        .expect("không chạy được tiến trình con (thiếu dbus-run-session?)");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && text.contains("1 passed"),
        "{text}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn the_tray_talks_to_a_desktop_over_dbus() {
    let _watchdog = common::watchdog!();
    let own = std::env::current_exe().unwrap();
    let mut command = Command::new("dbus-run-session");
    run_child(command.arg("--").arg(own), "desktop_session");
}

#[test]
fn no_session_bus_is_an_error() {
    let _watchdog = common::watchdog!();
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent/bus");
    run_child(&mut command, "without_a_bus");
}

#[test]
#[ignore = "chạy trong tiến trình con của no_session_bus_is_an_error"]
fn without_a_bus() {
    let result = Tray::new(config(), |_| {}).map(|_| ());
    assert!(
        matches!(result, Err(TrayError::Unavailable(_))),
        "{result:?}"
    );
}

/// Khay của desktop: chỉ ghi lại tên D-Bus của icon đăng ký.
struct Watcher(Arc<Mutex<Vec<String>>>);

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    async fn register_status_notifier_item(&self, service: &str) {
        self.0.lock().unwrap().push(service.to_owned());
    }

    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }
}

struct Desktop {
    connection: zbus::Connection,
    items: Arc<Mutex<Vec<String>>>,
}

impl Desktop {
    fn start() -> Self {
        let items = Arc::<Mutex<Vec<String>>>::default();
        let connection = block_on(
            zbus::connection::Builder::session()
                .serve_at("/StatusNotifierWatcher", Watcher(items.clone()))
                .name("org.kde.StatusNotifierWatcher")
                .build(),
        )
        .unwrap();
        Self { connection, items }
    }

    fn item(&self) -> String {
        wait("icon đăng ký", || {
            self.items.lock().unwrap().last().cloned()
        })
    }

    fn proxy(&self, (path, interface): (&'static str, &'static str)) -> zbus::Proxy<'static> {
        block_on(zbus::Proxy::new(
            &self.connection,
            self.item(),
            path,
            interface,
        ))
        .unwrap()
    }

    fn tooltip(&self) -> (String, String) {
        type ToolTip = (String, Vec<(i32, i32, Vec<u8>)>, String, String);
        let tip: ToolTip = block_on(self.proxy(ITEM).get_property("ToolTip")).unwrap();
        (tip.2, tip.3)
    }

    fn rows(&self) -> Vec<Row> {
        type Layout = (i32, HashMap<String, OwnedVariant>, Vec<OwnedVariant>);
        let query = (0i32, -1i32, Vec::<String>::new());
        let (_revision, root): (u32, Layout) =
            block_on(self.proxy(MENU).call("GetLayout", &query)).unwrap();
        let row = |value: OwnedVariant| {
            let (id, properties, _): Layout = value.try_into().unwrap();
            let text = |key: &str| {
                let value = properties.get(key)?.clone();
                String::try_from(value).ok()
            };
            let number = |key: &str| i32::try_from(properties.get(key)?.clone()).ok();
            let enabled = properties
                .get("enabled")
                .and_then(|value| bool::try_from(value.clone()).ok());
            Row {
                id,
                label: text("label").unwrap_or_default(),
                separator: text("type").as_deref() == Some("separator"),
                enabled: enabled.unwrap_or(true),
                checked: number("toggle-state") == Some(1),
            }
        };
        root.2.into_iter().map(row).collect()
    }

    fn give_token(&self, token: &str) {
        let call = self.proxy(ITEM);
        let _: () = block_on(call.call("ProvideXdgActivationToken", &(token,))).unwrap();
    }

    fn activate(&self) {
        let _: () = block_on(self.proxy(ITEM).call("Activate", &(0i32, 0i32))).unwrap();
    }

    fn click(&self, label: &str) {
        let rows = self.rows();
        let row = rows.iter().find(|row| row.label == label).unwrap();
        let event = (row.id, "clicked", Variant::from(0i32), 0u32);
        let _: () = block_on(self.proxy(MENU).call("Event", &event)).unwrap();
    }

    fn stop(self) {
        block_on(self.connection.close()).unwrap();
    }
}

#[derive(Debug)]
struct Row {
    id: i32,
    label: String,
    separator: bool,
    enabled: bool,
    checked: bool,
}

fn wait<T>(what: &str, mut ready: impl FnMut() -> Option<T>) -> T {
    for _ in 0..LIMIT.as_millis() / 5 {
        if let Some(value) = ready() {
            return value;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("chờ mãi không thấy: {what}");
}

fn config() -> TrayConfig {
    let icon = DecodedImage::from_rgba8(16, 16, [1, 2, 3, 4].repeat(256)).unwrap();
    let menu = TrayMenu::new()
        .item("open", "Mở _tệp")
        .check_item("mute", "Tắt tiếng", true)
        .separator()
        .disabled_item("Đang chạy");
    TrayConfig::new("org.example.App", icon)
        .with_tooltip("<b>đậm</b>")
        .with_menu(menu)
}

fn next(events: &Receiver<TrayEvent>) -> TrayEvent {
    events.recv_timeout(LIMIT).expect("thiếu sự kiện")
}

fn expect_available(events: &Receiver<TrayEvent>, expected: bool) {
    let event = next(events);
    assert!(
        matches!(event, TrayEvent::AvailabilityChanged { available, .. } if available == expected),
        "chờ {expected}, có {event:?}"
    );
}

fn expect_choice(events: &Receiver<TrayEvent>, expected: &str) {
    let event = next(events);
    assert!(
        matches!(&event, TrayEvent::MenuItem { id, activation_token: None, .. } if id == expected),
        "chờ {expected}, có {event:?}"
    );
}

#[test]
#[ignore = "chạy trong dbus-run-session của the_tray_talks_to_a_desktop_over_dbus"]
fn desktop_session() {
    let (send, events) = channel();
    let tray = Tray::new(config(), move |event| send.send(event).unwrap()).unwrap();

    // Desktop chưa có khay: không phải lỗi, và icon hiện khi khay tới.
    expect_available(&events, false);
    let desktop = Desktop::start();
    expect_available(&events, true);

    let item = desktop.proxy(ITEM);
    let id: String = block_on(item.get_property("Id")).unwrap();
    assert_eq!(id, "org.example.App");
    let icons: Vec<(i32, i32, Vec<u8>)> = block_on(item.get_property("IconPixmap")).unwrap();
    assert_eq!(icons, [(16, 16, [4, 1, 2, 3].repeat(256))]);
    // Chữ thuần: không nằm ở phần mô tả, nơi desktop đọc thẻ HTML.
    assert_eq!(desktop.tooltip(), ("<b>đậm</b>".into(), String::new()));

    let rows = desktop.rows();
    assert_eq!(rows.len(), 4, "{rows:?}");
    assert_eq!(rows[0].label, "Mở __tệp");
    assert!(rows[0].enabled && !rows[0].checked);
    assert_eq!(rows[1].label, "Tắt tiếng");
    assert!(rows[1].checked);
    assert!(rows[2].separator);
    assert_eq!(rows[3].label, "Đang chạy");
    assert!(!rows[3].enabled);

    desktop.activate();
    let event = next(&events);
    assert!(
        matches!(
            event,
            TrayEvent::Activated {
                activation_token: None,
                ..
            }
        ),
        "{event:?}"
    );
    desktop.give_token("token-1");
    desktop.activate();
    let event = next(&events);
    assert!(
        matches!(&event, TrayEvent::Activated { activation_token: Some(token), .. } if token == "token-1"),
        "{event:?}"
    );
    desktop.click("Mở __tệp");
    expect_choice(&events, "open");
    desktop.click("Tắt tiếng");
    expect_choice(&events, "mute");
    assert!(desktop.rows()[1].checked, "dấu là của ứng dụng");

    tray.set_tooltip("mới").unwrap();
    wait("tooltip mới", || {
        (desktop.tooltip().0 == "mới").then_some(())
    });
    tray.set_menu(TrayMenu::new().item("quit", "Thoát"))
        .unwrap();
    wait("menu mới", || (desktop.rows().len() == 1).then_some(()));
    desktop.click("Thoát");
    expect_choice(&events, "quit");

    // Khay khởi động lại: icon tự đăng ký lại, với trạng thái mới nhất.
    desktop.stop();
    expect_available(&events, false);
    tray.set_tooltip("đổi lúc vắng").unwrap();
    let desktop = Desktop::start();
    expect_available(&events, true);
    wait("tooltip sau khi trở lại", || {
        (desktop.tooltip().0 == "đổi lúc vắng").then_some(())
    });

    let item = desktop.proxy(ITEM);
    drop(tray);
    let gone: zbus::Result<String> = block_on(item.get_property("Id"));
    assert!(gone.is_err(), "icon còn trên D-Bus sau khi thả: {gone:?}");
    assert!(events.try_recv().is_err());
}
