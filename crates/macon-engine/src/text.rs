//! Đo và dàn chữ bằng cosmic-text. Kiểu của cosmic-text không lộ ra ngoài module này và `render`.

use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use cosmic_text::fontdb;
use cosmic_text::{
    Attrs, Buffer, CacheKey, Fallback, Family, FontSystem, Metrics, PlatformFallback, Shaping,
    SwashCache,
};

use crate::error::Error;
use crate::geometry::Size;

/// Hệ số chiều cao dòng so với cỡ chữ.
const LINE_HEIGHT_FACTOR: f32 = 1.25;

/// Số font tối đa nạp vào một [`TextSystem`]; vượt thì `load_font` trả `Error::Budget`.
pub const MAX_FONTS: usize = 1024;

/// Số tên họ font tối đa trong bảng tên dùng chung của tiến trình (xem `Interner`).
const MAX_INTERNED_NAMES: usize = 4096;

/// Độ dài tối đa (byte) của một tên họ font được đưa vào danh sách dự phòng.
const MAX_FAMILY_NAME: usize = 256;

/// Định danh một font đã nạp vào một [`TextSystem`] (`Copy`, nhỏ). Mang theo hệ thống đã cấp nó:
/// id của hệ thống khác bị coi là "không có font" (xem [`FontMode`]), không bao giờ dùng nhầm sang
/// font cùng chỉ số của hệ thống này.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FontId {
    owner: u64,
    index: u32,
}

/// Mã hệ thống chữ kế tiếp (không bao giờ tái sử dụng trong một tiến trình).
static NEXT_OWNER: AtomicU64 = AtomicU64::new(1);

/// Họ font: họ generic hoặc một font cụ thể đã nạp bằng [`TextSystem::load_font`].
///
/// Tên font tuỳ ý của hệ thống chưa được hỗ trợ (font dự phòng có thể trộn glyph biểu tượng vào
/// chữ thường, vd. Wingdings): muốn dùng font cụ thể, nạp nó từ bộ nhớ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FontFamily {
    /// Sans-serif (mặc định; hệ thống hoặc font đã gán bằng [`TextSystem::set_generic`]).
    #[default]
    SansSerif,
    /// Chữ có chân.
    Serif,
    /// Chữ đơn cách.
    Monospace,
    /// Một font đã nạp.
    Font(FontId),
}

/// Cách xử lý khi font yêu cầu không có hoặc thiếu glyph (dùng bởi [`TextSystem::validate`]).
///
/// Hợp đồng ([`TextSystem::validate`]; `measure`/vẽ không có kênh lỗi nên luôn theo cột `Fallback`):
///
/// | Tình huống | `Fallback` | `Strict` |
/// |---|---|---|
/// | Mọi glyph có trong font yêu cầu | `Ok`, `missing = 0`, `fallback = 0` | `Ok`, như bên trái |
/// | Glyph chỉ có ở font dự phòng (app, rồi font nạp khác, rồi hệ thống) | `Ok`, `fallback += 1` | `Err(Font)` |
/// | Glyph không có ở font nào | `Ok`, `missing += 1`, vẽ `.notdef` của font yêu cầu | `Err(Font)` |
/// | `FontId` lạ (của hệ thống khác) | `Ok`: dùng họ sans-serif | `Err(Font)` |
/// | Họ generic chưa gán và không có font hệ thống | `Ok`, báo cáo như glyph dự phòng/thiếu | `Err(Font)` |
/// | Hệ thống không có font nào (`deterministic()` chưa nạp) | `Err(Font)` | `Err(Font)` |
/// | Cỡ chữ không hợp lệ | `Ok(GlyphReport::default())` | `Ok(GlyphReport::default())` |
///
/// `measure`/vẽ trên hệ thống không có font trả kích thước 0 / không vẽ gì, không panic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FontMode {
    /// Dùng chuỗi dự phòng (font yêu cầu, rồi danh sách của app, rồi hệ thống nếu có) và ĐẾM mọi
    /// glyph không đến từ font yêu cầu hoặc bị thiếu. Glyph thiếu hẳn vẽ bằng `.notdef` của font
    /// yêu cầu (ô vuông/placeholder của font), không thay bằng U+FFFD.
    #[default]
    Fallback,
    /// Không chấp nhận dự phòng: glyph thiếu hoặc lấy từ font khác là lỗi ở nơi có kênh lỗi.
    Strict,
}

