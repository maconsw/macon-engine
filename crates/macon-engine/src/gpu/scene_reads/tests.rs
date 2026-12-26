//! Đếm tấm nền đọc cảnh: tấm nào được tính, tấm nào không (WP-BACKDROP 3.9; BB-9).

use super::*;
use crate::display_list::layer::{LayerPrimitive, LayerShape};
use crate::display_list::{
    ClipGroup, ClipShape, RectPrimitive, SegmentKey, SegmentPrimitive, ViewportPrimitive,
};
use crate::geometry::{Color, Point, Rect, Size};
use crate::graphics::effect::{BackdropFilter, EffectEntry};

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

/// Lớp hình chữ nhật `at` có một dấu trắng ở góc; không hiệu ứng.
fn marked_layer(at: Rect, opacity: f32, mut content: DisplayList) -> LayerPrimitive {
    let mark = Rect::new(at.origin, Size::new(3.0, 3.0));
    content.push_rect(RectPrimitive::new(mark, Color::WHITE));
    LayerPrimitive::new(content)
        .expect("lớp")
        .with_shape(LayerShape::rounded_rect(at, 0.0).expect("hình"))
        .with_opacity(opacity)
}

/// Lớp thường vẽ đúng ảnh của [`panel`]: nền đặc nằm dưới dấu.
pub(crate) fn plain_layer(at: Rect, opacity: f32) -> LayerPrimitive {
    let mut content = DisplayList::new();
    let color = BackdropFilter::new(4.0).effective_fallback();
    content.push_rect(RectPrimitive::new(at, color));
    marked_layer(at, opacity, content)
}

/// Một tấm nền mờ có một dấu trắng ở góc.
pub(crate) fn panel(at: Rect, opacity: f32) -> LayerPrimitive {
    marked_layer(at, opacity, DisplayList::new())
        .with_effect_entries([EffectEntry::Backdrop(BackdropFilter::new(4.0))])
        .expect("tấm")
}

fn list_of(layer: LayerPrimitive) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_layer(layer);
    list
}

const TARGET: (u32, u32) = (64, 48);

fn count(list: &DisplayList) -> u32 {
    scene_readers(list, 1.0, TARGET)
}

#[test]
fn visible_panels_of_the_root_are_counted() {
    let at = rect(8.0, 8.0, 20.0, 16.0);
    assert_eq!(count(&DisplayList::new()), 0);
    assert_eq!(count(&list_of(plain_layer(at, 1.0))), 0, "lớp thường");
    assert_eq!(count(&list_of(panel(at, 1.0))), 1);
    assert_eq!(count(&list_of(panel(at, 0.01))), 1, "tấm rất mờ");

    let mut list = list_of(panel(at, 1.0));
    list.push_layer(panel(at, 0.5));
    list.push_segment(SegmentPrimitive::new(
        SegmentKey(1),
        list_of(panel(at, 1.0)),
    ));
    let clip = ClipShape::Rect(rect(0.0, 0.0, 12.0, 12.0));
    list.push_clip(ClipGroup::new(clip, list_of(panel(at, 1.0))).expect("clip"));
    assert_eq!(count(&list), 4, "trong segment và nhóm clip");
}

#[test]
fn panels_that_read_nothing_are_not_counted() {
    let at = rect(8.0, 8.0, 20.0, 16.0);
    assert_eq!(count(&list_of(panel(at, 0.0))), 0, "opacity 0");
    for outside in [
        rect(64.0, 8.0, 20.0, 16.0),
        rect(8.0, 48.0, 20.0, 16.0),
        rect(-30.0, 8.0, 20.0, 16.0),
    ] {
        assert_eq!(count(&list_of(panel(outside, 1.0))), 0, "{outside:?}");
    }
    // Lấn vào đích một phần thì được tính.
    assert_eq!(count(&list_of(panel(rect(60.0, 8.0, 20.0, 16.0), 1.0))), 1);

    let clip = ClipShape::Rect(rect(40.0, 0.0, 20.0, 48.0));
    let mut clipped = DisplayList::new();
    clipped.push_clip(ClipGroup::new(clip, list_of(panel(at, 1.0))).expect("clip"));
    assert_eq!(count(&clipped), 0, "ngoài clip");

    let mut viewport = DisplayList::new();
    viewport.push_viewport(ViewportPrimitive::new(
        rect(0.0, 0.0, 40.0, 40.0),
        Color::BLACK,
        list_of(panel(at, 1.0)),
    ));
    assert_eq!(viewport.backdrop_count(), 1, "có tấm, nhưng trong viewport");
    assert_eq!(count(&viewport), 0, "trong viewport");
}

/// Cùng tấm, vị trí ở pixel phụ thuộc `scale`.
#[test]
fn the_scale_moves_a_panel_out_of_the_target() {
    let list = list_of(panel(rect(40.0, 8.0, 20.0, 16.0), 1.0));
    assert_eq!(scene_readers(&list, 1.0, TARGET), 1);
    assert_eq!(scene_readers(&list, 2.0, TARGET), 0);
}
