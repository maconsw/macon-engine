//! Test pixel thật bằng `OffscreenRenderer`. Chỉ chạy khi máy có adapter GPU; nếu không thì bỏ
//! qua và in `SKIPPED` (chạy với `--nocapture` để thấy). Đặt `MACON_REQUIRE_GPU=1` (CI) để biến mọi
//! lần bỏ qua thành test FAIL, tránh báo xanh giả khi không có adapter hoặc font.

mod common;
/// Cấu hình `Msaa` công khai và bộ đếm `effects_degraded` (WP-MSAA b6).
#[path = "offscreen/msaa.rs"]
mod msaa;
/// Gradient của hình chữ nhật (WP-GRAD): module con để dùng chung mục `offscreen` trong danh sách test GPU.
#[path = "offscreen/paint.rs"]
mod paint;
/// Ảnh A/B của WP-RT1 (`#[ignore]`, chỉ ghi byte ảnh để so `main` với nhánh).
#[path = "offscreen/rt1_ab.rs"]
mod rt1_ab;
/// Số đo hiện trạng trước WP-RT1 (`#[ignore]`, chỉ in `MEASURED`).
#[path = "offscreen/rt1_baseline.rs"]
mod rt1_baseline;

use common::{renderer, skip_required as skip};
use macon_engine::Error;
use macon_engine::display_list::{DisplayList, RectPrimitive, TextPrimitive, ViewportPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::offscreen::{Image, OffscreenConfig, OffscreenRenderer};
use macon_engine::profile::{FrameAttemptOutcome, FrameStats, ProfileLevel};
use macon_engine::text::{TextStyle, TextSystem};

const BACKGROUND: Color = Color::rgb(0.1, 0.1, 0.1);
/// 0.1 sRGB * 255 = 25.5 → 26 (làm tròn) hoặc 25 tuỳ bộ xử lý.
const BACKGROUND_RGB: [u8; 3] = [26, 26, 26];
const SIZE: Size = Size::new(160.0, 60.0);

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

/// Cảnh không có chữ: nền + 3 hình (đặc, bo tròn, bo góc có viền).
fn shapes_scene() -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        rect(10.0, 10.0, 40.0, 40.0),
        Color::rgb(1.0, 0.0, 0.0),
    ));
    list.push_rect(
        RectPrimitive::new(rect(60.0, 10.0, 40.0, 40.0), Color::rgb(0.0, 1.0, 0.0)).rounded(20.0),
    );
    list.push_rect(
        RectPrimitive::new(rect(110.0, 10.0, 40.0, 40.0), Color::WHITE)
            .rounded(8.0)
            .bordered(4.0, Color::rgb(0.0, 0.0, 1.0)),
    );
    list
}

fn render_list(renderer: &mut OffscreenRenderer, list: &DisplayList, scale: f32) -> Image {
    renderer
        .render(list, SIZE, scale, BACKGROUND, None)
        .expect("render")
}

/// Font nhúng chỉ cho test (OFL), nguồn và hash: `docs/research/offscreen-golden.md`.
const TEST_FONT: &[u8] = include_bytes!("fonts/BeVietnamPro-Regular.ttf");

fn test_text_system() -> TextSystem {
    TextSystem::with_font_data(TEST_FONT.to_vec()).expect("embedded test font")
}

fn render_shapes(renderer: &mut OffscreenRenderer, scale: f32) -> Image {
    render_list(renderer, &shapes_scene(), scale)
}

fn assert_near(actual: [u8; 4], expected: [u8; 3], what: &str) {
    for channel in 0..3 {
        assert!(
            actual[channel].abs_diff(expected[channel]) <= 1,
            "{what}: {actual:?} vs {expected:?}"
        );
    }
    assert_eq!(actual[3], 255, "{what}: alpha");
}

#[test]
fn image_has_ceil_of_dp_times_scale() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer(false) else { return };
    let img = render_shapes(&mut r, 1.0);
    assert_eq!((img.width, img.height), (160, 60));
    let img = render_shapes(&mut r, 1.25);
    assert_eq!((img.width, img.height), (200, 75));
    assert_eq!(img.rgba.len(), 200 * 75 * 4);
}

