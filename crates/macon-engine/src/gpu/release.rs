//! Thả device của một GPU đã mất mà không làm sập hay treo tiến trình (issue #311, ADR 0014 mục 9.13.3).
//!
//! wgpu-core 31 chờ hàng đợi rảnh KHÔNG hạn khi `Queue` bị huỷ, và gọi thẳng `std::process::abort()` nếu lần chờ đó trả một lỗi
//! khác "mất device" (`src/device/queue.rs`, `Queue::drop`): `catch_unwind` không đỡ được. Vì vậy hỏi driver trước, có hạn; câu
//! trả lời cho thấy thả sẽ sập hoặc treo thì để rò device thay vì thả.
//!
//! Câu trả lời tốt vẫn chưa bảo đảm lần chờ trong `Queue::drop` cũng tốt. Vì vậy GPU đã mất thì một bản sao `Queue` bị để rò: hàm
//! huỷ đó không bao giờ chạy, còn bề mặt và tài nguyên vẫn được thả (ADR 0014 mục 9.14, kèm cái giá và trần).

use std::any::Any;
use std::mem::{ManuallyDrop, forget};
use std::panic::{AssertUnwindSafe, catch_unwind};
#[cfg(not(test))]
use std::sync::atomic::AtomicU32;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

use super::context::Gpu;
use super::lock::{GpuLock, lock_gpu};
use super::unpremultiply::PostMultipliedOutput;

/// Kết quả thả một device. `Err`: không được tạo device nào nữa; kèm lý do. `Ok` không có nghĩa là device đã bị huỷ: device đã mất
/// thì còn bị `Queue` của nó giữ ([`release_gpu`]).
pub(crate) type Released = Result<(), String>;

/// Hạn chờ GPU xong việc trước khi thả (số tạm, chưa đo trên driver thật).
const PROBE_LIMIT: Duration = Duration::from_secs(5);

/// Chữ của `DeviceError::OutOfMemory` (wgpu-core 31): `Device::poll` panic với nó, không trả nó. Chữ đổi thì chỉ mất phần đỡ này.
const OUT_OF_MEMORY: &str = "Not enough memory";

/// Chữ của `DeviceError::Lost` (wgpu-hal 31) trong lý do mất device: chính driver nói device đã mất.
const REMOVED: &str = "Device is lost";

/// Tiến trình đã để rò chừng này device thì thôi tạo lại GPU: mỗi device rò giữ bộ nhớ tới khi tiến trình thoát, còn chặn lặp của
/// `runtime/gpu_recovery.rs` chỉ giới hạn số lần trong 5 phút.
const MAX_KEPT: u32 = 8;

/// Số device đã để rò trong tiến trình.
#[cfg(not(test))]
static KEPT: AtomicU32 = AtomicU32::new(0);

#[cfg(test)]
thread_local! {
    /// Móc test: câu hỏi kế tiếp của [`safe_to_drop`] trên luồng này trả `Err`, như GPU không xong việc.
    pub(crate) static REFUSE_DROP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Móc test: số device đã rò mà trần so với, thay `KEPT`. Mặc định 0: test và phép đo trong cùng tiến trình không chạm trần.
    pub(crate) static PRETEND_KEPT: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Trong test, `Queue` bị rò nằm ở đây (kèm luồng đã thả) thay vì `forget`: thả nó mà device chết theo thì đúng là chỉ mình nó giữ.
#[cfg(all(test, not(target_arch = "wasm32")))]
static KEPT_QUEUES: std::sync::Mutex<Vec<(std::thread::ThreadId, wgpu::Queue)>> =
    std::sync::Mutex::new(Vec::new());

/// Số `Queue` đang bị rò trong tiến trình.
#[cfg(all(test, any(windows, target_os = "linux")))]
pub(crate) fn kept_queues() -> usize {
    KEPT_QUEUES.lock().expect("kept queues").len()
}

/// Thả các `Queue` bị rò (`mine`: chỉ của luồng này), dưới khoá GPU. Trả số `Queue`.
#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) fn drop_kept_queues(mine: bool) -> usize {
    let _gpu = (!super::lock::holds_gpu_lock()).then(lock_gpu);
    let me = std::thread::current().id();
    let mut kept = KEPT_QUEUES.lock().expect("kept queues");
    let (gone, stay) = kept.drain(..).partition(|(by, _)| !mine || *by == me);
    *kept = stay;
    let gone: Vec<_> = gone;
    gone.len()
}

