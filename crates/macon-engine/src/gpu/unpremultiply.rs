//! Đầu ra cho bề mặt `PostMultiplied` (ADR 0015 QĐ-8, "Surface — alpha mode"): trình ghép tự nhân alpha nên
//! bề mặt phải chứa alpha THẲNG, còn mọi pipeline ghi premultiplied tuyến tính. Khung được vẽ vào một đích
//! trung gian cỡ bề mặt, cùng định dạng (pipeline dựng cho định dạng đó), rồi pass cuối (`unpremultiply.wgsl`)
//! chia RGB cho alpha trong không gian tuyến tính khi chép lên bề mặt. Chỉ bề mặt `PostMultiplied` dùng
//! module này; mode khác vẽ thẳng lên bề mặt như trước.
//!
//! Định dạng surface (`view_formats` sRGB, pass mã hoá cho định dạng không có biến thể sRGB) thuộc T-surface,
//! không ở đây: với bề mặt không phải sRGB, phép chia vẫn đúng trên giá trị tuyến tính nhưng không được mã
//! hoá, như đường vẽ thẳng hôm nay.

/// Pass chia alpha cộng đích trung gian (tạo lười, tạo lại khi bề mặt đổi cỡ).
pub(super) struct PostMultipliedOutput {
    format: wgpu::TextureFormat,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    /// Đích trung gian hiện có: view và kích thước.
    staging: Option<(wgpu::TextureView, (u32, u32))>,
}

