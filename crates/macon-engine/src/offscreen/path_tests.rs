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
    Dash, FillRule, MAX_CROSSING_PAIRS, Mesh, Path, PathBuilder, PathStyle, StrokeStyle,
    offset_pixels,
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

/// Nét gập (kit đột biến WP-PATH b8, PA-11): nét rộng 10 px quanh đa giác đều bán kính 3 px, cạnh ngắn hơn nửa độ rộng,
/// nên phía trong của nét gập lại và lưới lyon có tam giác cả hai hướng (tiền đề, kiểm trên CPU). Mực trong suốt: tam
/// giác chồng nhau trộn nhiều lần, và tham chiếu đếm đúng bội đó. Pipeline path phải vẽ mọi tam giác bất kể hướng
/// (`cull_mode: None`); bỏ mặt sau thì ảnh lệch tham chiếu. Kết quả thực nghiệm b8 (không đếm hướng tam giác của
/// các lưới đó): với `cull_mode: Back`, golden và các test có tên khác của `offscreen::path`, `graphics::path` và
/// `gpu::path` vẫn qua; chỉ bộ ngẫu nhiên đỏ.
#[test]
fn folded_stroke_draws_triangles_of_both_orientations() {
    let _watchdog = crate::gpu::test_watchdog();
    let path = regular(12, 16.0, 16.0, 3.0);
    let style = PathStyle::Stroke(StrokeStyle::new(10.0).expect("style"));
    let mesh = mesh_of(&path, style, 1.0);
    let (mut positive, mut negative) = (0, 0);
    for t in mesh.indices.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| mesh.positions[i as usize].map(f64::from));
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area > 0.0 {
            positive += 1;
        } else if area < 0.0 {
            negative += 1;
        }
    }
    assert!(
        positive > 0 && negative > 0,
        "tiền đề: lưới nét có tam giác cả hai hướng ({positive} dương, {negative} âm)"
    );
    let Some(mut r) = renderer() else { return };
    let mut list = DisplayList::new();
    list.push_path(primitive(&path, style, Color::new(0.2, 0.5, 0.9, 0.5)));
    let c = compare(&mut r, &list, Size::new(32.0, 32.0), 1.0);
    assert_exact("nét gập", &c);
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

/// Issue #462: path gộp 2.500 tứ giác xoay chung cạnh vượt trần cặp khi tô chung mà vẫn vẽ, không bộ đếm nào tăng. Path
/// có quá nhiều cạnh cắt nhau thật thì bị bỏ, và ứng dụng biết: `paths_dropped`, `over_budget`, `Err(Budget)`.
#[test]
fn adjacent_quads_are_drawn_and_real_crossings_are_counted_as_dropped() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let style = PathStyle::Fill(FillRule::NonZero);
    let size = Size::new(160.0, 160.0);
    let merged = |quads: &mut dyn Iterator<Item = [[f32; 2]; 4]>| {
        let mut b = PathBuilder::new();
        for q in quads {
            b.move_to(pt(q[0][0], q[0][1]));
            for p in &q[1..] {
                b.line_to(pt(p[0], p[1]));
            }
            b.close();
        }
        b.finish().expect("path")
    };
    // Lưới 50 × 50, ô 4 dp, xoay quanh (80, 80), phủ kín tâm đích.
    let corner = |i: usize, j: usize| {
        let (x, y) = (i as f32 * 4.0 - 100.0, j as f32 * 4.0 - 100.0);
        [80.0 + 0.92 * x - 0.39 * y, 80.0 + 0.39 * x + 0.92 * y]
    };
    let grid = merged(&mut (0..2_500).map(|k| {
        let (i, j) = (k % 50, k / 50);
        [
            corner(i, j),
            corner(i + 1, j),
            corner(i + 1, j + 1),
            corner(i, j + 1),
        ]
    }));
    // Đường cũ (một lượt tô chung) phải từ chối path này, để test đi qua phép tách.
    let far = grid.pair_count_for_test(1.0).far;
    assert!(far > MAX_CROSSING_PAIRS, "{far}");
    let mut list = DisplayList::new();
    list.push_path(primitive(&grid, style, golden_cpu::PATH_INK));
    let image = r
        .render(&list, size, 1.0, BACKGROUND, None)
        .expect("path vẽ được");
    let empty = golden_cpu::composite([0.0; 4], BACKGROUND);
    for y in 40..120 {
        for x in 40..120 {
            assert_ne!(image.pixel(x, y), empty, "({x}, {y}) không được tô");
        }
    }
    let d = r.resource_stats().diagnostics;
    assert_eq!((d.paths_dropped, d.over_budget), (0, 0));

    // 40 thanh ngang cắt 40 thanh dọc: 6.400 cặp cạnh cắt nhau.
    let lattice = merged(&mut (0..80).map(|k| {
        let (lo, hi) = ((k / 2) as f32 * 4.0, (k / 2) as f32 * 4.0 + 2.0);
        if k % 2 == 0 {
            [[0.0, lo], [160.0, lo], [160.0, hi], [0.0, hi]]
        } else {
            [[lo, 0.0], [hi, 0.0], [hi, 160.0], [lo, 160.0]]
        }
    }));
    let mut list = DisplayList::new();
    list.push_path(primitive(&lattice, style, golden_cpu::PATH_INK));
    let result = r.render(&list, size, 1.0, BACKGROUND, None);
    assert!(matches!(result, Err(Error::Budget(_))));
    let d = r.resource_stats().diagnostics;
    assert_eq!((d.paths_dropped, d.over_budget), (1, 1));
}

