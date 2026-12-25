//! Kho lưới trong bộ vẽ của cửa sổ: ngân sách chung với texture và khung, byte về theo submit, khung bị từ chối, mất device.

use super::super::unpremultiply::{frame as post_frame, rgba_bytes};
use super::super::window_texture_tests::{frame, gpu_done, image, window, window_for};
use super::*;
use crate::runtime::loop_state::Refusal;
use crate::runtime::resources::TextureTurns;
use crate::time::Instant;

/// Lưới một tam giác có `vertices` đỉnh.
fn mesh(vertices: usize) -> MeshData {
    let positions = (0..vertices).map(|i| [i as f32, 0.0, 0.0]).collect();
    MeshData::new(positions, vec![[0.0, 0.0, 1.0]; vertices], vec![0, 1, 2]).unwrap()
}

/// Đặt trần GPU để còn đúng `room` byte so với phần đang giữ.
fn leave_room(gpu: &mut Gpu, room: u64) {
    gpu.acct.budget = ResourceBudget::new(gpu.gpu_bytes_held() + room, u64::MAX);
}

#[test]
fn meshes_textures_and_frames_share_one_budget() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let (cube, texel) = (mesh(100), image(2, [1, 2, 3, 255]));
    let bytes = cube.gpu_bytes();
    frame(&mut gpu);
    let held = |gpu: &Gpu| {
        (
            gpu.gpu_bytes_held(),
            gpu.held_outside_pool(),
            gpu.held_without_scene(),
        )
    };
    let before = held(&gpu);

    leave_room(&mut gpu, bytes - 1);
    assert!(matches!(gpu.create_mesh(&cube), Err(Error::Budget(_))));
    assert_eq!(held(&gpu), before);
    leave_room(&mut gpu, bytes);
    let first = gpu.create_mesh(&cube).unwrap();
    assert_eq!(gpu.mesh_status(first), Ok(MeshStatus::Ready));
    assert_eq!(
        held(&gpu),
        (before.0 + bytes, before.1 + bytes, before.2 + bytes)
    );

    // Texture chỉ được phần lưới để lại, và ngược lại.
    leave_room(&mut gpu, 15);
    assert!(matches!(gpu.create_texture(&texel), Err(Error::Budget(_))));
    leave_room(&mut gpu, 16);
    gpu.create_texture(&texel).unwrap();
    assert!(matches!(gpu.create_mesh(&cube), Err(Error::Budget(_))));
    assert_eq!(gpu.gpu_bytes_held(), before.0 + bytes + 16);
}

#[test]
fn a_destroyed_mesh_returns_its_bytes_after_the_next_submit() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let cube = mesh(100);
    let bytes = cube.gpu_bytes();
    // Byte về ở đầu lần thử vẽ kế tiếp hoặc ở lượt phát kế tiếp, tuỳ cái nào tới trước.
    let openings: [fn(&mut Gpu); 2] = [
        |gpu| drop(gpu.open_texture_attempt()),
        |gpu| {
            gpu.open_turn();
        },
    ];
    for open in openings {
        let handle = gpu.create_mesh(&cube).unwrap();
        frame(&mut gpu);
        gpu.destroy_mesh(handle).unwrap();
        gpu_done(&gpu);
        open(&mut gpu);
        assert_eq!(gpu.meshes.bytes(), bytes, "chưa submit nào sau lần huỷ");
        frame(&mut gpu);
        gpu_done(&gpu);
        assert_eq!(gpu.meshes.bytes(), bytes, "xong nhưng chưa rút");
        open(&mut gpu);
        assert_eq!(gpu.meshes.bytes(), 0);
    }
}