impl PostMultipliedOutput {
    /// Pipeline của pass cuối cho bề mặt định dạng `format` (đích trung gian cùng định dạng).
    pub(super) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("unpremultiply"),
            source: wgpu::ShaderSource::Wgsl(include_str!("unpremultiply.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("unpremultiply"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("unpremultiply"),
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("unpremultiply"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                // Không trộn: pass ghi đè từng pixel của bề mặt.
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            format,
            pipeline,
            layout,
            staging: None,
        }
    }

    /// View của đích trung gian cỡ `size` để vẽ khung vào (tạo mới nếu chưa có hoặc khác cỡ).
    pub(super) fn staging(&mut self, device: &wgpu::Device, size: (u32, u32)) -> wgpu::TextureView {
        if let Some((view, current)) = &self.staging
            && *current == size
        {
            return view.clone();
        }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("post-multiplied staging"),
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
        self.staging = Some((view.clone(), size));
        view
    }

    /// Chép `source` (premultiplied tuyến tính) lên `target` (alpha thẳng), cùng kích thước, và submit.
    /// `timestamps`: chỗ ghi timestamp của profiler cho pass này (như mọi pass khác), `None` nếu không đo.
    pub(super) fn resolve(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        source: &wgpu::TextureView,
        target: &wgpu::TextureView,
        timestamps: Option<wgpu::RenderPassTimestampWrites<'_>>,
    ) {
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("unpremultiply"),
            layout: &self.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(source),
            }],
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("unpremultiply"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                timestamp_writes: timestamps,
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        queue.submit([encoder.finish()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Định dạng đại diện cho bề mặt `PostMultiplied` sRGB (đích trung gian cùng định dạng).
    const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

    /// Mô hình ĐỘC LẬP (f64, IEC 61966-2-1): giải mã sRGB của mã thực `code` (thang 0..255).
    fn model_lin(code: f64) -> f64 {
        let c = code.clamp(0.0, 255.0) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }

    /// Mô hình độc lập: mã sRGB THỰC (chưa làm tròn) của giá trị tuyến tính `l` (kẹp vào `[0, 1]`).
    fn model_enc(l: f64) -> f64 {
        let l = l.clamp(0.0, 1.0);
        255.0
            * if l <= 0.003_130_8 {
                l * 12.92
            } else {
                1.055 * l.powf(1.0 / 2.4) - 0.055
            }
    }

    /// Mã thực mà QĐ-8 đòi cho kênh premultiplied `code` với alpha `alpha > 0`: giải mã → chia `a` trong
    /// tuyến tính (kẹp 1) → mã hoá.
    fn model_straight(code: f64, alpha: u8) -> f64 {
        model_enc(model_lin(code) / (f64::from(alpha) / 255.0))
    }

    /// Dải chấp nhận cho kênh `code` ở alpha `alpha > 0`: mô hình với đầu vào lệch tới nửa mã (chuyển đổi sRGB
    /// của phần cứng không đúng tuyệt đối; phép chia khuếch đại sai số đó `1/a` lần), nới thêm 1 mã cho làm
    /// tròn và mã hoá ở đầu ra.
    fn model_band(code: u8, alpha: u8) -> (f64, f64) {
        let code = f64::from(code);
        (
            model_straight(code - 0.5, alpha) - 1.0,
            model_straight(code + 0.5, alpha) + 1.0,
        )
    }

    /// Đích trung gian 256x256 chứa MỌI cặp (mã, α): texel `(x, y)` = `(x, x, x, y)`, kể cả hàng `α = 0` với
    /// RGB khác 0 (không hợp lệ ở premultiplied, vẫn phải ra `(0, 0, 0, 0)`). Pass chép lên đích
    /// `Rgba8UnormSrgb` đại diện cho bề mặt `PostMultiplied`; đọc về và so mô hình từng pixel: RGB trong
    /// `model_band`, alpha khớp đúng. Giá trị tính tay: `(93, α 128)` ⇒ 128,6 (`lin(93)` = 0,10948, chia
    /// 0,50196 = 0,21810, `enc` = 128,6), dải `[126,9; 130,3]`; chia SAI không gian (mã/`a`) cho 185, không
    /// chia (premultiplied như trước) cho 93: cả hai ngoài dải. Lần chạy đầu (dung sai cố định 1 mã) đỏ ở
    /// `(3, α 1)`: llvmpipe cho 134, mô hình 132,4 (dải `[120,7; 143,1]`).
    #[test]
    fn post_multiplied_pass_divides_alpha_in_linear_space() {
        let _gpu = crate::gpu::test_gpu();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                force_fallback_adapter: true,
                ..Default::default()
            }))
        else {
            assert!(
                std::env::var_os("MACON_REQUIRE_GPU").is_none(),
                "MACON_REQUIRE_GPU set but no software adapter"
            );
            println!("SKIPPED: no software adapter");
            return;
        };
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).expect("device");
        let output = PostMultipliedOutput::new(&device, FORMAT);
        let texture = |label, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: 256,
                    height: 256,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        // Như đích trung gian (`staging`), thêm `COPY_DST` để nạp texel thử.
        let source_texture = texture(
            "staging stand-in",
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        let source = source_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let texels: Vec<u8> = (0..=255_u8)
            .flat_map(|alpha| (0..=255_u8).flat_map(move |code| [code, code, code, alpha]))
            .collect();
        queue.write_texture(
            source_texture.as_image_copy(),
            &texels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(256 * 4),
                rows_per_image: Some(256),
            },
            source_texture.size(),
        );
        let target = texture(
            "post-multiplied surface stand-in",
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        let target_view = target.create_view(&wgpu::TextureViewDescriptor::default());
        output.resolve(&device, &queue, &source, &target_view, None);

        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: 256 * 256 * 4,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(256 * 4),
                    rows_per_image: Some(256),
                },
            },
            target.size(),
        );
        queue.submit([encoder.finish()]);
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, |r| r.expect("map"));
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        let pixels = buffer
            .slice(..)
            .get_mapped_range()
            .expect("mapped")
            .to_vec();

        let (lo, hi) = model_band(93, 128);
        assert!((128.5..128.7).contains(&model_straight(93.0, 128)));
        assert!(lo > 93.0 && hi < 185.0, "dải phải loại hai hợp đồng sai");
        let (mut inexact, mut worst) = (0, 0.0_f64);
        for (i, got) in pixels.as_chunks::<4>().0.iter().enumerate() {
            let (code, alpha) = ((i % 256) as u8, (i / 256) as u8);
            if alpha == 0 {
                assert_eq!(*got, [0; 4], "mã {code}, α 0");
                continue;
            }
            let want = model_straight(f64::from(code), alpha);
            let (lo, hi) = model_band(code, alpha);
            for &c in &got[..3] {
                let c = f64::from(c);
                assert!(
                    (lo..=hi).contains(&c),
                    "mã {code}, α {alpha}: được {got:?}, mô hình {want:.2}, dải [{lo:.2}; {hi:.2}]"
                );
                inexact += usize::from(c != want.round());
                worst = worst.max((c - want).abs());
            }
            assert_eq!(got[3], alpha, "mã {code}, α {alpha}");
        }
        println!(
            "MEASURED post-multiplied pass: 65280 pixel alpha > 0, {inexact} kênh khác mô hình làm tròn, lệch tối đa {worst:.2} mã"
        );
    }
}
