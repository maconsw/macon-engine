//! Bố cục chữ: span, lỗi, `TextLayout` và các đường đo/dàn (có bộ nhớ đệm).

use std::fmt;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use cosmic_text::Buffer;

use super::cache::{LAYOUT_CACHE_MAX_TEXT, LayoutKey};
use super::report::{GlyphReport, report_of};
use super::shaping::{Shaped, hard_lines};
use super::style::{effective_size, line_height};
use super::{FontMode, FontStyle, FontWeight, PlacedGlyph, TextStyle, TextSystem, caret};
use crate::geometry::{Color, Size};

/// Một khoảng của văn bản có thuộc tính riêng. Mọi span dùng chung họ font của [`TextStyle`]. Span chỉ
/// đổi cỡ và/hoặc màu không làm tách lần shaping (ligature, kerning, cụm ký tự đi xuyên ranh giới span);
/// span đổi độ đậm hoặc kiểu nghiêng dùng face khác nên có tách. Ranh giới của nó nằm giữa một cụm ký
/// tự thì cả cụm theo kiểu của ký tự đầu cụm.
///
/// `#[non_exhaustive]`: ngoài crate dựng bằng [`Span::new`] và `with_*`, không dùng struct literal.
///
/// ```compile_fail,E0639
/// use macon_engine::text::Span;
///
/// let _ = Span { range: 0..1, size: None, color: None, weight: None, style: None };
/// ```
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Span {
    /// Khoảng byte UTF-8 trong chuỗi; phải nằm trong chuỗi, ở ranh giới ký tự, không rỗng, không
    /// chồng span khác.
    pub range: Range<usize>,
    /// Cỡ chữ (dp) của khoảng này; `None` dùng cỡ của [`TextStyle`]. Hợp lệ như `TextStyle::size`.
    pub size: Option<f32>,
    /// Màu của khoảng này; `None` dùng màu của đoạn chữ.
    pub color: Option<Color>,
    /// Experimental: độ đậm của khoảng này; `None` dùng độ đậm của [`TextStyle`].
    pub weight: Option<FontWeight>,
    /// Experimental: kiểu nghiêng của khoảng này; `None` dùng kiểu nghiêng của [`TextStyle`].
    pub style: Option<FontStyle>,
}

