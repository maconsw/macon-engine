//! `R` của cửa sổ khi có tấm nền mà cờ damage rendering TẮT (WP-BACKDROP 3.9; ADR 0015 QĐ-4 bước 3): cấp trước khi dựng khung,
//! giữ suốt khung, thả sau tấm cuối. Bộ vẽ so sánh vẽ cùng lớp nhưng không có bộ lọc nền, nên không bao giờ có `R`.

use std::time::Duration;

use super::*;
use crate::display_list::layer::LayerPrimitive;
use crate::gpu::retained::policy::T_SCENE;
use crate::gpu::scene_reads::tests::{panel, plain_layer};

const AT: (f32, f32) = (24.0, 16.0);

/// Một dấu ở `x`, rồi một tấm (`true`) hay lớp thường cùng chỗ.
fn panel_list(x: f32, has_panel: bool) -> DisplayList {
    let mut list = mark(x);
    let at = rect(8.0, 10.0, AT.0, AT.1);
    list.push_layer(if has_panel {
        panel(at, 1.0)
    } else {
        plain_layer(at, 1.0)
    });
    list
}

/// [`panel_list`] thêm một viewport 32 × 16.
fn with_view(has_panel: bool) -> DisplayList {
    let mut list = panel_list(40.0, has_panel);
    let mut inner = DisplayList::new();
    inner.push_rect(RectPrimitive::new(rect(2.0, 2.0, 9.0, 9.0), Color::WHITE));
    let at = rect(28.0, 28.0, 32.0, 16.0);
    list.push_viewport(ViewportPrimitive::new(at, Color::BLACK, inner));
    list
}

fn off(gpu: &(wgpu::Device, wgpu::Queue), kind: Kind) -> Side {
    Side::new(gpu, false, kind, FORMATS[0])
}

fn limit(side: &mut Side, bytes: u64) {
    side.gpu.acct.budget = ResourceBudget::new(bytes, 1 << 30);
}

fn scene_bytes(side: &Side) -> u64 {
    side.gpu.targets.scene_bytes()
}

/// Khung không lỗi, không mất hình; trả ảnh.
fn clean(shown: &Shown, what: &str) -> Vec<u8> {
    assert_eq!(shown.error, None, "{what}");
    assert!(!shown.refused && !shown.over, "{what}");
    assert_eq!(shown.dropped, 0, "{what}: mất hình");
    shown.image.clone().expect("ảnh")
}

/// PK-14, PK-13: cờ tắt mà có tấm thì khung nào cũng đi F với `R` cùng cỡ khung, lên bề mặt bằng blit (bề mặt không được xin
/// `COPY_DST`), và chuỗi khung đổi liên tục không đẩy nó sang D.
#[test]
fn a_panel_gives_the_window_a_scene_without_the_flag() {
    let _gpu = test_gpu();
    let Some(gpu) = software_device() else {
        return;
    };
    for kind in KINDS {
        let [mut side, mut plain] = [off(&gpu, kind), off(&gpu, kind)];
        for i in 0..7 {
            let what = format!("{kind:?} khung {i}");
            let x = 30.0 + i as f32;
            let got = side.frame(Turn::Draw, shot(&panel_list(x, true)), None);
            let want = plain.frame(Turn::Draw, shot(&panel_list(x, false)), None);
            assert!(clean(&got, &what) == clean(&want, &what), "{what}: ảnh");
            assert_eq!(got.work.render_path, Some(RetainedFull), "{what}");
            assert_eq!(got.work.scene_target, SceneState::Valid, "{what}");
            assert_eq!(scene_bytes(&side), side.bytes((64, 48)), "{what}");
            assert_eq!(want.work.direct_reason, Some(DirectReason::Disabled));
        }
        assert_eq!(side.gpu.scene_output.outputs, (0, 7), "{kind:?}: blit");
        assert_eq!(side.gpu.retained.counters().created, 1, "{kind:?}");
        assert_eq!(scene_bytes(&plain), 0);
    }
}

