//! Gộp lệnh vẽ liên tiếp cùng loại thành lượt vẽ (giữ thứ tự lớp) và chia instance thành các buffer
//! không vượt giới hạn của device.

#[cfg(test)]
use crate::resource::BYTES_PER_QUAD;

use crate::display_list::ImageSampling;
use crate::graphics::texture::TextureHandle;

use super::clip::{ClipSetId, ClipState, PixelRect};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BatchKind {
    /// Hình tô màu đặc, không hình nào có cạnh dưới 1 px.
    Rect,
    /// Hình tô màu đặc, có ít nhất một hình có cạnh dưới 1 px (issue #263): cùng buffer instance với `Rect`, pipeline hình
    /// có thêm nhánh hình mỏng. Đẩy bằng [`BatchPlan::push_rect`].
    ThinRect,
    /// Hình tô gradient (pipeline `paint_rect`, instance và buffer paint riêng).
    PaintRect,
    /// Bóng giải tích (pipeline `shadow`, instance 96 B riêng).
    Shadow,
    Glyph,
    /// Glyph màu (atlas RGBA, pipeline riêng).
    ColorGlyph,
    /// Mỗi viewport là một lượt riêng (texture riêng), không gộp.
    Viewport,
    /// Lưới path (pipeline `path`, WP-PATH): `count` là số **chỉ số** (không phải instance), `first` là chỉ số đầu
    /// trong buffer chỉ số của lớp; vẽ bằng `draw_indexed`.
    Path,
    /// Quad ảnh (instance 64 B của `gpu/image.rs`). `source` là vị trí của texture và cách lấy mẫu trong bảng nguồn
    /// ảnh của [`BatchPlan`], không mang thẳng chúng: `Batch` của mọi loại lượt khác không phải to theo (issue #318).
    /// Đẩy bằng [`BatchPlan::push_image`].
    Image {
        source: u32,
    },
    /// Nhóm tứ giác giữ trên GPU (`draw/quads.rs`): mỗi lệnh một lượt, `first` là số thứ tự lệnh trong lớp.
    QuadGroup,
    /// Như `QuadGroup`, viền theo cạnh của từng hình: pipeline riêng, chung số thứ tự lệnh.
    QuadEdges,
    /// Xoá vùng scissor về màu xoá, không trộn (`gpu/partial.rs`, đường P). Chỉ `partial::prepare` tạo; list không có lượt này.
    Clear,
}

impl BatchKind {
    /// Lệnh loại `next` có gộp được vào lượt loại `self` liền trước không. Hình mỏng không chặt lượt hình.
    fn merges(self, next: Self) -> bool {
        match next {
            Self::Viewport | Self::QuadGroup | Self::QuadEdges => false,
            Self::Rect => matches!(self, Self::Rect | Self::ThinRect),
            _ => self == next,
        }
    }
}

/// Texture và cách lấy mẫu của một lượt ảnh.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ImageSource {
    pub(super) texture: TextureHandle,
    pub(super) sampling: ImageSampling,
}

/// Một lượt vẽ liên tiếp cùng loại và cùng vùng clip: `count` instance bắt đầu từ `first` trong
/// buffer của loại đó.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Batch {
    pub(super) kind: BatchKind,
    pub(super) first: u32,
    pub(super) count: u32,
    pub(super) scissor: PixelRect,
    /// Tập clip bo góc của lượt (WP-CLIP).
    pub(super) clip: ClipSetId,
}

/// Gộp các lệnh liên tiếp cùng loại và cùng clip thành lượt vẽ, giữ đúng thứ tự xếp lớp của display
/// list. Đổi clip chặt đứt lượt vẽ.
#[derive(Debug, Default)]
pub(super) struct BatchPlan {
    pub(super) batches: Vec<Batch>,
    rects: u32,
    paint_rects: u32,
    shadows: u32,
    glyphs: u32,
    color_glyphs: u32,
    viewports: u32,
    path_indices: u32,
    images: u32,
    quad_groups: u32,
    /// Nguồn của các lượt ảnh, theo thứ tự vẽ; hai mục liền nhau luôn khác nhau.
    image_sources: Vec<ImageSource>,
}

