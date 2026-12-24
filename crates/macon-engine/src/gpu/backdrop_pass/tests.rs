//! Test của lệnh ghép backdrop: byte uniform theo bảng A.2, wgpu nhận shader ở đúng cỡ uniform, và pixel của hai entry
//! so với công thức `f64` của tham chiếu CPU. Texture vào dựng thẳng từ mã, không qua bộ vẽ.

use super::*;
use crate::geometry::Color;
use crate::graphics::backdrop_ref::Tone;
use crate::graphics::layer_ref::{self, Code, Lin, RoundedBox};

use super::super::format_tests::software_device;
use super::super::lock::lock_gpu;
use super::super::scope::with_frame_scopes;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
/// Đích 64 px rộng: hàng 256 byte, không cần đệm khi đọc ngược.
const SIZE: (u32, u32) = (64, 48);

fn filter() -> BackdropFilter {
    BackdropFilter::new(8.0)
        .with_saturation(1.8)
        .with_brightness(0.9)
        .with_tint(Color::new(1.0, 0.8, 0.2, 0.12))
        .with_fallback(Color::new(0.2, 0.4, 0.6, 1.0))
}

fn params() -> BackdropParams {
    BackdropParams {
        filter: filter(),
        shape: [9.5, 6.25, 40.0, 30.5],
        radius: 7.0,
        copy_origin: [8, 5],
        blurred: Some((4, [-8, -16])),
        content: Some(ContentImage {
            origin: [20, 3],
            masked_here: true,
        }),
        opacity: 0.75,
    }
}

/// Mỗi trường nằm đúng offset của bảng `BackdropParams` ở A.2.
#[test]
fn backdrop_params_layout() {
    let bytes = params().encode();
    let word = |at: usize| <[u8; 4]>::try_from(&bytes[at..at + 4]).expect("4 byte");
    let float = |at: usize| f32::from_le_bytes(word(at));
    let int = |at: usize| i32::from_le_bytes(word(at));
    // `0,9 · ((1 − 1,8) · ℓ + 1,8 · I)`.
    for (at, want) in [
        (0, 1.466_928),
        (4, -0.514_944),
        (8, -0.051_984),
        (16, -0.153_072),
        (20, 1.105_056),
        (40, 1.568_016),
        // `tint` tuyến tính premultiplied: đỏ 1, alpha 0,12.
        (48, 0.12),
        (60, 0.12),
        (76, 1.0),
        (80, 9.5),
        (84, 6.25),
        (88, 40.0),
        (92, 30.5),
        (96, 7.0),
        (136, 0.75),
    ] {
        assert!((float(at) - want).abs() < 1e-6, "{at}: {}", float(at));
    }
    let ints = [112, 116, 120, 124, 128, 132, 140, 144].map(int);
    assert_eq!(ints, [8, 5, -8, -16, 20, 3, 4, 3]);
    assert_eq!(&bytes[148..], [0; 12]);

    let bare = BackdropParams {
        blurred: None,
        content: None,
        ..params()
    };
    let bytes = bare.encode();
    assert_eq!(&bytes[120..136], [0; 16]);
    assert_eq!(&bytes[140..148], [0; 8]);
}

/// Hàm khoảng cách trùng từng byte với `rect.wgsl`, để mép lớp khớp mép hình vẽ thường.
#[test]
fn backdrop_shape_distance_matches_rect() {
    let body = |source: &'static str, name: &str| {
        let head = format!("fn {name}(");
        let from = source.find(&head).expect("hàm") + head.len();
        let rest = &source[from..];
        &rest[..rest.find("\n}").expect("hết hàm")]
    };
    assert_eq!(
        body(WGSL, "shape_distance"),
        body(include_str!("../rect.wgsl"), "rounded_box_distance")
    );
}

/// wgpu nhận cả hai entry ở 1 và 4 mẫu; cỡ uniform khai báo đúng bằng cỡ struct WGSL (nhỏ hơn 16 byte là lỗi).
#[test]
fn backdrop_uniform_size_matches_wgsl() {
    let _gpu = lock_gpu();
    let Some((device, _queue)) = software_device() else {
        return;
    };
    let errors = |samples, size| {
        let (_, errors) = with_frame_scopes(&device, || {
            BackdropPipelines::with_binding_size(&device, FORMAT, samples, size)
        });
        errors.validation
    };
    for samples in [1, 4] {
        assert_eq!(errors(samples, BACKDROP_PARAMS_SIZE), None, "{samples} mẫu");
    }
    assert!(errors(1, BACKDROP_PARAMS_SIZE - 16).is_some());
}

// ---------------------------------------------------------------- ảnh

/// Ảnh mã 8 bit.
struct Image {
    size: (u32, u32),
    codes: Vec<Code>,
}

