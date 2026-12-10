//! Đo và dàn chữ bằng cosmic-text. Kiểu của cosmic-text không lộ ra ngoài module này và `render`.

use std::collections::HashSet;
use std::fmt;
use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use cosmic_text::fontdb;
use cosmic_text::{
    Attrs, Buffer, CacheKey, Fallback, Family, FontSystem, Metrics, PlatformFallback, Shaping,
    SwashCache,
};

use crate::error::Error;
use crate::geometry::{Color, Size};

/// Hệ số chiều cao dòng so với cỡ chữ.
const LINE_HEIGHT_FACTOR: f32 = 1.25;

/// Ngân sách mặc định (byte) cho font app nạp bằng `load_font`: 256 MiB.
pub const DEFAULT_MAX_FONT_BYTES: u64 = 256 * 1024 * 1024;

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
    /// Tổng byte font app đã nạp bằng `load_font` (tính vào ngân sách).
    pub font_bytes: u64,
    /// Ước lượng byte font hệ thống (kích thước tệp, mỗi tệp một lần); không tính vào ngân sách vì
    /// hệ điều hành sở hữu chúng. Bằng 0 với `deterministic()`.
    pub system_font_bytes: u64,
    /// Số lần shaping thật đã chạy (đắt nhất của đường chữ); bố cục lấy từ bộ nhớ đệm không tính.
    pub shapes: u64,
}

/// Một khoảng của văn bản có thuộc tính riêng. Trong E6a các span dùng chung family/weight/style của
/// [`TextStyle`] và chỉ đổi cỡ và/hoặc màu, nên không làm tách lần shaping (ligature, kerning, cụm
/// ký tự đi xuyên ranh giới span).
#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    /// Khoảng byte UTF-8 trong chuỗi; phải nằm trong chuỗi, ở ranh giới ký tự, không rỗng, không
    /// chồng span khác.
    pub range: Range<usize>,
    /// Cỡ chữ (dp) của khoảng này; `None` dùng cỡ của [`TextStyle`]. Hợp lệ như `TextStyle::size`.
    pub size: Option<f32>,
    /// Màu của khoảng này; `None` dùng màu của đoạn chữ.
    pub color: Option<Color>,
}

impl Span {
    /// Span phủ `range`, chưa đổi gì.
    pub fn new(range: Range<usize>) -> Self {
        Self {
            range,
            size: None,
            color: None,
        }
    }

    /// Đặt cỡ chữ (dp).
    #[must_use]
    pub fn with_size(mut self, size: f32) -> Self {
        self.size = Some(size);
        self
    }

    /// Đặt màu.
    #[must_use]
    pub fn with_color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// Dữ liệu dựng `TextLayout` không hợp lệ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextLayoutError {
    /// Cỡ chữ của kiểu hoặc của một span không hợp lệ (NaN, vô cực, ≤ 0).
    InvalidSize,
    /// Span vượt quá độ dài chuỗi hoặc `start > end`.
    SpanOutOfRange,
    /// Đầu hoặc cuối span không ở ranh giới ký tự UTF-8.
    SpanNotOnCharBoundary,
    /// Span rỗng (phủ 0 byte).
    SpanEmpty,
    /// Hai span chồng lên nhau.
    SpanOverlap,
    /// Hệ thống chữ không có font nào (`deterministic()` chưa nạp font).
    NoFonts,
    /// Chế độ `Strict`: font yêu cầu không có (id lạ hoặc họ generic chưa gán).
    FontUnavailable,
    /// Chế độ `Strict`: có glyph thiếu hoặc glyph lấy từ font khác font yêu cầu.
    StrictGlyphs {
        /// Số glyph thiếu hẳn.
        missing: usize,
        /// Số glyph lấy từ font dự phòng.
        fallback: usize,
    },
}

impl fmt::Display for TextLayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidSize => "invalid font size",
            Self::SpanOutOfRange => "span out of range",
            Self::SpanNotOnCharBoundary => "span not on a char boundary",
            Self::SpanEmpty => "span is empty",
            Self::SpanOverlap => "spans overlap",
            Self::NoFonts => "no fonts loaded",
            Self::FontUnavailable => "requested font is not available (strict mode)",
            Self::StrictGlyphs { .. } => "missing or fallback glyphs (strict mode)",
        })
    }
}