/// Cấu hình font. Thứ tự ưu tiên: font yêu cầu, rồi `fallback` theo thứ tự, rồi font hệ thống (chỉ
/// khi hệ thống tạo bằng [`TextSystem::new`]), rồi placeholder (`.notdef`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct FontConfig {
    /// Font dự phòng của ứng dụng, theo thứ tự ưu tiên.
    pub fallback: Vec<FontId>,
    /// Chế độ khi thiếu font/glyph.
    pub mode: FontMode,
}

impl FontConfig {
    /// Đặt danh sách dự phòng.
    #[must_use]
    pub fn with_fallback(mut self, fallback: Vec<FontId>) -> Self {
        self.fallback = fallback;
        self
    }

    /// Đặt chế độ.
    #[must_use]
    pub fn with_mode(mut self, mode: FontMode) -> Self {
        self.mode = mode;
        self
    }
}

/// Số glyph theo nguồn của một lần dàn chữ.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GlyphReport {
    /// Tổng số glyph.
    pub glyphs: usize,
    /// Glyph không có trong bất kỳ font nào (vẽ `.notdef`).
    pub missing: usize,
    /// Glyph lấy từ font khác font yêu cầu (dự phòng).
    pub fallback: usize,
}

/// Bộ đếm cộng dồn từ đường vẽ (`layout`); đọc bằng [`TextSystem::stats`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TextStats {
    /// Glyph thiếu hẳn, đã dàn để vẽ.
    pub glyphs_missing: u64,
    /// Glyph đã dàn từ font dự phòng.
    pub glyphs_fallback: u64,
}

struct LoadedFont {
    id: fontdb::ID,
    family: String,
}

/// Danh sách dự phòng của app, rồi (nếu cho phép) của hệ điều hành.
struct AppFallback {
    common: Vec<&'static str>,
    platform: PlatformFallback,
}

impl Fallback for AppFallback {
    fn common_fallback(&self) -> &[&'static str] {
        &self.common
    }

    fn forbidden_fallback(&self) -> &[&'static str] {
        self.platform.forbidden_fallback()
    }

    fn script_fallback(&self, script: unicode_script::Script, locale: &str) -> &[&'static str] {
        self.platform.script_fallback(script, locale)
    }
}

/// `Fallback` của cosmic-text cần `&'static str`, nên tên họ font phải được giữ suốt đời tiến
/// trình. Bảng này có TRẦN cả số tên lẫn độ dài tên: bộ nhớ rò tối đa
/// `MAX_INTERNED_NAMES * MAX_FAMILY_NAME` byte bất kể app nạp bao nhiêu tên font, thay vì tăng vô
/// hạn theo tên do người dùng cấp. Mỗi tên chỉ cấp phát một lần.
struct Interner {
    names: HashSet<&'static str>,
    cap: usize,
}

impl Interner {
    fn new(cap: usize) -> Self {
        Self {
            names: HashSet::new(),
            cap,
        }
    }

    fn intern(&mut self, name: &str) -> Result<&'static str, Error> {
        if let Some(existing) = self.names.get(name) {
            return Ok(existing);
        }
        if name.len() > MAX_FAMILY_NAME {
            return Err(Error::Budget(format!(
                "font family name longer than {MAX_FAMILY_NAME} bytes"
            )));
        }
        if self.names.len() >= self.cap {
            return Err(Error::Budget(format!(
                "more than {} distinct font family names in fallback lists",
                self.cap
            )));
        }
        let leaked: &'static str = Box::leak(name.to_owned().into_boxed_str());
        self.names.insert(leaked);
        Ok(leaked)
    }
}

