//! Test của tham chiếu kính. Kỳ vọng là số viết sẵn: ca tính tay của ADR 0019 (X16) và WP-GLASS (A.6, C.6–C.8), hoặc
//! do mô hình Python độc lập `changes/WP-BACKDROP-model/model.py` sinh; không gọi lại hàm đang kiểm.

use super::*;
use crate::graphics::layer_ref::{encode, opaque, round_exact};

const TOL: f64 = 1e-9;
const CLEAR: Lin = [0.0; 4];

fn near(got: Lin, want: Lin, tol: f64, what: &str) {
    assert!(
        got.iter().zip(want).all(|(g, w)| (g - w).abs() <= tol),
        "{what}: được {got:?}, cần {want:?}"
    );
}

fn bits(p: Lin) -> [u64; 4] {
    p.map(f64::to_bits)
}

fn code(x: f64) -> u8 {
    round_exact(255.0 * encode(x))
}

/// `IDENTITY` với vài phần tử thay.
fn with(entries: &[(usize, f64)]) -> Matrix {
    let mut m = IDENTITY;
    for &(i, v) in entries {
        m[i] = v;
    }
    m
}

const PLAIN: Glass = Glass {
    saturation: 1.0,
    brightness: 1.0,
    tint: CLEAR,
    noise: 0.0,
    highlight: 0.0,
};

/// Giá trị đề xuất của `glass(trắng 0,12)` (ADR 4.4, Q-G4: Opus quyết tạm 2026-12-23).
const PRESET: Glass = Glass {
    saturation: 1.8,
    brightness: 1.0,
    tint: [0.12; 4],
    noise: 0.03,
    highlight: 0.35,
};

fn boxed(x0: f64, y0: f64, w: f64, h: f64, radius: f64) -> RoundedBox {
    RoundedBox {
        x0,
        y0,
        x1: x0 + w,
        y1: y0 + h,
        radius,
    }
}

fn bare(shape: RoundedBox) -> LayerPx<'static> {
    LayerPx {
        shape,
        scale: 1.0,
        opacity: 1.0,
        content: CLEAR,
        tail: &[],
    }
}

// ---------------------------------------------------------------- hạt

#[test]
fn noise_hash_reference_values() {
    // Bốn điểm đầu là khoá `tail_hashes` của kế hoạch; phần còn lại chạy từ cùng hàm Python (gồm toạ độ âm).
    let cases: [([i32; 2], u32, u32); 16] = [
        ([8, 8], 1, 2_351_804_864),
        ([8, 8], 2, 1_419_336_289),
        ([9, 8], 1, 4_197_016_453),
        ([9, 8], 2, 3_030_610_178),
        ([10, 8], 1, 400_712_650),
        ([10, 8], 2, 2_937_866_286),
        ([11, 8], 1, 371_428_690),
        ([11, 8], 2, 3_572_801_512),
        ([0, 0], 0, 0),
        ([1, 0], 0, 1_753_845_952),
        ([0, 1], 0, 1_492_470_133),
        ([-1, 0], 0, 1_734_902_346),
        ([0, -1], 0, 763_773_876),
        ([-7, -3], 5, 3_297_226_382),
        ([8191, 8191], u32::MAX, 3_687_874_221),
        ([i32::MIN, i32::MAX], 1, 514_545_351),
    ];
    for (at, seed, want) in cases {
        assert_eq!(noise_hash(at, seed), want, "{at:?} seed {seed}");
    }
}

#[test]
fn noise_value_is_centered_24_bit() {
    // 4.197.016.453 >> 8 = 16.394.595.
    assert_eq!(noise_value([9, 8], 1), 16_394_595.0 / 16_777_216.0 - 0.5);
    assert_eq!(noise_value([0, 0], 0), -0.5);
    let (mut sum, mut lo, mut hi) = (0.0, f64::MAX, f64::MIN);
    for y in 0..64 {
        for x in 0..64 {
            let v = noise_value([x, y], GLASS_NOISE_SEED);
            assert!((-0.5..0.5).contains(&v));
            assert_eq!(f64::from(v as f32), v, "phải đúng trong f32");
            sum += v;
            lo = v.min(lo);
            hi = v.max(hi);
        }
    }
    // Mô hình Python trên cùng lưới: trung bình −0,003647, lớn nhất 0,499846.
    assert!((sum / 4096.0 + 0.003_647_008_561_529_219).abs() < 1e-12);
    assert!(lo == -0.5 && (hi - 0.499_846_160_411_834_7).abs() < 1e-12);
}