#[test]
fn solid_rect_and_background() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer(false) else { return };
    let img = render_shapes(&mut r, 1.0);
    assert_near(img.pixel(0, 0), BACKGROUND_RGB, "background");
    assert_near(img.pixel(30, 30), [255, 0, 0], "red rect centre");
    assert_near(img.pixel(9, 30), BACKGROUND_RGB, "just left of red rect");
    assert_near(img.pixel(50, 30), BACKGROUND_RGB, "just right of red rect");
}

#[test]
fn rounded_corner_is_cut_but_centre_is_filled() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer(false) else { return };
    let img = render_shapes(&mut r, 1.0);
    assert_near(img.pixel(80, 30), [0, 255, 0], "green circle centre");
    // Góc trên-trái của hình bo tròn bán kính 20 nằm ngoài đường tròn → vẫn là nền.
    assert_near(img.pixel(61, 11), BACKGROUND_RGB, "outside circle corner");
}

#[test]
fn border_and_fill_have_their_own_colours() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer(false) else { return };
    let img = render_shapes(&mut r, 1.0);
    assert_near(img.pixel(130, 30), [255, 255, 255], "fill");
    assert_near(img.pixel(111, 30), [0, 0, 255], "left border (4dp wide)");
    assert_near(img.pixel(130, 11), [0, 0, 255], "top border");
}

#[test]
fn scale_two_doubles_pixel_extent() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer(false) else { return };
    let img = render_shapes(&mut r, 2.0);
    assert_eq!((img.width, img.height), (320, 120));
    assert_near(img.pixel(60, 60), [255, 0, 0], "red rect centre at 2x");
    assert_near(
        img.pixel(99, 60),
        [255, 0, 0],
        "inside red rect right edge at 2x",
    );
    assert_near(img.pixel(101, 60), BACKGROUND_RGB, "outside red rect at 2x");
}

#[test]
fn zero_size_is_an_error() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer(false) else { return };
    let result = r.render(
        &DisplayList::new(),
        Size::new(0.0, 10.0),
        1.0,
        BACKGROUND,
        None,
    );
    assert!(matches!(result, Err(Error::InvalidSize(_))));
}

#[test]
fn text_without_text_system_is_an_error() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer(false) else { return };
    let mut list = DisplayList::new();
    list.push_text(TextPrimitive::new(
        Point::new(0.0, 0.0),
        "x",
        Color::WHITE,
        TextStyle::new(12.0),
    ));
    let result = r.render(&list, SIZE, 1.0, BACKGROUND, None);
    assert!(matches!(result, Err(Error::Font(_))));
}

#[test]
fn text_paints_pixels_inside_its_box_only() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer(false) else { return };
    let Ok(mut text) = TextSystem::new() else {
        skip("no system fonts");
        return;
    };
    let style = TextStyle::new(20.0);
    let content = "Tiếng Việt: Ặ ữ Đ đ";
    let size = text.measure(content, &style);
    let mut list = DisplayList::new();
    list.push_text(TextPrimitive::new(
        Point::new(10.0, 10.0),
        content,
        Color::WHITE,
        style,
    ));
    let img = r
        .render(
            &list,
            Size::new(260.0, 50.0),
            1.0,
            Color::BLACK,
            Some(&mut text),
        )
        .expect("render");
    let (mut inside, mut outside) = (0, 0);
    for y in 0..img.height {
        for x in 0..img.width {
            let lit = img.pixel(x, y)[0] > 0;
            let in_box = (x as f32) >= 10.0 - 4.0
                && (x as f32) <= 10.0 + size.width + 4.0
                && (y as f32) >= 10.0 - 4.0
                && (y as f32) <= 10.0 + size.height + 4.0;
            match (lit, in_box) {
                (true, true) => inside += 1,
                (true, false) => outside += 1,
                _ => {}
            }
        }
    }
    assert!(
        inside > 100,
        "expected glyph pixels inside the text box, got {inside}"
    );
    assert_eq!(outside, 0, "pixels painted outside the measured text box");
}

