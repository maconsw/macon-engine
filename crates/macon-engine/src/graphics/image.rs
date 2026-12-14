//! Ảnh làm nguồn vẽ (E5.3), phần thuần CPU: giải mã PNG có giới hạn và tay cầm có generation.
//!
//! Giải mã tách khỏi upload GPU: [`decode_png`] chỉ tạo [`DecodedImage`] (dữ liệu CPU), việc đưa lên
//! GPU làm ở bước sau. PNG là bề mặt tấn công (bom giải nén, kích thước khổng lồ trong header nhỏ,
//! chunk lỗi), nên mọi kích thước được kiểm theo [`DecodeLimits`] **trước** khi cấp phát bộ đệm và
//! mọi lỗi trả [`Error`], không panic.
//!
//! # Chuyển đổi màu
//! Mọi kiểu PNG (xám, xám+alpha, bảng màu, RGB, RGBA; 1/2/4/8/16 bit) được chuyển sang RGBA8 alpha
//! thẳng. 16 bit lấy byte cao. Gamma, ICC và các chunk phụ khác bị **bỏ qua**: dữ liệu coi là sRGB.
//! Ảnh động (APNG) chỉ lấy khung đầu của luồng dữ liệu ảnh chính; ảnh xen kẽ (Adam7) được giải mã.
//!
//! # Ngân sách bộ nhớ khi giải mã (ước lượng có kiểm soát, KHÔNG phải cam kết bộ nhớ đỉnh)
//! Giải mã dùng bộ nhớ cho **đầu ra** và cho **vùng làm việc của bộ giải mã**; [`DecodeLimits`] đặt
//! hai ngân sách riêng, đều được kiểm TRƯỚC khi cấp phát:
//! - Đầu ra (`max_decoded_bytes`): bộ đệm RGBA8 (`width * height * 4`) cấp **một lần** (bằng
//!   `try_reserve_exact`, hết bộ nhớ là [`Error::Budget`], không panic/abort); bộ giải mã ghi vào phần
//!   đầu của nó rồi mở rộng tại chỗ (từ cuối về đầu) lên 4 kênh, và chính `Vec` đó được chuyển vào
//!   [`DecodedImage`] (không sao chép). Đây là con số chính xác, vì chính ta cấp phát nó.
//! - Vùng làm việc (`max_workspace_bytes`): bộ nhớ của `png`. Ta dùng một **ước lượng**
//!   [`estimated_decoder_workspace_bytes`]`(width)` = `16 * width + 64 KiB` (hai hàng thô, mỗi hàng
//!   tối đa 8 byte/pixel, cộng 64 KiB dự phòng cho trạng thái zlib và chunk nhỏ), tỉ lệ với một hàng
//!   chứ không với cả ảnh. Ảnh có ước lượng vượt `max_workspace_bytes` bị từ chối trước khi cấp
//!   phát; cùng con số được đặt làm `Limits::bytes` của `png` (cơ chế giới hạn của chính `png`).
//!
//! Đã đo (`tests/image_decode.rs`, tìm nhị phân `Limits::bytes` nhỏ nhất mà `png` còn giải mã được, theo
//! từng kiểu màu và độ sâu, bề rộng 1/100/4096): `png` cần khoảng `width * số kênh` byte, thấp hơn
//! ước lượng nhiều lần. Chưa chứng minh: rằng ước lượng là cận trên tuyệt đối của MỌI cấp phát bên
//! trong `png`/zlib (bộ đếm `Limits` của `png` không tính mọi cấp phát tạm, và ta không đo được
//! allocator trong mã không `unsafe`). Vì vậy [`DecodeLimits::total_budget_bytes`] là tổng hai
//! ngân sách, để ứng dụng tính dự phòng, không phải bộ nhớ đỉnh được cam kết.
//!
//! # Khuyến nghị giới hạn theo lớp thiết bị (ĐỀ XUẤT, chờ duyệt; mặc định KHÔNG đổi)
//! Mặc định 256 MiB / 16384 px phù hợp máy để bàn. Thiết bị thấp (di động, ít RAM) nên đặt riêng
//! bằng [`DecodeLimits::new`]:
//!
//! | Lớp thiết bị | `max_decoded_bytes` | `max_dimension` | Ghi chú |
//! |---|---|---|---|
//! | Thấp (<= 2 GiB RAM) | 32 MiB | 4096 | ảnh RGBA8 tối đa khoảng 2896 x 2896 |
//! | Trung bình (3-6 GiB) | 64 MiB | 8192 | |
//! | Máy để bàn (mặc định) | 256 MiB | 16384 | |
//!
//! Các số này là đề xuất, chưa đo trên thiết bị thật.

