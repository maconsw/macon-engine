//! Tham chiếu và mô hình CPU của `Blur`/`DropShadow` trên lớp (WP-BLUR `bl1`, `changes/WP-BLUR.md` 6.2; chỉ test,
//! không thuộc API, không gọi mã nào của `gpu/`). Viết từ **văn bản** kế hoạch (3.3–3.7, phụ lục A), không đọc mã
//! sản phẩm của blur (`gpu/blur_plan.rs` chưa có ở bước này).
//!
//! # Toạ độ
//! Mọi ảnh là ảnh của một target `T` cỡ `w × h` texel (`w`, `h` bội 8: lưới neo `a + 8ℤ²` của 3.3): texel `(x, y)` có
//! tâm `T.min + (x + 0,5, y + 0,5)` ở pixel khung. Đọc ngoài `[0, w) × [0, h)` trả 0 (Q-B9, C-B5). Texel `(i, j)` của
//! mức `d` phủ texel đầy đủ `d·(i, j) + [0, d)²`.
//!
//! # Bốn phần (6.2)
//! - **(a) Lý tưởng** ([`ideal`], [`ideal_line`]): Gaussian rời rạc `f64` lấy mẫu trên lưới pixel, nhân cắt `6σ`
//!   ([`IDEAL_CUT_SIGMAS`]) chuẩn hoá, không hạ mẫu. `DropShadow` mờ: nhân lấy mẫu tại `p − off − q` (offset lẻ pixel
//!   không làm tròn), chuẩn hoá theo đúng các mẫu đã lấy; bóng sắc: song tuyến tại `p − off` (định nghĩa của C-B16).
//!   Đây không phải Gaussian liên tục tích phân trên pixel hộp (8.3).
//! - **(b) Thuật toán** ([`run`] với [`Store::Exact`]; bản một trục [`blur_line`]): đúng bảng P-B (3.5) bằng `f64`,
//!   không lượng tử trung gian: `Down` hộp `d × d`, nhân `K = ⌈4σ'⌉` chuẩn hoá (tính lại ở đây, [`kernel`]), `Up`
//!   song tuyến tại `u = (p + 0,5)/d − 0,5`, `Merge` `Cm + (1 − a_Cm)·col·Ã`, mặt nạ theo định nghĩa `src` của 3.5
//!   (`M(q)` nhân vào từng texel ở bước đầu, trước trung bình, chập và nội suy; nguồn bóng là `α(src)`).
//! - **(c) Khoảng** ([`run`] với [`Store::Quantize`]): như (b), nhưng mỗi lần ghi target 8 bit sinh `[lo, hi]` mỗi
//!   kênh bằng [`layer_ref::round_options`] (một định nghĩa với WP-LAYER, `ε_q` là tham số, [`layer_ref::EPS_Q`] cho
//!   cổng). Kênh màu lưu sRGB của giá trị tuyến tính premultiplied, alpha lưu tuyến tính; ảnh alpha của bóng ghi
//!   `(0, 0, 0, a)`, chỉ mô hình kênh alpha. Mọi pass đơn điệu theo từng đầu vào (trọng số `≥ 0`), trừ `Merge` và
//!   ghép giảm theo alpha của `Cm`/`C` ở kênh màu: đầu `lo` lấy alpha `hi` và ngược lại. Mặt nạ `M` coi là chính
//!   xác (sai số `ε_M` của SDF thêm ở `bl6` khi `L-b5` có mã). Lần ghi cuối (ghép lên nền) cũng theo `ε_q`, như A.4.
//! - **(d) Kế hoạch** ([`plan_layer`], [`ladder`]): chuỗi hiệu dụng `E*`, lề, `T` (gốc neo, `align8_a`), `Out(L)`,
//!   byte target theo P-B, byte uniform (số pass × stride ô của bố trí U-B 3.7), thang H-B với nhu cầu hai phần (3.6),
//!   `effect_passes`, `effects_degraded`, `effects_skipped`. Thang viết theo thủ tục **liệt kê** (cài đặt thứ hai của
//!   A.6), không theo vòng lặp của 3.6.
//!
//! # Kiểm đầu vào
//! Ba mô hình ảnh ([`run`], [`ideal`], [`composite`]) dựng một [`Input`] từ tham số và gọi **một** hàm kiểm [`check`]
//! trước mọi việc khác (cỡ, lưới, bộ nhớ, mặt nạ, miền giá trị của từng loại kênh theo một bảng [`domain`], thứ tự
//! cận `lo ≤ hi`, miền σ và offset, bậc, `ε_q`, opacity ⇒ [`RefError::InvalidInput`]); không mô hình nào có bản kiểm
//! riêng. Các phép một trục ([`blur_line`], [`ideal_line`],
//! [`resample_line`], ...) là nhân riêng của module: chỉ mô hình (sau [`check`]) và test của module gọi chúng.
//!
//! # Trần công việc
//! [`run`] ((b), (c)) và [`ideal`] ((a)) ước lượng công việc sau [`check`] và trước khi cấp bộ đệm ([`work`],
//! [`ideal_work`] với nhân `⌈6σ⌉`); vượt [`MAX_WORK`] ⇒ [`RefError::TooLarge`], như `MAX_CONVOLUTION_WORK` của
//! `shadow_ref`. Ước lượng bão hoà nên không tràn số. Số đo đặt trần: mục kết quả `bl1` của kế hoạch. Trần công việc
//! không chặn bộ nhớ: [`check`] còn so byte của các kênh mô hình sẽ giữ cùng lúc ([`model_bytes`]) với
//! [`MAX_MODEL_BYTES`] trước mọi bản sao.

#[cfg(test)]
mod tests;

use super::layer_ref::{self, Code, Lin};

// ---------------------------------------------------------------- hằng (văn bản kế hoạch 3.3, 3.7)

/// Nhân của thuật toán cắt ở `⌈4σ'⌉` mỗi phía (Q-B2, C-B2).
pub(crate) const CUT_SIGMAS: f64 = 4.0;
/// Nhân của lý tưởng cắt ở `⌈6σ⌉` mỗi phía (6.1 G-B1, 6.2 (a)); khối lượng bỏ đi `< 2e-9`.
pub(crate) const IDEAL_CUT_SIGMAS: f64 = 6.0;
/// Ngưỡng đồng nhất (3.3): `Blur` có `σ_px` nhỏ hơn bị bỏ khỏi `E*`; `DropShadow` thành bóng sắc.
pub(crate) const SIGMA_IDENTITY_PX: f64 = 0.25;
/// Trần σ ở pixel vật lý (3.3, X13).
pub(crate) const MAX_BLUR_SIGMA_PX: f32 = 256.0;
/// `d_σ` là `d` nhỏ nhất trong {1, 2, 4, 8} có `σ_px / d` không quá số này (ADR 0019 QĐ-8).
pub(crate) const MAX_SIGMA_PER_LEVEL: f64 = 8.0;
/// Bậc hạ thô nhất.
pub(crate) const MAX_LEVEL: u32 = 8;
/// Bước lưới của `T` (Q-B10): bội 8 px tính từ gốc neo.
pub(crate) const GRID_PX: i64 = 8;
/// Kẹp từng thành phần offset sau khi nhân scale (3.1, như `plan_shadow`).
pub(crate) const OFFSET_CLAMP_PX: f32 = 16_384.0;
/// Byte mỗi texel của mọi target (định dạng đích 8 bit RGBA, C-B7).
pub(crate) const BYTES_PER_TEXEL: u64 = 4;
/// `max_texture_dimension_2d` hiệu lực (`Limits::default()`, 2.1, 3.10): `T` có cạnh lớn hơn ⇒ `TooLarge` ⇒ lùi cả
/// lớp (3.4 "Giới hạn cạnh").
pub(crate) const MAX_TEXTURE_DIM_2D: i64 = 8192;
/// Trần công việc của một lần [`run`] hay [`ideal`] (đơn vị của [`work`], [`ideal_work`]). Số đo `bl1` trên home1
/// (bản debug, khoảng `EPS_Q`, `blur_ref_cost_report`): 27–48 ns mỗi đơn vị, nên trần ≈ 30–50 s; cảnh `Blur` lớn nhất
/// của `bl5` (σ 128 px, `T` 1.120 × 1.120) cần 120.422.400 đơn vị (3,3 s), dưới trần 8,9 lần.
pub(crate) const MAX_WORK: u64 = 1 << 30;

/// Lỗi của tham chiếu: đầu vào ngoài miền hoặc quá lớn; không kẹp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RefError {
    /// Đầu vào bị [`check`] từ chối: cỡ 0 hay cạnh quá [`MAX_TEXTURE_DIM_2D`], target có cạnh không bội 8, bộ nhớ
    /// trung gian quá [`MAX_MODEL_BYTES`], kênh hay mặt nạ khác cỡ hoặc có giá trị ngoài miền ([`domain`]), cận trên
    /// dưới cận dưới, σ ngoài miền, offset ngoài `±OFFSET_CLAMP_PX`, màu ngoài `[0, 1]`, bậc ngoài {1, 2, 4, 8}, bóng
    /// sắc ở bậc khác 1, `ε_q` ngoài `[0, 0,5]`, opacity ngoài `[0, 1]`.
    InvalidInput,
    /// Ước lượng công việc vượt [`MAX_WORK`].
    TooLarge,
}

