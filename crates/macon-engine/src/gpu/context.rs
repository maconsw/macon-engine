//! Ngữ cảnh GPU: thiết bị, hàng đợi, pipeline hình và trạng thái riêng của một bộ vẽ (atlas chữ, pool
//! viewport, kế toán ngân sách, chẩn đoán). Việc vẽ nằm ở `draw.rs`, bề mặt cửa sổ ở `surface.rs`.

use std::sync::atomic::Ordering;

#[cfg(test)]
use crate::damage::Damage;
use crate::damage::DamageTracker;
use crate::memory::{CacheError, MemoryLedger};
use crate::profile::{FrameWork, ProfileLevel, add_ns};
use crate::resource::{Accounting, Diagnostics, ResourceStats};
use crate::time::Instant;

use super::frame_timer::FrameTimer;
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
    /// Timer GPU đồng bộ cũ (chỉ benchmark offscreen, `OffscreenRenderer::set_gpu_timing`); chỉ
    /// `OffscreenRenderer` tạo nó. Cửa sổ luôn `None`: đường cửa sổ không bao giờ chặn chờ GPU (QĐ-15).
    pub(crate) timer: Option<super::timer::GpuTimer>,
    pub(crate) acct: Accounting,
    /// Vòng timestamp không chặn của profiler; tạo lười ở lần thử đầu có `GpuTimings`.
    frame_timer: Option<FrameTimer>,
    /// Mức đo của lần thử đang chạy.
    pub(super) attempt_level: ProfileLevel,
    /// Bộ đếm và thời gian của lần thử đang chạy.
    pub(super) work: FrameWork,
    /// `buffers_created` và byte atlas đã ghi lúc lần thử bắt đầu.
    buffers_mark: u64,
    atlas_mark: u64,
    /// Bản ghi damage của lớp chính (ADR 0017 QĐ-8): khung trước và khung đang dựng.
    pub(super) damage: DamageTracker,
    /// Damage của lần vẽ gần nhất có ghi damage (mức đo khác `Off`): chỉ test đọc các hình chữ nhật ở
    /// đây (`FrameStats` chỉ có tổng).
    #[cfg(test)]
    pub(crate) last_damage: Damage,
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
        Self {
            core: GpuCore {
                device,
                queue,
                rect_pipeline,
            },
            text,
            viewports,
            timer: None,
            acct: Accounting::default(),
            frame_timer: None,
            attempt_level: ProfileLevel::default(),
            work: FrameWork::default(),
            buffers_mark: 0,
            atlas_mark: 0,
            damage: DamageTracker::default(),
            #[cfg(test)]
            last_damage: Damage::default(),
        }
    }

    /// Tạo timer GPU đồng bộ cũ (`OffscreenRenderer::set_gpu_timing`); chỉ `OffscreenRenderer` gọi. Không
    /// có tác dụng nếu device không có `TIMESTAMP_QUERY`.
    pub(crate) fn create_benchmark_timer(&mut self) {
        self.timer = super::timer::GpuTimer::new(&self.core.device, &self.core.queue);
    }

    /// Bắt đầu lần thử `attempt` ở mức `level`: đặt lại bộ đếm; với `GpuTimings` (và device có
    /// `TIMESTAMP_QUERY`, timer đồng bộ cũ không bật) nhận một bộ của vòng timestamp.
    pub(crate) fn begin_attempt(&mut self, attempt: u64, level: ProfileLevel) {
        self.attempt_level = level;
        self.work = FrameWork::default();
        self.buffers_mark = self.acct.buffers_created.load(Ordering::Relaxed);
        self.atlas_mark = self.text.uploaded_bytes();
        let legacy = self.timer.as_ref().is_some_and(|t| t.enabled);
        if level.gpu_times() && !legacy {
            if self.frame_timer.is_none() {
                self.frame_timer = FrameTimer::new(&self.core.device, &self.core.queue);
            }
            if let Some(timer) = &mut self.frame_timer {
                timer.begin(attempt);
            }
        }
    }

    /// Có đo thời gian CPU ở lần thử này không.
    pub(super) fn times(&self) -> bool {
        self.attempt_level.times()
    }

    /// Chỗ ghi timestamp cho render pass kế tiếp (vòng của profiler); `None` nếu không đo.
    pub(super) fn next_timed_pass(&mut self) -> Option<u32> {
        // Timer đồng bộ cũ đang bật thì nó đo pass này; vòng của profiler không đếm pass là "không đo".
        let legacy = self.timer.as_ref().is_some_and(|t| t.enabled);
        if !self.attempt_level.gpu_times() || legacy {
            return None;
        }
        self.frame_timer.as_mut().and_then(FrameTimer::next_pass)
    }

    /// Mô tả ghi timestamp cho một render pass: timer đồng bộ cũ nếu bật, nếu không thì chỗ `pass` của
    /// vòng profiler.
    pub(super) fn pass_timestamps(
        &self,
        pass: Option<u32>,
    ) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        self.timer
            .as_ref()
            .and_then(|t| t.pass_writes())
            .or_else(|| pass.and_then(|p| self.frame_timer.as_ref().and_then(|t| t.writes(p))))
    }

    /// Submit phần resolve timestamp của lần thử (gọi sau lần submit vẽ cuối, trước present). Không chờ.
    pub(crate) fn submit_frame_timing(&mut self) {
        if let Some(timer) = &mut self.frame_timer {
            timer.submit(&self.core.device, &self.core.queue);
        }
    }

    /// Đo thời gian CPU của `f` vào `field` nếu lần thử có đo thời gian.
    pub(super) fn timed<T>(
        &mut self,
        field: fn(&mut FrameWork) -> &mut Option<u64>,
        f: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let started = self.times().then(Instant::now);
        let out = f(self);
        if let Some(started) = started {
            add_ns(field(&mut self.work), started.elapsed());
        }
        out
    }

    /// Kết thúc lần thử: submit timestamp còn treo, thu mẫu GPU đã sẵn sàng (KHÔNG chờ) và trả bộ đếm.
    pub(crate) fn end_attempt(&mut self) -> FrameWork {
        self.submit_frame_timing();
        let mut work = self.work;
        if let Some(timer) = &mut self.frame_timer {
            // Chỉ lần thử ở `GpuTimings` có pass "không đo"; mức thấp hơn không đếm gì.
            let untimed = timer.take_untimed();
            if self.attempt_level.gpu_times() {
                work.gpu_passes_untimed = untimed;
            }
            // Luôn thu mẫu đã sẵn sàng, kể cả sau khi hạ mức (vòng query không rò); `FrameProfiler::finish`
            // quyết định mức nào được công bố chúng.
            let harvest = timer.harvest(&self.core.device);
            work.gpu = harvest.newest;
            work.gpu_samples_dropped = harvest.dropped;
        }
        work.buffers_created = self
            .acct
            .buffers_created
            .load(Ordering::Relaxed)
            .saturating_sub(self.buffers_mark);
        work.bytes_uploaded = work
            .instance_bytes
            .saturating_add(self.text.uploaded_bytes().saturating_sub(self.atlas_mark));
        self.work = FrameWork::default();
        work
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
    /// texture surface (cửa sổ) + đích trung gian của bề mặt `PostMultiplied` (byte thực, nếu đang giữ).
    pub(super) fn gpu_bytes_held(&self) -> u64 {
        super::text_render::ATLAS_BYTES
            .saturating_add(self.text.color_atlas_bytes())
            .saturating_add(self.viewports.bytes())
            .saturating_add(self.acct.surface_bytes)
            .saturating_add(self.acct.staging_bytes)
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

    /// Số nhánh segment damage đã dùng lại nguyên từ khung trước (chỉ test).
    #[cfg(test)]
    pub(crate) fn damage_reused(&self) -> u64 {
        self.damage.reused
    }

    /// Làm atlas glyph hết chỗ (chỉ test): glyph CHƯA có trong atlas ở lần vẽ sau làm atlas đầy giữa khung.
    #[cfg(test)]
    pub(crate) fn fill_glyph_atlas(&mut self) {
        self.text.fill_atlas();
    }

    /// Như `headroom` nhưng tách `(gpu, cpu)` (xem `Accounting::headroom_split`).
    pub(super) fn headroom_split(&self, used_here: u64) -> (u64, u64) {
        self.acct.headroom_split(self.gpu_bytes_held(), used_here)
    }

    /// Tổng các bộ đếm "đã bỏ" (cộng dồn, chỉ tăng trong một lần vẽ): khác nhau trước/sau một lần vẽ nghĩa
    /// là lần vẽ đó có primitive/glyph bị bỏ vì ngân sách, atlas hoặc cache glyph đầy. KHÔNG gồm
    /// `glyphs_unsupported` và viewport bỏ vì rỗng/quá cỡ/lồng (tất định theo list, không làm ảnh lệch).
    pub(super) fn drop_mark(&self) -> u64 {
        let d = &self.acct.diagnostics;
        d.over_budget
            .saturating_add(d.rects_dropped)
            .saturating_add(d.glyphs_dropped)
            .saturating_add(self.text.glyphs_dropped())
            .saturating_add(self.text.texts_skipped())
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

#[cfg(test)]
mod tests {
    use super::*;

    /// QĐ-15: bộ vẽ dựng bằng `Gpu::new` (đường cửa sổ dùng đúng hàm này) không có timer đồng bộ cũ,
    /// nên `GpuTimer::collect` (chờ GPU) không bao giờ chạy trên đường cửa sổ; profiler chỉ dùng vòng không
    /// chặn, kể cả ở `GpuTimings`.
    #[test]
    fn window_gpu_has_no_blocking_timer() {
        // Khoá GPU toàn cục + watchdog (khai báo trước nên huỷ sau cùng, sau cả device): xem `gpu::lock`.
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
            eprintln!("SKIPPED: no software adapter");
            return;
        };
        let timestamps = adapter.features() & wgpu::Features::TIMESTAMP_QUERY;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_features: timestamps,
            ..Default::default()
        }))
        .expect("device");
        let mut gpu = Gpu::new(device, queue, wgpu::TextureFormat::Rgba8UnormSrgb);
        assert!(gpu.timer.is_none(), "Gpu::new không được tạo timer đồng bộ");
        gpu.begin_attempt(1, ProfileLevel::GpuTimings);
        let work = gpu.end_attempt();
        assert!(gpu.timer.is_none());
        assert_eq!(work.passes, 0);
        assert_eq!(work.gpu, None, "lần thử không vẽ gì thì không có mẫu");
    }
}
