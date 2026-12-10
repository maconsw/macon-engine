//! Bề mặt wgpu: khởi tạo, resize, xoá màu và present.

use std::sync::Arc;

use wgpu::util::DeviceExt;
use winit::window::Window;

use crate::display_list::{ClipShape, DisplayList, Primitive, RectPrimitive};
use crate::error::Error;
use crate::frame::{FrameOutcome, drawn_outcome, surface_failure_outcome};
use crate::geometry::Color;
use crate::geometry::Rect;
use crate::resource::{Accounting, Diagnostics, ResourceStats};
use crate::text::TextSystem;
use crate::text_render::TextRenderer;
use crate::viewport::ViewportPool;

/// Đổi một kênh sRGB sang tuyến tính.
fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Số f32 mỗi instance (hình hoặc glyph): 4 vec4.
pub(crate) const FLOATS_PER_QUAD: usize = 16;
pub(crate) const BYTES_PER_QUAD: usize = FLOATS_PER_QUAD * 4;

pub(crate) fn linear_rgba(color: Color) -> [f32; 4] {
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
fn rect_instance(rect: &RectPrimitive, scale: f32, viewport: (u32, u32)) -> [f32; FLOATS_PER_QUAD] {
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

/// Ghi các f32 vào `out` dạng little-endian.
pub(crate) fn write_floats(values: &[f32], out: &mut Vec<u8>) {
    for value in values {
        out.extend_from_slice(&value.to_le_bytes());
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BatchKind {
    Rect,
    Glyph,
    /// Mỗi viewport là một lượt riêng (texture riêng), không gộp.
    Viewport,
}

/// Hình chữ nhật pixel vật lý `[x0, x1) x [y0, y1)` (gốc trên-trái), dùng cho scissor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PixelRect {
    x0: i64,
    y0: i64,
    x1: i64,
    y1: i64,
}

impl PixelRect {
    /// Toàn bộ đích `size`.
    fn full(size: (u32, u32)) -> Self {
        Self {
            x0: 0,
            y0: 0,
            x1: i64::from(size.0),
            y1: i64::from(size.1),
        }
    }

    /// Vùng clip `rect` (dp) ở `scale`: cùng quy tắc `viewport_placement` (gốc làm tròn, kích thước
    /// `ceil`), để clip và viewport khớp nhau ở 125%/150%.
    fn from_clip(rect: &Rect, scale: f32) -> Self {
        let (width, height) = physical_size(rect.size, scale);
        // `as i64` từ f32 bão hoà, không tràn.
        let x0 = (rect.origin.x * scale).round() as i64;
        let y0 = (rect.origin.y * scale).round() as i64;
        Self {
            x0,
            y0,
            x1: x0.saturating_add(i64::from(width)),
            y1: y0.saturating_add(i64::from(height)),
        }
    }

    /// Phần giao; `None` nếu rỗng.
    fn intersect(self, other: Self) -> Option<Self> {
        let x0 = self.x0.max(other.x0);
        let y0 = self.y0.max(other.y0);
        let x1 = self.x1.min(other.x1);
        let y1 = self.y1.min(other.y1);
        (x0 < x1 && y0 < y1).then_some(Self { x0, y0, x1, y1 })
    }

    /// `(x, y, rộng, cao)` cho `set_scissor_rect`. Chỉ gọi với vùng đã giao với đích (không âm).
    fn scissor(self) -> (u32, u32, u32, u32) {
        let to_u32 = |v: i64| u32::try_from(v.max(0)).unwrap_or(u32::MAX);
        (
            to_u32(self.x0),
            to_u32(self.y0),
            to_u32(self.x1 - self.x0),
            to_u32(self.y1 - self.y0),
        )
    }
}

/// Một lượt vẽ liên tiếp cùng loại và cùng vùng clip: `count` instance bắt đầu từ `first` trong
/// buffer của loại đó.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Batch {
    kind: BatchKind,
    first: u32,
    count: u32,
    scissor: PixelRect,
}

/// Gộp các lệnh liên tiếp cùng loại và cùng clip thành lượt vẽ, giữ đúng thứ tự xếp lớp của display
/// list. Đổi clip chặt đứt lượt vẽ.
#[derive(Debug, Default)]
struct BatchPlan {
    batches: Vec<Batch>,
    rects: u32,
    glyphs: u32,
    viewports: u32,
}

impl BatchPlan {
    fn push(&mut self, kind: BatchKind, count: u32, scissor: PixelRect) {
        if count == 0 {
            return;
        }
        let total = match kind {
            BatchKind::Rect => &mut self.rects,
            BatchKind::Glyph => &mut self.glyphs,
            BatchKind::Viewport => &mut self.viewports,
        };
        let first = *total;
        *total += count;
        match self.batches.last_mut() {
            Some(last)
                if last.kind == kind && last.scissor == scissor && kind != BatchKind::Viewport =>
            {
                last.count += count;
            }
            _ => self.batches.push(Batch {
                kind,
                first,
                count,
                scissor,
            }),
        }
    }
}

/// Kích thước pixel vật lý của vùng `size` dp ở `scale_factor`: làm tròn lên, không âm.
pub(crate) fn physical_size(size: crate::geometry::Size, scale_factor: f32) -> (u32, u32) {
    let to_pixels = |dp: f32| (dp * scale_factor).max(0.0).ceil() as u32;
    (to_pixels(size.width), to_pixels(size.height))
}

/// Kích thước pixel của một đích vẽ ngoài màn hình, hoặc lỗi nếu `size`/`scale_factor` không hữu
/// hạn, không dương, hoặc vượt `max_dimension` (giới hạn texture của GPU).
pub(crate) fn checked_target_size(
    size: crate::geometry::Size,
    scale_factor: f32,
    max_dimension: u32,
) -> Result<(u32, u32), String> {
    let finite = size.width.is_finite() && size.height.is_finite() && scale_factor.is_finite();
    if !finite || scale_factor <= 0.0 {
        return Err(format!(
            "size {}x{} dp at scale {scale_factor} is not valid",
            size.width, size.height
        ));
    }
    let (width, height) = physical_size(size, scale_factor);
    if width == 0 || height == 0 {
        return Err(format!("{width}x{height} pixels"));
    }
    if width > max_dimension || height > max_dimension {
        return Err(format!(
            "{width}x{height} pixels exceeds the GPU texture limit of {max_dimension}"
        ));
    }
    Ok((width, height))
}

/// Vị trí (pixel vật lý, làm tròn) và kích thước texture của một viewport; `None` nếu viewport
/// rỗng hoặc lớn hơn giới hạn texture của GPU (khi đó bỏ qua, không vẽ).
fn viewport_placement(
    rect: &Rect,
    scale: f32,
    max_dimension: u32,
) -> Option<((i32, i32), (u32, u32))> {
    let size = physical_size(rect.size, scale);
    if !is_drawable(size) || size.0 > max_dimension || size.1 > max_dimension {
        return None;
    }
    let origin = (
        (rect.origin.x * scale).round() as i32,
        (rect.origin.y * scale).round() as i32,
    );
    Some((origin, size))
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
    /// Bề mặt mất hoặc lỗi thời: cấu hình lại rồi vẽ lại.
    Reconfigure,
    /// Hết thời gian chờ khung: thử lại.
    Retry,
    /// Bị che hoặc lỗi validation: bỏ khung này, không thử lại (tránh vòng lặp quay; cửa sổ hiện lại
    /// sẽ phát sự kiện vẽ).
    Drop,
}

fn frame_status(result: &wgpu::CurrentSurfaceTexture) -> FrameStatus {
    match result {
        wgpu::CurrentSurfaceTexture::Success(_) | wgpu::CurrentSurfaceTexture::Suboptimal(_) => {
            FrameStatus::Ready
        }
        wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
            FrameStatus::Reconfigure
        }
        wgpu::CurrentSurfaceTexture::Timeout => FrameStatus::Retry,
        _ => FrameStatus::Drop,
    }
}

/// Số lần vẽ lại liên tiếp tối đa sau khi mất khung (tránh vòng lặp vô tận khi bề mặt hỏng hẳn).
pub(crate) const MAX_FRAME_RETRIES: u32 = 3;

/// Việc phải làm sau khi lấy texture của bề mặt thất bại.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Recovery {
    /// Cấu hình lại bề mặt.
    pub(crate) reconfigure: bool,
    /// Vẽ lại khung này (nếu không, chế độ theo sự kiện sẽ để màn hình trống tới sự kiện sau).
    pub(crate) redraw: bool,
}

