//! Chỗ giữ bộ vẽ của cửa sổ, và việc thay nó khi GPU mất: thả bộ vẽ cũ TRƯỚC, tạo bộ vẽ mới SAU (D3D12 chỉ cho một device
//! mỗi card trong một tiến trình, và một cửa sổ chỉ nhận một swapchain).
//!
//! Lúc nào thử là việc của [`GpuRecovery`]; ở đây là thứ tự các bước và sự kiện tới ứng dụng. Bộ vẽ và vòng lặp đi qua hai
//! trait, nên thứ tự đó được test với bộ vẽ giả và đồng hồ ảo.

use crate::error::Error;
use crate::gpu::Renderer;
use crate::resource::{Handover, ResourceBudget, ResourceStats};
use crate::runtime::event::PlatformEvent;
use crate::runtime::frame::FrameOutcome;
use crate::runtime::gpu_recovery::GpuRecovery;
use crate::runtime::resources::{LostGpu, ResourceService, TextureTurns, texture_turn};
use crate::time::Instant;

/// Phần của bộ vẽ mà việc thay nó cần.
pub(super) trait WindowRenderer {
    /// Lý do bộ vẽ này không vẽ được nữa và phải được thay.
    fn broken(&self) -> Option<Error>;
    /// Kết quả mất device mà ứng dụng chưa được báo; chỉ trả `Some` một lần.
    fn take_loss_report(&mut self) -> Option<FrameOutcome>;
    fn handover(&self) -> Handover;
    fn take_over(&mut self, handover: &Handover);
    fn set_budget(&mut self, budget: ResourceBudget);
    fn stats(&self) -> ResourceStats;
    fn is_software(&self) -> bool;
    fn adapter_name(&self) -> &str;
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

    fn set_budget(&mut self, budget: ResourceBudget) {
        self.set_budget(budget);
    }

    fn stats(&self) -> ResourceStats {
        self.stats()
    }

    fn is_software(&self) -> bool {
        self.is_software()
    }

    fn adapter_name(&self) -> &str {
        self.adapter_name()
    }

    fn resources(&mut self) -> &mut (dyn ResourceService + 'static) {
        self.resources()
    }

    fn texture_turns(&mut self) -> &mut dyn TextureTurns {
        self.texture_turns()
    }
}

/// Bộ vẽ của cửa sổ, hoặc trạng thái chờ có lại nó.
pub(super) struct GpuSlot<R> {
    /// `None` từ lúc bộ vẽ cũ bị thả tới lúc có bộ vẽ mới.
    renderer: Option<R>,
    recovery: GpuRecovery,
    /// Phần chép sang bộ vẽ kế tiếp; chỉ có nghĩa khi `renderer` là `None`.
    handover: Handover,
    /// Bộ vẽ gần nhất chạy trên card phần mềm: khi đó không có card thật nào để chờ.
    software: bool,
    /// Nhận các lời gọi texture khi `renderer` là `None`; giữ lý do mất bộ vẽ gần nhất.
    lost: LostGpu,
}

