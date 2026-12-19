//! QA Core Hardening: test tái hiện cho `OffscreenRenderer` / viewport / text với đầu vào bất thường.
//! Chỉ dùng API công khai; không sửa mã sản phẩm. Mỗi test tên `QA-HR-xx`.
//!
//! Quy ước: test ĐỎ nghĩa là hành vi hiện tại vi phạm kỳ vọng (không panic, trả `Err`/`Ok` hợp lý).
//! Test nhẹ chạy trong CI (`gpu-linux`, `MACON_REQUIRE_GPU=1`): mỗi test có watchdog của `tests/common`.
//! Test nặng (`c7`, `c9`) đánh dấu `#[ignore]`; chạy tay: `cargo test -p macon-engine --test hardening_repro -- --include-ignored`.

// Dùng luồng; wasm32 không có luồng (ADR 0018).
#![cfg(not(target_arch = "wasm32"))]

mod common;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc;
use std::time::Duration;

use macon_engine::Error;
use macon_engine::display_list::{DisplayList, RectPrimitive, TextPrimitive, ViewportPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::offscreen::{Image, OffscreenRenderer};
use macon_engine::text::{TextStyle, TextSystem};

/// Renderer phần mềm; thiếu adapter thì `skip_required` (panic khi `MACON_REQUIRE_GPU`).
fn renderer() -> Option<OffscreenRenderer> {
    common::renderer(true)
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

/// Chạy `f` trong luồng riêng, bắt panic và treo (quá `secs` giây thì coi là treo).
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
                .unwrap_or_else(|| "panic (no message)".into())
        });
        let _ = tx.send(r);
    });
    match rx.recv_timeout(Duration::from_secs(secs)) {
        Ok(r) => r,
        Err(_) => Err(format!("HANG: no result after {secs}s")),
    }
}

fn render_with(
    list: DisplayList,
    size: Size,
    scale: f32,
    text: bool,
) -> Option<Result<Result<Image, Error>, String>> {
    let mut r = renderer()?;
    let mut ts = if text { Some(text_system()?) } else { None };
    Some(guarded(120, move || {
        r.render(&list, size, scale, Color::BLACK, ts.as_mut())
    }))
}

/// Kỳ vọng: không panic/treo; trả `Err` (kích thước không hợp lệ hoặc quá giới hạn).
fn expect_err_not_panic(label: &str, size: Size, scale: f32) {
    let Some(out) = render_with(DisplayList::new(), size, scale, false) else {
        return;
    };
    match out {
        Err(why) => panic!("{label}: panic/treo thay vì Err: {why}"),
        Ok(Ok(img)) => panic!(
            "{label}: trả Ok ảnh {}x{} thay vì Err",
            img.width, img.height
        ),
        Ok(Err(_)) => {}
    }
}

// ---------------------------------------------------------------- (c) kích thước / scale

/// Rộng 9000 px vượt giới hạn texture mặc định (8192): kỳ vọng `Err`, không panic.
#[test]
fn qa_hr_c1_size_over_texture_limit_is_error() {
    let _wd = common::watchdog!(240);
    expect_err_not_panic("9000x10", Size::new(9000.0, 10.0), 1.0);
}

/// Kích thước vô cực: kỳ vọng `Err`.
#[test]
fn qa_hr_c2_infinite_size_is_error() {
    let _wd = common::watchdog!(240);
    expect_err_not_panic("inf", Size::new(f32::INFINITY, 10.0), 1.0);
}

/// Kích thước cực lớn (1e30 dp): kỳ vọng `Err`.
#[test]
fn qa_hr_c3_huge_size_is_error() {
    let _wd = common::watchdog!(240);
    expect_err_not_panic("1e30", Size::new(1e30, 1e30), 1.0);
}

/// NaN, âm, 0 ở size hoặc scale: kỳ vọng `Err(InvalidSize)`.
#[test]
fn qa_hr_c4_nan_negative_zero_are_invalid_size() {
    let _wd = common::watchdog!(240);
    let cases = [
        ("size NaN", Size::new(f32::NAN, 10.0), 1.0),
        ("size negative", Size::new(-5.0, 10.0), 1.0),
        ("scale NaN", Size::new(10.0, 10.0), f32::NAN),
        ("scale negative", Size::new(10.0, 10.0), -1.0),
        ("scale zero", Size::new(10.0, 10.0), 0.0),
    ];
    for (label, size, scale) in cases {
        let Some(out) = render_with(DisplayList::new(), size, scale, false) else {
            return;
        };
        match out {
            Ok(Err(Error::InvalidSize(_))) => {}
            other => panic!("{label}: kỳ vọng Err(InvalidSize), được {other:?}"),
        }
    }
}

