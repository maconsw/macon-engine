//! Vẽ pass hiệu ứng của lớp (WP-BLUR 3.7): tham số mỗi pass, bố trí ô uniform U-B, pipeline tạo lười, và encode một pass
//! `PassWork::Effect` của kế hoạch khung. Danh sách pass: `gpu/effect_passes.rs`; shader: `gpu/effect.wgsl`.

use super::blur_plan;
use super::context::Gpu;
use super::effect_passes::NodeEffects;
use super::effect_plan::{EFFECT_PARAMS_SIZE, StepPx, uniform_stride};
use super::pipeline::{EffectLayouts, create_effect_pipelines, effect_layouts};
use super::plan::{
    EffectPass, EffectPassKind, FramePlan, LayerIndex, PassDesc, PassGroup, PassWork, TargetRef,
};

#[cfg(test)]
mod tests;

/// Cỡ một khối tham số (byte).
const PARAMS_BYTES: usize = EFFECT_PARAMS_SIZE as usize;
/// Offset các trường của `EffectParams` (3.7, A.7 (1)); `weights` ở 0.
const COLOR_AT: usize = 528;
const OFFSET_AT: usize = 584;
const DIR_AT: usize = 592;
const K_AT: usize = 600;
const D_AT: usize = 604;

/// Tham số của một pass: một `EffectParams` theo bố trí WGSL, phần đệm và trường không dùng là 0.
fn params(pass: &EffectPass, step: &StepPx, weights: &[f32]) -> [u8; PARAMS_BYTES] {
    let mut out = [0; PARAMS_BYTES];
    let mut put = |at: usize, word: [u8; 4]| out[at..at + 4].copy_from_slice(&word);
    let dir: [i32; 2] = match pass.kind {
        EffectPassKind::H => [1, 0],
        EffectPassKind::V => [0, 1],
        EffectPassKind::Down | EffectPassKind::Up | EffectPassKind::Merge => [0, 0],
    };
    if dir != [0, 0] {
        debug_assert!(weights.len() * 4 <= 528, "nhân dài hơn chỗ chứa");
        for (j, w) in weights.iter().enumerate() {
            put(j * 4, w.to_le_bytes());
        }
        put(K_AT, (weights.len() as u32 - 1).to_le_bytes());
    }
    if let (EffectPassKind::Merge, StepPx::DropShadow { offset, color, .. }) = (pass.kind, step) {
        for (c, v) in super::draw::clear_rgba(*color).into_iter().enumerate() {
            put(COLOR_AT + c * 4, (v.clamp(0.0, 1.0) as f32).to_le_bytes());
        }
        put(OFFSET_AT, offset[0].to_le_bytes());
        put(OFFSET_AT + 4, offset[1].to_le_bytes());
    }
    put(DIR_AT, dir[0].to_le_bytes());
    put(DIR_AT + 4, dir[1].to_le_bytes());
    put(D_AT, pass.divisor.to_le_bytes());
    out
}

/// Trọng số của lần gọi gần nhất: pass `H` và `V` của một bước dùng cùng nhân.
#[derive(Default)]
struct Kernel {
    key: Option<(u32, u32)>,
    weights: Vec<f32>,
}

