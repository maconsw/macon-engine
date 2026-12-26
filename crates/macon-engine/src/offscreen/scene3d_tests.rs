//! Ô 3D (`Primitive::Scene3d`, ADR 0020) trong khung 2D thật: ảnh so với bộ vẽ chuẩn ở CPU, thứ tự với phần 2D, thang
//! ngân sách, damage, bộ đếm, và khung không có 3D không đụng gì tới 3D. Dung sai ảnh là luật ở `//!` của
//! `graphics/scene3d_ref.rs`, không nới thêm cho khung.

use crate::Error;
use crate::damage::PixelBox;
use crate::display_list::{
    ClipGroup, ClipShape, DisplayList, Primitive, RectPrimitive, SegmentKey, SegmentPrimitive,
    ViewportPrimitive,
};
use crate::geometry::{Color, Point, Rect, Size};
use crate::gpu::admit_log::{self, Step};
use crate::gpu::frame_fault::{FrameFault, Stage, arm, disarm};
use crate::gpu::{
    AdmitItem, FramePlan, PassWork, PlanFault, RETRY_AFTER_FRAMES, SceneCounters, TargetFormat,
    TargetRef,
};
use crate::graphics::msaa::Msaa;
use crate::graphics::path_ref::Mode;
use crate::graphics::scene3d::tests::cube;
use crate::graphics::scene3d::{Camera3d, Light3d, MeshHandle, Object3d, Scene3dPrimitive};
use crate::graphics::scene3d_ref::tests::{Case, TARGET, cases};
use crate::profile::{DirectReason, ProfileLevel, SceneTargetState};
use crate::resource::ResourceBudget;

use super::{Image, OffscreenConfig, OffscreenRenderer};

mod damage_tests;
mod map_tests;
/// Trên web bộ vẽ không `Send`.
#[cfg(not(target_arch = "wasm32"))]
mod thread_tests;

const FRAME: Size = Size {
    width: 256.0,
    height: 128.0,
};
/// Góc của ô trong khung.
const AT: (u32, u32) = (12, 8);
const BACK: Color = Color::rgb(0.8, 0.3, 0.1);

