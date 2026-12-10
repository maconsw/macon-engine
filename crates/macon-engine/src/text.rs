//! Đo và dàn chữ bằng cosmic-text. Kiểu của cosmic-text không lộ ra ngoài module này và `render`.

use cosmic_text::fontdb;
use cosmic_text::{Attrs, Buffer, CacheKey, Family, FontSystem, Metrics, Shaping, SwashCache};

use crate::error::Error;
use crate::geometry::Size;

/// Hệ số chiều cao dòng so với cỡ chữ.
const LINE_HEIGHT_FACTOR: f32 = 1.25;

/// Họ font. Chỉ họ generic: tên font tuỳ ý để sau (font dự phòng có thể trộn glyph biểu tượng
/// vào chữ thường, vd. Wingdings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FontFamily {
    /// Sans-serif của hệ thống (Segoe UI trên Windows).
    #[default]
    SansSerif,
    /// Chữ đơn cách.
    Monospace,
}

/// Kiểu chữ.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextStyle {
    /// Cỡ chữ (dp). Không hợp lệ (NaN, vô cực, ≤ 0) thì không vẽ chữ; lớn hơn `MAX_FONT_DP` bị kẹp
    /// ở đó (cả `measure` lẫn vẽ).
    pub size: f32,
    /// Họ font.
    pub family: FontFamily,
    /// Chiều rộng tối đa trước khi xuống dòng (dp); `None` là không xuống dòng.
    pub max_width: Option<f32>,
}

impl TextStyle {
    /// Sans-serif cỡ `size` dp, không xuống dòng.
    pub const fn new(size: f32) -> Self {
        Self {
            size,
            family: FontFamily::SansSerif,
            max_width: None,
        }
    }

    /// Đặt chiều rộng tối đa (dp).
    #[must_use]
    pub const fn wrapped(mut self, max_width: f32) -> Self {
        self.max_width = Some(max_width);
        self
    }

    /// Đặt họ font.
    #[must_use]
    pub const fn family(mut self, family: FontFamily) -> Self {
        self.family = family;
        self
    }
}

/// Một glyph đã dàn: vị trí bút (pixel vật lý, so với gốc hộp chữ).
pub(crate) struct PlacedGlyph {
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

/// Hệ thống chữ: font hệ thống + bộ rasterize glyph.
///
/// Giới hạn: glyph MÀU (emoji màu, font bitmap) chưa được hỗ trợ; chúng không được vẽ và được đếm
/// trong `Diagnostics::glyphs_unsupported`. Chữ thường và emoji đơn sắc vẽ bình thường.
pub struct TextSystem {
    fonts: FontSystem,
    swash: SwashCache,
}

impl TextSystem {
    /// Nạp font hệ thống. Lỗi nếu hệ thống không có font nào.
    pub fn new() -> Result<Self, Error> {
        let fonts = FontSystem::new();
        if fonts.db().faces().next().is_none() {
            return Err(Error::Font("no system fonts found".into()));
        }
        Ok(Self {
            fonts,
            swash: SwashCache::new(),
        })
    }

    /// Chỉ dùng font trong `font_data` (TTF/OTF/TTC), bỏ qua font hệ thống: kết quả dàn chữ và
    /// rasterize không còn phụ thuộc máy, dùng cho golden test. Cả họ `SansSerif` lẫn `Monospace`
    /// đều trỏ về font này. Lỗi nếu dữ liệu không chứa face nào.
    pub fn with_font_data(font_data: Vec<u8>) -> Result<Self, Error> {
        let mut db = fontdb::Database::new();
        db.load_font_data(font_data);
        let family = db
            .faces()
            .next()
            .and_then(|face| face.families.first())
            .map(|(name, _)| name.clone())
            .ok_or_else(|| Error::Font("font data contains no usable face".into()))?;
        db.set_sans_serif_family(family.clone());
        db.set_monospace_family(family);
        // Locale cố định để không phụ thuộc cấu hình máy.
        let fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
        Ok(Self {
            fonts,
            swash: SwashCache::new(),
        })
    }

