//! Bốn phương thức của WP-T3 t3d (`texture_status`, `flush_resources`, `create_texture_blocking`,
//! `update_texture_blocking`) và hợp đồng mất device qua `OffscreenRenderer`, trên adapter thật như
//! `texture_tests`. Bảng: `changes/WP-T3.md` mục 3.3. Không có trên `wasm32`: hai bản blocking chỉ có trên native.

use super::texture_tests::{frame, held, image, renderer};
use super::*;
use crate::gpu::{Fault, FaultPoint, arm_fault};
use crate::graphics::texture::TextureFailure;

const FAILED_VALIDATION: TextureStatus = TextureStatus::Failed(TextureFailure::Validation);
const FAILED_MEMORY: TextureStatus = TextureStatus::Failed(TextureFailure::OutOfMemory);
const FAILED_LOST: TextureStatus = TextureStatus::Failed(TextureFailure::DeviceLost);

/// Texture 4×4 (64 byte) đã `Ready`, đã báo, đã qua một khung: trạng thái R của bảng 3.3.
fn ready(r: &mut OffscreenRenderer) -> TextureHandle {
    let texture = r.create_texture(&image(4, 4, [1; 4])).expect("create");
    assert_eq!(
        r.flush_resources(),
        Ok(vec![(texture, TextureStatus::Ready)])
    );
    frame(r);
    texture
}

/// T20 (V15), các hàng `create`/`update` hỏng của E và R ở bảng 3.3: được nhận ⇒ `Pending`; `Failed` chỉ hiện sau lần phân
/// giải, dù kết quả GPU đã có.
#[test]
fn offscreen_texture_status_follows_the_contract() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let img = image(4, 4, [2; 4]);
    for (fault, failed) in [
        (Fault::OutOfMemory, FAILED_MEMORY),
        (Fault::Validation, FAILED_VALIDATION),
    ] {
        let base = (held(&r), r.gpu.textures.metadata_len());
        arm_fault(FaultPoint::Make, fault);
        let created = r.create_texture(&img).expect("accepted");
        assert_eq!(r.texture_status(created), Ok(TextureStatus::Pending));
        let seen = (held(&r), r.gpu.textures.metadata_len());
        assert_eq!(seen, (base.0 + 64, (1, base.1.1 + 1)), "{fault:?}");
        assert_eq!(r.flush_resources(), Ok(vec![(created, failed)]));
        assert_eq!(r.texture_status(created), Ok(failed));
        r.destroy_texture(created).expect("destroy");
        assert!(matches!(
            r.texture_status(created),
            Err(Error::InvalidHandle(_))
        ));

        let updated = ready(&mut r);
        let before = r.gpu.textures.observe(updated);
        arm_fault(FaultPoint::ApplyAfterWrite, fault);
        r.update_texture(updated, (0, 0), &img).expect("accepted");
        assert_eq!(r.texture_status(updated), Ok(TextureStatus::Pending));
        let change = r.gpu.textures.observe(updated).since(before);
        assert_eq!(change, (Some(1), 1, 0, 0, false, 0), "{fault:?}");
        assert_eq!(r.flush_resources(), Ok(vec![(updated, failed)]));
        assert_eq!(r.texture_status(updated), Ok(failed));
        r.destroy_texture(updated).expect("destroy");
        frame(&mut r);
    }
}

/// T21 (V15, E1): mỗi chuyển trạng thái ra đúng một lần, mỗi texture một mục mang trạng thái lúc gọi, kể cả khi `render` hay
/// bản blocking đã phân giải trước; texture đã huỷ không có mục.
#[test]
fn offscreen_flush_reports_each_transition_once() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let img = image(4, 4, [1; 4]);
    assert_eq!(r.flush_resources(), Ok(vec![]), "nothing happened yet");
    let a = r.create_texture(&img).expect("create");
    arm_fault(FaultPoint::Make, Fault::Validation);
    let b = r.create_texture(&img).expect("accepted");
    let gone = r.create_texture(&img).expect("create");
    r.destroy_texture(gone).expect("destroy");
    let both = vec![(a, TextureStatus::Ready), (b, FAILED_VALIDATION)];
    assert_eq!(r.flush_resources(), Ok(both));
    assert_eq!(r.flush_resources(), Ok(vec![]), "each one once");
    // Ba cập nhật gộp thành một mục.
    for _ in 0..3 {
        r.update_texture(a, (0, 0), &img).expect("update");
    }
    let one = vec![(a, TextureStatus::Ready)];
    assert_eq!(r.flush_resources(), Ok(one.clone()));
    // `render` phân giải, `flush_resources` báo.
    r.update_texture(a, (0, 0), &img).expect("update");
    frame(&mut r);
    assert_eq!(r.texture_status(a), Ok(TextureStatus::Ready));
    assert_eq!(r.flush_resources(), Ok(one.clone()));
    // Bản blocking cũng để lại một mục.
    r.update_texture_blocking(a, (0, 0), &img).expect("update");
    assert_eq!(r.flush_resources(), Ok(one));
    // Báo cáo chưa lấy của `Ready`, rồi cập nhật hỏng: một mục, trạng thái mới nhất.
    r.update_texture_blocking(a, (0, 0), &img).expect("update");
    arm_fault(FaultPoint::ApplyAfterWrite, Fault::OutOfMemory);
    r.update_texture(a, (0, 0), &img).expect("accepted");
    assert_eq!(r.flush_resources(), Ok(vec![(a, FAILED_MEMORY)]));
}

