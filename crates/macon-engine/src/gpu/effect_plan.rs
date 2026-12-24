//! Kế hoạch hiệu ứng của một lớp (WP-BLUR 3.4–3.6, bl4a), thuần CPU: chuỗi hiệu dụng `E*` ([`effective_chain`]), target
//! `T` ([`effect_target`]), byte và số pass theo bảng P-B, thang hạ H-B ([`plan_effects`]).
//!
//! Không wgpu, không cấp phát target: phép kiểm ngân sách do người gọi đưa vào. Lề lấy từ `gpu/effect_bounds.rs`, σ px và
//! bậc từ `gpu/blur_plan.rs`. Test so với mô hình độc lập `graphics/blur_ref.rs`. Pass của kế hoạch này do
//! `gpu/effect_passes.rs` dựng; người gọi là bộ vẽ lớp (`gpu/draw/layer.rs`).

use crate::damage::PixelBox;
use crate::geometry::Color;
use crate::graphics::effect::Effect;
use crate::resource::Demand;

use super::blur_plan;
use super::effect_bounds::{EffectStep, Insets, effect_chain_bounds};
use super::targets::book::{TargetDesc, TargetFormat};

#[cfg(test)]
mod tests;

/// Cạnh ô lưới hạ mẫu (px): `T` là bội của số này tính từ gốc neo, nên `T / d` nguyên ở mọi bậc `d`.
const GRID_PX: i64 = blur_plan::MAX_DIVISOR as i64;

/// Cỡ `EffectParams` (byte) theo luật bố trí uniform của WGSL (3.7, A.7 (1)).
pub(crate) const EFFECT_PARAMS_SIZE: u64 = 624;

/// Một bước của chuỗi hiệu dụng, ở pixel vật lý.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum StepPx {
    /// Làm mờ, `sigma >= SIGMA_IDENTITY_PX`.
    Blur {
        /// σ (px).
        sigma: f32,
    },
    /// Bóng đổ, alpha màu `> 0`.
    DropShadow {
        /// Độ dịch (px), đã kẹp (`blur_plan::offset_px`).
        offset: [f32; 2],
        /// σ (px); dưới `SIGMA_IDENTITY_PX` là bóng sắc (chỉ dịch).
        sigma: f32,
        /// Màu (sRGB, alpha thẳng).
        color: Color,
    },
}

impl StepPx {
    /// Bước của `effect` ở `scale`; `None` nếu là phép đồng nhất (Q-B8).
    fn new(effect: &Effect, scale: f32) -> Option<Self> {
        match *effect {
            Effect::Blur(blur) => {
                let sigma = blur_plan::sigma_px(blur.sigma, scale);
                (!blur_plan::is_identity(sigma)).then_some(Self::Blur { sigma })
            }
            Effect::DropShadow(shadow) => (shadow.color.a > 0.0).then(|| Self::DropShadow {
                offset: [shadow.offset.x, shadow.offset.y].map(|v| blur_plan::offset_px(v, scale)),
                sigma: blur_plan::sigma_px(shadow.sigma, scale),
                color: shadow.color,
            }),
        }
    }

    /// Bóng sắc: không mờ, không có bậc.
    pub(crate) fn is_sharp(&self) -> bool {
        match *self {
            Self::Blur { .. } => false,
            Self::DropShadow { sigma, .. } => blur_plan::is_identity(sigma),
        }
    }

    /// Bậc `d` khi hạ `level` nấc từ `Full` (3.3); bóng sắc luôn 1.
    fn divisor(&self, level: u32) -> u32 {
        match *self {
            _ if self.is_sharp() => 1,
            Self::Blur { sigma } | Self::DropShadow { sigma, .. } => {
                blur_plan::level_divisor(blur_plan::base_divisor(sigma), level)
            }
        }
    }

    /// Số pass ở bậc `d` (bảng P-B 3.5).
    fn passes(&self, d: u32) -> u32 {
        match self {
            Self::DropShadow { .. } if self.is_sharp() => 1,
            Self::Blur { .. } if d == 1 => 2,
            Self::DropShadow { .. } if d == 1 => 3,
            Self::Blur { .. } | Self::DropShadow { .. } => 4,
        }
    }
}

/// Chuỗi hiệu dụng `E*` của một lớp và tổng lề `ins` của nó. Rỗng: lớp theo D-L nguyên văn.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct EffectChain {
    /// Các bước không đồng nhất, theo thứ tự áp.
    pub(crate) steps: Vec<StepPx>,
    /// `ins` (3.4); không phụ thuộc bậc đang chạy.
    pub(crate) insets: Insets,
}

