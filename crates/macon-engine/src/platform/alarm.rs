//! Chuông báo hẹn giờ cho lúc vòng lặp của winit không quay.
//!
//! Windows chạy vòng lặp RIÊNG của nó khi người dùng giữ thanh tiêu đề, kéo mép cửa sổ hoặc mở menu hệ thống. Trong lúc đó
//! winit 0.30 không phát `new_events`/`about_to_wait`, nên `ControlFlow::WaitUntil` không có tác dụng và hẹn giờ đứng
//! (issue #230). Vòng lặp riêng ấy vẫn chuyển thông điệp, kể cả thông điệp mà `EventLoopProxy` gửi. [`Alarm`] dùng điều đó:
//! một luồng ngủ tới hẹn rồi đánh thức vòng lặp, và `user_event` xử lý hẹn đến hạn.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::runtime::scheduler::Waker;
use crate::time::Instant;

/// Chuông reo trễ hơn hẹn chừng này: vòng lặp đang quay bình thường tự xử lý hẹn trước, và hẹn `0 ms` tự đặt lại không
/// lấp hàng thông điệp của vòng lặp riêng của Windows.
const GRACE: Duration = Duration::from_millis(2);

/// Gọi `Waker::wake` khi hẹn đã đặt trôi qua. Luồng chỉ được tạo ở hẹn đầu tiên, và kết thúc khi `Alarm` bị huỷ.
pub(super) struct Alarm {
    /// `Some` tới khi luồng được tạo; `None` từ đầu là chuông tắt.
    waker: Option<Box<dyn Waker>>,
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Default)]
struct State {
    deadline: Option<Instant>,
    /// Lúc luồng sẽ tự thức; `None` là ngủ tới khi được báo. Hẹn muộn hơn mốc này không cần báo luồng.
    sleeping_until: Option<Instant>,
    closed: bool,
}

impl Shared {
    /// Khoá chỉ bao vài phép gán nên trạng thái luôn dùng được, kể cả sau panic ở nơi khác.
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Thân của luồng chuông.
    fn run(&self, waker: &dyn Waker) {
        let mut state = self.lock();
        while !state.closed {
            let now = Instant::now();
            let ring_at = state.deadline.and_then(ring_time);
            if ring_at.is_some_and(|at| at <= now) {
                state.deadline = None;
                // Không giữ khoá khi gọi ra ngoài. Vòng lặp đã đóng thì lời gọi không có tác dụng gì.
                drop(state);
                waker.wake();
                state = self.lock();
                continue;
            }
            state.sleeping_until = ring_at;
            state = match ring_at {
                Some(at) => {
                    let slept = self.changed.wait_timeout(state, at - now);
                    slept.unwrap_or_else(PoisonError::into_inner).0
                }
                None => {
                    let woken = self.changed.wait(state);
                    woken.unwrap_or_else(PoisonError::into_inner)
                }
            };
        }
    }
}

/// Lúc reo của hẹn `deadline`; `None` nếu tràn `Instant` (không bao giờ reo).
fn ring_time(deadline: Instant) -> Option<Instant> {
    deadline.checked_add(GRACE)
}

impl Alarm {
    /// `waker` là `None` thì chuông tắt: mọi lời gọi sau không làm gì.
    pub(super) fn new(waker: Option<Box<dyn Waker>>) -> Self {
        Self {
            waker,
            shared: Arc::default(),
            thread: None,
        }
    }

    /// Thay hẹn đang đặt; `None` là bỏ hẹn. Hẹn reo đúng một lần rồi tự bỏ.
    pub(super) fn set(&mut self, deadline: Option<Instant>) {
        if self.thread.is_none() {
            // Chưa có hẹn nào, hoặc chuông tắt.
            if deadline.is_none() || self.waker.is_none() {
                return;
            }
        }
        let mut state = self.shared.lock();
        state.deadline = deadline;
        let sooner = deadline
            .and_then(ring_time)
            .is_some_and(|at| state.sleeping_until.is_none_or(|until| at < until));
        drop(state);
        if sooner {
            self.shared.changed.notify_one();
        }
        if let Some(waker) = self.waker.take() {
            let shared = Arc::clone(&self.shared);
            // Không tạo được luồng thì chuông tắt: hẹn giờ vẫn chạy đúng ngoài vòng lặp riêng của Windows.
            self.thread = std::thread::Builder::new()
                .name("macon-alarm".into())
                .spawn(move || shared.run(waker.as_ref()))
                .ok();
        }
    }
}

impl Drop for Alarm {
    fn drop(&mut self) {
        self.shared.lock().closed = true;
        self.shared.changed.notify_one();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{Receiver, Sender, channel};

    /// Đủ lâu để một chuông phải reo đã reo, kể cả trên máy CI đang bận.
    const LONG: Duration = Duration::from_secs(20);
    /// Khoảng chờ để thấy một chuông KHÔNG reo.
    const QUIET: Duration = Duration::from_millis(150);
    /// Hẹn sẽ bị thay trước khi đến hạn.
    const REPLACED: Duration = Duration::from_secs(1);

    struct Bell(Mutex<Sender<Instant>>);
    impl Waker for Bell {
        fn wake(&self) -> bool {
            self.0.lock().unwrap().send(Instant::now()).is_ok()
        }
    }

    fn alarm() -> (Alarm, Receiver<Instant>) {
        let (tx, rx) = channel();
        (Alarm::new(Some(Box::new(Bell(Mutex::new(tx))))), rx)
    }

    #[test]
    fn rings_once_after_the_deadline_without_the_event_loop() {
        let (mut alarm, rings) = alarm();
        for _ in 0..2 {
            let deadline = Instant::now() + Duration::from_millis(20);
            alarm.set(Some(deadline));
            let rung = rings.recv_timeout(LONG).expect("chuông phải reo");
            assert!(rung >= deadline, "reo sớm");
            assert!(rings.recv_timeout(QUIET).is_err(), "chỉ reo một lần");
        }
    }

    #[test]
    fn the_last_deadline_wins() {
        let (mut alarm, rings) = alarm();
        let far = Instant::now() + Duration::from_secs(3600);
        alarm.set(Some(far));
        // Hẹn sớm hơn đánh thức luồng đang ngủ tới hẹn xa.
        alarm.set(Some(Instant::now()));
        rings.recv_timeout(LONG).expect("hẹn sớm hơn phải reo");
        // Bỏ hẹn, rồi dời hẹn ra xa: luồng thức ở mốc cũ nhưng không reo.
        for later in [None, Some(far)] {
            // Hẹn đủ xa để luồng test bị ngắt giữa hai lệnh cũng không làm nó reo trước khi được thay.
            alarm.set(Some(Instant::now() + REPLACED));
            alarm.set(later);
            assert!(rings.recv_timeout(REPLACED + QUIET).is_err(), "{later:?}");
        }
    }

    #[test]
    fn dropping_the_alarm_ends_its_thread() {
        let (mut alarm, rings) = alarm();
        alarm.set(Some(Instant::now() + Duration::from_secs(3600)));
        drop(alarm);
        // Luồng giữ đầu gửi: kênh đóng nghĩa là nó đã kết thúc.
        assert!(rings.try_recv() == Err(std::sync::mpsc::TryRecvError::Disconnected));
        // Chuông tắt không tạo luồng và không làm gì.
        Alarm::new(None).set(Some(Instant::now()));
    }
}
