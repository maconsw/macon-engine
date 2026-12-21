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
    #[cfg(test)]
    report(Phase::Waiting);
    let guard = DEVICE_CREATION
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    #[cfg(test)]
    report(Phase::Running);
    wrap(guard)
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
// Chỉ test dùng luồng gọi; wasm32 không có luồng nên không ai gọi (ADR 0018).
#[cfg(test)]
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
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
// Chỉ test dùng luồng gọi; wasm32 không có luồng nên không ai gọi (ADR 0018).
#[cfg(test)]
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub(crate) fn set_lock_hook(hook: Option<Box<dyn Fn()>>) {
    ON_LOCK.with(|slot| *slot.borrow_mut() = hook);
}

/// Hạn (giây) cho một test đơn vị dùng GPU, tính từ lúc giữ được khoá.
#[cfg(test)]
const TEST_DEADLINE_SECS: u64 = 120;

/// Hạn (giây) của MỘT lần chờ khoá GPU trong test. Rộng hơn [`TEST_DEADLINE_SECS`] vì test xếp hàng sau
/// nhau (mỗi test giữ khoá tối đa `TEST_DEADLINE_SECS`); chỉ chạm hạn này khi một luồng giữ khoá bị kẹt mà
/// không có watchdog của nó (vd. `OffscreenRenderer` dùng `lock_gpu` trực tiếp).
#[cfg(test)]
const LOCK_WAIT_SECS: u64 = 300;

/// Hạn (giây) chạy của test dùng [`test_watchdog`], KHÔNG tính thời gian chờ khoá GPU (mỗi lần chờ có hạn
/// riêng [`LOCK_WAIT_SECS`]): test xếp hàng lâu sau test GPU khác không bị abort oan.
#[cfg(test)]
const RENDER_DEADLINE_SECS: u64 = 300;

/// Pha nào của test bị treo quá hạn.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hang {
    /// Một lần chờ khoá GPU quá hạn chờ.
    Lock,
    /// Thời gian chạy (không tính lúc chờ khoá) quá hạn chạy.
    Test,
}

/// Pha của luồng test mà watchdog canh; luồng báo mỗi lần đổi pha.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Đang chờ khoá GPU: đo bằng hạn chờ (mỗi lần chờ một hạn), không tính vào hạn chạy.
    Waiting,
    /// Đang chạy (đã giữ khoá, hoặc không chờ khoá nào): cộng vào hạn chạy.
    Running,
}

/// Một lần chuyển pha: pha mới và thời điểm chuyển, đo ở PHÍA GỬI (luồng test), không ở lúc watchdog đọc.
#[cfg(test)]
type Event = (Phase, std::time::Instant);

#[cfg(test)]
thread_local! {
    /// Watchdog của test đang chạy trên luồng này ([`test_watchdog`]): `lock_gpu` báo khi bắt đầu và khi
    /// thôi chờ khoá, để thời gian chờ không tính vào hạn chạy.
    static WATCHDOG: std::cell::RefCell<Option<std::sync::mpsc::Sender<Event>>> =
        const { std::cell::RefCell::new(None) };
}

/// Báo pha mới (kèm thời điểm lúc này) cho watchdog của luồng này (nếu có). Lỗi gửi chỉ xảy ra khi
/// watchdog đã thoát: bỏ qua.
#[cfg(test)]
fn report(phase: Phase) {
    WATCHDOG.with(|slot| {
        if let Some(events) = slot.borrow().as_ref() {
            let _ = events.send((phase, std::time::Instant::now()));
        }
    });
}