/// Phản ứng với kết quả `get_current_texture` không có khung; `failures_before` là số lần thất bại
/// liên tiếp trước lần này.
pub(crate) fn recovery_after(
    result: &wgpu::CurrentSurfaceTexture,
    failures_before: u32,
) -> Recovery {
    let may_retry = failures_before < MAX_FRAME_RETRIES;
    match frame_status(result) {
        FrameStatus::Reconfigure => Recovery {
            reconfigure: true,
            redraw: may_retry,
        },
        FrameStatus::Retry => Recovery {
            reconfigure: false,
            redraw: may_retry,
        },
        FrameStatus::Ready | FrameStatus::Drop => Recovery {
            reconfigure: false,
            redraw: false,
        },
    }
}

/// Kích thước vật lý khác 0 (cửa sổ minimized có kích thước 0 thì không vẽ, không cấu hình).
fn is_drawable((width, height): (u32, u32)) -> bool {
    width > 0 && height > 0
}

/// Có cần cấu hình lại bề mặt để vẽ ở kích thước `target` không: chỉ khi `target` vẽ được và khác
/// kích thước đã cấu hình. Chuỗi minimized (0x0) rồi khôi phục không cấu hình thừa, và bề mặt
/// chưa từng cấu hình (tạo lúc minimized) luôn được cấu hình trước khi lấy texture.
fn needs_configure(configured: Option<(u32, u32)>, target: (u32, u32)) -> bool {
    is_drawable(target) && configured != Some(target)
}

