//! Kết quả của MỘT khung vẽ, thống nhất cho đường cửa sổ và đường offscreen. Chỉ chứa phép ánh xạ
//! thuần (không gọi GPU) để test trực tiếp; nơi vẽ ở `gpu/surface.rs` và `offscreen.rs`.

use super::recovery::recovery_after;
use crate::error::Error;

/// Vì sao khung cần được vẽ lại.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub(crate) enum RetryReason {
    /// Atlas glyph vừa đầy và bị xoá: vẽ lại để nạp lại glyph còn thiếu.
    AtlasReset,
    /// Bề mặt mất hoặc lỗi thời và đã được cấu hình lại.
    SurfaceReconfigured,
    /// Hết thời gian chờ khung từ bề mặt.
    SurfaceTimeout,
}

/// Kết quả một khung.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub(crate) enum FrameOutcome {
    /// Khung xong. `presented = false` khi cửa sổ bị che hoặc có kích thước 0 (không phải lỗi).
    Success { presented: bool },
    /// Cần vẽ lại (có giới hạn thử lại: `MAX_FRAME_RETRIES`, atlas một lần).
    NeedsRetry(RetryReason),
    /// Bỏ phần vượt ngân sách hoặc atlas không đủ chỗ; chi tiết lấy từ `Diagnostics`.
    ResourceExhausted,
    /// Lỗi validation hoặc bề mặt hỏng liên tục tới hết giới hạn thử lại.
    GpuError,
}

impl FrameOutcome {
    /// Cần yêu cầu vẽ lại khung nữa.
    pub(crate) fn wants_redraw(self) -> bool {
        matches!(self, Self::NeedsRetry(_))
    }
}

/// Kết quả khi không lấy được texture của bề mặt; `failures_before` là số lần thất bại liên tiếp trước
/// lần này. Hết giới hạn thử lại thì `GpuError` (bề mặt hỏng liên tục). Bị che là không lỗi.
pub(crate) fn surface_failure_outcome(
    result: &wgpu::CurrentSurfaceTexture,
    failures_before: u32,
) -> FrameOutcome {
    use wgpu::CurrentSurfaceTexture as T;
    let redraw = recovery_after(result, failures_before).redraw;
    match result {
        T::Success(_) | T::Suboptimal(_) => FrameOutcome::Success { presented: true },
        T::Occluded => FrameOutcome::Success { presented: false },
        T::Lost | T::Outdated if redraw => {
            FrameOutcome::NeedsRetry(RetryReason::SurfaceReconfigured)
        }
        T::Timeout if redraw => FrameOutcome::NeedsRetry(RetryReason::SurfaceTimeout),
        _ => FrameOutcome::GpuError,
    }
}

/// Kết quả của khung đã vẽ xong: `retry` = atlas vừa đầy và còn được vẽ lại, `overflowed` = atlas vẫn
/// thiếu chỗ sau khung này, `over_budget_dropped` = số mục bị bỏ riêng vì ngân sách trong khung.
pub(crate) fn drawn_outcome(
    retry: bool,
    overflowed: bool,
    over_budget_dropped: u64,
) -> FrameOutcome {
    if retry {
        FrameOutcome::NeedsRetry(RetryReason::AtlasReset)
    } else if overflowed || over_budget_dropped > 0 {
        FrameOutcome::ResourceExhausted
    } else {
        FrameOutcome::Success { presented: true }
    }
}

/// Đổi kết quả khung offscreen (sau lần vẽ lại duy nhất) thành `Result`, giữ nguyên lỗi như trước:
/// bỏ phần vượt ngân sách là `Error::Budget`; atlas không đủ chỗ hoặc lỗi GPU là `Error::Device`.
pub(crate) fn offscreen_result(
    outcome: FrameOutcome,
    over_budget_dropped: u64,
) -> Result<(), Error> {
    match outcome {
        FrameOutcome::Success { .. } => Ok(()),
        FrameOutcome::ResourceExhausted if over_budget_dropped > 0 => Err(Error::Budget(format!(
            "{over_budget_dropped} primitives/glyphs/viewports dropped: scene exceeds the resource budget"
        ))),
        FrameOutcome::ResourceExhausted => {
            Err(Error::Device("glyph atlas too small for this scene".into()))
        }
        FrameOutcome::NeedsRetry(_) => Err(Error::Device("frame still needs a retry".into())),
        FrameOutcome::GpuError => Err(Error::Device("GPU error while drawing the frame".into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu::recovery::MAX_FRAME_RETRIES;
    use wgpu::CurrentSurfaceTexture as T;

    #[test]
    fn lost_and_outdated_retry_after_reconfigure() {
        for t in [T::Lost, T::Outdated] {
            assert_eq!(
                surface_failure_outcome(&t, 0),
                FrameOutcome::NeedsRetry(RetryReason::SurfaceReconfigured)
            );
        }
    }

    #[test]
    fn timeout_retries_then_gives_up() {
        assert_eq!(
            surface_failure_outcome(&T::Timeout, MAX_FRAME_RETRIES - 1),
            FrameOutcome::NeedsRetry(RetryReason::SurfaceTimeout)
        );
        assert_eq!(
            surface_failure_outcome(&T::Timeout, MAX_FRAME_RETRIES),
            FrameOutcome::GpuError
        );
        assert_eq!(
            surface_failure_outcome(&T::Lost, MAX_FRAME_RETRIES),
            FrameOutcome::GpuError
        );
    }

    #[test]
    fn occluded_is_success_not_presented_and_validation_is_error() {
        assert_eq!(
            surface_failure_outcome(&T::Occluded, 0),
            FrameOutcome::Success { presented: false }
        );
        assert_eq!(
            surface_failure_outcome(&T::Validation, 0),
            FrameOutcome::GpuError
        );
    }

    #[test]
    fn drawn_outcome_priorities() {
        assert_eq!(
            drawn_outcome(false, false, 0),
            FrameOutcome::Success { presented: true }
        );
        assert_eq!(
            drawn_outcome(true, true, 5),
            FrameOutcome::NeedsRetry(RetryReason::AtlasReset)
        );
        assert_eq!(
            drawn_outcome(false, true, 0),
            FrameOutcome::ResourceExhausted
        );
        assert_eq!(
            drawn_outcome(false, false, 3),
            FrameOutcome::ResourceExhausted
        );
    }

    #[test]
    fn only_retry_wants_redraw() {
        assert!(FrameOutcome::NeedsRetry(RetryReason::AtlasReset).wants_redraw());
        assert!(!FrameOutcome::ResourceExhausted.wants_redraw());
        assert!(!FrameOutcome::GpuError.wants_redraw());
        assert!(!FrameOutcome::Success { presented: false }.wants_redraw());
    }

    #[test]
    fn offscreen_mapping_keeps_error_kinds() {
        assert!(offscreen_result(FrameOutcome::Success { presented: true }, 0).is_ok());
        assert!(matches!(
            offscreen_result(FrameOutcome::ResourceExhausted, 12),
            Err(Error::Budget(m)) if m.starts_with("12 primitives")
        ));
        assert!(matches!(
            offscreen_result(FrameOutcome::ResourceExhausted, 0),
            Err(Error::Device(_))
        ));
    }
}
