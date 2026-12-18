//! QA Core Hardening vòng 2: ngân sách tài nguyên, cache glyph, mất glyph im lặng, tăng RAM theo
//! thời gian, NFC/NFD. Chỉ dùng API công khai; không sửa mã sản phẩm. Mỗi test tên `QA-HR2-x`.
//!
//! Test nặng (glyph flood, RAM qua hàng nghìn khung, viewport lớn) đánh dấu `#[ignore]`, KHÔNG chạy trong CI;
//! chạy tay/nightly: `cargo test -p macon-engine --test hardening_repro2 -- --include-ignored --nocapture`
//! (đặt `MACON_TEST_TIMEOUT_SECS` lớn hơn nếu máy chậm; số viewport của b1 qua `QA_HR2_VIEWPORTS`).
//! Test nhẹ (d2, f1, f2) chạy trong CI.
//! RAM tiến trình đo bằng `tasklist` (Windows) hoặc `/proc/self/status` (Linux): xu hướng, không phải số chính xác.

// Dùng luồng; wasm32 không có luồng (ADR 0018).
#![cfg(not(target_arch = "wasm32"))]

mod common;

use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use macon_engine::display_list::{DisplayList, RectPrimitive, TextPrimitive, ViewportPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::offscreen::{Image, OffscreenRenderer};
use macon_engine::text::{TextStyle, TextSystem};

/// Renderer; thiếu adapter thì `skip_required` (panic khi `MACON_REQUIRE_GPU`).
fn renderer(software: bool) -> Option<OffscreenRenderer> {
    common::renderer(software)
}

fn text_system() -> Option<TextSystem> {
    match TextSystem::new() {
        Ok(t) => Some(t),
        Err(e) => {
            common::skip_required(&format!("no font: {e}"));
            None
        }
    }
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

/// RAM (working set) của tiến trình hiện tại, KiB.
fn rss_kib() -> u64 {
    #[cfg(windows)]
    {
        let pid = std::process::id().to_string();
        let out = std::process::Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
            .output()
            .expect("tasklist");
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        let last = text.trim().rsplit("\",\"").next().unwrap_or("");
        last.chars()
            .filter(char::is_ascii_digit)
            .collect::<String>()
            .parse()
            .unwrap_or(0)
    }
    #[cfg(not(windows))]
    {
        std::fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|s| {
                s.lines()
                    .find(|l| l.starts_with("VmRSS:"))
                    .and_then(|l| l.split_whitespace().nth(1)?.parse().ok())
            })
            .unwrap_or(0)
    }
}

fn mib(kib: u64) -> f64 {
    kib as f64 / 1024.0
}

/// Chạy `f` trong luồng riêng: bắt panic, báo treo sau `secs`.
fn guarded<T: Send + 'static>(
    secs: u64,
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let r = catch_unwind(AssertUnwindSafe(f)).map_err(|p| {
            p.downcast_ref::<String>()
                .cloned()
                .or_else(|| p.downcast_ref::<&str>().map(|s| (*s).to_string()))
                .unwrap_or_else(|| "panic".into())
        });
        let _ = tx.send(r);
    });
    rx.recv_timeout(Duration::from_secs(secs))
        .unwrap_or_else(|_| Err(format!("HANG: không có kết quả sau {secs}s")))
}

/// Bộ sinh số giả ngẫu nhiên cố định (LCG) để test lặp lại được.
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) as u32
    }
    fn range(&mut self, n: u32) -> u32 {
        self.next() % n
    }
}

const VIET: &str = "aàáảãạăằắẳẵặâầấẩẫậeèéẻẽẹêềếểễệiìíỉĩịoòóỏõọôồốổỗộơờớởỡợuùúủũụưừứửữựyỳýỷỹỵđ\
                    AÀÁẢÃẠĂẰẮẲẴẶÂẦẤẨẪẬEÈÉẺẼẸÊỀẾỂỄỆIÌÍỈĨỊOÒÓỎÕỌÔỒỐỔỖỘƠỜỚỞỠỢUÙÚỦŨỤƯỪỨỬỮỰYỲÝỶỸỴĐ";

fn viet_chars() -> Vec<char> {
    VIET.chars().collect()
}

fn lit(img: &Image) -> usize {
    img.rgba.chunks(4).filter(|p| p[0] > 24).count()
}

