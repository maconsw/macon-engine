//! Damage của ô 3D (ADR 0020 QĐ-8, ADR 0015 QĐ-13 và QĐ-15): cảnh, lưới và số mẫu không đổi thì ô không hỏng và đường C không vẽ
//! nó; đổi thì hỏng đúng hộp của ô (cũ ∪ mới). Đường P chưa có bộ vẽ thật (E-D3b), nên phần P của "P == F == D" được kiểm
//! bằng định nghĩa của nó: ảnh khung trước, thay các pixel trong damage đã gộp bằng ảnh mới, phải là ảnh vẽ toàn bộ.

use glam::{Mat4, Vec3};

use super::*;
use crate::damage::model::Rng;
use crate::damage::quad_box;
use crate::gpu::PathCaps;
use crate::gpu::damage_tests::damage_mask;
use crate::profile::RenderPath;

const RED: Color = Color::rgb(0.9, 0.1, 0.1);

/// Hộp damage của một ô hay viewport đặt ở `r` (dp, scale 1) trong khung `frame`.
fn dirty(r: Rect, frame: Size) -> PixelBox {
    let quad = [r.origin.x, r.origin.y, r.size.width, r.size.height];
    let clip = PixelBox::full((frame.width as u32, frame.height as u32)).unwrap();
    quad_box(quad, clip).unwrap()
}

fn list_of(items: impl IntoIterator<Item = Primitive>) -> DisplayList {
    let mut list = DisplayList::new();
    for item in items {
        list.push(item);
    }
    list
}

fn segment(key: u64, content: DisplayList) -> Primitive {
    Primitive::Segment(SegmentPrimitive::new(SegmentKey(key), content))
}

fn viewport(r: Rect, content: DisplayList) -> Primitive {
    Primitive::Viewport(ViewportPrimitive::new(r, Color::BLACK, content))
}

fn counting() -> OffscreenConfig {
    auto().with_profile_level(ProfileLevel::Counters)
}

/// `R` bật, đường C được phép.
fn copying() -> Option<OffscreenRenderer> {
    let mut r = renderer(counting().with_retained_target(true))?;
    r.gpu.path_caps = PathCaps {
        partial: false,
        copy_only: true,
    };
    Some(r)
}

/// Damage từng phần của khung vừa vẽ, trước gộp; khung toàn khung là lỗi.
#[track_caller]
fn assert_damage(r: &OffscreenRenderer, want: &[PixelBox], case: &str) {
    let damage = r.last_damage();
    let mut want = want.to_vec();
    want.sort_unstable();
    assert_eq!((damage.full, damage.raw), (None, want), "{case}");
}

/// Đường P theo định nghĩa: `before` với các pixel trong damage đã gộp lấy từ `now` phải bằng `now`.
#[track_caller]
fn assert_patch(r: &OffscreenRenderer, before: &Image, now: &Image, case: &str) {
    let damage = r.last_damage();
    let mask = damage_mask(&damage, (now.width, now.height)).unwrap();
    let (old, new) = (before.rgba.as_chunks::<4>().0, now.rgba.as_chunks::<4>().0);
    let outside = (0..mask.len()).find(|&i| old[i] != new[i] && !mask[i]);
    assert_eq!(outside, None, "{case}: pixel đổi ngoài {:?}", damage.raw);
}

const CELL_A: Rect = Rect {
    origin: Point { x: 8.0, y: 8.0 },
    size: Size {
        width: 40.0,
        height: 40.0,
    },
};
const CELL_B: Rect = Rect {
    origin: Point { x: 70.0, y: 8.0 },
    size: Size {
        width: 40.0,
        height: 40.0,
    },
};
const BLOCK: Rect = Rect {
    origin: Point { x: 130.0, y: 60.0 },
    size: Size {
        width: 60.0,
        height: 50.0,
    },
};

