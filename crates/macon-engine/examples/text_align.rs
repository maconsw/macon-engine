//! Canh lề chữ (Experimental): vẽ năm giá trị `TextAlign` ra một ảnh PNG, không cần cửa sổ.
//!
//! Mỗi ô có một dòng dài phải xuống dòng, một dòng trống và một dòng ngắn. Vạch mờ là khung `max_width`,
//! vạch đậm là con trỏ ở dòng trống.
//!
//! ```sh
//! cargo run -p macon-engine --example text_align -- text_align.png [--software] [--scale 1.5]
//! ```

use macon_engine::display_list::{DisplayList, RectPrimitive, TextPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::offscreen::{OffscreenConfig, OffscreenRenderer};
use macon_engine::text::{Affinity, TextAlign, TextStyle, TextSystem};

const TEXT: &str = "Chữ dài thì tự xuống dòng\n\nCanh lề";
/// Chỉ số byte của dòng trống trong [`TEXT`].
const EMPTY_LINE: usize = TEXT.len() - "\nCanh lề".len();
const WIDTH: f32 = 150.0;
const HEIGHT: f32 = 110.0;
const GAP: f32 = 16.0;

fn scene(text: &mut TextSystem) -> Result<DisplayList, Box<dyn std::error::Error>> {
    let mut list = DisplayList::new();
    let aligns = [
        TextAlign::Start,
        TextAlign::Left,
        TextAlign::Center,
        TextAlign::Right,
        TextAlign::End,
    ];
    for (i, align) in aligns.into_iter().enumerate() {
        let origin = Point::new(GAP + i as f32 * (WIDTH + GAP), GAP);
        list.push_rect(RectPrimitive::new(
            Rect::new(origin, Size::new(WIDTH, HEIGHT)),
            Color::rgb(0.2, 0.2, 0.25),
        ));
        let style = TextStyle::new(16.0).with_max_width(WIDTH).with_align(align);
        // Con trỏ tính từ cùng kiểu chữ nên theo đúng mép canh, kể cả ở dòng trống.
        let caret = text
            .layout_text(TEXT, &style, &[])?
            .caret_rect(EMPTY_LINE, Affinity::Downstream)?;
        list.push_rect(RectPrimitive::new(
            Rect::new(
                Point::new(origin.x + caret.origin.x - 1.0, origin.y + caret.origin.y),
                Size::new(2.0, caret.size.height),
            ),
            Color::rgb(1.0, 0.7, 0.2),
        ));
        list.push_text(TextPrimitive::new(origin, TEXT, Color::WHITE, style));
    }
    Ok(list)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let mut output = String::from("text_align.png");
    let mut software = false;
    let mut scale = 1.0_f32;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--software" => software = true,
            "--scale" => scale = args.next().and_then(|v| v.parse().ok()).unwrap_or(1.0),
            path => output = path.to_owned(),
        }
    }
    let config = OffscreenConfig::new().with_prefer_software(software);
    let mut renderer = OffscreenRenderer::new(config)?;
    let mut text = TextSystem::new()?;
    let list = scene(&mut text)?;
    let size = Size::new(GAP + 5.0 * (WIDTH + GAP), HEIGHT + 2.0 * GAP);
    let background = Color::rgb(0.12, 0.12, 0.14);
    let image = renderer.render(&list, size, scale, background, Some(&mut text))?;
    image.write_png(&output)?;
    println!("{output} ({}x{})", image.width, image.height);
    Ok(())
}
