//! P1.3/P1.4: ngân sách tài nguyên tổng, chẩn đoán glyph bị bỏ, và không tăng bộ nhớ qua nhiều khung.

mod common;

use macon_engine::Error;
use macon_engine::ResourceBudget;
use macon_engine::display_list::{DisplayList, RectPrimitive, TextPrimitive, ViewportPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::offscreen::OffscreenRenderer;
use macon_engine::text::{TextStyle, TextSystem};

const MIB: u64 = 1 << 20;

/// Các test đo RAM tiến trình (và mọi test khác trong file) chạy lần lượt, để cấp phát của test khác
/// không làm nhiễu số đo.
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn serial() -> std::sync::MutexGuard<'static, ()> {
    SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn renderer() -> Option<OffscreenRenderer> {
    common::renderer(true)
}

fn rect(w: f32, h: f32) -> Rect {
    Rect::new(Point::new(0.0, 0.0), Size::new(w, h))
}

fn budget(gpu_mib: u64, cpu_mib: u64) -> ResourceBudget {
    ResourceBudget::new(gpu_mib * MIB, cpu_mib * MIB)
}

#[test]
fn target_over_total_budget_is_a_clear_error() {
    let _watchdog = common::watchdog!(300);
    let _serial = serial();
    let Some(mut r) = renderer() else { return };
    r.set_budget(budget(16, 16));
    // 2000x2000x4 = 16 MB đích + 16 MB đọc về + 4 MiB atlas > 16 MiB GPU.
    let result = r.render(
        &DisplayList::new(),
        Size::new(2000.0, 2000.0),
        1.0,
        Color::BLACK,
        None,
    );
    assert!(
        matches!(result, Err(Error::Budget(_))),
        "{:?}",
        result.map(|_| ())
    );
    // Vẫn dùng được sau lỗi.
    assert!(
        r.render(
            &DisplayList::new(),
            Size::new(32.0, 32.0),
            1.0,
            Color::BLACK,
            None
        )
        .is_ok()
    );
}

#[test]
fn cpu_budget_is_checked_separately_from_gpu() {
    let _watchdog = common::watchdog!(300);
    let _serial = serial();
    let Some(mut r) = renderer() else { return };
    r.set_budget(budget(1024, 1));
    let result = r.render(
        &DisplayList::new(),
        Size::new(1000.0, 1000.0),
        1.0,
        Color::BLACK,
        None,
    );
    assert!(
        matches!(result, Err(Error::Budget(_))),
        "{:?}",
        result.map(|_| ())
    );
}

#[test]
fn instances_over_budget_are_counted_and_reported() {
    let _watchdog = common::watchdog!(300);
    let _serial = serial();
    let Some(mut r) = renderer() else { return };
    r.set_budget(budget(8, 8)); // chừa ~4 MiB sau atlas: 65 536 hình * 64 B = 4 MiB, ta đưa 200 000
    let mut list = DisplayList::new();
    for _ in 0..200_000 {
        list.push_rect(RectPrimitive::new(rect(2.0, 2.0), Color::WHITE));
    }
    let result = r.render(&list, Size::new(16.0, 16.0), 1.0, Color::BLACK, None);
    assert!(
        matches!(result, Err(Error::Budget(_))),
        "{:?}",
        result.map(|_| ())
    );
    let diag = r.resource_stats().diagnostics;
    assert!(diag.rects_dropped > 0 && diag.over_budget > 0, "{diag:?}");
}

#[test]
fn viewport_texture_over_budget_is_reported() {
    let _watchdog = common::watchdog!(300);
    let _serial = serial();
    let Some(mut r) = renderer() else { return };
    r.set_budget(budget(5, 64)); // atlas 4 MiB + đích nhỏ; texture viewport 1000x1000x4 không vừa
    let mut list = DisplayList::new();
    list.push_viewport(ViewportPrimitive::new(
        rect(1000.0, 1000.0),
        Color::BLACK,
        DisplayList::new(),
    ));
    let result = r.render(&list, Size::new(1100.0, 10.0), 1.0, Color::BLACK, None);
    assert!(
        matches!(result, Err(Error::Budget(_))),
        "{:?}",
        result.map(|_| ())
    );
}

#[test]
fn glyph_cache_is_capped_inside_a_single_frame_and_drops_are_reported() {
    let _watchdog = common::watchdog!(300);
    let _serial = serial();
    let Some(mut r) = renderer() else { return };
    let Ok(mut text) = TextSystem::new() else {
        common::skip_required("no fonts");
        return;
    };
    // Mỗi cỡ chữ khác nhau là một khoá cache khác nhau, mọi glyph "W" đều không rỗng.
    let mut list = DisplayList::new();
    for i in 0..6_000 {
        list.push_text(TextPrimitive::new(
            Point::new(0.0, 0.0),
            "W",
            Color::WHITE,
            TextStyle::new(4.0 + i as f32 * 0.002),
        ));
    }
    let result = r.render(
        &list,
        Size::new(32.0, 32.0),
        1.0,
        Color::BLACK,
        Some(&mut text),
    );
    let stats = r.resource_stats();
    eprintln!("6000 distinct glyphs in one frame: {result:?} {stats:?}");
    assert!(stats.glyph_cache_entries <= 4096, "{stats:?}");
    // 6000 glyph khác nhau, cache chứa 4096: đúng 1904 glyph không vẽ được (không đếm lần vẽ lại).
    // (Glyph bị bỏ riêng lẻ + primitive bị bỏ nguyên khối khi cache đã đầy) = đúng số vượt trần.
    let diag = stats.diagnostics;
    assert_eq!(
        diag.glyphs_dropped + diag.texts_skipped,
        6_000 - 4_096,
        "{stats:?}"
    );
    assert!(
        stats.diagnostics.glyphs_dropped + stats.diagnostics.texts_skipped > 0,
        "glyph bị bỏ phải được đếm: {stats:?}"
    );
    assert!(result.is_err(), "không được báo thành công khi mất glyph");
}

/// Font cố định của các ca trần cache glyph: mỗi chữ cái của [`LETTERS`] là một glyph khác rỗng.
const FONT: &[u8] = include_bytes!("fonts/BeVietnamPro-Regular.ttf");

/// 52 chữ cái khác nhau.
const LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

/// Chữ đen tại (8, 6) dp có đúng `glyphs` khoá cache glyph khác nhau (mỗi đoạn một cỡ từ 6 dp, bước 1/16 dp, tối đa 52
/// chữ cái khác nhau, như `glyph_cache_content` của `src/offscreen/layer_tests.rs`) và đoạn "AB" cỡ 6 dp tại (8, 28)
/// dp: hai glyph đã nạp ở đoạn đầu, ở vùng không chồng chữ nào khác. `tail_first`: "AB" đứng đầu list thay vì cuối.
fn glyph_cap_scene(glyphs: usize, tail_first: bool) -> DisplayList {
    let tail = || {
        TextPrimitive::new(
            Point::new(8.0, 28.0),
            "AB",
            Color::BLACK,
            TextStyle::new(6.0),
        )
    };
    let mut list = DisplayList::new();
    if tail_first {
        list.push_text(tail());
    }
    let mut left = glyphs;
    let mut size = 6.0;
    while left > 0 {
        let n = left.min(LETTERS.len());
        list.push_text(TextPrimitive::new(
            Point::new(8.0, 6.0),
            &LETTERS[..n],
            Color::BLACK,
            TextStyle::new(size),
        ));
        left -= n;
        size += 0.0625;
    }
    if !tail_first {
        list.push_text(tail());
    }
    list
}

/// I-L1 của WP-LAYER (Codex layerb4-r7 mục 1): khung KHÔNG có lớp mà cache glyph chạm trần 4.096 mục giữ đúng quyết
/// định của `main`: primitive chữ bắt đầu khi cache đã có 4.096 mục bị bỏ nguyên khối (`texts_skipped`), kể cả khi mọi
/// glyph của nó đã nạp, và khung (vẽ lại một lần) báo `Error::Device`. Cảnh có 4.095, 4.096 hay 4.097 khoá rồi "AB"
/// (glyph đã nạp): 4.095 vẽ "AB" (ảnh bằng ảnh của cảnh có "AB" đứng đầu, từng byte), 4.096 bỏ "AB", 4.097 bỏ một glyph
/// rồi bỏ "AB". Số mong đợi suy từ mã của `main` (`TextRenderer::queue_text`, `OffscreenRenderer::render`); tệp này
/// chạy nguyên văn trên `origin/main` cho cùng kết quả (`changes/WP-LAYER.md`, nhật ký layerb4-fix7).
#[test]
fn glyph_cache_cap_without_layers_matches_main() {
    let _watchdog = common::watchdog!(300);
    let _serial = serial();
    let size = Size::new(48.0, 40.0);
    // (khoá, khung vẽ được, glyphs_dropped, texts_skipped, số mục cache)
    for (glyphs, ok, dropped, skipped, entries) in [
        (4_095, true, 0, 0, 4_095),
        (4_096, false, 0, 1, 4_096),
        (4_097, false, 1, 1, 4_096),
    ] {
        let what = format!("{glyphs} khoá");
        let Some(mut r) = renderer() else { return };
        let mut text = TextSystem::with_font_data(FONT.to_vec()).expect("font thử");
        let scene = glyph_cap_scene(glyphs, false);
        let result = r.render(&scene, size, 1.0, Color::WHITE, Some(&mut text));
        let stats = r.resource_stats();
        let d = stats.diagnostics;
        assert_eq!(
            (
                d.glyphs_dropped,
                d.texts_skipped,
                d.glyphs_unsupported,
                d.over_budget,
                stats.glyph_cache_entries
            ),
            (dropped, skipped, 0, 0, entries),
            "{what}: glyphs_dropped, texts_skipped, glyphs_unsupported, over_budget, số mục cache"
        );
        if !ok {
            assert!(
                matches!(result, Err(Error::Device(_))),
                "{what}: {:?}",
                result.map(|_| ())
            );
            continue;
        }
        let image = result.unwrap_or_else(|e| panic!("{what}: {e}"));
        let Some(mut reference) = renderer() else {
            return;
        };
        let mut text = TextSystem::with_font_data(FONT.to_vec()).expect("font thử");
        let want = reference
            .render(
                &glyph_cap_scene(glyphs, true),
                size,
                1.0,
                Color::WHITE,
                Some(&mut text),
            )
            .unwrap_or_else(|e| panic!("{what}, \"AB\" đứng đầu: {e}"));
        assert!(
            image.rgba == want.rgba,
            "{what}: ảnh khác ảnh của cảnh có \"AB\" đứng đầu"
        );
    }
}

#[test]
fn vietnamese_nfc_and_nfd_render_identically_and_lose_no_glyph() {
    let _watchdog = common::watchdog!(300);
    let _serial = serial();
    let Some(mut r) = renderer() else { return };
    let Ok(mut text) = TextSystem::new() else {
        common::skip_required("no fonts");
        return;
    };
    let draw = |r: &mut OffscreenRenderer, text: &mut TextSystem, s: &str| {
        let mut list = DisplayList::new();
        list.push_text(TextPrimitive::new(
            Point::new(2.0, 2.0),
            s,
            Color::WHITE,
            TextStyle::new(20.0),
        ));
        r.render(&list, Size::new(260.0, 40.0), 1.0, Color::BLACK, Some(text))
            .expect("render")
    };
    // Viết bằng escape để chắc chắn một bản dựng sẵn (NFC) và một bản tổ hợp (NFD).
    let nfc = "Ti\u{1ebf}ng Vi\u{1ec7}t \u{1eaf} \u{1eb1} \u{1eb5} \u{1edf} \u{1ed7} \u{1ef1}";
    let nfd = "Tie\u{302}\u{301}ng Vie\u{323}\u{302}t a\u{306}\u{301} a\u{306}\u{300} a\u{306}\u{303} o\u{31b}\u{309} o\u{302}\u{303} u\u{31b}\u{323}";
    assert_ne!(nfc, nfd);
    let (a, b) = (draw(&mut r, &mut text, nfc), draw(&mut r, &mut text, nfd));
    let differing = a
        .rgba
        .iter()
        .zip(&b.rgba)
        .filter(|(x, y)| x.abs_diff(**y) > 3)
        .count();
    assert_eq!(differing, 0, "NFC và NFD phải ra cùng ảnh");
    assert!(
        a.rgba.chunks(4).filter(|p| p[0] > 128).count() > 100,
        "phải có chữ"
    );
    assert_eq!(r.resource_stats().diagnostics.glyphs_dropped, 0);
}

#[test]
fn many_frames_do_not_grow_resources() {
    let _watchdog = common::watchdog!(300);
    let _serial = serial();
    let Some(mut r) = renderer() else { return };
    let Ok(mut text) = TextSystem::new() else {
        common::skip_required("no fonts");
        return;
    };
    let mut samples = Vec::new();
    let mut ram_mid = None;
    for frame in 0..5_000u32 {
        let mut inner = DisplayList::new();
        inner.push_rect(RectPrimitive::new(rect(8.0, 8.0), Color::WHITE));
        let mut list = DisplayList::new();
        list.push_text(TextPrimitive::new(
            Point::new(2.0, 2.0),
            "Tiếng Việt",
            Color::WHITE,
            TextStyle::new(14.0),
        ));
        // Viewport đổi cỡ mỗi khung để thử pool.
        list.push_viewport(ViewportPrimitive::new(
            rect(20.0 + (frame % 17) as f32, 20.0),
            Color::BLACK,
            inner,
        ));
        r.render(
            &list,
            Size::new(96.0, 48.0),
            1.0,
            Color::BLACK,
            Some(&mut text),
        )
        .expect("render");
        if frame == 999 {
            ram_mid = process_ram_mib();
        }
        if frame % 500 == 499 {
            let s = r.resource_stats();
            samples.push((
                frame + 1,
                s.glyph_cache_entries,
                s.viewport_textures,
                s.gpu_bytes_held,
            ));
        }
    }
    eprintln!("(frame, glyph_cache, viewport_textures, gpu_bytes_held): {samples:?}");
    // Sau khởi động: cache glyph và số texture phải cố định; byte GPU chỉ dao động theo cỡ viewport
    // đang dùng (chu kỳ 17 khung), không tăng theo thời gian.
    let later = &samples[1..];
    assert!(
        later.iter().all(|s| s.1 == later[0].1 && s.2 == later[0].2),
        "{samples:?}"
    );
    let (lo, hi) = later
        .iter()
        .fold((u64::MAX, 0), |(lo, hi), s| (lo.min(s.3), hi.max(s.3)));
    assert!(hi - lo < 8192, "byte GPU giữ tăng: {samples:?}");
    if let (Some(ram_mid), Some(ram_end)) = (ram_mid, process_ram_mib()) {
        eprintln!("RAM tiến trình: khung 1000 = {ram_mid} MiB, khung 5000 = {ram_end} MiB");
        assert!(ram_end < ram_mid + 64, "RAM tăng {ram_mid} → {ram_end} MiB");
    }
    assert_eq!(r.resource_stats().diagnostics.glyphs_dropped, 0);
}

/// RSS của tiến trình này (MiB) từ `/proc/self/status` (Linux); `None` nếu không đọc được.
#[cfg(target_os = "linux")]
fn process_ram_mib() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let kb: u64 = status
        .lines()
        .find_map(|l| l.strip_prefix("VmRSS:"))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()?;
    Some(kb / 1024)
}

