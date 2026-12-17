//! Vẽ 4 mẫu offscreen khi khung có viewport hoặc có `R` (WP-MSAA b5, `changes/WP-MSAA.md` 3.5–3.7, 6.5): attachment theo
//! cỡ dùng chung, đường F resolve vào `R`, `R` và ngân sách, hạn mức lớp (bảng 3.7), đổi số mẫu giữa hai khung, và chuỗi
//! khung ngẫu nhiên. Bật 4 mẫu bằng bộ đặt chỉ có ở bản test, như `msaa_tests`.
//!
//! Trần của mỗi ca tính bằng số học của chính test, như `msaa_budget_tests`.

use super::msaa_budget_tests::{
    BACKGROUND, QUAD, Rng, SIZE, START, attachment_bytes, degraded, draw, fixed_bytes, image,
    rects, renderer, same, target_bytes, text, text_system, with,
};
use super::msaa_tests::{close, direct_scene};
use super::*;
use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::display_list::{RectPrimitive, SegmentKey, SegmentPrimitive, ViewportPrimitive};
use crate::geometry::{Point, Rect};
use crate::gpu::{MSAA_SAMPLES, PathCaps, PlanFault, admit_log, scene_select_log};
use crate::memory::MemoryProfile;
use crate::profile::{DirectReason, RenderPath, SceneTargetState};

const MIB: u64 = 1 << 20;

/// Hai bộ vẽ cùng cờ `R`: `Off` và 4 mẫu.
fn pair(retained: bool) -> Option<(OffscreenRenderer, OffscreenRenderer)> {
    Some((renderer(1, retained)?, renderer(MSAA_SAMPLES, retained)?))
}

/// Byte texture 1 mẫu, 4 byte mỗi pixel (`R`, texture viewport).
fn texture_bytes((w, h): (u32, u32)) -> u64 {
    u64::from(w) * u64::from(h) * 4
}

/// Một viewport ở ô `(x, y, w, h)` cho mỗi phần tử, mỗi cái chứa một hình bo góc.
fn viewports(boxes: &[(u32, u32, u32, u32)]) -> DisplayList {
    let mut list = DisplayList::new();
    for &(x, y, w, h) in boxes {
        let mut content = DisplayList::new();
        content.push_rect(
            RectPrimitive::new(
                Rect::new(Point::new(2.3, 1.6), Size::new(7.0, 7.5)),
                Color::rgb(1.0, 0.2, 0.0),
            )
            .rounded(2.5),
        );
        let origin = Point::new(x as f32, y as f32);
        list.push_viewport(ViewportPrimitive::new(
            Rect::new(origin, Size::new(w as f32, h as f32)),
            Color::rgb(0.0, 0.1, 0.9),
            content,
        ));
    }
    list
}

/// Một hình 6 × 6 ở góc dưới phải của đích `SIZE`, màu theo `shade`: thay đổi nhỏ của một khung. Nằm trong một segment, vì
/// damage tính cả phần lệnh rời của gốc list là một khối.
fn mark(shade: f32) -> DisplayList {
    let mut content = DisplayList::new();
    content.push_rect(RectPrimitive::new(
        Rect::new(Point::new(150.0, 86.0), Size::new(6.0, 6.0)),
        Color::rgb(shade, 1.0 - shade, 0.5),
    ));
    let mut list = DisplayList::new();
    list.push_segment(SegmentPrimitive::new(SegmentKey(1), content));
    list
}

/// Ba viewport 12 × 12 và hai viewport 20 × 10.
const FIVE: [(u32, u32, u32, u32); 5] = [
    (2, 60, 12, 12),
    (20, 60, 12, 12),
    (40, 60, 20, 10),
    (64, 60, 12, 12),
    (80, 60, 20, 10),
];

