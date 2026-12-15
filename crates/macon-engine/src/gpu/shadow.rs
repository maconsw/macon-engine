//! Bóng giải tích của hình chữ nhật (WP-SHADOW; ADR 0019 QĐ-2, QĐ-12, mục 4.2): quy bóng về pixel vật lý
//! của lớp, điều kiện bỏ, biên (`effect_chain_bounds`) và mã hoá instance cho `shadow.wgsl`.
//!
//! # Ngữ nghĩa (pixel vật lý)
//! Hình `S` = `rect × scale`, bán kính `r` = bán kính đã kẹp × scale. Bóng đã kẹp (`BoxShadow::effective`):
//! `d` = offset × scale, `σ` = sigma × scale, `s` = spread × scale, màu đổi sang tuyến tính premultiplied.
//! - Bóng ngoài: hình bóng `T` = `S` dịch `d`, nới `s` mỗi cạnh, bán kính `max(0, r + s)`; giá trị
//!   `màu · B_T(p) · (1 − M_S(p))`.
//! - Bóng trong: lỗ `H` = `S` co `s` mỗi cạnh, bán kính `max(0, r − s)`, dịch `d`; giá trị
//!   `màu · K(p) · (1 − B_H(p))`, `K` là độ phủ bên trong viền (`inner_cover` của `rect.wgsl`; không viền thì
//!   là độ phủ `M_S` của hình). Lỗ rỗng ⇒ `B_H = 0`.
//! - Hình học tính bằng `f64`, phân loại (phủ kín, không thấy, cắt) rồi mới mã hoá `f32` (bảng ngữ nghĩa ở
//!   [`plan_shadow`]).
//! - `M_S(p) = clamp(0,5 − sdf_S(p), 0, 1)` (cùng công thức `outer_cover` của `rect.wgsl`); `B` là Gaussian σ
//!   của mặt nạ liên tục khi `σ >= SIGMA_IDENTITY_PX`, ngược lại là mặt nạ khử răng cưa `clamp(0,5 − sdf)`
//!   (bóng sắc, mã hoá `σ = 0`).
//!
//! # Thuật toán của `B` (shader, cùng phép với mô hình CPU `shadow::model`)
//! Toạ độ cục bộ `(x, y)` so với tâm hình, nửa cạnh `a`, `b`, bán kính `ρ`. Gaussian tách được nên
//! `B = ∫ φ_σ(y − t) · [Φ((x + w(t))/σ) − Φ((x − w(t))/σ)] dt` với `w(t)` là nửa bề rộng hàng của hình.
//! Dải thẳng `|t| <= b − ρ` có lời giải đóng (rect sắc: toàn bộ `B`). Hai dải góc (`t ∈ [b − ρ, b]` và đối
//! xứng) tham số hoá cung bằng nửa góc `t(u) = b − ρ + ρ·2u/(1 + u²)`, `w(u) = a − ρ + ρ·(1 − u²)/(1 + u²)`,
//! `u ∈ [0, 1]` (không lượng giác). Mỗi số hạng biên (`Φ((x ± w)/σ)`) xét riêng trong cửa sổ `±4σ` theo `t`
//! và theo `w`: ngoài cửa sổ `w` số hạng bão hoà (0 hoặc 1) nên khối lượng Gaussian của đoạn đó cộng chính
//! xác; trong cửa sổ, chia `SEGMENTS` đoạn đều theo `u`, mỗi đoạn có trọng số chính xác
//! `Φ((t(u₁) − y)/σ) − Φ((t(u₀) − y)/σ)` và giá trị hàng tại điểm giữa. Phần dải góc ngoài cửa sổ `t` bị bỏ
//! (khối lượng `<= Φ(−4)` mỗi phía). `Φ` dùng `erf` hữu tỉ Abramowitz–Stegun 7.1.28 (sai số `<= 3·10⁻⁷`),
//! chỉ `+ − × ÷ sqrt`: không `exp`, `sin`, `cos` (WGSL chỉ hứa `sin`/`cos` sai số `2⁻¹¹`).
//!
//! # Sai số đã đo
//! `SEGMENTS` chọn bằng đo (test `segment_count_is_the_smallest_that_meets_the_budget`): mô hình `f64` lệch
//! tham chiếu CPU (`graphics::shadow_ref`) dưới 4/255 trên lưới `ρ/σ ∈ [0, 512]`, `σ ∈ [0,25; 256]` px
//! quanh góc; golden GPU trong `offscreen/shadow_tests.rs`.