/// Vẽ lại khi atlas đầy chỉ một lần; lần thứ hai liên tiếp vẫn đầy thì dừng (tránh vòng lặp vô tận).
fn should_retry(previous_overflowed: bool, overflowed: bool) -> bool {
    overflowed && !previous_overflowed
}

/// Phần GPU không gắn với một bộ vẽ cụ thể: thiết bị, hàng đợi và pipeline hình. Tách riêng để một
/// thiết bị có thể phục vụ nhiều bộ vẽ về sau (xem E4_RESOURCE.md 3.5); hiện mỗi `Gpu` vẫn có một bản.
pub(crate) struct GpuCore {
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
    rect_pipeline: wgpu::RenderPipeline,
}

/// Một bộ vẽ: `GpuCore` cộng trạng thái RIÊNG của nó (atlas chữ, pool viewport, kế toán ngân sách).
/// Dùng chung cho bề mặt cửa sổ và vẽ offscreen.
pub(crate) struct Gpu {
    pub(crate) core: GpuCore,
    text: TextRenderer,
    viewports: ViewportPool,
    /// Đo thời gian GPU (chỉ benchmark); `None` nếu device không hỗ trợ.
    pub(crate) timer: Option<crate::gpu_timer::GpuTimer>,
    pub(crate) acct: Accounting,
}

pub(crate) struct Renderer {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    /// Kích thước bề mặt đã cấu hình; `None` nếu chưa từng cấu hình (vd. tạo lúc đang minimized).
    configured: Option<(u32, u32)>,
    /// Khung trước đã vẽ lại vì atlas đầy mà vẫn đầy: cảnh quá lớn, ngừng thử lại.
    last_frame_overflowed: bool,
    /// Số lần liên tiếp không lấy được khung (để giới hạn vẽ lại).
    failed_frames: u32,
    gpu: Gpu,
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
                array_stride: BYTES_PER_QUAD as wgpu::BufferAddress,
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
        let mut renderer = Self {
            surface,
            config,
            configured: None,
            last_frame_overflowed: false,
            failed_frames: 0,
            gpu: Gpu::new(device, queue, format),
        };
        renderer.resize(size.width, size.height);
        Ok(renderer)
    }

    /// Cấu hình bề mặt theo kích thước vật lý mới; 0 (minimized) hoặc không đổi thì bỏ qua.
    pub(crate) fn resize(&mut self, width: u32, height: u32) {
        let target = (width, height);
        if !needs_configure(self.configured, target) {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.gpu.core.device, &self.config);
        self.configured = Some(target);
    }

    /// Bề mặt đã lỗi liên tiếp tới giới hạn thử lại: vòng lặp không được tự vẽ tiếp.
    pub(crate) fn surface_stalled(&self) -> bool {
        self.failed_frames >= MAX_FRAME_RETRIES
    }

    /// Xoá bề mặt bằng `color`, vẽ `list` (dp, nhân `scale` ra pixel vật lý) rồi present. Bề mặt
    /// mất/lỗi thời thì cấu hình lại và bỏ khung này. Trả về `FrameOutcome` (`NeedsRetry` khi cần vẽ lại khung nữa:
    /// atlas glyph hết chỗ giữa khung nên khung thiếu glyph; khung sau xoá atlas và dựng lại). Chỉ
    /// thử lại một lần liên tiếp: cảnh lớn hơn cả atlas thì thiếu glyph chứ không vẽ lặp mãi.
    pub(crate) fn render(
        &mut self,
        color: Color,
        list: &DisplayList,
        text_system: &mut TextSystem,
        scale: f32,
        physical: (u32, u32),
    ) -> FrameOutcome {
        if !is_drawable(physical) {
            return FrameOutcome::Success { presented: false };
        }
        // Bề mặt có thể chưa từng được cấu hình hoặc lệch kích thước (vd. sự kiện resize đến muộn).
        self.resize(physical.0, physical.1);
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            other => {
                let recovery = recovery_after(&other, self.failed_frames);
                if recovery.reconfigure {
                    self.surface.configure(&self.gpu.core.device, &self.config);
                }
                let outcome = surface_failure_outcome(&other, self.failed_frames);
                self.failed_frames += 1;
                return outcome;
            }
        };
        self.failed_frames = 0;
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let over_before = self.gpu.acct.diagnostics.over_budget;
        let overflowed = self
            .gpu
            .draw(&view, color, list, Some(text_system), scale, physical);
        self.gpu.core.queue.present(frame);
        let retry = should_retry(self.last_frame_overflowed, overflowed);
        self.last_frame_overflowed = overflowed;
        let dropped = self.gpu.acct.diagnostics.over_budget - over_before;
        drawn_outcome(retry, overflowed, dropped)
    }
}

