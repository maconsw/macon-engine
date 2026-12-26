//! Luồng của khay: giữ trạng thái mong muốn, xếp hàng sự kiện, gọi phần nối của hệ điều hành và hàm của ứng dụng.

use std::collections::VecDeque;
use std::future::poll_fn;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::sync_channel;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};
use std::thread::{self, ThreadId};
use std::time::Duration;

use super::{TrayError, TrayEvent, TrayMenu};
use crate::graphics::image::DecodedImage;

/// Thời gian thả `Tray` chờ luồng của nó kết thúc.
pub(super) const CLOSE_LIMIT: Duration = Duration::from_secs(1);

/// Những gì ứng dụng muốn khay hiện.
#[derive(Debug, Clone)]
// Chỉ phần nối Linux đọc `id`; nơi không có khay thì không ai đọc gì.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(super) struct Desired {
    pub(super) id: String,
    pub(super) icon: DecodedImage,
    pub(super) tooltip: String,
    pub(super) menu: TrayMenu,
}

/// Phần của [`Desired`] đã đổi từ lần áp trước.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Changes {
    pub(super) icon: bool,
    pub(super) tooltip: bool,
    pub(super) menu: bool,
}

/// Hệ điều hành không nhận một lần cập nhật.
#[derive(Debug)]
pub(super) struct Refused;

/// Phần nối của một hệ điều hành. Mọi hàm chạy trên luồng của khay. Thả nó là gỡ icon.
pub(super) trait Backend: Sized {
    /// Chạy `future` tới khi xong. `Waker` của nó phải gọi được từ luồng khác.
    fn block_on(future: impl Future<Output = ()>);

    /// Áp phần `changes` của `desired`.
    fn apply(&mut self, desired: &Desired, changes: Changes) -> Result<(), Refused>;

    /// Mở menu và chờ nó đóng. Chỉ cho hệ điều hành mà engine phải tự mở ([`Sink::request_menu`]).
    fn show_menu(&mut self) {}
}

enum Signal {
    Event(TrayEvent),
    ShowMenu,
}

struct State {
    desired: Desired,
    changes: Changes,
    signals: VecDeque<Signal>,
    available: bool,
    closing: bool,
    finished: bool,
    thread: Option<ThreadId>,
    waker: Option<Waker>,
}

/// Phần chung của `Tray`, luồng của nó và phần nối. Không bao giờ giữ khoá khi gọi hệ điều hành hay hàm của ứng dụng.
pub(super) struct Shared {
    state: Mutex<State>,
    finished: Condvar,
}

/// Việc kế tiếp của luồng khay.
struct Step {
    update: Option<(Desired, Changes)>,
    signal: Option<Signal>,
}

