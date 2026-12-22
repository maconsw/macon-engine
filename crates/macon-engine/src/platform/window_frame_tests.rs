//! Test của `window_frame` bằng cửa sổ giả ghi lại lời gọi.

use std::cell::{Cell, RefCell};

use super::*;

/// Cửa sổ giả: ghi lại lời gọi, trạng thái do test đặt.
#[derive(Default)]
pub(crate) struct FakeWindow {
    pub(crate) calls: RefCell<Vec<String>>,
    pub(crate) maximized: Cell<bool>,
    pub(crate) minimized: Cell<bool>,
    /// Hệ thống từ chối kéo (`drag_window` trả `Err`).
    pub(crate) refuses_drag: Cell<bool>,
    /// Số lần đọc `is_maximized`.
    pub(crate) reads: Cell<u32>,
}

impl FakeWindow {
    fn log(&self, call: impl Into<String>) {
        self.calls.borrow_mut().push(call.into());
    }

    pub(crate) fn take(&self) -> Vec<String> {
        self.calls.take()
    }
}

impl FrameWindow for FakeWindow {
    fn drag(&self) -> bool {
        self.log("drag");
        !self.refuses_drag.get()
    }

    fn minimize(&self) {
        self.log("minimize");
    }

    fn set_maximized(&self, maximized: bool) {
        self.log(format!("maximized {maximized}"));
        self.maximized.set(maximized);
    }

    fn is_maximized(&self) -> bool {
        self.reads.set(self.reads.get() + 1);
        self.maximized.get()
    }

    fn is_minimized(&self) -> bool {
        self.minimized.get()
    }

    fn show_menu(&self, position: Point) {
        self.log(format!("menu {} {}", position.x, position.y));
    }
}

const LEFT: PointerButton = PointerButton::Primary;
const DOWN: ButtonState = ButtonState::Pressed;
const UP: ButtonState = ButtonState::Released;

#[test]
fn commands_call_the_window_once() {
    let window = FakeWindow::default();
    let mut state = FrameState::default();
    for (command, call) in [
        (WindowCommand::Minimize, "minimize"),
        (WindowCommand::Maximize, "maximized true"),
        (WindowCommand::Restore, "maximized false"),
        (WindowCommand::ToggleMaximize, "maximized true"),
        (WindowCommand::ToggleMaximize, "maximized false"),
        (WindowCommand::show_menu(Point::new(3.0, 4.5)), "menu 3 4.5"),
    ] {
        assert!(!state.run(&window, command), "{command:?} không phải kéo");
        assert_eq!(window.take(), [call], "{command:?}");
    }
}

#[test]
fn a_menu_at_a_non_finite_point_is_ignored() {
    let window = FakeWindow::default();
    let mut state = FrameState::default();
    for (x, y) in [(f32::NAN, 0.0), (0.0, f32::INFINITY)] {
        state.run(&window, WindowCommand::show_menu(Point::new(x, y)));
    }
    assert!(window.take().is_empty());
}

#[test]
fn a_minimized_window_only_accepts_minimize() {
    let window = FakeWindow::default();
    window.minimized.set(true);
    let mut state = FrameState::default();
    state.button(LEFT, DOWN);
    for command in [
        WindowCommand::Drag,
        WindowCommand::Maximize,
        WindowCommand::Restore,
        WindowCommand::ToggleMaximize,
        WindowCommand::show_menu(Point::default()),
        WindowCommand::Minimize,
    ] {
        assert!(!state.run(&window, command));
    }
    assert_eq!(window.take(), ["minimize"]);
}

#[test]
fn drag_needs_the_left_button_and_then_swallows_one_release() {
    let window = FakeWindow::default();
    let mut state = FrameState::default();
    assert!(!state.run(&window, WindowCommand::Drag), "chưa nhấn");
    state.button(PointerButton::Secondary, DOWN);
    assert!(!state.run(&window, WindowCommand::Drag), "chỉ giữ nút phải");
    assert!(window.take().is_empty());

    assert!(state.button(LEFT, DOWN));
    assert!(state.run(&window, WindowCommand::Drag));
    assert!(
        !state.run(&window, WindowCommand::Drag),
        "đã kéo: nút coi như đã nhả"
    );
    assert_eq!(window.take(), ["drag"]);
    assert!(!state.button(LEFT, UP), "nuốt lần nhả thật");
    assert!(state.button(LEFT, UP), "chỉ nuốt MỘT lần");
}

