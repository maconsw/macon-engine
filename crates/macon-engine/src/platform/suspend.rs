//! Hệ điều hành treo ứng dụng rồi cho chạy lại (Android, iOS): thứ tự các bước với bộ vẽ và sự kiện tới ứng dụng. Như
//! `gpu_slot`, vòng lặp đi qua một trait nên thứ tự đó được test không cần cửa sổ.

use super::dispatch_in_order;
use super::gpu_slot::{GpuHost, GpuSlot, WindowRenderer, serve_gpu};
use crate::runtime::event::PlatformEvent;
use crate::time::Instant;

/// Phía vòng lặp của việc treo và chạy lại.
pub(super) trait SuspendHost: GpuHost {
    /// Ghi nhận trạng thái treo. `false`: chưa có cửa sổ, hoặc trạng thái không đổi (winit có thể báo lặp).
    fn mark_suspended(&mut self, suspended: bool, now: Instant) -> bool;
    /// Bỏ lần chạm đang dở; trả các sự kiện phải phát cho ứng dụng.
    fn cancel_touch(&mut self) -> Vec<PlatformEvent>;
    /// Đếm lại hạn chờ của yêu cầu GPU đang chạy, nếu có (chỉ web): thời gian treo không tính.
    fn restart_opening(&mut self, now: Instant);
    /// Đọc lại cỡ vật lý của cửa sổ, kèm `Resized` tương ứng. `None` khi chưa có cửa sổ.
    fn measure(&mut self, now: Instant) -> Option<((u32, u32), PlatformEvent)>;
    /// Áp mức áp lực bộ nhớ theo trạng thái ẩn hiện mới.
    fn update_pressure(&mut self, now: Instant);
    fn arm_alarm(&mut self);
}

/// Ứng dụng bị treo. `drops_surface`: cửa sổ gốc bị huỷ ngay sau callback này (Android), nên bề mặt phải được thả ở đây, kể cả
/// khi ứng dụng vừa thoát.
pub(super) fn suspend<H: SuspendHost>(host: &mut H, drops_surface: bool) {
    let now = host.now();
    if !host.mark_suspended(true, now) {
        return;
    }
    // Không còn cửa sổ gốc để tạo bộ vẽ: lịch phục hồi GPU chờ tới `resume`.
    if let Some(slot) = host.slot() {
        slot.suspend(now);
    }
    // Lần chạm đang dở có thể không bao giờ có sự kiện nhấc ngón.
    let cancelled = host.cancel_touch();
    dispatch_in_order(cancelled, |event| host.dispatch(event));
    if drops_surface && let Some(renderer) = host.slot().and_then(GpuSlot::renderer_mut) {
        renderer.release_surface();
    }
    host.arm_alarm();
}

