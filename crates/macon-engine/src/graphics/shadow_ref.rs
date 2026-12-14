//! Tham chiếu CPU cho bóng đổ của hình chữ nhật bo góc (chỉ test, không thuộc API công khai, không đổi
//! hành vi sản phẩm). Tất định, tính bằng `f64`, không cần GPU, không thêm phụ thuộc. Là đích so sánh cho
//! bóng giải tích của bộ vẽ GPU (bóng ngoài/bóng trong của hình chữ nhật bo góc) và cho các test biên của
//! chuỗi hiệu ứng.
//!
//! # Đơn vị và lưới
//! Mọi độ dài là pixel vật lý (dp × scale, không làm tròn; [`RRect::scaled`], [`Shadow::scaled`]). Pixel
//! `(i, j)` có tâm `(i + 0,5, j + 0,5)`; mọi giá trị là giá trị TẠI TÂM pixel.
//!
//! # Mô hình
//! - **Mặt nạ pixel** `M` ([`pixel_mask`]): `M(p) = clamp(d(p) + 0,5, 0, 1)` với `d` là khoảng cách có dấu
//!   (dương bên trong) từ tâm pixel tới mép rect bo góc: dải khử răng cưa 1 px, đúng định nghĩa mặt nạ hình
//!   của ADR về hiệu ứng. Bán kính góc được kẹp vào `[0, min(rộng, cao) / 2]` như
//!   `RectPrimitive::effective_corner_radius`; rect rộng hoặc cao `<= 0` là rỗng (`M = 0`).
//! - **Mặt nạ mờ, số** ([`shadow_mask_numeric`]): tích chập Gaussian 2D của mặt nạ liên tục của hình, tính
//!   bằng lấy mẫu rời rạc trên lưới mịn bước `h = 1 / s` px (`s` nguyên, `h <= σ / 8`, `h <= 1`). Lưới
//!   mịn chứa tâm mọi pixel. Mẫu mịn của rect SẮC là độ phủ chính xác của ô mẫu (diện tích giao ô `h × h`
//!   quanh tâm mẫu với rect, chia `h²`; đúng cả khi rect hẹp hơn `h`); của rect BO GÓC là mặt nạ SDF có
//!   dải khử răng cưa 1 mẫu mịn (`clamp(d / h + 0,5, 0, 1)`, trùng độ phủ ô trên cạnh thẳng khi rect rộng
//!   và cao `>= h`; hẹp hơn thì hai dải chồng nhau, nên ngoài miền). Nhân rời rạc `exp(-x² / 2σ²)`, cắt ở `4σ` mỗi phía, chuẩn hoá tổng = 1,
//!   áp theo hai trục (nhân Gaussian 2D tách được; mặt nạ thì không cần tách được). Cài đặt này KHÔNG
//!   dùng lời giải đóng: nó là phép cầu phương số độc lập để so với lời giải đóng.
//!   σ = 0 là mặt nạ pixel `M` (bóng sắc, khử răng cưa như hình). Tham chiếu không áp ngưỡng
//!   `SIGMA_IDENTITY_PX` của sản phẩm (chưa chốt): bên gọi tự đổi σ dưới ngưỡng thành 0.
//! - **Vì sao không chập thẳng mặt nạ pixel 1 px:** dải 1 px là một bộ lọc hộp rộng 1 px, cộng phương sai
//!   `1/12 px²` vào σ²; ở σ = 0,5 px lệch lời giải đóng nhiều lần 1/255 (test bảng sai số in số đo thật).
//!   Lưới mịn thu nhỏ phương sai thừa thành `h²/12`.
//! - **Lời giải đóng cho rect sắc** ([`sharp_rect_closed_form`]): `½[erf((x − x0)/(σ√2)) − erf((x − x1)/(σ√2))]`
//!   theo mỗi trục, tích hai trục; `erf` tự viết ([`erf`]).
//! - **Bóng ngoài** ([`outer_shadow`], ngữ nghĩa CSS `box-shadow` không `inset`): hình bóng là rect dịch
//!   `offset`, nới `spread` mỗi cạnh (âm thì co), bán kính `max(0, r + spread)`; giá trị
//!   `màu × B(p) × (1 − M(p))` với `B` là mặt nạ mờ của hình bóng: bóng bị cắt trong vùng của chính hình.
//!   Hình bóng rỗng ⇒ 0.
//! - **Bóng trong** ([`inner_shadow`], ngữ nghĩa CSS `inset`): "lỗ" là rect co `spread`, bán kính
//!   `max(0, r − spread)`, dịch `offset`; giá trị `màu × M(p) × (1 − B_lỗ(p))`. Lỗ rỗng ⇒ `màu × M`.
//! - **Màu**: `Color` sRGB alpha thẳng đổi sang tuyến tính premultiplied (`[r·a, g·a, b·a, a]`, kênh tuyến
//!   tính), nhân độ phủ.
//! - **Cắt bằng `(1 − M)`** là lựa chọn của tham chiếu (ADR chỉ ghi "bị cắt bỏ trong vùng của chính hình").
//!   Hệ quả: σ = 0, offset 0, spread 0 cho viền mờ `M(1 − M) <= 0,25 × alpha` ở pixel mép; sản phẩm bỏ hẳn
//!   bóng đó (trường hợp bỏ số 3), nên test GPU của ca bỏ so với ảnh không bóng, không so với tham chiếu này.
//!
//! # Miền cam kết
//! Trong miền dưới đây tham chiếu cho đúng kết quả của mô hình; ngoài miền nó trả lỗi riêng ([`RefError`]),
//! không panic, không trả `Ok` sai, không chạy lâu, không cấp bộ nhớ lớn.
//! - Rect sắc, σ ∈ `{0} ∪ [MIN_NUMERIC_SIGMA_PX, MAX_SIGMA_PX]`, mọi rộng và cao > 0 (kể cả hẹp hơn `h`):
//!   phép số lệch lời giải đóng `<= 1/255` (test bảng sai số, rect mỏng, mô hình ngẫu nhiên).
//! - Rect bo góc (bán kính hiệu dụng > 0) ở phép số (σ > 0): rộng và cao `>= h`, hẹp hơn ⇒ `OutOfDomain`.
//!   Không có lời giải đóng: độ chính xác chỉ được kiểm bằng cận kẹp và các tính chất.
//! - Kích thước: ảnh `<= MAX_IMAGE_PIXELS` pixel; một chiều bằng 0 ⇒ kết quả rỗng ngay sau khi kiểm đầu vào
//!   (không cấp phát, không lặp theo chiều còn lại); lưới mịn và bộ đệm `<= MAX_GRID_SAMPLES`; công việc
//!   chập ước lượng (cận trên, tính trước khi chập) `<= MAX_CONVOLUTION_WORK`; vượt ⇒ `TooLarge`.
//! - [`fine_mask_area`]: chỉ số mẫu mịn trong `±MAX_SAMPLE_INDEX` (kiểm bằng `f64` trước khi ép kiểu),
//!   ngoài ⇒ `OutOfDomain`.
//! - [`RRect::scaled`], [`Shadow::scaled`]: kết quả sau khi nhân cũng phải hợp lệ (hữu hạn, σ `<=`
//!   `MAX_SIGMA_PX`).
//! - Ảnh đưa vào [`encode_srgb8`]: đúng `rộng × cao` pixel, mỗi kênh hữu hạn trong `[0, 1]`,
//!   `r, g, b <= a` (premultiplied), dung sai làm tròn `PIXEL_ROUNDING_TOLERANCE`.
//!
//! # So ảnh GPU
//! [`encode_srgb8`] đưa ảnh tham chiếu về đúng định dạng `offscreen::Image` (sRGB 8 bit, alpha thẳng, tuỳ
//! chọn hợp lên nền); [`compare_rgba8`] và [`assert_matches_reference`] so từng kênh với dung sai tham số
//! (mặc định [`DEFAULT_GPU_TOLERANCE`] = 3/255) và báo vị trí lỗi lớn nhất. Nên dùng nền đục: với alpha gần
//! 0, màu alpha thẳng rất nhạy với sai số.
//!
//! # Hợp đồng lỗi
//! Tham chiếu KHÔNG kẹp như sản phẩm mà từ chối dữ liệu sai ([`RefError`]), để test không lặng lẽ so với
//! một giá trị khác. Mọi đường vào kiểm cùng các bất biến: [`pixel_mask`], [`shadow_mask_numeric`],
//! [`sharp_rect_closed_form`], [`fine_mask_area`], [`outer_shadow`], [`inner_shadow`],
//! [`premultiplied_linear`], [`encode_srgb8`], [`compare_rgba8`], [`assert_matches_reference`],
//! [`RRect::scaled`], [`Shadow::scaled`]. `RRect::new`, `Shadow::new`/`css`/`with_spread` chỉ lưu giá trị;
//! kiểm ở lúc dùng.

