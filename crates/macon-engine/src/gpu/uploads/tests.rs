//! Test của vòng bộ đệm nạp (issue #452), trên bộ vẽ của cửa sổ với adapter phần mềm.

use std::time::Duration;

use super::super::context::Gpu;
use super::super::unpremultiply::read_rgba;
use super::super::window_texture_tests::{frame, gpu_done, image, window};
use super::*;
use crate::graphics::image::DecodedImage;
use crate::graphics::texture::TextureHandle;
use crate::resource::ResourceBudget;

const MIB: u64 = 1 << 20;

/// Số bộ đệm tạm đã tạo cho các lần nạp lớn: của vòng, và của wgpu khi lần nạp không qua vòng.
fn buffers_made(gpu: &Gpu) -> u64 {
    gpu.textures.uploads.created + gpu.textures.uploads.bypassed
}

/// Ảnh đục mà mỗi texel một giá trị khác, để một hàng hay cột lệch là thấy.
fn pattern(width: u32, height: u32, seed: u32) -> DecodedImage {
    let texel = |i: u32| {
        let v = i.wrapping_mul(2_654_435_761).wrapping_add(seed);
        [v as u8, (v >> 8) as u8, (v >> 16) as u8, 255]
    };
    let pixels = (0..width * height).flat_map(texel).collect();
    DecodedImage::from_rgba8(width, height, pixels).expect("image")
}

fn read(gpu: &Gpu, texture: TextureHandle) -> Vec<u8> {
    let texture = gpu.textures.gpu_texture(texture).expect("texture");
    read_rgba(&gpu.core.device, &gpu.core.queue, texture)
}

/// Nạp ổn định mỗi khung, cả thay ảnh (huỷ rồi tạo) lẫn cập nhật: hai lần nạp mỗi khung không bao giờ cần quá hai bộ đệm. Có thể
/// chỉ cần một, nếu GPU xong lần nạp đầu trước lần thứ hai; bộ đệm thứ hai có thể tới ở bất kỳ khung nào.
#[test]
fn steady_large_uploads_reuse_two_buffers() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let kept = gpu.create_texture(&image(1024, [9, 9, 9, 255])).expect("a");
    let mut replaced = gpu.create_texture(&image(1024, [1, 1, 1, 255])).expect("b");
    gpu_done(&gpu);
    for step in 0..40_u8 {
        gpu.destroy_texture(replaced).expect("destroy");
        let next = image(1024, [step, 1, 1, 255]);
        replaced = gpu.create_texture(&next).expect("create");
        gpu.update_texture(kept, (0, 0), &next).expect("update");
        frame(&mut gpu);
        gpu_done(&gpu);
    }
    let made = buffers_made(&gpu);
    assert!((1..=2).contains(&made), "{made} bộ đệm cho 82 lần nạp");
}

/// Lần nạp nhỏ không đụng tới vòng.
#[test]
fn small_uploads_do_not_use_the_ring() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    gpu.create_texture(&image(256, [1, 2, 3, 255])).expect("a");
    assert_eq!(
        (buffers_made(&gpu), gpu.stats().upload_buffer_bytes),
        (0, 0)
    );
}

/// Cùng một chuỗi lần ghi, có vòng và không có vòng, cho nội dung texture giống từng byte: hàng cần đệm, vùng lệch gốc, ghi nhỏ
/// sau ghi lớn và ghi lớn sau ghi nhỏ, không khung nào ở giữa.
#[test]
fn the_ring_writes_the_same_bytes_in_the_same_order() {
    let _gpu = crate::gpu::test_gpu();
    let run = |off: bool| {
        let mut gpu = window()?;
        gpu.textures.uploads.off = off;
        let texture = gpu.create_texture(&pattern(1024, 1024, 1)).expect("create");
        let small = pattern(40, 30, 2);
        let mut write = |at: (u32, u32), image: &DecodedImage| {
            gpu.update_texture(texture, at, image).expect("update");
        };
        write((700, 500), &small);
        // 601 texel: hàng 2404 byte, đệm tới 2560.
        write((13, 17), &pattern(601, 903, 3));
        write((300, 400), &small);
        write((0, 1), &small);
        write((0, 0), &pattern(1024, 300, 4));
        write((5, 5), &small);
        let used = gpu.textures.uploads.created > 0;
        Some((read(&gpu, texture), used))
    };
    let Some((want, used)) = run(true) else {
        return;
    };
    assert!(!used, "vòng phải tắt");
    let (got, used) = run(false).expect("adapter");
    assert!(used, "vòng phải được dùng");
    // `assert!` vì in 4 MiB không giúp gì.
    assert!(got == want, "nội dung texture khác");
}