#[test]
fn noise_ref_follows_alpha_and_clamps() {
    let v = 0.477_194_011_211_395_26; // hạt của (9, 8), seed 1
    let got = apply_noise([0.1, 0.2, 0.3, 0.5], 0.2, 1, [9, 8]);
    let add = 0.2 * v * 0.5;
    near(
        got,
        [0.1 + add, 0.2 + add, 0.3 + add, 0.5],
        TOL,
        "tỷ lệ alpha",
    );
    // Kẹp trên ở alpha, kẹp dưới ở 0 ((11, 8) có hạt âm −0,4135).
    near(
        apply_noise([0.5, 0.45, 0.0, 0.5], 1.0, 1, [9, 8]),
        [0.5, 0.5, 0.238_597_005_605_697_63, 0.5],
        TOL,
        "kẹp trên",
    );
    near(
        apply_noise([0.1, 0.5, 0.0, 0.5], 1.0, 1, [11, 8]),
        [0.0, 0.293_239_980_936_050_4, 0.0, 0.5],
        TOL,
        "kẹp dưới",
    );
    assert_eq!(apply_noise(CLEAR, 1.0, 1, [9, 8]), CLEAR);
    // Khoá `noise_003_case_9_8`: nền đen đục, biên độ 0,03 ra mã sRGB 32.
    let black = apply_noise([0.0, 0.0, 0.0, 1.0], 0.03, 1, [9, 8]);
    assert_eq!(code(black[0]), 32);
}

// ---------------------------------------------------------------- ma trận màu

#[test]
fn color_matrix_ref_x16_cases() {
    // (a) hai phần tử kẹp ở giữa: 0,5 (kênh thẳng); ma trận tích (hệ số 1) cho 0,8.
    let p = [0.4, 0.4, 0.4, 0.5];
    let twice = [
        Filter::Matrix(brightness(2.0)),
        Filter::Matrix(brightness(0.5)),
    ];
    near(
        apply_tail(p, &twice, [0, 0]),
        [0.25, 0.25, 0.25, 0.5],
        TOL,
        "(a) danh sách",
    );
    near(apply_matrix(p, &brightness(1.0)), p, TOL, "(a) tích");
    // (b) hằng số ở hàng alpha không tô pixel trong suốt.
    assert_eq!(apply_matrix(CLEAR, &with(&[(19, 1.0)])), CLEAR);
    // (c) IDENTITY.
    near(
        apply_matrix([0.1, 0.02, 0.3, 0.37], &IDENTITY),
        [0.1, 0.02, 0.3, 0.37],
        TOL,
        "(c)",
    );
    // (f) áp thẳng lên premultiplied sẽ cho 0,4 ở kênh đỏ.
    let plus = with(&[(4, 0.2)]);
    near(
        apply_matrix([0.2, 0.0, 0.0, 0.5], &plus),
        [0.3, 0.0, 0.0, 0.5],
        TOL,
        "(f)",
    );
}

#[test]
fn color_matrix_ref_constructor_cases() {
    // Khoá `sat18_rows` (năm chữ số là đủ).
    let rows = [
        [1.62992, -0.57216, -0.05776],
        [-0.17008, 1.22784, -0.05776],
        [-0.17008, -0.57216, 1.74224],
    ];
    let s = saturate(1.8);
    for (i, row) in rows.iter().enumerate() {
        for (j, want) in row.iter().enumerate() {
            assert!((s[5 * i + j] - want).abs() < TOL, "saturate [{i}][{j}]");
        }
        assert_eq!(s[5 * i + 3..5 * i + 5], [0.0, 0.0]);
    }
    assert_eq!(s[15..], IDENTITY[15..]);
    // Đỏ thuần thành xám độ chói 0,2126.
    near(
        apply_matrix([1.0, 0.0, 0.0, 1.0], &grayscale(1.0)),
        [0.2126, 0.2126, 0.2126, 1.0],
        TOL,
        "grayscale(1)",
    );
    near(
        apply_matrix([1.0, 0.0, 0.0, 1.0], &grayscale(0.5)),
        [0.6063, 0.1063, 0.1063, 1.0],
        TOL,
        "grayscale(0,5)",
    );
    // Quanh 0,5: 0,6 ⇒ 0,7; 0,4 ⇒ 0,3; 0,9 kẹp 1.
    near(
        apply_matrix([0.6, 0.4, 0.9, 1.0], &contrast(2.0)),
        [0.7, 0.3, 1.0, 1.0],
        TOL,
        "contrast(2)",
    );
    near(
        apply_matrix([0.6, 0.4, 0.2, 1.0], &brightness(1.5)),
        [0.9, 0.6, 0.3, 1.0],
        TOL,
        "brightness(1,5)",
    );
}