use std::cell::Cell;
use std::f64::consts::{FRAC_2_SQRT_PI, PI, SQRT_2};

use crate::geometry::Color;

#[cfg(test)]
mod tests;

/// Nhân Gaussian cắt ở `KERNEL_CUT_SIGMAS × σ` mỗi phía rồi chuẩn hoá lại (khối lượng bỏ đi < 6,4e-5 mỗi trục).
pub(crate) const KERNEL_CUT_SIGMAS: f64 = 4.0;
/// Bước lưới mịn `h <= σ / SAMPLES_PER_SIGMA` (và `h <= 1 px`).
pub(crate) const SAMPLES_PER_SIGMA: f64 = 8.0;
/// Số mẫu mịn tối đa mỗi pixel mỗi trục.
pub(crate) const MAX_SUBSAMPLES: u32 = 64;
/// σ dương nhỏ nhất mà phép số chấp nhận (`SAMPLES_PER_SIGMA / MAX_SUBSAMPLES` = 0,125 px).
pub(crate) const MIN_NUMERIC_SIGMA_PX: f64 = SAMPLES_PER_SIGMA / MAX_SUBSAMPLES as f64;
/// σ lớn nhất (px) mà tham chiếu chấp nhận (gấp đôi `MAX_EFFECT_SIGMA_DP` đề xuất ở scale 4).
pub(crate) const MAX_SIGMA_PX: f64 = 512.0;
/// Số pixel tối đa của một ảnh tham chiếu.
pub(crate) const MAX_IMAGE_PIXELS: u64 = 1 << 22;
/// Trần số mẫu mặt nạ mịn được tính, và số ô của bộ đệm trung gian, trong một lần chập (chặn thời gian
/// chạy và bộ nhớ: 2²⁴ ô `f64` = 128 MiB).
pub(crate) const MAX_GRID_SAMPLES: u64 = 1 << 24;
/// `|chỉ số mẫu mịn|` lớn nhất mà [`fine_mask_area`] chấp nhận (2⁵³): mọi số nguyên tới đó biểu diễn
/// chính xác trong `f64` và vừa `i64`, nên ép kiểu không bão hoà và hiệu hai chỉ số không tràn.
pub(crate) const MAX_SAMPLE_INDEX: f64 = 9_007_199_254_740_992.0;
/// Ngân sách công việc của một lần chập (đơn vị [`WORK`]: mẫu mặt nạ mịn cộng số tích của hai lượt), ước
/// lượng là cận trên TRƯỚC khi cấp bộ đệm và chập ([`plan_convolution`]); vượt ⇒ `TooLarge`. 2²⁶: bản
/// debug của test làm ~5,6e7 đơn vị/s trên home1, nên lần chập sát ngân sách mất ~1,2 s và ca nửa ngân sách
/// ~0,6 s (số đo: `changes/CPU-REF-SHADOW.md`); lần chập 1,7e10 tích của review bị từ chối trong vài µs.
pub(crate) const MAX_CONVOLUTION_WORK: u64 = 1 << 26;
/// Dung sai mặc định khi so ảnh GPU với tham chiếu, đơn vị 1/255 mỗi kênh.
pub(crate) const DEFAULT_GPU_TOLERANCE: u8 = 3;
/// Sai khác làm tròn mà [`encode_srgb8`] chấp nhận ở pixel của ảnh tham chiếu: độ phủ là tổng các tích
/// `f64` nên có thể vượt 1 hoặc dưới 0 vài ulp (`1 − B` với `B = 1 + 2⁻⁵²`). Lớn hơn mức đó là lỗi của ảnh.
pub(crate) const PIXEL_ROUNDING_TOLERANCE: f64 = 1e-12;

/// Lỗi của tham chiếu: dữ liệu vào sai, không kẹp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RefError {
    /// σ không hữu hạn, âm, nằm trong `(0, MIN_NUMERIC_SIGMA_PX)` (chỉ phép số) hoặc lớn hơn `MAX_SIGMA_PX`.
    InvalidSigma,
    /// Toạ độ, bán kính, offset hoặc spread không hữu hạn; bán kính âm; rect có bán kính khi cần rect sắc.
    InvalidGeometry,
    /// Kênh màu không hữu hạn hoặc ngoài `[0, 1]`.
    InvalidColor,
    /// Hệ số scale không hữu hạn hoặc `<= 0`.
    InvalidScale,
    /// Ảnh vượt `MAX_IMAGE_PIXELS`, lưới mịn vượt `MAX_GRID_SAMPLES`, hoặc công việc chập ước lượng vượt
    /// `MAX_CONVOLUTION_WORK`.
    TooLarge,
    /// Đầu vào hợp lệ nhưng ngoài miền mà tham chiếu cam kết tính đúng: rect BO GÓC hẹp hơn bước lưới
    /// mịn `h` trong phép số (σ > 0); toạ độ quá xa gốc để chỉ số mẫu mịn của [`fine_mask_area`] nằm trong
    /// `±MAX_SAMPLE_INDEX`.
    OutOfDomain,
    /// Hai ảnh khác kích thước, độ dài bộ đệm không bằng `rộng × cao × 4`, hoặc số pixel của `RefImage`
    /// không bằng `rộng × cao`.
    SizeMismatch,
    /// Pixel của ảnh tham chiếu không hữu hạn, ngoài `[0, 1]`, hoặc có kênh màu lớn hơn alpha (sai
    /// premultiplied), quá `PIXEL_ROUNDING_TOLERANCE`.
    InvalidImage,
}

