//! Bộ nhớ đệm LRU các bố cục đã shape: bảng băm, giới hạn theo số mục và theo byte; tra cứu không cấp phát.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hash, Hasher};

use super::{FontFamily, Span, TextLayout, TextStyle};

/// Số bố cục tối đa giữ trong bộ nhớ đệm của một [`TextSystem`].
pub(super) const LAYOUT_CACHE_CAP: usize = 2048;

/// Tổng bộ nhớ ƯỚC LƯỢNG tối đa của các bố cục trong bộ nhớ đệm (giới hạn thứ hai, cạnh số mục);
/// tính bằng [`estimated_cost`]. Là trần của BỘ ĐẾM ước lượng, không phải trần RSS: đo thực tế ở
/// chuỗi dài cao hơn ước lượng khoảng 1,8 lần (xem `estimated_cost`), nên 32 MiB tương ứng khoảng
/// 55-60 MiB thật, chưa kể glyph đã dàn.
///
/// Sức chứa thực tế = min([`LAYOUT_CACHE_CAP`], `LAYOUT_CACHE_MAX_BYTES` / chi phí một mục), với chi
/// phí một mục = [`estimated_cost`] (6 KiB + 192 B x byte chuỗi + `size_of::<Span>()` x số span).
/// Với chuỗi không span: khoảng 1500 mục ở 80 byte, 750 ở 200 byte, 86 ở 2000 byte, 10 ở 16 KiB.
/// Điều kiện: các số này chỉ đúng cho độ dài chuỗi điển hình đó (tập lẫn dài ngắn thì tính bằng tổng
/// chi phí); mỗi tổ hợp chuỗi, span, cỡ, họ font, `max_width` và scale là một mục riêng; tập làm việc
/// duyệt tuần tự theo vòng mà vượt sức chứa thì LRU loại đúng mục sắp cần và mọi lần tra đều trượt
/// (vách LRU, không suy giảm êm).
pub(super) const LAYOUT_CACHE_MAX_BYTES: usize = 32 * 1024 * 1024;

/// Bộ nhớ cố định ước lượng của một mục (bộ đệm cosmic-text, bảng dòng, `Arc`), byte.
const ENTRY_OVERHEAD: usize = 6 * 1024;

/// Bộ nhớ ước lượng mỗi byte chuỗi nguồn (glyph, từ, run đã shape), byte.
const BYTES_PER_TEXT_BYTE: usize = 192;

/// Bộ nhớ ước lượng của một bố cục từ độ dài chuỗi nguồn và số span. Hệ số lấy từ phép đo ban đầu
/// (làm việc ở `docs/research/term-grid-bench.md`) và là bậc độ lớn, KHÔNG chính xác: đo lại từng
/// trường hợp trong tiến trình riêng (không span) cho ~12 KB (chuỗi 20 byte), ~76 KB (200 byte),
/// ~709 KB (2000 byte), tức thực tế cao hơn ước lượng khoảng 1,2-1,8 lần ở chuỗi dài. Chỉ đếm byte
/// chuỗi nguồn (không có hệ số này) sẽ đánh giá thấp hơn hai bậc độ lớn.
///
/// Mỗi span cộng thêm `size_of::<Span>()` (mảng span của bố cục, biết ngay lúc chèn). Glyph đã
/// dàn (`placed`, dựng lười ở lần vẽ đầu, sau khi chèn) và điểm dừng caret (`stops`, lười) KHÔNG
/// được cộng: đếm chúng phải cập nhật lại bộ đếm sau khi chèn. Vì vậy đây là ước lượng của phần
/// bố cục đã shape cộng span, KHÔNG phải trần bộ nhớ thật (RSS) và có thể thấp hơn thực tế, nhất
/// là với bố cục đã vẽ.
pub(super) const fn estimated_cost(text_len: usize, span_count: usize) -> usize {
    ENTRY_OVERHEAD + text_len * BYTES_PER_TEXT_BYTE + span_count * std::mem::size_of::<Span>()
}

