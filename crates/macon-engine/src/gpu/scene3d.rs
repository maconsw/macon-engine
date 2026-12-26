//! Pass 3D (ADR 0020): vẽ một cảnh vào target tạm có depth, để lớp cha ghép ảnh đó như ảnh của viewport.
//!
//! - `SceneCell::acquire_result` và `SceneCell::acquire_slots` cấp target của ô (ảnh kết quả; rồi depth và attachment 4 mẫu
//!   nếu có); `FramePlan::node` khai chúng và thêm pass; `ScenePass::encode` ghi pass đó. Pass luôn xoá depth về 0 và bỏ depth sau
//!   pass (QĐ-3).
//! - Ma trận vật nhân với ma trận camera bằng `f64` ở CPU, tích đổi sang `f32` (QĐ-9).
//! - Dữ liệu từng vật là bản ghi [`RECORD_FLOATS`] số thực trong một buffer đỉnh bước theo instance, mỗi lần vẽ gắn một
//!   đoạn của buffer: không cần bind group, không cần `first_instance`.
//! - Ngân sách (QĐ-6) xét hai bước: `SceneCell::hold` lúc dựng khung chỉ xin chỗ cho 1 mẫu, thiếu thì bỏ ô;
//!   `SceneCell::raise` sau khi dựng xin nốt cho nhiều mẫu, thiếu thì ô vẽ 1 mẫu.
//! - Buffer đó vượt `max_buffer_size` của device thì `SceneCell::check` từ chối cả ô, trước khi thả hay cấp target nào.
//! - Vật có ma trận không dùng được, hay lưới không vẽ được, bị bỏ và đếm; phần còn lại vẫn vẽ (QĐ-7).
//!
//! Nối vào khung ở `gpu/draw/scene3d.rs`.

use std::time::Duration;

use glam::{DMat3, DMat4, Mat4};

use crate::graphics::scene3d::{Camera, Light, MeshHandle, VERTEX_BYTES, usable_model};
use crate::resource::{Accounting, BYTES_PER_QUAD, Demand};
use crate::time::Instant;

use super::meshes::MeshStore;
use super::pipeline::{PerSamples, multisample, pipeline_layout};
#[cfg(test)]
use super::plan::{DeclareError, LayerIndex, NodeKind, TreeNode};
use super::plan::{FramePlan, Load, PassDesc, Scene3dSlots, Store, TargetRef};
use super::samples::{SampleChoice, room_for};
use super::targets::TargetPool;
#[cfg(test)]
use super::targets::book::MSAA_SAMPLES;
use super::targets::book::{FramePins, PoolBook, PoolSlot, Quota, TargetDesc, TargetKind};

#[cfg(test)]
mod tests;

/// Một vật của cảnh: lưới, ma trận đặt vào cảnh, màu tuyến tính đặc.
#[derive(Clone, Copy)]
pub(super) struct SceneObject {
    pub(super) mesh: MeshHandle,
    pub(super) model: Mat4,
    pub(super) color: [f64; 3],
}

/// Một cảnh.
pub(super) struct Scene<'a> {
    pub(super) camera: &'a Camera,
    pub(super) light: &'a Light,
    /// Vẽ theo thứ tự này; chỉ quan trọng khi hai mặt trùng nhau tuyệt đối (vật đứng trước thắng).
    pub(super) objects: &'a [SceneObject],
}

/// Ô 3D trong kế hoạch khung.
pub(super) struct SceneCell {
    /// Ảnh kết quả, 1 mẫu.
    pub(super) result: TargetDesc,
    /// 1 hoặc `MSAA_SAMPLES`.
    pub(super) samples: u32,
    /// Màu nền, tuyến tính, đã nhân alpha.
    #[cfg(test)]
    pub(super) clear: [f64; 4],
    /// Số vật của cảnh, kể cả vật sẽ bị bỏ: `ScenePass::encode` phải nhận đúng cảnh này.
    pub(super) objects: usize,
}

