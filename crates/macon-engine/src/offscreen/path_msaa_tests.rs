//! Path ở 4 mẫu (WP-PATH b5, `changes/WP-PATH.md` 3.9, 3.10, 3.14, 6.1) trên adapter thật: sáu ô golden ở `Msaa::X4` và
//! `Msaa::Auto` so với tham chiếu CPU 4 mẫu cùng lưới (G-1) và thống kê so ảnh 16 điểm (G-3), bốn ca cạnh của 3.14 và
//! một trạng thái snap ở `X4`, clip 4 mẫu theo quy tắc scissor của WP-MSAA 3.9, `Auto` chỉ cấp attachment (và pipeline 4
//! mẫu) cho pass có path, hạ về 1 mẫu khi thiếu chỗ (ảnh giống `Off`, đếm một lần), và đổi 4 → 1 mẫu vẽ lại mọi path.
//! Khung không path ở `Auto` có đủ bộ đếm I-P1 như `Off` trên đồng hồ ảo, và cờ lớp không được đặt ở `Off` hay chép khi
//! khung không có attachment.
//!
//! Đặt trong thư viện như `path_tests` (tham chiếu `cfg(test)`, bộ đếm nội bộ). Mỗi test bật `test_watchdog` ở dòng đầu.
//! Khẳng định cạnh của GPU luôn qua tham chiếu có mặt nạ mẫu không chắc (G-1); không khẳng định nào dựa vào cách bộ raster
//! của adapter làm tròn ngoài bốn vị trí mẫu chuẩn. Trước mọi phép so với tham chiếu 4 mẫu, test dò vị trí mẫu trên chính
//! device của bộ vẽ (phép dò của WP-MSAA b0, tiền đề 1 của 3.14): khác TẬP vị trí của bảng chuẩn thì đỏ với lý do riêng,
//! không so tiếp (thứ tự chỉ số mẫu không quan trọng, `golden_cpu::standard_positions_match`).

use super::msaa_budget_tests::{
    START, attachment_bytes, degraded, draw, fixed_bytes, image, same, target_bytes, text_system,
};
use super::msaa_tests::{CLIPS, clip_pixels, probe};
use super::path_tests::{
    BACKGROUND, GOLDEN_SIZE, assert_exact, golden_list, max_diff, pixels, polygon, rect_path,
    reference_in, regular,
};
use super::*;
use crate::display_list::{
    ClipGroup, ClipShape, PathPrimitive, RectPrimitive, SegmentKey, SegmentPrimitive,
    ViewportPrimitive,
};
use crate::geometry::{Point, Rect};
use crate::gpu::msaa_probe_tests::sample_positions_on;
use crate::gpu::msaa_probe_tests::scissor_probe::{
    Leak, SRGB_RESOLVE, Verdict, classify_scene, line,
};
use crate::gpu::{MSAA_SAMPLES, PathCaps};
use crate::graphics::golden_cpu;
use crate::graphics::path::FillRule;
use crate::graphics::path_ref::{self, Comparison, Frame, Mode, Raster, Target};
use crate::profile::RenderPath;

/// Cỡ đích của các ca ngân sách, viewport và clip (dp = pixel ở scale 1), như `msaa_tests`.
const SIZE: (u32, u32) = (160, 96);
const AREA: Size = Size::new(160.0, 96.0);

/// Bộ vẽ adapter phần mềm ở `msaa`; `retained`: bật `R`.
fn renderer_at(msaa: Msaa, retained: bool) -> Option<OffscreenRenderer> {
    let config = OffscreenConfig::new()
        .with_prefer_software(true)
        .with_retained_target(retained)
        .with_msaa(msaa);
    // Các test dùng hàm này nói về đường F và ngân sách của nó; P và C có oracle riêng (`partial_tests`).
    match OffscreenRenderer::new(config) {
        Ok(mut renderer) => {
            renderer.gpu.path_caps = crate::gpu::PathCaps::default();
            Some(renderer)
        }
        Err(e @ Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
            eprintln!("SKIPPED: {e}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

/// Tiền đề 1 của tham chiếu 4 mẫu (3.14): dò vị trí 4 mẫu trên chính device của `r` (phép dò `msaa-positions` của WP-MSAA
/// b0) và in một dòng `MEASURED path-msaa-positions` (vị trí theo chỉ số mẫu, thứ tự gốc). Không phải đúng tập bảng chuẩn
/// `(6,2) (14,6) (2,10) (10,14)`/16 (so như tập: G-1 không phụ thuộc chỉ số mẫu, `golden_cpu::standard_positions_match`): đỏ
/// với lý do riêng TRƯỚC khi so G-1 (tham chiếu không áp được ở đó, dù GPU có thể đúng). Phép dò hỏng (mẫu ngoài pixel, không đơn điệu) cũng
/// đỏ, với thông báo của phép dò.
fn require_standard_positions(r: &OffscreenRenderer, msaa: Msaa) {
    let found = {
        let _gpu = crate::gpu::lock_gpu();
        sample_positions_on(&r.gpu.core.device, &r.gpu.core.queue, r.adapter_name())
    };
    let standard = golden_cpu::standard_positions_match(found);
    line(&format!(
        "MEASURED path-msaa-positions msaa={msaa:?} adapter=\"{}\" positions={found:?} unit=1/16 standard={}",
        r.adapter_name(),
        if standard { "yes" } else { "no" }
    ));
    assert!(
        standard,
        "{msaa:?} trên \"{}\": tiền đề 3.14 không đạt: vị trí 4 mẫu {found:?} khác tập bảng chuẩn {:?}; tham chiếu CPU 4 mẫu \
         không áp được, không so G-1",
        r.adapter_name(),
        golden_cpu::STANDARD_POSITIONS
    );
}

/// Vẽ `list` (toàn path) bằng `r` và so với tham chiếu 4 mẫu cùng lưới (G-1); pass duy nhất phải vẽ 4 mẫu.
fn compare_x4(r: &mut OffscreenRenderer, list: &DisplayList, size: Size, scale: f32) -> Comparison {
    let image = r
        .render(list, size, scale, BACKGROUND, None)
        .expect("render");
    assert_eq!(r.gpu.drawn_samples, [MSAA_SAMPLES], "pass có path vẽ 4 mẫu");
    let frame = reference_in(
        list,
        scale,
        Target::new(image.width, image.height),
        Mode::Msaa4,
    );
    frame.compare(&pixels(&image))
}

// ------------------------------------------------------------------ G-1, G-3: sáu ô golden

/// Thống kê G-3 (6.1) của một ảnh 4 mẫu so ảnh 16 điểm (`golden_cpu::render_paths`) trên tập `P` = pixel G-1 không loại:
/// (a) 16 điểm phủ 0 hay 16 và 4 mẫu cùng phủ: lệch lớn nhất của GPU; (b) 16 điểm phủ một phần: lệch trung bình và lớn
/// nhất của GPU và của tham chiếu 4 mẫu, cùng tập.
#[derive(Debug, Default)]
struct G3 {
    pixels: usize,
    excluded: usize,
    a: usize,
    a_max: u8,
    b: usize,
    gpu_sum: u64,
    gpu_max: u8,
    ref_sum: u64,
    ref_max: u8,
}

impl G3 {
    fn measure(frame: &Frame, gpu: &[[u8; 4]], scale: f32) -> Self {
        let (w, h, sixteen) = golden_cpu::render_paths(scale);
        let reference = frame.image();
        assert_eq!(gpu.len(), (w * h) as usize, "cỡ ảnh 16 điểm");
        let mut counts16 = vec![0_u32; (w * h) as usize];
        for mesh in golden_cpu::path_meshes(scale) {
            for (total, c) in counts16.iter_mut().zip(golden_cpu::coverage(&mesh, w, h)) {
                *total += (c * 16.0).round() as u32;
            }
        }
        let mut g = Self::default();
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                g.pixels += 1;
                if frame.pixel_uncertain(x, y) {
                    g.excluded += 1;
                    continue;
                }
                let k4 = (0..4).filter(|&s| frame.coverage(x, y, s) > 0).count();
                let c16 = counts16[i];
                let px16 = [
                    sixteen[i * 4],
                    sixteen[i * 4 + 1],
                    sixteen[i * 4 + 2],
                    sixteen[i * 4 + 3],
                ];
                if (c16 == 0 && k4 == 0) || (c16 == 16 && k4 == 4) {
                    g.a += 1;
                    g.a_max = g.a_max.max(max_diff(gpu[i], px16));
                } else if c16 > 0 && c16 < 16 {
                    let (d_gpu, d_ref) = (max_diff(gpu[i], px16), max_diff(reference[i], px16));
                    g.b += 1;
                    g.gpu_sum += u64::from(d_gpu);
                    g.gpu_max = g.gpu_max.max(d_gpu);
                    g.ref_sum += u64::from(d_ref);
                    g.ref_max = g.ref_max.max(d_ref);
                }
            }
        }
        g
    }

    fn means(&self) -> (f64, f64) {
        let n = self.b.max(1) as f64;
        (self.gpu_sum as f64 / n, self.ref_sum as f64 / n)
    }

    /// Ngân sách G-3: (a) ≤ 3/255; (b) trung bình ≤ `m₄(P) + 3`, lớn nhất ≤ `M₄(P) + 3`.
    fn assert_within_budget(&self, what: &str) {
        let tolerance = path_ref::PIXEL_TOLERANCE;
        let (gpu_mean, ref_mean) = self.means();
        assert!(self.a > 0 && self.b > 0, "{what}: G-3 rỗng: {self:?}");
        assert!(self.a_max <= tolerance, "{what}: G-3 (a): {self:?}");
        assert!(
            gpu_mean <= ref_mean + f64::from(tolerance),
            "{what}: G-3 (b) trung bình {gpu_mean:.2} > {ref_mean:.2} + 3: {self:?}"
        );
        assert!(
            u16::from(self.gpu_max) <= u16::from(self.ref_max) + u16::from(tolerance),
            "{what}: G-3 (b) lớn nhất: {self:?}"
        );
    }
}

/// G-1 (6.1) ở `X4` và `Auto`: dò vị trí mẫu trên device của từng bộ vẽ trước (3.14), rồi sáu ô golden, bốn scale, ảnh GPU =
/// tham chiếu 4 mẫu cùng lưới ≤ 3/255 ở mọi pixel không có mẫu không chắc; cổng loại của mục golden: ≤ 1 % mẫu X4 cách cạnh
/// biên ≤ 1 px. Rồi G-3 so ảnh 16 điểm. Ở `Auto` lớp chính có path nên pass của nó vẽ 4 mẫu.
#[test]
fn path_cells_match_the_msaa4_reference() {
    let _watchdog = crate::gpu::test_watchdog();
    let list = golden_list();
    for msaa in [Msaa::X4, Msaa::Auto] {
        let Some(mut r) = renderer_at(msaa, false) else {
            return;
        };
        require_standard_positions(&r, msaa);
        for (scale, name) in golden_cpu::SCALES {
            let what = format!("{msaa:?} {name}");
            let image = r
                .render(&list, GOLDEN_SIZE, scale, BACKGROUND, None)
                .expect("render");
            assert_eq!(
                (image.width, image.height),
                golden_cpu::path_image_size(scale),
                "{what}"
            );
            assert_eq!(
                r.gpu.drawn_samples,
                [MSAA_SAMPLES],
                "{what}: pass có path vẽ 4 mẫu"
            );
            let gpu = pixels(&image);
            let frame = path_ref::golden_cells(scale, Mode::Msaa4);
            let c = frame.compare(&gpu);
            assert_exact(&what, &c);
            let (bad, near) = frame.uncertain_counts();
            let total = c.compared + c.excluded;
            eprintln!(
                "G-1 {what}: mẫu không chắc {bad}/{near} mẫu gần cạnh = {:.3} %; pixel loại {}/{total} = {:.3} %; \
                 chỉ qua nhờ khoảng trộn {}",
                100.0 * bad as f64 / near.max(1) as f64,
                c.excluded,
                100.0 * c.excluded as f64 / total.max(1) as f64,
                c.interval_only
            );
            assert!(
                near > 0 && bad * 100 <= near,
                "{what}: loại {bad} / {near} mẫu gần cạnh"
            );
            let g3 = G3::measure(&frame, &gpu, scale);
            let (gpu_mean, ref_mean) = g3.means();
            eprintln!(
                "G-3 {what}: pixel {}, loại {}; (a) {} lệch max {}; (b) {} GPU trung bình {gpu_mean:.2} max {}, \
                 tham chiếu 4 mẫu trung bình {ref_mean:.2} max {}",
                g3.pixels, g3.excluded, g3.a, g3.a_max, g3.b, g3.gpu_max, g3.ref_max
            );
            g3.assert_within_budget(&what);
            let d = r.resource_stats().diagnostics;
            assert_eq!(
                (d.paths_dropped, d.paths_deferred, d.effects_degraded),
                (0, 0, 0),
                "{what}"
            );
        }
    }
}

// ------------------------------------------------------------------ bốn ca cạnh của 3.14 và một trạng thái snap, ở `X4`

/// Bộ vẽ `X4` của các ca cạnh, đã dò vị trí mẫu trên device của nó (3.14).
fn x4() -> Option<OffscreenRenderer> {
    let r = renderer_at(Msaa::X4, false)?;
    require_standard_positions(&r, Msaa::X4);
    Some(r)
}

/// Cạnh `(0,0)–(24,8)` qua mẫu chuẩn `(6,2)/16` mỗi 3 px: hai tam giác mực nửa trong suốt chung cạnh đó; 0 pixel loại
/// (đỉnh trên lưới), 0 pixel lệch.
#[test]
fn edge_through_a_standard_sample() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = x4() else { return };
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
    let c = compare_x4(&mut r, &list, Size::new(32.0, 16.0), 1.0);
    assert_exact("X4 cạnh (0,0)–(24,8)", &c);
    assert_eq!(c.excluded, 0);
}

/// Tam giác `(0,0) (40,40) (0,40)` ở 1x: cạnh chéo qua mọi tâm pixel.
#[test]
fn diagonal_through_pixel_centres() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = x4() else { return };
    let mut list = DisplayList::new();
    list.push_path(PathPrimitive::fill(
        polygon(&[[0.0, 0.0], [40.0, 40.0], [0.0, 40.0]]),
        FillRule::NonZero,
        golden_cpu::PATH_INK,
    ));
    let c = compare_x4(&mut r, &list, Size::new(48.0, 48.0), 1.0);
    assert_exact("X4 chéo qua tâm", &c);
    assert_eq!(c.excluded, 0);
}