/// Từng thứ của cảnh đổi riêng: damage là hộp của ô, gồm cả hộp cũ khi ô dời chỗ. Cảnh bằng nhau thì không hỏng gì.
#[test]
fn every_part_of_a_scene_damages_its_cell() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(counting()) else {
        return;
    };
    let meshes = [1.0, 0.6].map(|size| r.gpu.create_mesh(&cube(size)).unwrap());
    let base = small_scene(meshes[0], CELL_A, 0.3);
    let frame = |scene: &Scene3dPrimitive| {
        let other = scene3d(small_scene(meshes[1], CELL_B, 0.7));
        let cell = segment(1, list_of([scene3d(scene.clone())]));
        list_of([segment(0, list_of([other])), cell])
    };
    let changed = |edit: fn(&mut Scene3dPrimitive)| {
        let mut scene = base.clone();
        edit(&mut scene);
        scene
    };
    let object = |edit: fn(&mut Object3d)| {
        let mut scene = base.clone();
        edit(&mut Arc::make_mut(&mut scene.objects)[0]);
        scene
    };
    let mut other_mesh = base.clone();
    Arc::make_mut(&mut other_mesh.objects)[0].mesh = meshes[1];
    let (a, b) = (dirty(CELL_A, FRAME), dirty(BLOCK, FRAME));
    for (case, scene, want) in [
        ("không đổi", base.clone(), &[][..]),
        ("camera", small_scene(meshes[0], CELL_A, 0.4), &[a]),
        ("đèn", changed(|s| s.light.ambient = 0.2), &[a]),
        ("màu vật", object(|o| o.color = RED), &[a]),
        (
            "ma trận vật",
            object(|o| o.transform = Mat4::from_scale(Vec3::splat(0.5)).to_cols_array_2d()),
            &[a],
        ),
        ("bỏ vật", changed(|s| s.objects = [].into()), &[a]),
        ("nền", changed(|s| s.background = RED), &[a]),
        ("lưới khác", other_mesh, &[a]),
        ("dời chỗ", changed(|s| s.rect = BLOCK), &[a, b]),
    ] {
        let before = render(&mut r, &frame(&base));
        let now = render(&mut r, &frame(&scene));
        assert_damage(&r, want, case);
        assert_patch(&r, &before, &now, case);
        assert_eq!(before.rgba == now.rgba, want.is_empty(), "{case}");
    }
}

/// Huỷ một lưới: hỏng đúng các ô có vẽ nó, kể cả ô trong nhánh dùng lại và trong viewport (khi đó là cả viewport), chỉ một khung.
/// Lưới không ô nào vẽ thì không hỏng gì.
#[test]
fn destroying_a_mesh_damages_only_the_cells_that_draw_it() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = copying() else {
        return;
    };
    let [a, b, unused] = [1.0, 0.6, 0.4].map(|size| r.gpu.create_mesh(&cube(size)).unwrap());
    let inner = rect(5.0, 5.0, 40.0, 40.0);
    let list = list_of([
        Primitive::Rect(RectPrimitive::new(rect(0.0, 0.0, 200.0, 100.0), BACK)),
        segment(1, list_of([scene3d(small_scene(a, CELL_A, 0.3))])),
        scene3d(small_scene(b, CELL_B, 0.3)),
        viewport(BLOCK, list_of([scene3d(small_scene(a, inner, 0.8))])),
    ]);
    render(&mut r, &list);
    let mut before = render(&mut r, &list);
    assert_damage(&r, &[], "không đổi");
    let [cell_a, cell_b, block] = [CELL_A, CELL_B, BLOCK].map(|at| dirty(at, FRAME));
    for (case, mesh, want) in [
        ("lưới không dùng", unused, &[][..]),
        ("lưới của hai ô", a, &[cell_a, block]),
        ("lưới của một ô", b, &[cell_b]),
    ] {
        r.gpu.destroy_mesh(mesh).unwrap();
        // Lần thử lỗi trước khi vẽ không làm mất dấu (WP-IMG D3).
        let none = Size::new(0.0, 0.0);
        assert!(r.render(&list, none, 1.0, Color::BLACK, None).is_err());
        let now = render(&mut r, &list);
        assert_damage(&r, want, case);
        assert_patch(&r, &before, &now, case);
        assert_eq!(before.rgba == now.rgba, want.is_empty(), "{case}");
        let again = render(&mut r, &list);
        assert_damage(&r, &[], case);
        let path = r.last_frame_stats().render_path;
        assert_eq!(path, Some(RenderPath::RetainedCopyOnly), "{case}");
        assert_eq!(again.rgba, now.rgba, "{case}");
        before = now;
    }
}

