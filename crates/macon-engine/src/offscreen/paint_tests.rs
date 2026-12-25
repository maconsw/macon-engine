//! Phương án lùi của gradient trên adapter thật, phần cần đọc trạng thái trong crate (WP-GRAD 4.2 X4): lý
//! do lùi theo bộ đếm nội bộ (`PaintFallback`), device không có storage buffer (móc test xin device với giới
//! hạn 0: device thật, giới hạn thật), và damage: lùi vì ngân sách hay vì trần stop làm khung "thiếu"
//! (toàn khung); lùi vì device thì không (tất định theo từng hình và device). Thêm damage khi chỉ đổi giá trị
//! stop (Codex grad-r2): có damage phủ mọi pixel đổi, cùng nội dung ở `Arc` khác con trỏ thì không.
//!
//! Test GPU trong thư viện chạy trong `cargo test --workspace` (cổng home1) và ở job `gpu-linux` của CI
//! (bước `cargo test -p macon-engine --lib`, lavapipe, `MACON_REQUIRE_GPU=1`). Mỗi test bật `test_watchdog`
//! ở dòng đầu.

use std::sync::Arc;

use super::*;
use crate::damage::FullReason;
use crate::display_list::{Primitive, RectPrimitive};
use crate::geometry::{Point, Rect};
use crate::gpu::PaintFallback;
use crate::graphics::gradient::{GradientStop, LinearGradient, Paint, Spread};

const SIZE: Size = Size::new(64.0, 32.0);
const BACKGROUND: Color = Color::rgb(0.1, 0.1, 0.1);

fn renderer() -> Option<OffscreenRenderer> {
    renderer_with(false)
}

