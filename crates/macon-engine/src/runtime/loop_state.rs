//! Trạng thái vòng lặp (khi nào xin khung mới), lệnh của ứng dụng và hẹn giờ đến hạn. Không biết `winit`:
//! test bằng bộ đếm khung mà không cần cửa sổ.

use std::time::Duration;

use crate::display_list::DisplayList;
use crate::geometry::{Color, Rect};
use crate::memory::{MemoryLedger, MemoryPressure, MemoryProfile};
use crate::profile::{FrameAttemptOutcome, ProfileLevel};
use crate::resource::ResourceBudget;
use crate::runtime::clipboard::PendingWrite;
use crate::runtime::event::{PlatformEvent, RedrawMode};
use crate::runtime::input::CursorIcon;
use crate::runtime::scheduler::Timers;
use crate::runtime::window::WindowCommand;
use crate::time::Instant;

/// Thời gian cửa sổ phải ẩn (bị che hoặc thu nhỏ) LIÊN TỤC trước khi engine áp
/// `MemoryPressure::Hidden` (ADR 0017 Q8: GPU Layer về 0 khi cửa sổ "ẩn lâu"). Che thoáng qua (đổi
/// cửa sổ, Alt+Tab) ngắn hơn thì không thả cache. 30 giây là đề xuất của PM, CHƯA đo; chủ dự án có thể
/// đổi.
pub(crate) const HIDDEN_LONG: Duration = Duration::from_secs(30);

/// Trạng thái quyết định có yêu cầu khung tiếp theo hay không. Tách khỏi winit để test bằng bộ
/// đếm khung mà không cần cửa sổ.
#[derive(Debug, Default)]
pub(crate) struct LoopState {
    mode: RedrawMode,
    occluded: bool,
    /// Cửa sổ thu nhỏ (kích thước vật lý 0).
    minimized: bool,
    /// Hệ điều hành đang treo ứng dụng (Android, iOS); xem `set_suspended`.
    suspended: bool,
    /// Lúc cửa sổ bắt đầu ẩn liên tục (bị che, thu nhỏ hoặc treo); `None` khi đang hiện. Hiện lại thì huỷ
    /// đếm; chuyển giữa "bị che" và "thu nhỏ" mà không hiện lại thì vẫn tính từ lần ẩn đầu.
    hidden_since: Option<Instant>,
    /// Bề mặt đã lỗi liên tiếp quá `MAX_FRAME_RETRIES` lần: ngừng tự vẽ liên tục cho tới khi một
    /// sự kiện bên ngoài (resize, input...) gây ra khung mới và nó thành công.
    surface_stalled: bool,
    /// Có lời xin khung đến lúc cửa sổ ẩn (issue #229): xin winit khi cửa sổ hiện lại.
    redraw_deferred: bool,
    /// Đã xin winit một khung mà chưa lần thử khung nào phục vụ (issue #271). Cửa sổ ẩn lúc này thì lời xin thành
    /// `redraw_deferred`: winit có thể không giao nó, hoặc giao lúc khung không present được.
    redraw_in_flight: bool,
    /// Ứng dụng đã gọi `exit`; không bao giờ trở lại `false`.
    exited: bool,
}

/// Việc vòng lặp phải làm sau khi ứng dụng xử lý xong một sự kiện.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Outcome {
    pub(crate) request_redraw: bool,
    pub(crate) exit: bool,
}

impl LoopState {
    /// Áp lệnh của ứng dụng. `drawable`: cửa sổ có kích thước khác 0. `needs_redraw`: renderer
    /// yêu cầu vẽ lại (atlas glyph vừa xoá). Cửa sổ đang ẩn thì lời xin được giữ lại (xem `admit_redraw`).
    pub(crate) fn apply(
        &mut self,
        commands: &Commands,
        drawable: bool,
        needs_redraw: bool,
    ) -> Outcome {
        if let Some(mode) = commands.mode {
            self.mode = mode;
        }
        self.exited |= commands.exit;
        let continuous = self.wants_continuous_frame(drawable);
        let wanted = commands.redraw || needs_redraw || continuous;
        Outcome {
            request_redraw: !commands.exit && self.admit_redraw(wanted, drawable),
            exit: commands.exit,
        }
    }