use crate::damage::{PixelBox, RECT_AA_PX, union_opt};
use crate::display_list::RectPrimitive;
use crate::graphics::effect::{BoxShadow, SIGMA_IDENTITY_PX};

use super::clip::PixelRect;
use super::instance::linear_rgba;

#[cfg(test)]
pub(crate) mod model;
#[cfg(test)]
mod tests;

/// Số đoạn cầu phương mỗi số hạng biên của dải góc: bằng `SHADOW_SEGMENTS` của `shadow.wgsl` (test giữ hai
/// số bằng nhau), chọn bằng đo. Chỉ mô hình CPU dùng.
#[cfg(test)]
pub(super) const SEGMENTS: u32 = 8;
/// Cửa sổ (số σ mỗi phía) của dải góc, theo `t` và theo `w` (`SHADOW_WINDOW` của `shadow.wgsl`).
#[cfg(test)]
pub(super) const WINDOW_SIGMAS: f32 = 4.0;
/// Số `f32` của một instance bóng (6 × `vec4<f32>`).
pub(super) const SHADOW_FLOATS: usize = 24;
/// Byte của một instance bóng.
pub(super) const BYTES_PER_SHADOW: usize = SHADOW_FLOATS * 4;
/// Tầm của bóng ngoài quanh hình bóng: `⌈3σ⌉` (ADR 0019 QĐ-12; `Φ(−3)` ≈ 0,34/255).
const REACH_SIGMAS: f32 = 3.0;
/// Cận của toạ độ pixel: mọi tâm pixel của mọi đích có `|x|, |y| <= 2^16` (cạnh texture `<= 2^16`; cùng cận với
/// `paint::PIXEL_BOUND`). Vùng `D = [−2^16, 2^16]²` là "mọi chỗ có thể vẽ" của [`plan_shadow`].
const PIXEL_BOUND_PX: f64 = 65_536.0;
/// Lề `m = 8σ + 2` px quanh vùng cần đúng: mặt nạ (Gaussian hay mặt nạ sắc `clamp(0,5 − sdf)`) tại điểm cách mép
/// hình bóng/lỗ `>= m` đã bão hoà (`Φ(−8)` ≈ 6·10⁻¹⁶; `Φ` của shader bão hoà từ `|z| = 5`).
const MARGIN_SIGMAS: f64 = 8.0;
/// Phần hằng (px) của lề `m`.
const MARGIN_PX: f64 = 2.0;
/// Khoảng tối thiểu (px) từ vùng cần đúng tới mép cắt của hình bóng/lỗ (và tới mép hình bóng/lỗ phủ kín).
const FAR_MIN_PX: f64 = 64.0;
/// Khoảng tối đa (px) từ vùng cần đúng tới mép cắt: 2²⁰. Cắt đúng chính xác khi bán kính `<= FAR_MAX_PX / 2`
/// (xem [`plan_shadow`]); toạ độ đã mã hoá `<= 2^16 + m + 2^20` nên `f32` của shader còn bước `<= 0,125` px.
const FAR_MAX_PX: f64 = 1_048_576.0;

/// Loại bóng.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ShadowKind {
    /// Bóng ngoài (CSS `box-shadow`).
    Outer,
    /// Bóng trong (CSS `inset`).
    Inner,
}