/// Dung sai mỗi kênh (/255) khi so với ảnh golden. Đo trên một máy (RTX 5060 vs WARP, cảnh
/// `shapes_scene`, scale 1/1.25/2): lệch tối đa 1/255, 1/255, 2/255. Chọn 3 = số đo lớn nhất
/// (2) + 1 làm biên vì mới đo một cặp adapter. Chi tiết và giới hạn: `docs/research/offscreen-golden.md`.
const GOLDEN_TOLERANCE: u8 = 3;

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

/// So `shapes_scene` ở `scale` với golden `name` trên cả adapter mặc định lẫn phần mềm.
/// Đặt `MACON_UPDATE_GOLDEN=1` để ghi lại golden từ adapter phần mềm (ổn định hơn GPU thật).
fn check_golden(name: &str, scale: f32, scene: fn() -> DisplayList) {
    check_golden_with(name, scale, SIZE, GOLDEN_TOLERANCE, None, scene);
}

/// Như `check_golden` nhưng có kích thước cảnh, dung sai và font riêng (cảnh có chữ).
/// Golden chữ dùng chung `GOLDEN_TOLERANCE`: đo GPU thật vs WARP lệch 1/255 (xem docs).
fn check_golden_with(
    name: &str,
    scale: f32,
    size: Size,
    tolerance: u8,
    mut text: Option<&mut TextSystem>,
    scene: fn() -> DisplayList,
) {
    let (Some(mut default), Some(mut software)) = (renderer(false), renderer(true)) else {
        return;
    };
    let mut render = |r: &mut OffscreenRenderer| {
        r.render(&scene(), size, scale, BACKGROUND, text.as_deref_mut())
            .expect("render")
    };
    let from_software = render(&mut software);
    if std::env::var_os("MACON_UPDATE_GOLDEN").is_some() {
        let path = golden_path(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("create golden dir");
        from_software.write_png(&path).expect("write golden");
        eprintln!("UPDATED {}", path.display());
    }
    let golden = read_png(&golden_path(name));
    for (label, image) in [
        ("software", from_software),
        ("default", render(&mut default)),
    ] {
        let diff = image
            .max_channel_diff(&golden)
            .unwrap_or_else(|| panic!("{label}: size differs from golden {name}"));
        eprintln!("MEASURED {name} {label}: max channel diff {diff}/255");
        assert!(
            diff <= tolerance,
            "{label} differs from {name} by {diff}/255 (tolerance {tolerance})"
        );
    }
}

#[test]
fn shapes_match_golden_at_1x() {
    let _watchdog = common::watchdog!();
    check_golden("shapes_1x.png", 1.0, shapes_scene);
}

#[test]
fn shapes_match_golden_at_1_25x() {
    let _watchdog = common::watchdog!();
    check_golden("shapes_1_25x.png", 1.25, shapes_scene);
}

/// Nhiều ký tự duy nhất ở cỡ lớn để làm đầy atlas glyph (2048x2048).
fn atlas_flood_scene() -> DisplayList {
    let chars: String = ('\u{20}'..='\u{24F}')
        .chain('\u{370}'..='\u{4FF}')
        .filter(|c| !c.is_control())
        .collect();
    let mut list = DisplayList::new();
    list.push_text(TextPrimitive::new(
        Point::new(0.0, 0.0),
        chars,
        Color::WHITE,
        TextStyle::new(160.0).with_max_width(780.0),
    ));
    list
}

#[test]
fn glyph_atlas_overflow_is_an_error_not_a_panic_and_recovers() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer(false) else { return };
    let Ok(mut text) = TextSystem::new() else {
        skip("no system fonts");
        return;
    };
    let flood = r.render(
        &atlas_flood_scene(),
        Size::new(800.0, 400.0),
        1.0,
        Color::BLACK,
        Some(&mut text),
    );
    eprintln!(
        "MEASURED atlas flood result: {:?}",
        flood.as_ref().map(|i| (i.width, i.height))
    );
    // Cảnh này có hàng trăm glyph cỡ 160dp: phải đầy atlas và báo lỗi rõ ràng.
    assert!(matches!(flood, Err(Error::Device(_))), "{flood:?}");

    // Sau lỗi, atlas được dựng lại: cảnh nhỏ vẽ bình thường và có pixel chữ.
    let mut small = DisplayList::new();
    small.push_text(TextPrimitive::new(
        Point::new(4.0, 4.0),
        "Đ",
        Color::WHITE,
        TextStyle::new(40.0),
    ));
    let img = r
        .render(
            &small,
            Size::new(60.0, 60.0),
            1.0,
            Color::BLACK,
            Some(&mut text),
        )
        .expect("render after atlas reset");
    let lit = img.rgba.chunks(4).filter(|p| p[0] > 0).count();
    assert!(
        lit > 50,
        "expected glyph pixels after atlas reset, got {lit}"
    );
}