// ---------------------------------------------------------------- nhân, bậc, tầm (3.3)

/// Bán kính nhân `⌈cut · σ⌉`; ép kiểu `f64 → usize` bão hoà (NaN ⇒ 0, quá lớn ⇒ `usize::MAX`).
pub(crate) fn kernel_radius(sigma: f64, cut: f64) -> usize {
    (cut * sigma).ceil() as usize
}

/// Điều kiện trước của các nhân một trục: `0 < σ ≤ MAX_BLUR_SIGMA_PX` (σ của bước sau [`check`], hay `σ/d`), nên
/// bán kính `⌈6σ⌉ ≤ 1.536` và mọi ép kiểu sang `i64` đúng. σ = 0 cho nhân NaN.
fn assert_kernel_sigma(sigma: f64) {
    assert!(
        sigma > 0.0 && sigma <= f64::from(MAX_BLUR_SIGMA_PX),
        "σ {sigma} ngoài miền của nhân"
    );
}

/// Số mẫu `2K + 1` của nhân `⌈cut · σ⌉`, bão hoà: không tràn kể cả khi σ ngoài miền (`K` có thể là `usize::MAX`).
fn taps(sigma: f64, cut: f64) -> u64 {
    (kernel_radius(sigma, cut) as u64)
        .saturating_mul(2)
        .saturating_add(1)
}

/// Nhân Gaussian rời rạc `w_j = exp(−j²/(2σ²))`, `|j| ≤ ⌈cut · σ⌉`, chuẩn hoá tổng 1 (`f64`). Chỉ số `j + K`.
/// σ trong miền của [`assert_kernel_sigma`], `cut ∈ (0, 6]`.
pub(crate) fn kernel(sigma: f64, cut: f64) -> Vec<f64> {
    assert_kernel_sigma(sigma);
    assert!(cut > 0.0 && cut <= IDEAL_CUT_SIGMAS, "cắt {cut}");
    let k = kernel_radius(sigma, cut) as i64;
    let w: Vec<f64> = (-k..=k)
        .map(|j| {
            let x = j as f64;
            (-(x * x) / (2.0 * sigma * sigma)).exp()
        })
        .collect();
    let sum: f64 = w.iter().sum();
    w.into_iter().map(|v| v / sum).collect()
}

/// `d_σ`: bậc nhỏ nhất trong {1, 2, 4, 8} có `σ_px / d ≤ 8`; không có ⇒ 8.
pub(crate) fn d_sigma(sigma_px: f64) -> u32 {
    [1, 2, 4, 8]
        .into_iter()
        .find(|&d| sigma_px / f64::from(d) <= MAX_SIGMA_PER_LEVEL)
        .unwrap_or(MAX_LEVEL)
}

/// `K = ⌈4σ'⌉` với `σ' = σ_px / d`.
pub(crate) fn level_radius(sigma_px: f64, d: u32) -> usize {
    kernel_radius(sigma_px / f64::from(d), CUT_SIGMAS)
}

/// Tầm của thuật toán ở bậc `d` (3.3): `d = 1` ⇒ `K`; `d > 1` ⇒ `d·K + 3d/2 − 1`. Bão hoà ở `i64::MAX` (σ ngoài miền
/// cho `K` tới `usize::MAX`; ép `as i64` thì ra số âm).
pub(crate) fn reach_at(sigma_px: f64, d: u32) -> i64 {
    let k = i64::try_from(level_radius(sigma_px, d)).unwrap_or(i64::MAX);
    let d = i64::from(d);
    if d == 1 {
        k
    } else {
        d.saturating_mul(k).saturating_add(3 * d / 2 - 1)
    }
}

/// `reach(σ_px)`: tầm ở bậc thô nhất `d = 8` (ADR 0019 QĐ-12), `8·⌈σ_px/2⌉ + 11`.
pub(crate) fn reach(sigma_px: f64) -> i64 {
    reach_at(sigma_px, MAX_LEVEL)
}

// ---------------------------------------------------------------- phép một trục (đọc ngoài biên = 0)
//
// Nhân riêng của module: không kiểm đầu vào (đã [`check`] ở mô hình gọi chúng); test của module gọi trực tiếp với
// tham số trong miền.

fn at(src: &[f64], i: i64) -> f64 {
    usize::try_from(i)
        .ok()
        .and_then(|i| src.get(i))
        .copied()
        .unwrap_or(0.0)
}

/// Chập một trục với nhân đối xứng `w` (độ dài `2K + 1`), cùng độ dài; ngoài biên là 0.
fn conv_line(src: &[f64], w: &[f64]) -> Vec<f64> {
    let k = (w.len() / 2) as i64;
    (0..src.len() as i64)
        .map(|p| {
            let mut acc = 0.0;
            for (j, wj) in (-k..=k).zip(w) {
                acc += wj * at(src, p + j);
            }
            acc
        })
        .collect()
}

/// `Down` một trục: trung bình hộp `d` texel, độ dài `n / d` (`n` bội `d`).
fn down_line(src: &[f64], d: usize) -> Vec<f64> {
    src.chunks_exact(d)
        .map(|c| c.iter().sum::<f64>() / d as f64)
        .collect()
}

/// Lấy mẫu song tuyến một trục của ảnh mức `d` tại `u = (p + 0,5 − off)/d − 0,5` cho `p = 0..n_out` (texel ngoài
/// mức là 0). `Up` là `off = 0`; ảnh bóng của `Merge` là `off` = thành phần offset (px). Chỉ số `j0` ép kiểu bão hoà
/// và `j0 + 1` bão hoà: offset ngoài miền (bị [`check`] chặn ở mô hình) không tràn số.
fn resample_line(src: &[f64], d: usize, n_out: usize, off: f64) -> Vec<f64> {
    (0..n_out)
        .map(|p| {
            let u = (p as f64 + 0.5 - off) / d as f64 - 0.5;
            let j0 = u.floor();
            let f = u - j0;
            let j0 = j0 as i64;
            (1.0 - f) * at(src, j0) + f * at(src, j0.saturating_add(1))
        })
        .collect()
}

/// Thuật toán `Blur` một trục ở bậc `d` với cắt `cut` (chỉ để test so cắt khác; sản phẩm là [`CUT_SIGMAS`]).
fn blur_line_cut(src: &[f64], sigma_px: f64, d: u32, cut: f64) -> Vec<f64> {
    let w = kernel(sigma_px / f64::from(d), cut);
    if d == 1 {
        return conv_line(src, &w);
    }
    let d = d as usize;
    resample_line(&conv_line(&down_line(src, d), &w), d, src.len(), 0.0)
}

/// Thuật toán `Blur` một trục ở bậc `d` (cắt `⌈4σ'⌉`): `d = 1` chập; `d > 1` `Down`, chập ở `σ/d`, `Up`. Ảnh 2D của
/// [`run`] là các phép này theo hàng rồi theo cột, nên với nội dung tách được (rect) ảnh 2D là tích ngoài của hai
/// trục (test G-B1 dùng điều này, và kiểm nó với [`run`]).
fn blur_line(src: &[f64], sigma_px: f64, d: u32) -> Vec<f64> {
    blur_line_cut(src, sigma_px, d, CUT_SIGMAS)
}

/// Lý tưởng một trục: chập nhân `⌈6σ⌉` chuẩn hoá ở độ phân giải đầy đủ.
fn ideal_line(src: &[f64], sigma_px: f64) -> Vec<f64> {
    conv_line(src, &kernel(sigma_px, IDEAL_CUT_SIGMAS))
}

/// Phần lẻ `m'` để dịch bóng `0 ≤ σ < 0,25` px theo WP-BLUR 11.8 (#325), thay phần lẻ `r ∈ [0, 1)` của offset. σ = 0
/// cho đúng `r`; σ tiến tới 0,25 cho trọng số texel xa của nhân lệch pha ở 0,25 px. Trộn trong thang mũ 1/2,4 để mã
/// sRGB đổi đều theo σ; `r > 0,5` lấy đối xứng. Chưa nối vào mô hình hay bộ vẽ (việc của `bl6`).
fn shadow_fraction(sigma: f64, r: f64) -> f64 {
    assert!((0.0..SIGMA_IDENTITY_PX).contains(&sigma), "σ {sigma}");
    assert!((0.0..1.0).contains(&r), "phần lẻ {r}");
    let m = r.min(1.0 - r);
    if m == 0.0 {
        return 0.0;
    }
    let t = sigma / SIGMA_IDENTITY_PX;
    // Tỉ số hai trọng số ở σ = 0,25: exp((1 − 2m)/(2 · 0,25²)) = exp(8(1 − 2m)).
    let q = 1.0 / (1.0 + (8.0 * (1.0 - 2.0 * m)).exp());
    let v = ((1.0 - t) * m.powf(1.0 / 2.4) + t * q.powf(1.0 / 2.4)).powf(2.4);
    if r <= 0.5 { v } else { 1.0 - v }
}

