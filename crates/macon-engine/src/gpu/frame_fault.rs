//! Lỗi GPU tiêm vào một lượt vẽ (chỉ test, issue #202): làm hỏng đúng một chặng của khung mà không cần GPU hết bộ nhớ
//! thật, tất định trên mọi adapter.
//!
//! Tài nguyên hỏng là hỏng THẬT: chặng bị tiêm tạo nó với mô tả sai (buffer không `usage`, texture 0 mip, query set 0 query), wgpu báo lỗi validation và
//! trả tài nguyên không hợp lệ, như khi cấp phát thất bại, nên mọi bước sau đó chạy đúng đường của lỗi thật. Phần duy
//! nhất giả là phân loại hết bộ nhớ: [`take_out_of_memory`] cho scope `OutOfMemory` của lượt một lỗi dựng sẵn. Mất
//! device cũng thật (`device.destroy()` rồi chờ callback).

use std::cell::Cell;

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
    /// Attachment nhiều mẫu.
    Attachment,
    /// Atlas glyph màu.
    ColorAtlas,
    /// Buffer instance.
    Instances,
    /// Buffer paint (gradient, bản ghi path).
    Paint,
    /// Buffer đỉnh hay chỉ số của path.
    Path,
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

thread_local! {
    static ARMED: Cell<Option<(Stage, FrameFault)>> = const { Cell::new(None) };
    static OUT_OF_MEMORY: Cell<bool> = const { Cell::new(false) };
}

/// Lần đầu lượt vẽ trên luồng này tới `stage` thì gặp `fault` (một lần).
pub(crate) fn arm(stage: Stage, fault: FrameFault) {
    ARMED.with(|a| a.set(Some((stage, fault))));
    OUT_OF_MEMORY.with(|o| o.set(false));
}

/// Gỡ lỗi tiêm; `true` nếu nó chưa được dùng.
pub(crate) fn disarm() -> bool {
    OUT_OF_MEMORY.with(|o| o.set(false));
    ARMED.with(Cell::take).is_some()
}

/// Lượt vẽ tới `stage`. `true`: người gọi phải làm hỏng tài nguyên nó sắp tạo (hay lệnh nó sắp gửi). Mất device thì
/// device đã bị huỷ khi hàm trả về, và callback của nó đã chạy.
pub(crate) fn hit(stage: Stage, device: &wgpu::Device) -> bool {
    let Some(fault) = ARMED.with(|a| match a.get() {
        Some((at, fault)) if at == stage => {
            a.set(None);
            Some(fault)
        }
        _ => None,
    }) else {
        return false;
    };
    if fault == FrameFault::OutOfMemory {
        OUT_OF_MEMORY.with(|o| o.set(true));
    }
    let lost =
        fault == FrameFault::Lost || (fault, stage) == (FrameFault::OutOfMemory, Stage::Submit);
    if lost {
        device.destroy();
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
    }
    !lost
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
