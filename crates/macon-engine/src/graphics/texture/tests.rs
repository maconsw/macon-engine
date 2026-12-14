//! V2, V3 (ADR 0013 mục 7), kiểm kích thước/vùng, và bảng trạng thái/`content_revision` của ADR 0013
//! QĐ-5 trên kho thuần CPU (phần GPU giả bằng `Vec<u8>` ghi lại byte đã tải).

use super::*;
use crate::resource::ResourceBudget;
use crate::resource::ledger::{NoPins, ResourceLedger};
use crate::resource::table::next_renderer_id;

const MAX_DIM: u32 = 8192;

fn image(width: u32, height: u32, texel: [u8; 4]) -> DecodedImage {
    let rgba = texel.repeat((width * height) as usize);
    DecodedImage::from_rgba8(width, height, rgba).expect("image")
}

fn ledger(max_gpu: u64, max_cpu: u64) -> ResourceLedger {
    ResourceLedger::new(next_renderer_id(), ResourceBudget::new(max_gpu, max_cpu))
}

fn textures() -> Textures<Vec<u8>> {
    Textures::new(next_renderer_id(), MAX_DIM)
}

fn upload(bytes: &[u8]) -> Result<Vec<u8>, Error> {
    Ok(bytes.to_vec())
}

fn create(
    t: &mut Textures<Vec<u8>>,
    l: &mut ResourceLedger,
    image: &DecodedImage,
) -> Result<TextureHandle, Error> {
    t.create(l, &NoPins, image, upload)
}

fn write(gpu: &mut Vec<u8>, _region: PixelRegion, bytes: &[u8]) -> Result<(), Error> {
    gpu.clear();
    gpu.extend_from_slice(bytes);
    Ok(())
}

// ---- V2: nhân alpha CPU ----

/// Tham chiếu `f64`: giải mã sRGB, nhân alpha, mã hoá lại, làm tròn.
fn reference(c: u8, a: u8) -> u8 {
    let linear = srgb_to_linear(f64::from(c) / 255.0) * f64::from(a) / 255.0;
    (linear_to_srgb(linear) * 255.0).round() as u8
}

#[test]
fn srgb_round_trip_is_exact_for_every_code() {
    let luts = luts();
    let (decode, encode) = (&luts.decode, &luts.encode);
    for code in 0..=255u8 {
        assert_eq!(
            encode[usize::from(decode[usize::from(code)])],
            code,
            "code {code}"
        );
    }
    assert_eq!((decode[0], decode[255]), (0, 65_535));
}

#[test]
fn opaque_texels_are_unchanged_and_transparent_texels_are_zero() {
    for c in 0..=255u8 {
        let texel = [c, 255 - c, c / 2, 255];
        assert_eq!(premultiply_texel(texel), texel);
        assert_eq!(premultiply_texel([c, 255 - c, c / 2, 0]), [0; 4]);
    }
}

#[test]
fn premultiplied_texels_match_the_f64_reference_within_one_step() {
    for a in 0..=255u8 {
        for c in 0..=255u8 {
            let out = premultiply_texel([c, c, c, a]);
            let expected = reference(c, a);
            assert!(
                out[0].abs_diff(expected) <= 1,
                "c {c} a {a}: {} vs {expected}",
                out[0]
            );
            assert_eq!(out[3], a, "alpha is kept");
            assert_eq!((out[1], out[2]), (out[0], out[0]));
        }
    }
}

#[test]
fn premultiplied_color_never_exceeds_its_straight_value() {
    for a in 0..=255u8 {
        for c in 0..=255u8 {
            assert!(premultiply_texel([c, 0, 0, a])[0] <= c, "c {c} a {a}");
        }
    }
}

#[test]
fn opaque_image_uploads_its_own_bytes_without_scratch() {
    let img = image(3, 2, [10, 20, 30, 255]);
    assert_eq!(scratch_bytes(&img), 0);
    match upload_pixels(&img).expect("upload") {
        UploadPixels::Borrowed(bytes) => assert_eq!(bytes.as_ptr(), img.rgba().as_ptr()),
        UploadPixels::Owned(_) => panic!("opaque image must not be copied"),
    }
}

#[test]
fn translucent_image_uploads_premultiplied_scratch() {
    let mut rgba = [200u8, 100, 50, 255].repeat(4);
    rgba[4..8].copy_from_slice(&[200, 100, 50, 128]);
    let img = DecodedImage::from_rgba8(2, 2, rgba).expect("image");
    assert_eq!(scratch_bytes(&img), 16);
    let pixels = upload_pixels(&img).expect("upload");
    let bytes = pixels.bytes();
    assert!(matches!(pixels, UploadPixels::Owned(_)));
    assert_eq!(&bytes[0..4], &[200, 100, 50, 255]);
    assert_eq!(&bytes[4..8], &premultiply_texel([200, 100, 50, 128]));
}

