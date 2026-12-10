//! Cửa sổ và vòng lặp sự kiện. Event-driven: chỉ vẽ khi có `RedrawRequested`.

use std::sync::Arc;

use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::{Ime, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

use crate::display_list::DisplayList;
use crate::error::Error;
use crate::geometry::{Color, Point, Size};
use crate::input::{
    self, ButtonState, CursorIcon, Key, Modifiers, PointerButton, ScrollDelta, TextDedup,
};
use crate::render::Renderer;
use crate::text::{TextStyle, TextSystem};

/// Cấu hình cửa sổ.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowConfig {
    /// Tiêu đề cửa sổ.
    pub title: String,
    /// Kích thước vùng client ban đầu (dp).
    pub size: Size,
}

/// Sự kiện nền tảng, theo kiểu của Macon.
#[derive(Debug, Clone, PartialEq)]
pub enum PlatformEvent {
    /// Người dùng yêu cầu đóng cửa sổ.
    CloseRequested,
    /// Kích thước (dp) hoặc hệ số DPI đổi.
    Resized {
        /// Kích thước vùng client mới (dp).
        size: Size,
        /// Số pixel vật lý trên một dp.
        scale_factor: f32,
    },
    /// Cần vẽ khung mới.
    RedrawRequested,
    /// Con trỏ chuột di chuyển trong cửa sổ.
    PointerMoved {
        /// Vị trí (dp).
        position: Point,
    },
    /// Con trỏ chuột rời cửa sổ.
    PointerLeft,
    /// Nhấn hoặc nhả nút chuột.
    PointerButton {
        /// Nút.
        button: PointerButton,
        /// Nhấn hay nhả.
        state: ButtonState,
        /// Vị trí con trỏ lúc đó (dp); gốc (0, 0) nếu chưa nhận `PointerMoved` nào.
        position: Point,
    },
    /// Cuộn (con lăn, touchpad).
    Scroll {
        /// Độ cuộn.
        delta: ScrollDelta,
        /// Vị trí con trỏ lúc đó (dp).
        position: Point,
    },
    /// Nhấn hoặc nhả phím.
    Key {
        /// Phím logic.
        key: Key,
        /// Nhấn hay nhả.
        state: ButtonState,
        /// Sự kiện do giữ phím lặp lại.
        repeat: bool,
        /// Phím bổ trợ đang giữ.
        modifiers: Modifiers,
    },
    /// Văn bản được gõ (từ phím sinh ký tự hoặc IME commit). Chưa có preedit/Telex gạch chân.
    TextInput(String),
    /// Phím bổ trợ đổi.
    ModifiersChanged(Modifiers),
    /// Cửa sổ nhận hoặc mất focus.
    FocusChanged(bool),
}

/// Ứng dụng nhận sự kiện nền tảng.
pub trait App {
    /// Xử lý một sự kiện; dùng `ctx` để yêu cầu vẽ, xoá màu hoặc thoát.
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context);
}

/// Các lệnh ứng dụng ghi lại trong `App::event`.
#[derive(Debug, Default)]
struct Commands {
    redraw: bool,
    exit: bool,
    clear: Option<Color>,
    list: Option<DisplayList>,
    cursor: Option<CursorIcon>,
}

/// Công cụ ứng dụng dùng trong `App::event`. Các lệnh có hiệu lực sau khi `event` trả về.
pub struct Context<'a> {
    text: &'a mut TextSystem,
    commands: Commands,
}

impl Context<'_> {
    /// Yêu cầu một khung `RedrawRequested` nữa.
    pub fn request_redraw(&mut self) {
        self.commands.redraw = true;
    }

    /// Thoát vòng lặp.
    pub fn exit(&mut self) {
        self.commands.exit = true;
    }

    /// Đặt display list cho khung hiện tại (vẽ trên màu xoá, mặc định đen); chỉ có tác dụng trong
    /// `RedrawRequested`.
    pub fn draw(&mut self, list: DisplayList) {
        self.commands.list = Some(list);
    }

    /// Xoá khung hiện tại bằng `color` rồi present; chỉ có tác dụng khi gọi trong `RedrawRequested`.
    pub fn clear(&mut self, color: Color) {
        self.commands.clear = Some(color);
    }

    /// Đặt hình con trỏ chuột.
    pub fn set_cursor(&mut self, icon: CursorIcon) {
        self.commands.cursor = Some(icon);
    }

    /// Kích thước (dp) của `text` khi dàn theo `style`.
    pub fn measure_text(&mut self, text: &str, style: &TextStyle) -> Size {
        self.text.measure(text, style)
    }
}

/// Đổi kích thước vật lý sang dp.
fn physical_to_logical(physical: PhysicalSize<u32>, scale_factor: f64) -> Size {
    Size::new(
        (f64::from(physical.width) / scale_factor) as f32,
        (f64::from(physical.height) / scale_factor) as f32,
    )
}

/// Mở cửa sổ và chạy vòng lặp tới khi `App` gọi `exit` hoặc cửa sổ đóng.
pub fn run(config: WindowConfig, app: impl App) -> Result<(), Error> {
    let event_loop = EventLoop::new().map_err(|e| Error::EventLoop(e.to_string()))?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let text = TextSystem::new()?;
    let mut runner = Runner {
        config,
        app,
        text,
        pointer: Point::default(),
        modifiers: Modifiers::default(),
        text_dedup: TextDedup::default(),
        state: None,
        error: None,
    };
    event_loop
        .run_app(&mut runner)
        .map_err(|e| Error::EventLoop(e.to_string()))?;
    runner.error.map_or(Ok(()), Err)
}

struct Gfx {
    window: Arc<Window>,
    renderer: Renderer,
}