/// `Vec` CPU của lớp chính, giữ lại từ khung trước để khung sau không cấp phát và chép lại từ đầu (WP-LAYER N-1). Chỉ là
/// dung lượng: mọi `Vec` ở đây đều rỗng, nên không tính vào ngân sách instance và không đổi nội dung khung.
#[derive(Debug, Default)]
pub(super) struct BuildSpare {
    pub(super) rects: Vec<u8>,
    pub(super) glyphs: Vec<u8>,
    pub(super) batches: Vec<Batch>,
}

/// Dung lượng tối đa (byte) của mỗi `Vec` trong [`BuildSpare`]: 4.096 hình. `Vec` lớn hơn được trả bộ nhớ sau khung, để
/// một khung lớn không giữ bộ nhớ mãi.
pub(super) const SPARE_MAX_BYTES: usize = 256 * 1024;

impl BuildSpare {
    /// Nhận lại `Vec` của một lớp đã encode. Mỗi loại giữ `Vec` có dung lượng lớn nhất trong khung mà không quá
    /// [`SPARE_MAX_BYTES`]; `Vec` còn lại bị thả.
    pub(super) fn give_back(&mut self, rects: Vec<u8>, glyphs: Vec<u8>, batches: Vec<Batch>) {
        keep_larger(&mut self.rects, rects);
        keep_larger(&mut self.glyphs, glyphs);
        keep_larger(&mut self.batches, batches);
    }
}

fn keep_larger<T>(kept: &mut Vec<T>, mut used: Vec<T>) {
    let bytes = used.capacity().saturating_mul(size_of::<T>());
    if used.capacity() > kept.capacity() && bytes <= SPARE_MAX_BYTES {
        used.clear();
        *kept = used;
    }
}

impl BatchPlan {
    /// Kế hoạch rỗng dùng lại dung lượng của `batches` (đã rỗng).
    pub(super) fn reusing(batches: Vec<Batch>) -> Self {
        debug_assert!(batches.is_empty(), "lượt vẽ của khung trước còn lại");
        Self {
            batches,
            ..Self::default()
        }
    }

    /// Lớp có ít nhất một lượt path (cờ "lớp có path" của `Msaa::Auto`, WP-PATH 3.10).
    pub(super) fn has_path(&self) -> bool {
        self.path_indices > 0
    }

    /// Thêm một quad ảnh. Ảnh cùng nguồn với ảnh liền trước dùng lại mục của nó, nên phép so `kind` trong
    /// [`BatchPlan::push`] chỉ gộp ảnh với lượt ngay trước khi cả texture lẫn cách lấy mẫu trùng (WP-IMG, B1).
    pub(super) fn push_image(&mut self, source: ImageSource, clip: ClipState) {
        if self.image_sources.last() != Some(&source) {
            self.image_sources.push(source);
        }
        let source = self.image_sources.len() as u32 - 1;
        self.push(BatchKind::Image { source }, 1, clip);
    }

    /// Nguồn của lượt `BatchKind::Image { source }`.
    pub(super) fn image_source(&self, source: u32) -> Option<ImageSource> {
        self.image_sources.get(source as usize).copied()
    }

    /// Thêm một hình màu đặc có quad instance rộng `w`, cao `h` pixel. Cùng điều kiện với `is_thin` của `rect.wgsl`; NaN là
    /// hình mỏng, pipeline đúng cho mọi hình. Hình mỏng đổi loại của cả lượt chứa nó: hình thường vẫn ra cùng pixel.
    #[inline]
    pub(super) fn push_rect(&mut self, w: f32, h: f32, clip: ClipState) {
        self.push(BatchKind::Rect, 1, clip);
        if !(w >= 1.0 && h >= 1.0)
            && let Some(last) = self.batches.last_mut()
        {
            last.kind = BatchKind::ThinRect;
        }
    }