#[test]
fn creating_and_dropping_renderers_repeatedly_works() {
    let _watchdog = common::watchdog!();
    for i in 0..10 {
        let Some(mut r) = renderer(i % 2 == 0) else {
            return;
        };
        let img = render_shapes(&mut r, 1.0);
        assert_near(img.pixel(30, 30), [255, 0, 0], "red rect centre");
    }
}

/// UI nền + một viewport (20,10, 100x40) nền xanh có hình đỏ bên trong, hình đỏ thứ hai tràn
/// ra ngoài viewport, và một hình UI vẽ SAU viewport đè lên một góc của nó.
fn viewport_scene() -> DisplayList {
    let mut content = DisplayList::new();
    content.push_rect(RectPrimitive::new(
        rect(10.0, 10.0, 20.0, 20.0),
        Color::rgb(1.0, 0.0, 0.0),
    ));
    // Tràn qua cạnh phải của viewport (local x 90..140, viewport rộng 100).
    content.push_rect(RectPrimitive::new(
        rect(90.0, 10.0, 50.0, 20.0),
        Color::rgb(1.0, 0.0, 0.0),
    ));
    let mut list = DisplayList::new();
    list.push_viewport(ViewportPrimitive::new(
        rect(20.0, 10.0, 100.0, 40.0),
        Color::rgb(0.0, 0.0, 1.0),
        content,
    ));
    // Vẽ sau → nằm trên viewport, che góc phải-dưới (UI x 100..140, y 30..60).
    list.push_rect(RectPrimitive::new(
        rect(100.0, 30.0, 40.0, 30.0),
        Color::rgb(0.0, 1.0, 0.0),
    ));
    list
}

#[test]
fn viewport_content_is_placed_clipped_and_layered() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer(false) else { return };
    let img = render_list(&mut r, &viewport_scene(), 1.0);
    assert_near(
        img.pixel(5, 5),
        BACKGROUND_RGB,
        "UI background outside viewport",
    );
    assert_near(
        img.pixel(25, 15),
        [0, 0, 255],
        "viewport background (local 5,5)",
    );
    assert_near(img.pixel(35, 25), [255, 0, 0], "content rect (local 15,15)");
    assert_near(img.pixel(19, 25), BACKGROUND_RGB, "just left of viewport");
    assert_near(
        img.pixel(120, 20),
        BACKGROUND_RGB,
        "content overflow is clipped at viewport right edge",
    );
    assert_near(
        img.pixel(115, 20),
        [255, 0, 0],
        "overflowing content inside viewport",
    );
    assert_near(
        img.pixel(110, 40),
        [0, 255, 0],
        "UI rect drawn after viewport covers it",
    );
    assert_near(
        img.pixel(30, 45),
        [0, 0, 255],
        "viewport background near bottom",
    );
}

#[test]
fn viewport_scales_with_dpi() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer(false) else { return };
    let img = render_list(&mut r, &viewport_scene(), 2.0);
    assert_eq!((img.width, img.height), (320, 120));
    assert_near(
        img.pixel(70, 50),
        [255, 0, 0],
        "content rect centre at 2x (local 15,15 dp)",
    );
    assert_near(img.pixel(50, 30), [0, 0, 255], "viewport background at 2x");
    assert_near(
        img.pixel(241, 40),
        BACKGROUND_RGB,
        "clipped overflow at 2x (right of viewport)",
    );
}