impl Kernel {
    fn get(&mut self, step: &StepPx, d: u32) -> &[f32] {
        let (StepPx::Blur { sigma } | StepPx::DropShadow { sigma, .. }) = *step;
        let key = (sigma.to_bits(), d);
        if self.key != Some(key) {
            self.weights = blur_plan::kernel_weights(sigma, d);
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

/// Pipeline của pass hiệu ứng, 1 mẫu, không trộn.
pub(super) struct EffectPipelines {
    pub(super) layouts: EffectLayouts,
    pub(super) blur: wgpu::RenderPipeline,
    pub(super) down: wgpu::RenderPipeline,
    pub(super) up: wgpu::RenderPipeline,
    pub(super) merge: wgpu::RenderPipeline,
}

/// Trạng thái hiệu ứng của một bộ vẽ: pipeline tạo ở khung đầu tiên có pass hiệu ứng (khung không hiệu ứng không tạo gì).
pub(super) struct EffectState {
    format: wgpu::TextureFormat,
    pipelines: Option<EffectPipelines>,
}

impl EffectState {
    pub(super) fn new(format: wgpu::TextureFormat) -> Self {
        Self {
            format,
            pipelines: None,
        }
    }

    fn ensure(&mut self, device: &wgpu::Device) -> &EffectPipelines {
        let format = self.format;
        self.pipelines.get_or_insert_with(|| {
            create_effect_pipelines(device, format, effect_layouts(device, EFFECT_PARAMS_SIZE))
        })
    }
}

/// Khối uniform đã ghi của một khung.
pub(super) struct EffectUniforms {
    slots: UniformSlots,
    groups: Vec<wgpu::BindGroup>,
}

impl Gpu {
    /// Ghi tham số của mọi pass hiệu ứng trong `plan` vào buffer uniform của khung; `None` khi kế hoạch không có pass
    /// nào. `effects`: hiệu ứng của từng nút, theo `LayerIndex`.
    pub(super) fn effect_uniforms(
        &mut self,
        plan: &FramePlan,
        effects: &[Option<NodeEffects>],
    ) -> Option<EffectUniforms> {
        if effects.iter().all(Option::is_none) {
            return None;
        }
        let slots = UniformSlots::of(&self.core.device.limits());
        let mut kernel = Kernel::default();
        let chunks = slots.pack(plan.passes().iter().filter_map(|pass| {
            let PassWork::Effect(effect) = pass.work else {
                return None;
            };
            let LayerIndex(layer) = effect.layer;
            let step = effects.get(layer as usize)?.as_ref()?.step(effect.step)?;
            Some((
                effect.uniform_slot,
                params(&effect, step, kernel.get(step, effect.divisor)),
            ))
        }));
        if chunks.is_empty() {
            return None;
        }
        self.work.instance_bytes += chunks.iter().map(|c| c.len() as u64).sum::<u64>();
        let groups = self.timed(
            |work| &mut work.upload_ns,
            |gpu| {
                let device = &gpu.core.device;
                let layout = &gpu.effects.ensure(device).layouts.params;
                chunks
                    .iter()
                    .map(|bytes| {
                        let buffer = super::batch::filled_buffer(
                            device,
                            "effect uniforms",
                            bytes,
                            wgpu::BufferUsages::UNIFORM,
                        );
                        gpu.acct
                            .buffers_created
                            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        device.create_bind_group(&wgpu::BindGroupDescriptor {
                            label: Some("effect uniforms"),
                            layout,
                            entries: &[wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                    buffer: &buffer,
                                    offset: 0,
                                    size: std::num::NonZeroU64::new(EFFECT_PARAMS_SIZE),
                                }),
                            }],
                        })
                    })
                    .collect()
            },
        );
        Some(EffectUniforms { slots, groups })
    }

    /// Encode một pass hiệu ứng của `plan`.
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
        let source = pass.reads.first().copied().and_then(view);
        let group = uniforms.and_then(|u| {
            let (chunk, offset) = u.slots.locate(effect.uniform_slot);
            Some((u.groups.get(chunk)?, u32::try_from(offset).ok()?))
        });
        let (Some(target), Some(source), Some((group, offset)), Some(pipelines)) =
            (view(pass.target), source, group, &self.effects.pipelines)
        else {
            debug_assert!(false, "pass hiệu ứng thiếu target hay tham số (PL-1)");
            return;
        };
        let pipeline = match effect.kind {
            EffectPassKind::H | EffectPassKind::V => &pipelines.blur,
            EffectPassKind::Down => &pipelines.down,
            EffectPassKind::Up => &pipelines.up,
            EffectPassKind::Merge => &pipelines.merge,
        };
        let entry = |binding, view| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        };
        let shadow = pass.reads.get(1).copied().and_then(view);
        let (layout, entries) = match (effect.kind, shadow) {
            (EffectPassKind::Merge, Some(shadow)) => (
                &pipelines.layouts.merge,
                vec![entry(0, source), entry(1, shadow)],
            ),
            (EffectPassKind::Merge, None) => {
                debug_assert!(false, "Merge thiếu ảnh bóng");
                return;
            }
            _ => (&pipelines.layouts.source, vec![entry(0, source)]),
        };
        let source = self
            .core
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("effect source"),
                layout,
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
                        load: super::draw::load_op(pass.load),
                        store: super::draw::store_op(pass.store),
                    },
                })],
                timestamp_writes: self.pass_timestamps(timed_pass),
                ..Default::default()
            });
            render.set_pipeline(pipeline);
            render.set_bind_group(0, group, &[offset]);
            render.set_bind_group(1, &source, &[]);
            render.draw(0..3, 0..1);
        }
        self.work.passes += 1;
        self.layer_counts.effect_passes += 1;
    }
}

/// Móc test của pass hiệu ứng.
#[cfg(test)]
pub(crate) mod hooks {
    use std::cell::Cell;

    thread_local! {
        static SLOTS_PER_CHUNK: Cell<Option<u32>> = const { Cell::new(None) };
    }

    /// `UNIFORM_SLOTS_PER_CHUNK`: ép số ô mỗi khối uniform trên luồng này.
    pub(crate) fn set_slots_per_chunk(slots: Option<u32>) {
        SLOTS_PER_CHUNK.with(|cell| cell.set(slots));
    }

    /// Pipeline hiệu ứng có hợp lệ với cửa sổ uniform `size` byte không.
    pub(crate) fn accepts_params_size(device: &wgpu::Device, size: u64) -> bool {
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let layouts = super::effect_layouts(device, size);
        let _pipelines = super::create_effect_pipelines(device, format, layouts);
        pollster::block_on(scope.pop()).is_none()
    }

    pub(super) fn slots_per_chunk() -> Option<u32> {
        SLOTS_PER_CHUNK.with(Cell::get)
    }
}
