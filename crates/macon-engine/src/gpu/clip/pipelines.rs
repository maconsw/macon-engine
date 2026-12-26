//! Clip bo góc trên GPU (WP-CLIP c2): biến thể có mặt nạ của mọi pipeline vẽ, layout và bind group của các bản ghi clip.
//!
//! Pipeline và WGSL không clip giữ nguyên từng byte; nguồn của biến thể sinh lúc tạo pipeline ([`clipped_source`]) và mọi
//! thứ ở đây tạo lười, ở lượt vẽ đầu tiên có tập clip khác rỗng.

use crate::gpu::batch::BatchKind;
use crate::gpu::pipeline::{
    PerSamples, create_image_pipeline, create_paint_rect_pipeline, create_path_pipeline,
    create_rect_pipeline, create_shadow_pipeline, create_textured_quad_pipeline,
};
use crate::gpu::quads::create_quad_group_pipeline;

use super::rounded::{RECORD_BYTES, RECORD_STRIDE};

/// Nhóm bind của bản ghi clip trong `clip.wgsl`: sau hai nhóm của pipeline ảnh. Pipeline dùng ít nhóm hơn để trống ô giữa.
pub(in crate::gpu) const CLIP_GROUP: u32 = 2;

/// Entry fragment của mọi biến thể có clip.
pub(in crate::gpu) const CLIPPED_ENTRY: &str = "fs_clipped";

/// Số loại pipeline vẽ ([`slot`]).
const KINDS: usize = 12;

/// Mã nguồn `wgsl` với entry fragment `entry` đổi thành hàm thường `clip_content` (WGSL không cho gọi entry point), rồi
/// `clip.wgsl`. `None` nếu không có đúng một entry dạng `@fragment fn entry(in: Kiểu) -> @location(0) Kiểu {`.
pub(in crate::gpu) fn clipped_source(wgsl: &str, entry: &str) -> Option<String> {
    let (before, rest) = wgsl.split_once(&format!("fn {entry}(in: "))?;
    let before = before.trim_end().strip_suffix("@fragment")?;
    let (input, rest) = rest.split_once(") -> @location(0) ")?;
    if input.contains(['(', '{']) || rest.contains(&format!("fn {entry}(")) {
        return None;
    }
    Some(format!(
        "{before}alias ClipInput = {input};\nfn clip_content(in: ClipInput) -> {rest}{}",
        include_str!("../clip.wgsl")
    ))
}

/// Layout của các nhóm bind mà pipeline thường dùng, mượn từ chủ của chúng. `None`: chưa có pipeline thường nào của loại đó,
/// tức lớp không có gì để vẽ bằng loại đó.
pub(in crate::gpu) struct SharedLayouts<'a> {
    pub(in crate::gpu) paint: Option<&'a wgpu::BindGroupLayout>,
    pub(in crate::gpu) text: &'a wgpu::BindGroupLayout,
    pub(in crate::gpu) viewport: &'a wgpu::BindGroupLayout,
    pub(in crate::gpu) image: &'a wgpu::BindGroupLayout,
    pub(in crate::gpu) sampler: Option<&'a wgpu::BindGroupLayout>,
    pub(in crate::gpu) quads: Option<&'a wgpu::BindGroupLayout>,
}

/// Biến thể có clip của mọi loại pipeline, theo số mẫu, và layout của bản ghi clip.
pub(crate) struct ClipPipelines {
    format: wgpu::TextureFormat,
    layout: Option<wgpu::BindGroupLayout>,
    kinds: [PerSamples<wgpu::RenderPipeline>; KINDS],
}

/// Ô của loại lượt `kind`.
fn slot(kind: BatchKind) -> usize {
    match kind {
        BatchKind::Rect => 0,
        BatchKind::PaintRect => 1,
        BatchKind::Shadow => 2,
        BatchKind::Glyph => 3,
        BatchKind::ColorGlyph => 4,
        BatchKind::Viewport => 5,
        BatchKind::Path => 6,
        BatchKind::Image { .. } => 7,
        BatchKind::ThinRect => 8,
        // Lượt xoá không bao giờ có clip bo góc: ô luôn rỗng.
        BatchKind::Clear => 9,
        BatchKind::QuadGroup => 10,
        BatchKind::QuadEdges => 11,
    }
}

impl ClipPipelines {
    /// Chưa tạo gì; `format` là định dạng đích của bộ vẽ.
    pub(in crate::gpu) fn new(format: wgpu::TextureFormat) -> Self {
        Self {
            format,
            layout: None,
            kinds: std::array::from_fn(|_| PerSamples::default()),
        }
    }

