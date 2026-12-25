//! Dụng cụ của test lệnh ghép: ảnh mã 8 bit dựng sẵn và một lượt vẽ đọc ngược, không qua bộ vẽ.

use crate::graphics::layer_ref::{self, Code, Lin};

/// Ảnh mã 8 bit.
pub(in crate::gpu) struct Image {
    /// Rộng, cao (px).
    pub(in crate::gpu) size: (u32, u32),
    /// Mã theo hàng.
    pub(in crate::gpu) codes: Vec<Code>,
}

impl Image {
    /// Ảnh có mã `at(x, y)`.
    pub(in crate::gpu) fn new(size: (u32, u32), at: impl Fn(u32, u32) -> Code) -> Self {
        let codes = (0..size.1)
            .flat_map(|y| (0..size.0).map(move |x| (x, y)))
            .map(|(x, y)| at(x, y))
            .collect();
        Self { size, codes }
    }

    /// Mã có vẻ ngẫu nhiên, màu không vượt alpha (premultiplied hợp lệ trong không gian mã).
    pub(in crate::gpu) fn noisy(size: (u32, u32), salt: u32) -> Self {
        Self::new(size, |x, y| {
            let h = (x ^ (y << 8) ^ (salt << 16)).wrapping_mul(0x9E37_79B1);
            let h = (h ^ (h >> 15)).wrapping_mul(0x85EB_CA77);
            let [r, g, b, a] = (h ^ (h >> 13)).to_le_bytes();
            let a = if a < 40 { 0 } else { a.saturating_add(60) };
            [r.min(a), g.min(a), b.min(a), a]
        })
    }

    /// Giá trị tuyến tính tại texel; ngoài ảnh là 0.
    pub(in crate::gpu) fn at(&self, x: i64, y: i64) -> Lin {
        let (w, h) = (i64::from(self.size.0), i64::from(self.size.1));
        if x < 0 || y < 0 || x >= w || y >= h {
            return [0.0; 4];
        }
        layer_ref::load(self.codes[(y * w + x) as usize])
    }

    /// Texture chứa ảnh. `Rgba32Float` chứa thẳng giá trị tuyến tính của tham chiếu, nên bỏ sai số giải mã sRGB của
    /// adapter khỏi phép so.
    pub(in crate::gpu) fn upload(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> wgpu::Texture {
        let float = format == wgpu::TextureFormat::Rgba32Float;
        let bytes = if float {
            let linear = self.codes.iter().flat_map(|c| layer_ref::load(*c));
            linear.flat_map(|v| (v as f32).to_le_bytes()).collect()
        } else {
            self.codes.concat()
        };
        let size = wgpu::Extent3d {
            width: self.size.0,
            height: self.size.1,
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("compose test image"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        queue.write_texture(
            texture.as_image_copy(),
            &bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(if float { 16 } else { 4 } * self.size.0),
                rows_per_image: None,
            },
            size,
        );
        texture
    }
}

/// Một lệnh vẽ của test.
pub(in crate::gpu) struct Draw<'a> {
    /// Pipeline 1 mẫu.
    pub(in crate::gpu) pipeline: &'a wgpu::RenderPipeline,
    /// Bố trí nhóm 0 và 1 của nó.
    pub(in crate::gpu) layouts: &'a [wgpu::BindGroupLayout; 2],
    /// Byte của uniform.
    pub(in crate::gpu) params: &'a [u8],
    /// Ảnh vào và binding của nó trong nhóm 1.
    pub(in crate::gpu) images: &'a [(u32, &'a Image)],
    /// Định dạng của ảnh vào.
    pub(in crate::gpu) input: wgpu::TextureFormat,
    /// Định dạng của đích (4 byte mỗi pixel).
    pub(in crate::gpu) target: wgpu::TextureFormat,
}

impl Draw<'_> {
    /// Vẽ phủ cả đích đang chứa `root` (rộng bội của 64 px: hàng là bội của 256 byte, không cần đệm khi đọc ngược), đọc ngược mã.
    pub(in crate::gpu) fn over(
        &self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        root: &Image,
    ) -> Vec<Code> {
        let view = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
        let views: Vec<_> = self
            .images
            .iter()
            .map(|(binding, image)| (*binding, view(&image.upload(device, queue, self.input))))
            .collect();
        self.over_views((device, queue), root, &views)
    }

    /// Như [`Self::over`] với ảnh vào là texture có sẵn (bỏ qua `images`, `input`).
    pub(in crate::gpu) fn over_views(
        &self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        root: &Image,
        views: &[(u32, wgpu::TextureView)],
    ) -> Vec<Code> {
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("compose test params"),
            size: self.params.len() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&uniform, 0, self.params);
        let params_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layouts[0],
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        let entries: Vec<_> = views
            .iter()
            .map(|(binding, view)| wgpu::BindGroupEntry {
                binding: *binding,
                resource: wgpu::BindingResource::TextureView(view),
            })
            .collect();
        let image_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layouts[1],
            entries: &entries,
        });
        over((device, queue), root, self.target, |pass| {
            pass.set_pipeline(self.pipeline);
            pass.set_bind_group(0, &params_group, &[0]);
            pass.set_bind_group(1, &image_group, &[]);
            pass.draw(0..3, 0..1);
        })
    }
}

/// Vẽ `draw` lên đích định dạng `format` đang chứa `root` (rộng bội của 64 px, không cần đệm khi đọc ngược), đọc
/// ngược mã.
pub(in crate::gpu) fn over(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    root: &Image,
    format: wgpu::TextureFormat,
    draw: impl FnOnce(&mut wgpu::RenderPass<'_>),
) -> Vec<Code> {
    let target = root.upload(device, queue, format);
    let view = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
    let (width, height) = root.size;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("compose test readback"),
        size: u64::from(4 * width * height),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("compose test"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view(&target),
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        draw(&mut pass);
    }
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * width),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([encoder.finish()]);
    readback
        .slice(..)
        .map_async(wgpu::MapMode::Read, |r| r.expect("map"));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    let view = readback.slice(..).get_mapped_range().expect("mapped");
    view.as_chunks::<4>().0.to_vec()
}
