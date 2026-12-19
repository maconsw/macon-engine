//! Gradient trên path ở `Msaa::Off` (WP-PATH b4, `changes/WP-PATH.md` 3.1, 3.8, 3.11, 3.15, 6.1 G-4): ảnh so với tham
//! chiếu CPU (`graphics::path_ref`) của **cùng lưới**, màu nguồn `sample(tâm pixel)` trong hệ của path; gradient dịch cùng
//! `offset`; thứ tự quyết định của 3.8 (chỗ cho bản ghi 32 B trước gradient; lùi về `color` vì trần stop, ngân sách hay
//! device không hỗ trợ) và bộ đếm `effects_skipped`, `paths_dropped`.
//!
//! Phía GPU chỉ khẳng định ảnh nằm trong dung sai của tham chiếu (hay bằng từng byte ảnh khác của cùng device) và bộ đếm.
//! Độ nhạy của phép so (vd. gradient không dịch theo `offset`) kiểm trên CPU, không phụ thuộc cách bộ raster của adapter
//! làm tròn. Test GPU trong thư viện chạy trong `cargo test --workspace` (cổng home1) và ở job `gpu-linux` của CI
//! (`MACON_REQUIRE_GPU=1`). Mỗi test bật `test_watchdog` ở dòng đầu.

use super::path_tests::{
    BACKGROUND, GOLDEN_SIZE, assert_exact, max_diff, mesh_of, pixels, pt, rect_path, reference,
    regular, renderer, renderer_with,
};
use super::*;
use crate::damage::FullReason;
use crate::display_list::{DisplayList, PathPrimitive, Primitive, RectPrimitive};
use crate::geometry::{Point, Rect};
use crate::gpu::PaintFallback;
use crate::graphics::golden_cpu;
use crate::graphics::gradient::{GradientStop, LinearGradient, Spread};
use crate::graphics::path::{FillRule, PathBuilder, PathStyle, StrokeStyle};
use crate::graphics::path_ref::{self, Frame, Mode, Target};

/// Gradient tuyến tính ba stop (đỏ → vàng → xanh) từ `start` tới `end` (dp): `16 + 20 · 3` = 76 B trong buffer paint.
fn ramp(start: Point, end: Point, spread: Spread) -> LinearGradient {
    LinearGradient::new(
        start,
        end,
        vec![
            GradientStop::new(0.0, Color::rgb(1.0, 0.1, 0.1)),
            GradientStop::new(0.4, Color::rgb(0.9, 0.9, 0.2)),
            GradientStop::new(1.0, Color::rgb(0.1, 0.2, 1.0)),
        ],
        spread,
    )
    .expect("gradient")
}

/// Byte của [`ramp`] trong buffer paint.
const RAMP_BYTES: u64 = 16 + 20 * 3;

/// Tham chiếu 1 mẫu của `list` (toàn path, cùng lưới bộ vẽ ghi) và mặt nạ pixel gần điểm gián đoạn của gradient (G-4).
fn reference_masked(list: &DisplayList, scale: f32, target: Target) -> (Frame, Vec<bool>) {
    let frame = reference(list, scale, target);
    let mut mask = vec![false; target.pixels()];
    for p in list.iter() {
        let Primitive::Path(p) = p else {
            panic!("tham chiếu chỉ dựng list toàn path");
        };
        if let Some(paint) = p.paint.as_deref() {
            let mesh = mesh_of(&p.path, p.style, scale);
            let raster = path_ref::path_raster(&mesh, p.offset, scale, target);
            path_ref::mark_discontinuities(
                &raster,
                Mode::Aliased,
                paint,
                scale,
                p.offset,
                &mut mask,
            );
        }
    }
    (frame, mask)
}

/// `12·V + 4·I` của lưới mà cache dựng cho `path` (không gồm bản ghi 32 B).
fn mesh_bytes(p: &PathPrimitive, scale: f32) -> u64 {
    let mesh = mesh_of(&p.path, p.style, scale);
    12 * mesh.positions.len() as u64 + 4 * mesh.indices.len() as u64
}

