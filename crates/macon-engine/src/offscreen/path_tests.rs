//! Path trên adapter thật ở `Msaa::Off` (WP-PATH b3, `changes/WP-PATH.md` 3.5–3.15, 6.1): ảnh so với tham chiếu CPU
//! (`graphics::path_ref`) của **cùng lưới** mà cache dựng, bốn ca cạnh của 3.14, một trạng thái snap cho cạnh nằm giữa hai
//! nút, khoảng trộn khi nhiều lớp mờ, gộp lượt vẽ, ngân sách và bộ đếm của 3.15, `offset`, damage và `R`, headless (hoãn
//! path, van redraw tự xin) và offscreen không áp công tối đa mỗi khung.
//!
//! Đặt trong thư viện (không ở `tests/offscreen/`) vì cần tham chiếu `cfg(test)` và bộ đếm nội bộ của cache. Test GPU trong
//! thư viện chạy trong `cargo test --workspace` (cổng home1) và ở job `gpu-linux` của CI (`MACON_REQUIRE_GPU=1`). Mỗi test
//! bật `test_watchdog` ở dòng đầu.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::*;
use crate::damage::PixelBox;
use crate::display_list::{
    DisplayList, PathPrimitive, Primitive, RectPrimitive, SegmentKey, SegmentPrimitive,
};
use crate::geometry::{Point, Rect};
use crate::gpu::{FRAME_TESSELLATION_UNITS, MAX_CHAIN_RESTARTS, effective_tolerance};
use crate::graphics::golden_cpu;
use crate::graphics::gradient::{GradientStop, LinearGradient, Spread};
use crate::graphics::path::{
    FillRule, Mesh, Path, PathBuilder, PathStyle, StrokeStyle, offset_pixels,
};
use crate::graphics::path_ref::{self, Comparison, Frame, Mode, Raster, Target};
use crate::headless::{HeadlessConfig, TimeMode};
use crate::runtime::context::Context;
use crate::runtime::event::{App, PlatformEvent};

pub(super) const BACKGROUND: Color = golden_cpu::BACKGROUND;

pub(super) fn renderer() -> Option<OffscreenRenderer> {
    renderer_with(false)
}

/// Bộ vẽ adapter phần mềm ở `Msaa::Off`; `retained`: bật render target bền vững `R`.
pub(super) fn renderer_with(retained: bool) -> Option<OffscreenRenderer> {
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

pub(super) fn pt(x: f32, y: f32) -> Point {
    Point::new(x, y)
}

/// Đa giác đóng qua `points` (dp).
pub(super) fn polygon(points: &[[f32; 2]]) -> Path {
    let mut b = PathBuilder::new();
    b.move_to(pt(points[0][0], points[0][1]));
    for p in &points[1..] {
        b.line_to(pt(p[0], p[1]));
    }
    b.close();
    b.finish().expect("path")
}

pub(super) fn rect_path(x0: f32, y0: f32, x1: f32, y1: f32) -> Path {
    polygon(&[[x0, y0], [x1, y0], [x1, y1], [x0, y1]])
}

/// Đa giác đều `n` cạnh tâm `(cx, cy)` bán kính `r` (dp).
pub(super) fn regular(n: usize, cx: f32, cy: f32, r: f32) -> Path {
    let points: Vec<[f32; 2]> = (0..n)
        .map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            [cx + r * a.cos(), cy + r * a.sin()]
        })
        .collect();
    polygon(&points)
}

fn primitive(path: &Path, style: PathStyle, color: Color) -> PathPrimitive {
    match style {
        PathStyle::Fill(rule) => PathPrimitive::fill(path.clone(), rule, color),
        PathStyle::Stroke(stroke) => PathPrimitive::stroke(path.clone(), stroke, color),
    }
}

/// Lưới mà cache dựng cho `path` ở `scale` (tolerance hiệu lực của bộ vẽ), pixel vật lý, `offset = 0`.
pub(super) fn mesh_of(path: &Path, style: PathStyle, scale: f32) -> Mesh {
    let tolerance = effective_tolerance(path.pixel_extent(scale));
    match style {
        PathStyle::Fill(rule) => path.fill_mesh(rule, scale, tolerance),
        PathStyle::Stroke(stroke) => path.stroke_mesh(&stroke, scale, tolerance),
    }
    .expect("mesh")
}

/// Tham chiếu CPU 1 mẫu của các path trong `list` (chỉ path, không lồng), cùng lưới bộ vẽ ghi: đỉnh pixel cộng dịch
/// pixel của `offset` (`offset_pixels`, `f64`), rồi NDC `f32` như buffer.
pub(super) fn reference(list: &DisplayList, scale: f32, target: Target) -> Frame {
    reference_in(list, scale, target, Mode::Aliased)
}

/// Như [`reference`], lấy mẫu theo `mode` (1 mẫu ở tâm, hay 4 vị trí chuẩn).
pub(super) fn reference_in(list: &DisplayList, scale: f32, target: Target, mode: Mode) -> Frame {
    let background = golden_cpu::composite([0.0; 4], BACKGROUND);
    let mut frame = Frame::new(target, mode, background);
    for p in list.iter() {
        let Primitive::Path(p) = p else {
            panic!("tham chiếu chỉ dựng list toàn path");
        };
        let mesh = mesh_of(&p.path, p.style, scale);
        let raster = path_ref::path_raster(&mesh, p.offset, scale, target);
        frame.draw(
            &raster,
            &path_ref::path_source(p.color, p.paint.as_deref(), scale, p.offset),
        );
    }
    frame
}

pub(super) fn pixels(image: &Image) -> Vec<[u8; 4]> {
    image.rgba.as_chunks::<4>().0.to_vec()
}

/// Vẽ `list` (toàn path) ở `scale` trên đích `size` và so với tham chiếu cùng lưới (G-2 của 6.1).
pub(super) fn compare(
    r: &mut OffscreenRenderer,
    list: &DisplayList,
    size: Size,
    scale: f32,
) -> Comparison {
    let image = r
        .render(list, size, scale, BACKGROUND, None)
        .expect("render");
    let frame = reference(list, scale, Target::new(image.width, image.height));
    frame.compare(&pixels(&image))
}

pub(super) fn assert_exact(what: &str, c: &Comparison) {
    assert!(
        c.failures.is_empty(),
        "{what}: {} pixel lệch, đầu: {:?}",
        c.failures.len(),
        &c.failures[..c.failures.len().min(8)]
    );
    assert!(c.compared > 0, "{what}: không pixel nào được so");
}

/// Sáu ô golden (`golden_cpu::path_shapes`) bằng `PathPrimitive`, mực `PATH_INK`.
pub(super) fn golden_list() -> DisplayList {
    let mut list = DisplayList::new();
    for (path, style) in golden_cpu::path_shapes() {
        list.push_path(primitive(&path, style, golden_cpu::PATH_INK));
    }
    list
}

pub(super) const GOLDEN_SIZE: Size = Size::new(
    golden_cpu::PATH_CELL * golden_cpu::PATH_COLS as f32,
    golden_cpu::PATH_CELL * golden_cpu::PATH_ROWS as f32,
);

/// Lệch lớn nhất giữa hai pixel (mỗi kênh).
pub(super) fn max_diff(a: [u8; 4], b: [u8; 4]) -> u8 {
    (0..4).map(|c| a[c].abs_diff(b[c])).max().unwrap_or(0)
}

// ------------------------------------------------------------------ G-2: ảnh = tham chiếu cùng lưới

#[test]
fn path_cells_match_the_aliased_reference() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let list = golden_list();
    for (scale, name) in golden_cpu::SCALES {
        let image = r
            .render(&list, GOLDEN_SIZE, scale, BACKGROUND, None)
            .expect("render");
        assert_eq!(
            (image.width, image.height),
            golden_cpu::path_image_size(scale),
            "{name}"
        );
        let c = path_ref::golden_cells(scale, Mode::Aliased).compare(&pixels(&image));
        assert_exact(name, &c);
        // Cổng loại G-2 của mục golden này (6.1, 3.14): ≤ 1 % tâm pixel cách cạnh biên ≤ 1 px. Tỉ lệ trên toàn ảnh chỉ in.
        let total = c.compared + c.excluded;
        eprintln!(
            "G-2 {name}: loại {}/{} tâm gần cạnh = {:.3} %; toàn ảnh {}/{total} = {:.3} %",
            c.excluded,
            c.near,
            100.0 * c.excluded as f64 / c.near.max(1) as f64,
            c.excluded,
            100.0 * c.excluded as f64 / total.max(1) as f64
        );
        assert!(c.near > 0, "{name}: mục golden phải có cạnh");
        assert!(
            c.exclusion_within_gate(),
            "{name}: loại {} / {} tâm gần cạnh",
            c.excluded,
            c.near
        );
        let d = r.resource_stats().diagnostics;
        assert_eq!((d.paths_dropped, d.paths_deferred), (0, 0), "{name}");
    }
}

/// Bốn ca cạnh bắt buộc của 3.14 ở `Off`: mỗi ca 0 pixel loại (đỉnh trên lưới), 0 pixel lệch. Tam giác là path riêng; ca
/// chung cạnh dùng mực nửa trong suốt để tâm bị phủ hai lần (hay không lần nào) lộ ra.
#[test]
fn edge_through_a_standard_sample() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let ink = Color::new(0.2, 0.8, 0.4, 0.5);
    let mut list = DisplayList::new();
    for points in [
        [[0.0, 0.0], [24.0, 0.0], [24.0, 8.0]],
        [[0.0, 0.0], [24.0, 8.0], [0.0, 8.0]],
    ] {
        list.push_path(PathPrimitive::fill(
            polygon(&points),
            FillRule::NonZero,
            ink,
        ));
    }
    let c = compare(&mut r, &list, Size::new(32.0, 16.0), 1.0);
    assert_exact("cạnh (0,0)–(24,8)", &c);
    assert_eq!(c.excluded, 0);
}

#[test]
fn diagonal_through_pixel_centres() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let mut list = DisplayList::new();
    list.push_path(PathPrimitive::fill(
        polygon(&[[0.0, 0.0], [40.0, 40.0], [0.0, 40.0]]),
        FillRule::NonZero,
        golden_cpu::PATH_INK,
    ));
    let c = compare(&mut r, &list, Size::new(48.0, 48.0), 1.0);
    assert_exact("chéo qua tâm", &c);
    assert_eq!(c.excluded, 0);
}

#[test]
fn vertical_edges_through_pixel_centres() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let mut list = DisplayList::new();
    list.push_path(PathPrimitive::fill(
        rect_path(1.0, 1.0, 21.0, 11.0),
        FillRule::NonZero,
        golden_cpu::PATH_INK,
    ));
    // 26,6 × 1,5 = 39,9 ⇒ 40 px; 16 × 1,5 = 24 px.
    let c = compare(&mut r, &list, Size::new(26.6, 16.0), 1.5);
    assert_exact("cạnh đứng qua tâm ở 1,5x", &c);
    assert_eq!(c.compared, 40 * 24);
    assert_eq!(c.excluded, 0);
}

#[test]
fn shared_diagonal_counts_each_centre_once() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let ink = Color::new(0.9, 0.3, 0.1, 0.5);
    let mut list = DisplayList::new();
    for points in [
        [[0.0, 0.0], [40.0, 0.0], [40.0, 40.0]],
        [[0.0, 0.0], [40.0, 40.0], [0.0, 40.0]],
    ] {
        list.push_path(PathPrimitive::fill(
            polygon(&points),
            FillRule::NonZero,
            ink,
        ));
    }
    let image = r
        .render(&list, Size::new(48.0, 48.0), 1.0, BACKGROUND, None)
        .expect("render");
    let frame = reference(&list, 1.0, Target::new(48, 48));
    let c = frame.compare(&pixels(&image));
    assert_exact("đường chéo chung", &c);
    assert_eq!(c.excluded, 0);
    // Mọi tâm trong hình vuông bị phủ đúng một lần: cả hình vuông một màu.
    let inside = image.pixel(20, 20);
    for k in 0..40 {
        assert_eq!(image.pixel(k, k), inside, "tâm ({k}, {k}) trên đường chéo");
    }
}

/// Hình chữ nhật có cạnh trái ở giữa hai nút snap (`x = 10,5 + 1/512` trên đích rộng 4096): không loại pixel nào; cả ảnh
/// phải khớp đúng một trong hai tham chiếu (cạnh snap về `10,5` hoặc về `10,5 + 1/256`).
#[test]
fn half_snap_edge_matches_one_snap_state() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let x0 = 10.5 + 1.0 / 512.0;
    let mut list = DisplayList::new();
    list.push_path(PathPrimitive::fill(
        rect_path(x0, 2.0, 20.0, 14.0),
        FillRule::NonZero,
        golden_cpu::PATH_INK,
    ));
    let image = r
        .render(&list, Size::new(4096.0, 16.0), 1.0, BACKGROUND, None)
        .expect("render");
    let gpu = pixels(&image);
    let target = Target::new(4096, 16);
    let background = golden_cpu::composite([0.0; 4], BACKGROUND);
    let ink = path_ref::solid(golden_cpu::PATH_INK);
    let states: Vec<Vec<[u8; 4]>> = [10.5, 10.5 + 1.0 / 256.0]
        .into_iter()
        .map(|left| {
            let mut frame = Frame::new(target, Mode::Aliased, background);
            let positions = [[left, 2.0], [20.0, 2.0], [20.0, 14.0], [left, 14.0]];
            let raster = Raster::from_pixels(&positions, &[0, 1, 2, 0, 2, 3], target);
            frame.draw(&raster, &|_, _| ink);
            frame.image()
        })
        .collect();
    assert_ne!(
        states[0], states[1],
        "hai trạng thái snap khác nhau ở cột 10"
    );
    let matches = |want: &[[u8; 4]]| {
        gpu.iter()
            .zip(want)
            .all(|(&g, &w)| max_diff(g, w) <= path_ref::PIXEL_TOLERANCE)
    };
    let hits: Vec<bool> = states.iter().map(|s| matches(s)).collect();
    assert_eq!(
        hits.iter().filter(|&&h| h).count(),
        1,
        "ảnh phải khớp đúng một trạng thái snap: {hits:?}"
    );
}

/// Mực của [`many_faint_layers_stay_in_the_blend_interval`]: alpha 0,01.
fn faint() -> Color {
    Color::new(0.9, 0.5, 0.2, 0.01)
}

/// 400 lớp mực alpha 0,01 chồng lên cùng một vùng: mỗi tâm nhận 400 lần trộn, pixel phải nằm trong khoảng trộn ± 1 (6.1).
/// Độ nhạy của phép kiểm nằm ở [`faint_layer_interval_is_what_compare_accepts`] (chỉ CPU), không phụ thuộc cách bộ raster
/// của adapter làm tròn.
#[test]
fn many_faint_layers_stay_in_the_blend_interval() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let path = rect_path(4.0, 4.0, 28.0, 28.0);
    let mut list = DisplayList::new();
    for _ in 0..400 {
        list.push_path(PathPrimitive::fill(
            path.clone(),
            FillRule::NonZero,
            faint(),
        ));
    }
    let c = compare(&mut r, &list, Size::new(32.0, 32.0), 1.0);
    assert_exact("400 lớp mờ", &c);
    assert_eq!(r.gpu.path_counters().hits, 399, "một lưới dùng 400 lần");
}

/// Đối chứng CPU của phép kiểm khoảng trộn (6.1, Codex pathb3-r2 mục 4), qua CHÍNH `Frame::compare` của tham chiếu 400 lớp
/// mờ: khoảng trộn rộng tới mức một đường làm tròn hợp lệ lệch khỏi ảnh chính xác quá dung sai (nên không thể thay bằng so
/// ảnh chính xác ± 3/255). Một pixel nằm trong khoảng mà lệch ảnh chính xác quá `PIXEL_TOLERANCE` được nhận và đếm
/// `interval_only`; một pixel vượt cận khoảng ± 1 bị từ chối. Không dùng adapter: ảnh đưa vào là ảnh chính xác đổi một kênh.
#[test]
fn faint_layer_interval_is_what_compare_accepts() {
    let target = Target::new(32, 32);
    let mut frame = Frame::new(
        target,
        Mode::Aliased,
        golden_cpu::composite([0.0; 4], BACKGROUND),
    );
    let raster = Raster::from_pixels(
        &[[4.0, 4.0], [28.0, 4.0], [28.0, 28.0], [4.0, 28.0]],
        &[0, 1, 2, 0, 2, 3],
        target,
    );
    let ink = path_ref::solid(faint());
    for _ in 0..400 {
        frame.draw(&raster, &|_, _| ink);
    }
    let (lo, hi) = frame.bounds();
    let exact = frame.image();
    let (x, y) = (16, 16);
    let centre = y * 32 + x;
    // Một kênh mà cận khoảng trộn cách ảnh chính xác quá dung sai; giá trị ở đúng cận đó, và giá trị vượt cận ± 1.
    let (k, inside, outside) = (0..4)
        .find_map(|k| {
            let want = exact[centre][k];
            if hi[centre][k] > want.saturating_add(path_ref::PIXEL_TOLERANCE) {
                Some((k, hi[centre][k], hi[centre][k].checked_add(2)?))
            } else if lo[centre][k].saturating_add(path_ref::PIXEL_TOLERANCE) < want {
                Some((k, lo[centre][k], lo[centre][k].checked_sub(2)?))
            } else {
                None
            }
        })
        .unwrap_or_else(|| {
            panic!(
                "400 lần trộn: khoảng trộn phải vượt dung sai quanh ảnh chính xác: lo {:?}, hi {:?}, chính xác {:?}",
                lo[centre], hi[centre], exact[centre]
            )
        });
    let mut image = exact.clone();
    image[centre][k] = inside;
    let c = frame.compare(&image);
    assert!(
        c.failures.is_empty(),
        "trong khoảng trộn phải được nhận: {c:?}"
    );
    assert_eq!(
        c.interval_only, 1,
        "lệch quá dung sai, chỉ khoảng trộn nhận: {c:?}"
    );
    image[centre][k] = outside;
    let c = frame.compare(&image);
    assert_eq!(c.interval_only, 0, "{c:?}");
    assert_eq!(
        c.failures.iter().map(|f| (f.0, f.1)).collect::<Vec<_>>(),
        [(x as u32, y as u32)],
        "vượt cận khoảng trộn ± 1 phải bị từ chối: {c:?}"
    );
}

// ------------------------------------------------------------------ pipeline, lượt vẽ

#[test]
fn path_free_lists_create_no_path_pipeline() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        Rect::new(pt(2.0, 2.0), Size::new(20.0, 10.0)),
        Color::rgb(0.2, 0.4, 0.9),
    ));
    let gradient = LinearGradient::new(
        pt(30.0, 0.0),
        pt(60.0, 0.0),
        vec![
            GradientStop::new(0.0, Color::rgb(1.0, 0.0, 0.0)),
            GradientStop::new(1.0, Color::rgb(0.0, 0.0, 1.0)),
        ],
        Spread::Clamp,
    )
    .expect("gradient");
    list.push_rect(
        RectPrimitive::new(
            Rect::new(pt(30.0, 2.0), Size::new(30.0, 10.0)),
            Color::WHITE,
        )
        .with_paint(gradient),
    );
    r.render(&list, Size::new(64.0, 32.0), 1.0, BACKGROUND, None)
        .expect("render");
    assert!(!r.gpu.path_pipeline_created(), "list không path");
    let stats = r.last_frame_stats();
    let buffers = r.resource_stats().buffers_created;
    // Rect 1 buffer instance, gradient: 1 instance + 1 paint.
    assert_eq!(buffers, 3);
    assert_eq!(stats.batches, 2);
    list.push_path(PathPrimitive::fill(
        regular(6, 40.0, 24.0, 6.0),
        FillRule::NonZero,
        golden_cpu::PATH_INK,
    ));
    r.render(&list, Size::new(64.0, 32.0), 1.0, BACKGROUND, None)
        .expect("render");
    assert!(r.gpu.path_pipeline_created(), "list có path");
    // Path thêm một buffer đỉnh và một buffer chỉ số; bản ghi nằm trong buffer paint sẵn có.
    assert_eq!(r.resource_stats().buffers_created - buffers, 3 + 2);
    assert_eq!(r.last_frame_stats().batches, 3);
    assert_eq!(
        r.last_frame_stats().passes,
        stats.passes,
        "path không thêm pass"
    );
}

#[test]
fn two_paths_share_one_draw_and_keep_colours() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let (red, blue) = (Color::rgb(1.0, 0.0, 0.0), Color::rgb(0.0, 0.0, 1.0));
    let mut list = DisplayList::new();
    list.push_path(PathPrimitive::fill(
        rect_path(2.0, 2.0, 14.0, 14.0),
        FillRule::NonZero,
        red,
    ));
    list.push_path(PathPrimitive::stroke(
        rect_path(20.0, 4.0, 40.0, 12.0),
        StrokeStyle::new(4.0).expect("style"),
        blue,
    ));
    let image = r
        .render(&list, Size::new(48.0, 16.0), 1.0, BACKGROUND, None)
        .expect("render");
    let stats = r.last_frame_stats();
    assert_eq!(stats.batches, 1, "hai path cùng clip: một lượt");
    assert_eq!(image.pixel(8, 8), [255, 0, 0, 255]);
    assert_eq!(image.pixel(20, 8), [0, 0, 255, 255]);
    let c = reference(&list, 1.0, Target::new(48, 16)).compare(&pixels(&image));
    assert_exact("hai path", &c);
}

// ------------------------------------------------------------------ ngân sách, bộ đếm (3.15)

