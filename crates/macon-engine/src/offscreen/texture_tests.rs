//! Texture của ứng dụng trên adapter thật (lavapipe/WARP; `MACON_REQUIRE_GPU=1` ở CI): V4, V5, V6
//! của ADR 0013, ngân sách, kết quả GPU thật gắn với từng thao tác (lỗi validation thật tiêm trong
//! scope của thao tác), hợp đồng của `make` thật, 1.000 vòng tạo/huỷ, 100.000 vòng tạo/huỷ không
//! vẽ. Bảng: `changes/WP-T2.md` mục 1.
//!
//! Mỗi test bật `test_watchdog` ở dòng đầu (Codex wpt2-r1 #2): treo trong driver hay chờ khoá GPU quá
//! hạn thì `abort()` kèm thông báo `HANG:` thay vì giữ khoá GPU tới timeout của job. Chờ GPU trong
//! test có hạn ([`GPU_WAIT`]) và thất bại kèm thông điệp khi quá hạn.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

use super::*;
use crate::gpu::{Fault, FaultPoint, arm_fault};
use crate::graphics::texture::{
    ResourceDamage, StatusChange, TextureFailure, TextureStatus, upload_pixels,
};

/// Hạn của một lần chờ GPU trong test (chép, map buffer).
const GPU_WAIT: Duration = Duration::from_secs(60);

/// Chờ GPU xong mọi việc đã gửi, có hạn [`GPU_WAIT`]: quá hạn ⇒ panic kèm thông điệp.
fn wait_gpu(device: &wgpu::Device) {
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(GPU_WAIT),
        })
        .unwrap_or_else(|e| panic!("the GPU did not finish within {GPU_WAIT:?}: {e}"));
}