/// Hình chữ nhật dp `x ∈ [1, 21]` ở 1,5x: cạnh `x = 1,5` và `31,5`.
#[test]
fn vertical_edges_through_pixel_centres() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = x4() else { return };
    let mut list = DisplayList::new();
    list.push_path(PathPrimitive::fill(
        rect_path(1.0, 1.0, 21.0, 11.0),
        FillRule::NonZero,
        golden_cpu::PATH_INK,
    ));
    let c = compare_x4(&mut r, &list, Size::new(26.6, 16.0), 1.5);
    assert_exact("X4 cạnh đứng ở 1,5x", &c);
    assert_eq!(c.compared, 40 * 24);
    assert_eq!(c.excluded, 0);
}

/// Hai tam giác chung đường chéo, mực nửa trong suốt: mỗi mẫu bị phủ đúng một lần, nên cả hình vuông một màu (không mẫu
/// chuẩn nào nằm trên đường chéo `x = y`, nên điều này không phụ thuộc luật hoà của adapter).
#[test]
fn shared_diagonal_counts_each_centre_once() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = x4() else { return };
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
    assert_eq!(r.gpu.drawn_samples, [MSAA_SAMPLES]);
    let frame = reference_in(&list, 1.0, Target::new(48, 48), Mode::Msaa4);
    let c = frame.compare(&pixels(&image));
    assert_exact("X4 đường chéo chung", &c);
    assert_eq!(c.excluded, 0);
    let inside = image.pixel(20, 20);
    for k in 0..40 {
        assert_eq!(
            image.pixel(k, k),
            inside,
            "pixel ({k}, {k}) trên đường chéo"
        );
    }
}

/// Cạnh trái ở giữa hai nút snap quanh mẫu chuẩn `x = 10/16` của cột 10 (`x = 10,625 + 1/512` trên đích rộng 4096) ở
/// `X4`: cả ảnh khớp đúng một trong hai tham chiếu 4 mẫu (cạnh snap về `10,625`, mẫu nằm trên cạnh trái nên được phủ,
/// hoặc về `10,625 + 1/256`, mẫu ngoài cạnh). Ở 4 mẫu cạnh `10,5` của bản 1 mẫu không qua mẫu chuẩn nào, nên hai trạng
/// thái của nó cho cùng một ảnh.
#[test]
fn half_snap_edge_matches_one_snap_state() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = x4() else { return };
    let x0 = 10.625 + 1.0 / 512.0;
    let mut list = DisplayList::new();
    list.push_path(PathPrimitive::fill(
        rect_path(x0, 2.0, 20.0, 14.0),
        FillRule::NonZero,
        golden_cpu::PATH_INK,
    ));
    let image = r
        .render(&list, Size::new(4096.0, 16.0), 1.0, BACKGROUND, None)
        .expect("render");
    assert_eq!(r.gpu.drawn_samples, [MSAA_SAMPLES]);
    let gpu = pixels(&image);
    let target = Target::new(4096, 16);
    let background = golden_cpu::composite([0.0; 4], BACKGROUND);
    let ink = path_ref::solid(golden_cpu::PATH_INK);
    let states: Vec<Vec<[u8; 4]>> = [10.625, 10.625 + 1.0 / 256.0]
        .into_iter()
        .map(|left| {
            let mut frame = Frame::new(target, Mode::Msaa4, background);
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

// ------------------------------------------------------------------ clip 4 mẫu (WP-MSAA 3.9)

/// Path trắng phủ cả đích trong một clip `r`, trên nền đen.
fn path_clip_scene(r: Rect) -> DisplayList {
    path_clips_scene(&[r])
}

/// Mỗi clip của `clips` (theo thứ tự) một nhóm chứa path trắng phủ cả đích: các path cùng lớp, mỗi path một scissor.
fn path_clips_scene(clips: &[Rect]) -> DisplayList {
    let mut list = DisplayList::new();
    for &r in clips {
        let mut content = DisplayList::new();
        content.push_path(PathPrimitive::fill(
            rect_path(-8.0, -8.0, AREA.width + 8.0, AREA.height + 8.0),
            FillRule::NonZero,
            Color::WHITE,
        ));
        list.push_clip(ClipGroup::new(ClipShape::Rect(r), content).expect("clip"));
    }
    list
}

/// Clip của path ở `Off` (một mẫu), tách khỏi [`path_clips_at_four_samples`] và bộ ngẫu nhiên: trên adapter lọt scissor
/// (llvmpipe) hai test đó in `SKIPPED-CAPABILITY` cho phần 4 mẫu, và phần `Off` của [`check_path_clips`] báo sai bằng
/// `panic!`, nên kit đột biến (WP-PATH b8, PA-12, PA-13) cần oracle một mẫu khẳng định bằng `assert*!`. Mỗi cảnh: path
/// trắng phủ cả đích trong một clip, hay hai clip rời nhau liên tiếp (hai lượt `Path` cùng lớp, khác scissor). Ở bốn
/// scale, pixel trong hợp các ô clip ([`clip_pixels`]) phải trắng, ngoài phải đen, đúng từng pixel.
#[test]
fn path_clips_at_one_sample() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer_at(Msaa::Off, false) else {
        return;
    };
    let mut scenes: Vec<Vec<Rect>> = CLIPS.iter().map(|&clip| vec![clip]).collect();
    scenes.push(vec![CLIPS[1], CLIPS[3]]);
    scenes.push(vec![CLIPS[3], CLIPS[0]]);
    for scale in [1.0, 1.25, 1.5, 2.0] {
        for clips in &scenes {
            let image = r
                .render(&path_clips_scene(clips), AREA, scale, Color::BLACK, None)
                .expect("render");
            assert_eq!(r.gpu.drawn_samples, [1], "{clips:?} scale {scale}");
            let size = (image.width, image.height);
            let rects: Vec<_> = clips
                .iter()
                .map(|&clip| clip_pixels(clip, scale, size))
                .collect();
            let wrong: Vec<(u32, u32, [u8; 4])> = (0..size.1)
                .flat_map(|y| (0..size.0).map(move |x| (x, y)))
                .filter_map(|(x, y)| {
                    let inside = rects.iter().any(|p| p.contains(x, y));
                    let want = if inside { [255; 4] } else { [0, 0, 0, 255] };
                    let got = image.pixel(x, y);
                    (got != want).then_some((x, y, got))
                })
                .collect();
            assert!(
                wrong.is_empty(),
                "{clips:?} scale {scale}: {} pixel sai, đầu: {:?}",
                wrong.len(),
                &wrong[..wrong.len().min(8)]
            );
        }
    }
}

/// Vẽ mọi cảnh clip của `msaa_tests` (ô clip lệch lưới, ở gốc, chạm mép, hình nhỏ) ở bốn scale bằng path, và đối chiếu
/// từng pixel với ô clip (`classify_scene`: trong trắng, ngoài đen; lọt chỉ chấp nhận ở hàng kề trên và cột kề trái với
/// mức phủ 1..3 mẫu, kiểu khác thì đỏ). Trả pixel lọt và số cảnh.
fn check_path_clips(r: &mut OffscreenRenderer, msaa: Msaa, samples: u32) -> (Leak, usize) {
    let mut leak = Leak::default();
    let mut scenes = 0;
    for scale in [1.0, 1.25, 1.5, 2.0] {
        for clip in CLIPS {
            let image = r
                .render(&path_clip_scene(clip), AREA, scale, Color::BLACK, None)
                .expect("render");
            assert_eq!(
                r.gpu.drawn_samples,
                [samples],
                "{msaa:?}, {clip:?} scale {scale}"
            );
            let size = (image.width, image.height);
            classify_scene(
                image.rgba.as_chunks::<4>().0,
                size,
                clip_pixels(clip, scale, size),
                SRGB_RESOLVE,
                &mut leak,
            )
            .unwrap_or_else(|e| panic!("{msaa:?}, {clip:?} scale {scale}: {e}"));
            scenes += 1;
        }
    }
    (leak, scenes)
}

/// Một lượt clip 4 mẫu của [`path_clips_at_four_samples`]: cấu hình, adapter của bộ vẽ, kết quả dò scissor (`verdict`,
/// pixel lọt của phép dò `probed`) trên CHÍNH device đã vẽ lượt đó, pixel lọt của các cảnh clip và số cảnh.
#[derive(Debug, Clone)]
struct ClipRun {
    msaa: Msaa,
    adapter: String,
    verdict: Verdict,
    probed: Leak,
    leak: Leak,
    scenes: usize,
}

/// Kết luận của một lượt clip 4 mẫu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ClipOutcome {
    /// Dò sạch và mọi cảnh clip đúng từng pixel.
    Exact,
    /// Dò thấy kiểu lọt đã biết và cảnh clip lọt đúng kiểu đó (hàng kề trên và cột kề trái).
    KnownLeak,
}