// ---- Kiểm kích thước và vùng ----

#[test]
fn texture_size_is_checked_per_side_and_in_bytes() {
    assert_eq!(texture_bytes(1, 1, MAX_DIM), Ok(4));
    assert_eq!(
        texture_bytes(MAX_DIM, MAX_DIM, MAX_DIM),
        Ok(u64::from(MAX_DIM) * u64::from(MAX_DIM) * 4)
    );
    for (w, h) in [(0, 1), (1, 0), (MAX_DIM + 1, 1), (1, MAX_DIM + 1)] {
        assert!(
            matches!(texture_bytes(w, h, MAX_DIM), Err(Error::InvalidSize(_))),
            "{w}x{h}"
        );
    }
    // Với giới hạn vô lý, u32 × u32 × 4 tràn u64: `Budget`, không quấn, không panic.
    assert!(matches!(
        texture_bytes(u32::MAX, u32::MAX, u32::MAX),
        Err(Error::Budget(_))
    ));
}

#[test]
fn update_region_must_lie_inside_the_texture() {
    assert_eq!(
        update_region((8, 4), (0, 0), (8, 4)),
        Ok(PixelRegion {
            x: 0,
            y: 0,
            width: 8,
            height: 4
        })
    );
    assert!(
        update_region((8, 4), (5, 1), (3, 3)).is_ok(),
        "touches both far edges"
    );
    for (origin, size) in [
        ((6, 0), (3, 1)),
        ((0, 4), (1, 1)),
        ((u32::MAX, 0), (2, 1)),
        ((0, u32::MAX), (1, 2)),
        ((0, 0), (0, 1)),
        ((0, 0), (1, 0)),
    ] {
        assert!(
            matches!(
                update_region((8, 4), origin, size),
                Err(Error::InvalidSize(_))
            ),
            "{origin:?} {size:?}"
        );
    }
}

// ---- V3: ngân sách đúng biên ----

/// Trạng thái quan sát được của kho và sổ, để khẳng định "không đổi gì".
fn observed(t: &Textures<Vec<u8>>, l: &ResourceLedger) -> impl PartialEq + std::fmt::Debug + use<> {
    (t.len(), t.slot_count(), t.last_revision(), l.snapshot())
}

#[test]
fn gpu_budget_is_exact_and_refusal_changes_nothing() {
    let img = image(4, 4, [1, 2, 3, 255]); // 64 byte, đục.
    let mut l = ledger(64, 0);
    let mut t = textures();
    // +1 byte thiếu: từ chối, kho và sổ không đổi.
    let mut tight = ledger(63, 0);
    let before = observed(&t, &tight);
    assert!(matches!(
        create(&mut t, &mut tight, &img),
        Err(Error::Budget(_))
    ));
    assert_eq!(observed(&t, &tight), before);
    // Bằng ngân sách: được (ảnh đục không cần CPU tạm, nên ngân sách CPU 0 vẫn đủ).
    let handle = create(&mut t, &mut l, &img).expect("exactly the budget");
    assert_eq!(l.reserved(), 64);
    let before = observed(&t, &l);
    assert!(matches!(
        create(&mut t, &mut l, &image(1, 1, [0; 4])),
        Err(Error::Budget(_))
    ));
    assert_eq!(observed(&t, &l), before);
    assert_eq!(t.status(handle), Ok(TextureStatus::Pending));
}

#[test]
fn cpu_scratch_budget_is_exact_and_refusal_changes_nothing() {
    let img = image(4, 4, [1, 2, 3, 128]); // 64 byte, cần 64 byte CPU tạm.
    let mut t = textures();
    let mut tight = ledger(1 << 20, 63);
    let before = observed(&t, &tight);
    assert!(matches!(
        create(&mut t, &mut tight, &img),
        Err(Error::Budget(_))
    ));
    assert_eq!(observed(&t, &tight), before);
    let mut l = ledger(1 << 20, 64);
    let handle = create(&mut t, &mut l, &img).expect("exactly the CPU budget");
    // CPU tạm chỉ sống trong lời gọi.
    assert_eq!(l.snapshot().cpu_reserved, 0);
    // Cập nhật có alpha cũng đặt trước CPU tạm.
    let update = image(4, 4, [9, 9, 9, 1]);
    let mut small = ledger(1 << 20, 63);
    let before = (t.revision(handle), t.status(handle), small.snapshot());
    assert!(matches!(
        t.update(&mut small, &NoPins, handle, (0, 0), &update, write),
        Err(Error::Budget(_))
    ));
    assert_eq!(
        (t.revision(handle), t.status(handle), small.snapshot()),
        before
    );
}

