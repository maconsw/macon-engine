//! Ô 3D (`Primitive::Scene3d`, ADR 0020) trong khung 2D: chọn chỗ và cấp target lúc dựng, ghép ảnh kết quả vào lớp cha như
//! ảnh của viewport, và ghi pass lúc encode.
//!
//! - Ô là một nút lá của cây target (`NodeKind::Scene3d`), con của lớp chính, của một viewport hoặc của một lớp có
//!   target. Trong lớp làm phẳng hay lùi, ô là con của lớp chính. Lớp dựng lại thì dùng tiếp ô đã nhận chỗ (`Gpu::reuse_cell`).
//! - Chỗ được xin hai bước (ADR 0015 QĐ-4: ô về 1 mẫu trước khi hình 2D nào bị bỏ). Lúc DỰNG, ô chỉ xin chỗ cho 1 mẫu: ảnh
//!   kết quả được cấp, byte của depth 1 mẫu được giữ chỗ trong sổ của pool (`PoolBook::hold_depth`). Dựng xong và phần 2D đã xin
//!   attachment của nó thì `Gpu::settle_scene3d` trả phần giữ chỗ và nâng từng ô lên 4 mẫu nếu còn chỗ, theo thứ tự danh sách.
//!   Cả hai bước đứng trước khi khung chọn đường và pin `R` (`Gpu::choose_path`), và không dựng lại khung.
//! - Khung đọc `R` thì `R` không bao giờ bị thả vì ô 3D.
//! - Số mẫu của từng ô độc lập với phần 2D và với ô khác. Theo sửa 20 của ADR 0015 (PR #416).
//! - Mỗi khung chọn lại số mẫu của từng ô, nên ô thiếu chỗ được thử lại ngay. Kết quả đổi so với khung trước thì damage là
//!   đúng ô đó (`damage/cells.rs`); khung không thành khung thiếu (`Gpu::drop_mark`).

use glam::Mat4;

use crate::damage::{CellId, PixelBox, quad_box};
use crate::display_list::layer::LayerPrimitive;
use crate::display_list::{DisplayList, Primitive, ViewportPrimitive};
use crate::geometry::Color;
use crate::graphics::msaa::Msaa;
use crate::graphics::scene3d::{Object3d, Scene3dPrimitive};
use crate::profile::add_ns;
use crate::resource::BYTES_PER_QUAD;

use super::super::admit::{Item, SceneHolder};
use super::super::batch::BatchKind;
use super::super::clip::{ClipState, PixelRect};
use super::super::context::Gpu;
use super::super::instance::write_floats;
use super::super::layer_bounds::layer_shape_box;
use super::super::plan::{FramePlan, NodeKind, PassDesc, Scene3dSlots};
use super::super::samples::SampleChoice;
use super::super::scene3d::{RECORD_BYTES, Scene, SceneCell, SceneFrame, SceneObject};
use super::super::target::{scene_texture_limit, viewport_placement};
use super::super::targets::book::{MSAA_SAMPLES, TargetDesc};
use super::layer::leaf_ink;
use super::{BLIT_TINT, BuiltLayer, ChildLayer, LayerBuild, clear_rgba};

/// Bộ đếm ô 3D của một lần vẽ; lần vẽ lại (atlas đầy) đếm từ đầu.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct SceneCounters {
    /// Ô có pass trong khung.
    pub(crate) drawn: u32,
    /// Ô đã vẽ với ít mẫu hơn số xin; cộng vào `effects_degraded` của khung. Ô bị kế hoạch bỏ không tính ở đây.
    pub(crate) degraded: u32,
    /// Ô bị bỏ, vì bất kỳ lý do nào, kể cả mất theo viewport chứa nó (`Diagnostics::scenes_skipped`).
    pub(crate) skipped: u32,
    /// Ô bị bỏ hay hạ mẫu vì thiếu chỗ: khung sau có thể vẽ khác dù danh sách không đổi.
    pub(crate) short: u32,
    /// Vật bị bỏ trong các ô đã vẽ (`Diagnostics::mesh_draws_skipped`).
    pub(crate) objects_skipped: u64,
}

/// Cảnh của một nút ô 3D và chỗ của ô trong bản ghi damage của khung.
#[derive(Debug, Clone)]
pub(super) struct CellNode {
    pub(super) scene: Scene3dPrimitive,
    /// `None`: khung không ghi damage, hoặc ô không có pixel nào.
    record: Option<CellId>,
}

