//! Hẹn giờ một lần theo deadline. Thuần `std`, không biết winit; chỉ dùng trong luồng vòng lặp.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::Duration;

use crate::error::Error;
use crate::time::Instant;

/// Số hẹn giờ đang chờ tối đa; vượt thì `Error::Budget`.
pub const MAX_TIMERS: usize = 65_536;

/// Số phần tử chết tối thiểu trong heap trước khi dọn, tránh dựng lại liên tục khi heap nhỏ.
const COMPACT_SLACK: usize = 64;

/// Định danh một hẹn giờ. Không tái sử dụng trong một `Scheduler`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TimerId(u64);

/// Hàng đợi hẹn giờ chạy một lần, sắp theo deadline rồi thứ tự tạo.
#[derive(Debug, Default)]
pub struct Scheduler {
    heap: BinaryHeap<Reverse<(Instant, u64)>>,
    live: HashSet<u64>,
    next_id: u64,
}

impl Scheduler {
    /// Scheduler rỗng.
    pub fn new() -> Self {
        Self::default()
    }

    /// Hẹn tại `now + delay`. `Duration::MAX` hoặc tràn `Instant` trả `Error::Budget`.
    pub fn after(&mut self, now: Instant, delay: Duration) -> Result<TimerId, Error> {
        let deadline = now
            .checked_add(delay)
            .ok_or_else(|| Error::Budget("timer deadline overflows Instant".into()))?;
        self.at(deadline)
    }

    /// Hẹn tại `deadline`. Deadline đã qua vẫn hợp lệ: đến hạn ở lần `take_due` kế tiếp.
    pub fn at(&mut self, deadline: Instant) -> Result<TimerId, Error> {
        if self.live.len() >= MAX_TIMERS {
            return Err(Error::Budget(format!(
                "more than {MAX_TIMERS} pending timers"
            )));
        }
        let id = self.next_id;
        self.next_id += 1;
        self.heap.push(Reverse((deadline, id)));
        self.live.insert(id);
        Ok(TimerId(id))
    }

    /// Huỷ hẹn chưa bắn. `false` nếu id lạ, đã bắn hoặc đã huỷ.
    pub fn cancel(&mut self, id: TimerId) -> bool {
        let removed = self.live.remove(&id.0);
        if removed {
            self.compact_if_sparse();
        }
        removed
    }

    /// Hẹn đã huỷ vẫn nằm trong heap (xoá khỏi giữa heap là O(n)). Khi phần tử chết nhiều hơn gấp
    /// đôi phần tử sống (cộng một ngưỡng nhỏ) thì dựng lại heap chỉ từ hẹn sống: chi phí O(n) được
    /// chia đều cho ít nhất n huỷ, nên mỗi `cancel` vẫn O(1) phân bổ và heap luôn O(số hẹn sống).
    fn compact_if_sparse(&mut self) {
        if self.heap.len() > 2 * self.live.len() + COMPACT_SLACK {
            let live = &self.live;
            self.heap.retain(|Reverse((_, id))| live.contains(id));
        }
    }

    /// Deadline sớm nhất còn hiệu lực.
    pub fn next_deadline(&mut self) -> Option<Instant> {
        self.peek().map(|(deadline, _)| deadline)
    }

    /// Hẹn kế tiếp còn hiệu lực (deadline sớm nhất, rồi tạo trước), không gỡ. Dọn hẹn đã huỷ ở
    /// đỉnh heap.
    pub(crate) fn peek(&mut self) -> Option<(Instant, TimerId)> {
        while let Some(Reverse((deadline, id))) = self.heap.peek().copied() {
            if self.live.contains(&id) {
                return Some((deadline, TimerId(id)));
            }
            self.heap.pop();
        }
        None
    }

    /// Gỡ đúng một hẹn: hẹn mà [`peek`](Self::peek) trả về.
    pub(crate) fn pop_next(&mut self) -> Option<TimerId> {
        let (_, id) = self.peek()?;
        self.heap.pop();
        self.live.remove(&id.0);
        Some(id)
    }

    /// Số hẹn đã cấp từ đầu (cũng là số thứ tự tạo của hẹn kế tiếp).
    pub(crate) fn issued(&self) -> u64 {
        self.next_id
    }

