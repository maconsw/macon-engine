//! Cấu hình công khai `Msaa` ở offscreen và headless (WP-MSAA b6, `changes/WP-MSAA.md` 3.1, 3.2, 3.5), chỉ qua API công
//! khai: số mẫu đã cấu hình tới được bộ vẽ, và khung phải hạ xuống 1 mẫu được đếm ở `Diagnostics::effects_degraded` (cộng
//! dồn, ở mọi mức đo) và `FrameStats::effects_degraded` (của lần thử, từ mức `ProfileLevel::Counters` trở lên).

use std::sync::{Arc, Mutex};

use super::common;
use macon_engine::display_list::{DisplayList, RectPrimitive, ViewportPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::graphics::msaa::Msaa;
use macon_engine::headless::{HeadlessConfig, TimeMode, run};
use macon_engine::offscreen::{Image, OffscreenConfig, OffscreenRenderer};
use macon_engine::platform::{App, Context, PlatformEvent};
use macon_engine::profile::{FrameStats, ProfileLevel};
use macon_engine::{Error, ResourceBudget};

/// Cỡ đích (dp = pixel ở scale 1) và cỡ viewport trong cảnh.
const TARGET: (u32, u32) = (160, 96);
const VIEWPORT: (u32, u32) = (48, 40);
const BACKGROUND: Color = Color::rgb(0.12, 0.14, 0.18);

fn size((w, h): (u32, u32)) -> Size {
    Size::new(w as f32, h as f32)
}

/// Một hình bo góc ở lớp chính và một viewport chứa một hình bo góc: hai pass vẽ, hai cỡ.
fn scene() -> DisplayList {
    let rounded = |x: f32, color| {
        RectPrimitive::new(Rect::new(Point::new(x, 3.0), Size::new(25.0, 21.0)), color).rounded(6.5)
    };
    let mut content = DisplayList::new();
    content.push_rect(rounded(5.0, Color::rgb(1.0, 0.2, 0.0)));
    let mut list = DisplayList::new();
    list.push_rect(rounded(4.0, Color::rgb(0.2, 0.9, 0.4)));
    list.push_viewport(ViewportPrimitive::new(
        Rect::new(Point::new(80.0, 30.0), size(VIEWPORT)),
        Color::rgb(0.0, 0.1, 0.9),
        content,
    ));
    list
}

/// Bộ vẽ phần mềm với `msaa` ở mức đo `level`, hoặc `None` (đã in `SKIPPED`).
fn renderer(msaa: Msaa, level: ProfileLevel) -> Option<OffscreenRenderer> {
    common::renderer_with(
        OffscreenConfig::new()
            .with_prefer_software(true)
            .with_profile_level(level)
            .with_msaa(msaa),
    )
}

fn draw(r: &mut OffscreenRenderer) -> (Image, FrameStats) {
    let image = r.render(&scene(), size(TARGET), 1.0, BACKGROUND, None);
    assert!(image.is_ok(), "khung phải vẽ được: {:?}", image.err());
    (image.expect("đã khẳng định ở trên"), r.last_frame_stats())
}

/// Số mẫu đã cấu hình tới được bộ vẽ: `X4` tạo thêm đúng hai attachment (cỡ viewport và cỡ đích, 16 byte mỗi pixel), tính
/// vào `gpu_bytes_held`; `Off` không tạo gì thêm. Ảnh hai bên lệch tối đa 1 mã mỗi kênh (nền đục).
#[test]
fn x4_allocates_one_attachment_per_pass_size_and_off_allocates_none() {
    let _watchdog = common::watchdog!();
    let (Some(mut off), Some(mut x4)) = (
        renderer(Msaa::Off, ProfileLevel::Counters),
        renderer(Msaa::X4, ProfileLevel::Counters),
    ) else {
        return;
    };
    let ((off_image, off_stats), (x4_image, x4_stats)) = (draw(&mut off), draw(&mut x4));
    assert_eq!(off_stats.targets_created, 1, "Off: chỉ texture viewport");
    assert_eq!(x4_stats.targets_created, 3, "X4: thêm hai attachment");
    let attachment = |(w, h): (u32, u32)| u64::from(w) * u64::from(h) * 16;
    assert_eq!(
        x4.resource_stats().gpu_bytes_held - off.resource_stats().gpu_bytes_held,
        attachment(TARGET) + attachment(VIEWPORT)
    );
    assert_eq!(x4_stats.passes, off_stats.passes, "MSAA không thêm pass");
    assert_eq!(x4_stats.effects_degraded, 0);
    let diff = off_image.max_channel_diff(&x4_image);
    assert!(diff.is_some_and(|d| d <= 1), "lệch {diff:?}");
}

/// Trần vừa đúng cho khung `X4` có viewport (đo từ một bộ vẽ không bị chặn: phần đang giữ + đích + buffer đọc về +
/// instance): không hạ. Thiếu MỘT byte: mỗi khung vẽ 1 mẫu, `FrameStats` = 1 và `Diagnostics` cộng dồn, ảnh giống `Off`
/// từng byte, không có gì bị bỏ. `Off` với cùng trần: 0.
#[test]
fn effects_degraded_is_public_and_counts_each_frame_once() {
    let _watchdog = common::watchdog!();
    let counters = ProfileLevel::Counters;
    let (Some(mut off), Some(mut roomy)) =
        (renderer(Msaa::Off, counters), renderer(Msaa::X4, counters))
    else {
        return;
    };
    let (reference, _) = draw(&mut off);
    let (_, roomy_stats) = draw(&mut roomy);
    let (w, h) = (u64::from(TARGET.0), u64::from(TARGET.1));
    // Đích và buffer đọc về; mỗi hàng của buffer đệm tới bội của 256 byte.
    let target = w * h * 4 + (w * 4).next_multiple_of(256) * h;
    let exact = roomy.resource_stats().gpu_bytes_held + target + roomy_stats.instance_bytes;
    for (msaa, short, per_frame) in [(Msaa::X4, 0, 0), (Msaa::X4, 1, 1), (Msaa::Off, 1, 0)] {
        let what = format!("{msaa:?} thiếu {short} byte");
        let Some(mut r) = renderer(msaa, counters) else {
            return;
        };
        r.set_budget(ResourceBudget::new(exact - short, u64::MAX));
        for frame in 1..=3 {
            let (image, stats) = draw(&mut r);
            let diagnostics = r.resource_stats().diagnostics;
            assert_eq!(stats.effects_degraded, per_frame, "{what}, khung {frame}");
            assert_eq!(
                diagnostics.effects_degraded,
                per_frame * frame,
                "{what}, khung {frame}: cộng dồn"
            );
            assert_eq!(diagnostics.over_budget, 0, "{what}: không bỏ gì");
            assert_eq!(diagnostics.effects_skipped, 0, "{what}");
            if msaa == Msaa::Off || short == 1 {
                assert_eq!(image, reference, "{what}: giống Off từng byte");
            }
        }
    }
}

/// `Diagnostics` đếm ở mọi mức đo; `FrameStats` ở mức `Off` là 0 ("không đo"), như các bộ đếm khác.
#[test]
fn diagnostics_count_a_degraded_frame_at_profile_level_off() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer(Msaa::X4, ProfileLevel::Off) else {
        return;
    };
    // Vừa cho khung 1 mẫu, quá nhỏ cho attachment cỡ đích (245 760 byte).
    let held = r.resource_stats().gpu_bytes_held;
    r.set_budget(ResourceBudget::new(held + 200_000, u64::MAX));
    let (_, stats) = draw(&mut r);
    assert_eq!(stats.effects_degraded, 0, "mức Off không đo");
    assert_eq!(r.resource_stats().diagnostics.effects_degraded, 1);
}