/// Viewport cùng cỡ dùng chung MỘT attachment, và viewport cỡ đích dùng chung attachment của lớp chính; mọi pass của khung
/// (viewport, lớp chính lên đích hay lên `R`) vẽ ở 4 mẫu, vẫn một submit. Khung đầu tạo đúng một attachment mỗi cỡ, khung
/// sau không tạo gì.
#[test]
fn same_size_viewports_share_one_attachment() {
    let _watchdog = crate::gpu::test_watchdog();
    let full = [(0, 0, SIZE.0, SIZE.1), (2, 60, 12, 12)];
    for retained in [false, true] {
        for boxes in [&FIVE[..], &full[..]] {
            let Some((mut off, mut x4)) = pair(retained) else {
                return;
            };
            let (mut text_off, mut text_x4) = (text_system(), text_system());
            let list = with(rects(9), &viewports(boxes));
            // Cỡ của từng pass theo thứ tự encode: các viewport rồi lớp chính.
            let sizes: Vec<(u32, u32)> = boxes.iter().map(|b| (b.2, b.3)).chain([SIZE]).collect();
            let mut distinct = sizes.clone();
            distinct.sort_unstable();
            distinct.dedup();
            for frame in 0..3 {
                let what = format!("R {retained}, {} viewport, khung {frame}", boxes.len());
                let (a, off_work) = draw(&mut off, &list, SIZE, &mut text_off);
                let (b, work) = draw(&mut x4, &list, SIZE, &mut text_x4);
                let (a, b) = (image(a, &what), image(b, &what));
                assert_eq!(
                    x4.gpu.drawn_samples,
                    vec![MSAA_SAMPLES; sizes.len()],
                    "{what}"
                );
                let passes = x4.gpu.attempt_draws[0].clone();
                let slots: Vec<_> = passes.iter().filter_map(|pass| pass.slot).collect();
                let drawn: Vec<_> = slots.iter().map(|(_, desc)| desc.size).collect();
                assert_eq!(drawn, sizes, "{what}: cỡ đích của từng pass");
                for (i, (serial, desc)) in slots.iter().enumerate() {
                    for (other, d) in &slots[..i] {
                        assert_eq!(serial == other, desc == d, "{what}: một ô mỗi cỡ");
                    }
                }
                let first = (boxes.len() + usize::from(retained)) as u64;
                let expected = if frame == 0 {
                    (first, first + distinct.len() as u64)
                } else {
                    (0, 0)
                };
                assert_eq!(
                    (off_work.targets_created, work.targets_created),
                    expected,
                    "{what}: texture tạo mới"
                );
                assert_eq!(x4.gpu.msaa_targets().len(), distinct.len(), "{what}");
                assert_eq!(
                    (work.submits, work.passes, work.render_path),
                    (1, off_work.passes, off_work.render_path),
                    "{what}"
                );
                assert_eq!(degraded(&x4, &work), (0, 0), "{what}");
                let (differing, max) = close(&a, &b, &what);
                println!("MEASURED msaa b5 share {what}: {differing} pixel khác Off, lệch {max}");
            }
        }
    }
}

/// Đường F ở 4 mẫu (lớp chính resolve vào `R`, rồi chép `R` ra đích) cho ảnh giống TỪNG BYTE đường D ở 4 mẫu, có và không
/// có viewport, nền đục và nền trong suốt; so với `Off` mỗi pixel lệch tối đa một mã texel.
#[test]
fn x4_retained_equals_x4_direct() {
    let _watchdog = crate::gpu::test_watchdog();
    let scenes = [
        ("mọi pipeline", direct_scene(), 1),
        ("năm viewport", with(direct_scene(), &viewports(&FIVE)), 6),
    ];
    let area = Size::new(SIZE.0 as f32, SIZE.1 as f32);
    let clear = Color::new(0.0, 0.0, 0.0, 0.0);
    for (name, list, passes) in &scenes {
        for scale in [1.0, 1.5] {
            let (Some(off), Some(direct), Some(retained)) = (
                renderer(1, false),
                renderer(MSAA_SAMPLES, false),
                renderer(MSAA_SAMPLES, true),
            ) else {
                return;
            };
            let mut renderers = [off, direct, retained];
            let mut texts = [text_system(), text_system(), text_system()];
            for (frame, background) in [BACKGROUND, clear, BACKGROUND].into_iter().enumerate() {
                let what = format!("{name}, scale {scale}, khung {frame}");
                let list = with(list.clone(), &mark(frame as f32 * 0.5));
                let mut drawn = Vec::new();
                for (r, text) in renderers.iter_mut().zip(&mut texts) {
                    let (result, work) = r.render_attempt(
                        1,
                        ProfileLevel::Counters,
                        &list,
                        area,
                        scale,
                        background,
                        Some(text),
                        &|| *START,
                    );
                    drawn.push((image(result, &what), work));
                }
                let [_, direct, retained] = &renderers;
                let four = vec![MSAA_SAMPLES; *passes];
                assert_eq!(direct.gpu.drawn_samples, four, "{what}: D");
                assert_eq!(retained.gpu.drawn_samples, four, "{what}: F");
                assert_eq!(
                    (drawn[1].1.render_path, drawn[2].1.render_path),
                    (Some(RenderPath::Direct), Some(RenderPath::RetainedFull)),
                    "{what}"
                );
                assert_eq!(drawn[2].1.submits, 1, "{what}");
                same(&drawn[1].0, &drawn[2].0, &what);
                let (differing, max) = close(&drawn[0].0, &drawn[2].0, &what);
                println!("MEASURED msaa b5 scene {what}: {differing} pixel khác Off, lệch {max}");
            }
        }
    }
}