/// Những thứ của khung mà pass đọc.
pub(super) struct SceneFrame<'a> {
    pub(super) device: &'a wgpu::Device,
    pub(super) queue: &'a wgpu::Queue,
    pub(super) pool: &'a TargetPool,
    pub(super) plan: &'a FramePlan,
    pub(super) meshes: &'a MeshStore,
    pub(super) timestamps: Option<wgpu::RenderPassTimestampWrites<'a>>,
}

/// Kết quả ghi một pass 3D.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Encoded {
    /// Vật đã vẽ, mỗi vật một lệnh vẽ.
    pub(super) drawn: u64,
    /// Vật bị bỏ (QĐ-7).
    pub(super) skipped: u64,
    /// Byte buffer bản ghi; 0 là không tạo buffer.
    pub(super) record_bytes: u64,
    /// Thời gian tạo và ghi buffer đó.
    pub(super) upload: Duration,
}

impl SceneCell {
    /// Target của ô khi vẽ `samples` mẫu: ảnh kết quả, depth, attachment nhiều mẫu nếu có.
    fn targets(&self, samples: u32) -> (TargetDesc, TargetDesc, Option<TargetDesc>) {
        let size = self.result.size;
        let attachment = (samples > 1).then(|| TargetDesc::msaa(size, self.result.format));
        (self.result, TargetDesc::depth(size, samples), attachment)
    }

    /// Chỗ cho ô ở 1 mẫu, hỏi lúc DỰNG khung: thứ phải thả trước [`SceneCell::acquire_result`] (không bao giờ là
    /// `SampleChoice::Single`), hoặc `None` là bỏ ô. Thử giữ mọi thứ, thả ô rảnh, rồi thả cả `R`, như phép chọn số mẫu của
    /// khung 2D. Chỉ đọc.
    ///
    /// Người gọi giữ chỗ cho depth 1 mẫu trong `book` trước (`PoolBook::hold_depth`), và trả lại nếu ô bị bỏ. Nhu cầu ở đây là
    /// ảnh kết quả, buffer bản ghi và một instance để lớp cha ghép ảnh. `outside`, `live`: như [`super::samples::choose_samples`]; `live` phải gồm bản ghi của các ô 3D đã
    /// nhận trước trong khung. `scene_reads`: khung đọc `R`, nên không nấc nào thả `R`.
    pub(super) fn hold<Q: Quota>(
        &self,
        acct: &Accounting,
        book: &PoolBook<Q>,
        pins: &FramePins,
        outside: u64,
        live: u64,
        scene_reads: bool,
    ) -> Option<SampleChoice> {
        let live = live.checked_add(self.instance_bytes()?)?;
        room_for(acct, book, pins, outside, live, &[self.result], scene_reads)
    }

    /// Chỗ cho depth và attachment ở `samples` mẫu, hỏi SAU khi dựng, khi phần giữ cho depth 1 mẫu đã trả lại: thứ phải thả
    /// trước [`SceneCell::acquire_slots`], hoặc `None` là vẽ 1 mẫu. Tham số như [`SceneCell::hold`], nhưng `live` đã gồm
    /// instance của chính ô này.
    pub(super) fn raise<Q: Quota>(
        &self,
        acct: &Accounting,
        book: &PoolBook<Q>,
        pins: &FramePins,
        outside: u64,
        live: u64,
        scene_reads: bool,
    ) -> Option<SampleChoice> {
        let (_, depth, attachment) = self.targets(self.samples);
        let targets: Vec<_> = [depth].into_iter().chain(attachment).collect();
        room_for(acct, book, pins, outside, live, &targets, scene_reads)
    }

    /// Byte buffer bản ghi của cảnh; `None`: tràn `u64`.
    fn record_bytes(&self) -> Option<u64> {
        (self.objects as u64).checked_mul(RECORD_BYTES)
    }

