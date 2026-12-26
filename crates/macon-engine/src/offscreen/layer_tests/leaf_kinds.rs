//! Các lá thêm sau b4 (nhóm tứ giác, ô 3D, nét đứt, glyph COLR v1) trong nội dung lớp, ở mọi đường của bảng D-L, và đổi hệ
//! chữ khi có lớp.

use super::super::scene3d_tests::{last_samples, scene3d, small_scene};
use super::*;
use crate::display_list::Primitive;
use crate::gpu::SceneCounters;
use crate::gpu::frame_fault::{FrameFault, Stage, arm, disarm};
use crate::graphics::msaa::Msaa;
use crate::graphics::path::{Dash, StrokeStyle};
use crate::graphics::quads::{Camera2d, Quad, QuadEdges, QuadGroupHandle, QuadGroupPrimitive};
use crate::graphics::scene3d::MeshHandle;
use crate::graphics::scene3d::tests::cube;

const SIZE: (f32, f32) = (96.0, 64.0);
const SCALE: f32 = 1.25;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Quads,
    SeamlessQuads,
    /// Hình nhỏ hơn cỡ nhỏ nhất, có viền bán trong suốt.
    GrownQuads,
    /// Viền chỉ ở một số cạnh của mỗi hình (pipeline riêng).
    EdgedQuads,
    Scene3d,
    DashedStroke,
}

const KINDS: [Kind; 6] = [
    Kind::Quads,
    Kind::SeamlessQuads,
    Kind::GrownQuads,
    Kind::EdgedQuads,
    Kind::Scene3d,
    Kind::DashedStroke,
];

/// Tài nguyên của các lá; `[0]` là bản đủ màu, `[1]` là bản tự nhân alpha 0,5.
struct Kit {
    apart: [QuadGroupHandle; 2],
    joined: [QuadGroupHandle; 2],
    tiny: [QuadGroupHandle; 2],
    edged: [QuadGroupHandle; 2],
    mesh: MeshHandle,
}

impl Kit {
    fn new(r: &mut OffscreenRenderer) -> Self {
        let mut group = |step: f64, size: [f32; 2], alpha: f32| {
            let quads: Vec<Quad> = (0..9)
                .map(|i| {
                    let center = [f64::from(i % 3) * step, f64::from(i / 3) * step];
                    let shade = i as f32 / 8.0;
                    Quad::new(center, size, Color::new(shade, 0.3, 1.0 - shade, alpha))
                })
                .collect();
            r.create_quads(&quads).expect("nhóm tứ giác")
        };
        let apart = [1.0, 0.5].map(|alpha| group(14.0, [10.0, 7.0], alpha));
        let joined = [1.0, 0.5].map(|alpha| group(9.0, [9.0, 9.0], alpha));
        let tiny = [1.0, 0.5].map(|alpha| group(14.0, [2.0, 1.0], alpha));
        let edged = [1.0, 0.5].map(|alpha| group(14.0, [10.0, 7.0], alpha));
        let edges: Vec<QuadEdges> = (0..9)
            .map(|i| match i % 3 {
                0 => QuadEdges::ALL.without(QuadEdges::RIGHT),
                1 => QuadEdges::TOP | QuadEdges::BOTTOM,
                _ => QuadEdges::NONE,
            })
            .collect();
        for group in edged {
            r.set_quad_edges(group, 0, &edges).expect("cạnh");
        }
        let mesh = r.create_mesh(&cube(1.0)).expect("lưới");
        Self {
            apart,
            joined,
            tiny,
            edged,
            mesh,
        }
    }

    /// Một hình chữ nhật và một lá loại `kind` rời nhau, lá nằm trong một clip cắt mất một phần của nó. `half`: mọi alpha tự
    /// nhân 0,5 (ô 3D không có bản này).
    fn content(&self, kind: Kind, half: bool) -> DisplayList {
        let k = if half { 0.5 } else { 1.0 };
        let view = rect(20.0, 8.0, 64.0, 48.0);
        let mut inner = DisplayList::new();
        match kind {
            Kind::Quads | Kind::SeamlessQuads | Kind::GrownQuads | Kind::EdgedQuads => {
                let seamless = kind == Kind::SeamlessQuads;
                let groups = match kind {
                    Kind::SeamlessQuads => self.joined,
                    Kind::GrownQuads => self.tiny,
                    Kind::EdgedQuads => self.edged,
                    _ => self.apart,
                };
                let camera = Camera2d::new([11.0, 9.5], 1.2).with_rotation(0.3);
                let mut quads = QuadGroupPrimitive::new(groups[usize::from(half)], view, camera);
                if kind == Kind::GrownQuads {
                    let ink = Color::new(0.1, 0.8, 0.2, 0.6);
                    quads = quads.with_min_size(9.0).with_outline(2.0, ink);
                }
                if kind == Kind::EdgedQuads {
                    quads = quads.with_outline(2.0, Color::new(0.1, 0.8, 0.2, 0.6));
                }
                inner.push_quads(quads.with_seamless(seamless));
            }
            Kind::Scene3d => {
                assert!(!half, "ô 3D không có alpha để nhân");
                inner.push(scene3d(small_scene(self.mesh, view, 0.3)));
            }
            Kind::DashedStroke => {
                let mut path = PathBuilder::new();
                path.move_to(Point::new(24.0, 14.0))
                    .line_to(Point::new(58.0, 20.0))
                    .line_to(Point::new(30.0, 42.0));
                let dash = Dash::new(6.0, 4.0).expect("nét đứt");
                inner.push_path(PathPrimitive::stroke(
                    path.finish().expect("path"),
                    StrokeStyle::new(3.0).expect("nét").with_dash(dash),
                    faded(color(lr::BLUE), k),
                ));
            }
        }
        let mut list = beside(k);
        list.push_clip(clipped(rect(22.0, 6.0, 60.0, 46.0), inner));
        list
    }
}

