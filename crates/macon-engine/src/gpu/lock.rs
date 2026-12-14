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

/// Khoá GPU đang giữ. Bản build thường là chính `MutexGuard`; bản test bọc thêm bộ đếm theo luồng để
/// điểm quan sát huỷ texture biết luồng có đang giữ khoá không.
#[cfg(not(test))]
pub(crate) type GpuLock = MutexGuard<'static, ()>;

/// Khoá GPU đang giữ (bản test): thả khoá thì bộ đếm của luồng giảm một.
#[cfg(test)]
pub(crate) struct GpuLock {
    _guard: MutexGuard<'static, ()>,
}

#[cfg(test)]
impl Drop for GpuLock {
    fn drop(&mut self) {
        HELD.with(|held| held.set(held.get() - 1));
    }
}

/// Lấy khoá GPU toàn cục; bỏ qua poison (một luồng panic không được làm hỏng mọi test sau).
pub(crate) fn lock_gpu() -> GpuLock {
    #[cfg(test)]
    before_lock();
    wrap(
        DEVICE_CREATION
            .lock()
            .unwrap_or_else(PoisonError::into_inner),
    )
}

#[cfg(not(test))]
fn wrap(guard: MutexGuard<'static, ()>) -> GpuLock {
    guard
}

#[cfg(test)]
fn wrap(guard: MutexGuard<'static, ()>) -> GpuLock {
    HELD.with(|held| held.set(held.get() + 1));
    GpuLock { _guard: guard }
}

/// Điểm quan sát huỷ texture: nhận "luồng có đang giữ khoá GPU không".
#[cfg(test)]
type DestroyHook = Box<dyn Fn(bool)>;

#[cfg(test)]
thread_local! {
    /// Điểm quan sát cho test: chạy mỗi lần luồng này sắp lấy khoá GPU (`lock_gpu`), trước khi chờ.
    static ON_LOCK: std::cell::RefCell<Option<Box<dyn Fn()>>> =
        const { std::cell::RefCell::new(None) };
    /// Điểm quan sát cho test: chạy ngay trước khi pool viewport huỷ một texture; tham số là luồng này
    /// có đang giữ khoá GPU không.
    static ON_DESTROY: std::cell::RefCell<Option<DestroyHook>> =
        const { std::cell::RefCell::new(None) };
    /// Số khoá GPU luồng này đang giữ (`lock_gpu` chưa thả).
    static HELD: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Gọi ngay trước thao tác huỷ texture viewport (đặt tại chính thao tác, không ở người gọi), để test
/// kiểm thao tác chỉ bắt đầu khi đã giữ khoá GPU.
#[cfg(test)]
pub(crate) fn before_destroy() {
    let held = HELD.with(|held| held.get()) > 0;
    ON_DESTROY.with(|hook| {
        if let Some(hook) = hook.borrow().as_ref() {
            hook(held);
        }
    });
}

/// Đặt (`Some`) hoặc bỏ (`None`) điểm quan sát huỷ texture của luồng hiện tại (xem [`before_destroy`]).
#[cfg(test)]
pub(crate) fn set_destroy_hook(hook: Option<DestroyHook>) {
    ON_DESTROY.with(|slot| *slot.borrow_mut() = hook);
}

#[cfg(test)]
fn before_lock() {
    ON_LOCK.with(|hook| {
        if let Some(hook) = hook.borrow().as_ref() {
            hook();
        }
    });
}

/// Đặt (`Some`) hoặc bỏ (`None`) điểm quan sát `lock_gpu` của luồng hiện tại: test dùng nó để biết chắc
/// một thao tác có lấy khoá GPU, không dựa vào thời gian chờ.
#[cfg(test)]
pub(crate) fn set_lock_hook(hook: Option<Box<dyn Fn()>>) {
    ON_LOCK.with(|slot| *slot.borrow_mut() = hook);
}

/// Hạn (giây) cho một test đơn vị dùng GPU, tính từ lúc giữ được khoá.
#[cfg(test)]
const TEST_DEADLINE_SECS: u64 = 120;

/// Hạn (giây) chờ khoá GPU của một test. Rộng hơn [`TEST_DEADLINE_SECS`] vì test xếp hàng sau nhau
/// (mỗi test giữ khoá tối đa `TEST_DEADLINE_SECS`); chỉ chạm hạn này khi một luồng giữ khoá bị kẹt mà
/// không có watchdog của nó (vd. `OffscreenRenderer` dùng `lock_gpu` trực tiếp).
#[cfg(test)]
const LOCK_WAIT_SECS: u64 = 300;

/// Pha nào của test bị treo quá hạn.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hang {
    /// Chờ khoá GPU quá [`LOCK_WAIT_SECS`].
    Lock,
    /// Đã giữ khoá nhưng test chạy quá [`TEST_DEADLINE_SECS`].
    Test,
}

