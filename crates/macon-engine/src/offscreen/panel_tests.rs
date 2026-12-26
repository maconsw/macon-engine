//! Tấm nền ở renderer offscreen khi `with_retained_target` tắt: khung có `R` (PK-28), `R` thả theo đồng hồ của host, và lần thử
//! cấp lại sau khi thiếu chỗ theo `T_RETRY` (ADR 0015 QĐ-15).

use std::time::Duration;

use super::*;
use crate::display_list::{RectPrimitive, ViewportPrimitive};
use crate::geometry::{Point, Rect};
use crate::gpu::{panel, plain_layer};
use crate::profile::{DirectReason, RenderPath};
use crate::resource::ResourceBudget;

const AREA: Size = Size::new(64.0, 32.0);
const SCENE: u64 = 64 * 32 * 4;
const VIEW: u64 = 32 * 16 * 4;

fn renderer() -> Option<OffscreenRenderer> {
    match OffscreenRenderer::new(OffscreenConfig::new().with_prefer_software(true)) {
        Ok(renderer) => Some(renderer),
        Err(e @ Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
            eprintln!("SKIPPED: {e}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

/// Nền xám, một viewport 32×16, một tấm (hay lớp thường) đè lên.
fn scene(has_panel: bool) -> DisplayList {
    let mut list = DisplayList::new();
    let gray = Color::rgb(0.5, 0.5, 0.5);
    list.push_rect(RectPrimitive::new(rect(0.0, 0.0, 64.0, 32.0), gray));
    let mut inner = DisplayList::new();
    inner.push_rect(RectPrimitive::new(rect(2.0, 2.0, 9.0, 9.0), Color::WHITE));
    let at = rect(0.0, 0.0, 32.0, 16.0);
    list.push_viewport(ViewportPrimitive::new(at, Color::BLACK, inner));
    let at = rect(20.0, 8.0, 30.0, 20.0);
    list.push_layer(if has_panel {
        panel(at, 1.0)
    } else {
        plain_layer(at, 1.0)
    });
    list
}

/// Bộ vẽ với đồng hồ giả.
struct Rig {
    r: OffscreenRenderer,
    start: Instant,
    attempt: u64,
}

impl Rig {
    fn new() -> Option<Self> {
        Some(Self {
            r: renderer()?,
            start: Instant::now(),
            attempt: 0,
        })
    }

    /// Khung ở giây `at`.
    fn frame(&mut self, at: f32, has_panel: bool) -> (Image, FrameWork) {
        self.attempt += 1;
        let now = self.start + Duration::from_secs_f32(at);
        let (image, work) = self.r.render_attempt(
            self.attempt,
            ProfileLevel::Counters,
            &scene(has_panel),
            AREA,
            1.0,
            Color::BLACK,
            None,
            &|| now,
        );
        (image.expect("khung"), work)
    }

    fn scene_bytes(&self) -> u64 {
        self.r.gpu.retained.bytes()
    }

    fn created(&self) -> u64 {
        self.r.gpu.retained.counters().created
    }
}

#[test]
fn an_offscreen_panel_has_a_scene_until_a_second_after_it() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let (want, work) = rig.frame(0.0, false);
    assert_eq!(work.direct_reason, Some(DirectReason::Disabled));
    assert_eq!(rig.scene_bytes(), 0);
    let (got, work) = rig.frame(0.1, true);
    assert_eq!(work.render_path, Some(RenderPath::RetainedFull));
    assert_eq!(got.rgba, want.rgba);
    assert_eq!(rig.scene_bytes(), SCENE);
    // Khung không tấm vẽ thẳng, không dời hạn.
    for (at, held) in [(0.2, SCENE), (1.05, SCENE), (1.15, 0)] {
        let (got, work) = rig.frame(at, false);
        assert_eq!(work.render_path, Some(RenderPath::Direct), "{at}");
        assert_eq!(got.rgba, want.rgba, "{at}");
        assert_eq!(rig.scene_bytes(), held, "{at}");
    }
    assert_eq!(rig.r.gpu.retained.ledger_held(), None);
}

/// Thiếu chỗ vì `R`: khung vẽ không có nó, rồi chỉ thử lại sau 0,5 s, 1 s, 2 s, hoặc ngay khi ngân sách đổi. Mỗi lần thử thất
/// bại không làm mất hình.
#[test]
fn a_scene_that_did_not_fit_waits_before_it_is_tried_again() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let (want, _) = rig.frame(0.0, false);
    let want = want.rgba;
    // Trần đủ cho `R` hoặc cho viewport, không đủ cho cả hai. `held` có viewport rảnh của khung trước.
    let held = rig.r.resource_stats().gpu_bytes_held;
    // Ảnh đích và buffer đọc về.
    let output = 2 * SCENE;
    let set = |rig: &mut Rig, bytes| {
        rig.r.gpu.acct.budget = ResourceBudget::new(bytes, 1 << 30);
    };
    set(&mut rig, held + output + SCENE - VIEW / 2);
    // (giây, số lần đã cấp `R` sau khung).
    for (at, created) in [
        (1.0, 1),
        (1.1, 1),
        (1.49, 1),
        (1.5, 2),
        (2.49, 2),
        (2.5, 3),
        (4.4, 3),
        (4.5, 4),
    ] {
        let (got, work) = rig.frame(at, true);
        assert_eq!(rig.created(), created, "{at}");
        assert_eq!(work.direct_reason, Some(DirectReason::NoBudget), "{at}");
        assert!(got.rgba == want, "{at}");
        assert_eq!(rig.scene_bytes(), 0, "{at}");
    }
    set(&mut rig, held + output + 4 * SCENE);
    let (got, work) = rig.frame(4.6, true);
    assert_eq!(work.render_path, Some(RenderPath::RetainedFull));
    assert!(got.rgba == want);
    assert_eq!((rig.created(), rig.scene_bytes()), (5, SCENE));
}