/// `E*` của danh sách `effects` ở `scale` (3.4, Q-B8): bỏ `Blur` có σ px dưới `SIGMA_IDENTITY_PX` và `DropShadow` có
/// alpha màu `<= 0`. Bước bị bỏ không có ảnh, lề, pass hay bộ đếm.
pub(crate) fn effective_chain(effects: &[Effect], scale: f32) -> EffectChain {
    let mut steps = Vec::new();
    let mut bounds = Vec::new();
    for effect in effects {
        let Some(step) = StepPx::new(effect, scale) else {
            continue;
        };
        steps.push(step);
        bounds.push(match *effect {
            Effect::Blur(blur) => EffectStep::Blur { sigma: blur.sigma },
            Effect::DropShadow(shadow) => EffectStep::DropShadow {
                offset: shadow.offset,
                sigma: shadow.sigma,
            },
        });
    }
    EffectChain {
        steps,
        insets: effect_chain_bounds(None, &bounds, scale).insets,
    }
}

/// Target `T = align8_a((V ⊕ ins) ∩ (KD ⊕ swap(ins)))` (3.4); `None` khi giao rỗng.
///
/// `v`: vùng nội dung `V` (hoặc `V'`) của D-B; `kd`: clip tổ tiên giao đích. `T` có thể ra ngoài `kd`: phần đó được tính
/// rồi bị scissor cắt khi ghép. Lưới neo ở `anchor` (Q-B10) nên dịch lớp nguyên pixel dịch `T` đúng bấy nhiêu.
pub(crate) fn effect_target(
    v: PixelBox,
    kd: PixelBox,
    insets: Insets,
    anchor: (i64, i64),
) -> Option<PixelBox> {
    let t = insets.grow(v).intersect(insets.swapped().grow(kd))?;
    // Chỉ phần dư của neo có nghĩa; lấy trước để neo ở xa không làm tràn.
    let (ax, ay) = (anchor.0.rem_euclid(GRID_PX), anchor.1.rem_euclid(GRID_PX));
    let down = |v: i64, a: i64| v - (v - a).rem_euclid(GRID_PX);
    let up = |v: i64, a: i64| v + (a - v).rem_euclid(GRID_PX);
    PixelBox::new(down(t.x0, ax), down(t.y0, ay), up(t.x1, ax), up(t.y1, ay))
}

/// Stride ô uniform của một pass (3.7): bội nhỏ nhất của `alignment` không dưới [`EFFECT_PARAMS_SIZE`].
pub(crate) fn uniform_stride(alignment: u32) -> u64 {
    EFFECT_PARAMS_SIZE.next_multiple_of(u64::from(alignment))
}

/// Giới hạn của device mà kế hoạch cần.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EffectLimits {
    /// `max_texture_dimension_2d`.
    pub(crate) max_dimension: u32,
    /// Stride ô uniform ([`uniform_stride`]).
    pub(crate) uniform_stride: u64,
    /// Định dạng của mọi target hiệu ứng: định dạng đích của bộ vẽ (C-B7).
    pub(crate) format: TargetFormat,
}

/// Kế hoạch `P(m, k)` được chọn (3.6): `m = divisors.len()` bước đầu của `E*` chạy, các bước sau bị bỏ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EffectPlan {
    /// Nấc hạ `k`; 0 là `Full`.
    pub(crate) level: u32,
    /// Bậc `d` của từng bước còn chạy.
    pub(crate) divisors: Vec<u32>,
    /// Byte target (`C` và `EffectTransient`) và byte uniform.
    pub(crate) demand: Demand,
    /// `effect_passes`; bộ vẽ đếm pass đã encode, chỉ test đọc trường này.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) passes: u32,
    /// `effects_degraded`: tổng số nấc thật đã hạ.
    pub(crate) degraded: u32,
    /// `effects_skipped`: số bước bị bỏ.
    pub(crate) skipped: u32,
}

/// Kết cục của thang H-B.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum EffectOutcome {
    /// Lớp có target.
    Plan(EffectPlan),
    /// Lùi cả lớp.
    LayerFallback {
        /// `T` vượt giới hạn cạnh của device: tất định, không phải thiếu ngân sách (không thử lại, 3.10).
        too_large: bool,
        /// `effects_skipped`: `1 + n`; bộ vẽ đếm ở `Gpu::layer_fallback`, chỉ test đọc trường này.
        #[cfg_attr(not(test), allow(dead_code))]
        skipped: u32,
    },
}

/// Thang H-B (3.6): giữ nhiều bước nhất, rồi hạ ít nấc nhất, sao cho `fits` nhận nhu cầu; bỏ bước từ CUỐI danh sách.
///
/// `target` là `T`. Nhu cầu không đơn điệu theo nấc (hạ bậc bớt byte target nhưng có thể thêm pass), nên thử lần lượt
/// mọi nấc. `fits` có thể có tác dụng phụ (thả mục rảnh); không gọi lại cho hai nấc cùng bậc.
pub(crate) fn plan_effects(
    target: PixelBox,
    steps: &[StepPx],
    limits: EffectLimits,
    mut fits: impl FnMut(Demand) -> bool,
) -> EffectOutcome {
    let fallback = |too_large| EffectOutcome::LayerFallback {
        too_large,
        skipped: 1 + steps.len() as u32,
    };
    let Some(size) = target_size(target, limits.max_dimension) else {
        return fallback(true);
    };
    for running in (0..=steps.len()).rev() {
        let mut previous = None;
        for level in 0..=blur_plan::MAX_DIVISOR.ilog2() {
            let plan = plan_level(steps, running, level, size, limits);
            if previous.as_ref() == Some(&plan.divisors) {
                break;
            }
            if fits(plan.demand) {
                return EffectOutcome::Plan(plan);
            }
            previous = Some(plan.divisors);
        }
    }
    fallback(false)
}

