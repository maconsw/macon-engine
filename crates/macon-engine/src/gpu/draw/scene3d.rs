//! Ô 3D (`Primitive::Scene3d`, ADR 0020) trong khung 2D: chọn chỗ và cấp target lúc dựng, ghép ảnh kết quả vào lớp cha như
//! ảnh của viewport, và ghi pass lúc encode. Chỉ biên dịch trong test tới khi mở API (WP-3D bước 8).
//!
//! - Ô là một nút lá của cây target (`NodeKind::Scene3d`), con của lớp chính hoặc của một viewport. Trong lớp thì bị bỏ và
//!   đếm `nested_skipped` như viewport (WP-LAYER b4 vẽ một tầng).
//! - Chỗ được xin lúc DỰNG, tức trước khi khung chọn đường và pin `R` (`Gpu::choose_path`). Khung đọc `R` thì `R` không
//!   bao giờ bị thả vì ô 3D.
//! - Số mẫu của từng ô độc lập với phần 2D và với ô khác. Đây là đề xuất sửa 20 của ADR 0015 (PR #416), CHƯA được duyệt.
//! - Mỗi khung chọn lại số mẫu của từng ô, nên ô thiếu chỗ được thử lại ngay. Kết quả đổi so với khung trước thì damage là
//!   đúng ô đó (`damage/cells.rs`); khung không thành khung thiếu (`Gpu::drop_mark`).

use std::sync::Arc;

use crate::damage::{PixelBox, quad_box};
use crate::graphics::msaa::Msaa;
use crate::graphics::scene3d::Scene3dPrimitive;
use crate::profile::add_ns;
use crate::resource::BYTES_PER_QUAD;

use super::super::admit::{Item, SceneHolder};
use super::super::batch::BatchKind;
use super::super::clip::{ClipState, PixelRect};
use super::super::context::Gpu;
use super::super::instance::write_floats;
use super::super::plan::{FramePlan, NodeKind, PassDesc};
use super::super::samples::SampleChoice;
use super::super::scene3d::{RECORD_BYTES, Scene, SceneCell, SceneFrame};
use super::super::target::{scene_texture_limit, viewport_placement};
use super::super::targets::book::{MSAA_SAMPLES, TargetDesc};
use super::{BLIT_TINT, ChildLayer, LayerBuild, clear_rgba};

/// Bộ đếm ô 3D của một lần vẽ; lần vẽ lại (atlas đầy) đếm từ đầu.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct SceneCounters {
    /// Ô có pass trong khung.
    pub(crate) drawn: u32,
    /// Ô vẽ ít mẫu hơn số xin; cộng vào `effects_degraded` của khung.
    pub(crate) degraded: u32,
    /// Ô bị bỏ, vì bất kỳ lý do nào (`Diagnostics::scenes_skipped` khi mở API).
    pub(crate) skipped: u32,
    /// Ô bị bỏ hay hạ mẫu vì thiếu chỗ: khung sau có thể vẽ khác dù danh sách không đổi.
    pub(crate) short: u32,
    /// Vật bị bỏ trong các ô đã vẽ (`Diagnostics::mesh_draws_skipped` khi mở API).
    pub(crate) objects_skipped: u64,
}

/// Số mẫu mà nút ô 3D `child` vẽ.
fn drawn_samples(child: &ChildLayer) -> u32 {
    match child.kind {
        NodeKind::Scene3d(slots) => slots.attachment.map_or(1, |_| MSAA_SAMPLES),
        NodeKind::Viewport | NodeKind::Layer => 0,
    }
}

/// Byte buffer bản ghi của cảnh.
pub(super) fn record_bytes(scene: &Scene3dPrimitive) -> u64 {
    scene.objects.len() as u64 * RECORD_BYTES
}

impl Gpu {
    /// Một ô 3D gặp trong `build` với clip `clip`; ghi đúng một lá damage: cả ô (khối nguyên, QĐ-8), hoặc rỗng khi ô không
    /// nhìn thấy được. Ô bị bỏ vẫn ghi biên: nó có thể hiện ra ở khung sau trong một nhánh dùng lại, tức không được ghi lại.
    pub(super) fn add_scene3d(
        &mut self,
        build: &mut LayerBuild<'_>,
        scene: &Arc<Scene3dPrimitive>,
        clip: ClipState,
    ) {
        debug_assert!(!build.in_layer, "ô 3D trong lớp đã bị bỏ ở add_list");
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
        let child = self.scene3d_node(build, scene, size);
        let samples = child.as_ref().map_or(0, drawn_samples);
        self.record_cell(
            build,
            scene,
            quad_box(quad, clip.scissor.pixel_box()),
            samples,
        );
        let Some(child) = child else {
            self.scene_counts.skipped += 1;
            return;
        };
        // Bản ghi vật sống tới khi khung submit; `draw_frame` trừ lại.
        self.acct.pending_instance += child.used();
        build.children.push(child);
        let mut instance = [0.0; BYTES_PER_QUAD / size_of::<f32>()];
        instance[..4].copy_from_slice(&quad);
        instance[4..8].copy_from_slice(&[0.0, 0.0, 1.0, 1.0]);
        instance[8..12].copy_from_slice(&BLIT_TINT);
        instance[12] = build.physical.0 as f32;
        instance[13] = build.physical.1 as f32;
        write_floats(&instance, &mut build.blit_bytes);
        let scissor = build.local(clip);
        build.plan.push(BatchKind::Viewport, 1, scissor);
    }