/// Như `refused_post_multiplied_frames_still_return_destroyed_bytes` (issue #276, #281) với lưới chiếm chỗ: khung bị từ chối
/// không có submit, nên engine phải tự gửi một submit rỗng; lần chờ đó không phải lỗi cứng.
#[test]
fn a_refused_frame_still_returns_the_bytes_of_a_destroyed_mesh() {
    let _gpu = crate::gpu::test_gpu();
    let Some(window) = window_for(wgpu::CompositeAlphaMode::PostMultiplied) else {
        return;
    };
    let (mut gpu, mut post) = (window.gpu, window.post.expect("post-multiplied output"));
    let device = gpu.core.device.clone();
    let (small, large) = ((16, 16), (128, 128));
    let mut attempt = |gpu: &mut Gpu, size| {
        let _ = gpu.open_texture_attempt();
        post.resized(size, &mut gpu.acct);
        let (drawn, errors, _) = post_frame(&device, gpu, &mut post, size, false);
        assert_eq!(errors, Default::default());
        drawn.is_none().then(|| post.refusal(gpu, size))
    };
    let large_mesh = mesh(700);
    let bytes = large_mesh.gpu_bytes();
    let handle = gpu.create_mesh(&large_mesh).unwrap();
    assert_eq!(attempt(&mut gpu, small), None, "the small surface fits");
    // Đủ cho đích trung gian lớn và cảnh của khung, không đủ khi còn cả lưới (khoảng 16 KiB).
    let without_mesh = gpu.gpu_bytes_held() - rgba_bytes(small) - bytes;
    gpu.acct.budget = ResourceBudget::new(without_mesh + rgba_bytes(large) + 8192, u64::MAX);
    assert_eq!(attempt(&mut gpu, large), Some(Refusal::ForGood));
    gpu.destroy_mesh(handle).unwrap();
    assert_eq!(attempt(&mut gpu, large), Some(Refusal::WaitsForGpu));
    let start = Instant::now();
    while attempt(&mut gpu, large).is_some() {
        assert!(start.elapsed().as_secs() < 10, "refused forever");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert_eq!(gpu.meshes.bytes(), 0);
}

#[test]
fn meshes_die_with_the_device_of_their_renderer() {
    let _gpu = crate::gpu::test_gpu();
    let (Some(mut gpu), Some(mut next)) = (window(), window()) else {
        return;
    };
    let cube = mesh(100);
    let bytes = cube.gpu_bytes();
    let kept = gpu.create_mesh(&cube).unwrap();
    let destroyed = gpu.create_mesh(&cube).unwrap();
    gpu.destroy_mesh(destroyed).unwrap();
    assert_eq!(gpu.meshes.bytes(), 2 * bytes);

    gpu.textures.simulate_device_lost();
    let _ = gpu.open_texture_attempt();
    assert_eq!(gpu.meshes.bytes(), bytes, "byte chờ về ngay");
    assert!(matches!(gpu.mesh_status(kept), Err(Error::DeviceLost(_))));
    assert!(matches!(gpu.create_mesh(&cube), Err(Error::DeviceLost(_))));
    assert!(gpu.meshes.drawable(kept).is_none());

    // Bộ vẽ thay thế không nhận tay cầm cũ, kể cả khi nó có lưới ở cùng ô.
    next.take_over(&gpu.handover());
    next.create_mesh(&cube).unwrap();
    assert!(matches!(
        next.mesh_status(kept),
        Err(Error::InvalidHandle(_))
    ));
    assert!(matches!(
        next.destroy_mesh(kept),
        Err(Error::InvalidHandle(_))
    ));
    assert_eq!(next.meshes.bytes(), bytes);

    gpu.destroy_mesh(kept).unwrap();
    assert_eq!(gpu.meshes.bytes(), 0);
    assert!(matches!(
        gpu.destroy_mesh(kept),
        Err(Error::InvalidHandle(_))
    ));
}

/// Hai kho lấy lại byte chờ GPU của nhau (WP-3D mục 13): trong ngân sách đầy, huỷ thứ này rồi tạo ngay thứ kia, không có
/// khung nào ở giữa.
#[test]
fn a_texture_takes_the_bytes_of_a_destroyed_mesh() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let cube = mesh(100);
    let old = gpu.create_mesh(&cube).unwrap();
    leave_room(&mut gpu, 0);
    gpu.destroy_mesh(old).unwrap();
    let waits = gpu.textures.idle_count();
    // 20 × 20 × 4 = 1.600 byte, dưới 2.412 byte của lưới.
    gpu.create_texture(&image(20, [1, 2, 3, 255])).unwrap();
    assert_eq!(gpu.meshes.bytes(), 0);
    assert_eq!(gpu.textures.idle_count(), waits + 1, "chờ GPU một lần");
}

#[test]
fn a_mesh_takes_the_bytes_of_a_destroyed_texture() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let old = gpu.create_texture(&image(30, [1, 2, 3, 255])).unwrap();
    leave_room(&mut gpu, 0);
    gpu.destroy_texture(old).unwrap();
    let cube = mesh(100);
    let new = gpu.create_mesh(&cube).unwrap();
    assert_eq!(gpu.mesh_status(new), Ok(MeshStatus::Ready));
    assert_eq!(gpu.textures.bytes(), 0);
}

/// Không kho nào một mình đủ bù, cả hai thì đủ: vẫn chỉ chờ một lần.
#[test]
fn pending_bytes_of_both_stores_add_up() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let cube = mesh(100);
    let texel = image(20, [1, 2, 3, 255]);
    let old_mesh = gpu.create_mesh(&cube).unwrap();
    let old_texture = gpu.create_texture(&texel).unwrap();
    leave_room(&mut gpu, 0);
    gpu.destroy_mesh(old_mesh).unwrap();
    gpu.destroy_texture(old_texture).unwrap();
    let waits = gpu.textures.idle_count();
    // 30 × 30 × 4 = 3.600 byte: hơn 2.412 và hơn 1.600, dưới tổng 4.012.
    gpu.create_texture(&image(30, [1, 2, 3, 255])).unwrap();
    assert_eq!(gpu.textures.idle_count(), waits + 1, "chờ GPU một lần");
    assert_eq!(gpu.meshes.bytes(), 0);
}

/// Byte chờ của cả hai kho không đủ bù thì từ chối ngay, không chờ GPU.
#[test]
fn a_hopeless_request_does_not_wait_for_the_gpu() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let cube = mesh(100);
    let bytes = cube.gpu_bytes();
    let old = gpu.create_mesh(&cube).unwrap();
    leave_room(&mut gpu, 0);
    gpu.destroy_mesh(old).unwrap();
    let waits = gpu.textures.idle_count();
    let refused = gpu.create_texture(&image(30, [1, 2, 3, 255]));
    assert!(matches!(refused, Err(Error::Budget(_))));
    // Đủ bù về GPU nhưng thiếu CPU tạm để nhân alpha: chờ GPU không giúp được.
    gpu.acct.budget = ResourceBudget::new(gpu.gpu_bytes_held(), 0);
    let refused = gpu.create_texture(&image(20, [1, 2, 3, 128]));
    assert!(matches!(refused, Err(Error::Budget(_))), "thiếu CPU tạm");
    assert_eq!(gpu.textures.idle_count(), waits);
    assert_eq!(gpu.meshes.bytes(), bytes);
}
