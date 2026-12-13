//! Bộ nhớ đệm các bố cục đã shape: LRU bảng băm (vùng chính) cộng vùng thử nhỏ cho chuỗi thấy lần
//! đầu khi đã đầy; giới hạn tổng theo số mục và theo byte; tra cứu không cấp phát.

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
/// chi phí); mỗi tổ hợp chuỗi, span, cỡ, họ font, `max_width` và scale là một mục riêng; vùng thử
/// ([`PROBATION_CAP`] mục) nằm TRONG các giới hạn này. Tập làm việc duyệt tuần tự theo vòng mà vượt
/// sức chứa thì không có bảo đảm trúng: có thể trúng một phần ở vài vòng đầu nhưng về lâu dài có
/// thể trượt gần như mọi lần, như LRU.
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
/// loại mục cũ nhất đều O(1). Hết chỗ (quá `max_entries` mục hoặc quá `max_bytes` byte ước lượng)
/// thì loại mục dùng lâu nhất. Là một vùng của [`ScanResistantCache`] (vùng chính hoặc vùng thử).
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

impl LayoutCache {
    /// Cache LRU với giới hạn số mục và byte ước lượng cho trước.
    pub(super) fn with_limits(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            map: HashMap::default(),
            slots: Vec::new(),
            free: Vec::new(),
            head: NIL,
            tail: NIL,
            len: 0,
            bytes: 0,
            max_entries,
            max_bytes,
        }
    }

    /// Chỉ số ô chứa `key`, không cấp phát.
    fn find(&self, key: &LayoutKey<'_>) -> Option<u32> {
        let slots = &self.slots;
        self.map.get(&key.hash)?.iter().copied().find(|&i| {
            slots[i as usize]
                .entry
                .as_ref()
                .is_some_and(|e| e.matches(key))
        })
    }

    /// Lấy bố cục của `key` ra khỏi cache (mục bị xoá), không cấp phát.
    pub(super) fn take(&mut self, key: &LayoutKey<'_>) -> Option<TextLayout> {
        let index = self.find(key)?;
        self.detach(index).map(|entry| entry.layout)
    }

    /// Bố cục đã lưu cho `key` (đánh dấu vừa dùng), không cấp phát.
    pub(super) fn get(&mut self, key: &LayoutKey<'_>) -> Option<TextLayout> {
        let index = self.find(key)?;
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
        if self.tail != NIL {
            drop(self.detach(self.tail));
        }
    }

    /// Tháo ô `index` (đang dùng) khỏi danh sách, bảng băm và bộ đếm; trả mục của nó.
    fn detach(&mut self, index: u32) -> Option<Entry> {
        self.unlink(index);
        let slot = &mut self.slots[index as usize];
        let hash = slot.hash;
        let entry = slot.entry.take();
        if let Some(entry) = &entry {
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
        entry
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
    pub(super) fn len(&self) -> usize {
        self.len
    }

    /// Tổng bộ nhớ ước lượng đang giữ.
    pub(super) fn bytes(&self) -> usize {
        self.bytes
    }
}

/// Số bit của một thế hệ bộ lọc "đã thấy" (8 KiB).
const SEEN_BITS: usize = 1 << 16;

/// Số lần đánh dấu của một thế hệ; hết thì thế hệ cũ bị bỏ và bắt đầu thế hệ mới.
pub(super) const SEEN_GENERATION: usize = 4096;

/// Bộ lọc bit "khoá đã thấy" kiểu Bloom (hai bit mỗi khoá, lấy từ giá trị băm), hai thế hệ cố
/// định cấp phát một lần (16 KiB), không cấp phát theo khung. Nhớ các khoá được đánh dấu trong
/// `SEEN_GENERATION` đến `2 x SEEN_GENERATION` lần đánh dấu gần nhất. Không bao giờ báo nhầm "chưa
/// thấy" trong khoảng nhớ đó, nhưng có thể báo nhầm "đã thấy" cho khoá chưa từng đánh dấu: với `k` = 2
/// bit, `m` = 65536 bit và `n` = 4096 khoá mỗi thế hệ, xác suất là `(1 - e^(-k n / m))^k` = khoảng
/// 1,4% khi chỉ một thế hệ đầy (vừa sang thế hệ mới), tối đa khoảng 2,7% khi cả hai thế hệ đầy
/// (`contains` hỏi cả hai). Báo nhầm không làm sai kết quả, nhưng khoá đó được nhận thẳng vào vùng
/// chính và (khi cache đã đầy) loại thêm một mục cũ nhất của vùng chính, xem [`ScanResistantCache`].
pub(super) struct SeenFilter {
    current: Box<[u64]>,
    previous: Box<[u64]>,
    marks: usize,
}

impl SeenFilter {
    pub(super) fn new() -> Self {
        Self {
            current: vec![0; SEEN_BITS / 64].into_boxed_slice(),
            previous: vec![0; SEEN_BITS / 64].into_boxed_slice(),
            marks: 0,
        }
    }

    /// Hai vị trí bit của khoá: nửa thấp và nửa cao của giá trị băm.
    fn bits(hash: u64) -> [usize; 2] {
        [hash as usize % SEEN_BITS, (hash >> 32) as usize % SEEN_BITS]
    }

    fn has(words: &[u64], hash: u64) -> bool {
        Self::bits(hash)
            .iter()
            .all(|&b| words[b / 64] & (1 << (b % 64)) != 0)
    }

    pub(super) fn contains(&self, hash: u64) -> bool {
        Self::has(&self.current, hash) || Self::has(&self.previous, hash)
    }

    pub(super) fn mark(&mut self, hash: u64) {
        if self.marks == SEEN_GENERATION {
            std::mem::swap(&mut self.current, &mut self.previous);
            self.current.fill(0);
            self.marks = 0;
        }
        for b in Self::bits(hash) {
            self.current[b / 64] |= 1 << (b % 64);
        }
        self.marks += 1;
    }

    fn clear(&mut self) {
        self.current.fill(0);
        self.previous.fill(0);
        self.marks = 0;
    }
}

/// Bộ nhớ đệm bố cục của [`TextSystem`](super::TextSystem): vùng chính LRU cộng vùng thử nhỏ, giảm
/// (KHÔNG loại bỏ hoàn toàn) việc "quét" (chuỗi chỉ dùng một lần) làm xáo vùng chính.
///
/// - Còn chỗ (tổng hai vùng dưới `max_entries` mục và `max_bytes` byte ước lượng): mục mới vào
///   thẳng vùng chính, như LRU thường.
/// - Đã đầy: khoá thấy lần đầu (theo [`SeenFilter`]) vào vùng thử (LRU, tối đa
///   [`PROBATION_CAP`] mục và [`PROBATION_MAX_BYTES`] byte) và được đánh dấu; vùng thử lớn lên thì
///   lấy chỗ của mục cũ nhất vùng chính, đủ cỡ thì tự loại mục cũ nhất của nó. Trúng ở vùng thử thì
///   mục lên vùng chính. Khoá đã thấy mà trượt (bị đẩy khỏi vùng thử trước khi dùng lại, vd. màn
///   hình mới nhiều chuỗi hơn vùng thử) vào thẳng vùng chính.
///
/// Lý do (đo ở `docs/research/term-grid-bench.md`): khi chữ đổi mỗi khung, LRU thường loại mỗi lần
/// một bố cục đã nguội từ hàng chục MiB trước, và bộ cấp phát dùng lại vùng nhớ nguội đó; dàn chữ
/// chậm thêm 7-14%. Ở đây chữ dùng một lần chủ yếu xoay vòng trong vùng thử nhỏ (vùng nhớ còn nóng).
///
/// Vùng chính KHÔNG được bảo đảm giữ nguyên khi cache đã đầy; mức mất tối đa:
/// - Lúc vùng thử lớn lên (một lần, tới [`PROBATION_CAP`] mục hoặc [`PROBATION_MAX_BYTES`] byte),
///   `fit` loại mục cũ nhất của vùng chính để nhường chỗ: tối đa [`PROBATION_CAP`] mục
///   (nếu giới hạn mục chặn trước) hoặc phần byte tương ứng, tối đa [`PROBATION_MAX_BYTES`] byte (nếu
///   giới hạn byte chặn trước). Vùng thử đã đủ cỡ thì tự loại mục của nó, vùng chính không mất thêm.
/// - Mỗi khoá vào thẳng vùng chính khi đã đầy (khoá thật sự đã thấy mà bị đẩy khỏi vùng thử, hoặc
///   khoá chưa từng thấy mà [`SeenFilter`] báo nhầm) loại thêm đúng một mục cũ nhất của vùng chính
///   (nhiều hơn nếu mục mới lớn hơn mục bị loại, vì giới hạn byte). Với khoá chưa từng thấy, xác suất
///   này là khoảng 1,4-2,7% mỗi lần chèn mới (xem [`SeenFilter`]): churn kéo dài thì cứ 100 chuỗi
///   mới loại trung bình 1,4-2,7 mục cũ của vùng chính, và về lâu dài mọi mục không được tra lại
///   đều bị thay dần. Mục được tra mỗi khung luôn ở đầu LRU nên không bị loại theo đường này.
///
/// Giới hạn `max_entries`/`max_bytes` áp cho TỔNG hai vùng. Tất định: không phụ thuộc thời gian
/// hay địa chỉ bộ nhớ.
pub(super) struct ScanResistantCache {
    main: LayoutCache,
    probation: LayoutCache,
    seen: SeenFilter,
    max_entries: usize,
    max_bytes: usize,
}

/// Số mục tối đa của vùng thử.
pub(super) const PROBATION_CAP: usize = 64;

/// Bộ nhớ ước lượng tối đa của vùng thử (tính bằng [`estimated_cost`]).
pub(super) const PROBATION_MAX_BYTES: usize = 4 * 1024 * 1024;

impl Default for ScanResistantCache {
    fn default() -> Self {
        Self::with_limits(
            LAYOUT_CACHE_CAP,
            LAYOUT_CACHE_MAX_BYTES,
            PROBATION_CAP,
            PROBATION_MAX_BYTES,
        )
    }
}

impl ScanResistantCache {
    /// Cache với giới hạn tổng và giới hạn vùng thử cho trước (test dùng giới hạn nhỏ).
    pub(super) fn with_limits(
        max_entries: usize,
        max_bytes: usize,
        probation_entries: usize,
        probation_bytes: usize,
    ) -> Self {
        Self {
            main: LayoutCache::with_limits(max_entries, max_bytes),
            probation: LayoutCache::with_limits(probation_entries, probation_bytes),
            seen: SeenFilter::new(),
            max_entries,
            max_bytes,
        }
    }

    /// Bố cục đã lưu cho `key`, không cấp phát. Trúng ở vùng thử thì mục lên vùng chính.
    pub(super) fn get(&mut self, key: &LayoutKey<'_>) -> Option<TextLayout> {
        if let Some(hit) = self.main.get(key) {
            return Some(hit);
        }
        let layout = self.probation.take(key)?;
        // Mục chuyển vùng: tổng không đổi và vùng chính còn ít hơn tổng, nên không loại gì.
        self.main.insert(key, layout.clone());
        Some(layout)
    }

    /// Lưu `layout` cho `key` (giả định `get` vừa trượt) theo quy tắc ở tài liệu kiểu, rồi loại
    /// mục cũ cho đến khi tổng vừa cả hai giới hạn.
    pub(super) fn insert(&mut self, key: &LayoutKey<'_>, layout: TextLayout) {
        let incoming = estimated_cost(layout.text.len(), layout.spans.len());
        let room = self.len() < self.max_entries && self.bytes() + incoming <= self.max_bytes;
        if room || self.seen.contains(key.hash) {
            self.main.insert(key, layout);
            self.fit(true);
        } else {
            self.seen.mark(key.hash);
            self.probation.insert(key, layout);
            self.fit(false);
        }
    }

    /// Loại mục cũ nhất của vùng chính, rồi của vùng thử, cho đến khi tổng vừa giới hạn; không
    /// loại mục vừa chèn (ở vùng chính nếu `new_in_main`, ngược lại ở vùng thử).
    fn fit(&mut self, new_in_main: bool) {
        let keep = usize::from(new_in_main);
        while self.over() && self.main.len() > keep {
            self.main.evict_oldest();
        }
        let keep = usize::from(!new_in_main);
        while self.over() && self.probation.len() > keep {
            self.probation.evict_oldest();
        }
    }

    fn over(&self) -> bool {
        self.len() > self.max_entries || self.bytes() > self.max_bytes
    }

    pub(super) fn clear(&mut self) {
        self.main.clear();
        self.probation.clear();
        self.seen.clear();
    }

    /// Số mục đang giữ (hai vùng).
    pub(super) fn len(&self) -> usize {
        self.main.len() + self.probation.len()
    }

    /// Tổng bộ nhớ ước lượng đang giữ (hai vùng).
    pub(super) fn bytes(&self) -> usize {
        self.main.bytes() + self.probation.bytes()
    }

    /// Số mục ở vùng thử.
    #[cfg(test)]
    pub(super) fn probation_len(&self) -> usize {
        self.probation.len()
    }
}
