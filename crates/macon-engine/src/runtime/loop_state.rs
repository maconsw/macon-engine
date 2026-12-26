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
use crate::runtime::scheduler::{TimerKind, Timers};
use crate::runtime::window::WindowCommand;
use crate::time::Instant;

/// Thời gian cửa sổ phải ẩn (bị che hoặc thu nhỏ) LIÊN TỤC trước khi engine áp
/// `MemoryPressure::Hidden` (ADR 0017 Q8: GPU Layer về 0 khi cửa sổ "ẩn lâu"). Che thoáng qua (đổi
/// cửa sổ, Alt+Tab) ngắn hơn thì không thả cache. 30 giây là đề xuất của PM, CHƯA đo; chủ dự án có thể
/// đổi.
pub(crate) const HIDDEN_LONG: Duration = Duration::from_secs(30);

/// Khoảng nghỉ sau một khung bị từ chối trước khi lấy ảnh của bề mặt. Khung đó không chờ vsync, nên lời xin khung không được
/// phục vụ ngay (issue #315). Khoảng nửa khung ở 60 Hz; chưa đo.
const REFUSED_PAUSE: Duration = Duration::from_millis(8);

/// Số lần gấp đôi tối đa của `REFUSED_PAUSE` khi khung cứ bị từ chối (issue #329): trần 128 ms, khoảng 8 lần thử mỗi giây.
/// Trần cũng là độ trễ thêm tối đa của khung đầu sau khi byte về; chưa đo.
const REFUSED_DOUBLINGS: u32 = 4;

/// Vì sao một khung bị từ chối trước khi vẽ: đích của nó không vừa ngân sách GPU.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// Chỉ thiếu byte của texture đã huỷ mà GPU chưa xong: engine tự vẽ lại.
    WaitsForGpu,
    /// Vẫn không vừa kể cả khi các byte đó về hết: chờ ứng dụng.
    ForGood,
}

/// Khoảng nghỉ sau `earlier` khoảng nghỉ liên tiếp trước nó.
fn refused_pause(earlier: u32) -> Duration {
    REFUSED_PAUSE * (1 << earlier.min(REFUSED_DOUBLINGS))
}

