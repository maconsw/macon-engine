//! Lớp (`Primitive::Layer`, WP-LAYER, ADR 0019 QĐ-3): một nhóm lệnh vẽ vào target tạm rồi ghép một lần với opacity
//! nhóm và hình tuỳ chọn. Bước b2 (`changes/WP-LAYER.md` 3.3) chỉ có mô hình dữ liệu: độ sâu lớp
//! (`MAX_LAYER_DEPTH`, `DisplayList::layer_depth`), số lớp (`DisplayList::layer_count`) và các nhánh `Layer` của
//! display list. Từ b4 bộ vẽ vẽ lớp một tầng (`gpu/draw/layer.rs`, bảng D-L): target tạm và ghép không hình, làm phẳng,
//! cull, phương án lùi; lớp lồng, viewport trong lớp và hình (mặt nạ) ở b5, b6.
//!
//! # Chưa công khai (quyết định PM 2026-12-20)
//! `LayerPrimitive`, `LayerShape`, `CacheHint` khai báo `pub` trong module `pub(crate)` này và KHÔNG được xuất lại
//! (không ở `display_list`, không ở `lib.rs`). Biến thể công khai `Primitive::Layer` (`#[doc(hidden)]`) phải mang một
//! kiểu `pub` để khỏi lỗi `private_interfaces`/E0446 khi `-D warnings`; nhưng ngoài crate không gọi được tên kiểu, mọi
//! hàm dựng và hàm đọc là `pub(crate)`, và `LayerPrimitive` không có `Default` hay `From`, nên ngoài crate không dựng
//! được lớp và không có đường công khai nào tới một lớp. Xuất lại, đổi các hàm sang `pub` và tài liệu công khai
//! (`SDK.md`, `RELEASE_NOTES.md`) làm một đợt ở cuối b8, khi mọi tổ hợp ứng dụng dựng được đã vẽ được và có test (3.1).
//! `Effect`, `with_effects`, `effects()` (WP-BLUR bl3, Q-L3) cũng `pub(crate)`: từ bl5 bộ vẽ đọc danh sách hiệu ứng và vẽ
//! chuỗi chỉ có `Blur` trên lớp không hình; chuỗi có `DropShadow` và lớp có hình còn vẽ như không hiệu ứng (bl6). Công khai
//! ở bl9.

// Chỉ test dựng lớp (chưa công khai tới b8); bộ vẽ chỉ đọc lớp, nên hàm dựng không có người gọi ngoài test.
#![cfg_attr(not(test), allow(dead_code))]

use std::sync::Arc;

use super::{ClipDepths, DisplayList, Primitive, SegmentKey};
use crate::error::Error;
use crate::geometry::Rect;
use crate::graphics::effect::{BackdropFilter, Effect, EffectEntry, EffectList, collect_chain};

#[cfg(test)]
mod effect_tests;

/// Số lớp lồng tối đa trên một đường từ gốc list tới lá (ADR 0019 QĐ-3, đề xuất Q17; chốt ở WP-LAYER). Độ sâu lớp đi
/// xuyên `Clip`, `Segment` và `Viewport` (viewport không đặt lại, Q24). `LayerPrimitive::new` từ chối lớp làm vượt trần.
pub(crate) const MAX_LAYER_DEPTH: usize = 8;

/// Hình của một lớp: nội dung bị cắt theo hình (mặt nạ SDF, từ b5). `#[non_exhaustive]`: sẽ thêm hình khác.
/// Không `Copy`: hình path sẽ giữ `Arc` (#243).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum LayerShape {
    /// Hình chữ nhật bo góc (dp). Dựng bằng `LayerShape::rounded_rect`.
    #[non_exhaustive]
    RoundedRect {
        /// Hình chữ nhật, hữu hạn, rộng và cao dương.
        rect: Rect,
        /// Bán kính góc đã kẹp vào `[0, min(rộng, cao) / 2]`.
        radius: f32,
    },
}

impl LayerShape {
    /// Hình chữ nhật bo góc. Lỗi `Error::InvalidEffect` khi `rect` không hữu hạn hoặc rộng/cao `<= 0`. Bán kính NaN
    /// thành 0, rồi kẹp vào `[0, min(rộng, cao) / 2]` (vô cực dương thành nửa cạnh ngắn).
    pub(crate) fn rounded_rect(rect: Rect, radius: f32) -> Result<Self, Error> {
        let (w, h) = (rect.size.width, rect.size.height);
        let finite = [rect.origin.x, rect.origin.y, w, h]
            .iter()
            .all(|v| v.is_finite());
        if !finite || w <= 0.0 || h <= 0.0 {
            return Err(Error::InvalidEffect(format!(
                "layer shape {rect:?} must be finite with positive width and height"
            )));
        }
        let radius = if radius.is_nan() {
            0.0
        } else {
            radius.clamp(0.0, w.min(h) / 2.0)
        };
        Ok(Self::RoundedRect { rect, radius })
    }
}

