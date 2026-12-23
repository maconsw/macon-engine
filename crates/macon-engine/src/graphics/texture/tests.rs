//! V2, V3 (ADR 0013 mục 7), kiểm kích thước, trạng thái/`content_revision` của tạo, cập nhật và huỷ
//! (ADR 0013 QĐ-5), kết quả GPU gắn với từng thao tác và bản ghi damage (ADR 0015 QĐ-13) trên kho
//! thuần CPU (phần GPU giả bằng `Vec<u8>` ghi lại byte đã tải). Tên test của từng ô bảng kiểm kê:
//! `changes/WP-T2.md` mục 1.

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
    t.create(l, &NoPins, image, upload).map(remember)
}

std::thread_local! {
    /// Định danh lần tạo của mọi texture tạo trong test đang chạy (mỗi test một luồng).
    static CREATED: std::cell::RefCell<std::collections::HashMap<TextureHandle, TextureOp>> =
        std::cell::RefCell::default();
}

/// Ghi định danh lần tạo để [`op_of`] tìm lại theo tay cầm (kể cả sau khi huỷ); trả tay cầm.
fn remember(op: TextureOp) -> TextureHandle {
    CREATED.with_borrow_mut(|created| created.insert(op.texture(), op));
    op.texture()
}

/// Định danh lần tạo của `texture` (đã qua [`remember`]).
fn op_of(texture: TextureHandle) -> TextureOp {
    CREATED
        .with_borrow(|created| created.get(&texture).copied())
        .expect("every texture of a test is created through `remember`")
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

/// Bảng `(alpha, mã)` của đường nóng bằng đúng công thức giải mã–nhân–mã hoá ở mọi cặp.
#[test]
fn premultiplied_table_matches_the_formula_for_every_pair() {
    let luts = luts();
    for alpha in 0..=255u8 {
        for c in 0..=255u8 {
            assert_eq!(
                luts.premultiplied[usize::from(alpha)][usize::from(c)],
                luts.premultiply_channel(c, alpha),
                "c {c} a {alpha}"
            );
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

/// Quét theo khối: một texel không đục ở bất kỳ vị trí nào (trong khối 16 texel hay phần dư cuối)
/// đều cần bản tạm.
#[test]
fn one_translucent_texel_anywhere_needs_scratch() {
    let texels = 16 * 3 + 5;
    let opaque = [7u8, 8, 9, 255].repeat(texels);
    let img = DecodedImage::from_rgba8(texels as u32, 1, opaque.clone()).expect("image");
    assert_eq!(scratch_bytes(&img), 0);
    for index in 0..texels {
        let mut rgba = opaque.clone();
        rgba[index * 4 + 3] = 254;
        let img = DecodedImage::from_rgba8(texels as u32, 1, rgba).expect("image");
        assert_eq!(scratch_bytes(&img), texels as u64 * 4, "texel {index}");
    }
}

/// Ảnh đủ lớn để chia băng song song: kết quả bằng từng byte phép nhân tuần tự từng texel (cả số
/// texel không chia hết cho số băng).
#[test]
fn banded_premultiply_matches_texel_by_texel() {
    let texels = PARALLEL_TEXELS + 7;
    let rgba: Vec<u8> = (0..texels)
        .flat_map(|i| {
            [
                (i * 7) as u8,
                (i * 13) as u8,
                (i * 29) as u8,
                (i * 31) as u8,
            ]
        })
        .collect();
    let img = DecodedImage::from_rgba8(texels as u32, 1, rgba.clone()).expect("image");
    let pixels = upload_pixels(&img).expect("upload");
    let expected: Vec<u8> = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|t| premultiply_texel(*t))
        .collect();
    assert!(pixels.bytes() == expected.as_slice());
}

/// Nhánh "không dựng được luồng" (tiêm qua `spawn_fault`): băng có luồng bị từ chối chạy trên luồng
/// gọi, nên kết quả vẫn bằng từng byte bản tuần tự, với mọi băng hay chỉ một số băng bị từ chối và cả
/// khi số texel không chia hết cho số băng.
#[test]
fn banded_premultiply_without_threads_matches_texel_by_texel() {
    let texels = PARALLEL_TEXELS + 7;
    let src: Vec<[u8; 4]> = (0..texels)
        .map(|i| {
            [
                (i * 7) as u8,
                (i * 13) as u8,
                (i * 29) as u8,
                (i * 31) as u8,
            ]
        })
        .collect();
    let expected: Vec<[u8; 4]> = src.iter().map(|t| premultiply_texel(*t)).collect();
    for (bands, mask) in [
        (4, 0b1110),
        (4, 0b0100),
        (4, 0b1000),
        (3, 0b0010),
        (2, 0b10),
    ] {
        spawn_fault::FAULT.set(Some((bands, mask)));
        let mut dst = vec![[0u8; 4]; texels];
        premultiply_bands(luts(), &src, &mut dst);
        spawn_fault::FAULT.set(None);
        assert!(dst == expected, "{bands} bands, refused mask {mask:#b}");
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

// ---- Kiểm kích thước ----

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
    create(&mut t, &mut l, &img).expect("exactly the CPU budget");
    // CPU tạm chỉ sống trong lời gọi.
    assert_eq!(l.snapshot().cpu_reserved, 0);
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
    // Cạnh vượt giới hạn texture.
    let big = image(5, 1, [0; 4]);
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
        t.destroy(&mut l, other, 0),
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
    let change = t.resolve(op_of(handle), Ok(())).expect("one event");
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
        t.resolve(op_of(handle), Ok(())),
        None,
        "no spurious second event"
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

/// Lỗi tạo: revision +1, trạng thái `Failed` là cuối; byte vẫn giữ (kho còn giữ đối tượng GPU, Codex
/// wp-t1-r4 #1) tới khi huỷ, thả và bảo trì.
#[test]
fn failure_bumps_the_revision_and_keeps_the_creation_bytes() {
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures(&l);
    let handle = create(&mut t, &mut l, &image(2, 2, [5; 4])).expect("create");
    let created = t.revision(handle).expect("live");
    let change = t
        .resolve(op_of(handle), Err(TextureFailure::OutOfMemory))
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
    // Failed là trạng thái cuối: kết quả muộn không đổi gì.
    let before = (t.revision(handle), t.status(handle));
    assert_eq!(t.resolve(op_of(handle), Ok(())), None);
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
        t.resolve(op_of(pending), Ok(())),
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
    t.resolve(op_of(ready), Ok(()));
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
            .map(remember)
            .expect("create");
        if resolve_first {
            t.resolve(op_of(handle), Ok(()));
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

/// Codex wp-t1-r1 #2 (phần tạo): mọi kết quả của lần tạo (thành công, OOM, validation, mất
/// device). Sau mỗi bước: byte trong sổ bằng byte của đối tượng GPU kho còn giữ (luôn 16: kể cả khi
/// lần tạo lỗi, Codex wp-t1-r4 #1); kết quả vào kế toán ngay; đúng một sự kiện; kết quả thứ hai không
/// đổi gì; byte giữ tới khi huỷ.
#[test]
fn every_creation_result_settles_once_with_exact_accounting() {
    const BYTES: u64 = 16;
    for result in [
        Ok(()),
        Err(TextureFailure::OutOfMemory),
        Err(TextureFailure::Validation),
        Err(TextureFailure::DeviceLost),
    ] {
        let case = format!("create {result:?}");
        let mut l = ledger(1 << 20, 1 << 20);
        let mut t = textures(&l);
        let handle = create(&mut t, &mut l, &image(2, 2, [5; 4])).expect("create");
        let created = t.revision(handle).expect("live");
        assert_eq!(t.status(handle), Ok(TextureStatus::Pending), "{case}");
        assert_eq!(accounted(&l), BYTES, "{case}: accepted");
        let change = t.resolve(op_of(handle), result).expect("one event");
        assert_eq!(l.reserved(), 0, "{case}: create settled");
        assert_eq!(accounted(&l), BYTES, "{case}: after the result");
        let expected = match result {
            Err(failure) => TextureStatus::Failed(failure),
            Ok(()) => TextureStatus::Ready,
        };
        assert_eq!(change.status, expected, "{case}");
        assert_eq!(t.status(handle), Ok(expected), "{case}");
        if expected == TextureStatus::Ready {
            assert_eq!(change.revision, created, "{case}: Ready keeps it");
        } else {
            assert!(change.revision > created, "{case}: Failed bumps it");
        }
        for again in [Ok(()), Err(TextureFailure::Validation)] {
            assert_eq!(t.resolve(op_of(handle), again), None, "{case}: settled");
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

/// Codex wp-t1-r1 #3: bộ đếm revision hết ⇒ tạo trả `Budget` **trước** mọi thao tác GPU; texture
/// có sẵn, nội dung GPU, revision và sổ giữ nguyên.
#[test]
fn exhausted_revision_counter_fails_before_any_gpu_work() {
    use std::cell::Cell;

    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures(&l);
    let handle = create(&mut t, &mut l, &image(2, 2, [5; 4])).expect("create");
    t.resolve(op_of(handle), Ok(()));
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
    t.resolve(op_of(ready), Ok(()));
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

/// Codex wp-t1-r2 #2: chính sách cạn revision. Sát cạn (`MAX - 1`): tạo còn được (lấy giá trị bão
/// hoà). Tại cạn: tạo bị từ chối trước mọi thao tác GPU (test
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
        .resolve(op_of(created), Err(TextureFailure::OutOfMemory))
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

    // Tại cạn, texture `Ready` vẫn huỷ được.
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures(&l);
    let ready = create(&mut t, &mut l, &image(2, 2, [5; 4])).expect("create");
    t.resolve(op_of(ready), Ok(()));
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
            t.resolve(op_of(handle), Ok(()));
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

/// `ByTexture` (Codex wpt2-r2 #4): giữ thứ tự ghi của phần tử sống; `remove` bỏ đúng mọi phần tử
/// của một texture (số do người gọi đưa, lần nén kiểm lại bằng `debug_assert`); sau mọi thao tác độ
/// dài vật lý < 2 × phần tử sống hoặc 0; `take` trả phần tử sống theo thứ tự và làm rỗng.
#[test]
fn by_texture_removes_a_texture_and_stays_compact() {
    let mut l = ledger(1 << 20, 0);
    let mut t = textures(&l);
    let handles: Vec<TextureHandle> = (0..8)
        .map(|_| create(&mut t, &mut l, &image(1, 1, [1, 2, 3, 255])).expect("create"))
        .collect();
    let mut list = ByTexture::default();
    let mut expected = Vec::new();
    let bounded = |list: &ByTexture<(usize, u32)>| {
        let (live, footprint) = (list.len(), list.footprint());
        assert!(
            footprint < 2 * live || footprint == 0,
            "{footprint} for {live} live"
        );
    };
    for round in 0..3u32 {
        for (i, &h) in handles.iter().enumerate() {
            list.push(h, (i, round));
            expected.push((i, round));
        }
    }
    for i in [3usize, 0, 7, 5] {
        list.remove(handles[i], 3);
        expected.retain(|&(j, _)| j != i);
        assert_eq!(list.len(), expected.len());
        bounded(&list);
    }
    assert_eq!(list.take(), expected, "live items in write order");
    assert_eq!((list.len(), list.footprint()), (0, 0));
    list.push(handles[1], (1, 9));
    assert_eq!(list.take(), [(1, 9)]);
}

/// Codex wpt2-r2 #4, phần CPU: 10.000 texture đã có ở lần lấy damage trước bị huỷ trong cùng một
/// khung (mỗi lần huỷ ghi đúng một mục, theo thứ tự huỷ), xen 10.000 texture sinh và huỷ trong khung
/// đó (không để lại mục nào). Thời gian: bench `offscreen_texture_mass_destroy_timing`.
#[test]
fn mass_destroy_in_one_frame_records_each_published_texture_once() {
    let mut l = ledger(1 << 30, 1 << 30);
    let mut t = textures(&l);
    let img = image(1, 1, [1, 2, 3, 255]);
    let old: Vec<TextureHandle> = (0..10_000)
        .map(|_| create(&mut t, &mut l, &img).expect("create"))
        .collect();
    for &h in &old {
        t.resolve(op_of(h), Ok(()));
    }
    t.take_damage();
    let mut expected = Vec::new();
    for &h in &old {
        let young = create(&mut t, &mut l, &img).expect("create");
        let destroyed = t.destroy(&mut l, h, 1).expect("destroy");
        expected.push(ResourceDamage {
            texture: h,
            revision: destroyed.revision(),
        });
        destroyed.release(&mut l).expect("confirm");
        t.destroy(&mut l, young, 1)
            .expect("destroy")
            .release(&mut l)
            .expect("confirm");
        assert!(t.damage_footprint() < 2 * t.damage_len());
    }
    assert_eq!(t.take_damage(), expected);
    l.complete_up_to(0, 1);
    assert_eq!((l.used(), t.len()), (0, 0));
}

/// Codex wpt2-r1 #1: 100.000 vòng tạo (có lúc kèm cập nhật) rồi huỷ mà KHÔNG lấy damage: bản ghi
/// damage không lớn theo số vòng (texture sinh và huỷ giữa hai lần lấy không để lại mục nào), còn mục
/// của texture đã có ở lần lấy trước thì giữ đúng: lần lấy cuối có đúng cập nhật và lần huỷ của nó.
#[test]
fn create_destroy_cycles_without_taking_damage_keep_the_record_bounded() {
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures(&l);
    let kept = create(&mut t, &mut l, &image(4, 4, [5; 4])).expect("create");
    t.resolve(op_of(kept), Ok(()));
    t.take_damage();
    let updated = update(&mut t, &mut l, kept, (0, 0), &image(1, 1, [9; 4])).expect("update");
    let (opaque, translucent) = (image(4, 4, [1, 2, 3, 255]), image(4, 4, [1, 2, 3, 77]));
    for cycle in 1..=100_000u64 {
        let img = if cycle % 2 == 0 {
            &opaque
        } else {
            &translucent
        };
        let handle = create(&mut t, &mut l, img).expect("create");
        if cycle % 3 == 0 {
            update(&mut t, &mut l, handle, (1, 1), &image(1, 1, [7; 4])).expect("update");
        }
        if cycle % 5 == 0 {
            t.resolve(op_of(handle), Ok(()));
        }
        t.destroy(&mut l, handle, cycle)
            .expect("destroy")
            .release(&mut l)
            .expect("confirm");
        l.complete_up_to(0, cycle);
        assert_eq!(
            (t.damage_len(), t.damage_footprint()),
            (1, 1),
            "cycle {cycle}: only the update of `kept`, nothing dead left behind"
        );
    }
    let destroyed = t.destroy(&mut l, kept, 100_001).expect("destroy");
    assert_eq!(
        t.take_damage(),
        [
            ResourceDamage {
                texture: kept,
                revision: updated.op
            },
            ResourceDamage {
                texture: kept,
                revision: destroyed.revision()
            }
        ]
    );
    destroyed.release(&mut l).expect("confirm");
    l.complete_up_to(0, 100_001);
    let s = l.snapshot();
    assert_eq!((s.used, s.cpu_reserved, s.live), (0, 0, 0));
    assert!(t.slot_count() <= 2, "slots are reused");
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
        .map(remember)
        .expect("create");
    let pending = t
        .create(&mut l, &NoPins, &image(2, 2, [5; 4]), make(&second))
        .map(remember)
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
    let change = t.resolve(op_of(ready), Ok(())).expect("event");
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
        .map(remember)
        .expect("create");
    t.resolve(op_of(handle), Ok(()));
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
                .map(remember)
                .expect("create");
            if device_lost_first {
                l.device_lost();
            }
            let change = t.resolve(op_of(handle), Err(failure)).expect("event");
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
    t.resolve(op_of(ready), Ok(()));
    let failed = create(&mut t, &mut l, &image(2, 2, [5; 4])).expect("create");
    t.resolve(op_of(failed), Err(TextureFailure::DeviceLost));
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
    /// Chỉ lần tạo đang chờ.
    Pending,
    /// Lần tạo đã xong, một cập nhật đang chờ.
    PendingUpdate,
    Ready,
    Failed,
}

const LIVE: [Live; 4] = [
    Live::Pending,
    Live::PendingUpdate,
    Live::Ready,
    Live::Failed,
];

/// Texture `2×2` ở trạng thái `state` trong kho `t` của sổ `l`.
fn texture_in(t: &mut Textures<Vec<u8>>, l: &mut ResourceLedger, state: Live) -> TextureHandle {
    let h = create(t, l, &image(2, 2, [5, 5, 5, 255])).expect("create");
    match state {
        Live::Pending => {}
        Live::PendingUpdate => {
            t.resolve(op_of(h), Ok(()));
            update(t, l, h, (1, 1), &image(1, 1, [9, 9, 9, 255])).expect("update");
        }
        Live::Ready => {
            t.resolve(op_of(h), Ok(()));
        }
        Live::Failed => {
            t.resolve(op_of(h), Err(TextureFailure::Validation));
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

/// Kiểm kê r6 (`changes/WP-T1.md` mục 3.4b, hàng "đã huỷ"): texture đã huỷ (từ `Pending`, `Ready`,
/// `Failed`; chủ còn giữ `Destroyed`, byte ở Releasing) — mọi thao tác trên tay cầm chết, với sổ
/// đúng hay sai, trả `InvalidHandle` (hoặc `None` cho `resolve`) mà không đổi kho hay hai sổ;
/// `Destroyed` vẫn nộp được ở sổ đúng.
#[test]
fn every_operation_on_a_destroyed_texture_changes_nothing() {
    for state in LIVE {
        let mut l = ledger(1 << 20, 1 << 20);
        let mut other = ledger(1 << 20, 1 << 20);
        let mut t = textures(&l);
        let h = texture_in(&mut t, &mut l, state);
        let destroyed = t.destroy(&mut l, h, 1).expect("destroy");
        let before = everything(&t, h, &l, &other);
        for wrong in [false, true] {
            let case = format!("{state:?}, wrong ledger: {wrong}");
            let ledger = if wrong { &mut other } else { &mut l };
            assert!(
                matches!(t.destroy(ledger, h, 2), Err(Error::InvalidHandle(_))),
                "{case}"
            );
            let ledger = if wrong { &mut other } else { &mut l };
            let updated = t.update(
                ledger,
                &NoPins,
                h,
                (0, 0),
                &image(1, 1, [1, 2, 3, 128]),
                |_, _| -> Result<(), Error> { panic!("prepare ran for a destroyed texture") },
                |_, _, _, ()| panic!("apply ran for a destroyed texture"),
            );
            assert!(matches!(updated, Err(Error::InvalidHandle(_))), "{case}");
            assert_eq!(everything(&t, h, &l, &other), before, "{case}");
        }
        t.take_damage();
        for result in [Ok(()), Err(TextureFailure::DeviceLost)] {
            assert_eq!(t.resolve(op_of(h), result), None, "{state:?}: {result:?}");
            assert!(t.take_damage().is_empty(), "{state:?}: no damage");
            assert_eq!(
                everything(&t, h, &l, &other),
                before,
                "{state:?}: {result:?}"
            );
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

// ---- Cập nhật (WP-T2; bảng kiểm kê `changes/WP-T2.md` mục 1.1, 1.2) ----

/// Ghi `bytes` (vùng `region`, hàng liên tục) vào texture giả rộng `width`.
fn write_region(gpu: &mut [u8], width: u32, region: PixelRegion, bytes: &[u8]) {
    let row = (region.width * 4) as usize;
    for y in 0..region.height {
        let dst = (((region.y + y) * width + region.x) * 4) as usize;
        let src = y as usize * row;
        gpu[dst..dst + row].copy_from_slice(&bytes[src..src + row]);
    }
}

/// Cập nhật với `prepare` luôn `Ok` và `apply` ghi vào phần GPU giả.
fn update(
    t: &mut Textures<Vec<u8>>,
    l: &mut ResourceLedger,
    h: TextureHandle,
    origin: (u32, u32),
    img: &DecodedImage,
) -> Result<TextureOp, Error> {
    let width = t.info(h).map_or(0, |info| info.width);
    t.update(
        l,
        &NoPins,
        h,
        origin,
        img,
        |_, _| Ok(()),
        move |gpu, region, bytes, ()| write_region(gpu, width, region, bytes),
    )
}

/// Cập nhật mà không closure nào được chạy (lời gọi phải bị từ chối trước).
fn update_refused(
    t: &mut Textures<Vec<u8>>,
    l: &mut ResourceLedger,
    h: TextureHandle,
    origin: (u32, u32),
    img: &DecodedImage,
) -> Result<TextureOp, Error> {
    t.update(
        l,
        &NoPins,
        h,
        origin,
        img,
        |_, _| -> Result<(), Error> { panic!("prepare ran") },
        |_, _, _, ()| panic!("apply ran"),
    )
}

/// Texture `4×4` đục, màu `[5, 5, 5, 255]`, ở trạng thái `state`, bản ghi damage đã lấy.
fn texture_4x4(t: &mut Textures<Vec<u8>>, l: &mut ResourceLedger, state: Live) -> TextureHandle {
    let h = create(t, l, &image(4, 4, [5, 5, 5, 255])).expect("create");
    match state {
        Live::Pending => {}
        Live::PendingUpdate => {
            t.resolve(op_of(h), Ok(()));
            update(t, l, h, (3, 3), &image(1, 1, [9, 9, 9, 255])).expect("update");
        }
        Live::Ready => {
            t.resolve(op_of(h), Ok(()));
        }
        Live::Failed => {
            t.resolve(op_of(h), Err(TextureFailure::Validation));
        }
    }
    t.take_damage();
    h
}

/// D33 (sổ sai, dòng đầu): ở mọi trạng thái, ảnh đục và có alpha ⇒ `InvalidHandle`, không closure
/// nào chạy, bộ lọc không được hỏi, kho, damage và cả hai sổ không đổi.
#[test]
fn update_with_the_wrong_ledger_changes_nothing_in_every_state() {
    for state in LIVE {
        for alpha in [255, 128] {
            let case = format!("{state:?}, alpha {alpha}");
            let mut l = ledger(1 << 20, 1 << 20);
            let mut other = ledger(1 << 20, 1 << 20);
            let mut t = textures(&l);
            let h = texture_4x4(&mut t, &mut l, state);
            let before = everything(&t, h, &l, &other);
            let result = t.update(
                &mut other,
                &never_asked,
                h,
                (0, 0),
                &image(2, 2, [1, 2, 3, alpha]),
                |_, _| -> Result<(), Error> { panic!("prepare ran") },
                |_, _, _, ()| panic!("apply ran"),
            );
            assert!(
                matches!(result, Err(Error::InvalidHandle(_))),
                "{case}: {result:?}"
            );
            assert_eq!(everything(&t, h, &l, &other), before, "{case}");
            assert!(t.take_damage().is_empty(), "{case}: no damage");
        }
    }
}

#[test]
fn update_region_must_fit_and_be_non_empty() {
    assert_eq!(
        update_region((4, 4), (1, 2), (3, 2)),
        Ok(PixelRegion {
            x: 1,
            y: 2,
            width: 3,
            height: 2
        })
    );
    for (origin, size) in [
        ((2, 0), (3, 1)),
        ((0, 4), (1, 1)),
        ((0, 0), (0, 1)),
        ((0, 0), (1, 0)),
        ((u32::MAX, 0), (1, 1)),
        ((0, u32::MAX), (1, 1)),
        ((1, 0), (u32::MAX, 1)),
    ] {
        assert!(
            matches!(
                update_region((4, 4), origin, size),
                Err(Error::InvalidSize(_))
            ),
            "{origin:?} {size:?}"
        );
    }
}

/// Lỗi CPU của cập nhật (vùng, revision cạn, CPU tạm đúng biên) ở `Pending`, cập nhật chờ và
/// `Ready`: `Err` đồng bộ, không closure nào chạy, nội dung/trạng thái/revision/damage/sổ không đổi
/// (D17: không lỗi CPU nào tới sau lúc chạm GPU).
#[test]
fn update_cpu_errors_change_nothing() {
    for state in [Live::Pending, Live::PendingUpdate, Live::Ready] {
        // CPU tạm: ảnh có alpha `2×2` cần đúng 16 byte.
        let mut l = ledger(1 << 20, 15);
        let other = ledger(1, 1);
        let mut t = textures(&l);
        let h = texture_4x4(&mut t, &mut l, state);
        let before = everything(&t, h, &l, &other);
        let translucent = image(2, 2, [1, 2, 3, 128]);
        for (origin, img, what) in [
            ((3, 0), &translucent, "region"),
            ((u32::MAX, 0), &translucent, "region overflow"),
            ((0, 0), &translucent, "scratch + 1"),
        ] {
            let result = update_refused(&mut t, &mut l, h, origin, img);
            let expected = if what == "scratch + 1" {
                matches!(result, Err(Error::Budget(_)))
            } else {
                matches!(result, Err(Error::InvalidSize(_)))
            };
            assert!(expected, "{state:?} {what}: {result:?}");
            assert_eq!(everything(&t, h, &l, &other), before, "{state:?} {what}");
            assert!(t.take_damage().is_empty(), "{state:?} {what}");
        }
        // Revision cạn: từ chối trước mọi việc GPU.
        let last = t.last_revision();
        t.table.set_last_revision(u64::MAX);
        let before_exhausted = everything(&t, h, &l, &other);
        let result = update_refused(&mut t, &mut l, h, (0, 0), &image(1, 1, [1; 4]));
        assert!(
            matches!(result, Err(Error::Budget(_))),
            "{state:?}: {result:?}"
        );
        assert_eq!(everything(&t, h, &l, &other), before_exhausted, "{state:?}");
        assert!(t.take_damage().is_empty(), "{state:?}: exhausted");
        t.table.set_last_revision(last);
        // Đúng biên CPU tạm: được.
        let mut exact = ledger(1 << 20, 16);
        let mut t = textures(&exact);
        let h = texture_4x4(&mut t, &mut exact, state);
        update(&mut t, &mut exact, h, (2, 2), &translucent).expect("exactly the CPU budget");
        assert_eq!(
            exact.snapshot().cpu_reserved,
            0,
            "{state:?}: scratch returned"
        );
    }
}

/// D31: trần số thao tác chờ của một texture: từ chối đồng bộ (`Budget`) trước mọi việc GPU, không
/// đổi gì; một kết quả về thì nhận lại.
#[test]
fn outstanding_cap_refuses_before_the_gpu() {
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures(&l);
    let h = texture_4x4(&mut t, &mut l, Live::Pending);
    let mut ops = vec![op_of(h)];
    let img = image(1, 1, [1, 2, 3, 255]);
    while ops.len() < MAX_OUTSTANDING_OPS {
        ops.push(update(&mut t, &mut l, h, (0, 0), &img).expect("below the cap"));
    }
    t.take_damage();
    let other = ledger(1, 1);
    let before = everything(&t, h, &l, &other);
    let result = update_refused(&mut t, &mut l, h, (0, 0), &img);
    assert!(matches!(result, Err(Error::Budget(_))), "{result:?}");
    assert_eq!(everything(&t, h, &l, &other), before);
    assert!(t.take_damage().is_empty());
    assert_eq!(t.resolve(ops.pop().expect("op"), Ok(())), None);
    update(&mut t, &mut l, h, (0, 0), &img).expect("one result made room");
}

/// R7-3, `prepare` trả `Err`: lời gọi trả chính lỗi đó; `apply` không chạy; nội dung, trạng thái,
/// revision, damage và sổ không đổi; CPU tạm hoàn trả.
#[test]
fn prepare_error_changes_nothing() {
    for state in [Live::Pending, Live::PendingUpdate, Live::Ready] {
        let mut l = ledger(1 << 20, 1 << 20);
        let other = ledger(1, 1);
        let mut t = textures(&l);
        let h = texture_4x4(&mut t, &mut l, state);
        let before = everything(&t, h, &l, &other);
        let result = t.update(
            &mut l,
            &NoPins,
            h,
            (0, 0),
            &image(2, 2, [1, 2, 3, 128]),
            |_, _| -> Result<(), Error> { Err(Error::Device("prepare failed".into())) },
            |_, _, _, ()| panic!("apply ran after a prepare error"),
        );
        assert!(
            matches!(&result, Err(Error::Device(m)) if m == "prepare failed"),
            "{state:?}: {result:?}"
        );
        assert_eq!(everything(&t, h, &l, &other), before, "{state:?}");
        assert!(t.take_damage().is_empty(), "{state:?}");
    }
}

/// R7-3, `prepare` panic: unwind tiếp tục (không thành `Err`); sau unwind không gì đổi, CPU tạm
/// hoàn trả, kho dùng tiếp được.
#[test]
fn prepare_panic_unwinds_and_changes_nothing() {
    for state in [Live::Pending, Live::PendingUpdate, Live::Ready] {
        let mut l = ledger(1 << 20, 1 << 20);
        let other = ledger(1, 1);
        let mut t = textures(&l);
        let h = texture_4x4(&mut t, &mut l, state);
        let before = everything(&t, h, &l, &other);
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            t.update(
                &mut l,
                &NoPins,
                h,
                (0, 0),
                &image(2, 2, [1, 2, 3, 128]),
                |_, _| -> Result<(), Error> {
                    std::panic::resume_unwind(Box::new("prepare panicked"))
                },
                |_, _, _, ()| panic!("apply ran after a prepare panic"),
            )
        }));
        assert!(unwound.is_err(), "{state:?}: the panic keeps unwinding");
        assert_eq!(everything(&t, h, &l, &other), before, "{state:?}");
        assert!(t.take_damage().is_empty(), "{state:?}");
        update(&mut t, &mut l, h, (0, 0), &image(1, 1, [1; 4])).expect("usable");
    }
}

/// Cập nhật được nhận (`Pending` của lần tạo, cập nhật chờ, `Ready`): revision +1 và đúng một mục
/// damage với revision đó; `Pending`; byte premultiplied ghi đúng vùng; sổ không đổi byte GPU, CPU
/// tạm hoàn trả. Kết quả `Ok` của mọi thao tác ⇒ một sự kiện `Ready`, revision giữ, không damage.
#[test]
fn accepted_update_bumps_the_revision_and_records_damage() {
    for state in [Live::Pending, Live::PendingUpdate, Live::Ready] {
        let mut l = ledger(1 << 20, 1 << 20);
        let mut t = textures(&l);
        let h = texture_4x4(&mut t, &mut l, state);
        let revision = t.revision(h).expect("live");
        let used = l.used();
        let op =
            update(&mut t, &mut l, h, (1, 2), &image(2, 1, [200, 100, 50, 128])).expect("accepted");
        assert_eq!(op.texture(), h);
        let new = t.revision(h).expect("live");
        assert_eq!(
            new,
            revision + 1,
            "{state:?}: one revision per accepted update"
        );
        assert_eq!(
            t.take_damage(),
            [ResourceDamage {
                texture: h,
                revision: new
            }],
            "{state:?}"
        );
        assert_eq!(t.status(h), Ok(TextureStatus::Pending), "{state:?}");
        let s = l.snapshot();
        assert_eq!((s.used, s.cpu_reserved), (used, 0), "{state:?}: ledger");
        let gpu = t.gpu(h).expect("live");
        let texel = |x: usize, y: usize| &gpu[(y * 4 + x) * 4..(y * 4 + x) * 4 + 4];
        let written = premultiply_texel([200, 100, 50, 128]);
        assert_eq!((texel(1, 2), texel(2, 2)), (&written[..], &written[..]));
        assert_eq!(
            texel(0, 2),
            &[5, 5, 5, 255],
            "{state:?}: outside the region"
        );
        // Mọi thao tác còn chờ về `Ok`: một sự kiện `Ready` ở kết quả cuối.
        let mut waiting = vec![op];
        if !matches!(state, Live::Ready) {
            waiting.extend(
                t.table
                    .get(h.0)
                    .expect("live")
                    .outstanding
                    .iter()
                    .filter_map(|&o| (o != op.op).then_some(TextureOp { texture: h, op: o })),
            );
        }
        let last = waiting.pop().expect("op");
        for o in waiting {
            assert_eq!(t.resolve(o, Ok(())), None, "{state:?}: not the last result");
        }
        assert_eq!(
            t.resolve(last, Ok(())),
            Some(StatusChange {
                texture: h,
                status: TextureStatus::Ready,
                revision: new
            }),
            "{state:?}"
        );
        assert!(
            t.take_damage().is_empty(),
            "{state:?}: Ready is not a content change"
        );
        let destroyed = t.destroy(&mut l, h, 1).expect("destroy");
        assert_eq!(
            t.take_damage(),
            [ResourceDamage {
                texture: h,
                revision: destroyed.revision()
            }]
        );
        assert!(destroyed.revision() > new);
        destroyed.release(&mut l).expect("release");
    }
}

/// `apply` panic **sau khi** ghi: unwind tiếp tục; revision +1 và damage đã ghi (nội dung đã đổi);
/// thao tác bị bỏ: kết quả muộn của nó trả `None` và không đổi gì; trạng thái là của các thao tác
/// còn lại; CPU tạm hoàn trả.
#[test]
fn apply_panic_after_write_keeps_the_revision_and_abandons_the_result() {
    for state in [Live::Pending, Live::PendingUpdate, Live::Ready] {
        let mut l = ledger(1 << 20, 1 << 20);
        let mut t = textures(&l);
        let h = texture_4x4(&mut t, &mut l, state);
        let revision = t.revision(h).expect("live");
        let status = t.status(h).expect("live");
        let used = l.used();
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            t.update(
                &mut l,
                &NoPins,
                h,
                (0, 0),
                &image(1, 1, [1, 2, 3, 128]),
                |_, _| Ok(()),
                |gpu, region, bytes, ()| {
                    write_region(gpu, 4, region, bytes);
                    std::panic::resume_unwind(Box::new("apply panicked after writing"))
                },
            )
        }));
        assert!(unwound.is_err(), "{state:?}: the panic keeps unwinding");
        assert_eq!(
            &t.gpu(h).expect("live")[..4],
            &premultiply_texel([1, 2, 3, 128])
        );
        let abandoned = TextureOp {
            texture: h,
            op: revision + 1,
        };
        assert_eq!(
            t.revision(h),
            Ok(revision + 1),
            "{state:?}: the write is a change"
        );
        assert_eq!(
            t.take_damage(),
            [ResourceDamage {
                texture: h,
                revision: revision + 1
            }],
            "{state:?}"
        );
        assert_eq!(
            t.status(h),
            Ok(status),
            "{state:?}: the other operations decide"
        );
        let s = l.snapshot();
        assert_eq!((s.used, s.cpu_reserved), (used, 0), "{state:?}: ledger");
        for result in [Err(TextureFailure::Validation), Ok(())] {
            assert_eq!(t.resolve(abandoned, result), None, "{state:?}: abandoned");
            assert_eq!(t.status(h), Ok(status), "{state:?}");
            assert_eq!(t.revision(h), Ok(revision + 1), "{state:?}");
            assert!(t.take_damage().is_empty(), "{state:?}");
        }
    }
}

/// Tiêu chí (a), đúng kịch bản Codex wp-t1-r7: cập nhật A đang chờ; B ghi rồi panic; kết quả của B
/// tới trước; A báo lỗi ⇒ trạng thái cuối `Failed` theo lỗi của **A**, không có `Ready` sớm, không
/// mất lỗi của A. Chiều ngược: B báo lỗi, A `Ok` ⇒ `Ready` (lỗi của B không tính cho A).
#[test]
fn codex_r7_pending_update_and_panicking_update() {
    for (b_result, a_result, expected) in [
        (
            Ok(()),
            Err(TextureFailure::Validation),
            TextureStatus::Failed(TextureFailure::Validation),
        ),
        (
            Err(TextureFailure::OutOfMemory),
            Ok(()),
            TextureStatus::Ready,
        ),
        (
            Err(TextureFailure::OutOfMemory),
            Err(TextureFailure::Validation),
            TextureStatus::Failed(TextureFailure::Validation),
        ),
    ] {
        let case = format!("B {b_result:?}, A {a_result:?}");
        let mut l = ledger(1 << 20, 1 << 20);
        let mut t = textures(&l);
        let h = texture_4x4(&mut t, &mut l, Live::Ready);
        let a = update(&mut t, &mut l, h, (0, 0), &image(1, 1, [1; 4])).expect("A");
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            t.update(
                &mut l,
                &NoPins,
                h,
                (1, 0),
                &image(1, 1, [2; 4]),
                |_, _| Ok(()),
                |gpu, region, bytes, ()| {
                    write_region(gpu, 4, region, bytes);
                    std::panic::resume_unwind(Box::new("B panicked after writing"))
                },
            )
        }));
        assert!(unwound.is_err(), "{case}");
        let b = TextureOp {
            texture: h,
            op: a.op + 1,
        };
        assert_eq!(
            t.revision(h),
            Ok(b.op),
            "{case}: B's write bumped the revision"
        );
        t.take_damage();
        assert_eq!(
            t.resolve(b, b_result),
            None,
            "{case}: B's result is not A's"
        );
        assert_eq!(
            t.status(h),
            Ok(TextureStatus::Pending),
            "{case}: no early Ready"
        );
        let change = t.resolve(a, a_result).expect("A settles the texture");
        assert_eq!(change.status, expected, "{case}");
        assert_eq!(t.status(h), Ok(expected), "{case}");
        let damage = t.take_damage();
        if let TextureStatus::Failed(_) = expected {
            assert_eq!(
                change.revision,
                b.op + 1,
                "{case}: Failed bumps the revision"
            );
            assert_eq!(
                damage,
                [ResourceDamage {
                    texture: h,
                    revision: change.revision
                }],
                "{case}"
            );
        } else {
            assert_eq!(change.revision, b.op, "{case}: Ready keeps the revision");
            assert_eq!(damage, [], "{case}");
        }
    }
}

/// Lần tạo và hai cập nhật, kết quả về theo **mọi** thứ tự: đúng một sự kiện, ở kết quả cuối;
/// `Failed` theo lỗi **đầu tiên đã nhận**; grant của lần tạo commit khi kết quả **của lần tạo** về.
#[test]
fn results_settle_in_any_order_with_one_event() {
    const ORDERS: [[usize; 3]; 6] = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];
    let outcomes = [
        [Ok(()), Ok(()), Ok(())],
        [Err(TextureFailure::OutOfMemory), Ok(()), Ok(())],
        [Ok(()), Err(TextureFailure::Validation), Ok(())],
        [
            Ok(()),
            Err(TextureFailure::Validation),
            Err(TextureFailure::DeviceLost),
        ],
    ];
    for results in outcomes {
        for order in ORDERS {
            let case = format!("{results:?} in order {order:?}");
            let mut l = ledger(1 << 20, 1 << 20);
            let mut t = textures(&l);
            let h = texture_4x4(&mut t, &mut l, Live::Pending);
            let img = image(1, 1, [1; 4]);
            let ops = [
                op_of(h),
                update(&mut t, &mut l, h, (0, 0), &img).expect("update"),
                update(&mut t, &mut l, h, (1, 1), &img).expect("update"),
            ];
            t.take_damage();
            let revision = t.revision(h).expect("live");
            let mut first_failure = None;
            for (n, &i) in order.iter().enumerate() {
                let change = t.resolve(ops[i], results[i]);
                if i == 0 {
                    assert_eq!(l.reserved(), 0, "{case}: the creation result commits");
                } else if !order[..=n].contains(&0) {
                    assert_eq!(l.reserved(), 64, "{case}: only the creation result commits");
                }
                if let Err(failure) = results[i] {
                    first_failure.get_or_insert(failure);
                }
                if n < 2 {
                    assert_eq!(change, None, "{case}: result {n} is not the last");
                    assert_eq!(t.status(h), Ok(TextureStatus::Pending), "{case}");
                    continue;
                }
                let expected = first_failure.map_or(TextureStatus::Ready, TextureStatus::Failed);
                let change = change.expect("the last result reports");
                assert_eq!(change.status, expected, "{case}");
                let bumped = u64::from(first_failure.is_some());
                assert_eq!(change.revision, revision + bumped, "{case}");
                assert_eq!(t.take_damage().len() as u64, bumped, "{case}: damage");
            }
            for &op in &ops {
                assert_eq!(t.resolve(op, Ok(())), None, "{case}: settled");
            }
        }
    }
}

/// `Pending` đã biết lỗi (lần tạo lỗi, cập nhật còn chờ): công khai vẫn `Pending`, nên cập nhật
/// **được nhận** (trạng thái không bị đọc từ thông tin chưa công bố); kết cục `Failed` theo lỗi đầu.
#[test]
fn a_pending_texture_with_a_known_failure_still_accepts_updates() {
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures(&l);
    let h = texture_4x4(&mut t, &mut l, Live::Pending);
    let img = image(1, 1, [1; 4]);
    let a = update(&mut t, &mut l, h, (0, 0), &img).expect("A");
    assert_eq!(t.resolve(op_of(h), Err(TextureFailure::OutOfMemory)), None);
    assert_eq!(t.status(h), Ok(TextureStatus::Pending));
    let b = update(&mut t, &mut l, h, (1, 0), &img).expect("B is accepted");
    assert_eq!(t.resolve(a, Ok(())), None);
    let change = t.resolve(b, Ok(())).expect("event");
    assert_eq!(
        change.status,
        TextureStatus::Failed(TextureFailure::OutOfMemory)
    );
}

/// D8: texture `Failed` không cập nhật được (`InvalidHandle`), không closure nào chạy, không gì đổi.
#[test]
fn failed_texture_refuses_updates() {
    let mut l = ledger(1 << 20, 1 << 20);
    let other = ledger(1, 1);
    let mut t = textures(&l);
    let h = texture_4x4(&mut t, &mut l, Live::Failed);
    let before = everything(&t, h, &l, &other);
    for alpha in [255, 128] {
        let result = update_refused(&mut t, &mut l, h, (0, 0), &image(1, 1, [1, 2, 3, alpha]));
        assert!(matches!(result, Err(Error::InvalidHandle(_))), "{result:?}");
        assert_eq!(everything(&t, h, &l, &other), before);
        assert!(t.take_damage().is_empty());
    }
}

/// Kết quả không thuộc thao tác đang chờ nào bị bỏ, không đổi gì: định danh của texture khác (cùng
/// số), của kho khác, giả (số chưa cấp), trùng (đã nhận).
#[test]
fn foreign_duplicate_and_abandoned_results_are_ignored() {
    let mut l = ledger(1 << 20, 1 << 20);
    let other = ledger(1, 1);
    let mut t = textures(&l);
    let h = texture_4x4(&mut t, &mut l, Live::Ready);
    let g = texture_4x4(&mut t, &mut l, Live::Ready);
    let a = update(&mut t, &mut l, h, (0, 0), &image(1, 1, [1; 4])).expect("A");
    t.take_damage();
    let mut l2 = ledger(1 << 20, 1 << 20);
    let mut t2 = textures(&l2);
    let foreign_store = t2
        .create(&mut l2, &NoPins, &image(1, 1, [1; 4]), upload)
        .expect("create");
    let before = (everything(&t, h, &l, &other), everything(&t, g, &l, &other));
    for forged in [
        TextureOp {
            texture: g,
            op: a.op,
        },
        TextureOp {
            texture: foreign_store.texture(),
            op: a.op,
        },
        TextureOp {
            texture: h,
            op: a.op + 1,
        },
        op_of(h),
    ] {
        for result in [Ok(()), Err(TextureFailure::Validation)] {
            assert_eq!(t.resolve(forged, result), None, "{forged:?}");
            assert_eq!(
                (everything(&t, h, &l, &other), everything(&t, g, &l, &other)),
                before,
                "{forged:?}"
            );
            assert!(t.take_damage().is_empty());
        }
    }
    assert!(t.resolve(a, Ok(())).is_some(), "A still settles");
    assert_eq!(
        t.resolve(a, Err(TextureFailure::Validation)),
        None,
        "duplicate"
    );
    assert_eq!(t.status(h), Ok(TextureStatus::Ready));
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
    epoch: u64,
    alive: std::rc::Rc<std::cell::Cell<bool>>,
}

impl MTexture {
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

/// Texture đã huỷ mà chủ còn giữ phần GPU: giá trị, bản ghi giải phóng, cờ sống của đối tượng.
type HeldTexture = (
    Destroyed<FakeGpu>,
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
    let mut t = Textures::<FakeGpu>::new(next_renderer_id(), MAX_DIM, &l);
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
                        Ok(FakeGpu(object))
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
                if let Ok(handle) = result.map(remember) {
                    live.push(MTexture {
                        handle,
                        bytes,
                        created: None,
                        create_failure: TextureFailure::OutOfMemory,
                        epoch: current,
                        alive,
                    });
                }
            }
            // Kết quả tạo (cả cho texture đã có kết quả: phải bị bỏ, không đổi gì).
            25..=49 if !live.is_empty() => {
                let i = rng.below(live.len() as u64) as usize;
                let m = &mut live[i];
                let failure = [
                    TextureFailure::OutOfMemory,
                    TextureFailure::Validation,
                    TextureFailure::DeviceLost,
                ][rng.below(3) as usize];
                let ok = rng.chance(75);
                let result = if ok { Ok(()) } else { Err(failure) };
                let revision = t.revision(m.handle).expect("live");
                let change = t.resolve(op_of(m.handle), result);
                assert_eq!(
                    change.is_some(),
                    m.created.is_none(),
                    "{context}: one event per creation"
                );
                if m.created.is_none() {
                    m.created = Some(ok);
                    m.create_failure = failure;
                } else {
                    assert_eq!(
                        t.revision(m.handle),
                        Ok(revision),
                        "{context}: a late result changes nothing"
                    );
                }
            }
            // Huỷ (20%, ở **mọi** trạng thái: thử nhầm sổ trước, phải bị từ chối và không đổi gì).
            50..=59 if !live.is_empty() => {
                let i = rng.below(live.len() as u64) as usize;
                if rng.chance(20) {
                    let h = live[i].handle;
                    let state = |t: &Textures<FakeGpu>, l: &ResourceLedger, o: &ResourceLedger| {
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
            let expected = match m.created {
                None => TextureStatus::Pending,
                Some(false) => TextureStatus::Failed(m.create_failure),
                Some(true) => TextureStatus::Ready,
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
/// thể thất bại (bảng texture đầy, bảng sổ đầy, CPU tạm, ngân sách, `make` lỗi, kết quả GPU của lần
/// tạo lỗi hoặc tới muộn, mất device với chỉ số submit đặt lại, callback muộn, nhầm sổ khi tạo, huỷ
/// và thả). Sau mỗi bước: `used` bằng đúng mô hình, không nhỏ hơn bộ nhớ GPU còn bị giữ, trạng thái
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
    // Tách chi phí: cùng phép nhân vào bộ đệm đã chạm sẵn (dùng lại), và chỉ cấp + chạm 4 MiB mới.
    let luts = luts();
    let texels = img.rgba().as_chunks::<4>().0;
    let mut reused: Vec<[u8; 4]> = Vec::with_capacity(texels.len());
    reused.extend(texels.iter().copied());
    let (mut hot, mut fresh) = (Vec::new(), Vec::new());
    for _ in 0..21 {
        let start = SystemClock.now();
        reused.clear();
        reused.extend(texels.iter().map(|t| luts.premultiply(*t)));
        std::hint::black_box(&reused);
        hot.push(SystemClock.now() - start);
        let start = SystemClock.now();
        let touched = vec![1u8; texels.len() * 4];
        std::hint::black_box(&touched);
        fresh.push(SystemClock.now() - start);
    }
    hot.sort();
    fresh.sort();
    println!(
        "premultiply_report: sequential table pass into a touched buffer p50 {:.3} ms; fresh 4 MiB allocate + touch p50 {:.3} ms",
        hot[10].as_secs_f64() * 1e3,
        fresh[10].as_secs_f64() * 1e3
    );
}

// ---- Hàng báo cáo và trần damage (WP-T3 t3b, `changes/WP-T3.md` mục 4.3) ----

/// Mọi báo cáo có trong hàng lúc gọi.
fn reports(t: &mut Textures<Vec<u8>>) -> Vec<(TextureHandle, TextureStatus)> {
    let until = t.report_mark();
    std::iter::from_fn(|| t.next_report(until))
        .map(|c| (c.texture, c.status))
        .collect()
}

/// T03 (V15, E1): mỗi texture có tối đa một báo cáo chờ, dù phân giải bao nhiêu lần; báo cáo mang trạng thái và revision lúc
/// lấy; báo cáo sinh sau mốc để cho lượt sau (E4).
#[test]
fn reports_coalesce_to_one_per_texture() {
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures(&l);
    let img = image(1, 1, [1, 2, 3, 255]);
    let a = create(&mut t, &mut l, &img).expect("create");
    let b = create(&mut t, &mut l, &img).expect("create");
    for h in [a, b] {
        let update = update(&mut t, &mut l, h, (0, 0), &img).expect("update");
        assert_eq!(t.resolve(op_of(h), Ok(())), None);
        assert_eq!(t.reports_len(), (usize::from(h == b), usize::from(h == b)));
        assert!(t.resolve(update, Ok(())).is_some());
    }
    // Chưa ai lấy: phân giải tiếp không thêm báo cáo, và lỗi tới sau là trạng thái được báo.
    let failing = update(&mut t, &mut l, a, (0, 0), &img).expect("update");
    t.resolve(failing, Err(TextureFailure::OutOfMemory));
    assert_eq!(t.reports_len(), (2, 2));
    let until = t.report_mark();
    let revision = t.revision(a).expect("live");
    assert_eq!(
        t.next_report(until),
        Some(StatusChange {
            texture: a,
            status: TextureStatus::Failed(TextureFailure::OutOfMemory),
            revision,
        })
    );
    // Trong lượt: `b` (chưa lấy) đổi thì vẫn một báo cáo ở lượt này; `c` sinh sau mốc thì để lượt sau.
    let again = update(&mut t, &mut l, b, (0, 0), &img).expect("update");
    t.resolve(again, Ok(()));
    let c = create(&mut t, &mut l, &img).expect("create");
    t.resolve(op_of(c), Ok(()));
    assert_eq!(t.next_report(until).map(|r| r.texture), Some(b));
    // `b` đã lấy trong lượt này rồi lại đổi: báo cáo mới cũng để lượt sau.
    let again = update(&mut t, &mut l, b, (0, 0), &img).expect("update");
    t.resolve(again, Ok(()));
    assert_eq!(t.next_report(until), None);
    assert_eq!(
        reports(&mut t),
        [(c, TextureStatus::Ready), (b, TextureStatus::Ready)]
    );
    assert_eq!(reports(&mut t), []);
}

/// T04 (V15, E2): không báo cáo nào cho tay cầm đã huỷ; texture lại `Pending` thì báo cáo cũ bị bỏ và lần phân giải sau báo
/// lại. Tạo, phân giải rồi huỷ mãi mà không ai lấy: hàng không lớn theo số vòng.
#[test]
fn reports_skip_destroyed_and_pending_textures() {
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures(&l);
    let img = image(1, 1, [1, 2, 3, 255]);
    let [a, b, c] = [(); 3].map(|()| create(&mut t, &mut l, &img).expect("create"));
    for h in [a, b, c] {
        t.resolve(op_of(h), Ok(()));
    }
    let pending = update(&mut t, &mut l, a, (0, 0), &img).expect("update");
    t.destroy(&mut l, b, 1)
        .expect("destroy")
        .release(&mut l)
        .expect("release");
    assert_eq!(reports(&mut t), [(c, TextureStatus::Ready)]);
    t.resolve(pending, Err(TextureFailure::Validation));
    assert_eq!(
        reports(&mut t),
        [(a, TextureStatus::Failed(TextureFailure::Validation))]
    );
    // Hàng có `c` sống; mọi texture khác sinh, phân giải rồi huỷ.
    let again = update(&mut t, &mut l, c, (0, 0), &img).expect("update");
    t.resolve(again, Ok(()));
    for cycle in 0..10_000 {
        let h = create(&mut t, &mut l, &img).expect("create");
        t.resolve(op_of(h), Ok(()));
        t.destroy(&mut l, h, 1)
            .expect("destroy")
            .release(&mut l)
            .expect("release");
        l.complete_up_to(0, 1);
        let (live, physical) = t.reports_len();
        assert_eq!(live, 1, "cycle {cycle}");
        assert!(physical < 2 * live + 1, "cycle {cycle}: {physical}");
    }
    assert_eq!(reports(&mut t), [(c, TextureStatus::Ready)]);
}

/// T05 (V16, D1): phân giải và lấy báo cáo không lấy damage: mọi mục còn nguyên cho lần thử vẽ kế tiếp, gồm mục của `Failed`.
#[test]
fn settling_without_a_frame_keeps_damage() {
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures(&l);
    let ready = texture_4x4(&mut t, &mut l, Live::PendingUpdate);
    let img = image(1, 1, [1, 2, 3, 255]);
    let updated = update(&mut t, &mut l, ready, (0, 0), &img).expect("update");
    let broken = create(&mut t, &mut l, &img).expect("create");
    let created = t.revision(broken).expect("live");
    t.resolve(updated, Ok(()));
    let failed = t
        .resolve(op_of(broken), Err(TextureFailure::Validation))
        .expect("settled");
    assert!(failed.revision > created);
    assert_eq!(reports(&mut t).len(), 1, "`ready` still has one operation");
    let entry = |texture, revision| ResourceDamage { texture, revision };
    assert_eq!(
        t.take_damage(),
        [
            entry(ready, updated.op),
            entry(broken, created),
            entry(broken, failed.revision)
        ]
    );
}

/// T06 (D2): texture sống không giữ quá `1 + MAX_OUTSTANDING_OPS` mục damage dù không khung nào được vẽ; mục mới nhất luôn còn;
/// texture đứng yên giữ mục của nó; danh sách vật lý < 2 × phần còn giữ. Huỷ: texture sinh sau lần lấy trước không để lại mục
/// nào, texture cũ giữ các mục đang chờ cộng một mục huỷ. Lần lấy đặt lại số đếm.
#[test]
fn damage_stays_bounded_without_frames() {
    const CAP: usize = 1 + MAX_OUTSTANDING_OPS;
    let mut l = ledger(1 << 20, 1 << 20);
    let mut t = textures(&l);
    let img = image(1, 1, [1, 2, 3, 255]);
    let still = texture_4x4(&mut t, &mut l, Live::Ready);
    let storm = texture_4x4(&mut t, &mut l, Live::Ready);
    let young = create(&mut t, &mut l, &img).expect("create");
    t.resolve(op_of(young), Ok(()));
    let quiet = update(&mut t, &mut l, still, (0, 0), &img).expect("update");
    let mut waiting = [0, 1];
    for i in 0..3 * CAP + 7 {
        for (h, n) in [storm, young].into_iter().zip(&mut waiting) {
            let op = update(&mut t, &mut l, h, (0, 0), &img).expect("update");
            t.resolve(op, Ok(()));
            *n = if *n == CAP { 1 } else { *n + 1 };
        }
        assert_eq!(t.damage_len(), 1 + waiting[0] + waiting[1], "write {i}");
        assert!(t.damage_footprint() < 2 * t.damage_len(), "write {i}");
    }
    t.destroy(&mut l, young, 1)
        .expect("destroy")
        .release(&mut l)
        .expect("release");
    assert_eq!(t.damage_len(), 1 + waiting[0], "nothing of `young` is left");
    let last = t.revision(storm).expect("live");
    let destroyed = t.destroy(&mut l, storm, 1).expect("destroy");
    let damage = t.take_damage();
    assert_eq!(damage.len(), 1 + waiting[0] + 1);
    assert!(damage.is_sorted_by_key(|d| d.revision), "write order");
    let of = |h| {
        damage
            .iter()
            .filter(move |d| d.texture == h)
            .map(|d| d.revision)
    };
    assert_eq!(of(still).collect::<Vec<_>>(), [quiet.op]);
    assert_eq!(of(young).count(), 0);
    let storm: Vec<u64> = of(storm).collect();
    assert_eq!(storm[storm.len() - 2..], [last, destroyed.revision()]);
    // Sau lần lấy, số đếm của `still` bắt đầu lại: đúng `CAP` lần ghi nữa vẫn giữ đủ.
    for _ in 0..CAP {
        let op = update(&mut t, &mut l, still, (0, 0), &img).expect("update");
        t.resolve(op, Ok(()));
    }
    assert_eq!(t.damage_len(), CAP);
}

/// `ByTexture::keep_last`, `remove` và `take_of` xen nhau ngẫu nhiên so với danh sách ngây thơ (nén ngay): cùng phần tử, cùng thứ tự; độ
/// dài vật lý < 2 × phần sống; tổng số phần tử các lần nén duyệt ≤ 2 × số lần ghi (O(1) khấu hao).
#[test]
fn by_texture_matches_an_eagerly_compacted_list() {
    for seed in [5u64, 77, 0xBEEF] {
        let mut rng = TexRng(seed);
        let mut list = ByTexture::default();
        let mut naive: Vec<(TextureHandle, u32)> = Vec::new();
        let mut alive: Vec<TextureHandle> = Vec::new();
        let mut next = 0;
        for write in 0..20_000u32 {
            if alive.len() < 3 || (alive.len() < 40 && rng.chance(20)) {
                alive.push(TextureHandle::fake(next));
                next += 1;
            }
            // Lệch về hai texture đầu: chúng ghi liên tục cạnh các texture gần như đứng yên.
            let i = if rng.chance(80) {
                rng.below(2)
            } else {
                rng.below(alive.len() as u64)
            } as usize;
            let h = alive[i];
            let count = naive.iter().filter(|(t, _)| *t == h).count();
            list.push(h, write);
            naive.push((h, write));
            if count >= 6 {
                list.keep_last(h, count);
                naive.retain(|&(t, n)| t != h || n == write);
            } else if rng.chance(4) {
                list.remove(h, count + 1);
                naive.retain(|(t, _)| *t != h);
                alive.swap_remove(i);
            } else if rng.chance(4) {
                // Lấy ra rồi ghi tiếp được, khác `remove`.
                let of_h: Vec<u32> = naive.iter().filter(|e| e.0 == h).map(|e| e.1).collect();
                assert_eq!(list.take_of(h, count + 1), of_h, "write {write}");
                assert_eq!(list.take_of(h, 0), [0u32; 0], "write {write}");
                naive.retain(|(t, _)| *t != h);
            }
            assert_eq!(list.len(), naive.len(), "seed {seed} write {write}");
            assert!(list.footprint() < 2 * list.len().max(1), "write {write}");
            if rng.below(3_000) == 0 {
                let expected: Vec<u32> = naive.drain(..).map(|(_, n)| n).collect();
                assert_eq!(list.take(), expected, "seed {seed} write {write}");
            }
        }
        assert!(list.scanned() <= 2 * 20_000, "{}", list.scanned());
        let expected: Vec<u32> = naive.into_iter().map(|(_, n)| n).collect();
        assert_eq!(list.take(), expected);
    }
}

/// Kho mới có `n` texture 1×1 và thao tác tạo của chúng, chưa phân giải; mỗi texture còn một mục damage.
fn settled_store(n: usize) -> (Textures<Vec<u8>>, ResourceLedger, Vec<TextureOp>) {
    let mut l = ledger(1 << 40, 1 << 40);
    let mut t = textures(&l);
    let img = image(1, 1, [1, 2, 3, 255]);
    let ops: Vec<TextureOp> = (0..n)
        .map(|_| t.create(&mut l, &NoPins, &img, upload).expect("create"))
        .collect();
    (t, l, ops)
}

/// T09, số đo P9 của `changes/WP-T3.md` (không phải cổng CI): thời gian mỗi lần đổi revision khi một texture được cập nhật liên
/// tục, không lấy damage, cạnh N texture đứng yên (mỗi cái còn một mục). Ngưỡng: tỉ lệ N = 100k / N = 1k ≤ 2.
/// `cargo test --release -p macon-engine --lib damage_compaction_cost_timing -- --ignored --nocapture`.
#[test]
#[ignore = "đo, chạy tay (release)"]
fn damage_compaction_cost_timing() {
    const WRITES: usize = 400_000;
    let run = |n: usize| {
        let (mut t, mut l, ops) = settled_store(n);
        let img = image(1, 1, [1, 2, 3, 255]);
        let hot = ops[0].texture();
        t.resolve(ops[0], Ok(()));
        let scanned = t.damage_scanned();
        let start = std::time::Instant::now();
        for _ in 0..WRITES {
            let op = update(&mut t, &mut l, hot, (0, 0), &img).expect("update");
            t.resolve(op, Ok(()));
        }
        let ns = start.elapsed().as_secs_f64() * 1e9 / WRITES as f64;
        (ns, (t.damage_scanned() - scanned) as f64 / WRITES as f64)
    };
    run(1_000);
    let mut best = [(f64::INFINITY, 0.0); 2];
    for round in 0..10 {
        for i in [round % 2, 1 - round % 2] {
            let (ns, scanned) = run([1_000, 100_000][i]);
            best[i] = (best[i].0.min(ns), scanned);
        }
    }
    let ratio = best[1].0 / best[0].0;
    println!(
        "damage_compaction: N=1k {:.1} ns ({:.2} scanned) N=100k {:.1} ns ({:.2} scanned) per write; ratio {ratio:.2}, P9 (<= 2): {}",
        best[0].0,
        best[0].1,
        best[1].0,
        best[1].1,
        if ratio <= 2.0 { "met" } else { "NOT MET" }
    );
}

/// T10, số đo P5 của `changes/WP-T3.md` (không phải cổng CI): phân giải N thao tác rồi lấy N báo cáo. Ngưỡng: tỉ lệ 100k/10k ≤ 14.
/// `cargo test --release -p macon-engine --lib texture_report_cost_timing -- --ignored --nocapture`.
#[test]
#[ignore = "đo, chạy tay (release)"]
fn texture_report_cost_timing() {
    let run = |n: usize| {
        let (mut t, _l, ops) = settled_store(n);
        let start = std::time::Instant::now();
        for &op in &ops {
            t.resolve(op, Ok(()));
        }
        let until = t.report_mark();
        let taken = std::iter::from_fn(|| t.next_report(until)).count();
        let ms = start.elapsed().as_secs_f64() * 1e3;
        assert_eq!(taken, n);
        ms
    };
    run(10_000);
    let mut best = [f64::INFINITY; 2];
    for round in 0..14 {
        for i in [round % 2, 1 - round % 2] {
            best[i] = best[i].min(run([10_000, 100_000][i]));
        }
    }
    let ratio = best[1] / best[0];
    println!(
        "texture_report: 10k {:.3} ms, 100k {:.3} ms; ratio {ratio:.2}, P5 (<= 14): {}",
        best[0],
        best[1],
        if ratio <= 14.0 { "met" } else { "NOT MET" }
    );
}
