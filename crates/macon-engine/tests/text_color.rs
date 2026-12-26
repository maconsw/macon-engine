//! E6b.4: glyph màu (emoji CBDT, COLR v0 và v1, sbix) vẽ bằng atlas RGBA; SVG được ĐẾM (không im
//! lặng). Cần adapter GPU (thiếu thì `skip_required`; CI đặt `MACON_REQUIRE_GPU`). Font test trong
//! `tests/fonts/README.md`.

mod common;

use common::golden;
use macon_engine::ResourceBudget;
use macon_engine::display_list::{ClipGroup, ClipShape, DisplayList, RectPrimitive, TextPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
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

/// 300 emoji cỡ khác nhau (mỗi cỡ là một khoá cache riêng) ~ 60..135 px: tổng diện tích lớn hơn atlas màu 1024². Vẽ trên
/// đích 800 × 640 dp.
fn more_emoji_than_the_atlas_holds() -> DisplayList {
    let mut many = DisplayList::new();
    for i in 0..300 {
        many.push_text(TextPrimitive::new(
            Point::new((i % 20) as f32 * 40.0, (i / 20) as f32 * 40.0),
            "😀",
            Color::BLACK,
            TextStyle::new(60.0 + i as f32 * 0.25),
        ));
    }
    many
}

/// Cỡ đích của `render` và của golden emoji (dp).
const SIZE: Size = Size::new(160.0, 64.0);

fn render(
    r: &mut OffscreenRenderer,
    system: &mut TextSystem,
    list: &DisplayList,
    scale: f32,
) -> Image {
    r.render(list, SIZE, scale, WHITE, Some(system))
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
fn colr_and_sbix_glyphs_are_drawn() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = common::renderer(true) else {
        return;
    };
    for (name, font) in [("COLR v0", COLR_V0), ("COLR v1", COLR_V1), ("sbix", SBIX)] {
        let mut system = only_font(font);
        let img = render(&mut r, &mut system, &scene(BOX, 48.0, Color::BLACK), 1.0);
        assert!(count(&img, reddish) > 400, "{name}: ô đỏ");
    }
    assert_eq!(r.resource_stats().diagnostics.glyphs_unsupported, 0);
}

/// Định dạng không vẽ được (SVG): KHÔNG vẽ hình đơn sắc sai, và phải được đếm.
#[test]
fn svg_glyphs_are_counted_not_silently_drawn() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = common::renderer(true) else {
        return;
    };
    let before = r.resource_stats().diagnostics.glyphs_unsupported;
    let mut system = only_font(SVG);
    let img = render(
        &mut r,
        &mut system,
        &scene(&BOX.repeat(3), 48.0, Color::BLACK),
        1.0,
    );
    assert_eq!(count(&img, not_background), 0, "không vẽ gì");
    let after = r.resource_stats().diagnostics.glyphs_unsupported;
    assert_eq!(after - before, 3, "mỗi lần xuất hiện đều đếm");
}