/// BB-8: khung lỗi thì nội dung `R` không được tin; khung kế vẽ lại đủ. BB-1: `R` cấp trong khung lỗi bị thả.
#[test]
fn a_failed_panel_frame_is_not_reused() {
    let _gpu = test_gpu();
    let Some(gpu) = software_device() else {
        return;
    };
    for kind in KINDS {
        let [mut side, mut plain] = [off(&gpu, kind), off(&gpu, kind)];
        side.frame(Turn::Draw, shot(&panel_list(40.0, true)), None);
        let failed = side.frame(Turn::Fails, shot(&panel_list(50.0, true)), None);
        assert!(failed.error.is_some());
        assert_eq!(failed.work.scene_target, SceneState::Stale, "{kind:?}");
        let got = side.frame(Turn::Draw, shot(&panel_list(50.0, true)), None);
        let want = plain.frame(Turn::Draw, shot(&panel_list(50.0, false)), None);
        assert_eq!(got.work.render_path, Some(RetainedFull));
        assert_eq!(got.work.scene_target, SceneState::Valid);
        assert!(
            clean(&got, "sau lỗi") == clean(&want, "sau lỗi"),
            "{kind:?}"
        );

        let mut fresh = off(&gpu, kind);
        let failed = fresh.frame(Turn::Fails, shot(&panel_list(50.0, true)), None);
        assert!(failed.error.is_some());
        assert_eq!(scene_bytes(&fresh), 0, "{kind:?}: `R` cấp trong khung lỗi");
    }
}

/// Q-K13: khung đổi cỡ có tấm cấp `R` ở cỡ mới ngay, không vẽ thẳng một khung.
#[test]
fn a_resized_panel_frame_has_a_scene_of_the_new_size() {
    let _gpu = test_gpu();
    let Some(gpu) = software_device() else {
        return;
    };
    for kind in KINDS {
        for enabled in [false, true] {
            let mut side = Side::new(&gpu, enabled, kind, FORMATS[0]);
            let list = panel_list(40.0, true);
            side.frame(Turn::Draw, shot(&list), None);
            let wide = Shot {
                size: (80, 60),
                ..shot(&list)
            };
            let got = side.frame(Turn::Draw, wide, None);
            clean(&got, "đổi cỡ");
            assert_eq!(got.work.render_path, Some(RetainedFull), "{kind:?}");
            assert_eq!(scene_bytes(&side), side.bytes(wide.size), "{kind:?}");
        }
    }
}

/// Không đủ chỗ cho `R`: khung vẫn được vẽ, đi D, không mất hình và không vượt trần.
#[test]
fn a_panel_without_room_for_the_scene_draws_directly() {
    let _gpu = test_gpu();
    let Some(gpu) = software_device() else {
        return;
    };
    for kind in KINDS {
        let mut side = off(&gpu, kind);
        let want = side.frame(Turn::Draw, shot(&panel_list(40.0, false)), None);
        let room = side.gpu.gpu_bytes_held() + side.bytes((64, 48)) / 2;
        limit(&mut side, room);
        let got = side.frame(Turn::Draw, shot(&panel_list(40.0, true)), None);
        assert!(clean(&got, "D") == clean(&want, "D"), "{kind:?}");
        assert_eq!(got.work.render_path, Some(Direct), "{kind:?}");
        assert_eq!(got.work.direct_reason, Some(DirectReason::NoBudget));
        assert_eq!(scene_bytes(&side), 0, "{kind:?}");
    }
}

/// PK-29: phép nhận chỗ giữa khung không thả `R` dưới chân tấm. Viewport chỉ vừa khi không có `R`: cả khung được dựng lại một
/// lần không có `R`, và không hình nào mất.
#[test]
fn a_short_viewport_rebuilds_the_frame_without_the_scene() {
    let _gpu = test_gpu();
    let Some(gpu) = software_device() else {
        return;
    };
    for kind in KINDS {
        let mut side = off(&gpu, kind);
        let want = side.frame(Turn::Draw, shot(&with_view(false)), None);
        let want = clean(&want, "thẳng");
        let scene = side.bytes((64, 48));
        let view = side.bytes((32, 16));
        let held = side.gpu.gpu_bytes_held();

        // Đối chứng: đủ chỗ cho cả hai.
        limit(&mut side, held + scene + view);
        let both = side.frame(Turn::Draw, shot(&with_view(true)), None);
        assert_eq!(both.work.render_path, Some(RetainedFull), "{kind:?}");
        assert!(clean(&both, "đủ chỗ") == want, "{kind:?}");
        side.gpu.maintain_idle(Instant::now() + 2 * T_SCENE);
        assert_eq!(scene_bytes(&side), 0);

        let created = side.gpu.retained.counters().created;
        limit(&mut side, held + scene - view / 2);
        let short = side.frame(Turn::Draw, shot(&with_view(true)), None);
        let image = clean(&short, "thiếu chỗ");
        assert_eq!(short.work.render_path, Some(Direct), "{kind:?}");
        assert_eq!(short.work.direct_reason, Some(DirectReason::NoBudget));
        assert!(image == want, "{kind:?}: dựng lại");
        assert_eq!(scene_bytes(&side), 0, "{kind:?}");
        assert_eq!(side.gpu.retained.counters().created, created + 1);
        assert_eq!(short.work.submits, 1, "{kind:?}: lần dựng đầu bị bỏ");
    }
}