#[test]
fn upload_receives_premultiplied_bytes() {
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures();
    let handle = create(&mut t, &mut l, &image(1, 1, [255, 128, 0, 64])).expect("create");
    assert_eq!(
        t.gpu(handle).expect("live").as_slice(),
        &premultiply_texel([255, 128, 0, 64])
    );
}

// ---- Bảng trạng thái và content_revision (ADR 0013 QĐ-5, ADR 0015 QĐ-13) ----

#[test]
fn cpu_errors_leave_texture_status_and_revision_untouched() {
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures();
    let handle = create(&mut t, &mut l, &image(4, 4, [1; 4])).expect("create");
    let state = |t: &Textures<Vec<u8>>| (t.info(handle), t.revision(handle), t.last_revision());
    let before = state(&t);
    // Vùng ra ngoài.
    let big = image(5, 1, [0; 4]);
    assert!(matches!(
        t.update(&mut l, &NoPins, handle, (0, 0), &big, write),
        Err(Error::InvalidSize(_))
    ));
    // Lỗi của phần GPU đồng bộ.
    assert!(
        t.update(
            &mut l,
            &NoPins,
            handle,
            (0, 0),
            &image(1, 1, [0; 4]),
            |_, _, _| { Err(Error::Device("lost".into())) }
        )
        .is_err()
    );
    // Cạnh vượt giới hạn texture.
    let mut tiny = Textures::<Vec<u8>>::new(next_renderer_id(), 2);
    assert_eq!(tiny.max_dimension(), 2);
    assert!(matches!(
        create(&mut tiny, &mut l, &big),
        Err(Error::InvalidSize(_))
    ));
    assert_eq!(state(&t), before);
    // Tay cầm của kho khác.
    let other = create(&mut tiny, &mut l, &image(1, 1, [0; 4])).expect("create");
    assert!(matches!(t.info(other), Err(Error::InvalidHandle(_))));
    assert!(matches!(
        t.update(&mut l, &NoPins, other, (0, 0), &image(1, 1, [0; 4]), write),
        Err(Error::InvalidHandle(_))
    ));
    assert_eq!(state(&t), before);
    // Lỗi khi tạo phần GPU: không có texture mới, sổ hoàn trả.
    let used = l.used();
    assert!(
        t.create(&mut l, &NoPins, &image(2, 2, [0; 4]), |_| Err(
            Error::Device("x".into())
        ))
        .is_err()
    );
    assert_eq!((t.len(), l.used()), (1, used));
}

#[test]
fn accepted_then_ready_keeps_the_revision_and_reports_once() {
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures();
    let handle = create(&mut t, &mut l, &image(2, 2, [5; 4])).expect("create");
    let created = t.revision(handle).expect("live");
    assert_eq!(t.status(handle), Ok(TextureStatus::Pending));
    assert_eq!((l.reserved(), l.held(ResourceKind::AppTexture)), (16, 0));
    let change = t
        .resolve(handle, TextureOp::Create, Ok(()))
        .expect("one event");
    assert_eq!(
        change,
        StatusChange {
            texture: handle,
            status: TextureStatus::Ready,
            revision: created
        }
    );
    assert_eq!(
        t.revision(handle),
        Ok(created),
        "Ready does not change the revision"
    );
    assert_eq!((l.reserved(), l.held(ResourceKind::AppTexture)), (0, 16));
    assert_eq!(
        t.resolve(handle, TextureOp::Create, Ok(())),
        None,
        "no spurious second event"
    );
    assert_eq!(
        t.resolve(handle, TextureOp::Update, Ok(())),
        None,
        "no update is outstanding"
    );
    assert_eq!(
        t.info(handle),
        Ok(TextureInfo {
            width: 2,
            height: 2,
            bytes: 16,
            status: TextureStatus::Ready
        })
    );
}

#[test]
fn update_bumps_the_revision_when_accepted() {
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures();
    let handle = create(&mut t, &mut l, &image(2, 2, [5; 4])).expect("create");
    t.resolve(handle, TextureOp::Create, Ok(()));
    let ready = t.revision(handle).expect("live");
    let revision = t
        .update(&mut l, &NoPins, handle, (1, 1), &image(1, 1, [7; 4]), write)
        .expect("update");
    assert!(revision > ready);
    assert_eq!(t.revision(handle), Ok(revision));
    assert_eq!(t.status(handle), Ok(TextureStatus::Pending));
    let change = t.resolve(handle, TextureOp::Update, Ok(())).expect("event");
    assert_eq!(
        (change.status, change.revision),
        (TextureStatus::Ready, revision)
    );
}