/// I-9: khi đường P có năng lực (bật ở bản test), khung damage nhỏ của `Off` đi P, còn lớp chính 4 mẫu luôn đi F.
#[test]
fn x4_never_takes_the_partial_path() {
    let _watchdog = crate::gpu::test_watchdog();
    let (full, partial) = (RenderPath::RetainedFull, RenderPath::RetainedPartial);
    // Ba khung: đường mà bộ chọn chọn (nhật ký, ghi trước khi dựng kế hoạch) và số mẫu đã vẽ. Đi P ở 4 mẫu thì kế hoạch bị từ
    // chối (`debug_assert`), nên chạy ở luồng riêng: lỗi đó thành `Err`, và nhật ký vẫn cho biết đường đã chọn.
    let three_frames = |samples: u32| {
        let mut r = renderer(samples, true)?;
        r.gpu.path_caps = PathCaps {
            partial: true,
            copy_only: false,
        };
        let mut text = text_system();
        scene_select_log::start();
        let drawn = catch_unwind(AssertUnwindSafe(|| {
            [0.0, 0.5, 1.0].map(|shade| {
                let list = with(rects(9), &mark(shade));
                image(draw(&mut r, &list, SIZE, &mut text).0, "khung");
                r.gpu.drawn_samples.clone()
            })
        }));
        let chosen: Vec<_> = scene_select_log::take().iter().map(|e| e.path).collect();
        Some((chosen, drawn.ok()))
    };
    for (samples, paths) in [(1, [full, partial, partial]), (MSAA_SAMPLES, [full; 3])] {
        let result = std::thread::scope(|s| s.spawn(|| three_frames(samples)).join());
        assert!(result.is_ok(), "{samples} mẫu: luồng vẽ lỗi");
        let Some((chosen, drawn)) = result.ok().flatten() else {
            return;
        };
        assert_eq!(chosen, paths, "{samples} mẫu");
        assert_eq!(
            drawn,
            Some([(); 3].map(|()| vec![samples])),
            "{samples} mẫu"
        );
    }
}

/// Đường vẽ của một khung, lý do đi D, và số lần cấp `R` tới giờ.
fn path_of(
    r: &OffscreenRenderer,
    work: &FrameWork,
) -> (Option<RenderPath>, Option<DirectReason>, u64) {
    let created = r.gpu.retained.counters().created;
    (work.render_path, work.direct_reason, created)
}

/// Bảng 3.7, "`R` luôn thắng": attachment của viewport được đặt trước trong hạn mức lớp khi `R` vắng (khung đổi cỡ), rồi
/// dùng lại, nên đang bị pin lúc `R` xin chỗ ở khung kế. Hạn mức không đủ cho cả hai thì attachment phải nhường: bộ vẽ 4
/// mẫu đi đúng các đường của `Off` và giữ `R`.
#[test]
fn scene_target_wins_the_layer_quota_over_idle_msaa() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some((mut off, mut x4)) = pair(true) else {
        return;
    };
    let ledgers = [(); 2].map(|()| MemoryLedger::with_profile(MemoryProfile::LowMemory));
    off.attach_memory(&ledgers[0]).expect("gắn sổ");
    x4.attach_memory(&ledgers[1]).expect("gắn sổ");
    let (mut text_off, mut text_x4) = (text_system(), text_system());
    let (small, large, view) = ((640, 520), (2560, 1440), (512, 512));
    // Attachment của viewport và texture của nó vừa nửa hạn mức (phần của pool khi `R` vắng); cộng `R` cỡ lớn thì vượt.
    let kept = attachment_bytes(view) + texture_bytes(view);
    assert!(kept <= 8 * MIB && kept + texture_bytes(large) > 16 * MIB);
    assert!(texture_bytes(view) + texture_bytes(large) <= 16 * MIB);
    let list = with(rects(3), &viewports(&[(0, 0, view.0, view.1)]));
    for (frame, size) in [small, large, large, large, large].into_iter().enumerate() {
        let what = format!("khung {frame} cỡ {size:?}");
        let (a, off_work) = draw(&mut off, &list, size, &mut text_off);
        let (b, work) = draw(&mut x4, &list, size, &mut text_x4);
        let (a, b) = (image(a, &what), image(b, &what));
        println!(
            "MEASURED msaa b5 quota {what}: off={:?} x4={:?} x4_created={} pool={:?} held_quota={:?}",
            path_of(&off, &off_work),
            path_of(&x4, &work),
            work.targets_created,
            x4.gpu.pool_bytes(),
            x4.gpu.pool_held_and_quota()
        );
        assert_eq!(x4.gpu.drawn_samples, [MSAA_SAMPLES; 2], "{what}");
        assert_eq!(path_of(&x4, &work), path_of(&off, &off_work), "{what}");
        if frame >= 2 {
            assert_eq!(work.render_path, Some(RenderPath::RetainedFull), "{what}");
            assert_eq!(
                x4.gpu.retained.ledger_held(),
                Some(texture_bytes(large)),
                "{what}: R trong sổ"
            );
        }
        close(&a, &b, &what);
    }
    let stats = ledgers[1].memory_stats();
    assert_eq!(stats.direct_no_budget_frames, 0, "R không bị từ chối");
}

