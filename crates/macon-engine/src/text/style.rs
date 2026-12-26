//! Kiểu chữ và quy đổi cỡ chữ (dp).

use super::FontFamily;

/// Hệ số chiều cao dòng so với cỡ chữ.
const LINE_HEIGHT_FACTOR: f32 = 1.25;

/// Kiểu chữ.
///
/// Hướng đoạn (BiDi) luôn là `Auto` (ký tự mạnh đầu tiên quyết định): hướng `Ltr`/`Rtl` tường minh
/// CHƯA hỗ trợ (cosmic-text 0.19 gọi `BidiInfo::new(line, None)`, không cho đặt mức đoạn; không dùng
/// hack chèn LRM/RLM). Xem `docs/research/e6b-text.md`.
///
/// `#[non_exhaustive]`: ngoài crate dựng bằng [`TextStyle::new`] và `with_*`, không dùng struct literal.
///
/// ```compile_fail,E0639
/// use macon_engine::text::{FontFamily, FontStyle, FontWeight, TextAlign, TextStyle};
///
/// let _ = TextStyle {
///     size: 16.0,
///     family: FontFamily::SansSerif,
///     max_width: None,
///     weight: FontWeight::BOLD,
///     style: FontStyle::Normal,
///     align: TextAlign::Start,
/// };
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct TextStyle {
    /// Cỡ chữ (dp). Không hợp lệ (NaN, vô cực, ≤ 0) thì không vẽ chữ; lớn hơn `MAX_FONT_DP` bị kẹp
    /// ở đó (cả `measure` lẫn vẽ).
    pub size: f32,
    /// Họ font.
    pub family: FontFamily,
    /// Chiều rộng tối đa trước khi xuống dòng (dp); `None` là không xuống dòng. Đặt đúng bằng bề
    /// rộng mà `measure` trả về thì không làm rớt dòng, ở mọi scale: giới hạn được nới 1/16384 để bù
    /// sai số làm tròn, nên một dòng có thể dài hơn `max_width` tối đa chừng đó. Giá trị âm, NaN
    /// hoặc trên 1.000.000 dp được coi như `None`.
    pub max_width: Option<f32>,
    /// Experimental: độ đậm; mặc định [`FontWeight::NORMAL`]. Cách chọn face: xem [`FontWeight`].
    pub weight: FontWeight,
    /// Experimental: kiểu nghiêng; mặc định [`FontStyle::Normal`]. Cách chọn face: xem [`FontStyle`].
    pub style: FontStyle,
    /// Experimental: horizontal alignment of every line; defaults to [`TextAlign::Start`]. See
    /// [`TextAlign`].
    pub align: TextAlign,
}

impl TextStyle {
    /// Sans-serif cỡ `size` dp, không xuống dòng.
    pub const fn new(size: f32) -> Self {
        Self {
            size,
            family: FontFamily::SansSerif,
            max_width: None,
            weight: FontWeight::NORMAL,
            style: FontStyle::Normal,
            align: TextAlign::Start,
        }
    }

    /// Đặt chiều rộng tối đa (dp) trước khi xuống dòng.
    #[must_use]
    pub const fn with_max_width(mut self, max_width: f32) -> Self {
        self.max_width = Some(max_width);
        self
    }

    /// Đặt họ font.
    #[must_use]
    pub const fn with_family(mut self, family: FontFamily) -> Self {
        self.family = family;
        self
    }

    /// Experimental: đặt độ đậm (xem [`FontWeight`]).
    #[must_use]
    pub const fn with_weight(mut self, weight: FontWeight) -> Self {
        self.weight = weight;
        self
    }

    /// Experimental: đặt kiểu nghiêng (xem [`FontStyle`]).
    #[must_use]
    pub const fn with_style(mut self, style: FontStyle) -> Self {
        self.style = style;
        self
    }

    /// Experimental: sets the horizontal alignment of the whole text (see [`TextAlign`]).
    #[must_use]
    pub const fn with_align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    /// Đặt chiều rộng tối đa (dp). Tên cũ của [`TextStyle::with_max_width`]: còn dùng được, sẽ bị
    /// đánh dấu `#[deprecated]` ở bước phá API của chuỗi E-TXT3+ (ADR 0016, QĐ-12).
    #[must_use]
    pub const fn wrapped(self, max_width: f32) -> Self {
        self.with_max_width(max_width)
    }

