//! Tham chiếu CPU của vật liệu kính (WP-GLASS `gl1`, `changes/WP-GLASS.md` A.3, C.6–C.8; chỉ test, không thuộc API,
//! không gọi mã nào của `gpu/`). Viết từ **văn bản** kế hoạch và ADR 0019 (QĐ-3, QĐ-5, QĐ-6).
//!
//! # Phạm vi
//! Mọi hàm tính **một pixel**, màu RGBA tuyến tính premultiplied `f64` ([`Lin`]), không lượng tử hoá trung gian:
//! - hạt: băm nguyên 32 bit ([`noise_hash`], C-G3), áp theo alpha ([`apply_noise`], A.3.1);
//! - `ColorMatrix` năm bước ([`apply_matrix`], QĐ-6) và hàm chuẩn hoá hệ số ([`normalize`], C-G10, Q-G12);
//! - đuôi bộ lọc nội dung theo đúng thứ tự danh sách ([`apply_tail`]), sau khi nhân mặt nạ ([`content_term`], A.3.3);
//! - tầng nền của kính ([`backdrop_term`]): ma trận màu → `tint` → hạt → viền sáng (QĐ-5);
//! - pixel của lớp kính ([`glass_pixel`]) và của phương án lùi ([`fallback_pixel`], A.3.5), ghép bằng công thức duy nhất
//!   [`compose`].
//!
//! Đầu vào `n0` là nền **đã mờ** tại pixel: phần thu nền và làm mờ thuộc tham chiếu backdrop (WP-BACKDROP `bk1`, chưa
//! có), cũng như mô hình khoảng 8 bit của ảnh kính.
//!
//! # Opus quyết tạm 2026-12-23
//! Dạng viền và [`RIM_WIDTH_DP`] (Q-G1), [`GLASS_NOISE_SEED`] và hàm băm (Q-G2), lùi không hạt không viền (Q-G5) theo
//! ủy quyền của chủ dự án; phần ghi "tạm" trong kế hoạch còn chờ chủ dự án xem ảnh. Đổi quyết định thì sửa ở đây cùng
//! kỳ vọng tính tay trong `tests.rs`.

#[cfg(test)]
mod tests;

use super::layer_ref::{Lin, RoundedBox, compose, over, scale};

/// Bề rộng viền sáng, dp (Q-G1: (a), tạm).
pub(crate) const RIM_WIDTH_DP: f64 = 1.0;
/// Seed của hạt trong backdrop (Q-G2).
pub(crate) const GLASS_NOISE_SEED: u32 = 0;
/// Hệ số độ chói Rec. 709 (C-G4), trên kênh tuyến tính.
pub(crate) const LUMA: [f64; 3] = [0.2126, 0.7152, 0.0722];
/// Trần trị tuyệt đối của hệ số `ColorMatrix`: `2^64` (Q-G12, đã duyệt).
pub(crate) const COEFF_MAX: f64 = 18_446_744_073_709_551_616.0;

/// Ma trận màu 4 × 5 hàng chính, cột thứ năm là hằng số (QĐ-6).
pub(crate) type Matrix = [f64; 20];

/// Ma trận đồng nhất.
pub(crate) const IDENTITY: Matrix = [
    1.0, 0.0, 0.0, 0.0, 0.0, //
    0.0, 1.0, 0.0, 0.0, 0.0, //
    0.0, 0.0, 1.0, 0.0, 0.0, //
    0.0, 0.0, 0.0, 1.0, 0.0,
];

// ---------------------------------------------------------------- hạt (A.3.1)

/// Băm của pixel `at` (px vật lý, tương đối gốc neo, ép `u32` bù hai) và `seed`.
pub(crate) fn noise_hash(at: [i32; 2], seed: u32) -> u32 {
    // `lowbias32`: chỉ phép nguyên, nhân mod 2^32 (C-G3).
    let mix = |mut v: u32| {
        v ^= v >> 16;
        v = v.wrapping_mul(0x7feb_352d);
        v ^= v >> 15;
        v = v.wrapping_mul(0x846c_a68b);
        v ^ (v >> 16)
    };
    let [x, y] = at.map(|c| c as u32);
    mix(x ^ mix(y ^ mix(seed)))
}