pub(super) fn renderer() -> Option<OffscreenRenderer> {
    match OffscreenRenderer::new(OffscreenConfig::new().with_prefer_software(true)) {
        Ok(renderer) => Some(renderer),
        Err(e @ Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
            eprintln!("SKIPPED: {e}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

pub(super) fn image(width: u32, height: u32, texel: [u8; 4]) -> DecodedImage {
    DecodedImage::from_rgba8(width, height, texel.repeat((width * height) as usize)).expect("image")
}

/// Ảnh có đủ loại texel: đục, alpha 0, alpha lẻ.
fn mixed(width: u32, height: u32) -> DecodedImage {
    let rgba = (0..width * height)
        .flat_map(|i| {
            let alpha = [255, 0, 1, 64, 128, 200, 254][(i % 7) as usize];
            [(i * 37) as u8, (i * 91) as u8, (255 - i) as u8, alpha]
        })
        .collect();
    DecodedImage::from_rgba8(width, height, rgba).expect("image")
}

/// Các lần chuyển trạng thái và bản ghi damage mà đầu một lần thử vẽ thấy.
struct Published {
    changes: Vec<StatusChange>,
    damage: Vec<ResourceDamage>,
}

/// Đầu một lần thử vẽ (không vẽ): phân giải, lấy damage, rồi lấy mọi báo cáo chờ.
fn publish(r: &mut OffscreenRenderer) -> Published {
    let _gpu = lock_gpu();
    let damage = r.gpu.open_texture_attempt();
    Published {
        changes: reports(r),
        damage,
    }
}

/// Mọi báo cáo trạng thái đang chờ.
fn reports(r: &mut OffscreenRenderer) -> Vec<StatusChange> {
    let until = r.gpu.textures.report_mark();
    std::iter::from_fn(|| r.gpu.next_texture_report(until)).collect()
}

/// Một lần vẽ nhỏ: phân giải kết quả GPU của thao tác texture, rồi GPU rảnh (byte đã huỷ về sổ).
pub(super) fn frame(r: &mut OffscreenRenderer) {
    r.render(
        &DisplayList::new(),
        Size::new(4.0, 4.0),
        1.0,
        Color::BLACK,
        None,
    )
    .expect("render");
}

fn status(r: &OffscreenRenderer, texture: TextureHandle) -> TextureStatus {
    r.texture_info(texture).expect("live").status
}

pub(super) fn held(r: &OffscreenRenderer) -> u64 {
    r.resource_stats().gpu_bytes_held
}

/// Đọc ngược nội dung texture (V4: chỉ test, qua bản chép GPU → buffer).
fn read_texture(r: &OffscreenRenderer, texture: TextureHandle) -> Vec<u8> {
    let _gpu = lock_gpu();
    let core = &r.gpu.core;
    let gpu_texture = r.gpu.textures.gpu_texture(texture).expect("live");
    let (width, height) = (gpu_texture.width(), gpu_texture.height());
    let padded = padded_bytes_per_row(width);
    let buffer = core.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("texture readback"),
        size: u64::from(padded) * u64::from(height),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = core
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.copy_texture_to_buffer(
        gpu_texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    core.queue.submit([encoder.finish()]);
    let (sender, receiver) = mpsc::channel();
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
    wait_gpu(&core.device);
    receiver
        .recv_timeout(GPU_WAIT)
        .unwrap_or_else(|e| panic!("no map callback within {GPU_WAIT:?}: {e}"))
        .expect("map");
    let view = buffer.slice(..).get_mapped_range().expect("mapped");
    unpad_rows(&view, width, height, padded)
}

/// V4: byte đọc ngược **bằng tuyệt đối** byte đã nhân alpha trên CPU (premultiplied tuyến tính, cùng
/// bảng tra), cho lần tạo và cho vùng cập nhật; phần ngoài vùng giữ nguyên. Trạng thái `Pending` tới
/// lần vẽ kế tiếp, rồi `Ready`; byte vào `gpu_bytes_held` đúng `w × h × 4`.
#[test]
fn offscreen_texture_upload_reads_back_premultiplied_bytes() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let before = held(&r);
    let img = mixed(13, 5);
    let texture = r.create_texture(&img).expect("create");
    assert_eq!(held(&r), before + 13 * 5 * 4);
    assert_eq!(status(&r, texture), TextureStatus::Pending);
    let expected = upload_pixels(&img).expect("cpu").bytes().to_vec();
    assert_eq!(read_texture(&r, texture), expected, "creation upload");
    frame(&mut r);
    assert_eq!(status(&r, texture), TextureStatus::Ready);
    // Cập nhật vùng 3×2 tại (4, 1).
    let patch = mixed(3, 2);
    r.update_texture(texture, (4, 1), &patch).expect("update");
    assert_eq!(status(&r, texture), TextureStatus::Pending);
    let mut expected = expected;
    let patch_bytes = upload_pixels(&patch).expect("cpu").bytes().to_vec();
    for row in 0..2usize {
        let dst = ((1 + row) * 13 + 4) * 4;
        expected[dst..dst + 12].copy_from_slice(&patch_bytes[row * 12..row * 12 + 12]);
    }
    assert_eq!(read_texture(&r, texture), expected, "update upload");
    frame(&mut r);
    assert_eq!(status(&r, texture), TextureStatus::Ready);
    r.destroy_texture(texture).expect("destroy");
    frame(&mut r);
    assert_eq!(held(&r), before, "the bytes are back after the GPU is done");
}

/// V5: tay cầm đã huỷ và của bộ vẽ khác ⇒ `InvalidHandle` cho mọi thao tác; cạnh vượt giới hạn
/// device ⇒ `InvalidSize`; vùng cập nhật ngoài texture ⇒ `InvalidSize`; 0 panic, không gì đổi.
#[test]
fn offscreen_texture_invalid_handles_and_sizes() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let Some(mut other) = renderer() else { return };
    let max = r.max_texture_dimension();
    assert!(max >= 2048, "{max}");
    let before = held(&r);
    for (w, h) in [(max + 1, 1), (1, max + 1)] {
        let result = r.create_texture(&image(w, h, [1, 2, 3, 255]));
        assert!(
            matches!(result, Err(Error::InvalidSize(_))),
            "{w}x{h}: {result:?}"
        );
    }
    assert_eq!(held(&r), before);
    let texture = r
        .create_texture(&image(4, 4, [1, 2, 3, 255]))
        .expect("create");
    let result = r.update_texture(texture, (3, 0), &image(2, 1, [0; 4]));
    assert!(matches!(result, Err(Error::InvalidSize(_))), "{result:?}");
    let foreign = other.create_texture(&image(4, 4, [1; 4])).expect("create");
    let dead = r.create_texture(&image(2, 2, [1; 4])).expect("create");
    r.destroy_texture(dead).expect("destroy");
    for handle in [foreign, dead] {
        assert!(matches!(
            r.texture_info(handle),
            Err(Error::InvalidHandle(_))
        ));
        assert!(matches!(
            r.update_texture(handle, (0, 0), &image(1, 1, [0; 4])),
            Err(Error::InvalidHandle(_))
        ));
        assert!(matches!(
            r.destroy_texture(handle),
            Err(Error::InvalidHandle(_))
        ));
    }
    assert_eq!(status(&other, foreign), TextureStatus::Pending, "untouched");
    frame(&mut r);
    assert_eq!(held(&r), before + 64);
}

/// Ngân sách: texture dùng chung `ResourceBudget` với `render`; đúng biên được, +1 byte ⇒ `Budget`,
/// không gì đổi.
#[test]
fn offscreen_texture_budget_is_exact() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let base = held(&r);
    r.set_budget(ResourceBudget::new(base + 63, 1 << 20));
    let result = r.create_texture(&image(4, 4, [1, 2, 3, 255]));
    assert!(matches!(result, Err(Error::Budget(_))), "{result:?}");
    assert_eq!(held(&r), base);
    r.set_budget(ResourceBudget::new(base + 64, 1 << 20));
    let texture = r
        .create_texture(&image(4, 4, [1, 2, 3, 255]))
        .expect("exactly the budget");
    assert_eq!(held(&r), base + 64);
    // CPU tạm của ảnh có alpha cũng theo ngân sách: 16 byte cần, 15 có.
    r.set_budget(ResourceBudget::new(1 << 30, 15));
    let result = r.update_texture(texture, (0, 0), &image(2, 2, [1, 2, 3, 128]));
    assert!(matches!(result, Err(Error::Budget(_))), "{result:?}");
    r.set_budget(ResourceBudget::new(1 << 30, 16));
    r.update_texture(texture, (0, 0), &image(2, 2, [1, 2, 3, 128]))
        .expect("exactly the CPU budget");
}

/// Kết quả GPU thật gắn với **từng** thao tác: lỗi validation thật gây trong scope của một lần tạo
/// (hay một cập nhật) chỉ làm **chính** texture đó `Failed(Validation)` ở lần vẽ kế tiếp; texture tạo
/// và cập nhật trong cùng khung mà không lỗi thành `Ready`.
#[test]
fn offscreen_texture_injected_errors_are_attributed_to_their_operation() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let clean = r.create_texture(&image(4, 4, [1; 4])).expect("create");
    arm_fault(FaultPoint::Make, Fault::Validation);
    let broken = r.create_texture(&image(4, 4, [2; 4])).expect("accepted");
    let after = r.create_texture(&image(4, 4, [3; 4])).expect("create");
    frame(&mut r);
    assert_eq!(status(&r, clean), TextureStatus::Ready);
    assert_eq!(
        status(&r, broken),
        TextureStatus::Failed(TextureFailure::Validation)
    );
    assert_eq!(status(&r, after), TextureStatus::Ready);
    // Cập nhật: lỗi trong scope của cập nhật của `after`, không của `clean` cập nhật cùng khung.
    r.update_texture(clean, (0, 0), &image(1, 1, [9; 4]))
        .expect("update");
    arm_fault(FaultPoint::ApplyAfterWrite, Fault::Validation);
    r.update_texture(after, (0, 0), &image(1, 1, [9; 4]))
        .expect("accepted");
    r.update_texture(clean, (1, 1), &image(1, 1, [9; 4]))
        .expect("update");
    frame(&mut r);
    assert_eq!(status(&r, clean), TextureStatus::Ready);
    assert_eq!(
        status(&r, after),
        TextureStatus::Failed(TextureFailure::Validation)
    );
    // `Failed` không cập nhật được; huỷ vẫn được.
    assert!(matches!(
        r.update_texture(after, (0, 0), &image(1, 1, [0; 4])),
        Err(Error::InvalidHandle(_))
    ));
    for texture in [clean, broken, after] {
        r.destroy_texture(texture).expect("destroy");
    }
}

/// Codex wpt2-r2 #3: OOM **tất định** trên mọi adapter. Tiêm "hết bộ nhớ" vào kết quả error scope của
/// đúng một thao tác (`Fault::OutOfMemory`, chỉ `cfg(test)`), nên lỗi đi qua đúng đường phân loại và
/// phân giải của OOM thật (`classify`, `settle`). Lần tạo thứ hai trong ba ⇒ `Ok(handle)`; lần công
/// bố kế tiếp: đúng một sự kiện `Failed(OutOfMemory)` và đó là của chính texture đó, hai texture kia
/// `Ready`; byte của texture lỗi vẫn trong sổ tới khi huỷ. Cập nhật cũng vậy. Huỷ hết trả mọi byte.
#[test]
fn offscreen_texture_injected_out_of_memory_fails_only_its_texture() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let base = held(&r);
    let first = r.create_texture(&image(4, 4, [1; 4])).expect("create");
    arm_fault(FaultPoint::Make, Fault::OutOfMemory);
    let broken = r.create_texture(&image(4, 4, [2; 4])).expect("accepted");
    let last = r.create_texture(&image(4, 4, [3; 4])).expect("create");
    let published = publish(&mut r);
    let failed: Vec<_> = published
        .changes
        .iter()
        .filter(|c| c.status != TextureStatus::Ready)
        .map(|c| (c.texture, c.status))
        .collect();
    assert_eq!(
        failed,
        [(broken, TextureStatus::Failed(TextureFailure::OutOfMemory))]
    );
    assert_eq!(published.changes.len(), 3, "{:?}", published.changes);
    assert_eq!(status(&r, first), TextureStatus::Ready);
    assert_eq!(status(&r, last), TextureStatus::Ready);
    assert_eq!(
        held(&r),
        base + 3 * 64,
        "the failed texture keeps its bytes"
    );
    // Cập nhật: OOM trong scope của cập nhật của `last`, không của `first` cập nhật cùng khung.
    r.update_texture(first, (0, 0), &image(1, 1, [9; 4]))
        .expect("update");
    arm_fault(FaultPoint::ApplyAfterWrite, Fault::OutOfMemory);
    r.update_texture(last, (0, 0), &image(1, 1, [9; 4]))
        .expect("accepted");
    let published = publish(&mut r);
    let changes: Vec<_> = published
        .changes
        .iter()
        .map(|c| (c.texture, c.status))
        .collect();
    assert_eq!(
        changes,
        [
            (first, TextureStatus::Ready),
            (last, TextureStatus::Failed(TextureFailure::OutOfMemory))
        ]
    );
    for texture in [first, broken, last] {
        r.destroy_texture(texture).expect("destroy");
    }
    frame(&mut r);
    assert_eq!(held(&r), base);
}

