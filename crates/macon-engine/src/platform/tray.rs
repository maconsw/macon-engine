//! **Experimental.** An icon in the system tray, with a tooltip and a small menu. Needs the `tray` feature.
//!
//! [`Tray`] works with or without a window: it has a thread of its own and does not use [`run`](super::run). It creates no event
//! loop, no GPU device and loads no fonts, so it suits a background process.
//!
//! | System | Tray |
//! |---|---|
//! | Windows | The notification area |
//! | Linux | StatusNotifierItem over D-Bus. KDE Plasma has it; GNOME needs the AppIndicator extension |
//! | macOS, web, Android, iOS | [`TrayError::Unsupported`] |
//!
//! Not yet tried on a real desktop.
//!
//! # A background process
//!
//! ```no_run
//! use macon_engine::graphics::image::DecodedImage;
//! use macon_engine::platform::tray::{Tray, TrayConfig, TrayEvent, TrayMenu};
//!
//! # fn open_window() {}
//! fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let icon = DecodedImage::from_rgba8(32, 32, [0x2f, 0x6f, 0xed, 0xff].repeat(32 * 32))?;
//!     let menu = TrayMenu::new().item("open", "Open").separator().item("quit", "Quit");
//!     let config = TrayConfig::new("org.example.App", icon).with_tooltip("Running").with_menu(menu);
//!     let (send, events) = std::sync::mpsc::channel();
//!     let tray = Tray::new(config, move |event| {
//!         let _ = send.send(event);
//!     })?;
//!     for event in events {
//!         match event {
//!             TrayEvent::Activated { .. } => open_window(),
//!             TrayEvent::MenuItem { id, .. } if id == "open" => open_window(),
//!             TrayEvent::MenuItem { id, .. } if id == "quit" => break,
//!             _ => {}
//!         }
//!     }
//!     drop(tray);
//!     Ok(())
//! }
//! ```
//!
//! # Together with a window
//!
//! Send the event into a channel, call [`Proxy::wake`](crate::scheduler::Proxy::wake), and read the channel on
//! [`PlatformEvent::Woken`](super::PlatformEvent::Woken).
//!
//! A process can open its window only once: [`run`](super::run) returns when the application exits and cannot be called again, and
//! there is no command to hide the window yet. To keep an icon after the window closes, let a background process hold the icon and
//! start the user interface as another process.
//!
//! # Notes
//!
//! - **Always put an "Open" item in the menu.** Some Linux desktops open the menu on a left click instead of sending
//!   [`TrayEvent::Activated`].
//! - **The tray may be missing on Linux.** Do not make it the only way back into the application: see
//!   [`TrayEvent::AvailabilityChanged`].
//! - **A lost D-Bus connection is not noticed on Linux.** If the session bus goes away while the tray runs, the icon is gone, but the
//!   `set_*` methods still return `Ok` and there is no [`TrayEvent::Stopped`].
//! - A process that is killed can leave its icon behind on Windows until the pointer moves over it.
//! - On Windows the icon and the menu are sharp at every display scale only if the process is DPI aware. [`run`](super::run) takes
//!   care of that; a process without a window should say so in its application manifest.
//! - On Windows the crates `tray-icon` 0.29 and `muda` 0.22 each have one event handler for the whole process, and the engine takes
//!   both at the first tray. An application that also uses these versions must set its `muda` handler before that (it still gets the
//!   events of its own menus) and must not set a `tray-icon` handler.

#[cfg(target_os = "linux")]
mod linux;
mod rules;
#[cfg(test)]
mod tests;
#[cfg(not(any(windows, target_os = "linux")))]
mod unsupported;
#[cfg(windows)]
mod windows;
mod worker;

use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

#[cfg(target_os = "linux")]
use self::linux::SystemBackend;
#[cfg(not(any(windows, target_os = "linux")))]
use self::unsupported::SystemBackend;
#[cfg(windows)]
use self::windows::SystemBackend;
use self::worker::{Backend, Desired, Shared, Sink};
use crate::graphics::image::DecodedImage;
use crate::runtime::event::{app_id_problem, icon_problem};

/// **Experimental.** What to show in the tray.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct TrayConfig {
    /// Names the application, by the rules of [`WindowConfig::with_app_id`](super::WindowConfig::with_app_id).
    pub id: String,
    /// The icon, by the rules of [`WindowConfig::with_icon`](super::WindowConfig::with_icon).
    pub icon: DecodedImage,
    /// Text shown when the pointer rests on the icon. Empty by default.
    pub tooltip: String,
    /// The menu of the icon. Empty by default.
    pub menu: TrayMenu,
}

