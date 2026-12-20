//! Biên cộng dồn của chuỗi hiệu ứng (ADR 0019 QĐ-12; WP-BLUR bước bl2, `changes/WP-BLUR.md` mục 3.4): hàm DUY NHẤT
//! [`effect_chain_bounds`] tính lề của mọi bước hiệu ứng, gồm bóng của `RectPrimitive` (quad bóng, culling, damage)
//! và bộ lọc nội dung của lớp (`Blur`, `DropShadow`; lớp dùng từ bl4). Không chỗ nào khác được tự cộng `3σ`,
//! `reach` hay `offset`.
//!
//! Định nghĩa tuần tự (pixel vật lý): `R₀ = base`, `Rᵢ = fᵢ(Rᵢ₋₁)`, mỗi bước nở theo lề riêng của nó trên vùng đã nở.
//! - `Blur` σ: `R ⊕ r`, `r = reach(σ_px)` (`gpu/blur_plan.rs`; 0 nếu σ_px `< SIGMA_IDENTITY_PX`).
//! - `DropShadow` offset `(dx, dy)`, σ: `R ∪ ((R + (dx, dy)) ⊕ r)`, lề `(⌈r − dx⌉⁺, ⌈r − dy⌉⁺, ⌈r + dx⌉⁺, ⌈r + dy⌉⁺)`;
//!   bóng sắc có `r = 0`. `dx`, `dy` là pixel vật lý không làm tròn (`blur_plan::offset_px`).
//! - Bóng ngoài của hình: `R ∪ (T ⊕ (⌈3σ⌉ + 1))`, `T` là hình bóng (dịch `offset`, nới `spread`) do `plan_shadow`
//!   tính chính xác; giữ `⌈3σ⌉` của bóng giải tích (không hạ mẫu) và vòng khử răng cưa 1 px của quad, đúng quad bóng
//!   trước bl2 từng bit (test `box_shadow_bounds_unchanged`).
//! - Bóng trong của hình: `R` (chỉ vẽ trong hình).
//!
//! Lề của `Blur`/`DropShadow` là số nguyên không phụ thuộc `R`, nên biên của chuỗi là `base` nới **tổng** lề (không
//! lấy max); tổng giao hoán nên biên không phụ thuộc thứ tự (ảnh thì có). `Backdrop`/`Refraction` (vùng đọc, `paint`
//! cộng hình) thuộc WP-BACKDROP/WP-REFRACT: chưa có tham số `shape` của phác thảo ADR.
//!
//! **Tổ hợp bước được hỗ trợ** ([`is_supported_chain`]): các bước bóng của hình (`BoxShadowOuter`, `BoxShadowInner`)
//! đứng **đầu** chuỗi, mỗi loại tối đa một lần (thứ tự giữa hai loại tuỳ ý), sau đó chỉ bộ lọc (`Blur`, `DropShadow`)
//! theo thứ tự bất kỳ. Lý do: `BoxShadowOuter` mang hình bóng `T` **tuyệt đối** do `plan_shadow` tính từ hình, không từ
//! `Rᵢ₋₁`, nên chỉ đúng khi vùng trước nó là hình (`base`, có thể sau bóng trong vốn không nở); một `RectPrimitive`
//! có một bóng ngoài và một bóng trong, và [`EffectBounds::outer`] là quad của bóng ngoài duy nhất. Bộ lọc sau đó (hình
//! có bóng nằm trong lớp có hiệu ứng) nở vùng đã gồm quad bóng; `outer` giữ quad trước bộ lọc (quad GPU rasterize cho
//! bóng; bộ lọc của lớp áp sau, lên target của lớp). Chuỗi ngoài tổ hợp này là lỗi lập trình: `debug_assert!` ở
//! [`effect_chain_bounds`] (như các bất biến nội bộ khác của `gpu`), bản release tính theo bảng trên mà không kiểm.
//!
//! bl2: bộ vẽ chỉ gọi đường bóng của hình (`rect_shadow_bounds`); bước `Blur`/`DropShadow` dùng từ bl4.

use crate::damage::{PixelBox, RECT_AA_PX, rect_raster_quad, union_opt};
use crate::display_list::RectPrimitive;
use crate::geometry::Point;

use super::blur_plan;
use super::shadow::{ShadowGeometry, shape_px};

#[cfg(test)]
mod tests;

