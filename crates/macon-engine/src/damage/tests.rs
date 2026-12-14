//! Test thuần của `damage`: biên quad, diện tích hợp, dãy con tăng dài nhất, so phần rời, thứ tự ưu tiên
//! và các điều kiện toàn khung mà chỉ bộ vẽ báo được (atlas, primitive bị bỏ). Bảng QĐ-8 với biên thật
//! và mô hình ngẫu nhiên nằm ở `gpu/damage_tests.rs`.

use super::model::Rng;
use super::*;
use crate::display_list::{ClipGroup, ClipShape, RectPrimitive};
use crate::geometry::{Point, Rect, Size};

fn bx(x0: i64, y0: i64, x1: i64, y1: i64) -> PixelBox {
    PixelBox::new(x0, y0, x1, y1).expect("hình không rỗng")
}

#[test]
fn quad_box_rounds_out_pads_one_pixel_and_clips() {
    let all = PixelBox::EVERYTHING;
    assert_eq!(
        quad_box([10.0, 20.0, 5.0, 4.0], all),
        Some(bx(9, 19, 16, 25))
    );
    assert_eq!(
        quad_box([10.25, 20.75, 5.5, 4.0], all),
        Some(bx(9, 19, 17, 26))
    );
    assert_eq!(
        quad_box([10.0, 20.0, 5.0, 4.0], bx(0, 0, 12, 100)),
        Some(bx(9, 19, 12, 25))
    );
    assert_eq!(quad_box([10.0, 20.0, 5.0, 4.0], bx(0, 0, 9, 100)), None);
    assert_eq!(quad_box([10.0, 20.0, 0.0, 4.0], all), None, "rộng 0");
    assert_eq!(quad_box([10.0, 20.0, -1.0, 4.0], all), None, "rộng âm");
    let clip = bx(3, 4, 50, 60);
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(
            quad_box([bad, 0.0, 1.0, 1.0], clip),
            Some(clip),
            "{bad}: cả clip"
        );
        assert_eq!(
            quad_box([0.0, 0.0, 1.0, bad], clip),
            Some(clip),
            "{bad}: cả clip"
        );
    }
    // Toạ độ rất lớn: ép kiểu bão hoà, không tràn.
    assert!(quad_box([1e30, 1e30, 1e30, 1e30], all).is_some());
}

/// Quad hình chữ nhật nới đúng như `rect.wgsl` (1 px mỗi phía) trước khi `quad_box` nới thêm.
#[test]
fn rect_raster_quad_matches_the_shader_expansion() {
    assert_eq!(
        rect_raster_quad([10.0, 20.0, 5.0, 4.0]),
        [9.0, 19.0, 7.0, 6.0]
    );
    let shader = include_str!("../gpu/rect.wgsl");
    assert!(
        shader.contains("inst.rect.xy - vec2(1.0) + corner * (inst.rect.zw + vec2(2.0))"),
        "rect.wgsl đổi phần nới quad: cập nhật RECT_AA_PX"
    );
    assert_eq!(RECT_AA_PX, 1.0);
}

#[test]
fn glyph_ink_is_the_union_of_padded_glyph_quads() {
    let mut ink = None;
    add_glyph_ink(&mut ink, [10.0, 10.0, 4.0, 6.0]);
    add_glyph_ink(&mut ink, [20.0, 5.0, 3.0, 3.0]);
    add_glyph_ink(&mut ink, [0.0, 0.0, 0.0, 0.0]);
    assert_eq!(ink, Some(bx(9, 4, 24, 17)));
}

fn brute_area(rects: &[PixelBox]) -> u64 {
    let mut count = 0;
    for y in -5..60 {
        for x in -5..60 {
            if rects.iter().any(|r| r.contains(x, y)) {
                count += 1;
            }
        }
    }
    count
}