    /// Có xin winit một khung bây giờ không. Cửa sổ thu nhỏ hoặc bị che thì khung không present nên không gì chặn nhịp: app
    /// xin khung ở mỗi `RedrawRequested` sẽ quay bận CPU (issue #229). Khi đó mọi lời xin gộp thành MỘT lời, giữ tới lúc hiện
    /// lại: lần gọi kế tiếp với cửa sổ vẽ được (sau `Resized`), hoặc `set_occluded(false)`.
    pub(crate) fn admit_redraw(&mut self, wanted: bool, drawable: bool) -> bool {
        let wanted = wanted || self.redraw_deferred;
        // `drawable` chưa đủ: cửa sổ `Custom` thu nhỏ trên Windows vẫn có cỡ khác 0.
        let visible = drawable && !self.occluded && !self.minimized && !self.suspended;
        self.redraw_deferred = wanted && !visible;
        self.redraw_in_flight |= wanted && visible;
        wanted && visible
    }

    /// Lần thử khung của một `RedrawRequested` vừa kết thúc với `outcome`. Gọi TRƯỚC `apply` của cùng sự kiện.
    /// Lần thử bị bỏ vì cửa sổ ẩn không phục vụ lời xin nào. Khi đó chỉ nhớ, KHÔNG xin lại: tin báo ẩn có thể chưa tới, xin
    /// ngay thì vòng lặp quay bận.
    pub(crate) fn frame_attempted(&mut self, outcome: FrameAttemptOutcome) {
        if outcome != FrameAttemptOutcome::SkippedHidden {
            self.redraw_in_flight = false;
        }
    }

    /// Ứng dụng đã gọi `exit` ở một sự kiện trước: không phát thêm sự kiện nào cho nó.
    pub(crate) fn has_exited(&self) -> bool {
        self.exited
    }

    pub(crate) fn is_continuous(&self) -> bool {
        self.mode == RedrawMode::Continuous
    }

    pub(crate) fn wants_continuous_frame(&self, drawable: bool) -> bool {
        self.mode == RedrawMode::Continuous
            && !self.occluded
            && !self.suspended
            && !self.surface_stalled
            && drawable
    }

    pub(crate) fn set_surface_stalled(&mut self, stalled: bool) {
        self.surface_stalled = stalled;
    }

    /// Cửa sổ đang bị che hoặc thu nhỏ.
    pub(crate) fn is_hidden(&self) -> bool {
        self.occluded || self.minimized
    }

    /// Ghi nhận cửa sổ bị che/hiện lại lúc `now`. Trả về `true` nếu cần xin một khung: đá lại vòng vẽ liên tục, hoặc trả
    /// lời xin đã giữ lúc ẩn (cửa sổ còn thu nhỏ hoặc ứng dụng còn bị treo thì giữ tiếp).
    pub(crate) fn set_occluded(&mut self, occluded: bool, now: Instant) -> bool {
        self.occluded = occluded;
        self.track_hidden(now);
        if occluded || self.suspended {
            return false;
        }
        let deferred = !self.minimized && std::mem::take(&mut self.redraw_deferred);
        let resume = deferred || self.mode == RedrawMode::Continuous;
        self.redraw_in_flight |= resume;
        resume
    }

    /// Ghi nhận cửa sổ thu nhỏ (kích thước 0) hay không, lúc `now`.
    pub(crate) fn set_minimized(&mut self, minimized: bool, now: Instant) {
        self.minimized = minimized;
        self.track_hidden(now);
    }