    /// Lấy (và gỡ) mọi hẹn có deadline `<= now`, theo deadline rồi thứ tự tạo.
    pub fn take_due(&mut self, now: Instant) -> Vec<TimerId> {
        let mut due = Vec::new();
        while self.next_deadline().is_some_and(|deadline| deadline <= now) {
            if let Some(id) = self.pop_next() {
                due.push(id);
            }
        }
        due
    }

    /// Số phần tử trong heap, kể cả hẹn đã huỷ chưa dọn (chỉ để kiểm thử giới hạn bộ nhớ).
    #[cfg(test)]
    fn heap_len(&self) -> usize {
        self.heap.len()
    }

    /// Số hẹn đang chờ.
    pub fn len(&self) -> usize {
        self.live.len()
    }

    /// Không còn hẹn nào.
    pub fn is_empty(&self) -> bool {
        self.live.is_empty()
    }
}

/// Loại hẹn giờ: hẹn "redraw" gộp thành một khung; hẹn "báo" sinh `PlatformEvent::Timer`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TimerKind {
    Redraw,
    Notify,
}

/// `Scheduler` kèm loại của từng hẹn; dùng chung cho đường cửa sổ và headless.
#[derive(Debug, Default)]
pub(crate) struct Timers {
    scheduler: Scheduler,
    /// Hẹn chưa bắn và chưa huỷ. Gồm cả hẹn đã đến hạn ([`take_due`](Self::take_due)) mà chưa tới lượt bắn, khi đó nó không
    /// còn trong `scheduler`.
    kinds: HashMap<TimerId, TimerKind>,
}

impl Timers {
    pub fn after(
        &mut self,
        now: Instant,
        delay: Duration,
        kind: TimerKind,
    ) -> Result<TimerId, Error> {
        let id = self.scheduler.after(now, delay)?;
        self.kinds.insert(id, kind);
        Ok(id)
    }

    pub fn at(&mut self, deadline: Instant, kind: TimerKind) -> Result<TimerId, Error> {
        let id = self.scheduler.at(deadline)?;
        self.kinds.insert(id, kind);
        Ok(id)
    }

    pub fn cancel(&mut self, id: TimerId) -> bool {
        self.scheduler.cancel(id);
        self.kinds.remove(&id).is_some()
    }

    pub fn next_deadline(&mut self) -> Option<Instant> {
        self.scheduler.next_deadline()
    }

    /// Hẹn kế tiếp (deadline, số thứ tự tạo), không gỡ; cùng thứ tự với `take_due`.
    pub(crate) fn peek(&mut self) -> Option<(Instant, u64)> {
        self.scheduler.peek().map(|(deadline, id)| (deadline, id.0))
    }

    /// Gỡ đúng hẹn mà [`peek`](Self::peek) trả về, kèm loại của nó.
    pub(crate) fn pop_next(&mut self) -> Option<(TimerId, TimerKind)> {
        let id = self.scheduler.pop_next()?;
        self.kinds.remove(&id).map(|kind| (id, kind))
    }

    /// Số hẹn đã cấp từ đầu: hẹn tạo sau lời gọi này có số thứ tự tạo `>=` giá trị trả về.
    pub(crate) fn issued(&self) -> u64 {
        self.scheduler.issued()
    }

    /// Các hẹn đến hạn tại `now`, theo deadline rồi thứ tự tạo, đã ra khỏi hàng đợi nhưng CHƯA bắn: mỗi hẹn vẫn huỷ được cho tới
    /// khi [`fire`](Self::fire) nó. Hẹn đặt sau lời gọi này thuộc lượt sau.
    pub fn take_due(&mut self, now: Instant) -> Vec<TimerId> {
        self.scheduler.take_due(now)
    }

    /// Bắn một hẹn của [`take_due`](Self::take_due); `None` nếu nó đã bị huỷ.
    pub fn fire(&mut self, id: TimerId) -> Option<TimerKind> {
        self.kinds.remove(&id)
    }
}

/// Cách đánh thức vòng lặp (winit: `EventLoopProxy`; headless: `Condvar`).
pub(crate) trait Waker: Send + Sync {
    /// `false` nếu vòng lặp đã đóng.
    fn wake(&self) -> bool;
}

