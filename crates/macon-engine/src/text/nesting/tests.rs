//! Test của `nesting.rs`. Mọi lần vẽ chạy ở luồng riêng có hạn [`LIMIT`]: mất bộ chặn thì test đỏ chứ không treo.

use std::time::Duration;

use cosmic_text::CacheKeyFlags;
use cosmic_text::skrifa::{FontRef, GlyphId};

use super::test_font::{BOX, Font, claims_points, color_table, composite, square, varc_table};
use super::{MAX_DEPTH, MAX_STEPS, Outlines, Refused, Work};
use crate::text::colr::test_font::{self as colr, Table};
use crate::text::{Raster, TextStyle, TextSystem};

/// Rộng hơn nhiều so với vài mili giây cần thật; mất bộ chặn thì các font dưới đây cần hàng giờ.
const LIMIT: Duration = Duration::from_secs(20);

/// `None` khi `work` không xong trong hạn.
pub(super) fn within_limit<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || send.send(work()));
    receive.recv_timeout(LIMIT).ok()
}

/// Đo và vẽ từng ký tự của `text` ở 32 dp; chỉ có "timeout" khi không xong trong hạn.
pub(super) fn draw(font: &Font, text: &'static str) -> Vec<&'static str> {
    let font = font.build();
    within_limit(move || {
        let mut system = TextSystem::with_font_data(font).unwrap();
        let placed = system.layout(text, &TextStyle::new(32.0), 1.0);
        let kinds = placed
            .iter()
            .map(|glyph| match system.rasterize(glyph.key) {
                Raster::Mask(_) => "mask",
                Raster::Color(_) => "color",
                Raster::Empty => "empty",
                Raster::Unsupported => "unsupported",
            });
        kinds.collect()
    })
    .unwrap_or_else(|| vec!["timeout"])
}

/// Số bước để lấy nét glyph `id`.
fn steps(font: &Font, id: u16) -> Result<u32, Refused> {
    let data = font.build();
    let mut work = Work::new();
    let outlines = Outlines::new(&FontRef::new(&data).unwrap()).unwrap();
    outlines.spend(GlyphId::from(id), &mut work)?;
    Ok(MAX_STEPS - work.steps)
}

#[test]
fn a_deeply_nested_glyph_is_refused_and_its_neighbour_is_drawn() {
    // Lá rỗng: không có điểm nào, nên giới hạn điểm của `skrifa` không bao giờ dừng được nó.
    for leaf in [BOX, 0] {
        let font = Font::nested(32, 2, leaf);
        assert!(font.build().len() < 2048);
        for font in [font.clone(), font.interpreted()] {
            assert_eq!(draw(&font, "AB"), ["unsupported", "mask"], "lá {leaf}");
        }
    }
}

#[test]
fn a_nested_reference_glyph_does_not_stop_the_automatic_hinter() {
    // Chỉ vẽ `B`; bộ hinting tự động đo `o` để biết bề rộng nét của hệ chữ Latin.
    let mut font = Font::nested(32, 2, BOX);
    font.chars = vec![('B', BOX), ('o', BOX + 32)];
    assert_eq!(draw(&font, "B"), ["mask"]);
}

#[test]
fn nested_color_layers_are_refused() {
    let mut font = Font::nested(32, 2, BOX).with_table(b"COLR", color_table(BOX, &[BOX + 32]));
    font.chars = vec![('B', BOX)];
    assert_eq!(draw(&font, "B"), ["unsupported"]);
    // Phần công tính chung cho mọi lớp: từng lớp một thì vừa.
    let mut font = Font::nested(9, 2, 0).with_table(b"COLR", color_table(BOX, &[BOX + 9; 3]));
    font.chars = vec![('B', BOX), ('A', BOX + 9)];
    assert_eq!(draw(&font, "BA"), ["unsupported", "empty"]);
    let font = font.with_table(b"COLR", color_table(BOX, &[BOX; 100]));
    assert_eq!(draw(&font, "B"), ["color"]);
}

/// `B` là emoji COLR v1 cắt `clips` lần theo glyph `clip` của `font`.
pub(super) fn painted(mut font: Font, clip: u16, clips: u8) -> Font {
    let mut table = Table::root(colr::layers(0, clips));
    table.layers = vec![colr::glyph(clip, &colr::solid()); usize::from(clips)];
    assert_eq!(colr::ROOT, BOX, "glyph gốc của emoji là ô vuông");
    font.chars = vec![('B', BOX)];
    font.with_table(b"COLR", table.bytes())
}

/// COLR v1 lấy nét qua `skrifa`, không qua swash, nên phải tự đếm trước.
#[test]
fn nested_clip_glyphs_of_a_colr_v1_paint_are_refused() {
    for leaf in [BOX, 0] {
        let font = painted(Font::nested(32, 2, leaf), BOX + 32, 1);
        assert_eq!(draw(&font, "B"), ["unsupported"], "lá {leaf}");
    }
}

/// Trần của cả emoji cao hơn trần của một nét, nhưng vẫn có: mỗi nét ở đây vừa trần, 200 nét thì không.
#[test]
fn the_clip_glyphs_of_one_emoji_share_a_larger_limit() {
    let nested = |leaf| Font::nested(9, 2, leaf);
    let one = steps(&nested(0), BOX + 9).unwrap();
    assert!((MAX_STEPS / 8..MAX_STEPS).contains(&one), "{one}");
    assert_eq!(draw(&painted(nested(BOX), BOX + 9, 10), "B"), ["color"]);
    assert_eq!(draw(&painted(nested(0), BOX + 9, 10), "B"), ["empty"]);
    let hostile = painted(nested(0), BOX + 9, 200);
    assert_eq!(draw(&hostile, "B"), ["unsupported"]);
}

#[test]
fn glyphs_of_the_varc_table_are_refused_and_the_others_are_drawn() {
    // `A` ghép một tầng, có trong bảng VARC; `B` chỉ có trong `glyf`.
    let font = Font::nested(1, 1, BOX);
    assert_eq!(draw(&font, "AB"), ["mask", "mask"]);
    let font = font.with_table(b"VARC", varc_table(BOX + 1));
    assert_eq!(draw(&font, "AB"), ["unsupported", "mask"]);
    let broken = font.with_table(b"VARC", vec![0]);
    assert_eq!(draw(&broken, "B"), ["unsupported"]);
}

#[test]
fn glyphs_of_the_varc_table_are_refused_over_cff_outlines_too() {
    let font = Font::nested(1, 1, BOX).cff();
    assert_eq!(draw(&font, "AB"), ["mask", "mask"]);
    let font = font.with_table(b"VARC", varc_table(BOX + 1));
    assert_eq!(draw(&font, "AB"), ["unsupported", "mask"]);
    let broken = font.with_table(b"VARC", vec![0]);
    assert_eq!(draw(&broken, "B"), ["unsupported"]);
}

/// Chỉ vẽ `B`: bộ hinting tự động vẫn có thể chọn glyph của bảng VARC làm mẫu.
#[test]
fn a_varc_table_over_cff_outlines_turns_automatic_hinting_off() {
    let font = Font::nested(1, 1, BOX).cff();
    let with_varc = font.clone().with_table(b"VARC", varc_table(BOX + 1));
    for (font, disabled) in [(font, false), (with_varc, true)] {
        let mut system = TextSystem::with_font_data(font.build()).unwrap();
        let placed = system.layout("B", &TextStyle::new(32.0), 1.0);
        let key = placed.iter().next().unwrap().key;
        let admitted = system.admit_nesting(key).unwrap();
        assert_eq!(
            admitted.flags.contains(CacheKeyFlags::DISABLE_HINTING),
            disabled
        );
    }
}

#[test]
fn work_that_does_not_show_in_the_component_count_is_bounded() {
    // Mỗi thành phần khai 65535 điểm: `skrifa` xin bộ đệm cho tổng số điểm rồi mới kiểm.
    let mut font = Font::nested(1, 1000, BOX);
    font.glyphs[usize::from(BOX)] = claims_points(u16::MAX);
    assert_eq!(draw(&font, "A"), ["unsupported"]);
    // Mỗi thành phần chạy một chương trình hinting (PUSHB[1] 0, POP).
    let hinted = |count| {
        let mut font = Font::nested(1, count, BOX).interpreted();
        font.glyphs[usize::from(BOX)] = square(&[0xB0, 0, 0x21]);
        font
    };
    assert_eq!(draw(&hinted(200), "AB"), ["unsupported", "mask"]);
    assert_eq!(draw(&hinted(50), "AB"), ["mask", "mask"]);
}

#[test]
fn a_broken_component_does_not_hide_the_ones_after_it() {
    // Glyph đơn cụt ngay sau phần đầu: `skrifa` 0.40 báo lỗi, bản 0.44 đi tiếp.
    let mut font = Font::nested(32, 2, BOX);
    let top = BOX + 32;
    font.glyphs
        .push([0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0].to_vec());
    font.glyphs.push(composite(&[top + 1, 999, top]));
    font.chars = vec![('A', top + 2)];
    assert_eq!(draw(&font, "A"), ["unsupported"]);
}

#[test]
fn the_step_count_covers_every_visit() {
    // 1 + 3 + 9 + 27 + 81 lượt thăm, cộng 120 mục của các danh sách thành phần.
    assert_eq!(steps(&Font::nested(4, 3, BOX), BOX + 4), Ok(121 + 120));
    // Cùng độ sâu mà `skrifa` nhận.
    let deepest = u16::try_from(MAX_DEPTH).unwrap();
    assert_eq!(draw(&Font::nested(deepest, 1, BOX), "A"), ["mask"]);
    assert_eq!(
        draw(&Font::nested(deepest + 1, 1, BOX), "A"),
        ["unsupported"]
    );
    // Glyph trỏ về chính nó.
    let mut font = Font::nested(1, 1, BOX);
    font.glyphs[2] = composite(&[2]);
    assert_eq!(steps(&font, 2), Err(Refused));
}

#[test]
fn a_refused_glyph_is_remembered_for_every_size() {
    let font = Font::nested(32, 2, BOX).build();
    let mut system = TextSystem::with_font_data(font).unwrap();
    for size in [16.0, 24.0, 32.0] {
        let placed = system.layout("AB", &TextStyle::new(size), 1.0);
        for glyph in placed.iter() {
            system.admit_nesting(glyph.key);
        }
    }
    assert_eq!(system.nesting.refused.len(), 1);
    assert_eq!(system.nesting.hinting.len(), 1);
}

/// Font thường tới swash với đúng khoá cũ (hinting giữ nguyên), nên ảnh không đổi.
#[test]
fn ordinary_fonts_keep_their_glyph_keys() {
    let fonts: [(&[u8], &str); 4] = [
        (
            include_bytes!("../../../tests/fonts/BeVietnamPro-Regular.ttf"),
            "Tiếng Việt ế ộ ữ Ǻ ½",
        ),
        (
            include_bytes!("../../../tests/fonts/MaconTestArabic.ttf"),
            "السلام عليكم",
        ),
        (
            include_bytes!("../../../tests/fonts/MaconTestMono.ttf"),
            "mono 0123",
        ),
        (
            include_bytes!("../../../tests/fonts/MaconTestColrV0.ttf"),
            "\u{e000}",
        ),
    ];
    for (font, text) in fonts {
        let mut system = TextSystem::with_font_data(font.to_vec()).unwrap();
        let placed = system.layout(text, &TextStyle::new(20.0), 1.0);
        assert!(!placed.is_empty());
        for glyph in placed.iter() {
            assert_eq!(system.admit_nesting(glyph.key), Some(glyph.key), "{text}");
        }
    }
}
