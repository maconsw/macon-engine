//! E4.0: ghim kế toán tài nguyên hiện tại trước khi tái cấu trúc (E4.1 chỉ chuyển code, các số này phải
//! giữ nguyên). Kịch bản cố định trên adapter phần mềm; mọi số là bộ đếm xác định, không phải thời gian.
//!
//! Chữ dùng font NHÚNG [`MONO`], không dùng font hệ thống: số mục cache glyph phụ thuộc font (khoá cache
//! của cosmic-text gồm font, glyph và ô dưới-pixel của vị trí). Trước đây cảnh dùng `TextSystem::new()`:
//! test đòi 10 mục (xanh trên CI) nhưng ra 9 trên máy chỉ có DejaVu Sans (issue #113, xem
//! `changes/ISSUE-113.md`).

mod common;

use macon_engine::display_list::{DisplayList, RectPrimitive, TextPrimitive, ViewportPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
#[cfg(not(target_arch = "wasm32"))]
use macon_engine::graphics::image::DecodedImage;
#[cfg(not(target_arch = "wasm32"))]
use macon_engine::offscreen::OffscreenRenderer;
use macon_engine::text::{TextStyle, TextSystem};
use macon_engine::{Diagnostics, ResourceBudget, ResourceStats};

const HUGE: u64 = 1 << 40;
const TARGET: Size = Size::new(200.0, 100.0);

/// Font tổng hợp `tests/fonts/synth_mono_font.py`: Basic Latin U+0020..U+007E, 1000 đơn vị/em, MỌI advance
/// 600 đơn vị, không có bảng `GPOS`/`GSUB`/`kern` (không kerning, không ghép glyph).
const MONO: &[u8] = include_bytes!("fonts/MaconTestMono.ttf");
/// Dòng chữ của cảnh: 10 ký tự ASCII, đều có trong [`MONO`].
const TEXT: &str = "state test";
/// Cỡ chữ (px, scale 1): advance = 600 / 1000 × 10 = 6 px, SỐ NGUYÊN.
const TEXT_PX: f32 = 10.0;

/// Số mục cache glyph của [`TEXT`], đếm tay. Khoá cache (cosmic-text `CacheKey`) là (font, glyph, cỡ,
/// ô dưới-pixel x, ô dưới-pixel y, ...). Mỗi ký tự là một glyph (không ghép, không tách); glyph thứ `i`
/// ở x = 6·i px, số nguyên, và không có lệch `GPOS`, nên mọi glyph nằm ở ô dưới-pixel `Zero` theo cả x lẫn
/// y; cùng font, cùng cỡ: khoá chỉ còn khác nhau theo glyph. 10 ký tự `s t a t e ␠ t e s t` chỉ có 5 ký
/// tự khác nhau: `s` (chỉ số 0, 8, đếm từ 0), `t` (1, 3, 6, 9), `a` (2), `e` (4, 7), khoảng trắng (5).
/// Các lần lặp cùng khoá nên dùng chung một mục; khoảng trắng không có ảnh nhưng vẫn được nhớ (mục `None`),
/// nên được đếm. Vậy 5 mục cho 10 glyph. Với font tỉ lệ (advance không nguyên, có kerning), các chữ lặp rơi
/// vào ô dưới-pixel khác nhau nên số mục khác 5 (đo trên home1 ở `changes/ISSUE-113.md`).
const GLYPH_CACHE_ENTRIES: usize = 5;
/// Số glyph (instance) của [`TEXT`]: một glyph mỗi ký tự.
const GLYPHS: u64 = 10;

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

/// Hệ thống chữ chỉ có font [`MONO`]. Font nhúng: lỗi nạp là lỗi thật, không skip.
fn text_system() -> TextSystem {
    let mut text = TextSystem::with_font_data(MONO.to_vec()).expect("embedded font MaconTestMono");
    // Điều kiện của phép đếm tay ở `GLYPH_CACHE_ENTRIES`: mọi advance đúng 6 px (đổi font, cỡ hay dòng chữ
    // thì phép đếm phải làm lại). Sai số 0,001 px: xa ngưỡng 0,125 px của ô dưới-pixel.
    let width = text.measure(TEXT, &TextStyle::new(TEXT_PX)).width;
    let want = 6.0 * TEXT.chars().count() as f32;
    assert!(
        (width - want).abs() < 1e-3,
        "dòng chữ rộng {width} px, phép đếm tay cần {want} px (advance 6 px ở {TEXT_PX} px)"
    );
    text
}

/// Cảnh cố định: 3 hình, 1 dòng chữ, 1 viewport (có hình bên trong) và 1 viewport lồng.
fn scene() -> DisplayList {
    scene_with_text(true)
}

/// Như [`scene`]; `text = false` bỏ dòng chữ (vẽ không cần `TextSystem`).
fn scene_with_text(text: bool) -> DisplayList {
    let mut inner = DisplayList::new();
    inner.push_rect(RectPrimitive::new(rect(1.0, 1.0, 10.0, 10.0), Color::WHITE));
    let mut content = DisplayList::new();
    content.push_rect(RectPrimitive::new(rect(2.0, 2.0, 20.0, 20.0), Color::BLACK));
    content.push_viewport(ViewportPrimitive::new(
        rect(5.0, 5.0, 12.0, 12.0),
        Color::BLACK,
        inner,
    ));
    let mut list = DisplayList::new();
    for i in 0..3 {
        list.push_rect(RectPrimitive::new(
            rect(i as f32 * 20.0, 0.0, 15.0, 15.0),
            Color::rgb(0.2, 0.5, 0.8),
        ));
    }
    if text {
        list.push_text(TextPrimitive::new(
            Point::new(4.0, 40.0),
            TEXT,
            Color::WHITE,
            TextStyle::new(TEXT_PX),
        ));
    }
    list.push_viewport(ViewportPrimitive::new(
        rect(100.0, 10.0, 40.0, 40.0),
        Color::rgb(0.1, 0.1, 0.1),
        content,
    ));
    list
}

fn stats_after(frames: usize, budget: Option<ResourceBudget>) -> Option<(ResourceStats, usize)> {
    let mut renderer = common::renderer(true)?;
    let mut text = text_system();
    if let Some(budget) = budget {
        renderer.set_budget(budget);
    }
    let list = scene();
    let mut errors = 0;
    for _ in 0..frames {
        if renderer
            .render(&list, TARGET, 1.0, Color::BLACK, Some(&mut text))
            .is_err()
        {
            errors += 1;
        }
    }
    Some((renderer.resource_stats(), errors))
}

/// Số đếm sau 1 và 3 khung của cảnh cố định, ngân sách mặc định. Texture viewport 40x40 + atlas 2048² R8
/// = 4_194_304 + 6_400 byte giữ; mỗi khung tạo 4 buffer instance; viewport lồng chỉ vẽ một tầng nên
/// pool chỉ có 1 texture; ngoài viewport lồng (đếm ở `nested_viewport_is_counted_once_per_frame`)
/// không có gì bị bỏ. Cache glyph: [`GLYPH_CACHE_ENTRIES`] mục (đếm tay ở đó); khung 2 và 3 dùng lại
/// đúng các khoá đó nên số mục không đổi.
#[test]
fn fixed_scene_stats_are_pinned() {
    let _wd = common::watchdog!();
    let Some((one, errors)) = stats_after(1, None) else {
        return;
    };
    assert_eq!(errors, 0);
    let check = |stats: ResourceStats, buffers_created: u64| {
        assert_eq!(stats.glyph_cache_entries, GLYPH_CACHE_ENTRIES);
        assert_eq!(stats.viewport_textures, 1);
        assert_eq!(stats.viewport_textures_created, 1);
        assert_eq!(stats.buffers_created, buffers_created);
        let d = stats.diagnostics;
        let mut only_nested = Diagnostics::default();
        only_nested.viewports_skipped = d.viewports_skipped;
        assert_eq!(d, only_nested);
        assert_eq!(stats.gpu_bytes_held, 4_194_304 + 6_400);
        assert_eq!(texture_fields(&stats), (0, 0, 0), "no application texture");
    };
    check(one, 4);
    let (three, errors) = stats_after(3, None).expect("renderer");
    assert_eq!(errors, 0);
    check(three, 12);
}

/// (`textures`, `texture_bytes`, `pending_release_bytes`)
fn texture_fields(stats: &ResourceStats) -> (u64, u64, u64) {
    (
        stats.textures,
        stats.texture_bytes,
        stats.pending_release_bytes,
    )
}

/// ADR 0013 QĐ-11 (T59 của `changes/WP-T4.md`): ba trường theo vòng đời texture qua API công khai. Byte = rộng × cao × 4;
/// `gpu_bytes_held` luôn gồm cả hai số byte; lời gọi bị từ chối không đổi gì.
// Bản `*_blocking` chỉ có trên native.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn texture_fields_follow_the_life_cycle() {
    let _wd = common::watchdog!();
    let Some(mut r) = common::renderer(true) else {
        return;
    };
    let image = |width: u32, height: u32| {
        let rgba = [1, 2, 3, 255].repeat((width * height) as usize);
        DecodedImage::from_rgba8(width, height, rgba).expect("image")
    };
    let base = r.resource_stats().gpu_bytes_held;
    let check = |r: &OffscreenRenderer, want: (u64, u64, u64), context: &str| {
        let stats = r.resource_stats();
        assert_eq!(texture_fields(&stats), want, "{context}");
        assert_eq!(stats.gpu_bytes_held, base + want.1 + want.2, "{context}");
    };
    check(&r, (0, 0, 0), "new renderer");
    let small = r.create_texture(&image(3, 2)).expect("created");
    check(&r, (1, 24, 0), "pending");
    let large = r.create_texture_blocking(&image(4, 4)).expect("created");
    check(&r, (2, 88, 0), "blocking");
    r.update_texture(small, (0, 0), &image(1, 1))
        .expect("updated");
    r.update_texture_blocking(large, (0, 0), &image(4, 1))
        .expect("updated");
    check(&r, (2, 88, 0), "updates keep the size");
    r.destroy_texture(small).expect("live");
    check(&r, (1, 64, 24), "destroyed while pending");
    r.destroy_texture(small).expect_err("dead handle");
    r.update_texture(small, (0, 0), &image(1, 1))
        .expect_err("dead handle");
    check(&r, (1, 64, 24), "refused calls");
    let frame = |r: &mut OffscreenRenderer| {
        r.render(
            &DisplayList::new(),
            Size::new(4.0, 4.0),
            1.0,
            Color::BLACK,
            None,
        )
        .expect("render");
    };
    frame(&mut r);
    check(&r, (1, 64, 0), "released by the frame");
    r.destroy_texture(large).expect("live");
    check(&r, (0, 0, 64), "destroyed while ready");
    frame(&mut r);
    check(&r, (0, 0, 0), "everything returned");
}

