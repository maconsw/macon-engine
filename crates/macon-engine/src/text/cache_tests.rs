//! Test bộ nhớ đệm layout: tương đương hành vi bản cũ (`Vec` tuyến tính), LRU, giới hạn byte, khoá,
//! vùng thử và bộ lọc "đã thấy" chống chuỗi dùng một lần.

use std::sync::Arc;

use super::cache::{
    LAYOUT_CACHE_CAP, LAYOUT_CACHE_MAX_BYTES, LayoutCache, LayoutKey, SEEN_GENERATION,
    ScanResistantCache, SeenFilter, TEXT_CACHE_NAME, entry_bytes,
};
use super::footprint::{placed_built, stops_built};
use super::*;
use crate::geometry::Color;
use crate::memory::{CacheDesc, CacheKind, MemoryLedger, MemoryProfile};

const FONT: &[u8] = include_bytes!("../../tests/fonts/BeVietnamPro-Regular.ttf");
const OTHER_FONT: &[u8] = include_bytes!("../../tests/fonts/MaconTestPrimary.ttf");

fn system() -> TextSystem {
    TextSystem::with_font_data(FONT.to_vec()).unwrap()
}

/// Số lần shape tăng thêm khi chạy `f`.
fn shapes_during(system: &mut TextSystem, f: impl FnOnce(&mut TextSystem)) -> u64 {
    let before = system.stats().shapes;
    f(system);
    system.stats().shapes - before
}

/// Bố cục dựng sẵn (không qua cache) để đưa vào `LayoutCache` thử nghiệm.
fn layout_of(system: &mut TextSystem, text: &str) -> TextLayout {
    system
        .shape_layout(text, &TextStyle::new(16.0), &[], 1.0)
        .unwrap()
}

#[test]
fn second_pass_over_1000_unique_strings_does_not_shape() {
    let mut system = system();
    let style = TextStyle::new(14.0);
    let strings: Vec<String> = (0..1000).map(|i| format!("chuỗi số {i} Việt")).collect();
    let first = shapes_during(&mut system, |s| {
        for text in &strings {
            s.measure(text, &style);
        }
    });
    assert_eq!(first, 1000);
    let second = shapes_during(&mut system, |s| {
        for text in &strings {
            s.measure(text, &style);
        }
    });
    assert_eq!(second, 0, "lượt hai phải trúng cache hoàn toàn");
}

#[test]
fn cache_hit_returns_the_same_shaped_buffer() {
    let mut system = system();
    let style = TextStyle::new(16.0);
    let a = system.layout_text("xin chào", &style, &[]).unwrap();
    let b = system.layout_text("xin chào", &style, &[]).unwrap();
    assert!(Arc::ptr_eq(&a.buffer, &b.buffer));
    assert_eq!(system.stats().shapes, 1);
}

#[test]
fn placed_glyphs_are_computed_once_per_cached_layout() {
    let mut system = system();
    let style = TextStyle::new(16.0);
    let a = system.layout("xin chào", &style, 1.5);
    let b = system.layout("xin chào", &style, 1.5);
    assert_eq!(a.len(), 8);
    assert!(Arc::ptr_eq(&a, &b), "khung sau dùng lại glyph đã dàn");
    let other_scale = system.layout("xin chào", &style, 2.0);
    assert!(!Arc::ptr_eq(&a, &other_scale));
}

#[test]
fn key_distinguishes_every_field() {
    let mut system = system();
    let base = TextStyle::new(16.0);
    let red = Color::rgb(1.0, 0.0, 0.0);
    let other = system.load_font(OTHER_FONT.to_vec()).unwrap();
    let text = "abc def";
    let span = |r: std::ops::Range<usize>| Span::new(r);
    // (kiểu, span, scale): mỗi tổ hợp là một khoá riêng.
    let cases: Vec<(TextStyle, Vec<Span>, f32)> = vec![
        (base, vec![], 1.0),
        (base, vec![], 2.0),
        (TextStyle::new(17.0), vec![], 1.0),
        (base.family(FontFamily::Monospace), vec![], 1.0),
        (base.family(FontFamily::Font(other)), vec![], 1.0),
        (base.wrapped(40.0), vec![], 1.0),
        (base.wrapped(41.0), vec![], 1.0),
        (base.with_align(TextAlign::Left), vec![], 1.0),
        (base.with_align(TextAlign::Center), vec![], 1.0),
        (base.with_align(TextAlign::Right), vec![], 1.0),
        (base.with_align(TextAlign::End), vec![], 1.0),
        (base, vec![span(0..3)], 1.0),
        (base, vec![span(0..4)], 1.0),
        (base, vec![span(0..3).with_color(red)], 1.0),
        (base, vec![span(0..3).with_size(20.0)], 1.0),
        (base, vec![span(0..3).with_size(21.0)], 1.0),
        (base, vec![span(0..3), span(4..7)], 1.0),
    ];
    // `load_font` xoá cache: đo SAU khi đã nạp xong.
    let before = system.stats().shapes;
    for (style, spans, scale) in &cases {
        system.build_layout(text, style, spans, *scale).unwrap();
    }
    assert_eq!(
        system.stats().shapes - before,
        cases.len() as u64,
        "mỗi khoá khác nhau phải shape riêng"
    );
    let again = shapes_during(&mut system, |s| {
        for (style, spans, scale) in &cases {
            s.build_layout(text, style, spans, *scale).unwrap();
        }
    });
    assert_eq!(again, 0, "dùng lại đúng khoá thì trúng cache");
    let other_text = shapes_during(&mut system, |s| {
        s.build_layout("abc deg", &base, &[], 1.0).unwrap();
    });
    assert_eq!(other_text, 1);
}

#[test]
fn font_changes_clear_the_cache() {
    let mut system = system();
    let style = TextStyle::new(16.0);
    system.measure("abc", &style);
    assert_eq!(system.cache.len(), 1);
    let other = system.load_font(OTHER_FONT.to_vec()).unwrap();
    assert_eq!(system.cache.len(), 0, "load_font xoá cache");
    system.measure("abc", &style);
    system.set_generic(FontFamily::Monospace, other).unwrap();
    assert_eq!(system.cache.len(), 0, "set_generic xoá cache");
    system.measure("abc", &style);
    system.set_font_config(FontConfig::default()).unwrap();
    assert_eq!(system.cache.len(), 0, "set_font_config xoá cache");
    assert_eq!(system.cache.bytes(), 0);
}

#[test]
fn evicts_the_least_recently_used_entry_at_the_entry_limit() {
    let mut system = system();
    let style = TextStyle::new(16.0);
    let mut cache = LayoutCache::with_limits(3, usize::MAX);
    let texts = ["a", "b", "c", "d"];
    let layouts: Vec<TextLayout> = texts.iter().map(|t| layout_of(&mut system, t)).collect();
    let key = |i: usize| LayoutKey::new(texts[i], &style, &[], 1.0);
    for (i, layout) in layouts.iter().enumerate().take(3) {
        assert!(cache.get(&key(i)).is_none());
        cache.insert(&key(i), layout.clone());
    }
    // Chạm "a" làm "b" thành mục cũ nhất.
    assert!(cache.get(&key(0)).is_some());
    cache.insert(&key(3), layouts[3].clone());
    assert_eq!(cache.len(), 3);
    assert!(
        cache.get(&key(1)).is_none(),
        "b là mục cũ nhất phải bị loại"
    );
    for i in [0, 2, 3] {
        assert!(cache.get(&key(i)).is_some(), "{} còn", texts[i]);
    }
}

#[test]
fn byte_limit_evicts_even_below_the_entry_limit() {
    let mut system = system();
    let style = TextStyle::new(16.0);
    let texts = ["aaaa", "bbbb", "cccc"];
    let layouts: Vec<TextLayout> = texts.iter().map(|t| layout_of(&mut system, t)).collect();
    let cost: Vec<usize> = layouts.iter().map(entry_bytes).collect();
    // Vừa đủ hai mục sau (và thiếu cho cả ba).
    let mut cache = LayoutCache::with_limits(100, cost[1] + cost[2]);
    assert!(cost[0] + cost[1] + cost[2] > cost[1] + cost[2]);
    for (text, layout) in texts.iter().zip(layouts) {
        cache.insert(&LayoutKey::new(text, &style, &[], 1.0), layout);
    }
    // Mục thứ ba làm vượt giới hạn: mục đầu bị loại.
    assert_eq!(cache.len(), 2);
    assert_eq!(cache.bytes(), cost[1] + cost[2]);
    assert!(
        cache
            .get(&LayoutKey::new("aaaa", &style, &[], 1.0))
            .is_none()
    );
    assert!(
        cache
            .get(&LayoutKey::new("cccc", &style, &[], 1.0))
            .is_some()
    );
}

