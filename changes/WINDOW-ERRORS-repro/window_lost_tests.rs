//! Tái hiện W-1 (changes/WINDOW-ERRORS.md): mất device GIỮA khung ở đường cửa sổ. Chạy được trên `main` và trên #211.
//!
//! Đây KHÔNG phải mã sản phẩm: `stage.sh` chép tệp vào `src/gpu/` của một cây tạm. Khung chạy đúng các hàm mà
//! `Renderer::render` gọi (`draw`, `submit_frame` trong `with_frame_scopes`, rồi `settle_frame`, `frame_after_draw`), trên
//! texture đại diện cho bề mặt; không có `configure`, `get_current_texture`, `present` (cần cửa sổ thật).

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use super::context::Gpu;
use super::frame::{DrawReport, frame_after_draw};
use super::scope::with_frame_scopes;
use super::surface::settle_frame;
use super::unpremultiply::{FORMAT, half_green};
use crate::Error;
use crate::display_list::DisplayList;
use crate::geometry::Color;
use crate::profile::ProfileLevel;
use crate::runtime::frame::FrameOutcome;
use crate::text::TextSystem;
use crate::time::Instant;

pub(super) const SIZE: (u32, u32) = (64, 48);

/// Device phần mềm có `TIMESTAMP_QUERY` nếu adapter có, và bộ đếm lỗi ngoài scope như `surface::attach_health`.
pub(super) struct Window {
    pub(super) device: wgpu::Device,
    pub(super) queue: wgpu::Queue,
    pub(super) gpu: Gpu,
    pub(super) uncaptured: Arc<AtomicU64>,
    attempt: u64,
}

impl Window {
    pub(super) fn new() -> Option<Self> {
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
            println!("SKIPPED: no software adapter");
            return None;
        };
        let info = adapter.get_info();
        println!(
            "  adapter: {} | {:?} | {} {}",
            info.name, info.backend, info.driver, info.driver_info
        );
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_features: adapter.features() & wgpu::Features::TIMESTAMP_QUERY,
            ..Default::default()
        }))
        .expect("device");
        let uncaptured = Arc::new(AtomicU64::new(0));
        let count = Arc::clone(&uncaptured);
        device.on_uncaptured_error(Arc::new(move |e: wgpu::Error| {
            println!("  ngoài scope: {}", first_line(&e.to_string()));
            count.fetch_add(1, Ordering::Relaxed);
        }));
        let gpu = Gpu::new(device.clone(), queue.clone(), FORMAT).expect("bộ vẽ");
        Some(Self {
            device,
            queue,
            gpu,
            uncaptured,
            attempt: 0,
        })
    }

    /// Một lần thử khung như `Runner::dispatch_event` + `Renderer::render`. `oom`: scope hết bộ nhớ báo lỗi (đọc sau khung).
    pub(super) fn frame(
        &mut self,
        list: &DisplayList,
        text: &mut TextSystem,
        level: ProfileLevel,
        oom: impl FnOnce() -> bool,
    ) -> (FrameOutcome, wgpu::Texture) {
        self.attempt += 1;
        self.gpu.begin_attempt(self.attempt, level);
        // Như `render`: số đếm ngoài scope đọc SAU `begin_attempt`.
        let before = self.uncaptured.load(Ordering::Relaxed);
        let target = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("surface stand-in"),
            size: wgpu::Extent3d {
                width: SIZE.0,
                height: SIZE.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let device = self.device.clone();
        let gpu = &mut self.gpu;
        let (overflowed, errors) = with_frame_scopes(&device, || {
            let overflowed = gpu.draw(&view, Color::BLACK, list, Some(text), 1.0, SIZE);
            gpu.submit_frame(&Instant::now);
            overflowed
        });
        let out_of_memory = errors.out_of_memory | oom();
        let stray = self.uncaptured.load(Ordering::Relaxed) - before;
        let validation = errors
            .validation
            .or((stray > 0).then(|| format!("{stray} uncaptured")));
        settle_frame(gpu, None, out_of_memory || validation.is_some());
        let lost = gpu.check_device().err().map(|e| e.to_string());
        let outcome = frame_after_draw(DrawReport {
            lost: lost.as_deref(),
            out_of_memory,
            validation: validation.as_deref(),
            overflowed,
            ..DrawReport::default()
        });
        gpu.end_attempt();
        (outcome, target)
    }
}

pub(super) fn first_line(s: &str) -> String {
    s.lines().take(4).collect::<Vec<_>>().join(" | ")
}

/// W-1: device mất sau khi lập kế hoạch khung, trước khi tạo buffer instance (GPU reset giữa khung). Mong đợi:
/// `GpuError(Device)`, không panic.
#[test]
fn device_lost_mid_frame_is_reported_not_a_panic() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut w) = Window::new() else { return };
    let mut text = TextSystem::deterministic();
    let list = half_green(SIZE);
    let (clean, _) = w.frame(&list, &mut text, ProfileLevel::Counters, || false);
    assert_eq!(
        clean,
        FrameOutcome::Success { presented: true },
        "đối chứng"
    );
    let device = w.device.clone();
    // Móc không được panic: `catch_unwind` bên dưới sẽ lẫn nó với panic của đường dựng khung.
    let injected = Arc::new(AtomicBool::new(false));
    let done = Arc::clone(&injected);
    w.gpu.mid_frame = Some(Box::new(move || {
        device.destroy();
        // Chờ (có hạn) để callback mất device chạy ngay trong khung, như khi driver báo mất device cho một lệnh.
        let polled = device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(std::time::Duration::from_secs(10)),
        });
        match polled {
            Ok(_) => done.store(true, Ordering::SeqCst),
            Err(e) => println!("  móc tiêm: poll lỗi: {e}"),
        }
    }));
    let result = catch_unwind(AssertUnwindSafe(|| {
        w.frame(&list, &mut text, ProfileLevel::Counters, || false)
            .0
    }));
    let injected = injected.load(Ordering::SeqCst);
    let outcome = match result {
        Ok(outcome) => outcome,
        Err(_) => {
            // Encoder còn mở trong `Gpu`: bỏ cả bộ vẽ, không chạy destructor trên trạng thái dở. Tài nguyên được thu hồi
            // khi tiến trình kết thúc, nên chạy module này trong lệnh `cargo test` riêng (xem `stage.sh`).
            std::mem::forget(w);
            assert!(
                injected,
                "khung PANIC trước khi móc tiêm xong: không kết luận được W-1"
            );
            panic!("W-1: khung PANIC khi device mất giữa khung");
        }
    };
    println!("  khung mất device: {outcome:?}");
    assert!(injected, "móc tiêm: chưa chạy hoặc poll lỗi");
    assert!(
        w.gpu.check_device().is_err(),
        "móc tiêm: callback chưa chạy"
    );
    assert!(
        matches!(&outcome, FrameOutcome::GpuError(Error::Device(m)) if m.starts_with("GPU device lost")),
        "{outcome:?}"
    );
}