/// Byte khung của một path = `12·V + 4·I + 32` (3.5): ngân sách CPU vừa đúng thì vẽ, thiếu 1 byte thì bỏ path, đếm
/// `paths_dropped` và `over_budget`, offscreen trả `Err(Budget)`.
#[test]
fn short_budget_drops_a_path_and_errs() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let path = regular(12, 16.0, 16.0, 12.0);
    let style = PathStyle::Fill(FillRule::NonZero);
    let mesh = mesh_of(&path, style, 1.0);
    let (v, i) = (mesh.positions.len() as u64, mesh.indices.len() as u64);
    let bytes = 12 * v + 4 * i + 32;
    let mut list = DisplayList::new();
    list.push_path(primitive(&path, style, golden_cpu::PATH_INK));
    let size = Size::new(32.0, 32.0);
    let pixels_bytes = 32 * 32 * 4;

    r.set_budget(ResourceBudget::new(1 << 30, pixels_bytes + bytes));
    let image = r
        .render(&list, size, 1.0, BACKGROUND, None)
        .expect("vừa đúng ngân sách");
    assert_eq!(
        r.last_frame_stats().instance_bytes,
        bytes,
        "12·V + 4·I + 32"
    );
    assert_eq!(r.resource_stats().diagnostics.paths_dropped, 0);
    assert_ne!(
        image.pixel(16, 16),
        golden_cpu::composite([0.0; 4], BACKGROUND)
    );

    r.set_budget(ResourceBudget::new(1 << 30, pixels_bytes + bytes - 1));
    match r.render(&list, size, 1.0, BACKGROUND, None) {
        Err(Error::Budget(_)) => {}
        other => panic!("thiếu 1 byte phải là Err(Budget): {:?}", other.map(|_| ())),
    }
    let d = r.resource_stats().diagnostics;
    assert_eq!((d.paths_dropped, d.over_budget), (1, 1));
}

/// Độ rộng nét NaN gán thẳng vào trường công khai: lỗi tất định theo list ⇒ bỏ path, `paths_dropped`, KHÔNG
/// `over_budget`, offscreen `Ok`, ảnh như list không có path.
#[test]
fn nan_stroke_width_drops_without_error() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let mut nan = StrokeStyle::new(2.0).expect("style");
    nan.width = f32::NAN;
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        Rect::new(pt(2.0, 2.0), Size::new(8.0, 8.0)),
        Color::WHITE,
    ));
    let without = r
        .render(&list, Size::new(32.0, 32.0), 1.0, BACKGROUND, None)
        .expect("render");
    list.push_path(PathPrimitive::stroke(
        rect_path(4.0, 4.0, 28.0, 28.0),
        nan,
        golden_cpu::PATH_INK,
    ));
    let with = r
        .render(&list, Size::new(32.0, 32.0), 1.0, BACKGROUND, None)
        .expect("lỗi của path không phải lỗi của khung");
    assert_eq!(with.rgba, without.rgba);
    let d = r.resource_stats().diagnostics;
    assert_eq!((d.paths_dropped, d.over_budget), (1, 0));
    // Lỗi tất định theo list (3.15): không góp `drop_mark`, khung không thành toàn khung vì nó.
    assert_eq!(r.last_damage().full, None);
}

/// Toạ độ cực lớn: tràn `MAX_PIXEL_COORD` sau scale là lỗi của path (đếm, không panic, `Ok`), kể cả khi path nằm ngoài
/// clip (nợ b2: cull dùng chung phép kiểm toạ độ); path lớn mà còn trong miền thì vẽ, ảnh hữu hạn.
#[test]
fn huge_coordinates_are_counted_not_panicking() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let tri = |x: f32| polygon(&[[x, x], [x - 1.0, x], [x, x - 1.0]]);
    // Đỉnh 500.001 dp × 20 = 10.000.020 px > 1e7: vừa tràn, nằm xa ngoài đích.
    let far = tri(500_001.0);
    // Tam giác khổng lồ trong miền (±2e5 dp × 20 = ±4e6 px) phủ cả đích. Bề ngang 8e6 px cần tolerance ≥ 8e6 / 2^20
    // ≈ 7,6 px, dưới trần 10 px (bề ngang 1,6e7 px thì cần 15,3 px: lỗi `InvalidPath` của path, lượt
    // `path-b3-diag1-1218`).
    let giant = polygon(&[[-2.0e5, -2.0e5], [2.0e5, -2.0e5], [0.0, 2.0e5]]);
    let mut list = DisplayList::new();
    list.push_path(PathPrimitive::fill(
        far.clone(),
        FillRule::NonZero,
        golden_cpu::PATH_INK,
    ));
    // Cùng path tràn, `offset` −500.000 dp (−1e7 px, đúng trần nên dịch hợp lệ) kéo về 20 px, trong đích 80 × 80 px:
    // vẫn tràn vì toạ độ lưới kiểm trước khi dịch (Codex pathb3-r2 mục nhỏ; bản trước dịch −1,8e7 px nên bị loại ở bước
    // dịch, không chứng minh điều này).
    list.push_path(
        PathPrimitive::fill(far, FillRule::NonZero, golden_cpu::PATH_INK)
            .with_offset(pt(-500_000.0, -500_000.0)),
    );
    list.push_path(PathPrimitive::fill(
        giant,
        FillRule::NonZero,
        Color::rgb(0.0, 1.0, 0.0),
    ));
    let image = r
        .render(&list, Size::new(4.0, 4.0), 20.0, BACKGROUND, None)
        .expect("lỗi của path không phải lỗi của khung");
    let d = r.resource_stats().diagnostics;
    assert_eq!((d.paths_dropped, d.over_budget), (2, 0));
    assert_eq!(r.gpu.path_counters().culled, 0, "path tràn không được cull");
    // Lý do loại của path dịch về gần đích: tới cache (dịch hợp lệ) và trúng lỗi toạ độ đã lưu của cùng path, không bị
    // loại ở bước dịch (dịch không đi tới cache). Trượt: path tràn và tam giác khổng lồ.
    let c = r.gpu.path_counters();
    assert_eq!(
        (c.misses, c.hits),
        (2, 1),
        "path dịch phải bị loại vì toạ độ trước dịch: {c:?}"
    );
    assert_eq!(
        image.pixel(40, 40),
        [0, 255, 0, 255],
        "tam giác khổng lồ phủ đích"
    );
}

/// Đường render sàng lọc (dịch hợp lệ, cull: `PathCache::screen`) mỗi path đúng một lần mỗi khung, dù path bị cull, lỗi
/// hay được vẽ (Codex pathb3-r1, mục nhỏ). Thứ tự kiểm không đổi: ảnh và bộ đếm như trước.
#[test]
fn each_path_is_screened_once_per_frame() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let mut list = DisplayList::new();
    // Vẽ được (hai path), nằm hẳn ngoài đích (cull), dịch không hữu hạn (lỗi ở bước sàng lọc).
    list.push_path(PathPrimitive::fill(
        regular(6, 8.0, 8.0, 5.0),
        FillRule::NonZero,
        golden_cpu::PATH_INK,
    ));
    list.push_path(PathPrimitive::stroke(
        rect_path(2.0, 2.0, 20.0, 12.0),
        StrokeStyle::new(2.0).expect("style"),
        golden_cpu::PATH_INK,
    ));
    list.push_path(PathPrimitive::fill(
        rect_path(200.0, 200.0, 220.0, 220.0),
        FillRule::NonZero,
        golden_cpu::PATH_INK,
    ));
    list.push_path(
        PathPrimitive::fill(
            rect_path(1.0, 1.0, 4.0, 4.0),
            FillRule::NonZero,
            golden_cpu::PATH_INK,
        )
        .with_offset(pt(f32::INFINITY, 0.0)),
    );
    for frame in 0..2 {
        r.render(&list, Size::new(32.0, 16.0), 1.0, BACKGROUND, None)
            .expect("lỗi của path không phải lỗi của khung");
        let c = r.gpu.path_counters();
        assert_eq!(c.screens, 4, "khung {frame}: một lần sàng lọc mỗi path");
        assert_eq!(c.culled, 1, "khung {frame}");
        assert_eq!(c.hits + c.misses, 2, "khung {frame}: hai path tới cache");
    }
    // Cộng dồn qua hai khung: path dịch không hữu hạn mỗi khung một lần.
    let d = r.resource_stats().diagnostics;
    assert_eq!(
        (d.paths_dropped, d.over_budget),
        (2, 0),
        "dịch không hữu hạn"
    );
}

// ------------------------------------------------------------------ offset, cache

/// Đổi `offset` dịch lưới trong buffer, không dựng lại lưới (cache trúng); ảnh = tham chiếu với đỉnh cộng `offset × scale`.
#[test]
fn offset_moves_the_mesh_not_the_cache() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let scale = 1.25;
    let path = regular(7, 12.0, 12.0, 9.0);
    let size = Size::new(48.0, 32.0);
    for (frame, offset) in [pt(0.0, 0.0), pt(7.25, 3.5), pt(-3.3, 1.0 / 3.0)]
        .into_iter()
        .enumerate()
    {
        let mut list = DisplayList::new();
        list.push_path(
            PathPrimitive::fill(path.clone(), FillRule::EvenOdd, golden_cpu::PATH_INK)
                .with_offset(offset),
        );
        let c = compare(&mut r, &list, size, scale);
        assert_exact(&format!("offset {offset:?}"), &c);
        let counters = r.gpu.path_counters();
        let want = if frame == 0 { (0, 1) } else { (1, 0) };
        assert_eq!((counters.hits, counters.misses), want, "khung {frame}");
    }
}

// ------------------------------------------------------------------ damage, `R`

/// Chuỗi khung có path rời (thêm, đổi `offset`, đổi màu, giữ nguyên, xoá) ở `Off`: bộ vẽ có `R` (F) cho ảnh giống từng
/// byte bộ vẽ thẳng (D).
#[test]
fn retained_equals_direct_with_paths_off() {
    let _watchdog = crate::gpu::test_watchdog();
    let (Some(mut d), Some(mut f)) = (renderer_with(false), renderer_with(true)) else {
        return;
    };
    let size = Size::new(96.0, 64.0);
    let scale = 1.25;
    let star = golden_cpu::path_shapes().swap_remove(0).0;
    let curve = regular(9, 60.0, 30.0, 14.0);
    let base = |offset: Point, color: Color, with_curve: bool| {
        let mut list = DisplayList::new();
        list.push_rect(RectPrimitive::new(
            Rect::new(pt(4.0, 40.0), Size::new(80.0, 16.0)),
            Color::rgb(0.3, 0.3, 0.6),
        ));
        list.push_path(
            PathPrimitive::fill(star.clone(), FillRule::NonZero, color).with_offset(offset),
        );
        if with_curve {
            list.push_path(PathPrimitive::stroke(
                curve.clone(),
                StrokeStyle::new(3.0).expect("style"),
                Color::new(0.1, 0.9, 0.3, 0.7),
            ));
        }
        list
    };
    let ink = golden_cpu::PATH_INK;
    let frames = [
        ("thêm", base(pt(0.0, 0.0), ink, false)),
        ("thêm nét", base(pt(0.0, 0.0), ink, true)),
        ("đổi offset", base(pt(10.5, 3.25), ink, true)),
        (
            "đổi màu",
            base(pt(10.5, 3.25), Color::rgb(0.2, 0.7, 1.0), true),
        ),
        (
            "giữ nguyên",
            base(pt(10.5, 3.25), Color::rgb(0.2, 0.7, 1.0), true),
        ),
        (
            "xoá nét",
            base(pt(10.5, 3.25), Color::rgb(0.2, 0.7, 1.0), false),
        ),
    ];
    let mut retained = 0;
    for (what, list) in &frames {
        let a = d.render(list, size, scale, BACKGROUND, None).expect("D");
        let b = f.render(list, size, scale, BACKGROUND, None).expect("F");
        assert_eq!(a.rgba, b.rgba, "{what}: F khác D");
        if f.last_frame_stats().render_path != Some(crate::profile::RenderPath::Direct) {
            retained += 1;
        }
    }
    // Đường vẽ phần (P) chưa bật ở bản này (`PathCaps::default()`): F vẽ lên `R` qua đường toàn khung hay chỉ chép.
    assert!(retained > 0, "F phải vẽ qua `R` ít nhất một khung");
    // Có mực của path (khung cuối): ngôi sao dịch (10,5; 3,25) dp, tâm (30,5; 23,25) dp.
    let last = d
        .render(&frames[5].1, size, scale, BACKGROUND, None)
        .expect("D");
    let centre = last.pixel((30.5 * scale) as u32, (23.25 * scale) as u32);
    assert!(
        max_diff(centre, golden_cpu::composite([0.0; 4], BACKGROUND)) > 40,
        "tâm ngôi sao có mực: {centre:?}"
    );
}

/// `FrameRoom::fits` của bộ vẽ chỉ KIỂM chỗ (3.4, Codex pathb3-r1 #1): path bị hoãn hỏi chỗ trong khi bộ vẽ giữ `R` (tài
/// nguyên thu hồi được) thì `R` và byte GPU đang giữ không đổi, ở cả hai đáp án; đáp án bằng đáp án của phép xin chỗ
/// (`admit`), và chỉ `admit` mới thả `R` khi `bytes` chỉ vừa sau khi thả.
#[test]
fn checking_room_for_a_deferred_path_releases_nothing() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer_with(true) else {
        return;
    };
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        Rect::new(pt(2.0, 2.0), Size::new(20.0, 10.0)),
        Color::rgb(0.3, 0.3, 0.6),
    ));
    r.render(&list, Size::new(48.0, 32.0), 1.0, BACKGROUND, None)
        .expect("render");
    let (vertices, indices) = (64, 192);
    let bytes = 12 * vertices + 4 * indices + 32;
    let base = r.gpu.path_room_base();
    let check = |r: &mut OffscreenRenderer, max_gpu: u64, admit: bool| {
        r.set_budget(ResourceBudget::new(max_gpu, 1 << 40));
        r.gpu.probe_path_room(vertices, indices, admit)
    };
    // Chỉ vừa khi thả `R`: kiểm trả "có chỗ" (phép xin chỗ sẽ nhận) mà không thả gì.
    let fits = check(&mut r, base + bytes, false);
    assert!(fits.before.0 > 0, "tiền đề: bộ vẽ giữ `R`: {fits:?}");
    assert_eq!(fits.after, fits.before, "kiểm chỗ đã thả tài nguyên");
    assert!(fits.answer, "{fits:?}");
    // Không vừa kể cả khi thả `R`: kiểm trả "không" và cũng không thả gì.
    let short = check(&mut r, base + bytes - 1, false);
    assert_eq!(short.after, short.before, "kiểm chỗ đã thả tài nguyên");
    assert!(!short.answer, "{short:?}");
    // Xin chỗ: cùng đáp án; ở đây phải thả `R` TRƯỚC khi nhận (bất biến E-D3), nên trạng thái đổi.
    let admit = check(&mut r, base + bytes, true);
    assert!(admit.answer, "{admit:?}");
    assert_eq!(admit.after.0, 0, "xin chỗ thả `R`: {admit:?}");
    assert_eq!(admit.after.1, admit.before.1 - admit.before.0, "{admit:?}");
}

/// Codex pathb3-r2 mục 2: path làm buffer đỉnh hay chỉ số của lớp vượt `max_buffer_size` (test hạ giới hạn) bị loại
/// TRƯỚC phép nhận chỗ: dù chỗ GPU chỉ vừa khi thả `R`, lần loại không thả `R` hay ô rảnh nào. Đếm `paths_dropped` và chỗ
/// của lớp (góp `drop_mark`), không `over_budget` (giới hạn device, 3.5).
#[test]
fn a_path_over_the_buffer_limit_releases_nothing() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer_with(true) else {
        return;
    };
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        Rect::new(pt(2.0, 2.0), Size::new(20.0, 10.0)),
        Color::rgb(0.3, 0.3, 0.6),
    ));
    let size = (48, 32);
    r.render(&list, Size::new(48.0, 32.0), 1.0, BACKGROUND, None)
        .expect("render");
    let path = regular(6, 16.0, 16.0, 8.0);
    let style = PathStyle::Fill(FillRule::NonZero);
    let mesh = mesh_of(&path, style, 1.0);
    let (v, i) = (mesh.positions.len() as u64, mesh.indices.len() as u64);
    let bytes = 12 * v + 4 * i + 32;
    let shape = primitive(&path, style, golden_cpu::PATH_INK);
    // Chỗ GPU chỉ vừa khi thả `R` (như `checking_room_for_a_deferred_path_releases_nothing`).
    r.set_budget(ResourceBudget::new(r.gpu.path_room_base() + bytes, 1 << 40));
    r.gpu.set_path_buffer_limit(Some(4 * i - 1));
    let before = (r.resource_stats().diagnostics, r.gpu.path_room_drops());
    let over = r.gpu.probe_add_path(&shape, size);
    assert!(over.before.0 > 0, "tiền đề: bộ vẽ giữ `R`: {over:?}");
    assert!(!over.answer, "vượt giới hạn buffer: không vẽ");
    assert_eq!(
        over.after, over.before,
        "path bị loại vì giới hạn buffer đã thả tài nguyên"
    );
    let (d, drops) = (r.resource_stats().diagnostics, r.gpu.path_room_drops());
    assert_eq!(
        (
            d.paths_dropped - before.0.paths_dropped,
            d.over_budget - before.0.over_budget,
            drops - before.1,
        ),
        (1, 0, 1),
        "bỏ vì giới hạn device: paths_dropped và chỗ của lớp, không over_budget"
    );
    // Đối chứng: bỏ giới hạn thì cùng path chỉ vừa khi thả `R`: vẽ, và thả `R`.
    r.gpu.set_path_buffer_limit(None);
    let fits = r.gpu.probe_add_path(&shape, size);
    assert!(fits.answer, "{fits:?}");
    assert_eq!(fits.after.0, 0, "tiền đề: chỉ vừa khi thả `R`: {fits:?}");
}

/// Path rời đổi `offset`: damage phủ hộp bao lưới (pixel, `quad_box`) ở cả chỗ cũ lẫn chỗ mới, không toàn khung, và không
/// ra ngoài hai hộp đó cộng hộp của hình rời còn lại (mô hình damage gộp mọi lá rời của một mức thành một hộp, nên hình
/// chữ nhật không đổi vẫn nằm trong hộp gộp).
#[test]
fn changed_loose_path_damages_its_mesh_bounds() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let scale = 1.5;
    let size = Size::new(80.0, 48.0);
    let path = regular(5, 10.0, 10.0, 6.0);
    let style = PathStyle::Fill(FillRule::NonZero);
    let mesh = mesh_of(&path, style, scale);
    let bounds = mesh.positions.iter().fold(
        [
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ],
        |b, p| {
            [
                b[0].min(p[0]),
                b[1].min(p[1]),
                b[2].max(p[0]),
                b[3].max(p[1]),
            ]
        },
    );
    let list_at = |offset: Point| {
        let mut list = DisplayList::new();
        list.push_rect(RectPrimitive::new(
            Rect::new(pt(60.0, 30.0), Size::new(10.0, 10.0)),
            Color::WHITE,
        ));
        list.push_path(primitive(&path, style, golden_cpu::PATH_INK).with_offset(offset));
        list
    };
    let (a, b) = (pt(2.0, 3.0), pt(30.25, 20.5));
    let before = r
        .render(&list_at(a), size, scale, BACKGROUND, None)
        .expect("render");
    let after = r
        .render(&list_at(b), size, scale, BACKGROUND, None)
        .expect("render");
    let damage = r.last_damage();
    assert_eq!(damage.full, None, "một path rời đổi: damage một phần");
    let full = PixelBox::full((after.width, after.height)).expect("đích");
    let mesh_box = |o: Point| {
        let [ox, oy] = offset_pixels(o, scale).map(|v| v as f32);
        crate::damage::quad_box(
            [
                bounds[0] + ox,
                bounds[1] + oy,
                bounds[2] - bounds[0],
                bounds[3] - bounds[1],
            ],
            full,
        )
        .expect("hộp")
    };
    let inside = |inner: PixelBox, outer: PixelBox| {
        outer.x0 <= inner.x0 && outer.y0 <= inner.y0 && inner.x1 <= outer.x1 && inner.y1 <= outer.y1
    };
    for (what, o) in [("chỗ cũ", a), ("chỗ mới", b)] {
        let want = mesh_box(o);
        assert!(
            damage.raw.iter().any(|&r| inside(want, r)),
            "{what}: hộp {want:?} phải nằm trong một hình damage: {:?}",
            damage.raw
        );
    }
    // Cận trên: hộp bao của hai hộp lưới và hộp hình chữ nhật (nới 3 px cho mép khử răng cưa của nó).
    let rect_box = PixelBox {
        x0: (60.0 * scale) as i64 - 3,
        y0: (30.0 * scale) as i64 - 3,
        x1: (70.0 * scale) as i64 + 3,
        y1: (40.0 * scale) as i64 + 3,
    };
    let hull = mesh_box(a).union(mesh_box(b)).union(rect_box);
    for &r in &damage.raw {
        assert!(inside(r, hull), "hình damage {r:?} ra ngoài {hull:?}");
    }
    // Mọi pixel đổi nằm trong damage.
    for y in 0..after.height {
        for x in 0..after.width {
            if before.pixel(x, y) != after.pixel(x, y) {
                let (x, y) = (i64::from(x), i64::from(y));
                assert!(
                    damage
                        .rects
                        .iter()
                        .any(|r| r.x0 <= x && x < r.x1 && r.y0 <= y && y < r.y1),
                    "pixel ({x}, {y}) đổi ngoài damage"
                );
            }
        }
    }
    assert!(before.rgba != after.rgba, "path phải có mực");
}

/// Hộp damage mà bộ vẽ báo cho path vẽ được (`Gpu::place_path` rồi `quad_box` với clip `clip`): hộp bao lưới của cache
/// (`min`/`max` của đỉnh, pixel vật lý, `offset = 0`) dịch theo `offset_pixels`, cùng phép tính số thực của bộ vẽ.
fn mesh_damage_box(
    path: &Path,
    style: PathStyle,
    scale: f32,
    offset: Point,
    clip: PixelBox,
) -> Option<PixelBox> {
    let mesh = mesh_of(path, style, scale);
    let [x0, y0, x1, y1] = mesh.positions.iter().fold(
        [
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ],
        |b, p| {
            [
                b[0].min(p[0]),
                b[1].min(p[1]),
                b[2].max(p[0]),
                b[3].max(p[1]),
            ]
        },
    );
    let o = offset_pixels(offset, scale);
    crate::damage::quad_box(
        [
            (f64::from(x0) + o[0]) as f32,
            (f64::from(y0) + o[1]) as f32,
            x1 - x0,
            y1 - y0,
        ],
        clip,
    )
}