    /// Byte instance mà ô thêm vào khung: buffer bản ghi và instance ghép ảnh.
    fn instance_bytes(&self) -> Option<u64> {
        self.record_bytes()?.checked_add(BYTES_PER_QUAD as u64)
    }

    /// Nhu cầu nhỏ nhất của ô (1 mẫu), khi phải tạo mọi target.
    pub(super) fn least_demand(&self) -> Option<Demand> {
        let (result, depth, _) = self.targets(1);
        Some(Demand {
            gpu: result
                .checked_bytes()?
                .checked_add(depth.checked_bytes()?)?,
            instance: self.instance_bytes()?,
        })
    }

    /// Buffer bản ghi có vừa một buffer `max_buffer` byte không (S6 của WP-3D mục 9).
    pub(super) fn check(&self, max_buffer: u64) -> Result<(), SceneTargetError> {
        match self.record_bytes() {
            Some(bytes) if bytes <= max_buffer => Ok(()),
            _ => Err(SceneTargetError::TooManyObjects),
        }
    }

    /// Cấp và pin ảnh kết quả của ô.
    pub(super) fn acquire_result(
        &self,
        device: &wgpu::Device,
        pool: &mut TargetPool,
        pins: &mut FramePins,
    ) -> Result<PoolSlot, SceneTargetError> {
        pool.acquire(device, self.result, TargetKind::Viewport, pins)
            .map_err(|_| SceneTargetError::TooLarge)
    }

    /// Cấp và pin depth, và attachment nếu ô vẽ nhiều mẫu, theo `samples`.
    pub(super) fn acquire_slots(
        &self,
        device: &wgpu::Device,
        pool: &mut TargetPool,
        pins: &mut FramePins,
    ) -> Result<Scene3dSlots, SceneTargetError> {
        let mut acquire = |desc, kind| {
            pool.acquire(device, desc, kind, pins)
                .map_err(|_| SceneTargetError::TooLarge)
        };
        let (_, depth, attachment) = self.targets(self.samples);
        let depth = acquire(depth, TargetKind::Depth)?;
        let attachment = attachment
            .map(|desc| acquire(desc, TargetKind::MsaaAttachment))
            .transpose()?;
        Ok(Scene3dSlots { depth, attachment })
    }

    /// Kiểm, cấp target rồi thêm pass của ô vào `plan` (đường của test không qua `Gpu`); trả ảnh kết quả. Lỗi thì `plan` có
    /// thể đã thêm khai báo thừa (K10): người gọi phải bỏ kế hoạch đó.
    #[cfg(test)]
    pub(super) fn plan(
        &self,
        plan: &mut FramePlan,
        device: &wgpu::Device,
        pool: &mut TargetPool,
        pins: &mut FramePins,
    ) -> Result<TargetRef, SceneTargetError> {
        self.check(device.limits().max_buffer_size)?;
        let slot = self.acquire_result(device, pool, pins)?;
        let slots = self.acquire_slots(device, pool, pins)?;
        let node = TreeNode {
            kind: NodeKind::Scene3d(slots),
            desc: self.result,
            slot,
            clear: self.clear,
            children: 0,
        };
        plan.node(&node, LayerIndex(0), Vec::new())
            .map_err(SceneTargetError::Declare)
    }
}

/// Vì sao ô 3D không vào được kế hoạch khung.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SceneTargetError {
    /// Cỡ target không biểu diễn được.
    TooLarge,
    /// Buffer bản ghi của các vật vượt `max_buffer_size` của device.
    TooManyObjects,
    /// Kế hoạch không nhận target.
    #[cfg(test)]
    Declare(DeclareError),
}

/// Số thực của bản ghi một vật: ma trận clip (16), ba cột pháp tuyến (12), màu và đèn (4), hướng đèn và nền (4).
const RECORD_FLOATS: usize = 36;
pub(super) const RECORD_BYTES: u64 = 4 * RECORD_FLOATS as u64;

