//! `Context`: công cụ ứng dụng dùng trong `App::event`. Không biết `winit`.

use std::time::{Duration, Instant};

use crate::display_list::DisplayList;
use crate::error::Error;
use crate::geometry::{Color, Rect, Size};
use crate::resource::{ResourceBudget, ResourceStats};
use crate::runtime::event::RedrawMode;
use crate::runtime::input::CursorIcon;
use crate::runtime::loop_state::Commands;
use crate::runtime::scheduler::{Proxy, TimerId, TimerKind, Timers};
use crate::runtime::title::sanitize_title;
use crate::text::{TextStyle, TextSystem};

/// Công cụ ứng dụng dùng trong `App::event`. Các lệnh có hiệu lực sau khi `event` trả về.
pub struct Context<'a> {
    pub(crate) text: &'a mut TextSystem,
    pub(crate) timers: &'a mut Timers,
    pub(crate) proxy: &'a Proxy,
    pub(crate) now: Instant,
    pub(crate) stats: ResourceStats,
    pub(crate) commands: Commands,
}

impl<'a> Context<'a> {
    /// Dựng `Context` cho một lần `App::event` (dùng chung với đường headless).
    pub(crate) fn new(
        text: &'a mut TextSystem,
        timers: &'a mut Timers,
        proxy: &'a Proxy,
        now: Instant,
    ) -> Self {
        Self {
            text,
            timers,
            proxy,
            now,
            stats: ResourceStats::default(),
            commands: Commands::default(),
        }
    }

    /// Lấy các lệnh ứng dụng đã ghi.
    pub(crate) fn into_commands(self) -> Commands {
        self.commands
    }
}