fn intern(name: &str) -> Result<&'static str, Error> {
    static NAMES: Mutex<Option<Interner>> = Mutex::new(None);
    let mut guard = NAMES.lock().unwrap_or_else(PoisonError::into_inner);
    guard
        .get_or_insert_with(|| Interner::new(MAX_INTERNED_NAMES))
        .intern(name)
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
    loaded: Vec<LoadedFont>,
    /// Mã của hệ thống này, ghi vào mọi [`FontId`] nó cấp.
    owner: u64,
    config: FontConfig,
    /// Họ generic đã gán rõ (sans, serif, mono).
    generics: [Option<FontId>; 3],
    stats: TextStats,
}

const LOCALE: &str = "en-US";

impl TextSystem {
    fn from_fonts(fonts: FontSystem) -> Self {
        Self {
            fonts,
            swash: SwashCache::new(),
            loaded: Vec::new(),
            owner: NEXT_OWNER.fetch_add(1, Ordering::Relaxed),
            config: FontConfig::default(),
            generics: [None; 3],
            stats: TextStats::default(),
        }
    }

    /// Nạp font hệ thống. Lỗi nếu hệ thống không có font nào. Kết quả dàn chữ phụ thuộc máy; dùng
    /// [`TextSystem::deterministic`] cho golden/headless.
    pub fn new() -> Result<Self, Error> {
        let fonts = FontSystem::new();
        if fonts.db().faces().next().is_none() {
            return Err(Error::Font("no system fonts found".into()));
        }
        Ok(Self::from_fonts(fonts))
    }

    /// Hệ thống chữ KHÔNG có font nào và không đọc font hệ thống: chỉ dùng font app nạp bằng
    /// [`TextSystem::load_font`], locale cố định, nên kết quả không phụ thuộc máy (golden/headless).
    /// Phải nạp ít nhất một font trước khi dàn chữ.
    pub fn deterministic() -> Self {
        let fallback = AppFallback {
            common: Vec::new(),
            platform: PlatformFallback,
        };
        let db = fontdb::Database::new();
        Self::from_fonts(FontSystem::new_with_locale_and_db_and_fallback(
            LOCALE.into(),
            db,
            fallback,
        ))
    }

    /// Chỉ dùng font trong `font_data` (TTF/OTF/TTC), bỏ qua font hệ thống: kết quả dàn chữ và
    /// rasterize không còn phụ thuộc máy, dùng cho golden test. Cả họ `SansSerif`, `Serif` lẫn
    /// `Monospace` đều trỏ về font này. Lỗi nếu dữ liệu không chứa face nào.
    pub fn with_font_data(font_data: Vec<u8>) -> Result<Self, Error> {
        let mut system = Self::deterministic();
        system.load_font(font_data)?;
        Ok(system)
    }

    /// Nạp một font từ bộ nhớ (TTF/OTF/TTC); với TTC chỉ face đầu tiên được cấp [`FontId`]. Font
    /// đầu tiên của hệ thống [`TextSystem::deterministic`] thành sans/serif/mono mặc định; gán lại
    /// bằng [`TextSystem::set_generic`]. Lỗi `Error::Font` nếu dữ liệu không chứa face dùng được
    /// (font rác bị từ chối, hệ thống không đổi).
    pub fn load_font(&mut self, font_data: Vec<u8>) -> Result<FontId, Error> {
        if self.loaded.len() >= MAX_FONTS {
            return Err(Error::Budget(format!("more than {MAX_FONTS} loaded fonts")));
        }
        let before: HashSet<fontdb::ID> = self.fonts.db().faces().map(|f| f.id).collect();
        self.fonts.db_mut().load_font_data(font_data);
        let new = self
            .fonts
            .db()
            .faces()
            .find(|face| !before.contains(&face.id))
            .and_then(|face| {
                face.families
                    .first()
                    .map(|(name, _)| (face.id, name.clone()))
            });
        let Some((id, family)) = new else {
            return Err(Error::Font("font data contains no usable face".into()));
        };
        let font_id = self.mint(self.loaded.len());
        self.loaded.push(LoadedFont { id, family });
        if self.loaded.len() == 1 {
            for generic in [
                FontFamily::SansSerif,
                FontFamily::Serif,
                FontFamily::Monospace,
            ] {
                self.assign_generic(generic, font_id);
            }
        }
        Ok(font_id)
    }