/// Kết luận của một lượt theo kết quả dò `verdict`: `Clean` đòi không pixel lọt nào; `KnownLeak` đòi lọt ở cả hàng kề trên
/// và cột kề trái (kiểu lọt khác đã đỏ ở `classify_scene`); `Other` là đỏ. Lỗi nêu cấu hình và adapter của chính lượt đó.
fn judge_clip_run(verdict: &Verdict, run: &ClipRun) -> Result<ClipOutcome, String> {
    let ClipRun {
        msaa,
        adapter,
        leak,
        scenes,
        ..
    } = run;
    match verdict {
        Verdict::Clean if *leak == Leak::default() => Ok(ClipOutcome::Exact),
        Verdict::Clean => Err(format!(
            "{msaa:?} trên \"{adapter}\": dò sạch mà {scenes} cảnh clip lọt {leak:?}"
        )),
        Verdict::KnownLeak if leak.top_row > 0 && leak.left_column > 0 => {
            Ok(ClipOutcome::KnownLeak)
        }
        Verdict::KnownLeak => Err(format!(
            "{msaa:?} trên \"{adapter}\": dò lọt mà cảnh clip không lọt đúng kiểu: {leak:?}"
        )),
        Verdict::Other(detail) => Err(format!(
            "{msaa:?} trên \"{adapter}\": scissor 4 mẫu lệch kiểu lạ: {detail}"
        )),
    }
}

/// Kết luận của từng lượt, theo thứ tự của `runs`, mỗi lượt theo kết quả dò của CHÍNH nó (hai lượt có thể chạy trên hai
/// device khác nhau, kể cả hai adapter khác nhau); lượt đầu không đạt thì trả lỗi của nó.
fn clip_outcomes(runs: &[ClipRun]) -> Result<Vec<ClipOutcome>, String> {
    runs.iter()
        .map(|run| judge_clip_run(&run.verdict, run))
        .collect()
}

/// Mỗi lượt clip được xét theo kết quả dò trên CHÍNH device của nó (review pathb5-r3): hai lượt dò khác nhau (một sạch, một
/// lọt) mà ảnh của mỗi lượt đúng với phép dò của nó thì cả hai đạt; lượt sai thì lỗi nêu đúng adapter của lượt đó. Thuần
/// CPU, không GPU.
#[test]
fn clip_runs_are_judged_by_their_own_probe() {
    let _watchdog = crate::gpu::test_watchdog();
    let leaky = Leak {
        top_row: 3,
        left_column: 2,
        ..Leak::default()
    };
    let run = |msaa, adapter: &str, verdict, leak: &Leak| ClipRun {
        msaa,
        adapter: adapter.to_owned(),
        verdict,
        probed: leak.clone(),
        leak: leak.clone(),
        scenes: 28,
    };
    let clean = Leak::default();
    let (exact, known) = (ClipOutcome::Exact, ClipOutcome::KnownLeak);
    let cases = [
        (
            [
                run(Msaa::X4, "A", Verdict::Clean, &clean),
                run(Msaa::Auto, "A", Verdict::Clean, &clean),
            ],
            vec![exact, exact],
        ),
        (
            [
                run(Msaa::X4, "A", Verdict::Clean, &clean),
                run(Msaa::Auto, "B", Verdict::KnownLeak, &leaky),
            ],
            vec![exact, known],
        ),
        (
            [
                run(Msaa::X4, "B", Verdict::KnownLeak, &leaky),
                run(Msaa::Auto, "A", Verdict::Clean, &clean),
            ],
            vec![known, exact],
        ),
    ];
    for (runs, expected) in cases {
        assert_eq!(clip_outcomes(&runs), Ok(expected), "{runs:?}");
    }
    let wrong = [
        (Verdict::Clean, &leaky, "dò sạch"),
        (Verdict::KnownLeak, &clean, "không lọt đúng kiểu"),
        (Verdict::Other("lạ".into()), &clean, "kiểu lạ"),
    ];
    for (verdict, leak, reason) in wrong {
        let runs = [
            run(Msaa::X4, "A", Verdict::Clean, &clean),
            run(Msaa::Auto, "B", verdict, leak),
        ];
        let err = clip_outcomes(&runs).expect_err(reason);
        assert!(
            err.starts_with("Auto trên \"B\"") && err.contains(reason),
            "{err}"
        );
    }
}

/// Clip của path ở `X4` và `Auto` theo WP-MSAA 3.9. `Off` phải đúng từng pixel trước. Rồi mọi cảnh được vẽ ở 4 mẫu với
/// cả hai cấu hình và phân loại từng pixel (bằng chứng 3: pixel sai chỉ ở hàng kề trên, cột kề trái). Mỗi lượt xét theo
/// phép dò chạy trong lượt này trên device của CHÍNH bộ vẽ đó ([`clip_outcomes`]) và in adapter, kết quả dò của chính nó.
/// Lượt dò `Clean`: không pixel sai nào. Lượt dò `KnownLeak`: phần "đúng từng pixel ở 4 mẫu" của nó được bỏ qua, và test
/// in đúng một dòng `SKIPPED-CAPABILITY: msaa-scissor-leak` nêu từng lượt bị bỏ qua. Kết quả dò khác là đỏ.
#[test]
fn path_clips_at_four_samples() {
    const TEST: &str = "offscreen::path_msaa_tests::path_clips_at_four_samples";
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut off) = renderer_at(Msaa::Off, false) else {
        return;
    };
    let (leak, off_scenes) = check_path_clips(&mut off, Msaa::Off, 1);
    assert_eq!(
        leak,
        Leak::default(),
        "Off: {off_scenes} cảnh clip đúng từng pixel"
    );
    let mut runs = Vec::new();
    for msaa in [Msaa::X4, Msaa::Auto] {
        let Some(mut r) = renderer_at(msaa, false) else {
            return;
        };
        let (verdict, probed) = probe(&r);
        let (leak, scenes) = check_path_clips(&mut r, msaa, MSAA_SAMPLES);
        runs.push(ClipRun {
            msaa,
            adapter: r.adapter_name().to_owned(),
            verdict,
            probed,
            leak,
            scenes,
        });
    }
    for run in &runs {
        let ClipRun {
            msaa,
            adapter,
            verdict,
            probed,
            leak,
            scenes,
        } = run;
        line(&format!(
            "MEASURED path-msaa-clip msaa={msaa:?} adapter=\"{adapter}\" probe={verdict:?} probe_top_row={} \
             probe_left_column={} probe_corner={} scenes={scenes} top_row={} left_column={} corner={}",
            probed.top_row,
            probed.left_column,
            probed.corner,
            leak.top_row,
            leak.left_column,
            leak.corner
        ));
    }
    let outcomes = clip_outcomes(&runs).unwrap_or_else(|e| panic!("{e}"));
    let mut skipped = Vec::new();
    for (run, outcome) in runs.iter().zip(outcomes) {
        match outcome {
            ClipOutcome::Exact => line(&format!(
                "PASS msaa-scissor-exact test={TEST} msaa={:?} adapter=\"{}\" scenes={}",
                run.msaa, run.adapter, run.scenes
            )),
            ClipOutcome::KnownLeak => skipped.push(format!(
                "msaa={:?} adapter=\"{}\" probe=known-leak top_row={} left_column={} corner={} values={}",
                run.msaa,
                run.adapter,
                run.probed.top_row,
                run.probed.left_column,
                run.probed.corner,
                run.probed.values_text()
            )),
        }
    }
    if !skipped.is_empty() {
        line(&format!(
            "SKIPPED-CAPABILITY: msaa-scissor-leak test={TEST} skipped=exact-path-clip-at-4-samples runs={} [{}] \
             evidence: (1) probe ran in this run on the device of each renderer; (2) this line; (3) every \
             path clip scene of each skipped run was drawn at 4 samples in this test and its wrong pixels are only \
             in the row above and the column left of the clip; (4) all {off_scenes} clip scenes are exact at 1 \
             sample, asserted before the probe",
            skipped.len(),
            skipped.join("; ")
        ));
    }
}

// ------------------------------------------------------------------ `Auto`: số mẫu theo pass (3.10)

/// Viewport ở ô `(x, y, w, h)` chứa một hình và, nếu `with_path`, một lục giác path.
fn viewport(x: f32, y: f32, w: f32, h: f32, with_path: bool) -> ViewportPrimitive {
    let mut content = DisplayList::new();
    content.push_rect(RectPrimitive::new(
        Rect::new(Point::new(1.0, 1.0), Size::new(4.0, 4.0)),
        Color::rgb(1.0, 0.2, 0.0),
    ));
    if with_path {
        content.push_path(PathPrimitive::fill(
            regular(6, w / 2.0, h / 2.0, 4.0),
            FillRule::NonZero,
            golden_cpu::PATH_INK,
        ));
    }
    ViewportPrimitive::new(
        Rect::new(Point::new(x, y), Size::new(w, h)),
        Color::rgb(0.0, 0.1, 0.9),
        content,
    )
}

/// Hình 6 × 6 ở góc dưới phải, màu theo `shade`, trong một segment (damage nhỏ của một khung).
fn mark(shade: f32) -> SegmentPrimitive {
    let mut content = DisplayList::new();
    content.push_rect(RectPrimitive::new(
        Rect::new(Point::new(150.0, 86.0), Size::new(6.0, 6.0)),
        Color::rgb(shade, 1.0 - shade, 0.5),
    ));
    SegmentPrimitive::new(SegmentKey(1), content)
}