impl TrayConfig {
    /// A tray icon without a tooltip or a menu.
    pub fn new(id: impl Into<String>, icon: DecodedImage) -> Self {
        Self {
            id: id.into(),
            icon,
            tooltip: String::new(),
            menu: TrayMenu::new(),
        }
    }

    /// Sets the tooltip. See [`Tray::set_tooltip`].
    #[must_use]
    pub fn with_tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = text.into();
        self
    }

    /// Sets the menu.
    #[must_use]
    pub fn with_menu(mut self, menu: TrayMenu) -> Self {
        self.menu = menu;
        self
    }

    fn check(&self) -> Result<(), TrayError> {
        if let Some(problem) = app_id_problem(&self.id) {
            return Err(TrayError::InvalidConfig(problem));
        }
        check_icon(&self.icon)?;
        self.menu.check()
    }
}

fn check_icon(icon: &DecodedImage) -> Result<(), TrayError> {
    icon_problem(icon).map_or(Ok(()), |problem| {
        Err(TrayError::InvalidConfig(format!("tray {problem}")))
    })
}

/// Một dòng của [`TrayMenu`].
#[derive(Debug, Clone, PartialEq, Eq)]
enum Item {
    Action {
        id: String,
        label: String,
    },
    Check {
        id: String,
        label: String,
        checked: bool,
    },
    Disabled {
        label: String,
    },
    Separator,
}

/// **Experimental.** The menu of a tray icon: a list of items, without submenus.
///
/// Labels are plain text: `&` and `_` are shown as they are, and a control character becomes a space. Each id must be unique in the
/// menu and not empty; [`Tray::new`] and [`Tray::set_menu`] return [`TrayError::InvalidConfig`] otherwise.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrayMenu {
    items: Vec<Item>,
}

impl TrayMenu {
    /// An empty menu.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds an item.
    #[must_use]
    pub fn item(mut self, id: impl Into<String>, label: impl Into<String>) -> Self {
        self.items.push(Item::Action {
            id: id.into(),
            label: label.into(),
        });
        self
    }

    /// Adds an item with a check mark. The mark belongs to the application: choosing the item only sends
    /// [`TrayEvent::MenuItem`]. To change the mark, call [`Tray::set_menu`] with the new menu.
    #[must_use]
    pub fn check_item(
        mut self,
        id: impl Into<String>,
        label: impl Into<String>,
        checked: bool,
    ) -> Self {
        self.items.push(Item::Check {
            id: id.into(),
            label: label.into(),
            checked,
        });
        self
    }

    /// Adds an item that is shown but cannot be chosen, e.g. a status line.
    #[must_use]
    pub fn disabled_item(mut self, label: impl Into<String>) -> Self {
        self.items.push(Item::Disabled {
            label: label.into(),
        });
        self
    }

    /// Adds a line between two groups of items.
    #[must_use]
    pub fn separator(mut self) -> Self {
        self.items.push(Item::Separator);
        self
    }

    fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    fn has_check_item(&self, wanted: &str) -> bool {
        self.items
            .iter()
            .any(|item| matches!(item, Item::Check { id, .. } if id == wanted))
    }

    fn check(&self) -> Result<(), TrayError> {
        let mut seen = BTreeSet::new();
        for item in &self.items {
            let (Item::Action { id, .. } | Item::Check { id, .. }) = item else {
                continue;
            };
            if id.is_empty() {
                let problem = "a tray menu item has an empty id".into();
                return Err(TrayError::InvalidConfig(problem));
            }
            if !seen.insert(id) {
                let problem = format!("two tray menu items have the id {id:?}");
                return Err(TrayError::InvalidConfig(problem));
            }
        }
        Ok(())
    }
}

/// **Experimental.** What the user or the desktop did.
///
/// `activation_token` is only ever set on Linux. Wayland needs it to bring a window to the front: put it into the environment
/// variable `XDG_ACTIVATION_TOKEN` of the process that opens the window. The windows of this engine do not read that variable yet.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum TrayEvent {
    /// The user asked to open the application: a left click on Windows (a double click counts once), the primary action of the
    /// desktop on Linux.
    #[non_exhaustive]
    Activated {
        /// Lets another process bring its window to the front (Wayland).
        activation_token: Option<String>,
    },
    /// The user chose an item of the menu.
    #[non_exhaustive]
    MenuItem {
        /// The id given to [`TrayMenu::item`] or [`TrayMenu::check_item`].
        id: String,
        /// Lets another process bring its window to the front (Wayland).
        activation_token: Option<String>,
    },
    /// Whether the desktop can show the icon. Linux only, sent when it changes; until then assume that it can.
    ///
    /// `false` can come right after [`Tray::new`] (a desktop without a tray) and later (the tray restarts). The icon comes back by
    /// itself when the tray does.
    #[non_exhaustive]
    AvailabilityChanged {
        /// `true` if the desktop shows the icon.
        available: bool,
    },
    /// The tray has stopped by itself: the system refused an update and then a new icon. This is the last event; the `set_*` methods
    /// return [`TrayError::Closed`] from here on. To try again, drop this tray and create a new one.
    ///
    /// Not every loss is noticed: see the notes of the [module](self).
    #[non_exhaustive]
    Stopped {
        /// Why there could be no new icon.
        error: TrayError,
    },
}