/// Bảng 3.7 đo bằng `targets_created`: attachment của lớp chính còn lại giữa hai khung khi và chỉ khi nó vừa hạn mức mà sổ
/// chia cho pool; `R` luôn được giữ (tạo đúng một lần). Hạn mức của pool: cả loại `GpuLayer` khi không có `R`; một nửa phần
/// còn lại sau sàn của `R` khi có (hai cache cùng trọng số, QĐ-12.2).
#[test]
fn attachments_stay_between_frames_as_the_layer_quota_allows() {
    let _watchdog = crate::gpu::test_watchdog();
    let profiles = [
        (MemoryProfile::LowMemory, 16 * MIB),
        (MemoryProfile::Balanced, 64 * MIB),
        (MemoryProfile::Performance, 128 * MIB),
    ];
    let mut rows = Vec::new();
    for size in [(1920, 1080), (2560, 1440)] {
        for retained in [false, true] {
            for (profile, limit) in profiles {
                let Some(mut x4) = renderer(MSAA_SAMPLES, retained) else {
                    return;
                };
                let ledger = MemoryLedger::with_profile(profile);
                x4.attach_memory(&ledger).expect("gắn sổ");
                let mut text = text_system();
                let scene = u64::from(retained) * texture_bytes(size);
                let quota = (limit - scene) / (1 + u64::from(retained));
                let kept = attachment_bytes(size) <= quota;
                let what = format!("{size:?} R {retained} {profile:?}");
                for frame in 0..3 {
                    let (result, work) = draw(&mut x4, &rects(3), size, &mut text);
                    image(result, &what);
                    let expected = match frame {
                        0 => 1 + u64::from(retained),
                        _ => u64::from(!kept),
                    };
                    assert_eq!(x4.gpu.drawn_samples, [MSAA_SAMPLES], "{what}");
                    assert_eq!(work.targets_created, expected, "{what}, khung {frame}");
                    assert_eq!(x4.gpu.pool_bytes().0, scene, "{what}: giữ R");
                }
                rows.push((size.1, retained, profile, kept));
            }
        }
    }
    println!("MEASURED msaa b5 table 3.7 (kept between frames): {rows:?}");
    let kept = rows.iter().filter(|row| row.3).count();
    assert!(kept > 0 && kept < rows.len(), "bảng phải có cả hai kết quả");
}

/// Ca của 6.5: hai bộ vẽ có `R`, một `Off`, một 4 mẫu, cùng cảnh không viewport, không ô rảnh; `R` đã có ở cả hai. Trần của
/// các khung sau là `đủ + slack` với `đủ` = phần giữ + đích + instance + attachment, chưa có `R`.
struct Short {
    off: OffscreenRenderer,
    x4: OffscreenRenderer,
    texts: [TextSystem; 2],
    max: u64,
}

impl Short {
    fn new(list: &DisplayList, slack: i64) -> Option<Self> {
        let (mut off, mut x4) = pair(true)?;
        let mut texts = [text_system(), text_system()];
        let (first, work) = draw(&mut off, list, SIZE, &mut texts[0]);
        image(first, "khung 1, Off");
        image(draw(&mut x4, list, SIZE, &mut texts[1]).0, "khung 1, 4 mẫu");
        assert_eq!(x4.gpu.drawn_samples, [MSAA_SAMPLES], "khung 1 rộng chỗ");
        x4.gpu.release_idle_viewports();
        let scene = texture_bytes(SIZE);
        for r in [&off, &x4] {
            assert_eq!(r.gpu.pool_bytes(), (scene, 0, scene), "chỉ còn R");
        }
        let enough =
            fixed_bytes(&x4) + target_bytes(SIZE) + work.instance_bytes + attachment_bytes(SIZE);
        let max = enough.checked_add_signed(slack).expect("trần");
        for r in [&mut off, &mut x4] {
            r.set_budget(ResourceBudget::new(max, u64::MAX));
        }
        Some(Self {
            off,
            x4,
            texts,
            max,
        })
    }

    /// Một khung ở cả hai: `(ảnh, việc)` của `Off` rồi của bộ vẽ 4 mẫu, và nhật ký nhận chỗ của bộ vẽ 4 mẫu.
    fn frame(
        &mut self,
        list: &DisplayList,
        what: &str,
    ) -> ([(Image, FrameWork); 2], admit_log::Log) {
        let (a, a_work) = draw(&mut self.off, list, SIZE, &mut self.texts[0]);
        admit_log::start();
        let (b, b_work) = draw(&mut self.x4, list, SIZE, &mut self.texts[1]);
        let log = admit_log::take();
        assert_eq!(log.over, 0, "{what}: vượt trần giữa khung");
        let held = self.x4.resource_stats().gpu_bytes_held;
        let total = held + target_bytes(SIZE) + b_work.instance_bytes;
        assert!(total <= self.max, "{what}: tổng {total} trần {}", self.max);
        ([(image(a, what), a_work), (image(b, what), b_work)], log)
    }
}

