//! Sự kiện nền tảng theo kiểu của Macon, `App` và cấu hình cửa sổ. Không biết `winit`.

use std::path::PathBuf;

use crate::error::Error;
use crate::geometry::{EdgeInsets, Point, Size};
use crate::graphics::image::DecodedImage;
use crate::graphics::msaa::Msaa;
use crate::graphics::texture::{TextureHandle, TextureStatus};
use crate::memory::MemoryPressure;
use crate::runtime::clipboard::ClipboardError;
use crate::runtime::context::Context;
use crate::runtime::frame::FrameOutcome;
use crate::runtime::input::{
    ButtonState, Key, Modifiers, PhysicalKey, PinchPhase, PointerButton, ScrollDelta,
};
use crate::runtime::scheduler::TimerId;
use crate::runtime::window::{SystemTheme, WindowFrame};

/// `true` nếu `cursor` là `None` hoặc khoảng byte hợp lệ trong `text` (đầu ≤ cuối ≤ độ dài, cả hai
/// ở ranh giới ký tự): điều kiện hợp đồng của [`PlatformEvent::ImePreedit`].
pub(crate) fn preedit_cursor_is_valid(text: &str, cursor: Option<(usize, usize)>) -> bool {
    cursor.is_none_or(|(start, end)| {
        start <= end
            && end <= text.len()
            && text.is_char_boundary(start)
            && text.is_char_boundary(end)
    })
}

/// Giữ `cursor` nếu hợp lệ (xem [`preedit_cursor_is_valid`]), ngược lại bỏ (`None`): IME gửi
/// offset sai không được làm app cắt chuỗi giữa ký tự.
pub(crate) fn sanitize_preedit_cursor(
    text: &str,
    cursor: Option<(usize, usize)>,
) -> Option<(usize, usize)> {
    cursor.filter(|_| preedit_cursor_is_valid(text, cursor))
}

/// Cạnh (pixel) của biểu tượng cửa sổ: từ cỡ nhỏ nhất Windows dùng tới cỡ lớn nhất nó nhận. Ảnh rộng 1 pixel còn làm Windows
/// đọc quá mặt nạ mà winit dựng (mỗi hàng của mặt nạ tròn lên 16 bit).
const ICON_EDGE: std::ops::RangeInclusive<u32> = 16..=256;

/// Độ dài tối đa của tên D-Bus, mà mã ứng dụng của tệp `.desktop` theo.
const APP_ID_MAX: usize = 255;

/// `id` theo quy tắc tên của tệp `.desktop` (Desktop Entry Specification): các phần cách nhau bằng dấu chấm, mỗi phần không rỗng,
/// chỉ gồm chữ ASCII, số, `-`, `_` và không bắt đầu bằng số.
fn app_id_is_valid(id: &str) -> bool {
    let part = |part: &str| {
        part.starts_with(|c: char| !c.is_ascii_digit())
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    };
    id.len() <= APP_ID_MAX && id.split('.').all(part)
}

/// Vì sao `icon` không dùng làm biểu tượng được; `None` nếu được. Dùng chung cho cửa sổ và icon khay.
pub(crate) fn icon_problem(icon: &DecodedImage) -> Option<String> {
    (icon.width() != icon.height() || !ICON_EDGE.contains(&icon.width())).then(|| {
        format!(
            "icon must be square, {} to {} pixels on each side (got {}x{})",
            ICON_EDGE.start(),
            ICON_EDGE.end(),
            icon.width(),
            icon.height()
        )
    })
}

/// Vì sao `id` không dùng làm mã ứng dụng được; `None` nếu được.
pub(crate) fn app_id_problem(id: &str) -> Option<String> {
    (!app_id_is_valid(id)).then(|| {
        format!(
            "invalid app id {id:?}: use dot-separated parts of ASCII letters, digits, '-' and '_', none starting with a \
             digit, at most {APP_ID_MAX} bytes"
        )
    })
}

/// Cấu hình cửa sổ.
///
/// `#[non_exhaustive]`: bên ngoài crate không dựng bằng struct literal (kể cả `..mặc định`); dùng
/// `WindowConfig::new(title, size)`, để thêm trường sau này không làm hỏng mã dùng.
///
/// ```compile_fail,E0639
/// use macon_engine::platform::WindowConfig;
///
/// let size = macon_engine::geometry::Size::new(1.0, 1.0);
///
/// let _ = WindowConfig { title: String::new(), size };
/// ```
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct WindowConfig {
    /// Tiêu đề cửa sổ.
    pub title: String,
    /// Kích thước vùng client ban đầu (dp).
    pub size: Size,
    /// Số mẫu mỗi pixel khi vẽ cửa sổ. Mặc định `Msaa::Off`. Xem [`WindowConfig::with_msaa`].
    pub msaa: Msaa,
    /// Ai vẽ khung cửa sổ. Mặc định `WindowFrame::System`. Xem [`WindowConfig::with_frame`].
    pub frame: WindowFrame,
    /// Cỡ vùng client nhỏ nhất (dp) mà người dùng kéo tới được. Mặc định `None`. Xem [`WindowConfig::with_min_size`].
    pub min_size: Option<Size>,
    /// Người dùng đổi cỡ được cửa sổ. Mặc định `true`. Xem [`WindowConfig::with_resizable`].
    pub resizable: bool,
    /// Biểu tượng cửa sổ. Mặc định `None`: hệ điều hành tự chọn. Xem [`WindowConfig::with_icon`].
    pub icon: Option<DecodedImage>,
    /// Whether two fingers produce [`PlatformEvent::Pinch`]. Default `false`. See [`WindowConfig::with_pinch`].
    pub pinch: bool,
    /// Application id on Linux. Default `None`. See [`WindowConfig::with_app_id`].
    pub app_id: Option<String>,
    /// Vẽ một phần qua `R` (E-D4 bước 1). Cờ nội bộ, mặc định tắt: API công khai chờ số đo (ADR 0017 QĐ-9.2, QĐ-11).
    pub(crate) damage_rendering: bool,
}

impl WindowConfig {
    /// Cấu hình cửa sổ với tiêu đề và kích thước vùng client ban đầu (dp).
    ///
    /// ```
    /// use macon_engine::geometry::Size;
    /// use macon_engine::platform::WindowConfig;
    ///
    /// let config = WindowConfig::new("Xin chào", Size::new(800.0, 600.0))
    ///     .with_title("Tiêu đề khác")
    ///     .with_size(Size::new(640.0, 480.0));
    /// assert_eq!(config.title, "Tiêu đề khác");
    /// assert_eq!(config.size, Size::new(640.0, 480.0));
    /// ```
    pub fn new(title: impl Into<String>, size: Size) -> Self {
        Self {
            title: title.into(),
            size,
            msaa: Msaa::Off,
            frame: WindowFrame::System,
            min_size: None,
            resizable: true,
            icon: None,
            pinch: false,
            app_id: None,
            damage_rendering: false,
        }
    }

