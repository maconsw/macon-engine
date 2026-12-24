//! Mô hình CPU của `fs_shadow` (chỉ test): cùng thuật toán, cùng phép và cùng thứ tự với `shadow.wgsl`, viết
//! một lần, chạy bằng `f32` (mô hình của shader, đọc đúng instance do bộ mã hoá sinh, `n = SEGMENTS`) và bằng
//! `f64` (mô hình của thuật toán, số đoạn `n` là tham số; `n` rất lớn thì gần tích phân đúng).
//!
//! `Φ` là xấp xỉ Abramowitz–Stegun 7.1.28 ở cả hai kiểu (sai số tuyệt đối `<= 1,5·10⁻⁷` mỗi `Φ`, test
//! `phi_matches_the_reference_erf`), để mô hình `f64` đo đúng sai số cầu phương và cắt cửa sổ của thuật toán.

use std::ops::{Add, Div, Mul, Neg, Sub};

use super::{SHADOW_FLOATS, WINDOW_SIGMAS};

/// Số thực của mô hình (`f32` hoặc `f64`).
pub(crate) trait Real:
    Copy
    + PartialOrd
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + Div<Output = Self>
    + Neg<Output = Self>
{
    /// Hằng (làm tròn về kiểu như literal WGSL).
    fn of(v: f64) -> Self;
    /// Căn bậc hai.
    fn sqrt(self) -> Self;
    /// Trị tuyệt đối.
    fn abs(self) -> Self;
    /// Đổi sang `f64` (để so).
    fn wide(self) -> f64;
}

impl Real for f32 {
    fn of(v: f64) -> Self {
        v as f32
    }
    fn sqrt(self) -> Self {
        f32::sqrt(self)
    }
    fn abs(self) -> Self {
        f32::abs(self)
    }
    fn wide(self) -> f64 {
        f64::from(self)
    }
}

impl Real for f64 {
    fn of(v: f64) -> Self {
        v
    }
    fn sqrt(self) -> Self {
        f64::sqrt(self)
    }
    fn abs(self) -> Self {
        f64::abs(self)
    }
    fn wide(self) -> f64 {
        self
    }
}

fn min<R: Real>(a: R, b: R) -> R {
    if b < a { b } else { a }
}

fn max<R: Real>(a: R, b: R) -> R {
    if b > a { b } else { a }
}

/// `clamp` của WGSL: `min(max(e, lo), hi)`.
fn clamp<R: Real>(e: R, lo: R, hi: R) -> R {
    min(max(e, lo), hi)
}

/// `|z|` lớn hơn số này thì `Φ` bão hoà (`Φ(−5)` ≈ 2,9·10⁻⁷).
const PHI_LIMIT: f64 = 5.0;
/// `1/√2`; literal `0.70710678` của shader là cùng số khi làm tròn về `f32`.
const FRAC_1_SQRT_2: f64 = std::f64::consts::FRAC_1_SQRT_2;
const A: [f64; 6] = [
    0.070_523_078_4,
    0.042_282_012_3,
    0.009_270_527_2,
    0.000_152_014_3,
    0.000_276_567_2,
    0.000_043_063_8,
];

/// `Φ(z) = ½(1 + erf(z/√2))`, `erf` theo Abramowitz–Stegun 7.1.28 (`shadow_phi` của shader).
pub(crate) fn phi<R: Real>(z: R) -> R {
    let x = min(z.abs(), R::of(PHI_LIMIT)) * R::of(FRAC_1_SQRT_2);
    let one = R::of(1.0);
    let p = one
        + x * (R::of(A[0])
            + x * (R::of(A[1])
                + x * (R::of(A[2]) + x * (R::of(A[3]) + x * (R::of(A[4]) + x * R::of(A[5]))))));
    let p2 = p * p;
    let p4 = p2 * p2;
    let p8 = p4 * p4;
    let p16 = p8 * p8;
    let tail = R::of(0.5) / p16;
    if z >= R::of(0.0) { one - tail } else { tail }
}

fn arc_t<R: Real>(u: R, b: R, r: R) -> R {
    b - r + r * (R::of(2.0) * u / (R::of(1.0) + u * u))
}

fn arc_w<R: Real>(u: R, a: R, r: R) -> R {
    a - r + r * ((R::of(1.0) - u * u) / (R::of(1.0) + u * u))
}

fn u_of_t<R: Real>(t: R, b: R, r: R) -> R {
    let v = clamp((t - (b - r)) / r, R::of(0.0), R::of(1.0));
    v / (R::of(1.0) + (R::of(1.0) - v * v).sqrt())
}

fn u_of_w<R: Real>(w: R, a: R, r: R) -> R {
    let q = clamp((w - (a - r)) / r, R::of(0.0), R::of(1.0));
    ((R::of(1.0) - q) / (R::of(1.0) + q)).sqrt()
}

fn mass<R: Real>(u: R, y: R, b: R, r: R, sigma: R) -> R {
    phi((arc_t(u, b, r) - y) / sigma)
}