#[test]
fn failure_bumps_the_revision_and_refunds_the_creation_grant() {
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures();
    let handle = create(&mut t, &mut l, &image(2, 2, [5; 4])).expect("create");
    let created = t.revision(handle).expect("live");
    let change = t
        .resolve(handle, TextureOp::Create, Err(TextureFailure::OutOfMemory))
        .expect("event");
    assert_eq!(
        change.status,
        TextureStatus::Failed(TextureFailure::OutOfMemory)
    );
    assert!(change.revision > created);
    assert_eq!(t.revision(handle), Ok(change.revision));
    assert_eq!(l.used(), 0, "a failed creation never held bytes");
    // Failed là trạng thái cuối: cập nhật bị từ chối, không đổi gì.
    let before = (t.revision(handle), t.status(handle));
    assert!(matches!(
        t.update(&mut l, &NoPins, handle, (0, 0), &image(1, 1, [0; 4]), write),
        Err(Error::InvalidHandle(_))
    ));
    assert_eq!((t.revision(handle), t.status(handle)), before);
    // Vẫn huỷ được để trả slot; huỷ là một lần đổi nội dung nữa.
    let destroyed = t.destroy(&mut l, handle, 0).expect("destroy");
    assert!(destroyed.revision() > change.revision);
    assert_eq!(l.used(), 0);
    assert_eq!(t.len(), 0);
    destroyed
        .release(&mut l)
        .expect("nothing to confirm is still Ok");
    assert_eq!(l.used(), 0);
}

#[test]
fn operations_while_pending_coalesce_into_one_event() {
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures();
    let handle = create(&mut t, &mut l, &image(2, 2, [5; 4])).expect("create");
    let second = t
        .update(&mut l, &NoPins, handle, (0, 0), &image(1, 1, [1; 4]), write)
        .expect("update");
    assert_eq!(
        t.resolve(handle, TextureOp::Create, Ok(())),
        None,
        "first result is merged"
    );
    let change = t
        .resolve(handle, TextureOp::Update, Ok(()))
        .expect("one event for the final result");
    assert_eq!(
        (change.status, change.revision),
        (TextureStatus::Ready, second)
    );
    // Lỗi ở một thao tác trong đợt: cả đợt Failed, một sự kiện.
    t.update(&mut l, &NoPins, handle, (0, 0), &image(1, 1, [2; 4]), write)
        .expect("update");
    t.update(&mut l, &NoPins, handle, (0, 0), &image(1, 1, [3; 4]), write)
        .expect("update");
    assert_eq!(
        t.resolve(handle, TextureOp::Update, Err(TextureFailure::Validation)),
        None
    );
    let change = t
        .resolve(handle, TextureOp::Update, Ok(()))
        .expect("one event");
    assert_eq!(
        change.status,
        TextureStatus::Failed(TextureFailure::Validation)
    );
    // Texture đã được xác nhận trước đó: byte vẫn giữ tới khi huỷ.
    assert_eq!(l.held(ResourceKind::AppTexture), 16);
}

#[test]
fn destroy_works_in_every_state_and_releases_through_the_pending_queue() {
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures();
    // Pending: byte vào khoản chờ (GPU có thể đã cấp), không có sự kiện sau đó.
    let pending = create(&mut t, &mut l, &image(2, 2, [5; 4])).expect("create");
    let revision = t.revision(pending).expect("live");
    let destroyed = t.destroy(&mut l, pending, 3).expect("destroy");
    assert!(destroyed.revision() > revision);
    // Phần GPU trả cho chủ để giữ tới khi chủ thả (H2).
    assert_eq!(destroyed.gpu(), &premultiply_texel([5; 4]).repeat(4));
    assert_eq!((l.reserved(), l.pending_release()), (0, 16));
    assert_eq!(
        t.resolve(pending, TextureOp::Create, Ok(())),
        None,
        "no event after destroy"
    );
    assert!(matches!(
        t.destroy(&mut l, pending, 3),
        Err(Error::InvalidHandle(_))
    ));
    assert!(matches!(t.info(pending), Err(Error::InvalidHandle(_))));
    destroyed.release(&mut l).expect("confirm");
    // Ready.
    let ready = create(&mut t, &mut l, &image(2, 2, [5; 4])).expect("create");
    t.resolve(ready, TextureOp::Create, Ok(()));
    t.destroy(&mut l, ready, 4)
        .expect("destroy")
        .release(&mut l)
        .expect("confirm");
    assert_eq!(
        (l.held(ResourceKind::AppTexture), l.pending_release()),
        (0, 32)
    );
    // Bảo trì sau khi GPU xong trả byte.
    assert_eq!(l.complete_up_to(3), 16);
    assert_eq!(l.complete_up_to(4), 16);
    assert_eq!(l.used(), 0);
}