    /// `FontId` của font đã nạp có tên họ `name` (so khớp chính xác).
    pub fn font_by_name(&self, name: &str) -> Option<FontId> {
        self.loaded
            .iter()
            .position(|f| f.family == name)
            .map(|i| self.mint(i))
    }

    /// `FontId` của font thứ `index` của hệ thống này (`index < MAX_FONTS` nên vừa `u32`).
    fn mint(&self, index: usize) -> FontId {
        FontId {
            owner: self.owner,
            index: index as u32,
        }
    }

    /// Font đã nạp ứng với `id`; `None` nếu id do hệ thống khác cấp hoặc không còn.
    fn font(&self, id: FontId) -> Option<&LoadedFont> {
        if id.owner != self.owner {
            return None;
        }
        self.loaded.get(id.index as usize)
    }

    /// Gán họ generic (`SansSerif`, `Serif`, `Monospace`) cho một font đã nạp. Lỗi nếu `family` không
    /// phải generic hoặc `font` lạ.
    pub fn set_generic(&mut self, family: FontFamily, font: FontId) -> Result<(), Error> {
        if self.font(font).is_none() {
            return Err(Error::Font("unknown font id".into()));
        }
        if matches!(family, FontFamily::Font(_)) {
            return Err(Error::Font("only generic families can be assigned".into()));
        }
        self.assign_generic(family, font);
        Ok(())
    }

    fn assign_generic(&mut self, family: FontFamily, font: FontId) {
        let Some(name) = self.font(font).map(|f| f.family.clone()) else {
            return;
        };
        let slot = match family {
            FontFamily::SansSerif => {
                self.fonts.db_mut().set_sans_serif_family(name);
                0
            }
            FontFamily::Serif => {
                self.fonts.db_mut().set_serif_family(name);
                1
            }
            FontFamily::Monospace => {
                self.fonts.db_mut().set_monospace_family(name);
                2
            }
            FontFamily::Font(_) => return,
        };
        self.generics[slot] = Some(font);
    }

    /// Đặt cấu hình font (danh sách dự phòng + chế độ). Lỗi nếu có `FontId` lạ (cấu hình cũ giữ
    /// nguyên). Dựng lại bộ dàn chữ nội bộ nên cache dàn chữ/glyph bị xoá.
    pub fn set_font_config(&mut self, config: FontConfig) -> Result<(), Error> {
        let mut common = Vec::new();
        for id in &config.fallback {
            let font = self
                .font(*id)
                .ok_or_else(|| Error::Font("unknown font id in fallback list".into()))?;
            common.push(intern(&font.family)?);
        }
        // Danh sách của hệ điều hành đứng sau danh sách của app.
        common.extend_from_slice(PlatformFallback.common_fallback());
        let placeholder = FontSystem::new_with_locale_and_db_and_fallback(
            LOCALE.into(),
            fontdb::Database::new(),
            AppFallback {
                common: Vec::new(),
                platform: PlatformFallback,
            },
        );
        let (locale, db) = std::mem::replace(&mut self.fonts, placeholder).into_locale_and_db();
        self.fonts = FontSystem::new_with_locale_and_db_and_fallback(
            locale,
            db,
            AppFallback {
                common,
                platform: PlatformFallback,
            },
        );
        self.swash = SwashCache::new();
        self.config = config;
        Ok(())
    }

    /// Cấu hình font hiện tại.
    pub fn font_config(&self) -> &FontConfig {
        &self.config
    }

    /// Bộ đếm cộng dồn từ đường vẽ (glyph thiếu, glyph dự phòng).
    pub fn stats(&self) -> TextStats {
        self.stats
    }