/// Vòng canh của watchdog, bắt đầu ở `start` (pha và thời điểm vào pha). Thời gian mỗi pha tính theo thời
/// điểm chuyển pha ghi trong thông điệp, nên watchdog chậm (thông điệp dồn trong kênh) vẫn tính đúng. Mỗi
/// lần chờ khoá có hạn `wait`; tổng thời gian ở pha `Running` có hạn `run` (đồng hồ dừng trong lúc chờ
/// khoá). Một pha vượt hạn thì báo, kể cả khi thông điệp kết thúc pha đó được đọc sau hạn. Kết thúc khi mọi
/// người gửi bị huỷ (test xong): `None`. `Some` nếu một hạn hết trước đó.
#[cfg(test)]
fn watch(
    events: &std::sync::mpsc::Receiver<Event>,
    start: Event,
    wait: std::time::Duration,
    run: std::time::Duration,
) -> Option<Hang> {
    use std::sync::mpsc::RecvTimeoutError::{Disconnected, Timeout};
    let (mut phase, mut since) = start;
    let mut ran = std::time::Duration::ZERO;
    loop {
        let (limit, hang) = match phase {
            Phase::Waiting => (wait, Hang::Lock),
            Phase::Running => (run.saturating_sub(ran), Hang::Test),
        };
        let deadline = since + limit;
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        match events.recv_timeout(left) {
            Err(Timeout) => return Some(hang),
            // Người gửi bị huỷ (test xong, hoặc `acquire` panic): không còn gì để canh.
            Err(Disconnected) => return None,
            Ok((next, at)) => {
                if at > deadline {
                    return Some(hang);
                }
                if phase == Phase::Running {
                    ran += at.saturating_duration_since(since);
                }
                (phase, since) = (next, at);
            }
        }
    }
}

/// Chạy [`watch`] trên một luồng riêng, bắt đầu ở pha `start` từ lúc gọi (đo trên luồng gọi, nên luồng
/// watchdog khởi động chậm không làm mất thời gian); `on_hang` chạy trên luồng watchdog nếu một hạn hết.
/// Trả người gửi pha.
#[cfg(test)]
fn spawn_watch(
    start: Phase,
    wait: std::time::Duration,
    run: std::time::Duration,
    on_hang: impl FnOnce(Hang) + Send + 'static,
) -> std::sync::mpsc::Sender<Event> {
    let start = (start, std::time::Instant::now());
    let (events, seen) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        if let Some(hang) = watch(&seen, start, wait, run) {
            on_hang(hang);
        }
    });
    events
}

/// Watchdog cộng thứ giữ được (`acquire`) cho test: bật watchdog ở pha chờ TRƯỚC khi gọi `acquire` (nên
/// lần chờ đó có hạn `wait`), rồi chuyển sang pha chạy (hạn `run`) khi đã giữ được.
#[cfg(test)]
fn guarded<L>(
    acquire: impl FnOnce() -> L,
    wait: std::time::Duration,
    run: std::time::Duration,
    on_hang: impl FnOnce(Hang) + Send + 'static,
) -> Guarded<L> {
    let events = spawn_watch(Phase::Waiting, wait, run, on_hang);
    let held = acquire();
    // Lỗi gửi chỉ xảy ra khi watchdog đã thoát (đã báo hết hạn): bỏ qua.
    let _ = events.send((Phase::Running, std::time::Instant::now()));
    Guarded {
        _watchdog: events,
        _held: held,
    }
}

/// Giá trị giữ được cộng người gửi của watchdog; xem [`guarded`].
#[cfg(test)]
pub(crate) struct Guarded<L> {
    _watchdog: std::sync::mpsc::Sender<Event>,
    _held: L,
}

/// Khoá GPU cộng watchdog cho test đơn vị tạo device trực tiếp: giữ khoá suốt test (khai báo biến này
/// TRƯỚC device để device huỷ trước khi nhả khoá) và `abort()` kèm thông báo `HANG:` nếu chờ khoá quá
/// [`LOCK_WAIT_SECS`] hoặc test chạy quá [`TEST_DEADLINE_SECS`] kể từ khi giữ khoá, để CI báo lỗi sớm thay
/// vì chờ timeout của job (như `tests/common`).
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
            abort_reaping_children();
        },
    )
}

/// Watchdog của luồng test (xem [`test_watchdog`]): khi bị huỷ thì gỡ khỏi luồng (trả watchdog trước đó,
/// nếu có) rồi huỷ người gửi, nên luồng watchdog thoát không báo gì.
#[cfg(test)]
pub(crate) struct Watchdog {
    previous: Option<std::sync::mpsc::Sender<Event>>,
    _events: std::sync::mpsc::Sender<Event>,
}

#[cfg(test)]
impl Drop for Watchdog {
    fn drop(&mut self) {
        let previous = self.previous.take();
        WATCHDOG.with(|slot| *slot.borrow_mut() = previous);
    }
}