/// Hai path nét (polyline hở, khác số điểm nên khác nội dung; hai lần `finish` nên khác số nhận dạng) của các test damage
/// path trong segment (b6): path cũ và path mới.
fn segment_paths() -> (Path, Path) {
    let open = |points: &[[f32; 2]]| {
        let mut b = PathBuilder::new();
        b.move_to(pt(points[0][0], points[0][1]));
        for p in &points[1..] {
            b.line_to(pt(p[0], p[1]));
        }
        b.finish().expect("path")
    };
    (
        open(&[[8.0, 8.0], [20.0, 20.0], [32.0, 8.0]]),
        open(&[[10.0, 14.0], [24.0, 26.0], [36.0, 12.0], [44.0, 22.0]]),
    )
}

/// Cảnh của các test damage path trong segment (WP-PATH 3.12, b6): hình chữ nhật rời ở gốc; segment khoá 1 chứa path (nét
/// `stroke`, màu `PATH_INK`, `offset` cho trước) và segment con khoá 10 giữ nguyên `Arc`; segment anh em khoá 2 (path tô)
/// giữ nguyên `Arc`. Path là lệnh rời duy nhất của mức segment khoá 1: mô hình damage so phần rời của một mức nguyên khối
/// (`damage.rs`), nên lệnh rời khác cùng mức sẽ nằm trong cùng hộp.
fn segment_path_scene(stroke: PathStyle) -> impl Fn(&Path, Point) -> DisplayList {
    let mut nested = DisplayList::new();
    nested.push_rect(RectPrimitive::new(
        Rect::new(pt(70.0, 4.0), Size::new(12.0, 8.0)),
        Color::rgb(0.8, 0.4, 0.1),
    ));
    let nested = Arc::new(nested);
    let mut sibling = DisplayList::new();
    sibling.push_path(PathPrimitive::fill(
        regular(6, 70.0, 44.0, 8.0),
        FillRule::NonZero,
        Color::rgb(0.2, 0.7, 0.4),
    ));
    let sibling = Arc::new(sibling);
    move |path: &Path, offset: Point| {
        let mut content = DisplayList::new();
        content.push_path(primitive(path, stroke, golden_cpu::PATH_INK).with_offset(offset));
        content.push_segment(SegmentPrimitive::new(SegmentKey(10), Arc::clone(&nested)));
        let mut list = DisplayList::new();
        list.push_rect(RectPrimitive::new(
            Rect::new(pt(40.0, 50.0), Size::new(10.0, 6.0)),
            Color::WHITE,
        ));
        list.push_segment(SegmentPrimitive::new(SegmentKey(1), content));
        list.push_segment(SegmentPrimitive::new(SegmentKey(2), Arc::clone(&sibling)));
        list
    }
}

/// Mọi pixel khác nhau giữa `before` và `after` nằm trong một hình của `damage.rects`.
fn changed_pixels_in_damage(before: &Image, after: &Image, damage: &crate::damage::Damage) {
    for y in 0..after.height {
        for x in 0..after.width {
            if before.pixel(x, y) != after.pixel(x, y) {
                let (x, y) = (i64::from(x), i64::from(y));
                assert!(
                    damage.rects.iter().any(|r| r.contains(x, y)),
                    "pixel ({x}, {y}) đổi ngoài damage"
                );
            }
        }
    }
}

/// WP-PATH 3.12 (b6): path đổi trong một segment chỉ làm bẩn hộp bao LƯỚI của nó ở chỗ cũ và chỗ mới. Hộp đó nở theo nét
/// (lớn hơn hẳn hộp điểm điều khiển: đột biến PA-19 đỏ ở đây). Damage trước gộp đúng bằng hai hộp đó: không cả segment
/// (segment con không đổi của nó không bị tính), không segment anh em có path không đổi, không phần rời của gốc, không
/// toàn khung; mọi pixel đổi nằm trong damage. Ca này đổi cả hình lẫn `offset`; ca chỉ đổi hình (PA-20) là
/// `path_geometry_alone_damages_old_and_new_mesh_bounds`.
#[test]
fn changed_path_in_segment_damages_only_its_bounds() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let scale = 1.5;
    let size = Size::new(96.0, 64.0);
    let stroke = PathStyle::Stroke(StrokeStyle::new(6.0).expect("style"));
    let (old, new) = segment_paths();
    let (old_offset, new_offset) = (pt(0.0, 0.0), pt(3.25, 2.5));
    let list_with = segment_path_scene(stroke);
    let before = r
        .render(&list_with(&old, old_offset), size, scale, BACKGROUND, None)
        .expect("render");
    let after = r
        .render(&list_with(&new, new_offset), size, scale, BACKGROUND, None)
        .expect("render");
    let damage = r.last_damage();
    assert_eq!(
        damage.full, None,
        "một path trong segment đổi: damage một phần"
    );
    let full = PixelBox::full((after.width, after.height)).expect("đích");
    let boxes = [(&old, old_offset), (&new, new_offset)]
        .map(|(path, offset)| mesh_damage_box(path, stroke, scale, offset, full).expect("hộp"));
    // Tiền đề của PA-19: hộp lưới chứa hẳn hộp điểm điều khiển (cùng `quad_box`), rộng hơn ít nhất 2 px mỗi phía (nét
    // rộng 6 dp ở scale 1,5; đầu nét `Butt` xiên nở ít nhất khoảng 1,9 dp).
    for ((path, offset), mesh) in [(&old, old_offset), (&new, new_offset)]
        .into_iter()
        .zip(boxes)
    {
        let [cx0, cy0, cx1, cy1] = path.control_bounds();
        let o = offset_pixels(offset, scale);
        let control = crate::damage::quad_box(
            [
                (f64::from(cx0 * scale) + o[0]) as f32,
                (f64::from(cy0 * scale) + o[1]) as f32,
                (cx1 - cx0) * scale,
                (cy1 - cy0) * scale,
            ],
            full,
        )
        .expect("hộp điểm điều khiển");
        assert!(
            mesh.x0 + 2 <= control.x0
                && mesh.y0 + 2 <= control.y0
                && control.x1 + 2 <= mesh.x1
                && control.y1 + 2 <= mesh.y1,
            "tiền đề: hộp lưới {mesh:?} phải nở theo nét quanh hộp điểm điều khiển {control:?}"
        );
    }
    let mut want = boxes.to_vec();
    want.sort_unstable();
    want.dedup();
    assert_eq!(want.len(), 2, "tiền đề: hai hộp khác nhau");
    assert_eq!(
        damage.raw, want,
        "damage trước gộp phải đúng bằng hộp lưới cũ và mới của path"
    );
    changed_pixels_in_damage(&before, &after, &damage);
    assert!(before.rgba != after.rgba, "path phải có mực");
}

/// WP-PATH 3.12 (b6, sửa sau review r1): cùng cảnh với `changed_path_in_segment_damages_only_its_bounds` nhưng CHỈ đổi
/// hình: `offset` (lẻ, 3,25; 2,5), kiểu nét và màu giữ nguyên, hai `Path` khác nội dung và khác số nhận dạng. Primitive
/// path chỉ còn khác nhau ở `Path`, nên damage chỉ thấy thay đổi qua phép so nội dung của `Path::eq`: đột biến PA-20 (coi
/// hai path khác số nhận dạng là bằng nhau mà không so đoạn) làm damage rỗng và test đỏ. Đòi: damage trước gộp (`raw`)
/// đúng bằng hộp lưới cũ và mới (không thêm hình nào); mọi pixel đổi nằm trong damage. Tiền đề không dùng `==` của `Path`
/// (để PA-20 không đỏ ở tiền đề thay vì ở damage): khác số nhận dạng và khác số đoạn.
#[test]
fn path_geometry_alone_damages_old_and_new_mesh_bounds() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let scale = 1.5;
    let size = Size::new(96.0, 64.0);
    let stroke = PathStyle::Stroke(StrokeStyle::new(6.0).expect("style"));
    let (old, new) = segment_paths();
    assert_ne!(old.id(), new.id(), "tiền đề: khác số nhận dạng");
    assert_ne!(
        old.segment_count(),
        new.segment_count(),
        "tiền đề: khác nội dung"
    );
    let offset = pt(3.25, 2.5);
    let list_with = segment_path_scene(stroke);
    let before = r
        .render(&list_with(&old, offset), size, scale, BACKGROUND, None)
        .expect("render");
    let after = r
        .render(&list_with(&new, offset), size, scale, BACKGROUND, None)
        .expect("render");
    let damage = r.last_damage();
    assert_eq!(damage.full, None, "chỉ đổi hình: damage một phần");
    let full = PixelBox::full((after.width, after.height)).expect("đích");
    let mut want = [&old, &new]
        .map(|path| mesh_damage_box(path, stroke, scale, offset, full).expect("hộp"))
        .to_vec();
    want.sort_unstable();
    want.dedup();
    assert_eq!(want.len(), 2, "tiền đề: hai hộp khác nhau");
    assert_eq!(
        damage.raw, want,
        "chỉ đổi hình: damage trước gộp phải đúng bằng hộp lưới cũ và mới của path"
    );
    changed_pixels_in_damage(&before, &after, &damage);
    assert!(before.rgba != after.rgba, "path phải có mực");
}

/// WP-PATH 3.12 (b6): path giữ nguyên (`clone` của cùng `Path`, cùng số nhận dạng) KHÔNG bao giờ bị so nội dung, kể cả khi
/// list và nội dung segment được dựng lại mỗi khung (`Arc` segment mới): bộ đếm chỉ test `content_compares` (số lần
/// `Path::eq` so các đoạn) bằng 0 từ khung 2, không có damage, và cache không tessellate lại (`path_cache_misses` 0, công
/// 0). Đối chứng (bộ đếm sống): dựng lại path CÙNG nội dung là `Path` mới (số nhận dạng mới), nên damage so nội dung (ít
/// nhất một lần mỗi path; vẫn không damage vì nội dung bằng nhau) và cache tessellate lại (khoá theo số nhận dạng, 3.4).
#[test]
fn unchanged_path_arc_skips_content_compare() {
    use crate::graphics::path::content_compares;
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let size = Size::new(96.0, 64.0);
    let scale = 1.25;
    // Path nhiều đoạn: so nội dung tốn O(số đoạn).
    let loose = || regular(240, 30.0, 30.0, 20.0);
    let inner = || regular(120, 70.0, 40.0, 12.0);
    let list_of = |a: &Path, b: &Path| {
        let mut content = DisplayList::new();
        content.push_path(PathPrimitive::stroke(
            b.clone(),
            StrokeStyle::new(2.0).expect("style"),
            Color::rgb(0.2, 0.7, 0.4),
        ));
        let mut list = DisplayList::new();
        list.push_path(PathPrimitive::fill(
            a.clone(),
            FillRule::NonZero,
            golden_cpu::PATH_INK,
        ));
        list.push_segment(SegmentPrimitive::new(SegmentKey(1), content));
        list
    };
    let (a, b) = (loose(), inner());
    content_compares::take();
    r.render(&list_of(&a, &b), size, scale, BACKGROUND, None)
        .expect("render");
    for frame in 1..4 {
        // List và nội dung segment mới mỗi khung; path là `clone` của cùng `Path`.
        r.render(&list_of(&a, &b), size, scale, BACKGROUND, None)
            .expect("render");
        let what = format!("khung {frame}");
        assert_eq!(
            content_compares::take(),
            0,
            "{what}: path giữ nguyên bị so nội dung"
        );
        let damage = r.last_damage();
        assert_eq!((damage.full, damage.px), (None, 0), "{what}: không damage");
        let c = r.gpu.path_counters();
        assert_eq!(
            (c.hits, c.misses, c.units),
            (2, 0, 0),
            "{what}: không tessellate lại"
        );
    }
    // Đối chứng: cùng nội dung, `Path` mới.
    let (a2, b2) = (loose(), inner());
    assert!(a2 == a && b2 == b, "tiền đề: cùng nội dung");
    content_compares::take();
    r.render(&list_of(&a2, &b2), size, scale, BACKGROUND, None)
        .expect("render");
    let compares = content_compares::take();
    assert!(
        compares >= 2,
        "đối chứng: path mới cùng nội dung phải được so nội dung, {compares} lần"
    );
    let damage = r.last_damage();
    assert_eq!(
        (damage.full, damage.px),
        (None, 0),
        "đối chứng: cùng nội dung, không damage"
    );
    let c = r.gpu.path_counters();
    assert_eq!((c.hits, c.misses), (0, 2), "đối chứng: khoá cache mới");
    println!("MEASURED path-content-compares unchanged=0 rebuilt={compares}");
}

// ------------------------------------------------------------------ công tối đa mỗi khung (3.5)

/// 40 đa giác 400 cạnh rời nhau, nằm trong đích 128 × 80 dp; mỗi lần gọi là `Path` mới (số nhận dạng mới).
fn heavy_list() -> DisplayList {
    heavy_paths(40)
}

/// `count` (≤ 40) đa giác đầu của [`heavy_list`], `Path` mới.
fn heavy_paths(count: usize) -> DisplayList {
    let mut list = DisplayList::new();
    for i in 0..count {
        let (cx, cy) = (8.0 + 16.0 * (i % 8) as f32, 8.0 + 16.0 * (i / 8) as f32);
        list.push_path(PathPrimitive::fill(
            regular(400, cx, cy, 6.0),
            FillRule::NonZero,
            Color::rgb(0.9, 0.6, 0.1),
        ));
    }
    list
}

const HEAVY_SIZE: Size = Size::new(128.0, 80.0);

/// Tổng công (đơn vị 3.5) của `list` ở `scale`, không ngân sách.
fn total_units(list: &DisplayList, scale: f32) -> u64 {
    path_units(list, scale).into_iter().sum()
}

/// Công (đơn vị 3.5) của từng path của `list` (toàn path) ở `scale`.
fn path_units(list: &DisplayList, scale: f32) -> Vec<u64> {
    list.iter()
        .map(|p| {
            let Primitive::Path(p) = p else {
                panic!("list toàn path")
            };
            let tolerance = effective_tolerance(p.path.pixel_extent(scale));
            let split = p
                .path
                .work_split(&p.style, scale, tolerance)
                .expect("split");
            split.check + split.lyon
        })
        .collect()
}

/// Số path của [`over_budget_list`]: cũng là `N` của I-P11 cho list này (mọi path trượt cache ở khung đầu).
const OVER_BUDGET_PATHS: usize = 4;

/// [`OVER_BUDGET_PATHS`] đa giác 10.000 cạnh rời nhau trong đích [`HEAVY_SIZE`], mỗi path vượt công của một khung: mỗi
/// khung chỉ path trượt đầu tiên (được miễn) chạy, nên hội tụ cần đúng `N` khung.
fn over_budget_list() -> DisplayList {
    let mut list = DisplayList::new();
    for i in 0..OVER_BUDGET_PATHS {
        list.push_path(PathPrimitive::fill(
            regular(10_000, 16.0 + 32.0 * i as f32, 40.0, 14.0),
            FillRule::NonZero,
            Color::rgb(0.9, 0.6, 0.1),
        ));
    }
    list
}

/// `OffscreenRenderer::render` không áp công tối đa mỗi khung: mọi path vẽ trong một lần, `paths_deferred = 0`. Móc
/// test bật ngân sách thì có path bị hoãn (chứng minh tập path đủ nặng).
#[test]
fn offscreen_ignores_the_frame_budget() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let list = heavy_list();
    assert!(
        total_units(&list, 1.0) > FRAME_TESSELLATION_UNITS,
        "tiền đề: tổng công phải vượt ngân sách khung"
    );
    let image = r
        .render(&list, HEAVY_SIZE, 1.0, BACKGROUND, None)
        .expect("render");
    let d = r.resource_stats().diagnostics;
    assert_eq!((d.paths_deferred, d.paths_dropped), (0, 0));
    assert_eq!(r.gpu.path_counters().misses, 40);
    let c = reference(&list, 1.0, Target::new(image.width, image.height)).compare(&pixels(&image));
    assert_exact("40 đa giác", &c);

    let mut budgeted = renderer().expect("adapter");
    budgeted.set_path_frame_budget(Some(FRAME_TESSELLATION_UNITS));
    budgeted
        .render(&heavy_list(), HEAVY_SIZE, 1.0, BACKGROUND, None)
        .expect("hoãn không phải lỗi");
    assert!(budgeted.resource_stats().diagnostics.paths_deferred > 0);
    assert!(budgeted.wants_path_frame(), "có path hoãn: xin khung tiếp");
}

/// App vẽ `list()` ở mỗi `RedrawRequested`, chỉ tự xin khung đầu. Ghi số khung và `Diagnostics` lúc bắt đầu mỗi khung.
/// Nhận `RedrawRequested` thứ `max_frames + 1` thì không vẽ, đặt `overrun` và `exit`: vòng lặp headless dừng ngay tại khung
/// vượt cận thay vì chạy tới `duration` (hay tới watchdog của test).
struct Draws<F: FnMut() -> DisplayList> {
    list: F,
    log: Arc<Mutex<Vec<crate::Diagnostics>>>,
    max_frames: usize,
    overrun: Arc<AtomicBool>,
}

impl<F: FnMut() -> DisplayList> App for Draws<F> {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::Resized { .. } => ctx.request_redraw(),
            PlatformEvent::RedrawRequested => {
                let mut log = self.log.lock().unwrap();
                if log.len() == self.max_frames {
                    self.overrun.store(true, Ordering::Relaxed);
                    ctx.exit();
                    return;
                }
                log.push(ctx.resource_stats().diagnostics);
                drop(log);
                ctx.draw((self.list)());
            }
            _ => {}
        }
    }
}

/// Chạy headless ảo (adapter phần mềm, `scale`) với app vẽ `list()`; trả ảnh mọi khung và `Diagnostics` đầu mỗi khung.
/// Cận `max_frames` kiểm NGAY trong lúc chạy: có yêu cầu vẽ khung thứ `max_frames + 1` thì dừng vòng lặp ở khung đó rồi
/// panic với thông điệp rõ, để van redraw không dừng báo lỗi gọn thay vì chờ watchdog abort cả tiến trình test.
fn run_headless(
    scale: f32,
    size: Size,
    max_frames: usize,
    list: impl FnMut() -> DisplayList,
) -> Option<(Vec<Image>, Vec<crate::Diagnostics>)> {
    let log = Arc::new(Mutex::new(Vec::new()));
    let overrun = Arc::new(AtomicBool::new(false));
    let app = Draws {
        list,
        log: log.clone(),
        max_frames,
        overrun: overrun.clone(),
    };
    let config = HeadlessConfig::new(size)
        .with_scale_factor(scale)
        .with_time(TimeMode::Virtual)
        .with_duration(Some(Duration::from_secs(10)))
        .with_prefer_software(true);
    let mut images = Vec::new();
    match crate::headless::run(config, app, |image| images.push(image.clone())) {
        Ok(()) => {}
        Err(e @ Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
            eprintln!("SKIPPED: {e}");
            return None;
        }
        Err(e) => panic!("{e}"),
    }
    assert!(
        !overrun.load(Ordering::Relaxed),
        "có yêu cầu vẽ khung thứ {}: vượt cận {max_frames} khung, đã dừng vòng lặp headless tại khung đó",
        max_frames + 1
    );
    let log = log.lock().unwrap().clone();
    Some((images, log))
}

#[test]
fn path_in_headless_matches_offscreen() {
    let _watchdog = crate::gpu::test_watchdog();
    let scale = 1.25;
    let Some((images, _)) = run_headless(scale, GOLDEN_SIZE, 1, golden_list) else {
        return;
    };
    assert_eq!(images.len(), 1, "sáu ô nhẹ: một khung, không hoãn");
    let Some(mut r) = renderer() else { return };
    let offscreen = r
        .render(&golden_list(), GOLDEN_SIZE, scale, BACKGROUND, None)
        .expect("render");
    // Headless xoá bằng đen: so phần mực bằng tham chiếu trên nền đen, rồi so với offscreen cùng nền.
    let black = r
        .render(&golden_list(), GOLDEN_SIZE, scale, Color::BLACK, None)
        .expect("render");
    assert_eq!(images[0].rgba, black.rgba, "headless = offscreen từng byte");
    let c = path_ref::golden_cells(scale, Mode::Aliased).compare(&pixels(&offscreen));
    assert_exact("offscreen", &c);
}

/// Headless đặt công tối đa mỗi khung: path nặng bị hoãn và bộ vẽ tự xin khung tiếp tới khi đủ, trong tối đa `N` khung
/// KỂ CẢ khung đầu (`N` = số path trượt cache ở khung đầu, I-P11); ảnh cuối = offscreen không ngân sách. Mỗi path của
/// fixture vượt công của một khung nên hội tụ cần đúng `N` khung: van xin thừa một khung là vượt cận (Codex pathb3-r2 mục 3).
#[test]
fn deferred_paths_appear_within_the_bound() {
    let _watchdog = crate::gpu::test_watchdog();
    let list = over_budget_list();
    let units = path_units(&list, 1.0);
    assert!(
        units.iter().all(|&u| u > FRAME_TESSELLATION_UNITS),
        "tiền đề: mỗi path vượt công của khung: {units:?}"
    );
    let shared = list.clone();
    let Some((images, log)) =
        run_headless(1.0, HEAVY_SIZE, OVER_BUDGET_PATHS, move || shared.clone())
    else {
        return;
    };
    assert!(
        images.len() >= 2,
        "khung đầu phải hoãn path và tự xin khung tiếp: {} khung",
        images.len()
    );
    assert!(
        images.len() <= OVER_BUDGET_PATHS,
        "tối đa N = {OVER_BUDGET_PATHS} khung kể cả khung đầu: {} khung",
        images.len()
    );
    // `Diagnostics` đầu khung 2 = sau khung 1: có path hoãn.
    assert!(log[1].paths_deferred > 0, "{:?}", log[1]);
    let Some(mut r) = renderer() else { return };
    let want = r
        .render(&list, HEAVY_SIZE, 1.0, Color::BLACK, None)
        .expect("render");
    assert_eq!(
        images.last().expect("khung").rgba,
        want.rgba,
        "khung cuối đủ mọi path"
    );
    assert_ne!(images[0].rgba, want.rgba, "khung đầu thiếu path hoãn");
}

