//! QA lần 5: ngân sách nhiều lớp. Chỉ API công khai. Mỗi test tên `qa_p5_*`.
//! Chạy: `cargo test -p macon-engine --test qa_p5_budget -- --test-threads=1 --nocapture`
//! (test nặng `#[ignore]`: thêm `--include-ignored`; 1a/1b chạy từng cái bằng `--exact`, xem doc của `glyph_peak`).
//! RAM đo bằng `tasklist`/`/proc`, lấy mẫu mỗi 50 ms. Thiếu adapter/font: `skip_required` (fail khi `MACON_REQUIRE_GPU`).
mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use macon_engine::display_list::{DisplayList, RectPrimitive, TextPrimitive, ViewportPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::offscreen::OffscreenRenderer;
use macon_engine::text::{TextStyle, TextSystem};
use macon_engine::{Error, ResourceBudget};

fn setup() -> Option<(OffscreenRenderer, TextSystem)> {
    let r = common::renderer(true)?;
    match TextSystem::new() {
        Ok(t) => Some((r, t)),
        Err(e) => {
            common::skip_required(&format!("no font: {e}"));
            None
        }
    }
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

fn rss_kib() -> u64 {
    #[cfg(windows)]
    {
        let pid = std::process::id().to_string();
        let out = std::process::Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
            .output()
            .expect("tasklist");
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        text.trim()
            .rsplit("\",\"")
            .next()
            .unwrap_or("")
            .chars()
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

/// Chạy `f` và trả (kết quả, RAM đỉnh quan sát được − RAM trước khi chạy), MiB.
fn with_peak<T>(f: impl FnOnce() -> T) -> (T, f64) {
    let base = rss_kib();
    let peak = Arc::new(AtomicU64::new(base));
    let stop = Arc::new(AtomicBool::new(false));
    let (p2, s2) = (peak.clone(), stop.clone());
    let h = std::thread::spawn(move || {
        while !s2.load(Ordering::Relaxed) {
            p2.fetch_max(rss_kib(), Ordering::Relaxed);
            std::thread::sleep(Duration::from_millis(50));
        }
    });
    let out = f();
    stop.store(true, Ordering::Relaxed);
    let _ = h.join();
    peak.fetch_max(rss_kib(), Ordering::Relaxed);
    (
        out,
        (peak.load(Ordering::Relaxed) as f64 - base as f64) / 1024.0,
    )
}

fn glyph_scene(chars: usize) -> DisplayList {
    let mut l = DisplayList::new();
    l.push_text(TextPrimitive::new(
        Point::new(0.0, 0.0),
        "W".repeat(chars),
        Color::WHITE,
        TextStyle::new(8.0).wrapped(4000.0),
    ));
    l
}

/// Đo RAM đỉnh của một lần vẽ 2 triệu glyph (chữ 'W' liên tiếp) với ngân sách CPU `cpu_mib`, TRONG MỘT
/// TIẾN TRÌNH RIÊNG (đo hai chế độ trong cùng tiến trình bị lệch vì allocator giữ lại bộ nhớ đã
/// giải phóng). Chạy từng cái bằng `--exact` rồi so hai số đỉnh; chênh lệch kỳ vọng ≈ 123 MiB
/// (2.000.000 instance x 64 B) trừ phần ngân sách cho phép (16 MiB).
fn glyph_peak(cpu_mib: u64) -> (Result<u32, Error>, f64) {
    let Some((mut r, mut ts)) = setup() else {
        return (Ok(0), 0.0);
    };
    let list = glyph_scene(2_000_000);
    r.set_budget(ResourceBudget {
        max_gpu_bytes: 4 << 30,
        max_cpu_bytes: cpu_mib << 20,
    });
    let (out, peak) = with_peak(|| {
        r.render(
            &list,
            Size::new(1024.0, 1024.0),
            1.0,
            Color::BLACK,
            Some(&mut ts),
        )
        .map(|i| i.width)
    });
    eprintln!(
        "PEAK cpu_budget={cpu_mib} MiB: {out:?} RAM đỉnh +{peak:.0} MiB; {:?}",
        r.resource_stats().diagnostics
    );
    (out, peak)
}

/// Chế độ A: ngân sách lớn (tham chiếu).
#[test]
#[ignore = "nặng; chạy riêng từng test bằng --exact"]
fn qa_p5_1a_glyph_peak_big_budget() {
    let _wd = common::watchdog!(600);
    let (out, _) = glyph_peak(4096);
    assert!(out.is_ok());
}

/// Chế độ B: ngân sách CPU 16 MiB: kỳ vọng `Err(Budget)`; RAM đỉnh in ra để so với chế độ A (khác
/// nhau ≥ ~100 MiB nếu không cấp phát instance vượt ngân sách). Ngưỡng cứng: đỉnh B < đỉnh A − 64 MiB,
/// đọc từ biến môi trường `QA_P5_PEAK_A_MIB` (số đỉnh của chế độ A đo ở tiến trình trước).
#[test]
#[ignore = "nặng; chạy riêng bằng --exact; đặt QA_P5_PEAK_A_MIB"]
fn qa_p5_1b_glyph_peak_small_budget() {
    let _wd = common::watchdog!(600);
    let (out, peak) = glyph_peak(16);
    assert!(
        matches!(out, Err(Error::Budget(_))),
        "kỳ vọng Err(Budget), được {out:?}"
    );
    if let Some(a) = std::env::var("QA_P5_PEAK_A_MIB")
        .ok()
        .and_then(|v| v.parse::<f64>().ok())
    {
        assert!(
            peak + 64.0 < a,
            "đỉnh {peak:.0} MiB (16 MiB) không thấp hơn đỉnh {a:.0} MiB (lớn) ≥ 64 MiB: instance bị cấp phát rồi mới cắt"
        );
    }
}

/// Nhiều lớp cùng lúc, mỗi lớp vừa ngân sách nhưng tổng vượt: viewport 2048² (16 MiB) x3 + 300.000 hình
/// (19 MiB CPU+GPU) + chữ + atlas, ngân sách GPU 48 MiB → `Err(Budget)`, không panic, và sau đó
/// cùng renderer vẽ lại cảnh nhỏ được.
#[test]
fn qa_p5_2_layers_over_total_budget_error_not_oom() {
    let _wd = common::watchdog!(300);
    let Some((mut r, mut ts)) = setup() else {
        return;
    };
    r.set_budget(ResourceBudget {
        max_gpu_bytes: 48 << 20,
        max_cpu_bytes: 1 << 30,
    });
    let mut list = DisplayList::new();
    let one = RectPrimitive::new(rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
    for _ in 0..300_000 {
        list.push_rect(one);
    }
    for _ in 0..3 {
        let mut content = DisplayList::new();
        content.push_text(TextPrimitive::new(
            Point::new(2.0, 2.0),
            "Đặng",
            Color::WHITE,
            TextStyle::new(16.0),
        ));
        list.push_viewport(ViewportPrimitive::new(
            rect(0.0, 0.0, 2048.0, 2048.0),
            Color::BLACK,
            content,
        ));
    }
    list.push_text(TextPrimitive::new(
        Point::new(2.0, 2.0),
        "Xin chào",
        Color::WHITE,
        TextStyle::new(16.0),
    ));
    let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        r.render(
            &list,
            Size::new(1024.0, 1024.0),
            1.0,
            Color::BLACK,
            Some(&mut ts),
        )
        .map(|i| i.width)
    }));
    eprintln!("tổng vượt: {out:?}; {:?}", r.resource_stats());
    match out {
        Err(_) => panic!("panic"),
        Ok(Err(Error::Budget(_))) => {}
        Ok(other) => panic!("kỳ vọng Err(Budget), được {other:?}"),
    }
    // Phục hồi.
    r.set_budget(ResourceBudget::default());
    assert!(
        r.render(
            &DisplayList::new(),
            Size::new(64.0, 64.0),
            1.0,
            Color::BLACK,
            None
        )
        .is_ok()
    );
}

/// Viewport + chữ + hình + atlas cùng tồn tại trong một khung dưới ngân sách: `Ok` và mỗi lớp thật sự
/// được vẽ (viewport có pixel nền xanh lục, hình đỏ, chữ trắng).
#[test]
fn qa_p5_3_layers_within_budget_all_drawn() {
    let _wd = common::watchdog!(300);
    let Some((mut r, mut ts)) = setup() else {
        return;
    };
    let mut content = DisplayList::new();
    content.push_text(TextPrimitive::new(
        Point::new(4.0, 4.0),
        "Đặng",
        Color::WHITE,
        TextStyle::new(20.0),
    ));
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        rect(0.0, 0.0, 40.0, 40.0),
        Color::rgb(1.0, 0.0, 0.0),
    ));
    list.push_viewport(ViewportPrimitive::new(
        rect(60.0, 0.0, 120.0, 60.0),
        Color::rgb(0.0, 0.5, 0.0),
        content,
    ));
    list.push_text(TextPrimitive::new(
        Point::new(4.0, 70.0),
        "Xin chào",
        Color::WHITE,
        TextStyle::new(20.0),
    ));
    let img = r
        .render(
            &list,
            Size::new(200.0, 110.0),
            1.0,
            Color::BLACK,
            Some(&mut ts),
        )
        .expect("render");
    assert_eq!(img.pixel(10, 10)[..3], [255, 0, 0], "hình đỏ");
    let green = img.pixel(170, 50);
    assert!(green[1] > 100 && green[0] < 40, "nền viewport {green:?}");
    let white_in_viewport = (0..60u32)
        .flat_map(|y| (60..180u32).map(move |x| (x, y)))
        .filter(|&(x, y)| img.pixel(x, y)[0] > 200)
        .count();
    let white_text = (70..100u32)
        .flat_map(|y| (0..100u32).map(move |x| (x, y)))
        .filter(|&(x, y)| img.pixel(x, y)[0] > 200)
        .count();
    assert!(
        white_in_viewport > 30,
        "chữ trong viewport: {white_in_viewport}"
    );
    assert!(white_text > 30, "chữ ngoài: {white_text}");
    let s = r.resource_stats();
    assert_eq!(s.diagnostics.over_budget, 0);
}
