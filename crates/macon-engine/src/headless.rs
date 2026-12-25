//! Chạy một `App` không cửa sổ: cùng trait `App`, cùng `Context`, cùng `LoopState`/hẹn giờ/`Proxy`
//! với đường cửa sổ. Dùng cho test animation, screenshot và CI không có màn hình.
//!
//! Chờ bằng `Condvar` (không busy-loop) tới hẹn kế tiếp hoặc tới khi `Proxy::wake`. Ở chế độ
//! [`TimeMode::Virtual`] đồng hồ là `ManualClock`: driver nhảy thẳng tới hẹn kế tiếp, không ngủ.
//! Không giữ khoá GPU lúc chờ (`OffscreenRenderer::render` chỉ khoá trong lúc vẽ).
//!
//! Cần bơm input vào app (phím, chuột, văn bản) thì dựng [`InputScript`] và chạy bằng
//! [`HeadlessRunner`]; [`run`] giữ nguyên cho trường hợp không có kịch bản.

#[cfg(all(test, not(target_arch = "wasm32")))]
mod resource_tests;
mod resources;

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use self::resources::{HeadlessResources, Restore, scripted_loss};
use crate::error::Error;
use crate::geometry::{Color, EdgeInsets, Size};
use crate::graphics::msaa::Msaa;
use crate::graphics::texture::TextureFailure;
use crate::memory::MemoryLedger;
use crate::offscreen::{Image, OffscreenConfig, OffscreenRenderer};
use crate::profile::{FrameAttemptOutcome, FrameProfiler, FrameWork, TextCounters};
use crate::runtime::clipboard::{
    ClipboardBackend, EventOrigin, MemoryClipboard, apply_clipboard, read_clipboard_files,
};
use crate::runtime::context::Context;
use crate::runtime::event::{App, PlatformEvent, preedit_cursor_is_valid};
use crate::runtime::frame::FrameOutcome;
use crate::runtime::input::{
    ButtonState, Key, Modifiers, NamedKey, PhysicalKey, TextDedup, key_text_allowed,
};
use crate::runtime::loop_state::{Commands, LoopState, apply_pressure, settle};
use crate::runtime::resources::TextureTurns;
use crate::runtime::scheduler::{Proxy, TimerKind, Timers, Waker};
use crate::runtime::window::SystemTheme;
use crate::text::TextSystem;
use crate::time::{Clock, Instant, ManualClock, SystemClock};

/// Nhịp tối thiểu giữa hai khung khi app dùng `RedrawMode::Continuous` (danh nghĩa 60 Hz).
const CONTINUOUS_INTERVAL: Duration = Duration::from_micros(16_667);

/// Đồng hồ của driver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TimeMode {
    /// Đồng hồ thật; chờ thật bằng `Condvar::wait_timeout`.
    #[default]
    Real,
    /// Đồng hồ ảo (`ManualClock`): nhảy tới hẹn kế tiếp, không ngủ. Xác định, nhanh.
    Virtual,
}

/// Cấu hình chạy headless.
///
/// `#[non_exhaustive]`: bên ngoài crate không dựng bằng struct literal (kể cả `..mặc định`); dùng
/// `HeadlessConfig::new(size)`, để thêm trường sau này không làm hỏng mã dùng.
///
/// ```compile_fail,E0639
/// use macon_engine::headless::HeadlessConfig;
///
/// let size = macon_engine::geometry::Size::new(1.0, 1.0);
///
/// let _ = HeadlessConfig { scale_factor: 2.0, ..HeadlessConfig::new(size) };
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct HeadlessConfig {
    /// Kích thước vùng vẽ (dp), gửi trong `Resized` đầu tiên.
    pub size: Size,
    /// Hệ số tỉ lệ; ảnh có `ceil(size * scale_factor)` pixel.
    pub scale_factor: f32,
    /// Đồng hồ thật hay ảo.
    pub time: TimeMode,
    /// Dừng sau khoảng thời gian này (theo đồng hồ đã chọn). `None`: chạy tới khi app `exit`.
    pub duration: Option<Duration>,
    /// Ép dùng adapter phần mềm (WARP/lavapipe).
    pub prefer_software: bool,
    /// Số sự kiện tối đa phát cho app (mỗi `Resized`/`Timer`/`Woken`/`RedrawRequested`/`ClipboardText`/`TextureStatus`
    /// và mỗi sự kiện của [`InputScript`] tính một).
    /// Vượt thì `Error::Budget` thay vì chạy mãi: chặn app tự xin khung hoặc tự hẹn `0 ms` liên
    /// tục, khi đồng hồ ảo không tiến nên `duration` không bao giờ tới.
    pub max_events: u64,
    /// Số mẫu mỗi pixel khi vẽ. Mặc định `Msaa::Off`. Xem [`HeadlessConfig::with_msaa`].
    pub msaa: Msaa,
}

/// `max_events` mặc định: đủ cho vài giờ ảo ở 60 Hz, vẫn dừng nhanh khi app lặp vô hạn.
pub const DEFAULT_MAX_EVENTS: u64 = 1_000_000;

/// Trần tổng số sự kiện của một [`InputScript`], bằng [`DEFAULT_MAX_EVENTS`]: kịch bản dài hơn
/// mức này sẽ vượt `max_events` mặc định khi chạy nên ít có ích. [`InputScript::push`],
/// [`InputScript::with`] và [`InputScript::type_text`] trả [`Error::Budget`] khi thêm sự kiện làm
/// kịch bản vượt trần; `type_text` tính trước số sự kiện cần nên chuỗi quá lớn bị từ chối mà
/// chưa cấp phát gì cho sự kiện.
pub const MAX_SCRIPT_EVENTS: usize = 1_000_000;

impl HeadlessConfig {
    /// Cấu hình mặc định: tỉ lệ 1, đồng hồ thật, không giới hạn thời lượng.
    ///
    /// Đổi từng trường bằng các hàm `with_*`:
    ///
    /// ```
    /// use std::time::Duration;
    /// use macon_engine::geometry::Size;
    /// use macon_engine::graphics::msaa::Msaa;
    /// use macon_engine::headless::{HeadlessConfig, TimeMode};
    ///
    /// let config = HeadlessConfig::new(Size::new(320.0, 200.0))
    ///     .with_scale_factor(2.0)
    ///     .with_time(TimeMode::Virtual)
    ///     .with_duration(Some(Duration::from_secs(3)))
    ///     .with_prefer_software(true)
    ///     .with_max_events(500)
    ///     .with_msaa(Msaa::X4);
    /// assert_eq!(config.size, Size::new(320.0, 200.0));
    /// assert_eq!(config.scale_factor, 2.0);
    /// assert_eq!(config.time, TimeMode::Virtual);
    /// assert_eq!(config.duration, Some(Duration::from_secs(3)));
    /// assert!(config.prefer_software);
    /// assert_eq!(config.max_events, 500);
    /// assert_eq!(config.msaa, Msaa::X4);
    /// ```
    pub fn new(size: Size) -> Self {
        Self {
            size,
            scale_factor: 1.0,
            time: TimeMode::Real,
            duration: None,
            prefer_software: false,
            max_events: DEFAULT_MAX_EVENTS,
            msaa: Msaa::Off,
        }
    }

    /// Đặt hệ số tỉ lệ (ảnh có `ceil(size * scale_factor)` pixel).
    #[must_use]
    pub const fn with_scale_factor(mut self, scale_factor: f32) -> Self {
        self.scale_factor = scale_factor;
        self
    }

    /// Đặt đồng hồ thật hay ảo.
    #[must_use]
    pub const fn with_time(mut self, time: TimeMode) -> Self {
        self.time = time;
        self
    }

    /// Đặt thời lượng chạy tối đa; `None` là chạy tới khi app `exit`.
    #[must_use]
    pub const fn with_duration(mut self, duration: Option<Duration>) -> Self {
        self.duration = duration;
        self
    }

    /// Đặt có ép dùng adapter phần mềm (WARP/lavapipe) hay không.
    #[must_use]
    pub const fn with_prefer_software(mut self, prefer_software: bool) -> Self {
        self.prefer_software = prefer_software;
        self
    }

    /// Đặt số sự kiện tối đa phát cho app; vượt thì `Error::Budget`.
    #[must_use]
    pub const fn with_max_events(mut self, max_events: u64) -> Self {
        self.max_events = max_events;
        self
    }

    /// Đặt số mẫu mỗi pixel (MSAA) cho mọi khung, như `OffscreenConfig::with_msaa`. Adapter không hỗ trợ
    /// [`Msaa::X4`] (hay [`Msaa::Auto`]) thì lượt chạy trả [`Error::Unsupported`] ở khung đầu được vẽ (bộ vẽ tạo lười ở đó).
    #[must_use]
    pub const fn with_msaa(mut self, msaa: Msaa) -> Self {
        self.msaa = msaa;
        self
    }
}

/// Cờ đánh thức dùng chung giữa `Proxy` và vòng chờ.
#[derive(Default)]
struct Wake {
    flag: Mutex<bool>,
    condvar: Condvar,
}

struct HeadlessWaker(Arc<Wake>);

impl Waker for HeadlessWaker {
    fn wake(&self) -> bool {
        *self.0.flag.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.0.condvar.notify_all();
        true
    }
}

/// Đồng hồ cộng với cách chờ của nó.
trait Pacer {
    fn now(&self) -> Instant;
    /// Chờ tới `until` (hoặc mãi mãi nếu `None`) hay tới khi có `wake`.
    fn wait(&self, until: Option<Instant>, wake: &Wake);
}

fn take_flag(flag: &mut bool) -> bool {
    std::mem::replace(flag, false)
}

struct RealPacer;

impl Pacer for RealPacer {
    fn now(&self) -> Instant {
        SystemClock.now()
    }

    fn wait(&self, until: Option<Instant>, wake: &Wake) {
        let mut flag = wake.flag.lock().unwrap_or_else(PoisonError::into_inner);
        if take_flag(&mut flag) {
            return;
        }
        match until {
            Some(deadline) => {
                let timeout = deadline.saturating_duration_since(self.now());
                if timeout.is_zero() {
                    return;
                }
                let (mut flag, _) = wake
                    .condvar
                    .wait_timeout_while(flag, timeout, |woken| !*woken)
                    .unwrap_or_else(PoisonError::into_inner);
                take_flag(&mut flag);
            }
            None => {
                let mut flag = wake
                    .condvar
                    .wait_while(flag, |woken| !*woken)
                    .unwrap_or_else(PoisonError::into_inner);
                take_flag(&mut flag);
            }
        }
    }
}

struct VirtualPacer(ManualClock);

impl Pacer for VirtualPacer {
    fn now(&self) -> Instant {
        self.0.now()
    }

    fn wait(&self, until: Option<Instant>, wake: &Wake) {
        let mut flag = wake.flag.lock().unwrap_or_else(PoisonError::into_inner);
        if take_flag(&mut flag) {
            return;
        }
        match until {
            // Thời gian ảo: không ngủ, nhảy thẳng tới hẹn.
            Some(deadline) => {
                drop(flag);
                self.0
                    .advance(deadline.saturating_duration_since(self.0.now()));
            }
            // Không còn gì để tiến thời gian: chỉ một `wake` từ luồng khác mới tiếp tục được.
            None => {
                let mut flag = wake
                    .condvar
                    .wait_while(flag, |woken| !*woken)
                    .unwrap_or_else(PoisonError::into_inner);
                take_flag(&mut flag);
            }
        }
    }
}

/// Danh sách sự kiện input bơm vào app tại các mốc thời gian, dùng với [`HeadlessRunner::with_script`].
///
/// Mốc tính từ lúc bắt đầu chạy, theo đồng hồ đã chọn trong [`HeadlessConfig::time`]. Sự kiện
/// trùng mốc giữ nguyên thứ tự đã thêm. Chỉ nhận sự kiện input/cửa sổ; sự kiện do engine sở hữu
/// bị từ chối bằng [`Error::InvalidEvent`]. Kịch bản có trần [`MAX_SCRIPT_EVENTS`] sự kiện; thêm
/// quá trần thì trả [`Error::Budget`] (với `push` kịch bản giữ nguyên; `with` và `type_text` nhận
/// kịch bản theo giá trị nên lỗi làm kịch bản đó bị bỏ).
///
/// ```
/// use std::time::Duration;
/// use macon_engine::headless::InputScript;
/// use macon_engine::platform::PlatformEvent;
///
/// let script = InputScript::new()
///     .with(Duration::from_millis(10), PlatformEvent::FocusChanged(true))
///     .unwrap()
///     .type_text(Duration::from_millis(20), "ấ", Duration::from_millis(5))
///     .unwrap();
/// // 1 sự kiện focus + (Key nhấn, TextInput, Key nhả) cho một ký tự.
/// assert_eq!(script.len(), 4);
///
/// // Sự kiện do engine sở hữu bị từ chối.
/// assert!(InputScript::new().with(Duration::ZERO, PlatformEvent::Woken).is_err());
/// ```
///
/// # Văn bản
///
/// Kịch bản là NGUYÊN VĂN những gì app nhận: headless không sửa, không bỏ, không gán nguồn cho sự
/// kiện nào, và không mô phỏng khử trùng của IME. Thay vào đó [`HeadlessRunner::run`] kiểm rằng
/// đường cửa sổ thật sự có thể phát chuỗi `Key`/`TextInput` của kịch bản, và trả
/// [`Error::InvalidEvent`] nêu vị trí sự kiện (đếm từ 0 theo thứ tự phát) nếu không. Kiểm sau khi
/// mọi mốc đã được đổi sang `Instant` (mốc tràn vẫn là [`Error::Budget`]) và trước khi phát sự kiện
/// nào. Quy tắc:
///
/// - **(a)** `Key` nhấn có `text: Some(t)` phải được theo NGAY bởi `TextInput(t)` thêm bằng
///   [`with`](Self::with)/[`push`](Self::push) (không phải [`with_ime_commit`](Self::with_ime_commit)),
///   cùng mốc, không sự kiện kịch bản nào chen giữa. Đó là chữ của phím; driver phát hai sự kiện
///   trong cùng một bước, nên không hẹn giờ hay khung nào chen giữa (như đường cửa sổ).
/// - **(b)** Commit IME ([`with_ime_commit`](Self::with_ime_commit)) mà đường cửa sổ sẽ nuốt (cùng
///   chuỗi với chữ của phím vừa tới, chưa qua lần nhả) bị từ chối: bỏ commit, hoặc đổi thứ tự hay chuỗi.
///   Mỗi sự kiện kịch bản là MỘT sự kiện nền tảng mà app nhận, và kịch bản không ngầm chứa commit bị
///   nuốt (app không nhận nó). Nên `Key{text a}`, `TextInput(a)`, commit `a` bị từ chối dù đường cửa
///   sổ phát được đúng chuỗi đó khi IME commit `a` HAI lần (lần đầu bị nuốt): người viết kịch bản đó
///   gần như chắc chắn tưởng commit duy nhất của mình được phát.
/// - **(c)** `Key::text` phải qua bộ lọc chữ của đường cửa sổ (kiểm ngay ở [`push`](Self::push)).
/// - **(d)** Chạy lại khử trùng của đường cửa sổ như một bộ KIỂM: chữ mà kịch bản khai là có (lần
///   nhấn có `text`, `TextInput` độc lập) nhưng đường cửa sổ sẽ nuốt thì lỗi. `TextInput` không phải
///   chữ của phím (commit, hay `TextInput` trần không ngay sau `Key` báo nó) được kiểm như commit IME.
///   Lần nhấn có `text: None` có thể là phím không chữ hay phím có chữ đã bị khử trùng: kịch bản hợp
///   lệ nếu một trong hai cách khớp. Lặp phím cùng chữ luôn hợp lệ.
///
/// | Kịch bản (cùng mốc) | Đường cửa sổ | Headless |
/// |---|---|---|
/// | `Key{text a}`, `TextInput(a)` | phím `a` rồi `Commit(a)` (commit bị nuốt) | hợp lệ |
/// | `Key{text a}`, `TextInput(a)`, commit `a` | không thể | lỗi (b) |
/// | `Key{text a}`, commit `a` | không thể | lỗi (b) |
/// | commit `a`, `Key{text None}` | `Commit(a)` rồi phím `a` | hợp lệ |
/// | commit `a`, `Key{text a}`, `TextInput(a)` | không thể | lỗi (d) |
/// | `Key{text a}`, `TextInput(a)`, commit `ấ` | phím `a` rồi `Commit(ấ)` | hợp lệ |
/// | `Key{text a}`, `TextInput(a)`, `Key{lặp, text a}`, `TextInput(a)` | giữ phím `a` | hợp lệ |
/// | `Key{lặp, text a}`, `TextInput(a)`, commit `a` | không thể (commit bị nuốt) | lỗi (b) |
/// | commit `a`, `Key{text None}`, `Key{lặp, text a}`, `TextInput(a)` | `Commit(a)`, phím `a` (chữ bị bỏ), lặp `a` | hợp lệ |
/// | như hàng trên, thêm commit `a` | không thể (commit bị nuốt) | lỗi (b) |
/// | `Key{text a}` 10 ms, `TextInput(a)` 20 ms | không thể (cùng callback) | lỗi (a) |
/// | `Key{text a}`, sự kiện khác, `TextInput(a)` | không thể (cùng callback) | lỗi (a) |
/// | `Key{Ctrl, text c}` | `Ctrl+C` không có `TextInput` | lỗi (c), ở `push` |
/// | `Key{text a}`, `TextInput(a)`, commit `a` ở `Duration::MAX` | | [`Error::Budget`] (mốc kiểm trước) |
/// | [`type_text`](Self::type_text) | gõ không IME | hợp lệ |
///
/// ```
/// use std::time::Duration;
/// use macon_engine::Error;
/// use macon_engine::geometry::Size;
/// use macon_engine::headless::{HeadlessConfig, HeadlessRunner, InputScript, TimeMode};
/// use macon_engine::input::{ButtonState, Key, Modifiers};
/// use macon_engine::platform::{App, Context, PlatformEvent};
///
/// struct Idle;
/// impl App for Idle {
///     fn event(&mut self, _: PlatformEvent, _: &mut Context) {}
/// }
///
/// let ms = Duration::from_millis;
/// let press = PlatformEvent::key(Key::Character("a".into()), ButtonState::Pressed, false, Modifiers::default())
///     .with_text("a");
/// // Commit "a" ngay sau chữ "a" của phím: đường cửa sổ nuốt nó, nên kịch bản bị từ chối.
/// let script = InputScript::new()
///     .with(ms(10), press)
///     .unwrap()
///     .with(ms(10), PlatformEvent::TextInput("a".into()))
///     .unwrap()
///     .with_ime_commit(ms(10), "a")
///     .unwrap();
/// let config = HeadlessConfig::new(Size::new(64.0, 48.0))
///     .with_time(TimeMode::Virtual)
///     .with_duration(Some(ms(20)));
/// let r = HeadlessRunner::new(config).with_script(script).run(Idle, |_| {});
/// assert!(matches!(r, Err(Error::InvalidEvent(_))));
/// ```
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InputScript {
    /// Sắp tăng dần theo mốc; trùng mốc giữ thứ tự thêm.
    events: Vec<Scripted>,
}

/// Việc của một mục trong kịch bản.
#[derive(Debug, Clone, PartialEq)]
enum ScriptStep {
    /// Phát sự kiện cho app, nguyên văn.
    Event(PlatformEvent),
    /// Làm hỏng thao tác texture được nhận kế tiếp; app không nhận gì ([`InputScript::with_texture_failure`]).
    FailTexture(TextureFailure),
}

/// Một mục của kịch bản.
#[derive(Debug, Clone, PartialEq)]
struct Scripted {
    /// Mốc, tính từ lúc bắt đầu chạy.
    at: Duration,
    /// Việc làm ở mốc đó.
    step: ScriptStep,
    /// `true` nếu thêm bằng [`InputScript::with_ime_commit`]: `TextInput` là commit IME, không bao
    /// giờ là chữ của phím. Chỉ dùng để kiểm kịch bản; app nhận `TextInput` như mọi `TextInput`.
    ime_commit: bool,
}

impl Scripted {
    /// Sự kiện app nhận ở mục này; `None` nếu app không nhận gì.
    fn event(&self) -> Option<&PlatformEvent> {
        match &self.step {
            ScriptStep::Event(event) => Some(event),
            ScriptStep::FailTexture(_) => None,
        }
    }
}

/// Tên biến thể nếu sự kiện do engine sở hữu (không được đưa vào kịch bản), `None` nếu được. Cố ý không
/// có nhánh `_`: `PlatformEvent` là `#[non_exhaustive]` với mã ngoài crate, nhưng trong crate này thêm một
/// biến thể mới sẽ làm hàm này không biên dịch, buộc người thêm quyết định nó có phải sự kiện do engine
/// sở hữu hay không (không để biến thể mới mặc định lọt vào kịch bản).
///
/// Trả tên cố định thay vì `Debug` của sự kiện: lỗi không được mang dữ liệu của sự kiện (`ClipboardText(Ok)`
/// chứa toàn bộ văn bản clipboard, có thể rất lớn và riêng tư).
fn engine_owned_name(event: &PlatformEvent) -> Option<&'static str> {
    match event {
        PlatformEvent::CloseRequested
        | PlatformEvent::Resized { .. }
        | PlatformEvent::SafeAreaChanged { .. }
        | PlatformEvent::SystemThemeChanged { .. }
        | PlatformEvent::PointerMoved { .. }
        | PlatformEvent::PointerLeft
        | PlatformEvent::PointerButton { .. }
        | PlatformEvent::Scroll { .. }
        | PlatformEvent::Pinch { .. }
        | PlatformEvent::FilesHovered { .. }
        | PlatformEvent::FilesDropped { .. }
        | PlatformEvent::FilesHoverCancelled
        | PlatformEvent::Key { .. }
        | PlatformEvent::TextInput(_)
        | PlatformEvent::ImeEnabled
        | PlatformEvent::ImeDisabled
        | PlatformEvent::ImePreedit { .. }
        | PlatformEvent::ModifiersChanged(_)
        | PlatformEvent::FocusChanged(_)
        | PlatformEvent::MaximizedChanged(_)
        // Không có cửa sổ nên không có nguồn áp lực: kịch bản đưa vào, driver áp mức vào sổ trước.
        | PlatformEvent::MemoryPressure(_) => None,
        PlatformEvent::RedrawRequested => Some("RedrawRequested"),
        PlatformEvent::Woken => Some("Woken"),
        PlatformEvent::Timer(_) => Some("Timer"),
        PlatformEvent::Frame(_) => Some("Frame"),
        PlatformEvent::ClipboardText(_) => Some("ClipboardText"),
        PlatformEvent::ClipboardFiles(_) => Some("ClipboardFiles"),
        PlatformEvent::TextureStatus { .. } => Some("TextureStatus"),
        PlatformEvent::GpuRestored => Some("GpuRestored"),
        PlatformEvent::GpuUnavailable(_) => Some("GpuUnavailable"),
    }
}

/// Ký tự có sinh `TextInput` khi gõ hay không. Không cấp phát: dùng để đếm số sự kiện trước khi
/// dựng bất cứ `Key` nào.
fn char_types_text(ch: char) -> bool {
    match ch {
        ' ' => true,
        '\n' | '\t' => false,
        _ => !ch.is_control(),
    }
}

/// Lần nhấn có `text: None` này CÓ THỂ là phím có chữ mà `TextDedup` đã bỏ không? Chỉ khi chữ đó
/// qua được bộ lọc chữ chung của đường cửa sổ (`key_text_allowed`, thử bằng một chuỗi in được bất kỳ:
/// kết quả chỉ phụ thuộc phím bổ trợ) với phím bổ trợ của chính lần nhấn, vì `accept_key` chỉ chạy
/// sau bộ lọc đó. Phím có tên khác `Space` không sinh chữ in được (`Enter`/`Tab`/`Backspace`/
/// `Escape`/`Delete` ra ký tự điều khiển, còn lại không có chữ), nên cũng không đổi `TextDedup`.
fn press_may_carry_text(key: &Key, modifiers: Modifiers) -> bool {
    key_text_allowed("a", modifiers)
        && !matches!(key, Key::Named(named) if *named != NamedKey::Space)
}

/// Số sự kiện một ký tự sinh ra khi gõ: phím nhấn, `TextInput` (nếu có), phím nhả. Không cấp phát.
fn events_for_char(ch: char) -> usize {
    if char_types_text(ch) { 3 } else { 2 }
}

/// Phím và có sinh `TextInput` hay không cho một ký tự khi gõ.
fn key_for_char(ch: char) -> (Key, bool) {
    let typed = char_types_text(ch);
    match ch {
        ' ' => (Key::Named(NamedKey::Space), typed),
        '\n' => (Key::Named(NamedKey::Enter), typed),
        '\t' => (Key::Named(NamedKey::Tab), typed),
        _ => (Key::Character(ch.to_string()), typed),
    }
}

impl InputScript {
    /// Kịch bản rỗng.
    pub fn new() -> Self {
        Self::default()
    }

    /// Lỗi khi thêm `extra` sự kiện làm kịch bản vượt [`MAX_SCRIPT_EVENTS`].
    fn check_room(&self, extra: usize) -> Result<(), Error> {
        match self.events.len().checked_add(extra) {
            Some(total) if total <= MAX_SCRIPT_EVENTS => Ok(()),
            _ => Err(Error::Budget(format!(
                "input script would exceed {MAX_SCRIPT_EVENTS} events ({} present, {extra} more)",
                self.events.len()
            ))),
        }
    }

    /// Thêm một sự kiện tại mốc `at`.
    ///
    /// Trả [`Error::InvalidEvent`] nếu sự kiện do engine sở hữu: `RedrawRequested`, `Woken`,
    /// `Timer`, `Frame`, `ClipboardText`, `TextureStatus`, `GpuRestored` và `GpuUnavailable` (giả lập mất GPU:
    /// [`with_gpu_loss`](Self::with_gpu_loss); giả lập lỗi texture: [`with_texture_failure`](Self::with_texture_failure)); các sự kiện này do driver tự phát, đưa vào kịch bản sẽ
    /// làm sai trình tự khung và hẹn giờ (hoặc giả kết quả clipboard). Cũng trả lỗi này với `ImePreedit` có `cursor` vi phạm hợp đồng của nó
    /// (đầu > cuối, vượt độ dài `text`, hoặc nằm giữa một ký tự UTF-8): đường cửa sổ bỏ cursor sai
    /// thành `None`, còn kịch bản từ chối để lỗi của người viết test lộ ra thay vì bị che. Cũng
    /// trả lỗi này với `Key` có `text` mà bộ lọc chữ của đường cửa sổ không bao giờ cho qua (cùng
    /// một hàm cho hai đường): `text` ở lần nhả, chuỗi rỗng, có ký tự điều khiển, hay phím tắt (Ctrl
    /// không kèm Alt, Alt không kèm Ctrl trừ trên macOS, hoặc Logo; Ctrl+Alt là AltGr nên được) (xem [`PlatformEvent::with_text`]).
    /// Quy tắc nối nhiều sự kiện (`TextInput` theo sau `Key` có `text`, commit bị khử trùng) không
    /// kiểm ở đây vì sự kiện có thể được thêm theo bất kỳ thứ tự nào; [`HeadlessRunner::run`] kiểm
    /// cả kịch bản (mục "Văn bản" ở [`InputScript`]).
    /// `MemoryPressure` được nhận (headless không có cửa sổ nên không tự sinh áp lực): driver áp mức
    /// đó vào sổ cái bộ nhớ và cho cache của engine đuổi trước khi phát cho app.
    /// `SafeAreaChanged` giả lập vùng an toàn của di động: từ sự kiện đó `Context::safe_area_insets` trả giá trị của nó (trước đó là
    /// 0). Phát nguyên văn, kể cả khi trùng giá trị cũ; lề âm hoặc không hữu hạn trả [`Error::InvalidEvent`].
    /// `SystemThemeChanged` giả lập chế độ sáng/tối của hệ thống: từ sự kiện đó `Context::system_theme` trả giá trị của nó (trước đó
    /// là `None`). Phát nguyên văn, kể cả khi trùng giá trị cũ.
    /// Mọi sự kiện khác được nhận, kể cả `Resized` có kích thước không hợp lệ
    /// (0, âm, NaN): `push` không kiểm, và khung vẽ sau đó làm `HeadlessRunner::run` trả
    /// [`Error::InvalidSize`] thay vì panic. Trả [`Error::Budget`] nếu kịch bản đã đủ
    /// [`MAX_SCRIPT_EVENTS`] sự kiện.
    ///
    /// Thêm theo thứ tự mốc tăng dần là O(1); thêm mốc sớm hơn sự kiện cuối thì chèn O(n).
    pub fn push(&mut self, at: Duration, event: PlatformEvent) -> Result<(), Error> {
        if let Some(name) = engine_owned_name(&event) {
            return Err(Error::InvalidEvent(format!(
                "{name} is owned by the engine and cannot be scripted"
            )));
        }
        if let PlatformEvent::ImePreedit { text, cursor } = &event
            && !preedit_cursor_is_valid(text, *cursor)
        {
            return Err(Error::InvalidEvent(format!(
                "ImePreedit cursor {cursor:?} is not a valid char-boundary byte range of a \
                 {}-byte text",
                text.len()
            )));
        }
        if let PlatformEvent::Key {
            state,
            modifiers,
            text: Some(text),
            ..
        } = &event
            && (*state == ButtonState::Released || !key_text_allowed(text, *modifiers))
        {
            // Không đưa chuỗi vào lỗi (có thể lớn); trạng thái và phím bổ trợ là đủ để tìm.
            return Err(Error::InvalidEvent(format!(
                "Key text is only set on a press, non-empty, without control characters and \
                 not on a shortcut (Ctrl without Alt, Alt without Ctrl except on macOS, or Logo) (got a {state:?} key with \
                 {modifiers:?} and a {}-byte text)",
                text.len()
            )));
        }
        if let PlatformEvent::SafeAreaChanged { insets } = &event {
            let EdgeInsets {
                left,
                top,
                right,
                bottom,
            } = *insets;
            if [left, top, right, bottom]
                .iter()
                .any(|edge| !edge.is_finite() || *edge < 0.0)
            {
                return Err(Error::InvalidEvent(format!(
                    "safe-area insets must be finite and not negative (got {insets:?})"
                )));
            }
        }
        self.insert(at, ScriptStep::Event(event), false)
    }

    /// Thêm một mục đã kiểm (xem [`push`](Self::push)) tại mốc `at`, sau các sự kiện cùng mốc.
    fn insert(&mut self, at: Duration, step: ScriptStep, ime_commit: bool) -> Result<(), Error> {
        self.check_room(1)?;
        let entry = Scripted {
            at,
            step,
            ime_commit,
        };
        // Đuôi trước: thường thêm theo thứ tự thời gian nên không cần tìm kiếm hay dịch chuyển.
        if self.events.last().is_none_or(|last| last.at <= at) {
            self.events.push(entry);
        } else {
            let index = self.events.partition_point(|e| e.at <= at);
            self.events.insert(index, entry);
        }
        Ok(())
    }

    /// Như [`push`](Self::push) nhưng nhận và trả kịch bản để nối chuỗi.
    pub fn with(mut self, at: Duration, event: PlatformEvent) -> Result<Self, Error> {
        self.push(at, event)?;
        Ok(self)
    }

