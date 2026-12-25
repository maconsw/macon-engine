//! Bộ nhớ đệm các bố cục đã shape: LRU bảng băm (vùng chính) cộng vùng thử nhỏ cho chuỗi thấy lần
//! đầu khi đã đầy; giới hạn tổng theo số mục và theo byte thật; tra cứu không cấp phát. Gắn sổ cái
//! bộ nhớ (ADR 0017 QĐ-12) thì đặt trước byte trước khi lưu mục, tự đuổi LRU khi bị từ chối, và vẫn
//! bị từ chối thì không lưu.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hash, Hasher};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::footprint::{ALLOC_OVERHEAD, base_bytes, placed_built, placed_bytes, stops_built};
use super::{FontFamily, FontStyle, FontWeight, Span, TextAlign, TextLayout, TextStyle};
use crate::memory::{CacheDesc, CacheError, CacheKind, CacheLink, MemoryLedger, Reservation};

/// Số bố cục tối đa giữ trong bộ nhớ đệm của một [`TextSystem`].
pub(super) const LAYOUT_CACHE_CAP: usize = 2048;

/// Tổng bộ nhớ tối đa (byte, theo kế toán thật của [`entry_bytes_of`]) của các bố cục trong bộ nhớ đệm
/// khi KHÔNG gắn sổ cái (giới hạn thứ hai, cạnh số mục). Gắn sổ cái (đường cửa sổ và headless) thì
/// giới hạn là hạn mức của cache trong sổ nếu nhỏ hơn: loại `TextLayout` có 32 MiB ở mọi hồ sơ cho
/// tới khi QĐ-13 xong (ADR 0017 Q11), nên mặc định hai giới hạn bằng nhau.
///
/// Từ R0-MEM con số này tính bằng byte THẬT đếm theo cấu trúc (glyph đã shape, dòng, glyph đã dàn,
/// điểm dừng caret; xem `footprint`), không còn là ước lượng theo độ dài chuỗi của #87. Sai số so với
/// RSS đo ở `docs/research/r0-mem.md`. Cùng con số 32 MiB nên chứa ít mục hơn trước khoảng bằng tỉ
/// lệ thật/ước lượng cũ.
///
/// Sức chứa thực tế = min([`LAYOUT_CACHE_CAP`], giới hạn byte / chi phí một mục). Mỗi tổ hợp chuỗi,
/// span, cỡ, họ font, `max_width` và scale là một mục riêng; vùng thử ([`PROBATION_CAP`] mục) nằm
/// TRONG các giới hạn này. Tập làm việc duyệt tuần tự theo vòng mà vượt sức chứa thì không có bảo
/// đảm trúng: có thể trúng một phần ở vài vòng đầu nhưng về lâu dài có thể trượt gần như mọi lần,
/// như LRU.
pub(super) const LAYOUT_CACHE_MAX_BYTES: usize = 32 * 1024 * 1024;

/// Phần cố định của một mục trong cấu trúc cache (ô trong bảng phẳng, mục bảng băm và danh sách chỉ
/// số của nó), byte.
const ENTRY_OVERHEAD: usize = std::mem::size_of::<Slot>()
    + (std::mem::size_of::<(u64, Vec<u32>)>() + 1) * 8 / 7
    + 4 * std::mem::size_of::<u32>()
    + ALLOC_OVERHEAD;

/// Byte thật (theo cấu trúc) của một mục giữ `layout`: phần đã shape, phần lười đã dựng (`placed`:
/// glyph đã dàn, `stops`: điểm dừng caret; `None` là chưa dựng) và phần cố định của cache.
fn entry_bytes_of(layout: &TextLayout, placed: Option<usize>, stops: Option<usize>) -> usize {
    ENTRY_OVERHEAD + base_bytes(layout) + placed.unwrap_or(0) + stops.unwrap_or(0)
}

