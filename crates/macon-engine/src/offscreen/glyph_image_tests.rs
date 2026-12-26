//! Atlas màu đầy ở mọi khung: ảnh glyph COLR v1 được giữ ở CPU, không vẽ lại mỗi khung (issue #396, ADR 0022).

use super::*;
use crate::display_list::TextPrimitive;
use crate::geometry::Point;
use crate::memory::{MemoryLedger, MemoryPressure};
use crate::text::TextStyle;

const COLR_V1: &[u8] = include_bytes!("../../tests/fonts/MaconTestColrV1Paint.ttf");
const SBIX: &[u8] = include_bytes!("../../tests/fonts/MaconTestSbix.ttf");
const MONO: &[u8] = include_bytes!("../../tests/fonts/MaconTestMono.ttf");
const EMOJI: &str = "\u{E000}";
/// Paint không có biên trong font [`COLR_V1`]: bị từ chối ở mọi cỡ.
const UNSUPPORTED: &str = "\u{E008}";
/// Tên của cache trong sổ bộ nhớ.
const NAME: &str = "macon.glyph_image";

fn renderer() -> Option<OffscreenRenderer> {
    match OffscreenRenderer::new(OffscreenConfig::new().with_prefer_software(true)) {
        Ok(renderer) => Some(renderer),
        Err(e @ Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
            eprintln!("SKIPPED: {e}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

/// Vẽ `count` emoji khác nhau. Trả số lần gọi `colr::render`, số lần rasterize
/// (mọi loại glyph) và số glyph bị bỏ của lượt này.
fn draw(r: &mut OffscreenRenderer, system: &mut TextSystem, count: u16) -> (u64, u64, u64) {
    draw_text(r, system, EMOJI, count)
}

/// Vẽ `text` ở `count` cỡ từ 200 px, mỗi cỡ là một khoá glyph (bước nhỏ để vài nghìn cỡ vẫn dưới mức kẹp 256); trả như
/// [`draw`].
fn draw_text(
    r: &mut OffscreenRenderer,
    system: &mut TextSystem,
    text: &str,
    count: u16,
) -> (u64, u64, u64) {
    let mut list = DisplayList::new();
    for i in 0..count {
        list.push_text(TextPrimitive::new(
            Point::new(4.0, 4.0),
            text,
            Color::BLACK,
            TextStyle::new(200.0 + f32::from(i) / 64.0),
        ));
    }
    let before = (system.colr_rendered, system.rasterized);
    let dropped = r.resource_stats().diagnostics.glyphs_dropped;
    let result = r.render(
        &list,
        Size::new(256.0, 256.0),
        1.0,
        Color::rgb(1.0, 1.0, 1.0),
        Some(system),
    );
    // Atlas còn đầy sau lần vẽ lại thì offscreen báo lỗi này; các bộ đếm vẫn đúng.
    match &result {
        Ok(_) => {}
        Err(Error::Device(message)) if message.contains("glyph atlas too small") => {}
        Err(e) => panic!("{e}"),
    }
    (
        system.colr_rendered - before.0,
        system.rasterized - before.1,
        r.resource_stats().diagnostics.glyphs_dropped - dropped,
    )
}

/// `(byte, số mục)` của cache trong sổ; chưa đăng ký thì `(0, 0)`.
fn kept(ledger: &MemoryLedger) -> (u64, u64) {
    ledger
        .memory_stats()
        .cache(NAME, 0)
        .map_or((0, 0), |cache| (cache.held, cache.entries))
}

#[test]
fn a_full_colour_atlas_does_not_render_colr_v1_glyphs_every_frame() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let mut system = TextSystem::with_font_data(COLR_V1.to_vec()).unwrap();
    for frame in 1..=5 {
        let (rendered, _, dropped) = draw(&mut r, &mut system, 40);
        assert!(dropped > 0, "cảnh phải làm atlas màu đầy");
        assert!(
            frame < 3 || rendered == 0,
            "khung {frame}: vẽ {rendered} glyph"
        );
    }
}

/// Glyph bị từ chối không có ảnh để giữ, nhưng việc từ chối phải được nhớ qua lần xoá atlas.
#[test]
fn a_full_colour_atlas_does_not_read_unsupported_glyphs_every_frame() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let mut system = TextSystem::with_font_data(COLR_V1.to_vec()).unwrap();
    let text = format!("{EMOJI}{UNSUPPORTED}");
    for frame in 1..=5 {
        let before = r.resource_stats().diagnostics.glyphs_unsupported;
        let (rendered, _, dropped) = draw_text(&mut r, &mut system, &text, 40);
        assert!(dropped > 0, "cảnh phải làm atlas màu đầy");
        assert!(
            frame < 3 || rendered == 0,
            "khung {frame}: đọc {rendered} glyph"
        );
        let counted = r.resource_stats().diagnostics.glyphs_unsupported - before;
        assert!(
            counted >= 40,
            "khung {frame}: vẫn đếm mỗi lần gặp: {counted}"
        );
    }
}

/// Cùng khoá ở bộ font khác là glyph khác: điều đã nhớ về font này không được dùng cho font kia.
#[test]
fn an_unsupported_glyph_of_one_font_is_drawn_from_another() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let mut paint = TextSystem::with_font_data(COLR_V1.to_vec()).unwrap();
    let mut mono = TextSystem::with_font_data(MONO.to_vec()).unwrap();
    let style = TextStyle::new(200.0);
    let glyph = paint.layout(UNSUPPORTED, &style, 1.0)[0].key.glyph_id;
    let same = ('!'..='~').map(String::from).find(|c| {
        let key = mono.layout(c, &style, 1.0)[0].key;
        key.glyph_id == glyph
    });
    let same = same.expect("một ký tự cùng số glyph");
    assert_eq!(
        paint.layout(UNSUPPORTED, &style, 1.0)[0].key,
        mono.layout(&same, &style, 1.0)[0].key
    );
    let mut unsupported = |system: &mut TextSystem, text: &str| {
        let before = r.resource_stats().diagnostics.glyphs_unsupported;
        draw_text(&mut r, system, text, 1);
        r.resource_stats().diagnostics.glyphs_unsupported - before
    };
    assert_eq!(unsupported(&mut paint, UNSUPPORTED), 1);
    assert_eq!(unsupported(&mut mono, &same), 0);
}

/// Hai hệ chữ luân phiên trong lúc atlas màu đầy: lần xoá atlas không được làm quên glyph bị từ chối của hệ đang cất. Ảnh
/// emoji chỉ giữ cho một hệ, nên mỗi lần đổi hệ vẽ lại nhiều nhất 40 emoji; đọc lại glyph bị từ chối sẽ thành 80.
#[test]
fn a_full_colour_atlas_keeps_the_unsupported_glyphs_of_every_text_system() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let mut systems =
        [(); 2].map(|()| TextSystem::with_font_data(COLR_V1.to_vec()).expect("font thử"));
    let text = format!("{EMOJI}{UNSUPPORTED}");
    for round in 1..=4 {
        for (i, system) in systems.iter_mut().enumerate() {
            let before = r.resource_stats().diagnostics.glyphs_unsupported;
            let (rendered, _, dropped) = draw_text(&mut r, system, &text, 40);
            assert!(dropped > 0, "cảnh phải làm atlas màu đầy");
            assert!(
                round < 3 || rendered <= 40,
                "lượt {round}, hệ {i}: đọc {rendered} glyph"
            );
            let counted = r.resource_stats().diagnostics.glyphs_unsupported - before;
            assert!(counted >= 40, "lượt {round}, hệ {i}: đếm {counted}");
        }
    }
}

