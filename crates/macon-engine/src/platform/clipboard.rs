//! Clipboard văn bản của hệ điều hành qua `arboard` (ADR 0016 QĐ-9, phương án A). Chỉ đường cửa sổ dùng;
//! quy tắc (cử chỉ, focus, giới hạn byte, chuẩn hoá kết quả) nằm ở `runtime::clipboard`, ở đây chỉ gọi OS và
//! đổi lỗi.

use crate::runtime::clipboard::{ClipboardBackend, ClipboardError};

/// Giữ MỘT `arboard::Clipboard` suốt vòng đời cửa sổ, tạo lười ở lần dùng đầu: trên X11 nội dung đã ghi
/// mất khi đối tượng bị huỷ. Tạo lỗi thì thử lại ở lần dùng sau.
#[derive(Default)]
pub(crate) struct ArboardBackend {
    clipboard: Option<arboard::Clipboard>,
}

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
}

/// Đổi lỗi của `arboard` sang `ClipboardError`. Thông điệp của `arboard` chỉ mô tả lỗi, không chứa nội
/// dung clipboard.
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

#[cfg(test)]
mod tests {
    use super::*;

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
