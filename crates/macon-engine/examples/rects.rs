//! Vẽ vài hình chữ nhật: tô đặc, bo góc, viền. Đóng cửa sổ để thoát.

use macon_engine::display_list::{DisplayList, RectPrimitive, TextPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::platform::{self, App, Context, PlatformEvent, WindowConfig};
use macon_engine::text::TextStyle;

struct RectsApp;

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

impl App for RectsApp {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::CloseRequested => ctx.exit(),
            PlatformEvent::Resized { .. } => ctx.request_redraw(),
            PlatformEvent::RedrawRequested => {
                let mut list = DisplayList::new();
                list.push_rect(RectPrimitive::new(
                    rect(20.0, 20.0, 160.0, 100.0),
                    Color::rgb(0.9, 0.3, 0.3),
                ));
                list.push_rect(
                    RectPrimitive::new(rect(200.0, 20.0, 160.0, 100.0), Color::rgb(0.2, 0.7, 0.4))
                        .rounded(16.0),
                );
                list.push_rect(
                    RectPrimitive::new(rect(380.0, 20.0, 160.0, 100.0), Color::WHITE)
                        .rounded(16.0)
                        .bordered(4.0, Color::rgb(0.1, 0.3, 0.8)),
                );
                list.push_rect(
                    RectPrimitive::new(
                        rect(20.0, 140.0, 120.0, 120.0),
                        Color::new(1.0, 1.0, 0.0, 0.5),
                    )
                    .rounded(60.0),
                );
                let style = TextStyle::new(20.0).wrapped(120.0);
                list.push_text(TextPrimitive::new(
                    Point::new(160.0, 150.0),
                    "Tiếng Việt: Ặ ữ Đ đ — Nguyễn Thị Ánh Tuyết",
                    Color::WHITE,
                    style,
                ));
                let size = ctx.measure_text("Tiếng Việt", &style);
                println!("measure 'Tiếng Việt' = {}x{} dp", size.width, size.height);
                ctx.clear(Color::rgb(0.12, 0.12, 0.14));
                ctx.draw(list);
            }
            _ => {}
        }
    }
}

fn main() -> Result<(), macon_engine::Error> {
    platform::run(
        WindowConfig {
            title: "Macon rects".into(),
            size: Size::new(600.0, 300.0),
        },
        RectsApp,
    )
}
