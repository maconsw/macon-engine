//! E6a.2: màu theo span đến tận pixel khi vẽ offscreen (cần adapter GPU; thiếu thì `skip_required`).

mod common;

use macon_engine::display_list::{DisplayList, TextPrimitive};
use macon_engine::geometry::{Color, Point, Size};
use macon_engine::offscreen::Image;
use macon_engine::text::{Span, TextStyle, TextSystem};

const RED: Color = Color::rgb(1.0, 0.0, 0.0);
const BLUE: Color = Color::rgb(0.0, 0.0, 1.0);

fn render(r: &mut macon_engine::offscreen::OffscreenRenderer, spans: Vec<Span>) -> Image {
    let font = include_bytes!("fonts/BeVietnamPro-Regular.ttf").to_vec();
    let mut text = TextSystem::with_font_data(font).expect("embedded font");
    let mut list = DisplayList::new();
    let prim = TextPrimitive::new(
        Point::new(4.0, 4.0),
        "MM",
        Color::BLACK,
        TextStyle::new(48.0),
    )
    .with_spans(spans)
    .expect("valid spans");
    list.push_text(prim);
    r.render(
        &list,
        Size::new(120.0, 70.0),
        1.0,
        Color::rgb(1.0, 1.0, 1.0),
        Some(&mut text),
    )
    .expect("render")
}

fn count(img: &Image, x0: u32, x1: u32, pred: impl Fn([u8; 4]) -> bool) -> usize {
    let mut n = 0;
    for y in 0..img.height {
        for x in x0..x1 {
            if pred(img.pixel(x, y)) {
                n += 1;
            }
        }
    }
    n
}

fn reddish(p: [u8; 4]) -> bool {
    p[0] > 150 && p[1] < 100 && p[2] < 100
}
fn bluish(p: [u8; 4]) -> bool {
    p[2] > 150 && p[0] < 100 && p[1] < 100
}
fn blackish(p: [u8; 4]) -> bool {
    p[0] < 80 && p[1] < 80 && p[2] < 80
}

#[test]
fn span_colours_reach_pixels_and_unspanned_text_keeps_primitive_colour() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = common::renderer(true) else {
        return;
    };
    let mid = 4 + 30; // giữa hai chữ M (mỗi chữ rộng ~40 px ở cỡ 48)
    let both = render(
        &mut r,
        vec![
            Span::new(0..1).with_color(RED),
            Span::new(1..2).with_color(BLUE),
        ],
    );
    assert!(count(&both, 0, mid, reddish) > 50, "chữ M đầu phải đỏ");
    assert_eq!(count(&both, 0, mid, bluish), 0, "không có xanh ở nửa trái");
    assert!(
        count(&both, mid + 10, both.width, bluish) > 50,
        "chữ M sau phải xanh"
    );
    assert_eq!(
        count(&both, mid + 10, both.width, reddish),
        0,
        "không có đỏ ở nửa phải"
    );

    // Chỉ span đầu: chữ sau giữ màu đen của primitive.
    let first = render(&mut r, vec![Span::new(0..1).with_color(RED)]);
    assert!(count(&first, 0, mid, reddish) > 50);
    assert!(count(&first, mid + 10, first.width, blackish) > 50);
    assert_eq!(count(&first, 0, first.width, bluish), 0);

    // Không span: toàn đen (hành vi cũ).
    let none = render(&mut r, Vec::new());
    assert_eq!(count(&none, 0, none.width, reddish), 0);
    assert!(count(&none, 0, none.width, blackish) > 100);
}