/// 6.5, `B = đủ − 1`: thả cả `R` vẫn thiếu một byte. Mỗi khung 1 mẫu, ảnh giống `Off` từng byte, đếm hạ mẫu một lần, `R`
/// được giữ (không `Shed`, không cấp lại) và khung đi cùng đường với `Off`.
#[test]
fn a_refused_attachment_keeps_the_scene_target() {
    let _watchdog = crate::gpu::test_watchdog();
    let list = with(rects(9), &text("Hồng4x"));
    let Some(mut case) = Short::new(&list, -1) else {
        return;
    };
    for frame in 1..=3 {
        let what = format!("khung {frame}");
        let ([(a, off_work), (b, work)], log) = case.frame(&list, &what);
        assert_eq!(degraded(&case.x4, &work), (1, frame), "{what}");
        assert_eq!(case.x4.gpu.drawn_samples, [1], "{what}");
        assert_eq!(log.count(|s| s == admit_log::Step::Shed), 0, "{log:?}");
        assert_eq!(case.x4.gpu.retained.state(), SceneTargetState::Valid);
        assert_eq!(case.x4.gpu.pool_bytes().0, texture_bytes(SIZE), "{what}");
        assert_eq!(work.targets_created, 0, "{what}");
        assert_eq!(
            path_of(&case.x4, &work),
            path_of(&case.off, &off_work),
            "{what}"
        );
        same(&a, &b, &what);
    }
}

/// 6.5, `B = đủ`: thả `R` thì vừa khít. Mỗi khung 4 mẫu, không hạ; `R` bị thả trước khi tạo attachment (tổng không vượt
/// trần ở bước nào) và không được cấp lại khi vẫn thiếu chỗ.
#[test]
fn an_attachment_sheds_the_scene_only_when_that_is_enough() {
    let _watchdog = crate::gpu::test_watchdog();
    let list = with(rects(9), &text("Hồng4x"));
    let Some(mut case) = Short::new(&list, 0) else {
        return;
    };
    for frame in 1..=3 {
        let what = format!("khung {frame}");
        let ([(a, _), (b, work)], _) = case.frame(&list, &what);
        assert_eq!(case.x4.gpu.drawn_samples, [MSAA_SAMPLES], "{what}");
        assert_eq!(degraded(&case.x4, &work), (0, 0), "{what}");
        assert_eq!(case.x4.gpu.retained.state(), SceneTargetState::Absent);
        assert_eq!(case.x4.gpu.retained.counters().created, 1, "{what}");
        assert_eq!(work.targets_created, u64::from(frame == 1), "{what}");
        assert_eq!(case.x4.gpu.pool_bytes().0, 0, "{what}");
        close(&a, &b, &what);
    }
}

/// Hai hình đục, mép nguyên pixel: vẽ đè lên chính nó cho đúng ảnh cũ. Đường P hôm nay nạp `R` rồi vẽ lại cả danh sách mà
/// không cắt vùng, không xoá nền vùng hỏng (việc của E-D3b), nên chỉ cảnh như vậy mới cho ảnh P giống ảnh vẽ từ đầu.
fn opaque_scene() -> DisplayList {
    let mut list = DisplayList::new();
    for (x, color) in [
        (4.0, Color::rgb(0.2, 0.5, 0.9)),
        (60.0, Color::rgb(0.9, 0.4, 0.1)),
    ] {
        list.push_rect(RectPrimitive::new(
            Rect::new(Point::new(x, 8.0), Size::new(40.0, 24.0)),
            color,
        ));
    }
    list
}

/// I-10 trên GPU: `R` vẽ ở 4 mẫu, rồi ngân sách hạ tới N4 và chỉ một hình nhỏ đổi. Khung 1 mẫu phải vẽ lại toàn bộ (F,
/// `scene_seeds` + 1) và giống `Off` từng byte, kể cả khi đường P có năng lực: khi đó khung 1 mẫu KẾ TIẾP mới được đi P, và
/// nó vẽ thành công: ảnh giống `Off` từng byte.
#[test]
fn four_to_one_samples_redraws_everything() {
    let _watchdog = crate::gpu::test_watchdog();
    for (partial, base) in [(false, direct_scene()), (true, opaque_scene())] {
        let scene = |shade| with(base.clone(), &mark(shade));
        let Some(mut case) = Short::new(&scene(0.0), -1) else {
            return;
        };
        case.x4.gpu.path_caps = PathCaps {
            partial,
            copy_only: partial,
        };
        let seeds = case.x4.gpu.retained.counters().seeds;
        let what = format!("4 → 1 mẫu, năng lực P {partial}");
        let ([(a, _), (b, work)], _) = case.frame(&scene(1.0), &what);
        assert_eq!(case.x4.gpu.drawn_samples, [1], "{what}");
        assert_eq!(degraded(&case.x4, &work).0, 1, "{what}");
        assert_eq!(work.render_path, Some(RenderPath::RetainedFull), "{what}");
        assert_eq!(
            case.x4.gpu.retained.counters().seeds - seeds,
            1,
            "{what}: gieo lại R"
        );
        same(&a, &b, &what);
        let what = format!("{what}, khung sau");
        let ([(a, _), (b, work)], _) = case.frame(&scene(0.5), &what);
        let expected = if partial {
            RenderPath::RetainedPartial
        } else {
            RenderPath::RetainedFull
        };
        assert_eq!(work.render_path, Some(expected), "{what}");
        assert_eq!(case.x4.gpu.drawn_samples, [1], "{what}");
        same(&a, &b, &what);
    }
}

