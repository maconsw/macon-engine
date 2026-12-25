//! Test glyph COLR v1 không có bản ghi v0 (cấu trúc của bản COLRv1 của Noto Color Emoji), vẽ bằng `colr.rs`.
//! Font thử: `tests/fonts/synth_color_fonts.py`, mỗi ký tự một tính năng của cây paint.

use super::colr::test_font;
use super::raster::GlyphBitmap;
use super::{Raster, TextStyle, TextSystem};

const PAINT: &[u8] = include_bytes!("../../tests/fonts/MaconTestColrV1Paint.ttf");
const COLR_V0: &[u8] = include_bytes!("../../tests/fonts/MaconTestColrV0.ttf");
const COLR_V1: &[u8] = include_bytes!("../../tests/fonts/MaconTestColrV1.ttf");
const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const CLEAR: [u8; 4] = [0; 4];

/// Cỡ chữ của mọi ca: 100 dp, tức 10 đơn vị font mỗi pixel.
const SIZE: f32 = 100.0;

fn raster(font: &[u8], text: &str, size: f32) -> Raster {
    let mut system = TextSystem::with_font_data(font.to_vec()).unwrap();
    let placed = system.layout(text, &TextStyle::new(size), 1.0);
    assert_eq!(placed.len(), 1, "{text:?}: một glyph");
    system.rasterize(placed[0].key)
}

fn colour(font: &[u8], text: &str) -> GlyphBitmap {
    let Raster::Color(bitmap) = raster(font, text, SIZE) else {
        panic!("{text:?}: COLR v1 phải ra ảnh màu");
    };
    assert_eq!(bitmap.data.len() as u32, bitmap.width * bitmap.height * 4);
    bitmap
}

/// Pixel chứa điểm `(x, y)` theo đơn vị font (trục y hướng lên, gốc ở bút).
fn at(bitmap: &GlyphBitmap, x: i32, y: i32) -> [u8; 4] {
    let column = x.div_euclid(10) - bitmap.left;
    let row = bitmap.top - 1 - y.div_euclid(10);
    let index = (row * bitmap.width as i32 + column) as usize;
    bitmap.data.as_chunks::<4>().0[index]
}

fn near(got: [u8; 4], want: [u8; 4], tolerance: u8) -> bool {
    got.iter()
        .zip(want)
        .all(|(g, w)| g.abs_diff(w) <= tolerance)
}

#[test]
fn a_solid_v1_glyph_has_the_same_placement_as_the_v0_glyph() {
    let v1 = colour(COLR_V1, "\u{E000}");
    let v0 = colour(COLR_V0, "\u{E000}");
    assert_eq!(
        (v1.left, v1.top, v1.width, v1.height),
        (v0.left, v0.top, v0.width, v0.height)
    );
    assert_eq!(at(&v1, 455, 455), RED);
}

#[test]
fn a_linear_gradient_runs_from_the_first_stop_to_the_last() {
    let bitmap = colour(PAINT, "\u{E000}");
    assert!(near(at(&bitmap, 5, 455), RED, 3));
    assert!(near(at(&bitmap, 895, 455), BLUE, 3));
    assert!(near(at(&bitmap, 455, 455), [127, 0, 128, 255], 3));
}

/// Mốc trong suốt vẫn góp màu của nó, như Chrome (Skia) vẽ Noto COLRv1: đỏ đặc sang xanh trong suốt có tím ở giữa. Nội
/// suy màu đã nhân alpha thì giữa dải vẫn đỏ thuần, làm lệch bóng của mặt và cờ thật tới hơn 20/255.
#[test]
fn a_gradient_to_a_transparent_stop_passes_through_its_colour() {
    let table = test_font::Table::root(test_font::glyph(test_font::BOX, &test_font::fade()));
    let bitmap = colour(&table.font(), "\u{E000}");
    let pixel = at(&bitmap, 455, 455);
    assert!(near(pixel, [64, 0, 64, 128], 3), "{pixel:?}");
}

#[test]
fn a_repeated_gradient_starts_again_after_its_last_stop() {
    let bitmap = colour(PAINT, "\u{E00A}");
    for (x, want) in [(155, RED), (455, BLUE), (755, RED)] {
        assert_eq!(at(&bitmap, x, 455), want, "x = {x}");
    }
}

#[test]
fn a_radial_gradient_is_padded_outside_its_circle() {
    let bitmap = colour(PAINT, "\u{E001}");
    assert!(near(at(&bitmap, 455, 455), RED, 6));
    assert!(near(at(&bitmap, 675, 455), [127, 0, 128, 255], 6));
    assert_eq!(at(&bitmap, 15, 15), BLUE, "góc nằm ngoài vòng tròn");
}

