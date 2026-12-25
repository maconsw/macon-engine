//! Đầu ra cho bề mặt `PostMultiplied` (ADR 0015 QĐ-8, "Surface — alpha mode"): trình ghép tự nhân alpha nên
//! bề mặt phải chứa alpha THẲNG, còn mọi pipeline ghi premultiplied tuyến tính. Khung được vẽ vào một đích
//! trung gian cỡ bề mặt, cùng định dạng (pipeline dựng cho định dạng đó), rồi pass cuối (`unpremultiply.wgsl`)
//! chia RGB cho alpha trong không gian tuyến tính khi chép lên bề mặt. Chỉ bề mặt `PostMultiplied` dùng
//! module này; mode khác vẽ thẳng lên bề mặt như trước.
//!
//! Định dạng surface (`view_formats` sRGB, pass mã hoá cho định dạng không có biến thể sRGB) thuộc T-surface,
//! không ở đây: với bề mặt không phải sRGB, phép chia vẫn đúng trên giá trị tuyến tính nhưng không được mã
//! hoá, như đường vẽ thẳng hôm nay.
//!
//! Vòng đời đích trung gian (bảng trạng thái ở `changes/WP-ALPHA.md` mục 3): giữ nhiều nhất MỘT texture.
//! Bề mặt đổi cỡ thì thả ngay (`resized`); khung cần cỡ khác thì thả cái cũ TRƯỚC, kiểm trần cứng
//! `ResourceBudget` rồi mới tạo (`staging`), nên đỉnh do handle giữ là `max(a, b)`, không phải `a + b`.
//! `Accounting::staging_bytes` luôn bằng byte của texture đang giữ: chỉ hai chỗ đó đổi cả hai cùng lúc,
//! cộng `settle` sau error scope của khung: texture TẠO trong một scope báo lỗi bị thả ngay (wgpu trả handle
//! cả khi `create_texture` lỗi, nên không giữ lại để dùng ở khung sau).
//! Texture cũ mà khung đã submit còn đọc vẫn sống trong wgpu tới khi submission đó xong (wgpu-core giữ
//! tham chiếu của mọi tài nguyên submission dùng), nên thả handle sớm là an toàn; byte VRAM thật của nó trả
//! lúc đó, như pool viewport (ADR 0015 QĐ-5, phương án lùi khi chưa có `pending_release`).
//!
//! `Msaa::X4` (WP-MSAA 3.6): pass vẽ resolve vào đích trung gian (màu nhân trước), nên trung bình các mẫu lấy trên màu
//! nhân trước; pass chia alpha vẫn 1 mẫu. Trước khi từ chối đích trung gian vì trần cứng, attachment nhiều mẫu rảnh
//! của khung trước được thả (3.7), như trước khi tạo texture của ứng dụng.

use super::context::Gpu;
use super::targets::output_format;
use crate::display_list::DisplayList;
use crate::error::Error;
use crate::geometry::Color;
use crate::resource::Accounting;
use crate::runtime::loop_state::Refusal;
use crate::text::TextSystem;

/// Pass chia alpha cộng đích trung gian (tạo lười, thả khi bề mặt đổi cỡ).
pub(super) struct PostMultipliedOutput {
    format: wgpu::TextureFormat,
    /// Byte mỗi pixel THẬT của `format` (`output_format`, WP-MSAA 7.1): không bao giờ đoán.
    bytes_per_pixel: u64,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    /// Đích trung gian đang giữ (texture và view của nó), nhiều nhất một.
    staging: Option<(wgpu::Texture, wgpu::TextureView)>,
    /// `staging` được tạo trong error scope của khung đang chạy và chưa được `settle` xác nhận.
    unconfirmed: bool,
    /// Móc chỉ-test: đỉnh byte đích trung gian cùng do handle giữ, đo ngay trước mỗi lần cấp phát (byte
    /// đang giữ + byte sắp tạo), và số lần cấp phát. Bản phát hành không có hai trường này.
    #[cfg(test)]
    pub(super) peak_bytes: u64,
    #[cfg(test)]
    pub(super) created: u64,
}

/// Byte mỗi pixel của đích trung gian định dạng `format`: cùng hàm với byte của mọi target của bộ vẽ
/// (`output_format`, WP-MSAA 7.1). Định dạng không có số byte mỗi pixel là `Error::Surface` nêu tên định dạng, không
/// lùi về một số đoán.
pub(super) fn staging_bytes_per_pixel(format: wgpu::TextureFormat) -> Result<u64, Error> {
    Ok(output_format(format)?.bytes_per_pixel())
}

/// Byte của một đích trung gian `size`, `bytes_per_pixel` byte mỗi pixel (bão hoà, không tràn).
fn staging_bytes(bytes_per_pixel: u64, size: (u32, u32)) -> u64 {
    u64::from(size.0)
        .saturating_mul(u64::from(size.1))
        .saturating_mul(bytes_per_pixel)
}