    /// Đổi tiêu đề cửa sổ.
    #[must_use]
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Đổi kích thước vùng client ban đầu (dp).
    #[must_use]
    pub const fn with_size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Đặt số mẫu mỗi pixel (MSAA) cho mọi khung của cửa sổ. [`Msaa::X4`] và [`Msaa::Auto`] cần adapter vẽ được 4 mẫu và
    /// resolve ở định dạng THẬT của bề mặt cửa sổ (định dạng mà bề mặt chọn, có thể khác định dạng của `OffscreenConfig`):
    /// không thì `platform::run` trả [`crate::Error::Unsupported`] nêu tên adapter và định dạng, không lùi âm thầm về `Off`.
    /// Giao diện thường không cần `X4` (xem [`Msaa`]).
    ///
    /// ```
    /// use macon_engine::geometry::Size;
    /// use macon_engine::graphics::msaa::Msaa;
    /// use macon_engine::platform::WindowConfig;
    ///
    /// let config = WindowConfig::new("Xin chào", Size::new(800.0, 600.0)).with_msaa(Msaa::X4);
    /// assert_eq!(config.msaa, Msaa::X4);
    /// assert_eq!(WindowConfig::new("Xin chào", Size::new(800.0, 600.0)).msaa, Msaa::Off);
    /// ```
    #[must_use]
    pub const fn with_msaa(mut self, msaa: Msaa) -> Self {
        self.msaa = msaa;
        self
    }

    /// Chọn ai vẽ khung cửa sổ (xem [`WindowFrame`]). **Experimental**: có thể đổi ở bản sau.
    ///
    /// ```
    /// use macon_engine::geometry::Size;
    /// use macon_engine::platform::{WindowConfig, WindowFrame};
    ///
    /// let config = WindowConfig::new("Xin chào", Size::new(800.0, 600.0));
    /// assert_eq!(config.frame, WindowFrame::System);
    /// assert_eq!(config.with_frame(WindowFrame::Custom).frame, WindowFrame::Custom);
    /// ```
    #[must_use]
    pub const fn with_frame(mut self, frame: WindowFrame) -> Self {
        self.frame = frame;
        self
    }

    /// Đặt cỡ vùng client nhỏ nhất (dp) mà người dùng kéo tới được. **Experimental**: có thể đổi ở bản sau.
    ///
    /// Cạnh 0 là không giới hạn chiều đó. Lớn hơn [`size`](Self::size) thì cửa sổ mở ở cỡ nhỏ nhất (xét từng chiều). Cạnh âm
    /// hoặc không hữu hạn thì `platform::run` trả [`Error::InvalidSize`] trước khi mở cửa sổ.
    ///
    /// Áp cho cả hai kiểu [`WindowFrame`]. Đây là giới hạn cho người dùng, không phải lời hứa: `Resized` vẫn có thể nhỏ hơn (cửa
    /// sổ thu nhỏ, trình xếp ô của Linux). Chỉ có tác dụng trên desktop: Android và iOS phủ màn hình, trên web trang quyết
    /// định cỡ canvas.
    ///
    /// ```
    /// use macon_engine::geometry::Size;
    /// use macon_engine::platform::WindowConfig;
    ///
    /// let config = WindowConfig::new("Xin chào", Size::new(800.0, 600.0));
    /// assert_eq!(config.min_size, None);
    /// let config = config.with_min_size(Size::new(320.0, 240.0));
    /// assert_eq!(config.min_size, Some(Size::new(320.0, 240.0)));
    /// ```
    #[must_use]
    pub const fn with_min_size(mut self, min_size: Size) -> Self {
        self.min_size = Some(min_size);
        self
    }

    /// Cho hoặc không cho người dùng đổi cỡ cửa sổ. **Experimental**: có thể đổi ở bản sau.
    ///
    /// `false` thì cũng không phóng to được: nút phóng to bị tắt, `WindowCommand::Maximize` bị bỏ qua và `ToggleMaximize` chỉ
    /// còn bỏ phóng to. Với [`WindowFrame::Custom`], engine bỏ dải đổi cỡ ở mép, nên chuột ở mép thuộc về ứng dụng. Cỡ vẫn có
    /// thể đổi khi cửa sổ sang màn hình khác tỷ lệ.
    ///
    /// Chỉ có tác dụng trên desktop. Linux: trình quản lý cửa sổ Xfwm4 vẫn cho đổi cỡ cửa sổ có khung hệ thống.
    ///
    /// ```
    /// use macon_engine::geometry::Size;
    /// use macon_engine::platform::WindowConfig;
    ///
    /// let config = WindowConfig::new("Xin chào", Size::new(400.0, 300.0));
    /// assert!(config.resizable);
    /// assert!(!config.with_resizable(false).resizable);
    /// ```
    #[must_use]
    pub const fn with_resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    /// Đặt biểu tượng cửa sổ từ một ảnh đã giải mã. **Experimental**: có thể đổi ở bản sau.
    ///
    /// Ảnh phải vuông, cạnh từ 16 đến 256 pixel; sai thì `platform::run` trả [`Error::InvalidSize`] trước khi mở cửa sổ. Hệ
    /// thống tự thu phóng một ảnh này cho mọi chỗ, nên ảnh lớn (vd. 256) nét hơn ở màn hình tỷ lệ cao.
    ///
    /// Có tác dụng trên Windows (thanh tiêu đề, thanh tác vụ, Alt+Tab) và Linux X11 (tuỳ trình quản lý cửa sổ). macOS lấy biểu
    /// tượng từ gói ứng dụng, Wayland từ tệp `.desktop`, web từ favicon của trang: ở đó, và trên di động, ảnh bị bỏ qua.
    ///
    /// ```
    /// use macon_engine::geometry::Size;
    /// use macon_engine::graphics::image::DecodedImage;
    /// use macon_engine::platform::WindowConfig;
    ///
    /// # fn main() -> Result<(), macon_engine::Error> {
    /// let icon = DecodedImage::from_rgba8(32, 32, [0x2f, 0x6f, 0xed, 0xff].repeat(32 * 32))?;
    /// let config = WindowConfig::new("Xin chào", Size::new(800.0, 600.0)).with_icon(icon);
    /// assert_eq!(config.icon.map(|icon| icon.width()), Some(32));
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn with_icon(mut self, icon: DecodedImage) -> Self {
        self.icon = Some(icon);
        self
    }

