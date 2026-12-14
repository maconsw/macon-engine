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
    ResourceLedger::new(ResourceBudget::new(max_gpu, max_cpu))
}

fn textures(l: &ResourceLedger) -> Textures<Vec<u8>> {
    Textures::new(next_renderer_id(), MAX_DIM, l)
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

/// Giai đoạn 1 của `update` không có việc gì có thể lỗi.
fn prepare_ok(_region: PixelRegion, _bytes: &[u8]) -> Result<(), Error> {
    Ok(())
}

/// Giai đoạn 2 của `update`: phần GPU giả ghi lại byte đã tải.
fn write(gpu: &mut Vec<u8>, _region: PixelRegion, bytes: &[u8], (): ()) {
    gpu.clear();
    gpu.extend_from_slice(bytes);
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
    // +1 byte thiếu: từ chối, kho và sổ không đổi.
    let mut tight = ledger(63, 0);
    let mut t = textures(&tight);
    let before = observed(&t, &tight);
    assert!(matches!(
        create(&mut t, &mut tight, &img),
        Err(Error::Budget(_))
    ));
    assert_eq!(observed(&t, &tight), before);
    // Bằng ngân sách: được (ảnh đục không cần CPU tạm, nên ngân sách CPU 0 vẫn đủ).
    let mut l = ledger(64, 0);
    let mut t = textures(&l);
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

/// Codex wp-t1-r5 #2: `create` bị từ chối **sau khi** thang đã đuổi cache (ADR 0015 L2d (1), L2e).
/// Bảng texture và revision nguyên vẹn; sổ không có grant hay reservation mới, `used` không tăng,
/// nhưng mục cache đã bị đuổi (byte sang `pending_release`, hạn mức mềm trả) và không được hoàn
/// tác. Chủ thả mục bị đuổi, nộp phiếu, lời thử lại được cấp.
#[test]
fn creation_refused_after_eviction_keeps_the_table_and_reports_the_eviction() {
    use crate::memory::{CacheDesc, CacheKind, CacheLink, MemoryLedger};
    use crate::resource::ledger::{EngineCache, EvictionStep, ReserveRequest, Retention};
    let mem = MemoryLedger::new();
    let link = CacheLink::register(
        &mem,
        CacheDesc::new("macon.test_layer", CacheKind::GpuLayer),
    )
    .expect("register");
    let cache = EngineCache::new(link);
    let held_of_cache = || {
        mem.memory_stats()
            .cache("macon.test_layer", 0)
            .expect("cache")
            .held
    };
    let mut l = ledger(100, 0);
    let layer = l
        .try_reserve(
            // Giữ `cache`: bản cuối của liên kết bị thả thì cache bị huỷ đăng ký.
            ReserveRequest::new(
                ResourceKind::LayerCache,
                Retention::Retained(cache.clone()),
                40,
            ),
            &NoPins,
        )
        .expect("fits")
        .object_created()
        .commit();
    let mut t = textures(&l);
    let img = image(4, 4, [1, 2, 3, 255]); // 64 byte: 40 + 64 > 100.
    let (texture_before, ledger_before) =
        ((t.len(), t.slot_count(), t.last_revision()), l.snapshot());
    assert!(matches!(
        create(&mut t, &mut l, &img),
        Err(Error::Budget(_))
    ));
    assert_eq!(
        (t.len(), t.slot_count(), t.last_revision()),
        texture_before,
        "the texture table and the revision are untouched"
    );
    let after = l.snapshot();
    assert_eq!(
        (after.reserved, after.cpu_reserved, after.open_grants),
        (0, 0, 0),
        "L2a: no grant and no reservation"
    );
    assert_eq!(after.used, ledger_before.used, "L2e: used does not grow");
    assert_eq!(
        (
            after.held[ResourceKind::LayerCache.index()],
            after.pending_release
        ),
        (0, 40),
        "L2d (1): the cache entry was evicted and is not restored"
    );
    assert_eq!(after.evictions, 1);
    assert_eq!(held_of_cache(), 0, "the soft quota is returned on eviction");
    let evicted = l.take_evictions();
    assert_eq!(
        evicted.iter().map(|e| (e.id(), e.step)).collect::<Vec<_>>(),
        vec![(layer, EvictionStep::LayerCache)]
    );
    for eviction in evicted {
        l.confirm_released(eviction.ticket).expect("releasing");
    }
    create(&mut t, &mut l, &img).expect("the retry fits once the owner confirmed");
}

/// Codex wp-t1-r5 #3: bộ đếm cập nhật chờ (`u32`) đã đầy ⇒ `update` trả `Budget` **trước** `make`
/// (phần GPU không bị ghi, revision không tăng, sổ không đổi), không quấn về 0, không panic. Một kết
/// quả cập nhật trả lại chỗ.
#[test]
fn update_counter_at_its_limit_is_refused_before_make() {
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures(&l);
    let handle = create(&mut t, &mut l, &image(2, 2, [1, 2, 3, 255])).expect("create");
    t.table.get_mut(handle.0).expect("live").updates = u32::MAX - 1;
    t.update(
        &mut l,
        &NoPins,
        handle,
        (0, 0),
        &image(1, 1, [4, 5, 6, 255]),
        prepare_ok,
        write,
    )
    .expect("the last free count");
    assert_eq!(t.table.get(handle.0).expect("live").updates, u32::MAX);
    let state = |t: &Textures<Vec<u8>>, l: &ResourceLedger| {
        (
            t.revision(handle),
            t.status(handle),
            t.last_revision(),
            t.gpu(handle).cloned(),
            t.table.get(handle.0).map(|e| e.updates),
            l.snapshot(),
        )
    };
    let before = state(&t, &l);
    let mut called = false;
    let refused = t.update(
        &mut l,
        &NoPins,
        handle,
        (0, 0),
        &image(1, 1, [7, 8, 9, 3]),
        |_, _| {
            called = true;
            Ok(())
        },
        write,
    );
    assert!(matches!(refused, Err(Error::Budget(_))), "{refused:?}");
    assert!(!called, "prepare is not called when the counter is full");
    assert_eq!(state(&t, &l), before);
    assert_eq!(t.resolve(handle, TextureOp::Update, Ok(())), None);
    t.update(
        &mut l,
        &NoPins,
        handle,
        (0, 0),
        &image(1, 1, [7, 8, 9, 255]),
        prepare_ok,
        write,
    )
    .expect("a result freed one count");
}

#[test]
fn cpu_scratch_budget_is_exact_and_refusal_changes_nothing() {
    let img = image(4, 4, [1, 2, 3, 128]); // 64 byte, cần 64 byte CPU tạm.
    let mut tight = ledger(1 << 20, 63);
    let mut t = textures(&tight);
    let before = observed(&t, &tight);
    assert!(matches!(
        create(&mut t, &mut tight, &img),
        Err(Error::Budget(_))
    ));
    assert_eq!(observed(&t, &tight), before);
    let mut l = ledger(1 << 20, 64);
    let mut t = textures(&l);
    let handle = create(&mut t, &mut l, &img).expect("exactly the CPU budget");
    // CPU tạm chỉ sống trong lời gọi.
    assert_eq!(l.snapshot().cpu_reserved, 0);
    // Cập nhật có alpha cũng đặt trước CPU tạm: 1 byte đang bị giữ, còn 63 < 64.
    let _one = l
        .try_reserve(
            ReserveRequest::new(ResourceKind::EffectTransient, Retention::Frame, 0)
                .with_cpu_scratch(1),
            &NoPins,
        )
        .expect("one byte");
    let update = image(4, 4, [9, 9, 9, 1]);
    let before = (t.revision(handle), t.status(handle), l.snapshot());
    assert!(matches!(
        t.update(&mut l, &NoPins, handle, (0, 0), &update, prepare_ok, write),
        Err(Error::Budget(_))
    ));
    assert_eq!((t.revision(handle), t.status(handle), l.snapshot()), before);
}

#[test]
fn upload_receives_premultiplied_bytes() {
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures(&l);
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
    let mut t = textures(&l);
    let handle = create(&mut t, &mut l, &image(4, 4, [1; 4])).expect("create");
    let state = |t: &Textures<Vec<u8>>| (t.info(handle), t.revision(handle), t.last_revision());
    let before = state(&t);
    // Vùng ra ngoài.
    let big = image(5, 1, [0; 4]);
    assert!(matches!(
        t.update(&mut l, &NoPins, handle, (0, 0), &big, prepare_ok, write),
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
            |_, _| -> Result<(), Error> { Err(Error::Device("lost".into())) },
            write,
        )
        .is_err()
    );
    // Cạnh vượt giới hạn texture.
    let mut tiny = Textures::<Vec<u8>>::new(next_renderer_id(), 2, &l);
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
        t.update(
            &mut l,
            &NoPins,
            other,
            (0, 0),
            &image(1, 1, [0; 4]),
            prepare_ok,
            write
        ),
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
    let mut t = textures(&l);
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
    let mut t = textures(&l);
    let handle = create(&mut t, &mut l, &image(2, 2, [5; 4])).expect("create");
    t.resolve(handle, TextureOp::Create, Ok(()));
    let at_ready = t.revision(handle).expect("live");
    let revision = t
        .update(
            &mut l,
            &NoPins,
            handle,
            (1, 1),
            &image(1, 1, [7; 4]),
            prepare_ok,
            write,
        )
        .expect("update");
    assert!(revision > at_ready);
    assert_eq!(t.revision(handle), Ok(revision));
    assert_eq!(t.status(handle), Ok(TextureStatus::Pending));
    let change = t.resolve(handle, TextureOp::Update, Ok(())).expect("event");
    assert_eq!(
        (change.status, change.revision),
        (TextureStatus::Ready, revision)
    );
}

/// Lỗi tạo: revision +1, trạng thái `Failed` là cuối; byte vẫn giữ (kho còn giữ đối tượng GPU, Codex
/// wp-t1-r4 #1) tới khi huỷ, thả và bảo trì.
#[test]
fn failure_bumps_the_revision_and_keeps_the_creation_bytes() {
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures(&l);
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
    assert_eq!(
        (l.used(), l.held(ResourceKind::AppTexture), l.reserved()),
        (16, 16, 0),
        "the store still holds the object of the failed creation"
    );
    // Failed là trạng thái cuối: cập nhật bị từ chối, không đổi gì.
    let before = (t.revision(handle), t.status(handle));
    assert!(matches!(
        t.update(
            &mut l,
            &NoPins,
            handle,
            (0, 0),
            &image(1, 1, [0; 4]),
            prepare_ok,
            write
        ),
        Err(Error::InvalidHandle(_))
    ));
    assert_eq!((t.revision(handle), t.status(handle)), before);
    // Vẫn huỷ được để trả slot; huỷ là một lần đổi nội dung nữa.
    let destroyed = t.destroy(&mut l, handle, 0).expect("destroy");
    assert!(destroyed.revision() > change.revision);
    assert_eq!((l.used(), l.snapshot().releasing), (16, 16));
    assert_eq!(t.len(), 0);
    destroyed.release(&mut l).expect("confirm");
    assert_eq!(l.maintain(), 16);
    assert_eq!(l.used(), 0);
}

#[test]
fn operations_while_pending_coalesce_into_one_event() {
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures(&l);
    let handle = create(&mut t, &mut l, &image(2, 2, [5; 4])).expect("create");
    let second = t
        .update(
            &mut l,
            &NoPins,
            handle,
            (0, 0),
            &image(1, 1, [1; 4]),
            prepare_ok,
            write,
        )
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
    t.update(
        &mut l,
        &NoPins,
        handle,
        (0, 0),
        &image(1, 1, [2; 4]),
        prepare_ok,
        write,
    )
    .expect("update");
    t.update(
        &mut l,
        &NoPins,
        handle,
        (0, 0),
        &image(1, 1, [3; 4]),
        prepare_ok,
        write,
    )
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
    let mut t = textures(&l);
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
    assert_eq!(l.complete_up_to(0, 3), 16);
    assert_eq!(l.complete_up_to(0, 4), 16);
    assert_eq!(l.used(), 0);
}

/// Đối tượng GPU giả: ghi lại lúc bị thả.
#[derive(Debug)]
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
        let mut t = Textures::<FakeGpu>::new(next_renderer_id(), MAX_DIM, &l);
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
        assert_eq!(l.complete_up_to(0, 3), 0, "{case}: nothing freed");
        assert_eq!(l.complete_up_to(0, u64::MAX), 0, "{case}: nothing freed");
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
/// thành công/lỗi (lỗi tạo: OOM, validation, mất device). Sau mỗi bước: byte trong sổ bằng byte của
/// đối tượng GPU kho còn giữ (luôn 16: kể cả khi lần tạo lỗi, Codex wp-t1-r4 #1); đúng một sự kiện
/// cho kết quả cuối; byte giữ tới khi huỷ.
#[test]
fn create_and_update_results_resolve_in_any_order_with_exact_accounting() {
    const BYTES: u64 = 16;
    let outcomes = [
        Ok(()),
        Err(TextureFailure::OutOfMemory),
        Err(TextureFailure::Validation),
        Err(TextureFailure::DeviceLost),
    ];
    let update_outcomes = [Ok(()), Err(TextureFailure::Validation)];
    for order in [
        [TextureOp::Create, TextureOp::Update],
        [TextureOp::Update, TextureOp::Create],
    ] {
        for create_result in outcomes {
            for update_result in update_outcomes {
                let case = format!("{order:?} create {create_result:?} update {update_result:?}");
                let mut l = ledger(1 << 20, 1 << 20);
                let mut t = textures(&l);
                let handle = create(&mut t, &mut l, &image(2, 2, [5; 4])).expect("create");
                let updated = t
                    .update(
                        &mut l,
                        &NoPins,
                        handle,
                        (0, 0),
                        &image(1, 1, [1; 4]),
                        prepare_ok,
                        write,
                    )
                    .expect("update");
                assert_eq!(t.status(handle), Ok(TextureStatus::Pending), "{case}");
                assert_eq!(accounted(&l), BYTES, "{case}: accepted");
                let mut events = Vec::new();
                for op in order {
                    let result = match op {
                        TextureOp::Create => create_result,
                        TextureOp::Update => update_result,
                    };
                    events.extend(t.resolve(handle, op, result));
                    if op == TextureOp::Create {
                        // Kết quả tạo vào kế toán ngay, không chờ cập nhật.
                        assert_eq!(l.reserved(), 0, "{case}: create settled");
                    }
                    assert_eq!(accounted(&l), BYTES, "{case}: after {op:?}");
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
                assert_eq!(l.held(ResourceKind::AppTexture), BYTES, "{case}: held");
                let destroyed = t.destroy(&mut l, handle, 1).expect("destroy");
                assert_eq!(
                    (l.held(ResourceKind::AppTexture), l.pending_release()),
                    (0, BYTES),
                    "{case}: destroy"
                );
                destroyed.release(&mut l).expect("confirm");
                l.complete_up_to(0, 1);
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
    let mut t = textures(&l);
    let handle = create(&mut t, &mut l, &image(2, 2, [5; 4])).expect("create");
    t.update(
        &mut l,
        &NoPins,
        handle,
        (0, 0),
        &image(1, 1, [1; 4]),
        prepare_ok,
        write,
    )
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
    let mut t = textures(&l);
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
        |_, _| {
            gpu_called.set(true);
            Ok(())
        },
        |_, _, _, ()| gpu_called.set(true),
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
    let mut t = textures(&l);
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
    let mut t = textures(&l);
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
    assert_eq!(
        l.maintain(),
        16,
        "the failed creation kept its bytes until released"
    );
    assert_eq!((t.len(), l.used()), (0, 0));

    // Sát cạn, cập nhật; rồi tại cạn: cập nhật lỗi trên GPU vẫn phát `Failed`, huỷ vẫn trả byte.
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures(&l);
    let handle = create(&mut t, &mut l, &image(2, 2, [5; 4])).expect("create");
    t.resolve(handle, TextureOp::Create, Ok(()));
    t.table.set_last_revision(SATURATED_REVISION - 1);
    let updated = t
        .update(
            &mut l,
            &NoPins,
            handle,
            (0, 0),
            &image(1, 1, [1; 4]),
            prepare_ok,
            write,
        )
        .expect("update near exhaustion");
    assert_eq!(updated, SATURATED_REVISION);
    assert!(matches!(
        t.update(
            &mut l,
            &NoPins,
            handle,
            (0, 0),
            &image(1, 1, [2; 4]),
            prepare_ok,
            write
        ),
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
    l.complete_up_to(0, 1);
    assert_eq!((t.len(), l.used()), (0, 0));

    // Tại cạn, texture `Ready` vẫn huỷ được.
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures(&l);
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
    let mut t = textures(&l);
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
            l.complete_up_to(0, cycle);
        }
    }
    l.complete_up_to(0, 1_000);
    let s = l.snapshot();
    assert_eq!(
        (s.used, s.cpu_reserved, s.live, s.open_grants),
        (0, 0, 0, 0)
    );
    assert_eq!(t.len(), 0);
    assert!(t.slot_count() <= 1, "slots are reused");
}

/// Codex wp-t1-r3 #1, đúng kịch bản: bảng của sổ đầy khi kết quả tạo tới (và khi huỷ texture còn
/// `Pending`). Trước r3, `commit` lỗi và hoàn trả byte trong khi kho vẫn giữ phần GPU. Từ r3, ô của
/// sổ được dành cùng grant nên commit và release không thể lỗi; byte ở lại `used` tới khi chủ thả.
#[test]
fn creation_result_commits_even_when_the_ledger_table_is_full() {
    use std::cell::Cell;
    use std::rc::Rc;

    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = Textures::<FakeGpu>::new(next_renderer_id(), MAX_DIM, &l);
    let make = |alive: &Rc<Cell<bool>>| {
        let object = Rc::clone(alive);
        move |_: &[u8]| Ok(FakeGpu(object))
    };
    let (first, second) = (Rc::new(Cell::new(true)), Rc::new(Cell::new(true)));
    let ready = t
        .create(&mut l, &NoPins, &image(2, 2, [5; 4]), make(&first))
        .expect("create");
    let pending = t
        .create(&mut l, &NoPins, &image(2, 2, [5; 4]), make(&second))
        .expect("create");
    // Bảng của sổ không dành thêm được ô nào: tạo mới bị từ chối trước mọi thao tác GPU.
    l.set_max_entries(0);
    let called = Cell::new(false);
    let before = (t.len(), t.slot_count(), l.snapshot());
    let refused = t.create(&mut l, &NoPins, &image(1, 1, [0; 4]), |_| {
        called.set(true);
        Ok(FakeGpu(Rc::new(Cell::new(true))))
    });
    assert!(matches!(refused, Err(Error::Budget(_))));
    assert!(!called.get(), "no GPU work for a full table");
    assert_eq!((t.len(), t.slot_count(), l.snapshot()), before);
    // Kết quả tạo tới khi bảng đầy: commit không thể lỗi, byte giữ, đối tượng sống.
    let change = t.resolve(ready, TextureOp::Create, Ok(())).expect("event");
    assert_eq!(change.status, TextureStatus::Ready);
    assert!(first.get());
    assert_eq!(
        (l.used(), l.held(ResourceKind::AppTexture), l.reserved()),
        (32, 16, 16)
    );
    // Huỷ texture còn `Pending` khi bảng đầy: release không thể lỗi, byte sang Releasing.
    let destroyed = t.destroy(&mut l, pending, 1).expect("destroy");
    assert_eq!((l.used(), l.snapshot().releasing), (32, 16));
    destroyed.release(&mut l).expect("confirm");
    assert!(!second.get());
    t.destroy(&mut l, ready, 1)
        .expect("destroy")
        .release(&mut l)
        .expect("confirm");
    assert!(!first.get());
    assert_eq!(l.complete_up_to(0, 1), 32);
    assert_eq!(l.used(), 0);
}

/// Bảng texture đầy và bảng của sổ đầy: từ chối trước mọi thao tác GPU, không đổi gì (ô dành được
/// trả, số ô không tăng). Lỗi của `make` cũng trả cả hai ô.
#[test]
fn full_tables_and_make_failures_change_nothing() {
    use std::cell::Cell;

    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures(&l);
    let _first = create(&mut t, &mut l, &image(1, 1, [1; 4])).expect("create");
    let called = Cell::new(false);
    let attempt = |t: &mut Textures<Vec<u8>>, l: &mut ResourceLedger| {
        let before = observed(t, l);
        let result = t.create(l, &NoPins, &image(1, 1, [1, 2, 3, 4]), |bytes| {
            called.set(true);
            upload(bytes)
        });
        assert!(matches!(result, Err(Error::Budget(_))), "{result:?}");
        assert_eq!(observed(t, l), before);
    };
    t.table.set_max_occupied(1);
    attempt(&mut t, &mut l);
    t.table.set_max_occupied(usize::MAX);
    l.set_max_entries(1); // Grant của texture đầu chiếm ô duy nhất.
    attempt(&mut t, &mut l);
    assert!(!called.get(), "no GPU work for a full table");
    l.set_max_entries(usize::MAX);
    let before = observed(&t, &l);
    assert!(
        t.create(&mut l, &NoPins, &image(2, 2, [0; 4]), |_| Err(
            Error::Device("x".into())
        ))
        .is_err()
    );
    assert_eq!(observed(&t, &l), before, "make failure returns both slots");
}

/// Codex wp-t1-r3 #4, phía kho: huỷ và thả với nhầm sổ bị kiểm trước khi đổi gì; texture, phần GPU
/// và phiếu còn nguyên, làm lại với sổ đúng được.
#[test]
fn destroy_and_release_with_the_wrong_ledger_stay_recoverable() {
    use std::cell::Cell;
    use std::rc::Rc;

    let mut l = ledger(1 << 20, 1 << 20);
    let mut other = ledger(1 << 20, 1 << 20);
    let mut t = Textures::<FakeGpu>::new(next_renderer_id(), MAX_DIM, &l);
    let alive = Rc::new(Cell::new(true));
    let object = Rc::clone(&alive);
    let handle = t
        .create(&mut l, &NoPins, &image(2, 2, [5; 4]), move |_| {
            Ok(FakeGpu(object))
        })
        .expect("create");
    t.resolve(handle, TextureOp::Create, Ok(()));
    let before = (l.snapshot(), other.snapshot(), t.len());
    assert!(matches!(
        t.destroy(&mut other, handle, 2),
        Err(Error::InvalidHandle(_))
    ));
    assert_eq!((l.snapshot(), other.snapshot(), t.len()), before);
    assert_eq!(t.status(handle), Ok(TextureStatus::Ready));
    let destroyed = t.destroy(&mut l, handle, 2).expect("destroy");
    let destroyed = match destroyed.release(&mut other) {
        Err(Rejected {
            error: Error::InvalidHandle(_),
            value,
        }) => value,
        other => panic!("another ledger accepted the texture: {other:?}"),
    };
    assert!(alive.get(), "the GPU object is still held");
    assert_eq!((l.snapshot().releasing, other.used()), (16, 0));
    destroyed.release(&mut l).expect("the right ledger");
    assert!(!alive.get());
    assert_eq!(l.complete_up_to(0, 2), 16);
}

/// Codex wp-t1-r4 #1: lần tạo đã gọi `make` (đối tượng GPU nằm trong kho) rồi GPU báo lỗi. Mất
/// device không chứng minh GPU chưa cấp bộ nhớ, và kho vẫn giữ đối tượng: byte phải ở lại `used` tới
/// khi chủ huỷ, thả đối tượng và nộp phiếu, với **mọi** loại lỗi tạo, dù mất device được báo trước
/// hay sau kết quả tạo.
#[test]
fn every_creation_failure_keeps_the_bytes_until_the_owner_drops_the_object() {
    use std::cell::Cell;
    use std::rc::Rc;

    for failure in [
        TextureFailure::DeviceLost,
        TextureFailure::OutOfMemory,
        TextureFailure::Validation,
    ] {
        for device_lost_first in [false, true] {
            let case = format!("{failure:?}, device lost first: {device_lost_first}");
            let mut l = ledger(1 << 20, 1 << 20);
            let mut t = Textures::<FakeGpu>::new(next_renderer_id(), MAX_DIM, &l);
            let alive = Rc::new(Cell::new(true));
            let object = Rc::clone(&alive);
            let handle = t
                .create(&mut l, &NoPins, &image(2, 2, [5; 4]), move |_| {
                    Ok(FakeGpu(object))
                })
                .expect("create");
            if device_lost_first {
                l.device_lost();
            }
            let change = t
                .resolve(handle, TextureOp::Create, Err(failure))
                .expect("event");
            assert_eq!(change.status, TextureStatus::Failed(failure), "{case}");
            assert!(alive.get(), "{case}: the store still holds the object");
            l.device_lost();
            l.complete_up_to(l.epoch(), u64::MAX);
            assert_eq!(l.maintain(), 0, "{case}");
            assert_eq!(l.used(), 16, "{case}: the held object is counted");
            let destroyed = t.destroy(&mut l, handle, 1).expect("destroy");
            assert_eq!(l.maintain(), 0, "{case}");
            assert_eq!(l.used(), 16, "{case}: the owner still holds the object");
            destroyed.release(&mut l).expect("release");
            assert!(!alive.get(), "{case}");
            l.maintain();
            let s = l.snapshot();
            assert_eq!((s.used, s.open_grants, s.live), (0, 0, 0), "{case}: closed");
        }
    }
}

/// Codex wp-t1-r4 #4: `make` panic và bên gọi bắt unwind. Ô đã dành của kho texture và của sổ phải
/// được trả (không có đối tượng GPU nào còn sống); kho dùng lại được với đúng số ô cũ.
#[test]
fn a_panic_in_make_returns_the_texture_slot_and_the_grant() {
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures(&l);
    let _first = create(&mut t, &mut l, &image(1, 1, [1; 4])).expect("create");
    let before = observed(&t, &l);
    let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        t.create(
            &mut l,
            &NoPins,
            &image(2, 2, [1, 2, 3, 4]),
            |_| -> Result<Vec<u8>, Error> {
                // `resume_unwind` không gọi panic hook: unwind thật mà không in thông điệp.
                std::panic::resume_unwind(Box::new("make panicked"))
            },
        )
    }));
    assert!(unwound.is_err());
    assert_eq!(
        observed(&t, &l),
        before,
        "both slots and the grant are returned"
    );
    // Giới hạn đúng số ô cần: một ô bị mất thì lần tạo này bị từ chối.
    t.table.set_max_occupied(2);
    create(&mut t, &mut l, &image(1, 1, [1; 4])).expect("the slot was returned");
    assert_eq!(t.slot_count(), 2);
}

/// Kiểm kê r4 (`changes/WP-T1.md` mục 3.4, dòng X15): thả cả kho texture (vd. dựng lại bộ vẽ) không
/// hoàn trả byte nào của texture đã tạo, ở mọi trạng thái (`Pending`, `Ready`, tạo lỗi): kho không
/// biết GPU đã xong với các đối tượng đó chưa. Byte nằm lại (đếm thừa, không bao giờ thiếu). Ở r3,
/// texture `Pending` mang `ResourceGrant` nên thả kho là hoàn trả.
#[test]
fn dropping_the_store_never_refunds_created_textures() {
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures(&l);
    let _pending = create(&mut t, &mut l, &image(2, 2, [5; 4])).expect("create");
    let ready = create(&mut t, &mut l, &image(2, 2, [5; 4])).expect("create");
    t.resolve(ready, TextureOp::Create, Ok(()));
    let failed = create(&mut t, &mut l, &image(2, 2, [5; 4])).expect("create");
    t.resolve(failed, TextureOp::Create, Err(TextureFailure::DeviceLost));
    assert_eq!(l.used(), 48);
    drop(t);
    l.complete_up_to(0, u64::MAX);
    l.device_lost();
    l.maintain();
    let s = l.snapshot();
    assert_eq!((s.used, s.reserved, s.held_total), (48, 16, 32));
}

// ---- r6: một kho, một sổ (Codex wp-t1-r6 #2, #3) ----

/// Ba trạng thái của texture còn sống mà một thao tác có thể gặp.
#[derive(Debug, Clone, Copy)]
enum Live {
    Pending,
    Ready,
    Failed,
}

const LIVE: [Live; 3] = [Live::Pending, Live::Ready, Live::Failed];

/// Texture `2×2` ở trạng thái `state` trong kho `t` của sổ `l`.
fn texture_in(t: &mut Textures<Vec<u8>>, l: &mut ResourceLedger, state: Live) -> TextureHandle {
    let h = create(t, l, &image(2, 2, [5, 5, 5, 255])).expect("create");
    match state {
        Live::Pending => {}
        Live::Ready => {
            t.resolve(h, TextureOp::Create, Ok(()));
        }
        Live::Failed => {
            t.resolve(h, TextureOp::Create, Err(TextureFailure::Validation));
        }
    }
    h
}

/// Bộ lọc đuổi không bao giờ được hỏi: sai sổ bị từ chối trước mọi việc.
fn never_asked(_: ResourceId) -> bool {
    panic!("the eviction filter was asked before the ledger was checked")
}

/// Mọi thứ quan sát được của một texture, kho và hai sổ.
fn everything(
    t: &Textures<Vec<u8>>,
    h: TextureHandle,
    l: &ResourceLedger,
    other: &ResourceLedger,
) -> impl PartialEq + std::fmt::Debug + use<> {
    (
        (t.len(), t.slot_count(), t.last_revision()),
        (t.info(h), t.revision(h), t.gpu(h).cloned()),
        (l.snapshot(), other.snapshot()),
    )
}

/// r6 #3, đường tạo: sổ không phải sổ của kho ⇒ `InvalidHandle` trước mọi việc (`make` không
/// chạy, bộ lọc không được hỏi), kho và cả hai sổ không đổi; ảnh đục và ảnh có alpha.
#[test]
fn create_with_the_wrong_ledger_changes_nothing() {
    for alpha in [255, 128] {
        let mut l = ledger(1 << 20, 1 << 20);
        let mut other = ledger(1 << 20, 1 << 20);
        let mut t = textures(&l);
        let before = (observed(&t, &l), other.snapshot());
        let mut called = false;
        let result = t.create(
            &mut other,
            &never_asked,
            &image(2, 2, [1, 2, 3, alpha]),
            |b| {
                called = true;
                upload(b)
            },
        );
        assert!(
            matches!(result, Err(Error::InvalidHandle(_))),
            "alpha {alpha}: {result:?}"
        );
        assert!(!called, "alpha {alpha}: make is not called");
        assert_eq!(
            (observed(&t, &l), other.snapshot()),
            before,
            "alpha {alpha}"
        );
        create(&mut t, &mut l, &image(2, 2, [1, 2, 3, alpha])).expect("the right ledger");
    }
}

/// r6 #3 (tái hiện trên mã r5: `Ok(2)`, CPU tạm lấy từ sổ sai; ảnh đục không chạm sổ nào): cập
/// nhật với sổ sai ⇒ `InvalidHandle` trước mọi việc ở mọi trạng thái, ảnh đục và ảnh có alpha; phần
/// GPU, revision, trạng thái, kho và cả hai sổ không đổi.
#[test]
fn update_with_the_wrong_ledger_changes_nothing() {
    for state in LIVE {
        for alpha in [255, 128] {
            let case = format!("{state:?}, alpha {alpha}");
            let mut l = ledger(1 << 20, 1 << 20);
            let mut other = ledger(1 << 20, 1 << 20);
            let mut t = textures(&l);
            let h = texture_in(&mut t, &mut l, state);
            let before = everything(&t, h, &l, &other);
            let called = std::cell::Cell::new(false);
            let result = t.update(
                &mut other,
                &never_asked,
                h,
                (0, 0),
                &image(1, 1, [9, 9, 9, alpha]),
                |_, _| {
                    called.set(true);
                    Ok(())
                },
                |g, r, b, ()| {
                    called.set(true);
                    write(g, r, b, ());
                },
            );
            assert!(
                matches!(result, Err(Error::InvalidHandle(_))),
                "{case}: {result:?}"
            );
            assert!(!called.get(), "{case}: neither phase runs");
            assert_eq!(everything(&t, h, &l, &other), before, "{case}");
        }
    }
}

/// Kết cục của phần GPU trong một lần cập nhật.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    /// `prepare` được, `apply` ghi.
    Accepted,
    /// `prepare` trả `Err`.
    PrepareFails,
    /// `prepare` panic.
    PreparePanics,
    /// `apply` ghi rồi panic.
    ApplyPanics,
}

/// r6 #1 (tái hiện trên mã r5, `r6_repro_update_make_that_writes_then_fails`: `make` ghi phần GPU
/// rồi trả `Err`, nội dung đổi mà revision không tăng). Với hai giai đoạn của `update`, giai đoạn có
/// thể lỗi không nhận phần GPU (không viết được test "sửa G rồi trả `Err`": không biên dịch), và giai
/// đoạn ghi không trả lỗi. Bảng: mọi trạng thái (`Pending`, `Ready`, `Failed`, đã huỷ) × mọi kết cục
/// của phần GPU × ảnh đục/có alpha. Mỗi ô: nội dung phần GPU đổi ⇔ revision tăng (damage, QĐ-13),
/// trạng thái đúng bảng QĐ-5, sổ không còn grant hay CPU tạm nào của lời gọi.
#[test]
fn update_changes_the_content_if_and_only_if_the_revision_moves() {
    use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
    for state in [
        Some(Live::Pending),
        Some(Live::Ready),
        Some(Live::Failed),
        None,
    ] {
        for phase in [
            Phase::Accepted,
            Phase::PrepareFails,
            Phase::PreparePanics,
            Phase::ApplyPanics,
        ] {
            for alpha in [255, 128] {
                let case = format!("{state:?}, {phase:?}, alpha {alpha}");
                let mut l = ledger(1 << 20, 1 << 20);
                let mut t = textures(&l);
                let h = texture_in(&mut t, &mut l, state.unwrap_or(Live::Ready));
                if state.is_none() {
                    let destroyed = t.destroy(&mut l, h, 0).expect("destroy");
                    destroyed.release(&mut l).expect("release");
                }
                let content = |t: &Textures<Vec<u8>>| t.gpu(h).ok().cloned();
                let (before, revision, status) = (content(&t), t.revision(h), t.status(h));
                let (used, last) = (l.used(), t.last_revision());
                let ran = std::cell::Cell::new(false);
                let result = catch_unwind(AssertUnwindSafe(|| {
                    t.update(
                        &mut l,
                        &NoPins,
                        h,
                        (1, 1),
                        &image(1, 1, [9, 9, 9, alpha]),
                        |_, _| match phase {
                            Phase::PrepareFails => Err(Error::Device("injected".into())),
                            Phase::PreparePanics => resume_unwind(Box::new("prepare panicked")),
                            _ => Ok(()),
                        },
                        |gpu, region, bytes, ()| {
                            ran.set(true);
                            write(gpu, region, bytes, ());
                            if phase == Phase::ApplyPanics {
                                resume_unwind(Box::new("apply panicked"));
                            }
                        },
                    )
                }));
                let changed = content(&t) != before;
                let bumped = t.revision(h) != revision;
                assert_eq!(
                    changed, bumped,
                    "{case}: content changed <=> revision bumped"
                );
                let writable = matches!(state, Some(Live::Pending | Live::Ready));
                let applies = writable && matches!(phase, Phase::Accepted | Phase::ApplyPanics);
                assert_eq!(
                    (ran.get(), changed),
                    (applies, applies),
                    "{case}: apply ran"
                );
                match result {
                    Ok(Ok(new)) => {
                        assert!(writable && phase == Phase::Accepted, "{case}: accepted");
                        assert_eq!(t.revision(h), Ok(new), "{case}");
                        assert_eq!(t.status(h), Ok(TextureStatus::Pending), "{case}");
                    }
                    Ok(Err(error)) => {
                        assert!(
                            !writable || phase == Phase::PrepareFails,
                            "{case}: {error:?}"
                        );
                        assert_eq!(t.last_revision(), last, "{case}: no revision is spent");
                        assert_eq!(t.status(h), status, "{case}");
                    }
                    Err(_) => {
                        assert!(
                            writable && matches!(phase, Phase::PreparePanics | Phase::ApplyPanics),
                            "{case}: panicked"
                        );
                        // `apply` panic: đã ghi, revision đã tăng; không cập nhật nào chờ kết quả.
                        assert_eq!(t.status(h), status, "{case}: no update is awaited");
                        assert_eq!(t.resolve(h, TextureOp::Update, Ok(())), None, "{case}");
                    }
                }
                let s = l.snapshot();
                assert_eq!(
                    (s.used, s.cpu_reserved),
                    (used, 0),
                    "{case}: no grant is left"
                );
            }
        }
    }
}

/// Kiểm kê r6 (`changes/WP-T1.md` mục 3.4b, hàng "đã huỷ"): texture đã huỷ (từ `Pending`, `Ready`,
/// `Failed`; chủ còn giữ `Destroyed`, byte ở Releasing) — mọi thao tác trên tay cầm chết, với sổ
/// đúng hay sai, trả `InvalidHandle` (hoặc `None` cho `resolve`) mà không chạy closure nào và không
/// đổi kho hay hai sổ; `Destroyed` vẫn nộp được ở sổ đúng.
#[test]
fn every_operation_on_a_destroyed_texture_changes_nothing() {
    for state in LIVE {
        let mut l = ledger(1 << 20, 1 << 20);
        let mut other = ledger(1 << 20, 1 << 20);
        let mut t = textures(&l);
        let h = texture_in(&mut t, &mut l, state);
        let destroyed = t.destroy(&mut l, h, 1).expect("destroy");
        let before = everything(&t, h, &l, &other);
        let called = std::cell::Cell::new(false);
        for wrong in [false, true] {
            let case = format!("{state:?}, wrong ledger: {wrong}");
            let ledger = if wrong { &mut other } else { &mut l };
            let update = t.update(
                ledger,
                &never_asked,
                h,
                (0, 0),
                &image(1, 1, [1, 2, 3, 128]),
                |_, _| {
                    called.set(true);
                    Ok(())
                },
                |_, _, _, ()| called.set(true),
            );
            assert!(matches!(update, Err(Error::InvalidHandle(_))), "{case}");
            let ledger = if wrong { &mut other } else { &mut l };
            assert!(
                matches!(t.destroy(ledger, h, 2), Err(Error::InvalidHandle(_))),
                "{case}"
            );
            assert!(!called.get(), "{case}: no closure runs");
            assert_eq!(everything(&t, h, &l, &other), before, "{case}");
        }
        for op in [TextureOp::Create, TextureOp::Update] {
            for result in [Ok(()), Err(TextureFailure::DeviceLost)] {
                assert_eq!(t.resolve(h, op, result), None, "{state:?}: {op:?}");
                assert_eq!(everything(&t, h, &l, &other), before, "{state:?}: {op:?}");
            }
        }
        destroyed.release(&mut l).expect("the right ledger");
        l.complete_up_to(0, 2);
        assert_eq!(l.used(), 0, "{state:?}");
    }
}

/// r6 #2 (tái hiện trên mã r5: texture `Pending` bị huỷ với sổ sai, giải phóng ở sổ gốc): huỷ với
/// sổ sai ⇒ `InvalidHandle` ở **mọi** trạng thái, texture và cả hai sổ không đổi; huỷ lại với sổ
/// đúng được, và sổ về 0 sau khi chủ thả.
#[test]
fn destroy_with_the_wrong_ledger_changes_nothing_in_every_state() {
    for state in LIVE {
        let mut l = ledger(1 << 20, 1 << 20);
        let mut other = ledger(1 << 20, 1 << 20);
        let mut t = textures(&l);
        let h = texture_in(&mut t, &mut l, state);
        let before = everything(&t, h, &l, &other);
        let refused = matches!(t.destroy(&mut other, h, 1), Err(Error::InvalidHandle(_)));
        assert!(refused, "{state:?}: the wrong ledger is refused");
        assert_eq!(everything(&t, h, &l, &other), before, "{state:?}");
        let destroyed = t.destroy(&mut l, h, 1).expect("the right ledger");
        destroyed.release(&mut l).expect("release");
        l.complete_up_to(0, 1);
        let s = l.snapshot();
        assert_eq!((s.used, s.open_grants, s.live), (0, 0, 0), "{state:?}");
    }
}

/// xorshift64* cho mô hình kho texture (seed cố định).
struct TexRng(u64);

impl TexRng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let x = self.0.wrapping_mul(0x2545_F491_4F6C_DD1D);
        if n == 0 { 0 } else { x % n }
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }
}

