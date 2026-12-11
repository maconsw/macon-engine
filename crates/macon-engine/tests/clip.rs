//! E5.1: nhóm clip hình chữ nhật (scissor), pixel thật bằng `OffscreenRenderer`, ở DPI 100/125/150/200%.
//! Cần adapter GPU; thiếu thì bỏ qua (`MACON_REQUIRE_GPU=1` biến thành lỗi).

mod common;

use common::renderer;
use macon_engine::display_list::{
    ClipGroup, ClipShape, DisplayList, RectPrimitive, TextPrimitive, ViewportPrimitive,
};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::offscreen::Image;
use macon_engine::text::{TextStyle, TextSystem};

const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];
const SIZE: Size = Size::new(100.0, 60.0);
const BACKGROUND: Color = Color::rgb(0.1, 0.1, 0.1);
const RED: Color = Color::rgb(1.0, 0.0, 0.0);
const GREEN: Color = Color::rgb(0.0, 1.0, 0.0);
const BLUE: Color = Color::rgb(0.0, 0.0, 1.0);
const TEST_FONT: &[u8] = include_bytes!("fonts/BeVietnamPro-Regular.ttf");

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

fn fill(list: &mut DisplayList, r: Rect, color: Color) {
    list.push_rect(RectPrimitive::new(r, color));
}

fn clip(r: Rect, content: DisplayList) -> ClipGroup {
    ClipGroup::new(ClipShape::Rect(r), content).expect("valid clip")
}

/// Vùng pixel `[x0, x1) x [y0, y1)` của clip: gốc làm tròn, kích thước `ceil` (cùng quy tắc viewport).
fn pixels(r: Rect, scale: f32) -> (i64, i64, i64, i64) {
    let x0 = (r.origin.x * scale).round() as i64;
    let y0 = (r.origin.y * scale).round() as i64;
    (
        x0,
        y0,
        x0 + (r.size.width * scale).ceil() as i64,
        y0 + (r.size.height * scale).ceil() as i64,
    )
}

fn intersect(a: (i64, i64, i64, i64), b: (i64, i64, i64, i64)) -> (i64, i64, i64, i64) {
    (a.0.max(b.0), a.1.max(b.1), a.2.min(b.2), a.3.min(b.3))
}

fn inside(area: (i64, i64, i64, i64), x: u32, y: u32) -> bool {
    let (x, y) = (i64::from(x), i64::from(y));
    x >= area.0 && x < area.2 && y >= area.1 && y < area.3
}

fn is_red(p: [u8; 4]) -> bool {
    p[0] > 250 && p[1] < 5 && p[2] < 5
}

fn is_background(p: [u8; 4]) -> bool {
    p[..3].iter().all(|c| c.abs_diff(26) <= 1)
}

fn render(list: &DisplayList, scale: f32, text: Option<&mut TextSystem>) -> Option<Image> {
    let mut r = renderer(false)?;
    Some(
        r.render(list, SIZE, scale, BACKGROUND, text)
            .expect("render"),
    )
}

/// Mọi pixel: trong `area` thì `want_inside`, ngoài thì đúng nền.
fn assert_only_inside(img: &Image, area: (i64, i64, i64, i64), want_inside: fn([u8; 4]) -> bool) {
    for y in 0..img.height {
        for x in 0..img.width {
            let p = img.pixel(x, y);
            if inside(area, x, y) {
                assert!(want_inside(p), "({x},{y}) inside clip is {p:?}");
            } else {
                assert!(is_background(p), "({x},{y}) outside clip changed: {p:?}");
            }
        }
    }
}

#[test]
fn nothing_outside_the_clip_changes_at_every_dpi() {
    let _wd = common::watchdog!();
    for scale in SCALES {
        let area = rect(10.4, 10.5, 40.0, 30.0);
        let mut content = DisplayList::new();
        fill(&mut content, rect(0.0, 0.0, 100.0, 60.0), RED);
        let mut list = DisplayList::new();
        list.push_clip(clip(area, content));
        let Some(img) = render(&list, scale, None) else {
            return;
        };
        assert_only_inside(&img, pixels(area, scale), is_red);
    }
}

#[test]
fn nested_clips_show_only_the_intersection() {
    let _wd = common::watchdog!();
    for scale in SCALES {
        let outer = rect(10.0, 10.0, 50.0, 40.0);
        let inner = rect(30.3, 20.0, 50.0, 30.0);
        let mut deep = DisplayList::new();
        fill(&mut deep, rect(0.0, 0.0, 100.0, 60.0), RED);
        let mut mid = DisplayList::new();
        mid.push_clip(clip(inner, deep));
        let mut list = DisplayList::new();
        list.push_clip(clip(outer, mid));
        let Some(img) = render(&list, scale, None) else {
            return;
        };
        let area = intersect(pixels(outer, scale), pixels(inner, scale));
        assert!(area.0 < area.2 && area.1 < area.3);
        assert_only_inside(&img, area, is_red);
    }
}