    /// Ghi nhận hệ điều hành treo ứng dụng (`true`) hoặc cho chạy lại (`false`) lúc `now`. Trả `true` nếu trạng thái đổi:
    /// winit có thể báo lặp. Đang treo thì không khung nào được xin, và thời gian treo tính là thời gian ẩn.
    pub(crate) fn set_suspended(&mut self, suspended: bool, now: Instant) -> bool {
        let changed = self.suspended != suspended;
        self.suspended = suspended;
        self.track_hidden(now);
        changed
    }

    pub(crate) fn is_suspended(&self) -> bool {
        self.suspended
    }

    fn track_hidden(&mut self, now: Instant) {
        if self.occluded || self.minimized || self.suspended {
            self.hidden_since.get_or_insert(now);
            self.redraw_deferred |= std::mem::take(&mut self.redraw_in_flight);
        } else {
            self.hidden_since = None;
        }
    }

    /// Mức áp lực bộ nhớ theo trạng thái hiển thị lúc `now`: ẩn liên tục ít nhất [`HIDDEN_LONG`] ⇒
    /// `Hidden` (ADR 0017 QĐ-12, Q8); chưa đủ, hoặc đang hiện ⇒ `Normal`.
    pub(crate) fn memory_pressure(&self, now: Instant) -> MemoryPressure {
        match self.hidden_since {
            Some(since) if now.saturating_duration_since(since) >= HIDDEN_LONG => {
                MemoryPressure::Hidden
            }
            _ => MemoryPressure::Normal,
        }
    }

    /// Lúc vòng lặp phải thức để áp `Hidden`, biết sổ đang ở mức `applied`: mốc "ẩn lâu" khi cửa sổ
    /// đang ẩn mà `Hidden` chưa được áp, KỂ CẢ khi mốc đã qua (ngủ tới một lúc đã qua là thức ngay).
    /// `None` khi đang hiện hoặc `Hidden` đã được áp. Không lọc theo `now`: "quá hạn mà chưa áp" không
    /// bao giờ đi kèm "không có lịch thức".
    pub(crate) fn hidden_wakeup(&self, applied: MemoryPressure) -> Option<Instant> {
        if applied == MemoryPressure::Hidden {
            return None;
        }
        // Tràn `Instant` (không xảy ra với 30 giây) thì mốc là "không bao giờ" như `memory_pressure`.
        self.hidden_since?.checked_add(HIDDEN_LONG)
    }

    /// Mốc chuông của luồng ngoài phải reo (Windows, lúc winit chạy vòng lặp riêng): sớm hơn giữa hẹn của app và
    /// `hidden_wakeup`. `None` khi app đã `exit`: không còn ai lấy hẹn ra, nên mốc quá hạn sẽ làm chuông reo mãi.
    pub(crate) fn alarm_deadline(
        &self,
        timer: Option<Instant>,
        applied: MemoryPressure,
    ) -> Option<Instant> {
        if self.exited {
            return None;
        }
        timer.into_iter().chain(self.hidden_wakeup(applied)).min()
    }