#[test]
fn viewport_golden_1x() {
    let _watchdog = common::watchdog!();
    check_golden("viewport_1x.png", 1.0, viewport_scene);
}

#[test]
fn nested_viewport_is_ignored_and_repeated_frames_reuse_textures() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer(false) else { return };
    let mut inner = DisplayList::new();
    inner.push_viewport(ViewportPrimitive::new(
        rect(0.0, 0.0, 20.0, 20.0),
        Color::rgb(1.0, 1.0, 0.0),
        DisplayList::new(),
    ));
    let mut list = DisplayList::new();
    list.push_viewport(ViewportPrimitive::new(
        rect(10.0, 10.0, 60.0, 40.0),
        Color::rgb(0.0, 0.0, 1.0),
        inner,
    ));
    let first = render_list(&mut r, &list, 1.0);
    assert_near(
        first.pixel(15, 15),
        [0, 0, 255],
        "nested viewport ignored (no yellow)",
    );
    // ADR 0017 QĐ-10: mỗi lần bỏ viewport lồng được đếm (không bỏ im lặng).
    assert_eq!(r.resource_stats().diagnostics.viewports_skipped, 1);
    for _ in 0..20 {
        let again = render_list(&mut r, &list, 1.0);
        assert_eq!(again.max_channel_diff(&first), Some(0));
    }
    assert_eq!(r.resource_stats().diagnostics.viewports_skipped, 21);
    assert_eq!(r.resource_stats().diagnostics.over_budget, 0);
}

#[test]
fn viewport_can_contain_text() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer(false) else { return };
    let Ok(mut text) = TextSystem::new() else {
        skip("no system fonts");
        return;
    };
    let mut content = DisplayList::new();
    content.push_text(TextPrimitive::new(
        Point::new(4.0, 4.0),
        "Đặng",
        Color::WHITE,
        TextStyle::new(24.0),
    ));
    let mut list = DisplayList::new();
    list.push_viewport(ViewportPrimitive::new(
        rect(20.0, 10.0, 120.0, 40.0),
        Color::BLACK,
        content,
    ));
    let img = r
        .render(&list, SIZE, 1.0, Color::rgb(0.0, 0.0, 1.0), Some(&mut text))
        .expect("render");
    let lit = img.rgba.chunks(4).filter(|p| p[0] > 0).count();
    assert!(
        lit > 50,
        "expected text pixels inside the viewport, got {lit}"
    );
    assert_near(
        img.pixel(5, 5),
        [0, 0, 255],
        "outside the viewport keeps the UI background",
    );
}

/// ADR 0008 điều kiện 3: render offscreen ở 100/125/150/200%. 100%, 125% và 200% có ở các test
/// trên; đây là 150% (1.5x), kích thước nguyên nên mọi cạnh rơi đúng pixel.
#[test]
fn shapes_at_150_percent() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer(false) else { return };
    let img = render_shapes(&mut r, 1.5);
    assert_eq!((img.width, img.height), (240, 90));
    assert_near(img.pixel(0, 0), BACKGROUND_RGB, "background");
    assert_near(
        img.pixel(45, 45),
        [255, 0, 0],
        "red rect centre (10..50dp = 15..75px)",
    );
    assert_near(img.pixel(14, 45), BACKGROUND_RGB, "just left of red rect");
    assert_near(img.pixel(74, 45), [255, 0, 0], "last red column");
    assert_near(img.pixel(76, 45), BACKGROUND_RGB, "just right of red rect");
    assert_near(img.pixel(120, 45), [0, 255, 0], "circle centre");
    assert_near(img.pixel(91, 16), BACKGROUND_RGB, "outside circle corner");
    assert_near(img.pixel(166, 45), [0, 0, 255], "left border (4dp = 6px)");
    assert_near(img.pixel(175, 45), [255, 255, 255], "fill inside border");
}