/// Path tô hình vuông `(4, 4)–(28, 28)` dp, mực `PATH_INK`, có hay không có gradient [`ramp`] ngang.
fn square(painted: bool) -> PathPrimitive {
    let p = PathPrimitive::fill(
        rect_path(4.0, 4.0, 28.0, 28.0),
        FillRule::NonZero,
        golden_cpu::PATH_INK,
    );
    if painted {
        p.with_paint(ramp(pt(4.0, 0.0), pt(28.0, 0.0), Spread::Clamp))
    } else {
        p
    }
}

fn single(p: PathPrimitive) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_path(p);
    list
}

const SQUARE_SIZE: Size = Size::new(32.0, 32.0);
/// Byte đích của [`SQUARE_SIZE`] ở 1x (ngân sách CPU tính cả đích, như `short_budget_drops_a_path_and_errs`).
const SQUARE_PIXEL_BYTES: u64 = 32 * 32 * 4;

// ------------------------------------------------------------------ G-4: ảnh = tham chiếu cùng lưới

/// Cảnh `path_paint_*` (6.2 #9–11, `path_ref::paint_cells`): sao EvenOdd gradient tuyến tính `Repeat`, blob gradient xuyên
/// tâm có alpha, zigzag nét gradient, `offset` lẻ, cạnh một sao màu đặc. Ở mọi scale golden: ảnh GPU = tham chiếu cùng lưới
/// (G-4 ở `Off`, 0 pixel ngoài dung sai); pixel loại là **hợp** của mẫu không chắc và pixel gần điểm gián đoạn, một con số,
/// ≤ 1 % số pixel. Không gradient nào lùi, không path nào bị bỏ.
#[test]
fn gradient_path_matches_the_reference() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let mut list = DisplayList::new();
    for cell in path_ref::paint_cells() {
        let mut p = match cell.style {
            PathStyle::Fill(rule) => PathPrimitive::fill(cell.path, rule, cell.color),
            PathStyle::Stroke(stroke) => PathPrimitive::stroke(cell.path, stroke, cell.color),
        }
        .with_offset(cell.offset);
        if let Some(paint) = cell.paint {
            p = p.with_paint(paint);
        }
        list.push_path(p);
    }
    for (scale, name) in golden_cpu::SCALES {
        let image = r
            .render(&list, GOLDEN_SIZE, scale, BACKGROUND, None)
            .expect("render");
        let (width, height) = golden_cpu::path_image_size(scale);
        assert_eq!((image.width, image.height), (width, height), "{name}");
        let (frame, mask) = path_ref::paint_cells_frame(scale, Mode::Aliased);
        // Tiền đề: tham chiếu của golden (tolerance 0,05 px) là tham chiếu của đúng lưới mà cache dựng.
        let (own, own_mask) = reference_masked(&list, scale, Target::new(width, height));
        assert_eq!(own.image(), frame.image(), "{name}: cùng lưới");
        assert_eq!(own_mask, mask, "{name}: cùng mặt nạ");
        let c = frame.compare_masked(&pixels(&image), &mask);
        assert_exact(name, &c);
        let near_jump = mask.iter().filter(|&&m| m).count();
        let total = c.compared + c.excluded;
        eprintln!(
            "G-4 {name}: so {}, loại {} ({:.3} %; gần điểm gián đoạn {near_jump}), chỉ qua nhờ khoảng trộn {}",
            c.compared,
            c.excluded,
            100.0 * c.excluded as f64 / total as f64,
            c.interval_only
        );
        assert!(
            c.excluded * 100 <= total,
            "{name}: loại {} / {total}",
            c.excluded
        );
        let d = r.resource_stats().diagnostics;
        assert_eq!(
            (d.effects_skipped, d.paths_dropped, d.paths_deferred),
            (0, 0, 0),
            "{name}"
        );
    }
}

