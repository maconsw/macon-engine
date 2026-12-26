//! Test thuần của `damage`: biên quad, diện tích hợp, dãy con tăng dài nhất, so phần rời, thứ tự ưu tiên
//! và các điều kiện toàn khung mà chỉ bộ vẽ báo được (atlas, primitive bị bỏ). Bảng QĐ-8 với biên thật
//! và mô hình ngẫu nhiên nằm ở `gpu/damage_tests.rs`.

use super::clips::{limit_after, next_id};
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
    t.begin(env);
    for _ in list.iter() {
        t.leaf(PixelBox::new(0, 0, 10, 10));
    }
    t.finish(list, events)
}

/// Một khung có đúng một segment `segment` (nội dung là một lệnh có biên `ink` khi phải ghi). Trả
/// `(damage, nhánh có được dùng lại không)`.
fn segment_frame(
    t: &mut DamageTracker,
    segment: &SegmentPrimitive,
    ink: Option<PixelBox>,
    events: FrameEvents,
) -> (Damage, bool) {
    let mut list = DisplayList::new();
    list.push_segment(segment.clone());
    t.begin(env((100, 100)));
    // Clip thật như bộ vẽ đưa (luôn nằm trong đích).
    let recorded = t.enter(segment, bx(0, 0, 100, 100), ClipShapeId::NONE);
    if recorded {
        t.leaf(ink);
        t.leave();
    }
    (t.finish(&list, events), !recorded)
}

/// Nhánh ghi ở khung có primitive bị bỏ (ngân sách) có thể thiếu biên của phần bị bỏ, nên KHÔNG được
/// dùng lại ở khung sau, kể cả khi nội dung cùng con trỏ: khung sau ghi lại biên thật. Với đột biến
/// "dùng lại vô điều kiện", biên thiếu lọt sang khung sau và damage của lần đổi kế tiếp không phủ vùng
/// cũ.
#[test]
fn branches_recorded_in_a_dropped_frame_are_never_reused() {
    let rect_list = |x: f32| {
        let mut l = DisplayList::new();
        l.push_rect(rect(x));
        l
    };
    let old_box = bx(10, 10, 30, 30);
    let new_box = bx(60, 10, 80, 30);
    let run = || {
        let none = FrameEvents::default();
        let dropped = FrameEvents {
            atlas: false,
            dropped: true,
        };
        let mut t = DamageTracker::default();
        let a = SegmentPrimitive::new(SegmentKey(1), rect_list(0.0));
        let b = SegmentPrimitive::new(SegmentKey(1), rect_list(1.0));
        let c = SegmentPrimitive::new(SegmentKey(1), rect_list(2.0));
        let (d, _) = segment_frame(&mut t, &a, Some(bx(0, 0, 5, 5)), none);
        assert_eq!(d.full, Some(FullReason::First));
        // Khung có primitive bị bỏ: nội dung mới `b` được ghi nhưng lệnh của nó bị bỏ (không biên).
        let (d, reused) = segment_frame(&mut t, &b, None, dropped);
        assert_eq!((d.full, reused), (Some(FullReason::Dropped), false));
        // Cùng `b`, không còn bỏ: toàn khung, và nhánh phải được ghi lại (biên thật).
        let (d, reused) = segment_frame(&mut t, &b, Some(old_box), none);
        assert_eq!(d.full, Some(FullReason::PreviousDropped));
        let reused_after_drop = reused;
        // Cùng `b` lần nữa: lần này được dùng lại, không damage.
        let (d, reused) = segment_frame(&mut t, &b, Some(old_box), none);
        assert_eq!((d.full, d.px, reused), (None, 0, true));
        // Đổi nội dung: damage = biên cũ ∪ biên mới.
        let (d, _) = segment_frame(&mut t, &c, Some(new_box), none);
        (reused_after_drop, d)
    };
    let (reused_after_drop, d) = run();
    assert!(
        !reused_after_drop,
        "nhánh của khung bỏ primitive bị dùng lại"
    );
    assert_eq!(d.full, None);
    assert_eq!(d.rects, vec![old_box, new_box]);
    let _m = MutationGuard::set(Mutation::ReuseUnconditionally);
    let (reused_after_drop, d) = run();
    assert!(reused_after_drop);
    assert_eq!(
        d.rects,
        vec![new_box],
        "đột biến: biên thiếu lọt sang khung sau"
    );
}