use std::io::Cursor;
use std::sync::Arc;

use crate::error::Error;
use crate::resource::table::RawHandle;

/// Giới hạn khi giải mã một ảnh.
///
/// `#[non_exhaustive]`: dựng bằng [`DecodeLimits::new`] hoặc `default()` rồi đổi trường.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct DecodeLimits {
    /// Byte tối đa của ảnh RGBA8 kết quả (`width * height * 4`); bộ đệm này là phần bộ nhớ đỉnh lớn
    /// nhất (xem tài liệu mô-đun).
    pub max_decoded_bytes: u64,
    /// Cạnh tối đa (pixel). Texture GPU còn giới hạn riêng của device (`max_texture_dimension_2d`,
    /// 8192 với giới hạn mặc định), kiểm lại lúc tạo texture (ADR 0013 QĐ-8): ảnh lớn hơn giải mã
    /// được nhưng không tải lên GPU được.
    pub max_dimension: u32,
    /// Ngân sách (byte) cho vùng làm việc bộ giải mã, so với ƯỚC LƯỢNG
    /// [`estimated_decoder_workspace_bytes`] (không phải số đo cấp phát thật); RIÊNG với
    /// `max_decoded_bytes`. Ảnh có ước lượng lớn hơn bị từ chối (`Error::Budget`) trước khi cấp phát.
    pub max_workspace_bytes: u64,
}

/// Vùng làm việc tối đa mặc định (2 MiB): đủ cho ảnh rộng tới khoảng 120 nghìn pixel.
pub const DEFAULT_MAX_WORKSPACE_BYTES: u64 = 2 << 20;

impl DecodeLimits {
    /// Giới hạn với `max_decoded_bytes` byte đầu ra và cạnh tối đa `max_dimension` pixel; vùng làm
    /// việc là [`DEFAULT_MAX_WORKSPACE_BYTES`] (đổi bằng [`DecodeLimits::with_max_workspace_bytes`]).
    pub const fn new(max_decoded_bytes: u64, max_dimension: u32) -> Self {
        Self {
            max_decoded_bytes,
            max_dimension,
            max_workspace_bytes: DEFAULT_MAX_WORKSPACE_BYTES,
        }
    }

    /// Đổi ngân sách vùng làm việc của bộ giải mã.
    #[must_use]
    pub const fn with_max_workspace_bytes(mut self, max_workspace_bytes: u64) -> Self {
        self.max_workspace_bytes = max_workspace_bytes;
        self
    }

    /// Tổng hai ngân sách: đầu ra + vùng làm việc ước lượng (bão hoà, không tràn). Là con số để ứng
    /// dụng dự phòng bộ nhớ, **không** phải cam kết bộ nhớ đỉnh của bộ giải mã (xem tài liệu mô-đun).
    pub const fn total_budget_bytes(&self) -> u64 {
        self.max_decoded_bytes
            .saturating_add(self.max_workspace_bytes)
    }
}

impl Default for DecodeLimits {
    /// 256 MiB và 16384 pixel mỗi cạnh: giá trị TẠM (provisional), chưa đo (Q5 của E5); ứng dụng
    /// đặt giới hạn riêng bằng [`DecodeLimits::new`].
    fn default() -> Self {
        Self::new(256 << 20, 16384)
    }
}

/// Ảnh RGBA8 (alpha thẳng) trong bộ nhớ CPU, rẻ để sao chép (dữ liệu chia sẻ bằng `Arc`; dựng từ
/// `Vec` không sao chép dữ liệu).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedImage {
    width: u32,
    height: u32,
    rgba: Arc<Vec<u8>>,
}

impl DecodedImage {
    /// Dựng từ RGBA8 `width x height`, lấy quyền sở hữu `rgba` (không sao chép). Lỗi nếu kích thước là
    /// 0 hoặc `rgba.len() != width*height*4` (tính có kiểm tràn).
    pub fn from_rgba8(width: u32, height: u32, rgba: Vec<u8>) -> Result<Self, Error> {
        let expected = rgba8_len(width, height)?;
        if u64::try_from(rgba.len()).ok() != Some(expected) {
            return Err(Error::InvalidSize(format!(
                "{width}x{height} RGBA8 needs {expected} bytes, got {}",
                rgba.len()
            )));
        }
        Ok(Self {
            width,
            height,
            rgba: Arc::new(rgba),
        })
    }

