//! Clip bo góc, phần CPU (WP-CLIP c1): số học của hình ở pixel ([`clip_px`]), luật thu scissor và bỏ hình thừa
//! ([`ClipSet`]), bản ghi clip của một lớp ([`ClipRecords`]) và giới hạn buffer của nó.
//!
//! Mọi quyết định đọc đúng năm số `f32` mà shader sẽ nhận (WP-CLIP 3.3, bảng "Số học"): cạnh phải và cạnh dưới cộng
//! bằng `f64`, không chỗ nào tính lại từ dp. Bộ vẽ gọi từ `Gpu::enter_clip` (`gpu/draw.rs`).

use super::{ClipSetId, PixelRect};
use crate::damage::ClipKey;
use crate::display_list::MAX_ROUNDED_CLIP_DEPTH;
use crate::geometry::Rect;

/// Phần nới của phép bỏ hình thừa (pixel), bù sai số `f32` của mặt nạ trong shader.
const SLACK_PX: f64 = 1.0 / 64.0;

/// Miền số của mặt nạ (V8), như miền của bóng: ngoài miền thì chỉ cắt theo hộp ngoài.
const DOMAIN_PX: f64 = 32768.0;

/// Bước của một bản ghi trong uniform buffer: mặc định của `min_uniform_buffer_offset_alignment`.
pub(crate) const RECORD_STRIDE: u64 = 256;

/// Byte có nghĩa của một bản ghi: struct `ClipShapes` của `clip.wgsl` (bốn hình, bốn bán kính, số hình).
pub(crate) const RECORD_BYTES: u64 = 96;

/// Hình clip ở pixel vật lý: đúng năm số mà shader nhận.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ClipPx {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) w: f32,
    pub(crate) h: f32,
    pub(crate) r: f32,
}

/// Hình `rect`, bán kính `radius` (dp) ở `scale`. ĐIỂM DUY NHẤT đổi hình clip bo góc sang pixel: mỗi tích làm tròn một
/// lần ở `f32`, tràn thì kẹp về số hữu hạn lớn nhất.
pub(crate) fn clip_px(rect: &Rect, radius: f32, scale: f32) -> ClipPx {
    let px = |dp: f32| (dp * scale).clamp(-f32::MAX, f32::MAX);
    ClipPx {
        x: px(rect.origin.x),
        y: px(rect.origin.y),
        w: px(rect.size.width),
        h: px(rect.size.height),
        r: px(radius),
    }
}

impl ClipPx {
    /// Cạnh phải và cạnh dưới.
    fn far(&self) -> (f64, f64) {
        (
            f64::from(self.x) + f64::from(self.w),
            f64::from(self.y) + f64::from(self.h),
        )
    }

    /// Hộp ngoài (V5): `floor` gốc, `ceil` cạnh phải và cạnh dưới; ép kiểu bão hoà.
    pub(crate) fn outer_box(&self) -> PixelRect {
        let (right, bottom) = self.far();
        PixelRect {
            x0: self.x.floor() as i64,
            y0: self.y.floor() as i64,
            x1: right.ceil() as i64,
            y1: bottom.ceil() as i64,
        }
    }

    /// Hình là đúng một scissor: góc vuông, gốc và CỠ nguyên (không xét cạnh đã cộng, không có dung sai).
    fn on_grid(&self) -> bool {
        self.r == 0.0
            && [self.x, self.y, self.w, self.h]
                .iter()
                .all(|v| v.fract() == 0.0)
    }

    /// Hình nằm trong miền số của mặt nạ (V8).
    pub(crate) fn in_domain(&self) -> bool {
        let (right, bottom) = self.far();
        [self.x, self.y, self.w, self.h]
            .map(f64::from)
            .iter()
            .chain(&[right, bottom])
            .all(|v| v.abs() <= DOMAIN_PX)
    }