const BIT_WAKE: u8 = 1;
const BIT_REDRAW: u8 = 2;
/// Nội bộ: GPU đã mất device (không phát `Woken`).
const BIT_DEVICE_LOST: u8 = 4;
/// Nội bộ: GPU đã xong một submit mà bộ vẽ theo dõi (không phát `Woken`). Chỉ vòng lặp web dùng.
const BIT_GPU_DONE: u8 = 8;

struct ProxyShared {
    /// Yêu cầu chưa được vòng lặp xử lý. Chỉ gửi đánh thức khi chuyển từ 0 sang khác 0.
    pending: AtomicU8,
    /// Trang đã xin dừng (chỉ web). Không phải một bit của `pending`: lúc chờ GPU `pending` không được lấy ra, nên bit mới sẽ
    /// không đánh thức ai.
    stop: AtomicBool,
    closed: AtomicBool,
    waker: Box<dyn Waker>,
}

/// Tay cầm để luồng nền đánh thức vòng lặp. `Clone + Send + Sync`; nhiều `wake` trước khi vòng
/// lặp xử lý gộp thành đúng một `PlatformEvent::Woken`.
#[derive(Clone)]
pub struct Proxy {
    shared: Arc<ProxyShared>,
}

impl std::fmt::Debug for Proxy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Proxy").finish_non_exhaustive()
    }
}

/// Yêu cầu đang chờ mà vòng lặp lấy ra từ `Proxy`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Requests {
    pub woken: bool,
    pub redraw: bool,
    pub device_lost: bool,
    pub gpu_done: bool,
}

impl Proxy {
    pub(crate) fn new(waker: impl Waker + 'static) -> Self {
        Self {
            shared: Arc::new(ProxyShared {
                pending: AtomicU8::new(0),
                stop: AtomicBool::new(false),
                closed: AtomicBool::new(false),
                waker: Box::new(waker),
            }),
        }
    }

    fn post(&self, bit: u8) -> Result<(), Error> {
        let closed = || Error::EventLoop("closed".into());
        if self.shared.closed.load(Ordering::Acquire) {
            return Err(closed());
        }
        let previous = self.shared.pending.fetch_or(bit, Ordering::AcqRel);
        if previous == 0 && !self.shared.waker.wake() {
            self.shared.closed.store(true, Ordering::Release);
            return Err(closed());
        }
        Ok(())
    }

    /// Đánh thức vòng lặp: ứng dụng nhận một `PlatformEvent::Woken`. Vòng lặp đã đóng thì
    /// `Err(Error::EventLoop("closed"))`; không panic, không chặn.
    ///
    /// Mẫu dùng: giải mã ảnh ở luồng nền, gửi kết quả qua kênh rồi `wake`; ứng dụng tạo texture khi nhận `Woken`.
    ///
    /// ```no_run
    /// use std::sync::mpsc::{Receiver, channel};
    ///
    /// use macon_engine::graphics::image::{DecodeLimits, DecodedImage, decode_png};
    /// use macon_engine::graphics::texture::{TextureHandle, TextureStatus};
    /// use macon_engine::platform::{App, Context, PlatformEvent};
    ///
    /// #[derive(Default)]
    /// struct Viewer {
    ///     decoded: Option<Receiver<DecodedImage>>,
    ///     shown: Option<TextureHandle>,
    /// }
    ///
    /// impl Viewer {
    ///     fn open(&mut self, png: Vec<u8>, ctx: &mut Context) {
    ///         let (sender, receiver) = channel();
    ///         let proxy = ctx.proxy();
    ///         self.decoded = Some(receiver);
    ///         std::thread::spawn(move || match decode_png(&png, &DecodeLimits::default()) {
    ///             Ok(image) => {
    ///                 // Lỗi ở đây nghĩa là ứng dụng đã đóng.
    ///                 if sender.send(image).is_ok() {
    ///                     let _ = proxy.wake();
    ///                 }
    ///             }
    ///             Err(e) => eprintln!("không giải mã được: {e}"),
    ///         });
    ///     }
    /// }
    ///
    /// impl App for Viewer {
    ///     fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
    ///         match event {
    ///             PlatformEvent::Woken => {
    ///                 while let Some(image) = self.decoded.as_ref().and_then(|r| r.try_recv().ok()) {
    ///                     match ctx.create_texture(&image) {
    ///                         Ok(texture) => {
    ///                             if let Some(old) = self.shown.replace(texture) {
    ///                                 let _ = ctx.destroy_texture(old);
    ///                             }
    ///                         }
    ///                         Err(e) => eprintln!("không tạo được texture: {e}"),
    ///                     }
    ///                 }
    ///             }
    ///             PlatformEvent::TextureStatus { status: TextureStatus::Ready, .. } => ctx.request_redraw(),
    ///             _ => {}
    ///         }
    ///     }
    /// }
    /// ```
    pub fn wake(&self) -> Result<(), Error> {
        self.post(BIT_WAKE)
    }