/// Nhân một trục của bóng `d = 1` có phần lẻ offset `r ∈ [0, 1)` (WP-BLUR 11.8): chỉ số `j + K`, `j ∈ −K..=K + 1`,
/// tổng 1. Dưới 0,25 px là hai texel với [`shadow_fraction`] (`K = 0`); từ 0,25 px là Gaussian rời rạc lấy mẫu tại
/// `j − r`, cắt `K = ⌈4σ⌉`.
fn shadow_kernel(sigma: f64, r: f64) -> Vec<f64> {
    if sigma < SIGMA_IDENTITY_PX {
        let f = shadow_fraction(sigma, r);
        return vec![1.0 - f, f];
    }
    assert_kernel_sigma(sigma);
    assert!((0.0..1.0).contains(&r), "phần lẻ {r}");
    let k = kernel_radius(sigma, CUT_SIGMAS) as i64;
    let w: Vec<f64> = (-k..=k + 1)
        .map(|j| {
            let x = j as f64 - r;
            if x.abs() <= k as f64 {
                (-(x * x) / (2.0 * sigma * sigma)).exp()
            } else {
                0.0
            }
        })
        .collect();
    let sum: f64 = w.iter().sum();
    w.into_iter().map(|v| v / sum).collect()
}

/// Lý tưởng một trục của ảnh bóng dịch `off`: `out(p) = Σ_q g(p − off − q)·src(q) / Σ_q g(p − off − q)`, `q` nguyên
/// với `|p − off − q| ≤ ⌈6σ⌉`; `off` nguyên cho đúng [`ideal_line`] dịch `off`. Điều kiện trước: σ như
/// [`assert_kernel_sigma`], `|off| ≤ OFFSET_CLAMP_PX` (nên hai cận của `q` ép kiểu đúng, tầm `2⌈6σ⌉ + 1`).
fn ideal_shift_line(src: &[f64], sigma_px: f64, off: f64) -> Vec<f64> {
    assert_kernel_sigma(sigma_px);
    assert!(
        off.abs() <= f64::from(OFFSET_CLAMP_PX),
        "offset {off} ngoài miền"
    );
    let r = kernel_radius(sigma_px, IDEAL_CUT_SIGMAS) as f64;
    (0..src.len())
        .map(|p| {
            let base = p as f64 - off;
            let (q0, q1) = ((base - r).ceil() as i64, (base + r).floor() as i64);
            let (mut acc, mut sum) = (0.0, 0.0);
            for q in q0..=q1 {
                let t = base - q as f64;
                let g = (-(t * t) / (2.0 * sigma_px * sigma_px)).exp();
                acc += g * at(src, q);
                sum += g;
            }
            acc / sum
        })
        .collect()
}

// ---------------------------------------------------------------- ảnh

/// Một kênh của ảnh target, hàng trước.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Plane {
    /// Số cột.
    pub(crate) w: usize,
    /// Số hàng.
    pub(crate) h: usize,
    /// Giá trị, chỉ số `y·w + x`.
    pub(crate) v: Vec<f64>,
}

impl Plane {
    /// Ảnh từ giá trị; `v.len()` phải bằng `w·h`.
    pub(crate) fn new(w: usize, h: usize, v: Vec<f64>) -> Self {
        assert_eq!(v.len(), w * h, "Plane {w}×{h}");
        Self { w, h, v }
    }

    /// Ảnh hằng.
    pub(crate) fn filled(w: usize, h: usize, value: f64) -> Self {
        Self::new(w, h, vec![value; w * h])
    }

    /// Giá trị texel `(x, y)`.
    pub(crate) fn at(&self, x: usize, y: usize) -> f64 {
        self.v[y * self.w + x]
    }

    /// Áp phép một trục cho từng hàng.
    pub(crate) fn rows(&self, f: impl Fn(&[f64]) -> Vec<f64>) -> Self {
        let mut v = Vec::new();
        let mut w = 0;
        for row in self.v.chunks_exact(self.w.max(1)).take(self.h) {
            let out = f(row);
            w = out.len();
            v.extend(out);
        }
        Self::new(w, self.h, v)
    }

    /// Áp phép một trục cho từng cột.
    pub(crate) fn cols(&self, f: impl Fn(&[f64]) -> Vec<f64>) -> Self {
        let mut h = 0;
        let cols: Vec<Vec<f64>> = (0..self.w)
            .map(|x| {
                let col: Vec<f64> = (0..self.h).map(|y| self.at(x, y)).collect();
                let out = f(&col);
                h = out.len();
                out
            })
            .collect();
        let mut v = vec![0.0; self.w * h];
        for (x, col) in cols.iter().enumerate() {
            for (y, value) in col.iter().enumerate() {
                v[y * self.w + x] = *value;
            }
        }
        Self::new(self.w, h, v)
    }

    /// Phép từng texel.
    pub(crate) fn map(&self, f: impl Fn(f64) -> f64) -> Self {
        Self::new(self.w, self.h, self.v.iter().map(|&a| f(a)).collect())
    }

    /// Phép từng texel trên hai ảnh cùng cỡ.
    pub(crate) fn zip(&self, other: &Self, f: impl Fn(f64, f64) -> f64) -> Self {
        assert_eq!((self.w, self.h), (other.w, other.h));
        let v = self
            .v
            .iter()
            .zip(&other.v)
            .map(|(&a, &b)| f(a, b))
            .collect();
        Self::new(self.w, self.h, v)
    }
}

/// Ảnh RGBA tuyến tính premultiplied, bốn kênh cùng cỡ.
pub(crate) type Rgba = [Plane; 4];

/// Ảnh hằng một màu.
pub(crate) fn filled(w: usize, h: usize, color: Lin) -> Rgba {
    color.map(|c| Plane::filled(w, h, c))
}

/// Rect mép nguyên `[x0, x1) × [y0, y1)` (texel) màu `color` (premultiplied) trên nền trong suốt.
pub(crate) fn rect_image(w: usize, h: usize, rect: [usize; 4], color: Lin) -> Rgba {
    let [x0, y0, x1, y1] = rect;
    color.map(|c| {
        let v = (0..w * h)
            .map(|i| {
                let (x, y) = (i % w, i / w);
                if (x0..x1).contains(&x) && (y0..y1).contains(&y) {
                    c
                } else {
                    0.0
                }
            })
            .collect();
        Plane::new(w, h, v)
    })
}

/// Mặt nạ `M` của hộp bo góc (pixel khung) tại tâm từng texel của `T` (gốc `origin` = `T.min`), dùng
/// [`layer_ref::RoundedBox::mask`] (định nghĩa SDF của WP-LAYER).
pub(crate) fn mask_plane(
    w: usize,
    h: usize,
    origin: [f64; 2],
    shape: &layer_ref::RoundedBox,
) -> Plane {
    let v = (0..w * h)
        .map(|i| {
            let p = [
                origin[0] + (i % w) as f64 + 0.5,
                origin[1] + (i / w) as f64 + 0.5,
            ];
            shape.mask(p)
        })
        .collect();
    Plane::new(w, h, v)
}

fn masked(img: &Rgba, mask: Option<&Plane>) -> Rgba {
    match mask {
        Some(m) => img.clone().map(|c| c.zip(m, |a, b| b * a)),
        None => img.clone(),
    }
}

// ---------------------------------------------------------------- bước của chuỗi (px)

/// Một bước của chuỗi hiệu dụng `E*` ở pixel vật lý (đã nhân scale, đã kẹp; 3.1, 3.3).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum StepPx {
    /// `Blur` với `σ_px ≥ 0,25`.
    Blur {
        /// σ (px).
        sigma: f64,
    },
    /// `DropShadow` có alpha màu `> 0`; `σ_px < 0,25` là bóng sắc.
    DropShadow {
        /// Offset (px).
        offset: [f64; 2],
        /// σ (px).
        sigma: f64,
        /// Màu tuyến tính premultiplied (alpha màu nhân vào), mỗi kênh trong `[0, 1]`.
        color: Lin,
    },
}

impl StepPx {
    /// Bóng sắc (chỉ dịch).
    pub(crate) fn is_sharp(&self) -> bool {
        matches!(*self, Self::DropShadow { sigma, .. } if sigma < SIGMA_IDENTITY_PX)
    }

    fn sigma(&self) -> f64 {
        match *self {
            Self::Blur { sigma } | Self::DropShadow { sigma, .. } => sigma,
        }
    }

    /// Bậc `Full` (`d_σ`); bóng sắc là 1.
    pub(crate) fn full_level(&self) -> u32 {
        if self.is_sharp() {
            1
        } else {
            d_sigma(self.sigma())
        }
    }

    /// Bậc ở nấc hạ `k` (3.3): `min(8, d_σ · 2^k)`; bóng sắc luôn 1.
    pub(crate) fn level(&self, k: u32) -> u32 {
        if self.is_sharp() {
            1
        } else {
            (self.full_level() << k).min(MAX_LEVEL)
        }
    }

