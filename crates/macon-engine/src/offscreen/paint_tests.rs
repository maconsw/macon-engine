//! Phương án lùi của gradient trên adapter thật, phần cần đọc trạng thái trong crate (WP-GRAD 4.2 X4): lý
//! do lùi theo bộ đếm nội bộ (`PaintFallback`), device không có storage buffer (móc test xin device với giới
//! hạn 0: device thật, giới hạn thật), và damage: lùi vì ngân sách hay vì trần stop làm khung "thiếu"
//! (toàn khung); lùi vì device thì không (tất định theo từng hình và device).
//!
//! Test GPU trong thư viện chạy trong `cargo test --workspace` (cổng home1) và ở job `gpu-linux` của CI
//! (bước `cargo test -p macon-engine --lib`, lavapipe, `MACON_REQUIRE_GPU=1`). Mỗi test bật `test_watchdog`
//! ở dòng đầu.

use std::sync::Arc;

use super::*;
use crate::damage::FullReason;
use crate::display_list::RectPrimitive;
use crate::geometry::{Point, Rect};
use crate::gpu::PaintFallback;
use crate::graphics::gradient::{GradientStop, LinearGradient, Paint, Spread};

const SIZE: Size = Size::new(64.0, 32.0);
const BACKGROUND: Color = Color::rgb(0.1, 0.1, 0.1);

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

fn gradient(stops: usize, seed: usize) -> Arc<Paint> {
    let stops = (0..stops)
        .map(|s| {
            let f = s as f32 / (stops - 1) as f32;
            GradientStop::new(f, Color::rgb(f, (seed % 5) as f32 / 4.0, 1.0 - f))
        })
        .collect();
    Arc::new(Paint::Linear(
        LinearGradient::new(
            Point::new(4.0, 0.0),
            Point::new(60.0, 0.0),
            stops,
            Spread::Clamp,
        )
        .expect("gradient"),
    ))
}

fn shape(x: f32, paint: Option<Arc<Paint>>) -> RectPrimitive {
    let mut s = RectPrimitive::new(
        Rect::new(Point::new(x, 4.0), Size::new(12.0, 20.0)),
        Color::rgb(0.9, 0.2, 0.1),
    )
    .rounded(3.0)
    .bordered(1.5, Color::WHITE);
    s.paint = paint;
    s
}

fn list(shapes: &[RectPrimitive]) -> DisplayList {
    let mut list = DisplayList::new();
    for s in shapes {
        list.push_rect(s.clone());
    }
    list
}

/// Hai hình gradient và một hình màu đặc.
fn scene(paint: bool) -> Vec<RectPrimitive> {
    let p = |seed| paint.then(|| gradient(4, seed));
    vec![shape(2.0, p(0)), shape(20.0, None), shape(40.0, p(1))]
}

