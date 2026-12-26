//! Vẽ pass hiệu ứng của kế hoạch khung (WP-BLUR 3.7): tham số mỗi pass, bố trí ô uniform U-B, pipeline tạo lười, và encode
//! một `PassWork::Effect`. Danh sách pass: `gpu/effect_passes.rs`; shader: `gpu/effect.wgsl`.
//!
//! Chỉ đọc kế hoạch, không biết lớp: `Gpu::encode_plan` gọi cho mọi pass hiệu ứng. Chưa bộ dựng nào lập pass đó cho khung
//! thật (chờ bộ vẽ lớp, WP-LAYER b4). Mặt nạ hình của bước đầu (3.5) cũng chưa có (WP-LAYER b5).

use std::num::NonZeroU64;
use std::sync::atomic::Ordering;

use super::batch::filled_buffer;
use super::blur_plan::{MAX_KERNEL_RADIUS, kernel_weights};
use super::context::Gpu;
use super::draw::{clear_rgba, load_op, store_op};
use super::effect_plan::{EFFECT_PARAMS_SIZE, StepPx, uniform_stride};
use super::pipeline::multisample;
use super::plan::{
    EffectPass, EffectPassKind, FramePlan, PassDesc, PassGroup, PassWork, TargetRef,
};
use super::targets::TargetPool;

#[cfg(test)]
mod backdrop_tests;
#[cfg(test)]
mod tests;

/// Nguồn của các pass hiệu ứng: hàm bộ lọc dùng chung (`filter.wgsl`) rồi `effect.wgsl`.
pub(super) const WGSL: &str = concat!(include_str!("filter.wgsl"), include_str!("effect.wgsl"));

/// Cỡ một ô tham số (byte).
const PARAMS_BYTES: usize = EFFECT_PARAMS_SIZE as usize;
/// Offset các trường của `EffectParams` (3.7, A.7 (1)); `weights` ở 0.
const COLOR_AT: usize = 528;
const OFFSET_AT: usize = 584;
const DIR_AT: usize = 592;
const K_AT: usize = 600;
const D_AT: usize = 604;

/// Tham số của một pass: một `EffectParams` theo bố trí WGSL; phần đệm và trường không dùng là 0. `weights`: nhân một phía
/// của bước, chỉ `H` và `V` dùng.
fn params(pass: &EffectPass, weights: &[f32]) -> [u8; PARAMS_BYTES] {
    let mut out = [0; PARAMS_BYTES];
    let mut put = |at: usize, word: [u8; 4]| out[at..at + 4].copy_from_slice(&word);
    put(D_AT, pass.divisor.to_le_bytes());
    match (pass.kind, pass.effect) {
        (EffectPassKind::H | EffectPassKind::V, _) => {
            debug_assert!(
                (1..=MAX_KERNEL_RADIUS as usize + 1).contains(&weights.len()),
                "nhân ngoài chỗ chứa"
            );
            for (at, w) in (0..COLOR_AT).step_by(4).zip(weights) {
                put(at, w.to_le_bytes());
            }
            put(K_AT, (weights.len() as u32 - 1).to_le_bytes());
            let axis = if pass.kind == EffectPassKind::H { 0 } else { 4 };
            put(DIR_AT + axis, 1i32.to_le_bytes());
        }
        (EffectPassKind::Merge, StepPx::DropShadow { offset, color, .. }) => {
            for (at, v) in (COLOR_AT..).step_by(4).zip(clear_rgba(color)) {
                put(at, (v.clamp(0.0, 1.0) as f32).to_le_bytes());
            }
            put(OFFSET_AT, offset[0].to_le_bytes());
            put(OFFSET_AT + 4, offset[1].to_le_bytes());
        }
        (EffectPassKind::Merge, StepPx::Blur { .. }) => debug_assert!(false, "Blur có pass Merge"),
        (EffectPassKind::Down | EffectPassKind::Up, _) => {}
    }
    out
}

/// Nhân của lần gọi gần nhất: pass `H` và `V` của một bước dùng cùng nhân.
#[derive(Default)]
struct Kernel {
    key: Option<(u32, u32)>,
    weights: Vec<f32>,
}