    /// Dàn `text` rồi báo số glyph thiếu/dự phòng. Theo [`FontMode`]: `Fallback` trả báo cáo;
    /// `Strict` trả `Error::Font` nếu font yêu cầu không có, có glyph thiếu hoặc glyph lấy từ font
    /// khác. Cỡ chữ không hợp lệ (không dàn được) trả báo cáo rỗng.
    pub fn validate(&mut self, text: &str, style: &TextStyle) -> Result<GlyphReport, Error> {
        if self.fonts.db().faces().next().is_none() {
            return Err(Error::Font("no fonts loaded".into()));
        }
        let primary = self.primary_font(style.family);
        if primary.is_none() && self.config.mode == FontMode::Strict {
            return Err(Error::Font("requested font is not available".into()));
        }
        let Some(buffer) = self.shape(text, style, 1.0) else {
            return Ok(GlyphReport::default());
        };
        let report = report_of(&buffer, primary);
        if self.config.mode == FontMode::Strict && (report.missing > 0 || report.fallback > 0) {
            return Err(Error::Font(format!(
                "strict font mode: {} missing and {} fallback glyph(s) of {}",
                report.missing, report.fallback, report.glyphs
            )));
        }
        Ok(report)
    }

    /// Face font mà `family` yêu cầu; `None` nếu không có (id lạ, hoặc generic chưa gán và không có
    /// font hệ thống phù hợp).
    fn primary_font(&self, family: FontFamily) -> Option<fontdb::ID> {
        let generic = |f: Family<'_>| {
            let query = fontdb::Query {
                families: &[f],
                ..fontdb::Query::default()
            };
            self.fonts.db().query(&query)
        };
        match family {
            FontFamily::SansSerif => generic(Family::SansSerif),
            FontFamily::Serif => generic(Family::Serif),
            FontFamily::Monospace => generic(Family::Monospace),
            FontFamily::Font(id) => self.font(id).map(|f| f.id),
        }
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
        let report = report_of(&buffer, self.primary_font(style.family));
        self.stats.glyphs_missing += report.missing as u64;
        self.stats.glyphs_fallback += report.fallback as u64;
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
        // cosmic-text panic khi không có face nào; không font thì không có gì để dàn.
        self.fonts.db().faces().next()?;
        let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(size, line_height(size)));
        let max_width = style
            .max_width
            .map(|w| w * scale)
            .filter(|w| w.is_finite() && *w >= 0.0);
        buffer.set_size(max_width, None);
        let family = match style.family {
            FontFamily::SansSerif => Family::SansSerif,
            FontFamily::Serif => Family::Serif,
            FontFamily::Monospace => Family::Monospace,
            // Id lạ: dùng sans-serif (chế độ `Strict` báo lỗi ở `validate`).
            FontFamily::Font(id) => self
                .font(id)
                .map_or(Family::SansSerif, |f| Family::Name(&f.family)),
        };
        buffer.set_text(text, &Attrs::new().family(family), Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.fonts, true);
        Some(buffer)
    }
}

