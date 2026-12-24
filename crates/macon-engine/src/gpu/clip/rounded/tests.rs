//! Test T02, T03, T16, T18 của WP-CLIP: hộp ngoài phủ mặt nạ, bỏ hình thừa không đổi pixel nào, miền số và giới hạn
//! buffer. Bảng ca lấy từ `changes/WP-CLIP-model/model.py`; mặt nạ `f64` của `graphics/clip_ref.rs`, mặt nạ `f32` mô
//! phỏng thứ tự phép tính của `rect.wgsl`.

use super::*;
use crate::damage::model::Rng;
use crate::geometry::{Point, Size};
use crate::graphics::clip_ref::ShapePx;

const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];
/// Không cắt gì.
const ALL: PixelRect = PixelRect::new(i64::MIN, i64::MIN, i64::MAX, i64::MAX);

fn px([x, y, w, h, r]: [f32; 5]) -> ClipPx {
    ClipPx { x, y, w, h, r }
}

fn from_dp([x, y, w, h, r]: [f32; 5], scale: f32) -> ClipPx {
    clip_px(&Rect::new(Point::new(x, y), Size::new(w, h)), r, scale)
}

/// Đổi vai hai trục.
fn swap([x, y, w, h, r]: [f32; 5]) -> [f32; 5] {
    [y, x, h, w, r]
}

fn swap_box(b: [i64; 4]) -> [i64; 4] {
    [b[1], b[0], b[3], b[2]]
}

fn edges(r: PixelRect) -> [i64; 4] {
    [r.x0, r.y0, r.x1, r.y1]
}

/// Mặt nạ `f64` tại tâm pixel `(x, y)`.
fn mask64(s: &ClipPx, x: i64, y: i64) -> f64 {
    let [sx, sy, w, h, r] = [s.x, s.y, s.w, s.h, s.r].map(f64::from);
    ShapePx {
        x: sx,
        y: sy,
        w,
        h,
        r,
    }
    .mask([x as f64 + 0.5, y as f64 + 0.5])
}

/// Mặt nạ `f32` tại tâm pixel `(x, y)`, làm tròn sau từng phép tính theo thứ tự của `rect.wgsl`.
fn mask32(s: &ClipPx, x: i64, y: i64) -> f32 {
    let axis = |p: i64, start: f32, size: f32| {
        let half = size * 0.5;
        ((p as f32 + 0.5) - (start + half)).abs() - half + s.r
    };
    let (qx, qy) = (axis(x, s.x, s.w), axis(y, s.y, s.h));
    let (ax, ay) = (qx.max(0.0), qy.max(0.0));
    let d = (ax * ax + ay * ay).sqrt() + qx.max(qy).min(0.0) - s.r;
    (0.5 - d).clamp(0.0, 1.0)
}

fn random_shape(rng: &mut Rng) -> [f32; 5] {
    let (x, y) = (rng.range(-2.0, 12.0), rng.range(-2.0, 12.0));
    let (w, h) = (rng.range(3.0, 24.0), rng.range(3.0, 24.0));
    let half = w.min(h) / 2.0;
    let r = [0.0, rng.range(0.0, half), half][rng.below(3)];
    [x, y, w, h, r]
}

/// Vào một nhóm bo góc từ ngoài cùng.
fn enter(shape: ClipPx, scissor: PixelRect) -> (PixelRect, ClipSet) {
    ClipSet::default()
        .enter_rounded(scissor, shape)
        .expect("giao không rỗng")
}

