//! Đo sai số sRGB của adapter phần mềm bằng wgpu thuần (issue #384, WP-BACKDROP 11.3): `δ` khi `textureLoad` giải mã
//! một texel `*Srgb` và `ε_q` khi ghi target `*Srgb` không trộn. Hai số này là đầu vào của mô hình khoảng 8 bit.
//!
//! Chạy tay: `cargo test -p macon-engine --lib srgb_errors_of_the_software_adapter -- --ignored --nocapture`.
//! `adapter_srgb_error_within_model` (`offscreen/layer_tests/effect_tests.rs`) đo cùng cách trên adapter của cổng G-B2.

use super::format_tests::software_device;
use super::lock::lock_gpu;
use crate::graphics::layer_ref;

// Trần của mô hình khoảng (`SRGB_DECODE_DELTA`, `INTERVAL_EPS_Q` của `changes/WP-BACKDROP-model/model.py`): số đo trên
// llvmpipe Mesa 25.2.8, LLVM 20.1.2, làm tròn lên. Vượt trần là mô hình không còn phủ adapter đang chạy.
/// `δ` (mã sRGB) của kênh màu; đo 0,3424 ở mã 30.
const DECODE_DELTA: f64 = 0.35;
/// `ε_q` (mã) khi ghi kênh màu không trộn; đo 0,1577 ở ngưỡng 55/56. Có trộn thì khác (WP-PATH mục 10: 0,3997).
const STORE_EPS: f64 = 0.16;
/// `ε_q` khi ghi kênh alpha (lưu tuyến tính); đo 0, trần là một bước quét.
const STORE_EPS_ALPHA: f64 = 0.001;

/// Số điểm thử trong mỗi khoảng giữa hai mã liền nhau; bước `1/STEPS` mã là độ phân giải của `ε_q`.
const STEPS: u32 = 1024;

const FORMATS: [wgpu::TextureFormat; 2] = [
    wgpu::TextureFormat::Rgba8UnormSrgb,
    wgpu::TextureFormat::Bgra8UnormSrgb,
];

const COPY: &str = "
@group(0) @binding(0) var source: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let x = f32((index << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(index & 2u) * 2.0 - 1.0;
    return vec4(x, y, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    return textureLoad(source, vec2<i32>(position.xy), 0);
}
";

/// Độ lệch có dấu (mã) của giá trị tuyến tính `value` đọc từ texel mã `code`.
fn decode_error(code: u8, value: f64) -> f64 {
    255.0 * layer_ref::encode(value) - f64::from(code)
}

/// `ε_q` nhỏ nhất để `round_options` cho phép lưu `stored` khi giá trị trước làm tròn là `v` (mã): 0 nếu đã làm tròn
/// đúng. Trên 0,5 nghĩa là không mã kề nào giải thích được.
fn store_eps(v: f64, stored: u8) -> f64 {
    ((f64::from(stored) - v).abs() - 0.5).max(0.0)
}

#[test]
fn srgb_error_measures_match_hand_cases() {
    let at = |code: f64| layer_ref::decode(code / 255.0);
    for (code, read, want) in [
        (0, 0.0, 0.0),
        (5, 5.25, 0.25),
        (188, 187.5, -0.5),
        (255, 255.0, 0.0),
    ] {
        let got = decode_error(code, at(read));
        assert!((got - want).abs() < 1e-9, "{code}, {read}: {got}");
    }
    for (v, stored, want) in [
        (87.1003, 88, 0.3997),
        (87.1003, 87, 0.0),
        (10.75, 10, 0.25),
        (10.5, 11, 0.0),
        (10.0, 11, 0.5),
        (10.0, 12, 1.5),
    ] {
        let got = store_eps(v, stored);
        assert!((got - want).abs() < 1e-9, "{v}, {stored}: {got}");
        // Cùng định nghĩa với mô hình: nới thêm một chút thì `round_options` nhận mã đó.
        if got < 0.5 {
            let (lo, hi) = layer_ref::round_options(v, got + 1e-6);
            assert!((lo..=hi).contains(&stored), "{v}, {stored}: {lo}..={hi}");
        }
    }
}

fn texture(
    device: &wgpu::Device,
    (width, height): (u32, u32),
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("srgb probe"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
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
    })
}

/// Chép từng pixel của ảnh `bytes` (định dạng `from`) sang target `to` bằng một lượt vẽ không trộn, trả byte của target.
/// Bề rộng phải cho hàng là bội của 256 byte.
fn copy(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    size: (u32, u32),
    (from, bytes): (wgpu::TextureFormat, &[u8]),
    to: wgpu::TextureFormat,
) -> Vec<u8> {
    let row = |format: wgpu::TextureFormat| {
        let texel = format.block_copy_size(None).expect("định dạng màu");
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(texel * size.0),
            rows_per_image: Some(size.1),
        }
    };
    let source = texture(device, size, from);
    let target = texture(device, size, to);
    queue.write_texture(source.as_image_copy(), bytes, row(from), source.size());
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("srgb probe"),
        source: wgpu::ShaderSource::Wgsl(COPY.into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("srgb probe"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        }],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("srgb probe"),
        bind_group_layouts: &[Some(&layout)],
        ..Default::default()
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("srgb probe"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: to,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });
    let view = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("srgb probe"),
        layout: &layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(&view(&source)),
        }],
    });
    let layout = row(to);
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("srgb probe readback"),
        size: u64::from(layout.bytes_per_row.expect("hàng")) * u64::from(size.1),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("srgb probe"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view(&target),
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout,
        },
        target.size(),
    );
    queue.submit([encoder.finish()]);
    readback
        .slice(..)
        .map_async(wgpu::MapMode::Read, |r| r.expect("map"));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    let view = readback.slice(..).get_mapped_range().expect("mapped");
    view.to_vec()
}

