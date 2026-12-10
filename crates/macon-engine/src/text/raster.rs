//! Glyph đã dàn và rasterize glyph (swash).

use cosmic_text::CacheKey;

use super::TextSystem;
use crate::geometry::Color;

/// Một glyph đã dàn: vị trí bút (pixel vật lý, so với gốc hộp chữ).
pub(crate) struct PlacedGlyph {
    /// Màu của span chứa glyph; `None` dùng màu của đoạn chữ.
    pub(crate) color: Option<Color>,
    pub(crate) key: CacheKey,
    pub(crate) x: i32,
    pub(crate) y: i32,
}

/// Ảnh mặt nạ alpha (1 byte/pixel) của một glyph.
pub(crate) struct GlyphBitmap {
    pub(crate) width: u32,
    pub(crate) height: u32,
    /// Lệch ngang từ vị trí bút tới cạnh trái ảnh.
    pub(crate) left: i32,
    /// Lệch dọc từ đường cơ sở lên cạnh trên ảnh.
    pub(crate) top: i32,
    pub(crate) data: Vec<u8>,
}

/// Kết quả rasterize một glyph.
pub(crate) enum Raster {
    Mask(GlyphBitmap),
    Empty,
    /// Glyph màu (emoji màu...): chưa hỗ trợ, phải được đếm là bị bỏ.
    Unsupported,
}

impl TextSystem {
    /// Rasterize một glyph: ảnh mặt nạ, rỗng (khoảng trắng...), hoặc glyph màu (emoji màu, bitmap)
    /// mà engine CHƯA hỗ trợ vẽ.
    pub(crate) fn rasterize(&mut self, key: CacheKey) -> Raster {
        let Some(image) = self.swash.get_image_uncached(&mut self.fonts, key) else {
            return Raster::Empty;
        };
        if image.content != cosmic_text::SwashContent::Mask {
            return Raster::Unsupported;
        }
        if image.data.is_empty() {
            return Raster::Empty;
        }
        Raster::Mask(GlyphBitmap {
            width: image.placement.width,
            height: image.placement.height,
            left: image.placement.left,
            top: image.placement.top,
            data: image.data,
        })
    }
}
