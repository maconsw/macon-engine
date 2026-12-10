//! PROTOTYPE (spike E4, ADR 0013): handle texture GPU có generation + kiểm context. Chưa dùng ở đường
//! vẽ (đó là E5); chỉ để trả lời các câu hỏi mở của ADR. Chỉ RGBA8, upload đồng bộ, một `Gpu`.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::Error;
use crate::render::Gpu;
use crate::resource::surface_bytes_estimate;

/// Định dạng texture hỗ trợ (spike): RGBA8; sRGB hay tuyến tính quyết định cách GPU đọc khi lấy mẫu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextureFormat {
    /// RGBA8 sRGB (ảnh thường; GPU đổi sang tuyến tính khi lấy mẫu).
    Rgba8Srgb,
    /// RGBA8 tuyến tính (dữ liệu không phải màu: mặt nạ, bản đồ...).
    Rgba8Linear,
}

impl TextureFormat {
    fn to_wgpu(self) -> wgpu::TextureFormat {
        match self {
            Self::Rgba8Srgb => wgpu::TextureFormat::Rgba8UnormSrgb,
            Self::Rgba8Linear => wgpu::TextureFormat::Rgba8Unorm,
        }
    }
}

/// Tay cầm texture: `Copy`, không giải phóng khi bỏ (app gọi `destroy_texture`); gắn với MỘT bộ vẽ.
/// Dùng sai (đã huỷ, của bộ vẽ khác) trả `Err`, không panic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextureHandle(RawHandle);