/// Vòng canh của watchdog: chờ tín hiệu "đã giữ được khoá" trong `wait`, rồi chờ người gửi bị huỷ
/// (test xong) trong `run`. `Some` nếu hết hạn ở pha nào; `None` là đường bình thường.
#[cfg(test)]
fn watch(
    done: &std::sync::mpsc::Receiver<()>,
    wait: std::time::Duration,
    run: std::time::Duration,
) -> Option<Hang> {
    use std::sync::mpsc::RecvTimeoutError::{Disconnected, Timeout};
    match done.recv_timeout(wait) {
        Err(Timeout) => return Some(Hang::Lock),
        // Người gửi huỷ trước khi báo giữ được khoá (acquire panic): không còn gì để canh.
        Err(Disconnected) => return None,
        Ok(()) => {}
    }
    // `Disconnected` (người gửi bị huỷ khi test xong) là đường bình thường; chỉ hết hạn mới báo.
    matches!(done.recv_timeout(run), Err(Timeout)).then_some(Hang::Test)
}

/// Watchdog cộng thứ giữ được (`acquire`) cho test: bật watchdog TRƯỚC khi chờ `acquire` để hạn bao
/// cả thời gian chờ khoá; `on_hang` chạy trên luồng watchdog nếu một pha hết hạn.
#[cfg(test)]
fn guarded<L>(
    acquire: impl FnOnce() -> L,
    wait: std::time::Duration,
    run: std::time::Duration,
    on_hang: impl FnOnce(Hang) + Send + 'static,
) -> Guarded<L> {
    let (done, finished) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        if let Some(hang) = watch(&finished, wait, run) {
            on_hang(hang);
        }
    });
    let held = acquire();
    // Lỗi gửi chỉ xảy ra khi watchdog đã thoát (đã báo hết hạn): bỏ qua.
    let _ = done.send(());
    Guarded {
        _watchdog: done,
        _held: held,
    }
}

/// Giá trị giữ được cộng người gửi của watchdog; xem [`guarded`].
#[cfg(test)]
pub(crate) struct Guarded<L> {
    _watchdog: std::sync::mpsc::Sender<()>,
    _held: L,
}

/// Khoá GPU cộng watchdog cho test đơn vị tạo device trực tiếp: giữ khoá suốt test (khai báo biến này
/// TRƯỚC device để device huỷ trước khi nhả khoá) và `abort()` kèm thông báo `HANG:` nếu chờ khoá quá
/// [`LOCK_WAIT_SECS`] hoặc test chạy quá [`TEST_DEADLINE_SECS`], để CI báo lỗi sớm thay vì chờ timeout
/// của job (như `tests/common`).
#[cfg(test)]
pub(crate) type TestGpu = Guarded<GpuLock>;