#[test]
fn system_cache_never_exceeds_its_entry_limit() {
    let mut system = system();
    let style = TextStyle::new(12.0);
    for i in 0..LAYOUT_CACHE_CAP + 50 {
        system.measure(&format!("m{i}"), &style);
    }
    assert_eq!(system.cache.len(), LAYOUT_CACHE_CAP);
    // Mục mới nhất còn, mục cũ nhất đã mất.
    let newest = shapes_during(&mut system, |s| {
        s.measure(&format!("m{}", LAYOUT_CACHE_CAP + 49), &style);
    });
    assert_eq!(newest, 0);
    let oldest = shapes_during(&mut system, |s| {
        s.measure("m0", &style);
    });
    assert_eq!(oldest, 1);
}

/// Kiểm trần byte của bộ đếm (`cache.bytes()`, kế toán thật theo cấu trúc của `footprint`). Sai số
/// so với RSS đo ở `real_counter_vs_working_set`.
#[test]
fn system_cache_respects_the_byte_limit_with_long_texts() {
    let mut system = system();
    let style = TextStyle::new(12.0);
    let sample = format!("{:04} {}", 0, "abc def ".repeat(250));
    let per_entry = entry_bytes(&shaped(&mut system, &sample, &style, &[], 1.0));
    let count = LAYOUT_CACHE_MAX_BYTES / per_entry + 20;
    assert!(count < LAYOUT_CACHE_CAP);
    for i in 0..count {
        let text = format!("{i:04} {}", "abc def ".repeat(250));
        system.measure(&text, &style);
    }
    assert!(system.cache.len() < count, "giới hạn byte phải loại bớt");
    assert!(system.cache.bytes() <= LAYOUT_CACHE_MAX_BYTES);
}

/// Span của bố cục được tính vào bộ đếm (biết lúc chèn), cạnh glyph đã shape.
#[test]
fn entry_bytes_count_spans() {
    let mut system = system();
    let style = TextStyle::new(16.0);
    let spans = [Span::new(0..2), Span::new(2..4)];
    let layout = shaped(&mut system, "abcd", &style, &spans, 1.0);
    let plain = shaped(&mut system, "abcd", &style, &[], 1.0);
    let mut cache = LayoutCache::with_limits(10, usize::MAX);
    cache.insert(&LayoutKey::new("abcd", &style, &spans, 1.0), layout.clone());
    assert_eq!(cache.bytes(), entry_bytes(&layout));
    assert!(entry_bytes(&layout) > entry_bytes(&plain));
}

/// Chuỗi dài hơn giữ nhiều byte hơn; phần lười (glyph đã dàn, điểm dừng caret) cộng thêm khi dựng.
#[test]
fn entry_bytes_grow_with_text_and_lazy_parts() {
    let mut system = system();
    let style = TextStyle::new(16.0);
    let short = shaped(&mut system, "ab", &style, &[], 1.0);
    let long = shaped(&mut system, &"ab ".repeat(100), &style, &[], 1.0);
    assert!(entry_bytes(&long) > entry_bytes(&short));
    let before = entry_bytes(&long);
    let _ = long.placed_glyphs();
    let placed = entry_bytes(&long);
    assert!(placed > before, "glyph đã dàn: {before} -> {placed}");
    let _ = long.caret_rect(0, Affinity::Downstream);
    assert!(entry_bytes(&long) > placed, "điểm dừng caret");
}

type OldSpanKey = (usize, usize, Option<u32>, Option<[u32; 4]>);

/// Khoá của bản cũ (sao chép nguyên văn logic): chuỗi sở hữu, số thực theo bit.
#[derive(Clone, PartialEq, Eq)]
struct OldKey {
    text: String,
    size: u32,
    family: FontFamily,
    max_width: Option<u32>,
    spans: Vec<OldSpanKey>,
    scale: u32,
}