/// Clip nén trong mục `Child`: clip không nén được (toạ độ âm, vượt `u32`, vd. `EVERYTHING`) không bao
/// giờ bằng clip nào, kể cả chính nó: nhánh không được dùng lại và phép so tính như khác clip (cả nhánh,
/// cũ ∪ mới), tức thận trọng chứ không sai.
#[test]
fn unpackable_clips_never_match() {
    let c = pack_clip(bx(1, 2, 30, 40), ClipShapeId::NONE);
    assert!(same_clip(c, c));
    assert!(!same_clip(
        c,
        pack_clip(bx(1, 2, 30, 41), ClipShapeId::NONE)
    ));
    let everything = pack_clip(PixelBox::EVERYTHING, ClipShapeId::NONE);
    assert_eq!(everything, UNMATCHED_CLIP);
    assert!(!same_clip(everything, everything));
    let negative = pack_clip(bx(-1, 0, 5, 5), ClipShapeId::NONE);
    assert!(!same_clip(negative, negative));
    let mut content = DisplayList::new();
    content.push_rect(rect(0.0));
    let segment = SegmentPrimitive::new(SegmentKey(1), content);
    let mut list = DisplayList::new();
    list.push_segment(segment.clone());
    let ink = bx(10, 10, 30, 30);
    let mut t = DamageTracker::default();
    let mut damages = Vec::new();
    for _ in 0..2 {
        t.begin(env((100, 100)));
        assert!(
            t.enter(&segment, PixelBox::EVERYTHING, ClipShapeId::NONE),
            "không được dùng lại"
        );
        t.leaf(Some(ink));
        t.leave();
        damages.push(t.finish(&list, FrameEvents::default()));
    }
    assert_eq!(
        (damages[1].full, damages[1].rects.clone()),
        (None, vec![ink])
    );
}

/// Tập một hình bo góc 100x100, bán kính `radius`.
fn clip_key(radius: f32) -> ClipKey {
    ClipKey::new([[0.0, 0.0, 100.0, 100.0, radius].map(f32::to_bits)].into_iter())
}

/// Biên của lệnh trong segment của [`shaped_frame`].
const SHAPED_INK: PixelBox = PixelBox {
    x0: 0,
    y0: 0,
    x1: 30,
    y1: 30,
};

/// Một khung có các tập clip `keys` và đúng segment `segment` nằm dưới tập đầu, scissor không đổi. Trả `(damage, nhánh có
/// được dùng lại không, số tập trong bảng sau khung)`.
fn shaped_frame(
    t: &mut DamageTracker,
    segment: &SegmentPrimitive,
    keys: impl Iterator<Item = ClipKey>,
) -> (Damage, bool, usize) {
    let mut list = DisplayList::new();
    list.push_segment(segment.clone());
    t.begin(env((100, 100)));
    let ids: Vec<_> = keys.map(|k| t.clip_shape(k).expect("còn số")).collect();
    let recorded = t.enter(segment, bx(0, 0, 100, 100), ids[0]);
    if recorded {
        t.leaf(Some(SHAPED_INK));
        t.leave();
    }
    let damage = t.finish(&list, FrameEvents::default());
    (damage, !recorded, t.clips.len())
}

fn shaped_segment() -> SegmentPrimitive {
    let mut content = DisplayList::new();
    content.push_rect(rect(0.0));
    SegmentPrimitive::new(SegmentKey(1), content)
}