fn renderer(config: OffscreenConfig) -> Option<OffscreenRenderer> {
    let config = config.with_prefer_software(true);
    match OffscreenRenderer::new(config) {
        Ok(renderer) => Some(renderer),
        Err(e @ crate::Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
            eprintln!("SKIPPED: {e}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

/// `Auto`: ô 3D xin 4 mẫu, phần 2D không có path nên không xin gì.
fn auto() -> OffscreenConfig {
    OffscreenConfig::new().with_msaa(Msaa::Auto)
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

fn cell_rect() -> Rect {
    rect(
        AT.0 as f32,
        AT.1 as f32,
        TARGET.width as f32,
        TARGET.height as f32,
    )
}

/// Byte của đích khung, cũng là byte của buffer đọc về.
fn frame_bytes() -> u64 {
    u64::from(FRAME.width as u32) * u64::from(FRAME.height as u32) * 4
}

fn cell_px() -> u64 {
    u64::from(TARGET.width) * u64::from(TARGET.height)
}

/// Màu sRGB đục của màu tuyến tính.
fn srgb([r, g, b]: [f64; 3]) -> Color {
    let encode = |c: f64| {
        let c = if c <= 0.003_130_8 {
            12.92 * c
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        };
        c as f32
    };
    Color::rgb(encode(r), encode(g), encode(b))
}

fn scene_of(r: &mut OffscreenRenderer, case: &Case, rect: Rect) -> Scene3dPrimitive {
    let handles: Vec<_> = case
        .meshes
        .iter()
        .map(|mesh| r.create_mesh(mesh).unwrap())
        .collect();
    let objects: Vec<_> = case
        .objects
        .iter()
        .map(|&(mesh, model, color)| {
            Object3d::new(handles[mesh], srgb(color)).with_transform(model.to_cols_array_2d())
        })
        .collect();
    let light = Light3d::new(
        case.light.to_light.to_array(),
        case.light.diffuse as f32,
        case.light.ambient as f32,
    );
    let [r, g, b, a] = case.clear;
    assert_eq!(a, 1.0);
    let camera = Camera3d::from_camera(case.camera);
    Scene3dPrimitive::new(rect, camera, light, objects).with_background(srgb([r, g, b]))
}

/// Một khối nhỏ trên nền trong suốt; `turn` xoay camera quanh vật.
pub(crate) fn small_scene(mesh: MeshHandle, rect: Rect, turn: f32) -> Scene3dPrimitive {
    let eye = [4.0 * turn.sin(), 1.0, 4.0 * turn.cos()];
    let up = [0.0, 1.0, 0.0];
    let camera = Camera3d::new(eye, [0.0; 3], up, 0.8, 0.1, 100.0).unwrap();
    let light = Light3d::new(up, 0.5, 0.5);
    let object = Object3d::new(mesh, srgb([0.1, 0.7, 0.2]));
    Scene3dPrimitive::new(rect, camera, light, [object])
}

pub(crate) fn scene3d(scene: Scene3dPrimitive) -> Primitive {
    Primitive::Scene3d(scene)
}

/// Nền 2D, ô 3D (nếu có), rồi một hình 2D đè lên góc của ô.
fn sandwich(scene: Option<Scene3dPrimitive>) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(rect(0.0, 0.0, 200.0, 100.0), BACK));
    if let Some(scene) = scene {
        list.push(scene3d(scene));
    }
    list.push_rect(RectPrimitive::new(OVERLAY, Color::rgb(0.1, 0.2, 0.9)));
    list
}

/// Hai hình 2D rồi ô 3D (nếu có) trên cùng. Chỗ được nhận theo thứ tự danh sách, nên khi ô xin chỗ thì phần 2D đã có đủ.
fn cell_last(scene: Option<Scene3dPrimitive>) -> DisplayList {
    let mut list = sandwich(None);
    if let Some(scene) = scene {
        list.push(scene3d(scene));
    }
    list
}

/// Hình đè: 10 × 10 pixel ở góc trên trái của ô.
const OVERLAY: Rect = Rect {
    origin: Point {
        x: AT.0 as f32,
        y: AT.1 as f32,
    },
    size: Size {
        width: 10.0,
        height: 10.0,
    },
};

fn render(r: &mut OffscreenRenderer, list: &DisplayList) -> Image {
    r.render(list, FRAME, 1.0, Color::BLACK, None).unwrap()
}

fn in_cell(x: u32, y: u32) -> bool {
    (AT.0..AT.0 + TARGET.width).contains(&x) && (AT.1..AT.1 + TARGET.height).contains(&y)
}

fn in_overlay(x: u32, y: u32) -> bool {
    (AT.0..AT.0 + 10).contains(&x) && (AT.1..AT.1 + 10).contains(&y)
}

/// Pixel của ô, theo hàng.
fn crop(image: &Image) -> Vec<[u8; 4]> {
    let rows = AT.1..AT.1 + TARGET.height;
    rows.flat_map(|y| (AT.0..AT.0 + TARGET.width).map(move |x| image.pixel(x, y)))
        .collect()
}

fn pixels(image: &Image) -> impl Iterator<Item = (u32, u32, [u8; 4])> + '_ {
    (0..image.height).flat_map(move |y| (0..image.width).map(move |x| (x, y, image.pixel(x, y))))
}

/// Số mẫu của từng pass 3D trong kế hoạch vừa vẽ.
fn scene_samples(plan: &FramePlan) -> Vec<u32> {
    plan.passes()
        .iter()
        .filter(|pass| matches!(pass.work, PassWork::Scene3d(_)))
        .map(|pass| {
            let Some(TargetRef::Transient(id)) = pass.depth else {
                panic!("pass 3D không có depth tạm");
            };
            plan.transients()[usize::from(id.0)].desc.samples
        })
        .collect()
}

pub(super) fn last_samples(r: &OffscreenRenderer) -> Vec<u32> {
    scene_samples(r.gpu.last_plan.as_ref().unwrap())
}

/// Bước 8: mọi cảnh của bộ so sánh (nền đổi thành đục, vì ảnh trong khung đã ghép lên phần 2D), vẽ trên phần 2D, khớp bộ vẽ chuẩn trong dung sai đã ghi, ở 1 và 4 mẫu.
#[test]
fn a_cell_inside_a_2d_frame_matches_the_cpu_reference() {
    let _watchdog = crate::gpu::test_watchdog();
    for (msaa, mode) in [
        (Msaa::Off, Mode::Aliased),
        (Msaa::Auto, Mode::Msaa4),
        (Msaa::X4, Mode::Msaa4),
    ] {
        let Some(mut r) = renderer(OffscreenConfig::new().with_msaa(msaa)) else {
            return;
        };
        let mut compared = 0;
        for case in &mut cases() {
            case.clear[3] = 1.0;
            let scene = scene_of(&mut r, case, cell_rect());
            let mut list = DisplayList::new();
            list.push_rect(RectPrimitive::new(rect(0.0, 0.0, 200.0, 100.0), BACK));
            list.push(scene3d(scene));
            let image = render(&mut r, &list);
            assert_eq!(last_samples(&r), [mode.count() as u32], "{}", case.name);
            let result = case.compare(mode, &crop(&image));
            println!(
                "MEASURED scene3d frame {} {msaa:?}: có vật {}, không chắc {}, sai {}",
                case.name,
                result.covered,
                result.uncertain,
                result.failures.len()
            );
            assert!(result.within_gate(), "{}", case.name);
            assert!(result.failures.is_empty(), "{}: {result:?}", case.name);
            compared += 1;
        }
        assert_eq!(compared, 6);
    }
}

/// Lưới vừa huỷ không làm khung kế tiếp bị từ chối: offscreen chờ GPU rồi lấy lại byte của nó, như với texture.
#[test]
fn a_frame_takes_the_bytes_of_a_destroyed_mesh() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(OffscreenConfig::new()) else {
        return;
    };
    let list = sandwich(None);
    render(&mut r, &list);
    let mesh = r.create_mesh(&cube(1.0)).unwrap();
    // Đích, buffer đọc về và instance vừa khi không còn lưới; còn lưới thì thiếu.
    let room = 2 * frame_bytes() + 256;
    let held = r.resource_stats().gpu_bytes_held - cube(1.0).gpu_bytes();
    assert!(cube(1.0).gpu_bytes() > 256);
    r.set_budget(ResourceBudget::new(held + room, u64::MAX));
    let refused = r.render(&list, FRAME, 1.0, Color::BLACK, None);
    assert!(matches!(refused, Err(Error::Budget(_))), "lưới còn sống");
    r.destroy_mesh(mesh).unwrap();
    render(&mut r, &list);
}

/// Thứ tự vẽ: nền 2D thấy qua chỗ trong suốt của ô, hình sau đè lên ô, ngoài ô không pixel nào đổi.
#[test]
fn a_cell_keeps_its_place_between_2d_content() {
    let _watchdog = crate::gpu::test_watchdog();
    for msaa in [Msaa::Off, Msaa::Auto, Msaa::X4] {
        let Some(mut r) = renderer(OffscreenConfig::new().with_msaa(msaa)) else {
            return;
        };
        let mesh = r.create_mesh(&cube(1.0)).unwrap();
        let plain = render(&mut r, &sandwich(None));
        let image = render(&mut r, &sandwich(Some(small_scene(mesh, cell_rect(), 0.3))));
        let mut object = 0;
        for ((x, y, with), (_, _, without)) in pixels(&image).zip(pixels(&plain)) {
            if !in_cell(x, y) || in_overlay(x, y) {
                assert_eq!(with, without, "{msaa:?}: pixel ({x}, {y}) không thuộc ô");
            } else if with != without {
                object += 1;
            }
        }
        // Khối che một phần ô; góc ô là nền 2D.
        assert!((200..cell_px() - 200).contains(&object), "{object} pixel");
        let corner = (AT.0 + TARGET.width - 1, AT.1 + TARGET.height - 1);
        assert_eq!(
            image.pixel(corner.0, corner.1),
            plain.pixel(corner.0, corner.1)
        );
        assert_eq!(
            r.gpu.scene_counts,
            SceneCounters {
                drawn: 1,
                ..SceneCounters::default()
            }
        );
    }
}

/// QĐ-8: ô trong segment, clip và viewport cho đúng ảnh của ô đặt thẳng vào khung.
#[test]
fn a_cell_nests_in_segments_clips_and_viewports() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(auto()) else {
        return;
    };
    let mesh = r.create_mesh(&cube(1.0)).unwrap();
    let one = |primitive: Primitive| {
        let mut list = DisplayList::new();
        list.push(primitive);
        list
    };
    let direct = one(scene3d(small_scene(mesh, cell_rect(), 0.3)));
    let expected = render(&mut r, &direct);

    let segment = one(Primitive::Segment(SegmentPrimitive::new(
        SegmentKey(7),
        direct.clone(),
    )));
    assert_eq!(render(&mut r, &segment).rgba, expected.rgba, "segment");

    // Nửa trái của ô.
    let half = Rect {
        size: Size::new(TARGET.width as f32 / 2.0, TARGET.height as f32),
        ..cell_rect()
    };
    let clip = ClipGroup::new(ClipShape::Rect(half), direct.clone()).unwrap();
    let clipped = render(&mut r, &one(Primitive::Clip(clip)));
    for ((x, y, got), (_, _, full)) in pixels(&clipped).zip(pixels(&expected)) {
        let inside = in_cell(x, y) && x < AT.0 + TARGET.width / 2;
        let want = if inside { full } else { [0, 0, 0, 255] };
        assert_eq!(got, want, "clip: pixel ({x}, {y})");
    }

    // Hai ô trong một viewport, và một ô ngoài: con của ai thì ghép vào người đó.
    let local = |x| rect(x, 0.0, TARGET.width as f32, TARGET.height as f32);
    let mut content = one(scene3d(small_scene(mesh, local(0.0), 0.3)));
    let far = TARGET.width as f32 + 4.0;
    content.push(scene3d(small_scene(mesh, local(far), 1.1)));
    let mut nested = one(Primitive::Viewport(ViewportPrimitive::new(
        Rect {
            size: Size::new(2.0 * far, TARGET.height as f32),
            ..cell_rect()
        },
        Color::BLACK,
        content,
    )));
    let below = |x: f32| {
        rect(
            AT.0 as f32 + x,
            (AT.1 + TARGET.height) as f32,
            TARGET.width as f32,
            20.0,
        )
    };
    nested.push(scene3d(small_scene(mesh, below(0.0), 0.7)));
    let mut flat = direct.clone();
    let second = Rect {
        origin: Point::new(AT.0 as f32 + far, AT.1 as f32),
        ..cell_rect()
    };
    flat.push(scene3d(small_scene(mesh, second, 1.1)));
    flat.push(scene3d(small_scene(mesh, below(0.0), 0.7)));
    let flat = render(&mut r, &flat);
    assert_eq!(render(&mut r, &nested).rgba, flat.rgba, "viewport");
    assert_eq!(r.gpu.scene_counts.drawn, 3);
    assert_ne!(flat.rgba, expected.rgba);
}

