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
    /// Chiều rộng tối đa trước khi xuống dòng (dp); `None` là không xuống dòng.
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

    /// Đặt chiều rộng tối đa (dp).
    #[must_use]
    pub const fn wrapped(mut self, max_width: f32) -> Self {
        self.max_width = Some(max_width);
        self
    }

    /// Đặt họ font.
    #[must_use]
    pub const fn family(mut self, family: FontFamily) -> Self {
        self.family = family;
        self
    }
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
