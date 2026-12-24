//! Lệnh ghép của lớp có `Backdrop` (WP-BACKDROP 3.6): dữ liệu uniform ([`BackdropParams`]) và pipeline của
//! `backdrop.wgsl` ([`BackdropPipelines`]). Chưa có bộ vẽ gọi (bk5, bk6); test chạy shader với texture dựng sẵn và so với
//! `graphics/backdrop_ref.rs`.

#![cfg_attr(not(test), allow(dead_code))]

use crate::graphics::effect::BackdropFilter;

use super::instance::linear_rgba;
use super::pipeline::{BLEND, multisample};

#[cfg(test)]
mod tests;

/// Nguồn của `backdrop.wgsl`.
const WGSL: &str = include_str!("backdrop.wgsl");

/// Cỡ `BackdropParams` (byte) theo luật bố trí uniform của WGSL (A.2).
pub(super) const BACKDROP_PARAMS_SIZE: u64 = 160;

/// Hệ số độ chói Rec. 709 trên kênh tuyến tính (WP-GLASS C-G4).
const LUMA: [f32; 3] = [0.2126, 0.7152, 0.0722];

/// Ảnh nội dung của lớp trong lệnh ghép.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ContentImage {
    /// Gốc của ảnh.
    pub(super) origin: [i32; 2],
    /// Lệnh ghép nhân mặt nạ: không bộ lọc nào đã nhân (`E* = ∅`).
    pub(super) masked_here: bool,
}

/// Đầu vào của một lệnh ghép; mọi toạ độ là pixel trong target của gốc backdrop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct BackdropParams {
    /// Bộ lọc nền đã kẹp.
    pub(super) filter: BackdropFilter,
    /// Hình của lớp: x, y, rộng, cao (chưa cắt theo clip).
    pub(super) shape: [f32; 4],
    /// Bán kính góc.
    pub(super) radius: f32,
    /// Gốc bản chép nền `B̂`.
    pub(super) copy_origin: [i32; 2],
    /// Bậc và gốc vùng thu của ảnh mờ; `None`: σ đồng nhất, đọc thẳng `B̂`.
    pub(super) blurred: Option<(u32, [i32; 2])>,
    /// Nội dung; `None`: tấm trơn.
    pub(super) content: Option<ContentImage>,
    /// Opacity của lớp.
    pub(super) opacity: f32,
}

impl BackdropParams {
    /// Byte của uniform, đúng bố trí `BackdropParams` trong WGSL.
    pub(super) fn encode(&self) -> [u8; BACKDROP_PARAMS_SIZE as usize] {
        let f = &self.filter;
        let row = |i: usize| {
            let [r, g, b] = [0, 1, 2].map(|j| {
                let own = if i == j { f.saturation } else { 0.0 };
                f.brightness * ((1.0 - f.saturation) * LUMA[j] + own)
            });
            [r, g, b, 0.0]
        };
        let premultiplied = |color| {
            let [r, g, b, a] = linear_rgba(color).map(|v| v.clamp(0.0, 1.0));
            [r * a, g * a, b * a, a]
        };
        let (d, n_origin) = self.blurred.unwrap_or((0, [0; 2]));
        let c_origin = self.content.map_or([0; 2], |c| c.origin);
        let flags = self
            .content
            .map_or(0, |c| 1 | (u32::from(c.masked_here) << 1));
        let words = [
            row(0),
            row(1),
            row(2),
            premultiplied(f.tint),
            premultiplied(f.effective_fallback()),
            self.shape,
            [self.radius, 0.0, 0.0, 0.0],
        ]
        .into_iter()
        .flatten()
        .map(f32::to_le_bytes)
        .chain(
            [self.copy_origin, n_origin, c_origin]
                .into_iter()
                .flatten()
                .map(i32::to_le_bytes),
        )
        .chain([
            self.opacity.to_le_bytes(),
            d.to_le_bytes(),
            flags.to_le_bytes(),
        ]);
        let mut out = [0; BACKDROP_PARAMS_SIZE as usize];
        for (slot, word) in out.as_chunks_mut::<4>().0.iter_mut().zip(words) {
            *slot = word;
        }
        out
    }
}

/// Hai pipeline của lệnh ghép, cùng bố trí bind group.
pub(super) struct BackdropPipelines {
    /// Nhóm 0: uniform với offset động. Nhóm 1: `B̂`, ảnh mờ, nội dung.
    pub(super) layouts: [wgpu::BindGroupLayout; 2],
    /// `fs_backdrop`: ghi thay (không blend).
    pub(super) run: wgpu::RenderPipeline,
    /// `fs_backdrop_solid`: src-over.
    pub(super) solid: wgpu::RenderPipeline,
}

impl BackdropPipelines {
    /// Pipeline cho đích `format`, `samples` mẫu.
    pub(super) fn new(device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32) -> Self {
        Self::with_binding_size(device, format, samples, BACKDROP_PARAMS_SIZE)
    }

    fn with_binding_size(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        samples: u32,
        binding_size: u64,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("backdrop"),
            source: wgpu::ShaderSource::Wgsl(WGSL.into()),
        });
        let uniform = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("backdrop params"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(binding_size),
                },
                count: None,
            }],
        });
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let images = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("backdrop images"),
            entries: &[texture(0), texture(1), texture(2)],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("backdrop"),
            bind_group_layouts: &[Some(&uniform), Some(&images)],
            immediate_size: 0,
        });
        let pipeline = |entry, blend| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_backdrop"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: multisample(samples),
                multiview_mask: None,
                cache: None,
            })
        };
        let (run, solid) = (
            pipeline("fs_backdrop", None),
            pipeline("fs_backdrop_solid", Some(BLEND)),
        );
        Self {
            layouts: [uniform, images],
            run,
            solid,
        }
    }
}
