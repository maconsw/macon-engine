//! Chỗ giữ bộ vẽ của cửa sổ, và việc thay nó khi GPU mất: thả bộ vẽ cũ TRƯỚC, tạo bộ vẽ mới SAU (D3D12 chỉ cho một device
//! mỗi card trong một tiến trình, và một cửa sổ chỉ nhận một swapchain).
//!
//! Lúc nào thử là việc của [`GpuRecovery`]; ở đây là thứ tự các bước và sự kiện tới ứng dụng. Bộ vẽ và vòng lặp đi qua hai
//! trait, nên thứ tự đó được test với bộ vẽ giả và đồng hồ ảo.

use std::task::Poll;
use std::time::Duration;

use crate::error::Error;
use crate::gpu::{Card, CreateError, Released, Renderer};
use crate::resource::{Handover, ResourceBudget, ResourceStats};
use crate::runtime::event::PlatformEvent;
use crate::runtime::frame::FrameOutcome;
use crate::runtime::gpu_recovery::GpuRecovery;
use crate::runtime::resources::{LostGpu, ResourceService, TextureTurns, texture_turn};
use crate::time::Instant;

use super::release::Release;

/// Quá hạn này mà bộ vẽ cũ chưa thả xong thì coi như driver treo. Số tạm; dài vì vòng lặp vẫn chạy trong lúc chờ, và luồng thả có
/// thể phải xếp hàng sau một `OffscreenRenderer` đang giữ khoá GPU.
const RELEASE_LIMIT: Duration = Duration::from_secs(30);
/// Khoảng giữa hai lần hỏi việc thả đã xong chưa.
const RELEASE_POLL: Duration = Duration::from_millis(10);

/// Phần của bộ vẽ mà việc thay nó cần.
pub(super) trait WindowRenderer: Sized {
    /// Lý do bộ vẽ này không vẽ được nữa và phải được thay.
    fn broken(&self) -> Option<Error>;
    /// Kết quả mất device mà ứng dụng chưa được báo; chỉ trả `Some` một lần.
    fn take_loss_report(&mut self) -> Option<FrameOutcome>;
    fn handover(&self) -> Handover;
    fn take_over(&mut self, handover: &Handover);
    /// Bắt đầu thả bộ vẽ, giữ khoá GPU suốt lúc huỷ device.
    fn close(self) -> Release;
    /// Đóng ứng dụng phải gọi `close` thay vì để bộ vẽ bị huỷ cùng `GpuSlot`: native vì `close` thả nó ở luồng khác, web vì
    /// `Drop` ở đó không trả bộ nhớ GPU.
    fn closes_explicitly(&self) -> bool;
    /// Thả bề mặt; từ đây tới `restore_surface` không được vẽ.
    fn release_surface(&mut self);
    /// Tạo lại bề mặt đã thả, cỡ vật lý `size`. `Some`: không được, kết quả này phải tới ứng dụng.
    fn restore_surface(&mut self, size: (u32, u32)) -> Option<FrameOutcome>;
    fn set_budget(&mut self, budget: ResourceBudget);
    fn stats(&self) -> ResourceStats;
    fn card(&self) -> &Card;
    fn resources(&mut self) -> &mut (dyn ResourceService + 'static);
    fn texture_turns(&mut self) -> &mut dyn TextureTurns;
}

impl WindowRenderer for Renderer {
    fn broken(&self) -> Option<Error> {
        self.broken()
    }

    fn take_loss_report(&mut self) -> Option<FrameOutcome> {
        self.take_loss_report()
    }

    fn handover(&self) -> Handover {
        self.handover()
    }

    fn take_over(&mut self, handover: &Handover) {
        self.take_over(handover);
    }

    fn close(self) -> Release {
        let retired = self.retire();
        #[cfg(not(target_arch = "wasm32"))]
        if retired.may_leave_thread() {
            return Release::elsewhere(retired, |retired| retired.release());
        }
        Release::here(|| retired.release())
    }

    fn closes_explicitly(&self) -> bool {
        cfg!(target_arch = "wasm32") || self.may_leave_thread()
    }

    fn release_surface(&mut self) {
        self.release_surface();
    }

    fn restore_surface(&mut self, (width, height): (u32, u32)) -> Option<FrameOutcome> {
        self.restore_surface(width, height)
    }

    fn set_budget(&mut self, budget: ResourceBudget) {
        self.set_budget(budget);
    }

    fn stats(&self) -> ResourceStats {
        self.stats()
    }

    fn card(&self) -> &Card {
        self.card()
    }

    fn resources(&mut self) -> &mut (dyn ResourceService + 'static) {
        self.resources()
    }

    fn texture_turns(&mut self) -> &mut dyn TextureTurns {
        self.texture_turns()
    }
}

/// Nối `renderer` vừa tạo vào vòng lặp bằng `connect`. Hỏng thì bộ vẽ bị bỏ, và trên web (`web`) phải đóng nó: huỷ tại chỗ sẽ để
/// device sống tới lúc trình duyệt dọn rác.
pub(super) fn connected<R: WindowRenderer, E>(
    mut renderer: R,
    web: bool,
    connect: impl FnOnce(&mut R) -> Result<(), E>,
) -> Result<R, E> {
    match connect(&mut renderer) {
        Ok(()) => Ok(renderer),
        Err(error) => {
            if web {
                drop(renderer.close());
            }
            Err(error)
        }
    }
}

/// Bộ vẽ cũ đang được thả.
struct Releasing {
    release: Release,
    /// Lý do bỏ nó.
    reason: Error,
    since: Instant,
    /// Lúc hỏi lại.
    check_at: Instant,
}

/// Bộ vẽ của cửa sổ, hoặc trạng thái chờ có lại nó.
pub(super) struct GpuSlot<R> {
    /// `None` từ lúc bộ vẽ cũ bị thả tới lúc có bộ vẽ mới.
    renderer: Option<R>,
    /// Có thì chưa được tạo bộ vẽ mới.
    releasing: Option<Releasing>,
    recovery: GpuRecovery,
    /// Lần thử đang chờ GPU trả lời (chỉ web): `task_waker` của vòng lặp báo khi có tiến triển, không cần mốc thức.
    waiting: bool,
    /// Phần chép sang bộ vẽ kế tiếp; chỉ có nghĩa khi `renderer` là `None`.
    handover: Handover,
    /// Card của bộ vẽ gần nhất.
    card: Card,
    /// Nhận các lời gọi texture khi `renderer` là `None`; giữ lý do mất bộ vẽ gần nhất.
    lost: LostGpu,
}

impl<R: WindowRenderer> GpuSlot<R> {
    pub(super) fn new(renderer: R) -> Self {
        Self {
            card: renderer.card().clone(),
            renderer: Some(renderer),
            releasing: None,
            recovery: GpuRecovery::default(),
            waiting: false,
            handover: Handover::default(),
            lost: LostGpu::default(),
        }
    }