/// Trần 4096 khoá bị từ chối tính chung mọi hệ chữ: còn chỗ thì cả hai hệ đều được nhớ; đầy thì phần của hệ đang cất bị
/// quên, hệ đang vẽ vẫn được nhớ.
#[test]
fn the_unsupported_glyph_limit_is_shared_by_text_systems() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let [mut a, mut b] =
        [(); 2].map(|()| TextSystem::with_font_data(COLR_V1.to_vec()).expect("font thử"));
    let mut read = |system: &mut TextSystem, count: u16| {
        let before = r.resource_stats().diagnostics.glyphs_unsupported;
        let (rendered, _, _) = draw_text(&mut r, system, UNSUPPORTED, count);
        let counted = r.resource_stats().diagnostics.glyphs_unsupported - before;
        assert_eq!(counted, u64::from(count), "mỗi lần gặp đều được đếm");
        rendered
    };
    assert_eq!(read(&mut a, 2000), 2000);
    assert_eq!(read(&mut b, 2000), 2000);
    assert_eq!([read(&mut a, 2000), read(&mut b, 2000)], [0, 0], "còn chỗ");
    assert_eq!(read(&mut b, 2200), 200, "vượt trần: hệ đang vẽ giữ phần cũ");
    assert_eq!(read(&mut b, 2200), 0);
    assert_eq!(read(&mut a, 2000), 2000, "phần của hệ đang cất đã bị quên");
}