    /// Gõ `text`: mỗi ký tự thành `Key` nhấn, rồi `TextInput`, rồi `Key` nhả, đúng thứ tự như
    /// đường cửa sổ. Ký tự thứ `i` ở mốc `at + i * step`; ba sự kiện của một ký tự cùng mốc. Lần nhấn
    /// sinh chữ có `text: Some(ký tự)` nên `TextInput` theo sau có nguồn là phím (xem
    /// [`PlatformEvent::TextInput`]); chữ độc lập của IME thì dùng
    /// [`with_ime_commit`](Self::with_ime_commit).
    ///
    /// Phím: dấu cách là `NamedKey::Space`, `\n` là `NamedKey::Enter`, `\t` là `NamedKey::Tab`,
    /// ký tự khác là `Key::Character`. Ký tự điều khiển (`\n`, `\t`) không sinh `TextInput`,
    /// giống đường cửa sổ. Không có phím bổ trợ.
    ///
    /// Phím vật lý theo bố cục US, cùng giá trị cho lần nhấn và lần nhả của một ký tự: chữ hoa và
    /// thường là `KeyA`..`KeyZ`, ký tự cần Shift là phím gõ ra nó (`'!'` là `Digit1`, `'?'` là
    /// `Slash`), dấu cách/`\n`/`\t` là `Space`/`Enter`/`Tab`; ký tự ngoài bố cục US (vd. `'ấ'`) là
    /// `PhysicalKey::Unidentified(0)`. Cần phím vật lý khác thì dùng [`with_key`](Self::with_key).
    ///
    /// Số sự kiện cần (2 hoặc 3 mỗi ký tự) được tính trước khi cấp phát; nếu kịch bản sẽ vượt
    /// [`MAX_SCRIPT_EVENTS`] thì trả [`Error::Budget`] (kịch bản nhận theo giá trị nên bị bỏ) và không
    /// cấp phát gì cho sự kiện. Sự kiện mới được nối vào đuôi; chỉ khi mốc đầu của chúng sớm hơn sự
    /// kiện cuối đã có thì cả kịch bản được sắp lại bằng `sort_by_key` (ổn định: sự kiện đã có đứng
    /// trước khi trùng mốc), không chèn từng cái.
    pub fn type_text(mut self, at: Duration, text: &str, step: Duration) -> Result<Self, Error> {
        let mut needed = 0usize;
        for ch in text.chars() {
            // Chỉ đếm, không dựng `Key`: chuỗi quá lớn không cấp phát tạm cho từng ký tự.
            needed = needed.saturating_add(events_for_char(ch));
            // Dừng đếm sớm: chuỗi khổng lồ bị từ chối sau tối đa MAX_SCRIPT_EVENTS bước.
            if needed > MAX_SCRIPT_EVENTS {
                break;
            }
        }
        self.check_room(needed)?;
        let mut added = Vec::with_capacity(needed);
        for (i, ch) in text.chars().enumerate() {
            let when = at.saturating_add(step.saturating_mul(u32::try_from(i).unwrap_or(u32::MAX)));
            let (key, typed) = key_for_char(ch);
            let physical = PhysicalKey::us_layout_for_char(ch);
            let key_event = |state| {
                PlatformEvent::key_with_physical(
                    key.clone(),
                    physical,
                    state,
                    false,
                    Modifiers::default(),
                )
            };
            let mut add = |event| {
                added.push(Scripted {
                    at: when,
                    step: ScriptStep::Event(event),
                    ime_commit: false,
                });
            };
            if typed {
                // Như đường cửa sổ: lần nhấn báo trước chữ của nó (`Key::text`), rồi `TextInput`.
                let text = ch.to_string();
                add(key_event(ButtonState::Pressed).with_text(text.clone()));
                add(PlatformEvent::TextInput(text));
            } else {
                add(key_event(ButtonState::Pressed));
            }
            add(key_event(ButtonState::Released));
        }
        // `added` đã tăng dần theo mốc. Nối vào đuôi; nếu sớm hơn sự kiện cuối thì sắp ổn định lại
        // (hai đoạn đã sắp nên `sort_by_key` gần như O(n); sự kiện cũ vẫn đứng trước khi trùng mốc).
        let in_order = match (self.events.last(), added.first()) {
            (Some(last), Some(first)) => last.at <= first.at,
            _ => true,
        };
        self.events.append(&mut added);
        if !in_order {
            self.events.sort_by_key(|e| e.at);
        }
        Ok(self)
    }

    /// Thêm một sự kiện phím (không lặp) với phím logic và phím vật lý tường minh tại mốc `at`; như
    /// [`with`](Self::with) với [`PlatformEvent::key_with_physical`]. Dùng khi phím vật lý không
    /// suy được từ phím logic, vd. nhấn Shift+1 (`"!"`), thả Shift, rồi nhả phím 1 (`"1"`).
    ///
    /// ```
    /// use std::time::Duration;
    /// use macon_engine::headless::InputScript;
    /// use macon_engine::input::{ButtonState, Key, Modifiers, PhysicalKey};
    /// use macon_engine::platform::PlatformEvent;
    ///
    /// let shift = Modifiers { shift: true, ..Modifiers::default() };
    /// let none = Modifiers::default();
    /// let script = InputScript::new()
    ///     .with_key(Duration::ZERO, Key::Character("!".into()), PhysicalKey::Digit1, ButtonState::Pressed, shift)
    ///     .unwrap()
    ///     .with(Duration::from_millis(5), PlatformEvent::ModifiersChanged(none))
    ///     .unwrap()
    ///     .with_key(Duration::from_millis(10), Key::Character("1".into()), PhysicalKey::Digit1, ButtonState::Released, none)
    ///     .unwrap();
    /// assert_eq!(script.len(), 3);
    /// ```
    pub fn with_key(
        self,
        at: Duration,
        key: Key,
        physical: PhysicalKey,
        state: ButtonState,
        modifiers: Modifiers,
    ) -> Result<Self, Error> {
        self.with(
            at,
            PlatformEvent::key_with_physical(key, physical, state, false, modifiers),
        )
    }

    /// Commit của IME (`Ime::Commit`) tại mốc `at`: app nhận `TextInput(text)` nguyên văn, và
    /// kịch bản đánh dấu NỘI BỘ sự kiện này là commit (văn bản **độc lập**, không bao giờ là chữ của
    /// phím). Cùng kiểm tra như [`push`](Self::push) với `PlatformEvent::TextInput`.
    ///
    /// Headless không mô phỏng IME và không bỏ commit nào. Commit mà đường cửa sổ sẽ nuốt (cùng chuỗi
    /// với chữ mà lần nhấn vừa báo qua `Key::text`, chưa có lần nhả ở giữa) làm
    /// [`HeadlessRunner::run`] trả [`Error::InvalidEvent`] (quy tắc (b), mục "Văn bản" ở
    /// [`InputScript`]): bỏ commit đó khỏi kịch bản, hoặc đổi thứ tự hay chuỗi.
    ///
    /// Nguồn đúng theo quy tắc ở [`PlatformEvent::TextInput`]: không `Key` nào báo trước chuỗi này,
    /// kể cả khi nó tới ngay sau một lần nhấn. Hai thứ tự mà Windows có thể sinh (thứ tự thật chưa
    /// kiểm trên máy thật):
    ///
    /// - phím chốt chữ (IME xử lý, không chữ: `Key::Unidentified`, `text: None`) rồi commit;
    /// - commit rồi phím có cùng chữ: đường cửa sổ bỏ chữ trùng của phím, nên lần nhấn có
    ///   `text: None` (dùng [`with_key`](Self::with_key), không dùng [`type_text`](Self::type_text)).
    ///
    /// ```
    /// use std::time::Duration;
    /// use macon_engine::headless::InputScript;
    /// use macon_engine::input::{ButtonState, Key, Modifiers, PhysicalKey};
    ///
    /// let none = Modifiers::default();
    /// let ms = Duration::from_millis;
    /// // Phím chốt chữ (IME đang xử lý) rồi commit "ấ" ngay sau, cùng mốc.
    /// let script = InputScript::new()
    ///     .with_key(ms(10), Key::Unidentified, PhysicalKey::KeyS, ButtonState::Pressed, none)
    ///     .unwrap()
    ///     .with_ime_commit(ms(10), "ấ")
    ///     .unwrap()
    ///     .with_key(ms(11), Key::Unidentified, PhysicalKey::KeyS, ButtonState::Released, none)
    ///     .unwrap();
    /// assert_eq!(script.len(), 3);
    /// ```
    pub fn with_ime_commit(mut self, at: Duration, text: impl Into<String>) -> Result<Self, Error> {
        // `TextInput` không do engine sở hữu và không có điều kiện riêng ở `push`: chỉ còn trần.
        let commit = PlatformEvent::TextInput(text.into());
        self.insert(at, ScriptStep::Event(commit), true)?;
        Ok(self)
    }

    /// **Experimental.** GPU mất tại mốc `at` rồi có lại ngay: để kiểm ứng dụng nạp lại texture khi nhận
    /// [`PlatformEvent::GpuRestored`]. API này có thể đổi hoặc bị bỏ.
    ///
    /// Ứng dụng nhận đúng chuỗi sự kiện của cửa sổ, trong cùng một bước:
    ///
    /// 1. `Frame(GpuError(Error::DeviceLost(..)))`. Từ đây các lời gọi texture trả [`Error::DeviceLost`].
    /// 2. `TextureStatus` của các texture còn chờ kết quả.
    /// 3. `GpuRestored`. Mọi tay cầm cũ là [`Error::InvalidHandle`]; ngân sách và các bộ đếm cộng dồn giữ nguyên.
    /// 4. Một `RedrawRequested`, sau các việc khác đã đến hạn.
    ///
    /// Ứng dụng gọi `exit` ở bước nào thì các bước sau không xảy ra. Trong kịch bản đây là một sự kiện; mỗi sự kiện ứng dụng nhận
    /// vẫn tính vào [`HeadlessConfig::max_events`].
    ///
    /// Khác cửa sổ: phục hồi luôn được ở lần đầu, nên không có khoảng chờ giữa bước 2 và 3, không giới hạn số lần mất, và
    /// `GpuUnavailable` không bao giờ tới. Không tạo lại được bộ vẽ thì [`HeadlessRunner::run`] trả lỗi đó. Ứng dụng chưa vẽ và chưa
    /// tạo texture nào vẫn nhận các sự kiện trên mà không cần adapter. Đây là giả lập: driver và thiết bị thật không bị động tới.
    /// GPU đang mất thật và chưa có lại ở mốc `at` thì sự kiện này bị bỏ qua. GPU mất thật: xem "Mất GPU" ở [`HeadlessRunner`].
    ///
    /// Trả [`Error::Budget`] nếu kịch bản đã đủ [`MAX_SCRIPT_EVENTS`] sự kiện.
    ///
    /// ```
    /// use std::time::Duration;
    /// use macon_engine::geometry::Size;
    /// use macon_engine::headless::{HeadlessConfig, HeadlessRunner, InputScript, TimeMode};
    /// use macon_engine::platform::{App, Context, PlatformEvent};
    ///
    /// struct Viewer;
    /// impl App for Viewer {
    ///     fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
    ///         if event == PlatformEvent::GpuRestored {
    ///             // Nạp lại texture ở đây.
    ///             ctx.exit();
    ///         }
    ///     }
    /// }
    ///
    /// let config = HeadlessConfig::new(Size::new(64.0, 48.0)).with_time(TimeMode::Virtual);
    /// let script = InputScript::new().with_gpu_loss(Duration::from_millis(10)).unwrap();
    /// // Nhánh `Err` (máy không có font hệ thống) vẫn hợp lệ ở đây.
    /// let _ = HeadlessRunner::new(config).with_script(script).run(Viewer, |_image| {});
    /// ```
    pub fn with_gpu_loss(mut self, at: Duration) -> Result<Self, Error> {
        // `push` từ chối mọi `Frame`, nên `Frame` trong kịch bản chỉ có thể là lần mất này (`Driver::step`).
        let lost = PlatformEvent::Frame(FrameOutcome::GpuError(scripted_loss()));
        self.insert(at, ScriptStep::Event(lost), false)?;
        Ok(self)
    }

    /// **Experimental.** Từ mốc `at`, thao tác tạo hay cập nhật texture kế tiếp mà engine nhận sẽ hỏng với `failure`: để kiểm
    /// ứng dụng xử lý [`TextureStatus::Failed`](crate::graphics::texture::TextureStatus::Failed). API này có thể đổi hoặc bị bỏ.
    ///
    /// Mỗi lần gọi làm hỏng đúng một thao tác; nhiều lần gọi được dùng theo thứ tự trong kịch bản. Ứng dụng không nhận sự kiện
    /// riêng cho bước này, chỉ thấy kết quả như của lỗi GPU thật: texture là `Pending` rồi `Failed(failure)`, kèm
    /// [`PlatformEvent::TextureStatus`]; các hàm `*_blocking` trả `Err`. GPU không bị động tới.
    ///
    /// Không dùng tới lỗi này: lời gọi bị từ chối ngay (kích thước, ngân sách, tay cầm sai, GPU đang mất) và thao tác tự hỏng vì
    /// lỗi GPU thật. Lỗi chưa dùng còn nguyên qua lần GPU mất rồi có lại; hết lượt chạy mà chưa dùng thì bị bỏ, không báo.
    ///
    /// Các bước mốc 0 đứng ĐẦU kịch bản (trước mọi sự kiện) có hiệu lực trước `Resized` đầu tiên, nên trúng cả texture tạo ở đó.
    /// Bước khác có hiệu lực theo thứ tự kịch bản. Bước này tính là một sự kiện ở [`len`](Self::len) và [`MAX_SCRIPT_EVENTS`],
    /// không tính vào [`HeadlessConfig::max_events`], và không được chen giữa `Key` có `text` và `TextInput` của nó
    /// (mục "Văn bản", quy tắc a).
    ///
    /// Trả [`Error::InvalidEvent`] nếu `failure` là [`TextureFailure::DeviceLost`]: mất GPU ảnh hưởng mọi texture, dùng
    /// [`with_gpu_loss`](Self::with_gpu_loss). Trả [`Error::Budget`] nếu kịch bản đã đủ [`MAX_SCRIPT_EVENTS`] sự kiện.
    ///
    /// ```
    /// use std::time::Duration;
    /// use macon_engine::graphics::texture::TextureFailure;
    /// use macon_engine::headless::InputScript;
    ///
    /// // Texture đầu tiên của ứng dụng hỏng, kể cả khi tạo ngay ở `Resized` đầu.
    /// let script = InputScript::new()
    ///     .with_texture_failure(Duration::ZERO, TextureFailure::OutOfMemory)
    ///     .unwrap();
    /// assert_eq!(script.len(), 1);
    ///
    /// let lost = InputScript::new().with_texture_failure(Duration::ZERO, TextureFailure::DeviceLost);
    /// assert!(lost.is_err());
    /// ```
    pub fn with_texture_failure(
        mut self,
        at: Duration,
        failure: TextureFailure,
    ) -> Result<Self, Error> {
        if failure == TextureFailure::DeviceLost {
            return Err(Error::InvalidEvent(
                "TextureFailure::DeviceLost affects every texture; script it with with_gpu_loss"
                    .into(),
            ));
        }
        self.insert(at, ScriptStep::FailTexture(failure), false)?;
        Ok(self)
    }

    /// Kiểm các quy tắc văn bản (a), (b), (d) của mục "Văn bản" ở [`InputScript`] trên toàn kịch
    /// bản; (c) đã kiểm ở [`push`](Self::push). Không sửa kịch bản. Lỗi nêu vị trí sự kiện (đếm từ
    /// 0 theo thứ tự phát), không chứa văn bản.
    ///
    /// Khử trùng chạy lại [`TextDedup`] của đường cửa sổ như một bộ kiểm. Lần nhấn có `text: None`
    /// không cho biết nền tảng có báo chữ hay không: nếu có và chữ đó trùng commit vừa tới thì
    /// `TextDedup` đã về rỗng, nếu không thì giữ nguyên. Chỉ lần nhấn mà chữ CÓ THỂ qua bộ lọc chữ
    /// của đường cửa sổ (không phải phím tắt Ctrl/Logo, không phải phím có tên khác `Space`) mới
    /// thêm khả năng đó; phím tắt hay mũi tên giữ nguyên trạng thái. Bộ kiểm giữ mọi trạng thái còn
    /// khả dĩ (tối đa hai: rỗng và một trạng thái khác, vì chỉ lần nhấn `text: None` thêm trạng thái
    /// và nó chỉ thêm trạng thái rỗng) và chỉ báo lỗi khi không trạng thái nào khớp.
    pub(crate) fn check_text(&self) -> Result<(), Error> {
        let invalid = |index: usize, rule: &str| {
            Err(Error::InvalidEvent(format!(
                "input script event {index}: {rule}"
            )))
        };
        let mut possible = vec![TextDedup::default()];
        let mut index = 0;
        while let Some(entry) = self.events.get(index) {
            match entry.event() {
                Some(PlatformEvent::Key {
                    state: ButtonState::Pressed,
                    text: Some(text),
                    ..
                }) => {
                    let paired = self.events.get(index + 1);
                    match paired {
                        Some(next)
                            if !next.ime_commit
                                && next.at == entry.at
                                && matches!(next.event(), Some(PlatformEvent::TextInput(t)) if t == text) =>
                            {}
                        Some(next)
                            if next.ime_commit
                                && matches!(next.event(), Some(PlatformEvent::TextInput(t)) if t == text) =>
                        {
                            return invalid(
                                index + 1,
                                "an IME commit repeating the text the key press just before it \
                                 reported is swallowed by the window path; drop the commit or \
                                 change its order or text (rule b)",
                            );
                        }
                        _ => {
                            return invalid(
                                index,
                                "a key press with text must be followed, at the same time and \
                                 with nothing in between, by TextInput with that text added with \
                                 `with` or `push` (rule a)",
                            );
                        }
                    }
                    possible.retain_mut(|dedup| dedup.accept_key(text.clone()).is_some());
                    possible.dedup();
                    if possible.is_empty() {
                        return invalid(
                            index,
                            "the window path drops the text of this key press because an IME \
                             commit of the same text just arrived (no key release since); give the \
                             key `text: None` and drop its TextInput (rule d)",
                        );
                    }
                    // Đã xét cả `TextInput` của phím: nó không qua `accept_ime`.
                    index += 2;
                    continue;
                }
                Some(PlatformEvent::Key {
                    state: ButtonState::Pressed,
                    key,
                    modifiers,
                    text: None,
                    ..
                }) => {
                    // Phím không chữ (hay chữ bị bộ lọc chữ loại): trạng thái giữ nguyên, vì đường
                    // cửa sổ chỉ gọi `accept_key` SAU bộ lọc chữ. Chỉ khi lần nhấn này CÓ THỂ là phím
                    // có chữ mà `TextDedup` bỏ (chữ cuối là commit IME) thì trạng thái về rỗng.
                    let reset = TextDedup::default();
                    if press_may_carry_text(key, *modifiers)
                        && possible.iter().any(TextDedup::may_drop_key_text)
                        && !possible.contains(&reset)
                    {
                        possible.push(reset);
                    }
                }
                Some(PlatformEvent::Key {
                    state: ButtonState::Released,
                    ..
                }) => possible = vec![TextDedup::default()],
                Some(PlatformEvent::TextInput(text)) => {
                    // Không ngay sau `Key` báo nó (cặp đã bị nhảy qua ở trên): văn bản độc lập, mà trên
                    // đường cửa sổ chỉ có thể là commit IME.
                    possible.retain_mut(|dedup| dedup.accept_ime(text.clone()).is_some());
                    if possible.is_empty() {
                        let rule = if entry.ime_commit {
                            "an IME commit repeating the text of the key press just before it (no \
                             key release since) is swallowed by the window path; drop the commit \
                             or change its order or text (rule b)"
                        } else {
                            "this TextInput is not the text of the key press right before it, so \
                             it is independent text, and the window path swallows independent \
                             text that repeats the key text just before it (no key release \
                             since) (rule d)"
                        };
                        return invalid(index, rule);
                    }
                    possible.dedup();
                }
                _ => {}
            }
            index += 1;
        }
        Ok(())
    }

    /// Số sự kiện trong kịch bản.
    pub fn len(&self) -> usize {
        self.events.len()
    }

    /// `true` nếu kịch bản không có sự kiện nào.
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }
}

/// Chạy headless có tuỳ chọn mở rộng (kịch bản sự kiện). Khác [`HeadlessConfig`], không phải
/// `Copy`. [`run`] tương đương `HeadlessRunner::new(config).run(app, on_frame)`.
///
/// Sự kiện kịch bản được phát sau `Resized` đầu tiên. Mỗi sự kiện kịch bản tính vào
/// [`HeadlessConfig::max_events`]. Một `Resized` trong kịch bản đổi kích thước và hệ số tỉ lệ của
/// các khung vẽ sau đó.
///
/// # Thứ tự phát
///
/// Mọi việc đang chờ (sự kiện kịch bản, hẹn giờ, `Woken`, lượt phát texture, khung `RedrawRequested`) có một **mốc**
/// và một **dấu tạo**. Mỗi bước, driver đọc lại đồng hồ và mọi nguồn rồi phát đúng MỘT việc: việc
/// có cặp `(mốc, dấu tạo)` nhỏ nhất trong các việc có mốc `<= bây giờ` và `<= duration`. Thứ tự này
/// giữ cả khi đồng hồ thật vượt qua nhiều mốc cùng lúc (vd. một callback chạy lâu): hẹn 10 ms luôn
/// tới trước sự kiện kịch bản 20 ms, và hẹn do một callback vừa tạo được xếp đúng chỗ ngay ở bước
/// sau.
///
/// - Mốc: sự kiện kịch bản là mốc của nó; hẹn giờ là deadline. Khung xin trong một callback có mốc
///   là lúc callback đó bắt đầu (đồng hồ đọc ngay trước callback); khung do
///   `request_redraw_after`/`request_redraw_at` có mốc là deadline của hẹn; khung và `Woken` xin
///   qua `Proxy` có mốc là lúc driver nhận yêu cầu (đầu mỗi bước). Ở `RedrawMode::Continuous`,
///   khung xin trong `RedrawRequested` có mốc không sớm hơn lúc đó cộng một nhịp (khoảng 16,7 ms).
/// - Dấu tạo là thứ tự được tạo: mọi sự kiện kịch bản có trước khi chạy (giữ thứ tự đã thêm), rồi
///   hẹn giờ, khung và `Woken` theo lúc chúng được tạo. Khung xin trong một callback được tạo khi
///   callback trả về, tức sau các hẹn chính callback đó đặt. Một `Woken` đang chờ gộp mọi
///   `Proxy::wake` tới sau, cho tới khi được phát.
/// - Gộp khung: chỉ có một khung chờ. Yêu cầu khung rõ ràng (`request_redraw`, hẹn redraw,
///   `Proxy::request_redraw`) có mốc không sớm hơn mốc khung chờ thì gộp vào đó; sớm hơn thì khung
///   được ĐẶT LẠI tại mốc của yêu cầu (khung chờ luôn ở `min(mốc khung chờ, mốc yêu cầu)`, dấu tạo
///   là của yêu cầu này). Vd. ở `RedrawMode::Continuous`, sau khung 0 ms khung kế chờ tới 16,667 ms;
///   hẹn redraw đến hạn ở 5 ms đưa khung đó về 5 ms, nên với `duration` 10 ms hẹn vẫn có khung.
///   Khung do vẽ liên tục tự xin chỉ lấp chỗ trống: nó không kéo khung đã hẹn sớm lên, nên sự kiện
///   thường giữa hai khung không phá nhịp 16,667 ms.
///
/// - Cặp phím/chữ: `Key` nhấn có `text` và `TextInput` đứng liền sau nó (cùng mốc, bắt buộc bởi mục
///   "Văn bản" ở [`InputScript`]) là MỘT việc: phát trong cùng bước, như đường cửa sổ phát cả hai
///   trong một callback winit. Không hẹn giờ hay khung nào chen giữa, kể cả hẹn vào quá khứ do
///   callback của phím đặt; phím làm app thoát thì `TextInput` không được phát. Mỗi sự kiện của cặp
///   vẫn tính riêng vào [`HeadlessConfig::max_events`].
///
/// - Clipboard: kết quả `Context::request_clipboard_text` (`PlatformEvent::ClipboardText`) không phải
///   việc đang chờ: nó được phát ngay sau callback đã xin, trong cùng bước, trừ khi callback đó gọi
///   `exit`. Clipboard là bộ nhớ của lần chạy (bắt đầu rỗng), không chạm clipboard của hệ thống; luôn
///   coi là có focus, cổng cử chỉ vẫn áp (chỉ `Key`/`PointerButton` của kịch bản được đọc).
///
/// - Texture: callback để lại thao tác texture chưa báo thì hẹn một **lượt phát** `PlatformEvent::TextureStatus`, có mốc
///   là lúc callback đó bắt đầu và dấu tạo là lúc nó trả về (trước khung mà chính nó xin). Mỗi sự kiện của lượt là một bước.
///   Thao tác mà callback gửi trong lúc nhận sự kiện của lượt thuộc lượt sau, nên ứng dụng cập nhật texture ở mỗi sự kiện
///   không chặn các việc cùng mốc khác. Không cần vẽ khung nào.
///
/// Hệ quả khi hòa mốc: kịch bản trước hẹn giờ, hẹn giờ và khung theo thứ tự tạo. Giới hạn công bằng:
/// khi một khung đang chờ đã tới mốc, chỉ những việc có sẵn lúc nó được xin (hoặc tạo sau nhưng có
/// mốc sớm hơn hẳn, chỉ có được bằng `set_timer_at` vào quá khứ) mới đi trước nó; hẹn mới đặt bằng
/// `set_timer_after` (kể cả `0 ms`) luôn đi sau. Vì vậy app tự hẹn lại `0 ms` và xin khung ở mỗi
/// lần hẹn vẫn nhận khung (sau mỗi hai hẹn), không chạy tới `Error::Budget` mà không có khung nào.
///
/// Việc có mốc sau `duration` không bao giờ được phát, kể cả khi đồng hồ thật đã vượt `duration`.
/// Chạy dừng khi không còn việc nào phát được và đồng hồ đã tới `duration`. Không có việc nào đến
/// hạn thì driver chờ tới mốc nhỏ nhất (hoặc `duration`); ở [`TimeMode::Virtual`] đồng hồ ảo nhảy
/// thẳng tới đó, nên kịch bản chỉ gồm sự kiện kịch bản, hẹn giờ và `Proxy` gọi trong callback của
/// app cho kết quả xác định. Yêu cầu `Proxy` từ luồng khác được nhận ở đầu mỗi bước, và lúc nó tới
/// so với các bước của driver do lịch chạy luồng quyết định, không do đồng hồ ảo: kết quả chỉ xác
/// định nếu luồng đó tự đồng bộ với driver (vd. chỉ gọi sau khi nhận một sự kiện đã phát).
///
/// # Mất GPU
///
/// GPU mất thật (driver khởi động lại, thiết bị bị huỷ) thì runner tạo lại bộ vẽ như cửa sổ, giữa hai bước. Ứng dụng nhận
/// `Frame(GpuError(Error::DeviceLost(..)))` một lần, `TextureStatus` của các texture còn chờ, rồi [`PlatformEvent::GpuRestored`]
/// (nạp lại texture ở đây) và một `RedrawRequested`. Tạo chưa được thì runner thử lại vài lần, thưa dần, theo đồng hồ của lần
/// chạy: ở [`TimeMode::Virtual`] các lần thử đi liền nhau, không chờ thật. Lúc đó các việc khác vẫn được phát, trừ khung.
///
/// Thôi thử thì ứng dụng nhận [`PlatformEvent::GpuUnavailable`], rồi [`run`](Self::run) trả chính lỗi đó. Hết `duration` khi GPU
/// chưa có lại thì `run` trả [`Error::DeviceLost`]. Ứng dụng gọi `exit` thì `run` trả `Ok`, trừ khi chính khung
/// được vẽ trong lần gọi đó mất GPU: khi đó `run` trả [`Error::DeviceLost`]. GPU hết bộ nhớ trong một khung vẫn
/// kết thúc lần chạy bằng [`Error::Budget`], kể cả khi thiết bị mất theo.
///
/// Cảnh báo: hết kịch bản, không còn hẹn giờ và `duration = None` ở chế độ ảo thì vòng lặp chờ
/// `Proxy::wake` mãi. Đặt `duration` hoặc để app gọi `exit`.
///
/// ```
/// use std::time::Duration;
/// use macon_engine::geometry::Size;
/// use macon_engine::headless::{HeadlessConfig, HeadlessRunner, InputScript, TimeMode};
/// use macon_engine::platform::{App, Context, PlatformEvent};
///
/// struct Quit;
/// impl App for Quit {
///     fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
///         if matches!(event, PlatformEvent::TextInput(_)) {
///             ctx.exit();
///         }
///     }
/// }
///
/// let config = HeadlessConfig::new(Size::new(64.0, 48.0)).with_time(TimeMode::Virtual);
/// let script = InputScript::new()
///     .type_text(Duration::from_millis(5), "a", Duration::ZERO)
///     .unwrap();
/// // Nhánh `Err` (máy không có font hệ thống) vẫn hợp lệ ở đây.
/// let _ = HeadlessRunner::new(config)
///     .with_script(script)
///     .run(Quit, |_image| {});
/// ```
#[must_use]
pub struct HeadlessRunner {
    config: HeadlessConfig,
    script: InputScript,
}

impl HeadlessRunner {
    /// Runner với `config` và kịch bản rỗng.
    pub fn new(config: HeadlessConfig) -> Self {
        Self {
            config,
            script: InputScript::new(),
        }
    }

    /// Đặt kịch bản sự kiện (thay kịch bản đã đặt trước đó).
    pub fn with_script(mut self, script: InputScript) -> Self {
        self.script = script;
        self
    }

    /// Chạy `app` như [`run`], kèm kịch bản đã đặt.
    ///
    /// Trên `wasm32`, `TimeMode::Real` trả `Error::EventLoop` ngay (chưa hỗ trợ trên web, ADR 0018 E-W1): nó chờ
    /// bằng `Condvar`, chặn luồng. Vẽ cần `OffscreenRenderer`, cũng chưa có trên web.
    ///
    /// `TimeMode::Virtual` cũng còn một chỗ chờ `Condvar`: khi app chưa `exit`, `duration` là `None` và không còn
    /// việc nào có mốc (hẹn, khung xin vẽ, sự kiện kịch bản), runner chờ `wake` từ luồng khác. Trên `wasm32` chỗ
    /// đó có thể panic hoặc chặn luồng; trên web hãy đặt `duration` hoặc bảo đảm app gọi `exit`. Bỏ chỗ chờ này
    /// là việc của E-W2 (scheduler hợp tác, ADR 0018 QĐ-4).
    ///
    /// Khung có primitive bị bỏ vì ngân sách kết thúc lần chạy bằng [`Error::Budget`], khác cửa sổ: xem [`run`].
    pub fn run(self, app: impl App, on_frame: impl FnMut(&Image)) -> Result<(), Error> {
        let Self { config, script } = self;
        match config.time {
            TimeMode::Real if cfg!(target_arch = "wasm32") => {
                Err(Error::EventLoop(crate::error::WEB_UNSUPPORTED.into()))
            }
            TimeMode::Real => drive(config, script, app, on_frame, &RealPacer),
            TimeMode::Virtual => drive(
                config,
                script,
                app,
                on_frame,
                &VirtualPacer(ManualClock::new()),
            ),
        }
    }
}