#[test]
fn union_area_matches_pixel_count() {
    assert_eq!(union_area(&[]), 0);
    assert_eq!(union_area(&[bx(0, 0, 10, 10), bx(0, 0, 10, 10)]), 100);
    assert_eq!(union_area(&[bx(0, 0, 10, 10), bx(5, 5, 15, 15)]), 175);
    let mut rng = Rng::new(7);
    for _ in 0..300 {
        let n = rng.below(12);
        let rects: Vec<PixelBox> = (0..n)
            .filter_map(|_| {
                let x0 = rng.below(40) as i64 - 5;
                let y0 = rng.below(40) as i64 - 5;
                PixelBox::new(x0, y0, x0 + rng.below(20) as i64, y0 + rng.below(20) as i64)
            })
            .collect();
        assert_eq!(union_area(&rects), brute_area(&rects), "{rects:?}");
    }
}

#[test]
fn longest_increasing_marks_a_maximal_increasing_subsequence() {
    assert_eq!(longest_increasing(&[]), Vec::<bool>::new());
    assert_eq!(longest_increasing(&[0, 1, 2]), [true, true, true]);
    let mut rng = Rng::new(3);
    for _ in 0..500 {
        let n = rng.below(9);
        let mut seq: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            seq.swap(i, rng.below(i + 1));
        }
        let keep = longest_increasing(&seq);
        let kept: Vec<usize> = seq
            .iter()
            .zip(&keep)
            .filter(|(_, k)| **k)
            .map(|(v, _)| *v)
            .collect();
        assert!(kept.windows(2).all(|w| w[0] < w[1]), "{seq:?} -> {kept:?}");
        // Dài nhất: so với vét cạn mọi tập con.
        let best = (0u32..1 << n)
            .filter(|mask| {
                let sub: Vec<usize> = (0..n)
                    .filter(|i| mask & (1 << i) != 0)
                    .map(|i| seq[i])
                    .collect();
                sub.windows(2).all(|w| w[0] < w[1])
            })
            .map(u32::count_ones)
            .max()
            .unwrap_or(0);
        assert_eq!(kept.len() as u32, best, "{seq:?}");
    }
}

fn rect(x: f32) -> RectPrimitive {
    RectPrimitive::new(
        Rect::new(Point::new(x, 0.0), Size::new(4.0, 4.0)),
        Color::BLACK,
    )
}

fn clip(content: DisplayList) -> ClipGroup {
    ClipGroup::new(
        ClipShape::Rect(Rect::new(Point::new(0.0, 0.0), Size::new(8.0, 8.0))),
        content,
    )
    .expect("clip")
}

/// Phần rời bỏ qua segment ở mọi tầng clip; khác cấu trúc clip hay khác lệnh lá thì khác.
#[test]
fn loose_eq_ignores_segments_but_not_clips_or_leaves() {
    let seg = |k| SegmentPrimitive::new(SegmentKey(k), DisplayList::new());
    let mut a = DisplayList::new();
    a.push_rect(rect(0.0));
    a.push_segment(seg(1));
    let mut inner = DisplayList::new();
    inner.push_segment(seg(2));
    inner.push_rect(rect(1.0));
    a.push_clip(clip(inner));
    let mut b = DisplayList::new();
    b.push_segment(seg(7));
    b.push_rect(rect(0.0));
    let mut inner = DisplayList::new();
    inner.push_rect(rect(1.0));
    b.push_clip(clip(inner));
    b.push_segment(seg(8));
    assert!(loose_eq(&a, &b));
    assert!(loose_eq(&a, &a.loose_skeleton()));
    let mut c = DisplayList::new();
    c.push_rect(rect(0.0));
    c.push_rect(rect(1.0)); // cùng lá nhưng không nằm trong clip
    assert!(!loose_eq(&a, &c));
    let mut d = a.clone();
    d.push_rect(rect(2.0));
    assert!(!loose_eq(&a, &d));
}

fn env(physical: (u32, u32)) -> FrameEnv {
    FrameEnv::new(physical, 1.0, Color::BLACK, None)
}

