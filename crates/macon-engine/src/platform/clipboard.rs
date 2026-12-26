//! Clipboard văn bản và danh sách tệp của hệ điều hành qua `arboard` (ADR 0016 QĐ-9, phương án A). Chỉ đường cửa sổ dùng;
//! quy tắc (cử chỉ, focus, giới hạn byte, chuẩn hoá kết quả) nằm ở `runtime::clipboard`, ở đây chỉ gọi OS và
//! đổi lỗi.
//!
//! `arboard` không có nền `wasm32` (ADR 0018 mục 1.1), Android hay iOS (trên iOS nó biên dịch nhầm sang
//! đường X11): trên ba đích này dùng stub `UnavailableClipboard`, luôn trả `ClipboardError::Unavailable`. Trên
//! `wasm32` app hiện không tới được stub: `platform::run` trả `Error::EventLoop` trước khi dựng backend.
//! Clipboard bất đồng bộ của trình duyệt là việc của E-W2 (ADR 0018 QĐ-10).

use std::path::PathBuf;

use crate::runtime::clipboard::{ClipboardBackend, ClipboardError};

/// Backend clipboard của đường cửa sổ trên nền đang biên dịch.
#[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
pub(crate) type SystemClipboard = ArboardBackend;
/// Backend clipboard của đường cửa sổ trên `wasm32`, Android và iOS: chưa có.
#[cfg(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))]
pub(crate) type SystemClipboard = UnavailableClipboard;

/// Clipboard không có (`wasm32` theo ADR 0018 E-W0, Android, iOS): mọi lệnh trả
/// `ClipboardError::Unavailable`, không chạm trình duyệt hay hệ điều hành. Không chặn và không panic.
#[cfg(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))]
#[derive(Default)]
pub(crate) struct UnavailableClipboard;

#[cfg(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))]
impl ClipboardBackend for UnavailableClipboard {
    fn get_text(&mut self) -> Result<String, ClipboardError> {
        Err(ClipboardError::Unavailable)
    }

    fn set_text(&mut self, _text: String) -> Result<(), ClipboardError> {
        Err(ClipboardError::Unavailable)
    }

    fn get_files(&mut self) -> Result<Vec<PathBuf>, ClipboardError> {
        Err(ClipboardError::Unavailable)
    }
}

/// Giữ MỘT `arboard::Clipboard` suốt vòng đời cửa sổ, tạo lười ở lần dùng đầu: trên X11 nội dung đã ghi
/// mất khi đối tượng bị huỷ. Tạo lỗi thì thử lại ở lần dùng sau.
#[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
#[derive(Default)]
pub(crate) struct ArboardBackend {
    clipboard: Option<arboard::Clipboard>,
}

#[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
impl ArboardBackend {
    fn clipboard(&mut self) -> Result<&mut arboard::Clipboard, ClipboardError> {
        if self.clipboard.is_none() {
            // Không giữ thông điệp lỗi lúc tạo: `Unavailable` là đủ cho app (vd. Linux không có display).
            self.clipboard =
                Some(arboard::Clipboard::new().map_err(|_| ClipboardError::Unavailable)?);
        }
        self.clipboard.as_mut().ok_or(ClipboardError::Unavailable)
    }
}

#[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
impl ClipboardBackend for ArboardBackend {
    /// `arboard` trả trọn chuỗi; trần 16 MiB (`MAX_CLIPBOARD_TEXT_BYTES`) chỉ áp SAU đó, ở `read_text`. Nó
    /// giới hạn dữ liệu trả cho ứng dụng, không giới hạn lượng `arboard` đọc hay cấp phát; chưa đo chi phí đọc
    /// của backend với clipboard lớn.
    fn get_text(&mut self) -> Result<String, ClipboardError> {
        self.clipboard()?.get_text().map_err(map_error)
    }

    fn set_text(&mut self, text: String) -> Result<(), ClipboardError> {
        self.clipboard()?.set_text(text).map_err(map_error)
    }

    fn get_files(&mut self) -> Result<Vec<PathBuf>, ClipboardError> {
        let files = self.clipboard()?.get().file_list();
        files.map(absolute).map_err(map_files_error)
    }
}

/// Bỏ đường dẫn tương đối: trên Linux `arboard` đổi `file://máy/tệp` thành `máy/tệp`, mở ra là nhầm tệp trong thư mục hiện tại.
#[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
fn absolute(mut files: Vec<PathBuf>) -> Vec<PathBuf> {
    files.retain(|file| file.is_absolute());
    files
}

/// Như `map_error`, khi hỏi danh sách tệp.
#[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
fn map_files_error(error: arboard::Error) -> ClipboardError {
    match map_error(error) {
        ClipboardError::NotText => ClipboardError::NoFiles,
        other => other,
    }
}

/// Đổi lỗi của `arboard` sang `ClipboardError`. Thông điệp của `arboard` chỉ mô tả lỗi, không chứa nội
/// dung clipboard.
#[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
fn map_error(error: arboard::Error) -> ClipboardError {
    match error {
        // Rỗng hoặc không có định dạng văn bản; hoặc không đổi được sang UTF-8.
        arboard::Error::ContentNotAvailable | arboard::Error::ConversionFailure => {
            ClipboardError::NotText
        }
        arboard::Error::ClipboardNotSupported => ClipboardError::Unavailable,
        // Gồm `ClipboardOccupied` (tiến trình khác đang giữ; arboard đã tự thử lại trên Windows) và
        // `Unknown`; `arboard::Error` là `#[non_exhaustive]`.
        other => ClipboardError::Os(other.to_string()),
    }
}

// Test của `map_error`: `arboard` và `map_error` chỉ dùng ngoài `wasm32`, Android và iOS.
#[cfg(all(
    test,
    not(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))
))]
mod tests {
    use super::*;

    #[test]
    fn a_clipboard_without_files_is_no_files() {
        assert_eq!(
            map_files_error(arboard::Error::ContentNotAvailable),
            ClipboardError::NoFiles
        );
        assert_eq!(
            map_files_error(arboard::Error::ClipboardNotSupported),
            ClipboardError::Unavailable
        );
    }

    #[test]
    fn files_named_on_another_host_are_left_out() {
        let here = std::env::temp_dir().join("a");
        assert!(here.is_absolute());
        assert_eq!(absolute(vec!["host/a".into(), here.clone()]), [here]);
    }

    /// Chỉ đổi lỗi; KHÔNG tạo `arboard::Clipboard` (test không chạm clipboard thật).
    #[test]
    fn arboard_errors_map_to_clipboard_errors() {
        assert_eq!(
            map_error(arboard::Error::ContentNotAvailable),
            ClipboardError::NotText
        );
        assert_eq!(
            map_error(arboard::Error::ConversionFailure),
            ClipboardError::NotText
        );
        assert_eq!(
            map_error(arboard::Error::ClipboardNotSupported),
            ClipboardError::Unavailable
        );
        assert!(matches!(
            map_error(arboard::Error::ClipboardOccupied),
            ClipboardError::Os(_)
        ));
        assert_eq!(
            map_error(arboard::Error::Unknown {
                description: "mã 5".into()
            }),
            ClipboardError::Os("Unknown error while interacting with the clipboard: mã 5".into())
        );
    }
}
