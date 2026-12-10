//! Lỗi của engine. Không để lộ kiểu của `winit` hay `wgpu`.

use std::fmt;

/// Lỗi khởi tạo hoặc chạy nền tảng/đồ họa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Không tạo hoặc không chạy được vòng lặp sự kiện.
    EventLoop(String),
    /// Không tạo được cửa sổ.
    Window(String),
    /// Không tạo được hoặc không cấu hình được bề mặt vẽ.
    Surface(String),
    /// Không có adapter GPU phù hợp.
    NoAdapter(String),
    /// Không tạo được thiết bị GPU.
    Device(String),
    /// Không nạp được font hệ thống.
    Font(String),
    /// Kích thước ảnh không hợp lệ (0 pixel).
    InvalidSize(String),
    /// Không ghi hoặc mã hoá được ảnh.
    Image(String),
    /// Vượt ngân sách tài nguyên (`ResourceBudget`) hoặc kích thước cấp phát tràn số.
    Budget(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (what, detail) = match self {
            Self::EventLoop(d) => ("event loop", d),
            Self::Window(d) => ("window", d),
            Self::Surface(d) => ("surface", d),
            Self::NoAdapter(d) => ("no suitable GPU adapter", d),
            Self::Device(d) => ("GPU device", d),
            Self::Font(d) => ("font", d),
            Self::InvalidSize(d) => ("invalid size", d),
            Self::Image(d) => ("image", d),
            Self::Budget(d) => ("resource budget exceeded", d),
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
}