#[test]
fn kept_glyph_images_are_accounted_and_released() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let mut ledger = MemoryLedger::new();
    r.attach_memory(&ledger).unwrap();
    let mut system = TextSystem::with_font_data(COLR_V1.to_vec()).unwrap();
    draw(&mut r, &mut system, 4);
    assert_eq!(kept(&ledger), (0, 0), "atlas còn chỗ: không giữ ảnh nào");

    draw(&mut r, &mut system, 40);
    let (bytes, entries) = kept(&ledger);
    assert_eq!(entries, 40);
    // Khung 900 x 900 trên 1000 em, cỡ từ 200 px: mỗi ảnh ít nhất 180 x 180 pixel RGBA.
    assert!((40 * 180 * 180 * 4..=16 << 20).contains(&bytes), "{bytes}");

    draw(&mut r, &mut system, 4);
    assert_eq!(kept(&ledger), (0, 0), "cảnh lại vừa atlas: thả hết");

    draw(&mut r, &mut system, 40);
    assert_eq!(kept(&ledger).1, 40);
    ledger.set_memory_pressure(MemoryPressure::Hidden);
    r.fit_memory(Instant::now);
    assert_eq!(kept(&ledger), (0, 0), "ứng dụng bị ẩn: thả hết");
}

/// Emoji bitmap rẻ: đường của nó không đổi, và không tốn thêm bộ nhớ hay phép chép.
#[test]
fn bitmap_glyphs_are_not_kept() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let ledger = MemoryLedger::new();
    r.attach_memory(&ledger).unwrap();
    let mut system = TextSystem::with_font_data(SBIX.to_vec()).unwrap();
    for _ in 0..2 {
        let (rendered, rasterized, dropped) = draw(&mut r, &mut system, 40);
        assert!(dropped > 0, "cảnh phải làm atlas màu đầy");
        assert_eq!(rendered, 0);
        assert!(rasterized >= 40, "vẫn rasterize như trước: {rasterized}");
        assert_eq!(kept(&ledger), (0, 0));
    }
}

/// Glyph lớn hơn cạnh atlas (màu và mặt nạ) đứng cạnh glyph thường: chỉ nó bị bỏ. Atlas không bị coi là đầy, nên các khung sau
/// không rasterize, không tải lại gì và không vẽ lại toàn khung.
#[test]
fn a_glyph_larger_than_the_atlas_does_not_reset_it_every_frame() {
    let _watchdog = crate::gpu::test_watchdog();
    for (font, text, scale) in [(SBIX, EMOJI, 8.0), (MONO, "M", 16.0)] {
        let config = OffscreenConfig::new()
            .with_prefer_software(true)
            .with_profile_level(ProfileLevel::Counters);
        let mut r = match OffscreenRenderer::new(config) {
            Ok(r) => r,
            Err(e @ Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
                eprintln!("SKIPPED: {e}");
                return;
            }
            Err(e) => panic!("{e}"),
        };
        let mut system = TextSystem::with_font_data(font.to_vec()).unwrap();
        let mut list = DisplayList::new();
        for size in [256.0, 8.0] {
            list.push_text(TextPrimitive::new(
                Point::new(0.0, 0.0),
                text,
                Color::BLACK,
                TextStyle::new(size),
            ));
        }
        for frame in 1..=3_u64 {
            let before = system.rasterized;
            let image = r
                .render(
                    &list,
                    Size::new(16.0, 16.0),
                    scale,
                    Color::WHITE,
                    Some(&mut system),
                )
                .expect("chỉ glyph quá cỡ bị bỏ");
            assert!(
                image.rgba.as_chunks::<4>().0.iter().any(|p| *p != [255; 4]),
                "glyph thường vẫn được vẽ"
            );
            let d = r.resource_stats().diagnostics;
            assert_eq!((d.glyphs_unsupported, d.glyphs_dropped), (frame, 0));
            if frame > 1 {
                assert_eq!(system.rasterized, before, "khung {frame}: rasterize lại");
                let stats = r.last_frame_stats();
                assert!(!stats.full_redraw, "khung {frame}: vẽ lại toàn khung");
                assert_eq!(stats.bytes_uploaded, stats.instance_bytes);
            }
        }
    }
}