/// Cảnh của `auto_gives_attachments_only_to_path_layers`: hình nền, ba viewport (A 12 × 12, B 12 × 12, C 20 × 10; path
/// trong A nếu `in_a`), path ở lớp chính nếu `in_root`, và dấu `shade`. Mỗi viewport và path ở lớp chính nằm trong một
/// segment riêng: phần rời của lớp chính so nguyên khối, nên viewport đổi ngoài segment làm bẩn biên của cả phần rời.
fn layered(in_a: bool, in_root: bool, shade: f32) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        Rect::new(Point::new(4.0, 4.0), Size::new(60.0, 30.0)),
        Color::rgb(0.3, 0.6, 0.2),
    ));
    let views = [
        viewport(2.0, 60.0, 12.0, 12.0, in_a),
        viewport(20.0, 60.0, 12.0, 12.0, false),
        viewport(40.0, 60.0, 20.0, 10.0, false),
    ];
    for (key, view) in (2..).zip(views) {
        let mut content = DisplayList::new();
        content.push_viewport(view);
        list.push_segment(SegmentPrimitive::new(SegmentKey(key), content));
    }
    if in_root {
        let mut content = DisplayList::new();
        content.push_path(PathPrimitive::fill(
            regular(7, 100.0, 30.0, 18.0),
            FillRule::NonZero,
            golden_cpu::PATH_INK,
        ));
        list.push_segment(SegmentPrimitive::new(SegmentKey(5), content));
    }
    list.push_segment(mark(shade));
    list
}

/// `Auto` chỉ cấp attachment cho CỠ của pass có path, và chỉ pass đó vẽ 4 mẫu: viewport B cùng cỡ với viewport A có path
/// vẫn 1 mẫu. Khung không path không cấp attachment, không tạo pipeline 4 mẫu nào, và giống `Off` từng byte (I-P1, I-P7).
/// Pass lớp chính không path vẽ 1 mẫu nên khung damage nhỏ có path trong viewport đi P (số mẫu của
/// pass gốc quyết, WP-PATH 3.10; đột biến PA-42 ở `draw.rs` đỏ ở đây); path vào lớp chính thì `R` vẽ lại (F), và hết path
/// thì vẽ lại lần nữa (I-10).
#[test]
fn auto_gives_attachments_only_to_path_layers() {
    let _watchdog = crate::gpu::test_watchdog();
    let (Some(mut off), Some(mut auto)) =
        (renderer_at(Msaa::Off, true), renderer_at(Msaa::Auto, true))
    else {
        return;
    };
    auto.gpu.path_caps = PathCaps {
        partial: true,
        copy_only: false,
    };
    let (mut text_off, mut text_auto) = (text_system(), text_system());
    let (view_a, root) = ((12, 12), SIZE);
    // (path trong A, path ở lớp chính, số mẫu từng pass, cỡ attachment trong pool, texture tạo mới (khung 0 không đếm:
    // đích, `R` và viewport), đường của `R`).
    let frames = [
        (
            false,
            false,
            vec![1, 1, 1, 1],
            vec![],
            0,
            RenderPath::RetainedFull,
        ),
        (
            true,
            false,
            vec![4, 1],
            vec![view_a],
            1,
            RenderPath::RetainedPartial,
        ),
        (
            true,
            false,
            vec![1],
            vec![view_a],
            0,
            RenderPath::RetainedPartial,
        ),
        (
            true,
            true,
            vec![4, 1, 1, 4],
            vec![view_a, root],
            1,
            RenderPath::RetainedFull,
        ),
        (
            false,
            false,
            vec![1, 1, 1, 1],
            vec![view_a, root],
            0,
            RenderPath::RetainedFull,
        ),
        (
            false,
            false,
            vec![1],
            vec![view_a, root],
            0,
            RenderPath::RetainedPartial,
        ),
    ];
    for (frame, (in_a, in_root, samples, targets, created, path)) in frames.into_iter().enumerate()
    {
        let what = format!("khung {frame}, path trong A {in_a}, ở lớp chính {in_root}");
        let list = layered(in_a, in_root, frame as f32 / 8.0);
        let (a, _) = draw(&mut off, &list, SIZE, &mut text_off);
        let (b, work) = draw(&mut auto, &list, SIZE, &mut text_auto);
        let (a, b) = (image(a, &what), image(b, &what));
        assert_eq!(auto.gpu.drawn_samples, samples, "{what}: số mẫu từng pass");
        let held = auto.gpu.msaa_targets();
        assert!(
            held.iter().all(|d| d.samples == MSAA_SAMPLES),
            "{what}: {held:?}"
        );
        let mut sizes: Vec<(u32, u32)> = held.iter().map(|d| d.size).collect();
        sizes.sort_unstable();
        assert_eq!(sizes, targets, "{what}: attachment trong pool");
        if frame > 0 {
            assert_eq!(work.targets_created, created, "{what}: texture tạo mới");
        }
        assert_eq!(work.render_path, Some(path), "{what}: đường của R");
        assert_eq!(degraded(&auto, &work), (0, 0), "{what}");
        if frame == 0 {
            assert_eq!(
                auto.gpu.four_sample_pipelines(),
                0,
                "{what}: không path thì không pipeline 4 mẫu"
            );
            same(&a, &b, &what);
        } else {
            assert!(auto.gpu.four_sample_pipelines() > 0, "{what}");
        }
        if !in_a && !in_root && path == RenderPath::RetainedFull {
            same(&a, &b, &what);
        }
    }
}

/// Chi phí CPU của cờ lớp (`Gpu::msaa_layers`, review pathb5-r1), quan sát bằng cấu trúc nội bộ, không đo thời gian: `Off`
/// trả về trước khi đặt cờ như trước b5, nên vector cờ không bao giờ được cấp phát (dung lượng 0) kể cả khi list có path và
/// viewport; không khung nào chép cờ khi không có attachment (`Off`, khung không path của `Auto`). `X4` xin 4 mẫu cho MỌI
/// pass (review pathb5-r3): không đặt và không chép cờ, kể cả ở khung có attachment. Khung có path ở `Auto` được cấp
/// attachment thì chép: bộ đếm sống.
#[test]
fn layer_flags_cost_nothing_without_attachments() {
    let _watchdog = crate::gpu::test_watchdog();
    let (Some(mut off), Some(mut x4), Some(mut auto)) = (
        renderer_at(Msaa::Off, true),
        renderer_at(Msaa::X4, true),
        renderer_at(Msaa::Auto, true),
    ) else {
        return;
    };
    let (mut text_off, mut text_x4, mut text_auto) = (text_system(), text_system(), text_system());
    let four = [MSAA_SAMPLES; 4];
    for (frame, (in_a, in_root)) in [(true, true), (false, false)].into_iter().enumerate() {
        let what = format!("X4, khung {frame}");
        let (got, _) = draw(
            &mut x4,
            &layered(in_a, in_root, frame as f32 / 8.0),
            SIZE,
            &mut text_x4,
        );
        image(got, &what);
        assert_eq!(x4.gpu.drawn_samples, four, "{what}");
        assert_eq!(
            (x4.gpu.layer_flags_capacity(), x4.gpu.layer_flag_copies),
            (0, 0),
            "{what}: X4 đặt hay chép cờ lớp"
        );
    }
    for (frame, (in_a, in_root)) in [(true, true), (true, false), (false, false)]
        .into_iter()
        .enumerate()
    {
        let what = format!("Off, khung {frame}");
        let (got, _) = draw(
            &mut off,
            &layered(in_a, in_root, frame as f32 / 8.0),
            SIZE,
            &mut text_off,
        );
        image(got, &what);
        assert_eq!(off.gpu.drawn_samples, [1, 1, 1, 1], "{what}");
        assert_eq!(
            (off.gpu.layer_flags_capacity(), off.gpu.layer_flag_copies),
            (0, 0),
            "{what}: Off đặt hay chép cờ lớp"
        );
    }
    for frame in 0..2 {
        let what = format!("Auto, khung không path {frame}");
        let (got, _) = draw(
            &mut auto,
            &layered(false, false, frame as f32 / 8.0),
            SIZE,
            &mut text_auto,
        );
        image(got, &what);
        assert_eq!(auto.gpu.drawn_samples, [1, 1, 1, 1], "{what}");
        assert_eq!(
            auto.gpu.layer_flag_copies, 0,
            "{what}: chép cờ lớp khi không có attachment"
        );
    }
    let (got, _) = draw(&mut auto, &layered(true, false, 0.5), SIZE, &mut text_auto);
    image(got, "Auto, path trong A");
    assert_eq!(auto.gpu.drawn_samples, [MSAA_SAMPLES, 1, 1, 1]);
    assert!(
        auto.gpu.layer_flag_copies > 0,
        "Auto, path trong A: khung có attachment phải chép cờ"
    );
}

// ------------------------------------------------------------------ I-P1 ở `Auto` trên đồng hồ ảo

/// Bước của đồng hồ ảo mỗi khung: ô rảnh hết tuổi (`T_IDLE` = 1 s) ở cuối khung thứ hai không dùng nó, trước khi luật số
/// khung (`idle > N_IDLE` = 2) thả nó: luật thời gian quyết, tất định.
const CLOCK_STEP: std::time::Duration = std::time::Duration::from_millis(600);

/// `m` viewport 12 × 12 dp xếp hàng 20, mỗi cái chứa một hình, cộng một hình UI (bố cục cảnh `viewports` của `rt1_ab`).
fn viewport_row(m: usize) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        Rect::new(Point::new(0.0, 60.0), Size::new(30.0, 10.0)),
        Color::WHITE,
    ));
    for i in 0..m {
        let mut content = DisplayList::new();
        content.push_rect(RectPrimitive::new(
            Rect::new(Point::new(2.0, 2.0), Size::new(6.0, 6.0)),
            Color::rgb(1.0, 0.0, 0.0),
        ));
        let (x, y) = ((i % 20) as f32 * 15.0, (i / 20) as f32 * 15.0);
        list.push_viewport(ViewportPrimitive::new(
            Rect::new(Point::new(x, y), Size::new(12.0, 12.0)),
            Color::rgb(0.0, 0.0, 1.0),
            content,
        ));
    }
    list
}

/// Cảnh không path có gradient, bóng và chữ, ở lớp chính và trong một viewport.
fn effects_scene() -> DisplayList {
    use crate::display_list::TextPrimitive;
    use crate::graphics::effect::BoxShadow;
    use crate::graphics::gradient::{GradientStop, LinearGradient, Paint, Spread};
    use crate::text::TextStyle;
    let shapes = || {
        let mut list = DisplayList::new();
        let linear = LinearGradient::new(
            Point::new(4.0, 0.0),
            Point::new(44.0, 0.0),
            vec![
                GradientStop::new(0.0, Color::rgb(1.0, 0.0, 0.0)),
                GradientStop::new(1.0, Color::rgb(0.0, 0.0, 1.0)),
            ],
            Spread::Clamp,
        )
        .expect("gradient");
        list.push_rect(
            RectPrimitive::new(
                Rect::new(Point::new(4.0, 4.0), Size::new(40.0, 20.0)),
                Color::WHITE,
            )
            .rounded(4.0)
            .with_paint(Paint::Linear(linear))
            .with_shadow(BoxShadow::new(
                Point::new(3.0, 3.0),
                2.5,
                Color::new(0.0, 0.0, 0.0, 0.6),
            )),
        );
        list.push_text(TextPrimitive::new(
            Point::new(4.0, 30.0),
            "Xin chào",
            Color::WHITE,
            TextStyle::new(14.0),
        ));
        list
    };
    let mut list = shapes();
    list.push_viewport(ViewportPrimitive::new(
        Rect::new(Point::new(80.0, 2.0), Size::new(70.0, 56.0)),
        Color::rgb(0.2, 0.2, 0.3),
        shapes(),
    ));
    list
}