    #[inline]
    pub(super) fn push(&mut self, kind: BatchKind, count: u32, clip: ClipState) {
        if count == 0 {
            return;
        }
        let total = match kind {
            BatchKind::Rect | BatchKind::ThinRect => &mut self.rects,
            BatchKind::PaintRect => &mut self.paint_rects,
            BatchKind::Shadow => &mut self.shadows,
            BatchKind::Glyph => &mut self.glyphs,
            BatchKind::ColorGlyph => &mut self.color_glyphs,
            BatchKind::Viewport => &mut self.viewports,
            BatchKind::Path => &mut self.path_indices,
            BatchKind::Image { .. } => &mut self.images,
            BatchKind::QuadGroup | BatchKind::QuadEdges => &mut self.quad_groups,
            BatchKind::Clear => {
                debug_assert!(false, "lượt xoá không vào kế hoạch của lớp");
                return;
            }
        };
        let first = *total;
        *total += count;
        match self.batches.last_mut() {
            Some(last)
                if last.kind.merges(kind)
                    && last.scissor == clip.scissor
                    && last.clip == clip.set =>
            {
                last.count += count;
            }
            _ => self.batches.push(Batch {
                kind,
                first,
                count,
                scissor: clip.scissor,
                clip: clip.set,
            }),
        }
    }
}

/// Số instance 64 B tối đa trong một buffer cho giới hạn `max_buffer_size` (byte) của device.
#[cfg(test)]
pub(super) fn instances_per_chunk(max_buffer_size: u64) -> u32 {
    instances_per_chunk_of(max_buffer_size, BYTES_PER_QUAD)
}

/// Số instance `stride` byte tối đa trong một buffer cho giới hạn `max_buffer_size` (byte) của device.
pub(super) fn instances_per_chunk_of(max_buffer_size: u64, stride: usize) -> u32 {
    u32::try_from(max_buffer_size / stride as u64)
        .unwrap_or(u32::MAX)
        .max(1)
}

/// Cắt `range` instance thành các đoạn `(chỉ số buffer, đoạn trong buffer đó)`.
pub(super) fn split_range(
    range: std::ops::Range<u32>,
    per_chunk: u32,
) -> Vec<(usize, std::ops::Range<u32>)> {
    let mut parts = Vec::new();
    let mut start = range.start;
    while start < range.end {
        let chunk = start / per_chunk;
        let end = range.end.min((chunk + 1) * per_chunk);
        parts.push((
            chunk as usize,
            start - chunk * per_chunk..end - chunk * per_chunk,
        ));
        start = end;
    }
    parts
}

#[cfg(test)]
thread_local! {
    /// Tổng byte luồng này đã ghi vào buffer map sẵn (chỉ test, #367).
    pub(crate) static MAPPED_BYTES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// Số lần dựng lớp chính mà `Vec` hình không phải là `Vec` nhận từ [`BuildSpare`], hay phải lớn thêm (chỉ test, N-1).
    pub(crate) static ROOT_RECT_ALLOCS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Buffer `usage` chứa các đoạn `parts` nối tiếp (tổng không rỗng), như `DeviceExt::create_buffer_init` của wgpu nhưng không
/// panic khi buffer không tạo được (GPU hết bộ nhớ, hay device mất giữa khung; issue #202).
///
/// Bỏ qua `Err` của `get_mapped_range_mut` không làm mất lỗi nào (đọc wgpu-core 31.0.1):
/// - buffer không hợp lệ: `Device::create_buffer` đã báo lỗi vào error scope của khung, hoặc device đã mất (callback);
/// - buffer đã bị huỷ: chỉ xảy ra khi device mất (callback);
/// - mọi lỗi khác: buffer KHÔNG được `unmap` nên còn ở trạng thái map, và `submit` từ chối lệnh dùng nó
///   (`QueueSubmitError::BufferStillMapped`, lỗi validation vào error scope). Vì vậy không gọi `unmap` ở nhánh lỗi: buffer
///   toàn 0 sẽ được vẽ như thật (chặng `Mapping` của `offscreen/fault_tests.rs`).
pub(super) fn filled_buffer(
    device: &wgpu::Device,
    label: &str,
    parts: &[&[u8]],
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    let len = parts.iter().map(|part| part.len()).sum();
    let mut at = 0;
    let placed = parts.iter().map(|part| {
        let offset = at;
        at += part.len();
        (offset, *part)
    });
    filled_buffer_parts(device, label, len, placed, usage)
}

/// Như [`filled_buffer`], cho buffer `len` byte chỉ có vài phần mang dữ liệu: mỗi phần `(offset, byte)` ghi thẳng vào vùng
/// map. Byte không phần nào ghi là 0 (WebGPU xoá buffer map lúc tạo). Mọi phần phải nằm trong `len`.
pub(super) fn filled_buffer_parts<B: AsRef<[u8]>>(
    device: &wgpu::Device,
    label: &str,
    len: usize,
    parts: impl Iterator<Item = (usize, B)>,
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    let len = len as wgpu::BufferAddress;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: len.next_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT),
        usage,
        mapped_at_creation: true,
    });
    #[cfg(not(test))]
    let mapped = true;
    #[cfg(test)]
    let mapped = !super::frame_fault::hit(super::frame_fault::Stage::Mapping, device);
    if mapped && let Ok(mut view) = buffer.get_mapped_range_mut(..) {
        for (offset, part) in parts {
            let part = part.as_ref();
            view.slice(offset..offset + part.len())
                .copy_from_slice(part);
            #[cfg(test)]
            MAPPED_BYTES.with(|n| n.set(n.get() + part.len() as u64));
        }
        drop(view);
        buffer.unmap();
    }
    buffer
}