/// Danh sách không đổi mà ô đổi số mẫu, bị bỏ hay trở lại vì chỗ: hỏng đúng ô. Thiếu chỗ mà kết quả như khung trước thì không hỏng
/// gì, dù ô được thử lại ở mỗi khung. Ô ghi lúc bị bỏ rồi hiện lại trong nhánh dùng lại vẫn có biên cũ khi nhánh bị gỡ.
#[test]
fn a_cell_that_changes_quality_damages_only_itself() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(counting()) else {
        return;
    };
    let mesh = r.gpu.create_mesh(&cube(1.0)).unwrap();
    let cell = segment(1, list_of([scene3d(small_scene(mesh, cell_rect(), 0.3))]));
    let mut list = cell_last(None);
    list.push(cell);
    let plain = render(&mut r, &cell_last(None));
    let frame_bytes = u64::from(FRAME.width as u32) * u64::from(FRAME.height as u32) * 4;
    let base = r.resource_stats().gpu_bytes_held + 2 * frame_bytes + 2 * 64;
    let (four, one) = (36 * cell_px() + 208, 8 * cell_px() + 208);
    let budget = |room| ResourceBudget::new(base + room, 1 << 30);
    let at = dirty(cell_rect(), FRAME);

    // Khung đầu có ô thì ô bị bỏ: biên của nó vẫn phải vào bản ghi.
    r.set_budget(budget(one - 1));
    let mut before = render(&mut r, &list);
    assert_eq!(before.rgba, plain.rgba);
    for (room, samples) in [
        (one, &[1][..]),
        (four, &[4]),
        (four - 1, &[1]),
        (one - 1, &[]),
        (four, &[4]),
    ] {
        let case = format!("chỗ {room}");
        r.set_budget(budget(room));
        let now = render(&mut r, &list);
        assert_eq!(last_samples(&r), samples, "{case}");
        assert_damage(&r, &[at], &case);
        assert_patch(&r, &before, &now, &case);
        let again = render(&mut r, &list);
        assert_damage(&r, &[], &case);
        assert_eq!(again.rgba, now.rgba, "{case}");
        before = now;
    }
    let gone = render(&mut r, &cell_last(None));
    assert_damage(&r, &[at], "gỡ ô");
    assert_patch(&r, &before, &gone, "gỡ ô");
    assert_eq!(gone.rgba, plain.rgba);
}

/// Ô bị bỏ rồi trở lại vì trần buffer của device (không phải ngân sách) cũng hỏng đúng hộp của nó, khi có ô khác cùng chỗ.
#[test]
fn a_cell_over_the_device_limit_damages_only_its_box() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(counting()) else {
        return;
    };
    let mesh = r.gpu.create_mesh(&cube(1.0)).unwrap();
    let mut heavy = small_scene(mesh, cell_rect(), 0.3);
    heavy.objects = [heavy.objects[0]; 3].into();
    let light = small_scene(mesh, cell_rect(), 1.0);
    let list = list_of([
        segment(1, list_of([scene3d(light)])),
        segment(2, list_of([scene3d(heavy)])),
    ]);
    render(&mut r, &list);
    for limit in [Some(3 * 144 - 1), None] {
        r.gpu.scene_record_limit = limit;
        render(&mut r, &list);
        assert_damage(&r, &[dirty(cell_rect(), FRAME)], "trần bản ghi");
        render(&mut r, &list);
        assert_damage(&r, &[], "không đổi");
    }
}

/// Không gì đổi thì đường C được chọn và không pass 3D nào chạy: ô ở gốc, trong segment, trong viewport, và ô đang hạ mẫu.
#[test]
fn an_unchanged_frame_does_not_draw_its_cells() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = copying() else {
        return;
    };
    let mesh = r.gpu.create_mesh(&cube(1.0)).unwrap();
    let scene = |at| scene3d(small_scene(mesh, at, 0.3));
    let local = rect(0.0, 0.0, 40.0, 40.0);
    for (case, item) in [
        ("gốc", scene(CELL_A)),
        ("segment", segment(1, list_of([scene(CELL_A)]))),
        ("viewport", viewport(BLOCK, list_of([scene(local)]))),
    ] {
        let list = list_of([item]);
        let drawn = render(&mut r, &list);
        assert_eq!(r.gpu.scene_counts.drawn, 1, "{case}");
        let copied = render(&mut r, &list);
        let stats = r.last_frame_stats();
        let path = Some(RenderPath::RetainedCopyOnly);
        assert_eq!(stats.render_path, path, "{case}");
        let passes = r.gpu.last_plan.as_ref().unwrap().passes().len();
        assert_eq!(passes, 1, "{case}: chỉ pass chép");
        assert!(last_samples(&r).is_empty(), "{case}");
        let counts = r.gpu.scene_counts;
        assert_eq!((counts.drawn, counts.skipped), (0, 0), "{case}");
        let viewports = r.resource_stats().diagnostics.viewports_skipped;
        assert_eq!(viewports, 0, "{case}");
        assert_eq!(copied.rgba, drawn.rgba, "{case}");
    }
}