/// Móc test: giữ khoá này thì [`Retired::release`] đứng lại sau khi đã lấy khoá GPU, như driver treo.
#[cfg(test)]
pub(crate) static STUCK_DRIVER: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Thả `device` có an toàn không. Người gọi giữ khoá GPU.
///
/// Không hỏi được ở web (không có lần chờ nào), và ở bản dựng `panic = "abort"`: `Device::poll` báo mất device bằng panic, nên
/// chính câu hỏi sẽ làm sập ca mà thả thẳng thì qua được.
pub(crate) fn safe_to_drop(device: &wgpu::Device) -> Released {
    #[cfg(test)]
    if REFUSE_DROP.with(std::cell::Cell::take) {
        return Err("refused by a test".into());
    }
    if cfg!(any(target_arch = "wasm32", panic = "abort")) {
        return Ok(());
    }
    let how = wgpu::PollType::Wait {
        submission_index: None,
        timeout: Some(PROBE_LIMIT),
    };
    verdict(catch_unwind(AssertUnwindSafe(|| {
        device.poll(how).map(|_| ())
    })))
}

/// Đọc câu trả lời của `Device::poll`. Driver nói "mất device" (panic) thì thả được: `Queue::drop` coi lỗi đó là bình thường.
fn verdict(polled: Result<Result<(), wgpu::PollError>, Box<dyn Any + Send>>) -> Released {
    match polled {
        Ok(Ok(())) => Ok(()),
        Ok(Err(error)) => Err(format!("the GPU did not finish its work: {error}")),
        Err(panic) => {
            let text = panic_text(&*panic);
            if text.contains(OUT_OF_MEMORY) {
                Err(format!("the driver failed while waiting: {text}"))
            } else {
                Ok(())
            }
        }
    }
}

/// Thông điệp của một panic.
pub(crate) fn panic_text(panic: &(dyn Any + Send)) -> String {
    let text = panic.downcast_ref::<String>().map(String::as_str);
    text.or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap_or("panic")
        .to_owned()
}

/// Thả `attached` (bề mặt và những gì gắn với nó) rồi `gpu`. Người gọi giữ khoá GPU. Có thể chờ lâu trong driver, và có thể panic.
///
/// Device đã mất thì `Queue` của nó bị để rò, cùng device; mọi thứ khác vẫn được thả. Device còn tốt thì không rò gì.
pub(crate) fn release_gpu<T>(attached: T, gpu: Gpu) -> Released {
    let safe = safe_to_drop(&gpu.core.device);
    if safe.is_err() {
        forget((attached, gpu));
        return safe;
    }
    let backend = gpu.core.device.adapter_info().backend;
    let health = gpu.textures.health();
    // `Queue` đi sau cùng: device có thể mất ngay trong lúc thả bề mặt. Panic trước đó thì nó cũng bị rò, không chạy hàm huỷ.
    let queue = ManuallyDrop::new(gpu.core.queue.clone());
    drop(attached);
    drop(gpu);
    let queue = ManuallyDrop::into_inner(queue);
    if must_keep(backend, health.lost_message().as_deref()) {
        return keep(queue);
    }
    drop(queue);
    Ok(())
}

/// Có phải để rò `Queue` của device này không; `lost`: lý do mất device, `None` nếu nó còn tốt.
///
/// Ngoại lệ là D3D12 khi chính driver báo mất: `D3D12CreateDevice` thất bại chừng nào device đã bị gỡ còn ai giữ, nên rò là hết đường
/// phục hồi. Ca đó `Queue::drop` không `abort()`: `Signal` trên device đã gỡ trả lỗi mất device. Web không có `abort()` này.
fn must_keep(backend: wgpu::Backend, lost: Option<&str>) -> bool {
    cfg!(not(target_arch = "wasm32"))
        && lost.is_some_and(|why| backend != wgpu::Backend::Dx12 || !why.contains(REMOVED))
}

/// Để rò `queue`. `Err` khi tiến trình đã rò tới trần.
fn keep(queue: wgpu::Queue) -> Released {
    #[cfg(not(test))]
    let earlier = KEPT.fetch_add(1, Ordering::Relaxed);
    #[cfg(test)]
    let earlier = PRETEND_KEPT.get();
    #[cfg(all(test, not(target_arch = "wasm32")))]
    KEPT_QUEUES
        .lock()
        .expect("kept queues")
        .push((std::thread::current().id(), queue));
    #[cfg(not(all(test, not(target_arch = "wasm32"))))]
    forget(queue);
    if earlier + 1 < MAX_KEPT {
        Ok(())
    } else {
        Err(format!("the GPU was lost {MAX_KEPT} times"))
    }
}

/// Bộ vẽ cửa sổ trên `adapter` thả được ở luồng khác không, xem [`Retired::may_leave_thread`].
pub(super) fn may_leave_thread(adapter: &wgpu::Adapter) -> bool {
    cfg!(not(any(target_os = "android", target_arch = "wasm32")))
        && matches!(
            adapter.get_info().backend,
            wgpu::Backend::Vulkan | wgpu::Backend::Dx12
        )
}

/// Tình trạng lần thả bộ vẽ cửa sổ, kể cả khi nó còn chờ khoá GPU (mỗi tiến trình chỉ có một cửa sổ).
static RELEASE: AtomicU8 = AtomicU8::new(IDLE);
const IDLE: u8 = 0;
const RUNNING: u8 = 1;
/// Chưa xong, và vòng lặp cửa sổ đã thôi chờ nó.
const ABANDONED: u8 = 2;