/// Tầm của bóng giải tích quanh hình bóng, tính bằng σ: `⌈3σ⌉` (ADR 0019 QĐ-12; `Φ(−3)` ≈ 0,34/255).
const BOX_SHADOW_REACH_SIGMAS: f32 = 3.0;

/// Tầm (px) của bóng giải tích quanh hình bóng: 0 cho bóng sắc (σ mã hoá 0), `⌈3σ⌉` cho bóng mờ.
fn box_shadow_reach_px(sigma: f32) -> f32 {
    if sigma == 0.0 {
        0.0
    } else {
        (BOX_SHADOW_REACH_SIGMAS * sigma).ceil()
    }
}

/// Lề bốn cạnh (pixel vật lý), số nguyên không âm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Insets {
    /// Lề trái.
    pub(crate) left: u32,
    /// Lề trên.
    pub(crate) top: u32,
    /// Lề phải.
    pub(crate) right: u32,
    /// Lề dưới.
    pub(crate) bottom: u32,
}

impl Insets {
    /// Lề 0 mọi cạnh.
    pub(crate) const ZERO: Self = Self::uniform(0);

    /// Cùng lề `v` mọi cạnh.
    pub(crate) const fn uniform(v: u32) -> Self {
        Self {
            left: v,
            top: v,
            right: v,
            bottom: v,
        }
    }

    /// Tổng từng cạnh (bão hoà).
    pub(crate) fn plus(self, other: Self) -> Self {
        Self {
            left: self.left.saturating_add(other.left),
            top: self.top.saturating_add(other.top),
            right: self.right.saturating_add(other.right),
            bottom: self.bottom.saturating_add(other.bottom),
        }
    }

    /// Lề "đối xứng" (trái ↔ phải, trên ↔ dưới): vùng nguồn cần cho một vùng thấy (ADR 0019 QĐ-12).
    // Chỉ test gọi ở bl2; kế hoạch lớp dùng từ bl4 (`SKD_fx`, target `T`, `changes/WP-BLUR.md` 3.4).
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn swapped(self) -> Self {
        Self {
            left: self.right,
            top: self.bottom,
            right: self.left,
            bottom: self.top,
        }
    }

    /// `b` nới lề này (bão hoà ở cận `i64`).
    pub(crate) fn grow(self, b: PixelBox) -> PixelBox {
        PixelBox {
            x0: b.x0.saturating_sub(i64::from(self.left)),
            y0: b.y0.saturating_sub(i64::from(self.top)),
            x1: b.x1.saturating_add(i64::from(self.right)),
            y1: b.y1.saturating_add(i64::from(self.bottom)),
        }
    }
}

/// Một bước của chuỗi hiệu ứng, tham số đã kẹp (ADR 0019 QĐ-12: phần tử của danh sách hiệu ứng của lớp, hoặc bóng
/// của `RectPrimitive`). Thứ tự được phép trong một chuỗi: xem [`is_supported_chain`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum EffectStep {
    /// `Effect::Blur`: σ (dp, đã kẹp vào `[0, MAX_EFFECT_SIGMA_DP]`).
    // Chỉ test dựng ở bl2; bộ vẽ dựng từ bl4 (chuỗi hiệu dụng `E*` của lớp, `changes/WP-BLUR.md` mục 5).
    #[cfg_attr(not(test), allow(dead_code))]
    Blur {
        /// σ (dp).
        sigma: f32,
    },
    /// `Effect::DropShadow`: `offset` (dp, hữu hạn), σ (dp, đã kẹp). Màu không góp vào biên (bước alpha `<= 0` bị
    /// bỏ khỏi chuỗi hiệu dụng trước khi gọi, 3.4).
    // Chỉ test dựng ở bl2; bộ vẽ dựng từ bl4, như `Blur`.
    #[cfg_attr(not(test), allow(dead_code))]
    DropShadow {
        /// Độ dịch (dp).
        offset: Point,
        /// σ (dp).
        sigma: f32,
    },
    /// Bóng ngoài của hình đã quy bằng `plan_shadow` (pixel vật lý).
    BoxShadowOuter {
        /// Hình bóng `T` `[x, y, rộng, cao]` đã mã hoá `f32` (`ShadowGeometry::target`).
        shadow: [f32; 4],
        /// σ px, 0 cho bóng sắc (`ShadowGeometry::sigma`).
        sigma_px: f32,
    },
    /// Bóng trong của hình: không nở.
    // Chỉ test dựng ở bl2: `rect_shadow_bounds` bỏ bóng trong (lề 0); bộ vẽ dựng từ bl4 nếu chuỗi của lớp gồm bóng
    // của hình.
    #[cfg_attr(not(test), allow(dead_code))]
    BoxShadowInner,
}