impl Image {
    fn new(size: (u32, u32), at: impl Fn(u32, u32) -> Code) -> Self {
        let codes = (0..size.1)
            .flat_map(|y| (0..size.0).map(move |x| (x, y)))
            .map(|(x, y)| at(x, y))
            .collect();
        Self { size, codes }
    }

    /// Mã có vẻ ngẫu nhiên, màu không vượt alpha (premultiplied hợp lệ trong không gian mã).
    fn noisy(size: (u32, u32), salt: u32) -> Self {
        Self::new(size, |x, y| {
            let h = (x ^ (y << 8) ^ (salt << 16)).wrapping_mul(0x9E37_79B1);
            let h = (h ^ (h >> 15)).wrapping_mul(0x85EB_CA77);
            let [r, g, b, a] = (h ^ (h >> 13)).to_le_bytes();
            let a = if a < 40 { 0 } else { a.saturating_add(60) };
            [r.min(a), g.min(a), b.min(a), a]
        })
    }

    /// Giá trị tuyến tính tại texel; ngoài ảnh là 0.
    fn at(&self, x: i64, y: i64) -> Lin {
        let (w, h) = (i64::from(self.size.0), i64::from(self.size.1));
        if x < 0 || y < 0 || x >= w || y >= h {
            return [0.0; 4];
        }
        layer_ref::load(self.codes[(y * w + x) as usize])
    }

    /// Texture chứa ảnh. `Rgba32Float` chứa thẳng giá trị tuyến tính của tham chiếu, nên bỏ sai số giải mã sRGB của
    /// adapter khỏi phép so.
    fn upload(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> wgpu::Texture {
        let float = format == wgpu::TextureFormat::Rgba32Float;
        let bytes = if float {
            let linear = self.codes.iter().flat_map(|c| layer_ref::load(*c));
            linear.flat_map(|v| (v as f32).to_le_bytes()).collect()
        } else {
            self.codes.concat()
        };
        let size = wgpu::Extent3d {
            width: self.size.0,
            height: self.size.1,
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("backdrop test image"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        queue.write_texture(
            texture.as_image_copy(),
            &bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(if float { 16 } else { 4 } * self.size.0),
                rows_per_image: None,
            },
            size,
        );
        texture
    }
}

/// Vẽ một lệnh ghép phủ cả đích đang chứa `root`, đọc ngược mã.
fn draw(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    pipelines: &BackdropPipelines,
    solid: bool,
    params: &BackdropParams,
    root: &Image,
    (images, format): ([&Image; 3], wgpu::TextureFormat),
) -> Vec<Code> {
    let target = root.upload(device, queue, FORMAT);
    let uniform = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("backdrop test params"),
        size: BACKDROP_PARAMS_SIZE,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&uniform, 0, &params.encode());
    let view = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
    let views = images.map(|i| view(&i.upload(device, queue, format)));
    let params_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipelines.layouts[0],
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: uniform.as_entire_binding(),
        }],
    });
    let entry = |i: usize| wgpu::BindGroupEntry {
        binding: i as u32,
        resource: wgpu::BindingResource::TextureView(&views[i]),
    };
    let image_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipelines.layouts[1],
        entries: &[entry(0), entry(1), entry(2)],
    });
    let (width, height) = root.size;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("backdrop test readback"),
        size: u64::from(4 * width * height),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("backdrop test"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view(&target),
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(if solid {
            &pipelines.solid
        } else {
            &pipelines.run
        });
        pass.set_bind_group(0, &params_group, &[0]);
        pass.set_bind_group(1, &image_group, &[]);
        pass.draw(0..3, 0..1);
    }
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * width),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([encoder.finish()]);
    readback
        .slice(..)
        .map_async(wgpu::MapMode::Read, |r| r.expect("map"));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    let view = readback.slice(..).get_mapped_range().expect("mapped");
    view.as_chunks::<4>().0.to_vec()
}

/// Màu sRGB alpha thẳng thành tuyến tính premultiplied, `f64`.
fn linear(c: Color) -> Lin {
    let a = f64::from(c.a);
    let [r, g, b] = [c.r, c.g, c.b].map(|v| layer_ref::decode(f64::from(v)) * a);
    [r, g, b, a]
}

/// `N₀` của tham chiếu: song tuyến từ ảnh bậc `d`.
fn reference_blur(image: &Image, d: u32, origin: [i32; 2], p: [i64; 2]) -> Lin {
    let [(x, tx), (y, ty)] = [0, 1].map(|i| {
        let u = ((p[i] - i64::from(origin[i])) as f64 + 0.5) / f64::from(d) - 0.5;
        (u.floor() as i64, u - u.floor())
    });
    let mut sum = [0.0; 4];
    for (dx, dy, w) in [
        (0, 0, (1.0 - tx) * (1.0 - ty)),
        (1, 0, tx * (1.0 - ty)),
        (0, 1, (1.0 - tx) * ty),
        (1, 1, tx * ty),
    ] {
        let v = image.at(x + dx, y + dy);
        sum = [0, 1, 2, 3].map(|c| sum[c] + w * v[c]);
    }
    sum
}

