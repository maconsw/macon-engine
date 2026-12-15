//! Tham số hiệu ứng vẽ (ADR 0019 mục 4): hiện có bóng giải tích của hình chữ nhật ([`BoxShadow`]), gắn vào
//! hình bằng `RectPrimitive::with_shadow` (bóng ngoài, CSS `box-shadow`) và
//! `RectPrimitive::with_inner_shadow` (bóng trong, CSS `inset`).
//!
//! # Đơn vị và kẹp
//! Mọi độ dài tính bằng dp; bộ vẽ nhân `scale` ra pixel vật lý, không làm tròn (σ ở pixel = σ dp × scale,
//! nên bóng to dần theo DPI như CSS). Giá trị được kẹp ở hàm dựng **và** lại lúc vẽ (trường công khai gán
//! thẳng được): σ vào `[0, MAX_EFFECT_SIGMA_DP]` (NaN ⇒ 0), `offset`/`spread` không hữu hạn ⇒ 0. Lúc vẽ, sau khi
//! nhân `scale`, `offset`, `spread`, σ còn bị kẹp vào `±2^14` px vật lý (miền số, xem [`BoxShadow`]). Kẹp không
//! phải lỗi và không được đếm.

use crate::geometry::{Color, Point};

/// σ tối đa (dp) của mọi hiệu ứng làm mờ. Đề xuất ban đầu, chốt bằng số đo; σ lớn hơn bị kẹp về số này.
pub const MAX_EFFECT_SIGMA_DP: f32 = 64.0;

/// Ngưỡng σ (pixel vật lý) dưới đó bước làm mờ là phép đồng nhất: bóng vẽ như bóng **sắc** (mặt nạ SDF khử
/// răng cưa 1 px, cùng công thức với cạnh của hình). Hằng nội bộ (ADR 0019 QĐ-1), WP-BLUR có thể đổi.
///
/// Ở ngưỡng, ảnh **nhảy**: dưới ngưỡng là mặt nạ hộp 1 px `clamp(0,5 − d)`, từ ngưỡng trở lên là Gaussian
/// của mặt nạ liên tục. Ở pixel có tâm cách mép `0,25` px về phía trong, mặt nạ cho `0,75` còn Gaussian
/// σ = 0,25 px cho `Φ(1) ≈ 0,841` (ước lượng tay ≈ 23/255). Kết quả của MÔ HÌNH CPU của shader (test
/// `sigma_threshold_jump_is_measured` của `gpu::shadow`, σ 0,24 → 0,26 px, bóng đen đặc, độ phủ tuyến tính):
/// `0,750 → 0,832`, lệch `0,082` (≈ 21/255) ở pixel mép. Trên GPU, test chỉ kiểm mỗi bên khớp tham chiếu CPU và
/// pixel mép có đổi; chưa đo độ lớn bước nhảy trên GPU.
pub(crate) const SIGMA_IDENTITY_PX: f32 = 0.25;