/// Byte buffer bản ghi của cảnh.
pub(super) fn record_bytes(scene: &Scene3dPrimitive) -> u64 {
    scene.objects.len() as u64 * RECORD_BYTES
}

/// Vật cho pass 3D: màu sang tuyến tính như mọi màu 2D, alpha bỏ qua (vật luôn đặc). Ma trận không dùng được thì pass bỏ vật và đếm.
fn scene_object(object: &Object3d) -> SceneObject {
    let [r, g, b, _] = clear_rgba(Color {
        a: 1.0,
        ..object.color
    });
    SceneObject {
        mesh: object.mesh,
        model: Mat4::from_cols_array_2d(&object.transform),
        color: [r, g, b],
    }
}

/// Số ô 3D trong nội dung `list` của một viewport hay lớp bị bỏ, trừ ô trong lớp có opacity 0. Nội dung chưa được dựng nên không
/// biết ô nào nằm ngoài vùng thấy được: mọi ô khác đều tính.
fn cells_in(list: &DisplayList) -> u32 {
    list.iter()
        .map(|primitive| match primitive {
            Primitive::Scene3d(_) => 1,
            Primitive::Clip(group) => cells_in(group.content()),
            Primitive::Segment(segment) => cells_in(segment.content()),
            Primitive::Viewport(viewport) => cells_in(&viewport.content),
            Primitive::Layer(layer) if layer.opacity() > 0.0 => cells_in(layer.content()),
            _ => 0,
        })
        .sum()
}

impl Gpu {
    /// Một ô 3D gặp trong `build` với clip `clip`; ghi đúng một lá damage: cả ô (khối nguyên, QĐ-8), hoặc rỗng khi ô không
    /// nhìn thấy được. Ô bị bỏ vẫn ghi biên: nó có thể hiện ra ở khung sau trong một nhánh dùng lại, tức không được ghi lại.
    pub(super) fn add_scene3d(
        &mut self,
        build: &mut LayerBuild<'_>,
        scene: &Scene3dPrimitive,
        clip: ClipState,
    ) {
        let limit = scene_texture_limit(&self.core.device.limits());
        let Some((at, size)) = viewport_placement(&scene.rect, build.scale, limit) else {
            self.scene_counts.skipped += 1;
            self.record_leaf(build, || None);
            return;
        };
        // Không nhìn thấy: không xin chỗ và không đếm là bị bỏ, như viewport (issue #239).
        let placed = PixelRect::from_clip(&scene.rect, build.scale);
        if clip.scissor.intersect(placed).is_none() {
            self.record_leaf(build, || None);
            return;
        }
        let quad = [at.0 as f32, at.1 as f32, size.0 as f32, size.1 as f32];
        self.record_leaf(build, || quad_box(quad, clip.scissor.pixel_box()));
        let child = match self.reuse_cell(build, scene, size) {
            Some(child) => child,
            None => {
                let record =
                    self.record_cell(build, scene, quad_box(quad, clip.scissor.pixel_box()));
                let Some(child) = self.scene3d_node(build, scene, size, record) else {
                    self.scene_counts.skipped += 1;
                    return;
                };
                // Bản ghi vật sống tới khi khung submit; `draw_frame` trừ lại.
                self.acct.pending_instance += child.used();
                child
            }
        };
        build.children.push(child);
        // Trong lớp: quad dời về gốc của target, hệ số lùi nhân vào alpha của lượt ghép, và ô góp mực của lớp.
        build.note_ink(leaf_ink(quad, clip));
        let mut instance = [0.0; BYTES_PER_QUAD / size_of::<f32>()];
        instance[..4].copy_from_slice(&quad);
        instance[4..8].copy_from_slice(&[0.0, 0.0, 1.0, 1.0]);
        instance[8..12].copy_from_slice(&BLIT_TINT);
        instance[12] = build.physical.0 as f32;
        instance[13] = build.physical.1 as f32;
        if build.in_layer {
            instance[0] -= build.origin.0 as f32;
            instance[1] -= build.origin.1 as f32;
            instance[11] *= build.alpha;
        }
        write_floats(&instance, &mut build.blit_bytes);
        let scissor = build.local(clip);
        build.plan.push(BatchKind::Viewport, 1, scissor);
    }

