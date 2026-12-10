//! Spike WS-D: shaping chuỗi tiếng Việt bằng cosmic-text.

use std::collections::BTreeSet;

use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping};

/// Kết quả shaping một chuỗi.
#[derive(Debug, Clone)]
pub struct ShapeReport {
    /// Số glyph sau shaping.
    pub glyphs: usize,
    /// Số glyph có `glyph_id == 0` (`.notdef`).
    pub notdef: usize,
    /// Số dòng hiển thị sau khi xuống dòng.
    pub lines: usize,
    /// Bề rộng dòng rộng nhất (dp, tại cỡ chữ đã dùng).
    pub max_line_width: f32,
    /// Tên họ font thực sự được dùng (kể cả font dự phòng).
    pub fonts_used: BTreeSet<String>,
}

pub const FONT_SIZE: f32 = 16.0;
pub const LINE_HEIGHT: f32 = 20.0;

/// Shape `text` với họ font `family` (None = sans-serif mặc định), rộng tối đa `width` (None = không xuống dòng).
pub fn shape(
    fs: &mut FontSystem,
    text: &str,
    family: Option<&str>,
    width: Option<f32>,
) -> ShapeReport {
    let mut buffer = Buffer::new(fs, Metrics::new(FONT_SIZE, LINE_HEIGHT));
    buffer.set_size(width, None);
    let attrs = match family {
        Some(name) => Attrs::new().family(Family::Name(name)),
        None => Attrs::new(),
    };
    buffer.set_text(text, &attrs, Shaping::Advanced, None);
    buffer.shape_until_scroll(fs, true);

    let mut report = ShapeReport {
        glyphs: 0,
        notdef: 0,
        lines: 0,
        max_line_width: 0.0,
        fonts_used: BTreeSet::new(),
    };
    for run in buffer.layout_runs() {
        report.lines += 1;
        report.max_line_width = report.max_line_width.max(run.line_w);
        for glyph in run.glyphs {
            report.glyphs += 1;
            if glyph.glyph_id == 0 {
                report.notdef += 1;
            }
            if let Some(face) = fs.db().face(glyph.font_id)
                && let Some((name, _)) = face.families.first()
            {
                report.fonts_used.insert(name.clone());
            }
        }
    }
    report
}

/// Tất cả chữ cái tiếng Việt (chữ thường + hoa), dạng NFC.
pub const VIETNAMESE_LETTERS: &str = "aàáảãạăằắẳẵặâầấẩẫậbcdđeèéẻẽẹêềếểễệghiìíỉĩịklmnoòóỏõọôồốổỗộơờớởỡợpqrstuùúủũụưừứửữựvxyỳýỷỹỵ\
AÀÁẢÃẠĂẰẮẲẴẶÂẦẤẨẪẬBCDĐEÈÉẺẼẸÊỀẾỂỄỆGHIÌÍỈĨỊKLMNOÒÓỎÕỌÔỒỐỔỖỘƠỜỚỞỠỢPQRSTUÙÚỦŨỤƯỪỨỬỮỰVXYỲÝỶỸỴ";

/// Danh sách chuỗi thử: (nhãn, nội dung).
pub fn sample_strings() -> Vec<(&'static str, String)> {
    vec![
        ("Ặ NFC", "\u{1EB6}".into()),
        ("Ặ NFD", "A\u{0323}\u{0306}".into()),
        ("ữ NFC", "\u{1EEF}".into()),
        ("ữ NFD", "u\u{031B}\u{0303}".into()),
        ("Đ", "\u{0110}".into()),
        ("đ", "\u{0111}".into()),
        ("Tiếng Việt NFC", "Tiếng Việt".into()),
        (
            "Tiếng Việt NFD",
            "Tie\u{0302}\u{0301}ng Vie\u{0302}\u{0323}t".into(),
        ),
        ("Họ tên", "Nguyễn Thị Ánh Tuyết".into()),
        (
            "Câu dài",
            "Tôi yêu Việt Nam, đất nước tươi đẹp và giàu truyền thống văn hiến.".into(),
        ),
        ("Bảng chữ cái", VIETNAMESE_LETTERS.into()),
    ]
}