/// Khung phải bỏ `R` thì chờ trước khi thử lại, nhưng ngân sách đổi thì khung NGAY SAU đó được thử, dù cờ tắt và `R` đang Vắng.
#[test]
fn a_changed_budget_tries_the_scene_again_in_the_next_frame() {
    let _gpu = test_gpu();
    let Some(gpu) = software_device() else {
        return;
    };
    for kind in KINDS {
        let mut side = off(&gpu, kind);
        let want = side.frame(Turn::Draw, shot(&with_view(false)), None);
        let want = clean(&want, "thẳng");
        let scene = side.bytes((64, 48));
        let view = side.bytes((32, 16));
        let held = side.gpu.gpu_bytes_held();

        limit(&mut side, held + scene - view / 2);
        let short = side.frame(Turn::Draw, shot(&with_view(true)), None);
        clean(&short, "thiếu chỗ");
        assert_eq!(short.work.direct_reason, Some(DirectReason::NoBudget));
        assert_eq!(scene_bytes(&side), 0, "{kind:?}: đã bỏ `R`");

        limit(&mut side, held + scene + view);
        let got = side.frame(Turn::Draw, shot(&with_view(true)), None);
        assert!(clean(&got, "đủ chỗ") == want, "{kind:?}");
        assert_eq!(got.work.render_path, Some(RetainedFull), "{kind:?}");
        assert_eq!(scene_bytes(&side), scene, "{kind:?}");
    }
}

/// PK-29: attachment nhiều mẫu chỉ vừa khi thả `R` thì khung có tấm về 1 mẫu, và `R` ở lại.
#[test]
fn multisampling_does_not_take_the_scene_of_a_panel() {
    let _gpu = test_gpu();
    let Some(gpu) = software_device() else {
        return;
    };
    let mut side = off(&gpu, Kind::Copy);
    side.frame(Turn::Draw, shot(&panel_list(40.0, false)), None);
    let scene = side.bytes((64, 48));
    let room = side.gpu.gpu_bytes_held() + scene / 2 + 4 * scene;
    side.gpu.set_msaa(Msaa::X4);
    limit(&mut side, room);
    let got = side.frame(Turn::Draw, shot(&panel_list(40.0, true)), None);
    clean(&got, "X4");
    assert_eq!(got.work.render_path, Some(RetainedFull));
    assert_eq!(scene_bytes(&side), scene);
    // Đối chứng: không có tấm thì đủ chỗ cho 4 mẫu, `R` ở lại từ khung trước nhường chỗ.
    let plain = side.frame(Turn::Draw, shot(&panel_list(40.0, false)), None);
    clean(&plain, "X4 không tấm");
    assert_eq!(scene_bytes(&side), 0);
}

/// BB-9: tấm không đọc gì thì không có `R`, không đăng ký vào sổ.
#[test]
fn a_panel_that_reads_nothing_costs_nothing() {
    let _gpu = test_gpu();
    let Some(gpu) = software_device() else {
        return;
    };
    let at = rect(8.0, 10.0, AT.0, AT.1);
    let mut faded = mark(4.0);
    faded.push_layer(panel(at, 0.0));
    let mut outside = mark(4.0);
    outside.push_layer(panel(rect(70.0, 10.0, 20.0, 20.0), 1.0));
    let mut inner = DisplayList::new();
    inner.push_layer(panel(at, 1.0));
    let mut nested = mark(4.0);
    nested.push_viewport(ViewportPrimitive::new(
        rect(0.0, 0.0, 40.0, 40.0),
        Color::BLACK,
        inner,
    ));
    for (what, list) in [("mờ", faded), ("ngoài", outside), ("viewport", nested)] {
        let mut side = off(&gpu, Kind::Copy);
        let got = side.frame(Turn::Draw, shot(&list), None);
        clean(&got, what);
        assert_eq!(got.work.direct_reason, Some(DirectReason::Disabled));
        assert_eq!(scene_bytes(&side), 0, "{what}");
        assert_eq!(side.gpu.retained.ledger_held(), None, "{what}");
        assert_eq!(side.gpu.retained.counters().created, 0, "{what}");
    }
}

