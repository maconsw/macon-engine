//! Pass 3D (ADR 0020): vẽ một cảnh vào target tạm có depth, để lớp cha ghép ảnh đó như ảnh của viewport.
//!
//! - `SceneCell::plan` khai target của ô (ảnh kết quả, attachment 4 mẫu nếu có, depth) và thêm pass vào kế hoạch khung;
//!   `ScenePass::encode` ghi pass đó. Pass luôn xoá depth về 0 và bỏ depth sau pass (QĐ-3).
//! - Ma trận vật nhân với ma trận camera bằng `f64` ở CPU, tích đổi sang `f32` (QĐ-9).
//! - Dữ liệu từng vật là bản ghi [`RECORD_FLOATS`] số thực trong một buffer đỉnh bước theo instance, mỗi lần vẽ gắn một
//!   đoạn của buffer: không cần bind group, không cần `first_instance`.
//! - `SceneCell::fit` chọn số mẫu theo ngân sách trước `SceneCell::plan`: thiếu chỗ thì về 1 mẫu, vẫn thiếu thì bỏ ô (QĐ-6).
//! - Buffer đó vượt `max_buffer_size` của device thì `SceneCell::plan` từ chối cả ô, trước khi cấp hay khai target nào.
//! - Vật có ma trận không dùng được, hay lưới không vẽ được, bị bỏ và đếm; phần còn lại vẫn vẽ (QĐ-7).
//!
//! Chỉ biên dịch trong test tới khi mở API (bước 8). Chưa nối vào `Gpu::encode_plan`: nối cùng với `Primitive::Scene3d`.

use glam::{DMat3, DMat4, Mat4};

use crate::graphics::scene3d::{Camera, Light, VERTEX_BYTES, usable_model};
use crate::resource::{Accounting, BYTES_PER_QUAD};

use super::clip::PixelRect;
use super::meshes::{MeshHandle, MeshStore};
use super::pipeline::{PerSamples, multisample, pipeline_layout};
use super::plan::{
    DeclareError, FramePlan, LayerIndex, Load, PassDesc, PassGroup, PassWork, Store, TargetRef,
};
use super::samples::{SampleChoice, room_for};
use super::targets::TargetPool;
use super::targets::book::{FramePins, PoolBook, Quota, TargetDesc, TargetKind};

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
    pub(super) clear: [f64; 4],
    pub(super) layer: LayerIndex,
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
}

/// Chỗ mà [`SceneCell::fit`] tìm được cho một ô.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CellFit {
    /// Số mẫu để vẽ ô; ít hơn số ô xin nghĩa là đã hạ (đếm `effects_degraded`).
    pub(super) samples: u32,
    /// Thứ phải thả TRƯỚC [`SceneCell::plan`]; không bao giờ là `SampleChoice::Single`.
    pub(super) room: SampleChoice,
}

impl SceneCell {
    /// Target của ô khi vẽ `samples` mẫu: ảnh kết quả, depth, attachment nhiều mẫu nếu có.
    fn targets(&self, samples: u32) -> (TargetDesc, TargetDesc, Option<TargetDesc>) {
        let size = self.result.size;
        let attachment = (samples > 1).then(|| TargetDesc::msaa(size, self.result.format));
        (self.result, TargetDesc::depth(size, samples), attachment)
    }

    /// Chọn số mẫu cho ô theo ngân sách (QĐ-6): số mẫu ô xin, không vừa thì 1 mẫu, vẫn không vừa thì `None` (bỏ ô). Ở mỗi
    /// số mẫu, thử giữ mọi thứ, thả ô rảnh, rồi thả cả `R`, như phép chọn số mẫu của khung 2D. Chỉ đọc.
    ///
    /// Nhu cầu gồm target của ô, buffer bản ghi và một instance để lớp cha ghép ảnh. `outside`, `live`: như
    /// [`super::samples::choose_samples`]; `live` phải gồm bản ghi của các ô 3D đã nhận trước trong khung. Người gọi thả theo
    /// [`CellFit::room`], đặt `samples`, rồi gọi [`SceneCell::plan`] trước khi xét ô kế tiếp.
    pub(super) fn fit<Q: Quota>(
        &self,
        acct: &Accounting,
        book: &PoolBook<Q>,
        pins: &FramePins,
        outside: u64,
        live: u64,
    ) -> Option<CellFit> {
        let live = live
            .checked_add(self.record_bytes()?)?
            .checked_add(BYTES_PER_QUAD as u64)?;
        [self.samples, 1].into_iter().find_map(|samples| {
            let (result, depth, attachment) = self.targets(samples);
            let targets: Vec<_> = [result, depth].into_iter().chain(attachment).collect();
            let room = room_for(acct, book, pins, outside, live, &targets)?;
            Some(CellFit { samples, room })
        })
    }