/// Bộ đếm I-P1 của một khung (6.3): của lần thử, và của bộ vẽ sau lần thử.
#[derive(Debug, PartialEq)]
struct Ip1 {
    passes: u32,
    batches: u64,
    instance_bytes: u64,
    buffers_created: u64,
    targets_created: u64,
    submits: u32,
    render_path: Option<RenderPath>,
    transient_peak_bytes: u64,
    effects_degraded: u64,
    gpu_bytes_held: u64,
    viewport_textures: usize,
    scene_target_bytes: u64,
}

impl Ip1 {
    fn of(r: &OffscreenRenderer, w: &FrameWork) -> Self {
        let stats = r.resource_stats();
        Self {
            passes: w.passes,
            batches: w.batches,
            instance_bytes: w.instance_bytes,
            buffers_created: w.buffers_created,
            targets_created: w.targets_created,
            submits: w.submits,
            render_path: w.render_path,
            transient_peak_bytes: w.transient_peak_bytes,
            effects_degraded: w.effects_degraded,
            gpu_bytes_held: stats.gpu_bytes_held,
            viewport_textures: stats.viewport_textures,
            scene_target_bytes: stats.scene_target_bytes,
        }
    }
}

/// I-P1 ở `Auto` trên đồng hồ ảo (review pathb5-r1, mục 2). `rt1_ab` vẽ bằng `render` (đồng hồ thật), nên số texture tạo
/// mới và byte giữ ở đó phụ thuộc thời gian giữa hai khung (ô rảnh hết tuổi sau `T_IDLE`) và không so được giữa hai lượt.
/// Ở đây một chuỗi khung không path (hình, gradient, bóng, chữ, 0 tới 20 viewport ở ba scale; có và không `R`) được vẽ bằng
/// `render_attempt` (đường của `render`, chỉ khác nguồn thời gian) với đồng hồ tiến đúng [`CLOCK_STEP`] mỗi khung, ở `Off`
/// và `Auto`. Mỗi khung: ảnh giống từng byte và đủ bộ đếm I-P1 bằng nhau (pass, lượt, byte instance, buffer tạo, texture
/// tạo, submit, đường của `R`, đỉnh byte tạm, hạ mẫu, byte GPU giữ, texture viewport giữ, byte `R`). Pool phải thả ô rảnh
/// theo TUỔI ở khung rảnh thứ hai (luật thời gian có chạy; đồng hồ đứng yên thì chỉ thả ở khung thứ ba). Cuối mỗi cặp:
/// không pipeline 4 mẫu, không pipeline path nào, cùng pipeline gradient và bóng.
#[test]
fn auto_path_free_counters_equal_off_on_a_virtual_clock() {
    let _watchdog = crate::gpu::test_watchdog();
    let row = Size::new(320.0, 80.0);
    let (mut frames, mut created, mut buffers, mut submits, mut aged_out) = (0, 0, 0, 0, 0);
    for retained in [false, true] {
        let (Some(mut off), Some(mut auto)) = (
            renderer_at(Msaa::Off, retained),
            renderer_at(Msaa::Auto, retained),
        ) else {
            return;
        };
        let (mut text_off, mut text_auto) = (text_system(), text_system());
        let mut cases: Vec<(String, DisplayList, Size, f32)> = Vec::new();
        if retained {
            for m in [0, 2, 20] {
                for scale in [1.0, 1.5] {
                    for again in [false, true] {
                        let name = format!("R m{m} {scale}x {again}");
                        cases.push((name, viewport_row(m), row, scale));
                    }
                }
            }
            for shade in [0.0, 0.5] {
                cases.push((
                    format!("R layered {shade}"),
                    layered(false, false, shade),
                    AREA,
                    1.0,
                ));
            }
        } else {
            for scale in [1.0, 1.5, 2.0] {
                cases.push((format!("free {scale}x"), path_free_scene(), AREA, scale));
                cases.push((format!("effects {scale}x"), effects_scene(), AREA, scale));
                for m in [0, 1, 15, 16, 20] {
                    cases.push((format!("m{m} {scale}x"), viewport_row(m), row, scale));
                }
            }
            for idle in 1..=3 {
                cases.push((format!("idle {idle}"), path_free_scene(), AREA, 1.0));
            }
            cases.push(("m15 again".into(), viewport_row(15), row, 1.0));
        }
        let clock = std::cell::Cell::new(Instant::now());
        let now = || clock.get();
        let mut held_before = 0;
        for (attempt, (name, list, size, scale)) in (1_u64..).zip(&cases) {
            let what = format!("{name} (khung {attempt})");
            let level = ProfileLevel::Counters;
            let (a, wa) = off.render_attempt(
                attempt,
                level,
                list,
                *size,
                *scale,
                BACKGROUND,
                Some(&mut text_off),
                &now,
            );
            let (b, wb) = auto.render_attempt(
                attempt,
                level,
                list,
                *size,
                *scale,
                BACKGROUND,
                Some(&mut text_auto),
                &now,
            );
            clock.set(clock.get() + CLOCK_STEP);
            let (a, b) = (image(a, &what), image(b, &what));
            same(&a, &b, &what);
            let (c_off, c_auto) = (Ip1::of(&off, &wa), Ip1::of(&auto, &wb));
            assert_eq!(c_off, c_auto, "{what}: bộ đếm I-P1 Off ↔ Auto");
            assert_eq!(c_auto.effects_degraded, 0, "{what}");
            // Ô của `m20 2x` hết tuổi ở cuối khung rảnh thứ hai (1,2 s); luật số khung chỉ thả ở khung thứ ba.
            if name == "idle 2" && c_auto.viewport_textures < held_before {
                aged_out += 1;
            }
            held_before = c_auto.viewport_textures;
            frames += 1;
            created += c_auto.targets_created;
            buffers += c_auto.buffers_created;
            submits += u64::from(c_auto.submits);
        }
        assert_eq!(
            auto.gpu.four_sample_pipelines(),
            0,
            "R {retained}: pipeline 4 mẫu"
        );
        for r in [&off, &auto] {
            assert!(
                !r.gpu.path_pipeline_created(),
                "R {retained}: pipeline path"
            );
        }
        assert_eq!(
            (
                off.gpu.paint_pipeline_created(),
                off.gpu.shadow_pipeline_created()
            ),
            (
                auto.gpu.paint_pipeline_created(),
                auto.gpu.shadow_pipeline_created()
            ),
            "R {retained}: pipeline gradient, bóng"
        );
    }
    eprintln!(
        "MEASURED path b5 virtual-clock auto-vs-off frames={frames} targets_created={created} \
         buffers_created={buffers} submits={submits} aged_out={aged_out}"
    );
    assert!(
        aged_out > 0,
        "pool phải thả ô rảnh theo tuổi ít nhất một lần"
    );
}

/// Chuyển tiếp "có path → không path" ở `Auto` (review pathb5-r4, mục 1). I-P1 so với `Off` một chuỗi chưa từng có khung 4
/// mẫu. Sau một khung có path vẽ 4 mẫu (path trong viewport A và ở lớp chính), hai attachment của nó (cỡ A và cỡ đích) ở lại
/// pool như ô rảnh: khung không path không hỏi ngân sách và không đụng pool (`msaa_attachments`), nên chúng không bị thả
/// ngay mà theo thang thả ô rảnh chung với texture viewport (`PoolBook::end_frame`: `idle > N_IDLE` = 2 hoặc tuổi `≥ T_IDLE`
/// = 1 s). Trong lúc đó byte GPU giữ cao hơn `Off` đúng bằng byte hai attachment. Hai đồng hồ ảo: bước [`CLOCK_STEP`] (luật
/// thời gian thả ở khung không path thứ hai) và đứng yên (luật số khung thả ở khung không path thứ ba). Từ khung thả trở đi:
/// không còn attachment, byte giữ bằng `Off`. Mọi khung: texture viewport và byte `R` bằng `Off`, không hạ mẫu; mọi khung
/// không path: ảnh giống `Off` từng byte.
#[test]
fn auto_attachments_after_a_path_frame_age_out_like_off() {
    let _watchdog = crate::gpu::test_watchdog();
    let (view_a, root) = ((12, 12), SIZE);
    let pair = attachment_bytes(view_a) + attachment_bytes(root);
    for (step, released_at) in [(CLOCK_STEP, 2), (std::time::Duration::ZERO, 3)] {
        let (Some(mut off), Some(mut auto)) =
            (renderer_at(Msaa::Off, true), renderer_at(Msaa::Auto, true))
        else {
            return;
        };
        let (mut text_off, mut text_auto) = (text_system(), text_system());
        let clock = std::cell::Cell::new(Instant::now());
        let now = || clock.get();
        for frame in 0..=4_u64 {
            let with_path = frame == 0;
            let what = format!("bước {step:?}, khung {frame}, path {with_path}");
            let list = layered(with_path, with_path, frame as f32 / 8.0);
            let level = ProfileLevel::Counters;
            let (a, _) = off.render_attempt(
                frame + 1,
                level,
                &list,
                AREA,
                1.0,
                BACKGROUND,
                Some(&mut text_off),
                &now,
            );
            let (b, work) = auto.render_attempt(
                frame + 1,
                level,
                &list,
                AREA,
                1.0,
                BACKGROUND,
                Some(&mut text_auto),
                &now,
            );
            clock.set(clock.get() + step);
            let (a, b) = (image(a, &what), image(b, &what));
            assert_eq!(degraded(&auto, &work), (0, 0), "{what}");
            if with_path {
                assert_eq!(
                    auto.gpu.drawn_samples,
                    [4, 1, 1, 4],
                    "{what}: số mẫu từng pass"
                );
            } else {
                assert_eq!(
                    auto.gpu.drawn_samples,
                    [1, 1, 1, 1],
                    "{what}: số mẫu từng pass"
                );
                same(&a, &b, &what);
            }
            let mut sizes: Vec<(u32, u32)> =
                auto.gpu.msaa_targets().iter().map(|d| d.size).collect();
            sizes.sort_unstable();
            let (s_off, s_auto) = (off.resource_stats(), auto.resource_stats());
            let (want_sizes, extra) = if frame < released_at {
                (vec![view_a, root], pair)
            } else {
                (vec![], 0)
            };
            assert_eq!(sizes, want_sizes, "{what}: attachment trong pool");
            assert_eq!(
                s_auto.gpu_bytes_held,
                s_off.gpu_bytes_held + extra,
                "{what}: byte GPU giữ Auto = Off + attachment còn giữ"
            );
            assert_eq!(
                (s_auto.viewport_textures, s_auto.scene_target_bytes),
                (s_off.viewport_textures, s_off.scene_target_bytes),
                "{what}: texture viewport, byte R"
            );
        }
    }
}

