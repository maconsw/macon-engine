//! Shaping (cosmic-text): dựng `Buffer` từ văn bản, kiểu và span.

use cosmic_text::{Attrs, Buffer, Family, Metrics, Shaping};

use super::style::{effective_size, line_height};
use super::{FontFamily, Span, TextStyle, TextSystem};

impl TextSystem {
    /// `None` nếu cỡ chữ không hợp lệ (NaN, vô cực, ≤ 0): không dàn, không vẽ gì. Cỡ quá lớn bị
    /// kẹp ở `MAX_FONT_DP` (dp, trước khi nhân scale).
    pub(super) fn shape(&mut self, text: &str, style: &TextStyle, scale: f32) -> Option<Buffer> {
        self.shape_spans(text, style, &[], scale)
    }

    /// Như `shape` nhưng với span (đã kiểm và sắp theo `checked_spans`). Không có span thì dùng
    /// `set_text` như trước để kết quả không đổi.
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
        let mut base = Attrs::new().family(family);
        // Ghim đúng face đã gán/đã xin: cosmic-text chọn face theo họ và weight/kiểu/độ giãn nên
        // truyền thuộc tính của chính face đó để hai face cùng họ không bị lẫn.
        if let Some(face) = self.pinned_face(style.family) {
            base = base
                .weight(face.weight)
                .style(face.style)
                .stretch(face.stretch);
        }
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
}
