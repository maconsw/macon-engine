//! Đo và dàn chữ bằng cosmic-text. Kiểu của cosmic-text không lộ ra ngoài module này và `render`.

use std::collections::HashSet;
use std::sync::atomic::Ordering;

use cosmic_text::fontdb;
use cosmic_text::{FontSystem, PlatformFallback, SwashCache};

use crate::error::Error;
use crate::memory::{CacheError, MemoryLedger};

mod cache;
mod caret;
mod color;
mod fallback;
mod font;
mod footprint;
mod layout;
mod raster;
mod report;
mod shaping;
mod style;
use cache::ScanResistantCache;
pub use caret::{Affinity, CaretPosition};
use fallback::AppFallback;
pub use font::{DEFAULT_MAX_FONT_BYTES, FontConfig, FontFamily, FontId, FontMode, MAX_FONTS};
use font::{LoadedFont, NEXT_OWNER, WINDOWS_DEFAULT_GENERICS, system_font_bytes};
pub use layout::{Span, TextLayout, TextLayoutError};
pub(crate) use layout::{spans_for_draw, validate_spans};
pub(crate) use raster::{PlacedGlyph, Raster};
pub use report::{GlyphReport, TextStats};
pub use style::{FontStyle, FontWeight, MAX_FONT_DP, TextStyle};

/// Hệ thống chữ: font hệ thống + bộ rasterize glyph.
///
/// Glyph màu bitmap (CBDT, sbix) và COLR v0 được vẽ bằng atlas RGBA. Giới hạn: COLR v1 và SVG không
/// vẽ được: chúng không được vẽ và được đếm trong `Diagnostics::glyphs_unsupported`. Chữ thường và
/// emoji đơn sắc vẽ bình thường.
pub struct TextSystem {
    fonts: FontSystem,
    swash: SwashCache,
    loaded: Vec<LoadedFont>,
    /// Face do app nạp bằng `load_font` (không phải font hệ điều hành); `system_font` bỏ qua chúng.
    app_faces: HashSet<fontdb::ID>,
    /// Mã của hệ thống này, ghi vào mọi [`FontId`] nó cấp.
    owner: u64,
    config: FontConfig,
    /// Họ generic đã gán rõ (sans, serif, mono).
    generics: [Option<FontId>; 3],
    stats: TextStats,
    cache: ScanResistantCache,
    font_bytes: u64,
    max_font_bytes: u64,
    /// `true` khi hệ thống đọc font của hệ điều hành ([`TextSystem::new`]).
    has_system_fonts: bool,
    /// Số lần bố cục lấy từ bộ nhớ đệm (cộng dồn; profiler đọc hiệu hai thời điểm). Không nằm trong
    /// `TextStats` vì struct đó chưa `#[non_exhaustive]` (ADR 0017 mục 1.3).
    layout_cache_hits: u64,
}

const LOCALE: &str = "en-US";

impl TextSystem {
    fn from_fonts(fonts: FontSystem) -> Self {
        Self {
            fonts,
            swash: SwashCache::new(),
            loaded: Vec::new(),
            app_faces: HashSet::new(),
            owner: NEXT_OWNER.fetch_add(1, Ordering::Relaxed),
            config: FontConfig::default(),
            generics: [None; 3],
            stats: TextStats::default(),
            cache: ScanResistantCache::default(),
            font_bytes: 0,
            max_font_bytes: DEFAULT_MAX_FONT_BYTES,
            has_system_fonts: false,
            layout_cache_hits: 0,
        }
    }

    /// Nạp font hệ thống. Lỗi nếu hệ thống không có font nào. Trên Windows, họ generic được đặt theo
    /// font có thật: `SansSerif` = Segoe UI, `Serif` = Times New Roman, `Monospace` = Cascadia Mono
    /// (không có thì Consolas); họ nào không có font thì giữ mặc định của cosmic-text. Nền tảng khác
    /// giữ mặc định của cosmic-text. Kết quả dàn chữ phụ thuộc máy; dùng
    /// [`TextSystem::deterministic`] cho golden/headless.
    pub fn new() -> Result<Self, Error> {
        let fonts = FontSystem::new();
        if fonts.db().faces().next().is_none() {
            return Err(Error::Font("no system fonts found".into()));
        }
        let mut system = Self::from_fonts(fonts);
        system.has_system_fonts = true;
        system.stats.system_font_bytes = system_font_bytes(system.fonts.db());
        if cfg!(windows) {
            system.apply_default_generics(WINDOWS_DEFAULT_GENERICS);
        }
        Ok(system)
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

    /// Gắn bộ nhớ đệm bố cục vào sổ cái `ledger` (cache `"macon.text_layout"`, loại `TextLayout`):
    /// từ đây mọi mục được đặt trước trong sổ trước khi lưu (ADR 0017 QĐ-12.3, QĐ-13). Runner của
    /// engine gọi lúc khởi tạo; `TextSystem` dùng độc lập thì không gắn và chỉ theo giới hạn riêng.
    pub(crate) fn attach_memory(&mut self, ledger: &MemoryLedger) -> Result<(), CacheError> {
        self.cache.attach(ledger)
    }

    /// Đuổi bố cục cũ nhất cho tới khi vừa hạn mức hiện tại trong sổ (gọi ngay sau khi hạn mức giảm).
    pub(crate) fn fit_memory(&mut self) {
        self.cache.fit();
    }

    /// Đối chiếu bộ nhớ của cache với sổ (mỗi khung): tính phần dựng lười, báo số thật, tự đuổi nếu vượt.
    pub(crate) fn reconcile_memory(&mut self) {
        self.cache.reconcile();
    }
}

#[cfg(test)]
mod bench_draw;
#[cfg(test)]
mod cache_tests;
#[cfg(test)]
mod tests;