/// QĐ-6 trong khung thật. Trần đúng bằng nhu cầu 4 mẫu thì ô 4 mẫu; bớt một byte thì 1 mẫu; dưới nhu cầu 1 mẫu thì bỏ
/// ô và phần 2D giữ nguyên từng pixel.
#[test]
fn the_budget_ladder_degrades_then_skips_only_the_cell() {
    let _watchdog = crate::gpu::test_watchdog();
    let frame_bytes = u64::from(FRAME.width as u32) * u64::from(FRAME.height as u32) * 4;
    // Một vật (144 byte), một instance ghép (64 byte).
    let four = 36 * cell_px() + 144 + 64;
    let one = 8 * cell_px() + 144 + 64;
    for (room, samples, counts) in [
        (four, &[4][..], (1, 0, 0, 0)),
        (four - 1, &[1], (1, 1, 0, 1)),
        (one, &[1], (1, 1, 0, 1)),
        (one - 1, &[], (0, 0, 1, 1)),
    ] {
        let Some(mut r) = renderer(auto()) else {
            return;
        };
        let mesh = r.create_mesh(&cube(1.0)).unwrap();
        let plain = render(&mut r, &cell_last(None));
        // Đích, buffer đọc về và hai instance hình của phần 2D.
        let base = r.resource_stats().gpu_bytes_held + 2 * frame_bytes + 2 * 64;
        r.set_budget(ResourceBudget::new(base + room, 1 << 30));
        let list = cell_last(Some(small_scene(mesh, cell_rect(), 0.3)));
        let image = render(&mut r, &list);
        assert_eq!(last_samples(&r), samples, "chỗ {room}");
        let (drawn, degraded, skipped, short) = counts;
        assert_eq!(
            r.gpu.scene_counts,
            SceneCounters {
                drawn,
                degraded,
                skipped,
                short,
                objects_skipped: 0,
            },
            "chỗ {room}"
        );
        assert_eq!(
            r.last_frame_stats().effects_degraded,
            u64::from(degraded),
            "chỗ {room}"
        );
        let stats = r.resource_stats();
        let d = stats.diagnostics;
        assert_eq!(d.over_budget, 0, "S1: không cộng over_budget");
        assert_eq!(
            (d.scenes_skipped, d.effects_degraded, d.mesh_draws_skipped),
            (u64::from(skipped), u64::from(degraded), 0),
            "chỗ {room}"
        );
        assert_eq!(image.rgba == plain.rgba, drawn == 0, "chỗ {room}");
    }
}