    /// Đặt họ font. Tên cũ của [`TextStyle::with_family`]: còn dùng được, sẽ bị đánh dấu
    /// `#[deprecated]` ở bước phá API của chuỗi E-TXT3+ (ADR 0016, QĐ-12).
    #[must_use]
    pub const fn family(self, family: FontFamily) -> Self {
        self.with_family(family)
    }
}

/// Độ đậm của chữ theo thang OpenType `wght` (1..=1000; 400 là thường, 700 là đậm).
///
/// Kiểu của engine, không lộ kiểu của `fontdb`. Dùng ở [`TextStyle::weight`] và
/// [`Span::weight`](super::Span::weight) (ADR 0016, QĐ-10).
///
/// Chọn face, trong CÙNG họ font mà kiểu yêu cầu:
/// - `NORMAL` là "không đổi": dùng face mà [`FontFamily`] đã chọn, kể cả khi face đó tự nó đậm (vd.
///   `Font(id)` của một tệp Bold).
/// - Giá trị khác: face có độ đậm đó; không có thì face gần nhất theo quy tắc của CSS (trên 500 tìm
///   phía đậm hơn trước, dưới 400 tìm phía mảnh hơn trước). Font biến thiên có trục `wght` thì dùng
///   đúng giá trị, kẹp vào khoảng của trục.
/// - KHÔNG có đậm giả: họ chỉ có Regular thì chữ đậm vẽ y như Regular, không báo lỗi, kể cả ở
///   `FontMode::Strict`, và không đếm là glyph dự phòng.
/// - Ký tự mà face đó không có lấy từ font dự phòng theo đúng thứ tự như chữ thường; họ dự phòng có
///   face đậm thì dùng face đậm của nó.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FontWeight(u16);

impl FontWeight {
    /// Giá trị nhỏ nhất hợp lệ.
    const MIN: u16 = 1;
    /// Giá trị lớn nhất hợp lệ.
    const MAX: u16 = 1000;

    /// Mảnh (100).
    pub const THIN: Self = Self(100);
    /// Rất nhẹ (200).
    pub const EXTRA_LIGHT: Self = Self(200);
    /// Nhẹ (300).
    pub const LIGHT: Self = Self(300);
    /// Thường (400).
    pub const NORMAL: Self = Self(400);
    /// Vừa (500).
    pub const MEDIUM: Self = Self(500);
    /// Bán đậm (600).
    pub const SEMIBOLD: Self = Self(600);
    /// Đậm (700).
    pub const BOLD: Self = Self(700);
    /// Rất đậm (800).
    pub const EXTRA_BOLD: Self = Self(800);
    /// Đen (900).
    pub const BLACK: Self = Self(900);

    /// Độ đậm `value`, kẹp vào 1..=1000.
    pub const fn new(value: u16) -> Self {
        if value < Self::MIN {
            Self(Self::MIN)
        } else if value > Self::MAX {
            Self(Self::MAX)
        } else {
            Self(value)
        }
    }

    /// Giá trị số (1..=1000).
    pub const fn value(self) -> u16 {
        self.0
    }
}

/// Kiểu nghiêng của chữ.
///
/// Dùng ở [`TextStyle::style`] và [`Span::style`](super::Span::style) (ADR 0016, QĐ-11). `Normal` là
/// "không đổi": dùng face mà [`FontFamily`] đã chọn. `Italic` và `Oblique` chọn face nghiêng trong cùng
/// họ (loại này không có thì lấy loại kia); họ không có face nghiêng thì face thẳng được xiên 14° khi
/// vẽ (nghiêng giả: số đo, con trỏ và vùng chọn không đổi).
///
/// `#[non_exhaustive]`: ngoài crate, `match` phải có nhánh `_`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum FontStyle {
    /// Thẳng.
    #[default]
    Normal,
    /// Nghiêng theo face nghiêng của họ font.
    Italic,
    /// Nghiêng cơ học (xiên) của face thẳng.
    Oblique,
}