/// T02.
#[test]
fn rounded_clip_outer_box_covers_the_mask() {
    let mut rng = Rng::new(0x0c11_b002);
    for n in 0..1000 {
        let shape = from_dp(random_shape(&mut rng), SCALES[n % 4]);
        assert!(shape.w > 0.0, "hình rỗng: kiểm không có nghĩa");
        let b = shape.outer_box();
        let mut inside = false;
        for y in b.y0 - 2..b.y1 + 2 {
            for x in b.x0 - 2..b.x1 + 2 {
                if (b.x0..b.x1).contains(&x) && (b.y0..b.y1).contains(&y) {
                    inside |= mask64(&shape, x, y) > 0.0;
                    continue;
                }
                assert_eq!(mask64(&shape, x, y), 0.0, "{shape:?} ({x}, {y})");
                assert!(mask32(&shape, x, y) < 1.0 / 64.0, "{shape:?} ({x}, {y})");
            }
        }
        assert!(inside, "{shape:?}: hộp không chứa hình");
    }
    // Ca biên: `x + w` nguyên nhưng `x + w/2` bị làm tròn, nên `f32` cho số dương ngay ngoài hộp.
    let leaks = [
        (
            [-12207.869, 0.0, 32767.87, 10.0, 0.0],
            (20560, 5),
            2f32.powi(-10),
        ),
        (
            [-5268.19, 0.0, 8191.19, 10.0, 0.0],
            (2923, 5),
            2f32.powi(-12),
        ),
        (
            [4.0, 4.0, 32763.994, 32763.994, 0.0],
            (3, 8),
            2f32.powi(-10),
        ),
    ];
    for (shape, (x, y), want) in leaks {
        for (shape, x, y) in [(shape, x, y), (swap(shape), y, x)] {
            let shape = px(shape);
            let b = shape.outer_box();
            assert!(!((b.x0..b.x1).contains(&x) && (b.y0..b.y1).contains(&y)));
            assert_eq!(mask64(&shape, x, y), 0.0, "{shape:?}");
            assert_eq!(mask32(&shape, x, y), want, "{shape:?}");
        }
    }
    // Cạnh phải cộng bằng `f32` sẽ tròn thành 11.
    let b = from_dp([10.0, 0.0, 1.000_000_1, 10.0, 0.0], 1.0).outer_box();
    assert_eq!(edges(b), [10, 0, 12, 10]);
}

/// T03, phần ngẫu nhiên: hình bị bỏ thì mặt nạ bằng 1 ở mọi pixel của scissor.
#[test]
fn redundant_rounded_clips_are_dropped_exactly() {
    let mut rng = Rng::new(0x0c11_b003);
    let mut dropped = 0;
    for n in 0..4000 {
        let shape = from_dp(random_shape(&mut rng), SCALES[n % 4]);
        let b = shape.outer_box();
        let span = |rng: &mut Rng, lo: i64, hi: i64| {
            let start = lo + rng.below((hi - lo) as usize) as i64;
            (start, start + 1 + rng.below((hi - start) as usize) as i64)
        };
        let (x0, x1) = span(&mut rng, b.x0, b.x1);
        let (y0, y1) = span(&mut rng, b.y0, b.y1);
        let inner = PixelRect::new(x0, y0, x1, y1);
        // Nhóm chữ nhật bên trong nhóm bo góc, và thứ tự ngược lại, cho cùng kết quả.
        let (outer, set) = enter(shape, ALL);
        let (scissor, set) = set.enter_rect(outer, inner).expect("giao");
        let (same, other) = enter(shape, inner);
        assert_eq!((scissor, set.key()), (same, other.key()));
        assert_eq!(scissor, inner);
        if set.shapes().is_empty() {
            dropped += 1;
            for y in y0..y1 {
                for x in x0..x1 {
                    assert_eq!(mask32(&shape, x, y), 1.0, "{shape:?} {inner:?}");
                }
            }
        }
    }
    assert!(
        (200..3800).contains(&dropped),
        "{dropped} ca bỏ: kiểm không có nghĩa"
    );
}