/// Thông tin một texture đang sống.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextureInfo {
    /// Rộng (pixel).
    pub width: u32,
    /// Cao (pixel).
    pub height: u32,
    /// Định dạng.
    pub format: TextureFormat,
    /// Byte GPU tính vào ngân sách (rộng × cao × 4).
    pub bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct RawHandle {
    pub(crate) context: u64,
    pub(crate) index: u32,
    pub(crate) generation: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HandleError {
    /// Tay cầm của bộ vẽ/bảng khác.
    Foreign,
    /// Đã huỷ (hoặc không tồn tại).
    Stale,
}

impl HandleError {
    fn into_error(self, what: &str) -> Error {
        match self {
            Self::Foreign => Error::Device(format!("{what} handle belongs to another renderer")),
            Self::Stale => Error::Device(format!("{what} handle is stale (destroyed)")),
        }
    }
}

static NEXT_CONTEXT: AtomicU64 = AtomicU64::new(1);

struct Slot<T> {
    generation: u32,
    value: Option<T>,
}

/// Bảng generational: ô được tái dùng nhưng generation tăng nên tay cầm cũ không "sống lại".
pub(crate) struct Table<T> {
    context: u64,
    slots: Vec<Slot<T>>,
    free: Vec<u32>,
}

impl<T> Table<T> {
    pub(crate) fn new() -> Self {
        Self {
            context: NEXT_CONTEXT.fetch_add(1, Ordering::Relaxed),
            slots: Vec::new(),
            free: Vec::new(),
        }
    }

    pub(crate) fn insert(&mut self, value: T) -> RawHandle {
        if let Some(index) = self.free.pop() {
            let slot = &mut self.slots[index as usize];
            slot.value = Some(value);
            RawHandle {
                context: self.context,
                index,
                generation: slot.generation,
            }
        } else {
            let index = self.slots.len() as u32;
            self.slots.push(Slot {
                generation: 0,
                value: Some(value),
            });
            RawHandle {
                context: self.context,
                index,
                generation: 0,
            }
        }
    }

    fn slot_index(&self, h: RawHandle) -> Result<usize, HandleError> {
        if h.context != self.context {
            return Err(HandleError::Foreign);
        }
        match self.slots.get(h.index as usize) {
            Some(s) if s.generation == h.generation && s.value.is_some() => Ok(h.index as usize),
            _ => Err(HandleError::Stale),
        }
    }

    pub(crate) fn get(&self, h: RawHandle) -> Result<&T, HandleError> {
        let i = self.slot_index(h)?;
        self.slots[i].value.as_ref().ok_or(HandleError::Stale)
    }

    pub(crate) fn remove(&mut self, h: RawHandle) -> Result<T, HandleError> {
        let i = self.slot_index(h)?;
        let slot = &mut self.slots[i];
        let value = slot.value.take().ok_or(HandleError::Stale)?;
        slot.generation = slot.generation.wrapping_add(1);
        self.free.push(h.index);
        Ok(value)
    }
}

/// Byte của texture RGBA8 (`None` nếu tràn).
pub(crate) fn texture_bytes(width: u32, height: u32) -> Option<u64> {
    surface_bytes_estimate(width, height, 4, 1)
}

/// Dữ liệu upload phải đúng `width × height × 4` byte và kích thước khác 0.
pub(crate) fn check_upload_len(width: u32, height: u32, len: usize) -> Result<(), Error> {
    if width == 0 || height == 0 {
        return Err(Error::InvalidSize(format!(
            "texture {width}x{height} is empty"
        )));
    }
    match texture_bytes(width, height) {
        Some(expected) if expected == len as u64 => Ok(()),
        _ => Err(Error::InvalidSize(format!(
            "texture {width}x{height} needs {width}*{height}*4 bytes, got {len}"
        ))),
    }
}

/// Vùng cập nhật `size` tại `origin` phải khác rỗng và nằm trọn trong texture `(w, h)`.
pub(crate) fn check_region(
    (w, h): (u32, u32),
    (x, y): (u32, u32),
    (rw, rh): (u32, u32),
) -> Result<(), Error> {
    let fits = rw > 0
        && rh > 0
        && x.checked_add(rw).is_some_and(|end| end <= w)
        && y.checked_add(rh).is_some_and(|end| end <= h);
    if fits {
        Ok(())
    } else {
        Err(Error::InvalidSize(format!(
            "region {rw}x{rh} at ({x},{y}) is outside the {w}x{h} texture"
        )))
    }
}

pub(crate) struct Entry {
    texture: wgpu::Texture,
    width: u32,
    height: u32,
    format: TextureFormat,
    bytes: u64,
}

/// Các texture app tạo, thuộc một `Gpu`.
pub(crate) struct TextureStore {
    table: Table<Entry>,
    bytes: u64,
}

impl TextureStore {
    pub(crate) fn new() -> Self {
        Self {
            table: Table::new(),
            bytes: 0,
        }
    }

    /// Tổng byte GPU của texture app tạo (tính vào ngân sách).
    pub(crate) fn bytes(&self) -> u64 {
        self.bytes
    }
}

impl Gpu {
    fn lost_check(&self) -> Result<(), Error> {
        match self.lost_message() {
            Some(m) => Err(Error::Device(format!("GPU device lost: {m}"))),
            None => Ok(()),
        }
    }

    /// Tạo texture RGBA8 và nạp `rgba` (hàng liên tục, alpha thẳng). Lỗi: `InvalidSize` (rỗng, sai độ
    /// dài, quá giới hạn thiết bị), `Budget` (vượt ngân sách GPU, đã tính cả texture khác), `Device`
    /// (mất device).
    pub(crate) fn create_texture(
        &mut self,
        width: u32,
        height: u32,
        format: TextureFormat,
        rgba: &[u8],
    ) -> Result<TextureHandle, Error> {
        self.lost_check()?;
        check_upload_len(width, height, rgba.len())?;
        let limit = self.core.device.limits().max_texture_dimension_2d;
        if width > limit || height > limit {
            return Err(Error::InvalidSize(format!(
                "texture {width}x{height} exceeds the device limit {limit}"
            )));
        }
        let bytes = texture_bytes(width, height)
            .ok_or_else(|| Error::InvalidSize("texture byte size overflows".into()))?;
        if !self.acct.gpu_fits(self.gpu_bytes_held(), bytes) {
            return Err(Error::Budget(format!(
                "texture {width}x{height} ({bytes} bytes) exceeds the GPU resource budget"
            )));
        }
        let scope = self
            .core
            .device
            .push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let texture = self.core.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("app texture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: format.to_wgpu(),
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        if let Some(e) = pollster::block_on(scope.pop()) {
            return Err(Error::Budget(format!(
                "GPU out of memory creating texture: {e}"
            )));
        }
        write(&self.core.queue, &texture, (0, 0), (width, height), rgba);
        let handle = self.textures.table.insert(Entry {
            texture,
            width,
            height,
            format,
            bytes,
        });
        self.textures.bytes = self.textures.bytes.saturating_add(bytes);
        Ok(TextureHandle(handle))
    }

    /// Thay toàn bộ nội dung (đúng kích thước đã tạo).
    pub(crate) fn update_texture(&mut self, h: TextureHandle, rgba: &[u8]) -> Result<(), Error> {
        self.lost_check()?;
        let e = self
            .textures
            .table
            .get(h.0)
            .map_err(|e| e.into_error("texture"))?;
        check_upload_len(e.width, e.height, rgba.len())?;
        write(
            &self.core.queue,
            &e.texture,
            (0, 0),
            (e.width, e.height),
            rgba,
        );
        Ok(())
    }

    /// Thay một vùng chữ nhật `size` tại `origin`.
    pub(crate) fn update_texture_region(
        &mut self,
        h: TextureHandle,
        origin: (u32, u32),
        size: (u32, u32),
        rgba: &[u8],
    ) -> Result<(), Error> {
        self.lost_check()?;
        let e = self
            .textures
            .table
            .get(h.0)
            .map_err(|e| e.into_error("texture"))?;
        check_region((e.width, e.height), origin, size)?;
        check_upload_len(size.0, size.1, rgba.len())?;
        write(&self.core.queue, &e.texture, origin, size, rgba);
        Ok(())
    }

    /// Giải phóng texture (đưa byte về ngân sách). Huỷ hai lần là `Err`.
    pub(crate) fn destroy_texture(&mut self, h: TextureHandle) -> Result<(), Error> {
        let entry = self
            .textures
            .table
            .remove(h.0)
            .map_err(|e| e.into_error("texture"))?;
        self.textures.bytes = self.textures.bytes.saturating_sub(entry.bytes);
        entry.texture.destroy();
        Ok(())
    }

    /// Thông tin một texture đang sống.
    pub(crate) fn texture_info(&self, h: TextureHandle) -> Result<TextureInfo, Error> {
        let e = self
            .textures
            .table
            .get(h.0)
            .map_err(|e| e.into_error("texture"))?;
        Ok(TextureInfo {
            width: e.width,
            height: e.height,
            format: e.format,
            bytes: e.bytes,
        })
    }

    /// Texture wgpu bên dưới (chỉ cho test đọc về).
    #[cfg(test)]
    pub(crate) fn raw_texture(&self, h: TextureHandle) -> Result<&wgpu::Texture, Error> {
        Ok(&self
            .textures
            .table
            .get(h.0)
            .map_err(|e| e.into_error("texture"))?
            .texture)
    }
}

fn write(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    (x, y): (u32, u32),
    (w, h): (u32, u32),
    rgba: &[u8],
) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d { x, y, z: 0 },
            aspect: wgpu::TextureAspect::All,
        },
        rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(w * 4),
            rows_per_image: Some(h),
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_get_remove_roundtrip() {
        let mut t = Table::<&str>::new();
        let h = t.insert("a");
        assert_eq!(t.get(h), Ok(&"a"));
        assert_eq!(t.remove(h), Ok("a"));
        assert_eq!(t.get(h), Err(HandleError::Stale));
    }

    #[test]
    fn reused_slot_does_not_resurrect_the_old_handle() {
        let mut t = Table::<u32>::new();
        let old = t.insert(1);
        t.remove(old).unwrap();
        let new = t.insert(2);
        assert_eq!(old.index, new.index, "ô được tái dùng");
        assert_ne!(old.generation, new.generation);
        assert_eq!(t.get(old), Err(HandleError::Stale));
        assert_eq!(t.get(new), Ok(&2));
    }

    #[test]
    fn handle_from_another_table_is_foreign() {
        let mut a = Table::<u32>::new();
        let mut b = Table::<u32>::new();
        let ha = a.insert(1);
        let _ = b.insert(2);
        assert_eq!(b.get(ha), Err(HandleError::Foreign));
        assert_eq!(b.remove(ha), Err(HandleError::Foreign));
    }

    #[test]
    fn double_remove_and_forged_index_are_errors_not_panics() {
        let mut t = Table::<u32>::new();
        let h = t.insert(1);
        t.remove(h).unwrap();
        assert_eq!(t.remove(h), Err(HandleError::Stale));
        let forged = RawHandle { index: 999, ..h };
        assert_eq!(t.get(forged), Err(HandleError::Stale));
    }

    #[test]
    fn texture_bytes_checks_overflow() {
        assert_eq!(texture_bytes(4, 2), Some(32));
        assert_eq!(texture_bytes(0, 5), Some(0));
        assert_eq!(texture_bytes(u32::MAX, u32::MAX), None, "2^64 * 4 tràn u64");
    }

    #[test]
    fn upload_len_must_match_exactly() {
        assert!(check_upload_len(2, 2, 16).is_ok());
        assert!(check_upload_len(2, 2, 15).is_err());
        assert!(check_upload_len(2, 2, 17).is_err());
        assert!(check_upload_len(0, 2, 0).is_err());
    }

    #[test]
    fn region_must_fit_inside_the_texture() {
        assert!(check_region((4, 4), (0, 0), (4, 4)).is_ok());
        assert!(check_region((4, 4), (3, 3), (1, 1)).is_ok());
        assert!(check_region((4, 4), (3, 3), (2, 1)).is_err());
        assert!(check_region((4, 4), (u32::MAX, 0), (2, 1)).is_err());
        assert!(check_region((4, 4), (0, 0), (0, 1)).is_err());
    }
}
