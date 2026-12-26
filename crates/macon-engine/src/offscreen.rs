//! Vẽ display list ra ảnh RGBA không cần cửa sổ (screenshot, ảnh golden).

use std::collections::VecDeque;
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;
use std::sync::{OnceLock, mpsc};

use crate::display_list::DisplayList;
use crate::error::Error;
use crate::geometry::{Color, Size};
#[cfg(test)]
use crate::gpu::frame_fault;
pub(crate) use crate::gpu::{Card, CreateError}; // Cho `headless`, vốn không import `gpu`.
#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) use crate::gpu::{Fault, FaultPoint, REFUSE_DROP, arm_fault}; // Cho test của `headless`, vốn không import `gpu`.
use crate::gpu::{
    Gpu, Released, check_card, checked_target_size, lock_gpu, lock_gpu_unless_stuck, require_msaa,
    safe_to_drop, scene_readers, wgpu_instance,
};
use crate::graphics::image::DecodedImage;
use crate::graphics::msaa::Msaa;
use crate::graphics::quads::{Quad, QuadEdges, QuadGroupHandle};
use crate::graphics::scene3d::{MeshData, MeshHandle, MeshStatus};
use crate::graphics::texture::{TextureFailure, TextureHandle, TextureInfo, TextureStatus};
use crate::memory::MemoryLedger;
use crate::profile::{
    FrameAttemptOutcome, FrameProfiler, FrameStats, FrameWork, ProfileLevel, TextCounters,
};
use crate::resource::{Handover, ResourceBudget};
use crate::runtime::event::PlatformEvent;
use crate::runtime::resources::TextureTurns;
use crate::text::TextSystem;
use crate::time::Instant;

/// Định dạng đích: sRGB 8 bit, cùng đường chuyển tuyến tính→sRGB như bề mặt cửa sổ.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// Watchdog cho test ngoài module này không được import `gpu` (vd. `headless`).
#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) use crate::gpu::test_watchdog;

#[cfg(test)]
thread_local! {
    /// Móc test: lần thử kế tiếp trên luồng này coi như error scope báo lỗi (sau khi ảnh đã vẽ), để kiểm
    /// `R` thành Cũ mà không phải gây lỗi GPU thật.
    static FORCE_SCOPE_ERROR: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Móc test: bộ vẽ tạo trên luồng này xin device KHÔNG có storage buffer nào (giới hạn thật của device
    /// thật), để kiểm phương án lùi "device không hỗ trợ" của gradient.
    static NO_STORAGE_BUFFERS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Móc test: bộ vẽ tạo trên luồng này xin device có storage buffer ở fragment nhưng binding chỉ
    /// [`SMALL_STORAGE_BINDING`] byte (giới hạn thật của device thật): vẽ được bản ghi path 32 B, không vẽ được gradient
    /// lớn nhất (WP-PATH 3.8 bước 3, lùi `Unsupported`).
    static SMALL_STORAGE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Móc test: adapter của bộ vẽ tạo trên luồng này coi như không có 4 mẫu ở định dạng đích (mọi adapter thật có:
    /// WebGPU bảo đảm cho `Rgba8UnormSrgb`).
    static NO_MSAA: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Móc test: device của bộ vẽ tạo kế tiếp trên luồng này mất ngay trước khi `new` trả về.
    static LOSE_NEW_DEVICE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Cờ khả năng của định dạng đích trên `adapter` (dưới móc test `NO_MSAA`: không có 4 mẫu).
fn target_features(adapter: &wgpu::Adapter) -> wgpu::TextureFormatFeatureFlags {
    let flags = adapter.get_texture_format_features(FORMAT).flags;
    #[cfg(test)]
    if NO_MSAA.with(std::cell::Cell::get) {
        return flags - wgpu::TextureFormatFeatureFlags::MULTISAMPLE_X4;
    }
    flags
}

/// Giới hạn xin khi tạo device: mặc định của wgpu (dưới móc test `NO_STORAGE_BUFFERS`: không storage buffer).
fn required_limits() -> wgpu::Limits {
    #[cfg(test)]
    if NO_STORAGE_BUFFERS.with(std::cell::Cell::get) {
        return wgpu::Limits {
            max_storage_buffers_per_shader_stage: 0,
            max_storage_buffers_in_vertex_stage: 0,
            max_storage_buffers_in_fragment_stage: 0,
            max_dynamic_storage_buffers_per_pipeline_layout: 0,
            ..wgpu::Limits::default()
        };
    }
    #[cfg(test)]
    if SMALL_STORAGE.with(std::cell::Cell::get) {
        return wgpu::Limits {
            max_storage_buffer_binding_size: SMALL_STORAGE_BINDING,
            ..wgpu::Limits::default()
        };
    }
    wgpu::Limits::default()
}

/// Binding storage (byte) của device dưới móc test `SMALL_STORAGE`: 16 bản ghi path, nhỏ hơn gradient lớn nhất
/// (`16 + 20 · 32` = 656 B).
#[cfg(test)]
pub(crate) const SMALL_STORAGE_BINDING: u64 = 512;

/// Giữ `Gpu` và đảm bảo nó bị huỷ khi đang giữ khoá toàn cục.
struct Serialized(Option<Gpu>);

impl std::ops::Deref for Serialized {
    type Target = Gpu;
    fn deref(&self) -> &Gpu {
        self.0.as_ref().expect("gpu only taken in drop")
    }
}

impl std::ops::DerefMut for Serialized {
    fn deref_mut(&mut self) -> &mut Gpu {
        self.0.as_mut().expect("gpu only taken in drop")
    }
}

impl Drop for Serialized {
    fn drop(&mut self) {
        let gpu = self.0.take();
        match lock_gpu_unless_stuck() {
            Some(_guard) => drop(gpu),
            // Để rò: chờ khoá có thể là chờ mãi, thả ngoài khoá có thể crash.
            None => std::mem::forget(gpu),
        }
    }
}

impl Serialized {
    /// Thả `Gpu` đã mất device, hoặc để rò nó nếu thả sẽ làm sập hay treo tiến trình (`gpu/release.rs`).
    fn release(mut self) -> Released {
        let Some(gpu) = self.0.take() else {
            return Ok(());
        };
        let _guard = lock_gpu();
        let safe = safe_to_drop(&gpu.core.device);
        if safe.is_ok() {
            drop(gpu);
        } else {
            std::mem::forget(gpu);
        }
        safe
    }
}

/// Cấu hình vẽ offscreen.
///
/// `#[non_exhaustive]`: bên ngoài crate không dựng bằng struct literal (kể cả `..mặc định`); dùng
/// `OffscreenConfig::new()`, để thêm trường sau này không làm hỏng mã dùng.
///
/// ```compile_fail,E0639
/// use macon_engine::offscreen::OffscreenConfig;
///
/// let _ = OffscreenConfig { prefer_software: true };
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct OffscreenConfig {
    /// Ép dùng adapter phần mềm (WARP/lavapipe) để kết quả ổn định giữa các máy.
    pub prefer_software: bool,
    /// Mức đo của profiler cho mọi lần `render` (xem [`OffscreenRenderer::last_frame_stats`]). Mặc định
    /// `ProfileLevel::Counters`.
    pub profile_level: ProfileLevel,
    /// Bật render target bền vững `R` (damage rendering, ADR 0017 QĐ-9). Mặc định `false`: mọi khung vẽ
    /// thẳng lên đích như trước. Xem [`OffscreenConfig::with_retained_target`].
    pub retained_target: bool,
    /// Số mẫu mỗi pixel khi vẽ. Mặc định `Msaa::Off`. Xem [`OffscreenConfig::with_msaa`].
    pub msaa: Msaa,
}

impl OffscreenConfig {
    /// Cấu hình mặc định: không ép adapter phần mềm, nên dùng chính sách chọn adapter mặc định của hệ thống
    /// đồ họa (thường là phần cứng, nhưng không bảo đảm nếu máy chỉ có adapter phần mềm). Giống
    /// `OffscreenConfig::default()`.
    ///
    /// ```
    /// use macon_engine::offscreen::OffscreenConfig;
    ///
    /// let config = OffscreenConfig::new().with_prefer_software(true);
    /// assert!(config.prefer_software);
    /// assert!(!OffscreenConfig::new().prefer_software);
    /// ```
    pub const fn new() -> Self {
        Self {
            prefer_software: false,
            profile_level: ProfileLevel::Counters,
            retained_target: false,
            msaa: Msaa::Off,
        }
    }

    /// Đặt có ép dùng adapter phần mềm (WARP/lavapipe) hay không.
    #[must_use]
    pub const fn with_prefer_software(mut self, prefer_software: bool) -> Self {
        self.prefer_software = prefer_software;
        self
    }

    /// Đặt mức đo của profiler (ADR 0017 QĐ-14). Ở `GpuTimings`, thời gian GPU của một lần `render` có
    /// ngay trong `FrameStats` của chính lần đó (offscreen vốn chờ GPU lúc đọc ảnh về), nếu adapter có
    /// `TIMESTAMP_QUERY` và [`OffscreenRenderer::set_gpu_timing`] không bật.
    ///
    /// ```
    /// use macon_engine::offscreen::OffscreenConfig;
    /// use macon_engine::profile::ProfileLevel;
    ///
    /// let config = OffscreenConfig::new().with_profile_level(ProfileLevel::Off);
    /// assert_eq!(config.profile_level, ProfileLevel::Off);
    /// assert_eq!(OffscreenConfig::new().profile_level, ProfileLevel::Counters);
    /// ```
    #[must_use]
    pub const fn with_profile_level(mut self, level: ProfileLevel) -> Self {
        self.profile_level = level;
        self
    }

    /// Turns the retained target `R` on or off (ADR 0017 QĐ-9). Off by default.
    ///
    /// With `R`, each `render` keeps the previous image and picks the cheapest path that gives the same image
    /// as drawing directly. Tests compare the two byte for byte, so far only on lavapipe (software Vulkan), not
    /// on a hardware GPU or WARP:
    ///
    /// - nothing changed: copy `R` to the image (`RenderPath::RetainedCopyOnly`);
    /// - a small part changed: redraw only the damaged regions of `R`, then copy
    ///   (`RenderPath::RetainedPartial`);
    /// - otherwise: redraw all of `R`, then copy (`RenderPath::RetainedFull`), or draw directly
    ///   (`RenderPath::Direct`) when `R` cannot be allocated, when the size changes, or when large damage
    ///   lasts for several frames.
    ///
    /// Damage is only tracked from [`ProfileLevel::Counters`]; at `Off` every frame counts as fully changed.
    /// A frame whose main layer uses 4 samples is never partial. Instances are still built and uploaded for
    /// the whole list, so a partial frame saves GPU drawing, not the CPU work of building the list.
    ///
    /// `R` has the size of the image, 4 bytes per pixel, and counts against [`ResourceBudget`] and the memory
    /// ledger (cache `macon.scene_target`, kind `GpuLayer`). When space runs out, `R` is dropped before any
    /// primitive is. `FrameStats` reports the path taken and the state of `R`.
    ///
    /// The "large damage" threshold and the frame counts are TEMPORARY internal values: they cannot be
    /// configured, are not part of the stable API and may change. Do not rely on them.
    ///
    /// ```
    /// use macon_engine::offscreen::OffscreenConfig;
    ///
    /// let config = OffscreenConfig::new().with_retained_target(true);
    /// assert!(config.retained_target);
    /// assert!(!OffscreenConfig::new().retained_target);
    /// ```
    #[must_use]
    pub const fn with_retained_target(mut self, enabled: bool) -> Self {
        self.retained_target = enabled;
        self
    }

    /// Đặt số mẫu mỗi pixel (MSAA) cho mọi lần `render`. [`Msaa::X4`] và [`Msaa::Auto`] cần adapter hỗ trợ: không thì
    /// [`OffscreenRenderer::new`] trả [`Error::Unsupported`]. Xem [`Msaa`] về chi phí và khung thiếu ngân sách.
    ///
    /// ```
    /// use macon_engine::graphics::msaa::Msaa;
    /// use macon_engine::offscreen::OffscreenConfig;
    ///
    /// let config = OffscreenConfig::new().with_msaa(Msaa::X4);
    /// assert_eq!(config.msaa, Msaa::X4);
    /// assert_eq!(OffscreenConfig::new().msaa, Msaa::Off);
    /// ```
    #[must_use]
    pub const fn with_msaa(mut self, msaa: Msaa) -> Self {
        self.msaa = msaa;
        self
    }
}

/// Ảnh 8 bit sRGB, alpha thẳng (không nhân trước), hàng liên tục không đệm, gốc ở góc trên-trái. Ảnh do
/// [`OffscreenRenderer`] hay runner headless TRẢ VỀ có RGB 0 ở mọi pixel alpha 0; các trường là công khai
/// nên ảnh tự dựng hoặc đã sửa không có bảo đảm đó.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    /// Chiều rộng (pixel).
    pub width: u32,
    /// Chiều cao (pixel).
    pub height: u32,
    /// `width * height * 4` byte RGBA.
    pub rgba: Vec<u8>,
}

impl Image {
    /// Pixel RGBA tại `(x, y)`; panic nếu ngoài ảnh.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        assert!(
            x < self.width && y < self.height,
            "pixel ({x}, {y}) ngoài ảnh"
        );
        let i = ((y * self.width + x) * 4) as usize;
        [
            self.rgba[i],
            self.rgba[i + 1],
            self.rgba[i + 2],
            self.rgba[i + 3],
        ]
    }

    /// Chênh lệch lớn nhất trên một kênh giữa hai ảnh; `None` nếu khác kích thước.
    pub fn max_channel_diff(&self, other: &Self) -> Option<u8> {
        if self.width != other.width || self.height != other.height {
            return None;
        }
        self.rgba
            .iter()
            .zip(&other.rgba)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
    }

    /// Ghi ảnh ra tệp PNG.
    pub fn write_png(&self, path: impl AsRef<Path>) -> Result<(), Error> {
        let io = |e: &dyn std::fmt::Display| Error::Image(e.to_string());
        let file = File::create(path.as_ref()).map_err(|e| io(&e))?;
        let mut encoder = png::Encoder::new(BufWriter::new(file), self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| io(&e))?;
        writer.write_image_data(&self.rgba).map_err(|e| io(&e))
    }
}

/// Vẽ ra texture riêng rồi đọc về CPU.
pub struct OffscreenRenderer {
    gpu: Serialized,
    card: Card,
    /// ADAPTER đã tạo device của bộ vẽ này có `TIMESTAMP_QUERY` không, dù device có xin nó hay không (chỉ test: ca timer
    /// chỉ được bỏ qua vì adapter).
    #[cfg(test)]
    adapter_timestamps: bool,
    /// Id và `FrameStats` của các lần `render` công khai (mỗi lần gọi là một lần thử).
    profiler: FrameProfiler,
}

impl OffscreenRenderer {
    /// Creates a renderer.
    ///
    /// # Errors
    ///
    /// - `Error::NoAdapter` if the machine has no suitable adapter, and always on `wasm32` (not supported on the web yet:
    ///   creation and image readback block the thread here, ADR 0018 E-W1).
    /// - `Error::Unsupported` if the configuration asks for [`Msaa::X4`] and the adapter cannot draw 4 samples in the
    ///   image format (the message names the adapter and the format).
    /// - `Error::DeviceLost` if the GPU device is lost during creation.
    /// - `Error::Device` if creating the device fails for another reason. Also if a window of this process closed without
    ///   waiting any longer for its GPU, and that release has still not finished: the driver hangs inside it, or it is
    ///   queued behind another renderer. A GPU that merely never finishes its work does not count: the engine leaks the
    ///   old device after a bounded wait, and this function then tries to create a new one as usual.
    pub fn new(config: OffscreenConfig) -> Result<Self, Error> {
        Self::open(config, true).map_err(|e| e.error)
    }