/// Lời xin khung bị giữ sau một khung bị từ chối, hoặc sau khi bề mặt không cấp ảnh hay khung hỏng nhiều lần liên tiếp.
#[derive(Debug, Clone, Copy)]
struct Held {
    until: Instant,
    /// Tới hạn thì xin một khung.
    wanted: bool,
}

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
    /// Khung cuối bị từ chối, hoặc bề mặt cứ không cấp ảnh hay khung cứ hỏng: giữ mọi lời xin khung tới hạn (xem `frame_refused`).
    held: Option<Held>,
    /// Chuỗi khung bị từ chối đang diễn ra: số lần liên tiếp tới giờ, cả hai loại. `None` khi khung cuối không bị từ chối.
    refused_waits: Option<u32>,
    /// Lần từ chối gần nhất là `ForGood`: thay đổi của ứng dụng kết thúc khoảng nghỉ.
    refused_for_good: bool,
    /// Số lần liên tiếp bề mặt không cấp ảnh (`Lost`, `Outdated`) hay khung `Failed` tới giờ. Khác 0 thì `held`, nếu có, là của chuỗi này.
    surface_failures: u32,
    /// Ngân sách ứng dụng đặt gần nhất và cỡ vật lý gần nhất của cửa sổ, để nhận ra thay đổi.
    budget: ResourceBudget,
    window_size: (u32, u32),
    /// Ứng dụng đã gọi `exit`; không bao giờ trở lại `false`.
    exited: bool,
    /// Trang đã xin dừng: sự kiện kế tiếp là sự kiện cuối, coi như ứng dụng gọi `exit` ở đó.
    leaving: bool,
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
    /// lại: lần gọi kế tiếp với cửa sổ vẽ được (sau `Resized`), hoặc `set_occluded(false)`. Khung cuối bị từ chối thì lời xin
    /// chờ tới hạn của `frame_refused`.
    pub(crate) fn admit_redraw(&mut self, wanted: bool, drawable: bool) -> bool {
        if let Some(held) = &mut self.held {
            held.wanted |= wanted;
            return false;
        }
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

    /// Lần thử khung vừa vẽ có bị từ chối không. Gọi TRƯỚC `apply` của cùng sự kiện. Bị từ chối thì mọi lời xin khung chờ
    /// `REFUSED_PAUSE`, gấp đôi sau mỗi lần từ chối liên tiếp, tới trần (issue #329). Chỉ chờ GPU trả byte thì engine tự xin
    /// khung kế tiếp, kể cả ở `OnDemand` (issue #315). Lần thử bị bỏ vì cửa sổ ẩn không đổi gì: khung đang chờ vẫn chờ.
    ///
    /// Trả `false` nếu không báo kết quả khung cho ứng dụng: engine đang tự thử lại một khung đã báo (issue #329). `ForGood`
    /// thì luôn báo: khung kế tiếp chỉ có khi ứng dụng xin, và nó có thể thả dần tài nguyên sau mỗi lần báo. Thay đổi của
    /// ứng dụng kết thúc khoảng nghỉ của nó (`app_released`, `set_window_size`).
    ///
    /// Bề mặt không cấp ảnh (`Lost`, `Outdated`) hay khung `Failed` cũng không chặn nhịp (issue #395). Lần thử lại đầu tiên
    /// vẫn ngay, vì bề mặt vừa được tạo hoặc cấu hình lại; từ lần hỏng thứ hai liên tiếp thì nghỉ theo cùng nhịp trên, và
    /// vẫn báo như thường.
    #[must_use]
    pub(crate) fn frame_refused(
        &mut self,
        refusal: Option<Refusal>,
        attempt: FrameAttemptOutcome,
        now: Instant,
    ) -> bool {
        let Some(refusal) = refusal else {
            if attempt != FrameAttemptOutcome::SkippedHidden {
                self.held = None;
                self.refused_waits = None;
                self.refused_for_good = false;
                self.note_surface(attempt, now);
            }
            return true;
        };
        let wanted = refusal == Refusal::WaitsForGpu;
        let told = !wanted || self.refused_waits.is_none();
        let waits = self.refused_waits.unwrap_or(0);
        self.refused_waits = Some(waits.saturating_add(1));
        self.refused_for_good = !wanted;
        self.surface_failures = 0;
        self.held = Some(Held {
            until: now + refused_pause(waits),
            wanted,
        });
        told
    }

    /// Lần thử không bị từ chối vì ngân sách: đếm chuỗi bề mặt không cấp ảnh hay khung `Failed` (cấu hình lại bề mặt lỗi
    /// cũng là `Failed`), và giữ lời xin khung từ lần thứ hai.
    fn note_surface(&mut self, attempt: FrameAttemptOutcome, now: Instant) {
        use FrameAttemptOutcome::{Failed, SurfaceLost, SurfaceOutdated};
        if !matches!(attempt, SurfaceLost | SurfaceOutdated | Failed) {
            self.surface_failures = 0;
            return;
        }
        if let Some(earlier) = self.surface_failures.checked_sub(1) {
            self.held = Some(Held {
                until: now + refused_pause(earlier),
                wanted: false,
            });
        }
        self.surface_failures = self.surface_failures.saturating_add(1);
    }

    /// Lệnh của một sự kiện: huỷ được texture hoặc đổi ngân sách thì khung bị từ chối hẳn có thể đã vừa. Gọi TRƯỚC lần
    /// thử khung của cùng sự kiện.
    pub(crate) fn app_released(&mut self, commands: &Commands) {
        let budget = commands.budget.unwrap_or(self.budget);
        if commands.freed || budget != self.budget {
            self.end_for_good_pause();
        }
        self.budget = budget;
    }

    /// Cỡ vật lý mới của cửa sổ; khác cỡ cũ thì khung bị từ chối hẳn có thể đã vừa, và bề mặt sắp được cấu hình lại.
    pub(crate) fn set_window_size(&mut self, size: (u32, u32)) {
        if size != self.window_size {
            self.window_size = size;
            self.end_for_good_pause();
            self.surface_renewed();
        }
    }

    /// Bỏ hạn đang giữ của khung bị từ chối hẳn và đưa khoảng nghỉ về ngắn nhất. Khung đó đã báo, nên lần chờ GPU theo
    /// sau vẫn không báo thêm.
    fn end_for_good_pause(&mut self) {
        if !std::mem::take(&mut self.refused_for_good) {
            return;
        }
        self.refused_waits = Some(0);
        self.release_held();
    }

    /// Bỏ hạn đang giữ; lời xin đang chờ được `admit_redraw` kế tiếp phục vụ.
    fn release_held(&mut self) {
        if let Some(held) = self.held.take() {
            self.redraw_deferred |= held.wanted;
        }
    }

    /// Bề mặt vừa được làm mới từ bên ngoài một lần thử khung: bộ vẽ được thay, ứng dụng chạy lại sau khi bị treo, hoặc cửa sổ
    /// đổi cỡ. Chuỗi bề mặt không cấp ảnh bắt đầu lại từ đầu. Việc tạo lại NGAY TRONG một lần thử hỏng không tính: `Lost` kéo dài
    /// thì lần nào cũng tạo lại được, tính nó là mất khoảng nghỉ.
    pub(crate) fn surface_renewed(&mut self) {
        if std::mem::take(&mut self.surface_failures) > 0 {
            self.release_held();
        }
    }

    /// Lúc vòng lặp phải thức để gọi `take_held_redraw`.
    pub(crate) fn held_until(&self) -> Option<Instant> {
        self.held.map(|held| held.until)
    }

    /// Hết hạn giữ thì bỏ nó; `true` nếu phải xin một khung (qua `admit_redraw`: cửa sổ có thể đã ẩn).
    pub(crate) fn take_held_redraw(&mut self, now: Instant) -> bool {
        self.held
            .take_if(|held| held.until <= now)
            .is_some_and(|held| held.wanted)
    }

    /// Sự kiện sắp phát là sự kiện cuối của ứng dụng, dù nó có gọi `exit` hay không.
    pub(crate) fn leave(&mut self) {
        self.leaving = true;
    }

    /// Xem [`LoopState::leave`].
    pub(crate) fn is_leaving(&self) -> bool {
        self.leaving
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
        if changed && !suspended {
            self.surface_renewed();
        }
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

    /// Mốc chuông của luồng ngoài phải reo (Windows, lúc winit chạy vòng lặp riêng): sớm nhất giữa hẹn của app,
    /// `held_until` và `hidden_wakeup`. `None` khi app đã `exit`: không còn ai lấy hẹn ra, nên mốc quá hạn sẽ làm chuông reo mãi.
    pub(crate) fn alarm_deadline(
        &self,
        timer: Option<Instant>,
        applied: MemoryPressure,
    ) -> Option<Instant> {
        if self.exited {
            return None;
        }
        let hidden = self.hidden_wakeup(applied);
        timer
            .into_iter()
            .chain(self.held_until())
            .chain(hidden)
            .min()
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
    /// App đã huỷ được ít nhất một texture trong sự kiện này.
    pub(crate) freed: bool,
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
    /// App đã gọi `Context::request_clipboard_files` trong sự kiện này.
    pub(crate) clipboard_files: bool,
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

/// Bắn lần lượt các hẹn đến hạn tại `now`: hẹn "báo" thành `Timer(id)` qua `dispatch`, mọi hẹn redraw gộp thành một khung.
/// Ứng dụng huỷ được hẹn chưa tới lượt, như ở headless; hẹn nó đặt trong lúc phát chờ lượt sau, nên vòng lặp luôn dừng.
/// `dispatch` trả `true` khi ứng dụng đã thoát: không phát gì nữa và trả `None`. Ngược lại trả "có cần một khung không".
pub(crate) fn fire_due<T>(
    target: &mut T,
    timers: impl Fn(&mut T) -> &mut Timers,
    now: Instant,
    mut dispatch: impl FnMut(&mut T, PlatformEvent) -> bool,
) -> Option<bool> {
    let mut redraw = false;
    let mut exited = false;
    for id in timers(target).take_due(now) {
        // Sau `exit` vẫn bắn phần còn lại (không phát) để bảng hẹn không giữ hẹn đã ra khỏi hàng đợi.
        match timers(target).fire(id) {
            Some(TimerKind::Redraw) => redraw = true,
            Some(TimerKind::Notify) if !exited => {
                exited = dispatch(target, PlatformEvent::Timer(id));
            }
            _ => {}
        }
    }
    (!exited).then_some(redraw)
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

    /// Một khung bị từ chối lúc `now`; trả (khoảng nghỉ, có báo ứng dụng không).
    fn refuse(state: &mut LoopState, refusal: Refusal, now: Instant) -> (Duration, bool) {
        let told = state.frame_refused(Some(refusal), FrameAttemptOutcome::Failed, now);
        let due = state.held_until().expect("requests are held");
        (due - now, told)
    }

    /// Issue #329: GPU chưa trả byte thì khoảng nghỉ gấp đôi tới trần, engine vẫn thử tiếp, và ứng dụng chỉ nghe một lần. Khung
    /// vẽ được thì bắt đầu lại từ đầu.
    #[test]
    fn a_long_wait_for_the_gpu_backs_off_and_is_told_once() {
        let mut now = Instant::now();
        let mut state = LoopState::default();
        for _ in 0..2 {
            let mut pauses = Vec::new();
            for attempt in 0..100 {
                let (pause, told) = refuse(&mut state, Refusal::WaitsForGpu, now);
                assert_eq!(told, attempt == 0, "attempt {attempt}");
                pauses.push(pause.as_millis());
                now += pause;
                assert!(state.take_held_redraw(now), "attempt {attempt}: gave up");
            }
            assert_eq!(pauses[..6], [8, 16, 32, 64, 128, 128]);
            assert!(pauses[6..].iter().all(|pause| *pause == 128));
            assert!(state.frame_refused(None, FrameAttemptOutcome::Presented, now));
        }
    }

    /// Issue #329: khung bị từ chối hẳn cũng giãn nhịp 8→128 ms, nhưng ứng dụng nghe mỗi lần thử: nó có thể thả dần từng
    /// texture sau mỗi lần báo.
    #[test]
    fn a_frame_refused_for_good_is_told_every_time() {
        let mut now = Instant::now();
        let mut state = LoopState::default();
        let mut pauses = Vec::new();
        for attempt in 0..8 {
            let (pause, told) = refuse(&mut state, Refusal::ForGood, now);
            assert!(told, "attempt {attempt}");
            pauses.push(pause.as_millis());
            now += pause;
        }
        assert_eq!(pauses, [8, 16, 32, 64, 128, 128, 128, 128]);
        // Lần chờ GPU theo sau vẫn là khung đã báo.
        assert!(!refuse(&mut state, Refusal::WaitsForGpu, now).1);
    }

    /// Một chuỗi khung bị từ chối, đủ dài để khoảng nghỉ chạm trần.
    fn backed_off(refusal: Refusal, now: Instant) -> LoopState {
        let mut state = LoopState::default();
        state.set_window_size((800, 600));
        for _ in 0..6 {
            refuse(&mut state, refusal, now);
        }
        state
    }

    fn destroyed() -> Commands {
        Commands {
            freed: true,
            ..Commands::default()
        }
    }

    fn budget(bytes: u64) -> Commands {
        Commands {
            budget: Some(ResourceBudget::new(bytes, bytes)),
            ..Commands::default()
        }
    }

    /// Một thay đổi của ứng dụng mà `LoopState` nghe được.
    type Change = fn(&mut LoopState);

    /// Issue #329: huỷ texture, đổi ngân sách hoặc đổi cỡ cửa sổ thì khung bị từ chối hẳn có thể đã vừa: bỏ hạn đang giữ,
    /// phục vụ lời xin đang chờ, và khoảng nghỉ về 8 ms.
    #[test]
    fn a_change_by_the_app_ends_the_pause_of_a_frame_refused_for_good() {
        let changes: [(&str, Change); 3] = [
            ("destroy", |state| state.app_released(&destroyed())),
            ("budget", |state| state.app_released(&budget(1))),
            ("resize", |state| state.set_window_size((801, 600))),
        ];
        for (name, change) in changes {
            let now = Instant::now();
            let mut state = backed_off(Refusal::ForGood, now);
            assert!(!state.admit_redraw(true, true), "{name}: paced");
            change(&mut state);
            assert_eq!(state.held_until(), None, "{name}: still held");
            assert!(state.admit_redraw(false, true), "{name}: request lost");
            assert_eq!(
                refuse(&mut state, Refusal::ForGood, now),
                (REFUSED_PAUSE, true)
            );
        }
    }

    /// Không ai xin khung thì bỏ hạn không tự sinh ra lời xin.
    #[test]
    fn ending_the_pause_does_not_ask_for_a_frame() {
        let mut state = backed_off(Refusal::ForGood, Instant::now());
        state.app_released(&destroyed());
        assert!(!state.admit_redraw(false, true));
    }

    /// Đặt lại đúng ngân sách hay cỡ đang có, hoặc một sự kiện không đổi gì, không rút ngắn khoảng nghỉ: ứng dụng có thể đặt
    /// ngân sách ở mỗi `RedrawRequested`.
    #[test]
    fn setting_the_same_budget_or_size_keeps_the_pause() {
        let now = Instant::now();
        let mut state = LoopState::default();
        state.set_window_size((800, 600));
        state.app_released(&budget(1));
        refuse(&mut state, Refusal::ForGood, now);
        let due = state.held_until();
        state.app_released(&budget(1));
        state.app_released(&Commands::default());
        state.set_window_size((800, 600));
        assert_eq!(state.held_until(), due);
        assert_eq!(
            refuse(&mut state, Refusal::ForGood, now).0,
            REFUSED_PAUSE * 2
        );
    }

    /// Chuỗi chờ GPU tự thử lại: các thay đổi trên không đụng nhịp của nó.
    #[test]
    fn a_change_by_the_app_keeps_the_wait_for_the_gpu() {
        let now = Instant::now();
        let mut state = backed_off(Refusal::WaitsForGpu, now);
        let due = state.held_until();
        state.app_released(&destroyed());
        state.app_released(&budget(1));
        state.set_window_size((801, 600));
        assert_eq!(state.held_until(), due);
        let (pause, told) = refuse(&mut state, Refusal::WaitsForGpu, now);
        assert_eq!((pause.as_millis(), told), (128, false));
    }

    /// Hệ thống đòi vẽ lúc cửa sổ cỡ 0 hoặc bị che, giữa khoảng nghỉ: lần thử đó không vẽ gì nên khung đang chờ không mất, và
    /// hạn không bị dời.
    #[test]
    fn a_hidden_attempt_keeps_the_waiting_frame() {
        let now = Instant::now();
        let mut state = LoopState::default();
        refuse(&mut state, Refusal::WaitsForGpu, now);
        let due = state.held_until();
        let later = now + Duration::from_millis(1);
        assert!(state.frame_refused(None, FrameAttemptOutcome::SkippedHidden, later));
        assert_eq!(state.held_until(), due);
        assert!(state.take_held_redraw(now + REFUSED_PAUSE), "lost");
        assert!(!state.admit_redraw(true, false), "size 0");
        assert!(state.admit_redraw(false, true), "drawn once visible");
    }

    /// Issue #315: `OnDemand` không mất khung bị từ chối vì chờ GPU; engine xin lại đúng một lần, tới hạn mới xin.
    #[test]
    fn a_frame_waiting_for_the_gpu_is_asked_for_again() {
        let now = Instant::now();
        let mut state = LoopState::default();
        refuse(&mut state, Refusal::WaitsForGpu, now);
        let none = Commands::default();
        assert!(!state.apply(&none, true, false).request_redraw);
        let due = state.held_until().expect("a frame is scheduled");
        assert!(due > now);
        assert_eq!(
            state.alarm_deadline(None, MemoryPressure::Normal),
            Some(due),
            "Windows modal loop"
        );
        assert!(!state.take_held_redraw(now), "too early");
        assert!(state.take_held_redraw(due));
        assert!(state.admit_redraw(true, true));
        assert!(!state.take_held_redraw(due), "asked twice");
        assert_eq!(state.held_until(), None);
    }

    /// Khung bị từ chối không chờ vsync: ứng dụng xin khung ở mỗi `RedrawRequested`, hay `Continuous`, không được quay bận.
    #[test]
    fn requests_after_a_refused_frame_are_paced() {
        let now = Instant::now();
        let ask = Commands {
            redraw: true,
            ..Commands::default()
        };
        let continuous = Commands {
            mode: Some(RedrawMode::Continuous),
            ..Commands::default()
        };
        for refusal in [Refusal::WaitsForGpu, Refusal::ForGood] {
            for commands in [&ask, &continuous] {
                let mut state = LoopState::default();
                refuse(&mut state, refusal, now);
                assert!(!state.apply(commands, true, false).request_redraw);
                let due = state.held_until().expect("held");
                assert!(state.take_held_redraw(due), "the request is kept");
            }
        }
    }

    #[test]
    fn a_frame_refused_for_good_is_not_asked_for_again() {
        let now = Instant::now();
        let mut state = LoopState::default();
        refuse(&mut state, Refusal::ForGood, now);
        let due = state.held_until().expect("later requests are paced");
        assert!(!state.take_held_redraw(due));
    }

    /// Khung kế tiếp vẽ được thì không còn gì bị giữ.
    #[test]
    fn a_drawn_frame_ends_the_pause() {
        let now = Instant::now();
        let mut state = LoopState::default();
        refuse(&mut state, Refusal::WaitsForGpu, now);
        assert!(state.held_until().is_some());
        assert!(state.frame_refused(None, FrameAttemptOutcome::Presented, now));
        assert_eq!(state.held_until(), None);
        assert!(state.admit_redraw(true, true));
    }

    /// Bề mặt không cấp ảnh ở lần thử `attempt` lúc `now`, và ứng dụng `OnDemand` xin ngay khung nữa. Trả thời gian tới lúc
    /// lời xin đó được phục vụ; 0 là phục vụ ngay.
    fn fail_surface(state: &mut LoopState, attempt: FrameAttemptOutcome, now: Instant) -> Duration {
        let ask = Commands {
            redraw: true,
            ..Commands::default()
        };
        assert!(state.frame_refused(None, attempt, now), "always told");
        state.frame_attempted(attempt);
        if state.apply(&ask, true, false).request_redraw {
            return Duration::ZERO;
        }
        state.held_until().expect("the request is kept") - now
    }

    /// Tám lần hỏng liên tiếp, lấy vòng theo `attempts`; trả khoảng nghỉ (ms) trước mỗi lời xin được phục vụ.
    fn pauses_of(attempts: &[FrameAttemptOutcome]) -> Vec<u128> {
        let mut now = Instant::now();
        let mut state = LoopState::default();
        let mut pauses = Vec::new();
        for &attempt in attempts.iter().cycle().take(8) {
            let pause = fail_surface(&mut state, attempt, now);
            pauses.push(pause.as_millis());
            now += pause;
            if !pause.is_zero() {
                assert!(state.take_held_redraw(now), "request lost");
                assert!(state.admit_redraw(true, true));
            }
        }
        pauses
    }

    /// Issue #395: bề mặt `Lost`, `Outdated` hay khung `Failed` kéo dài thì không gì chặn nhịp ứng dụng xin khung sau mỗi lần
    /// hỏng. Lần thử lại đầu tiên vẫn ngay (bề mặt vừa được tạo hay cấu hình lại); các lần sau nghỉ như khung bị từ chối.
    #[test]
    fn a_surface_that_stays_unusable_backs_off_after_one_immediate_retry() {
        for attempt in [
            FrameAttemptOutcome::SurfaceLost,
            FrameAttemptOutcome::SurfaceOutdated,
            FrameAttemptOutcome::Failed,
        ] {
            let pauses = pauses_of(&[attempt]);
            assert_eq!(pauses, [0, 8, 16, 32, 64, 128, 128, 128], "{attempt:?}");
        }
    }

    /// Cấu hình lại bề mặt lỗi thì lần thử sau là `Failed`: xen kẽ với `Outdated` vẫn là một chuỗi.
    #[test]
    fn a_failed_frame_does_not_restart_the_back_off_of_an_unusable_surface() {
        let pauses = pauses_of(&[
            FrameAttemptOutcome::SurfaceOutdated,
            FrameAttemptOutcome::Failed,
        ]);
        assert_eq!(pauses, [0, 8, 16, 32, 64, 128, 128, 128]);
    }

    /// Bề mặt hỏng đủ lâu để khoảng nghỉ chạm trần; một lời xin khung đang bị giữ.
    fn unusable_surface(now: Instant) -> LoopState {
        let mut state = LoopState::default();
        state.set_window_size((800, 600));
        for _ in 0..7 {
            fail_surface(&mut state, FrameAttemptOutcome::SurfaceOutdated, now);
        }
        assert_eq!(state.held_until(), Some(now + REFUSED_PAUSE * 16));
        state
    }

    /// Issue #395: đổi cỡ cửa sổ (người dùng đang kéo), bề mặt mới, hay chạy lại sau khi treo thì phục vụ ngay lời xin đang
    /// giữ, và lần hỏng kế tiếp lại được thử lại ngay.
    #[test]
    fn a_new_size_or_surface_ends_the_pause_of_an_unusable_surface() {
        let changes: [(&str, Change); 3] = [
            ("resize", |state| state.set_window_size((801, 600))),
            ("new surface", LoopState::surface_renewed),
            ("resume", |state| {
                state.set_suspended(true, Instant::now());
                state.set_suspended(false, Instant::now());
            }),
        ];
        for (name, change) in changes {
            let now = Instant::now();
            let mut state = unusable_surface(now);
            change(&mut state);
            assert_eq!(state.held_until(), None, "{name}: still held");
            assert!(state.admit_redraw(false, true), "{name}: request lost");
            let pause = fail_surface(&mut state, FrameAttemptOutcome::SurfaceLost, now);
            assert_eq!(pause, Duration::ZERO, "{name}");
        }
    }

    /// Khung vẽ được kết thúc chuỗi hỏng; đặt lại đúng cỡ đang có, hay thay đổi chỉ liên quan tới ngân sách, thì không.
    #[test]
    fn only_a_drawn_frame_or_a_new_surface_makes_retries_fast_again() {
        let now = Instant::now();
        let mut state = unusable_surface(now);
        let due = state.held_until();
        state.set_window_size((800, 600));
        state.app_released(&destroyed());
        state.app_released(&budget(1));
        assert_eq!(state.held_until(), due);
        assert!(state.frame_refused(None, FrameAttemptOutcome::Presented, now));
        assert_eq!(state.held_until(), None);
        let pause = fail_surface(&mut state, FrameAttemptOutcome::SurfaceLost, now);
        assert_eq!(pause, Duration::ZERO);
    }

    /// Hai loại khoảng nghỉ không lẫn nhau: chờ GPU sau một chuỗi bề mặt hỏng vẫn được báo và bắt đầu từ 8 ms, và bề mặt mới
    /// không cắt ngắn nó.
    #[test]
    fn a_wait_for_the_gpu_after_an_unusable_surface_starts_afresh() {
        let now = Instant::now();
        let mut state = unusable_surface(now);
        let first = refuse(&mut state, Refusal::WaitsForGpu, now);
        assert_eq!(first, (REFUSED_PAUSE, true));
        state.surface_renewed();
        state.set_window_size((801, 600));
        assert_eq!(state.held_until(), Some(now + REFUSED_PAUSE));
    }

    /// Cửa sổ ẩn trong lúc chờ: tới hạn thì lời xin được giữ tới lúc hiện lại, không quay bận.
    #[test]
    fn a_held_redraw_waits_for_a_hidden_window() {
        let now = Instant::now();
        let mut state = LoopState::default();
        refuse(&mut state, Refusal::WaitsForGpu, now);
        state.set_occluded(true, now);
        let due = state.held_until().expect("scheduled");
        assert!(state.take_held_redraw(due));
        assert!(!state.admit_redraw(true, true));
        assert_eq!(state.held_until(), None);
        assert!(state.set_occluded(false, due));
    }
}
