//! E6b.4: glyph màu (emoji CBDT, COLR v0, sbix) vẽ bằng atlas RGBA; COLR v1/SVG được ĐẾM (không im
//! lặng). Cần adapter GPU (thiếu thì `skip_required`; CI đặt `MACON_REQUIRE_GPU`). Font test trong
//! `tests/fonts/README.md`.

mod common;

use macon_engine::ResourceBudget;
use macon_engine::display_list::{DisplayList, TextPrimitive};
use macon_engine::geometry::{Color, Point, Size};
use macon_engine::offscreen::{Image, OffscreenRenderer};
use macon_engine::text::{FontConfig, FontFamily, TextStyle, TextSystem};

const EMOJI: &[u8] = include_bytes!("fonts/MaconTestEmoji.ttf");
const COLR_V0: &[u8] = include_bytes!("fonts/MaconTestColrV0.ttf");
const COLR_V1: &[u8] = include_bytes!("fonts/MaconTestColrV1.ttf");
const SBIX: &[u8] = include_bytes!("fonts/MaconTestSbix.ttf");
const SVG: &[u8] = include_bytes!("fonts/MaconTestSvg.ttf");
const LATIN: &[u8] = include_bytes!("fonts/BeVietnamPro-Regular.ttf");
const WHITE: Color = Color::rgb(1.0, 1.0, 1.0);
const BOX: &str = "\u{E000}";
const MIB: u64 = 1 << 20;
/// Dung sai mỗi kênh (/255) khi so golden: cùng giá trị với golden hiện có (`tests/offscreen.rs`).
const GOLDEN_TOLERANCE: u8 = 3;

fn scene(text: &str, size: f32, color: Color) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_text(TextPrimitive::new(
        Point::new(4.0, 4.0),
        text,
        color,
        TextStyle::new(size),
    ));
    list
}

fn render(
    r: &mut OffscreenRenderer,
    system: &mut TextSystem,
    list: &DisplayList,
    scale: f32,
) -> Image {
    r.render(list, Size::new(160.0, 64.0), scale, WHITE, Some(system))
        .expect("render")
}

fn only_font(font: &[u8]) -> TextSystem {
    TextSystem::with_font_data(font.to_vec()).expect("font")
}

fn count(img: &Image, pred: impl Fn([u8; 4]) -> bool) -> usize {
    (0..img.height)
        .flat_map(|y| (0..img.width).map(move |x| (x, y)))
        .filter(|&(x, y)| pred(img.pixel(x, y)))
        .count()
}

fn not_background(p: [u8; 4]) -> bool {
    p[..3] != [255, 255, 255]
}

/// Vàng của mặt cười (không phải đen/xám của màu chữ).
fn yellowish(p: [u8; 4]) -> bool {
    p[0] > 200 && p[1] > 140 && p[2] < 120
}

fn reddish(p: [u8; 4]) -> bool {
    p[0] > 200 && p[1] < 60 && p[2] < 60
}

#[test]
fn colour_emoji_is_drawn_in_its_own_colours_and_is_not_counted_unsupported() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = common::renderer(true) else {
        return;
    };
    let mut system = only_font(EMOJI);
    // Màu chữ ĐEN: emoji vẫn phải ra màu của chính nó, không bị tô đen.
    let img = render(&mut r, &mut system, &scene("😀", 48.0, Color::BLACK), 1.0);
    assert!(count(&img, yellowish) > 400, "mặt cười vàng");
    assert_eq!(
        count(&img, |p| p[..3] == [0, 0, 0]),
        0,
        "không tô đen emoji"
    );
    let diag = r.resource_stats().diagnostics;
    assert_eq!(diag.glyphs_unsupported, 0);
    assert_eq!(diag.glyphs_dropped, 0);
}

#[test]
fn zwj_sequence_and_flag_are_each_one_drawn_glyph() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = common::renderer(true) else {
        return;
    };
    let mut system = only_font(EMOJI);
    for text in ["👨\u{200d}👩\u{200d}👧", "\u{1F1FB}\u{1F1F3}"] {
        let img = render(&mut r, &mut system, &scene(text, 48.0, Color::BLACK), 1.0);
        assert!(count(&img, not_background) > 400, "{text:?} phải được vẽ");
        // Một cụm = một glyph: không có hai hình emoji tách nhau.
        let layout = system
            .layout_text(text, &TextStyle::new(48.0), &[])
            .expect("layout");
        assert_eq!(layout.glyph_report().glyphs, 1, "{text:?}");
    }
    assert_eq!(r.resource_stats().diagnostics.glyphs_unsupported, 0);
}

