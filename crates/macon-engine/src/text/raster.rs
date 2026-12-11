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

/// Ảnh của một glyph: mặt nạ alpha (1 byte/pixel) hoặc, trong `Raster::Color`, RGBA8 alpha thẳng
/// (4 byte/pixel, ĐÃ nhân alpha).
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
    /// Glyph màu dạng bitmap hoặc COLR v0 (CBDT, sbix, lớp màu): RGBA8 đã nhân alpha.
    Color(GlyphBitmap),
    Empty,
    /// Glyph màu mà backend không vẽ được (COLR v1, SVG, hoặc nội dung lạ): không vẽ, phải được đếm.
    Unsupported,
}

impl TextSystem {
    /// Glyph `key` thuộc định dạng màu mà swash không vẽ được (COLR v1, SVG)? Với những glyph này swash
    /// trả hình đơn sắc của glyph nền (hoặc rỗng) mà KHÔNG báo lỗi, nên phải tự đọc bảng.
    fn in_unsupported_color_format(&mut self, key: CacheKey) -> bool {
        let Some(font) = self.fonts.get_font(key.font_id, key.font_weight) else {
            return false;
        };
        let (data, offset) = (font.data(), font.as_swash().offset as usize);
        let table = |tag: &[u8; 4]| super::color::table(data, offset, tag);
        table(b"COLR").is_some_and(|t| super::color::colr_v1_has_glyph(t, key.glyph_id))
            || table(b"SVG ").is_some_and(|t| super::color::svg_has_glyph(t, key.glyph_id))
    }

    /// Font của `key` có bảng `tag` không.
    fn has_table(&mut self, key: CacheKey, tag: &[u8; 4]) -> bool {
        self.fonts
            .get_font(key.font_id, key.font_weight)
            .is_some_and(|font| {
                super::color::table(font.data(), font.as_swash().offset as usize, tag).is_some()
            })
    }

    /// Rasterize một glyph: ảnh mặt nạ, ảnh màu RGBA, rỗng (khoảng trắng...), hoặc glyph màu mà
    /// engine KHÔNG hỗ trợ (COLR v1, SVG).
    pub(crate) fn rasterize(&mut self, key: CacheKey) -> Raster {
        let image = self.swash.get_image_uncached(&mut self.fonts, key);
        let colored = image
            .as_ref()
            .is_some_and(|i| i.content == cosmic_text::SwashContent::Color);
        if !colored && self.in_unsupported_color_format(key) {
            return Raster::Unsupported;
        }
        let Some(image) = image else {
            return Raster::Empty;
        };
        let bitmap = |data: Vec<u8>| GlyphBitmap {
            width: image.placement.width,
            height: image.placement.height,
            left: image.placement.left,
            top: image.placement.top,
            data,
        };
        let pixels = u64::from(image.placement.width) * u64::from(image.placement.height);
        match image.content {
            cosmic_text::SwashContent::Mask if image.data.is_empty() => Raster::Empty,
            cosmic_text::SwashContent::Mask => Raster::Mask(bitmap(image.data.clone())),
            cosmic_text::SwashContent::Color if image.data.len() as u64 == pixels * 4 => {
                let mut data = image.data.clone();
                // Swash (0.2) trả COLR v0 ĐÃ nhân alpha nhưng bitmap (CBDT, sbix) với alpha thẳng; đưa
                // về một quy ước (đã nhân alpha) để backend vẽ dùng một công thức trộn.
                if !self.has_table(key, b"COLR") {
                    for p in data.as_chunks_mut::<4>().0 {
                        let a = u16::from(p[3]);
                        for c in &mut p[..3] {
                            *c = ((u16::from(*c) * a + 127) / 255) as u8;
                        }
                    }
                }
                Raster::Color(bitmap(data))
            }
            _ => Raster::Unsupported,
        }
    }
}