/// ADR 0020 QĐ-7: bộ đếm công khai cộng dồn theo từng lần vẽ, đúng một lần mỗi lần, và lần thử lỗi trước khi vẽ không cộng
/// lại bộ đếm của khung trước.
#[test]
fn skipped_cells_and_objects_add_up_in_the_public_diagnostics() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(auto()) else {
        return;
    };
    let mesh = r.create_mesh(&cube(1.0)).unwrap();
    let dead = r.create_mesh(&cube(1.0)).unwrap();
    r.destroy_mesh(dead).unwrap();
    let mut scene = small_scene(mesh, cell_rect(), 0.3);
    let live = scene.objects[0];
    let broken = live.with_transform([[f32::NAN; 4]; 4]);
    scene.objects = [Object3d::new(dead, BACK), live, broken].into();
    let empty = small_scene(mesh, rect(0.0, 0.0, 0.0, 10.0), 0.3);
    let mut list = DisplayList::new();
    list.push(scene3d(scene));
    list.push(scene3d(empty));
    let counted = |r: &OffscreenRenderer| {
        let d = r.resource_stats().diagnostics;
        (d.mesh_draws_skipped, d.scenes_skipped, d.over_budget)
    };
    for frame in 1..=3 {
        render(&mut r, &list);
        assert_eq!(counted(&r), (2 * frame, frame, 0), "khung {frame}");
        let refused = r.render(&list, Size::new(0.0, 0.0), 1.0, Color::BLACK, None);
        assert!(matches!(refused, Err(Error::InvalidSize(_))), "{refused:?}");
        assert_eq!(counted(&r), (2 * frame, frame, 0), "lần thử lỗi");
    }
}

/// ADR 0015 QĐ-4: ô về 1 mẫu trước khi hình 2D đứng SAU nó bị bỏ. Trần đủ cho cả hai ở 4 mẫu thì ô 4 mẫu; bớt một byte, và
/// tới khi chỉ còn chỗ cho 1 mẫu, thì ô 1 mẫu và hình vẫn được vẽ.
#[test]
fn a_cell_gives_way_to_the_2d_content_behind_it() {
    let _watchdog = crate::gpu::test_watchdog();
    let four = 36 * cell_px() + 144 + 64;
    let one = 8 * cell_px() + 144 + 64;
    let blue = Color::rgb(0.1, 0.2, 0.9);
    let shape = Primitive::Rect(RectPrimitive::new(OVERLAY, blue));
    let empty = DisplayList::new();
    let viewport = Primitive::Viewport(ViewportPrimitive::new(OVERLAY, blue, empty));
    // Instance của hình, hoặc texture 10 × 10 của viewport và instance ghép của nó.
    for (name, behind, bytes) in [("hình", shape, 64), ("viewport", viewport, 400 + 64)] {
        for (room, samples) in [(four, 4), (four - 1, 1), (one, 1)] {
            let Some(mut r) = renderer(auto()) else {
                return;
            };
            let mesh = r.create_mesh(&cube(1.0)).unwrap();
            let base = r.resource_stats().gpu_bytes_held + 2 * frame_bytes() + 64 + bytes;
            r.set_budget(ResourceBudget::new(base + room, 1 << 30));
            let mut list = DisplayList::new();
            list.push_rect(RectPrimitive::new(rect(0.0, 0.0, 200.0, 100.0), BACK));
            list.push(scene3d(small_scene(mesh, cell_rect(), 0.3)));
            list.push(behind.clone());
            let image = render(&mut r, &list);
            let diagnostics = r.resource_stats().diagnostics;
            let dropped = (diagnostics.over_budget, diagnostics.viewports_skipped);
            assert_eq!(dropped, (0, 0), "{name}, chỗ {room}");
            let [red, _, blue, _] = image.pixel(AT.0 + 5, AT.1 + 5);
            assert!(blue > 200 && red < 100, "{name}, chỗ {room}: bị bỏ");
            assert_eq!(last_samples(&r), [samples], "{name}, chỗ {room}");
            let degraded = u32::from(samples == 1);
            let counts = r.gpu.scene_counts;
            assert_eq!((counts.degraded, counts.short), (degraded, degraded));
        }
    }
}

/// Attachment của phần 2D được cấp trước ô 4 mẫu: thiếu một byte thì ô hạ, phần 2D giữ 4 mẫu. Chỉ khi ô 1 mẫu cũng không để đủ
/// chỗ cho attachment thì phần 2D về 1 mẫu.
#[test]
fn a_cell_never_costs_the_2d_content_its_samples() {
    let _watchdog = crate::gpu::test_watchdog();
    let attachment = 4 * frame_bytes();
    let four = attachment + 36 * cell_px() + 144 + 64;
    let one = attachment + 8 * cell_px() + 144 + 64;
    for (room, root, cell, degraded) in [
        (four, 4, 4, 0),
        (four - 1, 4, 1, 1),
        (one, 4, 1, 1),
        (one - 1, 1, 4, 1),
    ] {
        let config = OffscreenConfig::new().with_msaa(Msaa::X4);
        let Some(mut r) = renderer(config) else {
            return;
        };
        let mesh = r.create_mesh(&cube(1.0)).unwrap();
        let base = r.resource_stats().gpu_bytes_held + 2 * frame_bytes() + 2 * 64;
        r.set_budget(ResourceBudget::new(base + room, 1 << 30));
        render(&mut r, &sandwich(Some(small_scene(mesh, cell_rect(), 0.3))));
        let plan = r.gpu.last_plan.as_ref().unwrap();
        assert_eq!(plan.root_samples(), root, "phần 2D, chỗ {room}");
        assert_eq!(last_samples(&r), [cell], "ô, chỗ {room}");
        assert_eq!(r.last_frame_stats().effects_degraded, degraded);
        assert_eq!(r.resource_stats().diagnostics.over_budget, 0);
    }
}