/// **Experimental.** Why a tray call failed.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum TrayError {
    /// The id, the icon or the menu breaks a rule.
    InvalidConfig(String),
    /// The engine has no tray for this system.
    Unsupported,
    /// The system refused, e.g. Linux without a D-Bus session. A desktop that merely lacks a tray is not an error: see
    /// [`TrayEvent::AvailabilityChanged`].
    Unavailable(String),
    /// The tray has stopped: its callback panicked, or it sent [`TrayEvent::Stopped`].
    Closed,
}

impl fmt::Display for TrayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(problem) => f.write_str(problem),
            Self::Unsupported => f.write_str("the system tray is not supported on this system"),
            Self::Unavailable(reason) => write!(f, "the system tray is unavailable: {reason}"),
            Self::Closed => f.write_str("the tray icon has stopped"),
        }
    }
}

impl std::error::Error for TrayError {}

/// **Experimental.** An icon in the system tray. See the [module documentation](self).
///
/// Dropping it removes the icon and waits for its thread, for at most one second: a menu that is open on Windows keeps the icon until
/// it closes. The `set_*` methods return at once and the thread applies the change; when several changes come close together, only
/// the last one is shown.
pub struct Tray {
    shared: Arc<Shared>,
}

impl Tray {
    /// Shows an icon and calls `on_event` for each [`TrayEvent`].
    ///
    /// `on_event` runs on the thread of the tray, one event at a time. Return from it quickly: send the event into a channel and
    /// leave the work to another thread. It may call the methods of this tray and drop it. If it panics, the icon is removed and the
    /// rest of the process goes on; in an application built with `panic = "abort"` the whole process ends.
    ///
    /// # Errors
    ///
    /// [`TrayError::InvalidConfig`] on every system if the config breaks a rule, [`TrayError::Unsupported`] or
    /// [`TrayError::Unavailable`] if there can be no icon. On Windows an icon created before Explorer runs appears once it does.
    pub fn new(
        config: TrayConfig,
        on_event: impl FnMut(TrayEvent) + Send + 'static,
    ) -> Result<Self, TrayError> {
        if cfg!(not(any(windows, target_os = "linux"))) {
            config.check()?;
            return Err(TrayError::Unsupported);
        }
        Self::with_backend(config, on_event, SystemBackend::create)
    }

    fn with_backend<B: Backend + 'static>(
        config: TrayConfig,
        on_event: impl FnMut(TrayEvent) + Send + 'static,
        create: impl Fn(&Desired, Sink) -> Result<B, TrayError> + Send + 'static,
    ) -> Result<Self, TrayError> {
        config.check()?;
        let desired = Desired {
            id: config.id,
            icon: config.icon,
            tooltip: rules::without_nul(config.tooltip),
            menu: config.menu,
        };
        worker::spawn(desired, on_event, create).map(|shared| Self { shared })
    }

    /// Changes the tooltip. Plain text; Windows shows at most 127 UTF-16 units of it.
    ///
    /// # Errors
    ///
    /// [`TrayError::Closed`] if the tray has stopped.
    pub fn set_tooltip(&self, text: impl Into<String>) -> Result<(), TrayError> {
        let text = rules::without_nul(text.into());
        self.shared.update(|desired, changes| {
            desired.tooltip = text;
            changes.tooltip = true;
        })
    }

    /// Changes the icon, by the rules of [`TrayConfig::icon`].
    ///
    /// # Errors
    ///
    /// [`TrayError::InvalidConfig`] if the icon breaks a rule, [`TrayError::Closed`] if the tray has stopped.
    pub fn set_icon(&self, icon: DecodedImage) -> Result<(), TrayError> {
        check_icon(&icon)?;
        self.shared.update(|desired, changes| {
            desired.icon = icon;
            changes.icon = true;
        })
    }

    /// Replaces the menu. On Windows a menu that is open stays as it is until it closes.
    ///
    /// # Errors
    ///
    /// [`TrayError::InvalidConfig`] if the menu breaks a rule, [`TrayError::Closed`] if the tray has stopped.
    pub fn set_menu(&self, menu: TrayMenu) -> Result<(), TrayError> {
        menu.check()?;
        self.shared.update(|desired, changes| {
            desired.menu = menu;
            changes.menu = true;
        })
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.shared.close();
    }
}
