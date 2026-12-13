//! Test thế hệ chữ (`TextSystem::generation`, E-TEXTGEN): tăng đơn điệu, tăng đúng ở các điểm đổi
//! font, không tăng khi chỉ đo/vẽ/đổi scale/đuổi cache, và đột biến (bỏ một điểm tăng) làm test đỏ.

use super::*;
use crate::memory::{CacheDesc, CacheKind, MemoryLedger, MemoryProfile};

const BASE: &[u8] = include_bytes!("../../tests/fonts/BeVietnamPro-Regular.ttf");
const PRIMARY: &[u8] = include_bytes!("../../tests/fonts/MaconTestPrimary.ttf");
const ONE: &[u8] = include_bytes!("../../tests/fonts/MaconTestFallbackOne.ttf");
const TWO: &[u8] = include_bytes!("../../tests/fonts/MaconTestFallbackTwo.ttf");
const MONO: &[u8] = include_bytes!("../../tests/fonts/MaconTestMono.ttf");
/// Font đủ khác nhau về độ phủ glyph và bề rộng để việc nạp/đặt generic/dự phòng đổi được kết quả.
const POOL: [&[u8]; 4] = [PRIMARY, ONE, TWO, MONO];
/// Chuỗi mẫu: chữ chỉ có ở Primary (`a-m`), chỉ có ở One (`n-z`), bề rộng khác nhau (`i` và `M`).
const PROBES: [&str; 4] = ["abc", "nnnn", "iiii MMMM", "xyz 15"];
/// Số font tối đa nạp trong một lần chạy mô hình (giữ test nhanh).
const MAX_LOADED: usize = 10;

/// PRNG tự viết (splitmix64), hạt cố định: tái lập được, không cần crate ngoài.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// Loại thao tác của mô hình. Thao tác "đổi trạng thái" bắt buộc tăng khi thành công; mọi thao tác
/// khác (đo, vẽ, đổi scale, lỗi, ngân sách font) bắt buộc KHÔNG tăng.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    LoadFont,
    LoadGarbage,
    SetConfigOk,
    SetConfigErr,
    SetGenericOk,
    SetGenericErr,
    Budget,
    Measure,
    Draw,
    ChangeScale,
}

const OPS: [Op; 10] = [
    Op::LoadFont,
    Op::LoadGarbage,
    Op::SetConfigOk,
    Op::SetConfigErr,
    Op::SetGenericOk,
    Op::SetGenericErr,
    Op::Budget,
    Op::Measure,
    Op::Draw,
    Op::ChangeScale,
];

fn system() -> TextSystem {
    TextSystem::with_font_data(BASE.to_vec()).unwrap()
}

/// Họ để dò kết quả: ba generic và mọi font đã nạp.
fn families(system: &TextSystem) -> Vec<FontFamily> {
    let mut all = vec![
        FontFamily::SansSerif,
        FontFamily::Serif,
        FontFamily::Monospace,
    ];
    all.extend((0..system.loaded.len()).map(|i| FontFamily::Font(system.mint(i))));
    all
}

/// "Kết quả chữ" của một tập họ: bề rộng/cao đo được VÀ glyph đã dàn (id, vị trí) của mọi chuỗi mẫu.
/// Hai chữ ký khác nhau nghĩa là kết quả đo/dàn/vẽ đã đổi.
fn signature(system: &mut TextSystem, families: &[FontFamily]) -> Vec<String> {
    let mut out = Vec::new();
    for family in families {
        let style = TextStyle::new(16.0).with_family(*family);
        for text in PROBES {
            let size = system.measure(text, &style);
            let placed: Vec<String> = system
                .layout(text, &style, 1.0)
                .iter()
                .map(|g| format!("{:?}@{},{}", g.key, g.x, g.y))
                .collect();
            out.push(format!(
                "{family:?}|{text}|{:#x}x{:#x}|{placed:?}",
                size.width.to_bits(),
                size.height.to_bits()
            ));
        }
    }
    out
}

