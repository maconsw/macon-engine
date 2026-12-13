//! Trạng thái vòng lặp (khi nào xin khung mới), lệnh của ứng dụng và hẹn giờ đến hạn. Không biết `winit`:
//! test bằng bộ đếm khung mà không cần cửa sổ.

use std::time::Instant;

use crate::display_list::DisplayList;
use crate::geometry::{Color, Rect};
use crate::memory::{MemoryLedger, MemoryPressure, MemoryProfile};
use crate::resource::ResourceBudget;
use crate::runtime::event::{PlatformEvent, RedrawMode};
use crate::runtime::input::CursorIcon;
use crate::runtime::scheduler::Timers;

/// Trạng thái quyết định có yêu cầu khung tiếp theo hay không. Tách khỏi winit để test bằng bộ
/// đếm khung mà không cần cửa sổ.
#[derive(Debug, Default)]
pub(crate) struct LoopState {
    mode: RedrawMode,
    occluded: bool,
    /// Cửa sổ thu nhỏ (kích thước vật lý 0).
    minimized: bool,
    /// Bề mặt đã lỗi liên tiếp quá `MAX_FRAME_RETRIES` lần: ngừng tự vẽ liên tục cho tới khi một
    /// sự kiện bên ngoài (resize, input...) gây ra khung mới và nó thành công.
    surface_stalled: bool,
}

/// Việc vòng lặp phải làm sau khi ứng dụng xử lý xong một sự kiện.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Outcome {
    pub(crate) request_redraw: bool,
    pub(crate) exit: bool,
}

impl LoopState {
    /// Áp lệnh của ứng dụng. `drawable`: cửa sổ có kích thước khác 0. `needs_redraw`: renderer
    /// yêu cầu vẽ lại (atlas glyph vừa xoá).
    pub(crate) fn apply(
        &mut self,
        commands: &Commands,
        drawable: bool,
        needs_redraw: bool,
    ) -> Outcome {
        if let Some(mode) = commands.mode {
            self.mode = mode;
        }
        let continuous = self.wants_continuous_frame(drawable);
        Outcome {
            request_redraw: !commands.exit && (commands.redraw || needs_redraw || continuous),
            exit: commands.exit,
        }
    }

    pub(crate) fn is_continuous(&self) -> bool {
        self.mode == RedrawMode::Continuous
    }

    pub(crate) fn wants_continuous_frame(&self, drawable: bool) -> bool {
        self.mode == RedrawMode::Continuous && !self.occluded && !self.surface_stalled && drawable
    }

    pub(crate) fn set_surface_stalled(&mut self, stalled: bool) {
        self.surface_stalled = stalled;
    }

    /// Ghi nhận cửa sổ bị che/hiện lại. Trả về `true` nếu cần đá lại vòng vẽ liên tục.
    pub(crate) fn set_occluded(&mut self, occluded: bool) -> bool {
        self.occluded = occluded;
        !occluded && self.mode == RedrawMode::Continuous
    }

    /// Ghi nhận cửa sổ thu nhỏ (kích thước 0) hay không.
    pub(crate) fn set_minimized(&mut self, minimized: bool) {
        self.minimized = minimized;
    }

    /// Mức áp lực bộ nhớ theo trạng thái hiển thị: bị che hoặc thu nhỏ ⇒ `Hidden` (ADR 0017 QĐ-12, Q8).
    pub(crate) fn memory_pressure(&self) -> MemoryPressure {
        if self.occluded || self.minimized {
            MemoryPressure::Hidden
        } else {
            MemoryPressure::Normal
        }
    }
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
