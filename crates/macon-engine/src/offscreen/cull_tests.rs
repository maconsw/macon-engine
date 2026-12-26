//! Hình và chữ nằm hẳn ngoài vùng cắt: không ghi instance, không chiếm ngân sách hay trần stop của phần nhìn thấy, và ảnh
//! không đổi một pixel nào ở mép.

use super::*;
use crate::display_list::{ClipGroup, ClipShape, RectPrimitive, TextPrimitive};
use crate::geometry::{Point, Rect};
use crate::graphics::gradient::{GradientStop, LinearGradient, Paint, Spread};
use crate::resource::{BYTES_PER_QUAD, ResourceBudget};
use crate::text::TextStyle;

const LATIN: &[u8] = include_bytes!("../../tests/fonts/BeVietnamPro-Regular.ttf");
const SIDE: f32 = 32.0;
const SIZE: Size = Size::new(SIDE, SIDE);
const INK: Color = Color::rgb(0.9, 0.2, 0.1);
const QUAD: u64 = BYTES_PER_QUAD as u64;
/// Trần stop của một khung (`gpu/paint.rs`).
const FRAME_STOPS: usize = 65_536;

fn renderer() -> Option<OffscreenRenderer> {
    let config = OffscreenConfig::new()
        .with_prefer_software(true)
        .with_profile_level(ProfileLevel::Counters);
    match OffscreenRenderer::new(config) {
        Ok(renderer) => Some(renderer),
        Err(e @ Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
            eprintln!("SKIPPED: {e}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

fn square(x: f32, y: f32) -> RectPrimitive {
    RectPrimitive::new(Rect::new(Point::new(x, y), Size::new(8.0, 8.0)), INK)
}

fn gradient(seed: usize, stops: usize) -> Paint {
    // Điểm cuối theo `seed`: mỗi gradient một bản ghi riêng, không dùng chung.
    let end = Point::new(60.0 + seed as f32, 0.0);
    gradient_between(Point::default(), end, stops)
}

fn gradient_between(start: Point, end: Point, stops: usize) -> Paint {
    let stops = (0..stops)
        .map(|s| {
            let f = s as f32 / (stops - 1) as f32;
            GradientStop::new(f, Color::rgb(f, 0.5, 1.0 - f))
        })
        .collect();
    Paint::Linear(LinearGradient::new(start, end, stops, Spread::Clamp).unwrap())
}

/// Tám chỗ quanh khung, cách mép ít nhất 10 px.
const AROUND: [(f32, f32); 8] = [
    (-20.0, 4.0),
    (SIDE + 10.0, 4.0),
    (4.0, -20.0),
    (4.0, SIDE + 10.0),
    (-20.0, -20.0),
    (SIDE + 10.0, SIDE + 10.0),
    (-1.0e9, 4.0),
    (4.0, 1.0e9),
];

#[test]
fn shapes_outside_the_view_write_no_instance() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let mut list = DisplayList::new();
    for (i, (x, y)) in AROUND.into_iter().enumerate() {
        list.push_rect(square(x, y));
        list.push_rect(square(x, y).with_paint(gradient(i, 4)));
    }
    // Trong khung nhưng ngoài nhóm clip.
    let mut inner = DisplayList::new();
    inner.push_rect(square(20.0, 20.0));
    let clip = ClipShape::Rect(Rect::new(Point::default(), Size::new(10.0, 10.0)));
    list.push_clip(ClipGroup::new(clip, inner).unwrap());
    list.push_rect(square(4.0, 4.0));
    r.render(&list, SIZE, 1.0, Color::WHITE, None).unwrap();
    let stats = r.last_frame_stats();
    assert_eq!(stats.instance_bytes, QUAD);
    assert_eq!(stats.primitives, 2 * AROUND.len() as u64 + 3);
    let d = r.resource_stats().diagnostics;
    assert_eq!(
        (d.rects_dropped, d.effects_skipped, d.over_budget),
        (0, 0, 0)
    );
}

#[test]
fn shapes_outside_the_view_take_no_budget_from_visible_ones() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    // Atlas mặt nạ 4 MiB, còn 1 MiB cho đích, đọc về và instance; phần ngoài khung cần 2,5 MiB.
    r.set_budget(ResourceBudget::new(5 << 20, 64 << 20));
    let mut list = DisplayList::new();
    for i in 0..40_000 {
        list.push_rect(square(4.0, 100.0 + i as f32 * 10.0));
    }
    list.push_rect(square(4.0, 4.0));
    let image = r.render(&list, SIZE, 1.0, Color::WHITE, None).unwrap();
    assert_ne!(image.pixel(8, 8), [255; 4]);
}

#[test]
fn gradients_outside_the_view_take_no_stops_from_visible_ones() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let mut list = DisplayList::new();
    for i in 0..=FRAME_STOPS / 32 {
        list.push_rect(square(4.0, 100.0).with_paint(gradient(i, 32)));
    }
    list.push_rect(square(4.0, 4.0).with_paint(gradient(1_000_000, 4)));
    r.render(&list, SIZE, 1.0, Color::WHITE, None).unwrap();
    assert_eq!(r.resource_stats().diagnostics.effects_skipped, 0);
}

/// Chữ ngoài khung không ghi quad nào; chữ vắt qua mép chỉ ghi các glyph chạm khung, và phần nhìn thấy không đổi.
#[test]
fn glyphs_outside_the_view_write_no_instance() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let mut system = TextSystem::with_font_data(LATIN.to_vec()).unwrap();
    let mut draw = |origins: &[(f32, f32)]| {
        let mut list = DisplayList::new();
        for &(x, y) in origins {
            let origin = Point::new(x, y);
            list.push_text(TextPrimitive::new(
                origin,
                "MMMMMMMMMM",
                Color::BLACK,
                TextStyle::new(12.0),
            ));
        }
        let image = r
            .render(&list, SIZE, 1.0, Color::WHITE, Some(&mut system))
            .unwrap();
        (image, r.last_frame_stats().instance_bytes)
    };
    let (_, outside) = draw(&[(4.0, 200.0), (4.0, -200.0), (500.0, 4.0), (-500.0, 4.0)]);
    assert_eq!(outside, 0);
    let (_, across) = draw(&[(4.0, 4.0)]);
    assert!((QUAD..10 * QUAD).contains(&across), "{across}");
}