/// Một bóng đã quy về pixel vật lý, đã kẹp và đã qua ba điều kiện bỏ (ADR 0019 4.2): sẽ được vẽ nếu quad
/// của nó còn giao clip và ngân sách đủ.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ShadowGeometry {
    pub(super) kind: ShadowKind,
    /// Hình `S`: `x, y, rộng, cao`.
    pub(super) shape: [f32; 4],
    /// Bán kính của `S` (đã kẹp).
    pub(super) shape_radius: f32,
    /// Độ dày viền của `S` (đã kẹp); chỉ bóng trong dùng (vùng `K`).
    pub(super) border: f32,
    /// Hình bóng `T` (ngoài) hoặc lỗ `H` (trong): `x, y, rộng, cao` (lỗ có thể rỗng: rộng/cao `<= 0`).
    pub(super) target: [f32; 4],
    /// Bán kính của `T`/`H`, kẹp vào `[0, nửa cạnh ngắn]`.
    pub(super) target_radius: f32,
    /// σ (px); 0 ⇒ bóng sắc.
    pub(super) sigma: f32,
    /// Màu tuyến tính premultiplied.
    pub(super) color: [f32; 4],
}

/// Hình `S` của `rect` ở pixel vật lý, như `instance::rect_instance` (chỗ đổi đơn vị của hình).
fn shape_px(rect: &RectPrimitive, scale: f32) -> [f32; 4] {
    [
        rect.rect.origin.x * scale,
        rect.rect.origin.y * scale,
        rect.rect.size.width.max(0.0) * scale,
        rect.rect.size.height.max(0.0) * scale,
    ]
}