    /// Như [`new`](Self::new), lỗi kèm card đã chọn. `accept_software` là `false`: chỉ còn card phần mềm thì không nhận
    /// (`check_card`; headless tạo lại GPU).
    pub(crate) fn open(
        config: OffscreenConfig,
        accept_software: bool,
    ) -> Result<Self, CreateError> {
        // `block_on` không chạy được trên web: báo lỗi thay vì panic. `cfg!` để phần dưới vẫn được biên dịch.
        if cfg!(target_arch = "wasm32") {
            return Err(Error::NoAdapter(crate::error::WEB_UNSUPPORTED.into()).into());
        }
        let Some(_creating) = lock_gpu_unless_stuck() else {
            let why = "the driver is still releasing the GPU of a closed window";
            return Err(Error::Device(why.into()).into());
        };
        let instance = wgpu_instance()?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            force_fallback_adapter: config.prefer_software,
            ..Default::default()
        }))
        .map_err(|e| Error::NoAdapter(e.to_string()))?;
        let card = Card::of(&adapter.get_info());
        check_card(&card, accept_software)
            .and_then(|()| Self::on_adapter(config, &adapter, card.clone()))
            .map_err(|error| CreateError {
                error,
                card: Some(card),
            })
    }

    /// Phần của [`open`](Self::open) sau khi đã chọn adapter; người gọi giữ khoá GPU.
    fn on_adapter(
        config: OffscreenConfig,
        adapter: &wgpu::Adapter,
        card: Card,
    ) -> Result<Self, Error> {
        if config.msaa != Msaa::Off {
            require_msaa(target_features(adapter), &card.name, FORMAT)?;
        }
        #[cfg(test)]
        let adapter_timestamps = adapter.features().contains(wgpu::Features::TIMESTAMP_QUERY);
        // Timestamp query chỉ để benchmark; xin nếu adapter có, không có thì vẫn chạy.
        let timestamps = adapter.features() & wgpu::Features::TIMESTAMP_QUERY;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_features: timestamps,
            required_limits: required_limits(),
            ..Default::default()
        }))
        .map_err(|e| Error::Device(e.to_string()))?;
        let mut gpu = Gpu::new(device, queue, FORMAT)?;
        gpu.set_msaa(config.msaa);
        // `render` là một lần vẽ không có hạn khung: không hoãn path vì công của khung (WP-PATH 3.5); ảnh thiếu path
        // mà trả `Ok` trái I-P4. Mọi path vẫn chịu trần công của một path.
        gpu.set_path_frame_budget(None);
        // Dùng độc lập: pool viewport và `R` giữ một sổ cái riêng với hồ sơ mặc định (ADR 0017 QĐ-12).
        gpu.attach_memory(&MemoryLedger::new())
            .map_err(|e| Error::Budget(e.to_string()))?;
        gpu.retained
            .set_enabled(config.retained_target)
            .map_err(|e| Error::Budget(e.to_string()))?;
        gpu.create_benchmark_timer();
        #[cfg(test)]
        if LOSE_NEW_DEVICE.with(|f| f.replace(false)) {
            gpu.core.device.destroy();
            let _ = gpu.core.device.poll(wgpu::PollType::wait_indefinitely());
        }
        // Mất device lúc tạo không thành lỗi của lệnh nào, chỉ vào callback: đừng trả một bộ vẽ đã chết (ADR 0013 QĐ-9).
        gpu.check_device()?;
        Ok(Self {
            gpu: Serialized(Some(gpu)),
            card,
            #[cfg(test)]
            adapter_timestamps,
            profiler: FrameProfiler::new(config.profile_level),
        })
    }

    /// Chuyển cache của bộ vẽ (pool viewport) sang sổ cái `ledger` của runner headless. Đổi sổ bỏ
    /// texture viewport đang giữ (huỷ tài nguyên GPU) nên giữ khoá GPU như `render`.
    pub(crate) fn attach_memory(&mut self, ledger: &MemoryLedger) -> Result<(), Error> {
        let _gpu = lock_gpu();
        self.gpu
            .attach_memory(ledger)
            .map_err(|e| Error::Budget(e.to_string()))
    }

    /// Cho cache của bộ vẽ đuổi về dưới hạn mức hiện tại trong sổ và thả texture rảnh đã quá `T_IDLE`
    /// (SDK mục 7.1: "ở khung hay sự kiện kế tiếp"). Thả texture là huỷ tài nguyên GPU nên giữ khoá GPU như
    /// `render`; không có gì để thả thì không chờ khoá (runner gọi sau mỗi sự kiện, không nên chờ bộ vẽ ở luồng
    /// khác). Chi phí khi không có gì để thả: O(1), so mốc hết tuổi lưu sẵn của pool với `now` (đọc `now`
    /// một lần, chỉ khi pool có ô rảnh) và đọc cờ vượt hạn mức. `now`: nguồn thời gian của host cho pool
    /// target (WP-RT1 3.2; headless truyền đồng hồ của vòng lặp), gọi tối đa một lần. Cache lưới path (CPU) theo
    /// mức áp lực của sổ ở mỗi lần gọi, không cần khoá.
    pub(crate) fn fit_memory(&mut self, now: impl FnOnce() -> Instant) {
        // Cache lưới path và ảnh glyph chỉ ở CPU: theo mức áp lực của sổ mà không chờ khoá GPU.
        self.gpu.fit_cpu_memory();
        let deadline = self.gpu.idle_deadline();
        let mut clock = Some(now);
        let t = deadline.and_then(|_| clock.take()).map(|now| now());
        let expired = deadline.zip(t).is_some_and(|(deadline, t)| t >= deadline);
        if expired || self.gpu.memory_over_quota() {
            let _gpu = lock_gpu();
            self.gpu
                .fit_memory(move || t.or_else(|| clock.map(|now| now())).expect("đồng hồ"));
        }
    }

    /// Trả mọi target rảnh của pool cho GPU, dưới khoá GPU: thả texture ngoài khoá có thể chạy cùng lúc với một luồng khác
    /// đang tạo device (`gpu/lock.rs`).
    #[cfg(test)]
    fn release_idle_targets(&mut self) {
        let _gpu = lock_gpu();
        self.gpu.release_idle_viewports();
    }

    /// Đổi mức đo của profiler cho các lần `render` sau (như [`OffscreenConfig::with_profile_level`]).
    pub fn set_profile_level(&mut self, level: ProfileLevel) {
        self.profiler.set_level(level);
    }

    /// `FrameStats` của lần `render` gần nhất (`FrameStats::default()` nếu chưa gọi). Mỗi lần gọi
    /// `render` là một lần thử (`frame_attempt_id` tăng một, kể cả khi lỗi); `presented_frame_id` chỉ tăng
    /// khi `render` trả ảnh `Ok` (`outcome` `Presented`, ngược lại `Failed`).
    pub fn last_frame_stats(&self) -> FrameStats {
        self.profiler.last()
    }

    /// Số liệu tài nguyên hiện tại (đo vòng đời cache/pool).
    pub fn resource_stats(&self) -> crate::resource::ResourceStats {
        self.gpu.stats()
    }

    /// Bật/tắt đo thời gian GPU (chỉ cho benchmark: mỗi `render` chờ GPU xong để đọc số). Mỗi render pass của
    /// khung có một cặp timestamp riêng trong lần submit duy nhất của khung; tối đa 2.048 pass mỗi khung được đo,
    /// pass vượt trần không được đo. Trả về `false` nếu adapter không hỗ trợ timestamp query.
    pub fn set_gpu_timing(&mut self, enabled: bool) -> bool {
        match &mut self.gpu.timer {
            Some(timer) => {
                timer.enabled = enabled;
                true
            }
            None => false,
        }
    }

    /// Tổng thời gian GPU (ns) của các render pass đã đo từ lần gọi trước; `None` nếu không hỗ trợ.
    pub fn take_gpu_time_ns(&mut self) -> Option<f64> {
        self.gpu.timer.as_mut().map(|t| t.take_total_ns())
    }

    /// Tên adapter đang dùng (để ghi vào log đo).
    pub fn adapter_name(&self) -> &str {
        &self.card.name
    }

    /// Vẽ `list` lên nền `clear`; ảnh có kích thước `ceil(size * scale_factor)` pixel (phần dư tới 1/256 px, do sai
    /// số `f32`, bị bỏ). `text` có thể là `None` nếu `list` không có chữ; ngược lại trả `Error::Font`.
    ///
    /// Mất thiết bị GPU (driver reset, device bị huỷ) đã được ghi nhận (callback mất device của wgpu đã chạy) trước
    /// lần kiểm ở đầu lần gọi ⇒ `Error::DeviceLost`, ở lần gọi này và mọi lần sau, kiểm TRƯỚC
    /// mọi việc chạm GPU: không vẽ, không panic, lần thử `Failed`, `R` (nếu bật) bị bỏ và trả sổ. Bộ vẽ không tạo lại
    /// device: tạo `OffscreenRenderer` mới.
    ///
    /// Lỗi GPU giữa lần vẽ được kiểm MỘT lần, sau khi vẽ và đọc byte về, trước khi dựng ảnh. Có lỗi thì không trả ảnh, và
    /// lỗi trả về là lỗi đầu tiên có trong thứ tự:
    ///
    /// 1. GPU hết bộ nhớ (ngân sách không biết VRAM thật) ⇒ `Error::Budget`, kể cả khi device cũng đã mất: khi đó lần gọi
    ///    sau trả `Error::DeviceLost`;
    /// 2. mất device đã được ghi nhận tới lần kiểm này ⇒ `Error::DeviceLost`;
    /// 3. lỗi validation ⇒ `Error::Device`.
    ///
    /// Mất device được ghi nhận SAU lần kiểm này (lúc `render` đang dựng ảnh) không đổi kết quả của lần gọi: ảnh đã đọc
    /// xong vẫn được trả, lần gọi sau trả `Error::DeviceLost`. Sau lỗi, bộ vẽ không dùng lại các tài nguyên có thể đã hỏng; nếu
    /// device còn thì lần gọi sau tạo lại chúng.
    pub fn render(
        &mut self,
        list: &DisplayList,
        size: Size,
        scale_factor: f32,
        clear: Color,
        mut text: Option<&mut TextSystem>,
    ) -> Result<Image, Error> {
        let level = self.profiler.level();
        let attempt = self
            .profiler
            .begin(Instant::now, TextCounters::read(text.as_deref(), level));
        let (result, work) = self.render_attempt(
            attempt,
            level,
            list,
            size,
            scale_factor,
            clear,
            text.as_deref_mut(),
            &Instant::now,
        );
        let outcome = if result.is_ok() {
            FrameAttemptOutcome::Presented
        } else {
            FrameAttemptOutcome::Failed
        };
        let text = TextCounters::read(text.as_deref(), level);
        self.profiler.finish(outcome, work, text, Instant::now);
        result
    }

    /// Một lần thử khung có id `attempt` do người gọi cấp (headless dùng id của vòng lặp, QĐ-14.1): vẽ như
    /// `render` và trả kèm bộ đếm/thời gian của lần thử. Không đụng tới `last_frame_stats`. `now` là nguồn thời
    /// gian của host cho pool target (WP-RT1 3.2): `render` truyền `Instant::now`, headless truyền đồng hồ của
    /// vòng lặp (ảo ở `TimeMode::Virtual`).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render_attempt(
        &mut self,
        attempt: u64,
        level: ProfileLevel,
        list: &DisplayList,
        size: Size,
        scale_factor: f32,
        clear: Color,
        text: Option<&mut TextSystem>,
        now: &dyn Fn() -> Instant,
    ) -> (Result<Image, Error>, FrameWork) {
        let _gpu = lock_gpu();
        // Kết quả GPU của các thao tác texture từ lần vẽ trước (ADR 0013 QĐ-5: offscreen phân giải ở
        // lần `render` kế tiếp). Báo cáo trạng thái ở lại trong hàng; damage đã được đánh dấu cho khung kế tiếp.
        self.gpu.open_texture_attempt();
        // Mất device (issue #128): kiểm TRƯỚC mọi việc chạm device (tạo timer, error scope, đích, buffer). Device còn:
        // một lần đọc nguyên tử. Mất device đã được callback ghi nhận: `Error::DeviceLost` ở lần thử này và mọi lần sau,
        // không panic. Device mất sau lần kiểm này: kiểm lại ở cuối lần thử.
        #[cfg(test)]
        let check = !crate::gpu::retained_mutated(crate::gpu::Mutation::NoDeviceCheck);
        #[cfg(not(test))]
        let check = true;
        #[cfg(test)]
        let late_check =
            crate::gpu::retained_mutated(crate::gpu::Mutation::DeviceCheckAfterBeginAttempt);
        #[cfg(not(test))]
        let late_check = false;
        if late_check {
            self.gpu.begin_attempt(attempt, level);
        }
        if check && let Err(e) = self.gpu.check_device() {
            return (Err(e), self.lost_attempt());
        }
        // `ResourceBudget` không biết VRAM thật: bắt lỗi hết bộ nhớ (và lỗi validation đi kèm do tài
        // nguyên không tạo được) của GPU thành `Error` thay vì để wgpu panic.
        let device = self.gpu.core.device.clone();
        let validation_scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let memory_scope = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        // Trong scope: lần đầu ở `GpuTimings` tạo timer GPU.
        if !late_check {
            self.gpu.begin_attempt(attempt, level);
        }
        // Lần thử đi qua máy trạng thái của `R` khi cờ bật, hoặc cờ vừa tắt mà `R` còn (khung này bỏ `R`).
        // Quyết MỘT lần, trước mọi bước có thể thả `R`: cờ tắt và `R` vắng ⇒ `R` không thể xuất hiện trong
        // lần thử, lần thử không chạm máy trạng thái (như trước E-D3).
        // Khung có tấm nền đọc cảnh cũng đi qua nó, kể cả khi cờ tắt. Cờ tắt thì `R` ở lại sau tấm nền chỉ tới hạn của nó.
        if !self.gpu.retained.enabled() && self.gpu.retained.in_use() {
            self.gpu.release_due_scene(now());
        }
        let through_scene = self.gpu.retained.enabled()
            || self.gpu.holds_scene()
            || self.reads_scene(list, size, scale_factor);
        // Sự kiện đầu lần thử của `R` (mất device, hạn mức tụt, ngân sách, cờ tắt) qua điểm duy nhất
        // `Gpu::scene_events`, TRƯỚC mọi đường trả sớm của `render_locked` (thiếu `TextSystem`, kích thước sai,
        // thiếu ngân sách): lần thử lỗi vẫn thả `R` và trả sổ (Codex ed3a-r4 #2). Cờ tắt và `R` vắng: không gọi.
        #[cfg(test)]
        let events = through_scene
            && !crate::gpu::retained_mutated(crate::gpu::Mutation::NoEventsBeforeEarlyReturn);
        #[cfg(not(test))]
        let events = through_scene;
        if events {
            self.gpu.scene_events();
        }
        let result = self.render_locked(list, size, scale_factor, clear, text, through_scene, now);
        // Trong scope: phần resolve timestamp còn treo (lần thử lỗi trước khi đọc ảnh) cũng được bắt lỗi.
        let mut work = self.gpu.end_attempt();
        let out_of_memory = pollster::block_on(memory_scope.pop());
        let validation = pollster::block_on(validation_scope.pop());
        #[cfg(test)]
        let out_of_memory = out_of_memory.or_else(frame_fault::take_out_of_memory);
        #[cfg(test)]
        let scope_error = out_of_memory.is_some()
            || validation.is_some()
            || FORCE_SCOPE_ERROR.with(|f| f.replace(false));
        #[cfg(not(test))]
        let scope_error = out_of_memory.is_some() || validation.is_some();
        // Mất device giữa lượt không vào scope nào của wgpu, chỉ vào callback: hỏi lại. Đây là lần kiểm CUỐI: mất device
        // ghi nhận sau dòng này thuộc lần thử kế (tài liệu của `render`).
        let device = self.gpu.check_device();
        let failed = scope_error || device.is_err();
        // Lỗi GPU trong lần thử ghi `R` ⇒ `R` Cũ (QĐ-9.1); khung sau gieo lại hoặc vẽ thẳng. Lần thử không
        // qua máy trạng thái: `R` vắng (mặc định của `FrameWork`).
        if through_scene {
            (work.scene_target, work.scene_target_bytes) = self.gpu.finish_scene(failed);
        }
        self.gpu.finish_attachments(failed);
        if failed {
            self.gpu.distrust_frame_resources();
        }
        // Chỉ lượt không lỗi mới có ảnh: lượt lỗi có thể đã không chạy pass nào, byte đọc về khi đó toàn 0 (issue #202).
        let result = match (out_of_memory, device, validation) {
            (Some(e), _, _) => Err(Error::Budget(format!("GPU out of memory: {e}"))),
            (None, Err(e), _) => Err(e),
            (None, Ok(()), Some(e)) => Err(Error::Device(format!("GPU validation error: {e}"))),
            (None, Ok(()), None) => result.map(|bytes| into_straight(bytes, clear.a >= 1.0)),
        };
        self.gpu.acct.clear_reservations();
        if result.is_ok() {
            // `read_back` đã chờ GPU xong mọi việc đã gửi: texture đã huỷ trước đó trả byte.
            self.gpu.textures.gpu_idle();
            self.gpu.quads.drain_progress();
            self.gpu.targets_gpu_idle();
            self.gpu.drain_meshes();
            if level.times() {
                work.presented_at = Some(Instant::now());
            }
        }
        (result, work)
    }

    /// Phần còn lại của lần thử trên device đã mất (issue #128, đã giữ khoá GPU): KHÔNG chạm device, chỉ việc CPU giữ
    /// trạng thái nhất quán như mọi lần thử trả sớm: sự kiện đầu lần thử của `R` (`Gpu::scene_events`: mất device
    /// thả `R` và trả sổ) rồi kết cục của lần thử với `R`. Cờ tắt và `R` vắng: không gì. Lần thử không vẽ, không
    /// submit: bộ đếm trống (`FrameWork::default()`), trừ trạng thái và byte của `R`.
    fn lost_attempt(&mut self) -> FrameWork {
        let mut work = FrameWork::default();
        // Cùng móc đột biến với đường trả sớm của `render_attempt`: đây cũng là một lần thử trả sớm.
        #[cfg(test)]
        let events = !crate::gpu::retained_mutated(crate::gpu::Mutation::NoEventsBeforeEarlyReturn);
        #[cfg(not(test))]
        let events = true;
        if self.gpu.retained.enabled() || self.gpu.holds_scene() {
            if events {
                self.gpu.scene_events();
            }
            (work.scene_target, work.scene_target_bytes) = self.gpu.finish_scene(false);
        }
        work
    }

    /// Damage của lần vẽ gần nhất có ghi damage (chỉ test: `FrameStats` chỉ có tổng).
    #[cfg(test)]
    pub(crate) fn last_damage(&self) -> crate::damage::Damage {
        self.gpu.last_damage.clone()
    }

    /// Bật/tắt `R` cho các lần `render` sau (chỉ test; API công khai chỉ có cờ lúc tạo).
    #[cfg(test)]
    pub(crate) fn set_retained_target(&mut self, enabled: bool) {
        self.gpu
            .retained
            .set_enabled(enabled)
            .expect("đăng ký cache macon.scene_target");
    }

    /// Đặt công tessellation tối đa mỗi khung (đơn vị của WP-PATH 3.5) cho các lần vẽ sau; `None` (mặc định của
    /// `render`) là không giới hạn. Headless đặt công của cửa sổ qua đây; test bật nó cho offscreen.
    pub(crate) fn set_path_frame_budget(&mut self, budget: Option<u64>) {
        self.gpu.set_path_frame_budget(budget);
    }

    /// Mở một lượt phát sự kiện texture (xem [`TextureTurns::open_turn`]); headless gọi.
    pub(crate) fn open_texture_turn(&mut self) -> u64 {
        let _gpu = lock_gpu();
        self.gpu.open_turn()
    }

    /// Sự kiện texture kế tiếp của lượt (xem [`TextureTurns::next_event`]).
    pub(crate) fn next_texture_event(&mut self, until: u64) -> Option<PlatformEvent> {
        self.gpu.next_event(until)
    }

    /// `Error::DeviceLost` nếu device đã mất. Device còn: một lần đọc nguyên tử.
    pub(crate) fn check_device(&self) -> Result<(), Error> {
        self.gpu.check_device()
    }

    /// Card mà bộ vẽ chạy trên đó.
    pub(crate) fn card(&self) -> &Card {
        &self.card
    }

    /// Thả bộ vẽ đã mất GPU. `Err`: thả sẽ làm sập hay treo tiến trình nên device bị để rò, vì lý do này.
    pub(crate) fn release(self) -> Released {
        self.gpu.release()
    }

    /// Phần được chép sang bộ vẽ thay bộ vẽ này.
    pub(crate) fn handover(&self) -> Handover {
        self.gpu.handover()
    }

    /// Bộ vẽ này thay một bộ vẽ đã mất GPU: nhận ngân sách và bộ đếm của nó.
    pub(crate) fn take_over(&mut self, handover: &Handover) {
        self.gpu.take_over(handover);
    }

    /// Cần một lượt phát sau mốc `after` không (xem [`TextureTurns::has_work`]).
    pub(crate) fn has_texture_work(&self, after: u64) -> bool {
        self.gpu.has_work(after)
    }

    /// Dùng công tessellation mỗi khung của cửa sổ (`FRAME_TESSELLATION_UNITS`) như bộ vẽ trên surface: headless gọi
    /// khi tạo bộ vẽ, để path quá công của khung được hoãn sang khung sau như ở cửa sổ (3.5).
    pub(crate) fn use_window_path_budget(&mut self) {
        self.set_path_frame_budget(Some(crate::gpu::FRAME_TESSELLATION_UNITS));
    }

    /// Lần vẽ gần nhất có path bị hoãn mà van redraw còn cho xin khung tiếp (WP-PATH 3.5, I-P11); headless đọc để tự
    /// xin khung.
    pub(crate) fn wants_path_frame(&self) -> bool {
        self.gpu.wants_path_frame()
    }

    /// Bộ vẽ tạo sau đó trên luồng này xin device không có storage buffer (chỉ test).
    #[cfg(test)]
    pub(crate) fn request_no_storage_buffers(enabled: bool) {
        NO_STORAGE_BUFFERS.with(|f| f.set(enabled));
    }

    /// Bộ vẽ tạo sau đó trên luồng này xin device có storage buffer nhưng binding chỉ [`SMALL_STORAGE_BINDING`] byte
    /// (chỉ test).
    #[cfg(test)]
    pub(crate) fn request_small_storage_binding(enabled: bool) {
        SMALL_STORAGE.with(|f| f.set(enabled));
    }

    /// Bộ vẽ tạo sau đó trên luồng này coi như adapter không có 4 mẫu ở định dạng đích (chỉ test).
    #[cfg(test)]
    pub(crate) fn pretend_no_msaa(enabled: bool) {
        NO_MSAA.with(|f| f.set(enabled));
    }

    /// Lần thử kế tiếp trên luồng này coi như error scope báo lỗi (chỉ test).
    #[cfg(test)]
    pub(crate) fn force_scope_error() {
        FORCE_SCOPE_ERROR.with(|f| f.set(true));
    }

    /// Ghi nhận mất device như callback của wgpu; device thật vẫn chạy tới khi bộ vẽ bị thả.
    pub(crate) fn simulate_device_lost(&self) {
        self.gpu.textures.simulate_device_lost();
    }

    /// Đổi `failures` với hàng đợi lỗi giả lập của kho texture (`TextureStore::swap_failures`); chỉ headless dùng.
    pub(crate) fn swap_texture_failures(&mut self, failures: &mut VecDeque<TextureFailure>) {
        self.gpu.textures.swap_failures(failures);
    }

    /// Vật canh của device (chỉ test): chết khi device của wgpu-core đã bị huỷ. Callback mất device không dùng được cho việc
    /// này: wgpu nhả nó ngay khi device mất (ADR 0014 9.13.6). Lỗi không vào scope nào vẫn làm test đỏ, như mặc định của wgpu.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) fn device_canary(&self) -> std::sync::Weak<()> {
        let held = std::sync::Arc::new(());
        let canary = std::sync::Arc::downgrade(&held);
        self.gpu
            .core
            .device
            .on_uncaptured_error(std::sync::Arc::new(move |error: wgpu::Error| {
                let _held = &held;
                panic!("uncaptured GPU error: {error}");
            }));
        canary
    }

    /// Một bản sao của device, để dựng một chỗ rò (chỉ test).
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) fn leaked_device(&self) -> Box<dyn std::any::Any> {
        Box::new(self.gpu.core.device.clone())
    }

    /// Byte của `R` theo sổ cái bộ nhớ, và có texture `R` không (chỉ test).
    #[cfg(test)]
    pub(crate) fn scene_ledger(&self) -> (Option<u64>, bool) {
        (
            self.gpu.retained.ledger_held(),
            self.gpu.has_scene_texture(),
        )
    }

    /// Đặt ngân sách tài nguyên TỔNG (xem [`ResourceBudget`]) cho các lần `render` sau và các lần tạo,
    /// cập nhật texture sau. Texture đã tạo không bị thu hồi khi ngân sách giảm.
    pub fn set_budget(&mut self, budget: ResourceBudget) {
        self.gpu.acct.budget = budget;
    }

    /// Tạo texture từ `image` (RGBA8 sRGB, alpha thẳng; lưu đã nhân alpha tuyến tính).
    ///
    /// Lỗi CPU trả `Err`: cạnh 0 hoặc vượt [`max_texture_dimension`] ⇒ `Error::InvalidSize`; không
    /// vừa [`ResourceBudget`] (cùng ngân sách với `render`) ⇒ `Error::Budget`; mất device ⇒
    /// `Error::DeviceLost`. Lời gọi làm việc GPU đồng bộ (tạo texture, ghi dữ liệu, lấy kết quả error
    /// scope của chính nó) nhưng không chờ GPU chép xong. Được nhận ⇒ texture là `Pending`; trạng thái công khai
    /// ([`TextureStatus`]) đổi ở lần [`render`](Self::render) hoặc [`flush_resources`](Self::flush_resources) kế tiếp,
    /// tuỳ lần nào tới trước. Vẽ texture bằng [`DisplayList::push_image`], kể cả khi còn `Pending`. Byte của texture tính vào
    /// `ResourceStats::gpu_bytes_held` tới khi huỷ.
    ///
    /// Lỗi trả về không đổi gì, trừ một tác dụng phụ có chủ đích: khi **chỉ** thiếu ngân sách GPU và
    /// byte của texture đã huỷ (đang chờ GPU) đủ bù, còn CPU tạm vừa, lời gọi chờ GPU xong việc đã
    /// gửi, lấy lại các byte đó rồi thử lại một lần; nếu lần thử lại vẫn lỗi (vd. không cấp được bộ
    /// đệm nhân alpha), byte đã lấy lại không quay về: `gpu_bytes_held` có thể đã giảm. Thiếu vì lý do
    /// khác (CPU tạm, ảnh lớn hơn cả phần sẽ lấy lại) thì không chờ. Mỗi lần chờ GPU có hạn 10 s; hết
    /// hạn ⇒ `Error::Budget`, không đổi gì. Dữ liệu tải lên chờ GPU chép (staging) không tính vào
    /// ngân sách. Khi còn dữ liệu chờ và lần ghi này sẽ đưa tổng vượt 64 MiB, lời gọi submit và chờ
    /// GPU trước khi ghi. Một lần ghi lớn hơn 64 MiB (vd. ảnh 8192² RGBA = 256 MiB) vẫn được nhận
    /// khi không còn gì chờ, nên trần thực tế là `max(64 MiB, cỡ một lần ghi)`: trần chặn tổng byte
    /// chờ tích lại qua nhiều lần ghi, không chặn cỡ của một lần ghi.
    ///
    /// ```no_run
    /// use macon_engine::graphics::image::DecodedImage;
    /// use macon_engine::offscreen::{OffscreenConfig, OffscreenRenderer};
    ///
    /// let mut renderer = OffscreenRenderer::new(OffscreenConfig::new())?;
    /// let image = DecodedImage::from_rgba8(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 128])?;
    /// let texture = renderer.create_texture(&image)?;
    /// assert_eq!(renderer.texture_info(texture)?.width, 2);
    /// renderer.destroy_texture(texture)?;
    /// # Ok::<(), macon_engine::Error>(())
    /// ```
    ///
    /// [`max_texture_dimension`]: Self::max_texture_dimension
    pub fn create_texture(&mut self, image: &DecodedImage) -> Result<TextureHandle, Error> {
        let _gpu = lock_gpu();
        self.gpu.create_texture(image)
    }

    /// **Experimental.** Copies `mesh` to the GPU and returns its handle, to be used in an
    /// [`Object3d`](crate::graphics::Object3d). The mesh can be drawn at once and lives until
    /// [`destroy_mesh`](Self::destroy_mesh); its bytes count in `ResourceStats::gpu_bytes_held`. The answer of the GPU is in
    /// [`mesh_status`](Self::mesh_status).
    ///
    /// When the budget is short but the bytes of destroyed meshes, textures and quad groups would cover it, the call waits
    /// for the GPU, up to 10 seconds.
    ///
    /// # Errors
    /// `Error::Budget` when the mesh does not fit the [`ResourceBudget`], one of its buffers is larger than the device allows,
    /// or the wait timed out; `Error::DeviceLost` when the GPU is lost. No mesh is created then.
    ///
    /// See [`Scene3dPrimitive`](crate::graphics::Scene3dPrimitive) for a complete example.
    pub fn create_mesh(&mut self, mesh: &MeshData) -> Result<MeshHandle, Error> {
        let _gpu = lock_gpu();
        self.gpu.create_mesh(mesh)
    }

    /// **Experimental.** Destroys `mesh`, whatever its status and even after the GPU was lost. The handle dies at once; the
    /// bytes leave `ResourceStats::gpu_bytes_held` when the GPU is done with the mesh, after the next `render`.
    ///
    /// # Errors
    /// `Error::InvalidHandle` when the handle is dead or belongs to another renderer.
    pub fn destroy_mesh(&mut self, mesh: MeshHandle) -> Result<(), Error> {
        let _gpu = lock_gpu();
        self.gpu.destroy_mesh(mesh)
    }

    /// **Experimental.** What the GPU said about `mesh`. Read-only.
    ///
    /// # Errors
    /// `Error::InvalidHandle` when the handle is dead or belongs to another renderer; `Error::DeviceLost` when the GPU is
    /// lost, for any handle.
    pub fn mesh_status(&self, mesh: MeshHandle) -> Result<MeshStatus, Error> {
        self.gpu.mesh_status(mesh)
    }

    /// Thay vùng kích thước `image` tại `origin` (pixel, góc trên-trái) của `texture`.
    ///
    /// Vùng phải nằm trọn trong texture ⇒ ngược lại `Error::InvalidSize`. Tay cầm đã huỷ, giả hay
    /// của bộ vẽ khác, hoặc texture `Failed` (nội dung không còn bảo đảm: huỷ rồi tạo lại) ⇒
    /// `Error::InvalidHandle`. `Error::Budget` khi: thiếu `max_cpu_bytes` cho bộ đệm nhân alpha;
    /// texture đã có 1.024 thao tác chờ kết quả GPU (1.024 lần tạo/cập nhật mà chưa phân giải: gọi
    /// [`flush_resources`](Self::flush_resources) hoặc [`render`](Self::render) rồi thử lại); hoặc GPU không xong việc đã gửi trong 10 s khi lời
    /// gọi phải đẩy dữ liệu tải lên chờ GPU chép (còn dữ liệu chờ và lần ghi này đưa tổng vượt
    /// 64 MiB; trần như ở [`create_texture`](Self::create_texture)): thử lại sau. Lỗi trả về không
    /// đổi gì. Được nhận ⇒ texture về `Pending` tới lần [`render`](Self::render) hoặc
    /// [`flush_resources`](Self::flush_resources) kế tiếp; `Pending` vẫn vẽ được, và lần
    /// `render` kế tiếp đã vẽ nội dung mới, kể cả khi danh sách không đổi.
    pub fn update_texture(
        &mut self,
        texture: TextureHandle,
        origin: (u32, u32),
        image: &DecodedImage,
    ) -> Result<(), Error> {
        let _gpu = lock_gpu();
        self.gpu.update_texture(texture, origin, image)
    }

    /// Huỷ `texture` ở mọi trạng thái, kể cả sau khi mất device. Tay cầm chết ngay; byte rời
    /// `ResourceStats::gpu_bytes_held` khi GPU xong với texture (sau lần `render` kế tiếp). Lần hai ⇒
    /// `Error::InvalidHandle`.
    pub fn destroy_texture(&mut self, texture: TextureHandle) -> Result<(), Error> {
        let _gpu = lock_gpu();
        self.gpu.destroy_texture(texture)
    }

    /// Creates a group of quads that stays on the GPU (**Experimental**). Draw it with
    /// [`DisplayList::push_quads`](crate::display_list::DisplayList::push_quads); see [`graphics::quads`](crate::graphics::quads).
    ///
    /// It takes 28 bytes per quad from the [`ResourceBudget`] until it is destroyed. The number of quads is fixed: to add
    /// or remove some, create another group. When the GPU is lost the group is gone; create it again with a new renderer.
    ///
    /// Errors, which change nothing: `Error::InvalidSize` for an empty slice, a number that is not finite or a negative
    /// size; `Error::Budget` when it does not fit the budget or the device; `Error::DeviceLost`.
    pub fn create_quads(&mut self, quads: &[Quad]) -> Result<QuadGroupHandle, Error> {
        let _gpu = lock_gpu();
        self.gpu.create_quads(quads)
    }

    /// Replaces the quads of `group` starting at index `first` (**Experimental**). Uploads only those quads.
    ///
    /// Coordinates keep the precision of the area the group covered when it was created. Errors: `Error::InvalidSize` when
    /// the range does not fit the group or a quad is not valid, `Error::InvalidHandle` for a dead or foreign handle,
    /// `Error::Budget` when the GPU does not take earlier uploads in time, `Error::DeviceLost`.
    pub fn update_quads(
        &mut self,
        group: QuadGroupHandle,
        first: usize,
        quads: &[Quad],
    ) -> Result<(), Error> {
        let _gpu = lock_gpu();
        self.gpu.update_quads(group, first, quads)
    }

    /// Replaces only the colors of the quads of `group` starting at index `first` (**Experimental**): 4 bytes per quad.
    /// Errors as in [`update_quads`](Self::update_quads).
    pub fn set_quad_colors(
        &mut self,
        group: QuadGroupHandle,
        first: usize,
        colors: &[Color],
    ) -> Result<(), Error> {
        let _gpu = lock_gpu();
        self.gpu.set_quad_colors(group, first, colors)
    }

    /// Chooses which edges of the quads of `group` get the outline, starting at index `first` (**Experimental**). See
    /// [`QuadEdges`] and [`QuadGroupPrimitive::with_outline`](crate::graphics::quads::QuadGroupPrimitive::with_outline).
    ///
    /// Quads that were never named here have all four edges, and [`update_quads`](Self::update_quads) keeps the edges. It
    /// uploads 4 bytes per quad named. The first call that leaves out an edge also takes 4 bytes for **every** quad of the
    /// group from the [`ResourceBudget`], until the group is destroyed; a group that never needs it takes nothing.
    ///
    /// Errors as in [`update_quads`](Self::update_quads), and `Error::Budget` when those bytes do not fit; an error changes
    /// no edge.
    pub fn set_quad_edges(
        &mut self,
        group: QuadGroupHandle,
        first: usize,
        edges: &[QuadEdges],
    ) -> Result<(), Error> {
        let _gpu = lock_gpu();
        self.gpu.set_quad_edges(group, first, edges)
    }

    /// Destroys `group` (**Experimental**), also after the GPU was lost. The handle is dead at once; its bytes return to
    /// the budget when the GPU is done with it. A second call gives `Error::InvalidHandle`.
    pub fn destroy_quads(&mut self, group: QuadGroupHandle) -> Result<(), Error> {
        let _gpu = lock_gpu();
        self.gpu.destroy_quads(group)
    }

    /// Kích thước, byte và trạng thái của `texture`. Tay cầm không hợp lệ ⇒ `Error::InvalidHandle`;
    /// mất device ⇒ `Error::DeviceLost`.
    pub fn texture_info(&self, texture: TextureHandle) -> Result<TextureInfo, Error> {
        self.gpu.texture_info(texture)
    }

    /// Trạng thái kết quả GPU của `texture`. Chỉ đọc: không phân giải thao tác nào, nên texture vừa tạo hay cập nhật là
    /// `Pending` tới lần [`render`](Self::render) hoặc [`flush_resources`](Self::flush_resources) kế tiếp.
    ///
    /// Tay cầm đã huỷ, giả hay của bộ vẽ khác ⇒ `Error::InvalidHandle`; mất device ⇒ `Error::DeviceLost`, với mọi tay
    /// cầm.
    ///
    /// ```no_run
    /// use macon_engine::graphics::image::DecodedImage;
    /// use macon_engine::graphics::texture::TextureStatus;
    /// use macon_engine::offscreen::{OffscreenConfig, OffscreenRenderer};
    ///
    /// let mut renderer = OffscreenRenderer::new(OffscreenConfig::new())?;
    /// let texture = renderer.create_texture(&DecodedImage::from_rgba8(1, 1, vec![255; 4])?)?;
    /// assert_eq!(renderer.texture_status(texture)?, TextureStatus::Pending);
    /// renderer.flush_resources()?;
    /// match renderer.texture_status(texture)? {
    ///     TextureStatus::Ready => println!("texture dùng được"),
    ///     other => println!("huỷ rồi tạo lại: {other:?}"),
    /// }
    /// # Ok::<(), macon_engine::Error>(())
    /// ```
    pub fn texture_status(&self, texture: TextureHandle) -> Result<TextureStatus, Error> {
        self.gpu.textures.status(texture)
    }

    /// Các cột số của bảng 3.3 `changes/WP-T3.md` (chỉ test).
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) fn observe_texture(&self, texture: TextureHandle) -> crate::gpu::Observed {
        self.gpu.textures.observe(texture)
    }

    /// Phân giải mọi thao tác texture đang chờ mà không cần vẽ, rồi trả mọi chuyển trạng thái **chưa báo**, gồm cả những
    /// cái mà [`render`](Self::render) hay bản `*_blocking` đã phân giải trước đó. Mỗi texture có tối đa một mục, mang
    /// trạng thái lúc gọi (`Ready` hoặc `Failed`); texture đã huỷ không có mục nào. Thứ tự giữa các texture không phải là
    /// hợp đồng. Không submit và không chờ GPU chép xong.
    ///
    /// Sau khi mất device: còn chuyển trạng thái chưa báo ⇒ `Ok` với danh sách đó; không còn ⇒ `Error::DeviceLost`.
    ///
    /// ```no_run
    /// use macon_engine::graphics::image::DecodedImage;
    /// use macon_engine::graphics::texture::TextureStatus;
    /// use macon_engine::offscreen::{OffscreenConfig, OffscreenRenderer};
    ///
    /// let mut renderer = OffscreenRenderer::new(OffscreenConfig::new())?;
    /// let image = DecodedImage::from_rgba8(1, 1, vec![255; 4])?;
    /// for _ in 0..3 {
    ///     renderer.create_texture(&image)?;
    /// }
    /// for (texture, status) in renderer.flush_resources()? {
    ///     if let TextureStatus::Failed(failure) = status {
    ///         eprintln!("texture hỏng: {failure:?}");
    ///         renderer.destroy_texture(texture)?;
    ///     }
    /// }
    /// # Ok::<(), macon_engine::Error>(())
    /// ```
    pub fn flush_resources(&mut self) -> Result<Vec<(TextureHandle, TextureStatus)>, Error> {
        let _gpu = lock_gpu();
        self.gpu.textures.flush()
    }

    /// Native-only, blocking: [`create_texture`](Self::create_texture) rồi phân giải ngay riêng texture đó. `Ok` ⇒ texture
    /// đã `Ready`. Không chờ GPU chép xong, và không phân giải thao tác của texture khác.
    ///
    /// Lỗi như `create_texture`, cộng lỗi mà GPU báo cho chính lần tạo: hết bộ nhớ ⇒ `Error::Budget`, lỗi validation ⇒
    /// `Error::Device`, mất device ⇒ `Error::DeviceLost`. Khi đó texture đã được huỷ, không để lại tay cầm; byte của nó
    /// còn trong `ResourceStats::gpu_bytes_held` tới khi GPU xong (sau lần `render` kế tiếp), nên một lần tạo ngay sau đó
    /// có thể phải chờ GPU. Lần tạo thành công vẫn có một mục ở [`flush_resources`](Self::flush_resources) kế tiếp.
    ///
    /// ```no_run
    /// use macon_engine::graphics::image::DecodedImage;
    /// use macon_engine::graphics::texture::TextureStatus;
    /// use macon_engine::offscreen::{OffscreenConfig, OffscreenRenderer};
    ///
    /// let mut renderer = OffscreenRenderer::new(OffscreenConfig::new())?;
    /// let image = DecodedImage::from_rgba8(1, 1, vec![255; 4])?;
    /// let texture = renderer.create_texture_blocking(&image)?;
    /// assert_eq!(renderer.texture_status(texture)?, TextureStatus::Ready);
    /// # Ok::<(), macon_engine::Error>(())
    /// ```
    #[cfg(not(target_arch = "wasm32"))]
    pub fn create_texture_blocking(
        &mut self,
        image: &DecodedImage,
    ) -> Result<TextureHandle, Error> {
        let _gpu = lock_gpu();
        self.gpu.create_texture_blocking(image)
    }

    /// Native-only, blocking: [`update_texture`](Self::update_texture) rồi phân giải ngay mọi thao tác còn chờ của riêng
    /// `texture`. `Ok` ⇒ texture đã `Ready`. Không chờ GPU chép xong.
    ///
    /// Lỗi có hai loại, và loại lỗi **không** phân biệt được chúng (vd. `Error::Budget` có thể là quá 1.024 thao tác chờ
    /// hoặc GPU hết bộ nhớ):
    ///
    /// - lời gọi bị từ chối, như ở `update_texture`: texture không đổi;
    /// - GPU báo lỗi sau khi lời gọi đã được nhận (hết bộ nhớ ⇒ `Error::Budget`, lỗi validation ⇒ `Error::Device`, mất
    ///   device ⇒ `Error::DeviceLost`): không hoàn tác được, texture thành `Failed`. Lỗi là của thao tác hỏng **đầu tiên**
    ///   còn chờ của texture, nên có thể thuộc một `update_texture` trước đó dù lần ghi này thành công.
    ///
    /// Sau `Err`, gọi [`texture_status`](Self::texture_status): `Failed` thì huỷ texture rồi tạo lại.
    ///
    /// ```no_run
    /// use macon_engine::graphics::image::DecodedImage;
    /// use macon_engine::graphics::texture::TextureStatus;
    /// use macon_engine::offscreen::{OffscreenConfig, OffscreenRenderer};
    ///
    /// let mut renderer = OffscreenRenderer::new(OffscreenConfig::new())?;
    /// let image = DecodedImage::from_rgba8(1, 1, vec![255; 4])?;
    /// let texture = renderer.create_texture_blocking(&image)?;
    /// if let Err(e) = renderer.update_texture_blocking(texture, (0, 0), &image) {
    ///     eprintln!("cập nhật lỗi: {e}");
    ///     if let TextureStatus::Failed(_) = renderer.texture_status(texture)? {
    ///         renderer.destroy_texture(texture)?;
    ///     }
    /// }
    /// # Ok::<(), macon_engine::Error>(())
    /// ```
    #[cfg(not(target_arch = "wasm32"))]
    pub fn update_texture_blocking(
        &mut self,
        texture: TextureHandle,
        origin: (u32, u32),
        image: &DecodedImage,
    ) -> Result<(), Error> {
        let _gpu = lock_gpu();
        self.gpu.update_texture_blocking(texture, origin, image)
    }

    /// Cạnh tối đa (pixel) của texture trên device này; có thể nhỏ hơn giới hạn của bộ giải mã ảnh.
    pub fn max_texture_dimension(&self) -> u32 {
        self.gpu.textures.max_dimension()
    }

    /// Khung có tấm nền đọc cảnh ([`scene_readers`]). Cỡ sai: không, `render_locked` báo lỗi cỡ.
    fn reads_scene(&self, list: &DisplayList, size: Size, scale_factor: f32) -> bool {
        if list.backdrop_count() == 0 {
            return false;
        }
        let max = self.gpu.core.device.limits().max_texture_dimension_2d;
        checked_target_size(size, scale_factor, max)
            .is_ok_and(|physical| scene_readers(list, scale_factor, physical) > 0)
    }

    /// Một lần thử vẽ (đã giữ khoá GPU). `through_scene`: lần thử đi qua máy trạng thái của `R` (xem
    /// `render`). `now`: nguồn thời gian của host cho pool target (xem `render_attempt`).
    #[allow(clippy::too_many_arguments)]
    fn render_locked(
        &mut self,
        list: &DisplayList,
        size: Size,
        scale_factor: f32,
        clear: Color,
        mut text: Option<&mut TextSystem>,
        through_scene: bool,
        now: &dyn Fn() -> Instant,
    ) -> Result<Readback, Error> {
        if text.is_none() && list.has_text() {
            return Err(Error::Font(
                "display list has text but no TextSystem was given".into(),
            ));
        }
        let limits = self.gpu.core.device.limits();
        let (width, height) =
            checked_target_size(size, scale_factor, limits.max_texture_dimension_2d)
                .map_err(Error::InvalidSize)?;
        let readback_bytes = u64::from(padded_bytes_per_row(width)) * u64::from(height);
        if readback_bytes > limits.max_buffer_size {
            return Err(Error::InvalidSize(format!(
                "{width}x{height} pixels needs a {readback_bytes}-byte readback buffer, over the GPU limit"
            )));
        }
        // Ngân sách tổng: đích + buffer đọc về (GPU) và ảnh trả về (CPU); mọi phép nhân đều kiểm tràn.
        let pixel_bytes = u64::from(width)
            .checked_mul(u64::from(height))
            .and_then(|pixels| pixels.checked_mul(4));
        let gpu_bytes = pixel_bytes.and_then(|target| target.checked_add(readback_bytes));
        let (Some(pixel_bytes), Some(gpu_bytes)) = (pixel_bytes, gpu_bytes) else {
            return Err(Error::Budget(format!(
                "{width}x{height} pixels overflows byte count"
            )));
        };
        let budget = self.gpu.acct.budget;
        let mut held = self.gpu.stats().gpu_bytes_held;
        if gpu_bytes.saturating_add(held) > budget.max_gpu_bytes {
            // Thang đuổi của ADR 0015 QĐ-4: pool rảnh, rồi `R`, rồi bảo trì, rồi từ chối.
            // Không có `R` (cờ tắt) thì thứ tự y như trước E-D3: pool rảnh rồi lấy lại texture đã huỷ.
            self.gpu.release_idle_viewports(); // texture viewport rảnh của khung trước
            // Phép nhận chỗ duy nhất: đích chỉ vừa khi không có `R`, hoặc `R` góp vào phần thiếu ⇒ thả `R`.
            let target = crate::resource::Demand {
                gpu: gpu_bytes,
                instance: 0,
            };
            self.gpu.admit(crate::gpu::AdmitItem::Target, 0, target);
            // Texture của ứng dụng đã huỷ mà GPU có thể chưa xong: chờ GPU (offscreen vốn chờ).
            self.gpu.reclaim_textures()?;
            held = self.gpu.stats().gpu_bytes_held;
        }
        if gpu_bytes.saturating_add(held) > budget.max_gpu_bytes
            || pixel_bytes > budget.max_cpu_bytes
        {
            return Err(Error::Budget(format!(
                "{width}x{height} needs {gpu_bytes} GPU + {pixel_bytes} CPU bytes (+{held} held), budget is {} GPU / {} CPU",
                budget.max_gpu_bytes, budget.max_cpu_bytes
            )));
        }
        self.gpu.acct.reserved_gpu = gpu_bytes;
        self.gpu.acct.reserved_cpu = pixel_bytes;
        let diagnostics_before = self.gpu.stats().diagnostics;
        let over_before = diagnostics_before.over_budget;
        // Có `R` thì đích nhận bản chép của `R` (`COPY_DST`); không thì usage y như trước.
        let mut usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
        if through_scene {
            usage |= wgpu::TextureUsages::COPY_DST;
        }
        let device = &self.gpu.core.device;
        let mips = 1;
        #[cfg(test)]
        let mips = mips * frame_fault::texture_mips(frame_fault::Stage::Target, device);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        // Cờ vừa tắt mà còn `R` lúc bắt đầu lần thử: `Gpu::scene_events` (đầu lần thử) đã bỏ `R` và hủy đăng ký
        // cache; khung vẫn đi qua máy trạng thái một lần (đường D `Disabled`).
        let physical = (width, height);
        let draw = |gpu: &mut Gpu, text: Option<&mut TextSystem>| {
            if through_scene {
                gpu.draw_with_scene(
                    &view,
                    &texture,
                    clear,
                    list,
                    text,
                    scale_factor,
                    physical,
                    now,
                )
            } else {
                gpu.draw_frame(&view, None, clear, list, text, scale_factor, physical)
            }
        };
        let mut needs_redraw = draw(&mut self.gpu, text.as_deref_mut());
        if needs_redraw {
            // Atlas glyph vừa đầy và bị xoá: vẽ lại một lần để glyph còn thiếu được nạp lại. Lần vẽ đầu bị bỏ
            // TRƯỚC submit (WP-RT1 3.4: encoder huỷ, vòng timestamp quay về, ô của pool nhả) nên không tính
            // những gì nó đã đếm. Với `R`, đây là một khung riêng của máy trạng thái (lần vẽ đầu có atlas đầy
            // nên `R` Cũ, lần này gieo lại).
            self.gpu.discard_frame(now);
            self.gpu.restore_diagnostics(diagnostics_before);
            // Khung không qua máy trạng thái không có lượt dựng lại, và không có ai xoá dấu này cho khung sau.
            if through_scene {
                self.gpu.retained.spend_rebuild();
            }
            needs_redraw = draw(&mut self.gpu, text);
        }
        let dropped = self.gpu.stats().diagnostics.over_budget - over_before;
        let outcome = crate::gpu::drawn_outcome(false, needs_redraw, dropped);
        if let Err(e) = crate::gpu::offscreen_result(outcome, dropped) {
            // Lần thử lỗi vẫn gửi lệnh đã ghi (như trước b3: máy trạng thái của `R` đã ghi nhận lần vẽ), không chép
            // ảnh về.
            self.gpu.submit_frame(now);
            self.gpu.collect_legacy_timer();
            return Err(e);
        }
        self.read_back(&texture, width, height, now)
    }

    /// Chép target về CPU trong encoder của khung, submit khung MỘT lần (WP-RT1 3.6: vẽ, chép `R`, resolve
    /// timestamp và chép ảnh về chung một submit), chờ GPU rồi trả byte như trong đích (đã nhân alpha). Người gọi
    /// chỉ đổi chúng thành ảnh ([`into_straight`]) sau khi biết lượt không gặp lỗi GPU. `now`: nguồn thời gian của host cho pool
    /// target (cuối khung).
    fn read_back(
        &mut self,
        texture: &wgpu::Texture,
        width: u32,
        height: u32,
        now: &dyn Fn() -> Instant,
    ) -> Result<Readback, Error> {
        let padded = padded_bytes_per_row(width);
        let usage = wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST;
        #[cfg(test)]
        let usage =
            frame_fault::buffer_usage(frame_fault::Stage::Readback, &self.gpu.core.device, usage);
        let buffer = self.gpu.core.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("offscreen readback"),
            size: u64::from(padded) * u64::from(height),
            usage,
            mapped_at_creation: false,
        });
        self.gpu.encode_in_frame(|_, encoder| {
            encoder.copy_texture_to_buffer(
                texture.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(padded),
                        rows_per_image: Some(height),
                    },
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
        });
        self.gpu.submit_frame(now);

        let (sender, receiver) = mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                // Bên nhận luôn còn sống tới khi recv trả về; lỗi gửi chỉ xảy ra khi đã bỏ cuộc.
                let _ = sender.send(result);
            });
        self.gpu.textures.wait_submitted(&self.gpu.core.device)?;
        receiver
            .recv()
            .map_err(|e| Error::Device(e.to_string()))?
            .map_err(|e| Error::Device(e.to_string()))?;
        // GPU đã xong khung: timestamp của timer cũ đọc được mà không chờ thêm (C-10).
        self.gpu.collect_legacy_timer();
        let premultiplied = {
            let view = buffer
                .slice(..)
                .get_mapped_range()
                .map_err(|e| Error::Device(e.to_string()))?;
            unpad_rows(&view, width, height, padded)
        };
        buffer.unmap();
        #[cfg(test)]
        frame_fault::hit(frame_fault::Stage::Returned, &self.gpu.core.device);
        Ok(Readback {
            width,
            height,
            premultiplied,
        })
    }
}