#[test]
fn a_sweep_gradient_turns_counter_clockwise_from_the_positive_x_axis() {
    let bitmap = colour(PAINT, "\u{E002}");
    assert_eq!(at(&bitmap, 455, 805), RED, "nửa trên: 0..180 độ");
    assert_eq!(at(&bitmap, 455, 105), BLUE, "nửa dưới: 180..360 độ");
}

#[test]
fn src_out_cuts_the_backdrop_out_of_the_source() {
    for text in ["\u{E003}", "\u{E007}"] {
        let bitmap = colour(PAINT, text);
        assert_eq!(at(&bitmap, 105, 105), GREEN, "{text:?}");
        for hole in [205, 455, 695] {
            assert_eq!(at(&bitmap, hole, hole), CLEAR, "{text:?}: lỗ 200..700");
        }
        assert_eq!(at(&bitmap, 705, 705), GREEN, "{text:?}");
    }
}

#[test]
fn layers_stack_in_order_and_follow_their_transform() {
    let bitmap = colour(PAINT, "\u{E004}");
    assert_eq!(at(&bitmap, 755, 755), BLUE, "ô 200..700 dời thành 300..800");
    assert_eq!(at(&bitmap, 255, 255), RED);
}

/// Atlas màu không nhuộm theo màu chữ, nên màu "foreground" là xám cố định, như swash làm với COLR v0.
#[test]
fn the_foreground_colour_is_the_fixed_grey_of_the_v0_path() {
    assert_eq!(
        at(&colour(PAINT, "\u{E005}"), 455, 455),
        [128, 128, 128, 255]
    );
}

#[test]
fn a_clip_box_crops_the_glyph() {
    let bitmap = colour(PAINT, "\u{E006}");
    assert_eq!((bitmap.left, bitmap.width, bitmap.height), (0, 45, 90));
    assert!(bitmap.data.as_chunks::<4>().0.iter().all(|p| *p == GREEN));
}

#[test]
fn paint_alpha_is_premultiplied() {
    let pixel = at(&colour(PAINT, "\u{E009}"), 455, 455);
    assert!(near(pixel, [128, 0, 0, 128], 1), "{pixel:?}");
}

/// Không vẽ được thì phải đếm, không vẽ hình sai: paint không có biên, và glyph lớn hơn giới hạn.
#[test]
fn an_unbounded_paint_and_an_oversized_glyph_are_unsupported() {
    assert!(matches!(
        raster(PAINT, "\u{E008}", SIZE),
        Raster::Unsupported
    ));
    let mut system = TextSystem::with_font_data(PAINT.to_vec()).unwrap();
    let placed = system.layout("\u{E000}", &TextStyle::new(256.0), 8.0);
    assert!(matches!(
        system.rasterize(placed[0].key),
        Raster::Unsupported
    ));
}

/// Font độc: hai cây hợp lệ mà đi hết cần khoảng 2^64 bước. Phải từ chối ngay (đi hết thì test không bao giờ xong).
#[test]
fn a_paint_tree_that_doubles_at_every_level_is_unsupported() {
    for table in test_font::exploding() {
        assert!(matches!(
            raster(&table.font(), "\u{E000}", SIZE),
            Raster::Unsupported
        ));
    }
}

/// Dáng của lá cờ có nhiều chi tiết (cờ của Noto có tới khoảng 6700 nút): 4096 hình nhỏ ở 200 px vẫn trong giới hạn,
/// vì mỗi hình chỉ tốn công trên diện tích của nó.
#[test]
fn thousands_of_small_shapes_are_drawn_at_200_px() {
    let Raster::Color(bitmap) = raster(&test_font::mosaic(64).font(), "\u{E000}", 200.0) else {
        panic!("glyph nhiều hình nhỏ phải vẽ được");
    };
    let inked = |x: u32, y: u32| bitmap.data[((y * bitmap.width + x) * 4 + 3) as usize] > 0;
    // Ô rộng 2,8 px, hình rộng 1,8 px: mọi khối 4×4 px đều chạm ít nhất một hình.
    for y in (0..bitmap.height - 4).step_by(4) {
        for x in (0..bitmap.width - 4).step_by(4) {
            assert!(
                (0..16).any(|i| inked(x + i % 4, y + i / 4)),
                "khối ({x}, {y}) trống"
            );
        }
    }
}