/// Kết quả một lần chạy mô hình.
#[derive(Default, Debug)]
struct Run {
    steps: usize,
    /// Số bước mà kết quả chữ đổi (để biết mô hình không rỗng).
    result_changes: usize,
    /// Vi phạm của oracle chính: kết quả đổi mà thế hệ không tăng.
    changed_without_bump: Vec<String>,
    /// Vi phạm theo loại thao tác: đổi trạng thái thành công mà không tăng, hoặc thao tác thuần mà tăng.
    category: Vec<String>,
    /// Vi phạm đơn điệu: thế hệ giảm.
    decreased: Vec<String>,
}

impl Run {
    fn violations(&self, category_check: bool) -> usize {
        self.changed_without_bump.len()
            + self.decreased.len()
            + if category_check {
                self.category.len()
            } else {
                0
            }
    }
}

/// Chạy `steps` thao tác ngẫu nhiên (hạt `seed`). `suppress`: loại thao tác mà ta đột biến bằng cách
/// bỏ tăng thế hệ trong lúc nó chạy (`None` = bản thật).
fn run_model(seed: u64, steps: usize, suppress: Option<Op>) -> Run {
    let mut rng = Rng(seed);
    let mut system = system();
    let mut foreign = TextSystem::deterministic();
    let foreign_id = foreign.load_font(PRIMARY.to_vec()).unwrap();
    let mut run = Run::default();
    for step in 0..steps {
        let op = OPS[rng.below(OPS.len())];
        let fams = families(&system);
        let before_sig = signature(&mut system, &fams);
        let before = system.generation();
        let ids: Vec<FontId> = (0..system.loaded.len()).map(|i| system.mint(i)).collect();
        // `bumps`: thao tác này (nếu thành công) đổi trạng thái font nên PHẢI tăng.
        let bumps = match op {
            Op::LoadFont if system.loaded.len() < MAX_LOADED => {
                SUPPRESS_BUMP.set(suppress == Some(op));
                let r = system.load_font(POOL[rng.below(POOL.len())].to_vec());
                SUPPRESS_BUMP.set(false);
                r.is_ok()
            }
            // Đã đủ số font của mô hình: nạp rác (lỗi), không đổi.
            Op::LoadFont | Op::LoadGarbage => {
                let r = system.load_font(vec![0xAB; 64]);
                assert!(r.is_err(), "font rác phải bị từ chối");
                false
            }
            Op::SetConfigOk => {
                let n = rng.below(3);
                let fallback = (0..n).map(|_| ids[rng.below(ids.len())]).collect();
                let mode = if rng.below(2) == 0 {
                    FontMode::Fallback
                } else {
                    FontMode::Strict
                };
                SUPPRESS_BUMP.set(suppress == Some(op));
                let r = system.set_font_config(
                    FontConfig::default()
                        .with_fallback(fallback)
                        .with_mode(mode),
                );
                SUPPRESS_BUMP.set(false);
                r.unwrap();
                true
            }
            Op::SetConfigErr => {
                let kept = system.config.clone();
                let r =
                    system.set_font_config(FontConfig::default().with_fallback(vec![foreign_id]));
                assert!(r.is_err(), "FontId của hệ thống khác phải bị từ chối");
                assert_eq!(system.config, kept, "lỗi giữ nguyên cấu hình cũ");
                false
            }
            Op::SetGenericOk => {
                let family = [
                    FontFamily::SansSerif,
                    FontFamily::Serif,
                    FontFamily::Monospace,
                ][rng.below(3)];
                let font = ids[rng.below(ids.len())];
                SUPPRESS_BUMP.set(suppress == Some(op));
                let r = system.set_generic(family, font);
                SUPPRESS_BUMP.set(false);
                r.unwrap();
                true
            }
            Op::SetGenericErr => {
                // Hoặc họ không phải generic, hoặc font lạ: cả hai là lỗi, không đổi gì.
                let r = if rng.below(2) == 0 {
                    system.set_generic(FontFamily::Font(ids[0]), ids[0])
                } else {
                    system.set_generic(FontFamily::Monospace, foreign_id)
                };
                assert!(r.is_err());
                false
            }
            Op::Budget => {
                // Ngân sách font không ảnh hưởng chữ đã nạp; đặt thấp hơn mức đã dùng là lỗi.
                let used = system.font_bytes;
                match rng.below(3) {
                    0 => assert!(system.set_font_byte_budget(used.saturating_sub(1)).is_err()),
                    1 => system.set_font_byte_budget(used).unwrap(),
                    _ => system.set_font_byte_budget(DEFAULT_MAX_FONT_BYTES).unwrap(),
                }
                false
            }
            Op::Measure => {
                let style = TextStyle::new(10.0 + rng.below(20) as f32);
                system.measure(PROBES[rng.below(PROBES.len())], &style);
                false
            }
            Op::Draw => {
                let style = TextStyle::new(16.0).with_family(fams[rng.below(fams.len())]);
                system.layout(PROBES[rng.below(PROBES.len())], &style, 1.0);
                false
            }
            Op::ChangeScale => {
                let scale = [1.25, 1.5, 2.0, 3.0][rng.below(4)];
                let style = TextStyle::new(16.0).with_family(fams[rng.below(fams.len())]);
                system.layout(PROBES[rng.below(PROBES.len())], &style, scale);
                false
            }
        };
        let after_sig = signature(&mut system, &fams);
        let after = system.generation();
        run.steps += 1;
        if after < before {
            run.decreased.push(format!(
                "seed {seed} bước {step} {op:?}: {before} -> {after}"
            ));
        }
        let changed = before_sig != after_sig;
        if changed {
            run.result_changes += 1;
            if after <= before {
                run.changed_without_bump.push(format!(
                    "seed {seed} bước {step} {op:?}: kết quả đổi, thế hệ {before} -> {after}"
                ));
            }
        }
        if bumps && after <= before {
            run.category.push(format!(
                "seed {seed} bước {step} {op:?}: đổi font mà thế hệ {before} -> {after}"
            ));
        }
        if !bumps && after != before {
            run.category.push(format!(
                "seed {seed} bước {step} {op:?}: thao tác thuần mà thế hệ {before} -> {after}"
            ));
        }
    }
    run
}