/// Văn bản dài hơn (byte) thì không đưa vào bộ nhớ đệm.
pub(super) const LAYOUT_CACHE_MAX_TEXT: usize = 16 * 1024;

/// Bộ băm nhanh kiểu Fx (nhân và xoay), cố định hạt giống. Khoá chỉ là dữ liệu của chính app và mỗi
/// ô chứa danh sách so sánh đầy đủ, nên va chạm cố ý chỉ làm chậm một ô (tối đa vài nghìn lần so
/// sánh), không làm sai kết quả.
struct FxHasher(u64);

const FX_SEED: u64 = 0x51_7c_c1_b7_27_22_0a_95;

impl FxHasher {
    fn add(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(FX_SEED);
    }
}

impl Hasher for FxHasher {
    fn write(&mut self, bytes: &[u8]) {
        let (chunks, rest) = bytes.as_chunks::<8>();
        for chunk in chunks {
            self.add(u64::from_le_bytes(*chunk));
        }
        if !rest.is_empty() {
            let mut last = [0_u8; 8];
            last[..rest.len()].copy_from_slice(rest);
            // Cộng thêm độ dài phần dư để "a" và "a\0" không trùng.
            self.add(u64::from_le_bytes(last) ^ ((rest.len() as u64) << 56));
        }
    }

    fn write_u8(&mut self, n: u8) {
        self.add(u64::from(n));
    }

    fn write_u32(&mut self, n: u32) {
        self.add(u64::from(n));
    }

    fn write_u64(&mut self, n: u64) {
        self.add(n);
    }

    fn write_usize(&mut self, n: usize) {
        self.add(n as u64);
    }

    fn finish(&self) -> u64 {
        // Trộn bit cao xuống bit thấp: bảng băm dùng bit thấp để chọn ô.
        let h = self.0;
        (h ^ (h >> 32)).wrapping_mul(FX_SEED) ^ (h >> 29)
    }
}

/// Bộ băm "giữ nguyên" cho khoá `u64` đã là giá trị băm.
#[derive(Default)]
struct PassThrough(u64);

impl Hasher for PassThrough {
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = self.0.rotate_left(8) ^ u64::from(b);
        }
    }

    fn write_u64(&mut self, n: u64) {
        self.0 = n;
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

/// Khoá tra cứu: mượn chuỗi và span của người gọi nên dựng khoá không cấp phát. Gồm mọi thứ ảnh
/// hưởng đến kết quả shaping/bố cục (số thực so theo bit).
pub(super) struct LayoutKey<'a> {
    text: &'a str,
    spans: &'a [Span],
    size: u32,
    family: FontFamily,
    max_width: Option<u32>,
    scale: u32,
    hash: u64,
}

impl<'a> LayoutKey<'a> {
    pub(super) fn new(text: &'a str, style: &TextStyle, spans: &'a [Span], scale: f32) -> Self {
        let mut key = Self {
            text,
            spans,
            size: style.size.to_bits(),
            family: style.family,
            max_width: style.max_width.map(f32::to_bits),
            scale: scale.to_bits(),
            hash: 0,
        };
        key.hash = key.hash_all();
        key
    }

    /// Khoá giữ nguyên mọi trường nhưng dùng giá trị băm `hash` ghi tay, để test ép nhiều khoá khác
    /// nhau vào cùng một ô và kiểm nhánh so sánh đầy đủ.
    #[cfg(test)]
    pub(super) fn with_hash(mut self, hash: u64) -> Self {
        self.hash = hash;
        self
    }

    /// Giá trị băm hiện tại của khoá.
    #[cfg(test)]
    pub(super) fn hash_value(&self) -> u64 {
        self.hash
    }