impl OldKey {
    fn new(text: &str, style: &TextStyle, spans: &[Span], scale: f32) -> Self {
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

/// Bản cũ: `Vec` tuyến tính, mới dùng nhất ở cuối, bỏ phần tử đầu khi đầy.
struct OldCache {
    cap: usize,
    entries: Vec<(OldKey, TextLayout)>,
}

impl OldCache {
    fn get(&mut self, key: &OldKey) -> Option<TextLayout> {
        let i = self.entries.iter().position(|(k, _)| k == key)?;
        let entry = self.entries.remove(i);
        let layout = entry.1.clone();
        self.entries.push(entry);
        Some(layout)
    }

    fn insert(&mut self, key: OldKey, layout: TextLayout) {
        if self.entries.len() >= self.cap {
            self.entries.remove(0);
        }
        self.entries.push((key, layout));
    }
}

#[test]
fn behaves_like_the_old_linear_cache_for_the_same_entry_limit() {
    old_cache_equivalence(None);
}

/// Như trên nhưng ép va chạm: mọi khoá cùng một ô.
#[test]
fn behaves_like_the_old_linear_cache_when_every_key_collides() {
    old_cache_equivalence(Some(|_| 7));
}

/// Như trên nhưng các khoá cùng độ dài văn bản chung một ô (khác kiểu/span/scale vẫn va chạm).
#[test]
fn behaves_like_the_old_linear_cache_when_keys_collide_per_text_length() {
    old_cache_equivalence(Some(|text| text.len() as u64));
}

/// So `LayoutCache` với bản cũ; `force_hash` (nếu có) thay giá trị băm của khoá theo văn bản.
fn old_cache_equivalence(force_hash: Option<fn(&str) -> u64>) {
    let mut system = system();
    let base = TextStyle::new(16.0);
    let red = Color::rgb(1.0, 0.0, 0.0);
    // Nhóm khoá nhỏ, nhiều khoá chỉ khác nhau một trường.
    let mut specs: Vec<(&str, TextStyle, Vec<Span>, f32)> = Vec::new();
    for text in ["a", "bb", "ccc", "dddd"] {
        specs.push((text, base, vec![], 1.0));
        specs.push((text, base, vec![], 1.5));
        specs.push((text, base.wrapped(30.0), vec![], 1.0));
        specs.push((text, base.family(FontFamily::Monospace), vec![], 1.0));
        specs.push((text, base, vec![Span::new(0..1).with_color(red)], 1.0));
        specs.push((
            text,
            TextStyle::new(20.0),
            vec![Span::new(0..1).with_size(9.0)],
            2.0,
        ));
    }
    let layouts: Vec<TextLayout> = specs
        .iter()
        .map(|(t, s, sp, sc)| system.shape_layout(t, s, sp, *sc).unwrap())
        .collect();
    for cap in [1, 2, 5, 11, 24, 100] {
        let mut new = LayoutCache::with_limits(cap, usize::MAX);
        let mut old = OldCache {
            cap,
            entries: Vec::new(),
        };
        // Xorshift tất định; trộn truy cập lặp lại và truy cập tuần tự.
        let mut state = 0x1234_5678_9abc_def0_u64 ^ cap as u64;
        let mut hits = 0;
        for step in 0..4000 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let i = if step % 7 == 0 {
                step % specs.len()
            } else {
                (state % specs.len() as u64) as usize
            };
            let (text, style, spans, scale) = &specs[i];
            let mut new_key = LayoutKey::new(text, style, spans, *scale);
            if let Some(hash_of) = force_hash {
                new_key = new_key.with_hash(hash_of(text));
            }
            let old_key = OldKey::new(text, style, spans, *scale);
            let got_new = new.get(&new_key);
            let got_old = old.get(&old_key);
            assert_eq!(
                got_new.is_some(),
                got_old.is_some(),
                "cap {cap} bước {step}"
            );
            match (got_new, got_old) {
                (Some(a), Some(b)) => {
                    hits += 1;
                    assert!(Arc::ptr_eq(&a.buffer, &layouts[i].buffer));
                    assert!(Arc::ptr_eq(&b.buffer, &layouts[i].buffer));
                }
                _ => {
                    new.insert(&new_key, layouts[i].clone());
                    old.insert(old_key, layouts[i].clone());
                }
            }
            assert_eq!(new.len(), old.entries.len(), "cap {cap} bước {step}");
        }
        assert!(hits > 0 || cap < 5, "cap {cap}: phải có trúng cache");
    }
}

/// Giá trị băm ép chung cho các khoá của test va chạm.
const FORCED: u64 = 0xC011_1DE5;

/// Bố cục thật của một khoá (qua shaping, không qua cache).
fn shaped(
    system: &mut TextSystem,
    text: &str,
    style: &TextStyle,
    spans: &[Span],
    scale: f32,
) -> TextLayout {
    system.shape_layout(text, style, spans, scale).unwrap()
}

/// Khoá với giá trị băm ép `FORCED`: mọi khoá dựng bằng hàm này nằm chung một ô.
fn forced<'a>(text: &'a str, style: &TextStyle, spans: &'a [Span], scale: f32) -> LayoutKey<'a> {
    LayoutKey::new(text, style, spans, scale).with_hash(FORCED)
}

/// `hash_all` chỉ băm loại của `FontFamily`: hai `Font(id)` luôn cùng ô, chỉ so sánh đầy đủ phân biệt.
#[test]
fn font_ids_share_a_hash_but_never_share_an_entry() {
    let mut system = system();
    let a = system.load_font(FONT.to_vec()).unwrap();
    let b = system.load_font(OTHER_FONT.to_vec()).unwrap();
    assert_ne!(a, b);
    let style_a = TextStyle::new(16.0).family(FontFamily::Font(a));
    let style_b = TextStyle::new(16.0).family(FontFamily::Font(b));
    // Băm tự nhiên (không ép) đã trùng: đây chính là lý do `matches` phải so `family`.
    assert_eq!(
        LayoutKey::new("abc", &style_a, &[], 1.0).hash_value(),
        LayoutKey::new("abc", &style_b, &[], 1.0).hash_value()
    );
    let la = shaped(&mut system, "abc", &style_a, &[], 1.0);
    let lb = shaped(&mut system, "abc", &style_b, &[], 1.0);
    assert!(!Arc::ptr_eq(&la.buffer, &lb.buffer));
    let key_a = || LayoutKey::new("abc", &style_a, &[], 1.0);
    let key_b = || LayoutKey::new("abc", &style_b, &[], 1.0);
    let mut cache = LayoutCache::with_limits(10, usize::MAX);
    cache.insert(&key_a(), la.clone());
    assert!(
        cache.get(&key_b()).is_none(),
        "Font(b) không được nhận bố cục của Font(a)"
    );
    cache.insert(&key_b(), lb.clone());
    assert_eq!(cache.len(), 2);
    let got_a = cache.get(&key_a()).unwrap();
    let got_b = cache.get(&key_b()).unwrap();
    assert!(Arc::ptr_eq(&got_a.buffer, &la.buffer));
    assert!(Arc::ptr_eq(&got_b.buffer, &lb.buffer));
}

/// Khoá thử: (tên trường khác khoá gốc, văn bản, kiểu, span, scale).
type Variant = (&'static str, &'static str, TextStyle, Vec<Span>, f32);

/// Khoá gốc và các biến thể khác nó đúng một trường.
fn variants(font: FontId) -> (Variant, Vec<Variant>) {
    let style = TextStyle::new(16.0);
    let red = Color::rgb(1.0, 0.0, 0.0);
    let green = Color::rgb(0.0, 1.0, 0.0);
    let base_spans = vec![Span::new(0..3).with_size(20.0).with_color(red)];
    let base: Variant = ("base", "abc def", style, base_spans.clone(), 1.0);
    let with_spans = |name, spans: Vec<Span>| -> Variant { (name, "abc def", style, spans, 1.0) };
    let others: Vec<Variant> = vec![
        ("text", "abc deg", style, base_spans.clone(), 1.0),
        (
            "size",
            "abc def",
            TextStyle::new(17.0),
            base_spans.clone(),
            1.0,
        ),
        (
            "family",
            "abc def",
            style.family(FontFamily::Font(font)),
            base_spans.clone(),
            1.0,
        ),
        (
            "max_width",
            "abc def",
            style.wrapped(40.0),
            base_spans.clone(),
            1.0,
        ),
        (
            "weight",
            "abc def",
            style.with_weight(FontWeight::BOLD),
            base_spans.clone(),
            1.0,
        ),
        (
            "style",
            "abc def",
            style.with_style(FontStyle::Italic),
            base_spans.clone(),
            1.0,
        ),
        (
            "align",
            "abc def",
            style.with_align(TextAlign::Center),
            base_spans.clone(),
            1.0,
        ),
        with_spans(
            "span weight",
            vec![base_spans[0].clone().with_weight(FontWeight::NORMAL)],
        ),
        with_spans(
            "span style",
            vec![base_spans[0].clone().with_style(FontStyle::Normal)],
        ),
        ("scale", "abc def", style, base_spans, 2.0),
        with_spans(
            "span range start",
            vec![Span::new(1..3).with_size(20.0).with_color(red)],
        ),
        with_spans(
            "span range end",
            vec![Span::new(0..4).with_size(20.0).with_color(red)],
        ),
        with_spans(
            "span size",
            vec![Span::new(0..3).with_size(21.0).with_color(red)],
        ),
        with_spans("span size none", vec![Span::new(0..3).with_color(red)]),
        with_spans(
            "span color",
            vec![Span::new(0..3).with_size(20.0).with_color(green)],
        ),
        with_spans("span color none", vec![Span::new(0..3).with_size(20.0)]),
        with_spans(
            "extra span",
            vec![
                Span::new(0..3).with_size(20.0).with_color(red),
                Span::new(4..7),
            ],
        ),
        with_spans("no spans", vec![]),
    ];
    (base, others)
}

/// `align` có trong giá trị băm: cùng chữ, khác canh lề thì không dồn vào một ô.
#[test]
fn align_changes_the_hash() {
    let hash = |align| {
        let style = TextStyle::new(16.0).with_align(align);
        LayoutKey::new("abc", &style, &[], 1.0).hash_value()
    };
    let hashes: HashSet<u64> = [
        TextAlign::Start,
        TextAlign::Left,
        TextAlign::Center,
        TextAlign::Right,
        TextAlign::End,
    ]
    .map(hash)
    .into();
    assert_eq!(hashes.len(), 5);
}

/// Khoá khác khoá đã lưu đúng một trường, dù CÙNG giá trị băm, không được nhận bố cục của khoá kia.
#[test]
fn a_key_differing_in_one_field_never_hits_a_colliding_entry() {
    let mut system = system();
    let font = system.load_font(OTHER_FONT.to_vec()).unwrap();
    let (base, others) = variants(font);
    let (_, b_text, b_style, b_spans, b_scale) = &base;
    let base_layout = shaped(&mut system, b_text, b_style, b_spans, *b_scale);
    for (name, text, style, spans, scale) in &others {
        let mut cache = LayoutCache::with_limits(10, usize::MAX);
        cache.insert(
            &forced(b_text, b_style, b_spans, *b_scale),
            base_layout.clone(),
        );
        assert!(
            cache.get(&forced(text, style, spans, *scale)).is_none(),
            "khác ở `{name}` mà vẫn trúng mục của khoá gốc"
        );
        // Đối xứng: mục của biến thể không trả cho khoá gốc.
        let layout = shaped(&mut system, text, style, spans, *scale);
        let mut cache = LayoutCache::with_limits(10, usize::MAX);
        cache.insert(&forced(text, style, spans, *scale), layout);
        assert!(
            cache
                .get(&forced(b_text, b_style, b_spans, *b_scale))
                .is_none(),
            "khoá gốc trúng mục của biến thể `{name}`"
        );
    }
    // Khoá gốc vẫn trúng chính nó.
    let mut cache = LayoutCache::with_limits(10, usize::MAX);
    cache.insert(
        &forced(b_text, b_style, b_spans, *b_scale),
        base_layout.clone(),
    );
    let hit = cache
        .get(&forced(b_text, b_style, b_spans, *b_scale))
        .unwrap();
    assert!(Arc::ptr_eq(&hit.buffer, &base_layout.buffer));
}

/// Mọi biến thể chung một ô: mỗi khoá lấy lại đúng bố cục của chính nó.
#[test]
fn colliding_keys_each_return_their_own_layout() {
    let mut system = system();
    let font = system.load_font(OTHER_FONT.to_vec()).unwrap();
    let (base, others) = variants(font);
    let all: Vec<&Variant> = std::iter::once(&base).chain(&others).collect();
    let layouts: Vec<TextLayout> = all
        .iter()
        .map(|(_, t, st, sp, sc)| shaped(&mut system, t, st, sp, *sc))
        .collect();
    let mut cache = LayoutCache::with_limits(100, usize::MAX);
    for ((_, t, st, sp, sc), layout) in all.iter().zip(&layouts) {
        assert!(cache.get(&forced(t, st, sp, *sc)).is_none());
        cache.insert(&forced(t, st, sp, *sc), layout.clone());
    }
    assert_eq!(cache.len(), all.len());
    // Duyệt ngược để không trùng thứ tự chèn.
    for ((name, t, st, sp, sc), layout) in all.iter().zip(&layouts).rev() {
        let hit = cache
            .get(&forced(t, st, sp, *sc))
            .unwrap_or_else(|| panic!("`{name}` mất mục"));
        assert!(
            Arc::ptr_eq(&hit.buffer, &layout.buffer),
            "`{name}` nhận nhầm bố cục"
        );
    }
}

/// LRU đúng khi nhiều mục chung ô: loại đúng mục cũ nhất, các mục còn lại vẫn tra được.
#[test]
fn lru_is_exact_when_entries_share_a_slot() {
    let mut system = system();
    let style = TextStyle::new(16.0);
    let texts = ["a", "b", "c", "d", "e"];
    let layouts: Vec<TextLayout> = texts
        .iter()
        .map(|t| shaped(&mut system, t, &style, &[], 1.0))
        .collect();
    let key = |i: usize| forced(texts[i], &style, &[], 1.0);
    let mut cache = LayoutCache::with_limits(3, usize::MAX);
    for (i, layout) in layouts.iter().enumerate().take(3) {
        cache.insert(&key(i), layout.clone());
    }
    // Thứ tự mới -> cũ: c, b, a. Chạm a: a, c, b. Chèn d loại b (mục giữa của ô).
    assert!(cache.get(&key(0)).is_some());
    cache.insert(&key(3), layouts[3].clone());
    assert_eq!(cache.len(), 3);
    assert!(cache.get(&key(1)).is_none(), "b cũ nhất phải bị loại");
    // Thứ tự: d, a, c. Chạm c: c, d, a. Chèn e loại a.
    assert!(cache.get(&key(2)).is_some());
    cache.insert(&key(4), layouts[4].clone());
    assert_eq!(cache.len(), 3);
    assert!(cache.get(&key(0)).is_none(), "a cũ nhất phải bị loại");
    for i in [2, 3, 4] {
        let hit = cache
            .get(&key(i))
            .unwrap_or_else(|| panic!("{} còn", texts[i]));
        assert!(Arc::ptr_eq(&hit.buffer, &layouts[i].buffer));
    }
}

/// Đếm byte đúng khi nhiều mục chung ô: cộng khi chèn, trừ khi loại, về 0 khi xoá.
#[test]
fn byte_accounting_is_exact_when_entries_share_a_slot() {
    let mut system = system();
    let style = TextStyle::new(16.0);
    let texts = ["aaaa", "bbbbbb", "cc", "dddddddd"];
    let layouts: Vec<TextLayout> = texts
        .iter()
        .map(|t| shaped(&mut system, t, &style, &[], 1.0))
        .collect();
    let costs: Vec<usize> = layouts.iter().map(entry_bytes).collect();
    let cost = |i: usize| costs[i];
    let key = |i: usize| forced(texts[i], &style, &[], 1.0);
    assert!(cost(3) > cost(0), "d lớn hơn a");
    // Vừa đúng a + b + c; chèn d (lớn hơn a) phải loại a rồi cả b mới vừa.
    let limit = cost(0) + cost(1) + cost(2);
    let mut cache = LayoutCache::with_limits(100, limit);
    for (i, layout) in layouts.iter().enumerate().take(3) {
        cache.insert(&key(i), layout.clone());
    }
    assert_eq!((cache.len(), cache.bytes()), (3, limit));
    cache.insert(&key(3), layouts[3].clone());
    assert_eq!(cache.len(), 2);
    assert_eq!(cache.bytes(), cost(2) + cost(3));
    for i in [0, 1] {
        assert!(cache.get(&key(i)).is_none(), "{} phải bị loại", texts[i]);
    }
    for i in [2, 3] {
        let hit = cache
            .get(&key(i))
            .unwrap_or_else(|| panic!("{} còn", texts[i]));
        assert!(Arc::ptr_eq(&hit.buffer, &layouts[i].buffer));
    }
    cache.clear();
    assert_eq!((cache.len(), cache.bytes()), (0, 0));
    assert!(cache.get(&key(2)).is_none());
}

/// Khoá thường (văn bản `text`, cỡ 16, không span, scale 1), khớp với `layout_of`.
fn plain(text: &str) -> LayoutKey<'_> {
    LayoutKey::new(text, &TextStyle::new(16.0), &[], 1.0)
}