/// Dải góc trên (`t ∈ [b − r, b]`) của mặt nạ mờ tại `(x, y)` (`shadow_band` của shader).
fn band<R: Real>(x: R, y: R, a: R, b: R, r: R, sigma: R, n: u32) -> R {
    let window = R::of(f64::from(WINDOW_SIGMAS)) * sigma;
    let t_lo = max(b - r, y - window);
    let t_hi = min(b, y + window);
    if t_lo >= t_hi {
        return R::of(0.0);
    }
    let u_lo = u_of_t(t_lo, b, r);
    let u_hi = u_of_t(t_hi, b, r);
    let mut total = R::of(0.0);
    for side in 0..2u32 {
        let sgn = if side == 0 { R::of(1.0) } else { R::of(-1.0) };
        let m = -sgn * x;
        let ua = clamp(u_of_w(m + window, a, r), u_lo, u_hi);
        let ub = clamp(u_of_w(m - window, a, r), u_lo, u_hi);
        let mut term = if side == 0 {
            mass(ua, y, b, r, sigma) - mass(u_lo, y, b, r, sigma)
        } else {
            mass(u_hi, y, b, r, sigma) - mass(ub, y, b, r, sigma)
        };
        if ub > ua {
            let du = (ub - ua) / R::of(f64::from(n));
            let mut prev = mass(ua, y, b, r, sigma);
            for k in 0..n {
                let next = mass(ua + du * R::of(f64::from(k + 1)), y, b, r, sigma);
                let w = arc_w(ua + du * (R::of(f64::from(k)) + R::of(0.5)), a, r);
                term = term + (next - prev) * phi((x + sgn * w) / sigma);
                prev = next;
            }
        }
        total = total + sgn * term;
    }
    total
}

/// Mặt nạ mờ (Gaussian σ > 0) của hình nửa cạnh `(a, b)`, bán kính `r`, tại toạ độ cục bộ `(x, y)`
/// (`shadow_blur` của shader), chưa kẹp.
pub(crate) fn blur<R: Real>(x: R, y: R, a: R, b: R, r: R, sigma: R, n: u32) -> R {
    let yb = b - r;
    let mut v = (phi((x + a) / sigma) - phi((x - a) / sigma))
        * (phi((yb - y) / sigma) - phi((-yb - y) / sigma));
    if r > R::of(0.0) {
        v = v + band(x, y, a, b, r, sigma, n) + band(x, -y, a, b, r, sigma, n);
    }
    v
}

/// `rounded_box_distance` của `rect.wgsl`.
pub(crate) fn rounded_box_distance<R: Real>(p: [R; 2], half: [R; 2], radius: R) -> R {
    let qx = p[0].abs() - half[0] + radius;
    let qy = p[1].abs() - half[1] + radius;
    let ox = max(qx, R::of(0.0));
    let oy = max(qy, R::of(0.0));
    (ox * ox + oy * oy).sqrt() + min(max(qx, qy), R::of(0.0)) - radius
}

/// `thin_cover` của `rect.wgsl`.
fn thin_cover<R: Real>(p: [R; 2], half: [R; 2]) -> R {
    let axis = |p: R, h: R| {
        let raw = min(R::of(0.5) - (p.abs() - h), R::of(2.0) * h);
        clamp(raw, R::of(0.0), R::of(1.0))
    };
    axis(p[0], half[0]) * axis(p[1], half[1])
}

/// Giá trị premultiplied của bóng `inst` (bố cục của `shadow::shadow_instance`) tại tâm pixel `p`
/// (`fs_shadow` của shader), với `n` đoạn cầu phương.
pub(crate) fn fragment<R: Real>(inst: &[R; SHADOW_FLOATS], p: [R; 2], n: u32) -> [R; 4] {
    let zero = R::of(0.0);
    let one = R::of(1.0);
    let half = R::of(0.5);
    let shape_half = [inst[2] * half, inst[3] * half];
    let local = [
        p[0] - (inst[0] + shape_half[0]),
        p[1] - (inst[1] + shape_half[1]),
    ];
    let d = rounded_box_distance(local, shape_half, inst[12]);
    let inner = inst[22] > half;
    let clip = if min(shape_half[0], shape_half[1]) < half {
        // `is_thin` của `rect.wgsl`; hình rỗng có độ phủ 0.
        let inset = if inner { inst[15] } else { zero };
        let cover = thin_cover(local, [shape_half[0] - inset, shape_half[1] - inset]);
        if inner { cover } else { one - cover }
    } else if inner {
        clamp(half - (d + inst[15]), zero, one)
    } else {
        one - clamp(half - d, zero, one)
    };
    if clip <= zero {
        return [zero; 4];
    }
    let target_half = [inst[6] * half, inst[7] * half];
    let mut mask = zero;
    if target_half[0] > zero && target_half[1] > zero {
        let local = [
            p[0] - (inst[4] + target_half[0]),
            p[1] - (inst[5] + target_half[1]),
        ];
        let raw = if inst[14] > zero {
            blur(
                local[0],
                local[1],
                target_half[0],
                target_half[1],
                inst[13],
                inst[14],
                n,
            )
        } else {
            half - rounded_box_distance(local, target_half, inst[13])
        };
        mask = clamp(raw, zero, one);
    }
    let cover = if inner {
        (one - mask) * clip
    } else {
        mask * clip
    };
    [
        inst[8] * cover,
        inst[9] * cover,
        inst[10] * cover,
        inst[11] * cover,
    ]
}
