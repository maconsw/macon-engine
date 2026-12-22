//! Cửa sổ KHÔNG khung hệ điều hành, thanh tiêu đề tự vẽ (bản xem trước, chưa soát).
//! `cargo run --example custom_frame`. Kéo thanh để di chuyển, nhấp đúp để phóng to, chuột phải để mở menu,
//! kéo cạnh để đổi cỡ, ba nút bên phải: thu nhỏ, phóng to/khôi phục, đóng.

use std::time::{Duration, Instant};

use macon_engine::display_list::{DisplayList, RectPrimitive, TextPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::input::{ButtonState, PointerButton};
use macon_engine::platform::{
    self, App, Context, PlatformEvent, WindowCommand, WindowConfig, WindowFrame,
};
use macon_engine::text::TextStyle;

const BAR: f32 = 36.0;
const BUTTON: f32 = 46.0;

#[derive(Default)]
struct Demo {
    width: f32,
    pointer: Point,
    pressed_at: Option<Point>,
    last_press: Option<Instant>,
    maximized: bool,
}

impl Demo {
    /// 0 = thu nhỏ, 1 = phóng to, 2 = đóng.
    fn button_at(&self, p: Point) -> Option<usize> {
        let left = self.width - 3.0 * BUTTON;
        (p.y < BAR && p.x >= left && p.x < self.width).then(|| ((p.x - left) / BUTTON) as usize)
    }
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

impl App for Demo {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::CloseRequested => ctx.exit(),
            PlatformEvent::Resized { size, .. } => {
                self.width = size.width;
                ctx.request_redraw();
            }
            PlatformEvent::MaximizedChanged(value) => {
                self.maximized = value;
                ctx.request_redraw();
            }
            PlatformEvent::PointerMoved { position } => {
                let before = self.button_at(self.pointer);
                self.pointer = position;
                if before != self.button_at(position) {
                    ctx.request_redraw();
                }
                if let Some(start) = self.pressed_at
                    && ((position.x - start.x).abs() > 4.0 || (position.y - start.y).abs() > 4.0)
                {
                    self.pressed_at = None;
                    ctx.window_command(WindowCommand::Drag);
                }
            }
            PlatformEvent::PointerButton {
                button: PointerButton::Primary,
                state: ButtonState::Pressed,
                position,
            } => match self.button_at(position) {
                Some(0) => ctx.window_command(WindowCommand::Minimize),
                Some(1) => ctx.window_command(WindowCommand::ToggleMaximize),
                Some(_) => ctx.exit(),
                None if position.y < BAR => {
                    let now = Instant::now();
                    if self
                        .last_press
                        .is_some_and(|t| now - t < Duration::from_millis(400))
                    {
                        self.last_press = None;
                        ctx.window_command(WindowCommand::ToggleMaximize);
                    } else {
                        self.last_press = Some(now);
                        self.pressed_at = Some(position);
                    }
                }
                None => {}
            },
            PlatformEvent::PointerButton {
                button: PointerButton::Primary,
                state: ButtonState::Released,
                ..
            } => self.pressed_at = None,
            PlatformEvent::PointerButton {
                button: PointerButton::Secondary,
                state: ButtonState::Released,
                position,
            } if position.y < BAR => ctx.window_command(WindowCommand::show_menu(position)),
            PlatformEvent::RedrawRequested => {
                let mut list = DisplayList::new();
                list.push_rect(RectPrimitive::new(
                    rect(0.0, 0.0, self.width, BAR),
                    Color::rgb(0.16, 0.16, 0.19),
                ));
                let style = TextStyle::new(14.0);
                list.push_text(TextPrimitive::new(
                    Point::new(12.0, 9.0),
                    "Macon — thanh tiêu đề tự vẽ",
                    Color::WHITE,
                    style.clone(),
                ));
                let labels = ["—", if self.maximized { "❐" } else { "□" }, "×"];
                for (i, label) in labels.into_iter().enumerate() {
                    let x = self.width - (3 - i) as f32 * BUTTON;
                    if self.button_at(self.pointer) == Some(i) {
                        let hover = if i == 2 {
                            Color::rgb(0.77, 0.17, 0.11)
                        } else {
                            Color::rgb(0.28, 0.28, 0.32)
                        };
                        list.push_rect(RectPrimitive::new(rect(x, 0.0, BUTTON, BAR), hover));
                    }
                    list.push_text(TextPrimitive::new(
                        Point::new(x + 16.0, 9.0),
                        label,
                        Color::WHITE,
                        style.clone(),
                    ));
                }
                ctx.clear(Color::rgb(0.10, 0.10, 0.12));
                ctx.draw(list);
            }
            _ => {}
        }
    }
}

fn main() -> Result<(), macon_engine::Error> {
    platform::run(
        WindowConfig::new("Macon custom_frame", Size::new(720.0, 420.0))
            .with_frame(WindowFrame::Custom),
        Demo::default(),
    )
}