    /// Kích thước (dp) của `text` khi dàn theo `style`. Chữ rỗng cao đúng một dòng.
    pub fn measure(&mut self, text: &str, style: &TextStyle) -> Size {
        let Some(buffer) = self.shape(text, style, 1.0) else {
            return Size::new(0.0, 0.0);
        };
        let mut width = 0.0_f32;
        let mut lines = 0_u32;
        for run in buffer.layout_runs() {
            width = width.max(run.line_w);
            lines += 1;
        }
        Size::new(
            width,
            lines.max(1) as f32 * line_height(effective_size(style.size).unwrap_or(0.0)),
        )
    }

    /// Dàn `text` ở cỡ vật lý `style.size * scale`; glyph có vị trí bút làm tròn pixel.
    pub(crate) fn layout(&mut self, text: &str, style: &TextStyle, scale: f32) -> Vec<PlacedGlyph> {
        let mut glyphs = Vec::new();
        let Some(buffer) = self.shape(text, style, scale) else {
            return glyphs;
        };
        for run in buffer.layout_runs() {
            let baseline = run.line_y.round() as i32;
            for glyph in run.glyphs {
                let physical = glyph.physical((0.0, 0.0), 1.0);
                glyphs.push(PlacedGlyph {
                    key: physical.cache_key,
                    x: physical.x,
                    y: baseline + physical.y,
                });
            }
        }
        glyphs
    }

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

    /// `None` nếu cỡ chữ không hợp lệ (NaN, vô cực, ≤ 0): không dàn, không vẽ gì. Cỡ quá lớn bị
    /// kẹp ở `MAX_FONT_DP` (dp, trước khi nhân scale).
    fn shape(&mut self, text: &str, style: &TextStyle, scale: f32) -> Option<Buffer> {
        let size = effective_size(style.size)? * scale;
        if !size.is_finite() {
            return None;
        }
        let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(size, line_height(size)));
        let max_width = style
            .max_width
            .map(|w| w * scale)
            .filter(|w| w.is_finite() && *w >= 0.0);
        buffer.set_size(max_width, None);
        let family = match style.family {
            FontFamily::SansSerif => Family::SansSerif,
            FontFamily::Monospace => Family::Monospace,
        };
        buffer.set_text(text, &Attrs::new().family(family), Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.fonts, true);
        Some(buffer)
    }
}

/// Cỡ chữ tối đa (dp). Kẹp theo dp TRƯỚC khi nhân scale để `measure` (scale 1) và vẽ (mọi scale)
/// luôn khớp nhau; ở scale 8 glyph vẫn vừa trong atlas 2048 px.
pub const MAX_FONT_DP: f32 = 256.0;

/// Cỡ chữ (dp) thực sự dùng: `None` nếu không hợp lệ (NaN, vô cực, ≤ 0), ngược lại kẹp ở
/// `MAX_FONT_DP`.
fn effective_size(size: f32) -> Option<f32> {
    (size.is_finite() && size > 0.0).then(|| size.min(MAX_FONT_DP))
}