/// Quy `shadow` của `rect` về pixel vật lý (`scale` hữu hạn, dương), áp điều kiện bỏ, rồi mã hoá hình bóng/lỗ
/// cho `f32` của shader. `None`: không vẽ, không đếm.
///
/// # Cách tính
/// Toàn bộ hình học trung gian tính bằng `f64`: hình `S` (đúng instance `f32` của hình, đổi sang `f64`), offset
/// `d`, spread `s`, hình bóng `T` (ngoài) hoặc lỗ `H` (trong) và bán kính `ρ` (kẹp `[0, nửa cạnh ngắn]`). Mọi số
/// vào là `f32` hữu hạn (offset/spread đã kẹp P-9) nhân `scale` hữu hạn, cộng vài lần: `|v| <= 4 · f32::MAX²`
/// hữu hạn trong `f64`, nên không bước nào tràn và không cần kẹp spread trước. Sau đó so hình bóng/lỗ với
/// VÙNG CẦN ĐÚNG `N = R ⊕ m` (`m = 8σ + 2` px, [`MARGIN_SIGMAS`]): `R = D = [−2^16, 2^16]²` (mọi tâm pixel của mọi
/// đích, [`PIXEL_BOUND_PX`]) cho bóng ngoài, `R = (hộp của S ⊕ 1) ∩ D` (chỗ `K > 0`) cho bóng trong. Mặt nạ tại
/// một điểm của `R` chỉ phụ thuộc hình bóng/lỗ trong `N`. Ba trường hợp (tính bằng `f64`):
/// - **Ngoài**: hộp của `T`/`H` không giao `N` (hoặc rỗng): mặt nạ bằng 0 trên `R`.
/// - **Phủ kín**: bốn góc của `N` nằm trong `T`/`H` (hình bo góc lồi): mặt nạ bằng 1 trên `R`. Mã hoá
///   `N ⊕ 64` px, bán kính 0 (cùng mặt nạ trên `R`).
/// - **Cắt**: còn lại. `T` nằm trong `C = N ⊕ G`, `G = clamp(2ρ, 64, 2^20)`: mã hoá `T` (đúng). Vượt `C`: mã
///   hoá `T ∩ C`, bán kính `min(ρ, 2^19)`. Khi `ρ <= 2^19` (nên `G >= 2ρ`) hình cắt TRÙNG `T` trên `N` (số
///   thực): góc mới chỉ ở trong dải rộng `ρ <= G` sát mép `C`, góc cũ bị bỏ thì nằm ngoài `C`; cạnh bị cắt dài
///   `>= G >= 2ρ` nên bán kính không bị nửa cạnh ngắn kẹp lại. Khi `ρ > 2^19` và `T` vượt `C` (spread cỡ
///   `> 2^19` px VÀ mép hình bóng đi qua vùng vẽ) ảnh là XẤP XỈ: instance `f32` không biểu diễn đúng được cung
///   bán kính đó gần gốc (toạ độ tâm cung `> 2^19` px). Hình đã mã hoá khi đó CHỨA `T` trên `N` (bán kính nhỏ
///   hơn): mặt nạ không nhỏ hơn mặt nạ đúng.
///
/// Miền an toàn (chứng minh): mọi toạ độ hình bóng/lỗ đã mã hoá nằm trong `C ⊂ D ⊕ (1 + m + 2^20)`, nên hữu hạn
/// khi `2 · (2^16 + 1 + m + 2^20) <= f32::MAX`, tức σ px dưới khoảng `2^124`; lớn hơn ⇒ suy biến, bỏ.
///
/// # Bảng ngữ nghĩa (sau kẹp `BoxShadow::effective`; σ, `d`, `s`, `ρ` ở px)
/// | Điều kiện | Kết quả |
/// |---|---|
/// | alpha `<= 0` hoặc NaN | bỏ (ADR 4.2 (1)) |
/// | σ px `< SIGMA_IDENTITY_PX`, offset `= 0`, spread `<= 0` | bỏ (ADR 4.2 (3)) |
/// | instance của hình (`rect × scale`, bán kính; viền với bóng trong) hoặc σ px không hữu hạn; σ px từ khoảng `2^124` | bỏ: suy biến |
/// | ngoài: `T` rỗng (`w + 2s <= 0` hoặc `h + 2s <= 0`) | bỏ (ADR 4.2 (2)) |
/// | ngoài: `T` Ngoài `N` (vd. offset cỡ `f32::MAX`) | bỏ: không thấy trên mọi đích (cùng kết quả với culling) |
/// | ngoài: `T` Phủ kín (vd. spread `>= 2^17` px quanh hình gần gốc, cả khi offset cỡ `2^127`) | vẽ: màu `· (1 − M_S)` |
/// | ngoài: `T` Cắt | vẽ: đúng trên `N`, trừ khi `ρ > 2^19` VÀ `T` vượt `C` (xấp xỉ) |
/// | trong: `S ⊕ 1` không giao `D` | bỏ: không thấy (cùng kết quả với culling) |
/// | trong: `H` rỗng (spread `> nửa cạnh ngắn`) hoặc Ngoài `N` (vd. offset cỡ `f32::MAX`) | vẽ: lỗ rỗng, màu `· K` |
/// | trong: `H` Phủ kín (vd. spread âm rất lớn) | vẽ (đếm), ảnh trong suốt |
/// | trong: `H` Cắt | vẽ như bóng ngoài Cắt |
///
/// σ (blur), `w`/`h` và `scale` chỉ vào bảng qua `m`, `T`/`H` và điều kiện suy biến; mọi tổ hợp khác được vẽ.
pub(super) fn plan_shadow(
    rect: &RectPrimitive,
    shadow: &BoxShadow,
    kind: ShadowKind,
    scale: f32,
) -> Option<ShadowGeometry> {
    let shadow = shadow.effective();
    let alpha = shadow.color.a;
    if alpha.is_nan() || alpha <= 0.0 {
        return None;
    }
    let sigma = shadow.sigma * scale;
    let sharp = sigma < SIGMA_IDENTITY_PX;
    if sharp && shadow.offset.x == 0.0 && shadow.offset.y == 0.0 && shadow.spread <= 0.0 {
        return None;
    }
    let shape = shape_px(rect, scale);
    let r = rect.effective_corner_radius() * scale;
    let border = match kind {
        ShadowKind::Outer => 0.0,
        ShadowKind::Inner => rect.effective_border_width() * scale,
    };
    // Suy biến: instance của chính hình hoặc σ không hữu hạn sau khi nhân scale.
    if !(shape.iter().all(|v| v.is_finite()) && r.is_finite() && border.is_finite()) {
        return None;
    }
    if !sigma.is_finite() {
        return None;
    }
    let sigma = if sharp { 0.0 } else { sigma };
    let k = f64::from(scale);
    let [x, y, w, h] = shape.map(f64::from);
    let d = [
        f64::from(shadow.offset.x) * k,
        f64::from(shadow.offset.y) * k,
    ];
    let s = f64::from(shadow.spread) * k;
    let r64 = f64::from(r);
    let (raw, radius) = match kind {
        ShadowKind::Outer => (
            [
                x - s + d[0],
                y - s + d[1],
                x + w + s + d[0],
                y + h + s + d[1],
            ],
            r64 + s,
        ),
        ShadowKind::Inner => (
            [
                x + s + d[0],
                y + s + d[1],
                x + w - s + d[0],
                y + h - s + d[1],
            ],
            r64 - s,
        ),
    };
    if kind == ShadowKind::Outer && is_empty(raw) {
        return None;
    }
    let half_short = (0.5 * (raw[2] - raw[0]).min(raw[3] - raw[1])).max(0.0);
    let radius = radius.max(0.0).min(half_short);
    let drawable = [
        -PIXEL_BOUND_PX,
        -PIXEL_BOUND_PX,
        PIXEL_BOUND_PX,
        PIXEL_BOUND_PX,
    ];
    let area = match kind {
        ShadowKind::Outer => drawable,
        ShadowKind::Inner => intersect(
            outset([x, y, x + w, y + h], f64::from(RECT_AA_PX)),
            drawable,
        ),
    };
    if is_empty(area) {
        return None;
    }
    let margin = MARGIN_SIGMAS * f64::from(sigma) + MARGIN_PX;
    if 2.0 * (PIXEL_BOUND_PX + f64::from(RECT_AA_PX) + margin + FAR_MAX_PX) > f64::from(f32::MAX) {
        return None;
    }
    let near = outset(area, margin);
    let (target, target_radius) = match (fit(raw, radius, near), kind) {
        (Fit::Outside, ShadowKind::Outer) => return None,
        (Fit::Outside, ShadowKind::Inner) => ([0.0; 4], 0.0),
        (Fit::Covers, _) => (as_rect(outset(near, FAR_MIN_PX)), 0.0),
        (Fit::Crosses, _) => {
            let far = (2.0 * radius).clamp(FAR_MIN_PX, FAR_MAX_PX);
            let cut = intersect(raw, outset(near, far));
            // Không bị cắt: hình bóng/lỗ giữ nguyên (đã nằm trong `C`), bán kính giữ nguyên. Bị cắt: bán kính
            // `<= G / 2` (đúng chính xác khi `ρ <= 2^19`, xấp xỉ khi lớn hơn).
            let rho = if cut == raw {
                radius
            } else {
                let cut_half = 0.5 * (cut[2] - cut[0]).min(cut[3] - cut[1]);
                radius.min(0.5 * FAR_MAX_PX).min(cut_half)
            };
            let rect = as_rect(cut);
            // Kẹp lại sau làm tròn `f32` để bán kính không vượt nửa cạnh đã mã hoá.
            let rho = (rho as f32).min(0.5 * rect[2]).min(0.5 * rect[3]);
            (rect, rho)
        }
    };
    let [cr, cg, cb, ca] = linear_rgba(shadow.color);
    Some(ShadowGeometry {
        kind,
        shape,
        shape_radius: r,
        border,
        target,
        target_radius,
        sigma,
        color: [cr * ca, cg * ca, cb * ca, ca],
    })
}