    /// Số pass của bước ở bậc `d` (bảng P-B).
    pub(crate) fn passes(&self, d: u32) -> u32 {
        match (self, d) {
            (Self::Blur { .. }, 1) => 2,
            (Self::Blur { .. }, _) => 4,
            (Self::DropShadow { .. }, _) if self.is_sharp() => 1,
            (Self::DropShadow { .. }, 1) => 3,
            (Self::DropShadow { .. }, _) => 4,
        }
    }

    /// Lề `(trái, trên, phải, dưới)` (3.3): `Blur` `(r, r, r, r)`; `DropShadow`
    /// `(⌈r − dx⌉⁺, ⌈r − dy⌉⁺, ⌈r + dx⌉⁺, ⌈r + dy⌉⁺)`, bóng sắc `r = 0`.
    pub(crate) fn insets(&self) -> Insets {
        match *self {
            Self::Blur { sigma } => [reach(sigma); 4],
            Self::DropShadow { offset, sigma, .. } => {
                let r = if self.is_sharp() {
                    0.0
                } else {
                    reach(sigma) as f64
                };
                let pos = |v: f64| (v.ceil() as i64).max(0);
                [
                    pos(r - offset[0]),
                    pos(r - offset[1]),
                    pos(r + offset[0]),
                    pos(r + offset[1]),
                ]
            }
        }
    }
}

/// Tham số hiệu ứng đã lưu trong lớp (dp, đã kẹp bởi `with_effects`, 3.1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum EffectDp {
    /// `Blur`.
    Blur {
        /// σ (dp).
        sigma: f32,
    },
    /// `DropShadow`.
    DropShadow {
        /// Offset (dp).
        offset: [f32; 2],
        /// σ (dp).
        sigma: f32,
        /// Màu tuyến tính premultiplied; alpha là `color[3]`.
        color: Lin,
    },
}

/// Chuỗi hiệu dụng `E*` (3.4, Q-B8): `σ_px = min(σ_dp × scale, 256)` (phép nhân `f32`), offset nhân scale rồi kẹp
/// `±2^14` px; bỏ `Blur` có `σ_px < 0,25` và `DropShadow` có alpha màu `<= 0` (gồm `−0,0`, âm).
pub(crate) fn effective_chain(effects: &[EffectDp], scale: f32) -> Vec<StepPx> {
    let px = |sigma: f32| f64::from((sigma * scale).min(MAX_BLUR_SIGMA_PX));
    effects
        .iter()
        .filter_map(|e| match *e {
            EffectDp::Blur { sigma } => {
                let sigma = px(sigma);
                (sigma >= SIGMA_IDENTITY_PX).then_some(StepPx::Blur { sigma })
            }
            EffectDp::DropShadow {
                offset,
                sigma,
                color,
            } => (color[3] > 0.0).then(|| StepPx::DropShadow {
                offset: offset
                    .map(|o| f64::from((o * scale).clamp(-OFFSET_CLAMP_PX, OFFSET_CLAMP_PX))),
                sigma: px(sigma),
                color,
            }),
        })
        .collect()
}

// ---------------------------------------------------------------- (b), (c): chuỗi pass

/// Cách ghi target giữa hai pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Store {
    /// Thuật toán `f64` (b): không lượng tử; ghép cuối làm tròn một lần.
    Exact,
    /// Khoảng 8 bit (c): mỗi lần ghi theo [`layer_ref::round_options`] với `ε_q = eps` (`[0, 0,5]`).
    Quantize {
        /// `ε_q`.
        eps: f64,
    },
    /// Như [`Store::Quantize`], thêm sai số khi pass sau ĐỌC mã sRGB về tuyến tính: kênh màu lệch tối đa `load` mã
    /// (`[0, 0,5]`); alpha và hai mã 0, 255 đọc chính xác. Mô hình của cổng G-B2 (quyết 2026-12-24, issue #325).
    Adapter {
        /// `ε_q` của riêng phép ghi.
        eps: f64,
        /// Sai số đọc (mã).
        load: f64,
        /// `ε_q` của lần ghép có trộn ([`composite`]) lên nền mã 0 hoặc 255.
        blend: f64,
    },
}

/// Trần sai số `*Srgb` (mã) của một adapter **đã đo**, đầu vào của cổng G-B2 (quyết 2026-12-25, issue #325). Mỗi adapter
/// một bộ, chọn ở `gpu::srgb_probe_tests::adapter_errors`. Số đo vượt trần thì báo, không tăng hằng.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct AdapterErrors {
    /// Ghi không trộn.
    pub(crate) store: f64,
    /// Đọc.
    pub(crate) load: f64,
    /// Ghi có trộn lên nền mã 0 hoặc 255.
    pub(crate) blend: f64,
}

impl AdapterErrors {
    /// llvmpipe và lavapipe. Đo: ghi 0,1587; đọc 0,3424 (giải mã sRGB bằng đa thức, lệch nhất ở mã 30).
    pub(crate) const LLVMPIPE: Self = Self {
        store: 0.2,
        load: 0.35,
        blend: 0.2,
    };

    /// WARP. Đo trong CI: ghi 0,34326; đọc 0,00004; ghi có trộn trên nền 0 0,34326.
    pub(crate) const WARP: Self = Self {
        store: 0.35,
        load: 0.001,
        blend: 0.35,
    };

    /// Mô hình 8 bit của cổng G-B2 trên adapter này.
    pub(crate) const fn model(self) -> Store {
        Store::Adapter {
            eps: self.store,
            load: self.load,
            blend: self.blend,
        }
    }

    /// Ba số đo có nằm trong trần này không.
    pub(crate) fn cover(self, store: f64, load: f64, blend: f64) -> bool {
        store <= self.store && load <= self.load && blend <= self.blend
    }
}

/// Cận dưới và trên của mọi kênh (thuật toán: `lo == hi`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Bounds {
    /// Cận dưới (tuyến tính premultiplied).
    pub(crate) lo: Rgba,
    /// Cận trên.
    pub(crate) hi: Rgba,
}

impl Bounds {
    /// Ảnh chính xác (`lo == hi`).
    pub(crate) fn exact(img: Rgba) -> Self {
        Self {
            lo: img.clone(),
            hi: img,
        }
    }

    fn size(&self) -> (usize, usize) {
        (self.lo[0].w, self.lo[0].h)
    }
}

#[derive(Clone)]
struct Alpha {
    lo: Plane,
    hi: Plane,
}

fn pre_code(v: f64, alpha: bool) -> f64 {
    if alpha {
        255.0 * v.clamp(0.0, 1.0)
    } else {
        255.0 * layer_ref::encode(v)
    }
}

fn code_value(c: u8, alpha: bool) -> f64 {
    if alpha {
        f64::from(c) / 255.0
    } else {
        layer_ref::decode(f64::from(c) / 255.0)
    }
}

/// Cận của giá trị tuyến tính mà shader đọc được từ mã `c`, khi phép đọc lệch tối đa `load` mã.
fn read_value(c: u8, alpha: bool, upper: bool, load: f64) -> f64 {
    if alpha || c == 0 || c == 255 {
        return code_value(c, alpha);
    }
    let shift = if upper { load } else { -load };
    layer_ref::decode((f64::from(c) + shift) / 255.0)
}

fn store_plane(p: &Plane, alpha: bool, upper: bool, store: Store) -> Plane {
    match store {
        Store::Exact => p.clone(),
        Store::Quantize { eps } => p.map(|v| {
            let (lo, hi) = layer_ref::round_options(pre_code(v, alpha), eps);
            code_value(if upper { hi } else { lo }, alpha)
        }),
        Store::Adapter { eps, load, .. } => p.map(|v| {
            let (lo, hi) = layer_ref::round_options(pre_code(v, alpha), eps);
            read_value(if upper { hi } else { lo }, alpha, upper, load)
        }),
    }
}

fn store_rgba(b: Bounds, store: Store) -> Bounds {
    let ch = |img: &Rgba, upper: bool| -> Rgba {
        [0, 1, 2, 3].map(|c| store_plane(&img[c], c == 3, upper, store))
    };
    Bounds {
        lo: ch(&b.lo, false),
        hi: ch(&b.hi, true),
    }
}

fn store_alpha(a: Alpha, store: Store) -> Alpha {
    Alpha {
        lo: store_plane(&a.lo, true, false, store),
        hi: store_plane(&a.hi, true, true, store),
    }
}

fn each(b: &Bounds, f: &dyn Fn(&Plane) -> Plane) -> Bounds {
    Bounds {
        lo: [0, 1, 2, 3].map(|c| f(&b.lo[c])),
        hi: [0, 1, 2, 3].map(|c| f(&b.hi[c])),
    }
}

fn each_alpha(a: &Alpha, f: &dyn Fn(&Plane) -> Plane) -> Alpha {
    Alpha {
        lo: f(&a.lo),
        hi: f(&a.hi),
    }
}

fn h_pass(p: &Plane, w: &[f64]) -> Plane {
    p.rows(|r| conv_line(r, w))
}

fn v_pass(p: &Plane, w: &[f64]) -> Plane {
    p.cols(|c| conv_line(c, w))
}

fn down_pass(p: &Plane, d: usize) -> Plane {
    p.rows(|r| down_line(r, d)).cols(|c| down_line(c, d))
}

