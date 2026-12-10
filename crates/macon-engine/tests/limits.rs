//! H3: kích thước/scale không hợp lệ phải trả lỗi, không panic hay xin cấp phát khổng lồ.

use macon_engine::Error;
use macon_engine::display_list::DisplayList;
use macon_engine::geometry::{Color, Size};
use macon_engine::offscreen::{OffscreenConfig, OffscreenRenderer};

fn renderer() -> Option<OffscreenRenderer> {
    match OffscreenRenderer::new(OffscreenConfig {
        prefer_software: true,
    }) {
        Ok(r) => Some(r),
        Err(Error::NoAdapter(reason)) => {
            eprintln!("SKIPPED: no GPU adapter ({reason})");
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
        eprintln!("SKIPPED: no fonts");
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
            started.elapsed().as_secs() < 20,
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
        eprintln!("SKIPPED: no fonts");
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