/// Cùng nội dung, cùng scissor, khác bán kính: không dùng lại nhánh và damage là cả nhánh.
#[test]
fn a_clip_shape_change_damages_an_unchanged_segment() {
    let segment = shaped_segment();
    let mut t = DamageTracker::default();
    let mut frame = |radius: f32| {
        let (d, reused, _) = shaped_frame(&mut t, &segment, [clip_key(radius)].into_iter());
        (d.full, d.rects, reused)
    };
    assert_eq!(frame(4.0).0, Some(FullReason::First));
    assert_eq!(frame(4.0), (None, vec![], true));
    assert_eq!(frame(8.0), (None, vec![SHAPED_INK], false));
    assert_eq!(frame(8.0), (None, vec![], true));
    // Trở lại giá trị cũ: vẫn là đổi so với khung trước.
    assert_eq!(frame(4.0), (None, vec![SHAPED_INK], false));
}

/// T05: bảng chỉ bị xoá ở đầu khung, và khung đó vẽ toàn bộ.
#[test]
fn clip_interner_reset_forces_a_full_frame() {
    let segment = shaped_segment();
    let keys = |n: usize| (0..n).map(|i| clip_key(i as f32));
    let mut t = DamageTracker::default();
    let mut frame = |n: usize| {
        let (d, _, len) = shaped_frame(&mut t, &segment, keys(n));
        (d.full, d.px, len)
    };
    assert_eq!(frame(1), (Some(FullReason::First), 10_000, 1));
    assert_eq!(frame(1023), (None, 0, 1023));
    // Vượt ngưỡng giữa khung: chưa xoá, damage bình thường.
    assert_eq!(frame(1025), (None, 0, 1025));
    assert_eq!(frame(2), (Some(FullReason::First), 10_000, 2));
    assert_eq!(frame(2), (None, 0, 2));

    // Cảnh tĩnh nhiều hơn ngưỡng nhỏ nhất: không khung nào sau khung đầu phải vẽ toàn khung.
    let mut t = DamageTracker::default();
    for n in 0..10 {
        let (d, _, len) = shaped_frame(&mut t, &segment, keys(1100));
        assert_eq!((d.full.is_some(), len), (n == 0, 1100), "khung {n}");
    }
}

/// T05: danh tính so đủ bit, và số không tràn.
#[test]
fn clip_shape_ids_compare_bits_and_never_wrap() {
    let mut t = DamageTracker::default();
    t.begin(env((100, 100)));
    let mut id = |radius: f32| t.clip_shape(clip_key(radius)).expect("còn số");
    let (zero, negative, again) = (id(0.0), id(-0.0), id(0.0));
    assert_eq!(zero, again);
    assert!(zero != negative && zero != ClipShapeId::NONE && negative != ClipShapeId::NONE);

    let max = u32::MAX as usize;
    assert_eq!(next_id(0), Some(1));
    assert_eq!(next_id(max - 1), Some(u32::MAX));
    assert_eq!(next_id(max), None);
    assert_eq!((limit_after(0), limit_after(512)), (1024, 1024));
    assert_eq!(limit_after(1100), 2200);
    assert_eq!(limit_after(1 << 31), u32::MAX);
    assert_eq!(limit_after(usize::MAX), u32::MAX);
}

/// Đặt đột biến cho luồng này tới khi bị huỷ.
struct MutationGuard;

impl MutationGuard {
    fn set(mutation: Mutation) -> Self {
        MUTATION.with(|m| m.set(mutation));
        Self
    }
}

