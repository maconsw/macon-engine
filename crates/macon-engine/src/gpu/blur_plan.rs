//! Hằng và hàm thuần của làm mờ trên lớp (WP-BLUR bước bl2, `changes/WP-BLUR.md` mục 3.3; ADR 0019 QĐ-6, QĐ-8,
//! QĐ-12): σ ở pixel vật lý, bậc hạ mẫu `d_σ`, bán kính nhân `K`, trọng số Gaussian, tầm theo bậc và `reach`. Nguồn
//! duy nhất của các số này cho biên (`gpu/effect_bounds.rs`), kế hoạch khung và shader của các bước sau.
//!
//! Thuần dữ liệu: không wgpu, không display list. Mô hình cài đặt mà các công thức mô tả (3.5, 3.7): ở bậc `d = 1`
//! chập hai trục với nhân `2K + 1` mẫu; ở `d > 1` hạ mẫu hộp `d × d` (khối neo bội `d`), chập ở độ phân giải `1/d` với
//! σ' = σ_px / d, rồi phóng lại song tuyến tại tâm pixel. Tầm của cài đặt đó (khoảng cách xa nhất từ một pixel ra tới
//! nguồn có trọng số khác 0, một trục) là `K` ở `d = 1` và `d·K + 3d/2 − 1` ở `d > 1` (phụ lục A.1 (1), kiểm vét cạn
//! ở test `blur_reach_covers_every_level`).
//!
//! bl2: chưa có bộ vẽ gọi (`Blur` vẽ từ bl5); biên của chuỗi hiệu ứng dùng [`sigma_px`], [`offset_px`], [`reach`].
//! Mục chỉ test dùng ở bl2 mang `allow(dead_code)` riêng (ngoài `cfg(test)`), kèm bước sẽ dùng nó.

use super::shadow::PARAM_CLAMP_PX;
use crate::graphics::effect::SIGMA_IDENTITY_PX;

#[cfg(test)]
pub(super) mod footprint;
#[cfg(test)]
mod tests;

/// σ tối đa ở pixel vật lý của một bước làm mờ (Q17, nội bộ): σ_px lớn hơn bị kẹp về số này.
pub(crate) const MAX_BLUR_SIGMA_PX: f32 = 256.0;

/// Nhân Gaussian cắt ở `KERNEL_CUT_SIGMAS × σ'` mỗi phía (Q-B2: `⌈4σ'⌉`, như `KERNEL_CUT_SIGMAS` của tham chiếu
/// bóng `graphics/shadow_ref.rs`; cắt ở `3σ'` làm thuật toán trượt Q4 ở nội dung tối, C-B2).
pub(crate) const KERNEL_CUT_SIGMAS: f64 = 4.0;

/// Các bậc hạ mẫu cho phép, từ mịn tới thô (ADR 0019 QĐ-8).
pub(crate) const DIVISORS: [u32; 4] = [1, 2, 4, 8];

/// Bậc hạ mẫu thô nhất (`d = 8`); `reach` lấy tầm ở bậc này để biên không đổi khi hạ (ADR 0019 QĐ-12).
pub(crate) const MAX_DIVISOR: u32 = 8;

/// σ' (σ ở độ phân giải hạ) tối đa của bậc `d_σ`: `d_σ` là bậc nhỏ nhất có `σ_px / d <= 8` (ADR 0019 QĐ-8).
// Chỉ test dùng ở bl2 (qua `base_divisor`); kế hoạch khung dùng từ bl4.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const MAX_SIGMA_PER_LEVEL_PX: f32 = 8.0;

/// Bán kính nhân lớn nhất ở mọi bậc dùng được (`d >= d_σ`): σ' `<= 8` ở `d < 8`, σ' `<= 256 / 8 = 32` ở `d = 8`, nên
/// `K <= ⌈4 × 32⌉ = 128` (129 trọng số một phía).
// Chỉ test dùng ở bl2; bố trí uniform `EffectParams` (số trọng số tối đa) dùng từ bl5 (3.7).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const MAX_KERNEL_RADIUS: u32 = 128;

/// σ ở pixel vật lý của σ `sigma_dp` (dp, đã kẹp vào `[0, MAX_EFFECT_SIGMA_DP]` ở hàm dựng) ở `scale` (hữu hạn,
/// dương): `min(sigma_dp × scale, MAX_BLUR_SIGMA_PX)`, nhân `f32` không làm tròn trước (vd. `51,2 × 5 = 256,0`). Tích
/// tràn `+∞` cho cận; NaN (không tới được đây vì σ đã kẹp) cũng cho cận (`f32::min`).
pub(crate) fn sigma_px(sigma_dp: f32, scale: f32) -> f32 {
    (sigma_dp * scale).min(MAX_BLUR_SIGMA_PX)
}

