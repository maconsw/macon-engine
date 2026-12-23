//! Test của các hàm thuần làm mờ (WP-BLUR bl2, mục 5 hàng bl2): nhân cắt `⌈4σ'⌉`, trọng số, bảng `reach` của 3.3 và
//! tầm theo bậc so với mô hình vết vét cạn (phụ lục A.1 (1), (2)). Kỳ vọng viết bằng số hoặc tính bằng số nguyên độc
//! lập, không qua hàm đang kiểm.

use super::footprint::extents;
use super::*;
use crate::graphics::blur_ref;

/// `K = ⌈4σ'⌉`, σ' = σ_px / d (Q-B2), bậc gốc `d_σ` (QĐ-8) và bậc sau khi hạ, ca tay. Cắt ở `3σ'` (PB-1) cho số
/// khác ở mọi ca có `σ' >= 1/3` (vd. σ 8 px `d = 1`: 24 thay 32).
#[test]
fn blur_kernel_cut_4_sigma() {
    // (σ_px, d, K)
    let cases: [(f32, u32, u32); 13] = [
        (0.25, 1, 1),  // ⌈1⌉ (C-B18: nhân 3 mẫu ở ngưỡng)
        (0.3, 1, 2),   // ⌈1,2⌉
        (1.0, 1, 4),   // ⌈4⌉
        (2.0, 1, 8),   // ⌈8⌉
        (8.0, 1, 32),  // ⌈32⌉; `3σ'` cho 24
        (8.5, 2, 17),  // σ' 4,25
        (9.5, 2, 19),  // σ' 4,75
        (12.0, 2, 24), // σ' 6
        (20.0, 4, 20), // σ' 5
        (2.0, 8, 1),   // σ' 0,25: bậc ép thô
        (64.0, 8, 32), // σ' 8
        (100.0, 8, 50),
        (256.0, 8, MAX_KERNEL_RADIUS), // σ' 32 ⇒ 128
    ];
    for (sigma, d, k) in cases {
        assert_eq!(kernel_radius(sigma, d), k, "σ {sigma} d {d}");
        assert_eq!(
            kernel_weights(sigma, d).len(),
            k as usize + 1,
            "σ {sigma} d {d}"
        );
    }
    // Ca âm của PB-1: cắt `3σ'` cho số nhỏ hơn.
    assert_ne!(kernel_radius(8.0, 1), (3.0_f32 * 8.0).ceil() as u32);

    // d_σ: nhỏ nhất có σ_px / d <= 8.
    let base: [(f32, u32); 10] = [
        (0.25, 1),
        (8.0, 1),
        (8.5, 2),
        (16.0, 2),
        (16.5, 4),
        (32.0, 4),
        (33.0, 8),
        (64.0, 8),
        (65.0, 8), // không bậc nào đủ ⇒ 8
        (256.0, 8),
    ];
    for (sigma, d) in base {
        assert_eq!(base_divisor(sigma), d, "σ {sigma}");
    }
    // Hạ k bậc: min(8, d_σ · 2^k).
    for (b, k, d) in [
        (1, 0, 1),
        (1, 1, 2),
        (1, 2, 4),
        (1, 3, 8),
        (2, 1, 4),
        (2, 2, 8),
        (2, 3, 8),
        (4, 1, 8),
        (8, 0, 8),
        (8, 3, 8),
    ] {
        assert_eq!(level_divisor(b, k), d, "d_σ {b} k {k}");
    }
    // Hợp đồng đầu vào của `level_divisor` (Codex r3): `base` ngoài `DIVISORS` được đưa về bậc lớn nhất không vượt nó
    // (như `level_args`), nên kết quả luôn thuộc `DIVISORS`. Kỳ vọng viết tay, không chép phép chiếu của mã.
    for (b, k, d) in [
        (0, 0, 1),
        (0, 1, 2),
        (3, 0, 2),
        (3, 1, 4),
        (5, 0, 4),
        (5, 1, 8),
        (6, 0, 4),
        (7, 0, 4),
        (9, 0, 8),
        (u32::MAX, 0, 8),
        (u32::MAX, u32::MAX, 8),
        (1, u32::MAX, 8),
    ] {
        assert_eq!(level_divisor(b, k), d, "base {b} k {k}");
        assert!(
            DIVISORS.contains(&level_divisor(b, k)),
            "base {b} k {k} ngoài DIVISORS"
        );
    }
    // `MAX_KERNEL_RADIUS` là cận đúng: mọi σ trên lưới 1/16 px tới 256 px, mọi bậc dùng được (`d >= d_σ`).
    let mut worst = 0;
    for n in 4..=256 * 16 {
        let sigma = n as f32 / 16.0;
        for d in DIVISORS.into_iter().filter(|&d| d >= base_divisor(sigma)) {
            worst = worst.max(kernel_radius(sigma, d));
        }
    }
    assert_eq!(worst, MAX_KERNEL_RADIUS);
}