/// T22 (V15): bản blocking bằng bản thường cộng `flush_resources`: cùng trạng thái, revision, damage, byte và mục báo cáo, với
/// kết quả sạch, hết bộ nhớ, validation, có và không có cập nhật bất đồng bộ đang chờ. Nó chỉ phân giải texture của mình.
#[test]
fn offscreen_blocking_matches_async_plus_flush() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let img = image(4, 4, [3; 4]);
    for fault in [None, Some(Fault::OutOfMemory), Some(Fault::Validation)] {
        for waiting in [false, true] {
            let mut run = |blocking: bool| {
                let texture = ready(&mut r);
                let before = r.gpu.textures.observe(texture);
                if waiting {
                    r.update_texture(texture, (0, 0), &img).expect("update");
                }
                if let Some(fault) = fault {
                    arm_fault(FaultPoint::ApplyAfterWrite, fault);
                }
                let reported = if blocking {
                    let result = r.update_texture_blocking(texture, (0, 0), &img);
                    assert_eq!(result.is_err(), fault.is_some(), "{result:?}");
                    let status = r.texture_status(texture);
                    let flushed = r.flush_resources().expect("alive");
                    assert_eq!(status, Ok(flushed[0].1), "settled inside the call");
                    flushed
                } else {
                    r.update_texture(texture, (0, 0), &img).expect("accepted");
                    r.flush_resources().expect("alive")
                };
                let change = r.gpu.textures.observe(texture).since(before);
                let statuses: Vec<_> = reported
                    .iter()
                    .map(|&(t, status)| (t == texture, status))
                    .collect();
                r.destroy_texture(texture).expect("destroy");
                frame(&mut r);
                (change, statuses)
            };
            let normal = run(false);
            assert_eq!(run(true), normal, "{fault:?}, waiting {waiting}");
        }
    }
    // Lần tạo sạch, và texture khác đứng yên.
    let other = r.create_texture(&img).expect("create");
    let made = r.create_texture_blocking(&img).expect("create");
    assert_eq!(r.texture_status(made), Ok(TextureStatus::Ready));
    assert_eq!(r.texture_status(other), Ok(TextureStatus::Pending));
    r.update_texture_blocking(made, (0, 0), &img)
        .expect("update");
    assert_eq!(r.texture_status(other), Ok(TextureStatus::Pending));
    let mut flushed = r.flush_resources().expect("alive");
    flushed.sort_by_key(|&(t, _)| t != other);
    let clean = TextureStatus::Ready;
    assert_eq!(flushed, [(other, clean), (made, clean)]);
}

/// T23 (V15, I-3): `create_texture_blocking` hỏng không để lại texture, tay cầm hay báo cáo; ô và byte dùng lại được ngay, kể
/// cả khi ngân sách chỉ đủ một texture (lần tạo sau chờ GPU).
#[test]
fn offscreen_blocking_create_failure_frees_the_slot() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let img = image(4, 4, [1; 4]);
    let base = held(&r);
    r.set_budget(ResourceBudget::new(base + 64, 1 << 20));
    for _ in 0..3 {
        arm_fault(FaultPoint::Make, Fault::Validation);
        let failed = r.create_texture_blocking(&img);
        assert!(matches!(failed, Err(Error::Device(_))), "{failed:?}");
        assert_eq!(r.gpu.textures.len(), 0);
        assert_eq!(r.gpu.textures.metadata_len(), (0, 0));
        assert_eq!(held(&r), base + 64, "its bytes wait for the GPU");
    }
    let made = r.create_texture_blocking(&img).expect("the slot is free");
    assert_eq!(held(&r), base + 64);
    let one = vec![(made, TextureStatus::Ready)];
    assert_eq!(r.flush_resources(), Ok(one), "the failures left no report");
}