fn resample_pass(p: &Plane, d: usize, w: usize, h: usize, off: [f64; 2]) -> Plane {
    p.rows(|r| resample_line(r, d, w, off[0]))
        .cols(|c| resample_line(c, d, h, off[1]))
}

/// `Merge`: `out(p) = Cm(p) + (1 − a_Cm(p)) · col · Ã(p − off)`, `Ã` song tuyến từ ảnh bóng mức `d`. Kênh màu giảm
/// theo `a_Cm` nên cận dưới dùng `a_Cm` trên; alpha tăng theo `a_Cm` (vì `col_a·Ã ≤ 1`).
fn merge(src: &Bounds, shadow: &Alpha, d: usize, off: [f64; 2], col: Lin) -> Bounds {
    let (w, h) = src.size();
    let s_lo = resample_pass(&shadow.lo, d, w, h, off);
    let s_hi = resample_pass(&shadow.hi, d, w, h, off);
    let out = |cm: &Plane, a: &Plane, s: &Plane, c: f64| {
        let v = (0..cm.v.len())
            .map(|i| cm.v[i] + (1.0 - a.v[i]) * c * s.v[i])
            .collect();
        Plane::new(w, h, v)
    };
    let lo = [0, 1, 2].map(|c| out(&src.lo[c], &src.hi[3], &s_lo, col[c]));
    let hi = [0, 1, 2].map(|c| out(&src.hi[c], &src.lo[3], &s_hi, col[c]));
    let [r0, g0, b0] = lo;
    let [r1, g1, b1] = hi;
    Bounds {
        lo: [r0, g0, b0, out(&src.lo[3], &src.lo[3], &s_lo, col[3])],
        hi: [r1, g1, b1, out(&src.hi[3], &src.hi[3], &s_hi, col[3])],
    }
}

/// Kết quả của [`run`]: ảnh hiện tại cuối (để ghép) và số pass hiệu ứng đã chạy.
#[derive(Clone, Debug)]
pub(crate) struct Run {
    /// Ảnh hiện tại cuối; chuỗi rỗng ⇒ `M·C` (ghép có mặt nạ, C-B15).
    pub(crate) image: Bounds,
    /// Số pass hiệu ứng (bảng P-B).
    pub(crate) passes: u32,
}

/// Ước lượng công việc của [`run`] (cận trên, đơn vị: lần đọc texel mỗi kênh mỗi cận, cộng lần ghi): như A.3 nhân
/// `w·h`, bốn kênh, hai cận.
pub(crate) fn work(w: usize, h: usize, steps: &[(StepPx, u32)]) -> u64 {
    let n = (w as u64).saturating_mul(h as u64);
    let per_texel: u64 = steps
        .iter()
        .map(|&(s, d)| {
            let d = u64::from(d.max(1));
            // `2K + 1` với `K = ⌈4σ'⌉`, bão hoà (σ ngoài miền cho `K` tới `usize::MAX`).
            let t = if s.is_sharp() {
                1
            } else {
                taps(s.sigma() / d as f64, CUT_SIGMAS)
            };
            let hv = t.saturating_mul(2);
            let blur = if d == 1 {
                hv.saturating_add(2)
            } else {
                // Down đọc d² mỗi texel thấp (= 1 mỗi texel đầy đủ), H/V ở 1/d², Up 4 lần đọc.
                (hv.saturating_add(3) / (d * d)).saturating_add(1 + 1 + 4 + 1)
            };
            match s {
                StepPx::Blur { .. } => blur,
                StepPx::DropShadow { .. } => blur.saturating_add(8),
            }
        })
        .fold(1, u64::saturating_add);
    n.saturating_mul(per_texel).saturating_mul(8)
}

/// σ trong miền `[0, MAX_BLUR_SIGMA_PX]` (3.3: `σ_px = min(σ_dp × scale, 256)`; NaN, `±∞`, âm ngoài miền).
fn sigma_in_domain(sigma: f64) -> bool {
    (0.0..=f64::from(MAX_BLUR_SIGMA_PX)).contains(&sigma)
}

/// Bước hợp lệ, không kể bậc (phần bước của [`check`]): σ trong miền, `Blur` có `σ ≥ 0,25` (thuộc `E*`),
/// `DropShadow` có màu trong `[0, 1]` và mỗi thành phần offset trong `±OFFSET_CLAMP_PX` (kẹp của
/// [`effective_chain`], 3.1; NaN, `±∞` và số hữu hạn lớn hơn đều ngoài miền).
fn step_ok(s: &StepPx) -> bool {
    let blur_ok = !matches!(*s, StepPx::Blur { sigma } if sigma < SIGMA_IDENTITY_PX);
    let lim = f64::from(OFFSET_CLAMP_PX);
    let shadow_ok = match *s {
        StepPx::DropShadow { color, offset, .. } => {
            color.iter().all(|c| (0.0..=1.0).contains(c))
                && offset.iter().all(|o| (-lim..=lim).contains(o))
        }
        StepPx::Blur { .. } => true,
    };
    sigma_in_domain(s.sigma()) && blur_ok && shadow_ok
}

/// Đầu vào của một mô hình ảnh ([`run`], [`ideal`], [`composite`]) ở dạng chung. Mỗi mô hình dựng giá trị này từ
/// tham số của mình và gọi [`check`] **trước** mọi việc khác; không mô hình nào có bản kiểm riêng. Phần mô hình không
/// nhận để giá trị trung tính (`None`, rỗng, [`Store::Exact`], opacity 1).
struct Input<'a> {
    /// Cận dưới của nội dung (mô hình một ảnh truyền cùng ảnh ở `lo` và `hi`).
    lo: &'a Rgba,
    /// Cận trên của nội dung: cùng cỡ `lo`, `lo ≤ hi` từng texel từng kênh.
    hi: &'a Rgba,
    /// Ảnh là target `T`: cạnh bội [`GRID_PX`] (3.3).
    grid: bool,
    /// Số kênh `f64` cỡ ảnh mà mô hình giữ cùng lúc ([`RUN_PEAK_PLANES`], ...): bộ nhớ trung gian.
    peak_planes: u64,
    /// Mặt nạ `M`, cùng cỡ ảnh.
    mask: Option<&'a Plane>,
    /// Bước và bậc (`None`: mô hình không bậc).
    steps: Vec<(StepPx, Option<u32>)>,
    /// Cách ghi.
    store: Store,
    /// Opacity của blit ghép.
    opacity: f64,
}

/// Loại một kênh đầu vào của mô hình ảnh; miền giá trị của mỗi loại ở [`domain`].
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// Kênh màu R, G, B (tuyến tính premultiplied).
    Color,
    /// Kênh alpha.
    Alpha,
    /// Mặt nạ `M`.
    Mask,
}

/// Loại của bốn kênh một ảnh [`Rgba`].
const RGBA_KINDS: [Kind; 4] = [Kind::Color, Kind::Color, Kind::Color, Kind::Alpha];

/// Dung sai làm tròn của [`domain`], hai phía: ảnh `f64` do chính mô hình sinh (thuật toán [`Store::Exact`]) là đầu
/// vào của [`composite`], và tổng trọng số chuẩn hoá hay `1 − a` lệch `[0, 1]` vài ULP (`~1e-16`) qua các pass.
const DOMAIN_SLACK: f64 = 1e-9;

/// Miền giá trị của từng loại kênh: **bảng duy nhất**, [`check`] dùng cho mọi kênh (nội dung, cả hai cận, mặt nạ) của
/// mọi mô hình. Cả ba loại là `[0, 1]` (nới [`DOMAIN_SLACK`]):
/// - màu và alpha: nội dung `C` là trạng thái của target 8 bit RGBA (C-B7, 3.5; 6.2 (a): ảnh nội dung dựng bằng
///   `layer_ref`), nên mỗi kênh là `decode(mã/255)` (màu) hay `mã/255` (alpha), trong `[0, 1]`. Không đòi `màu ≤ alpha`:
///   mã bất kỳ là trạng thái hợp lệ của target `*Srgb`;
/// - mặt nạ: `M = clamp(d + 0,5, 0, 1)` ([`layer_ref::RoundedBox::mask`], 3.5).
fn domain(kind: Kind) -> std::ops::RangeInclusive<f64> {
    let (lo, hi) = match kind {
        Kind::Color | Kind::Alpha | Kind::Mask => (0.0, 1.0),
    };
    (lo - DOMAIN_SLACK)..=(hi + DOMAIN_SLACK)
}

/// `v` thuộc miền của loại `kind` (NaN, `±∞` và số hữu hạn ngoài miền đều không).
fn in_domain(kind: Kind, v: f64) -> bool {
    domain(kind).contains(&v)
}