impl Kernel {
    /// Nhân của pass; rỗng khi pass không chập.
    fn of(&mut self, pass: &EffectPass) -> &[f32] {
        if !matches!(pass.kind, EffectPassKind::H | EffectPassKind::V) {
            return &[];
        }
        let (StepPx::Blur { sigma } | StepPx::DropShadow { sigma, .. }) = pass.effect;
        let key = (sigma.to_bits(), pass.divisor);
        if self.key != Some(key) {
            self.weights = kernel_weights(sigma, pass.divisor);
            self.key = Some(key);
        }
        &self.weights
    }
}

/// Bố trí ô uniform của một khung (U-B): mỗi pass một ô, ô cách nhau `stride`, chia khối theo `max_buffer_size`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct UniformSlots {
    stride: u64,
    per_chunk: u32,
}

impl UniformSlots {
    fn new(alignment: u32, max_buffer_size: u64) -> Self {
        let stride = uniform_stride(alignment);
        // Số ô lớn nhất có `(S - 1) * stride + SIZE <= max_buffer_size`.
        let per_chunk = 1 + max_buffer_size.saturating_sub(EFFECT_PARAMS_SIZE) / stride;
        Self {
            stride,
            per_chunk: u32::try_from(per_chunk).unwrap_or(u32::MAX),
        }
    }

    fn of(limits: &wgpu::Limits) -> Self {
        let slots = Self::new(
            limits.min_uniform_buffer_offset_alignment,
            limits.max_buffer_size,
        );
        #[cfg(test)]
        if let Some(per_chunk) = hooks::slots_per_chunk() {
            return Self { per_chunk, ..slots };
        }
        slots
    }

    /// Khối và offset (byte) trong khối của ô `slot`.
    fn locate(self, slot: u32) -> (usize, u64) {
        (
            (slot / self.per_chunk) as usize,
            u64::from(slot % self.per_chunk) * self.stride,
        )
    }

    /// Ghi các ô `(chỉ số, tham số)` vào khối; ô cuối mỗi khối nằm trọn trong khối.
    fn pack(self, slots: impl IntoIterator<Item = (u32, [u8; PARAMS_BYTES])>) -> Vec<Vec<u8>> {
        let mut chunks: Vec<Vec<u8>> = Vec::new();
        for (slot, params) in slots {
            let (chunk, offset) = self.locate(slot);
            let at = offset as usize;
            if chunks.len() <= chunk {
                chunks.resize_with(chunk + 1, Vec::new);
            }
            let bytes = &mut chunks[chunk];
            if bytes.len() < at + PARAMS_BYTES {
                bytes.resize(at + PARAMS_BYTES, 0);
            }
            bytes[at..at + PARAMS_BYTES].copy_from_slice(&params);
        }
        chunks
    }
}

/// Bốn pipeline của pass hiệu ứng (một shader, bốn entry) cho một định dạng target, 1 mẫu, ghi đè đích. Nhóm 0 là tham
/// số, nhóm 1 là ảnh nguồn.
struct EffectPipelines {
    params: wgpu::BindGroupLayout,
    /// Một ảnh nguồn.
    source: wgpu::BindGroupLayout,
    /// `Merge`: ảnh hiện tại và ảnh bóng.
    pair: wgpu::BindGroupLayout,
    blur: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    merge: wgpu::RenderPipeline,
}

impl EffectPipelines {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        Self::with_binding_size(device, format, EFFECT_PARAMS_SIZE)
    }

    /// `params_size`: cỡ cửa sổ uniform mà mỗi pass bind (offset động).
    fn with_binding_size(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        params_size: u64,
    ) -> Self {
        let layout = |label, types: &[wgpu::BindingType]| {
            let entries: Vec<_> = (0..)
                .zip(types)
                .map(|(binding, &ty)| wgpu::BindGroupLayoutEntry {
                    binding,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty,
                    count: None,
                })
                .collect();
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries: &entries,
            })
        };
        let image = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let params = layout(
            "effect uniforms",
            &[wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: NonZeroU64::new(params_size),
            }],
        );
        let source = layout("effect source", &[image]);
        let pair = layout("effect merge", &[image, image]);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("effect"),
            source: wgpu::ShaderSource::Wgsl(WGSL.into()),
        });
        let create = |entry: &str, images: &wgpu::BindGroupLayout| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(entry),
                bind_group_layouts: &[Some(&params), Some(images)],
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: multisample(1),
                multiview_mask: None,
                cache: None,
            })
        };
        let blur = create("fs_blur", &source);
        let down = create("fs_down", &source);
        let up = create("fs_up", &source);
        let merge = create("fs_merge", &pair);
        Self {
            params,
            source,
            pair,
            blur,
            down,
            up,
            merge,
        }
    }

    fn of(&self, kind: EffectPassKind) -> &wgpu::RenderPipeline {
        match kind {
            EffectPassKind::H | EffectPassKind::V => &self.blur,
            EffectPassKind::Down => &self.down,
            EffectPassKind::Up => &self.up,
            EffectPassKind::Merge => &self.merge,
        }
    }
}