    /// **Experimental.** Turns two-finger pinches into [`PlatformEvent::Pinch`].
    ///
    /// Off by default: a second finger is ignored and the first one keeps acting as the mouse. When on, a second finger cancels
    /// that mouse press (`PointerLeft`, then the release, as for any cancelled touch) and starts a pinch.
    ///
    /// Works where touch does: Windows, Android, iOS and the web. On the web, `Ctrl` + wheel then also arrives as one whole
    /// pinch instead of `Scroll`, because that is how Chrome, Edge and Firefox report a touchpad pinch; it is dropped while
    /// two fingers are pinching. Safari has not been checked. Touchpad pinches are not supported outside the browser.
    ///
    /// ```
    /// use macon_engine::geometry::Size;
    /// use macon_engine::platform::WindowConfig;
    ///
    /// let config = WindowConfig::new("Map", Size::new(400.0, 300.0));
    /// assert!(!config.pinch);
    /// assert!(config.with_pinch(true).pinch);
    /// ```
    #[must_use]
    pub const fn with_pinch(mut self, pinch: bool) -> Self {
        self.pinch = pinch;
        self
    }

    /// **Experimental.** Names the application for Linux desktops: `app_id` on Wayland, both parts of `WM_CLASS` on X11.
    ///
    /// Use the name of your `.desktop` file without the `.desktop` suffix, e.g. `org.example.Viewer`. The desktop then shows the
    /// icon and name from that file and groups the windows of the application. Without it, Wayland gets no id and X11 gets the
    /// name of the executable, as before.
    ///
    /// The name is made of parts separated by dots. Each part holds ASCII letters, digits, `-` and `_`, and does not start with
    /// a digit; the whole name has at most 255 bytes. `platform::run` returns [`Error::Window`] for any other name, on every
    /// platform, before opening the window. Only Linux uses the name. Not yet checked on a real desktop.
    ///
    /// ```
    /// use macon_engine::geometry::Size;
    /// use macon_engine::platform::WindowConfig;
    ///
    /// let config = WindowConfig::new("Viewer", Size::new(800.0, 600.0));
    /// assert_eq!(config.app_id, None);
    /// let config = config.with_app_id("org.example.Viewer");
    /// assert_eq!(config.app_id.as_deref(), Some("org.example.Viewer"));
    /// ```
    #[must_use]
    pub fn with_app_id(mut self, app_id: impl Into<String>) -> Self {
        self.app_id = Some(app_id.into());
        self
    }

    /// Lỗi nếu cấu hình có giá trị mà cửa sổ không dùng được. Gọi trước khi tạo vòng lặp sự kiện, trên mọi nền tảng.
    pub(crate) fn check(&self) -> Result<(), Error> {
        if let Some(min) = self.min_size
            && ![min.width, min.height]
                .iter()
                .all(|edge| edge.is_finite() && *edge >= 0.0)
        {
            return Err(Error::InvalidSize(format!(
                "minimum window size must be finite and not negative (got {}x{})",
                min.width, min.height
            )));
        }
        if let Some(problem) = self.icon.as_ref().and_then(icon_problem) {
            return Err(Error::InvalidSize(format!("window {problem}")));
        }
        if let Some(problem) = self.app_id.as_deref().and_then(app_id_problem) {
            return Err(Error::Window(problem));
        }
        Ok(())
    }
}

