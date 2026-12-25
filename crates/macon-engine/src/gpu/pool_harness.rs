//! Bộ vẽ của cửa sổ trên adapter phần mềm, không bề mặt, cho test hẹn bảo trì của vòng lặp (`platform/maintenance`): vẽ khung
//! có viewport, thả texture của nó, và đọc hay điều khiển tiến độ GPU của pool. Device, callback và `poll` đều thật.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use super::context::Gpu;
use super::format_tests::software_device;
use super::unpremultiply::{FORMAT, surface_stand_in};
use crate::display_list::{DisplayList, ViewportPrimitive};
use crate::geometry::{Color, Point, Rect, Size};
use crate::memory::MemoryLedger;
use crate::resource::GpuHealth;
use crate::time::Instant;

const SIZE: (u32, u32) = (64, 48);
/// Byte của texture viewport 20×20, 4 byte mỗi pixel.
pub(crate) const VIEWPORT_BYTES: u64 = 20 * 20 * 4;

/// Báo hoàn tất của GPU cho các submit của một thế hệ device.
pub(crate) struct Reports(Arc<AtomicU64>);

impl Reports {
    /// Callback (lặp hay muộn) báo xong mọi submit.
    pub(crate) fn repeat(&self) {
        self.0.fetch_max(u64::MAX, Ordering::Release);
    }
}

pub(crate) struct PoolWindow {
    pub(crate) gpu: Gpu,
    pub(crate) health: Arc<GpuHealth>,
}

impl PoolWindow {
    /// `None` (in `SKIPPED`): máy không có adapter phần mềm.
    pub(crate) fn open() -> Option<Self> {
        let (device, queue) = software_device()?;
        let health = Arc::new(GpuHealth::default());
        let lost = Arc::clone(&health);
        device.set_device_lost_callback(move |reason, message| {
            lost.record_lost(&format!("{reason:?}: {message}"));
        });
        let mut gpu = Gpu::with_health(device, queue, FORMAT, Arc::clone(&health)).expect("bộ vẽ");
        gpu.attach_memory(&MemoryLedger::new()).expect("sổ");
        Some(Self { gpu, health })
    }

    /// Một khung có submit lúc `now`, theo thứ tự của `Renderer::render`; `viewport`: có một viewport 20×20.
    pub(crate) fn frame(&mut self, viewport: bool, now: Instant) {
        let mut list = DisplayList::new();
        if viewport {
            list.push_viewport(ViewportPrimitive::new(
                Rect::new(Point::default(), Size::new(20.0, 20.0)),
                Color::WHITE,
                DisplayList::new(),
            ));
        }
        self.gpu.open_texture_attempt();
        let target = surface_stand_in(&self.gpu.core.device, SIZE);
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        self.gpu.draw(&view, Color::BLACK, &list, None, 1.0, SIZE);
        self.gpu.submit_frame(&|| now);
    }

    /// Điểm kiểm ngoài khung lúc `now`: texture rảnh quá tuổi bị thả.
    pub(crate) fn fit(&mut self, now: Instant) {
        self.gpu.fit_memory(|| now);
    }

    /// GPU xong mọi việc, ngoài engine: callback chạy, chủ sổ chưa biết.
    pub(crate) fn finish_gpu(&self) {
        let waited = self.gpu.core.device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: None,
        });
        waited.expect("the GPU finishes");
    }

    /// Mất device thật; callback của nó có thể chạy ngay hoặc trong lần `poll` kế tiếp.
    pub(crate) fn destroy_device(&self) {
        self.gpu.core.device.destroy();
    }

    /// Byte của texture đã thả mà sổ pool còn chờ GPU.
    pub(crate) fn pending(&self) -> u64 {
        self.gpu.targets.book().ledger().pending_release()
    }

    pub(crate) fn withhold_reports(&mut self, withheld: bool) {
        self.gpu.targets.withhold_reports(withheld);
    }

    /// (số lần hẹn đã `poll`, số lần báo mất device cho sổ)
    pub(crate) fn counts(&self) -> (u64, u64) {
        self.gpu.targets.progress_counts()
    }

    pub(crate) fn reports(&self) -> Reports {
        Reports(self.gpu.targets.progress_cell())
    }
}