/// Đếm glyph thiếu (`glyph_id == 0`) và glyph lấy từ font khác `primary`.
fn report_of(buffer: &Buffer, primary: Option<fontdb::ID>) -> GlyphReport {
    let mut report = GlyphReport::default();
    for run in buffer.layout_runs() {
        for glyph in run.glyphs {
            report.glyphs += 1;
            if glyph.glyph_id == 0 {
                report.missing += 1;
            } else if primary.is_some_and(|p| p != glyph.font_id) {
                report.fallback += 1;
            }
        }
    }
    report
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

    const TEST_PRIMARY: &[u8] = include_bytes!("../tests/fonts/MaconTestPrimary.ttf");
    const TEST_ONE: &[u8] = include_bytes!("../tests/fonts/MaconTestFallbackOne.ttf");
    const TEST_TWO: &[u8] = include_bytes!("../tests/fonts/MaconTestFallbackTwo.ttf");

    /// Font (theo `FontId`) thực sự dùng cho từng glyph của `text`.
    fn fonts_used(system: &mut TextSystem, text: &str, style: &TextStyle) -> Vec<FontId> {
        let buffer = system.shape(text, style, 1.0).expect("valid size");
        buffer
            .layout_runs()
            .flat_map(|run| run.glyphs.iter().map(|g| g.font_id).collect::<Vec<_>>())
            .map(|id| {
                let i = system
                    .loaded
                    .iter()
                    .position(|f| f.id == id)
                    .expect("loaded");
                system.mint(i)
            })
            .collect()
    }

    #[test]
    fn interner_is_bounded_when_fed_ten_thousand_distinct_names() {
        let mut interner = Interner::new(64);
        let mut ok = 0;
        for i in 0..10_000 {
            if interner.intern(&format!("family-{i}")).is_ok() {
                ok += 1;
            }
        }
        assert_eq!(ok, 64);
        assert_eq!(interner.names.len(), 64);
        // Tên đã có vẫn tra được; tên quá dài bị từ chối ngay cả khi bảng còn chỗ.
        assert!(interner.intern("family-0").is_ok());
        let mut roomy = Interner::new(64);
        assert!(roomy.intern(&"x".repeat(MAX_FAMILY_NAME + 1)).is_err());
        assert!(roomy.intern(&"x".repeat(MAX_FAMILY_NAME)).is_ok());
    }

    #[test]
    fn interning_the_same_name_twice_allocates_once() {
        let mut interner = Interner::new(8);
        let a = interner.intern("Same").unwrap();
        let b = interner.intern("Same").unwrap();
        assert!(std::ptr::eq(a, b));
        assert_eq!(interner.names.len(), 1);
    }

    #[test]
    fn fallback_order_is_the_apps_order() {
        let mut system = TextSystem::deterministic();
        let primary = system.load_font(TEST_PRIMARY.to_vec()).unwrap();
        let one = system.load_font(TEST_ONE.to_vec()).unwrap();
        let two = system.load_font(TEST_TWO.to_vec()).unwrap();
        let style = TextStyle::new(16.0).family(FontFamily::Font(primary));
        // "x" có trong cả One và Two (Primary không có): font đứng trước trong danh sách thắng.
        system
            .set_font_config(FontConfig::default().with_fallback(vec![one, two]))
            .unwrap();
        assert_eq!(fonts_used(&mut system, "x", &style), vec![one]);
        system
            .set_font_config(FontConfig::default().with_fallback(vec![two, one]))
            .unwrap();
        assert_eq!(fonts_used(&mut system, "x", &style), vec![two]);
        // "n" chỉ có trong One: danh sách [two, one] vẫn đi tới One.
        assert_eq!(fonts_used(&mut system, "n", &style), vec![one]);
        // Font yêu cầu luôn đứng đầu.
        assert_eq!(fonts_used(&mut system, "a", &style), vec![primary]);
    }

    #[test]
    fn layout_counts_missing_and_fallback_into_stats() {
        let mut system = TextSystem::deterministic();
        let primary = system.load_font(TEST_PRIMARY.to_vec()).unwrap();
        let one = system.load_font(TEST_ONE.to_vec()).unwrap();
        let style = TextStyle::new(16.0).family(FontFamily::Font(primary));
        assert_eq!(system.stats(), TextStats::default());
        system.layout("abc", &style, 1.0);
        assert_eq!(system.stats(), TextStats::default());
        // Không font nào phủ Cyrillic: 3 glyph thiếu.
        system.layout("\u{416}\u{416}\u{416}", &style, 1.0);
        assert_eq!(system.stats().glyphs_missing, 3);
        assert_eq!(system.stats().glyphs_fallback, 0);
        // "xyz" lấy từ One (danh sách của app): 3 glyph dự phòng, không thêm glyph thiếu.
        system
            .set_font_config(FontConfig::default().with_fallback(vec![one]))
            .unwrap();
        system.layout("xyz", &style, 1.0);
        assert_eq!(system.stats().glyphs_missing, 3);
        assert_eq!(system.stats().glyphs_fallback, 3);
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