/// Khung có viewport: mỗi CỠ attachment tính đúng một lần. Trần vừa khít (đích + phần giữ + instance + texture viewport + một
/// attachment mỗi cỡ) thì mọi pass 4 mẫu; thiếu một byte thì MỌI pass 1 mẫu, đếm hạ mẫu đúng một lần cho cả khung, ảnh
/// giống `Off` từng byte.
#[test]
fn the_budget_counts_each_attachment_size_once() {
    let _watchdog = crate::gpu::test_watchdog();
    let list = with(rects(9), &viewports(&FIVE));
    let views: u64 = FIVE.iter().map(|b| texture_bytes((b.2, b.3))).sum();
    let attachments = [SIZE, (12, 12), (20, 10)].map(attachment_bytes);
    for short in [0, 1] {
        let Some((mut off, mut x4)) = pair(false) else {
            return;
        };
        let (mut text_off, mut text_x4) = (text_system(), text_system());
        let (reference, off_work) = draw(&mut off, &list, SIZE, &mut text_off);
        let what = format!("thiếu {short} byte");
        let reference = image(reference, &what);
        let max = fixed_bytes(&x4)
            + target_bytes(SIZE)
            + off_work.instance_bytes
            + views
            + attachments.iter().sum::<u64>()
            - short;
        x4.set_budget(ResourceBudget::new(max, u64::MAX));
        for frame in 1..=2 {
            let what = format!("{what}, khung {frame}");
            admit_log::start();
            let (got, work) = draw(&mut x4, &list, SIZE, &mut text_x4);
            let log = admit_log::take();
            let got = image(got, &what);
            assert_eq!(log.over, 0, "{what}: vượt trần giữa khung");
            if short == 0 {
                assert_eq!(x4.gpu.drawn_samples, [MSAA_SAMPLES; 6], "{what}");
                assert_eq!(degraded(&x4, &work), (0, 0), "{what}");
                close(&reference, &got, &what);
            } else {
                assert_eq!(x4.gpu.drawn_samples, [1; 6], "{what}");
                assert_eq!(
                    degraded(&x4, &work),
                    (1, frame),
                    "{what}: một lần mỗi khung"
                );
                assert!(x4.gpu.msaa_targets().is_empty(), "{what}");
                same(&reference, &got, &what);
            }
        }
    }
}

/// Số viewport mà bộ vẽ đã bỏ tới giờ.
fn viewports_skipped(r: &OffscreenRenderer) -> u64 {
    r.resource_stats().diagnostics.viewports_skipped
}

/// I-8, I-9 ở giới hạn `TargetId`: kế hoạch 4 mẫu cần 8 target tạm (năm viewport, ba cỡ attachment), kế hoạch 1 mẫu cần 5.
/// Thiếu id cho BẤT KỲ target nào của kế hoạch 4 mẫu (attachment của lớp chính, của viewport, hay chính texture viewport)
/// thì CẢ khung vẽ 1 mẫu: ảnh giống `Off` từng byte, đếm hạ mẫu một lần, không bỏ viewport nào mà `Off` vẽ. Giới hạn thật
/// (65.536) kiểm ở `declare_stops_at_the_last_target_id`; ở đây trần hạ xuống bằng `Gpu::target_ids`.
#[test]
fn a_refused_target_id_draws_the_whole_frame_at_one_sample() {
    const IDS: usize = FIVE.len() + 3;
    let _watchdog = crate::gpu::test_watchdog();
    let scene = with(direct_scene(), &viewports(&FIVE));
    for retained in [false, true] {
        // 8: vừa đủ. 7: thiếu attachment của lớp chính. 6, 5: viewport thứ năm, thứ tư. 4: attachment của cỡ 20 × 10, và cả
        // `Off` cũng bỏ một viewport. 1: attachment của viewport đầu.
        for limit in [IDS, 7, 6, 5, 4, 1] {
            let Some((mut off, mut x4)) = pair(retained) else {
                return;
            };
            let (mut text_off, mut text_x4) = (text_system(), text_system());
            let mut lowered = 0;
            let frames = [None, Some(limit), Some(limit), None];
            for (frame, limit) in frames.into_iter().enumerate() {
                let what = format!("R {retained}, trần {limit:?}, khung {frame}");
                for r in [&mut off, &mut x4] {
                    r.gpu.target_ids = limit;
                }
                let list = with(scene.clone(), &mark(frame as f32 * 0.25));
                let (a, off_work) = draw(&mut off, &list, SIZE, &mut text_off);
                let (b, work) = draw(&mut x4, &list, SIZE, &mut text_x4);
                let (a, b) = (image(a, &what), image(b, &what));
                let fits = limit.is_none_or(|ids| ids >= IDS);
                let passes = limit.map_or(FIVE.len(), |ids| ids.min(FIVE.len())) + 1;
                let samples = if fits { MSAA_SAMPLES } else { 1 };
                lowered += u64::from(!fits);
                assert_eq!(x4.gpu.drawn_samples, vec![samples; passes], "{what}");
                assert_eq!(
                    degraded(&x4, &work),
                    (u64::from(!fits), lowered),
                    "{what}: hạ mẫu"
                );
                assert_eq!(
                    viewports_skipped(&x4),
                    viewports_skipped(&off),
                    "{what}: viewport bị bỏ"
                );
                assert_eq!(
                    (work.submits, work.passes, work.render_path),
                    (1, off_work.passes, off_work.render_path),
                    "{what}"
                );
                if fits {
                    close(&a, &b, &what);
                } else {
                    assert_eq!(
                        work.transient_peak_bytes, off_work.transient_peak_bytes,
                        "{what}: kế hoạch 1 mẫu không có attachment"
                    );
                    same(&a, &b, &what);
                }
            }
        }
    }
}