/// Nhiều ô: mọi ô có chỗ ở 1 mẫu trước, rồi mới nâng theo thứ tự danh sách. Khung sau của cùng danh sách cho cùng kết quả,
/// dù pool đã có ô rảnh của khung trước.
#[test]
fn every_cell_gets_one_sample_before_any_cell_gets_four() {
    let _watchdog = crate::gpu::test_watchdog();
    let (four, one) = (36 * cell_px() + 208, 8 * cell_px() + 208);
    for (room, samples) in [
        (2 * four, &[4, 4][..]),
        (2 * four - 1, &[4, 1]),
        (four + one, &[4, 1]),
        (four + one - 1, &[1, 1]),
        (2 * one, &[1, 1]),
        (2 * one - 1, &[1]),
    ] {
        let Some(mut r) = renderer(auto()) else {
            return;
        };
        let mesh = r.create_mesh(&cube(1.0)).unwrap();
        let base = r.resource_stats().gpu_bytes_held + 2 * frame_bytes();
        r.set_budget(ResourceBudget::new(base + room, 1 << 30));
        let mut list = DisplayList::new();
        list.push(scene3d(small_scene(mesh, cell_rect(), 0.3)));
        let mut right = cell_rect();
        right.origin.x += TARGET.width as f32;
        list.push(scene3d(small_scene(mesh, right, 1.1)));
        let first = render(&mut r, &list);
        for _ in 0..2 {
            assert_eq!(last_samples(&r), samples, "chỗ {room}");
            let drawn = samples.len() as u32;
            assert_eq!(r.gpu.scene_counts.skipped, 2 - drawn, "chỗ {room}");
            assert_eq!(render(&mut r, &list).rgba, first.rgba, "chỗ {room}");
        }
    }
}

/// Danh sách và trần không đổi thì từ khung thứ ba không tạo lại texture nào và số mẫu đứng yên, kể cả khi trần chỉ dư chưa
/// tới byte của một depth 1 mẫu so với mức vừa đủ. Một ô, hai ô, ô trong khung mà phần 2D cũng xin attachment.
#[test]
fn a_tight_ceiling_settles_without_recreating_textures() {
    let _watchdog = crate::gpu::test_watchdog();
    let px = cell_px();
    let (four, one) = (36 * px + 208, 8 * px + 208);
    let attachment = 4 * frame_bytes();
    let slack = [0, 1, 2 * px, 4 * px - 1, 4 * px];
    let mut cases = Vec::new();
    for extra in slack {
        cases.push((Msaa::Auto, one + extra, 1, &[1][..]));
        cases.push((Msaa::Auto, four + extra, 1, &[4]));
        cases.push((Msaa::Auto, 2 * one + extra, 1, &[1, 1]));
        cases.push((Msaa::Auto, four + one + extra, 1, &[4, 1]));
        cases.push((Msaa::Auto, 2 * four + extra, 1, &[4, 4]));
        cases.push((Msaa::X4, attachment + one + extra, 4, &[1]));
        cases.push((Msaa::X4, attachment + four + extra, 4, &[4]));
    }
    cases.push((Msaa::Auto, four - 1, 1, &[1]));
    // Phần 2D không lên được 4 mẫu, ô thì được.
    cases.push((Msaa::X4, attachment + one - 1, 1, &[4]));
    let mut moving = Vec::new();
    for (msaa, room, root, samples) in cases {
        let Some(mut r) = renderer(OffscreenConfig::new().with_msaa(msaa)) else {
            return;
        };
        let mesh = r.create_mesh(&cube(1.0)).unwrap();
        let base = r.resource_stats().gpu_bytes_held + 2 * frame_bytes() + 2 * 64;
        r.set_budget(ResourceBudget::new(base + room, 1 << 30));
        let mut list = sandwich(None);
        for i in 0..samples.len() {
            let mut at = cell_rect();
            at.origin.x += (i as u32 * TARGET.width) as f32;
            list.push(scene3d(small_scene(mesh, at, 0.3)));
        }
        let case = format!("{msaa:?} chỗ {room} {samples:?}");
        let first = render(&mut r, &list);
        render(&mut r, &list);
        let before = r.gpu.targets_created();
        for step in 0..6 {
            assert!(render(&mut r, &list).rgba == first.rgba, "{case}: ảnh");
            assert_eq!(last_samples(&r), samples, "{case}: khung {step}");
            let plan = r.gpu.last_plan.as_ref().unwrap();
            assert_eq!(plan.root_samples(), root, "{case}: phần 2D");
        }
        let created = r.gpu.targets_created() - before;
        if created > 0 {
            moving.push(format!("{case}: {created} texture trong 6 khung"));
        }
    }
    assert!(moving.is_empty(), "{moving:#?}");
}

/// `R` bị thả TRƯỚC khi ô hạ mẫu, và trước khi bỏ ô nếu `R` góp vào phần thiếu (ADR 0015 QĐ-4). Ô đủ lớn để chỗ dành cho
/// nó chứa được `R`: đích của khung vừa mà chưa phải thả `R`, nên chính phép chọn chỗ của ô thả nó.
#[test]
fn the_retained_target_goes_before_the_cell_loses_anything() {
    let _watchdog = crate::gpu::test_watchdog();
    let frame_bytes = u64::from(FRAME.width as u32) * u64::from(FRAME.height as u32) * 4;
    let cell = rect(12.0, 8.0, 200.0, 100.0);
    let four = 36 * 200 * 100 + 144 + 64;
    let one = 8 * 200 * 100 + 144 + 64;
    assert!(one > frame_bytes);
    for (room, samples) in [(four, &[4][..]), (one - 1, &[])] {
        let config = auto().with_retained_target(true);
        let Some(mut r) = renderer(config) else {
            return;
        };
        let mesh = r.create_mesh(&cube(1.0)).unwrap();
        render(&mut r, &cell_last(None));
        let stats = r.last_frame_stats();
        assert_eq!(stats.scene_target, SceneTargetState::Valid);
        assert_eq!(stats.scene_target_bytes, frame_bytes);
        let held = r.resource_stats().gpu_bytes_held - stats.scene_target_bytes;
        let base = held + 2 * frame_bytes + 2 * 64;
        r.set_budget(ResourceBudget::new(base + room, 1 << 30));
        // Chứng: cùng trần đó, khung không có ô giữ `R`.
        render(&mut r, &cell_last(None));
        assert_eq!(r.last_frame_stats().scene_target_bytes, frame_bytes);

        admit_log::start();
        render(&mut r, &cell_last(Some(small_scene(mesh, cell, 0.3))));
        let log = admit_log::take();
        assert_eq!(last_samples(&r), samples, "chỗ {room}");
        if samples.is_empty() {
            // Sau khi bỏ ô, khung có chỗ và có thể cấp lại `R`; chỉ thứ tự thả là cam kết.
            let shed = log.first(|step| step == Step::Shed);
            let deny = log.first(|step| step == Step::Deny(AdmitItem::Viewport));
            assert!(shed.is_some() && shed < deny, "{:?}", log.steps);
        } else {
            let stats = r.last_frame_stats();
            assert_eq!(stats.scene_target_bytes, 0);
            assert_eq!(stats.direct_reason, Some(DirectReason::NoBudget));
        }
    }
}

