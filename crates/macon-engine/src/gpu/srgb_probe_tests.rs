//! Đo sai số sRGB của adapter phần mềm bằng wgpu thuần (issue #384, WP-BACKDROP 11.3): `δ` khi `textureLoad` giải mã
//! một texel `*Srgb`, `ε_q` khi ghi target `*Srgb` không trộn và có trộn. Đây là đầu vào của các mô hình khoảng 8 bit; test nào
//! so ảnh GPU với một mô hình lấy bộ số của adapter đang chạy ở [`adapter_errors`]. Cách vẽ có target mờ `Rgba16Float`
//! (WP-BACKDROP 11.4) thêm sai số ghi của định dạng đó ([`half_errors`]).
//!
//! Xem số đo: `cargo test -p macon-engine --lib software_adapter -- --nocapture`.
//! Cổng G-B2 so ảnh của lớp nên tới cùng bộ vẽ lớp (PR #379); trần của nó đã được canh ở đây.

use super::format_tests::software_device;
use super::lock::lock_gpu;
use crate::graphics::backdrop_ref::{HalfErrors, SrgbErrors};
use crate::graphics::{blur_ref, layer_ref};

/// `ε_q` khi ghi kênh alpha (lưu tuyến tính) không trộn; đo 0 trên cả llvmpipe lẫn WARP, trần là một bước quét.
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

/// Trần sai số của một adapter đã đo, mỗi cổng một bộ. Hai cổng làm tròn số đo lên mức khác nhau (`ε_q` của llvmpipe: G-K2
/// 0,16, G-B2 0,2) nên không dùng lẫn được.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct AdapterLimits {
    /// Cổng G-K2 (WP-BACKDROP).
    pub(crate) backdrop: SrgbErrors,
    /// Cổng G-B2 (WP-BLUR).
    pub(crate) blur: blur_ref::AdapterErrors,
}

impl AdapterLimits {
    const LLVMPIPE: Self = Self {
        backdrop: SrgbErrors::LLVMPIPE,
        blur: blur_ref::AdapterErrors::LLVMPIPE,
    };

    const WARP: Self = Self {
        backdrop: SrgbErrors::WARP,
        blur: blur_ref::AdapterErrors::WARP,
    };
}

/// Trần của adapter đã đo; `None` khi chưa đo.
fn measured_errors(info: &wgpu::AdapterInfo) -> Option<AdapterLimits> {
    if info.device_type != wgpu::DeviceType::Cpu {
        return None;
    }
    match (info.backend, info.name.as_str()) {
        (wgpu::Backend::Vulkan, name) if name.starts_with("llvmpipe") => {
            Some(AdapterLimits::LLVMPIPE)
        }
        (wgpu::Backend::Dx12, "Microsoft Basic Render Driver") => Some(AdapterLimits::WARP),
        _ => None,
    }
}

/// Trần sai số của adapter đang chạy. Adapter chưa đo thì panic, kể cả khi không đặt `MACON_REQUIRE_GPU`: mượn số
/// của adapter khác cho kết quả không có nghĩa.
pub(crate) fn adapter_errors(info: &wgpu::AdapterInfo) -> AdapterLimits {
    measured_errors(info).unwrap_or_else(|| {
        panic!(
            "chưa đo sai số sRGB của adapter \"{}\" ({:?}, {:?}): lấy số ở dòng MEASURED của \
             `srgb_errors_of_the_software_adapter`, rồi thêm một bộ vào `AdapterLimits`",
            info.name, info.backend, info.device_type
        )
    })
}

/// Trần sai số ghi `Rgba16Float` của adapter đang chạy; nhận diện như [`adapter_errors`].
pub(in crate::gpu) fn half_errors(info: &wgpu::AdapterInfo) -> HalfErrors {
    if adapter_errors(info) == AdapterLimits::WARP {
        HalfErrors::WARP
    } else {
        HalfErrors::LLVMPIPE
    }
}

/// Giá trị của một `f16` hữu hạn không âm.
pub(in crate::gpu) fn half_value(bits: u16) -> f64 {
    let (exponent, fraction) = (i32::from(bits >> 10), f64::from(bits & 1023));
    assert!(exponent < 31, "âm hoặc không hữu hạn: {bits:#06x}");
    if exponent == 0 {
        fraction * 2_f64.powi(-24)
    } else {
        (1.0 + fraction / 1024.0) * 2_f64.powi(exponent - 15)
    }
}