/// Bộ đệm GPU chưa đọc xong không được ghi đè; hết trần thì lần nạp vẫn được nhận, qua `write_texture`.
#[test]
fn a_busy_buffer_is_not_reused_and_the_ring_stays_under_its_cap() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let (device, queue) = (gpu.core.device.clone(), gpu.core.queue.clone());
    let texture = gpu.create_texture(&image(2048, [0, 0, 0, 255])).expect("a");
    let bytes = vec![7; 2048 * 2048 * 4];
    for _ in 0..8 {
        // Như khi GPU chưa xong lần nào.
        for slot in &gpu.textures.uploads.slots {
            slot.state.store(BUSY, Ordering::Release);
        }
        let target = gpu.textures.gpu_texture(texture).expect("texture").clone();
        let ring = &mut gpu.textures.uploads;
        let before = (ring.created, ring.bypassed);
        ring.write(
            &device,
            &queue,
            target.as_image_copy(),
            (2048, 2048),
            &bytes,
        );
        assert_eq!(ring.created + ring.bypassed, before.0 + before.1 + 1);
        assert!(ring.bytes() <= MAX_UPLOAD_RING_BYTES, "{}", ring.bytes());
    }
    let ring = &gpu.textures.uploads;
    assert_eq!((ring.created, ring.bypassed), (4, 5));
}

/// Vòng chỉ dùng phần ngân sách còn dư: không lần tạo nào bị từ chối vì nó, và nó nhường chỗ khi phần dư co lại.
#[test]
fn the_ring_only_uses_the_spare_budget() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let big = image(1024, [3, 2, 1, 255]);
    let max = gpu.stats().gpu_bytes_held + 10 * MIB;
    gpu.acct.budget = ResourceBudget::new(max, u64::MAX);
    let within = |gpu: &Gpu| {
        let stats = gpu.stats();
        assert!(stats.gpu_bytes_held + stats.upload_buffer_bytes <= max);
        stats.upload_buffer_bytes
    };
    gpu.create_texture(&big).expect("4 MiB");
    assert_eq!(within(&gpu), 4 * MIB, "còn dư 6 MiB");
    gpu.create_texture(&big)
        .expect("vòng không được chiếm chỗ của texture");
    assert_eq!(within(&gpu), 0, "còn dư 2 MiB");
    assert_eq!(gpu.textures.uploads.bypassed, 1);
}

/// Ngân sách co lại giữa hai khung: cuối khung kế tiếp vòng đã nhường.
#[test]
fn a_frame_shrinks_the_ring_to_the_spare_budget() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    gpu.create_texture(&image(1024, [3, 2, 1, 255])).expect("a");
    assert_eq!(gpu.stats().upload_buffer_bytes, 4 * MIB);
    let held = gpu.stats().gpu_bytes_held;
    gpu.acct.budget = ResourceBudget::new(held + 3 * MIB, u64::MAX);
    frame(&mut gpu);
    assert_eq!(gpu.stats().upload_buffer_bytes, 0);
}

/// Vòng rảnh được thả sau `T_IDLE` dù không có khung nào: vòng lặp có hẹn thức cho việc đó, và chỉ một lần.
#[test]
fn an_idle_ring_is_released_without_a_frame() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let texture = gpu.create_texture(&image(1024, [1, 2, 3, 255])).expect("a");
    let start = Instant::now();
    assert_eq!(gpu.maintenance_deadline(start), Some(start + T_IDLE));
    // Một lần nạp nữa dời hạn.
    let later = start + T_IDLE / 2;
    let next = image(1024, [4, 5, 6, 255]);
    gpu.update_texture(texture, (0, 0), &next).expect("update");
    assert_eq!(gpu.maintenance_deadline(later), Some(later + T_IDLE));
    assert_eq!(gpu.idle_deadline(), Some(later + T_IDLE));

    gpu.maintain_idle(later + T_IDLE - Duration::from_millis(1));
    assert!(gpu.stats().upload_buffer_bytes > 0, "chưa tới hạn");
    gpu.maintain_idle(later + T_IDLE);
    assert_eq!(gpu.stats().upload_buffer_bytes, 0);
    assert_eq!(gpu.maintenance_deadline(later + T_IDLE), None);
}

/// Mất device: thả vòng ngay ở lời gọi thấy nó.
#[test]
fn a_lost_device_drops_the_ring() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    gpu.create_texture(&image(1024, [1, 2, 3, 255])).expect("a");
    assert!(gpu.stats().upload_buffer_bytes > 0);
    gpu.textures.simulate_device_lost();
    let _ = gpu.open_texture_attempt();
    assert_eq!(gpu.stats().upload_buffer_bytes, 0);
}

/// Thả vòng trả bộ nhớ ngay cả khi còn một tay cầm khác của bộ đệm: trên web, tay cầm sống tới khi JS dọn rác, nên chỉ `drop`
/// thì bộ nhớ còn đó.
#[test]
fn a_dropped_ring_gives_its_memory_back_at_once() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    gpu.create_texture(&image(1024, [1, 2, 3, 255])).expect("a");
    let handles: Vec<_> = gpu
        .textures
        .uploads
        .slots
        .iter()
        .map(|s| s.buffer.clone())
        .collect();
    assert!(!handles.is_empty());
    let held = |gpu: &Gpu| {
        let report = gpu.core.device.generate_allocator_report().expect("report");
        let names = report.allocations.iter().map(|a| a.name.as_str());
        names.filter(|name| *name == "upload ring").count()
    };
    gpu_done(&gpu);
    assert_eq!(held(&gpu), handles.len());
    gpu.textures.uploads.clear();
    gpu_done(&gpu);
    assert_eq!(held(&gpu), 0);
}