/// Byte đọc về từ đích (hàng liên tục, mã sRGB, đã nhân alpha), CHƯA phải [`Image`] (alpha thẳng): lượt vẽ có thể đã
/// gặp lỗi GPU. Chỉ [`into_straight`] đổi thành ảnh.
struct Readback {
    width: u32,
    height: u32,
    premultiplied: Vec<u8>,
}

/// Biên hợp đồng màu: bên trong premultiplied tuyến tính, `Image` hứa alpha thẳng. `opaque_clear`: nền xoá có alpha 1;
/// khi đó mọi pixel đục (mọi pipeline trộn `A = As + Ad·(1 − As)`, với `Ad = 1` ra 1) và phép đổi là đồng nhất, nên bỏ hẳn
/// lượt duyệt CPU (ảnh nền đục không tốn thêm gì). Bản debug kiểm bất biến này, chỉ đúng cho lượt vẽ không gặp lỗi GPU.
fn into_straight(readback: Readback, opaque_clear: bool) -> Image {
    let Readback {
        width,
        height,
        premultiplied: mut rgba,
    } = readback;
    if opaque_clear {
        debug_assert!(
            rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255),
            "nền xoá đục nhưng ảnh có pixel không đục"
        );
    } else {
        premultiplied_to_straight(&mut rgba);
    }
    Image {
        width,
        height,
        rgba,
    }
}