fn floats(bytes: &[u8]) -> Vec<f32> {
    let words = bytes.as_chunks::<4>().0;
    words.iter().map(|b| f32::from_le_bytes(*b)).collect()
}

/// In 256 số, 16 số mỗi dòng.
fn print_codes(what: &str, values: &[f64]) {
    for (i, row) in values.chunks(16).enumerate() {
        let row: Vec<_> = row.iter().map(|v| format!("{v:+.4}")).collect();
        println!("MEASURED {what} mã {:3}..: {}", 16 * i, row.join(" "));
    }
}

/// Khoảng `[min, max]` của các số.
fn range(values: impl IntoIterator<Item = f64>) -> (f64, f64) {
    values
        .into_iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
            (lo.min(v), hi.max(v))
        })
}

/// `δ` của mọi mã: ảnh 256 × 8, mỗi hàng xoay mã đi một cột để mỗi mã qua mọi làn SIMD. Trả `(màu, alpha)`.
fn measure_decode(gpu: (&wgpu::Device, &wgpu::Queue), format: wgpu::TextureFormat) -> (f64, f64) {
    let size = (256, 8);
    let codes: Vec<u8> = (0..size.1)
        .flat_map(|y| (0..size.0).map(move |x| ((x + y) % 256) as u8))
        .collect();
    let bytes: Vec<u8> = codes.iter().flat_map(|c| [*c; 4]).collect();
    let read = floats(&copy(
        gpu,
        size,
        (format, &bytes),
        wgpu::TextureFormat::Rgba32Float,
    ));
    let mut signed = [0.0_f64; 256];
    let mut seen = [(f64::INFINITY, f64::NEG_INFINITY); 256];
    let mut alpha = 0.0_f64;
    for (code, texel) in codes.iter().zip(read.as_chunks::<4>().0) {
        for v in &texel[..3] {
            let e = decode_error(*code, f64::from(*v));
            let ends = &mut seen[usize::from(*code)];
            *ends = (ends.0.min(e), ends.1.max(e));
            let worst = &mut signed[usize::from(*code)];
            if e.abs() > worst.abs() {
                *worst = e;
            }
        }
        alpha = alpha.max((255.0 * f64::from(texel[3]) - f64::from(*code)).abs());
    }
    print_codes(&format!("decode {format:?}"), &signed);
    let spread = range(seen.map(|(lo, hi)| hi - lo)).1;
    println!("MEASURED decode {format:?}: cùng mã đọc lệch nhau nhiều nhất {spread:.6} mã");
    // Bảng `SRGB_DECODE_MEASURED` của mô hình chỉ có nghĩa khi giá trị đọc ra chỉ phụ thuộc mã.
    assert!(spread < 1e-4, "{format:?}: cùng mã đọc lệch {spread} mã");
    // Mô hình `Store::Adapter` coi hai mã này đọc chính xác (nền của cổng G-B2).
    for code in [0, 255] {
        let e: f64 = signed[code];
        assert!(e.abs() < 1e-3, "{format:?}: mã {code} đọc lệch {e} mã");
    }
    let (lo, hi) = range(signed);
    println!("MEASURED decode {format:?}: δ màu trong [{lo:+.5}, {hi:+.5}], |δ| alpha {alpha:.6}");
    (lo.abs().max(hi.abs()), alpha)
}