/// Hình chữ nhật đứng cạnh lá trong [`Kit::content`], alpha nhân `k`: phần còn lại khi lá bị mất.
fn beside(k: f32) -> DisplayList {
    list_of(&[solid(rect(6.0, 6.0, 14.0, 20.0), faded(color(lr::RED), k))])
}

fn layered(content: DisplayList, opacity: f32) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_layer(layer(content, opacity));
    list
}

fn deny(check: LayerCheck, cause: LayerDenial) -> Option<Deny> {
    Some(Deny {
        check,
        cause,
        select: Select::All,
    })
}

fn shrink(px: i64) -> Option<Shrink> {
    Some(Shrink {
        px,
        edges: Edges::LeftTop,
        select: Select::All,
    })
}

fn close(got: &Image, want: &Image, limit: u8, what: &str) {
    let diff = got.max_channel_diff(want).expect("cùng cỡ");
    assert!(diff <= limit, "{what}: lệch {diff}/255");
}

/// Không chỗ nào còn bị giữ sau khung, và ô 3D (nếu có) được vẽ đúng một lần, không đếm là bị bỏ.
fn assert_settled(rig: &Rig, kind: Kind, what: &str) {
    let gpu = &rig.r.gpu;
    assert_eq!(gpu.acct.pending_instance, 0, "{what}: pending_instance");
    let want = SceneCounters {
        drawn: u32::from(kind == Kind::Scene3d),
        ..SceneCounters::default()
    };
    assert_eq!(gpu.scene_counts, want, "{what}: bộ đếm ô 3D");
    assert_eq!(gpu.layer_counts.nested_skipped, 0, "{what}");
}

/// Opacity 1: làm phẳng, đúng từng byte ảnh và số pass của nội dung đặt thẳng. Lá có mực riêng, ở cả hai bản alpha: các test
/// so ảnh với nội dung đặt thẳng không thấy được lá mất ở cả hai phía.
#[test]
fn each_leaf_kind_in_an_opaque_layer_matches_direct() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let kit = Kit::new(&mut rig.r);
    let [bare, bare_half] =
        [1.0, 0.5].map(|k| rig.draw(&beside(k), SIZE, SCALE, Color::WHITE).0.rgba);
    for kind in KINDS {
        let what = format!("{kind:?}");
        let (direct, plain) = rig.draw(&kit.content(kind, false), SIZE, SCALE, Color::WHITE);
        assert_ne!(direct.rgba, bare, "{what}: lá phải có mực");
        if kind != Kind::Scene3d {
            let (half, _) = rig.draw(&kit.content(kind, true), SIZE, SCALE, Color::WHITE);
            assert_ne!(half.rgba, bare_half, "{what}: lá nửa alpha phải có mực");
        }
        let list = layered(kit.content(kind, false), 1.0);
        let (got, work) = rig.draw(&list, SIZE, SCALE, Color::WHITE);
        assert_eq!(only_record(&what).row, LayerRow::L4, "{what}");
        assert_eq!(work.passes, plain.passes, "{what}: passes");
        assert_settled(&rig, kind, &what);
        same(&got, &direct, &what);
    }
}

/// Opacity 0,5 trong target có gốc khác 0: mọi pixel theo mô hình nhóm (`T_d ± 1`), và dựng lại vì biên hụt cho cùng ảnh.
#[test]
fn each_leaf_kind_in_a_layer_target_matches_the_model() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let kit = Kit::new(&mut rig.r);
    for kind in KINDS {
        let what = format!("{kind:?}");
        layer_hooks::reset();
        let (td, _) = rig.draw(&kit.content(kind, false), SIZE, SCALE, TRANSPARENT);
        let list = layered(kit.content(kind, false), 0.5);
        let (image, _) = rig.draw(&list, SIZE, SCALE, Color::WHITE);
        let record = only_record(&what);
        assert_eq!(record.row, LayerRow::L7, "{what}");
        assert_settled(&rig, kind, &what);
        let t = record.target.expect("T_L");
        assert!(t.x0 > 0 && t.y0 > 0, "{what}: gốc khác 0: {t:?}");
        check_text(&image, &td, t, &what, |_, _| true, |_, _| Vec::new());

        layer_hooks::set_shrink(shrink(4));
        let (again, _) = rig.draw(&list, SIZE, SCALE, Color::WHITE);
        assert_eq!(only_record(&what).row, LayerRow::L9, "{what}");
        assert_settled(&rig, kind, &format!("{what}, dựng lại"));
        close(&again, &image, 1, &format!("{what}, dựng lại"));
    }
}

