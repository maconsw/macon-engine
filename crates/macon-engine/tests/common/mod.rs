//! Hỗ trợ dùng chung cho test tích hợp GPU (`mod common;` trong từng tệp test).
//!
//! - **Test BẮT BUỘC** (cần adapter GPU và font cơ bản): thiếu tài nguyên thì `skip_required`. Bình thường chỉ in
//!   `SKIPPED:` rồi bỏ qua (máy dev không có GPU); khi đặt `MACON_REQUIRE_GPU` (CI) thì là lỗi, không bao giờ xanh giả.
//! - **Test phụ thuộc khả năng của adapter** (vd. `TIMESTAMP_QUERY`): `skip_capability` bỏ qua CÓ CHỦ ĐÍCH, in
//!   `SKIPPED-CAPABILITY: <lý do>`, không bao giờ làm fail; CI đếm và in riêng các lần này.
//! - **Watchdog**: mỗi test đăng ký một hạn chót. Treo thật (vòng quay bận trong driver) không tự kết thúc, nên khi quá
//!   hạn watchdog in tên test, các test đang chạy và (Linux) trạng thái + CPU từng luồng, rồi `abort()` để CI báo lỗi
//!   thay vì chờ tới timeout của job. Chạy với `--nocapture` để thấy bản dump. Đổi hạn bằng `MACON_TEST_TIMEOUT_SECS`.
//! - `scissor_probe`: phép dò scissor 4 mẫu bằng wgpu thuần (WP-MSAA 3.9), dùng chung với
//!   `src/gpu/msaa_probe_tests.rs`; `tests/clip.rs` gọi qua [`probe_scissor_of`].
//! - `golden`: so với ảnh golden ở cả `Msaa::Off` và `Msaa::X4`.
#![allow(dead_code)]

pub mod golden;
pub mod scissor_probe;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use macon_engine::Error;
use macon_engine::display_list::DisplayList;
use macon_engine::geometry::{Color, Size};
use macon_engine::graphics::msaa::Msaa;
use macon_engine::offscreen::{Image, OffscreenConfig, OffscreenRenderer};
use macon_engine::text::TextSystem;

pub fn gpu_required() -> bool {
    std::env::var_os("MACON_REQUIRE_GPU").is_some()
}

/// Bỏ qua test BẮT BUỘC vì thiếu adapter/font. Với `MACON_REQUIRE_GPU` thì panic.
pub fn skip_required(reason: &str) {
    assert!(
        !gpu_required(),
        "MACON_REQUIRE_GPU set but test would be skipped: {reason}"
    );
    eprintln!("SKIPPED: {reason}");
}

/// Bỏ qua có chủ đích vì adapter thiếu khả năng tùy chọn. Không bao giờ fail.
pub fn skip_capability(reason: &str) {
    eprintln!("SKIPPED-CAPABILITY: {reason}");
}

pub fn renderer(prefer_software: bool) -> Option<OffscreenRenderer> {
    renderer_with(OffscreenConfig::new().with_prefer_software(prefer_software))
}

/// Bộ vẽ theo `config`, hoặc `None` khi máy không có adapter (đã `skip_required`).
pub fn renderer_with(config: OffscreenConfig) -> Option<OffscreenRenderer> {
    match OffscreenRenderer::new(config) {
        Ok(renderer) => {
            eprintln!(
                "adapter (prefer_software={}): {}",
                config.prefer_software,
                renderer.adapter_name()
            );
            Some(renderer)
        }
        Err(Error::NoAdapter(reason)) => {
            skip_required(&format!("no GPU adapter ({reason})"));
            None
        }
        Err(other) => panic!("unexpected error: {other}"),
    }
}

/// Bộ vẽ ở một mức MSAA. [`MsaaRenderer::render`] đòi khung thật sự vẽ ở mức đó, để ca `X4` không xanh vì đã hạ xuống 1
/// mẫu.
pub struct MsaaRenderer {
    /// Tên test, cho [`MsaaRenderer::case`]: mặc định là tên luồng (libtest đặt theo tên test).
    pub test: String,
    pub msaa: Msaa,
    pub prefer_software: bool,
    pub r: OffscreenRenderer,
}

impl MsaaRenderer {
    /// `None` khi máy không có adapter (đã `skip_required`).
    pub fn new(prefer_software: bool, msaa: Msaa) -> Option<Self> {
        let config = OffscreenConfig::new()
            .with_prefer_software(prefer_software)
            .with_msaa(msaa);
        let thread = std::thread::current();
        Some(Self {
            test: thread.name().unwrap_or("?").to_owned(),
            msaa,
            prefer_software,
            r: renderer_with(config)?,
        })
    }