    pub(super) fn renderer(&self) -> Option<&R> {
        self.renderer.as_ref()
    }

    pub(super) fn renderer_mut(&mut self) -> Option<&mut R> {
        self.renderer.as_mut()
    }

    /// Bên nhận các lời gọi texture của `Context`.
    pub(super) fn resources(&mut self) -> &mut (dyn ResourceService + 'static) {
        match &mut self.renderer {
            Some(renderer) => renderer.resources(),
            None => &mut self.lost,
        }
    }

    /// Số liệu của bộ vẽ. Lúc chưa có GPU: bộ đếm giữ nguyên, số đang giữ là 0.
    pub(super) fn stats(&self) -> ResourceStats {
        match &self.renderer {
            Some(renderer) => renderer.stats(),
            None => ResourceStats::default().continuing(&self.handover.counters),
        }
    }

    /// Đặt ngân sách; lúc chưa có GPU thì bộ vẽ kế tiếp nhận nó.
    pub(super) fn set_budget(&mut self, budget: ResourceBudget) {
        match &mut self.renderer {
            Some(renderer) => renderer.set_budget(budget),
            None => self.handover.budget = budget,
        }
    }

    /// Lúc vòng lặp phải thức để hỏi việc thả bộ vẽ cũ, hoặc để thử tạo lại bộ vẽ; lần thử đang chờ thì không có (mốc của nó đã qua: vòng lặp sẽ quay bận).
    pub(super) fn next_attempt(&self) -> Option<Instant> {
        if self.waiting {
            return None;
        }
        if let Some(releasing) = &self.releasing {
            return (!self.recovery.is_suspended()).then_some(releasing.check_at);
        }
        self.recovery.next_attempt()
    }

    /// Người dùng vừa quay lại cửa sổ: đã thôi tự thử thì thử thêm một lần.
    pub(super) fn nudge(&mut self, now: Instant) {
        self.recovery.nudge(now);
    }

    /// Hệ điều hành treo ứng dụng: từ đây tới `resume` bộ vẽ không được thay (Android không còn cửa sổ gốc để tạo bề mặt).
    pub(super) fn suspend(&mut self, now: Instant) {
        self.recovery.suspend(now);
    }

    /// Ứng dụng chạy lại; người gọi gọi `serve_gpu` sau đó để thay bộ vẽ hỏng trong lúc treo.
    pub(super) fn resume(&mut self, now: Instant) {
        self.recovery.resume(now);
    }

    /// Ứng dụng đóng: ẩn cửa sổ bằng `hide`, rồi chờ luồng thả tối đa `limit` tính từ lúc nó bắt đầu. `Pending`: quá hạn.
    ///
    /// Bộ vẽ native phải thả trên luồng này (`closes_explicitly` là `false`) thì được để nguyên, và bị huỷ cùng `self`.
    pub(super) fn close(
        &mut self,
        now: Instant,
        limit: Duration,
        hide: impl FnOnce(),
    ) -> Poll<Released> {
        if let Some(releasing) = self.releasing.take() {
            hide();
            let waited = now.duration_since(releasing.since);
            return releasing.release.wait(limit.saturating_sub(waited));
        }
        match self.renderer.take_if(|r| r.closes_explicitly()) {
            Some(renderer) => {
                hide();
                renderer.close().wait(limit)
            }
            None => Poll::Ready(Ok(())),
        }
    }

    /// Bắt đầu thả bộ vẽ đã hỏng vì `reason`; `finish_release` cho biết kết quả.
    fn start_release(&mut self, reason: Error, now: Instant) {
        self.lost.reason = lost_text(&reason);
        if let Some(renderer) = self.renderer.take() {
            self.handover = renderer.handover();
            self.releasing = Some(Releasing {
                release: renderer.close(),
                reason,
                since: now,
                check_at: now,
            });
        }
    }