/// Sự kiện nền tảng, theo kiểu của Macon.
///
/// Enum này sẽ còn được thêm biến thể (đã có `Woken`, `Timer` từ E3.1), nên bên ngoài crate `match` phải có
/// nhánh `_`; thêm biến thể mới không phải thay đổi phá vỡ.
///
/// ```compile_fail
/// // Liệt kê MỌI biến thể hiện có mà không có nhánh `_`: phải KHÔNG biên dịch được (enum là
/// // `#[non_exhaustive]`), nếu không thì thêm biến thể sẽ làm vỡ mã của người dùng crate.
/// use macon_engine::platform::PlatformEvent;
///
/// fn handle(event: PlatformEvent) {
///     match event {
///         PlatformEvent::CloseRequested => {}
///         PlatformEvent::Resized { .. } => {}
///         PlatformEvent::RedrawRequested => {}
///         PlatformEvent::PointerMoved { .. } => {}
///         PlatformEvent::PointerLeft => {}
///         PlatformEvent::PointerButton { .. } => {}
///         PlatformEvent::Scroll { .. } => {}
///         PlatformEvent::Key { .. } => {}
///         PlatformEvent::TextInput(_) => {}
///         PlatformEvent::ImeEnabled => {}
///         PlatformEvent::ImeDisabled => {}
///         PlatformEvent::ImePreedit { .. } => {}
///         PlatformEvent::ModifiersChanged(_) => {}
///         PlatformEvent::FocusChanged(_) => {}
///     }
/// }
/// ```
///
/// Cách viết đúng: luôn có nhánh `_`.
///
/// ```
/// use macon_engine::platform::PlatformEvent;
///
/// fn handle(event: PlatformEvent) -> bool {
///     match event {
///         PlatformEvent::CloseRequested => true,
///         _ => false,
///     }
/// }
/// assert!(handle(PlatformEvent::CloseRequested));
/// ```
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum PlatformEvent {
    /// Người dùng yêu cầu đóng cửa sổ.
    CloseRequested,
    /// Kích thước (dp) hoặc hệ số DPI đổi.
    Resized {
        /// Kích thước vùng client mới (dp).
        size: Size,
        /// Số pixel vật lý trên một dp.
        scale_factor: f32,
    },
    /// **Experimental.** Vùng an toàn đổi, vd. khi xoay máy. Cùng giá trị với [`Context::safe_area_insets`], xem ý nghĩa và giới hạn
    /// ở đó.
    ///
    /// Chỉ phát khi giá trị khác lần báo trước (mốc đầu là [`EdgeInsets::ZERO`]), sau `Resized` nếu cả hai cùng đổi. Không tự gây
    /// khung mới: bố cục lại rồi gọi [`Context::request_redraw`]. Desktop và web không phát; headless phát theo kịch bản.
    ///
    /// ```
    /// use macon_engine::geometry::EdgeInsets;
    /// use macon_engine::platform::{App, Context, PlatformEvent};
    ///
    /// struct Page {
    ///     padding: EdgeInsets,
    /// }
    /// impl App for Page {
    ///     fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
    ///         if let PlatformEvent::Resized { .. } | PlatformEvent::SafeAreaChanged { .. } = event {
    ///             self.padding = ctx.safe_area_insets();
    ///             ctx.request_redraw();
    ///         }
    ///     }
    /// }
    /// ```
    SafeAreaChanged {
        /// Lề mới (dp).
        insets: EdgeInsets,
    },
    /// **Experimental.** Người dùng đổi chế độ sáng/tối của hệ điều hành. Cùng giá trị với [`Context::system_theme`], xem nền tảng
    /// nào hỗ trợ ở đó.
    ///
    /// Chỉ phát khi giá trị khác giá trị đang có; giá trị lúc mở cửa sổ đọc từ `Context`, không có sự kiện riêng. Engine không tự
    /// đổi màu và không tự gây khung mới: đổi bảng màu rồi gọi [`Context::request_redraw`]. Headless phát theo kịch bản.
    ///
    /// ```
    /// use macon_engine::platform::{App, Context, PlatformEvent, SystemTheme};
    ///
    /// struct Page {
    ///     dark: bool,
    /// }
    /// impl App for Page {
    ///     fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
    ///         if let PlatformEvent::Resized { .. } | PlatformEvent::SystemThemeChanged { .. } = event {
    ///             // `None`: hệ thống không cho biết, ứng dụng này chọn nền sáng.
    ///             self.dark = ctx.system_theme() == Some(SystemTheme::Dark);
    ///             ctx.request_redraw();
    ///         }
    ///     }
    /// }
    /// ```
    SystemThemeChanged {
        /// Chế độ mới.
        theme: SystemTheme,
    },
    /// Cần vẽ khung mới.
    RedrawRequested,
    /// Con trỏ chuột di chuyển trong cửa sổ.
    PointerMoved {
        /// Vị trí (dp).
        position: Point,
    },
    /// Con trỏ chuột rời cửa sổ.
    PointerLeft,
    /// Nhấn hoặc nhả nút chuột.
    PointerButton {
        /// Nút.
        button: PointerButton,
        /// Nhấn hay nhả.
        state: ButtonState,
        /// Vị trí con trỏ lúc đó (dp); gốc (0, 0) nếu chưa nhận `PointerMoved` nào.
        position: Point,
    },
    /// Cuộn (con lăn, touchpad).
    Scroll {
        /// Độ cuộn.
        delta: ScrollDelta,
        /// Vị trí con trỏ lúc đó (dp).
        position: Point,
    },
    /// **Experimental.** Two fingers pinch or drag. Only sent after [`WindowConfig::with_pinch`].
    ///
    /// Every gesture is one `Started`, any number of `Moved`, then one `Ended`. `scale` counts from `Started`, not from the
    /// previous event, so remember the state at `Started` and compute each `Moved` from it. Clamping the zoom then never
    /// makes the content drift.
    ///
    /// The finger left on the screen after `Ended` does nothing until another finger joins it. Third and later fingers are
    /// ignored; when one of the pair lifts, the pinch ends and a new one starts with the two earliest fingers left.
    ///
    /// ```
    /// use macon_engine::geometry::Point;
    /// use macon_engine::input::PinchPhase;
    /// use macon_engine::platform::PlatformEvent;
    ///
    /// struct Map {
    ///     zoom: f32,
    ///     /// Window position of the map origin.
    ///     origin: Point,
    ///     /// Zoom and map point under the fingers when the pinch started.
    ///     pinch: Option<(f32, Point)>,
    /// }
    ///
    /// impl Map {
    ///     fn event(&mut self, event: &PlatformEvent) {
    ///         let PlatformEvent::Pinch { phase, center, scale, .. } = *event else {
    ///             return;
    ///         };
    ///         match (phase, self.pinch) {
    ///             (PinchPhase::Started, _) => {
    ///                 let x = (center.x - self.origin.x) / self.zoom;
    ///                 let y = (center.y - self.origin.y) / self.zoom;
    ///                 self.pinch = Some((self.zoom, Point::new(x, y)));
    ///             }
    ///             (PinchPhase::Moved, Some((zoom, held))) => {
    ///                 self.zoom = (zoom * scale).clamp(0.1, 10.0);
    ///                 let x = center.x - held.x * self.zoom;
    ///                 let y = center.y - held.y * self.zoom;
    ///                 self.origin = Point::new(x, y);
    ///             }
    ///             _ => self.pinch = None,
    ///         }
    ///     }
    /// }
    /// ```
    ///
    /// The variant is `#[non_exhaustive]`: outside the crate, build it with [`PlatformEvent::pinch`] and end patterns with
    /// `..`, so that a later field does not break your code.
    ///
    /// ```compile_fail,E0639
    /// use macon_engine::geometry::Point;
    /// use macon_engine::input::PinchPhase;
    /// use macon_engine::platform::PlatformEvent;
    ///
    /// let _ = PlatformEvent::Pinch {
    ///     phase: PinchPhase::Started,
    ///     center: Point::new(0.0, 0.0),
    ///     scale: 1.0,
    /// };
    /// ```
    #[non_exhaustive]
    Pinch {
        /// Stage of the gesture.
        phase: PinchPhase,
        /// Point halfway between the two fingers (dp), or the pointer position for `Ctrl` + wheel.
        center: Point,
        /// Distance between the fingers divided by their distance at `Started`. Always finite and above zero.
        scale: f32,
    },
    /// **Experimental.** Files dragged from another application are now over the window.
    ///
    /// Sent once per drag, with every file. Normally [`FilesDropped`](Self::FilesDropped) or
    /// [`FilesHoverCancelled`](Self::FilesHoverCancelled) follows. Dragging something that is not a file sends nothing.
    ///
    /// X11 only: do not rely on that ending. When the other application sends its list after the files have already left the
    /// window or been dropped, winit 0.30 reports the hover late and nothing follows it. The next drag can then come without a
    /// `FilesHovered`, and its drop can deliver the older paths. So let a highlight also end in another way, for example at the
    /// next `PointerMoved`.
    ///
    /// There is no position: winit 0.30 does not report one, and no `PointerMoved` arrives during the drag. Highlight the
    /// whole window rather than one part of it. A drag never asks for a frame by itself, so call
    /// [`Context::request_redraw`].
    ///
    /// Works on Windows, X11 and macOS. Not on Wayland (winit 0.30 does not support it), the web, Android or iOS. The
    /// application cannot refuse a drag: the system always shows that the files are accepted. Checked by automated tests
    /// only, not yet with a real drag.
    ///
    /// ```
    /// use std::path::PathBuf;
    ///
    /// use macon_engine::platform::{App, Context, PlatformEvent};
    ///
    /// struct Viewer {
    ///     highlighted: bool,
    ///     open: Vec<PathBuf>,
    /// }
    /// impl App for Viewer {
    ///     fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
    ///         match event {
    ///             PlatformEvent::FilesHovered { .. } => self.highlighted = true,
    ///             PlatformEvent::FilesHoverCancelled => self.highlighted = false,
    ///             PlatformEvent::FilesDropped { paths, .. } => {
    ///                 self.highlighted = false;
    ///                 self.open.extend(paths);
    ///             }
    ///             _ => return,
    ///         }
    ///         ctx.request_redraw();
    ///     }
    /// }
    /// ```
    ///
    /// The variant is `#[non_exhaustive]`: outside the crate, build it with [`PlatformEvent::files_hovered`] and end
    /// patterns with `..`, so that a later field does not break your code.
    ///
    /// ```compile_fail,E0639
    /// use macon_engine::platform::PlatformEvent;
    ///
    /// let _ = PlatformEvent::FilesHovered { paths: Vec::new() };
    /// ```
    #[non_exhaustive]
    FilesHovered {
        /// Files and folders, in the order the system lists them. Never empty.
        paths: Vec<PathBuf>,
    },
    /// **Experimental.** The user dropped files on the window. All files of one drop arrive together.
    ///
    /// The paths come from another application: a path can be a folder, and the file can be gone or unreadable by the time you
    /// open it. X11 only: symbolic links are already resolved, and winit drops the whole list when one path does not exist or
    /// is not valid UTF-8.
    ///
    /// See [`FilesHovered`](Self::FilesHovered) for the platforms, the missing position and an example. Build it with
    /// [`PlatformEvent::files_dropped`]; patterns need `..`.
    ///
    /// ```compile_fail,E0639
    /// use macon_engine::platform::PlatformEvent;
    ///
    /// let _ = PlatformEvent::FilesDropped { paths: Vec::new() };
    /// ```
    #[non_exhaustive]
    FilesDropped {
        /// Files and folders, in the order the system lists them. Never empty.
        paths: Vec<PathBuf>,
    },
    /// **Experimental.** The files announced by [`FilesHovered`](Self::FilesHovered) left the window without being dropped.
    FilesHoverCancelled,
    /// Nhấn hoặc nhả phím.
    ///
    /// Biến thể là `#[non_exhaustive]`: bên ngoài crate dựng bằng [`PlatformEvent::key`] hoặc
    /// [`PlatformEvent::key_with_physical`] (literal `Key { .. }` là lỗi `E0639`), và pattern phải
    /// có `..`, để thêm trường sau này không làm hỏng mã dùng.
    ///
    /// Ghép lần nhấn với lần nhả bằng `physical`, KHÔNG bằng `key`: phím logic của lần nhả có thể
    /// khác lần nhấn (nhấn Shift+1 ra `"!"`, thả Shift rồi nhả 1 ra `"1"`).
    ///
    /// App có thể nhận lần NHẢ mà không có lần nhấn trước đó: phím đã được nhấn ở cửa sổ khác và còn giữ lúc
    /// cửa sổ nhận focus thì lần nhấn và các lần lặp của nó không được phát (trừ lần lặp của vài phím trên
    /// Windows: Enter bàn số, cụm mũi tên/Home/End/PageUp/PageDown/Insert/Delete), còn lần nhả vẫn được phát.
    /// Đừng coi lần nhả là dấu hiệu phím vừa được nhấn trong app.
    ///
    /// Nguồn của [`TextInput`](PlatformEvent::TextInput) đọc từ `text` (xem trường đó).
    ///
    /// ```compile_fail,E0639
    /// use macon_engine::input::{ButtonState, Key, Modifiers, NamedKey, PhysicalKey};
    /// use macon_engine::platform::PlatformEvent;
    ///
    /// let _ = PlatformEvent::Key {
    ///     key: Key::Named(NamedKey::Enter),
    ///     physical: PhysicalKey::Enter,
    ///     state: ButtonState::Pressed,
    ///     repeat: false,
    ///     modifiers: Modifiers::default(),
    ///     text: None,
    /// };
    /// ```
    #[non_exhaustive]
    Key {
        /// Phím logic (đã tính Shift, bố cục): dùng cho văn bản và phím tắt theo chữ.
        key: Key,
        /// Phím vật lý (vị trí trên bàn phím, không đổi theo Shift hay bố cục): dùng để ghép
        /// nhấn/nhả và phím tắt theo vị trí. Xem [`PhysicalKey`].
        physical: PhysicalKey,
        /// Nhấn hay nhả.
        state: ButtonState,
        /// Sự kiện do giữ phím lặp lại. Trên đường cửa sổ, lần nhả luôn là `false`; sự kiện
        /// tổng hợp giữ nguyên giá trị người dựng truyền vào.
        repeat: bool,
        /// Phím bổ trợ đang giữ.
        modifiers: Modifiers,
        /// Văn bản mà CHÍNH lần nhấn này sinh ra (đã bỏ ký tự điều khiển, phím tắt và chữ trùng
        /// với commit IME), tức nguồn của [`TextInput`](PlatformEvent::TextInput) kế tiếp:
        ///
        /// - `Some(t)`: engine phát `TextInput(t)` ngay sau sự kiện này. Chỉ phản hồi
        ///   `ClipboardText` của chính sự kiện này có thể chen giữa; app gọi `exit` khi nhận sự
        ///   kiện này (hay phản hồi đó) thì `TextInput` không được phát.
        /// - `None`: không có `TextInput` nào thuộc lần nhấn này. Gồm lần nhả (luôn `None`), phím
        ///   không sinh chữ (Enter, Tab, mũi tên, `Ctrl+C`, `Alt+F` trừ trên macOS...), phím mà IME đang xử lý (trên
        ///   Windows là `Key::Unidentified`, `VK_PROCESSKEY`), và phím có chữ trùng một commit
        ///   IME vừa tới (chữ đó đã tới dưới dạng `TextInput` độc lập, engine không phát lại).
        ///
        /// Sự kiện tổng hợp dựng bằng [`PlatformEvent::key`] hay
        /// [`key_with_physical`](PlatformEvent::key_with_physical) có `None`; đặt bằng
        /// [`PlatformEvent::with_text`].
        text: Option<String>,
    },
    /// Văn bản được gõ: từ phím sinh ký tự hoặc từ IME commit (hay dán, nếu app tự phát). Văn bản
    /// đang soạn là `ImePreedit`.
    ///
    /// **Nguồn**: `TextInput(t)` là chữ của phím khi và chỉ khi nó tới ngay sau một
    /// [`Key`](PlatformEvent::Key) nhấn có `text == Some(t)` (phản hồi `ClipboardText` của `Key`
    /// đó không tính là chen giữa). Mọi `TextInput` khác là văn bản **độc lập**: commit của IME,
    /// hay `TextInput` mà kịch bản headless đưa thẳng vào. Mỗi lần gõ chỉ tới một lần: khi cả
    /// `KeyEvent.text` lẫn commit IME báo cùng một chuỗi liên tiếp, engine chỉ phát chuỗi tới
    /// trước, với nguồn của nó. Headless phát kịch bản nguyên văn (không khử trùng, không gán
    /// nguồn) và từ chối bằng lỗi kịch bản mà đường cửa sổ không thể phát, vd. commit
    /// (`with_ime_commit`) cùng chuỗi ngay sau chữ của phím, chưa qua lần nhả (mục "Văn bản" ở
    /// `InputScript`).
    ///
    /// ```
    /// use macon_engine::input::{ButtonState, Key, Modifiers};
    /// use macon_engine::platform::PlatformEvent;
    ///
    /// #[derive(Debug, PartialEq)]
    /// enum Source {
    ///     Key,
    ///     Independent,
    /// }
    ///
    /// /// Nhớ chữ mà lần nhấn vừa rồi báo trước.
    /// #[derive(Default)]
    /// struct TextSource {
    ///     announced: Option<String>,
    /// }
    ///
    /// impl TextSource {
    ///     fn on_event(&mut self, event: &PlatformEvent) -> Option<Source> {
    ///         match event {
    ///             PlatformEvent::Key { text, .. } => self.announced = text.clone(),
    ///             PlatformEvent::TextInput(text) => {
    ///                 let from_key = self.announced.take().as_ref() == Some(text);
    ///                 return Some(if from_key { Source::Key } else { Source::Independent });
    ///             }
    ///             // Phản hồi clipboard của chính `Key` có thể chen giữa: giữ nguyên.
    ///             PlatformEvent::ClipboardText(_) => {}
    ///             _ => self.announced = None,
    ///         }
    ///         None
    ///     }
    /// }
    ///
    /// let none = Modifiers::default();
    /// let mut source = TextSource::default();
    ///
    /// // Phím sinh chữ: `text` báo trước, `TextInput` theo sau là chữ của phím.
    /// let a = PlatformEvent::key(Key::Character("a".into()), ButtonState::Pressed, false, none)
    ///     .with_text("a");
    /// source.on_event(&a);
    /// assert_eq!(source.on_event(&PlatformEvent::TextInput("a".into())), Some(Source::Key));
    ///
    /// // Phím mà IME xử lý (không chữ), rồi commit tới NGAY SAU: vẫn là văn bản độc lập.
    /// let ime_key = PlatformEvent::key(Key::Unidentified, ButtonState::Pressed, false, none);
    /// source.on_event(&ime_key);
    /// assert_eq!(
    ///     source.on_event(&PlatformEvent::TextInput("ấ".into())),
    ///     Some(Source::Independent)
    /// );
    /// ```
    TextInput(String),
    /// IME bật cho cửa sổ (vd. bắt đầu một phiên gõ Telex).
    ImeEnabled,
    /// IME tắt: ứng dụng phải xoá văn bản đang soạn (preedit) nếu còn.
    ImeDisabled,
    /// Văn bản IME đang soạn, chưa commit (vd. chữ gạch chân khi gõ Telex). Mỗi sự kiện thay
    /// toàn bộ preedit trước đó; `text` rỗng nghĩa là hết soạn (thường ngay trước `TextInput`).
    ///
    /// `cursor` đã được kiểm: khoảng byte hợp lệ nằm trong `text`, đầu ≤ cuối, cả hai ở ranh giới
    /// ký tự; khoảng sai bị bỏ (thành `None`), không panic. Báo vị trí ô nhập cho IME bằng
    /// [`Context::set_ime_cursor_area`] để cửa sổ gợi ý nằm đúng chỗ.
    ImePreedit {
        /// Văn bản đang soạn.
        text: String,
        /// Khoảng byte (đầu, cuối) trong `text` của con trỏ; `None` là ẩn con trỏ.
        cursor: Option<(usize, usize)>,
    },
    /// Phím bổ trợ đổi.
    ModifiersChanged(Modifiers),
    /// Cửa sổ nhận hoặc mất focus.
    FocusChanged(bool),
    /// Một luồng khác gọi `Proxy::wake`. Nhiều lần `wake` trước khi vòng lặp xử lý gộp thành một.
    Woken,
    /// Một hẹn giờ đặt bằng `Context::set_timer_after/at` đã đến hạn (chạy một lần).
    Timer(TimerId),
    /// Kết quả của khung engine vừa thử vẽ, phát SAU khi khung xong và trước sự kiện kế tiếp. Chỉ phát khi
    /// kết quả khác `Success { presented: true }` (tránh nhiễu mỗi khung). Sự kiện này KHÔNG tự gây khung
    /// mới: lệnh vẽ trong lúc xử lý nó chỉ hẹn một `RedrawRequested`; đừng vẽ lại vô điều kiện mỗi lần
    /// nhận `Frame` (sẽ thành vòng lặp của chính ứng dụng).
    ///
    /// Khung chỉ chờ GPU trả byte của texture đã huỷ thì engine tự thử lại: `ResourceExhausted` phát một lần, các lần thử lại
    /// cũng phải chờ như vậy không phát thêm.
    Frame(FrameOutcome),
    /// Mức áp lực bộ nhớ đổi (ADR 0017 QĐ-12). Engine đã hạ/nâng hạn mức của sổ cái
    /// (`Context::memory_stats`) và đã cho cache của chính nó (chữ, pool viewport) đuổi về dưới hạn
    /// mức TRƯỚC khi phát sự kiện này; app cắt cache của mình ngay trong lần xử lý này (chậm nhất ở
    /// cuối `RedrawRequested` kế tiếp). Engine không bao giờ giải phóng bộ nhớ của app.
    ///
    /// Cửa sổ: phát `Hidden` khi cửa sổ bị che (`Occluded`) hoặc thu nhỏ (kích thước 0) LIÊN TỤC 30
    /// giây ("ẩn lâu", ADR 0017 Q8; ngưỡng chưa đo, có thể đổi), `Normal` khi hiện lại; hiện lại
    /// trước ngưỡng thì huỷ đếm và không phát gì. Chỉ phát khi mức thật sự đổi. Headless: không có
    /// cửa sổ, nên chỉ có khi kịch bản đưa vào; driver áp mức đó vào sổ trước khi phát.
    MemoryPressure(MemoryPressure),
    /// Kết quả của [`Context::request_clipboard_text`], phát ngay sau sự kiện đã xin (xem hàm đó về cổng cử
    /// chỉ người dùng + focus). Do engine sở hữu: không đưa được vào kịch bản headless. `Ok` chứa đúng từng
    /// byte văn bản của clipboard; `Debug` của sự kiện `Ok` có in văn bản, đừng log nó.
    ClipboardText(Result<String, ClipboardError>),
    /// **Experimental.** Answer to [`Context::request_clipboard_files`]: absolute paths of files and folders, never empty, or why
    /// there are none. A path may no longer exist, and on Linux the list can be incomplete without an error (see the request).
    /// Sent by the engine only, so headless scripts cannot contain it. `Debug` prints the paths: do not log the event.
    ClipboardFiles(Result<Vec<PathBuf>, ClipboardError>),
    /// Cửa sổ vừa được phóng to (`true`) hoặc thôi phóng to (`false`). **Experimental**: có thể đổi ở bản sau.
    ///
    /// Cửa sổ mở ra coi như `false`; sự kiện chỉ phát khi giá trị đổi, ngay trước `Resized` của lần đổi cỡ đó.
    /// Trên X11 hệ thống có thể cập nhật trễ, khi đó sự kiện đến trước `RedrawRequested` kế tiếp. Thu nhỏ rồi mở
    /// lại một cửa sổ đang phóng to không phát gì. Headless: chỉ có khi kịch bản đưa vào.
    MaximizedChanged(bool),
    /// Các thao tác GPU đang chờ của một texture đã có kết quả: texture thành `Ready` hoặc `Failed`.
    ///
    /// Engine phát sau khi `App::event` đã trả về, không cần ứng dụng vẽ khung nào. Mỗi texture có tối đa một sự kiện mỗi
    /// lượt phát, nên nhiều lần cập nhật liên tiếp gộp thành một. Khung vẽ ngay sau `App::event` có thể dùng trạng thái mới
    /// trước khi sự kiện tới. Thứ tự giữa các texture không phải là hợp đồng.
    ///
    /// Không phát cho texture đã huỷ, và không phát gì sau `exit`. Mất device không sinh sự kiện cho texture đã `Ready`: nó
    /// báo qua [`Frame`](PlatformEvent::Frame) hoặc qua lỗi của lời gọi. Kết quả có từ trước lúc mất device vẫn được phát,
    /// nên `Ready` có thể tới sau khi khung đã báo mất device. Sự kiện này không tự xin khung: cần hiện kết quả thì gọi
    /// [`Context::request_redraw`].
    ///
    /// Trên Windows, trong lúc người dùng giữ thanh tiêu đề, kéo đổi cỡ hay mở menu hệ thống, sự kiện chờ tới khi thao tác
    /// đó kết thúc.
    ///
    /// Do engine sở hữu: không đưa được vào kịch bản headless.
    ///
    /// ```no_run
    /// use macon_engine::graphics::texture::TextureStatus;
    /// use macon_engine::platform::{App, Context, PlatformEvent};
    ///
    /// struct Viewer;
    /// impl App for Viewer {
    ///     fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
    ///         if let PlatformEvent::TextureStatus { texture, status } = event {
    ///             match status {
    ///                 TextureStatus::Ready => ctx.request_redraw(),
    ///                 TextureStatus::Failed(why) => eprintln!("{texture:?} hỏng: {why:?}"),
    ///                 _ => {}
    ///             }
    ///         }
    ///     }
    /// }
    /// ```
    TextureStatus {
        /// Texture vừa đổi trạng thái; còn sống lúc phát.
        texture: TextureHandle,
        /// Trạng thái lúc phát, không bao giờ là `Pending`.
        status: TextureStatus,
    },
    /// Engine đã tạo lại GPU của cửa sổ hoặc lần chạy headless sau khi mất (driver khởi động lại, card bị rút). Tạo lại texture ngay ở đây.
    ///
    /// Lúc mất đã có [`Frame`](PlatformEvent::Frame) mang [`Error::DeviceLost`]. Từ sự kiện này mọi `TextureHandle` tạo
    /// trước đó là `Error::InvalidHandle` với mọi lời gọi, kể cả `destroy_texture`: engine không giữ bản sao ảnh để tự nạp
    /// lại. `MeshHandle` cũng vậy. Font, bố cục chữ, hẹn giờ, ngân sách và số liệu cộng dồn giữ nguyên. GPU mới có thể là card hay backend khác: đọc
    /// lại `Context::max_texture_dimension`.
    ///
    /// Engine tự xin một khung ngay sau sự kiện này. Do engine sở hữu: không đưa được vào kịch bản headless.
    ///
    /// ```no_run
    /// use macon_engine::graphics::image::DecodedImage;
    /// use macon_engine::graphics::texture::TextureHandle;
    /// use macon_engine::platform::{App, Context, PlatformEvent};
    ///
    /// struct Viewer {
    ///     photo: DecodedImage,
    ///     texture: Option<TextureHandle>,
    /// }
    /// impl App for Viewer {
    ///     fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
    ///         match event {
    ///             PlatformEvent::GpuRestored => self.texture = ctx.create_texture(&self.photo).ok(),
    ///             PlatformEvent::GpuUnavailable(why) => eprintln!("không vẽ được nữa: {why}"),
    ///             _ => {}
    ///         }
    ///     }
    /// }
    /// ```
    GpuRestored,
    /// Engine đã thôi tự thử tạo lại GPU của cửa sổ, kèm lỗi của lần thử cuối (hoặc lý do mất, nếu GPU mất quá dày). Cửa sổ
    /// còn sống và ứng dụng vẫn nhận sự kiện, nhưng không vẽ được: nên lưu dữ liệu và báo người dùng.
    ///
    /// Chưa chắc là trạng thái cuối: engine thử thêm đúng một lần mỗi khi cửa sổ nhận focus hoặc hiện lại; được thì phát
    /// [`GpuRestored`](PlatformEvent::GpuRestored), hỏng thì không phát gì. Ở headless đây là trạng thái cuối: lần chạy kết thúc
    /// bằng chính lỗi này (xem [`HeadlessRunner`](crate::headless::HeadlessRunner), "Mất GPU"). Do engine sở hữu: không đưa được
    /// vào kịch bản headless.
    GpuUnavailable(Error),
}