    /// `software`, `default`, `software x4` hoặc `default x4`.
    pub fn label(&self) -> String {
        let adapter = if self.prefer_software {
            "software"
        } else {
            "default"
        };
        match self.msaa {
            Msaa::Off => adapter.to_owned(),
            _ => format!("{adapter} x4"),
        }
    }

    /// Ca đang chạy, cho thông báo của mọi khẳng định: test, mức MSAA, scale và adapter. Log CI là bằng chứng duy nhất trên
    /// adapter mà máy dev không có (WARP), nên thông báo phải tự đủ.
    pub fn case(&self, scale: f32) -> String {
        format!(
            "test={} msaa={:?} scale={scale} adapter=\"{}\"",
            self.test,
            self.msaa,
            self.r.adapter_name()
        )
    }

    /// Vẽ một khung phải thành công ở đúng mức MSAA đã cấu hình.
    pub fn render(
        &mut self,
        list: &DisplayList,
        size: Size,
        scale: f32,
        clear: Color,
        text: Option<&mut TextSystem>,
    ) -> Image {
        let case = self.case(scale);
        let image = self
            .r
            .render(list, size, scale, clear, text)
            .unwrap_or_else(|e| panic!("{case}: render: {e}"));
        // Attachment cỡ đích (16 byte mỗi pixel) nằm trong đỉnh byte target tạm của khung khi và chỉ khi khung vẽ ở 4 mẫu.
        let stats = self.r.last_frame_stats();
        let attachment = u64::from(image.width) * u64::from(image.height) * 16;
        assert_eq!(stats.effects_degraded, 0, "{case}: khung bị hạ");
        assert_eq!(
            stats.transient_peak_bytes >= attachment,
            self.msaa == Msaa::X4,
            "{case}: đỉnh target tạm {} byte, attachment {attachment} byte",
            stats.transient_peak_bytes
        );
        image
    }
}

/// Định danh adapter của một phép dò: hai adapter cùng tên nhưng khác backend hay driver là hai định danh.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterId {
    pub name: String,
    pub backend: wgpu::Backend,
    pub vendor: u32,
    pub device: u32,
    pub driver: String,
}

impl AdapterId {
    fn of(info: wgpu::AdapterInfo) -> Self {
        Self {
            name: info.name,
            backend: info.backend,
            vendor: info.vendor,
            device: info.device,
            driver: format!("{} {}", info.driver, info.driver_info),
        }
    }
}

impl std::fmt::Display for AdapterId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "adapter=\"{}\" backend={:?} driver=\"{}\"",
            self.name, self.backend, self.driver
        )
    }
}

/// Kết quả dò theo định danh adapter, mỗi định danh dò đúng một lần trong tiến trình.
pub struct ProbeCache<T>(Vec<(AdapterId, T)>);

impl<T: Clone> ProbeCache<T> {
    pub const fn new() -> Self {
        Self(Vec::new())
    }

    /// Kết quả của đúng adapter `id`; chưa có thì chạy `probe`.
    pub fn get_or_probe(&mut self, id: &AdapterId, probe: impl FnOnce() -> T) -> T {
        if let Some((_, known)) = self.0.iter().find(|(known, _)| known == id) {
            return known.clone();
        }
        let result = probe();
        self.0.push((id.clone(), result.clone()));
        result
    }
}

/// Dò scissor 4 mẫu ở định dạng của ảnh offscreen trên một device riêng của CÙNG adapter với `renderer`; trả kèm định danh
/// adapter đã dò. Mỗi lần gọi đều xin lại adapter đúng cách `OffscreenRenderer::new` xin và đòi tên trùng với bộ vẽ ĐANG
/// dùng (API công khai chỉ cho biết tên), rồi mới tra kết quả theo định danh: kết quả của adapter khác không bao giờ được
/// dùng. Không qua khoá GPU của engine: bên gọi phải bảo đảm không test nào khác trong tiến trình đang dùng GPU.
pub fn probe_scissor_of(renderer: &MsaaRenderer) -> (AdapterId, Arc<scissor_probe::ScissorReport>) {
    static REPORTS: Mutex<ProbeCache<Arc<scissor_probe::ScissorReport>>> =
        Mutex::new(ProbeCache::new());
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        force_fallback_adapter: renderer.prefer_software,
        ..Default::default()
    }))
    .expect("adapter của phép dò");
    let id = AdapterId::of(adapter.get_info());
    assert_eq!(
        id.name,
        renderer.r.adapter_name(),
        "phép dò phải chạy trên adapter của bộ vẽ"
    );
    let mut reports = REPORTS.lock().unwrap_or_else(PoisonError::into_inner);
    let report = reports.get_or_probe(&id, || {
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
                .expect("device của phép dò");
        Arc::new(scissor_probe::probe_scissor(
            &device,
            &queue,
            wgpu::TextureFormat::Rgba8UnormSrgb,
        ))
    });
    (id, report)
}