#[test]
fn viewport_at_150_percent() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer(false) else { return };
    let img = render_list(&mut r, &viewport_scene(), 1.5);
    assert_eq!((img.width, img.height), (240, 90));
    assert_near(
        img.pixel(60, 45),
        [255, 0, 0],
        "content rect centre at 1.5x",
    );
    assert_near(
        img.pixel(40, 25),
        [0, 0, 255],
        "viewport background at 1.5x",
    );
    assert_near(
        img.pixel(29, 45),
        BACKGROUND_RGB,
        "just left of viewport at 1.5x",
    );
}

#[test]
fn shapes_match_golden_at_1_5x() {
    let _watchdog = common::watchdog!();
    check_golden("shapes_1_5x.png", 1.5, shapes_scene);
}

const TEXT_SCENE_SIZE: Size = Size::new(200.0, 90.0);

const TEXT_NFC: &str = "Tiếng Việt: Ặ ữ Đ đ. Đặng Thị Ánh Tuyết ở Hà Nội";
/// Cùng chuỗi `TEXT_NFC` ở dạng NFD (dấu là ký tự kết hợp rời; Đ/đ không phân rã).
const TEXT_NFD: &str = "Tie\u{0302}\u{0301}ng Vie\u{0323}\u{0302}t: A\u{0323}\u{0306} u\u{031B}\u{0303} \u{0110} \u{0111}. \u{0110}a\u{0323}\u{0306}ng Thi\u{0323} A\u{0301}nh Tuye\u{0302}\u{0301}t o\u{031B}\u{0309} Ha\u{0300} No\u{0323}\u{0302}i";

fn scene_with_text(content: &'static str) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_text(TextPrimitive::new(
        Point::new(10.0, 10.0),
        content,
        Color::WHITE,
        TextStyle::new(18.0).with_max_width(180.0),
    ));
    list
}

/// Chữ tiếng Việt xuống dòng (Ặ ữ Đ đ), cỡ 18dp, rộng tối đa 180dp.
fn text_scene() -> DisplayList {
    scene_with_text(TEXT_NFC)
}

fn text_scene_nfd() -> DisplayList {
    scene_with_text(TEXT_NFD)
}

fn check_text_golden(name: &str, scale: f32) {
    let mut text = test_text_system();
    check_golden_with(
        name,
        scale,
        TEXT_SCENE_SIZE,
        GOLDEN_TOLERANCE,
        Some(&mut text),
        text_scene,
    );
}

#[test]
fn text_matches_golden_at_1x() {
    let _watchdog = common::watchdog!();
    check_text_golden("text_1x.png", 1.0);
}

#[test]
fn text_matches_golden_at_1_5x() {
    let _watchdog = common::watchdog!();
    check_text_golden("text_1_5x.png", 1.5);
}

#[test]
fn text_matches_golden_at_2x() {
    let _watchdog = common::watchdog!();
    check_text_golden("text_2x.png", 2.0);
}

/// Cùng chuỗi ở dạng NFD phải ra đúng ảnh golden của dạng NFC (đo: lệch 0/255 giữa hai dạng trên
/// WARP ở 1x và 2x). Không có golden riêng cho NFD.
fn check_nfd_matches_nfc_golden(name: &str, scale: f32) {
    let mut text = test_text_system();
    check_golden_with(
        name,
        scale,
        TEXT_SCENE_SIZE,
        GOLDEN_TOLERANCE,
        Some(&mut text),
        text_scene_nfd,
    );
}

#[test]
fn nfd_text_matches_nfc_golden_at_1x() {
    let _watchdog = common::watchdog!();
    check_nfd_matches_nfc_golden("text_1x.png", 1.0);
}

#[test]
fn nfd_text_matches_nfc_golden_at_1_5x() {
    let _watchdog = common::watchdog!();
    check_nfd_matches_nfc_golden("text_1_5x.png", 1.5);
}

#[test]
fn nfd_text_matches_nfc_golden_at_2x() {
    let _watchdog = common::watchdog!();
    check_nfd_matches_nfc_golden("text_2x.png", 2.0);
}

