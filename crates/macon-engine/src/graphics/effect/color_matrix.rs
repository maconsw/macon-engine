//! [`ColorMatrix`]: ma trận màu 4×5 trên nội dung của lớp (ADR 0019 QĐ-6), chưa công khai tới `gl6` của WP-GLASS.
//!
//! Chỉ là dữ liệu: bộ vẽ chưa đọc. Phép áp lên pixel có tham chiếu CPU ở `graphics/glass_ref.rs` (`apply_matrix`).

// Tới gl3 chỉ test dựng và đọc.
#![cfg_attr(not(test), allow(dead_code))]

use super::entry::clamp_unit;

/// Hệ số độ chói Rec. 709 trên kênh tuyến tính (WP-BACKDROP C-K21), dùng chung với bão hoà của nền.
pub(crate) const LUMA: [f32; 3] = [0.2126, 0.7152, 0.0722];

/// Trần trị tuyệt đối của mọi hệ số: `2^64` (ADR 0019 QĐ-6 sửa 16).
pub(crate) const COLOR_MATRIX_COEFF_MAX: f32 = (1_u128 << 64) as f32;

/// Kẹp một hệ số không NaN vào miền rồi ép `f32`. `+ 0.0` đổi `−0` thành `+0` và phải đứng sau phép ép: số âm rất nhỏ
/// làm tròn về `−0`.
fn clamp_coeff(v: f64) -> f32 {
    let max = f64::from(COLOR_MATRIX_COEFF_MAX);
    v.clamp(-max, max) as f32 + 0.0
}

/// Ma trận 4×5 hàng chính (như `feColorMatrix`), áp lên RGBA tuyến tính không nhân alpha, kẹp `[0, 1]` rồi nhân alpha
/// lại. Pixel alpha 0 giữ trong suốt.
///
/// Có phần tử không hữu hạn thì cả ma trận thành [`Self::IDENTITY`]; phần tử hữu hạn kẹp vào
/// `±`[`COLOR_MATRIX_COEFF_MAX`] để phép nhân bằng `f32` trong shader không tràn.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub(crate) struct ColorMatrix {
    /// Hệ số: hàng `i` là `m[5 * i..5 * i + 5]`, cột cuối là hằng số cộng thêm.
    pub m: [f32; 20],
}

impl ColorMatrix {
    /// Không đổi màu.
    pub const IDENTITY: Self = Self {
        m: [
            1.0, 0.0, 0.0, 0.0, 0.0, //
            0.0, 1.0, 0.0, 0.0, 0.0, //
            0.0, 0.0, 1.0, 0.0, 0.0, //
            0.0, 0.0, 0.0, 1.0, 0.0,
        ],
    };

    /// Ma trận với hệ số `m`, đã chuẩn hoá.
    pub fn new(m: [f32; 20]) -> Self {
        Self { m }.effective()
    }

    /// Bão hoà: 1 là không đổi, 0 là xám theo độ chói.
    pub fn saturate(s: f32) -> Self {
        let mut m = Self::IDENTITY.m;
        for i in 0..3 {
            for (j, luma) in LUMA.into_iter().enumerate() {
                m[5 * i + j] = (1.0 - s) * luma + if i == j { s } else { 0.0 };
            }
        }
        Self::new(m)
    }

    /// Nhân RGB với `b`; 1 là không đổi.
    pub fn brightness(b: f32) -> Self {
        let mut m = Self::IDENTITY.m;
        for i in 0..3 {
            m[6 * i] = b;
        }
        Self::new(m)
    }

    /// Tương phản quanh 0,5 tuyến tính: `x ↦ c · x + 0,5 · (1 − c)`; 1 là không đổi.
    pub fn contrast(c: f32) -> Self {
        let mut m = Self::IDENTITY.m;
        for i in 0..3 {
            m[6 * i] = c;
            m[5 * i + 4] = 0.5 * (1.0 - c);
        }
        Self::new(m)
    }

    /// Độ xám `g` kẹp vào `[0, 1]`, NaN ⇒ 0: 0 là không đổi, 1 là xám hẳn.
    pub fn grayscale(g: f32) -> Self {
        Self::saturate(1.0 - clamp_unit(g))
    }

    /// Một ma trận áp `self` rồi `next`, chỉ kẹp màu một lần. Khác danh sách `[self, next]` khi màu trung gian ra ngoài
    /// `[0, 1]`: danh sách kẹp sau mỗi phần tử.
    #[must_use]
    pub fn then(self, next: Self) -> Self {
        let (a, b) = (self.effective().m, next.effective().m);
        // Trung gian `f64`: tích hai hệ số ở trần là 2^128, tràn `f32`.
        Self {
            m: std::array::from_fn(|at| {
                let (i, k) = (at / 5, at % 5);
                let sum: f64 = (0..4)
                    .map(|j| f64::from(b[5 * i + j]) * f64::from(a[5 * j + k]))
                    .sum();
                clamp_coeff(if k == 4 {
                    sum + f64::from(b[5 * i + 4])
                } else {
                    sum
                })
            }),
        }
    }