/// Gradient theo hệ của path và dịch cùng `offset` (3.1, Q-P8): ở mọi `offset` ảnh GPU = tham chiếu có màu nguồn
/// `sample(tâm / scale − offset)`, lưới lấy từ cache (trúng từ khung 2). Độ nhạy (CPU): tham chiếu với gradient KHÔNG dịch
/// lệch quá dung sai ở nhiều pixel, nên phép so bắt được bộ vẽ quên dịch header. Khoá dedupe gồm cả phần dịch (3.8): hai
/// path cùng gradient, cùng `offset` tải gradient một lần; khác `offset` thì hai lần (gradient này xiên, `dx` và `dy` khác 0,
/// nên hai `offset` ở đây cho hai header khác nhau).
#[test]
fn gradient_follows_the_offset() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let scale = 1.5;
    let size = Size::new(64.0, 40.0);
    let target = Target::new(96, 60);
    let background = golden_cpu::composite([0.0; 4], BACKGROUND);
    let gradient = ramp(pt(4.0, 2.0), pt(24.0, 8.0), Spread::Clamp);
    let path = regular(9, 14.0, 12.0, 10.0);
    let at = |offset: Point| {
        PathPrimitive::fill(path.clone(), FillRule::NonZero, golden_cpu::PATH_INK)
            .with_paint(gradient.clone())
            .with_offset(offset)
    };
    for (frame_no, offset) in [pt(0.0, 0.0), pt(13.25, 6.5), pt(-2.5, 1.0 / 3.0)]
        .into_iter()
        .enumerate()
    {
        let list = single(at(offset));
        let image = r
            .render(&list, size, scale, BACKGROUND, None)
            .expect("render");
        let (frame, mask) = reference_masked(&list, scale, target);
        let c = frame.compare_masked(&pixels(&image), &mask);
        assert_exact(&format!("offset {offset:?}"), &c);
        let counters = r.gpu.path_counters();
        let want = if frame_no == 0 { (0, 1) } else { (1, 0) };
        assert_eq!((counters.hits, counters.misses), want, "khung {frame_no}");
        assert_eq!(r.resource_stats().diagnostics.effects_skipped, 0);
        if offset == pt(0.0, 0.0) {
            continue;
        }
        // Độ nhạy: cùng lưới, gradient ở toạ độ đích (không trừ `offset`).
        let p = at(offset);
        let raster =
            path_ref::path_raster(&mesh_of(&p.path, p.style, scale), p.offset, scale, target);
        let mut unshifted = Frame::new(target, Mode::Aliased, background);
        unshifted.draw(
            &raster,
            &path_ref::path_source(p.color, p.paint.as_deref(), scale, pt(0.0, 0.0)),
        );
        let wrong = frame.compare(&unshifted.image()).failures.len();
        assert!(
            wrong >= 100,
            "offset {offset:?}: gradient không dịch chỉ lệch {wrong} pixel"
        );
    }

    // Dedupe: byte khung = lưới hai lần + hai bản ghi + gradient (một hay hai lần).
    let mesh = mesh_bytes(&at(pt(0.0, 0.0)), scale);
    for (offsets, uploads) in [
        ([pt(0.0, 0.0), pt(0.0, 0.0)], 1),
        ([pt(0.0, 0.0), pt(13.25, 6.5)], 2),
    ] {
        let mut list = DisplayList::new();
        for offset in offsets {
            list.push_path(at(offset));
        }
        let image = r
            .render(&list, size, scale, BACKGROUND, None)
            .expect("render");
        assert_eq!(
            r.last_frame_stats().instance_bytes,
            2 * mesh + 2 * 32 + uploads * RAMP_BYTES,
            "{offsets:?}: gradient tải {uploads} lần"
        );
        let (frame, mask) = reference_masked(&list, scale, target);
        assert_exact(
            &format!("{offsets:?}"),
            &frame.compare_masked(&pixels(&image), &mask),
        );
    }
}