const SEEDS: [u64; 6] = [1, 7, 42, 2026, 0xDEAD_BEEF, 0x5EED_0017];
const STEPS: usize = 250;

/// Bản thật: qua chuỗi thao tác ngẫu nhiên, thế hệ không giảm; kết quả đổi thì thế hệ đã tăng (chiều
/// ngược lại không bắt buộc); thao tác đổi font tăng, thao tác thuần không tăng.
#[test]
fn generation_is_monotonic_and_covers_every_result_change() {
    let mut changes = 0;
    for seed in SEEDS {
        let run = run_model(seed, STEPS, None);
        assert_eq!(run.steps, STEPS);
        assert!(run.decreased.is_empty(), "{:?}", run.decreased);
        assert!(
            run.changed_without_bump.is_empty(),
            "{:?}",
            run.changed_without_bump
        );
        assert!(run.category.is_empty(), "{:?}", run.category);
        changes += run.result_changes;
    }
    // Mô hình không rỗng: kết quả chữ thật sự đổi nhiều lần (nếu không, so sánh trên là vô nghĩa).
    assert!(
        changes >= 20,
        "kết quả chữ chỉ đổi {changes} lần: mô hình quá yếu"
    );
}

/// Đột biến: bỏ tăng ở MỘT điểm đổi font (giữ nguyên việc xoá cache) phải làm mô hình đỏ. Với đổi
/// cấu hình dự phòng và gán generic, ngay cả oracle "kết quả đổi thì thế hệ phải tăng" (không dựa vào
/// phân loại thao tác) cũng đỏ: không có đột biến nào lọt vì oracle chỉ dựa vào chính cách phân loại.
#[test]
fn mutating_away_a_bump_turns_the_model_red() {
    for (op, oracle_alone_must_catch) in [
        (Op::LoadFont, false),
        (Op::SetConfigOk, true),
        (Op::SetGenericOk, true),
    ] {
        let mut category = 0;
        let mut oracle = 0;
        for seed in SEEDS {
            let run = run_model(seed, STEPS, Some(op));
            category += run.violations(true);
            oracle += run.violations(false);
        }
        assert!(category > 0, "bỏ tăng ở {op:?} mà mô hình vẫn xanh");
        if oracle_alone_must_catch {
            assert!(
                oracle > 0,
                "oracle kết quả-đổi-thì-tăng không bắt được đột biến {op:?}"
            );
        }
    }
}

