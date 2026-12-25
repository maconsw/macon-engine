//! Hẹn bảo trì trên device phần mềm thật với `poll` thật, `Proxy` thật và đồng hồ ảo. [`Loop`] làm đúng những gì `Runner` làm
//! với hẹn này: `about_to_wait` đọc [`deadline`], ngủ theo `control_flow`, thức thì gọi [`serve`]. Việc `Runner` gọi đúng hai
//! hàm đó được quét nguồn ở `gpu/window_fault_tests.rs`.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use winit::event_loop::ControlFlow;

use super::super::control_flow;
use super::{Maintained, deadline, serve};
use crate::gpu::pool_harness::{PoolWindow, VIEWPORT_BYTES};
use crate::gpu::{Fault, FaultPoint, arm_fault};
use crate::runtime::scheduler::{Proxy, Waker};
use crate::time::{Clock, Instant, ManualClock};

/// Nhịp của hẹn (Q-P16), viết lại độc lập với mã.
const T_MIN: Duration = Duration::from_millis(500);

impl Maintained for PoolWindow {
    fn maintenance_deadline(&mut self, now: Instant) -> Option<Instant> {
        self.gpu.maintenance_deadline(now)
    }

    fn maintain_idle(&mut self, now: Instant) -> u64 {
        self.gpu.maintain_idle(now)
    }
}

/// Đếm lời đánh thức vòng lặp.
struct Wakes(Arc<AtomicU64>);

impl Waker for Wakes {
    fn wake(&self) -> bool {
        self.0.fetch_add(1, Ordering::SeqCst);
        true
    }
}

struct Loop {
    window: Option<PoolWindow>,
    clock: ManualClock,
    proxy: Proxy,
    wakes: Arc<AtomicU64>,
    exiting: bool,
    /// Mốc mà vòng lặp đang ngủ tới.
    until: Option<Instant>,
    /// Lúc các lần thức vì hẹn.
    served: Vec<Instant>,
}

impl Loop {
    /// Cửa sổ vừa vẽ một khung có viewport rồi thả texture của nó: còn đúng `VIEWPORT_BYTES` chờ GPU.
    fn with_pending() -> Option<Self> {
        let mut this = Self::open()?;
        this.release_viewport();
        Some(this)
    }

    fn open() -> Option<Self> {
        let window = PoolWindow::open()?;
        let wakes = Arc::default();
        Some(Self {
            window: Some(window),
            clock: ManualClock::new(),
            proxy: Proxy::new(Wakes(Arc::clone(&wakes))),
            wakes,
            exiting: false,
            until: None,
            served: Vec::new(),
        })
    }

    fn release_viewport(&mut self) {
        let before = self.window().pending();
        let now = self.clock.now();
        self.window().frame(true, now);
        self.clock.advance(Duration::from_secs(2));
        let now = self.clock.now();
        self.window().fit(now);
        assert_eq!(self.window().pending(), before + VIEWPORT_BYTES);
    }

    fn window(&mut self) -> &mut PoolWindow {
        self.window.as_mut().expect("cửa sổ còn mở")
    }

    fn about_to_wait(&mut self) -> Option<Instant> {
        let now = self.clock.now();
        self.until = deadline(self.window.as_mut(), self.exiting, now);
        match control_flow(self.until) {
            ControlFlow::Poll => panic!("vòng lặp quay bận"),
            ControlFlow::Wait => assert_eq!(self.until, None),
            ControlFlow::WaitUntil(at) => assert_eq!(Some(at), self.until),
        }
        self.until
    }

    /// Ngủ rồi thức ở hẹn (nếu có) như `new_events`; trả số byte về. `None`: ngủ hẳn, không có hẹn.
    fn next_wake(&mut self) -> Option<u64> {
        let until = self.about_to_wait()?;
        self.clock.advance(until - self.clock.now());
        self.served.push(self.clock.now());
        let now = self.clock.now();
        Some(serve(self.window.as_mut(), self.exiting, now))
    }

    /// Các lần thức cách nhau ít nhất `T_MIN`, và không gì khác đánh thức vòng lặp hay xin khung.
    fn assert_quiet(&self) {
        assert!(self.served.windows(2).all(|w| w[1] - w[0] >= T_MIN));
        assert_eq!(
            self.wakes.load(Ordering::SeqCst),
            0,
            "GPU đánh thức vòng lặp"
        );
        assert_eq!(self.proxy.take(), Default::default(), "yêu cầu của Proxy");
    }
}

macro_rules! open {
    ($make:ident) => {
        match Loop::$make() {
            Some(l) => l,
            None => return,
        }
    };
}