// ------------------------------------------------------------------ lùi về `color` (3.8 bước 3, 4; 3.15)

/// Gradient trên path lùi về `color` (cùng lưới, bản ghi màu đặc), đếm `effects_skipped`, `paths_dropped = 0`, offscreen
/// `Ok`, ảnh bằng từng byte ảnh của cùng path không gradient trên cùng device:
/// - trần stop của khung (2.048 gradient 32 stop của hình đã đúng trần): `FrameStopCap`, khung coi như có primitive bị
///   bỏ (`Dropped`);
/// - ngân sách: vừa `12·V + 4·I + 32` mà thiếu 1 byte cho gradient ⇒ `Budget`, `Dropped`; đủ đúng ⇒ vẽ gradient; thiếu cả
///   cho lưới ⇒ bỏ path (`paths_dropped`, `over_budget`, `Err(Budget)`);
/// - device có storage buffer nhưng binding nhỏ hơn gradient lớn nhất (móc chỉ-test, giới hạn thật của device thật):
///   `Unsupported`, không góp `drop_mark` (khung sau cùng list không có damage);
/// - device không có storage buffer ở fragment: bản ghi màu cũng không vẽ được ⇒ bỏ path (3.8 bước 1), `paths_dropped`,
///   không `effects_skipped`.
#[test]
fn path_gradient_falls_back_to_colour() {
    let _watchdog = crate::gpu::test_watchdog();

    // Trần stop.
    let Some(mut r) = renderer() else { return };
    let filler: Vec<RectPrimitive> = (0..2_048)
        .map(|i| {
            let stops = (0..32)
                .map(|s| {
                    let f = s as f32 / 31.0;
                    GradientStop::new(f, Color::rgb(f, (i % 7) as f32 / 6.0, 1.0 - f))
                })
                .collect();
            let g = LinearGradient::new(pt(0.0, 0.0), pt(1.0, 0.0), stops, Spread::Clamp)
                .expect("gradient");
            RectPrimitive::new(Rect::new(pt(0.0, 0.0), Size::new(1.0, 1.0)), Color::WHITE)
                .with_paint(g)
        })
        .collect();
    let capped = |painted: bool| {
        let mut list = DisplayList::new();
        for f in &filler {
            list.push_rect(f.clone());
        }
        list.push_path(square(painted));
        list
    };
    let want = r
        .render(&capped(false), SQUARE_SIZE, 1.0, BACKGROUND, None)
        .expect("render");
    let got = r
        .render(&capped(true), SQUARE_SIZE, 1.0, BACKGROUND, None)
        .expect("lùi không phải lỗi");
    assert_eq!(got.rgba, want.rgba, "trần stop: path tô bằng `color`");
    assert_eq!(r.gpu.paint_fallbacks(PaintFallback::FrameStopCap), 1);
    let d = r.resource_stats().diagnostics;
    assert_eq!(
        (d.effects_skipped, d.paths_dropped, d.over_budget),
        (1, 0, 0)
    );
    assert_eq!(r.last_damage().full, Some(FullReason::Dropped));

    // Ngân sách.
    let Some(mut r) = renderer() else { return };
    let solid_bytes = mesh_bytes(&square(false), 1.0) + 32;
    let solid = r
        .render(&single(square(false)), SQUARE_SIZE, 1.0, BACKGROUND, None)
        .expect("render");
    let painted = r
        .render(&single(square(true)), SQUARE_SIZE, 1.0, BACKGROUND, None)
        .expect("render");
    assert_ne!(painted.rgba, solid.rgba, "gradient khác màu đặc");
    let budget = |extra: u64| ResourceBudget::new(1 << 30, SQUARE_PIXEL_BYTES + extra);
    r.set_budget(budget(solid_bytes + RAMP_BYTES));
    let exact = r
        .render(&single(square(true)), SQUARE_SIZE, 1.0, BACKGROUND, None)
        .expect("vừa đúng ngân sách");
    assert_eq!(exact.rgba, painted.rgba, "đủ đúng: vẽ gradient");
    assert_eq!(r.resource_stats().diagnostics.effects_skipped, 0);
    r.set_budget(budget(solid_bytes + RAMP_BYTES - 1));
    let short = r
        .render(&single(square(true)), SQUARE_SIZE, 1.0, BACKGROUND, None)
        .expect("lùi không phải lỗi");
    assert_eq!(
        short.rgba, solid.rgba,
        "thiếu 1 byte cho gradient: tô `color`"
    );
    assert_eq!(r.gpu.paint_fallbacks(PaintFallback::Budget), 1);
    let d = r.resource_stats().diagnostics;
    assert_eq!(
        (d.effects_skipped, d.paths_dropped, d.over_budget),
        (1, 0, 0)
    );
    assert_eq!(r.last_damage().full, Some(FullReason::Dropped));
    r.set_budget(budget(solid_bytes - 1));
    match r.render(&single(square(true)), SQUARE_SIZE, 1.0, BACKGROUND, None) {
        Err(Error::Budget(_)) => {}
        other => panic!(
            "thiếu cả cho lưới phải là Err(Budget): {:?}",
            other.map(|_| ())
        ),
    }
    let d = r.resource_stats().diagnostics;
    assert_eq!(
        (d.effects_skipped, d.paths_dropped, d.over_budget),
        (1, 1, 1)
    );
    assert_eq!(r.gpu.paint_fallbacks(PaintFallback::Budget), 1);

    // Device không hỗ trợ gradient (binding nhỏ), vẫn có storage buffer.
    OffscreenRenderer::request_small_storage_binding(true);
    let limited = renderer();
    OffscreenRenderer::request_small_storage_binding(false);
    let Some(mut r) = limited else { return };
    let limits = r.gpu.core.device.limits();
    assert_eq!(
        limits.max_storage_buffer_binding_size,
        super::SMALL_STORAGE_BINDING
    );
    assert!(limits.max_storage_buffers_in_fragment_stage >= 1);
    let want = r
        .render(&single(square(false)), SQUARE_SIZE, 1.0, BACKGROUND, None)
        .expect("render");
    // Tiền đề (Codex pathb4-r1 mục 2): ảnh màu đặc của device này thật sự có path: bằng tham chiếu CPU cùng lưới (lòng
    // hình vuông tô `color`) và tâm hình vuông khác nền, để phép so `got == want` không qua nhờ hai ảnh nền.
    assert_exact(
        "binding nhỏ: màu đặc",
        &reference(&single(square(false)), 1.0, Target::new(32, 32)).compare(&pixels(&want)),
    );
    let centre = want.pixel(16, 16);
    assert!(
        max_diff(centre, golden_cpu::composite([0.0; 4], BACKGROUND)) > 40,
        "binding nhỏ: tâm hình vuông là nền: {centre:?}"
    );
    for n in 1..=2 {
        let got = r
            .render(&single(square(true)), SQUARE_SIZE, 1.0, BACKGROUND, None)
            .expect("lùi không phải lỗi");
        assert_eq!(got.rgba, want.rgba, "lần {n}: tô `color`");
        assert_eq!(r.gpu.paint_fallbacks(PaintFallback::Unsupported), n);
        let d = r.resource_stats().diagnostics;
        assert_eq!((d.effects_skipped, d.paths_dropped), (n, 0), "lần {n}");
    }
    assert_eq!(
        r.last_damage().full,
        None,
        "lùi vì device tất định: không damage toàn khung"
    );

    // Device không có storage buffer: bỏ path, kể cả path màu đặc.
    OffscreenRenderer::request_no_storage_buffers(true);
    let limited = renderer();
    OffscreenRenderer::request_no_storage_buffers(false);
    let Some(mut r) = limited else { return };
    let empty = r
        .render(&DisplayList::new(), SQUARE_SIZE, 1.0, BACKGROUND, None)
        .expect("render");
    let mut both = single(square(true));
    both.push_path(square(false));
    let got = r
        .render(&both, SQUARE_SIZE, 1.0, BACKGROUND, None)
        .expect("bỏ path vì device không phải lỗi");
    assert_eq!(got.rgba, empty.rgba);
    let d = r.resource_stats().diagnostics;
    assert_eq!(
        (d.paths_dropped, d.effects_skipped, d.over_budget),
        (2, 0, 0)
    );
}