/// Chuỗi `chain` có thuộc tổ hợp được hỗ trợ của [`effect_chain_bounds`] không (bảng ở đầu module): các bước bóng của
/// hình đứng đầu, mỗi loại (`BoxShadowOuter`, `BoxShadowInner`) tối đa một lần; sau đó chỉ `Blur`, `DropShadow`.
fn is_supported_chain(chain: &[EffectStep]) -> bool {
    let is_filter =
        |s: &EffectStep| matches!(s, EffectStep::Blur { .. } | EffectStep::DropShadow { .. });
    let shape_steps = chain.iter().take_while(|s| !is_filter(s));
    let (outer, inner) = shape_steps.fold((0, 0), |(o, i), s| match s {
        EffectStep::BoxShadowOuter { .. } => (o + 1, i),
        _ => (o, i + 1),
    });
    outer <= 1 && inner <= 1 && chain.iter().skip(outer + inner).all(is_filter)
}

impl EffectStep {
    /// Bước bóng ngoài của hình bóng `g` (đã quy bằng `plan_shadow`).
    pub(super) fn box_shadow_outer(g: &ShadowGeometry) -> Self {
        Self::BoxShadowOuter {
            shadow: g.target,
            sigma_px: g.sigma,
        }
    }

    /// Lề nguyên của bước bộ lọc nội dung ở `scale` (không phụ thuộc vùng vào); `None` cho bóng ngoài của hình (lề
    /// phân số, tính trên vùng ở [`effect_chain_bounds`]).
    pub(crate) fn insets(&self, scale: f32) -> Option<Insets> {
        match *self {
            Self::Blur { sigma } => Some(Insets::uniform(blur_plan::reach(blur_plan::sigma_px(
                sigma, scale,
            )))),
            Self::DropShadow { offset, sigma } => {
                let r = i64::from(blur_plan::reach(blur_plan::sigma_px(sigma, scale)));
                let dx = blur_plan::offset_px(offset.x, scale);
                let dy = blur_plan::offset_px(offset.y, scale);
                // `⌈r + x⌉⁺` với `r` nguyên là `(r + ⌈x⌉)⁺`: lấy trần TRƯỚC, cộng trong số nguyên. Cộng trước trong số
                // thực làm mất `x` nhỏ (`19 + 2^-50` trong `f64` là `19`, trần 19 thay vì 20). `x` là `f32` hữu hạn
                // trong `±2^14` (`offset_px`; offset không hữu hạn đã thành 0 ở hàm dựng), nên `⌈x⌉` chính xác, đổi
                // dấu chính xác, và tổng `<= 1.035 + 2^14` vừa `u32`.
                let pos = |x: f32| (r + x.ceil() as i64).max(0) as u32;
                Some(Insets {
                    left: pos(-dx),
                    top: pos(-dy),
                    right: pos(dx),
                    bottom: pos(dy),
                })
            }
            Self::BoxShadowOuter { .. } => None,
            Self::BoxShadowInner => Some(Insets::ZERO),
        }
    }
}

/// Kết quả của [`effect_chain_bounds`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct EffectBounds {
    /// `R_n`: vùng (pixel, trước clip tổ tiên) mà chuỗi có thể đổi pixel; `None` nếu `base` rỗng và không bước
    /// nào thêm vùng.
    pub(crate) paint: Option<PixelBox>,
    /// Tổng lề (cộng dồn từng cạnh) của các bước có lề nguyên (`Blur`, `DropShadow`, bóng trong). Bóng ngoài của
    /// hình không góp vào đây: quad của nó ở [`EffectBounds::outer`] và vùng của nó ở `paint`.
    pub(crate) insets: Insets,
    /// Quad bóng ngoài `[x, y, rộng, cao]` (pixel, chưa cắt clip) của bước bóng ngoài (tối đa một trong chuỗi hỗ trợ):
    /// nguồn duy nhất của quad mà GPU rasterize cho bóng. Bộ lọc đứng sau không nở quad này (chúng nở `paint`).
    pub(crate) outer: Option<[f32; 4]>,
}