    /// Băm mọi trường. `family` chỉ băm loại (không băm id font): hai `Font(id)` khác nhau rơi vào
    /// cùng ô và được phân biệt bằng so sánh đầy đủ.
    fn hash_all(&self) -> u64 {
        let mut h = FxHasher(0);
        h.write(self.text.as_bytes());
        h.write_u8(0xff);
        h.write_u32(self.size);
        std::mem::discriminant(&self.family).hash(&mut h);
        match self.max_width {
            Some(w) => h.write_u64(u64::from(w) | 1 << 32),
            None => h.write_u64(0),
        }
        h.write_u32(self.scale);
        h.write_usize(self.spans.len());
        for span in self.spans {
            h.write_usize(span.range.start);
            h.write_usize(span.range.end);
            h.write_u64(span.size.map_or(0, |s| u64::from(s.to_bits()) | 1 << 32));
            if let Some(c) = span.color {
                h.write_u64(1);
                for v in [c.r, c.g, c.b, c.a] {
                    h.write_u32(v.to_bits());
                }
            } else {
                h.write_u64(0);
            }
        }
        h.finish()
    }
}

/// Hai danh sách span bằng nhau (số thực so theo bit, như khi băm).
fn same_spans(a: &[Span], b: &[Span]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            x.range == y.range
                && x.size.map(f32::to_bits) == y.size.map(f32::to_bits)
                && x.color.map(|c| [c.r, c.g, c.b, c.a].map(f32::to_bits))
                    == y.color.map(|c| [c.r, c.g, c.b, c.a].map(f32::to_bits))
        })
}

/// Một mục: bố cục kèm các trường của khoá không có sẵn trong `TextLayout` (chuỗi, span và scale
/// được lấy từ chính bố cục nên không giữ bản sao nào thêm).
struct Entry {
    size: u32,
    family: FontFamily,
    max_width: Option<u32>,
    layout: TextLayout,
}

impl Entry {
    fn matches(&self, key: &LayoutKey<'_>) -> bool {
        self.size == key.size
            && self.family == key.family
            && self.max_width == key.max_width
            && self.layout.scale.to_bits() == key.scale
            && *self.layout.text == *key.text
            && same_spans(&self.layout.spans, key.spans)
    }

    /// Bộ nhớ ước lượng tính vào giới hạn thứ hai.
    fn bytes(&self) -> usize {
        estimated_cost(self.layout.text.len(), self.layout.spans.len())
    }
}

/// Chỉ số "không có" trong danh sách liên kết.
const NIL: u32 = u32::MAX;

/// Ô trong bảng phẳng: mục (hoặc trống) và hai đầu danh sách liên kết theo thứ tự dùng.
struct Slot {
    entry: Option<Entry>,
    hash: u64,
    /// Mục dùng gần hơn (về phía đầu danh sách).
    newer: u32,
    /// Mục dùng lâu hơn (về phía đuôi danh sách).
    older: u32,
}

/// Bộ nhớ đệm LRU các bố cục đã shape. Các mục nằm trong một bảng phẳng nối thành danh sách theo
/// thứ tự dùng (mới nhất ở đầu), bảng băm ánh xạ giá trị băm của khoá tới các chỉ số ô (mỗi ô băm
/// một danh sách nhỏ để so sánh đầy đủ khi trùng băm). Trúng cache không cấp phát; tra, chạm và
/// loại mục cũ nhất đều O(1). Hết chỗ (quá `LAYOUT_CACHE_CAP` mục hoặc quá
/// `LAYOUT_CACHE_MAX_BYTES` byte ước lượng) thì loại mục dùng lâu nhất.
pub(super) struct LayoutCache {
    map: HashMap<u64, Vec<u32>, BuildHasherDefault<PassThrough>>,
    slots: Vec<Slot>,
    free: Vec<u32>,
    head: u32,
    tail: u32,
    len: usize,
    bytes: usize,
    max_entries: usize,
    max_bytes: usize,
}

impl Default for LayoutCache {
    fn default() -> Self {
        Self {
            map: HashMap::default(),
            slots: Vec::new(),
            free: Vec::new(),
            head: NIL,
            tail: NIL,
            len: 0,
            bytes: 0,
            max_entries: LAYOUT_CACHE_CAP,
            max_bytes: LAYOUT_CACHE_MAX_BYTES,
        }
    }
}