impl Shared {
    pub(super) fn new(desired: Desired) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(State {
                desired,
                changes: Changes::default(),
                signals: VecDeque::new(),
                available: true,
                closing: false,
                finished: false,
                thread: None,
                waker: None,
            }),
            finished: Condvar::new(),
        })
    }

    pub(super) fn sink(self: &Arc<Self>) -> Sink {
        Sink(self.clone())
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Nhả khoá rồi đánh thức luồng khay.
    fn wake(mut state: MutexGuard<'_, State>) {
        let waker = state.waker.take();
        drop(state);
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    /// Ghi trạng thái mong muốn; luồng khay áp nó sau.
    pub(super) fn update(
        &self,
        change: impl FnOnce(&mut Desired, &mut Changes),
    ) -> Result<(), TrayError> {
        let mut state = self.lock();
        if state.closing || state.finished {
            return Err(TrayError::Closed);
        }
        let State {
            desired, changes, ..
        } = &mut *state;
        change(desired, changes);
        Self::wake(state);
        Ok(())
    }

    /// Bảo luồng khay dừng và chờ nó, tối đa [`CLOSE_LIMIT`]. Gọi từ chính luồng đó thì không chờ.
    pub(super) fn close(&self) {
        let mut state = self.lock();
        state.closing = true;
        let own_thread = state.thread == Some(thread::current().id());
        Self::wake(state);
        if !own_thread {
            let _ = self
                .finished
                .wait_timeout_while(self.lock(), CLOSE_LIMIT, |state| !state.finished);
        }
    }

    /// Từ đây khay coi như đóng. `false` nếu ứng dụng đã thả nó trước.
    fn stop(&self) -> bool {
        !std::mem::replace(&mut self.lock().closing, true)
    }

    /// Trạng thái mới nhất, coi như đã áp.
    fn take_desired(&self) -> Desired {
        let mut state = self.lock();
        state.changes = Changes::default();
        state.desired.clone()
    }

    /// Việc kế tiếp; `None` là khay đang đóng.
    fn poll_step(&self, cx: &Context<'_>) -> Poll<Option<Step>> {
        let mut state = self.lock();
        if state.closing {
            return Poll::Ready(None);
        }
        let changes = std::mem::take(&mut state.changes);
        let update = (changes != Changes::default()).then(|| (state.desired.clone(), changes));
        let signal = state.signals.pop_front();
        if update.is_none() && signal.is_none() {
            state.waker = Some(cx.waker().clone());
            return Poll::Pending;
        }
        Poll::Ready(Some(Step { update, signal }))
    }

    /// Bấm một mục có dấu thì hệ thống có thể đã tự đảo dấu: đặt lại menu theo ứng dụng.
    fn restore_mark(&self, event: &TrayEvent) {
        if let TrayEvent::MenuItem { id, .. } = event {
            let mut state = self.lock();
            if state.desired.menu.has_check_item(id) {
                state.changes.menu = true;
            }
        }
    }
}

/// Đầu gửi của phần nối: những gì người dùng và hệ thống làm. Gọi được từ mọi luồng.
#[derive(Clone)]
pub(super) struct Sink(Arc<Shared>);

// Mỗi hệ điều hành chỉ dùng một phần; nơi không có khay thì không dùng gì.
#[cfg_attr(not(test), allow(dead_code))]
impl Sink {
    /// Chuyển `event` tới ứng dụng.
    pub(super) fn event(&self, event: TrayEvent) {
        self.push(Signal::Event(event));
    }

    /// Xin mở menu: [`Backend::show_menu`] chạy sau, ngoài hàm xử lý của hệ điều hành.
    pub(super) fn request_menu(&self) {
        self.push(Signal::ShowMenu);
    }

    /// Desktop có hiện được icon không. Chỉ báo ứng dụng khi đổi; lúc đầu coi là có.
    pub(super) fn available(&self, available: bool) {
        let mut state = self.0.lock();
        if state.available != available {
            state.available = available;
            let event = TrayEvent::AvailabilityChanged { available };
            state.signals.push_back(Signal::Event(event));
            Shared::wake(state);
        }
    }

    fn push(&self, signal: Signal) {
        let mut state = self.0.lock();
        if !state.finished {
            state.signals.push_back(signal);
            Shared::wake(state);
        }
    }
}

/// Trả quyền cho vòng chạy một lượt.
async fn yield_now() {
    let mut yielded = false;
    poll_fn(|cx| {
        if yielded {
            return Poll::Ready(());
        }
        yielded = true;
        cx.waker().wake_by_ref();
        Poll::Pending
    })
    .await;
}

/// Phục vụ khay tới khi nó đóng, hàm của ứng dụng panic, hay không dựng lại được icon. Trả về thì icon đã gỡ.
pub(super) async fn drive<B: Backend>(
    shared: &Arc<Shared>,
    mut backend: B,
    create: &impl Fn(&Desired, Sink) -> Result<B, TrayError>,
    on_event: &mut impl FnMut(TrayEvent),
) {
    while let Some(Step { update, signal }) = poll_fn(|cx| shared.poll_step(cx)).await {
        if let Some((desired, changes)) = update
            && backend.apply(&desired, changes).is_err()
        {
            // Gỡ icon cũ trước khi dựng cái mới.
            drop(backend);
            match create(&shared.take_desired(), shared.sink()) {
                Ok(rebuilt) => backend = rebuilt,
                Err(error) => {
                    // Đóng trước khi báo: `set_*` gọi trong hàm của ứng dụng đã trả `Closed`.
                    if shared.stop() {
                        let stopped = TrayEvent::Stopped { error };
                        let _ = catch_unwind(AssertUnwindSafe(|| on_event(stopped)));
                    }
                    return;
                }
            }
        }
        match signal {
            Some(Signal::Event(event)) => {
                shared.restore_mark(&event);
                if catch_unwind(AssertUnwindSafe(|| on_event(event))).is_err() {
                    return;
                }
            }
            Some(Signal::ShowMenu) if !shared.lock().desired.menu.is_empty() => {
                backend.show_menu();
            }
            Some(Signal::ShowMenu) | None => {}
        }
        // Trên Windows lựa chọn trong menu nằm ở hàng thông điệp khi `show_menu` trả về: cho nó tới trước khi menu bị thay.
        yield_now().await;
    }
}

/// Đánh dấu luồng đã xong, kể cả khi nó panic.
struct Finish(Arc<Shared>);

impl Drop for Finish {
    fn drop(&mut self) {
        let mut state = self.0.lock();
        state.finished = true;
        state.signals.clear();
        state.waker = None;
        drop(state);
        self.0.finished.notify_all();
    }
}

/// Mở luồng của khay và chờ icon được dựng. `create` chạy trên luồng đó.
pub(super) fn spawn<B: Backend + 'static>(
    desired: Desired,
    mut on_event: impl FnMut(TrayEvent) + Send + 'static,
    create: impl Fn(&Desired, Sink) -> Result<B, TrayError> + Send + 'static,
) -> Result<Arc<Shared>, TrayError> {
    let shared = Shared::new(desired);
    let (report, started) = sync_channel(1);
    let own = shared.clone();
    let run = move || {
        let finish = Finish(own);
        let shared = &finish.0;
        shared.lock().thread = Some(thread::current().id());
        B::block_on(async {
            match create(&shared.take_desired(), shared.sink()) {
                Ok(backend) => {
                    let _ = report.send(Ok(()));
                    drive(shared, backend, &create, &mut on_event).await;
                }
                Err(error) => {
                    let _ = report.send(Err(error));
                }
            }
        });
        // Trước `finish`: thả `Tray` xong thì những gì hàm của ứng dụng giữ cũng đã thả.
        drop(on_event);
    };
    thread::Builder::new()
        .name("macon-tray".into())
        .spawn(run)
        .map_err(|error| {
            TrayError::Unavailable(format!("cannot start the tray thread: {error}"))
        })?;
    match started.recv() {
        Ok(result) => result.map(|()| shared),
        Err(_) => Err(TrayError::Unavailable(
            "the tray thread stopped while starting".into(),
        )),
    }
}