/// Codex pathb3-r2 mục 1: app đổi list ở khung tự xin (cùng scale, cùng cỡ đích). List A hoãn đúng 1 path; list B (40
/// path mới) cần nhiều khung. Van mở chuỗi mới cho B nên B được tự xin tới hội tụ trong tối đa `N` khung kể từ khung đầu
/// của B (`N` = 40 path trượt cache ở khung đó); ảnh cuối = offscreen không ngân sách của B.
#[test]
fn a_new_list_on_a_requested_frame_is_drawn_to_completion() {
    let _watchdog = crate::gpu::test_watchdog();
    // Số path nặng chạy trong một khung có ngân sách: cùng công, cùng scale với headless.
    let Some(mut budgeted) = renderer() else {
        return;
    };
    budgeted.set_path_frame_budget(Some(FRAME_TESSELLATION_UNITS));
    budgeted
        .render(&heavy_list(), HEAVY_SIZE, 1.0, BACKGROUND, None)
        .expect("hoãn không phải lỗi");
    let deferred = budgeted.resource_stats().diagnostics.paths_deferred as usize;
    assert!(deferred > 0, "tiền đề: 40 path phải vượt công của khung");
    let per_frame = 40 - deferred;
    // A: đủ path để hoãn đúng 1 (mọi path cùng công).
    let a = heavy_paths(per_frame + 1);
    let b = heavy_list();
    let shared = b.clone();
    let mut calls = 0;
    let Some((images, log)) = run_headless(1.0, HEAVY_SIZE, 1 + 40, move || {
        calls += 1;
        if calls == 1 {
            a.clone()
        } else {
            shared.clone()
        }
    }) else {
        return;
    };
    assert!(log.len() >= 2, "{} khung", images.len());
    assert_eq!(log[1].paths_deferred, 1, "A hoãn đúng 1 path: {:?}", log[1]);
    // Khung 1 là A; B bắt đầu ở khung 2 và có tối đa 40 khung.
    assert!(
        (3..=1 + 40).contains(&images.len()),
        "B phải được tự xin tới hội tụ trong 40 khung: {} khung",
        images.len()
    );
    let want = unbudgeted_render(&b);
    assert_eq!(
        images.last().expect("khung").rgba,
        want.rgba,
        "khung cuối đủ mọi path của B"
    );
}

/// Ảnh offscreen không ngân sách khung của `list` (cỡ [`HEAVY_SIZE`], scale 1) trên nền đen như headless.
fn unbudgeted_render(list: &DisplayList) -> Image {
    let mut r = renderer().expect("adapter");
    r.render(list, HEAVY_SIZE, 1.0, Color::BLACK, None)
        .expect("render")
}

/// Không hội tụ được (mỗi khung là các `Path` mới, nên list đổi mọi khung): bộ vẽ tự xin khung, mở lại chuỗi tối đa
/// `MAX_CHAIN_RESTARTS` lần (list đổi, Codex pathb3-r2 mục 1), rồi chuỗi cuối dừng sau tối đa số path hoãn ở khung đầu của nó
/// (I-P11, van redraw), dù vẫn còn path hoãn.
#[test]
fn self_requested_redraws_stop_within_the_bound() {
    let _watchdog = crate::gpu::test_watchdog();
    let restarts = MAX_CHAIN_RESTARTS as usize;
    // Cận tĩnh kiểm trong lúc chạy (`d` ≤ 40 path của `heavy_list`): van không dừng thì đỏ tại khung vượt cận.
    let Some((images, log)) = run_headless(1.0, HEAVY_SIZE, 1 + restarts + 40, heavy_list) else {
        return;
    };
    // `log[i]` là `Diagnostics` (cộng dồn) đầu khung `i + 1`: số path hoãn của khung `i` là hiệu hai mục liền nhau.
    assert!(
        log.len() > restarts + 1,
        "mỗi khung hoãn path: van phải mở đủ chuỗi: {} khung",
        images.len()
    );
    let deferred = |i: usize| log[i].paths_deferred - log[i - 1].paths_deferred;
    let first = deferred(1);
    assert!(first > 0);
    // Chuỗi cuối bắt đầu ở khung `1 + MAX_CHAIN_RESTARTS`; mọi chuỗi trước xin đúng một khung.
    let last_head = deferred(restarts + 1);
    let bound = 1 + restarts as u64 + last_head;
    assert!(
        images.len() as u64 <= bound,
        "{} khung, cận 1 + {restarts} + {last_head}",
        images.len()
    );
    assert!(
        images.len() as u64 > 1 + first,
        "list đổi mở chuỗi mới: {} khung, khung đầu hoãn {first}",
        images.len()
    );
    let last = log.last().expect("log");
    assert!(
        last.paths_deferred > first,
        "vẫn còn path hoãn ở các khung sau: {last:?}"
    );
}

// ------------------------------------------------------------------ b7: ngẫu nhiên GPU và oracle CPU (6.4)

mod random {
    //! Ngẫu nhiên GPU của path (WP-PATH b7, `changes/WP-PATH.md` 6.4, 6.1, 3.14, 3.15): bộ sinh tất định, Oracle 1 và bộ
    //! đếm trong khung trên GPU, Oracle 2 và Oracle 4 trên CPU. Đặt trong thư viện vì Oracle 1 cần lưới của cache
    //! (`Path::fill_mesh`/`stroke_mesh`, `pub(crate)`) và tham chiếu `cfg(test)` (`graphics::path_ref`): test tích hợp ở
    //! `tests/offscreen/` không thấy chúng. Phần chỉ cần API công khai (Oracle 3 ngoài miền) nằm ở
    //! `tests/offscreen/path_random.rs`.
    //!
    //! **Bộ sinh** (hạt giống [`SEED`]; mỗi ca có hạt riêng theo scale và chỉ số nên tái hiện được một mình): đa giác sao
    //! `{n/k}` tự cắt; lỗ lồng hai chiều (đa giác hay vòng Bézier); chuỗi Bézier bậc 2/3; đoạn độ dài 0, điểm lặp, gập
    //! ngược thẳng hàng, đường con một điểm xen kẽ; hình nhỏ hơn 1 px; đa giác và polyline; nét 0,1–40 dp, mọi
    //! `LineJoin`/`LineCap`, miter limit 1–50; `offset` lẻ; clip lồng 1–3 mức; màu đặc (đục và alpha) và gradient tuyến
    //! tính/xuyên tâm; toạ độ đặt giữa hai nút snap; cụm 100–250 lớp alpha nhỏ; lớp có trường `StrokeStyle` công khai gán
    //! NaN/∞/âm/0 hay `offset` tràn (phải bị bỏ và đếm). Toạ độ tới `MAX_PATH_COORD` với scale đẩy tới `MAX_PIXEL_COORD` (ca
    //! `InvalidPath` có đếm) ở `tests/offscreen/path_random.rs`, vì chúng cần scale > 10 hay đích riêng.
    //!
    //! **Oracle 1** (G-1/G-2/G-4 của 6.1): mỗi scale 500 ca, 8 ca mỗi `render` (ô 32 dp), vẽ ở `Msaa::Off` (so tham chiếu 1
    //! mẫu) và `Msaa::X4` (so tham chiếu 4 mẫu), [`AUTO_RENDERS`] lần vẽ đầu cũng ở `Msaa::Auto`. Tham chiếu là
    //! `path_ref::Frame` của cùng lưới, vẽ cả khung theo thứ tự list (nét tràn sang ô khác không làm sai phép so). Loại:
    //! pixel có mẫu không chắc (3.14), pixel gần điểm gián đoạn của gradient (G-4), và ở 4 mẫu trên adapter lọt scissor
    //! (phép dò `KnownLeak`, WP-MSAA 3.9) hàng kề trên, cột kề trái của scissor của ca có clip; mọi loại đều đếm. In tỉ lệ
    //! loại gộp, tỉ lệ lớn nhất của một ca và số pixel chỉ qua nhờ khoảng trộn. Không khẳng định gì về cách bộ raster làm
    //! tròn ngoài mẫu chuẩn (tiền đề 3.14 dò trên chính device trước khi so).
    //!
    //! **Cắt theo khối cắt** (3.14, b7 fix1): trước khi so, phép dò [`leaving::clipping_on`] vẽ tam giác có đỉnh ngoài đích
    //! trên chính device và chọn mô hình tham chiếu khớp (`path_ref::Clipping`): llvmpipe cắt tam giác theo viewport rồi
    //! snap đỉnh mới, nên tham chiếu cắt như vậy. Không có ngoại lệ theo adapter: mọi pixel ngoài dung sai đều đỏ (G-1/G-2).
    //!
    //! **Oracle 3** (3.15) trong khung: mỗi `render` cộng `paths_dropped` đúng số lớp sai của list, các bộ đếm khác 0.
    //!
    //! **Oracle 2 và 4** (CPU, cùng bộ sinh, `offset = 0`): số vòng quấn và khoảng cách tới đường tâm làm phẳng ở `τ_o`
    //! theo đúng khoảng an toàn của 6.4; lưới tô bội ≤ 1; lưới nét: in phần trăm mẫu bội > 1.
    //!
    //! Tái hiện một ca: `MACON_PATH_RANDOM_CASE=<scale>:<ca>` (scale là chỉ số trong `golden_cpu::SCALES`) chỉ vẽ ca đó, ở
    //! đúng ô và đích của nó; test in lệnh đầy đủ khi đỏ.

    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::f64::consts::TAU;
    use std::sync::{LazyLock, Mutex};

    use super::*;
    use crate::display_list::{ClipGroup, ClipShape};
    use crate::gpu::MSAA_SAMPLES;
    use crate::gpu::msaa_probe_tests::sample_positions_on;
    use crate::gpu::msaa_probe_tests::scissor_probe::Verdict;
    use crate::graphics::gradient::{Paint, RadialGradient};
    use crate::graphics::path::{LineCap, LineJoin};
    use crate::offscreen::msaa_budget_tests::START;
    use crate::offscreen::msaa_tests::probe;

    mod leaving;

    /// Hạt giống của bộ sinh (in ở đầu mỗi test và trong mọi thông báo đỏ).
    pub(super) const SEED: u64 = 0x5eed_b007_0064_2000;
    /// Số ca mỗi scale (4 scale × 500 = 2.000 ca, mỗi ca vẽ ở `Off` và ở `X4`).
    const CASES_PER_SCALE: usize = 500;
    /// Cạnh ô của một ca (dp).
    const TILE: f32 = 32.0;
    /// Lề trong ô của điểm sinh ra (dp).
    const MARGIN: f64 = 3.0;
    const COLS: usize = 4;
    const ROWS: usize = 2;
    /// Số ca mỗi `render` (một bit mỗi ca trong mặt nạ chủ pixel `u8`).
    const PER_RENDER: usize = COLS * ROWS;
    const CANVAS: Size = Size::new(TILE * COLS as f32, TILE * ROWS as f32);
    /// Số lần vẽ đầu của mỗi scale cũng vẽ ở `Msaa::Auto` (tập con: 64 ca mỗi scale).
    const AUTO_RENDERS: usize = 8;
    /// `τ_o` của Oracle 2 (6.4), px.
    const ORACLE_TOLERANCE: f64 = 0.01;
    /// Số mẫu Oracle 2 bốc ngẫu nhiên mỗi lưới (80 % ở 4 mẫu chuẩn, 20 % ở tâm).
    const ORACLE_SAMPLES: usize = 300;
    /// Biến môi trường chọn một ca: `<chỉ số scale>:<chỉ số ca>`, vd. `2:317`.
    const ONLY_ENV: &str = "MACON_PATH_RANDOM_CASE";
    /// Phần trăm ca tối thiểu có pixel mực được so ở mỗi chế độ (chặn test xanh vì không vẽ gì).
    const MIN_INKED_PERCENT: usize = 85;
    /// Mỗi `CLUSTER_EVERY` ca có một cụm lớp mờ (ca có chỉ số `≡ 25`): mỗi bản sao là một lần `Frame::draw` cả khung, phần
    /// tốn nhất của tham chiếu.
    const CLUSTER_EVERY: usize = 100;
    /// Số lớp của một cụm.
    const CLUSTER_COPIES: std::ops::RangeInclusive<usize> = 100..=250;
    /// Số dòng chi tiết tối đa khi đỏ.
    const DETAIL_LINES: usize = 60;
    /// Số pixel đỏ tối đa được phân loại (khoảng cách tới cạnh biên, đắt) mỗi scale; pixel đỏ sau đó vẫn đỏ, chỉ không phân
    /// loại. Giữ test đỏ nhanh (dưới hạn watchdog, có thông báo) khi lỗi thô làm đỏ hàng trăm nghìn pixel; lượt xanh có 0
    /// pixel đỏ.
    const CLASSIFY_LIMIT: usize = 2_000;
    /// Số pixel đỏ tối đa được in chi tiết ([`dump`], đắt: dựng lại ảnh, khoảng trộn, độ phủ và cạnh của mọi lớp) khi chạy
    /// một ca ([`ONLY_ENV`]); pixel đỏ sau đó vẫn đỏ và vẫn được phân loại trong [`CLASSIFY_LIMIT`].
    const DUMP_LIMIT: usize = 20;

    /// PRNG tất định (xorshift64*), như các test ngẫu nhiên khác của crate.
    #[derive(Debug, Clone)]
    struct Rng(u64);

    impl Rng {
        fn new(seed: u64) -> Self {
            let mut rng = Self(seed | 1);
            for _ in 0..4 {
                rng.next();
            }
            rng
        }

        fn next(&mut self) -> u64 {
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
        }

        fn unit(&mut self) -> f64 {
            (self.next() >> 11) as f64 / (1_u64 << 53) as f64
        }

        fn range(&mut self, lo: f64, hi: f64) -> f64 {
            lo + (hi - lo) * self.unit()
        }

        fn below(&mut self, n: usize) -> usize {
            (self.next() % n as u64) as usize
        }

        fn chance(&mut self, p: f64) -> bool {
            self.unit() < p
        }
    }

    /// Hạt riêng của ca `index` ở scale thứ `scale_index`.
    fn case_seed(scale_index: usize, index: usize) -> u64 {
        SEED ^ ((scale_index as u64 + 1) << 48)
            ^ (index as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15)
    }

    /// Đoạn của bộ sinh (dp, `f32` như `Point`), giữ riêng để Oracle 2 không đọc lại lyon.
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Seg {
        Move([f32; 2]),
        Line([f32; 2]),
        Quad([f32; 2], [f32; 2]),
        Cubic([f32; 2], [f32; 2], [f32; 2]),
        Close,
    }

    impl Seg {
        fn map(self, f: impl Fn([f32; 2]) -> [f32; 2]) -> Self {
            match self {
                Seg::Move(p) => Seg::Move(f(p)),
                Seg::Line(p) => Seg::Line(f(p)),
                Seg::Quad(c, p) => Seg::Quad(f(c), f(p)),
                Seg::Cubic(c1, c2, p) => Seg::Cubic(f(c1), f(c2), f(p)),
                Seg::Close => Seg::Close,
            }
        }
    }

    fn build(segs: &[Seg]) -> Option<Path> {
        let p = |v: [f32; 2]| pt(v[0], v[1]);
        let mut b = PathBuilder::new();
        for s in segs {
            match *s {
                Seg::Move(a) => b.move_to(p(a)),
                Seg::Line(a) => b.line_to(p(a)),
                Seg::Quad(c, a) => b.quad_to(p(c), p(a)),
                Seg::Cubic(c1, c2, a) => b.cubic_to(p(c1), p(c2), p(a)),
                Seg::Close => b.close(),
            };
        }
        b.finish().ok()
    }