/// Hợp đồng "chỉ so": giá trị đầu KHÔNG được hứa bằng 0 (dựng hệ thống chữ có thể đã tăng nó), nên test
/// chỉ kiểm: đọc không làm đổi, không giảm, tăng khi bộ font đổi. Không đặt chân lý nào vào giá trị tuyệt đối.
#[test]
fn generation_is_only_comparable_reads_are_stable_and_loads_increase() {
    for mut system in [
        TextSystem::deterministic(),
        TextSystem::with_font_data(BASE.to_vec()).unwrap(),
    ] {
        let first = system.generation();
        assert_eq!(system.generation(), first, "đọc không làm đổi giá trị");
        system.measure("abc", &TextStyle::new(16.0));
        assert_eq!(system.generation(), first, "đo không đổi giá trị");
        system.load_font(PRIMARY.to_vec()).unwrap();
        let second = system.generation();
        assert!(second > first, "nạp font phải tăng: {first} -> {second}");
        system.set_font_config(FontConfig::default()).unwrap();
        assert!(system.generation() > second, "set_font_config phải tăng");
    }
}

/// TTC tối thiểu hợp lệ dựng từ các TTF có sẵn (repo không có TTC): header `ttcf` v1.0, bảng offset,
/// rồi từng TTF nguyên vẹn đặt cách nhau 4 byte; offset bảng trong mỗi bảng thư mục được dời theo gốc
/// của font đó (offset bảng trong TTC tính từ đầu tệp).
fn make_ttc(fonts: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"ttcf");
    out.extend_from_slice(&1u16.to_be_bytes());
    out.extend_from_slice(&0u16.to_be_bytes());
    out.extend_from_slice(&(fonts.len() as u32).to_be_bytes());
    let mut bases = Vec::new();
    let mut end = 12 + 4 * fonts.len();
    for font in fonts {
        end = (end + 3) & !3;
        bases.push(end);
        end += font.len();
    }
    for base in &bases {
        out.extend_from_slice(&(*base as u32).to_be_bytes());
    }
    for (font, base) in fonts.iter().zip(&bases) {
        out.resize(*base, 0);
        out.extend_from_slice(font);
        let tables = u16::from_be_bytes([font[4], font[5]]) as usize;
        for i in 0..tables {
            let at = base + 12 + 16 * i + 8;
            let old = u32::from_be_bytes(out[at..at + 4].try_into().unwrap());
            out[at..at + 4].copy_from_slice(&(old + *base as u32).to_be_bytes());
        }
    }
    out
}

/// Face mà từng glyph của `text` thực sự dùng (họ `family`).
fn used_faces(system: &mut TextSystem, text: &str, family: FontFamily) -> Vec<fontdb::ID> {
    let style = TextStyle::new(16.0).with_family(family);
    let buffer = system.shape(text, &style, 1.0).expect("dàn được");
    buffer
        .layout_runs()
        .flat_map(|run| run.glyphs.iter().map(|g| g.font_id).collect::<Vec<_>>())
        .collect()
}