/// X4 (c): device không có storage buffer ở fragment ⇒ mọi gradient lùi về `fill` (lý do `Unsupported`),
/// `render` `Ok`, ảnh bằng ảnh của cùng list không gradient (trên chính device đó), pipeline gradient không
/// được tạo. Giới hạn là giới hạn thật của device (xin lúc tạo), không phải cờ giả.
#[test]
fn device_without_storage_buffers_falls_back_to_fill() {
    let _watchdog = crate::gpu::test_watchdog();
    OffscreenRenderer::request_no_storage_buffers(true);
    let limited = renderer();
    OffscreenRenderer::request_no_storage_buffers(false);
    let Some(mut r) = limited else {
        return;
    };
    let limits = r.gpu.core.device.limits();
    assert_eq!(limits.max_storage_buffers_in_fragment_stage, 0);
    assert_eq!(limits.max_storage_buffers_per_shader_stage, 0);
    let image = r
        .render(&list(&scene(true)), SIZE, 1.5, BACKGROUND, None)
        .expect("lùi không phải lỗi");
    let expected = r
        .render(&list(&scene(false)), SIZE, 1.5, BACKGROUND, None)
        .expect("render");
    assert_eq!(image.max_channel_diff(&expected), Some(0));
    let d = r.resource_stats().diagnostics;
    assert_eq!(
        (d.effects_skipped, d.over_budget, d.rects_dropped),
        (2, 0, 0)
    );
    assert_eq!(r.gpu.paint_fallbacks(PaintFallback::Unsupported), 2);
    assert_eq!(r.gpu.paint_fallbacks(PaintFallback::FrameStopCap), 0);
    assert_eq!(r.gpu.paint_fallbacks(PaintFallback::Budget), 0);
    assert!(
        !r.gpu.paint_pipeline_created(),
        "không tạo pipeline gradient"
    );
    // Đối chứng: device bình thường vẽ gradient (ảnh khác), tạo pipeline, không lùi.
    let Some(mut normal) = renderer() else {
        return;
    };
    let painted = normal
        .render(&list(&scene(true)), SIZE, 1.5, BACKGROUND, None)
        .expect("render");
    assert_ne!(painted.max_channel_diff(&expected), Some(0));
    assert!(normal.gpu.paint_pipeline_created());
    assert_eq!(normal.resource_stats().diagnostics.effects_skipped, 0);
}

/// Lý do lùi theo bộ đếm nội bộ, và damage: trần stop và ngân sách đều làm khung coi như có primitive bị
/// bỏ: damage toàn khung `Dropped` ở khung đó (kể cả khi lặp lại cùng list), `PreviousDropped` ở khung sau.
/// Lý do trần stop không "tất định theo list" đủ cho damage: xem
/// `stop_cap_fallback_in_an_unchanged_segment_is_damaged`.
#[test]
fn fallback_reasons_are_counted_and_cap_and_budget_mark_the_frame() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    // 2.048 gradient 32 stop (bảng riêng) = đúng trần; hai gradient sau đó vượt trần.
    let mut shapes: Vec<RectPrimitive> = (0..2_048)
        .map(|i| {
            let mut s = shape(0.0, Some(gradient(32, i)));
            s.rect.size = Size::new(1.0, 1.0);
            s
        })
        .collect();
    shapes.extend(scene(true));
    let cap = list(&shapes);
    r.render(&cap, SIZE, 1.0, BACKGROUND, None).expect("render");
    assert_eq!(r.gpu.paint_fallbacks(PaintFallback::FrameStopCap), 2);
    r.render(&cap, SIZE, 1.0, BACKGROUND, None).expect("render");
    assert_eq!(r.gpu.paint_fallbacks(PaintFallback::FrameStopCap), 4);
    // Khung trước cũng lùi nên lý do được báo là `PreviousDropped` (ưu tiên hơn `Dropped`).
    assert_eq!(
        r.last_damage().full,
        Some(FullReason::PreviousDropped),
        "trần stop: khung có gradient lùi vì trần là toàn khung, kể cả khi lặp lại cùng list"
    );
    assert_eq!(r.resource_stats().diagnostics.effects_skipped, 4);

    // Ngân sách CPU vừa hai hình nhưng không vừa dữ liệu gradient (16 + 4 · 20 = 96 byte) của hình thứ hai:
    // hình màu đặc 64 B, rồi hình gradient cần 64 + 96 > chỗ còn 159 B ⇒ lùi; quad 64 B vừa.
    let small = list(&[shape(20.0, None), shape(40.0, Some(gradient(4, 7)))]);
    let pixels = 64 * 32 * 4;
    r.render(&small, SIZE, 1.0, BACKGROUND, None)
        .expect("render");
    r.set_budget(ResourceBudget::new(1 << 30, pixels + 2 * 64 + 96 - 1));
    r.render(&small, SIZE, 1.0, BACKGROUND, None)
        .expect("lùi không phải lỗi");
    assert_eq!(r.gpu.paint_fallbacks(PaintFallback::Budget), 1);
    assert_eq!(r.last_damage().full, Some(FullReason::Dropped));
    let d = r.resource_stats().diagnostics;
    assert_eq!(
        (d.effects_skipped, d.rects_dropped, d.over_budget),
        (5, 0, 0)
    );
    r.set_budget(ResourceBudget::default());
    r.render(&small, SIZE, 1.0, BACKGROUND, None)
        .expect("render");
    assert_eq!(r.last_damage().full, Some(FullReason::PreviousDropped));
    assert_eq!(r.gpu.paint_fallbacks(PaintFallback::Budget), 1);
    assert_eq!(r.gpu.paint_fallbacks(PaintFallback::Unsupported), 0);
}