/// Hợp đồng của `make` thật (tiêu chí (d)): `make` panic sau khi đã tạo đối tượng GPU, trước khi
/// ghi ⇒ unwind tiếp tục; không còn texture, byte, grant hay ô nào; scope của lần tạo đã tự pop (lần
/// vẽ kế tiếp không thấy lỗi lạ); bộ vẽ dùng tiếp được.
#[test]
fn offscreen_texture_make_panic_leaves_nothing() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let kept = r.create_texture(&image(4, 4, [1; 4])).expect("create");
    let before = (
        held(&r),
        r.gpu.textures.len(),
        r.gpu.textures.ledger().snapshot(),
    );
    arm_fault(FaultPoint::Make, Fault::Panic);
    let unwound = catch_unwind(AssertUnwindSafe(|| {
        r.create_texture(&image(8, 8, [1, 2, 3, 128]))
    }));
    assert!(unwound.is_err(), "the panic keeps unwinding");
    assert_eq!(
        (
            held(&r),
            r.gpu.textures.len(),
            r.gpu.textures.ledger().snapshot()
        ),
        before,
        "nothing is left of the panicked creation"
    );
    frame(&mut r);
    assert_eq!(status(&r, kept), TextureStatus::Ready);
    let next = r
        .create_texture(&image(8, 8, [1, 2, 3, 128]))
        .expect("usable");
    frame(&mut r);
    assert_eq!(status(&r, next), TextureStatus::Ready);
}

/// Tiêu chí (a) với GPU thật (kịch bản Codex wp-t1-r7): A được nhận nhưng lỗi validation thật trong
/// scope của A; B ghi thật rồi panic (kết quả của B bị bỏ, nội dung của B vẫn tới GPU). Lần công bố
/// kế tiếp: `Failed(Validation)` của **A**, đúng một sự kiện, không có `Ready`. Revision: A +1, B +1
/// (đã ghi), `Failed` +1, mỗi lần đúng một mục damage ở chỗ kho thật lấy damage.
#[test]
fn offscreen_texture_update_a_pending_b_panics() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let texture = r
        .create_texture(&image(4, 4, [10, 10, 10, 255]))
        .expect("create");
    frame(&mut r);
    assert_eq!(reports(&mut r).len(), 1, "the creation");
    let r0 = r.gpu.textures.revision(texture).expect("live");
    arm_fault(FaultPoint::ApplyAfterWrite, Fault::Validation);
    r.update_texture(texture, (0, 0), &image(1, 1, [20, 20, 20, 255]))
        .expect("A is accepted");
    arm_fault(FaultPoint::ApplyAfterWrite, Fault::Panic);
    let unwound = catch_unwind(AssertUnwindSafe(|| {
        r.update_texture(texture, (1, 0), &image(1, 1, [30, 30, 30, 255]))
    }));
    assert!(unwound.is_err(), "B keeps unwinding");
    assert_eq!(r.gpu.textures.revision(texture), Ok(r0 + 2));
    assert_eq!(status(&r, texture), TextureStatus::Pending, "A still waits");
    // B đã ghi: nội dung GPU có lần ghi của B.
    assert_eq!(&read_texture(&r, texture)[4..8], &[30, 30, 30, 255]);
    let published = publish(&mut r);
    assert_eq!(published.changes.len(), 1, "{:?}", published.changes);
    assert_eq!(
        published.changes[0].status,
        TextureStatus::Failed(TextureFailure::Validation)
    );
    assert_eq!(published.changes[0].revision, r0 + 3);
    let revisions: Vec<u64> = published.damage.iter().map(|d| d.revision).collect();
    assert_eq!(revisions, [r0 + 1, r0 + 2, r0 + 3], "one damage per change");
    assert!(published.damage.iter().all(|d| d.texture == texture));
    r.destroy_texture(texture).expect("destroy");
}

/// T08 của `changes/WP-T3.md` (V15, D3): `render` phân giải kết quả, lấy damage và để báo cáo lại trong hàng cho lượt phát,
/// kể cả khi lần thử bị bỏ trước submit. Lần tạo hỏng thật ⇒ `Failed(Validation)`, revision +1; lần tạo sạch ⇒ `Ready`,
/// revision giữ nguyên. Nhiều lần `render` không nhân báo cáo.
#[test]
fn offscreen_render_queues_reports() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    for submits in [true, false] {
        let clean = r.create_texture(&image(4, 4, [1; 4])).expect("create");
        arm_fault(FaultPoint::Make, Fault::Validation);
        let broken = r.create_texture(&image(4, 4, [2; 4])).expect("accepted");
        let revision = |r: &OffscreenRenderer, t| r.gpu.textures.revision(t).expect("live");
        let before = (revision(&r, clean), revision(&r, broken));
        assert_eq!(reports(&mut r), [], "nothing settles without an attempt");
        assert_eq!(r.gpu.textures.metadata_len(), (2, 2));
        if submits {
            frame(&mut r);
            frame(&mut r);
        } else {
            let refused = r.render(
                &DisplayList::new(),
                Size::new(0.0, 0.0),
                1.0,
                Color::BLACK,
                None,
            );
            assert!(matches!(refused, Err(Error::InvalidSize(_))));
        }
        assert_eq!(r.gpu.textures.metadata_len(), (0, 0), "damage was taken");
        assert_eq!(
            reports(&mut r),
            [
                StatusChange {
                    texture: clean,
                    status: TextureStatus::Ready,
                    revision: before.0,
                },
                StatusChange {
                    texture: broken,
                    status: TextureStatus::Failed(TextureFailure::Validation),
                    revision: revision(&r, broken),
                },
            ],
            "submits {submits}"
        );
        assert!(revision(&r, broken) > before.1);
        assert_eq!(reports(&mut r), [], "each report is taken once");
        for texture in [clean, broken] {
            r.destroy_texture(texture).expect("destroy");
        }
        frame(&mut r);
    }
}

