//! Phục hồi khi không lấy được khung từ bề mặt, và giới hạn vẽ lại (bề mặt, atlas glyph).

/// Cần xử lý gì với kết quả lấy texture của bề mặt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FrameStatus {
    /// Có khung để vẽ.
    Ready,
    /// Bề mặt mất: tạo lại từ cửa sổ, cấu hình rồi vẽ lại (wgpu đòi vậy, cấu hình lại bề mặt cũ không đủ).
    Recreate,
    /// Bề mặt lỗi thời: cấu hình lại rồi vẽ lại.
    Reconfigure,
    /// Hết thời gian chờ khung: thử lại.
    Retry,
    /// Bị che hoặc lỗi validation: bỏ khung này, không thử lại (tránh vòng lặp quay; cửa sổ hiện lại
    /// sẽ phát sự kiện vẽ).
    Drop,
}

fn frame_status(result: &wgpu::CurrentSurfaceTexture) -> FrameStatus {
    match result {
        wgpu::CurrentSurfaceTexture::Success(_) | wgpu::CurrentSurfaceTexture::Suboptimal(_) => {
            FrameStatus::Ready
        }
        wgpu::CurrentSurfaceTexture::Lost => FrameStatus::Recreate,
        wgpu::CurrentSurfaceTexture::Outdated => FrameStatus::Reconfigure,
        wgpu::CurrentSurfaceTexture::Timeout => FrameStatus::Retry,
        _ => FrameStatus::Drop,
    }
}

/// Số lần vẽ lại liên tiếp tối đa sau khi mất khung (tránh vòng lặp vô tận khi bề mặt hỏng hẳn).
pub(crate) const MAX_FRAME_RETRIES: u32 = 3;

/// Việc phải làm sau khi lấy texture của bề mặt thất bại.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Recovery {
    /// Tạo lại bề mặt từ cửa sổ trước khi cấu hình.
    pub(crate) recreate: bool,
    /// Cấu hình lại bề mặt.
    pub(crate) reconfigure: bool,
    /// Vẽ lại khung này (nếu không, chế độ theo sự kiện sẽ để màn hình trống tới sự kiện sau).
    pub(crate) redraw: bool,
}

/// Phản ứng với kết quả `get_current_texture` không có khung; `failures_before` là số lần thất bại
/// liên tiếp cùng loại trước lần này (`FrameFailures::before`).
pub(crate) fn recovery_after(
    result: &wgpu::CurrentSurfaceTexture,
    failures_before: u32,
) -> Recovery {
    let may_retry = failures_before < MAX_FRAME_RETRIES;
    match frame_status(result) {
        FrameStatus::Recreate => Recovery {
            recreate: true,
            reconfigure: true,
            redraw: may_retry,
        },
        FrameStatus::Reconfigure => Recovery {
            recreate: false,
            reconfigure: true,
            redraw: may_retry,
        },
        FrameStatus::Retry => Recovery {
            recreate: false,
            reconfigure: false,
            redraw: may_retry,
        },
        FrameStatus::Ready | FrameStatus::Drop => Recovery {
            recreate: false,
            reconfigure: false,
            redraw: false,
        },
    }
}

/// Các lần liên tiếp không lấy được khung, từ khung lấy được gần nhất. `Lost` đếm riêng: hết lượt của nó thì cả bộ vẽ bị thay và
/// ứng dụng mất texture (`rebuild_reason`), nên lần bị che hay hết giờ không được dùng hộ lượt đó.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct FrameFailures {
    lost: u32,
    other: u32,
}

impl FrameFailures {
    /// Số lần thất bại trước lần `result` này, để so với `MAX_FRAME_RETRIES`.
    pub(super) fn before(self, result: &wgpu::CurrentSurfaceTexture) -> u32 {
        match frame_status(result) {
            FrameStatus::Recreate => self.lost,
            _ => self.other,
        }
    }

    /// Ghi thêm lần thất bại `result`.
    pub(super) fn note(&mut self, result: &wgpu::CurrentSurfaceTexture) {
        match frame_status(result) {
            FrameStatus::Recreate => self.lost += 1,
            _ => self.other += 1,
        }
    }

    /// Một loại đã hết lượt thử: vòng liên tục thôi tự vẽ.
    pub(super) fn exhausted(self) -> bool {
        self.lost.max(self.other) >= MAX_FRAME_RETRIES
    }
}