/// Bộ vẽ adapter phần mềm; `retained`: bật render target bền vững `R`.
fn renderer_with(retained: bool) -> Option<OffscreenRenderer> {
    let config = OffscreenConfig::new()
        .with_prefer_software(true)
        .with_retained_target(retained);
    match OffscreenRenderer::new(config) {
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

/// 4.6 (G-16, phần tất định): khung không có gradient không tạo pipeline gradient, không tạo buffer paint
/// (mỗi khung đúng một buffer instance cho cả lớp, như trước WP-GRAD) và không đếm lần lùi nào. Đo cấp
/// phát CPU bằng `dhat` chưa làm (máy đo không có valgrind): `changes/WP-GRAD.md` mục 12.
#[test]
fn frames_without_gradients_create_no_paint_resources() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    let solid = list(&scene(false));
    for frame in 0..3 {
        let before = r.resource_stats().buffers_created;
        r.render(&solid, SIZE, 1.5, BACKGROUND, None)
            .expect("render");
        assert_eq!(
            r.resource_stats().buffers_created - before,
            1,
            "khung {frame}: một buffer instance, không buffer paint"
        );
    }
    assert!(
        !r.gpu.paint_pipeline_created(),
        "không tạo pipeline gradient"
    );
    for reason in [
        PaintFallback::FrameStopCap,
        PaintFallback::Budget,
        PaintFallback::Unsupported,
    ] {
        assert_eq!(r.gpu.paint_fallbacks(reason), 0);
    }
    assert_eq!(r.resource_stats().diagnostics.effects_skipped, 0);
    // Đối chứng: cùng bộ vẽ, cùng cảnh có gradient ⇒ thêm buffer instance gradient và buffer paint.
    let before = r.resource_stats().buffers_created;
    r.render(&list(&scene(true)), SIZE, 1.5, BACKGROUND, None)
        .expect("render");
    assert_eq!(r.resource_stats().buffers_created - before, 3);
    assert!(r.gpu.paint_pipeline_created());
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

/// Gradient tuyến tính phủ đúng hình A (`x` 2..14 dp) với các stop `(offset, màu)` cho sẵn: đổi một stop
/// làm đổi pixel bên trong A.
fn stops_paint(stops: &[(f32, Color)]) -> Arc<Paint> {
    let stops = stops
        .iter()
        .map(|&(offset, color)| GradientStop::new(offset, color))
        .collect();
    Arc::new(Paint::Linear(
        LinearGradient::new(
            Point::new(2.0, 0.0),
            Point::new(14.0, 0.0),
            stops,
            Spread::Clamp,
        )
        .expect("gradient"),
    ))
}

/// Hình A (gradient `paint`, `x` 2..14 dp), hình B màu đặc (`x` 20..32) và hình C gradient (`x` 40..52).
/// Mỗi lần gọi dựng `Arc` mới cho C (cùng nội dung), nên hai list cùng tham số chỉ bằng nhau theo giá trị.
fn stop_scene(paint: Arc<Paint>) -> Vec<RectPrimitive> {
    vec![
        shape(2.0, Some(paint)),
        shape(20.0, None),
        shape(40.0, Some(gradient(4, 1))),
    ]
}

/// Đích của `stop_only_changes_are_damaged`: đủ lớn để damage của phần rời gốc (biên cả ba hình) dưới
/// ngưỡng "damage lớn" (`T_PARTIAL_PCT`), nên chuỗi khung đổi stop không chuyển `R` sang đường D.
const STOP_SIZE: Size = Size::new(128.0, 64.0);

/// Quad đã raster của hình A ở scale 1, `[x0, x1) x [y0, y1)` px: hình `x` 2..14, `y` 4..24 dp nới 1 px
/// khử răng cưa mỗi phía (`damage::rect_raster_quad`).
const A_QUAD: (u32, u32, u32, u32) = (1, 3, 15, 25);

fn in_a(x: u32, y: u32) -> bool {
    let (x0, y0, x1, y1) = A_QUAD;
    (x0..x1).contains(&x) && (y0..y1).contains(&y)
}

/// Ảnh của bộ vẽ có `R` và bộ vẽ cờ tắt, damage (hai bộ vẽ phải báo cùng damage) và mặt nạ pixel của nó.
/// Kiểm: hai ảnh bằng nhau từng byte; bộ vẽ có `R` đi C khi không có damage, P khi damage nhỏ, còn lại F.
fn render_both(
    on: &mut OffscreenRenderer,
    off: &mut OffscreenRenderer,
    list: &DisplayList,
    at: &str,
) -> (Image, crate::damage::Damage, Vec<bool>) {
    use crate::gpu::damage_tests::damage_mask;
    use crate::profile::RenderPath;
    let a = on
        .render(list, STOP_SIZE, 1.0, BACKGROUND, None)
        .unwrap_or_else(|e| panic!("{at}: {e}"));
    let b = off
        .render(list, STOP_SIZE, 1.0, BACKGROUND, None)
        .unwrap_or_else(|e| panic!("{at}: {e}"));
    assert_eq!(
        a.max_channel_diff(&b),
        Some(0),
        "{at}: ảnh có R khác ảnh vẽ thẳng"
    );
    let damage = off.last_damage();
    let stats = on.last_frame_stats();
    let path = if damage.full.is_some() || stats.damage_fraction >= 0.25 {
        RenderPath::RetainedFull
    } else if damage.px == 0 {
        RenderPath::RetainedCopyOnly
    } else {
        RenderPath::RetainedPartial
    };
    assert_eq!(stats.render_path, Some(path), "{at}: đường của R");
    assert_eq!(
        on.last_damage(),
        damage,
        "{at}: hai bộ vẽ báo damage khác nhau"
    );
    let mask = damage_mask(&damage, (a.width, a.height)).unwrap_or_else(|e| panic!("{at}: {e}"));
    (a, damage, mask)
}

/// Số pixel đổi giữa hai ảnh; panic nếu có pixel đổi nằm ngoài `mask` hoặc ngoài quad của hình A.
fn changed_inside(before: &Image, after: &Image, mask: &[bool], at: &str) -> u64 {
    let mut changed = 0;
    for y in 0..after.height {
        for x in 0..after.width {
            if before.pixel(x, y) != after.pixel(x, y) {
                changed += 1;
                assert!(
                    mask[(y * after.width + x) as usize],
                    "{at}: pixel ({x}, {y}) đổi nhưng ngoài damage"
                );
                assert!(in_a(x, y), "{at}: pixel ({x}, {y}) ngoài hình A cũng đổi");
            }
        }
    }
    changed
}

/// Codex grad-r2: khung chỉ đổi GIÁ TRỊ stop của gradient (màu, offset, hoặc cả hai; cùng số stop, cùng
/// hình học, cùng `fill`) phải có damage phủ hình đó. Phép so damage dùng `==` của `RectPrimitive`, gồm
/// `paint` so THEO GIÁ TRỊ (`Arc<Paint>` so nội dung vì `Paint` không `Eq`, nên không có lối tắt con trỏ).
/// Hệ quả đã chọn và được ghim ở đây: cùng nội dung ở hai `Arc` khác con trỏ (cả `Arc<Paint>` lẫn bảng stop,
/// và `Arc` nội dung của segment) KHÔNG là thay đổi: damage rỗng, ảnh không đổi.
///
/// Hai cách đặt: ba hình là lệnh rời ở gốc (phần rời so cả khối, nên damage là biên cả phần rời: phủ thừa
/// B, C, đúng mô hình của `damage`), và mỗi hình một segment (chỉ segment của A khác: damage đúng bằng biên
/// quad của A, `quad_box`). Mỗi bước: (a) damage không rỗng, không toàn khung, và bộ vẽ có `R` cho ảnh bằng từng
/// byte ảnh của bộ vẽ cờ tắt (vẽ lại từ đầu); (b) ảnh trước/sau khác nhau, chỉ trong quad của A, và mọi pixel
/// đổi nằm trong damage. Khung damage nhỏ đi P, nên ý (a) kiểm cả damage: thiếu
/// vùng thì ảnh khác; ý (b) nói thẳng damage phủ mọi pixel đổi. Đột biến bỏ
/// `paint` khỏi `loose_eq` (phép so phần rời, dùng cho cả gốc và nội dung segment) làm test đỏ:
/// `changes/WP-GRAD.md` mục 11.
#[test]
fn stop_only_changes_are_damaged() {
    use crate::damage::{PixelBox, quad_box, rect_raster_quad};
    use crate::display_list::{SegmentKey, SegmentPrimitive};

    let _watchdog = crate::gpu::test_watchdog();
    let (Some(mut on), Some(mut off)) = (renderer_with(true), renderer_with(false)) else {
        return;
    };
    let red = Color::rgb(1.0, 0.0, 0.0);
    let blue = Color::rgb(0.0, 0.0, 1.0);
    let base = [(0.0, red), (0.5, Color::rgb(0.0, 1.0, 0.0)), (1.0, blue)];
    let color = [(0.0, red), (0.5, Color::rgb(1.0, 1.0, 0.0)), (1.0, blue)];
    let offset = [(0.0, red), (0.3, Color::rgb(1.0, 1.0, 0.0)), (1.0, blue)];
    let both = [(0.0, red), (0.7, Color::rgb(1.0, 0.0, 1.0)), (1.0, blue)];
    // Chỉ đổi stop: cùng `fill`, cùng hình học, cùng số stop (3). Mỗi lần gọi dựng mọi `Arc` mới.
    let flat = |stops: &[(f32, Color)]| list(&stop_scene(stops_paint(stops)));
    let segmented = |stops: &[(f32, Color)]| {
        let mut l = DisplayList::new();
        for (key, s) in stop_scene(stops_paint(stops)).into_iter().enumerate() {
            l.push_segment(SegmentPrimitive::new(
                SegmentKey(key as u64),
                Arc::new(list(&[s])),
            ));
        }
        l
    };
    let paint_of = |l: &DisplayList| -> Arc<Paint> {
        match l.iter_flat().next() {
            Some(Primitive::Rect(r)) => r.paint.clone().expect("A có gradient"),
            other => panic!("lệnh đầu phải là hình A: {other:?}"),
        }
    };
    // Biên damage của A: quad đã raster qua ĐIỂM DUY NHẤT tính biên (`quad_box`, nới `PAD_PX`).
    let a_box = quad_box(
        rect_raster_quad([2.0, 4.0, 12.0, 20.0]),
        PixelBox::EVERYTHING,
    )
    .expect("A có biên");

    for (name, frame, damage_is_a) in [
        (
            "gốc",
            &flat as &dyn Fn(&[(f32, Color)]) -> DisplayList,
            false,
        ),
        ("segment", &segmented, true),
    ] {
        let (mut before, _, _) = render_both(&mut on, &mut off, &frame(&base), name);
        // (c) cùng nội dung, mọi `Arc` dựng lại (gradient, bảng stop, nội dung segment): không thay đổi.
        let (a, b) = (frame(&base), frame(&base));
        assert!(!Arc::ptr_eq(&paint_of(&a), &paint_of(&b)));
        assert_eq!(a, b, "{name}: cùng nội dung phải bằng nhau theo giá trị");
        let at = format!("{name}: cùng nội dung, Arc khác");
        let (same, damage, _) = render_both(&mut on, &mut off, &b, &at);
        assert_eq!(
            (damage.full, damage.px, damage.rects.len()),
            (None, 0, 0),
            "{at}: không phải thay đổi"
        );
        assert_eq!(same.max_channel_diff(&before), Some(0), "{at}");
        for (what, stops) in [
            ("đổi màu stop", &color),
            ("đổi offset stop", &offset),
            ("đổi cả màu và offset", &both),
            ("về lại stop gốc", &base),
        ] {
            let at = format!("{name}: {what}");
            let (after, damage, mask) = render_both(&mut on, &mut off, &frame(stops), &at);
            assert_eq!(damage.full, None, "{at}: damage một phần, không toàn khung");
            assert!(damage.px > 0, "{at}: damage rỗng dù gradient đổi");
            let changed = changed_inside(&before, &after, &mask, &at);
            assert!(changed > 0, "{at}: ảnh phải đổi");
            if damage_is_a {
                assert_eq!(
                    (damage.rects.as_slice(), damage.px),
                    (&[a_box][..], a_box.area()),
                    "{at}: damage phải đúng bằng biên của A"
                );
            }
            before = after;
        }
    }
}

/// Trạng thái một khung của `stop_count_and_gradient_presence_changes_are_damaged`.
#[derive(Clone, Copy)]
struct PresenceFrame {
    /// Stop của gradient trên A; `None`: A tô `fill`.
    a: Option<&'static [(f32, Color)]>,
    /// B có gradient (5 stop) hay tô `fill`.
    b: bool,
    /// Có hình gradient D (`x` 56..68) không.
    d: bool,
}

const RED: Color = Color::rgb(1.0, 0.0, 0.0);
const GREEN: Color = Color::rgb(0.0, 1.0, 0.0);
const BLUE: Color = Color::rgb(0.0, 0.0, 1.0);
const YELLOW: Color = Color::rgb(1.0, 1.0, 0.0);
const THREE_STOPS: [(f32, Color); 3] = [(0.0, RED), (0.5, GREEN), (1.0, BLUE)];
const FIVE_STOPS: [(f32, Color); 5] = [
    (0.0, RED),
    (0.25, YELLOW),
    (0.5, GREEN),
    (0.75, Color::rgb(1.0, 0.0, 1.0)),
    (1.0, BLUE),
];
const TWO_STOPS: [(f32, Color); 2] = [(0.0, RED), (1.0, BLUE)];

/// Hình A (`x` 2..14), B (20..32), C (40..52, gradient không đổi) và D (56..68) nếu có, theo `frame`. Mỗi lần
/// gọi dựng mọi `Arc` mới.
fn presence_scene(frame: PresenceFrame) -> Vec<RectPrimitive> {
    let mut shapes = vec![
        shape(2.0, frame.a.map(stops_paint)),
        shape(20.0, frame.b.then(|| gradient(5, 2))),
        shape(40.0, Some(gradient(4, 1))),
    ];
    if frame.d {
        shapes.push(shape(56.0, Some(gradient(3, 3))));
    }
    shapes
}

/// Quad đã raster ở scale 1 của hình `x..x + 12`, `y` 4..24 dp: `[x0, x1) x [y0, y1)` px (nới 1 px mỗi phía).
fn quad_at(x: u32) -> (u32, u32, u32, u32) {
    (x - 1, 3, x + 13, 25)
}

/// GRAD-b (3): với `R` bật (`with_retained_target`), khung đổi SỐ stop, bỏ hay thêm gradient của một hình,
/// đổi hình màu đặc thành gradient và ngược lại, thêm hay bớt cả một hình gradient: ảnh của bộ vẽ có `R`
/// bằng từng byte ảnh vẽ lại từ đầu (bộ vẽ cờ tắt; `render_both`), hai bộ vẽ báo cùng damage, damage
/// không rỗng và không toàn khung, mọi pixel đổi nằm trong damage và trong quad của đúng hình đổi. Hai
/// cách đặt như `stop_only_changes_are_damaged` (lệnh rời ở gốc; mỗi hình một segment, D là segment thêm/bớt).
#[test]
fn stop_count_and_gradient_presence_changes_are_damaged() {
    use crate::display_list::{SegmentKey, SegmentPrimitive};

    let _watchdog = crate::gpu::test_watchdog();
    let (Some(mut on), Some(mut off)) = (renderer_with(true), renderer_with(false)) else {
        return;
    };
    let base = PresenceFrame {
        a: Some(&THREE_STOPS),
        b: false,
        d: false,
    };
    let steps: [(&str, PresenceFrame, u32); 8] = [
        (
            "đổi số stop 3 → 5",
            PresenceFrame {
                a: Some(&FIVE_STOPS),
                ..base
            },
            2,
        ),
        (
            "đổi số stop 5 → 2",
            PresenceFrame {
                a: Some(&TWO_STOPS),
                ..base
            },
            2,
        ),
        ("bỏ gradient của A", PresenceFrame { a: None, ..base }, 2),
        ("thêm lại gradient cho A", base, 2),
        (
            "B màu đặc thành gradient",
            PresenceFrame { b: true, ..base },
            20,
        ),
        ("B gradient thành màu đặc", base, 20),
        (
            "thêm hình gradient D",
            PresenceFrame { d: true, ..base },
            56,
        ),
        ("bớt hình gradient D", base, 56),
    ];
    let flat = |frame: PresenceFrame| list(&presence_scene(frame));
    let segmented = |frame: PresenceFrame| {
        let mut l = DisplayList::new();
        for (key, s) in presence_scene(frame).into_iter().enumerate() {
            l.push_segment(SegmentPrimitive::new(
                SegmentKey(key as u64),
                Arc::new(list(&[s])),
            ));
        }
        l
    };
    for (name, build) in [
        ("gốc", &flat as &dyn Fn(PresenceFrame) -> DisplayList),
        ("segment", &segmented),
    ] {
        let (mut before, _, _) = render_both(&mut on, &mut off, &build(base), name);
        for (what, frame, x) in steps {
            let at = format!("{name}: {what}");
            let (after, damage, mask) = render_both(&mut on, &mut off, &build(frame), &at);
            assert_eq!(damage.full, None, "{at}: damage một phần, không toàn khung");
            assert!(damage.px > 0, "{at}: damage rỗng dù ảnh đổi");
            let (x0, y0, x1, y1) = quad_at(x);
            let mut changed = 0;
            for y in 0..after.height {
                for px in 0..after.width {
                    if before.pixel(px, y) != after.pixel(px, y) {
                        changed += 1;
                        assert!(
                            mask[(y * after.width + px) as usize],
                            "{at}: pixel ({px}, {y}) đổi nhưng ngoài damage"
                        );
                        assert!(
                            (x0..x1).contains(&px) && (y0..y1).contains(&y),
                            "{at}: pixel ({px}, {y}) ngoài hình đổi cũng đổi"
                        );
                    }
                }
            }
            assert!(changed > 0, "{at}: ảnh phải đổi");
            before = after;
        }
    }
}