struct Runner<A: App> {
    config: WindowConfig,
    app: A,
    text: TextSystem,
    pointer: Point,
    modifiers: Modifiers,
    text_dedup: TextDedup,
    state: Option<Gfx>,
    error: Option<Error>,
}

impl<A: App> Runner<A> {
    fn create(&self, event_loop: &ActiveEventLoop) -> Result<Gfx, Error> {
        let attributes = Window::default_attributes()
            .with_title(self.config.title.clone())
            .with_inner_size(LogicalSize::new(
                f64::from(self.config.size.width),
                f64::from(self.config.size.height),
            ));
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .map_err(|e| Error::Window(e.to_string()))?,
        );
        window.set_ime_allowed(true);
        let renderer = Renderer::new(window.clone())?;
        Ok(Gfx { window, renderer })
    }

    fn dispatch(&mut self, event_loop: &ActiveEventLoop, event: PlatformEvent) {
        let mut ctx = Context {
            text: &mut self.text,
            commands: Commands::default(),
        };
        self.app.event(event, &mut ctx);
        let commands = ctx.commands;
        let Some(gfx) = self.state.as_mut() else {
            return;
        };
        if let Some(icon) = commands.cursor {
            gfx.window.set_cursor(input::map_cursor(icon));
        }
        let mut redraw = commands.redraw;
        if commands.clear.is_some() || commands.list.is_some() {
            let physical = gfx.window.inner_size();
            redraw |= gfx.renderer.render(
                commands.clear.unwrap_or(Color::BLACK),
                &commands.list.unwrap_or_default(),
                &mut self.text,
                gfx.window.scale_factor() as f32,
                (physical.width, physical.height),
            );
        }
        if redraw {
            gfx.window.request_redraw();
        }
        if commands.exit {
            event_loop.exit();
        }
    }
}

impl<A: App> ApplicationHandler for Runner<A> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }
        match self.create(event_loop) {
            Ok(gfx) => {
                let size = physical_to_logical(gfx.window.inner_size(), gfx.window.scale_factor());
                let scale_factor = gfx.window.scale_factor() as f32;
                gfx.window.request_redraw();
                self.state = Some(gfx);
                self.dispatch(event_loop, PlatformEvent::Resized { size, scale_factor });
            }
            Err(e) => {
                self.error = Some(e);
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(gfx) = self.state.as_mut() else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => self.dispatch(event_loop, PlatformEvent::CloseRequested),
            WindowEvent::Resized(physical) => {
                gfx.renderer.resize(physical.width, physical.height);
                let scale = gfx.window.scale_factor();
                let size = physical_to_logical(physical, scale);
                let scale_factor = scale as f32;
                self.dispatch(event_loop, PlatformEvent::Resized { size, scale_factor });
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                let physical = gfx.window.inner_size();
                let size = physical_to_logical(physical, scale_factor);
                self.dispatch(
                    event_loop,
                    PlatformEvent::Resized {
                        size,
                        scale_factor: scale_factor as f32,
                    },
                );
            }
            WindowEvent::RedrawRequested => {
                self.dispatch(event_loop, PlatformEvent::RedrawRequested)
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.pointer = input::physical_to_dp(position, gfx.window.scale_factor());
                let position = self.pointer;
                self.dispatch(event_loop, PlatformEvent::PointerMoved { position });
            }
            WindowEvent::CursorLeft { .. } => self.dispatch(event_loop, PlatformEvent::PointerLeft),
            WindowEvent::MouseInput { state, button, .. } => {
                let event = PlatformEvent::PointerButton {
                    button: input::map_button(button),
                    state: input::map_state(state),
                    position: self.pointer,
                };
                self.dispatch(event_loop, event);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let event = PlatformEvent::Scroll {
                    delta: input::map_scroll(delta, gfx.window.scale_factor()),
                    position: self.pointer,
                };
                self.dispatch(event_loop, event);
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = input::map_modifiers(modifiers.state());
                let modifiers = self.modifiers;
                self.dispatch(event_loop, PlatformEvent::ModifiersChanged(modifiers));
            }
            WindowEvent::Focused(focused) => {
                self.dispatch(event_loop, PlatformEvent::FocusChanged(focused));
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let state = input::map_state(event.state);
                let text = (state == ButtonState::Pressed)
                    .then(|| input::key_text(event.text.as_deref(), self.modifiers))
                    .flatten()
                    .and_then(|text| self.text_dedup.accept_key(text));
                if state == ButtonState::Released {
                    self.text_dedup.key_released();
                }
                let key_event = PlatformEvent::Key {
                    key: input::map_key(&event.logical_key),
                    state,
                    repeat: event.repeat,
                    modifiers: self.modifiers,
                };
                self.dispatch(event_loop, key_event);
                if let Some(text) = text {
                    self.dispatch(event_loop, PlatformEvent::TextInput(text));
                }
            }
            WindowEvent::Ime(Ime::Commit(text)) => {
                if let Some(text) = self.text_dedup.accept_ime(text) {
                    self.dispatch(event_loop, PlatformEvent::TextInput(text));
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn physical_to_logical_divides_by_scale() {
        let size = physical_to_logical(PhysicalSize::new(1500, 750), 1.5);
        assert_eq!(size, Size::new(1000.0, 500.0));
    }

    #[test]
    fn minimized_is_zero_logical() {
        let size = physical_to_logical(PhysicalSize::new(0, 0), 2.0);
        assert_eq!(size, Size::new(0.0, 0.0));
    }

    #[test]
    fn commands_default_to_nothing() {
        let commands = Commands::default();
        assert!(!commands.redraw && !commands.exit);
        assert!(commands.clear.is_none() && commands.list.is_none());
    }
}