    /// Bản đã chuẩn hoá (dùng ở hàm dựng và lúc lớp lưu: trường gán thẳng được).
    pub(super) fn effective(self) -> Self {
        if self.m.iter().all(|v| v.is_finite()) {
            Self {
                m: self.m.map(|v| clamp_coeff(f64::from(v))),
            }
        } else {
            Self::IDENTITY
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::glass_ref::{self, Filter, apply_matrix, apply_tail};

    /// `2^64` viết theo bit, không qua hằng đang kiểm.
    const C: f32 = f32::from_bits(0x5F80_0000);
    const IDENTITY: [f32; 20] = ColorMatrix::IDENTITY.m;

    /// `IDENTITY` với vài phần tử gán thẳng, không qua hàm dựng.
    fn raw(entries: &[(usize, f32)]) -> ColorMatrix {
        let mut matrix = ColorMatrix::IDENTITY;
        for &(at, v) in entries {
            matrix.m[at] = v;
        }
        matrix
    }

    fn bits(matrix: ColorMatrix) -> [u32; 20] {
        matrix.m.map(f32::to_bits)
    }

    fn wide(matrix: ColorMatrix) -> glass_ref::Matrix {
        matrix.m.map(f64::from)
    }

    /// Một phần tử NaN hay vô cực ở bất kỳ đâu đưa cả ma trận về đồng nhất, kể cả tham số của hàm dựng.
    #[test]
    fn color_matrix_ctor_nonfinite_identity() {
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            for at in 0..20 {
                let other = (at + 1) % 20;
                assert_eq!(
                    ColorMatrix::new(raw(&[(other, 7.0), (at, bad)]).m),
                    ColorMatrix::IDENTITY,
                    "m[{at}] = {bad}"
                );
            }
            assert_eq!(ColorMatrix::saturate(bad), ColorMatrix::IDENTITY, "{bad}");
            assert_eq!(ColorMatrix::brightness(bad), ColorMatrix::IDENTITY);
            assert_eq!(ColorMatrix::contrast(bad), ColorMatrix::IDENTITY);
        }
    }

    /// Hệ số hữu hạn kẹp `±2^64`; trong miền giữ nguyên bit, trừ `−0` thành `+0`.
    #[test]
    fn color_matrix_ctor_clamps_huge_coeffs() {
        assert_eq!(COLOR_MATRIX_COEFF_MAX.to_bits(), C.to_bits());
        let max = f32::MAX;
        let huge = ColorMatrix::new(raw(&[(0, max), (1, max), (2, -max), (3, -max)]).m);
        assert_eq!(huge.m[..5], [C, C, -C, -C, 0.0]);
        assert_eq!(huge.m[5..], IDENTITY[5..]);
        assert_eq!(ColorMatrix::new([C.next_up(); 20]).m, [C; 20]);

        let mut inside = raw(&[
            (0, C.next_down()),
            (1, -C.next_down()),
            (2, C),
            (3, -C),
            (4, -3.5),
            (7, f32::from_bits(1)),
            (8, -f32::from_bits(1)),
            (19, 1.5),
        ]);
        assert_eq!(bits(ColorMatrix::new(inside.m)), bits(inside));
        let want = bits(inside);
        inside.m[9] = -0.0;
        assert_eq!(bits(ColorMatrix::new(inside.m)), want, "−0 lưu +0");
    }

    /// Bốn hàm dựng bằng công thức `f64` của tham chiếu, làm tròn về `f32`; giá trị trung tính cho đúng đồng nhất.
    #[test]
    fn color_matrix_ctor_matches_reference() {
        let same = |got: ColorMatrix, want: glass_ref::Matrix, what: &str| {
            for (at, (g, w)) in wide(got).iter().zip(want).enumerate() {
                let tol = 2.0 * f64::from(f32::EPSILON) * w.abs().max(1.0);
                assert!((g - w).abs() <= tol, "{what}[{at}]: {g}, cần {w}");
            }
        };
        for v in [0.0, 0.25, 0.5, 1.0, 1.8, 3.0] {
            let x = f64::from(v);
            same(ColorMatrix::saturate(v), glass_ref::saturate(x), "saturate");
            same(
                ColorMatrix::brightness(v),
                glass_ref::brightness(x),
                "brightness",
            );
            same(ColorMatrix::contrast(v), glass_ref::contrast(x), "contrast");
            let g = x.min(1.0);
            same(
                ColorMatrix::grayscale(v),
                glass_ref::grayscale(g),
                "grayscale",
            );
        }
        for neutral in [
            ColorMatrix::saturate(1.0),
            ColorMatrix::brightness(1.0),
            ColorMatrix::contrast(1.0),
            ColorMatrix::grayscale(0.0),
            ColorMatrix::grayscale(-2.0),
            ColorMatrix::grayscale(f32::NAN),
        ] {
            assert_eq!(bits(neutral), bits(ColorMatrix::IDENTITY));
        }
        assert_eq!(ColorMatrix::grayscale(1.0).m[..3], LUMA);
        assert_eq!(
            ColorMatrix::grayscale(f32::INFINITY),
            ColorMatrix::grayscale(1.0)
        );
    }

    /// `a.then(b)` là tích `b · a`: áp `a` trước, hằng của `a` đi qua `b`. Kỳ vọng tính tay.
    #[test]
    fn color_matrix_then_is_product() {
        let a = raw(&[
            (1, 2.0),
            (4, 0.5),
            (7, 3.0),
            (9, 0.25),
            (18, 0.5),
            (19, 0.25),
        ]);
        let b = raw(&[(0, 2.0), (1, -1.0), (3, 4.0), (4, 0.125)]);
        let mut want = a;
        want.m[..5].copy_from_slice(&[2.0, 3.0, -3.0, 2.0, 1.875]);
        assert_eq!(a.then(b), want);
        // Thứ tự ngược cho ma trận khác: hàng đỏ của `a` nhận hàng đỏ của `b`, hàng alpha không đổi.
        let mut want = a;
        want.m[..5].copy_from_slice(&[2.0, 1.0, 0.0, 4.0, 0.625]);
        assert_eq!(b.then(a), want);
    }

    /// Bốn ca tràn của bảng `cm_then` (WP-GLASS A.3.4): trung gian `f32` sẽ ra vô cực hay NaN, tức mất cả phép nhân.
    #[test]
    fn color_matrix_then_huge_no_overflow() {
        let column = |v: f32| raw(&[(0, v), (5, v), (10, v), (15, v)]);
        let row = |r: [f32; 4]| raw(&[(0, r[0]), (1, r[1]), (2, r[2]), (3, r[3])]);
        for (what, a, b, want) in [
            (
                "2^64 × 2^64",
                raw(&[(0, C)]),
                raw(&[(0, C)]),
                0x5F80_0000_u32,
            ),
            ("bốn tích cùng dấu", column(C), row([C; 4]), 0x5F80_0000),
            (
                "hai dương, hai âm",
                column(C),
                row([C, C, -C, -C]),
                0x0000_0000,
            ),
            ("tổng gần trần", column(1.0), row([C; 4]), 0x5F80_0000),
            // Đầu vào gán thẳng ngoài miền: kẹp trước khi nhân.
            (
                "đầu vào ngoài miền",
                raw(&[(0, f32::MAX)]),
                raw(&[(0, 0.5)]),
                0x5F00_0000,
            ),
        ] {
            let got = a.then(b);
            assert_eq!(got.m[0].to_bits(), want, "{what}: {}", got.m[0]);
            assert!(got.m.iter().all(|v| v.is_finite()), "{what}");
        }
        let broken = raw(&[(6, f32::NAN)]);
        let b = raw(&[(4, 0.5)]);
        assert_eq!(broken.then(b), b, "đầu vào hỏng là đồng nhất");
        assert_eq!(b.then(broken), b);
    }

    /// `−2^-149 · 0,5` làm tròn về `−0` lúc ép `f32`: dấu phải bỏ sau khi ép, không phải trước.
    #[test]
    fn color_matrix_then_underflow_positive_zero() {
        let got = raw(&[(0, -f32::from_bits(1))]).then(raw(&[(0, 0.5)]));
        assert_eq!(got.m[0].to_bits(), 0);
        assert!(bits(got).iter().all(|b| *b != 0x8000_0000));
    }

    /// `then` với đồng nhất ở hai phía giữ từng bit của bản đã chuẩn hoá.
    #[test]
    fn color_matrix_then_identity_bitwise() {
        let mixed = [
            0.1, -0.3, 2.5, -0.0, 0.2, //
            -0.0, 1.0, -7.25, 0.0, -0.0, //
            1e-30, -1e30, 3.0, 0.5, -1.0, //
            0.0, 0.0, -0.0, 0.75, 0.25,
        ];
        for matrix in [
            ColorMatrix::IDENTITY,
            ColorMatrix::saturate(1.8),
            ColorMatrix::brightness(0.5),
            raw(&[(0, C), (1, C), (2, -C), (3, -C), (4, -0.0)]),
            ColorMatrix { m: mixed },
            ColorMatrix { m: [-0.0; 20] },
        ] {
            let want = bits(ColorMatrix::new(matrix.m));
            assert!(want.iter().all(|b| *b != 0x8000_0000), "{matrix:?}");
            assert_eq!(bits(ColorMatrix::IDENTITY.then(matrix)), want);
            assert_eq!(bits(matrix.then(ColorMatrix::IDENTITY)), want);
        }
    }

    /// X16 (a): hai phần tử của danh sách kẹp ở giữa (0,5), một phần tử `then` thì không (0,8).
    #[test]
    fn color_matrix_then_differs_from_list_when_clamped() {
        let (up, down) = (ColorMatrix::brightness(2.0), ColorMatrix::brightness(0.5));
        let p = [0.4, 0.4, 0.4, 0.5];
        let list = [up, down].map(|matrix| Filter::Matrix(wide(matrix)));
        assert_eq!(apply_tail(p, &list, [0, 0]), [0.25, 0.25, 0.25, 0.5]);
        assert_eq!(apply_matrix(p, &wide(up.then(down))), p);
    }
}