/// T24 (V15, R1, R2), các hàng của bảng 3.3 cho bản blocking có lỗi và cho lời gọi bị từ chối (B, PC, PV).
#[test]
fn offscreen_blocking_errors_leave_the_listed_state() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let img = image(4, 4, [1; 4]);
    let kind = |e: &Error| match e {
        Error::Budget(_) => "Budget",
        Error::Device(_) => "Device",
        Error::DeviceLost(_) => "DeviceLost",
        other => panic!("{other:?}"),
    };
    // PC: đủ trần thao tác chờ. Từ chối, không đổi gì (R1).
    let full = ready(&mut r);
    for _ in 0..crate::graphics::texture::MAX_OUTSTANDING_OPS {
        r.update_texture(full, (0, 0), &image(1, 1, [255; 4]))
            .expect("update");
    }
    let before = r.gpu.textures.observe(full);
    for blocking in [false, true] {
        let refused = if blocking {
            r.update_texture_blocking(full, (0, 0), &img)
        } else {
            r.update_texture(full, (0, 0), &img)
        };
        assert_eq!(refused.as_ref().map_err(kind), Err("Budget"));
        assert_eq!(r.texture_status(full), Ok(TextureStatus::Pending));
        let change = r.gpu.textures.observe(full).since(before);
        assert_eq!(change, (Some(0), 0, 0, 0, false, 0));
    }
    let one = vec![(full, TextureStatus::Ready)];
    assert_eq!(r.flush_resources(), Ok(one));
    // B: đầy ngân sách, không có byte chờ.
    frame(&mut r);
    r.set_budget(ResourceBudget::new(held(&r), 1 << 20));
    let before = r.gpu.textures.observe(full);
    for blocking in [false, true] {
        let refused = if blocking {
            r.create_texture_blocking(&img)
        } else {
            r.create_texture(&img)
        };
        assert_eq!(refused.as_ref().map_err(kind), Err("Budget"));
        let change = r.gpu.textures.observe(full).since(before);
        assert_eq!(change, (Some(0), 0, 0, 0, false, 0));
        assert_eq!(r.flush_resources(), Ok(vec![]));
    }
    r.set_budget(ResourceBudget::default());
    // PV: cập nhật chờ đã hỏng, lần ghi blocking sạch vẫn báo lỗi đầu tiên (L2).
    let texture = ready(&mut r);
    arm_fault(FaultPoint::ApplyAfterWrite, Fault::Validation);
    r.update_texture(texture, (0, 0), &img).expect("accepted");
    let before = r.gpu.textures.observe(texture);
    let failed = r.update_texture_blocking(texture, (0, 0), &img);
    assert_eq!(failed.as_ref().map_err(kind), Err("Device"));
    let change = r.gpu.textures.observe(texture).since(before);
    assert_eq!(change, (Some(2), 2, 0, 0, false, 0));
    let one = vec![(texture, FAILED_VALIDATION)];
    assert_eq!(r.flush_resources(), Ok(one));
    // R và E với từng loại lỗi tiêm. Mất device ở cuối: bộ vẽ không dùng tiếp được.
    for (fault, error, failed) in [
        (Fault::OutOfMemory, "Budget", FAILED_MEMORY),
        (Fault::Validation, "Device", FAILED_VALIDATION),
        (Fault::DeviceLost, "DeviceLost", FAILED_LOST),
    ] {
        let lost = fault == Fault::DeviceLost;
        let Some(mut e) = renderer() else { return };
        // `full` của bộ vẽ kia chỉ là một tay cầm chết ở đây.
        let before = e.gpu.textures.observe(full);
        arm_fault(FaultPoint::Make, fault);
        let made = e.create_texture_blocking(&img);
        assert_eq!(made.as_ref().map_err(kind), Err(error));
        let change = e.gpu.textures.observe(full).since(before);
        let pending = if lost { 0 } else { 64 };
        assert_eq!(change, (None, 0, 0, pending, lost, 0), "{fault:?}");
        assert_eq!(e.gpu.textures.len(), 0);
        let flushed = e.flush_resources();
        let nothing = if lost { Err("DeviceLost") } else { Ok(&vec![]) };
        assert_eq!(flushed.as_ref().map_err(kind), nothing);
        drop(e);

        let texture = ready(&mut r);
        let before = r.gpu.textures.observe(texture);
        arm_fault(FaultPoint::ApplyAfterWrite, fault);
        let written = r.update_texture_blocking(texture, (0, 0), &img);
        assert_eq!(written.as_ref().map_err(kind), Err(error));
        let status = r.texture_status(texture);
        let after = if lost { Err("DeviceLost") } else { Ok(&failed) };
        assert_eq!(status.as_ref().map_err(kind), after);
        let change = r.gpu.textures.observe(texture).since(before);
        assert_eq!(change, (Some(2), 2, 0, 0, lost, 0), "{fault:?}");
        assert_eq!(r.flush_resources(), Ok(vec![(texture, failed)]));
    }
}