/// Gợi ý giữ kết quả của lớp qua khung (WP-FXCACHE). WP-LAYER chỉ lưu, không dùng.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum CacheHint {
    /// Không gợi ý.
    #[default]
    None,
    /// Giữ kết quả theo khoá (định danh do lớp UI cấp, như `SegmentKey`).
    Retain(SegmentKey),
}

/// Một lớp: nội dung (`Arc`, dùng lại giữa các khung như segment), hình tuỳ chọn, opacity nhóm và gợi ý cache.
///
/// Dựng bằng `LayerPrimitive::new`: lớp làm vượt `MAX_LAYER_DEPTH` bị từ chối ngay, nên `DisplayList` không chứa
/// lớp sai. Lớp là một tầng lồng (tính chung với segment, nhóm clip, viewport ở `MAX_SEGMENT_DEPTH`); clip bên trong
/// lớp tính độ sâu clip như clip đặt tại chỗ (`MAX_CLIP_DEPTH` đi xuyên lớp).
///
/// `==`: tham số bằng nhau và cùng con trỏ `Arc` nội dung hoặc nội dung bằng nhau (như `SegmentPrimitive`).
#[derive(Debug, Clone)]
pub struct LayerPrimitive {
    /// Nội dung; chỉ `limit_content` của display list sửa (qua `Arc::make_mut`) khi kẹp độ sâu.
    pub(super) content: Arc<DisplayList>,
    shape: Option<LayerShape>,
    /// Opacity nhóm, đã kẹp vào `[0, 1]`.
    opacity: f32,
    cache_hint: CacheHint,
    /// Độ sâu lớp của chính lớp này: 1 cộng `content.layer_depth`, luôn `<= MAX_LAYER_DEPTH`; tính lại khi kẹp nội dung.
    pub(super) depth: usize,
    /// Độ sâu clip lớn nhất của `content` (như `SegmentPrimitive::clip_depths`); tính lại khi kẹp nội dung.
    pub(super) clip_depths: ClipDepths,
    /// Danh sách hiệu ứng đã kẹp và đã kiểm (`with_effect_entries`); `None` là rỗng. `Arc` để `clone` rẻ và `Primitive`
    /// không lớn thêm.
    effects: Option<Arc<EffectList>>,
}

impl DisplayList {
    /// Thêm lớp `layer` (WP-LAYER b4, nội bộ tới đợt công khai b8): đúng `push(Primitive::Layer(layer))`, nên độ sâu
    /// chung, độ sâu lớp và số lớp cập nhật như mọi lệnh lồng (3.3).
    pub(crate) fn push_layer(&mut self, layer: LayerPrimitive) {
        self.push(Primitive::Layer(layer));
    }
}

impl LayerPrimitive {
    /// Lớp bao `content` (một `DisplayList` hoặc một `Arc<DisplayList>` dùng lại), không hình, opacity 1, không gợi ý.
    ///
    /// Lỗi `Error::InvalidEffect` khi `content.layer_depth() + 1 > MAX_LAYER_DEPTH` (độ sâu lớp đi xuyên `Clip`,
    /// `Segment`, `Viewport`); không panic, không đổi gì.
    pub(crate) fn new(content: impl Into<Arc<DisplayList>>) -> Result<Self, Error> {
        let content = content.into();
        let depth = 1 + content.layer_depth();
        if depth > MAX_LAYER_DEPTH {
            return Err(Error::InvalidEffect(format!(
                "layer depth {depth} exceeds the limit of {MAX_LAYER_DEPTH}"
            )));
        }
        Ok(Self {
            clip_depths: content.clip_depths(),
            content,
            shape: None,
            opacity: 1.0,
            cache_hint: CacheHint::None,
            depth,
            effects: None,
        })
    }

    /// Đặt hình (thay hình cũ).
    #[must_use]
    pub(crate) fn with_shape(mut self, shape: LayerShape) -> Self {
        self.shape = Some(shape);
        self
    }