/// Bản ghi của `object`; `None` khi ma trận không dùng được hoặc tích với ma trận camera tràn `f32`.
fn record(view_proj: &DMat4, object: &SceneObject, light: &Light) -> Option<[f32; RECORD_FLOATS]> {
    if !usable_model(&object.model) {
        return None;
    }
    let model = object.model.as_dmat4();
    let clip = (*view_proj * model).as_mat4();
    if !clip.is_finite() {
        return None;
    }
    // Ma trận phụ hợp, không phải nghịch đảo chuyển vị: đúng cả khi ma trận soi gương hay suy biến (QĐ-2). Shader chuẩn
    // hoá kết quả, nên chia cho phần tử lớn nhất chỉ để giữ nó trong tầm `f32`.
    let linear = DMat3::from_mat4(model);
    let normals = DMat3::from_cols(
        linear.y_axis.cross(linear.z_axis),
        linear.z_axis.cross(linear.x_axis),
        linear.x_axis.cross(linear.y_axis),
    );
    let columns = [normals.x_axis, normals.y_axis, normals.z_axis];
    let largest = columns.map(|c| c.abs().max_element()).into_iter();
    let largest = largest.fold(0.0, f64::max);
    let scale = if largest > 0.0 { 1.0 / largest } else { 0.0 };
    let to_light = light.to_light.as_dvec3().normalize_or_zero();

    let mut out = [0.0; RECORD_FLOATS];
    out[..16].copy_from_slice(&clip.to_cols_array());
    let (rows, _) = out[16..28].as_chunks_mut::<4>();
    for (to, column) in rows.iter_mut().zip(columns) {
        to[..3].copy_from_slice(&(column * scale).as_vec3().to_array());
    }
    out[28..31].copy_from_slice(&object.color.map(|c| c as f32));
    out[31] = light.diffuse as f32;
    out[32..35].copy_from_slice(&to_light.as_vec3().to_array());
    out[35] = light.ambient as f32;
    Some(out)
}

/// Pipeline của pass 3D, tạo ở lần vẽ đầu tiên cho từng số mẫu.
pub(super) struct ScenePass {
    format: wgpu::TextureFormat,
    pipelines: PerSamples<wgpu::RenderPipeline>,
}

impl ScenePass {
    /// Pass vẽ vào target định dạng `format`. Không tạo gì trên GPU.
    pub(super) fn new(format: wgpu::TextureFormat) -> Self {
        Self {
            format,
            pipelines: PerSamples::default(),
        }
    }

    /// Đã tạo biến thể nào của pipeline chưa.
    #[cfg(test)]
    pub(super) fn has_pipeline(&self) -> bool {
        [1, MSAA_SAMPLES]
            .into_iter()
            .any(|samples| self.pipelines.get(samples).is_some())
    }

    /// Tạo pipeline `samples` mẫu nếu chưa có; gọi trước [`ScenePass::encode`].
    pub(super) fn ensure(&mut self, device: &wgpu::Device, samples: u32) {
        let format = self.format;
        self.pipelines
            .ensure(samples, |samples| create_pipeline(device, format, samples));
    }

    /// Lượt vẽ vừa gặp lỗi GPU: pipeline tạo trong lượt có thể hỏng, lần vẽ sau tạo lại.
    pub(super) fn distrust(&mut self) {
        self.pipelines = PerSamples::default();
    }