    /// Độ sâu của điểm `(px, py)` so với mép, dương bên trong.
    fn depth(&self, px: f64, py: f64) -> f64 {
        let r = f64::from(self.r);
        let axis = |p: f64, start: f32, size: f32| {
            let half = f64::from(size) * 0.5;
            (p - (f64::from(start) + half)).abs() - half + r
        };
        let (qx, qy) = (axis(px, self.x, self.w), axis(py, self.y, self.h));
        r - qx.max(0.0).hypot(qy.max(0.0)) - qx.max(qy).min(0.0)
    }

    /// Mặt nạ bằng 1 ở mọi pixel của `scissor`: tâm bốn pixel góc sâu ít nhất 0,5 px cộng phần nới. Đủ, vì tập điểm sâu
    /// ít nhất 0,5 px của một hình bo góc là tập lồi.
    fn is_redundant_in(&self, scissor: PixelRect) -> bool {
        let ends = |lo: i64, hi: i64| [lo as f64 + 0.5, hi as f64 - 0.5];
        ends(scissor.y0, scissor.y1).iter().all(|&y| {
            ends(scissor.x0, scissor.x1)
                .iter()
                .all(|&x| self.depth(x, y) >= 0.5 + SLACK_PX)
        })
    }
}

/// Các hình bo góc còn tác dụng ở một chỗ, từ ngoài vào trong.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ClipSet {
    shapes: [ClipPx; MAX_ROUNDED_CLIP_DEPTH],
    len: usize,
}

impl ClipSet {
    /// Các hình của tập.
    pub(crate) fn shapes(&self) -> &[ClipPx] {
        &self.shapes[..self.len]
    }

    /// Giá trị của tập, đủ bit: để so hai tập và cấp số cho damage.
    pub(crate) fn key(&self) -> ClipKey {
        ClipKey::new(
            self.shapes()
                .iter()
                .map(|s| [s.x, s.y, s.w, s.h, s.r].map(f32::to_bits)),
        )
    }

    /// Bản ghi của tập theo bố cục `ClipShapes` của `clip.wgsl`, toạ độ hình trừ `origin`. Ô không dùng để 0.
    fn record(&self, origin: (i64, i64)) -> [u8; RECORD_BYTES as usize] {
        let mut record = [0; RECORD_BYTES as usize];
        let mut words = [0_u32; RECORD_BYTES as usize / 4];
        let (gx, gy) = (origin.0 as f32, origin.1 as f32);
        for (i, s) in self.shapes().iter().enumerate() {
            let shape = [s.x - gx, s.y - gy, s.w, s.h];
            words[4 * i..4 * i + 4].copy_from_slice(&shape.map(f32::to_bits));
            words[4 * MAX_ROUNDED_CLIP_DEPTH + i] = s.r.to_bits();
        }
        words[5 * MAX_ROUNDED_CLIP_DEPTH] = self.len as u32;
        for (bytes, word) in record.as_chunks_mut::<4>().0.iter_mut().zip(words) {
            *bytes = word.to_ne_bytes();
        }
        record
    }

    /// Vào nhóm clip bo góc `shape` từ `scissor` (WP-CLIP 3.3 bước 1 đến 3); `None` nếu giao rỗng. Hình trên lưới và hình
    /// ngoài miền số chỉ cắt bằng scissor.
    pub(crate) fn enter_rounded(
        &self,
        scissor: PixelRect,
        shape: ClipPx,
    ) -> Option<(PixelRect, Self)> {
        let scissor = scissor.intersect(shape.outer_box())?;
        let own = (shape.in_domain() && !shape.on_grid()).then_some(shape);
        Some((scissor, self.kept_in(scissor, own)))
    }

    /// Vào nhóm clip chữ nhật `rect` từ `scissor`; `None` nếu giao rỗng. Scissor nhỏ đi có thể làm hình của cha thành thừa.
    pub(crate) fn enter_rect(
        &self,
        scissor: PixelRect,
        rect: PixelRect,
    ) -> Option<(PixelRect, Self)> {
        let scissor = scissor.intersect(rect)?;
        Some((scissor, self.kept_in(scissor, None)))
    }

