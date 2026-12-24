//! Danh sách hiệu ứng NỘI BỘ của lớp (WP-BACKDROP 3.1): [`EffectEntry`] gồm mọi [`Effect`] cộng các hiệu ứng chưa công
//! khai: [`BackdropFilter`], [`ColorMatrix`] và [`Noise`]. Rust không cho một biến thể của enum công khai visibility riêng,
//! nên hiệu ứng chưa vẽ được nằm ở đây tới bước công khai của nó (`gl6`), không nằm trong [`Effect`].
//!
//! Chỉ là dữ liệu: bộ vẽ chưa đọc ba hiệu ứng này.

// Tới bk5 chỉ test dựng và đọc.
#![cfg_attr(not(test), allow(dead_code))]

use super::color_matrix::ColorMatrix;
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
pub(super) fn clamp_unit(amount: f32) -> f32 {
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

    /// Vật liệu kính phủ `tint` (ADR 0019 4.4). Không gồm bóng ngoài. Các số có thể đổi giữa các bản 0.x (Q-G4: chủ dự án
    /// chốt khi xem ảnh); cần hình ổn định thì đặt từng tham số.
    pub fn glass(tint: Color) -> Self {
        Self::new(20.0)
            .with_saturation(1.8)
            .with_tint(tint)
            .with_noise(0.03)
            .with_highlight(0.35)
    }

    /// Đặt biên độ hạt.
    #[must_use]
    pub fn with_noise(mut self, amount: f32) -> Self {
        self.noise = amount;
        self.effective()
    }

    /// Đặt độ sáng viền.
    #[must_use]
    pub fn with_highlight(mut self, amount: f32) -> Self {
        self.highlight = amount;
        self.effective()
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

/// Hạt đơn sắc cộng vào nội dung của lớp theo alpha, alpha không đổi (ADR 0019 QĐ-6). Mẫu hạt neo theo góc lớp và chỉ
/// phụ thuộc `seed`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub(crate) struct Noise {
    /// Biên độ, tuyến tính, trong `[0, 1]`; NaN ⇒ 0.
    pub amount: f32,
    /// Hạt giống của mẫu.
    pub seed: u32,
}

impl Noise {
    /// Hạt biên độ `amount`, `seed` 0.
    pub fn new(amount: f32) -> Self {
        Self { amount, seed: 0 }.effective()
    }

    /// Đặt hạt giống.
    #[must_use]
    pub fn with_seed(mut self, seed: u32) -> Self {
        self.seed = seed;
        self
    }

    /// Bản đã kẹp, như [`BackdropFilter::effective`].
    fn effective(self) -> Self {
        Self {
            amount: clamp_unit(self.amount),
            seed: self.seed,
        }
    }
}

/// Một phần tử của danh sách hiệu ứng lưu trong lớp. Dựng bằng `From`, không gọi tên biến thể: `gl6` dời các loại
/// chưa công khai vào [`Effect`] mà người gọi không phải sửa.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum EffectEntry {
    /// Hiệu ứng thuộc danh sách công khai.
    Effect(Effect),
    /// Bộ lọc nền.
    Backdrop(BackdropFilter),
    /// Ma trận màu trên nội dung.
    ColorMatrix(ColorMatrix),
    /// Hạt trên nội dung.
    Noise(Noise),
}

impl EffectEntry {
    /// Bản đã kẹp, cùng quy tắc với hàm dựng của từng kiểu.
    pub(crate) fn effective(self) -> Self {
        match self {
            Self::Effect(effect) => Self::Effect(effect.effective()),
            Self::Backdrop(filter) => Self::Backdrop(filter.effective()),
            Self::ColorMatrix(matrix) => Self::ColorMatrix(matrix.effective()),
            Self::Noise(noise) => Self::Noise(noise.effective()),
        }
    }

    /// Thẻ loại cho [`super::check_chain`].
    pub(crate) fn kind(&self) -> EffectKind {
        match self {
            Self::Effect(effect) => effect.kind(),
            Self::Backdrop(_) => EffectKind::Backdrop,
            Self::ColorMatrix(_) => EffectKind::ColorMatrix,
            Self::Noise(_) => EffectKind::Noise,
        }
    }

    /// Mọi kênh màu hữu hạn. Gọi trên bản đã kẹp: alpha của `fallback` khi đó luôn là 1 (Q-K2).
    pub(crate) fn has_finite_color(&self) -> bool {
        match self {
            Self::Effect(effect) => effect.has_finite_color(),
            Self::Backdrop(filter) => std::iter::once(filter.tint)
                .chain(filter.fallback)
                .all(|c| [c.r, c.g, c.b, c.a].iter().all(|v| v.is_finite())),
            Self::ColorMatrix(_) | Self::Noise(_) => true,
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

impl From<ColorMatrix> for EffectEntry {
    fn from(matrix: ColorMatrix) -> Self {
        Self::ColorMatrix(matrix)
    }
}

impl From<Noise> for EffectEntry {
    fn from(noise: Noise) -> Self {
        Self::Noise(noise)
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
            EffectEntry::Backdrop(_) | EffectEntry::ColorMatrix(_) | EffectEntry::Noise(_) => None,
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

    /// Biên độ hạt và viền: NaN thành 0, kẹp `[0, 1]`, ở mọi cửa vào; `seed` giữ nguyên.
    #[test]
    fn noise_ctor_clamps() {
        let base = BackdropFilter::new(8.0);
        for (raw, want) in [
            (f32::NAN, 0.0),
            (-1.0, 0.0),
            (f32::NEG_INFINITY, 0.0),
            (f32::INFINITY, 1.0),
            (2.0, 1.0),
            (0.03, 0.03),
        ] {
            assert_eq!(
                Noise::new(raw),
                Noise {
                    amount: want,
                    seed: 0
                },
                "{raw}"
            );
            let noise = Noise::new(0.5).with_seed(7);
            assert_eq!(noise.seed, 7);
            let mut direct = noise;
            direct.amount = raw;
            let stored = EffectEntry::from(direct).effective();
            assert_eq!(
                stored,
                EffectEntry::Noise(Noise {
                    amount: want,
                    seed: 7
                })
            );
            assert_eq!(stored.kind(), EffectKind::Noise);
            assert_eq!(base.with_noise(raw).noise, want, "hạt {raw}");
            assert_eq!(base.with_highlight(raw).highlight, want, "viền {raw}");
        }
        assert_eq!(base.with_noise(0.5).highlight, 0.0);
        assert_eq!(base.with_highlight(0.5).noise, 0.0);
    }

    /// Số của preset (ADR 0019 4.4, Q-G4); mọi thứ khác như `new`.
    #[test]
    fn glass_preset_values() {
        let g = BackdropFilter::glass(T2);
        assert_eq!([g.sigma, g.saturation, g.brightness], [20.0, 1.8, 1.0]);
        assert_eq!([g.noise, g.highlight], [0.03, 0.35]);
        assert_eq!((g.tint, g.fallback), (T2, None));
    }

    /// X1 (i) cho `glass`: màu lùi theo `tint` đặt sau.
    #[test]
    fn glass_fallback_follows_tint() {
        let g = BackdropFilter::glass(T1);
        assert_eq!(g.effective_fallback(), opaque(T1));
        assert_eq!(g.with_tint(T2).effective_fallback(), opaque(T2));
        assert_eq!(g.with_tint(T2), BackdropFilter::glass(T2));
    }
}
