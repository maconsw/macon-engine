//! Kế hoạch tầng nền của một lớp có `Backdrop` (WP-BACKDROP 3.3, 3.5, 3.7, 3.8; bk3), thuần CPU: hộp ghép `Ŝ`
//! ([`composite_box`]), vùng thu `A` ([`capture_region`]), hàm đọc gốc ([`ReadRule`]), byte và số pass theo bảng P-K
//! ([`backdrop_level`]), hạng ([`BackdropRank`]), bảng D-K ([`decide_backdrop`]) và thang hạ H-K
//! ([`plan_backdrop_layer`]).
//!
//! Không wgpu, không cấp target: phép kiểm ngân sách do người gọi đưa vào. Mọi hộp là pixel vật lý, toạ độ khung. Phần
//! bộ lọc nội dung dùng `gpu/effect_plan.rs`, quyết định nội dung dùng `gpu/layer_decide.rs`. Chưa có `Refraction`
//! (`m_Δ = 0`), nên thang chưa có bước 2. Test so với mô hình liệt kê `graphics/backdrop_ref.rs`. Bộ vẽ mới dùng
//! [`BackdropRank`] (`gpu/draw/layer.rs`); phần còn lại chờ đường mờ (bk6).

#![cfg_attr(not(test), allow(dead_code))]

use crate::damage::PixelBox;
use crate::resource::Demand;

use super::blur_plan;
use super::effect_bounds::Insets;
use super::effect_plan::{
    EffectLimits, EffectOutcome, EffectPlan, StepPx, plan_effects, plan_level, target_size,
};
use super::layer_decide::{LayerFacts, LayerShapeBox, OpacityClass, Step, decide};
use super::targets::book::{TargetDesc, TargetFormat};

#[cfg(test)]
mod tests;

/// Số backdrop được thử chạy thật mỗi khung (ADR 0019 QĐ-8, Q-K5).
pub(crate) const MAX_BACKDROPS: u32 = 8;

/// Cạnh ô lưới của vùng thu (px): bội của bậc thô nhất, nên `A / d` nguyên ở mọi bậc.
const GRID_PX: i64 = blur_plan::MAX_DIVISOR as i64;

/// Định dạng của cặp target mờ (ADR 0019 mục 12).
const BLUR_FORMAT: TargetFormat = TargetFormat::Rgba16Float;

/// Nấc hạ thô nhất của thang.
const MAX_LEVEL: u32 = blur_plan::MAX_DIVISOR.ilog2();

/// `box(S) ∩ K ∩ D` (3.3). Với lớp đang ghép là hộp ghép `Ŝ`; với gốc backdrop là vùng có thể có nội dung `G_P`.
pub(crate) fn composite_box(
    shape: LayerShapeBox,
    clip: Option<PixelBox>,
    target: Option<PixelBox>,
) -> Option<PixelBox> {
    let visible = clip?.intersect(target?)?;
    match shape {
        LayerShapeBox::None => Some(visible),
        LayerShapeBox::GridRect(_) | LayerShapeBox::Other(_) => {
            shape.pixel_box()?.intersect(visible)
        }
    }
}

/// Vùng thu `A = align8(Ŝ ⊕ r)` (3.3), `r = reach(σ)`. Lưới neo ở gốc khung, không theo lớp (Q-K6): bảng trượt trên
/// nền đứng yên không làm nền nhấp nháy. Không phụ thuộc nấc hạ và không kẹp vào gốc ([`ReadRule`] kẹp lúc đọc).
pub(crate) fn capture_region(shape: PixelBox, sigma_px: f32) -> PixelBox {
    let b = Insets::uniform(blur_plan::reach(sigma_px)).grow(shape);
    let down = |v: i64| v.div_euclid(GRID_PX) * GRID_PX;
    let up = |v: i64| down(v + GRID_PX - 1);
    PixelBox {
        x0: down(b.x0),
        y0: down(b.y0),
        x1: up(b.x1),
        y1: up(b.y1),
    }
}

/// Hàm đọc gốc `read_P` (3.3), dạng dữ liệu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ReadRule {
    /// `T_P`: hộp target của gốc.
    pub(crate) target: PixelBox,
    /// `G_P`: vùng có thể có nội dung; toạ độ đọc bị kẹp vào đây.
    pub(crate) region: PixelBox,
}

