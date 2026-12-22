//! Khung cửa sổ tự vẽ: thuộc tính theo hệ điều hành, áp `WindowCommand`, và trạng thái phóng to. Phần quyết định không
//! chạm cửa sổ thật mà qua `FrameWindow`, nên test được bằng cửa sổ giả.

use winit::dpi::{LogicalPosition, PhysicalPosition};
use winit::window::{Window, WindowAttributes};

use crate::geometry::Point;
use crate::runtime::event::PlatformEvent;
use crate::runtime::input::{ButtonState, PointerButton};
use crate::runtime::window::{WindowCommand, WindowFrame};

/// Các lời gọi cửa sổ mà khung tự vẽ cần.
pub(super) trait FrameWindow {
    /// Bắt đầu kéo cửa sổ; `false` nếu hệ thống từ chối hoặc không hỗ trợ.
    fn drag(&self) -> bool;
    fn minimize(&self);
    fn set_maximized(&self, maximized: bool);
    fn is_maximized(&self) -> bool;
    fn is_minimized(&self) -> bool;
    /// Mở menu hệ thống tại `position` (dp).
    fn show_menu(&self, position: Point);
}

impl FrameWindow for Window {
    fn drag(&self) -> bool {
        self.drag_window().is_ok()
    }

    fn minimize(&self) {
        self.set_minimized(true);
    }

    fn set_maximized(&self, maximized: bool) {
        Window::set_maximized(self, maximized);
    }

    fn is_maximized(&self) -> bool {
        Window::is_maximized(self)
    }

    fn is_minimized(&self) -> bool {
        // Wayland không cho biết (`None`): coi như không thu nhỏ.
        Window::is_minimized(self).unwrap_or(false)
    }

    fn show_menu(&self, position: Point) {
        self.show_window_menu(LogicalPosition::new(
            f64::from(position.x),
            f64::from(position.y),
        ));
    }
}

/// Thuộc tính cửa sổ cho `frame`. macOS giữ thanh tiêu đề gốc (trong suốt, nội dung tràn lên) để còn ba nút, bóng và
/// góc bo; nơi khác tắt khung, riêng Windows xin lại bóng và góc bo. Web: không đổi gì.
pub(super) fn frame_attributes(
    attributes: WindowAttributes,
    frame: WindowFrame,
) -> WindowAttributes {
    match frame {
        WindowFrame::System => attributes,
        WindowFrame::Custom => custom_attributes(attributes),
    }
}

#[cfg(target_os = "windows")]
fn custom_attributes(attributes: WindowAttributes) -> WindowAttributes {
    use winit::platform::windows::{CornerPreference, WindowAttributesExtWindows};
    attributes
        .with_decorations(false)
        .with_undecorated_shadow(true)
        .with_corner_preference(CornerPreference::Round)
}

#[cfg(target_os = "macos")]
fn custom_attributes(attributes: WindowAttributes) -> WindowAttributes {
    use winit::platform::macos::WindowAttributesExtMacOS;
    attributes
        .with_titlebar_transparent(true)
        .with_title_hidden(true)
        .with_fullsize_content_view(true)
}

#[cfg(target_arch = "wasm32")]
fn custom_attributes(attributes: WindowAttributes) -> WindowAttributes {
    attributes
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_arch = "wasm32")))]
fn custom_attributes(attributes: WindowAttributes) -> WindowAttributes {
    attributes.with_decorations(false)
}

/// Trạng thái khung của một cửa sổ.
#[derive(Debug, Default)]
pub(super) struct FrameState {
    /// Giá trị `MaximizedChanged` cuối cùng đã phát; cửa sổ mở ra coi như `false`.
    maximized: bool,
    /// Còn phải đọc lại trạng thái phóng to ở khung kế tiếp (X11 cập nhật trễ).
    recheck: bool,
    /// Nút mà ứng dụng đã thấy nhấn và chưa thấy nhả.
    held: Vec<PointerButton>,
    /// Nút mà lần nhả kế tiếp phải bị nuốt: ứng dụng đã nhận lần nhả tổng hợp.
    swallowed: Vec<PointerButton>,
}