    /// Đồng bộ bộ hẹn giờ "ẩn lâu" với sổ lúc `now`. Mọi callback của vòng lặp chạm tới trạng thái
    /// hiển thị (`new_events`, sự kiện che/thu nhỏ, `about_to_wait`) gọi hàm này; `about_to_wait` dùng
    /// thêm `wake_at` để quyết định ngủ tới đâu.
    ///
    /// Bảng trạng thái (`t` là lúc bắt đầu ẩn liên tục, `H` = [`HIDDEN_LONG`]):
    ///
    /// | Trạng thái                  | `hidden_since` | Mức trong sổ | `wake_at` sau hàm này |
    /// |-----------------------------|----------------|--------------|-----------------------|
    /// | A. Đang hiện                | `None`         | `Normal`     | `None`                |
    /// | B. Ẩn từ `t`, chưa tới hạn  | `Some(t)`      | `Normal`     | `Some(t + H)`, > now  |
    /// | C. Ẩn, quá hạn, chưa áp     | `Some(t)`      | `Normal`     | (không còn: thành D)  |
    /// | D. Ẩn, đã áp `Hidden`       | `Some(t)`      | `Hidden`     | `None`                |
    /// | E. Vừa hiện lại sau khi áp  | `None`         | `Hidden`     | (không còn: thành A)  |
    ///
    /// Chuyển trạng thái:
    /// - A → B: bị che hoặc thu nhỏ (`t` = lúc đó).
    /// - B → B: đổi giữa "bị che" và "thu nhỏ" mà không hiện lại (`t` giữ nguyên).
    /// - B → A: hiện lại trước hạn; huỷ đếm, không phát gì.
    /// - B → C: thời gian trôi qua `t + H`, kể cả GIỮA hai callback (vd. sau `new_events`, trước
    ///   `about_to_wait`). C chỉ tồn tại giữa hai lần gọi hàm này.
    /// - C → D: lần gọi kế tiếp (bất kỳ callback nào, kể cả `about_to_wait`) áp `Hidden`, trả
    ///   `changed = Some(Hidden)`.
    /// - C → A: hiện lại trước lần gọi kế tiếp; `Hidden` chưa từng được áp nên không phát gì.
    /// - D → D: đổi giữa "bị che" và "thu nhỏ"; không phát lại.
    /// - D → E → A: hiện lại; lần gọi trong cùng callback áp `Normal`, trả `changed = Some(Normal)`.
    ///
    /// Bất biến: sau hàm này, nếu cửa sổ đang ẩn mà sổ chưa ở `Hidden` thì `wake_at` là `Some(t + H)`
    /// với `t + H > now`; vòng lặp ngủ theo `wake_at` luôn thức đúng mốc.
    pub(crate) fn sync_hidden(&self, memory: &mut MemoryLedger, now: Instant) -> HiddenSync {
        let changed = apply_pressure(memory, self.memory_pressure(now));
        HiddenSync {
            changed,
            wake_at: self.hidden_wakeup(memory.memory_pressure()),
        }
    }
}

/// Kết quả của [`LoopState::sync_hidden`].
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct HiddenSync {
    /// Mức áp lực mới nếu vừa đổi: người gọi cho cache của engine đuổi về dưới hạn mức mới rồi phát
    /// `PlatformEvent::MemoryPressure(level)`.
    pub(crate) changed: Option<MemoryPressure>,
    /// Lúc vòng lặp phải thức để áp `Hidden` (xem [`LoopState::hidden_wakeup`]).
    pub(crate) wake_at: Option<Instant>,
}

/// Áp mức áp lực `level` vào sổ. `Some(level)` nếu mức thật sự đổi: người gọi cho cache của engine
/// đuổi về dưới hạn mức mới rồi phát `PlatformEvent::MemoryPressure(level)`.
pub(crate) fn apply_pressure(
    memory: &mut MemoryLedger,
    level: MemoryPressure,
) -> Option<MemoryPressure> {
    (memory.memory_pressure() != level).then(|| {
        memory.set_memory_pressure(level);
        level
    })
}

/// Các lệnh ứng dụng ghi lại trong `App::event`.
#[derive(Debug, Default)]
pub(crate) struct Commands {
    pub(crate) redraw: bool,
    pub(crate) exit: bool,
    pub(crate) clear: Option<Color>,
    pub(crate) list: Option<DisplayList>,
    pub(crate) cursor: Option<CursorIcon>,
    pub(crate) mode: Option<RedrawMode>,
    pub(crate) ime_area: Option<Rect>,
    /// Bật/tắt IME theo lệnh `Context::set_ime_allowed` (lần gọi cuối thắng); `None` là không đổi.
    pub(crate) ime_allowed: Option<bool>,
    pub(crate) budget: Option<ResourceBudget>,
    /// Tiêu đề cửa sổ mới, đã lọc bằng `title::sanitize_title`.
    pub(crate) title: Option<String>,
    /// Hồ sơ bộ nhớ mới theo `Context::set_memory_profile` (lần gọi cuối thắng).
    pub(crate) memory_profile: Option<MemoryProfile>,
    /// Mức đo mới của profiler (`Context::set_profile_level`), áp từ lần thử khung kế tiếp.
    pub(crate) profile_level: Option<ProfileLevel>,
    /// Văn bản chờ ghi vào clipboard (`Context::set_clipboard_text`, lần gọi cuối thắng, đã kiểm độ dài).
    /// `Debug` không in nội dung.
    pub(crate) clipboard_write: Option<PendingWrite>,
    /// App đã gọi `Context::request_clipboard_text` trong sự kiện này.
    pub(crate) clipboard_read: bool,
    /// Lệnh cửa sổ (`Context::window_command`, lần gọi cuối thắng).
    pub(crate) window: Option<WindowCommand>,
}

