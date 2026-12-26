//! Nền đặc của tấm nền ở mọi ca lùi (WP-BACKDROP-BASIC 1.2, `bb3`). Ảnh đúng dựng từ hình thường: nền đặc là hình chữ nhật bo góc
//! màu lùi đục nằm dưới nội dung, và opacity áp cho cả nhóm.

use super::*;
use crate::display_list::layer::{LayerPrimitive, LayerShape};
use crate::display_list::{ClipGroup, ClipShape, RectPrimitive, ViewportPrimitive};
use crate::geometry::{Point, Rect};
use crate::gpu::layer_hooks::{self, Deny, Select};
use crate::gpu::{LayerCheck, LayerDenial, LayerRow};
use crate::graphics::effect::{BackdropFilter, EffectEntry};
use crate::profile::{DirectReason, RenderPath};
use crate::resource::ResourceBudget;

const AREA: Size = Size::new(64.0, 48.0);
const TINT: Color = Color {
    r: 0.1,
    g: 0.3,
    b: 0.7,
    a: 0.5,
};

fn renderer() -> Option<OffscreenRenderer> {
    match OffscreenRenderer::new(OffscreenConfig::new().with_prefer_software(true)) {
        Ok(renderer) => Some(renderer),
        Err(e @ Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
            eprintln!("SKIPPED: {e}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

fn filter() -> BackdropFilter {
    let mut filter = BackdropFilter::new(4.0);
    filter.tint = TINT;
    filter
}

fn opaque(color: Color) -> Color {
    Color { a: 1.0, ..color }
}

/// Hai hình chồng nhau trong hộp của tấm: opacity nhóm khác opacity từng hình.
fn content() -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        rect(14.0, 14.0, 12.0, 8.0),
        Color::WHITE,
    ));
    let green = Color::rgb(0.1, 0.8, 0.2);
    list.push_rect(RectPrimitive::new(rect(20.0, 17.0, 14.0, 9.0), green));
    list
}

const AT: Rect = Rect {
    origin: Point { x: 10.0, y: 10.0 },
    size: Size {
        width: 30.0,
        height: 20.0,
    },
};

fn layer(content: DisplayList, at: Rect, radius: f32, opacity: f32) -> LayerPrimitive {
    LayerPrimitive::new(content)
        .expect("lớp")
        .with_shape(LayerShape::rounded_rect(at, radius).expect("hình"))
        .with_opacity(opacity)
}

fn panel(content: DisplayList, at: Rect, radius: f32, opacity: f32) -> LayerPrimitive {
    layer(content, at, radius, opacity)
        .with_effect_entries([EffectEntry::Backdrop(filter())])
        .expect("tấm")
}

fn slab(at: Rect, radius: f32, color: Color) -> RectPrimitive {
    let mut slab = RectPrimitive::new(at, color);
    slab.corner_radius = radius;
    slab
}

/// Lớp thường có nền đặc nằm dưới nội dung.
fn reference(content: &DisplayList, at: Rect, radius: f32, opacity: f32) -> LayerPrimitive {
    let mut inner = DisplayList::new();
    inner.push_rect(slab(at, radius, opaque(TINT)));
    for primitive in content.iter() {
        inner.push(primitive.clone());
    }
    layer(inner, at, radius, opacity)
}

/// Nền có hoạ tiết để thấy tấm có đục không.
fn background() -> DisplayList {
    let mut list = DisplayList::new();
    let colors = [Color::rgb(0.9, 0.2, 0.1), Color::rgb(0.9, 0.9, 0.2)];
    for i in 0..8 {
        let at = rect(8.0 * i as f32, 0.0, 8.0, 48.0);
        list.push_rect(RectPrimitive::new(at, colors[i % 2]));
    }
    list
}

fn over(layers: impl IntoIterator<Item = LayerPrimitive>) -> DisplayList {
    let mut list = background();
    for layer in layers {
        list.push_layer(layer);
    }
    list
}

fn draw(r: &mut OffscreenRenderer, list: &DisplayList, scale: f32) -> (Image, FrameWork) {
    let level = ProfileLevel::Counters;
    let clear = Color::BLACK;
    let (image, work) = r.render_attempt(1, level, list, AREA, scale, clear, None, &Instant::now);
    (image.expect("khung"), work)
}

/// (tấm chiếm hạng, tấm quá hạng, tấm mờ thật).
fn ranks(r: &OffscreenRenderer) -> (u32, u32, u32) {
    let counts = &r.gpu.layer_counts;
    let ranked = counts.backdrop_rank.seen();
    (ranked, counts.backdrop_rank_skipped, counts.backdrops)
}

/// Tấm trơn: đúng hình bo góc, đúng opacity, màu lùi đục dù `tint` trong.
#[test]
fn a_plain_panel_falls_back_to_its_opaque_shape() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    for scale in [1.0, 1.5] {
        for radius in [0.0, 7.0] {
            for opacity in [1.0, 0.5] {
                let what = format!("scale {scale} bo {radius} opacity {opacity}");
                let mut want = background();
                let color = Color { a: opacity, ..TINT };
                want.push_rect(slab(AT, radius, color));
                let (want, _) = draw(&mut r, &want, scale);
                let list = over([panel(DisplayList::new(), AT, radius, opacity)]);
                let (got, work) = draw(&mut r, &list, scale);
                assert!(got.rgba == want.rgba, "{what}");
                assert_eq!(work.effects_skipped, 1, "{what}");
                assert_eq!(ranks(&r), (1, 0, 0), "{what}");
                assert_eq!(r.gpu.layer_counts.culled, 0, "{what}");
            }
        }
    }
}