/// T03, phần trên lưới: hình là đúng một scissor thì không có bản ghi, và scissor bằng scissor của `Rect`.
#[test]
fn on_grid_square_clips_need_no_record() {
    for (dp, scale, records) in [
        ([0.0, 0.0, 10.0, 10.0, 0.0], 1.0, 0),
        ([0.8, 0.0, 8.0, 8.0, 0.0], 1.25, 0),
        ([0.25, 0.0, 10.0, 10.0, 0.0], 1.0, 1),
        ([0.0, 0.0, 10.0, 10.0, 2.0], 1.0, 1),
        ([10.0, 0.0, 1.000_000_1, 10.0, 0.0], 1.0, 1),
    ] {
        let shape = from_dp(dp, scale);
        let (scissor, set) = enter(shape, ALL);
        assert_eq!(set.shapes().len(), records, "{dp:?} ở {scale}");
        let mut list = ClipRecords::default();
        let id = list.push(set, u64::MAX).expect("trong giới hạn");
        assert_eq!(
            (list.sets.len(), id == ClipSetId::NONE),
            (records, records == 0)
        );
        if records == 0 {
            let rect = Rect::new(Point::new(dp[0], dp[1]), Size::new(dp[2], dp[3]));
            assert_eq!(scissor, PixelRect::from_clip(&rect, scale), "{dp:?}");
        }
    }
}

/// Nhóm lồng: tập giữ thứ tự ngoài vào trong, giao rỗng bỏ cả nhóm, tập không vượt trần.
#[test]
fn nested_rounded_clips_accumulate_up_to_the_limit() {
    let shape = |r: f32| px([0.0, 0.0, 40.0, 40.0, r]);
    let (mut scissor, mut set) = (ALL, ClipSet::default());
    for n in 1..=MAX_ROUNDED_CLIP_DEPTH {
        (scissor, set) = set.enter_rounded(scissor, shape(n as f32)).expect("giao");
        let radii: Vec<f32> = set.shapes().iter().map(|s| s.r).collect();
        let want: Vec<f32> = (1..=n).map(|r| r as f32).collect();
        assert_eq!(radii, want);
    }
    assert_eq!(edges(scissor), [0, 0, 40, 40]);
    let away = PixelRect::new(50, 0, 60, 10);
    assert!(set.enter_rect(scissor, away).is_none());
    assert!(ClipSet::default().enter_rounded(away, shape(3.0)).is_none());
}

/// T16: ngoài miền số thì chỉ còn hộp ngoài; đúng giới hạn vẫn trong miền.
#[test]
fn rounded_clips_outside_the_domain_use_the_box() {
    let up = 2f32.powi(-8); // bước `f32` ngay trên 2^15
    let d = 32768.0;
    let far = 2f32.powi(24);
    let cases: [([f32; 5], f32, [i64; 4], usize); 12] = [
        ([10.0, 0.0, 1.000_000_1, 10.0, 0.0], 1.0, [10, 0, 12, 10], 1),
        ([0.8, 0.0, 8.0, 8.0, 0.0], 1.25, [1, 0, 11, 10], 0),
        (
            [far, 0.0, 1.0, 10.0, 0.0],
            1.0,
            [1 << 24, 0, (1 << 24) + 1, 10],
            0,
        ),
        ([0.0, 0.0, 10.0, 10.0, 2.0], 1.0, [0, 0, 10, 10], 1),
        ([-d, 0.5, d, 10.0, 0.0], 1.0, [-32768, 0, 0, 11], 1),
        (
            [d - 10.0, 0.5, 10.0, 10.0, 0.0],
            1.0,
            [32758, 0, 32768, 11],
            1,
        ),
        (
            [-d - up, 0.5, 100.0, 10.0, 0.0],
            1.0,
            [-32769, 0, -32668, 11],
            0,
        ),
        (
            [-20000.0, 0.5, 40000.0, 10.0, 2.0],
            1.0,
            [-20000, 0, 20000, 11],
            0,
        ),
        (
            [32767.0, 0.5, 1.001, 10.0, 0.0],
            1.0,
            [32767, 0, 32769, 11],
            0,
        ),
        (
            [16383.5, 0.0, 0.5, 10.0, 2.0],
            2.0,
            [32767, 0, 32768, 20],
            1,
        ),
        (
            [16384.5, 0.0, 10.0, 10.0, 2.0],
            2.0,
            [32769, 0, 32789, 20],
            0,
        ),
        ([-3e38, 0.0, 3e38, 10.0, 2.0], 2.0, [i64::MIN, 0, 0, 20], 0),
    ];
    for (dp, scale, want, records) in cases {
        for (dp, want) in [(dp, want), (swap(dp), swap_box(want))] {
            let (scissor, set) = enter(from_dp(dp, scale), ALL);
            assert_eq!(edges(scissor), want, "{dp:?} ở {scale}");
            assert_eq!(set.shapes().len(), records, "{dp:?} ở {scale}");
        }
    }
}