/// Đối tượng GPU giả: ghi lại lúc bị thả.
struct FakeGpu(std::rc::Rc<std::cell::Cell<bool>>);

impl Drop for FakeGpu {
    fn drop(&mut self) {
        self.0.set(false);
    }
}

/// Codex wp-t1-r2 #1, đường huỷ: chủ còn giữ phần GPU trong `Destroyed` thì GPU xong submit cuối
/// và bảo trì cũng **không** trả byte. Byte chỉ rời sổ sau `Destroyed::release` (thả đối tượng rồi
/// nộp phiếu) và lần bảo trì kế tiếp. Kiểm cho texture `Ready` và `Pending`.
#[test]
fn destroyed_texture_bytes_stay_in_used_while_the_owner_holds_the_gpu_object() {
    use std::cell::Cell;
    use std::rc::Rc;

    for resolve_first in [true, false] {
        let case = if resolve_first { "Ready" } else { "Pending" };
        let mut l = ledger(1 << 20, 1 << 20);
        let mut t = Textures::<FakeGpu>::new(next_renderer_id(), MAX_DIM);
        let alive = Rc::new(Cell::new(true));
        let object = Rc::clone(&alive);
        let handle = t
            .create(&mut l, &NoPins, &image(2, 2, [5; 4]), move |_| {
                Ok(FakeGpu(object))
            })
            .expect("create");
        if resolve_first {
            t.resolve(handle, TextureOp::Create, Ok(()));
        }
        let destroyed = t.destroy(&mut l, handle, 3).expect("destroy");
        // GPU xong mọi submit, bảo trì chạy nhiều lần: đối tượng còn sống ⇒ byte còn trong sổ.
        assert_eq!(l.complete_up_to(3), 0, "{case}: nothing freed");
        assert_eq!(l.complete_up_to(u64::MAX), 0, "{case}: nothing freed");
        assert_eq!(l.maintain(), 0, "{case}");
        assert!(alive.get(), "{case}");
        assert_eq!(
            (l.used(), l.pending_release(), l.snapshot().releasing),
            (16, 16, 16),
            "{case}: the held object is still counted"
        );
        // Thả rồi nộp phiếu: đối tượng chết trước, byte về ở lần bảo trì kế tiếp.
        destroyed.release(&mut l).expect("confirm");
        assert!(!alive.get(), "{case}: release drops the GPU object");
        assert_eq!(
            (l.used(), l.snapshot().releasing),
            (16, 0),
            "{case}: waiting for maintenance"
        );
        assert_eq!(l.maintain(), 16, "{case}");
        assert_eq!(l.used(), 0, "{case}");
    }
}

/// Byte của texture trong sổ (`reserved` của grant tạo + `held`).
fn accounted(l: &ResourceLedger) -> u64 {
    l.reserved() + l.held(ResourceKind::AppTexture)
}

/// Codex wp-t1-r1 #2: tạo và cập nhật cùng `Pending`, kết quả tới theo mọi thứ tự và mọi tổ hợp
/// thành công/lỗi. Sau mỗi bước: byte trong sổ bằng byte của đối tượng GPU còn sống (16 nếu lần tạo
/// chưa lỗi, 0 nếu lỗi); đúng một sự kiện cho kết quả cuối; tạo thành công thì byte giữ tới khi huỷ.
#[test]
fn create_and_update_results_resolve_in_any_order_with_exact_accounting() {
    const BYTES: u64 = 16;
    let outcomes = [Ok(()), Err(TextureFailure::OutOfMemory)];
    let update_outcomes = [Ok(()), Err(TextureFailure::Validation)];
    for order in [
        [TextureOp::Create, TextureOp::Update],
        [TextureOp::Update, TextureOp::Create],
    ] {
        for create_result in outcomes {
            for update_result in update_outcomes {
                let case = format!("{order:?} create {create_result:?} update {update_result:?}");
                let mut l = ledger(1 << 20, 1 << 20);
                let mut t = textures();
                let handle = create(&mut t, &mut l, &image(2, 2, [5; 4])).expect("create");
                let updated = t
                    .update(&mut l, &NoPins, handle, (0, 0), &image(1, 1, [1; 4]), write)
                    .expect("update");
                assert_eq!(t.status(handle), Ok(TextureStatus::Pending), "{case}");
                assert_eq!(accounted(&l), BYTES, "{case}: accepted");
                let mut creation_failed = false;
                let mut events = Vec::new();
                for op in order {
                    let result = match op {
                        TextureOp::Create => create_result,
                        TextureOp::Update => update_result,
                    };
                    events.extend(t.resolve(handle, op, result));
                    if op == TextureOp::Create {
                        creation_failed = create_result.is_err();
                        // Kết quả tạo vào kế toán ngay, không chờ cập nhật.
                        assert_eq!(l.reserved(), 0, "{case}: create settled");
                    }
                    let live = if creation_failed { 0 } else { BYTES };
                    assert_eq!(accounted(&l), live, "{case}: after {op:?}");
                }
                let expected = match (create_result, update_result) {
                    (Err(failure), _) | (Ok(()), Err(failure)) => TextureStatus::Failed(failure),
                    (Ok(()), Ok(())) => TextureStatus::Ready,
                };
                assert_eq!(events.len(), 1, "{case}: one event");
                assert_eq!(events[0].status, expected, "{case}");
                assert_eq!(t.status(handle), Ok(expected), "{case}");
                if expected == TextureStatus::Ready {
                    assert_eq!(events[0].revision, updated, "{case}: Ready keeps it");
                } else {
                    assert!(events[0].revision > updated, "{case}: Failed bumps it");
                }
                for op in [TextureOp::Create, TextureOp::Update] {
                    assert_eq!(t.resolve(handle, op, Ok(())), None, "{case}: settled");
                }
                let live = if create_result.is_ok() { BYTES } else { 0 };
                assert_eq!(l.held(ResourceKind::AppTexture), live, "{case}: held");
                let destroyed = t.destroy(&mut l, handle, 1).expect("destroy");
                assert_eq!(
                    (l.held(ResourceKind::AppTexture), l.pending_release()),
                    (0, live),
                    "{case}: destroy"
                );
                destroyed.release(&mut l).expect("confirm");
                l.complete_up_to(1);
                assert_eq!(l.used(), 0, "{case}: closed");
            }
        }
    }
}