/// Ứng dụng chạy lại sau `suspend`: tạo lại bề mặt nếu đã thả, báo cỡ và hệ số tỉ lệ hiện tại (có thể đã đổi trong lúc treo mà
/// không có sự kiện nào), thay bộ vẽ nếu GPU mất trong lúc treo hoặc bề mặt không tạo lại được, rồi xin một khung. Không bị
/// treo trước đó thì không làm gì.
pub(super) fn resume<H: SuspendHost>(host: &mut H) {
    let now = host.now();
    if !host.mark_suspended(false, now) {
        return;
    }
    if let Some(slot) = host.slot() {
        slot.resume(now);
    }
    // TRƯỚC `serve_gpu`: hạn đã qua trong lúc treo sẽ làm lần thử đang chờ hỏng ngay.
    host.restart_opening(now);
    let Some((size, resized)) = host.measure(now) else {
        return;
    };
    let renderer = host.slot().and_then(GpuSlot::renderer_mut);
    let failed = renderer.and_then(|r| r.restore_surface(size));
    host.update_pressure(now);
    let events = [resized]
        .into_iter()
        .chain(failed.map(PlatformEvent::Frame));
    if !host.exiting() && !dispatch_in_order(events, |event| host.dispatch(event)) {
        // TRƯỚC khung: khung vẽ bằng bộ vẽ đã hỏng chỉ báo thêm lỗi.
        serve_gpu(host);
        if !host.exiting() {
            host.request_frame();
        }
    }
    host.arm_alarm();
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::super::gpu_slot::tests::{Host, Next, device_error};
    use super::super::opening::ANSWER_LIMIT;
    use super::*;
    use crate::time::Clock;

    /// Treo rồi chạy lại, một giây sau; trả nhật ký của lần chạy lại.
    fn away_and_back(host: &mut Host) -> Vec<String> {
        suspend(host, true);
        host.clock.advance(Duration::from_secs(1));
        host.take();
        resume(host);
        host.take()
    }

    #[test]
    fn suspending_ends_the_touch_then_drops_the_surface() {
        let mut host = Host::new(Next::Real);
        host.touching = true;
        suspend(&mut host, true);
        assert_eq!(host.take(), ["Touch", "Touch", "release", "alarm"]);
        suspend(&mut host, true);
        assert_eq!(host.take(), [""; 0], "báo lặp");

        // iOS giữ bề mặt.
        let mut host = Host::new(Next::Real);
        suspend(&mut host, false);
        assert_eq!(host.take(), ["alarm"]);
    }

    /// Android huỷ cửa sổ gốc ngay sau callback: bề mặt không được sống qua nó, kể cả khi ứng dụng thoát giữa chừng.
    #[test]
    fn the_surface_is_dropped_even_when_the_app_exits() {
        let mut host = Host::new(Next::Real);
        host.touching = true;
        host.exit_on = "Touch";
        suspend(&mut host, true);
        assert_eq!(host.take(), ["Touch", "release", "alarm"]);
    }

    #[test]
    fn resuming_restores_the_surface_and_reports_the_size_before_a_frame() {
        let mut host = Host::new(Next::Real);
        resume(&mut host);
        assert_eq!(host.take(), [""; 0], "không bị treo");
        assert_eq!(
            away_and_back(&mut host),
            ["restore 8x6", "pressure", "Resized", "frame", "alarm"]
        );
        resume(&mut host);
        assert_eq!(host.take(), [""; 0], "báo lặp");
    }

    #[test]
    fn a_gpu_lost_while_away_is_replaced_before_the_frame() {
        let mut host = Host::new(Next::Real);
        suspend(&mut host, true);
        host.lose();
        host.take();
        assert_eq!(host.run(60), [""; 0], "đang treo");
        resume(&mut host);
        let log = host.take();
        assert_eq!(
            log[2..],
            [
                "Resized",
                "Frame",
                "drop 1",
                "create",
                "GpuRestored",
                "frame",
                "frame",
                "alarm"
            ]
        );
    }

    /// Bề mặt không tạo lại được: ứng dụng được báo sau `Resized`, và cả bộ vẽ được thay.
    #[test]
    fn a_surface_that_cannot_come_back_replaces_the_renderer() {
        let mut host = Host::new(Next::Real);
        host.slot.renderer_mut().expect("có GPU").restore_fails = true;
        let log = away_and_back(&mut host);
        assert_eq!(
            log[2..6],
            ["Resized", "Frame(surface)", "drop 1", "create"],
            "{log:?}"
        );
    }

    #[test]
    fn an_app_that_exits_while_resuming_gets_nothing_more() {
        let mut host = Host::new(Next::Real);
        host.exit_on = "Resized";
        suspend(&mut host, true);
        host.lose();
        host.take();
        resume(&mut host);
        assert_eq!(host.take()[2..], ["Resized", "alarm"]);
    }

    /// Issue #316: chuyển ứng dụng qua lại nhanh, lần nào GPU cũng mất, thì lần nào quay lại cũng có GPU mới.
    #[test]
    fn quick_app_switching_never_uses_up_the_gpu() {
        let mut host = Host::new(Next::Real);
        for switch in 0..10 {
            suspend(&mut host, true);
            host.lose();
            host.clock.advance(Duration::from_secs(2));
            host.take();
            resume(&mut host);
            let log = host.take();
            assert!(log.contains(&"GpuRestored".into()), "{switch}: {log:?}");
        }
    }

    /// Web: trang bị treo giữa lúc chờ trình duyệt trả lời yêu cầu GPU. Chạy lại thì hỏi tiếp đúng lần thử đó; hết hạn chờ
    /// (`ANSWER_LIMIT`) thì nó hỏng như mọi lần khác và lịch thử đi tiếp.
    #[test]
    fn an_attempt_the_browser_never_answers_fails_only_after_the_return() {
        let mut host = Host::new(Next::Waits);
        host.lose();
        serve_gpu(&mut host);
        assert_eq!(
            away_and_back(&mut host),
            ["pressure", "Resized", "create", "frame", "alarm"]
        );
        assert_eq!(host.slot.next_attempt(), None, "vẫn đang chờ");
        let returned = host.clock.now();
        assert_eq!(host.wait_restarted, [returned], "hạn chờ đếm lại");
        resume(&mut host);
        assert_eq!(host.wait_restarted, [returned], "báo lặp");

        host.clock.advance(ANSWER_LIMIT);
        host.next = device_error();
        serve_gpu(&mut host);
        assert_eq!(host.take(), ["create"], "hỏng nhưng chưa thôi");
        let second = host.clock.now() + Duration::from_millis(250);
        assert_eq!(
            host.slot.next_attempt(),
            Some(second),
            "còn lần thử kế tiếp"
        );

        host.clock.advance(Duration::from_millis(250));
        host.next = Next::Real;
        serve_gpu(&mut host);
        assert_eq!(host.take(), ["create", "GpuRestored", "frame"]);
    }

    /// Issue #316: đã thôi thử thì một lần quay lại chỉ thử một lần, dù hệ điều hành báo cả chạy lại lẫn focus.
    #[test]
    fn one_return_after_giving_up_tries_once() {
        let mut host = Host::new(device_error());
        host.lose();
        host.run(20);
        let log = away_and_back(&mut host);
        assert_eq!(log.iter().filter(|e| *e == "create").count(), 1);
        host.slot.nudge(host.clock.now());
        assert_eq!(host.run(60), [""; 0], "focus của cùng lần quay lại");
        host.slot.nudge(host.clock.now());
        assert_eq!(host.run(1), ["0 create"], "lần quay lại khác");
    }
}
