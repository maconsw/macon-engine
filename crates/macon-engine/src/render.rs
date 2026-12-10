//! Bề mặt wgpu: khởi tạo, resize, xoá màu và present.

use std::sync::Arc;

use wgpu::util::DeviceExt;
use winit::window::Window;

use crate::display_list::{DisplayList, Primitive, RectPrimitive};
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

/// Số f32 mỗi hình trong buffer instance: rect(4) + fill(4) + border(4) + params(4).
const FLOATS_PER_RECT: usize = 16;
const BYTES_PER_RECT: usize = FLOATS_PER_RECT * 4;

fn linear_rgba(color: Color) -> [f32; 4] {
    [
        srgb_to_linear(color.r),
        srgb_to_linear(color.g),
        srgb_to_linear(color.b),
        color.a,
    ]
}

/// Dữ liệu instance của một hình, đã đổi dp -> pixel vật lý (chỗ đổi đơn vị duy nhất của hình).
/// `params` = [bán kính, độ dày viền, rộng viewport, cao viewport]; viewport nằm trong instance
/// để pipeline không cần bind group.
fn rect_instance(rect: &RectPrimitive, scale: f32, viewport: (u32, u32)) -> [f32; FLOATS_PER_RECT] {
    let border_color = rect.border.map_or(rect.fill, |b| b.color);
    let [fr, fg, fb, fa] = linear_rgba(rect.fill);
    let [br, bg, bb, ba] = linear_rgba(border_color);
    [
        rect.rect.origin.x * scale,
        rect.rect.origin.y * scale,
        rect.rect.size.width.max(0.0) * scale,
        rect.rect.size.height.max(0.0) * scale,
        fr,
        fg,
        fb,
        fa,
        br,
        bg,
        bb,
        ba,
        rect.effective_corner_radius() * scale,
        rect.effective_border_width() * scale,
        viewport.0 as f32,
        viewport.1 as f32,
    ]
}

/// Buffer instance (little-endian) cho toàn bộ display list.
fn instance_bytes(list: &DisplayList, scale: f32, viewport: (u32, u32)) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(list.len() * BYTES_PER_RECT);
    for Primitive::Rect(rect) in list.iter() {
        for value in rect_instance(rect, scale, viewport) {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
    }
    bytes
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
    rect_pipeline: wgpu::RenderPipeline,
}

fn create_rect_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("rect"),
        source: wgpu::ShaderSource::Wgsl(include_str!("rect.wgsl").into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("rect"),
        ..Default::default()
    });
    let attributes = wgpu::vertex_attr_array![
        0 => Float32x4,
        1 => Float32x4,
        2 => Float32x4,
        3 => Float32x4,
    ];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("rect"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: BYTES_PER_RECT as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &attributes,
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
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
        let rect_pipeline = create_rect_pipeline(&device, format);
        let renderer = Self {
            surface,
            device,
            queue,
            config,
            rect_pipeline,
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

    /// Xoá bề mặt bằng `color`, vẽ `list` (dp, nhân `scale` ra pixel vật lý) rồi present. Bề mặt mất/lỗi thời thì cấu hình lại và bỏ khung này.
    pub(crate) fn render(
        &mut self,
        color: Color,
        list: &DisplayList,
        scale: f32,
        physical: (u32, u32),
    ) {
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
        let instances = instance_bytes(list, scale, physical);
        let instance_buffer = (!instances.is_empty()).then(|| {
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("rect instances"),
                    contents: &instances,
                    usage: wgpu::BufferUsages::VERTEX,
                })
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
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
            if let Some(buffer) = &instance_buffer {
                pass.set_pipeline(&self.rect_pipeline);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..6, 0..list.len() as u32);
            }
        }
        self.queue.submit([encoder.finish()]);
        self.queue.present(frame);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_instance_converts_dp_to_physical_once() {
        use crate::geometry::{Point, Rect, Size};
        let prim = RectPrimitive::new(
            Rect::new(Point::new(10.0, 20.0), Size::new(100.0, 40.0)),
            Color::WHITE,
        )
        .rounded(8.0)
        .bordered(2.0, Color::BLACK);
        let data = rect_instance(&prim, 1.5, (1200, 800));
        assert_eq!(&data[0..4], &[15.0, 30.0, 150.0, 60.0]);
        assert_eq!(&data[4..8], &[1.0, 1.0, 1.0, 1.0]); // fill trắng
        assert_eq!(&data[8..12], &[0.0, 0.0, 0.0, 1.0]); // viền đen
        assert_eq!(&data[12..16], &[12.0, 3.0, 1200.0, 800.0]);
    }

    #[test]
    fn rect_without_border_uses_fill_as_border_color() {
        use crate::geometry::{Point, Rect, Size};
        let prim = RectPrimitive::new(
            Rect::new(Point::new(0.0, 0.0), Size::new(10.0, 10.0)),
            Color::new(0.5, 0.5, 0.5, 0.5),
        );
        let data = rect_instance(&prim, 1.0, (10, 10));
        assert_eq!(&data[4..8], &data[8..12]);
        assert_eq!(data[13], 0.0);
    }

    #[test]
    fn instance_bytes_has_one_record_per_rect() {
        use crate::geometry::{Point, Rect, Size};
        let mut list = DisplayList::new();
        assert!(instance_bytes(&list, 1.0, (10, 10)).is_empty());
        let r = Rect::new(Point::new(0.0, 0.0), Size::new(1.0, 1.0));
        list.push_rect(RectPrimitive::new(r, Color::BLACK));
        list.push_rect(RectPrimitive::new(r, Color::WHITE));
        assert_eq!(
            instance_bytes(&list, 1.0, (10, 10)).len(),
            2 * BYTES_PER_RECT
        );
    }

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
