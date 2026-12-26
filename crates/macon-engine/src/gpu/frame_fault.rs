//! Lỗi GPU tiêm vào một lượt vẽ (chỉ test, issue #202): làm hỏng đúng một chặng của khung mà không cần GPU hết bộ nhớ
//! thật, tất định trên mọi adapter.
//!
//! Tài nguyên hỏng là hỏng THẬT: chặng bị tiêm tạo nó với mô tả sai (buffer không `usage`, texture 0 mip, query set 0 query; ở `Mapping` là buffer tốt bị bỏ lại khi còn map), wgpu báo lỗi validation và
//! trả tài nguyên không hợp lệ, như khi cấp phát thất bại, nên mọi bước sau đó chạy đúng đường của lỗi thật. Phần duy
//! nhất giả là phân loại hết bộ nhớ: [`take_out_of_memory`] cho scope `OutOfMemory` của lượt một lỗi dựng sẵn. Mất
//! device cũng thật (`device.destroy()` rồi chờ callback, có hạn [`LOST_WAIT_LIMIT`]).

use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::time::Duration;

use crate::resource::GpuHealth;

/// Hạn chờ callback mất device sau `device.destroy()`, bằng hạn chờ GPU của `textures.rs` (`GPU_WAIT_LIMIT`).
const LOST_WAIT_LIMIT: Duration = Duration::from_secs(10);

/// Chặng của lượt vẽ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stage {
    /// Vòng query của profiler (`FrameTimer::new`, mức `GpuTimings`).
    FrameTimer,
    /// Query set của timer đồng bộ cũ khi `reserve` tạo lại.
    LegacyTimer,
    /// Texture đích của offscreen.
    Target,
    /// Texture viewport của pool.
    Viewport,
    /// Render target bền vững `R`.
    Scene,
    /// Texture 1 × 1 giữ màu xoá của đường P.
    ClearColor,
    /// Pipeline đưa `R` lên đích không nhận bản chép.
    SceneBlit,
    /// Pipeline của pass 3D.
    Scene3dPipeline,
    /// Attachment nhiều mẫu.
    Attachment,
    /// Atlas glyph màu.
    ColorAtlas,
    /// Buffer instance.
    Instances,
    /// Buffer paint (gradient, bản ghi path).
    Paint,
    /// Uniform buffer của clip bo góc.
    Clip,
    /// Buffer đỉnh hay chỉ số của path.
    Path,
    /// Ghi nội dung vào một buffer vừa tạo tốt (`batch::filled_buffer`): không map được.
    Mapping,
    /// Ngay trước `queue.submit`.
    Submit,
    /// Buffer đọc ảnh về.
    Readback,
    /// Sau khi đã đọc xong byte của ảnh.
    Returned,
}

/// Lỗi tiêm ở một chặng.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FrameFault {
    /// Hết bộ nhớ. Ở `Submit` kéo theo mất device, như wgpu-core (`Device::handle_hal_error`).
    OutOfMemory,
    /// Lỗi validation.
    Validation,
    /// Mất device.
    Lost,
}

/// Lỗi đã đặt, chờ lượt vẽ tới `stage`.
struct Armed {
    stage: Stage,
    fault: FrameFault,
    /// Tình trạng device của bộ vẽ bị tiêm, để biết callback mất device đã chạy.
    health: Arc<GpuHealth>,
}

thread_local! {
    static ARMED: RefCell<Option<Armed>> = const { RefCell::new(None) };
    static OUT_OF_MEMORY: Cell<bool> = const { Cell::new(false) };
}

/// Lần đầu lượt vẽ trên luồng này tới `stage` thì gặp `fault` (một lần). `health`: tình trạng device của bộ vẽ đó.
pub(crate) fn arm(stage: Stage, fault: FrameFault, health: Arc<GpuHealth>) {
    ARMED.with(|a| {
        a.replace(Some(Armed {
            stage,
            fault,
            health,
        }))
    });
    OUT_OF_MEMORY.with(|o| o.set(false));
}