/// Nạp một TTC nhiều face: thế hệ tăng ĐÚNG MỘT lần cho một lần nạp (không phải một lần mỗi face; đây
/// là kiểm hành vi nội bộ, hợp đồng công khai chỉ đòi "có tăng"), cache bị xoá, mọi face vào cơ sở font
/// và là face của app. Riêng một hệ thống chỉ có TTC, face thứ hai dùng được thật (glyph chỉ có ở
/// face đó dàn bằng đúng face đó).
#[test]
fn loading_a_multi_face_collection_bumps_once_and_every_face_is_usable() {
    // `PRIMARY` phủ a-m, `ONE` phủ n-z (xem PROBES): glyph `n` chỉ có ở face thứ hai.
    let ttc = make_ttc(&[PRIMARY, ONE]);
    let mut system = system();
    let known: HashSet<fontdb::ID> = system.fonts.db().faces().map(|f| f.id).collect();
    system.measure("abc", &TextStyle::new(16.0));
    assert_eq!(system.cache.len(), 1);
    let before = system.generation();
    let id = system.load_font(ttc).unwrap();
    assert_eq!(
        system.generation(),
        before + 1,
        "một lần nạp TTC tăng một lần, không phải một lần mỗi face"
    );
    assert_eq!(system.cache.len(), 0, "nạp font xoá cache");
    let added: Vec<fontdb::ID> = system
        .fonts
        .db()
        .faces()
        .map(|f| f.id)
        .filter(|face| !known.contains(face))
        .collect();
    assert_eq!(added.len(), 2, "cả hai face của TTC vào cơ sở font");
    assert!(added.iter().all(|face| system.app_faces.contains(face)));
    assert_eq!(system.loaded.len(), 2, "chỉ face đầu được cấp FontId");
    let first_face = system.font(id).unwrap().id;
    assert!(added.contains(&first_face));
    // Face thứ hai dùng được thật: hệ thống chỉ có TTC (không có BASE phủ `n` làm dự phòng), glyph chỉ có
    // ở face thứ hai phải dàn bằng đúng face đó.
    let mut only = TextSystem::with_font_data(make_ttc(&[PRIMARY, ONE])).unwrap();
    let faces: Vec<fontdb::ID> = only.fonts.db().faces().map(|f| f.id).collect();
    assert_eq!(faces.len(), 2);
    let family = FontFamily::Font(only.mint(0));
    let first = only.loaded[0].id;
    let second = *faces.iter().find(|face| **face != first).unwrap();
    assert_eq!(used_faces(&mut only, "abc", family), [first; 3]);
    assert_eq!(
        used_faces(&mut only, "nnn", family),
        [second; 3],
        "glyph chỉ có ở face thứ hai phải dàn bằng face thứ hai của TTC"
    );
}

/// Nạp tới `MAX_FONTS` rồi nạp thêm một: lỗi `Budget`, trạng thái font không đổi (cơ sở font, danh
/// sách font, byte, cache, generic, cấu hình) và thế hệ KHÔNG đổi. Bump ở nhánh lỗi sẽ làm test đỏ.
#[test]
fn loading_past_max_fonts_fails_without_changing_any_state() {
    let mut system = system();
    while system.loaded.len() < MAX_FONTS {
        system.load_font(MONO.to_vec()).unwrap();
    }
    assert_eq!(system.loaded.len(), MAX_FONTS);
    system.measure("abc", &TextStyle::new(16.0));
    assert_eq!(system.cache.len(), 1);
    let faces = system.fonts.db().faces().count();
    let snapshot = (
        system.generation(),
        system.loaded.len(),
        system.font_bytes,
        system.app_faces.len(),
        system.cache.len(),
        system.generics,
        system.config.clone(),
    );
    for data in [PRIMARY.to_vec(), make_ttc(&[PRIMARY, ONE])] {
        let err = system.load_font(data).unwrap_err();
        assert!(
            matches!(&err, Error::Budget(m) if m.contains("loaded fonts")),
            "phải là lỗi Budget vượt MAX_FONTS: {err:?}"
        );
    }
    assert_eq!(system.fonts.db().faces().count(), faces, "không face mới");
    assert_eq!(
        snapshot,
        (
            system.generation(),
            system.loaded.len(),
            system.font_bytes,
            system.app_faces.len(),
            system.cache.len(),
            system.generics,
            system.config.clone(),
        ),
        "lỗi vượt MAX_FONTS không được đổi gì, kể cả thế hệ và cache"
    );
}