impl FrameState {
    /// Áp `command` lên `window`. Trả `true` nếu đã bắt đầu kéo: người gọi phải phát một lần nhả nút chính cho ứng
    /// dụng, sau các sự kiện đi kèm khác của lần phát này. Lần nhả thật kế tiếp sẽ bị `button` nuốt.
    pub(super) fn run(&mut self, window: &impl FrameWindow, command: WindowCommand) -> bool {
        if command != WindowCommand::Minimize && window.is_minimized() {
            return false;
        }
        match command {
            WindowCommand::Drag => {
                if !self.held.contains(&PointerButton::Primary) || !window.drag() {
                    return false;
                }
                release(&mut self.held, PointerButton::Primary);
                hold(&mut self.swallowed, PointerButton::Primary);
                return true;
            }
            WindowCommand::Minimize => window.minimize(),
            WindowCommand::Maximize => window.set_maximized(true),
            WindowCommand::Restore => window.set_maximized(false),
            WindowCommand::ToggleMaximize => window.set_maximized(!window.is_maximized()),
            WindowCommand::ShowMenu { position } => {
                if position.x.is_finite() && position.y.is_finite() {
                    window.show_menu(position);
                }
            }
        }
        false
    }

    /// Ghi nhận một lần nhấn hoặc nhả từ hệ điều hành. Trả `true` nếu phải giao cho ứng dụng.
    pub(super) fn button(&mut self, button: PointerButton, state: ButtonState) -> bool {
        match state {
            ButtonState::Pressed => {
                // Lần nhấn mới: lần nhả đang chờ nuốt đã không tới (X11, Wayland).
                release(&mut self.swallowed, button);
                hold(&mut self.held, button);
                true
            }
            ButtonState::Released => {
                release(&mut self.held, button);
                !release(&mut self.swallowed, button)
            }
        }
    }

    /// Cửa sổ nhận hoặc mất focus. Mất focus thì lần nhả có thể không tới: coi như không còn nút nào giữ.
    pub(super) fn focused(&mut self, focused: bool) {
        if !focused {
            self.held.clear();
        }
    }

    /// Có phải lần di chuột giả tại (0, 0) mà winit tự gửi trên Windows khi bắt đầu kéo cửa sổ không. Giao nó cho ứng
    /// dụng thì phần tử ở góc trên trái nháy hover.
    pub(super) fn is_drag_echo(&self, position: PhysicalPosition<f64>) -> bool {
        position.x == 0.0 && position.y == 0.0 && self.swallowed.contains(&PointerButton::Primary)
    }

    /// Cửa sổ đổi cỡ: `MaximizedChanged` phải phát ngay trước `Resized`, nếu trạng thái đổi. `has_area` là `false` khi
    /// cỡ vật lý có cạnh 0 (thu nhỏ): khi đó winit báo "không phóng to" dù cửa sổ sẽ mở lại ở cỡ phóng to, nên bỏ qua.
    pub(super) fn resized(
        &mut self,
        window: &impl FrameWindow,
        has_area: bool,
    ) -> Option<PlatformEvent> {
        self.recheck = has_area;
        self.read_maximized(window, has_area)
    }

    /// Trước một khung: đọc lại trạng thái phóng to đúng MỘT lần sau mỗi lần đổi cỡ (trên X11 mỗi lần đọc là một lượt
    /// hỏi máy chủ).
    pub(super) fn before_redraw(
        &mut self,
        window: &impl FrameWindow,
        has_area: bool,
    ) -> Option<PlatformEvent> {
        if !std::mem::take(&mut self.recheck) {
            return None;
        }
        self.read_maximized(window, has_area)
    }

    fn read_maximized(
        &mut self,
        window: &impl FrameWindow,
        has_area: bool,
    ) -> Option<PlatformEvent> {
        if !has_area {
            return None;
        }
        let maximized = window.is_maximized();
        (std::mem::replace(&mut self.maximized, maximized) != maximized)
            .then_some(PlatformEvent::MaximizedChanged(maximized))
    }
}

/// Thêm `button` nếu chưa có.
fn hold(buttons: &mut Vec<PointerButton>, button: PointerButton) {
    if !buttons.contains(&button) {
        buttons.push(button);
    }
}

/// Bỏ `button`; `true` nếu trước đó có.
fn release(buttons: &mut Vec<PointerButton>, button: PointerButton) -> bool {
    let before = buttons.len();
    buttons.retain(|held| *held != button);
    buttons.len() != before
}

#[cfg(test)]
#[path = "window_frame_tests.rs"]
pub(super) mod tests;