/// Trần bộ nhớ trung gian của một lần gọi mô hình ảnh (byte theo [`model_bytes`]), kiểm trong [`check`] trước mọi bản
/// sao hay cấp phát: [`MAX_WORK`] chặn thời gian nhưng không chặn bộ nhớ (target 8.192 × 8.192 chuỗi rỗng có
/// `work` 536.870.912 dưới trần mà một [`Bounds`] đã là 4 GiB). Số: lũy thừa 2 nhỏ nhất cho cảnh `Blur` lớn nhất của
/// `bl5` mà [`run`] phải chạy (`T` 1.120 × 1.120, `blur_ref_cost_report`): 1.254.400 texel × 8 byte ×
/// [`RUN_PEAK_PLANES`] = 481.689.600 byte (459 MiB).
pub(crate) const MAX_MODEL_BYTES: u64 = 512 << 20;
/// Số kênh `f64` cỡ `w × h` mà [`run`] giữ cùng lúc, cận trên. Đếm từ mã: tối đa 40 (ảnh hiện tại, `src`, kết quả của
/// pass, kết quả của lần ghi, mỗi cái 8 kênh; đệm tạm của [`Plane::rows`], [`Plane::cols`] và ảnh mức `d > 1` nằm
/// trong lúc một trong bốn cái chưa đủ); 48 để dư.
const RUN_PEAK_PLANES: u64 = 48;
/// Như [`RUN_PEAK_PLANES`] cho [`ideal`]: đếm tối đa 13 (ảnh hiện tại, `src`, kết quả, mỗi cái 4 kênh, cộng bóng);
/// 16 để dư.
const IDEAL_PEAK_PLANES: u64 = 16;
/// Như [`RUN_PEAK_PLANES`] cho [`composite`]: hai vector mã `[u8; 4]` cỡ `w·h` (8 byte mỗi texel, bằng một kênh).
const COMPOSITE_PEAK_PLANES: u64 = 1;

/// Byte của `planes` kênh `f64` cỡ `w × h`; bão hoà.
fn model_bytes(w: usize, h: usize, planes: u64) -> u64 {
    (w as u64)
        .saturating_mul(h as u64)
        .saturating_mul(8)
        .saturating_mul(planes)
}

/// Phần cỡ của [`check`] (chỉ tính trên `w`, `h`, không đọc kênh): cỡ khác 0, cạnh `≤ MAX_TEXTURE_DIM_2D` (3.4),
/// target (`grid`) có cạnh bội 8, bộ nhớ trung gian ([`model_bytes`] của `peak_planes`) `≤ MAX_MODEL_BYTES`.
fn size_ok(w: usize, h: usize, grid: bool, peak_planes: u64) -> bool {
    let dims = 1..=MAX_TEXTURE_DIM_2D as usize;
    let g = GRID_PX as usize;
    dims.contains(&w)
        && dims.contains(&h)
        && (!grid || (w.is_multiple_of(g) && h.is_multiple_of(g)))
        && model_bytes(w, h, peak_planes) <= MAX_MODEL_BYTES
}

/// Kênh loại `kind` đúng cỡ `w × h`, `v.len() = w·h`, mọi giá trị trong miền của loại ([`domain`]).
fn plane_ok(p: &Plane, kind: Kind, w: usize, h: usize) -> bool {
    (p.w, p.h) == (w, h)
        && p.v.len() == w.saturating_mul(h)
        && p.v.iter().all(|&v| in_domain(kind, v))
}

/// Hai kênh cùng độ dài (đã kiểm trước, nên `zip` không bỏ phần nào) có `lo ≤ hi` ở mọi texel.
fn ordered(lo: &Plane, hi: &Plane) -> bool {
    lo.v.iter().zip(&hi.v).all(|(l, h)| l <= h)
}

/// Hàm kiểm đầu vào **duy nhất** của các mô hình ảnh; trả cỡ `(w, h)` của ảnh. [`RefError::InvalidInput`] khi:
/// cỡ 0 hay cạnh lớn hơn [`MAX_TEXTURE_DIM_2D`] (3.4); target (`grid`) có cạnh không bội 8; bộ nhớ trung gian của
/// mô hình vượt [`MAX_MODEL_BYTES`] ([`size_ok`], chỉ tính trên cỡ, trước khi đọc kênh); một kênh hay mặt nạ khác cỡ,
/// `v.len() ≠ w·h` hoặc có giá trị ngoài miền của loại kênh ([`domain`]: màu, alpha, mặt nạ; NaN, `±∞` cũng ngoài);
/// cận trên dưới cận dưới ở một texel-kênh; bước ngoài miền ([`step_ok`]); bậc ngoài {1, 2, 4, 8} hay bóng sắc ở bậc
/// khác 1; `ε_q` ngoài `[0, 0,5]`; opacity ngoài `[0, 1]`. Không cấp bộ nhớ theo đầu vào và không có phép số học tràn
/// được.
fn check(input: &Input<'_>) -> Result<(usize, usize), RefError> {
    let (w, h) = (input.lo[0].w, input.lo[0].h);
    let level_ok = |s: &StepPx, d: Option<u32>| {
        d.is_none_or(|d| [1, 2, 4, 8].contains(&d) && (!s.is_sharp() || d == 1))
    };
    let store_ok = match input.store {
        Store::Exact => true,
        Store::Quantize { eps } => (0.0..=0.5).contains(&eps),
        Store::Adapter { eps, load, blend } => {
            [eps, load, blend].iter().all(|e| (0.0..=0.5).contains(e))
        }
    };
    let content_ok = || {
        [input.lo, input.hi]
            .iter()
            .all(|img| (0..4).all(|c| plane_ok(&img[c], RGBA_KINDS[c], w, h)))
    };
    // Thứ tự: cỡ và bộ nhớ trước khi đọc kênh; miền và cỡ mọi kênh trước thứ tự cận (cần cùng độ dài).
    let ok = size_ok(w, h, input.grid, input.peak_planes)
        && content_ok()
        && (0..4).all(|c| ordered(&input.lo[c], &input.hi[c]))
        && input.mask.is_none_or(|m| plane_ok(m, Kind::Mask, w, h))
        && input
            .steps
            .iter()
            .all(|&(s, d)| step_ok(&s) && level_ok(&s, d))
        && store_ok
        && (0.0..=1.0).contains(&input.opacity);
    if ok {
        Ok((w, h))
    } else {
        Err(RefError::InvalidInput)
    }
}

/// Chạy chuỗi `steps` (mỗi phần tử: bước và bậc của nó) trên nội dung `content` của target `T` theo bảng P-B (3.5).
/// `mask` là `M` tại tâm từng texel (không hình ⇒ `None`, `M ≡ 1`). `store` chọn thuật toán (b) hay khoảng (c).
pub(crate) fn run(
    content: &Bounds,
    mask: Option<&Plane>,
    steps: &[(StepPx, u32)],
    store: Store,
) -> Result<Run, RefError> {
    let input = Input {
        lo: &content.lo,
        hi: &content.hi,
        grid: true,
        peak_planes: RUN_PEAK_PLANES,
        mask,
        steps: steps.iter().map(|&(s, d)| (s, Some(d))).collect(),
        store,
        opacity: 1.0,
    };
    let (w, h) = check(&input)?;
    if work(w, h, steps) > MAX_WORK {
        return Err(RefError::TooLarge);
    }
    let src_of = |cur: &Bounds, first: bool| -> Bounds {
        if first {
            Bounds {
                lo: masked(&cur.lo, mask),
                hi: masked(&cur.hi, mask),
            }
        } else {
            cur.clone()
        }
    };
    let mut cur = content.clone();
    let mut passes = 0;
    for (i, &(step, d)) in steps.iter().enumerate() {
        let src = src_of(&cur, i == 0);
        let du = d as usize;
        match step {
            StepPx::Blur { sigma } => {
                let wts = kernel(sigma / f64::from(d), CUT_SIGMAS);
                if d == 1 {
                    let t = store_rgba(each(&src, &|p| h_pass(p, &wts)), store);
                    cur = store_rgba(each(&t, &|p| v_pass(p, &wts)), store);
                    passes += 2;
                } else {
                    let l1 = store_rgba(each(&src, &|p| down_pass(p, du)), store);
                    let l2 = store_rgba(each(&l1, &|p| h_pass(p, &wts)), store);
                    let l1 = store_rgba(each(&l2, &|p| v_pass(p, &wts)), store);
                    cur = store_rgba(
                        each(&l1, &|p| resample_pass(p, du, w, h, [0.0, 0.0])),
                        store,
                    );
                    passes += 4;
                }
            }
            StepPx::DropShadow {
                offset,
                sigma,
                color,
            } => {
                let a = Alpha {
                    lo: src.lo[3].clone(),
                    hi: src.hi[3].clone(),
                };
                let (shadow, sd) = if step.is_sharp() {
                    passes += 1;
                    (a, 1)
                } else {
                    let wts = kernel(sigma / f64::from(d), CUT_SIGMAS);
                    if d == 1 {
                        let t = store_alpha(each_alpha(&a, &|p| h_pass(p, &wts)), store);
                        passes += 3;
                        (store_alpha(each_alpha(&t, &|p| v_pass(p, &wts)), store), 1)
                    } else {
                        let l1 = store_alpha(each_alpha(&a, &|p| down_pass(p, du)), store);
                        let l2 = store_alpha(each_alpha(&l1, &|p| h_pass(p, &wts)), store);
                        passes += 4;
                        (
                            store_alpha(each_alpha(&l2, &|p| v_pass(p, &wts)), store),
                            du,
                        )
                    }
                };
                cur = store_rgba(merge(&src, &shadow, sd, offset, color), store);
            }
        }
    }
    if steps.is_empty() {
        cur = src_of(&cur, true);
    }
    Ok(Run { image: cur, passes })
}