/// Bóng giải tích của hình chữ nhật (bo góc) theo ngữ nghĩa CSS `box-shadow`: tính trong shader, không
/// texture, không target trung gian. Cùng kiểu cho bóng ngoài (`RectPrimitive::with_shadow`) và bóng trong
/// (`RectPrimitive::with_inner_shadow`).
///
/// # Ngữ nghĩa (pixel vật lý, sau khi kẹp)
/// - **Bóng ngoài:** hình bóng là hình dịch `offset`, nới `spread` mỗi cạnh (âm thì co), bán kính góc
///   `max(0, r + spread)` với `r` là bán kính đã kẹp của hình. Bóng là Gaussian σ của hình bóng, nhân màu,
///   rồi **bị cắt trong vùng của chính hình** (nhân `1 − độ phủ của hình`): hình trong suốt chỉ mang bóng
///   không để lộ bóng bên dưới nó.
/// - **Bóng trong:** "lỗ" là hình co `spread` mỗi cạnh, bán kính `max(0, r − spread)`, dịch `offset`; bóng là
///   `màu × (1 − Gaussian của lỗ)` trong vùng bên trong **viền** của hình (không viền: cả hình). Lỗ rỗng ⇒
///   cả vùng đó tô màu bóng.
/// - Khác CSS: bán kính bóng luôn là `r ± spread` (CSS dùng công thức khác khi `r < |spread|`, vd. hình
///   sắc có `spread > 0` thì ở đây góc bóng bo bán kính `spread`, CSS giữ góc sắc).
/// - σ dưới 0,25 px vật lý: bóng sắc (cạnh khử răng cưa 1 px như hình). Ảnh nhảy một bậc nhỏ ở pixel mép
///   khi σ đi qua ngưỡng này.
///
/// # Miền số (pixel vật lý, sau khi nhân `scale`)
/// - `offset` (từng thành phần), `spread` và σ được **kẹp** vào `[−2^14, 2^14]` px (σ vào `[0, 2^14]`) trước mọi
///   phép hình học; bóng vẽ ra là bóng đúng của tham số đã kẹp. Ví dụ `spread` `10^6` px quanh hình 20 px vẽ như
///   `spread` 16.384 px; `offset` `f32::MAX` dời bóng 16.384 px.
/// - Hình (`x`, `y`, `x + rộng`, `y + cao` của hình nhân `scale`) phải nằm trong `[−2^15, 2^15]` px (32.768 px,
///   khoảng 8 màn hình 4K), rộng và cao không quá `2^15` px, và hữu hạn (kể cả bán kính, viền). Hình ngoài miền
///   thì **bóng bị bỏ và đếm** `Diagnostics::effects_skipped` (hình vẫn đi đường thường).
/// - Trong miền, đầu vào hình học được lượng tử về lưới `2^-32` px (lệch tối đa `2^-33` px), rồi hình bóng tính
///   chính xác trên số nguyên và mới làm tròn về `f32` cho GPU; quad bóng ngoài còn bị giới hạn theo `⌈3σ⌉` (đuôi
///   Gaussian ngoài đó không được vẽ); mọi
///   số của hình bóng có độ lớn `<= 2^16` px nên lệch giá trị chính xác `<= 2^-9` px (độ phủ lệch `<= 0,8/255` mỗi
///   số). Ngoài lượng tử đầu vào và giới hạn `⌈3σ⌉` không có phép cắt hay xấp xỉ nào khác.
///
/// # Khi nào bóng không được vẽ
/// Bộ vẽ **bỏ** bóng (không vẽ, không đếm `FrameStats::shadows`, không đếm `effects_skipped`) khi: alpha
/// của màu bằng 0 (NaN coi như 0); bóng ngoài có hình bóng rỗng (rộng hoặc cao `<= 0` sau `spread` đã kẹp);
/// bóng sắc (σ dưới ngưỡng) có `offset` bằng 0 và `spread <= 0`; hoặc quad của bóng nằm ngoài clip (như mọi
/// primitive, ví dụ hình bóng dời ra ngoài đích). Hình ngoài miền số (mục trên) thì bóng bị bỏ và **được đếm**
/// `effects_skipped` (bóng có thể thấy mà không vẽ). Còn lại bóng được vẽ và đếm `shadows`, kể cả lỗ bóng trong
/// rỗng hay dời ra xa (tô kín vùng trong viền) và lỗ phủ kín (không để lại gì).
///
/// Ngân sách instance không đủ cho hình cùng các bóng của nó thì MỌI bóng của hình bị bỏ, mỗi bóng cộng
/// `Diagnostics::effects_skipped`; sau đó hình đi đúng đường của hình không bóng: hình chỉ được vẽ khi ngân sách
/// còn đủ cho quad của nó (gradient có thể lùi tiếp về `fill`). Không đủ cả quad thì hình cũng bị bỏ
/// (`rects_dropped`, `over_budget`; `OffscreenRenderer::render` trả `Error::Budget`), và các bóng đã cộng vào
/// `effects_skipped` vẫn được tính.
///
/// ```
/// use macon_engine::geometry::{Color, Point};
/// use macon_engine::graphics::effect::BoxShadow;
///
/// let soft = BoxShadow::css(0.0, 8.0, 24.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.3));
/// assert_eq!(soft.sigma, 12.0); // σ = blur / 2
/// assert_eq!(soft, BoxShadow::new(Point::new(0.0, 8.0), 12.0, soft.color));
/// let wide = soft.with_spread(4.0);
/// assert_eq!(wide.spread, 4.0);
/// // Kẹp ở hàm dựng: σ vào [0, MAX_EFFECT_SIGMA_DP], NaN ⇒ 0.
/// assert_eq!(BoxShadow::new(Point::new(0.0, 0.0), f32::NAN, Color::BLACK).sigma, 0.0);
/// assert_eq!(BoxShadow::new(Point::new(0.0, 0.0), 1e9, Color::BLACK).sigma, 64.0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct BoxShadow {
    /// Vectơ dịch `(dx, dy)` (dp). Không hữu hạn ⇒ 0; lúc vẽ kẹp `±2^14` px vật lý.
    pub offset: Point,
    /// Độ lệch chuẩn Gaussian (dp), kẹp vào `[0, MAX_EFFECT_SIGMA_DP]`, NaN ⇒ 0; lúc vẽ kẹp `2^14` px vật lý.
    pub sigma: f32,
    /// Nới (dương) hoặc co (âm) mỗi cạnh (dp). Không hữu hạn ⇒ 0; lúc vẽ kẹp `±2^14` px vật lý.
    pub spread: f32,
    /// Màu (sRGB, alpha thẳng). Alpha 0 (hoặc NaN) ⇒ bóng không được vẽ.
    pub color: Color,
}

impl BoxShadow {
    /// Bóng dịch `offset`, độ mờ `sigma` (dp), `spread` 0, màu `color`.
    pub fn new(offset: Point, sigma: f32, color: Color) -> Self {
        Self {
            offset,
            sigma,
            spread: 0.0,
            color,
        }
        .effective()
    }

