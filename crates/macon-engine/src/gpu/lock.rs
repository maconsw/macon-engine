//! Khóa toàn cục tuần tự hoá vòng đời GPU (tạo/dùng/huỷ device) trong một tiến trình.

use std::sync::{Mutex, MutexGuard, PoisonError};

/// Tuần tự hoá MỌI thao tác GPU của `OffscreenRenderer`: tạo, `render` và huỷ. Ban đầu chỉ khoá lúc
/// tạo; trên lavapipe (CI Linux) chạy song song vẫn SIGSEGV 4/10 lần nên khoá được mở rộng. Tuần tự
/// hoá việc tạo instance/adapter/device. Tạo nhiều device đồng thời từ nhiều luồng (17
/// luồng trên máy đo: RTX 5060 + WARP, Windows) làm một luồng quay 100% CPU hoặc treo, hiếm khi
/// crash (xem `docs/research/gpu-concurrency.md`); nguyên nhân gốc chưa xác định (wgpu hay
/// driver). Đây là cách tránh, không phải sửa nguyên nhân. Test đơn vị tạo device trực tiếp cũng phải
/// giữ khoá này suốt vòng đời device (kể cả lúc huỷ).
static DEVICE_CREATION: Mutex<()> = Mutex::new(());

/// Lấy khoá GPU toàn cục; bỏ qua poison (một luồng panic không được làm hỏng mọi test sau).
pub(crate) fn lock_gpu() -> MutexGuard<'static, ()> {
    DEVICE_CREATION
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// Hạn (giây) cho một test đơn vị dùng GPU, tính từ lúc giữ được khoá.
#[cfg(test)]
const TEST_DEADLINE_SECS: u64 = 120;

/// Khoá GPU cộng watchdog cho test đơn vị tạo device trực tiếp: giữ khoá suốt test (khai báo biến này
/// TRƯỚC device để device huỷ trước khi nhả khoá) và `abort()` kèm thông báo `HANG:` nếu test chạy quá
/// [`TEST_DEADLINE_SECS`], để CI báo lỗi sớm thay vì chờ timeout của job (như `tests/common`).
#[cfg(test)]
pub(crate) struct TestGpu {
    _watchdog: std::sync::mpsc::Sender<()>,
    _lock: MutexGuard<'static, ()>,
}

/// Giữ khoá GPU và bật watchdog cho test hiện tại (xem [`TestGpu`]).
#[cfg(test)]
pub(crate) fn test_gpu() -> TestGpu {
    let lock = lock_gpu();
    let name = std::thread::current().name().unwrap_or("?").to_owned();
    let (done, finished) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        let limit = std::time::Duration::from_secs(TEST_DEADLINE_SECS);
        // `Disconnected` (người gửi bị huỷ khi test xong) là đường bình thường; chỉ hết hạn mới abort.
        if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = finished.recv_timeout(limit) {
            eprintln!("HANG: test GPU `{name}` quá {TEST_DEADLINE_SECS} s, abort");
            std::process::abort();
        }
    });
    TestGpu {
        _watchdog: done,
        _lock: lock,
    }
}