    /// Chiều rộng (pixel).
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Chiều cao (pixel).
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Dữ liệu RGBA8 alpha thẳng, hàng liên tục, `width * height * 4` byte.
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }
}

/// `width * height * 4` bằng phép nhân có kiểm tràn; lỗi nếu một cạnh là 0.
pub(crate) fn rgba8_len(width: u32, height: u32) -> Result<u64, Error> {
    if width == 0 || height == 0 {
        return Err(Error::InvalidSize(format!("image is {width}x{height}")));
    }
    u64::from(width)
        .checked_mul(u64::from(height))
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| Error::Budget(format!("{width}x{height} RGBA8 size overflows")))
}

/// `u64` → `usize` có kiểm tra (nền tảng 32 bit không chứa được ảnh lớn).
fn to_usize(value: u64, what: &str) -> Result<usize, Error> {
    usize::try_from(value)
        .map_err(|_| Error::Budget(format!("{what} ({value} bytes) does not fit in memory")))
}

/// ƯỚC LƯỢNG vùng làm việc (byte) của bộ giải mã `png` với ảnh rộng `width` pixel: tỉ lệ với một hàng
/// (tối đa 8 byte/pixel cho RGBA 16 bit, nhân đôi cho hàng hiện tại và hàng trước) cộng 64 KiB cố
/// định; không phụ thuộc số hàng. Dùng để so với `max_workspace_bytes` và đặt làm `Limits::bytes` của
/// `png`. Không phải cận trên được chứng minh của mọi cấp phát trong `png` (xem tài liệu mô-đun).
pub fn estimated_decoder_workspace_bytes(width: u32) -> u64 {
    u64::from(width).saturating_mul(16).saturating_add(64 << 10)
}

/// Giải mã PNG trong `data` thành RGBA8 theo `limits`.
///
/// Header được đọc và kiểm kích thước/byte **trước** khi cấp phát bộ đệm giải mã. Lỗi: dữ liệu không
/// phải PNG, cụt, sai CRC → [`Error::Image`]; vượt `limits` (cạnh hoặc byte) → [`Error::Budget`].
pub fn decode_png(data: &[u8], limits: &DecodeLimits) -> Result<DecodedImage, Error> {
    let mut decoder = png::Decoder::new(Cursor::new(data));
    // EXPAND: bảng màu, xám < 8 bit và tRNS thành 8 bit/kênh; STRIP_16: 16 bit thành 8 bit.
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    // Gamma/ICC/text không dùng: bỏ qua để không cấp phát và giải nén dữ liệu phụ.
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);

    // Chỉ đọc header, kiểm kích thước, rồi mới cho bộ giải mã đọc phần còn lại với vùng làm việc nhỏ.
    let (width, height) = decoder.read_header_info().map_err(map_png_error)?.size();
    if width > limits.max_dimension || height > limits.max_dimension {
        return Err(Error::Budget(format!(
            "PNG is {width}x{height}, above the limit of {} pixels per side",
            limits.max_dimension
        )));
    }
    let rgba_len = rgba8_len(width, height)?;
    if rgba_len > limits.max_decoded_bytes {
        return Err(Error::Budget(format!(
            "PNG {width}x{height} needs {rgba_len} bytes decoded, above the limit of {}",
            limits.max_decoded_bytes
        )));
    }
    let workspace = estimated_decoder_workspace_bytes(width);
    if workspace > limits.max_workspace_bytes {
        return Err(Error::Budget(format!(
            "PNG {width} pixels wide needs a {workspace} byte decoder workspace, above the limit of {}",
            limits.max_workspace_bytes
        )));
    }
    decoder.set_limits(png::Limits {
        bytes: to_usize(workspace, "decoder workspace")?,
    });
    let mut reader = decoder.read_info().map_err(map_png_error)?;

    let (color, depth) = reader.output_color_type();
    if depth != png::BitDepth::Eight {
        return Err(Error::Image(format!(
            "unexpected PNG output depth {depth:?}"
        )));
    }
    let channels = channels_of(color)?;
    let source_len = reader
        .output_buffer_size()
        .ok_or_else(|| Error::Budget(format!("{width}x{height} PNG output size overflows")))?;
    let rgba_len = to_usize(rgba_len, "RGBA8 image")?;
    if source_len > rgba_len {
        // Không xảy ra với <= 4 kênh 8 bit, nhưng không tin: bộ đệm RGBA phải chứa được dữ liệu nguồn.
        return Err(Error::Image(format!(
            "PNG decodes to {source_len} bytes, more than its {rgba_len} byte RGBA image"
        )));
    }

    // Một bộ đệm duy nhất: giải mã vào phần đầu, mở rộng tại chỗ lên RGBA, rồi chuyển cả `Vec`.
    // `try_reserve_exact`: cấp phát thất bại (hết bộ nhớ, kích thước vượt khả năng) là `Err`, không
    // abort như `vec![0; n]`. Sau đó `resize` ghi 0 vào phần đã dành, không cấp phát lại.
    let mut buffer = Vec::new();
    buffer.try_reserve_exact(rgba_len).map_err(|_| {
        Error::Budget(format!(
            "cannot allocate {rgba_len} bytes for the {width}x{height} decoded image"
        ))
    })?;
    buffer.resize(rgba_len, 0);
    let frame = reader
        .next_frame(&mut buffer[..source_len])
        .map_err(map_png_error)?;
    if frame.buffer_size() != source_len {
        return Err(Error::Image(format!(
            "PNG decoded to {} bytes, expected {source_len}",
            frame.buffer_size()
        )));
    }
    expand_to_rgba_in_place(&mut buffer, color, channels)?;
    DecodedImage::from_rgba8(width, height, buffer)
}