/// Dữ liệu instance và kế hoạch vẽ của một lớp đang được dựng.
struct LayerBuild<'a> {
    rect_bytes: Vec<u8>,
    glyph_bytes: Vec<u8>,
    blit_bytes: Vec<u8>,
    viewport_slots: Vec<usize>,
    plan: BatchPlan,
    text_system: Option<&'a mut TextSystem>,
    scale: f32,
    physical: (u32, u32),
    allow_viewports: bool,
}

impl LayerBuild<'_> {
    /// Byte instance đã dựng trong lớp này.
    fn used(&self) -> u64 {
        (self.rect_bytes.len() + self.glyph_bytes.len() + self.blit_bytes.len()) as u64
    }
}

impl Gpu {
    pub(crate) fn new(
        device: wgpu::Device,
        queue: wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Self {
        let rect_pipeline = create_rect_pipeline(&device, format);
        let text = TextRenderer::new(&device, format);
        let viewports = ViewportPool::new(&device, format);
        let timer = crate::gpu_timer::GpuTimer::new(&device, &queue);
        Self {
            core: GpuCore {
                device,
                queue,
                rect_pipeline,
            },
            text,
            viewports,
            timer,
            acct: Accounting::default(),
        }
    }

    /// Trả texture viewport đang rảnh cho GPU (khung trước dùng, khung này chưa cần).
    pub(crate) fn release_idle_viewports(&mut self) {
        self.viewports.release_idle();
    }

    /// Byte GPU đang giữ cố định: atlas glyph R8 + texture viewport.
    fn gpu_bytes_held(&self) -> u64 {
        crate::text_render::ATLAS_BYTES + self.viewports.bytes()
    }

    /// Byte instance còn có thể thêm vào lớp hiện tại (xem `Accounting::headroom`); tính lại mỗi lần gọi
    /// nên phản ánh texture viewport vừa tạo giữa chừng.
    fn headroom(&self, used_here: u64) -> u64 {
        self.acct.headroom(self.gpu_bytes_held(), used_here)
    }

    /// Đặt lại bộ đếm chẩn đoán về `snapshot` (lấy từ `stats().diagnostics`): dùng khi một lần vẽ
    /// bị bỏ để vẽ lại, để cùng một glyph thiếu không bị đếm hai lần.
    pub(crate) fn restore_diagnostics(&mut self, snapshot: Diagnostics) {
        self.text.set_counters(
            snapshot.glyphs_dropped,
            snapshot.glyphs_unsupported,
            snapshot.texts_skipped,
        );
        self.acct.diagnostics = Diagnostics {
            glyphs_dropped: 0,
            glyphs_unsupported: 0,
            texts_skipped: 0,
            ..snapshot
        };
    }

    pub(crate) fn stats(&self) -> ResourceStats {
        ResourceStats {
            glyph_cache_entries: self.text.cache_entries(),
            viewport_textures: self.viewports.len(),
            viewport_textures_created: self.viewports.created(),
            buffers_created: self
                .acct
                .buffers_created
                .load(std::sync::atomic::Ordering::Relaxed),
            diagnostics: Diagnostics {
                glyphs_dropped: self.acct.diagnostics.glyphs_dropped + self.text.glyphs_dropped(),
                glyphs_unsupported: self.text.glyphs_unsupported(),
                texts_skipped: self.text.texts_skipped(),
                ..self.acct.diagnostics
            },
            gpu_bytes_held: self.gpu_bytes_held(),
        }
    }

    /// Xoá `target` bằng `color` rồi vẽ `list` (dp, nhân `scale` ra pixel vật lý `physical`) và
    /// submit. Trả về `true` nếu atlas glyph hết chỗ trong khung này (khung thiếu glyph, cần vẽ lại).
    pub(crate) fn draw(
        &mut self,
        target: &wgpu::TextureView,
        color: Color,
        list: &DisplayList,
        text_system: Option<&mut TextSystem>,
        scale: f32,
        physical: (u32, u32),
    ) -> bool {
        self.text.reset_if_overflowed();
        self.draw_layer(target, color, list, text_system, scale, physical, true);
        self.viewports.end_frame();
        self.text.overflowed()
    }

    /// Vẽ một lớp (khung chính hoặc nội dung một viewport) và submit. Viewport được vẽ vào texture
    /// riêng và submit trước, nên khi lệnh của lớp này chạy thì texture đã sẵn sàng. Atlas glyph
    /// chỉ được xoá ở đầu khung (`draw`), không ở giữa, để glyph đã xếp trong khung không bị mất.
    #[allow(clippy::too_many_arguments)]
    fn draw_layer(
        &mut self,
        target: &wgpu::TextureView,
        color: Color,
        list: &DisplayList,
        text_system: Option<&mut TextSystem>,
        scale: f32,
        physical: (u32, u32),
        allow_viewports: bool,
    ) {
        let mut build = LayerBuild {
            rect_bytes: Vec::new(),
            glyph_bytes: Vec::new(),
            blit_bytes: Vec::new(),
            viewport_slots: Vec::new(),
            plan: BatchPlan::default(),
            text_system,
            scale,
            physical,
            allow_viewports,
        };
        self.add_list(&mut build, list, PixelRect::full(physical));
        let LayerBuild {
            rect_bytes,
            glyph_bytes,
            blit_bytes,
            viewport_slots,
            plan,
            ..
        } = build;
        let rect_buffer = self.instance_buffers("rect instances", &rect_bytes);
        let glyph_buffer = self.instance_buffers("glyph instances", &glyph_bytes);
        let blit_buffer = self.instance_buffers("viewport instances", &blit_bytes);

        let mut encoder = self
            .core
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("frame"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear_value(color)),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                timestamp_writes: self.timer.as_ref().and_then(|t| t.pass_writes()),
                ..Default::default()
            });
            let mut next_viewport = 0;
            for batch in &plan.batches {
                let range = batch.first..batch.first + batch.count;
                let (x, y, width, height) = batch.scissor.scissor();
                pass.set_scissor_rect(x, y, width, height);
                match (batch.kind, &rect_buffer, &glyph_buffer) {
                    (BatchKind::Viewport, _, _) => {
                        let slot = viewport_slots[next_viewport];
                        next_viewport += 1;
                        if let Some(buffers) = &blit_buffer {
                            pass.set_pipeline(&self.viewports.pipeline);
                            pass.set_bind_group(0, self.viewports.bind_group(slot), &[]);
                            buffers.draw(&mut pass, range);
                        }
                    }
                    (BatchKind::Rect, Some(buffers), _) => {
                        pass.set_pipeline(&self.core.rect_pipeline);
                        buffers.draw(&mut pass, range);
                    }
                    (BatchKind::Glyph, _, Some(buffers)) => {
                        pass.set_pipeline(&self.text.pipeline);
                        pass.set_bind_group(0, &self.text.bind_group, &[]);
                        buffers.draw(&mut pass, range);
                    }
                    _ => {}
                }
            }
        }
        if let Some(timer) = &self.timer {
            timer.resolve(&mut encoder);
        }
        self.core.queue.submit([encoder.finish()]);
        if let Some(timer) = &mut self.timer {
            timer.collect(&self.core.device);
        }
    }

    /// Thêm các lệnh của `list` vào `build`, mỗi lệnh bị cắt bởi `clip` (giao của mọi clip cha, đã
    /// nằm trong đích). Nhóm clip đệ quy với vùng giao nhỏ hơn.
    fn add_list(&mut self, build: &mut LayerBuild<'_>, list: &DisplayList, clip: PixelRect) {
        for primitive in list.iter() {
            match primitive {
                Primitive::Rect(rect) => {
                    let here = build.used();
                    if self.headroom(here) < BYTES_PER_QUAD as u64 {
                        self.acct.diagnostics.rects_dropped += 1;
                        self.acct.diagnostics.over_budget += 1;
                        continue;
                    }
                    write_floats(
                        &rect_instance(rect, build.scale, build.physical),
                        &mut build.rect_bytes,
                    );
                    build.plan.push(BatchKind::Rect, 1, clip);
                }
                Primitive::Text(text) => {
                    // Gọi `draw` với `None` chỉ hợp lệ khi list không có chữ (người gọi đã kiểm).
                    let here = build.used();
                    if let Some(system) = build.text_system.as_deref_mut() {
                        let room = self.headroom(here);
                        let queued = self.text.queue_text(
                            &self.core.queue,
                            system,
                            text,
                            build.scale,
                            build.physical,
                            &mut build.glyph_bytes,
                            room,
                        );
                        self.acct.diagnostics.over_budget += queued.over_budget;
                        let glyphs = queued.glyphs;
                        build.plan.push(BatchKind::Glyph, glyphs, clip);
                    }
                }
                Primitive::Viewport(viewport) => {
                    if !build.allow_viewports {
                        continue;
                    }
                    let Some((dst, size)) = viewport_placement(
                        &viewport.rect,
                        build.scale,
                        self.core.device.limits().max_texture_dimension_2d,
                    ) else {
                        self.acct.diagnostics.viewports_skipped += 1;
                        continue;
                    };
                    let new_bytes = u64::from(size.0) * u64::from(size.1) * 4;
                    // Texture mới cùng tồn tại với atlas, texture khác, và instance đã dựng (của lớp
                    // này và các lớp ngoài): kiểm tổng, không kiểm riêng từng giai đoạn.
                    // Cả instance blit của chính viewport này (64 B, ghi sau khi vẽ xong viewport con)
                    // được dành chỗ TRƯỚC khi vẽ con, ở cả ngân sách GPU lẫn CPU.
                    let blit = BYTES_PER_QUAD as u64;
                    let fits = |gpu: &Self, here: u64| {
                        gpu.acct
                            .viewport_fits(gpu.gpu_bytes_held(), here, new_bytes)
                    };
                    let here = build.used();
                    if !fits(self, here) {
                        // Texture rảnh của khung trước có thể đang chiếm chỗ: trả lại rồi thử lại.
                        self.release_idle_viewports();
                    }
                    if !fits(self, here) {
                        self.acct.diagnostics.viewports_skipped += 1;
                        self.acct.diagnostics.over_budget += 1;
                        continue;
                    }
                    let slot = self.viewports.acquire(&self.core.device, size);
                    let view = self.viewports.view(slot);
                    // Trong lúc vẽ lớp con, lớp này giữ instance đã dựng VÀ chỗ đã dành cho blit.
                    let reserved_here = build.used() + blit;
                    self.acct.pending_instance += reserved_here;
                    self.draw_layer(
                        &view,
                        viewport.background,
                        &viewport.content,
                        build.text_system.as_deref_mut(),
                        build.scale,
                        size,
                        false,
                    );
                    self.acct.pending_instance -= reserved_here;
                    write_floats(
                        &[
                            dst.0 as f32,
                            dst.1 as f32,
                            size.0 as f32,
                            size.1 as f32,
                            0.0,
                            0.0,
                            1.0,
                            1.0,
                            1.0,
                            1.0,
                            1.0,
                            1.0,
                            build.physical.0 as f32,
                            build.physical.1 as f32,
                            0.0,
                            0.0,
                        ],
                        &mut build.blit_bytes,
                    );
                    build.viewport_slots.push(slot);
                    build.plan.push(BatchKind::Viewport, 1, clip);
                }
                Primitive::Clip(group) => match group.shape() {
                    ClipShape::Rect(rect) => {
                        // Giao rỗng: cả nhóm không nhìn thấy, bỏ luôn (không dựng chữ/viewport).
                        if let Some(inner) = clip.intersect(PixelRect::from_clip(rect, build.scale))
                        {
                            self.add_list(build, group.content(), inner);
                        }
                    }
                },
            }
        }
    }

    /// Instance chia thành nhiều buffer, mỗi buffer không vượt `max_buffer_size` của device.
    fn instance_buffers(&self, label: &str, bytes: &[u8]) -> Option<InstanceBuffers> {
        if bytes.is_empty() {
            return None;
        }
        let per_chunk = instances_per_chunk(self.core.device.limits().max_buffer_size);
        let chunks = bytes
            .chunks(per_chunk as usize * BYTES_PER_QUAD)
            .map(|chunk| {
                self.acct
                    .buffers_created
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                self.core
                    .device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some(label),
                        contents: chunk,
                        usage: wgpu::BufferUsages::VERTEX,
                    })
            })
            .collect();
        Some(InstanceBuffers { chunks, per_chunk })
    }
}