/// Chạy `app` không cửa sổ tới khi nó gọi `exit` hoặc hết `config.duration`. Mỗi khung có
/// `draw`/`clear` được vẽ bằng `OffscreenRenderer` (tạo lười ở khung đầu tiên hoặc ở lần tạo texture đầu tiên) và đưa cho
/// `on_frame`. App không bao giờ vẽ và không tạo texture thì không cần adapter GPU.
///
/// Khung có primitive bị bỏ vì ngân sách ([`Diagnostics::over_budget`](crate::Diagnostics::over_budget) tăng) làm
/// `run` trả [`Error::Budget`] ở chính khung đó, và khung đó không tới `on_frame`. Áp cho mọi loại primitive không vừa
/// [`ResourceBudget`](crate::ResourceBudget), và cho path quá phức tạp (vượt trần công, đỉnh hay chỉ số của một path)
/// dù ngân sách còn chỗ. Cửa sổ thì khác: nó bỏ primitive đó, đếm và vẫn hiển thị khung. Path chỉ bị hoãn vì hết công
/// của khung (`Diagnostics::paths_deferred`) không phải lỗi: runner tự xin khung sau, như cửa sổ.
///
/// Cần bơm sự kiện input vào app thì dùng [`HeadlessRunner`] với [`InputScript`].
pub fn run(
    config: HeadlessConfig,
    app: impl App,
    on_frame: impl FnMut(&Image),
) -> Result<(), Error> {
    HeadlessRunner::new(config).run(app, on_frame)
}

fn drive(
    config: HeadlessConfig,
    script: InputScript,
    app: impl App,
    on_frame: impl FnMut(&Image),
    pacer: &impl Pacer,
) -> Result<(), Error> {
    drive_with(config, script, app, on_frame, pacer, TextSystem::new)
}

/// Như [`drive`] nhưng `text` dựng `TextSystem` (gọi sau khi kiểm kịch bản): test dùng
/// `TextSystem::deterministic` để không phụ thuộc font hệ thống.
fn drive_with(
    config: HeadlessConfig,
    script: InputScript,
    app: impl App,
    on_frame: impl FnMut(&Image),
    pacer: &impl Pacer,
    text: impl FnOnce() -> Result<TextSystem, Error>,
) -> Result<(), Error> {
    drive_with_clipboard(
        config,
        script,
        app,
        on_frame,
        pacer,
        text,
        MemoryClipboard::default(),
    )
}

/// Như [`drive_with`] nhưng có thể thay clipboard (test dùng bản đếm lời gọi để kiểm backend có bị chạm).
fn drive_with_clipboard(
    config: HeadlessConfig,
    script: InputScript,
    app: impl App,
    on_frame: impl FnMut(&Image),
    pacer: &impl Pacer,
    text: impl FnOnce() -> Result<TextSystem, Error>,
    clipboard: impl ClipboardBackend,
) -> Result<(), Error> {
    let wake = Arc::new(Wake::default());
    let proxy = Proxy::new(HeadlessWaker(wake.clone()));
    let start = pacer.now();
    let end = config
        .duration
        .map(|d| {
            start
                .checked_add(d)
                .ok_or_else(|| Error::Budget("headless duration overflows Instant".into()))
        })
        .transpose()?;
    // Mọi mốc qua `checked_add` trước (mốc tràn là `Error::Budget`), rồi mới kiểm văn bản; kịch bản
    // không bị sửa: mỗi sự kiện của nó được phát nguyên văn.
    let marks = script
        .events
        .iter()
        .map(|entry| {
            start
                .checked_add(entry.at)
                .ok_or_else(|| Error::Budget("headless script time overflows Instant".into()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    script.check_text()?;
    let mut script = marks
        .into_iter()
        .zip(script.events)
        .map(|(when, entry)| (when, entry.step))
        .collect::<VecDeque<_>>();
    let mut text = text()?;
    // Sổ cái bộ nhớ của runner (ADR 0017 QĐ-12): cache chữ đăng ký ngay, pool viewport khi có bộ vẽ.
    let memory = MemoryLedger::new();
    text.attach_memory(&memory)
        .map_err(|e| Error::Budget(e.to_string()))?;
    let mut resources = HeadlessResources::new(
        OffscreenConfig::new()
            .with_prefer_software(config.prefer_software)
            .with_msaa(config.msaa),
    );
    // Lỗi texture mốc 0 đứng đầu kịch bản phải trúng cả texture tạo ở `Resized` đầu, vốn phát trước mọi mục kịch bản.
    while let Some((when, ScriptStep::FailTexture(failure))) = script.front()
        && *when == start
    {
        resources.fail_texture(*failure);
        script.pop_front();
    }
    let mut driver = Driver {
        config,
        size: config.size,
        scale_factor: config.scale_factor,
        safe_area: EdgeInsets::ZERO,
        system_theme: None,
        script,
        app,
        on_frame,
        pacer,
        proxy: proxy.clone(),
        text,
        memory,
        clipboard,
        resources,
        profiler: FrameProfiler::default(),
        state: LoopState::default(),
        timers: Timers::default(),
        frame: None,
        woken: None,
        turn: None,
        next_turn: None,
        created: 0,
        events: 0,
    };
    let result = driver.run(&wake, end);
    proxy.close();
    result
}

/// Dấu tạo của một việc đang chờ (xem "Thứ tự phát" ở [`HeadlessRunner`]); so sánh theo thứ tự
/// được tạo. `timers` là số hẹn đã cấp tính tới lúc tạo, `local` đếm khung và `Woken` của driver.
///
/// - Sự kiện kịch bản: `(0, 0)`, trước mọi thứ khác (thứ tự giữa chúng là thứ tự hàng đợi).
/// - Hẹn có số thứ tự tạo `k`: `(k + 1, 0)`.
/// - Khung/`Woken` tạo khi đã cấp `w` hẹn: `(w, l)` với `l >= 1` tăng dần.
///
/// Hẹn `k` tạo trước khung `(w, l)` khi và chỉ khi `k < w`, tức `(k + 1, 0) < (w, l)`; tạo sau
/// khi `k >= w`, tức `(k + 1, 0) > (w, l)`. Nên so cặp này đúng là so thứ tự tạo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Stamp {
    timers: u64,
    local: u64,
}

impl Stamp {
    const SCRIPT: Self = Self {
        timers: 0,
        local: 0,
    };

    fn timer(seq: u64) -> Self {
        Self {
            timers: seq.saturating_add(1),
            local: 0,
        }
    }
}

/// Khung hoặc `Woken` đang chờ: mốc và dấu tạo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Pending {
    mark: Instant,
    stamp: Stamp,
}

/// Nguồn của việc được chọn ở một bước.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Script,
    Timer,
    Woken,
    /// Một sự kiện của lượt phát texture.
    Texture,
    Frame,
}

struct Driver<'p, A, F, P, C> {
    config: HeadlessConfig,
    /// Kích thước (dp) và hệ số tỉ lệ hiện hành; đổi khi kịch bản phát `Resized`.
    size: Size,
    scale_factor: f32,
    /// Vùng an toàn cho `Context`; đổi khi kịch bản phát `SafeAreaChanged`.
    safe_area: EdgeInsets,
    /// Theme hệ thống cho `Context`; đổi khi kịch bản phát `SystemThemeChanged`.
    system_theme: Option<SystemTheme>,
    /// Mục kịch bản chưa tới lượt, đã đổi sang mốc `Instant`, tăng dần.
    script: VecDeque<(Instant, ScriptStep)>,
    app: A,
    on_frame: F,
    pacer: &'p P,
    proxy: Proxy,
    text: TextSystem,
    /// Sổ cái bộ nhớ của runner; `Context` mượn nó, cache chữ và pool viewport đăng ký vào nó.
    memory: MemoryLedger,
    /// Clipboard trong bộ nhớ của lần chạy (bắt đầu rỗng); không bao giờ chạm clipboard của hệ thống.
    clipboard: C,
    /// Bộ vẽ (tạo lười), cấu hình và ngân sách của nó; `Context` mượn nó cho các lời gọi texture.
    resources: HeadlessResources,
    /// Id khung và `FrameStats` (ADR 0017 QĐ-14.1): mỗi `RedrawRequested` là một lần thử, như cửa sổ.
    profiler: FrameProfiler,
    state: LoopState,
    timers: Timers,
    /// Khung `RedrawRequested` đang chờ (nhiều yêu cầu gộp thành một).
    frame: Option<Pending>,
    /// `Woken` đang chờ (nhiều `Proxy::wake` gộp thành một).
    woken: Option<Pending>,
    /// Lượt phát texture đang chạy và mốc báo cáo của nó.
    turn: Option<(Pending, u64)>,
    /// Lượt phát kế tiếp: callback đầu tiên để lại việc sau lượt đang chạy tạo nó.
    next_turn: Option<Pending>,
    /// Số khung, `Woken` và lượt phát đã tạo: phần `local` của [`Stamp`].
    created: u64,
    /// Số sự kiện đã phát (so với `config.max_events`).
    events: u64,
}