    /// Yêu cầu một khung `RedrawRequested` từ luồng khác. Cùng quy tắc lỗi với [`Proxy::wake`].
    pub fn request_redraw(&self) -> Result<(), Error> {
        self.post(BIT_REDRAW)
    }

    /// Callback mất device của GPU: đánh thức vòng lặp để nó báo ứng dụng, không phát `Woken`. Vòng lặp đã đóng thì bỏ qua.
    pub(crate) fn device_lost(&self) {
        let _ = self.post(BIT_DEVICE_LOST);
    }

    /// Callback GPU xong (web): đánh thức vòng lặp để bộ vẽ rút tiến độ, không phát `Woken`; nhiều tín hiệu trước khi vòng
    /// lặp xử lý gộp thành một. Vòng lặp đã đóng thì bỏ qua.
    pub(crate) fn gpu_done(&self) {
        let _ = self.post(BIT_GPU_DONE);
    }

    /// Xin dừng ứng dụng và luôn đánh thức vòng lặp, kể cả khi còn yêu cầu khác đang chờ. Gọi lại vô hại. Cùng quy tắc lỗi
    /// với [`Proxy::wake`].
    #[cfg(any(test, target_arch = "wasm32"))]
    pub(crate) fn stop(&self) -> Result<(), Error> {
        let closed = || Error::EventLoop("closed".into());
        if self.shared.closed.load(Ordering::Acquire) {
            return Err(closed());
        }
        self.shared.stop.store(true, Ordering::Release);
        if !self.shared.waker.wake() {
            self.shared.closed.store(true, Ordering::Release);
            return Err(closed());
        }
        Ok(())
    }

    /// Đã có lời xin dừng; không bao giờ bị xoá.
    pub(crate) fn stop_requested(&self) -> bool {
        self.shared.stop.load(Ordering::Acquire)
    }

    /// Lấy và xoá các yêu cầu đang chờ (chỉ vòng lặp gọi).
    pub(crate) fn take(&self) -> Requests {
        let bits = self.shared.pending.swap(0, Ordering::AcqRel);
        Requests {
            woken: bits & BIT_WAKE != 0,
            redraw: bits & BIT_REDRAW != 0,
            device_lost: bits & BIT_DEVICE_LOST != 0,
            gpu_done: bits & BIT_GPU_DONE != 0,
        }
    }