/// [`entry_bytes_of`] với phần lười đọc từ chính `layout` (mô hình tham chiếu của test).
#[cfg(test)]
pub(super) fn entry_bytes(layout: &TextLayout) -> usize {
    entry_bytes_of(layout, placed_built(layout), stops_built(layout))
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
    weight: FontWeight,
    style: FontStyle,
    align: TextAlign,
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
            weight: style.weight,
            style: style.style,
            align: style.align,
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
        // Canh lề nằm ở 32 bit cao, `face_bits` không dùng tới: không thêm bước băm nào.
        h.write_u64(face_bits(Some(self.weight), Some(self.style)) | (self.align as u64) << 32);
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
            h.write_u64(face_bits(span.weight, span.style));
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

/// Độ đậm và kiểu nghiêng gói vào một từ để băm; `None` khác mọi giá trị có thật.
fn face_bits(weight: Option<FontWeight>, style: Option<FontStyle>) -> u64 {
    let weight = weight.map_or(0, |w| u64::from(w.value()));
    let style = style.map_or(0, |s| s as u64 + 1);
    weight << 8 | style
}

/// Hai danh sách span bằng nhau (số thực so theo bit, như khi băm).
fn same_spans(a: &[Span], b: &[Span]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            x.range == y.range
                && x.size.map(f32::to_bits) == y.size.map(f32::to_bits)
                && x.weight == y.weight
                && x.style == y.style
                && x.color.map(|c| [c.r, c.g, c.b, c.a].map(f32::to_bits))
                    == y.color.map(|c| [c.r, c.g, c.b, c.a].map(f32::to_bits))
        })
}

/// Một mục: bố cục kèm các trường của khoá không có sẵn trong `TextLayout` (chuỗi, span và scale
/// được lấy từ chính bố cục nên không giữ bản sao nào thêm), và byte đã tính cho nó.
struct Entry {
    size: u32,
    family: FontFamily,
    weight: FontWeight,
    style: FontStyle,
    align: TextAlign,
    max_width: Option<u32>,
    layout: TextLayout,
    /// Byte đã tính vào bộ đếm (và vào sổ cái nếu có): phần đã shape, phần cố định, phần lười đã thấy.
    bytes: usize,
    /// Glyph đã dàn đã được tính vào `bytes`.
    placed_counted: bool,
    /// Điểm dừng caret đã được tính vào `bytes`.
    stops_counted: bool,
}

impl Entry {
    fn new(key: &LayoutKey<'_>, layout: TextLayout) -> Self {
        // Byte và cờ "đã tính" lấy từ CÙNG một lần đọc mỗi phần lười: phần công bố giữa hai lần đọc
        // không thể bị đánh dấu đã tính mà chưa cộng.
        let placed = placed_built(&layout);
        let stops = stops_built(&layout);
        Self {
            size: key.size,
            family: key.family,
            weight: key.weight,
            style: key.style,
            align: key.align,
            max_width: key.max_width,
            bytes: entry_bytes_of(&layout, placed, stops),
            placed_counted: placed.is_some(),
            stops_counted: stops.is_some(),
            layout,
        }
    }

    fn matches(&self, key: &LayoutKey<'_>) -> bool {
        self.size == key.size
            && self.family == key.family
            && self.weight == key.weight
            && self.style == key.style
            && self.align == key.align
            && self.max_width == key.max_width
            && self.layout.scale.to_bits() == key.scale
            && *self.layout.text == *key.text
            && same_spans(&self.layout.spans, key.spans)
    }