/// Thức theo hẹn tới khi byte về; GPU thật cần một lúc, nên mỗi lần chờ ngắn ngoài đồng hồ ảo.
fn drain_by_deadlines(l: &mut Loop) -> u64 {
    for _ in 0..5_000 {
        match l.next_wake() {
            Some(0) => std::thread::sleep(Duration::from_millis(1)),
            Some(freed) => return freed,
            None => panic!("mất hẹn khi còn byte chờ"),
        }
    }
    panic!("byte không về");
}

/// Không ai ngoài hẹn hỏi GPU: chính `poll` của hẹn chạy callback và trả byte.
#[test]
fn window_idle_gpu_done_returns_bytes() {
    let _gpu = crate::gpu::test_gpu();
    let mut l = open!(with_pending);
    assert_eq!(drain_by_deadlines(&mut l), VIEWPORT_BYTES);
    assert_eq!(l.window().pending(), 0);
    assert_eq!(l.about_to_wait(), None);
    l.assert_quiet();
}

/// Thu nhỏ: cửa sổ không xin được khung nào, hẹn vẫn chạy và byte vẫn về.
#[test]
fn window_idle_minimized_returns_bytes() {
    let _gpu = crate::gpu::test_gpu();
    let mut l = open!(with_pending);
    let mut state = crate::runtime::loop_state::LoopState::default();
    state.set_minimized(true, l.clock.now());
    assert!(!state.admit_redraw(true, true), "cửa sổ thu nhỏ");
    l.window().finish_gpu();
    assert_eq!(l.window().pending(), VIEWPORT_BYTES);
    assert_eq!(l.next_wake(), Some(VIEWPORT_BYTES));
    assert_eq!(l.window().pending(), 0);
    l.assert_quiet();
}

/// Báo tới muộn qua vài hẹn: mỗi hẹn hỏi GPU đúng một lần, không trừ byte sớm; báo về thì byte về ở hẹn kế tiếp.
#[test]
fn window_idle_gpu_late_several_deadlines() {
    let _gpu = crate::gpu::test_gpu();
    let mut l = open!(with_pending);
    l.window().withhold_reports(true);
    for polls in 1..=4 {
        assert_eq!(l.next_wake(), Some(0));
        assert_eq!(l.window().pending(), VIEWPORT_BYTES);
        assert_eq!(l.window().counts().0, polls);
    }
    l.window().finish_gpu();
    l.window().withhold_reports(false);
    assert_eq!(l.window().pending(), VIEWPORT_BYTES, "chưa tới hẹn");
    assert_eq!(l.next_wake(), Some(VIEWPORT_BYTES));
    l.assert_quiet();
}

#[test]
fn window_maint_no_busy_loop() {
    let _gpu = crate::gpu::test_gpu();
    let mut l = open!(with_pending);
    l.window().withhold_reports(true);
    let start = l.clock.now();
    while l.clock.now() - start < Duration::from_secs(10) {
        assert_eq!(l.next_wake(), Some(0));
    }
    assert_eq!(l.served.len(), 20, "10 s / T_MIN");
    assert_eq!(l.window().counts().0, 20);
    // Thức vì việc khác trước hẹn: không hỏi GPU.
    l.about_to_wait();
    l.clock.advance(T_MIN / 2);
    let now = l.clock.now();
    assert_eq!(serve(l.window.as_mut(), false, now), 0);
    assert_eq!(l.window().counts().0, 20);
    l.assert_quiet();
}

#[test]
fn window_maint_late_or_duplicate_report_no_double_bytes() {
    let _gpu = crate::gpu::test_gpu();
    let mut l = open!(with_pending);
    let reports = l.window().reports();
    l.window().finish_gpu();
    assert_eq!(l.next_wake(), Some(VIEWPORT_BYTES));
    l.window().finish_gpu();
    assert_eq!(l.next_wake(), None, "không còn gì để trả");
    // Mất device: báo muộn của device cũ không trả gì của lần sau.
    l.window().health.record_lost("test");
    assert_eq!(l.about_to_wait(), None);
    reports.repeat();
    let now = l.clock.now();
    l.window().fit(now);
    assert_eq!((l.window().pending(), l.window().counts().1), (0, 1));
    l.assert_quiet();
}