/// Đổi pixel đọc về từ target `Rgba8UnormSrgb` sang hợp đồng của [`Image`] (sRGB, alpha THẲNG).
///
/// Bên trong engine mọi đích chứa màu tuyến tính đã nhân alpha, mã hoá sRGB khi ghi: byte RGB là
/// `enc(lin(C)·a)`, byte A là `a`. Mỗi kênh theo [`straight_channel`]; tra bảng dựng sẵn cho mọi
/// `(alpha, mã)` nên mỗi pixel chỉ là ba lần tra, không có phép tính dấu phẩy động.
fn premultiplied_to_straight(rgba: &mut [u8]) {
    let table = straight_table();
    for p in rgba.as_chunks_mut::<4>().0 {
        let row = &table[usize::from(p[3])];
        for c in &mut p[..3] {
            *c = row[usize::from(*c)];
        }
    }
}

/// Định nghĩa của biên cho một kênh: byte premultiplied `code` với alpha `alpha` → byte alpha thẳng.
/// Giải mã sRGB → chia alpha (trong không gian tuyến tính) → mã hoá sRGB. `α = 0` ⇒ 0 (không chia cho 0).
/// `α = 255` giữ nguyên byte (phép đổi là đồng nhất). Kết quả chia kẹp ở 1 (lượng tử hoá có thể cho
/// `lin(c) > a` chút ít).
fn straight_channel(code: u8, alpha: u8) -> u8 {
    match alpha {
        0 => 0,
        255 => code,
        _ => linear_to_srgb8((srgb8_to_linear(code) / (f32::from(alpha) / 255.0)).min(1.0)),
    }
}

