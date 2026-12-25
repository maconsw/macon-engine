//! Shaping (cosmic-text): dựng `Buffer` từ văn bản, kiểu và span.

use std::collections::HashMap;
use std::ops::Range;

use cosmic_text::{
    Align, Attrs, AttrsList, Buffer, BufferLine, Family, LayoutRun, LineEnding, Metrics, Shaping,
    fontdb,
};

use super::font::FaceAttrs;
use super::style::{effective_size, line_height, wrap_limit};
use super::{FontFamily, FontStyle, FontWeight, Span, TextAlign, TextStyle, TextSystem};

/// Ký tự ngắt dòng cứng: mọi ký tự ngắt đoạn BiDi (lớp B). Phải gồm đủ lớp B, vì cosmic-text panic
/// khi một dòng chứa hai đoạn khác hướng.
fn is_break(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{1c}'..='\u{1e}' | '\u{85}' | '\u{2029}')
}

/// Các dòng cứng của `text` (khoảng byte, không gồm dấu ngắt): quy tắc tách dòng DUY NHẤT của engine.
/// Mỗi [`is_break`] là một ngắt, riêng CRLF là một ngắt. Luôn có ít nhất một dòng; chuỗi kết thúc
/// bằng dấu ngắt có thêm một dòng trống cuối.
pub(super) fn hard_lines(text: &str) -> Vec<Range<usize>> {
    let mut lines = Vec::new();
    let mut start = 0;
    while let Some(len) = text[start..].find(is_break) {
        let end = start + len;
        lines.push(start..end);
        let rest = &text[end..];
        start = end
            + if rest.starts_with("\r\n") {
                2
            } else {
                rest.chars().next().map_or(0, char::len_utf8)
            };
    }
    lines.push(start..text.len());
    lines
}

/// Khoảng byte của chuỗi và thuộc tính của nó.
type AttrsSpan<'a> = (Range<usize>, Attrs<'a>);

/// Dựng các dòng của `Buffer` theo [`hard_lines`]. `pieces` là các span có đổi cỡ, độ đậm hoặc kiểu
/// nghiêng, đã sắp và không chồng nhau; span chỉ đổi màu không tới đây nên không đổi được hình học.
/// `fallbacks` (cũng đã sắp, không chồng nhau) ghi đè lên `pieces`.
fn buffer_lines(
    text: &str,
    base: &Attrs,
    pieces: &[AttrsSpan],
    fallbacks: &[AttrsSpan],
) -> Vec<BufferLine> {
    let mut prev_end = 0;
    hard_lines(text)
        .into_iter()
        .map(|line| {
            let mut attrs = AttrsList::new(base);
            if line.is_empty() {
                // Dòng trống không có glyph: chiều cao theo span có cỡ cuối cùng chạm cuối dòng trước
                // hoặc dấu ngắt của nó (dòng đầu: span phủ byte 0).
                let before = pieces.partition_point(|(r, _)| r.start < line.start.max(1));
                let sized = pieces[..before]
                    .iter()
                    .rev()
                    .take_while(|(r, _)| r.end >= prev_end)
                    .find(|(_, a)| a.metrics_opt.is_some());
                if let Some((_, a)) = sized {
                    attrs = AttrsList::new(a);
                }
            } else {
                add_spans(&mut attrs, &line, pieces);
                add_spans(&mut attrs, &line, fallbacks);
            }
            prev_end = line.end;
            // `line_starts` của bố cục tính từ `hard_lines`, không từ `LineEnding`.
            BufferLine::new(&text[line], LineEnding::None, attrs, Shaping::Advanced)
        })
        .collect()
}

/// Đặt vào `attrs` phần của `spans` nằm trong dòng `line`.
fn add_spans(attrs: &mut AttrsList, line: &Range<usize>, spans: &[AttrsSpan]) {
    let first = spans.partition_point(|(r, _)| r.end <= line.start);
    for (range, a) in spans[first..]
        .iter()
        .take_while(|(r, _)| r.start < line.end)
    {
        let from = range.start.max(line.start) - line.start;
        let to = range.end.min(line.end) - line.start;
        attrs.add_span(from..to, a);
    }
}