impl PlatformEvent {
    /// Dựng sự kiện [`PlatformEvent::Key`] từ ngoài crate (test, kịch bản headless).
    ///
    /// Phím vật lý được ĐOÁN từ `key` theo bố cục US: phím có tên ra phím cùng tên (vd.
    /// `NamedKey::Enter` là `PhysicalKey::Enter`), ký tự ASCII ra phím gõ ra nó có hoặc không Shift
    /// (`"a"` và `"A"` là `KeyA`, `"!"` là `Digit1`), còn lại `PhysicalKey::Unidentified(0)`. Cần
    /// phím vật lý cụ thể (vd. mô phỏng nhả `"1"` sau khi nhấn `"!"`, hay bố cục khác US) thì dùng
    /// [`key_with_physical`](Self::key_with_physical).
    ///
    /// ```
    /// use macon_engine::input::{ButtonState, Key, Modifiers, PhysicalKey};
    /// use macon_engine::platform::PlatformEvent;
    ///
    /// let event = PlatformEvent::key(
    ///     Key::Character("!".into()),
    ///     ButtonState::Pressed,
    ///     false,
    ///     Modifiers::default(),
    /// );
    /// assert!(matches!(event, PlatformEvent::Key { physical: PhysicalKey::Digit1, .. }));
    /// ```
    ///
    /// ```
    /// use macon_engine::input::{ButtonState, Key, Modifiers, NamedKey};
    /// use macon_engine::platform::PlatformEvent;
    ///
    /// let event = PlatformEvent::key(
    ///     Key::Named(NamedKey::Insert),
    ///     ButtonState::Pressed,
    ///     false,
    ///     Modifiers::default(),
    /// );
    /// // Đối chiếu bằng pattern có `..`, không dựng literal đầy đủ (thêm trường sau này vẫn biên dịch).
    /// assert!(matches!(
    ///     event,
    ///     PlatformEvent::Key {
    ///         key: Key::Named(NamedKey::Insert),
    ///         state: ButtonState::Pressed,
    ///         repeat: false,
    ///         ..
    ///     }
    /// ));
    /// ```
    #[must_use]
    pub const fn key(key: Key, state: ButtonState, repeat: bool, modifiers: Modifiers) -> Self {
        let physical = PhysicalKey::guess_from_logical(&key);
        Self::key_with_physical(key, physical, state, repeat, modifiers)
    }

