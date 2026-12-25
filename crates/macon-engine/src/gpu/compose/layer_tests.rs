//! Lượt ghép lớp có hình (`layer.wgsl`, WP-LAYER b5) với nội dung là texture dựng sẵn, không cần bộ vẽ lớp: mặt nạ theo
//! `layer_ref::RoundedBox` nới `EPS_M`, ghi có trộn theo trần của adapter đang chạy.

use super::ShapeMask;
use super::kit_tests::{Image, over};
use crate::display_list::layer::LayerShape;
use crate::geometry::{Point, Rect, Size};
use crate::gpu::format_tests::software_device;
use crate::gpu::pipeline::{LAYER_WGSL, create_textured_quad_pipeline, texture_sampler_layout};
use crate::gpu::srgb_probe_tests::adapter_errors;
use crate::graphics::layer_ref::{self, Code, EPS_M, RoundedBox};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
/// Rộng 64 px: hàng 256 byte khi đọc ngược.
const SIZE: (u32, u32) = (64, 48);

fn shape([x, y, w, h]: [f32; 4], radius: f32) -> LayerShape {
    LayerShape::rounded_rect(Rect::new(Point::new(x, y), Size::new(w, h)), radius).expect("hình")
}

/// Hình của lớp sang tham số mặt nạ: nhân `scale`, trừ gốc của đích, bán kính theo pixel; hình ngoài miền số không có mặt
/// nạ.
#[test]
fn shape_mask_of_a_layer_shape() {
    let mask = |origin| ShapeMask::of(&shape([10.5, 7.5, 40.0, 20.0], 4.0), 2.0, origin);
    let want = |rect| Some(ShapeMask { rect, radius: 8.0 });
    assert_eq!(mask((0, 0)), want([21.0, 15.0, 80.0, 40.0]));
    assert_eq!(mask((20, -3)), want([1.0, 18.0, 80.0, 40.0]));
    let far = |x, w| ShapeMask::of(&shape([x, 7.5, w, 20.0], 4.0), 1.0, (0, 0));
    assert_eq!(far(0.0, 1e6), None);
    assert_eq!(far(-1e6, 40.0), None);
}

/// Texel nội dung: chỉ mã 0 và 255 ở kênh màu (đọc chính xác trên mọi adapter đã đo), khác nhau giữa các texel kề để thấy
/// texel lệch chỗ; một phần ba là đen alpha 128.
fn texel(x: u32, y: u32) -> Code {
    let on = |b: bool| if b { 255 } else { 0 };
    if (x + 2 * y).is_multiple_of(3) {
        [0, 0, 0, 128]
    } else {
        [
            on(x.is_multiple_of(2)),
            on(y.is_multiple_of(2)),
            on((x + y) % 5 < 2),
            255,
        ]
    }
}