/// Cỡ texture của hộp `target`; `None` khi có cạnh vượt `max_dimension`.
pub(crate) fn target_size(target: PixelBox, max_dimension: u32) -> Option<(u32, u32)> {
    let side = |length: i64| u32::try_from(length).ok().filter(|v| *v <= max_dimension);
    Some((side(target.x1 - target.x0)?, side(target.y1 - target.y0)?))
}

/// Kế hoạch `P(m, k)` (3.6): `running` bước đầu của `steps` chạy ở nấc `level`, trên target cỡ `size`.
pub(crate) fn plan_level(
    steps: &[StepPx],
    running: usize,
    level: u32,
    size: (u32, u32),
    limits: EffectLimits,
) -> EffectPlan {
    let steps_run = &steps[..running];
    let divisors: Vec<u32> = steps_run.iter().map(|s| s.divisor(level)).collect();
    let with_divisors = || steps_run.iter().zip(&divisors);
    let passes = with_divisors().map(|(s, &d)| s.passes(d)).sum();
    EffectPlan {
        level,
        demand: Demand {
            gpu: target_bytes(steps_run, &divisors, size, limits.format),
            instance: u64::from(passes) * limits.uniform_stride,
        },
        passes,
        degraded: with_divisors()
            .map(|(s, d)| (d / s.divisor(0)).ilog2())
            .sum(),
        skipped: (steps.len() - running) as u32,
        divisors,
    }
}

/// Target trung gian của một lớp (3.5), dùng chung cho mọi bước. `T` là mô tả target khi tính, tham chiếu trong kế hoạch
/// khi lập pass.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct EffectTargets<T> {
    /// Ảnh kia của cặp luân phiên với target nội dung `C`, cỡ `T`.
    pub(crate) x: Option<T>,
    /// Bóng mờ ở `d = 1`, cỡ `T`.
    pub(crate) z: Option<T>,
    /// Cặp `L1_d`, `L2_d` cỡ `T / d` cho mỗi bậc `d > 1` có mặt.
    pub(crate) low: Vec<(u32, [T; 2])>,
}

impl<T: Copy> EffectTargets<T> {
    /// Đổi từng target bằng `f`, theo thứ tự `X`, `Z`, rồi từng cặp bậc; dừng ở lỗi đầu.
    pub(crate) fn try_map<U, E>(
        &self,
        mut f: impl FnMut(T) -> Result<U, E>,
    ) -> Result<EffectTargets<U>, E> {
        Ok(EffectTargets {
            x: self.x.map(&mut f).transpose()?,
            z: self.z.map(&mut f).transpose()?,
            low: self
                .low
                .iter()
                .map(|&(d, [a, b])| Ok((d, [f(a)?, f(b)?])))
                .collect::<Result<_, E>>()?,
        })
    }
}

/// Target mà các bước `steps` ở bậc `divisors` cần, ngoài `C`. Nguồn duy nhất của byte ngân sách và của target được cấp.
pub(crate) fn effect_targets(
    steps: &[StepPx],
    divisors: &[u32],
    size: (u32, u32),
    format: TargetFormat,
) -> EffectTargets<TargetDesc> {
    // Cùng mô tả với target viewport và lớp, nên ô rảnh của pool dùng lại được.
    let at = |d: u32| TargetDesc::viewport((size.0 / d, size.1 / d), format);
    let (mut x, mut z) = (false, false);
    for (step, &d) in steps.iter().zip(divisors) {
        match step {
            StepPx::Blur { .. } => x |= d == 1,
            StepPx::DropShadow { .. } => {
                x = true;
                z |= d == 1 && !step.is_sharp();
            }
        }
    }
    EffectTargets {
        x: x.then(|| at(1)),
        z: z.then(|| at(1)),
        low: blur_plan::DIVISORS
            .into_iter()
            .filter(|d| *d > 1 && divisors.contains(d))
            .map(|d| (d, [at(d); 2]))
            .collect(),
    }
}

/// Byte target của lớp (3.5): `C` và mọi target của [`effect_targets`].
fn target_bytes(steps: &[StepPx], divisors: &[u32], size: (u32, u32), format: TargetFormat) -> u64 {
    let targets = effect_targets(steps, divisors, size, format);
    std::iter::once(TargetDesc::viewport(size, format))
        .chain(targets.x)
        .chain(targets.z)
        .chain(targets.low.into_iter().flat_map(|(_, pair)| pair))
        .fold(0, |sum, desc| sum.saturating_add(desc.bytes()))
}
