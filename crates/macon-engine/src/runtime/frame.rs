//! Kết quả của MỘT khung vẽ (kiểu dữ liệu thuần, không biết wgpu): runtime báo cho ứng dụng bằng
//! `PlatformEvent::Frame`; phép ánh xạ từ kết quả GPU nằm ở `gpu/frame.rs`.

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
///
/// Giới hạn đã biết của hợp đồng:
/// - Lỗi validation/hết bộ nhớ được bắt bằng error scope đồng bộ quanh cấu hình lại, lấy texture và vẽ,
///   nhưng `present` vẫn được gọi trước khi xét lỗi (có chủ đích: không bỏ rơi texture đã lấy). Khung có
///   lỗi vì vậy có thể đã hiện ra màn hình dù kết quả là `GpuError`/`ResourceExhausted`.
/// - Device lost được phát hiện qua callback của wgpu (`GpuHealth`), không qua error scope (tạo tài
///   nguyên trên device đã bị destroy không sinh lỗi). Nếu callback chưa kịp chạy, một khung có thể vẫn
///   báo `Success`; khung kế tiếp sẽ báo lỗi.
/// - Mất device mà chưa khung nào báo: vòng lặp tự thức và phát đúng một `Frame(GpuError(Error::DeviceLost))`, không cần
///   `RedrawRequested`. wgpu chỉ phát hiện mất device khi engine gọi nó, nên app đứng yên hoàn toàn vẫn chỉ biết ở lần
///   engine dùng GPU kế tiếp.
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
    /// Lỗi validation/thiết bị hoặc bề mặt hỏng liên tục tới hết giới hạn thử lại. Mất device (`Error::DeviceLost`): engine
    /// tự tạo lại GPU, rồi phát [`PlatformEvent::GpuRestored`](crate::platform::PlatformEvent::GpuRestored), hoặc
    /// [`GpuUnavailable`](crate::platform::PlatformEvent::GpuUnavailable) nếu không được.
    GpuError(Error),
}

impl FrameOutcome {
    /// Cần yêu cầu vẽ lại khung nữa.
    pub(crate) fn wants_redraw(&self) -> bool {
        matches!(self, Self::NeedsRetry(_))
    }

    /// `Some(self)` nếu là kết quả lỗi cứng (`GpuError`, `ResourceExhausted`), ngược lại `None`.
    pub(crate) fn into_failure(self) -> Option<Self> {
        matches!(self, Self::GpuError(_) | Self::ResourceExhausted).then_some(self)
    }

    /// Có báo cho ứng dụng bằng `PlatformEvent::Frame` không: mọi kết quả trừ khung đã present bình thường.
    pub(crate) fn should_report(&self) -> bool {
        !matches!(self, Self::Success { presented: true })
    }
}