/// Lùi vì trần stop phụ thuộc số stop các hình TRƯỚC đã tải trong khung, nên một gradient nằm trong segment
/// không đổi (cùng `Arc`, damage dùng lại nguyên nhánh) vẫn đổi qua lại giữa `fill` và gradient khi segment
/// khác đổi. Damage phải phủ hình đó: khung có lùi vì trần là toàn khung (`Dropped`), khung sau
/// `PreviousDropped`.
#[test]
fn stop_cap_fallback_in_an_unchanged_segment_is_damaged() {
    use crate::display_list::{SegmentKey, SegmentPrimitive};

    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    let filler = |count: usize| {
        let shapes: Vec<RectPrimitive> = (0..count)
            .map(|i| {
                let mut s = shape(0.0, Some(gradient(32, i)));
                s.rect.size = Size::new(1.0, 1.0);
                s
            })
            .collect();
        list(&shapes)
    };
    // Nhánh B giữ nguyên `Arc` qua hai khung: hai gradient 4 stop ở x 2..14 và 40..52.
    let kept = Arc::new(list(&scene(true)));
    let frame = |filler: DisplayList| {
        let mut l = DisplayList::new();
        l.push_segment(SegmentPrimitive::new(SegmentKey(1), filler));
        l.push_segment(SegmentPrimitive::new(SegmentKey(2), Arc::clone(&kept)));
        l
    };
    // Khung đầu (damage `First`): 2.047 × 32 + 8 = 65.512 stop ⇒ B vẽ gradient. Lặp lại: không damage.
    let painted = r
        .render(&frame(filler(2_047)), SIZE, 1.0, BACKGROUND, None)
        .expect("render");
    r.render(&frame(filler(2_047)), SIZE, 1.0, BACKGROUND, None)
        .expect("render");
    assert_eq!(r.last_damage().full, None);
    assert_eq!(r.gpu.paint_fallbacks(PaintFallback::FrameStopCap), 0);
    // Thêm một hình ở nhánh A ⇒ A dùng đúng trần, hai gradient của B lùi dù nhánh B không đổi.
    let fallback = r
        .render(&frame(filler(2_048)), SIZE, 1.0, BACKGROUND, None)
        .expect("render");
    assert_eq!(r.gpu.paint_fallbacks(PaintFallback::FrameStopCap), 2);
    assert_ne!(
        painted.max_channel_diff(&fallback),
        Some(0),
        "hình của B phải đổi giữa hai khung"
    );
    assert_eq!(
        r.last_damage().full,
        Some(FullReason::Dropped),
        "damage phải phủ hình của nhánh B không đổi (gradient thành fill)"
    );
    // Bớt lại một hình ⇒ B vẽ gradient lại: khung trước có lùi nên khung này toàn khung.
    let back = r
        .render(&frame(filler(2_047)), SIZE, 1.0, BACKGROUND, None)
        .expect("render");
    assert_eq!(back.max_channel_diff(&painted), Some(0));
    assert_eq!(
        r.last_damage().full,
        Some(FullReason::PreviousDropped),
        "damage phải phủ hình của nhánh B không đổi (fill thành gradient)"
    );
}