/// `ε_q` khi ghi: hàng `k` quét `STEPS` giá trị giữa mã `k` và `k + 1`, đọc từ texture `f32`. Trả `(màu, alpha)`.
fn measure_store(gpu: (&wgpu::Device, &wgpu::Queue), format: wgpu::TextureFormat) -> (f64, f64) {
    let size = (STEPS, 255);
    let source: Vec<f32> = (0..size.1)
        .flat_map(|k| {
            (0..STEPS).map(move |i| f64::from(k) + (f64::from(i) + 0.5) / f64::from(STEPS))
        })
        .flat_map(|p| {
            let v = layer_ref::decode(p / 255.0) as f32;
            [v, v, v, (p / 255.0) as f32]
        })
        .collect();
    let bytes: Vec<u8> = source.iter().flat_map(|v| v.to_le_bytes()).collect();
    let stored = copy(
        gpu,
        size,
        (wgpu::TextureFormat::Rgba32Float, &bytes),
        format,
    );
    // Độ dời có dấu của ngưỡng giữa `k` và `k + 1`: dương là GPU đổi mã muộn.
    let mut shift = [0.0_f64; 256];
    let (mut color, mut alpha, mut off) = (0.0_f64, 0.0_f64, 0);
    for (i, (v, got)) in source
        .as_chunks::<4>()
        .0
        .iter()
        .zip(stored.as_chunks::<4>().0)
        .enumerate()
    {
        let k = i / STEPS as usize;
        let p = 255.0 * layer_ref::encode(f64::from(v[0]));
        for code in &got[..3] {
            let eps = store_eps(p, *code);
            color = color.max(eps);
            if eps > 0.0 {
                off += 1;
            }
            if eps > shift[k].abs() {
                shift[k] = eps.copysign(p - f64::from(*code));
            }
        }
        alpha = alpha.max(store_eps(255.0 * f64::from(v[3]), got[3]));
    }
    print_codes(&format!("store {format:?}"), &shift);
    let (lo, hi) = range(shift);
    println!(
        "MEASURED store {format:?}: ε_q màu {color:.5} (dời ngưỡng [{lo:+.5}, {hi:+.5}]), {off}/{} giá trị khác làm \
         tròn đúng, ε_q alpha {alpha:.6}, bước {:.5} mã",
        3 * size.0 * size.1,
        1.0 / f64::from(STEPS)
    );
    (color, alpha)
}

/// Sai số lớn nhất của adapter `gpu` ở định dạng `format`: `[đọc màu, đọc alpha, ghi màu, ghi alpha]` (mã).
pub(crate) fn srgb_errors(
    gpu: (&wgpu::Device, &wgpu::Queue),
    format: wgpu::TextureFormat,
) -> [f64; 4] {
    let (decode, decode_alpha) = measure_decode(gpu, format);
    let (store, store_alpha) = measure_store(gpu, format);
    [decode, decode_alpha, store, store_alpha]
}

/// `δ` của đủ 256 mã và `ε_q` lúc ghi, hai định dạng; in từng mã. Đỏ khi adapter vượt số mà mô hình khoảng dùng.
#[test]
#[ignore = "đo, chạy tay"]
fn srgb_errors_of_the_software_adapter() {
    let _gpu = lock_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let gpu = (&device, &queue);
    let info = device.adapter_info();
    println!(
        "MEASURED adapter \"{}\" {:?} {:?}, driver \"{} {}\"",
        info.name, info.backend, info.device_type, info.driver, info.driver_info
    );
    let (mut decode, mut store, mut alpha) = (0.0_f64, 0.0_f64, 0.0_f64);
    for format in FORMATS {
        let [d, d_alpha, s, s_alpha] = srgb_errors(gpu, format);
        // Mô hình coi alpha đọc ra là chính xác (tới `f32`).
        assert!(d_alpha < 1e-4, "{format:?}: alpha đọc lệch {d_alpha} mã");
        decode = decode.max(d);
        store = store.max(s);
        alpha = alpha.max(s_alpha);
        let codes: Vec<u8> = (0..=255).flat_map(|c| [c; 4]).collect();
        let back = copy(gpu, (256, 1), (format, &codes), format);
        let moved = codes.iter().zip(&back).filter(|(a, b)| a != b).count();
        println!("MEASURED đọc rồi ghi {format:?}: {moved}/1024 kênh đổi mã");
    }
    assert!(
        decode <= DECODE_DELTA && store <= STORE_EPS && alpha <= STORE_EPS_ALPHA,
        "δ {decode:.5} (trần {DECODE_DELTA}), ε_q màu {store:.5} (trần {STORE_EPS}), ε_q alpha {alpha:.6} (trần \
         {STORE_EPS_ALPHA})"
    );
}