#[test]
fn a_refused_drag_keeps_the_press() {
    let window = FakeWindow::default();
    window.refuses_drag.set(true);
    let mut state = FrameState::default();
    state.button(LEFT, DOWN);
    assert!(!state.run(&window, WindowCommand::Drag));
    assert!(state.button(LEFT, UP), "không nuốt lần nhả");
}

#[test]
fn a_new_press_clears_a_release_that_never_came() {
    let window = FakeWindow::default();
    let mut state = FrameState::default();
    state.button(LEFT, DOWN);
    assert!(state.run(&window, WindowCommand::Drag));
    // X11/Wayland: trình quản lý cửa sổ giữ chuột, lần nhả không tới.
    assert!(state.button(LEFT, DOWN));
    assert!(state.button(LEFT, UP));
}

#[test]
fn losing_focus_ends_the_held_button() {
    let window = FakeWindow::default();
    let mut state = FrameState::default();
    state.button(LEFT, DOWN);
    state.focused(false);
    assert!(!state.run(&window, WindowCommand::Drag));
    assert!(window.take().is_empty());
    assert!(
        state.button(LEFT, UP),
        "app đã thấy lần nhấn: vẫn giao lần nhả"
    );
}

#[test]
fn only_the_origin_move_right_after_a_drag_is_an_echo() {
    let window = FakeWindow::default();
    let mut state = FrameState::default();
    let origin = PhysicalPosition::new(0.0, 0.0);
    assert!(!state.is_drag_echo(origin), "chưa kéo");
    state.button(LEFT, DOWN);
    state.run(&window, WindowCommand::Drag);
    assert!(state.is_drag_echo(origin));
    assert!(!state.is_drag_echo(PhysicalPosition::new(0.0, 5.0)));
    state.button(LEFT, UP);
    assert!(!state.is_drag_echo(origin), "đã thả");
}

#[test]
fn maximized_is_reported_only_when_it_changes() {
    let window = FakeWindow::default();
    let mut state = FrameState::default();
    let changed = |maximized| Some(PlatformEvent::MaximizedChanged(maximized));
    assert_eq!(state.resized(&window, true), None, "mở ra coi như false");
    window.maximized.set(true);
    assert_eq!(state.resized(&window, true), changed(true));
    assert_eq!(state.resized(&window, true), None);
    window.maximized.set(false);
    assert_eq!(state.resized(&window, true), changed(false));
}

#[test]
fn minimizing_a_maximized_window_reports_nothing() {
    let window = FakeWindow::default();
    let mut state = FrameState::default();
    window.maximized.set(true);
    state.resized(&window, true);
    window.reads.set(0);
    // winit đặt cờ phóng to về `false` khi thu nhỏ.
    window.maximized.set(false);
    assert_eq!(state.resized(&window, false), None);
    assert_eq!(state.before_redraw(&window, false), None);
    assert_eq!(window.reads.get(), 0, "không đọc khi thu nhỏ");
    window.maximized.set(true);
    assert_eq!(state.resized(&window, true), None, "mở lại: vẫn phóng to");
}

#[test]
fn a_late_maximized_state_is_read_once_at_the_next_frame() {
    let window = FakeWindow::default();
    let mut state = FrameState::default();
    assert_eq!(state.resized(&window, true), None);
    window.maximized.set(true);
    assert_eq!(
        state.before_redraw(&window, true),
        Some(PlatformEvent::MaximizedChanged(true))
    );
    window.reads.set(0);
    assert_eq!(state.before_redraw(&window, true), None);
    assert_eq!(window.reads.get(), 0, "không hỏi hệ thống ở mọi khung");
}

#[test]
fn only_the_custom_frame_changes_the_window_attributes() {
    let base = || Window::default_attributes().with_title("t");
    let system = frame_attributes(base(), WindowFrame::System);
    assert!(system.decorations);
    let custom = frame_attributes(base(), WindowFrame::Custom);
    assert_eq!(custom.title, "t");
    // macOS giữ khung gốc để còn ba nút.
    assert_eq!(custom.decorations, cfg!(target_os = "macos"));
}