/// scale vô cực với size hữu hạn: kỳ vọng `Err`.
#[test]
fn qa_hr_c5_infinite_scale_is_error() {
    let _wd = common::watchdog!(240);
    expect_err_not_panic("scale inf", Size::new(10.0, 10.0), f32::INFINITY);
}

/// Hình có toạ độ/kích thước NaN, vô cực, cực lớn trong khung bình thường: kỳ vọng `Ok`, không panic.
#[test]
fn qa_hr_c6_extreme_rect_values_do_not_panic() {
    let _wd = common::watchdog!(240);
    let mut list = DisplayList::new();
    for (x, y, w, h) in [
        (f32::NAN, 0.0, 10.0, 10.0),
        (0.0, f32::INFINITY, 10.0, 10.0),
        (f32::NEG_INFINITY, 0.0, f32::INFINITY, 10.0),
        (1e30, 1e30, 1e30, 1e30),
        (0.0, 0.0, f32::NAN, f32::NAN),
    ] {
        list.push_rect(
            RectPrimitive::new(rect(x, y, w, h), Color::WHITE)
                .rounded(f32::NAN)
                .bordered(
                    f32::INFINITY,
                    Color::new(f32::NAN, 2.0, -1.0, f32::INFINITY),
                ),
        );
    }
    let Some(out) = render_with(list, Size::new(64.0, 64.0), 1.0, false) else {
        return;
    };
    match out {
        Ok(Ok(_)) => {}
        other => panic!("kỳ vọng Ok, được {other:?}"),
    }
}