/// Lùi trước dựng, sau dựng và sau dựng lại: lá vẽ thẳng vào cha với alpha nhân 0,5. Ô 3D so với bản có target, vì các lá của
/// nội dung rời nhau nên hai cách cho cùng ảnh.
#[test]
fn each_leaf_kind_falls_back_with_scaled_alpha() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let kit = Kit::new(&mut rig.r);
    for kind in KINDS {
        layer_hooks::reset();
        let list = layered(kit.content(kind, false), 0.5);
        let want = if kind == Kind::Scene3d {
            list.clone()
        } else {
            kit.content(kind, true)
        };
        let (want, _) = rig.draw(&want, SIZE, SCALE, Color::WHITE);
        for (row, px, check) in [
            (LayerRow::L5, None, LayerCheck::Pre),
            (LayerRow::L8, None, LayerCheck::Final),
            (LayerRow::L10, Some(4), LayerCheck::Rebuilt),
        ] {
            let what = format!("{kind:?} {row:?}");
            layer_hooks::set_shrink(px.and_then(shrink));
            layer_hooks::set_deny(deny(check, LayerDenial::Demand));
            let (got, _) = rig.draw(&list, SIZE, SCALE, Color::WHITE);
            assert_eq!(only_record(&what).row, row, "{what}");
            assert_settled(&rig, kind, &what);
            close(&got, &want, 2, &what);
        }
    }
}

/// Ô 3D lấy hết chỗ của target lớp: lớp lùi sau dựng và vẫn vẽ ô bằng target đã cấp, không xin thêm và không bỏ ô.
#[test]
fn a_cell_keeps_its_target_when_the_layer_runs_out_of_room() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let mesh = rig.r.create_mesh(&cube(1.0)).expect("lưới");
    rig.draw(&DisplayList::new(), SIZE, 1.0, Color::WHITE);
    let view = rect(16.0, 8.0, 80.0, 56.0);
    let mut content = DisplayList::new();
    content.push(scene3d(small_scene(mesh, view, 0.3)));
    let list = layered(content, 0.5);
    // Ảnh kết quả và depth 1 mẫu của ô (8 byte mỗi pixel), bản ghi vật và lượt ghép; target lớp cần thêm 4 byte mỗi pixel.
    let room = 64 * 48 * 8 + 1024;
    let budget = rig.base_bytes((96, 64)) + room;
    rig.r.set_budget(ResourceBudget::new(budget, u64::MAX));
    let (_, work) = rig.draw(&list, SIZE, 1.0, Color::WHITE);
    assert_eq!(only_record("thiếu chỗ").row, LayerRow::L8);
    let counts = rig.r.gpu.scene_counts;
    assert_eq!((counts.drawn, counts.skipped), (1, 0), "{counts:?}");
    assert_eq!(work.targets_created, 2, "ảnh kết quả và depth, một lần");
    assert_eq!(rig.r.gpu.acct.pending_instance, 0);
    assert_eq!(rig.r.resource_stats().diagnostics.over_budget, 0);
}

/// Nhóm tứ giác đổi màu dưới một lớp không đổi: damage là đúng ô nhìn của nhóm, ở mọi đường, kể cả trong nhánh dùng lại.
#[test]
fn changed_quads_in_a_layer_damage_only_their_view() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    for (row, opacity, px, check) in [
        (LayerRow::L4, 1.0, None, None),
        (LayerRow::L7, 0.5, None, None),
        (LayerRow::L9, 0.5, Some(4), None),
        (LayerRow::L5, 0.5, None, Some(LayerCheck::Pre)),
        (LayerRow::L8, 0.5, None, Some(LayerCheck::Final)),
    ] {
        for in_segment in [false, true] {
            let what = format!("{row:?} segment={in_segment}");
            let quad = Quad::new([0.0, 0.0], [100.0, 100.0], color(lr::RED));
            let group = rig.r.create_quads(&[quad]).expect("nhóm");
            let mut content = list_of(&[solid(rect(50.0, 20.0, 80.0, 50.0), Color::BLACK)]);
            content.push_quads(QuadGroupPrimitive::new(
                group,
                rect(16.0, 8.0, 40.0, 30.0),
                Camera2d::new([0.0, 0.0], 1.0),
            ));
            let mut list = layered(content, opacity);
            if in_segment {
                let mut outer = DisplayList::new();
                outer.push_segment(SegmentPrimitive::new(SegmentKey(3), list));
                list = outer;
            }
            layer_hooks::set_shrink(px.and_then(shrink));
            // `TooLarge`: lùi vì ngân sách làm khung sau thành toàn khung.
            layer_hooks::set_deny(check.and_then(|check| deny(check, LayerDenial::TooLarge)));
            rig.draw(&list, SIZE, 1.0, Color::WHITE);
            let (before, _) = rig.draw(&list, SIZE, 1.0, Color::WHITE);
            assert_eq!(only_record(&what).row, row, "{what}");
            assert_eq!(rig.r.last_damage().px, 0, "{what}: khung không đổi");
            let colors = [color(lr::BLUE)];
            rig.r.set_quad_colors(group, 0, &colors).expect("đổi màu");
            let (after, _) = rig.draw(&list, SIZE, 1.0, Color::WHITE);
            assert_ne!(after.rgba, before.rgba, "{what}: ảnh phải đổi");
            let damage = rig.r.last_damage();
            let raw = &damage.raw[..];
            assert_eq!(
                (damage.full, raw),
                (None, &[pixel_box(16, 8, 40, 30)][..]),
                "{what}"
            );
            rig.r.destroy_quads(group).expect("huỷ nhóm");
        }
    }
}