/// `ScanResistantCache` đã đầy `fill` (mỗi chuỗi một mục, vào vùng chính vì còn chỗ).
fn filled(system: &mut TextSystem, fill: &[String], probation: usize) -> ScanResistantCache {
    let mut cache = ScanResistantCache::with_limits(fill.len(), usize::MAX, probation, usize::MAX);
    for text in fill {
        assert!(cache.get(&plain(text)).is_none());
        cache.insert(&plain(text), layout_of(system, text));
    }
    assert_eq!((cache.len(), cache.probation_len()), (fill.len(), 0));
    cache
}

/// Trượt rồi chèn `text` như `build_layout` (giả định trượt).
fn miss_and_insert(cache: &mut ScanResistantCache, system: &mut TextSystem, text: &str) {
    assert!(cache.get(&plain(text)).is_none(), "{text} phải trượt");
    cache.insert(&plain(text), layout_of(system, text));
}

/// Chuỗi chỉ dùng một lần (`churn`) khi cache đã đầy chỉ xoay vòng trong vùng thử: vùng chính
/// chỉ nhường đúng số chỗ của vùng thử (mục cũ nhất), phần còn lại vẫn trúng.
#[test]
fn single_use_texts_on_a_full_cache_only_cycle_the_probation_region() {
    let mut system = system();
    let fill: Vec<String> = (0..8).map(|i| format!("giữ {i}")).collect();
    let mut cache = filled(&mut system, &fill, 2);
    for i in 0..100 {
        miss_and_insert(&mut cache, &mut system, &format!("một lần {i}"));
        assert_eq!(cache.len(), 8);
        assert!(cache.probation_len() <= 2);
    }
    assert_eq!(cache.probation_len(), 2);
    for (i, text) in fill.iter().enumerate() {
        assert_eq!(
            cache.get(&plain(text)).is_some(),
            i >= 2,
            "{text}: chỉ hai mục cũ nhất nhường chỗ cho vùng thử"
        );
    }
    // Hai chuỗi dùng một lần mới nhất còn ở vùng thử.
    assert!(cache.get(&plain("một lần 99")).is_some());
    assert!(cache.get(&plain("một lần 97")).is_none());
}

/// Trúng ở vùng thử (dùng lần hai, vd. hàng mới cuộn vào màn hình ở khung sau) thì lên vùng chính
/// và không bị dòng chuỗi dùng một lần sau đó đẩy ra.
#[test]
fn a_hit_in_probation_promotes_the_entry_to_the_main_region() {
    let mut system = system();
    let fill: Vec<String> = (0..4).map(|i| format!("giữ {i}")).collect();
    let mut cache = filled(&mut system, &fill, 2);
    miss_and_insert(&mut cache, &mut system, "hàng mới");
    assert_eq!(cache.probation_len(), 1);
    let first = cache.get(&plain("hàng mới")).expect("trúng ở vùng thử");
    assert_eq!((cache.len(), cache.probation_len()), (4, 0));
    for i in 0..20 {
        miss_and_insert(&mut cache, &mut system, &format!("một lần {i}"));
    }
    let again = cache.get(&plain("hàng mới")).expect("đã lên vùng chính");
    assert!(Arc::ptr_eq(&first.buffer, &again.buffer));
}

/// Khoá đã thấy nhưng bị đẩy khỏi vùng thử trước khi dùng lại (màn hình mới nhiều chuỗi hơn vùng
/// thử) thì lần trượt sau vào thẳng vùng chính: không có vách đá ở cỡ vùng thử.
#[test]
fn a_seen_key_pushed_out_of_probation_is_admitted_to_the_main_region() {
    let mut system = system();
    let fill: Vec<String> = (0..6).map(|i| format!("giữ {i}")).collect();
    let mut cache = filled(&mut system, &fill, 2);
    // Một "màn hình" 3 chuỗi > vùng thử 2 mục, vẽ hai lần.
    let screen = ["hàng 0", "hàng 1", "hàng 2"];
    for text in screen {
        miss_and_insert(&mut cache, &mut system, text);
    }
    assert!(
        cache.get(&plain("hàng 0")).is_none(),
        "bị đẩy khỏi vùng thử"
    );
    cache.insert(&plain("hàng 0"), layout_of(&mut system, "hàng 0"));
    assert_eq!(cache.probation_len(), 2, "đã thấy: vào vùng chính");
    for text in &screen[1..] {
        assert!(cache.get(&plain(text)).is_some(), "{text} trúng ở vùng thử");
    }
    // Lần vẽ thứ ba: cả màn hình trúng, kể cả sau một dòng chuỗi dùng một lần.
    for i in 0..20 {
        miss_and_insert(&mut cache, &mut system, &format!("một lần {i}"));
    }
    for text in screen {
        assert!(cache.get(&plain(text)).is_some(), "{text} còn ở vùng chính");
    }
    assert_eq!(cache.len(), 6);
}