/// Cảnh có hình, viền, bo góc, gradient và chữ ở mọi vị trí lẻ quanh mép: phần cắt ra từ một khung lớn, nơi không gì
/// nằm ngoài, phải bằng khung nhỏ.
#[test]
fn culling_does_not_change_a_pixel_at_the_edges() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let mut system = TextSystem::with_font_data(LATIN.to_vec()).unwrap();
    // Lệch theo số nguyên pixel ở cả hai scale, nên vị trí con pixel không đổi.
    const SHIFT: f32 = 32.0;
    for scale in [1.0_f32, 1.5] {
        for step in 0..12 {
            // Lẻ 0,1: gốc chữ không rơi đúng nửa pixel, nơi phép làm tròn khác nhau hai phía số 0.
            let near = step as f32 * 0.5 + 0.1;
            for (x, y) in [
                (near - 11.0, 12.0),
                (SIDE + 3.0 - near, 12.0),
                (12.0, near - 11.0),
                (12.0, SIDE + 3.0 - near),
            ] {
                for kind in 0..4 {
                    let mut shot = |shift: f32, side: f32| {
                        let at = Point::new(x + shift, y + shift);
                        let mut list = DisplayList::new();
                        let shape = square(at.x, at.y);
                        match kind {
                            0 => list.push_rect(shape),
                            1 => list.push_rect(shape.rounded(3.0).bordered(1.0, Color::BLACK)),
                            2 => {
                                let end = Point::new(at.x + 8.0, at.y);
                                list.push_rect(shape.with_paint(gradient_between(at, end, 4)));
                            }
                            _ => list.push_text(TextPrimitive::new(
                                at,
                                "Mg",
                                Color::BLACK,
                                TextStyle::new(8.0),
                            )),
                        }
                        r.render(
                            &list,
                            Size::new(side, side),
                            scale,
                            Color::WHITE,
                            Some(&mut system),
                        )
                        .unwrap()
                    };
                    let small = shot(0.0, SIDE);
                    let large = shot(SHIFT, SIDE + 2.0 * SHIFT);
                    let offset = (SHIFT * scale) as u32;
                    for py in 0..small.height {
                        for px in 0..small.width {
                            let (a, b) =
                                (small.pixel(px, py), large.pixel(px + offset, py + offset));
                            let close = a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 2);
                            assert!(close, "{scale} {x} {y} {kind} ({px},{py}): {a:?} {b:?}");
                        }
                    }
                }
            }
        }
    }
}