/// Vị trí của hình bóng/lỗ so với vùng cần đúng (xem [`plan_shadow`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fit {
    /// Hộp của hình không giao vùng (hoặc hình rỗng): mặt nạ 0 trên vùng.
    Outside,
    /// Hình chứa cả vùng: mặt nạ 1 trên vùng.
    Covers,
    /// Mép hình đi qua vùng.
    Crosses,
}

/// Hộp `[x0, y0, x1, y1]` (`f64`) rỗng (cả khi có NaN).
fn is_empty(b: [f64; 4]) -> bool {
    !(b[0] < b[2] && b[1] < b[3])
}

/// Giao hai hộp `[x0, y0, x1, y1]`.
fn intersect(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[0].max(b[0]),
        a[1].max(b[1]),
        a[2].min(b[2]),
        a[3].min(b[3]),
    ]
}

/// Hộp nới `by` mỗi phía.
fn outset(b: [f64; 4], by: f64) -> [f64; 4] {
    [b[0] - by, b[1] - by, b[2] + by, b[3] + by]
}

/// Hộp `[x0, y0, x1, y1]` thành `[x, y, rộng, cao]` `f32`.
fn as_rect(b: [f64; 4]) -> [f32; 4] {
    [
        b[0] as f32,
        b[1] as f32,
        (b[2] - b[0]) as f32,
        (b[3] - b[1]) as f32,
    ]
}