impl PostMultipliedOutput {
    /// Pipeline của pass cuối cho bề mặt định dạng `format` (đích trung gian cùng định dạng). `Error::Surface` nếu
    /// `format` không có số byte mỗi pixel (`staging_bytes_per_pixel`), trước khi tạo đối tượng GPU nào.
    pub(super) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Result<Self, Error> {
        let bytes_per_pixel = staging_bytes_per_pixel(format)?;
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
        Ok(Self {
            format,
            bytes_per_pixel,
            pipeline,
            layout,
            staging: None,
            unconfirmed: false,
            #[cfg(test)]
            peak_bytes: 0,
            #[cfg(test)]
            created: 0,
        })
    }

    /// Byte THỰC của đích trung gian đang giữ, cỡ đọc từ chính texture (không từ sổ); 0 nếu không có. Texture luôn
    /// có định dạng `format` (`staging`), nên byte mỗi pixel là của `format`.
    pub(super) fn held_bytes(&self) -> u64 {
        self.staging.as_ref().map_or(0, |(texture, _)| {
            debug_assert_eq!(
                texture.format(),
                self.format,
                "đích trung gian khác định dạng"
            );
            staging_bytes(self.bytes_per_pixel, (texture.width(), texture.height()))
        })
    }

    /// Bề mặt vừa được cấu hình cỡ `size` (`Renderer::apply_config`): đích trung gian khác cỡ không còn dùng
    /// được, thả NGAY (khung kế tiếp tạo cỡ mới sau khi kiểm trần). Cùng cỡ (cấu hình lại sau lỗi) thì giữ:
    /// cái còn giữ lúc này đã qua một scope không lỗi (cái tạo trong scope lỗi đã bị `settle` thả).
    pub(super) fn resized(&mut self, size: (u32, u32), acct: &mut Accounting) {
        if self
            .staging
            .as_ref()
            .is_some_and(|(texture, _)| (texture.width(), texture.height()) != size)
        {
            self.release(acct);
        }
    }

    /// Error scope của khung vừa pop (`Renderer::render`, ngay sau `with_frame_scopes`). Scope báo lỗi (hết bộ
    /// nhớ, validation) thì đích trung gian TẠO trong khung đó có thể không dùng được (wgpu trả handle cả khi
    /// `create_texture` lỗi; lỗi cũng có thể ở chỗ khác, không phân biệt được): thả ngay cùng byte trong sổ,
    /// khung sau (kể cả cùng cỡ) tạo lại sau khi kiểm trần. Đích trung gian có từ trước khung (đã qua một
    /// scope không lỗi) thì giữ. Scope không lỗi: xác nhận cái vừa tạo.
    pub(super) fn settle(&mut self, scope_failed: bool, acct: &mut Accounting) {
        if scope_failed && self.unconfirmed {
            self.release(acct);
        }
        self.unconfirmed = false;
    }

    /// Thả đích trung gian và byte của nó trong sổ, cùng lúc.
    fn release(&mut self, acct: &mut Accounting) {
        self.staging = None;
        self.unconfirmed = false;
        acct.staging_bytes = 0;
    }