/// Khoảng byte của từng đoạn dài `lens` khi nối tiếp vào một buffer; `None` nếu tổng vượt `max` byte.
fn shared_spans(
    lens: impl IntoIterator<Item = usize>,
    max: u64,
) -> Option<Vec<std::ops::Range<u64>>> {
    let mut end = 0u64;
    let spans = lens
        .into_iter()
        .map(|len| {
            let start = end;
            end = end.saturating_add(len as u64);
            start..end
        })
        .collect();
    (end <= max).then_some(spans)
}

pub(super) struct InstanceBuffers {
    chunks: Vec<wgpu::Buffer>,
    per_chunk: u32,
    /// Khoảng byte của instance trong buffer dùng chung ([`InstanceBuffers::shared`]); `None`: cả buffer.
    span: Option<std::ops::Range<u64>>,
}

impl InstanceBuffers {
    /// Tải `bytes` (instance `stride` byte) lên GPU thành các buffer VERTEX; `None` nếu rỗng. Mỗi buffer
    /// tạo ra tính vào `buffers_created`.
    pub(super) fn create(
        device: &wgpu::Device,
        buffers_created: &std::sync::atomic::AtomicU64,
        label: &str,
        bytes: &[u8],
        stride: usize,
    ) -> Option<Self> {
        if bytes.is_empty() {
            return None;
        }
        let per_chunk = instances_per_chunk_of(device.limits().max_buffer_size, stride);
        let usage = wgpu::BufferUsages::VERTEX;
        #[cfg(test)]
        let usage =
            super::frame_fault::buffer_usage(super::frame_fault::Stage::Instances, device, usage);
        let chunks = bytes
            .chunks(per_chunk as usize * stride)
            .map(|chunk| {
                buffers_created.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                filled_buffer(device, label, &[chunk], usage)
            })
            .collect();
        Some(Self {
            chunks,
            per_chunk,
            span: None,
        })
    }

