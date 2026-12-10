//! Cửa sổ và vòng lặp sự kiện. Event-driven: chỉ vẽ khi có `RedrawRequested`.

use std::sync::Arc;

use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

use crate::display_list::DisplayList;
use crate::error::Error;
use crate::geometry::{Color, Size};
use crate::render::Renderer;

/// Cấu hình cửa sổ.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowConfig {
    /// Tiêu đề cửa sổ.
    pub title: String,
    /// Kích thước vùng client ban đầu (dp).
    pub size: Size,
}

/// Sự kiện nền tảng, theo kiểu của Macon.
#[derive(Debug, Clone, Copy, PartialEq)]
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
}

/// Ứng dụng nhận sự kiện nền tảng.
pub trait App {
    /// Xử lý một sự kiện; dùng `ctx` để yêu cầu vẽ, xoá màu hoặc thoát.
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context);
}

/// Công cụ ứng dụng dùng trong `App::event`. Các lệnh có hiệu lực sau khi `event` trả về.
#[derive(Debug, Default)]
pub struct Context {
    redraw: bool,
    exit: bool,
    clear: Option<Color>,
    list: Option<DisplayList>,
}

impl Context {
    /// Yêu cầu một khung `RedrawRequested` nữa.
    pub fn request_redraw(&mut self) {
        self.redraw = true;
    }

    /// Thoát vòng lặp.
    pub fn exit(&mut self) {
        self.exit = true;
    }

    /// Đặt display list cho khung hiện tại (vẽ trên màu xoá, mặc định đen); chỉ có tác dụng trong
    /// `RedrawRequested`.
    pub fn draw(&mut self, list: DisplayList) {
        self.list = Some(list);
    }

    /// Xoá khung hiện tại bằng `color` rồi present; chỉ có tác dụng khi gọi trong `RedrawRequested`.
    pub fn clear(&mut self, color: Color) {
        self.clear = Some(color);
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
    let mut runner = Runner {
        config,
        app,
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
        let renderer = Renderer::new(window.clone())?;
        Ok(Gfx { window, renderer })
    }

    fn dispatch(&mut self, event_loop: &ActiveEventLoop, event: PlatformEvent) {
        let mut ctx = Context::default();
        self.app.event(event, &mut ctx);
        let Some(gfx) = self.state.as_mut() else {
            return;
        };
        if ctx.clear.is_some() || ctx.list.is_some() {
            let physical = gfx.window.inner_size();
            gfx.renderer.render(
                ctx.clear.unwrap_or(Color::BLACK),
                &ctx.list.unwrap_or_default(),
                gfx.window.scale_factor() as f32,
                (physical.width, physical.height),
            );
        }
        if ctx.redraw {
            gfx.window.request_redraw();
        }
        if ctx.exit {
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
    fn context_records_commands() {
        let mut ctx = Context::default();
        ctx.request_redraw();
        ctx.clear(Color::BLACK);
        ctx.exit();
        assert!(ctx.redraw && ctx.exit);
        assert_eq!(ctx.clear, Some(Color::BLACK));
    }
}