#[test]
fn window_maint_cancelled_when_no_pending() {
    let _gpu = crate::gpu::test_gpu();
    let mut l = open!(open);
    let now = l.clock.now();
    l.window().frame(true, now);
    assert_eq!(l.about_to_wait(), None, "chưa thả gì");
    l.release_viewport();
    assert!(l.about_to_wait().is_some());
    // Một khung rút tiến độ trước hẹn.
    l.window().withhold_reports(true);
    let now = l.clock.now();
    l.window().frame(false, now);
    l.window().finish_gpu();
    l.window().withhold_reports(false);
    let now = l.clock.now();
    l.window().fit(now);
    assert_eq!(l.window().pending(), 0);
    assert_eq!(l.about_to_wait(), None);
    assert_eq!(l.window().counts().0, 0);
    l.assert_quiet();
}

#[test]
fn window_maint_cancelled_on_close() {
    let _gpu = crate::gpu::test_gpu();
    let mut l = open!(with_pending);
    let due = l.about_to_wait().expect("hẹn");
    l.exiting = true;
    assert_eq!(l.about_to_wait(), None);
    assert_eq!(serve(l.window.as_mut(), l.exiting, due), 0);
    assert_eq!(l.window().counts().0, 0, "không hỏi GPU khi đang thoát");
    l.window = None;
    l.exiting = false;
    assert_eq!(l.about_to_wait(), None);
    l.proxy.close();
    l.proxy.gpu_done();
    l.assert_quiet();
}

/// I-L7: còn byte chờ thì luôn có hẹn, đặt một lần, không dời.
#[test]
fn window_maint_deadline_set_when_pending() {
    let _gpu = crate::gpu::test_gpu();
    let mut l = open!(with_pending);
    let due = l.clock.now() + T_MIN;
    assert_eq!(l.about_to_wait(), Some(due));
    l.clock.advance(T_MIN / 5);
    assert_eq!(l.about_to_wait(), Some(due));
}

/// Mất device khi đứng yên: hẹn kế tiếp báo sổ đúng một lần, byte rời sổ, hẹn huỷ.
#[test]
fn window_maint_device_lost_while_idle() {
    let _gpu = crate::gpu::test_gpu();
    // Callback mất device chạy trong chính `poll` của hẹn.
    let mut l = open!(with_pending);
    l.window().withhold_reports(true);
    assert!(l.about_to_wait().is_some());
    arm_fault(FaultPoint::Poll, Fault::DeviceLost);
    assert_eq!(
        l.next_wake(),
        Some(0),
        "byte của device mất không phải GPU báo xong"
    );
    assert!(l.window().health.is_lost());
    assert_eq!((l.window().pending(), l.window().counts()), (0, (1, 1)));
    assert_eq!(l.about_to_wait(), None);
    l.assert_quiet();

    // Device bị huỷ giữa hai lần thức, không ai `poll`.
    let mut l = open!(with_pending);
    l.about_to_wait();
    l.window().destroy_device();
    while l.next_wake().is_some() {}
    assert_eq!((l.window().pending(), l.window().counts().1), (0, 1));
    l.assert_quiet();
}

/// Cờ mất device bật trước khi tới hẹn: ghi nhận trước, không `poll` device đã mất.
#[test]
fn window_maint_device_lost_at_deadline() {
    let _gpu = crate::gpu::test_gpu();
    let mut l = open!(with_pending);
    let due = l.about_to_wait().expect("hẹn");
    l.window().health.record_lost("test");
    assert_eq!(serve(l.window.as_mut(), false, due), 0);
    assert_eq!((l.window().pending(), l.window().counts()), (0, (0, 1)));
    assert_eq!(l.about_to_wait(), None);
}

#[test]
fn window_maint_device_lost_callback_repeated() {
    let _gpu = crate::gpu::test_gpu();
    let mut l = open!(with_pending);
    let reports = l.window().reports();
    let due = l.about_to_wait().expect("hẹn");
    for _ in 0..3 {
        l.window().health.record_lost("test");
        reports.repeat();
        assert_eq!(serve(l.window.as_mut(), false, due), 0);
        assert_eq!(l.about_to_wait(), None);
        l.window().fit(due);
        assert_eq!((l.window().pending(), l.window().counts()), (0, (0, 1)));
    }
}

/// Vòng lặp thức vì việc khác: `about_to_wait` ghi nhận trước khi quyết hẹn.
#[test]
fn window_maint_device_lost_seen_by_about_to_wait() {
    let _gpu = crate::gpu::test_gpu();
    let mut l = open!(with_pending);
    assert!(l.about_to_wait().is_some());
    l.window().health.record_lost("test");
    assert_eq!(l.about_to_wait(), None);
    assert_eq!((l.window().pending(), l.window().counts()), (0, (0, 1)));
}
