//! Pass hiệu ứng của một lớp trong kế hoạch khung (WP-BLUR 3.5, bảng P-B): từ các bước đã chọn bậc (`effect_plan`) và
//! target đã khai tới danh sách `PassWork::Effect`. Thuần dữ liệu; `FramePlan::validate` kiểm như pass vẽ.
//!
//! Bộ vẽ encode được các pass này (`gpu/effect_draw.rs`); chưa có bộ dựng gọi (bl5 cấp target và ghép ảnh cuối vào cha).

#![cfg_attr(not(test), allow(dead_code))]

use super::clip::PixelRect;
use super::effect_plan::{EffectTargets, StepPx};
use super::plan::{
    EffectPass, EffectPassKind, FramePlan, Load, PassDesc, PassGroup, PassWork, Store, TargetRef,
};

#[cfg(test)]
mod tests;

/// Thêm vào `plan` các pass của `steps` (tiền tố còn chạy của `E*`) ở bậc `divisors`, trên ảnh nội dung `content` cỡ
/// `size`; trả target giữ ảnh cuối để cha ghép (`content` hoặc `X`, bóng đổi vai hai ảnh). `next_slot` là ô uniform kế
/// tiếp của khung, tăng một mỗi pass.
///
/// `targets` khai theo `effect_plan::effect_targets` của cùng `steps`, `divisors`; thiếu target là lỗi lập trình
/// (`debug_assert!`, bản release bỏ bước đó).
pub(crate) fn push_effect_passes(
    plan: &mut FramePlan,
    steps: &[StepPx],
    divisors: &[u32],
    size: (u32, u32),
    content: TargetRef,
    targets: &EffectTargets<TargetRef>,
    next_slot: &mut u32,
) -> TargetRef {
    use EffectPassKind::{Down, H, Merge, Up, V};
    let mut current = content;
    let mut other = targets.x;
    for (effect, &d) in steps.iter().zip(divisors) {
        let mut push = |kind, reads: Vec<TargetRef>, target, scale: u32| {
            plan.push(PassDesc {
                target,
                load: Load::Clear([0.0; 4]),
                store: Store::Store,
                resolve_to: None,
                depth: None,
                region: PixelRect::full((size.0 / scale, size.1 / scale)),
                reads,
                work: PassWork::Effect(EffectPass {
                    kind,
                    effect: *effect,
                    divisor: d,
                    uniform_slot: *next_slot,
                }),
                group: PassGroup::Effect,
            });
            *next_slot += 1;
        };
        let low = targets.low.iter().find(|(at, _)| *at == d).map(|t| t.1);
        // Ảnh bóng cho `Merge`; `None` ở bước `Blur`.
        let shadow = match (effect, d, low) {
            (StepPx::DropShadow { .. }, _, _) if effect.is_sharp() => Some(current),
            (_, 1, _) => {
                let (Some(other), z) = (other, targets.z) else {
                    debug_assert!(false, "thiếu target X cho {effect:?}");
                    continue;
                };
                match (effect, z) {
                    (StepPx::Blur { .. }, _) => {
                        push(H, vec![current], other, 1);
                        push(V, vec![other], current, 1);
                        None
                    }
                    (StepPx::DropShadow { .. }, Some(z)) => {
                        push(H, vec![current], other, 1);
                        push(V, vec![other], z, 1);
                        Some(z)
                    }
                    (StepPx::DropShadow { .. }, None) => {
                        debug_assert!(false, "thiếu target Z cho {effect:?}");
                        continue;
                    }
                }
            }
            (_, _, Some([first, second])) => {
                push(Down, vec![current], first, d);
                push(H, vec![first], second, d);
                push(V, vec![second], first, d);
                match effect {
                    StepPx::Blur { .. } => {
                        push(Up, vec![first], current, 1);
                        None
                    }
                    StepPx::DropShadow { .. } => Some(first),
                }
            }
            (_, _, None) => {
                debug_assert!(false, "thiếu cặp target bậc {d} cho {effect:?}");
                continue;
            }
        };
        if let Some(shadow) = shadow {
            let Some(into) = other else {
                debug_assert!(false, "thiếu target X cho {effect:?}");
                continue;
            };
            push(Merge, vec![current, shadow], into, 1);
            other = Some(current);
            current = into;
        }
    }
    current
}