/// Font đầu tiên của mọi `TextSystem` có cùng id nội bộ, và các glyph trong `cases` cùng số 1, cùng cỡ: chỉ
/// `TextSystem` phân biệt chúng. Luân phiên các hệ chữ trên một bộ vẽ phải cho đúng ảnh và đúng số đếm như
/// khi mỗi hệ có bộ vẽ riêng, và sau mỗi lượt cache có đúng `entries` mục (lượt sau không nạp lại glyph).
fn check_systems_sharing_a_renderer(cases: &[(&str, &[u8], &str)], entries: usize) {
    let Some(mut shared) = common::renderer(true) else {
        return;
    };
    let mut cases: Vec<_> = cases
        .iter()
        .map(|&(name, font, text)| {
            let list = scene(text, 48.0, Color::BLACK);
            let mut system = only_font(font);
            let mut alone = common::renderer(true).expect("bộ vẽ riêng");
            let img = render(&mut alone, &mut system, &list, 1.0);
            let unsupported = alone.resource_stats().diagnostics.glyphs_unsupported;
            (name, system, list, img, unsupported)
        })
        .collect();
    let mut wrong = Vec::new();
    let mut cached = Vec::new();
    for round in 0..3 {
        if round == 2 {
            // Atlas màu đầy buộc xoá atlas: phải quên glyph của MỌI hệ, vì chúng chung atlas.
            let many = more_emoji_than_the_atlas_holds();
            let size = Size::new(800.0, 640.0);
            let full = shared.render(&many, size, 1.0, WHITE, Some(&mut only_font(EMOJI)));
            assert!(full.is_err(), "atlas phải đầy");
            // Chỉ còn glyph của lần vẽ lại, như ở bộ vẽ chưa từng vẽ hệ nào khác.
            let mut fresh = common::renderer(true).expect("bộ vẽ riêng");
            let full = fresh.render(&many, size, 1.0, WHITE, Some(&mut only_font(EMOJI)));
            assert!(full.is_err(), "atlas phải đầy");
            assert_eq!(
                shared.resource_stats().glyph_cache_entries,
                fresh.resource_stats().glyph_cache_entries
            );
        }
        for (name, system, list, expected, unsupported) in &mut cases {
            let before = shared.resource_stats().diagnostics.glyphs_unsupported;
            let img = render(&mut shared, system, list, 1.0);
            let counted = shared.resource_stats().diagnostics.glyphs_unsupported - before;
            let diff = img.max_channel_diff(expected);
            if diff != Some(0) || counted != *unsupported {
                wrong.push(format!(
                    "{name} lượt {round}: lệch {diff:?}, đếm {counted}/{unsupported}"
                ));
            }
        }
        cached.push(shared.resource_stats().glyph_cache_entries);
    }
    assert!(wrong.is_empty(), "lấy nhầm glyph của hệ khác: {wrong:?}");
    assert_eq!(cached, [entries; 3]);
}

#[test]
fn text_systems_sharing_a_renderer_never_draw_each_others_glyphs() {
    let _watchdog = common::watchdog!();
    check_systems_sharing_a_renderer(
        &[
            ("Latin", LATIN, "A"),
            ("COLR v0", COLR_V0, BOX),
            ("COLR v1", COLR_V1, BOX),
            ("sbix", SBIX, BOX),
        ],
        4,
    );
}

/// Glyph bị từ chối (SVG) của một hệ không làm mất glyph vẽ được của hệ khác, và ngược lại.
#[test]
fn a_glyph_refused_in_one_text_system_is_still_drawn_in_another() {
    let _watchdog = common::watchdog!();
    check_systems_sharing_a_renderer(&[("SVG", SVG, BOX), ("Latin", LATIN, "A")], 1);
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
    let style = TextStyle::new(40.0).with_family(FontFamily::Font(latin));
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
    r.set_budget(ResourceBudget::new(5 * MIB, 64 * MIB));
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

    // Thất bại không đổi trạng thái: lần vẽ lại vẫn bị từ chối, không tạo atlas, bộ đếm cộng dồn.
    let again = r.render(&list, Size::new(160.0, 64.0), 1.0, WHITE, Some(&mut system));
    assert!(
        matches!(again, Err(macon_engine::Error::Budget(_))),
        "{again:?}"
    );
    let stats = r.resource_stats();
    assert_eq!(stats.gpu_bytes_held, 4 * MIB, "vẫn chưa có atlas màu");
    assert_eq!(
        (
            stats.diagnostics.glyphs_dropped,
            stats.diagnostics.over_budget
        ),
        (2, 2)
    );
    assert_eq!(stats.diagnostics.glyphs_unsupported, 0);

    r.set_budget(ResourceBudget::default());
    let img = render(&mut r, &mut system, &list, 1.0);
    assert!(count(&img, yellowish) > 400, "nới ngân sách thì vẽ được");
    assert_eq!(
        r.resource_stats().gpu_bytes_held,
        8 * MIB,
        "atlas màu 4 MiB được tính"
    );
}

/// Thứ tự xếp lớp: nền, glyph mặt nạ, glyph màu, rồi hình đè lên (caret/chọn) theo ĐÚNG thứ tự của
/// display list, kể cả khi glyph màu và glyph mặt nạ nằm ở hai buffer/pipeline khác nhau.
mod order {
    use super::*;

    const FULL: Rect = Rect::new(Point::new(0.0, 0.0), Size::new(160.0, 64.0));
    const GREEN: Color = Color::rgb(0.0, 1.0, 0.0);