/// Hình 1 dp có tâm ở ngoài ô nhìn, to ra tới 24 dp thì lọt vào ô: target của lớp chứa hết phần to ra, ở lần dựng đầu, dựng lại
/// và lúc lùi. Đổi riêng cỡ nhỏ nhất hay viền dưới một lớp không đổi thì damage là ô nhìn.
#[test]
fn quads_grown_into_the_view_of_a_layer_are_kept() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let view = rect(16.0, 8.0, 64.0, 56.0);
    // Tâm ô nhìn là gốc bản đồ; nửa bề rộng ô là 24 dp, nên tâm hình ở ngoài mép trái 4 dp.
    let colors = [1.0, 0.5].map(|alpha| Color::new(1.0, 0.0, 0.0, alpha));
    let [group, half] = colors.map(|c| {
        let quad = Quad::new([-28.0, 0.0], [1.0, 1.0], c);
        rig.r.create_quads(&[quad]).expect("nhóm")
    });
    let content = |group, min_size: f32, outline: f32| {
        let camera = Camera2d::new([0.0, 0.0], 1.0);
        let mut list = DisplayList::new();
        list.push_quads(
            QuadGroupPrimitive::new(group, view, camera)
                .with_min_size(min_size)
                .with_outline(outline, Color::new(0.0, 0.0, 1.0, 1.0)),
        );
        list
    };
    let (empty, _) = rig.draw(&DisplayList::new(), SIZE, 1.0, TRANSPARENT);
    let (small, _) = rig.draw(&content(group, 0.0, 3.0), SIZE, 1.0, TRANSPARENT);
    same(&small, &empty, "chưa to ra thì ở ngoài ô nhìn");
    let (td, _) = rig.draw(&content(group, 24.0, 3.0), SIZE, 1.0, TRANSPARENT);
    // Hình to ra là [0, 24) x [20, 44) px, ô nhìn giữ phần x từ 16: viền ở x = 22, ruột ở x = 18.
    assert_eq!(td.pixel(22, 32), [0, 0, 255, 255], "viền");
    assert_eq!(td.pixel(18, 32), [255, 0, 0, 255], "ruột");
    assert_eq!(td.pixel(15, 32), [0; 4], "ngoài ô nhìn");

    let list = layered(content(group, 24.0, 3.0), 0.5);
    for (row, px) in [(LayerRow::L7, None), (LayerRow::L9, Some(4))] {
        let what = format!("{row:?}");
        layer_hooks::set_shrink(px.and_then(shrink));
        let (image, _) = rig.draw(&list, SIZE, 1.0, Color::WHITE);
        let record = only_record(&what);
        assert_eq!(record.row, row, "{what}");
        let t = record.target.expect("T_L");
        assert!(contains(t, 16, 20) && contains(t, 23, 43), "{what}: {t:?}");
        check_text(&image, &td, t, &what, |_, _| true, |_, _| Vec::new());
    }
    layer_hooks::set_shrink(None);
    let (want, _) = rig.draw(&content(half, 24.0, 3.0), SIZE, 1.0, Color::WHITE);
    layer_hooks::set_deny(deny(LayerCheck::Final, LayerDenial::Demand));
    let (image, _) = rig.draw(&list, SIZE, 1.0, Color::WHITE);
    assert_eq!(only_record("lùi").row, LayerRow::L8);
    close(&image, &want, 2, "lùi");
    layer_hooks::set_deny(None);

    // Khung sau một lần lùi vì ngân sách là toàn khung, nên vẽ một khung trước khi so damage.
    rig.draw(&list, SIZE, 1.0, Color::WHITE);
    for (what, min_size, outline) in [("cỡ nhỏ nhất", 28.0, 3.0), ("viền", 28.0, 5.0)] {
        let list = layered(content(group, min_size, outline), 0.5);
        rig.draw(&list, SIZE, 1.0, Color::WHITE);
        let damage = rig.r.last_damage();
        assert_eq!(
            (damage.full, &damage.raw[..]),
            (None, &[pixel_box(16, 8, 64, 56)][..]),
            "{what}"
        );
    }
}

/// Với `R`: lớp có ô 3D đổi góc nhìn, hay có nhóm bị huỷ, vẽ lại một phần cho đúng ảnh vẽ cả khung; lớp không đổi thì không vẽ
/// ô nào.
#[test]
fn a_retained_frame_redraws_layers_with_new_leaves() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    rig.r.set_retained_target(true);
    let kit = Kit::new(&mut rig.r);
    let scene = |turn: f32| {
        let mut content = kit.content(Kind::Quads, false);
        let view = rect(66.0, 40.0, 90.0, 60.0);
        content.push(scene3d(small_scene(kit.mesh, view, turn)));
        let mut list = list_of(&[solid(rect(0.0, 0.0, 4.0, 4.0), Color::BLACK)]);
        list.push_layer(layer(content, 0.5));
        list
    };
    let list = scene(0.3);
    for _ in 0..3 {
        rig.draw(&list, SIZE, SCALE, Color::WHITE);
    }
    assert_eq!(rig.r.gpu.scene_counts.drawn, 0, "khung không đổi");
    let whole = |rig: &mut Rig, list: &DisplayList| {
        rig.r.set_retained_target(false);
        let (image, _) = rig.draw(list, SIZE, SCALE, Color::WHITE);
        rig.r.set_retained_target(true);
        for _ in 0..3 {
            rig.draw(list, SIZE, SCALE, Color::WHITE);
        }
        image
    };
    let turned = scene(1.1);
    let (image, work) = rig.draw(&turned, SIZE, SCALE, Color::WHITE);
    assert_eq!(rig.r.gpu.scene_counts.drawn, 1);
    assert!(work.render_path.is_some() && !work.full_redraw, "{work:?}");
    same(&image, &whole(&mut rig, &turned), "đổi góc nhìn");

    rig.r.destroy_quads(kit.apart[0]).expect("huỷ nhóm");
    let (image, work) = rig.draw(&turned, SIZE, SCALE, Color::WHITE);
    assert!(!work.full_redraw, "{work:?}");
    same(&image, &whole(&mut rig, &turned), "huỷ nhóm");
}

