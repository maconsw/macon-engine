//! Danh sách hiệu ứng NỘI BỘ của lớp (WP-BACKDROP 3.1): [`EffectEntry`] gồm mọi [`Effect`] cộng các hiệu ứng chưa công
//! khai, hiện chỉ có [`BackdropFilter`]. Rust không cho một biến thể của enum công khai visibility riêng, nên hiệu ứng
//! chưa vẽ được nằm ở đây tới bước công khai của nó (`gl6`), không nằm trong [`Effect`].
//!
//! Chỉ là dữ liệu: bộ vẽ chưa đọc `BackdropFilter`.

// Tới bk5 chỉ test dựng và đọc.
#![cfg_attr(not(test), allow(dead_code))]

use super::{Effect, EffectKind, clamp_sigma};
use crate::geometry::Color;

/// Trần tạm của `saturation` và `brightness` (Q-K3; chốt sau M-V3).
pub(crate) const MAX_BACKDROP_GAIN: f32 = 4.0;

/// Hệ số của `BackdropFilter` vào `[0, MAX_BACKDROP_GAIN]`; NaN thành 1 (không đổi).
fn clamp_gain(gain: f32) -> f32 {
    if gain.is_nan() {
        1.0
    } else {
        gain.clamp(0.0, MAX_BACKDROP_GAIN)
    }
}

/// Biên độ vào `[0, 1]`; NaN thành 0.
fn clamp_unit(amount: f32) -> f32 {
    if amount.is_nan() {
        0.0
    } else {
        amount.clamp(0.0, 1.0)
    }
}

/// `color` với alpha 1.
fn opaque(color: Color) -> Color {
    Color { a: 1.0, ..color }
}

/// Màu phủ mặc định: trong suốt.
const NO_TINT: Color = Color::new(0.0, 0.0, 0.0, 0.0);

/// Bộ lọc nền của lớp (CSS `backdrop-filter`, ADR 0019 4.4): những gì đã vẽ phía sau lớp, trong hình của lớp, được làm
/// mờ, đổi bão hoà và độ sáng, rồi phủ `tint`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub(crate) struct BackdropFilter {
    /// Độ lệch chuẩn (dp), kẹp như [`super::Blur::sigma`].
    pub sigma: f32,
    /// Hệ số bão hoà, 1 là không đổi; kẹp vào `[0, MAX_BACKDROP_GAIN]`, NaN ⇒ 1.
    pub saturation: f32,
    /// Hệ số độ sáng, 1 là không đổi; kẹp như `saturation`.
    pub brightness: f32,
    /// Màu phủ lên nền đã lọc (sRGB, alpha thẳng). Kênh không hữu hạn bị từ chối lúc đưa vào lớp.
    pub tint: Color,
    /// Biên độ hạt trong `[0, 1]`, NaN ⇒ 0. Chỉ lưu; vẽ ở WP-GLASS.
    pub noise: f32,
    /// Độ sáng viền trong `[0, 1]`, NaN ⇒ 0. Chỉ lưu; vẽ ở WP-GLASS.
    pub highlight: f32,
    /// Màu của phương án lùi. `None`: dẫn xuất từ `tint`; xem [`Self::effective_fallback`].
    pub fallback: Option<Color>,
}

impl BackdropFilter {
    /// Chỉ làm mờ với độ lệch chuẩn `sigma` (dp).
    pub fn new(sigma: f32) -> Self {
        Self {
            sigma,
            saturation: 1.0,
            brightness: 1.0,
            tint: NO_TINT,
            noise: 0.0,
            highlight: 0.0,
            fallback: None,
        }
        .effective()
    }

    /// Tham số như CSS `backdrop-filter: blur(radius)`: σ = `radius`.
    pub fn css(radius: f32) -> Self {
        Self::new(radius)
    }

    /// Đặt hệ số bão hoà.
    #[must_use]
    pub fn with_saturation(mut self, saturation: f32) -> Self {
        self.saturation = saturation;
        self.effective()
    }