    /// View của đích trung gian cỡ `size` để vẽ khung vào. Cùng cỡ thì dùng lại; khác cỡ thì thả cái cũ
    /// TRƯỚC, rồi kiểm trần cứng `ResourceBudget` (phần giữ cố định cộng byte mới), rồi mới tạo. Không vừa mà pool
    /// có ô rảnh của khung trước: thả từng bậc rồi kiểm lại (attachment nhiều mẫu, rồi texture viewport,
    /// `TargetPool::release_next_idle`; sau cùng là `R`), vì từ chối ở đây là bỏ cả khung. Vẫn không vừa thì hẹn trả
    /// byte của texture đã huỷ (`TextureStore::submit_release`) và kiểm lần cuối: byte hẹn từ lần thử trước có thể vừa
    /// về (issue #281). `None` nếu vẫn không vừa trần: không cấp phát gì; lần thử sau có thể vừa.
    pub(super) fn staging(&mut self, gpu: &mut Gpu, size: (u32, u32)) -> Option<wgpu::TextureView> {
        if let Some((texture, view)) = &self.staging
            && (texture.width(), texture.height()) == size
        {
            return Some(view.clone());
        }
        self.release(&mut gpu.acct);
        let bytes = staging_bytes(self.bytes_per_pixel, size);
        let over = |gpu: &Gpu| {
            gpu.acct
                .gpu_over_budget(gpu.gpu_bytes_held().saturating_add(bytes))
        };
        // Ngoài khung (trước `draw`): không ô nào bị pin, nên mọi ô rảnh đều thả được.
        while over(gpu) && gpu.release_next_idle() > 0 {}
        // `R` nhường chỗ sau chúng (ADR 0015 QĐ-4): nó là tối ưu, không được làm khung bị từ chối.
        if over(gpu) && (!gpu.yield_scene() || over(gpu)) {
            gpu.textures.submit_release(&gpu.core.queue);
            gpu.quads.submit_release(&gpu.core.queue);
            #[cfg(test)]
            gpu.meshes.submit_release(&gpu.core.queue);
            if over(gpu) {
                return None;
            }
        }
        #[cfg(test)]
        {
            self.peak_bytes = self.peak_bytes.max(self.held_bytes().saturating_add(bytes));
            self.created += 1;
        }
        let mut usage =
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        if gpu.retained.enabled() {
            usage |= wgpu::TextureUsages::COPY_DST;
        }
        let texture = gpu.core.device.create_texture(&wgpu::TextureDescriptor {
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
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.staging = Some((texture, view.clone()));
        self.unconfirmed = true;
        gpu.acct.staging_bytes = bytes;
        debug_assert_eq!(gpu.acct.staging_bytes, self.held_bytes(), "sổ lệch texture");
        Some(view)
    }

    /// Khung cỡ `size` vừa bị từ chối (`draw` trả `None`) vì sao. `ForGood` là lỗi cứng: vẫn không vừa trần kể cả khi byte
    /// của texture đã huỷ về hết. `WaitsForGpu` là chỉ chờ GPU: `staging` đã gửi mốc cho các byte đó nên chúng sẽ về, và lần chờ không
    /// được tính vào giới hạn lỗi liên tiếp làm vòng `Continuous` dừng (issue #281).
    pub(super) fn refusal(&self, gpu: &Gpu, size: (u32, u32)) -> Refusal {
        let pending = gpu.textures.pending_release();
        #[cfg(test)]
        let pending = pending.saturating_add(gpu.meshes.pending_release());
        let held = gpu.gpu_bytes_held().saturating_sub(pending);
        let bytes = staging_bytes(self.bytes_per_pixel, size);
        if gpu.acct.gpu_over_budget(held.saturating_add(bytes)) {
            Refusal::ForGood
        } else {
            Refusal::WaitsForGpu
        }
    }

    /// Một khung lên texture bề mặt `target` cỡ `size`: vẽ `list` (premultiplied) vào đích trung gian cùng
    /// cỡ, rồi pass cuối chia alpha lên `target`, cả hai trong encoder của khung. Trả `Some(overflowed)` như
    /// `Gpu::draw`; `None` nếu đích trung gian không vừa trần cứng (không vẽ, không cấp phát, không mở khung).
    /// Người gọi submit khung (`Gpu::submit_frame`) trong error scope của khung rồi gọi `settle` với kết quả
    /// scope.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw(
        &mut self,
        gpu: &mut Gpu,
        target: &wgpu::TextureView,
        size: (u32, u32),
        color: Color,
        list: &DisplayList,
        text_system: Option<&mut TextSystem>,
        scale: f32,
        physical: (u32, u32),
    ) -> Option<bool> {
        let staging = self.staging(gpu, size)?;
        let (texture, _) = self.staging.as_ref()?;
        let overflowed =
            gpu.draw_to_surface(&staging, texture, color, list, text_system, scale, physical);
        // Pass cuối của cảnh: nhóm `Scene` (WP-RT1 3.7).
        let timed = gpu.next_timed_pass(super::plan::PassGroup::Scene);
        // Cùng encoder với các pass của khung (WP-RT1 3.6): người gọi submit một lần (`Gpu::submit_frame`).
        gpu.encode_in_frame(|gpu, encoder| {
            self.resolve(
                &gpu.core.device,
                encoder,
                &staging,
                target,
                gpu.pass_timestamps(timed),
            );
        });
        gpu.work.passes += 1;
        Some(overflowed)
    }

    /// Ghi vào `encoder` pass chép `source` (premultiplied tuyến tính) lên `target` (alpha thẳng), cùng kích
    /// thước; `draw` ghi nó vào encoder của khung, người gọi submit (`Gpu::submit_frame`). `timestamps`: chỗ ghi timestamp của profiler cho pass
    /// này (như mọi pass khác), `None` nếu không đo.
    pub(super) fn resolve(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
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
    }
}

/// Các hàm dựng cảnh, khung và đọc ảnh của `tests`, dùng lại ở `gpu::window_msaa_tests` (WP-MSAA b7) và
/// `gpu::window_fault_tests`. `tests` vẫn là `mod tests` riêng tư ở cuối tệp: các test quét mã (`gpu::non_test_lines`) dừng ở đó.
#[cfg(test)]
pub(super) use tests::{
    FORMAT, assert_straight_pixels, frame, frame_with, half_green, pass_table, read_rgba,
    rgba_bytes, software_device, surface_stand_in,
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Định dạng đại diện cho bề mặt `PostMultiplied` sRGB (đích trung gian cùng định dạng).
    pub(in crate::gpu) const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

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
        let output = PostMultipliedOutput::new(&device, FORMAT).expect("định dạng có số byte");
        let pixels = pass_table(&device, &queue, &output);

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

    /// Ảnh mà pass chia alpha của `output` cho từ đích trung gian 256x256 chứa MỌI cặp (mã, α): texel `(x, y)` =
    /// `(x, x, x, y)`, đọc về theo hàng (pixel `y · 256 + x`). Pass tính từng texel độc lập và từng kênh độc lập, nên
    /// đây là bảng tra đúng của nó trên adapter này: kênh RGB của texel nhân trước `(mã, α)` thành `bảng[α][mã]`.
    pub(in crate::gpu) fn pass_table(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        output: &PostMultipliedOutput,
    ) -> Vec<u8> {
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
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        output.resolve(device, &mut encoder, &source, &target_view, None);
        queue.submit([encoder.finish()]);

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
        buffer
            .slice(..)
            .get_mapped_range()
            .expect("mapped")
            .to_vec()
    }

    /// Thiết bị phần mềm; `None` (in `SKIPPED`) nếu máy không có adapter, trừ khi `MACON_REQUIRE_GPU`.
    pub(in crate::gpu) fn software_device() -> Option<(wgpu::Device, wgpu::Queue)> {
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
            return None;
        };
        Some(pollster::block_on(adapter.request_device(&Default::default())).expect("device"))
    }

