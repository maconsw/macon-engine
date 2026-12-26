//! Khay trên Linux: StatusNotifierItem qua D-Bus, bằng `ksni`.

use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::{CheckmarkItem, StandardItem};
use ksni::{Icon, MenuItem, ToolTip};

use super::rules::{argb, cgroup_is_snap, menu_label};
use super::worker::{Backend, Changes, Desired, Refused, Sink};
use super::{Item, TrayError, TrayEvent};

/// Những gì `ksni` đọc để trả lời desktop. Hàm của nó chạy trên luồng của `ksni`, nên chỉ gửi vào `sink`.
struct Notifier {
    desired: Desired,
    sink: Sink,
}

/// Hàm `ksni` gọi khi người dùng chọn một mục.
type OnChoice = Box<dyn Fn(&mut Notifier, Option<String>) + Send>;

impl Notifier {
    fn choice(id: &str) -> OnChoice {
        let id = id.to_owned();
        Box::new(move |notifier: &mut Self, activation_token| {
            notifier.sink.event(TrayEvent::MenuItem {
                id: id.clone(),
                activation_token,
            });
        })
    }
}

impl ksni::Tray for Notifier {
    fn id(&self) -> String {
        self.desired.id.clone()
    }

    fn title(&self) -> String {
        self.desired.id.clone()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        let icon = &self.desired.icon;
        // Cạnh đã kiểm là từ 16 đến 256.
        vec![Icon {
            width: icon.width() as i32,
            height: icon.height() as i32,
            data: argb(icon.rgba()),
        }]
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            // Không để ở `description`: chỗ đó đọc thẻ HTML.
            title: self.desired.tooltip.clone(),
            ..ToolTip::default()
        }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let label = |label: &str| menu_label(label, '_');
        let item = |item: &Item| match item {
            Item::Action { id, label: text } => StandardItem {
                label: label(text),
                activate: Self::choice(id),
                ..StandardItem::default()
            }
            .into(),
            Item::Check {
                id,
                label: text,
                checked,
            } => CheckmarkItem {
                label: label(text),
                checked: *checked,
                activate: Self::choice(id),
                ..CheckmarkItem::default()
            }
            .into(),
            Item::Disabled { label: text } => StandardItem {
                label: label(text),
                enabled: false,
                ..StandardItem::default()
            }
            .into(),
            Item::Separator => MenuItem::Separator,
        };
        self.desired.menu.items.iter().map(item).collect()
    }

    fn activate(&mut self, _x: i32, _y: i32, activation_token: Option<String>) {
        self.sink.event(TrayEvent::Activated { activation_token });
    }

    fn tray_unavailable(&self, _reason: ksni::Error) -> bool {
        self.sink.available(false);
        true // giữ dịch vụ: khay có thể trở lại
    }

    fn tray_available(&self) {
        self.sink.available(true);
    }
}

pub(super) struct SystemBackend(Handle<Notifier>);

impl SystemBackend {
    /// Desktop chưa có khay thì vẫn thành công, và báo qua `sink`.
    pub(super) fn create(desired: &Desired, sink: Sink) -> Result<Self, TrayError> {
        // `ksni` chỉ báo lúc đầu khi khay thiếu; dựng lại sau một lần thiếu thì phải coi là có trước đã.
        sink.available(true);
        let notifier = Notifier {
            desired: desired.clone(),
            sink,
        };
        notifier
            .assume_sni_available(true)
            .disable_dbus_name(is_sandboxed())
            .spawn()
            .map(Self)
            .map_err(|error| TrayError::Unavailable(error.to_string()))
    }
}

impl Backend for SystemBackend {
    fn block_on(future: impl Future<Output = ()>) {
        pollster::block_on(future);
    }

    /// `ksni` tự so và chỉ gửi phần đã đổi. Nó bỏ qua lỗi gửi: mất kết nối D-Bus thì ở đây vẫn là `Ok`.
    fn apply(&mut self, desired: &Desired, _changes: Changes) -> Result<(), Refused> {
        let desired = desired.clone();
        self.0
            .update(|notifier| notifier.desired = desired)
            .ok_or(Refused)
    }
}

impl Drop for SystemBackend {
    fn drop(&mut self) {
        self.0.shutdown().wait();
    }
}

/// Flatpak và Snap không cho lấy tên D-Bus mà giao thức đòi.
fn is_sandboxed() -> bool {
    std::path::Path::new("/.flatpak-info").exists()
        || std::fs::read_to_string("/proc/self/cgroup").is_ok_and(|text| cgroup_is_snap(&text))
}