/// Giới hạn mục và byte áp cho TỔNG hai vùng, với truy cập ngẫu nhiên tất định trộn chuỗi dài ngắn;
/// mọi lần trúng trả đúng bố cục của khoá.
#[test]
fn limits_hold_for_both_regions_together() {
    let mut system = system();
    let texts: Vec<String> = (0..40)
        .map(|i| format!("{i}{}", "x".repeat(i % 7 * 3)))
        .collect();
    let layouts: Vec<TextLayout> = texts.iter().map(|t| layout_of(&mut system, t)).collect();
    let unit = entry_bytes(&layout_of(&mut system, "8 byte!!"));
    let max_bytes = 5 * unit;
    let probation_bytes = 2 * unit;
    let mut cache = ScanResistantCache::with_limits(7, max_bytes, 3, probation_bytes);
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let mut hits = 0;
    for step in 0..5000 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        // Phần lớn truy cập rơi vào 4 chuỗi đầu (tập làm việc, vừa giới hạn), phần còn lại rải đều.
        let i = if state.is_multiple_of(3) {
            (state >> 8) as usize % texts.len()
        } else {
            (state >> 8) as usize % 4
        };
        match cache.get(&plain(&texts[i])) {
            Some(hit) => {
                hits += 1;
                assert!(Arc::ptr_eq(&hit.buffer, &layouts[i].buffer), "bước {step}");
            }
            None => cache.insert(&plain(&texts[i]), layouts[i].clone()),
        }
        assert!(cache.len() <= 7, "bước {step}: {} mục", cache.len());
        assert!(
            cache.bytes() <= max_bytes,
            "bước {step}: {} byte",
            cache.bytes()
        );
        assert!(cache.probation_len() <= 3, "bước {step}");
    }
    assert!(hits > 1000, "tập làm việc phải trúng: {hits}");
    cache.clear();
    assert_eq!(
        (cache.len(), cache.bytes(), cache.probation_len()),
        (0, 0, 0)
    );
}

/// Bộ lọc "đã thấy" nhớ một khoá qua ít nhất một thế hệ đầy, quên nó sau hai lần sang thế hệ,
/// và báo nhầm ít.
#[test]
fn seen_filter_remembers_one_full_generation_then_forgets() {
    let hash = |i: usize| plain(&format!("khoá {i}")).hash_value();
    let mut filter = SeenFilter::new();
    assert!(!filter.contains(hash(0)));
    filter.mark(hash(0));
    assert!(filter.contains(hash(0)));
    // Hết thế hệ đầu, rồi trọn thế hệ thứ hai: vẫn nhớ (ở thế hệ trước).
    for i in 1..2 * SEEN_GENERATION {
        filter.mark(hash(i));
    }
    assert!(filter.contains(hash(0)), "còn trong thế hệ trước");
    // Sang thế hệ thứ ba: thế hệ chứa khoá 0 bị bỏ.
    filter.mark(hash(2 * SEEN_GENERATION));
    assert!(!filter.contains(hash(0)), "đã quên sau hai lần sang thế hệ");
    for i in SEEN_GENERATION..=2 * SEEN_GENERATION {
        assert!(filter.contains(hash(i)), "khoá {i} vừa đánh dấu");
    }
    let false_positives = (0..10_000)
        .filter(|i| filter.contains(hash(1_000_000 + i)))
        .count();
    assert!(false_positives < 500, "báo nhầm {false_positives}/10000");
}

/// Tỉ lệ báo nhầm "đã thấy" khớp con số trong tài liệu (`SDK.md` mục 7, rustdoc của `SeenFilter`):
/// khoảng 1,4% khi một thế hệ đầy (lý thuyết 1,38%), tối đa khoảng 2,7% khi cả hai thế hệ đầy (lý
/// thuyết 2,74%). Tất định: khoá và băm cố định, nên kết quả cố định giữa các lần chạy.
#[test]
fn seen_filter_false_positive_rate_matches_the_documented_bound() {
    const PROBES: usize = 100_000;
    let hash = |i: usize| plain(&format!("khoá {i}")).hash_value();
    // Khoá thăm dò không trùng khoá nào đã đánh dấu (chỉ số khác hẳn).
    let false_positives = |filter: &SeenFilter| {
        (0..PROBES)
            .filter(|i| filter.contains(hash(10_000_000 + i)))
            .count()
    };
    let mut filter = SeenFilter::new();
    for i in 0..SEEN_GENERATION {
        filter.mark(hash(i));
    }
    // Một thế hệ đầy, thế hệ trước còn rỗng: lý thuyết 1,38% (1380 trên 100000).
    let one_generation = false_positives(&filter);
    assert!(
        (1_000..1_800).contains(&one_generation),
        "một thế hệ đầy: báo nhầm {one_generation}/{PROBES}"
    );
    for i in SEEN_GENERATION..2 * SEEN_GENERATION {
        filter.mark(hash(i));
    }
    // Cả hai thế hệ đầy (xấu nhất): lý thuyết 2,74% (2740 trên 100000).
    let both_generations = false_positives(&filter);
    assert!(
        (2_200..3_300).contains(&both_generations),
        "hai thế hệ đầy: báo nhầm {both_generations}/{PROBES}"
    );
}

/// Khi cache đã đầy, khoá đã thấy mà trượt (đường vào thẳng vùng chính, cũng là đường của một báo
/// nhầm của bộ lọc) loại đúng MỘT mục cũ nhất của vùng chính, không hơn: các mục còn lại vẫn trúng.
#[test]
fn admitting_a_seen_key_to_a_full_cache_evicts_exactly_one_oldest_main_entry() {
    let mut system = system();
    let fill: Vec<String> = (0..8).map(|i| format!("giữ {i}")).collect();
    let mut cache = filled(&mut system, &fill, 2);
    // Vùng thử lớn lên tới 2 mục: nhường chỗ của "giữ 0" và "giữ 1" (một lần); mục thứ ba vào
    // vùng thử đã đủ cỡ nên chỉ đẩy "hàng 0" ra khỏi vùng thử, vùng chính không mất thêm.
    for text in ["hàng 0", "hàng 1", "hàng 2"] {
        miss_and_insert(&mut cache, &mut system, text);
    }
    assert_eq!((cache.len(), cache.probation_len()), (8, 2));
    // "hàng 0" đã thấy nhưng bị đẩy khỏi vùng thử: vào thẳng vùng chính, loại thêm "giữ 2".
    miss_and_insert(&mut cache, &mut system, "hàng 0");
    assert_eq!((cache.len(), cache.probation_len()), (8, 2));
    assert!(cache.get(&plain("giữ 2")).is_none(), "mục cũ nhất bị loại");
    for text in &fill[3..] {
        assert!(
            cache.get(&plain(text)).is_some(),
            "{text} không bị loại thêm"
        );
    }
    assert!(cache.get(&plain("hàng 0")).is_some());
}

/// Biến môi trường chọn một trường hợp `script:len:count` cho tiến trình con của
/// `real_counter_vs_working_set`.
const MEASURE_CASE_ENV: &str = "MACON_TEXT_MEM_CASE";

/// Working set (RSS) hiện tại của tiến trình, byte, đọc từ `VmRSS` ở `/proc/self/status` (đơn vị
/// kB, nên không phụ thuộc cỡ trang của nhân). `None` nếu không phải Linux.
fn rss_bytes() -> Option<usize> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|l| l.starts_with("VmRSS:"))?;
    let kb: usize = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb * 1024)
}

/// Bộ chuỗi cố định của QĐ-13: mẫu lặp theo hệ chữ (glyph CJK và emoji có trong font test).
const SCRIPTS: [(&str, &str); 4] = [
    ("viet", "Tiếng Việt có dấu: ắ ằ ẳ ẵ ặ, ở đây nhé. "),
    ("latin", "The quick brown fox jumps over 13 lazy dogs. "),
    ("cjk", "你好，世界。我们的测试文本。日本語のテスト。"),
    ("emoji", "😀 😂 😍 👍 🔥 ⭐ "),
];

/// Chuỗi thứ `i` của hệ chữ `sample`, dài tối đa `len` byte (cắt ở ranh giới ký tự), khác nhau nhờ
/// tiền tố số.
fn fixed_text(sample: &str, i: usize, len: usize) -> String {
    let mut text = format!("{i:05} ");
    while text.len() < len {
        for ch in sample.chars() {
            if text.len() + ch.len_utf8() > len {
                return text;
            }
            text.push(ch);
        }
    }
    text
}

/// Ước lượng cũ của #87 (6 KiB + 192 B mỗi byte chuỗi), chỉ để so sánh trong bảng.
const fn old_estimate(len: usize) -> usize {
    6 * 1024 + 192 * len
}