/// Còn sống là lần thả chưa xong. Có từ lúc bỏ bộ vẽ, trước khi có luồng thả: hết hạn chờ lúc nào thì [`abandon_release`] cũng
/// thấy nó.
pub(super) struct Running;

impl Running {
    pub(super) fn start() -> Self {
        RELEASE.store(RUNNING, Ordering::Release);
        Self
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        RELEASE.store(IDLE, Ordering::Release);
    }
}

/// Vòng lặp cửa sổ kết thúc: lần thả nào chưa xong thì không ai chờ nữa. Từ đây tới lúc nó xong, [`lock_gpu_unless_stuck`]
/// không cho khoá. Trả có lần thả nào như vậy không.
pub(crate) fn abandon_release() -> bool {
    RELEASE
        .compare_exchange(RUNNING, ABANDONED, Ordering::AcqRel, Ordering::Acquire)
        .is_ok()
}

/// Như [`lock_gpu`]; `None` nếu một lần thả đã bị bỏ mặc chưa xong: nó giữ hoặc sắp giữ khoá, chờ nó có thể là chờ mãi.
pub(crate) fn lock_gpu_unless_stuck() -> Option<GpuLock> {
    (RELEASE.load(Ordering::Acquire) != ABANDONED).then(lock_gpu)
}

/// Phần giữ device của một bộ vẽ cửa sổ đã bỏ, chờ được thả.
pub(crate) struct Retired {
    pub(super) surface: Option<wgpu::Surface<'static>>,
    pub(super) post: Option<PostMultipliedOutput>,
    pub(super) adapter: wgpu::Adapter,
    pub(super) gpu: Gpu,
    /// Cuối cùng: bị huỷ sau device.
    pub(super) running: Running,
}

impl Retired {
    /// Thả được ở luồng khác không. Chỉ Vulkan và D3D12 trên desktop: WGL đòi `ReleaseDC` cùng luồng, Metal gỡ layer ở luồng
    /// chính, còn Android phải thả xong bề mặt trước khi trả cửa sổ gốc.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn may_leave_thread(&self) -> bool {
        may_leave_thread(&self.adapter)
    }

    /// Thả, giữ khoá GPU suốt lúc huỷ device. Có thể chờ lâu trong driver, và có thể panic.
    pub(crate) fn release(self) -> Released {
        let _gpu_lock = lock_gpu();
        #[cfg(test)]
        drop(STUCK_DRIVER.lock());
        // `_running` đứng đầu để bị huỷ cuối, trước khi nhả khoá.
        let Self {
            running: _running,
            surface,
            post,
            adapter,
            gpu,
        } = self;
        // Bề mặt trước, device sau.
        release_gpu((surface, post, adapter), gpu)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn poll_panics(cause: &str) -> Released {
        let text = format!("Error in Device::poll: Validation Error\n\nCaused by:\n  {cause}\n");
        verdict(Err(Box::new(text)))
    }

    /// `Queue::drop` của wgpu chỉ tha lỗi mất device; lỗi khác là `abort()`, còn GPU không xong việc là chờ mãi.
    #[test]
    fn only_a_gpu_that_answers_or_is_gone_is_dropped() {
        assert_eq!(verdict(Ok(Ok(()))), Ok(()));
        assert_eq!(poll_panics("Parent device is lost"), Ok(()));
        let stuck = verdict(Ok(Err(wgpu::PollError::Timeout)));
        assert!(stuck.is_err(), "thả sẽ chờ không hạn");
        assert!(
            poll_panics("Not enough memory left.").is_err(),
            "thả sẽ abort"
        );
    }

    /// Rò đúng khi device đã mất, trừ D3D12 mà driver báo gỡ: ở đó device cũ còn bị giữ là không tạo được device mới.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn only_a_lost_device_is_kept_and_not_a_removed_d3d12_one() {
        use wgpu::Backend::{Dx12, Gl, Metal, Vulkan};
        for backend in [Vulkan, Dx12, Metal, Gl] {
            assert!(!must_keep(backend, None), "{backend:?}: còn tốt");
            assert!(must_keep(backend, Some("Destroyed: ")), "{backend:?}");
            let oom = Some("Unknown: Out of memory");
            assert!(must_keep(backend, oom), "{backend:?}: thả sẽ abort");
            let removed = must_keep(backend, Some("Unknown: Device is lost"));
            assert_eq!(removed, backend != Dx12, "{backend:?}");
        }
    }

    #[test]
    fn panic_messages_of_both_kinds_are_kept() {
        assert_eq!(panic_text(&"plain"), "plain");
        assert_eq!(panic_text(&String::from("built")), "built");
        assert_eq!(panic_text(&7_u8), "panic");
    }
}