/// S6: quá nhiều vật cho một buffer thì bỏ ô trước khi thả hay cấp gì; không phải thiếu ngân sách.
#[test]
fn a_cell_with_too_many_objects_is_skipped() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(auto()) else {
        return;
    };
    let mesh = r.create_mesh(&cube(1.0)).unwrap();
    let mut scene = small_scene(mesh, cell_rect(), 0.3);
    scene.objects = [scene.objects[0]; 3].into();
    let plain = render(&mut r, &sandwich(None));
    for (limit, skipped) in [(3 * 144, 0), (3 * 144 - 1, 1)] {
        r.gpu.scene_record_limit = Some(limit);
        let created = r.gpu.targets_created();
        let image = render(&mut r, &sandwich(Some(scene.clone())));
        let counts = r.gpu.scene_counts;
        assert_eq!((counts.skipped, counts.short), (skipped, 0), "trần {limit}");
        assert_eq!(image.rgba == plain.rgba, skipped == 1, "trần {limit}");
        if skipped == 1 {
            assert_eq!(r.gpu.targets_created(), created);
        }
    }
}

/// QĐ-8: cảnh đổi thì hỏng đúng cả ô, không đổi thì không hỏng gì. Lưới bị huỷ làm ảnh đổi mà danh sách thì không: khung
/// sau phải vẽ lại, và vật đó bị bỏ, được đếm.
#[test]
fn damage_covers_the_whole_cell() {
    let _watchdog = crate::gpu::test_watchdog();
    let config = auto().with_profile_level(ProfileLevel::Counters);
    let Some(mut r) = renderer(config) else {
        return;
    };
    let mesh = r.create_mesh(&cube(1.0)).unwrap();
    let frame = |turn| {
        let mut content = DisplayList::new();
        content.push(scene3d(small_scene(mesh, cell_rect(), turn)));
        let mut list = sandwich(None);
        list.push_segment(SegmentPrimitive::new(SegmentKey(1), content));
        list
    };
    render(&mut r, &frame(0.3));
    render(&mut r, &frame(0.3));
    let damage = r.last_damage();
    assert_eq!((damage.full, damage.rects.as_slice()), (None, &[][..]));

    render(&mut r, &frame(0.4));
    let damage = r.last_damage();
    let (x, y) = (i64::from(AT.0), i64::from(AT.1));
    let (w, h) = (i64::from(TARGET.width), i64::from(TARGET.height));
    // Biên của `quad_box` có đệm; ô phải nằm trong, và phần thừa không quá đệm đó.
    let [found] = damage.rects.as_slice() else {
        panic!("một vùng: {damage:?}");
    };
    assert_eq!(damage.full, None);
    let cell = PixelBox::new(x, y, x + w, y + h).unwrap();
    assert_eq!(found.intersect(cell), Some(cell));
    assert!(
        found.area()
            <= PixelBox::new(x - 2, y - 2, x + w + 2, y + h + 2)
                .unwrap()
                .area()
    );

    let before = render(&mut r, &frame(0.4));
    r.destroy_mesh(mesh).unwrap();
    let after = render(&mut r, &frame(0.4));
    assert_ne!(before.rgba, after.rgba);
    let damage = r.last_damage();
    assert_eq!(damage.full, None, "huỷ lưới");
    assert!(
        damage.rects.iter().any(|b| b.intersect(cell) == Some(cell)),
        "huỷ lưới: {damage:?}"
    );
    assert_eq!(r.gpu.scene_counts.objects_skipped, 1);
    render(&mut r, &frame(0.4));
    assert!(r.last_damage().rects.is_empty(), "chỉ vẽ lại một lần");
}

/// Ô thiếu chỗ được thử lại ở mỗi khung: đủ chỗ lại là ô trở lại 4 mẫu dù danh sách không đổi, và chỉ ô đó hỏng.
#[test]
fn a_degraded_cell_is_redrawn_when_room_returns() {
    let _watchdog = crate::gpu::test_watchdog();
    let config = auto()
        .with_profile_level(ProfileLevel::Counters)
        .with_retained_target(true);
    let Some(mut r) = renderer(config) else {
        return;
    };
    let mesh = r.create_mesh(&cube(1.0)).unwrap();
    let list = sandwich(Some(small_scene(mesh, cell_rect(), 0.3)));
    let frame_bytes = u64::from(FRAME.width as u32) * u64::from(FRAME.height as u32) * 4;
    let base = r.resource_stats().gpu_bytes_held + 2 * frame_bytes + 2 * 64;
    r.set_budget(ResourceBudget::new(base + 8 * cell_px() + 208, 1 << 30));
    render(&mut r, &list);
    assert_eq!(last_samples(&r), [1]);
    r.set_budget(ResourceBudget::default());
    render(&mut r, &list);
    assert_eq!(last_samples(&r), [4]);
    let damage = r.last_damage();
    assert_eq!((damage.full, damage.raw.len()), (None, 1), "{damage:?}");
    render(&mut r, &list);
    assert_eq!((r.last_damage().full, r.last_damage().px), (None, 0));
}

/// Profiler: pass, byte bản ghi và nhóm thời gian GPU riêng của ô 3D.
#[test]
fn the_profiler_sees_the_3d_pass() {
    let _watchdog = crate::gpu::test_watchdog();
    let config = auto().with_profile_level(ProfileLevel::GpuTimings);
    let Some(mut r) = renderer(config) else {
        return;
    };
    let supported = r.set_gpu_timing(false);
    let mesh = r.create_mesh(&cube(1.0)).unwrap();
    render(&mut r, &sandwich(None));
    let plain = r.last_frame_stats();
    render(&mut r, &sandwich(Some(small_scene(mesh, cell_rect(), 0.3))));
    let stats = r.last_frame_stats();
    assert_eq!(stats.passes, plain.passes + 1);
    assert_eq!(stats.instance_bytes, plain.instance_bytes + 144 + 64);
    assert_eq!(stats.buffers_created, plain.buffers_created + 2);
    assert_eq!(stats.transient_peak_bytes, 36 * cell_px());
    if !supported {
        eprintln!("SKIPPED-CAPABILITY: adapter has no TIMESTAMP_QUERY (3D pass group)");
        return;
    }
    let (_, groups) = r.gpu.gpu_groups.unwrap();
    assert_eq!(groups.passes, [1, 0, 0, 0, 1]);
}