/// V6 (ADR 0013 K7): sau `device.destroy()`: tạo, cập nhật, đọc thông tin ⇒ `Error::DeviceLost` mà không
/// gọi wgpu; huỷ ⇒ `Ok` ở mọi trạng thái và byte rời sổ; 0 panic.
#[test]
fn offscreen_texture_device_loss_contract() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let base = held(&r);
    let ready = r.create_texture(&image(4, 4, [1; 4])).expect("create");
    frame(&mut r);
    let pending = r.create_texture(&image(4, 4, [1; 4])).expect("create");
    {
        let _gpu = lock_gpu();
        r.gpu.core.device.destroy();
        let _ = r.gpu.core.device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(GPU_WAIT),
        });
    }
    assert!(matches!(
        r.create_texture(&image(2, 2, [1; 4])),
        Err(Error::DeviceLost(_))
    ));
    assert!(matches!(
        r.update_texture(ready, (0, 0), &image(1, 1, [1; 4])),
        Err(Error::DeviceLost(_))
    ));
    assert!(matches!(r.texture_info(ready), Err(Error::DeviceLost(_))));
    assert!(matches!(r.texture_status(ready), Err(Error::DeviceLost(_))));
    r.destroy_texture(ready).expect("destroy after device loss");
    r.destroy_texture(pending)
        .expect("destroy a pending texture");
    assert!(matches!(
        r.destroy_texture(ready),
        Err(Error::InvalidHandle(_))
    ));
    assert_eq!(held(&r), base, "a lost device holds nothing");
    let s = r.gpu.textures.ledger().snapshot();
    assert_eq!((s.used, s.live, s.open_grants), (0, 0, 0));
}

/// Issue #250: device mất mà chưa ai biết, `poll` lúc chờ đọc ảnh là chỗ đầu tiên thấy, và wgpu panic ở đó: `render` trả
/// `DeviceLost`. Bộ vẽ có device mất ngay lúc tạo thì `new` báo lỗi, không trả một bộ vẽ đã chết.
#[test]
fn offscreen_device_loss_while_waiting_or_creating_is_an_error() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    frame(&mut r);
    {
        let _gpu = lock_gpu();
        r.gpu.core.device.destroy();
    }
    assert!(!r.gpu.textures.device_lost(), "nobody knows yet");
    arm_fault(FaultPoint::Poll, Fault::Panic);
    let list = DisplayList::new();
    let drawn = r.render(&list, Size::new(4.0, 4.0), 1.0, Color::BLACK, None);
    assert!(matches!(drawn, Err(Error::DeviceLost(_))), "{drawn:?}");
    drop(r);
    LOSE_NEW_DEVICE.with(|f| f.set(true));
    let made = OffscreenRenderer::new(OffscreenConfig::new().with_prefer_software(true));
    assert!(matches!(made.err(), Some(Error::DeviceLost(_))));
}

/// Issue #250, timer GPU đồng bộ (`set_gpu_timing`): lần vẽ lỗi (ở đây hình bị bỏ vì hết ngân sách) không tới lần chờ
/// đọc ảnh, nên lần chờ của timer là lần chờ đầu tiên của khung. Nó cũng phải đi qua `poll_checked`: mất device ở đó là
/// `DeviceLost`, không phải panic. Device còn sống thì panic của `poll` được ném tiếp, và đó là dấu lần chờ đi qua đó
/// (`destroy` không làm wgpu panic thật).
#[test]
fn offscreen_device_loss_in_the_gpu_timer_wait_is_an_error() {
    let _watchdog = crate::gpu::test_watchdog();
    let mut list = DisplayList::new();
    list.push_rect(crate::display_list::RectPrimitive::new(
        crate::geometry::Rect::new(crate::geometry::Point::new(0.0, 0.0), Size::new(4.0, 4.0)),
        Color::WHITE,
    ));
    let draw =
        |r: &mut OffscreenRenderer| r.render(&list, Size::new(4.0, 4.0), 1.0, Color::BLACK, None);
    // Ngân sách chỉ đủ đích 4×4 và buffer đọc về, không còn chỗ cho buffer instance.
    let timed = || {
        let mut r = renderer()?;
        if !r.set_gpu_timing(true) {
            eprintln!("SKIPPED-CAPABILITY: adapter has no TIMESTAMP_QUERY (legacy timer wait)");
            return None;
        }
        let tight = held(&r) + 4 * 4 * 4 + 4 * 256;
        r.set_budget(ResourceBudget::new(tight, 1 << 20));
        Some(r)
    };
    let Some(mut r) = timed() else { return };
    let dropped = draw(&mut r);
    assert!(matches!(dropped, Err(Error::Budget(_))), "{dropped:?}");
    arm_fault(FaultPoint::Poll, Fault::Panic);
    let alive = catch_unwind(AssertUnwindSafe(|| draw(&mut r)));
    assert!(
        alive.is_err(),
        "the timer did not wait through poll_checked: {alive:?}"
    );
    drop(r);

    let Some(mut r) = timed() else { return };
    {
        let _gpu = lock_gpu();
        r.gpu.core.device.destroy();
    }
    assert!(!r.gpu.textures.device_lost(), "nobody knows yet");
    arm_fault(FaultPoint::Poll, Fault::Panic);
    let lost = draw(&mut r);
    assert!(matches!(lost, Err(Error::DeviceLost(_))), "{lost:?}");
}