/// Trạng thái hiệu ứng của một bộ vẽ: mỗi định dạng target một bộ pipeline, tạo ở khung đầu tiên có pass hiệu ứng ghi vào
/// target định dạng đó (khung không hiệu ứng không tạo gì).
pub(super) struct EffectState {
    format: wgpu::TextureFormat,
    /// Bộ của định dạng đích `format`.
    output: Option<EffectPipelines>,
    /// Bộ của target mờ nửa số thực (ADR 0019 mục 12); đích vốn đã là `Rgba16Float` thì dùng `output`.
    half: Option<EffectPipelines>,
}

impl EffectState {
    pub(super) fn new(format: wgpu::TextureFormat) -> Self {
        Self {
            format,
            output: None,
            half: None,
        }
    }

    /// Lượt vẽ vừa gặp lỗi GPU: pipeline tạo trong lượt có thể hỏng, lần vẽ sau tạo lại (cả hai bộ).
    pub(super) fn distrust(&mut self) {
        self.output = None;
        self.half = None;
    }

    /// Bộ của target định dạng `format`, tạo nếu chưa có.
    fn ensure(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) -> &EffectPipelines {
        let set = if format == self.format {
            &mut self.output
        } else {
            &mut self.half
        };
        set.get_or_insert_with(|| EffectPipelines::new(device, format))
    }

    /// Bộ đã tạo của target định dạng `format`.
    fn get(&self, format: wgpu::TextureFormat) -> Option<&EffectPipelines> {
        if format == self.format {
            self.output.as_ref()
        } else {
            self.half.as_ref()
        }
    }

    /// Bộ nào đã tạo: của đích, của nửa số thực (chỉ test).
    #[cfg(test)]
    pub(super) fn built(&self) -> [bool; 2] {
        [self.output.is_some(), self.half.is_some()]
    }
}

/// Định dạng wgpu của target mà `pass` ghi; `None` khi đó không phải target tạm của `plan` (PL-1).
fn target_format(
    targets: &TargetPool,
    plan: &FramePlan,
    pass: &PassDesc,
) -> Option<wgpu::TextureFormat> {
    let TargetRef::Transient(id) = pass.target else {
        return None;
    };
    let decl = plan.transients().get(usize::from(id.0))?;
    Some(targets.texture_format(decl.desc.format))
}

/// Khối uniform đã ghi của một khung.
pub(super) struct EffectUniforms {
    slots: UniformSlots,
    groups: Vec<wgpu::BindGroup>,
}

impl EffectUniforms {
    /// Bind group và offset động của ô `slot`.
    fn at(&self, slot: u32) -> Option<(&wgpu::BindGroup, u32)> {
        let (chunk, offset) = self.slots.locate(slot);
        Some((self.groups.get(chunk)?, u32::try_from(offset).ok()?))
    }
}