    /// Đặt hệ số độ sáng.
    #[must_use]
    pub fn with_brightness(mut self, brightness: f32) -> Self {
        self.brightness = brightness;
        self.effective()
    }

    /// Đặt màu phủ. Không đụng `fallback`: màu lùi dẫn xuất theo `tint` mới, màu lùi đặt riêng giữ nguyên.
    #[must_use]
    pub fn with_tint(mut self, tint: Color) -> Self {
        self.tint = tint;
        self
    }

    /// Đặt riêng màu của phương án lùi, alpha ép về 1. Vẫn là đặt riêng khi `color` bằng màu dẫn xuất hiện tại.
    #[must_use]
    pub fn with_fallback(mut self, color: Color) -> Self {
        self.fallback = Some(color);
        self.effective()
    }

    /// Màu đặc bộ vẽ dùng khi không chạy được backdrop; alpha luôn 1 để không lộ nội dung phía sau.
    pub fn effective_fallback(&self) -> Color {
        opaque(self.fallback.unwrap_or(self.tint))
    }

    /// Bản đã kẹp (dùng ở hàm dựng và lúc lớp lưu: trường gán thẳng được). Màu giữ nguyên trừ alpha của `fallback`.
    fn effective(self) -> Self {
        Self {
            sigma: clamp_sigma(self.sigma),
            saturation: clamp_gain(self.saturation),
            brightness: clamp_gain(self.brightness),
            tint: self.tint,
            noise: clamp_unit(self.noise),
            highlight: clamp_unit(self.highlight),
            fallback: self.fallback.map(opaque),
        }
    }
}

/// Một phần tử của danh sách hiệu ứng lưu trong lớp. Dựng bằng `From`, không gọi tên biến thể: `gl6` dời `Backdrop` vào
/// [`Effect`] mà người gọi không phải sửa.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum EffectEntry {
    /// Hiệu ứng thuộc danh sách công khai.
    Effect(Effect),
    /// Bộ lọc nền.
    Backdrop(BackdropFilter),
}

impl EffectEntry {
    /// Bản đã kẹp, cùng quy tắc với hàm dựng của từng kiểu.
    pub(crate) fn effective(self) -> Self {
        match self {
            Self::Effect(effect) => Self::Effect(effect.effective()),
            Self::Backdrop(filter) => Self::Backdrop(filter.effective()),
        }
    }

    /// Thẻ loại cho [`super::check_chain`].
    pub(crate) fn kind(&self) -> EffectKind {
        match self {
            Self::Effect(effect) => effect.kind(),
            Self::Backdrop(_) => EffectKind::Backdrop,
        }
    }

    /// Mọi kênh màu hữu hạn. Gọi trên bản đã kẹp: alpha của `fallback` khi đó luôn là 1 (Q-K2).
    pub(crate) fn has_finite_color(&self) -> bool {
        match self {
            Self::Effect(effect) => effect.has_finite_color(),
            Self::Backdrop(filter) => std::iter::once(filter.tint)
                .chain(filter.fallback)
                .all(|c| [c.r, c.g, c.b, c.a].iter().all(|v| v.is_finite())),
        }
    }
}

impl From<Effect> for EffectEntry {
    fn from(effect: Effect) -> Self {
        Self::Effect(effect)
    }
}

impl From<BackdropFilter> for EffectEntry {
    fn from(filter: BackdropFilter) -> Self {
        Self::Backdrop(filter)
    }
}

/// Danh sách hiệu ứng đã kẹp và đã kiểm của một lớp, cấp đúng độ dài.
#[derive(Debug)]
pub(crate) struct EffectList {
    /// Đủ mọi phần tử, theo thứ tự áp.
    pub(crate) entries: Box<[EffectEntry]>,
    /// Dãy con [`Effect`] của `entries`, dựng sẵn để `LayerPrimitive::effects` trả được một slice.
    pub(crate) public: Box<[Effect]>,
}