/// Điểm `(px, py)` nằm trong hình bo góc hộp `b`, bán kính `radius` (`<=` nửa cạnh ngắn): khoảng cách có dấu
/// `<= 0`, cùng công thức `rounded_box_distance` của `rect.wgsl`, bằng `f64`.
fn rounded_contains(b: [f64; 4], radius: f64, px: f64, py: f64) -> bool {
    let (hx, hy) = (0.5 * (b[2] - b[0]), 0.5 * (b[3] - b[1]));
    let qx = (px - (b[0] + hx)).abs() - hx + radius;
    let qy = (py - (b[1] + hy)).abs() - hy + radius;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - radius <= 0.0
}

/// Phân loại hình bóng/lỗ `b` (bán kính `radius`) so với vùng `near`.
fn fit(b: [f64; 4], radius: f64, near: [f64; 4]) -> Fit {
    if is_empty(intersect(b, near)) {
        return Fit::Outside;
    }
    let corners = [
        (near[0], near[1]),
        (near[2], near[1]),
        (near[0], near[3]),
        (near[2], near[3]),
    ];
    if corners
        .iter()
        .all(|&(px, py)| rounded_contains(b, radius, px, py))
    {
        Fit::Covers
    } else {
        Fit::Crosses
    }
}

/// Tầm (px) của Gaussian quanh hình bóng: 0 cho bóng sắc, `⌈3σ⌉` cho bóng mờ.
pub(super) fn reach_px(sigma: f32) -> f32 {
    if sigma == 0.0 {
        0.0
    } else {
        (REACH_SIGMAS * sigma).ceil()
    }
}

/// Biên của một hình cùng chuỗi hiệu ứng của nó (ADR 0019 QĐ-12, phần bóng): nguồn DUY NHẤT của quad bóng,
/// culling và biên damage. Quad `[x, y, rộng, cao]` pixel vật lý, chưa cắt clip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct EffectBounds {
    /// Quad mà GPU rasterize cho hình (nới `RECT_AA_PX`, như `damage::rect_raster_quad`); cũng là quad của
    /// bóng trong (bóng trong có lề 0).
    pub(super) shape: [f32; 4],
    /// Quad của bóng ngoài: hình bóng nới `reach(σ) + RECT_AA_PX` mỗi phía.
    pub(super) outer: Option<[f32; 4]>,
}

impl EffectBounds {
    /// Biên damage của lệnh: hợp quad hình và quad bóng ngoài, mỗi quad làm tròn ra pixel và cắt `clip`
    /// (cùng phép `damage::quad_box` của hình không bóng).
    pub(super) fn paint(&self, clip: PixelBox) -> Option<PixelBox> {
        let shape = crate::damage::quad_box(self.shape, clip);
        union_opt(
            shape,
            self.outer.and_then(|q| crate::damage::quad_box(q, clip)),
        )
    }
}

/// Biên của `rect` (pixel vật lý ở `scale`) với bóng ngoài `outer` (đã quy bằng [`plan_shadow`]; `None` nếu
/// không có hoặc bị bỏ).
pub(super) fn effect_chain_bounds(
    rect: &RectPrimitive,
    scale: f32,
    outer: Option<&ShadowGeometry>,
) -> EffectBounds {
    let shape = crate::damage::rect_raster_quad(shape_px(rect, scale));
    let outer = outer.map(|g| {
        let pad = reach_px(g.sigma) + RECT_AA_PX;
        let [x, y, w, h] = g.target;
        [x - pad, y - pad, w + 2.0 * pad, h + 2.0 * pad]
    });
    EffectBounds { shape, outer }
}