/// Nhóm và lưới bị huỷ sau khi khung có lớp đã ghi lệnh mà chưa gửi: khung vẫn đúng ảnh, byte chỉ về sau khi gửi.
#[test]
fn resources_destroyed_before_submit_are_still_drawn_in_a_layer() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let kit = Kit::new(&mut rig.r);
    let mut content = kit.content(Kind::Quads, false);
    let view = rect(66.0, 40.0, 90.0, 60.0);
    content.push(scene3d(small_scene(kit.mesh, view, 0.3)));
    let list = layered(content, 0.5);
    let (expected, _) = rig.draw(&list, SIZE, 1.0, Color::WHITE);
    let r = &mut rig.r;
    let size = (96, 64);
    let image = {
        let _gpu = lock_gpu();
        r.gpu.begin_attempt(99, ProfileLevel::Counters);
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
        let texture = r.gpu.core.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("layer target test"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let full = r
            .gpu
            .draw_frame(&view, None, Color::WHITE, &list, None, 1.0, size);
        assert!(!full);
        assert_eq!(r.gpu.layer_counts.layers, 1);
        let held = r.gpu.stats().gpu_bytes_held;
        r.gpu.destroy_mesh(kit.mesh).expect("huỷ lưới");
        r.gpu.destroy_quads(kit.apart[0]).expect("huỷ nhóm");
        assert_eq!(r.gpu.stats().gpu_bytes_held, held, "chưa gửi");
        let bytes = r.read_back(&texture, size.0, size.1, &Instant::now);
        r.gpu.end_attempt();
        r.gpu.drain_meshes();
        r.gpu.quads.drain_progress();
        assert!(r.gpu.stats().gpu_bytes_held < held, "byte về sau khi gửi");
        into_straight(bytes.expect("đọc về"), true)
    };
    assert_eq!(image.rgba, expected.rgba);
}

/// Mất device ngay trước khi gửi khung có lớp chứa mọi loại lá: lỗi được trả, không chỗ nào còn bị giữ.
#[test]
fn a_device_lost_with_a_layer_leaves_nothing_held() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let kit = Kit::new(&mut rig.r);
    let mut list = DisplayList::new();
    for kind in KINDS {
        list.push(Primitive::Layer(layer(kit.content(kind, false), 0.5)));
    }
    rig.draw(&list, SIZE, SCALE, Color::WHITE);
    assert_eq!(rig.r.gpu.layer_counts.layers as usize, KINDS.len());
    arm(Stage::Submit, FrameFault::Lost, rig.r.gpu.textures.health());
    let (result, _) = rig.try_draw(&list, SIZE, SCALE, Color::WHITE);
    assert!(!disarm(), "chặng Submit chưa chạy");
    assert!(matches!(result, Err(Error::DeviceLost(_))), "{result:?}");
    let acct = &rig.r.gpu.acct;
    assert_eq!((acct.reserved_gpu, acct.pending_instance), (0, 0));
    rig.r.destroy_quads(kit.apart[0]).expect("huỷ nhóm");
    rig.r.destroy_mesh(kit.mesh).expect("huỷ lưới");
}

/// Hai `TextSystem` thay nhau vẽ trên một bộ vẽ, lớp có chữ phải dựng lại: lần phát lại chỉ rút glyph mà lần dựng bị bỏ của
/// hệ đang vẽ đã chèn. Mỗi ảnh bằng ảnh của một bộ vẽ mới, và không glyph nào của hệ kia mất chỗ trong atlas.
#[test]
fn switching_text_systems_keeps_glyphs_when_a_layer_is_rebuilt() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let (Some(mut rig), Some(mut fresh)) = (Rig::new(), Rig::new()) else {
        return;
    };
    let mut other = TextSystem::with_font_data(FONT.to_vec()).expect("font thử");
    let words = |word: &str| {
        let at = Point::new(20.0, 24.0);
        let mut content = list_of(&[solid(rect(12.0, 12.0, 18.0, 60.0), color(lr::RED))]);
        content.push_text(TextPrimitive::new(
            at,
            word,
            Color::BLACK,
            TextStyle::new(14.0),
        ));
        content
    };
    let mut entries = 0;
    for (turn, (word, rebuilt)) in [
        ("Agbcd", false),
        ("xyzAg", true),
        ("Aghkm", true),
        ("xyzuv", true),
        ("Agbcd", false),
    ]
    .into_iter()
    .enumerate()
    {
        let what = format!("lượt {turn}: {word}");
        let list = if rebuilt {
            layered(words(word), 0.5)
        } else {
            words(word)
        };
        layer_hooks::reset();
        fresh.text = TextSystem::with_font_data(FONT.to_vec()).expect("font thử");
        let (want, _) = fresh.draw(&list, SIZE, 1.0, Color::WHITE);
        layer_hooks::set_shrink(shrink(4));
        let (got, _) = rig.draw(&list, SIZE, 1.0, Color::WHITE);
        if rebuilt {
            let record = only_record(&what);
            assert_eq!(record.row, LayerRow::L9, "{what}");
            assert_eq!(record.uploads[1], 0, "{what}: lần dựng lại nạp glyph");
        }
        close(&got, &want, 1, &what);
        assert_eq!(rig.r.gpu.stale_glyphs(), 0, "{what}");
        let loaded = rig.r.resource_stats().glyph_cache_entries;
        assert!(loaded >= entries, "{what}: mất glyph đã nạp");
        entries = loaded;
        std::mem::swap(&mut rig.text, &mut other);
    }
    // Hệ thứ nhất: A g b c d h k m; hệ thứ hai: x y z A g u v.
    assert_eq!(entries, 15);
}