/// Cảnh có path của các ca ngân sách: hình nền, sao 7 cánh, nét zigzag, dấu `shade` (path nhỏ ở góc dưới phải, trong một
/// segment). Mực đục: ở 1 mẫu mỗi pixel là mực hoặc nền, nên vẽ lại một phần (P) cho cùng ảnh với vẽ toàn bộ.
fn path_scene(shade: f32) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        Rect::new(Point::new(4.0, 4.0), Size::new(60.0, 30.0)),
        Color::rgb(0.3, 0.6, 0.2),
    ));
    list.push_path(PathPrimitive::fill(
        regular(7, 100.0, 40.0, 30.0),
        FillRule::NonZero,
        golden_cpu::PATH_INK,
    ));
    list.push_path(PathPrimitive::stroke(
        polygon(&[[10.0, 60.0], [30.0, 80.0], [50.0, 60.0], [70.0, 80.0]]),
        crate::graphics::path::StrokeStyle::new(3.0).expect("style"),
        Color::rgb(0.2, 0.3, 0.9),
    ));
    let mut corner = DisplayList::new();
    corner.push_path(PathPrimitive::fill(
        polygon(&[[148.0, 84.0], [157.3, 86.0], [151.0, 94.4]]),
        FillRule::NonZero,
        Color::rgb(shade, 1.0 - shade, 0.5),
    ));
    list.push_segment(SegmentPrimitive::new(SegmentKey(7), corner));
    list
}

/// Cảnh không path cùng bố cục nền.
fn path_free_scene() -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        Rect::new(Point::new(4.0, 4.0), Size::new(60.0, 30.0)),
        Color::rgb(0.3, 0.6, 0.2),
    ));
    list
}

/// `Auto` khi ngân sách thiếu: trần vừa đúng (đích + phần giữ cố định + instance + một attachment) thì pass có path vẽ 4
/// mẫu; thiếu MỘT byte thì vẽ 1 mẫu (path răng cưa), ảnh giống `Off` từng byte, không tạo attachment, đếm
/// `effects_degraded` đúng một lần mỗi khung. Khung không path dưới cùng trần không đếm gì (không xin attachment).
#[test]
fn auto_short_budget_draws_paths_aliased_and_counts_once() {
    let _watchdog = crate::gpu::test_watchdog();
    let list = path_scene(0.0);
    for short in [0, 1] {
        let (Some(mut off), Some(mut auto)) = (
            renderer_at(Msaa::Off, false),
            renderer_at(Msaa::Auto, false),
        ) else {
            return;
        };
        let (mut text_off, mut text_auto) = (text_system(), text_system());
        let what = format!("thiếu {short} byte");
        let (reference, off_work) = draw(&mut off, &list, SIZE, &mut text_off);
        let reference = image(reference, &what);
        let budget = fixed_bytes(&auto)
            + target_bytes(SIZE)
            + off_work.instance_bytes
            + attachment_bytes(SIZE)
            - short;
        auto.set_budget(ResourceBudget::new(budget, u64::MAX));
        for frame in 1..=2 {
            let what = format!("{what}, khung {frame}");
            let (got, work) = draw(&mut auto, &list, SIZE, &mut text_auto);
            let got = image(got, &what);
            if short == 0 {
                assert_eq!(auto.gpu.drawn_samples, [MSAA_SAMPLES], "{what}");
                assert_eq!(degraded(&auto, &work), (0, 0), "{what}");
                assert_eq!(auto.gpu.pool_bytes().2, attachment_bytes(SIZE), "{what}");
                assert!(
                    reference.max_channel_diff(&got).is_some_and(|d| d > 0),
                    "{what}: path 4 mẫu phải khác ảnh 1 mẫu ở mép"
                );
            } else {
                assert_eq!(auto.gpu.drawn_samples, [1], "{what}");
                assert_eq!(degraded(&auto, &work), (1, frame), "{what}");
                assert_eq!(work.targets_created, 0, "{what}: không tạo attachment");
                assert_eq!(
                    auto.gpu.four_sample_pipelines(),
                    0,
                    "{what}: pipeline 4 mẫu khi thiếu chỗ"
                );
                assert_eq!(auto.gpu.pool_bytes().2, 0, "{what}: không giữ attachment");
                same(&reference, &got, &what);
            }
        }
        let (got, work) = draw(&mut auto, &path_free_scene(), SIZE, &mut text_auto);
        image(got, "khung không path");
        assert_eq!(auto.gpu.drawn_samples, [1], "{what}: khung không path");
        assert_eq!(
            degraded(&auto, &work),
            (0, 2 * short),
            "{what}: khung không path không đếm"
        );
    }
}

/// Ngân sách được xin cho CẢ nhóm attachment của khung (review pathb5-r2; ca khoá hành vi, xanh ngay với mã đúng): path ở
/// lớp chính (attachment cỡ đích) và trong viewport A (attachment 12 × 12). Trần đo được là tổng GPU lúc cấp attachment
/// cuối, đọc ở nhật ký nhận chỗ (`admit_log`) của một bộ vẽ không trần. Trần đúng bằng tổng đó: hai pass có path vẽ 4 mẫu.
/// Thiếu MỘT byte: mỗi attachment riêng lẻ vẫn vừa (tổng trừ attachment kia nằm dưới trần) nhưng cả nhóm không, nên mọi
/// pass vẽ 1 mẫu, ảnh giống `Off` từng byte, `effects_degraded` đúng một mỗi khung, không giữ attachment, không pipeline 4
/// mẫu. Đột biến xin chỗ cho từng attachment riêng lẻ làm ca thiếu một byte đỏ.
#[test]
fn auto_short_budget_lowers_the_whole_attachment_group() {
    use crate::gpu::AdmitItem;
    use crate::gpu::admit_log::{self, Step};
    let _watchdog = crate::gpu::test_watchdog();
    let list = layered(true, true, 0.0);
    let (view_a, wide, single) = ((12, 12), [MSAA_SAMPLES, 1, 1, MSAA_SAMPLES], [1, 1, 1, 1]);
    let needed = {
        let Some(mut probe) = renderer_at(Msaa::Auto, false) else {
            return;
        };
        let mut text = text_system();
        admit_log::start();
        let (got, _) = draw(&mut probe, &list, SIZE, &mut text);
        let log = admit_log::take();
        image(got, "đo trần");
        assert_eq!(probe.gpu.drawn_samples, wide, "đo trần");
        let grants: Vec<u64> = log
            .steps
            .iter()
            .filter(|&&(step, _, _)| step == Step::Grant(AdmitItem::Attachment))
            .map(|&(_, total, _)| total)
            .collect();
        assert_eq!(grants.len(), 2, "đo trần: hai attachment {grants:?}");
        grants[1]
    };
    for short in [0, 1] {
        let (Some(mut off), Some(mut auto)) = (
            renderer_at(Msaa::Off, false),
            renderer_at(Msaa::Auto, false),
        ) else {
            return;
        };
        let (mut text_off, mut text_auto) = (text_system(), text_system());
        let budget = needed - short;
        for alone in [attachment_bytes(view_a), attachment_bytes(SIZE)] {
            assert!(
                needed - alone <= budget,
                "thiếu {short} byte: một attachment riêng lẻ phải vừa"
            );
        }
        auto.set_budget(ResourceBudget::new(budget, u64::MAX));
        println!(
            "MEASURED path-msaa-group budget={budget} short={short} attachments={}+{}",
            attachment_bytes(SIZE),
            attachment_bytes(view_a)
        );
        for frame in 1..=2 {
            let what = format!("thiếu {short} byte, khung {frame}");
            let (reference, _) = draw(&mut off, &list, SIZE, &mut text_off);
            let reference = image(reference, &what);
            let (got, work) = draw(&mut auto, &list, SIZE, &mut text_auto);
            let got = image(got, &what);
            if short == 0 {
                assert_eq!(auto.gpu.drawn_samples, wide, "{what}");
                assert_eq!(degraded(&auto, &work), (0, 0), "{what}");
                let mut held: Vec<(u32, u32)> =
                    auto.gpu.msaa_targets().iter().map(|d| d.size).collect();
                held.sort_unstable();
                assert_eq!(held, [view_a, SIZE], "{what}: attachment trong pool");
            } else {
                assert_eq!(auto.gpu.drawn_samples, single, "{what}: mọi pass 1 mẫu");
                assert_eq!(degraded(&auto, &work), (1, frame), "{what}");
                let held = auto.gpu.msaa_targets();
                assert!(held.is_empty(), "{what}: giữ attachment {held:?}");
                assert_eq!(
                    auto.gpu.four_sample_pipelines(),
                    0,
                    "{what}: pipeline 4 mẫu khi thiếu chỗ"
                );
                same(&reference, &got, &what);
            }
        }
    }
}

/// Nhánh lỗi của lần cấp attachment (review pathb5-r2): phép chọn số mẫu cho chỗ nhưng một lần cấp bị từ chối (`TooLarge`
/// tiêm qua `Gpu::attachment_fault`; cảnh thật không tái hiện được vì phép chọn đã cộng byte của mọi mô tả) thì cả khung vẽ
/// 1 mẫu, giống `Off` từng byte, đếm `effects_degraded` một lần, và KHÔNG tạo biến thể 4 mẫu nào của pipeline: chúng chỉ được
/// tạo sau khi cấp được CẢ nhóm attachment. Khung sau không lỗi thì vẽ 4 mẫu và tạo chúng. Hai cảnh: một attachment (lỗi ở
/// attachment duy nhất) và hai attachment khác cỡ (path ở lớp chính và trong viewport A; lỗi ở attachment thứ hai, sau khi
/// attachment đầu đã được cấp).
#[test]
fn failed_attachment_creates_no_four_sample_pipeline() {
    let _watchdog = crate::gpu::test_watchdog();
    let cases = [
        (path_scene(0.0), 0, vec![1], vec![MSAA_SAMPLES]),
        (
            layered(true, true, 0.0),
            1,
            vec![1, 1, 1, 1],
            vec![MSAA_SAMPLES, 1, 1, MSAA_SAMPLES],
        ),
    ];
    for (list, fault, single, wide) in cases {
        let (Some(mut off), Some(mut auto)) = (
            renderer_at(Msaa::Off, false),
            renderer_at(Msaa::Auto, false),
        ) else {
            return;
        };
        let (mut text_off, mut text_auto) = (text_system(), text_system());
        let what = format!("lỗi ở attachment {fault}");
        let (reference, _) = draw(&mut off, &list, SIZE, &mut text_off);
        let reference = image(reference, &what);
        auto.gpu.attachment_fault = Some(fault);
        let (got, work) = draw(&mut auto, &list, SIZE, &mut text_auto);
        let got = image(got, &what);
        assert_eq!(
            auto.gpu.attachment_fault, None,
            "{what}: lỗi tiêm chưa dùng"
        );
        assert_eq!(auto.gpu.drawn_samples, single, "{what}");
        assert_eq!(degraded(&auto, &work), (1, 1), "{what}");
        assert_eq!(
            auto.gpu.four_sample_pipelines(),
            0,
            "{what}: pipeline 4 mẫu khi không cấp được attachment"
        );
        same(&reference, &got, &what);
        let what = format!("{what}, khung sau");
        let (got, work) = draw(&mut auto, &list, SIZE, &mut text_auto);
        image(got, &what);
        assert_eq!(auto.gpu.drawn_samples, wide, "{what}");
        assert_eq!(degraded(&auto, &work), (0, 1), "{what}");
        assert!(auto.gpu.four_sample_pipelines() > 0, "{what}");
    }
}

