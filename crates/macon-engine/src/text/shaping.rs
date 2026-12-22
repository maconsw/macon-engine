//! Shaping (cosmic-text): dựng `Buffer` từ văn bản, kiểu và span.

use std::ops::Range;

use cosmic_text::{Attrs, AttrsList, Buffer, BufferLine, Family, LineEnding, Metrics, Shaping};

use super::style::{effective_size, line_height, wrap_limit};
use super::{FontFamily, Span, TextStyle, TextSystem};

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

/// Dựng các dòng của `Buffer` theo [`hard_lines`]. `sized` là các span có đổi cỡ, đã sắp và không
/// chồng nhau; span chỉ đổi màu không tới đây nên không đổi được hình học.
fn buffer_lines(text: &str, base: &Attrs, sized: &[(Range<usize>, Attrs)]) -> Vec<BufferLine> {
    let mut prev_end = 0;
    hard_lines(text)
        .into_iter()
        .map(|line| {
            let mut attrs = AttrsList::new(base);
            if line.is_empty() {
                // Dòng trống không có glyph: chiều cao theo span cuối cùng chạm cuối dòng trước
                // hoặc dấu ngắt của nó (dòng đầu: span phủ byte 0).
                let before = sized.partition_point(|(r, _)| r.start < line.start.max(1));
                if let Some((range, a)) = before.checked_sub(1).map(|i| &sized[i])
                    && range.end >= prev_end
                {
                    attrs = AttrsList::new(a);
                }
            } else {
                let first = sized.partition_point(|(r, _)| r.end <= line.start);
                for (range, a) in sized[first..]
                    .iter()
                    .take_while(|(r, _)| r.start < line.end)
                {
                    let from = range.start.max(line.start) - line.start;
                    let to = range.end.min(line.end) - line.start;
                    attrs.add_span(from..to, a);
                }
            }
            prev_end = line.end;
            // `line_starts` của bố cục tính từ `hard_lines`, không từ `LineEnding`.
            BufferLine::new(&text[line], LineEnding::None, attrs, Shaping::Advanced)
        })
        .collect()
}

impl TextSystem {
    /// `None` nếu cỡ chữ không hợp lệ (NaN, vô cực, ≤ 0): không dàn, không vẽ gì. Cỡ quá lớn bị
    /// kẹp ở `MAX_FONT_DP` (dp, trước khi nhân scale).
    pub(super) fn shape(&mut self, text: &str, style: &TextStyle, scale: f32) -> Option<Buffer> {
        self.shape_spans(text, style, &[], scale)
    }

    /// Như `shape` nhưng với span (đã kiểm và sắp theo `checked_spans`). Engine tự tách dòng
    /// ([`hard_lines`]) thay cho `set_text`/`set_rich_text`, vì hai hàm đó tách theo hai quy tắc
    /// khác nhau.
    pub(super) fn shape_spans(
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
        let mut buffer = Buffer::new_empty(Metrics::new(size, line_height(size)));
        let max_width = style
            .max_width
            .and_then(wrap_limit)
            .map(|w| w * scale)
            .filter(|w| w.is_finite());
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
        let mut base = Attrs::new().family(family);
        // Ghim đúng face đã gán/đã xin: cosmic-text chọn face theo họ và weight/kiểu/độ giãn nên
        // truyền thuộc tính của chính face đó để hai face cùng họ không bị lẫn.
        if let Some(face) = self.pinned_face(style.family) {
            base = base
                .weight(face.weight)
                .style(face.style)
                .stretch(face.stretch);
        }
        let sized: Vec<(Range<usize>, Attrs)> = spans
            .iter()
            .filter_map(|span| {
                let px = span.size.and_then(effective_size)? * scale;
                let attrs = base.clone().metrics(Metrics::new(px, line_height(px)));
                Some((span.range.clone(), attrs))
            })
            .collect();
        // `set_text` đánh dấu bộ đệm là có chữ mới; chỉ gán `lines` thì `shape_until_scroll` không dàn.
        buffer.set_text("", &base, Shaping::Advanced, None);
        buffer.lines = buffer_lines(text, &base, &sized);
        buffer.shape_until_scroll(&mut self.fonts, true);
        Some(buffer)
    }
}