/// Kiểm (A): 1.000 vòng tạo/huỷ (ảnh đục và có alpha, `Pending` và `Ready`) với ngân sách chỉ đủ bốn
/// texture (một lần vẽ 4×4 cần thêm 1.088 byte): byte của texture đã huỷ về khi GPU rảnh (tạo bị từ chối thì kho chờ GPU một lần rồi thử
/// lại); cuối cùng sổ về 0 byte và `gpu_bytes_held` về đúng mức ban đầu.
#[test]
fn offscreen_texture_create_destroy_cycles_return_every_byte() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let base = held(&r);
    let bytes = 16 * 16 * 4;
    r.set_budget(ResourceBudget::new(base + 4 * bytes, 1 << 20));
    for cycle in 0..1_000u32 {
        let alpha = if cycle % 2 == 0 { 255 } else { 77 };
        let texture = r
            .create_texture(&image(16, 16, [1, 2, 3, alpha]))
            .unwrap_or_else(|e| panic!("cycle {cycle}: {e}"));
        if cycle % 50 == 0 {
            frame(&mut r);
            assert_eq!(status(&r, texture), TextureStatus::Ready);
        }
        r.destroy_texture(texture).expect("destroy");
    }
    frame(&mut r);
    let s = r.gpu.textures.ledger().snapshot();
    assert_eq!(
        (
            s.used,
            s.live,
            s.open_grants,
            s.pending_release,
            s.cpu_reserved
        ),
        (0, 0, 0, 0, 0)
    );
    assert_eq!(held(&r), base);
}

/// Codex wpt2-r1 #1: 100.000 vòng tạo/huỷ (một phần ba kèm cập nhật) KHÔNG vẽ, ngân sách chỉ đủ bốn
/// texture trong vòng lặp (tạo bị từ chối thì kho chờ GPU rồi thử lại). Metadata CPU chờ công bố
/// không lớn theo số vòng: sau mỗi vòng chỉ còn kết quả và damage của cập nhật texture `kept` (có từ
/// trước lần vẽ cuối); byte không vượt ngân sách. Lần công bố sau đó: đúng một sự kiện `Ready` và một mục damage, đều của
/// `kept`; huỷ `kept` rồi vẽ thì sổ về 0.
#[test]
fn offscreen_texture_create_destroy_without_render_keeps_metadata_bounded() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let base = held(&r);
    let bytes = 4 * 4 * 4;
    let kept = r.create_texture(&image(4, 4, [1; 4])).expect("create");
    frame(&mut r);
    // Ngân sách chỉ đủ bốn texture, chỉ quanh vòng không vẽ (một lần vẽ cần thêm 1.088 byte).
    let roomy = r.gpu.acct.budget;
    r.set_budget(ResourceBudget::new(base + 4 * bytes, 1 << 20));
    assert_eq!(reports(&mut r).len(), 1, "the creation of `kept`");
    r.update_texture(kept, (0, 0), &image(1, 1, [2, 2, 2, 128]))
        .expect("update");
    let revision = r.gpu.textures.revision(kept).expect("live");
    let (opaque, translucent) = (image(4, 4, [1, 2, 3, 255]), image(4, 4, [1, 2, 3, 77]));
    let patch = image(1, 1, [9, 9, 9, 40]);
    let start = Instant::now();
    for cycle in 0..100_000u32 {
        let img = if cycle % 2 == 0 {
            &opaque
        } else {
            &translucent
        };
        let texture = r
            .create_texture(img)
            .unwrap_or_else(|e| panic!("cycle {cycle}: {e}"));
        if cycle % 3 == 0 {
            r.update_texture(texture, (1, 1), &patch)
                .unwrap_or_else(|e| panic!("cycle {cycle}: {e}"));
        }
        r.destroy_texture(texture).expect("destroy");
        assert_eq!(
            r.gpu.textures.metadata_len(),
            (1, 1),
            "cycle {cycle}: (results, damage) waiting for the next render"
        );
        assert!(held(&r) <= base + 4 * bytes, "cycle {cycle}: over budget");
    }
    eprintln!(
        "100000 create/destroy cycles without render: {:?}",
        start.elapsed()
    );
    r.set_budget(roomy);
    let published = publish(&mut r);
    assert_eq!(published.changes.len(), 1, "{:?}", published.changes);
    assert_eq!(
        (published.changes[0].texture, published.changes[0].status),
        (kept, TextureStatus::Ready)
    );
    let damage: Vec<_> = published
        .damage
        .iter()
        .map(|d| (d.texture, d.revision))
        .collect();
    assert_eq!(damage, [(kept, revision)]);
    assert_eq!(r.gpu.textures.metadata_len(), (0, 0));
    r.destroy_texture(kept).expect("destroy");
    frame(&mut r);
    let s = r.gpu.textures.ledger().snapshot();
    assert_eq!(
        (s.used, s.live, s.open_grants, s.pending_release),
        (0, 0, 0, 0)
    );
    assert_eq!(held(&r), base);
}

/// Codex wpt2-r2 #1 (bảng bất biến, `changes/WP-T2.md` mục 8): `create_texture` chỉ chờ GPU để lấy
/// lại byte của texture đã huỷ khi chính các byte đó giúp yêu cầu vừa ngân sách GPU, và mọi phần khác
/// của yêu cầu (CPU tạm) cũng vừa. Thiếu CPU tạm, hay byte chờ không đủ bù ⇒ `Budget` mà không chờ:
/// `gpu_bytes_held`, sổ và số lần GPU rảnh không đổi. Byte chờ đủ bù ⇒ chờ đúng một lần rồi tạo được.
#[test]
fn offscreen_texture_reclaim_waits_only_when_it_can_help() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let base = held(&r);
    let old = r.create_texture(&image(4, 4, [1; 4])).expect("create");
    frame(&mut r);
    r.destroy_texture(old).expect("destroy");
    // Ngân sách của sổ được đặt lại ở mỗi lời gọi, nên so mọi trường của sổ trừ `budget`.
    let state = |r: &OffscreenRenderer| {
        let s = r.gpu.textures.ledger().snapshot();
        (
            held(r),
            (s.used, s.held_total, s.reserved, s.cpu_reserved),
            (s.pending_release, s.live, s.open_grants, s.completed),
            r.gpu.textures.idle_count(),
        )
    };
    // GPU: 2×2 (16 byte) chỉ vừa khi 64 byte chờ về; CPU tạm: 15 < 16 byte của ảnh có alpha.
    r.set_budget(ResourceBudget::new(base + 64, 15));
    let before = state(&r);
    assert_eq!(
        before.0,
        base + 64,
        "the destroyed texture still waits for the GPU"
    );
    let result = r.create_texture(&image(2, 2, [1, 2, 3, 128]));
    assert!(matches!(result, Err(Error::Budget(_))), "{result:?}");
    assert_eq!(
        state(&r),
        before,
        "short of CPU scratch: no wait, nothing reclaimed"
    );
    // GPU: 8×8 (256 byte) không vừa kể cả khi 64 byte chờ về.
    r.set_budget(ResourceBudget::new(base + 64, 1 << 20));
    let result = r.create_texture(&image(8, 8, [1, 2, 3, 255]));
    assert!(matches!(result, Err(Error::Budget(_))), "{result:?}");
    assert_eq!(state(&r), before, "reclaiming cannot help: no wait");
    // Byte chờ đủ bù: chờ đúng một lần rồi tạo.
    let texture = r
        .create_texture(&image(2, 2, [1, 2, 3, 128]))
        .expect("the reclaimed bytes make room");
    assert_eq!(r.gpu.textures.idle_count(), before.3 + 1);
    assert_eq!(held(&r), base + 16);
    r.destroy_texture(texture).expect("destroy");
}