    /// Ghi `pass` (pass 3D của `frame.plan`) vào `encoder`.
    pub(super) fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        frame: &SceneFrame<'_>,
        pass: &PassDesc,
        scene: &Scene<'_>,
    ) -> Encoded {
        let total = scene.objects.len() as u64;
        let nothing = Encoded {
            drawn: 0,
            skipped: total,
            record_bytes: 0,
            upload: Duration::ZERO,
        };
        let target_of = |r: TargetRef| match r {
            TargetRef::Transient(id) => frame.plan.transients().get(usize::from(id.0)),
            TargetRef::Surface | TargetRef::Persistent(_) => None,
        };
        let view_of = |r: TargetRef| Some(frame.pool.view(target_of(r)?.slot));
        let (Some(target), Some(color), Some(depth), Load::Clear([r, g, b, a])) = (
            target_of(pass.target).map(|decl| decl.desc),
            view_of(pass.target),
            pass.depth.and_then(view_of),
            pass.load,
        ) else {
            debug_assert!(false, "pass 3D không do FramePlan::node lập");
            return nothing;
        };

        let mut records = Vec::new();
        let mut meshes = Vec::new();
        if let Some(view_proj) = scene.camera.view_proj(target.size) {
            for object in scene.objects {
                let mesh = frame.meshes.drawable(object.mesh);
                if let Some((mesh, record)) = mesh.zip(record(&view_proj, object, scene.light)) {
                    meshes.push(mesh);
                    records.extend(record.iter().flat_map(|v| v.to_le_bytes()));
                }
            }
        }

        let mut render = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene3d"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color,
                depth_slice: None,
                resolve_target: pass.resolve_to.and_then(view_of),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a }),
                    store: match pass.store {
                        Store::Store => wgpu::StoreOp::Store,
                        Store::Discard => wgpu::StoreOp::Discard,
                    },
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: frame.timestamps.clone(),
            ..Default::default()
        });
        if meshes.is_empty() {
            return nothing;
        }
        let Some(pipeline) = self.pipelines.get(target.samples) else {
            debug_assert!(false, "chưa gọi ScenePass::ensure({})", target.samples);
            return nothing;
        };
        let started = Instant::now();
        let instances = frame.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene3d objects"),
            size: records.len() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        frame.queue.write_buffer(&instances, 0, &records);
        let upload = started.elapsed();
        let drawn = meshes.len() as u64;
        render.set_pipeline(pipeline);
        for (i, mesh) in (0u64..).zip(meshes) {
            let at = i * RECORD_BYTES;
            render.set_vertex_buffer(0, mesh.vertices().slice(..));
            render.set_vertex_buffer(1, instances.slice(at..at + RECORD_BYTES));
            render.set_index_buffer(mesh.indices().slice(..), wgpu::IndexFormat::Uint32);
            render.draw_indexed(0..mesh.index_count(), 0, 0..1);
        }
        Encoded {
            drawn,
            skipped: total - drawn,
            record_bytes: records.len() as u64,
            upload,
        }
    }
}

/// Pipeline vẽ cả hai mặt (QĐ-2), depth đảo `Depth32Float` so `Greater` (QĐ-3), không blend.
fn create_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    samples: u32,
) -> wgpu::RenderPipeline {
    // Lỗi tiêm: 3 mẫu không hợp lệ.
    #[cfg(test)]
    let samples = if super::frame_fault::hit(super::frame_fault::Stage::Scene3dPipeline, device) {
        3
    } else {
        samples
    };
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("scene3d"),
        source: wgpu::ShaderSource::Wgsl(include_str!("scene3d.wgsl").into()),
    });
    let layout = pipeline_layout(device, "scene3d", &[], None);
    let vertex = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
    let instance = wgpu::vertex_attr_array![
        2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4,
        6 => Float32x4, 7 => Float32x4, 8 => Float32x4,
        9 => Float32x4, 10 => Float32x4,
    ];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("scene3d"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_scene3d"),
            compilation_options: Default::default(),
            buffers: &[
                Some(wgpu::VertexBufferLayout {
                    array_stride: VERTEX_BYTES,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &vertex,
                }),
                Some(wgpu::VertexBufferLayout {
                    array_stride: RECORD_BYTES,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &instance,
                }),
            ],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_scene3d"),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Greater),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: multisample(samples),
        multiview_mask: None,
        cache: None,
    })
}