    /// Như [`key`](Self::key) nhưng đặt phím vật lý tường minh.
    ///
    /// ```
    /// use macon_engine::input::{ButtonState, Key, Modifiers, PhysicalKey};
    /// use macon_engine::platform::PlatformEvent;
    ///
    /// // Nhấn Shift+1 ra "!", thả Shift trước, rồi nhả phím 1 ra "1": cùng phím vật lý.
    /// let shift = Modifiers { shift: true, ..Modifiers::default() };
    /// let press = PlatformEvent::key_with_physical(
    ///     Key::Character("!".into()),
    ///     PhysicalKey::Digit1,
    ///     ButtonState::Pressed,
    ///     false,
    ///     shift,
    /// );
    /// let release = PlatformEvent::key_with_physical(
    ///     Key::Character("1".into()),
    ///     PhysicalKey::Digit1,
    ///     ButtonState::Released,
    ///     false,
    ///     Modifiers::default(),
    /// );
    /// let physical = |event: &PlatformEvent| match event {
    ///     PlatformEvent::Key { physical, .. } => Some(*physical),
    ///     _ => None,
    /// };
    /// assert_eq!(physical(&press), physical(&release));
    /// ```
    #[must_use]
    pub const fn key_with_physical(
        key: Key,
        physical: PhysicalKey,
        state: ButtonState,
        repeat: bool,
        modifiers: Modifiers,
    ) -> Self {
        Self::Key {
            key,
            physical,
            state,
            repeat,
            modifiers,
            text: None,
        }
    }

