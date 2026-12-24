//! Tham số hiệu ứng vẽ (ADR 0019 mục 4): hiện có bóng giải tích của hình chữ nhật ([`BoxShadow`]), gắn vào
//! hình bằng `RectPrimitive::with_shadow` (bóng ngoài, CSS `box-shadow`) và
//! `RectPrimitive::with_inner_shadow` (bóng trong, CSS `inset`). Bộ lọc nội dung của lớp (`Effect`: `Blur`,
//! `DropShadow`, WP-BLUR) chưa công khai: mới có kiểu dữ liệu và luật danh sách.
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
        Self {
            offset: Point::new(finite_or_zero(self.offset.x), finite_or_zero(self.offset.y)),
            sigma: clamp_sigma(self.sigma),
            spread: finite_or_zero(self.spread),
            color: self.color,
        }
    }
}

mod color_matrix;
mod entry;

#[cfg(test)]
pub(crate) use color_matrix::ColorMatrix;
pub(crate) use color_matrix::LUMA;
#[cfg(test)]
pub(crate) use entry::Noise;
pub(crate) use entry::{BackdropFilter, EffectEntry, EffectList};

/// Số bộ lọc nội dung tối đa trong danh sách hiệu ứng của một lớp (ADR 0019 QĐ-6, đề xuất Q17). `Backdrop` và
/// `Refraction` không tính vào trần này.
pub(crate) const MAX_EFFECTS_PER_LAYER: usize = 4;

/// Độ dài lớn nhất của một danh sách hợp lệ: đủ bộ lọc nội dung, một `Backdrop` và một `Refraction`. Danh sách dài hơn
/// luôn trái một luật đếm của [`check_chain`].
const MAX_CHAIN_LEN: usize = MAX_EFFECTS_PER_LAYER + 2;

/// σ (dp) vào `[0, MAX_EFFECT_SIGMA_DP]`; NaN và số âm (kể cả −∞) thành 0.
fn clamp_sigma(sigma: f32) -> f32 {
    // NaN và số âm không qua phép so sánh.
    if sigma >= 0.0 {
        sigma.min(MAX_EFFECT_SIGMA_DP)
    } else {
        0.0
    }
}

/// `v` nếu hữu hạn, ngược lại 0.
fn finite_or_zero(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

/// Một bộ lọc nội dung của lớp (ADR 0019 4.4, QĐ-6), áp theo thứ tự trong danh sách lên ảnh của lớp:
/// `LayerPrimitive::with_effects`.
///
/// Chưa công khai: cả kiểu, `Blur`, `DropShadow` và `with_effects` mở một đợt ở bl9, khi bộ vẽ chạy được chúng cùng
/// mọi phương án lùi (`changes/WP-BLUR.md` 3.1). Tới đó chỉ là dữ liệu.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub(crate) enum Effect {
    /// Làm mờ ảnh.
    Blur(Blur),
    /// Bóng của ảnh, vẽ dưới ảnh.
    DropShadow(DropShadow),
}

impl Effect {
    /// Bản đã kẹp ([`Blur::effective`], [`DropShadow::effective`]).
    pub(crate) fn effective(self) -> Self {
        match self {
            Self::Blur(blur) => Self::Blur(blur.effective()),
            Self::DropShadow(shadow) => Self::DropShadow(shadow.effective()),
        }
    }

    /// Thẻ loại cho [`check_chain`].
    pub(crate) fn kind(&self) -> EffectKind {
        match self {
            Self::Blur(_) => EffectKind::Blur,
            Self::DropShadow(_) => EffectKind::DropShadow,
        }
    }

    /// Mọi kênh màu hữu hạn (bước không có màu: luôn đúng). Màu không có giá trị trung tính để kẹp, nên
    /// `with_effects` từ chối thay vì sửa (Q-B15).
    pub(crate) fn has_finite_color(&self) -> bool {
        match self {
            Self::Blur(_) => true,
            Self::DropShadow(DropShadow { color, .. }) => [color.r, color.g, color.b, color.a]
                .iter()
                .all(|v| v.is_finite()),
        }
    }
}

impl From<Blur> for Effect {
    fn from(blur: Blur) -> Self {
        Self::Blur(blur)
    }
}