/// MSAA 4 mẫu: lớp có một ô 3D và một path, ở làm phẳng, trong target, dựng lại và lùi, giữ đủ 4 mẫu của ô và cho ảnh như
/// nội dung đặt thẳng ở cùng cấu hình.
#[test]
fn a_cell_in_a_layer_keeps_four_samples() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    // Hình, ô 3D và path rời nhau, nên lùi (nhân alpha từng lá) cho cùng ảnh với nhóm.
    let content = |kit: &Kit| {
        let mut list = kit.content(Kind::Scene3d, false);
        let mut path = PathBuilder::new();
        path.move_to(Point::new(4.0, 34.0))
            .line_to(Point::new(16.0, 40.0))
            .line_to(Point::new(6.0, 58.0));
        list.push_path(PathPrimitive::stroke(
            path.finish().expect("path"),
            StrokeStyle::new(3.0).expect("nét"),
            color(lr::BLUE),
        ));
        list
    };
    let mut aliased = None;
    for (msaa, samples) in [(Msaa::Off, 1), (Msaa::Auto, 4), (Msaa::X4, 4)] {
        let Some(mut rig) = Rig::with_config(OffscreenConfig::new().with_msaa(msaa)) else {
            return;
        };
        let kit = Kit::new(&mut rig.r);
        let (direct, _) = rig.draw(&content(&kit), SIZE, SCALE, Color::WHITE);
        let root = rig.r.gpu.last_plan.as_ref().expect("kế hoạch");
        assert_eq!(root.root_samples(), samples, "{msaa:?}: phần 2D");
        let (td, _) = rig.draw(&content(&kit), SIZE, SCALE, TRANSPARENT);
        let mut grouped = None;
        for (row, opacity, px, check) in [
            (LayerRow::L4, 1.0, None, None),
            (LayerRow::L7, 0.5, None, None),
            (LayerRow::L9, 0.5, Some(4), None),
            (LayerRow::L5, 0.5, None, Some(LayerCheck::Pre)),
            (LayerRow::L8, 0.5, None, Some(LayerCheck::Final)),
            (LayerRow::L10, 0.5, Some(4), Some(LayerCheck::Rebuilt)),
        ] {
            let what = format!("{msaa:?} {row:?}");
            layer_hooks::set_shrink(px.and_then(shrink));
            layer_hooks::set_deny(check.and_then(|check| deny(check, LayerDenial::Demand)));
            let list = layered(content(&kit), opacity);
            let (image, _) = rig.draw(&list, SIZE, SCALE, Color::WHITE);
            let record = only_record(&what);
            assert_eq!(record.row, row, "{what}");
            assert_eq!(last_samples(&rig.r), [samples], "{what}: số mẫu của ô");
            assert_settled(&rig, Kind::Scene3d, &what);
            match (row, &grouped) {
                (LayerRow::L4, _) => same(&image, &direct, &what),
                (LayerRow::L7 | LayerRow::L9, _) => {
                    let t = record.target.expect("T_L");
                    check_text(&image, &td, t, &what, |_, _| true, |_, _| Vec::new());
                    grouped = Some(image);
                }
                (_, Some(grouped)) => close(&image, grouped, 2, &what),
                (_, None) => panic!("{what}: chưa có ảnh nhóm"),
            }
        }
        layer_hooks::reset();
        // Tiền đề: 4 mẫu thật sự đổi mép của vật trong lớp.
        let grouped = grouped.expect("ảnh nhóm");
        match &aliased {
            None => aliased = Some(grouped),
            Some(aliased) => {
                let cell = |x: u32, y: u32| (28..102).contains(&x) && (8..65).contains(&y);
                let changed = (0..grouped.height)
                    .flat_map(|y| (0..grouped.width).map(move |x| (x, y)))
                    .filter(|&(x, y)| cell(x, y) && grouped.pixel(x, y) != aliased.pixel(x, y))
                    .count();
                assert!(changed > 20, "{msaa:?}: {changed} pixel khác 1 mẫu");
            }
        }
    }
}