/// Khung chờ sau lần cấp attachment lỗi: ô 1 mẫu đứng yên thì đường C; hết hạn chờ thì ô lên 4 mẫu với damage của chính nó.
#[test]
fn a_waiting_cell_is_copied_then_redrawn_alone() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = copying() else {
        return;
    };
    let mesh = r.gpu.create_mesh(&cube(1.0)).unwrap();
    render(&mut r, &cell_last(None));
    let list = cell_last(Some(small_scene(mesh, cell_rect(), 0.3)));
    OffscreenRenderer::force_scope_error();
    let _ = r.render(&list, FRAME, 1.0, Color::BLACK, None);
    let mut before = render(&mut r, &list);
    assert_eq!(last_samples(&r), [1]);
    let mut copies = 0;
    for step in 0..20 {
        let now = render(&mut r, &list);
        let case = format!("khung {step}");
        assert_patch(&r, &before, &now, &case);
        let stats = r.last_frame_stats();
        if stats.render_path == Some(RenderPath::RetainedCopyOnly) {
            assert_damage(&r, &[], &case);
            // Không vẽ gì thì không đếm hạ chất lượng (ADR 0015 QĐ-15).
            assert_eq!(stats.effects_degraded, 0, "{case}");
            copies += 1;
            before = now;
            continue;
        }
        assert_eq!(last_samples(&r), [4], "{case}");
        assert_damage(&r, &[dirty(cell_rect(), FRAME)], &case);
        assert!(copies > 0, "không khung chờ nào được chép");
        return;
    }
    panic!("ô không trở lại 4 mẫu");
}

/// Kế hoạch làm mất ô SAU khi damage đã tính: bản ghi không còn đúng, nên khung sau vẽ lại toàn bộ.
#[test]
fn a_cell_lost_by_the_plan_forces_the_next_full_frame() {
    let _watchdog = crate::gpu::test_watchdog();
    let local = rect(0.0, 0.0, 40.0, 40.0);
    for nested in [false, true] {
        let Some(mut r) = copying() else {
            return;
        };
        let mesh = r.gpu.create_mesh(&cube(1.0)).unwrap();
        let list = list_of([if nested {
            viewport(BLOCK, list_of([scene3d(small_scene(mesh, local, 0.3))]))
        } else {
            scene3d(small_scene(mesh, CELL_A, 0.3))
        }]);
        r.gpu.plan_fault = Some(PlanFault::FirstScene3d);
        let lost = render(&mut r, &list);
        let back = render(&mut r, &list);
        assert!(r.last_damage().full.is_some(), "lồng {nested}");
        assert_ne!(lost.rgba, back.rgba, "lồng {nested}");
        let path = r.last_frame_stats().render_path;
        assert_eq!(path, Some(RenderPath::RetainedFull), "lồng {nested}");
        render(&mut r, &list);
        assert_damage(&r, &[], "đứng yên");
    }
}

/// Kế hoạch làm mất một viewport hay một lớp 2D (bị phép kiểm từ chối, hay hết `TargetId`) ở khung đi đường F: `R` thiếu nội
/// dung, nên khung sau vẽ lại toàn bộ chứ không chép `R`.
#[test]
fn content_lost_by_the_plan_is_never_copied() {
    let _watchdog = crate::gpu::test_watchdog();
    let red = |at| list_of([Primitive::Rect(RectPrimitive::new(at, RED))]);
    let view = viewport(BLOCK, red(rect(0.0, 0.0, 30.0, 30.0)));
    let layer = Primitive::Layer(LayerPrimitive::new(red(BLOCK)).unwrap().with_opacity(0.5));
    for (case, item, fault) in [
        (
            "viewport, bị từ chối",
            &view,
            Some(PlanFault::FirstViewport),
        ),
        ("viewport, hết TargetId", &view, None),
        ("lớp, bị từ chối", &layer, Some(PlanFault::FirstLayer)),
        ("lớp, hết TargetId", &layer, None),
    ] {
        let (Some(mut r), Some(mut direct)) = (copying(), renderer(auto())) else {
            return;
        };
        let list = list_of([item.clone()]);
        let want = render(&mut direct, &list);
        render(&mut r, &DisplayList::new());

        r.gpu.plan_fault = fault;
        r.gpu.target_ids = fault.is_none().then_some(0);
        let lost = render(&mut r, &list);
        r.gpu.target_ids = None;
        let path = r.last_frame_stats().render_path;
        assert_eq!(path, Some(RenderPath::RetainedFull), "{case}: tiền đề");
        assert_ne!(lost.rgba, want.rgba, "{case}: tiền đề");

        let back = render(&mut r, &list);
        let path = r.last_frame_stats().render_path;
        assert_eq!(path, Some(RenderPath::RetainedFull), "{case}");
        assert!(r.last_damage().full.is_some(), "{case}");
        assert!(back.rgba == want.rgba, "{case}: khung sau còn thiếu");
        let copied = render(&mut r, &list);
        let path = r.last_frame_stats().render_path;
        assert_eq!(path, Some(RenderPath::RetainedCopyOnly), "{case}");
        assert!(copied.rgba == want.rgba, "{case}");
    }
}