/// Codex pathb4-r1 mục 1 (cùng lớp lỗi với Codex pathb3-r2 mục 2): ngân sách CPU chỉ đủ `12·V + 4·I + 32` (lưới cộng bản ghi
/// màu đặc), thiếu cho gradient, trong khi bộ vẽ giữ `R` và trần GPU vừa đúng lưới cộng bản ghi KHI VẪN GIỮ `R`. Lần xin chỗ
/// cho cả gradient không vừa vì CPU, nên không được thả `R` hay ô rảnh nào: path vẽ bằng `color` (lùi `Budget`,
/// `effects_skipped += 1`) và `R` cùng byte GPU đang giữ không đổi. Đối chứng: CPU đủ cho cả gradient thì gradient chỉ vừa
/// khi thả `R`: vẽ gradient và thả `R` (thả vì cấu hình được chọn cần).
#[test]
fn a_cpu_short_gradient_releases_nothing_for_the_solid_record() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer_with(true) else {
        return;
    };
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        Rect::new(pt(2.0, 2.0), Size::new(20.0, 10.0)),
        Color::rgb(0.3, 0.3, 0.6),
    ));
    r.render(&list, SQUARE_SIZE, 1.0, BACKGROUND, None)
        .expect("render");
    let scene = r.resource_stats().scene_target_bytes;
    assert!(scene > RAMP_BYTES, "tiền đề: bộ vẽ giữ `R`: {scene}");
    let shape = square(true);
    let bytes = mesh_bytes(&shape, 1.0) + 32;
    let gpu = r.gpu.path_room_base() + scene + bytes;
    let cpu = r.gpu.acct.reserved_cpu + r.gpu.acct.pending_instance;
    let size = (32, 32);

    r.set_budget(ResourceBudget::new(gpu, cpu + bytes));
    let before = (
        r.resource_stats().diagnostics,
        r.gpu.paint_fallbacks(PaintFallback::Budget),
    );
    let short = r.gpu.probe_add_path(&shape, size);
    assert!(
        short.answer,
        "lưới và bản ghi vừa: vẽ bằng `color`: {short:?}"
    );
    assert_eq!(short.before.0, scene, "{short:?}");
    assert_eq!(
        short.after, short.before,
        "gradient thiếu chỗ CPU đã thả tài nguyên GPU"
    );
    let d = r.resource_stats().diagnostics;
    assert_eq!(
        (
            d.effects_skipped - before.0.effects_skipped,
            d.paths_dropped - before.0.paths_dropped,
            r.gpu.paint_fallbacks(PaintFallback::Budget) - before.1,
        ),
        (1, 0, 1),
        "lùi `Budget`, không bỏ path"
    );

    // Đối chứng: CPU đủ cho cả gradient; GPU chỉ vừa khi thả `R`.
    r.set_budget(ResourceBudget::new(gpu, cpu + bytes + RAMP_BYTES));
    let fallbacks = r.gpu.paint_fallbacks(PaintFallback::Budget);
    let fits = r.gpu.probe_add_path(&shape, size);
    assert!(fits.answer, "{fits:?}");
    assert_eq!(fits.after.0, 0, "gradient chỉ vừa khi thả `R`: {fits:?}");
    assert_eq!(
        r.gpu.paint_fallbacks(PaintFallback::Budget),
        fallbacks,
        "đủ chỗ: vẽ gradient"
    );
}