    /// Tải mọi đoạn `parts` (instance `stride` byte) vào MỘT buffer VERTEX, tính một lần vào `buffers_created`; trả instance
    /// của từng đoạn theo thứ tự (`None`: đoạn rỗng). Chỉ số instance trong mỗi đoạn vẫn tính từ 0. `None` nếu mọi đoạn
    /// rỗng hay tổng không vừa một buffer: người gọi tạo buffer riêng bằng [`InstanceBuffers::create`].
    pub(super) fn shared(
        device: &wgpu::Device,
        buffers_created: &std::sync::atomic::AtomicU64,
        label: &str,
        parts: &[&[u8]],
        stride: usize,
    ) -> Option<Vec<Option<Self>>> {
        let max = device.limits().max_buffer_size;
        let spans = shared_spans(parts.iter().map(|part| part.len()), max)?;
        if spans.last().is_none_or(|last| last.end == 0) {
            return None;
        }
        let usage = wgpu::BufferUsages::VERTEX;
        #[cfg(test)]
        let usage =
            super::frame_fault::buffer_usage(super::frame_fault::Stage::Instances, device, usage);
        buffers_created.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let buffer = filled_buffer(device, label, parts, usage);
        let per_chunk = instances_per_chunk_of(max, stride);
        let of_span = |span: std::ops::Range<u64>| {
            (!span.is_empty()).then(|| Self {
                chunks: vec![buffer.clone()],
                per_chunk,
                span: Some(span),
            })
        };
        Some(spans.into_iter().map(of_span).collect())
    }

    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, range: std::ops::Range<u32>) {
        for (chunk, sub) in split_range(range, self.per_chunk) {
            let buffer = &self.chunks[chunk];
            let slice = match &self.span {
                Some(span) => buffer.slice(span.clone()),
                None => buffer.slice(..),
            };
            pass.set_vertex_buffer(0, slice);
            pass.draw(0..6, sub);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL: ClipState = ClipState::scissor_only(PixelRect::new(0, 0, 100, 100));

    /// `Vec` giữ lại luôn rỗng, là cái lớn nhất của khung, và không bao giờ quá trần.
    #[test]
    fn build_spare_keeps_the_largest_empty_buffer_within_the_cap() {
        let batch = Batch {
            kind: BatchKind::Rect,
            first: 0,
            count: 1,
            scissor: FULL.scissor,
            clip: FULL.set,
        };
        let mut spare = BuildSpare::default();
        spare.give_back(vec![1; 640], vec![2; 64], vec![batch; 3]);
        spare.give_back(vec![3; 64], vec![4; 128], Vec::new());
        assert!(spare.rects.is_empty() && spare.glyphs.is_empty() && spare.batches.is_empty());
        assert!(spare.rects.capacity() >= 640, "giữ Vec lớn hơn của khung");
        assert!(spare.glyphs.capacity() >= 128 && spare.batches.capacity() >= 3);
        let kept = spare.rects.capacity();
        let too_many = SPARE_MAX_BYTES / size_of::<Batch>() + 1;
        spare.give_back(
            vec![5; SPARE_MAX_BYTES + 1],
            Vec::new(),
            vec![batch; too_many],
        );
        assert_eq!(spare.rects.capacity(), kept, "Vec quá trần không được giữ");
        assert!(spare.batches.capacity() * size_of::<Batch>() <= SPARE_MAX_BYTES);
    }

    #[test]
    fn shared_spans_are_contiguous_and_bounded() {
        assert_eq!(
            shared_spans([64, 0, 128], 192),
            Some(vec![0..64, 64..64, 64..192])
        );
        assert_eq!(shared_spans([64, 0, 128], 191), None);
        assert_eq!(shared_spans([], 0), Some(vec![]));
    }

    #[test]
    fn split_range_follows_chunk_boundaries() {
        assert_eq!(split_range(0..5, 10), vec![(0, 0..5)]);
        assert_eq!(split_range(8..13, 10), vec![(0, 8..10), (1, 0..3)]);
        assert_eq!(split_range(10..20, 10), vec![(1, 0..10)]);
        assert_eq!(split_range(5..5, 10), vec![]);
        assert_eq!(instances_per_chunk(256 << 20), 4_194_304);
        assert_eq!(instances_per_chunk_of(256 << 20, 96), 2_796_202);
        assert_eq!(instances_per_chunk_of(95, 96), 1);
    }

    #[test]
    fn batch_plan_merges_adjacent_and_keeps_layer_order() {
        let mut plan = BatchPlan::default();
        plan.push(BatchKind::Rect, 1, FULL);
        plan.push(BatchKind::Rect, 1, FULL);
        plan.push(BatchKind::Glyph, 5, FULL);
        plan.push(BatchKind::Glyph, 0, FULL); // chữ rỗng không tạo lượt vẽ
        plan.push(BatchKind::Rect, 1, FULL);
        let kinds: Vec<_> = plan
            .batches
            .iter()
            .map(|b| (b.kind, b.first, b.count))
            .collect();
        assert_eq!(
            kinds,
            [
                (BatchKind::Rect, 0, 2),
                (BatchKind::Glyph, 0, 5),
                (BatchKind::Rect, 2, 1),
            ]
        );
    }

    /// #241: hình mỏng không chặt lượt hình, chỉ đổi loại của đúng lượt chứa nó; chỉ số instance vẫn liền mạch.
    #[test]
    fn thin_rects_change_only_the_kind_of_their_batch() {
        use BatchKind::{Glyph, Rect, ThinRect};
        for (sides, merged) in [
            ([5.0, 5.0, 5.0], Rect),
            ([0.5, 5.0, 5.0], ThinRect),
            ([5.0, 0.5, 5.0], ThinRect),
            ([5.0, 5.0, 0.5], ThinRect),
        ] {
            let mut plan = BatchPlan::default();
            for side in sides {
                plan.push_rect(side, 5.0, FULL);
            }
            plan.push(Glyph, 1, FULL);
            plan.push_rect(5.0, 5.0, FULL);
            let got: Vec<_> = plan
                .batches
                .iter()
                .map(|b| (b.kind, b.first, b.count))
                .collect();
            assert_eq!(got, [(merged, 0, 3), (Glyph, 0, 1), (Rect, 3, 1)]);
        }
    }

    /// Ranh giới của `is_thin` trong `rect.wgsl`: đúng 1 px là hình thường.
    #[test]
    fn a_rect_is_thin_when_a_side_is_under_one_pixel() {
        let below = 1.0_f32.next_down();
        for (w, h, kind) in [
            (1.0, 1.0, BatchKind::Rect),
            (below, 9.0, BatchKind::ThinRect),
            (9.0, below, BatchKind::ThinRect),
            (f32::NAN, 9.0, BatchKind::ThinRect),
            (9.0, f32::NAN, BatchKind::ThinRect),
        ] {
            let mut plan = BatchPlan::default();
            plan.push_rect(w, h, FULL);
            assert_eq!(plan.batches[0].kind, kind, "{w} x {h}");
        }
    }

    #[test]
    fn batch_plan_splits_on_clip_change_and_merges_same_clip() {
        let inner = ClipState::scissor_only(PixelRect::new(10, 10, 20, 20));
        let mut plan = BatchPlan::default();
        plan.push(BatchKind::Rect, 1, FULL);
        plan.push(BatchKind::Rect, 1, inner);
        plan.push(BatchKind::Rect, 1, inner);
        plan.push(BatchKind::Rect, 1, FULL);
        let got: Vec<_> = plan
            .batches
            .iter()
            .map(|b| (b.first, b.count, b.scissor == inner.scissor))
            .collect();
        assert_eq!(got, [(0, 1, false), (1, 2, true), (3, 1, false)]);
    }

    /// T04: cùng scissor khác tập thì tách; hai nhóm liền nhau cùng tập thì gộp.
    #[test]
    fn clip_sets_split_and_merge_batches() {
        use crate::gpu::clip::rounded::{ClipPx, ClipRecords, ClipSet};
        let mut records = ClipRecords::default();
        let mut group = |r: f32| {
            let shape = ClipPx {
                x: 0.0,
                y: 0.0,
                w: 100.0,
                h: 100.0,
                r,
            };
            let (scissor, set) = ClipSet::default()
                .enter_rounded(FULL.scissor, shape)
                .expect("giao");
            let set = records.push(set, u64::MAX).expect("trong giới hạn");
            ClipState { scissor, set }
        };
        let groups = [group(4.0), group(4.0), group(8.0)];
        assert!(groups.iter().all(|g| g.scissor == FULL.scissor));
        let mut plan = BatchPlan::default();
        for clip in [FULL, groups[0], groups[1], groups[2], FULL] {
            plan.push(BatchKind::Rect, 1, clip);
        }
        let got: Vec<_> = plan.batches.iter().map(|b| (b.count, b.clip)).collect();
        let none = ClipSetId::NONE;
        assert_eq!(
            got,
            [(1, none), (2, groups[0].set), (1, groups[2].set), (1, none)]
        );
    }

    #[test]
    fn viewports_are_never_merged_into_one_batch() {
        let mut plan = BatchPlan::default();
        plan.push(BatchKind::Viewport, 1, FULL);
        plan.push(BatchKind::Viewport, 1, FULL);
        assert_eq!(plan.batches.len(), 2);
        assert_eq!((plan.batches[1].first, plan.batches[1].count), (1, 1));
    }

    /// Mọi lượt trả giá cho cỡ của `Batch` (issue #318): dữ liệu riêng của một loại lượt để ở bảng phụ.
    #[test]
    fn a_batch_stays_small() {
        assert!(size_of::<Batch>() <= 56, "{} byte", size_of::<Batch>());
    }

    /// Một lệnh của test ảnh, với nguồn ảnh đã tra khỏi bảng phụ.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Command {
        Plain(BatchKind),
        Image(ImageSource),
    }

    impl Command {
        fn push(self, plan: &mut BatchPlan, clip: ClipState) {
            match self {
                Self::Plain(kind) => plan.push(kind, 1, clip),
                Self::Image(source) => plan.push_image(source, clip),
            }
        }

        fn of(plan: &BatchPlan, batch: &Batch) -> Self {
            match batch.kind {
                BatchKind::Image { source } => {
                    Self::Image(plan.image_source(source).expect("nguồn có trong bảng"))
                }
                kind => Self::Plain(kind),
            }
        }
    }

    /// B1 với ô của kho được dùng lại: cùng `index`, khác `generation` là hai texture, không gộp.
    #[test]
    fn image_batches_split_on_a_reused_slot() {
        let image = |generation| {
            Command::Image(ImageSource {
                texture: TextureHandle::fake_generation(3, generation),
                sampling: ImageSampling::Linear,
            })
        };
        let mut plan = BatchPlan::default();
        for generation in [0, 0, 1, 1, 1, 0] {
            image(generation).push(&mut plan, FULL);
        }
        let got: Vec<_> = plan
            .batches
            .iter()
            .map(|b| (Command::of(&plan, b), b.first, b.count))
            .collect();
        assert_eq!(got, [(image(0), 0, 2), (image(1), 2, 3), (image(0), 5, 1)]);
    }

    /// B1: mọi dãy tới 4 lệnh trên 10 khoá, so với phép nhóm hiển nhiên (`check_batches` của
    /// `changes/WP-IMG-model/model.py`).
    #[test]
    fn image_batches_merge_only_equal_neighbours() {
        let inner = ClipState::scissor_only(PixelRect::new(10, 10, 20, 20));
        let viewport = Command::Plain(BatchKind::Viewport);
        let mut keys = vec![(Command::Plain(BatchKind::Rect), FULL), (viewport, FULL)];
        for texture in [TextureHandle::fake(0), TextureHandle::fake(1)] {
            for sampling in [ImageSampling::Linear, ImageSampling::Nearest] {
                for scissor in [FULL, inner] {
                    keys.push((Command::Image(ImageSource { texture, sampling }), scissor));
                }
            }
        }
        // Loại của lệnh: mỗi loại có buffer instance, tức dãy chỉ số, riêng.
        let class = |command: Command| match command {
            Command::Plain(kind) => Some(std::mem::discriminant(&kind)),
            Command::Image(_) => None,
        };
        let mut sequences = 0;
        for len in 0..=4_u32 {
            for code in 0..keys.len().pow(len) {
                let commands: Vec<_> = (0..len)
                    .map(|i| keys[code / keys.len().pow(i) % keys.len()])
                    .collect();
                let mut plan = BatchPlan::default();
                for &(command, scissor) in &commands {
                    command.push(&mut plan, scissor);
                }
                // Trải các lượt ra từng instance: đúng dãy lệnh, và instance thứ mấy của loại đó.
                let drawn: Vec<_> = plan
                    .batches
                    .iter()
                    .flat_map(|b| {
                        let command = Command::of(&plan, b);
                        (b.first..b.first + b.count).map(move |i| (command, b.scissor, i))
                    })
                    .collect();
                let ordered: Vec<_> = commands
                    .iter()
                    .enumerate()
                    .map(|(at, &(command, scissor))| {
                        let same = |c: &&(Command, ClipState)| class(c.0) == class(command);
                        let before = commands[..at].iter().filter(same).count();
                        (command, scissor.scissor, before as u32)
                    })
                    .collect();
                assert_eq!(drawn, ordered);
                let breaks = commands
                    .windows(2)
                    .filter(|w| w[0] != w[1] || w[0].0 == viewport)
                    .count();
                let runs = breaks + usize::from(!commands.is_empty());
                assert_eq!(plan.batches.len(), runs, "{commands:?}");
                sequences += 1;
            }
        }
        assert_eq!(sequences, 11_111);
    }
}
