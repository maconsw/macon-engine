//! Khay trên Windows: icon và menu của `tray-icon`, vòng thông điệp của `winmsg-executor`.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Once, PoisonError};

use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use super::rules::{
    Click, Clicks, Press, menu_id, menu_label, split_menu_id, tray_id, windows_tooltip,
};
use super::worker::{Backend, Changes, Desired, Refused, Sink};
use super::{Item, TrayError, TrayEvent, TrayMenu};
use crate::graphics::image::DecodedImage;

/// Nơi nhận sự kiện của một khay.
struct Route {
    sink: Sink,
    clicks: Clicks,
}

/// Mã khay tới nơi nhận. Hàm nhận sự kiện của `tray-icon` và `muda` là toàn cục của tiến trình.
static ROUTES: Mutex<BTreeMap<String, Route>> = Mutex::new(BTreeMap::new());

fn routes() -> MutexGuard<'static, BTreeMap<String, Route>> {
    ROUTES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Đặt hai hàm nhận sự kiện, một lần cho cả tiến trình.
fn install_handlers() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        TrayIconEvent::set_event_handler(Some(on_icon_event));
        let previous = MenuEvent::set_event_handler(None);
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            if !on_menu_event(&event)
                && let Some(previous) = &previous
            {
                previous(event);
            }
        })));
    });
}

pub(super) fn on_icon_event(event: TrayIconEvent) {
    let press = match &event {
        TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } => Press::LeftUp,
        TrayIconEvent::Click {
            button: MouseButton::Right,
            button_state: MouseButtonState::Up,
            ..
        } => Press::RightUp,
        TrayIconEvent::DoubleClick {
            button: MouseButton::Left,
            ..
        } => Press::LeftDouble,
        _ => return,
    };
    let mut routes = routes();
    let Some(route) = routes.get_mut(event.id().as_ref()) else {
        return;
    };
    match route.clicks.on(press) {
        Some(Click::Activate) => route.sink.event(TrayEvent::Activated {
            activation_token: None,
        }),
        Some(Click::ShowMenu) => route.sink.request_menu(),
        None => {}
    }
}

/// `false` nếu mục không thuộc menu của engine.
pub(super) fn on_menu_event(event: &MenuEvent) -> bool {
    let Some((tray, item)) = split_menu_id(event.id().as_ref()) else {
        return false;
    };
    if let Some(route) = routes().get(tray) {
        route.sink.event(TrayEvent::MenuItem {
            id: item.to_owned(),
            activation_token: None,
        });
    }
    true
}

/// Chỗ của một khay trong [`ROUTES`].
pub(super) struct Registration(pub(super) String);

impl Registration {
    pub(super) fn new(sink: Sink) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let id = tray_id(NEXT.fetch_add(1, Ordering::Relaxed));
        let clicks = Clicks::default();
        routes().insert(id.clone(), Route { sink, clicks });
        Self(id)
    }
}

impl Drop for Registration {
    fn drop(&mut self) {
        let route = routes().remove(&self.0);
        drop(route);
    }
}

pub(super) struct SystemBackend {
    // Thứ tự thả: gỡ icon trước, rồi mới bỏ nơi nhận.
    icon: TrayIcon,
    registration: Registration,
}

impl SystemBackend {
    /// Explorer chưa chạy thì vẫn thành công: icon hiện khi nó sẵn sàng.
    pub(super) fn create(desired: &Desired, sink: Sink) -> Result<Self, TrayError> {
        let unavailable = |error: &dyn std::fmt::Display| TrayError::Unavailable(error.to_string());
        install_handlers();
        let registration = Registration::new(sink);
        let menu = menu(&registration.0, &desired.menu).map_err(|e| unavailable(&e))?;
        let icon = TrayIconBuilder::new()
            .with_id(&registration.0)
            .with_icon(image(&desired.icon).map_err(|e| unavailable(&e))?)
            .with_tooltip(windows_tooltip(&desired.tooltip))
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_menu_on_right_click(false)
            .build()
            .map_err(|e| unavailable(&e))?;
        Ok(Self { icon, registration })
    }
}

impl Backend for SystemBackend {
    fn block_on(future: impl Future<Output = ()>) {
        winmsg_executor::block_on(future);
    }

    /// Explorer vắng mặt thì `tray-icon` trả lỗi và quên giá trị mới, nên phải dựng lại.
    fn apply(&mut self, desired: &Desired, changes: Changes) -> Result<(), Refused> {
        if changes.icon {
            let icon = image(&desired.icon).map_err(|_| Refused)?;
            self.icon.set_icon(Some(icon)).map_err(|_| Refused)?;
        }
        if changes.tooltip {
            let text = windows_tooltip(&desired.tooltip);
            self.icon.set_tooltip(Some(text)).map_err(|_| Refused)?;
        }
        if changes.menu {
            let menu = menu(&self.registration.0, &desired.menu).map_err(|_| Refused)?;
            self.icon.set_menu(Some(Box::new(menu)));
        }
        Ok(())
    }

    /// Chạy vòng thông điệp riêng của menu; trả về khi menu đóng.
    fn show_menu(&mut self) {
        self.icon.show_menu();
    }
}

fn image(image: &DecodedImage) -> Result<Icon, tray_icon::BadIcon> {
    Icon::from_rgba(image.rgba().to_vec(), image.width(), image.height())
}

fn menu(tray: &str, items: &TrayMenu) -> Result<Menu, tray_icon::menu::Error> {
    let menu = Menu::new();
    for item in &items.items {
        match item {
            Item::Action { id, label } => {
                let label = menu_label(label, '&');
                menu.append(&MenuItem::with_id(menu_id(tray, id), label, true, None))?;
            }
            Item::Check { id, label, checked } => {
                let (id, label) = (menu_id(tray, id), menu_label(label, '&'));
                menu.append(&CheckMenuItem::with_id(id, label, true, *checked, None))?;
            }
            Item::Disabled { label } => {
                menu.append(&MenuItem::new(menu_label(label, '&'), false, None))?;
            }
            Item::Separator => menu.append(&PredefinedMenuItem::separator())?,
        }
    }
    Ok(menu)
}