/// Canh lề của cosmic-text. `Start` là `None`: cosmic-text tự canh theo hướng của dòng.
fn line_align(align: TextAlign) -> Option<Align> {
    match align {
        TextAlign::Start => None,
        TextAlign::Left => Some(Align::Left),
        TextAlign::Center => Some(Align::Center),
        TextAlign::Right => Some(Align::Right),
        TextAlign::End => Some(Align::End),
    }
}

/// Bề rộng (px) để dàn lại `buffer` không giới hạn chiều rộng, khi có dòng hẹp hơn dòng dài nhất mà không
/// nằm ở mép trái. Không có giới hạn thì cosmic-text canh mỗi dòng cứng theo bề rộng của CHÍNH nó, nên dòng
/// ngắn nằm ở mép trái hộp chữ. `None` khi không cần dàn lại (mọi dòng canh trái, hoặc dài bằng nhau).
fn align_box_width(buffer: &Buffer, align: TextAlign) -> Option<f32> {
    let widest = buffer
        .layout_runs()
        .map(|run| run.line_w)
        .fold(0.0, f32::max);
    let leaves_left = |rtl: bool| match align {
        TextAlign::Start => rtl,
        TextAlign::Left => false,
        TextAlign::Center | TextAlign::Right => true,
        TextAlign::End => !rtl,
    };
    let short = |run: LayoutRun| leaves_left(run.rtl) && run.line_w < widest;
    if buffer.layout_runs().any(short) {
        wrap_limit(widest)
    } else {
        None
    }
}

/// Kết quả dàn chữ: `metadata` của mỗi glyph là chỉ số vào `primaries`, face mà glyph đó yêu cầu.
pub(super) struct Shaped {
    pub(super) buffer: Buffer,
    pub(super) primaries: Vec<Option<fontdb::ID>>,
}

/// Đoạn chữ cần dàn.
struct Paragraph<'a> {
    text: &'a str,
    style: &'a TextStyle,
    /// Cỡ chữ (px vật lý).
    size: f32,
    scale: f32,
}

/// Một tổ hợp độ đậm và kiểu nghiêng có trong đoạn chữ, với face đã chọn cho nó.
struct Request {
    weight: FontWeight,
    style: FontStyle,
    face: FaceAttrs,
}

impl Request {
    fn is_default(&self) -> bool {
        self.weight == FontWeight::NORMAL && self.style == FontStyle::Normal
    }
}

/// Khoảng chữ có cỡ (px vật lý), độ đậm hoặc kiểu nghiêng riêng.
struct Piece {
    range: Range<usize>,
    px: Option<f32>,
    /// Chỉ số trong danh sách [`Request`].
    request: usize,
}

/// Cụm ký tự mà face yêu cầu không có, và face của họ dự phòng dùng cho nó.
struct Fallback {
    range: Range<usize>,
    px: Option<f32>,
    request: usize,
    family: String,
    face: FaceAttrs,
}

/// Họ dự phòng của một face mà chữ thường dùng.
#[derive(Clone)]
struct FallbackFaces {
    family: String,
    /// Face mà chữ thường dùng.
    plain: FaceAttrs,
    /// Face gần nhất với độ đậm và kiểu nghiêng đã xin.
    near: FaceAttrs,
}

fn attrs<'a>(family: Family<'a>, face: &FaceAttrs, request: usize, px: Option<f32>) -> Attrs<'a> {
    let attrs = Attrs::new()
        .family(family)
        .weight(face.weight)
        .style(face.style)
        .stretch(face.stretch)
        .metadata(request);
    match px {
        Some(px) => attrs.metrics(Metrics::new(px, line_height(px))),
        None => attrs,
    }
}

impl TextSystem {
    /// `None` nếu cỡ chữ không hợp lệ (NaN, vô cực, ≤ 0): không dàn, không vẽ gì. Cỡ quá lớn bị
    /// kẹp ở `MAX_FONT_DP` (dp, trước khi nhân scale).
    #[cfg(test)]
    pub(super) fn shape(&mut self, text: &str, style: &TextStyle, scale: f32) -> Option<Buffer> {
        self.shape_spans(text, style, &[], scale)
            .map(|shaped| shaped.buffer)
    }