/// Gỡ lỗi tiêm; `true` nếu nó chưa được dùng.
pub(crate) fn disarm() -> bool {
    OUT_OF_MEMORY.with(|o| o.set(false));
    ARMED.with(RefCell::take).is_some()
}

/// Lượt vẽ tới `stage`. `true`: người gọi phải làm hỏng tài nguyên nó sắp tạo (hay lệnh nó sắp gửi). Mất device thì
/// device đã bị huỷ khi hàm trả về, và callback của nó đã chạy ([`lose`]).
pub(crate) fn hit(stage: Stage, device: &wgpu::Device) -> bool {
    let armed = ARMED.with(|a| a.borrow_mut().take_if(|armed| armed.stage == stage));
    let Some(Armed { fault, health, .. }) = armed else {
        return false;
    };
    if fault == FrameFault::OutOfMemory {
        OUT_OF_MEMORY.with(|o| o.set(true));
    }
    let lost =
        fault == FrameFault::Lost || (fault, stage) == (FrameFault::OutOfMemory, Stage::Submit);
    if lost {
        lose(device, &health);
    }
    !lost
}

/// Huỷ `device` rồi chờ callback mất device của nó, tối đa [`LOST_WAIT_LIMIT`]. Panic (test đỏ, nêu lý do) nếu `poll`
/// lỗi, hết hạn, hay callback chưa ghi vào `health`: khi đó ca test không thử được điều nó nói.
pub(super) fn lose(device: &wgpu::Device, health: &GpuHealth) {
    device.destroy();
    let polled = device.poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: Some(LOST_WAIT_LIMIT),
    });
    if let Err(e) = polled {
        panic!("móc tiêm: chờ device bị huỷ (hạn {LOST_WAIT_LIMIT:?}) lỗi: {e}");
    }
    assert!(
        health.is_lost(),
        "móc tiêm: device đã bị huỷ nhưng callback mất device chưa chạy"
    );
}

/// Số mip của texture sắp tạo ở `stage`; 0 nếu lỗi được tiêm. Không làm hỏng `usage`: texture hỏng vì thiếu bộ nhớ vẫn
/// trả lời đúng `usage` đã xin, và bộ kiểm kế hoạch khung đọc nó.
pub(crate) fn texture_mips(stage: Stage, device: &wgpu::Device) -> u32 {
    if hit(stage, device) { 0 } else { 1 }
}

/// `usage` của buffer sắp tạo ở `stage`; rỗng nếu lỗi được tiêm.
pub(crate) fn buffer_usage(
    stage: Stage,
    device: &wgpu::Device,
    usage: wgpu::BufferUsages,
) -> wgpu::BufferUsages {
    if hit(stage, device) {
        wgpu::BufferUsages::empty()
    } else {
        usage
    }
}

/// Số query của query set sắp tạo ở `stage`; 0 nếu lỗi được tiêm.
pub(crate) fn query_count(stage: Stage, device: &wgpu::Device, count: u32) -> u32 {
    if hit(stage, device) { 0 } else { count }
}

/// Chặng `Submit`: lỗi validation là một lệnh chép từ buffer không có `COPY_SRC`.
pub(crate) fn submit(device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder) {
    if hit(Stage::Submit, device) {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("injected fault"),
            size: 4,
            usage: wgpu::BufferUsages::VERTEX,
            mapped_at_creation: false,
        });
        encoder.copy_buffer_to_buffer(&buffer, 0, &buffer, 0, 4);
    }
}

/// Lỗi hết bộ nhớ đã tiêm trong lượt này, thay cho lỗi mà scope `OutOfMemory` sẽ bắt được.
pub(crate) fn take_out_of_memory() -> Option<wgpu::Error> {
    OUT_OF_MEMORY
        .with(|o| o.replace(false))
        .then(|| wgpu::Error::OutOfMemory {
            source: "injected fault".into(),
        })
}