impl Gpu {
    /// Ghi tham số của mọi pass hiệu ứng trong `plan` vào buffer uniform của khung và tạo pipeline của chúng; `None` khi
    /// kế hoạch không có pass nào.
    pub(super) fn effect_uniforms(&mut self, plan: &FramePlan) -> Option<EffectUniforms> {
        let mut passes = plan
            .passes()
            .iter()
            .filter_map(|pass| match pass.work {
                PassWork::Effect(effect) => Some(effect),
                PassWork::Draw(_) | PassWork::Segment(_) | PassWork::Copy { .. } => None,
                PassWork::Scene3d(_) => None,
            })
            .peekable();
        passes.peek()?;
        let slots = UniformSlots::of(&self.core.device.limits());
        let mut kernel = Kernel::default();
        let chunks =
            slots.pack(passes.map(|pass| (pass.uniform_slot, params(&pass, kernel.of(&pass)))));
        self.work.instance_bytes += chunks.iter().map(|c| c.len() as u64).sum::<u64>();
        let groups = self.timed(
            |work| &mut work.upload_ns,
            |gpu| {
                let device = &gpu.core.device;
                let mut formats = plan
                    .passes()
                    .iter()
                    .filter(|pass| matches!(pass.work, PassWork::Effect(_)))
                    .filter_map(|pass| target_format(&gpu.targets, plan, pass));
                let first = formats.next().unwrap_or(gpu.effects.format);
                for format in formats {
                    gpu.effects.ensure(device, format);
                }
                // Hai bộ có layout tham số như nhau, nên một bind group dùng được với pipeline của cả hai.
                let layout = &gpu.effects.ensure(device, first).params;
                let group = |bytes: &Vec<u8>| {
                    let usage = wgpu::BufferUsages::UNIFORM;
                    let buffer = filled_buffer(device, "effect uniforms", &[bytes], usage);
                    gpu.acct.buffers_created.fetch_add(1, Ordering::Relaxed);
                    device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("effect uniforms"),
                        layout,
                        entries: &[wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: &buffer,
                                offset: 0,
                                size: NonZeroU64::new(EFFECT_PARAMS_SIZE),
                            }),
                        }],
                    })
                };
                debug_assert!(chunks.iter().all(|c| !c.is_empty()), "ô uniform không liền");
                chunks.iter().map(group).collect()
            },
        );
        Some(EffectUniforms { slots, groups })
    }

    /// Encode pass hiệu ứng `pass` (việc của nó là `effect`) của `plan`, tham số ở `uniforms` của cùng kế hoạch. Thiếu
    /// target hay tham số là lỗi lập trình (PL-1): bản phát hành bỏ pass và đếm `effects_skipped`.
    pub(super) fn encode_effect(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        plan: &FramePlan,
        pass: &PassDesc,
        effect: EffectPass,
        uniforms: Option<&EffectUniforms>,
    ) {
        let timed_pass = self.next_timed_pass(PassGroup::Effect);
        let view = |r: TargetRef| match r {
            TargetRef::Transient(id) => plan
                .transients()
                .get(usize::from(id.0))
                .map(|decl| self.targets.view(decl.slot)),
            TargetRef::Surface | TargetRef::Persistent(_) => None,
        };
        let sources: Option<Vec<_>> = pass.reads.iter().copied().map(view).collect();
        let wanted = if effect.kind == EffectPassKind::Merge {
            2
        } else {
            1
        };
        let (Some(target), Some(sources), Some((params, offset)), Some(pipelines)) = (
            view(pass.target),
            sources.filter(|s| s.len() == wanted),
            uniforms.and_then(|u| u.at(effect.uniform_slot)),
            target_format(&self.targets, plan, pass).and_then(|format| self.effects.get(format)),
        ) else {
            debug_assert!(false, "pass hiệu ứng thiếu target hay tham số (PL-1)");
            self.acct.diagnostics.effects_skipped += 1;
            return;
        };
        let entries: Vec<_> = (0..)
            .zip(sources)
            .map(|(binding, view)| wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::TextureView(view),
            })
            .collect();
        let sources = self
            .core
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("effect source"),
                layout: if wanted == 2 {
                    &pipelines.pair
                } else {
                    &pipelines.source
                },
                entries: &entries,
            });
        {
            let mut render = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("effect"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: load_op(pass.load),
                        store: store_op(pass.store),
                    },
                })],
                timestamp_writes: self.pass_timestamps(timed_pass),
                ..Default::default()
            });
            render.set_pipeline(pipelines.of(effect.kind));
            render.set_bind_group(0, params, &[offset]);
            render.set_bind_group(1, &sources, &[]);
            render.draw(0..3, 0..1);
        }
        self.work.passes += 1;
    }
}

/// Móc test của pass hiệu ứng.
#[cfg(test)]
pub(super) mod hooks {
    use std::cell::Cell;

    thread_local! {
        static SLOTS_PER_CHUNK: Cell<Option<u32>> = const { Cell::new(None) };
    }

    /// Ép số ô mỗi khối uniform trên luồng này (3.7, `UNIFORM_SLOTS_PER_CHUNK`); `None`: theo giới hạn device.
    pub(in crate::gpu) fn set_slots_per_chunk(slots: Option<u32>) {
        SLOTS_PER_CHUNK.with(|cell| cell.set(slots));
    }

    pub(super) fn slots_per_chunk() -> Option<u32> {
        SLOTS_PER_CHUNK.with(Cell::get)
    }
}
