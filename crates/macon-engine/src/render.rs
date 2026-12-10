//! Bề mặt wgpu: khởi tạo, resize, xoá màu và present.

use std::sync::Arc;

use winit::window::Window;

use crate::error::Error;
use crate::geometry::Color;

/// Đổi một kênh sRGB sang tuyến tính.
fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Màu xoá dạng tuyến tính (alpha giữ nguyên) cho bề mặt định dạng sRGB.
fn clear_value(color: Color) -> wgpu::Color {
    wgpu::Color {
        r: f64::from(srgb_to_linear(color.r)),
        g: f64::from(srgb_to_linear(color.g)),
        b: f64::from(srgb_to_linear(color.b)),
        a: f64::from(color.a),
    }
}

/// Cần xử lý gì với kết quả lấy texture của bề mặt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FrameStatus {
    /// Có khung để vẽ.
    Ready,
    /// Bề mặt mất hoặc lỗi thời: cấu hình lại, bỏ khung này.
    Reconfigure,
    /// Bị che, hết thời gian hoặc lỗi validation: bỏ khung này, khung sau thử lại.
    Skip,
}

fn frame_status(result: &wgpu::CurrentSurfaceTexture) -> FrameStatus {
    match result {
        wgpu::CurrentSurfaceTexture::Success(_) | wgpu::CurrentSurfaceTexture::Suboptimal(_) => {
            FrameStatus::Ready
        }
        wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
            FrameStatus::Reconfigure
        }
        _ => FrameStatus::Skip,
    }
}

/// Kích thước vật lý khác 0 (cửa sổ minimized có kích thước 0 thì không vẽ, không cấu hình).
fn is_drawable((width, height): (u32, u32)) -> bool {
    width > 0 && height > 0
}

pub(crate) struct Renderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
}

impl Renderer {
    pub(crate) fn new(window: Arc<Window>) -> Result<Self, Error> {
        let size = window.inner_size();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance
            .create_surface(window)
            .map_err(|e| Error::Surface(e.to_string()))?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .map_err(|e| Error::NoAdapter(e.to_string()))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
            .map_err(|e| Error::Device(e.to_string()))?;

        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.remove_srgb_suffix() != *f)
            .or_else(|| caps.formats.first().copied())
            .ok_or_else(|| Error::Surface("surface reports no supported formats".into()))?;
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps
                .alpha_modes
                .first()
                .copied()
                .unwrap_or(wgpu::CompositeAlphaMode::Auto),
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        let renderer = Self {
            surface,
            device,
            queue,
            config,
        };
        if size.width > 0 && size.height > 0 {
            renderer
                .surface
                .configure(&renderer.device, &renderer.config);
        }
        Ok(renderer)
    }

    /// Kích thước vật lý; 0 (minimized) thì bỏ qua cấu hình, `draw` sẽ không vẽ.
    pub(crate) fn resize(&mut self, width: u32, height: u32) {
        if !is_drawable((width, height)) {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }

    /// Xoá bề mặt bằng `color` rồi present. Bề mặt mất/lỗi thời thì cấu hình lại và bỏ khung này.
    pub(crate) fn clear(&mut self, color: Color, physical: (u32, u32)) {
        if !is_drawable(physical) {
            return;
        }
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            other => {
                if frame_status(&other) == FrameStatus::Reconfigure {
                    self.surface.configure(&self.device, &self.config);
                }
                return;
            }
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("clear"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear_value(color)),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
        }
        self.queue.submit([encoder.finish()]);
        self.queue.present(frame);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_sized_surface_is_not_drawable() {
        assert!(!is_drawable((0, 600)));
        assert!(!is_drawable((800, 0)));
        assert!(is_drawable((1, 1)));
    }

    #[test]
    fn lost_and_outdated_reconfigure() {
        assert_eq!(
            frame_status(&wgpu::CurrentSurfaceTexture::Lost),
            FrameStatus::Reconfigure
        );
        assert_eq!(
            frame_status(&wgpu::CurrentSurfaceTexture::Outdated),
            FrameStatus::Reconfigure
        );
    }

    #[test]
    fn occluded_and_timeout_skip() {
        assert_eq!(
            frame_status(&wgpu::CurrentSurfaceTexture::Occluded),
            FrameStatus::Skip
        );
        assert_eq!(
            frame_status(&wgpu::CurrentSurfaceTexture::Timeout),
            FrameStatus::Skip
        );
    }

    #[test]
    fn srgb_endpoints_are_fixed() {
        assert_eq!(srgb_to_linear(0.0), 0.0);
        assert!((srgb_to_linear(1.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn srgb_midpoint_is_darker_in_linear() {
        let linear = srgb_to_linear(0.5);
        assert!((linear - 0.214).abs() < 0.001);
    }

    #[test]
    fn clear_value_keeps_alpha_linear() {
        assert_eq!(clear_value(Color::new(0.0, 0.0, 0.0, 0.25)).a, 0.25);
    }
}
