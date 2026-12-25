//! Lỗi của engine. Không để lộ kiểu của `winit` hay `wgpu`.

use std::fmt;

/// Chi tiết lỗi của các điểm vào chưa chạy được trên `wasm32` (ADR 0018, E-W0): vòng lặp cửa sổ và khởi tạo GPU
/// hiện chặn luồng (`pollster::block_on`), điều trình duyệt không cho; bản bất đồng bộ là việc của E-W1. Trả lỗi
/// này thay vì để `block_on` panic trên web.
pub(crate) const WEB_UNSUPPORTED: &str = "not supported on the web yet (ADR 0018, E-W1)";

/// Lỗi khởi tạo hoặc chạy nền tảng/đồ họa.
///
/// `#[non_exhaustive]`: sẽ thêm biến thể, nên bên ngoài crate `match` phải có nhánh `_`.
///
/// ```compile_fail
/// use macon_engine::Error;
///
/// fn kind(e: &Error) -> &'static str {
///     match e {
///         Error::EventLoop(_) => "event loop",
///         Error::Window(_) => "window",
///         Error::Surface(_) => "surface",
///         Error::NoAdapter(_) => "adapter",
///         Error::Device(_) => "device",
///         Error::DeviceLost(_) => "device lost",
///         Error::Font(_) => "font",
///         Error::InvalidSize(_) => "size",
///         Error::Image(_) => "image",
///         Error::Budget(_) => "budget",
///         Error::InvalidClip(_) => "clip",
///         Error::InvalidHandle(_) => "handle",
///         Error::InvalidPath(_) => "path",
///         Error::InvalidGradient(_) => "gradient",
///         Error::InvalidEffect(_) => "effect",
///         Error::InvalidEvent(_) => "event",
///         Error::InvalidScene(_) => "scene",
///         Error::Unsupported(_) => "unsupported",
///     }
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// Không tạo hoặc không chạy được vòng lặp sự kiện.
    EventLoop(String),
    /// Không tạo được cửa sổ.
    Window(String),
    /// Không tạo được hoặc không cấu hình được bề mặt vẽ.
    Surface(String),
    /// Không có adapter GPU phù hợp.
    NoAdapter(String),
    /// Không tạo được thiết bị GPU, hoặc GPU báo lỗi lúc chạy (vd. lỗi validation). Thiết bị đã mất là
    /// [`Error::DeviceLost`].
    Device(String),
    /// Thiết bị GPU đã tạo được rồi mất (driver reset, thiết bị bị huỷ). Chuỗi là lý do, chỉ để đọc. Cửa sổ và
    /// headless tự tạo lại thiết bị (xem [`PlatformEvent::GpuRestored`](crate::platform::PlatformEvent::GpuRestored)). Với
    /// `OffscreenRenderer` lỗi này là vĩnh viễn: thả bộ vẽ đó TRƯỚC, rồi tạo bộ vẽ mới.
    DeviceLost(String),
    /// Không nạp được font hệ thống.
    Font(String),
    /// Kích thước ảnh không hợp lệ (0 pixel).
    InvalidSize(String),
    /// Không ghi hoặc mã hoá được ảnh.
    Image(String),
    /// Vượt ngân sách tài nguyên (`ResourceBudget`) hoặc kích thước cấp phát tràn số.
    Budget(String),
    /// Nhóm clip không hợp lệ (hình không hữu hạn/rỗng, hoặc lồng quá sâu).
    InvalidClip(String),
    /// Tay cầm tài nguyên không hợp lệ: đã giải phóng, của bộ vẽ khác hoặc không tồn tại.
    InvalidHandle(String),
    /// Path hoặc kiểu nét không hợp lệ (toạ độ không hữu hạn, cấu trúc sai, suy biến, quá lớn).
    InvalidPath(String),
    /// Gradient không hợp lệ (số stop, offset, màu hoặc hình học sai).
    InvalidGradient(String),
    /// Lớp hoặc hiệu ứng không hợp lệ.
    InvalidEffect(String),
    /// Sự kiện không được phép đưa vào kịch bản headless (sự kiện do engine sở hữu, hoặc dữ liệu
    /// vi phạm hợp đồng của sự kiện, vd. `cursor` của `ImePreedit` sai).
    InvalidEvent(String),
    /// **Experimental.** A 3D mesh or camera was refused; the text names it and the broken rule (see
    /// [`MeshData::new`](crate::graphics::MeshData::new) and [`Camera3d::new`](crate::graphics::Camera3d::new)).
    InvalidScene(String),
    /// Adapter GPU không có khả năng mà cấu hình đòi hỏi (vd. `Msaa::X4` hay `Msaa::Auto` khi định dạng đích không hỗ trợ
    /// 4 mẫu); chi tiết nêu khả năng, tên adapter và định dạng. Chọn cấu hình khác rồi tạo lại; engine không tự đổi.
    Unsupported(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (what, detail) = match self {
            Self::EventLoop(d) => ("event loop", d),
            Self::Window(d) => ("window", d),
            Self::Surface(d) => ("surface", d),
            Self::NoAdapter(d) => ("no suitable GPU adapter", d),
            Self::Device(d) => ("GPU device", d),
            Self::DeviceLost(d) => ("GPU device lost", d),
            Self::Font(d) => ("font", d),
            Self::InvalidSize(d) => ("invalid size", d),
            Self::Image(d) => ("image", d),
            Self::Budget(d) => ("resource budget exceeded", d),
            Self::InvalidClip(d) => ("invalid clip", d),
            Self::InvalidHandle(d) => ("invalid handle", d),
            Self::InvalidPath(d) => ("invalid path", d),
            Self::InvalidGradient(d) => ("invalid gradient", d),
            Self::InvalidEffect(d) => ("invalid effect", d),
            Self::InvalidEvent(d) => ("invalid event", d),
            Self::InvalidScene(d) => ("invalid 3D scene", d),
            Self::Unsupported(d) => ("not supported by the GPU adapter", d),
        };
        write!(f, "{what}: {detail}")
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_includes_kind_and_detail() {
        let e = Error::Window("boom".into());
        assert_eq!(e.to_string(), "window: boom");
    }

    /// W-11: mất device là loại riêng, chữ hiển thị nêu loại và lý do, không lẫn với `Error::Device`.
    #[test]
    fn device_lost_is_its_own_kind() {
        let lost = Error::DeviceLost("driver reset".into());
        assert_eq!(lost.to_string(), "GPU device lost: driver reset");
        assert_ne!(lost, Error::Device("driver reset".into()));
    }

    #[test]
    fn invalid_effect_display_includes_detail() {
        let error = Error::InvalidEffect("layer depth".into());
        assert_eq!(error.to_string(), "invalid effect: layer depth");
    }
}