// ------------------------------------------------------------------ trộn theo bội (6.1, A.5)

/// Ca tự cắt tính được của 6.1 (A.5, A.12): nét `(10,10) → (50,50) → (50,10) → (10,50)` dp, rộng 8, `Butt`, 1x, gradient
/// tuyến tính `(10,0) → (50,0)` từ sRGB `(1,0,0)` alpha 0,5 tới `(0,0,1)` alpha 0,5, nền 0,1. Pixel `(29,29)` nhận hai lần
/// trộn (chỗ tự cắt), `(19,19)` và `(40,19)` một lần: GPU ≤ 3/255 so với số "lưu 8 bit" `[167, 9, 164]`, `[167, 16, 99]`,
/// `[99, 16, 167]` (cách cũ `độ phủ × sample` cho `[140, 16, 137]` ở `(29,29)`, lệch 27). Cả ảnh = tham chiếu cùng lưới.
/// Bội từ lưới thật đã kiểm ở `path_ref::tests::per_sample_blend_counts_overlap_twice`; ở đây khẳng định lại trên tham chiếu
/// của chính lưới cache dựng.
#[test]
fn semi_transparent_gradient_stroke_crossing() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let mut b = PathBuilder::new();
    b.move_to(pt(10.0, 10.0))
        .line_to(pt(50.0, 50.0))
        .line_to(pt(50.0, 10.0))
        .line_to(pt(10.0, 50.0));
    let gradient = LinearGradient::new(
        pt(10.0, 0.0),
        pt(50.0, 0.0),
        vec![
            GradientStop::new(0.0, Color::new(1.0, 0.0, 0.0, 0.5)),
            GradientStop::new(1.0, Color::new(0.0, 0.0, 1.0, 0.5)),
        ],
        Spread::Clamp,
    )
    .expect("gradient");
    let list = single(
        PathPrimitive::stroke(
            b.finish().expect("path"),
            StrokeStyle::new(8.0).expect("style"),
            golden_cpu::PATH_INK,
        )
        .with_paint(gradient),
    );
    assert_eq!(BACKGROUND, Color::rgb(0.1, 0.1, 0.1), "nền của A.5");
    let image = r
        .render(&list, Size::new(64.0, 64.0), 1.0, BACKGROUND, None)
        .expect("render");
    let (frame, mask) = reference_masked(&list, 1.0, Target::new(64, 64));
    for ((x, y), blends, rgb) in [
        ((29, 29), 2, [167, 9, 164]),
        ((19, 19), 1, [167, 16, 99]),
        ((40, 19), 1, [99, 16, 167]),
    ] {
        assert_eq!(frame.blends(x, y, 0), blends, "({x}, {y}): bội trên lưới");
        let want = [rgb[0], rgb[1], rgb[2], 255];
        let got = image.pixel(x, y);
        assert!(
            max_diff(got, want) <= path_ref::PIXEL_TOLERANCE,
            "({x}, {y}): GPU {got:?}, mong đợi {want:?}"
        );
    }
    let c = frame.compare_masked(&pixels(&image), &mask);
    assert_exact("nét gradient tự cắt", &c);
    assert_eq!(r.resource_stats().diagnostics.effects_skipped, 0);
}