/// Codex wpt2-r2 #2: 1.024 cập nhật toàn vùng một texture 256² (256 KiB mỗi lần, 256 MiB tổng) KHÔNG
/// vẽ. Byte upload chờ submit (bản sao staging của `write_texture`) sau mọi lời gọi ≤
/// `MAX_PENDING_UPLOAD_BYTES`; sổ chỉ có byte của texture; nội dung cuối là ảnh của lần ghi cuối; lần
/// vẽ sau đó cho `Ready` và huỷ trả hết byte. (256² thay cho 1024² để bản debug chạy trong vài giây:
/// trần không phụ thuộc cỡ texture.)
#[test]
fn offscreen_texture_update_storm_keeps_pending_uploads_capped() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let base = held(&r);
    let side = 256;
    let bytes = u64::from(side * side * 4);
    let texture = r
        .create_texture(&image(side, side, [0, 0, 0, 255]))
        .expect("create");
    frame(&mut r);
    let images = [
        image(side, side, [10, 20, 30, 255]),
        image(side, side, [40, 50, 60, 255]),
    ];
    let mut peak = 0;
    for i in 0..1_024usize {
        r.update_texture(texture, (0, 0), &images[i % 2])
            .unwrap_or_else(|e| panic!("update {i}: {e}"));
        let pending = r.gpu.textures.upload_pending();
        peak = peak.max(pending);
        assert!(
            pending <= crate::gpu::MAX_PENDING_UPLOAD_BYTES,
            "update {i}: {pending} upload bytes wait for a submit"
        );
        assert_eq!(
            held(&r),
            base + bytes,
            "update {i}: only the texture is held"
        );
    }
    eprintln!("1024 updates of {side}x{side}: peak pending upload {peak} bytes");
    assert_eq!(
        read_texture(&r, texture),
        images[1].rgba(),
        "the last write wins"
    );
    frame(&mut r);
    assert_eq!(status(&r, texture), TextureStatus::Ready);
    r.destroy_texture(texture).expect("destroy");
    frame(&mut r);
    assert_eq!(held(&r), base);
}

/// Codex wpt2-r3 #2, biên của trần upload: khi không còn gì chờ, MỘT lần ghi lớn hơn
/// `MAX_PENDING_UPLOAD_BYTES` (texture 4097×4096, 64 MiB + 16 KiB) được nhận nguyên, không chờ GPU;
/// byte chờ bằng đúng lần ghi đó (trần thực tế `max(64 MiB, cỡ một lần ghi)`). Lần ghi kế tiếp (vùng
/// 4×4) đưa tổng vượt trần nên kho chờ GPU đúng một lần trước khi ghi; byte chờ còn đúng lần ghi nhỏ.
/// Nội dung đọc ngược là ảnh lớn với vùng 4×4 đã thay; sổ chỉ có byte của texture; huỷ trả hết.
#[test]
fn offscreen_texture_single_write_over_upload_cap_is_taken_whole() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    frame(&mut r);
    let base = held(&r);
    assert_eq!(r.gpu.textures.upload_pending(), 0, "nothing waits");
    let (width, height) = (4_097, 4_096);
    let bytes = u64::from(width) * u64::from(height) * 4;
    assert!(bytes > crate::gpu::MAX_PENDING_UPLOAD_BYTES);
    let big = image(width, height, [10, 20, 30, 255]);
    let idles = r.gpu.textures.idle_count();
    let texture = r.create_texture(&big).expect("create over the cap");
    assert_eq!(
        r.gpu.textures.upload_pending(),
        bytes,
        "one write over the cap is taken whole"
    );
    assert_eq!(
        r.gpu.textures.idle_count(),
        idles,
        "nothing was pending: no wait"
    );
    assert_eq!(held(&r), base + bytes, "only the texture is held");

    let (origin, side) = ((8, 8), 4);
    let patch = image(side, side, [200, 100, 50, 255]);
    r.update_texture(texture, origin, &patch).expect("update");
    assert_eq!(
        r.gpu.textures.idle_count(),
        idles + 1,
        "the total would pass the cap: one wait before the write"
    );
    assert_eq!(
        r.gpu.textures.upload_pending(),
        u64::from(side * side * 4),
        "only the small write waits"
    );
    assert_eq!(held(&r), base + bytes, "only the texture is held");

    let mut expected = big.rgba().to_vec();
    let row = width as usize * 4;
    for y in origin.1..origin.1 + side {
        let start = y as usize * row + origin.0 as usize * 4;
        expected[start..start + side as usize * 4]
            .copy_from_slice(&patch.rgba()[..side as usize * 4]);
    }
    let read = read_texture(&r, texture);
    // So bằng `==` (memcmp): vòng lặp phần tử trên 64 MiB chậm ở bản debug; chỉ tìm chỗ lệch khi hỏng.
    if read != expected {
        let first = read.iter().zip(&expected).position(|(a, b)| a != b);
        panic!(
            "content differs: {} vs {} bytes, first at {first:?}",
            read.len(),
            expected.len()
        );
    }
    frame(&mut r);
    assert_eq!(status(&r, texture), TextureStatus::Ready);
    assert_eq!(r.gpu.textures.upload_pending(), 0);
    r.destroy_texture(texture).expect("destroy");
    frame(&mut r);
    assert_eq!(held(&r), base);
}