/// Mọi pixel của hai entry lệch công thức `f64` tối đa 1 mã: có và không mờ, có và không nội dung, hai cách nhân mặt nạ,
/// bộ lọc đồng nhất và đủ, trên nền trong suốt một phần. Ngoài hình, `fs_backdrop_solid` là nội dung tràn.
///
/// Phép tính của shader kiểm bằng ảnh vào `Rgba32Float`. Với ảnh vào sRGB như khi chạy thật, sai số giải mã của adapter
/// được bão hoà khuếch đại (llvmpipe: hai pixel lệch 2 mã), nên trần của riêng ca đó là 2 mã.
#[test]
fn backdrop_shader_matches_reference() {
    let _gpu = lock_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let pipelines = BackdropPipelines::new(&device, FORMAT, 1);
    let root = Image::noisy(SIZE, 1);
    let base = params();
    // `B̂` phủ trọn đích, gốc âm: mọi pixel của đích có nền trong bản chép.
    let copy_origin = [-3, -2];
    let copy = Image::new((SIZE.0 + 6, SIZE.1 + 5), |x, y| {
        let (x, y) = (x as i32 + copy_origin[0], y as i32 + copy_origin[1]);
        if x < 0 || y < 0 || x >= SIZE.0 as i32 || y >= SIZE.1 as i32 {
            [255, 0, 255, 255]
        } else {
            root.codes[(y as u32 * SIZE.0 + x as u32) as usize]
        }
    });
    let blurred = Image::noisy((24, 22), 2);
    let content = Image::noisy((30, 34), 3);
    let shape = RoundedBox {
        x0: 9.5,
        y0: 6.25,
        x1: 49.5,
        y1: 36.75,
        radius: 7.0,
    };
    let plain = BackdropFilter::new(8.0);
    let mut compared = 0;
    for format in [wgpu::TextureFormat::Rgba32Float, FORMAT] {
        for filter in [plain, filter()] {
            let amplified = format == FORMAT && filter.saturation != 1.0;
            let mut worst = 0;
            for level in [None, Some((1, [16, 10])), Some((4, [-8, -16]))] {
                for content_flags in [None, Some(false), Some(true)] {
                    for solid in [false, true] {
                        let case = BackdropParams {
                            filter,
                            copy_origin,
                            blurred: level,
                            content: content_flags.map(|masked_here| ContentImage {
                                origin: [20, 3],
                                masked_here,
                            }),
                            ..base
                        };
                        let images = [&copy, &blurred, &content];
                        let got = draw(
                            (&device, &queue),
                            &pipelines,
                            solid,
                            &case,
                            &root,
                            (images, format),
                        );
                        assert_eq!(got.len(), root.codes.len());
                        let tone = Tone {
                            saturation: f64::from(filter.saturation),
                            brightness: f64::from(filter.brightness),
                            tint: linear(filter.tint),
                        };
                        for (i, code) in got.iter().enumerate() {
                            let (x, y) = ((i as u32 % SIZE.0), (i as u32 / SIZE.0));
                            let p = [i64::from(x), i64::from(y)];
                            let m = shape.mask([f64::from(x) + 0.5, f64::from(y) + 0.5]);
                            let b = root.at(p[0], p[1]);
                            let n = if solid {
                                linear(filter.effective_fallback())
                            } else {
                                tone.apply(match level {
                                    None => b,
                                    Some((d, origin)) => reference_blur(&blurred, d, origin, p),
                                })
                            };
                            let c = match content_flags {
                                None => [0.0; 4],
                                Some(masked) => layer_ref::scale(
                                    content.at(p[0] - 20, p[1] - 3),
                                    if masked { m } else { 1.0 },
                                ),
                            };
                            let want = layer_ref::store_exact(layer_ref::compose(
                                b,
                                n,
                                m,
                                f64::from(case.opacity),
                                c,
                            ));
                            let diff = (0..4).map(|c| code[c].abs_diff(want[c])).max();
                            let diff = diff.expect("bốn kênh");
                            worst = worst.max(diff);
                            assert!(
                                diff <= if amplified { 2 } else { 1 },
                                "{format:?}, {case:?}, đặc {solid}, pixel {p:?}: {code:?}, cần {want:?}"
                            );

                            compared += 1;
                        }
                    }
                }
            }
            println!(
                "MEASURED {format:?}, bão hoà {}: lệch nhiều nhất {worst} mã",
                filter.saturation
            );
        }
    }
    assert_eq!(compared, 72 * SIZE.0 * SIZE.1);
}