// ------------------------------------------------------------------ chỗ bản ghi trước gradient (3.8 bước 2, 3)

/// Buffer paint của lớp còn 31 B (< bản ghi 32 B, móc chỉ-test đặt trần byte của lớp): path màu đặc và path gradient đều
/// bị bỏ trước tessellation, mỗi path `paths_dropped = 1`, `effects_skipped = 0`, không `over_budget`, offscreen `Ok`, ảnh =
/// list không path. Hai path nối nhau khi lớp còn 63 B: path đầu vào, path sau bị bỏ.
#[test]
fn paint_buffer_with_31_bytes_left_drops_the_path() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let empty = r
        .render(&DisplayList::new(), SQUARE_SIZE, 1.0, BACKGROUND, None)
        .expect("render");
    r.gpu.set_paint_byte_cap(Some(31));
    for (what, painted) in [("màu đặc", false), ("gradient", true)] {
        let before = r.resource_stats().diagnostics;
        let image = r
            .render(&single(square(painted)), SQUARE_SIZE, 1.0, BACKGROUND, None)
            .expect("bỏ path vì chỗ của lớp không phải lỗi");
        assert_eq!(image.rgba, empty.rgba, "{what}");
        let d = r.resource_stats().diagnostics;
        assert_eq!(
            (
                d.paths_dropped - before.paths_dropped,
                d.effects_skipped - before.effects_skipped,
                d.over_budget - before.over_budget
            ),
            (1, 0, 0),
            "{what}"
        );
        assert_eq!(r.gpu.path_counters().misses, 0, "{what}: không tessellate");
    }

    let left = PathPrimitive::fill(
        rect_path(2.0, 2.0, 14.0, 14.0),
        FillRule::NonZero,
        golden_cpu::PATH_INK,
    );
    let right = PathPrimitive::fill(
        rect_path(18.0, 2.0, 30.0, 14.0),
        FillRule::NonZero,
        Color::rgb(0.2, 0.4, 0.9),
    );
    r.gpu.set_paint_byte_cap(None);
    let first_only = r
        .render(&single(left.clone()), SQUARE_SIZE, 1.0, BACKGROUND, None)
        .expect("render");
    r.gpu.set_paint_byte_cap(Some(63));
    let mut two = single(left);
    two.push_path(right);
    let before = r.resource_stats().diagnostics;
    let image = r
        .render(&two, SQUARE_SIZE, 1.0, BACKGROUND, None)
        .expect("bỏ path vì chỗ của lớp không phải lỗi");
    assert_eq!(image.rgba, first_only.rgba, "63 B: chỉ path đầu");
    let d = r.resource_stats().diagnostics;
    assert_eq!(
        (
            d.paths_dropped - before.paths_dropped,
            d.over_budget - before.over_budget
        ),
        (1, 0)
    );
}