    /// Ô mà lần dựng vừa bị bỏ của lớp đã nhận chỗ cho đúng cảnh này, nếu `build` đang phát lại: giữ nguyên target, phần giữ
    /// depth, byte bản ghi vật và bản ghi damage. Lần phát lại duyệt cùng danh sách với cùng clip, nên thứ tự ô không đổi; ô bị
    /// từ chối ở lần trước không có ở đây và được xin lại.
    fn reuse_cell(
        &mut self,
        build: &mut LayerBuild<'_>,
        scene: &Scene3dPrimitive,
        size: (u32, u32),
    ) -> Option<ChildLayer> {
        let same = |child: &ChildLayer| {
            child.size == size
                && child
                    .scene
                    .as_ref()
                    .is_some_and(|node| node.scene == *scene)
        };
        let at = build.spare_cells.iter().position(same)?;
        Some(build.spare_cells.remove(at))
    }

    /// Trả phần giữ của các ô `cells` đã nhận chỗ mà không vẽ. Ô kết quả vẫn bị pin tới hết khung.
    pub(super) fn release_cells(&mut self, cells: Vec<ChildLayer>) {
        for cell in cells {
            self.targets.unhold_depth(cell.size);
            self.acct.pending_instance = self.acct.pending_instance.saturating_sub(cell.used());
        }
    }

    /// Báo ô nhìn thấy ở `ink` cho damage, kể cả trong nhánh dùng lại và nội dung viewport (như [`Gpu::record_image`]). Số mẫu
    /// chưa biết, nên ô được ghi là bị bỏ tới khi [`Gpu::settle_scene3d`] cấp chỗ cho nó.
    fn record_cell(
        &mut self,
        build: &LayerBuild<'_>,
        scene: &Scene3dPrimitive,
        ink: Option<PixelBox>,
    ) -> Option<CellId> {
        let area = self.dependent_area(build, ink)?;
        Some(self.damage.cell(scene, area))
    }

    /// Số mẫu mà mọi ô 3D xin theo cấu hình.
    fn scene3d_samples(&self) -> u32 {
        match self.msaa {
            Msaa::Off => 1,
            Msaa::Auto | Msaa::X4 => MSAA_SAMPLES,
        }
    }

    /// Ô của `scene` với ảnh kết quả cỡ `size`, xin `samples` mẫu.
    fn scene3d_cell(&self, scene: &Scene3dPrimitive, size: (u32, u32), samples: u32) -> SceneCell {
        SceneCell {
            result: TargetDesc::viewport(size, self.targets.output()),
            samples,
            #[cfg(test)]
            clear: clear_rgba(scene.background),
            objects: scene.objects.len(),
        }
    }

    /// Thả thứ mà một phép hỏi chỗ của ô (`SceneCell::hold`, `SceneCell::raise`) bảo phải thả.
    fn make_room(&mut self, room: SampleChoice) {
        match room {
            SampleChoice::Keep | SampleChoice::Single => {}
            SampleChoice::ReleaseIdle => self.release_idle_viewports(),
            SampleChoice::ReleaseIdleAndScene => {
                self.release_idle_viewports();
                self.scene_hold().shed_scene();
            }
        }
    }