fn line_height(size: f32) -> f32 {
    size * LINE_HEIGHT_FACTOR
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Không có font hệ thống (vd. runner Linux trống) thì bỏ qua test, có ghi rõ.
    fn system() -> Option<TextSystem> {
        match TextSystem::new() {
            Ok(system) => Some(system),
            Err(e) => {
                // CI đặt MACON_REQUIRE_GPU để thiếu font là lỗi, không phải bỏ qua im lặng.
                assert!(
                    std::env::var_os("MACON_REQUIRE_GPU").is_none(),
                    "MACON_REQUIRE_GPU set but no system fonts: {e}"
                );
                eprintln!("SKIPPED: {e}");
                None
            }
        }
    }

    const STYLE: TextStyle = TextStyle::new(16.0);

    fn notdef_count(system: &mut TextSystem, text: &str) -> usize {
        system
            .layout(text, &STYLE, 1.0)
            .iter()
            .filter(|g| g.key.glyph_id == 0)
            .count()
    }

    #[test]
    fn vietnamese_letters_have_no_notdef() {
        let Some(mut system) = system() else { return };
        for text in ["Ặ", "ữ", "Đ", "đ", VIETNAMESE_LETTERS] {
            assert_eq!(notdef_count(&mut system, text), 0, "{text}");
        }
    }

    #[test]
    fn nfc_and_nfd_measure_the_same() {
        let Some(mut system) = system() else { return };
        // (NFC, NFD) cho Ặ, ữ và một cụm từ.
        let pairs = [
            ("\u{1EB6}", "A\u{0323}\u{0306}"),
            ("\u{1EEF}", "u\u{031B}\u{0303}"),
            (
                "Ti\u{1EBF}ng Vi\u{1EC7}t",
                "Tie\u{0302}\u{0301}ng Vie\u{0302}\u{0323}t",
            ),
        ];
        for (nfc, nfd) in pairs {
            let a = system.measure(nfc, &STYLE).width;
            let b = system.measure(nfd, &STYLE).width;
            assert!((a - b).abs() < 0.5, "{nfc}: {a} vs {b}");
        }
    }

    #[test]
    fn wrapping_stays_within_max_width() {
        let Some(mut system) = system() else { return };
        let text = "Nguyễn Thị Ánh Tuyết đang học tiếng Việt ở thành phố Hồ Chí Minh";
        let single = system.measure(text, &STYLE);
        let wrapped = system.measure(text, &STYLE.wrapped(150.0));
        assert!(wrapped.width <= 150.0, "{}", wrapped.width);
        assert!(wrapped.height > single.height);
    }

    #[test]
    fn measure_is_independent_of_scale_in_dp() {
        let Some(mut system) = system() else { return };
        let one = system.measure("Đặng", &STYLE);
        let two: f32 = system.layout("Đặng", &STYLE, 2.0).len() as f32;
        assert!(one.width > 0.0);
        assert_eq!(two, 4.0); // cùng số glyph ở scale 2
    }

    #[test]
    fn empty_text_is_one_line_high() {
        let Some(mut system) = system() else { return };
        let size = system.measure("", &STYLE);
        assert_eq!(size.width, 0.0);
        assert_eq!(size.height, 20.0);
    }

    #[test]
    fn embedded_font_has_no_notdef_and_rejects_garbage() {
        let font = include_bytes!("../tests/fonts/BeVietnamPro-Regular.ttf").to_vec();
        let mut system = TextSystem::with_font_data(font).expect("embedded font");
        for text in ["Ặ", "ữ", "Đ", "đ", VIETNAMESE_LETTERS] {
            assert_eq!(notdef_count(&mut system, text), 0, "{text}");
        }
        assert!(TextSystem::with_font_data(vec![0; 16]).is_err());
    }

    #[test]
    fn style_builders() {
        let style = TextStyle::new(12.0)
            .wrapped(80.0)
            .family(FontFamily::Monospace);
        assert_eq!(style.max_width, Some(80.0));
        assert_eq!(style.family, FontFamily::Monospace);
    }

    const VIETNAMESE_LETTERS: &str = "aàáảãạăằắẳẵặâầấẩẫậbcdđeèéẻẽẹêềếểễệghiìíỉĩịklmnoòóỏõọôồốổỗộơờớởỡợpqrstuùúủũụưừứửữựvxyỳýỷỹỵAÀÁẢÃẠĂẰẮẲẴẶÂẦẤẨẪẬBCDĐEÈÉẺẼẸÊỀẾỂỄỆGHIÌÍỈĨỊKLMNOÒÓỎÕỌÔỒỐỔỖỘƠỜỚỞỠỢPQRSTUÙÚỦŨỤƯỪỨỬỮỰVXYỲÝỶỸỴ";

    #[test]
    fn oversized_font_is_clamped_consistently_in_dp() {
        let Some(mut system) = system() else { return };
        // measure (scale 1) và vẽ ở mọi scale phải theo cùng một cỡ đã kẹp, tính bằng dp.
        let huge = system.measure("Hello", &TextStyle::new(600.0));
        let cap = system.measure("Hello", &TextStyle::new(MAX_FONT_DP));
        assert_eq!(huge, cap, "measure phải dùng cỡ đã kẹp");
        let glyph_height = |system: &mut TextSystem, scale: f32| {
            let placed = system.layout("W", &TextStyle::new(300.0), scale);
            match system.rasterize(placed[0].key) {
                Raster::Mask(bitmap) => bitmap.height as f32,
                _ => panic!("W phải có ảnh mặt nạ"),
            }
        };
        let (one, two) = (
            glyph_height(&mut system, 1.0),
            glyph_height(&mut system, 2.0),
        );
        let ratio = two / one;
        assert!(
            (ratio - 2.0).abs() < 0.1,
            "scale 2 phải gấp đôi scale 1, được {ratio}"
        );
    }

    /// Chụp vị trí glyph (glyph_id, x, y) của font nhúng ở vài scale. DÙNG ĐỂ GHIM hành vi hiện tại
    /// trước khi đổi `TextSystem` (E6a): đổi `layout`/`shape` mà kết quả đổi thì test này phải báo.
    fn glyph_snapshot(text: &str, size: f32, scale: f32) -> Vec<(u16, i32, i32)> {
        let font = include_bytes!("../tests/fonts/BeVietnamPro-Regular.ttf").to_vec();
        let mut system = TextSystem::with_font_data(font).expect("embedded font");
        system
            .layout(text, &TextStyle::new(size), scale)
            .iter()
            .map(|g| (g.key.glyph_id, g.x, g.y))
            .collect()
    }

    #[test]
    fn pinned_glyph_layout_of_embedded_font() {
        for ((text, size, scale), expected) in PIN_CASES.iter().zip(PIN_EXPECTED) {
            assert_eq!(
                &glyph_snapshot(text, *size, *scale),
                expected,
                "{text:?} {size} @{scale}"
            );
        }
    }

    const PIN_CASES: &[(&str, f32, f32)] = &[
        ("Việt Nam", 16.0, 1.0),
        ("Việt Nam", 16.0, 1.5),
        ("Vie\u{0302}\u{0323}t", 16.0, 1.0),
        ("AVAVAV To", 24.0, 1.0),
        ("Xin chào thế giới", 14.0, 2.0),
    ];
    const PIN_EXPECTED: &[&[(u16, i32, i32)]] = &[
        &[
            (137, 0, 16),
            (214, 11, 16),
            (194, 15, 16),
            (271, 25, 16),
            (401, 32, 16),
            (77, 35, 16),
            (156, 47, 16),
            (232, 57, 16),
        ],
        &[
            (137, 0, 24),
            (214, 17, 24),
            (194, 23, 24),
            (271, 37, 24),
            (401, 48, 24),
            (77, 53, 24),
            (156, 71, 24),
            (232, 86, 24),
        ],
        &[(137, 0, 16), (214, 11, 16), (194, 15, 16), (271, 25, 16)],
        &[
            (1, 0, 24),
            (137, 15, 24),
            (1, 30, 24),
            (137, 45, 24),
            (1, 60, 24),
            (137, 76, 24),
            (401, 93, 24),
            (115, 98, 24),
            (237, 112, 24),
        ],
        &[
            (143, 0, 28),
            (214, 20, 28),
            (233, 27, 28),
            (401, 43, 28),
            (180, 50, 28),
            (212, 67, 28),
            (172, 83, 28),
            (237, 101, 28),
            (401, 119, 28),
            (271, 126, 28),
            (212, 138, 28),
            (193, 154, 28),
            (401, 171, 28),
            (207, 178, 28),
            (214, 196, 28),
            (250, 203, 28),
            (214, 221, 28),
        ],
    ];
}