impl Context<'_> {
    /// Yêu cầu một khung `RedrawRequested` nữa.
    pub fn request_redraw(&mut self) {
        self.commands.redraw = true;
    }

    /// Tay cầm để luồng nền gọi `Proxy::wake`/`request_redraw`. Lấy ở sự kiện đầu rồi đưa cho luồng.
    pub fn proxy(&self) -> Proxy {
        self.proxy.clone()
    }

    /// Hẹn một khung `RedrawRequested` sau `delay`. Hẹn redraw cùng đến hạn gộp thành một khung.
    /// Lỗi `Error::Budget` nếu tràn `Instant` hoặc quá nhiều hẹn đang chờ. Huỷ bằng `cancel_timer`.
    pub fn request_redraw_after(&mut self, delay: Duration) -> Result<TimerId, Error> {
        self.timers.after(self.now, delay, TimerKind::Redraw)
    }

    /// Hẹn một khung `RedrawRequested` tại `deadline` (đã qua thì ở vòng lặp kế tiếp).
    pub fn request_redraw_at(&mut self, deadline: Instant) -> Result<TimerId, Error> {
        self.timers.at(deadline, TimerKind::Redraw)
    }

    /// Hẹn một `PlatformEvent::Timer(id)` sau `delay` (một lần; muốn lặp thì hẹn lại).
    pub fn set_timer_after(&mut self, delay: Duration) -> Result<TimerId, Error> {
        self.timers.after(self.now, delay, TimerKind::Notify)
    }

    /// Hẹn một `PlatformEvent::Timer(id)` tại `deadline`.
    pub fn set_timer_at(&mut self, deadline: Instant) -> Result<TimerId, Error> {
        self.timers.at(deadline, TimerKind::Notify)
    }

    /// Huỷ hẹn giờ chưa bắn, có hiệu lực ngay. `false` nếu id lạ, đã bắn hoặc đã huỷ.
    pub fn cancel_timer(&mut self, id: TimerId) -> bool {
        self.timers.cancel(id)
    }

    /// Đổi chế độ vẽ; giữ nguyên cho tới khi đổi lại. Mặc định `OnDemand`.
    pub fn set_redraw_mode(&mut self, mode: RedrawMode) {
        self.commands.mode = Some(mode);
    }

    /// Số liệu tài nguyên GPU của bộ vẽ cửa sổ tại thời điểm bắt đầu sự kiện này (ảnh chụp, không cập
    /// nhật trong lúc xử lý). Cửa sổ: số liệu của bộ vẽ cửa sổ. Headless: của `OffscreenRenderer` (0 cho tới khi
    /// khung đầu tiên tạo bộ vẽ lười).
    pub fn resource_stats(&self) -> ResourceStats {
        self.stats
    }

    /// Đặt ngân sách tài nguyên cho các khung SAU (xem [`ResourceBudget`]); gọi lần cuối thắng. Ngân sách
    /// tính cả texture của surface theo ước tính. Headless áp cho `OffscreenRenderer` (vượt ngân sách thì khung
    /// vẽ trả `Error::Budget`).
    pub fn set_budget(&mut self, budget: ResourceBudget) {
        self.commands.budget = Some(budget);
    }

    /// Thoát vòng lặp.
    pub fn exit(&mut self) {
        self.commands.exit = true;
    }

    /// Đặt display list cho khung hiện tại (vẽ trên màu xoá, mặc định đen). Hợp đồng: chỉ được
    /// present trong `RedrawRequested`, vào cuối xử lý sự kiện đó; gọi lần cuối thắng; nếu không gọi
    /// `draw`/`clear` thì giữ khung trước. Gọi ở sự kiện khác không present mà tự hẹn một
    /// `RedrawRequested`.
    pub fn draw(&mut self, list: DisplayList) {
        self.commands.list = Some(list);
    }

    /// Xoá khung hiện tại bằng `color` rồi present; cùng hợp đồng với [`Context::draw`].
    pub fn clear(&mut self, color: Color) {
        self.commands.clear = Some(color);
    }

    /// Đặt hình con trỏ chuột.
    pub fn set_cursor(&mut self, icon: CursorIcon) {
        self.commands.cursor = Some(icon);
    }

    /// Đổi tiêu đề cửa sổ sau khi `event` trả về; lần gọi cuối trong một sự kiện thắng. Engine chỉ gọi hệ
    /// điều hành khi tiêu đề khác lần đã áp trước đó, nên gọi lặp lại cùng một chuỗi không gọi hệ điều hành
    /// thêm lần nào; chi phí lọc mỗi lần gọi bị chặn (xem dưới), không tăng theo độ dài chuỗi.
    ///
    /// Tiêu đề có thể đến từ nguồn không tin cậy (vd. chuỗi OSC của chương trình chạy trong terminal), nên
    /// engine lọc trước khi áp: BỎ mọi ký tự điều khiển (C0 và C1, gồm `\x1b`, `\n`, `\r`, `\t`, DEL), dấu
    /// phân tách dòng/đoạn U+2028/2029 và các ký tự định dạng hai chiều (U+061C, U+200E, U+200F,
    /// U+202A..202E, U+2066..2069); rồi cắt còn tối đa 1024 ký tự Unicode ở ranh giới grapheme (cụm bị cắt
    /// ngang thì bỏ nguyên cụm). Chuỗi Việt có dấu, emoji và ZWJ được giữ nguyên. Chi phí bị chặn: chỉ duyệt
    /// tối đa 8192 ký tự đầu vào đầu tiên (kể cả ký tự bị lọc), phần sau bị bỏ; chuỗi không bị sao chép.
    ///
    /// Headless: KHÔNG làm gì (không có cửa sổ); hợp lệ để gọi.
    pub fn set_title(&mut self, title: impl AsRef<str>) {
        self.commands.title = Some(sanitize_title(title.as_ref()));
    }

    /// Báo vùng (dp, gốc ở góc trên-trái cửa sổ) của con trỏ/ô đang nhập để hệ điều hành đặt cửa
    /// sổ gợi ý của IME cạnh đó. Đổi sang pixel vật lý đúng một lần ở ranh giới nền tảng. Gọi lại
    /// mỗi khi con trỏ đổi chỗ; lần gọi cuối trong một sự kiện thắng.
    ///
    /// Headless: KHÔNG làm gì (không có IME); hợp lệ để gọi, chỉ kiểm tham số. Lỗi
    /// `Error::InvalidSize` nếu toạ độ không hữu hạn hoặc kích thước âm (không áp dụng gì).
    pub fn set_ime_cursor_area(&mut self, area: Rect) -> Result<(), Error> {
        let finite = [
            area.origin.x,
            area.origin.y,
            area.size.width,
            area.size.height,
        ]
        .iter()
        .all(|v| v.is_finite());
        if !finite || area.size.width < 0.0 || area.size.height < 0.0 {
            return Err(Error::InvalidSize(format!(
                "IME cursor area must be finite with non-negative size: {area:?}"
            )));
        }
        self.commands.ime_area = Some(area);
        Ok(())
    }

    /// Bật hoặc tắt IME (bộ gõ) của cửa sổ. Lệnh hoãn: có hiệu lực sau khi `App::event` trả về, lần
    /// gọi cuối trong một sự kiện thắng, và engine chỉ báo cho hệ điều hành khi giá trị thật sự đổi.
    /// Không gọi thì giữ nguyên.
    ///
    /// Mặc định khi mở cửa sổ là `true` (IME bật). Tắt IME khi không có ô nhập để phím tắt không bị
    /// bộ gõ nuốt; bật lại khi ô nhập nhận focus. Khi IME tắt, phím ký tự về app qua
    /// `PlatformEvent::Key` và `PlatformEvent::TextInput`, không có `ImePreedit`.
    ///
    /// Hành vi khi tắt IME giữa lúc đang soạn (có phát `ImeDisabled` không, có commit dở không) là
    /// chưa kiểm; xem mục "Cần kiểm tay" trong `docs/SDK.md`.
    ///
    /// Headless: KHÔNG làm gì (không có IME); hợp lệ để gọi.
    pub fn set_ime_allowed(&mut self, allowed: bool) {
        self.commands.ime_allowed = Some(allowed);
    }

    /// Kích thước (dp) của `text` khi dàn theo `style`.
    pub fn measure_text(&mut self, text: &str, style: &TextStyle) -> Size {
        self.text.measure(text, style)
    }
}