    /// Dàn `text` với span (đã kiểm và sắp theo `checked_spans`). Engine tự tách dòng
    /// ([`hard_lines`]) thay cho `set_text`/`set_rich_text`, vì hai hàm đó tách theo hai quy tắc
    /// khác nhau.
    pub(super) fn shape_spans(
        &mut self,
        text: &str,
        style: &TextStyle,
        spans: &[Span],
        scale: f32,
    ) -> Option<Shaped> {
        let size = effective_size(style.size)? * scale;
        if !size.is_finite() {
            return None;
        }
        // cosmic-text panic khi không có face nào; không font thì không có gì để dàn.
        self.fonts.db().faces().next()?;
        let mut requests = vec![self.request(style.family, style.weight, style.style)];
        let mut pieces = Vec::new();
        for span in spans {
            let px = span.size.and_then(effective_size).map(|s| s * scale);
            if px.is_none() && span.weight.is_none() && span.style.is_none() {
                continue;
            }
            let weight = span.weight.unwrap_or(style.weight);
            let slant = span.style.unwrap_or(style.style);
            let known = requests
                .iter()
                .position(|r| r.weight == weight && r.style == slant);
            let request = known.unwrap_or(requests.len());
            if known.is_none() {
                requests.push(self.request(style.family, weight, slant));
            }
            pieces.push(Piece {
                range: span.range.clone(),
                px,
                request,
            });
        }
        let paragraph = Paragraph {
            text,
            style,
            size,
            scale,
        };
        let mut buffer = self.shape_once(&paragraph, &requests, &pieces, &[]);
        if requests.iter().any(|r| !r.is_default()) {
            let fallbacks = self.styled_fallbacks(&paragraph, &buffer, &requests, &pieces);
            if !fallbacks.is_empty() {
                buffer = self.shape_once(&paragraph, &requests, &pieces, &fallbacks);
            }
        }
        Some(Shaped {
            buffer,
            primaries: requests.iter().map(|r| r.face.face).collect(),
        })
    }

    fn request(&self, family: FontFamily, weight: FontWeight, style: FontStyle) -> Request {
        Request {
            weight,
            style,
            face: self.requested_face(family, weight, style),
        }
    }

    /// Một lần shaping thật. `requests[0]` là của cả đoạn.
    fn shape_once(
        &mut self,
        paragraph: &Paragraph,
        requests: &[Request],
        pieces: &[Piece],
        fallbacks: &[Fallback],
    ) -> Buffer {
        let &Paragraph {
            text,
            style,
            size,
            scale,
        } = paragraph;
        self.stats.shapes += 1;
        let mut buffer = Buffer::new_empty(Metrics::new(size, line_height(size)));
        let max_width = style
            .max_width
            .and_then(wrap_limit)
            .map(|w| w * scale)
            .filter(|w| w.is_finite());
        buffer.set_size(max_width, None);
        let family = self.family_of(style.family);
        let base = attrs(family, &requests[0].face, 0, None);
        let pieces: Vec<AttrsSpan> = pieces
            .iter()
            .map(|p| {
                let face = &requests[p.request].face;
                (p.range.clone(), attrs(family, face, p.request, p.px))
            })
            .collect();
        let fallbacks: Vec<AttrsSpan> = fallbacks
            .iter()
            .map(|f| {
                let family = Family::Name(&f.family);
                (f.range.clone(), attrs(family, &f.face, f.request, f.px))
            })
            .collect();
        // `set_text` đánh dấu bộ đệm là có chữ mới; chỉ gán `lines` thì `shape_until_scroll` không dàn.
        buffer.set_text("", &base, Shaping::Advanced, None);
        buffer.lines = buffer_lines(text, &base, &pieces, &fallbacks);
        if let Some(align) = line_align(style.align) {
            for line in &mut buffer.lines {
                line.set_align(Some(align));
            }
        }
        buffer.shape_until_scroll(&mut self.fonts, true);
        if max_width.is_none()
            && let Some(width) = align_box_width(&buffer, style.align)
        {
            // Chỉ dàn lại vị trí: kết quả shaping của từng dòng được giữ.
            buffer.set_size(Some(width), None);
            buffer.shape_until_scroll(&mut self.fonts, true);
        }
        buffer
    }