/// T26 (L1, L2): lỗi đã ghi thì giữ nguyên khi mất device sau đó; thao tác sạch thành `DeviceLost`; lỗi của texture là của thao
/// tác hỏng đầu tiên theo thứ tự nhận. Device mất giữa lời gọi bất đồng bộ: lời gọi vẫn `Ok`, chưa ghi nhận.
#[test]
fn offscreen_device_loss_keeps_recorded_failures() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let img = image(4, 4, [1; 4]);
    let quiet = ready(&mut r);
    let mut broken = |fault| {
        arm_fault(FaultPoint::Make, fault);
        r.create_texture(&img).expect("accepted")
    };
    let memory = broken(Fault::OutOfMemory);
    let validation = broken(Fault::Validation);
    let clean = r.create_texture(&img).expect("create");
    // Tạo sạch, rồi cập nhật hỏng: lần tạo được nhận trước nên lỗi của nó thắng.
    let mixed = r.create_texture(&img).expect("create");
    arm_fault(FaultPoint::ApplyAfterWrite, Fault::Validation);
    r.update_texture(mixed, (0, 0), &img).expect("accepted");
    r.simulate_device_lost();
    let all = vec![
        (memory, FAILED_MEMORY),
        (validation, FAILED_VALIDATION),
        (clean, FAILED_LOST),
        (mixed, FAILED_LOST),
    ];
    assert_eq!(r.flush_resources(), Ok(all));
    assert!(matches!(r.flush_resources(), Err(Error::DeviceLost(_))));
    r.destroy_texture(quiet).expect("live");

    for update in [false, true] {
        let Some(mut r) = renderer() else { return };
        let old = ready(&mut r);
        let before = r.gpu.textures.observe(old);
        let texture = if update {
            arm_fault(FaultPoint::ApplyAfterWrite, Fault::DeviceLost);
            r.update_texture(old, (0, 0), &img).expect("accepted");
            old
        } else {
            arm_fault(FaultPoint::Make, Fault::DeviceLost);
            r.create_texture(&img).expect("accepted")
        };
        assert!(matches!(
            r.texture_status(texture),
            Err(Error::DeviceLost(_))
        ));
        let change = r.gpu.textures.observe(old).since(before);
        let (revision, live) = if update { (1, 0) } else { (0, 64) };
        assert_eq!(change, (Some(revision), 1, live, 0, false, 0));
        assert_eq!(r.flush_resources(), Ok(vec![(texture, FAILED_LOST)]));
    }
}

/// T27 (V15, L1), hàng "lần thử vẽ" của LPo: `render` trên device đã mất trả `DeviceLost` nhưng vẫn phân giải; `flush_resources`
/// trả hết báo cáo còn lại, gồm cái đã có trước khi mất, rồi mới `Err`.
#[test]
fn offscreen_flush_after_device_loss() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let img = image(4, 4, [1; 4]);
    let early = r.create_texture_blocking(&img).expect("create");
    frame(&mut r);
    let pending = r.create_texture(&img).expect("create");
    r.simulate_device_lost();
    let before = r.gpu.textures.observe(pending);
    let list = DisplayList::new();
    let drawn = r.render(&list, Size::new(4.0, 4.0), 1.0, Color::BLACK, None);
    assert!(matches!(drawn, Err(Error::DeviceLost(_))), "{drawn:?}");
    let change = r.gpu.textures.observe(pending).since(before);
    assert_eq!(change, (Some(1), -1, 0, 0, true, 0));
    let all = vec![(early, TextureStatus::Ready), (pending, FAILED_LOST)];
    assert_eq!(r.flush_resources(), Ok(all));
    assert!(matches!(r.flush_resources(), Err(Error::DeviceLost(_))));
}

/// T25, phần công khai (L1, L3): cùng câu trả lời như đường cửa sổ, và việc ghi nhận thấy được ở `gpu_bytes_held`: byte của
/// texture đã huỷ chỉ rời đi ở lời gọi tạo hay cập nhật, không ở hàm đọc.
#[test]
fn offscreen_device_loss_is_noted_by_blocking_calls() {
    let _watchdog = crate::gpu::test_watchdog();
    let img = image(4, 4, [1; 4]);
    for create in [true, false] {
        let Some(mut r) = renderer() else { return };
        let base = held(&r);
        let texture = r.create_texture_blocking(&img).expect("create");
        r.destroy_texture(texture).expect("live");
        r.simulate_device_lost();
        let status = r.texture_status(texture);
        assert!(matches!(status, Err(Error::DeviceLost(_))), "{status:?}");
        assert_eq!(held(&r), base + 64, "reading notes nothing");
        let refused = if create {
            r.create_texture_blocking(&img).map(drop)
        } else {
            r.update_texture_blocking(texture, (0, 0), &img)
        };
        assert!(matches!(refused, Err(Error::DeviceLost(_))), "{refused:?}");
        assert_eq!(held(&r), base, "create {create}: noted");
    }
}