    /// Tham số như CSS `box-shadow`: `blur` là "blur radius", σ = `blur / 2`.
    pub fn css(offset_x: f32, offset_y: f32, blur: f32, spread: f32, color: Color) -> Self {
        Self {
            offset: Point::new(offset_x, offset_y),
            sigma: blur / 2.0,
            spread,
            color,
        }
        .effective()
    }

    /// Đặt `spread` (dp, âm được; không hữu hạn ⇒ 0).
    #[must_use]
    pub fn with_spread(mut self, spread: f32) -> Self {
        self.spread = spread;
        self.effective()
    }

    /// Bản đã kẹp (dùng ở hàm dựng và lúc vẽ): σ vào `[0, MAX_EFFECT_SIGMA_DP]` (NaN ⇒ 0), `offset`/`spread`
    /// không hữu hạn ⇒ 0. Màu giữ nguyên.
    pub(crate) fn effective(self) -> Self {
        let finite = |v: f32| if v.is_finite() { v } else { 0.0 };
        // NaN và số âm (kể cả −∞) không qua phép so sánh: 0.
        let sigma = if self.sigma >= 0.0 {
            self.sigma.min(MAX_EFFECT_SIGMA_DP)
        } else {
            0.0
        };
        Self {
            offset: Point::new(finite(self.offset.x), finite(self.offset.y)),
            sigma,
            spread: finite(self.spread),
            color: self.color,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Color = Color::new(1.0, 0.0, 0.0, 0.5);

    /// X3 (phần bóng): `css` có σ = blur / 2 và bằng `new` + `with_spread`.
    #[test]
    fn css_halves_the_blur_and_matches_new() {
        let css = BoxShadow::css(3.0, -5.0, 9.0, 2.0, RED);
        assert_eq!(css.sigma, 4.5);
        assert_eq!(css.offset, Point::new(3.0, -5.0));
        assert_eq!(
            css,
            BoxShadow::new(Point::new(3.0, -5.0), 4.5, RED).with_spread(2.0)
        );
        assert_eq!(BoxShadow::new(Point::new(0.0, 0.0), 1.0, RED).spread, 0.0);
    }

    #[test]
    fn constructors_clamp_sigma() {
        let at = |sigma| BoxShadow::new(Point::new(0.0, 0.0), sigma, RED).sigma;
        assert_eq!(at(f32::NAN), 0.0);
        assert_eq!(at(-3.0), 0.0);
        assert_eq!(at(f32::NEG_INFINITY), 0.0);
        assert_eq!(at(f32::INFINITY), MAX_EFFECT_SIGMA_DP);
        assert_eq!(at(64.5), MAX_EFFECT_SIGMA_DP);
        assert_eq!(at(64.0), 64.0);
        assert_eq!(at(0.3), 0.3);
        assert_eq!(BoxShadow::css(0.0, 0.0, 200.0, 0.0, RED).sigma, 64.0);
        assert_eq!(BoxShadow::css(0.0, 0.0, f32::NAN, 0.0, RED).sigma, 0.0);
    }

    #[test]
    fn non_finite_offset_and_spread_become_zero() {
        let s = BoxShadow::css(f32::NAN, f32::INFINITY, 2.0, f32::NEG_INFINITY, RED);
        assert_eq!((s.offset, s.spread), (Point::new(0.0, 0.0), 0.0));
        let s = BoxShadow::new(Point::new(f32::NEG_INFINITY, 7.0), 1.0, RED).with_spread(f32::NAN);
        assert_eq!((s.offset, s.spread), (Point::new(0.0, 7.0), 0.0));
        // Hữu hạn (kể cả rất lớn, âm) giữ nguyên.
        let s = BoxShadow::new(Point::new(-1e30, 1e30), 1.0, RED).with_spread(-1e30);
        assert_eq!((s.offset, s.spread), (Point::new(-1e30, 1e30), -1e30));
    }

    /// Kẹp lúc vẽ: trường công khai gán thẳng (trong crate, như bên ngoài gán sau khi dựng) vẫn được kẹp.
    #[test]
    fn effective_clamps_fields_assigned_directly() {
        let mut s = BoxShadow::new(Point::new(1.0, 2.0), 1.0, RED);
        s.sigma = f32::NAN;
        s.offset = Point::new(f32::NAN, 2.0);
        s.spread = f32::INFINITY;
        let e = s.effective();
        assert_eq!(
            (e.sigma, e.offset, e.spread),
            (0.0, Point::new(0.0, 2.0), 0.0)
        );
        s.sigma = 1e6;
        assert_eq!(s.effective().sigma, MAX_EFFECT_SIGMA_DP);
        // Màu không bị kẹp.
        s.color = Color::new(2.0, -1.0, 0.5, 0.25);
        assert_eq!(s.effective().color, s.color);
    }
}
