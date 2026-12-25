//! Test của `window_frame` bằng cửa sổ giả ghi lại lời gọi.

use std::cell::{Cell, RefCell};

use super::*;

/// Cửa sổ giả: ghi lại lời gọi, trạng thái do test đặt.
pub(crate) struct FakeWindow {
    pub(crate) calls: RefCell<Vec<String>>,
    pub(crate) maximized: Cell<bool>,
    pub(crate) minimized: Cell<bool>,
    /// Hệ thống từ chối kéo (`drag_window` trả `Err`).
    pub(crate) refuses_drag: Cell<bool>,
    /// Số lần đọc `is_maximized`.
    pub(crate) reads: Cell<u32>,
    /// Cỡ mà hệ thống báo.
    pub(crate) size: Cell<PhysicalSize<u32>>,
}

impl Default for FakeWindow {
    fn default() -> Self {
        Self {
            calls: RefCell::default(),
            maximized: Cell::default(),
            minimized: Cell::default(),
            refuses_drag: Cell::default(),
            reads: Cell::default(),
            size: Cell::new(PhysicalSize::new(100, 100)),
        }
    }
}

impl FakeWindow {
    fn log(&self, call: impl Into<String>) {
        self.calls.borrow_mut().push(call.into());
    }

    pub(crate) fn take(&self) -> Vec<String> {
        self.calls.take()
    }

    /// Thu nhỏ như Windows: winit đặt cờ phóng to về `false`, hệ thống báo cỡ `size`.
    pub(crate) fn iconify(&self, size: (u32, u32)) {
        self.minimized.set(true);
        self.maximized.set(false);
        self.size.set(size.into());
    }

    /// Mở lại từ thanh tác vụ.
    pub(crate) fn reopen(&self, maximized: bool) {
        self.minimized.set(false);
        self.maximized.set(maximized);
        self.size.set(PhysicalSize::new(100, 100));
    }
}

impl FrameWindow for FakeWindow {
    fn drag(&self) -> bool {
        self.log("drag");
        !self.refuses_drag.get()
    }

    fn drag_resize(&self, direction: ResizeDirection) {
        self.log(format!("resize {direction:?}"));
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

    fn inner_size(&self) -> PhysicalSize<u32> {
        self.size.get()
    }

    fn leave_modal(&self) {
        self.log("leave modal");
    }

    fn show_menu(&self, position: Point) {
        self.log(format!("menu {} {}", position.x, position.y));
    }
}

const LEFT: PointerButton = PointerButton::Primary;
const DOWN: ButtonState = ButtonState::Pressed;
const UP: ButtonState = ButtonState::Released;
const SIZE: Size = Size::new(200.0, 100.0);
const MIDDLE: Point = Point::new(100.0, 50.0);

/// Cỡ mà Windows báo cho cửa sổ `Custom` đang thu nhỏ (đo trên Windows 11; cửa sổ có khung hệ thống thì là 0 x 0).
pub(crate) const ICONIC: (u32, u32) = (160, 28);

/// Khung tự vẽ như trên Windows, ở mọi hệ điều hành chạy test.
pub(crate) fn windows_custom() -> FrameState {
    FrameState {
        minimized_has_area: true,
        ..custom()
    }
}

/// Cửa sổ vừa đổi cỡ, hệ thống báo cỡ hiện tại của `window`.
fn resize(state: &mut FrameState, window: &FakeWindow) -> Option<PlatformEvent> {
    state.resized(window, window.size.get()).1
}

/// Nhấn/nhả ở giữa cửa sổ; trả `true` nếu giao cho ứng dụng.
fn click(
    state: &mut FrameState,
    window: &FakeWindow,
    button: PointerButton,
    change: ButtonState,
) -> bool {
    state.button(window, button, change, MIDDLE, || SIZE).1
}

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
    click(&mut state, &window, LEFT, DOWN);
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
    click(&mut state, &window, PointerButton::Secondary, DOWN);
    assert!(!state.run(&window, WindowCommand::Drag), "chỉ giữ nút phải");
    assert!(window.take().is_empty());

    assert!(click(&mut state, &window, LEFT, DOWN));
    assert!(state.run(&window, WindowCommand::Drag));
    assert!(
        !state.run(&window, WindowCommand::Drag),
        "đã kéo: nút coi như đã nhả"
    );
    assert_eq!(window.take(), ["drag"]);
    assert!(!click(&mut state, &window, LEFT, UP), "nuốt lần nhả thật");
    assert!(click(&mut state, &window, LEFT, UP), "chỉ nuốt MỘT lần");
}