/// Hệ thống chữ cho phép đo: Be Vietnam Pro, dự phòng CJK và emoji của bộ font test.
fn measured_system() -> TextSystem {
    let mut system = system();
    let cjk = system
        .load_font(include_bytes!("../../tests/fonts/MaconTestCjk.ttf").to_vec())
        .unwrap();
    let emoji = system
        .load_font(include_bytes!("../../tests/fonts/MaconTestEmoji.ttf").to_vec())
        .unwrap();
    system
        .set_font_config(FontConfig::default().with_fallback(vec![cjk, emoji]))
        .unwrap();
    system
}

/// Đưa `count` chuỗi vào cache của hệ thống chữ qua đúng đường vẽ (glyph đã dàn) và đường caret
/// (điểm dừng), giữ hết (giới hạn cache bỏ), rồi in một dòng bảng: RSS tăng thêm so với bộ đếm.
fn measure_case(script: &str, len: usize, count: usize) {
    let sample = SCRIPTS.iter().find(|(name, _)| *name == script).unwrap().1;
    let style = TextStyle::new(14.0);
    let mut system = measured_system();
    system.cache = ScanResistantCache::with_limits(usize::MAX, usize::MAX, 0, 0);
    // Khởi động bộ đệm của font/shaping bằng một chuỗi rồi mới đo.
    let warm = fixed_text(sample, count, len);
    let _ = system.layout_spans(&warm, &style, &[], 1.0);
    system.reconcile_memory();
    let (rss_before, counter_before) = (
        rss_bytes().expect("cần /proc/self/status"),
        system.cache.bytes(),
    );
    for i in 0..count {
        let text = fixed_text(sample, i, len);
        let _ = system.layout_spans(&text, &style, &[], 1.0);
        let layout = system.layout_text(&text, &style, &[]).unwrap();
        let _ = layout.caret_rect(0, Affinity::Downstream);
    }
    system.reconcile_memory();
    let rss = rss_bytes().unwrap().saturating_sub(rss_before) / count;
    let counter = (system.cache.bytes() - counter_before) / count;
    println!(
        "| {script} | {len} | {count} | {rss} | {counter} | {:.3} | {} |",
        rss as f64 / counter as f64,
        old_estimate(len)
    );
}

/// Sai số của bộ đếm thật (`entry_bytes`: glyph đã shape, dòng, glyph đã dàn, điểm dừng caret, phần
/// cố định của cache) so với working set đo độc lập (ADR 0017 QĐ-13 bước 2-3). Chỉ chạy tay, cần
/// Linux (`/proc/self/status`); in bảng markdown:
/// `cargo test -p macon-engine --release --lib text::cache_tests::real_counter_vs_working_set -- --ignored --nocapture`.
///
/// Mỗi trường hợp chạy trong MỘT TIẾN TRÌNH CON riêng (chính binary test này, chọn bằng
/// `MACON_TEXT_MEM_CASE=script:len:count`), nên bộ nhớ bộ cấp phát giữ lại từ trường hợp trước không
/// làm lệch trường hợp sau. Độ không chắc còn lại: RSS tính theo trang (chia cho 300-1500 mục thì
/// không đáng kể); bộ cấp phát có thể giữ chỗ thừa hoặc dùng lại chỗ trống của bộ đệm tạm lúc shape;
/// bộ nhớ đệm của font/glyph lớn lên cùng số chuỗi mới (nằm ngoài cache bố cục). Đây là đo, không
/// phải test hồi quy.
#[test]
#[ignore = "đo thủ công, in bảng; cần Linux"]
fn real_counter_vs_working_set() {
    if let Ok(case) = std::env::var(MEASURE_CASE_ENV) {
        // Tiến trình con: đo đúng một trường hợp.
        let mut parts = case.split(':');
        let script = parts.next().expect("script");
        let len = parts.next().expect("len").parse().expect("len");
        let count = parts.next().expect("count").parse().expect("count");
        measure_case(script, len, count);
        return;
    }
    if rss_bytes().is_none() {
        println!("SKIPPED: cần /proc/self/status (Linux)");
        return;
    }
    println!(
        "| hệ chữ | byte chuỗi | số mục | RSS/mục (B) | bộ đếm/mục (B) | RSS/bộ đếm | ước lượng #87 (B) |"
    );
    println!("|---|---:|---:|---:|---:|---:|---:|");
    let exe = std::env::current_exe().expect("current_exe");
    for (script, _) in SCRIPTS {
        for (len, count) in [(20_usize, 1500_usize), (200, 1500), (2000, 300)] {
            let out = std::process::Command::new(&exe)
                .args([
                    "text::cache_tests::real_counter_vs_working_set",
                    "--exact",
                    "--ignored",
                    "--nocapture",
                    "--test-threads=1",
                ])
                .env(MEASURE_CASE_ENV, format!("{script}:{len}:{count}"))
                .output()
                .expect("chạy tiến trình con");
            assert!(out.status.success(), "tiến trình con thất bại");
            // Chỉ lấy dòng bảng; khung test có thể in "test ... " ngay trước nó trên cùng dòng.
            let stdout = String::from_utf8_lossy(&out.stdout);
            let marker = format!("| {script} | {len} | {count} |");
            let row = stdout
                .lines()
                .find_map(|l| l.find(&marker).map(|i| &l[i..]));
            println!("{}", row.expect("tiến trình con không in dòng đo"));
        }
    }
}

// ---------------------------------------------------------------- sổ cái bộ nhớ (ADR 0017 QĐ-12, QĐ-13)

const MIB: u64 = 1024 * 1024;

/// Byte đang giữ của cache chữ theo sổ.
fn ledger_held(ledger: &MemoryLedger) -> u64 {
    ledger
        .memory_stats()
        .cache(TEXT_CACHE_NAME, 0)
        .expect("cache chữ đã đăng ký")
        .held
}

fn text_denied(ledger: &MemoryLedger) -> u64 {
    ledger
        .memory_stats()
        .cache(TEXT_CACHE_NAME, 0)
        .unwrap()
        .reserve_denied
}

#[test]
fn attached_cache_reserves_every_entry_and_releases_on_eviction_and_clear() {
    let ledger = MemoryLedger::new();
    let mut system = system();
    system.attach_memory(&ledger).unwrap();
    let style = TextStyle::new(14.0);
    for i in 0..50 {
        system.measure(&format!("dòng {i}"), &style);
        assert_eq!(
            ledger_held(&ledger),
            system.cache.bytes() as u64,
            "bước {i}"
        );
    }
    // Đường vẽ: glyph đã dàn được đặt trước rồi mới dựng.
    let before = system.cache.bytes();
    let _ = system.layout_spans("dòng 3", &style, &[], 1.0);
    assert!(system.cache.bytes() > before);
    assert_eq!(ledger_held(&ledger), system.cache.bytes() as u64);
    // Phần lười dựng ngoài đường đặt trước (điểm dừng caret do app hỏi) được đối chiếu mỗi khung.
    let layout = system.layout_text("dòng 4", &style, &[]).unwrap();
    let _ = layout.caret_rect(0, Affinity::Downstream);
    let before = system.cache.bytes();
    system.reconcile_memory();
    assert!(system.cache.bytes() > before);
    let stats = ledger.memory_stats();
    let cache = stats.cache(TEXT_CACHE_NAME, 0).unwrap();
    assert_eq!(
        (cache.held, cache.entries),
        (system.cache.bytes() as u64, 50)
    );
    assert_eq!(cache.over_quota_reports, 0);
    // Xoá cache (đổi font) trả hết byte.
    system.set_font_config(FontConfig::default()).unwrap();
    assert_eq!(ledger_held(&ledger), 0);
    assert_eq!(text_denied(&ledger), 0);
}

/// 7.1 R0-MEM (7): bị từ chối thì đuổi LRU rồi hỏi lại; kết quả chữ vẫn đúng.
#[test]
fn denied_text_cache_evicts_its_lru_then_asks_again() {
    let mut ledger = MemoryLedger::new();
    let ui = ledger
        .register_cache(CacheDesc::new("ui.text", CacheKind::TextLayout))
        .unwrap();
    // UI giữ gần hết 32 MiB trước khi cache chữ đăng ký: còn đúng 256 KiB cho loại.
    assert!(ledger.try_reserve(&ui, 32 * MIB - 256 * 1024).is_granted());
    let mut system = system();
    system.attach_memory(&ledger).unwrap();
    let mut fresh = self::system();
    let style = TextStyle::new(14.0);
    let texts: Vec<String> = (0..200)
        .map(|i| format!("chuỗi tiếng Việt số {i}"))
        .collect();
    for text in &texts {
        assert_eq!(system.measure(text, &style), fresh.measure(text, &style));
        let held = ledger
            .memory_stats()
            .kind(CacheKind::TextLayout)
            .unwrap()
            .held;
        assert!(held <= 32 * MIB, "H_k ≤ L_k");
        assert_eq!(ledger_held(&ledger), system.cache.bytes() as u64);
    }
    assert!(text_denied(&ledger) > 0, "đã bị từ chối ít nhất một lần");
    assert!(
        system.cache.len() > 0,
        "đuổi LRU rồi được cấp: vẫn giữ mục mới"
    );
    // Mục mới nhất còn (LRU), mục cũ nhất đã bị đuổi.
    let newest = shapes_during(&mut system, |s| {
        s.measure(&texts[199], &style);
    });
    assert_eq!(newest, 0);
    let oldest = shapes_during(&mut system, |s| {
        s.measure(&texts[0], &style);
    });
    assert_eq!(oldest, 1);
    drop(system);
    ledger.unregister_cache(ui).unwrap();
    assert_eq!(
        ledger.memory_stats().caches.len(),
        0,
        "drop TextSystem hủy đăng ký"
    );
    assert_eq!(ledger.memory_stats().caches_orphaned, 0);
}