/// Texture sống trong mô hình (viết từ bảng ADR 0013 QĐ-5, không chép `TextureEntry`).
struct MTexture {
    handle: TextureHandle,
    bytes: u64,
    /// `None`: chờ kết quả tạo; `Some(true)`: tạo xong; `Some(false)`: tạo lỗi (kho vẫn giữ đối tượng).
    created: Option<bool>,
    /// Lỗi đã báo của lần tạo (khi `created == Some(false)`).
    create_failure: TextureFailure,
    updates: u32,
    update_failed: bool,
    epoch: u64,
    alive: std::rc::Rc<std::cell::Cell<bool>>,
}

impl MTexture {
    fn failed(&self) -> bool {
        self.created.is_some()
            && self.updates == 0
            && (self.created == Some(false) || self.update_failed)
    }

    /// Byte GPU texture đang giữ: luôn đủ, kể cả khi lần tạo lỗi (kho vẫn giữ đối tượng, Codex
    /// wp-t1-r4 #1).
    fn held(&self) -> u64 {
        self.bytes
    }
}

/// Đối tượng GPU đã thả: bộ nhớ về khi GPU **thật** xong submit cuối trên device của nó, hoặc device
/// đó mất.
#[derive(Clone, Copy)]
struct MDropped {
    bytes: u64,
    epoch: u64,
    last_submit: u64,
}