/// Khung không đổi có viewport, lớp 2D có target riêng, lớp làm phẳng và ô 3D: đường C chỉ chép, ảnh như vẽ thẳng, và một lớp
/// đổi thì không còn là C. Kế hoạch C bị từ chối thì khung lùi về D với ĐỦ mọi nút: không mất gì, không đếm gì là bị bỏ.
#[test]
fn a_rejected_copy_plan_redraws_every_node() {
    let _watchdog = crate::gpu::test_watchdog();
    let (Some(mut r), Some(mut direct)) = (copying(), renderer(auto())) else {
        return;
    };
    let frame = |r: &mut OffscreenRenderer, opacity| {
        let mesh = r.gpu.create_mesh(&cube(1.0)).unwrap();
        let layer = |x, opacity| {
            let content = list_of([Primitive::Rect(RectPrimitive::new(
                rect(x, 60.0, 30.0, 30.0),
                RED,
            ))]);
            Primitive::Layer(LayerPrimitive::new(content).unwrap().with_opacity(opacity))
        };
        let local = rect(0.0, 0.0, 40.0, 40.0);
        list_of([
            Primitive::Rect(RectPrimitive::new(rect(0.0, 0.0, 200.0, 100.0), BACK)),
            viewport(BLOCK, list_of([scene3d(small_scene(mesh, local, 0.3))])),
            layer(8.0, opacity),
            layer(48.0, 1.0),
            scene3d(small_scene(mesh, CELL_A, 0.3)),
        ])
    };
    let list = frame(&mut r, 0.5);
    let same = frame(&mut direct, 0.5);
    let want = render(&mut direct, &same);
    let passes = |r: &OffscreenRenderer| r.gpu.last_plan.as_ref().unwrap().passes().len();

    render(&mut r, &list);
    let layers = r.gpu.layer_counts;
    assert_eq!((layers.layers, layers.flattened), (1, 1), "tiền đề");
    let copied = render(&mut r, &list);
    let path = r.last_frame_stats().render_path;
    assert_eq!(path, Some(RenderPath::RetainedCopyOnly));
    assert_eq!(passes(&r), 1, "chỉ pass chép");
    assert!(copied.rgba == want.rgba, "đường C");

    r.gpu.plan_fault = Some(PlanFault::Copy);
    let fallen = render(&mut r, &list);
    assert_eq!(r.gpu.plan_fallbacks, 1);
    let path = r.last_frame_stats().render_path;
    assert_eq!(path, Some(RenderPath::Direct));
    assert!(fallen.rgba == want.rgba, "lùi về D làm mất nội dung");
    // Viewport, lớp, hai ô 3D, lớp chính.
    assert_eq!(passes(&r), 5);
    let counts = r.gpu.scene_counts;
    assert_eq!((counts.drawn, counts.skipped), (2, 0));
    assert_eq!(r.resource_stats().diagnostics.viewports_skipped, 0);

    for want_path in [RenderPath::RetainedFull, RenderPath::RetainedCopyOnly] {
        let next = render(&mut r, &list);
        assert_eq!(r.last_frame_stats().render_path, Some(want_path));
        assert!(next.rgba == want.rgba, "{want_path:?}");
    }
    let (faded, same) = (frame(&mut r, 0.8), frame(&mut direct, 0.8));
    let faded = render(&mut r, &faded);
    let path = r.last_frame_stats().render_path;
    assert_ne!(path, Some(RenderPath::RetainedCopyOnly), "lớp đổi");
    assert!(faded.rgba == render(&mut direct, &same).rgba, "lớp đổi");
}

