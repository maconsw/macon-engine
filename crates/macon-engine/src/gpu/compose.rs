//! Phần dùng chung của các lệnh ghép lớp: nguồn `compose.wgsl`, bố trí bind group và pipeline tam giác phủ cả đích.
//! `backdrop_pass` dựng lệnh ghép của lớp có `Backdrop` trên đó. Chưa có bộ vẽ gọi.

#![cfg_attr(not(test), allow(dead_code))]

use super::pipeline::multisample;

#[cfg(test)]
pub(super) mod kit_tests;

/// Nguồn của `compose.wgsl`.
pub(super) const WGSL: &str = include_str!("compose.wgsl");

/// Xếp các từ 4 byte liền nhau vào uniform `N` byte; phần còn lại là 0.
pub(super) fn pack<const N: usize>(words: impl IntoIterator<Item = [u8; 4]>) -> [u8; N] {
    let mut out = [0; N];
    for (slot, word) in out.as_chunks_mut::<4>().0.iter_mut().zip(words) {
        *slot = word;
    }
    out
}

/// Bố trí nhóm 0: một uniform `size` byte với offset động.
pub(super) fn params_layout(
    device: &wgpu::Device,
    label: &str,
    size: u64,
) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: wgpu::BufferSize::new(size),
            },
            count: None,
        }],
    })
}

/// Bố trí nhóm 1: các ảnh đọc bằng `textureLoad`, ở những `bindings` đã cho.
pub(super) fn images_layout(
    device: &wgpu::Device,
    label: &str,
    bindings: &[u32],
) -> wgpu::BindGroupLayout {
    let entries: Vec<_> = bindings
        .iter()
        .map(|&binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &entries,
    })
}

/// Một pipeline vẽ tam giác phủ cả đích (người gọi giới hạn bằng scissor).
pub(super) struct Fullscreen<'a> {
    /// Module chứa cả hai entry.
    pub(super) shader: &'a wgpu::ShaderModule,
    /// Entry đỉnh.
    pub(super) vertex: &'a str,
    /// Bố trí nhóm 0 và 1.
    pub(super) layouts: &'a [wgpu::BindGroupLayout; 2],
    /// Định dạng đích.
    pub(super) format: wgpu::TextureFormat,
    /// Số mẫu của đích.
    pub(super) samples: u32,
}

impl Fullscreen<'_> {
    /// Pipeline của entry `fragment`; `blend` là `None` khi ghi thay.
    pub(super) fn pipeline(
        &self,
        device: &wgpu::Device,
        fragment: &str,
        blend: Option<wgpu::BlendState>,
    ) -> wgpu::RenderPipeline {
        let [params, images] = self.layouts;
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(fragment),
            bind_group_layouts: &[Some(params), Some(images)],
            immediate_size: 0,
        });
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(fragment),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: self.shader,
                entry_point: Some(self.vertex),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: self.shader,
                entry_point: Some(fragment),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: self.format,
                    blend,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: multisample(self.samples),
            multiview_mask: None,
            cache: None,
        })
    }
}
