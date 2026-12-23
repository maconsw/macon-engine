//! Kết quả của MỘT khung vẽ, thống nhất cho đường cửa sổ và đường offscreen. Chỉ chứa phép ánh xạ
//! thuần (không gọi GPU) để test trực tiếp; nơi vẽ ở `gpu/surface.rs` và `offscreen.rs`.

use super::recovery::recovery_after;
use crate::error::Error;
use crate::profile::FrameAttemptOutcome;
use crate::runtime::frame::{FrameOutcome, RetryReason};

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

/// Kết quả lần thử (profiler, QĐ-14.1) khi KHÔNG lấy được texture của bề mặt. Giữ nguyên tên kể cả khi
/// đã hết lượt thử lại (`FrameOutcome::GpuError`): công cụ cần biết bề mặt mất hay lỗi thời, không chỉ
/// "lỗi". Device mất hoặc error scope báo lỗi trong cùng bước thì người gọi (`Renderer::render`) đổi
/// thành `Failed`.
pub(crate) fn surface_attempt_outcome(result: &wgpu::CurrentSurfaceTexture) -> FrameAttemptOutcome {
    use wgpu::CurrentSurfaceTexture as T;
    match result {
        T::Lost => FrameAttemptOutcome::SurfaceLost,
        T::Outdated => FrameAttemptOutcome::SurfaceOutdated,
        T::Timeout => FrameAttemptOutcome::SurfaceTimeout,
        T::Occluded => FrameAttemptOutcome::SkippedHidden,
        _ => FrameAttemptOutcome::Failed,
    }
}