/// Đối chứng: không báo lưới đổi, hay không so số mẫu, thì chính các khung đó chép `R` với ảnh cũ của ô.
#[test]
fn missing_cell_damage_shows_a_stale_cell() {
    use crate::damage::{MUTATION, Mutation};

    let _watchdog = crate::gpu::test_watchdog();
    for (destroy, mutation) in [
        (true, Mutation::None),
        (true, Mutation::NoMeshDamage),
        (false, Mutation::None),
        (false, Mutation::NoCellDamage),
    ] {
        let case = format!("huỷ lưới {destroy}, {mutation:?}");
        let Some(mut r) = copying() else {
            return;
        };
        let mesh = r.gpu.create_mesh(&cube(1.0)).unwrap();
        let list = cell_last(Some(small_scene(mesh, cell_rect(), 0.3)));
        let shown = render(&mut r, &list);
        // Trần bản ghi nhỏ hơn một vật: ô bị bỏ.
        r.gpu.scene_record_limit = (!destroy).then_some(143);
        MUTATION.with(|m| m.set(mutation));
        if destroy {
            r.gpu.destroy_mesh(mesh).unwrap();
        }
        let now = render(&mut r, &list);
        MUTATION.with(|m| m.set(Mutation::None));
        let path = r.last_frame_stats().render_path;
        let stale = mutation != Mutation::None;
        assert_eq!(path == Some(RenderPath::RetainedCopyOnly), stale, "{case}");
        assert_eq!(now.rgba == shown.rgba, stale, "{case}");
    }
}

// --- Chuỗi ngẫu nhiên -------------------------------------------------------------------------------------------------

const AREA: Size = Size {
    width: 64.0,
    height: 48.0,
};
const CELLS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Place {
    Root,
    Segment,
    Clip,
    Viewport,
}

/// Một ô của kịch bản, không phụ thuộc bộ vẽ.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Spec {
    place: Place,
    /// Chỉ số trong [`SPOTS`]: ít chỗ, nên ô thường chồng nhau hay trùng hộp.
    spot: usize,
    turn: f32,
    ambient: f32,
    mesh: usize,
    shown: bool,
}

const SPOTS: [(f32, f32); 4] = [(2.0, 2.0), (30.0, 4.0), (30.0, 4.0), (14.5, 16.0)];

impl Spec {
    fn random(rng: &mut Rng) -> Self {
        let places = [Place::Root, Place::Segment, Place::Clip, Place::Viewport];
        Self {
            place: places[rng.below(4)],
            spot: rng.below(SPOTS.len()),
            turn: rng.below(6) as f32,
            ambient: rng.below(4) as f32 / 4.0,
            mesh: rng.below(2),
            shown: rng.chance(3, 4),
        }
    }

    fn item(self, key: u64, meshes: [MeshHandle; 2]) -> Primitive {
        let (x, y) = SPOTS[self.spot];
        let at = rect(x, y, 30.0, 24.0);
        let scene = |rect| {
            let mut scene = small_scene(meshes[self.mesh], rect, self.turn);
            scene.light.ambient = self.ambient;
            list_of([scene3d(scene)])
        };
        match self.place {
            Place::Root => scene(at).iter().next().unwrap().clone(),
            Place::Segment => segment(key, scene(at)),
            Place::Clip => {
                let half = ClipShape::Rect(rect(x, y, 17.0, 30.0));
                Primitive::Clip(ClipGroup::new(half, scene(at)).unwrap())
            }
            Place::Viewport => viewport(at, scene(rect(3.0, 2.0, 24.0, 20.0))),
        }
    }
}

/// Một trong hai bộ vẽ chạy cùng kịch bản. Danh sách chỉ dựng lại khi kịch bản đổi, và ô không đổi giữ nguyên `Arc` của nó.
struct Twin {
    r: OffscreenRenderer,
    meshes: [MeshHandle; 2],
    items: Vec<Option<(Spec, Primitive)>>,
}

impl Twin {
    fn new(mut r: OffscreenRenderer) -> Self {
        let meshes = [1.0, 0.6].map(|size| r.gpu.create_mesh(&cube(size)).unwrap());
        Self {
            r,
            meshes,
            items: vec![None; CELLS],
        }
    }

    /// `None`: phần 2D vượt ngân sách.
    fn draw(&mut self, specs: &[Spec; CELLS], scale: f32, case: &str) -> Option<Image> {
        match self.try_draw(specs, scale) {
            Ok(image) => Some(image),
            Err(crate::Error::Budget(_)) => None,
            Err(e) => panic!("{case}: {e}"),
        }
    }

    fn try_draw(&mut self, specs: &[Spec; CELLS], scale: f32) -> Result<Image, Error> {
        let mut list = DisplayList::new();
        let back = RectPrimitive::new(rect(0.0, 0.0, 50.0, 40.0), BACK);
        list.push_rect(back);
        for (i, &spec) in specs.iter().enumerate() {
            if self.items[i].as_ref().is_none_or(|(old, _)| *old != spec) {
                self.items[i] = Some((spec, spec.item(i as u64, self.meshes)));
            }
            if spec.shown {
                list.push(self.items[i].as_ref().unwrap().1.clone());
            }
        }
        list.push_rect(RectPrimitive::new(rect(20.0, 10.0, 9.0, 9.0), RED));
        self.r.render(&list, AREA, scale, Color::BLACK, None)
    }
}

