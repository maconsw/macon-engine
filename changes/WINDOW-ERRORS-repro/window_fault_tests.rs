//! Tái hiện W-2, W-3, W-4 (changes/WINDOW-ERRORS.md) trên cây có #211: cần `gpu::frame_fault`. KHÔNG phải mã sản phẩm
//! (xem `window_lost_tests.rs`). Mỗi test đòi hành vi ĐÚNG, nên ĐỎ tới khi lỗ hổng được sửa.

use super::frame_fault::{FrameFault, Stage, arm, disarm, take_out_of_memory};
use super::unpremultiply::read_rgba;
use super::window_lost_tests::{Window, first_line};
use crate::display_list::{DisplayList, RectPrimitive, TextPrimitive, ViewportPrimitive};
use crate::geometry::{Color, Point, Rect, Size};
use crate::profile::ProfileLevel;
use crate::runtime::frame::FrameOutcome;
use crate::text::{TextStyle, TextSystem};

const EMOJI: &[u8] = include_bytes!("../../tests/fonts/MaconTestEmoji.ttf");
const FONT: &[u8] = include_bytes!("../../tests/fonts/BeVietnamPro-Regular.ttf");
/// Số khung vẽ lại sau khung lỗi: quá `MAX_FRAME_RETRIES`.
const AFTER: usize = 6;

fn viewport_scene() -> DisplayList {
    let mut content = DisplayList::new();
    content.push_rect(RectPrimitive::new(
        Rect::new(Point::new(2.0, 2.0), Size::new(6.0, 6.0)),
        Color::rgb(1.0, 0.0, 0.0),
    ));
    let mut list = DisplayList::new();
    list.push_viewport(ViewportPrimitive::new(
        Rect::new(Point::new(5.0, 5.0), Size::new(40.0, 30.0)),
        Color::rgb(0.0, 0.0, 1.0),
        content,
    ));
    list
}

fn text_scene(text: &str) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_text(TextPrimitive::new(
        Point::new(4.0, 4.0),
        text,
        Color::WHITE,
        TextStyle::new(24.0),
    ));
    list
}

/// Vẽ một khung với lỗi `fault` ở `stage`, rồi `AFTER` khung không tiêm gì. Trả kết quả từng khung và ảnh khung cuối.
fn run(
    list: &DisplayList,
    text: &mut TextSystem,
    level: ProfileLevel,
    injected: Option<(Stage, FrameFault)>,
) -> Option<(Vec<FrameOutcome>, Vec<u8>)> {
    let mut w = Window::new()?;
    if let Some((stage, fault)) = injected {
        arm(stage, fault, w.gpu.textures.health());
    }
    let (first, _) = w.frame(list, text, level, || take_out_of_memory().is_some());
    assert!(!disarm(), "khung không tới điểm tiêm {injected:?}");
    let mut outcomes = vec![first];
    let mut last = None;
    for _ in 0..AFTER {
        let (outcome, target) = w.frame(list, text, level, || false);
        outcomes.push(outcome);
        last = Some(target);
    }
    for (i, outcome) in outcomes.iter().enumerate() {
        println!("  khung {i}: {}", first_line(&format!("{outcome:?}")));
    }
    let image = read_rgba(&w.device, &w.queue, &last.expect("có khung"));
    Some((outcomes, image))
}

/// Sau khung lỗi, mọi khung phải xong và ảnh cuối giống bộ vẽ chưa gặp lỗi.
fn recovers(
    what: &str,
    list: &DisplayList,
    text: &mut TextSystem,
    level: ProfileLevel,
    stage: Stage,
) {
    let _gpu = crate::gpu::test_gpu();
    let Some((clean, want)) = run(list, text, level, None) else {
        return;
    };
    let ok = FrameOutcome::Success { presented: true };
    assert!(clean.iter().all(|o| *o == ok), "đối chứng: {clean:?}");
    assert!(
        want.as_chunks::<4>().0.iter().any(|p| *p != [0, 0, 0, 255]),
        "đối chứng không vẽ gì"
    );
    println!("tiêm {stage:?}:");
    let (outcomes, got) =
        run(list, text, level, Some((stage, FrameFault::Validation))).expect("có adapter");
    assert!(
        matches!(outcomes[0], FrameOutcome::GpuError(_)),
        "khung lỗi phải được báo"
    );
    let bad = outcomes[1..].iter().filter(|o| **o != ok).count();
    assert_eq!(bad, 0, "{what}: {bad}/{AFTER} khung SAU khung lỗi vẫn lỗi");
    assert!(got == want, "{what}: khung sau báo Success nhưng ảnh sai");
}

#[test]
fn a_broken_viewport_target_does_not_poison_later_frames() {
    let mut text = TextSystem::deterministic();
    let list = viewport_scene();
    recovers(
        "W-2 viewport",
        &list,
        &mut text,
        ProfileLevel::Counters,
        Stage::Viewport,
    );
}

#[test]
fn a_broken_color_atlas_does_not_poison_later_frames() {
    let mut text = TextSystem::with_font_data(EMOJI.to_vec()).expect("chữ");
    let list = text_scene("😀");
    recovers(
        "W-2 atlas màu",
        &list,
        &mut text,
        ProfileLevel::Counters,
        Stage::ColorAtlas,
    );
}

/// Glyph nạp trong khung bị từ chối ở submit.
#[test]
fn glyphs_uploaded_in_a_rejected_frame_are_drawn_later() {
    let mut text = TextSystem::with_font_data(FONT.to_vec()).expect("chữ");
    let list = text_scene("Ag");
    recovers(
        "W-2 glyph",
        &list,
        &mut text,
        ProfileLevel::Counters,
        Stage::Submit,
    );
}

#[test]
fn a_broken_frame_timer_does_not_poison_later_frames() {
    let has = {
        let _gpu = crate::gpu::test_gpu();
        let Some(w) = Window::new() else { return };
        w.device
            .features()
            .contains(wgpu::Features::TIMESTAMP_QUERY)
    };
    if !has {
        println!("SKIPPED-CAPABILITY: không có TIMESTAMP_QUERY");
        return;
    }
    let mut text = TextSystem::deterministic();
    let list = viewport_scene();
    recovers(
        "W-3 timer",
        &list,
        &mut text,
        ProfileLevel::GpuTimings,
        Stage::FrameTimer,
    );
}

/// W-4: hết bộ nhớ khi tạo texture kéo theo lỗi validation ở submit; hợp đồng (`FrameOutcome`, SDK) hứa
/// `ResourceExhausted`.
#[test]
fn out_of_memory_is_reported_as_resource_exhausted() {
    let _gpu = crate::gpu::test_gpu();
    let mut text = TextSystem::deterministic();
    let Some(mut w) = Window::new() else { return };
    let list = viewport_scene();
    let level = ProfileLevel::Counters;
    let (clean, _) = w.frame(&list, &mut text, level, || false);
    assert_eq!(
        clean,
        FrameOutcome::Success { presented: true },
        "đối chứng"
    );
    // Bộ vẽ mới để khung tiêm lỗi phải cấp texture viewport. Chỉ dựng khung cần kiểm: không khung sau, không đọc ảnh.
    let mut w = Window::new().expect("có adapter");
    arm(
        Stage::Viewport,
        FrameFault::OutOfMemory,
        w.gpu.textures.health(),
    );
    let (outcome, _) = w.frame(&list, &mut text, level, || take_out_of_memory().is_some());
    assert!(!disarm(), "khung không tới điểm tiêm");
    println!("  khung OOM: {}", first_line(&format!("{outcome:?}")));
    assert_eq!(outcome, FrameOutcome::ResourceExhausted, "W-4");
}