#[test]
fn text_colour_alpha_scales_the_emoji_but_rgb_does_not_tint_it() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = common::renderer(true) else {
        return;
    };
    let mut system = only_font(EMOJI);
    let opaque = render(&mut r, &mut system, &scene("😀", 48.0, Color::BLACK), 1.0);
    let half = render(
        &mut r,
        &mut system,
        &scene("😀", 48.0, Color::new(0.0, 0.0, 0.0, 0.5)),
        1.0,
    );
    // Cùng một pixel vàng ở bản đặc: bản nửa trong suốt phải nhạt hơn (kênh lam cao hơn trên nền
    // trắng) nhưng vẫn không bị tô đen.
    let (x, y) = (0..opaque.height)
        .flat_map(|y| (0..opaque.width).map(move |x| (x, y)))
        .find(|&(x, y)| yellowish(opaque.pixel(x, y)))
        .expect("có pixel vàng");
    let (a, b) = (opaque.pixel(x, y), half.pixel(x, y));
    assert!(
        b[2] > a[2] + 40,
        "nửa trong suốt phải nhạt hơn: {a:?} -> {b:?}"
    );
    assert!(b[0] > 200, "không bị tô đen: {b:?}");
}

#[test]
fn colr_v0_and_sbix_glyphs_are_drawn() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = common::renderer(true) else {
        return;
    };
    for (name, font) in [("COLR v0", COLR_V0), ("sbix", SBIX)] {
        let mut system = only_font(font);
        let img = render(&mut r, &mut system, &scene(BOX, 48.0, Color::BLACK), 1.0);
        assert!(count(&img, reddish) > 400, "{name}: ô đỏ");
    }
    assert_eq!(r.resource_stats().diagnostics.glyphs_unsupported, 0);
}

/// Định dạng backend không vẽ được (COLR v1, SVG): KHÔNG vẽ hình đơn sắc sai, và phải được đếm.
#[test]
fn colr_v1_and_svg_are_counted_not_silently_drawn() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = common::renderer(true) else {
        return;
    };
    for (name, font) in [("COLR v1", COLR_V1), ("SVG", SVG)] {
        let before = r.resource_stats().diagnostics.glyphs_unsupported;
        let mut system = only_font(font);
        let img = render(
            &mut r,
            &mut system,
            &scene(&BOX.repeat(3), 48.0, Color::BLACK),
            1.0,
        );
        assert_eq!(count(&img, not_background), 0, "{name}: không vẽ gì");
        let after = r.resource_stats().diagnostics.glyphs_unsupported;
        assert_eq!(after - before, 3, "{name}: mỗi lần xuất hiện đều đếm");
    }
}

/// Chữ thường (Latin) và emoji dự phòng cùng một primitive: chữ vẫn theo màu chữ, emoji theo màu của nó.
#[test]
fn latin_text_keeps_its_colour_next_to_a_fallback_emoji() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = common::renderer(true) else {
        return;
    };
    let mut system = TextSystem::deterministic();
    let latin = system.load_font(LATIN.to_vec()).expect("latin");
    let emoji = system.load_font(EMOJI.to_vec()).expect("emoji");
    system
        .set_font_config(FontConfig::default().with_fallback(vec![emoji]))
        .expect("config");
    let style = TextStyle::new(40.0).family(FontFamily::Font(latin));
    let mut list = DisplayList::new();
    list.push_text(TextPrimitive::new(
        Point::new(4.0, 4.0),
        "Hi😀",
        Color::rgb(0.0, 0.0, 1.0),
        style,
    ));
    let img = render(&mut r, &mut system, &list, 1.0);
    let bluish = |p: [u8; 4]| p[2] > 150 && p[0] < 100 && p[1] < 100;
    assert!(count(&img, bluish) > 40, "chữ Latin xanh");
    assert!(count(&img, yellowish) > 300, "emoji vàng");
    assert_eq!(r.resource_stats().diagnostics.glyphs_unsupported, 0);
}

