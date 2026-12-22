//! Test bố trí uniform của pass hiệu ứng (WP-BLUR 3.7, A.7): ô rời nhau, khối, và cỡ khớp shader.

use super::*;

const SIZE: usize = 624;

fn get(bytes: &[u8], at: usize) -> [u8; 4] {
    bytes[at..at + 4].try_into().expect("4 byte")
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
                let pass = EffectPass {
                    layer: LayerIndex(0),
                    kind,
                    step: 0,
                    divisor: 1 << next(4),
                    uniform_slot: slot,
                };
                (pass, weights)
            })
            .collect();
        for alignment in [32u32, 64, 128, 256] {
            for max_buffer in [1u64 << 28, 2 * 768 + 624] {
                let slots = UniformSlots::new(alignment, max_buffer);
                assert_eq!(slots.stride % u64::from(alignment), 0);
                assert!(slots.stride >= SIZE as u64);
                let chunks = slots.pack(
                    passes
                        .iter()
                        .map(|(pass, weights)| (pass.uniform_slot, params(pass, weights))),
                );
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
                    assert_eq!(i32::from_le_bytes(get(slot, 592)), dir[0], "{what}");
                    assert_eq!(i32::from_le_bytes(get(slot, 596)), dir[1], "{what}");
                    assert_eq!(u32::from_le_bytes(get(slot, 604)), pass.divisor, "{what}");
                    if dir != [0, 0] {
                        let k = weights.len() as u32 - 1;
                        assert_eq!(u32::from_le_bytes(get(slot, 600)), k, "{what}");
                        for (j, w) in weights.iter().enumerate() {
                            assert_eq!(f32::from_le_bytes(get(slot, j * 4)), *w, "{what} w{j}");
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