/// Trọng số: chuẩn hoá (nhân đối xứng đủ `2K + 1` mẫu có tổng 1), dương, giảm ngặt, tỉ số `w_j / w_0` đúng
/// `exp(−j²/(2σ'²))`, phương sai của nhân gần σ'² (bắt trọng số sai σ, vd. σ' không chia `d`, PB-4). Ca tay ở ngưỡng
/// (C-B18): σ 0,25 px, `K = 1`, trọng số cạnh `e^-8 / (1 + 2e^-8)` ≈ 3,3524e-4.
#[test]
fn blur_kernel_weights_sum_symmetric() {
    let w = kernel_weights(0.25, 1);
    let e = (-8.0_f64).exp();
    assert_eq!(w.len(), 2);
    assert!(
        (f64::from(w[1]) - e / (1.0 + 2.0 * e)).abs() < 1e-9,
        "{w:?}"
    );
    assert!((f64::from(w[1]) - 3.3524e-4).abs() < 1e-8, "{w:?}");
    assert!(
        (f64::from(w[0]) - 1.0 / (1.0 + 2.0 * e)).abs() < 1e-7,
        "{w:?}"
    );

    let sigmas = [
        0.25_f32, 0.6, 1.0, 1.7, 3.0, 8.0, 12.5, 31.0, 64.0, 200.0, 256.0,
    ];
    let mut checked = 0;
    for sigma in sigmas {
        for d in DIVISORS {
            let w = kernel_weights(sigma, d);
            let k = kernel_radius(sigma, d) as usize;
            assert_eq!(w.len(), k + 1);
            // Nhân đủ −K..=K dựng từ một phía: đối xứng, tổng 1.
            let full: Vec<f64> = (0..=2 * k).map(|i| f64::from(w[i.abs_diff(k)])).collect();
            assert!(full.iter().zip(full.iter().rev()).all(|(a, b)| a == b));
            let total: f64 = full.iter().sum();
            assert!((total - 1.0).abs() < 1e-6, "σ {sigma} d {d}: tổng {total}");
            let s = f64::from(sigma) / f64::from(d);
            for j in 1..=k {
                let want = (-((j * j) as f64) / (2.0 * s * s)).exp();
                // σ' rất nhỏ ở bậc ép thô (vd. σ 0,25 px, d = 8: σ' = 1/32, `K = 1`): `w_1 ∝ e^-512` về 0 trong
                // `f32`, đúng; trọng số chỉ phải dương khi giá trị thật còn trong miền `f32` thường.
                assert!(
                    w[j] >= 0.0 && w[j] < w[j - 1] && (want < 1e-30 || w[j] > 0.0),
                    "σ {sigma} d {d} j {j}: {w:?}"
                );
                let got = f64::from(w[j]) / f64::from(w[0]);
                assert!(
                    (got - want).abs() <= 1e-6 * want.max(1e-3),
                    "σ {sigma} d {d} j {j}: {got} ≠ {want}"
                );
            }
            // Phương sai của nhân cắt 4σ' lấy mẫu: σ'² · (1 − ~1e-3) khi σ' >= 1 (sai số lấy mẫu nhỏ).
            if s >= 1.0 {
                let var: f64 = full
                    .iter()
                    .enumerate()
                    .map(|(i, v)| {
                        let x = i as f64 - k as f64;
                        v * x * x
                    })
                    .sum();
                assert!(
                    (var / (s * s) - 1.0).abs() < 0.01,
                    "σ {sigma} d {d}: phương sai {var} so σ'² {}",
                    s * s
                );
                checked += 1;
            }
        }
    }
    assert!(checked >= 20, "{checked}");
}