    /// Byte của phần lười dựng SAU khi tính (ngoài đường `grow_placed`), và đánh dấu đã tính. O(1)
    /// nếu không có gì mới; điểm dừng caret mới dựng thì O(số dòng) một lần.
    fn newly_built_lazy(&mut self) -> usize {
        let mut extra = 0;
        if !self.placed_counted
            && let Some(bytes) = placed_built(&self.layout)
        {
            self.placed_counted = true;
            extra += bytes;
        }
        if !self.stops_counted
            && let Some(bytes) = stops_built(&self.layout)
        {
            self.stops_counted = true;
            extra += bytes;
        }
        self.bytes += extra;
        extra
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
/// loại mục cũ nhất đều O(1). Hết chỗ (quá `max_entries` mục hoặc quá `max_bytes` byte) thì loại mục
/// dùng lâu nhất. Là một vùng của [`ScanResistantCache`] (vùng chính hoặc vùng thử).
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
    /// Cache LRU với giới hạn số mục và byte cho trước.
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

    /// Lấy mục của `key` ra khỏi cache (mục bị xoá), không cấp phát.
    fn take(&mut self, key: &LayoutKey<'_>) -> Option<Entry> {
        let index = self.find(key)?;
        self.detach(index)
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

    /// Loại các mục cũ nhất cho đến khi thêm một mục `incoming` byte vừa cả hai giới hạn của vùng.
    fn make_room(&mut self, incoming: usize) {
        while self.len > 0
            && (self.len >= self.max_entries || self.bytes + incoming > self.max_bytes)
        {
            self.evict_oldest();
        }
    }

    /// Lưu `entry` dưới giá trị băm `hash` ở đầu danh sách, KHÔNG loại gì.
    fn insert_entry(&mut self, hash: u64, entry: Entry) {
        let bytes = entry.bytes;
        let slot = Slot {
            entry: Some(entry),
            hash,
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
        self.map.entry(hash).or_default().push(index);
        self.len += 1;
        self.bytes += bytes;
    }

    /// Lưu `layout` cho `key` (giả định `get` vừa trượt), loại các mục cũ nhất cho đến khi vừa cả
    /// hai giới hạn. Chỉ test dùng trực tiếp một vùng.
    #[cfg(test)]
    pub(super) fn insert(&mut self, key: &LayoutKey<'_>, layout: TextLayout) {
        let entry = Entry::new(key, layout);
        self.make_room(entry.bytes);
        self.insert_entry(key.hash, entry);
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

    /// Loại mục dùng lâu nhất KHÁC ô `keep`. Trả `false` nếu không còn mục nào khác để loại.
    fn evict_oldest_except(&mut self, keep: u32) -> bool {
        let victim = if self.tail == keep {
            self.slots[keep as usize].newer
        } else {
            self.tail
        };
        if victim == NIL {
            return false;
        }
        drop(self.detach(victim));
        true
    }

    /// Tháo ô `index` (đang dùng) khỏi danh sách, bảng băm và bộ đếm; trả mục của nó.
    fn detach(&mut self, index: u32) -> Option<Entry> {
        self.unlink(index);
        let slot = &mut self.slots[index as usize];
        let hash = slot.hash;
        let entry = slot.entry.take();
        if let Some(entry) = &entry {
            self.bytes -= entry.bytes;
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

    /// Cộng `extra` byte vào mục ở ô `index` (phần lười vừa được đặt trước).
    fn grow(&mut self, index: u32, extra: usize) {
        if let Some(entry) = self.slots[index as usize].entry.as_mut() {
            entry.bytes += extra;
            self.bytes += extra;
        }
    }

    /// Tính phần lười đã dựng sau khi chèn của mọi mục. O(số ô).
    fn count_lazy(&mut self) {
        let mut extra = 0;
        for slot in &mut self.slots {
            if let Some(entry) = slot.entry.as_mut() {
                extra += entry.newly_built_lazy();
            }
        }
        self.bytes += extra;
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

    /// Tổng byte đang giữ.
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

/// Tên của cache chữ trong sổ cái bộ nhớ (bản thể 0).
pub(crate) const TEXT_CACHE_NAME: &str = "macon.text_layout";

/// Bộ nhớ đệm bố cục của [`TextSystem`](super::TextSystem): vùng chính LRU cộng vùng thử nhỏ, giảm
/// (KHÔNG loại bỏ hoàn toàn) việc "quét" (chuỗi chỉ dùng một lần) làm xáo vùng chính.
///
/// - Còn chỗ (tổng hai vùng dưới `max_entries` mục và giới hạn byte): mục mới vào thẳng vùng chính,
///   như LRU thường.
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
///   vùng chính mất mục cũ nhất để nhường chỗ: tối đa [`PROBATION_CAP`] mục (nếu giới hạn mục chặn
///   trước) hoặc phần byte tương ứng, tối đa [`PROBATION_MAX_BYTES`] byte (nếu giới hạn byte chặn
///   trước). Vùng thử đã đủ cỡ thì tự loại mục của nó, vùng chính không mất thêm.
/// - Mỗi khoá vào thẳng vùng chính khi đã đầy (khoá thật sự đã thấy mà bị đẩy khỏi vùng thử, hoặc
///   khoá chưa từng thấy mà [`SeenFilter`] báo nhầm) loại thêm đúng một mục cũ nhất của vùng chính
///   (nhiều hơn nếu mục mới lớn hơn mục bị loại, vì giới hạn byte). Với khoá chưa từng thấy, xác suất
///   này là khoảng 1,4-2,7% mỗi lần chèn mới (xem [`SeenFilter`]): churn kéo dài thì cứ 100 chuỗi
///   mới loại trung bình 1,4-2,7 mục cũ của vùng chính, và về lâu dài mọi mục không được tra lại
///   đều bị thay dần. Mục được tra mỗi khung luôn ở đầu LRU nên không bị loại theo đường này.
///
/// Giới hạn `max_entries`/byte áp cho TỔNG hai vùng, gắn sổ hay không, cả khi glyph đã dàn của một
/// mục được tính thêm ([`ScanResistantCache::grow_placed`]). Mục mới một mình vượt giới hạn byte thì
/// không lưu; glyph đã dàn không vừa (sau khi đuổi mục khác) thì chỉ dựng tạm, không giữ. Tất định:
/// không phụ thuộc thời gian hay địa chỉ bộ nhớ.
///
/// Gắn sổ cái ([`ScanResistantCache::attach`]): giới hạn byte là min(`max_bytes`, hạn mức trong sổ);
/// mọi mục mới được đặt trước (`try_reserve`) TRƯỚC khi lưu; bị từ chối thì đuổi mục cũ nhất của
/// mình (vùng thử trước, rồi vùng chính) cho tới khi trả đủ phần thiếu và hỏi lại MỘT lần; vẫn bị từ
/// chối thì không lưu (bố cục vẫn đúng, chỉ không được giữ). Mọi lần loại đều trả byte về sổ.
pub(super) struct ScanResistantCache {
    main: LayoutCache,
    probation: LayoutCache,
    seen: SeenFilter,
    max_entries: usize,
    max_bytes: usize,
    /// Liên kết với sổ cái; `None` khi dùng độc lập.
    link: Option<CacheLink>,
    /// Byte đang giữ theo sổ (bằng `bytes()` sau mỗi thao tác, trừ phần lười chưa đối chiếu).
    reserved: usize,
    /// Cờ dùng chung với mọi bố cục cache đã lưu (`TextLayout::lazy_built`): bật khi app dựng phần
    /// lười ngoài đường đặt trước (vd. `caret_rect` dựng điểm dừng). Thao tác kế tiếp của cache thấy
    /// cờ thì đối chiếu ngay ([`ScanResistantCache::reconcile`]), nên giới hạn byte tính cả phần này
    /// cả khi `TextSystem` dùng độc lập.
    lazy_built: Arc<AtomicBool>,
}

/// Số mục tối đa của vùng thử.
pub(super) const PROBATION_CAP: usize = 64;

/// Bộ nhớ tối đa của vùng thử (byte, tính bằng [`entry_bytes_of`]).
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
            link: None,
            reserved: 0,
            lazy_built: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Cờ "phần lười vừa dựng" để gắn vào bố cục sắp lưu (xem `TextLayout::lazy_built`).
    pub(super) fn lazy_signal(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.lazy_built)
    }

    /// Có phần lười dựng ngoài đường đặt trước từ lần trước thì đối chiếu ngay (cộng byte, báo sổ,
    /// đuổi về giới hạn). Không có thì O(1): một lần đọc nguyên tử.
    fn sync_lazy(&mut self) {
        if self.lazy_built.load(Ordering::Acquire) {
            self.reconcile();
        }
    }

    /// Gắn cache vào `ledger` (đăng ký [`TEXT_CACHE_NAME`], loại `TextLayout`); bỏ liên kết cũ nếu
    /// có. Nội dung hiện có được đặt trước; không đủ hạn mức thì xoá hết.
    pub(super) fn attach(&mut self, ledger: &MemoryLedger) -> Result<(), CacheError> {
        self.link = None;
        self.reserved = 0;
        let link = CacheLink::register(
            ledger,
            CacheDesc::new(TEXT_CACHE_NAME, CacheKind::TextLayout),
        )?;
        if link.try_reserve(self.bytes() as u64).is_granted() {
            self.reserved = self.bytes();
        } else {
            self.main.clear();
            self.probation.clear();
            self.seen.clear();
        }
        self.link = Some(link);
        Ok(())
    }

    /// Giới hạn byte hiện tại: `max_bytes`, hoặc hạn mức trong sổ nếu nhỏ hơn.
    fn byte_limit(&self) -> usize {
        self.link.as_ref().map_or(self.max_bytes, |link| {
            usize::try_from(link.quota()).map_or(self.max_bytes, |quota| quota.min(self.max_bytes))
        })
    }

    /// Trả về sổ phần byte đã bị loại kể từ lần đồng bộ trước.
    fn release_freed(&mut self) {
        let now = self.bytes();
        if self.reserved > now {
            if let Some(link) = &self.link {
                link.release((self.reserved - now) as u64);
            }
            self.reserved = now;
        }
    }

    /// Loại một mục cũ nhất: vùng thử trước (mục mới thấy một lần), rồi vùng chính.
    fn evict_coldest(&mut self) {
        if self.probation.len() > 0 {
            self.probation.evict_oldest();
        } else {
            self.main.evict_oldest();
        }
    }

    /// Dành chỗ cho `bytes` byte nữa: trước hết theo giới hạn byte riêng ([`Self::byte_limit`], áp
    /// cả khi KHÔNG gắn sổ), loại mục cũ nhất (`evict` chọn mục loại, trả `false` khi hết mục có thể
    /// loại) cho tới khi vừa; vẫn không vừa thì `false`. Rồi đặt trước trong sổ nếu có: bị từ chối
    /// thì loại cho tới khi trả đủ phần thiếu và hỏi lại đúng một lần.
    fn reserve_with(&mut self, bytes: usize, mut evict: impl FnMut(&mut Self) -> bool) -> bool {
        let limit = self.byte_limit();
        while self.bytes().saturating_add(bytes) > limit && evict(self) {}
        self.release_freed();
        if self.bytes().saturating_add(bytes) > limit {
            return false;
        }
        let Some(first) = self.link.as_ref().map(|l| l.try_reserve(bytes as u64)) else {
            return true;
        };
        let granted = match first {
            Reservation::Granted => true,
            Reservation::Denied { shortfall } => {
                let target = self
                    .bytes()
                    .saturating_sub(usize::try_from(shortfall).unwrap_or(usize::MAX));
                while self.bytes() > target && evict(self) {}
                self.release_freed();
                self.link
                    .as_ref()
                    .is_some_and(|l| l.try_reserve(bytes as u64).is_granted())
            }
        };
        if granted {
            self.reserved += bytes;
        }
        granted
    }

    /// Bố cục đã lưu cho `key`, không cấp phát. Trúng ở vùng thử thì mục lên vùng chính.
    pub(super) fn get(&mut self, key: &LayoutKey<'_>) -> Option<TextLayout> {
        self.sync_lazy();
        if let Some(hit) = self.main.get(key) {
            return Some(hit);
        }
        let entry = self.probation.take(key)?;
        let layout = entry.layout.clone();
        // Mục chuyển vùng: tổng không đổi và vùng chính còn ít hơn tổng, nên không loại gì.
        self.main.make_room(entry.bytes);
        self.main.insert_entry(key.hash, entry);
        self.release_freed();
        Some(layout)
    }

    /// Lưu `layout` cho `key` (giả định `get` vừa trượt) theo quy tắc ở tài liệu kiểu: loại mục cũ
    /// cho tới khi mục mới vừa các giới hạn, đặt trước byte của nó, rồi mới lưu.
    pub(super) fn insert(&mut self, key: &LayoutKey<'_>, layout: TextLayout) {
        self.sync_lazy();
        let entry = Entry::new(key, layout);
        let incoming = entry.bytes;
        let limit = self.byte_limit();
        // Mục một mình đã vượt giới hạn byte: không lưu (người gọi dùng bố cục cho lần này) và không
        // đuổi mục nào vì nó.
        if incoming > limit {
            return;
        }
        let room = self.len() < self.max_entries && self.bytes() + incoming <= limit;
        let to_main = room || self.seen.contains(key.hash);
        if to_main {
            self.main.make_room(incoming);
        } else {
            self.seen.mark(key.hash);
            self.probation.make_room(incoming);
        }
        // Tổng hai vùng: loại mục cũ nhất của vùng chính, rồi của vùng thử.
        while self.len() > 0 && (self.len() >= self.max_entries || self.bytes() + incoming > limit)
        {
            if self.main.len() > 0 {
                self.main.evict_oldest();
            } else {
                self.probation.evict_oldest();
            }
        }
        self.release_freed();
        if !self.reserve_with(incoming, |cache| {
            let any = cache.len() > 0;
            cache.evict_coldest();
            any
        }) {
            return;
        }
        if to_main {
            self.main.insert_entry(key.hash, entry);
        } else {
            self.probation.insert_entry(key.hash, entry);
        }
    }

    /// Đặt trước byte glyph đã dàn (`glyphs` glyph) cho mục của `key` TRƯỚC khi dựng. `true` nếu được
    /// dựng và giữ trong bố cục đã lưu: mục không có trong cache (bố cục không được giữ), đã tính rồi,
    /// hoặc đặt trước được (có thể sau khi đuổi mục khác). `false`: không vừa giới hạn byte riêng
    /// (cả khi dùng độc lập) hoặc không đủ hạn mức trong sổ, người gọi dựng glyph tạm cho khung này
    /// mà không giữ.
    pub(super) fn grow_placed(&mut self, key: &LayoutKey<'_>, glyphs: usize) -> bool {
        self.sync_lazy();
        let extra = placed_bytes(glyphs);
        let (in_main, index) = match (self.main.find(key), self.probation.find(key)) {
            (Some(i), _) => (true, i),
            (None, Some(i)) => (false, i),
            (None, None) => return true,
        };
        let region = if in_main { &self.main } else { &self.probation };
        let Some(own) = region.slots[index as usize].entry.as_ref() else {
            return true;
        };
        if own.placed_counted {
            return true;
        }
        // Mục cùng glyph đã dàn một mình đã vượt giới hạn byte: dựng tạm, không đuổi mục nào vì nó.
        if own.bytes.saturating_add(extra) > self.byte_limit() {
            return false;
        }
        let granted = self.reserve_with(extra, |cache| {
            // Vùng thử trước, rồi vùng chính; không loại chính mục đang được dàn.
            let (own, other) = if in_main {
                (&mut cache.main, &mut cache.probation)
            } else {
                (&mut cache.probation, &mut cache.main)
            };
            if in_main && other.len() > 0 {
                other.evict_oldest();
                true
            } else if own.evict_oldest_except(index) {
                true
            } else if other.len() > 0 {
                other.evict_oldest();
                true
            } else {
                false
            }
        });
        if granted {
            let region = if in_main {
                &mut self.main
            } else {
                &mut self.probation
            };
            region.grow(index, extra);
            if let Some(entry) = region.slots[index as usize].entry.as_mut() {
                entry.placed_counted = true;
            }
        }
        granted
    }

    /// Đối chiếu (runner gọi mỗi khung; thao tác kế tiếp của cache tự gọi khi có phần lười mới, xem
    /// `sync_lazy`): tính phần lười dựng ngoài đường đặt trước (điểm dừng caret do app hỏi, glyph đã
    /// dàn), báo số thật bằng `report_cache` nếu gắn sổ, rồi tự đuổi về dưới giới hạn byte nếu vượt
    /// (cả khi dùng độc lập). O(số mục).
    pub(super) fn reconcile(&mut self) {
        // Hạ cờ TRƯỚC khi đếm, bằng `swap` `Acquire`: đọc được lần bật nào thì thấy mọi phần đã công
        // bố trước nó (bố cục bật cờ SAU khi công bố, `TextLayout::init_lazy`). Phần công bố sau lần
        // hạ này bật lại cờ, nên thao tác kế tiếp đếm nó: không có lịch xen kẽ nào hạ cờ rồi bỏ sót.
        self.lazy_built.swap(false, Ordering::Acquire);
        self.main.count_lazy();
        self.probation.count_lazy();
        if let Some(link) = &self.link {
            link.report(self.bytes() as u64, self.len() as u64);
            self.reserved = self.bytes();
        }
        self.fit();
    }

    /// Đuổi mục cũ nhất (vùng thử trước) cho tới khi tổng vừa giới hạn byte hiện tại (hạn mức có thể
    /// vừa giảm: đổi hồ sơ, áp lực, cache khác cùng loại đăng ký), rồi trả byte về sổ.
    pub(super) fn fit(&mut self) {
        let limit = self.byte_limit();
        while self.bytes() > limit && self.len() > 0 {
            self.evict_coldest();
        }
        self.release_freed();
    }

    pub(super) fn clear(&mut self) {
        self.main.clear();
        self.probation.clear();
        self.seen.clear();
        self.release_freed();
    }

    /// Số mục đang giữ (hai vùng).
    pub(super) fn len(&self) -> usize {
        self.main.len() + self.probation.len()
    }

    /// Tổng byte đang giữ (hai vùng).
    pub(super) fn bytes(&self) -> usize {
        self.main.bytes() + self.probation.bytes()
    }

    /// Số mục ở vùng thử.
    #[cfg(test)]
    pub(super) fn probation_len(&self) -> usize {
        self.probation.len()
    }
}