/// Working set của tiến trình này (MiB) qua PowerShell; `None` nếu không đo được (không phải Windows).
#[cfg(not(target_os = "linux"))]
fn process_ram_mib() -> Option<u64> {
    let script = format!(
        "(Get-Process -Id {}).WorkingSet64 / 1MB",
        std::process::id()
    );
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<f64>()
        .ok()
        .map(|v| v as u64)
}

#[test]
fn shaping_many_distinct_strings_does_not_grow_memory_without_bound() {
    let _watchdog = common::watchdog!(300);
    let _serial = serial();
    let Ok(mut text) = TextSystem::new() else {
        common::skip_required("no fonts");
        return;
    };
    let style = TextStyle::new(14.0);
    let label =
        |i: u32| format!("Nhãn số {i}: Tiếng Việt có dấu ở mọi dòng, lần thứ {i} của phép đo");
    for i in 0..2_000 {
        text.measure(&label(i), &style); // khởi động
    }
    let Some(before) = process_ram_mib() else {
        common::skip_capability("không đo được RAM tiến trình trên nền tảng này");
        return;
    };
    for i in 2_000..12_000 {
        text.measure(&label(i), &style);
    }
    let after = process_ram_mib().expect("đo được lần đầu thì đo được lần sau");
    eprintln!("RAM sau 10000 chuỗi khác nhau: {before} → {after} MiB");
    assert!(
        after < before + 64,
        "RAM tăng {before} → {after} MiB (cache shape không giới hạn)"
    );
}