/// Bật watchdog ở pha chạy và gắn nó vào luồng này, để mọi `lock_gpu` trên luồng báo lúc chờ khoá; xem
/// [`watch`] về hạn.
#[cfg(test)]
fn watched(
    wait: std::time::Duration,
    run: std::time::Duration,
    on_hang: impl FnOnce(Hang) + Send + 'static,
) -> Watchdog {
    let events = spawn_watch(Phase::Running, wait, run, on_hang);
    let previous = WATCHDOG.with(|slot| slot.replace(Some(events.clone())));
    Watchdog {
        previous,
        _events: events,
    }
}

/// Watchdog KHÔNG giữ khoá cho test đơn vị gọi `OffscreenRenderer::render` (tự lấy khoá GPU mỗi lần, và
/// đường đọc ảnh chờ GPU không hạn): `abort()` kèm thông báo `HANG:` nếu test CHẠY quá
/// [`RENDER_DEADLINE_SECS`] hoặc một lần chờ khoá GPU quá [`LOCK_WAIT_SECS`], để test treo trong driver báo
/// lỗi rõ thay vì chờ timeout của job. Thời gian `lock_gpu` của chính luồng test chờ khoá (xếp hàng sau
/// test GPU khác) không tính vào hạn chạy; việc chờ khoá ở luồng khác thì vẫn tính, nên test vẽ trên một
/// luồng con phải tạo watchdog TRONG luồng con đó (và không giữ watchdog ở luồng cha trong lúc chờ nó).
/// Trước khi `abort()` thu hồi mọi tiến trình con của test ([`run_test_child`]).
/// Không đổi hành vi sản phẩm. Giữ giá trị trả về tới cuối test.
#[cfg(test)]
pub(crate) fn test_watchdog() -> Watchdog {
    let name = std::thread::current().name().unwrap_or("?").to_owned();
    watched(
        std::time::Duration::from_secs(LOCK_WAIT_SECS),
        std::time::Duration::from_secs(RENDER_DEADLINE_SECS),
        move |hang| {
            match hang {
                Hang::Lock => eprintln!(
                    "HANG: test GPU `{name}` chờ khoá GPU quá {LOCK_WAIT_SECS} s (một lần chờ), abort"
                ),
                Hang::Test => eprintln!(
                    "HANG: test GPU `{name}` chạy quá {RENDER_DEADLINE_SECS} s, không tính lúc chờ khoá (render hoặc đọc ảnh treo), abort"
                ),
            }
            abort_reaping_children();
        },
    )
}

/// Tiến trình con đang chạy của các test trong tiến trình này ([`run_test_child`]), kèm số nhận diện. Watchdog thu hồi
/// mọi tiến trình ở đây trước khi `abort()` ([`abort_reaping_children`]), nên tiến trình cha bị abort không để lại tiến
/// trình mồ côi.
#[cfg(test)]
static TEST_CHILDREN: std::sync::Mutex<Vec<(u64, std::process::Child)>> =
    std::sync::Mutex::new(Vec::new());

/// Số nhận diện kế tiếp của [`TEST_CHILDREN`].
#[cfg(test)]
static NEXT_TEST_CHILD: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Danh sách [`TEST_CHILDREN`]; khoá bị đầu độc (test panic lúc giữ khoá) vẫn dùng được.
#[cfg(test)]
fn test_children() -> std::sync::MutexGuard<'static, Vec<(u64, std::process::Child)>> {
    TEST_CHILDREN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Kill rồi wait mọi tiến trình con đang chạy của test (gỡ khỏi danh sách); trả trạng thái thoát của từng tiến trình.
#[cfg(test)]
fn reap_test_children() -> Vec<std::process::ExitStatus> {
    let children = std::mem::take(&mut *test_children());
    children
        .into_iter()
        .filter_map(|(_, child)| reap(child))
        .collect()
}

/// Kill rồi wait một tiến trình con (kill lỗi khi nó đã thoát: bỏ qua, wait vẫn thu hồi).
#[cfg(test)]
fn reap(mut child: std::process::Child) -> Option<std::process::ExitStatus> {
    let _ = child.kill();
    child.wait().ok()
}

/// Thu hồi tiến trình con của test rồi `abort()`: đường thoát của mọi watchdog test.
#[cfg(test)]
fn abort_reaping_children() -> ! {
    let reaped = reap_test_children();
    if !reaped.is_empty() {
        eprintln!(
            "HANG: thu hồi {} tiến trình con của test trước khi abort",
            reaped.len()
        );
    }
    std::process::abort();
}