impl Drop for MutationGuard {
    fn drop(&mut self) {
        MUTATION.with(|m| m.set(Mutation::None));
    }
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

/// WP-IMG D4, P4 (I24): 100.000 ảnh, 1.000 texture xen kẽ; một texture đổi thì `finish` chỉ đọc đúng 100 mục của nó, và damage
/// là đúng 100 hộp đó. Đánh dấu lặp lại hay đánh dấu texture không hiện không thêm việc.
#[test]
fn texture_change_lookup_visits_only_its_quads() {
    const IMAGES: usize = 100_000;
    const TEXTURES: usize = 1_000;
    let area = |i: usize| {
        let (x, y) = ((i % 400) as i64 * 4, (i / 400) as i64 * 4);
        bx(x, y, x + 2, y + 2)
    };
    let mut t = DamageTracker::default();
    let mut frame = |changed: &[u32]| {
        for &texture in changed {
            t.texture_changed(TextureHandle::fake(texture));
        }
        super::images::ENTRIES_READ.with(|n| n.set(0));
        t.begin(env((1600, 1000)));
        for i in 0..IMAGES {
            t.image(TextureHandle::fake((i % TEXTURES) as u32), area(i));
        }
        let damage = t.finish(&DisplayList::new(), FrameEvents::default());
        (
            damage,
            super::images::ENTRIES_READ.with(std::cell::Cell::get),
        )
    };
    assert_eq!(frame(&[]).0.full, Some(FullReason::First));
    let (damage, read) = frame(&[7, 7, 7, TEXTURES as u32 + 1]);
    assert_eq!((damage.full, damage.resource_rects, read), (None, 100, 100));
    let mut want: Vec<PixelBox> = (0..IMAGES).skip(7).step_by(TEXTURES).map(area).collect();
    want.sort_unstable();
    assert_eq!(damage.raw, want);
    // Dấu đã dùng thì hết.
    let (damage, read) = frame(&[]);
    assert_eq!((damage.px, damage.resource_rects, read), (0, 0, 0));
}

/// Ảnh liền nhau cùng texture và cùng hộp (nhiều ảnh trong một viewport) là một vùng; hai texture chung một hộp cũng là một.
#[test]
fn images_sharing_one_area_count_once() {
    let mut t = DamageTracker::default();
    let block = bx(4, 4, 20, 20);
    let frame = |t: &mut DamageTracker| {
        t.begin(env((32, 32)));
        for texture in [0, 0, 1, 0, 1] {
            t.image(TextureHandle::fake(texture), block);
        }
        t.finish(&DisplayList::new(), FrameEvents::default())
    };
    frame(&mut t);
    t.texture_changed(TextureHandle::fake(0));
    t.texture_changed(TextureHandle::fake(1));
    let damage = frame(&mut t);
    assert_eq!((damage.raw, damage.resource_rects), (vec![block], 1));
}

/// Phép cắt sớm chỉ bỏ quad mà [`quad_box`] cũng coi là không chạm `clip`, và bỏ mọi quad cách `clip` từ hai pixel. Nếu không thì
/// bộ vẽ bỏ một hình mà damage nói là có vẽ, hoặc không cắt được gì.
#[test]
fn a_quad_that_misses_the_clip_has_no_box() {
    let clip = PixelBox::new(10, 20, 40, 50).unwrap();
    let steps = || (-40..=160).map(|i| i as f32 * 0.5);
    let (mut missed, mut kept) = (0, 0);
    for x in steps() {
        for y in steps() {
            for size in [0.25_f32, 3.0, 200.0] {
                let quad = [x, y, size, size];
                let far = x + size <= 8.0 || x >= 42.0 || y + size <= 18.0 || y >= 52.0;
                if quad_misses(quad, clip) {
                    missed += 1;
                    assert_eq!(quad_box(quad, clip), None, "{quad:?}");
                } else {
                    kept += 1;
                    assert!(!far, "{quad:?}");
                }
            }
        }
    }
    assert!(missed > 0 && kept > 0);
    for quad in [
        [f32::NAN, 0.0, 1.0, 1.0],
        [f32::INFINITY, 0.0, 1.0, 1.0],
        [f32::NEG_INFINITY, 0.0, 1.0, 1.0],
        [0.0, 0.0, f32::NAN, 1.0],
    ] {
        assert!(!quad_misses(quad, clip), "{quad:?}");
        assert_eq!(quad_box(quad, clip), Some(clip));
    }
}