/// Giá trị hạt trong `[−0,5, 0,5)`: 24 bit cao của băm.
pub(crate) fn noise_value(at: [i32; 2], seed: u32) -> f64 {
    f64::from(noise_hash(at, seed) >> 8) / 16_777_216.0 - 0.5
}

/// Cộng hạt đơn sắc vào RGB theo tỷ lệ alpha, kẹp `[0, a]`; alpha không đổi.
pub(crate) fn apply_noise(p: Lin, amount: f64, seed: u32, at: [i32; 2]) -> Lin {
    let [r, g, b, a] = p;
    if a == 0.0 {
        return p;
    }
    let grain = amount * noise_value(at, seed) * a;
    let [r, g, b] = [r, g, b].map(|c| (c + grain).clamp(0.0, a));
    [r, g, b, a]
}

// ---------------------------------------------------------------- ma trận màu (QĐ-6, A.3.4)

/// Chuẩn hoá hệ số: có phần tử không hữu hạn ⇒ [`IDENTITY`]; hữu hạn kẹp `±2^64`; `−0` ⇒ `+0`.
pub(crate) fn normalize(m: &Matrix) -> Matrix {
    if m.iter().any(|v| !v.is_finite()) {
        return IDENTITY;
    }
    m.map(|v| v.clamp(-COEFF_MAX, COEFF_MAX) + 0.0)
}

/// `brightness(b) = b · I` trên RGB.
pub(crate) fn brightness(b: f64) -> Matrix {
    let mut m = IDENTITY;
    for i in 0..3 {
        m[6 * i] = b;
    }
    m
}

/// `saturate(s)`: hàng `i` là `(1 − s) · ℓ + s · eᵢ`.
pub(crate) fn saturate(s: f64) -> Matrix {
    let mut m = IDENTITY;
    for i in 0..3 {
        for (j, l) in LUMA.into_iter().enumerate() {
            m[5 * i + j] = (1.0 - s) * l + if i == j { s } else { 0.0 };
        }
    }
    m
}

/// `grayscale(g) = saturate(1 − g)`.
pub(crate) fn grayscale(g: f64) -> Matrix {
    saturate(1.0 - g)
}

/// `contrast(c)`: `x ↦ c · x + 0,5 · (1 − c)` trên RGB.
pub(crate) fn contrast(c: f64) -> Matrix {
    let mut m = brightness(c);
    for i in 0..3 {
        m[5 * i + 4] = 0.5 * (1.0 - c);
    }
    m
}

/// Năm bước của QĐ-6: alpha 0 giữ trong suốt; bỏ nhân alpha; nhân ma trận; kẹp; nhân lại bằng alpha mới.
pub(crate) fn apply_matrix(p: Lin, m: &Matrix) -> Lin {
    let [r, g, b, a] = p;
    if a == 0.0 {
        return [0.0; 4];
    }
    let c = [r / a, g / a, b / a, a];
    let [r, g, b, a] = [0, 1, 2, 3].map(|i| {
        let row = &m[5 * i..5 * i + 5];
        let sum: f64 = row.iter().zip(c).map(|(k, x)| k * x).sum();
        (sum + row[4]).clamp(0.0, 1.0)
    });
    [r * a, g * a, b * a, a]
}

// ---------------------------------------------------------------- đuôi bộ lọc nội dung (A.3.3)

/// Một phần tử của đuôi gộp vào pass ghép.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Filter {
    /// `ColorMatrix`, hệ số đã chuẩn hoá.
    Matrix(Matrix),
    /// `Noise`.
    Noise {
        /// Biên độ `[0, 1]`.
        amount: f64,
        /// Seed của phần tử.
        seed: u32,
    },
}

/// Áp đuôi lần lượt theo thứ tự danh sách, không gộp, không sắp lại.
pub(crate) fn apply_tail(p: Lin, tail: &[Filter], at: [i32; 2]) -> Lin {
    tail.iter().fold(p, |p, f| match *f {
        Filter::Matrix(m) => apply_matrix(p, &m),
        Filter::Noise { amount, seed } => apply_noise(p, amount, seed, at),
    })
}

/// `C'`: nhân mặt nạ **trước**, rồi áp đuôi (ADR QĐ-3 bước 2).
pub(crate) fn content_term(c: Lin, m: f64, tail: &[Filter], at: [i32; 2]) -> Lin {
    apply_tail(scale(c, m), tail, at)
}

// ---------------------------------------------------------------- tầng nền của kính (QĐ-5, A.3.2)