/// ADR 0017 QĐ-10: viewport lồng bị bỏ nhưng mỗi khung đếm đúng một lần ở `viewports_skipped`; ngoài ra
/// không gì bị bỏ. Cảnh không có chữ nên test không cần `TextSystem`.
#[test]
fn nested_viewport_is_counted_once_per_frame() {
    let _wd = common::watchdog!();
    let Some(mut renderer) = common::renderer(true) else {
        return;
    };
    let list = scene_with_text(false);
    for frames in 1..=3 {
        renderer
            .render(&list, TARGET, 1.0, Color::BLACK, None)
            .expect("render");
        let mut expected = Diagnostics::default();
        expected.viewports_skipped = frames;
        assert_eq!(
            renderer.resource_stats().diagnostics,
            expected,
            "khung {frames}: một viewport lồng mỗi khung"
        );
    }
}

/// Ngân sách GPU: đích 200x100 (80000 B) + đọc về (hàng đệm 1024 B x 100) + atlas 4 MiB + chỗ cho đúng
/// 2 instance (64 B mỗi cái): các hình/glyph/viewport còn lại bị bỏ và đếm; `render` trả `Error::Budget`.
/// Hai instance là 2 hình đầu; bị bỏ: hình thứ 3, [`GLYPHS`] glyph của dòng chữ và viewport ngoài (viewport
/// lồng bên trong nó không được duyệt tới) = 1 + 10 + 1 = 12.
#[test]
fn over_budget_scene_drops_are_counted_and_reported() {
    let _wd = common::watchdog!();
    let budget = ResourceBudget::new(80_000 + 102_400 + 4_194_304 + 2 * 64, HUGE);
    let Some(mut renderer) = common::renderer(true) else {
        return;
    };
    let mut text = text_system();
    renderer.set_budget(budget);
    let result = renderer.render(&scene(), TARGET, 1.0, Color::BLACK, Some(&mut text));
    let stats = renderer.resource_stats();
    assert_eq!(
        result.err(),
        Some(macon_engine::Error::Budget(
            "12 primitives/glyphs/viewports dropped: scene exceeds the resource budget".into()
        ))
    );
    assert_eq!(stats.glyph_cache_entries, 0);
    assert_eq!(stats.viewport_textures, 0);
    assert_eq!(stats.viewport_textures_created, 0);
    assert_eq!(stats.buffers_created, 1);
    assert_eq!(stats.diagnostics.glyphs_dropped, GLYPHS);
    assert_eq!(stats.diagnostics.texts_skipped, 0);
    assert_eq!(stats.diagnostics.glyphs_unsupported, 0);
    assert_eq!(stats.diagnostics.viewports_skipped, 1);
    assert_eq!(stats.diagnostics.rects_dropped, 1);
    assert_eq!(stats.diagnostics.over_budget, 12);
    assert_eq!(stats.gpu_bytes_held, 4_194_304);
}