/// Độ lệch có dấu (mã) của giá trị tuyến tính `value` đọc từ texel mã `code`.
fn decode_error(code: u8, value: f64) -> f64 {
    255.0 * layer_ref::encode(value) - f64::from(code)
}

/// `ε_q` nhỏ nhất để `round_options` cho phép lưu `stored` khi giá trị trước làm tròn là `v` (mã): 0 nếu đã làm tròn
/// đúng. Trên 0,5 nghĩa là không mã kề nào giải thích được.
fn store_eps(v: f64, stored: u8) -> f64 {
    ((f64::from(stored) - v).abs() - 0.5).max(0.0)
}

fn adapter(name: &str, backend: wgpu::Backend, device_type: wgpu::DeviceType) -> wgpu::AdapterInfo {
    let mut info = wgpu::AdapterInfo::new(device_type, backend);
    info.name = name.into();
    info
}

const WARP_NAME: &str = "Microsoft Basic Render Driver";

/// Chỉ đúng tổ hợp backend, loại và tên đã đo mới có cặp số.
#[test]
fn srgb_errors_only_for_measured_adapters() {
    use wgpu::Backend::{Dx12, Gl, Vulkan};
    use wgpu::DeviceType::{Cpu, DiscreteGpu, Other};
    let llvmpipe = Some(AdapterLimits::LLVMPIPE);
    let warp = Some(AdapterLimits::WARP);
    for (name, backend, device_type, want) in [
        ("llvmpipe (LLVM 20.1.2, 256 bits)", Vulkan, Cpu, llvmpipe),
        ("llvmpipe (LLVM 22.1.2, 256 bits)", Vulkan, Cpu, llvmpipe),
        (WARP_NAME, Dx12, Cpu, warp),
        // Đúng tên, sai backend hoặc loại.
        ("llvmpipe (LLVM 20.1.2, 256 bits)", Gl, Cpu, None),
        ("llvmpipe (LLVM 20.1.2, 256 bits)", Dx12, Cpu, None),
        ("llvmpipe (LLVM 20.1.2, 256 bits)", Vulkan, Other, None),
        (WARP_NAME, Vulkan, Cpu, None),
        (WARP_NAME, Dx12, DiscreteGpu, None),
        // Tên khác.
        ("Mesa llvmpipe", Vulkan, Cpu, None),
        ("SwiftShader Device (LLVM 10.0.0)", Vulkan, Cpu, None),
        ("Microsoft Basic Render Driver 2", Dx12, Cpu, None),
        ("", Dx12, Cpu, None),
    ] {
        let got = measured_errors(&adapter(name, backend, device_type));
        assert_eq!(got, want, "{name:?}, {backend:?}, {device_type:?}");
    }
}

#[test]
#[should_panic(expected = "chưa đo sai số sRGB")]
fn srgb_errors_reject_an_unmeasured_adapter() {
    let info = adapter(WARP_NAME, wgpu::Backend::Vulkan, wgpu::DeviceType::Cpu);
    adapter_errors(&info);
}

/// Số đo của mỗi adapter nằm trong trần của chính nó và ngoài trần của adapter kia, nên gán nhầm bộ thì phép dò đỏ.
#[test]
fn srgb_errors_of_one_adapter_do_not_cover_the_other() {
    use wgpu::Backend::{Dx12, Vulkan};
    let cpu = wgpu::DeviceType::Cpu;
    let llvmpipe = adapter_errors(&adapter("llvmpipe (LLVM 22.1.2, 256 bits)", Vulkan, cpu));
    let warp = adapter_errors(&adapter(WARP_NAME, Dx12, cpu));
    // `δ`, `ε_q` lớn nhất đã đo (CI của PR #430).
    let (on_llvmpipe, on_warp) = ((0.3424, 0.15869), (0.00004, 0.34326));
    assert!(llvmpipe.backdrop.cover(on_llvmpipe.0, on_llvmpipe.1));
    assert!(warp.backdrop.cover(on_warp.0, on_warp.1));
    assert!(!warp.backdrop.cover(on_llvmpipe.0, on_llvmpipe.1));
    assert!(!llvmpipe.backdrop.cover(on_warp.0, on_warp.1));
    // Cổng G-B2: từng số một, số kia bằng 0.
    let (llvmpipe, warp) = (llvmpipe.blur, warp.blur);
    assert!(llvmpipe.cover(on_llvmpipe.1, on_llvmpipe.0, on_llvmpipe.1));
    assert!(warp.cover(on_warp.1, on_warp.0, on_warp.1));
    assert!(!warp.cover(0.0, on_llvmpipe.0, 0.0));
    assert!(!llvmpipe.cover(on_warp.1, 0.0, 0.0));
    assert!(!llvmpipe.cover(0.0, 0.0, on_warp.1));
}

