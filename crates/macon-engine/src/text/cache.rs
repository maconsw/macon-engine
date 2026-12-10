//! Bộ nhớ đệm LRU các bố cục đã shape.

use super::{FontFamily, Span, TextLayout, TextStyle};

/// Số bố cục tối đa giữ trong bộ nhớ đệm của một [`TextSystem`].
pub(super) const LAYOUT_CACHE_CAP: usize = 64;

/// Văn bản dài hơn (byte) thì không đưa vào bộ nhớ đệm.
pub(super) const LAYOUT_CACHE_MAX_TEXT: usize = 16 * 1024;

/// Một [`Span`] ở dạng so sánh được: (đầu, cuối, bit của cỡ, bit của màu).
type SpanKey = (usize, usize, Option<u32>, Option<[u32; 4]>);

/// Khoá bộ nhớ đệm: mọi thứ ảnh hưởng đến kết quả shaping/bố cục (số thực so theo bit).
#[derive(Clone, PartialEq, Eq)]
pub(super) struct LayoutKey {
    text: String,
    size: u32,
    family: FontFamily,
    max_width: Option<u32>,
    spans: Vec<SpanKey>,
    scale: u32,
}

impl LayoutKey {
    pub(super) fn new(text: &str, style: &TextStyle, spans: &[Span], scale: f32) -> Self {
        Self {
            text: text.to_owned(),
            size: style.size.to_bits(),
            family: style.family,
            max_width: style.max_width.map(f32::to_bits),
            spans: spans
                .iter()
                .map(|s| {
                    (
                        s.range.start,
                        s.range.end,
                        s.size.map(f32::to_bits),
                        s.color.map(|c| [c.r, c.g, c.b, c.a].map(f32::to_bits)),
                    )
                })
                .collect(),
            scale: scale.to_bits(),
        }
    }
}

/// Bộ nhớ đệm LRU nhỏ các bố cục đã shape (mới dùng nhất đứng cuối).
#[derive(Default)]
pub(super) struct LayoutCache {
    entries: Vec<(LayoutKey, TextLayout)>,
}

impl LayoutCache {
    pub(super) fn get(&mut self, key: &LayoutKey) -> Option<TextLayout> {
        let i = self.entries.iter().position(|(k, _)| k == key)?;
        let entry = self.entries.remove(i);
        let layout = entry.1.clone();
        self.entries.push(entry);
        Some(layout)
    }

    pub(super) fn insert(&mut self, key: LayoutKey, layout: TextLayout) {
        if self.entries.len() >= LAYOUT_CACHE_CAP {
            self.entries.remove(0);
        }
        self.entries.push((key, layout));
    }

    pub(super) fn clear(&mut self) {
        self.entries.clear();
    }
}