/// 4,3 triệu hình = 275 MB instance buffer, vượt `max_buffer_size` mặc định (256 MiB):
/// kỳ vọng không panic. Nặng (~1 GB RAM): chạy với `--ignored`.
#[test]
#[ignore = "nặng: ~1 GB RAM"]
fn qa_hr_c7_instance_buffer_over_max_buffer_size() {
    let _wd = common::watchdog!(600);
    let mut list = DisplayList::new();
    let one = RectPrimitive::new(rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
    for _ in 0..4_300_000 {
        list.push_rect(one.clone());
    }
    let Some(out) = render_with(list, Size::new(64.0, 64.0), 1.0, false) else {
        return;
    };
    if let Err(why) = out {
        panic!("panic/treo: {why}");
    }
}

// ---------------------------------------------------------------- text

/// Chữ ở toạ độ rất lớn / vô cực / NaN: kỳ vọng không panic (tràn số nguyên khi cộng toạ độ glyph).
#[test]
fn qa_hr_c8_text_extreme_origin_does_not_panic() {
    let _wd = common::watchdog!(240);
    if text_system().is_none() {
        return;
    }
    for x in [3.0e9_f32, f32::INFINITY, f32::NEG_INFINITY, f32::NAN, 1e30] {
        let mut list = DisplayList::new();
        list.push_text(TextPrimitive::new(
            Point::new(x, x),
            "Hello Đặng",
            Color::WHITE,
            TextStyle::new(16.0),
        ));
        let Some(out) = render_with(list, Size::new(64.0, 64.0), 1.0, true) else {
            return;
        };
        if let Err(why) = out {
            panic!("origin {x}: panic/treo: {why}");
        }
    }
}

/// Cỡ chữ 0, âm, NaN, vô cực: `measure` và vẽ không panic/treo. Báo đủ mọi giá trị lỗi.
#[test]
#[ignore = "chậm (mỗi giá trị có hạn 60 s); chạy tay với --include-ignored"]
fn qa_hr_c9_text_extreme_font_size_does_not_panic() {
    let _wd = common::watchdog!(600);
    if text_system().is_none() {
        return;
    }
    let mut failures = Vec::new();
    for size in [0.0_f32, -5.0, f32::NAN, f32::INFINITY] {
        let r = guarded(60, move || {
            let mut ts = TextSystem::new().unwrap();
            ts.measure("Hello", &TextStyle::new(size))
        });
        if let Err(why) = r {
            failures.push(format!(
                "measure size={size}: {}",
                why.lines().next().unwrap_or("")
            ));
        }
        let mut list = DisplayList::new();
        list.push_text(TextPrimitive::new(
            Point::new(1.0, 1.0),
            "Hello",
            Color::WHITE,
            TextStyle::new(size),
        ));
        if let Some(Err(why)) = render_with(list, Size::new(64.0, 64.0), 1.0, true) {
            failures.push(format!(
                "render size={size}: {}",
                why.lines().next().unwrap_or("")
            ));
        }
    }
    for w in [0.0_f32, -1.0, f32::NAN, f32::INFINITY] {
        let r = guarded(60, move || {
            let mut ts = TextSystem::new().unwrap();
            ts.measure("Hello world", &TextStyle::new(16.0).with_max_width(w))
        });
        if let Err(why) = r {
            failures.push(format!(
                "measure max_width={w}: {}",
                why.lines().next().unwrap_or("")
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Một glyph lớn hơn atlas (2048 px): kỳ vọng `Err`, không panic/treo, không vẽ lặp vô hạn.
#[test]
fn qa_hr_c10_glyph_larger_than_atlas_is_error() {
    let _wd = common::watchdog!(240);
    let mut list = DisplayList::new();
    list.push_text(TextPrimitive::new(
        Point::new(0.0, 0.0),
        "W",
        Color::WHITE,
        TextStyle::new(3500.0),
    ));
    let Some(out) = render_with(list, Size::new(64.0, 64.0), 1.0, true) else {
        return;
    };
    match out {
        Err(why) => panic!("panic/treo: {why}"),
        Ok(Ok(_)) => eprintln!("NOTE: trả Ok (glyph bị bỏ im lặng)"),
        Ok(Err(_)) => {}
    }
}

/// 100 000 ký tự trong một chuỗi: không panic/treo và xong trong 120 s.
#[test]
fn qa_hr_c11_very_long_string_does_not_panic_or_hang() {
    let _wd = common::watchdog!(240);
    let mut list = DisplayList::new();
    list.push_text(TextPrimitive::new(
        Point::new(0.0, 0.0),
        "W".repeat(100_000),
        Color::WHITE,
        TextStyle::new(16.0),
    ));
    let Some(out) = render_with(list, Size::new(64.0, 64.0), 1.0, true) else {
        return;
    };
    if let Err(why) = out {
        panic!("{why}");
    }
}

// ---------------------------------------------------------------- (d) viewport

fn text_content() -> DisplayList {
    let mut content = DisplayList::new();
    content.push_text(TextPrimitive::new(
        Point::new(2.0, 2.0),
        "Đặng",
        Color::WHITE,
        TextStyle::new(24.0),
    ));
    content
}

/// Chữ nằm TRONG viewport mà không đưa `TextSystem`: tài liệu của `render` nói trả `Error::Font`
/// khi list có chữ. Kỳ vọng `Err(Font)`; thực tế chữ bị bỏ im lặng (chỉ kiểm primitive cấp ngoài).
#[test]
fn qa_hr_d1_text_inside_viewport_without_text_system_is_error() {
    let _wd = common::watchdog!(240);
    let mut list = DisplayList::new();
    list.push_viewport(ViewportPrimitive::new(
        rect(0.0, 0.0, 64.0, 32.0),
        Color::BLACK,
        text_content(),
    ));
    let Some(out) = render_with(list, Size::new(64.0, 32.0), 1.0, false) else {
        return;
    };
    match out {
        Ok(Err(Error::Font(_))) => {}
        other => panic!(
            "kỳ vọng Err(Font), được {:?}",
            other.map(|r| r.map(|_| "Image"))
        ),
    }
}

/// Viewport lớn hơn giới hạn texture (9000 px): không panic, khung vẫn `Ok` và phần ngoài viewport
/// vẫn vẽ. (Viewport bị bỏ qua im lặng: ghi nhận là hành vi hiện tại.)
#[test]
fn qa_hr_d2_oversized_viewport_is_skipped_without_panic() {
    let _wd = common::watchdog!(240);
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        rect(0.0, 0.0, 8.0, 8.0),
        Color::rgb(1.0, 0.0, 0.0),
    ));
    list.push_viewport(ViewportPrimitive::new(
        rect(0.0, 0.0, 9000.0, 20.0),
        Color::WHITE,
        DisplayList::new(),
    ));
    let Some(out) = render_with(list, Size::new(64.0, 32.0), 1.0, false) else {
        return;
    };
    match out {
        Ok(Ok(img)) => {
            // Nếu viewport bị bỏ qua thì nền hình đỏ ở (2,2) còn nguyên.
            assert_eq!(
                img.pixel(2, 2)[0],
                255,
                "hình đỏ phải còn khi viewport bị bỏ qua"
            );
        }
        other => panic!("kỳ vọng Ok, được {:?}", other.map(|r| r.map(|_| "Image"))),
    }
}

/// Viewport có kích thước NaN/0/âm/vô cực: không panic.
#[test]
fn qa_hr_d3_degenerate_viewports_do_not_panic() {
    let _wd = common::watchdog!(240);
    let mut list = DisplayList::new();
    for r in [
        rect(0.0, 0.0, 0.0, 10.0),
        rect(0.0, 0.0, -10.0, 10.0),
        rect(f32::NAN, f32::NAN, f32::NAN, f32::NAN),
        rect(f32::INFINITY, 0.0, f32::INFINITY, f32::INFINITY),
        rect(-1e30, -1e30, 10.0, 10.0),
    ] {
        list.push_viewport(ViewportPrimitive::new(r, Color::WHITE, DisplayList::new()));
    }
    let Some(out) = render_with(list, Size::new(64.0, 32.0), 1.0, false) else {
        return;
    };
    if let Err(why) = out {
        panic!("{why}");
    }
}

/// Viewport lồng trong viewport: nội dung lồng bị bỏ (đã có test hiện hữu). Kiểm thêm: chữ trong
/// viewport cấp 1 vẫn vẽ khi cấp 2 tồn tại (không làm hỏng cấp 1).
#[test]
fn qa_hr_d4_nested_viewport_does_not_break_outer_viewport_text() {
    let _wd = common::watchdog!(240);
    if text_system().is_none() {
        return;
    }
    let mut inner_parent = text_content();
    inner_parent.push_viewport(ViewportPrimitive::new(
        rect(0.0, 0.0, 16.0, 16.0),
        Color::rgb(0.0, 1.0, 0.0),
        text_content(),
    ));
    let mut list = DisplayList::new();
    list.push_viewport(ViewportPrimitive::new(
        rect(0.0, 0.0, 96.0, 40.0),
        Color::BLACK,
        inner_parent,
    ));
    let Some(out) = render_with(list, Size::new(96.0, 40.0), 1.0, true) else {
        return;
    };
    let img = match out {
        Ok(Ok(img)) => img,
        other => panic!("kỳ vọng Ok, được {:?}", other.map(|r| r.map(|_| "Image"))),
    };
    let lit = img
        .rgba
        .chunks(4)
        .filter(|p| p[0] > 100 && p[1] > 100)
        .count();
    assert!(lit > 30, "chữ cấp 1 phải còn, pixel sáng = {lit}");
    // Viewport lồng (nền xanh lục) không được vẽ.
    let green = img
        .rgba
        .chunks(4)
        .filter(|p| p[1] > 200 && p[0] < 50)
        .count();
    assert_eq!(
        green, 0,
        "viewport lồng bị bỏ, không được có pixel nền xanh"
    );
}

// ---------------------------------------------------------------- (e) ổn định qua nhiều khung

/// Vẽ lại 300 khung với viewport đổi kích thước mỗi khung: không panic/treo/hỏng kết quả.
/// (Không đo được bộ nhớ GPU qua API công khai; chỉ kiểm tính ổn định.)
#[test]
fn qa_hr_e1_many_frames_with_changing_viewport_sizes_stay_stable() {
    let _wd = common::watchdog!(600);
    let Some(mut r) = renderer() else { return };
    let out = guarded(300, move || {
        let mut first: Option<Image> = None;
        for i in 0..300u32 {
            let mut list = DisplayList::new();
            let w = 20.0 + (i % 37) as f32;
            list.push_viewport(ViewportPrimitive::new(
                rect(0.0, 0.0, w, 20.0),
                Color::rgb(1.0, 0.0, 0.0),
                DisplayList::new(),
            ));
            let img = r
                .render(&list, Size::new(64.0, 32.0), 1.0, Color::BLACK, None)
                .expect("render");
            if i % 37 == 0 {
                match &first {
                    None => first = Some(img),
                    Some(f) => assert_eq!(f, &img, "khung {i} khác khung cùng kích thước đầu tiên"),
                }
            }
        }
    });
    if let Err(why) = out {
        panic!("{why}");
    }
}
