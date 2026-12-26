//! Đưa `R` lên đích của khung (pass `Copy` của kế hoạch), và đường vẽ của cửa sổ có `R` (E-D4 bước 1, ADR 0017 QĐ-9.2).
//!
//! Đích nhận `copy_texture_to_texture` thì chép ([`takes_copy`]); không thì một pass blit 1:1, không trộn (`scene_blit.wgsl`).
//! Offscreen luôn chép. Bề mặt cửa sổ chỉ được wgpu bảo đảm `RENDER_ATTACHMENT`: canvas WebGPU luôn đi blit, vì wgpu không báo
//! `COPY_DST` cho nó. Bề mặt `PostMultiplied` nhận `R` ở đích trung gian của nó, rồi pass chia alpha chạy như khi vẽ thẳng.
//!
//! Cửa sổ có `R` khi cờ NỘI BỘ `WindowConfig::damage_rendering` bật (mặc định tắt, chưa có API công khai), hoặc khi khung có tấm
//! nền đọc cảnh (`gpu/scene_reads.rs`). Cờ tắt thì bề mặt không được cấu hình lại để xin `COPY_DST`: `R` lên bề mặt bằng blit.

use crate::display_list::DisplayList;
use crate::geometry::Color;
use crate::text::TextSystem;
use crate::time::Instant;

use super::context::Gpu;
use super::pipeline::{image_texture_layout, multisample, pipeline_layout};
use super::plan::PassGroup;
use super::scene_reads::scene_readers;

/// `usage` để cấu hình bề mặt của bộ vẽ có `R`: thêm `COPY_DST` khi bề mặt nhận (`supported`: capabilities). `post`: bề mặt
/// `PostMultiplied` chỉ nhận pass chia alpha, không nhận bản chép.
pub(super) fn surface_usage(supported: wgpu::TextureUsages, post: bool) -> wgpu::TextureUsages {
    let base = wgpu::TextureUsages::RENDER_ATTACHMENT;
    if post {
        base
    } else {
        base | (supported & wgpu::TextureUsages::COPY_DST)
    }
}

/// `output` nhận bản chép của `R` định dạng `format`: có `COPY_DST`, và định dạng chỉ khác nhau ở hậu tố sRGB.
fn takes_copy(output: &wgpu::Texture, format: wgpu::TextureFormat) -> bool {
    #[cfg(test)]
    if mutated(Mutation::AlwaysCopy) {
        return true;
    }
    output.usage().contains(wgpu::TextureUsages::COPY_DST)
        && output.format().remove_srgb_suffix() == format.remove_srgb_suffix()
}

/// Pipeline blit của một bộ vẽ.
pub(super) struct SceneOutput {
    format: wgpu::TextureFormat,
    /// Tạo lười ở lần blit đầu.
    kit: Option<BlitKit>,
    /// Số lần chép và số lần blit.
    #[cfg(test)]
    pub(super) outputs: (u64, u64),
}

struct BlitKit {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

impl SceneOutput {
    pub(super) fn new(format: wgpu::TextureFormat) -> Self {
        Self {
            format,
            kit: None,
            #[cfg(test)]
            outputs: (0, 0),
        }
    }

    /// Lượt vẽ vừa gặp lỗi GPU: pipeline có thể hỏng, lần blit sau tạo lại. Giữ nó thì mọi khung blit về sau đều lỗi.
    pub(super) fn distrust(&mut self) {
        #[cfg(test)]
        if mutated(Mutation::KeepBrokenBlit) {
            return;
        }
        self.kit = None;
    }
}

impl BlitKit {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = image_texture_layout(device);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("scene blit"),
            source: wgpu::ShaderSource::Wgsl(include_str!("scene_blit.wgsl").into()),
        });
        let samples = 1;
        // Lỗi tiêm: 3 mẫu không hợp lệ.
        #[cfg(test)]
        let samples = if super::frame_fault::hit(super::frame_fault::Stage::SceneBlit, device) {
            3
        } else {
            samples
        };
        let pipeline_layout = pipeline_layout(device, "scene blit", &[&layout], None);
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("scene blit"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_blit"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_blit"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: multisample(samples),
            multiview_mask: None,
            cache: None,
        });
        Self { pipeline, layout }
    }
}

impl Gpu {
    /// Vẽ khung lên `texture` (view `target`) của đường cửa sổ: texture của bề mặt, hoặc đích trung gian `PostMultiplied`. Cờ
    /// bật, khung có tấm nền đọc cảnh, hay `R` còn giữ sau tấm nền: qua máy trạng thái của `R`. Không thì đúng [`Gpu::draw`].
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_to_surface(
        &mut self,
        target: &wgpu::TextureView,
        texture: &wgpu::Texture,
        color: Color,
        list: &DisplayList,
        text_system: Option<&mut TextSystem>,
        scale: f32,
        physical: (u32, u32),
    ) -> bool {
        let enabled = self.retained.enabled();
        let reads = scene_readers(list, scale, physical) > 0;
        if !enabled && !reads && self.targets.scene_bytes() == 0 {
            return self.draw(target, color, list, text_system, scale, physical);
        }
        if !enabled {
            // Như `Gpu::draw`: phần thừa từ trước khung nhường chỗ ngay, gồm cả `R` mà không tấm nào đọc nữa.
            self.release_idle_over_budget();
            if !reads && self.acct.gpu_over_budget(self.gpu_bytes_held()) {
                self.yield_scene();
            }
        }
        self.draw_with_scene(
            target,
            texture,
            color,
            list,
            text_system,
            scale,
            physical,
            &Instant::now,
        )
    }