// --- Profiler (ADR 0017 R0-PROFILE): bộ đếm tất định, id lần thử, mẫu GPU ghép theo lần thử. ---

/// Bộ vẽ phần mềm (ổn định giữa các máy) ở mức đo `level`.
fn profiled_renderer(level: ProfileLevel) -> Option<OffscreenRenderer> {
    let config = OffscreenConfig::new()
        .with_prefer_software(true)
        .with_profile_level(level);
    match OffscreenRenderer::new(config) {
        Ok(renderer) => Some(renderer),
        Err(Error::NoAdapter(reason)) => {
            skip(&format!("no GPU adapter ({reason})"));
            None
        }
        Err(other) => panic!("unexpected error: {other}"),
    }
}

/// Hình, một dòng chữ và một viewport chứa hai hình: 5 primitive, 2 pass.
fn profile_scene() -> DisplayList {
    let mut list = viewport_scene();
    list.push_text(TextPrimitive::new(
        Point::new(4.0, 40.0),
        "Xin chào",
        Color::WHITE,
        TextStyle::new(14.0),
    ));
    list
}

/// Phần tất định của `FrameStats` (bỏ thời gian).
fn counters(s: &FrameStats) -> [u64; 11] {
    [
        s.frame_attempt_id,
        s.presented_frame_id.unwrap_or(0),
        s.primitives,
        s.batches,
        u64::from(s.passes),
        s.instance_bytes,
        s.bytes_uploaded,
        s.buffers_created,
        s.shapes,
        s.layout_cache_hits,
        u64::from(s.outcome == FrameAttemptOutcome::Presented),
    ]
}

/// R0-PROFILE (1): hai lần chạy cùng cảnh trên adapter phần mềm cho bộ đếm bằng nhau.
#[test]
fn frame_counters_are_equal_across_two_runs_of_the_same_scene() {
    let _watchdog = common::watchdog!();
    let mut runs = Vec::new();
    for _ in 0..2 {
        let Some(mut r) = profiled_renderer(ProfileLevel::Counters) else {
            return;
        };
        let mut text = test_text_system();
        assert_eq!(r.last_frame_stats(), FrameStats::default());
        let mut frames = Vec::new();
        for _ in 0..3 {
            r.render(&profile_scene(), SIZE, 1.0, BACKGROUND, Some(&mut text))
                .expect("render");
            frames.push(counters(&r.last_frame_stats()));
        }
        runs.push(frames);
    }
    assert_eq!(runs[0], runs[1], "bộ đếm phải tất định");
    let [first, second, third] = [&runs[0][0], &runs[0][1], &runs[0][2]];
    assert_eq!(first[0..2], [1, 1], "id lần thử và id present từ 1");
    assert_eq!(third[0..2], [3, 3]);
    assert_eq!(
        first[2], 5,
        "5 primitive: viewport + 2 hình trong nó + hình + chữ"
    );
    assert_eq!(first[4], 2, "pass chính + pass viewport");
    assert!(first[6] > first[5], "khung đầu tải glyph lên atlas");
    assert_eq!(
        second[6], second[5],
        "khung sau glyph đã có: chỉ tải instance"
    );
    assert!(first[8] > 0 && second[8] == 0, "khung sau không shape lại");
    assert!(second[9] > 0, "khung sau lấy bố cục từ bộ nhớ đệm");
    let stats = profiled_renderer(ProfileLevel::Counters).map(|mut r| {
        let mut text = test_text_system();
        r.render(&profile_scene(), SIZE, 1.0, BACKGROUND, Some(&mut text))
            .expect("render");
        r.last_frame_stats()
    });
    if let Some(stats) = stats {
        assert_eq!(stats.level, ProfileLevel::Counters);
        assert_eq!(stats.frame_ns, None, "Counters không đo thời gian");
        assert_eq!(stats.gpu, None);
    }
}