/// Vẽ lại khi atlas đầy chỉ một lần; lần thứ hai liên tiếp vẫn đầy thì dừng (tránh vòng lặp vô tận).
pub(super) fn should_retry(previous_overflowed: bool, overflowed: bool) -> bool {
    overflowed && !previous_overflowed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overflow_retries_once_then_stops() {
        assert!(should_retry(false, true));
        assert!(!should_retry(true, true));
        assert!(!should_retry(true, false));
        assert!(!should_retry(false, false));
    }

    #[test]
    fn lost_recreates_and_outdated_reconfigures() {
        assert_eq!(
            frame_status(&wgpu::CurrentSurfaceTexture::Lost),
            FrameStatus::Recreate
        );
        assert_eq!(
            frame_status(&wgpu::CurrentSurfaceTexture::Outdated),
            FrameStatus::Reconfigure
        );
    }

    /// W-9: wgpu đòi tạo lại bề mặt khi `Lost`; `Outdated` chỉ cần cấu hình lại. Hết lượt thử vẫn tạo lại, để khung do một sự
    /// kiện sau gây ra có bề mặt mới.
    #[test]
    fn only_a_lost_surface_is_recreated() {
        use wgpu::CurrentSurfaceTexture as T;
        for failures in [0, MAX_FRAME_RETRIES] {
            assert!(recovery_after(&T::Lost, failures).recreate);
            assert!(recovery_after(&T::Lost, failures).reconfigure);
            for other in [T::Outdated, T::Timeout, T::Occluded, T::Validation] {
                assert!(!recovery_after(&other, failures).recreate, "{other:?}");
            }
        }
    }

    #[test]
    fn lost_and_outdated_request_a_redraw_after_reconfigure() {
        use wgpu::CurrentSurfaceTexture as T;
        for result in [T::Lost, T::Outdated] {
            let recovery = recovery_after(&result, 0);
            assert!(recovery.reconfigure, "{result:?} must reconfigure");
            assert!(
                recovery.redraw,
                "{result:?} must redraw the frame that was dropped"
            );
        }
    }

    #[test]
    fn timeout_retries_but_occluded_and_validation_do_not_spin() {
        use wgpu::CurrentSurfaceTexture as T;
        assert!(recovery_after(&T::Timeout, 0).redraw);
        assert!(!recovery_after(&T::Occluded, 0).redraw);
        assert!(!recovery_after(&T::Validation, 0).redraw);
        assert!(!recovery_after(&T::Occluded, 0).reconfigure);
    }

    #[test]
    fn recovery_gives_up_after_consecutive_failures() {
        use wgpu::CurrentSurfaceTexture as T;
        assert!(recovery_after(&T::Lost, MAX_FRAME_RETRIES - 1).redraw);
        assert!(!recovery_after(&T::Lost, MAX_FRAME_RETRIES).redraw);
        // Vẫn cấu hình lại để lần sau (do sự kiện khác) có thể thành công.
        assert!(recovery_after(&T::Lost, MAX_FRAME_RETRIES).reconfigure);
    }

    /// Hết lượt vì `Lost` thì cả bộ vẽ bị thay và texture của ứng dụng mất: lần bị che hay hết giờ trước đó không được tính vào.
    #[test]
    fn a_lost_surface_has_its_own_retries() {
        use wgpu::CurrentSurfaceTexture as T;
        for other in [T::Occluded, T::Timeout, T::Outdated, T::Validation] {
            let mut failures = FrameFailures::default();
            for _ in 0..MAX_FRAME_RETRIES {
                failures.note(&other);
            }
            assert!(failures.exhausted(), "{other:?}");
            assert_eq!(failures.before(&T::Lost), 0, "{other:?}");
            assert_eq!(failures.before(&T::Timeout), MAX_FRAME_RETRIES);
        }
    }

    /// Bề mặt lúc `Lost` lúc hết giờ vẫn dừng: mỗi loại có trần riêng, loại kia không đặt lại nó.
    #[test]
    fn alternating_failures_still_stop() {
        use wgpu::CurrentSurfaceTexture as T;
        let mut failures = FrameFailures::default();
        let mut redraws = 0;
        for _ in 0..50 {
            for result in [T::Lost, T::Timeout] {
                let redraw = recovery_after(&result, failures.before(&result)).redraw;
                redraws += u32::from(redraw);
                failures.note(&result);
            }
        }
        assert_eq!(redraws, 2 * MAX_FRAME_RETRIES);
        assert!(failures.exhausted());
    }

    #[test]
    fn occluded_is_dropped_and_timeout_is_retried() {
        assert_eq!(
            frame_status(&wgpu::CurrentSurfaceTexture::Occluded),
            FrameStatus::Drop
        );
        assert_eq!(
            frame_status(&wgpu::CurrentSurfaceTexture::Timeout),
            FrameStatus::Retry
        );
    }
}
