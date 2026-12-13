//! Ngữ cảnh GPU: thiết bị, hàng đợi, pipeline hình và trạng thái riêng của một bộ vẽ (atlas chữ, pool
//! viewport, kế toán ngân sách, chẩn đoán). Việc vẽ nằm ở `draw.rs`, bề mặt cửa sổ ở `surface.rs`.

use crate::memory::{CacheError, MemoryLedger};
use crate::resource::{Accounting, Diagnostics, ResourceStats};

use super::pipeline::create_rect_pipeline;
use super::text_render::TextRenderer;
use super::viewport::ViewportPool;

/// Phần GPU không gắn với một bộ vẽ cụ thể: thiết bị, hàng đợi và pipeline hình. Tách riêng để một
/// thiết bị có thể phục vụ nhiều bộ vẽ về sau (xem E4_RESOURCE.md 3.5); hiện mỗi `Gpu` vẫn có một bản.
pub(crate) struct GpuCore {
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
    pub(super) rect_pipeline: wgpu::RenderPipeline,
}

/// Một bộ vẽ: `GpuCore` cộng trạng thái RIÊNG của nó (atlas chữ, pool viewport, kế toán ngân sách).
/// Dùng chung cho bề mặt cửa sổ và vẽ offscreen.
pub(crate) struct Gpu {
    pub(crate) core: GpuCore,
    pub(super) text: TextRenderer,
    pub(super) viewports: ViewportPool,
    /// Đo thời gian GPU (chỉ benchmark); `None` nếu device không hỗ trợ.
    pub(crate) timer: Option<super::timer::GpuTimer>,
    pub(crate) acct: Accounting,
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
        let timer = super::timer::GpuTimer::new(&device, &queue);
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

    /// Gắn pool viewport (cache `GpuLayer` của engine) vào sổ cái `ledger`.
    pub(crate) fn attach_memory(&mut self, ledger: &MemoryLedger) -> Result<(), CacheError> {
        self.viewports.attach(ledger)
    }

    /// Bỏ texture viewport đang giữ cho tới khi vừa hạn mức hiện tại trong sổ (hạn mức vừa giảm).
    pub(crate) fn fit_memory(&mut self) {
        self.viewports.fit_to_quota();
    }

    /// `true` nếu [`Gpu::fit_memory`] sẽ bỏ texture viewport (phần giữ vượt hạn mức hiện tại).
    pub(crate) fn memory_over_quota(&self) -> bool {
        self.viewports.over_quota()
    }

    /// Trả texture viewport đang rảnh cho GPU (khung trước dùng, khung này chưa cần).
    pub(crate) fn release_idle_viewports(&mut self) {
        self.viewports.release_idle();
    }

    /// Byte GPU đang giữ cố định: atlas glyph R8 + atlas màu RGBA (nếu đã tạo) + texture viewport + ước tính
    /// texture surface (cửa sổ).
    pub(super) fn gpu_bytes_held(&self) -> u64 {
        super::text_render::ATLAS_BYTES
            .saturating_add(self.text.color_atlas_bytes())
            .saturating_add(self.viewports.bytes())
            .saturating_add(self.acct.surface_bytes)
    }

    /// Atlas màu có dùng được cho lớp đang dựng (đã có instance `used_here` byte) không: đã tồn tại thì
    /// phải, chưa thì chỉ khi `COLOR_ATLAS_BYTES` vừa tổng ngân sách GPU/CPU. Kiểm TRƯỚC khi cấp phát.
    pub(super) fn color_atlas_fits(&self, used_here: u64) -> bool {
        self.text.has_color_atlas()
            || self.acct.viewport_fits(
                self.gpu_bytes_held(),
                used_here,
                super::text_render::COLOR_ATLAS_BYTES,
            )
    }

    /// Byte instance còn có thể thêm vào lớp hiện tại (xem `Accounting::headroom`); tính lại mỗi lần gọi
    /// nên phản ánh texture viewport vừa tạo giữa chừng.
    pub(super) fn headroom(&self, used_here: u64) -> u64 {
        self.acct.headroom(self.gpu_bytes_held(), used_here)
    }

    /// Như `headroom` nhưng tách `(gpu, cpu)` (xem `Accounting::headroom_split`).
    pub(super) fn headroom_split(&self, used_here: u64) -> (u64, u64) {
        self.acct.headroom_split(self.gpu_bytes_held(), used_here)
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
}