/// Buffer paint của lớp còn đúng 32 B: path màu đặc vẽ đúng (ảnh bằng từng byte ảnh khi không trần); path gradient vẽ bằng
/// `color` (bản ghi màu đặc, chỗ đã có ở bước 2), `effects_skipped = 1`, lý do `FrameStopCap` (không đủ cho bản ghi cộng
/// gradient), `paths_dropped = 0`, khung coi như có primitive bị bỏ (`Dropped`: chỗ còn lại phụ thuộc lệnh trước trong lớp).
#[test]
fn paint_buffer_with_32_bytes_left_draws_a_solid_record() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let solid = r
        .render(&single(square(false)), SQUARE_SIZE, 1.0, BACKGROUND, None)
        .expect("render");
    r.gpu.set_paint_byte_cap(Some(32));
    let got = r
        .render(&single(square(false)), SQUARE_SIZE, 1.0, BACKGROUND, None)
        .expect("render");
    assert_eq!(got.rgba, solid.rgba, "màu đặc vừa đúng 32 B");
    let d = r.resource_stats().diagnostics;
    assert_eq!((d.paths_dropped, d.effects_skipped), (0, 0));
    let got = r
        .render(&single(square(true)), SQUARE_SIZE, 1.0, BACKGROUND, None)
        .expect("lùi không phải lỗi");
    assert_eq!(got.rgba, solid.rgba, "gradient lùi về `color`");
    let d = r.resource_stats().diagnostics;
    assert_eq!(
        (d.paths_dropped, d.effects_skipped, d.over_budget),
        (0, 1, 0)
    );
    assert_eq!(r.gpu.paint_fallbacks(PaintFallback::FrameStopCap), 1);
    assert_eq!(r.last_damage().full, Some(FullReason::Dropped));
}
