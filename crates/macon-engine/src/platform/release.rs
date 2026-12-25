//! Việc thả một bộ vẽ đã mất GPU, chạy ở luồng riêng nếu được: driver treo trong lúc thả thì vòng lặp cửa sổ vẫn chạy
//! (issue #311). Lúc đóng ứng dụng thì vòng lặp đã dừng: chờ, có hạn.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError};
use std::task::Poll;
use std::time::Duration;

use crate::gpu::{Released, panic_text};

const ENDED_EARLY: &str = "the release thread ended early";

/// Một lần thả: đã xong, hoặc đang chạy ở luồng khác.
pub(super) enum Release {
    Done(Released),
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    /// Kết quả sẽ tới ở đây; đầu gửi mất mà không có kết quả là thả hỏng.
    Running(Receiver<Released>),
}

/// Chạy `release`; panic của wgpu thành `Err`.
fn caught(release: impl FnOnce() -> Released) -> Released {
    catch_unwind(AssertUnwindSafe(release)).unwrap_or_else(|panic| Err(panic_text(&*panic)))
}

impl Release {
    /// Thả ngay trên luồng gọi.
    pub(super) fn here(release: impl FnOnce() -> Released) -> Self {
        Self::Done(caught(release))
    }

    /// Thả `value` ở một luồng riêng. Không tạo được luồng thì thả tại đây.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn elsewhere<T: Send + 'static>(value: T, release: fn(T) -> Released) -> Self {
        use std::sync::mpsc::channel;

        let (give, take) = channel::<T>();
        let (done, result) = channel();
        // `value` đi qua kênh, không nằm trong closure: `spawn` hỏng thì nó huỷ closure, tức là thả GPU mà không ai đỡ.
        let spawned = std::thread::Builder::new()
            .name("macon-gpu-release".into())
            .spawn(move || {
                if let Ok(value) = take.recv() {
                    // Không ai nhận nữa là ứng dụng đã thoát.
                    let _ = done.send(caught(|| release(value)));
                }
            });
        if spawned.is_err() {
            return Self::here(|| release(value));
        }
        match give.send(value) {
            Ok(()) => Self::Running(result),
            Err(unsent) => Self::here(|| release(unsent.0)),
        }
    }

    /// Kết quả nếu đã có; không chờ.
    pub(super) fn poll(&mut self) -> Poll<Released> {
        match self {
            Self::Done(released) => Poll::Ready(released.clone()),
            Self::Running(result) => match result.try_recv() {
                Ok(released) => Poll::Ready(released),
                Err(TryRecvError::Empty) => Poll::Pending,
                Err(TryRecvError::Disconnected) => Poll::Ready(Err(ENDED_EARLY.into())),
            },
        }
    }

    /// Chờ kết quả, tối đa `limit`; quá hạn là `Pending`, và luồng thả bị bỏ mặc.
    pub(super) fn wait(self, limit: Duration) -> Poll<Released> {
        match self {
            Self::Done(released) => Poll::Ready(released),
            Self::Running(result) => match result.recv_timeout(limit) {
                Ok(released) => Poll::Ready(released),
                Err(RecvTimeoutError::Timeout) => Poll::Pending,
                Err(RecvTimeoutError::Disconnected) => Poll::Ready(Err(ENDED_EARLY.into())),
            },
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use std::sync::mpsc::{Sender, channel};
    use std::time::Duration;

    use super::*;

    const LONG: Duration = Duration::from_secs(10);

    /// Như driver treo: thả chỉ xong khi có tin (hoặc sau `LONG`, để bản sai đỏ thay vì treo test).
    struct Stuck(Receiver<()>, Sender<()>);

    fn drop_stuck(stuck: Stuck) -> Released {
        let freed = stuck.0.recv_timeout(LONG).is_ok();
        let _ = stuck.1.send(());
        if freed {
            Ok(())
        } else {
            Err("timed out".into())
        }
    }

    fn wait(release: &mut Release) -> Released {
        let start = crate::time::Instant::now();
        loop {
            if let Poll::Ready(released) = release.poll() {
                return released;
            }
            assert!(start.elapsed() < LONG, "luồng thả không trả kết quả");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn a_driver_stuck_in_the_drop_does_not_block_the_caller() {
        let (free, gate) = channel();
        let (dropped, seen) = channel();
        let mut release = Release::elsewhere(Stuck(gate, dropped), drop_stuck);
        assert_eq!(release.poll(), Poll::Pending, "luồng gọi đã bị chặn");
        free.send(()).expect("luồng thả còn chờ");
        assert_eq!(wait(&mut release), Ok(()));
        assert_eq!(seen.recv(), Ok(()));
    }

    #[test]
    fn a_panic_in_the_release_is_a_failure_on_either_thread() {
        let boom = |_: ()| -> Released { panic!("injected by a test") };
        let failed = Err("injected by a test".to_owned());
        assert_eq!(wait(&mut Release::elsewhere((), boom)), failed);
        assert_eq!(wait(&mut Release::here(|| boom(()))), failed);
    }
}