    fn system() -> (TextSystem, TextStyle) {
        let mut system = TextSystem::deterministic();
        let latin = system.load_font(LATIN.to_vec()).expect("latin");
        let emoji = system.load_font(EMOJI.to_vec()).expect("emoji");
        system
            .set_font_config(FontConfig::default().with_fallback(vec![emoji]))
            .expect("config");
        (
            system,
            TextStyle::new(56.0).with_family(FontFamily::Font(latin)),
        )
    }

    fn text(s: &str, style: TextStyle, color: Color) -> TextPrimitive {
        TextPrimitive::new(Point::new(4.0, 0.0), s, color, style)
    }

    fn draw(r: &mut OffscreenRenderer, system: &mut TextSystem, list: &DisplayList) -> Image {
        render(r, system, list, 1.0)
    }

    /// Các pixel (x, y) thoả `pred` trong `img`.
    fn pixels_where(img: &Image, pred: impl Fn([u8; 4]) -> bool) -> Vec<(u32, u32)> {
        (0..img.height)
            .flat_map(|y| (0..img.width).map(move |x| (x, y)))
            .filter(|&(x, y)| pred(img.pixel(x, y)))
            .collect()
    }

    fn black(p: [u8; 4]) -> bool {
        p[..3].iter().all(|c| *c < 60)
    }

    #[test]
    fn rects_glyphs_and_colour_glyphs_stack_in_display_list_order() {
        let _watchdog = common::watchdog!();
        let Some(mut r) = common::renderer(true) else {
            return;
        };
        let (mut system, style) = system();
        let only = |s: &str, color| {
            let mut list = DisplayList::new();
            list.push_text(text(s, style, color));
            list
        };
        let emoji_only = draw(&mut r, &mut system, &only("😀", Color::BLACK));
        let mono_only = draw(&mut r, &mut system, &only("M", Color::BLACK));
        // Điểm có cả mặt cười vàng lẫn nét chữ M đen khi vẽ riêng.
        let both: Vec<_> = pixels_where(&emoji_only, yellowish)
            .into_iter()
            .filter(|&(x, y)| black(mono_only.pixel(x, y)))
            .collect();
        assert!(both.len() > 20, "cần vùng chồng nhau: {}", both.len());
        let (x, y) = both[both.len() / 2];

        let mut both_text = |first: &str, second: &str| {
            let mut list = DisplayList::new();
            list.push_text(text(first, style, Color::BLACK));
            list.push_text(text(second, style, Color::BLACK));
            draw(&mut r, &mut system, &list)
        };
        // Mặt nạ vẽ SAU emoji thì đè lên emoji; vẽ TRƯỚC thì emoji đè lên.
        let mono_over = both_text("😀", "M").pixel(x, y);
        let emoji_over = both_text("M", "😀").pixel(x, y);
        assert!(black(mono_over), "M sau emoji phải đen: {mono_over:?}");
        assert!(
            yellowish(emoji_over),
            "emoji sau M phải vàng: {emoji_over:?}"
        );

        // Nền (rect) vẽ trước thì emoji đè lên; rect đặc vẽ sau thì che emoji.
        let mut list = DisplayList::new();
        list.push_rect(RectPrimitive::new(FULL, GREEN));
        list.push_text(text("😀", style, Color::BLACK));
        let p = draw(&mut r, &mut system, &list).pixel(x, y);
        assert!(yellowish(p), "emoji trên nền: {p:?}");
        let mut list = DisplayList::new();
        list.push_text(text("😀", style, Color::BLACK));
        list.push_rect(RectPrimitive::new(FULL, GREEN));
        let p = draw(&mut r, &mut system, &list).pixel(x, y);
        assert!(
            p[1] > 240 && p[0] < 20 && p[2] < 20,
            "rect đặc sau emoji: {p:?}"
        );

        // Chọn/caret: rect nửa trong suốt vẽ SAU emoji trộn lên emoji (vàng + xanh lam), không che hẳn.
        let overlay = Color::new(0.0, 0.0, 1.0, 0.5);
        let mut list = DisplayList::new();
        list.push_text(text("😀", style, Color::BLACK));
        list.push_rect(RectPrimitive::new(FULL, overlay));
        let (under, over) = (
            emoji_only.pixel(x, y),
            draw(&mut r, &mut system, &list).pixel(x, y),
        );
        assert!(over[2] > under[2] + 60, "thêm lam: {under:?} -> {over:?}");
        assert!(
            over[0] < under[0] && over[0] > 60,
            "vẫn còn vàng: {under:?} -> {over:?}"
        );
    }