// ------------------------------------------------------------ (b) tổng ngân sách tài nguyên

/// Nhiều viewport 8192x8192 cùng một khung (mỗi cái hợp lệ, tổng vượt VRAM/RAM): kỳ vọng không
/// panic/treo/abort, hoặc `Err` rõ ràng. Số viewport lấy từ `QA_HR2_VIEWPORTS` (mặc định 24 ≈ 6 GiB).
/// Nặng + có thể làm máy phân trang nhiều: chỉ chạy tay.
#[test]
#[ignore = "nặng: nhiều GiB VRAM/RAM; số viewport qua QA_HR2_VIEWPORTS"]
fn qa_hr2_b1_many_large_viewports_total_budget() {
    let _wd = common::watchdog!(3600);
    let n: usize = std::env::var("QA_HR2_VIEWPORTS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(24);
    let Some(mut r) = renderer(false) else { return };
    let mut list = DisplayList::new();
    for i in 0..n {
        list.push_viewport(ViewportPrimitive::new(
            rect(0.0, 0.0, 8192.0, 8192.0),
            Color::rgb((i % 3) as f32 / 2.0, 0.5, 0.5),
            DisplayList::new(),
        ));
    }
    let before = rss_kib();
    let t = Instant::now();
    let out = guarded(300, move || {
        r.render(&list, Size::new(8192.0, 8192.0), 1.0, Color::BLACK, None)
            .map(|i| (i.width, i.height))
    });
    eprintln!(
        "viewports={n}: {out:?} in {:?}; RSS {:.0}->{:.0} MiB",
        t.elapsed(),
        mib(before),
        mib(rss_kib())
    );
    if let Err(why) = out {
        panic!("{n} viewport 8192²: panic/treo: {why}");
    }
}

/// Tổng hợp: 3,5 triệu hình (224 MB instance) + 4 viewport 4096² (256 MB) + chữ, trong một khung.
/// Mỗi phần hợp lệ; kỳ vọng không panic và RAM đỉnh < 4 GiB.
#[test]
#[ignore = "nặng: ~2 GB RAM"]
fn qa_hr2_b2_instances_plus_viewports_plus_text() {
    let _wd = common::watchdog!(3600);
    let Some(mut r) = renderer(true) else { return };
    let Some(mut ts) = text_system() else { return };
    let mut list = DisplayList::new();
    let one = RectPrimitive::new(rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
    for _ in 0..3_500_000 {
        list.push_rect(one.clone());
    }
    for _ in 0..4 {
        let mut content = DisplayList::new();
        content.push_text(TextPrimitive::new(
            Point::new(4.0, 4.0),
            "Đặng Ữ",
            Color::WHITE,
            TextStyle::new(24.0),
        ));
        list.push_viewport(ViewportPrimitive::new(
            rect(0.0, 0.0, 4096.0, 4096.0),
            Color::BLACK,
            content,
        ));
    }
    list.push_text(TextPrimitive::new(
        Point::new(4.0, 4.0),
        "Xin chào",
        Color::WHITE,
        TextStyle::new(24.0),
    ));
    let out = guarded(300, move || {
        let res = r
            .render(
                &list,
                Size::new(1024.0, 1024.0),
                1.0,
                Color::BLACK,
                Some(&mut ts),
            )
            .map(|i| (i.width, i.height));
        (res, rss_kib())
    });
    match out {
        Err(why) => panic!("panic/treo: {why}"),
        Ok((res, peak)) => {
            eprintln!("result {res:?}; RSS cuối {:.0} MiB", mib(peak));
            assert!(mib(peak) < 4096.0, "RSS {:.0} MiB", mib(peak));
        }
    }
}

// ------------------------------------------------------------ (c) cache glyph trong một khung

fn distinct_glyph_scene(count: usize, canvas: f32) -> DisplayList {
    let chars = viet_chars();
    let mut rng = Lcg(7);
    let mut list = DisplayList::new();
    for i in 0..count {
        let c = chars[rng.range(chars.len() as u32) as usize];
        // Cỡ khác nhau (đến 0,05 dp) làm mỗi cặp (glyph, cỡ) khác nhau.
        let size = 6.0 + rng.range(4000) as f32 * 0.05;
        let x = (i % 100) as f32 * (canvas / 100.0);
        let y = ((i / 100) % 100) as f32 * (canvas / 100.0);
        list.push_text(TextPrimitive::new(
            Point::new(x, y),
            c.to_string(),
            Color::WHITE,
            TextStyle::new(size),
        ));
    }
    list
}

fn glyph_flood(count: usize, secs: u64, max_growth_mib: f64) {
    let Some(mut r) = renderer(true) else { return };
    let Some(mut ts) = text_system() else { return };
    let list = distinct_glyph_scene(count, 800.0);
    let before = rss_kib();
    let t = Instant::now();
    let out = guarded(secs, move || {
        let res = r
            .render(
                &list,
                Size::new(800.0, 800.0),
                1.0,
                Color::BLACK,
                Some(&mut ts),
            )
            .map(|i| i.width);
        (res, rss_kib(), r.resource_stats())
    });
    match out {
        Err(why) => panic!("{count} glyph khác nhau: {why}"),
        Ok((res, after, stats)) => {
            let growth = mib(after) - mib(before);
            eprintln!(
                "{count} glyph: {res:?} trong {:?}; RSS {:.0}->{:.0} MiB (+{growth:.0}); stats {stats:?}",
                t.elapsed(),
                mib(before),
                mib(after)
            );
            assert!(
                growth < max_growth_mib,
                "RAM tăng {growth:.0} MiB (> {max_growth_mib})"
            );
            assert!(
                stats.glyph_cache_entries < 1_000_000,
                "cache glyph {} mục sau một khung",
                stats.glyph_cache_entries
            );
        }
    }
}

/// 100.000 glyph khác nhau (cỡ khác nhau) trong MỘT khung: không panic, không treo (≤ 300 s),
/// RAM tăng < 1,5 GiB.
#[test]
#[ignore = "chậm ở build debug (hàng chục giây đến vài phút)"]
fn qa_hr2_c1_100k_distinct_glyphs_in_one_frame() {
    let _wd = common::watchdog!(3600);
    glyph_flood(100_000, 600, 1536.0);
}

/// 1.000.000 glyph khác nhau trong một khung: cùng kỳ vọng, RAM tăng < 3 GiB, ≤ 30 phút.
#[test]
#[ignore = "rất nặng/chậm"]
fn qa_hr2_c2_1m_distinct_glyphs_in_one_frame() {
    let _wd = common::watchdog!(3600);
    glyph_flood(1_000_000, 1800, 3072.0);
}

/// Nhiều nghìn khung, mỗi khung chữ/cỡ mới (không lặp): RAM tiến trình không tăng đơn điệu quá
/// 64 MiB giữa khung 1000 và 4000 (cache cosmic-text/swash/atlas phải có trần).
#[test]
#[ignore = "chậm: 4000 khung"]
fn qa_hr2_c3_ram_over_thousands_of_frames_with_new_text_each_frame() {
    let _wd = common::watchdog!(3600);
    let Some(mut r) = renderer(true) else { return };
    let Some(mut ts) = text_system() else { return };
    let chars = viet_chars();
    let mut rng = Lcg(99);
    let mut series = Vec::new();
    let out = guarded(1500, move || {
        for frame in 0..4000u32 {
            let mut list = DisplayList::new();
            for k in 0..10 {
                let word: String = (0..6 + rng.range(6))
                    .map(|_| chars[rng.range(chars.len() as u32) as usize])
                    .collect();
                list.push_text(TextPrimitive::new(
                    Point::new(4.0, 4.0 + k as f32 * 28.0),
                    word,
                    Color::WHITE,
                    TextStyle::new(10.0 + rng.range(120) as f32 * 0.25),
                ));
            }
            r.render(
                &list,
                Size::new(320.0, 300.0),
                1.0,
                Color::BLACK,
                Some(&mut ts),
            )
            .expect("render");
            if frame % 500 == 0 {
                series.push((frame, rss_kib(), r.resource_stats().glyph_cache_entries));
            }
        }
        series
    });
    let series = out.unwrap_or_else(|why| panic!("{why}"));
    for (f, rss, cache) in &series {
        eprintln!("frame {f}: RSS {:.0} MiB, cache {cache}", mib(*rss));
    }
    let at = |f: u32| series.iter().find(|s| s.0 == f).map(|s| mib(s.1)).unwrap();
    let growth = at(3500) - at(1000);
    assert!(
        growth < 64.0,
        "RAM tăng {growth:.0} MiB giữa khung 1000 và 3500 (kỳ vọng < 64)"
    );
}

// ------------------------------------------------------------ (d) mất glyph im lặng

/// Lưới ô 128x128 dp, mỗi ô một glyph khác nhau (cỡ 60..90 dp): vượt sức chứa atlas. Kỳ vọng:
/// hoặc `Err` rõ ràng, hoặc `Ok` mà MỌI ô có glyph đều được vẽ (không mất im lặng). Tham chiếu:
/// cùng các ô vẽ theo từng lô nhỏ (vừa atlas).
#[test]
#[ignore = "nặng: ảnh 8192x8192 và nhiều lần vẽ"]
fn qa_hr2_d1_atlas_overflow_must_not_drop_glyphs_silently() {
    let _wd = common::watchdog!(3600);
    let Some(mut r) = renderer(true) else { return };
    let Some(mut ts) = text_system() else { return };
    const COLS: usize = 64;
    const CELL: f32 = 128.0;
    let chars = viet_chars();
    let mut cells = Vec::new();
    'outer: for size in 60..=90 {
        for c in &chars {
            cells.push((*c, size as f32));
            if cells.len() == COLS * COLS {
                break 'outer;
            }
        }
    }
    let n = cells.len();
    let scene = move |range: std::ops::Range<usize>| {
        let mut l = DisplayList::new();
        for i in range {
            let (c, s) = cells[i];
            l.push_text(TextPrimitive::new(
                Point::new((i % COLS) as f32 * CELL, (i / COLS) as f32 * CELL),
                c.to_string(),
                Color::WHITE,
                TextStyle::new(s),
            ));
        }
        l
    };
    let size = Size::new(COLS as f32 * CELL, COLS as f32 * CELL);
    let out = guarded(900, move || {
        // Tham chiếu theo lô 300 ô.
        let mut expected = vec![false; n];
        for start in (0..n).step_by(300) {
            let end = (start + 300).min(n);
            let img = r
                .render(&scene(start..end), size, 1.0, Color::BLACK, Some(&mut ts))
                .expect("reference batch");
            for (i, slot) in expected.iter_mut().enumerate().take(end).skip(start) {
                *slot = cell_lit(&img, i % COLS, i / COLS, CELL as u32);
            }
        }
        let full = r.render(&scene(0..n), size, 1.0, Color::BLACK, Some(&mut ts));
        (
            expected,
            full.map(|img| {
                (0..n)
                    .map(|i| cell_lit(&img, i % COLS, i / COLS, CELL as u32))
                    .collect::<Vec<_>>()
            }),
        )
    });
    let (expected, full) = out.unwrap_or_else(|why| panic!("{why}"));
    match full {
        Err(e) => eprintln!("OK: trả lỗi rõ ràng ({e})"),
        Ok(got) => {
            let missing = (0..n).filter(|&i| expected[i] && !got[i]).count();
            let total = expected.iter().filter(|&&e| e).count();
            eprintln!("{missing}/{total} ô có glyph bị mất");
            assert_eq!(
                missing, 0,
                "{missing}/{total} glyph bị bỏ im lặng khi atlas đầy (render trả Ok)"
            );
        }
    }
}

fn cell_lit(img: &Image, col: usize, row: usize, cell: u32) -> bool {
    let (x0, y0) = (col as u32 * cell, row as u32 * cell);
    (y0..y0 + cell).any(|y| (x0..x0 + cell).any(|x| img.pixel(x, y)[0] > 24))
}

/// Glyph màu (emoji) trong cỡ chữ thường: kỳ vọng có pixel được vẽ, hoặc `Err`, hoặc được đếm trong
/// `Diagnostics::glyphs_unsupported` (không bỏ im lặng)
/// (TC-10 của GALLERY_SPEC có emoji). Bỏ qua nếu hệ thống không có font emoji.
#[test]
fn qa_hr2_d2_color_emoji_is_not_dropped_silently() {
    let _wd = common::watchdog!(240);
    let Some(mut r) = renderer(true) else { return };
    let Some(mut ts) = text_system() else { return };
    let mut list = DisplayList::new();
    list.push_text(TextPrimitive::new(
        Point::new(8.0, 8.0),
        "\u{1F600}\u{1F680}\u{2764}\u{FE0F}",
        Color::WHITE,
        TextStyle::new(48.0),
    ));
    let img = match r.render(
        &list,
        Size::new(256.0, 80.0),
        1.0,
        Color::BLACK,
        Some(&mut ts),
    ) {
        Ok(i) => i,
        Err(_) => return,
    };
    let lit_px = lit(&img);
    let unsupported = r.resource_stats().diagnostics.glyphs_unsupported;
    eprintln!("emoji: {lit_px} pixel sáng, glyphs_unsupported = {unsupported}");
    assert!(
        lit_px > 100 || unsupported > 0,
        "emoji không vẽ ra pixel ({lit_px}) và cũng không được đếm trong Diagnostics: bị bỏ im lặng"
    );
}

// ------------------------------------------------------------ (e) RAM theo thời gian, cảnh ổn định

/// 5000 khung cùng một cảnh (hình + chữ + viewport có chữ): RAM giữa khung 1000 và 5000 không tăng
/// quá 32 MiB; cache glyph, pool viewport không phình; texture viewport không tạo thêm sau khởi động.
#[test]
#[ignore = "chậm: 5000 khung"]
fn qa_hr2_e1_stable_scene_memory_is_flat_over_5000_frames() {
    let _wd = common::watchdog!(3600);
    let Some(mut r) = renderer(true) else { return };
    let Some(mut ts) = text_system() else { return };
    let mut content = DisplayList::new();
    content.push_text(TextPrimitive::new(
        Point::new(4.0, 4.0),
        "Viewport Đặng",
        Color::WHITE,
        TextStyle::new(16.0),
    ));
    let mut list = DisplayList::new();
    list.push_rect(
        RectPrimitive::new(rect(0.0, 0.0, 300.0, 200.0), Color::rgb(0.1, 0.2, 0.3)).rounded(8.0),
    );
    list.push_text(TextPrimitive::new(
        Point::new(10.0, 10.0),
        "Tiếng Việt ữ Ặ Đ",
        Color::WHITE,
        TextStyle::new(20.0),
    ));
    list.push_viewport(ViewportPrimitive::new(
        rect(20.0, 60.0, 200.0, 100.0),
        Color::BLACK,
        content,
    ));
    let out = guarded(1500, move || {
        let mut series = Vec::new();
        let mut first_stats = None;
        for frame in 0..5000u32 {
            r.render(
                &list,
                Size::new(300.0, 200.0),
                1.0,
                Color::BLACK,
                Some(&mut ts),
            )
            .expect("render");
            if frame == 50 {
                first_stats = Some(r.resource_stats());
            }
            if frame % 500 == 0 || frame == 4999 {
                series.push((frame, rss_kib()));
            }
        }
        (series, first_stats.unwrap(), r.resource_stats())
    });
    let (series, s50, s_end) = out.unwrap_or_else(|why| panic!("{why}"));
    for (f, rss) in &series {
        eprintln!("frame {f}: RSS {:.0} MiB", mib(*rss));
    }
    eprintln!("stats@50 {s50:?}\nstats@end {s_end:?}");
    let at = |f: u32| series.iter().find(|s| s.0 == f).map(|s| mib(s.1)).unwrap();
    let growth = at(4999) - at(1000);
    assert!(
        growth < 32.0,
        "RAM tăng {growth:.0} MiB giữa khung 1000 và 4999"
    );
    assert_eq!(
        s_end.viewport_textures_created, s50.viewport_textures_created,
        "texture viewport tiếp tục được tạo mới sau khởi động (pool không tái dùng)"
    );
    assert!(
        s_end.glyph_cache_entries <= s50.glyph_cache_entries + 8,
        "cache glyph phình"
    );
    assert_eq!(s_end.viewport_textures, s50.viewport_textures);
}

// ------------------------------------------------------------ (f) NFC/NFD

fn bbox(img: &Image) -> Option<(u32, u32, u32, u32)> {
    let mut b: Option<(u32, u32, u32, u32)> = None;
    for y in 0..img.height {
        for x in 0..img.width {
            if img.pixel(x, y)[0] > 24 {
                b = Some(match b {
                    None => (x, y, x, y),
                    Some((a, c, d, e)) => (a.min(x), c.min(y), d.max(x), e.max(y)),
                });
            }
        }
    }
    b
}

/// NFC và NFD của cùng chuỗi tiếng Việt phải VẼ tương đương: cùng bề rộng đo (±0,5 dp), hộp bao
/// pixel lệch ≤ 1 px, số pixel sáng lệch ≤ 8%.
#[test]
fn qa_hr2_f1_vietnamese_nfc_and_nfd_render_equivalently() {
    let _wd = common::watchdog!(240);
    let Some(mut r) = renderer(true) else { return };
    let Some(mut ts) = text_system() else { return };
    let pairs = [
        ("\u{1EB6}", "A\u{0323}\u{0306}"),
        ("\u{1EEF}", "u\u{031B}\u{0303}"),
        (
            "Ti\u{1EBF}ng Vi\u{1EC7}t",
            "Tie\u{0302}\u{0301}ng Vie\u{0302}\u{0323}t",
        ),
        (
            "\u{0110}\u{1EB7}ng V\u{0103}n \u{1EEE}",
            "\u{0110}a\u{0306}\u{0323}ng Va\u{0306}n U\u{031B}\u{0303}",
        ),
    ];
    let mut failures = Vec::new();
    for scale in [1.0_f32, 2.0] {
        for (nfc, nfd) in pairs {
            let style = TextStyle::new(32.0);
            let (wa, wb) = (ts.measure(nfc, &style).width, ts.measure(nfd, &style).width);
            let mut render = |s: &str| {
                let mut l = DisplayList::new();
                l.push_text(TextPrimitive::new(
                    Point::new(10.0, 10.0),
                    s,
                    Color::WHITE,
                    style,
                ));
                r.render(
                    &l,
                    Size::new(400.0, 80.0),
                    scale,
                    Color::BLACK,
                    Some(&mut ts),
                )
                .expect("render")
            };
            let (ia, ib) = (render(nfc), render(nfd));
            let (la, lb) = (lit(&ia), lit(&ib));
            let (ba, bb) = (bbox(&ia), bbox(&ib));
            let ratio = (la as f64 - lb as f64).abs() / la.max(1) as f64;
            let box_diff = match (ba, bb) {
                (Some(a), Some(b)) => [
                    a.0.abs_diff(b.0),
                    a.1.abs_diff(b.1),
                    a.2.abs_diff(b.2),
                    a.3.abs_diff(b.3),
                ]
                .into_iter()
                .max()
                .unwrap(),
                _ => u32::MAX,
            };
            eprintln!(
                "scale {scale} {nfc:?}: width {wa:.2}/{wb:.2}, lit {la}/{lb} ({:.1}%), bbox {ba:?}/{bb:?}",
                ratio * 100.0
            );
            if (wa - wb).abs() > 0.5 {
                failures.push(format!("scale {scale} {nfc:?}: bề rộng {wa:.2} vs {wb:.2}"));
            }
            if ratio > 0.08 {
                failures.push(format!(
                    "scale {scale} {nfc:?}: pixel sáng {la} vs {lb} ({:.1}%)",
                    ratio * 100.0
                ));
            }
            if box_diff > 1 {
                failures.push(format!(
                    "scale {scale} {nfc:?}: hộp bao lệch {box_diff}px ({ba:?} vs {bb:?})"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Tập ký tự tiếng Việt: không glyph nào bị bỏ (có pixel) khi vẽ lần lượt, trừ khoảng trắng.
#[test]
fn qa_hr2_f2_every_vietnamese_letter_draws_pixels() {
    let _wd = common::watchdog!(240);
    let Some(mut r) = renderer(true) else { return };
    let Some(mut ts) = text_system() else { return };
    let mut blank = HashSet::new();
    for c in viet_chars() {
        let mut l = DisplayList::new();
        l.push_text(TextPrimitive::new(
            Point::new(4.0, 4.0),
            c.to_string(),
            Color::WHITE,
            TextStyle::new(32.0),
        ));
        let img = r
            .render(&l, Size::new(64.0, 64.0), 1.0, Color::BLACK, Some(&mut ts))
            .expect("render");
        if lit(&img) == 0 {
            blank.insert(c);
        }
    }
    assert!(blank.is_empty(), "chữ không vẽ ra pixel: {blank:?}");
}