    /// Các hình của tập, thêm `own`, còn tác dụng trong `scissor`.
    fn kept_in(&self, scissor: PixelRect, own: Option<ClipPx>) -> Self {
        let mut kept = Self::default();
        for shape in self.shapes().iter().copied().chain(own) {
            if shape.is_redundant_in(scissor) {
                continue;
            }
            // Trần kiểm lúc dựng nhóm clip, nên luôn còn ô.
            let slot = kept.shapes.get_mut(kept.len);
            debug_assert!(slot.is_some(), "quá MAX_ROUNDED_CLIP_DEPTH");
            if let Some(slot) = slot {
                *slot = shape;
                kept.len += 1;
            }
        }
        kept
    }
}

/// Bản ghi clip của một lớp, theo thứ tự lượt vẽ.
#[derive(Debug, Default)]
pub(crate) struct ClipRecords {
    sets: Vec<ClipSet>,
    /// Gốc của target trong toạ độ khung (pixel nguyên, WP-LAYER 3.6), trừ khỏi mọi hình lúc ghi buffer. Tập giữ toạ độ
    /// khung để so với scissor chưa dời. `(0, 0)` ngoài target của lớp.
    origin: (i64, i64),
}

impl ClipRecords {
    /// Bản ghi rỗng của một target có gốc `origin` (toạ độ khung).
    pub(crate) fn at(origin: (i64, i64)) -> Self {
        Self {
            origin,
            ..Self::default()
        }
    }

    /// Số của tập `set` trong lớp: [`ClipSetId::NONE`] nếu rỗng, bản ghi cuối nếu cùng giá trị, còn lại là bản ghi mới.
    /// `None` khi bản ghi mới không vừa buffer ([`records_fit`]): người gọi xử lý như thiếu ngân sách.
    pub(crate) fn push(&mut self, set: ClipSet, max_buffer_size: u64) -> Option<ClipSetId> {
        if set.len == 0 {
            return Some(ClipSetId::NONE);
        }
        if self.needs_record(&set) {
            if !records_fit(self.sets.len() as u64 + 1, max_buffer_size) {
                return None;
            }
            self.sets.push(set);
        }
        u32::try_from(self.sets.len()).ok().map(ClipSetId)
    }

    /// Tập `set` có cần một bản ghi mới không (khác rỗng và khác bản ghi cuối).
    pub(crate) fn needs_record(&self, set: &ClipSet) -> bool {
        set.len > 0 && self.sets.last().is_none_or(|last| last.key() != set.key())
    }

    /// Tập có số `id`; `None` nếu là [`ClipSetId::NONE`].
    pub(crate) fn get(&self, id: ClipSetId) -> Option<&ClipSet> {
        self.sets.get(id.index()? as usize)
    }

    /// Byte của uniform buffer.
    pub(crate) fn bytes(&self) -> usize {
        self.sets.len() * RECORD_STRIDE as usize
    }

    /// Các bản ghi kèm offset trong uniform buffer, mỗi bản ghi một bước [`RECORD_STRIDE`]. Phần đệm giữa hai bản ghi
    /// shader không đọc nên không có ở đây (#367).
    pub(crate) fn parts(&self) -> impl Iterator<Item = (usize, [u8; RECORD_BYTES as usize])> + '_ {
        let offsets = (0..).step_by(RECORD_STRIDE as usize);
        offsets.zip(self.sets.iter().map(|set| set.record(self.origin)))
    }
}

/// `records` bản ghi có vừa một uniform buffer của device không (WP-CLIP 3.4): kích thước không tràn `u64`, không quá
/// `max_buffer_size`, và dynamic offset của bản ghi cuối vừa `u32`.
pub(crate) fn records_fit(records: u64, max_buffer_size: u64) -> bool {
    let last_offset = records.saturating_sub(1).checked_mul(RECORD_STRIDE);
    records
        .checked_mul(RECORD_STRIDE)
        .is_some_and(|bytes| bytes <= max_buffer_size)
        && last_offset.is_some_and(|offset| u32::try_from(offset).is_ok())
}

#[cfg(test)]
mod tests;
