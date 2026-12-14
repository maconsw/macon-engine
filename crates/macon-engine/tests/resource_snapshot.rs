//! E4.0: ghim kế toán tài nguyên hiện tại trước khi tái cấu trúc (E4.1 chỉ chuyển code, các số này phải
//! giữ nguyên). Kịch bản cố định trên adapter phần mềm; mọi số là bộ đếm xác định, không phải thời gian.

mod common;

use macon_engine::display_list::{DisplayList, RectPrimitive, TextPrimitive, ViewportPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::text::{TextStyle, TextSystem};
use macon_engine::{Diagnostics, ResourceBudget, ResourceStats};

const HUGE: u64 = 1 << 40;
const TARGET: Size = Size::new(200.0, 100.0);

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

/// Cảnh cố định: 3 hình, 1 dòng chữ, 1 viewport (có hình bên trong) và 1 viewport lồng.
fn scene() -> DisplayList {
    scene_with_text(true)
}

/// Như [`scene`]; `text = false` bỏ dòng chữ (vẽ không cần `TextSystem`, không phụ thuộc font).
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
            "Tiếng Việt",
            Color::WHITE,
            TextStyle::new(14.0),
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
    let mut text = TextSystem::new().expect("font");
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
/// không có gì bị bỏ.
#[test]
fn fixed_scene_stats_are_pinned() {
    let _wd = common::watchdog!();
    let Some((one, errors)) = stats_after(1, None) else {
        return;
    };
    assert_eq!(errors, 0);
    let check = |stats: ResourceStats, buffers_created: u64| {
        assert_eq!(stats.glyph_cache_entries, 10);
        assert_eq!(stats.viewport_textures, 1);
        assert_eq!(stats.viewport_textures_created, 1);
        assert_eq!(stats.buffers_created, buffers_created);
        let d = stats.diagnostics;
        let mut only_nested = Diagnostics::default();
        only_nested.viewports_skipped = d.viewports_skipped;
        assert_eq!(d, only_nested);
        assert_eq!(stats.gpu_bytes_held, 4_194_304 + 6_400);
    };
    check(one, 4);
    let (three, errors) = stats_after(3, None).expect("renderer");
    assert_eq!(errors, 0);
    check(three, 12);
}

/// ADR 0017 QĐ-10: viewport lồng bị bỏ nhưng mỗi khung đếm đúng một lần ở `viewports_skipped`; ngoài ra
/// không gì bị bỏ. Cảnh không có chữ nên test không phụ thuộc font hệ thống (khác
/// `fixed_scene_stats_are_pinned`, vốn ghim số glyph theo font của máy CI).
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
#[test]
fn over_budget_scene_drops_are_counted_and_reported() {
    let _wd = common::watchdog!();
    let budget = ResourceBudget::new(80_000 + 102_400 + 4_194_304 + 2 * 64, HUGE);
    let Some(mut renderer) = common::renderer(true) else {
        return;
    };
    let mut text = TextSystem::new().expect("font");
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
    assert_eq!(stats.diagnostics.glyphs_dropped, 10);
    assert_eq!(stats.diagnostics.texts_skipped, 0);
    assert_eq!(stats.diagnostics.glyphs_unsupported, 0);
    assert_eq!(stats.diagnostics.viewports_skipped, 1);
    assert_eq!(stats.diagnostics.rects_dropped, 1);
    assert_eq!(stats.diagnostics.over_budget, 12);
    assert_eq!(stats.gpu_bytes_held, 4_194_304);
}
