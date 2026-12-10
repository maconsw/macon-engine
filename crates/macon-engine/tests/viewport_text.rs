//! H4: chữ trong viewport và viewport lồng nhau; thiếu `TextSystem` phải báo lỗi ở mọi tầng.

use macon_engine::Error;
use macon_engine::display_list::{DisplayList, TextPrimitive, ViewportPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::offscreen::{OffscreenConfig, OffscreenRenderer};
use macon_engine::text::{TextStyle, TextSystem};

/// Bỏ qua vì thiếu GPU/font; với `MACON_REQUIRE_GPU` (CI) thì là lỗi, tránh xanh giả.
fn skip(reason: &str) {
    assert!(
        std::env::var_os("MACON_REQUIRE_GPU").is_none(),
        "MACON_REQUIRE_GPU set but test would be skipped: {reason}"
    );
    eprintln!("SKIPPED: {reason}");
}

fn renderer() -> Option<OffscreenRenderer> {
    match OffscreenRenderer::new(OffscreenConfig {
        prefer_software: true,
    }) {
        Ok(r) => Some(r),
        Err(Error::NoAdapter(reason)) => {
            skip(&format!("no GPU adapter ({reason})"));
            None
        }
        Err(other) => panic!("unexpected error: {other}"),
    }
}

fn label() -> DisplayList {
    let mut list = DisplayList::new();
    list.push_text(TextPrimitive::new(
        Point::new(2.0, 2.0),
        "Hello",
        Color::WHITE,
        TextStyle::new(20.0),
    ));
    list
}

fn viewport(content: DisplayList) -> ViewportPrimitive {
    ViewportPrimitive::new(
        Rect::new(Point::new(10.0, 10.0), Size::new(100.0, 40.0)),
        Color::BLACK,
        content,
    )
}

fn viewport_with(content: DisplayList) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_viewport(viewport(content));
    list
}

const SIZE: Size = Size::new(120.0, 60.0);

#[test]
fn text_inside_viewport_without_text_system_is_an_error() {
    let Some(mut r) = renderer() else { return };
    let result = r.render(&viewport_with(label()), SIZE, 1.0, Color::BLACK, None);
    assert!(
        matches!(result, Err(Error::Font(_))),
        "{:?}",
        result.map(|_| ())
    );
}

#[test]
fn text_inside_nested_viewport_without_text_system_is_an_error() {
    let Some(mut r) = renderer() else { return };
    let nested = viewport_with(viewport_with(label()));
    let result = r.render(&nested, SIZE, 1.0, Color::BLACK, None);
    assert!(
        matches!(result, Err(Error::Font(_))),
        "{:?}",
        result.map(|_| ())
    );
}

#[test]
fn text_inside_viewport_is_drawn_with_a_text_system() {
    let Some(mut r) = renderer() else { return };
    let Ok(mut text) = TextSystem::new() else {
        skip("no fonts");
        return;
    };
    let image = r
        .render(
            &viewport_with(label()),
            SIZE,
            1.0,
            Color::BLACK,
            Some(&mut text),
        )
        .expect("render");
    let lit = (10..110)
        .flat_map(|x| (10..50).map(move |y| (x, y)))
        .filter(|&(x, y)| image.pixel(x, y)[0] > 128)
        .count();
    assert!(
        lit > 20,
        "chữ trong viewport phải hiện, chỉ có {lit} pixel sáng"
    );
    // Ngoài viewport vẫn là nền.
    assert_eq!(image.pixel(2, 2)[..3], [0, 0, 0]);
}

#[test]
fn oversized_viewport_is_skipped_but_the_rest_of_the_frame_is_drawn() {
    use macon_engine::display_list::RectPrimitive;
    let Some(mut r) = renderer() else { return };
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        Rect::new(Point::new(0.0, 0.0), Size::new(8.0, 8.0)),
        Color::WHITE,
    ));
    list.push_viewport(ViewportPrimitive::new(
        Rect::new(Point::new(20.0, 20.0), Size::new(1.0e6, 10.0)),
        Color::rgb(1.0, 0.0, 0.0),
        DisplayList::new(),
    ));
    let image = r
        .render(&list, SIZE, 1.0, Color::BLACK, None)
        .expect("không lỗi");
    assert_eq!(
        image.pixel(2, 2)[..3],
        [255, 255, 255],
        "hình thường vẫn hiện"
    );
    assert_eq!(
        image.pixel(30, 25)[..3],
        [0, 0, 0],
        "viewport quá lớn không được vẽ"
    );
}