/// `(o · M · C) over B` ở mọi pixel của đích, cả pixel ngoài target lớp (giữ nguyên nền). Hình bo góc, viên thuốc, rect lệch
/// lưới; nền trắng, đen, trong suốt; đích có gốc khác 0.
#[test]
fn layer_shader_matches_the_mask_model() {
    let _gpu = crate::gpu::test_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let limit = adapter_errors(&device.adapter_info()).blur.blend;
    let layout = texture_sampler_layout(&device);
    let pipeline =
        create_textured_quad_pipeline(&device, FORMAT, &layout, "layer mask", LAYER_WGSL, 1, None);
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor::default());
    let instance = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("layer shader test instance"),
        size: 64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let cases = [
        ("bo góc", [10.3_f32, 8.6, 25.7, 17.2], 6.4_f32, 0.5_f32),
        ("viên thuốc", [9.25, 7.5, 27.6, 18.1], 9.05, 1.0),
        ("rect lệch lưới", [9.8, 8.3, 24.5, 19.9], 0.0, 0.75),
    ];
    for (name, at, radius, opacity) in cases {
        for (scale, origin) in [(1.0_f32, (0, 0)), (1.25, (3, -2)), (1.5, (5, 4))] {
            let mask = ShapeMask::of(&shape(at, radius), scale, origin).expect("trong miền số");
            let [x, y, w, h] = at.map(f64::from);
            let model =
                RoundedBox::from_dp([x, y, x + w, y + h], f64::from(radius), f64::from(scale))
                    .expect("hình");
            // Target lớp: hộp pixel của hình làm tròn ra ngoài, trong toạ độ của đích.
            let dst = [
                model.x0.floor() as i64 - origin.0,
                model.y0.floor() as i64 - origin.1,
                model.x1.ceil() as i64 - origin.0,
                model.y1.ceil() as i64 - origin.1,
            ];
            let inside = [0, 0].iter().zip(&dst[..2]).all(|(a, b)| a <= b)
                && dst[2] <= i64::from(SIZE.0)
                && dst[3] <= i64::from(SIZE.1);
            assert!(inside, "{name}, scale {scale}: {dst:?} ngoài đích");
            let size = ((dst[2] - dst[0]) as u32, (dst[3] - dst[1]) as u32);
            let content = Image::new(size, texel).upload(&device, &queue, FORMAT);
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(
                            &content.create_view(&wgpu::TextureViewDescriptor::default()),
                        ),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&sampler),
                    },
                ],
            });
            let floats = [
                [dst[0] as f32, dst[1] as f32, size.0 as f32, size.1 as f32],
                mask.rect,
                [mask.radius, opacity, 0.0, 0.0],
                [SIZE.0 as f32, SIZE.1 as f32, 0.0, 0.0],
            ];
            let bytes: Vec<u8> = floats
                .iter()
                .flatten()
                .flat_map(|v| v.to_le_bytes())
                .collect();
            queue.write_buffer(&instance, 0, &bytes);
            for bg in [[255; 4], [0, 0, 0, 255], [0; 4]] {
                let root = Image::new(SIZE, |_, _| bg);
                let got = over((&device, &queue), &root, FORMAT, |pass| {
                    pass.set_pipeline(&pipeline);
                    pass.set_bind_group(0, &group, &[]);
                    pass.set_vertex_buffer(0, instance.slice(..));
                    pass.draw(0..6, 0..1);
                });
                let mut on_edge = 0;
                for (i, code) in got.iter().enumerate() {
                    let (px, py) = (i as i64 % i64::from(SIZE.0), i as i64 / i64::from(SIZE.0));
                    let what = format!("{name}, scale {scale}, nền {bg:?}, pixel ({px}, {py})");
                    if px < dst[0] || py < dst[1] || px >= dst[2] || py >= dst[3] {
                        assert_eq!(*code, bg, "{what}: ngoài target lớp");
                        continue;
                    }
                    let center = [(px + origin.0) as f64 + 0.5, (py + origin.1) as f64 + 0.5];
                    let m = model.mask_within(center, EPS_M);
                    on_edge += usize::from(0.05 < m.nominal && m.nominal < 0.95);
                    let c = layer_ref::load(texel((px - dst[0]) as u32, (py - dst[1]) as u32));
                    // Mỗi kênh đơn điệu theo `M`, nên hai đầu của đoạn mặt nạ cho hai cận.
                    let end = |m: f64| {
                        let term = layer_ref::scale(c, f64::from(opacity) * m);
                        let v = layer_ref::over(term, layer_ref::load(bg));
                        [0, 1, 2, 3].map(|ch| {
                            let v = if ch == 3 {
                                v[3]
                            } else {
                                layer_ref::encode(v[ch])
                            };
                            layer_ref::round_options(255.0 * v, limit)
                        })
                    };
                    let (low, high) = (end(m.ranges[0].0), end(m.ranges[0].1));
                    for ch in 0..4 {
                        let lo = low[ch].0.min(high[ch].0);
                        let hi = low[ch].1.max(high[ch].1);
                        assert!(
                            (lo..=hi).contains(&code[ch]),
                            "{what}, kênh {ch}: {code:?} ngoài [{lo}, {hi}]"
                        );
                    }
                }
                assert!(on_edge > 20, "{name}, scale {scale}: {on_edge} pixel ở mép");
            }
        }
    }
}
