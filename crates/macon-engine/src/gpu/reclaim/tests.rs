//! Trong ngân sách đầy, huỷ tài nguyên của kho này rồi tạo ngay ở kho kia, không có khung nào ở giữa. Cùng các ca với
//! `meshes/window_tests.rs` của lưới.

use super::super::window_texture_tests::{image, window};
use super::*;
use crate::geometry::Color;
use crate::graphics::quads::{Quad, QuadGroupHandle};
use crate::resource::ResourceBudget;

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