/// Pass 3D bị phép kiểm từ chối, hoặc kế hoạch hết chỗ khai target: chỉ ô đó mất.
#[test]
fn a_rejected_3d_pass_costs_only_its_cell() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(auto()) else {
        return;
    };
    let mesh = r.create_mesh(&cube(1.0)).unwrap();
    let plain = render(&mut r, &sandwich(None));
    let list = sandwich(Some(small_scene(mesh, cell_rect(), 0.3)));
    r.gpu.plan_fault = Some(PlanFault::FirstScene3d);
    assert_eq!(render(&mut r, &list).rgba, plain.rgba);
    assert_eq!((r.gpu.plan_fallbacks, r.gpu.scene_counts.skipped), (1, 1));
    // Ô 4 mẫu cần ba target.
    r.gpu.target_ids = Some(2);
    assert_eq!(render(&mut r, &list).rgba, plain.rgba);
    let counts = r.gpu.scene_counts;
    assert_eq!((counts.drawn, counts.skipped), (0, 1));
    r.gpu.target_ids = None;
    assert_ne!(render(&mut r, &list).rgba, plain.rgba);
}

/// Viewport bị bỏ thì ô bên trong mất theo và phải được đếm: cả khi kế hoạch bỏ viewport, cả khi viewport không có chỗ nên nội
/// dung của nó chưa từng được dựng.
#[test]
fn a_cell_lost_with_its_viewport_is_counted() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(auto()) else {
        return;
    };
    let mesh = r.create_mesh(&cube(1.0)).unwrap();
    let cell = small_scene(mesh, cell_rect(), 0.3);
    let mut inner = DisplayList::new();
    inner.push(scene3d(cell.clone()));
    let mut content = DisplayList::new();
    content.push(scene3d(cell));
    content.push_segment(SegmentPrimitive::new(SegmentKey(3), inner));
    let mut list = DisplayList::new();
    let frame = rect(0.0, 0.0, FRAME.width, FRAME.height);
    list.push(Primitive::Viewport(ViewportPrimitive::new(
        frame, BACK, content,
    )));
    r.gpu.plan_fault = Some(PlanFault::FirstViewport);
    render(&mut r, &list);
    let lost = SceneCounters {
        skipped: 2,
        ..SceneCounters::default()
    };
    assert_eq!(r.resource_stats().diagnostics.viewports_skipped, 1);
    assert_eq!(r.gpu.scene_counts, lost, "kế hoạch bỏ viewport");

    // Đủ chỗ cho đích và buffer đọc về, không cho texture của viewport.
    r.gpu.release_idle_viewports();
    let base = r.resource_stats().gpu_bytes_held + 2 * frame_bytes();
    r.set_budget(ResourceBudget::new(base + 64, 1 << 30));
    let result = r.render(&list, FRAME, 1.0, Color::BLACK, None);
    assert!(matches!(result, Err(Error::Budget(_))), "{result:?}");
    assert_eq!(r.resource_stats().diagnostics.viewports_skipped, 2);
    assert_eq!(r.gpu.scene_counts, lost, "viewport không có chỗ");
}

/// Ô đã hạ mẫu rồi bị kế hoạch bỏ chỉ là ô bị bỏ: không hiệu ứng nào "được vẽ kém hơn".
#[test]
fn a_degraded_cell_that_is_dropped_is_not_counted_as_degraded() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(auto()) else {
        return;
    };
    let mesh = r.create_mesh(&cube(1.0)).unwrap();
    let base = r.resource_stats().gpu_bytes_held + 2 * frame_bytes() + 2 * 64;
    r.set_budget(ResourceBudget::new(base + 8 * cell_px() + 208, 1 << 30));
    r.gpu.plan_fault = Some(PlanFault::FirstScene3d);
    render(&mut r, &sandwich(Some(small_scene(mesh, cell_rect(), 0.3))));
    let counts = r.gpu.scene_counts;
    assert_eq!((counts.drawn, counts.skipped, counts.degraded), (0, 1, 0));
    assert_eq!(r.last_frame_stats().effects_degraded, 0);
}

/// Lưới bị huỷ sau khi khung đã ghi lệnh mà chưa submit: khung đó vẫn đúng ảnh, byte của lưới chỉ về sau submit, và khung sau
/// bỏ vật.
#[test]
fn a_mesh_destroyed_between_draw_and_submit_is_still_drawn() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(auto()) else {
        return;
    };
    let data = cube(1.0);
    let mesh = r.create_mesh(&data).unwrap();
    let list = sandwich(Some(small_scene(mesh, cell_rect(), 0.3)));
    let expected = render(&mut r, &list);
    let size = (FRAME.width as u32, FRAME.height as u32);
    let image = {
        let _gpu = super::lock_gpu();
        r.gpu.begin_attempt(1, ProfileLevel::Counters);
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
        let texture = r.gpu.core.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("3d target"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: super::FORMAT,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let full = r
            .gpu
            .draw_frame(&view, None, Color::BLACK, &list, None, 1.0, size);
        assert!(!full);
        assert_eq!(r.gpu.scene_counts.drawn, 1);
        let held = r.gpu.stats().gpu_bytes_held;
        r.gpu.destroy_mesh(mesh).unwrap();
        assert_eq!(r.gpu.stats().gpu_bytes_held, held, "chưa submit");
        let bytes = r.read_back(&texture, size.0, size.1, &crate::time::Instant::now);
        r.gpu.end_attempt();
        r.gpu.drain_meshes();
        assert_eq!(r.gpu.stats().gpu_bytes_held, held - data.gpu_bytes());
        super::into_straight(bytes.unwrap(), true)
    };
    assert_eq!(image.rgba, expected.rgba);
    render(&mut r, &list);
    assert_eq!(r.gpu.scene_counts.objects_skipped, 1);
}