    /// Font cho các cụm đậm/nghiêng của `buffer` mà face yêu cầu không có: họ mà chữ thường dùng ở đúng
    /// chỗ đó, rồi face gần nhất của họ ấy, hoặc face mà chữ thường dùng nếu face gần nhất thiếu ký tự của
    /// cụm. Rỗng khi không có cụm nào như vậy (trường hợp thường gặp).
    ///
    /// Không để cosmic-text tự chọn: nó bỏ qua mọi font trong danh sách dự phòng không có đúng độ đậm đang
    /// xin, nên chữ đậm sẽ lấy font ngoài danh sách của ứng dụng.
    fn styled_fallbacks(
        &mut self,
        paragraph: &Paragraph,
        buffer: &Buffer,
        requests: &[Request],
        pieces: &[Piece],
    ) -> Vec<Fallback> {
        let Paragraph { text, style, .. } = paragraph;
        let starts: Vec<usize> = hard_lines(text).iter().map(|line| line.start).collect();
        let mut clusters: Vec<(Range<usize>, usize)> = Vec::new();
        for run in buffer.layout_runs() {
            let start = starts[run.line_i];
            for g in run.glyphs {
                let request = &requests[g.metadata];
                if !request.is_default() && request.face.face != Some(g.font_id) {
                    clusters.push((start + g.start..start + g.end, g.metadata));
                }
            }
        }
        if clusters.is_empty() {
            return Vec::new();
        }
        clusters.sort_by_key(|(range, _)| range.start);
        clusters.dedup_by_key(|(range, _)| range.start);

        let plain_request = [self.request(style.family, FontWeight::NORMAL, FontStyle::Normal)];
        let plain = self.shape_once(paragraph, &plain_request, &[], &[]);
        let mut plain_fonts: Vec<(usize, fontdb::ID, bool)> = Vec::new();
        for run in plain.layout_runs() {
            let start = starts[run.line_i];
            let fonts = run
                .glyphs
                .iter()
                .map(|g| (start + g.start, g.font_id, g.glyph_id == 0));
            plain_fonts.extend(fonts);
        }
        plain_fonts.sort_by_key(|(start, ..)| *start);

        let mut faces: HashMap<(fontdb::ID, usize), Option<FallbackFaces>> = HashMap::new();
        let mut fallbacks = Vec::new();
        for (range, request) in clusters {
            let after = plain_fonts.partition_point(|(start, ..)| *start <= range.start);
            let Some(&(_, font, missing)) = after.checked_sub(1).map(|i| &plain_fonts[i]) else {
                continue;
            };
            if missing {
                continue;
            }
            let Request { weight, style, .. } = requests[request];
            let face = faces.entry((font, request)).or_insert_with(|| {
                let info = self.fonts.db().face(font)?;
                let family = info.families.first()?.0.clone();
                let plain = FaceAttrs::of(Some(info), Some(font));
                let near = self.nearest_face(Family::Name(&family), plain, weight, style);
                // Face gần nhất lại là chính face đang thiếu ký tự (chữ thường lấy từ face khác của
                // cùng họ): giữ face của chữ thường.
                let lacking = near.face == requests[request].face.face;
                let near = if lacking { plain } else { near };
                Some(FallbackFaces {
                    family,
                    plain,
                    near,
                })
            });
            let Some(FallbackFaces {
                family,
                plain,
                near,
            }) = face.clone()
            else {
                continue;
            };
            // Face đậm/nghiêng của họ dự phòng có thể thiếu ký tự mà face thường của họ đó có; khi đó
            // cosmic-text sẽ nhảy sang họ khác, nên giữ face thường cho cụm này.
            let cluster = &text[range.clone()];
            let covers_less = self.covered(near, cluster) < self.covered(plain, cluster);
            let face = if covers_less { plain } else { near };
            let piece = pieces.partition_point(|p| p.range.end <= range.start);
            let px = pieces
                .get(piece)
                .filter(|p| p.range.start <= range.start)
                .and_then(|p| p.px);
            fallbacks.push(Fallback {
                range,
                px,
                request,
                family,
                face,
            });
        }
        fallbacks
    }

    /// Số ký tự của `text` mà `face` có.
    fn covered(&mut self, face: FaceAttrs, text: &str) -> usize {
        // `get_font_supported_codepoints_in_word` của cosmic-text luôn trả 0 khi tắt `monospace_fallback`.
        let font = face
            .face
            .and_then(|id| self.fonts.get_font(id, face.weight));
        font.map_or(0, |font| {
            let charmap = font.as_swash().charmap();
            text.chars().filter(|&c| charmap.map(c) != 0).count()
        })
    }
}
