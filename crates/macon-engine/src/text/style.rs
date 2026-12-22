//! Kiểu chữ và quy đổi cỡ chữ (dp).

use super::FontFamily;

/// Hệ số chiều cao dòng so với cỡ chữ.
const LINE_HEIGHT_FACTOR: f32 = 1.25;

/// Kiểu chữ.
///
/// Hướng đoạn (BiDi) luôn là `Auto` (ký tự mạnh đầu tiên quyết định): hướng `Ltr`/`Rtl` tường minh
/// CHƯA hỗ trợ (cosmic-text 0.19 gọi `BidiInfo::new(line, None)`, không cho đặt mức đoạn; không dùng
/// hack chèn LRM/RLM). Xem `docs/research/e6b-text.md`.
#[derive(Debug, Clone, Copy, PartialEq)]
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
}

impl TextStyle {
    /// Sans-serif cỡ `size` dp, không xuống dòng.
    pub const fn new(size: f32) -> Self {
        Self {
            size,
            family: FontFamily::SansSerif,
            max_width: None,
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
/// Kiểu của engine, không lộ kiểu của `fontdb`. CHƯA nối vào [`TextStyle`]: `TextStyle` chưa có
/// trường độ đậm và dàn chữ chưa dùng giá trị này (sẽ nối ở bước phá API của chuỗi E-TXT3+,
/// ADR 0016, QĐ-10).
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
/// CHƯA nối vào [`TextStyle`] (xem [`FontWeight`]; ADR 0016, QĐ-11). `#[non_exhaustive]`: ngoài
/// crate, `match` phải có nhánh `_`.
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

/// Cỡ chữ tối đa (dp). Kẹp theo dp TRƯỚC khi nhân scale để `measure` (scale 1) và vẽ (mọi scale)
/// luôn khớp nhau; ở scale 8 glyph vẫn vừa trong atlas 2048 px.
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