struct Entry {
    id: u64,
    name: String,
    started: Instant,
    limit: Duration,
}

static ACTIVE: Mutex<Vec<Entry>> = Mutex::new(Vec::new());
static NEXT_ID: AtomicU64 = AtomicU64::new(1);
static THREAD: OnceLock<()> = OnceLock::new();

/// Đăng ký test với hạn chót; huỷ đăng ký khi bị drop (test xong hoặc panic).
pub struct Watchdog(u64);

impl Watchdog {
    pub fn start(name: &str, default_secs: u64) -> Self {
        let secs = std::env::var("MACON_TEST_TIMEOUT_SECS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(default_secs);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        ACTIVE
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Entry {
                id,
                name: name.to_owned(),
                started: Instant::now(),
                limit: Duration::from_secs(secs),
            });
        THREAD.get_or_init(|| {
            std::thread::Builder::new()
                .name("test-watchdog".into())
                .spawn(watch)
                .expect("spawn watchdog");
        });
        Watchdog(id)
    }
}

impl Drop for Watchdog {
    fn drop(&mut self) {
        ACTIVE
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|e| e.id != self.0);
    }
}

/// `let _wd = common::watchdog!();` (hạn mặc định 120 s) hoặc `common::watchdog!(300)`.
macro_rules! watchdog {
    () => {
        $crate::common::Watchdog::start(std::any::type_name_of_val(&|| {}), 120)
    };
    ($secs:expr) => {
        $crate::common::Watchdog::start(std::any::type_name_of_val(&|| {}), $secs)
    };
}
pub(crate) use watchdog;

fn watch() {
    loop {
        std::thread::sleep(Duration::from_millis(500));
        let report = {
            let active = ACTIVE.lock().unwrap_or_else(PoisonError::into_inner);
            active
                .iter()
                .find(|e| e.started.elapsed() > e.limit)
                .map(|expired| {
                    let others: Vec<String> = active
                        .iter()
                        .map(|e| format!("{} ({:.1}s)", e.name, e.started.elapsed().as_secs_f32()))
                        .collect();
                    format!(
                        "HANG: test `{}` exceeded {} s; running tests: {}",
                        expired.name,
                        expired.limit.as_secs(),
                        others.join(", ")
                    )
                })
        };
        if let Some(report) = report {
            eprintln!("{report}");
            dump_threads();
            std::process::abort();
        }
    }
}

#[cfg(target_os = "linux")]
fn thread_ticks() -> Vec<(String, String, String, u64)> {
    let mut out = Vec::new();
    let Ok(dir) = std::fs::read_dir("/proc/self/task") else {
        return out;
    };
    for entry in dir.flatten() {
        let path = entry.path();
        let read = |f: &str| {
            std::fs::read_to_string(path.join(f))
                .unwrap_or_default()
                .trim()
                .to_owned()
        };
        let stat = read("stat");
        // Sau ")" của tên tiến trình: state là trường 3; utime và stime là trường 14, 15.
        let fields: Vec<&str> = stat
            .rsplit_once(") ")
            .map(|(_, rest)| rest.split_whitespace().collect())
            .unwrap_or_default();
        let ticks = |i: usize| {
            fields
                .get(i)
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(0)
        };
        out.push((
            format!("{} {}", entry.file_name().to_string_lossy(), read("comm")),
            fields.first().copied().unwrap_or("?").to_owned(),
            read("wchan"),
            ticks(11) + ticks(12),
        ));
    }
    out
}

/// Hai mẫu cách nhau 1 s: luồng có `cpu` lớn mà trạng thái R là vòng quay bận.
#[cfg(target_os = "linux")]
fn dump_threads() {
    let before = thread_ticks();
    std::thread::sleep(Duration::from_secs(1));
    eprintln!("thread dump (state, wchan, CPU ticks in the last second):");
    for (name, state, wchan, ticks) in thread_ticks() {
        let delta = before
            .iter()
            .find(|b| b.0 == name)
            .map_or(ticks, |b| ticks.saturating_sub(b.3));
        eprintln!("  {name:<28} state={state} wchan={wchan} cpu={delta}");
    }
}

#[cfg(not(target_os = "linux"))]
fn dump_threads() {
    eprintln!("thread dump: only implemented on Linux");
}
