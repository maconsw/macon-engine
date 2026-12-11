//! Kết quả của MỘT khung vẽ, thống nhất cho đường cửa sổ và đường offscreen. Chỉ chứa phép ánh xạ
//! thuần (không gọi GPU) để test trực tiếp; nơi vẽ ở `gpu/surface.rs` và `offscreen.rs`.

use super::recovery::recovery_after;
use crate::error::Error;

/// Vì sao khung cần được vẽ lại.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum RetryReason {
    /// Atlas glyph vừa đầy và bị xoá: vẽ lại để nạp lại glyph còn thiếu.
    AtlasReset,
    /// Bề mặt mất hoặc lỗi thời và đã được cấu hình lại.
    SurfaceReconfigured,
    /// Hết thời gian chờ khung từ bề mặt.
    SurfaceTimeout,
}

/// Kết quả MỘT khung vẽ ở đường cửa sổ, báo cho ứng dụng bằng `PlatformEvent::Frame`.
///
/// Sự kiện `Frame` không tự gây khung mới: ứng dụng KHÔNG được vẽ lại vô điều kiện mỗi lần nhận nó
/// (sẽ thành vòng lặp vô tận do chính ứng dụng tạo ra).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum FrameOutcome {
    /// Khung xong. `presented = false` khi cửa sổ bị che hoặc có kích thước 0 (không phải lỗi).
    Success {
        /// Khung có được đưa ra màn hình không.
        presented: bool,
    },
    /// Cần vẽ lại (có giới hạn thử lại: `MAX_FRAME_RETRIES`, atlas một lần).
    NeedsRetry(RetryReason),
    /// Bỏ phần vượt ngân sách, atlas không đủ chỗ hoặc GPU hết bộ nhớ; số bị bỏ nằm ở `Diagnostics`.
    ResourceExhausted,
    /// Lỗi validation/thiết bị hoặc bề mặt hỏng liên tục tới hết giới hạn thử lại. Mất device (device
    /// lost): engine chỉ báo, KHÔNG tự tạo lại device và không quay vòng thử lại; ứng dụng tự quyết.
    GpuError(Error),
}

impl FrameOutcome {
    /// Cần yêu cầu vẽ lại khung nữa.
    pub(crate) fn wants_redraw(&self) -> bool {
        matches!(self, Self::NeedsRetry(_))
    }

    /// Có báo cho ứng dụng bằng `PlatformEvent::Frame` không: mọi kết quả trừ khung đã present bình thường.
    pub(crate) fn should_report(&self) -> bool {
        !matches!(self, Self::Success { presented: true })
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
        _ => FrameOutcome::GpuError(Error::Surface(format!(
            "surface unusable after {failures_before} failed frames: {}",
            surface_failure_name(result)
        ))),
    }
}

fn surface_failure_name(result: &wgpu::CurrentSurfaceTexture) -> &'static str {
    use wgpu::CurrentSurfaceTexture as T;
    match result {
        T::Lost => "lost",
        T::Outdated => "outdated",
        T::Timeout => "timeout",
        T::Validation => "validation error",
        _ => "unavailable",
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

/// Kết quả khung cửa sổ sau khi vẽ, tính cả sức khoẻ thiết bị: mất device (`lost`) thắng mọi thứ và không
/// thử lại; hết bộ nhớ GPU (`out_of_memory`, từ scope đồng bộ quanh phần vẽ) là `ResourceExhausted`, không
/// thử lại; còn lại như `drawn_outcome`.
pub(crate) fn frame_after_draw(
    lost: Option<&str>,
    out_of_memory: bool,
    retry: bool,
    overflowed: bool,
    over_budget_dropped: u64,
) -> FrameOutcome {
    if let Some(reason) = lost {
        FrameOutcome::GpuError(Error::Device(format!("GPU device lost: {reason}")))
    } else if out_of_memory {
        FrameOutcome::ResourceExhausted
    } else {
        drawn_outcome(retry, overflowed, over_budget_dropped)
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
        FrameOutcome::GpuError(e) => Err(e),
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
        assert!(matches!(
            surface_failure_outcome(&T::Timeout, MAX_FRAME_RETRIES),
            FrameOutcome::GpuError(_)
        ));
        assert!(matches!(
            surface_failure_outcome(&T::Lost, MAX_FRAME_RETRIES),
            FrameOutcome::GpuError(_)
        ));
    }

    #[test]
    fn occluded_is_success_not_presented_and_validation_is_error() {
        assert_eq!(
            surface_failure_outcome(&T::Occluded, 0),
            FrameOutcome::Success { presented: false }
        );
        assert!(matches!(
            surface_failure_outcome(&T::Validation, 0),
            FrameOutcome::GpuError(_)
        ));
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
        assert!(!FrameOutcome::GpuError(Error::Device("x".into())).wants_redraw());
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

    #[test]
    fn only_non_presented_or_failed_frames_are_reported() {
        assert!(!FrameOutcome::Success { presented: true }.should_report());
        assert!(FrameOutcome::Success { presented: false }.should_report());
        assert!(FrameOutcome::NeedsRetry(RetryReason::SurfaceTimeout).should_report());
        assert!(FrameOutcome::ResourceExhausted.should_report());
        assert!(FrameOutcome::GpuError(Error::Device("lost".into())).should_report());
    }

    #[test]
    fn offscreen_passes_gpu_error_through() {
        let e = Error::Device("device lost".into());
        assert_eq!(
            offscreen_result(FrameOutcome::GpuError(e.clone()), 0),
            Err(e)
        );
    }

    #[test]
    fn device_lost_beats_everything_and_never_retries() {
        let out = frame_after_draw(Some("gone"), true, true, true, 9);
        assert!(matches!(out, FrameOutcome::GpuError(Error::Device(ref m)) if m.contains("gone")));
        assert!(!out.wants_redraw());
    }

    #[test]
    fn out_of_memory_is_resource_exhausted_not_a_retry() {
        let out = frame_after_draw(None, true, true, false, 0);
        assert_eq!(out, FrameOutcome::ResourceExhausted);
        assert!(!out.wants_redraw());
    }

    #[test]
    fn no_oom_and_not_lost_falls_back_to_drawn_outcome() {
        assert_eq!(
            frame_after_draw(None, false, false, false, 0),
            FrameOutcome::Success { presented: true }
        );
        assert_eq!(
            frame_after_draw(None, false, true, true, 0),
            FrameOutcome::NeedsRetry(RetryReason::AtlasReset)
        );
    }
}