/// Scale của kịch bản; đích luôn có cỡ nguyên.
const SCALES: [f32; 3] = [1.0, 1.5, 0.5];

/// Seed cố định: 30 chuỗi 50 việc (đổi cảnh, dời, ẩn, huỷ lưới, tạo lại lưới, huỷ rồi tạo lại giữa hai khung liền nhau, đổi ngân
/// sách, đổi scale, lần thử lỗi sau khi damage đã tính, mất device, không làm gì), vẽ sau mỗi việc. Ảnh của bộ vẽ có `R` (F, C,
/// D) bằng từng byte ảnh vẽ thẳng, và mọi pixel đổi nằm trong damage đã gộp (P). Không khung nào sau một khung đủ phần 2D là toàn
/// khung, trừ khi scale đổi. Không gì đổi thì damage rỗng.
#[test]
fn random_cell_frames_match_a_full_redraw() {
    let _watchdog = crate::gpu::test_watchdog();
    let fresh = || Some([Twin::new(copying()?), Twin::new(renderer(auto())?)]);
    let Some(mut twins) = fresh() else {
        return;
    };
    let frame_bytes = |scale: f32| (AREA.width * scale) as u64 * (AREA.height * scale) as u64 * 4;
    // Phần giữ của bộ vẽ thẳng khi chưa có ô nào: hai bộ vẽ khác nhau đúng `R`.
    let hidden = [Spec {
        place: Place::Root,
        spot: 0,
        turn: 0.0,
        ambient: 0.5,
        mesh: 0,
        shown: false,
    }; CELLS];
    for twin in &mut twins {
        twin.draw(&hidden, 1.0, "đầu").unwrap();
    }
    let fixed = twins[1].r.resource_stats().gpu_bytes_held + 8 * 64;
    let one_cell = 36 * 30 * 24;
    // Chỗ cho ô, tính ở scale 1; `None`: không giới hạn.
    let budget_for = |room: Option<usize>, scale: f32| {
        let cells = room.map_or(1 << 30, |room| (room as f32 * scale * scale) as u64);
        ResourceBudget::new(fixed + 3 * frame_bytes(scale) + cells, 1 << 30)
    };
    let (mut room, mut scale) = (None, 1.0);
    // Khung vừa vẽ có đang chờ sau một lần cấp attachment lỗi không.
    let mut waited = false;
    // Việc trước có đụng tới lưới không: byte của lưới bị huỷ chỉ về sau submit, nên khung kế có thể rộng chỗ hơn.
    let mut meshes_moved = false;
    let (mut copies, mut partial, mut refused) = (0, 0, 0);
    let (mut meshes_only, mut quality, mut quiet) = (0, 0, 0);
    let (mut scaled, mut failed, mut swapped, mut lost, mut resumes) = (0, 0, 0, 0, 0);
    for seed in 0..30_u64 {
        let mut rng = Rng::new(seed ^ 0x3DDA);
        let mut specs = [(); CELLS].map(|()| Spec::random(&mut rng));
        let mut last: Option<Image> = None;
        for step in 0..50 {
            let case = format!("hạt {seed} bước {step}");
            let slot = rng.below(CELLS);
            let op = rng.below(14);
            let (was, was_scale) = (specs, scale);
            let mut touched = false;
            let more_room = std::mem::replace(&mut meshes_moved, matches!(op, 4 | 11));
            // Mọi việc trừ đổi ngân sách làm với ngân sách rộng, để hai bộ vẽ cùng nhận hay cùng lỗi.
            for t in &mut twins {
                t.r.set_budget(budget_for(None, scale));
            }
            match op {
                0 => specs[slot].turn = rng.below(6) as f32,
                1 => specs[slot].ambient = rng.below(4) as f32 / 4.0,
                2 => specs[slot] = Spec::random(&mut rng),
                3 => specs[slot].shown ^= true,
                4 => {
                    let mesh = rng.below(2);
                    let destroyed = twins
                        .each_mut()
                        .map(|t| t.r.gpu.destroy_mesh(t.meshes[mesh]).is_ok());
                    assert_eq!(destroyed[0], destroyed[1], "{case}");
                    touched = destroyed[0];
                }
                // 5: tạo lại lưới đã huỷ. 11: huỷ rồi tạo lại cùng một lưới, không khung nào ở giữa.
                5 | 11 => {
                    let mesh = rng.below(2);
                    for t in &mut twins {
                        if op == 11 && t.r.gpu.destroy_mesh(t.meshes[mesh]).is_ok() {
                            swapped += 1;
                        }
                        for (mesh, size) in [1.0, 0.6].into_iter().enumerate() {
                            if t.r.gpu.mesh_status(t.meshes[mesh]).is_err() {
                                t.meshes[mesh] = t.r.gpu.create_mesh(&cube(size)).unwrap();
                                t.items = vec![None; CELLS];
                                touched = true;
                            }
                        }
                    }
                }
                6 | 7 => room = (!rng.chance(1, 3)).then(|| rng.below(3 * one_cell)),
                8 => scale = SCALES[rng.below(SCALES.len())],
                9 => {
                    // Cảnh đổi, và chính lần thử đầu của cảnh mới lỗi sau khi damage đã tính. Pool rỗng ở cả hai, nên hai bên cùng tạo
                    // attachment và cùng chờ ở 1 mẫu.
                    specs[slot] = Spec::random(&mut rng);
                    for t in &mut twins {
                        t.r.gpu.release_idle_viewports();
                        let health = t.r.gpu.textures.health();
                        arm(Stage::Submit, FrameFault::Validation, health);
                        let result = t.try_draw(&specs, scale);
                        assert!(matches!(result, Err(Error::Device(_))), "{case}");
                        assert!(!disarm(), "{case}: chặng Submit chưa chạy");
                    }
                    failed += 1;
                    last = None;
                }
                10 if rng.chance(1, 4) => {
                    // Device mất giữa vẽ và submit: bộ vẽ đó không vẽ được nữa, ứng dụng tạo bộ vẽ và lưới mới.
                    specs[slot] = Spec::random(&mut rng);
                    for t in &mut twins {
                        arm(Stage::Submit, FrameFault::Lost, t.r.gpu.textures.health());
                        for _ in 0..2 {
                            let result = t.try_draw(&specs, scale);
                            assert!(matches!(result, Err(Error::DeviceLost(_))), "{case}");
                        }
                        assert!(!disarm(), "{case}: chặng Submit chưa chạy");
                    }
                    twins = fresh().unwrap();
                    lost += 1;
                    last = None;
                }
                _ => {}
            }
            for t in &mut twins {
                t.r.set_budget(budget_for(room, scale));
            }
            let waits = twins[0].r.gpu.attachments_wait();
            let resumed = std::mem::replace(&mut waited, waits) && !waits;
            let [now, direct] = twins.each_mut().map(|t| t.draw(&specs, scale, &case));
            let r = &twins[0].r;
            let path = r.last_frame_stats().render_path;
            assert!(now == direct, "{case}: {path:?} khác ảnh vẽ thẳng");
            let Some(now) = now else {
                // Phần 2D (viewport) mất chỗ: không có ảnh, và khung sau là toàn khung.
                refused += 1;
                last = None;
                continue;
            };
            let Some(old) = last.replace(now) else {
                continue;
            };
            let now = last.as_ref().unwrap();
            let damage = r.last_damage();
            if scale != was_scale {
                assert!(damage.full.is_some(), "{case}: scale đổi");
                scaled += 1;
                continue;
            }
            assert_eq!(damage.full, None, "{case}");
            assert_patch(r, &old, now, &case);
            copies += u32::from(path == Some(RenderPath::RetainedCopyOnly));
            partial += u32::from(damage.px > 0);
            let changed = old.rgba != now.rgba;
            if was == specs {
                meshes_only += u32::from(op == 4 && changed);
                quality += u32::from(matches!(op, 6 | 7) && changed);
                // Hết hạn chờ, hay byte của lưới vừa huỷ đã về, thì ô có thể lên 4 mẫu dù kịch bản đứng yên.
                resumes += u32::from(resumed && changed);
                if !touched && !resumed && !more_room && !matches!(op, 6 | 7) {
                    assert_eq!(damage.raw, [], "{case}");
                    quiet += 1;
                }
            }
        }
    }
    let counts = [
        copies,
        partial,
        meshes_only,
        quality,
        quiet,
        scaled,
        failed,
        swapped,
        lost,
    ];
    eprintln!(
        "đường C, từng phần, chỉ lưới, chỉ số mẫu, không gì đổi, scale, lỗi, thay lưới, mất device: {counts:?}; vượt ngân sách: {refused}, hết hạn chờ: {resumes}"
    );
    assert!(resumes > 0);
    assert!(counts.iter().all(|&n| n > 15), "{counts:?}");
}