/// Tham số kính tại lúc vẽ (đã kẹp).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Glass {
    /// Độ bão hoà.
    pub(crate) saturation: f64,
    /// Độ sáng.
    pub(crate) brightness: f64,
    /// Màu phủ, tuyến tính premultiplied.
    pub(crate) tint: Lin,
    /// Biên độ hạt `[0, 1]`.
    pub(crate) noise: f64,
    /// Độ sáng viền `[0, 1]`.
    pub(crate) highlight: f64,
}

/// Bão hoà rồi độ sáng, gộp một ma trận (một lần kẹp).
pub(crate) fn glass_matrix(g: &Glass) -> Matrix {
    let mut m = saturate(g.saturation);
    for k in &mut m[..15] {
        *k *= g.brightness;
    }
    m
}

/// Phủ viền trắng lên `n`: trọng số giảm tuyến tính từ 1 ở mép (`d_px <= 0`) tới 0 ở `d_px = width_px`.
pub(crate) fn apply_rim(n: Lin, highlight: f64, d_px: f64, width_px: f64) -> Lin {
    let w = (1.0 - d_px.max(0.0) / width_px).clamp(0.0, 1.0);
    over([highlight * w; 4], n)
}

/// Tầng nền `N` của kính từ nền đã mờ `n0`: ma trận màu → `tint` → hạt → viền.
pub(crate) fn backdrop_term(n0: Lin, g: &Glass, d_px: f64, scale: f64, at: [i32; 2]) -> Lin {
    let tinted = over(g.tint, apply_matrix(n0, &glass_matrix(g)));
    let grained = apply_noise(tinted, g.noise, GLASS_NOISE_SEED, at);
    apply_rim(grained, g.highlight, d_px, RIM_WIDTH_DP * scale)
}

// ---------------------------------------------------------------- pixel của lớp

/// Phần của lớp không phụ thuộc vật liệu.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LayerPx<'a> {
    /// Hình lớp, px vật lý.
    pub(crate) shape: RoundedBox,
    /// px vật lý trên mỗi dp.
    pub(crate) scale: f64,
    /// Opacity của lớp.
    pub(crate) opacity: f64,
    /// Nội dung lớp tại pixel, chưa nhân mặt nạ.
    pub(crate) content: Lin,
    /// Đuôi bộ lọc nội dung.
    pub(crate) tail: &'a [Filter],
}

/// Gốc neo hạt: góc trên-trái của hình **chưa cắt**, làm tròn xuống pixel nguyên.
pub(crate) fn anchor(shape: &RoundedBox) -> [i32; 2] {
    [shape.x0, shape.y0].map(|c| c.floor() as i32)
}

/// Ghép lớp tại pixel `p`; `n(d_px, at)` cho tầng nền, `at` là toạ độ hạt tương đối [`anchor`].
fn layer_pixel(b: Lin, layer: &LayerPx, p: [i32; 2], n: impl Fn(f64, [i32; 2]) -> Lin) -> Lin {
    let center = p.map(|c| f64::from(c) + 0.5);
    let [ax, ay] = anchor(&layer.shape);
    let at = [p[0] - ax, p[1] - ay];
    let m = layer.shape.mask(center);
    let content = content_term(layer.content, m, layer.tail, at);
    let n = n(layer.shape.inside_distance(center), at);
    compose(b, n, m, layer.opacity, content)
}

/// Pixel `p` (chỉ số nguyên trong khung) của lớp kính trên nền `b`, với nền đã mờ `n0`.
pub(crate) fn glass_pixel(b: Lin, n0: Lin, g: &Glass, layer: &LayerPx, p: [i32; 2]) -> Lin {
    layer_pixel(b, layer, p, |d_px, at| {
        backdrop_term(n0, g, d_px, layer.scale, at)
    })
}

/// Pixel khi backdrop lùi: tầng nền là màu đặc `fallback` (RGB tuyến tính, alpha 1), không hạt, không viền; nội dung và
/// đuôi của nó giữ nguyên (A.3.5).
pub(crate) fn fallback_pixel(b: Lin, fallback: [f64; 3], layer: &LayerPx, p: [i32; 2]) -> Lin {
    let [r, g, bl] = fallback;
    layer_pixel(b, layer, p, |_, _| [r, g, bl, 1.0])
}