    /// Byte buffer bản ghi của cảnh; `None`: tràn `u64`.
    fn record_bytes(&self) -> Option<u64> {
        (self.objects as u64).checked_mul(RECORD_BYTES)
    }

    /// Cấp target cho ô, khai chúng và thêm pass vào `plan`; trả ảnh kết quả để lớp cha đưa vào `reads`. Lỗi thì `plan` có
    /// thể đã thêm khai báo thừa (K10): người gọi phải bỏ kế hoạch đó.
    pub(super) fn plan(
        &self,
        plan: &mut FramePlan,
        device: &wgpu::Device,
        pool: &mut TargetPool,
        pins: &mut FramePins,
    ) -> Result<TargetRef, SceneTargetError> {
        let records = self.record_bytes();
        if records.is_none_or(|bytes| bytes > device.limits().max_buffer_size) {
            return Err(SceneTargetError::TooManyObjects);
        }
        let mut target = |desc, kind| -> Result<TargetRef, SceneTargetError> {
            let slot = pool
                .acquire(device, desc, kind, pins)
                .map_err(|_| SceneTargetError::TooLarge)?;
            let id = plan
                .declare(desc, kind, slot)
                .map_err(SceneTargetError::Declare)?;
            Ok(TargetRef::Transient(id))
        };
        let (result, depth, attachment) = self.targets(self.samples);
        let result = target(result, TargetKind::Viewport)?;
        let depth = target(depth, TargetKind::Depth)?;
        let attachment = attachment
            .map(|desc| target(desc, TargetKind::MsaaAttachment))
            .transpose()?;
        plan.push(PassDesc {
            target: attachment.unwrap_or(result),
            load: Load::Clear(self.clear),
            store: if attachment.is_some() {
                Store::Discard
            } else {
                Store::Store
            },
            resolve_to: attachment.map(|_| result),
            depth: Some(depth),
            region: PixelRect::full(self.result.size),
            reads: Vec::new(),
            work: PassWork::Draw(self.layer),
            group: PassGroup::Viewport,
        });
        Ok(result)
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
    Declare(DeclareError),
}

/// Số thực của bản ghi một vật: ma trận clip (16), ba cột pháp tuyến (12), màu và đèn (4), hướng đèn và nền (4).
const RECORD_FLOATS: usize = 36;
const RECORD_BYTES: u64 = 4 * RECORD_FLOATS as u64;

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

    /// Ghi `pass` (do [`SceneCell::plan`] thêm vào `frame.plan`) vào `encoder`. Trả số vật bị bỏ.
    pub(super) fn encode(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        frame: &SceneFrame<'_>,
        pass: &PassDesc,
        scene: &Scene<'_>,
    ) -> u64 {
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
            debug_assert!(false, "pass không do SceneCell::plan lập");
            return 0;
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
        let skipped = (scene.objects.len() - meshes.len()) as u64;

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
            ..Default::default()
        });
        if meshes.is_empty() {
            return skipped;
        }
        let instances = frame.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene3d objects"),
            size: records.len() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        frame.queue.write_buffer(&instances, 0, &records);
        let format = self.format;
        let Some(pipeline) = self.pipelines.ensure(target.samples, |samples| {
            create_pipeline(frame.device, format, samples)
        }) else {
            return scene.objects.len() as u64;
        };
        render.set_pipeline(pipeline);
        for (i, mesh) in (0u64..).zip(meshes) {
            let at = i * RECORD_BYTES;
            render.set_vertex_buffer(0, mesh.vertices().slice(..));
            render.set_vertex_buffer(1, instances.slice(at..at + RECORD_BYTES));
            render.set_index_buffer(mesh.indices().slice(..), wgpu::IndexFormat::Uint32);
            render.draw_indexed(0..mesh.index_count(), 0, 0..1);
        }
        skipped
    }
}

/// Pipeline vẽ cả hai mặt (QĐ-2), depth đảo `Depth32Float` so `Greater` (QĐ-3), không blend.
fn create_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    samples: u32,
) -> wgpu::RenderPipeline {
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