/// Nhân `f32` của bộ vẽ so với nhân `f64` tính lại trong mô hình tham chiếu (6.2 (b)): cùng `K`, từng trọng số lệch
/// không quá 1e-7. Mọi σ px bội 1/16 từ ngưỡng đồng nhất tới trần, ở mọi bậc.
#[test]
fn blur_ref_kernel_independent_matches_plan() {
    for n in 4_u16..=4096 {
        let sigma = f32::from(n) / 16.0;
        for d in DIVISORS {
            let got = kernel_weights(sigma, d);
            let want = blur_ref::kernel(f64::from(sigma) / f64::from(d), blur_ref::CUT_SIGMAS);
            // Mô hình giữ cả hai phía (chỉ số `j + K`), bộ vẽ giữ `0..=K`.
            let k = got.len() - 1;
            assert_eq!(want.len(), 2 * k + 1, "σ {sigma} d {d}");
            for (j, w) in got.iter().enumerate() {
                for side in [want[k + j], want[k - j]] {
                    let error = (f64::from(*w) - side).abs();
                    assert!(error <= 1e-7, "σ {sigma} d {d} j {j}: {w} so {side}");
                }
            }
        }
    }
}

/// Bảng `reach` của 3.3 và tầm theo bậc (A.1 (2), đầu ra nguyên văn): `(σ_px, ⌈3σ⌉, d1, d2, d4, reach = d8)`. Dưới
/// ngưỡng `SIGMA_IDENTITY_PX` thì `reach = 0`. `reach = ⌈3σ_px⌉` (PB-6) trượt ở mọi hàng.
#[test]
fn blur_reach_table() {
    let table: [(f32, u32, u32, u32, u32, u32); 15] = [
        (0.25, 1, 1, 4, 9, 19),
        (0.5, 2, 2, 4, 9, 19),
        (1.0, 3, 4, 6, 9, 19),
        (2.0, 6, 8, 10, 13, 19),
        (4.0, 12, 16, 18, 21, 27),
        (8.0, 24, 32, 34, 37, 43),
        (10.0, 30, 40, 42, 45, 51),
        (12.0, 36, 48, 50, 53, 59),
        (16.0, 48, 64, 66, 69, 75),
        (24.0, 72, 96, 98, 101, 107),
        (32.0, 96, 128, 130, 133, 139),
        (48.0, 144, 192, 194, 197, 203),
        (64.0, 192, 256, 258, 261, 267),
        (128.0, 384, 512, 514, 517, 523),
        (256.0, 768, 1024, 1026, 1029, 1035),
    ];
    for (sigma, three, d1, d2, d4, r) in table {
        assert_eq!(
            [1, 2, 4, 8].map(|d| level_reach(sigma, d)),
            [d1, d2, d4, r],
            "σ {sigma}"
        );
        assert_eq!(reach(sigma), r, "σ {sigma}");
        assert_ne!(reach(sigma), three, "σ {sigma}: reach phải lớn hơn ⌈3σ⌉");
        assert_eq!((3.0 * sigma).ceil() as u32, three);
    }
    // Ngưỡng đồng nhất: σ_px < 0,25 ⇒ bước bị bỏ, tầm 0.
    assert_eq!(reach(0.0), 0);
    assert_eq!(reach(f32::from_bits(0.25_f32.to_bits() - 1)), 0);
    assert_eq!(reach(0.25), 19);
    // σ_px: σ dp × scale, kẹp 256 (X13: 51,2 × 5 = 256,0 đúng; 64 × 5 kẹp).
    assert_eq!(sigma_px(51.2, 5.0), 256.0);
    assert_eq!(sigma_px(64.0, 5.0), MAX_BLUR_SIGMA_PX);
    assert_eq!(sigma_px(64.0, f32::MAX), MAX_BLUR_SIGMA_PX);
    assert_eq!(sigma_px(10.0, 1.5), 15.0);
    assert_eq!(reach(sigma_px(64.0, 5.0)), 1035);
    assert_eq!(reach(sigma_px(0.1, 2.0)), 0); // 0,2 px: đồng nhất
    assert_eq!(reach(sigma_px(0.13, 2.0)), 19); // 0,26 px
    // offset px: tích chính xác rồi kẹp ±2^14 (không tràn ±∞ ở 3e38 × 3).
    assert_eq!(offset_px(0.25, 2.0), 0.5);
    assert_eq!(offset_px(-3.0, 1.5), -4.5);
    assert_eq!(offset_px(3e38, 3.0), 16_384.0);
    assert_eq!(offset_px(-3e38, 3.0), -16_384.0);
}

