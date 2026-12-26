//! Trong ngân sách đầy, huỷ tài nguyên của kho này rồi tạo ngay ở kho kia, không có khung nào ở giữa. Cùng các ca với
//! `meshes/window_tests.rs` của lưới.

use super::super::unpremultiply::{frame as post_frame, rgba_bytes};
use super::super::window_texture_tests::{image, window, window_for};
use super::*;
use crate::geometry::Color;
use crate::graphics::quads::{Quad, QuadEdges, QuadGroupHandle};
use crate::graphics::scene3d::MeshData;
use crate::resource::ResourceBudget;
use crate::runtime::loop_state::Refusal;
use crate::time::Instant;

const TEXEL: [u8; 4] = [1, 2, 3, 255];

/// Nhóm `count` hình: 28 byte mỗi hình.
fn quads(gpu: &mut Gpu, count: usize) -> Result<QuadGroupHandle, Error> {
    gpu.create_quads(&vec![
        Quad::new([0.0, 0.0], [1.0, 1.0], Color::BLACK);
        count
    ])
}

/// Đặt trần GPU bằng đúng phần đang giữ.
fn fill(gpu: &mut Gpu) {
    gpu.acct.budget = ResourceBudget::new(gpu.gpu_bytes_held(), u64::MAX);
}

#[test]
fn a_texture_takes_the_bytes_of_a_destroyed_group() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let old = quads(&mut gpu, 100).unwrap();
    fill(&mut gpu);
    gpu.destroy_quads(old).unwrap();
    let waits = gpu.textures.idle_count();
    // 20 × 20 × 4 = 1.600 byte, dưới 2.800 byte của nhóm.
    gpu.create_texture(&image(20, TEXEL)).unwrap();
    assert_eq!(gpu.quads.bytes(), 0);
    assert_eq!(gpu.textures.idle_count(), waits + 1, "chờ GPU một lần");
}

#[test]
fn a_blocking_texture_takes_the_bytes_of_a_destroyed_group() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let old = quads(&mut gpu, 100).unwrap();
    fill(&mut gpu);
    gpu.destroy_quads(old).unwrap();
    gpu.create_texture_blocking(&image(20, TEXEL)).unwrap();
    assert_eq!(gpu.quads.bytes(), 0);
}

#[test]
fn a_group_takes_the_bytes_of_a_destroyed_texture() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let old = gpu.create_texture(&image(30, TEXEL)).unwrap();
    fill(&mut gpu);
    gpu.destroy_texture(old).unwrap();
    quads(&mut gpu, 100).unwrap();
    assert_eq!(gpu.textures.bytes(), 0);
    assert_eq!(gpu.quads.bytes(), 2_800);
}

/// Buffer cạnh của `set_quad_edges` cũng vậy. Lời gọi không cần buffer (đủ bốn cạnh) hay sai thì không chờ.
#[test]
fn chosen_edges_take_the_bytes_of_a_destroyed_texture() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let group = quads(&mut gpu, 100).unwrap();
    let old = gpu.create_texture(&image(30, TEXEL)).unwrap();
    fill(&mut gpu);
    gpu.destroy_texture(old).unwrap();
    let waits = gpu.textures.idle_count();
    gpu.set_quad_edges(group, 0, &[QuadEdges::ALL]).unwrap();
    assert!(gpu.set_quad_edges(group, 100, &[QuadEdges::TOP]).is_err());
    assert_eq!(gpu.textures.idle_count(), waits);
    assert_eq!(gpu.quads.bytes(), 2_800);
    gpu.set_quad_edges(group, 0, &[QuadEdges::TOP]).unwrap();
    assert_eq!(gpu.textures.bytes(), 0);
    assert_eq!(gpu.quads.bytes(), 3_200);
    assert_eq!(gpu.textures.idle_count(), waits + 1, "chờ GPU một lần");
}

/// Không kho nào một mình đủ bù, cả hai thì đủ: vẫn chỉ chờ một lần.
#[test]
fn pending_bytes_of_both_stores_add_up() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let group = quads(&mut gpu, 100).unwrap();
    let texture = gpu.create_texture(&image(20, TEXEL)).unwrap();
    fill(&mut gpu);
    gpu.destroy_quads(group).unwrap();
    gpu.destroy_texture(texture).unwrap();
    let waits = gpu.textures.idle_count();
    // 30 × 30 × 4 = 3.600 byte: hơn 2.800 và hơn 1.600, dưới tổng 4.400.
    gpu.create_texture(&image(30, TEXEL)).unwrap();
    assert_eq!(gpu.textures.idle_count(), waits + 1, "chờ GPU một lần");
    assert_eq!(gpu.quads.bytes(), 0);
}

/// Chờ GPU không giúp được thì từ chối ngay, byte chờ ở nguyên.
#[test]
fn a_hopeless_request_does_not_wait_for_the_gpu() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let group = quads(&mut gpu, 100).unwrap();
    fill(&mut gpu);
    gpu.destroy_quads(group).unwrap();
    let waits = gpu.textures.idle_count();
    let refused = gpu.create_texture(&image(30, TEXEL));
    assert!(matches!(refused, Err(Error::Budget(_))), "ảnh quá lớn");
    // Đủ bù về GPU nhưng thiếu CPU tạm để nhân alpha.
    gpu.acct.budget = ResourceBudget::new(gpu.gpu_bytes_held(), 0);
    let refused = gpu.create_texture(&image(20, [1, 2, 3, 128]));
    assert!(matches!(refused, Err(Error::Budget(_))), "thiếu CPU tạm");
    assert_eq!(gpu.textures.idle_count(), waits);
    assert_eq!(gpu.quads.bytes(), 2_800);
}