/// Experimental: horizontal alignment of text, set with [`TextStyle::with_align`]. It applies to the
/// whole text, not to a span.
///
/// The direction of a line is the direction of the hard line it belongs to: the first character with
/// a strong direction decides it, and every soft-wrapped part keeps it.
///
/// | Value | Left-to-right line | Right-to-left line |
/// |---|---|---|
/// | `Start` (default) | left | right |
/// | `Left` | left | left |
/// | `Center` | center | center |
/// | `Right` | right | right |
/// | `End` | right | left |
///
/// - **Alignment box:** [`TextStyle::max_width`] when it is set and valid, otherwise the longest line
///   of the whole text.
/// - **Measuring does not change:** [`TextLayout::size`](super::TextLayout::size), `measure`, the line
///   breaks and the height are the same for every value. With `max_width`, aligned text can therefore
///   lie outside `0..size().width`: reserve `max_width`.
/// - **A line wider than the box** is not moved: a left-to-right line keeps to the left edge and a
///   right-to-left line keeps to the right edge, for every value.
/// - **Trailing spaces** before a hard break or the end of the text count as part of the line, as they
///   do in `measure`, so `Right` puts the last space at the edge, not the last letter. The space at
///   which a line wraps does not count; further spaces there count as far as they fit.
/// - **An empty line** has no direction and is treated as left-to-right. Its caret is at the left edge
///   for `Start` and `Left`, in the middle for `Center`, at the right edge for `Right` and `End`.
///
/// `#[non_exhaustive]`: outside this crate, `match` needs a `_` arm.
///
/// ```
/// use macon_engine::text::{TextAlign, TextStyle};
///
/// let style = TextStyle::new(16.0)
///     .with_max_width(200.0)
///     .with_align(TextAlign::Center);
/// assert_eq!(style.align, TextAlign::Center);
/// assert_eq!(TextStyle::new(16.0).align, TextAlign::Start);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum TextAlign {
    /// The edge where reading starts: left for left-to-right lines, right for right-to-left lines.
    #[default]
    Start,
    /// The left edge, whatever the direction.
    Left,
    /// The middle.
    Center,
    /// The right edge, whatever the direction.
    Right,
    /// The edge where reading ends: right for left-to-right lines, left for right-to-left lines.
    End,
}

/// Cỡ chữ tối đa (dp). Kẹp theo dp TRƯỚC khi nhân scale để `measure` (scale 1) và vẽ (mọi scale)
/// luôn khớp nhau. Ở scale 8, glyph rộng và cao không quá 1 em vẫn vừa atlas mặt nạ 2048 px. Glyph lớn hơn atlas của nó (rộng
/// nhiều em, scale lớn hơn, hay glyph màu quá 1024 px) không được vẽ và được đếm ở `Diagnostics::glyphs_unsupported`.
pub const MAX_FONT_DP: f32 = 256.0;

/// Cỡ chữ (dp) thực sự dùng: `None` nếu không hợp lệ (NaN, vô cực, ≤ 0), ngược lại kẹp ở
/// `MAX_FONT_DP`.
pub(super) fn effective_size(size: f32) -> Option<f32> {
    (size.is_finite() && size > 0.0).then(|| size.min(MAX_FONT_DP))
}

pub(super) fn line_height(size: f32) -> f32 {
    size * LINE_HEIGHT_FACTOR
}

/// `max_width` lớn nhất còn có nghĩa (dp). Trên mức này coi như không giới hạn: chữ RTL neo theo mép
/// phải, nên giá trị cực lớn làm tràn toạ độ glyph (`i32`).
const MAX_WRAP_DP: f32 = 1_000_000.0;

/// Phần nới tương đối của giới hạn xuống dòng. cosmic-text cộng dồn bề rộng bằng `f32` ở cỡ đã nhân
/// scale, nên tổng ở scale lẻ lệch vài ulp so với `scale` nhân tổng ở scale 1. 2^-14 lớn hơn sai số
/// tích luỹ của dòng cỡ một nghìn glyph mà vẫn dưới 1/16 px trên dòng rộng 1000 px.
const WRAP_SLACK: f32 = 1.0 / 16384.0;

/// Giới hạn xuống dòng (dp) thực sự dùng: `None` nếu không giới hạn (âm, NaN, quá lớn). Phần nới áp ở
/// mọi scale, kể cả scale 1, để `measure` và vẽ ngắt dòng như nhau.
pub(super) fn wrap_limit(max_width: f32) -> Option<f32> {
    (0.0..=MAX_WRAP_DP)
        .contains(&max_width)
        .then_some(max_width * (1.0 + WRAP_SLACK))
}