    /// Lượt vẽ vừa gặp lỗi GPU: layout và pipeline tạo trong lượt có thể hỏng, lần vẽ sau tạo lại.
    pub(in crate::gpu) fn distrust(&mut self) {
        *self = Self::new(self.format);
    }

    /// Tạo biến thể có clip, `samples` mẫu, của pipeline vẽ `kind` nếu chưa có (lỗi validation rơi vào error scope của
    /// khung như mọi tài nguyên).
    pub(in crate::gpu) fn ensure(
        &mut self,
        device: &wgpu::Device,
        kind: BatchKind,
        samples: u32,
        shared: &SharedLayouts<'_>,
    ) {
        let table = &mut self.kinds[slot(kind)];
        if table.get(samples).is_some() {
            return;
        }
        let format = self.format;
        let clip = &*self.layout.get_or_insert_with(|| record_layout(device));
        let quad = |layout, label, wgsl| {
            create_textured_quad_pipeline(device, format, layout, label, wgsl, samples, Some(clip))
        };
        let pipeline = match kind {
            BatchKind::Rect | BatchKind::ThinRect => {
                let thin = kind == BatchKind::ThinRect;
                Some(create_rect_pipeline(
                    device,
                    format,
                    samples,
                    thin,
                    Some(clip),
                ))
            }
            BatchKind::PaintRect => shared.paint.map(|paint| {
                create_paint_rect_pipeline(device, format, samples, paint, Some(clip))
            }),
            BatchKind::Shadow => Some(create_shadow_pipeline(device, format, samples, Some(clip))),
            BatchKind::Glyph => Some(quad(shared.text, "text", include_str!("../text.wgsl"))),
            BatchKind::ColorGlyph => Some(quad(
                shared.text,
                "text color",
                include_str!("../text_color.wgsl"),
            )),
            BatchKind::Viewport => Some(quad(
                shared.viewport,
                "viewport blit",
                include_str!("../blit.wgsl"),
            )),
            BatchKind::Path => shared
                .paint
                .map(|paint| create_path_pipeline(device, format, samples, paint, Some(clip))),
            BatchKind::Image { .. } => shared.sampler.map(|sampler| {
                let layouts = [shared.image, sampler];
                create_image_pipeline(device, format, layouts, samples, Some(clip))
            }),
            BatchKind::QuadGroup | BatchKind::QuadEdges => shared.quads.map(|camera| {
                let edged = kind == BatchKind::QuadEdges;
                create_quad_group_pipeline(device, format, camera, samples, Some(clip), edged)
            }),
            BatchKind::Clear => None,
        };
        debug_assert!(pipeline.is_some(), "{kind:?}: chưa có layout của loại này");
        if let Some(pipeline) = pipeline {
            table.ensure(samples, |_| pipeline);
        }
    }

    /// Biến thể có clip, `samples` mẫu, của `kind`, nếu đã tạo.
    pub(in crate::gpu) fn get(
        &self,
        kind: BatchKind,
        samples: u32,
    ) -> Option<&wgpu::RenderPipeline> {
        self.kinds[slot(kind)].get(samples)
    }

    /// Bind group của `buffer` (các bản ghi clip của một pass): cửa sổ một bản ghi, chọn bằng dynamic offset. `None` nếu
    /// chưa có biến thể nào.
    pub(in crate::gpu) fn bind_group(
        &self,
        device: &wgpu::Device,
        buffer: &wgpu::Buffer,
    ) -> Option<wgpu::BindGroup> {
        let layout = self.layout.as_ref()?;
        Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("clip records"),
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer,
                    offset: 0,
                    size: wgpu::BufferSize::new(RECORD_BYTES),
                }),
            }],
        }))
    }

    /// Số biến thể đã tạo.
    #[cfg(test)]
    pub(crate) fn created(&self) -> usize {
        let has = |samples| {
            self.kinds
                .iter()
                .filter(|table| table.get(samples).is_some())
                .count()
        };
        has(1) + has(crate::gpu::targets::book::MSAA_SAMPLES)
    }
}

/// Layout của một bản ghi clip: uniform buffer có dynamic offset, chỉ đọc ở fragment.
pub(in crate::gpu) fn record_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    // WebGPU không cho giới hạn này quá 256 và nó là luỹ thừa của 2, nên bước bản ghi luôn chia hết.
    debug_assert_eq!(
        RECORD_STRIDE % u64::from(device.limits().min_uniform_buffer_offset_alignment),
        0
    );
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("clip records"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: wgpu::BufferSize::new(RECORD_BYTES),
            },
            count: None,
        }],
    })
}

#[cfg(test)]
mod tests;