/// Lỗi GPU BẤT ĐỒNG BỘ của attachment (review pathb5-r3; ca khoá hành vi). Pool cấp ĐỒNG BỘ được cả nhóm (sổ còn chỗ,
/// `create_texture` trả về) nên biến thể 4 mẫu của pipeline cảnh được tạo ngay sau lần cấp cuối và khung vẽ 4 mẫu; GPU chỉ
/// báo lỗi qua error scope của lần thử, đọc SAU khi khung đã encode và submit (`Gpu::finish_attachments`; tiêm bằng
/// `OffscreenRenderer::force_scope_error`, chỉ bật cờ lỗi của scope, ảnh vẫn trả về). Hành vi được khoá: pipeline 4 mẫu đã
/// tạo được GIỮ, cùng số loại với bộ vẽ không lỗi (pipeline không gắn với texture attachment nào); attachment lỗi bị thả;
/// [`RETRY_AFTER_FRAMES`] khung sau vẽ 1 mẫu (giống `Off` từng byte, đếm hạ mẫu, không tạo attachment, không thêm pipeline
/// 4 mẫu nào); khung thử lại vẽ 4 mẫu với cùng các pipeline đó. Nhánh lỗi ĐỒNG BỘ (không tạo pipeline 4 mẫu nào) là
/// [`failed_attachment_creates_no_four_sample_pipeline`].
#[test]
fn async_attachment_error_keeps_the_four_sample_pipelines() {
    use crate::gpu::RETRY_AFTER_FRAMES;
    let _watchdog = crate::gpu::test_watchdog();
    let list = path_scene(0.0);
    let (Some(mut clean), Some(mut off), Some(mut auto)) = (
        renderer_at(Msaa::Auto, false),
        renderer_at(Msaa::Off, false),
        renderer_at(Msaa::Auto, false),
    ) else {
        return;
    };
    let (mut text_clean, mut text_off, mut text_auto) =
        (text_system(), text_system(), text_system());
    image(
        draw(&mut clean, &list, SIZE, &mut text_clean).0,
        "không lỗi",
    );
    let made = clean.gpu.four_sample_pipelines();
    assert!(made > 0, "không lỗi: khung có path tạo pipeline 4 mẫu");
    let reference = image(draw(&mut off, &list, SIZE, &mut text_off).0, "Off");
    OffscreenRenderer::force_scope_error();
    let (got, work) = draw(&mut auto, &list, SIZE, &mut text_auto);
    image(got, "lỗi scope");
    assert_eq!(
        auto.gpu.drawn_samples,
        [MSAA_SAMPLES],
        "lỗi scope: khung đã vẽ 4 mẫu trước khi biết lỗi"
    );
    assert_eq!(
        degraded(&auto, &work),
        (0, 0),
        "lỗi scope: khung không hạ mẫu"
    );
    assert_eq!(
        auto.gpu.four_sample_pipelines(),
        made,
        "lỗi scope: pipeline 4 mẫu đã tạo trước khi biết lỗi, giữ lại"
    );
    let held = auto.gpu.msaa_targets();
    assert!(
        held.is_empty(),
        "lỗi scope: attachment lỗi phải bị thả, còn {held:?}"
    );
    for i in 1..=u64::from(RETRY_AFTER_FRAMES) {
        let what = format!("khung chờ {i}");
        let (got, work) = draw(&mut auto, &list, SIZE, &mut text_auto);
        let got = image(got, &what);
        assert_eq!(auto.gpu.drawn_samples, [1], "{what}");
        assert_eq!(degraded(&auto, &work), (1, i), "{what}");
        assert_eq!(work.targets_created, 0, "{what}: không tạo attachment");
        assert_eq!(auto.gpu.four_sample_pipelines(), made, "{what}");
        same(&reference, &got, &what);
    }
    let (got, work) = draw(&mut auto, &list, SIZE, &mut text_auto);
    image(got, "thử lại");
    assert_eq!(auto.gpu.drawn_samples, [MSAA_SAMPLES], "thử lại");
    assert_eq!(work.effects_degraded, 0, "thử lại");
    assert_eq!(auto.gpu.four_sample_pipelines(), made, "thử lại");
}

/// I-10 có path (WP-PATH 3.10; WP-MSAA 6.5 `four_to_one_samples_redraws_everything`): `R` vẽ ở 4 mẫu, rồi ngân sách hạ tới
/// N4 và khung sau chỉ đổi path nhỏ ở góc. Khung 1 mẫu phải vẽ lại toàn bộ (F, `scene_seeds` + 1): ảnh giống `Off` từng
/// byte, kể cả mép path không đổi (path là primitive đầu tiên mà ảnh 4 mẫu khác ảnh 1 mẫu, nên dùng lại pixel nào của `R`
/// cũng lộ ra ở đây). Ca đầu tắt P và C; ca thứ hai bật cả hai như sản phẩm: khung đổi số mẫu vẫn F, khung 1 mẫu kế tiếp mới đi P, và cũng giống `Off`. Chạy ở `X4` và ở `Auto`.
#[test]
fn degrading_to_one_sample_redraws_every_path() {
    let _watchdog = crate::gpu::test_watchdog();
    for msaa in [Msaa::X4, Msaa::Auto] {
        for partial in [false, true] {
            let what = format!("{msaa:?}, năng lực P {partial}");
            let (Some(mut off), Some(mut m)) =
                (renderer_at(Msaa::Off, true), renderer_at(msaa, true))
            else {
                return;
            };
            let (mut text_off, mut text_m) = (text_system(), text_system());
            let (first, work) = draw(&mut off, &path_scene(0.0), SIZE, &mut text_off);
            image(first, &what);
            let (wide, _) = draw(&mut m, &path_scene(0.0), SIZE, &mut text_m);
            image(wide, &what);
            assert_eq!(
                m.gpu.drawn_samples,
                [MSAA_SAMPLES],
                "{what}: khung 1 rộng chỗ"
            );
            m.gpu.release_idle_viewports();
            let scene = u64::from(SIZE.0) * u64::from(SIZE.1) * 4;
            for r in [&off, &m] {
                assert_eq!(r.gpu.pool_bytes(), (scene, 0, scene), "{what}: chỉ còn R");
            }
            let max =
                fixed_bytes(&m) + target_bytes(SIZE) + work.instance_bytes + attachment_bytes(SIZE)
                    - 1;
            for r in [&mut off, &mut m] {
                r.set_budget(ResourceBudget::new(max, u64::MAX));
            }
            m.gpu.path_caps = PathCaps {
                partial,
                copy_only: partial,
            };
            let seeds = m.gpu.retained.counters().seeds;
            let (a, _) = draw(&mut off, &path_scene(1.0), SIZE, &mut text_off);
            let (b, work) = draw(&mut m, &path_scene(1.0), SIZE, &mut text_m);
            let (a, b) = (image(a, &what), image(b, &what));
            assert_eq!(m.gpu.drawn_samples, [1], "{what}");
            assert_eq!(degraded(&m, &work).0, 1, "{what}");
            assert_eq!(work.render_path, Some(RenderPath::RetainedFull), "{what}");
            assert_eq!(
                m.gpu.retained.counters().seeds - seeds,
                1,
                "{what}: gieo lại R"
            );
            same(&a, &b, &what);
            let what = format!("{what}, khung sau");
            let (a, _) = draw(&mut off, &path_scene(0.5), SIZE, &mut text_off);
            let (b, work) = draw(&mut m, &path_scene(0.5), SIZE, &mut text_m);
            let (a, b) = (image(a, &what), image(b, &what));
            let expected = if partial {
                RenderPath::RetainedPartial
            } else {
                RenderPath::RetainedFull
            };
            assert_eq!(work.render_path, Some(expected), "{what}");
            assert_eq!(m.gpu.drawn_samples, [1], "{what}");
            same(&a, &b, &what);
        }
    }
}

// ------------------------------------------------------------------ damage và `R` ở 4 mẫu (b6, 3.10, 3.12)

/// Một khung `AREA` ở `scale`, không chữ, qua `render_attempt` với đồng hồ đứng yên (`START`: ô rảnh của pool chỉ già theo
/// số khung) ở mức `Counters`; lần thử phải thành công.
fn draw_at(
    r: &mut OffscreenRenderer,
    list: &DisplayList,
    scale: f32,
    what: &str,
) -> (Image, FrameWork) {
    let (result, work) = r.render_attempt(
        1,
        ProfileLevel::Counters,
        list,
        AREA,
        scale,
        BACKGROUND,
        None,
        &|| *START,
    );
    (image(result, what), work)
}

/// Số mẫu của pass lớp chính trong khung vừa vẽ (pass cuối của `drawn_samples`; viewport vẽ trước); `None` khi khung không
/// vẽ pass nào (vd. đường C chỉ chép `R`).
fn root_samples(r: &OffscreenRenderer) -> Option<u32> {
    r.gpu.drawn_samples.last().copied()
}

/// Một khung của `retained_equals_direct_with_paths_x4`: path ở lớp chính (`None`: path chỉ trong một viewport nếu
/// `viewport`, không thì không path nào) và màu dấu nhỏ.
#[derive(Clone, Copy)]
struct ChainFrame {
    /// `(sao dời, sao đổi màu, có nét cong, zigzag đổi)`: path rời (sao tô, nét cong bán trong suốt) và path trong segment
    /// K1 (nét zigzag, `Path` khác khi đổi).
    root: Option<(bool, bool, bool, bool)>,
    viewport: bool,
    shade: f32,
}