/// QĐ-14.1 offscreen: mỗi `render` là một lần thử, kể cả khi lỗi; chỉ `Ok` mới có id present.
#[test]
fn failed_render_is_an_attempt_without_a_present_id() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = profiled_renderer(ProfileLevel::Off) else {
        return;
    };
    render_list(&mut r, &shapes_scene(), 1.0);
    let ok = r.last_frame_stats();
    assert_eq!((ok.frame_attempt_id, ok.presented_frame_id), (1, Some(1)));
    assert_eq!(ok.outcome, FrameAttemptOutcome::Presented);
    assert_eq!(
        (ok.level, ok.primitives, ok.frame_ns),
        (ProfileLevel::Off, 0, None)
    );
    let mut with_text = DisplayList::new();
    with_text.push_text(TextPrimitive::new(
        Point::new(0.0, 0.0),
        "chữ",
        Color::WHITE,
        TextStyle::new(12.0),
    ));
    assert!(r.render(&with_text, SIZE, 1.0, BACKGROUND, None).is_err());
    let failed = r.last_frame_stats();
    assert_eq!(
        (failed.frame_attempt_id, failed.presented_frame_id),
        (2, None)
    );
    assert_eq!(failed.outcome, FrameAttemptOutcome::Failed);
    render_list(&mut r, &shapes_scene(), 1.0);
    let again = r.last_frame_stats();
    assert_eq!(
        (again.frame_attempt_id, again.presented_frame_id),
        (3, Some(2))
    );
}

/// R0-PROFILE (6): ở `GpuTimings`, `GpuSample::attempt_id` là lần thử đã submit (offscreen: chính lần
/// `render` đó, vì nó chờ GPU lúc đọc ảnh về). Thời gian CPU các pha có ở mức này.
#[test]
fn gpu_sample_matches_the_attempt_that_submitted_it() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = profiled_renderer(ProfileLevel::GpuTimings) else {
        return;
    };
    // `set_gpu_timing` báo adapter có `TIMESTAMP_QUERY` không; tắt lại ngay để vòng profiler được dùng.
    let supported = r.set_gpu_timing(false);
    let mut text = test_text_system();
    for attempt in 1..=4 {
        r.render(&profile_scene(), SIZE, 1.0, BACKGROUND, Some(&mut text))
            .expect("render");
        let stats = r.last_frame_stats();
        assert_eq!(stats.frame_attempt_id, attempt);
        assert!(stats.frame_ns.is_some() && stats.encode_ns.is_some());
        assert!(stats.upload_ns.is_some());
        assert_eq!(
            (stats.acquire_ns, stats.present_ns),
            (None, None),
            "không có ở offscreen"
        );
        assert_eq!(stats.present_interval_ns.is_some(), attempt > 1);
        if !supported {
            assert_eq!(stats.gpu, None);
            continue;
        }
        let sample = stats.gpu.expect("mẫu GPU của chính lần render");
        assert_eq!(sample.attempt_id, attempt);
        assert_eq!(stats.gpu_samples_dropped, 0);
        assert_eq!(stats.gpu_passes_untimed, 0);
    }
    if !supported {
        common::skip_capability("adapter has no TIMESTAMP_QUERY: GpuSample not checked");
    }
}

/// `FrameStats::buffers_created` cùng nghĩa với `ResourceStats::buffers_created` (buffer INSTANCE): bằng
/// hiệu của nó trong lần `render`, nên không tính buffer đọc ảnh về của offscreen và buffer của profiler
/// (vòng timestamp ở `GpuTimings`).
#[test]
fn frame_buffers_created_counts_instance_buffers_only() {
    let _watchdog = common::watchdog!();
    for level in [ProfileLevel::Counters, ProfileLevel::GpuTimings] {
        let Some(mut r) = profiled_renderer(level) else {
            return;
        };
        let mut text = test_text_system();
        for _ in 0..3 {
            let before = r.resource_stats().buffers_created;
            r.render(&profile_scene(), SIZE, 1.0, BACKGROUND, Some(&mut text))
                .expect("render");
            let created = r.resource_stats().buffers_created - before;
            let stats = r.last_frame_stats();
            assert!(
                created > 0,
                "{level:?}: cảnh có hình phải tạo buffer instance"
            );
            assert_eq!(stats.buffers_created, created, "{level:?}");
        }
    }
}