/// Biên cộng dồn của `chain` áp lên `base` ở `scale` (ADR 0019 QĐ-12), tính tuần tự theo bảng ở đầu module. `chain`
/// phải thuộc tổ hợp được hỗ trợ ([`is_supported_chain`]: bóng của hình đứng đầu, mỗi loại tối đa một lần, rồi bộ
/// lọc); ngoài tổ hợp đó là lỗi lập trình (`debug_assert!`).
pub(crate) fn effect_chain_bounds(
    base: Option<PixelBox>,
    chain: &[EffectStep],
    scale: f32,
) -> EffectBounds {
    debug_assert!(
        is_supported_chain(chain),
        "chuỗi hiệu ứng ngoài tổ hợp được hỗ trợ: {chain:?}"
    );
    let mut out = EffectBounds {
        paint: base,
        insets: Insets::ZERO,
        outer: None,
    };
    for step in chain {
        match *step {
            EffectStep::BoxShadowOuter { shadow, sigma_px } => {
                let pad = box_shadow_reach_px(sigma_px) + RECT_AA_PX;
                let [x, y, w, h] = shadow;
                let quad = [x - pad, y - pad, w + 2.0 * pad, h + 2.0 * pad];
                out.outer = Some(quad);
                out.paint = union_opt(out.paint, quad_pixels(quad));
            }
            step => {
                let insets = step.insets(scale).unwrap_or_default();
                out.paint = out.paint.map(|r| insets.grow(r));
                out.insets = out.insets.plus(insets);
            }
        }
    }
    out
}

/// Pixel mà quad `[x, y, rộng, cao]` (pixel) có thể phủ, `[floor(x), ceil(x + w))` mỗi trục; không hữu hạn ⇒ cả mặt
/// phẳng (bảo thủ); cạnh `<= 0` ⇒ không pixel nào.
pub(crate) fn quad_pixels(quad: [f32; 4]) -> Option<PixelBox> {
    let [x, y, w, h] = quad.map(f64::from);
    if !(x.is_finite() && y.is_finite() && w.is_finite() && h.is_finite()) {
        return Some(PixelBox::EVERYTHING);
    }
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    // Ép kiểu bão hoà.
    PixelBox::new(
        x.floor() as i64,
        y.floor() as i64,
        (x + w).ceil() as i64,
        (y + h).ceil() as i64,
    )
}

/// Biên của một hình có bóng (WP-SHADOW): quad hình và quad bóng ngoài, pixel vật lý, chưa cắt clip. Nguồn duy
/// nhất của quad bóng, culling và biên damage của hình có bóng.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ShapeBounds {
    /// Quad mà GPU rasterize cho hình (nới `RECT_AA_PX`, như `damage::rect_raster_quad`); cũng là quad của bóng
    /// trong (bóng trong có lề 0).
    pub(super) shape: [f32; 4],
    /// Quad của bóng ngoài: hình bóng nới `⌈3σ⌉ + RECT_AA_PX` mỗi phía ([`effect_chain_bounds`]).
    pub(super) outer: Option<[f32; 4]>,
}

impl ShapeBounds {
    /// Biên damage của lệnh: hợp quad hình và quad bóng ngoài, mỗi quad làm tròn ra pixel và cắt `clip` (cùng phép
    /// `damage::quad_box` của hình không bóng).
    pub(super) fn paint(&self, clip: PixelBox) -> Option<PixelBox> {
        let shape = crate::damage::quad_box(self.shape, clip);
        union_opt(
            shape,
            self.outer.and_then(|q| crate::damage::quad_box(q, clip)),
        )
    }
}

/// Biên của `rect` (pixel vật lý ở `scale`) với bóng ngoài `outer` (đã quy bằng `plan_shadow`; `None` nếu không có
/// hoặc bị bỏ): chuỗi một bước `[BoxShadowOuter]` trên `base` = pixel của hình, qua [`effect_chain_bounds`].
pub(super) fn rect_shadow_bounds(
    rect: &RectPrimitive,
    scale: f32,
    outer: Option<&ShadowGeometry>,
) -> ShapeBounds {
    let shape_quad = shape_px(rect, scale);
    let chain = outer.map(EffectStep::box_shadow_outer);
    let bounds = effect_chain_bounds(quad_pixels(shape_quad), chain.as_slice(), scale);
    ShapeBounds {
        shape: rect_raster_quad(shape_quad),
        outer: bounds.outer,
    }
}