/// Nhóm sai số liệu bị từ chối vì chính nó, không chờ GPU.
#[test]
fn a_bad_group_does_not_wait_for_the_gpu() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let old = gpu.create_texture(&image(30, TEXEL)).unwrap();
    fill(&mut gpu);
    gpu.destroy_texture(old).unwrap();
    let waits = gpu.textures.idle_count();
    let bad = Quad::new([f64::NAN, 0.0], [1.0, 1.0], Color::BLACK);
    assert!(matches!(
        gpu.create_quads(&[bad]),
        Err(Error::InvalidSize(_))
    ));
    assert_eq!(gpu.textures.idle_count(), waits);
}

#[test]
fn reclaiming_textures_returns_the_bytes_of_destroyed_groups() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    assert_eq!(gpu.reclaim_textures(), Ok(false));
    let group = quads(&mut gpu, 100).unwrap();
    gpu.destroy_quads(group).unwrap();
    assert_eq!(gpu.quads.bytes(), 2_800);
    assert_eq!(gpu.reclaim_textures(), Ok(true));
    assert_eq!(gpu.quads.bytes(), 0);
    assert_eq!(gpu.reclaim_textures(), Ok(false));
}

/// Lưới một tam giác có `vertices` đỉnh: 24 byte mỗi đỉnh, thêm 12 byte chỉ số.
fn mesh(vertices: usize) -> MeshData {
    let positions = (0..vertices).map(|i| [i as f32, 0.0, 0.0]).collect();
    MeshData::new(positions, vec![[0.0, 0.0, 1.0]; vertices], vec![0, 1, 2]).unwrap()
}

/// Bản đồ và lưới 3D lấy lại byte của nhau, cả hai chiều.
#[test]
fn a_mesh_and_a_group_take_the_bytes_of_each_other() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let group = quads(&mut gpu, 100).unwrap();
    fill(&mut gpu);
    assert!(matches!(gpu.create_mesh(&mesh(100)), Err(Error::Budget(_))));
    gpu.destroy_quads(group).unwrap();
    let mesh = gpu.create_mesh(&mesh(100)).unwrap();
    assert_eq!((gpu.quads.bytes(), gpu.meshes.bytes()), (0, 2_412));
    fill(&mut gpu);
    assert!(matches!(quads(&mut gpu, 80), Err(Error::Budget(_))));
    gpu.destroy_mesh(mesh).unwrap();
    quads(&mut gpu, 80).unwrap();
    assert_eq!((gpu.quads.bytes(), gpu.meshes.bytes()), (2_240, 0));
}

/// Chỉ đủ khi cộng byte chờ của cả ba kho: chờ GPU một lần, và mọi kho đều trả byte.
#[test]
fn pending_bytes_of_all_stores_add_up() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let group = quads(&mut gpu, 100).unwrap();
    let texture = gpu.create_texture(&image(20, TEXEL)).unwrap();
    let mesh = gpu.create_mesh(&mesh(100)).unwrap();
    fill(&mut gpu);
    gpu.destroy_quads(group).unwrap();
    gpu.destroy_texture(texture).unwrap();
    gpu.destroy_mesh(mesh).unwrap();
    assert_eq!(gpu.pending_in_stores(), 2_800 + 1_600 + 2_412);
    let waits = gpu.textures.idle_count();
    // 40 × 40 × 4 = 6.400 byte: hơn tổng của hai kho bất kỳ, dưới tổng 6.812.
    gpu.create_texture(&image(40, TEXEL)).unwrap();
    assert_eq!(gpu.textures.idle_count(), waits + 1, "chờ GPU một lần");
    assert_eq!(gpu.pending_in_stores(), 0);
    assert_eq!((gpu.quads.bytes(), gpu.meshes.bytes()), (0, 0));
}

#[test]
fn reclaiming_textures_returns_the_bytes_of_destroyed_meshes() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut gpu) = window() else { return };
    let mesh = gpu.create_mesh(&mesh(100)).unwrap();
    gpu.destroy_mesh(mesh).unwrap();
    assert_eq!(gpu.reclaim_textures(), Ok(true));
    assert_eq!(gpu.meshes.bytes(), 0);
    assert_eq!(gpu.reclaim_textures(), Ok(false));
}

/// Như `a_refused_frame_still_returns_the_bytes_of_a_destroyed_mesh` (issue #276, #281) với nhóm tứ giác chiếm chỗ: khung bị từ
/// chối vì byte chờ của nhóm chỉ là chờ GPU, không phải lỗi cứng làm vòng `Continuous` dừng.
#[test]
fn a_refused_frame_still_returns_the_bytes_of_a_destroyed_group() {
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
    let group = quads(&mut gpu, 600).unwrap();
    assert_eq!(attempt(&mut gpu, small), None, "the small surface fits");
    // Đủ cho đích trung gian lớn và cảnh của khung, không đủ khi còn cả nhóm (16.800 byte).
    let without_group = gpu.gpu_bytes_held() - rgba_bytes(small) - 16_800;
    gpu.acct.budget = ResourceBudget::new(without_group + rgba_bytes(large) + 8192, u64::MAX);
    assert_eq!(attempt(&mut gpu, large), Some(Refusal::ForGood));
    gpu.destroy_quads(group).unwrap();
    assert_eq!(attempt(&mut gpu, large), Some(Refusal::WaitsForGpu));
    let start = Instant::now();
    while attempt(&mut gpu, large).is_some() {
        assert!(start.elapsed().as_secs() < 10, "refused forever");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert_eq!(gpu.quads.bytes(), 0);
}
