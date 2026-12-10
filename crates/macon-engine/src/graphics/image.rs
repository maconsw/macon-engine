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

use std::io::Cursor;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::Error;

/// Giới hạn khi giải mã một ảnh.
///
/// `#[non_exhaustive]`: dựng bằng [`DecodeLimits::new`] hoặc `default()` rồi đổi trường.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct DecodeLimits {
    /// Tổng byte giải mã tối đa: bộ đệm của bộ giải mã cộng ảnh RGBA8 kết quả (đỉnh bộ nhớ).
    pub max_decoded_bytes: u64,
    /// Cạnh tối đa (pixel). `create_image` kiểm lại với giới hạn texture thật của GPU.
    pub max_dimension: u32,
}

impl DecodeLimits {
    /// Giới hạn với `max_decoded_bytes` byte và cạnh tối đa `max_dimension` pixel.
    pub const fn new(max_decoded_bytes: u64, max_dimension: u32) -> Self {
        Self {
            max_decoded_bytes,
            max_dimension,
        }
    }
}

impl Default for DecodeLimits {
    /// 256 MiB và 16384 pixel mỗi cạnh: giá trị TẠM (provisional), chưa đo (Q5 của E5); ứng dụng
    /// đặt giới hạn riêng bằng [`DecodeLimits::new`].
    fn default() -> Self {
        Self::new(256 << 20, 16384)
    }
}

/// Ảnh RGBA8 (alpha thẳng) trong bộ nhớ CPU, rẻ để sao chép (dữ liệu chia sẻ bằng `Arc`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedImage {
    width: u32,
    height: u32,
    rgba: Arc<[u8]>,
}