#[test]
fn color_glyphs_are_never_lost_silently() {
    let _watchdog = common::watchdog!(300);
    let _serial = serial();
    let Some(mut r) = renderer() else { return };
    let Ok(mut text) = TextSystem::new() else {
        common::skip_required("no fonts");
        return;
    };
    let mut list = DisplayList::new();
    list.push_text(TextPrimitive::new(
        Point::new(2.0, 2.0),
        "\u{1F600}\u{1F680}\u{2764}\u{FE0F}",
        Color::WHITE,
        TextStyle::new(24.0),
    ));
    let image = r
        .render(
            &list,
            Size::new(120.0, 40.0),
            1.0,
            Color::BLACK,
            Some(&mut text),
        )
        .expect("render");
    let lit = image
        .rgba
        .chunks(4)
        .filter(|p| p[0] > 16 || p[1] > 16 || p[2] > 16)
        .count();
    let diag = r.resource_stats().diagnostics;
    eprintln!("emoji: {lit} pixel sáng, {diag:?}");
    assert!(
        lit > 0 || diag.glyphs_unsupported > 0,
        "emoji không hiện và cũng không được đếm: {diag:?}"
    );
}

/// Ngân sách không biết VRAM thật: đặt ngân sách khổng lồ rồi xin nhiều hơn VRAM. GPU hết bộ nhớ
/// phải thành `Error::Budget` của GPU, không panic; lỗi khác là đỏ. (Nếu adapter đủ bộ nhớ cho cả cảnh thì render thành
/// công: cũng đạt, nhưng log ghi `OOM-INCONCLUSIVE`.)
#[test]
fn gpu_out_of_memory_is_an_error_not_a_panic() {
    let _watchdog = common::watchdog!(300);
    let _serial = serial();
    let Some(mut r) = common::renderer(false) else {
        return;
    };
    // Cần GPU có VRAM riêng: trên adapter phần mềm (lavapipe, WARP) "bộ nhớ GPU" là RAM máy, xin 12 GiB có thể
    // làm hết RAM của runner. Đó là giới hạn khả năng của môi trường, không phải lỗi: bỏ qua có chủ đích.
    if common::renderer(true).is_some_and(|sw| sw.adapter_name() == r.adapter_name()) {
        common::skip_capability(&format!(
            "adapter mặc định `{}` là adapter phần mềm, không có VRAM riêng",
            r.adapter_name()
        ));
        return;
    }
    r.set_budget(ResourceBudget::new(u64::MAX / 2, u64::MAX / 2));
    // 48 viewport 8192x8192x4 byte = 48 x 256 MiB = 12 GiB: nhiều hơn VRAM của GPU 8 GB.
    let mut list = DisplayList::new();
    for i in 0..48 {
        list.push_viewport(ViewportPrimitive::new(
            Rect::new(Point::new(0.0, i as f32), Size::new(8192.0, 8000.0)),
            Color::BLACK,
            DisplayList::new(),
        ));
    }
    let first = r.render(&list, Size::new(8192.0, 64.0), 1.0, Color::BLACK, None);
    // `Ok` không chứng minh gì về OOM (driver cấp đủ): nói rõ trong log, để không đọc nhầm "đạt" thành "đã kiểm OOM".
    let evidence = match &first {
        Err(Error::Budget(m)) if m.starts_with("GPU out of memory") => "OOM-OBSERVED",
        Ok(_) => "OOM-INCONCLUSIVE (driver cấp đủ, không có lỗi)",
        // Mất device, validation, ngân sách của engine: không phải lỗi mà test này đòi.
        Err(e) => panic!("OOM-INCONCLUSIVE: lần 1 phải là lỗi hết bộ nhớ GPU, được {e:?}"),
    };
    eprintln!("{evidence}: lần 1: {:?}", first.map(|_| ()));
    // Còn dùng được sau đó.
    r.set_budget(ResourceBudget::default());
    let second = r.render(
        &DisplayList::new(),
        Size::new(16.0, 16.0),
        1.0,
        Color::BLACK,
        None,
    );
    assert!(second.is_ok(), "sau OOM: {:?}", second.map(|_| ()));
}
