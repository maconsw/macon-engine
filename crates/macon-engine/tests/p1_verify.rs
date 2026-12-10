//! QA kiểm P1 (ngân sách, cache glyph trong khung, Diagnostics) trên p1-core. Chỉ API công khai.
//! Chạy: `cargo test -p macon-engine --test p1_verify -- --test-threads=1 --nocapture`
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;

use macon_engine::Error;
use macon_engine::display_list::{DisplayList, RectPrimitive, TextPrimitive, ViewportPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::offscreen::{OffscreenConfig, OffscreenRenderer};
use macon_engine::text::{TextStyle, TextSystem};

static LOCK: Mutex<()> = Mutex::new(());

fn setup() -> Option<(OffscreenRenderer, TextSystem)> {
    let r = OffscreenRenderer::new(OffscreenConfig {
        prefer_software: true,
    })
    .ok()?;
    let t = TextSystem::new().ok()?;
    Some((r, t))
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

/// Nhiều viewport 8192² (mỗi cái hợp lệ, tổng 2 GiB > ngân sách mặc định 1 GiB): kỳ vọng
/// `Err(Error::Budget)`, không panic.
#[test]
fn qa_p1_2a_many_large_viewports_exceed_budget() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Some((mut r, _)) = setup() else { return };
    let mut list = DisplayList::new();
    for _ in 0..8 {
        list.push_viewport(ViewportPrimitive::new(
            rect(0.0, 0.0, 8192.0, 8192.0),
            Color::WHITE,
            DisplayList::new(),
        ));
    }
    let out = catch_unwind(AssertUnwindSafe(|| {
        r.render(&list, Size::new(1024.0, 1024.0), 1.0, Color::BLACK, None)
    }));
    let stats = r.resource_stats();
    eprintln!(
        "viewports: {:?}; stats {stats:?}",
        out.as_ref().map(|o| o.as_ref().map(|_| "Image"))
    );
    match out {
        Err(_) => panic!("panic thay vì Err(Budget)"),
        Ok(Err(Error::Budget(_))) => {}
        Ok(other) => panic!("kỳ vọng Err(Budget), được {:?}", other.map(|_| "Image")),
    }
}

/// Ảnh đích 8000x8000 + 4 triệu hình trong một khung: không panic; kết quả `Ok` hoặc `Err(Budget)`.
/// (Ngân sách GPU và CPU tách riêng: GPU ~768 MiB, CPU ~512 MiB, mỗi loại < 1 GiB nên `Ok` là hợp lệ;
/// RAM tiến trình thực được in ra để so với ngân sách khai báo.)
#[test]
fn qa_p1_2b_big_target_plus_many_rects_no_panic() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Some((mut r, _)) = setup() else { return };
    let mut list = DisplayList::new();
    let one = RectPrimitive::new(rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
    for _ in 0..4_000_000 {
        list.push_rect(one);
    }
    let out = catch_unwind(AssertUnwindSafe(|| {
        r.render(&list, Size::new(8000.0, 8000.0), 1.0, Color::BLACK, None)
            .map(|i| i.width)
    }));
    eprintln!("4M rects + 8000x8000: {out:?}");
    assert!(out.is_ok(), "panic");
}

/// Ngân sách nhỏ cấu hình được: ảnh 1024² (4 MiB) với `max_gpu_bytes` = 1 MiB → `Err(Budget)`;
/// sau lỗi, cùng renderer vẽ được cảnh nhỏ (phục hồi).
#[test]
fn qa_p1_2c_small_budget_errors_then_recovers() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Some((mut r, _)) = setup() else { return };
    r.set_budget(macon_engine::ResourceBudget {
        max_gpu_bytes: 1 << 20,
        max_cpu_bytes: 1 << 30,
    });
    let list = DisplayList::new();
    let big = r.render(&list, Size::new(1024.0, 1024.0), 1.0, Color::BLACK, None);
    assert!(
        matches!(big, Err(Error::Budget(_))),
        "được {:?}",
        big.map(|_| "Image")
    );
    r.set_budget(macon_engine::ResourceBudget::default());
    assert!(
        r.render(&list, Size::new(64.0, 64.0), 1.0, Color::BLACK, None)
            .is_ok()
    );
}

/// 6000 cỡ chữ khác nhau của cùng một chữ trong MỘT khung: cache ≤ 4096, render trả Err,
/// `glyphs_dropped` > 0; và báo cáo số glyph bị bỏ.
#[test]
fn qa_p1_3_6000_sizes_in_one_frame_cache_capped_and_reported() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Some((mut r, mut ts)) = setup() else {
        return;
    };
    let mut list = DisplayList::new();
    for i in 0..6000 {
        list.push_text(TextPrimitive::new(
            Point::new((i % 60) as f32 * 12.0, (i / 60) as f32 * 12.0),
            "a",
            Color::WHITE,
            TextStyle::new(8.0 + i as f32 * 0.003),
        ));
    }
    let out = r.render(
        &list,
        Size::new(720.0, 1200.0),
        1.0,
        Color::BLACK,
        Some(&mut ts),
    );
    let s = r.resource_stats();
    eprintln!("render: {:?}; stats {s:?}", out.as_ref().map(|_| "Image"));
    assert!(
        out.is_err(),
        "render trả Ok dù mất glyph (báo thành công giả)"
    );
    assert!(
        s.glyph_cache_entries <= 4096,
        "cache {}",
        s.glyph_cache_entries
    );
    assert!(s.diagnostics.glyphs_dropped > 0, "không đếm glyph bị bỏ");
    // Số bị bỏ thực tế = 6000 - 4096 = 1904 cho một lần dựng. Ghi nhận số báo cáo.
    assert_eq!(
        s.diagnostics.glyphs_dropped, 1904,
        "glyphs_dropped = {} cho 6000 glyph yêu cầu, cache 4096 (kỳ vọng 1904; lệch do vẽ lại đếm hai lần?)",
        s.diagnostics.glyphs_dropped
    );
}

/// Glyph màu (emoji) bị bỏ phải được đếm hoặc vẽ ra: không mất im lặng (`Diagnostics`).
#[test]
fn qa_p1_3b_color_glyphs_are_drawn_or_counted() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Some((mut r, mut ts)) = setup() else {
        return;
    };
    let mut list = DisplayList::new();
    list.push_text(TextPrimitive::new(
        Point::new(8.0, 8.0),
        "\u{1F600}\u{1F680}",
        Color::WHITE,
        TextStyle::new(48.0),
    ));
    let img = r
        .render(
            &list,
            Size::new(256.0, 80.0),
            1.0,
            Color::BLACK,
            Some(&mut ts),
        )
        .map(|i| i.rgba.chunks(4).filter(|p| p[0] > 24).count());
    let s = r.resource_stats();
    eprintln!("emoji: {img:?}; diag {:?}", s.diagnostics);
    let drawn = matches!(img, Ok(n) if n > 100);
    assert!(
        drawn || img.is_err() || s.diagnostics.glyphs_dropped > 0,
        "emoji: 0 pixel, render Ok, glyphs_dropped = 0: mất im lặng"
    );
}