impl std::error::Error for TextLayoutError {}

mod caret;
pub use caret::{Affinity, CaretPosition};

/// Bố cục chữ đã dựng MỘT lần: nguồn duy nhất cho số đo và cho glyph được vẽ (cùng một lần
/// shaping), nên kích thước đo và hình vẽ không thể lệch nhau.
///
/// `Clone` rẻ (chia sẻ bố cục đã shape): bộ nhớ đệm của [`TextSystem`] trả lại cùng một bố cục cho
/// mọi lần `measure`/`layout_text` với cùng văn bản, kiểu và span.
#[derive(Clone)]
pub struct TextLayout {
    buffer: Arc<Buffer>,
    /// Chuỗi đã dựng layout (chỉ số caret/chọn tính trên chuỗi này).
    text: Arc<str>,
    /// Chiều cao dòng (dp) của chuỗi rỗng.
    base_line: f32,
    /// Điểm dừng caret, tính lười ở lần hỏi đầu tiên (chia sẻ giữa các bản sao).
    stops: Arc<OnceLock<Vec<caret::LineStops>>>,
    /// Span đã sắp theo `range.start`.
    spans: Arc<[Span]>,
    /// Byte đầu của từng dòng (đoạn) trong chuỗi gốc.
    line_starts: Arc<[usize]>,
    scale: f32,
    size: Size,
    lines: usize,
    report: GlyphReport,
}

impl TextLayout {
    /// Số glyph thiếu/dự phòng của bố cục này so với font yêu cầu.
    pub fn glyph_report(&self) -> GlyphReport {
        self.report
    }

    /// Kích thước (dp) của hộp chữ.
    pub fn size(&self) -> Size {
        self.size
    }

    /// Số dòng đã dàn (tối thiểu 1).
    pub fn line_count(&self) -> usize {
        self.lines
    }

    /// Glyph đã dàn, vị trí bút làm tròn pixel, kèm màu span.
    pub(crate) fn placed_glyphs(&self) -> Vec<PlacedGlyph> {
        let mut glyphs = Vec::new();
        for run in self.buffer.layout_runs() {
            let baseline = run.line_y.round() as i32;
            let line_start = self.line_starts.get(run.line_i).copied().unwrap_or(0);
            for glyph in run.glyphs {
                let physical = glyph.physical((0.0, 0.0), 1.0);
                glyphs.push(PlacedGlyph {
                    color: self.color_at(line_start + glyph.start),
                    key: physical.cache_key,
                    x: physical.x,
                    y: baseline + physical.y,
                });
            }
        }
        glyphs
    }

    fn color_at(&self, byte: usize) -> Option<Color> {
        let i = self.spans.partition_point(|s| s.range.end <= byte);
        self.spans
            .get(i)
            .filter(|s| s.range.start <= byte)
            .and_then(|s| s.color)
    }

    /// Hệ số tỉ lệ đã dùng khi dàn (1 cho số đo dp).
    #[allow(dead_code)]
    pub(crate) fn scale(&self) -> f32 {
        self.scale
    }
}

/// Kiểm và sắp span; trả bản đã sắp.
fn checked_spans(text: &str, spans: &[Span]) -> Result<Vec<Span>, TextLayoutError> {
    let mut sorted = spans.to_vec();
    for span in &sorted {
        let Range { start, end } = span.range;
        if start > end || end > text.len() {
            return Err(TextLayoutError::SpanOutOfRange);
        }
        if start == end {
            return Err(TextLayoutError::SpanEmpty);
        }
        if !text.is_char_boundary(start) || !text.is_char_boundary(end) {
            return Err(TextLayoutError::SpanNotOnCharBoundary);
        }
        if span.size.is_some_and(|s| effective_size(s).is_none()) {
            return Err(TextLayoutError::InvalidSize);
        }
    }
    sorted.sort_by_key(|s| s.range.start);
    if sorted.windows(2).any(|w| w[0].range.end > w[1].range.start) {
        return Err(TextLayoutError::SpanOverlap);
    }
    Ok(sorted)
}