/// Kết quả lần thử (profiler) khi ĐÃ gọi present: `outcome` là kết quả cuối báo cho app (sau khi gộp lỗi
/// hoãn của resize).
pub(crate) fn presented_attempt_outcome(outcome: &FrameOutcome) -> FrameAttemptOutcome {
    match outcome {
        FrameOutcome::NeedsRetry(_) => FrameAttemptOutcome::PresentedNeedsRetry,
        FrameOutcome::GpuError(_) | FrameOutcome::ResourceExhausted => {
            FrameAttemptOutcome::PresentedWithError
        }
        FrameOutcome::Success { .. } => FrameAttemptOutcome::Presented,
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

/// Mọi thứ cần để quyết định kết quả một khung cửa sổ đã vẽ.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct DrawReport<'a> {
    /// Lý do mất device (nếu đã mất).
    pub(crate) lost: Option<&'a str>,
    /// Scope bắt được GPU hết bộ nhớ trong khung.
    pub(crate) out_of_memory: bool,
    /// Scope (hoặc lưới uncaptured) bắt được lỗi validation trong khung.
    pub(crate) validation: Option<&'a str>,
    /// Phần giữ cố định đã vượt hạn GPU (kể cả khung rỗng).
    pub(crate) held_over_budget: bool,
    /// Atlas vừa đầy và còn được vẽ lại.
    pub(crate) retry: bool,
    /// Atlas vẫn thiếu chỗ sau khung này.
    pub(crate) overflowed: bool,
    /// Số mục bị bỏ riêng vì ngân sách trong khung.
    pub(crate) over_budget_dropped: u64,
}

/// Kết quả khung cửa sổ sau khi vẽ, tính cả sức khoẻ thiết bị. Thứ tự ưu tiên: mất device > hết bộ nhớ GPU >
/// lỗi validation > vượt ngân sách giữ cố định > như `drawn_outcome`. Hết bộ nhớ đứng trước validation vì tài nguyên
/// không tạo được làm lệnh dùng nó lỗi validation theo. Mất device, validation, hết bộ nhớ và vượt ngân sách không
/// bao giờ thử lại.
pub(crate) fn frame_after_draw(report: DrawReport<'_>) -> FrameOutcome {
    if let Some(reason) = report.lost {
        FrameOutcome::GpuError(Error::DeviceLost(reason.to_owned()))
    } else if report.out_of_memory {
        FrameOutcome::ResourceExhausted
    } else if let Some(message) = report.validation {
        FrameOutcome::GpuError(Error::Device(format!("GPU validation error: {message}")))
    } else if report.held_over_budget {
        FrameOutcome::ResourceExhausted
    } else {
        drawn_outcome(report.retry, report.overflowed, report.over_budget_dropped)
    }
}

/// Đổi kết quả khung offscreen (sau lần vẽ lại duy nhất) thành `Result`, giữ nguyên lỗi như trước:
/// bỏ phần vượt ngân sách là `Error::Budget`; atlas không đủ chỗ là `Error::Device`; lỗi GPU giữ
/// nguyên loại của nó.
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
        for e in [
            Error::Device("validation".into()),
            Error::DeviceLost("gone".into()),
        ] {
            assert_eq!(
                offscreen_result(FrameOutcome::GpuError(e.clone()), 0),
                Err(e)
            );
        }
    }

    #[test]
    fn surface_failures_map_to_their_attempt_outcome() {
        use FrameAttemptOutcome as A;
        for (result, want) in [
            (T::Lost, A::SurfaceLost),
            (T::Outdated, A::SurfaceOutdated),
            (T::Timeout, A::SurfaceTimeout),
            (T::Occluded, A::SkippedHidden),
            (T::Validation, A::Failed),
        ] {
            assert_eq!(surface_attempt_outcome(&result), want);
            assert!(!want.presented());
        }
    }

    #[test]
    fn presented_frames_keep_a_present_id_whatever_the_error() {
        use FrameAttemptOutcome as A;
        for (outcome, want) in [
            (FrameOutcome::Success { presented: true }, A::Presented),
            (
                FrameOutcome::NeedsRetry(RetryReason::AtlasReset),
                A::PresentedNeedsRetry,
            ),
            (FrameOutcome::ResourceExhausted, A::PresentedWithError),
            (
                FrameOutcome::GpuError(Error::Device("x".into())),
                A::PresentedWithError,
            ),
        ] {
            let got = presented_attempt_outcome(&outcome);
            assert_eq!(got, want);
            assert!(got.presented());
        }
    }

    fn clean<'a>() -> DrawReport<'a> {
        DrawReport::default()
    }

    #[test]
    fn device_lost_beats_everything_and_never_retries() {
        let out = frame_after_draw(DrawReport {
            lost: Some("gone"),
            out_of_memory: true,
            validation: Some("bad"),
            held_over_budget: true,
            retry: true,
            overflowed: true,
            over_budget_dropped: 9,
        });
        assert!(matches!(out, FrameOutcome::GpuError(Error::DeviceLost(ref m)) if m == "gone"));
        assert!(!out.wants_redraw());
    }

    /// P1-a: lỗi validation chỉ in stderr trước đây vẫn cho `Success`; giờ là `GpuError`.
    #[test]
    fn validation_error_is_a_gpu_error_not_success() {
        let out = frame_after_draw(DrawReport {
            validation: Some("texture too big"),
            ..clean()
        });
        assert!(
            matches!(out, FrameOutcome::GpuError(Error::Device(ref m)) if m.contains("validation") && m.contains("texture too big")),
            "{out:?}"
        );
        assert!(!out.wants_redraw());
    }

    /// Tài nguyên không tạo được vì hết bộ nhớ kéo theo lỗi validation ở lệnh dùng nó: báo nguyên nhân.
    #[test]
    fn out_of_memory_beats_the_validation_error_it_causes() {
        let out = frame_after_draw(DrawReport {
            validation: Some("x"),
            out_of_memory: true,
            ..clean()
        });
        assert_eq!(out, FrameOutcome::ResourceExhausted);
    }

    #[test]
    fn out_of_memory_is_resource_exhausted_not_a_retry() {
        let out = frame_after_draw(DrawReport {
            out_of_memory: true,
            retry: true,
            ..clean()
        });
        assert_eq!(out, FrameOutcome::ResourceExhausted);
        assert!(!out.wants_redraw());
    }

    /// P1-c: ngân sách GPU đã vượt dù khung rỗng (không bỏ gì) vẫn phải báo, không `Success`.
    #[test]
    fn empty_frame_over_the_gpu_budget_is_resource_exhausted() {
        let out = frame_after_draw(DrawReport {
            held_over_budget: true,
            over_budget_dropped: 0,
            ..clean()
        });
        assert_eq!(out, FrameOutcome::ResourceExhausted);
    }

    #[test]
    fn no_errors_falls_back_to_drawn_outcome() {
        assert_eq!(
            frame_after_draw(clean()),
            FrameOutcome::Success { presented: true }
        );
        assert_eq!(
            frame_after_draw(DrawReport {
                retry: true,
                overflowed: true,
                ..clean()
            }),
            FrameOutcome::NeedsRetry(RetryReason::AtlasReset)
        );
    }
}