impl DecodedImage {
    /// Dựng từ RGBA8 `width x height`. Lỗi nếu kích thước là 0 hoặc `rgba.len() != width*height*4`
    /// (tính có kiểm tràn).
    pub fn from_rgba8(width: u32, height: u32, rgba: Vec<u8>) -> Result<Self, Error> {
        let expected = rgba8_len(width, height)?;
        if rgba.len() as u64 != expected {
            return Err(Error::InvalidSize(format!(
                "{width}x{height} RGBA8 needs {expected} bytes, got {}",
                rgba.len()
            )));
        }
        Ok(Self {
            width,
            height,
            rgba: rgba.into(),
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

/// Giải mã PNG trong `data` thành RGBA8 theo `limits`.
///
/// Header được đọc và kiểm kích thước/byte **trước** khi cấp phát bộ đệm giải mã. Lỗi: dữ liệu không
/// phải PNG, cụt, sai CRC → [`Error::Image`]; vượt `limits` (cạnh hoặc byte) → [`Error::Budget`].
pub fn decode_png(data: &[u8], limits: &DecodeLimits) -> Result<DecodedImage, Error> {
    let allowance = usize::try_from(limits.max_decoded_bytes).unwrap_or(usize::MAX);
    let mut decoder =
        png::Decoder::new_with_limits(Cursor::new(data), png::Limits { bytes: allowance });
    // EXPAND: bảng màu, xám < 8 bit và tRNS thành 8 bit/kênh; STRIP_16: 16 bit thành 8 bit.
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    // Gamma/ICC/text không dùng: bỏ qua để không cấp phát và giải nén dữ liệu phụ.
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    let mut reader = decoder.read_info().map_err(map_png_error)?;

    let (width, height) = reader.info().size();
    if width > limits.max_dimension || height > limits.max_dimension {
        return Err(Error::Budget(format!(
            "PNG is {width}x{height}, above the limit of {} pixels per side",
            limits.max_dimension
        )));
    }
    let rgba_len = rgba8_len(width, height)?;
    let (color, depth) = reader.output_color_type();
    if depth != png::BitDepth::Eight {
        return Err(Error::Image(format!(
            "unexpected PNG output depth {depth:?}"
        )));
    }
    let source_len = reader
        .output_buffer_size()
        .and_then(|n| u64::try_from(n).ok())
        .ok_or_else(|| Error::Budget(format!("{width}x{height} PNG output size overflows")))?;
    // Đỉnh bộ nhớ: bộ đệm giải mã, cộng ảnh RGBA8 nếu phải chuyển kiểu màu.
    let needs_conversion = color != png::ColorType::Rgba;
    let peak = if needs_conversion {
        source_len.checked_add(rgba_len)
    } else {
        Some(source_len)
    }
    .ok_or_else(|| Error::Budget("PNG decoded size overflows".into()))?;
    if peak > limits.max_decoded_bytes {
        return Err(Error::Budget(format!(
            "PNG {width}x{height} needs {peak} bytes to decode, above the limit of {}",
            limits.max_decoded_bytes
        )));
    }

    let mut buffer = vec![0u8; source_len as usize];
    let frame = reader.next_frame(&mut buffer).map_err(map_png_error)?;
    buffer.truncate(frame.buffer_size());
    let rgba = to_rgba8(color, buffer, rgba_len as usize)?;
    DecodedImage::from_rgba8(width, height, rgba)
}

fn map_png_error(error: png::DecodingError) -> Error {
    match error {
        png::DecodingError::LimitsExceeded => {
            Error::Budget("PNG exceeds the decoder memory limit".into())
        }
        other => Error::Image(format!("cannot decode PNG: {other}")),
    }
}

/// Đổi một pixel nguồn sang RGBA8.
type Expand = fn(&[u8]) -> [u8; 4];

/// Chuyển dữ liệu 8 bit/kênh của `color` sang RGBA8 dài `rgba_len`.
fn to_rgba8(color: png::ColorType, data: Vec<u8>, rgba_len: usize) -> Result<Vec<u8>, Error> {
    let expected_pixels = rgba_len / 4;
    let (channels, expand): (usize, Expand) = match color {
        png::ColorType::Rgba => (4, |p| [p[0], p[1], p[2], p[3]]),
        png::ColorType::Rgb => (3, |p| [p[0], p[1], p[2], 255]),
        png::ColorType::GrayscaleAlpha => (2, |p| [p[0], p[0], p[0], p[1]]),
        png::ColorType::Grayscale => (1, |p| [p[0], p[0], p[0], 255]),
        png::ColorType::Indexed => {
            return Err(Error::Image("palette PNG was not expanded".into()));
        }
    };
    if data.len() != expected_pixels * channels {
        return Err(Error::Image(format!(
            "PNG decoded to {} bytes, expected {}",
            data.len(),
            expected_pixels * channels
        )));
    }
    if color == png::ColorType::Rgba {
        return Ok(data);
    }
    let mut out = Vec::with_capacity(rgba_len);
    for pixel in data.chunks_exact(channels) {
        out.extend_from_slice(&expand(pixel));
    }
    Ok(out)
}

/// Tay cầm tới một ảnh do bộ vẽ sở hữu. `Copy`, không giữ dữ liệu.
///
/// Mang `generation` để tay cầm cũ không "sống lại" khi ô được tái dùng, và id của bộ vẽ (context)
/// để từ chối tay cầm của bộ vẽ khác. Tay cầm sai, đã giải phóng hoặc của bộ vẽ khác luôn là
/// [`Error::InvalidHandle`], không panic. Lớp mỏng trên bảng tay cầm của bộ vẽ để sau này bọc được
/// `TextureHandle` mà API không đổi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ImageHandle {
    context: u64,
    index: u32,
    generation: u32,
}

/// Id duy nhất cho mỗi bộ vẽ (GPU context) trong tiến trình.
#[cfg_attr(not(test), allow(dead_code))] // nối vào bộ vẽ ở bước GPU của E5.3
pub(crate) fn next_context_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

#[cfg_attr(not(test), allow(dead_code))] // nối vào bộ vẽ ở bước GPU của E5.3
struct Slot<T> {
    generation: u32,
    value: Option<T>,
}

/// Bảng generational của một bộ vẽ: cấp, tra và thu hồi `ImageHandle`. Ô có generation chạm
/// `u32::MAX` bị loại bỏ (không tái dùng) để tay cầm cũ không bao giờ trùng tay cầm mới.
#[cfg_attr(not(test), allow(dead_code))] // nối vào bộ vẽ ở bước GPU của E5.3
pub(crate) struct ImageTable<T> {
    context: u64,
    slots: Vec<Slot<T>>,
    free: Vec<u32>,
}

#[cfg_attr(not(test), allow(dead_code))] // nối vào bộ vẽ ở bước GPU của E5.3
impl<T> ImageTable<T> {
    pub(crate) fn new(context: u64) -> Self {
        Self {
            context,
            slots: Vec::new(),
            free: Vec::new(),
        }
    }

    /// Số mục đang sống.
    pub(crate) fn len(&self) -> usize {
        self.slots.iter().filter(|s| s.value.is_some()).count()
    }

    pub(crate) fn insert(&mut self, value: T) -> Result<ImageHandle, Error> {
        let index = match self.free.pop() {
            Some(index) => index,
            None => {
                let index = u32::try_from(self.slots.len())
                    .map_err(|_| Error::Budget("too many images".into()))?;
                self.slots.push(Slot {
                    generation: 0,
                    value: None,
                });
                index
            }
        };
        let slot = &mut self.slots[index as usize];
        slot.value = Some(value);
        Ok(ImageHandle {
            context: self.context,
            index,
            generation: slot.generation,
        })
    }

    fn slot(&self, handle: ImageHandle) -> Result<&Slot<T>, Error> {
        if handle.context != self.context {
            return Err(Error::InvalidHandle(
                "image handle belongs to another renderer".into(),
            ));
        }
        match self.slots.get(handle.index as usize) {
            Some(slot) if slot.generation == handle.generation && slot.value.is_some() => Ok(slot),
            _ => Err(Error::InvalidHandle(
                "image handle is released or unknown".into(),
            )),
        }
    }

    pub(crate) fn get(&self, handle: ImageHandle) -> Result<&T, Error> {
        self.slot(handle).map(|slot| {
            slot.value
                .as_ref()
                .expect("slot() only returns occupied slots")
        })
    }

    /// Thu hồi ô và trả giá trị; tay cầm cũ không còn hợp lệ (gọi lần hai là `Err`).
    pub(crate) fn remove(&mut self, handle: ImageHandle) -> Result<T, Error> {
        self.slot(handle)?;
        let slot = &mut self.slots[handle.index as usize];
        let value = slot
            .value
            .take()
            .expect("slot() checked the slot is occupied");
        if let Some(next) = slot.generation.checked_add(1) {
            slot.generation = next;
            self.free.push(handle.index);
        }
        Ok(value)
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
    fn handle_roundtrip_and_double_release() {
        let mut table = ImageTable::new(next_context_id());
        let handle = table.insert("a").expect("insert");
        assert_eq!(table.get(handle), Ok(&"a"));
        assert_eq!(table.remove(handle), Ok("a"));
        assert!(matches!(table.get(handle), Err(Error::InvalidHandle(_))));
        assert!(matches!(table.remove(handle), Err(Error::InvalidHandle(_))));
        assert_eq!(table.len(), 0);
    }

    #[test]
    fn reused_slot_does_not_resurrect_the_old_handle() {
        let mut table = ImageTable::new(next_context_id());
        let old = table.insert(1).expect("insert");
        table.remove(old).expect("remove");
        let new = table.insert(2).expect("insert");
        assert_ne!(old, new);
        assert!(matches!(table.get(old), Err(Error::InvalidHandle(_))));
        assert_eq!(table.get(new), Ok(&2));
    }

    #[test]
    fn handle_from_another_table_is_rejected() {
        let mut a = ImageTable::new(next_context_id());
        let b = ImageTable::<u8>::new(next_context_id());
        let handle = a.insert(1).expect("insert");
        assert!(matches!(b.get(handle), Err(Error::InvalidHandle(_))));
    }

    #[test]
    fn forged_index_is_rejected_not_panicking() {
        let mut table = ImageTable::<u8>::new(7);
        let forged = ImageHandle {
            context: 7,
            index: u32::MAX,
            generation: 0,
        };
        assert!(matches!(table.get(forged), Err(Error::InvalidHandle(_))));
        assert!(matches!(table.remove(forged), Err(Error::InvalidHandle(_))));
    }

    #[test]
    fn slot_with_exhausted_generation_is_retired() {
        let mut table = ImageTable::new(1);
        let first = table.insert(1).expect("insert");
        table.slots[0].generation = u32::MAX;
        let last = ImageHandle {
            generation: u32::MAX,
            ..first
        };
        assert_eq!(table.remove(last), Ok(1));
        // Ô không quay lại danh sách rảnh: lần cấp kế dùng ô mới, tay cầm cũ vẫn bị từ chối.
        let next = table.insert(2).expect("insert");
        assert_ne!(next.index, last.index);
        assert!(matches!(table.get(last), Err(Error::InvalidHandle(_))));
    }
}