/// Quad `[x, y, rộng, cao]` cắt theo `clip` (đã nằm trong đích), dạng `[x0, y0, x1, y1]` cho instance;
/// `None` nếu rỗng hoặc không hữu hạn (bóng không phát quad: không instance, không đếm).
pub(super) fn clip_quad(quad: [f32; 4], clip: PixelRect) -> Option<[f32; 4]> {
    let [x, y, w, h] = quad;
    if !(x.is_finite() && y.is_finite() && w.is_finite() && h.is_finite()) || w <= 0.0 || h <= 0.0 {
        return None;
    }
    let b = clip.pixel_box();
    // Ép kiểu bão hoà; cạnh của clip nằm trong đích (`<= 2^32`), biểu diễn chính xác trong `f64`.
    let x0 = (x.floor() as i64).max(b.x0);
    let y0 = (y.floor() as i64).max(b.y0);
    let x1 = ((x + w).ceil() as i64).min(b.x1);
    let y1 = ((y + h).ceil() as i64).min(b.y1);
    (x0 < x1 && y0 < y1).then_some([x0 as f32, y0 as f32, x1 as f32, y1 as f32])
}

/// Instance (24 `f32`, 96 B) của bóng `g` với quad `[x0, y0, x1, y1]` (đã cắt clip) trên đích `target`:
/// `loc0` hình `S`; `loc1` hình bóng/lỗ; `loc2` màu premultiplied; `loc3` (bán kính `S`, bán kính bóng/lỗ,
/// σ px (0 ⇒ sắc), viền px); `loc4` quad; `loc5` (rộng đích, cao đích, loại: 0 ngoài / 1 trong, 0).
pub(super) fn shadow_instance(
    g: &ShadowGeometry,
    quad: [f32; 4],
    target: (u32, u32),
) -> [f32; SHADOW_FLOATS] {
    let kind = match g.kind {
        ShadowKind::Outer => 0.0,
        ShadowKind::Inner => 1.0,
    };
    let mut out = [0.0; SHADOW_FLOATS];
    out[0..4].copy_from_slice(&g.shape);
    out[4..8].copy_from_slice(&g.target);
    out[8..12].copy_from_slice(&g.color);
    out[12..16].copy_from_slice(&[g.shape_radius, g.target_radius, g.sigma, g.border]);
    out[16..20].copy_from_slice(&quad);
    out[20..24].copy_from_slice(&[target.0 as f32, target.1 as f32, kind, 0.0]);
    out
}

/// Trạng thái bóng của một bộ vẽ: pipeline (tạo lười ở bóng đầu tiên được vẽ) và số bóng bỏ vì ngân sách
/// (cộng dồn, góp vào `Gpu::drop_mark`: lùi phụ thuộc trạng thái ngoài list).
pub(super) struct ShadowState {
    format: wgpu::TextureFormat,
    pipeline: Option<wgpu::RenderPipeline>,
    budget_fallbacks: u64,
}

impl ShadowState {
    pub(super) fn new(format: wgpu::TextureFormat) -> Self {
        Self {
            format,
            pipeline: None,
            budget_fallbacks: 0,
        }
    }

    /// Tạo pipeline nếu chưa có (lỗi validation rơi vào error scope của khung như mọi tài nguyên).
    pub(super) fn ensure_pipeline(&mut self, device: &wgpu::Device) {
        if self.pipeline.is_none() {
            self.pipeline = Some(super::pipeline::create_shadow_pipeline(device, self.format));
        }
    }

    /// Pipeline, nếu đã tạo.
    pub(super) fn pipeline(&self) -> Option<&wgpu::RenderPipeline> {
        self.pipeline.as_ref()
    }

    /// Đếm `count` bóng bỏ vì ngân sách.
    pub(super) fn record_budget_fallback(&mut self, count: u64) {
        self.budget_fallbacks += count;
    }

    /// Số bóng bỏ vì ngân sách (cộng dồn).
    pub(super) fn budget_fallbacks(&self) -> u64 {
        self.budget_fallbacks
    }
}