/// Đúng kịch bản của Codex: tạo xong, cập nhật lỗi trong cùng đợt `Pending` ⇒ `Failed` nhưng byte
/// vẫn giữ (đối tượng GPU còn sống tới khi huỷ).
#[test]
fn update_failure_after_a_successful_create_keeps_the_creation_bytes() {
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures();
    let handle = create(&mut t, &mut l, &image(2, 2, [5; 4])).expect("create");
    t.update(&mut l, &NoPins, handle, (0, 0), &image(1, 1, [1; 4]), write)
        .expect("update");
    assert_eq!(t.resolve(handle, TextureOp::Create, Ok(())), None);
    let change = t
        .resolve(handle, TextureOp::Update, Err(TextureFailure::OutOfMemory))
        .expect("event");
    assert_eq!(
        change.status,
        TextureStatus::Failed(TextureFailure::OutOfMemory)
    );
    assert_eq!(
        (l.reserved(), l.held(ResourceKind::AppTexture), l.used()),
        (0, 16, 16)
    );
    let destroyed = t.destroy(&mut l, handle, 0).expect("destroy");
    assert_eq!(l.pending_release(), 16);
    destroyed.release(&mut l).expect("confirm");
    assert_eq!(l.maintain(), 16);
}

/// Codex wp-t1-r1 #3: bộ đếm revision hết ⇒ `Budget` **trước** mọi thao tác GPU, ở cả tạo và cập
/// nhật; texture, nội dung GPU, revision và sổ giữ nguyên.
#[test]
fn exhausted_revision_counter_fails_before_any_gpu_work() {
    use std::cell::Cell;

    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures();
    let handle = create(&mut t, &mut l, &image(2, 2, [5; 4])).expect("create");
    t.resolve(handle, TextureOp::Create, Ok(()));
    t.table.set_last_revision(u64::MAX);
    let state = |t: &Textures<Vec<u8>>, l: &ResourceLedger| {
        (
            t.info(handle),
            t.revision(handle),
            t.gpu(handle).cloned(),
            t.len(),
            t.last_revision(),
            l.snapshot(),
        )
    };
    let before = state(&t, &l);
    let gpu_called = Cell::new(false);
    // Ảnh không đục: cập nhật cần cả CPU tạm.
    let result = t.update(
        &mut l,
        &NoPins,
        handle,
        (0, 0),
        &image(1, 1, [9, 9, 9, 128]),
        |_, _, _| {
            gpu_called.set(true);
            Ok(())
        },
    );
    assert!(matches!(result, Err(Error::Budget(_))), "{result:?}");
    assert!(!gpu_called.get(), "update wrote the GPU before failing");
    assert_eq!(state(&t, &l), before);
    let result = t.create(&mut l, &NoPins, &image(2, 2, [1; 4]), |bytes| {
        gpu_called.set(true);
        upload(bytes)
    });
    assert!(matches!(result, Err(Error::Budget(_))), "{result:?}");
    assert!(
        !gpu_called.get(),
        "create built the GPU texture before failing"
    );
    assert_eq!(state(&t, &l), before);
}