impl<R: WindowRenderer> GpuSlot<R> {
    pub(super) fn new(renderer: R) -> Self {
        Self {
            software: renderer.is_software(),
            renderer: Some(renderer),
            recovery: GpuRecovery::default(),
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

    /// Lúc vòng lặp phải thức để thử tạo lại bộ vẽ.
    pub(super) fn next_attempt(&self) -> Option<Instant> {
        self.recovery.next_attempt()
    }

    /// Người dùng vừa quay lại cửa sổ: đã thôi tự thử thì thử thêm một lần.
    pub(super) fn nudge(&mut self, now: Instant) {
        self.recovery.nudge(now);
    }

    /// Thả bộ vẽ đã hỏng vì `reason`. `false`: không thử tạo lại.
    fn discard(&mut self, reason: String, now: Instant) -> bool {
        if let Some(renderer) = self.renderer.take() {
            self.handover = renderer.handover();
        }
        self.lost.reason = reason;
        self.recovery.lost(now)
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
    /// Tạo bộ vẽ mới cho cửa sổ. `accept_software`: chỉ còn card phần mềm cũng nhận.
    fn create(&mut self, accept_software: bool) -> Result<Self::Renderer, Error>;
    /// Phát một sự kiện; `true` nếu ứng dụng đã thoát.
    fn dispatch(&mut self, event: PlatformEvent) -> bool;
    fn request_frame(&mut self);
}

/// Thay bộ vẽ đã hỏng, và chạy lần thử tạo lại đã đến hẹn. Vòng lặp gọi nó giữa hai sự kiện, không trong `App::event`: nhờ
/// vậy tay cầm texture không đổi nghĩa giữa một lần xử lý sự kiện. Không có gì để làm thì trả về ngay.
pub(super) fn serve_gpu<H: GpuHost>(host: &mut H) {
    if host.exiting() {
        return;
    }
    let now = host.now();
    let Some(slot) = host.slot() else {
        return;
    };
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
        if !slot.discard(lost_text(&reason), now) {
            eprintln!("macon-engine: GPU lost too often, giving up: {reason}");
            host.dispatch(PlatformEvent::GpuUnavailable(reason));
            return;
        }
    }
    let Some(slot) = host.slot() else {
        return;
    };
    let Some(attempt) = slot.recovery.due(now) else {
        return;
    };
    let accept_software = slot.software || attempt.last;
    let created = host.create(accept_software);
    let now = host.now();
    let Some(slot) = host.slot() else {
        return;
    };
    let number = attempt.number;
    let reason = &slot.lost.reason;
    match created {
        Ok(mut renderer) => {
            eprintln!(
                "macon-engine: GPU restored on {} at attempt {number} after: {reason}",
                renderer.adapter_name()
            );
            renderer.take_over(&slot.handover);
            slot.software = renderer.is_software();
            slot.renderer = Some(renderer);
            slot.recovery.restored(now);
            if !host.dispatch(PlatformEvent::GpuRestored) {
                host.request_frame();
            }
        }
        Err(error) => {
            eprintln!(
                "macon-engine: GPU recovery attempt {number} failed ({error}) after: {reason}"
            );
            // Cấu hình không chạy được trên card này: thử lại cũng vậy, và không âm thầm hạ chất lượng.
            let permanent = matches!(error, Error::Unsupported(_));
            if slot.recovery.failed(permanent) {
                host.dispatch(PlatformEvent::GpuUnavailable(error));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::Duration;

    use super::*;
    use crate::graphics::texture::TextureStatus;
    use crate::runtime::resources::tests::{CpuTextures, pixel};
    use crate::time::{Clock, ManualClock};

    type Log = Rc<RefCell<Vec<String>>>;

    struct FakeRenderer {
        id: u32,
        lost: bool,
        /// Bề mặt hỏng hẳn mà device còn sống.
        surface_broken: bool,
        reported: bool,
        software: bool,
        budget: ResourceBudget,
        earlier: ResourceStats,
        textures: CpuTextures,
        log: Log,
    }

    impl Drop for FakeRenderer {
        fn drop(&mut self) {
            self.log.borrow_mut().push(format!("drop {}", self.id));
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

        fn is_software(&self) -> bool {
            self.software
        }

        fn adapter_name(&self) -> &str {
            "fake"
        }

        fn resources(&mut self) -> &mut (dyn ResourceService + 'static) {
            &mut self.textures
        }

        fn texture_turns(&mut self) -> &mut dyn TextureTurns {
            &mut self.textures
        }
    }

    /// Card mà lần tạo kế tiếp gặp.
    #[derive(Clone)]
    enum Card {
        Real,
        /// Chỉ thấy card phần mềm.
        Software,
        Fails(Error),
    }

    struct Host {
        slot: GpuSlot<FakeRenderer>,
        clock: ManualClock,
        card: Card,
        log: Log,
        created: u32,
        exit_on: &'static str,
        exited: bool,
    }

    impl Host {
        fn new(card: Card) -> Self {
            let log = Log::default();
            let mut host = Self {
                slot: GpuSlot::new(FakeRenderer {
                    id: 1,
                    lost: false,
                    surface_broken: false,
                    reported: false,
                    software: matches!(card, Card::Software),
                    budget: ResourceBudget::default(),
                    earlier: ResourceStats::default(),
                    textures: CpuTextures::new(),
                    log: Rc::clone(&log),
                }),
                clock: ManualClock::new(),
                card,
                log,
                created: 1,
                exit_on: "",
                exited: false,
            };
            serve_gpu(&mut host);
            assert_eq!(host.take(), [""; 0], "GPU còn sống thì không làm gì");
            host
        }

        fn lose(&mut self) {
            self.slot.renderer_mut().expect("có GPU").lost = true;
        }

        fn take(&self) -> Vec<String> {
            self.log.take()
        }

        /// Chạy vòng lặp `seconds` giây, thức mỗi 10 ms; trả nhật ký kèm mốc ms.
        fn run(&mut self, seconds: u64) -> Vec<String> {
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

        fn create(&mut self, accept_software: bool) -> Result<FakeRenderer, Error> {
            self.log.borrow_mut().push("create".into());
            let software = match self.card.clone() {
                Card::Real => false,
                Card::Software if accept_software => true,
                Card::Software => return Err(Error::NoAdapter("software only".into())),
                Card::Fails(error) => return Err(error),
            };
            self.created += 1;
            Ok(FakeRenderer {
                id: self.created,
                lost: false,
                surface_broken: false,
                reported: false,
                software,
                budget: ResourceBudget::default(),
                earlier: ResourceStats::default(),
                textures: CpuTextures::new(),
                log: Rc::clone(&self.log),
            })
        }

        fn dispatch(&mut self, event: PlatformEvent) -> bool {
            let name = match event {
                PlatformEvent::Frame(FrameOutcome::GpuError(Error::DeviceLost(_))) => "Frame",
                PlatformEvent::GpuRestored => "GpuRestored",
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
            self.exited |= name == self.exit_on;
            self.exited
        }

        fn request_frame(&mut self) {
            self.log.borrow_mut().push("frame".into());
        }
    }

    fn device_error() -> Card {
        Card::Fails(Error::Device("not ready".into()))
    }

    #[test]
    fn the_old_renderer_is_dropped_before_the_new_one_is_created() {
        let mut host = Host::new(Card::Real);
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
        let mut host = Host::new(Card::Real);
        host.lose();
        host.slot.renderer_mut().expect("có GPU").reported = true;
        serve_gpu(&mut host);
        assert_eq!(host.take(), ["drop 1", "create", "GpuRestored", "frame"]);
    }

    #[test]
    fn waiting_texture_results_arrive_before_the_store_goes_away() {
        let mut host = Host::new(Card::Real);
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

        let mut host = Host::new(Card::Real);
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
        host.card = Card::Real;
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
        host.card = Card::Real;
        assert_eq!(
            host.run(20),
            ["1000 create", "1000 GpuRestored", "1000 frame"],
            "lần thứ tư, 3 giây sau lúc mất"
        );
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
        host.card = Card::Real;
        host.slot.nudge(host.clock.now());
        assert_eq!(host.run(60), ["0 create", "0 GpuRestored", "0 frame"]);
    }

    #[test]
    fn a_software_card_replaces_a_real_one_only_at_the_last_attempt() {
        let mut host = Host::new(Card::Real);
        host.card = Card::Software;
        host.lose();
        let seen = host.run(20);
        assert_eq!(seen.iter().filter(|e| e.ends_with("create")).count(), 5);
        assert!(seen.contains(&"8000 GpuRestored".into()), "{seen:?}");
        // Từ đây cửa sổ chạy bằng card phần mềm: mất nữa thì không có card thật nào để chờ.
        host.lose();
        assert!(host.run(1).contains(&"0 GpuRestored".into()));
    }

    #[test]
    fn an_unsupported_configuration_is_not_retried() {
        let mut host = Host::new(Card::Fails(Error::Unsupported("4x".into())));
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
    }

    #[test]
    fn the_fourth_quick_loss_gives_up() {
        let mut host = Host::new(Card::Real);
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
        let mut host = Host::new(Card::Real);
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
        let mut host = Host::new(Card::Real);
        host.exit_on = "Frame";
        host.lose();
        assert_eq!(host.run(10), ["0 Frame"]);

        let mut host = Host::new(Card::Real);
        host.exit_on = "GpuRestored";
        host.lose();
        assert_eq!(
            host.run(10),
            ["0 Frame", "0 drop 1", "0 create", "0 GpuRestored"]
        );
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
        host.card = Card::Real;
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
}