    /// Đánh dấu vòng lặp đã đóng: mọi `wake` sau đó trả lỗi.
    pub(crate) fn close(&self) {
        self.shared.closed.store(true, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::{Clock, ManualClock};

    const MS: fn(u64) -> Duration = Duration::from_millis;

    #[test]
    fn cancelled_timers_do_not_grow_the_heap_without_bound() {
        let clock = ManualClock::new();
        let mut s = Scheduler::new();
        let keep = s.after(clock.now(), MS(10)).unwrap();
        let mut peak = 0;
        for i in 0..1_000_000u64 {
            let id = s.after(clock.now(), MS(1_000 + i % 7)).unwrap();
            assert!(s.cancel(id));
            peak = peak.max(s.heap_len());
        }
        assert_eq!(s.len(), 1);
        assert!(
            peak <= 4 * MAX_TIMERS.min(1024),
            "heap peaked at {peak} with 1 live timer"
        );
        // Hẹn còn sống vẫn bắn đúng.
        assert_eq!(s.take_due(clock.now() + MS(10)), vec![keep]);
    }

    #[test]
    fn fires_in_deadline_order() {
        let clock = ManualClock::new();
        let mut s = Scheduler::new();
        let late = s.after(clock.now(), MS(30)).unwrap();
        let early = s.after(clock.now(), MS(10)).unwrap();
        let mid = s.after(clock.now(), MS(20)).unwrap();
        clock.advance(MS(100));
        assert_eq!(s.take_due(clock.now()), vec![early, mid, late]);
    }

    #[test]
    fn never_fires_early() {
        let clock = ManualClock::new();
        let mut s = Scheduler::new();
        let id = s.after(clock.now(), MS(50)).unwrap();
        clock.advance(MS(49));
        assert!(s.take_due(clock.now()).is_empty());
        clock.advance(MS(1));
        assert_eq!(s.take_due(clock.now()), vec![id]);
    }

    #[test]
    fn cancel_before_deadline_does_not_fire() {
        let clock = ManualClock::new();
        let mut s = Scheduler::new();
        let id = s.after(clock.now(), MS(10)).unwrap();
        assert!(s.cancel(id));
        clock.advance(MS(100));
        assert!(s.take_due(clock.now()).is_empty());
        assert_eq!(s.next_deadline(), None);
    }

    #[test]
    fn cancel_after_fire_is_false() {
        let clock = ManualClock::new();
        let mut s = Scheduler::new();
        let id = s.after(clock.now(), MS(10)).unwrap();
        clock.advance(MS(10));
        assert_eq!(s.take_due(clock.now()), vec![id]);
        assert!(!s.cancel(id));
    }

    #[test]
    fn cancel_twice_and_unknown_id_are_false() {
        let clock = ManualClock::new();
        let mut s = Scheduler::new();
        let id = s.after(clock.now(), MS(10)).unwrap();
        assert!(s.cancel(id));
        assert!(!s.cancel(id));
        let mut other = Scheduler::new();
        for _ in 0..5 {
            other.after(clock.now(), MS(1)).unwrap();
        }
        let foreign = other.after(clock.now(), MS(1)).unwrap();
        assert!(!s.cancel(foreign));
    }

    #[test]
    fn same_deadline_fires_in_creation_order() {
        let clock = ManualClock::new();
        let mut s = Scheduler::new();
        let deadline = clock.now() + MS(10);
        let a = s.at(deadline).unwrap();
        let b = s.at(deadline).unwrap();
        let c = s.at(deadline).unwrap();
        clock.advance(MS(10));
        assert_eq!(s.take_due(clock.now()), vec![a, b, c]);
    }

    #[test]
    fn timer_scheduled_while_handling_due_timers_fires_later() {
        let clock = ManualClock::new();
        let mut s = Scheduler::new();
        let first = s.after(clock.now(), MS(10)).unwrap();
        clock.advance(MS(10));
        assert_eq!(s.take_due(clock.now()), vec![first]);
        // Hẹn trong lúc xử lý: không bắn ngay trong cùng lượt.
        let second = s.after(clock.now(), MS(10)).unwrap();
        assert!(s.take_due(clock.now()).is_empty());
        clock.advance(MS(10));
        assert_eq!(s.take_due(clock.now()), vec![second]);
    }

    #[test]
    fn after_zero_fires_exactly_once() {
        let clock = ManualClock::new();
        let mut s = Scheduler::new();
        let id = s.after(clock.now(), Duration::ZERO).unwrap();
        assert_eq!(s.take_due(clock.now()), vec![id]);
        assert!(s.take_due(clock.now()).is_empty());
        clock.advance(MS(1000));
        assert!(s.take_due(clock.now()).is_empty());
    }

    #[test]
    fn overflow_is_an_error_not_a_panic() {
        let clock = ManualClock::new();
        let mut s = Scheduler::new();
        assert!(matches!(
            s.after(clock.now(), Duration::MAX),
            Err(Error::Budget(_))
        ));
        assert!(s.is_empty());
    }

    #[test]
    fn next_deadline_skips_cancelled() {
        let clock = ManualClock::new();
        let mut s = Scheduler::new();
        let a = s.after(clock.now(), MS(10)).unwrap();
        let _b = s.after(clock.now(), MS(20)).unwrap();
        assert_eq!(s.next_deadline(), Some(clock.now() + MS(10)));
        s.cancel(a);
        assert_eq!(s.next_deadline(), Some(clock.now() + MS(20)));
    }

    #[test]
    fn pending_timer_count_is_capped() {
        let clock = ManualClock::new();
        let mut s = Scheduler::new();
        for _ in 0..MAX_TIMERS {
            s.after(clock.now(), MS(1)).unwrap();
        }
        assert!(matches!(s.after(clock.now(), MS(1)), Err(Error::Budget(_))));
        // Huỷ một hẹn thì có chỗ lại.
        let due = s.take_due(clock.now() + MS(1));
        assert_eq!(due.len(), MAX_TIMERS);
        assert!(s.after(clock.now(), MS(1)).is_ok());
    }

    // --- Timers ---

    #[test]
    fn timers_keep_their_kind_and_order() {
        let clock = ManualClock::new();
        let mut t = Timers::default();
        let r1 = t.after(clock.now(), MS(10), TimerKind::Redraw).unwrap();
        let r2 = t.after(clock.now(), MS(10), TimerKind::Redraw).unwrap();
        let n1 = t.after(clock.now(), MS(10), TimerKind::Notify).unwrap();
        let n2 = t.after(clock.now(), MS(20), TimerKind::Notify).unwrap();
        assert_eq!(t.take_due(clock.now()), []);
        clock.advance(MS(10));
        assert_eq!(t.take_due(clock.now()), [r1, r2, n1]);
        assert_eq!(t.fire(r1), Some(TimerKind::Redraw));
        assert_eq!(t.fire(n1), Some(TimerKind::Notify));
        clock.advance(MS(10));
        assert_eq!(t.take_due(clock.now()), [n2]);
    }

    /// Hẹn đã đến hạn mà chưa bắn vẫn huỷ được, đúng một lần; đã bắn thì không.
    #[test]
    fn a_due_timer_can_be_cancelled_until_it_fires() {
        let clock = ManualClock::new();
        let mut t = Timers::default();
        let a = t.after(clock.now(), MS(0), TimerKind::Notify).unwrap();
        let b = t.after(clock.now(), MS(0), TimerKind::Notify).unwrap();
        assert_eq!(t.take_due(clock.now()), [a, b]);
        assert_eq!(t.fire(a), Some(TimerKind::Notify));
        assert!(!t.cancel(a), "đã bắn");
        assert!(t.cancel(b));
        assert!(!t.cancel(b), "đã huỷ");
        assert_eq!(t.fire(b), None);
    }

    #[test]
    fn cancelled_redraw_timer_gives_no_frame() {
        let clock = ManualClock::new();
        let mut t = Timers::default();
        let id = t.after(clock.now(), MS(10), TimerKind::Redraw).unwrap();
        assert!(t.cancel(id));
        clock.advance(MS(10));
        assert_eq!(t.take_due(clock.now()), []);
        assert_eq!(t.next_deadline(), None);
    }

    // --- Proxy ---

    use std::sync::atomic::AtomicUsize;

    #[derive(Clone, Default)]
    struct CountingWaker {
        sent: Arc<AtomicUsize>,
        open: Arc<AtomicBool>,
    }
    impl CountingWaker {
        fn open() -> Self {
            let w = Self::default();
            w.open.store(true, Ordering::SeqCst);
            w
        }
    }
    impl Waker for CountingWaker {
        fn wake(&self) -> bool {
            if self.open.load(Ordering::SeqCst) {
                self.sent.fetch_add(1, Ordering::SeqCst);
                true
            } else {
                false
            }
        }
    }

    fn _assert_send_sync_clone<T: Send + Sync + Clone>() {}
    #[test]
    fn proxy_is_send_sync_clone() {
        _assert_send_sync_clone::<Proxy>();
    }

    #[test]
    fn thousand_wakes_from_eight_threads_coalesce_into_one() {
        let waker = CountingWaker::open();
        let proxy = Proxy::new(waker.clone());
        std::thread::scope(|scope| {
            for _ in 0..8 {
                let proxy = proxy.clone();
                scope.spawn(move || {
                    for _ in 0..125 {
                        proxy.wake().unwrap();
                    }
                });
            }
        });
        assert_eq!(waker.sent.load(Ordering::SeqCst), 1);
        assert_eq!(
            proxy.take(),
            Requests {
                woken: true,
                ..Requests::default()
            }
        );
        assert_eq!(proxy.take(), Requests::default());
        // Sau khi vòng lặp xử lý, wake tiếp theo gửi lại.
        proxy.wake().unwrap();
        assert_eq!(waker.sent.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn wake_and_redraw_share_one_notification() {
        let waker = CountingWaker::open();
        let proxy = Proxy::new(waker.clone());
        proxy.request_redraw().unwrap();
        proxy.wake().unwrap();
        assert_eq!(waker.sent.load(Ordering::SeqCst), 1);
        assert_eq!(
            proxy.take(),
            Requests {
                woken: true,
                redraw: true,
                ..Requests::default()
            }
        );
    }

    /// Q-P16 (web): callback GPU xong gộp thành một lời đánh thức, không phát `Woken`, không lẫn với bit khác; lấy rồi thì
    /// tín hiệu sau đánh thức lại; `close` bỏ mọi tín hiệu sau đó.
    #[test]
    fn proxy_maint_bit_coalesced() {
        let waker = CountingWaker::open();
        let proxy = Proxy::new(waker.clone());
        let sent = || waker.sent.load(Ordering::SeqCst);
        for _ in 0..3 {
            proxy.gpu_done();
        }
        assert_eq!(sent(), 1);
        proxy.device_lost();
        assert_eq!(sent(), 1);
        assert_eq!(
            proxy.take(),
            Requests {
                device_lost: true,
                gpu_done: true,
                ..Requests::default()
            }
        );
        assert_eq!(proxy.take(), Requests::default());
        proxy.gpu_done();
        assert_eq!(sent(), 2);
        assert!(proxy.take().gpu_done);
        proxy.close();
        proxy.gpu_done();
        assert_eq!(sent(), 2);
        assert_eq!(proxy.take(), Requests::default());
    }

    /// W-10: mất device đánh thức vòng lặp nhưng ứng dụng không nhận `Woken`; vòng lặp đã đóng thì không đánh thức.
    #[test]
    fn device_loss_wakes_the_loop_without_a_woken_event() {
        let waker = CountingWaker::open();
        let proxy = Proxy::new(waker.clone());
        proxy.device_lost();
        assert_eq!(waker.sent.load(Ordering::SeqCst), 1);
        assert_eq!(
            proxy.take(),
            Requests {
                device_lost: true,
                ..Requests::default()
            }
        );
        proxy.close();
        proxy.device_lost();
        assert_eq!(waker.sent.load(Ordering::SeqCst), 1);
    }

    /// Lúc chờ GPU `pending` không được lấy ra: lời xin dừng vẫn phải tới được vòng lặp.
    #[test]
    fn stop_wakes_the_loop_even_with_a_request_pending() {
        let waker = CountingWaker::open();
        let proxy = Proxy::new(waker.clone());
        proxy.wake().unwrap();
        assert!(!proxy.stop_requested());
        proxy.stop().unwrap();
        assert_eq!(waker.sent.load(Ordering::SeqCst), 2);
        assert!(proxy.stop_requested());
    }

    #[test]
    fn stop_keeps_the_other_requests() {
        let proxy = Proxy::new(CountingWaker::open());
        proxy.wake().unwrap();
        proxy.stop().unwrap();
        assert!(proxy.take().woken);
        assert!(proxy.stop_requested(), "`take` không xoá lời xin dừng");
    }

    #[test]
    fn stopping_a_closed_loop_is_an_error() {
        let waker = CountingWaker::open();
        let proxy = Proxy::new(waker.clone());
        proxy.close();
        assert_eq!(proxy.stop(), Err(Error::EventLoop("closed".into())));
        assert_eq!(waker.sent.load(Ordering::SeqCst), 0);
        let proxy = Proxy::new(CountingWaker::default()); // open = false
        assert_eq!(proxy.stop(), Err(Error::EventLoop("closed".into())));
        assert_eq!(proxy.wake(), Err(Error::EventLoop("closed".into())));
    }

    #[test]
    fn wake_after_close_is_err_not_panic() {
        let waker = CountingWaker::open();
        let proxy = Proxy::new(waker.clone());
        proxy.close();
        assert_eq!(proxy.wake(), Err(Error::EventLoop("closed".into())));
        assert_eq!(
            proxy.request_redraw(),
            Err(Error::EventLoop("closed".into()))
        );
        assert_eq!(waker.sent.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn wake_when_waker_reports_closed_is_err_and_sticks() {
        let proxy = Proxy::new(CountingWaker::default()); // open = false
        assert_eq!(proxy.wake(), Err(Error::EventLoop("closed".into())));
        assert_eq!(proxy.wake(), Err(Error::EventLoop("closed".into())));
    }
}