/// `straight_table()[alpha][mã]` = [`straight_channel`]`(mã, alpha)` cho mọi cặp: 64 KiB, dựng một lần
/// trong tiến trình, lúc lần đầu đọc về ảnh có nền xoá không đục.
fn straight_table() -> &'static [[u8; 256]; 256] {
    static TABLE: OnceLock<Box<[[u8; 256]; 256]>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table = Box::new([[0_u8; 256]; 256]);
        for (alpha, row) in (0..=255_u8).zip(table.iter_mut()) {
            for (code, out) in (0..=255_u8).zip(row.iter_mut()) {
                *out = straight_channel(code, alpha);
            }
        }
        table
    })
}

/// Giải mã một byte sRGB sang tuyến tính (IEC 61966-2-1).
fn srgb8_to_linear(code: u8) -> f32 {
    let c = f32::from(code) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Mã hoá giá trị tuyến tính `[0, 1]` thành byte sRGB, làm tròn tới mã gần nhất.
fn linear_to_srgb8(l: f32) -> u8 {
    let l = l.clamp(0.0, 1.0);
    let c = if l <= 0.003_130_8 {
        l * 12.92
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    };
    (c * 255.0).round() as u8
}

/// Số byte mỗi hàng khi copy texture→buffer: bội của `COPY_BYTES_PER_ROW_ALIGNMENT` (256).
fn padded_bytes_per_row(width: u32) -> u32 {
    let unpadded = width * 4;
    unpadded.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT
}

/// Bỏ phần đệm cuối mỗi hàng.
fn unpad_rows(padded: &[u8], width: u32, height: u32, padded_bytes_per_row: u32) -> Vec<u8> {
    let row = (width * 4) as usize;
    let stride = padded_bytes_per_row as usize;
    let mut out = Vec::with_capacity(row * height as usize);
    for y in 0..height as usize {
        out.extend_from_slice(&padded[y * stride..y * stride + row]);
    }
    out
}

#[cfg(test)]
mod clip_tests;
#[cfg(test)]
mod cull_tests;
#[cfg(test)]
mod fault_tests;
#[cfg(test)]
mod frame_cost_tests;
#[cfg(test)]
mod glyph_budget_tests;
#[cfg(test)]
mod glyph_image_tests;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod growth_tests;
#[cfg(test)]
mod idle_budget_tests;
#[cfg(test)]
mod idle_tests;
#[cfg(test)]
mod image_tests;
#[cfg(test)]
mod layer_tests;
#[cfg(test)]
mod msaa_budget_tests;
#[cfg(test)]
mod msaa_random_tests;
#[cfg(test)]
mod msaa_scene_tests;
#[cfg(test)]
mod msaa_tests;
#[cfg(test)]
mod paint_tests;
#[cfg(test)]
mod panel_tests;
#[cfg(test)]
pub(crate) mod partial_tests;
#[cfg(test)]
mod path_msaa_tests;
#[cfg(test)]
mod path_paint_tests;
#[cfg(test)]
mod path_tests;
#[cfg(test)]
mod plan_tests;
#[cfg(test)]
mod quad_tests;
#[cfg(test)]
mod retained_tests;
#[cfg(test)]
pub(crate) mod scene3d_tests;
#[cfg(test)]
mod scene_pool_tests;
#[cfg(test)]
mod shadow_random_tests;
#[cfg(test)]
mod shadow_tests;
#[cfg(test)]
mod solid_panel_tests;
#[cfg(test)]
mod stats_tests;
#[cfg(test)]
mod submit_tests;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod texture_status_tests;
#[cfg(test)]
mod texture_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn padded_row_is_multiple_of_256() {
        assert_eq!(padded_bytes_per_row(1), 256);
        assert_eq!(padded_bytes_per_row(64), 256);
        assert_eq!(padded_bytes_per_row(65), 512);
    }

    #[test]
    fn unpad_rows_drops_padding_only() {
        // Rộng 1 pixel (4 byte/hàng), đệm tới 8 byte, 2 hàng.
        let padded = [1, 2, 3, 4, 0, 0, 0, 0, 5, 6, 7, 8, 0, 0, 0, 0];
        assert_eq!(unpad_rows(&padded, 1, 2, 8), [1, 2, 3, 4, 5, 6, 7, 8]);
    }

    fn image(rgba: Vec<u8>, width: u32, height: u32) -> Image {
        Image {
            width,
            height,
            rgba,
        }
    }

    #[test]
    fn max_channel_diff_and_size_mismatch() {
        let a = image(vec![10, 20, 30, 255], 1, 1);
        let b = image(vec![12, 20, 25, 255], 1, 1);
        assert_eq!(a.max_channel_diff(&b), Some(5));
        assert_eq!(a.max_channel_diff(&a), Some(0));
        let wide = image(vec![0; 8], 2, 1);
        assert_eq!(a.max_channel_diff(&wide), None);
    }

    /// Danh sách vẽ: một viewport 32x16 dp chứa một hình chữ nhật (pool viewport giữ một texture).
    // Dùng luồng; wasm32 không có luồng (ADR 0018).
    #[cfg(not(target_arch = "wasm32"))]
    fn viewport_list() -> DisplayList {
        use crate::display_list::{RectPrimitive, ViewportPrimitive};
        use crate::geometry::{Point, Rect};
        let mut content = DisplayList::new();
        content.push_rect(RectPrimitive::new(
            Rect::new(Point::new(2.0, 2.0), Size::new(4.0, 4.0)),
            Color::rgb(1.0, 0.0, 0.0),
        ));
        let mut list = DisplayList::new();
        list.push_viewport(ViewportPrimitive::new(
            Rect::new(Point::new(4.0, 4.0), Size::new(32.0, 16.0)),
            Color::BLACK,
            content,
        ));
        list
    }

    /// Việc của luồng thử, theo đúng thứ tự xảy ra.
    #[cfg(not(target_arch = "wasm32"))]
    #[derive(Debug, PartialEq)]
    enum Step {
        /// `f` sắp lấy khoá GPU.
        Locking,
        /// Pool viewport sắp huỷ một texture (hook đặt tại chính thao tác huỷ); `holds_lock` là luồng
        /// thử có đang giữ khoá GPU lúc đó không.
        Destroying { holds_lock: bool },
        /// `f` đã xong.
        Done,
    }

    /// Chạy `f` trên `renderer` ở luồng khác TRONG LÚC luồng này giữ khoá GPU. Xác định, không dựa vào
    /// thời gian chờ. Hai điểm quan sát ở luồng thử: `Locking` ngay trước khi `f` lấy khoá, và
    /// `Destroying` ngay trước thao tác huỷ texture của pool (ghi lại luồng có đang giữ khoá không).
    /// Phải thấy: `Locking` trước mọi việc khác (huỷ texture trước khi lấy khoá thì `Destroying` tới
    /// trước); khi khoá còn bị luồng này giữ thì `f` không làm gì thêm; mọi `Destroying` đều
    /// `holds_lock: true` (lấy khoá rồi thả trước khi huỷ cũng hỏng); và có ít nhất một `Destroying`
    /// (không thì test không chứng minh được gì).
    #[cfg(not(target_arch = "wasm32"))]
    fn waits_for_the_gpu_lock(
        renderer: OffscreenRenderer,
        what: &str,
        f: impl FnOnce(&mut OffscreenRenderer) + Send + 'static,
    ) -> OffscreenRenderer {
        use std::time::Duration;
        let guard = lock_gpu();
        let (steps, seen) = mpsc::channel();
        let worker = std::thread::spawn(move || {
            let locking = steps.clone();
            crate::gpu::set_lock_hook(Some(Box::new(move || {
                let _ = locking.send(Step::Locking);
            })));
            let destroying = steps.clone();
            crate::gpu::set_destroy_hook(Some(Box::new(move |holds_lock| {
                let _ = destroying.send(Step::Destroying { holds_lock });
            })));
            let mut renderer = renderer;
            f(&mut renderer);
            crate::gpu::set_lock_hook(None);
            crate::gpu::set_destroy_hook(None);
            let _ = steps.send(Step::Done);
            renderer
        });
        // Chờ dài chỉ để test không treo mãi nếu luồng thử chết; kết quả không phụ thuộc vào nó.
        let wait = Duration::from_secs(60);
        let mut log: Vec<Step> = Vec::new();
        log.extend(seen.recv_timeout(wait).ok());
        // Lần lấy khoá đầu xảy ra khi khoá đang bị giữ: không việc nào khác tới được trước khi thả.
        let early = if log.first() == Some(&Step::Locking) {
            seen.try_recv().ok()
        } else {
            None
        };
        // Thả khoá và đợi luồng thử xong TRƯỚC khi kiểm: test hỏng thì hỏng gọn, không để luồng thử
        // còn chạy (giữ bộ vẽ GPU) trong lúc luồng này unwind.
        drop(guard);
        let early_seen = early.is_some();
        log.extend(early);
        while !log.contains(&Step::Done) {
            match seen.recv_timeout(wait) {
                Ok(step) => log.push(step),
                Err(_) => panic!("{what} không xong sau khi thả khoá GPU: {log:?}"),
            }
        }
        let renderer = worker.join().expect("luồng thử không panic");
        assert_eq!(
            log.first(),
            Some(&Step::Locking),
            "{what} phải lấy khoá GPU trước mọi việc khác: {log:?}"
        );
        assert!(
            !early_seen,
            "{what} làm việc khi khoá GPU đang bị giữ: {log:?}"
        );
        assert!(
            !log.contains(&Step::Destroying { holds_lock: false }),
            "{what} huỷ texture khi chưa giữ khoá GPU: {log:?}"
        );
        assert!(
            log.contains(&Step::Destroying { holds_lock: true }),
            "{what} phải huỷ một texture (có điểm quan sát): {log:?}"
        );
        renderer
    }

    /// Codex r0-mem-r2 (chặn): cắt pool viewport theo hạn mức (`fit_memory`) và đổi sổ
    /// (`attach_memory`) huỷ texture GPU nên phải tuần tự hoá bằng cùng khoá với `render`.
    // Dùng luồng; wasm32 không có luồng (ADR 0018).
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn trimming_or_reattaching_the_viewport_pool_holds_the_gpu_lock() {
        use crate::memory::{CacheDesc, CacheKind};
        let mut renderer =
            match OffscreenRenderer::new(OffscreenConfig::new().with_prefer_software(true)) {
                Ok(renderer) => renderer,
                Err(e @ Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
                    eprintln!("SKIPPED: {e}");
                    return;
                }
                Err(e) => panic!("{e}"),
            };
        let mut ledger = MemoryLedger::new();
        renderer.attach_memory(&ledger).unwrap();
        let size = Size::new(64.0, 32.0);
        renderer
            .render(&viewport_list(), size, 1.0, Color::BLACK, None)
            .unwrap();
        assert_eq!(renderer.resource_stats().viewport_textures, 1);
        // Hạn mức pool về 0: `fit_memory` phải bỏ texture, và chỉ khi đã có khoá.
        let app = ledger
            .register_cache(CacheDesc::new("app.layers", CacheKind::GpuLayer).with_weight(u32::MAX))
            .unwrap();
        let mut renderer = waits_for_the_gpu_lock(renderer, "fit_memory", |r| {
            r.fit_memory(crate::time::Instant::now)
        });
        assert_eq!(renderer.resource_stats().viewport_textures, 0);
        // Hạn mức trở lại: giữ texture qua khung, rồi đổi sổ (bỏ texture đang giữ) cũng phải chờ khoá.
        ledger.unregister_cache(app).unwrap();
        renderer
            .render(&viewport_list(), size, 1.0, Color::BLACK, None)
            .unwrap();
        assert_eq!(renderer.resource_stats().viewport_textures, 1);
        let other = MemoryLedger::new();
        let renderer = waits_for_the_gpu_lock(renderer, "attach_memory", move |r| {
            r.attach_memory(&other).unwrap();
        });
        assert_eq!(renderer.resource_stats().viewport_textures, 0);
    }

    /// Bộ vẽ phần mềm, hoặc `None` (in `SKIPPED`) khi không có adapter và không đặt `MACON_REQUIRE_GPU`.
    fn software_renderer() -> Option<OffscreenRenderer> {
        match OffscreenRenderer::new(OffscreenConfig::new().with_prefer_software(true)) {
            Ok(renderer) => Some(renderer),
            Err(e @ Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
                eprintln!("SKIPPED: {e}");
                None
            }
            Err(e) => panic!("{e}"),
        }
    }

    /// E-D1 trên adapter thật: (1) damage của bộ vẽ GPU bằng đúng damage của mô hình CPU
    /// (`gpu::damage_tests`), tức mô hình đi đúng đường của bộ vẽ; (2) mọi pixel khác nhau giữa hai ảnh
    /// liên tiếp nằm trong damage của khung sau; (3) `FrameStats` báo đúng damage đó.
    #[test]
    fn offscreen_damage_covers_changed_pixels() {
        use crate::damage::FrameEvents;
        use crate::damage::model::{Rng, Scene};
        use crate::gpu::damage_tests::{FONT, Model, Target, damage_mask};
        let _watchdog = crate::gpu::test_watchdog();
        let Some(mut renderer) = software_renderer() else {
            return;
        };
        let mut system = TextSystem::with_font_data(FONT.to_vec()).unwrap();
        let mut model = Model::default();
        let scale = 1.25;
        let (mut changed, mut partial) = (0_u64, 0_u64);
        for seed in 0..6 {
            let mut rng = Rng::new(1_000 + seed);
            let mut scene = Scene::random(&mut rng, Size::new(120.0, 90.0), true);
            let clear = if seed % 2 == 0 {
                Color::BLACK
            } else {
                Color::rgb(0.9, 0.9, 0.8)
            };
            let mut prev: Option<Image> = None;
            for step in 0..10 {
                let op = if step == 0 {
                    "đầu"
                } else {
                    scene.mutate(&mut rng)
                };
                let list = scene.list();
                let image = renderer
                    .render(&list, scene.size, scale, clear, Some(&mut system))
                    .unwrap();
                let damage = renderer.last_damage();
                let at = format!("hạt {seed} bước {step} ({op})");
                let target = Target {
                    physical: (image.width, image.height),
                    scale,
                    clear,
                };
                let (cpu, _) =
                    model.frame(&list, Some(&mut system), target, FrameEvents::default());
                assert_eq!(damage, cpu, "{at}: damage GPU khác mô hình CPU");
                let stats = renderer.last_frame_stats();
                assert_eq!(
                    (
                        stats.full_redraw,
                        stats.damage_rects as usize,
                        stats.damage_px,
                        stats.damage_px_merged
                    ),
                    (
                        damage.full.is_some(),
                        damage.rects.len(),
                        damage.px,
                        damage.px_merged
                    ),
                    "{at}: FrameStats"
                );
                let mask = damage_mask(&damage, (image.width, image.height))
                    .unwrap_or_else(|e| panic!("{at}: {e}"));
                if let Some(prev) = &prev {
                    if damage.full.is_none() {
                        partial += 1;
                    }
                    for y in 0..image.height {
                        for x in 0..image.width {
                            if prev.pixel(x, y) != image.pixel(x, y) {
                                changed += 1;
                                assert!(
                                    mask[(y * image.width + x) as usize],
                                    "{at}: pixel ({x}, {y}) đổi nhưng ngoài damage"
                                );
                            }
                        }
                    }
                }
                prev = Some(image);
            }
        }
        // Không rỗng: có pixel đổi thật và có khung đi đường diff.
        assert!(
            changed > 0 && partial > 0,
            "changed {changed}, partial {partial}"
        );
        // Bộ vẽ GPU có dùng lại nhánh không đổi, đúng bằng số lần của mô hình (cùng điều kiện).
        let reused = renderer.gpu.damage_reused();
        assert!(reused > 0, "không nhánh nào được dùng lại");
        assert_eq!(reused, model.reused.branches);
    }

    /// Mức `Off` không tính biên damage nào (không `quad_box`, không biên glyph), kể cả trong viewport,
    /// clip và segment; mức `Counters` có tính (để chắc phép đếm đo đúng chỗ). Đếm theo luồng: `render`
    /// dựng instance trên luồng gọi.
    #[test]
    fn offscreen_profile_off_computes_no_damage_geometry() {
        use crate::damage::GEOMETRY_CALLS;
        use crate::damage::model::{Rng, Scene};
        use crate::gpu::damage_tests::FONT;
        let _watchdog = crate::gpu::test_watchdog();
        let Some(mut renderer) = software_renderer() else {
            return;
        };
        let mut system = TextSystem::with_font_data(FONT.to_vec()).unwrap();
        let mut rng = Rng::new(3_000);
        let mut scene = Scene::random(&mut rng, Size::new(120.0, 90.0), true);
        let calls = || GEOMETRY_CALLS.with(std::cell::Cell::get);
        for level in [ProfileLevel::Off, ProfileLevel::Counters] {
            renderer.set_profile_level(level);
            let before = calls();
            for step in 0..20 {
                if step > 0 {
                    scene.mutate(&mut rng);
                }
                renderer
                    .render(
                        &scene.list(),
                        scene.size,
                        1.25,
                        Color::BLACK,
                        Some(&mut system),
                    )
                    .unwrap();
            }
            let made = calls() - before;
            if level == ProfileLevel::Off {
                assert_eq!(made, 0, "mức Off vẫn tính biên damage");
            } else {
                assert!(made > 0, "mức Counters phải tính biên (phép đếm hỏng?)");
            }
        }
    }

    /// Bảng QĐ-8, hàng "primitive bị bỏ" trên bộ vẽ thật: khung có hình bị bỏ vì ngân sách là toàn khung
    /// (`Dropped`), khung sau nó cũng vậy (`PreviousDropped`), rồi trở lại đường diff.
    #[test]
    fn offscreen_damage_dropped_primitives_force_full_frames() {
        use crate::damage::FullReason;
        use crate::display_list::RectPrimitive;
        use crate::geometry::{Point, Rect};
        let _watchdog = crate::gpu::test_watchdog();
        let Some(mut renderer) = software_renderer() else {
            return;
        };
        let size = Size::new(16.0, 16.0);
        let rect = RectPrimitive::new(
            Rect::new(Point::new(2.0, 2.0), Size::new(4.0, 4.0)),
            Color::WHITE,
        );
        let mut small = DisplayList::new();
        small.push_rect(rect.clone());
        let draw = |renderer: &mut OffscreenRenderer, list: &DisplayList| {
            let result = renderer.render(list, size, 1.0, Color::BLACK, None);
            (result.is_ok(), renderer.last_damage().full)
        };
        assert_eq!(draw(&mut renderer, &small), (true, Some(FullReason::First)));
        assert_eq!(draw(&mut renderer, &small), (true, None));
        // Chừa khoảng 4 MiB instance sau atlas: 200 000 hình không vừa, phần vượt bị bỏ.
        const MIB: u64 = 1024 * 1024;
        renderer.set_budget(ResourceBudget::new(8 * MIB, 8 * MIB));
        let mut big = DisplayList::new();
        for _ in 0..200_000 {
            big.push_rect(rect.clone());
        }
        assert_eq!(
            draw(&mut renderer, &big),
            (false, Some(FullReason::Dropped))
        );
        assert!(renderer.resource_stats().diagnostics.rects_dropped > 0);
        renderer.set_budget(ResourceBudget::default());
        assert_eq!(
            draw(&mut renderer, &small),
            (true, Some(FullReason::PreviousDropped))
        );
        assert_eq!(draw(&mut renderer, &small), (true, None));
        assert!(!renderer.last_frame_stats().full_redraw);
    }

    /// Codex e-d1-r3: atlas đầy giữa khung thì offscreen vẽ CÙNG list lần hai; `duplicate_segment_keys`
    /// vẫn là số khoá trùng của list (2: một ở gốc, một trong segment), không gấp đôi.
    #[test]
    fn offscreen_atlas_retry_counts_duplicate_keys_once() {
        use crate::damage::FullReason;
        use crate::display_list::{RectPrimitive, SegmentKey, SegmentPrimitive, TextPrimitive};
        use crate::geometry::{Point, Rect};
        use crate::gpu::damage_tests::FONT;
        use crate::text::TextStyle;
        let _watchdog = crate::gpu::test_watchdog();
        let Some(mut renderer) = software_renderer() else {
            return;
        };
        let mut system = TextSystem::with_font_data(FONT.to_vec()).unwrap();
        let rect = |x: f32| {
            let mut list = DisplayList::new();
            list.push_rect(RectPrimitive::new(
                Rect::new(Point::new(x, 2.0), Size::new(4.0, 4.0)),
                Color::WHITE,
            ));
            list
        };
        let seg = |key: u64, content: DisplayList| SegmentPrimitive::new(SegmentKey(key), content);
        let mut inner = DisplayList::new();
        inner.push_segment(seg(5, rect(10.0)));
        inner.push_segment(seg(5, rect(16.0)));
        let mut list = DisplayList::new();
        list.push_segment(seg(1, rect(0.0)));
        list.push_segment(seg(1, rect(4.0)));
        list.push_segment(seg(2, inner));
        let size = Size::new(48.0, 32.0);
        renderer
            .render(&list, size, 1.0, Color::BLACK, Some(&mut system))
            .unwrap();
        assert_eq!(renderer.last_frame_stats().duplicate_segment_keys, 2);
        // Chữ mới (chưa có glyph trong atlas) cộng atlas hết chỗ: lần vẽ đầu đầy atlas, lần vẽ lại xong.
        list.push_text(TextPrimitive::new(
            Point::new(2.0, 10.0),
            "Đ",
            Color::WHITE,
            TextStyle::new(14.0),
        ));
        renderer.gpu.fill_glyph_atlas();
        renderer
            .render(&list, size, 1.0, Color::BLACK, Some(&mut system))
            .expect("vẽ lại sau khi atlas đầy phải thành công");
        assert_eq!(
            renderer.last_damage().full,
            Some(FullReason::Atlas),
            "lần thử phải đi đường vẽ lại vì atlas đầy"
        );
        let stats = renderer.last_frame_stats();
        assert!(stats.full_redraw);
        assert_eq!(stats.duplicate_segment_keys, 2, "khoá trùng bị đếm hai lần");
    }

    /// List có chuỗi segment lồng `depth` tầng (khoá 1, 2, … theo độ sâu); `at(level, list)` thêm lệnh vào
    /// nội dung segment ở độ sâu `level` (1..=`depth`), trước segment con của nó.
    fn segment_chain(depth: usize, mut at: impl FnMut(usize, &mut DisplayList)) -> DisplayList {
        use crate::display_list::{SegmentKey, SegmentPrimitive};
        let mut content = DisplayList::new();
        at(depth, &mut content);
        for level in (1..depth).rev() {
            let mut outer = DisplayList::new();
            at(level, &mut outer);
            outer.push_segment(SegmentPrimitive::new(SegmentKey(level as u64 + 1), content));
            content = outer;
        }
        let mut root = DisplayList::new();
        root.push_segment(SegmentPrimitive::new(SegmentKey(1), content));
        root
    }

    /// Hình 4x4 dp tại (`x`, 2) màu `fill`.
    fn small_rect(x: f32, fill: Color) -> crate::display_list::RectPrimitive {
        use crate::geometry::{Point, Rect};
        crate::display_list::RectPrimitive::new(
            Rect::new(Point::new(x, 2.0), Size::new(4.0, 4.0)),
            fill,
        )
    }

    /// `MAX_SEGMENT_DEPTH` (Codex e-d1-r3, r4): lệnh ở đúng trần được vẽ; sâu hơn trần thì đã bị kẹp lúc dựng
    /// (cả nhánh), không panic, không tràn stack, và mỗi lần vẽ đếm một ở `nested_too_deep` (lệnh ngoài cùng
    /// vượt trần), kể cả chuỗi 10 000 tầng. Viewport là một tầng như segment: độ sâu trong nội dung của nó
    /// cộng tiếp độ sâu bên ngoài. Mỗi cảnh vẽ hai lần (lần sau dựng lại `Arc` và đổi màu lá) để damage cũng
    /// đi hết chiều sâu đã vẽ.
    #[test]
    fn offscreen_nesting_deeper_than_the_cap_is_clamped_and_counted() {
        use crate::display_list::{MAX_SEGMENT_DEPTH, ViewportPrimitive};
        use crate::geometry::{Point, Rect};
        let _watchdog = crate::gpu::test_watchdog();
        let Some(mut renderer) = software_renderer() else {
            return;
        };
        let size = Size::new(32.0, 16.0);
        let red = Color::rgb(1.0, 0.0, 0.0);
        // Lá ở độ sâu `depth`: hình tại x = 2; tầng 1 có thêm một hình tại x = 20 (luôn được vẽ).
        let chain = |depth: usize, leaf: Color| {
            segment_chain(depth, |level, list| {
                if level == 1 {
                    list.push_rect(small_rect(20.0, Color::WHITE));
                }
                if level == depth {
                    list.push_rect(small_rect(2.0, leaf));
                }
            })
        };
        let lit = |image: &Image, x: u32| image.pixel(x, 4)[..3] != [0, 0, 0];
        let clamped =
            |renderer: &OffscreenRenderer| renderer.resource_stats().diagnostics.nested_too_deep;
        for (depth, drawn) in [
            (MAX_SEGMENT_DEPTH, true),
            (MAX_SEGMENT_DEPTH + 1, false),
            (10_000, false),
        ] {
            for (frame, leaf) in [red, Color::rgb(0.0, 1.0, 0.0)].into_iter().enumerate() {
                let before = clamped(&renderer);
                let image = renderer
                    .render(&chain(depth, leaf), size, 1.0, Color::BLACK, None)
                    .unwrap_or_else(|e| panic!("độ sâu {depth}, khung {frame}: {e}"));
                assert_eq!(
                    clamped(&renderer) - before,
                    u64::from(!drawn),
                    "độ sâu {depth}, khung {frame}: nested_too_deep"
                );
                assert_eq!(lit(&image, 4), drawn, "độ sâu {depth}: lá");
                assert!(lit(&image, 22), "độ sâu {depth}: tầng 1 phải được vẽ");
            }
        }
        // Viewport ở độ sâu trần / 2 + 1 chứa chuỗi `inner` tầng: tổng `trần / 2 + 1 + inner`.
        let half = MAX_SEGMENT_DEPTH / 2;
        for (inner, drawn) in [(half - 1, true), (half, false)] {
            let mut content = Some(chain(inner, red));
            let list = segment_chain(half, |level, list| {
                if level == half {
                    list.push_viewport(ViewportPrimitive::new(
                        Rect::new(Point::new(0.0, 0.0), size),
                        Color::BLACK,
                        content.take().expect("một viewport"),
                    ));
                }
            });
            let before = clamped(&renderer);
            let image = renderer
                .render(&list, size, 1.0, Color::BLACK, None)
                .unwrap();
            assert_eq!(
                clamped(&renderer) - before,
                u64::from(!drawn),
                "viewport chứa {inner} tầng: độ sâu tính chung"
            );
            assert_eq!(lit(&image, 4), drawn, "viewport chứa {inner} tầng: lá");
            assert!(
                lit(&image, 22),
                "viewport chứa {inner} tầng: tầng 1 của nội dung"
            );
        }
        // Tái hiện Codex e-d1-r4: chuỗi 200 000 viewport lồng nhau, vẽ ở mức đo mặc định (khung đầu ghi
        // damage và chép phần rời của gốc). Trước khi sửa: tràn stack 2 MiB của luồng test. Chỉ viewport
        // ngoài cùng được vẽ; lệnh bị kẹp nằm trong phần bộ vẽ bỏ qua nên không đếm.
        let mut viewports = DisplayList::new();
        viewports.push_rect(small_rect(2.0, red));
        for _ in 0..200_000 {
            let mut next = DisplayList::new();
            next.push_viewport(ViewportPrimitive::new(
                Rect::new(Point::new(0.0, 0.0), size),
                Color::BLACK,
                viewports,
            ));
            viewports = next;
        }
        let (before, skipped) = (
            clamped(&renderer),
            renderer.resource_stats().diagnostics.viewports_skipped,
        );
        for _ in 0..2 {
            renderer
                .render(&viewports, size, 1.0, Color::BLACK, None)
                .unwrap();
        }
        assert_eq!(clamped(&renderer), before);
        assert_eq!(
            renderer.resource_stats().diagnostics.viewports_skipped - skipped,
            2
        );
    }

    /// Codex e-d1-r4 (3): kiểm "list có chữ mà thiếu `TextSystem`" không còn thấy chữ sâu hơn trần. Chữ ở đúng
    /// trần được vẽ nên thiếu `TextSystem` là lỗi `Font`; chữ chỉ ở trần + 1 đã bị kẹp lúc dựng nên phần còn
    /// lại vẽ được và `nested_too_deep` tăng một (trước khi sửa: `Error::Font`, không vẽ gì, không đếm).
    #[test]
    fn offscreen_text_check_matches_the_drawn_part() {
        use crate::display_list::{MAX_SEGMENT_DEPTH, TextPrimitive};
        use crate::geometry::Point;
        use crate::text::TextStyle;
        let _watchdog = crate::gpu::test_watchdog();
        let Some(mut renderer) = software_renderer() else {
            return;
        };
        let size = Size::new(32.0, 16.0);
        let text = || {
            TextPrimitive::new(
                Point::new(0.0, 0.0),
                "a",
                Color::WHITE,
                TextStyle::new(12.0),
            )
        };
        let text_at = |depth: usize| {
            segment_chain(depth, |level, list| {
                if level == 1 {
                    list.push_rect(small_rect(20.0, Color::WHITE));
                }
                if level == depth {
                    list.push_text(text());
                }
            })
        };
        let stats = |renderer: &OffscreenRenderer| renderer.resource_stats().diagnostics;
        let result = renderer.render(&text_at(MAX_SEGMENT_DEPTH), size, 1.0, Color::BLACK, None);
        assert!(matches!(result, Err(Error::Font(_))), "{result:?}");
        let before = stats(&renderer).nested_too_deep;
        let image = renderer
            .render(
                &text_at(MAX_SEGMENT_DEPTH + 1),
                size,
                1.0,
                Color::BLACK,
                None,
            )
            .expect("chữ duy nhất đã bị kẹp: không cần TextSystem");
        assert_eq!(stats(&renderer).nested_too_deep - before, 1);
        assert!(
            image.pixel(22, 4)[..3] != [0, 0, 0],
            "phần hợp lệ phải được vẽ"
        );
    }

    /// Codex e-d1-r4 (C), phần GPU: list ngẫu nhiên lồng sâu bất kỳ (`display_list::deep`, mọi đường dựng
    /// công khai) giữ bất biến độ sâu, vẽ được ở mức đo mặc định (damage ghi và so) trên luồng test với
    /// stack mặc định, và mỗi lần vẽ `nested_too_deep` tăng đúng số lệnh bị kẹp trong phần được vẽ theo
    /// mô hình tham chiếu.
    #[test]
    fn offscreen_random_deep_lists_render_within_the_cap() {
        use crate::display_list::deep;
        use crate::gpu::damage_tests::{FONT, fresh_arcs};
        let _watchdog = crate::gpu::test_watchdog();
        let Some(mut renderer) = software_renderer() else {
            return;
        };
        let mut system = TextSystem::with_font_data(FONT.to_vec()).unwrap();
        let size = Size::new(64.0, 48.0);
        for seed in 0..12_u64 {
            let levels = [0, 63, 64, 65, 300, 3_000][seed as usize % 6];
            let built = deep::random(9_400 + seed, levels);
            if let Err(e) = built.check() {
                panic!("hạt {seed}: {e}");
            }
            let expected = built.expected().drawn_too_deep as u64;
            let fresh = fresh_arcs(&built.list);
            for (frame, list) in [&built.list, &built.list, &fresh].into_iter().enumerate() {
                let before = renderer.resource_stats().diagnostics.nested_too_deep;
                renderer
                    .render(list, size, 1.0, Color::BLACK, Some(&mut system))
                    .unwrap_or_else(|e| panic!("hạt {seed}, khung {frame}: {e}"));
                let counted = renderer.resource_stats().diagnostics.nested_too_deep - before;
                // `fresh_arcs` dựng lại list qua `push` từ phần đã kẹp: không còn gì để kẹp.
                let want = if frame < 2 { expected } else { 0 };
                assert_eq!(counted, want, "hạt {seed}, khung {frame}");
            }
        }
    }

    /// Đo stack mỗi tầng lồng của bộ vẽ (lượt dựng instance `add_list` cộng phép so damage `Diff::level`; in
    /// dòng `MEASURED`, số ghi ở `changes/E-D1.md`), rồi vẽ cảnh xấu nhất trong trần trên một luồng có stack
    /// 1 MiB (cỡ luồng chính Windows): chuỗi gốc và chuỗi trong một viewport đều chạm đúng trần (độ sâu tính
    /// chung), có chữ ở tầng sâu nhất được vẽ, đều lồng tiếp tới 10 000 tầng; mỗi khung dựng lại `Arc` và đổi
    /// lá để damage so hết chiều sâu. Không tràn stack là đạt. Watchdog của phần vẽ được tạo TRONG luồng
    /// 1 MiB (luồng chờ khoá GPU), vì `lock_gpu` chỉ báo pha chờ khoá cho watchdog của chính luồng gọi nó
    /// (Codex e-d1-r4 (2)).
    // Dùng luồng; wasm32 không có luồng (ADR 0018).
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn offscreen_segment_depth_fits_a_one_mib_stack() {
        use crate::damage::stack_probe;
        use crate::display_list::{MAX_SEGMENT_DEPTH, TextPrimitive, ViewportPrimitive};
        use crate::geometry::{Point, Rect};
        use crate::gpu::damage_tests::FONT;
        use crate::text::TextStyle;
        let watchdog = crate::gpu::test_watchdog();
        let Some(mut renderer) = software_renderer() else {
            return;
        };
        let mut system = TextSystem::with_font_data(FONT.to_vec()).unwrap();
        let size = Size::new(48.0, 24.0);
        let chain = |depth: usize, leaf: Color| {
            segment_chain(depth, |level, list| {
                if level == depth {
                    list.push_rect(small_rect(2.0, leaf));
                }
            })
        };
        // Stack (byte) bộ vẽ dùng dưới khung gọi `render`, ở khung thứ hai (damage so hết chiều sâu).
        let mut used = |depth: usize| {
            renderer
                .render(&chain(depth, Color::WHITE), size, 1.0, Color::BLACK, None)
                .unwrap();
            let marker = 0_u8;
            let top = std::ptr::from_ref(std::hint::black_box(&marker)).addr();
            let _ = stack_probe::take();
            renderer
                .render(&chain(depth, Color::BLACK), size, 1.0, Color::BLACK, None)
                .unwrap();
            top.checked_sub(stack_probe::take())
                .expect("bộ vẽ phải ghi điểm đo stack dưới khung gọi")
        };
        let (one, cap) = (used(1), used(MAX_SEGMENT_DEPTH));
        let per_level = cap.saturating_sub(one) / (MAX_SEGMENT_DEPTH - 1);
        eprintln!(
            "MEASURED segment stack: độ sâu 1: {one} B, độ sâu {MAX_SEGMENT_DEPTH}: {cap} B, {per_level} B/tầng"
        );
        // Chữ và hình ở tầng có nội dung nằm đúng độ sâu trần (`at` là độ sâu của segment chứa chúng).
        let leaves = move |frame: usize, at: usize, level: usize, list: &mut DisplayList| {
            if level == at {
                let leaf = if frame == 0 {
                    Color::WHITE
                } else {
                    Color::rgb(0.5, 0.5, 0.5)
                };
                list.push_rect(small_rect(2.0, leaf));
                list.push_text(TextPrimitive::new(
                    Point::new(8.0, 2.0),
                    "Đ",
                    leaf,
                    TextStyle::new(12.0),
                ));
            }
        };
        let worst = move |frame: usize| {
            // Trong viewport ở độ sâu 2 (segment tầng 1 chứa nó): segment tầng `trần - 2` sâu đúng trần.
            let inner = segment_chain(10_000, |level, list| {
                leaves(frame, MAX_SEGMENT_DEPTH - 2, level, list)
            });
            let mut inner = Some(inner);
            segment_chain(10_000, |level, list| {
                if level == 1 {
                    list.push_viewport(ViewportPrimitive::new(
                        Rect::new(Point::new(24.0, 0.0), Size::new(24.0, 24.0)),
                        Color::BLACK,
                        inner.take().expect("một viewport"),
                    ));
                }
                leaves(frame, MAX_SEGMENT_DEPTH, level, list);
            })
        };
        // Luồng này chỉ chờ luồng vẽ: bỏ watchdog của nó, luồng vẽ có watchdog riêng.
        drop(watchdog);
        let clamped = std::thread::Builder::new()
            .name("offscreen_segment_depth_fits_a_one_mib_stack/1MiB".into())
            .stack_size(1 << 20)
            .spawn(move || {
                let _watchdog = crate::gpu::test_watchdog();
                for frame in 0..2 {
                    renderer
                        .render(&worst(frame), size, 1.0, Color::BLACK, Some(&mut system))
                        .unwrap();
                }
                renderer.resource_stats().diagnostics.nested_too_deep
            })
            .expect("luồng 1 MiB")
            .join()
            .expect("vẽ cảnh sâu nhất trên stack 1 MiB");
        // Mỗi khung: segment độ sâu 65 ở gốc và trong viewport.
        assert_eq!(clamped, 4);
    }

    /// Q5 (chủ dự án): segment vẽ đúng như nội dung đặt tại chỗ. Ảnh của list có segment (lồng, trong
    /// clip, trong viewport) giống hệt từng byte ảnh của bản trải phẳng (`model::flatten`, dựng bằng
    /// `iter_flat`).
    #[test]
    fn offscreen_segments_render_like_flat_list() {
        use crate::damage::model::{Rng, Scene, flatten};
        use crate::gpu::damage_tests::FONT;
        let _watchdog = crate::gpu::test_watchdog();
        let Some(mut renderer) = software_renderer() else {
            return;
        };
        let mut system = TextSystem::with_font_data(FONT.to_vec()).unwrap();
        let mut with_segments = 0;
        for seed in 0..10 {
            let mut rng = Rng::new(2_000 + seed);
            let mut scene = Scene::random(&mut rng, Size::new(120.0, 90.0), true);
            for step in 0..3 {
                if step > 0 {
                    scene.mutate(&mut rng);
                }
                let list = scene.list();
                let flat = flatten(&list);
                if flat != list {
                    with_segments += 1;
                }
                let mut draw = |list: &DisplayList| {
                    renderer
                        .render(list, scene.size, 1.5, Color::BLACK, Some(&mut system))
                        .unwrap()
                };
                let (a, b) = (draw(&list), draw(&flat));
                assert_eq!(a.max_channel_diff(&b), Some(0), "hạt {seed} bước {step}");
            }
        }
        assert!(with_segments > 0, "không cảnh nào có segment");
    }

    #[test]
    fn pixel_reads_row_major() {
        let img = image(vec![1, 1, 1, 1, 2, 2, 2, 2], 2, 1);
        assert_eq!(img.pixel(1, 0), [2, 2, 2, 2]);
    }

    // -----------------------------------------------------------------------------------------
    // Biên đọc về (hợp đồng màu): mô hình tham chiếu ĐỘC LẬP, f64, viết thẳng từ định nghĩa sRGB
    // (IEC 61966-2-1) và hợp đồng "giải mã sRGB → chia alpha → mã hoá sRGB; α = 0 ⇒ RGB = 0".

    fn ref_lin(code: u8) -> f64 {
        let c = f64::from(code) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }

    /// Mã sRGB THỰC (chưa làm tròn) của giá trị tuyến tính `l` (kẹp vào `[0, 1]`).
    fn ref_enc(l: f64) -> f64 {
        let l = l.clamp(0.0, 1.0);
        255.0
            * if l <= 0.003_130_8 {
                l * 12.92
            } else {
                1.055 * l.powf(1.0 / 2.4) - 0.055
            }
    }

    /// Mã thực (chưa làm tròn) mà mô hình cho một kênh: premultiplied `code` với alpha `alpha` > 0.
    fn ref_straight(code: u8, alpha: u8) -> f64 {
        ref_enc(ref_lin(code) / (f64::from(alpha) / 255.0))
    }

    /// Byte mà target `Rgba8UnormSrgb` lưu cho màu thẳng `code` với alpha `alpha`: `round(enc(lin(C)·a))`.
    fn gpu_store(code: u8, alpha: u8) -> u8 {
        ref_enc(ref_lin(code) * f64::from(alpha) / 255.0).round() as u8
    }

    fn converted(p: [u8; 4]) -> [u8; 4] {
        let mut v = p.to_vec();
        premultiplied_to_straight(&mut v);
        [v[0], v[1], v[2], v[3]]
    }

    /// `α = 0` ⇒ RGB = 0 với MỌI giá trị RGB đọc về (kể cả RGB khác 0, vốn không hợp lệ ở premultiplied).
    #[test]
    fn readback_alpha_zero_gives_zero_rgb() {
        for c in 0..=255_u8 {
            assert_eq!(converted([c, 255 - c, c / 2, 0]), [0; 4], "c = {c}");
        }
    }

    /// `α = 255`: byte giữ nguyên (đổi là đồng nhất), nên ảnh nền đục không đổi qua biên.
    #[test]
    fn readback_opaque_is_unchanged() {
        for c in 0..=255_u8 {
            let p = [c, 255 - c, c / 3, 255];
            assert_eq!(converted(p), p);
        }
    }

    /// Mọi `(mã, α)` với `0 < α < 255` (65 024 cặp) khớp mô hình f64 từng mã. Chỉ cho lệch 1 mã ở chỗ giá trị
    /// thực của mô hình cách `x,5` dưới 0,01 mã (làm tròn f32 với f64 có thể chọn khác nhau); alpha giữ nguyên.
    #[test]
    fn readback_matches_the_reference_model_for_every_code_and_alpha() {
        for alpha in 1..=254_u8 {
            for code in 0..=255_u8 {
                let got = converted([code, code, code, alpha]);
                let want = ref_straight(code, alpha);
                let near_tie = (want.fract() - 0.5).abs() < 0.01;
                let diff = (f64::from(got[0]) - want.round()).abs();
                assert!(
                    diff == 0.0 || (near_tie && diff <= 1.0),
                    "mã {code}, α {alpha}: được {}, mô hình {want:.3}",
                    got[0]
                );
                assert_eq!(got[3], alpha);
            }
        }
    }

    /// Giá trị tính tay (mã /255), alpha 128 (`a` = 0,50196):
    /// - `(93, 128)`: `lin(93)` = 0,10948, chia `a` = 0,21810, `enc` = 128,6 ⇒ 129. (93 là byte mà GPU lưu cho
    ///   màu thẳng 128 ở `α = 128`: `enc(lin(128)·a)` = 92,55 ⇒ 93.) Chia SAI không gian (mã/`a`) cho 185.
    /// - `(188, 128)`: `lin(188)` = 0,50290, chia `a` = 1,0019, kẹp 1 ⇒ 255 (lượng tử hoá vượt 1 chút: kẹp).
    /// - `(255, 1)`: `lin(255)/(1/255)` = 255, kẹp 1 ⇒ 255: chia cho alpha rất nhỏ không tràn, không NaN.
    /// - `(1, 1)`: `lin(1)` = 0,000304, chia `1/255` = 0,0774, `enc` = 79,3 ⇒ 79.
    #[test]
    fn readback_hand_computed_values() {
        assert_eq!(converted([93, 188, 0, 128]), [129, 255, 0, 128]);
        assert_eq!(converted([255, 1, 0, 1]), [255, 79, 0, 1]);
        assert_eq!(gpu_store(128, 128), 93);
    }

    /// Khứ hồi: màu thẳng `C` → byte GPU lưu (`gpu_store`, một lần ghi với alpha đúng bằng mã `α`) → biên đọc
    /// về cho lại `C` trong `⌈0,5 · 255 / α⌉` mã, số NGUYÊN làm tròn lên (cũng là ngưỡng ghi ở `docs/SDK.md`).
    /// Ý: byte lưu lệch tối đa 0,5 mã trên giá trị đã nhân, phép chia khuếch đại khoảng `1/a` lần, rồi byte kết
    /// quả lại làm tròn; số thực `0,5 · 255 / α` (chưa làm tròn lên) KHÔNG là ngưỡng: `C` 139, α 253 lưu 138,
    /// đọc về 138 (lệch 1 > 0,504); `C` 6, α 22 lưu 1, đọc về 12 (lệch 6 > 5,80). Kiểm mọi `C`, mọi
    /// `0 < α < 255`. Mã hoá sRGB hai lần, hay chia trong không gian mã, vượt ngưỡng này ở α 128 (vd. `C` = 128:
    /// đúng 129, sai không gian 185).
    #[test]
    fn readback_round_trips_straight_colours_within_the_quantisation_bound() {
        for (c, alpha, stored, back) in [(139, 253, 138, 138), (6, 22, 1, 12)] {
            assert_eq!(gpu_store(c, alpha), stored);
            assert_eq!(converted([stored, stored, stored, alpha])[0], back);
            let lag = f64::from(c.abs_diff(back));
            assert!(lag > 0.5 * 255.0 / f64::from(alpha));
            assert!(lag <= (0.5 * 255.0 / f64::from(alpha)).ceil());
        }
        for alpha in 1..=254_u8 {
            let bound = (0.5 * 255.0 / f64::from(alpha)).ceil();
            for c in 0..=255_u8 {
                let stored = gpu_store(c, alpha);
                let got = converted([stored, stored, stored, alpha])[0];
                assert!(
                    (f64::from(got) - f64::from(c)).abs() <= bound,
                    "C {c}, α {alpha}: byte lưu {stored}, đọc về {got}, ngưỡng {bound}"
                );
            }
        }
    }

    /// ĐO, không kiểm: chi phí biên đọc về trên ảnh 2560x1600 (4,1 Mpx) mọi pixel bán trong suốt, bản
    /// release. Chạy tay: `cargo test --release -p macon-engine --lib -- --ignored readback_conversion_cost
    /// --nocapture`. Số đo ghi ở `changes/WP-ALPHA.md`.
    #[test]
    #[ignore = "đo hiệu năng, chạy tay ở bản release"]
    fn readback_conversion_cost() {
        let pixels = 2560 * 1600;
        let mut rgba: Vec<u8> = (0..pixels * 4)
            .map(|i| {
                if i % 4 == 3 {
                    1 + (i / 4 % 254) as u8
                } else {
                    (i * 7 % 251) as u8
                }
            })
            .collect();
        let build = Instant::now();
        let _ = straight_table();
        let build = build.elapsed();
        let mut samples: Vec<f64> = (0..20)
            .map(|_| {
                let start = Instant::now();
                premultiplied_to_straight(std::hint::black_box(&mut rgba));
                start.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        samples.sort_by(f64::total_cmp);
        eprintln!(
            "MEASURED readback conversion: table built in {:.3} ms; {pixels} translucent px: p50 {:.3} ms, min {:.3} ms ({:.2} ns/px at p50)",
            build.as_secs_f64() * 1e3,
            samples[10],
            samples[0],
            samples[10] * 1e6 / pixels as f64
        );
    }

    /// T-α ca 4 (tint alpha của blit < 1). Chưa có API công khai đặt opacity cho viewport (tint là hằng
    /// `(1, 1, 1, 1)` trong `gpu/draw.rs`), nên đo qua móc chỉ-test `set_test_blit_tint`: cùng shader, cùng
    /// blend, cùng đường đọc về. Hợp đồng: blit nhân CẢ RGBA của texel premultiplied với `t`, rồi blend
    /// premultiplied: `T·t + Bd·(1 − Ta·t)`.
    ///
    /// Viewport nền trong suốt; nửa trái hình `Cs` `α = 0,5` (texel `(Cs·0,5, 0,5)`), nửa phải hình đục `Cb`
    /// (texel `(Cb, 1)`), trên nền cha đục `Bd`:
    /// - trái:  `Cs·0,5·t + Bd·(1 − 0,5·t)`;
    /// - phải:  `Cb·t + Bd·(1 − t)`.
    ///
    /// Ngưỡng 2 mã: texture viewport 8 bit (≤ 0,5 mã trên giá trị đã nhân, ≤ 0,3 mã sau khi nhân `t`), alpha
    /// 8 bit (≤ 0,5 mã), làm tròn lần ghi cuối 0,5 mã. Giá trị tính tay với `t` = 0,5 ở chú thích từng probe.
    #[test]
    fn blit_tint_below_one_scales_premultiplied_rgba() {
        use crate::display_list::{RectPrimitive, ViewportPrimitive};
        use crate::geometry::{Point, Rect};
        let _watchdog = crate::gpu::test_watchdog();
        let Some(mut renderer) = software_renderer() else {
            return;
        };
        let code = |c: [u8; 3], a: f32| {
            Color::new(
                f32::from(c[0]) / 255.0,
                f32::from(c[1]) / 255.0,
                f32::from(c[2]) / 255.0,
                a,
            )
        };
        let (parent, shape, solid) = ([90_u8, 130, 170], [250_u8, 200, 60], [30_u8, 140, 220]);
        let mut content = DisplayList::new();
        content.push_rect(RectPrimitive::new(
            Rect::new(Point::new(0.0, 0.0), Size::new(24.0, 32.0)),
            code(shape, 0.5),
        ));
        content.push_rect(RectPrimitive::new(
            Rect::new(Point::new(24.0, 0.0), Size::new(24.0, 32.0)),
            code(solid, 1.0),
        ));
        let mut list = DisplayList::new();
        list.push_viewport(ViewportPrimitive::new(
            Rect::new(Point::new(8.0, 8.0), Size::new(48.0, 32.0)),
            Color::new(0.0, 0.0, 0.0, 0.0),
            content,
        ));
        // Nền cha đục nên alpha đích luôn 255.
        let expect = |src: [u8; 3], k: f64, t: f64| -> [f64; 4] {
            std::array::from_fn(|i| {
                if i == 3 {
                    255.0
                } else {
                    ref_enc(ref_lin(src[i]) * k * t + ref_lin(parent[i]) * (1.0 - k * t))
                }
            })
        };
        for t in [1.0_f32, 0.5, 0.0] {
            crate::gpu::set_test_blit_tint([1.0, 1.0, 1.0, t]);
            let image = renderer
                .render(&list, Size::new(64.0, 48.0), 1.0, code(parent, 1.0), None)
                .unwrap();
            // t = 0,5, tính tay (mã thực): trái `enc(lin(Cs)·0,25 + lin(Bd)·0,75)` = (152,4; 151,5; 151,7),
            // `lin(Cs)` = (0,9560; 0,5776; 0,0452); phải `enc(lin(Cb)·0,5 + lin(Bd)·0,5)` = (67,9; 135,1; 197,1).
            for (probe, (x, y), src, k) in [
                ("trái", (20, 24), shape, 0.5),
                ("phải", (44, 24), solid, 1.0),
            ] {
                let want = expect(src, k, f64::from(t));
                let got = image.pixel(x, y);
                let diff = (0..4)
                    .map(|i| (f64::from(got[i]) - want[i]).abs())
                    .fold(0.0, f64::max);
                assert!(
                    diff <= 2.0,
                    "tint {t}, {probe}: được {got:?}, kỳ vọng {want:?} (lệch {diff:.2})"
                );
            }
        }
        crate::gpu::set_test_blit_tint([1.0; 4]);
    }
}
