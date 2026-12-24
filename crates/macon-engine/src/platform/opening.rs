//! Việc bất đồng bộ do vòng lặp winit hỏi vòng (ADR 0018 QĐ-3): trên web, bộ vẽ được tạo mà không chặn luồng và không
//! cần bộ chạy tác vụ riêng. Future gọi `Waker` khi có tiến triển; `Waker` gửi một sự kiện vào vòng lặp, và vòng lặp hỏi lại.

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use crate::time::Instant;

/// Trình duyệt không trả lời yêu cầu GPU trong khoảng này thì việc tạo bộ vẽ coi là hỏng (issue #320).
pub(super) const ANSWER_LIMIT: Duration = Duration::from_secs(30);

/// Quá [`ANSWER_LIMIT`] mà future chưa xong.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct NoAnswer;

/// Một future đang chạy và cách nó đánh thức vòng lặp.
pub(super) struct Opening<T> {
    future: Pin<Box<dyn Future<Output = T>>>,
    waker: Waker,
    deadline: Instant,
}

impl<T> Opening<T> {
    /// Chưa chạy gì: việc bắt đầu ở lần [`poll`](Self::poll) đầu tiên.
    pub(super) fn new(
        future: impl Future<Output = T> + 'static,
        waker: Waker,
        now: Instant,
    ) -> Self {
        Self {
            future: Box::pin(future),
            waker,
            deadline: now + ANSWER_LIMIT,
        }
    }

    /// Lúc vòng lặp phải thức để bỏ cuộc.
    pub(super) fn deadline(&self) -> Instant {
        self.deadline
    }

    /// Đếm lại từ `now`: thời gian trang bị treo không tính.
    pub(super) fn restart(&mut self, now: Instant) {
        self.deadline = now + ANSWER_LIMIT;
    }

    /// Đẩy việc đi tiếp, không chặn. `Some` là kết quả, hoặc [`NoAnswer`] khi đã quá hạn mà future chưa xong; sau đó
    /// không được gọi nữa.
    pub(super) fn poll(&mut self, now: Instant) -> Option<Result<T, NoAnswer>> {
        match self
            .future
            .as_mut()
            .poll(&mut Context::from_waker(&self.waker))
        {
            Poll::Ready(value) => Some(Ok(value)),
            Poll::Pending => (now >= self.deadline).then_some(Err(NoAnswer)),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::task::Wake;

    use super::*;

    #[derive(Default)]
    struct Count(AtomicU32);

    impl Wake for Count {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Chưa xong thì `poll` trả ngay (không chặn) và future giữ được `Waker` của vòng lặp; xong thì trả kết quả.
    #[test]
    fn a_pending_opening_returns_and_wakes_the_loop() {
        let wakes = Arc::new(Count::default());
        let ready = Rc::new(Cell::new(false));
        let stored = Rc::new(Cell::new(None));
        let (gate, slot) = (ready.clone(), stored.clone());
        let future = std::future::poll_fn(move |cx| {
            if gate.get() {
                return Poll::Ready(7);
            }
            slot.set(Some(cx.waker().clone()));
            Poll::Pending
        });
        let mut opening = Opening::new(future, wakes.clone().into(), Instant::now());
        assert!(stored.take().is_none(), "chạy trước lần poll đầu");
        assert_eq!(opening.poll(Instant::now()), None);
        assert_eq!(wakes.0.load(Ordering::Relaxed), 0);

        ready.set(true);
        stored.take().expect("waker").wake();
        assert_eq!(wakes.0.load(Ordering::Relaxed), 1);
        assert_eq!(opening.poll(Instant::now()), Some(Ok(7)));
    }

    fn never(now: Instant) -> Opening<u32> {
        Opening::new(std::future::pending(), Waker::noop().clone(), now)
    }

    /// Trình duyệt không trả lời: quá hạn thì có lỗi thay vì chờ mãi (issue #320).
    #[test]
    fn an_unanswered_opening_gives_up_at_the_deadline() {
        let start = Instant::now();
        let mut opening = never(start);
        assert_eq!(opening.deadline(), start + ANSWER_LIMIT);
        let early = start + ANSWER_LIMIT - Duration::from_millis(1);
        assert_eq!(opening.poll(early), None);
        assert_eq!(opening.poll(start + ANSWER_LIMIT), Some(Err(NoAnswer)));
    }

    /// Đã có câu trả lời thì vẫn nhận, dù vòng lặp hỏi muộn.
    #[test]
    fn an_answer_wins_over_a_passed_deadline() {
        let start = Instant::now();
        let mut opening = Opening::new(std::future::ready(7), Waker::noop().clone(), start);
        assert_eq!(opening.poll(start + ANSWER_LIMIT * 2), Some(Ok(7)));
    }

    #[test]
    fn a_restart_counts_the_limit_again() {
        let start = Instant::now();
        let mut opening = never(start);
        let resumed = start + ANSWER_LIMIT * 3;
        opening.restart(resumed);
        assert_eq!(opening.deadline(), resumed + ANSWER_LIMIT);
        assert_eq!(opening.poll(resumed), None);
    }
}