/// Bản Rust của A.1 (1)(2): tầm theo bậc của [`level_reach`] bằng vết vét cạn (`footprint::extents`, số học hữu tỉ)
/// ở MỌI σ trên lưới 1/16 px, 0,25–256 px, và mọi bậc `d ∈ {1, 2, 4, 8}`; `reach` (bậc `d = 8`) lớn hơn hoặc bằng tầm
/// mọi bậc và `⌈3σ⌉`, và bằng `8·⌈σ/2⌉ + 11`. `K` của vết tính độc lập bằng số nguyên: `⌈4·(n/16)/d⌉ = ⌈n/(4d)⌉`.
#[test]
fn blur_reach_covers_every_level() {
    // (1) Công thức tầm khớp vét cạn, K nhỏ, mọi bậc.
    for d in [1_i64, 2, 4, 8] {
        for k in 0..=12_i64 {
            let want = if d == 1 { k } else { d * k + 3 * d / 2 - 1 };
            assert_eq!(extents(d, k, 0, 1), (want, want), "d {d} K {k}");
        }
    }
    // (2) Mọi σ của lưới.
    let mut worst_gap = 0;
    for n in 4_i64..=256 * 16 {
        let sigma = n as f32 / 16.0;
        let r = reach(sigma);
        for d in [1_i64, 2, 4, 8] {
            let k = (n + 4 * d - 1) / (4 * d); // ⌈n / (4d)⌉
            let (left, right) = extents(d, k, 0, 1);
            assert_eq!(left, right);
            let level = level_reach(sigma, d as u32);
            assert_eq!(i64::from(level), left, "σ {sigma} d {d}");
            assert!(r >= level, "σ {sigma}: reach {r} < tầm d = {d} ({level})");
        }
        let three = (3 * n + 15) / 16; // ⌈3n/16⌉
        assert!(i64::from(r) >= three, "σ {sigma}");
        assert_eq!(i64::from(r), 8 * ((n + 31) / 32) + 11, "σ {sigma}");
        worst_gap = worst_gap.max(i64::from(r) - three);
    }
    // Đầu ra của A.1 (2): chênh lớn nhất so `⌈3σ⌉` là 272 px.
    assert_eq!(worst_gap, 272);
    // Ca âm: `⌈3σ⌉` không phủ tầm của bậc hạ (σ 8 px, d = 4: 24 < 37).
    assert!(((3.0_f32 * 8.0).ceil() as u32) < level_reach(8.0, 4));
}

/// Đối số ngoài miền của các hàm theo bậc bị kẹp (`level_args`, codex blurbl2 r1): `d = 0` từng chia cho 0
/// (`σ 1, d 0` ⇒ `K = u32::MAX`, `kernel_weights` cố cấp `2^32` phần tử), σ khổng lồ cũng cho `K = u32::MAX`. Kỳ vọng
/// tính tay: `d` về bậc lớn nhất của `{1, 2, 4, 8}` không vượt nó (0 ⇒ 1, `>= 8` ⇒ 8; các `d` giữa hai bậc: test
/// `blur_level_args_round_d_down_to_a_divisor`), σ_px vào `[0, 256]`, `K = ⌈4σ/d⌉`, tầm `K` ở `d = 1` và
/// `d·K + 3d/2 − 1` ở `d > 1`. Bán kính được kiểm TRƯỚC trọng số để đột biến bỏ kẹp đỏ ở phép so, không ở lần cấp
/// `2^32` phần tử.
#[test]
fn blur_level_args_out_of_domain_are_clamped() {
    let tiny = f32::from_bits(1); // σ dương nhỏ nhất (≈ 1,4e-45)
    // (σ_px, d, K, tầm): d = 0 như d = 1; d lớn như d = 8; σ khổng lồ, vô cực như 256; σ âm, NaN như 0.
    let cases: [(f32, u32, u32, u32); 12] = [
        (1.0, 0, 4, 4),
        (16.0, 0, 64, 64),
        (1.0, 9, 1, 19), // ⌈4/8⌉ = 1; 8 + 12 − 1
        (1.0, u32::MAX, 1, 19),
        (256.0, u32::MAX, 128, 1035),
        (f32::MAX, 1, 1024, 1024),
        (f32::INFINITY, 0, 1024, 1024),
        (f32::MAX, 8, 128, 1035),
        (tiny, 1, 1, 1), // ⌈4 × 1,4e-45⌉ = 1
        (tiny, 0, 1, 1),
        (-1.0, 1, 0, 0),
        (f32::NAN, 0, 0, 0),
    ];
    for (sigma, d, k, level) in cases {
        assert_eq!(kernel_radius(sigma, d), k, "σ {sigma} d {d}");
        assert_eq!(level_reach(sigma, d), level, "σ {sigma} d {d}");
    }
    // σ âm ở bậc hạ: như σ 0 (nhân một mẫu, tầm của hạ và phóng `3d/2 − 1`).
    assert_eq!(level_reach(-1.0, 4), 5);
    assert_eq!(level_reach(f32::NEG_INFINITY, 0), 0);
    for (sigma, d, k, _) in cases {
        let w = kernel_weights(sigma, d);
        assert_eq!(w.len(), k as usize + 1, "σ {sigma} d {d}");
        // Nhân đối xứng `−K..=K` vẫn chuẩn hoá (tổng 1) và hữu hạn.
        let total = f64::from(w[0]) + 2.0 * w[1..].iter().map(|&v| f64::from(v)).sum::<f64>();
        assert!(
            w.iter().all(|v| v.is_finite()) && (total - 1.0).abs() < 1e-6,
            "σ {sigma} d {d}: {w:?}"
        );
    }
    // σ nhỏ nhất: `K = 1` nhưng `w_1 ∝ exp(−1/(2σ²))` về 0, nhân thành đồng nhất.
    assert_eq!(kernel_weights(tiny, 1), [1.0, 0.0]);
    assert_eq!(kernel_weights(f32::NAN, 0), [1.0]);
}