    /// Loại hình của bộ sinh (6.4).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Kind {
        Star,
        Holes,
        Bezier,
        Degenerate,
        Tiny,
        Polygon,
        Polyline,
        /// Cụm 100–250 lớp alpha nhỏ của cùng một hình.
        Cluster,
    }

    const SHAPES: [Kind; 7] = [
        Kind::Star,
        Kind::Holes,
        Kind::Bezier,
        Kind::Degenerate,
        Kind::Tiny,
        Kind::Polygon,
        Kind::Polyline,
    ];

    /// Một lớp path của ca.
    #[derive(Debug, Clone)]
    struct Layer {
        segs: Vec<Seg>,
        path: Path,
        style: PathStyle,
        color: Color,
        paint: Option<Paint>,
        offset: Point,
        /// Số lần vẽ liên tiếp (cụm lớp mờ: 100–250; còn lại 1).
        copies: usize,
        /// `false`: trường `StrokeStyle` hay `offset` bị gán giá trị sai: bộ vẽ phải bỏ và đếm `paths_dropped` (3.15),
        /// tham chiếu không vẽ.
        valid: bool,
    }

    impl Layer {
        fn primitive(&self) -> PathPrimitive {
            let base =
                super::primitive(&self.path, self.style, self.color).with_offset(self.offset);
            match &self.paint {
                Some(paint) => base.with_paint(paint.clone()),
                None => base,
            }
        }

        fn round(&self) -> bool {
            matches!(self.style, PathStyle::Stroke(s) if s.join == LineJoin::Round && s.cap == LineCap::Round)
        }

        fn curved(&self) -> bool {
            self.segs
                .iter()
                .any(|s| matches!(s, Seg::Quad(..) | Seg::Cubic(..)))
        }
    }

    /// Một ca: các lớp (vẽ theo thứ tự), chuỗi clip lồng (ngoài → trong, dp; rỗng = không clip) và nhãn tính năng (cho
    /// test phủ của bộ sinh).
    #[derive(Debug, Clone)]
    struct Case {
        scale_index: usize,
        index: usize,
        kind: Kind,
        layers: Vec<Layer>,
        clips: Vec<Rect>,
        tags: Vec<&'static str>,
    }

    impl Case {
        fn slot(&self) -> usize {
            self.index % PER_RENDER
        }

        /// Số lớp bộ vẽ phải bỏ và đếm.
        fn invalid_layers(&self) -> u64 {
            self.layers.iter().filter(|l| !l.valid).count() as u64
        }

        /// Mô tả đầy đủ (không có số nhận dạng của `Path`): đủ để dựng lại ca.
        fn describe(&self) -> String {
            let layers: Vec<String> = self
                .layers
                .iter()
                .map(|l| {
                    format!(
                        "{{segs {:?}, style {:?}, color {:?}, paint {:?}, offset {:?}, copies {}, valid {}}}",
                        l.segs, l.style, l.color, l.paint, l.offset, l.copies, l.valid
                    )
                })
                .collect();
            format!(
                "ca {} scale {} ({:?}), clip {:?}, lớp [{}]",
                self.index,
                golden_cpu::SCALES[self.scale_index].1,
                self.kind,
                self.clips,
                layers.join(", ")
            )
        }
    }

    /// Gốc (dp) của ô của ca `index`.
    fn slot_origin(index: usize) -> [f64; 2] {
        let slot = index % PER_RENDER;
        [
            (slot % COLS) as f64 * f64::from(TILE),
            (slot / COLS) as f64 * f64::from(TILE),
        ]
    }

    /// Bút dựng đoạn trong một ô: toạ độ trong ô (dp, `f64`) đổi sang toạ độ đích `f32`.
    struct Pen {
        origin: [f64; 2],
        segs: Vec<Seg>,
    }

    impl Pen {
        fn at(&self, p: [f64; 2]) -> [f32; 2] {
            [
                (self.origin[0] + p[0]) as f32,
                (self.origin[1] + p[1]) as f32,
            ]
        }
        fn move_to(&mut self, p: [f64; 2]) {
            let p = self.at(p);
            self.segs.push(Seg::Move(p));
        }
        fn line_to(&mut self, p: [f64; 2]) {
            let p = self.at(p);
            self.segs.push(Seg::Line(p));
        }
        fn quad_to(&mut self, c: [f64; 2], p: [f64; 2]) {
            let (c, p) = (self.at(c), self.at(p));
            self.segs.push(Seg::Quad(c, p));
        }
        fn cubic_to(&mut self, c1: [f64; 2], c2: [f64; 2], p: [f64; 2]) {
            let (c1, c2, p) = (self.at(c1), self.at(c2), self.at(p));
            self.segs.push(Seg::Cubic(c1, c2, p));
        }
        fn close(&mut self) {
            self.segs.push(Seg::Close);
        }
    }

    /// Điểm ngẫu nhiên trong ô; `lattice`: làm tròn về bội 0,5 dp (mẫu dễ nằm đúng trên cạnh).
    fn local_point(rng: &mut Rng, lattice: bool) -> [f64; 2] {
        let hi = f64::from(TILE) - MARGIN;
        let p = [rng.range(MARGIN, hi), rng.range(MARGIN, hi)];
        if lattice {
            p.map(|v| (v * 2.0).round() / 2.0)
        } else {
            p
        }
    }

    fn lerp(a: [f64; 2], b: [f64; 2], t: f64) -> [f64; 2] {
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    }

    /// Hình ngẫu nhiên loại `kind` vào `pen`; ghi nhãn tính năng vào `tags`.
    fn random_shape(
        rng: &mut Rng,
        kind: Kind,
        scale: f32,
        pen: &mut Pen,
        tags: &mut Vec<&'static str>,
    ) {
        let lattice = rng.chance(0.3);
        if lattice {
            tags.push("lattice");
        }
        let c = f64::from(TILE) / 2.0;
        match kind {
            Kind::Star | Kind::Cluster => {
                let n = 5 + rng.below(9);
                let k = 2 + rng.below(((n - 1) / 2 - 1).max(1));
                let r = rng.range(6.0, c - MARGIN);
                let (cx, cy) = (c + rng.range(-1.5, 1.5), c + rng.range(-1.5, 1.5));
                let a0 = rng.range(0.0, TAU);
                for i in 0..n {
                    let a = a0 + TAU * ((i * k) % n) as f64 / n as f64;
                    let p = [cx + r * a.cos(), cy + r * a.sin()];
                    if i == 0 {
                        pen.move_to(p)
                    } else {
                        pen.line_to(p)
                    }
                }
                pen.close();
                tags.push("star");
            }
            Kind::Holes => {
                let rings = 2 + rng.below(2);
                let mut dirs = [false; 2];
                for j in 0..rings {
                    let r = (c - MARGIN) * (1.0 - 0.3 * j as f64);
                    let forward = rng.chance(0.5);
                    dirs[usize::from(forward)] = true;
                    let dir = if forward { 1.0 } else { -1.0 };
                    let a0 = rng.range(0.0, TAU);
                    let at = |a: f64| [c + r * a.cos(), c + r * a.sin()];
                    if rng.chance(0.3) {
                        // Vòng bốn cung Bézier bậc 3 xấp xỉ tròn.
                        let kappa = 0.552_284_75 * r * dir;
                        let tangent = |a: f64| [-a.sin(), a.cos()];
                        pen.move_to(at(a0));
                        for i in 0..4 {
                            let (a, b) = (
                                a0 + dir * TAU * i as f64 / 4.0,
                                a0 + dir * TAU * (i + 1) as f64 / 4.0,
                            );
                            let (ta, tb) = (tangent(a), tangent(b));
                            let (pa, pb) = (at(a), at(b));
                            pen.cubic_to(
                                [pa[0] + kappa * ta[0], pa[1] + kappa * ta[1]],
                                [pb[0] - kappa * tb[0], pb[1] - kappa * tb[1]],
                                pb,
                            );
                        }
                        tags.push("cubic");
                    } else {
                        let sides = 3 + rng.below(4);
                        for i in 0..sides {
                            let p = at(a0 + dir * TAU * i as f64 / sides as f64);
                            if i == 0 {
                                pen.move_to(p)
                            } else {
                                pen.line_to(p)
                            }
                        }
                    }
                    pen.close();
                }
                tags.push("holes");
                if dirs == [true, true] {
                    tags.push("holes-both-directions");
                }
            }
            Kind::Bezier => {
                pen.move_to(local_point(rng, lattice));
                for _ in 0..2 + rng.below(4) {
                    let p = local_point(rng, lattice);
                    if rng.chance(0.5) {
                        pen.quad_to(local_point(rng, lattice), p);
                        tags.push("quad");
                    } else {
                        let c1 = local_point(rng, lattice);
                        pen.cubic_to(c1, local_point(rng, lattice), p);
                        tags.push("cubic");
                    }
                }
                if rng.chance(0.5) {
                    pen.close();
                }
            }
            Kind::Degenerate => {
                let mut last = local_point(rng, lattice);
                pen.move_to(last);
                for _ in 0..4 + rng.below(6) {
                    let q = local_point(rng, lattice);
                    match rng.below(6) {
                        0 => {
                            pen.line_to(last);
                            tags.push("zero-length");
                        }
                        1 => {
                            pen.line_to(q);
                            pen.line_to(q);
                            last = q;
                            tags.push("repeated-point");
                        }
                        2 => {
                            pen.line_to(q);
                            pen.line_to(last);
                            tags.push("fold-back");
                        }
                        3 => {
                            let mid = lerp(last, q, rng.range(0.3, 0.7));
                            pen.line_to(q);
                            pen.line_to(mid);
                            last = mid;
                            tags.push("collinear-fold-back");
                        }
                        4 => {
                            pen.move_to(q);
                            if rng.chance(0.5) {
                                pen.line_to(q);
                            }
                            last = local_point(rng, lattice);
                            pen.move_to(last);
                            tags.push("single-point-subpath");
                        }
                        _ => {
                            pen.quad_to(local_point(rng, lattice), q);
                            last = q;
                            tags.push("quad");
                        }
                    }
                }
                if rng.chance(0.3) {
                    pen.close();
                }
            }
            Kind::Tiny => {
                // Cạnh dưới 1 px ở scale của ca.
                let size = rng.range(0.2, 0.95) / f64::from(scale);
                let o = local_point(rng, false);
                let tiny =
                    |rng: &mut Rng| [o[0] + rng.range(0.0, size), o[1] + rng.range(0.0, size)];
                pen.move_to(tiny(rng));
                for _ in 0..2 + rng.below(3) {
                    if rng.chance(0.3) {
                        let c1 = tiny(rng);
                        pen.quad_to(c1, tiny(rng));
                    } else {
                        pen.line_to(tiny(rng));
                    }
                }
                pen.close();
                tags.push("tiny");
            }
            Kind::Polygon => {
                pen.move_to(local_point(rng, lattice));
                for _ in 0..2 + rng.below(10) {
                    pen.line_to(local_point(rng, lattice));
                }
                pen.close();
                tags.push("polygon");
            }
            Kind::Polyline => {
                pen.move_to(local_point(rng, lattice));
                for _ in 0..1 + rng.below(7) {
                    pen.line_to(local_point(rng, lattice));
                }
                tags.push("polyline");
            }
        }
    }

    /// Toạ độ dp mà `toạ độ × scale` (`f32`, như `Path::prepare`) rơi sát điểm giữa hai nút snap 1/256 px.
    fn half_node(v: f32, scale: f32) -> f32 {
        let nodes = (f64::from(v * scale) * 256.0).floor();
        ((nodes + 0.5) / 256.0 / f64::from(scale)) as f32
    }

    /// Kiểu nét ngẫu nhiên (nhãn tính năng tính lại từ lớp cuối cùng, [`layer_features`]).
    fn random_stroke(rng: &mut Rng) -> Option<StrokeStyle> {
        let width = if rng.chance(0.1) {
            rng.range(12.0, 40.0)
        } else if rng.chance(0.25) {
            rng.range(0.1, 1.0)
        } else {
            rng.range(1.0, 12.0)
        };
        let (join, cap) = if rng.chance(0.3) {
            (LineJoin::Round, LineCap::Round)
        } else {
            (
                [LineJoin::Miter, LineJoin::Round, LineJoin::Bevel][rng.below(3)],
                [LineCap::Butt, LineCap::Round, LineCap::Square][rng.below(3)],
            )
        };
        let miter = rng.range(1.0, 50.0);
        StrokeStyle::new(width as f32)
            .ok()?
            .with_join(join)
            .with_cap(cap)
            .with_miter_limit(miter as f32)
            .ok()
    }

    fn random_color(rng: &mut Rng, alpha: f64) -> Color {
        Color::new(
            rng.unit() as f32,
            rng.unit() as f32,
            rng.unit() as f32,
            alpha as f32,
        )
    }

    /// Gradient ngẫu nhiên quanh ô (hệ của path, dp): 2–4 stop trên lưới 0,25 (stop trùng offset là chuyển cứng), alpha
    /// ngẫu nhiên ở 40 % stop, mọi `Spread`. `None` khi constructor từ chối: bộ sinh sinh lại cả ca, không để lớp đã chọn
    /// gradient rơi về màu đặc.
    fn random_gradient(rng: &mut Rng, origin: [f64; 2]) -> Option<Paint> {
        let mut offsets: Vec<f32> = (0..2 + rng.below(3))
            .map(|_| rng.below(5) as f32 / 4.0)
            .collect();
        offsets.sort_by(f32::total_cmp);
        let stops: Vec<GradientStop> = offsets
            .into_iter()
            .map(|o| {
                let alpha = if rng.chance(0.4) {
                    rng.range(0.2, 1.0)
                } else {
                    1.0
                };
                GradientStop::new(o, random_color(rng, alpha))
            })
            .collect();
        let spread = [Spread::Clamp, Spread::Repeat, Spread::Reflect][rng.below(3)];
        let centre = [
            origin[0] + rng.range(4.0, 28.0),
            origin[1] + rng.range(4.0, 28.0),
        ];
        let p = |v: [f64; 2]| pt(v[0] as f32, v[1] as f32);
        if rng.chance(0.5) {
            let (a, length) = (rng.range(0.0, TAU), rng.range(4.0, 40.0));
            let end = [centre[0] + length * a.cos(), centre[1] + length * a.sin()];
            LinearGradient::new(p(centre), p(end), stops, spread)
                .ok()
                .map(Paint::Linear)
        } else {
            RadialGradient::new(p(centre), rng.range(2.0, 30.0) as f32, stops, spread)
                .ok()
                .map(Paint::Radial)
        }
    }

    /// `offset` lẻ (dp): ngẫu nhiên, từ tập các giá trị lẻ quen, hay bội lẻ của 1/512 dp.
    fn odd_offset(rng: &mut Rng) -> Point {
        match rng.below(3) {
            0 => pt(rng.range(-2.0, 2.0) as f32, rng.range(-2.0, 2.0) as f32),
            1 => {
                const ODD: [[f32; 2]; 4] =
                    [[0.375, -0.625], [1.0 / 3.0, 0.1], [0.5, 0.75], [-1.3, 0.2]];
                let o = ODD[rng.below(ODD.len())];
                pt(o[0], o[1])
            }
            _ => {
                let mut v = || (2 * rng.below(1024) + 1) as f32 / 512.0 - 2.0;
                pt(v(), v())
            }
        }
    }

    /// Một lớp hợp lệ loại `kind` trong ô `origin`; `None` khi `PathBuilder`/kiểu nét từ chối (bộ sinh thử lại).
    fn random_layer(
        rng: &mut Rng,
        kind: Kind,
        scale: f32,
        origin: [f64; 2],
        half_snap: bool,
        tags: &mut Vec<&'static str>,
    ) -> Option<Layer> {
        let mut pen = Pen {
            origin,
            segs: Vec::new(),
        };
        random_shape(rng, kind, scale, &mut pen, tags);
        let segs: Vec<Seg> = if half_snap {
            pen.segs
                .iter()
                .map(|s| s.map(|p| [half_node(p[0], scale), half_node(p[1], scale)]))
                .collect()
        } else {
            pen.segs
        };
        let stroke = match kind {
            Kind::Polyline => rng.chance(0.85),
            _ => rng.chance(0.4),
        };
        let style = if stroke {
            PathStyle::Stroke(random_stroke(rng)?)
        } else if rng.chance(0.5) {
            PathStyle::Fill(FillRule::NonZero)
        } else {
            PathStyle::Fill(FillRule::EvenOdd)
        };
        let (color, paint) = match rng.below(10) {
            0..=3 => (random_color(rng, 1.0), None),
            4..=7 => {
                let alpha = rng.range(0.05, 0.95);
                (random_color(rng, alpha), None)
            }
            _ => {
                let fallback = random_color(rng, 1.0);
                (fallback, Some(random_gradient(rng, origin)?))
            }
        };
        let offset = if rng.chance(0.5) {
            pt(0.0, 0.0)
        } else {
            odd_offset(rng)
        };
        Some(Layer {
            path: build(&segs)?,
            segs,
            style,
            color,
            paint,
            offset,
            copies: 1,
            valid: true,
        })
    }

    /// Lớp mà bộ vẽ phải bỏ và đếm `paths_dropped`, không `over_budget` (3.15): trường `StrokeStyle` công khai gán
    /// NaN/∞/âm/0, độ rộng × scale vượt `MAX_PIXEL_COORD`, hay `offset` không hữu hạn hoặc tràn.
    fn invalid_layer(
        rng: &mut Rng,
        origin: [f64; 2],
        tags: &mut Vec<&'static str>,
    ) -> Option<Layer> {
        let mut pen = Pen {
            origin,
            segs: Vec::new(),
        };
        pen.move_to(local_point(rng, false));
        for _ in 0..3 {
            pen.line_to(local_point(rng, false));
        }
        let mut style = StrokeStyle::new(2.0).ok()?;
        let mut offset = pt(0.0, 0.0);
        match rng.below(11) {
            0 => style.width = f32::NAN,
            1 => style.width = f32::INFINITY,
            2 => style.width = f32::NEG_INFINITY,
            3 => style.width = -(rng.range(0.1, 10.0) as f32),
            4 => style.width = 0.0,
            5 => style.miter_limit = f32::NAN,
            6 => style.miter_limit = f32::INFINITY,
            7 => style.miter_limit = rng.range(-5.0, 0.99) as f32,
            // × mọi scale của bộ sinh (≥ 1) vượt `MAX_PIXEL_COORD` = 1e7 px.
            8 => style.width = 2.0e7,
            9 => offset = pt(f32::INFINITY, 0.0),
            _ => offset = pt(0.0, -2.0e7),
        }
        tags.push(if offset == pt(0.0, 0.0) {
            "invalid-stroke"
        } else {
            "invalid-offset"
        });
        Some(Layer {
            path: build(&pen.segs)?,
            segs: pen.segs,
            style: PathStyle::Stroke(style),
            color: Color::WHITE,
            paint: None,
            offset,
            copies: 1,
            valid: false,
        })
    }

    /// Chuỗi 1–3 clip lồng quanh ô, toạ độ lẻ (dp).
    fn random_clips(rng: &mut Rng, origin: [f64; 2], tags: &mut Vec<&'static str>) -> Vec<Rect> {
        let depth = 1 + rng.below(3);
        tags.push(["clip-1", "clip-2", "clip-3"][depth - 1]);
        (0..depth)
            .map(|_| {
                let (x0, y0) = (rng.range(-2.0, 18.0), rng.range(-2.0, 18.0));
                let (w, h) = (rng.range(8.0, 34.0 - x0), rng.range(8.0, 34.0 - y0));
                Rect::new(
                    pt((origin[0] + x0) as f32, (origin[1] + y0) as f32),
                    Size::new(w as f32, h as f32),
                )
            })
            .collect()
    }

    fn try_case(rng: &mut Rng, scale_index: usize, index: usize) -> Option<Case> {
        let scale = golden_cpu::SCALES[scale_index].0;
        let origin = slot_origin(index);
        let mut tags = Vec::new();
        let kind = if index % CLUSTER_EVERY == 25 {
            Kind::Cluster
        } else {
            SHAPES[rng.below(SHAPES.len())]
        };
        let half_snap = kind != Kind::Cluster && rng.chance(0.1);
        if half_snap {
            tags.push("half-snap");
        }
        let count = if kind != Kind::Cluster && rng.chance(0.2) {
            2 + rng.below(2)
        } else {
            1
        };
        let mut layers = Vec::new();
        for i in 0..count {
            let k = if i == 0 {
                kind
            } else {
                SHAPES[rng.below(SHAPES.len())]
            };
            layers.push(random_layer(rng, k, scale, origin, half_snap, &mut tags)?);
        }
        if kind == Kind::Cluster {
            let layer = &mut layers[0];
            layer.copies = CLUSTER_COPIES.start()
                + rng.below(CLUSTER_COPIES.end() - CLUSTER_COPIES.start() + 1);
            layer.color = Color::new(
                rng.range(0.6, 1.0) as f32,
                rng.range(0.6, 1.0) as f32,
                rng.range(0.6, 1.0) as f32,
                rng.range(0.005, 0.03) as f32,
            );
            layer.paint = None;
            tags.push("cluster");
        }
        let clips = if kind != Kind::Cluster && rng.chance(0.15) {
            random_clips(rng, origin, &mut tags)
        } else {
            Vec::new()
        };
        // Lớp sai chỉ ở ca không clip: lớp sai không bị cull nên luôn đếm, nhưng ca không clip giữ phép đếm đơn giản.
        if clips.is_empty() && kind != Kind::Cluster && rng.chance(0.06) {
            layers.push(invalid_layer(rng, origin, &mut tags)?);
        }
        Some(Case {
            scale_index,
            index,
            kind,
            layers,
            clips,
            tags,
        })
    }

    /// Ca `index` của scale thứ `scale_index`, tất định theo [`case_seed`]. Bộ sinh thử lại (cùng luồng ngẫu nhiên) khi
    /// `PathBuilder` từ chối (vd. mọi điểm trùng nhau sau khi đặt giữa hai nút snap).
    fn generate(scale_index: usize, index: usize) -> Case {
        let mut rng = Rng::new(case_seed(scale_index, index));
        for _ in 0..64 {
            if let Some(case) = try_case(&mut rng, scale_index, index) {
                return case;
            }
        }
        panic!("seed 0x{SEED:x}: ca {scale_index}:{index} không dựng được sau 64 lần thử");
    }

    /// Ca được chọn bằng [`ONLY_ENV`], nếu có. Giá trị sai dạng hay ngoài miền là lỗi ([`parse_only`]): không để bốn test
    /// cùng bỏ qua, hay một test chạy mà không so ảnh nào.
    fn only_case() -> Option<(usize, usize)> {
        let v = std::env::var(ONLY_ENV).ok()?;
        Some(parse_only(&v).unwrap_or_else(|e| panic!("{e}")))
    }

    /// `<chỉ số scale>:<chỉ số ca>` với scale `< golden_cpu::SCALES.len()` và ca `< CASES_PER_SCALE`.
    fn parse_only(v: &str) -> Result<(usize, usize), String> {
        let parsed = v.split_once(':').and_then(|(s, i)| {
            Some((
                s.trim().parse::<usize>().ok()?,
                i.trim().parse::<usize>().ok()?,
            ))
        });
        match parsed {
            Some((s, i)) if s < golden_cpu::SCALES.len() && i < CASES_PER_SCALE => Ok((s, i)),
            Some(_) => Err(format!(
                "{ONLY_ENV}={v}: chỉ số scale phải < {}, chỉ số ca phải < {CASES_PER_SCALE}",
                golden_cpu::SCALES.len()
            )),
            None => Err(format!(
                "{ONLY_ENV}={v:?}: cần <chỉ số scale>:<chỉ số ca>, vd. 2:317"
            )),
        }
    }

    /// List của một lần vẽ: mỗi ca theo thứ tự, lớp theo thứ tự (`copies` lần mỗi lớp), trong chuỗi clip của ca.
    fn batch_list(cases: &[Case]) -> DisplayList {
        let mut list = DisplayList::new();
        for case in cases {
            let mut content = DisplayList::new();
            for layer in &case.layers {
                for _ in 0..layer.copies {
                    content.push_path(layer.primitive());
                }
            }
            let Some((outer, inner)) = case.clips.split_first() else {
                for p in content.iter() {
                    let Primitive::Path(p) = p else {
                        unreachable!()
                    };
                    list.push_path(p.clone());
                }
                continue;
            };
            for r in inner.iter().rev() {
                let mut wrapped = DisplayList::new();
                wrapped.push_clip(ClipGroup::new(ClipShape::Rect(*r), content).expect("clip"));
                content = wrapped;
            }
            list.push_clip(ClipGroup::new(ClipShape::Rect(*outer), content).expect("clip"));
        }
        list
    }

    /// Scissor (pixel `[x0, x1) × [y0, y1)`) của chuỗi clip `chain` trên đích `size`: mỗi hình như `gpu/clip.rs`
    /// `PixelRect::from_clip` (gốc làm tròn, cỡ `ceil` như `physical_size`), giao dần từ cả đích; `None` khi rỗng.
    fn scissor(chain: &[Rect], scale: f32, (width, height): (u32, u32)) -> Option<[i64; 4]> {
        chain
            .iter()
            .try_fold([0, 0, i64::from(width), i64::from(height)], |acc, r| {
                let x0 = (r.origin.x * scale).round() as i64;
                let y0 = (r.origin.y * scale).round() as i64;
                let w = (r.size.width * scale).max(0.0).ceil() as i64;
                let h = (r.size.height * scale).max(0.0).ceil() as i64;
                let b = [
                    acc[0].max(x0),
                    acc[1].max(y0),
                    acc[2].min(x0 + w),
                    acc[3].min(y0 + h),
                ];
                (b[0] < b[2] && b[1] < b[3]).then_some(b)
            })
    }

    /// Vùng trừ ở 4 mẫu trên adapter lọt scissor (WP-MSAA 3.9, như `msaa_random_tests::leak_zone`): hàng kề trên và cột
    /// kề trái (kể cả góc) của mỗi scissor, trong đích.
    fn leak_zone(scissors: &[[i64; 4]], (width, height): (u32, u32)) -> Vec<bool> {
        let mut zone = vec![false; width as usize * height as usize];
        let mut mark = |x: i64, y: i64| {
            if (0..i64::from(width)).contains(&x) && (0..i64::from(height)).contains(&y) {
                zone[(y * i64::from(width) + x) as usize] = true;
            }
        };
        for &[x0, y0, x1, y1] in scissors {
            for x in x0 - 1..x1 {
                mark(x, y0 - 1);
            }
            for y in y0 - 1..y1 {
                mark(x0 - 1, y);
            }
        }
        zone
    }

    /// Lưới cache của `layer` ở `scale` (tolerance hiệu lực của bộ vẽ, pixel, `offset = 0`).
    fn mesh_for(layer: &Layer, scale: f32) -> Result<Mesh, Error> {
        let tolerance = effective_tolerance(layer.path.pixel_extent(scale));
        match layer.style {
            PathStyle::Fill(rule) => layer.path.fill_mesh(rule, scale, tolerance),
            PathStyle::Stroke(stroke) => layer.path.stroke_mesh(&stroke, scale, tolerance),
        }
    }

    /// Một lớp hợp lệ đặt trên đích: lưới dịch theo `offset` như bộ vẽ, nguồn màu, số lần vẽ, scissor của ca (`None`: rỗng)
    /// và ô của ca.
    struct Placed {
        slot: usize,
        raster: Raster,
        color: Color,
        paint: Option<Paint>,
        offset: Point,
        copies: usize,
        scissor: Option<[i64; 4]>,
    }

    /// Lớp hợp lệ của `cases` trên đích, raster theo mô hình cắt `clipping` của adapter ([`leaving::clipping_on`]).
    fn place(
        cases: &[Case],
        scale: f32,
        target: Target,
        clipping: path_ref::Clipping,
    ) -> Vec<Placed> {
        let mut placed = Vec::new();
        for case in cases {
            let scissor = scissor(&case.clips, scale, (target.width, target.height));
            for layer in case.layers.iter().filter(|l| l.valid) {
                let mesh = mesh_for(layer, scale).unwrap_or_else(|e| {
                    panic!(
                        "seed 0x{SEED:x}: lớp hợp lệ không có lưới ({e}): {}",
                        case.describe()
                    )
                });
                placed.push(Placed {
                    slot: case.slot(),
                    raster: path_ref::path_raster_clipped(
                        &mesh,
                        layer.offset,
                        scale,
                        target,
                        clipping,
                    ),
                    color: layer.color,
                    paint: layer.paint.clone(),
                    offset: layer.offset,
                    copies: layer.copies,
                    scissor,
                });
            }
        }
        placed
    }

    /// Tham chiếu của một lần vẽ ở một chế độ.
    struct Reference {
        frame: Frame,
        mode: Mode,
        /// Bề rộng đích (pixel).
        width: usize,
        /// Pixel gần điểm gián đoạn của gradient mà một lớp phủ trong scissor của nó (G-4).
        gradient: Vec<bool>,
        /// Bit `1 << ô` của mọi ca có mẫu phủ pixel trong scissor của ca.
        owners: Vec<u8>,
        /// Số lần trộn hiệu lực của từng mẫu, chỉ trong scissor, đếm lại từ lớp alpha 1 như `Frame::draw`.
        blends: Vec<u16>,
        /// `(mẫu không chắc, mẫu cách cạnh biên ≤ 1 px)` của từng ô, trong scissor của ca.
        uncertain: [(usize, usize); PER_RENDER],
    }

    /// Vẽ `placed` theo thứ tự vào tham chiếu `mode`. Clip: nguồn ngoài scissor là `[0; 4]` (premultiplied trong suốt):
    /// `mid`/`lo`/`hi` của mẫu đó không đổi, nhưng `Frame` vẫn đếm nó là một lần trộn; vì vậy số lần trộn dùng để nhận nhờ
    /// khoảng trộn đếm lại riêng ở [`Reference::blends`], chỉ trong scissor ([`judge`]).
    fn reference(placed: &[Placed], scale: f32, target: Target, mode: Mode) -> Reference {
        let background = golden_cpu::composite([0.0; 4], BACKGROUND);
        let mut frame = Frame::new(target, mode, background);
        let (n, width) = (mode.count(), target.width as usize);
        let mut gradient = vec![false; target.pixels()];
        let owners = RefCell::new(vec![0_u8; target.pixels()]);
        let mut blends = vec![0_u16; target.pixels() * n];
        let mut uncertain = [(0, 0); PER_RENDER];
        for p in placed {
            let Some(s) = p.scissor else { continue };
            let inside = |x: u32, y: u32| {
                let (x, y) = (i64::from(x), i64::from(y));
                s[0] <= x && x < s[2] && s[1] <= y && y < s[3]
            };
            let source = path_ref::path_source(p.color, p.paint.as_ref(), scale, p.offset);
            let bit = 1_u8 << p.slot;
            let first = |x: u32, y: u32| {
                if !inside(x, y) {
                    return [0.0; 4];
                }
                owners.borrow_mut()[y as usize * width + x as usize] |= bit;
                source(x, y)
            };
            frame.draw(&p.raster, &first);
            let clipped = |x: u32, y: u32| if inside(x, y) { source(x, y) } else { [0.0; 4] };
            for _ in 1..p.copies {
                frame.draw(&p.raster, &clipped);
            }
            let copies = u16::try_from(p.copies).unwrap_or(u16::MAX);
            p.raster.for_each_cover(mode, |_, x, y, i| {
                if !inside(x, y) {
                    return;
                }
                let k = (y as usize * width + x as usize) * n + i;
                blends[k] = if source(x, y)[3] >= 1.0 {
                    1
                } else {
                    blends[k].saturating_add(copies)
                };
                if let Some(paint) = &p.paint
                    && path_ref::near_discontinuity(
                        paint,
                        path_ref::centre_in_path(x, y, scale, p.offset),
                    )
                {
                    gradient[y as usize * width + x as usize] = true;
                }
            });
            let u = p.raster.uncertainty(mode);
            for y in s[1]..s[3] {
                for x in s[0]..s[2] {
                    for i in 0..n {
                        let k = (y as usize * width + x as usize) * n + i;
                        uncertain[p.slot].0 += usize::from(u.uncertain[k]);
                        uncertain[p.slot].1 += usize::from(u.near[k]);
                    }
                }
            }
        }
        Reference {
            frame,
            mode,
            width,
            gradient,
            owners: owners.into_inner(),
            blends,
            uncertain,
        }
    }

    /// Kết quả so một ảnh GPU với tham chiếu (G-1/G-2/G-4 của 6.1).
    #[derive(Debug, Default)]
    struct Judged {
        comparison: Comparison,
        /// Pixel bị loại (mẫu không chắc ∪ gần gián đoạn gradient ∪ vùng trừ lọt scissor).
        excluded: Vec<bool>,
        /// Số pixel của từng mặt nạ (có thể chồng nhau): mẫu không chắc, gradient, vùng trừ.
        uncertain_px: usize,
        gradient_px: usize,
        leak_px: usize,
        /// `(x, y, GPU, tham chiếu)` ngoài dung sai: của `Frame::compare_masked`, cộng pixel `Frame` nhận nhờ khoảng trộn
        /// mà không mẫu nào nhận quá 2 lần trộn hiệu lực (lần "trộn" trong suốt ngoài scissor không tính).
        failures: Vec<(u32, u32, [u8; 4], [u8; 4])>,
        /// Pixel chỉ qua nhờ khoảng trộn (đã kiểm lại như trên).
        interval_only: usize,
    }

    /// So ảnh `gpu` với `reference`: `Frame::compare_masked` với mặt nạ gradient ∪ `leak`, rồi kiểm lại mọi pixel mà nó
    /// nhận nhờ khoảng trộn bằng số lần trộn hiệu lực [`Reference::blends`].
    fn judge(reference: &Reference, gpu: &[[u8; 4]], leak: &[bool]) -> Judged {
        let frame = &reference.frame;
        let width = reference.width;
        let skip: Vec<bool> = reference
            .gradient
            .iter()
            .zip(leak)
            .map(|(&g, &l)| g || l)
            .collect();
        let c = frame.compare_masked(gpu, &skip);
        let failed: std::collections::BTreeSet<(u32, u32)> =
            c.failures.iter().map(|f| (f.0, f.1)).collect();
        let image = frame.image();
        let n = reference.mode.count();
        let mut out = Judged {
            failures: c.failures.clone(),
            interval_only: c.interval_only,
            excluded: vec![false; gpu.len()],
            ..Judged::default()
        };
        for (i, (&got, &want)) in gpu.iter().zip(&image).enumerate() {
            let (x, y) = ((i % width) as u32, (i / width) as u32);
            let uncertain = frame.pixel_uncertain(x, y);
            out.uncertain_px += usize::from(uncertain);
            out.gradient_px += usize::from(reference.gradient[i]);
            out.leak_px += usize::from(leak[i]);
            out.excluded[i] = uncertain || skip[i];
            if out.excluded[i]
                || max_diff(got, want) <= path_ref::PIXEL_TOLERANCE
                || failed.contains(&(x, y))
            {
                continue;
            }
            // `Frame` đã nhận pixel này nhờ khoảng trộn: chỉ đúng khi có mẫu nhận > 2 lần trộn hiệu lực.
            let many = reference.blends[i * n..(i + 1) * n]
                .iter()
                .any(|&b| b > path_ref::MAX_BLENDS_AT_TOLERANCE);
            if !many {
                out.interval_only -= 1;
                out.failures.push((x, y, got, want));
            }
        }
        out.comparison = c;
        out
    }

    // -------------------------------------------------------------- Oracle 1: chạy một scale

    /// Ba chế độ của Oracle 1, theo thứ tự cột của [`Tally`].
    const MODES: [Msaa; 3] = [Msaa::Off, Msaa::X4, Msaa::Auto];

    /// Số liệu gộp của một chế độ.
    #[derive(Debug, Default, Clone)]
    struct Tally {
        renders: usize,
        cases: usize,
        /// Ca có ít nhất một pixel mực (phủ trong scissor) được so.
        inked: usize,
        pixels: usize,
        compared: usize,
        excluded: usize,
        uncertain_px: usize,
        gradient_px: usize,
        leak_px: usize,
        /// Pixel có mẫu cách cạnh biên ≤ 1 px (`Comparison::near`).
        near_px: usize,
        /// Mẫu không chắc và mẫu cách cạnh biên ≤ 1 px, gộp (`Frame::uncertain_counts`).
        uncertain_samples: usize,
        near_samples: usize,
        interval_only: usize,
        failures: usize,
        /// Pixel đỏ theo cạnh biên gần nhất: `[< 1 nút, cạnh ra ngoài đích; < 1 nút, cạnh trong đích; ≥ 1 nút]`.
        classes: [usize; 3],
        /// Tỉ lệ mẫu không chắc lớn nhất của một ca: `(không chắc, gần cạnh, scale, ca)`.
        worst: (usize, usize, usize, usize),
    }

    impl Tally {
        fn add(&mut self, o: &Tally) {
            self.renders += o.renders;
            self.cases += o.cases;
            self.inked += o.inked;
            self.pixels += o.pixels;
            self.compared += o.compared;
            self.excluded += o.excluded;
            self.uncertain_px += o.uncertain_px;
            self.gradient_px += o.gradient_px;
            self.leak_px += o.leak_px;
            self.near_px += o.near_px;
            self.uncertain_samples += o.uncertain_samples;
            self.near_samples += o.near_samples;
            self.interval_only += o.interval_only;
            self.failures += o.failures;
            for (a, b) in self.classes.iter_mut().zip(o.classes) {
                *a += b;
            }
            self.note_case(o.worst);
        }

        /// Ghi tỉ lệ của một ca nếu lớn hơn tỉ lệ lớn nhất đã có.
        fn note_case(&mut self, (bad, near, scale, case): (usize, usize, usize, usize)) {
            let (b0, n0, ..) = self.worst;
            // bad / near > b0 / n0, so bằng số nguyên; ca không có mẫu gần cạnh không tính.
            if near > 0 && (n0 == 0 || bad * n0 > b0 * near) {
                self.worst = (bad, near, scale, case);
            }
        }

        fn line(&self, what: &str) -> String {
            let pct = |a: usize, b: usize| 100.0 * a as f64 / b.max(1) as f64;
            let (wb, wn, ws, wc) = self.worst;
            format!(
                "MEASURED path-random {what} seed=0x{SEED:x} renders={} cases={} inked={} pixels={} compared={} \
                 excluded={} ({:.3} %; uncertain={} gradient={} leak={}) near_px={} uncertain_samples={}/{} ({:.3} %) \
                 worst_case={wb}/{wn} ({:.3} %, {}:{wc}) interval_only={} failures={} \
                 failure_classes(near_edge_leaving_target,near_edge_inside,far)={:?}",
                self.renders,
                self.cases,
                self.inked,
                self.pixels,
                self.compared,
                self.excluded,
                pct(self.excluded, self.pixels),
                self.uncertain_px,
                self.gradient_px,
                self.leak_px,
                self.near_px,
                self.uncertain_samples,
                self.near_samples,
                pct(self.uncertain_samples, self.near_samples),
                pct(wb, wn),
                ws,
                self.interval_only,
                self.failures,
                self.classes
            )
        }
    }

    /// Gộp của các test theo scale: in dòng tổng khi đủ bốn scale (một lượt chạy cả bộ).
    static TOTALS: LazyLock<Mutex<(usize, [Tally; 3])>> =
        LazyLock::new(|| Mutex::new((0, [Tally::default(), Tally::default(), Tally::default()])));

    fn renderer_at(msaa: Msaa) -> Option<OffscreenRenderer> {
        let config = OffscreenConfig::new()
            .with_prefer_software(true)
            .with_msaa(msaa);
        match OffscreenRenderer::new(config) {
            Ok(renderer) => Some(renderer),
            Err(e @ Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
                eprintln!("SKIPPED: {e}");
                None
            }
            Err(e) => panic!("{e}"),
        }
    }

    /// Tiền đề 1 của 3.14 trên device của `r` (như `path_msaa_tests`): vị trí 4 mẫu là tập bảng chuẩn, nếu không thì đỏ
    /// trước mọi phép so 4 mẫu.
    fn require_standard_positions(r: &OffscreenRenderer, msaa: Msaa) {
        let found = {
            let _gpu = crate::gpu::lock_gpu();
            sample_positions_on(&r.gpu.core.device, &r.gpu.core.queue, r.adapter_name())
        };
        let standard = golden_cpu::standard_positions_match(found);
        eprintln!(
            "MEASURED path-random-positions msaa={msaa:?} adapter=\"{}\" positions={found:?} unit=1/16 standard={}",
            r.adapter_name(),
            if standard { "yes" } else { "no" }
        );
        assert!(
            standard,
            "{msaa:?} trên \"{}\": vị trí 4 mẫu {found:?} khác bảng chuẩn {:?}: tiền đề 3.14 không đạt, không so G-1",
            r.adapter_name(),
            golden_cpu::STANDARD_POSITIONS
        );
    }

    /// Phép dò scissor 4 mẫu trên device của `r` (WP-MSAA 3.9): `true` khi thấy kiểu lọt đã biết, `false` khi sạch;
    /// kiểu lạ là đỏ.
    fn scissor_leaks(r: &OffscreenRenderer, msaa: Msaa) -> bool {
        match probe(r).0 {
            Verdict::Clean => false,
            Verdict::KnownLeak => true,
            Verdict::Other(detail) => panic!(
                "{msaa:?} trên \"{}\": scissor 4 mẫu lệch kiểu lạ: {detail}",
                r.adapter_name()
            ),
        }
    }

    /// `(paths_dropped, over_budget, effects_skipped, effects_degraded, paths_deferred)` cộng dồn của `r`.
    fn counters(r: &OffscreenRenderer) -> [u64; 5] {
        let d = r.resource_stats().diagnostics;
        [
            d.paths_dropped,
            d.over_budget,
            d.effects_skipped,
            d.effects_degraded,
            d.paths_deferred,
        ]
    }

    /// Vẽ `list` lên `CANVAS` ở `scale`, đồng hồ đứng yên (không thời gian thật).
    fn draw_list(r: &mut OffscreenRenderer, list: &DisplayList, scale: f32) -> Image {
        let (image, _) = r.render_attempt(
            1,
            crate::profile::ProfileLevel::Counters,
            list,
            CANVAS,
            scale,
            BACKGROUND,
            None,
            &|| *START,
        );
        // Oracle 3 (3.15): lớp sai chỉ bị bỏ và đếm, không thành lỗi khung.
        assert!(
            image.is_ok(),
            "render phải Ok (lớp sai không phải lỗi khung): {:?}",
            image.as_ref().err()
        );
        image.expect("đã kiểm ở trên")
    }

    /// Khoảng cách nhỏ nhất (nút 1/256 px) từ một mẫu của pixel `(x, y)` tới cạnh biên của các lớp **góp được màu vào
    /// pixel**: `(cạnh có đầu mút ngoài đích, cạnh nằm trong đích)`. Lớp có scissor rỗng hay không chứa pixel bị bỏ qua, như
    /// [`reference`] (nguồn ngoài scissor trong suốt). Chỉ để phân loại pixel đỏ.
    fn nearest_boundary(
        placed: &[Placed],
        target: Target,
        mode: Mode,
        x: u32,
        y: u32,
    ) -> (f64, f64) {
        let (w, h) = (
            i64::from(target.width) * path_ref::NODES,
            i64::from(target.height) * path_ref::NODES,
        );
        let outside = |v: [i64; 2]| v[0] < 0 || v[1] < 0 || v[0] > w || v[1] > h;
        let mut best = (f64::INFINITY, f64::INFINITY);
        let (px, py) = (i64::from(x), i64::from(y));
        for p in placed.iter().filter(|p| {
            p.scissor
                .is_some_and(|s| s[0] <= px && px < s[2] && s[1] <= py && py < s[3])
        }) {
            let v = p.raster.vertices();
            for e in p
                .raster
                .edges()
                .iter()
                .filter(|e| e.kind != path_ref::EdgeKind::Interior)
            {
                let (a, b) = (v[e.a as usize], v[e.b as usize]);
                for o in mode.offsets() {
                    let q = [
                        (i64::from(x) * path_ref::NODES + o[0]) as f64,
                        (i64::from(y) * path_ref::NODES + o[1]) as f64,
                    ];
                    let d = segment_distance(q, a.map(|c| c as f64), b.map(|c| c as f64));
                    if outside(a) || outside(b) {
                        best.0 = best.0.min(d);
                    } else {
                        best.1 = best.1.min(d);
                    }
                }
            }
        }
        best
    }

    /// Ca (trong `chunk`) có ô chứa pixel `(x, y)` ở `scale`.
    fn tile_case(chunk: &[usize], x: u32, y: u32, scale: f32) -> Option<usize> {
        let col = ((f64::from(x) + 0.5) / f64::from(scale) / f64::from(TILE)) as usize;
        let row = ((f64::from(y) + 0.5) / f64::from(scale) / f64::from(TILE)) as usize;
        let slot = row.min(ROWS - 1) * COLS + col.min(COLS - 1);
        chunk.iter().copied().find(|&i| i % PER_RENDER == slot)
    }

    /// In chi tiết một pixel đỏ khi chạy một ca ([`ONLY_ENV`]): lân cận 3×3 của GPU và tham chiếu, khoảng trộn, mẫu không
    /// chắc, số lần trộn hiệu lực, mặt nạ gradient và số mẫu mỗi lớp phủ.
    fn dump(reference: &Reference, placed: &[Placed], gpu: &[[u8; 4]], x: u32, y: u32) {
        let width = reference.width;
        let height = gpu.len() / width;
        let image = reference.frame.image();
        let (lo, hi) = reference.frame.bounds();
        let n = reference.mode.count();
        eprintln!("--- pixel ({x}, {y}) {}", reference.mode.name());
        for dy in -1_i64..=1 {
            let yy = i64::from(y) + dy;
            if !(0..height as i64).contains(&yy) {
                continue;
            }
            let mut row = String::new();
            for dx in -1_i64..=1 {
                let xx = i64::from(x) + dx;
                if !(0..width as i64).contains(&xx) {
                    continue;
                }
                let i = yy as usize * width + xx as usize;
                row += &format!(
                    " [{xx},{yy}] gpu {:?} ref {:?} lo {:?} hi {:?} unsure {} blends {:?} grad {};",
                    gpu[i],
                    image[i],
                    lo[i],
                    hi[i],
                    reference.frame.pixel_uncertain(xx as u32, yy as u32),
                    &reference.blends[i * n..(i + 1) * n],
                    reference.gradient[i]
                );
            }
            eprintln!("{row}");
        }
        for (k, p) in placed.iter().enumerate() {
            let mut cover = vec![0_u16; n];
            p.raster.for_each_cover(reference.mode, |_, px, py, s| {
                if px == x && py == y {
                    cover[s] += 1;
                }
            });
            let mut near = vec![0_u16; 9];
            p.raster.for_each_cover(reference.mode, |_, px, py, _| {
                let (dx, dy) = (i64::from(px) - i64::from(x), i64::from(py) - i64::from(y));
                if dx.abs() <= 1 && dy.abs() <= 1 {
                    near[((dy + 1) * 3 + dx + 1) as usize] += 1;
                }
            });
            eprintln!(
                "  lớp {k} (ô {}): mẫu phủ pixel {cover:?}, mẫu phủ 3×3 {near:?}, scissor {:?}, đỉnh không chắc {}, \
                 r {:.6} px",
                p.slot,
                p.scissor,
                p.raster.any_unsure(),
                p.raster.max_reach_px()
            );
            // Cạnh cách một mẫu của pixel dưới 1/8 px (đơn vị nút 1/256 px).
            let v = p.raster.vertices();
            for e in p.raster.edges() {
                let (a, b) = (v[e.a as usize], v[e.b as usize]);
                for (s, o) in reference.mode.offsets().iter().enumerate() {
                    let q = [
                        (i64::from(x) * path_ref::NODES + o[0]) as f64,
                        (i64::from(y) * path_ref::NODES + o[1]) as f64,
                    ];
                    let d = segment_distance(q, a.map(|c| c as f64), b.map(|c| c as f64));
                    if d < path_ref::NODES as f64 / 8.0 {
                        eprintln!(
                            "    mẫu {s}: cạnh {}-{} {:?} {a:?}→{b:?} (nút), cách {d:.3} nút",
                            e.a, e.b, e.kind
                        );
                    }
                }
            }
        }
    }

    /// Lệnh tái hiện một ca.
    fn repro(test: &str, scale_index: usize, index: usize) -> String {
        format!(
            "MACON_REQUIRE_GPU=1 {ONLY_ENV}={scale_index}:{index} cargo test -p macon-engine --lib --locked -- \
             offscreen::path_tests::random::{test} --exact --nocapture"
        )
    }

    /// Oracle 1 và bộ đếm trong khung (Oracle 3) của scale thứ `scale_index` (một test mỗi scale để thư viện chạy song song
    /// phần CPU; khoá GPU tuần tự hoá phần vẽ).
    fn run_scale(scale_index: usize, test: &str) {
        let _watchdog = crate::gpu::test_watchdog();
        // Chỉ để in thời gian chạy; không quyết định gì theo nó.
        let started = Instant::now();
        let (scale, name) = golden_cpu::SCALES[scale_index];
        let only = only_case();
        if only.is_some_and(|(s, _)| s != scale_index) {
            eprintln!("path-random {name}: {ONLY_ENV} chọn scale khác, bỏ qua");
            return;
        }
        let mut renderers = Vec::new();
        for msaa in MODES {
            let Some(r) = renderer_at(msaa) else { return };
            renderers.push(r);
        }
        require_standard_positions(&renderers[1], Msaa::X4);
        require_standard_positions(&renderers[2], Msaa::Auto);
        // Tiền đề mới của 3.14 (b7 fix1): adapter cắt tam giác theo khối cắt hay không, dò trên chính device.
        let clipping = leaving::clipping_on(&mut renderers);
        let leaks = [
            false,
            scissor_leaks(&renderers[1], Msaa::X4),
            scissor_leaks(&renderers[2], Msaa::Auto),
        ];
        eprintln!(
            "path-random {name}: seed 0x{SEED:x}, {CASES_PER_SCALE} ca, {PER_RENDER} ca mỗi render, adapter \"{}\", lọt \
             scissor X4 {} Auto {}",
            renderers[0].adapter_name(),
            leaks[1],
            leaks[2]
        );
        let mut tally: [Tally; 3] = Default::default();
        let mut problems: Vec<String> = Vec::new();
        let mut first_bad: Option<usize> = None;
        let (mut classified, mut unclassified, mut dumped) = (0_usize, 0_usize, 0_usize);
        // Thời gian (giây) của ba phần: vẽ GPU (gồm chờ khoá), dựng tham chiếu, so.
        let mut seconds = [0.0_f64; 3];
        let indices: Vec<usize> = (0..CASES_PER_SCALE).collect();
        for (render, chunk) in indices.chunks(PER_RENDER).enumerate() {
            let cases: Vec<Case> = chunk
                .iter()
                .filter(|&&i| only.is_none_or(|(_, c)| c == i))
                .map(|&i| generate(scale_index, i))
                .collect();
            if cases.is_empty() {
                continue;
            }
            if only.is_some() {
                eprintln!("{}", cases[0].describe());
            }
            let list = batch_list(&cases);
            let dropped: u64 = cases.iter().map(Case::invalid_layers).sum();
            let modes = if render < AUTO_RENDERS { 3 } else { 2 };
            let mut images = Vec::new();
            let phase = Instant::now();
            for (m, r) in renderers.iter_mut().enumerate().take(modes) {
                let before = counters(r);
                let image = draw_list(r, &list, scale);
                let after = counters(r);
                let delta: Vec<u64> = after.iter().zip(before).map(|(a, b)| a - b).collect();
                if delta != [dropped, 0, 0, 0, 0] {
                    problems.push(format!(
                        "{name} {:?} render {render}: bộ đếm (dropped, over_budget, effects_skipped, degraded, \
                         deferred) {delta:?}, mong đợi [{dropped}, 0, 0, 0, 0]; ca {:?}",
                        MODES[m],
                        chunk
                    ));
                    first_bad.get_or_insert(chunk[0]);
                }
                let samples = if m == 0 { 1 } else { MSAA_SAMPLES };
                if r.gpu.drawn_samples != [samples] {
                    problems.push(format!(
                        "{name} {:?} render {render}: số mẫu của pass {:?}, mong đợi [{samples}]",
                        MODES[m], r.gpu.drawn_samples
                    ));
                }
                images.push(image);
            }
            seconds[0] += phase.elapsed().as_secs_f64();
            let phase = Instant::now();
            let target = Target::new(images[0].width, images[0].height);
            let placed = place(&cases, scale, target, clipping);
            let scissors: Vec<[i64; 4]> = cases
                .iter()
                .filter(|c| !c.clips.is_empty())
                .filter_map(|c| scissor(&c.clips, scale, (target.width, target.height)))
                .collect();
            let zone = leak_zone(&scissors, (target.width, target.height));
            let clean = vec![false; target.pixels()];
            let references = [
                reference(&placed, scale, target, Mode::Aliased),
                reference(&placed, scale, target, Mode::Msaa4),
            ];
            seconds[1] += phase.elapsed().as_secs_f64();
            let phase = Instant::now();
            for (m, image) in images.iter().enumerate() {
                let refr = &references[usize::from(m > 0)];
                let leak = if leaks[m] { &zone } else { &clean };
                let judged = judge(refr, &pixels(image), leak);
                let t = &mut tally[m];
                t.renders += 1;
                t.cases += cases.len();
                t.pixels += target.pixels();
                t.compared += judged.comparison.compared;
                t.excluded += judged.comparison.excluded;
                t.near_px += judged.comparison.near;
                t.uncertain_px += judged.uncertain_px;
                t.gradient_px += judged.gradient_px;
                t.leak_px += judged.leak_px;
                t.interval_only += judged.interval_only;
                t.failures += judged.failures.len();
                let (bad, near) = refr.frame.uncertain_counts();
                t.uncertain_samples += bad;
                t.near_samples += near;
                let mut inked = [false; PER_RENDER];
                for (i, &owners) in refr.owners.iter().enumerate() {
                    if owners != 0 && !judged.excluded[i] {
                        for (slot, hit) in inked.iter_mut().enumerate() {
                            *hit |= owners & (1 << slot) != 0;
                        }
                    }
                }
                for case in &cases {
                    t.inked += usize::from(inked[case.slot()]);
                    let (bad, near) = refr.uncertain[case.slot()];
                    t.note_case((bad, near, scale_index, case.index));
                }
                let image_pixels = pixels(image);
                for &(x, y, got, want) in &judged.failures {
                    let owners = refr.owners[(y * target.width + x) as usize];
                    let hit: Vec<usize> = cases
                        .iter()
                        .filter(|c| owners & (1 << c.slot()) != 0)
                        .map(|c| c.index)
                        .collect();
                    // Không ca nào của tham chiếu phủ pixel: quy cho ca của ô chứa pixel.
                    let tile = tile_case(chunk, x, y, scale);
                    if let Some(&c) = hit.first().or(tile.as_ref()) {
                        first_bad.get_or_insert(c);
                    }
                    // Giới hạn kiểm trước mọi thao tác đắt (phân loại, `dump`): lỗi diện rộng vẫn đỏ nhanh, có thông báo.
                    if classified == CLASSIFY_LIMIT {
                        unclassified += 1;
                        continue;
                    }
                    classified += 1;
                    if only.is_some() && dumped < DUMP_LIMIT {
                        dumped += 1;
                        dump(refr, &placed, &image_pixels, x, y);
                    }
                    let (leaving, inside) = nearest_boundary(&placed, target, refr.mode, x, y);
                    let class = if leaving < 1.0 {
                        0
                    } else if inside < 1.0 {
                        1
                    } else {
                        2
                    };
                    t.classes[class] += 1;
                    let line = format!(
                        "{name} {:?} render {render} ({x}, {y}): GPU {got:?}, tham chiếu {want:?}, ca phủ {hit:?} \
                         (ca của render {chunk:?}); cạnh biên gần nhất cách mẫu: ra ngoài đích {leaving:.3} nút, \
                         trong đích {inside:.3} nút",
                        MODES[m]
                    );
                    if problems.len() < DETAIL_LINES {
                        problems.push(line);
                    } else {
                        problems.push(String::new());
                    }
                }
            }
            seconds[2] += phase.elapsed().as_secs_f64();
        }
        if let Some((_, c)) = only {
            // Chạy một ca: phải đúng một ca được vẽ và so ở mỗi chế độ (`Auto` chỉ khi ca nằm trong các lần vẽ đầu).
            let auto = usize::from(c / PER_RENDER < AUTO_RENDERS);
            assert_eq!(
                [tally[0].cases, tally[1].cases, tally[2].cases],
                [1, 1, auto],
                "{ONLY_ENV}={scale_index}:{c}: số ca đã so (Off, X4, Auto)"
            );
        }
        if leaks[1] || leaks[2] {
            eprintln!(
                "SKIPPED-CAPABILITY: msaa-scissor-leak test=offscreen::path_tests::random::{test} \
                 skipped=exact-path-clip-edge-at-4-samples adapter=\"{}\" probe_x4={} probe_auto={} excluded_px_x4={} \
                 excluded_px_auto={} evidence: (1) probe ran in this run on the device of each renderer; (2) this line; \
                 (3) only the row above and the column left of the scissor of cases with a clip are excluded, every other \
                 pixel of those cases is compared at 4 samples; (4) the same cases are compared at 1 sample (Msaa::Off) \
                 with no exclusion zone",
                renderers[0].adapter_name(),
                if leaks[1] { "known-leak" } else { "clean" },
                if leaks[2] { "known-leak" } else { "clean" },
                tally[1].leak_px,
                tally[2].leak_px
            );
        }
        for (m, t) in tally.iter().enumerate() {
            eprintln!("{}", t.line(&format!("scale={name} mode={:?}", MODES[m])));
        }
        eprintln!(
            "MEASURED path-random-time scale={name} seconds={:.1} (gồm chờ khoá GPU) gpu={:.1} reference={:.1} judge={:.1}",
            started.elapsed().as_secs_f64(),
            seconds[0],
            seconds[1],
            seconds[2]
        );
        if only.is_none() {
            let mut totals = TOTALS
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            totals.0 += 1;
            for (sum, t) in totals.1.iter_mut().zip(&tally) {
                sum.add(t);
            }
            if totals.0 == golden_cpu::SCALES.len() {
                for (m, t) in totals.1.iter().enumerate() {
                    eprintln!("{}", t.line(&format!("scale=all mode={:?}", MODES[m])));
                }
            }
        }
        if unclassified > 0 {
            problems.insert(
                0,
                format!(
                    "{unclassified} pixel đỏ không phân loại (quá {CLASSIFY_LIMIT} pixel đỏ ở scale này)"
                ),
            );
        }
        let c = first_bad.unwrap_or(0);
        assert!(
            problems.is_empty(),
            "path-random {name} (seed 0x{SEED:x}): {} pixel ngoài dung sai, {} dòng lỗi (in tối đa {DETAIL_LINES}):\n{}\n\
                 ca đầu tiên: {}\ntái hiện: {}",
            tally.iter().map(|t| t.failures).sum::<usize>(),
            problems.len(),
            problems
                .iter()
                .filter(|p| !p.is_empty())
                .cloned()
                .collect::<Vec<_>>()
                .join("\n"),
            generate(scale_index, c).describe(),
            repro(test, scale_index, c)
        );
        if only.is_none() {
            for (m, t) in tally.iter().enumerate().take(2) {
                assert!(
                    t.inked * 100 >= t.cases * MIN_INKED_PERCENT,
                    "{name} {:?}: chỉ {}/{} ca có pixel mực được so (seed 0x{SEED:x})",
                    MODES[m],
                    t.inked,
                    t.cases
                );
            }
            assert_eq!(tally[0].cases, CASES_PER_SCALE, "{name}: số ca Off");
            assert_eq!(tally[1].cases, CASES_PER_SCALE, "{name}: số ca X4");
            assert!(tally[2].cases > 0, "{name}: tập con Auto");
        }
    }

    /// Oracle 1 (6.4): 500 ca ở 1x, vẽ ở `Off` và `X4` (tập con ở `Auto`), ảnh GPU = tham chiếu cùng lưới theo G-1/G-2/G-4;
    /// bộ đếm của mỗi lần vẽ đúng lớp ca (3.15).
    #[test]
    fn random_paths_match_the_reference_at_1x() {
        run_scale(0, "random_paths_match_the_reference_at_1x");
    }

    /// Như [`random_paths_match_the_reference_at_1x`], ở 1,25x.
    #[test]
    fn random_paths_match_the_reference_at_1_25x() {
        run_scale(1, "random_paths_match_the_reference_at_1_25x");
    }

    /// Như [`random_paths_match_the_reference_at_1x`], ở 1,5x.
    #[test]
    fn random_paths_match_the_reference_at_1_5x() {
        run_scale(2, "random_paths_match_the_reference_at_1_5x");
    }

    /// Như [`random_paths_match_the_reference_at_1x`], ở 2x.
    #[test]
    fn random_paths_match_the_reference_at_2x() {
        run_scale(3, "random_paths_match_the_reference_at_2x");
    }

    // -------------------------------------------------------------- Oracle 2 và Oracle 4 (CPU)

    /// Đường con đã làm phẳng của oracle (pixel `f64`).
    struct Sub {
        points: Vec<[f64; 2]>,
        closed: bool,
    }

    impl Sub {
        /// Các đoạn; `close_all`: đóng ngầm cả đường con mở (luật tô).
        fn segments(&self, close_all: bool) -> impl Iterator<Item = ([f64; 2], [f64; 2])> + '_ {
            let n = self.points.len();
            let closing = (self.closed || close_all) && n > 1;
            (0..n.saturating_sub(1))
                .map(|i| (self.points[i], self.points[i + 1]))
                .chain(closing.then(|| (self.points[n - 1], self.points[0])))
        }
    }

    fn norm(v: [f64; 2]) -> f64 {
        v[0].hypot(v[1])
    }

    fn second_difference(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
        norm([a[0] - 2.0 * b[0] + c[0], a[1] - 2.0 * b[1] + c[1]])
    }

    /// Pixel của điểm dp: nhân `scale` bằng `f32` như `Path::prepare`.
    fn to_pixel(p: [f32; 2], scale: f32) -> [f64; 2] {
        [f64::from(p[0] * scale), f64::from(p[1] * scale)]
    }

    /// Làm phẳng `segs` ở `scale` với sai số ≤ `tolerance` px (cận đạo hàm bậc hai, chia đều), độc lập với lyon.
    fn flatten(segs: &[Seg], scale: f32, tolerance: f64) -> Vec<Sub> {
        let mut subs: Vec<Sub> = Vec::new();
        let mut last = [0.0; 2];
        for s in segs {
            match *s {
                Seg::Move(p) => {
                    last = to_pixel(p, scale);
                    subs.push(Sub {
                        points: vec![last],
                        closed: false,
                    });
                }
                Seg::Line(p) => {
                    last = to_pixel(p, scale);
                    subs.last_mut().expect("move").points.push(last);
                }
                Seg::Quad(c, p) => {
                    let (p0, p1, p2) = (last, to_pixel(c, scale), to_pixel(p, scale));
                    let n = (second_difference(p0, p1, p2) / (4.0 * tolerance))
                        .sqrt()
                        .ceil()
                        .max(1.0) as usize;
                    let sub = subs.last_mut().expect("move");
                    for i in 1..=n {
                        let t = i as f64 / n as f64;
                        sub.points.push(lerp(lerp(p0, p1, t), lerp(p1, p2, t), t));
                    }
                    last = p2;
                }
                Seg::Cubic(c1, c2, p) => {
                    let (p0, p1) = (last, to_pixel(c1, scale));
                    let (p2, p3) = (to_pixel(c2, scale), to_pixel(p, scale));
                    let m = second_difference(p0, p1, p2).max(second_difference(p1, p2, p3));
                    let n = (6.0 * m / (8.0 * tolerance)).sqrt().ceil().max(1.0) as usize;
                    let sub = subs.last_mut().expect("move");
                    for i in 1..=n {
                        let t = i as f64 / n as f64;
                        let (a, b, c) = (lerp(p0, p1, t), lerp(p1, p2, t), lerp(p2, p3, t));
                        sub.points.push(lerp(lerp(a, b, t), lerp(b, c, t), t));
                    }
                    last = p3;
                }
                Seg::Close => {
                    if let Some(sub) = subs.last_mut() {
                        sub.closed = true;
                        // Đoạn vẽ sau `close` bắt đầu lại từ điểm đầu của đường con vừa đóng (`PathBuilder`).
                        last = sub.points[0];
                    }
                }
            }
        }
        subs
    }

    fn segment_distance(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
        let (ax, ay) = (b[0] - a[0], b[1] - a[1]);
        let len2 = ax * ax + ay * ay;
        let t = if len2 > 0.0 {
            (((p[0] - a[0]) * ax + (p[1] - a[1]) * ay) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (p[0] - a[0] - t * ax).hypot(p[1] - a[1] - t * ay)
    }

    fn distance_to(subs: &[Sub], p: [f64; 2], close_all: bool) -> f64 {
        subs.iter()
            .flat_map(|sub| sub.segments(close_all))
            .map(|(a, b)| segment_distance(p, a, b))
            .fold(f64::INFINITY, f64::min)
    }

    /// Số vòng quấn của các đường con (đóng ngầm) quanh `p`.
    fn winding(subs: &[Sub], p: [f64; 2]) -> i32 {
        let mut w = 0;
        for (a, b) in subs.iter().flat_map(|sub| sub.segments(true)) {
            let cross = (b[0] - a[0]) * (p[1] - a[1]) - (p[0] - a[0]) * (b[1] - a[1]);
            if a[1] <= p[1] {
                if b[1] > p[1] && cross > 0.0 {
                    w += 1;
                }
            } else if b[1] <= p[1] && cross < 0.0 {
                w -= 1;
            }
        }
        w
    }

    /// Hộp bao `[x0, y0, x1, y1]` (pixel, `offset = 0`) của lưới và của các điểm path nới nửa bề rộng nét: lưới rỗng (hình
    /// con) vẫn có vùng mẫu, và lưới thiếu tam giác vẫn bị so. Đích của Oracle 2 đi từ gốc tới góc dưới phải (phần toạ độ
    /// âm không có mẫu để so).
    fn layer_bounds(layer: &Layer, mesh: &Mesh, scale: f32) -> [f64; 4] {
        let reach = match layer.style {
            PathStyle::Stroke(s) => f64::from(s.width * scale),
            PathStyle::Fill(_) => 0.0,
        };
        let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        let mut add = |p: [f64; 2], r: f64| {
            b = [
                b[0].min(p[0] - r),
                b[1].min(p[1] - r),
                b[2].max(p[0] + r),
                b[3].max(p[1] + r),
            ];
        };
        for p in &mesh.positions {
            add([f64::from(p[0]), f64::from(p[1])], 0.0);
        }
        for s in &layer.segs {
            match *s {
                Seg::Move(p) | Seg::Line(p) => add(to_pixel(p, scale), reach),
                Seg::Quad(c, p) => {
                    add(to_pixel(c, scale), reach);
                    add(to_pixel(p, scale), reach);
                }
                Seg::Cubic(c1, c2, p) => {
                    add(to_pixel(c1, scale), reach);
                    add(to_pixel(c2, scale), reach);
                    add(to_pixel(p, scale), reach);
                }
                Seg::Close => {}
            }
        }
        b
    }

    /// Phán quyết của Oracle 2 cho một lớp (6.4): path làm phẳng ở `τ_o`, khoảng an toàn, vùng loại quanh đầu mút gốc (nét
    /// không `Round/Round`, `w × miter_limit`) và quanh đường con độ dài 0 (`w`).
    struct Judge {
        subs: Vec<Sub>,
        margin: f64,
        stroke: bool,
        rule: FillRule,
        round: bool,
        width: f64,
        reach: f64,
        corners: Vec<[f64; 2]>,
        dots: Vec<[f64; 2]>,
    }

    impl Judge {
        fn new(layer: &Layer, mesh: &Mesh, raster: &Raster, scale: f32) -> Self {
            let max_coord = mesh
                .positions
                .iter()
                .flatten()
                .fold(0.0_f32, |m, v| m.max(v.abs()));
            let rho = f64::from(max_coord) * 2.0_f64.powi(-23);
            let tol = f64::from(effective_tolerance(layer.path.pixel_extent(scale)));
            let (stroke, rule, width, miter) = match layer.style {
                PathStyle::Stroke(s) => (
                    true,
                    FillRule::NonZero,
                    f64::from(s.width * scale),
                    f64::from(s.miter_limit),
                ),
                PathStyle::Fill(rule) => (false, rule, 0.0, 0.0),
            };
            let margin = if stroke { 2.0 * tol } else { tol }
                + ORACLE_TOLERANCE
                + raster.max_reach_px()
                + rho;
            let subs = flatten(&layer.segs, scale, ORACLE_TOLERANCE);
            let dots = subs
                .iter()
                .filter(|s| s.points.len() > 1 && s.points.iter().all(|p| *p == s.points[0]))
                .map(|s| s.points[0])
                .collect();
            let corners = layer
                .segs
                .iter()
                .filter_map(|s| match *s {
                    Seg::Move(p) | Seg::Line(p) | Seg::Quad(_, p) | Seg::Cubic(_, _, p) => {
                        Some(to_pixel(p, scale))
                    }
                    Seg::Close => None,
                })
                .collect();
            Self {
                subs,
                margin,
                stroke,
                rule,
                round: layer.round(),
                width,
                reach: width * miter,
                corners,
                dots,
            }
        }

        /// `None`: mẫu trong khoảng an toàn hay vùng loại (chỉ đếm). `Some((oracle nói trong, khoảng cách tới biên))`.
        fn verdict(&self, p: [f64; 2]) -> Option<(bool, f64)> {
            let within = |points: &[[f64; 2]], r: f64| {
                points.iter().any(|c| norm([p[0] - c[0], p[1] - c[1]]) <= r)
            };
            let (inside, distance) = if self.stroke {
                if (!self.round && within(&self.corners, self.reach))
                    || within(&self.dots, self.width)
                {
                    return None;
                }
                let d = distance_to(&self.subs, p, false);
                (d <= self.width / 2.0, d - self.width / 2.0)
            } else {
                let w = winding(&self.subs, p);
                let inside = match self.rule {
                    FillRule::NonZero => w != 0,
                    FillRule::EvenOdd => w % 2 != 0,
                };
                (inside, distance_to(&self.subs, p, true))
            };
            (distance.abs() > self.margin).then_some((inside, distance))
        }
    }

    /// Danh tính một mẫu lệch của Oracle 2: `(chỉ số scale, ca, lớp, chế độ 0 Off / 1 X4, x, y, chỉ số mẫu, lưới phủ mẫu)`.
    /// `lưới phủ = true`: lưới phủ mà oracle nói ngoài; `false`: oracle nói trong mà lưới không phủ.
    type MismatchId = (usize, usize, usize, u8, u32, u32, usize, bool);

    /// Mẫu lệch của Oracle 2.
    struct Mismatch {
        id: MismatchId,
        round: bool,
        text: String,
    }

    /// Mẫu lệch đã biết của Oracle 2 trên nét `Round/Round` của bộ sinh b7, đo ở b7 (cùng phát hiện lyon của b1 fix1, chưa
    /// sửa), theo danh tính từng mẫu ([`MismatchId`]). Tập đúng, không nới: một mẫu lệch mới, một mẫu đã ghi biến mất, hay
    /// một mẫu đổi chỗ trong cùng lớp và cùng chiều đều đỏ ([`check_known_mismatches`]).
    const KNOWN_ROUND_STROKE_MISMATCHES: [MismatchId; 22] = [
        (0, 419, 0, 1, 112, 17, 0, true),
        (0, 419, 0, 1, 112, 17, 2, true),
        (1, 45, 0, 1, 73, 52, 2, true),
        (1, 236, 0, 0, 24, 52, 0, true),
        (1, 236, 0, 1, 21, 46, 1, true),
        (1, 245, 0, 0, 44, 42, 0, true),
        (1, 245, 0, 0, 49, 38, 0, true),
        (1, 245, 0, 1, 86, 61, 1, true),
        (3, 4, 0, 0, 8, 79, 0, true),
        (3, 4, 0, 0, 17, 67, 0, true),
        (3, 4, 0, 1, 14, 66, 2, true),
        (3, 4, 0, 1, 15, 81, 3, true),
        (3, 4, 0, 1, 16, 68, 2, true),
        (3, 4, 0, 1, 16, 76, 0, true),
        (3, 4, 0, 1, 19, 73, 1, true),
        (3, 4, 0, 1, 19, 74, 2, true),
        (3, 4, 0, 1, 22, 75, 0, true),
        (3, 301, 0, 0, 100, 106, 0, true),
        (3, 301, 0, 1, 97, 106, 0, true),
        (3, 301, 0, 1, 98, 129, 0, true),
        (3, 301, 0, 1, 99, 106, 1, true),
        // Chiều ngược của phát hiện b1: mẫu cách biên −0,1218 px (khoảng an toàn 0,1156 px) mà lưới không phủ.
        (3, 375, 2, 1, 247, 41, 1, false),
    ];

    /// So tập mẫu lệch `found` với tập đã ghi `known` theo danh tính (không theo số lượng): `Err` liệt kê mẫu thừa và thiếu.
    fn check_known_mismatches(found: &[MismatchId], known: &[MismatchId]) -> Result<(), String> {
        let mut found = found.to_vec();
        found.sort_unstable();
        let mut known = known.to_vec();
        known.sort_unstable();
        if found == known {
            return Ok(());
        }
        Err(format!(
            "mẫu lệch Round/Round khác tập đã ghi: thừa {:?}, thiếu {:?}",
            found
                .iter()
                .filter(|f| !known.contains(f))
                .collect::<Vec<_>>(),
            known
                .iter()
                .filter(|k| !found.contains(k))
                .collect::<Vec<_>>()
        ))
    }

    /// Oracle 2 và Oracle 4 (6.4) trên mọi lớp hợp lệ của bộ sinh (4 scale × 500 ca, `offset = 0`, lưới của cache):
    /// - Oracle 2: ngoài khoảng an toàn (tô `tol + τ_o + r + ρ`, nét `2·tol + τ_o + r + ρ`) lưới phủ mẫu ⇔ oracle nói
    ///   trong. Tô mọi luật và nét không `Round/Round` trên polyline (chỉ mẫu cách mọi đầu mút gốc hơn `w × miter_limit`)
    ///   khớp 100 %; nét không `Round/Round` có đường cong không so (như b1: mỗi bước làm phẳng là một chỗ nối). Nét
    ///   `Round/Round` lệch đúng tập [`KNOWN_ROUND_STROKE_MISMATCHES`] (phát hiện lyon đã ghi ở b1 fix1; không nới).
    /// - Oracle 4: lưới tô bội ≤ 1 ở mọi mẫu (I-P8 ở `offset = 0`); lưới nét: in phần trăm mẫu bội > 1, không cổng.
    #[test]
    fn random_meshes_match_the_winding_oracle() {
        let started = Instant::now();
        let (mut compared, mut skipped, mut left_out, mut meshes) =
            (0_usize, 0_usize, 0_usize, 0_usize);
        let (mut stroke_covered, mut stroke_overlap, mut fill_covered) =
            (0_usize, 0_usize, 0_usize);
        let mut bad: Vec<Mismatch> = Vec::new();
        let mut overlaps: Vec<String> = Vec::new();
        for scale_index in 0..golden_cpu::SCALES.len() {
            let scale = golden_cpu::SCALES[scale_index].0;
            for index in 0..CASES_PER_SCALE {
                let case = generate(scale_index, index);
                let mut rng = Rng::new(case_seed(scale_index, index) ^ 0x0a1e_0a1e);
                for (li, layer) in case.layers.iter().enumerate().filter(|(_, l)| l.valid) {
                    let mesh = mesh_for(layer, scale)
                        .unwrap_or_else(|e| panic!("{e}: {}", case.describe()));
                    let bounds = layer_bounds(layer, &mesh, scale);
                    let target = Target::new(
                        bounds[2].max(1.0).ceil() as u32 + 2,
                        bounds[3].max(1.0).ceil() as u32 + 2,
                    );
                    let raster = Raster::from_mesh(&mesh, target);
                    let mult = [
                        raster.multiplicity(Mode::Msaa4),
                        raster.multiplicity(Mode::Aliased),
                    ];
                    meshes += 1;
                    let stroke = matches!(layer.style, PathStyle::Stroke(_));
                    if stroke {
                        stroke_covered += mult[0].iter().filter(|&&m| m > 0).count();
                        stroke_overlap += mult[0].iter().filter(|&&m| m > 1).count();
                    } else {
                        fill_covered += mult[0].iter().filter(|&&m| m > 0).count();
                        let over = mult
                            .each_ref()
                            .map(|m| m.iter().filter(|&&c| c > 1).count());
                        if over != [0, 0] {
                            overlaps.push(format!(
                                "{scale_index}:{index} lớp {li}: mẫu bội > 1 [X4, Off] {over:?}; {}",
                                case.describe()
                            ));
                        }
                    }
                    if stroke && !layer.round() && layer.curved() {
                        left_out += 1;
                        continue;
                    }
                    let judge = Judge::new(layer, &mesh, &raster, scale);
                    // Mẫu trong hộp bao của lưới và của path (nới 2 px), trong đích.
                    let clamp = |v: f64, hi: u32| (v.max(0.0) as u32).min(hi - 1);
                    let (x0, x1) = (
                        clamp(bounds[0] - 2.0, target.width),
                        clamp(bounds[2] + 2.0, target.width),
                    );
                    let (y0, y1) = (
                        clamp(bounds[1] - 2.0, target.height),
                        clamp(bounds[3] + 2.0, target.height),
                    );
                    for _ in 0..ORACLE_SAMPLES {
                        let mode = if rng.chance(0.8) {
                            Mode::Msaa4
                        } else {
                            Mode::Aliased
                        };
                        let x = x0 + rng.below((x1 - x0 + 1) as usize) as u32;
                        let y = y0 + rng.below((y1 - y0 + 1) as usize) as u32;
                        let s = rng.below(mode.count());
                        let o = mode.offsets()[s];
                        let nodes = path_ref::NODES as f64;
                        let p = [
                            f64::from(x) + o[0] as f64 / nodes,
                            f64::from(y) + o[1] as f64 / nodes,
                        ];
                        let Some((inside, distance)) = judge.verdict(p) else {
                            skipped += 1;
                            continue;
                        };
                        compared += 1;
                        let m = mult[usize::from(mode == Mode::Aliased)]
                            [(y as usize * target.width as usize + x as usize) * mode.count() + s];
                        if (m > 0) != inside {
                            bad.push(Mismatch {
                                id: (
                                    scale_index,
                                    index,
                                    li,
                                    u8::from(mode == Mode::Msaa4),
                                    x,
                                    y,
                                    s,
                                    m > 0,
                                ),
                                round: layer.round(),
                                text: format!(
                                    "{scale_index}:{index} lớp {li} {} ({x}, {y}) mẫu {s}: oracle {inside}, bội {m}, cách \
                                     biên {distance:.4} (khoảng {:.4}); {}",
                                    mode.name(),
                                    judge.margin,
                                    case.describe()
                                ),
                            });
                        }
                    }
                }
            }
        }
        let pct = |a: usize, b: usize| 100.0 * a as f64 / b.max(1) as f64;
        eprintln!(
            "MEASURED path-random-oracle2 seed=0x{SEED:x} meshes={meshes} compared={compared} skipped={skipped} \
             left_out_curved_non_round_strokes={left_out} mismatches={} seconds={:.1}",
            bad.len(),
            started.elapsed().as_secs_f64()
        );
        eprintln!(
            "MEASURED path-random-oracle4 fill_overlap_meshes={} fill_covered_x4={fill_covered} stroke_overlap_x4={stroke_overlap}/{stroke_covered} \
             ({:.3} %)",
            overlaps.len(),
            pct(stroke_overlap, stroke_covered)
        );
        let first = |list: &[&Mismatch]| {
            list.iter()
                .take(5)
                .map(|b| b.text.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        };
        let other: Vec<&Mismatch> = bad.iter().filter(|b| !b.round).collect();
        assert!(
            other.is_empty(),
            "seed 0x{SEED:x}: {} mẫu lệch ở tô hay nét không Round/Round:\n{}",
            other.len(),
            first(&other)
        );
        let round: Vec<&Mismatch> = bad.iter().filter(|b| b.round).collect();
        let mut found: Vec<MismatchId> = round.iter().map(|b| b.id).collect();
        found.sort_unstable();
        // Tóm tắt theo lớp và chiều (như b7), rồi danh tính đầy đủ.
        let mut per_layer = BTreeMap::<(usize, usize, usize), [usize; 2]>::new();
        for id in &found {
            per_layer.entry((id.0, id.1, id.2)).or_default()[usize::from(!id.7)] += 1;
        }
        eprintln!("MEASURED path-random-round-stroke-mismatches {per_layer:?}");
        eprintln!(
            "MEASURED path-random-round-stroke-mismatch-ids n={} {found:?}",
            found.len()
        );
        let holes: Vec<&Mismatch> = round.iter().copied().filter(|b| !b.id.7).collect();
        let verdict = check_known_mismatches(&found, &KNOWN_ROUND_STROKE_MISMATCHES);
        assert!(
            verdict.is_ok(),
            "seed 0x{SEED:x}: {}\n{}\nmẫu trong nét mà lưới không phủ:\n{}",
            verdict.as_ref().err().map_or("", String::as_str),
            first(&round),
            first(&holes)
        );
        assert!(
            overlaps.is_empty(),
            "seed 0x{SEED:x}: {} lưới tô có mẫu bội > 1 (I-P8 ở offset 0):\n{}",
            overlaps.len(),
            overlaps[..overlaps.len().min(5)].join("\n")
        );
        assert!(compared > 300_000, "{compared} mẫu so");
    }

    // -------------------------------------------------------------- hàm thuần của bộ ngẫu nhiên

    /// Nhãn kiểu và nguồn màu của một lớp hợp lệ, tính từ lớp cuối cùng của ca (sau mọi biến đổi của bộ sinh, vd. cụm lớp
    /// mờ ghi đè màu và bỏ gradient): không tin nhãn ghi lúc sinh.
    fn layer_features(layer: &Layer) -> Vec<&'static str> {
        let mut out = Vec::new();
        match layer.style {
            PathStyle::Stroke(s) => {
                out.push("stroke");
                out.push(match s.join {
                    LineJoin::Miter => "join-miter",
                    LineJoin::Round => "join-round",
                    _ => "join-bevel",
                });
                out.push(match s.cap {
                    LineCap::Butt => "cap-butt",
                    LineCap::Round => "cap-round",
                    _ => "cap-square",
                });
                if s.width < 0.5 {
                    out.push("stroke-thin");
                }
                if s.width > 30.0 {
                    out.push("stroke-wide");
                }
                if s.miter_limit < 2.0 {
                    out.push("miter-low");
                }
                if s.miter_limit > 40.0 {
                    out.push("miter-high");
                }
            }
            PathStyle::Fill(FillRule::NonZero) => out.push("nonzero"),
            PathStyle::Fill(_) => out.push("evenodd"),
        }
        out.push(match &layer.paint {
            Some(Paint::Linear(_)) => "linear",
            Some(Paint::Radial(_)) => "radial",
            Some(_) => "solid-paint",
            None if layer.color.a >= 1.0 => "solid-opaque",
            None => "solid-alpha",
        });
        if layer.offset != pt(0.0, 0.0) {
            out.push("offset-odd");
        }
        out
    }

    /// Bộ sinh phủ đủ danh sách của 6.4 trên 2.000 ca (mỗi tính năng ít nhất 10 lần; cụm lớp mờ có 100–250 lớp), và tất
    /// định: cùng hạt cho cùng ca. Nhãn kiểu và nguồn màu đếm trên lớp cuối cùng ([`layer_features`]): cụm lớp mờ (màu
    /// đặc alpha nhỏ) không được đếm là gradient.
    #[test]
    fn random_generator_covers_the_6_4_list() {
        let mut tags = BTreeMap::<&str, usize>::new();
        let mut clusters = 0;
        for scale_index in 0..golden_cpu::SCALES.len() {
            for index in 0..CASES_PER_SCALE {
                let case = generate(scale_index, index);
                // Nhãn hình và ca ghi lúc sinh; nhãn kiểu và nguồn màu tính từ lớp cuối cùng.
                let layered = case
                    .layers
                    .iter()
                    .filter(|l| l.valid)
                    .flat_map(layer_features);
                for t in case.tags.iter().copied().chain(layered) {
                    *tags.entry(t).or_default() += 1;
                }
                if case.kind == Kind::Cluster {
                    clusters += 1;
                    assert!(
                        CLUSTER_COPIES.contains(&case.layers[0].copies),
                        "{}",
                        case.describe()
                    );
                    assert!(case.layers[0].color.a <= 0.03, "{}", case.describe());
                }
            }
        }
        eprintln!("MEASURED path-random-generator clusters={clusters} tags={tags:?}");
        for want in [
            "star",
            "holes",
            "holes-both-directions",
            "quad",
            "cubic",
            "zero-length",
            "repeated-point",
            "fold-back",
            "collinear-fold-back",
            "single-point-subpath",
            "tiny",
            "polygon",
            "polyline",
            "lattice",
            "stroke",
            "stroke-thin",
            "stroke-wide",
            "join-miter",
            "join-round",
            "join-bevel",
            "cap-butt",
            "cap-round",
            "cap-square",
            "miter-low",
            "miter-high",
            "nonzero",
            "evenodd",
            "offset-odd",
            "clip-1",
            "clip-2",
            "clip-3",
            "solid-opaque",
            "solid-alpha",
            "linear",
            "radial",
            "half-snap",
            "invalid-stroke",
            "invalid-offset",
        ] {
            let n = tags.get(want).copied().unwrap_or(0);
            assert!(n >= 10, "tính năng {want}: {n} lần");
        }
        assert_eq!(
            clusters,
            4 * CASES_PER_SCALE / CLUSTER_EVERY,
            "một cụm mỗi {CLUSTER_EVERY} ca"
        );
        let (a, b) = (generate(2, 317), generate(2, 317));
        assert_eq!(a.describe(), b.describe(), "cùng hạt, cùng ca");
        assert_ne!(a.describe(), generate(2, 318).describe());
    }

    /// Cạnh của lớp bị clip (scissor rỗng hay không chứa pixel) không góp màu nên không phân loại pixel đỏ: chỉ lớp có
    /// scissor chứa pixel được tính. Đối chứng: cùng lớp, scissor chứa pixel, cạnh cách mẫu dưới 1 nút.
    #[test]
    fn nearest_boundary_ignores_layers_clipped_away_from_the_pixel() {
        let target = Target::new(16, 16);
        // Cạnh biên dọc từ (x, −2) (ngoài đích) tới (x, 12), x = 4,5 + 1/1024 snap về 4,5: qua tâm pixel (4, 5).
        let x = 4.5 + 1.0 / 1024.0;
        let raster = Raster::from_pixels(&[[x, -2.0], [x, 12.0], [12.0, 12.0]], &[0, 1, 2], target);
        let layer = |scissor: Option<[i64; 4]>| Placed {
            slot: 0,
            raster: raster.clone(),
            color: Color::WHITE,
            paint: None,
            offset: pt(0.0, 0.0),
            copies: 1,
            scissor,
        };
        let near = |scissor| nearest_boundary(&[layer(scissor)], target, Mode::Aliased, 4, 5).0;
        assert!(
            near(Some([0, 0, 16, 16])) < 1.0,
            "đối chứng: cạnh ra ngoài đích cách mẫu < 1 nút"
        );
        assert_eq!(near(None), f64::INFINITY, "scissor rỗng: lớp không vẽ");
        assert_eq!(
            near(Some([8, 0, 16, 16])),
            f64::INFINITY,
            "scissor không chứa pixel"
        );
        assert_eq!(
            near(Some([0, 0, 16, 5])),
            f64::INFINITY,
            "scissor dừng ngay trên pixel"
        );
    }

    /// So mẫu lệch Oracle 2 theo danh tính: đổi một mẫu đã ghi bằng mẫu khác **cùng lớp, cùng chiều** (số lượng theo lớp và
    /// chiều không đổi) vẫn đỏ; thêm, bớt một mẫu cũng đỏ; cùng tập khác thứ tự thì qua.
    #[test]
    fn known_mismatches_compare_identities_not_counts() {
        let known = [
            (1, 45, 0, 1, 10, 20, 2, true),
            (1, 45, 0, 1, 11, 20, 0, true),
            (3, 375, 2, 0, 40, 41, 0, false),
        ];
        let mut reordered = known;
        reordered.reverse();
        assert_eq!(check_known_mismatches(&reordered, &known), Ok(()));
        let mut swapped = known;
        swapped[0] = (1, 45, 0, 1, 12, 20, 2, true);
        assert!(
            check_known_mismatches(&swapped, &known).is_err(),
            "đổi chỗ cùng lớp, cùng chiều"
        );
        let mut moved = known;
        moved[1].6 = 3;
        assert!(
            check_known_mismatches(&moved, &known).is_err(),
            "đổi chỉ số mẫu"
        );
        assert!(
            check_known_mismatches(&known[..2], &known).is_err(),
            "thiếu một mẫu"
        );
        let extra = [known[0], known[1], known[2], (0, 1, 0, 0, 1, 1, 0, true)];
        assert!(
            check_known_mismatches(&extra, &known).is_err(),
            "thừa một mẫu"
        );
    }

    /// [`ONLY_ENV`] ngoài miền hay sai dạng là lỗi, không phải "không chọn ca nào" (bốn test cùng bỏ qua hay chạy rỗng).
    #[test]
    fn only_case_rejects_out_of_range_values() {
        assert_eq!(parse_only("1:66"), Ok((1, 66)));
        assert_eq!(parse_only(" 3 : 499 "), Ok((3, 499)));
        for bad in [
            "4:0", "0:500", "9:9", "abc", "1", "1:", ":2", "-1:3", "1:2:3",
        ] {
            assert!(parse_only(bad).is_err(), "{bad:?} phải bị từ chối");
        }
    }

    /// Scissor của chuỗi clip theo quy tắc `PixelRect::from_clip` (gốc làm tròn, cỡ `ceil`), giao dần, cắt theo đích; rỗng
    /// là `None`.
    #[test]
    fn scissor_rounds_like_the_renderer_and_intersects() {
        let r = |x: f32, y: f32, w: f32, h: f32| Rect::new(pt(x, y), Size::new(w, h));
        // 1,25x: gốc 3,3 × 1,25 = 4,125 → 4; cỡ 10,1 × 1,25 = 12,625 → 13.
        assert_eq!(
            scissor(&[r(3.3, 3.3, 10.1, 10.1)], 1.25, (160, 80)),
            Some([4, 4, 17, 17])
        );
        // Giao hai mức, rồi cắt theo đích.
        assert_eq!(
            scissor(
                &[r(0.0, 0.0, 20.0, 20.0), r(10.0, 5.0, 40.0, 40.0)],
                1.0,
                (16, 30)
            ),
            Some([10, 5, 16, 20])
        );
        assert_eq!(
            scissor(
                &[r(0.0, 0.0, 4.0, 4.0), r(5.0, 5.0, 4.0, 4.0)],
                1.0,
                (16, 16)
            ),
            None
        );
        assert_eq!(scissor(&[], 1.5, (12, 6)), Some([0, 0, 12, 6]));
    }

    /// Vùng trừ lọt scissor: hàng kề trên và cột kề trái (kể cả góc), trong đích.
    #[test]
    fn leak_zone_is_the_row_above_and_the_column_left() {
        let zone = leak_zone(&[[2, 1, 4, 3]], (5, 4));
        let marked: Vec<(usize, usize)> = zone
            .iter()
            .enumerate()
            .filter(|&(_, &z)| z)
            .map(|(i, _)| (i % 5, i / 5))
            .collect();
        assert_eq!(marked, [(1, 0), (2, 0), (3, 0), (1, 1), (1, 2)]);
        assert!(
            leak_zone(&[[0, 0, 5, 4]], (5, 4)).iter().all(|&z| !z),
            "ngoài đích không đánh dấu"
        );
    }

    /// Kiểm lại "chỉ qua nhờ khoảng trộn" bằng số lần trộn hiệu lực: `Frame` đếm lần vẽ trong suốt ngoài scissor là một
    /// lần trộn; một pixel lệch quá 3/255 chỉ được nhận khi có mẫu nhận > 2 lần trộn THẬT. Không GPU.
    #[test]
    fn interval_acceptance_needs_real_blends() {
        let target = Target::new(8, 8);
        let solid = |c: Color| Placed {
            slot: 0,
            raster: Raster::from_pixels(
                &[[0.0, 0.0], [8.0, 0.0], [8.0, 8.0], [0.0, 8.0]],
                &[0, 1, 2, 0, 2, 3],
                target,
            ),
            color: c,
            paint: None,
            offset: pt(0.0, 0.0),
            copies: 1,
            scissor: Some([0, 0, 8, 8]),
        };
        // 400 lớp mờ, nhưng scissor chỉ giữ cột 0..4: cột 4..8 không nhận lần trộn thật nào.
        let mut faint = solid(Color::new(0.9, 0.5, 0.2, 0.01));
        faint.copies = 400;
        faint.scissor = Some([0, 0, 4, 8]);
        let reference = reference(&[faint], 1.0, target, Mode::Aliased);
        let exact = reference.frame.image();
        let (_, hi) = reference.frame.bounds();
        let none = vec![false; target.pixels()];
        // Trong scissor: một kênh ở cận khoảng trộn, lệch ảnh chính xác quá dung sai: nhận, `interval_only`.
        let centre = 4 * 8 + 1;
        let k = (0..3)
            .find(|&k| hi[centre][k] > exact[centre][k].saturating_add(path_ref::PIXEL_TOLERANCE))
            .expect("khoảng trộn rộng hơn dung sai sau 400 lớp");
        let mut image = exact.clone();
        image[centre][k] = hi[centre][k];
        let judged = judge(&reference, &image, &none);
        assert!(judged.failures.is_empty(), "{:?}", judged.failures);
        assert_eq!(judged.interval_only, 1);
        // Ngoài scissor (cột 6): `Frame` đếm 400 lần trộn trong suốt nên nhận nhờ khoảng nếu lệch nằm trong khoảng; số lần
        // trộn thật là 0, nên lệch quá 3/255 phải đỏ.
        let outside = 4 * 8 + 6;
        let mut image = exact.clone();
        image[outside][0] = image[outside][0].saturating_add(4);
        let plain = reference.frame.compare(&image);
        let judged = judge(&reference, &image, &none);
        assert_eq!(
            judged
                .failures
                .iter()
                .map(|f| (f.0, f.1))
                .collect::<Vec<_>>(),
            [(6, 4)],
            "Frame: {plain:?}"
        );
        assert_eq!(judged.interval_only, 0);
    }
}