    /// Bộ vẽ cũ đã thả xong chưa (không có gì đang thả cũng là xong). `Err`: không thử tạo lại, vì lỗi này.
    ///
    /// Thả hỏng hoặc quá `RELEASE_LIMIT` thì device cũ có thể còn sống, nên không tạo device nào nữa (issue #311, ADR 0014 9.11.1).
    /// Không đỡ được: driver treo ở nền phải thả ngay trên luồng này (`Retired::may_leave_thread`), driver trả lỗi lạ đúng lúc thả
    /// dù vừa trả lời tốt (wgpu `abort()`), panic thứ hai trong cùng lần thả, và bản dựng `panic = "abort"`.
    fn finish_release(&mut self, now: Instant) -> Poll<Result<(), Error>> {
        let Some(mut releasing) = self.releasing.take() else {
            return Poll::Ready(Ok(()));
        };
        let why = match releasing.release.poll() {
            Poll::Ready(Ok(())) if self.recovery.lost(releasing.since) => {
                return Poll::Ready(Ok(()));
            }
            Poll::Ready(Ok(())) => return Poll::Ready(Err(releasing.reason)),
            Poll::Ready(Err(why)) => why,
            Poll::Pending if now.duration_since(releasing.since) >= RELEASE_LIMIT => {
                "the driver is not responding".into()
            }
            Poll::Pending => {
                releasing.check_at = now + RELEASE_POLL;
                self.releasing = Some(releasing);
                return Poll::Pending;
            }
        };
        self.recovery.abandon();
        Poll::Ready(Err(Error::Device(format!(
            "the lost GPU could not be released, restart the application ({}; {why})",
            releasing.reason
        ))))
    }
}

/// Lý do mất bộ vẽ, không kèm tên loại lỗi (`Error::DeviceLost` thêm lại nó).
fn lost_text(error: &Error) -> String {
    match error {
        Error::DeviceLost(reason) | Error::Surface(reason) => reason.clone(),
        other => other.to_string(),
    }
}

/// Phía vòng lặp của việc thay bộ vẽ.
pub(super) trait GpuHost {
    type Renderer: WindowRenderer;
    /// `None` khi chưa có cửa sổ.
    fn slot(&mut self) -> Option<&mut GpuSlot<Self::Renderer>>;
    fn now(&self) -> Instant;
    /// Ứng dụng đang thoát.
    fn exiting(&self) -> bool;
    /// Tạo bộ vẽ mới cho cửa sổ. `accept_software`: chỉ còn card phần mềm cũng nhận. `Pending` (chỉ web, nơi không được chặn
    /// luồng): việc tạo đang chạy, lần gọi sau hỏi lại chính nó.
    fn create(&mut self, accept_software: bool) -> Poll<Result<Self::Renderer, CreateError>>;
    /// Phát một sự kiện; `true` nếu ứng dụng đã thoát.
    fn dispatch(&mut self, event: PlatformEvent) -> bool;
    fn request_frame(&mut self);
    /// Một dòng nhật ký phục hồi GPU: ra console trên web (`stderr` không đi đâu cả), ra `stderr` nơi khác.
    fn log(&mut self, message: &str) {
        #[cfg(target_arch = "wasm32")]
        super::web::warn(message);
        #[cfg(not(target_arch = "wasm32"))]
        eprintln!("{message}");
    }
}

/// Thay bộ vẽ đã hỏng, và chạy lần thử tạo lại đã đến hẹn. Vòng lặp gọi nó giữa hai sự kiện, không trong `App::event`: nhờ
/// vậy tay cầm texture không đổi nghĩa giữa một lần xử lý sự kiện. Không có gì để làm, hoặc ứng dụng đang bị treo, thì trả về
/// ngay: bộ vẽ hỏng trong lúc treo được giữ tới lúc chạy lại.
pub(super) fn serve_gpu<H: GpuHost>(host: &mut H) {
    if host.exiting() {
        return;
    }
    let now = host.now();
    let Some(slot) = host.slot() else {
        return;
    };
    if slot.recovery.is_suspended() {
        return;
    }
    if let Some(renderer) = slot.renderer_mut() {
        let Some(reason) = renderer.broken() else {
            return;
        };
        if let Some(lost) = renderer.take_loss_report()
            && host.dispatch(PlatformEvent::Frame(lost))
        {
            return;
        }
        // Kết quả texture còn chờ phải tới ứng dụng trước khi kho texture bị thả cùng bộ vẽ.
        texture_turn(
            host,
            |host| Some(host.slot()?.renderer_mut()?.texture_turns()),
            H::dispatch,
        );
        if host.exiting() {
            return;
        }
        let Some(slot) = host.slot() else {
            return;
        };
        slot.start_release(reason, now);
    }
    let Some(slot) = host.slot() else {
        return;
    };
    match slot.finish_release(now) {
        Poll::Pending => return,
        Poll::Ready(Ok(())) => {}
        Poll::Ready(Err(error)) => {
            host.log(&format!("macon-engine: giving up on the lost GPU: {error}"));
            host.dispatch(PlatformEvent::GpuUnavailable(error));
            return;
        }
    }
    let Some(slot) = host.slot() else {
        return;
    };
    let Some(attempt) = slot.recovery.due(now) else {
        return;
    };
    // Vốn chạy bằng card phần mềm thì không có card thật nào để chờ.
    let accept_software = slot.card.software || attempt.last;
    let created = host.create(accept_software);
    let now = host.now();
    let Some(slot) = host.slot() else {
        return;
    };
    // Còn chờ thì lịch thử đứng yên: lần gọi sau thấy lại đúng lần thử này, kể cả sau khi bị treo rồi chạy lại.
    slot.waiting = created.is_pending();
    let Poll::Ready(created) = created else {
        return;
    };
    let number = attempt.number;
    let (reason, before) = (&slot.lost.reason, &slot.card);
    match created {
        Ok(mut renderer) => {
            let message = format!(
                "macon-engine: GPU restored on {} at attempt {number}, was {before}, after: {reason}",
                renderer.card()
            );
            renderer.take_over(&slot.handover);
            slot.card = renderer.card().clone();
            slot.renderer = Some(renderer);
            slot.recovery.restored(now);
            host.log(&message);
            if !host.dispatch(PlatformEvent::GpuRestored) {
                host.request_frame();
            }
        }
        Err(CreateError { error, card }) => {
            let tried = card.as_ref().map_or("no card".into(), Card::to_string);
            let message = format!(
                "macon-engine: GPU recovery attempt {number} failed on {tried} ({error}), was {before}, after: {reason}"
            );
            // Đúng card cũ mà không còn chạy được cấu hình này thì thử lại cũng vậy. Card khác thì card cũ có thể chỉ tạm vắng
            // mặt: thử tiếp. Không trường hợp nào âm thầm hạ chất lượng.
            let permanent = matches!(error, Error::Unsupported(_)) && card.as_ref() == Some(before);
            let give_up = slot.recovery.failed(permanent, now);
            host.log(&message);
            if give_up {
                host.dispatch(PlatformEvent::GpuUnavailable(error));
            }
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::mpsc::{Receiver, channel};

    use super::super::suspend::SuspendHost;
    use super::super::teardown::{StopHost, serve_turn};
    use super::*;
    use crate::geometry::Size;
    use crate::graphics::texture::TextureStatus;
    use crate::runtime::resources::tests::{CpuTextures, pixel};
    use crate::time::{Clock, ManualClock};

    type Log = Rc<RefCell<Vec<String>>>;

    pub(in crate::platform) struct FakeRenderer {
        id: u32,
        lost: bool,
        /// Bề mặt hỏng hẳn mà device còn sống.
        surface_broken: bool,
        /// `restore_surface` hỏng.
        pub(in crate::platform) restore_fails: bool,
        reported: bool,
        card: Card,
        budget: ResourceBudget,
        earlier: ResourceStats,
        textures: CpuTextures,
        /// Driver làm wgpu panic lúc thả.
        drop_panics: bool,
        /// Việc thả chạy ở luồng khác; kết quả tới ở đây.
        slow_release: Option<Receiver<Released>>,
        /// Nền phải thả trên luồng giao diện (OpenGL, Metal, Android).
        ui_thread_only: bool,
        /// Được thả qua `close`, tức là giữ khoá GPU.
        closed: bool,
        log: Log,
    }

    impl Drop for FakeRenderer {
        fn drop(&mut self) {
            let how = if self.closed { "drop" } else { "unlocked drop" };
            self.log.borrow_mut().push(format!("{how} {}", self.id));
            assert!(!self.drop_panics, "injected by a test");
        }
    }

    impl WindowRenderer for FakeRenderer {
        fn broken(&self) -> Option<Error> {
            let lost = self.lost.then(|| Error::DeviceLost("gone".into()));
            lost.or_else(|| self.surface_broken.then(|| Error::Surface("gone".into())))
        }

        fn take_loss_report(&mut self) -> Option<FrameOutcome> {
            (self.lost && !std::mem::replace(&mut self.reported, true))
                .then(|| FrameOutcome::GpuError(Error::DeviceLost("gone".into())))
        }

        fn handover(&self) -> Handover {
            Handover {
                budget: self.budget,
                counters: self.stats(),
            }
        }

        fn take_over(&mut self, handover: &Handover) {
            self.budget = handover.budget;
            self.earlier = handover.counters;
        }

        fn close(mut self) -> Release {
            self.closed = true;
            match self.slow_release.take() {
                Some(result) => {
                    drop(self);
                    Release::Running(result)
                }
                None => Release::here(|| {
                    drop(self);
                    Ok(())
                }),
            }
        }

        fn closes_explicitly(&self) -> bool {
            !self.ui_thread_only
        }

        fn release_surface(&mut self) {
            self.log.borrow_mut().push("release".into());
        }

        fn restore_surface(&mut self, (width, height): (u32, u32)) -> Option<FrameOutcome> {
            self.log
                .borrow_mut()
                .push(format!("restore {width}x{height}"));
            self.surface_broken = self.restore_fails;
            self.restore_fails
                .then(|| FrameOutcome::GpuError(Error::Surface("gone".into())))
        }

        fn set_budget(&mut self, budget: ResourceBudget) {
            self.budget = budget;
        }

        /// Mỗi bộ vẽ tạo 10 buffer và đang giữ 7 byte.
        fn stats(&self) -> ResourceStats {
            ResourceStats {
                buffers_created: 10,
                gpu_bytes_held: 7,
                ..ResourceStats::default()
            }
            .continuing(&self.earlier)
        }

        fn card(&self) -> &Card {
            &self.card
        }

        fn resources(&mut self) -> &mut (dyn ResourceService + 'static) {
            &mut self.textures
        }

        fn texture_turns(&mut self) -> &mut dyn TextureTurns {
            &mut self.textures
        }
    }

    /// Điều mà lần tạo kế tiếp gặp.
    #[derive(Clone)]
    pub(in crate::platform) enum Next {
        /// Card thật lúc mở cửa sổ.
        Real,
        /// Chỉ thấy card phần mềm.
        Software,
        Fails(Error),
        /// Hỏng sau khi đã chọn card này.
        FailsOn(&'static str, Error),
        /// GPU chưa trả lời (web).
        Waits,
    }

    fn card(name: &str) -> Card {
        Card {
            name: name.into(),
            backend: "fake".into(),
            bus: String::new(),
            software: name == "software",
        }
    }

    pub(in crate::platform) struct Host {
        pub(in crate::platform) slot: GpuSlot<FakeRenderer>,
        pub(in crate::platform) clock: ManualClock,
        pub(in crate::platform) next: Next,
        log: Log,
        created: u32,
        pub(in crate::platform) exit_on: &'static str,
        /// GPU mới mất ngay trong lúc ứng dụng nhận `GpuRestored`.
        kills_gpu: bool,
        exited: bool,
        messages: Vec<String>,
        suspended: bool,
        /// Có lần chạm đang dở.
        pub(in crate::platform) touching: bool,
        /// Các lúc hạn chờ GPU được đếm lại.
        pub(in crate::platform) wait_restarted: Vec<Instant>,
        /// Trang đã xin dừng.
        pub(in crate::platform) stop: bool,
    }

    impl Host {
        pub(in crate::platform) fn new(next: Next) -> Self {
            let log = Log::default();
            let mut host = Self {
                slot: GpuSlot::new(FakeRenderer {
                    id: 1,
                    lost: false,
                    surface_broken: false,
                    restore_fails: false,
                    reported: false,
                    card: card(if matches!(next, Next::Software) {
                        "software"
                    } else {
                        "real"
                    }),
                    budget: ResourceBudget::default(),
                    earlier: ResourceStats::default(),
                    textures: CpuTextures::new(),
                    drop_panics: false,
                    slow_release: None,
                    ui_thread_only: false,
                    closed: false,
                    log: Rc::clone(&log),
                }),
                clock: ManualClock::new(),
                next,
                log,
                created: 1,
                exit_on: "",
                kills_gpu: false,
                exited: false,
                messages: Vec::new(),
                suspended: false,
                touching: false,
                wait_restarted: Vec::new(),
                stop: false,
            };
            serve_gpu(&mut host);
            assert_eq!(host.take(), [""; 0], "GPU còn sống thì không làm gì");
            host
        }

        pub(in crate::platform) fn lose(&mut self) {
            self.slot.renderer_mut().expect("có GPU").lost = true;
        }

        pub(in crate::platform) fn take(&self) -> Vec<String> {
            self.log.take()
        }

        /// Chạy vòng lặp `seconds` giây, thức mỗi 10 ms; trả nhật ký kèm mốc ms.
        pub(in crate::platform) fn run(&mut self, seconds: u64) -> Vec<String> {
            let mut seen = Vec::new();
            for step in 0..seconds * 100 {
                serve_gpu(self);
                seen.extend(self.take().iter().map(|e| format!("{} {e}", step * 10)));
                self.clock.advance(Duration::from_millis(10));
            }
            seen
        }
    }

    impl GpuHost for Host {
        type Renderer = FakeRenderer;

        fn slot(&mut self) -> Option<&mut GpuSlot<FakeRenderer>> {
            Some(&mut self.slot)
        }

        fn now(&self) -> Instant {
            self.clock.now()
        }

        fn exiting(&self) -> bool {
            self.exited
        }

        fn create(&mut self, accept_software: bool) -> Poll<Result<FakeRenderer, CreateError>> {
            assert!(!self.slot.recovery.is_suspended(), "đang treo");
            self.log.borrow_mut().push("create".into());
            let card = match self.next.clone() {
                Next::Real => card("real"),
                Next::Software if accept_software => card("software"),
                Next::Software => {
                    return Poll::Ready(Err(Error::NoAdapter("software only".into()).into()));
                }
                Next::Fails(error) => return Poll::Ready(Err(error.into())),
                Next::Waits => return Poll::Pending,
                Next::FailsOn(name, error) => {
                    let card = Some(card(name));
                    return Poll::Ready(Err(CreateError { error, card }));
                }
            };
            self.created += 1;
            Poll::Ready(Ok(FakeRenderer {
                id: self.created,
                lost: false,
                surface_broken: false,
                restore_fails: false,
                reported: false,
                card,
                budget: ResourceBudget::default(),
                earlier: ResourceStats::default(),
                textures: CpuTextures::new(),
                drop_panics: false,
                slow_release: None,
                ui_thread_only: false,
                closed: false,
                log: Rc::clone(&self.log),
            }))
        }

        fn dispatch(&mut self, event: PlatformEvent) -> bool {
            let name = match event {
                PlatformEvent::Frame(FrameOutcome::GpuError(Error::DeviceLost(_))) => "Frame",
                PlatformEvent::Frame(FrameOutcome::GpuError(Error::Surface(_))) => "Frame(surface)",
                PlatformEvent::Resized { .. } => "Resized",
                PlatformEvent::PointerLeft => "Touch",
                PlatformEvent::GpuRestored => "GpuRestored",
                PlatformEvent::CloseRequested => "Close",
                PlatformEvent::TextureStatus { status, .. } => {
                    assert_ne!(status, TextureStatus::Pending);
                    "TextureStatus"
                }
                PlatformEvent::GpuUnavailable(Error::DeviceLost(_)) => "Unavailable(lost)",
                PlatformEvent::GpuUnavailable(Error::Surface(_)) => "Unavailable(surface)",
                PlatformEvent::GpuUnavailable(Error::Unsupported(_)) => "Unavailable(unsupported)",
                PlatformEvent::GpuUnavailable(Error::Device(_)) => "Unavailable(device)",
                other => panic!("sự kiện lạ: {other:?}"),
            };
            self.log.borrow_mut().push(name.into());
            if self.kills_gpu && name == "GpuRestored" {
                self.lose();
            }
            self.exited |= name == self.exit_on;
            self.exited
        }

        fn request_frame(&mut self) {
            self.log.borrow_mut().push("frame".into());
        }

        fn log(&mut self, message: &str) {
            self.messages.push(message.to_owned());
        }
    }

    impl StopHost for Host {
        fn stop_requested(&self) -> bool {
            self.stop
        }

        fn opening(&self) -> bool {
            self.slot.waiting
        }

        fn running(&self) -> bool {
            true
        }

        fn ended(&self) -> bool {
            self.exited
        }

        fn tell_app(&mut self) {
            self.dispatch(PlatformEvent::CloseRequested);
        }

        fn leave(&mut self) {
            self.exited = true;
        }
    }

    impl SuspendHost for Host {
        fn mark_suspended(&mut self, suspended: bool, _now: Instant) -> bool {
            std::mem::replace(&mut self.suspended, suspended) != suspended
        }

        /// Hai sự kiện, như `TouchPointer::cancel`.
        fn cancel_touch(&mut self) -> Vec<PlatformEvent> {
            let count = if std::mem::take(&mut self.touching) {
                2
            } else {
                0
            };
            vec![PlatformEvent::PointerLeft; count]
        }

        /// `create` ghi nhật ký; ở đây `create` chưa được gọi thì mới đúng thứ tự.
        fn restart_opening(&mut self, now: Instant) {
            assert!(!self.log.borrow().contains(&"create".into()));
            self.wait_restarted.push(now);
        }

        fn measure(&mut self, _now: Instant) -> Option<((u32, u32), PlatformEvent)> {
            let size = Size::new(8.0, 6.0);
            let scale_factor = 1.0;
            Some(((8, 6), PlatformEvent::Resized { size, scale_factor }))
        }

        fn update_pressure(&mut self, _now: Instant) {
            self.log.borrow_mut().push("pressure".into());
        }

        fn arm_alarm(&mut self) {
            self.log.borrow_mut().push("alarm".into());
        }
    }

    pub(in crate::platform) fn device_error() -> Next {
        Next::Fails(Error::Device("not ready".into()))
    }

    #[test]
    fn the_old_renderer_is_dropped_before_the_new_one_is_created() {
        let mut host = Host::new(Next::Real);
        host.lose();
        serve_gpu(&mut host);
        assert_eq!(
            host.take(),
            ["Frame", "drop 1", "create", "GpuRestored", "frame"]
        );
        serve_gpu(&mut host);
        assert_eq!(host.take(), [""; 0], "phục hồi xong thì yên");
    }

    #[test]
    fn a_loss_already_reported_by_a_frame_is_not_reported_again() {
        let mut host = Host::new(Next::Real);
        host.lose();
        host.slot.renderer_mut().expect("có GPU").reported = true;
        serve_gpu(&mut host);
        assert_eq!(host.take(), ["drop 1", "create", "GpuRestored", "frame"]);
    }

    #[test]
    fn waiting_texture_results_arrive_before_the_store_goes_away() {
        let mut host = Host::new(Next::Real);
        for _ in 0..2 {
            host.slot
                .resources()
                .create_texture(&pixel())
                .expect("created");
        }
        host.lose();
        serve_gpu(&mut host);
        assert_eq!(
            host.take(),
            [
                "Frame",
                "TextureStatus",
                "TextureStatus",
                "drop 1",
                "create",
                "GpuRestored",
                "frame"
            ]
        );

        let mut host = Host::new(Next::Real);
        for _ in 0..2 {
            host.slot
                .resources()
                .create_texture(&pixel())
                .expect("created");
        }
        host.exit_on = "TextureStatus";
        host.lose();
        serve_gpu(&mut host);
        assert_eq!(host.take(), ["Frame", "TextureStatus"], "đã thoát");
    }

    #[test]
    fn textures_are_lost_until_the_gpu_is_back() {
        let mut host = Host::new(device_error());
        host.lose();
        serve_gpu(&mut host);
        assert_eq!(
            host.slot.resources().create_texture(&pixel()),
            Err(Error::DeviceLost("gone".into()))
        );
        host.next = Next::Real;
        host.run(1);
        assert!(host.slot.resources().create_texture(&pixel()).is_ok());
    }

    #[test]
    fn failed_attempts_wait_for_their_time() {
        let mut host = Host::new(device_error());
        host.lose();
        assert_eq!(
            host.run(2),
            [
                "0 Frame",
                "0 drop 1",
                "0 create",
                "250 create",
                "1000 create"
            ]
        );
        host.next = Next::Real;
        assert_eq!(
            host.run(20),
            ["1000 create", "1000 GpuRestored", "1000 frame"],
            "lần thứ tư, 3 giây sau lúc mất"
        );
    }

    /// Web: GPU trả lời muộn. Trong lúc chờ không có mốc thức nào (mốc đã qua làm vòng lặp quay bận), không tính là hỏng, và
    /// bị treo thì không hỏi lại; có kết quả thì phục hồi hoặc sang lần thử kế tiếp như thường.
    #[test]
    fn an_attempt_that_waits_for_the_gpu_does_not_spin_or_fail() {
        for next in [Next::Real, device_error()] {
            let mut host = Host::new(Next::Waits);
            host.lose();
            serve_gpu(&mut host);
            assert_eq!(host.take(), ["Frame", "drop 1", "create"]);
            assert_eq!(host.slot.next_attempt(), None);

            host.slot.suspend(host.clock.now());
            assert_eq!(host.run(60), [""; 0], "đang treo");
            host.slot.resume(host.clock.now());
            assert_eq!(host.slot.next_attempt(), None);
            serve_gpu(&mut host);
            assert_eq!(host.take(), ["create"], "vẫn lần thử đó");

            let restored = matches!(next, Next::Real);
            host.next = next;
            serve_gpu(&mut host);
            if restored {
                assert_eq!(host.take(), ["create", "GpuRestored", "frame"]);
                assert_eq!(host.slot.next_attempt(), None);
            } else {
                assert_eq!(host.take(), ["create"]);
                let second = host.clock.now() + Duration::from_millis(250);
                assert_eq!(host.slot.next_attempt(), Some(second), "lần thứ hai");
            }
        }
    }

    /// Issue #349: lần thử hết hạn chờ 30 s không được làm các lần còn lại quá hạn rồi chạy dồn.
    #[test]
    fn retries_after_a_slow_attempt_keep_their_spacing() {
        let mut host = Host::new(Next::Waits);
        host.lose();
        serve_gpu(&mut host);
        assert_eq!(host.take(), ["Frame", "drop 1", "create"]);

        host.clock.advance(Duration::from_secs(30));
        host.next = device_error();
        serve_gpu(&mut host);
        assert_eq!(host.take(), ["create"], "lần thứ nhất hỏng");
        assert_eq!(
            host.run(20),
            [
                "250 create",
                "1000 create",
                "3000 create",
                "8000 create",
                "8000 Unavailable(device)"
            ]
        );
    }

    /// Trên web `stderr` không đi đâu: mọi dòng nhật ký phục hồi phải qua `GpuHost::log`.
    #[test]
    fn recovery_is_logged_through_the_host() {
        let mut host = Host::new(device_error());
        host.lose();
        serve_gpu(&mut host);
        host.next = Next::Real;
        host.run(1);
        let messages = host.messages.join("\n");
        assert_eq!(host.messages.len(), 2, "{messages}");
        assert!(
            host.messages[0].contains("GPU recovery attempt 1 failed"),
            "{messages}"
        );
        let restored = &host.messages[1];
        assert!(restored.contains("GPU restored on real ("), "{messages}");
        assert!(restored.contains(" at attempt 2,"), "{messages}");
    }

    #[test]
    fn giving_up_is_reported_once_and_focus_tries_once_more() {
        let mut host = Host::new(device_error());
        host.lose();
        let seen = host.run(60);
        assert_eq!(seen.iter().filter(|e| e.ends_with("create")).count(), 5);
        assert_eq!(
            seen[seen.len() - 2..],
            ["8000 create", "8000 Unavailable(device)"]
        );
        host.slot.nudge(host.clock.now());
        assert_eq!(host.run(60), ["0 create"]);
        host.next = Next::Real;
        host.slot.nudge(host.clock.now());
        assert_eq!(host.run(60), ["0 create", "0 GpuRestored", "0 frame"]);
    }

    #[test]
    fn a_software_card_replaces_a_real_one_only_at_the_last_attempt() {
        let mut host = Host::new(Next::Real);
        host.next = Next::Software;
        host.lose();
        let seen = host.run(20);
        assert_eq!(seen.iter().filter(|e| e.ends_with("create")).count(), 5);
        assert!(seen.contains(&"8000 GpuRestored".into()), "{seen:?}");
        // Từ đây cửa sổ chạy bằng card phần mềm: mất nữa thì không có card thật nào để chờ.
        host.lose();
        assert!(host.run(1).contains(&"0 GpuRestored".into()));
    }

    #[test]
    fn an_unsupported_configuration_stops_at_once_only_on_the_same_card() {
        let unsupported = |name| Next::FailsOn(name, Error::Unsupported("4x".into()));
        let mut host = Host::new(unsupported("real"));
        host.lose();
        assert_eq!(
            host.run(20),
            [
                "0 Frame",
                "0 drop 1",
                "0 create",
                "0 Unavailable(unsupported)"
            ]
        );

        // Card khác: card cũ có thể chỉ tạm vắng mặt.
        let mut host = Host::new(unsupported("other"));
        host.lose();
        host.run(1);
        host.next = Next::Real;
        assert!(
            host.run(1).contains(&"0 GpuRestored".into()),
            "ở giây thứ 1"
        );

        let mut host = Host::new(unsupported("other"));
        host.lose();
        let seen = host.run(20);
        assert_eq!(seen.iter().filter(|e| e.ends_with("create")).count(), 5);
        assert_eq!(
            seen.last().map(String::as_str),
            Some("8000 Unavailable(unsupported)")
        );
    }

    /// Ứng dụng nạp lại ảnh trong `GpuRestored` rồi lại làm GPU chết (vd. hết bộ nhớ): dừng, không lặp mãi.
    #[test]
    fn an_app_that_kills_every_new_gpu_is_stopped() {
        let mut host = Host::new(Next::Real);
        host.kills_gpu = true;
        host.lose();
        let seen = host.run(60);
        assert_eq!(
            seen.iter().filter(|e| e.ends_with("GpuRestored")).count(),
            3
        );
        assert!(
            seen.last()
                .is_some_and(|e| e.ends_with("Unavailable(lost)"))
        );
    }

    #[test]
    fn the_fourth_quick_loss_gives_up() {
        let mut host = Host::new(Next::Real);
        for _ in 0..3 {
            host.lose();
            assert!(host.run(1).contains(&"0 GpuRestored".into()));
        }
        host.lose();
        assert_eq!(host.run(60), ["0 Frame", "0 drop 4", "0 Unavailable(lost)"]);
    }

    /// Bề mặt hỏng hẳn đi cùng một đường, tính chung vào các giới hạn. Không có `Frame` mất device: khung hỏng đã tự báo.
    #[test]
    fn a_hopeless_surface_replaces_the_renderer_within_the_same_limits() {
        let mut host = Host::new(Next::Real);
        for _ in 0..3 {
            host.slot.renderer_mut().expect("có GPU").surface_broken = true;
            let seen = host.run(1);
            assert_eq!(seen[1..], ["0 create", "0 GpuRestored", "0 frame"]);
        }
        host.slot.renderer_mut().expect("có GPU").surface_broken = true;
        assert_eq!(host.run(60), ["0 drop 4", "0 Unavailable(surface)"]);
    }

    #[test]
    fn an_exiting_app_gets_no_new_gpu() {
        let mut host = Host::new(Next::Real);
        host.exit_on = "Frame";
        host.lose();
        assert_eq!(host.run(10), ["0 Frame"]);

        let mut host = Host::new(Next::Real);
        host.exit_on = "GpuRestored";
        host.lose();
        assert_eq!(
            host.run(10),
            ["0 Frame", "0 drop 1", "0 create", "0 GpuRestored"]
        );
    }

    /// GPU mất khi đang treo: không thử, không có mốc thức nào, và lần mất không bị quên.
    #[test]
    fn a_gpu_lost_while_suspended_is_replaced_after_resuming() {
        let mut host = Host::new(Next::Real);
        host.slot.suspend(host.clock.now());
        host.lose();
        assert_eq!(host.run(60), [""; 0]);
        assert_eq!(host.slot.next_attempt(), None);
        host.slot.resume(host.clock.now());
        assert_eq!(
            host.run(60),
            [
                "0 Frame",
                "0 drop 1",
                "0 create",
                "0 GpuRestored",
                "0 frame"
            ]
        );
    }

    /// `drain_proxy` có thể đã báo lần mất khi đang treo.
    #[test]
    fn a_loss_reported_while_suspended_is_not_reported_again() {
        let mut host = Host::new(Next::Real);
        host.slot.suspend(host.clock.now());
        host.lose();
        let renderer = host.slot.renderer_mut().expect("có GPU");
        assert!(renderer.take_loss_report().is_some());
        host.run(1);
        host.slot.resume(host.clock.now());
        assert_eq!(
            host.run(1),
            ["0 drop 1", "0 create", "0 GpuRestored", "0 frame"]
        );
    }

    /// Treo giữa hai lần thử: các lần còn lại giữ khoảng cách, không dồn vào lúc chạy lại; thôi thử chỉ báo một lần.
    #[test]
    fn a_suspension_does_not_use_up_the_attempts() {
        let mut host = Host::new(device_error());
        host.lose();
        assert_eq!(host.run(2).len(), 5, "ba lần thử, ở 0; 0,25; 1 giây");
        host.slot.suspend(host.clock.now());
        assert_eq!(host.slot.next_attempt(), None);
        assert_eq!(host.run(600), [""; 0]);
        host.slot.resume(host.clock.now());
        assert_eq!(
            host.run(60),
            ["1000 create", "6000 create", "6000 Unavailable(device)"]
        );
        // Đã thôi: mỗi lần chạy lại thử đúng một lần, hỏng thì không báo thêm.
        host.slot.suspend(host.clock.now());
        assert_eq!(host.run(60), [""; 0]);
        host.slot.resume(host.clock.now());
        assert_eq!(host.run(60), ["0 create"]);
        host.next = Next::Real;
        host.slot.suspend(host.clock.now());
        host.slot.resume(host.clock.now());
        assert_eq!(host.run(60), ["0 create", "0 GpuRestored", "0 frame"]);
    }

    /// wgpu có thể panic lúc thả bộ vẽ của một GPU đã mất (issue #311): cửa sổ và ứng dụng sống tiếp, được báo một lần, và không
    /// device nào được tạo nữa vì device cũ có thể còn sống.
    #[test]
    fn a_panic_while_dropping_the_old_renderer_gives_up_for_good() {
        let mut host = Host::new(Next::Real);
        host.slot.renderer_mut().expect("có GPU").drop_panics = true;
        host.lose();
        assert_eq!(
            host.run(60),
            ["0 Frame", "0 drop 1", "0 Unavailable(device)"]
        );
        // Qua `GpuHost::log`, để web cũng thấy.
        assert_eq!(host.messages.len(), 1, "{:?}", host.messages);
        assert!(host.messages[0].contains("giving up on the lost GPU"));
        assert!(matches!(
            host.slot.resources().create_texture(&pixel()),
            Err(Error::DeviceLost(_))
        ));
        host.slot.nudge(host.clock.now());
        assert_eq!(host.run(60), [""; 0], "focus không thử lại");
        host.slot.suspend(host.clock.now());
        host.slot.resume(host.clock.now());
        assert_eq!(host.run(60), [""; 0], "chạy lại cũng không");
    }

    /// Driver chậm lúc thả (issue #311): vòng lặp vẫn chạy và thức lại để hỏi, và bộ vẽ mới chỉ được tạo SAU khi thả xong.
    #[test]
    fn a_slow_release_delays_the_new_renderer_not_the_loop() {
        let mut host = Host::new(Next::Real);
        let (done, result) = channel();
        host.slot.renderer_mut().expect("có GPU").slow_release = Some(result);
        host.lose();
        assert_eq!(host.run(5), ["0 Frame", "0 drop 1"]);
        serve_gpu(&mut host);
        let poll = Some(host.clock.now() + RELEASE_POLL);
        assert_eq!(host.slot.next_attempt(), poll);
        host.slot.nudge(host.clock.now());
        assert_eq!(host.run(1), [""; 0], "focus không tạo sớm");
        host.slot.suspend(host.clock.now());
        assert_eq!(host.slot.next_attempt(), None);
        host.slot.resume(host.clock.now());
        done.send(Ok(())).expect("còn chờ");
        assert_eq!(host.run(1), ["0 create", "0 GpuRestored", "0 frame"]);
        assert_eq!(host.slot.next_attempt(), None);
    }

    /// Driver treo hẳn, hoặc bộ vẽ cũ bị để rò: báo một lần rồi thôi hẳn, kể cả khi việc thả xong muộn.
    #[test]
    fn a_release_that_hangs_or_fails_gives_up_for_good() {
        for fails in [false, true] {
            let mut host = Host::new(Next::Real);
            let (done, result) = channel();
            host.slot.renderer_mut().expect("có GPU").slow_release = Some(result);
            host.lose();
            assert_eq!(host.run(1), ["0 Frame", "0 drop 1"]);
            if fails {
                done.send(Err("leaked".into())).expect("còn chờ");
                assert_eq!(host.run(60), ["0 Unavailable(device)"]);
                assert!(host.messages[0].contains("leaked"), "{:?}", host.messages);
            } else {
                assert_eq!(host.run(60), ["29000 Unavailable(device)"]);
                assert!(done.send(Ok(())).is_err(), "không còn ai hỏi");
            }
            host.slot.nudge(host.clock.now());
            assert_eq!(host.run(60), [""; 0], "focus không thử lại");
            assert_eq!(host.slot.next_attempt(), None);
        }
    }

    #[test]
    fn budget_and_counters_survive_even_when_set_without_a_gpu() {
        let mut host = Host::new(device_error());
        let budget = |mib: u64| ResourceBudget::default().with_max_gpu_bytes(mib << 20);
        host.slot.set_budget(budget(5));
        host.lose();
        serve_gpu(&mut host);
        assert_eq!(host.slot.handover.budget, budget(5));
        let waiting = host.slot.stats();
        assert_eq!((waiting.buffers_created, waiting.gpu_bytes_held), (10, 0));
        host.slot.set_budget(budget(6));
        host.next = Next::Real;
        host.run(1);
        assert_eq!(host.slot.renderer().expect("đã phục hồi").budget, budget(6));
        let after = host.slot.stats();
        assert_eq!((after.buffers_created, after.gpu_bytes_held), (20, 7));
    }

    #[test]
    fn the_loop_wakes_exactly_for_the_next_attempt() {
        let mut host = Host::new(device_error());
        assert_eq!(host.slot.next_attempt(), None);
        host.lose();
        serve_gpu(&mut host);
        let next = host.slot.next_attempt();
        assert_eq!(next, Some(host.clock.now() + Duration::from_millis(250)));
    }

    /// Đóng ứng dụng như `Gfx::drop`; việc ẩn cửa sổ vào cùng nhật ký với việc thả.
    fn close(host: &mut Host, limit: Duration) -> Poll<Released> {
        let log = Rc::clone(&host.log);
        host.slot.close(host.clock.now(), limit, || {
            log.borrow_mut().push("hide".into());
        })
    }

    /// Đủ dài để không bao giờ hết khi có kết quả.
    const WIDE: Duration = Duration::from_secs(60);

    #[test]
    fn closing_hides_the_window_then_waits_for_the_release() {
        let mut host = Host::new(Next::Real);
        assert_eq!(close(&mut host, WIDE), Poll::Ready(Ok(())));
        assert_eq!(host.take(), ["hide", "drop 1"]);

        // Kết quả tới từ luồng khác sau khi việc chờ đã bắt đầu.
        let mut host = Host::new(Next::Real);
        let (done, result) = channel();
        host.slot.renderer_mut().expect("có GPU").slow_release = Some(result);
        let thread = std::thread::spawn(move || done.send(Err("refused".into())));
        assert_eq!(close(&mut host, WIDE), Poll::Ready(Err("refused".into())));
        thread.join().expect("luồng thả").expect("có người nhận");
    }

    #[test]
    fn closing_gives_up_on_a_release_that_hangs() {
        let mut host = Host::new(Next::Real);
        let (_stuck, result) = channel();
        host.slot.renderer_mut().expect("có GPU").slow_release = Some(result);
        assert_eq!(close(&mut host, Duration::from_millis(1)), Poll::Pending);
        assert_eq!(host.take(), ["hide", "drop 1"]);
    }

    /// GPU mất rồi ứng dụng đóng trong lúc bộ vẽ cũ còn kẹt: hạn tính từ lúc bắt đầu thả, không chờ thêm một hạn nữa.
    #[test]
    fn closing_counts_the_time_a_lost_gpu_was_already_stuck() {
        let mut host = Host::new(Next::Real);
        let (_stuck, result) = channel();
        host.slot.renderer_mut().expect("có GPU").slow_release = Some(result);
        host.lose();
        host.run(10);
        let start = std::time::Instant::now();
        assert_eq!(close(&mut host, Duration::from_secs(10)), Poll::Pending);
        assert!(start.elapsed() < Duration::from_secs(9), "đếm lại từ đầu");
        assert_eq!(host.take(), ["hide"]);
    }

    /// Nền phải thả trên luồng giao diện: `close` không chạm gì, bộ vẽ bị huỷ tại chỗ cùng `GpuSlot` như trước.
    #[test]
    fn closing_leaves_a_renderer_bound_to_the_ui_thread_alone() {
        let mut host = Host::new(Next::Real);
        host.slot.renderer_mut().expect("có GPU").ui_thread_only = true;
        assert_eq!(close(&mut host, WIDE), Poll::Ready(Ok(())));
        assert_eq!(host.take(), [""; 0]);
        let log = Rc::clone(&host.log);
        drop(host);
        assert_eq!(log.take(), ["unlocked drop 1"]);
    }

    /// Issue #459: bộ vẽ vừa tạo mà không nối được vào vòng lặp. Trên web nó phải qua `close`; native huỷ tại chỗ như trước.
    #[test]
    fn a_renderer_that_cannot_be_connected_is_closed_on_the_web() {
        for (web, dropped) in [(true, "drop 1"), (false, "unlocked drop 1")] {
            let mut host = Host::new(Next::Real);
            let renderer = host.slot.renderer.take().expect("có GPU");
            let renderer = connected(renderer, web, |_| Ok::<_, Error>(())).ok();
            assert_eq!(host.take(), [""; 0], "nối được thì giữ");
            let refused = connected(renderer.expect("đã nối"), web, |_| Err("budget"));
            assert_eq!(refused.err(), Some("budget"));
            assert_eq!(host.take(), [dropped]);
        }
    }

    /// Issue #459, ca (b): trang xin dừng trong lúc engine đang xin lại GPU. Phải đợi câu trả lời, nếu không device tới muộn sẽ
    /// không ai huỷ; có rồi thì ứng dụng nhận `CloseRequested` cuối cùng và bộ vẽ mới được đóng qua `close`.
    #[test]
    fn a_stop_during_recovery_waits_for_the_gpu_then_closes_it() {
        let mut host = Host::new(Next::Waits);
        host.lose();
        serve_turn(&mut host);
        assert_eq!(host.take(), ["Frame", "drop 1", "create"]);
        host.stop = true;
        for _ in 0..3 {
            serve_turn(&mut host);
            assert_eq!(host.take(), ["create"], "vẫn đợi, ứng dụng chưa biết");
        }
        host.next = Next::Real;
        serve_turn(&mut host);
        assert_eq!(host.take(), ["create", "GpuRestored", "frame", "Close"]);
        serve_turn(&mut host);
        assert_eq!(host.take(), [""; 0], "không gì sau `CloseRequested`");
        assert_eq!(close(&mut host, WIDE), Poll::Ready(Ok(())));
        assert_eq!(host.take(), ["hide", "drop 2"]);
    }

    /// Lần xin đó hỏng thì dừng ngay, không đợi tới lần thử sau.
    #[test]
    fn a_stop_during_recovery_leaves_when_the_attempt_fails() {
        let mut host = Host::new(Next::Waits);
        host.lose();
        serve_turn(&mut host);
        host.stop = true;
        host.next = device_error();
        host.take();
        serve_turn(&mut host);
        assert_eq!(host.take(), ["create", "Close"]);
        assert_eq!(host.run(60), [""; 0]);
    }

    /// Đang nghỉ giữa hai lần thử: không có gì để đợi, kể cả khi lần thử kế tiếp cũng vừa tới hạn.
    #[test]
    fn a_stop_between_two_attempts_leaves_at_once() {
        for waited in [10, 250] {
            let mut host = Host::new(device_error());
            host.lose();
            serve_turn(&mut host);
            assert_eq!(host.take(), ["Frame", "drop 1", "create"]);
            host.clock.advance(Duration::from_millis(waited));
            host.stop = true;
            serve_turn(&mut host);
            assert_eq!(host.take(), ["Close"], "sau {waited} ms");
        }
    }

    /// GPU còn sống: dừng trong cùng lượt, bộ vẽ đang dùng được đóng qua `close`.
    #[test]
    fn a_stop_with_a_live_gpu_closes_it() {
        let mut host = Host::new(Next::Real);
        host.stop = true;
        serve_turn(&mut host);
        assert_eq!(host.take(), ["Close"]);
        assert_eq!(close(&mut host, WIDE), Poll::Ready(Ok(())));
        assert_eq!(host.take(), ["hide", "drop 1"]);
    }
}
