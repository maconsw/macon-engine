//! Pass của lớp chính bị cắt và chép hộp con trên GPU (WP-BACKDROP 3.4, bb1; D-1 của `bk0`). Chỗ cắt đặt qua `Gpu::test_cuts`
//! tới khi bb5 cắt tại tấm.

use super::*;
use crate::display_list::{ClipGroup, ClipShape};
use crate::gpu::clip::PixelRect;
use crate::gpu::plan::{PassWork, TargetRef};
use crate::gpu::targets::copy_box;

/// D-1: chép hộp con đúng từng byte, và không đụng byte nào của đích ngoài hộp.
#[test]
fn copied_boxes_are_byte_exact() {
    let _gpu = test_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let (source, dest) = ((37, 29), (41, 23));
    for format in [FORMATS[0], FORMATS[1]] {
        let side = Side::new(&(device.clone(), queue.clone()), false, Kind::Copy, format);
        let texture = |(width, height): (u32, u32), salt: u32| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("box copy"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let bytes: Vec<u8> = (0..width * height * 4)
                .map(|i| (i.wrapping_mul(2_654_435_761).wrapping_add(salt) >> 13) as u8)
                .collect();
            queue.write_texture(
                texture.as_image_copy(),
                &bytes,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(width * 4),
                    rows_per_image: None,
                },
                texture.size(),
            );
            (texture, bytes)
        };
        let (from, from_bytes) = texture(source, 1);
        for ((x, y), (w, h), origin) in [
            ((0, 0), (1, 1), (0, 0)),
            ((36, 28), (1, 1), (40, 22)),
            ((0, 7), (37, 1), (3, 9)),
            ((5, 0), (1, 23), (17, 0)),
            ((13, 11), (24, 18), (0, 0)),
            ((13, 11), (24, 12), (17, 11)),
            ((1, 3), (7, 5), (9, 1)),
        ] {
            let (to, mut want) = texture(dest, 77);
            for row in 0..h {
                let at = |(x, y): (u32, u32), width: u32| (((y + row) * width + x) * 4) as usize;
                let (s, d) = (at((x, y), source.0), at(origin, dest.0));
                let len = (w * 4) as usize;
                want[d..d + len].copy_from_slice(&from_bytes[s..s + len]);
            }
            let rect = PixelRect::new(x.into(), y.into(), (x + w).into(), (y + h).into());
            let mut encoder = device.create_command_encoder(&Default::default());
            copy_box(&mut encoder, &from, rect, &to, origin);
            queue.submit([encoder.finish()]);
            assert!(side.read(&to) == want, "{format:?} {rect:?} tới {origin:?}");
        }
    }
}

/// Bốn hình chồng nhau; `count` hình đầu.
fn stack(count: usize) -> DisplayList {
    let mut list = DisplayList::new();
    for (i, (x, y, alpha)) in [(4.0, 4.0, 1.0), (14.0, 10.0, 0.6), (24.0, 6.0, 0.5)]
        .into_iter()
        .enumerate()
        .take(count)
    {
        // Khoá clip khác nhau để mỗi hình là một lượt vẽ.
        let mut inner = DisplayList::new();
        let color = Color::new(0.2 + 0.3 * i as f32, 0.9 - 0.3 * i as f32, 0.4, alpha);
        inner.push_rect(RectPrimitive::new(rect(x, y, 26.0, 22.0), color));
        if i == 1 {
            // Một viewport ở đoạn giữa: lượt ghép của đoạn sau phải đếm tiếp.
            list.push_viewport(ViewportPrimitive::new(
                rect(40.0, 30.0, 12.0, 12.0),
                Color::rgb(0.1, 0.1, 0.8),
                inner.clone(),
            ));
        }
        let clip = rect(0.0, 0.0, 60.0 - i as f32, 48.0);
        list.push_clip(ClipGroup::new(ClipShape::Rect(clip), inner).expect("clip"));
    }
    list.push_viewport(ViewportPrimitive::new(
        rect(50.0, 2.0, 10.0, 10.0),
        Color::rgb(0.8, 0.1, 0.1),
        DisplayList::new(),
    ));
    list
}

/// Cắt pass của lớp chính ở mọi lượt vẽ: cùng ảnh và cùng việc với pass liền, chỉ thêm một pass mỗi chỗ cắt. Bản chép là đúng
/// phần đã vẽ TRƯỚC chỗ cắt.
#[test]
fn a_cut_root_draws_the_same_image() {
    let _gpu = test_gpu();
    let Some(gpu) = software_device() else {
        return;
    };
    let list = stack(3);
    let boxes = [PixelRect::new(0, 0, 64, 48), PixelRect::new(10, 7, 41, 30)];
    for format in [FORMATS[0], FORMATS[4]] {
        let new = || Side::new(&gpu, true, Kind::Copy, format);
        let mut whole = new();
        let want = whole.frame(Turn::Draw, shot(&list), None);
        assert_eq!(want.work.render_path, Some(RetainedFull));
        let batches = want.work.batches as u32;
        assert!(batches >= 5, "{batches} lượt vẽ");
        for at in 0..=5 {
            let mut side = new();
            side.gpu.test_cuts = vec![(at, boxes[0]), (at + 1, boxes[1])];
            let mut got = side.frame(Turn::Draw, shot(&list), None);
            assert_eq!(got.error, None);
            assert!(got.image == want.image, "{format:?}: cắt tại {at}");
            let plan = side.gpu.last_plan.as_ref().expect("kế hoạch");
            let copies: Vec<_> = plan
                .passes()
                .iter()
                .filter_map(|pass| match (pass.work, pass.target) {
                    (PassWork::Copy { .. }, TargetRef::Transient(id)) => {
                        Some(plan.transients()[usize::from(id.0)].slot)
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(copies.len(), 2, "số bản chép");
            assert_eq!(got.work.passes, want.work.passes + 2);
            assert_eq!(got.work.targets_created, want.work.targets_created + 2);
            // Mọi bộ đếm khác giữ nguyên.
            got.work.passes = want.work.passes;
            got.work.targets_created = want.work.targets_created;
            got.work.transient_peak_bytes = want.work.transient_peak_bytes;
            assert_eq!(got.work, want.work, "{format:?}: cắt tại {at}");

            // Phần vẽ trước mỗi chỗ cắt, từ một bộ vẽ cắt tại chính chỗ đó: `R` lúc ấy là ảnh của các lượt trước.
            for ((slot, rect), at) in copies.iter().zip(boxes).zip([at, at + 1]) {
                let copy = side.read(side.gpu.targets.view(*slot).texture());
                let mut prefix = new();
                prefix.gpu.test_stop = Some(at);
                let prefix = prefix.frame(Turn::Draw, shot(&list), None).image;
                let prefix = prefix.expect("ảnh của phần trước");
                let pixel = side.bytes((1, 1)) as usize;
                let (x, y, w, h) = rect.scissor();
                let want: Vec<u8> = (y..y + h)
                    .flat_map(|row| {
                        let start = (row * 64 + x) as usize * pixel;
                        prefix[start..start + w as usize * pixel].to_vec()
                    })
                    .collect();
                assert!(copy == want, "{format:?}: bản chép tại {at}");
            }
        }
    }
}