/// Một quyết định số mẫu cho cả khung: kế hoạch 4 mẫu thiếu id nên khung xuống 1 mẫu, rồi `validate` từ chối pass của
/// viewport đầu. Kế hoạch lùi bớt một viewport nên nay đủ id cho 4 mẫu, nhưng khung đã hạ mẫu (và đã đếm) vẫn vẽ 1 mẫu.
#[test]
fn a_frame_lowered_by_target_ids_stays_at_one_sample() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some((mut off, mut x4)) = pair(false) else {
        return;
    };
    let (mut text_off, mut text_x4) = (text_system(), text_system());
    let list = with(direct_scene(), &viewports(&FIVE));
    for r in [&mut off, &mut x4] {
        r.gpu.target_ids = Some(FIVE.len() - 1 + 3);
        r.gpu.plan_fault = Some(PlanFault::FirstViewport);
    }
    let (a, _) = draw(&mut off, &list, SIZE, &mut text_off);
    let (b, work) = draw(&mut x4, &list, SIZE, &mut text_x4);
    let (a, b) = (image(a, "Off"), image(b, "4 mẫu"));
    assert_eq!(x4.gpu.plan_fallbacks, 1);
    assert_eq!(x4.gpu.drawn_samples, [1; FIVE.len()]);
    assert_eq!(degraded(&x4, &work), (1, 1));
    assert_eq!((viewports_skipped(&off), viewports_skipped(&x4)), (1, 1));
    same(&a, &b, "kế hoạch lùi");
}

/// Tạo texture của ứng dụng lấy chỗ của attachment rảnh trước: khung có viewport và `R` để lại hai attachment rảnh, texture
/// chỉ thiếu một byte. Chỉ attachment bị thả; `R` và texture viewport ở lại, và lời gọi không bị từ chối.
#[test]
fn an_app_texture_takes_the_room_of_idle_msaa() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut x4) = renderer(MSAA_SAMPLES, true) else {
        return;
    };
    let mut text = text_system();
    let list = with(rects(3), &viewports(&[(5, 5, 40, 30)]));
    image(draw(&mut x4, &list, SIZE, &mut text).0, "khung đầu");
    let (scene, view) = (texture_bytes(SIZE), texture_bytes((40, 30)));
    let idle = view + attachment_bytes(SIZE) + attachment_bytes((40, 30));
    assert_eq!(x4.gpu.pool_bytes(), (scene, idle, scene + idle));
    let bytes = texture_bytes((64, 64));
    let held = x4.resource_stats().gpu_bytes_held;
    x4.set_budget(ResourceBudget::new(held + bytes - 1, u64::MAX));
    let texels = vec![255; bytes as usize];
    let picture = DecodedImage::from_rgba8(64, 64, texels).expect("ảnh");
    let created = x4.create_texture(&picture);
    assert!(created.is_ok(), "{:?}", created.err());
    assert_eq!(x4.gpu.pool_bytes(), (scene, view, scene + view));
}