impl ReadRule {
    /// Texel của target gốc cho pixel khung `q`; `None`: trong suốt (trong `G_P` mà ngoài `T_P`).
    pub(crate) fn texel(&self, q: (i64, i64)) -> Option<(i64, i64)> {
        let (region, target) = (self.region, self.target);
        let x = q.0.clamp(region.x0, region.x1 - 1);
        let y = q.1.clamp(region.y0, region.y1 - 1);
        let inside = (target.x0..target.x1).contains(&x) && (target.y0..target.y1).contains(&y);
        inside.then_some((x - target.x0, y - target.y0))
    }
}

/// Một nấc của phần backdrop (bảng P-K, 3.4–3.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BackdropLevel {
    /// Bậc hạ mẫu; `None`: σ đồng nhất, tầng nền đọc thẳng bản chép `B̂`.
    pub(crate) divisor: Option<u32>,
    /// Cạnh dài nhất của target mờ (px); 0 khi không có. `B̂` không tính: nó nằm trong đích nên luôn vừa.
    pub(crate) side: i64,
    /// Byte của `B̂` và cặp target mờ.
    pub(crate) bytes: u64,
    /// Số pass hiệu ứng.
    pub(crate) passes: u32,
    /// Số nấc thật đã hạ so với bậc đầy đủ.
    pub(crate) degraded: u32,
}

/// Phần backdrop của hộp ghép `shape` ở nấc `level`; `format` là định dạng đích, dùng cho `B̂`. σ đồng nhất
/// không có gì để hạ: mọi nấc như nhau.
pub(crate) fn backdrop_level(
    shape: PixelBox,
    sigma_px: f32,
    level: u32,
    format: TargetFormat,
) -> BackdropLevel {
    let bytes = |b: PixelBox, d: i64, format: TargetFormat| {
        let side = |length: i64| u32::try_from(length / d).unwrap_or(u32::MAX);
        TargetDesc::viewport((side(b.x1 - b.x0), side(b.y1 - b.y0)), format).bytes()
    };
    let copy = bytes(shape, 1, format);
    if blur_plan::is_identity(sigma_px) {
        return BackdropLevel {
            divisor: None,
            side: 0,
            bytes: copy,
            passes: 0,
            degraded: 0,
        };
    }
    let base = blur_plan::base_divisor(sigma_px);
    let divisor = blur_plan::level_divisor(base, level);
    let d = i64::from(divisor);
    let region = capture_region(shape, sigma_px);
    BackdropLevel {
        divisor: Some(divisor),
        side: (region.x1 - region.x0).max(region.y1 - region.y0) / d,
        bytes: copy.saturating_add(bytes(region, d, BLUR_FORMAT).saturating_mul(2)),
        // `d = 1`: `H`, `V`; `d > 1`: thêm `Down` (phóng lên nằm trong lệnh ghép).
        passes: if divisor == 1 { 2 } else { 3 },
        degraded: (divisor / base).ilog2(),
    }
}

/// Kết quả xếp hạng một lớp backdrop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Admission {
    /// Không đủ điều kiện: không chiếm hạng.
    Ineligible,
    /// Trong [`MAX_BACKDROPS`] lớp đầu: được thử thang H-K.
    Ranked,
    /// Quá hạng: lùi đặc (`backdrop_rank_skipped`).
    OverRank,
}

/// Bộ đếm hạng của một khung (3.3, Q-K5): gọi [`Self::enter`] theo thứ tự tiền tố, trước nội dung của lớp.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct BackdropRank {
    seen: u32,
}

impl BackdropRank {
    /// Số lớp đã được xếp hạng.
    #[cfg(test)]
    pub(crate) fn seen(&self) -> u32 {
        self.seen
    }