/// Ảnh mã 8 bit sau lần ghi cuối, cận dưới và trên.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CodeImage {
    /// Số cột.
    pub(crate) w: usize,
    /// Cận dưới.
    pub(crate) lo: Vec<Code>,
    /// Cận trên.
    pub(crate) hi: Vec<Code>,
}

/// Ghép ảnh của lớp lên nền `bg` (mã đã lưu) bằng blit `(1, 1, 1, o)`: `out = o·C + (1 − o·a_C)·B`, rồi ghi mã.
/// [`Store::Exact`] làm tròn đúng một lần (`lo == hi`); [`Store::Quantize`] cho hai mã kề quanh điểm hoà. Đầu vào qua
/// [`check`] (hai cận cùng cỡ, giá trị trong miền của [`domain`], `lo ≤ hi`; bộ nhớ; `ε_q`, opacity trong miền) ⇒
/// [`RefError::InvalidInput`]. [`Store::Adapter`]: phép trộn còn đọc nền, mà sai số đọc đó không có trong mô hình, nên chỉ
/// nhận nền có mọi mã màu là 0 hoặc 255 (đọc chính xác); nền khác ⇒ [`RefError::InvalidInput`].
pub(crate) fn composite(
    bg: Code,
    layer: &Bounds,
    opacity: f64,
    store: Store,
) -> Result<CodeImage, RefError> {
    let input = Input {
        lo: &layer.lo,
        hi: &layer.hi,
        grid: false,
        peak_planes: COMPOSITE_PEAK_PLANES,
        mask: None,
        steps: Vec::new(),
        store,
        opacity,
    };
    let (w, h) = check(&input)?;
    if matches!(store, Store::Adapter { .. }) && bg[..3].iter().any(|c| !matches!(c, 0 | 255)) {
        return Err(RefError::InvalidInput);
    }
    let b = layer_ref::load(bg);
    let code = |c: &Rgba, a: &Rgba, i: usize, ch: usize, upper: bool| {
        let v = opacity * c[ch].v[i] + (1.0 - opacity * a[3].v[i]) * b[ch];
        let pre = pre_code(v, ch == 3);
        match store {
            Store::Exact => layer_ref::round_exact(pre),
            Store::Quantize { eps } | Store::Adapter { blend: eps, .. } => {
                let (lo, hi) = layer_ref::round_options(pre, eps);
                if upper { hi } else { lo }
            }
        }
    };
    let pixels = |upper: bool| -> Vec<Code> {
        let (c, a_col, a_alpha) = if upper {
            (&layer.hi, &layer.lo, &layer.hi)
        } else {
            (&layer.lo, &layer.hi, &layer.lo)
        };
        (0..w * h)
            .map(|i| {
                [
                    code(c, a_col, i, 0, upper),
                    code(c, a_col, i, 1, upper),
                    code(c, a_col, i, 2, upper),
                    code(c, a_alpha, i, 3, upper),
                ]
            })
            .collect()
    };
    Ok(CodeImage {
        w,
        lo: pixels(false),
        hi: pixels(true),
    })
}

// ---------------------------------------------------------------- (a): lý tưởng 2D

/// Lý tưởng `f64` của chuỗi `chain` (không bậc, không lượng tử): `src = M·C` ở bước đầu; `Blur` chập tách hai trục
/// với nhân `⌈6σ⌉`; `DropShadow` `Cm + (1 − a_Cm)·col·Ã`, `Ã` là [`ideal_shift_line`] theo hai trục (bóng mờ) hoặc
/// song tuyến tại `p − off` (bóng sắc). Chuỗi rỗng ⇒ `M·C`. Đầu vào qua [`check`] (như [`run`], trừ lưới và bậc) ⇒
/// [`RefError::InvalidInput`]; [`ideal_work`] vượt [`MAX_WORK`] ⇒ [`RefError::TooLarge`], trước khi chập.
pub(crate) fn ideal(
    content: &Rgba,
    mask: Option<&Plane>,
    chain: &[StepPx],
) -> Result<Rgba, RefError> {
    let input = Input {
        lo: content,
        hi: content,
        grid: false,
        peak_planes: IDEAL_PEAK_PLANES,
        mask,
        steps: chain.iter().map(|&s| (s, None)).collect(),
        store: Store::Exact,
        opacity: 1.0,
    };
    let (w, h) = check(&input)?;
    if ideal_work(w, h, chain) > MAX_WORK {
        return Err(RefError::TooLarge);
    }
    let mut cur = content.clone();
    for (i, step) in chain.iter().enumerate() {
        let src = if i == 0 {
            masked(&cur, mask)
        } else {
            cur.clone()
        };
        cur = match *step {
            StepPx::Blur { sigma } => src.map(|p| {
                p.rows(|r| ideal_line(r, sigma))
                    .cols(|c| ideal_line(c, sigma))
            }),
            StepPx::DropShadow {
                offset,
                sigma,
                color,
            } => {
                let (w, h) = (src[3].w, src[3].h);
                let shadow = if step.is_sharp() {
                    resample_pass(&src[3], 1, w, h, offset)
                } else {
                    src[3]
                        .rows(|r| ideal_shift_line(r, sigma, offset[0]))
                        .cols(|c| ideal_shift_line(c, sigma, offset[1]))
                };
                [0, 1, 2, 3].map(|c| {
                    let v = src[c]
                        .v
                        .iter()
                        .zip(&src[3].v)
                        .zip(&shadow.v)
                        .map(|((&cm, &a), &s)| cm + (1.0 - a) * color[c] * s)
                        .collect();
                    Plane::new(w, h, v)
                })
            }
        };
    }
    if chain.is_empty() {
        cur = masked(&cur, mask);
    }
    Ok(cur)
}

/// Ước lượng công việc của [`ideal`] (cận trên, cùng đơn vị với [`work`] nhưng một cận): mỗi bước, mỗi texel, bốn
/// kênh chập hai trục với nhân `⌈6σ⌉` (`2·(2K + 1)` lần đọc, 2 lần ghi; bóng chỉ chập kênh alpha và mỗi mẫu của nó
/// tính `exp` một lần, cả hai tính một đơn vị), cộng 12 cho `Merge` của `DropShadow`; cộng 4 cho mặt nạ. Bão hoà,
/// không tràn với mọi đầu vào.
pub(crate) fn ideal_work(w: usize, h: usize, chain: &[StepPx]) -> u64 {
    let n = (w as u64).saturating_mul(h as u64);
    let per_texel = chain
        .iter()
        .map(|s| {
            let t = if s.is_sharp() {
                1
            } else {
                taps(s.sigma(), IDEAL_CUT_SIGMAS)
            };
            let conv = t.saturating_mul(2).saturating_add(2).saturating_mul(4);
            match s {
                StepPx::Blur { .. } => conv,
                StepPx::DropShadow { .. } => conv.saturating_add(12),
            }
        })
        .fold(4, u64::saturating_add);
    n.saturating_mul(per_texel)
}

// ---------------------------------------------------------------- (d): kế hoạch

/// Lề `(trái, trên, phải, dưới)`, px.
pub(crate) type Insets = [i64; 4];

/// Hình chữ nhật pixel nguyên `[x0, x1) × [y0, y1)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct IRect {
    /// Trái.
    pub(crate) x0: i64,
    /// Trên.
    pub(crate) y0: i64,
    /// Phải (không gồm).
    pub(crate) x1: i64,
    /// Dưới (không gồm).
    pub(crate) y1: i64,
}

impl IRect {
    /// Rect từ bốn cạnh.
    pub(crate) const fn new(x0: i64, y0: i64, x1: i64, y1: i64) -> Self {
        Self { x0, y0, x1, y1 }
    }

    /// Rộng.
    pub(crate) fn width(&self) -> i64 {
        self.x1 - self.x0
    }

    /// Cao.
    pub(crate) fn height(&self) -> i64 {
        self.y1 - self.y0
    }

    fn outset(&self, ins: Insets) -> Self {
        Self::new(
            self.x0 - ins[0],
            self.y0 - ins[1],
            self.x1 + ins[2],
            self.y1 + ins[3],
        )
    }

    /// Giao; rỗng ⇒ `None`.
    pub(crate) fn intersect(&self, o: &Self) -> Option<Self> {
        let r = Self::new(
            self.x0.max(o.x0),
            self.y0.max(o.y0),
            self.x1.min(o.x1),
            self.y1.min(o.y1),
        );
        (r.x0 < r.x1 && r.y0 < r.y1).then_some(r)
    }
}

/// Tổng lề của chuỗi (cộng dồn, ADR 0019 QĐ-12).
pub(crate) fn chain_insets(chain: &[StepPx]) -> Insets {
    chain.iter().fold([0; 4], |acc, s| {
        let i = s.insets();
        [acc[0] + i[0], acc[1] + i[1], acc[2] + i[2], acc[3] + i[3]]
    })
}

