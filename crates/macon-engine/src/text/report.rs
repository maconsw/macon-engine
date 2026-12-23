//! Báo cáo glyph (thiếu/dự phòng) và bộ đếm của hệ thống chữ.

use cosmic_text::{Buffer, fontdb};

use super::{FontMode, TextStyle, TextSystem};
use crate::error::Error;

/// Số glyph theo nguồn của một lần dàn chữ.
///
/// `#[non_exhaustive]`: ngoài crate dựng bằng `GlyphReport::default()` rồi gán trường, không dùng struct
/// literal; pattern phải có `..`.
///
/// ```compile_fail,E0639
/// use macon_engine::text::GlyphReport;
///
/// let _ = GlyphReport {
///     glyphs: 3,
///     missing: 0,
///     fallback: 0,
/// };
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct GlyphReport {
    /// Tổng số glyph.
    pub glyphs: usize,
    /// Glyph không có trong bất kỳ font nào (vẽ `.notdef`).
    pub missing: usize,
    /// Glyph lấy từ font khác font yêu cầu (dự phòng).
    pub fallback: usize,
}

/// Bộ đếm cộng dồn từ đường vẽ (`layout`); đọc bằng [`TextSystem::stats`].
///
/// `#[non_exhaustive]`: ngoài crate dựng bằng `TextStats::default()` rồi gán trường, không dùng struct
/// literal; pattern phải có `..`.
///
/// ```compile_fail,E0639
/// use macon_engine::text::TextStats;
///
/// let _ = TextStats {
///     glyphs_missing: 0,
///     glyphs_fallback: 0,
///     font_bytes: 0,
///     system_font_bytes: 0,
///     shapes: 0,
/// };
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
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

/// Đếm glyph thiếu (`glyph_id == 0`) và glyph lấy từ font khác font yêu cầu. `metadata` của glyph là chỉ
/// số của font yêu cầu trong `primaries` (xem `shape_spans`).
pub(super) fn report_of(buffer: &Buffer, primaries: &[Option<fontdb::ID>]) -> GlyphReport {
    let mut report = GlyphReport::default();
    for run in buffer.layout_runs() {
        for glyph in run.glyphs {
            report.glyphs += 1;
            if glyph.glyph_id == 0 {
                report.missing += 1;
            } else if primaries[glyph.metadata].is_some_and(|p| p != glyph.font_id) {
                report.fallback += 1;
            }
        }
    }
    report
}

impl TextSystem {
    /// Bộ đếm cộng dồn từ đường vẽ (glyph thiếu, glyph dự phòng).
    pub fn stats(&self) -> TextStats {
        TextStats {
            font_bytes: self.font_bytes,
            ..self.stats
        }
    }

    /// Dàn `text` rồi báo số glyph thiếu/dự phòng. Theo [`FontMode`]: `Fallback` trả báo cáo;
    /// `Strict` trả `Error::Font` nếu font yêu cầu không có, có glyph thiếu hoặc glyph lấy từ font
    /// khác. Cỡ chữ không hợp lệ (không dàn được) trả báo cáo rỗng.
    pub fn validate(&mut self, text: &str, style: &TextStyle) -> Result<GlyphReport, Error> {
        if self.fonts.db().faces().next().is_none() {
            return Err(Error::Font("no fonts loaded".into()));
        }
        if self.primary_font(style.family).is_none() && self.config.mode == FontMode::Strict {
            return Err(Error::Font("requested font is not available".into()));
        }
        let Some(shaped) = self.shape_spans(text, style, &[], 1.0) else {
            return Ok(GlyphReport::default());
        };
        let report = report_of(&shaped.buffer, &shaped.primaries);
        if self.config.mode == FontMode::Strict && (report.missing > 0 || report.fallback > 0) {
            return Err(Error::Font(format!(
                "strict font mode: {} missing and {} fallback glyph(s) of {}",
                report.missing, report.fallback, report.glyphs
            )));
        }
        Ok(report)
    }
}