/// Số instance tối đa trong một buffer cho giới hạn `max_buffer_size` (byte) của device.
fn instances_per_chunk(max_buffer_size: u64) -> u32 {
    u32::try_from(max_buffer_size / BYTES_PER_QUAD as u64)
        .unwrap_or(u32::MAX)
        .max(1)
}

/// Cắt `range` instance thành các đoạn `(chỉ số buffer, đoạn trong buffer đó)`.
fn split_range(range: std::ops::Range<u32>, per_chunk: u32) -> Vec<(usize, std::ops::Range<u32>)> {
    let mut parts = Vec::new();
    let mut start = range.start;
    while start < range.end {
        let chunk = start / per_chunk;
        let end = range.end.min((chunk + 1) * per_chunk);
        parts.push((
            chunk as usize,
            start - chunk * per_chunk..end - chunk * per_chunk,
        ));
        start = end;
    }
    parts
}

struct InstanceBuffers {
    chunks: Vec<wgpu::Buffer>,
    per_chunk: u32,
}

impl InstanceBuffers {
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, range: std::ops::Range<u32>) {
        for (chunk, sub) in split_range(range, self.per_chunk) {
            pass.set_vertex_buffer(0, self.chunks[chunk].slice(..));
            pass.draw(0..6, sub);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL: PixelRect = PixelRect {
        x0: 0,
        y0: 0,
        x1: 100,
        y1: 100,
    };

    #[test]
    fn split_range_follows_chunk_boundaries() {
        assert_eq!(split_range(0..5, 10), vec![(0, 0..5)]);
        assert_eq!(split_range(8..13, 10), vec![(0, 8..10), (1, 0..3)]);
        assert_eq!(split_range(10..20, 10), vec![(1, 0..10)]);
        assert_eq!(split_range(5..5, 10), vec![]);
        assert_eq!(instances_per_chunk(256 << 20), 4_194_304);
    }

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
    fn batch_plan_merges_adjacent_and_keeps_layer_order() {
        let mut plan = BatchPlan::default();
        plan.push(BatchKind::Rect, 1, FULL);
        plan.push(BatchKind::Rect, 1, FULL);
        plan.push(BatchKind::Glyph, 5, FULL);
        plan.push(BatchKind::Glyph, 0, FULL); // chữ rỗng không tạo lượt vẽ
        plan.push(BatchKind::Rect, 1, FULL);
        let kinds: Vec<_> = plan
            .batches
            .iter()
            .map(|b| (b.kind, b.first, b.count))
            .collect();
        assert_eq!(
            kinds,
            [
                (BatchKind::Rect, 0, 2),
                (BatchKind::Glyph, 0, 5),
                (BatchKind::Rect, 2, 1),
            ]
        );
    }

    #[test]
    fn batch_plan_splits_on_clip_change_and_merges_same_clip() {
        let inner = PixelRect {
            x0: 10,
            y0: 10,
            x1: 20,
            y1: 20,
        };
        let mut plan = BatchPlan::default();
        plan.push(BatchKind::Rect, 1, FULL);
        plan.push(BatchKind::Rect, 1, inner);
        plan.push(BatchKind::Rect, 1, inner);
        plan.push(BatchKind::Rect, 1, FULL);
        let got: Vec<_> = plan
            .batches
            .iter()
            .map(|b| (b.first, b.count, b.scissor == inner))
            .collect();
        assert_eq!(got, [(0, 1, false), (1, 2, true), (3, 1, false)]);
    }

    #[test]
    fn clip_rect_rounds_origin_and_ceils_size_like_viewport() {
        use crate::geometry::{Point, Size};
        let rect = Rect::new(Point::new(10.4, 20.5), Size::new(100.0, 50.0));
        let px = PixelRect::from_clip(&rect, 1.25);
        // Cùng kết quả với viewport_placement: gốc (13, 26), kích thước (125, 63).
        assert_eq!(
            viewport_placement(&rect, 1.25, 4096),
            Some(((13, 26), (125, 63)))
        );
        assert_eq!(
            px,
            PixelRect {
                x0: 13,
                y0: 26,
                x1: 138,
                y1: 89
            }
        );
        let px = PixelRect::from_clip(&rect, 1.5);
        assert_eq!(
            (px.x0, px.y0, px.x1 - px.x0, px.y1 - px.y0),
            (16, 31, 150, 75)
        );
    }

    #[test]
    fn nested_clips_intersect_and_empty_intersection_is_none() {
        let a = PixelRect {
            x0: 0,
            y0: 0,
            x1: 50,
            y1: 50,
        };
        let b = PixelRect {
            x0: 30,
            y0: 40,
            x1: 80,
            y1: 90,
        };
        assert_eq!(
            a.intersect(b),
            Some(PixelRect {
                x0: 30,
                y0: 40,
                x1: 50,
                y1: 50
            })
        );
        let far = PixelRect {
            x0: 50,
            y0: 0,
            x1: 60,
            y1: 10,
        };
        assert_eq!(a.intersect(far), None); // chỉ chạm cạnh
        // Clip lệch ra ngoài đích được kẹp bởi giao với đích; scissor không âm.
        let target = PixelRect::full((40, 40));
        let off = PixelRect {
            x0: -10,
            y0: -5,
            x1: 20,
            y1: 20,
        };
        assert_eq!(
            target.intersect(off).map(PixelRect::scissor),
            Some((0, 0, 20, 20))
        );
    }

    #[test]
    fn huge_clip_rect_does_not_overflow() {
        use crate::geometry::{Point, Size};
        let rect = Rect::new(Point::new(1e30, -1e30), Size::new(1e30, 1e30));
        let px = PixelRect::from_clip(&rect, 2.0);
        assert!(PixelRect::full((100, 100)).intersect(px).is_none());
    }

    #[test]
    fn write_floats_is_little_endian() {
        let mut out = Vec::new();
        write_floats(&[1.0], &mut out);
        assert_eq!(out, 1.0_f32.to_le_bytes());
    }

    #[test]
    fn surface_lifecycle_minimize_restore_resize() {
        let mut configured = None;
        let mut configures = 0;
        // Tạo lúc minimized, khôi phục, resize trùng lặp, minimize, khôi phục cùng cỡ, đổi cỡ.
        let sizes = [
            (0, 0),
            (800, 600),
            (800, 600),
            (0, 0),
            (800, 600),
            (1024, 768),
            (0, 768),
            (1024, 768),
        ];
        for target in sizes {
            if needs_configure(configured, target) {
                configured = Some(target);
                configures += 1;
            }
        }
        assert_eq!(configured, Some((1024, 768)));
        assert_eq!(configures, 2); // chỉ 800x600 và 1024x768
    }

    #[test]
    fn viewport_placement_rounds_origin_and_ceils_size() {
        use crate::geometry::{Point, Size};
        let rect = Rect::new(Point::new(10.4, 20.5), Size::new(100.0, 50.0));
        assert_eq!(
            viewport_placement(&rect, 1.25, 4096),
            Some(((13, 26), (125, 63)))
        );
    }

    #[test]
    fn viewport_placement_rejects_empty_and_oversized() {
        use crate::geometry::{Point, Size};
        let at = |w, h| Rect::new(Point::new(0.0, 0.0), Size::new(w, h));
        assert_eq!(viewport_placement(&at(0.0, 10.0), 1.0, 4096), None);
        assert_eq!(viewport_placement(&at(5000.0, 10.0), 1.0, 4096), None);
        assert!(viewport_placement(&at(4096.0, 4096.0), 1.0, 4096).is_some());
    }

    #[test]
    fn viewports_are_never_merged_into_one_batch() {
        let mut plan = BatchPlan::default();
        plan.push(BatchKind::Viewport, 1, FULL);
        plan.push(BatchKind::Viewport, 1, FULL);
        assert_eq!(plan.batches.len(), 2);
        assert_eq!((plan.batches[1].first, plan.batches[1].count), (1, 1));
    }

    #[test]
    fn physical_size_rounds_up() {
        use crate::geometry::Size;
        assert_eq!(physical_size(Size::new(100.0, 50.0), 1.25), (125, 63));
        assert_eq!(physical_size(Size::new(10.0, 10.0), 1.0), (10, 10));
        assert_eq!(physical_size(Size::new(-5.0, 0.0), 2.0), (0, 0));
    }

    #[test]
    fn overflow_retries_once_then_stops() {
        assert!(should_retry(false, true));
        assert!(!should_retry(true, true));
        assert!(!should_retry(true, false));
        assert!(!should_retry(false, false));
    }

    #[test]
    fn never_configured_surface_is_configured_before_first_draw() {
        assert!(needs_configure(None, (1, 1)));
        assert!(!needs_configure(None, (0, 0)));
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
    fn lost_and_outdated_request_a_redraw_after_reconfigure() {
        use wgpu::CurrentSurfaceTexture as T;
        for result in [T::Lost, T::Outdated] {
            let recovery = recovery_after(&result, 0);
            assert!(recovery.reconfigure, "{result:?} must reconfigure");
            assert!(
                recovery.redraw,
                "{result:?} must redraw the frame that was dropped"
            );
        }
    }

    #[test]
    fn timeout_retries_but_occluded_and_validation_do_not_spin() {
        use wgpu::CurrentSurfaceTexture as T;
        assert!(recovery_after(&T::Timeout, 0).redraw);
        assert!(!recovery_after(&T::Occluded, 0).redraw);
        assert!(!recovery_after(&T::Validation, 0).redraw);
        assert!(!recovery_after(&T::Occluded, 0).reconfigure);
    }

    #[test]
    fn recovery_gives_up_after_consecutive_failures() {
        use wgpu::CurrentSurfaceTexture as T;
        assert!(recovery_after(&T::Lost, MAX_FRAME_RETRIES - 1).redraw);
        assert!(!recovery_after(&T::Lost, MAX_FRAME_RETRIES).redraw);
        // Vẫn cấu hình lại để lần sau (do sự kiện khác) có thể thành công.
        assert!(recovery_after(&T::Lost, MAX_FRAME_RETRIES).reconfigure);
    }

    #[test]
    fn occluded_is_dropped_and_timeout_is_retried() {
        assert_eq!(
            frame_status(&wgpu::CurrentSurfaceTexture::Occluded),
            FrameStatus::Drop
        );
        assert_eq!(
            frame_status(&wgpu::CurrentSurfaceTexture::Timeout),
            FrameStatus::Retry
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