impl<A: App, F: FnMut(&Image), P: Pacer, C: ClipboardBackend> Driver<'_, A, F, P, C> {
    /// Phát một sự kiện cho app và áp lệnh. Trả `true` nếu app yêu cầu thoát.
    fn deliver(&mut self, event: PlatformEvent) -> Result<bool, Error> {
        self.events += 1;
        if self.events > self.config.max_events {
            return Err(Error::Budget(format!(
                "headless app received more than {} events (app requests frames or timers \
                 without end; raise HeadlessConfig::max_events if intended)",
                self.config.max_events
            )));
        }
        let is_redraw = event == PlatformEvent::RedrawRequested;
        // Cache bị drop mà chưa hủy đăng ký: trả hạn mức trước khi app chạy.
        self.memory.sweep_orphans();
        // Áp lực do kịch bản đưa vào: hạ hạn mức và cho cache của engine đuổi TRƯỚC khi app nhận.
        if let PlatformEvent::MemoryPressure(level) = &event
            && apply_pressure(&mut self.memory, *level).is_some()
        {
            self.fit_engine_caches();
        }
        if let PlatformEvent::SafeAreaChanged { insets } = &event {
            self.safe_area = *insets;
        }
        if let PlatformEvent::SystemThemeChanged { theme } = &event {
            self.system_theme = Some(*theme);
        }
        let origin = EventOrigin::of(&event);
        // Lúc callback bắt đầu: `Context::now` của app và mốc của khung callback này xin.
        let now = self.pacer.now();
        // Lần thử khung bắt đầu trước khi app được gọi (QĐ-14.1). Thời gian đo bằng đồng hồ thật kể cả ở
        // `TimeMode::Virtual`: đó là chi phí CPU thật.
        let attempt = is_redraw.then(|| {
            let level = self.profiler.level();
            self.profiler
                .begin(Instant::now, TextCounters::read(Some(&self.text), level))
        });
        let frame_stats = self.profiler.last();
        let mut ctx = Context::new(
            &mut self.text,
            &mut self.memory,
            &mut self.timers,
            &self.proxy,
            now,
        );
        ctx.frame_stats = frame_stats;
        ctx.frame_attempt = attempt;
        ctx.safe_area = self.safe_area;
        ctx.system_theme = self.system_theme;
        ctx.stats = self.resources.stats();
        self.resources.set_profile_level(self.profiler.level());
        ctx.resources = Some(&mut self.resources);
        self.app.event(event, &mut ctx);
        let mut commands = ctx.into_commands();
        // Bộ vẽ vừa tạo trong callback vào sổ của runner trước mọi việc khác (H2).
        self.resources.attach_memory(&self.memory)?;
        // Thao tác texture chưa báo: hẹn lượt phát, trừ phần mà lượt đang chạy sẽ phát.
        let covered = self.turn.map_or(0, |(_, until)| until);
        if self.next_turn.is_none() && self.resources.has_work(covered) {
            self.next_turn = Some(self.pending(now));
        }
        // Headless luôn coi là có focus (ADR 0016 QĐ-8); cổng cử chỉ vẫn áp theo loại sự kiện. App đã gọi
        // `exit` thì vẫn ghi nhưng không đọc: phản hồi sẽ bị bỏ, nên không chạm backend vô ích.
        let clipboard_reply = apply_clipboard(
            &mut self.clipboard,
            commands.clipboard_write.take(),
            commands.clipboard_read && !commands.exit,
            origin,
            true,
        );
        let clipboard_files = read_clipboard_files(
            &mut self.clipboard,
            commands.clipboard_files && !commands.exit,
            origin,
            true,
        );
        if let Some(budget) = commands.budget {
            self.resources.set_budget(budget);
        }
        if let Some(profile) = commands.memory_profile.take()
            && profile != self.memory.memory_profile()
        {
            self.memory.set_memory_profile(profile);
        }
        // Hạn mức có thể vừa giảm trong callback (app đăng ký cache cùng loại, đổi trọng số, đổi hồ
        // sơ): cache của engine cắt về hạn mức mới ngay, trước khung kế tiếp.
        self.fit_engine_caches();
        let settled_draw = settle(is_redraw, &mut commands);
        // Yêu cầu khung rõ ràng (khác khung tự xin vì đang vẽ liên tục): được kéo khung chờ sớm lên.
        let explicit_redraw = commands.redraw && !commands.exit;
        let (drawn, work) = if settled_draw {
            self.draw_frame(attempt, &mut commands)
        } else {
            (Ok(None), FrameWork::default())
        };
        if let Some(id) = attempt {
            let outcome = match &drawn {
                Ok(Some(_)) => FrameAttemptOutcome::Presented,
                Ok(None) => FrameAttemptOutcome::NotDrawn,
                Err(_) => FrameAttemptOutcome::Failed,
            };
            debug_assert_eq!(self.profiler.current(), Some(id));
            let level = self.profiler.attempt_level();
            let text = TextCounters::read(Some(&self.text), level);
            self.profiler.finish(outcome, work, text, Instant::now);
        }
        // Áp mức đo SAU khi lần thử này kết thúc: lệnh hoãn, có hiệu lực từ lần thử kế tiếp.
        if let Some(level) = commands.profile_level {
            self.profiler.set_level(level);
        }
        match drawn {
            Ok(Some(image)) => (self.on_frame)(&image),
            Ok(None) => {}
            // GPU mất: khung này không có ảnh; vòng phát báo ứng dụng và thay bộ vẽ (`serve_gpu`).
            // App vừa gọi `exit` thì không còn vòng nào để báo, nên khung mất GPU này là lỗi của lần chạy.
            Err(Error::DeviceLost(_)) if self.resources.broken().is_some() && !commands.exit => {}
            Err(e) => return Err(e),
        }
        // Khung vừa vẽ có path bị hoãn và van còn cho xin (WP-PATH I-P11): tự xin khung kế tiếp, như cửa sổ.
        let path_frame = settled_draw
            && self
                .resources
                .renderer
                .as_ref()
                .is_some_and(OffscreenRenderer::wants_path_frame);
        let outcome = self.state.apply(
            &Commands {
                clear: None,
                list: None,
                ..commands
            },
            true,
            path_frame,
        );
        if outcome.request_redraw {
            let mut mark = now;
            // Vẽ liên tục: khung kế tiếp không sớm hơn một nhịp sau khung này.
            if is_redraw
                && self.state.is_continuous()
                && let Some(paced) = self.pacer.now().checked_add(CONTINUOUS_INTERVAL)
            {
                mark = mark.max(paced);
            }
            if explicit_redraw {
                self.request_frame(mark);
            } else if self.frame.is_none() {
                // Khung tự xin vì đang vẽ liên tục chỉ lấp chỗ trống, không kéo khung đã hẹn sớm lên:
                // nếu không, mọi sự kiện thường giữa hai khung sẽ phá nhịp.
                self.frame = Some(self.pending(mark));
            }
        }
        if outcome.exit {
            return Ok(true);
        }
        // Kết quả đọc clipboard phát ngay, trong cùng bước, trước mọi việc đang chờ khác. Yêu cầu đọc
        // trong chính `ClipboardText` không có kết quả (xem `apply_clipboard`), nên đệ quy sâu tối đa 1.
        for reply in clipboard_reply.into_iter().chain(clipboard_files) {
            if self.deliver(reply)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Vẽ khung của lần thử `attempt` bằng `OffscreenRenderer` (tạo lười ở khung đầu); trả kèm bộ đếm của
    /// lần thử. `Ok(None)` nếu không có lần thử (không xảy ra: `settle` chỉ cho vẽ trong `RedrawRequested`).
    fn draw_frame(
        &mut self,
        attempt: Option<u64>,
        commands: &mut Commands,
    ) -> (Result<Option<Image>, Error>, FrameWork) {
        let Some(attempt) = attempt else {
            return (Ok(None), FrameWork::default());
        };
        // Nguồn thời gian của vòng lặp (ảo ở `TimeMode::Virtual`) cũng là đồng hồ của pool target (WP-RT1 3.2).
        let pacer = self.pacer;
        let ready = self
            .resources
            .renderer_or_create()
            .map(drop)
            .and_then(|()| self.resources.attach_memory(&self.memory));
        if let Err(e) = ready {
            return (Err(e), FrameWork::default());
        }
        let Some(renderer) = &mut self.resources.renderer else {
            return (Ok(None), FrameWork::default());
        };
        let list = commands.list.take().unwrap_or_default();
        let (result, work) = renderer.render_attempt(
            attempt,
            self.profiler.attempt_level(),
            &list,
            self.size,
            self.scale_factor,
            commands.clear.unwrap_or(Color::BLACK),
            Some(&mut self.text),
            &|| pacer.now(),
        );
        if result.is_ok() {
            // Đối chiếu cache chữ với sổ mỗi khung (phần dựng lười).
            self.text.reconcile_memory();
        }
        (result.map(Some), work)
    }

    /// Cho cache của engine (chữ, pool viewport) đuổi về dưới hạn mức hiện tại của sổ, đồng bộ.
    fn fit_engine_caches(&mut self) {
        self.text.fit_memory();
        let pacer = self.pacer;
        if let Some(renderer) = &mut self.resources.renderer {
            renderer.fit_memory(|| pacer.now());
        }
    }

    /// Yêu cầu khung rõ ràng có mốc `mark`. Chưa có khung chờ, hoặc `mark` sớm hơn mốc khung chờ
    /// thì khung được (đặt lại) tại `mark`; ngược lại gộp vào khung chờ. Kết quả: khung chờ luôn ở
    /// `min(mốc khung chờ, mốc yêu cầu)`. Khung đặt lại lấy dấu tạo mới (mốc của nó đến từ yêu
    /// cầu này).
    fn request_frame(&mut self, mark: Instant) {
        if self.frame.is_none_or(|f| mark < f.mark) {
            self.frame = Some(self.pending(mark));
        }
    }

    /// Một khung hoặc `Woken` mới có mốc `mark`, dấu tạo lấy ngay lúc này (xem [`Stamp`]).
    fn pending(&mut self, mark: Instant) -> Pending {
        self.created += 1;
        Pending {
            mark,
            stamp: Stamp {
                timers: self.timers.issued(),
                local: self.created,
            },
        }
    }

    /// Nhận yêu cầu từ `Proxy` (luồng khác, hoặc app gọi `Proxy` trong callback): `Woken` rồi khung,
    /// cả hai có mốc `now`. Yêu cầu gộp vào việc cùng loại đang chờ, nếu có.
    fn take_proxy_requests(&mut self, now: Instant) {
        let requests = self.proxy.take();
        if requests.woken && self.woken.is_none() {
            self.woken = Some(self.pending(now));
        }
        if requests.redraw {
            self.request_frame(now);
        }
    }

    /// Việc kế tiếp theo `(mốc, dấu tạo)` trong cả năm nguồn, chưa xét đã đến hạn hay chưa. Đọc lại
    /// nguồn mỗi lần gọi, nên thấy cả việc callback trước vừa tạo.
    fn next(&mut self) -> Option<(Instant, Source)> {
        let script = self
            .script
            .front()
            .map(|(at, _)| (*at, Stamp::SCRIPT, Source::Script));
        let timer = self
            .timers
            .peek()
            .map(|(at, seq)| (at, Stamp::timer(seq), Source::Timer));
        let woken = self.woken.map(|w| (w.mark, w.stamp, Source::Woken));
        let turn = self.turn.map(|(turn, _)| turn).or(self.next_turn);
        let texture = turn.map(|t| (t.mark, t.stamp, Source::Texture));
        // Chưa có lại GPU thì khung đợi, như ở cửa sổ; mọi lời xin gộp thành khung sau `GpuRestored`.
        let frame = self.frame.filter(|_| self.resources.lost().is_none());
        let frame = frame.map(|f| (f.mark, f.stamp, Source::Frame));
        [script, timer, woken, texture, frame]
            .into_iter()
            .flatten()
            .min_by_key(|(mark, stamp, _)| (*mark, *stamp))
            .map(|(mark, _, source)| (mark, source))
    }

    /// Phát đúng một việc từ `source` (đã chọn bởi [`next`](Self::next)). Trả `true` nếu app yêu
    /// cầu thoát. Hẹn redraw không phát gì cho app: nó chỉ tạo khung (mốc là deadline của hẹn).
    fn step(&mut self, mark: Instant, source: Source) -> Result<bool, Error> {
        match source {
            Source::Script => {
                let event = match self.script.pop_front() {
                    Some((_, ScriptStep::Event(event))) => event,
                    Some((_, ScriptStep::FailTexture(failure))) => {
                        self.resources.fail_texture(failure);
                        return Ok(false);
                    }
                    None => return Ok(false),
                };
                if let PlatformEvent::Resized { size, scale_factor } = &event {
                    self.size = *size;
                    self.scale_factor = *scale_factor;
                }
                if matches!(event, PlatformEvent::Frame(_)) {
                    return self.lose_gpu(event);
                }
                // Chữ của phím (`InputScript::check_text` bảo đảm `TextInput` đứng ngay sau, cùng
                // mốc): như đường cửa sổ (`dispatch_in_order`), phát trong CÙNG bước, nên không hẹn
                // giờ hay khung nào chen giữa, kể cả hẹn vào quá khứ do callback của phím đặt.
                // Phím làm app thoát thì không phát `TextInput`.
                let paired = matches!(
                    &event,
                    PlatformEvent::Key {
                        state: ButtonState::Pressed,
                        text: Some(_),
                        ..
                    }
                );
                if self.deliver(event)? {
                    return Ok(true);
                }
                if paired
                    && self.script.front().is_some_and(|(_, next)| {
                        matches!(next, ScriptStep::Event(PlatformEvent::TextInput(_)))
                    })
                    && let Some((_, ScriptStep::Event(text))) = self.script.pop_front()
                {
                    return self.deliver(text);
                }
                Ok(false)
            }
            Source::Timer => match self.timers.pop_next() {
                Some((id, TimerKind::Notify)) => self.deliver(PlatformEvent::Timer(id)),
                Some((_, TimerKind::Redraw)) => {
                    self.request_frame(mark);
                    Ok(false)
                }
                None => Ok(false),
            },
            Source::Woken => {
                self.woken = None;
                self.deliver(PlatformEvent::Woken)
            }
            Source::Texture => {
                let until = match (self.turn, self.next_turn) {
                    (Some((_, until)), _) => until,
                    (None, Some(pending)) => {
                        self.next_turn = None;
                        let until = self.resources.open_turn();
                        self.turn = Some((pending, until));
                        until
                    }
                    (None, None) => return Ok(false),
                };
                if let Some(event) = self.resources.next_event(until) {
                    return self.deliver(event);
                }
                self.turn = None;
                Ok(false)
            }
            Source::Frame => {
                // Gỡ trước khi phát: khung xin trong chính `RedrawRequested` là một khung mới.
                self.frame = None;
                self.deliver(PlatformEvent::RedrawRequested)
            }
        }
    }

    /// Mất GPU theo kịch bản rồi có lại, theo thứ tự của cửa sổ (`serve_gpu`, `platform/gpu_slot.rs`). `lost` là sự kiện báo mất.
    fn lose_gpu(&mut self, lost: PlatformEvent) -> Result<bool, Error> {
        // GPU đã mất thật và chưa có lại: không còn gì để mất.
        if self.resources.lost().is_some() {
            return Ok(false);
        }
        self.resources.lose();
        if self.report_loss(lost)? {
            return Ok(true);
        }
        self.resources.restore()?;
        self.gpu_restored()
    }

    /// Thay bộ vẽ đã mất GPU thật, và chạy lần thử tạo lại đã đến hạn; vòng phát gọi nó giữa hai bước. Cùng thứ tự với
    /// `serve_gpu` của cửa sổ. Khác cửa sổ: thôi thử thì lần chạy kết thúc bằng lỗi đó, vì không có lúc nào người dùng quay lại.
    /// Trả `true` nếu app yêu cầu thoát.
    fn serve_gpu(&mut self) -> Result<bool, Error> {
        if let Some(reason) = self.resources.broken() {
            let lost = PlatformEvent::Frame(FrameOutcome::GpuError(reason.clone()));
            if self.report_loss(lost)? {
                return Ok(true);
            }
            if let Err(error) = self.resources.discard(reason, self.pacer.now()) {
                eprintln!("macon-engine: giving up on the lost GPU: {error}");
                return self.give_up(error);
            }
        }
        let pacer = self.pacer;
        match self.resources.try_restore(|| pacer.now()) {
            Restore::Waiting => Ok(false),
            Restore::Restored => self.gpu_restored(),
            Restore::GaveUp(error) => self.give_up(error),
        }
    }

    /// Báo ứng dụng rằng engine thôi thử, rồi kết thúc lần chạy bằng `error`, trừ khi ứng dụng tự thoát.
    fn give_up(&mut self, error: Error) -> Result<bool, Error> {
        if self.deliver(PlatformEvent::GpuUnavailable(error.clone()))? {
            return Ok(true);
        }
        Err(error)
    }

    /// Báo ứng dụng GPU đã mất, bằng `lost`. Trả `true` nếu app yêu cầu thoát.
    fn report_loss(&mut self, lost: PlatformEvent) -> Result<bool, Error> {
        if self.deliver(lost)? {
            return Ok(true);
        }
        // Kết quả texture còn chờ phải tới ứng dụng trước khi kho texture bị thả cùng bộ vẽ.
        let until = self.resources.open_turn();
        while let Some(event) = self.resources.next_event(until) {
            if self.deliver(event)? {
                return Ok(true);
            }
        }
        // Lượt phát đang dở là của bộ vẽ cũ.
        self.turn = None;
        self.next_turn = None;
        Ok(false)
    }

    /// Bộ vẽ mới vào sổ của runner, rồi ứng dụng nhận `GpuRestored` và một khung. Trả `true` nếu app yêu cầu thoát.
    fn gpu_restored(&mut self) -> Result<bool, Error> {
        self.resources.attach_memory(&self.memory)?;
        if self.deliver(PlatformEvent::GpuRestored)? {
            return Ok(true);
        }
        let now = self.pacer.now();
        self.request_frame(now);
        Ok(false)
    }

    /// Vòng phát duy nhất. Mỗi bước: nhận yêu cầu `Proxy`, đọc lại đồng hồ, chọn việc kế tiếp theo
    /// [`next`](Self::next); nếu nó đã đến hạn (mốc `<= now` và `<= end`) thì phát đúng việc đó rồi
    /// quay lại đầu vòng. Không có gì đến hạn: đồng hồ đã tới `end` thì dừng, chưa thì chờ tới mốc
    /// của việc kế tiếp (hoặc `end`, hoặc lần thử tạo lại GPU). Hết `end` mà GPU đã mất chưa có lại là lỗi. Quy tắc đầy đủ
    /// ở "Thứ tự phát" của [`HeadlessRunner`].
    ///
    /// Việc có mốc nhỏ nhất mà chưa đến hạn thì không việc nào đến hạn (mọi mốc khác lớn hơn hoặc
    /// bằng), nên chỉ cần xét việc kế tiếp.
    fn run(&mut self, wake: &Wake, end: Option<Instant>) -> Result<(), Error> {
        let initial = PlatformEvent::Resized {
            size: self.config.size,
            scale_factor: self.config.scale_factor,
        };
        if self.deliver(initial)? {
            return Ok(());
        }
        loop {
            if self.serve_gpu()? {
                return Ok(());
            }
            // Mất tiếp ngay trong `GpuRestored`: thay bộ vẽ trước mọi việc khác. Số lần phục hồi có hạn nên không lặp mãi.
            if self.resources.broken().is_some() {
                continue;
            }
            let now = self.pacer.now();
            self.take_proxy_requests(now);
            let next = self.next();
            if let Some((mark, source)) = next
                && mark <= now
                && end.is_none_or(|end| mark <= end)
            {
                if self.step(mark, source)? {
                    return Ok(());
                }
                continue;
            }
            if end.is_some_and(|end| now >= end) {
                return self.resources.lost().map_or(Ok(()), Err);
            }
            let attempt = self.resources.next_attempt();
            let until = [next.map(|(mark, _)| mark), attempt, end]
                .into_iter()
                .flatten()
                .min();
            self.pacer.wait(until, wake);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::conformance::{self, Ticker};
    use crate::runtime::event::RedrawMode;
    use crate::runtime::scheduler::TimerKind;

    fn virtual_config(duration: Duration) -> HeadlessConfig {
        HeadlessConfig {
            time: TimeMode::Virtual,
            duration: Some(duration),
            ..HeadlessConfig::new(conformance::size())
        }
    }

    /// Chạy; `None` nếu máy không có font (CI đặt MACON_REQUIRE_GPU thì là lỗi).
    fn run_or_skip(config: HeadlessConfig, app: impl App) -> Option<()> {
        match run(config, app, |_| panic!("app này không được vẽ")) {
            Ok(()) => Some(()),
            Err(Error::Font(e)) => {
                assert!(
                    std::env::var_os("MACON_REQUIRE_GPU").is_none(),
                    "MACON_REQUIRE_GPU set but no system fonts: {e}"
                );
                eprintln!("SKIPPED: {e}");
                None
            }
            Err(e) => panic!("{e}"),
        }
    }

    #[test]
    fn headless_gets_the_same_event_sequence_as_the_window_simulation() {
        let ticker = Ticker::default();
        let log = ticker.log.clone();
        // Không vẽ gì nên không cần GPU; `RedrawRequested` vẫn được phát.
        if run_or_skip(virtual_config(Duration::from_secs(1)), ticker).is_none() {
            return;
        }
        assert_eq!(*log.lock().unwrap(), conformance::expected());
    }

    #[test]
    fn virtual_ten_seconds_runs_to_the_end() {
        let ticker = Ticker::default();
        let log = ticker.log.clone();
        if run_or_skip(virtual_config(Duration::from_secs(10)), ticker).is_none() {
            return;
        }
        // Ticker tự dừng hẹn sau TICKS nhịp; 10 s ảo vẫn kết thúc đúng hạn.
        assert_eq!(log.lock().unwrap().len(), conformance::expected().len());
    }

    /// Ticker gọi `set_title` (đổi mỗi sự kiện, có ký tự cần lọc) ở MỌI sự kiện rồi giao cho `Ticker`.
    struct TitledTicker(Ticker, u32);
    impl App for TitledTicker {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            ctx.set_title(format!("Tiếng Việt\x1b {}", self.1));
            self.1 += 1;
            self.0.event(event, ctx);
        }
    }

    /// `set_title` hợp lệ trong headless: không lỗi, không đổi chuỗi sự kiện (không có cửa sổ để áp). Chạy
    /// hết chuỗi chuẩn (62 nhịp hẹn giờ ảo) hai lần, có và không gọi `set_title`, rồi so hai chuỗi.
    #[test]
    fn set_title_is_accepted_and_does_not_change_the_event_sequence_in_headless() {
        let plain = Ticker::default();
        let plain_log = plain.log.clone();
        if run_or_skip(virtual_config(Duration::from_secs(1)), plain).is_none() {
            // Thiếu font (chỉ được phép khi không đặt MACON_REQUIRE_GPU): `run_or_skip` đã in SKIPPED.
            eprintln!(
                "SKIPPED: set_title_is_accepted_and_does_not_change_the_event_sequence_in_headless"
            );
            return;
        }
        let titled = Ticker::default();
        let titled_log = titled.log.clone();
        run_or_skip(
            virtual_config(Duration::from_secs(1)),
            TitledTicker(titled, 0),
        )
        .expect("lần chạy thứ nhất có font thì lần này cũng có");
        let with_title = titled_log.lock().unwrap().clone();
        assert_eq!(with_title, *plain_log.lock().unwrap());
        assert_eq!(with_title, conformance::expected());
    }

    /// Chứng minh "thời gian ảo không ngủ" bằng đồng hồ ảo, không bằng đồng hồ tường: chờ 10 s ảo
    /// chỉ đẩy đồng hồ tới hẹn và trả về ngay.
    #[test]
    fn virtual_pacer_jumps_to_the_deadline_instead_of_sleeping() {
        let pacer = VirtualPacer(ManualClock::new());
        let deadline = pacer.now() + Duration::from_secs(10);
        pacer.wait(Some(deadline), &Wake::default());
        assert_eq!(pacer.now(), deadline);
    }

    /// Gọi `set_ime_allowed` ở mọi sự kiện (cả hai giá trị) rồi thoát ở sự kiện đầu.
    struct TogglesIme;
    impl App for TogglesIme {
        fn event(&mut self, _event: PlatformEvent, ctx: &mut Context) {
            ctx.set_ime_allowed(false);
            ctx.set_ime_allowed(true);
            ctx.set_ime_allowed(false);
            ctx.exit();
        }
    }

    #[test]
    fn set_ime_allowed_is_accepted_and_ignored_in_headless() {
        // Không vẽ (`run_or_skip` panic nếu có khung) và không lỗi: lệnh IME bị bỏ qua.
        run_or_skip(virtual_config(Duration::from_secs(1)), TogglesIme);
    }

    struct Recorder(Arc<Mutex<Vec<String>>>);
    impl App for Recorder {
        fn event(&mut self, event: PlatformEvent, _ctx: &mut Context) {
            self.0.lock().unwrap().push(format!("{event:?}"));
        }
    }

    #[test]
    fn real_idle_waits_without_spinning_and_ends_at_duration() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let config = HeadlessConfig {
            time: TimeMode::Real,
            duration: Some(Duration::from_millis(300)),
            ..HeadlessConfig::new(conformance::size())
        };
        let started = Instant::now();
        if run_or_skip(config, Recorder(log.clone())).is_none() {
            return;
        }
        let elapsed = started.elapsed();
        assert!(elapsed >= Duration::from_millis(300), "{elapsed:?}");
        // Rảnh: chỉ có `Resized` ban đầu, không khung, không sự kiện nào khác.
        assert_eq!(log.lock().unwrap().len(), 1, "{:?}", log.lock().unwrap());
    }

    /// Đưa `Proxy` cho một luồng nền ở `Resized`; thoát khi nhận `Woken`.
    struct WakeFromThread {
        log: Arc<Mutex<Vec<String>>>,
    }
    impl App for WakeFromThread {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            self.log.lock().unwrap().push(format!("{event:?}"));
            match event {
                PlatformEvent::Resized { .. } => {
                    let proxy = ctx.proxy();
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(100));
                        proxy.wake().unwrap();
                    });
                }
                PlatformEvent::Woken => ctx.exit(),
                _ => {}
            }
        }
    }

    #[test]
    fn wake_from_background_thread_wakes_an_idle_headless_loop() {
        for time in [TimeMode::Real, TimeMode::Virtual] {
            let log = Arc::new(Mutex::new(Vec::new()));
            let config = HeadlessConfig {
                time,
                duration: None,
                ..HeadlessConfig::new(conformance::size())
            };
            let started = Instant::now();
            let app = WakeFromThread { log: log.clone() };
            if run_or_skip(config, app).is_none() {
                return;
            }
            assert!(started.elapsed() >= Duration::from_millis(90), "{time:?}");
            let log = log.lock().unwrap();
            assert_eq!(log.len(), 2, "{log:?}");
            assert_eq!(log[1], "Woken");
        }
    }

    /// Bật vẽ liên tục; thoát sau `stop` khung.
    struct Continuous {
        frames: u32,
        stop: u32,
        log: Arc<Mutex<u32>>,
    }
    impl App for Continuous {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            match event {
                PlatformEvent::Resized { .. } => ctx.set_redraw_mode(RedrawMode::Continuous),
                PlatformEvent::RedrawRequested => {
                    self.frames += 1;
                    *self.log.lock().unwrap() = self.frames;
                    if self.frames == self.stop {
                        ctx.exit();
                    }
                }
                _ => {}
            }
        }
    }

    #[test]
    fn virtual_continuous_is_paced_and_stops_on_exit() {
        let frames = Arc::new(Mutex::new(0));
        let app = Continuous {
            frames: 0,
            stop: 30,
            log: frames.clone(),
        };
        if run_or_skip(virtual_config(Duration::from_secs(60)), app).is_none() {
            return;
        }
        assert_eq!(*frames.lock().unwrap(), 30);
    }

    #[test]
    fn virtual_continuous_without_exit_ends_at_duration_not_forever() {
        let frames = Arc::new(Mutex::new(0));
        let app = Continuous {
            frames: 0,
            stop: u32::MAX,
            log: frames.clone(),
        };
        if run_or_skip(virtual_config(Duration::from_secs(1)), app).is_none() {
            return;
        }
        // 1 s ảo ở nhịp 16,667 ms ≈ 60 khung.
        let n = *frames.lock().unwrap();
        assert!((55..=61).contains(&n), "{n}");
    }

    #[test]
    fn duration_overflow_is_an_error_not_a_panic() {
        let config = HeadlessConfig {
            time: TimeMode::Virtual,
            duration: Some(Duration::MAX),
            ..HeadlessConfig::new(conformance::size())
        };
        let r = run(config, Recorder(Arc::default()), |_| {});
        assert!(
            matches!(r, Err(Error::Budget(_)) | Err(Error::Font(_))),
            "{r:?}"
        );
    }

    /// Hẹn một khung sau 50 ms bằng `request_redraw_after`.
    struct FrameIn50(Arc<Mutex<Vec<String>>>);
    impl App for FrameIn50 {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            self.0.lock().unwrap().push(format!("{event:?}"));
            if matches!(event, PlatformEvent::Resized { .. }) {
                ctx.request_redraw_after(Duration::from_millis(50)).unwrap();
            }
        }
    }

    #[test]
    fn redraw_timer_gives_exactly_one_frame_at_its_deadline_in_headless() {
        for (duration_ms, frames) in [(49, 0), (50, 1), (5000, 1)] {
            let log = Arc::new(Mutex::new(Vec::new()));
            let config = virtual_config(Duration::from_millis(duration_ms));
            if run_or_skip(config, FrameIn50(log.clone())).is_none() {
                return;
            }
            let n = log
                .lock()
                .unwrap()
                .iter()
                .filter(|e| *e == "RedrawRequested")
                .count();
            assert_eq!(n, frames, "duration {duration_ms} ms");
        }
    }

    /// Xin khung mới mỗi lần được vẽ: không bao giờ rảnh.
    struct AlwaysRedraw;
    impl App for AlwaysRedraw {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            if matches!(
                event,
                PlatformEvent::Resized { .. } | PlatformEvent::RedrawRequested
            ) {
                ctx.request_redraw();
            }
        }
    }

    /// Hẹn lại `0 ms` mỗi lần hẹn bắn.
    struct ZeroTimer;
    impl App for ZeroTimer {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            if matches!(
                event,
                PlatformEvent::Resized { .. } | PlatformEvent::Timer(_)
            ) {
                ctx.set_timer_after(Duration::ZERO).unwrap();
            }
        }
    }

    fn font_skip(r: &Result<(), Error>) -> bool {
        matches!(r, Err(Error::Font(_))) && std::env::var_os("MACON_REQUIRE_GPU").is_none()
    }

    #[test]
    fn virtual_app_that_always_requests_a_frame_is_stopped_by_max_events() {
        let config = HeadlessConfig {
            max_events: 1_000,
            ..virtual_config(Duration::from_secs(1))
        };
        let r = run(config, AlwaysRedraw, |_| {});
        if font_skip(&r) {
            return;
        }
        assert!(matches!(r, Err(Error::Budget(_))), "{r:?}");
    }

    #[test]
    fn virtual_zero_delay_timer_loop_is_stopped_by_max_events() {
        let config = HeadlessConfig {
            max_events: 1_000,
            ..virtual_config(Duration::from_secs(1))
        };
        let r = run(config, ZeroTimer, |_| {});
        if font_skip(&r) {
            return;
        }
        assert!(matches!(r, Err(Error::Budget(_))), "{r:?}");
    }

    #[test]
    fn real_app_that_always_requests_a_frame_still_ends_at_duration() {
        let config = HeadlessConfig {
            time: TimeMode::Real,
            duration: Some(Duration::from_millis(100)),
            // Trần sự kiện cao hơn nhiều so với số khung chạy được trong 100 ms (không bao giờ chạm
            // khi `duration` dừng đúng), nhưng hữu hạn: nếu `duration` hỏng thì test thất bại có tất
            // định bằng `Error::Budget` thay vì treo hay phụ thuộc đồng hồ tường.
            max_events: 100_000_000,
            ..HeadlessConfig::new(conformance::size())
        };
        let started = Instant::now();
        let r = run(config, AlwaysRedraw, |_| {});
        if font_skip(&r) {
            return;
        }
        // Chỉ `duration` mới dừng được vòng lặp này.
        r.unwrap();
        assert!(started.elapsed() >= Duration::from_millis(100));
    }

    #[test]
    fn many_timers_at_the_same_instant_all_fire_without_hitting_the_cap() {
        struct Burst(Arc<Mutex<u32>>);
        impl App for Burst {
            fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
                match event {
                    PlatformEvent::Resized { .. } => {
                        for _ in 0..500 {
                            ctx.set_timer_after(Duration::from_millis(10)).unwrap();
                        }
                    }
                    PlatformEvent::Timer(_) => *self.0.lock().unwrap() += 1,
                    _ => {}
                }
            }
        }
        let n = Arc::new(Mutex::new(0));
        let r = run(
            virtual_config(Duration::from_secs(1)),
            Burst(n.clone()),
            |_| {},
        );
        if font_skip(&r) {
            return;
        }
        r.unwrap();
        assert_eq!(*n.lock().unwrap(), 500);
    }

    /// P2-g: `Context::set_budget` có hiệu lực ở headless (áp cho `OffscreenRenderer`), không bị bỏ qua.
    struct TinyBudget {
        asked: bool,
    }
    impl App for TinyBudget {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            match event {
                PlatformEvent::Resized { .. } if !self.asked => {
                    self.asked = true;
                    ctx.set_budget(crate::resource::ResourceBudget {
                        max_gpu_bytes: 1,
                        max_cpu_bytes: 1,
                    });
                    ctx.request_redraw();
                }
                PlatformEvent::RedrawRequested => {
                    ctx.clear(Color::BLACK);
                    ctx.exit();
                }
                _ => {}
            }
        }
    }

    #[test]
    fn set_budget_is_applied_by_the_headless_driver() {
        let config = HeadlessConfig {
            prefer_software: true,
            ..virtual_config(Duration::from_secs(1))
        };
        match run(config, TinyBudget { asked: false }, |_| {}) {
            Err(Error::Budget(_)) => {}
            Err(Error::Font(_)) | Err(Error::NoAdapter(_))
                if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {}
            other => {
                panic!("ngân sách 1 byte phải làm khung thất bại bằng Error::Budget: {other:?}")
            }
        }
    }

    /// Vẽ một path ở ba khung liên tiếp rồi thoát; ghi số khung đã vẽ. Tự thoát vì ở thời gian ảo, xin khung ngay không
    /// làm đồng hồ tiến: `duration` không dừng được app này.
    struct DrawsPath {
        path: crate::graphics::path::Path,
        asked: Arc<Mutex<u32>>,
    }
    impl App for DrawsPath {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            match event {
                PlatformEvent::Resized { .. } => ctx.request_redraw(),
                PlatformEvent::RedrawRequested => {
                    let mut asked = self.asked.lock().unwrap();
                    if *asked == 3 {
                        ctx.exit();
                        return;
                    }
                    *asked += 1;
                    let mut list = crate::display_list::DisplayList::new();
                    list.push_path(crate::display_list::PathPrimitive::fill(
                        self.path.clone(),
                        crate::graphics::path::FillRule::NonZero,
                        Color::BLACK,
                    ));
                    ctx.draw(list);
                    ctx.request_redraw();
                }
                _ => {}
            }
        }
    }

    /// WP-PATH-PERF2 f1 (Q-F2 = (a)): path mà trần công của một path từ chối làm `run` trả `Error::Budget` ngay ở
    /// khung đầu, không ảnh nào tới `on_frame`. Sao `{363/181}` có khoảng 65.000 cặp cạnh cắt nhau, vượt trần cặp xa ở
    /// mọi hướng quét. Đối chứng: cùng app với tam giác vẽ đủ ba khung và `run` trả `Ok`.
    #[test]
    fn headless_stops_at_a_path_over_the_work_cap() {
        let polygon = |n: usize, k: usize| {
            let mut b = crate::graphics::path::PathBuilder::new();
            for i in 0..n {
                let a = (i * k % n) as f32 / n as f32 * std::f32::consts::TAU;
                let p = crate::geometry::Point::new(20.0 + 15.0 * a.cos(), 20.0 + 15.0 * a.sin());
                if i == 0 {
                    b.move_to(p);
                } else {
                    b.line_to(p);
                }
            }
            b.close();
            b.finish().unwrap()
        };
        let attempt = |path| {
            let asked = Arc::new(Mutex::new(0));
            let mut images = 0;
            let app = DrawsPath {
                path,
                asked: asked.clone(),
            };
            let config = HeadlessConfig {
                prefer_software: true,
                ..virtual_config(Duration::from_millis(100))
            };
            let result = run(config, app, |_| images += 1);
            let asked = *asked.lock().unwrap();
            (result, asked, images)
        };

        let (result, asked, images) = attempt(polygon(3, 1));
        if matches!(result, Err(Error::Font(_)) | Err(Error::NoAdapter(_)))
            && std::env::var_os("MACON_REQUIRE_GPU").is_none()
        {
            eprintln!("SKIPPED: headless_stops_at_a_path_over_the_work_cap: {result:?}");
            return;
        }
        result.unwrap();
        assert_eq!((asked, images), (3, 3), "đối chứng phải vẽ đủ ba khung");

        let (result, asked, images) = attempt(polygon(363, 181));
        assert!(matches!(result, Err(Error::Budget(_))), "{result:?}");
        assert_eq!(asked, 1, "phải dừng ở khung đầu");
        assert_eq!(images, 0, "khung lỗi không được tới on_frame");
    }

    /// Ghi lại `gpu_bytes_held` mà app thấy ở mỗi sự kiện.
    struct SeesStats(Arc<Mutex<Vec<u64>>>);
    impl App for SeesStats {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            self.0
                .lock()
                .unwrap()
                .push(ctx.resource_stats().gpu_bytes_held);
            if matches!(event, PlatformEvent::Resized { .. }) {
                ctx.request_redraw();
            }
            if matches!(event, PlatformEvent::RedrawRequested) {
                ctx.clear(Color::BLACK);
                ctx.request_redraw();
            }
        }
    }

    #[test]
    fn headless_context_reports_real_resource_stats_after_the_first_frame() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let config = HeadlessConfig {
            prefer_software: true,
            max_events: 6,
            ..virtual_config(Duration::from_secs(1))
        };
        let _ = run(config, SeesStats(seen.clone()), |_| {});
        let seen = seen.lock().unwrap();
        if seen.len() < 3 {
            assert!(
                std::env::var_os("MACON_REQUIRE_GPU").is_none(),
                "không có khung nào: {seen:?}"
            );
            return;
        }
        assert_eq!(seen[0], 0, "trước khung đầu chưa có bộ vẽ");
        assert!(
            seen.last().copied().unwrap() > 0,
            "sau khung đầu phải thấy atlas: {seen:?}"
        );
    }

    /// E-TXT2: font qua `Context`. Có hiệu lực ngay trong cùng sự kiện, và nạp font không đổi sans.
    #[test]
    fn app_can_load_fonts_and_set_generics_through_the_context() {
        use crate::text::{FontConfig, FontFamily, TextStyle};
        const MONO: &[u8] = include_bytes!("../tests/fonts/MaconTestMono.ttf");
        // Primary phủ `a-m`, Fallback One phủ `n-z`: "nnnn" chỉ vẽ đúng khi One là dự phòng.
        const PRIMARY: &[u8] = include_bytes!("../tests/fonts/MaconTestPrimary.ttf");
        const ONE: &[u8] = include_bytes!("../tests/fonts/MaconTestFallbackOne.ttf");
        // Họ có sẵn trên máy dev/CI thường gặp; chỉ dùng để thử `system_font` qua `Context`.
        const KNOWN_FAMILIES: &[&str] = &[
            "Segoe UI",
            "Consolas",
            "Arial",
            "DejaVu Sans",
            "Liberation Sans",
            "Noto Sans",
            "Helvetica",
        ];

        #[derive(Default)]
        struct Probe(Arc<Mutex<Vec<String>>>);
        impl App for Probe {
            fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
                if !matches!(event, PlatformEvent::Resized { .. }) {
                    return;
                }
                let sans = TextStyle::new(16.0);
                let mono = TextStyle::new(16.0).with_family(FontFamily::Monospace);
                let sans_before = ctx.measure_text("iiii MMMM", &sans);
                let id = ctx.load_font(MONO.to_vec()).expect("load mono");
                let mut log = self.0.lock().unwrap();
                // Nạp xong chưa đổi sans (hệ thống có font hệ thống).
                log.push(format!(
                    "sans_same={}",
                    ctx.measure_text("iiii MMMM", &sans) == sans_before
                ));
                log.push(format!(
                    "by_name={}",
                    ctx.font_by_name("MaconTestMono") == Some(id)
                ));
                log.push(format!("is_mono={:?}", ctx.is_monospace(id)));
                ctx.set_generic(FontFamily::Monospace, id)
                    .expect("set generic");
                let narrow = ctx.measure_text("iiii", &mono);
                let wide = ctx.measure_text("MMMM", &mono);
                log.push(format!(
                    "mono_equal={}",
                    narrow == wide && narrow.width > 0.0
                ));
                log.push(format!(
                    "sans_still_same={}",
                    ctx.measure_text("iiii MMMM", &sans) == sans_before
                ));
                // `set_font_config` phải đổi kết quả thấy được: glyph thiếu ở font yêu cầu lấy từ
                // font dự phòng của app. Đo "nnnn" ở font Primary (không có `n`) trước và sau khi
                // đặt Fallback One làm dự phòng; sau đó phải đúng bằng chính font One.
                let primary = ctx.load_font(PRIMARY.to_vec()).expect("load primary");
                let one = ctx.load_font(ONE.to_vec()).expect("load one");
                let in_primary = TextStyle::new(16.0).with_family(FontFamily::Font(primary));
                let in_one = TextStyle::new(16.0).with_family(FontFamily::Font(one));
                let before = ctx.measure_text("nnnn", &in_primary);
                let config = FontConfig::default().with_fallback(vec![one]);
                log.push(format!("config_ok={}", ctx.set_font_config(config).is_ok()));
                let after = ctx.measure_text("nnnn", &in_primary);
                log.push(format!("fallback_changes={}", before != after));
                log.push(format!(
                    "fallback_is_one={}",
                    after == ctx.measure_text("nnnn", &in_one) && after.width > 0.0
                ));
                log.push(format!(
                    "missing={}",
                    ctx.system_font("No Such Family 7f3a").is_none()
                ));
                // Ca có font: ít nhất một họ quen thuộc cho `Some(id)`, ổn định, `font_by_name`
                // khớp và `is_monospace` trả `Some`.
                let found = KNOWN_FAMILIES
                    .iter()
                    .find_map(|name| ctx.system_font(name).map(|id| (*name, id)));
                match found {
                    Some((name, id)) => {
                        log.push("known_family=found".to_owned());
                        log.push(format!(
                            "system_font_stable={}",
                            ctx.system_font(name) == Some(id)
                                && ctx.font_by_name(name) == Some(id)
                                && ctx.is_monospace(id).is_some()
                        ));
                    }
                    None => log.push("known_family=none".to_owned()),
                }
                ctx.exit();
            }
        }

        let log = Arc::new(Mutex::new(Vec::new()));
        if run_or_skip(virtual_config(Duration::from_secs(1)), Probe(log.clone())).is_none() {
            return;
        }
        let log = log.lock().unwrap();
        for expected in [
            "sans_same=true",
            "by_name=true",
            "is_mono=Some(true)",
            "mono_equal=true",
            "sans_still_same=true",
            "config_ok=true",
            "fallback_changes=true",
            "fallback_is_one=true",
            "missing=true",
        ] {
            assert!(
                log.iter().any(|l| l == expected),
                "{expected} not in {log:?}"
            );
        }
        // Ca thiếu font tách riêng: máy không có họ quen thuộc nào thì không kiểm `Some(id)`.
        // Windows luôn có Segoe UI nên ở đó thiếu là lỗi; nơi khác thì chỉ báo.
        if log.iter().any(|l| l == "known_family=found") {
            assert!(
                log.iter().any(|l| l == "system_font_stable=true"),
                "system_font không ổn định: {log:?}"
            );
        } else {
            if cfg!(windows) {
                panic!("Windows phải có ít nhất một họ quen thuộc: {log:?}");
            }
            eprintln!("known_family=none: máy không có họ quen thuộc nào, bỏ qua kiểm Some(id)");
        }
    }

    /// E-TXT2: `FontId` do `Context::load_font` cấp vẽ được qua `Context::draw`, và chữ thật sự dùng
    /// font đó (không rơi sang font dự phòng) mà bộ vẽ không bỏ glyph nào.
    ///
    /// `Context` không có kênh `GlyphReport`, nên "không dùng dự phòng" được kiểm bằng ảnh: font thử
    /// nghiệm có advance 600 cho mọi ký tự nhưng hình `i` hẹp hơn hình `M`, nên bề rộng mực của
    /// "iiii" và "MMMM" chỉ ra đúng các giá trị dưới đây khi dùng đúng font; font sans hệ thống
    /// (dự phòng) cho "iiii" hẹp hơn nhiều so với "MMMM".
    #[test]
    fn font_loaded_through_the_context_draws_with_that_font() {
        use crate::display_list::{DisplayList, TextPrimitive};
        use crate::geometry::Point;
        use crate::text::{FontFamily, TextStyle};
        const MONO: &[u8] = include_bytes!("../tests/fonts/MaconTestMono.ttf");

        struct Draws {
            list: Option<DisplayList>,
            diagnostics: Arc<Mutex<Vec<crate::Diagnostics>>>,
        }
        impl App for Draws {
            fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
                match event {
                    PlatformEvent::Resized { .. } => {
                        let id = ctx.load_font(MONO.to_vec()).expect("load mono");
                        let style = TextStyle::new(20.0).with_family(FontFamily::Font(id));
                        let mut list = DisplayList::new();
                        for (y, text) in [(10.0, "iiii"), (60.0, "MMMM")] {
                            list.push_text(TextPrimitive::new(
                                Point::new(10.0, y),
                                text,
                                Color::WHITE,
                                style,
                            ));
                        }
                        self.list = Some(list);
                        ctx.request_redraw();
                    }
                    PlatformEvent::RedrawRequested => {
                        let mut log = self.diagnostics.lock().unwrap();
                        log.push(ctx.resource_stats().diagnostics);
                        ctx.draw(self.list.clone().expect("list built on Resized"));
                        // Khung thứ hai để đọc `Diagnostics` sau khi khung đầu đã vẽ chữ.
                        if log.len() < 2 {
                            ctx.request_redraw();
                        } else {
                            ctx.exit();
                        }
                    }
                    _ => {}
                }
            }
        }

        let diagnostics = Arc::new(Mutex::new(Vec::new()));
        let app = Draws {
            list: None,
            diagnostics: diagnostics.clone(),
        };
        let mut images = Vec::new();
        let config = HeadlessConfig {
            prefer_software: true,
            ..virtual_config(Duration::from_secs(1))
        };
        match run(config, app, |image| images.push(image.clone())) {
            Ok(()) => {}
            Err(Error::Font(_)) | Err(Error::NoAdapter(_))
                if std::env::var_os("MACON_REQUIRE_GPU").is_none() =>
            {
                eprintln!("SKIPPED: no GPU adapter or system fonts");
                return;
            }
            Err(e) => panic!("{e}"),
        }
        assert!(!images.is_empty(), "app phải vẽ ít nhất một khung");
        let image = &images[0];
        // Bề rộng mực (pixel) của các điểm sáng trong dải hàng [y0, y1).
        let ink_width = |y0: u32, y1: u32| {
            let mut range: Option<(u32, u32)> = None;
            for y in y0..y1.min(image.height) {
                for x in 0..image.width {
                    if image.pixel(x, y)[0] > 64 {
                        range = Some(range.map_or((x, x), |(a, b)| (a.min(x), b.max(x))));
                    }
                }
            }
            range.map_or(0, |(a, b)| b - a + 1)
        };
        // 20 dp, advance 12 px: "iiii" = 3 x 12 + 160/1000 x 20 = 39,2; "MMMM" = 3 x 12 + 8 = 44.
        let narrow = ink_width(0, 50);
        let wide = ink_width(50, 100);
        assert!((38..=41).contains(&narrow), "ink của iiii = {narrow}");
        assert!((43..=46).contains(&wide), "ink của MMMM = {wide}");
        // Mẫu đầu lấy trước `ctx.draw` của khung đầu (bộ vẽ chưa tồn tại, bộ đếm mặc định bằng 0) nên
        // không có giá trị chứng minh: phải có callback `RedrawRequested` thứ hai, mẫu của nó lấy sau
        // khi khung đầu đã vẽ chữ.
        let seen = diagnostics.lock().unwrap();
        assert!(
            seen.len() >= 2,
            "cần callback RedrawRequested thứ hai để đọc Diagnostics của khung đầu: {seen:?}"
        );
        let after_first = &seen[1];
        assert_eq!(
            (
                after_first.glyphs_dropped,
                after_first.glyphs_unsupported,
                after_first.texts_skipped
            ),
            (0, 0, 0),
            "bộ vẽ không được bỏ glyph nào: {after_first:?}"
        );
    }

    /// Ghi sự kiện (dạng `Debug`), hẹn một `Timer` sau `timer_ms` ở `Resized`, thoát khi gặp
    /// `exit_on`.
    struct Scripted {
        log: Arc<Mutex<Vec<String>>>,
        timer_ms: Option<u64>,
        exit_on: Option<&'static str>,
    }
    impl App for Scripted {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            let text = format!("{event:?}");
            if let (PlatformEvent::Resized { .. }, Some(ms)) = (&event, self.timer_ms) {
                ctx.set_timer_after(Duration::from_millis(ms)).unwrap();
            }
            if self.exit_on.is_some_and(|prefix| text.starts_with(prefix)) {
                ctx.exit();
            }
            self.log.lock().unwrap().push(text);
        }
    }

    fn scripted(
        timer_ms: Option<u64>,
        exit_on: Option<&'static str>,
    ) -> (Scripted, Arc<Mutex<Vec<String>>>) {
        let log = Arc::new(Mutex::new(Vec::new()));
        let app = Scripted {
            log: log.clone(),
            timer_ms,
            exit_on,
        };
        (app, log)
    }

    /// Rút gọn `Timer(TimerId(n))` thành `Timer` để so sánh.
    fn compact(log: &Mutex<Vec<String>>) -> Vec<String> {
        log.lock()
            .unwrap()
            .iter()
            .map(|e| {
                if e.starts_with("Timer") {
                    "Timer".to_string()
                } else {
                    e.clone()
                }
            })
            .collect()
    }

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn script_events_arrive_in_time_order_and_before_a_timer_at_the_same_mark() {
        let (app, log) = scripted(Some(10), None);
        // Thêm lệch thứ tự thời gian: kịch bản phải tự sắp.
        let script = InputScript::new()
            .with(ms(15), PlatformEvent::FocusChanged(false))
            .unwrap()
            .with(ms(10), PlatformEvent::TextInput("b".into()))
            .unwrap()
            .with(ms(5), PlatformEvent::FocusChanged(true))
            .unwrap();
        let runner =
            HeadlessRunner::new(virtual_config(Duration::from_secs(1))).with_script(script);
        match runner.run(app, |_| panic!("app này không được vẽ")) {
            Ok(()) => {}
            Err(Error::Font(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => return,
            Err(e) => panic!("{e}"),
        }
        let log = compact(&log);
        assert!(log[0].starts_with("Resized"), "{log:?}");
        assert_eq!(
            log[1..],
            [
                "FocusChanged(true)",
                // Cùng mốc 10 ms: kịch bản trước hẹn giờ.
                "TextInput(\"b\")",
                "Timer",
                "FocusChanged(false)",
            ],
            "{log:?}"
        );
    }

    #[test]
    fn script_events_at_the_same_mark_keep_insertion_order() {
        let (app, log) = scripted(None, None);
        let script = InputScript::new()
            .with(ms(20), PlatformEvent::TextInput("b".into()))
            .unwrap()
            .with(ms(10), PlatformEvent::TextInput("a".into()))
            .unwrap()
            .with(ms(20), PlatformEvent::TextInput("c".into()))
            .unwrap();
        let runner = HeadlessRunner::new(virtual_config(ms(100))).with_script(script);
        match runner.run(app, |_| {}) {
            Ok(()) => {}
            Err(Error::Font(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => return,
            Err(e) => panic!("{e}"),
        }
        let log = log.lock().unwrap();
        assert_eq!(
            log[1..],
            ["TextInput(\"a\")", "TextInput(\"b\")", "TextInput(\"c\")"],
            "{log:?}"
        );
    }

    #[test]
    fn script_event_after_duration_is_not_delivered() {
        let (app, log) = scripted(None, None);
        let script = InputScript::new()
            .with(ms(100), PlatformEvent::FocusChanged(true))
            .unwrap()
            .with(ms(101), PlatformEvent::FocusChanged(false))
            .unwrap();
        let runner = HeadlessRunner::new(virtual_config(ms(100))).with_script(script);
        match runner.run(app, |_| {}) {
            Ok(()) => {}
            Err(Error::Font(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => return,
            Err(e) => panic!("{e}"),
        }
        let log = log.lock().unwrap();
        // Mốc đúng bằng `duration` vẫn được phát; mốc sau đó thì không.
        assert_eq!(log[1..], ["FocusChanged(true)"], "{log:?}");
    }

    /// Pacer có đồng hồ dùng chung với app: app có thể "làm chậm" bằng cách đẩy đồng hồ đi, như
    /// khởi tạo hay callback kéo dài ở chế độ thời gian thực. `wait` nhảy tới hẹn như thời gian ảo;
    /// chờ mãi (không hẹn) là lỗi test thay vì treo.
    struct SharedClockPacer {
        base: Instant,
        elapsed: std::rc::Rc<std::cell::Cell<Duration>>,
    }

    impl Pacer for SharedClockPacer {
        fn now(&self) -> Instant {
            self.base + self.elapsed.get()
        }

        fn wait(&self, until: Option<Instant>, _wake: &Wake) {
            let until = until.expect("vòng lặp sẽ chờ mãi");
            let jump = until.saturating_duration_since(self.now());
            self.elapsed.set(self.elapsed.get() + jump);
        }
    }

    /// Làm đồng hồ vượt `by` ở `Resized` đầu tiên, rồi ghi sự kiện.
    struct SlowStart {
        elapsed: std::rc::Rc<std::cell::Cell<Duration>>,
        by: Duration,
        log: Arc<Mutex<Vec<String>>>,
    }

    impl App for SlowStart {
        fn event(&mut self, event: PlatformEvent, _ctx: &mut Context) {
            if matches!(event, PlatformEvent::Resized { .. }) {
                self.elapsed.set(self.elapsed.get() + self.by);
            }
            self.log.lock().unwrap().push(format!("{event:?}"));
        }
    }

    #[test]
    fn script_event_after_duration_is_not_delivered_even_when_the_clock_overruns() {
        let elapsed = std::rc::Rc::new(std::cell::Cell::new(Duration::ZERO));
        let log = Arc::new(Mutex::new(Vec::new()));
        let app = SlowStart {
            elapsed: elapsed.clone(),
            by: ms(500), // vượt xa `duration` ngay trong `Resized` đầu tiên
            log: log.clone(),
        };
        let pacer = SharedClockPacer {
            base: Instant::now(),
            elapsed,
        };
        let script = InputScript::new()
            .with(ms(50), PlatformEvent::FocusChanged(true))
            .unwrap()
            .with(ms(100), PlatformEvent::FocusChanged(false))
            .unwrap()
            .with(ms(101), PlatformEvent::TextInput("late".into()))
            .unwrap()
            .with(ms(300), PlatformEvent::TextInput("later".into()))
            .unwrap();
        let r = drive(
            virtual_config(ms(100)),
            script,
            app,
            |_| panic!("app này không được vẽ"),
            &pacer,
        );
        if font_skip(&r) {
            return;
        }
        r.unwrap();
        let log = log.lock().unwrap();
        // Mốc `<= duration` vẫn phát (đồng hồ đã quá hạn nhưng mốc chưa); mốc sau `duration` thì không.
        assert_eq!(
            log[1..],
            ["FocusChanged(true)", "FocusChanged(false)"],
            "{log:?}"
        );
    }

    /// Hẹn `timer_ms` ở `Resized` rồi làm đồng hồ vượt `by` ngay trong callback đó; hẹn được tính
    /// từ lúc trước callback nên mốc của nó là `timer_ms` tính từ đầu chạy.
    struct SlowStartWithTimer {
        elapsed: std::rc::Rc<std::cell::Cell<Duration>>,
        by: Duration,
        timer_ms: u64,
        log: Arc<Mutex<Vec<String>>>,
    }

    impl App for SlowStartWithTimer {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            if matches!(event, PlatformEvent::Resized { .. }) {
                ctx.set_timer_after(ms(self.timer_ms)).unwrap();
                self.elapsed.set(self.elapsed.get() + self.by);
            }
            let text = format!("{event:?}");
            self.log.lock().unwrap().push(if text.starts_with("Timer") {
                "Timer".to_string()
            } else {
                text
            });
        }
    }

    #[test]
    fn timers_and_script_stay_in_mark_order_when_the_clock_jumps_past_several_marks() {
        let elapsed = std::rc::Rc::new(std::cell::Cell::new(Duration::ZERO));
        let log = Arc::new(Mutex::new(Vec::new()));
        // Đồng hồ nhảy tới 25 ms trong `Resized`: timer 10 ms và cả hai sự kiện 5/20 ms đều quá hạn.
        let app = SlowStartWithTimer {
            elapsed: elapsed.clone(),
            by: ms(25),
            timer_ms: 10,
            log: log.clone(),
        };
        let pacer = SharedClockPacer {
            base: Instant::now(),
            elapsed,
        };
        let script = InputScript::new()
            .with(ms(20), PlatformEvent::FocusChanged(false))
            .unwrap()
            .with(ms(5), PlatformEvent::FocusChanged(true))
            .unwrap()
            // Cùng mốc 10 ms với hẹn giờ: kịch bản đứng trước.
            .with(ms(10), PlatformEvent::TextInput("tie".into()))
            .unwrap()
            .with(ms(30), PlatformEvent::TextInput("last".into()))
            .unwrap();
        let r = drive(
            virtual_config(ms(100)),
            script,
            app,
            |_| panic!("app này không được vẽ"),
            &pacer,
        );
        if font_skip(&r) {
            return;
        }
        r.unwrap();
        let log = log.lock().unwrap();
        assert_eq!(
            log[1..],
            [
                "FocusChanged(true)",
                "TextInput(\"tie\")",
                "Timer",
                "FocusChanged(false)",
                "TextInput(\"last\")",
            ],
            "{log:?}"
        );
    }

    #[test]
    fn a_timer_before_a_script_mark_fires_first_even_when_the_clock_jumps_past_both() {
        // Không có sự kiện trùng mốc: hẹn 10 ms phải đứng trước sự kiện 20 ms dù cả hai đã quá hạn.
        let elapsed = std::rc::Rc::new(std::cell::Cell::new(Duration::ZERO));
        let log = Arc::new(Mutex::new(Vec::new()));
        let app = SlowStartWithTimer {
            elapsed: elapsed.clone(),
            by: ms(50),
            timer_ms: 10,
            log: log.clone(),
        };
        let pacer = SharedClockPacer {
            base: Instant::now(),
            elapsed,
        };
        let script = InputScript::new()
            .with(ms(20), PlatformEvent::FocusChanged(true))
            .unwrap();
        let r = drive(
            virtual_config(ms(100)),
            script,
            app,
            |_| panic!("app này không được vẽ"),
            &pacer,
        );
        if font_skip(&r) {
            return;
        }
        r.unwrap();
        assert_eq!(log.lock().unwrap()[1..], ["Timer", "FocusChanged(true)"]);
    }

    /// Hẹn `first` ms ở `Resized` rồi làm đồng hồ vượt `jump`. Khi hẹn đầu nổ, đặt thêm hẹn `then`
    /// (mốc tuyệt đối, ms từ đầu chạy) bằng `set_timer_at`: hẹn này không có trong lô đã lấy.
    /// Mỗi `Timer` được ghi là `T<mốc ms>` để phân biệt.
    struct TimerChain {
        elapsed: std::rc::Rc<std::cell::Cell<Duration>>,
        base: Instant,
        jump: Duration,
        first: u64,
        then: Option<u64>,
        names: std::collections::HashMap<crate::runtime::scheduler::TimerId, u64>,
        log: Arc<Mutex<Vec<String>>>,
    }

    impl App for TimerChain {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            let text = match &event {
                PlatformEvent::Resized { .. } => {
                    let id = ctx.set_timer_after(ms(self.first)).unwrap();
                    self.names.insert(id, self.first);
                    self.elapsed.set(self.elapsed.get() + self.jump);
                    "Resized".to_string()
                }
                PlatformEvent::Timer(id) => {
                    if let Some(at) = self.then.take() {
                        let id = ctx.set_timer_at(self.base + ms(at)).unwrap();
                        self.names.insert(id, at);
                    }
                    format!("T{}", self.names[id])
                }
                other => format!("{other:?}"),
            };
            self.log.lock().unwrap().push(text);
        }
    }

    /// Chạy `TimerChain` với đồng hồ giả nhảy `jump` ở `Resized`; `None` nếu máy không có font.
    fn run_chain(
        first: u64,
        then: Option<u64>,
        script: &[(u64, &str)],
        jump: u64,
        duration: u64,
    ) -> Option<Vec<String>> {
        let elapsed = std::rc::Rc::new(std::cell::Cell::new(Duration::ZERO));
        let log = Arc::new(Mutex::new(Vec::new()));
        let base = Instant::now();
        let app = TimerChain {
            elapsed: elapsed.clone(),
            base,
            jump: ms(jump),
            first,
            then,
            names: std::collections::HashMap::new(),
            log: log.clone(),
        };
        let pacer = SharedClockPacer { base, elapsed };
        let mut input = InputScript::new();
        for (at, name) in script {
            input
                .push(ms(*at), PlatformEvent::TextInput((*name).into()))
                .unwrap();
        }
        let r = drive(
            virtual_config(ms(duration)),
            input,
            app,
            |_| panic!("app này không được vẽ"),
            &pacer,
        );
        if font_skip(&r) {
            return None;
        }
        r.unwrap();
        let log = log.lock().unwrap();
        assert_eq!(log[0], "Resized");
        Some(log[1..].to_vec())
    }

    #[test]
    fn two_script_events_and_a_timer_fire_in_mark_order_when_the_clock_jumps_past_all() {
        // Hẹn 10 ms, kịch bản 20 ms (thêm trước) và 15 ms; đồng hồ nhảy vượt 100 ms.
        let Some(log) = run_chain(10, None, &[(20, "s20"), (15, "s15")], 150, 200) else {
            return;
        };
        assert_eq!(log, ["T10", "TextInput(\"s15\")", "TextInput(\"s20\")"]);
    }

    #[test]
    fn a_timer_created_by_a_timer_callback_still_precedes_a_later_script_mark() {
        // Callback hẹn 10 ms đặt hẹn 15 ms (không có trong lô đã lấy); kịch bản 20 ms phải đứng sau.
        let Some(log) = run_chain(10, Some(15), &[(20, "s20")], 150, 200) else {
            return;
        };
        assert_eq!(log, ["T10", "T15", "TextInput(\"s20\")"]);
    }

    #[test]
    fn a_timer_created_at_a_script_mark_fires_after_that_script_event() {
        // Hòa mốc 20 ms giữa kịch bản và hẹn do callback tạo: kịch bản trước.
        let Some(log) = run_chain(10, Some(20), &[(20, "s20")], 150, 200) else {
            return;
        };
        assert_eq!(log, ["T10", "TextInput(\"s20\")", "T20"]);
        // Hẹn tạo ở 15 ms, kịch bản ở 15 ms và 20 ms: kịch bản 15 trước hẹn 15, hẹn 15 trước kịch bản 20.
        let Some(log) = run_chain(10, Some(15), &[(15, "s15"), (20, "s20")], 150, 200) else {
            return;
        };
        assert_eq!(
            log,
            ["T10", "TextInput(\"s15\")", "T15", "TextInput(\"s20\")"]
        );
    }

    #[test]
    fn timers_after_the_duration_are_not_delivered_even_when_the_clock_overruns() {
        // Đồng hồ nhảy 500 ms, `duration` 100 ms: hẹn 10 ms và 50 ms (tạo trong callback) phát;
        // hẹn 150 ms và sự kiện 120 ms thì không.
        let Some(log) = run_chain(10, Some(150), &[(120, "s120"), (60, "s60")], 500, 100) else {
            return;
        };
        assert_eq!(log, ["T10", "TextInput(\"s60\")"]);
    }

    #[test]
    fn typed_event_count_matches_the_events_type_text_adds() {
        for ch in ['a', ' ', '\n', '\t', '\u{7}', 'é', '😀'] {
            let script = InputScript::new()
                .type_text(Duration::ZERO, &ch.to_string(), Duration::ZERO)
                .unwrap();
            assert_eq!(script.len(), events_for_char(ch), "{ch:?}");
        }
    }

    #[test]
    fn engine_owned_events_are_rejected_by_the_script() {
        let timer = {
            let mut timers = Timers::default();
            timers
                .after(Instant::now(), Duration::ZERO, TimerKind::Notify)
                .unwrap()
        };
        let owned = [
            PlatformEvent::RedrawRequested,
            PlatformEvent::Woken,
            PlatformEvent::Timer(timer),
            PlatformEvent::Frame(crate::FrameOutcome::Success { presented: true }),
            PlatformEvent::ClipboardText(Ok("dán".into())),
            PlatformEvent::ClipboardText(Err(crate::clipboard::ClipboardError::NotText)),
            PlatformEvent::ClipboardFiles(Ok(vec!["a".into()])),
        ];
        for event in owned {
            let mut script = InputScript::new();
            let r = script.push(Duration::ZERO, event.clone());
            assert!(matches!(r, Err(Error::InvalidEvent(_))), "{event:?}: {r:?}");
            assert!(script.is_empty());
            assert!(matches!(
                InputScript::new().with(Duration::ZERO, event),
                Err(Error::InvalidEvent(_))
            ));
        }
        // Lỗi chỉ nêu tên biến thể, không mang dữ liệu của sự kiện (văn bản clipboard).
        let secret = "mật-khẩu-bí-mật-42";
        let huge = format!("{secret}{}", "x".repeat(1 << 20));
        for text in [secret.to_string(), huge] {
            let message = InputScript::new()
                .push(Duration::ZERO, PlatformEvent::ClipboardText(Ok(text)))
                .unwrap_err()
                .to_string();
            assert!(
                !message.contains("mật") && !message.contains(secret),
                "{message}"
            );
            assert!(message.len() < 200, "{} byte", message.len());
            assert!(message.contains("ClipboardText"), "{message}");
        }
        // Sự kiện input/cửa sổ thì được.
        let mut script = InputScript::new();
        for event in [
            PlatformEvent::CloseRequested,
            PlatformEvent::Resized {
                size: Size::new(10.0, 10.0),
                scale_factor: 1.0,
            },
            PlatformEvent::ImeEnabled,
            PlatformEvent::ModifiersChanged(Modifiers::default()),
            PlatformEvent::files_hovered(vec!["a".into()]),
            PlatformEvent::FilesHoverCancelled,
            PlatformEvent::files_dropped(vec!["a".into()]),
        ] {
            script.push(Duration::ZERO, event).unwrap();
        }
        assert_eq!(script.len(), 4);
    }

    /// T51 của `changes/WP-T3.md`.
    #[test]
    fn script_rejects_texture_status_events() {
        let event = PlatformEvent::TextureStatus {
            texture: crate::graphics::texture::TextureHandle::fake(0),
            status: crate::graphics::texture::TextureStatus::Ready,
        };
        let mut script = InputScript::new();
        let refused = script.push(Duration::ZERO, event);
        assert!(
            matches!(&refused, Err(Error::InvalidEvent(m)) if m.starts_with("TextureStatus")),
            "{refused:?}"
        );
        assert!(script.is_empty());
    }

    #[test]
    fn type_text_expands_to_key_text_key_in_window_order() {
        let script = InputScript::new().type_text(ms(10), "ấ ", ms(4)).unwrap();
        let key = |k: Key, physical, state| {
            PlatformEvent::key_with_physical(k, physical, state, false, Modifiers::default())
        };
        let a = || Key::Character("ấ".into());
        let space = || Key::Named(NamedKey::Space);
        // 'ấ' ngoài bố cục US: phím vật lý không biết (`Unidentified(0)`), nhưng nhấn/nhả vẫn cùng giá trị.
        let unknown = PhysicalKey::Unidentified(0);
        assert_eq!(
            timed(&script),
            vec![
                (
                    ms(10),
                    key(a(), unknown, ButtonState::Pressed).with_text("ấ")
                ),
                (ms(10), PlatformEvent::TextInput("ấ".into())),
                (ms(10), key(a(), unknown, ButtonState::Released)),
                (
                    ms(14),
                    key(space(), PhysicalKey::Space, ButtonState::Pressed).with_text(" ")
                ),
                (ms(14), PlatformEvent::TextInput(" ".into())),
                (
                    ms(14),
                    key(space(), PhysicalKey::Space, ButtonState::Released)
                ),
            ]
        );
        // Enter/Tab là phím điều khiển: không sinh TextInput (như đường cửa sổ), và lần nhấn không
        // báo chữ.
        let script = InputScript::new()
            .type_text(Duration::ZERO, "\n", ms(1))
            .unwrap();
        assert_eq!(script.len(), 2);
        assert!(timed(&script).iter().all(|(_, e)| !matches!(
            e,
            PlatformEvent::TextInput(_) | PlatformEvent::Key { text: Some(_), .. }
        )));
    }

    /// Sự kiện của kịch bản kèm mốc, như app sẽ nhận (bỏ cờ nội bộ).
    fn timed(script: &InputScript) -> Vec<(Duration, PlatformEvent)> {
        script
            .events
            .iter()
            .filter_map(|e| Some((e.at, e.event()?.clone())))
            .collect()
    }

    #[test]
    fn key_text_the_window_path_never_emits_is_rejected() {
        let none = Modifiers::default();
        let press = PlatformEvent::key(
            Key::Character("a".into()),
            ButtonState::Pressed,
            false,
            none,
        );
        let release = PlatformEvent::key(
            Key::Character("a".into()),
            ButtonState::Released,
            false,
            none,
        );
        let with = |modifiers: Modifiers, text: &str| {
            PlatformEvent::key(
                Key::Character("c".into()),
                ButtonState::Pressed,
                false,
                modifiers,
            )
            .with_text(text)
        };
        let ctrl = Modifiers { ctrl: true, ..none };
        let logo = Modifiers { logo: true, ..none };
        let altgr = Modifiers { alt: true, ..ctrl };
        for bad in [
            release.clone().with_text("a"), // chữ ở lần nhả
            press.clone().with_text(""),    // chuỗi rỗng
            press.clone().with_text("\r"),  // ký tự điều khiển
            press.clone().with_text("a\u{8}"),
            with(ctrl, "c"), // Ctrl+C: phím tắt, đường cửa sổ bỏ chữ
            with(logo, "c"), // Logo+C
            with(
                Modifiers {
                    logo: true,
                    ..altgr
                },
                "€",
            ),
        ] {
            let mut script = InputScript::new();
            let r = script.push(Duration::ZERO, bad.clone());
            assert!(matches!(r, Err(Error::InvalidEvent(_))), "{bad:?}: {r:?}");
            assert!(script.is_empty());
            // Cùng quyết định với bộ lọc của đường cửa sổ.
            if let PlatformEvent::Key {
                state: ButtonState::Pressed,
                modifiers,
                text: Some(text),
                ..
            } = &bad
            {
                assert_eq!(
                    crate::runtime::input::key_text(Some(text), *modifiers),
                    None
                );
            }
        }
        // Alt một mình là phím tắt, trừ macOS (Option gõ ký tự).
        let alt = Modifiers { alt: true, ..none };
        for modifiers in [alt, Modifiers { shift: true, ..alt }] {
            let r = InputScript::new().with(Duration::ZERO, with(modifiers, "f"));
            assert_eq!(r.is_ok(), cfg!(target_os = "macos"), "{modifiers:?}: {r:?}");
        }
        // Ctrl+Alt là AltGr: chữ được giữ, như đường cửa sổ.
        InputScript::new()
            .with(Duration::ZERO, with(altgr, "€"))
            .unwrap();
        // Lần nhấn (kể cả lặp) có chữ hợp lệ, và lần nhả không chữ, thì được.
        let repeat =
            PlatformEvent::key(Key::Character("a".into()), ButtonState::Pressed, true, none);
        let script = InputScript::new()
            .with(ms(1), press.with_text("ấ"))
            .unwrap()
            .with(ms(2), repeat.with_text("a"))
            .unwrap()
            .with(ms(3), release)
            .unwrap();
        assert_eq!(script.len(), 3);
    }

    #[test]
    fn with_ime_commit_adds_a_bare_text_input_marked_as_a_commit() {
        let script = InputScript::new()
            .with_ime_commit(ms(5), "ấ")
            .unwrap()
            .with_ime_commit(ms(5), String::from("ơ"))
            .unwrap()
            .with(ms(5), PlatformEvent::TextInput("ư".into()))
            .unwrap();
        // App nhận `TextInput` trần; chỉ cờ nội bộ phân biệt commit với `with`.
        assert_eq!(
            timed(&script),
            [
                (ms(5), PlatformEvent::TextInput("ấ".into())),
                (ms(5), PlatformEvent::TextInput("ơ".into())),
                (ms(5), PlatformEvent::TextInput("ư".into())),
            ]
        );
        let flags: Vec<bool> = script.events.iter().map(|e| e.ime_commit).collect();
        assert_eq!(flags, [true, true, false]);
    }

    fn a_key(state: ButtonState) -> PlatformEvent {
        PlatformEvent::key(
            Key::Character("a".into()),
            state,
            false,
            Modifiers::default(),
        )
    }

    /// Một bước của kịch bản văn bản trong các test dưới (phím luôn là "a" để chỉ `text` quyết định).
    #[derive(Debug, Clone, Copy)]
    enum TextStep {
        /// Lần nhấn có `text`.
        Press(&'static str),
        /// Lần nhấn lặp (giữ phím) có `text`.
        Repeat(&'static str),
        /// Lần nhấn `text: None` (phím không chữ, hoặc chữ đã bị khử trùng).
        Bare,
        /// Lần nhả.
        Release,
        /// `TextInput` thêm bằng `with`.
        Text(&'static str),
        /// Commit IME (`with_ime_commit`).
        Commit(&'static str),
        /// Một sự kiện không phải văn bản.
        Pointer,
    }

    /// Các bước của một kịch bản văn bản, kèm mốc (ms).
    type TextSteps = &'static [(u64, TextStep)];

    fn text_script(steps: &[(u64, TextStep)]) -> InputScript {
        let mut script = InputScript::new();
        for &(at, step) in steps {
            let at = ms(at);
            let repeat = || {
                PlatformEvent::key(
                    Key::Character("a".into()),
                    ButtonState::Pressed,
                    true,
                    Modifiers::default(),
                )
            };
            script = match step {
                TextStep::Press(t) => script.with(at, a_key(ButtonState::Pressed).with_text(t)),
                TextStep::Repeat(t) => script.with(at, repeat().with_text(t)),
                TextStep::Bare => script.with(at, a_key(ButtonState::Pressed)),
                TextStep::Release => script.with(at, a_key(ButtonState::Released)),
                TextStep::Text(t) => script.with(at, PlatformEvent::TextInput(t.into())),
                TextStep::Commit(t) => script.with_ime_commit(at, t),
                TextStep::Pointer => script.with(at, PlatformEvent::PointerLeft),
            }
            .unwrap();
        }
        script
    }

    /// `Ok` nếu `check_text` nhận kịch bản, `Err(vị trí)` nếu từ chối (vị trí đọc từ lỗi).
    fn text_verdict(script: &InputScript) -> Result<(), usize> {
        match script.check_text() {
            Ok(()) => Ok(()),
            Err(Error::InvalidEvent(message)) => {
                let index = message
                    .strip_prefix("input script event ")
                    .and_then(|rest| rest.split(':').next())
                    .and_then(|n| n.parse().ok())
                    .unwrap_or_else(|| panic!("lỗi không nêu vị trí: {message}"));
                assert!(message.contains("(rule "), "{message}");
                Err(index)
            }
            Err(e) => panic!("{e}"),
        }
    }

    /// Các hàng của bảng "chuỗi kịch bản -> đường cửa sổ -> headless" (rustdoc của [`InputScript`],
    /// `docs/research/e-textsrc.md`). Đối chiếu với đường cửa sổ thật ở
    /// `platform::tests::headless_text_checks_accept_exactly_what_the_window_path_emits`.
    #[test]
    fn text_rules_accept_only_sequences_the_window_path_can_emit() {
        use TextStep::*;
        let rows: &[(&str, TextSteps, Result<(), usize>)] = &[
            (
                "Key a + chữ a",
                &[(10, Press("a")), (10, Text("a"))],
                Ok(()),
            ),
            (
                "Key a + chữ a + commit a",
                &[(10, Press("a")), (10, Text("a")), (10, Commit("a"))],
                Err(2),
            ),
            (
                "Key a + chữ a + commit a ở mốc sau",
                &[(10, Press("a")), (10, Text("a")), (11, Commit("a"))],
                Err(2),
            ),
            (
                "Key a + commit a (commit nhận nhầm là chữ của phím)",
                &[(10, Press("a")), (10, Commit("a"))],
                Err(1),
            ),
            (
                "commit a + Key None",
                &[(10, Commit("a")), (10, Bare)],
                Ok(()),
            ),
            (
                "commit a + Key a + chữ a",
                &[(10, Commit("a")), (10, Press("a")), (10, Text("a"))],
                Err(1),
            ),
            (
                "Key a + chữ a + commit ấ",
                &[(10, Press("a")), (10, Text("a")), (10, Commit("ấ"))],
                Ok(()),
            ),
            (
                "Key a + chữ a + lặp a + chữ a",
                &[
                    (10, Press("a")),
                    (10, Text("a")),
                    (11, Repeat("a")),
                    (11, Text("a")),
                ],
                Ok(()),
            ),
            (
                "Key a (lặp) + chữ a + commit a",
                &[(10, Repeat("a")), (10, Text("a")), (10, Commit("a"))],
                Err(2),
            ),
            (
                "commit a, Key None, lặp a + chữ a, commit a (r2 mục 2)",
                &[
                    (10, Commit("a")),
                    (10, Bare),
                    (11, Repeat("a")),
                    (11, Text("a")),
                    (12, Commit("a")),
                ],
                Err(4),
            ),
            (
                "commit a, Key None, lặp a + chữ a",
                &[
                    (10, Commit("a")),
                    (10, Bare),
                    (11, Repeat("a")),
                    (11, Text("a")),
                ],
                Ok(()),
            ),
            (
                "Key a + chữ a, Key None (Shift), commit a",
                &[
                    (10, Press("a")),
                    (10, Text("a")),
                    (10, Bare),
                    (10, Commit("a")),
                ],
                Err(3),
            ),
            (
                "Key a + chữ a, nhả, commit a",
                &[
                    (10, Press("a")),
                    (10, Text("a")),
                    (10, Release),
                    (10, Commit("a")),
                ],
                Ok(()),
            ),
            (
                "Key a 10 ms, chữ a 20 ms",
                &[(10, Press("a")), (20, Text("a"))],
                Err(0),
            ),
            (
                "Key a, sự kiện khác, chữ a (cùng mốc)",
                &[(10, Press("a")), (10, Pointer), (10, Text("a"))],
                Err(0),
            ),
            ("Key a không có chữ theo sau", &[(10, Press("a"))], Err(0)),
            (
                "Key a + chữ b",
                &[(10, Press("a")), (10, Text("b"))],
                Err(0),
            ),
            (
                "Key a + chữ a + TextInput a trần (độc lập)",
                &[(10, Press("a")), (10, Text("a")), (10, Text("a"))],
                Err(2),
            ),
            (
                "Key a + chữ a, sự kiện khác, commit a (chưa nhả)",
                &[
                    (10, Press("a")),
                    (10, Text("a")),
                    (10, Pointer),
                    (10, Commit("a")),
                ],
                Err(3),
            ),
            (
                "commit a + commit a (cùng nguồn)",
                &[(10, Commit("a")), (10, Commit("a"))],
                Ok(()),
            ),
            (
                "Key a + chữ a + lặp a + chữ a + commit a",
                &[
                    (10, Press("a")),
                    (10, Text("a")),
                    (11, Repeat("a")),
                    (11, Text("a")),
                    (12, Commit("a")),
                ],
                Err(4),
            ),
            (
                "Key None 10 ms, commit a 20 ms",
                &[(10, Bare), (20, Commit("a"))],
                Ok(()),
            ),
            (
                "Key None + commit ấ + nhả",
                &[(10, Bare), (10, Commit("ấ")), (10, Release)],
                Ok(()),
            ),
            ("TextInput trần một mình", &[(10, Text("a"))], Ok(())),
        ];
        for (name, steps, expected) in rows {
            let script = text_script(steps);
            assert_eq!(text_verdict(&script), *expected, "{name}");
        }
        // `type_text` luôn hợp lệ, kể cả theo sau là commit cùng chữ (đã qua lần nhả).
        let typed = InputScript::new()
            .type_text(ms(10), "aa ấ", ms(1))
            .unwrap()
            .with_ime_commit(ms(20), "a")
            .unwrap();
        assert_eq!(text_verdict(&typed), Ok(()));
        // Commit "a" rồi `type_text` "a" trước lần nhả nào: đường cửa sổ bỏ chữ của phím (quy tắc d).
        let typed_after_commit = InputScript::new()
            .with_ime_commit(ms(10), "a")
            .unwrap()
            .type_text(ms(10), "a", ms(1))
            .unwrap();
        assert_eq!(text_verdict(&typed_after_commit), Err(1));
    }

    /// Phản ứng của [`TextLog`] với lần nhấn có chữ.
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum OnKeyText {
        Nothing,
        /// Đặt một hẹn vào quá khứ (`set_timer_at(now - 1 ms)`): mốc sớm hơn `TextInput` của phím.
        PastTimer,
        Exit,
    }

    /// Ghi mọi sự kiện app nhận.
    struct TextLog {
        log: Arc<Mutex<Vec<PlatformEvent>>>,
        on_key_text: OnKeyText,
    }

    impl App for TextLog {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            if matches!(event, PlatformEvent::Key { text: Some(_), .. }) {
                match self.on_key_text {
                    OnKeyText::Nothing => {}
                    OnKeyText::PastTimer => {
                        ctx.set_timer_at(ctx.now.checked_sub(ms(1)).unwrap())
                            .unwrap();
                    }
                    OnKeyText::Exit => ctx.exit(),
                }
            }
            self.log.lock().unwrap().push(event);
        }
    }

    /// Chạy `script` qua driver (không cần font hay GPU), trả kết quả và mọi sự kiện app nhận.
    fn drive_text(
        script: InputScript,
        max_events: u64,
        on_key_text: OnKeyText,
    ) -> (Result<(), Error>, Vec<PlatformEvent>) {
        let log = Arc::new(Mutex::new(Vec::new()));
        let app = TextLog {
            log: log.clone(),
            on_key_text,
        };
        let config = virtual_config(ms(30)).with_max_events(max_events);
        let result = drive_virtual(config, script, app);
        let events = log.lock().unwrap().clone();
        (result, events)
    }

    /// Nguồn của từng `TextInput` theo quy tắc ở [`PlatformEvent::TextInput`], đọc từ sự kiện app
    /// nhận: `true` nếu là chữ của phím (ngay sau `Key` có `text` bằng nó), `false` nếu độc lập.
    fn text_sources(events: &[PlatformEvent]) -> Vec<(String, bool)> {
        let mut announced: Option<String> = None;
        let mut sources = Vec::new();
        for event in events {
            match event {
                PlatformEvent::Key { text, .. } => announced.clone_from(text),
                PlatformEvent::TextInput(text) => {
                    let from_key = announced.take().as_ref() == Some(text);
                    sources.push((text.clone(), from_key));
                }
                _ => announced = None,
            }
        }
        sources
    }

    /// Kịch bản hợp lệ đến app NGUYÊN VĂN: không sự kiện nào bị bỏ, sửa hay thêm, và nguồn mà app
    /// suy ra khớp ý người viết. Các ca hồi quy IME (trước ở `tests/headless_script.rs`, bị bỏ qua khi
    /// thiếu font) chạy ở đây trên mọi máy.
    #[test]
    fn valid_text_scripts_reach_the_app_verbatim() {
        use TextStep::*;
        let ime = |t: &str| (t.to_owned(), false);
        let typed = |t: &str| (t.to_owned(), true);
        let cases: Vec<(TextSteps, Vec<(String, bool)>)> = vec![
            // Phím chốt chữ do IME xử lý (không chữ) rồi commit ngay sau (u6-r4).
            (
                &[(10, Bare), (10, Commit("ấ")), (10, Release)],
                vec![ime("ấ")],
            ),
            // Chữ của phím rồi commit chuỗi khác: chữ của phím không mất.
            (
                &[
                    (10, Press("a")),
                    (10, Text("a")),
                    (10, Commit("ấ")),
                    (10, Release),
                ],
                vec![typed("a"), ime("ấ")],
            ),
            // Commit trước, phím cùng chữ sau: đường cửa sổ đã bỏ chữ của phím (`text: None`).
            (
                &[(10, Commit("ê")), (10, Bare), (10, Release)],
                vec![ime("ê")],
            ),
            // Commit cùng chữ sau lần nhả: lần gõ mới, văn bản độc lập.
            (
                &[
                    (10, Press("a")),
                    (10, Text("a")),
                    (10, Release),
                    (10, Commit("a")),
                ],
                vec![typed("a"), ime("a")],
            ),
            // Hai commit cùng chuỗi liên tiếp: cùng nguồn, không trùng.
            (
                &[
                    (10, Press("a")),
                    (10, Text("a")),
                    (10, Commit("ấ")),
                    (10, Commit("ấ")),
                    (11, Release),
                ],
                vec![typed("a"), ime("ấ"), ime("ấ")],
            ),
            // Giữ phím: lặp cùng chữ.
            (
                &[
                    (10, Press("a")),
                    (10, Text("a")),
                    (11, Repeat("a")),
                    (11, Text("a")),
                    (12, Release),
                ],
                vec![typed("a"), typed("a")],
            ),
        ];
        for (steps, sources) in cases {
            let script = text_script(steps);
            let expected: Vec<PlatformEvent> = timed(&script).into_iter().map(|(_, e)| e).collect();
            let (result, events) = drive_text(script, 100, OnKeyText::Nothing);
            result.unwrap();
            assert!(
                matches!(events[0], PlatformEvent::Resized { .. }),
                "{events:?}"
            );
            assert_eq!(events[1..], expected, "{steps:?}");
            assert_eq!(text_sources(&events), sources, "{steps:?}");
        }
    }

    /// Kịch bản không hợp lệ bị từ chối TRƯỚC khi app nhận bất cứ sự kiện nào (kể cả `Resized`).
    #[test]
    fn invalid_text_scripts_fail_before_any_event_is_delivered() {
        use TextStep::*;
        let rows: [&[(u64, TextStep)]; 4] = [
            &[(10, Press("a")), (10, Text("a")), (10, Commit("a"))],
            &[(10, Press("a")), (10, Commit("a"))],
            &[(10, Commit("a")), (10, Press("a")), (10, Text("a"))],
            &[(10, Press("a")), (20, Text("a"))],
        ];
        for steps in rows {
            let (result, events) = drive_text(text_script(steps), 100, OnKeyText::Nothing);
            assert!(
                matches!(result, Err(Error::InvalidEvent(_))),
                "{steps:?}: {result:?}"
            );
            assert!(events.is_empty(), "{events:?}");
        }
    }

    /// r2 mục 3: mốc tràn vẫn là `Error::Budget`, kể cả ở commit mà đường cửa sổ sẽ nuốt (trước đây
    /// bị lọc bỏ trước khi mốc được kiểm). Mốc được kiểm trước văn bản.
    #[test]
    fn an_overflowing_mark_is_a_budget_error_even_on_a_swallowed_commit() {
        use TextStep::*;
        let base = text_script(&[(10, Press("a")), (10, Text("a"))]);
        for script in [
            base.clone().with_ime_commit(Duration::MAX, "a").unwrap(),
            base.with_ime_commit(Duration::MAX, "ấ").unwrap(),
        ] {
            let (result, events) = drive_text(script, 100, OnKeyText::Nothing);
            assert!(matches!(result, Err(Error::Budget(_))), "{result:?}");
            assert!(events.is_empty(), "{events:?}");
        }
    }

    /// Chữ của phím và `TextInput` của nó được phát trong CÙNG bước, như `dispatch_in_order` của
    /// đường cửa sổ: hẹn mà callback của phím đặt vào quá khứ (mốc sớm hơn `TextInput`) vẫn tới sau
    /// `TextInput`. Phím làm app thoát thì không có `TextInput`.
    #[test]
    fn key_text_and_its_text_input_are_delivered_in_one_step() {
        use TextStep::*;
        let steps = [(10, Press("a")), (10, Text("a")), (20, Release)];
        let (result, events) = drive_text(text_script(&steps), 100, OnKeyText::PastTimer);
        result.unwrap();
        let kinds: Vec<&str> = events
            .iter()
            .map(|e| match e {
                PlatformEvent::Resized { .. } => "Resized",
                PlatformEvent::Key {
                    state: ButtonState::Pressed,
                    ..
                } => "Press",
                PlatformEvent::Key { .. } => "Release",
                PlatformEvent::TextInput(_) => "Text",
                PlatformEvent::Timer(_) => "Timer",
                _ => "other",
            })
            .collect();
        assert_eq!(kinds, ["Resized", "Press", "Text", "Timer", "Release"]);

        let (result, events) = drive_text(text_script(&steps), 100, OnKeyText::Exit);
        result.unwrap();
        assert_eq!(events.len(), 2, "{events:?}");
        assert!(matches!(events[1], PlatformEvent::Key { .. }), "{events:?}");
    }

    /// Không sự kiện nào bị lọc: mỗi sự kiện kịch bản tính vào `max_events` (cộng `Resized` đầu).
    #[test]
    fn every_script_event_counts_toward_max_events() {
        use TextStep::*;
        let steps = [
            (10, Press("a")),
            (10, Text("a")),
            (10, Commit("ấ")),
            (10, Release),
        ];
        let (result, events) = drive_text(text_script(&steps), 5, OnKeyText::Nothing);
        result.unwrap();
        assert_eq!(events.len(), 5);
        let (result, _) = drive_text(text_script(&steps), 4, OnKeyText::Nothing);
        assert!(matches!(result, Err(Error::Budget(_))), "{result:?}");
    }

    #[test]
    fn type_text_gives_us_layout_physical_keys_matching_press_and_release() {
        let script = InputScript::new()
            .type_text(Duration::ZERO, "aA!1?\n\té", Duration::ZERO)
            .unwrap();
        let mut pressed = Vec::new();
        let mut released = Vec::new();
        for entry in &script.events {
            if let Some(PlatformEvent::Key {
                physical, state, ..
            }) = entry.event()
            {
                match state {
                    ButtonState::Pressed => pressed.push(*physical),
                    ButtonState::Released => released.push(*physical),
                }
            }
        }
        let expected = [
            PhysicalKey::KeyA,
            PhysicalKey::KeyA,
            PhysicalKey::Digit1,
            PhysicalKey::Digit1,
            PhysicalKey::Slash,
            PhysicalKey::Enter,
            PhysicalKey::Tab,
            PhysicalKey::Unidentified(0),
        ];
        assert_eq!(pressed, expected);
        assert_eq!(released, expected);
    }

    #[test]
    fn with_key_sets_the_physical_key_explicitly() {
        let shift = Modifiers {
            shift: true,
            ..Modifiers::default()
        };
        let script = InputScript::new()
            .with_key(
                ms(1),
                Key::Character("!".into()),
                PhysicalKey::Digit1,
                ButtonState::Pressed,
                shift,
            )
            .unwrap()
            .with_key(
                ms(2),
                Key::Character("1".into()),
                PhysicalKey::Digit1,
                ButtonState::Released,
                Modifiers::default(),
            )
            .unwrap();
        assert_eq!(
            timed(&script),
            vec![
                (
                    ms(1),
                    PlatformEvent::key_with_physical(
                        Key::Character("!".into()),
                        PhysicalKey::Digit1,
                        ButtonState::Pressed,
                        false,
                        shift,
                    )
                ),
                (
                    ms(2),
                    PlatformEvent::key_with_physical(
                        Key::Character("1".into()),
                        PhysicalKey::Digit1,
                        ButtonState::Released,
                        false,
                        Modifiers::default(),
                    )
                ),
            ]
        );
    }

    #[test]
    fn type_text_is_delivered_as_key_text_key() {
        let (app, log) = scripted(None, None);
        let script = InputScript::new().type_text(ms(1), "ấ", ms(1)).unwrap();
        let runner = HeadlessRunner::new(virtual_config(ms(10))).with_script(script);
        match runner.run(app, |_| {}) {
            Ok(()) => {}
            Err(Error::Font(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => return,
            Err(e) => panic!("{e}"),
        }
        let log = log.lock().unwrap();
        assert_eq!(log.len(), 4, "{log:?}");
        assert!(
            log[1].starts_with("Key") && log[1].contains("Pressed"),
            "{log:?}"
        );
        assert_eq!(log[2], "TextInput(\"ấ\")");
        assert!(
            log[3].starts_with("Key") && log[3].contains("Released"),
            "{log:?}"
        );
    }

    #[test]
    fn scripted_events_count_toward_max_events() {
        let (app, log) = scripted(None, None);
        let script = InputScript::new().type_text(ms(1), "abc", ms(1)).unwrap(); // 9 sự kiện
        let config = virtual_config(ms(100)).with_max_events(4);
        let r = HeadlessRunner::new(config)
            .with_script(script)
            .run(app, |_| {});
        if font_skip(&r) {
            return;
        }
        assert!(matches!(r, Err(Error::Budget(_))), "{r:?}");
        // `Resized` ban đầu + 3 sự kiện kịch bản đã tới app; sự kiện thứ 5 bị chặn.
        assert_eq!(log.lock().unwrap().len(), 4);
    }

    #[test]
    fn app_exit_in_the_middle_of_the_script_stops_immediately() {
        let (app, log) = scripted(None, Some("TextInput"));
        let script = InputScript::new()
            .with(ms(1), PlatformEvent::FocusChanged(true))
            .unwrap()
            .with(ms(2), PlatformEvent::TextInput("x".into()))
            .unwrap()
            .with(ms(2), PlatformEvent::FocusChanged(false))
            .unwrap()
            .with(ms(3), PlatformEvent::FocusChanged(false))
            .unwrap();
        // `duration` hữu hạn làm chốt: nếu `exit` không dừng được thì vòng lặp vẫn ngừng ở 100 ms
        // và log có thêm sự kiện mốc 3 ms, nên assert dưới đây báo lỗi thay vì treo bộ test.
        let config = virtual_config(ms(100));
        let r = HeadlessRunner::new(config)
            .with_script(script)
            .run(app, |_| {});
        if font_skip(&r) {
            return;
        }
        r.unwrap();
        let log = log.lock().unwrap();
        assert_eq!(log.len(), 3, "{log:?}");
        assert_eq!(log[2], "TextInput(\"x\")");
    }

    #[test]
    fn run_without_script_equals_the_empty_runner() {
        let a = Ticker::default();
        let b = Ticker::default();
        let (la, lb) = (a.log.clone(), b.log.clone());
        let config = virtual_config(Duration::from_secs(1));
        let ra = run(config, a, |_| {});
        let rb = HeadlessRunner::new(config).run(b, |_| {});
        if font_skip(&ra) {
            return;
        }
        ra.unwrap();
        rb.unwrap();
        assert_eq!(*la.lock().unwrap(), *lb.lock().unwrap());
        assert_eq!(*la.lock().unwrap(), conformance::expected());
    }

    /// Ghi (thời gian ảo kể từ `Resized` đầu, sự kiện) bằng `ctx.now`; hẹn một `Timer` ở 10 ms.
    struct Stamped {
        log: Arc<Mutex<Vec<(Duration, String)>>>,
        origin: Option<Instant>,
    }
    impl App for Stamped {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            let origin = *self.origin.get_or_insert(ctx.now);
            if matches!(event, PlatformEvent::Resized { .. }) {
                ctx.set_timer_after(ms(10)).unwrap();
            }
            self.log
                .lock()
                .unwrap()
                .push((ctx.now - origin, format!("{event:?}")));
        }
    }

    /// Khoá mốc ảo: mỗi sự kiện kịch bản tới đúng mốc của nó, không dồn về `duration`. Nếu vòng chờ
    /// không tính mốc kế tiếp của kịch bản thì đồng hồ ảo nhảy thẳng tới 1 s và test này đỏ.
    #[test]
    fn script_events_arrive_at_their_virtual_marks() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let app = Stamped {
            log: log.clone(),
            origin: None,
        };
        let script = InputScript::new()
            .with(ms(15), PlatformEvent::FocusChanged(false))
            .unwrap()
            .with(ms(5), PlatformEvent::FocusChanged(true))
            .unwrap()
            .with(ms(10), PlatformEvent::TextInput("b".into()))
            .unwrap();
        let r = HeadlessRunner::new(virtual_config(Duration::from_secs(1)))
            .with_script(script)
            .run(app, |_| {});
        if font_skip(&r) {
            return;
        }
        r.unwrap();
        let log = log.lock().unwrap();
        let stamps: Vec<(Duration, &str)> = log
            .iter()
            .map(|(at, text)| (*at, text.split(['(', ' ']).next().unwrap_or(text)))
            .collect();
        assert_eq!(
            stamps,
            [
                (Duration::ZERO, "Resized"),
                (ms(5), "FocusChanged"),
                (ms(10), "TextInput"),
                (ms(10), "Timer"),
                (ms(15), "FocusChanged"),
            ],
            "{log:?}"
        );
    }

    fn focus() -> PlatformEvent {
        PlatformEvent::FocusChanged(true)
    }

    /// Kịch bản có đúng `n` sự kiện, thêm theo mốc tăng dần (đường đuôi O(1)).
    fn filled(n: usize) -> InputScript {
        let mut script = InputScript::new();
        for i in 0..n {
            script
                .push(Duration::from_nanos(i as u64), focus())
                .unwrap();
        }
        script
    }

    #[test]
    fn script_at_the_cap_rejects_one_more_event() {
        let mut script = filled(MAX_SCRIPT_EVENTS);
        assert_eq!(script.len(), MAX_SCRIPT_EVENTS);
        let r = script.push(Duration::ZERO, focus());
        assert!(matches!(r, Err(Error::Budget(_))), "{r:?}");
        assert_eq!(script.len(), MAX_SCRIPT_EVENTS);
        let r = script.type_text(Duration::ZERO, "a", ms(1));
        assert!(matches!(r, Err(Error::Budget(_))), "{r:?}");
    }

    #[test]
    fn type_text_that_would_cross_the_cap_is_rejected() {
        // Một ký tự là 3 sự kiện: vừa đủ tới trần; hai ký tự thì vượt.
        let r = filled(MAX_SCRIPT_EVENTS - 3).type_text(ms(1), "ab", ms(1));
        assert!(matches!(r, Err(Error::Budget(_))), "{r:?}");
        let full = filled(MAX_SCRIPT_EVENTS - 3)
            .type_text(ms(1), "a", ms(1))
            .unwrap();
        assert_eq!(full.len(), MAX_SCRIPT_EVENTS);
    }

    #[test]
    fn huge_type_text_is_rejected_up_front() {
        // 10 triệu ký tự sẽ thành 30 triệu sự kiện; phải bị từ chối bằng kết quả, không cấp phát.
        let text = "a".repeat(10_000_000);
        let r = InputScript::new().type_text(Duration::ZERO, &text, ms(1));
        assert!(matches!(r, Err(Error::Budget(_))), "{r:?}");
        // Ký tự điều khiển (2 sự kiện mỗi ký tự) cũng được tính.
        let text = "\n".repeat(MAX_SCRIPT_EVENTS / 2 + 1);
        let r = InputScript::new().type_text(Duration::ZERO, &text, ms(1));
        assert!(matches!(r, Err(Error::Budget(_))), "{r:?}");
        // Dưới trần thì chạy bình thường.
        let ok = InputScript::new()
            .type_text(Duration::ZERO, &"\n".repeat(MAX_SCRIPT_EVENTS / 2), ms(1))
            .unwrap();
        assert_eq!(ok.len(), MAX_SCRIPT_EVENTS);
    }

    #[test]
    fn type_text_keeps_older_events_first_at_the_same_mark_and_time_order() {
        let existing = [ms(2), ms(5), ms(5), ms(9)];
        let mut script = InputScript::new();
        for (i, at) in existing.into_iter().enumerate() {
            script
                .push(at, PlatformEvent::TextInput(format!("old{i}")))
                .unwrap();
        }
        // Ký tự thứ hai ở mốc 5 ms, cùng mốc với hai sự kiện cũ: cũ đứng trước.
        let script = script.type_text(ms(0), "xy", ms(5)).unwrap();
        let marks: Vec<Duration> = script.events.iter().map(|e| e.at).collect();
        assert!(marks.is_sorted(), "{marks:?}");
        let at_5: Vec<String> = timed(&script)
            .into_iter()
            .filter(|(at, _)| *at == ms(5))
            .map(|(_, e)| format!("{e:?}"))
            .collect();
        assert!(
            at_5[0].contains("old1") && at_5[1].contains("old2"),
            "{at_5:?}"
        );
        assert!(at_5[2].starts_with("Key"), "{at_5:?}");
        assert_eq!(script.len(), 4 + 6);
        // Thêm sau cùng mốc đuôi: đứng sau (đường đuôi giữ thứ tự thêm).
        let mut script = script;
        script
            .push(ms(9), PlatformEvent::TextInput("last".into()))
            .unwrap();
        assert!(
            format!("{:?}", script.events.last().unwrap().event()).contains("last"),
            "{:?}",
            script.events
        );
    }

    #[test]
    fn script_time_that_overflows_instant_is_a_budget_error() {
        for script in [
            InputScript::new().with(Duration::MAX, focus()).unwrap(),
            InputScript::new()
                .type_text(Duration::MAX, "a", ms(1))
                .unwrap(),
        ] {
            let r = HeadlessRunner::new(virtual_config(ms(10)))
                .with_script(script)
                .run(Recorder(Arc::default()), |_| {});
            // Lỗi tràn được kiểm trước khi tạo `TextSystem`, nên không phụ thuộc font.
            assert!(
                matches!(&r, Err(Error::Budget(m)) if m.contains("script time")),
                "{r:?}"
            );
        }
    }

    #[test]
    fn resized_with_bad_size_is_accepted_by_push_and_harmless_when_nothing_draws() {
        let sizes = [
            Size::new(0.0, 0.0),
            Size::new(-5.0, 10.0),
            Size::new(f32::NAN, 10.0),
        ];
        let mut script = InputScript::new();
        for (i, size) in sizes.into_iter().enumerate() {
            let event = PlatformEvent::Resized {
                size,
                scale_factor: 1.0,
            };
            script.push(ms(i as u64 + 1), event).unwrap();
        }
        let (app, log) = scripted(None, None);
        let r = HeadlessRunner::new(virtual_config(ms(50)))
            .with_script(script)
            .run(app, |_| panic!("app này không được vẽ"));
        if font_skip(&r) {
            return;
        }
        r.unwrap();
        assert_eq!(log.lock().unwrap().len(), 4);
    }

    // --- Thứ tự phát: các trường hợp Codex nêu ở vòng r4, và mô hình tham chiếu. ---

    /// Chạy với đồng hồ ảo thật (`VirtualPacer`) và `TextSystem::deterministic`: không cần font.
    fn drive_virtual(
        config: HeadlessConfig,
        script: InputScript,
        app: impl App,
    ) -> Result<(), Error> {
        drive_with(
            config,
            script,
            app,
            |_| panic!("app này không được vẽ"),
            &VirtualPacer(ManualClock::new()),
            || Ok(TextSystem::deterministic()),
        )
    }

    /// Một dòng nhật ký sổ cái mà app thấy ở đầu mỗi sự kiện.
    #[derive(Debug, Clone, PartialEq)]
    struct MemorySeen {
        event: &'static str,
        pressure: crate::memory::MemoryPressure,
        profile: crate::memory::MemoryProfile,
        gpu_limit: Option<u64>,
        gpu_held: u64,
        pool_denied: Option<u64>,
        text_cache: bool,
        orphaned: u64,
    }

    fn memory_seen(event: &PlatformEvent, ctx: &Context) -> MemorySeen {
        use crate::memory::CacheKind;
        let stats = ctx.memory_stats();
        let gpu = stats.kind(CacheKind::GpuLayer).unwrap();
        MemorySeen {
            event: match event {
                PlatformEvent::Resized { .. } => "resized",
                PlatformEvent::RedrawRequested => "redraw",
                PlatformEvent::MemoryPressure(_) => "pressure",
                PlatformEvent::Timer(_) => "timer",
                _ => "other",
            },
            pressure: ctx.memory_pressure(),
            profile: ctx.memory_profile(),
            gpu_limit: gpu.limit,
            gpu_held: gpu.held,
            pool_denied: stats
                .cache("macon.viewport_pool", 0)
                .map(|c| c.reserve_denied),
            text_cache: stats.cache("macon.text_layout", 0).is_some(),
            orphaned: stats.caches_orphaned,
        }
    }

    /// Ghi sổ cái thấy ở mỗi sự kiện; đặt hồ sơ, đăng ký rồi bỏ rơi một cache, không vẽ.
    struct MemoryWatcher(Arc<Mutex<Vec<MemorySeen>>>);
    impl App for MemoryWatcher {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            use crate::memory::{CacheDesc, CacheKind, MemoryProfile};
            self.0.lock().unwrap().push(memory_seen(&event, ctx));
            if matches!(event, PlatformEvent::Resized { .. }) {
                ctx.set_memory_profile(MemoryProfile::LowMemory);
                // Quên hủy đăng ký: sổ quét ra ở đầu sự kiện kế tiếp.
                let lost = ctx
                    .register_cache(CacheDesc::new("app.lost", CacheKind::DisplayList))
                    .unwrap();
                assert!(ctx.try_reserve(&lost, 1024).is_granted());
                drop(lost);
            }
        }
    }

    /// 7.1 R0-MEM (3), (5): áp lực đưa vào kịch bản tới app SAU khi sổ đã hạ hạn mức; hồ sơ là lệnh
    /// hoãn; cache bỏ rơi được quét đầu sự kiện kế tiếp; cache chữ của engine đã đăng ký.
    #[test]
    fn scripted_memory_pressure_lowers_limits_before_the_app_sees_it() {
        use crate::memory::{MemoryPressure, MemoryProfile};
        let seen = Arc::new(Mutex::new(Vec::new()));
        let script = InputScript::new()
            .with(
                Duration::from_millis(10),
                PlatformEvent::MemoryPressure(MemoryPressure::Hidden),
            )
            .unwrap()
            .with(
                Duration::from_millis(20),
                PlatformEvent::MemoryPressure(MemoryPressure::Normal),
            )
            .unwrap();
        drive_virtual(
            virtual_config(Duration::from_millis(50)),
            script,
            MemoryWatcher(seen.clone()),
        )
        .unwrap();
        let seen = seen.lock().unwrap();
        let rows: Vec<_> = seen
            .iter()
            .map(|s| (s.event, s.pressure, s.profile, s.gpu_limit, s.orphaned))
            .collect();
        assert_eq!(
            rows,
            [
                (
                    "resized",
                    MemoryPressure::Normal,
                    MemoryProfile::Balanced,
                    Some(64 << 20),
                    0
                ),
                (
                    "pressure",
                    MemoryPressure::Hidden,
                    MemoryProfile::LowMemory,
                    Some(0),
                    1
                ),
                (
                    "pressure",
                    MemoryPressure::Normal,
                    MemoryProfile::LowMemory,
                    Some(16 << 20),
                    1
                ),
            ]
        );
        assert!(
            seen.iter().all(|s| s.text_cache),
            "cache chữ của engine đã đăng ký"
        );
    }

    /// E-TEXTGEN: thế hệ chữ quan sát được trong headless không cần GPU: app đọc `text_generation`
    /// ở mỗi sự kiện của `InputScript` và ghi vào log. Nạp font và đặt cấu hình tăng; đo, đổi scale
    /// (`Resized`), lệnh lỗi thì không; thế hệ không bao giờ giảm.
    #[test]
    fn text_generation_is_observable_through_an_input_script() {
        use crate::input::{ButtonState, Key, Modifiers};
        use crate::text::{FontConfig, FontFamily, TextStyle};
        const MONO: &[u8] = include_bytes!("../tests/fonts/MaconTestMono.ttf");
        struct Watch {
            /// `(thẻ, thế hệ trước, thế hệ sau)` mỗi sự kiện.
            log: Arc<Mutex<Vec<(String, u64, u64)>>>,
            foreign: Option<crate::text::FontId>,
            font: Option<crate::text::FontId>,
        }
        impl App for Watch {
            fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
                let before: u64 = ctx.text_generation();
                let tag = match &event {
                    PlatformEvent::Resized { scale_factor, .. } => {
                        format!("resized@{scale_factor}")
                    }
                    PlatformEvent::Key {
                        key: Key::Character(c),
                        state: ButtonState::Pressed,
                        ..
                    } => {
                        match c.as_str() {
                            "l" => self.font = Some(ctx.load_font(MONO.to_vec()).expect("load")),
                            "j" => assert!(ctx.load_font(vec![0; 16]).is_err()),
                            "g" => ctx
                                .set_generic(FontFamily::Monospace, self.font.expect("đã nạp"))
                                .expect("set generic"),
                            "c" => ctx.set_font_config(FontConfig::default()).expect("config"),
                            "e" => assert!(
                                ctx.set_font_config(
                                    FontConfig::default()
                                        .with_fallback(vec![self.foreign.unwrap()])
                                )
                                .is_err()
                            ),
                            "m" => {
                                ctx.measure_text("iiii MMMM", &TextStyle::new(16.0));
                            }
                            "s" => {
                                // Tra font hệ thống (headless dùng font tất định nên là `None`).
                                let _ = ctx.system_font("No Such Family 7f3a");
                            }
                            _ => {}
                        }
                        format!("key-{c}")
                    }
                    _ => return,
                };
                self.log
                    .lock()
                    .unwrap()
                    .push((tag, before, ctx.text_generation()));
            }
        }

        let key = |c: &str| {
            PlatformEvent::key(
                Key::Character(c.into()),
                ButtonState::Pressed,
                false,
                Modifiers::default(),
            )
        };
        let mut script = InputScript::new();
        // Thứ tự: nạp, đo, scale 2, đặt generic, nạp rác, config lỗi, config ok, tra hệ thống, đo.
        let steps = [
            key("l"),
            key("m"),
            PlatformEvent::Resized {
                size: conformance::size(),
                scale_factor: 2.0,
            },
            key("g"),
            key("j"),
            key("e"),
            key("c"),
            key("s"),
            key("m"),
        ];
        for (i, event) in steps.into_iter().enumerate() {
            script = script
                .with(Duration::from_millis(10 + i as u64), event)
                .unwrap();
        }
        let mut other = TextSystem::deterministic();
        let foreign = other.load_font(MONO.to_vec()).unwrap();
        let log = Arc::new(Mutex::new(Vec::new()));
        drive_virtual(
            virtual_config(Duration::from_millis(100)),
            script,
            Watch {
                log: log.clone(),
                foreign: Some(foreign),
                font: None,
            },
        )
        .unwrap();
        let log = log.lock().unwrap();
        let rows: Vec<(&str, bool)> = log
            .iter()
            .map(|(tag, before, after)| (tag.as_str(), after > before))
            .collect();
        assert_eq!(
            rows,
            [
                ("resized@1", false),
                ("key-l", true),
                ("key-m", false),
                ("resized@2", false),
                ("key-g", true),
                ("key-j", false),
                ("key-e", false),
                ("key-c", true),
                ("key-s", false),
                ("key-m", false),
            ],
            "(sự kiện, thế hệ có tăng): {log:?}"
        );
        // Không bao giờ giảm và liền mạch giữa các sự kiện: sau của sự kiện trước = trước của sự kiện sau.
        for pair in log.windows(2) {
            assert_eq!(pair[0].2, pair[1].1, "{log:?}");
        }
        assert!(log.iter().all(|(_, before, after)| after >= before));
        assert_eq!(log[0].1, 0, "thế hệ bắt đầu từ 0");
    }

    /// Vẽ một viewport mỗi khung; mỗi khung hẹn một `Timer` để thấy sổ SAU khung.
    struct ViewportPressure(Arc<Mutex<Vec<MemorySeen>>>);
    impl App for ViewportPressure {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            use crate::display_list::{DisplayList, RectPrimitive, ViewportPrimitive};
            use crate::geometry::{Point, Rect};
            self.0.lock().unwrap().push(memory_seen(&event, ctx));
            match event {
                PlatformEvent::Resized { .. } | PlatformEvent::MemoryPressure(_) => {
                    ctx.request_redraw();
                }
                PlatformEvent::RedrawRequested => {
                    let mut content = DisplayList::new();
                    content.push_rect(RectPrimitive::new(
                        Rect::new(Point::new(2.0, 2.0), Size::new(8.0, 8.0)),
                        Color::rgb(1.0, 0.0, 0.0),
                    ));
                    let mut list = DisplayList::new();
                    list.push_viewport(ViewportPrimitive::new(
                        Rect::new(Point::new(4.0, 4.0), Size::new(32.0, 16.0)),
                        Color::BLACK,
                        content,
                    ));
                    ctx.draw(list);
                    ctx.set_timer_after(Duration::from_millis(1)).unwrap();
                }
                _ => {}
            }
        }
    }

    // --- Clipboard qua driver, không phụ thuộc font hệ thống (`TextSystem::deterministic`). ---
    // `tests/headless_clipboard.rs` chạy cùng các ca qua API công khai (`HeadlessRunner`) nhưng bị bỏ qua
    // trên máy không có font; các ca dưới đây chạy trên mọi máy.

    /// Clipboard trong bộ nhớ có đếm số lần đọc/ghi, để kiểm backend có bị chạm hay không.
    #[derive(Clone, Default)]
    struct CountedMemory {
        text: Arc<Mutex<String>>,
        gets: Arc<Mutex<usize>>,
    }

    impl ClipboardBackend for CountedMemory {
        fn get_text(&mut self) -> Result<String, crate::clipboard::ClipboardError> {
            *self.gets.lock().unwrap() += 1;
            Ok(self.text.lock().unwrap().clone())
        }

        fn set_text(&mut self, text: String) -> Result<(), crate::clipboard::ClipboardError> {
            *self.text.lock().unwrap() = text;
            Ok(())
        }
    }

    type ClipHandler = Box<dyn FnMut(&PlatformEvent, &mut Context)>;

    /// Ghi lại mọi sự kiện rồi giao cho `handler`.
    struct ClipRecorder {
        log: Arc<Mutex<Vec<PlatformEvent>>>,
        handler: ClipHandler,
    }

    impl App for ClipRecorder {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            (self.handler)(&event, ctx);
            self.log.lock().unwrap().push(event);
        }
    }

    /// Chạy `script` 1 s ảo với `handler` trên clipboard đếm lời gọi. Trả nhật ký sự kiện và clipboard.
    /// Trần sự kiện cho `run_clip`: dư cho mọi ca hợp lệ, thấp để vòng lặp xin đọc dừng ngay.
    const MAX_CLIP_EVENTS: u64 = 32;

    fn run_clip(
        script: InputScript,
        handler: impl FnMut(&PlatformEvent, &mut Context) + 'static,
    ) -> (Vec<PlatformEvent>, CountedMemory) {
        let log = Arc::new(Mutex::new(Vec::new()));
        let app = ClipRecorder {
            log: log.clone(),
            handler: Box::new(handler),
        };
        let clipboard = CountedMemory::default();
        // Chuỗi hợp lệ của các ca này dưới 10 sự kiện. Ngưỡng thấp để app xin đọc lặp mà engine lỡ phát tiếp
        // dừng bằng `Error::Budget` (`unwrap` bên dưới hỏng test) trước khi `Driver::deliver` đệ quy tràn stack.
        let config = virtual_config(Duration::from_secs(1)).with_max_events(MAX_CLIP_EVENTS);
        drive_with_clipboard(
            config,
            script,
            app,
            |_| panic!("app này không được vẽ"),
            &VirtualPacer(ManualClock::new()),
            || Ok(TextSystem::deterministic()),
            clipboard.clone(),
        )
        .unwrap();
        let log = log.lock().unwrap().clone();
        (log, clipboard)
    }

    fn clip_key(state: ButtonState) -> PlatformEvent {
        PlatformEvent::key(
            Key::Named(NamedKey::Insert),
            state,
            false,
            Modifiers::default(),
        )
    }

    fn clip_middle(state: ButtonState) -> PlatformEvent {
        PlatformEvent::PointerButton {
            button: crate::runtime::input::PointerButton::Middle,
            state,
            position: crate::geometry::Point::new(3.0, 4.0),
        }
    }

    fn clip_replies(
        log: &[PlatformEvent],
    ) -> Vec<Result<String, crate::clipboard::ClipboardError>> {
        log.iter()
            .filter_map(|event| match event {
                PlatformEvent::ClipboardText(result) => Some(result.clone()),
                _ => None,
            })
            .collect()
    }

    fn is_key(event: &PlatformEvent) -> bool {
        matches!(event, PlatformEvent::Key { .. })
    }

    #[test]
    fn clipboard_write_then_read_in_a_key_gesture_keeps_nfd_bytes_and_arrives_right_after() {
        const NFD: &str =
            "Tie\u{302}\u{301}ng Vie\u{323}\u{302}t to\u{302}\u{309} ho\u{31b}\u{323}p";
        let script = InputScript::new()
            .with(ms(10), clip_key(ButtonState::Pressed))
            .unwrap();
        let (log, clipboard) = run_clip(script, |event, ctx| {
            if is_key(event) {
                ctx.set_clipboard_text(NFD).unwrap();
                ctx.request_clipboard_text();
            }
        });
        let index = log.iter().position(is_key).unwrap();
        match &log[index + 1] {
            PlatformEvent::ClipboardText(Ok(text)) => assert_eq!(text.as_bytes(), NFD.as_bytes()),
            other => panic!("{other:?}"),
        }
        assert_eq!(clip_replies(&log).len(), 1, "{log:?}");
        assert_eq!(*clipboard.gets.lock().unwrap(), 1);
    }

    #[test]
    fn clipboard_empty_read_gives_not_text() {
        let script = InputScript::new()
            .with(ms(5), clip_key(ButtonState::Released))
            .unwrap();
        let (log, _) = run_clip(script, |event, ctx| {
            if is_key(event) {
                ctx.request_clipboard_text();
            }
        });
        assert_eq!(
            clip_replies(&log),
            [Err(crate::clipboard::ClipboardError::NotText)]
        );
    }

    #[test]
    fn clipboard_reads_outside_a_gesture_are_refused_without_touching_the_backend() {
        use crate::clipboard::ClipboardError::NotAllowed;
        // Hẹn giờ (5 ms) ghi rồi xin đọc; `TextInput` (10 ms) xin đọc: cả hai không phải cử chỉ. Nhả chuột
        // giữa (20 ms) là cử chỉ nên đọc được văn bản hẹn giờ đã ghi.
        let script = InputScript::new()
            .with(ms(10), PlatformEvent::TextInput("v".into()))
            .unwrap()
            .with(ms(20), clip_middle(ButtonState::Released))
            .unwrap();
        let (log, clipboard) = run_clip(script, |event, ctx| match event {
            PlatformEvent::Resized { .. } => {
                ctx.set_timer_after(ms(5)).unwrap();
            }
            PlatformEvent::Timer(_) => {
                ctx.set_clipboard_text("từ hẹn giờ").unwrap();
                ctx.request_clipboard_text();
            }
            PlatformEvent::TextInput(_) | PlatformEvent::PointerButton { .. } => {
                ctx.request_clipboard_text();
            }
            _ => {}
        });
        assert_eq!(
            clip_replies(&log),
            [
                Err(NotAllowed),
                Err(NotAllowed),
                Ok("từ hẹn giờ".to_string())
            ],
            "{log:?}"
        );
        assert_eq!(*clipboard.gets.lock().unwrap(), 1, "chỉ cử chỉ mới đọc");
    }

    #[test]
    fn clipboard_read_requested_inside_clipboard_text_gets_no_reply() {
        let script = InputScript::new()
            .with(ms(5), clip_key(ButtonState::Pressed))
            .unwrap()
            .with(ms(6), clip_key(ButtonState::Released))
            .unwrap();
        // App sai: xin đọc lại mỗi lần nhận kết quả. Không được thành vòng lặp tới `max_events`.
        let (log, clipboard) = run_clip(script, |event, ctx| {
            if is_key(event) || matches!(event, PlatformEvent::ClipboardText(_)) {
                ctx.request_clipboard_text();
            }
        });
        assert_eq!(
            clip_replies(&log),
            [
                Err(crate::clipboard::ClipboardError::NotText),
                Err(crate::clipboard::ClipboardError::NotText)
            ],
            "một kết quả cho mỗi phím"
        );
        assert_eq!(*clipboard.gets.lock().unwrap(), 2, "không đọc thêm");
    }

    #[test]
    fn clipboard_exit_in_the_same_event_drops_the_reply_and_never_reads() {
        let script = InputScript::new()
            .with(ms(5), clip_key(ButtonState::Pressed))
            .unwrap();
        let (log, clipboard) = run_clip(script, |event, ctx| {
            if is_key(event) {
                ctx.set_clipboard_text("ghi khi thoát").unwrap();
                ctx.request_clipboard_text();
                ctx.exit();
            }
        });
        assert!(clip_replies(&log).is_empty(), "{log:?}");
        assert_eq!(
            *clipboard.gets.lock().unwrap(),
            0,
            "đã thoát: backend không được đọc"
        );
        assert_eq!(
            *clipboard.text.lock().unwrap(),
            "ghi khi thoát",
            "ghi vẫn áp khi thoát"
        );
    }

    #[test]
    fn clipboard_too_large_write_is_rejected_synchronously_and_keeps_the_previous_command() {
        use crate::clipboard::{ClipboardError, MAX_CLIPBOARD_TEXT_BYTES};
        let script = InputScript::new()
            .with(ms(5), clip_key(ButtonState::Pressed))
            .unwrap();
        let errors = Arc::new(Mutex::new(Vec::new()));
        let seen = errors.clone();
        let (log, _) = run_clip(script, move |event, ctx| {
            if is_key(event) {
                ctx.set_clipboard_text("giữ lại").unwrap();
                let len = MAX_CLIPBOARD_TEXT_BYTES + 1;
                seen.lock()
                    .unwrap()
                    .push(ctx.set_clipboard_text("x".repeat(len)));
                ctx.request_clipboard_text();
            }
        });
        assert_eq!(
            *errors.lock().unwrap(),
            [Err(ClipboardError::TooLarge {
                len: MAX_CLIPBOARD_TEXT_BYTES + 1
            })]
        );
        assert_eq!(clip_replies(&log), [Ok("giữ lại".to_string())]);
    }

    /// Ghi lại các sự kiện phím app nhận.
    struct KeyLog(Arc<Mutex<Vec<PlatformEvent>>>);
    impl App for KeyLog {
        fn event(&mut self, event: PlatformEvent, _ctx: &mut Context) {
            if matches!(event, PlatformEvent::Key { .. }) {
                self.0.lock().unwrap().push(event);
            }
        }
    }

    /// 7.1 R0-MEM (3) với GPU: pool viewport giữ texture qua khung khi được đặt trước; `Hidden` (Q8)
    /// đưa GPU Layer về 0 và pool về 0 byte trước khi app nhận sự kiện; khung khi ẩn vẫn vẽ viewport
    /// nhưng không giữ texture (bị từ chối); `Normal` lại thì giữ lại được.
    #[test]
    fn hidden_pressure_empties_the_viewport_pool_and_normal_lets_it_keep_textures() {
        use crate::memory::MemoryPressure;
        let seen = Arc::new(Mutex::new(Vec::new()));
        let script = InputScript::new()
            .with(
                Duration::from_millis(10),
                PlatformEvent::MemoryPressure(MemoryPressure::Hidden),
            )
            .unwrap()
            .with(
                Duration::from_millis(20),
                PlatformEvent::MemoryPressure(MemoryPressure::Normal),
            )
            .unwrap();
        let config = HeadlessConfig {
            prefer_software: true,
            ..virtual_config(Duration::from_millis(50))
        };
        let result = HeadlessRunner::new(config)
            .with_script(script)
            .run(ViewportPressure(seen.clone()), |_| {});
        match result {
            Ok(()) => {}
            Err(Error::NoAdapter(_) | Error::Font(_))
                if std::env::var_os("MACON_REQUIRE_GPU").is_none() =>
            {
                eprintln!("SKIPPED: {result:?}");
                return;
            }
            Err(e) => panic!("{e}"),
        }
        let texture = 32 * 16 * 4;
        let rows: Vec<_> = seen
            .lock()
            .unwrap()
            .iter()
            .map(|s| (s.event, s.gpu_limit, s.gpu_held, s.pool_denied))
            .collect();
        let gpu = Some(64_u64 << 20);
        assert_eq!(
            rows,
            [
                ("resized", gpu, 0, None),
                ("redraw", gpu, 0, None),
                ("timer", gpu, texture, Some(0)),
                ("pressure", Some(0), 0, Some(0)),
                ("redraw", Some(0), 0, Some(0)),
                ("timer", Some(0), 0, Some(1)),
                ("pressure", gpu, 0, Some(1)),
                ("redraw", gpu, 0, Some(1)),
                ("timer", gpu, texture, Some(1)),
            ]
        );
    }

    /// Thử chiếm tên của pool viewport TRƯỚC khung đầu (bộ vẽ tạo lười), rồi vẽ một viewport.
    struct ClaimsEngineName {
        rejected: Arc<Mutex<Option<crate::memory::CacheError>>>,
        pool_after_frame: Arc<Mutex<bool>>,
    }
    impl App for ClaimsEngineName {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            use crate::memory::{CacheDesc, CacheKind};
            match event {
                PlatformEvent::Resized { .. } => {
                    assert!(pool_row(&ctx.memory_stats()).is_none(), "bộ vẽ chưa tạo");
                    let claimed = ctx
                        .register_cache(CacheDesc::new("macon.viewport_pool", CacheKind::GpuLayer));
                    *self.rejected.lock().unwrap() = claimed.err();
                    ctx.request_redraw();
                }
                PlatformEvent::RedrawRequested => {
                    ctx.draw(viewport_list(32.0, 16.0));
                    ctx.set_timer_after(Duration::from_millis(1)).unwrap();
                }
                PlatformEvent::Timer(_) => {
                    *self.pool_after_frame.lock().unwrap() =
                        pool_row(&ctx.memory_stats()).is_some();
                    ctx.exit();
                }
                _ => {}
            }
        }
    }

    /// Codex r0-mem-r2 (nên sửa): app đăng ký `("macon.viewport_pool", 0)` trước khung đầu bị từ
    /// chối ngay (`ReservedName`), nên bộ vẽ tạo lười vẫn đăng ký được pool và `run` không lỗi.
    #[test]
    fn app_cannot_claim_the_viewport_pool_name_before_the_first_frame() {
        let rejected = Arc::new(Mutex::new(None));
        let pool_after_frame = Arc::new(Mutex::new(false));
        let config = HeadlessConfig {
            prefer_software: true,
            ..virtual_config(Duration::from_millis(50))
        };
        let result = HeadlessRunner::new(config).run(
            ClaimsEngineName {
                rejected: rejected.clone(),
                pool_after_frame: pool_after_frame.clone(),
            },
            |_| {},
        );
        match result {
            Ok(()) => {}
            Err(Error::NoAdapter(_) | Error::Font(_))
                if std::env::var_os("MACON_REQUIRE_GPU").is_none() =>
            {
                eprintln!("SKIPPED: {result:?}");
                return;
            }
            Err(e) => panic!("{e}"),
        }
        assert_eq!(
            *rejected.lock().unwrap(),
            Some(crate::memory::CacheError::ReservedName {
                name: "macon.viewport_pool"
            })
        );
        assert!(
            *pool_after_frame.lock().unwrap(),
            "pool đã đăng ký sau khung đầu"
        );
    }

    /// Danh sách vẽ: một viewport `w`x`h` dp tại (4, 4) chứa một hình chữ nhật.
    fn viewport_list(w: f32, h: f32) -> crate::display_list::DisplayList {
        use crate::display_list::{DisplayList, RectPrimitive, ViewportPrimitive};
        use crate::geometry::{Point, Rect};
        let mut content = DisplayList::new();
        content.push_rect(RectPrimitive::new(
            Rect::new(Point::new(2.0, 2.0), Size::new(4.0, 4.0)),
            Color::rgb(1.0, 0.0, 0.0),
        ));
        let mut list = DisplayList::new();
        list.push_viewport(ViewportPrimitive::new(
            Rect::new(Point::new(4.0, 4.0), Size::new(w, h)),
            Color::BLACK,
            content,
        ));
        list
    }

    /// `(held, quota)` của pool viewport trong `stats`; `None` nếu pool chưa đăng ký.
    fn pool_row(stats: &crate::memory::MemoryStats) -> Option<(u64, u64)> {
        stats
            .cache("macon.viewport_pool", 0)
            .map(|c| (c.held, c.quota))
    }

    /// Codex r0-mem-r1 (chặn): hạn mức của pool giảm GIỮA hai khung mà không ai gọi `fit` (cache
    /// cùng loại đăng ký hoặc đổi trọng số thẳng trên sổ). Texture đã đặt trước và được dùng lại ở
    /// khung sau vẫn phải bị cắt theo hạn mức mới ở cuối khung đó.
    #[test]
    fn viewport_pool_trims_reserved_textures_to_a_quota_lowered_between_frames() {
        use crate::memory::{CacheDesc, CacheKind};
        let mut renderer =
            match OffscreenRenderer::new(OffscreenConfig::new().with_prefer_software(true)) {
                Ok(renderer) => renderer,
                Err(e @ Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
                    eprintln!("SKIPPED: {e}");
                    return;
                }
                Err(e) => panic!("{e}"),
            };
        let mut ledger = MemoryLedger::new();
        renderer.attach_memory(&ledger).unwrap();
        let size = conformance::size();
        let frame = |renderer: &mut OffscreenRenderer, w: f32, h: f32| {
            renderer
                .render(&viewport_list(w, h), size, 1.0, Color::BLACK, None)
                .unwrap();
        };
        let texture = 32 * 16 * 4;
        frame(&mut renderer, 32.0, 16.0);
        assert_eq!(pool_row(&ledger.memory_stats()), Some((texture, 64 << 20)));
        // Cache cùng loại, trọng số rất lớn: hạn mức pool về 0. Không ai gọi `fit`.
        let app = ledger
            .register_cache(CacheDesc::new("app.layers", CacheKind::GpuLayer).with_weight(u32::MAX))
            .unwrap();
        assert_eq!(
            pool_row(&ledger.memory_stats()),
            Some((texture, 0)),
            "chưa ai cắt"
        );
        // Khung sau dùng lại đúng texture đã đặt trước: cuối khung bị cắt.
        frame(&mut renderer, 32.0, 16.0);
        assert_eq!(pool_row(&ledger.memory_stats()), Some((0, 0)));
        // Trọng số về 1: hạn mức 32 MiB, giữ lại được.
        ledger.set_cache_weight(&app, 1);
        frame(&mut renderer, 32.0, 16.0);
        assert_eq!(pool_row(&ledger.memory_stats()), Some((texture, 32 << 20)));
        // Sàn của cache app chừa đúng 3000 byte cho cả loại: hạn mức pool 1500 < texture.
        ledger.unregister_cache(app).unwrap();
        let app = ledger
            .register_cache(
                CacheDesc::new("app.layers", CacheKind::GpuLayer).with_min_bytes((64 << 20) - 3000),
            )
            .unwrap();
        frame(&mut renderer, 32.0, 16.0);
        assert_eq!(pool_row(&ledger.memory_stats()), Some((0, 1500)));
        // Texture nhỏ hơn hạn mức thì giữ.
        frame(&mut renderer, 16.0, 8.0);
        assert_eq!(pool_row(&ledger.memory_stats()), Some((16 * 8 * 4, 1500)));
        ledger.unregister_cache(app).unwrap();
    }

    /// Mọi nơi hạn mức pool đổi và ai cắt lại (mô hình dưới đây kiểm từng dòng):
    ///
    /// | Hạn mức đổi ở đâu | Ai cắt pool |
    /// |---|---|
    /// | app `register_cache` cùng loại (giảm) | runner `fit_engine_caches` sau callback; `end_frame` |
    /// | app `set_cache_weight` (giảm hoặc tăng) | như trên |
    /// | app `unregister_cache`, quét mồ côi (tăng) | không cần cắt |
    /// | `set_memory_profile` (lệnh hoãn) | runner sau callback; `end_frame` |
    /// | áp lực (`MemoryPressure`) | runner TRƯỚC khi app nhận sự kiện |
    /// | sổ đổi thẳng giữa hai khung (không qua runner) | `end_frame` |
    ///
    /// Từ RT1-b bước b5 pool giữ texture rảnh theo `IdlePolicy::ADR` (ADR 0015 QĐ-5): mô hình giữ một
    /// texture mỗi cỡ (mỗi khung vẽ tối đa một viewport, cùng cỡ thì dùng lại) với số khung rảnh và
    /// mốc chuyển rảnh, và chép đúng thứ tự của sổ: già hoá, đặt trước texture vừa dùng, rồi cắt.
    struct PoolModel {
        rng: Rng,
        steps: u32,
        rendered: bool,
        /// Cache của app: handle (`None` = đã drop, chờ quét), trọng số, sàn.
        caches: Vec<(Option<crate::memory::CacheHandle>, u32, u64)>,
        /// Bản thể của cache app kế tiếp (tên chung `"app.model"`).
        next_instance: u64,
        /// Texture pool phải giữ theo mô hình (đều đã đặt trước).
        textures: Vec<ModelTexture>,
        /// Mức áp lực runner đã áp (runner chỉ cắt khi mức đổi).
        pressure: crate::memory::MemoryPressure,
    }

    /// Một texture rảnh của pool theo mô hình.
    #[derive(Debug, Clone, Copy)]
    struct ModelTexture {
        bytes: u64,
        /// Số `end_frame` đã qua kể từ lần dùng cuối.
        idle: u32,
        /// Mốc chuyển rảnh (đồng hồ ảo của runner).
        since: Instant,
    }

    /// `N_IDLE`, `T_IDLE` của ADR 0015 QĐ-5 (headless không import `gpu`: chép số).
    const MODEL_N_IDLE: u32 = 2;
    const MODEL_T_IDLE: Duration = Duration::from_secs(1);

    impl PoolModel {
        /// Hạn mức pool (trọng số 1, sàn 0) tính độc lập theo QĐ-12.2.
        fn quota(
            &self,
            profile: crate::memory::MemoryProfile,
            pressure: crate::memory::MemoryPressure,
        ) -> u64 {
            use crate::memory::{CacheKind, limit_for};
            let limit = u128::from(limit_for(CacheKind::GpuLayer, profile, pressure).unwrap());
            let floors: u128 = self.caches.iter().map(|c| u128::from(c.2)).sum();
            let weights: u128 = 1 + self.caches.iter().map(|c| u128::from(c.1)).sum::<u128>();
            if floors > limit {
                0
            } else {
                u64::try_from((limit - floors) / weights).unwrap()
            }
        }

        /// Byte pool giữ theo mô hình.
        fn held(&self) -> u64 {
            self.textures.iter().map(|t| t.bytes).sum()
        }

        /// Cắt texture rảnh tới khi `held ≤ quota`: `idle` lớn trước, rồi `since` cũ trước. Mỗi khung
        /// chuyển rảnh tối đa một texture nên `idle` không trùng.
        fn trim(&mut self, quota: u64) {
            while self.held() > quota {
                let victim = (0..self.textures.len())
                    .max_by_key(|&i| {
                        (
                            self.textures[i].idle,
                            std::cmp::Reverse(self.textures[i].since),
                        )
                    })
                    .unwrap();
                self.textures.remove(victim);
            }
        }

        /// Điểm kiểm ngoài khung (`fit_to_quota`): thả texture có tuổi `≥ T_IDLE`, rồi cắt.
        fn fit(&mut self, now: Instant, quota: u64) {
            self.textures
                .retain(|t| now.saturating_duration_since(t.since) < MODEL_T_IDLE);
            self.trim(quota);
        }

        /// Cuối khung (`end_frame`) dùng texture `used` byte (`None`: khung không viewport).
        fn frame(&mut self, now: Instant, quota: u64, used: Option<u64>) {
            let reused = used.and_then(|bytes| self.textures.iter().position(|t| t.bytes == bytes));
            // Già hoá mọi texture rảnh trừ texture vừa dùng lại.
            let mut kept = Vec::new();
            for (i, mut t) in self.textures.drain(..).enumerate() {
                if Some(i) == reused {
                    t.idle = 0;
                    t.since = now;
                    kept.push(t);
                    continue;
                }
                t.idle += 1;
                if t.idle <= MODEL_N_IDLE && now.saturating_duration_since(t.since) < MODEL_T_IDLE {
                    kept.push(t);
                }
            }
            self.textures = kept;
            // Texture mới: đặt trước nếu còn chỗ (đặt trước rồi mới cắt), không thì thả.
            if let (Some(bytes), None) = (used, reused)
                && self.held() + bytes <= quota
            {
                self.textures.push(ModelTexture {
                    bytes,
                    idle: 0,
                    since: now,
                });
            }
            self.trim(quota);
        }
    }

    impl App for PoolModel {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            use crate::memory::{CacheDesc, CacheKind, MemoryProfile};
            // Đầu sự kiện: runner đã quét mồ côi và (nếu áp lực đổi) đã cắt.
            self.caches.retain(|c| c.0.is_some());
            let (profile, pressure) = (ctx.memory_profile(), ctx.memory_pressure());
            let quota = self.quota(profile, pressure);
            let now = ctx.now;
            if pressure != self.pressure {
                self.pressure = pressure;
                self.fit(now, quota);
            }
            let stats = ctx.memory_stats();
            let step = self.steps;
            match pool_row(&stats) {
                Some((held, actual_quota)) => {
                    assert_eq!(actual_quota, quota, "bước {step}: hạn mức pool");
                    assert_eq!(held, self.held(), "bước {step}: byte pool giữ");
                    assert!(held <= actual_quota, "bước {step}: pool vượt hạn mức");
                }
                None => assert!(!self.rendered && self.textures.is_empty()),
            }
            if self.steps == 0 {
                ctx.exit();
                return;
            }
            self.steps -= 1;
            let mut requested = None;
            // Một thao tác ngẫu nhiên lên sổ (sau khung đầu: bộ vẽ đã có, pool đã đăng ký).
            if self.rendered {
                match self.rng.below(8) {
                    0 | 1 if self.caches.len() < 3 => {
                        let weight = self.rng.pick(&[1, 2, 1000, u64::from(u32::MAX)]) as u32;
                        let floor = self.rng.pick(&[
                            0,
                            0,
                            (16 << 20) - 3000,
                            (64 << 20) - 3000,
                            (64 << 20) - 1000,
                            (128 << 20) - 5000,
                        ]);
                        self.next_instance += 1;
                        let handle = ctx
                            .register_cache(
                                CacheDesc::new("app.model", CacheKind::GpuLayer)
                                    .with_instance(self.next_instance)
                                    .with_weight(weight)
                                    .with_min_bytes(floor),
                            )
                            .unwrap();
                        self.caches.push((Some(handle), weight, floor));
                    }
                    2 if !self.caches.is_empty() => {
                        let i = self.rng.below(self.caches.len() as u64) as usize;
                        let (handle, ..) = self.caches.remove(i);
                        ctx.unregister_cache(handle.unwrap()).unwrap();
                    }
                    3 if !self.caches.is_empty() => {
                        // Drop không hủy: vẫn tính tới lần quét ở đầu sự kiện kế tiếp.
                        let i = self.rng.below(self.caches.len() as u64) as usize;
                        self.caches[i].0 = None;
                    }
                    4 | 5 if !self.caches.is_empty() => {
                        let i = self.rng.below(self.caches.len() as u64) as usize;
                        let weight = self.rng.pick(&[1, 3, 1000, u64::from(u32::MAX)]) as u32;
                        ctx.set_cache_weight(self.caches[i].0.as_ref().unwrap(), weight);
                        self.caches[i].1 = weight;
                    }
                    6 => {
                        let next = [
                            MemoryProfile::LowMemory,
                            MemoryProfile::Balanced,
                            MemoryProfile::Performance,
                        ][self.rng.below(3) as usize];
                        ctx.set_memory_profile(next);
                        requested = Some(next);
                    }
                    _ => {}
                }
            }
            // Sau callback: hồ sơ hoãn được áp, runner cắt theo hạn mức mới, rồi (nếu vẽ) khung.
            let quota = self.quota(requested.unwrap_or(profile), pressure);
            self.fit(now, quota);
            if event == PlatformEvent::RedrawRequested {
                let sizes = [(16.0, 8.0), (16.0, 16.0), (32.0, 16.0), (32.0, 32.0)];
                let drawn = match self.rng.below(5) {
                    0 => None,
                    i => Some(sizes[i as usize - 1]),
                };
                match drawn {
                    Some((w, h)) => {
                        ctx.draw(viewport_list(w, h));
                        self.frame(now, quota, Some((w * h * 4.0) as u64));
                    }
                    None => {
                        ctx.draw(crate::display_list::DisplayList::new());
                        self.frame(now, quota, None);
                    }
                }
                self.rendered = true;
            }
            if self.rng.below(2) == 0 {
                ctx.request_redraw();
            } else {
                ctx.set_timer_after(Duration::from_millis(1)).unwrap();
            }
        }
    }

    /// Mô hình tham chiếu ngẫu nhiên (hạt cố định) cho pool viewport qua runner headless: đăng ký,
    /// hủy, bỏ rơi, đổi trọng số cache cùng loại, đổi hồ sơ, áp lực theo kịch bản và khung có/không
    /// viewport. Đầu mỗi sự kiện: hạn mức và byte pool giữ khớp mô hình, và byte giữ ≤ hạn mức.
    #[test]
    fn viewport_pool_follows_every_quota_change_reference_model() {
        use crate::memory::MemoryPressure;
        for seed in [1_u64, 7, 42] {
            let mut rng = Rng(seed);
            let mut script = InputScript::new();
            let mut at = 0;
            for _ in 0..6 {
                at += 5 + rng.below(40);
                let level = [
                    MemoryPressure::Normal,
                    MemoryPressure::Hidden,
                    MemoryPressure::Low,
                ][rng.below(3) as usize];
                script = script
                    .with(
                        Duration::from_millis(at),
                        PlatformEvent::MemoryPressure(level),
                    )
                    .unwrap();
            }
            let config = HeadlessConfig {
                prefer_software: true,
                ..virtual_config(Duration::from_secs(10))
            };
            let model = PoolModel {
                rng,
                steps: 150,
                rendered: false,
                caches: Vec::new(),
                next_instance: 0,
                textures: Vec::new(),
                pressure: MemoryPressure::Normal,
            };
            let result = HeadlessRunner::new(config)
                .with_script(script)
                .run(model, |_| {});
            match result {
                Ok(()) => {}
                Err(Error::NoAdapter(_) | Error::Font(_))
                    if std::env::var_os("MACON_REQUIRE_GPU").is_none() =>
                {
                    eprintln!("SKIPPED: {result:?}");
                    return;
                }
                Err(e) => panic!("seed {seed}: {e}"),
            }
        }
    }

    /// Kịch bản Shift+1 (thả Shift TRƯỚC, rồi phím 1 lặp, rồi nhả) đến app nguyên vẹn từng
    /// trường: mọi sự kiện có phím vật lý CỤ THỂ (không phải `Unidentified(0)`), nhấn và nhả `Digit1` cùng phím
    /// vật lý dù phím logic khác nhau. Không cần font (`TextSystem::deterministic`).
    #[test]
    fn shift_digit_script_reaches_the_app_with_exact_physical_keys() {
        let shift = Modifiers {
            shift: true,
            ..Modifiers::default()
        };
        let none = Modifiers::default();
        let ev = |key: Key, physical, state, repeat, modifiers| {
            PlatformEvent::key_with_physical(key, physical, state, repeat, modifiers)
        };
        let expected = vec![
            ev(
                Key::Unidentified,
                PhysicalKey::ShiftLeft,
                ButtonState::Pressed,
                false,
                none,
            ),
            ev(
                Key::Character("!".into()),
                PhysicalKey::Digit1,
                ButtonState::Pressed,
                false,
                shift,
            ),
            ev(
                Key::Unidentified,
                PhysicalKey::ShiftLeft,
                ButtonState::Released,
                false,
                shift,
            ),
            ev(
                Key::Character("1".into()),
                PhysicalKey::Digit1,
                ButtonState::Pressed,
                true,
                none,
            ),
            ev(
                Key::Character("1".into()),
                PhysicalKey::Digit1,
                ButtonState::Released,
                false,
                none,
            ),
        ];
        let mut script = InputScript::new();
        for (i, event) in expected.iter().enumerate() {
            script.push(ms(1 + i as u64), event.clone()).unwrap();
        }
        let log = Arc::new(Mutex::new(Vec::new()));
        drive_virtual(virtual_config(ms(20)), script, KeyLog(log.clone())).unwrap();
        let log = log.lock().unwrap();
        assert_eq!(*log, expected);
        assert!(log.iter().all(|event| !matches!(
            event,
            PlatformEvent::Key {
                physical: PhysicalKey::Unidentified(_),
                ..
            }
        )));
    }

    /// Hẹn lại `0 ms` và xin khung ở mỗi lần hẹn nổ; thoát ở khung thứ `stop`.
    struct ZeroTimerWithFrames {
        log: Arc<Mutex<Vec<String>>>,
        frames: u32,
        stop: u32,
    }
    impl App for ZeroTimerWithFrames {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            let text = match event {
                PlatformEvent::Resized { .. } => {
                    ctx.set_timer_after(Duration::ZERO).unwrap();
                    "Resized"
                }
                PlatformEvent::Timer(_) => {
                    ctx.set_timer_after(Duration::ZERO).unwrap();
                    ctx.request_redraw();
                    "Timer"
                }
                PlatformEvent::RedrawRequested => {
                    self.frames += 1;
                    if self.frames == self.stop {
                        ctx.exit();
                    }
                    "Redraw"
                }
                _ => "other",
            };
            self.log.lock().unwrap().push(text.to_string());
        }
    }

    /// Codex r4 (chặn): hẹn tự đặt lại `0 ms` kèm `request_redraw` không được bỏ đói khung. Trước
    /// đây mọi hẹn đến hạn được phát trước khi xét khung, nên app chạy tới `Error::Budget` mà không
    /// nhận khung nào.
    #[test]
    fn a_zero_delay_timer_loop_that_requests_frames_still_gets_frames() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let app = ZeroTimerWithFrames {
            log: log.clone(),
            frames: 0,
            stop: 3,
        };
        let config = virtual_config(Duration::from_secs(1)).with_max_events(1_000);
        drive_virtual(config, InputScript::new(), app).unwrap();
        // Hẹn tạo trong callback có trước khung callback đó xin; hẹn tạo sau khi khung đã chờ thì
        // đi sau khung: một khung sau mỗi hai hẹn.
        let cycle = ["Timer", "Timer", "Redraw"];
        let expected: Vec<&str> = std::iter::once("Resized")
            .chain(cycle.iter().copied().cycle().take(9))
            .collect();
        assert_eq!(*log.lock().unwrap(), expected);
    }

    /// Ở `Resized` đặt hai hẹn cùng mốc 10 ms (`a`, `b`); khi `a` nổ, đặt `c` tại mốc 5 ms (đã qua).
    struct SameMarkBatch {
        origin: Option<Instant>,
        names: std::collections::HashMap<crate::runtime::scheduler::TimerId, &'static str>,
        log: Arc<Mutex<Vec<String>>>,
    }
    impl App for SameMarkBatch {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            let origin = *self.origin.get_or_insert(ctx.now);
            match event {
                PlatformEvent::Resized { .. } => {
                    for name in ["a", "b"] {
                        let id = ctx.set_timer_after(ms(10)).unwrap();
                        self.names.insert(id, name);
                    }
                }
                PlatformEvent::Timer(id) => {
                    let name = self.names[&id];
                    if name == "a" {
                        let id = ctx.set_timer_at(origin + ms(5)).unwrap();
                        self.names.insert(id, "c");
                    }
                    self.log.lock().unwrap().push(name.to_string());
                }
                _ => {}
            }
        }
    }

    /// Codex r4 (nên sửa): hẹn được lấy từng cái một, không cả lô cùng deadline; hẹn `c` mốc 5 ms
    /// tạo trong callback của `a` đi trước `b` mốc 10 ms.
    #[test]
    fn a_timer_created_with_an_earlier_mark_overtakes_the_rest_of_a_same_deadline_batch() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let app = SameMarkBatch {
            origin: None,
            names: std::collections::HashMap::new(),
            log: log.clone(),
        };
        drive_virtual(virtual_config(ms(100)), InputScript::new(), app).unwrap();
        assert_eq!(*log.lock().unwrap(), ["a", "c", "b"]);
    }

    /// Bật vẽ liên tục ở `Resized`, rồi ghi `(nhãn, thời điểm tính từ lúc bắt đầu)` của khung và hẹn.
    /// `redraw_after`: `request_redraw_after` ở `Resized`; `notify_after`: một hẹn `Timer` ở
    /// `Resized`, và `redraw_on_timer` cho hẹn đó gọi `request_redraw` khi nổ.
    struct ContinuousProbe {
        origin: Option<Instant>,
        redraw_after: Option<Duration>,
        notify_after: Option<Duration>,
        redraw_on_timer: bool,
        log: Arc<Mutex<Vec<(&'static str, Duration)>>>,
    }

    impl ContinuousProbe {
        fn new(log: &Arc<Mutex<Vec<(&'static str, Duration)>>>) -> Self {
            Self {
                origin: None,
                redraw_after: None,
                notify_after: None,
                redraw_on_timer: false,
                log: log.clone(),
            }
        }
    }

    impl App for ContinuousProbe {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            let origin = *self.origin.get_or_insert(ctx.now);
            let at = ctx.now.duration_since(origin);
            match event {
                PlatformEvent::Resized { .. } => {
                    ctx.set_redraw_mode(RedrawMode::Continuous);
                    if let Some(after) = self.redraw_after {
                        ctx.request_redraw_after(after).unwrap();
                    }
                    if let Some(after) = self.notify_after {
                        ctx.set_timer_after(after).unwrap();
                    }
                }
                PlatformEvent::Timer(_) => {
                    if self.redraw_on_timer {
                        ctx.request_redraw();
                    }
                    self.log.lock().unwrap().push(("timer", at));
                }
                PlatformEvent::RedrawRequested => self.log.lock().unwrap().push(("frame", at)),
                _ => {}
            }
        }
    }

    fn frames_of(log: &Arc<Mutex<Vec<(&'static str, Duration)>>>) -> Vec<Duration> {
        let log = log.lock().unwrap();
        log.iter()
            .filter(|(what, _)| *what == "frame")
            .map(|(_, at)| *at)
            .collect()
    }

    /// Codex r5 (nên sửa): ở `Continuous`, sau khung 0 ms khung kế tiếp chờ tới 16,667 ms; hẹn redraw
    /// đến hạn ở 5 ms từng bị gộp vào khung đó nên `duration = 10 ms` không có khung nào cho hẹn.
    /// Yêu cầu khung rõ ràng đến hạn sớm hơn khung đang chờ thì khung được đặt lại sớm hơn.
    #[test]
    fn a_redraw_timer_due_before_the_paced_frame_moves_the_frame_earlier() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let mut app = ContinuousProbe::new(&log);
        app.redraw_after = Some(ms(5));
        drive_virtual(virtual_config(ms(10)), InputScript::new(), app).unwrap();
        assert_eq!(frames_of(&log), [Duration::ZERO, ms(5)]);
    }

    /// Cùng quy tắc cho `request_redraw` gọi trong một callback không phải khung.
    #[test]
    fn request_redraw_in_a_callback_before_the_paced_frame_moves_the_frame_earlier() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let mut app = ContinuousProbe::new(&log);
        app.notify_after = Some(ms(5));
        app.redraw_on_timer = true;
        drive_virtual(virtual_config(ms(10)), InputScript::new(), app).unwrap();
        assert_eq!(frames_of(&log), [Duration::ZERO, ms(5)]);
    }

    /// Khung tự xin vì đang vẽ liên tục không kéo khung đang chờ sớm lên: nhịp 16,667 ms được giữ
    /// dù có hẹn `Timer` thường nổ giữa hai khung.
    #[test]
    fn continuous_pacing_is_kept_when_an_ordinary_event_arrives_between_frames() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let mut app = ContinuousProbe::new(&log);
        app.notify_after = Some(ms(5));
        drive_virtual(virtual_config(ms(30)), InputScript::new(), app).unwrap();
        assert_eq!(
            frames_of(&log),
            [Duration::ZERO, Duration::from_micros(16_667)]
        );
    }

    /// Yêu cầu có mốc đúng bằng khung đang chờ thì gộp: không thêm khung.
    #[test]
    fn a_redraw_timer_due_at_the_paced_frame_mark_is_merged() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let mut app = ContinuousProbe::new(&log);
        app.redraw_after = Some(Duration::from_micros(16_667));
        drive_virtual(virtual_config(ms(30)), InputScript::new(), app).unwrap();
        assert_eq!(
            frames_of(&log),
            [Duration::ZERO, Duration::from_micros(16_667)]
        );
    }

    /// Khung đang chờ ở 33,334 ms (sau khung 16,667 ms) bị hẹn redraw 20 ms kéo về 20 ms.
    #[test]
    fn a_redraw_timer_after_a_frame_moves_the_next_paced_frame_earlier() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let mut app = ContinuousProbe::new(&log);
        app.redraw_after = Some(ms(20));
        drive_virtual(virtual_config(ms(30)), InputScript::new(), app).unwrap();
        assert_eq!(
            frames_of(&log),
            [Duration::ZERO, Duration::from_micros(16_667), ms(20)]
        );
    }

    /// PRNG SplitMix64: xác định theo hạt giống, không thêm crate.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }

        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }

        fn pick(&mut self, items: &[u64]) -> u64 {
            items[(self.next() % items.len() as u64) as usize]
        }
    }

    /// Hành vi của một hẹn `Timer` khi nổ.
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Behavior {
        /// Hành động ngẫu nhiên; `depth` chặn độ sâu cây hẹn nên kịch bản hữu hạn.
        Random { depth: u32 },
        /// Tự hẹn lại sau `delay` ms (còn `left` lần), có hoặc không xin khung.
        Reset { delay: u64, left: u64, redraw: bool },
    }

    /// Ai nhận sự kiện; cùng một hàm [`plan`] quyết định hành động cho app thật và cho mô hình.
    #[derive(Debug, Clone, Copy)]
    enum Who {
        Resized,
        Script(u64),
        Timer(u64, Behavior),
        Frame(u64),
        Woken(u64),
    }

    /// Một hành động của app trong callback. Mốc và độ trễ tính bằng ms.
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Act {
        /// `set_timer_after`.
        TimerAfter(u64, Behavior),
        /// `set_timer_at` tại mốc tuyệt đối (tính từ đầu chạy; có thể đã qua).
        TimerAt(u64, Behavior),
        /// `request_redraw_after`.
        RedrawAfter(u64),
        /// `request_redraw`.
        Redraw,
        /// `Proxy::wake` gọi ngay trong callback.
        Wake,
        /// `Proxy::request_redraw` gọi ngay trong callback.
        ProxyRedraw,
        /// Đồng hồ nhảy (callback chạy lâu).
        Jump(u64),
        /// `set_redraw_mode(Continuous)`.
        Continuous,
    }

    const MAX_DEPTH: u32 = 3;

    /// Mô hình tính bằng micro-giây để biểu diễn đúng nhịp `CONTINUOUS_INTERVAL` (16 667 µs).
    const US: u64 = 1_000;
    const INTERVAL_US: u64 = 16_667;

    fn random_acts(rng: &mut Rng, depth: u32, out: &mut Vec<Act>) {
        let child = Behavior::Random { depth: depth + 1 };
        let spawn = depth < MAX_DEPTH;
        for _ in 0..rng.below(4) {
            let act = match rng.below(100) {
                0..25 if spawn => Act::TimerAfter(rng.pick(&[0, 0, 1, 2, 5, 10, 25]), child),
                25..35 if spawn => Act::TimerAt(rng.below(80), child),
                35..45 => Act::RedrawAfter(rng.pick(&[0, 1, 5, 20])),
                45..65 => Act::Redraw,
                65..70 => Act::Wake,
                70..75 => Act::ProxyRedraw,
                75..85 => Act::Jump(rng.pick(&[1, 3, 17, 40, 150])),
                85..92 if spawn => {
                    let delay = rng.pick(&[0, 0, 4]);
                    let left = rng.below(15);
                    let redraw = rng.below(2) == 0;
                    Act::TimerAfter(
                        delay,
                        Behavior::Reset {
                            delay,
                            left,
                            redraw,
                        },
                    )
                }
                _ => continue,
            };
            out.push(act);
        }
    }

    /// Hành động khi `who` nhận sự kiện: chỉ phụ thuộc hạt giống và danh tính, không phụ thuộc thứ
    /// tự phát, nên app thật và mô hình làm y như nhau.
    fn plan(seed: u64, who: Who) -> Vec<Act> {
        let code = match who {
            Who::Resized => 1 << 60,
            Who::Script(i) => (2 << 60) | i,
            Who::Timer(n, _) => (3 << 60) | n,
            Who::Frame(k) => (4 << 60) | k,
            Who::Woken(k) => (5 << 60) | k,
        };
        let mut rng = Rng(seed ^ Rng(code).next());
        let mut acts = Vec::new();
        match who {
            Who::Resized | Who::Script(_) => random_acts(&mut rng, 0, &mut acts),
            Who::Timer(_, Behavior::Random { depth }) => random_acts(&mut rng, depth, &mut acts),
            Who::Timer(
                _,
                Behavior::Reset {
                    delay,
                    left,
                    redraw,
                },
            ) => {
                if left > 0 {
                    let again = Behavior::Reset {
                        delay,
                        left: left - 1,
                        redraw,
                    };
                    acts.push(Act::TimerAfter(delay, again));
                }
                if redraw {
                    acts.push(Act::Redraw);
                }
            }
            // Khung và `Woken` chỉ hành động vài lần đầu: chặn chuỗi khung/đánh thức vô hạn.
            Who::Frame(k) if k < 6 => random_acts(&mut rng, MAX_DEPTH - 1, &mut acts),
            Who::Woken(k) if k < 3 => random_acts(&mut rng, MAX_DEPTH - 1, &mut acts),
            Who::Frame(_) | Who::Woken(_) => {}
        }
        acts
    }

    #[derive(Debug)]
    struct Scenario {
        seed: u64,
        /// Mốc (ms) của sự kiện kịch bản `s0`, `s1`, ... theo thứ tự thêm (không cần tăng dần).
        script: Vec<u64>,
        duration: u64,
        /// `Resized` khởi động một hẹn tự đặt lại `0 ms` vô hạn, kèm `request_redraw`.
        starver: bool,
        /// Thoát ở khung thứ mấy (đếm từ 1).
        exit_after_frames: Option<u64>,
        /// `Resized` bật `RedrawMode::Continuous`: khung chờ có mốc tương lai (nhịp 16,667 ms).
        continuous: bool,
    }

    fn scenario(index: u64) -> Scenario {
        let mut rng = Rng(0x00C0_FFEE ^ index.wrapping_mul(0x2545_F491_4F6C_DD1D));
        let seed = rng.next();
        let script = (0..rng.below(13)).map(|_| rng.below(70)).collect();
        let duration = rng.pick(&[30, 60, 100]);
        let starver = rng.below(6) == 0;
        let exit_after_frames = (starver || rng.below(4) == 0).then(|| 1 + rng.below(3));
        let continuous = rng.below(3) == 0;
        Scenario {
            seed,
            script,
            duration,
            starver,
            exit_after_frames,
            continuous,
        }
    }

    fn acts_for(sc: &Scenario, who: Who) -> Vec<Act> {
        let mut acts = plan(sc.seed, who);
        if sc.starver && matches!(who, Who::Resized) {
            let forever = Behavior::Reset {
                delay: 0,
                left: u64::MAX,
                redraw: true,
            };
            acts.push(Act::TimerAfter(0, forever));
        }
        if sc.continuous && matches!(who, Who::Resized) {
            acts.push(Act::Continuous);
        }
        acts
    }

    /// Kết thúc một lần chạy.
    #[derive(Debug, PartialEq)]
    enum Finish {
        Ok,
        Budget,
    }

    /// Việc trong mô hình.
    #[derive(Debug, Clone, Copy)]
    enum Job {
        Script(u64),
        Timer(u64, Behavior),
        RedrawTimer,
    }

    /// Mô hình tham chiếu: một danh sách phẳng, mỗi bước lấy việc đến hạn có `(mốc, dấu tạo)` nhỏ
    /// nhất. Dấu tạo là MỘT bộ đếm chung tăng theo thứ tự tạo: sự kiện kịch bản (đã sắp ổn định
    /// theo mốc) lấy các số đầu, rồi hẹn giờ, khung và `Woken` lấy số khi được tạo. Khung xin trong
    /// callback được tạo khi callback xong, với mốc là đồng hồ lúc callback bắt đầu; khung từ hẹn
    /// redraw có mốc là deadline; khung và `Woken` từ `Proxy` có mốc là lúc nhận ở đầu bước. Yêu
    /// cầu khung rõ ràng sớm hơn khung chờ thì đặt lại khung về mốc đó; ở `Continuous`, khung tự xin
    /// sau một khung có mốc không sớm hơn đồng hồ lúc xong khung cộng một nhịp, và chỉ lấp chỗ trống.
    /// Mốc tính bằng micro-giây.
    struct Model<'s> {
        sc: &'s Scenario,
        end: u64,
        max_events: u64,
        clock: u64,
        /// (mốc, dấu tạo, việc)
        jobs: Vec<(u64, u64, Job)>,
        frame: Option<(u64, u64)>,
        woken: Option<(u64, u64)>,
        proxy_wake: bool,
        proxy_redraw: bool,
        continuous: bool,
        stamps: u64,
        timers_made: u64,
        frames: u64,
        wokens: u64,
        events: u64,
        log: Vec<String>,
        stats: Stats,
        last_mark: u64,
    }

    /// Số liệu phủ của bộ sinh: chứng minh các trường hợp khó thật sự xảy ra.
    #[derive(Debug, Default, Clone, Copy)]
    struct Stats {
        /// Đồng hồ nhảy qua `duration` trong một callback.
        jumps_past_end: u64,
        /// Việc phát có mốc sớm hơn việc phát ngay trước (tạo muộn với mốc đã qua).
        earlier_marks: u64,
        /// Việc phát cùng mốc với việc ngay trước.
        ties: u64,
        /// Yêu cầu khung rõ ràng đặt lại khung chờ về mốc sớm hơn.
        pulled_frames: u64,
    }

    impl Model<'_> {
        fn stamp(&mut self) -> u64 {
            self.stamps += 1;
            self.stamps
        }

        /// Một callback. `Err` nếu vượt `max_events`; `Ok(true)` nếu app thoát.
        fn react(&mut self, who: Who, label: String) -> Result<bool, Finish> {
            self.events += 1;
            if self.events > self.max_events {
                return Err(Finish::Budget);
            }
            self.log.push(label);
            let now = self.clock;
            let mut redraw = false;
            for act in acts_for(self.sc, who) {
                match act {
                    Act::TimerAfter(delay, behavior) => {
                        self.add_timer(now + delay * US, behavior);
                    }
                    Act::TimerAt(at, behavior) => self.add_timer(at * US, behavior),
                    Act::RedrawAfter(delay) => {
                        let stamp = self.stamp();
                        self.jobs.push((now + delay * US, stamp, Job::RedrawTimer));
                        self.timers_made += 1;
                    }
                    Act::Redraw => redraw = true,
                    Act::Wake => self.proxy_wake = true,
                    Act::ProxyRedraw => self.proxy_redraw = true,
                    Act::Jump(by) => {
                        if self.clock <= self.end && self.clock + by * US > self.end {
                            self.stats.jumps_past_end += 1;
                        }
                        self.clock += by * US;
                    }
                    Act::Continuous => self.continuous = true,
                }
            }
            if let Who::Frame(k) = who
                && self.sc.exit_after_frames == Some(k + 1)
            {
                return Ok(true);
            }
            if redraw || self.continuous {
                let mut mark = now;
                if matches!(who, Who::Frame(_)) && self.continuous {
                    mark = mark.max(self.clock + INTERVAL_US);
                }
                if redraw {
                    self.request_frame(mark);
                } else if self.frame.is_none() {
                    self.frame = Some((mark, self.stamp()));
                }
            }
            Ok(false)
        }

        /// Yêu cầu khung rõ ràng: khung chờ ở `min(mốc khung chờ, mark)`.
        fn request_frame(&mut self, mark: u64) {
            match self.frame {
                Some((at, _)) if at <= mark => {}
                existing => {
                    if existing.is_some() {
                        self.stats.pulled_frames += 1;
                    }
                    self.frame = Some((mark, self.stamp()));
                }
            }
        }

        fn add_timer(&mut self, mark: u64, behavior: Behavior) {
            let stamp = self.stamp();
            self.jobs
                .push((mark, stamp, Job::Timer(self.timers_made, behavior)));
            self.timers_made += 1;
        }

        fn run(mut self) -> (Vec<String>, Finish, Stats) {
            let finish = self.run_inner().err().unwrap_or(Finish::Ok);
            (self.log, finish, self.stats)
        }

        fn run_inner(&mut self) -> Result<(), Finish> {
            let mut order: Vec<(u64, u64)> = self.sc.script.iter().copied().zip(0..).collect();
            order.sort_by_key(|(at, _)| *at); // ổn định: trùng mốc giữ thứ tự thêm
            for (at, i) in order {
                let stamp = self.stamp();
                self.jobs.push((at * US, stamp, Job::Script(i)));
            }
            if self.react(Who::Resized, "R".into())? {
                return Ok(());
            }
            loop {
                if std::mem::take(&mut self.proxy_wake) && self.woken.is_none() {
                    self.woken = Some((self.clock, self.stamp()));
                }
                if std::mem::take(&mut self.proxy_redraw) {
                    self.request_frame(self.clock);
                }
                // `None`: khung; `Some(usize::MAX)`: `Woken`; còn lại: chỉ số trong `jobs`.
                let mut best: Option<(u64, u64, Option<usize>)> = None;
                let mut consider = |mark: u64, stamp: u64, which: Option<usize>| {
                    if best.is_none_or(|(m, s, _)| (mark, stamp) < (m, s)) {
                        best = Some((mark, stamp, which));
                    }
                };
                for (i, (mark, stamp, _)) in self.jobs.iter().enumerate() {
                    consider(*mark, *stamp, Some(i));
                }
                if let Some((mark, stamp)) = self.woken {
                    consider(mark, stamp, Some(usize::MAX));
                }
                if let Some((mark, stamp)) = self.frame {
                    consider(mark, stamp, None);
                }
                match best {
                    Some((mark, _, which)) if mark <= self.clock && mark <= self.end => {
                        match mark.cmp(&self.last_mark) {
                            std::cmp::Ordering::Less => self.stats.earlier_marks += 1,
                            std::cmp::Ordering::Equal => self.stats.ties += 1,
                            std::cmp::Ordering::Greater => {}
                        }
                        self.last_mark = mark;
                        let exit = match which {
                            None => {
                                self.frame = None;
                                let k = self.frames;
                                self.frames += 1;
                                self.react(Who::Frame(k), "F".into())?
                            }
                            Some(usize::MAX) => {
                                self.woken = None;
                                let k = self.wokens;
                                self.wokens += 1;
                                self.react(Who::Woken(k), "W".into())?
                            }
                            Some(i) => match self.jobs.remove(i).2 {
                                Job::Script(i) => self.react(Who::Script(i), format!("s{i}"))?,
                                Job::Timer(n, behavior) => {
                                    self.react(Who::Timer(n, behavior), format!("t{n}"))?
                                }
                                Job::RedrawTimer => {
                                    self.request_frame(mark);
                                    false
                                }
                            },
                        };
                        if exit {
                            return Ok(());
                        }
                    }
                    _ if self.clock >= self.end => return Ok(()),
                    _ => {
                        let next = best.map_or(self.end, |(mark, _, _)| mark);
                        self.clock = next.min(self.end);
                    }
                }
            }
        }
    }

    fn model(sc: &Scenario, max_events: u64) -> (Vec<String>, Finish, Stats) {
        Model {
            sc,
            end: sc.duration * US,
            max_events,
            clock: 0,
            jobs: Vec::new(),
            frame: None,
            woken: None,
            proxy_wake: false,
            proxy_redraw: false,
            continuous: false,
            stamps: 0,
            timers_made: 0,
            frames: 0,
            wokens: 0,
            events: 0,
            log: Vec::new(),
            stats: Stats::default(),
            last_mark: 0,
        }
        .run()
    }

    /// App thật làm theo [`acts_for`] và ghi nhãn giống mô hình (`R`, `s<i>`, `t<n>`, `F`, `W`).
    struct Planned<'s> {
        sc: &'s Scenario,
        base: Instant,
        elapsed: std::rc::Rc<std::cell::Cell<Duration>>,
        names: std::collections::HashMap<crate::runtime::scheduler::TimerId, (u64, Behavior)>,
        made: u64,
        frames: u64,
        wokens: u64,
        log: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
    }

    impl App for Planned<'_> {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            let (who, label) = match &event {
                PlatformEvent::Resized { .. } => (Who::Resized, "R".to_string()),
                PlatformEvent::TextInput(name) => {
                    (Who::Script(name[1..].parse().unwrap()), name.clone())
                }
                PlatformEvent::Timer(id) => {
                    let (n, behavior) = self.names[id];
                    (Who::Timer(n, behavior), format!("t{n}"))
                }
                PlatformEvent::RedrawRequested => {
                    self.frames += 1;
                    (Who::Frame(self.frames - 1), "F".to_string())
                }
                PlatformEvent::Woken => {
                    self.wokens += 1;
                    (Who::Woken(self.wokens - 1), "W".to_string())
                }
                other => panic!("sự kiện ngoài kịch bản: {other:?}"),
            };
            self.log.borrow_mut().push(label);
            for act in acts_for(self.sc, who) {
                match act {
                    Act::TimerAfter(delay, behavior) => {
                        let id = ctx.set_timer_after(ms(delay)).unwrap();
                        self.names.insert(id, (self.made, behavior));
                        self.made += 1;
                    }
                    Act::TimerAt(at, behavior) => {
                        let id = ctx.set_timer_at(self.base + ms(at)).unwrap();
                        self.names.insert(id, (self.made, behavior));
                        self.made += 1;
                    }
                    Act::RedrawAfter(delay) => {
                        ctx.request_redraw_after(ms(delay)).unwrap();
                        self.made += 1;
                    }
                    Act::Redraw => ctx.request_redraw(),
                    Act::Wake => ctx.proxy().wake().unwrap(),
                    Act::ProxyRedraw => ctx.proxy().request_redraw().unwrap(),
                    Act::Jump(by) => self.elapsed.set(self.elapsed.get() + ms(by)),
                    Act::Continuous => ctx.set_redraw_mode(RedrawMode::Continuous),
                }
            }
            if let Who::Frame(k) = who
                && self.sc.exit_after_frames == Some(k + 1)
            {
                ctx.exit();
            }
        }
    }

    fn run_planned(sc: &Scenario, max_events: u64) -> (Vec<String>, Finish) {
        let elapsed = std::rc::Rc::new(std::cell::Cell::new(Duration::ZERO));
        let log = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let base = Instant::now();
        let app = Planned {
            sc,
            base,
            elapsed: elapsed.clone(),
            names: std::collections::HashMap::new(),
            made: 0,
            frames: 0,
            wokens: 0,
            log: log.clone(),
        };
        let mut input = InputScript::new();
        for (i, at) in sc.script.iter().enumerate() {
            input
                .push(ms(*at), PlatformEvent::TextInput(format!("s{i}")))
                .unwrap();
        }
        let config = virtual_config(ms(sc.duration)).with_max_events(max_events);
        let r = drive_with(
            config,
            input,
            app,
            |_| panic!("app này không được vẽ"),
            &SharedClockPacer { base, elapsed },
            || Ok(TextSystem::deterministic()),
        );
        let finish = match r {
            Ok(()) => Finish::Ok,
            Err(Error::Budget(_)) => Finish::Budget,
            Err(e) => panic!("{e}"),
        };
        (log.take(), finish)
    }

    /// Thứ tự phát thật khớp mô hình tham chiếu trên 600 kịch bản ngẫu nhiên (hạt giống cố định):
    /// hẹn giờ, hẹn tự đặt lại `0 ms` và `> 0`, hẹn vào quá khứ, sự kiện kịch bản trùng mốc, khung
    /// (`request_redraw`, hẹn redraw, `Proxy`), `Woken`, đồng hồ nhảy xa (kể cả quá `duration`), và
    /// vẽ liên tục (khung chờ có mốc tương lai, bị yêu cầu rõ ràng sớm hơn đặt lại).
    /// Mọi kịch bản hữu hạn hoặc thoát ở một khung, nên `Error::Budget` là sai: khung không được
    /// bỏ đói, kể cả bởi hẹn `0 ms` vô hạn.
    #[test]
    fn delivery_order_matches_the_reference_model_on_random_scenarios() {
        const SCENARIOS: u64 = 600;
        const MAX_EVENTS: u64 = 20_000;
        let mut total = Stats::default();
        let (mut starvers, mut frames, mut events, mut continuous) = (0, 0, 0, 0);
        for index in 0..SCENARIOS {
            let sc = scenario(index);
            let (log, finish, stats) = model(&sc, MAX_EVENTS);
            let actual = run_planned(&sc, MAX_EVENTS);
            assert_eq!(actual, (log, finish), "kịch bản {index}: {sc:?}");
            assert_eq!(
                actual.1,
                Finish::Ok,
                "kịch bản {index} chạy tới Error::Budget: {sc:?}"
            );
            starvers += u64::from(sc.starver);
            frames += actual.0.iter().filter(|e| *e == "F").count();
            events += actual.0.len();
            total.jumps_past_end += stats.jumps_past_end;
            total.earlier_marks += stats.earlier_marks;
            total.ties += stats.ties;
            total.pulled_frames += stats.pulled_frames;
            continuous += u64::from(sc.continuous);
        }
        // Bộ sinh thật sự phủ các trường hợp khó (không chỉ chạy rỗng).
        assert!(starvers >= 50, "{starvers}");
        assert!(frames >= 600, "{frames}");
        assert!(events >= 6_000, "{events}");
        assert!(total.jumps_past_end >= 30, "{total:?}");
        assert!(total.earlier_marks >= 30, "{total:?}");
        assert!(total.ties >= 300, "{total:?}");
        assert!(continuous >= 100, "{continuous}");
        assert!(total.pulled_frames >= 300, "{total:?}");
    }

    /// Một dòng nhật ký: (là `RedrawRequested`, id app nhận, `frame_stats()` app thấy).
    type AttemptEntry = (bool, Option<u64>, crate::profile::FrameStats);

    /// Xin khung liên tục, không bao giờ vẽ; ghi id lần thử và `frame_stats()` thấy ở mỗi sự kiện.
    struct AttemptLog {
        log: Arc<Mutex<Vec<AttemptEntry>>>,
        frames: u32,
    }

    impl App for AttemptLog {
        fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
            let redraw = event == PlatformEvent::RedrawRequested;
            self.log
                .lock()
                .unwrap()
                .push((redraw, ctx.frame_attempt_id(), ctx.frame_stats()));
            if redraw {
                self.frames += 1;
                if self.frames == 2 {
                    ctx.set_profile_level(crate::profile::ProfileLevel::Off);
                }
                if self.frames == 4 {
                    ctx.exit();
                    return;
                }
            }
            ctx.request_redraw();
        }
    }

    /// ADR 0017 QĐ-14.1 ở headless: mỗi `RedrawRequested` là một lần thử (id tăng 1, có trước khi app được
    /// gọi), app không vẽ thì `NotDrawn` và không có `presented_frame_id`; `set_profile_level` áp từ lần thử
    /// sau. Không vẽ nên không cần GPU.
    #[test]
    fn headless_assigns_one_attempt_id_per_redraw_and_none_elsewhere() {
        use crate::profile::{FrameAttemptOutcome, ProfileLevel};
        let log = Arc::new(Mutex::new(Vec::new()));
        let app = AttemptLog {
            log: log.clone(),
            frames: 0,
        };
        drive_virtual(
            virtual_config(Duration::from_secs(1)),
            InputScript::new(),
            app,
        )
        .expect("run");
        let log = log.lock().unwrap();
        let redraws: Vec<_> = log.iter().filter(|(redraw, ..)| *redraw).collect();
        assert_eq!(redraws.len(), 4);
        for (i, (_, id, last)) in redraws.iter().enumerate() {
            let i = i as u64;
            assert_eq!(*id, Some(i + 1), "id của lần thử đang chạy");
            assert_eq!(last.frame_attempt_id, i, "frame_stats() là lần thử trước");
            if i > 0 {
                assert_eq!(last.outcome, FrameAttemptOutcome::NotDrawn);
                assert_eq!(last.presented_frame_id, None);
            }
        }
        // Lần thử 2 đặt `Off`: chính nó vẫn `Counters`, lần thử 3 là `Off`.
        assert_eq!(redraws[2].2.level, ProfileLevel::Counters);
        assert_eq!(redraws[3].2.level, ProfileLevel::Off);
        assert!(
            log.iter()
                .filter(|(redraw, ..)| !*redraw)
                .all(|(_, id, _)| id.is_none()),
            "ngoài RedrawRequested không có id"
        );
    }
}