/// Span dùng để vẽ `text` (có thể đã bị cắt ngắn so với chuỗi gốc): cắt span vượt `text`, rồi kiểm.
/// Span sai (chỉ xảy ra khi trường `spans` bị gán trực tiếp, bỏ qua `with_spans`) bị bỏ hết: chữ
/// vẫn vẽ, không màu/cỡ riêng, không panic.
pub(crate) fn spans_for_draw(text: &str, spans: &[Span]) -> Vec<Span> {
    let clipped: Vec<Span> = spans
        .iter()
        .filter(|s| s.range.start < text.len())
        .map(|s| Span {
            range: s.range.start..s.range.end.min(text.len()),
            ..s.clone()
        })
        .collect();
    checked_spans(text, &clipped).unwrap_or_default()
}

/// Kiểm span của `text` (không đổi chúng).
pub(crate) fn validate_spans(text: &str, spans: &[Span]) -> Result<(), TextLayoutError> {
    checked_spans(text, spans).map(|_| ())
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

/// Số bố cục tối đa giữ trong bộ nhớ đệm của một [`TextSystem`].
const LAYOUT_CACHE_CAP: usize = 64;

/// Văn bản dài hơn (byte) thì không đưa vào bộ nhớ đệm.
const LAYOUT_CACHE_MAX_TEXT: usize = 16 * 1024;

/// Một [`Span`] ở dạng so sánh được: (đầu, cuối, bit của cỡ, bit của màu).
type SpanKey = (usize, usize, Option<u32>, Option<[u32; 4]>);

/// Khoá bộ nhớ đệm: mọi thứ ảnh hưởng đến kết quả shaping/bố cục (số thực so theo bit).
#[derive(Clone, PartialEq, Eq)]
struct LayoutKey {
    text: String,
    size: u32,
    family: FontFamily,
    max_width: Option<u32>,
    spans: Vec<SpanKey>,
    scale: u32,
}

impl LayoutKey {
    fn new(text: &str, style: &TextStyle, spans: &[Span], scale: f32) -> Self {
        Self {
            text: text.to_owned(),
            size: style.size.to_bits(),
            family: style.family,
            max_width: style.max_width.map(f32::to_bits),
            spans: spans
                .iter()
                .map(|s| {
                    (
                        s.range.start,
                        s.range.end,
                        s.size.map(f32::to_bits),
                        s.color.map(|c| [c.r, c.g, c.b, c.a].map(f32::to_bits)),
                    )
                })
                .collect(),
            scale: scale.to_bits(),
        }
    }
}

/// Bộ nhớ đệm LRU nhỏ các bố cục đã shape (mới dùng nhất đứng cuối).
#[derive(Default)]
struct LayoutCache {
    entries: Vec<(LayoutKey, TextLayout)>,
}

impl LayoutCache {
    fn get(&mut self, key: &LayoutKey) -> Option<TextLayout> {
        let i = self.entries.iter().position(|(k, _)| k == key)?;
        let entry = self.entries.remove(i);
        let layout = entry.1.clone();
        self.entries.push(entry);
        Some(layout)
    }

    fn insert(&mut self, key: LayoutKey, layout: TextLayout) {
        if self.entries.len() >= LAYOUT_CACHE_CAP {
            self.entries.remove(0);
        }
        self.entries.push((key, layout));
    }

    fn clear(&mut self) {
        self.entries.clear();
    }
}

/// Kiểu chữ.
///
/// Hướng đoạn (BiDi) luôn là `Auto` (ký tự mạnh đầu tiên quyết định): hướng `Ltr`/`Rtl` tường minh
/// CHƯA hỗ trợ (cosmic-text 0.19 gọi `BidiInfo::new(line, None)`, không cho đặt mức đoạn; không dùng
/// hack chèn LRM/RLM). Xem `docs/research/e6b-text.md`.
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
    cache: LayoutCache,
    font_bytes: u64,
    max_font_bytes: u64,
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
            cache: LayoutCache::default(),
            font_bytes: 0,
            max_font_bytes: DEFAULT_MAX_FONT_BYTES,
        }
    }

    /// Nạp font hệ thống. Lỗi nếu hệ thống không có font nào. Kết quả dàn chữ phụ thuộc máy; dùng
    /// [`TextSystem::deterministic`] cho golden/headless.
    pub fn new() -> Result<Self, Error> {
        let fonts = FontSystem::new();
        if fonts.db().faces().next().is_none() {
            return Err(Error::Font("no system fonts found".into()));
        }
        let mut system = Self::from_fonts(fonts);
        system.stats.system_font_bytes = system_font_bytes(system.fonts.db());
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

    /// Nạp một font từ bộ nhớ (TTF/OTF/TTC); với TTC chỉ face đầu tiên được cấp [`FontId`]. Font
    /// đầu tiên của hệ thống [`TextSystem::deterministic`] thành sans/serif/mono mặc định; gán lại
    /// bằng [`TextSystem::set_generic`]. Lỗi `Error::Font` nếu dữ liệu không chứa face dùng được
    /// (font rác bị từ chối, hệ thống không đổi).
    pub fn load_font(&mut self, font_data: Vec<u8>) -> Result<FontId, Error> {
        if self.loaded.len() >= MAX_FONTS {
            return Err(Error::Budget(format!("more than {MAX_FONTS} loaded fonts")));
        }
        let size = font_data.len() as u64;
        if self.font_bytes.saturating_add(size) > self.max_font_bytes {
            return Err(Error::Budget(format!(
                "loading {size} bytes of font data would exceed the font budget \
                 ({} of {} bytes used)",
                self.font_bytes, self.max_font_bytes
            )));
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
        self.cache.clear();
        self.font_bytes += size;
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
        self.cache.clear();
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
        self.cache.clear();
        self.config = config;
        Ok(())
    }

    /// Cấu hình font hiện tại.
    pub fn font_config(&self) -> &FontConfig {
        &self.config
    }

    /// Bộ đếm cộng dồn từ đường vẽ (glyph thiếu, glyph dự phòng).
    pub fn stats(&self) -> TextStats {
        TextStats {
            font_bytes: self.font_bytes,
            ..self.stats
        }
    }

    /// Đặt ngân sách byte cho font nạp bằng `load_font` (mặc định [`DEFAULT_MAX_FONT_BYTES`]).
    /// `Error::Budget` nếu font đã nạp vượt mức mới (ngân sách giữ nguyên).
    pub fn set_font_byte_budget(&mut self, max_bytes: u64) -> Result<(), Error> {
        if self.font_bytes > max_bytes {
            return Err(Error::Budget(format!(
                "{} bytes of fonts already loaded exceed the new budget of {max_bytes}",
                self.font_bytes
            )));
        }
        self.max_font_bytes = max_bytes;
        Ok(())
    }

    /// Ngân sách byte font hiện tại.
    pub fn font_byte_budget(&self) -> u64 {
        self.max_font_bytes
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
        self.build_layout(text, style, Vec::new(), 1.0)
            .map_or(Size::new(0.0, 0.0), |layout| layout.size())
    }

    /// Dàn `text` ở cỡ vật lý `style.size * scale`; glyph có vị trí bút làm tròn pixel. Đường vẽ dùng
    /// `layout_spans`; hàm này giữ cho test.
    #[cfg(test)]
    pub(crate) fn layout(&mut self, text: &str, style: &TextStyle, scale: f32) -> Vec<PlacedGlyph> {
        self.layout_spans(text, style, &[], scale)
    }

    /// Như `layout` nhưng có span (đã kiểm). Đếm glyph thiếu/dự phòng vào `stats`.
    pub(crate) fn layout_spans(
        &mut self,
        text: &str,
        style: &TextStyle,
        spans: &[Span],
        scale: f32,
    ) -> Vec<PlacedGlyph> {
        let Some(layout) = self.build_layout(text, style, spans.to_vec(), scale) else {
            return Vec::new();
        };
        let report = report_of(&layout.buffer, self.primary_font(style.family));
        self.stats.glyphs_missing += report.missing as u64;
        self.stats.glyphs_fallback += report.fallback as u64;
        layout.placed_glyphs()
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
        self.shape_spans(text, style, &[], scale)
    }

    /// Như `shape` nhưng với span (đã kiểm và sắp theo `checked_spans`). Không có span thì dùng
    /// `set_text` như trước để kết quả không đổi.
    fn shape_spans(
        &mut self,
        text: &str,
        style: &TextStyle,
        spans: &[Span],
        scale: f32,
    ) -> Option<Buffer> {
        let size = effective_size(style.size)? * scale;
        if !size.is_finite() {
            return None;
        }
        // cosmic-text panic khi không có face nào; không font thì không có gì để dàn.
        self.fonts.db().faces().next()?;
        self.stats.shapes += 1;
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
        let base = Attrs::new().family(family);
        if spans.is_empty() {
            buffer.set_text(text, &base, Shaping::Advanced, None);
        } else {
            let mut segments: Vec<(&str, Attrs)> = Vec::with_capacity(spans.len() * 2 + 1);
            let mut at = 0;
            for span in spans {
                if span.range.start > at {
                    segments.push((&text[at..span.range.start], base.clone()));
                }
                let attrs = match span.size.and_then(effective_size) {
                    Some(dp) => {
                        let px = dp * scale;
                        base.clone().metrics(Metrics::new(px, line_height(px)))
                    }
                    None => base.clone(),
                };
                segments.push((&text[span.range.clone()], attrs));
                at = span.range.end;
            }
            if at < text.len() {
                segments.push((&text[at..], base.clone()));
            }
            buffer.set_rich_text(segments, &base, Shaping::Advanced, None);
        }
        buffer.shape_until_scroll(&mut self.fonts, true);
        Some(buffer)
    }

    /// Dựng bố cục ở `scale`. `None` nếu cỡ chữ của kiểu không hợp lệ. `spans` đã qua `checked_spans`.
    fn build_layout(
        &mut self,
        text: &str,
        style: &TextStyle,
        spans: Vec<Span>,
        scale: f32,
    ) -> Option<TextLayout> {
        // Văn bản rất dài không vào bộ nhớ đệm: giữ khoá + bố cục của nó tốn hơn lợi.
        if text.len() > LAYOUT_CACHE_MAX_TEXT {
            return self.shape_layout(text, style, spans, scale);
        }
        let key = LayoutKey::new(text, style, &spans, scale);
        if let Some(hit) = self.cache.get(&key) {
            return Some(hit);
        }
        let layout = self.shape_layout(text, style, spans, scale)?;
        self.cache.insert(key, layout.clone());
        Some(layout)
    }

    /// Shape và dựng bố cục (không qua bộ nhớ đệm).
    fn shape_layout(
        &mut self,
        text: &str,
        style: &TextStyle,
        spans: Vec<Span>,
        scale: f32,
    ) -> Option<TextLayout> {
        let buffer = self.shape_spans(text, style, &spans, scale)?;
        let report = report_of(&buffer, self.primary_font(style.family));
        let mut width = 0.0_f32;
        let mut lines = 0_usize;
        let mut runs_height = 0.0_f32;
        for run in buffer.layout_runs() {
            width = width.max(run.line_w);
            runs_height += run.line_height;
            lines += 1;
        }
        let base_line = line_height(effective_size(style.size).unwrap_or(0.0));
        let height = if spans.is_empty() {
            lines.max(1) as f32 * base_line
        } else if lines == 0 {
            base_line
        } else {
            runs_height / scale
        };
        let mut line_starts = Vec::with_capacity(buffer.lines.len());
        let mut offset = 0;
        for line in &buffer.lines {
            line_starts.push(offset);
            offset += line.text().len() + line.ending().as_str().len();
        }
        Some(TextLayout {
            buffer: Arc::new(buffer),
            text: text.into(),
            base_line,
            stops: Arc::new(OnceLock::new()),
            spans: spans.into(),
            line_starts: line_starts.into(),
            scale,
            size: Size::new(width / scale, height),
            lines: lines.max(1),
            report,
        })
    }

    /// Dựng bố cục của `text` với `spans` (cỡ/màu theo khoảng) MỘT lần; số đo và glyph vẽ lấy từ
    /// chính bố cục này. Dữ liệu sai bị từ chối ngay.
    pub fn layout_text(
        &mut self,
        text: &str,
        style: &TextStyle,
        spans: &[Span],
    ) -> Result<TextLayout, TextLayoutError> {
        let spans = checked_spans(text, spans)?;
        if self.fonts.db().faces().next().is_none() {
            return Err(TextLayoutError::NoFonts);
        }
        let strict = self.config.mode == FontMode::Strict;
        if strict && self.primary_font(style.family).is_none() {
            return Err(TextLayoutError::FontUnavailable);
        }
        let layout = self
            .build_layout(text, style, spans, 1.0)
            .ok_or(TextLayoutError::InvalidSize)?;
        let report = layout.report;
        if strict && (report.missing > 0 || report.fallback > 0) {
            return Err(TextLayoutError::StrictGlyphs {
                missing: report.missing,
                fallback: report.fallback,
            });
        }
        Ok(layout)
    }
}

/// Ước lượng tổng byte font của `db`: kích thước tệp (mỗi đường dẫn một lần) hoặc dữ liệu nhị phân.
fn system_font_bytes(db: &fontdb::Database) -> u64 {
    let mut paths = HashSet::new();
    let mut total = 0u64;
    for face in db.faces() {
        match &face.source {
            fontdb::Source::Binary(data) => total += data.as_ref().as_ref().len() as u64,
            fontdb::Source::File(path) => {
                if paths.insert(path.clone()) {
                    total += std::fs::metadata(path).map_or(0, |m| m.len());
                }
            }
            fontdb::Source::SharedFile(path, data) => {
                if paths.insert(path.clone()) {
                    total += data.as_ref().as_ref().len() as u64;
                }
            }
        }
    }
    total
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
    fn drawing_at_scale_one_reuses_the_measured_layout_and_other_scales_shape_once() {
        let mut system = TextSystem::with_font_data(TEST_PRIMARY.to_vec()).unwrap();
        let style = TextStyle::new(16.0);
        let text = "abc def ghi";
        let size = system.measure(text, &style);
        assert_eq!(system.stats().shapes, 1);
        // Vẽ ở scale 1 lấy glyph từ chính bố cục đã shape lúc đo (và lúc hỏi caret).
        let glyphs = system.layout(text, &style, 1.0);
        let _ = system.layout_text(text, &style, &[]).unwrap();
        assert_eq!(glyphs.len(), 11);
        assert_eq!(system.stats().shapes, 1, "scale 1 must not reshape");
        // Scale khác 1: vị trí bút làm tròn theo pixel vật lý (pin E6a.0) nên phải shape ở cỡ vật
        // lý; mỗi (văn bản, kiểu, scale) chỉ một lần dù vẽ nhiều khung.
        for _ in 0..3 {
            let _ = system.layout(text, &style, 2.0);
        }
        assert_eq!(system.stats().shapes, 2);
        assert_eq!(system.measure(text, &style), size, "measure stays in dp");
        assert_eq!(system.stats().shapes, 2);
    }

    #[test]
    fn draw_path_in_strict_mode_still_draws_and_counts() {
        // Đường vẽ không có kênh lỗi: Strict không làm mất glyph, chỉ ghi vào `stats` để app thấy.
        let mut system = TextSystem::deterministic();
        let primary = system.load_font(TEST_PRIMARY.to_vec()).unwrap();
        system
            .set_font_config(FontConfig::default().with_mode(FontMode::Strict))
            .unwrap();
        let style = TextStyle::new(16.0).family(FontFamily::Font(primary));
        let glyphs = system.layout("a\u{416}", &style, 1.0);
        assert_eq!(glyphs.len(), 2);
        assert_eq!(system.stats().glyphs_missing, 1);
    }

    #[test]
    fn layout_counts_missing_and_fallback_into_stats() {
        let mut system = TextSystem::deterministic();
        let primary = system.load_font(TEST_PRIMARY.to_vec()).unwrap();
        let one = system.load_font(TEST_ONE.to_vec()).unwrap();
        let style = TextStyle::new(16.0).family(FontFamily::Font(primary));
        let start = system.stats();
        assert_eq!(
            (start.glyphs_missing, start.glyphs_fallback, start.shapes),
            (0, 0, 0)
        );
        assert!(start.font_bytes > 0);
        system.layout("abc", &style, 1.0);
        let clean = system.stats();
        assert_eq!((clean.glyphs_missing, clean.glyphs_fallback), (0, 0));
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

    #[test]
    fn span_colours_follow_glyphs_across_lines() {
        let font = include_bytes!("../tests/fonts/BeVietnamPro-Regular.ttf").to_vec();
        let mut system = TextSystem::with_font_data(font).unwrap();
        let red = Color::rgb(1.0, 0.0, 0.0);
        // "ab\ncd": dòng 2 bắt đầu ở byte 3; span 3..5 phủ "cd".
        let spans = checked_spans("ab\ncd", &[Span::new(3..5).with_color(red)]).unwrap();
        let layout = system
            .build_layout("ab\ncd", &TextStyle::new(16.0), spans, 1.0)
            .unwrap();
        let colors: Vec<_> = layout.placed_glyphs().iter().map(|g| g.color).collect();
        assert_eq!(colors, vec![None, None, Some(red), Some(red)]);
    }

    #[test]
    fn layout_box_is_stable_across_scales_for_rich_text() {
        let font = include_bytes!("../tests/fonts/BeVietnamPro-Regular.ttf").to_vec();
        let mut system = TextSystem::with_font_data(font).unwrap();
        let text = "small BIG Việt small\nsecond line";
        let style = TextStyle::new(14.0);
        let spans = vec![Span::new(6..9).with_size(28.0)];
        let one = system
            .build_layout(text, &style, spans.clone(), 1.0)
            .unwrap()
            .size();
        for scale in [1.25_f32, 1.5, 2.0] {
            let at = system
                .build_layout(text, &style, spans.clone(), scale)
                .unwrap()
                .size();
            assert!(
                (at.width - one.width).abs() < 0.05,
                "@{scale}: {at:?} vs {one:?}"
            );
            assert!(
                (at.height - one.height).abs() < 0.05,
                "@{scale}: {at:?} vs {one:?}"
            );
        }
    }

    #[test]
    fn spans_for_draw_clips_to_the_cut_text_and_drops_bad_spans() {
        let red = Color::rgb(1.0, 0.0, 0.0);
        let spans = [
            Span::new(0..2).with_color(red),
            Span::new(4..9).with_color(red),
        ];
        let drawn = spans_for_draw("abcdef", &spans);
        assert_eq!(drawn.len(), 2);
        assert_eq!(drawn[1].range, 4..6);
        assert!(spans_for_draw("abc", &[Span::new(0..2), Span::new(1..3)]).is_empty());
        assert!(spans_for_draw("é", &[Span::new(0..1)]).is_empty());
    }

    #[test]
    fn caret_rects_in_dp_do_not_depend_on_scale() {
        let font = include_bytes!("../tests/fonts/BeVietnamPro-Regular.ttf").to_vec();
        let mut system = TextSystem::with_font_data(font).unwrap();
        let text = "Việt Nam có nhiều dấu: ặ ữ ế";
        let style = TextStyle::new(14.0).wrapped(120.0);
        let one = system.build_layout(text, &style, Vec::new(), 1.0).unwrap();
        let boundaries: Vec<usize> = crate::text_index::grapheme_to_byte_all(text);
        for scale in [1.25_f32, 1.5, 2.0] {
            let at = system
                .build_layout(text, &style, Vec::new(), scale)
                .unwrap();
            for &i in &boundaries {
                let a = one.caret_rect(i, Affinity::Downstream).unwrap();
                let b = at.caret_rect(i, Affinity::Downstream).unwrap();
                assert!(
                    (a.origin.x - b.origin.x).abs() < 0.5,
                    "@{scale} {i}: {a:?} {b:?}"
                );
                assert!(
                    (a.origin.y - b.origin.y).abs() < 0.05,
                    "@{scale} {i}: {a:?} {b:?}"
                );
            }
        }
    }
}
