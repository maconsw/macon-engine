//! H3: kích thước/scale không hợp lệ phải trả lỗi, không panic hay xin cấp phát khổng lồ.

use macon_engine::Error;
use macon_engine::display_list::DisplayList;
use macon_engine::geometry::{Color, Size};
use macon_engine::offscreen::{OffscreenConfig, OffscreenRenderer};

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

fn render(r: &mut OffscreenRenderer, w: f32, h: f32, scale: f32) -> Result<(), Error> {
    r.render(
        &DisplayList::new(),
        Size::new(w, h),
        scale,
        Color::BLACK,
        None,
    )
    .map(|_| ())
}

#[test]
fn oversized_target_is_an_error_not_a_panic() {
    let Some(mut r) = renderer() else { return };
    for (w, h) in [(100_000.0, 10.0), (10.0, 100_000.0), (1.0e9, 1.0e9)] {
        let result = render(&mut r, w, h, 1.0);
        assert!(
            matches!(result, Err(Error::InvalidSize(_))),
            "{w}x{h}: {result:?}"
        );
    }
}

#[test]
fn non_finite_or_non_positive_scale_and_size_are_errors() {
    let Some(mut r) = renderer() else { return };
    for (w, h, s) in [
        (10.0, 10.0, f32::NAN),
        (10.0, 10.0, f32::INFINITY),
        (10.0, 10.0, 0.0),
        (10.0, 10.0, -1.0),
        (f32::NAN, 10.0, 1.0),
        (10.0, f32::INFINITY, 1.0),
    ] {
        let result = render(&mut r, w, h, s);
        assert!(
            matches!(result, Err(Error::InvalidSize(_))),
            "{w}x{h}@{s}: {result:?}"
        );
    }
}

#[test]
fn renderer_still_works_after_rejecting_bad_sizes() {
    let Some(mut r) = renderer() else { return };
    let _ = render(&mut r, 100_000.0, 10.0, 1.0);
    assert!(render(&mut r, 16.0, 16.0, 1.0).is_ok());
}

#[test]
fn hostile_font_sizes_do_not_panic_or_hang() {
    use macon_engine::display_list::TextPrimitive;
    use macon_engine::geometry::Point;
    use macon_engine::text::{TextStyle, TextSystem};
    let Some(mut r) = renderer() else { return };
    let Ok(mut text) = TextSystem::new() else {
        skip("no fonts");
        return;
    };
    for size in [f32::NAN, f32::INFINITY, -5.0, 0.0, 1.0e9, 1.0e-9] {
        let mut list = DisplayList::new();
        list.push_text(TextPrimitive::new(
            Point::new(0.0, 0.0),
            "Hello Việt",
            Color::WHITE,
            TextStyle::new(size),
        ));
        let started = std::time::Instant::now();
        let result = r.render(
            &list,
            Size::new(64.0, 32.0),
            1.0,
            Color::BLACK,
            Some(&mut text),
        );
        eprintln!(
            "font size {size}: {:?} in {:?}",
            result.as_ref().map(|_| ()),
            started.elapsed()
        );
        assert!(
            started.elapsed().as_secs() < 120,
            "font size {size} too slow"
        );
    }
}

#[test]
fn huge_text_origin_does_not_overflow() {
    use macon_engine::display_list::TextPrimitive;
    use macon_engine::geometry::Point;
    use macon_engine::text::{TextStyle, TextSystem};
    let Some(mut r) = renderer() else { return };
    let Ok(mut text) = TextSystem::new() else {
        skip("no fonts");
        return;
    };
    for origin in [3.0e9_f32, -3.0e9, f32::INFINITY, f32::NAN, 1.0e30] {
        let mut list = DisplayList::new();
        list.push_text(TextPrimitive::new(
            Point::new(origin, origin),
            "Hello",
            Color::WHITE,
            TextStyle::new(16.0),
        ));
        let image = r
            .render(
                &list,
                Size::new(64.0, 32.0),
                1.0,
                Color::BLACK,
                Some(&mut text),
            )
            .unwrap_or_else(|e| panic!("origin {origin}: {e}"));
        assert!(
            image.rgba.chunks(4).all(|p| p[..3] == [0, 0, 0]),
            "origin {origin}: chữ ngoài vùng không được hiện"
        );
    }
}

#[test]
fn more_rects_than_one_instance_buffer_can_hold_do_not_panic() {
    use macon_engine::display_list::RectPrimitive;
    use macon_engine::geometry::{Point, Rect};
    let Some(mut r) = renderer() else { return };
    // 64 byte/hình: 4_194_305 hình vượt max_buffer_size mặc định (256 MiB) của một buffer.
    let mut list = DisplayList::new();
    let cell = Rect::new(Point::new(0.0, 0.0), Size::new(2.0, 2.0));
    for _ in 0..4_194_305 {
        list.push_rect(RectPrimitive::new(cell, Color::WHITE));
    }
    let image = r
        .render(&list, Size::new(8.0, 8.0), 1.0, Color::BLACK, None)
        .expect("render");
    assert_eq!(
        image.pixel(0, 0)[..3],
        [255, 255, 255],
        "hình đầu tiên phải hiện"
    );
}