fn map_png_error(error: png::DecodingError) -> Error {
    match error {
        png::DecodingError::LimitsExceeded => {
            Error::Budget("PNG exceeds the decoder memory limit".into())
        }
        other => Error::Image(format!("cannot decode PNG: {other}")),
    }
}

/// Số kênh 8 bit của đầu ra bộ giải mã (bảng màu đã được `EXPAND` thành RGB/RGBA).
fn channels_of(color: png::ColorType) -> Result<usize, Error> {
    match color {
        png::ColorType::Grayscale => Ok(1),
        png::ColorType::GrayscaleAlpha => Ok(2),
        png::ColorType::Rgb => Ok(3),
        png::ColorType::Rgba => Ok(4),
        png::ColorType::Indexed => Err(Error::Image("palette PNG was not expanded".into())),
    }
}

/// Mở rộng dữ liệu `channels` kênh nằm ở đầu `buffer` thành RGBA8 chiếm cả `buffer`, đi từ pixel cuối
/// về đầu. Pixel `i` đọc từ `[i * channels, (i + 1) * channels)` và ghi vào `[i * 4, i * 4 + 4)`; vì
/// `channels <= 4`, vùng ghi của pixel `i` không đè lên vùng nguồn của pixel nào nhỏ hơn `i`.
fn expand_to_rgba_in_place(
    buffer: &mut [u8],
    color: png::ColorType,
    channels: usize,
) -> Result<(), Error> {
    if channels == 4 {
        return Ok(());
    }
    if !buffer.len().is_multiple_of(4) {
        return Err(Error::Image(
            "RGBA buffer length is not a multiple of 4".into(),
        ));
    }
    for pixel in (0..buffer.len() / 4).rev() {
        let from = pixel * channels;
        let rgba = match color {
            png::ColorType::Grayscale => [buffer[from], buffer[from], buffer[from], 255],
            png::ColorType::GrayscaleAlpha => {
                [buffer[from], buffer[from], buffer[from], buffer[from + 1]]
            }
            png::ColorType::Rgb => [buffer[from], buffer[from + 1], buffer[from + 2], 255],
            _ => return Err(Error::Image("unexpected PNG colour type".into())),
        };
        buffer[pixel * 4..pixel * 4 + 4].copy_from_slice(&rgba);
    }
    Ok(())
}