/// Quyết định có vẽ khung theo lệnh của ứng dụng không, và chuẩn hoá lệnh. Trả về `true` nếu phải
/// vẽ khung này.
pub(crate) fn settle(is_redraw_event: bool, commands: &mut Commands) -> bool {
    let wants_draw = commands.clear.is_some() || commands.list.is_some();
    if wants_draw && !is_redraw_event {
        // Lệnh vẽ ngoài RedrawRequested: không present ở đây; hẹn một khung để vẽ đúng chỗ.
        commands.redraw = true;
        return false;
    }
    wants_draw
}

/// Lấy các hẹn đến hạn tại `now`: các `Timer(id)` cần phát và có cần một khung redraw không.
pub(crate) fn due_events(timers: &mut Timers, now: Instant) -> (Vec<PlatformEvent>, bool) {
    let due = timers.take_due(now);
    let events = due.notify.into_iter().map(PlatformEvent::Timer).collect();
    (events, due.redraw)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Treo chặn mọi lời xin khung, kể cả khi iOS báo hết che (`Occluded(false)`) TRƯỚC khi cho chạy lại; lời xin được giữ
    /// tới lúc chạy lại.
    #[test]
    fn a_suspended_loop_keeps_redraws_until_it_resumes() {
        let now = Instant::now();
        let mut state = LoopState::default();
        assert!(state.set_suspended(true, now));
        assert!(state.is_suspended());
        assert!(!state.admit_redraw(true, true));
        state.set_occluded(true, now);
        assert!(!state.set_occluded(false, now));
        assert!(state.set_suspended(false, now));
        assert!(!state.is_suspended());
        assert!(state.admit_redraw(false, true), "lời xin đã giữ bị mất");
    }

    #[test]
    fn a_suspended_loop_does_not_draw_continuously() {
        let now = Instant::now();
        let mut state = LoopState {
            mode: RedrawMode::Continuous,
            ..LoopState::default()
        };
        state.set_suspended(true, now);
        assert!(!state.wants_continuous_frame(true));
        assert!(!state.set_occluded(false, now));
        state.set_suspended(false, now);
        assert!(state.wants_continuous_frame(true));
    }

    /// winit: "gracefully handle redundant (i.e. back-to-back) Suspended or Resumed events".
    #[test]
    fn repeated_suspend_and_resume_change_nothing() {
        let now = Instant::now();
        let mut state = LoopState::default();
        assert!(!state.set_suspended(false, now));
        assert!(state.set_suspended(true, now));
        assert!(!state.set_suspended(true, now + HIDDEN_LONG));
        // Lần báo lặp không đếm lại thời gian ẩn từ đầu.
        assert_eq!(
            state.memory_pressure(now + HIDDEN_LONG),
            MemoryPressure::Hidden
        );
    }

    #[test]
    fn a_long_suspension_counts_as_hidden() {
        let now = Instant::now();
        let mut state = LoopState::default();
        state.set_suspended(true, now);
        assert_eq!(state.memory_pressure(now), MemoryPressure::Normal);
        let late = now + HIDDEN_LONG;
        assert_eq!(state.memory_pressure(late), MemoryPressure::Hidden);
        state.set_suspended(false, late);
        assert_eq!(state.memory_pressure(late), MemoryPressure::Normal);
    }
}