/// `align8_a`: nới `r` ra lưới `anchor + 8ℤ²`.
pub(crate) fn align8(r: IRect, anchor: [i64; 2]) -> IRect {
    let down = |v: i64, a: i64| a + GRID_PX * (v - a).div_euclid(GRID_PX);
    let up = |v: i64, a: i64| a - GRID_PX * (a - v).div_euclid(GRID_PX);
    IRect::new(
        down(r.x0, anchor[0]),
        down(r.y0, anchor[1]),
        up(r.x1, anchor[0]),
        up(r.y1, anchor[1]),
    )
}

/// `T = align8_a((V ⊕ ins) ∩ (KD ⊕ swap(ins)))` (3.4), `swap(l, t, r, b) = (r, b, l, t)`; rỗng ⇒ `None`.
pub(crate) fn target(v: IRect, kd: IRect, ins: Insets, anchor: [i64; 2]) -> Option<IRect> {
    let swapped = [ins[2], ins[3], ins[0], ins[1]];
    v.outset(ins)
        .intersect(&kd.outset(swapped))
        .map(|r| align8(r, anchor))
}

/// Byte target của kế hoạch (3.5): `|T|·4·(1 + [có X] + [có Z]) + Σ_{d ∈ bậc dùng, d > 1} 2·|T/d|·4`.
pub(crate) fn target_bytes(tw: u64, th: u64, plan: &[(StepPx, u32)]) -> u64 {
    let full = tw * th * BYTES_PER_TEXEL;
    let has_x = plan.iter().any(|&(s, d)| match s {
        StepPx::Blur { .. } => d == 1,
        StepPx::DropShadow { .. } => true,
    });
    let has_z = plan
        .iter()
        .any(|&(s, d)| matches!(s, StepPx::DropShadow { .. }) && !s.is_sharp() && d == 1);
    let low: u64 = [2, 4, 8]
        .into_iter()
        .filter(|&lv| plan.iter().any(|&(s, d)| !s.is_sharp() && d == lv))
        .map(|lv| 2 * (tw / u64::from(lv)) * (th / u64::from(lv)) * BYTES_PER_TEXEL)
        .sum();
    full * (1 + u64::from(has_x) + u64::from(has_z)) + low
}

/// Tổng số pass hiệu ứng của kế hoạch (`effect_passes`).
pub(crate) fn plan_passes(plan: &[(StepPx, u32)]) -> u32 {
    plan.iter().map(|&(s, d)| s.passes(d)).sum()
}

/// Kiểu một trường của `EffectParams` (3.7) ở không gian địa chỉ uniform.
#[derive(Clone, Copy)]
enum Wgsl {
    /// `array<vec4<f32>, N>`.
    Vec4Array(u64),
    /// `vec4<f32>`.
    Vec4,
    /// `vec2<f32>` / `vec2<i32>`.
    Vec2,
    /// `f32` / `u32`.
    Scalar,
}

/// Trường của `EffectParams` theo thứ tự bảng 3.7: `weights`, `color`, `mask_rect`, `mask_radii`, `origin`,
/// `offset`, `dir`, `k`, `d`, `flags`.
const EFFECT_PARAMS: [Wgsl; 10] = [
    Wgsl::Vec4Array(33),
    Wgsl::Vec4,
    Wgsl::Vec4,
    Wgsl::Vec4,
    Wgsl::Vec2,
    Wgsl::Vec2,
    Wgsl::Vec2,
    Wgsl::Scalar,
    Wgsl::Scalar,
    Wgsl::Scalar,
];

fn round_up(k: u64, n: u64) -> u64 {
    n.div_ceil(k) * k
}

/// Offset từng trường và `SIZE` của `EffectParams` theo luật bố trí WGSL (uniform: mảng bước bội 16, struct căn 16).
pub(crate) fn effect_params_layout() -> (Vec<u64>, u64) {
    let (mut off, mut align_max, mut offsets) = (0, 0, Vec::new());
    for t in EFFECT_PARAMS {
        let (align, size) = match t {
            Wgsl::Vec4Array(n) => (16, round_up(16, 16) * n),
            Wgsl::Vec4 => (16, 16),
            Wgsl::Vec2 => (8, 8),
            Wgsl::Scalar => (4, 4),
        };
        off = round_up(align, off);
        offsets.push(off);
        off += size;
        align_max = u64::max(align_max, align);
    }
    (offsets, round_up(round_up(16, align_max), off))
}

/// Stride ô uniform (3.7): `roundUp(alignment, SIZE)`.
pub(crate) fn slot_stride(alignment: u64) -> u64 {
    round_up(alignment, effect_params_layout().1)
}

/// Nhu cầu hai phần của một kế hoạch (3.6): byte target (`Demand::gpu`) và byte uniform (`Demand::instance`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Demand {
    /// Byte target (`C` và `EffectTransient`).
    pub(crate) gpu: u64,
    /// Byte uniform (số pass × stride).
    pub(crate) instance: u64,
}

/// Kết cục của thang H-B cho một lớp có `E* ≠ ∅`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// Lớp có target; `levels` là bậc của tiền tố `E*[0..m]` còn chạy (`m = levels.len()`, có thể 0).
    Plan {
        /// Bậc từng bước còn chạy.
        levels: Vec<u32>,
        /// Nhu cầu của kế hoạch.
        demand: Demand,
        /// `effect_passes`.
        effect_passes: u32,
        /// `effects_degraded = Σ log2(d_i / d_σ(i))`.
        effects_degraded: u32,
        /// `effects_skipped = n − m`.
        effects_skipped: u32,
    },
    /// Lùi cả lớp: `effects_skipped = 1 + n`.
    LayerFallback {
        /// `1 + n`.
        effects_skipped: u32,
    },
}

/// Thang H-B bằng **liệt kê** (cài đặt thứ hai của A.6): duyệt (số bước bỏ ở đuôi tăng dần, rồi `k` tăng dần), lấy
/// tổ hợp đầu tiên mà `fits(Demand)`; không tổ hợp nào ⇒ lùi cả lớp. Không giả định đơn điệu theo `k` (A.7 (8)).
pub(crate) fn ladder(
    tw: u64,
    th: u64,
    chain: &[StepPx],
    stride: u64,
    fits: impl Fn(Demand) -> bool,
) -> Outcome {
    let n = chain.len();
    for dropped in 0..=n {
        let alive = &chain[..n - dropped];
        for k in 0..4 {
            let plan: Vec<(StepPx, u32)> = alive.iter().map(|&s| (s, s.level(k))).collect();
            let effect_passes = plan_passes(&plan);
            let demand = Demand {
                gpu: target_bytes(tw, th, &plan),
                instance: u64::from(effect_passes) * stride,
            };
            if fits(demand) {
                let effects_degraded = plan
                    .iter()
                    .map(|&(s, d)| (d / s.full_level()).trailing_zeros())
                    .sum();
                return Outcome::Plan {
                    levels: plan.iter().map(|&(_, d)| d).collect(),
                    demand,
                    effect_passes,
                    effects_degraded,
                    effects_skipped: dropped as u32,
                };
            }
        }
    }
    Outcome::LayerFallback {
        effects_skipped: 1 + n as u32,
    }
}

/// Kế hoạch của một lớp có `E* ≠ ∅` (6.2 (d)).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LayerPlan {
    /// `E*`.
    pub(crate) chain: Vec<StepPx>,
    /// `ins`.
    pub(crate) insets: Insets,
    /// `T`.
    pub(crate) target: IRect,
    /// `Out(L) = T ∩ KD` (rỗng ⇒ `None`).
    pub(crate) out: Option<IRect>,
    /// Kết cục của H-B.
    pub(crate) outcome: Outcome,
}

/// Lập kế hoạch cho lớp: `V`, `KD` (pixel nguyên, theo D-L của WP-LAYER), gốc neo `anchor`, hiệu ứng đã lưu, scale,
/// stride ô uniform, cạnh target lớn nhất `max_dim` (`max_texture_dimension_2d`, [`MAX_TEXTURE_DIM_2D`]), vị từ ngân
/// sách. `None` khi `E* = ∅` (lớp theo D-L nguyên văn) hoặc `T` rỗng.
#[allow(clippy::too_many_arguments)]
pub(crate) fn plan_layer(
    v: IRect,
    kd: IRect,
    anchor: [i64; 2],
    effects: &[EffectDp],
    scale: f32,
    stride: u64,
    max_dim: i64,
    fits: impl Fn(Demand) -> bool,
) -> Option<LayerPlan> {
    let chain = effective_chain(effects, scale);
    if chain.is_empty() {
        return None;
    }
    let insets = chain_insets(&chain);
    let t = target(v, kd, insets, anchor)?;
    // Giới hạn cạnh (3.4): áp cho `T` (target `C` và `X`, `Z` đầy đủ), không cho `T/d`; `TooLarge` tất định nên không
    // thử thang.
    let outcome = if t.width() > max_dim || t.height() > max_dim {
        Outcome::LayerFallback {
            effects_skipped: 1 + chain.len() as u32,
        }
    } else {
        ladder(t.width() as u64, t.height() as u64, &chain, stride, fits)
    };
    Some(LayerPlan {
        out: t.intersect(&kd),
        chain,
        insets,
        target: t,
        outcome,
    })
}
