//! Việc bất đồng bộ do vòng lặp winit hỏi vòng (ADR 0018 QĐ-3): trên web, bộ vẽ được tạo mà không chặn luồng và không
//! cần bộ chạy tác vụ riêng. Future gọi `Waker` khi có tiến triển; `Waker` gửi một sự kiện vào vòng lặp, và vòng lặp hỏi lại.

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, Waker};

/// Một future đang chạy và cách nó đánh thức vòng lặp.
pub(super) struct Opening<T> {
    future: Pin<Box<dyn Future<Output = T>>>,
    waker: Waker,
}

impl<T> Opening<T> {
    /// Chưa chạy gì: việc bắt đầu ở lần [`poll`](Self::poll) đầu tiên.
    pub(super) fn new(future: impl Future<Output = T> + 'static, waker: Waker) -> Self {
        Self {
            future: Box::pin(future),
            waker,
        }
    }

    /// Đẩy việc đi tiếp, không chặn. `Some` là kết quả; sau đó không được gọi nữa.
    pub(super) fn poll(&mut self) -> Option<T> {
        match self
            .future
            .as_mut()
            .poll(&mut Context::from_waker(&self.waker))
        {
            Poll::Ready(value) => Some(value),
            Poll::Pending => None,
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
        let mut opening = Opening::new(future, wakes.clone().into());
        assert!(stored.take().is_none(), "chạy trước lần poll đầu");
        assert_eq!(opening.poll(), None);
        assert_eq!(wakes.0.load(Ordering::Relaxed), 0);

        ready.set(true);
        stored.take().expect("waker").wake();
        assert_eq!(wakes.0.load(Ordering::Relaxed), 1);
        assert_eq!(opening.poll(), Some(7));
    }
}