/// Trần của G-B2 đúng số đã quyết (2026-12-25): ghi, đọc, ghi có trộn.
#[test]
fn blur_limits_are_the_decided_numbers() {
    let numbers = |limits: AdapterLimits| {
        let e = limits.blur;
        [e.store, e.load, e.blend]
    };
    assert_eq!(numbers(AdapterLimits::LLVMPIPE), [0.2, 0.35, 0.2]);
    assert_eq!(numbers(AdapterLimits::WARP), [0.35, 0.001, 0.35]);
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

/// Chép từng pixel của ảnh `bytes` (định dạng `from`) sang target `to` bằng một lượt vẽ, trả byte của target. `under` là
/// byte có sẵn của target: có thì trộn src-over premultiplied lên nó, không thì ghi thẳng. Bề rộng phải cho hàng là bội
/// của 256 byte.
fn copy(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    size: (u32, u32),
    (from, bytes): (wgpu::TextureFormat, &[u8]),
    to: wgpu::TextureFormat,
    under: Option<&[u8]>,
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
    if let Some(under) = under {
        queue.write_texture(target.as_image_copy(), under, row(to), target.size());
    }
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
                blend: under.map(|_| wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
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
                    load: match under {
                        Some(_) => wgpu::LoadOp::Load,
                        None => wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    },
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
        None,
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
        None,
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
pub(crate) fn measure_errors(
    gpu: (&wgpu::Device, &wgpu::Queue),
    format: wgpu::TextureFormat,
) -> [f64; 4] {
    let (decode, decode_alpha) = measure_decode(gpu, format);
    let (store, store_alpha) = measure_store(gpu, format);
    [decode, decode_alpha, store, store_alpha]
}

/// `δ` của đủ 256 mã và `ε_q` lúc ghi, hai định dạng; in từng mã. Đỏ khi adapter vượt cặp số của chính nó trong mô hình
/// khoảng, hoặc chưa có cặp số (số đo vẫn được in trước).
#[test]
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
        let [d, d_alpha, s, s_alpha] = measure_errors(gpu, format);
        // Mô hình coi alpha đọc ra là chính xác (tới `f32`).
        assert!(d_alpha < 1e-4, "{format:?}: alpha đọc lệch {d_alpha} mã");
        decode = decode.max(d);
        store = store.max(s);
        alpha = alpha.max(s_alpha);
        let codes: Vec<u8> = (0..=255).flat_map(|c| [c; 4]).collect();
        let back = copy(gpu, (256, 1), (format, &codes), format, None);
        let moved = codes.iter().zip(&back).filter(|(a, b)| a != b).count();
        println!("MEASURED đọc rồi ghi {format:?}: {moved}/1024 kênh đổi mã");
    }
    let limits = adapter_errors(&info);
    let limit = limits.backdrop;
    assert!(
        limit.cover(decode, store) && alpha <= STORE_EPS_ALPHA,
        "δ {decode:.5}, ε_q màu {store:.5} (trần {limit:?}), ε_q alpha {alpha:.6} (trần {STORE_EPS_ALPHA})"
    );
    assert!(
        limits.blur.cover(store, decode, 0.0),
        "G-B2: ghi {store:.5}, đọc {decode:.5} (trần {:?})",
        limits.blur
    );
}

/// Sai số ghi `Rgba16Float` không trộn: mỗi quãng nhị phân từ `2^-14` tới 1 quét 1.024 bước `f16`, bốn điểm lệch nhau mỗi
/// bước. Đơn vị `2^-10` của giá trị, như [`HalfErrors`]. Đọc lại `f16` là phép đổi chính xác nên không đo.
#[test]
fn half_store_errors_of_the_software_adapter() {
    let _gpu = lock_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let size = (1024, 14);
    let source: Vec<f32> = (1..=size.1 as i32)
        .flat_map(|e| {
            (0..size.0).flat_map(move |i| {
                [0.002, 0.49, 0.51, 0.998]
                    .map(|t| ((1.0 + (f64::from(i) + t) / 1024.0) * 2_f64.powi(-e)) as f32)
            })
        })
        .collect();
    let bytes: Vec<u8> = source.iter().flat_map(|v| v.to_le_bytes()).collect();
    let stored = copy(
        (&device, &queue),
        size,
        (wgpu::TextureFormat::Rgba32Float, &bytes),
        wgpu::TextureFormat::Rgba16Float,
        None,
    );
    let errors = source.iter().zip(stored.as_chunks::<2>().0).map(|(v, b)| {
        let v = f64::from(*v);
        (half_value(u16::from_le_bytes(*b)) / v - 1.0) * 1024.0
    });
    let (lo, hi) = range(errors);
    let info = device.adapter_info();
    println!(
        "MEASURED store Rgba16Float trên \"{}\", driver \"{} {}\": lệch [{lo:+.5}, {hi:+.5}] × 2^-10",
        info.name, info.driver, info.driver_info
    );
    let limit = half_errors(&info);
    assert!(
        limit.cover(-lo, hi),
        "lệch [{lo:+.5}, {hi:+.5}], trần {limit:?}"
    );
}

/// Nguồn của một lượt trộn.
#[derive(Clone, Copy, Debug)]
enum Source {
    /// Màu quét, alpha cố định.
    Alpha(f32),
    /// Trắng premultiplied: màu và alpha cùng quét.
    White,
}

/// `ε_q` khi ghi có trộn src-over lên target phẳng mã `under` (cả bốn kênh): `STEPS` giá trị nguồn giữa mỗi hai mã kề.
/// Số màu gộp cả sai số giải mã target của adapter; `under` 0 thì không có phần đó. Trả `(màu, alpha)`.
fn measure_blend(
    gpu: (&wgpu::Device, &wgpu::Queue),
    format: wgpu::TextureFormat,
    source: Source,
    under: u8,
) -> (f64, f64) {
    let size = (STEPS, 255);
    let texels: Vec<[f32; 2]> = (0..size.1)
        .flat_map(|k| {
            (0..STEPS).map(move |i| f64::from(k) + (f64::from(i) + 0.5) / f64::from(STEPS))
        })
        .map(|p| match source {
            Source::Alpha(a) => [layer_ref::decode(p / 255.0) as f32, a],
            Source::White => [(p / 255.0) as f32; 2],
        })
        .collect();
    let bytes: Vec<u8> = texels
        .iter()
        .flat_map(|[v, a]| [*v, *v, *v, *a])
        .flat_map(f32::to_le_bytes)
        .collect();
    let stored = copy(
        gpu,
        size,
        (wgpu::TextureFormat::Rgba32Float, &bytes),
        format,
        Some(&vec![under; bytes.len() / 4]),
    );
    let linear = f64::from(under) / 255.0;
    let (mut color, mut alpha, mut off, mut count) = ((0.0_f64, 0.0, 0), 0.0_f64, 0, 0);
    for ([v, a], got) in texels.iter().zip(stored.as_chunks::<4>().0) {
        let (v, a) = (f64::from(*v), f64::from(*a));
        alpha = alpha.max(store_eps(255.0 * (a + (1.0 - a) * linear), got[3]));
        let sum = v + (1.0 - a) * layer_ref::decode(linear);
        // Trên 1 thì target kẹp, không đo được chỗ làm tròn.
        if sum > 1.0 {
            continue;
        }
        let want = 255.0 * layer_ref::encode(sum);
        for code in &got[..3] {
            let eps = store_eps(want, *code);
            if eps > color.0 {
                color = (eps, want, *code);
            }
            off += usize::from(eps > 0.0);
            count += 1;
        }
    }
    assert!(count > 0, "{source:?} trên mã {under}: không mẫu nào");
    println!(
        "MEASURED blend {format:?}, {source:?} trên mã {under}: ε_q màu {:.5} (giá trị {:.4}, GPU {}), {off}/{count} giá \
         trị khác làm tròn đúng, ε_q alpha {alpha:.6}",
        color.0, color.1, color.2
    );
    (color.0, alpha)
}

/// `ε_q` khi ghi có trộn trên nền bất kỳ (#325). Chỉ in số: cổng G-B2 không ghép lên nền ngoài mã 0 và 255, hai mã đó do
/// [`blended_store_errors_on_exact_backgrounds_of_the_software_adapter`] canh.
#[test]
fn blended_store_errors_of_the_software_adapter() {
    let _gpu = lock_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let info = device.adapter_info();
    for format in FORMATS {
        let (mut color, mut alpha) = (0.0_f64, 0.0_f64);
        for source in [Source::Alpha(0.0), Source::Alpha(0.5), Source::White] {
            for under in [0, 30, 96, 188] {
                let (c, a) = measure_blend((&device, &queue), format, source, under);
                (color, alpha) = (color.max(c), alpha.max(a));
            }
        }
        println!(
            "MEASURED blend {format:?} trên \"{}\" {:?}: ε_q màu lớn nhất {color:.5}, alpha {alpha:.6}",
            info.name, info.backend
        );
    }
}

/// Nguồn premultiplied của phép dò trên nền đọc chính xác: màu thẳng (mã) của từng kênh. Alpha quét để giá trị sau trộn của
/// kênh trắng (nền 0) hoặc đen (nền 255) đi qua đúng `STEPS` điểm giữa mỗi hai mã; kênh khác dày hơn trong tầm của nó.
fn exact_sources(under: u8) -> [[u8; 3]; 2] {
    match under {
        0 => [[255; 3], [220, 40, 40]],
        255 => [[0; 3], [220, 40, 40]],
        _ => panic!("nền mã {under} không đọc chính xác"),
    }
}

/// Texel nguồn của [`measure_exact_blend`]: `a = decode(p)` trên nền 0, `a = 1 − decode(p)` trên nền 255, màu `decode(c)·a`.
fn exact_texels(under: u8, straight: [u8; 3]) -> Vec<[f32; 4]> {
    let color = straight.map(|c| layer_ref::decode(f64::from(c) / 255.0));
    (0..255 * STEPS)
        .map(|i| {
            let p = layer_ref::decode((f64::from(i) + 0.5) / f64::from(STEPS) / 255.0);
            let a = if under == 0 { p } else { 1.0 - p };
            let [r, g, b] = color.map(|c| (c * a) as f32);
            [r, g, b, a as f32]
        })
        .collect()
}

/// Kết quả so `stored` với phép trộn tính bằng `f64`.
#[derive(Debug)]
struct BlendError {
    /// `ε_q` màu lớn nhất.
    color: f64,
    /// Giá trị trước làm tròn (mã) và mã GPU ở chỗ đó.
    at: (f64, u8),
    /// `ε_q` alpha lớn nhất.
    alpha: f64,
    /// Số điểm ít nhất giữa hai mã kề, trên mọi cặp mã trong tầm của mỗi kênh.
    fewest: u32,
}

/// So mã đã lưu với `v + (1 − a)·B` của từng texel, nền `under` (0 hoặc 255, đọc chính xác).
fn blend_error(under: u8, straight: [u8; 3], texels: &[[f32; 4]], stored: &[u8]) -> BlendError {
    let back = f64::from(under / 255);
    let mut out = BlendError {
        color: 0.0,
        at: (0.0, 0),
        alpha: 0.0,
        fewest: u32::MAX,
    };
    let mut hits = [[0_u32; 256]; 3];
    let stored = stored.as_chunks::<4>().0;
    assert_eq!(texels.len(), stored.len());
    for (texel, got) in texels.iter().zip(stored) {
        let texel = texel.map(f64::from);
        let sum = |c: usize| texel[c] + (1.0 - texel[3]) * back;
        out.alpha = out.alpha.max(store_eps(255.0 * sum(3), got[3]));
        for c in 0..3 {
            let want = 255.0 * layer_ref::encode(sum(c));
            hits[c][want as usize] += 1;
            let eps = store_eps(want, got[c]);
            if eps > out.color {
                (out.color, out.at) = (eps, (want, got[c]));
            }
        }
    }
    for (hits, c) in hits.iter().zip(straight) {
        // Nền 0: `[0, c]`; nền 255: `[c, 255]`.
        let codes = usize::from(c.min(under))..usize::from(c.max(under));
        out.fewest = out.fewest.min(*hits[codes].iter().min().expect("có mã"));
    }
    out
}

/// `ε_q` màu và alpha lớn nhất khi ghi có trộn src-over lên nền mã 0 và 255, `STEPS` điểm giữa mỗi hai mã. Đây là lần ghép
/// cuối của cổng G-B2 (đỏ, đen trên trắng; trắng trên đen). Trả `(màu, alpha)`.
pub(crate) fn measure_exact_blend(
    gpu: (&wgpu::Device, &wgpu::Queue),
    format: wgpu::TextureFormat,
) -> (f64, f64) {
    let (mut color, mut alpha) = (0.0_f64, 0.0_f64);
    for under in [0, 255] {
        for straight in exact_sources(under) {
            let texels = exact_texels(under, straight);
            let bytes: Vec<u8> = texels
                .iter()
                .flatten()
                .flat_map(|v| v.to_le_bytes())
                .collect();
            let mut stored = copy(
                gpu,
                (STEPS, 255),
                (wgpu::TextureFormat::Rgba32Float, &bytes),
                format,
                Some(&vec![under; bytes.len() / 4]),
            );
            if format == wgpu::TextureFormat::Bgra8UnormSrgb {
                stored
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .for_each(|p| p.swap(0, 2));
            }
            let e = blend_error(under, straight, &texels, &stored);
            println!(
                "MEASURED blend {format:?}, {straight:?} trên mã {under}: ε_q màu {:.5} (giá trị {:.4}, GPU {}), ε_q alpha \
                 {:.6}, ít nhất {} điểm mỗi cặp mã",
                e.color, e.at.0, e.at.1, e.alpha, e.fewest
            );
            assert!(e.fewest >= STEPS, "{straight:?} trên mã {under}: {e:?}");
            (color, alpha) = (color.max(e.color), alpha.max(e.alpha));
        }
    }
    (color, alpha)
}

/// Phép so của [`measure_exact_blend`] trên ảnh giả: làm tròn đúng cho 0; ngưỡng dời 0,25 mã vượt trần có trộn của llvmpipe
/// nhưng không vượt của WARP; dời 0,4 mã vượt cả hai.
#[test]
fn blend_error_detects_a_store_above_the_limit() {
    let blend = |limits: AdapterLimits, e: f64| limits.blur.cover(0.0, 0.0, e);
    for under in [0, 255] {
        for straight in exact_sources(under) {
            let texels = exact_texels(under, straight);
            let back = f64::from(under / 255);
            let stored = |shift: f64| -> Vec<u8> {
                texels
                    .iter()
                    .flat_map(|t| {
                        let t = t.map(f64::from);
                        let sum = |c: usize| t[c] + (1.0 - t[3]) * back;
                        let [r, g, b] = [0, 1, 2]
                            .map(|c| (255.0 * layer_ref::encode(sum(c)) + shift).round() as u8);
                        [r, g, b, (255.0 * sum(3)).round() as u8]
                    })
                    .collect()
            };
            let error = |shift| blend_error(under, straight, &texels, &stored(shift));
            let exact = error(0.0);
            assert!(exact.color < 1e-9 && exact.alpha < 1e-9, "{exact:?}");
            assert!(
                exact.fewest >= STEPS,
                "{straight:?} trên {under}: {exact:?}"
            );
            for (shift, on_llvmpipe, on_warp) in [
                (0.15, true, true),
                (0.25, false, true),
                (-0.25, false, true),
                (0.4, false, false),
            ] {
                let e = error(shift);
                assert!((e.color - f64::abs(shift)).abs() < 2e-3, "{shift}: {e:?}");
                assert_eq!(
                    blend(AdapterLimits::LLVMPIPE, e.color),
                    on_llvmpipe,
                    "{e:?}"
                );
                assert_eq!(blend(AdapterLimits::WARP, e.color), on_warp, "{e:?}");
            }
        }
    }
}

/// `ε_q` có trộn trên nền mã 0 và 255 không vượt trần của chính adapter (#325). Đỏ thì báo mã và giá trị, không tăng hằng.
#[test]
fn blended_store_errors_on_exact_backgrounds_of_the_software_adapter() {
    let _gpu = lock_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let measured = FORMATS.map(|format| measure_exact_blend((&device, &queue), format));
    let limit = adapter_errors(&device.adapter_info()).blur;
    for (format, (color, alpha)) in FORMATS.iter().zip(measured) {
        assert!(
            limit.cover(0.0, 0.0, color) && alpha <= limit.blend,
            "{format:?}: ε_q có trộn, màu {color:.5}, alpha {alpha:.6} (trần {limit:?})"
        );
    }
}