/// Nét đứt (WP-PATH 3.16) cho ảnh trùng từng byte với path ứng dụng tự cắt. Quá nhiều nét: `Err(Budget)`, đếm như path
/// quá phức tạp; nét nhỏ hơn 1/8 px: đếm `paths_dropped`, khung vẫn `Ok`.
#[test]
fn dashes_draw_like_a_path_cut_by_hand_and_limits_are_counted() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let size = Size::new(64.0, 48.0);
    let ink = Color::new(0.9, 0.4, 0.1, 0.6);
    let solid = StrokeStyle::new(4.0)
        .expect("style")
        .with_cap(crate::graphics::path::LineCap::Round);
    let dashed = |length: f32, gap: f32, offset: f32| {
        let dash = Dash::new(length, gap).and_then(|d| d.with_offset(offset));
        solid.with_dash(dash.expect("dash"))
    };
    let lines = |pieces: &[&[[f32; 2]]]| {
        let mut b = PathBuilder::new();
        for piece in pieces {
            b.move_to(pt(piece[0][0], piece[0][1]));
            for p in &piece[1..] {
                b.line_to(pt(p[0], p[1]));
            }
        }
        b.finish().expect("path")
    };
    // Viền 40 × 24, chu vi 128, chu kỳ 16, pha 5: nét cuối đi qua điểm đầu.
    let border = rect_path(8.0, 8.0, 48.0, 32.0);
    let by_hand = lines(&[
        &[[19.0, 8.0], [29.0, 8.0]],
        &[[35.0, 8.0], [45.0, 8.0]],
        &[[48.0, 11.0], [48.0, 21.0]],
        &[[48.0, 27.0], [48.0, 32.0], [43.0, 32.0]],
        &[[37.0, 32.0], [27.0, 32.0]],
        &[[21.0, 32.0], [11.0, 32.0]],
        &[[8.0, 29.0], [8.0, 19.0]],
        &[[8.0, 13.0], [8.0, 8.0], [13.0, 8.0]],
    ]);
    let mut render = |path: &Path, style: StrokeStyle, scale: f32| {
        let mut list = DisplayList::new();
        list.push_path(PathPrimitive::stroke(path.clone(), style, ink));
        let image = r.render(&list, size, scale, BACKGROUND, None);
        let d = r.resource_stats().diagnostics;
        (image, (d.paths_dropped, d.over_budget))
    };
    for scale in [1.0, 1.25, 2.0] {
        let (got, _) = render(&border, dashed(10.0, 6.0, 5.0), scale);
        let (expected, counts) = render(&by_hand, solid, scale);
        assert_eq!(counts, (0, 0));
        assert!(
            got.expect("render").rgba == expected.expect("render").rgba,
            "scale {scale}"
        );
    }
    let (tiny, counts) = render(&border, dashed(0.1, 6.0, 0.0), 1.0);
    assert!(tiny.is_ok());
    assert_eq!(counts, (1, 0));
    let long = lines(&[&[[0.0, 20.0], [40_000.0, 20.0]]]);
    let (many, counts) = render(&long, dashed(1.0, 1.0, 0.0), 1.0);
    assert!(matches!(many, Err(Error::Budget(_))));
    assert_eq!(counts, (2, 1));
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

mod random;