impl EffectList {
    /// Danh sách giữ `entries` theo đúng thứ tự.
    pub(crate) fn new(entries: Vec<EffectEntry>) -> Self {
        let public = entries.iter().filter_map(|entry| match entry {
            EffectEntry::Effect(effect) => Some(*effect),
            EffectEntry::Backdrop(_) => None,
        });
        Self {
            public: public.collect(),
            entries: entries.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::effect::MAX_EFFECT_SIGMA_DP;

    const T1: Color = Color::new(0.2, 0.4, 0.6, 0.5);
    const T2: Color = Color::new(0.9, 0.1, 0.3, 0.12);
    const C: Color = Color::new(0.5, 0.25, 0.75, 0.3);

    /// X1 (phần `BackdropFilter`), Q-K3: hàm dựng kẹp σ như `Blur`, hai hệ số vào `[0, 4]` với NaN ⇒ 1.
    #[test]
    fn backdrop_ctor_clamps() {
        let plain = BackdropFilter::new(3.0);
        assert_eq!(
            [plain.sigma, plain.saturation, plain.brightness],
            [3.0, 1.0, 1.0]
        );
        assert_eq!([plain.noise, plain.highlight], [0.0, 0.0]);
        assert_eq!((plain.tint, plain.fallback), (NO_TINT, None));
        for (raw, want) in [
            (f32::NAN, 0.0),
            (-3.0, 0.0),
            (f32::NEG_INFINITY, 0.0),
            (f32::INFINITY, MAX_EFFECT_SIGMA_DP),
            (64.5, MAX_EFFECT_SIGMA_DP),
            (0.3, 0.3),
        ] {
            assert_eq!(BackdropFilter::new(raw).sigma, want, "new({raw})");
            assert_eq!(BackdropFilter::css(raw), BackdropFilter::new(raw));
        }
        for (raw, want) in [
            (f32::NAN, 1.0),
            (-0.5, 0.0),
            (f32::NEG_INFINITY, 0.0),
            (f32::INFINITY, 4.0),
            (4.5, 4.0),
            (4.0, 4.0),
            (1.8, 1.8),
        ] {
            assert_eq!(plain.with_saturation(raw).saturation, want, "s {raw}");
            assert_eq!(plain.with_brightness(raw).brightness, want, "b {raw}");
        }
    }

    /// X1 "Trạng thái màu lùi" (i)–(iv), và alpha của `with_fallback` ép về 1 (RGB giữ nguyên).
    #[test]
    fn backdrop_fallback_state() {
        let base = BackdropFilter::new(8.0);
        // (i) Dẫn xuất theo `tint` mới.
        assert_eq!(base.fallback, None);
        assert_eq!(base.with_tint(T2).effective_fallback(), opaque(T2));
        // (ii) Đặt riêng thì `with_tint` không đổi.
        let own = base.with_fallback(C).with_tint(T2);
        assert_eq!(own.effective_fallback(), opaque(C));
        // (iii) Đặt riêng bằng đúng màu dẫn xuất vẫn là đặt riêng.
        let f0 = base.with_tint(T1).effective_fallback();
        let x = base.with_tint(T1).with_fallback(f0);
        assert_eq!(x.fallback, Some(f0));
        assert_ne!(x, base.with_tint(T1));
        assert_eq!(x.with_tint(T2).effective_fallback(), f0);
        // (iv) Gán thẳng `tint`.
        let mut direct = base.with_tint(T1);
        direct.tint = T2;
        assert_eq!(direct.effective_fallback(), opaque(T2));
        for alpha in [0.0, 0.3, f32::NAN, 1.0] {
            let c = Color::new(C.r, C.g, C.b, alpha);
            assert_eq!(base.with_fallback(c).fallback, Some(opaque(C)), "{alpha}");
            let mut assigned = base;
            assigned.fallback = Some(c);
            assert_eq!(assigned.effective_fallback(), opaque(C), "gán {alpha}");
        }
    }
}