/// Codex wpt2-r2 #4 (bench, không phải cổng CI): huỷ hàng loạt N texture 1×1 trong một khung, N = 1k,
/// 10k, 100k, theo hai kịch bản: (a) texture đã công bố (một lần `render` sau khi tạo), (b) texture
/// tạo rồi huỷ trong cùng khung (kết quả GPU và damage còn chờ công bố); mỗi cỡ lấy nhỏ nhất của ba
/// lần. Huỷ phải O(1) khấu hao: tỉ lệ thời gian 100k/10k ≤ 14 ở cả hai kịch bản. Ngân sách 50 ms cho
/// 100k: kiểm trên phần CPU của kho (`Textures` + sổ, phân rã in kèm cùng khoá GPU và wgpu); kết quả
/// cho cả đường API được in (`met`/`NOT MET`). Chỉ kiểm ở bản release:
/// `cargo test --release -p macon-engine --lib offscreen_texture_mass_destroy_timing -- --ignored --nocapture`.
#[test]
#[ignore = "đo, chạy tay (release)"]
fn offscreen_texture_mass_destroy_timing() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    println!("adapter: {}", r.adapter_name());
    let base = held(&r);
    let img = image(1, 1, [1, 2, 3, 255]);
    // `direct`: gọi thẳng kho dưới một lần giữ khoá GPU (tách chi phí khoá của bản test).
    let destroy_all = |r: &mut OffscreenRenderer, n: usize, publish: bool, direct: bool| {
        let textures: Vec<_> = (0..n)
            .map(|i| {
                r.create_texture(&img)
                    .unwrap_or_else(|e| panic!("create {i}: {e}"))
            })
            .collect();
        if publish {
            frame(r);
        }
        let start = Instant::now();
        if direct {
            let _gpu = lock_gpu();
            for &texture in &textures {
                r.gpu.textures.destroy(texture).expect("destroy");
            }
        } else {
            for &texture in &textures {
                r.destroy_texture(texture).expect("destroy");
            }
        }
        let elapsed = start.elapsed();
        frame(r);
        assert_eq!(r.gpu.textures.metadata_len(), (0, 0));
        assert_eq!(held(r), base);
        elapsed.as_secs_f64() * 1e3
    };
    // Khởi động.
    destroy_all(&mut r, 1_000, true, false);
    // Nhỏ nhất của ba lần mỗi cỡ: máy đo dùng chung, nhiễu chỉ làm chậm đi.
    let best = |r: &mut OffscreenRenderer, n: usize, publish: bool, direct: bool| {
        (0..3)
            .map(|_| destroy_all(r, n, publish, direct))
            .fold(f64::INFINITY, f64::min)
    };
    let mut times = Vec::new();
    for n in [1_000usize, 10_000, 100_000] {
        let published = best(&mut r, n, true, false);
        let same_frame = best(&mut r, n, false, false);
        println!("mass_destroy n={n}: published {published:.3} ms, same frame {same_frame:.3} ms");
        times.push((published, same_frame));
    }
    let direct = best(&mut r, 100_000, true, true);
    let ratio = (times[2].0 / times[1].0, times[2].1 / times[1].1);
    println!(
        "mass_destroy ratio 100k/10k: published {:.2}, same frame {:.2}",
        ratio.0, ratio.1
    );
    // Phân rã cho 100k (chỉ in): khoá GPU (bản test báo pha cho watchdog), thả `wgpu::Texture` thô
    // đã ghi và submit, và phần CPU của kho (`Textures` + sổ, phần GPU rỗng).
    let n = 100_000;
    let ms = |start: Instant| start.elapsed().as_secs_f64() * 1e3;
    let start = Instant::now();
    for _ in 0..n {
        drop(lock_gpu());
    }
    let lock = ms(start);
    let wgpu_drop = {
        let _gpu = lock_gpu();
        let core = &r.gpu.core;
        let raw: Vec<wgpu::Texture> = (0..n)
            .map(|_| {
                let texture = core.device.create_texture(&wgpu::TextureDescriptor {
                    label: None,
                    size: wgpu::Extent3d {
                        width: 1,
                        height: 1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                });
                core.queue.write_texture(
                    texture.as_image_copy(),
                    &[1, 2, 3, 255],
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(4),
                        rows_per_image: Some(1),
                    },
                    texture.size(),
                );
                texture
            })
            .collect();
        core.queue.submit([]);
        wait_gpu(&core.device);
        let start = Instant::now();
        drop(raw);
        let dropped = ms(start);
        core.queue.submit([]);
        wait_gpu(&core.device);
        dropped
    };
    let cpu = {
        use crate::graphics::texture::Textures;
        use crate::resource::ledger::{NoPins, ResourceLedger};
        let mut ledger = ResourceLedger::new(ResourceBudget::new(1 << 40, 1 << 40));
        let mut t: Textures<()> =
            Textures::new(crate::resource::table::next_renderer_id(), 8192, &ledger);
        let ops: Vec<_> = (0..n)
            .map(|_| {
                t.create(&mut ledger, &NoPins, &img, |_| Ok(()))
                    .expect("create")
            })
            .collect();
        for &op in &ops {
            t.resolve(op, Ok(()));
        }
        t.take_damage();
        let start = Instant::now();
        for op in ops {
            t.destroy(&mut ledger, op.texture(), 1)
                .expect("destroy")
                .release(&mut ledger)
                .expect("confirm");
        }
        ms(start)
    };
    println!(
        "mass_destroy breakdown n={n}: lock_gpu {lock:.3} ms, raw wgpu texture drop {wgpu_drop:.3} ms, \
         CPU store (Textures + ledger) {cpu:.3} ms, published through TextureStore under one lock {direct:.3} ms"
    );
    if cfg!(debug_assertions) {
        println!("debug build: ratios and budget not checked");
        return;
    }
    assert!(ratio.0 <= 14.0 && ratio.1 <= 14.0, "{ratio:?}");
    // Ngân sách đề xuất 50 ms cho 100k: phần của kho (CPU) phải đạt; cả đường API thì không đạt trên
    // lavapipe vì riêng wgpu thả 100k texture đã quá 50 ms (in ra, không giấu; `changes/WP-T2.md`
    // mục 5).
    assert!(cpu <= 50.0, "CPU store share for 100k: {cpu:.3} ms");
    println!(
        "mass_destroy budget 50 ms for 100k published through the API: {}",
        if times[2].0 <= 50.0 { "met" } else { "NOT MET" }
    );
}