    /// Đầu lần thử của cửa sổ, TRƯỚC mọi đường trả sớm (ẩn, mất device, bề mặt hỏng, khung bị từ chối): sự kiện của `R`
    /// (`Gpu::scene_events`), và trạng thái của nó cho lần thử không vẽ. Cờ tắt và `R` Vắng: không làm gì.
    pub(super) fn begin_window_scene(&mut self) {
        #[cfg(test)]
        if mutated(Mutation::NoEarlyEvents) {
            return;
        }
        if self.retained.enabled() || self.retained.in_use() {
            self.scene_events();
            self.work.scene_target = self.retained.state();
            self.work.scene_target_bytes = self.targets.scene_bytes();
        }
    }

    /// Kết cục của lần thử đối với `R` của cửa sổ, sau error scope của khung (`surface::settle_frame`). Lần thử không vẽ
    /// (bề mặt mất, lỗi thời) không lỗi thì `R` giữ nguyên: nó không phụ thuộc swapchain (QĐ-9.1), và damage của lần thử đó
    /// còn nguyên cho khung sau. Cờ tắt và lần thử không dùng tới `R`: không làm gì.
    pub(super) fn settle_window_scene(&mut self, scope_failed: bool) {
        if self.retained.enabled() || self.retained.in_use() {
            let failed = scope_failed || self.textures.device_lost();
            #[cfg(test)]
            let failed = failed && !mutated(Mutation::IgnoreFailure);
            (self.work.scene_target, self.work.scene_target_bytes) = self.finish_scene(failed);
        }
    }

    /// Thả `R` để nhường chỗ cho đích trung gian `PostMultiplied` (ngoài khung, không ô nào bị pin). `false`: không có `R`.
    pub(super) fn yield_scene(&mut self) -> bool {
        #[cfg(test)]
        if mutated(Mutation::StagingKeepsScene) {
            return false;
        }
        if self.targets.scene_bytes() == 0 {
            return false;
        }
        super::admit::SceneHolder::shed_scene(&mut self.scene_hold());
        true
    }

    /// Đưa cả `R` lên `output` (view `target`, cùng cỡ) trong `encoder`: chép, hoặc blit khi `output` không nhận bản chép.
    pub(super) fn output_scene(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        output: &wgpu::Texture,
    ) {
        let format = self.scene_output.format;
        if takes_copy(output, format) {
            #[cfg(test)]
            {
                self.scene_output.outputs.0 += 1;
            }
            self.targets.copy_scene_to(encoder, output);
            return;
        }
        #[cfg(test)]
        {
            self.scene_output.outputs.1 += 1;
            if mutated(Mutation::NoBlit) {
                return;
            }
        }
        let timed = self.next_timed_pass(PassGroup::Scene);
        if self.scene_output.kit.is_none() {
            self.scene_output.kit = Some(BlitKit::new(&self.core.device, format));
        }
        let (Some(kit), Some(scene)) = (&self.scene_output.kit, self.targets.scene_view()) else {
            debug_assert!(false, "blit R khi R Vắng");
            return;
        };
        let group = self
            .core
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("scene blit"),
                layout: &kit.layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(scene),
                }],
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene blit"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                timestamp_writes: self.pass_timestamps(timed),
                ..Default::default()
            });
            pass.set_pipeline(&kit.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        self.work.passes += 1;
    }
}

/// Đột biến của đường cửa sổ có `R` (chỉ test, theo luồng): mỗi luật có một cái, `window_scene_tests` phải bắt được.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mutation {
    None,
    /// Chép cả khi đích không nhận.
    AlwaysCopy,
    /// Không đưa `R` lên đích khi phải blit.
    NoBlit,
    /// Không xử lý sự kiện của `R` trước các đường trả sớm.
    NoEarlyEvents,
    /// Khung lỗi vẫn để `R` Hợp lệ.
    IgnoreFailure,
    /// Đích trung gian bị từ chối thay vì `R` nhường chỗ.
    StagingKeepsScene,
    /// Giữ pipeline blit tạo trong một khung lỗi.
    KeepBrokenBlit,
}

#[cfg(test)]
thread_local! {
    pub(super) static MUTATION: std::cell::Cell<Mutation> =
        const { std::cell::Cell::new(Mutation::None) };
}

#[cfg(test)]
fn mutated(m: Mutation) -> bool {
    MUTATION.with(|c| c.get() == m)
}