#[test]
fn a_refused_drag_keeps_the_press() {
    let window = FakeWindow::default();
    window.refuses_drag.set(true);
    let mut state = FrameState::default();
    click(&mut state, &window, LEFT, DOWN);
    assert!(!state.run(&window, WindowCommand::Drag));
    assert!(click(&mut state, &window, LEFT, UP), "không nuốt lần nhả");
}

#[test]
fn opening_the_menu_on_a_press_does_not_lose_the_band() {
    let window = FakeWindow::default();
    let mut state = custom();
    state.pointer_moved(MIDDLE, || SIZE);
    // Menu hệ thống nuốt lần nhả của lần nhấn đã mở nó.
    click(&mut state, &window, PointerButton::Secondary, DOWN);
    state.run(&window, WindowCommand::show_menu(MIDDLE));
    state.pointer_moved(TOP, || SIZE);
    assert!(state.is_on_edge());
}

#[test]
fn a_new_press_clears_a_release_that_never_came() {
    let window = FakeWindow::default();
    let mut state = FrameState::default();
    click(&mut state, &window, LEFT, DOWN);
    assert!(state.run(&window, WindowCommand::Drag));
    // X11/Wayland: trình quản lý cửa sổ giữ chuột, lần nhả không tới.
    assert!(click(&mut state, &window, LEFT, DOWN));
    assert!(click(&mut state, &window, LEFT, UP));
}

#[test]
fn losing_focus_ends_the_held_button() {
    let window = FakeWindow::default();
    let mut state = FrameState::default();
    click(&mut state, &window, LEFT, DOWN);
    state.focused(false);
    assert!(!state.run(&window, WindowCommand::Drag));
    assert!(window.take().is_empty());
    assert!(
        click(&mut state, &window, LEFT, UP),
        "app đã thấy lần nhấn: vẫn giao lần nhả"
    );
}

#[test]
fn only_the_origin_move_right_after_a_drag_is_an_echo() {
    let window = FakeWindow::default();
    let mut state = FrameState::default();
    let origin = PhysicalPosition::new(0.0, 0.0);
    assert!(!state.is_drag_echo(origin), "chưa kéo");
    click(&mut state, &window, LEFT, DOWN);
    state.run(&window, WindowCommand::Drag);
    assert!(state.is_drag_echo(origin));
    assert!(!state.is_drag_echo(PhysicalPosition::new(0.0, 5.0)));
    click(&mut state, &window, LEFT, UP);
    assert!(!state.is_drag_echo(origin), "đã thả");
}

#[test]
fn maximized_is_reported_only_when_it_changes() {
    let window = FakeWindow::default();
    let mut state = FrameState::default();
    let changed = |maximized| Some(PlatformEvent::MaximizedChanged(maximized));
    assert_eq!(resize(&mut state, &window), None, "mở ra coi như false");
    window.maximized.set(true);
    assert_eq!(resize(&mut state, &window), changed(true));
    assert_eq!(resize(&mut state, &window), None);
    window.maximized.set(false);
    assert_eq!(resize(&mut state, &window), changed(false));
}

#[test]
fn minimizing_a_maximized_window_reports_nothing() {
    for (mut state, iconic) in [
        (FrameState::default(), (0, 0)),
        (windows_custom(), (0, 0)),
        (windows_custom(), ICONIC),
    ] {
        let window = FakeWindow::default();
        window.maximized.set(true);
        resize(&mut state, &window);
        window.reads.set(0);
        window.iconify(iconic);
        assert_eq!(resize(&mut state, &window), None, "{iconic:?}");
        assert_eq!(state.before_redraw(&window), None, "{iconic:?}");
        assert_eq!(window.reads.get(), 0, "không đọc khi thu nhỏ");
        window.reopen(true);
        assert_eq!(resize(&mut state, &window), None, "mở lại: vẫn phóng to");
    }
}

#[test]
fn minimizing_between_the_resize_and_the_frame_reports_nothing() {
    let window = FakeWindow::default();
    let mut state = windows_custom();
    window.maximized.set(true);
    resize(&mut state, &window);
    window.iconify(ICONIC);
    assert_eq!(state.before_redraw(&window), None);
}

#[test]
fn a_minimized_custom_window_on_windows_has_no_size() {
    let window = FakeWindow::default();
    let state = windows_custom();
    assert_eq!(state.physical_size(&window), PhysicalSize::new(100, 100));
    window.iconify(ICONIC);
    assert_eq!(state.physical_size(&window), PhysicalSize::new(0, 0));
    window.reopen(false);
    assert_eq!(state.physical_size(&window), PhysicalSize::new(100, 100));
}