/// Số đo cho `changes/WP-T2.md` (không phải cổng CI): thời gian `create_texture` 1024² (gồm nhân
/// alpha CPU, tạo texture, `write_texture`, pop scope) không đục và đục, và thời gian tạo + chờ GPU
/// chép xong; p50/p95 trên 82 mẫu mỗi loại, xen kẽ ABBA. Chạy (release, adapter phần mềm):
/// `cargo test --release -p macon-engine --lib offscreen_texture_upload_timing -- --ignored --nocapture`.
#[test]
#[ignore = "đo, chạy tay"]
fn offscreen_texture_upload_timing() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    println!("adapter: {}", r.adapter_name());
    let opaque = image(1024, 1024, [200, 120, 40, 255]);
    let translucent = image(1024, 1024, [200, 120, 40, 128]);
    let wait = |r: &OffscreenRenderer| {
        let _gpu = lock_gpu();
        r.gpu.core.queue.submit([]);
        wait_gpu(&r.gpu.core.device);
    };
    // Khởi động: bảng tra, đường tạo.
    for img in [&opaque, &translucent] {
        let t = r.create_texture(img).expect("warm up");
        r.destroy_texture(t).expect("destroy");
    }
    frame(&mut r);
    let mut call: [Vec<f64>; 2] = [Vec::new(), Vec::new()];
    let mut done: [Vec<f64>; 2] = [Vec::new(), Vec::new()];
    for round in 0..41 {
        // ABBA: 0 1 1 0, 1 0 0 1, ...
        let order = if round % 2 == 0 {
            [0, 1, 1, 0]
        } else {
            [1, 0, 0, 1]
        };
        for &kind in &order {
            let img = if kind == 0 { &translucent } else { &opaque };
            let start = Instant::now();
            let t = r.create_texture(img).expect("create");
            let called = start.elapsed();
            wait(&r);
            let completed = start.elapsed();
            call[kind].push(called.as_secs_f64() * 1e3);
            done[kind].push(completed.as_secs_f64() * 1e3);
            r.destroy_texture(t).expect("destroy");
            frame(&mut r);
        }
    }
    let pct = |v: &mut Vec<f64>, p: f64| {
        v.sort_by(f64::total_cmp);
        v[((v.len() - 1) as f64 * p).round() as usize]
    };
    for (kind, name) in [(1, "opaque"), (0, "translucent")] {
        println!(
            "texture_upload_timing {name} 1024x1024: create_texture p50 {:.3} ms p95 {:.3} ms; \
             create + GPU copy done p50 {:.3} ms p95 {:.3} ms ({} samples)",
            pct(&mut call[kind], 0.5),
            pct(&mut call[kind], 0.95),
            pct(&mut done[kind], 0.5),
            pct(&mut done[kind], 0.95),
            call[kind].len()
        );
    }
}

/// Số đo P2 của `changes/WP-T3.md` (không phải cổng CI): tạo rồi huỷ một ảnh 1×1 đục qua `OffscreenRenderer`, 401 mẫu, mỗi mẫu
/// 64 cặp; giữa hai mẫu có một lần `render` (không tính giờ) để byte về. Bản test có chi phí của khoá GPU báo watchdog.
/// `cargo test --release -p macon-engine --lib texture_call_overhead_timing -- --ignored --nocapture`.
#[test]
#[ignore = "đo, chạy tay (release)"]
fn texture_call_overhead_timing() {
    const PAIRS: u32 = 64;
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    println!("adapter: {}", r.adapter_name());
    let img = image(1, 1, [1, 2, 3, 255]);
    let mut sample = || {
        let start = Instant::now();
        for _ in 0..PAIRS {
            let texture = r.create_texture(&img).expect("create");
            r.destroy_texture(texture).expect("destroy");
        }
        let us = start.elapsed().as_secs_f64() * 1e6 / f64::from(PAIRS);
        frame(&mut r);
        us
    };
    for _ in 0..20 {
        sample();
    }
    let mut us: Vec<f64> = (0..401).map(|_| sample()).collect();
    us.sort_by(f64::total_cmp);
    println!(
        "texture_call_overhead: create + destroy 1x1 p50 {:.3} us p95 {:.3} us ({} samples)",
        us[200],
        us[380],
        us.len()
    );
}

/// T62, số đo P8 của `changes/WP-T4.md` (không phải cổng CI, cần máy rảnh): thời gian thêm của một lần `resource_stats` khi có
/// 10.000 texture sống so với 0. Mỗi mẫu là 1.000 lời gọi; mỗi cặp là ABBA trên hai bộ vẽ; in trung vị các hiệu và khoảng tin
/// cậy 95 % theo thứ hạng. Đối chứng làm y như vậy giữa hai bộ vẽ không có texture. Quy tắc kết luận: `changes/WP-T4.md` mục 4.
/// `cargo test --release -p macon-engine --lib resource_stats_cost_timing -- --ignored --nocapture`.
#[test]
#[ignore = "đo, chạy tay (release)"]
fn resource_stats_cost_timing() {
    const TEXTURES: u64 = 10_000;
    const CALLS: u32 = 1_000;
    const PAIRS: usize = 401;
    let _watchdog = crate::gpu::test_watchdog();
    let (Some(mut empty), Some(mut other), Some(mut loaded)) = (renderer(), renderer(), renderer())
    else {
        return;
    };
    println!("adapter: {}", loaded.adapter_name());
    let img = image(1, 1, [1, 2, 3, 255]);
    for _ in 0..TEXTURES {
        loaded.create_texture(&img).expect("create");
    }
    for r in [&mut empty, &mut other, &mut loaded] {
        frame(r);
    }
    for (r, textures) in [(&empty, 0), (&other, 0), (&loaded, TEXTURES)] {
        let stats = r.resource_stats();
        assert_eq!(stats.textures, textures);
        assert_eq!(stats.texture_bytes > 0, textures > 0);
        assert_eq!(stats.pending_release_bytes, 0);
    }
    let sample = |r: &OffscreenRenderer| {
        let start = Instant::now();
        for _ in 0..CALLS {
            std::hint::black_box(std::hint::black_box(r).resource_stats());
        }
        start.elapsed().as_secs_f64() * 1e9 / f64::from(CALLS)
    };
    let pair = |a: &OffscreenRenderer, b: &OffscreenRenderer| {
        let a1 = sample(a);
        let b1 = sample(b);
        let b2 = sample(b);
        let a2 = sample(a);
        (a1.midpoint(a2), b1.midpoint(b2))
    };
    for _ in 0..10 {
        pair(&empty, &other);
        pair(&empty, &loaded);
    }
    let mut control = Vec::with_capacity(PAIRS);
    let mut samples = Vec::with_capacity(PAIRS);
    for _ in 0..PAIRS {
        control.push(pair(&empty, &other));
        samples.push(pair(&empty, &loaded));
    }
    for (name, samples) in [
        ("resource_stats_control", control),
        ("resource_stats_cost", samples),
    ] {
        let sorted = |f: fn(&(f64, f64)) -> f64| {
            let mut v: Vec<f64> = samples.iter().map(f).collect();
            v.sort_by(f64::total_cmp);
            v
        };
        let (a, b, diff) = (sorted(|s| s.0), sorted(|s| s.1), sorted(|s| s.1 - s.0));
        // Hạng của khoảng tin cậy 95 % cho trung vị của 401 mẫu: 200 ± 1,96·√401/2.
        println!(
            "{name}: A p50 {:.1} ns, B p50 {:.1} ns, median difference {:.1} ns, 95% CI [{:.1}, {:.1}] ns ({PAIRS} ABBA pairs)",
            a[PAIRS / 2],
            b[PAIRS / 2],
            diff[PAIRS / 2],
            diff[180],
            diff[220],
        );
    }
}