    #[test]
    fn colour_glyphs_respect_clip_groups() {
        let _watchdog = common::watchdog!();
        let Some(mut r) = common::renderer(true) else {
            return;
        };
        let (mut system, style) = system();
        let mut inner = DisplayList::new();
        inner.push_text(text("😀", style, Color::BLACK));
        let left_half = Rect::new(Point::new(0.0, 0.0), Size::new(30.0, 64.0));
        let mut list = DisplayList::new();
        list.push_clip(ClipGroup::new(ClipShape::Rect(left_half), inner).expect("clip"));
        let img = render(&mut r, &mut system, &list, 1.0);
        assert!(count(&img, yellowish) > 100, "phần trong clip vẫn vẽ");
        let outside = (0..img.height)
            .flat_map(|y| (30..img.width).map(move |x| (x, y)))
            .filter(|&(x, y)| not_background(img.pixel(x, y)))
            .count();
        assert_eq!(outside, 0, "không pixel nào ngoài clip");
    }
}

/// So cảnh emoji ở `scale` với golden `name` trên adapter phần mềm và mặc định, ở `Msaa::Off` và `Msaa::X4`.
fn check_golden(name: &str, scale: f32) {
    let Some(mut renderers) = golden::renderers() else {
        return;
    };
    let mut system = only_font(EMOJI);
    let list = scene(
        "😀👨\u{200d}👩\u{200d}👧\u{1F1FB}\u{1F1F3}",
        40.0,
        Color::BLACK,
    );
    golden::check(&mut renderers, name, GOLDEN_TOLERANCE, |r| {
        r.render(&list, SIZE, scale, WHITE, Some(&mut system))
    });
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

/// Atlas màu là 1024x1024 (4 MiB) và KHÔNG tự lớn lên. Cảnh có quá nhiều glyph thì phải thất bại xác định:
/// `Err`, glyph bị đếm là bỏ, không treo, bộ nhớ GPU giữ nguyên; cảnh vừa vẽ sau đó vẫn đúng. Riêng glyph lớn hơn cả
/// atlas thì để trống và đếm, phần còn lại của cảnh vẫn vẽ.
mod atlas_limits {
    use super::*;

    fn full_error(res: &Result<Image, macon_engine::Error>) -> bool {
        matches!(res, Err(macon_engine::Error::Device(m)) if m.contains("atlas"))
    }

    #[test]
    fn glyph_larger_than_the_atlas_is_left_blank_and_the_frame_is_drawn() {
        let _watchdog = common::watchdog!();
        let Some(mut r) = common::renderer(true) else {
            return;
        };
        let mut system = only_font(EMOJI);
        // 256 dp x scale 8 = bitmap ~2048 px > 1024 px của atlas.
        let big = scene("😀", 256.0, Color::BLACK);
        for round in 1..=2u64 {
            let res = r.render(&big, Size::new(400.0, 400.0), 8.0, WHITE, Some(&mut system));
            assert!(
                res.is_ok(),
                "một glyph quá cỡ không làm mất cả ảnh: {res:?}"
            );
            let stats = r.resource_stats();
            assert_eq!(stats.diagnostics.glyphs_unsupported, round, "{stats:?}");
            assert_eq!(stats.diagnostics.glyphs_dropped, 0, "atlas không đầy");
            assert_eq!(stats.diagnostics.over_budget, 0, "không phải lỗi ngân sách");
            assert_eq!(stats.gpu_bytes_held, 4 * MIB, "không tạo atlas màu vô ích");
        }
        // Cảnh vừa atlas vẫn vẽ đúng ngay sau đó (không có trạng thái hỏng/handle cũ).
        let ok = scene("😀", 48.0, Color::BLACK);
        let img = render(&mut r, &mut system, &ok, 1.0);
        assert!(count(&img, yellowish) > 400);
        assert_eq!(r.resource_stats().gpu_bytes_held, 8 * MIB);
    }

    #[test]
    fn scene_with_more_colour_glyphs_than_the_atlas_holds_fails_then_a_smaller_one_draws() {
        let _watchdog = common::watchdog!();
        let Some(mut r) = common::renderer(true) else {
            return;
        };
        let mut system = only_font(EMOJI);
        let many = more_emoji_than_the_atlas_holds();
        let mut dropped = 0;
        for _ in 0..3 {
            let res = r.render(
                &many,
                Size::new(800.0, 640.0),
                1.0,
                WHITE,
                Some(&mut system),
            );
            assert!(full_error(&res), "{res:?}");
            let stats = r.resource_stats();
            assert!(stats.diagnostics.glyphs_dropped > dropped, "đếm cộng dồn");
            dropped = stats.diagnostics.glyphs_dropped;
            assert_eq!(stats.gpu_bytes_held, 8 * MIB, "atlas không tăng thêm");
        }
        let few = scene("😀", 48.0, Color::BLACK);
        let img = render(&mut r, &mut system, &few, 1.0);
        assert!(count(&img, yellowish) > 400, "phục hồi ở khung kế tiếp");
        assert_eq!(r.resource_stats().gpu_bytes_held, 8 * MIB);
    }

    /// Ngân sách phải được kiểm khi atlas màu được TẠO (lần đầu hoặc tạo lại sau khi ngân sách đổi),
    /// và `gpu_bytes_held` phải khớp thực tế ở mỗi bước.
    #[test]
    fn colour_atlas_creation_always_passes_the_budget_check_and_bytes_stay_consistent() {
        let _watchdog = common::watchdog!();
        let Some(mut r) = common::renderer(true) else {
            return;
        };
        let mut system = only_font(EMOJI);
        let list = scene("😀", 48.0, Color::BLACK);
        let tight = ResourceBudget::new(5 * MIB, 64 * MIB);
        // Lặp: nới -> tạo atlas (8 MiB); siết lại dưới mức đang giữ -> không có phân bổ mới, nhưng
        // atlas đang giữ vẫn dùng được và số byte không đổi; renderer mới + ngân sách chặt -> từ chối.
        r.set_budget(ResourceBudget::default());
        let _ = render(&mut r, &mut system, &list, 1.0);
        assert_eq!(r.resource_stats().gpu_bytes_held, 8 * MIB);
        r.set_budget(tight);
        let res = r.render(&list, Size::new(160.0, 64.0), 1.0, WHITE, Some(&mut system));
        let held = r.resource_stats().gpu_bytes_held;
        assert!(
            held == 8 * MIB,
            "không giải phóng/tạo lại ngầm: {held} ({res:?})"
        );
        let mut fresh = common::renderer(true).expect("renderer");
        fresh.set_budget(tight);
        let mut system2 = only_font(EMOJI);
        let res = fresh.render(
            &list,
            Size::new(160.0, 64.0),
            1.0,
            WHITE,
            Some(&mut system2),
        );
        assert!(
            matches!(res, Err(macon_engine::Error::Budget(_))),
            "{res:?}"
        );
        assert_eq!(fresh.resource_stats().gpu_bytes_held, 4 * MIB);
    }
}

/// Atlas màu được tạo LƯỜI, SAU khi room instance của primitive đã tính: tổng GPU thật
/// (đích + đọc về + `gpu_bytes_held` + instance đã dựng) không được vượt ngân sách ở bất kỳ nhánh nào.
mod budget_total {
    use super::*;

    /// Đích của [`run`]: đủ rộng để mọi chữ nằm trong khung, vì chữ ngoài khung không ghi instance.
    const WIDE: Size = Size::new(1024.0, 1024.0);
    const RESERVED_WIDE: u64 = 8 * MIB; // đích 1024x1024 RGBA (4 MiB) + đọc về (4 MiB)
    const RESERVED: u64 = 32 * 1024; // chỗ cho đích nhỏ của [`small`]
    const QUAD: u64 = 64;

    /// Một primitive = 1 emoji + `n` chữ 'W' (emoji đứng đầu hoặc cuối); trả (tổng, ngân sách, held, kết quả).
    fn run(emoji_first: bool, n: usize, slack: u64) -> Option<(u64, u64, u64, bool)> {
        let mut r = common::renderer(true)?;
        let mut system = TextSystem::deterministic();
        let latin = system.load_font(LATIN.to_vec()).expect("latin");
        let emoji = system.load_font(EMOJI.to_vec()).expect("emoji");
        system
            .set_font_config(FontConfig::default().with_fallback(vec![emoji]))
            .expect("config");
        let text = if emoji_first {
            format!("😀{}", "W".repeat(n))
        } else {
            format!("{}😀", "W".repeat(n))
        };
        let mut list = DisplayList::new();
        list.push_text(TextPrimitive::new(
            Point::new(0.0, 0.0),
            text,
            Color::BLACK,
            TextStyle::new(2.0)
                .with_family(FontFamily::Font(latin))
                .with_max_width(1000.0),
        ));
        let budget = RESERVED_WIDE + 8 * MIB + slack;
        r.set_budget(ResourceBudget::new(budget, 1 << 30));
        let res = r.render(&list, WIDE, 1.0, WHITE, Some(&mut system));
        let s = r.resource_stats();
        let built = (n as u64 + 1).saturating_sub(s.diagnostics.over_budget);
        let total = RESERVED_WIDE + s.gpu_bytes_held + built * QUAD;
        eprintln!(
            "emoji_first={emoji_first} n={n} slack={slack}: held={} total={total} budget={budget} ok={} {:?}",
            s.gpu_bytes_held,
            res.is_ok(),
            s.diagnostics
        );
        Some((total, budget, s.gpu_bytes_held, res.is_ok()))
    }

    #[test]
    fn total_gpu_bytes_never_exceed_the_budget_when_the_colour_atlas_is_created_lazily() {
        let _watchdog = common::watchdog!(300);
        for emoji_first in [true, false] {
            for slack in [0, 1024, MIB, 3 * MIB] {
                let Some((total, budget, _, _)) = run(emoji_first, 120_000, slack) else {
                    return;
                };
                assert!(
                    total <= budget,
                    "emoji_first={emoji_first} slack={slack}: tổng {total} > ngân sách {budget}"
                );
            }
        }
    }

    /// Cảnh nhỏ: emoji + vài chữ, với ngân sách CPU và GPU cho trước.
    fn small(cpu: u64, gpu: u64) -> Option<(Result<Image, macon_engine::Error>, u64, u64)> {
        let mut r = common::renderer(true)?;
        let mut system = only_font(EMOJI);
        r.set_budget(ResourceBudget::new(gpu, cpu));
        let res = r.render(
            &scene("😀", 48.0, Color::BLACK),
            Size::new(160.0, 64.0),
            1.0,
            WHITE,
            Some(&mut system),
        );
        let s = r.resource_stats();
        Some((res, s.diagnostics.over_budget, s.gpu_bytes_held))
    }

    /// Chi phí atlas 4 MiB chỉ tính vào GPU: ngân sách CPU nhỏ hơn 4 MiB mà GPU đủ chỗ thì emoji VẪN vẽ.
    #[test]
    fn colour_atlas_cost_is_not_charged_to_a_small_cpu_budget() {
        let _watchdog = common::watchdog!(300);
        let Some((res, over, held)) = small(MIB, RESERVED + 8 * MIB + MIB) else {
            return;
        };
        let img = res.expect("emoji vẽ được: CPU chỉ chịu chi phí instance");
        assert!(count(&img, yellowish) > 400, "glyph màu phải hiện");
        assert_eq!((over, held), (0, 8 * MIB));
    }

    /// Đối xứng: GPU không đủ chỗ cho atlas (CPU dư) thì bỏ emoji và đếm `over_budget`.
    #[test]
    fn colour_atlas_is_refused_when_only_the_gpu_budget_lacks_room() {
        let _watchdog = common::watchdog!(300);
        let Some((res, over, held)) = small(1 << 30, RESERVED + 4 * MIB + MIB) else {
            return;
        };
        assert!(
            matches!(res, Err(macon_engine::Error::Budget(_))),
            "{res:?}"
        );
        assert_eq!((over, held), (1, 4 * MIB));
    }

    #[test]
    fn an_ok_render_never_hides_an_over_budget_total() {
        let _watchdog = common::watchdog!(300);
        let Some((total, budget, _, ok)) = run(true, 70_000, MIB) else {
            return;
        };
        assert!(
            total <= budget,
            "tổng {total} > ngân sách {budget} (ok={ok})"
        );
    }
}
