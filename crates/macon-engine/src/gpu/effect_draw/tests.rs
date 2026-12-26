//! Test bố trí uniform của pass hiệu ứng (WP-BLUR 3.7, A.7): ô rời nhau, khối, trường, và cỡ khớp shader.

use super::*;
use crate::geometry::Color;
use crate::gpu::format_tests::software_device;
use crate::gpu::scope::with_frame_scopes;

/// Cỡ và offset của A.7 (1), viết lại độc lập với hằng của mã.
const SIZE: usize = 624;
const LAST_WEIGHT: usize = 128 * 4;

fn word(bytes: &[u8], at: usize) -> [u8; 4] {
    bytes[at..at + 4].try_into().expect("4 byte")
}

fn pass(kind: EffectPassKind, effect: StepPx, divisor: u32, uniform_slot: u32) -> EffectPass {
    EffectPass {
        kind,
        effect,
        divisor,
        uniform_slot,
    }
}

/// I-B13, A.7 (3), (4): 200 khung 1–39 pass, tham số khác nhau, đọc lại từng ô từ khối; mọi alignment, cả khối 3 ô.
#[test]
fn uniform_slots_do_not_overlap() {
    let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
    let mut next = |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    for frame in 0..200u32 {
        let count = 1 + next(39) as u32;
        let passes: Vec<(EffectPass, Vec<f32>)> = (0..count)
            .map(|slot| {
                let kind = [
                    EffectPassKind::Down,
                    EffectPassKind::H,
                    EffectPassKind::V,
                    EffectPassKind::Up,
                ][next(4) as usize];
                let weights = (0..1 + next(129)).map(|_| next(1 << 20) as f32).collect();
                let step = StepPx::Blur { sigma: 1.0 };
                (pass(kind, step, 1 << next(4), slot), weights)
            })
            .collect();
        for alignment in [32u32, 64, 128, 256] {
            for max_buffer in [1u64 << 28, 2 * 768 + 624] {
                let slots = UniformSlots::new(alignment, max_buffer);
                assert_eq!(slots.stride % u64::from(alignment), 0);
                assert!(slots.stride >= SIZE as u64);
                let packed = passes.iter().map(|(p, w)| (p.uniform_slot, params(p, w)));
                let chunks = slots.pack(packed);
                assert!(chunks.iter().all(|c| c.len() as u64 <= max_buffer));
                for (pass, weights) in &passes {
                    let what = format!("khung {frame} ô {} align {alignment}", pass.uniform_slot);
                    let (chunk, offset) = slots.locate(pass.uniform_slot);
                    assert_eq!(offset % u64::from(alignment), 0, "{what}");
                    let at = offset as usize;
                    let slot = &chunks[chunk][at..at + SIZE];
                    let dir = match pass.kind {
                        EffectPassKind::H => [1i32, 0],
                        EffectPassKind::V => [0, 1],
                        _ => [0, 0],
                    };
                    assert_eq!(i32::from_le_bytes(word(slot, 592)), dir[0], "{what}");
                    assert_eq!(i32::from_le_bytes(word(slot, 596)), dir[1], "{what}");
                    assert_eq!(u32::from_le_bytes(word(slot, 604)), pass.divisor, "{what}");
                    if dir != [0, 0] {
                        let k = weights.len() as u32 - 1;
                        assert_eq!(u32::from_le_bytes(word(slot, 600)), k, "{what}");
                        for (j, w) in weights.iter().enumerate() {
                            assert_eq!(f32::from_le_bytes(word(slot, j * 4)), *w, "{what} w{j}");
                        }
                    }
                }
            }
        }
    }
}

/// A.7 (5): số ô mỗi khối ở `Limits::default()`, và ô cuối nằm trọn trong khối.
#[test]
fn uniform_chunk_capacity() {
    let slots = UniformSlots::of(&wgpu::Limits::default());
    assert_eq!((slots.stride, slots.per_chunk), (768, 349_525));
    assert_eq!(slots.locate(349_524).0, 0);
    assert_eq!(slots.locate(349_525), (1, 0));
    assert_eq!(UniformSlots::new(256, 2 * 768 + 624).per_chunk, 3);
    assert_eq!(UniformSlots::new(256, 2 * 768 + 623).per_chunk, 2);
}

/// Tham số `Merge`: màu tuyến tính premultiplied, offset, bậc; không trọng số.
#[test]
fn merge_params_hold_premultiplied_color() {
    let step = StepPx::DropShadow {
        offset: [2.25, -3.5],
        sigma: 12.0,
        color: Color::new(1.0, 0.0, 0.0, 0.5),
    };
    let bytes = params(&pass(EffectPassKind::Merge, step, 2, 0), &[]);
    let f = |at| f32::from_le_bytes(word(&bytes, at));
    assert_eq!([f(528), f(532), f(536), f(540)], [0.5, 0.0, 0.0, 0.5]);
    assert_eq!([f(584), f(588)], [2.25, -3.5]);
    assert_eq!(u32::from_le_bytes(word(&bytes, 604)), 2);
    assert!(bytes[..528].iter().all(|b| *b == 0));
}

/// Nhân dài nhất (σ 256 px ở `d = 8`, `K = 128`) nằm trọn trong mảng trọng số; hai pass của một bước dùng một nhân.
#[test]
fn longest_kernel_fits_the_weights() {
    let step = StepPx::Blur { sigma: 256.0 };
    let mut kernel = Kernel::default();
    let weights = kernel.of(&pass(EffectPassKind::H, step, 8, 0)).to_vec();
    assert_eq!(weights.len(), 129);
    let v = pass(EffectPassKind::V, step, 8, 1);
    assert_eq!(kernel.of(&v), weights);
    let bytes = params(&v, &weights);
    assert_eq!(
        f32::from_le_bytes(word(&bytes, LAST_WEIGHT)),
        weights[128],
        "w_128"
    );
    assert_eq!(u32::from_le_bytes(word(&bytes, 600)), 128);
    assert!(
        kernel
            .of(&pass(EffectPassKind::Down, step, 8, 2))
            .is_empty()
    );
}

/// #493: pipeline hiệu ứng tạo trong một lượt vẽ lỗi không được giữ, cả bộ của đích lẫn bộ nửa số thực.
#[test]
fn a_failed_frame_drops_the_effect_pipelines() {
    let _gpu = crate::gpu::test_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut gpu = Gpu::new(device.clone(), queue, format).expect("bộ vẽ");
    gpu.effects.ensure(&device, format);
    gpu.effects
        .ensure(&device, wgpu::TextureFormat::Rgba16Float);
    assert_eq!(gpu.effects.built(), [true, true]);
    gpu.distrust_frame_resources();
    assert_eq!(gpu.effects.built(), [false, false]);
}

/// Cỡ `EffectParams` của shader đúng bằng cửa sổ uniform: wgpu nhận 624 byte, từ chối 608.
#[test]
fn effect_uniform_size_matches_wgsl() {
    let _gpu = crate::gpu::test_gpu();
    let Some((device, _queue)) = software_device() else {
        return;
    };
    let error = |size| {
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let (_, errors) = with_frame_scopes(&device, || {
            EffectPipelines::with_binding_size(&device, format, size)
        });
        errors.validation
    };
    assert_eq!(error(624), None);
    assert!(error(608).is_some());
}