/// Đột biến cài sẵn để chứng minh test bắt được lỗi (chỉ đổi trong luồng test đặt nó).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mutation {
    /// Không đột biến.
    None,
    /// Nhân không chia cho tổng (không chuẩn hoá).
    KernelNotNormalized,
    /// Cắt nhân ở 1σ thay vì 4σ.
    KernelCutOneSigma,
    /// Lời giải đóng chia cho σ thay vì σ√2.
    ClosedFormNoSqrt2,
    /// Đảo dấu `spread` khi dựng hình bóng/lỗ.
    SpreadSignFlipped,
    /// `Shadow::css` lấy σ = blur thay vì blur / 2.
    CssSigmaIsBlur,
    /// Bóng trong dùng `B_lỗ` thay vì `1 − B_lỗ`.
    InsetNotInverted,
    /// Lưới mịn bỏ, chập thẳng mặt nạ pixel (dải khử răng cưa 1 px).
    OnePixelAaBand,
    /// Đảo dấu `offset`.
    OffsetSignFlipped,
    /// Bóng ngoài không bị cắt trong vùng của hình.
    OuterNotClipped,
    /// `scaled` chỉ kiểm đầu vào, không kiểm kết quả sau khi nhân.
    ScaledResultUnchecked,
    /// `encode_srgb8` không kiểm pixel của ảnh tham chiếu (NaN thành pixel đen hợp lệ).
    ImagePixelsUnchecked,
    /// `fine_mask_area` ép chỉ số `f64` sang `i64` (bão hoà) trước khi kiểm miền và trần.
    FineAreaCastBeforeCheck,
    /// Ảnh có một chiều bằng 0 không trả trường rỗng ngay mà vẫn đi qua chiều còn lại.
    EmptyImageNotShortCircuited,
    /// Phép chập bỏ qua ngân sách công việc.
    WorkBudgetIgnored,
    /// Rect sắc dùng dải SDF 1 mẫu (lấy mẫu điểm) thay vì độ phủ ô chính xác: sai khi rect hẹp hơn `h`.
    SharpRectSdfBand,
}

thread_local! {
    /// Đột biến đang bật trong luồng này (mặc định `Mutation::None`).
    pub(crate) static MUTATION: Cell<Mutation> = const { Cell::new(Mutation::None) };
    /// Công việc đã làm trong luồng này: số giá trị trung gian đã tính (hàng và pixel của mặt nạ pixel,
    /// hệ số trục và tích của lời giải đóng, mẫu của diện tích mịn, mẫu mặt nạ và tích của phép chập).
    /// Test đọc nó để chứng minh đường tắt (ảnh rỗng, lỗi trần trả về trước khi tính) và để kiểm ước
    /// lượng công việc của phép chập là cận trên.
    pub(crate) static WORK: Cell<u64> = const { Cell::new(0) };
}

fn mutated(m: Mutation) -> bool {
    MUTATION.with(Cell::get) == m
}

/// Cộng `n` đơn vị vào [`WORK`].
fn charge(n: u64) {
    WORK.with(|w| w.set(w.get().saturating_add(n)));
}

// ---------------------------------------------------------------------------------------------------------
// erf
// ---------------------------------------------------------------------------------------------------------

/// Hàm lỗi `erf`, tự viết (std ổn định chưa có). `|x| < 2,5`: chuỗi Taylor
/// `2/√π Σ (−1)ⁿ x²ⁿ⁺¹ / (n! (2n + 1))`; `2,5 <= |x| < 6`: `1 − erfc` với `erfc` tính bằng liên phân số
/// `e^{−x²}/√π · 1/(x + ½/(x + 1/(x + 3/2/(x + …))))` (60 tầng, tính ngược); `|x| >= 6`: `±1`
/// (`erfc(6) ≈ 2,2e-17`, dưới nửa ulp của 1). Sai số so với giá trị chuẩn: test `erf_matches_reference_values`.
pub(crate) fn erf(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    let a = x.abs();
    if a < 2.5 {
        let mut sum = 0.0;
        let mut power = x; // (−1)ⁿ x²ⁿ⁺¹ / n!
        let mut n = 0u32;
        loop {
            let term = power / f64::from(2 * n + 1);
            sum += term;
            n += 1;
            power *= -x * x / f64::from(n);
            if term.abs() <= 1e-17 * sum.abs() || n > 200 {
                break;
            }
        }
        return FRAC_2_SQRT_PI * sum;
    }
    if a >= 6.0 {
        return 1.0f64.copysign(x);
    }
    let mut f = a;
    for k in (1..=60u32).rev() {
        f = a + f64::from(k) * 0.5 / f;
    }
    let erfc = (-a * a).exp() / PI.sqrt() / f;
    (1.0 - erfc).copysign(x)
}

// ---------------------------------------------------------------------------------------------------------
// Hình
// ---------------------------------------------------------------------------------------------------------

/// Rect bo góc `[x0, x1] × [y0, y1]`, bán kính góc `radius` (px). Không kiểm khi dựng.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RRect {
    /// Cạnh trái.
    pub(crate) x0: f64,
    /// Cạnh trên.
    pub(crate) y0: f64,
    /// Cạnh phải.
    pub(crate) x1: f64,
    /// Cạnh dưới.
    pub(crate) y1: f64,
    /// Bán kính góc (kẹp vào nửa cạnh ngắn lúc dùng).
    pub(crate) radius: f64,
}

impl RRect {
    /// Rect bo góc.
    pub(crate) const fn new(x0: f64, y0: f64, x1: f64, y1: f64, radius: f64) -> Self {
        Self {
            x0,
            y0,
            x1,
            y1,
            radius,
        }
    }

    /// Rect sắc (bán kính 0).
    pub(crate) const fn sharp(x0: f64, y0: f64, x1: f64, y1: f64) -> Self {
        Self::new(x0, y0, x1, y1, 0.0)
    }

    fn validate(&self) -> Result<(), RefError> {
        let finite = [self.x0, self.y0, self.x1, self.y1, self.radius]
            .iter()
            .all(|v| v.is_finite());
        if finite && self.radius >= 0.0 {
            Ok(())
        } else {
            Err(RefError::InvalidGeometry)
        }
    }

    /// Rộng hoặc cao `<= 0`.
    pub(crate) fn is_empty(&self) -> bool {
        self.x1 - self.x0 <= 0.0 || self.y1 - self.y0 <= 0.0
    }

    /// Bán kính đã kẹp vào `[0, min(rộng, cao) / 2]`; 0 nếu rỗng.
    pub(crate) fn effective_radius(&self) -> f64 {
        if self.is_empty() {
            return 0.0;
        }
        let half_short = 0.5 * (self.x1 - self.x0).min(self.y1 - self.y0);
        self.radius.max(0.0).min(half_short)
    }

    /// Khoảng cách có dấu từ `(px, py)` tới mép, dương bên trong; `-∞` nếu rỗng.
    pub(crate) fn inside_distance(&self, px: f64, py: f64) -> f64 {
        if self.is_empty() {
            return f64::NEG_INFINITY;
        }
        let r = self.effective_radius();
        let qx = (px - 0.5 * (self.x0 + self.x1)).abs() - (0.5 * (self.x1 - self.x0) - r);
        let qy = (py - 0.5 * (self.y0 + self.y1)).abs() - (0.5 * (self.y1 - self.y0) - r);
        let ox = qx.max(0.0);
        let oy = qy.max(0.0);
        let outside = (ox * ox + oy * oy).sqrt();
        let inside = qx.max(qy).min(0.0);
        r - outside - inside
    }