/// Device mất thật sau khi khung đã ghi pass 3D, ngay trước submit: lần vẽ trả `DeviceLost`, không panic, không còn chỗ nào
/// bị giữ; huỷ lưới vẫn được, tạo lưới thì không.
#[test]
fn a_device_lost_between_draw_and_submit_leaves_nothing_held() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(auto()) else {
        return;
    };
    let data = cube(1.0);
    let mesh = r.create_mesh(&data).unwrap();
    let list = sandwich(Some(small_scene(mesh, cell_rect(), 0.3)));
    render(&mut r, &list);
    arm(Stage::Submit, FrameFault::Lost, r.gpu.textures.health());
    let result = r.render(&list, FRAME, 1.0, Color::BLACK, None);
    assert!(!disarm(), "chặng Submit chưa chạy");
    assert!(matches!(result, Err(Error::DeviceLost(_))), "{result:?}");
    assert_eq!(r.gpu.scene_counts.drawn, 1, "pass 3D đã được ghi");
    let acct = &r.gpu.acct;
    assert_eq!((acct.reserved_gpu, acct.pending_instance), (0, 0));

    let held = r.resource_stats().gpu_bytes_held;
    assert!(matches!(r.create_mesh(&data), Err(Error::DeviceLost(_))));
    r.destroy_mesh(mesh).unwrap();
    assert_eq!(
        r.resource_stats().gpu_bytes_held,
        held - data.gpu_bytes(),
        "byte về ngay"
    );
    let again = r.render(&list, FRAME, 1.0, Color::BLACK, None);
    assert!(matches!(again, Err(Error::DeviceLost(_))), "{again:?}");
}

/// Lần thử vừa cấp attachment của ô mà GPU báo lỗi: các khung sau vẽ ô 1 mẫu thay vì lặp lại lần cấp hỏng.
#[test]
fn a_failed_attachment_makes_the_cell_wait_at_one_sample() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(auto()) else {
        return;
    };
    let mesh = r.create_mesh(&cube(1.0)).unwrap();
    let list = sandwich(Some(small_scene(mesh, cell_rect(), 0.3)));
    OffscreenRenderer::force_scope_error();
    let _ = r.render(&list, FRAME, 1.0, Color::BLACK, None);
    assert_eq!(last_samples(&r), [4]);
    render(&mut r, &list);
    assert_eq!(last_samples(&r), [1]);
    assert_eq!(r.last_frame_stats().effects_degraded, 1);
}

/// #493: pipeline 3D hỏng ngay lúc tạo chỉ làm hỏng khung đó. Mọi khung sau vẽ được, kể cả khung quay lại 4 mẫu sau thời
/// gian chờ attachment, và khung cuối giống ảnh của bộ vẽ chưa gặp lỗi.
#[test]
fn a_broken_3d_pipeline_is_not_kept() {
    let _watchdog = crate::gpu::test_watchdog();
    for (config, samples) in [(OffscreenConfig::new(), 1), (auto(), 4)] {
        let (Some(mut healthy), Some(mut r)) = (renderer(config), renderer(config)) else {
            return;
        };
        let list_for = |r: &mut OffscreenRenderer| {
            let mesh = r.create_mesh(&cube(1.0)).unwrap();
            sandwich(Some(small_scene(mesh, cell_rect(), 0.3)))
        };
        let list = list_for(&mut healthy);
        let reference = render(&mut healthy, &list);
        let list = list_for(&mut r);
        let health = r.gpu.textures.health();
        arm(Stage::Scene3dPipeline, FrameFault::Validation, health);
        let broken = r.render(&list, FRAME, 1.0, Color::BLACK, None);
        assert!(!disarm(), "khung không tạo pipeline 3D");
        assert!(matches!(broken, Err(Error::Device(_))), "{broken:?}");
        let mut last = None;
        for i in 0..RETRY_AFTER_FRAMES + 2 {
            let next = r.render(&list, FRAME, 1.0, Color::BLACK, None);
            last = Some(next.unwrap_or_else(|e| panic!("{samples} mẫu, khung {i} sau lỗi: {e}")));
        }
        assert_eq!(last_samples(&r), [samples]);
        assert_eq!(last.unwrap().max_channel_diff(&reference), Some(0));
    }
}

/// QĐ-8, điều kiện chặn merge: khung không có 3D không tạo pipeline, target hay pass 3D nào, và một ô 3D ở khung trước không
/// đổi kế hoạch hay ảnh của khung 2D sau nó.
#[test]
fn a_frame_without_3d_uses_nothing_of_3d() {
    let _watchdog = crate::gpu::test_watchdog();
    for msaa in [Msaa::Off, Msaa::Auto, Msaa::X4] {
        let config = OffscreenConfig::new().with_msaa(msaa);
        let Some(mut r) = renderer(config) else {
            return;
        };
        let list = sandwich(None);
        let image = render(&mut r, &list);
        let plan = r.gpu.last_plan.clone().unwrap();
        assert!(!r.gpu.scene3d_used(), "{msaa:?}: pipeline 3D");
        assert!(plan.passes().iter().all(|pass| pass.depth.is_none()
            && matches!(pass.work, PassWork::Draw(_) | PassWork::Copy { .. })));
        let depth = |plan: &FramePlan| {
            let mut transients = plan.transients().iter();
            transients.any(|t| t.desc.format == TargetFormat::Depth32Float)
        };
        assert!(!depth(&plan));
        assert_eq!(r.gpu.scene_counts, SceneCounters::default());

        let mesh = r.create_mesh(&cube(1.0)).unwrap();
        render(&mut r, &sandwich(Some(small_scene(mesh, cell_rect(), 0.3))));
        assert!(r.gpu.scene3d_used() && depth(r.gpu.last_plan.as_ref().unwrap()));
        assert_eq!(render(&mut r, &list).rgba, image.rgba);
        assert_eq!(r.gpu.last_plan.as_ref(), Some(&plan), "{msaa:?}");
    }
}