/// Bản ghi của một target có gốc ghi hình đã trừ gốc, cỡ và bán kính giữ nguyên; gốc 0 ghi đúng từng bit, kể cả `-0`.
#[test]
fn records_are_written_relative_to_the_target_origin() {
    let written = |origin, x: f32, y: f32| {
        let set = enter(px([x, y, 40.0, 30.0, 9.0]), ALL).1;
        let mut records = ClipRecords::at(origin);
        records.push(set, u64::MAX).expect("trong giới hạn");
        let (_, bytes) = records.parts().next().expect("một bản ghi");
        let word = |i: usize| f32::from_ne_bytes(bytes[4 * i..4 * i + 4].try_into().expect("4 B"));
        let radius = word(4 * MAX_ROUNDED_CLIP_DEPTH);
        [word(0), word(1), word(2), word(3), radius].map(f32::to_bits)
    };
    let bits = |v: [f32; 5]| v.map(f32::to_bits);
    assert_eq!(
        written((20, 15), 35.25, 27.5),
        bits([15.25, 12.5, 40.0, 30.0, 9.0])
    );
    assert_eq!(
        written((0, 0), -0.0, 27.3),
        bits([-0.0, 27.3, 40.0, 30.0, 9.0])
    );
}

/// Bản ghi liền trước có cùng giá trị thì dùng lại; khác một bit thì bản ghi mới.
#[test]
fn equal_neighbour_sets_share_a_record() {
    let set = |x: f32| enter(px([x, 0.0, 10.0, 10.0, 2.0]), ALL).1;
    let mut list = ClipRecords::default();
    let mut push = |x: f32| list.push(set(x), u64::MAX).expect("trong giới hạn");
    let (a, again, b, back) = (push(0.0), push(0.0), push(-0.0), push(0.0));
    assert_eq!(a, again);
    assert!(a != b && b != back && a != back && a != ClipSetId::NONE);
    assert_eq!(list.sets.len(), 3);
    let mut full = ClipRecords::default();
    assert!(full.push(set(0.0), RECORD_STRIDE).is_some());
    assert!(full.push(set(1.0), RECORD_STRIDE).is_none());
    assert_eq!(full.push(set(0.0), RECORD_STRIDE), Some(a));
    assert_eq!(full.sets.len(), 1);
}

/// T18: hàm thuần, không cấp phát.
#[test]
fn clip_buffer_limits_are_checked() {
    let max = 10 * RECORD_STRIDE;
    assert!(records_fit(10, max));
    assert!(!records_fit(11, max));
    assert!(!records_fit(10, max - 1));
    // Offset của bản ghi cuối phải vừa `u32`.
    assert!(records_fit(1 << 24, u64::MAX));
    assert!(!records_fit((1 << 24) + 1, u64::MAX));
    // Tích tràn `u64`.
    for records in [u64::MAX / RECORD_STRIDE + 1, 1 << 56, u64::MAX] {
        assert!(!records_fit(records, u64::MAX));
    }
}
