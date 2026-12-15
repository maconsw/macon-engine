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
/// Phần "xa" (px) của trần `|spread|` (xem [`spread_limit`]): 2²⁰. Lớn hơn hẳn mọi đích (cạnh texture
/// `<= 2^16`) cộng tầm Gaussian (σ `<= 64 dp × scale`), nhỏ đủ để toạ độ trong shader `f32` còn chính xác
/// (ulp ở 2²¹ là 0,25 px, chỉ rơi vào vùng mặt nạ đã bão hoà).
const SPREAD_FAR_PX: f32 = 1_048_576.0;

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

/// Quy `shadow` của `rect` về pixel vật lý (`scale` hữu hạn, dương) và áp ba điều kiện bỏ của ADR 0019 4.2
/// trên tham số đã kẹp: (1) alpha không dương (NaN ⇒ bỏ); (2) bóng ngoài có hình bóng rỗng; (3) bóng sắc
/// (`σ_px < SIGMA_IDENTITY_PX`) có `offset == 0` (dp) và `spread <= 0`. Kẹp (QĐ-9): spread (px) kẹp vào
/// `[−trần, trần]` ([`spread_limit`]) TRƯỚC khi dựng hình bóng/lỗ, nên spread hữu hạn rất lớn (kể cả khi
/// `spread × scale` hay `2 · spread` tràn `f32`) cho đúng ảnh của spread vừa đủ lớn: bóng ngoài phủ cả đích,
/// lỗ của bóng trong rỗng (tô kín vùng trong viền), bóng trong spread âm phủ kín lỗ. Hình bóng/lỗ vẫn có toạ
/// độ không hữu hạn (hình hay offset gần `f32::MAX` sau khi nhân scale) ⇒ bỏ, như hình rỗng. `None`: không
/// vẽ, không đếm.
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
    let (dx, dy) = (shadow.offset.x * scale, shadow.offset.y * scale);
    // `max`/`min` (không `clamp`): trần NaN (toạ độ hình NaN) thì giữ nguyên `s`, không hoảng.
    let limit = spread_limit(shape, dx, dy);
    let s = (shadow.spread * scale).max(-limit).min(limit);
    let [x, y, w, h] = shape;
    let (target, radius) = match kind {
        ShadowKind::Outer => ([x - s + dx, y - s + dy, w + 2.0 * s, h + 2.0 * s], r + s),
        ShadowKind::Inner => ([x + s + dx, y + s + dy, w - 2.0 * s, h - 2.0 * s], r - s),
    };
    if !target.iter().all(|v| v.is_finite()) {
        return None;
    }
    if kind == ShadowKind::Outer && (target[2] <= 0.0 || target[3] <= 0.0) {
        return None;
    }
    let half_short = (target[2].min(target[3]) * 0.5).max(0.0);
    let [cr, cg, cb, ca] = linear_rgba(shadow.color);
    Some(ShadowGeometry {
        kind,
        shape,
        shape_radius: r,
        border: match kind {
            ShadowKind::Outer => 0.0,
            ShadowKind::Inner => rect.effective_border_width() * scale,
        },
        target,
        target_radius: radius.max(0.0).min(half_short),
        sigma: if sharp { 0.0 } else { sigma },
        color: [cr * ca, cg * ca, cb * ca, ca],
    })
}

/// Trần của `|spread|` (px) cho hình `shape` (px) và offset `(dx, dy)` (px): [`SPREAD_FAR_PX`] cộng
/// `|x| + |y| + rộng + cao + |dx| + |dy|`, tức cộng một chặn trên của khoảng cách từ mọi điểm của hình dịch
/// offset tới gốc đích. Hình bóng ngoài là mọi điểm cách hình dịch offset không quá `s` (nới `s` mỗi cạnh, bán
/// kính `r + s`), lỗ của bóng trong là mọi điểm cách hình dịch offset không quá `−s` khi `s < 0`. Nên với
/// `|s| >=` trần và đích cạnh `<= 2^16` px:
/// - `s >=` trần: hình bóng ngoài chứa cả đích với lề `>= 2^20 − 2^17` px (mặt nạ bão hoà ở 1); lỗ của bóng
///   trong rỗng (`s > rộng / 2`), vị trí lỗ không dùng tới;
/// - `s <= −`trần: hình bóng ngoài rỗng (bỏ); lỗ chứa cả hình với lề `>= 2^20` px (mặt nạ bão hoà ở 1).
///
/// Mọi `s` vượt trần cho cùng ảnh với `s` bằng trần: kẹp không đổi ảnh, chỉ giữ hình học hữu hạn và đủ nhỏ
/// cho `f32` của shader.
fn spread_limit(shape: [f32; 4], dx: f32, dy: f32) -> f32 {
    let [x, y, w, h] = shape;
    SPREAD_FAR_PX + x.abs() + y.abs() + w + h + dx.abs() + dy.abs()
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