#[test]
fn color_matrix_ref_huge_coeffs() {
    let max = f64::from(f32::MAX);
    let raw = with(&[(0, max), (1, max), (2, -max), (3, -max)]);
    let m = normalize(&raw);
    let c = 2.0_f64.powi(64);
    assert_eq!(m[..5], [c, c, -c, -c, 0.0]);
    assert_eq!(m[5..], IDENTITY[5..]);
    assert_eq!(apply_matrix([1.0; 4], &m), [0.0, 1.0, 1.0, 1.0]);
    // Trong miền giữ nguyên bit, trừ −0.
    let inside = with(&[(1, -3.5), (4, c), (9, -c), (7, -0.0)]);
    let kept = normalize(&inside);
    assert_eq!(kept, inside);
    assert_eq!(kept[7].to_bits(), 0);
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for at in [0, 4, 19] {
            assert_eq!(normalize(&with(&[(1, 7.0), (at, bad)])), IDENTITY);
        }
    }
}

// ---------------------------------------------------------------- đuôi và thứ tự mặt nạ

#[test]
fn mixed_tail_ref_matches_plan_codes() {
    // WP-GLASS A.6 (khoá `tail_codes`): nội dung đục mã 231, bốn pixel, ba đuôi.
    let n = |seed| Filter::Noise { amount: 0.5, seed };
    let half = Filter::Matrix(brightness(0.5));
    let cases = [
        ([n(1), half, n(2)], [155, 204, 168, 181]),
        ([half, n(1), n(2)], [157, 223, 146, 161]),
        ([n(1), half, n(1)], [176, 223, 87, 84]),
    ];
    let c = opaque([231, 231, 231]);
    for (tail, want) in cases {
        for (x, w) in (8..12).zip(want) {
            let got = apply_tail(c, &tail, [x, 8]);
            assert_eq!([0, 1, 2].map(|i| code(got[i])), [w; 3], "x {x}, {tail:?}");
            assert_eq!(got[3], 1.0);
        }
    }
}

#[test]
fn compose_ref_mask_order_and_strip_cases() {
    // C.8 `mask_order_case`: nhân `M` sau đuôi sẽ cho (0,225, 0,1125, 0,0375, 0,375).
    let alpha_row = [Filter::Matrix(with(&[(18, 0.5), (19, 0.25)]))];
    near(
        content_term([0.6, 0.3, 0.1, 1.0], 0.5, &alpha_row, [0, 0]),
        [0.3, 0.15, 0.05, 0.5],
        TOL,
        "thứ tự mặt nạ",
    );
    // `M = 0`: nội dung mất hẳn dù ma trận có hằng số alpha.
    assert_eq!(
        content_term([0.6, 0.3, 0.1, 1.0], 0.0, &alpha_row, [0, 0]),
        CLEAR
    );
    // C.8 `strip_tail_case`: `C'` sau `Blur` ngoài hình (đã nhân mặt nạ, nên `m = 1`); bỏ đuôi cho (0,4, 0,4, 0,9, 1).
    let half = [Filter::Matrix(brightness(0.5))];
    let c = content_term([0.4, 0.4, 0.4, 0.5], 1.0, &half, [0, 0]);
    let b = [0.0, 0.0, 1.0, 1.0];
    near(
        crate::graphics::layer_ref::compose(b, [1.0; 4], 0.0, 1.0, c),
        [0.2, 0.2, 0.7, 1.0],
        TOL,
        "dải tràn",
    );
}

// ---------------------------------------------------------------- tầng nền của kính