/// Lỗi không đổi trạng thái thì không tăng: font rác, vượt ngân sách BYTE, `FontId` lạ, họ không phải
/// generic. Vượt `MAX_FONTS` có test riêng (`loading_past_max_fonts_fails_without_changing_any_state`).
#[test]
fn failed_operations_do_not_bump() {
    let mut system = system();
    let mut other = TextSystem::deterministic();
    let foreign = other.load_font(PRIMARY.to_vec()).unwrap();
    let before = system.generation();
    assert!(system.load_font(vec![1, 2, 3]).is_err());
    assert!(system.load_font(Vec::new()).is_err());
    system.set_font_byte_budget(system.font_bytes).unwrap();
    assert!(matches!(
        system.load_font(PRIMARY.to_vec()),
        Err(Error::Budget(_))
    ));
    assert!(system.set_font_byte_budget(0).is_err());
    assert!(
        system
            .set_font_config(FontConfig::default().with_fallback(vec![foreign]))
            .is_err()
    );
    assert!(system.set_generic(FontFamily::Monospace, foreign).is_err());
    let own = system.mint(0);
    assert!(system.set_generic(FontFamily::Font(own), own).is_err());
    assert_eq!(system.generation(), before);
}

/// Cấu hình mới bằng cấu hình cũ vẫn là thành công và tăng (tăng thừa an toàn, bỏ sót thì không):
/// hợp đồng đã ghi ở `Context::text_generation`.
#[test]
fn successful_set_font_config_always_bumps_even_when_unchanged() {
    let mut system = system();
    let before = system.generation();
    system.set_font_config(FontConfig::default()).unwrap();
    let mid = system.generation();
    system.set_font_config(FontConfig::default()).unwrap();
    assert!(before < mid && mid < system.generation());
}

/// Mỗi điểm đổi font tăng thế hệ ĐÚNG MỘT HOẶC HƠN và cache bị xoá cùng lúc (hai việc đi cùng nhau).
#[test]
fn every_font_change_point_bumps_and_clears_the_cache() {
    let mut system = system();
    let style = TextStyle::new(16.0);
    let mut check = |name: &str, f: &mut dyn FnMut(&mut TextSystem)| {
        system.measure("abc", &style);
        assert_eq!(system.cache.len(), 1, "{name}: cache có mục trước khi đổi");
        let before = system.generation();
        f(&mut system);
        assert!(system.generation() > before, "{name} phải tăng thế hệ");
        assert_eq!(system.cache.len(), 0, "{name} phải xoá cache");
    };
    let mut loaded = None;
    check("load_font", &mut |s| {
        loaded = Some(s.load_font(PRIMARY.to_vec()).unwrap())
    });
    let id = loaded.unwrap();
    check("set_generic", &mut |s| {
        s.set_generic(FontFamily::Monospace, id).unwrap()
    });
    check("set_font_config", &mut |s| {
        s.set_font_config(FontConfig::default().with_fallback(vec![id]))
            .unwrap()
    });
}