/// Codex wp-t1-r1 #4 (sửa ở r2): texture `Ready` rồi mất device: huỷ trả `Ok`, slot trả lại. Kho
/// vẫn giữ phần GPU tới lúc huỷ nên byte vẫn tính tới khi chủ thả và nộp phiếu (r2 #1); sau đó byte
/// về ngay ở lần bảo trì vì device cũ không còn submit nào để chờ.
#[test]
fn destroy_after_device_loss_is_ok_and_returns_the_slot() {
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures();
    let ready = create(&mut t, &mut l, &image(2, 2, [5; 4])).expect("create");
    t.resolve(ready, TextureOp::Create, Ok(()));
    let id = match t.table.get(ready.0).expect("live").creation {
        Creation::Committed(id) => id,
        _ => panic!("the creation was confirmed"),
    };
    l.touch(id, 9).expect("live");
    assert_eq!(l.held(ResourceKind::AppTexture), 16);
    let revision = t.revision(ready).expect("live");
    assert_eq!(l.device_lost(), 0, "the store still holds the object");
    assert_eq!(l.used(), 16);
    let destroyed = t
        .destroy(&mut l, ready, 9)
        .expect("destroy after device loss");
    assert!(destroyed.revision() > revision);
    assert_eq!(t.len(), 0);
    assert!(matches!(t.info(ready), Err(Error::InvalidHandle(_))));
    assert!(matches!(
        t.destroy(&mut l, ready, 9),
        Err(Error::InvalidHandle(_))
    ));
    assert_eq!(l.maintain(), 0, "the owner still holds the object");
    assert_eq!((l.used(), l.pending_release()), (16, 16));
    destroyed.release(&mut l).expect("confirm");
    // Submit 9 của device đã mất không bao giờ hoàn tất: không chờ nó.
    assert_eq!(l.maintain(), 16);
    assert_eq!(l.used(), 0);
    // Slot được dùng lại; texture `Pending` khi mất device cũng huỷ được.
    let pending = create(&mut t, &mut l, &image(2, 2, [5; 4])).expect("create");
    assert_eq!(t.slot_count(), 1);
    l.device_lost();
    let destroyed = t
        .destroy(&mut l, pending, 6)
        .expect("destroy a pending texture after device loss");
    assert_eq!((l.used(), l.reserved(), l.pending_release()), (16, 0, 16));
    destroyed.release(&mut l).expect("confirm");
    assert_eq!(l.maintain(), 16);
    let s = l.snapshot();
    assert_eq!((s.used, s.open_grants, t.len()), (0, 0, 0));
}

/// Codex wp-t1-r2 #2: chính sách cạn revision. Sát cạn (`MAX - 1`): tạo và cập nhật còn được (lấy
/// giá trị bão hoà). Tại cạn: tạo và cập nhật bị từ chối trước mọi thao tác GPU (test
/// `exhausted_revision_counter_fails_before_any_gpu_work`), nhưng sự kiện `Failed` vẫn phát và huỷ
/// vẫn thu hồi, với revision bão hoà.
#[test]
fn revision_saturation_never_blocks_failure_events_or_destroy() {
    use crate::resource::table::SATURATED_REVISION;

    // Sát cạn, tạo: lấy revision cuối cùng.
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures();
    t.table.set_last_revision(SATURATED_REVISION - 1);
    let created = create(&mut t, &mut l, &image(2, 2, [5; 4])).expect("create near exhaustion");
    assert_eq!(t.revision(created), Ok(SATURATED_REVISION));
    // Tại cạn: lần tạo lỗi trên GPU vẫn phát `Failed` (không mất sự kiện, trạng thái đổi).
    let change = t
        .resolve(created, TextureOp::Create, Err(TextureFailure::OutOfMemory))
        .expect("Failed is still reported");
    assert_eq!(
        change,
        StatusChange {
            texture: created,
            status: TextureStatus::Failed(TextureFailure::OutOfMemory),
            revision: SATURATED_REVISION,
        }
    );
    assert_eq!(
        t.status(created),
        Ok(TextureStatus::Failed(TextureFailure::OutOfMemory))
    );
    // Tại cạn: huỷ vẫn thu hồi slot.
    let destroyed = t
        .destroy(&mut l, created, 0)
        .expect("destroy at exhaustion");
    assert_eq!(destroyed.revision(), SATURATED_REVISION);
    destroyed.release(&mut l).expect("confirm");
    assert_eq!((t.len(), l.used()), (0, 0));

    // Sát cạn, cập nhật; rồi tại cạn: cập nhật lỗi trên GPU vẫn phát `Failed`, huỷ vẫn trả byte.
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures();
    let handle = create(&mut t, &mut l, &image(2, 2, [5; 4])).expect("create");
    t.resolve(handle, TextureOp::Create, Ok(()));
    t.table.set_last_revision(SATURATED_REVISION - 1);
    let updated = t
        .update(&mut l, &NoPins, handle, (0, 0), &image(1, 1, [1; 4]), write)
        .expect("update near exhaustion");
    assert_eq!(updated, SATURATED_REVISION);
    assert!(matches!(
        t.update(&mut l, &NoPins, handle, (0, 0), &image(1, 1, [2; 4]), write),
        Err(Error::Budget(_))
    ));
    let change = t
        .resolve(handle, TextureOp::Update, Err(TextureFailure::Validation))
        .expect("Failed is still reported");
    assert_eq!(
        (change.status, change.revision),
        (
            TextureStatus::Failed(TextureFailure::Validation),
            SATURATED_REVISION
        )
    );
    assert_eq!(l.held(ResourceKind::AppTexture), 16);
    let destroyed = t.destroy(&mut l, handle, 1).expect("destroy at exhaustion");
    assert_eq!(destroyed.revision(), SATURATED_REVISION);
    destroyed.release(&mut l).expect("confirm");
    l.complete_up_to(1);
    assert_eq!((t.len(), l.used()), (0, 0));

    // Tại cạn, texture `Ready` vẫn huỷ được.
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures();
    let ready = create(&mut t, &mut l, &image(2, 2, [5; 4])).expect("create");
    t.resolve(ready, TextureOp::Create, Ok(()));
    t.table.set_last_revision(SATURATED_REVISION);
    let destroyed = t.destroy(&mut l, ready, 0).expect("destroy at exhaustion");
    assert_eq!(destroyed.revision(), SATURATED_REVISION);
    destroyed.release(&mut l).expect("confirm");
    assert_eq!(l.maintain(), 16);
    assert_eq!((t.len(), l.used()), (0, 0));
}