#[test]
fn only_the_custom_frame_on_windows_asks_whether_it_is_minimized() {
    let asks = |frame| FrameState::new(frame, true).minimized_has_area;
    assert!(!asks(WindowFrame::System));
    // Trên X11 mỗi lần hỏi là một lượt hỏi máy chủ.
    assert_eq!(asks(WindowFrame::Custom), cfg!(target_os = "windows"));
}

#[test]
fn a_late_maximized_state_is_read_once_at_the_next_frame() {
    let window = FakeWindow::default();
    let mut state = FrameState::default();
    assert_eq!(resize(&mut state, &window), None);
    window.maximized.set(true);
    assert_eq!(
        state.before_redraw(&window),
        Some(PlatformEvent::MaximizedChanged(true))
    );
    window.reads.set(0);
    assert_eq!(state.before_redraw(&window), None);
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

// --- Dải đổi cỡ ở mép ---

use ResizeDirection::{East, North, NorthEast, NorthWest, South, SouthEast, SouthWest, West};

#[test]
fn resize_edge_covers_eight_directions_and_leaves_the_middle() {
    for (x, y, edge) in [
        (100.0, 0.0, Some(North)),
        (100.0, 3.9, Some(North)),
        (100.0, 4.0, None),
        (100.0, 100.0, Some(South)),
        (100.0, 96.0, Some(South)),
        (100.0, 95.9, None),
        (0.0, 50.0, Some(West)),
        (3.9, 50.0, Some(West)),
        (4.0, 50.0, None),
        (199.0, 50.0, Some(East)),
        (196.0, 50.0, Some(East)),
        (195.9, 50.0, None),
        // Góc dài 12 dp dọc theo dải, không phải ô vuông 12 dp.
        (11.9, 1.0, Some(NorthWest)),
        (1.0, 11.9, Some(NorthWest)),
        (12.0, 1.0, Some(North)),
        (1.0, 12.0, Some(West)),
        (11.0, 11.0, None),
        (188.0, 1.0, Some(NorthEast)),
        (199.0, 11.0, Some(NorthEast)),
        (1.0, 88.0, Some(SouthWest)),
        (188.0, 99.0, Some(SouthEast)),
    ] {
        assert_eq!(resize_edge(Point::new(x, y), SIZE), edge, "({x}, {y})");
    }
}

#[test]
fn both_ends_get_the_same_band_at_fractional_scales() {
    for scale in [1.0_f32, 1.25, 1.5, 2.0] {
        let pixels = 200_u16;
        let size = Size::new(f32::from(pixels) / scale, 400.0);
        let count = |edge| {
            (0..pixels)
                .filter(|x| {
                    let at = Point::new(f32::from(*x) / scale, 200.0);
                    resize_edge(at, size) == Some(edge)
                })
                .count()
        };
        assert_eq!(count(West), (EDGE_BAND * scale) as usize, "{scale}");
        // Lệch tối đa một pixel vì làm tròn `f32`.
        assert!(count(West).abs_diff(count(East)) <= 1, "{scale}");
    }
}

#[test]
fn a_window_thinner_than_two_bands_picks_the_nearer_side() {
    let size = Size::new(6.0, 400.0);
    assert_eq!(resize_edge(Point::new(1.0, 200.0), size), Some(West));
    assert_eq!(resize_edge(Point::new(5.0, 200.0), size), Some(East));
}

#[test]
fn points_outside_or_not_finite_have_no_edge() {
    for (x, y) in [
        (-1.0, 50.0),
        (201.0, 50.0),
        (1.0, -0.5),
        (f32::NAN, 1.0),
        (1.0, f32::NAN),
        (f32::INFINITY, 1.0),
    ] {
        assert_eq!(resize_edge(Point::new(x, y), SIZE), None, "({x}, {y})");
    }
    assert_eq!(
        resize_edge(Point::new(1.0, 1.0), Size::new(f32::NAN, 100.0)),
        None
    );
}

const TOP: Point = Point::new(100.0, 1.0);

/// Khung tự vẽ có dải mép trên mọi hệ điều hành chạy test.
fn custom() -> FrameState {
    FrameState {
        edges: true,
        ..FrameState::default()
    }
}

fn moved(at: Point) -> Option<PlatformEvent> {
    Some(PlatformEvent::PointerMoved { position: at })
}

#[test]
fn entering_and_leaving_the_band_swaps_the_cursor_and_the_hover() {
    let mut state = custom();
    let go = |state: &mut FrameState, at| state.pointer_moved(at, || SIZE);
    let middle = go(&mut state, MIDDLE);
    assert_eq!((middle.cursor, middle.event), (None, moved(MIDDLE)));
    assert_eq!(state.app_cursor(CursorIcon::Text), Some(WinitCursor::Text));

    let enter = go(&mut state, TOP);
    assert_eq!(enter.cursor, Some(WinitCursor::NResize));
    assert_eq!(enter.event, Some(PlatformEvent::PointerLeft));
    assert_eq!(go(&mut state, TOP), Reaction::default(), "không lặp lại");
    let corner = go(&mut state, Point::new(1.0, 1.0));
    assert_eq!(
        (corner.cursor, corner.event),
        (Some(WinitCursor::NwResize), None)
    );
    assert_eq!(
        state.app_cursor(CursorIcon::Pointer),
        None,
        "trong dải: chỉ ghi nhớ"
    );

    let back = go(&mut state, MIDDLE);
    assert_eq!(back.cursor, Some(WinitCursor::Pointer), "hình app xin cuối");
    assert_eq!(back.event, moved(MIDDLE));
}

#[test]
fn the_app_gets_one_pointer_left() {
    let mut state = custom();
    state.pointer_moved(MIDDLE, || SIZE);
    state.pointer_moved(TOP, || SIZE);
    let left = state.pointer_left();
    assert_eq!(left.event, None, "đã gửi lúc vào dải");
    assert_eq!(left.cursor, Some(WinitCursor::Default));
    // Vào lại từ ngoài, thẳng vào dải: ứng dụng không thấy gì.
    assert_eq!(state.pointer_moved(TOP, || SIZE).event, None);
    state.pointer_moved(MIDDLE, || SIZE);
    assert_eq!(state.pointer_left().event, Some(PlatformEvent::PointerLeft));
}

#[test]
fn pressing_in_the_band_resizes_and_hides_the_press_from_the_app() {
    let window = FakeWindow::default();
    let mut state = custom();
    state.pointer_moved(TOP, || SIZE);
    assert!(state.is_on_edge());
    let mut at_top = |button, change| state.button(&window, button, change, TOP, || SIZE).1;
    assert!(!at_top(LEFT, DOWN));
    assert_eq!(window.take(), ["resize North"]);
    assert!(!at_top(LEFT, UP));
    for button in [PointerButton::Secondary, PointerButton::Middle] {
        assert!(!at_top(button, DOWN), "{button:?}");
        assert!(!at_top(button, UP), "{button:?}");
    }
    assert!(window.take().is_empty(), "chỉ nút trái đổi cỡ");
    assert!(
        !state.run(&window, WindowCommand::Drag),
        "app chưa thấy nhấn"
    );
}

#[test]
fn a_press_that_started_inside_keeps_the_band_away() {
    let window = FakeWindow::default();
    let mut state = custom();
    state.pointer_moved(MIDDLE, || SIZE);
    assert!(click(&mut state, &window, LEFT, DOWN));
    let over = state.pointer_moved(TOP, || SIZE);
    assert_eq!((over.cursor, over.event), (None, moved(TOP)));
    assert!(state.button(&window, LEFT, UP, TOP, || SIZE).1);
    // Nhấn lại ngay tại chỗ, không di chuột: đã là dải mép.
    let (reaction, deliver) = state.button(&window, LEFT, DOWN, TOP, || SIZE);
    assert!(!deliver);
    assert_eq!(reaction.event, Some(PlatformEvent::PointerLeft));
    assert_eq!(window.take(), ["resize North"]);
}

#[test]
fn a_maximized_window_and_a_system_frame_have_no_band() {
    let window = FakeWindow::default();
    window.maximized.set(true);
    let mut state = custom();
    state.pointer_moved(TOP, || SIZE);
    resize(&mut state, &window);
    // Phóng to bằng bàn phím khi con trỏ đứng yên trong dải: lần nhấn tới ứng dụng, sau một lần `PointerMoved`.
    let (reaction, deliver) = state.button(&window, LEFT, DOWN, TOP, || SIZE);
    assert!(deliver);
    assert_eq!(reaction.event, moved(TOP));
    assert!(window.take().is_empty());

    let mut system = FrameState::new(WindowFrame::System, true);
    let reaction = system.pointer_moved(TOP, || panic!("khung hệ thống không cần cỡ cửa sổ"));
    assert_eq!((reaction.cursor, reaction.event), (None, moved(TOP)));
    assert_eq!(
        FrameState::new(WindowFrame::Custom, true).edges,
        !cfg!(target_os = "macos")
    );
}

#[test]
fn a_fixed_custom_window_gives_its_edges_to_the_app() {
    let window = FakeWindow::default();
    let mut state = FrameState::new(WindowFrame::Custom, false);
    let reaction = state.pointer_moved(TOP, || SIZE);
    assert_eq!((reaction.cursor, reaction.event), (None, moved(TOP)));
    for change in [DOWN, UP] {
        assert!(state.button(&window, LEFT, change, TOP, || SIZE).1);
    }
    assert!(window.take().is_empty(), "không bắt đầu đổi cỡ");
}

#[test]
fn a_fixed_window_cannot_be_maximized_by_a_command() {
    for frame in [WindowFrame::System, WindowFrame::Custom] {
        let window = FakeWindow::default();
        let mut state = FrameState::new(frame, false);
        state.run(&window, WindowCommand::Maximize);
        state.run(&window, WindowCommand::ToggleMaximize);
        assert!(window.take().is_empty(), "{frame:?}");
        // Trình quản lý cửa sổ có thể đã phóng to: vẫn trở về được.
        for command in [WindowCommand::ToggleMaximize, WindowCommand::Restore] {
            window.maximized.set(true);
            state.run(&window, command);
            assert_eq!(window.take(), ["maximized false"], "{frame:?} {command:?}");
        }
    }
}

#[test]
fn a_press_before_any_move_is_not_taken_for_the_top_left_corner() {
    let window = FakeWindow::default();
    let mut state = custom();
    let (reaction, deliver) = state.button(&window, LEFT, DOWN, Point::default(), || SIZE);
    assert!(deliver);
    assert_eq!(reaction, Reaction::default());
    assert!(window.take().is_empty());
}

#[test]
fn the_app_never_sees_a_release_without_its_press() {
    let window = FakeWindow::default();
    let mut state = custom();
    let mut seen_down: Vec<PointerButton> = Vec::new();
    let mut os_down: Vec<PointerButton> = Vec::new();
    let mut at = MIDDLE;
    let mut has_pointer = false;
    let (mut presses, mut resizes, mut drags) = (0, 0, 0);
    let mut random = 0x2026_1222_u32;
    let mut next = |n: u32| {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (random >> 16) % n
    };
    let mut apply = |event: Option<PlatformEvent>| match event {
        Some(PlatformEvent::PointerLeft) => {
            assert!(has_pointer, "hai lần PointerLeft liền nhau");
            has_pointer = false;
        }
        Some(PlatformEvent::PointerMoved { .. }) => has_pointer = true,
        Some(other) => panic!("{other:?}"),
        None => {}
    };
    for step in 0..20_000 {
        match next(8) {
            0..=3 => {
                at = [MIDDLE, TOP, Point::new(1.0, 50.0), Point::new(60.0, 40.0)][next(4) as usize];
                apply(state.pointer_moved(at, || SIZE).event);
            }
            4..=5 => {
                let button = [LEFT, PointerButton::Secondary][next(2) as usize];
                let down = !os_down.contains(&button);
                let change = if down { DOWN } else { UP };
                if down {
                    os_down.push(button);
                } else {
                    os_down.retain(|b| *b != button);
                }
                let (reaction, deliver) = state.button(&window, button, change, at, || SIZE);
                apply(reaction.event);
                if deliver && down {
                    assert!(!seen_down.contains(&button), "bước {step}: nhấn hai lần");
                    seen_down.push(button);
                    presses += 1;
                } else if deliver {
                    assert!(
                        seen_down.contains(&button),
                        "bước {step}: nhả mà không có nhấn"
                    );
                    seen_down.retain(|b| *b != button);
                } else if !down {
                    assert!(!seen_down.contains(&button), "bước {step}: kẹt nút");
                }
            }
            6 => {
                if state.run(&window, WindowCommand::Drag) {
                    assert!(seen_down.contains(&LEFT), "bước {step}");
                    // Lần nhả tổng hợp.
                    seen_down.retain(|b| *b != LEFT);
                    drags += 1;
                }
            }
            _ => {
                if !state.is_on_edge() && !state.app_has_pointer {
                    continue;
                }
                apply(state.pointer_left().event);
            }
        }
        resizes += window
            .take()
            .iter()
            .filter(|c| c.starts_with("resize"))
            .count();
    }
    assert!(
        presses > 500 && resizes > 200 && drags > 200,
        "{presses} {resizes} {drags}"
    );
}