/// `fallback` thắng `tint`, và alpha của nó cũng bị ép về 1.
#[test]
fn the_fallback_color_is_forced_opaque() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    let color = Color::new(0.8, 0.1, 0.6, 0.3);
    let mut own = filter();
    own.fallback = Some(color);
    let panel = layer(DisplayList::new(), AT, 0.0, 1.0)
        .with_effect_entries([EffectEntry::Backdrop(own)])
        .expect("tấm");
    let (got, _) = draw(&mut r, &over([panel]), 1.0);
    let mut want = background();
    want.push_rect(slab(AT, 0.0, opaque(color)));
    assert!(got.rgba == draw(&mut r, &want, 1.0).0.rgba);
}

/// Nội dung không mất, và opacity áp cho cả nhóm: nền đặc không lộ qua nội dung.
#[test]
fn the_content_of_a_panel_is_drawn_over_the_solid_background() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    for radius in [0.0, 7.0] {
        for opacity in [1.0, 0.5] {
            let content = content();
            let want = over([reference(&content, AT, radius, opacity)]);
            let (want, _) = draw(&mut r, &want, 1.0);
            let (got, work) = draw(&mut r, &over([panel(content, AT, radius, opacity)]), 1.0);
            assert!(got.rgba == want.rgba, "bo {radius} opacity {opacity}");
            assert_eq!(work.effects_skipped, 1);
        }
    }
}

/// Tấm trong nhóm clip, chữ nhật và bo góc.
#[test]
fn a_solid_panel_is_cut_by_its_clip() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    let at = rect(6.0, 6.0, 22.0, 30.0);
    let shapes = [ClipShape::Rect(at), ClipShape::rounded_rect(at, 9.0)];
    for shape in shapes {
        for opacity in [1.0, 0.5] {
            let clipped = |layer| {
                let mut inner = DisplayList::new();
                inner.push_layer(layer);
                let mut list = background();
                list.push_clip(ClipGroup::new(shape.clone(), inner).expect("clip"));
                list
            };
            let want = clipped(reference(&content(), AT, 0.0, opacity));
            let got = clipped(panel(content(), AT, 0.0, opacity));
            let (want, _) = draw(&mut r, &want, 1.0);
            let (got, _) = draw(&mut r, &got, 1.0);
            assert!(got.rgba == want.rgba, "{shape:?} opacity {opacity}");
        }
    }
}

/// Không cấp được `R`: cùng ảnh với khung có `R`.
#[test]
fn a_panel_without_a_scene_is_still_drawn() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    let list = over([panel(content(), AT, 7.0, 1.0)]);
    let (want, work) = draw(&mut r, &list, 1.0);
    assert_eq!(work.render_path, Some(RenderPath::RetainedFull));
    // Ảnh đích, buffer đọc về, và nửa phần của `R`.
    let scene = 64 * 48 * 4;
    let held = r.resource_stats().gpu_bytes_held - r.gpu.retained.bytes();
    r.gpu.acct.budget = ResourceBudget::new(held + 2 * scene + scene / 2, 1 << 30);
    let (got, work) = draw(&mut r, &list, 1.0);
    assert_eq!(work.direct_reason, Some(DirectReason::NoBudget));
    assert!(got.rgba == want.rgba);
    assert_eq!(work.effects_skipped, 1);
}