/// Bước làm mờ σ `sigma_px` là phép đồng nhất (`σ_px < SIGMA_IDENTITY_PX`): `Blur` bị bỏ, `DropShadow` thành bóng
/// sắc (chỉ dịch), QĐ-1.
pub(crate) fn is_identity(sigma_px: f32) -> bool {
    sigma_px < SIGMA_IDENTITY_PX
}

/// Một thành phần `offset` của `DropShadow` ở pixel vật lý: `v_dp × scale` (tích hai `f32` chính xác trong `f64`)
/// kẹp vào `±2^14` px (`PARAM_CLAMP_PX`, như `plan_shadow`) rồi đổi `f32`. Số lớn nhân scale có thể tràn khỏi `f32`
/// (vd. `3e38 × 3`); kẹp trong `f64` giữ nó hữu hạn. Biên (`gpu/effect_bounds.rs`) và bước vẽ dùng cùng một giá trị
/// này, nên lề tính trên đúng độ dịch mà GPU dùng.
pub(crate) fn offset_px(v_dp: f32, scale: f32) -> f32 {
    (f64::from(v_dp) * f64::from(scale)).clamp(-PARAM_CLAMP_PX, PARAM_CLAMP_PX) as f32
}

/// Bậc gốc `d_σ` của σ `sigma_px`: `d` nhỏ nhất trong [`DIVISORS`] có `σ_px / d <= 8`; không có thì 8 (ADR 0019
/// QĐ-8). Chia cho luỹ thừa 2 trong `f32` là chính xác.
// Chỉ test gọi ở bl2; kế hoạch khung (bậc gốc của thang H-B) gọi từ bl4 (3.6).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn base_divisor(sigma_px: f32) -> u32 {
    DIVISORS
        .into_iter()
        .find(|&d| sigma_px / d as f32 <= MAX_SIGMA_PER_LEVEL_PX)
        .unwrap_or(MAX_DIVISOR)
}

/// Bậc hạ mẫu sau khi hạ `k` bậc từ `base` (= `d_σ`): `min(8, base × 2^k)`; `k = 0` là chất lượng `Full`.
// Chỉ test gọi ở bl2; thang H-B gọi từ bl4 (3.6).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn level_divisor(base: u32, k: u32) -> u32 {
    // `base` ngoài [`DIVISORS`] được đưa về bậc lớn nhất của tập không vượt nó (như [`level_args`]), nên kết quả luôn
    // thuộc [`DIVISORS`]: `level_divisor(3, 0) = 2`, `level_divisor(0, 1) = 2`. `k >= 3` đã chạm bậc thô nhất.
    divisor_floor(base)
        .saturating_mul(1 << k.min(3))
        .min(MAX_DIVISOR)
}

/// Bậc **lớn nhất của [`DIVISORS`] không vượt `max(d, 1)`** (0, 1 ⇒ 1; 2, 3 ⇒ 2; 4..=7 ⇒ 4; `>= 8` ⇒ 8). Một nơi duy
/// nhất định nghĩa phép chiếu miền của `d`, dùng chung cho [`level_args`] và [`level_divisor`].
fn divisor_floor(d: u32) -> u32 {
    DIVISORS.into_iter().rev().find(|&v| v <= d).unwrap_or(1)
}

/// Đối số của các hàm theo bậc (`kernel_radius`, `kernel_weights`, `level_reach`) đưa về miền hợp lệ, như
/// [`sigma_px`] và [`offset_px`] kẹp đầu vào của chúng. σ_px kẹp vào `[0, MAX_BLUR_SIGMA_PX]` (miền của [`sigma_px`]).
/// Miền của `d` là tập rời [`DIVISORS`] `{1, 2, 4, 8}` (ADR 0019 QĐ-8, `changes/WP-BLUR.md` 3.3), không phải đoạn
/// `[1, 8]`: `d` được thay bằng bậc **lớn nhất của [`DIVISORS`] không vượt `max(d, 1)`** (0, 1 ⇒ 1; 2, 3 ⇒ 2;
/// 4..=7 ⇒ 4; `>= 8` ⇒ 8), tức làm tròn xuống bậc mịn hơn, không bao giờ thô hơn bậc được xin (chỉ thang H-B chủ động
/// hạ bậc). Hai đầu trùng phép kẹp `[1, 8]` cũ; tầm ở bậc đã chiếu vẫn `<= reach(σ)` vì `reach` phủ mọi bậc của
/// [`DIVISORS`]. Trong miền không đổi gì; nơi gọi đúng lấy `d` từ [`DIVISORS`] hay [`level_divisor`] (luôn thuộc tập).
/// Ngoài miền (không tới được từ nơi gọi đúng) kết quả vẫn hữu hạn và nhỏ: không chiếu thì `d = 0` chia cho 0 và σ
/// khổng lồ cho `K = u32::MAX`, `kernel_weights` cố cấp `2^32` phần tử; sau khi chiếu `K <= ⌈4 × 256⌉ = 1.024`. NaN
/// giữ NaN, cho `K = 0`.
fn level_args(sigma_px: f32, d: u32) -> (f32, u32) {
    (sigma_px.clamp(0.0, MAX_BLUR_SIGMA_PX), divisor_floor(d))
}