#[test]
fn glass_ref_color_and_tint_cases() {
    // WP-BACKDROP A.4 `filter_case1..3` (làm tròn 6 chữ số); d_px lớn nên không có viền.
    let tinted = Glass {
        saturation: 1.8,
        tint: [0.12; 4],
        ..PLAIN
    };
    let sat = Glass {
        saturation: 1.8,
        ..PLAIN
    };
    let bright = Glass {
        brightness: 2.0,
        ..PLAIN
    };
    let cases = [
        (
            tinted,
            [0.5, 0.25, 0.125, 1.0],
            [0.704_936, 0.308_936, 0.12, 1.0],
        ),
        (sat, [0.1, 0.05, 0.025, 0.2], [0.132_94, 0.042_94, 0.0, 0.2]),
        (bright, [0.4, 0.4, 0.4, 0.5], [0.5, 0.5, 0.5, 0.5]),
    ];
    for (g, n0, want) in cases {
        near(
            backdrop_term(n0, &g, 100.0, 1.0, [3, 4]),
            want,
            1e-6,
            "ca A.4",
        );
    }
    // Một lần kẹp: bão hoà 1,8 đẩy đỏ thuần lên 1,62992 rồi độ sáng 0,5 hạ về 0,81496 (kẹp hai lần cho 0,5).
    let both = Glass {
        saturation: 1.8,
        brightness: 0.5,
        ..PLAIN
    };
    near(
        backdrop_term([1.0, 0.0, 0.0, 1.0], &both, 100.0, 1.0, [0, 0]),
        [0.814_96, 0.0, 0.0, 1.0],
        TOL,
        "một lần kẹp",
    );
}

#[test]
fn glass_ref_highlight_cases() {
    let n = [0.2, 0.4, 0.6, 1.0];
    // W = 2, d = 0,5 ⇒ w = 0,75, h = 0,375.
    near(
        apply_rim(n, 0.5, 0.5, 2.0),
        [0.5, 0.625, 0.75, 1.0],
        TOL,
        "nền đục",
    );
    near(
        apply_rim([0.1, 0.2, 0.3, 0.5], 0.5, 0.5, 2.0),
        [0.4375, 0.5, 0.5625, 0.6875],
        TOL,
        "nền alpha 0,5",
    );
    // Ngoài mép (dải khử răng cưa) trọng số giữ 1.
    near(
        apply_rim(n, 0.5, -0.3, 2.0),
        [0.6, 0.7, 0.8, 1.0],
        TOL,
        "ngoài mép",
    );
    // Từ `W` vào trong: không đổi từng bit.
    for d in [2.0, 2.000_1, 50.0] {
        assert_eq!(bits(apply_rim(n, 1.0, d, 2.0)), bits(n), "d = {d}");
    }
    // Bề rộng theo dp: scale 2 ⇒ W = 2 px, cùng số như ca đầu; scale 1 ⇒ w = 0,5, h = 0,25.
    let g = Glass {
        highlight: 0.5,
        ..PLAIN
    };
    near(
        backdrop_term(n, &g, 0.5, 2.0, [0, 0]),
        [0.5, 0.625, 0.75, 1.0],
        TOL,
        "scale 2",
    );
    near(
        backdrop_term(n, &g, 0.5, 1.0, [0, 0]),
        [0.4, 0.55, 0.7, 1.0],
        TOL,
        "scale 1",
    );
}

#[test]
fn glass_ref_term_order() {
    // Hạt của (1, 0) seed 0: (1.753.845.952 >> 8) / 2^24 − 0,5.
    let v = 6_850_960.0 / 16_777_216.0 - 0.5;
    // tint trắng 0,5 trên đen ⇒ 0,5; hạt biên độ 0,4 ⇒ 0,5 + 0,4·v; viền w = 0,5, h = 0,25.
    let g = Glass {
        tint: [0.5; 4],
        noise: 0.4,
        highlight: 0.5,
        ..PLAIN
    };
    let x = 0.25 + 0.75 * (0.5 + 0.4 * v);
    near(
        backdrop_term([0.0, 0.0, 0.0, 1.0], &g, 0.5, 1.0, [1, 0]),
        [x, x, x, 1.0],
        TOL,
        "tint, hạt, viền",
    );
}