/// Viewport và lớp lồng bị bỏ (b4): ô 3D nhìn thấy được trong đó đếm vào `scenes_skipped` công khai đúng một lần mỗi khung,
/// ở mọi dòng của bảng D-L; ô không nhìn thấy thì không đếm.
#[test]
fn cells_lost_with_nested_content_are_counted() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let mesh = rig.r.create_mesh(&cube(1.0)).expect("lưới");
    let seen = rect(30.0, 8.0, 60.0, 40.0);
    let outside = rect(200.0, 8.0, 230.0, 40.0);
    let corner = rect(2.0, 2.0, 8.0, 8.0);
    let cell = |at: Rect| {
        let mut list = DisplayList::new();
        list.push(scene3d(small_scene(mesh, at, 0.3)));
        list
    };
    let mut both = cell(seen);
    both.push(scene3d(small_scene(mesh, outside, 0.3)));
    let viewport = |at: Rect| {
        let mut content = cell(rect(0.0, 0.0, 12.0, 12.0));
        let more = cell(rect(12.0, 0.0, 24.0, 12.0));
        content.push_segment(SegmentPrimitive::new(SegmentKey(3), more));
        ViewportPrimitive::new(at, Color::WHITE, content)
    };
    let in_viewport = |at: Rect| {
        let mut list = DisplayList::new();
        list.push_viewport(viewport(at));
        list
    };
    let shaped = |at: Rect| {
        let shape = LayerShape::rounded_rect(at, 0.0).expect("hình lớp");
        let mut list = DisplayList::new();
        list.push_layer(layer(cell(seen), 0.5).with_shape(shape));
        list
    };
    let in_clip = |at: Rect, content: DisplayList| {
        let mut list = DisplayList::new();
        list.push_clip(clipped(at, content));
        list
    };
    let cases = [
        ("viewport", in_viewport(seen), 2),
        ("viewport rỗng", in_viewport(rect(30.0, 8.0, 30.0, 8.0)), 2),
        ("viewport trong clip", in_clip(seen, in_viewport(seen)), 2),
        ("lớp con", layered(cell(seen), 0.5), 1),
        ("lớp con chứa viewport", layered(in_viewport(seen), 0.5), 2),
        (
            "viewport chứa lớp",
            {
                let mut list = DisplayList::new();
                let content = layered(cell(rect(0.0, 0.0, 12.0, 12.0)), 0.5);
                list.push_viewport(ViewportPrimitive::new(seen, Color::WHITE, content));
                list
            },
            1,
        ),
        ("viewport ngoài đích", in_viewport(outside), 0),
        (
            "viewport ngoài clip",
            in_clip(rect(2.0, 2.0, 8.0, 8.0), in_viewport(seen)),
            0,
        ),
        ("clip ngoài đích", in_clip(outside, in_viewport(seen)), 0),
        ("lớp con opacity 0", layered(cell(seen), 0.0), 0),
        ("lớp con có hình", shaped(seen), 1),
        ("lớp con có hình ngoài đích", shaped(outside), 0),
        // Phần bị bỏ nhìn thấy được, nhưng ô bên trong thì không.
        ("lớp con, một ô ngoài đích", layered(both.clone(), 0.5), 1),
        ("lớp con có hình, ô ngoài hình", shaped(corner), 0),
        (
            "lớp con, ô ngoài clip",
            layered(in_clip(corner, cell(seen)), 0.5),
            0,
        ),
        (
            "viewport, một ô ngoài viewport",
            {
                let mut content = cell(rect(0.0, 0.0, 12.0, 12.0));
                content.push_segment(SegmentPrimitive::new(
                    SegmentKey(4),
                    cell(rect(40.0, 0.0, 52.0, 12.0)),
                ));
                let mut list = DisplayList::new();
                list.push_viewport(ViewportPrimitive::new(seen, Color::WHITE, content));
                list
            },
            1,
        ),
    ];
    let mut check = |list: &DisplayList, row: Option<LayerRow>, lost: u32, what: &str| {
        let before = rig.r.resource_stats().diagnostics;
        rig.draw(list, SIZE, 1.0, Color::WHITE);
        if let Some(row) = row {
            assert_eq!(only_record(what).row, row, "{what}");
        }
        let after = rig.r.resource_stats().diagnostics;
        let counted = after.scenes_skipped - before.scenes_skipped;
        assert_eq!(counted, u64::from(lost), "{what}: scenes_skipped");
        assert_eq!(after.over_budget, before.over_budget, "{what}");
        let counts = SceneCounters {
            skipped: lost,
            ..SceneCounters::default()
        };
        assert_eq!(rig.r.gpu.scene_counts, counts, "{what}");
    };
    for (name, nested, lost) in &cases {
        // Chỉ có nội dung lồng: biên rỗng, lớp bị cull ở L3 mà không dựng.
        let what = format!("{name} L3");
        layer_hooks::reset();
        check(
            &layered(nested.clone(), 0.5),
            Some(LayerRow::L3),
            *lost,
            &what,
        );
        check(&layered(nested.clone(), 0.0), Some(LayerRow::L1), 0, name);
        let mut content = list_of(&[solid(rect(6.0, 6.0, 20.0, 26.0), color(lr::RED))]);
        for primitive in nested.iter() {
            content.push(primitive.clone());
        }
        for (row, opacity, px, denied) in [
            (LayerRow::L4, 1.0, None, None),
            (LayerRow::L7, 0.5, None, None),
            (LayerRow::L9, 0.5, Some(4), None),
            (LayerRow::L5, 0.5, None, Some(LayerCheck::Pre)),
            (LayerRow::L8, 0.5, None, Some(LayerCheck::Final)),
            (LayerRow::L10, 0.5, Some(4), Some(LayerCheck::Rebuilt)),
        ] {
            let what = format!("{name} {row:?}");
            layer_hooks::set_shrink(px.and_then(shrink));
            // `TooLarge`: lùi mà không tính là thiếu ngân sách.
            layer_hooks::set_deny(denied.and_then(|at| deny(at, LayerDenial::TooLarge)));
            check(&layered(content.clone(), opacity), Some(row), *lost, &what);
        }
    }
    // Lớp trong viewport của lớp chính cũng bị bỏ (b4).
    layer_hooks::reset();
    for (opacity, lost) in [(1.0, 1), (0.5, 1), (0.0, 0)] {
        let content = layered(cell(rect(0.0, 0.0, 12.0, 12.0)), opacity);
        let mut list = DisplayList::new();
        list.push_viewport(ViewportPrimitive::new(seen, Color::WHITE, content));
        check(
            &list,
            None,
            lost,
            &format!("viewport chứa lớp opacity {opacity}"),
        );
    }
}