#[test]
fn group_does_not_affect_later_or_earlier_primitives_and_keeps_order() {
    let _wd = common::watchdog!();
    for scale in SCALES {
        let area = rect(20.0, 10.0, 30.0, 30.0);
        let mut list = DisplayList::new();
        fill(&mut list, rect(0.0, 0.0, 100.0, 24.0), BLUE); // trước nhóm, phủ cả ngoài clip
        let mut content = DisplayList::new();
        fill(&mut content, rect(0.0, 0.0, 100.0, 60.0), RED);
        list.push_clip(clip(area, content));
        fill(&mut list, rect(0.0, 32.0, 100.0, 8.0), GREEN); // sau nhóm, cắt qua vùng clip
        let Some(img) = render(&list, scale, None) else {
            return;
        };
        let clip_px = pixels(area, scale);
        let blue_rows = (24.0 * scale).ceil() as u32;
        let green = (
            (32.0 * scale).round() as u32,
            (32.0 * scale).round() as u32 + (8.0 * scale).ceil() as u32,
        );
        for y in 0..img.height {
            for x in 0..img.width {
                let p = img.pixel(x, y);
                let expected_green = y >= green.0 && y < green.1;
                if expected_green {
                    // Primitive sau nhóm nằm trên cùng và không bị clip của nhóm cắt.
                    assert!(p[1] > 250 && p[0] < 5 && p[2] < 5, "({x},{y}) {p:?}");
                } else if y < blue_rows {
                    // Primitive trước nhóm không bị clip cắt, nhóm đè lên nó trong vùng clip.
                    if inside(clip_px, x, y) {
                        assert!(is_red(p), "({x},{y}) {p:?}");
                    } else {
                        assert!(p[2] > 250 && p[0] < 5 && p[1] < 5, "({x},{y}) {p:?}");
                    }
                } else if inside(clip_px, x, y) {
                    assert!(is_red(p), "({x},{y}) {p:?}");
                } else {
                    assert!(is_background(p), "({x},{y}) {p:?}");
                }
            }
        }
    }
}

#[test]
fn clip_with_text_rect_and_viewport_cuts_all_of_them() {
    let _wd = common::watchdog!();
    let mut text = TextSystem::with_font_data(TEST_FONT.to_vec()).expect("embedded test font");
    for scale in SCALES {
        let area = rect(20.0, 10.0, 40.0, 30.0);
        let mut vp = DisplayList::new();
        fill(&mut vp, rect(0.0, 0.0, 100.0, 60.0), BLUE);
        let mut content = DisplayList::new();
        content.push_viewport(ViewportPrimitive::new(
            rect(0.0, 0.0, 100.0, 60.0),
            GREEN,
            vp,
        ));
        fill(&mut content, rect(0.0, 0.0, 100.0, 60.0), RED);
        content.push_text(TextPrimitive::new(
            Point::new(0.0, 0.0),
            "Clip clip clip clip clip clip",
            Color::WHITE,
            TextStyle::new(40.0),
        ));
        let mut list = DisplayList::new();
        list.push_clip(clip(area, content));
        let Some(img) = render(&list, scale, Some(&mut text)) else {
            return;
        };
        let clip_px = pixels(area, scale);
        let mut text_pixels = 0;
        for y in 0..img.height {
            for x in 0..img.width {
                let p = img.pixel(x, y);
                if inside(clip_px, x, y) {
                    // Viewport bị rect đỏ che; chữ trắng nằm trên cùng.
                    text_pixels += usize::from(p[0] > 200 && p[1] > 200 && p[2] > 200);
                } else {
                    assert!(is_background(p), "({x},{y}) outside clip changed: {p:?}");
                }
            }
        }
        assert!(text_pixels > 20, "text should be visible inside the clip");
    }
}

