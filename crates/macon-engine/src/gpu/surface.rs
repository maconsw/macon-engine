//! Bề mặt cửa sổ wgpu: khởi tạo, cấu hình lại khi resize hoặc mất bề mặt, present.

use std::sync::Arc;

use crate::display_list::DisplayList;
use crate::error::Error;
use crate::geometry::Color;
use crate::resource::{GpuHealth, ResourceBudget, ResourceStats, surface_bytes_estimate};
use crate::text::TextSystem;

use super::context::Gpu;
use super::frame::{frame_after_draw, surface_failure_outcome};
use super::recovery::{MAX_FRAME_RETRIES, recovery_after, should_retry};
use super::target::is_drawable;
use crate::runtime::frame::FrameOutcome;

/// Bề mặt của một cửa sổ cộng `Gpu` vẽ lên nó.
pub(crate) struct Renderer {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    /// Kích thước bề mặt đã cấu hình; `None` nếu chưa từng cấu hình (vd. tạo lúc đang minimized).
    configured: Option<(u32, u32)>,
    /// Khung trước đã vẽ lại vì atlas đầy mà vẫn đầy: cảnh quá lớn, ngừng thử lại.
    last_frame_overflowed: bool,
    /// Số lần liên tiếp không lấy được khung (để giới hạn vẽ lại).
    failed_frames: u32,
    /// Mất device và lỗi không bị scope bắt (callback của wgpu ghi vào đây).
    health: Arc<GpuHealth>,
    gpu: Gpu,
}

impl Renderer {
    /// `window` là đích của bề mặt (cửa sổ do `platform` sở hữu); `size` là kích thước vật lý hiện tại của nó.
    pub(crate) fn new(
        window: impl Into<wgpu::SurfaceTarget<'static>>,
        size: (u32, u32),
    ) -> Result<Self, Error> {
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

        let health = Arc::new(GpuHealth::default());
        attach_health(&device, &health);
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
            width: size.0.max(1),
            height: size.1.max(1),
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
            health,
            gpu: Gpu::new(device, queue, format),
        };
        renderer.resize(size.0, size.1);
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
        self.update_surface_estimate();
        self.surface.configure(&self.gpu.core.device, &self.config);
        self.configured = Some(target);
    }

    /// Cập nhật ƯỚC TÍNH byte texture surface vào ngân sách (tràn thì coi như vô hạn để mọi thứ khác bị bỏ).
    fn update_surface_estimate(&mut self) {
        let bpp = self.config.format.block_copy_size(None).unwrap_or(4);
        let images = self.config.desired_maximum_frame_latency.saturating_add(1);
        self.gpu.acct.surface_bytes =
            surface_bytes_estimate(self.config.width, self.config.height, bpp, images)
                .unwrap_or(u64::MAX);
    }

    /// Đặt ngân sách cho các khung sau.
    pub(crate) fn set_budget(&mut self, budget: ResourceBudget) {
        self.gpu.acct.budget = budget;
    }

    /// Số liệu tài nguyên hiện tại.
    pub(crate) fn stats(&self) -> ResourceStats {
        self.gpu.stats()
    }

    /// Bề mặt đã lỗi liên tiếp tới giới hạn thử lại: vòng lặp không được tự vẽ tiếp.
    pub(crate) fn surface_stalled(&self) -> bool {
        self.failed_frames >= MAX_FRAME_RETRIES || self.health.lost_message().is_some()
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
        if let Some(lost) = self.health.lost_message() {
            // Mất device: chỉ báo, không tự tạo lại và không quay vòng thử lại (Q3).
            return frame_after_draw(Some(&lost), false, false, false, 0);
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
        // Scope OOM ĐỒNG BỘ chỉ quanh cấp phát/vẽ (không quanh present): lỗi thuộc đúng khung này.
        let memory_scope = self
            .gpu
            .core
            .device
            .push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let overflowed = self
            .gpu
            .draw(&view, color, list, Some(text_system), scale, physical);
        let out_of_memory = pollster::block_on(memory_scope.pop()).is_some();
        self.gpu.core.queue.present(frame);
        let retry = should_retry(self.last_frame_overflowed, overflowed);
        self.last_frame_overflowed = overflowed;
        let dropped = self.gpu.acct.diagnostics.over_budget - over_before;
        let lost = self.health.lost_message();
        frame_after_draw(lost.as_deref(), out_of_memory, retry, overflowed, dropped)
    }
}

/// Gắn callback mất device và lưới an toàn lỗi không bị scope bắt vào `health` (chỉ đường cửa sổ).
fn attach_health(device: &wgpu::Device, health: &Arc<GpuHealth>) {
    let lost = health.clone();
    device.set_device_lost_callback(move |reason, message| {
        lost.record_lost(&format!("{reason:?}: {message}"));
    });
    let uncaptured = health.clone();
    device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
        uncaptured.record_uncaptured(&error.to_string());
    }));
}

/// Có cần cấu hình lại bề mặt để vẽ ở kích thước `target` không: chỉ khi `target` vẽ được và khác
/// kích thước đã cấu hình. Chuỗi minimized (0x0) rồi khôi phục không cấu hình thừa, và bề mặt
/// chưa từng cấu hình (tạo lúc minimized) luôn được cấu hình trước khi lấy texture.
fn needs_configure(configured: Option<(u32, u32)>, target: (u32, u32)) -> bool {
    is_drawable(target) && configured != Some(target)
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn never_configured_surface_is_configured_before_first_draw() {
        assert!(needs_configure(None, (1, 1)));
        assert!(!needs_configure(None, (0, 0)));
    }

    #[test]
    fn destroyed_device_is_recorded_as_lost() {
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
            return;
        };
        let (device, _queue) =
            pollster::block_on(adapter.request_device(&Default::default())).expect("device");
        let health = Arc::new(GpuHealth::default());
        attach_health(&device, &health);
        assert_eq!(health.lost_message(), None);
        device.destroy();
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        let message = health.lost_message().expect("device lost recorded");
        assert!(message.contains("Destroyed"), "{message}");
    }
}