impl Span {
    /// Span phủ `range`, chưa đổi gì.
    pub fn new(range: Range<usize>) -> Self {
        Self {
            range,
            size: None,
            color: None,
            weight: None,
            style: None,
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

    /// Experimental: đặt độ đậm (xem [`FontWeight`]).
    #[must_use]
    pub fn with_weight(mut self, weight: FontWeight) -> Self {
        self.weight = Some(weight);
        self
    }

    /// Experimental: đặt kiểu nghiêng (xem [`FontStyle`]).
    #[must_use]
    pub fn with_style(mut self, style: FontStyle) -> Self {
        self.style = Some(style);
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

/// Bố cục chữ đã dựng MỘT lần: nguồn duy nhất cho số đo và cho glyph được vẽ (cùng một lần
/// shaping), nên kích thước đo và hình vẽ không thể lệch nhau.
///
/// `Clone` rẻ (chia sẻ bố cục đã shape): bộ nhớ đệm của [`TextSystem`] trả lại cùng một bố cục cho
/// mọi lần `measure`/`layout_text` với cùng văn bản, kiểu và span.
#[derive(Clone)]
pub struct TextLayout {
    pub(super) buffer: Arc<Buffer>,
    /// Chuỗi đã dựng layout (chỉ số caret/chọn tính trên chuỗi này).
    pub(super) text: Arc<str>,
    /// Chiều cao dòng (dp) của chuỗi rỗng.
    pub(super) base_line: f32,
    /// Điểm dừng caret, tính lười ở lần hỏi đầu tiên (chia sẻ giữa các bản sao).
    pub(super) stops: Arc<OnceLock<Vec<caret::LineStops>>>,
    /// Span đã sắp theo `range.start`.
    pub(super) spans: Arc<[Span]>,
    /// Byte đầu của từng dòng (đoạn) trong chuỗi gốc.
    pub(super) line_starts: Arc<[usize]>,
    /// Glyph đã dàn để vẽ, tính lười ở lần vẽ đầu tiên (chia sẻ giữa các bản sao): vẽ lại cùng
    /// bố cục ở các khung sau không dàn lại từng glyph.
    /// Bộ đếm byte của bộ nhớ đệm tính phần này khi nó được dựng: đường vẽ đặt trước byte của nó
    /// TRƯỚC khi dựng (ADR 0017 QĐ-12.3); dựng ở nơi khác thì được cộng ở lần đối chiếu mỗi khung.
    pub(super) placed: Arc<OnceLock<Arc<[PlacedGlyph]>>>,
    /// Cờ dùng chung với bộ nhớ đệm đã lưu bố cục này (`None` nếu bố cục không qua bộ nhớ đệm):
    /// bật khi một phần lười (điểm dừng caret, glyph đã dàn) vừa được dựng VÀ công bố (sau
    /// `get_or_init`, xem [`TextLayout::init_lazy`]), để bộ nhớ đệm cộng byte
    /// của nó ở thao tác kế tiếp, kể cả khi `TextSystem` dùng độc lập (không có lần đối chiếu mỗi khung).
    pub(super) lazy_built: Option<Arc<AtomicBool>>,
    pub(super) scale: f32,
    pub(super) size: Size,
    pub(super) lines: usize,
    pub(super) report: GlyphReport,
}

impl TextLayout {
    /// Số glyph thiếu/dự phòng của bố cục này so với font yêu cầu.
    pub fn glyph_report(&self) -> GlyphReport {
        self.report
    }

    /// Size of the text box in dp, as wide as its longest line. With `max_width`, lines are aligned within
    /// `max_width`, so centered, right aligned and right-to-left lines can lie outside this width. Without
    /// `max_width`, every line lies inside the box.
    pub fn size(&self) -> Size {
        self.size
    }

    /// Số dòng đã dàn (tối thiểu 1).
    pub fn line_count(&self) -> usize {
        self.lines
    }

    /// Glyph đã dàn, vị trí bút làm tròn pixel, kèm màu span.
    pub(crate) fn placed_glyphs(&self) -> Arc<[PlacedGlyph]> {
        Arc::clone(self.init_lazy(&self.placed, || self.place_glyphs().into()))
    }

    /// Giá trị của phần lười `cell`, dựng bằng `build` nếu chưa có, rồi báo bộ nhớ đệm đã lưu bố cục
    /// này (nếu có). Thứ tự công bố (bảng ở `docs/research/r0-mem.md` mục 2.1): `get_or_init` trả về
    /// (giá trị đã công bố, mọi luồng `get` thấy nó) RỒI mới bật cờ, và chỉ luồng thực sự dựng bật.
    /// Bật cờ bên trong closure (trước khi công bố) thì một lần đối chiếu xen giữa hạ cờ mà chưa thấy
    /// giá trị, và phần này bị bỏ sót.
    pub(super) fn init_lazy<'a, T>(
        &self,
        cell: &'a OnceLock<T>,
        build: impl FnOnce() -> T,
    ) -> &'a T {
        let mut built = false;
        let value = cell.get_or_init(|| {
            let value = build();
            #[cfg(test)]
            lazy_hook::before_publish();
            built = true;
            value
        });
        if built {
            self.mark_lazy_built();
        }
        value
    }

    /// Báo cho bộ nhớ đệm đã lưu bố cục này (nếu có) rằng một phần lười vừa được dựng VÀ đã công bố.
    /// `swap` (đọc-sửa-ghi) với `Release`: nằm trong chuỗi release của mọi lần bật trước, nên lần
    /// đối chiếu nào đọc được cờ bật (`Acquire`) cũng thấy mọi phần đã công bố trước các lần bật đó.
    fn mark_lazy_built(&self) {
        if let Some(flag) = &self.lazy_built {
            flag.swap(true, Ordering::Release);
        }
    }

    fn place_glyphs(&self) -> Vec<PlacedGlyph> {
        let mut glyphs = Vec::with_capacity(self.report.glyphs);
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

    pub(super) fn color_at(&self, byte: usize) -> Option<Color> {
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

/// Kết quả của [`TextSystem::layout_extent`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct TextExtent {
    /// Mép trái và phải (dp) của các glyph theo bề rộng bút. Có `max_width` thì dòng RTL, dòng canh giữa
    /// hay canh phải nằm theo `max_width`, tức là có thể ngoài [`TextLayout::size`].
    pub(crate) x: (f32, f32),
    /// Chiều cao hộp chữ (dp).
    pub(crate) height: f32,
    /// Cỡ chữ hiệu lực lớn nhất của kiểu và các span (dp, đã kẹp `MAX_FONT_DP`).
    pub(crate) em: f32,
}

/// Kiểm và sắp span; trả bản đã sắp.
pub(super) fn checked_spans(text: &str, spans: &[Span]) -> Result<Vec<Span>, TextLayoutError> {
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

impl TextSystem {
    /// Số lần bố cục lấy từ bộ nhớ đệm từ khi tạo (cộng dồn; profiler đọc hiệu hai thời điểm).
    pub(crate) fn layout_cache_hits(&self) -> u64 {
        self.layout_cache_hits
    }

    /// Kích thước (dp) của `text` khi dàn theo `style`. Chữ rỗng cao đúng một dòng.
    pub fn measure(&mut self, text: &str, style: &TextStyle) -> Size {
        self.build_layout(text, style, &[], 1.0)
            .map_or(Size::new(0.0, 0.0), |layout| layout.size())
    }

    /// Biên bố cục (dp) và cỡ em lớn nhất (dp) của đoạn chữ khi đường vẽ dàn nó ở `scale`: cùng chuỗi,
    /// kiểu, span đã lọc (`spans_for_draw`) và khoá bộ nhớ đệm với đường vẽ, nên lần vẽ sau dùng lại bố cục đã lưu khi
    /// chuỗi không dài quá `LAYOUT_CACHE_MAX_TEXT` byte (16 KiB, `text/cache.rs`); chuỗi dài hơn không vào bộ nhớ đệm
    /// (`build_layout` gọi thẳng `shape_layout`), nên đường vẽ dàn lại nó. Dùng cho
    /// ước lượng biên chữ của lớp (WP-LAYER 3.6, `gpu/layer_bounds.rs`; người gọi cắt chuỗi dài theo ngân sách trước,
    /// như đường vẽ). `None` nếu cỡ chữ của kiểu không hợp lệ (chữ không được vẽ).
    pub(crate) fn layout_extent(
        &mut self,
        text: &str,
        style: &TextStyle,
        spans: &[Span],
        scale: f32,
    ) -> Option<TextExtent> {
        let spans = spans_for_draw(text, spans);
        let layout = self.build_layout(text, style, &spans, scale)?;
        let em = spans
            .iter()
            .filter_map(|span| span.size.and_then(effective_size))
            .fold(effective_size(style.size)?, f32::max);
        let x = layout
            .buffer
            .layout_runs()
            .flat_map(|run| run.glyphs)
            .fold((0.0_f32, 0.0_f32), |(left, right), g| {
                (left.min(g.x), right.max(g.x + g.w))
            });
        Some(TextExtent {
            x: (x.0 / scale, x.1 / scale),
            height: layout.size().height,
            em,
        })
    }

    /// Dàn `text` ở cỡ vật lý `style.size * scale`; glyph có vị trí bút làm tròn pixel. Đường vẽ dùng
    /// `layout_spans`; hàm này giữ cho test.
    #[cfg(test)]
    pub(crate) fn layout(
        &mut self,
        text: &str,
        style: &TextStyle,
        scale: f32,
    ) -> Arc<[PlacedGlyph]> {
        self.layout_spans(text, style, &[], scale)
    }

    /// Như `layout` nhưng có span (đã kiểm). Đếm glyph thiếu/dự phòng vào `stats`.
    pub(crate) fn layout_spans(
        &mut self,
        text: &str,
        style: &TextStyle,
        spans: &[Span],
        scale: f32,
    ) -> Arc<[PlacedGlyph]> {
        let Some(layout) = self.build_layout(text, style, spans, scale) else {
            return Arc::from([]);
        };
        // Cùng giá trị với `report_of` tính lại: bộ nhớ đệm bị xoá khi font/cấu hình đổi.
        let report = layout.report;
        self.stats.glyphs_missing += report.missing as u64;
        self.stats.glyphs_fallback += report.fallback as u64;
        // Glyph đã dàn là phần lười của bố cục đã lưu: đặt trước byte của nó TRƯỚC khi dựng. Không đủ
        // hạn mức thì dựng tạm cho khung này mà không giữ trong bố cục đã lưu (QĐ-12.3 bước 3).
        if layout.placed.get().is_none()
            && text.len() <= LAYOUT_CACHE_MAX_TEXT
            && !self
                .cache
                .grow_placed(&LayoutKey::new(text, style, spans, scale), report.glyphs)
        {
            return layout.place_glyphs().into();
        }
        layout.placed_glyphs()
    }

    /// Dựng bố cục ở `scale`. `None` nếu cỡ chữ của kiểu không hợp lệ. `spans` đã qua `checked_spans`.
    pub(super) fn build_layout(
        &mut self,
        text: &str,
        style: &TextStyle,
        spans: &[Span],
        scale: f32,
    ) -> Option<TextLayout> {
        // Văn bản rất dài không vào bộ nhớ đệm: giữ khoá + bố cục của nó tốn hơn lợi.
        if text.len() > LAYOUT_CACHE_MAX_TEXT {
            return self.shape_layout(text, style, spans, scale);
        }
        let key = LayoutKey::new(text, style, spans, scale);
        if let Some(hit) = self.cache.get(&key) {
            self.layout_cache_hits += 1;
            return Some(hit);
        }
        let mut layout = self.shape_layout(text, style, spans, scale)?;
        layout.lazy_built = Some(self.cache.lazy_signal());
        self.cache.insert(&key, layout.clone());
        Some(layout)
    }

    /// Shape và dựng bố cục (không qua bộ nhớ đệm).
    pub(super) fn shape_layout(
        &mut self,
        text: &str,
        style: &TextStyle,
        spans: &[Span],
        scale: f32,
    ) -> Option<TextLayout> {
        #[cfg(test)]
        LONGEST_SHAPED.with(|longest| longest.set(longest.get().max(text.len())));
        let Shaped { buffer, primaries } = self.shape_spans(text, style, spans, scale)?;
        let report = report_of(&buffer, &primaries);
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
        let line_starts: Arc<[usize]> = hard_lines(text).iter().map(|line| line.start).collect();
        Some(TextLayout {
            buffer: Arc::new(buffer),
            text: text.into(),
            base_line,
            stops: Arc::new(OnceLock::new()),
            spans: spans.into(),
            placed: Arc::new(OnceLock::new()),
            lazy_built: None,
            line_starts,
            scale,
            size: Size::new(width / scale, height),
            lines: lines.max(1),
            report,
        })
    }

    /// Dựng bố cục của `text` với `spans` (cỡ, màu, độ đậm, kiểu nghiêng theo khoảng) MỘT lần; số đo và glyph vẽ lấy từ
    /// chính bố cục này. Dữ liệu sai bị từ chối ngay.
    ///
    /// Ngắt dòng cứng (chung cho `measure`, `layout_text` và vẽ, có span hay không): `\r\n` là một
    /// ngắt; `\n`, `\r`, U+001C, U+001D, U+001E, U+0085 và U+2029 mỗi ký tự là một ngắt. Chuỗi kết
    /// thúc bằng dấu ngắt có thêm một dòng trống cuối. Dòng trống cao theo span có cỡ cuối cùng chạm
    /// cuối dòng trước hoặc dấu ngắt của nó, không có thì theo cỡ của `style`.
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
            .build_layout(text, style, &spans, 1.0)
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

#[cfg(test)]
thread_local! {
    /// Chỉ test: số byte của chuỗi dài nhất luồng này đã dàn (`shape_layout`, kể cả khi không qua bộ nhớ đệm) từ lần
    /// đọc trước ([`take_longest_shaped`]).
    static LONGEST_SHAPED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Chỉ test: số byte của chuỗi dài nhất luồng này đã dàn từ lần gọi trước, rồi đặt lại về 0. Đo tất định khối lượng
/// dàn chữ (vd. lượt tính biên của lớp phải cắt chuỗi dài theo ngân sách như đường vẽ).
#[cfg(test)]
pub(crate) fn take_longest_shaped() -> usize {
    LONGEST_SHAPED.with(|longest| longest.replace(0))
}

/// Điểm quan sát cho test xen kẽ luồng: móc chạy MỘT lần trên luồng đã đặt nó, ngay sau khi phần lười
/// được dựng và TRƯỚC khi `get_or_init` công bố giá trị (xem `TextLayout::init_lazy`).
#[cfg(test)]
pub(super) mod lazy_hook {
    use std::cell::RefCell;

    thread_local! {
        static BEFORE_PUBLISH: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
    }

    /// Đặt móc cho lần dựng phần lười kế tiếp trên luồng này.
    pub(in crate::text) fn set_before_publish(hook: impl FnOnce() + 'static) {
        BEFORE_PUBLISH.with(|slot| *slot.borrow_mut() = Some(Box::new(hook)));
    }

    pub(super) fn before_publish() {
        if let Some(hook) = BEFORE_PUBLISH.with(|slot| slot.borrow_mut().take()) {
            hook();
        }
    }
}
