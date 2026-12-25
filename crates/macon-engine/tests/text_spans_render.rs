//! E6a.2, #294 và #396: màu, độ đậm, kiểu nghiêng theo span và canh lề đến tận pixel khi vẽ offscreen (cần adapter GPU; thiếu thì `skip_required`).

mod common;

use macon_engine::display_list::{DisplayList, TextPrimitive};
use macon_engine::geometry::{Color, Point, Size};
use macon_engine::offscreen::Image;
use macon_engine::text::{FontStyle, FontWeight, Span, TextAlign, TextStyle, TextSystem};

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

/// Font biến thiên tổng hợp: chữ `a` là hình chữ nhật rộng 400/1000 em ở độ đậm 400, 700/1000 ở 700.
#[test]
fn span_weight_and_style_reach_pixels() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = common::renderer(true) else {
        return;
    };
    let font = include_bytes!("fonts/MaconTestVariable.ttf").to_vec();
    let mut text = TextSystem::with_font_data(font).expect("font");
    let mut ink = |spans: Vec<Span>| {
        let mut list = DisplayList::new();
        let style = TextStyle::new(40.0);
        let prim = TextPrimitive::new(Point::new(10.0, 4.0), "a", Color::BLACK, style);
        list.push_text(prim.with_spans(spans).expect("valid spans"));
        let white = Color::rgb(1.0, 1.0, 1.0);
        let img = r
            .render(&list, Size::new(80.0, 60.0), 1.0, white, Some(&mut text))
            .expect("render");
        // Cột đầu và cột cuối có mực.
        let dark: Vec<u32> = (0..img.width)
            .filter(|&x| count(&img, x, x + 1, blackish) > 0)
            .collect();
        (
            dark[0],
            dark[dark.len() - 1],
            count(&img, 0, img.width, blackish),
        )
    };
    let plain = ink(vec![]);
    assert_eq!(
        ink(vec![Span::new(0..1).with_weight(FontWeight::NORMAL)]),
        plain
    );
    let bold = ink(vec![Span::new(0..1).with_weight(FontWeight::BOLD)]);
    let (plain_width, bold_width) = (plain.1 - plain.0, bold.1 - bold.0);
    assert!(bold_width >= plain_width + 10, "{plain:?} {bold:?}");
    // Nghiêng giả: cùng lượng mực, mép phải lệch sang phải (hình cao 28 px, xiên 14 độ là 7 px).
    let italic = ink(vec![Span::new(0..1).with_style(FontStyle::Italic)]);
    assert!(italic.1 >= plain.1 + 5, "{plain:?} {italic:?}");
    assert!(italic.2 * 10 > plain.2 * 7, "{plain:?} {italic:?}");
}

/// Canh lề tới tận pixel, ở scale 1 và scale lẻ: mực của từng dòng nằm đúng mép mà `measure` suy ra.
#[test]
fn alignment_reaches_pixels_at_every_scale() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = common::renderer(true) else {
        return;
    };
    let font = include_bytes!("fonts/BeVietnamPro-Regular.ttf").to_vec();
    let mut text = TextSystem::with_font_data(font).expect("font");
    let plain = TextStyle::new(24.0);
    let widths = ["MMM", "M"].map(|line| text.measure(line, &plain).width);
    let line_height = text.measure("M", &plain).height;
    const LEFT: f32 = 10.0;
    const BOX: f32 = 140.0;
    for scale in [1.0_f32, 1.25, 1.5] {
        for (align, share) in [
            (TextAlign::Start, 0.0_f32),
            (TextAlign::Left, 0.0),
            (TextAlign::Center, 0.5),
            (TextAlign::Right, 1.0),
            (TextAlign::End, 1.0),
        ] {
            let mut list = DisplayList::new();
            let style = plain.with_max_width(BOX).with_align(align);
            let origin = Point::new(LEFT, 0.0);
            list.push_text(TextPrimitive::new(origin, "MMM\nM", Color::BLACK, style));
            let white = Color::rgb(1.0, 1.0, 1.0);
            let img = r
                .render(&list, Size::new(160.0, 64.0), scale, white, Some(&mut text))
                .expect("render");
            for (row, width) in widths.iter().enumerate() {
                let top = (row as f32 * line_height * scale) as u32;
                let bottom = ((row + 1) as f32 * line_height * scale) as u32;
                let dark: Vec<u32> = (0..img.width)
                    .filter(|&x| (top..bottom).any(|y| blackish(img.pixel(x, y))))
                    .collect();
                let (first, last) = (dark[0] as f32, dark[dark.len() - 1] as f32 + 1.0);
                let left = (LEFT + (BOX - width) * share) * scale;
                let right = left + width * scale;
                // Chữ M chừa lề hai bên: mực lọt trong hộp của dòng và cách mép không quá 4 dp.
                let near = 4.0 * scale;
                assert!(
                    first >= left - 1.0 && first <= left + near,
                    "{align:?} @{scale} dòng {row}: mực từ {first}, mép {left}"
                );
                assert!(
                    last <= right + 1.0 && last >= right - near,
                    "{align:?} @{scale} dòng {row}: mực tới {last}, mép {right}"
                );
            }
        }
    }
}