/// Phần GPU của mô hình kho: cờ sống (qua `FakeGpu`) và **nội dung quan sát được** (số lần ghi), để
/// kiểm "nội dung đổi ⇔ revision tăng" (r6 #1).
#[derive(Debug)]
struct ModelGpu {
    _alive: FakeGpu,
    writes: u64,
}

/// Texture đã huỷ mà chủ còn giữ phần GPU: giá trị, bản ghi giải phóng, cờ sống của đối tượng.
type HeldTexture = (
    Destroyed<ModelGpu>,
    MDropped,
    std::rc::Rc<std::cell::Cell<bool>>,
);

fn run_texture_model(seed: u64, steps: usize) {
    use std::cell::Cell;
    use std::rc::Rc;

    let mut rng = TexRng(seed);
    let max_gpu = 64 + rng.below(256);
    let max_cpu = 4 + rng.below(64);
    let mut l = ledger(max_gpu, max_cpu);
    let mut other = ledger(1 << 20, 1 << 20);
    let mut t = Textures::<ModelGpu>::new(next_renderer_id(), MAX_DIM, &l);
    let mut live: Vec<MTexture> = Vec::new();
    // Huỷ rồi, chủ còn giữ phần GPU: (giá trị, byte, device, submit cuối, cờ sống).
    let mut held: Vec<HeldTexture> = Vec::new();
    // Phía sổ theo mô hình: khoản chủ đã thả, chờ GPU (theo mốc đã báo).
    let mut awaiting: Vec<MDropped> = Vec::new();
    // Phía GPU thật: đối tượng đã thả mà GPU có thể chưa xong.
    let mut dropped: Vec<MDropped> = Vec::new();
    let mut reported: Vec<u64> = vec![0];
    let mut truth: Vec<u64> = vec![0];
    let mut submit = 0u64;
    let (mut texture_limit, mut ledger_limit) = (usize::MAX, usize::MAX);

    for step in 0..steps {
        let context = format!("seed {seed} step {step}");
        let current = reported.len() as u64 - 1;
        let done = |reported: &[u64], e: u64, k: u64| {
            e < reported.len() as u64 - 1 || k <= reported[e as usize]
        };
        let maintain = |awaiting: &mut Vec<MDropped>, reported: &[u64]| {
            awaiting.retain(|a| !done(reported, a.epoch, a.last_submit));
        };
        let used = |live: &[MTexture], held: &[HeldTexture], awaiting: &[MDropped]| {
            live.iter().map(MTexture::held).sum::<u64>()
                + held.iter().map(|h| h.1.bytes).sum::<u64>()
                + awaiting.iter().map(|a| a.bytes).sum::<u64>()
        };
        let ledger_occupied = live.len();
        match rng.below(100) {
            // Tạo: mọi điểm lỗi (bảng texture, CPU tạm, bảng sổ, ngân sách, `make`).
            0..=24 => {
                let (w, h) = (1 + rng.below(4) as u32, 1 + rng.below(4) as u32);
                let alpha = if rng.chance(50) { 255 } else { 128 };
                let img = image(w, h, [3, 4, 5, alpha]);
                let bytes = u64::from(w * h) * 4;
                let scratch = if alpha == 255 { 0 } else { bytes };
                let make_fails = rng.chance(15);
                let alive = Rc::new(Cell::new(true));
                let object = Rc::clone(&alive);
                let called = Cell::new(false);
                if rng.chance(10) {
                    // r6: sổ sai ⇒ từ chối trước mọi việc; kho và cả hai sổ không đổi.
                    let before = (t.len(), t.slot_count(), l.snapshot(), other.snapshot());
                    let wrong = t.create(&mut other, &NoPins, &img, |_| {
                        called.set(true);
                        Err(Error::Device("unreachable".into()))
                    });
                    assert!(matches!(wrong, Err(Error::InvalidHandle(_))), "{context}");
                    assert!(!called.get(), "{context}: make ran with the wrong ledger");
                    let after = (t.len(), t.slot_count(), l.snapshot(), other.snapshot());
                    assert_eq!(after, before, "{context}: wrong-ledger create");
                }
                let result = t.create(&mut l, &NoPins, &img, |_| {
                    called.set(true);
                    if make_fails {
                        Err(Error::Device("injected".into()))
                    } else {
                        Ok(ModelGpu {
                            _alive: FakeGpu(object),
                            writes: 0,
                        })
                    }
                });
                let mut gpu_fits = || {
                    if used(&live, &held, &awaiting) + bytes > max_gpu {
                        maintain(&mut awaiting, &reported);
                    }
                    used(&live, &held, &awaiting) + bytes <= max_gpu
                };
                let reaches_make = live.len() < texture_limit
                    && scratch <= max_cpu
                    && ledger_occupied < ledger_limit
                    && gpu_fits();
                assert_eq!(called.get(), reaches_make, "{context}: make called");
                assert_eq!(
                    result.is_ok(),
                    reaches_make && !make_fails,
                    "{context}: create"
                );
                if let Ok(handle) = result {
                    live.push(MTexture {
                        handle,
                        bytes,
                        created: None,
                        create_failure: TextureFailure::OutOfMemory,
                        updates: 0,
                        update_failed: false,
                        epoch: current,
                        alive,
                    });
                }
            }
            // Kết quả tạo hoặc cập nhật, theo bất kỳ thứ tự nào.
            25..=39 if !live.is_empty() => {
                let i = rng.below(live.len() as u64) as usize;
                let m = &mut live[i];
                let ok = rng.chance(75);
                if rng.chance(50) {
                    let failure = [
                        TextureFailure::OutOfMemory,
                        TextureFailure::Validation,
                        TextureFailure::DeviceLost,
                    ][rng.below(3) as usize];
                    let result = if ok { Ok(()) } else { Err(failure) };
                    t.resolve(m.handle, TextureOp::Create, result);
                    if m.created.is_none() {
                        m.created = Some(ok);
                        m.create_failure = failure;
                    }
                } else {
                    let result = if ok {
                        Ok(())
                    } else {
                        Err(TextureFailure::Validation)
                    };
                    t.resolve(m.handle, TextureOp::Update, result);
                    if m.updates > 0 {
                        m.updates -= 1;
                        m.update_failed |= !ok;
                    }
                }
            }
            // Cập nhật: sổ sai, thiếu CPU tạm, bảng sổ đầy (grant CPU tạm cũng dành ô), `prepare`
            // lỗi hoặc panic, `apply` panic giữa chừng (sau khi đã ghi). Sau mỗi lần: nội dung quan
            // sát được của phần GPU đổi ⇔ revision tăng (damage, QĐ-13) (r6 #1).
            40..=49 if !live.is_empty() => {
                let i = rng.below(live.len() as u64) as usize;
                let alpha = if rng.chance(50) { 255 } else { 1 };
                // 0..70: được nhận; 70..82: `prepare` lỗi; 82..88: `prepare` panic; 88..: `apply` panic.
                let outcome = rng.below(100);
                let wrong_ledger = rng.chance(10);
                let m = &mut live[i];
                let observe = |t: &Textures<ModelGpu>| {
                    (
                        t.gpu(m.handle).expect("live").writes,
                        t.revision(m.handle).expect("live"),
                        t.status(m.handle).expect("live"),
                    )
                };
                let (writes, revision, status) = observe(&t);
                let others = other.snapshot();
                let ledger = if wrong_ledger { &mut other } else { &mut l };
                let img = image(1, 1, [9, 9, 9, alpha]);
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    t.update(
                        ledger,
                        &NoPins,
                        m.handle,
                        (0, 0),
                        &img,
                        |_, _| match outcome {
                            70..82 => Err(Error::Device("injected".into())),
                            82..88 => std::panic::resume_unwind(Box::new("prepare panicked")),
                            _ => Ok(()),
                        },
                        |gpu, _, _, ()| {
                            gpu.writes += 1;
                            if outcome >= 88 {
                                std::panic::resume_unwind(Box::new("apply panicked"));
                            }
                        },
                    )
                }));
                let (writes_after, revision_after, status_after) = observe(&t);
                let changed = writes_after != writes;
                let bumped = revision_after != revision;
                assert_eq!(
                    changed, bumped,
                    "{context}: content changed <=> revision bumped"
                );
                assert!(
                    revision_after >= revision,
                    "{context}: revision never goes back"
                );
                let scratch_ok = alpha == 255 || (4 <= max_cpu && ledger_occupied < ledger_limit);
                let reaches_apply =
                    !wrong_ledger && !m.failed() && scratch_ok && !(70..88).contains(&outcome);
                assert_eq!(changed, reaches_apply, "{context}: apply ran");
                let accepted = reaches_apply && outcome < 70;
                match &result {
                    Ok(Ok(new)) => {
                        assert!(accepted, "{context}: update accepted");
                        assert_eq!(*new, revision_after, "{context}: returned revision");
                        assert_eq!(status_after, TextureStatus::Pending, "{context}");
                        m.updates += 1;
                    }
                    _ => {
                        assert!(!accepted, "{context}: update refused");
                        assert_eq!(status_after, status, "{context}: status unchanged");
                    }
                }
                if wrong_ledger {
                    assert!(
                        matches!(result, Ok(Err(Error::InvalidHandle(_)))),
                        "{context}: wrong ledger"
                    );
                    assert_eq!(
                        other.snapshot(),
                        others,
                        "{context}: the wrong ledger is untouched"
                    );
                }
            }
            // Huỷ (20%, ở **mọi** trạng thái: thử nhầm sổ trước, phải bị từ chối và không đổi gì).
            50..=59 if !live.is_empty() => {
                let i = rng.below(live.len() as u64) as usize;
                if rng.chance(20) {
                    let h = live[i].handle;
                    let state = |t: &Textures<ModelGpu>, l: &ResourceLedger, o: &ResourceLedger| {
                        (
                            t.len(),
                            t.status(h),
                            t.revision(h),
                            l.snapshot(),
                            o.snapshot(),
                        )
                    };
                    let before = state(&t, &l, &other);
                    assert!(matches!(
                        t.destroy(&mut other, h, submit),
                        Err(Error::InvalidHandle(_))
                    ));
                    assert_eq!(
                        state(&t, &l, &other),
                        before,
                        "{context}: wrong-ledger destroy"
                    );
                }
                let m = live.swap_remove(i);
                let destroyed = t.destroy(&mut l, m.handle, submit).expect("destroy");
                let record = MDropped {
                    bytes: m.held(),
                    epoch: m.epoch,
                    last_submit: submit,
                };
                held.push((destroyed, record, m.alive));
            }
            // Chủ thả (20%: nộp nhầm sổ trước, phải nhận lại nguyên vẹn).
            60..=69 if !held.is_empty() => {
                let i = rng.below(held.len() as u64) as usize;
                let (mut destroyed, record, alive) = held.swap_remove(i);
                if record.bytes > 0 && rng.chance(20) {
                    destroyed = match destroyed.release(&mut other) {
                        Err(Rejected { value, .. }) => value,
                        Ok(()) => panic!("{context}: another ledger accepted the ticket"),
                    };
                    assert!(alive.get(), "{context}: rejected release keeps the object");
                }
                destroyed.release(&mut l).expect("release");
                assert!(!alive.get(), "{context}: release drops the object");
                if record.bytes > 0 {
                    dropped.push(record);
                    awaiting.push(record);
                }
            }
            70..=74 => submit += 1,
            // GPU thật chạy tiếp, rồi callback (30%: muộn từ device bất kỳ), có hoặc không bảo trì.
            75..=84 => {
                let cur = current as usize;
                truth[cur] += rng.below(submit - truth[cur] + 1);
                let e = if rng.chance(70) {
                    current
                } else {
                    rng.below(current + 1)
                };
                let k = rng.below(truth[e as usize] + 1);
                reported[e as usize] = reported[e as usize].max(k);
                if rng.chance(50) {
                    l.complete_up_to(e, k);
                    maintain(&mut awaiting, &reported);
                } else {
                    l.note_completed(e, k);
                }
            }
            85..=87 => {
                l.device_lost();
                reported.push(0);
                truth.push(0);
                if rng.chance(50) {
                    submit = 0;
                }
                maintain(&mut awaiting, &reported);
            }
            88..=90 => {
                l.maintain();
                maintain(&mut awaiting, &reported);
            }
            91..=95 => {
                let pick = |rng: &mut TexRng, occupied: usize| {
                    if rng.chance(40) {
                        usize::MAX
                    } else {
                        (occupied + rng.below(3) as usize).saturating_sub(1)
                    }
                };
                texture_limit = pick(&mut rng, live.len());
                ledger_limit = pick(&mut rng, ledger_occupied);
                t.table.set_max_occupied(texture_limit);
                l.set_max_entries(ledger_limit);
            }
            _ => {}
        }
        // GPU thật: bộ nhớ của đối tượng đã thả về khi device của nó mất hoặc đã thật sự xong.
        let current = truth.len() as u64 - 1;
        dropped.retain(|d| d.epoch == current && d.last_submit > truth[d.epoch as usize]);
        let s = l.snapshot();
        assert_eq!(s.used, used(&live, &held, &awaiting), "{context}: used");
        assert_eq!(s.cpu_reserved, 0, "{context}: scratch released");
        assert_eq!(
            s.open_grants,
            live.iter().filter(|m| m.created.is_none()).count(),
            "{context}: one open grant per texture awaiting its creation result"
        );
        assert_eq!(t.len(), live.len(), "{context}: live textures");
        for m in &live {
            assert!(m.alive.get(), "{context}: a live texture keeps its object");
            let expected = if m.created.is_none() || m.updates > 0 {
                TextureStatus::Pending
            } else if m.failed() {
                TextureStatus::Failed(if m.created == Some(false) {
                    m.create_failure
                } else {
                    TextureFailure::Validation
                })
            } else {
                TextureStatus::Ready
            };
            assert_eq!(t.status(m.handle), Ok(expected), "{context}: status");
        }
        // Bất biến của r1–r3: `used` không nhỏ hơn bộ nhớ GPU còn bị giữ.
        let alive: u64 = live.iter().map(MTexture::held).sum::<u64>()
            + held.iter().map(|h| h.1.bytes).sum::<u64>()
            + dropped.iter().map(|d| d.bytes).sum::<u64>();
        assert!(
            s.used >= alive,
            "{context}: used {} < GPU memory {alive}",
            s.used
        );
    }
    // Đóng: huỷ mọi texture, chủ thả mọi đối tượng, device hiện tại xong mọi submit ⇒ sổ về 0.
    t.table.set_max_occupied(usize::MAX);
    l.set_max_entries(usize::MAX);
    for m in live.drain(..) {
        held.push((
            t.destroy(&mut l, m.handle, submit).expect("destroy"),
            MDropped {
                bytes: 0,
                epoch: 0,
                last_submit: 0,
            },
            m.alive,
        ));
    }
    for (destroyed, _, alive) in held.drain(..) {
        destroyed.release(&mut l).expect("release");
        assert!(!alive.get());
    }
    let current = l.epoch();
    l.complete_up_to(current, submit);
    let s = l.snapshot();
    assert_eq!(
        (s.used, s.live, s.open_grants, s.cpu_reserved, t.len()),
        (0, 0, 0, 0, 0),
        "seed {seed}: closed"
    );
}

/// Codex wp-t1-r3 (B): mô hình tham chiếu ngẫu nhiên của kho texture với tiêm lỗi tại mọi điểm có
/// thể thất bại (bảng texture đầy, bảng sổ đầy, CPU tạm, ngân sách, `make` lỗi, kết quả GPU lỗi và
/// theo mọi thứ tự, mất device với chỉ số submit đặt lại, callback muộn, nhầm sổ khi huỷ và khi
/// thả). Sau mỗi bước: `used` bằng đúng mô hình, không nhỏ hơn bộ nhớ GPU còn bị giữ, trạng thái
/// theo bảng QĐ-5, phần GPU của texture sống còn sống.
#[test]
fn texture_reference_model_with_fault_injection() {
    for seed in [1, 5, 42, 0xC0DE_0015] {
        run_texture_model(seed, 3_000);
    }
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