/// Cache bị đuổi theo ngân sách bộ nhớ (hạn mức giảm, `fit`/`reconcile`) không đổi kết quả nên
/// KHÔNG tăng thế hệ; đo và vẽ nhiều lần, đổi scale cũng không.
#[test]
fn budget_eviction_measure_draw_and_scale_do_not_bump() {
    let mut ledger = MemoryLedger::with_profile(MemoryProfile::LowMemory);
    let mut system = system();
    system.attach_memory(&ledger).unwrap();
    let before = system.generation();
    let style = TextStyle::new(14.0);
    for i in 0..300 {
        let text = format!("{i:04} {}", "abc def ".repeat(30));
        system.measure(&text, &style);
        system.layout(&text, &style, 1.0);
        system.layout(&text, &style, 2.0);
    }
    let held = system.cache.bytes();
    let ui = ledger
        .register_cache(CacheDesc::new("ui.text", CacheKind::TextLayout).with_weight(255))
        .unwrap();
    system.fit_memory();
    system.reconcile_memory();
    assert!(
        system.cache.bytes() < held,
        "cache phải bị đuổi: {} < {held}",
        system.cache.bytes()
    );
    assert_eq!(system.generation(), before);
    drop(system);
    ledger.unregister_cache(ui).unwrap();
}

/// `system_font`/`font_by_name`/`is_monospace` không đổi kết quả dàn chữ nên không tăng (cần font hệ
/// thống; thiếu thì bỏ qua, CI đặt `MACON_REQUIRE_GPU` thì thiếu là lỗi).
#[test]
fn looking_up_system_fonts_does_not_bump() {
    let mut system = match TextSystem::new() {
        Ok(system) => system,
        Err(e) => {
            assert!(
                std::env::var_os("MACON_REQUIRE_GPU").is_none(),
                "MACON_REQUIRE_GPU set but no system fonts: {e}"
            );
            eprintln!("SKIPPED: {e}");
            return;
        }
    };
    let before = system.generation();
    assert!(system.system_font("No Such Family 7f3a").is_none());
    for name in [
        "Segoe UI",
        "Consolas",
        "Arial",
        "DejaVu Sans",
        "Liberation Sans",
        "Noto Sans",
    ] {
        if let Some(id) = system.system_font(name) {
            assert_eq!(system.font_by_name(name), Some(id));
            assert!(system.is_monospace(id).is_some());
        }
    }
    system.measure("abc", &TextStyle::new(16.0));
    assert_eq!(system.generation(), before);
}

/// Chỉ `bump_generation` được xoá cache dàn chữ: không rải `cache.clear()` ở chỗ đổi font nào khác
/// (một chỗ xoá cache mà quên tăng thế hệ sẽ để UI giữ cache cũ).
#[test]
fn only_bump_generation_clears_the_layout_cache() {
    let sources = [
        ("mod.rs", include_str!("mod.rs")),
        ("font.rs", include_str!("font.rs")),
        ("layout.rs", include_str!("layout.rs")),
        ("shaping.rs", include_str!("shaping.rs")),
        ("raster.rs", include_str!("raster.rs")),
        ("report.rs", include_str!("report.rs")),
        ("caret.rs", include_str!("caret.rs")),
        ("footprint.rs", include_str!("footprint.rs")),
        ("fallback.rs", include_str!("fallback.rs")),
        ("style.rs", include_str!("style.rs")),
        ("color.rs", include_str!("color.rs")),
    ];
    let hits: Vec<_> = sources
        .iter()
        .flat_map(|(name, src)| {
            src.lines()
                .enumerate()
                .filter(|(_, line)| {
                    line.contains("cache.clear()") && !line.trim_start().starts_with("//")
                })
                .map(move |(n, _)| format!("{name}:{}", n + 1))
        })
        .collect();
    assert_eq!(
        hits.len(),
        1,
        "cache.clear() chỉ được gọi trong bump_generation: {hits:?}"
    );
    assert!(hits[0].starts_with("mod.rs"), "{hits:?}");
}