#[test]
fn glass_ref_zero_terms_identity() {
    // I-G1 (`deep` do `backdrop_filter` của mô hình Python tính): hạt 0 và viền 0 cho đúng ảnh backdrop trần, từng bit, kể cả ở mép.
    let base = Glass {
        noise: 0.0,
        highlight: 0.0,
        ..PRESET
    };
    let n0 = [0.31, 0.12, 0.05, 0.8];
    let deep = backdrop_term(n0, &base, 100.0, 1.0, [0, 0]);
    near(
        deep,
        [0.501_680_64, 0.200_720_64, 0.12, 0.824],
        TOL,
        "đã lọc và phủ",
    );
    for d in [-0.4, 0.0, 0.5, 3.0] {
        for at in [[0, 0], [9, 8], [-4, 77]] {
            assert_eq!(
                bits(backdrop_term(n0, &base, d, 1.0, at)),
                bits(deep),
                "d {d}, {at:?}"
            );
        }
    }
}

// ---------------------------------------------------------------- pixel của lớp

#[test]
fn glass_ref_anchor_floors_the_unclipped_corner() {
    assert_eq!(anchor(&boxed(10.0, 20.0, 5.0, 5.0, 0.0)), [10, 20]);
    assert_eq!(anchor(&boxed(10.9, -0.25, 5.0, 5.0, 0.0)), [10, -1]);
}

#[test]
fn glass_pixel_matches_hand_case() {
    // Mép trái x = 0,25: pixel (0, 5) có d = 0,25, M = 0,75; w = 0,75 ⇒ h = 0,375; kính trên nền đen đục, N0 = 0,2.
    let g = Glass {
        highlight: 0.5,
        ..PLAIN
    };
    let half = [Filter::Matrix(brightness(0.5))];
    let layer = LayerPx {
        shape: boxed(0.25, 0.0, 40.0, 40.0, 0.0),
        scale: 1.0,
        opacity: 0.5,
        content: [0.4, 0.0, 0.0, 0.4],
        tail: &half,
    };
    let (b, n0) = ([0.0, 0.0, 1.0, 1.0], [0.2, 0.2, 0.2, 1.0]);
    // N = 0,375 + 0,625·0,2 = 0,5; C' = (0,15, 0, 0, 0,3); M·N + (1 − M)·B = (0,375, 0,375, 0,625, 1).
    // Trong lớp: C' + 0,7·… = (0,4125, 0,2625, 0,4375, 1); rồi opacity 0,5 với B.
    near(
        glass_pixel(b, n0, &g, &layer, [0, 5]),
        [0.206_25, 0.131_25, 0.718_75, 1.0],
        TOL,
        "ca tay",
    );
    // Lùi: F = (0,1, 0,2, 0,3) đục thay N. Nền của lớp: (0,075, 0,15, 0,475, 1).
    near(
        fallback_pixel(b, [0.1, 0.2, 0.3], &layer, [0, 5]),
        [0.101_25, 0.052_5, 0.666_25, 1.0],
        TOL,
        "ca tay lùi",
    );
    // Ngoài hình: giữ nguyên nền.
    let empty = LayerPx {
        content: CLEAR,
        ..layer
    };
    near(
        glass_pixel(b, n0, &g, &empty, [-3, 5]),
        b,
        TOL,
        "ngoài hình",
    );
}

#[test]
fn glass_noise_moves_with_the_panel_only() {
    // I-G2. Bảng dịch nguyên pixel: mọi pixel dịch theo. Nền phẳng đổi mã: phần hạt không đổi.
    let g = Glass {
        noise: 0.2,
        ..PLAIN
    };
    let a = bare(boxed(3.5, 2.0, 16.0, 12.0, 4.0));
    let moved = bare(boxed(3.5 + 7.0, 2.0 - 5.0, 16.0, 12.0, 4.0));
    let grey = |v: f64| [v, v, v, 1.0];
    let mut distinct = std::collections::BTreeSet::new();
    for y in 0..16 {
        for x in 0..22 {
            let at = glass_pixel(grey(0.4), grey(0.4), &g, &a, [x, y]);
            assert_eq!(
                bits(at),
                bits(glass_pixel(
                    grey(0.4),
                    grey(0.4),
                    &g,
                    &moved,
                    [x + 7, y - 5]
                ))
            );
            let other = glass_pixel(grey(0.6), grey(0.6), &g, &a, [x, y]);
            near(
                other.map(|c| c - 0.2),
                [at[0], at[1], at[2], 0.8],
                TOL,
                "nền cuộn",
            );
            distinct.insert(at[0].to_bits());
        }
    }
    assert!(
        distinct.len() > 100,
        "ảnh phải có hạt: {} giá trị",
        distinct.len()
    );
}