/// BB-2, BB-3: đóng tấm thì khung kế vẽ thẳng ngay trong khi `R` còn giữ; hết `T_SCENE` thì vòng lặp được gọi một lần để thả
/// nó, không cần khung nào, và cache rời sổ (hạn mức của viewport như trước).
#[test]
fn closing_the_panel_releases_the_scene_without_a_frame() {
    let _gpu = test_gpu();
    let Some(gpu) = software_device() else {
        return;
    };
    for kind in KINDS {
        let [mut side, mut plain] = [off(&gpu, kind), off(&gpu, kind)];
        let before = Instant::now();
        side.frame(Turn::Draw, shot(&panel_list(40.0, true)), None);
        let after = Instant::now();
        let closed = side.frame(Turn::Draw, shot(&panel_list(44.0, false)), None);
        let want = plain.frame(Turn::Draw, shot(&panel_list(44.0, false)), None);
        assert!(clean(&closed, "đóng") == clean(&want, "đóng"), "{kind:?}");
        assert_eq!(closed.work.render_path, Some(Direct));
        assert_eq!(closed.work.direct_reason, Some(DirectReason::Disabled));

        let at = side.gpu.retained.release_at(after).expect("hẹn thả `R`");
        assert!(at >= before + T_SCENE && at <= after + T_SCENE, "{kind:?}");
        let wake = side.gpu.maintenance_deadline(after).expect("hẹn thức");
        assert!(wake <= at, "{kind:?}");
        // Nhiều khung ẩn hay không có bề mặt không dời hẹn.
        side.frame(Turn::Hidden, shot(&panel_list(44.0, false)), None);
        assert_eq!(side.gpu.retained.release_at(after), Some(at));

        // Mốc thật có thể đã qua trên máy chậm chỉ khi có khung; ở đây không có khung nào nữa.
        side.gpu.maintain_idle(at - Duration::from_millis(1));
        assert!(scene_bytes(&side) > 0, "{kind:?}: chưa tới hạn");
        side.gpu.maintain_idle(at);
        assert_eq!(scene_bytes(&side), 0, "{kind:?}");
        assert_eq!(side.gpu.retained.ledger_held(), None, "{kind:?}");
        assert_eq!(side.gpu.retained.release_at(at), None, "{kind:?}");
    }
}

/// Cờ bật thì `R` không có hẹn thả: nó thuộc về damage rendering.
#[test]
fn the_flag_keeps_the_scene_after_the_panel() {
    let _gpu = test_gpu();
    let Some(gpu) = software_device() else {
        return;
    };
    // Tấm nhỏ: cả phần rời của danh sách (dấu và lớp) nằm dưới ngưỡng vẽ một phần.
    let at = rect(8.0, 10.0, 8.0, 8.0);
    let small = |x: f32, layer: LayerPrimitive| {
        let mut list = mark(x);
        list.push_layer(layer);
        list
    };
    let mut side = Side::new(&gpu, true, Kind::Copy, FORMATS[0]);
    let mut plain = off(&gpu, Kind::Copy);
    side.frame(Turn::Draw, shot(&small(8.0, panel(at, 1.0))), None);
    assert_eq!(side.gpu.retained.release_at(Instant::now()), None);
    side.gpu.maintain_idle(Instant::now() + 10 * T_SCENE);
    assert!(scene_bytes(&side) > 0);
    // Khung ngay sau tấm vẽ lại đủ; khung sau nữa được vẽ một phần.
    for (x, path) in [(12.0, RetainedFull), (16.0, RetainedPartial)] {
        let list = small(x, plain_layer(at, 1.0));
        let got = side.frame(Turn::Draw, shot(&list), None);
        let want = plain.frame(Turn::Draw, shot(&list), None);
        assert_eq!(got.work.render_path, Some(path), "{x}");
        assert!(clean(&got, "sau tấm") == clean(&want, "sau tấm"), "{x}");
    }
}

/// `R` còn giữ sau tấm cuối nhường chỗ ngay khi ngân sách tụt: khung sau không vượt trần vì nó.
#[test]
fn an_unread_scene_yields_to_a_smaller_budget() {
    let _gpu = test_gpu();
    let Some(gpu) = software_device() else {
        return;
    };
    for kind in KINDS {
        let mut side = off(&gpu, kind);
        side.frame(Turn::Draw, shot(&panel_list(40.0, true)), None);
        let room = side.gpu.gpu_bytes_held() - scene_bytes(&side) / 2;
        limit(&mut side, room);
        let got = side.frame(Turn::Draw, shot(&panel_list(40.0, false)), None);
        clean(&got, "trần tụt");
        assert_eq!(scene_bytes(&side), 0, "{kind:?}");
    }
}