impl From<DropShadow> for Effect {
    fn from(shadow: DropShadow) -> Self {
        Self::DropShadow(shadow)
    }
}

/// Làm mờ Gaussian ảnh của lớp (CSS `filter: blur()`).
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub(crate) struct Blur {
    /// Độ lệch chuẩn (dp), kẹp vào `[0, MAX_EFFECT_SIGMA_DP]`, NaN ⇒ 0.
    pub(crate) sigma: f32,
}

// Tới bl9 chỉ test dựng hiệu ứng.
#[cfg_attr(not(test), allow(dead_code))]
impl Blur {
    /// Làm mờ với độ lệch chuẩn `sigma` (dp).
    pub(crate) fn new(sigma: f32) -> Self {
        Self { sigma }.effective()
    }

    /// Tham số như CSS `blur(radius)`: σ = `radius`, **không** chia đôi (khác [`DropShadow::css`]).
    pub(crate) fn css(radius: f32) -> Self {
        Self::new(radius)
    }
}

impl Blur {
    /// Bản đã kẹp σ (dùng ở hàm dựng và lúc `with_effects` lưu: trường gán thẳng được).
    fn effective(self) -> Self {
        Self {
            sigma: clamp_sigma(self.sigma),
        }
    }
}

/// Bóng đổ của ảnh của lớp (CSS `filter: drop-shadow()`): kênh alpha làm mờ, dịch, tô màu, ghép dưới ảnh.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub(crate) struct DropShadow {
    /// Vectơ dịch (dp). Thành phần không hữu hạn ⇒ 0.
    pub(crate) offset: Point,
    /// Độ lệch chuẩn (dp), kẹp vào `[0, MAX_EFFECT_SIGMA_DP]`, NaN ⇒ 0.
    pub(crate) sigma: f32,
    /// Màu (sRGB, alpha thẳng). Hàm dựng giữ nguyên; kênh không hữu hạn bị `with_effects` từ chối.
    pub(crate) color: Color,
}

// Tới bl9 chỉ test dựng hiệu ứng.
#[cfg_attr(not(test), allow(dead_code))]
impl DropShadow {
    /// Bóng dịch `offset`, độ lệch chuẩn `sigma` (dp), màu `color`.
    pub(crate) fn new(offset: Point, sigma: f32, color: Color) -> Self {
        Self {
            offset,
            sigma,
            color,
        }
        .effective()
    }

    /// Tham số như CSS `drop-shadow()`: σ = `blur / 2`.
    pub(crate) fn css(offset_x: f32, offset_y: f32, blur: f32, color: Color) -> Self {
        Self::new(Point::new(offset_x, offset_y), blur / 2.0, color)
    }
}

impl DropShadow {
    /// Bản đã kẹp σ và `offset`, màu giữ nguyên (dùng ở hàm dựng và lúc `with_effects` lưu).
    fn effective(self) -> Self {
        Self {
            offset: Point::new(finite_or_zero(self.offset.x), finite_or_zero(self.offset.y)),
            sigma: clamp_sigma(self.sigma),
            color: self.color,
        }
    }
}

/// Thẻ loại hiệu ứng của ADR 0019, gồm cả loại chưa có biến thể ở [`Effect`]: luật cấu trúc của danh sách viết một
/// lần ở [`check_chain`] (Q-B1), WP sau chỉ thêm biến thể và `kind()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EffectKind {
    /// [`Blur`].
    Blur,
    /// [`DropShadow`].
    DropShadow,
    /// [`BackdropFilter`], chưa ở [`Effect`].
    Backdrop,
    /// [`color_matrix::ColorMatrix`], chưa ở [`Effect`].
    ColorMatrix,
    /// [`entry::Noise`], chưa ở [`Effect`].
    Noise,
    /// Khúc xạ (WP-REFRACT).
    #[cfg_attr(not(test), allow(dead_code))]
    Refraction,
}

impl EffectKind {
    /// Bộ lọc nội dung, tức loại tính vào [`MAX_EFFECTS_PER_LAYER`].
    pub(crate) fn is_content_filter(self) -> bool {
        match self {
            Self::Blur | Self::DropShadow | Self::ColorMatrix | Self::Noise => true,
            Self::Backdrop | Self::Refraction => false,
        }
    }
}