#[test]
fn glass_noise_coordinates_hand_case() {
    // Gốc neo (3, 2) nên pixel (12, 10) có toạ độ hạt (9, 8). Số tuyệt đối: đảo dấu toạ độ, hay đuôi dùng toạ độ
    // khung, đều đổi kết quả.
    let g = Glass {
        noise: 0.2,
        ..PLAIN
    };
    let panel = bare(boxed(3.5, 2.0, 16.0, 12.0, 4.0));
    let grey = [0.4, 0.4, 0.4, 1.0];
    let grained = 0.315_058_970_451_355;
    near(
        glass_pixel(grey, grey, &g, &panel, [12, 10]),
        [grained, grained, grained, 1.0],
        TOL,
        "hạt của kính",
    );
    let tail = [Filter::Noise {
        amount: 0.2,
        seed: 1,
    }];
    let layer = LayerPx {
        content: grey,
        tail: &tail,
        ..panel
    };
    let tailed = 0.495_438_802_242_279;
    near(
        glass_pixel(grey, grey, &g, &layer, [12, 10]),
        [tailed, tailed, tailed, 1.0],
        TOL,
        "hạt của đuôi",
    );
}

#[test]
fn glass_rim_is_confined_and_symmetric() {
    // I-G4: 20 × 12 px, bán kính 5, scale 2 (W = 2 px), không hạt.
    let g = Glass {
        noise: 0.0,
        ..PRESET
    };
    let off = Glass {
        highlight: 0.0,
        ..g
    };
    let shape = boxed(0.0, 0.0, 20.0, 12.0, 5.0);
    let layer = LayerPx {
        scale: 2.0,
        ..bare(shape)
    };
    let (b, n0) = ([0.1, 0.2, 0.3, 1.0], [0.3, 0.2, 0.1, 1.0]);
    let at = |g: &Glass, x, y| glass_pixel(b, n0, g, &layer, [x, y]);
    let (mut rim, mut flat) = (0, 0);
    for y in 0..12 {
        for x in 0..20 {
            let got = at(&g, x, y);
            near(got, at(&g, 19 - x, y), TOL, "đối xứng ngang");
            near(got, at(&g, x, 11 - y), TOL, "đối xứng dọc");
            let d = shape.inside_distance([f64::from(x) + 0.5, f64::from(y) + 0.5]);
            if d >= 2.0 {
                assert_eq!(bits(got), bits(at(&off, x, y)), "({x}, {y})");
                flat += 1;
            } else if d > -0.5 {
                assert!(got[2] > at(&off, x, y)[2], "({x}, {y}) phải sáng hơn");
                rim += 1;
            }
        }
    }
    assert!(rim > 40 && flat > 80, "viền {rim}, trong {flat}");
    // Viền thẳng ở giữa cạnh: w = 0,75 rồi 0,25, sau đó hết.
    let blue = |y| (at(&g, 10, y)[2] - at(&off, 10, y)[2]) / (1.0 - at(&off, 10, y)[2]);
    for (y, w) in [(0, 0.75), (1, 0.25), (2, 0.0)] {
        assert!((blue(y) - 0.35 * w).abs() < TOL, "hàng {y}");
    }
}

#[test]
fn glass_fallback_keeps_the_content_tail() {
    // PG-16: hình đục, trong lòng: nội dung đỏ alpha 0,5 qua grayscale, trên F xanh lục.
    let tail = [Filter::Matrix(grayscale(1.0))];
    let layer = LayerPx {
        content: [0.5, 0.0, 0.0, 0.5],
        tail: &tail,
        ..bare(boxed(0.0, 0.0, 10.0, 10.0, 0.0))
    };
    near(
        fallback_pixel([0.7, 0.7, 0.7, 1.0], [0.0, 1.0, 0.0], &layer, [5, 5]),
        [0.1063, 0.6063, 0.1063, 1.0],
        TOL,
        "đuôi khi lùi",
    );
}
