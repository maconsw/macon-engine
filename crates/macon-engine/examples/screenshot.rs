//! Vẽ cảnh mẫu (hình, bo góc, viền, chữ tiếng Việt) ra PNG không cần cửa sổ.
//!
//! `cargo run --example screenshot -- <ra.png> [--software] [--scale 1.5]`

use macon_engine::display_list::{DisplayList, RectPrimitive, TextPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::offscreen::{OffscreenConfig, OffscreenRenderer};
use macon_engine::text::{FontFamily, TextStyle, TextSystem};

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

fn scene() -> DisplayList {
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
    let body = TextStyle::new(20.0);
    list.push_text(TextPrimitive::new(
        Point::new(160.0, 140.0),
        "Tiếng Việt: Ặ ữ Đ đ — Nguyễn Thị Ánh Tuyết",
        Color::WHITE,
        body.with_max_width(380.0),
    ));
    list.push_text(TextPrimitive::new(
        Point::new(160.0, 210.0),
        "Monospace: fn main() { 0xFF }",
        Color::rgb(0.8, 0.9, 1.0),
        TextStyle::new(16.0).with_family(FontFamily::Monospace),
    ));
    list
}

fn main() -> Result<(), macon_engine::Error> {
    let mut args = std::env::args().skip(1);
    let mut output = String::from("screenshot.png");
    let mut software = false;
    let mut scale = 1.0_f32;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--software" => software = true,
            "--scale" => {
                scale = args.next().and_then(|v| v.parse().ok()).unwrap_or(1.0);
            }
            path => output = path.to_owned(),
        }
    }
    let mut renderer =
        OffscreenRenderer::new(OffscreenConfig::new().with_prefer_software(software))?;
    let mut text = TextSystem::new()?;
    let image = renderer.render(
        &scene(),
        Size::new(560.0, 280.0),
        scale,
        Color::rgb(0.12, 0.12, 0.14),
        Some(&mut text),
    )?;
    image.write_png(&output)?;
    println!(
        "{} ({}x{}, adapter: {})",
        output,
        image.width,
        image.height,
        renderer.adapter_name()
    );
    Ok(())
}