/// 7.1 R0-MEM (7): vẫn bị từ chối sau khi đuổi ⇒ không lưu, `reserve_denied` tăng, chữ vẫn đúng.
#[test]
fn still_denied_text_is_not_stored_but_measures_correctly() {
    let mut ledger = MemoryLedger::new();
    let ui = ledger
        .register_cache(CacheDesc::new("ui.text", CacheKind::TextLayout))
        .unwrap();
    assert!(ledger.try_reserve(&ui, 32 * MIB).is_granted());
    let mut system = system();
    system.attach_memory(&ledger).unwrap();
    let mut fresh = self::system();
    let style = TextStyle::new(14.0);
    for round in 0..3 {
        let shapes = shapes_during(&mut system, |s| {
            assert_eq!(
                s.measure("không lưu", &style),
                fresh.measure("không lưu", &style)
            );
        });
        assert_eq!(shapes, 1, "vòng {round}: không có mục nên shape lại");
        assert_eq!(system.cache.len(), 0);
        assert_eq!(
            text_denied(&ledger),
            2 * (round + 1),
            "hỏi, đuổi (không có gì), hỏi lại"
        );
    }
    // Đường vẽ cũng đúng khi không giữ được glyph đã dàn.
    let drawn = system.layout_spans("vẽ", &style, &[], 1.0);
    let expected = fresh.layout_spans("vẽ", &style, &[], 1.0);
    assert_eq!(drawn.len(), expected.len());
    // UI trả bớt: lần chèn sau tự thử lại và được lưu.
    ledger.release(&ui, MIB);
    system.measure("không lưu", &style);
    assert_eq!(system.cache.len(), 1);
    assert_eq!(ledger_held(&ledger), system.cache.bytes() as u64);
    drop(system);
    ledger.unregister_cache(ui).unwrap();
}

/// Hạn mức giảm (cache cùng loại đăng ký với trọng số lớn) ⇒ cache chữ tự đuổi về dưới hạn mức.
#[test]
fn text_cache_fits_a_lowered_quota() {
    let mut ledger = MemoryLedger::with_profile(MemoryProfile::LowMemory);
    let mut system = system();
    system.attach_memory(&ledger).unwrap();
    let style = TextStyle::new(14.0);
    for i in 0..300 {
        system.measure(&format!("{i:04} {}", "abc def ".repeat(30)), &style);
    }
    let before = system.cache.bytes();
    assert!(before > 0);
    let ui = ledger
        .register_cache(CacheDesc::new("ui.text", CacheKind::TextLayout).with_weight(255))
        .unwrap();
    let quota = ledger
        .memory_stats()
        .cache(TEXT_CACHE_NAME, 0)
        .unwrap()
        .quota;
    assert!((quota as usize) < before, "quota {quota} < {before}");
    system.fit_memory();
    assert!(system.cache.bytes() as u64 <= quota);
    assert_eq!(ledger_held(&ledger), system.cache.bytes() as u64);
    drop(system);
    ledger.unregister_cache(ui).unwrap();
}

/// Mục `text` (cỡ `style`, không span, scale 1) có trong cache không. Trúng thì mục lên đầu LRU.
fn cached(system: &mut TextSystem, text: &str, style: &TextStyle) -> bool {
    system
        .cache
        .get(&LayoutKey::new(text, style, &[], 1.0))
        .is_some()
}

/// Codex r0-mem-r1 (nên sửa): `TextSystem` dùng độc lập (không sổ, không runner gọi
/// `reconcile_memory`): điểm dừng caret app dựng trên bố cục lấy từ `layout_text` được cộng ở thao
/// tác kế tiếp của cache, và cache đuổi LRU về dưới giới hạn byte.
#[test]
fn standalone_cache_counts_caret_stops_and_evicts_back_under_its_byte_limit() {
    let style = TextStyle::new(14.0);
    let texts: Vec<String> = (0..10)
        .map(|i| format!("{i:02} dòng có caret, chữ Việt đủ dài"))
        .collect();
    // Chi phí một mục chưa có / phần điểm dừng, đo trên một hệ thống riêng.
    let mut probe = system();
    let probed = probe.layout_text(&texts[0], &style, &[]).unwrap();
    let base = probe.cache.bytes();
    let _ = probed.caret_rect(0, Affinity::Downstream);
    let stops = stops_built(&probed).expect("điểm dừng đã dựng");
    // Vừa 10 mục chưa có điểm dừng, không vừa 10 mục đã có.
    let limit = 10 * base + 5 * stops;
    let mut system = system();
    system.cache = ScanResistantCache::with_limits(LAYOUT_CACHE_CAP, limit, 64, limit);
    let layouts: Vec<TextLayout> = texts
        .iter()
        .map(|t| system.layout_text(t, &style, &[]).unwrap())
        .collect();
    assert_eq!(system.cache.len(), 10);
    let filled = system.cache.bytes();
    assert!(filled <= limit);
    for layout in &layouts {
        let _ = layout.caret_rect(0, Affinity::Downstream);
    }
    assert_eq!(system.cache.bytes(), filled, "chưa thao tác thì chưa cộng");
    // Thao tác kế tiếp (trúng mục mới nhất) đối chiếu: cộng điểm dừng rồi đuổi.
    let shapes = shapes_during(&mut system, |s| {
        s.measure(&texts[9], &style);
    });
    assert_eq!(shapes, 0, "mục mới nhất còn");
    let bytes = system.cache.bytes();
    assert!(bytes <= limit, "{bytes} ≤ {limit}");
    assert!(system.cache.len() < 10, "đã đuổi");
    // Bộ đếm bằng đúng chi phí thật (kể cả điểm dừng) của các mục còn lại; mục cũ nhất bị đuổi.
    let mut expected = 0;
    for (text, layout) in texts.iter().zip(&layouts) {
        if cached(&mut system, text, &style) {
            expected += entry_bytes(layout);
        }
    }
    assert_eq!(bytes, expected);
    assert!(!cached(&mut system, &texts[0], &style));
    // Không có phần lười mới thì thao tác kế tiếp không đổi gì.
    system.measure(&texts[9], &style);
    assert_eq!(system.cache.bytes(), bytes);
}

/// Byte một mục (chưa có phần lười) của `text` và phần glyph đã dàn của nó, đo trên hệ thống riêng.
fn base_and_placed(text: &str, style: &TextStyle) -> (usize, usize) {
    let mut probe = system();
    probe.measure(text, style);
    let base = probe.cache.bytes();
    let _ = probe.layout_spans(text, style, &[], 1.0);
    (base, probe.cache.bytes() - base)
}

/// Codex r0-mem-r2 (nên sửa): `TextSystem` độc lập (không sổ): mục một mình lớn hơn giới hạn byte
/// không được lưu, không đuổi mục khác vì nó, và cache không vượt giới hạn; chữ vẫn đo đúng.
#[test]
fn standalone_cache_does_not_store_an_entry_larger_than_its_byte_limit() {
    let style = TextStyle::new(14.0);
    let small: Vec<String> = (0..3).map(|i| format!("ngắn {i}")).collect();
    let long = "dòng chữ Việt rất dài ".repeat(150);
    let (long_bytes, _) = base_and_placed(&long, &style);
    let limit = long_bytes - 1;
    let mut system = system();
    system.cache = ScanResistantCache::with_limits(LAYOUT_CACHE_CAP, limit, 64, limit);
    for text in &small {
        system.measure(text, &style);
    }
    assert_eq!(system.cache.len(), 3);
    let small_bytes = system.cache.bytes();
    assert!(small_bytes <= limit);
    let mut fresh = self::system();
    for round in 0..2 {
        let shapes = shapes_during(&mut system, |s| {
            assert_eq!(s.measure(&long, &style), fresh.measure(&long, &style));
        });
        assert_eq!(shapes, 1, "vòng {round}: không lưu nên shape lại");
        assert_eq!(system.cache.len(), 3, "vòng {round}: không đuổi mục nào");
        assert_eq!(system.cache.bytes(), small_bytes);
    }
    for text in &small {
        assert!(cached(&mut system, text, &style), "{text} còn trong cache");
    }
}