/// Giữ khoá GPU và bật watchdog cho test hiện tại (xem [`TestGpu`]). Watchdog bắt đầu trước khi chờ
/// khoá.
#[cfg(test)]
pub(crate) fn test_gpu() -> TestGpu {
    let name = std::thread::current().name().unwrap_or("?").to_owned();
    guarded(
        lock_gpu,
        std::time::Duration::from_secs(LOCK_WAIT_SECS),
        std::time::Duration::from_secs(TEST_DEADLINE_SECS),
        move |hang| {
            match hang {
                Hang::Lock => {
                    eprintln!("HANG: test GPU `{name}` chờ khoá quá {LOCK_WAIT_SECS} s, abort")
                }
                Hang::Test => {
                    eprintln!("HANG: test GPU `{name}` quá {TEST_DEADLINE_SECS} s, abort")
                }
            }
            std::process::abort();
        },
    )
}

/// Watchdog KHÔNG giữ khoá cho test đơn vị gọi `OffscreenRenderer::render` (tự lấy khoá GPU mỗi lần, và
/// đường đọc ảnh chờ GPU không hạn): `abort()` kèm thông báo `HANG:` nếu test chạy quá
/// [`LOCK_WAIT_SECS`] (gồm cả thời gian xếp hàng chờ khoá sau test khác), để test treo trong driver
/// báo lỗi rõ thay vì chờ timeout của job. Không đổi hành vi sản phẩm. Giữ giá trị trả về tới cuối test.
#[cfg(test)]
pub(crate) fn test_watchdog() -> Guarded<()> {
    let name = std::thread::current().name().unwrap_or("?").to_owned();
    guarded(
        || (),
        std::time::Duration::from_secs(LOCK_WAIT_SECS),
        std::time::Duration::from_secs(LOCK_WAIT_SECS),
        move |_| {
            eprintln!(
                "HANG: test GPU `{name}` quá {LOCK_WAIT_SECS} s (render hoặc đọc ảnh treo), abort"
            );
            std::process::abort();
        },
    )
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use super::*;

    const SHORT: Duration = Duration::from_millis(60);
    const LONG: Duration = Duration::from_secs(30);

    /// Không cần GPU: `acquire` giả kẹt cho đến khi chính callback của watchdog báo hết hạn chờ khoá,
    /// nên kết quả không phụ thuộc lịch luồng hay độ dài giấc ngủ: `acquire` chỉ trả về sau khi
    /// watchdog đã chạy và báo `Hang::Lock`. Nếu watchdog không được bật trước `acquire` thì
    /// `acquire` quá hạn 10 s và test thất bại.
    #[test]
    fn watchdog_is_armed_before_waiting_for_the_lock() {
        let (tx, rx) = mpsc::channel();
        let mut seen = None;
        let _guard = guarded(
            || seen = rx.recv_timeout(Duration::from_secs(10)).ok(),
            SHORT,
            LONG,
            move |hang| tx.send(hang).unwrap(),
        );
        assert_eq!(seen, Some(Hang::Lock));
    }

    #[test]
    fn watchdog_flags_a_test_that_overruns_after_taking_the_lock() {
        let (tx, rx) = mpsc::channel();
        let _guard = guarded(|| (), LONG, SHORT, move |hang| tx.send(hang).unwrap());
        assert_eq!(rx.recv_timeout(Duration::from_secs(10)), Ok(Hang::Test));
    }

    #[test]
    fn watchdog_stays_quiet_when_the_lock_is_quick_and_the_test_finishes() {
        let (tx, rx) = mpsc::channel();
        let guard = guarded(|| (), LONG, LONG, move |hang| tx.send(hang).unwrap());
        drop(guard); // test xong: người gửi bị huỷ, watchdog thoát không báo gì
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(10)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        );
    }

    #[test]
    fn watch_returns_none_when_the_sender_vanishes_before_the_lock_is_held() {
        let (tx, rx) = mpsc::channel::<()>();
        drop(tx);
        assert_eq!(watch(&rx, LONG, LONG), None);
    }
}