    /// Xếp hạng lớp backdrop kế tiếp. `eligible` là điều kiện của 3.3 (`o > 0`, `Ŝ ≠ ∅`, gốc đọc được) và không được
    /// phụ thuộc kết quả ngân sách của lớp nào trong khung: hạng trước lùi không nhường chỗ cho hạng sau.
    pub(crate) fn enter(&mut self, eligible: bool) -> Admission {
        if !eligible {
            return Admission::Ineligible;
        }
        if self.seen == MAX_BACKDROPS {
            return Admission::OverRank;
        }
        self.seen += 1;
        Admission::Ranked
    }
}

/// Bước kế tiếp của một lớp backdrop (bảng D-K).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BackdropStep {
    /// Không vẽ gì (K-4).
    Cull,
    /// Tấm trơn: không target nội dung, chỉ tầng nền (K-2, K-3).
    Slab,
    /// Bước của phần nội dung theo D-L/D-B; không bao giờ `Cull` hay `Flatten`. `Ŝ = ∅` thì ảnh nội dung chỉ vẽ phần
    /// tràn (K-4).
    Content(Step),
}

/// Bước kế tiếp của lớp có `Backdrop` ở giai đoạn mà `facts` mô tả (3.7). `facts.effects` là lề của `E*` như lớp thường.
pub(crate) fn decide_backdrop(facts: &LayerFacts) -> BackdropStep {
    if facts.opacity == OpacityClass::Zero {
        return BackdropStep::Cull;
    }
    // Có `Backdrop` thì không bao giờ làm phẳng (K-1), kể cả khi `E* = ∅`; lề 0 giữ nguyên mọi hộp.
    let step = decide(&LayerFacts {
        effects: Some(facts.effects.unwrap_or(Insets::ZERO)),
        ..*facts
    });
    match step {
        Step::Cull if composite_box(facts.shape, facts.clip, facts.target).is_some() => {
            BackdropStep::Slab
        }
        Step::Cull => BackdropStep::Cull,
        step => BackdropStep::Content(step),
    }
}

/// Phần tràn của ảnh nội dung `content` (hộp target) ra ngoài hộp ghép, trong `kd = K ∩ D` (3.4 pass 5): tối đa bốn
/// hộp rời nhau.
pub(crate) fn spill_strips(
    content: PixelBox,
    kd: PixelBox,
    shape: Option<PixelBox>,
) -> impl Iterator<Item = PixelBox> {
    let strips = match (content.intersect(kd), shape) {
        (None, _) => [None; 4],
        (Some(c), None) => [Some(c), None, None, None],
        (Some(c), Some(s)) => {
            // Trên, dưới trọn bề ngang; trái, phải ở khoảng giữa.
            let (top, bottom) = (s.y0.clamp(c.y0, c.y1), s.y1.clamp(c.y0, c.y1));
            let (left, right) = (s.x0.clamp(c.x0, c.x1), s.x1.clamp(c.x0, c.x1));
            [
                PixelBox::new(c.x0, c.y0, c.x1, top),
                PixelBox::new(c.x0, bottom, c.x1, c.y1),
                PixelBox::new(c.x0, top, left, bottom),
                PixelBox::new(right, top, c.x1, bottom),
            ]
        }
    };
    strips.into_iter().flatten()
}

/// Đầu vào của thang H-K.
#[derive(Debug, Clone, Copy)]
pub(crate) struct BackdropInput<'a> {
    /// `Ŝ`; `None`: hình ngoài vùng thấy, chỉ còn phần tràn của nội dung.
    pub(crate) shape: Option<PixelBox>,
    /// σ của backdrop (px).
    pub(crate) sigma_px: f32,
    /// Backdrop được thử chạy thật; `false`: đã lùi trước thang (F1, F2, F5).
    pub(crate) capture: bool,
    /// Target nội dung `T` và `E*`; `None`: tấm trơn.
    pub(crate) content: Option<(PixelBox, &'a [StepPx])>,
}

/// Kế hoạch được chọn cho một lớp backdrop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BackdropPlan {
    /// Phần backdrop chạy thật; `None`: lùi đặc, hoặc không có gì để phủ (`Ŝ = ∅`).
    pub(crate) backdrop: Option<BackdropLevel>,
    /// Phần nội dung; `None`: tấm trơn.
    pub(crate) content: Option<EffectPlan>,
    /// Byte target và byte uniform của cả lớp, gồm một ô ghép.
    pub(crate) demand: Demand,
    /// `effect_passes`.
    pub(crate) passes: u32,
    /// `effects_degraded`.
    pub(crate) degraded: u32,
    /// `effects_skipped`.
    pub(crate) skipped: u32,
}

