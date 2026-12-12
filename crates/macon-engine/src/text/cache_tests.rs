//! Test bộ nhớ đệm layout: tương đương hành vi bản cũ (`Vec` tuyến tính), LRU, giới hạn byte, khoá.

use std::sync::Arc;

use super::cache::{
    LAYOUT_CACHE_CAP, LAYOUT_CACHE_MAX_BYTES, LayoutCache, LayoutKey, estimated_cost,
};
use super::*;
use crate::geometry::Color;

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
    // Vừa đủ hai mục 4 byte (và thiếu một chút cho mục thứ ba).
    let mut cache = LayoutCache::with_limits(100, 2 * estimated_cost(4) + 1);
    let texts = ["aaaa", "bbbb", "cccc"];
    for text in texts {
        let layout = layout_of(&mut system, text);
        cache.insert(&LayoutKey::new(text, &style, &[], 1.0), layout);
    }
    // Mục thứ ba làm vượt giới hạn: mục đầu bị loại.
    assert_eq!(cache.len(), 2);
    assert_eq!(cache.bytes(), 2 * estimated_cost(4));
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

#[test]
fn system_cache_respects_the_byte_limit_with_long_texts() {
    let mut system = system();
    let style = TextStyle::new(12.0);
    // Mỗi chuỗi ~2000 byte tốn ~390 KB ước lượng: 32 MiB chứa chưa tới 100 chuỗi.
    let count = LAYOUT_CACHE_MAX_BYTES / estimated_cost(2000) + 20;
    assert!(count < LAYOUT_CACHE_CAP);
    for i in 0..count {
        let text = format!("{i:04} {}", "abc def ".repeat(250));
        system.measure(&text, &style);
    }
    assert!(system.cache.len() < count, "giới hạn byte phải loại bớt");
    assert!(system.cache.bytes() <= LAYOUT_CACHE_MAX_BYTES);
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
            let new_key = LayoutKey::new(text, style, spans, *scale);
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