/// Atlas màu 4 MiB tính vào `ResourceBudget`: không vừa thì bỏ glyph, đếm (`glyphs_dropped` và
/// `over_budget`), không panic; nới ngân sách thì glyph được vẽ (không bị nhớ là đã hỏng).
#[test]
fn colour_atlas_over_budget_drops_and_counts_then_recovers() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = common::renderer(true) else {
        return;
    };
    let mut system = only_font(EMOJI);
    let list = scene("😀", 48.0, Color::BLACK);
    // Atlas mặt nạ 4 MiB + chỗ cho đích/đọc về, nhưng KHÔNG đủ 4 MiB nữa cho atlas màu.
    r.set_budget(ResourceBudget {
        max_gpu_bytes: 5 * MIB,
        max_cpu_bytes: 64 * MIB,
    });
    // Đường offscreen có kênh lỗi: phần bị bỏ vì ngân sách là `Error::Budget`.
    let result = r.render(&list, Size::new(160.0, 64.0), 1.0, WHITE, Some(&mut system));
    assert!(
        matches!(result, Err(macon_engine::Error::Budget(_))),
        "{result:?}"
    );
    let d = r.resource_stats().diagnostics;
    assert_eq!((d.glyphs_dropped, d.over_budget), (1, 1), "{d:?}");
    assert_eq!(
        r.resource_stats().gpu_bytes_held,
        4 * MIB,
        "chưa tạo atlas màu"
    );

    r.set_budget(ResourceBudget::default());
    let img = render(&mut r, &mut system, &list, 1.0);
    assert!(count(&img, yellowish) > 400, "nới ngân sách thì vẽ được");
    assert_eq!(
        r.resource_stats().gpu_bytes_held,
        8 * MIB,
        "atlas màu 4 MiB được tính"
    );
}

fn golden_path(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden")
        .join(name)
}

fn read_png(path: &std::path::Path) -> Image {
    let file = std::fs::File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .expect("png header");
    let mut rgba = vec![0; reader.output_buffer_size().expect("png size")];
    let info = reader.next_frame(&mut rgba).expect("png data");
    assert_eq!(
        info.color_type,
        png::ColorType::Rgba,
        "golden must be RGBA8"
    );
    rgba.truncate(info.buffer_size());
    Image {
        width: info.width,
        height: info.height,
        rgba,
    }
}

/// So cảnh emoji ở `scale` với golden `name` trên adapter phần mềm và mặc định.
/// `MACON_UPDATE_GOLDEN=1` ghi lại golden từ adapter phần mềm.
fn check_golden(name: &str, scale: f32) {
    let (Some(mut default), Some(mut software)) = (common::renderer(false), common::renderer(true))
    else {
        return;
    };
    let mut system = only_font(EMOJI);
    let list = scene(
        "😀👨\u{200d}👩\u{200d}👧\u{1F1FB}\u{1F1F3}",
        40.0,
        Color::BLACK,
    );
    let from_software = render(&mut software, &mut system, &list, scale);
    if std::env::var_os("MACON_UPDATE_GOLDEN").is_some() {
        let path = golden_path(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("create golden dir");
        from_software.write_png(&path).expect("write golden");
        eprintln!("UPDATED {}", path.display());
    }
    let golden = read_png(&golden_path(name));
    for (label, image) in [
        ("software", from_software),
        ("default", render(&mut default, &mut system, &list, scale)),
    ] {
        let diff = image
            .max_channel_diff(&golden)
            .unwrap_or_else(|| panic!("{label}: size differs from golden {name}"));
        eprintln!("MEASURED {name} {label}: max channel diff {diff}/255");
        assert!(
            diff <= GOLDEN_TOLERANCE,
            "{label} differs from {name} by {diff}/255 (tolerance {GOLDEN_TOLERANCE})"
        );
    }
}

#[test]
fn colour_emoji_matches_golden_at_1x() {
    let _watchdog = common::watchdog!();
    check_golden("emoji_1x.png", 1.0);
}

#[test]
fn colour_emoji_matches_golden_at_2x() {
    let _watchdog = common::watchdog!();
    check_golden("emoji_2x.png", 2.0);
}