    /// Mọi độ dài nhân `scale` (dp → px). `scale` phải hữu hạn và `> 0`; kết quả cũng được kiểm (tràn
    /// thành `±∞` ⇒ `InvalidGeometry`).
    pub(crate) fn scaled(&self, scale: f64) -> Result<Self, RefError> {
        check_scale(scale)?;
        self.validate()?;
        let out = Self::new(
            self.x0 * scale,
            self.y0 * scale,
            self.x1 * scale,
            self.y1 * scale,
            self.radius * scale,
        );
        if !mutated(Mutation::ScaledResultUnchecked) {
            out.validate()?;
        }
        Ok(out)
    }
}

fn check_scale(scale: f64) -> Result<(), RefError> {
    if scale.is_finite() && scale > 0.0 {
        Ok(())
    } else {
        Err(RefError::InvalidScale)
    }
}

/// Tham số một bóng (px): vectơ dịch, σ, spread, màu (sRGB alpha thẳng). Không kiểm khi dựng.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Shadow {
    /// Dịch theo x.
    pub(crate) dx: f64,
    /// Dịch theo y.
    pub(crate) dy: f64,
    /// Độ lệch chuẩn Gaussian.
    pub(crate) sigma: f64,
    /// Nới (dương) hoặc co (âm) mỗi cạnh.
    pub(crate) spread: f64,
    /// Màu.
    pub(crate) color: Color,
}

impl Shadow {
    /// Bóng spread 0.
    pub(crate) const fn new(dx: f64, dy: f64, sigma: f64, color: Color) -> Self {
        Self {
            dx,
            dy,
            sigma,
            spread: 0.0,
            color,
        }
    }

    /// Tham số như CSS `box-shadow`: `blur` là "blur radius", σ = blur / 2.
    pub(crate) fn css(dx: f64, dy: f64, blur: f64, spread: f64, color: Color) -> Self {
        let sigma = if mutated(Mutation::CssSigmaIsBlur) {
            blur
        } else {
            blur / 2.0
        };
        Self {
            dx,
            dy,
            sigma,
            spread,
            color,
        }
    }

    /// Đặt spread.
    pub(crate) const fn with_spread(mut self, spread: f64) -> Self {
        self.spread = spread;
        self
    }

    fn validate_geometry(&self) -> Result<(), RefError> {
        if self.dx.is_finite() && self.dy.is_finite() && self.spread.is_finite() {
            Ok(())
        } else {
            Err(RefError::InvalidGeometry)
        }
    }

    /// Offset, σ, spread nhân `scale` (dp → px); màu giữ nguyên. Kiểm cả đầu vào lẫn kết quả: offset,
    /// spread tràn thành `±∞` ⇒ `InvalidGeometry`; σ sau quy đổi vượt `MAX_SIGMA_PX` ⇒ `InvalidSigma`.
    pub(crate) fn scaled(&self, scale: f64) -> Result<Self, RefError> {
        check_scale(scale)?;
        self.validate_geometry()?;
        check_sigma_value(self.sigma)?;
        let out = Self {
            dx: self.dx * scale,
            dy: self.dy * scale,
            sigma: self.sigma * scale,
            spread: self.spread * scale,
            color: self.color,
        };
        if !mutated(Mutation::ScaledResultUnchecked) {
            out.validate_geometry()?;
            check_sigma_value(out.sigma)?;
        }
        Ok(out)
    }

    fn offset(&self) -> (f64, f64) {
        if mutated(Mutation::OffsetSignFlipped) {
            (-self.dx, -self.dy)
        } else {
            (self.dx, self.dy)
        }
    }

    fn signed_spread(&self) -> f64 {
        if mutated(Mutation::SpreadSignFlipped) {
            -self.spread
        } else {
            self.spread
        }
    }
}

/// Hình bóng ngoài: `shape` dịch offset, nới spread, bán kính `max(0, r + spread)` (`r` đã kẹp).
pub(crate) fn outer_shadow_shape(shape: &RRect, shadow: &Shadow) -> RRect {
    let (dx, dy) = shadow.offset();
    let s = shadow.signed_spread();
    RRect::new(
        shape.x0 - s + dx,
        shape.y0 - s + dy,
        shape.x1 + s + dx,
        shape.y1 + s + dy,
        (shape.effective_radius() + s).max(0.0),
    )
}

/// "Lỗ" của bóng trong: `shape` co spread, bán kính `max(0, r − spread)` (`r` đã kẹp), dịch offset.
pub(crate) fn inner_hole_shape(shape: &RRect, shadow: &Shadow) -> RRect {
    let (dx, dy) = shadow.offset();
    let s = shadow.signed_spread();
    RRect::new(
        shape.x0 + s + dx,
        shape.y0 + s + dy,
        shape.x1 - s + dx,
        shape.y1 - s + dy,
        (shape.effective_radius() - s).max(0.0),
    )
}

// ---------------------------------------------------------------------------------------------------------
// Trường độ phủ và ảnh
// ---------------------------------------------------------------------------------------------------------

/// Một giá trị (độ phủ) mỗi pixel, hàng liên tục, gốc trên-trái.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Field {
    /// Chiều rộng (pixel).
    pub(crate) width: u32,
    /// Chiều cao (pixel).
    pub(crate) height: u32,
    /// `width × height` giá trị.
    pub(crate) values: Vec<f64>,
}

impl Field {
    fn zeros(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            values: vec![0.0; width as usize * height as usize],
        }
    }

    /// Giá trị tại pixel `(x, y)`.
    pub(crate) fn at(&self, x: u32, y: u32) -> f64 {
        self.values[y as usize * self.width as usize + x as usize]
    }

    /// Tổng mọi giá trị (tích phân, mỗi pixel diện tích 1).
    pub(crate) fn sum(&self) -> f64 {
        self.values.iter().sum()
    }
}

/// Ảnh RGBA tuyến tính premultiplied `f64`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RefImage {
    /// Chiều rộng (pixel).
    pub(crate) width: u32,
    /// Chiều cao (pixel).
    pub(crate) height: u32,
    /// `width × height` pixel.
    pub(crate) rgba: Vec<[f64; 4]>,
}

impl RefImage {
    /// Pixel `(x, y)`.
    pub(crate) fn at(&self, x: u32, y: u32) -> [f64; 4] {
        self.rgba[y as usize * self.width as usize + x as usize]
    }
}

fn check_image(width: u32, height: u32) -> Result<(), RefError> {
    if u64::from(width) * u64::from(height) > MAX_IMAGE_PIXELS {
        Err(RefError::TooLarge)
    } else {
        Ok(())
    }
}

/// Ảnh không có pixel: các đường vào trả trường rỗng ngay sau khi kiểm đầu vào, không cấp phát theo
/// chiều còn lại và không lặp qua nó (chiều đó có thể là `u32::MAX`).
fn image_is_empty(width: u32, height: u32) -> bool {
    (width == 0 || height == 0) && !mutated(Mutation::EmptyImageNotShortCircuited)
}

/// σ hợp lệ cho lời giải đóng: hữu hạn, `0 <= σ <= MAX_SIGMA_PX`.
fn check_sigma_value(sigma: f64) -> Result<(), RefError> {
    if sigma.is_finite() && (0.0..=MAX_SIGMA_PX).contains(&sigma) {
        Ok(())
    } else {
        Err(RefError::InvalidSigma)
    }
}

