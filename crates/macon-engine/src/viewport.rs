//! Texture của viewport nhúng: vẽ nội dung vào texture riêng, ghép lên khung như một quad 1:1.

use crate::text_render::{create_textured_quad_pipeline, texture_sampler_layout};

struct Entry {
    size: (u32, u32),
    // Giữ texture sống cùng view/bind group.
    _texture: wgpu::Texture,
    view: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
    in_use: bool,
}

/// Pool texture theo kích thước, tái dùng giữa các khung.
pub(crate) struct ViewportPool {
    pub(crate) pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    format: wgpu::TextureFormat,
    entries: Vec<Entry>,
    created: u64,
}

impl ViewportPool {
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = texture_sampler_layout(device);
        let pipeline = create_textured_quad_pipeline(
            device,
            format,
            &layout,
            "viewport blit",
            include_str!("blit.wgsl"),
        );
        // Ghép 1:1 nên lọc tuyến tính hay gần nhất cho cùng kết quả; dùng mặc định (gần nhất).
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor::default());
        Self {
            pipeline,
            layout,
            sampler,
            format,
            entries: Vec::new(),
            created: 0,
        }
    }

    /// Lấy một texture kích thước `size` chưa dùng trong khung này (tái dùng hoặc tạo mới).
    pub(crate) fn acquire(&mut self, device: &wgpu::Device, size: (u32, u32)) -> usize {
        if let Some(slot) = self
            .entries
            .iter()
            .position(|e| !e.in_use && e.size == size)
        {
            self.entries[slot].in_use = true;
            return slot;
        }
        self.created += 1;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("viewport"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("viewport"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        self.entries.push(Entry {
            size,
            _texture: texture,
            view,
            bind_group,
            in_use: true,
        });
        self.entries.len() - 1
    }

    /// Tổng byte texture đang giữ (4 byte/pixel).
    pub(crate) fn bytes(&self) -> u64 {
        self.entries
            .iter()
            .map(|e| u64::from(e.size.0) * u64::from(e.size.1) * 4)
            .sum()
    }

    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    pub(crate) fn created(&self) -> u64 {
        self.created
    }

    pub(crate) fn view(&self, slot: usize) -> wgpu::TextureView {
        self.entries[slot].view.clone()
    }

    pub(crate) fn bind_group(&self, slot: usize) -> &wgpu::BindGroup {
        &self.entries[slot].bind_group
    }

    /// Giải phóng texture không dùng trong khung này (khi cần chỗ dưới ngân sách).
    pub(crate) fn release_idle(&mut self) {
        self.entries.retain(|e| e.in_use);
    }

    /// Cuối khung: giải phóng texture không dùng trong khung này (vd. sau khi đổi cỡ cửa sổ).
    pub(crate) fn end_frame(&mut self) {
        self.entries.retain(|e| e.in_use);
        for entry in &mut self.entries {
            entry.in_use = false;
        }
    }
}