/// Bán kính nhân `K = ⌈KERNEL_CUT_SIGMAS × σ'⌉`, σ' = `sigma_px / d`, tính trong `f64` (đổi `f32` sang `f64` và chia
/// luỹ thừa 2 là chính xác, nên `K` là trần đúng của số thực). Đối số ngoài miền được đưa về miền
/// ([`level_args`]).
pub(crate) fn kernel_radius(sigma_px: f32, d: u32) -> u32 {
    let (sigma_px, d) = level_args(sigma_px, d);
    (KERNEL_CUT_SIGMAS * f64::from(sigma_px) / f64::from(d)).ceil() as u32
}

/// Trọng số một phía `w_0..=w_K` của nhân ở bậc `d`: `w_j ∝ exp(−j² / (2σ'²))`, chuẩn hoá trong `f64` để
/// `w_0 + 2 Σ_{j>=1} w_j = 1` (nhân đối xứng `−K..=K`), rồi đổi `f32`. `K = 0` (σ' = 0, không tới được từ bước
/// không đồng nhất) cho `[1]`. Đối số ngoài miền được đưa về miền ([`level_args`]): tối đa 1.025 phần tử.
// Chỉ test gọi ở bl2; uniform trọng số của `fs_blur` dùng từ bl5 (3.7).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn kernel_weights(sigma_px: f32, d: u32) -> Vec<f32> {
    let (sigma_px, d) = level_args(sigma_px, d);
    let radius = kernel_radius(sigma_px, d);
    if radius == 0 {
        return vec![1.0];
    }
    let sigma = f64::from(sigma_px) / f64::from(d);
    let raw: Vec<f64> = (0..=radius)
        .map(|j| {
            let j = f64::from(j);
            (-(j * j) / (2.0 * sigma * sigma)).exp()
        })
        .collect();
    let total = raw[0] + 2.0 * raw[1..].iter().sum::<f64>();
    raw.iter().map(|w| (w / total) as f32).collect()
}

/// Tầm (pixel, một trục, đối xứng) của bước làm mờ σ `sigma_px` khi chạy ở bậc `d`: `K` ở `d = 1`,
/// `d·K + 3d/2 − 1` ở `d > 1` (hạ hộp `d × d`, chập, phóng song tuyến; phụ lục A.1 (1)). Đối số ngoài miền được đưa
/// về miền ([`level_args`]): `d = 0` không làm tràn `3d/2 − 1`, `d` lớn không làm tràn `d·K` (`d <= 8` nên tầm
/// `<= 8·⌈1.024 / 8⌉ + 11 = 1.035`).
pub(crate) fn level_reach(sigma_px: f32, d: u32) -> u32 {
    let (sigma_px, d) = level_args(sigma_px, d);
    let k = kernel_radius(sigma_px, d);
    if d == 1 { k } else { d * k + 3 * d / 2 - 1 }
}

/// `reach(σ)` của ADR 0019 QĐ-12: 0 nếu bước là đồng nhất ([`is_identity`]); ngược lại tầm ở bậc thô nhất `d = 8`,
/// `8·⌈σ_px / 2⌉ + 11`. Lớn hơn hoặc bằng tầm ở mọi bậc và `⌈3σ_px⌉` (A.1 (2)); không phụ thuộc bậc đang chạy nên
/// biên, damage và target không đổi khi chất lượng hạ. Bóng giải tích của hình giữ `⌈3σ⌉` (không dùng hàm này).
pub(crate) fn reach(sigma_px: f32) -> u32 {
    if is_identity(sigma_px) {
        0
    } else {
        level_reach(sigma_px, MAX_DIVISOR)
    }
}