/// Atlas màu đầy giữa khung, lớp có glyph COLR v1 phải dựng lại (L9) hay lùi sau dựng lại (L10): ảnh, số lần gọi
/// `colr::render` và số glyph bị bỏ như đường không lớp có cùng lịch sử. Lần phát lại không vẽ lại glyph nào bằng CPU, kể cả
/// glyph mà lần dựng bị bỏ không có chỗ.
#[test]
fn colr_v1_glyphs_of_a_rebuilt_layer_survive_a_full_atlas() {
    const COLR_V1: &[u8] = include_bytes!("../../../tests/fonts/MaconTestColrV1Paint.ttf");
    const SIDE: (f32, f32) = (256.0, 256.0);
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    // Mỗi cỡ là một khoá glyph, một atlas màu chứa khoảng 20 tới 25 glyph cỡ này. `half`: alpha tự nhân 0,5.
    let words = |sizes: std::ops::Range<u16>, half: bool| {
        let k = if half { 0.5 } else { 1.0 };
        let mut list = list_of(&[solid(rect(8.0, 8.0, 20.0, 240.0), faded(color(lr::RED), k))]);
        // Clip giữ biên ước lượng của chữ ở bên phải hình, nên thu biên (`shrink`) chắc chắn làm mực của hình tràn.
        let mut glyphs = DisplayList::new();
        for i in sizes {
            glyphs.push_text(TextPrimitive::new(
                Point::new(28.0, 12.0),
                "\u{E000}",
                faded(Color::BLACK, k),
                TextStyle::new(200.0 + f32::from(i) / 64.0),
            ));
        }
        list.push_clip(clipped(rect(24.0, 8.0, 248.0, 248.0), glyphs));
        list
    };
    let colr_rig = || {
        let mut rig = Rig::new()?;
        rig.text = TextSystem::with_font_data(COLR_V1.to_vec()).expect("font thử");
        Some(rig)
    };
    // (kết quả, số glyph vẽ bằng CPU, số glyph bị bỏ) của một khung.
    let frame = |rig: &mut Rig, list: &DisplayList, clear: Color| {
        let rendered = rig.text.colr_rendered;
        let dropped = rig.r.resource_stats().diagnostics.glyphs_dropped;
        let (result, _) = rig.try_draw(list, SIDE, 1.0, clear);
        let dropped = rig.r.resource_stats().diagnostics.glyphs_dropped - dropped;
        (result, rig.text.colr_rendered - rendered, dropped)
    };
    for (row, denied) in [
        (LayerRow::L9, None),
        (LayerRow::L10, Some(LayerCheck::Rebuilt)),
    ] {
        let (Some(mut layers), Some(mut plain)) = (colr_rig(), colr_rig()) else {
            return;
        };
        let fallback = denied.is_some();
        let clear = if fallback { Color::WHITE } else { TRANSPARENT };
        layer_hooks::set_shrink(shrink(4));
        layer_hooks::set_deny(denied.and_then(|at| deny(at, LayerDenial::Demand)));
        // Hai bộ glyph thay nhau: mỗi bộ vừa atlas, cả hai thì không, nên từ khung thứ hai atlas đầy giữa khung và khung
        // được vẽ lại sau khi xoá atlas.
        for turn in 0..5_u16 {
            let what = format!("{row:?}, lượt {turn}");
            let from = (turn % 2) * 100;
            let sizes = from..from + 14;
            let (want, want_rendered, want_dropped) =
                frame(&mut plain, &words(sizes.clone(), fallback), clear);
            let list = layered(words(sizes, false), 0.5);
            let (got, rendered, dropped) = frame(&mut layers, &list, Color::WHITE);
            let (want, got) = (want.expect("ảnh thẳng"), got.expect("ảnh lớp"));
            let record = only_record(&what);
            assert_eq!(record.row, row, "{what}");
            if turn > 0 {
                assert!(want_rendered > 14, "{what}: tiền đề, atlas đầy giữa khung");
            }
            assert_eq!((rendered, dropped), (want_rendered, want_dropped), "{what}");
            if fallback {
                close(&got, &want, 1, &what);
            } else {
                let t = record.target.expect("T_L");
                check_text(&got, &want, t, &what, |_, _| true, |_, _| Vec::new());
            }
            assert_eq!(layers.r.gpu.stale_glyphs(), 0, "{what}");
        }
        // Một khung không bao giờ vừa atlas: offscreen báo lỗi, và từ khung thứ ba không glyph nào phải vẽ lại bằng CPU.
        for turn in 0..4 {
            let what = format!("{row:?}, quá atlas, khung {turn}");
            let (want, want_rendered, want_dropped) =
                frame(&mut plain, &words(200..240, fallback), clear);
            let list = layered(words(200..240, false), 0.5);
            let (got, rendered, dropped) = frame(&mut layers, &list, Color::WHITE);
            for result in [&want, &got] {
                assert!(
                    matches!(result, Err(Error::Device(e)) if e.contains("glyph atlas too small")),
                    "{what}"
                );
            }
            assert_eq!(only_record(&what).row, row, "{what}");
            assert!(want_dropped > 0, "{what}: tiền đề, atlas đầy");
            assert_eq!((rendered, dropped), (want_rendered, want_dropped), "{what}");
            assert!(turn < 2 || rendered == 0, "{what}: vẽ {rendered} glyph");
        }
    }
}
