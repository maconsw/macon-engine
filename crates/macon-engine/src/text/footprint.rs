//! Kế toán bộ nhớ THẬT của một bố cục chữ (ADR 0017 QĐ-13): cộng dung lượng các vùng nhớ bố cục
//! giữ, đọc từ chính dữ liệu (dung lượng `Vec` của dòng, glyph đã shape, glyph đã dàn, điểm dừng
//! caret, độ dài chuỗi), cộng phần đầu `Arc` và một phụ phí cố định mỗi khối cấp phát.
//!
//! Không đếm được bằng bộ cấp phát (cấm `unsafe`, chưa thêm crate: ADR 0017 Q7), nên đây vẫn là
//! đếm theo cấu trúc, có sai số so với RSS. Sai số đo được (theo bộ chuỗi cố định) ghi ở
//! `docs/research/r0-mem.md`. Những gì KHÔNG thấy được: dung lượng dư của `String` trong dòng
//! (chỉ đọc được độ dài), nút cây của `AttrsList` (ước lượng), bộ nhớ bộ cấp phát giữ lại.

use std::mem::size_of;
use std::ops::Range;
use std::sync::{Arc, OnceLock};

use cosmic_text::{
    AttrsOwned, Buffer, BufferLine, GlyphDecorationData, LayoutGlyph, LayoutLine, ShapeGlyph,
    ShapeSpan, ShapeWord,
};

use super::caret::LineStops;
use super::{PlacedGlyph, Span, TextLayout};

/// Phụ phí mỗi khối cấp phát (đầu khối và căn lề 16 byte của bộ cấp phát thường gặp), byte. Là
/// hằng ước lượng; phần sai số còn lại nằm trong `ε` đo ở `docs/research/r0-mem.md`.
pub(super) const ALLOC_OVERHEAD: usize = 16;

/// Phần đầu của `Arc` (bộ đếm mạnh và yếu).
const ARC_HEADER: usize = 2 * size_of::<usize>();

/// Số mục tối đa một nút lá của `BTreeMap` (cây của `AttrsList`).
const BTREE_NODE_ENTRIES: usize = 11;

/// Byte của một khối `capacity` phần tử `T` trên heap (0 nếu không cấp phát).
const fn heap<T>(capacity: usize) -> usize {
    if capacity == 0 || size_of::<T>() == 0 {
        0
    } else {
        capacity * size_of::<T>() + ALLOC_OVERHEAD
    }
}

/// Byte của một `Arc` có phần dữ liệu `payload` byte (luôn cấp phát, kể cả lát rỗng).
const fn arc(payload: usize) -> usize {
    ARC_HEADER + payload + ALLOC_OVERHEAD
}

/// Byte heap của một dòng của bộ đệm cosmic-text: chuỗi, thuộc tính, kết quả shape và dàn dòng.
fn line_bytes(line: &BufferLine) -> usize {
    // `String` của dòng: chỉ đọc được độ dài (cosmic-text dựng từ chuỗi vừa khít).
    let mut total = heap::<u8>(line.text().len());
    let attrs = line.attrs_list().spans_iter().count();
    if attrs > 0 {
        let per = size_of::<Range<usize>>() + size_of::<AttrsOwned>();
        total += attrs * per + attrs.div_ceil(BTREE_NODE_ENTRIES) * (ALLOC_OVERHEAD + 2 * 8);
    }
    if let Some(shape) = line.shape_opt() {
        total += heap::<ShapeSpan>(shape.spans.capacity());
        for span in &shape.spans {
            total += heap::<ShapeWord>(span.words.capacity());
            total += heap::<(Range<usize>, GlyphDecorationData)>(span.decoration_spans.capacity());
            for word in &span.words {
                total += heap::<ShapeGlyph>(word.glyphs.capacity());
            }
        }
    }
    if let Some(layout) = line.layout_opt() {
        total += heap::<LayoutLine>(layout.capacity());
        for laid in layout {
            total += heap::<LayoutGlyph>(laid.glyphs.capacity());
        }
    }
    total
}

/// Byte của bộ đệm cosmic-text (kể cả `Arc` bọc nó).
fn buffer_bytes(buffer: &Buffer) -> usize {
    arc(size_of::<Buffer>())
        + heap::<BufferLine>(buffer.lines.capacity())
        + buffer.lines.iter().map(line_bytes).sum::<usize>()
}

/// Byte của phần bố cục có ngay khi shape xong (không gồm phần lười: glyph đã dàn, điểm dừng caret).
pub(super) fn base_bytes(layout: &TextLayout) -> usize {
    buffer_bytes(&layout.buffer)
        + arc(layout.text.len())
        + arc(size_of::<OnceLock<Vec<LineStops>>>())
        + arc(layout.spans.len() * size_of::<Span>())
        + arc(layout.line_starts.len() * size_of::<usize>())
        + arc(size_of::<OnceLock<Arc<[PlacedGlyph]>>>())
}

/// Byte của glyph đã dàn khi có `glyphs` glyph (`Arc<[PlacedGlyph]>`).
pub(super) const fn placed_bytes(glyphs: usize) -> usize {
    arc(glyphs * size_of::<PlacedGlyph>())
}

/// Byte của glyph đã dàn nếu đã dựng, ngược lại `None`.
pub(super) fn placed_built(layout: &TextLayout) -> Option<usize> {
    layout.placed.get().map(|placed| placed_bytes(placed.len()))
}

/// Byte của điểm dừng caret nếu đã dựng, ngược lại `None`.
pub(super) fn stops_built(layout: &TextLayout) -> Option<usize> {
    layout.stops.get().map(|lines| {
        heap::<LineStops>(lines.capacity())
            + lines
                .iter()
                .map(|l| {
                    let cap = l.stops_capacity();
                    if cap == 0 {
                        0
                    } else {
                        cap * LineStops::STOP_SIZE + ALLOC_OVERHEAD
                    }
                })
                .sum::<usize>()
    })
}