/// Chuỗi khung ngẫu nhiên có viewport (0–4, cỡ trùng và khác) và cờ `R`, trần quanh các ngưỡng: không bước nào vượt trần
/// (I-5); khung `Off` vẽ đủ thì bộ vẽ 4 mẫu vẽ đủ (I-6), và không bộ đếm nào bỏ nhiều hơn `Off`, trừ ngoại lệ đã chốt của I-6
/// (`Off` giữ một texture viewport rảnh mà bỏ hình); khung hạ mẫu giống `Off` từng byte, đếm một lần (I-7); khung 4 mẫu
/// lệch tối đa một mã; mọi pass của khung cùng số mẫu; cùng số pass, một submit (I-2).
#[test]
fn random_frames_with_viewports_and_a_scene_match_off() {
    const FRAMES: u32 = 300;
    let _watchdog = crate::gpu::test_watchdog();
    let mut rng = Rng(0x0b45_eed0_b5b5);
    let (mut four, mut single, mut shared, mut sheds) = (0, 0, 0, 0);
    let (mut dropped, mut traded, mut differing) = (0, 0, 0);
    for retained in [false, true] {
        let (Some((mut off, mut x4)), Some(mut free)) = (pair(retained), renderer(1, false)) else {
            return;
        };
        let mut texts = [text_system(), text_system(), text_system()];
        for frame in 0..FRAMES {
            let size = [(64, 48), (96, 64)][rng.below(2) as usize];
            let cells = [(12, 12), (16, 10), (12, 12), (20, 20)];
            let count = rng.below(5) as u32;
            let boxes: Vec<_> = (0..count)
                .map(|i| {
                    let (w, h) = cells[rng.below(4) as usize];
                    (i * 15, 4 + rng.below(16) as u32, w, h)
                })
                .collect();
            let mut list = with(rects(rng.below(20) as usize), &viewports(&boxes));
            if rng.below(3) == 0 {
                list = with(list, &text(&"aĐ".repeat(1 + rng.below(10) as usize)));
            }
            let mut sizes: Vec<_> = boxes.iter().map(|b| (b.2, b.3)).chain([size]).collect();
            sizes.sort_unstable();
            sizes.dedup();
            let attachments: u64 = sizes.iter().map(|&s| attachment_bytes(s)).sum();
            // Nhu cầu của khung không attachment: đo ở bộ vẽ ngân sách rộng.
            let (unlimited, free_work) = draw(&mut free, &list, size, &mut texts[2]);
            image(unlimited, "ngân sách rộng");
            let views: u64 = boxes.iter().map(|b| texture_bytes((b.2, b.3))).sum();
            let need = free_work.instance_bytes + views;
            let base = fixed_bytes(&free) + target_bytes(size) + need;
            let scene = u64::from(retained) * texture_bytes(size);
            let max = match rng.below(8) {
                0 => base - 1 - rng.below(need.max(1)),
                1 => base,
                2 => base + scene,
                3 => base + attachments - 1 - rng.below(QUAD),
                4 => base + attachments,
                5 => base + attachments + scene,
                6 => base + rng.below(2 * attachments + scene),
                _ => base + 4 * attachments + scene,
            };
            for r in [&mut off, &mut x4] {
                r.set_budget(ResourceBudget::new(max, u64::MAX));
            }
            let what = format!("R {retained}, khung {frame}, cỡ {size:?}, {boxes:?}, trần {max}");
            let marks = [&off, &x4].map(|r| r.resource_stats().diagnostics);
            let off_idle = off.gpu.pool_bytes().1;
            let (a, off_work) = draw(&mut off, &list, size, &mut texts[0]);
            admit_log::start();
            let (b, work) = draw(&mut x4, &list, size, &mut texts[1]);
            let log = admit_log::take();
            assert_eq!(log.over, 0, "{what}: vượt trần giữa khung");
            let drops = |r: &OffscreenRenderer, mark: crate::resource::Diagnostics| {
                let now = r.resource_stats().diagnostics;
                [
                    now.over_budget - mark.over_budget,
                    now.rects_dropped - mark.rects_dropped,
                    now.viewports_skipped - mark.viewports_skipped,
                    now.glyphs_dropped - mark.glyphs_dropped,
                ]
            };
            let (off_drops, x4_drops) = (drops(&off, marks[0]), drops(&x4, marks[1]));
            // `X4` thả texture viewport rảnh rồi vẽ hình mà `Off` bỏ, nên byte của hình đó có thể làm thiếu chỗ một
            // primitive sau nó (I-6; danh tính từng primitive: `x4_drops_the_primitives_that_off_drops`).
            let more = off_drops.iter().zip(x4_drops).any(|(a, b)| b > *a);
            assert!(
                !more || (off_drops != [0; 4] && off_idle > 0),
                "{what}: bỏ {x4_drops:?}, Off {off_drops:?}, ô rảnh của Off {off_idle}"
            );
            traded += u32::from(more);
            dropped += u32::from(off_drops != [0; 4]);
            let samples = x4.gpu.drawn_samples.clone();
            if work.passes > 0 {
                let held = x4.resource_stats().gpu_bytes_held;
                let total = target_bytes(size) + work.instance_bytes + held;
                assert!(total <= max, "{what}: tổng {total}");
                assert!(
                    samples.iter().all(|s| *s == samples[0]),
                    "{what}: {samples:?}"
                );
                let lowered = u64::from(samples[0] == 1);
                assert_eq!(degraded(&x4, &work).0, lowered, "{what}: {samples:?}");
                assert_eq!(work.submits, 1, "{what}");
            }
            assert!(a.is_err() || b.is_ok(), "{what}: {:?}", b.as_ref().err());
            let (Ok(a), Ok(b)) = (a, b) else {
                continue;
            };
            assert_eq!(
                (work.passes, work.instance_bytes),
                (off_work.passes, off_work.instance_bytes),
                "{what}"
            );
            if samples[0] == MSAA_SAMPLES {
                four += 1;
                shared += u32::from(sizes.len() <= boxes.len());
                sheds += u32::from(retained && x4.gpu.pool_bytes().0 == 0);
                differing += u32::from(close(&a, &b, &what).0 > 0);
            } else {
                single += 1;
                same(&a, &b, &what);
            }
        }
    }
    println!(
        "MEASURED msaa b5 random frames={} four={four} single={single} shared_size={shared} \
         four_without_scene={sheds} off_dropped={dropped} traded={traded} differing={differing}",
        2 * FRAMES
    );
    assert!(
        four > 100 && single > 100 && shared > 30 && sheds > 5 && dropped > 20,
        "bộ ca lệch"
    );
}