    /// **Experimental.** Builds a [`PlatformEvent::Pinch`] outside the crate, for tests and headless scripts.
    ///
    /// The values are taken as they are. The engine itself only sends a `scale` that is finite and above zero, and 1 at
    /// `Started`.
    ///
    /// ```
    /// use macon_engine::geometry::Point;
    /// use macon_engine::input::PinchPhase;
    /// use macon_engine::platform::PlatformEvent;
    ///
    /// let event = PlatformEvent::pinch(PinchPhase::Moved, Point::new(20.0, 10.0), 1.5);
    /// assert!(matches!(event, PlatformEvent::Pinch { scale: 1.5, .. }));
    /// ```
    #[must_use]
    pub const fn pinch(phase: PinchPhase, center: Point, scale: f32) -> Self {
        Self::Pinch {
            phase,
            center,
            scale,
        }
    }

    /// **Experimental.** Builds a [`PlatformEvent::FilesHovered`] outside the crate, for tests and headless scripts.
    ///
    /// ```
    /// use macon_engine::platform::PlatformEvent;
    ///
    /// let event = PlatformEvent::files_hovered(vec!["map.png".into()]);
    /// assert!(matches!(event, PlatformEvent::FilesHovered { paths, .. } if paths.len() == 1));
    /// ```
    #[must_use]
    pub const fn files_hovered(paths: Vec<PathBuf>) -> Self {
        Self::FilesHovered { paths }
    }