    /// Đặt opacity nhóm: kẹp vào `[0, 1]`, NaN thành 0 (âm và vô cực âm thành 0, vô cực dương thành 1).
    #[must_use]
    pub(crate) fn with_opacity(mut self, opacity: f32) -> Self {
        self.opacity = if opacity.is_nan() {
            0.0
        } else {
            opacity.clamp(0.0, 1.0)
        };
        self
    }

    /// Đặt gợi ý cache.
    #[must_use]
    pub(crate) fn with_cache_hint(mut self, hint: CacheHint) -> Self {
        self.cache_hint = hint;
        self
    }

    /// Đặt danh sách hiệu ứng, áp theo thứ tự (thay danh sách cũ; rỗng thì bỏ hết): `with_effect_entries` cho danh sách
    /// chỉ gồm `Effect`.
    pub(crate) fn with_effects(
        self,
        effects: impl IntoIterator<Item = Effect>,
    ) -> Result<Self, Error> {
        self.with_effect_entries(effects.into_iter().map(EffectEntry::from))
    }

    /// Đặt danh sách hiệu ứng, kể cả loại chưa công khai; cửa duy nhất vào danh sách. Lưu bản đã kẹp
    /// (`EffectEntry::effective`), nên mọi số trong `effect_entries()` hữu hạn và `==` của lớp ổn định (I-B14, I-K15).
    ///
    /// Lỗi `Error::InvalidEffect` khi danh sách trái luật của `check_chain` (hơn `MAX_EFFECTS_PER_LAYER` bộ lọc, hai
    /// `Backdrop`, `Backdrop` khi lớp chưa có hình) hoặc có kênh màu không hữu hạn (`EffectEntry::has_finite_color`).
    pub(crate) fn with_effect_entries(
        mut self,
        entries: impl IntoIterator<Item = EffectEntry>,
    ) -> Result<Self, Error> {
        let entries = entries.into_iter().map(EffectEntry::effective);
        let entries = collect_chain(entries, EffectEntry::kind, self.shape.is_some())
            .map_err(|reason| Error::InvalidEffect(format!("layer effects: {reason}")))?;
        if let Some(bad) = entries.iter().find(|e| !e.has_finite_color()) {
            return Err(Error::InvalidEffect(format!(
                "layer effect color must be finite: {bad:?}"
            )));
        }
        self.effects = (!entries.is_empty()).then(|| Arc::new(EffectList::new(entries)));
        Ok(self)
    }

    /// Các phần tử `Effect` của danh sách, đã kẹp, theo thứ tự áp (I-K18). Thiếu loại chưa công khai: mã trong crate cần
    /// cả danh sách thì đọc `effect_entries()`.
    pub(crate) fn effects(&self) -> &[Effect] {
        self.effects.as_ref().map_or(&[], |list| &list.public)
    }

    /// Cả danh sách hiệu ứng, đã kẹp, theo thứ tự áp.
    pub(crate) fn effect_entries(&self) -> &[EffectEntry] {
        self.effects.as_ref().map_or(&[], |list| &list.entries)
    }

    /// Bộ lọc nền của lớp, nếu có (nhiều nhất một, `check_chain`).
    pub(crate) fn backdrop(&self) -> Option<&BackdropFilter> {
        self.effect_entries().iter().find_map(|entry| match entry {
            EffectEntry::Backdrop(filter) => Some(filter),
            EffectEntry::Effect(_) | EffectEntry::ColorMatrix(_) | EffectEntry::Noise(_) => None,
        })
    }

    /// Nội dung.
    pub(crate) fn content(&self) -> &Arc<DisplayList> {
        &self.content
    }

    /// Hình, nếu có.
    pub(crate) fn shape(&self) -> Option<&LayerShape> {
        self.shape.as_ref()
    }

    /// Opacity nhóm, trong `[0, 1]`.
    pub(crate) fn opacity(&self) -> f32 {
        self.opacity
    }

    /// Gợi ý cache.
    pub(crate) fn cache_hint(&self) -> CacheHint {
        self.cache_hint
    }

    /// Mọi tham số trừ nội dung bằng nhau (dùng cho `==` của lớp và của display list).
    pub(super) fn same_parameters(&self, other: &Self) -> bool {
        self.shape == other.shape
            && self.opacity == other.opacity
            && self.cache_hint == other.cache_hint
            && self.effect_entries() == other.effect_entries()
    }
}

impl PartialEq for LayerPrimitive {
    fn eq(&self, other: &Self) -> bool {
        self.same_parameters(other)
            && (Arc::ptr_eq(&self.content, &other.content) || self.content == other.content)
    }
}