/// PK-11: chín tấm, tám tấm đầu chiếm hạng, tấm thứ chín lùi vì quá hạng; tấm không thấy không chiếm hạng.
#[test]
fn the_ninth_visible_panel_is_over_the_limit() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    let at = |i: usize| rect(1.0 + 6.0 * i as f32, 4.0 + 3.0 * i as f32, 10.0, 12.0);
    let hidden = [
        panel(DisplayList::new(), AT, 0.0, 0.0),
        panel(DisplayList::new(), rect(70.0, 4.0, 9.0, 9.0), 0.0, 1.0),
    ];
    let panels = (0..9).map(|i| panel(DisplayList::new(), at(i), 3.0, 1.0));
    let list = over(hidden.into_iter().chain(panels));
    let (got, work) = draw(&mut r, &list, 1.0);
    assert_eq!(ranks(&r), (8, 1, 0));
    assert_eq!(work.effects_skipped, 9, "chưa tấm nào mờ thật");
    assert_eq!(r.gpu.layer_counts.culled, 2);
    let mut want = background();
    for i in 0..9 {
        want.push_rect(slab(at(i), 3.0, opaque(TINT)));
    }
    assert!(got.rgba == draw(&mut r, &want, 1.0).0.rgba);
    // Hạng tính lại mỗi khung.
    draw(
        &mut r,
        &over([panel(DisplayList::new(), AT, 0.0, 1.0)]),
        1.0,
    );
    assert_eq!(ranks(&r), (1, 0, 0));
}

/// BB-5: tấm trong nội dung viewport có nền đặc và đủ nội dung, không chiếm hạng, không cần `R`. Opacity nhân vào từng hình.
#[test]
fn a_panel_inside_a_viewport_is_solid_and_takes_no_rank() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    let in_viewport = |inner: DisplayList| {
        let mut list = background();
        let at = rect(4.0, 2.0, 50.0, 40.0);
        list.push_viewport(ViewportPrimitive::new(at, Color::rgb(0.2, 0.2, 0.2), inner));
        list
    };
    for opacity in [1.0, 0.5] {
        for (inner, skipped) in [(DisplayList::new(), 1), (content(), 2)] {
            let what = format!("opacity {opacity}, {skipped}");
            let mut flat = DisplayList::new();
            let fade = |color: Color| Color {
                a: color.a * opacity,
                ..color
            };
            flat.push_rect(slab(AT, 7.0, fade(opaque(TINT))));
            for primitive in inner.iter() {
                let crate::display_list::Primitive::Rect(leaf) = primitive else {
                    unreachable!("nội dung chỉ có hình");
                };
                let mut leaf = leaf.clone();
                leaf.fill = fade(leaf.fill);
                flat.push_rect(leaf);
            }
            let (want, _) = draw(&mut r, &in_viewport(flat), 1.0);
            let mut panels = DisplayList::new();
            panels.push_layer(panel(inner, AT, 7.0, opacity));
            let (got, work) = draw(&mut r, &in_viewport(panels), 1.0);
            assert!(got.rgba == want.rgba, "{what}");
            assert_eq!(ranks(&r), (0, 0, 0), "{what}");
            assert_eq!(work.effects_skipped, skipped, "{what}");
            assert_eq!(r.gpu.layer_counts.nested_skipped, 0, "{what}");
            assert_eq!(r.gpu.retained.bytes(), 0, "{what}");
        }
    }
    let mut hidden = DisplayList::new();
    hidden.push_layer(panel(content(), AT, 0.0, 0.0));
    let (got, work) = draw(&mut r, &in_viewport(hidden), 1.0);
    assert!(got.rgba == draw(&mut r, &in_viewport(DisplayList::new()), 1.0).0.rgba);
    assert_eq!(work.effects_skipped, 0);
}

/// Target của nội dung bị từ chối, trước khi dựng (L5) hay sau khi dựng (L8, phát lại từng lá): nền đặc vẫn nằm dưới nội dung.
/// Đếm một lần lùi cho nền và một cho nội dung. Biên của tấm luôn gồm hộp hình nên L9, L10 (dựng lại) không xảy ra.
#[test]
fn a_panel_whose_content_target_is_refused_keeps_its_background() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    for (check, row) in [
        (LayerCheck::Pre, LayerRow::L5),
        (LayerCheck::Final, LayerRow::L8),
    ] {
        layer_hooks::set_deny(Some(Deny {
            check,
            cause: LayerDenial::Demand,
            select: Select::All,
        }));
        let (want, plain) = draw(&mut r, &over([reference(&content(), AT, 7.0, 0.5)]), 1.0);
        let (got, work) = draw(&mut r, &over([panel(content(), AT, 7.0, 0.5)]), 1.0);
        let rows: Vec<LayerRow> = layer_hooks::records().iter().map(|r| r.row).collect();
        layer_hooks::reset();
        assert_eq!(rows, [row]);
        assert_eq!(
            (plain.effects_skipped, work.effects_skipped),
            (1, 2),
            "{row:?}"
        );
        assert!(got.rgba == want.rgba, "{row:?}");
        assert_eq!(ranks(&r), (1, 0, 0), "{row:?}");
    }
}
