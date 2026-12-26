//! Tấm nền ở renderer offscreen khi `with_retained_target` tắt: khung có `R` (PK-28), `R` thả theo đồng hồ của host, và lần thử
//! cấp lại sau khi thiếu chỗ theo `T_RETRY` (ADR 0015 QĐ-15).

use std::time::Duration;

use super::*;
use crate::display_list::{RectPrimitive, TextPrimitive, ViewportPrimitive};
use crate::geometry::{Point, Rect};
use crate::gpu::damage_tests::FONT;
use crate::gpu::{panel, plain_layer};
use crate::graphics::scene3d::tests::cube;
use crate::offscreen::scene3d_tests::{scene3d, small_scene};
use crate::profile::{DirectReason, RenderPath};
use crate::resource::ResourceBudget;
use crate::text::TextStyle;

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
        self.show(at, &scene(has_panel), None)
    }

    /// Khung của `list` ở giây `at`.
    fn show(
        &mut self,
        at: f32,
        list: &DisplayList,
        text: Option<&mut TextSystem>,
    ) -> (Image, FrameWork) {
        self.attempt += 1;
        let now = self.start + Duration::from_secs_f32(at);
        let (image, work) = self.r.render_attempt(
            self.attempt,
            ProfileLevel::Counters,
            list,
            AREA,
            1.0,
            Color::BLACK,
            text,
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

/// Ô 3D chỉ vừa khi không có `R`: khung vẽ lại không có `R` và ô còn đó, như viewport.
#[test]
fn a_3d_cell_that_does_not_fit_beside_the_scene_is_still_drawn() {
    let _watchdog = crate::gpu::test_watchdog();
    let cell = rect(0.0, 0.0, 32.0, 24.0);
    // Ô ở 1 mẫu: ảnh, depth, một vật và một instance ghép.
    let one = 8 * 32 * 24 + 144 + 64;
    let mut images = Vec::new();
    for has_panel in [false, true] {
        let Some(mut rig) = Rig::new() else {
            return;
        };
        let mesh = rig.r.create_mesh(&cube(1.0)).expect("mesh");
        let list = |has_cell| {
            let mut list = DisplayList::new();
            if has_cell {
                list.push(scene3d(small_scene(mesh, cell, 0.3)));
            }
            let at = rect(36.0, 8.0, 20.0, 16.0);
            list.push_layer(if has_panel {
                panel(at, 1.0)
            } else {
                plain_layer(at, 1.0)
            });
            list
        };
        let mut plain = DisplayList::new();
        plain.push_rect(RectPrimitive::new(cell, Color::WHITE));
        rig.show(0.0, &plain, None);
        let held = rig.r.resource_stats().gpu_bytes_held;
        // Trần đủ cho ô hoặc cho `R`, không đủ cho cả hai.
        let room = held + 2 * SCENE + one + SCENE / 2;
        rig.r.gpu.acct.budget = ResourceBudget::new(room, 1 << 30);
        // Khung sau trong hạn chờ: không cấp lại `R`, ô vẫn còn.
        for at in [1.0, 1.1] {
            let (got, _) = rig.show(at, &list(true), None);
            let skipped = rig.r.resource_stats().diagnostics.scenes_skipped;
            assert_eq!(skipped, 0, "tấm {has_panel}, {at}");
            assert_eq!(rig.scene_bytes(), 0, "tấm {has_panel}, {at}");
            assert_eq!(rig.created(), u64::from(has_panel), "{at}");
            images.push(got.rgba);
        }
        let (empty, _) = rig.show(1.2, &list(false), None);
        assert!(images[0] != empty.rgba, "ô phải thấy được");
    }
    assert!(images.iter().all(|image| *image == images[0]));
}

/// Atlas glyph đầy ở khung không có tấm không tiêu lượt dựng lại của khung có tấm sau đó.
#[test]
fn a_full_atlas_without_a_panel_leaves_the_rebuild_to_the_next_panel() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let (want, first) = rig.frame(0.0, false);
    let mut system = TextSystem::with_font_data(FONT.to_vec()).expect("font");
    let mut text = scene(false);
    let style = TextStyle::new(14.0);
    text.push_text(TextPrimitive::new(
        Point::new(4.0, 14.0),
        "Đ",
        Color::WHITE,
        style,
    ));
    rig.r.gpu.fill_glyph_atlas();
    let (_, work) = rig.show(0.1, &text, Some(&mut system));
    assert_eq!(
        work.passes,
        2 * first.passes,
        "lần thử phải vẽ lại vì atlas đầy"
    );
    let held = rig.r.resource_stats().gpu_bytes_held;
    let room = held + 3 * SCENE - VIEW / 2;
    rig.r.gpu.acct.budget = ResourceBudget::new(room, 1 << 30);
    let (got, _) = rig.frame(1.0, true);
    assert_eq!(rig.created(), 1);
    assert!(got.rgba == want.rgba);
    assert_eq!(rig.scene_bytes(), 0);
}