/// σ hợp lệ cho phép số: như lời giải đóng, thêm σ = 0 hoặc `σ >= MIN_NUMERIC_SIGMA_PX`.
fn check_numeric_sigma(sigma: f64) -> Result<(), RefError> {
    check_sigma_value(sigma)?;
    if sigma > 0.0 && sigma < MIN_NUMERIC_SIGMA_PX {
        Err(RefError::InvalidSigma)
    } else {
        Ok(())
    }
}

/// Mặt nạ pixel `M(p) = clamp(d(p) + 0,5, 0, 1)` của `shape` (σ = 0).
pub(crate) fn pixel_mask(shape: &RRect, width: u32, height: u32) -> Result<Field, RefError> {
    shape.validate()?;
    check_image(width, height)?;
    let mut field = Field::zeros(width, height);
    if shape.is_empty() || image_is_empty(width, height) {
        return Ok(field);
    }
    for y in 0..height {
        charge(u64::from(width) + 1);
        for x in 0..width {
            let d = shape.inside_distance(f64::from(x) + 0.5, f64::from(y) + 0.5);
            field.values[y as usize * width as usize + x as usize] = (d + 0.5).clamp(0.0, 1.0);
        }
    }
    Ok(field)
}

/// Số mẫu mịn mỗi pixel mỗi trục cho σ > 0 hợp lệ.
fn subsamples(sigma: f64) -> u32 {
    if mutated(Mutation::OnePixelAaBand) {
        return 1;
    }
    ((SAMPLES_PER_SIGMA / sigma).ceil() as u32).clamp(1, MAX_SUBSAMPLES)
}

/// Nhân rời rạc `2k + 1` hệ số tại `k × h`, chuẩn hoá tổng = 1.
fn kernel(sigma: f64, h: f64, k: usize) -> Vec<f64> {
    let k = k as i64;
    let mut w: Vec<f64> = (-k..=k)
        .map(|i| {
            let x = i as f64 * h;
            (-x * x / (2.0 * sigma * sigma)).exp()
        })
        .collect();
    if !mutated(Mutation::KernelNotNormalized) {
        let total: f64 = w.iter().sum();
        for v in &mut w {
            *v /= total;
        }
    }
    w
}

/// Phần của ô `[p − h/2, p + h/2]` nằm trong đoạn `[a, b]`, trong `[0, 1]` (chính xác, không lấy mẫu
/// điểm: cũng đúng khi `b − a < h`). Ô nằm trọn trong đoạn ⇒ đúng 1.
fn cell_overlap(p: f64, a: f64, b: f64, h: f64) -> f64 {
    let right_of_a = ((p - a) / h + 0.5).clamp(0.0, 1.0);
    let left_of_b = ((b - p) / h + 0.5).clamp(0.0, 1.0);
    (right_of_a + left_of_b - 1.0).max(0.0)
}

/// Mẫu mặt nạ mịn bước `h` của `shape` (hình không rỗng), hàm của tâm mẫu `(x, y)`: rect sắc ⇒ diện tích
/// giao ô mẫu `[x ± h/2] × [y ± h/2]` với rect chia `h²` (tích hai trục, chính xác); rect bo góc ⇒ dải SDF
/// 1 mẫu `clamp(d / h + 0,5, 0, 1)` (đúng diện tích trên cạnh thẳng khi rect rộng và cao `>= h`).
fn fine_sampler(shape: &RRect, h: f64) -> impl Fn(f64, f64) -> f64 + '_ {
    let sharp = shape.effective_radius() == 0.0 && !mutated(Mutation::SharpRectSdfBand);
    move |x, y| {
        if sharp {
            cell_overlap(x, shape.x0, shape.x1, h) * cell_overlap(y, shape.y0, shape.y1, h)
        } else {
            (shape.inside_distance(x, y) / h + 0.5).clamp(0.0, 1.0)
        }
    }
}

/// Miền của phép số ở bước `h`: rect BO GÓC (bán kính hiệu dụng > 0) phải rộng và cao `>= h`, vì dải SDF
/// 1 mẫu của hai mép đối diện chồng lên nhau khi rect hẹp hơn (lấy mẫu điểm, sai tới nhiều lần 1/255).
/// Rect sắc dùng độ phủ ô chính xác nên không cần điều kiện này.
fn check_numeric_domain(shape: &RRect, h: f64) -> Result<(), RefError> {
    let thin = (shape.x1 - shape.x0).min(shape.y1 - shape.y0) < h;
    if !shape.is_empty() && shape.effective_radius() > 0.0 && thin {
        Err(RefError::OutOfDomain)
    } else {
        Ok(())
    }
}

/// Mặt nạ mờ σ của `shape`, tính số (mô hình ở đầu tệp). σ = 0 ⇒ [`pixel_mask`]. Rect bo góc hẹp hơn bước
/// lưới mịn ⇒ `OutOfDomain`.
pub(crate) fn shadow_mask_numeric(
    shape: &RRect,
    sigma: f64,
    width: u32,
    height: u32,
) -> Result<Field, RefError> {
    shape.validate()?;
    check_numeric_sigma(sigma)?;
    check_image(width, height)?;
    if sigma > 0.0 {
        check_numeric_domain(shape, 1.0 / f64::from(subsamples(sigma)))?;
    }
    if image_is_empty(width, height) {
        return Ok(Field::zeros(width, height));
    }
    if sigma == 0.0 {
        return pixel_mask(shape, width, height);
    }
    convolve(shape, sigma, width, height, subsamples(sigma))
}

/// Kế hoạch một lần chập: lưới mịn, đoạn chỉ số mẫu mịn có thể khác 0, công việc ước lượng.
struct ConvolutionPlan {
    /// Bước lưới mịn `h = 1 / s`.
    h: f64,
    /// Số mẫu mịn mỗi pixel mỗi trục.
    s: usize,
    /// Số tap mỗi phía của nhân (nhân có `2k + 1` hệ số).
    k: usize,
    /// Số mẫu mịn của một hàng: phủ mọi tap của mọi tâm pixel.
    cols: usize,
    /// Số hàng mịn.
    rows: usize,
    /// Đoạn cột mịn `[đầu, cuối]` có thể khác 0.
    c: (usize, usize),
    /// Đoạn hàng mịn `[đầu, cuối]` có thể khác 0.
    r: (usize, usize),
    /// Cận trên của công việc (đơn vị [`WORK`]): mẫu mặt nạ + tích của lượt 1 + tích của lượt 2.
    work: u64,
}