impl LayoutCache {
    /// Cache với giới hạn tuỳ ý, để test không phải dựng hàng nghìn bố cục.
    #[cfg(test)]
    pub(super) fn with_limits(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            max_entries,
            max_bytes,
            ..Self::default()
        }
    }

    /// Bố cục đã lưu cho `key` (đánh dấu vừa dùng), không cấp phát.
    pub(super) fn get(&mut self, key: &LayoutKey<'_>) -> Option<TextLayout> {
        let slots = &self.slots;
        let index = *self.map.get(&key.hash)?.iter().find(|&&i| {
            slots[i as usize]
                .entry
                .as_ref()
                .is_some_and(|e| e.matches(key))
        })?;
        self.unlink(index);
        self.link_front(index);
        self.slots[index as usize]
            .entry
            .as_ref()
            .map(|e| e.layout.clone())
    }

    /// Lưu `layout` cho `key` (giả định `get` vừa trượt), loại các mục cũ nhất cho đến khi vừa cả
    /// hai giới hạn.
    pub(super) fn insert(&mut self, key: &LayoutKey<'_>, layout: TextLayout) {
        let incoming = estimated_cost(layout.text.len(), layout.spans.len());
        while self.len > 0
            && (self.len >= self.max_entries || self.bytes + incoming > self.max_bytes)
        {
            self.evict_oldest();
        }
        let entry = Entry {
            size: key.size,
            family: key.family,
            max_width: key.max_width,
            layout,
        };
        let slot = Slot {
            entry: Some(entry),
            hash: key.hash,
            newer: NIL,
            older: NIL,
        };
        let index = match self.free.pop() {
            Some(i) => {
                self.slots[i as usize] = slot;
                i
            }
            None => {
                self.slots.push(slot);
                u32::try_from(self.slots.len() - 1).expect("cache slots fit in u32")
            }
        };
        self.link_front(index);
        self.map.entry(key.hash).or_default().push(index);
        self.len += 1;
        self.bytes += incoming;
    }

    /// Tháo ô `index` khỏi danh sách liên kết.
    fn unlink(&mut self, index: u32) {
        let (newer, older) = {
            let slot = &self.slots[index as usize];
            (slot.newer, slot.older)
        };
        if newer == NIL {
            self.head = older;
        } else {
            self.slots[newer as usize].older = older;
        }
        if older == NIL {
            self.tail = newer;
        } else {
            self.slots[older as usize].newer = newer;
        }
    }

    /// Đặt ô `index` (đã tháo) lên đầu danh sách: mục dùng mới nhất.
    fn link_front(&mut self, index: u32) {
        let old_head = self.head;
        {
            let slot = &mut self.slots[index as usize];
            slot.newer = NIL;
            slot.older = old_head;
        }
        if old_head == NIL {
            self.tail = index;
        } else {
            self.slots[old_head as usize].newer = index;
        }
        self.head = index;
    }

    /// Loại mục dùng lâu nhất (đuôi danh sách).
    fn evict_oldest(&mut self) {
        let index = self.tail;
        if index == NIL {
            return;
        }
        self.unlink(index);
        let slot = &mut self.slots[index as usize];
        let hash = slot.hash;
        if let Some(entry) = slot.entry.take() {
            self.bytes -= entry.bytes();
        }
        if let Some(bucket) = self.map.get_mut(&hash) {
            if let Some(at) = bucket.iter().position(|&i| i == index) {
                bucket.swap_remove(at);
            }
            if bucket.is_empty() {
                self.map.remove(&hash);
            }
        }
        self.free.push(index);
        self.len -= 1;
    }

    pub(super) fn clear(&mut self) {
        self.map.clear();
        self.slots.clear();
        self.free.clear();
        self.head = NIL;
        self.tail = NIL;
        self.len = 0;
        self.bytes = 0;
    }

    /// Số mục đang giữ.
    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.len
    }

    /// Tổng bộ nhớ ước lượng đang giữ.
    #[cfg(test)]
    pub(super) fn bytes(&self) -> usize {
        self.bytes
    }
}