    /// Texture `size`, định dạng `FORMAT`, đại diện cho texture của bề mặt `PostMultiplied` mà `Renderer` lấy
    /// mỗi khung (đích render của pass cuối; thêm `COPY_SRC` để đọc về).
    pub(in crate::gpu) fn surface_stand_in(
        device: &wgpu::Device,
        size: (u32, u32),
    ) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("post-multiplied surface stand-in"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    /// Đọc `texture` (định dạng `FORMAT`, `rộng × 4` chia hết 256 nên không có đệm hàng) về CPU.
    pub(in crate::gpu) fn read_rgba(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        texture: &wgpu::Texture,
    ) -> Vec<u8> {
        let row = texture.width() * 4;
        assert_eq!(
            row % wgpu::COPY_BYTES_PER_ROW_ALIGNMENT,
            0,
            "chọn cỡ không cần đệm"
        );
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: u64::from(row) * u64::from(texture.height()),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(texture.height()),
                },
            },
            texture.size(),
        );
        queue.submit([encoder.finish()]);
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, |r| r.expect("map"));
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        buffer
            .slice(..)
            .get_mapped_range()
            .expect("mapped")
            .to_vec()
    }

    /// Byte một ảnh RGBA 8 bit cỡ `size` (tính độc lập với `staging_bytes`).
    pub(in crate::gpu) fn rgba_bytes((w, h): (u32, u32)) -> u64 {
        u64::from(w) * u64::from(h) * 4
    }

    /// Một khung qua ĐÚNG đường `Renderer::render` dùng cho bề mặt `PostMultiplied`: `draw` trong
    /// `with_frame_scopes`, rồi `settle` với kết quả scope. Cảnh: nền xoá đỏ `α 0,5`, hình xanh lá `α 0,5` phủ
    /// nửa trái. `fail`: thêm vào scope, SAU `draw`, một lệnh lỗi validation THẬT của wgpu (texture rộng 0,
    /// như test của `scope.rs`), đại diện lỗi ở chỗ khác trong khung (cấu hình lại, lấy texture, vẽ). Texture
    /// đại diện bề mặt tạo NGOÀI scope, cỡ `size` kẹp vào `max_texture_dimension_2d` (để chỉ đích trung gian
    /// lỗi khi `size` vượt giới hạn). Trả kết quả `draw`, lỗi scope và texture đại diện bề mặt.
    pub(in crate::gpu) fn frame(
        device: &wgpu::Device,
        gpu: &mut Gpu,
        post: &mut PostMultipliedOutput,
        size: (u32, u32),
        fail: bool,
    ) -> (Option<bool>, crate::gpu::scope::ScopeErrors, wgpu::Texture) {
        let list = half_green(size);
        let clear = Color::new(1.0, 0.0, 0.0, 0.5);
        frame_with(device, gpu, post, size, &list, clear, 1.0, fail)
    }

    /// Cảnh của `frame`: hình xanh lá `α 0,5` phủ nửa trái của đích `size` (scale 1).
    pub(in crate::gpu) fn half_green((w, h): (u32, u32)) -> DisplayList {
        use crate::display_list::RectPrimitive;
        use crate::geometry::{Point, Rect, Size};
        let mut list = DisplayList::new();
        list.push_rect(RectPrimitive::new(
            Rect::new(Point::new(0.0, 0.0), Size::new(w as f32 / 2.0, h as f32)),
            Color::new(0.0, 1.0, 0.0, 0.5),
        ));
        list
    }

    /// Như `frame`, với cảnh `list`, nền xoá `clear` và `scale` cho trước. Sau scope gọi `surface::settle_frame`, đúng
    /// hàm của `Renderer::render` (đích trung gian và attachment nhiều mẫu vừa tạo trong scope lỗi).
    #[allow(clippy::too_many_arguments)]
    pub(in crate::gpu) fn frame_with(
        device: &wgpu::Device,
        gpu: &mut Gpu,
        post: &mut PostMultipliedOutput,
        size: (u32, u32),
        list: &DisplayList,
        clear: Color,
        scale: f32,
        fail: bool,
    ) -> (Option<bool>, crate::gpu::scope::ScopeErrors, wgpu::Texture) {
        let (w, h) = size;
        let max = device.limits().max_texture_dimension_2d;
        let target = surface_stand_in(device, (w.min(max), h.min(max)));
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let (drawn, errors) = crate::gpu::scope::with_frame_scopes(device, || {
            let drawn = post.draw(gpu, &view, size, clear, list, None, scale, size);
            // Như `Renderer::prepare_and_draw`: khung đã vẽ được submit một lần trong scope.
            if drawn.is_some() {
                gpu.submit_frame(&crate::time::Instant::now);
            }
            if fail {
                let _ = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("failing command"),
                    size: wgpu::Extent3d {
                        width: 0,
                        height: 4,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: FORMAT,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                });
            }
            drawn
        });
        crate::gpu::surface::settle_frame(
            gpu,
            Some(post),
            errors.out_of_memory || errors.validation.is_some(),
        );
        (drawn, errors, target)
    }

    /// Pixel đọc về từ `target` (cảnh của `frame`) là alpha THẲNG của mô hình: nền xoá đỏ `α 0,5` ⇒
    /// `(255, 0, 0, 127,5)`; hình xanh lá `α 0,5` trên nền đó ⇒ premultiplied tuyến tính `(0,25; 0,5; 0; 0,75)`,
    /// thẳng `(1/3; 2/3; 0)` ⇒ mã `(156,2; 213,2; 0)`, `α 191,25`. Dung sai 3 mã RGB (lượng tử hoá 8 bit của
    /// đích trung gian, khuếch đại `1/a` ≤ 2 lần, cộng làm tròn), 1 mã alpha; quên chia (premultiplied như
    /// trước) cho `(137, 188)` và `188`: lệch ≥ 19 mã.
    pub(in crate::gpu) fn assert_straight_pixels(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &wgpu::Texture,
        cell: &str,
    ) {
        let (w, h) = (target.width(), target.height());
        let pixels = read_rgba(device, queue, target);
        let pixel = |x: u32, y: u32| {
            let i = ((y * w + x) * 4) as usize;
            [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
        };
        for (probe, (x, y), want) in [
            (
                "xanh lá trên nền",
                (w / 4, h / 2),
                [model_enc(1.0 / 3.0), model_enc(2.0 / 3.0), 0.0, 191.25],
            ),
            ("nền", (3 * w / 4, h / 2), [255.0, 0.0, 0.0, 127.5]),
        ] {
            let got = pixel(x, y);
            for (i, tolerance) in [3.0, 3.0, 3.0, 1.0].into_iter().enumerate() {
                assert!(
                    (f64::from(got[i]) - want[i]).abs() <= tolerance,
                    "{cell}, {probe}: được {got:?}, mô hình {want:?}"
                );
            }
        }
    }

    /// Byte đích trung gian = MỘT ảnh cỡ bề mặt, theo định dạng (byte mỗi pixel từ `staging_bytes_per_pixel`). Tính
    /// tay: 1920 × 1080 × 4 = 8 294 400 B (7,91 MiB); `Rgba16Float` gấp đôi; tràn thì bão hoà.
    #[test]
    fn staging_is_one_surface_sized_image() {
        let bytes = |format| {
            staging_bytes(
                staging_bytes_per_pixel(format).expect("định dạng có số byte"),
                (1920, 1080),
            )
        };
        assert_eq!(bytes(FORMAT), 8_294_400);
        assert_eq!(bytes(wgpu::TextureFormat::Bgra8UnormSrgb), 8_294_400);
        assert_eq!(bytes(wgpu::TextureFormat::Rgba16Float), 16_588_800);
        assert_eq!(staging_bytes(4, (u32::MAX, u32::MAX)), u64::MAX);
    }

    /// Bảng trạng thái của đích trung gian (`changes/WP-ALPHA.md` mục 3), qua ĐÚNG các lời gọi mà `Renderer`
    /// dùng: `resized` (từ `apply_config`, chỉ khi bề mặt được cấu hình), `draw` (từ `prepare_and_draw`,
    /// trong `with_frame_scopes`) và `settle` (sau scope), lên texture đại diện bề mặt `PostMultiplied` cỡ
    /// từng bước (`frame`). Mỗi bước, sau `resized` và sau khung: sổ (`staging_bytes`) == byte thực của
    /// texture đang giữ; đổi cỡ thả NGAY (0); số lần cấp phát đúng; đỉnh do handle giữ là cỡ lớn nhất đã tạo,
    /// không bao giờ `a + b`; phần giữ cố định = phần trước khung + đúng một ảnh; pixel đọc về là alpha THẲNG
    /// của mô hình ở mọi cỡ (`assert_straight_pixels`). Không có ở đây: `Surface::configure`,
    /// `get_current_texture`, `present` (cần cửa sổ thật).
    #[test]
    fn staging_lifecycle_through_the_frame_path_keeps_the_ledger_equal_to_held_bytes() {
        let _gpu = crate::gpu::test_gpu();
        let Some((device, queue)) = software_device() else {
            return;
        };
        let mut gpu = Gpu::new(device.clone(), queue.clone(), FORMAT).expect("bộ vẽ");
        gpu.attach_memory(&crate::memory::MemoryLedger::new())
            .expect("ledger");
        let mut post = PostMultipliedOutput::new(&device, FORMAT).expect("định dạng có số byte");
        let fixed = gpu.gpu_bytes_held();
        assert_eq!((post.held_bytes(), gpu.acct.staging_bytes), (0, 0));
        let (a, b, c) = ((128, 96), (64, 48), (192, 144));
        // (ô của bảng, cỡ bề mặt, `Renderer` có gọi `apply_config` không, số cấp phát sau khung, đỉnh)
        let steps = [
            ("Vắng: tạo lần đầu", a, true, 1, rgba_bytes(a)),
            ("Có(a): vẽ cùng cỡ", a, false, 1, rgba_bytes(a)),
            ("Có(a): lớn -> nhỏ", b, true, 2, rgba_bytes(a)),
            ("Có(b): nhỏ -> lớn", c, true, 3, rgba_bytes(c)),
            (
                "Có(c): mất bề mặt, cấu hình lại cùng config",
                c,
                false,
                3,
                rgba_bytes(c),
            ),
            (
                "Có(c): cấu hình lại cùng cỡ sau lỗi scope",
                c,
                true,
                3,
                rgba_bytes(c),
            ),
            // Phòng thủ: `Renderer` luôn cấu hình trước khi texture bề mặt đổi cỡ, nhưng nếu khung đến với cỡ
            // khác thì `staging` vẫn thả cái cũ TRƯỚC khi tạo (đỉnh vẫn là `c`, không phải `c + b`).
            (
                "Có(c): khung cỡ b không qua apply_config",
                b,
                false,
                4,
                rgba_bytes(c),
            ),
        ];
        for (cell, size, configured, created, peak) in steps {
            let held_before = post.held_bytes();
            if configured {
                post.resized(size, &mut gpu.acct);
                let kept = if held_before == rgba_bytes(size) {
                    held_before
                } else {
                    0
                };
                assert_eq!(post.held_bytes(), kept, "{cell}: sau resized");
                assert_eq!(gpu.acct.staging_bytes, kept, "{cell}: sổ sau resized");
            }
            let (drawn, errors, target) = frame(&device, &mut gpu, &mut post, size, false);
            assert_eq!(drawn, Some(false), "{cell}");
            assert_eq!(errors, Default::default(), "{cell}");
            assert_eq!(post.held_bytes(), rgba_bytes(size), "{cell}: byte thực");
            assert_eq!(gpu.acct.staging_bytes, post.held_bytes(), "{cell}: sổ");
            assert_eq!(gpu.gpu_bytes_held(), fixed + rgba_bytes(size), "{cell}");
            assert_eq!(post.created, created, "{cell}: số cấp phát");
            assert_eq!(post.peak_bytes, peak, "{cell}: đỉnh");
            assert_straight_pixels(&device, &queue, &target, cell);
        }
        // Mode khác `PostMultiplied` không có `PostMultipliedOutput` nên sổ luôn 0 (chỉ module này ghi nó).
        assert_eq!(crate::resource::Accounting::default().staging_bytes, 0);
    }

    /// Ô "scope thất bại" của bảng (`changes/WP-ALPHA.md` mục 3.1, vòng Codex r3) qua cùng đường với `L`:
    /// `resized` khi `Renderer` cấu hình (scope lỗi ⇒ `configured` về `None` ⇒ khung sau LUÔN qua
    /// `apply_config`), rồi `frame` (`draw` trong scope, `settle`). Lỗi scope là lỗi validation THẬT của wgpu:
    /// đích trung gian rộng `max_texture_dimension_2d + 1` (chính `create_texture` của nó lỗi; thông điệp
    /// mang nhãn của nó), hoặc một lệnh lỗi khác trong khung (`fail`). Mỗi bước kiểm: scope lỗi đúng như ô;
    /// byte thực giữ, sổ (`staging_bytes`) và phần giữ cố định bằng nhau và đúng ô; số lần cấp phát. Đích
    /// trung gian TẠO trong khung lỗi bị thả (0) và khung sau cùng cỡ TẠO LẠI (+1 cấp phát) rồi vẽ đúng pixel;
    /// đích trung gian có từ khung trước (cùng cỡ) thì giữ, không cấp phát lại. Đột biến "giữ đích trung gian
    /// tạo trong scope lỗi" đỏ ở bước 1 (byte thực `4 × (giới hạn + 1)` ≠ 0); "thả cả cái có từ trước" đỏ ở
    /// "Có(b) cùng cỡ, scope lỗi".
    #[test]
    fn staging_created_in_a_failed_scope_is_released_and_recreated() {
        let _gpu = crate::gpu::test_gpu();
        let Some((device, queue)) = software_device() else {
            return;
        };
        let mut gpu = Gpu::new(device.clone(), queue.clone(), FORMAT).expect("bộ vẽ");
        let mut post = PostMultipliedOutput::new(&device, FORMAT).expect("định dạng có số byte");
        let fixed = gpu.gpu_bytes_held();
        let over = (device.limits().max_texture_dimension_2d + 1, 1);
        let (a, b) = ((128, 96), (64, 48));
        // (ô, cỡ, `Renderer` gọi `apply_config`, thêm lệnh lỗi vào scope, scope lỗi, số cấp phát sau khung,
        // cỡ đích trung gian giữ sau khung)
        let steps = [
            (
                "Vắng, scope lỗi (đích trung gian vượt giới hạn): lần đầu",
                over,
                true,
                false,
                true,
                1,
                None,
            ),
            (
                "sau lỗi lần đầu: thử lại cùng cỡ vượt giới hạn",
                over,
                true,
                false,
                true,
                2,
                None,
            ),
            (
                "Vắng, scope lỗi (lệnh khác): lần đầu",
                a,
                true,
                true,
                true,
                3,
                None,
            ),
            (
                "sau lỗi lần đầu: thử lại cùng cỡ a",
                a,
                true,
                false,
                false,
                4,
                Some(a),
            ),
            (
                "Có(a) -> b lớn -> nhỏ, scope lỗi",
                b,
                true,
                true,
                true,
                5,
                None,
            ),
            (
                "sau lỗi lớn -> nhỏ: thử lại cùng cỡ b",
                b,
                true,
                false,
                false,
                6,
                Some(b),
            ),
            ("Có(b) cùng cỡ, scope lỗi", b, false, true, true, 6, Some(b)),
            (
                "sau lỗi cùng cỡ: cấu hình lại cùng cỡ b",
                b,
                true,
                false,
                false,
                6,
                Some(b),
            ),
        ];
        for (cell, size, configured, fail, failed, created, held) in steps {
            if configured {
                post.resized(size, &mut gpu.acct);
                assert_eq!(
                    gpu.acct.staging_bytes,
                    post.held_bytes(),
                    "{cell}: sổ sau resized"
                );
            }
            let (drawn, errors, target) = frame(&device, &mut gpu, &mut post, size, fail);
            assert!(drawn.is_some(), "{cell}: trần mặc định không từ chối");
            let scope_failed = errors.out_of_memory || errors.validation.is_some();
            assert_eq!(scope_failed, failed, "{cell}: {errors:?}");
            if size == over {
                let message = errors.validation.as_deref().unwrap_or_default();
                assert!(
                    message.contains("post-multiplied staging"),
                    "{cell}: lỗi đầu tiên phải là của đích trung gian: {message}"
                );
            }
            let held = held.map_or(0, rgba_bytes);
            assert_eq!(post.held_bytes(), held, "{cell}: byte thực");
            assert_eq!(gpu.acct.staging_bytes, held, "{cell}: sổ");
            assert_eq!(gpu.gpu_bytes_held(), fixed + held, "{cell}: phần giữ");
            assert_eq!(post.created, created, "{cell}: số cấp phát");
            if !failed {
                assert_straight_pixels(&device, &queue, &target, cell);
            }
        }
    }

    /// WP-RT1 3.6 (đường cửa sổ `PostMultiplied`): vẽ khung vào đích trung gian và pass chia alpha nằm trong MỘT
    /// encoder, gửi bằng MỘT submit (`Gpu::submit_frame`, như `Renderer::prepare_and_draw`); `passes` = pass
    /// chính + pass chia alpha. Trước b3 pass chia alpha có submit riêng (2). Ảnh vẫn là alpha thẳng của mô hình.
    #[test]
    fn post_multiplied_frame_is_one_submit() {
        let _gpu = crate::gpu::test_gpu();
        let Some((device, queue)) = software_device() else {
            return;
        };
        let mut gpu = Gpu::new(device.clone(), queue.clone(), FORMAT).expect("bộ vẽ");
        let mut post = PostMultipliedOutput::new(&device, FORMAT).expect("định dạng có số byte");
        for attempt in 1..=2 {
            gpu.begin_attempt(attempt, crate::profile::ProfileLevel::Counters);
            let (drawn, errors, target) = frame(&device, &mut gpu, &mut post, (128, 96), false);
            let work = gpu.end_attempt();
            assert_eq!(drawn, Some(false));
            assert_eq!(errors, Default::default());
            println!(
                "MEASURED rt1 submits path=window_post_multiplied attempt={attempt} submits={} passes={}",
                work.submits, work.passes
            );
            assert_eq!(work.submits, 1, "lần thử {attempt}: một submit");
            assert_eq!(work.passes, 2, "lần thử {attempt}: pass chính + chia alpha");
            assert_straight_pixels(&device, &queue, &target, "một submit");
        }
    }

    /// Trần cứng `ResourceBudget` kiểm TRƯỚC khi cấp phát, với phần giữ cố định đã TRỪ đích trung gian cũ
    /// (thả trước): thiếu 1 byte thì từ chối, không cấp phát, sổ 0; vừa đúng trần thì tạo. Đổi cỡ `a -> c`
    /// với trần chỉ đủ `c` (thiếu `a` byte so với `a + c`) vẫn vừa: đỉnh là `max(a, c)`. Đổi cỡ bị từ chối
    /// không để lại byte cũ trong sổ.
    #[test]
    fn staging_over_the_hard_cap_is_refused_before_any_allocation() {
        use crate::resource::ResourceBudget;
        let _gpu = crate::gpu::test_gpu();
        let Some((device, queue)) = software_device() else {
            return;
        };
        let mut gpu = Gpu::new(device.clone(), queue, FORMAT).expect("bộ vẽ");
        let mut post = PostMultipliedOutput::new(&device, FORMAT).expect("định dạng có số byte");
        let fixed = gpu.gpu_bytes_held();
        let list = DisplayList::new();
        let (a, c) = ((128, 96), (192, 144));
        let frame = |gpu: &mut Gpu, post: &mut PostMultipliedOutput, size: (u32, u32), max_gpu| {
            gpu.acct.budget = ResourceBudget::new(max_gpu, u64::MAX);
            post.resized(size, &mut gpu.acct);
            let target = surface_stand_in(&device, size);
            let view = target.create_view(&wgpu::TextureViewDescriptor::default());
            let (drawn, errors) = crate::gpu::scope::with_frame_scopes(&device, || {
                let clear = Color::new(0.0, 0.0, 0.0, 0.0);
                let drawn = post.draw(gpu, &view, size, clear, &list, None, 1.0, size);
                if drawn.is_some() {
                    gpu.submit_frame(&crate::time::Instant::now);
                }
                drawn
            });
            assert_eq!(errors, Default::default());
            post.settle(false, &mut gpu.acct);
            assert_eq!(gpu.acct.staging_bytes, post.held_bytes(), "sổ == byte thực");
            drawn
        };
        let cases = [
            (
                "Vắng, thiếu 1 byte",
                a,
                fixed + rgba_bytes(a) - 1,
                None,
                0,
                (0, 0),
            ),
            (
                "Vắng, vừa đúng trần",
                a,
                fixed + rgba_bytes(a),
                Some(false),
                1,
                a,
            ),
            (
                "Có(a) -> c, trần đủ c",
                c,
                fixed + rgba_bytes(c),
                Some(false),
                2,
                c,
            ),
            (
                "Có(c) -> a, thiếu 1 byte",
                a,
                fixed + rgba_bytes(a) - 1,
                None,
                2,
                (0, 0),
            ),
        ];
        for (cell, size, max_gpu, want, created, held) in cases {
            let drawn = frame(&mut gpu, &mut post, size, max_gpu);
            assert_eq!(drawn, want, "{cell}");
            assert_eq!(post.created, created, "{cell}: số cấp phát");
            assert_eq!(post.held_bytes(), rgba_bytes(held), "{cell}: byte thực");
        }
        assert_eq!(post.peak_bytes, rgba_bytes(c), "đỉnh = max(a, c)");
    }
}