#[test]
fn a_thousand_create_destroy_cycles_do_not_leak() {
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures();
    for cycle in 1..=1_000u64 {
        let handle =
            create(&mut t, &mut l, &image(8, 8, [1, 2, 3, (cycle % 256) as u8])).expect("create");
        if cycle % 3 != 0 {
            t.resolve(handle, TextureOp::Create, Ok(()));
        }
        t.destroy(&mut l, handle, cycle)
            .expect("destroy")
            .release(&mut l)
            .expect("confirm");
        if cycle % 10 == 0 {
            l.complete_up_to(cycle);
        }
    }
    l.complete_up_to(1_000);
    let s = l.snapshot();
    assert_eq!(
        (s.used, s.cpu_reserved, s.live, s.open_grants),
        (0, 0, 0, 0)
    );
    assert_eq!(t.len(), 0);
    assert!(t.slot_count() <= 1, "slots are reused");
}

#[test]
fn texture_handle_is_plain_data() {
    fn assert_plain<T: Send + Sync + Copy + 'static>() {}
    assert_plain::<TextureHandle>();
    assert_plain::<TextureStatus>();
    assert_plain::<TextureInfo>();
    assert_plain::<PixelRegion>();
}

/// Số đo cho `changes/WP-T1.md` (không phải cổng CI): sai số thật của nhân alpha so tham chiếu
/// `f64` trên mọi cặp `(c, a)`, và thời gian nhân alpha một ảnh 1024² không đục.
/// Chạy: `cargo test --release -p macon-engine --lib premultiply_report -- --ignored --nocapture`.
#[test]
#[ignore = "đo, chạy tay"]
fn premultiply_report() {
    use crate::time::{Clock, SystemClock};

    let mut off_by_one = 0u32;
    let mut worst = 0u8;
    for a in 0..=255u8 {
        for c in 0..=255u8 {
            let diff = premultiply_texel([c, 0, 0, a])[0].abs_diff(reference(c, a));
            worst = worst.max(diff);
            off_by_one += u32::from(diff == 1);
        }
    }
    println!(
        "premultiply_report: worst {worst}/255, {off_by_one} of 65536 (c, a) pairs off by one"
    );

    let img = image(1024, 1024, [200, 120, 40, 128]);
    let _ = upload_pixels(&img).expect("warm up the tables");
    let mut runs = Vec::new();
    for _ in 0..21 {
        let start = SystemClock.now();
        let pixels = upload_pixels(&img).expect("upload");
        std::hint::black_box(pixels.bytes());
        runs.push(SystemClock.now() - start);
    }
    runs.sort();
    println!(
        "premultiply_report: 1024x1024 translucent, 21 runs: p50 {:.3} ms, max {:.3} ms",
        runs[10].as_secs_f64() * 1e3,
        runs[20].as_secs_f64() * 1e3
    );
}