/// Bậc `d` không thuộc `DIVISORS` (codex blurbl2 r2): hàm theo bậc dùng bậc LỚN NHẤT của `{1, 2, 4, 8}` không vượt
/// `max(d, 1)` (`level_args`), không dùng thẳng `d` (bậc 3, 5, 6, 7 không có trong kế hoạch, 3.3) và không làm tròn
/// lên bậc thô hơn. Bảng chiếu viết tay cho mọi `d` trong `0..=9` và các giá trị lớn; `K`, tầm tính độc lập bằng số
/// nguyên ở σ px = `n/16`: `K = ⌈n / (4·bậc)⌉`, tầm `K` ở bậc 1 và `bậc·K + 3·bậc/2 − 1` ở bậc > 1.
#[test]
fn blur_level_args_round_d_down_to_a_divisor() {
    let table: [(u32, u32); 16] = [
        (0, 1),
        (1, 1),
        (2, 2),
        (3, 2),
        (4, 4),
        (5, 4),
        (6, 4),
        (7, 4),
        (8, 8),
        (9, 8),
        (15, 8),
        (16, 8),
        (17, 8),
        (1_000, 8),
        (u32::MAX - 1, 8),
        (u32::MAX, 8),
    ];
    // σ px = n/16: 0,25; 1,4375; 24; 256.
    for n in [4_u32, 23, 384, 4096] {
        let sigma = n as f32 / 16.0;
        for (d, level) in table {
            let k = n.div_ceil(4 * level);
            let reach = if level == 1 {
                k
            } else {
                level * k + 3 * level / 2 - 1
            };
            assert_eq!(kernel_radius(sigma, d), k, "σ {sigma} d {d}");
            assert_eq!(level_reach(sigma, d), reach, "σ {sigma} d {d}");
            let w = kernel_weights(sigma, d);
            assert_eq!(w.len(), k as usize + 1, "σ {sigma} d {d}");
            assert_eq!(w, kernel_weights(sigma, level), "σ {sigma} d {d}");
        }
    }
    // Ca tay σ 24 px: (K, tầm) ở d 3 là của bậc 2 (48, 98); dùng thẳng d 3 cho (32, 99), làm tròn lên bậc 4 cho
    // (24, 101). d 5..=7 là của bậc 4; dùng thẳng d 5 cho (20, 106), làm tròn lên bậc 8 cho (12, 107).
    let hand: [(u32, u32, u32); 6] = [
        (2, 48, 98),
        (3, 48, 98),
        (4, 24, 101),
        (5, 24, 101),
        (7, 24, 101),
        (8, 12, 107),
    ];
    for (d, k, reach) in hand {
        assert_eq!(
            (kernel_radius(24.0, d), level_reach(24.0, d)),
            (k, reach),
            "d {d}"
        );
    }
}