/// Tay cầm tới một ảnh do bộ vẽ sở hữu. `Copy`, không giữ dữ liệu.
///
/// Mang `generation` để tay cầm cũ không "sống lại" khi ô được tái dùng, và id của bộ vẽ (context)
/// để từ chối tay cầm của bộ vẽ khác. Tay cầm sai, đã giải phóng hoặc của bộ vẽ khác luôn là
/// [`Error::InvalidHandle`], không panic.
///
/// ADR 0013 QĐ-1: API texture dùng `TextureHandle`; kiểu này giữ nguyên chữ ký, không được API mới
/// dùng, số phận quyết sau Beta. Bên trong là tay cầm thô của bảng tài nguyên chung của bộ vẽ
/// (ADR 0015 QĐ-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ImageHandle {
    raw: RawHandle,
}

// Chưa có người dùng: kiểu công khai giữ chỗ (ADR 0013 QĐ-1).
#[cfg_attr(not(test), allow(dead_code))]
impl ImageHandle {
    /// Bọc tay cầm thô của bảng tài nguyên.
    pub(crate) const fn from_raw(raw: RawHandle) -> Self {
        Self { raw }
    }

    /// Tay cầm thô để tra bảng tài nguyên.
    pub(crate) const fn raw(self) -> RawHandle {
        self.raw
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_rgba8_checks_length_and_size() {
        assert!(DecodedImage::from_rgba8(2, 2, vec![0; 16]).is_ok());
        assert!(DecodedImage::from_rgba8(2, 2, vec![0; 15]).is_err());
        assert!(DecodedImage::from_rgba8(0, 2, vec![]).is_err());
        assert!(matches!(
            rgba8_len(u32::MAX, u32::MAX),
            Err(Error::Budget(_))
        ));
    }

    #[test]
    fn from_rgba8_takes_the_vec_without_copying() {
        let pixels = vec![9u8; 4 * 64 * 64];
        let address = pixels.as_ptr();
        let image = DecodedImage::from_rgba8(64, 64, pixels).expect("image");
        assert_eq!(image.rgba().as_ptr(), address, "pixel data was copied");
        // Sao chép ảnh dùng chung dữ liệu.
        let clone = image.clone();
        assert_eq!(clone.rgba().as_ptr(), address);
    }

    #[test]
    fn expansion_in_place_matches_a_separate_buffer() {
        // Mọi số kênh, so với phép mở rộng dùng bộ đệm riêng.
        for (color, channels) in [
            (png::ColorType::Grayscale, 1usize),
            (png::ColorType::GrayscaleAlpha, 2),
            (png::ColorType::Rgb, 3),
        ] {
            let pixels = 37;
            let source: Vec<u8> = (0..pixels * channels).map(|i| (i * 7 + 3) as u8).collect();
            let mut expected = Vec::new();
            for p in source.chunks(channels) {
                expected.extend_from_slice(&match color {
                    png::ColorType::Grayscale => [p[0], p[0], p[0], 255],
                    png::ColorType::GrayscaleAlpha => [p[0], p[0], p[0], p[1]],
                    _ => [p[0], p[1], p[2], 255],
                });
            }
            let mut buffer = vec![0u8; pixels * 4];
            buffer[..source.len()].copy_from_slice(&source);
            expand_to_rgba_in_place(&mut buffer, color, channels).expect("expand");
            assert_eq!(buffer, expected, "{color:?}");
        }
    }

    #[test]
    fn expansion_rejects_a_buffer_that_is_not_whole_pixels() {
        let mut odd = vec![0u8; 7];
        assert!(expand_to_rgba_in_place(&mut odd, png::ColorType::Rgb, 3).is_err());
    }

    #[test]
    fn to_usize_reports_budget_errors_instead_of_wrapping() {
        assert_eq!(to_usize(12, "x"), Ok(12));
        if usize::BITS < 64 {
            assert!(matches!(to_usize(u64::MAX, "x"), Err(Error::Budget(_))));
        }
    }

    #[test]
    fn decoder_workspace_follows_the_row_not_the_image() {
        assert_eq!(estimated_decoder_workspace_bytes(1), 16 + (64 << 10));
        assert!(estimated_decoder_workspace_bytes(16_384) < 1 << 20);
        assert!(
            estimated_decoder_workspace_bytes(u32::MAX)
                >= estimated_decoder_workspace_bytes(16_384)
        );
    }

    #[test]
    fn image_handle_wraps_the_raw_resource_handle() {
        let raw = RawHandle {
            context: 3,
            index: 4,
            generation: 5,
        };
        assert_eq!(ImageHandle::from_raw(raw).raw(), raw);
    }
}