/// Codex r0-mem-r2 (nên sửa): `TextSystem` độc lập: glyph đã dàn cũng theo giới hạn byte. Không vừa
/// sau khi đuổi mục khác thì dựng tạm (không giữ); vừa sau khi đuổi thì đuổi mục cũ nhất rồi giữ.
#[test]
fn standalone_cache_keeps_placed_glyphs_within_its_byte_limit() {
    let style = TextStyle::new(14.0);
    let (a, b) = ("mục cũ hơn, chữ Việt", "mục mới hơn, chữ Việt");
    let (base_a, _) = base_and_placed(a, &style);
    let (base_b, placed_b) = base_and_placed(b, &style);
    let mut fresh = self::system();
    let expected = fresh.layout_spans(b, &style, &[], 1.0);

    // Một mình mục cùng glyph đã dàn đã vượt giới hạn: dựng tạm, mục giữ nguyên byte.
    let limit = base_b + placed_b - 1;
    let mut system = system();
    system.cache = ScanResistantCache::with_limits(LAYOUT_CACHE_CAP, limit, 64, limit);
    system.measure(b, &style);
    for round in 0..2 {
        let drawn = system.layout_spans(b, &style, &[], 1.0);
        assert_eq!(drawn.len(), expected.len(), "vòng {round}");
        assert_eq!(
            system.cache.bytes(),
            base_b,
            "vòng {round}: glyph không được giữ"
        );
        assert!(cached(&mut system, b, &style));
    }

    // Vừa sau khi đuổi mục cũ nhất: đuổi `a`, giữ glyph của `b`, tổng không vượt giới hạn.
    let limit = base_a + base_b + placed_b - 1;
    let mut system = self::system();
    system.cache = ScanResistantCache::with_limits(LAYOUT_CACHE_CAP, limit, 64, limit);
    system.measure(a, &style);
    system.measure(b, &style);
    assert_eq!(system.cache.bytes(), base_a + base_b);
    let drawn = system.layout_spans(b, &style, &[], 1.0);
    assert_eq!(drawn.len(), expected.len());
    let bytes = system.cache.bytes();
    assert!(bytes <= limit, "{bytes} ≤ {limit}");
    assert_eq!(bytes, base_b + placed_b, "glyph của b được giữ");
    assert!(!cached(&mut system, a, &style), "a bị đuổi");
    assert!(cached(&mut system, b, &style));
}

/// Như trên nhưng gắn sổ: điểm dừng caret được báo vào sổ ở thao tác kế tiếp, không chờ khung.
#[test]
fn attached_cache_reports_caret_stops_at_the_next_operation() {
    let ledger = MemoryLedger::new();
    let mut system = system();
    system.attach_memory(&ledger).unwrap();
    let style = TextStyle::new(14.0);
    let layout = system
        .layout_text("caret ngoài khung", &style, &[])
        .unwrap();
    let before = system.cache.bytes();
    assert_eq!(ledger_held(&ledger), before as u64);
    let _ = layout.caret_rect(0, Affinity::Downstream);
    let stops = stops_built(&layout).expect("điểm dừng đã dựng");
    // Thao tác kế tiếp trúng cache (không thêm mục): tổng tăng đúng bằng phần điểm dừng.
    let shapes = shapes_during(&mut system, |s| {
        s.measure("caret ngoài khung", &style);
    });
    assert_eq!(shapes, 0);
    assert_eq!(system.cache.bytes(), before + stops, "đã cộng điểm dừng");
    assert_eq!(ledger_held(&ledger), (before + stops) as u64);
    assert_eq!(text_denied(&ledger), 0);
}

/// Codex r0-mem-r3 (chặn): một luồng dựng phần lười của bố cục đã lưu đúng lúc cache đối chiếu. Lịch
/// xen kẽ được ép bằng kênh (không ngủ): luồng dựng dừng ở móc NGAY TRƯỚC khi `get_or_init` công
/// bố giá trị (`lazy_hook`), cache thao tác (trúng mục, `sync_lazy`) và đối chiếu (`reconcile`) lúc đó,
/// rồi luồng dựng mới công bố. Mô hình tham chiếu: sau thao tác kế tiếp, tổng byte bằng
/// `entry_bytes` của bố cục tính lại từ đầu, tức phần lười không bị bỏ sót.
///
/// Lỗi không làm treo test: luồng chính chờ móc có giới hạn (`HOOK_TIMEOUT`; luồng dựng panic hoặc
/// không gọi móc thì kênh đóng và test hỏng ngay), còn luồng dựng được giải phóng khi đầu gửi
/// `resume` bị drop, kể cả khi một assertion của luồng chính panic giữa chừng.
///
/// Đột biến kiểm: bật cờ bên trong closure của `get_or_init` (trước móc, như bản cũ) thì lần đối
/// chiếu xen giữa hạ cờ mà chưa thấy giá trị, và test này hỏng ở `assert_eq!` cuối.
fn lazy_part_published_during_reconcile_is_counted(
    what: &str,
    build: fn(&TextLayout),
    built: fn(&TextLayout) -> Option<usize>,
) {
    use super::layout::lazy_hook;
    use std::sync::mpsc::{self, RecvTimeoutError};
    use std::time::Duration;

    /// Giới hạn chờ luồng dựng tới móc; chỉ là lưới an toàn, bình thường tới ngay.
    const HOOK_TIMEOUT: Duration = Duration::from_secs(30);

    let style = TextStyle::new(14.0);
    let text = "phần lười dựng ở luồng khác, chữ Việt";
    let mut system = system();
    let layout = system.layout_text(text, &style, &[]).unwrap();
    let before = system.cache.bytes();
    assert_eq!(before, entry_bytes(&layout), "{what}: chưa có phần lười");
    let (reached_tx, reached_rx) = mpsc::channel::<()>();
    // Đầu gửi `resume` là guard: luồng dựng chờ tới khi nó bị drop (bình thường là `drop` bên dưới;
    // khi assertion panic thì do unwind), nên luồng dựng không bao giờ bị bỏ lại chờ mãi.
    let (resume, resume_rx) = mpsc::channel::<()>();
    let builder = {
        let layout = layout.clone();
        std::thread::spawn(move || {
            lazy_hook::set_before_publish(move || {
                // Luồng chính đã bỏ cuộc (đóng kênh) thì vẫn chạy tiếp tới hết.
                let _ = reached_tx.send(());
                let _ = resume_rx.recv();
            });
            build(&layout);
        })
    };
    // Luồng dựng đã dựng xong nhưng CHƯA công bố: thao tác của cache xen vào đúng lúc này.
    match reached_rx.recv_timeout(HOOK_TIMEOUT) {
        Ok(()) => {}
        // Móc bị drop mà chưa gọi: luồng dựng đã kết thúc (panic hoặc không qua móc).
        Err(RecvTimeoutError::Disconnected) => {
            let panicked = builder.join().is_err();
            panic!("{what}: luồng dựng kết thúc mà không tới móc (panic: {panicked})");
        }
        Err(RecvTimeoutError::Timeout) => {
            panic!("{what}: luồng dựng không tới móc sau {HOOK_TIMEOUT:?}")
        }
    }
    assert!(built(&layout).is_none(), "{what}: chưa công bố");
    let shapes = shapes_during(&mut system, |s| {
        s.measure(text, &style);
    });
    assert_eq!(shapes, 0, "{what}: trúng mục");
    system.reconcile_memory();
    assert_eq!(
        system.cache.bytes(),
        before,
        "{what}: chưa công bố thì chưa cộng"
    );
    drop(resume);
    builder.join().expect("luồng dựng không panic");
    let part = built(&layout).expect("đã công bố");
    // Thao tác kế tiếp của cache (không có lần đối chiếu mỗi khung) phải cộng phần vừa công bố.
    system.measure(text, &style);
    assert_eq!(
        system.cache.bytes(),
        entry_bytes(&layout),
        "{what}: bộ đếm khớp mô hình tham chiếu"
    );
    assert_eq!(system.cache.bytes(), before + part);
}

#[test]
fn caret_stops_published_during_reconcile_are_counted_at_the_next_operation() {
    lazy_part_published_during_reconcile_is_counted(
        "điểm dừng caret",
        |layout| {
            let _ = layout.caret_rect(0, Affinity::Downstream);
        },
        stops_built,
    );
}

#[test]
fn placed_glyphs_published_during_reconcile_are_counted_at_the_next_operation() {
    lazy_part_published_during_reconcile_is_counted(
        "glyph đã dàn",
        |layout| {
            let _ = layout.placed_glyphs();
        },
        placed_built,
    );
}