/// Lập kế hoạch chập trên lưới mịn `h = 1 / s`, KHÔNG tính gì. `None` khi kết quả chắc chắn bằng 0 (ảnh
/// rỗng, hình rỗng, hình ngoài lưới). Số mẫu mặt nạ hoặc ô bộ đệm vượt `MAX_GRID_SAMPLES` ⇒ `TooLarge`.
///
/// Công việc ước lượng: lượt 1 tính `nc × nr` mẫu (đoạn cột × đoạn hàng có thể khác 0), rồi với mỗi hàng
/// trong `nr` và mỗi cột pixel cộng một cửa sổ dài tối đa `min(2k + 1, nc)` (cửa sổ nhân giao đoạn khác 0);
/// lượt 2, mỗi pixel cộng một cửa sổ dài tối đa `min(2k + 1, nr)`. Tổng
/// `nc·nr + nr·W·min(2k + 1, nc) + H·W·min(2k + 1, nr)` là cận trên của số tích thật.
fn plan_convolution(
    shape: &RRect,
    sigma: f64,
    width: u32,
    height: u32,
    s: u32,
) -> Result<Option<ConvolutionPlan>, RefError> {
    if width == 0 || height == 0 || shape.is_empty() {
        return Ok(None);
    }
    let h = 1.0 / f64::from(s);
    let cut = if mutated(Mutation::KernelCutOneSigma) {
        1.0
    } else {
        KERNEL_CUT_SIGMAS
    };
    let k = (cut * sigma / h).ceil() as usize;
    let s = s as usize;
    let (w, ht) = (width as usize, height as usize);
    let cols = (w - 1) * s + 2 * k + 1;
    let rows = (ht - 1) * s + 2 * k + 1;
    // Chỉ số mẫu mịn có thể khác 0: mẫu khác 0 khi d > −h/2, nên nằm trong (a − h/2, b + h/2); lấy rộng
    // hơn một mẫu, mẫu thừa cho đúng 0. Kẹp bằng `f64` trước khi ép kiểu.
    let index_range = |a: f64, b: f64, n: usize| -> Option<(usize, usize)> {
        let lo = ((a - h - 0.5) / h + k as f64).floor().max(0.0);
        let hi = ((b + h - 0.5) / h + k as f64).ceil().min((n - 1) as f64);
        (lo <= hi).then_some((lo as usize, hi as usize))
    };
    let (Some(c), Some(r)) = (
        index_range(shape.x0, shape.x1, cols),
        index_range(shape.y0, shape.y1, rows),
    ) else {
        return Ok(None);
    };
    let (nc, nr) = ((c.1 - c.0 + 1) as u64, (r.1 - r.0 + 1) as u64);
    let mask_samples = nc.saturating_mul(nr);
    if mask_samples > MAX_GRID_SAMPLES || (rows as u64).saturating_mul(w as u64) > MAX_GRID_SAMPLES
    {
        return Err(RefError::TooLarge);
    }
    let taps = (2 * k + 1) as u64;
    let (w64, ht64) = (w as u64, ht as u64);
    let work = mask_samples
        .saturating_add(nr.saturating_mul(w64).saturating_mul(taps.min(nc)))
        .saturating_add(ht64.saturating_mul(w64).saturating_mul(taps.min(nr)));
    Ok(Some(ConvolutionPlan {
        h,
        s,
        k,
        cols,
        rows,
        c,
        r,
        work,
    }))
}

/// Chập hai trục trên lưới mịn `h = 1 / s` với ngân sách [`MAX_CONVOLUTION_WORK`].
fn convolve(shape: &RRect, sigma: f64, width: u32, height: u32, s: u32) -> Result<Field, RefError> {
    convolve_with_budget(shape, sigma, width, height, s, MAX_CONVOLUTION_WORK)
}

/// Chập hai trục trên lưới mịn `h = 1 / s`. Mẫu mịn `m` ở `x = 0,5 + m·h`; pixel `i` có tâm ở `m = i·s`.
/// Công việc ước lượng ([`plan_convolution`]) vượt `budget` ⇒ `TooLarge` trước khi cấp bộ đệm hay tính.
fn convolve_with_budget(
    shape: &RRect,
    sigma: f64,
    width: u32,
    height: u32,
    s: u32,
    budget: u64,
) -> Result<Field, RefError> {
    let mut field = Field::zeros(width, height);
    let Some(plan) = plan_convolution(shape, sigma, width, height, s)? else {
        return Ok(field);
    };
    if plan.work > budget && !mutated(Mutation::WorkBudgetIgnored) {
        return Err(RefError::TooLarge);
    }
    let ConvolutionPlan {
        h,
        s,
        k,
        cols,
        rows,
        c: (c_lo, c_hi),
        r: (r_lo, r_hi),
        ..
    } = plan;
    let (w, ht) = (width as usize, height as usize);
    let fine = |index: usize| 0.5 + (index as f64 - k as f64) * h;
    let sample = fine_sampler(shape, h);
    let weights = kernel(sigma, h, k);
    let mut work = 0u64;

    // Lượt 1: mỗi hàng mịn, chập theo x tại tâm các cột pixel. Bỏ qua phần mặt nạ bằng 0 (cộng số 0
    // không đổi kết quả).
    let mut horizontal = vec![0.0; rows * w];
    let mut row = vec![0.0; cols];
    let mut nonzero_rows: Option<(usize, usize)> = None;
    for r in r_lo..=r_hi {
        let y = fine(r);
        let mut span: Option<(usize, usize)> = None;
        for (c, value) in row.iter_mut().enumerate().take(c_hi + 1).skip(c_lo) {
            *value = sample(fine(c), y);
            if *value > 0.0 {
                span = Some(span.map_or((c, c), |(lo, _)| (lo, c)));
            }
        }
        work += (c_hi - c_lo + 1) as u64;
        let Some((lo, hi)) = span else { continue };
        nonzero_rows = Some(nonzero_rows.map_or((r, r), |(first, _)| (first, r)));
        for (i, out) in horizontal[r * w..(r + 1) * w].iter_mut().enumerate() {
            let a = i * s; // chỉ số mẫu mịn của tap −k
            let (from, to) = (a.max(lo), (a + 2 * k).min(hi));
            if from <= to {
                let mut acc = 0.0;
                for (m, wt) in row[from..=to].iter().zip(&weights[from - a..=to - a]) {
                    acc += m * wt;
                }
                *out = acc;
                work += (to - from + 1) as u64;
            }
        }
    }

    // Lượt 2: chập theo y tại tâm các hàng pixel; cộng từng hàng mịn theo thứ tự tăng (mỗi pixel vẫn
    // cộng các tap theo thứ tự tăng, như một tích vô hướng).
    if let Some((first, last)) = nonzero_rows {
        for j in 0..ht {
            let a = j * s;
            let (from, to) = (a.max(first), (a + 2 * k).min(last));
            if from > to {
                continue;
            }
            let out = &mut field.values[j * w..(j + 1) * w];
            for t in from..=to {
                let wt = weights[t - a];
                for (o, v) in out.iter_mut().zip(&horizontal[t * w..(t + 1) * w]) {
                    *o += v * wt;
                }
            }
            work += (w * (to - from + 1)) as u64;
        }
    }
    charge(work);
    Ok(field)
}