    /// Báo ô nhìn thấy ở `ink` cho damage, kể cả trong nhánh dùng lại và nội dung viewport (như [`Gpu::record_image`]).
    fn record_cell(
        &mut self,
        build: &LayerBuild<'_>,
        scene: &Arc<Scene3dPrimitive>,
        ink: Option<PixelBox>,
        samples: u32,
    ) {
        if let Some(area) = self.dependent_area(build, ink) {
            self.damage.cell(scene, area, samples);
        }
    }

    /// Chọn số mẫu theo ngân sách (QĐ-6), thả thứ phải thả rồi cấp target của ô; `None` là bỏ ô.
    fn scene3d_node(
        &mut self,
        build: &LayerBuild<'_>,
        scene: &Arc<Scene3dPrimitive>,
        size: (u32, u32),
    ) -> Option<ChildLayer> {
        let wanted = match self.msaa {
            Msaa::Off => 1,
            Msaa::Auto | Msaa::X4 => MSAA_SAMPLES,
        };
        let mut cell = SceneCell {
            result: TargetDesc::viewport(size, self.targets.output()),
            samples: wanted,
            clear: clear_rgba(scene.background),
            objects: scene.objects.len(),
        };
        // Trước mọi phép thả: ô không bao giờ vẽ được thì không được lấy chỗ của ai.
        let max_buffer = self.core.device.limits().max_buffer_size;
        cell.check(self.scene_record_limit.unwrap_or(max_buffer))
            .ok()?;
        // Lần thử trước vừa cấp attachment mà GPU báo lỗi: chờ ở 1 mẫu như phần 2D.
        if wanted > 1 {
            let budget = self.budget_key();
            if self.attachment_retry.blocks(budget) {
                cell.samples = 1;
            }
        }
        let live = build.used();
        let scene_reads = self.retained.scene_reads();
        let fit = cell.fit(
            &self.acct,
            self.targets.book(),
            &self.frame_pins,
            self.held_outside_pool(),
            live,
            scene_reads,
        );
        let Some(fit) = fit else {
            // `R` đi trước khi khung mất nội dung, nếu nó góp vào phần thiếu (ADR 0015 QĐ-4).
            if build.live()
                && !scene_reads
                && let Some(demand) = cell.least_demand()
            {
                let fits = self.admit(Item::Viewport, live, demand);
                debug_assert!(!fits, "fit từ chối mà phép nhận chỗ thì nhận");
            }
            self.scene_counts.short += 1;
            return None;
        };
        match fit.room {
            SampleChoice::Keep | SampleChoice::Single => {}
            SampleChoice::ReleaseIdle => self.release_idle_viewports(),
            SampleChoice::ReleaseIdleAndScene => {
                self.release_idle_viewports();
                self.scene_hold().shed_scene();
            }
        }
        cell.samples = fit.samples;
        let created = self.targets.created();
        let node = cell
            .acquire(&self.core.device, &mut self.targets, &mut self.frame_pins)
            .ok()?;
        if cell.samples > 1 && self.targets.created() != created {
            self.attachment_retry.created();
        }
        if cell.samples < wanted {
            self.scene_counts.degraded += 1;
            self.scene_counts.short += 1;
        }
        let empty = LayerBuild::new(None, build.scale, size, false, false, false);
        Some(ChildLayer {
            built: empty.finish().0,
            slot: node.slot,
            size,
            clear: scene.background,
            kind: node.kind,
            children: 0,
            scene: Some(Arc::clone(scene)),
        })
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
        let view = Scene {
            camera: &scene.camera,
            light: &scene.light,
            objects: &scene.objects,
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
    pub(crate) fn scene3d_used(&self) -> bool {
        self.scene3d.has_pipeline()
    }

    /// Số target mà pool đã tạo từ đầu.
    pub(crate) fn targets_created(&self) -> u64 {
        self.targets.created()
    }
}