    /// **Experimental.** Builds a [`PlatformEvent::FilesDropped`] outside the crate, for tests and headless scripts.
    ///
    /// ```
    /// use macon_engine::platform::PlatformEvent;
    ///
    /// let event = PlatformEvent::files_dropped(vec!["map.png".into(), "notes.txt".into()]);
    /// assert!(matches!(event, PlatformEvent::FilesDropped { paths, .. } if paths.len() == 2));
    /// ```
    #[must_use]
    pub const fn files_dropped(paths: Vec<PathBuf>) -> Self {
        Self::FilesDropped { paths }
    }

    /// Đặt `text` của sự kiện [`PlatformEvent::Key`] (văn bản mà lần nhấn sinh ra, xem trường đó)
    /// cho sự kiện tổng hợp (test, kịch bản headless). Sự kiện không phải `Key` được trả nguyên.
    ///
    /// Engine chỉ đặt `text` ở lần nhấn, với chuỗi không rỗng, không có ký tự điều khiển và không
    /// phải phím tắt (Ctrl không kèm Alt, Alt không kèm Ctrl trừ trên macOS, hoặc Logo; Ctrl+Alt là
    /// AltGr nên được), và luôn phát
    /// `TextInput` cùng chuỗi ngay sau. Kịch bản headless từ chối `Key` vi phạm phần đầu ngay ở
    /// `InputScript::push` (cùng bộ lọc với đường cửa sổ), và khi chạy từ chối lần nhấn có `text`
    /// mà không có `TextInput(text)` cùng mốc đứng liền sau; người dựng kịch bản bằng tay phải tự
    /// thêm nó (`InputScript::type_text` làm sẵn việc này).
    ///
    /// ```
    /// use macon_engine::input::{ButtonState, Key, Modifiers};
    /// use macon_engine::platform::PlatformEvent;
    ///
    /// let press = PlatformEvent::key(Key::Character("a".into()), ButtonState::Pressed, false, Modifiers::default())
    ///     .with_text("a");
    /// assert!(matches!(&press, PlatformEvent::Key { text: Some(t), .. } if t == "a"));
    ///
    /// // Sự kiện khác giữ nguyên.
    /// assert_eq!(PlatformEvent::PointerLeft.with_text("a"), PlatformEvent::PointerLeft);
    /// ```
    #[must_use]
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        if let Self::Key { text: slot, .. } = &mut self {
            *slot = Some(text.into());
        }
        self
    }
}

/// Ứng dụng nhận sự kiện nền tảng.
pub trait App {
    /// Xử lý một sự kiện; dùng `ctx` để yêu cầu vẽ, xoá màu hoặc thoát.
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context);
}

/// Khi nào vẽ khung mới.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RedrawMode {
    /// Chỉ vẽ khi ứng dụng gọi `request_redraw` hoặc hệ điều hành yêu cầu (mặc định cho UI).
    /// Không có sự kiện thì không vẽ khung nào.
    #[default]
    OnDemand,
    /// Vẽ lại ngay sau mỗi khung (animation, viewport), nhịp theo vsync. Tạm dừng khi cửa sổ bị
    /// che hoặc có kích thước 0, tự tiếp tục khi hiện lại.
    Continuous,
}