/// Diện tích của mặt nạ mịn mà [`shadow_mask_numeric`] chập với σ này (`Σ mẫu × h²`, trên lưới phủ trọn
/// hình); σ = 0 ⇒ tổng mặt nạ pixel trên lưới 1 px. Dùng cho bất biến bảo toàn khối lượng. Lưới quá
/// `MAX_GRID_SAMPLES` mẫu ⇒ `TooLarge`; chỉ số mẫu ngoài `±MAX_SAMPLE_INDEX` ⇒ `OutOfDomain`; cả hai kiểm
/// bằng `f64` trước khi ép kiểu và trước vòng lặp. Rect bo góc hẹp hơn bước lưới mịn (σ > 0) ⇒
/// `OutOfDomain`, như [`shadow_mask_numeric`].
pub(crate) fn fine_mask_area(shape: &RRect, sigma: f64) -> Result<f64, RefError> {
    shape.validate()?;
    check_numeric_sigma(sigma)?;
    if shape.is_empty() {
        return Ok(0.0);
    }
    let s = if sigma == 0.0 { 1 } else { subsamples(sigma) };
    let h = 1.0 / f64::from(s);
    if sigma > 0.0 {
        check_numeric_domain(shape, h)?;
    }
    // Mẫu m ở 0,5 + m·h, phủ [x0 − 1, x1 + 1]. Chỉ số tính bằng `f64` (hữu hạn vì hình hữu hạn).
    let range = |a: f64, b: f64| (((a - 1.5) / h).floor(), ((b + 0.5) / h).ceil());
    let (x_lo, x_hi) = range(shape.x0, shape.x1);
    let (y_lo, y_hi) = range(shape.y0, shape.y1);
    let [mx0, mx1, my0, my1] = if mutated(Mutation::FineAreaCastBeforeCheck) {
        let [mx0, mx1, my0, my1] = [x_lo, x_hi, y_lo, y_hi].map(|v| v as i64);
        let count = ((mx1 - mx0 + 1) as u64).saturating_mul((my1 - my0 + 1) as u64);
        if count > MAX_GRID_SAMPLES {
            return Err(RefError::TooLarge);
        }
        [mx0, mx1, my0, my1]
    } else {
        if (x_hi - x_lo + 1.0) * (y_hi - y_lo + 1.0) > MAX_GRID_SAMPLES as f64 {
            return Err(RefError::TooLarge);
        }
        let bounds = [x_lo, x_hi, y_lo, y_hi];
        if bounds.iter().any(|v| v.abs() > MAX_SAMPLE_INDEX) {
            return Err(RefError::OutOfDomain);
        }
        // Đã kiểm: |chỉ số| <= 2⁵³, nên ép kiểu chính xác và `mx1 − mx0 + 1` không tràn.
        bounds.map(|v| v as i64)
    };
    charge(((mx1 - mx0 + 1) as u64).saturating_mul((my1 - my0 + 1) as u64));
    // σ = 0: mặt nạ pixel `M` (h = 1); σ > 0: đúng mẫu mịn mà phép chập dùng.
    let fine = fine_sampler(shape, h);
    let sample = |x: f64, y: f64| {
        if sigma == 0.0 {
            (shape.inside_distance(x, y) + 0.5).clamp(0.0, 1.0)
        } else {
            fine(x, y)
        }
    };
    let mut total = 0.0;
    for my in my0..=my1 {
        let y = 0.5 + my as f64 * h;
        for mx in mx0..=mx1 {
            total += sample(0.5 + mx as f64 * h, y);
        }
    }
    Ok(total * h * h)
}

/// Một trục của lời giải đóng: `½[erf((p − a)/(σ√2)) − erf((p − b)/(σ√2))]`, σ > 0.
fn axis_closed_form(p: f64, a: f64, b: f64, sigma: f64) -> f64 {
    let scale = if mutated(Mutation::ClosedFormNoSqrt2) {
        sigma
    } else {
        sigma * SQRT_2
    };
    0.5 * (erf((p - a) / scale) - erf((p - b) / scale))
}

/// Lời giải đóng (erf) của mặt nạ mờ cho rect SẮC; bán kính khác 0 ⇒ `InvalidGeometry`. σ = 0 ⇒
/// [`pixel_mask`]. Mọi σ trong `(0, MAX_SIGMA_PX]` hợp lệ.
pub(crate) fn sharp_rect_closed_form(
    rect: &RRect,
    sigma: f64,
    width: u32,
    height: u32,
) -> Result<Field, RefError> {
    rect.validate()?;
    if rect.radius != 0.0 {
        return Err(RefError::InvalidGeometry);
    }
    check_sigma_value(sigma)?;
    check_image(width, height)?;
    if image_is_empty(width, height) {
        return Ok(Field::zeros(width, height));
    }
    if sigma == 0.0 {
        return pixel_mask(rect, width, height);
    }
    let mut field = Field::zeros(width, height);
    if rect.is_empty() {
        return Ok(field);
    }
    charge(u64::from(width) + u64::from(height) + u64::from(width) * u64::from(height));
    let ax: Vec<f64> = (0..width)
        .map(|i| axis_closed_form(f64::from(i) + 0.5, rect.x0, rect.x1, sigma))
        .collect();
    let ay: Vec<f64> = (0..height)
        .map(|j| axis_closed_form(f64::from(j) + 0.5, rect.y0, rect.y1, sigma))
        .collect();
    for (j, vy) in ay.iter().enumerate() {
        for (i, vx) in ax.iter().enumerate() {
            field.values[j * width as usize + i] = vx * vy;
        }
    }
    Ok(field)
}

// ---------------------------------------------------------------------------------------------------------
// Màu và bóng
// ---------------------------------------------------------------------------------------------------------

/// sRGB → tuyến tính (công thức từng khúc chuẩn).
pub(crate) fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Tuyến tính → sRGB (kẹp `[0, 1]` trước).
pub(crate) fn linear_to_srgb(l: f64) -> f64 {
    let l = l.clamp(0.0, 1.0);
    if l <= 0.003_130_8 {
        l * 12.92
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    }
}

/// `Color` sRGB alpha thẳng → `[r·a, g·a, b·a, a]` tuyến tính premultiplied.
pub(crate) fn premultiplied_linear(color: Color) -> Result<[f64; 4], RefError> {
    let channels = [color.r, color.g, color.b, color.a].map(f64::from);
    if !channels
        .iter()
        .all(|c| c.is_finite() && (0.0..=1.0).contains(c))
    {
        return Err(RefError::InvalidColor);
    }
    let a = channels[3];
    Ok([
        srgb_to_linear(channels[0]) * a,
        srgb_to_linear(channels[1]) * a,
        srgb_to_linear(channels[2]) * a,
        a,
    ])
}

fn tint(color: [f64; 4], coverage: &[f64], width: u32, height: u32) -> RefImage {
    RefImage {
        width,
        height,
        rgba: coverage.iter().map(|c| color.map(|v| v * c)).collect(),
    }
}

/// Bóng ngoài của `shape` (mô hình ở đầu tệp): `màu × B_bóng × (1 − M_hình)`.
pub(crate) fn outer_shadow(
    shape: &RRect,
    shadow: &Shadow,
    width: u32,
    height: u32,
) -> Result<RefImage, RefError> {
    shape.validate()?;
    shadow.validate_geometry()?;
    let color = premultiplied_linear(shadow.color)?;
    let blurred = shadow_mask_numeric(
        &outer_shadow_shape(shape, shadow),
        shadow.sigma,
        width,
        height,
    )?;
    let mask = pixel_mask(shape, width, height)?;
    let coverage: Vec<f64> = blurred
        .values
        .iter()
        .zip(&mask.values)
        .map(|(b, m)| {
            if mutated(Mutation::OuterNotClipped) {
                *b
            } else {
                b * (1.0 - m)
            }
        })
        .collect();
    Ok(tint(color, &coverage, width, height))
}

