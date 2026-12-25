//! Dừng ứng dụng theo lời của trang (`stop_on_canvas`, issue #459). Chỉ web có lời đó; quyết định nằm ở đây, không biết trình duyệt,
//! để test được trên native.

use super::gpu_slot::{GpuHost, serve_gpu};

/// Việc của vòng lặp với lời xin dừng.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StopStep {
    Nothing,
    /// GPU đang được xin: đợi câu trả lời (có hạn, `ANSWER_LIMIT`). Bỏ ngang thì device tới muộn không ai huỷ, và lần chạy sau
    /// trên cùng canvas có thể bị nó cấu hình đè.
    WaitForGpu,
    /// Thoát vòng lặp. `tell_app`: ứng dụng đã nhận sự kiện nào đó nên nhận thêm `CloseRequested`, sự kiện cuối.
    Leave {
        tell_app: bool,
    },
}

/// `opening`: đang đợi trình duyệt trả lời yêu cầu GPU, cho bộ vẽ đầu tiên hay để thay bộ vẽ đã mất. `running`: ứng dụng đã nhận
/// sự kiện đầu tiên. `ended`: vòng lặp đang thoát.
fn stop_step(requested: bool, opening: bool, running: bool, ended: bool) -> StopStep {
    if !requested || ended {
        StopStep::Nothing
    } else if opening {
        StopStep::WaitForGpu
    } else {
        StopStep::Leave { tell_app: running }
    }
}

/// Vòng lặp nhìn từ việc dừng.
pub(super) trait StopHost {
    fn stop_requested(&self) -> bool;
    /// Xem [`stop_step`].
    fn opening(&self) -> bool;
    /// Xem [`stop_step`].
    fn running(&self) -> bool;
    /// Vòng lặp đang thoát.
    fn ended(&self) -> bool;
    /// Phát `CloseRequested`; từ đây ứng dụng không nhận gì nữa, dù nó có gọi `exit` hay không.
    fn tell_app(&mut self);
    /// Thoát vòng lặp.
    fn leave(&mut self);
}

/// Làm theo lời xin dừng, nếu có. Gọi giữa hai sự kiện, không trong `App::event`. Trả `true` nếu vừa cho vòng lặp thoát.
pub(super) fn serve_stop(host: &mut impl StopHost) -> bool {
    let step = stop_step(
        host.stop_requested(),
        host.opening(),
        host.running(),
        host.ended(),
    );
    let StopStep::Leave { tell_app } = step else {
        return false;
    };
    if tell_app {
        host.tell_app();
    }
    host.leave();
    true
}

/// Lượt của GPU ở cuối mỗi vòng, kèm lời xin dừng: TRƯỚC nó để không bắt đầu lần xin GPU mới cho ứng dụng sắp dừng, SAU nó vì câu
/// trả lời đang đợi có thể vừa tới.
pub(super) fn serve_turn<H: StopHost + GpuHost>(host: &mut H) {
    if !serve_stop(host) {
        serve_gpu(host);
        serve_stop(host);
    }
}

/// Phải làm gì với câu trả lời cho bộ vẽ đầu tiên.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Opened<R, E> {
    /// Chạy ứng dụng.
    Run(R),
    Failed(E),
    /// Trang đã xin dừng trong lúc đợi: thoát mà không báo `ready` hay `failed`, ứng dụng không nhận gì. Có bộ vẽ thì phải đóng nó.
    Stopped(Option<R>),
}

pub(super) fn opened<R, E>(stop_requested: bool, answer: Result<R, E>) -> Opened<R, E> {
    match answer {
        answer if stop_requested => Opened::Stopped(answer.ok()),
        Ok(renderer) => Opened::Run(renderer),
        Err(error) => Opened::Failed(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stop_waits_only_for_a_gpu_request() {
        use StopStep::{Leave, Nothing, WaitForGpu};
        for bits in 0..16_u8 {
            let [requested, opening, running, ended] = [1, 2, 4, 8].map(|bit| bits & bit != 0);
            let expected = match (requested, ended, opening) {
                (false, ..) | (_, true, _) => Nothing,
                (true, false, true) => WaitForGpu,
                (true, false, false) => Leave { tell_app: running },
            };
            let step = stop_step(requested, opening, running, ended);
            assert_eq!(step, expected, "{requested} {opening} {running} {ended}");
        }
    }

    /// Ca (a): xin dừng khi bộ vẽ đầu tiên còn đang được tạo. Không `ready`, không `failed` (kể cả khi hết hạn chờ).
    #[test]
    fn an_answer_after_a_stop_is_neither_ready_nor_failed() {
        assert_eq!(opened(true, Ok::<_, ()>(1)), Opened::Stopped(Some(1)));
        assert_eq!(opened(true, Err::<(), _>("30 s")), Opened::Stopped(None));
        assert_eq!(opened(false, Ok::<_, ()>(1)), Opened::Run(1));
        assert_eq!(opened(false, Err::<(), _>("30 s")), Opened::Failed("30 s"));
    }
}