    /// Nhận chỗ cho ô ở 1 mẫu (QĐ-6): thả thứ phải thả, cấp ảnh kết quả, giữ chỗ cho depth; `None` là bỏ ô. Depth và số mẫu
    /// thật do [`Gpu::settle_scene3d`] quyết khi cả khung đã dựng.
    fn scene3d_node(
        &mut self,
        build: &LayerBuild<'_>,
        scene: &Scene3dPrimitive,
        size: (u32, u32),
        record: Option<CellId>,
    ) -> Option<ChildLayer> {
        let cell = self.scene3d_cell(scene, size, 1);
        // Trước mọi phép thả: ô không bao giờ vẽ được thì không được lấy chỗ của ai.
        let max_buffer = self.core.device.limits().max_buffer_size;
        #[cfg(test)]
        let max_buffer = self.scene_record_limit.unwrap_or(max_buffer);
        cell.check(max_buffer).ok()?;
        let live = build.used();
        let scene_reads = self.retained.scene_reads();
        self.targets.hold_depth(size);
        let room = cell.hold(
            &self.acct,
            self.targets.book(),
            &self.frame_pins,
            self.held_outside_pool(),
            live,
            scene_reads,
        );
        let Some(room) = room else {
            self.targets.unhold_depth(size);
            // `R` đi trước khi khung mất nội dung, nếu nó góp vào phần thiếu (ADR 0015 QĐ-4). Khung có tấm giữ `R`: phép
            // nhận chỗ ghi phần thiếu để cả khung dựng lại không có `R` (`Retained::take_rebuild`).
            if build.live()
                && let Some(demand) = cell.least_demand()
            {
                let fits = self.admit(Item::Viewport, live, demand);
                debug_assert!(!fits, "ô bị từ chối mà phép nhận chỗ thì nhận");
            }
            self.scene_counts.short += 1;
            return None;
        };
        self.make_room(room);
        let slot = cell
            .acquire_result(&self.core.device, &mut self.targets, &mut self.frame_pins)
            .inspect_err(|_| self.targets.unhold_depth(size))
            .ok()?;
        Some(ChildLayer {
            built: BuiltLayer::default(),
            slot,
            size,
            clear: scene.background,
            // Chưa có depth: ô tạm này bị kế hoạch từ chối (một ô khai hai lần) nếu `settle_scene3d` không thay nó.
            kind: NodeKind::Scene3d(Scene3dSlots {
                depth: slot,
                attachment: None,
            }),
            children: 0,
            scene: Some(CellNode {
                scene: scene.clone(),
                record,
            }),
        })
    }

    /// Chọn số mẫu của mọi ô 3D và cấp depth, attachment của chúng, theo thứ tự danh sách. Gọi sau khi dựng cả khung và sau
    /// khi phần 2D đã xin attachment, trước khi tính damage (nó ghi số mẫu của ô vào bản ghi) và trước `Gpu::choose_path`. `live`: byte instance của
    /// lớp chính.
    pub(super) fn settle_scene3d(
        &mut self,
        mut children: Vec<ChildLayer>,
        live: u64,
    ) -> Vec<ChildLayer> {
        let wanted = self.scene3d_samples();
        for child in &mut children {
            let Some(node) = &child.scene else { continue };
            let mut cell = self.scene3d_cell(&node.scene, child.size, wanted);
            self.targets.unhold_depth(child.size);
            let raised = wanted > 1 && self.raise_scene3d(&cell, live);
            if !raised {
                cell.samples = 1;
                self.scene_counts.short += u32::from(wanted > 1);
                // Từ lúc trả phần giữ tới lúc cấp không ai khác xin chỗ, nên depth 1 mẫu luôn vừa; có thể phải thả ô rảnh.
                let fits = self.cell_room(&cell, live);
                debug_assert!(fits, "depth 1 mẫu mất chỗ đã giữ");
            }
            let created = self.targets.created();
            let slots =
                cell.acquire_slots(&self.core.device, &mut self.targets, &mut self.frame_pins);
            if cell.samples > 1 && self.targets.created() != created {
                self.attachment_retry.created();
            }
            debug_assert!(slots.is_ok(), "mô tả đã qua phép hỏi chỗ: {slots:?}");
            if let Ok(slots) = slots {
                child.kind = NodeKind::Scene3d(slots);
                if let Some(record) = node.record {
                    self.damage.cell_samples(record, cell.samples);
                }
            }
        }
        children
    }

    /// Vẽ được `cell` ở nhiều mẫu như nó xin không; được thì thả thứ phải thả.
    fn raise_scene3d(&mut self, cell: &SceneCell, live: u64) -> bool {
        // Lần thử trước vừa cấp attachment mà GPU báo lỗi: chờ ở 1 mẫu như phần 2D.
        let budget = self.budget_key();
        if self.attachment_retry.blocks(budget) {
            return false;
        }
        self.cell_room(cell, live)
    }

    /// Có chỗ cho depth và attachment của `cell` không; có thì thả thứ phải thả.
    fn cell_room(&mut self, cell: &SceneCell, live: u64) -> bool {
        let room = cell.raise(
            &self.acct,
            self.targets.book(),
            &self.frame_pins,
            self.held_outside_pool(),
            live,
            self.retained.scene_reads(),
        );
        let Some(room) = room else { return false };
        self.make_room(room);
        true
    }