/// Kết cục của thang H-K.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BackdropOutcome {
    /// Lớp vẽ được, có thể với tầng nền lùi đặc.
    Plan(BackdropPlan),
    /// Lùi cả lớp (F4).
    LayerFallback {
        /// `T` vượt giới hạn cạnh của device: tất định, không phải thiếu ngân sách.
        too_large: bool,
        /// `effects_skipped`: 1 cộng số hiệu ứng của lớp, kể cả backdrop khi `Ŝ ≠ ∅`.
        skipped: u32,
    },
}

/// Thang H-K (3.8): hạ độ phân giải trước (một nấc chung cho backdrop và `E*`), rồi backdrop lùi đặc và thang H-B cho
/// nội dung, cuối cùng lùi cả lớp. Trả kế hoạch đầu tiên mà `fits` nhận.
///
/// Nấc có target mờ vượt giới hạn cạnh bị bỏ mà không hỏi `fits` (tất định theo device, không phải thiếu ngân sách).
pub(crate) fn plan_backdrop_layer(
    input: &BackdropInput,
    limits: EffectLimits,
    mut fits: impl FnMut(Demand) -> bool,
) -> BackdropOutcome {
    let steps = input.content.map_or(&[][..], |(_, steps)| steps);
    let own = u32::from(input.shape.is_some());
    let fallback = |too_large| BackdropOutcome::LayerFallback {
        too_large,
        skipped: 1 + own + steps.len() as u32,
    };
    let size = match input.content {
        Some((t, _)) => match target_size(t, limits.max_dimension) {
            Some(size) => Some(size),
            None => return fallback(true),
        },
        None => None,
    };
    let assemble = |backdrop: Option<BackdropLevel>, content: Option<EffectPlan>| {
        let count = |own: fn(&BackdropLevel) -> u32, inner: fn(&EffectPlan) -> u32| {
            backdrop.as_ref().map_or(0, own) + content.as_ref().map_or(0, inner)
        };
        let passes = count(|b| b.passes, |c| c.passes);
        let gpu = content.as_ref().map_or(0, |c| c.demand.gpu);
        BackdropPlan {
            demand: Demand {
                gpu: gpu.saturating_add(backdrop.map_or(0, |b| b.bytes)),
                instance: u64::from(passes + 1) * limits.uniform_stride,
            },
            passes,
            degraded: count(|b| b.degraded, |c| c.degraded),
            skipped: count(|_| 0, |c| c.skipped) + if backdrop.is_none() { own } else { 0 },
            backdrop,
            content,
        }
    };

    if let Some(shape) = input.shape.filter(|_| input.capture) {
        let mut previous = None;
        for level in 0..=MAX_LEVEL {
            let backdrop = backdrop_level(shape, input.sigma_px, level, limits.format);
            let content = size.map(|size| plan_level(steps, steps.len(), level, size, limits));
            let divisors = (
                backdrop.divisor,
                content.as_ref().map(|c| c.divisors.clone()),
            );
            if previous.as_ref() == Some(&divisors) {
                break;
            }
            previous = Some(divisors);
            if backdrop.side > i64::from(limits.max_dimension) {
                continue;
            }
            let plan = assemble(Some(backdrop), content);
            if fits(plan.demand) {
                return BackdropOutcome::Plan(plan);
            }
        }
    }

    let Some((target, _)) = input.content else {
        let plan = assemble(None, None);
        return if fits(plan.demand) {
            BackdropOutcome::Plan(plan)
        } else {
            fallback(false)
        };
    };
    let with_slot = |d: Demand| Demand {
        instance: d.instance + limits.uniform_stride,
        ..d
    };
    match plan_effects(target, steps, limits, |d| fits(with_slot(d))) {
        EffectOutcome::Plan(content) => BackdropOutcome::Plan(assemble(None, Some(content))),
        EffectOutcome::LayerFallback { too_large, .. } => fallback(too_large),
    }
}