/// Một khung không có segment, một hình 10x10 (biên tuỳ ý: test chỉ đọc lý do toàn khung).
fn frame(t: &mut DamageTracker, list: &DisplayList, env: FrameEnv, events: FrameEvents) -> Damage {
    t.begin();
    for _ in list.iter() {
        t.leaf(PixelBox::new(0, 0, 10, 10));
    }
    t.finish(list, env, events)
}

/// Các hàng của bảng QĐ-8 chỉ bộ vẽ báo được (atlas, primitive bị bỏ) và thứ tự ưu tiên của lý do.
#[test]
fn renderer_reported_events_force_full_frames() {
    let mut list = DisplayList::new();
    list.push_rect(rect(0.0));
    let none = FrameEvents::default();
    let mut t = DamageTracker::default();
    assert_eq!(
        frame(&mut t, &list, env((40, 30)), none).full,
        Some(FullReason::First)
    );
    let still = frame(&mut t, &list, env((40, 30)), none);
    assert_eq!((still.full, still.px, still.rects.len()), (None, 0, 0));
    let atlas = FrameEvents {
        atlas: true,
        dropped: false,
    };
    let d = frame(&mut t, &list, env((40, 30)), atlas);
    assert_eq!(
        (d.full, d.px, d.rects.len()),
        (Some(FullReason::Atlas), 1200, 1)
    );
    // Atlas đầy ở khung trước: khung sau cũng toàn khung (ảnh trước thiếu glyph).
    assert_eq!(
        frame(&mut t, &list, env((40, 30)), none).full,
        Some(FullReason::PreviousDropped)
    );
    assert_eq!(frame(&mut t, &list, env((40, 30)), none).full, None);
    let dropped = FrameEvents {
        atlas: false,
        dropped: true,
    };
    assert_eq!(
        frame(&mut t, &list, env((40, 30)), dropped).full,
        Some(FullReason::Dropped)
    );
    assert_eq!(
        frame(&mut t, &list, env((40, 30)), none).full,
        Some(FullReason::PreviousDropped)
    );
    assert_eq!(frame(&mut t, &list, env((40, 30)), none).full, None);
    // Ưu tiên: đổi cỡ đứng trước atlas.
    assert_eq!(
        frame(&mut t, &list, env((41, 30)), atlas).full,
        Some(FullReason::Resized)
    );
    // Mức `Off` bỏ bản ghi: khung ghi kế tiếp là khung đầu.
    t.forget();
    assert_eq!(
        frame(&mut t, &list, env((41, 30)), none).full,
        Some(FullReason::First)
    );
    // Đích cỡ 0: toàn khung nhưng không có hình nào.
    let zero = frame(&mut t, &list, env((0, 30)), none);
    assert_eq!(
        (zero.full, zero.px, zero.rects.len()),
        (Some(FullReason::Resized), 0, 0)
    );
}

/// Đột biến: bỏ từng điều kiện toàn khung thì khung đó đi đường diff (không còn toàn khung).
#[test]
fn ignoring_a_full_condition_is_visible() {
    let mut list = DisplayList::new();
    list.push_rect(rect(0.0));
    for (reason, events) in [
        (
            FullReason::Atlas,
            FrameEvents {
                atlas: true,
                dropped: false,
            },
        ),
        (
            FullReason::Dropped,
            FrameEvents {
                atlas: false,
                dropped: true,
            },
        ),
    ] {
        let mut t = DamageTracker::default();
        frame(&mut t, &list, env((40, 30)), FrameEvents::default());
        MUTATION.with(|m| m.set(Mutation::IgnoreFull(reason)));
        let d = frame(&mut t, &list, env((40, 30)), events);
        MUTATION.with(|m| m.set(Mutation::None));
        assert_eq!(d.full, None, "{reason:?} bị bỏ thì không còn toàn khung");
    }
}