/// Luật cấu trúc của danh sách hiệu ứng (ADR 0019 QĐ-9 bảng 1); `has_shape`: lớp đã có hình. Lỗi là lý do.
pub(crate) fn check_chain(kinds: &[EffectKind], has_shape: bool) -> Result<(), &'static str> {
    let count = |kind| kinds.iter().filter(|k| **k == kind).count();
    let backdrops = count(EffectKind::Backdrop);
    let refractions = count(EffectKind::Refraction);
    if kinds.iter().filter(|k| k.is_content_filter()).count() > MAX_EFFECTS_PER_LAYER {
        Err("more than 4 content filters")
    } else if backdrops > 1 {
        Err("more than one Backdrop")
    } else if refractions > 1 {
        Err("more than one Refraction")
    } else if refractions > backdrops {
        Err("Refraction without Backdrop")
    } else if backdrops > 0 && !has_shape {
        Err("Backdrop needs a layer shape (call with_shape first)")
    } else {
        Ok(())
    }
}

/// Đọc danh sách hiệu ứng rồi kiểm bằng [`check_chain`]; `kind` là thẻ của một phần tử. Đọc tối đa
/// `MAX_CHAIN_LEN + 1` phần tử: đủ để từ chối mọi danh sách quá dài, nên không cắt im lặng danh sách nào, và iterator
/// vô hạn trả lỗi chứ không treo.
pub(crate) fn collect_chain<T>(
    items: impl IntoIterator<Item = T>,
    kind: impl Fn(&T) -> EffectKind,
    has_shape: bool,
) -> Result<Vec<T>, &'static str> {
    let items: Vec<T> = items.into_iter().take(MAX_CHAIN_LEN + 1).collect();
    let kinds: Vec<EffectKind> = items.iter().map(kind).collect();
    check_chain(&kinds, has_shape)?;
    Ok(items)
}