#[test]
fn viewport_is_cut_by_outer_clip_and_matches_viewport_rounding() {
    let _wd = common::watchdog!();
    for scale in SCALES {
        // Clip trùng đúng viewport: ảnh ghép phải khớp từng pixel với một hình tô cùng clip.
        let area = rect(10.4, 20.5, 40.0, 25.0);
        let mut via_viewport = DisplayList::new();
        via_viewport.push_viewport(ViewportPrimitive::new(area, RED, DisplayList::new()));
        let mut content = DisplayList::new();
        fill(&mut content, rect(0.0, 0.0, 100.0, 60.0), RED);
        let mut via_clip = DisplayList::new();
        via_clip.push_clip(clip(area, content));
        let (Some(a), Some(b)) = (
            render(&via_viewport, scale, None),
            render(&via_clip, scale, None),
        ) else {
            return;
        };
        assert_eq!(a.max_channel_diff(&b), Some(0), "scale {scale}");

        // Clip nhỏ hơn viewport: chỉ phần giao của ảnh ghép hiện ra.
        let cut = rect(20.0, 25.0, 15.0, 10.0);
        let mut vp_list = DisplayList::new();
        vp_list.push_viewport(ViewportPrimitive::new(area, RED, DisplayList::new()));
        let mut list = DisplayList::new();
        list.push_clip(clip(cut, vp_list));
        let Some(img) = render(&list, scale, None) else {
            return;
        };
        let want = intersect(pixels(cut, scale), pixels(area, scale));
        assert_only_inside(&img, want, is_red);
    }
}

#[test]
fn clip_inside_a_viewport_only_applies_inside_it() {
    let _wd = common::watchdog!();
    for scale in SCALES {
        let vp_rect = rect(10.0, 10.0, 60.0, 40.0);
        // Toạ độ cục bộ của viewport: clip (5,5)-(25,25) dp từ góc viewport.
        let local = rect(5.0, 5.0, 20.0, 20.0);
        let mut vp = DisplayList::new();
        let mut content = DisplayList::new();
        fill(&mut content, rect(0.0, 0.0, 60.0, 40.0), RED);
        vp.push_clip(clip(local, content));
        let mut list = DisplayList::new();
        list.push_viewport(ViewportPrimitive::new(vp_rect, BLUE, vp));
        let Some(img) = render(&list, scale, None) else {
            return;
        };
        let vp_px = pixels(vp_rect, scale);
        let red_px = {
            let l = pixels(local, scale);
            (vp_px.0 + l.0, vp_px.1 + l.1, vp_px.0 + l.2, vp_px.1 + l.3)
        };
        for y in 0..img.height {
            for x in 0..img.width {
                let p = img.pixel(x, y);
                if inside(red_px, x, y) {
                    assert!(is_red(p), "({x},{y}) {p:?}");
                } else if inside(vp_px, x, y) {
                    assert!(p[2] > 250 && p[0] < 5 && p[1] < 5, "({x},{y}) {p:?}");
                } else {
                    assert!(is_background(p), "({x},{y}) {p:?}");
                }
            }
        }
    }
}

#[test]
fn disjoint_nested_clips_draw_nothing_and_skip_the_text() {
    let _wd = common::watchdog!();
    let mut text = TextSystem::with_font_data(TEST_FONT.to_vec()).expect("embedded test font");
    let mut deep = DisplayList::new();
    fill(&mut deep, rect(0.0, 0.0, 100.0, 60.0), RED);
    deep.push_text(TextPrimitive::new(
        Point::new(0.0, 0.0),
        "hidden",
        Color::WHITE,
        TextStyle::new(20.0),
    ));
    let mut mid = DisplayList::new();
    mid.push_clip(clip(rect(60.0, 30.0, 10.0, 10.0), deep));
    let mut list = DisplayList::new();
    list.push_clip(clip(rect(0.0, 0.0, 10.0, 10.0), mid));
    let Some(mut r) = renderer(false) else { return };
    let img = r
        .render(&list, SIZE, 1.25, BACKGROUND, Some(&mut text))
        .expect("render");
    assert!(img.rgba.chunks(4).all(is_background_slice));
    assert_eq!(r.resource_stats().glyph_cache_entries, 0);
}

fn is_background_slice(p: &[u8]) -> bool {
    is_background([p[0], p[1], p[2], p[3]])
}

#[test]
fn clip_partly_or_fully_outside_the_target_does_not_fail() {
    let _wd = common::watchdog!();
    for scale in SCALES {
        for area in [
            rect(-30.0, -20.0, 60.0, 40.0),
            rect(80.0, 40.0, 100.0, 100.0),
            rect(500.0, 500.0, 10.0, 10.0),
            rect(-1.0e6, -1.0e6, 1.0e7, 1.0e7),
        ] {
            let mut content = DisplayList::new();
            fill(&mut content, rect(-1.0e6, -1.0e6, 1.0e7, 1.0e7), RED);
            let mut list = DisplayList::new();
            list.push_clip(clip(area, content));
            let Some(mut r) = renderer(false) else { return };
            let img = r
                .render(&list, SIZE, scale, BACKGROUND, None)
                .unwrap_or_else(|e| panic!("{area:?} at {scale}: {e}"));
            let target = (0, 0, i64::from(img.width), i64::from(img.height));
            let want = intersect(pixels(area, scale), target);
            assert_only_inside(&img, want, is_red);
        }
    }
}
