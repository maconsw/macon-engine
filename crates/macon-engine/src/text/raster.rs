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
    /// Glyph màu mà backend không vẽ được (COLR v1, SVG, hoặc nội dung lạ), hoặc glyph ghép lồng nhau quá giới hạn
    /// (`nesting.rs`): không vẽ, phải được đếm.
    Unsupported,
}

/// Ảnh màu từ nguồn `source` có cần nhân alpha không. `match` đủ mọi biến thể (không `_ =>`): thêm biến
/// thể mới ở swash sẽ làm biên dịch lỗi để người sửa quyết định, thay vì sai alpha âm thầm.
fn premultiply_needed(source: swash::scale::Source) -> bool {
    use swash::scale::Source;
    match source {
        // COLR v0: swash trả sẵn ĐÃ nhân alpha.
        Source::ColorOutline(_) => false,
        // Bitmap (CBDT, sbix) và các nguồn còn lại: alpha thẳng.
        Source::ColorBitmap(_) | Source::Bitmap(_) | Source::Outline => true,
    }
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

    /// Rasterize một glyph: ảnh mặt nạ, ảnh màu RGBA, rỗng (khoảng trắng...), hoặc glyph màu mà
    /// engine KHÔNG vẽ (xem [`Raster::Unsupported`]).
    pub(crate) fn rasterize(&mut self, key: CacheKey) -> Raster {
        let Some(key) = self.admit_nesting(key) else {
            return Raster::Unsupported;
        };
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
        // Lấy quyền sở hữu buffer (không clone): chỉ cần các trường còn lại để dựng bitmap.
        let cosmic_text::SwashImage {
            source,
            content,
            placement,
            data,
        } = image;
        let bitmap = |data: Vec<u8>| GlyphBitmap {
            width: placement.width,
            height: placement.height,
            left: placement.left,
            top: placement.top,
            data,
        };
        let pixels = u64::from(placement.width) * u64::from(placement.height);
        match content {
            cosmic_text::SwashContent::Mask if data.is_empty() => Raster::Empty,
            cosmic_text::SwashContent::Mask => Raster::Mask(bitmap(data)),
            cosmic_text::SwashContent::Color if data.len() as u64 == pixels * 4 => {
                let mut data = data;
                // Swash (0.2) trả COLR v0 (`Source::ColorOutline`) ĐÃ nhân alpha, nhưng bitmap (CBDT,
                // sbix: `Source::ColorBitmap`) với alpha thẳng; đưa về một quy ước (đã nhân alpha) để
                // backend vẽ dùng một công thức trộn. Quyết định theo NGUỒN thực tế của glyph, không theo
                // việc font có bảng COLR (font đa định dạng có cả hai).
                if premultiply_needed(source) {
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