/// Tiến trình con trong [`TEST_CHILDREN`]: huỷ (kể cả khi test panic) thì kill + wait nếu nó còn trong danh sách.
#[cfg(test)]
struct ChildGuard(u64);

#[cfg(test)]
impl Drop for ChildGuard {
    fn drop(&mut self) {
        let child = {
            let mut children = test_children();
            let at = children.iter().position(|(id, _)| *id == self.0);
            at.map(|at| children.swap_remove(at).1)
        };
        if let Some(child) = child {
            reap(child);
        }
    }
}

/// Chạy `command` như `Command::output` nhưng có hạn `limit` (Codex layerb4-r4 mục 4): quá hạn thì kill + wait và trả
/// `Err` (kèm đầu ra đã đọc được). Tiến trình con nằm trong [`TEST_CHILDREN`] suốt lúc chạy, nên được thu hồi cả khi
/// test panic (huỷ [`ChildGuard`]) và khi watchdog của tiến trình này abort ([`abort_reaping_children`]). stdout và
/// stderr đọc trên luồng riêng (pipe đầy không chặn tiến trình con); stdin rỗng.
#[cfg(test)]
pub(crate) fn run_test_child(
    command: &mut std::process::Command,
    limit: std::time::Duration,
) -> Result<std::process::Output, String> {
    let (id, guard, readers) = spawn_test_child(command)?;
    let start = std::time::Instant::now();
    let status = loop {
        let exited = {
            let mut children = test_children();
            match children.iter_mut().find(|(i, _)| *i == id) {
                Some((_, child)) => child.try_wait().map_err(|e| format!("try_wait: {e}"))?,
                None => return Err("tiến trình con đã bị thu hồi từ nơi khác".to_owned()),
            }
        };
        if let Some(status) = exited {
            break Some(status);
        }
        if start.elapsed() >= limit {
            break None;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    // Gỡ khỏi danh sách; quá hạn thì kill + wait ở đây.
    drop(guard);
    let (stdout, stderr) = readers.join();
    match status {
        Some(status) => Ok(std::process::Output {
            status,
            stdout,
            stderr,
        }),
        None => Err(format!(
            "tiến trình con quá hạn {limit:?}: đã kill + wait\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&stdout),
            String::from_utf8_lossy(&stderr)
        )),
    }
}

/// Luồng đọc stdout và stderr của một tiến trình con.
#[cfg(test)]
struct Readers {
    stdout: std::thread::JoinHandle<Vec<u8>>,
    stderr: std::thread::JoinHandle<Vec<u8>>,
}

#[cfg(test)]
impl Readers {
    /// Đầu ra đã đọc (tới khi pipe đóng: tiến trình con đã thoát hay bị kill).
    fn join(self) -> (Vec<u8>, Vec<u8>) {
        (
            self.stdout.join().unwrap_or_default(),
            self.stderr.join().unwrap_or_default(),
        )
    }
}

/// Khởi động `command` (stdin rỗng, stdout/stderr qua pipe đọc trên luồng riêng) và đưa vào [`TEST_CHILDREN`].
#[cfg(test)]
fn spawn_test_child(
    command: &mut std::process::Command,
) -> Result<(u64, ChildGuard, Readers), String> {
    use std::io::Read;
    use std::process::Stdio;
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("chạy tiến trình con: {e}"))?;
    fn drain(pipe: Option<impl Read + Send + 'static>) -> std::thread::JoinHandle<Vec<u8>> {
        std::thread::spawn(move || {
            let mut out = Vec::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_end(&mut out);
            }
            out
        })
    }
    let readers = Readers {
        stdout: drain(child.stdout.take()),
        stderr: drain(child.stderr.take()),
    };
    let id = NEXT_TEST_CHILD.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    test_children().push((id, child));
    Ok((id, ChildGuard(id), readers))
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use super::*;

    const SHORT: Duration = Duration::from_millis(60);
    const LONG: Duration = Duration::from_secs(30);
    /// Hạn chờ đồng bộ thông thường và các bước không phụ thuộc hàng đợi khoá.
    const GIVE_UP: Duration = Duration::from_secs(10);
    /// Hạn cho bước phụ thuộc hàng đợi khoá GPU toàn tiến trình, có thể bị test khác giữ lâu.
    const QUEUE_LIMIT: Duration = Duration::from_secs(300);

    /// Thời điểm `before` trước lúc này: dựng các lần chuyển pha "đã xảy ra, còn nằm trong kênh" như khi
    /// watchdog chậm, không cần ngủ.
    fn ago(before: Duration) -> Instant {
        Instant::now()
            .checked_sub(before)
            .expect("đồng hồ đơn điệu đã chạy đủ lâu")
    }

    /// Không cần GPU: `acquire` giả kẹt cho đến khi chính callback của watchdog báo hết hạn chờ khoá,
    /// nên kết quả không phụ thuộc lịch luồng hay độ dài giấc ngủ: `acquire` chỉ trả về sau khi
    /// watchdog đã chạy và báo `Hang::Lock`. Nếu watchdog không được bật trước `acquire` thì
    /// `acquire` quá hạn [`GIVE_UP`] và test thất bại.
    #[test]
    fn watchdog_is_armed_before_waiting_for_the_lock() {
        let (tx, rx) = mpsc::channel();
        let mut seen = None;
        let _guard = guarded(
            || seen = rx.recv_timeout(GIVE_UP).ok(),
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
        assert_eq!(rx.recv_timeout(GIVE_UP), Ok(Hang::Test));
    }

    #[test]
    fn watchdog_stays_quiet_when_the_lock_is_quick_and_the_test_finishes() {
        let (tx, rx) = mpsc::channel();
        let guard = guarded(|| (), LONG, LONG, move |hang| tx.send(hang).unwrap());
        drop(guard); // test xong: người gửi bị huỷ, watchdog thoát không báo gì
        assert_eq!(
            rx.recv_timeout(GIVE_UP),
            Err(mpsc::RecvTimeoutError::Disconnected)
        );
    }

    #[test]
    fn watch_returns_none_when_the_sender_vanishes_before_the_lock_is_held() {
        let (tx, rx) = mpsc::channel::<Event>();
        drop(tx);
        assert_eq!(
            watch(&rx, (Phase::Waiting, Instant::now()), LONG, LONG),
            None
        );
    }

    /// Codex e-d1-r3: thời gian chờ khoá (xếp hàng sau test GPU khác) không tính vào hạn chạy. Chạy 1 s,
    /// chờ khoá 34 s (gần bảy lần hạn chạy 5 s, dưới hạn chờ 60 s), chạy 1 s rồi chờ lần nữa, test xong:
    /// không được báo treo. Các lần chuyển pha đã nằm sẵn trong kênh với thời điểm trong quá khứ, nên kết
    /// quả không phụ thuộc lịch luồng.
    #[test]
    fn lock_waits_do_not_count_against_the_run_deadline() {
        let start = ago(Duration::from_secs(40));
        let at = |secs| start + Duration::from_secs(secs);
        let (tx, rx) = mpsc::channel();
        for event in [
            (Phase::Waiting, at(1)),
            (Phase::Running, at(35)),
            (Phase::Waiting, at(36)),
        ] {
            tx.send(event).unwrap();
        }
        drop(tx);
        let (wait, run) = (Duration::from_secs(60), Duration::from_secs(5));
        assert_eq!(watch(&rx, (Phase::Running, start), wait, run), None);
    }

    /// Codex e-d1-r5 (1): watchdog chậm, các lần chuyển pha dồn trong kênh: thời gian mỗi pha tính theo
    /// thời điểm phía gửi ghi, không theo lúc watchdog đọc. Trước khi sửa, watchdog đo từ lúc đọc nên các pha
    /// dồn lại được tính gần 0 và hai lần quá hạn dưới đây không bị báo.
    #[test]
    fn queued_phase_changes_are_timed_by_when_they_were_sent() {
        use Phase::{Running, Waiting};
        let start = ago(Duration::from_secs(100));
        let (wait, run) = (Duration::from_secs(60), Duration::from_secs(5));
        let timed = |events: &[(Phase, u64)]| {
            let (tx, rx) = mpsc::channel();
            for &(phase, secs) in events {
                tx.send((phase, start + Duration::from_secs(secs))).unwrap();
            }
            drop(tx);
            watch(&rx, (Running, start), wait, run)
        };
        assert_eq!(
            timed(&[(Waiting, 3), (Running, 53), (Waiting, 54)]),
            None,
            "chạy 3 s + 1 s, chờ khoá 50 s: dưới cả hai hạn"
        );
        assert_eq!(
            timed(&[(Waiting, 3), (Running, 10), (Waiting, 13)]),
            Some(Hang::Test),
            "chạy 3 s + 3 s: quá hạn chạy 5 s"
        );
        assert_eq!(
            timed(&[(Waiting, 1), (Running, 71), (Waiting, 72)]),
            Some(Hang::Lock),
            "một lần chờ khoá 70 s: quá hạn chờ 60 s"
        );
    }

    /// Hạn chạy cộng dồn qua các lần chờ khoá (đồng hồ chỉ dừng, không đặt lại), và một lần chờ khoá quá
    /// hạn chờ vẫn bị báo khi chưa có thông điệp kết thúc nó.
    #[test]
    fn watch_still_flags_overruns_and_stuck_lock_waits() {
        let (tx, rx) = mpsc::channel();
        let start = Instant::now();
        for phase in [
            Phase::Waiting,
            Phase::Running,
            Phase::Waiting,
            Phase::Running,
        ] {
            tx.send((phase, Instant::now())).unwrap();
        }
        assert_eq!(
            watch(&rx, (Phase::Running, start), LONG, SHORT),
            Some(Hang::Test),
            "chạy quá hạn"
        );
        let (tx, rx) = mpsc::channel();
        let start = Instant::now();
        tx.send((Phase::Waiting, Instant::now())).unwrap();
        assert_eq!(
            watch(&rx, (Phase::Running, start), SHORT, LONG),
            Some(Hang::Lock),
            "kẹt chờ khoá"
        );
        drop(tx);
    }

    /// Codex e-d1-r4 (2), r5 (2): pha chờ khoá chỉ được báo cho watchdog của CHÍNH luồng gọi `lock_gpu`;
    /// watchdog ở luồng cha không thấy luồng con xếp hàng chờ khoá, nên tính lúc đó vào thời gian chạy
    /// (lỗi của test 1 MiB trước r4). Kiểm bằng thông điệp, không bằng thời gian thực: luồng con xếp hàng
    /// sau khoá luồng cha đang giữ; khoá toàn tiến trình có thể bị test khác giữ lâu.
    #[test]
    fn lock_waits_are_reported_only_to_the_waiting_thread() {
        let held = lock_gpu();
        let (parent_tx, parent_rx) = mpsc::channel();
        let previous = WATCHDOG.with(|slot| slot.replace(Some(parent_tx)));
        let (child_tx, child_rx) = mpsc::channel();
        let queued = std::thread::spawn(move || {
            WATCHDOG.with(|slot| *slot.borrow_mut() = Some(child_tx));
            drop(lock_gpu());
            // Huỷ người gửi: luồng cha thấy `Disconnected` khi phần thân của luồng con đã xong.
            WATCHDOG.with(|slot| *slot.borrow_mut() = None);
        });
        let next = |limit| child_rx.recv_timeout(limit).map(|(phase, _)| phase);
        assert_eq!(
            next(GIVE_UP),
            Ok(Phase::Waiting),
            "luồng con báo bắt đầu chờ khoá"
        );
        drop(held);
        assert_eq!(
            next(QUEUE_LIMIT),
            Ok(Phase::Running),
            "luồng con báo đã giữ khoá"
        );
        assert_eq!(
            next(GIVE_UP),
            Err(mpsc::RecvTimeoutError::Disconnected),
            "luồng con xong"
        );
        // Phần thân luồng con đã xong (hoặc đã panic: người gửi bị huỷ khi luồng thoát), nên `join` không
        // còn chờ việc gì.
        queued.join().unwrap();
        WATCHDOG.with(|slot| *slot.borrow_mut() = previous);
        assert_eq!(
            parent_rx.try_iter().count(),
            0,
            "watchdog của luồng cha không nhận gì"
        );
    }

    /// `lock_gpu` báo watchdog của luồng (do `test_watchdog` gắn) lúc bắt đầu chờ khoá và lúc giữ được, và
    /// watchdog gỡ khỏi luồng khi bị huỷ (luồng watchdog thoát không báo gì).
    #[test]
    fn lock_gpu_reports_its_wait_to_the_thread_watchdog() {
        let (tx, rx) = mpsc::channel();
        let previous = WATCHDOG.with(|slot| slot.replace(Some(tx)));
        drop(lock_gpu());
        WATCHDOG.with(|slot| *slot.borrow_mut() = previous);
        let events: Vec<_> = rx.try_iter().collect();
        assert_eq!(
            events.iter().map(|&(phase, _)| phase).collect::<Vec<_>>(),
            [Phase::Waiting, Phase::Running]
        );
        assert!(events[0].1 <= events[1].1, "thời điểm theo thứ tự gửi");

        let (hangs, seen) = mpsc::channel();
        let watchdog = watched(LONG, LONG, move |hang| hangs.send(hang).unwrap());
        assert!(WATCHDOG.with(|slot| slot.borrow().is_some()));
        drop(watchdog);
        assert!(WATCHDOG.with(|slot| slot.borrow().is_none()));
        assert_eq!(
            seen.recv_timeout(GIVE_UP),
            Err(mpsc::RecvTimeoutError::Disconnected)
        );
    }

    /// Biến môi trường làm [`test_child_sleeper`] ngủ (chỉ trong tiến trình con của các test `test_child_*`).
    const SLEEP_ENV: &str = "MACON_TEST_CHILD_SLEEP";

    /// Tiến trình con ngủ của các test `test_child_*` (chính binary test này, chọn bằng [`SLEEP_ENV`]): ngủ 60 s, dài
    /// hơn nhiều lần mọi hạn của các test đó. Ngoài tiến trình con thì không làm gì.
    #[test]
    fn test_child_sleeper() {
        if std::env::var_os(SLEEP_ENV).is_some() {
            std::thread::sleep(Duration::from_secs(60));
        }
    }

    /// Lệnh chạy [`test_child_sleeper`] trong tiến trình con; `sleep`: đặt [`SLEEP_ENV`].
    fn sleeper(sleep: bool) -> std::process::Command {
        let mut command = std::process::Command::new(std::env::current_exe().expect("current_exe"));
        command.args([
            "gpu::lock::tests::test_child_sleeper",
            "--exact",
            "--test-threads=1",
        ]);
        if sleep {
            command.env(SLEEP_ENV, "1");
        } else {
            command.env_remove(SLEEP_ENV);
        }
        command
    }

    /// `run_test_child` (Codex layerb4-r4 mục 4): tiến trình con thoát trong hạn thì trả đầu ra như `Command::output`;
    /// quá hạn thì kill + wait và trả `Err` ngay sau hạn (không chờ tiến trình con ngủ xong 60 s).
    #[test]
    fn test_child_killed_after_deadline() {
        let out = run_test_child(&mut sleeper(false), QUEUE_LIMIT).expect("con thoát trong hạn");
        assert!(out.status.success(), "{:?}", out.status);
        assert!(
            String::from_utf8_lossy(&out.stdout).contains("test_child_sleeper"),
            "đọc được stdout"
        );
        let start = Instant::now();
        let err = run_test_child(&mut sleeper(true), Duration::from_secs(1)).expect_err("quá hạn");
        let took = start.elapsed();
        assert!(err.contains("quá hạn"), "{err}");
        // Pipe đóng (luồng đọc trả về) chỉ khi tiến trình con đã thoát: không kill thì chờ đủ 60 s.
        assert!(
            took < GIVE_UP * 3,
            "trả sau {took:?}: tiến trình con không bị kill"
        );
    }

    /// Test panic trong lúc tiến trình con chạy (huỷ `ChildGuard` khi unwind): tiến trình con bị kill + wait (pipe đóng
    /// ngay, không chờ 60 s) và gỡ khỏi danh sách. Cùng hàm `reap` mà watchdog gọi cho mọi tiến trình con trước `abort()`.
    #[test]
    fn test_child_reaped_when_test_panics() {
        let (id, guard, readers) =
            spawn_test_child(&mut sleeper(true)).expect("chạy tiến trình con");
        assert!(
            test_children().iter().any(|(i, _)| *i == id),
            "trong danh sách"
        );
        let start = Instant::now();
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let _guard = guard;
            panic!("test đỏ giữa chừng");
        }));
        assert!(unwound.is_err());
        assert!(
            !test_children().iter().any(|(i, _)| *i == id),
            "gỡ khỏi danh sách"
        );
        let _ = readers.join();
        let took = start.elapsed();
        assert!(
            took < GIVE_UP * 3,
            "pipe đóng sau {took:?}: tiến trình con không bị kill"
        );
    }
}