const _: () = assert!(
    MAX_EFFECTS_PER_LAYER == 4,
    "thông điệp của check_chain ghi số 4"
);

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

    /// X1 (phần `Blur`, `DropShadow`): hàm dựng kẹp σ và offset như `BoxShadow`, giữ nguyên màu.
    #[test]
    fn effect_ctor_clamps() {
        for (raw, want) in [
            (f32::NAN, 0.0),
            (-3.0, 0.0),
            (f32::NEG_INFINITY, 0.0),
            (f32::INFINITY, MAX_EFFECT_SIGMA_DP),
            (64.5, MAX_EFFECT_SIGMA_DP),
            (64.0, 64.0),
            (0.3, 0.3),
        ] {
            assert_eq!(Blur::new(raw).sigma, want, "Blur::new({raw})");
            let shadow = DropShadow::new(Point::new(1.0, 2.0), raw, RED);
            assert_eq!(shadow.sigma, want, "DropShadow::new σ {raw}");
        }
        for (raw, want) in [
            (f32::NAN, 0.0),
            (f32::INFINITY, 0.0),
            (f32::NEG_INFINITY, 0.0),
            (-1e30, -1e30),
            (3e38, 3e38),
        ] {
            let x = DropShadow::new(Point::new(raw, 7.0), 1.0, RED).offset;
            let y = DropShadow::new(Point::new(7.0, raw), 1.0, RED).offset;
            assert_eq!((x, y), (Point::new(want, 7.0), Point::new(7.0, want)));
        }
        let odd = Color::new(2.0, -1.0, f32::INFINITY, 0.25);
        assert_eq!(DropShadow::new(Point::new(0.0, 0.0), 1.0, odd).color, odd);
    }

    /// X3 (phần `Blur`, `DropShadow`): `Blur::css(r)` có σ = r, `DropShadow::css` có σ = blur / 2; cả hai vẫn kẹp.
    #[test]
    fn effect_css_matches_new() {
        assert_eq!(Blur::css(9.0), Blur::new(9.0));
        assert_eq!(Blur::css(1e9).sigma, MAX_EFFECT_SIGMA_DP);
        assert_eq!(Blur::css(f32::NAN).sigma, 0.0);
        assert_eq!(
            DropShadow::css(3.0, -5.0, 9.0, RED),
            DropShadow::new(Point::new(3.0, -5.0), 4.5, RED)
        );
        let clamped = DropShadow::css(f32::NAN, 1.0, 200.0, RED);
        assert_eq!(
            (clamped.offset, clamped.sigma),
            (Point::new(0.0, 1.0), MAX_EFFECT_SIGMA_DP)
        );
    }

    /// X2 ở mức thẻ (Q-B1): mọi luật cấu trúc của ADR 0019 QĐ-9 bảng 1, kể cả luật chưa dựng được từ `Effect`.
    #[test]
    fn check_chain_rejects_every_structural_error() {
        use EffectKind::{Backdrop, Blur, ColorMatrix, DropShadow, Noise, Refraction};
        for (kinds, has_shape) in [
            (&[][..], false),
            (&[Blur, DropShadow, ColorMatrix, Noise], false),
            (&[Backdrop], true),
            (&[Refraction, Backdrop], true),
            (
                &[Blur, Backdrop, DropShadow, Refraction, ColorMatrix, Noise],
                true,
            ),
        ] {
            assert_eq!(check_chain(kinds, has_shape), Ok(()), "{kinds:?}");
        }
        for (kinds, has_shape, reason) in [
            (&[Blur; 5][..], true, "content filters"),
            (
                &[Blur, DropShadow, ColorMatrix, Noise, Blur],
                false,
                "content filters",
            ),
            (&[Backdrop, Backdrop], true, "more than one Backdrop"),
            (
                &[Backdrop, Refraction, Refraction],
                true,
                "more than one Refraction",
            ),
            (&[Refraction], true, "Refraction without Backdrop"),
            (&[Backdrop], false, "needs a layer shape"),
            (&[Backdrop, Refraction], false, "needs a layer shape"),
        ] {
            let error = check_chain(kinds, has_shape).expect_err("phải lỗi");
            assert!(error.contains(reason), "{kinds:?}: {error}");
        }
    }

    /// #325: danh sách hợp lệ dài nhất (bốn bộ lọc, `Backdrop`, `Refraction`) được giữ đủ, ở mọi vị trí của hai loại
    /// không phải bộ lọc; thêm một phần tử bất kỳ là lỗi, không phải bị cắt im lặng. Iterator vô hạn trả lỗi.
    #[test]
    fn collect_chain_never_drops_entries_silently() {
        use EffectKind::{Backdrop, Blur, ColorMatrix, DropShadow, Noise, Refraction};
        let collect = |kinds: &[EffectKind]| collect_chain(kinds.iter().copied(), |k| *k, true);
        for longest in [
            [Blur, DropShadow, ColorMatrix, Noise, Backdrop, Refraction],
            [Backdrop, Refraction, Blur, DropShadow, ColorMatrix, Noise],
            [Blur, Backdrop, DropShadow, ColorMatrix, Refraction, Noise],
        ] {
            assert_eq!(collect(&longest), Ok(longest.to_vec()));
            for extra in [Blur, DropShadow, ColorMatrix, Noise, Backdrop, Refraction] {
                let mut kinds = longest.to_vec();
                kinds.push(extra);
                assert!(collect(&kinds).is_err(), "{kinds:?}");
            }
        }
        for kind in [Blur, Backdrop, Refraction] {
            let endless = collect_chain(std::iter::repeat(kind), |k| *k, true);
            assert!(endless.is_err(), "{kind:?}");
        }
    }

    /// Trần `MAX_EFFECTS_PER_LAYER` chỉ tính bộ lọc nội dung (ADR 0019 QĐ-6), không tính `Backdrop`, `Refraction`.
    #[test]
    fn effects_kind_counts_content_filters() {
        use EffectKind::{Backdrop, Blur, ColorMatrix, DropShadow, Noise, Refraction};
        for kind in [Blur, DropShadow, ColorMatrix, Noise] {
            assert!(kind.is_content_filter(), "{kind:?}");
        }
        for kind in [Backdrop, Refraction] {
            assert!(!kind.is_content_filter(), "{kind:?}");
        }
    }
}