    /// Đếm ô bị bỏ và ô hạ mẫu của khung theo kế hoạch cuối (`skipped`: nút không có trong kế hoạch). Ô trong `culled` không
    /// được vẽ vì `R` đã có nó: không phải ô bị bỏ, và không đếm gì.
    pub(super) fn count_scene3d(
        &mut self,
        children: &[ChildLayer],
        skipped: &[bool],
        culled: &[bool],
    ) {
        let wanted = self.scene3d_samples();
        for ((child, &skip), &culled) in children.iter().zip(skipped).zip(culled) {
            if culled {
                continue;
            }
            let NodeKind::Scene3d(slots) = child.kind else {
                continue;
            };
            if skip {
                self.scene_counts.skipped += 1;
            } else if wanted > 1 && slots.attachment.is_none() {
                self.scene_counts.degraded += 1;
            }
        }
        self.work.effects_degraded += u64::from(self.scene_counts.degraded);
    }

    /// Viewport có nội dung `content` bị bỏ khi dựng: mọi ô 3D trong đó mất theo.
    pub(super) fn count_lost_scene3d(&mut self, content: &DisplayList) {
        self.scene_counts.skipped += cells_in(content);
    }

    /// Viewport `viewport` bị bỏ vì nằm trong lớp: đếm các ô 3D mất theo, trừ khi viewport nằm ngoài `clip` (không nhìn thấy).
    pub(super) fn count_viewport_scene3d(
        &mut self,
        viewport: &ViewportPrimitive,
        scale: f32,
        clip: PixelRect,
    ) {
        let limit = scene_texture_limit(&self.core.device.limits());
        let placed = PixelRect::from_clip(&viewport.rect, scale);
        if viewport_placement(&viewport.rect, scale, limit).is_none()
            || clip.intersect(placed).is_some()
        {
            self.count_lost_scene3d(&viewport.content);
        }
    }

    /// Lớp `layer` bị bỏ vì nằm trong lớp hay viewport khác: đếm các ô 3D mất theo, trừ khi lớp có opacity 0 hay hình của nó nằm
    /// ngoài `clip` (không nhìn thấy).
    pub(super) fn count_layer_scene3d(
        &mut self,
        layer: &LayerPrimitive,
        scale: f32,
        clip: PixelRect,
    ) {
        let shape = layer_shape_box(layer.shape(), scale).pixel_box();
        let seen = shape.and_then(|shape| shape.intersect(clip.pixel_box()));
        if layer.opacity() > 0.0 && seen.is_some() {
            self.count_lost_scene3d(layer.content());
        }
    }

    /// Ghi pass 3D `pass` của `plan` và cộng bộ đếm của khung.
    pub(super) fn encode_scene3d(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        plan: &FramePlan,
        pass: &PassDesc,
        scene: &Scene3dPrimitive,
    ) {
        // Pass nhiều mẫu luôn resolve (K13).
        let samples = pass.resolve_to.map_or(1, |_| MSAA_SAMPLES);
        self.scene3d.ensure(&self.core.device, samples);
        let timed = self.next_timed_pass(pass.group);
        let frame = SceneFrame {
            device: &self.core.device,
            queue: &self.core.queue,
            pool: &self.targets,
            plan,
            meshes: &self.meshes,
            timestamps: self.pass_timestamps(timed),
        };
        let objects: Vec<_> = scene.objects.iter().map(scene_object).collect();
        let view = Scene {
            camera: scene.camera.camera(),
            light: &scene.light.light(),
            objects: &objects,
        };
        let encoded = self.scene3d.encode(encoder, &frame, pass, &view);
        self.scene_counts.drawn += 1;
        self.scene_counts.objects_skipped += encoded.skipped;
        self.work.passes += 1;
        self.work.batches += encoded.drawn;
        self.work.instance_bytes += encoded.record_bytes;
        if encoded.record_bytes > 0 {
            let created = &self.acct.buffers_created;
            created.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if self.times() {
                add_ns(&mut self.work.upload_ns, encoded.upload);
            }
        }
    }

    /// Đã tạo pipeline 3D nào chưa.
    #[cfg(test)]
    pub(crate) fn scene3d_used(&self) -> bool {
        self.scene3d.has_pipeline()
    }

    /// Số target mà pool đã tạo từ đầu.
    #[cfg(test)]
    pub(crate) fn targets_created(&self) -> u64 {
        self.targets.created()
    }
}