/// Cảnh của một [`ChainFrame`]: hình nền rời, path (xem [`ChainFrame`]; segment K1 = khoá 11, viewport trong segment khoá
/// 13), segment khoá 12 chỉ có hình, dấu nhỏ ([`mark`], khoá 1; khoá không trùng, nên không có damage toàn khung vì khoá
/// trùng). Mỗi lần gọi dựng `Path` mới (số nhận dạng mới): damage so nội dung.
fn chain_scene(frame: ChainFrame) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        Rect::new(Point::new(4.0, 4.0), Size::new(70.0, 40.0)),
        Color::rgb(0.3, 0.3, 0.6),
    ));
    if let Some((moved, recolored, curve, late)) = frame.root {
        let offset = if moved {
            Point::new(10.5, 3.25)
        } else {
            Point::new(0.0, 0.0)
        };
        let color = if recolored {
            Color::rgb(0.2, 0.7, 1.0)
        } else {
            golden_cpu::PATH_INK
        };
        list.push_path(
            PathPrimitive::fill(regular(5, 40.0, 30.0, 18.0), FillRule::NonZero, color)
                .with_offset(offset),
        );
        if curve {
            list.push_path(PathPrimitive::stroke(
                regular(9, 100.0, 40.0, 16.0),
                crate::graphics::path::StrokeStyle::new(3.0).expect("style"),
                Color::new(0.1, 0.9, 0.3, 0.7),
            ));
        }
        let y = if late { 70.0 } else { 66.0 };
        let mut k1 = DisplayList::new();
        k1.push_path(PathPrimitive::stroke(
            polygon(&[[20.0, y], [36.0, y + 14.0], [52.0, y], [68.0, y + 14.0]]),
            crate::graphics::path::StrokeStyle::new(2.5).expect("style"),
            Color::rgb(0.9, 0.5, 0.1),
        ));
        list.push_segment(SegmentPrimitive::new(SegmentKey(11), k1));
    } else if frame.viewport {
        let mut k3 = DisplayList::new();
        k3.push_viewport(viewport(110.0, 60.0, 30.0, 24.0, true));
        list.push_segment(SegmentPrimitive::new(SegmentKey(13), k3));
    }
    let mut k2 = DisplayList::new();
    k2.push_rect(RectPrimitive::new(
        Rect::new(Point::new(120.0, 8.0), Size::new(20.0, 12.0)),
        Color::rgb(0.8, 0.2, 0.3),
    ));
    list.push_segment(SegmentPrimitive::new(SegmentKey(12), k2));
    list.push_segment(mark(frame.shade));
    list
}

/// Chuỗi khung của `retained_equals_direct_with_paths_x4`. Khung đổi phần rời của lớp chính có damage lớn (phần rời so
/// nguyên khối); mỗi khung như vậy theo sau bởi một khung giữ nguyên (damage 0) để chuỗi damage lớn không tới
/// `N_LARGE_STREAK` (đường D, không qua `R`).
fn chain_frames() -> Vec<(&'static str, ChainFrame)> {
    let at = |root, viewport, shade| ChainFrame {
        root,
        viewport,
        shade,
    };
    vec![
        (
            "thêm path",
            at(Some((false, false, false, false)), false, 0.0),
        ),
        (
            "giữ nguyên",
            at(Some((false, false, false, false)), false, 0.0),
        ),
        (
            "thêm nét",
            at(Some((false, false, true, false)), false, 0.0),
        ),
        (
            "giữ nguyên",
            at(Some((false, false, true, false)), false, 0.0),
        ),
        (
            "đổi offset",
            at(Some((true, false, true, false)), false, 0.0),
        ),
        (
            "giữ nguyên",
            at(Some((true, false, true, false)), false, 0.0),
        ),
        ("đổi màu", at(Some((true, true, true, false)), false, 0.0)),
        (
            "giữ nguyên",
            at(Some((true, true, true, false)), false, 0.0),
        ),
        (
            "đổi path trong segment",
            at(Some((true, true, true, true)), false, 0.0),
        ),
        ("xoá nét", at(Some((true, true, false, true)), false, 0.0)),
        (
            "giữ nguyên",
            at(Some((true, true, false, true)), false, 0.0),
        ),
        ("path chỉ trong viewport", at(None, true, 0.0)),
        ("giữ nguyên", at(None, true, 0.0)),
        ("dấu nhỏ đổi", at(None, true, 0.5)),
        ("hết path", at(None, false, 0.5)),
    ]
}

/// WP-PATH 3.12 (b6): `R` ở `X4` và `Auto` có path vẽ 4 mẫu. Qua chuỗi khung ([`chain_frames`]: thêm path, thêm nét, đổi
/// `offset`, đổi màu, đổi path trong segment, xoá nét, path chỉ còn trong viewport, dấu nhỏ đổi, hết path; xen khung giữ
/// nguyên), bộ vẽ có `R` cho ảnh giống từng byte bộ vẽ thẳng cùng cấu hình (không `R`), ở scale 1,25 (toạ độ lẻ), mọi khung
/// đi qua `R` (khung giữ nguyên chỉ chép; lớp chính 4 mẫu không bao giờ P), và pass lớp chính có path vẽ 4 mẫu (`X4`: mọi
/// khung; `Auto`: 1 mẫu khi path chỉ còn trong viewport, `R` vẽ lại theo I-10). Đường P theo số mẫu: test kế tiếp. Đồng hồ
/// đứng yên.
#[test]
fn retained_equals_direct_with_paths_x4() {
    let _watchdog = crate::gpu::test_watchdog();
    let scale = 1.25;
    for msaa in [Msaa::X4, Msaa::Auto] {
        let (Some(mut d), Some(mut f)) = (renderer_at(msaa, false), renderer_at(msaa, true)) else {
            return;
        };
        f.gpu.path_caps = PathCaps::ALL;
        let mut samples = Vec::new();
        for (step, (name, frame)) in chain_frames().into_iter().enumerate() {
            let what = format!("{msaa:?}, bước {step} ({name})");
            let list = chain_scene(frame);
            let (a, _) = draw_at(&mut d, &list, scale, &what);
            let (b, work) = draw_at(&mut f, &list, scale, &what);
            same(&a, &b, &what);
            let want = if msaa == Msaa::X4 || frame.root.is_some() {
                MSAA_SAMPLES
            } else {
                1
            };
            let quiet = step > 0 && !work.full_redraw && work.damage_px == 0;
            assert_eq!(
                root_samples(&f),
                (!quiet).then_some(want),
                "{what}: số mẫu pass gốc"
            );
            assert_eq!(root_samples(&d), Some(want), "{what}: số mẫu pass gốc (D)");
            assert_eq!(degraded(&f, &work), (0, 0), "{what}");
            let path = match work.render_path {
                _ if quiet => RenderPath::RetainedCopyOnly,
                Some(RenderPath::RetainedPartial) if want == 1 => RenderPath::RetainedPartial,
                _ => RenderPath::RetainedFull,
            };
            assert_eq!(
                work.render_path,
                Some(path),
                "{what}: phải đi qua `R` ({:?}; damage toàn khung {}, a {}, px {})",
                work.direct_reason,
                work.full_redraw,
                work.damage_fraction,
                work.damage_px
            );
            samples.push(want);
        }
        println!("MEASURED path-retained-x4 msaa={msaa:?} root_samples={samples:?}");
    }
}

/// WP-PATH 3.10, 3.12 (b6; I-9 của WP-MSAA): pass gốc vẽ 4 mẫu thì `R` KHÔNG BAO GIỜ đi đường một phần (P), kể cả khi
/// damage nhỏ; đường của `R` theo số mẫu HIỆU LỰC của pass gốc, không theo cấu hình. Mỗi
/// khung (trừ khung 0, `R` mới) chỉ đổi màu dấu nhỏ ở góc, và có thể thêm hay bỏ path ở lớp chính (segment riêng): damage
/// nhỏ. `Off` và `Auto` có path chỉ trong viewport (pass gốc 1 mẫu) đi P (đối chứng); `X4` và
/// `Auto` có path ở lớp chính (pass gốc 4 mẫu) đi F ở mọi khung. Lịch "chuyển" của `Auto` thêm path vào lớp chính khi `R`
/// đang ở 1 mẫu (khung 1 → 4 mẫu: F; chỉ ở khung này quy tắc số mẫu của bộ vẽ không được lớp bảo vệ I-10 che, vì nội dung
/// `R` cũng ở 1 mẫu), rồi bỏ (4 → 1: F theo I-10), rồi P lại. Ảnh của bộ vẽ có `R` giống từng byte bộ vẽ thẳng cùng cấu
/// hình.
#[test]
fn a_four_sample_root_pass_never_takes_the_partial_path() {
    let _watchdog = crate::gpu::test_watchdog();
    // (tên, cấu hình, path ở lớp chính theo từng khung).
    let cases = [
        ("Off", Msaa::Off, [true; 6]),
        ("Auto, path chỉ trong viewport", Msaa::Auto, [false; 6]),
        ("X4", Msaa::X4, [true; 6]),
        ("X4, path chỉ trong viewport", Msaa::X4, [false; 6]),
        ("Auto, path ở lớp chính", Msaa::Auto, [true; 6]),
        (
            "Auto, chuyển",
            Msaa::Auto,
            [false, false, true, true, false, false],
        ),
    ];
    for (name, msaa, schedule) in cases {
        let (Some(mut d), Some(mut f)) = (renderer_at(msaa, false), renderer_at(msaa, true)) else {
            return;
        };
        f.gpu.path_caps = PathCaps {
            partial: true,
            copy_only: false,
        };
        let samples_at = |frame: usize| match msaa {
            Msaa::X4 => MSAA_SAMPLES,
            Msaa::Auto if schedule[frame] => MSAA_SAMPLES,
            _ => 1,
        };
        let mut paths = Vec::new();
        for (frame, &in_root) in schedule.iter().enumerate() {
            let what = format!("{name}, khung {frame}, path ở lớp chính {in_root}");
            let list = layered(true, in_root, frame as f32 / 8.0);
            let (a, _) = draw_at(&mut d, &list, 1.0, &what);
            let (b, work) = draw_at(&mut f, &list, 1.0, &what);
            same(&a, &b, &what);
            let samples = samples_at(frame);
            assert_eq!(root_samples(&f), Some(samples), "{what}: số mẫu pass gốc");
            assert_eq!(degraded(&f, &work), (0, 0), "{what}");
            paths.push(work.render_path);
            if frame == 0 {
                continue;
            }
            // Tiền đề: damage nhỏ (dưới `T_partial`), `R` hợp lệ: bộ chọn chỉ còn xét số mẫu và năng lực.
            assert!(
                !work.full_redraw && work.damage_px > 0 && work.damage_fraction < 0.25,
                "{what}: tiền đề damage nhỏ: full {}, px {}, a {}",
                work.full_redraw,
                work.damage_px,
                work.damage_fraction
            );
            // 4 mẫu: F (quy tắc của b6). 1 mẫu: P, trừ khung vừa đổi số mẫu (I-10: `R` vẽ ở số mẫu khác).
            let want = if samples > 1 || samples_at(frame - 1) != samples {
                RenderPath::RetainedFull
            } else {
                RenderPath::RetainedPartial
            };
            assert_eq!(work.render_path, Some(want), "{what}: đường của R");
        }
        println!("MEASURED path-root-samples-p case=\"{name}\" paths={paths:?}");
    }
}