/// App headless vẽ `scene()` một khung rồi đọc `FrameStats` của khung đó ở sự kiện sau.
struct OneFrame {
    stats: Arc<Mutex<Option<FrameStats>>>,
}

impl App for OneFrame {
    fn event(&mut self, event: PlatformEvent, cx: &mut Context) {
        match event {
            PlatformEvent::Resized { .. } => cx.request_redraw(),
            PlatformEvent::RedrawRequested if cx.frame_stats().frame_attempt_id == 0 => {
                cx.draw(scene());
                cx.request_redraw();
            }
            PlatformEvent::RedrawRequested => {
                *self.stats.lock().expect("khoá") = Some(cx.frame_stats());
                cx.exit();
            }
            _ => {}
        }
    }
}

/// `HeadlessConfig::msaa` tới được bộ vẽ của runner: khung đầu ở `X4` tạo thêm hai attachment.
#[test]
fn headless_draws_with_the_configured_msaa() {
    let _watchdog = common::watchdog!();
    for (msaa, targets) in [(Msaa::Off, 1), (Msaa::X4, 3)] {
        let stats = Arc::new(Mutex::new(None));
        let config = HeadlessConfig::new(size(TARGET))
            .with_time(TimeMode::Virtual)
            .with_prefer_software(true)
            .with_max_events(100)
            .with_msaa(msaa);
        let app = OneFrame {
            stats: Arc::clone(&stats),
        };
        match run(config, app, |_| {}) {
            Ok(()) => {}
            Err(Error::NoAdapter(reason)) => {
                common::skip_required(&format!("no GPU adapter ({reason})"));
                return;
            }
            Err(other) => panic!("{other}"),
        }
        let stats = stats.lock().expect("khoá").expect("app đã đọc số đo");
        assert_eq!(stats.targets_created, targets, "{msaa:?}");
        assert_eq!(stats.effects_degraded, 0, "{msaa:?}");
    }
}