/// Bóng trong của `shape` (mô hình ở đầu tệp): `màu × M_hình × (1 − B_lỗ)`.
pub(crate) fn inner_shadow(
    shape: &RRect,
    shadow: &Shadow,
    width: u32,
    height: u32,
) -> Result<RefImage, RefError> {
    shape.validate()?;
    shadow.validate_geometry()?;
    let color = premultiplied_linear(shadow.color)?;
    let hole = shadow_mask_numeric(
        &inner_hole_shape(shape, shadow),
        shadow.sigma,
        width,
        height,
    )?;
    let mask = pixel_mask(shape, width, height)?;
    let coverage: Vec<f64> = hole
        .values
        .iter()
        .zip(&mask.values)
        .map(|(b, m)| {
            if mutated(Mutation::InsetNotInverted) {
                m * b
            } else {
                m * (1.0 - b)
            }
        })
        .collect();
    Ok(tint(color, &coverage, width, height))
}

// ---------------------------------------------------------------------------------------------------------
// So ảnh GPU
// ---------------------------------------------------------------------------------------------------------

/// Ảnh tham chiếu hợp lệ: đúng `rộng × cao` pixel (`SizeMismatch`); mỗi kênh hữu hạn, trong `[0, 1]` và
/// `r, g, b <= a` (premultiplied), sai khác làm tròn tới `PIXEL_ROUNDING_TOLERANCE` (`InvalidImage`).
fn check_ref_image(image: &RefImage) -> Result<(), RefError> {
    let len = (image.width as usize)
        .checked_mul(image.height as usize)
        .ok_or(RefError::SizeMismatch)?;
    if image.rgba.len() != len {
        return Err(RefError::SizeMismatch);
    }
    if mutated(Mutation::ImagePixelsUnchecked) {
        return Ok(());
    }
    let t = PIXEL_ROUNDING_TOLERANCE;
    let valid = |px: &[f64; 4]| {
        px.iter()
            .all(|v| v.is_finite() && (-t..=1.0 + t).contains(v))
            && px[..3].iter().all(|v| *v <= px[3] + t)
    };
    if image.rgba.iter().all(valid) {
        Ok(())
    } else {
        Err(RefError::InvalidImage)
    }
}

/// Ảnh tham chiếu → RGBA 8 bit sRGB alpha thẳng (định dạng của `offscreen::Image`). `background`: hợp
/// `src + nền × (1 − α)` trong tuyến tính premultiplied trước khi mã hoá. Pixel alpha 0 ⇒ `[0, 0, 0, 0]`.
/// Kiểm nền và ảnh TRƯỚC khi mã hoá ([`RefError::InvalidColor`], [`RefError::SizeMismatch`],
/// [`RefError::InvalidImage`]): lỗi trong ảnh tham chiếu không được biến thành pixel 8 bit hợp lệ.
pub(crate) fn encode_srgb8(
    image: &RefImage,
    background: Option<Color>,
) -> Result<Vec<u8>, RefError> {
    let bg = background.map(premultiplied_linear).transpose()?;
    check_ref_image(image)?;
    let mut out = Vec::with_capacity(image.rgba.len() * 4);
    for &px in &image.rgba {
        let p = match bg {
            Some(b) => [0, 1, 2, 3].map(|c| px[c] + b[c] * (1.0 - px[3])),
            None => px,
        };
        let a = p[3].clamp(0.0, 1.0);
        if a <= 0.0 {
            out.extend_from_slice(&[0, 0, 0, 0]);
            continue;
        }
        for v in &p[..3] {
            out.push((linear_to_srgb(v / a) * 255.0).round() as u8);
        }
        out.push((a * 255.0).round() as u8);
    }
    Ok(out)
}

/// Một kênh lệch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ChannelDiff {
    /// Cột.
    pub(crate) x: u32,
    /// Hàng.
    pub(crate) y: u32,
    /// Kênh (0 = R, 1 = G, 2 = B, 3 = A).
    pub(crate) channel: usize,
    /// Giá trị của ảnh thật.
    pub(crate) actual: u8,
    /// Giá trị của ảnh kỳ vọng.
    pub(crate) expected: u8,
}

/// Kết quả so hai ảnh RGBA 8 bit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CompareReport {
    /// Lệch lớn nhất trên một kênh (1/255).
    pub(crate) max_diff: u8,
    /// Kênh lệch lớn nhất đầu tiên theo thứ tự quét (hàng, rồi cột, rồi kênh); `None` nếu ảnh rỗng.
    pub(crate) worst: Option<ChannelDiff>,
    /// Số pixel có ít nhất một kênh lệch quá dung sai.
    pub(crate) pixels_over: usize,
    /// Dung sai đã dùng (lệch `<=` dung sai là đạt).
    pub(crate) tolerance: u8,
}

impl CompareReport {
    /// Không pixel nào quá dung sai.
    pub(crate) fn passed(&self) -> bool {
        self.pixels_over == 0
    }
}

/// So hai bộ đệm RGBA 8 bit `width × height`, dung sai `tolerance` mỗi kênh.
pub(crate) fn compare_rgba8(
    actual: &[u8],
    expected: &[u8],
    width: u32,
    height: u32,
    tolerance: u8,
) -> Result<CompareReport, RefError> {
    let len = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or(RefError::SizeMismatch)?;
    if actual.len() != len || expected.len() != len {
        return Err(RefError::SizeMismatch);
    }
    let mut report = CompareReport {
        max_diff: 0,
        worst: None,
        pixels_over: 0,
        tolerance,
    };
    for (index, (a, e)) in actual
        .as_chunks::<4>()
        .0
        .iter()
        .zip(expected.as_chunks::<4>().0)
        .enumerate()
    {
        let mut over = false;
        for (channel, (&av, &ev)) in a.iter().zip(e).enumerate() {
            let diff = av.abs_diff(ev);
            over |= diff > tolerance;
            if report.worst.is_none() || diff > report.max_diff {
                report.max_diff = diff;
                report.worst = Some(ChannelDiff {
                    x: (index % width as usize) as u32,
                    y: (index / width as usize) as u32,
                    channel,
                    actual: av,
                    expected: ev,
                });
            }
        }
        if over {
            report.pixels_over += 1;
        }
    }
    Ok(report)
}

/// So ảnh GPU (`actual`, RGBA 8 bit sRGB alpha thẳng như `offscreen::Image::rgba`) với `reference` mã hoá
/// bằng [`encode_srgb8`]; panic với vị trí lỗi lớn nhất nếu quá `tolerance` hoặc dữ liệu sai. Trả báo cáo
/// để in.
pub(crate) fn assert_matches_reference(
    actual: &[u8],
    width: u32,
    height: u32,
    reference: &RefImage,
    background: Option<Color>,
    tolerance: u8,
) -> CompareReport {
    if (width, height) != (reference.width, reference.height) {
        panic!(
            "kích thước ảnh {width}x{height} khác tham chiếu {}x{}",
            reference.width, reference.height
        );
    }
    let expected = encode_srgb8(reference, background)
        .unwrap_or_else(|e| panic!("không mã hoá được tham chiếu: {e:?}"));
    let report = compare_rgba8(actual, &expected, width, height, tolerance)
        .unwrap_or_else(|e| panic!("không so được ảnh: {e:?}"));
    if !report.passed() {
        let w = report
            .worst
            .expect("có pixel quá dung sai thì có kênh lệch");
        panic!(
            "lệch {}/255 > dung sai {}/255 tại ({}, {}) kênh {}: thật {}, kỳ vọng {}; {} pixel quá dung sai",
            report.max_diff,
            report.tolerance,
            w.x,
            w.y,
            w.channel,
            w.actual,
            w.expected,
            report.pixels_over
        );
    }
    report
}
