//! E5.2 spike (KHÔNG phải mã triển khai): so sánh clip bo góc bằng coverage mask (SDF trong shader)
//! với stencil (đa giác rect bo góc ghi vào Stencil8), trên cùng cảnh, cùng GPU.
//!
//! Đo: (1) chất lượng cạnh so với độ phủ giải tích; (2) thời gian khung theo độ sâu lồng K và độ
//! phân giải; (3) byte attachment. Số liệu chỉ có giá trị cho máy chạy.
//!
//! `cargo run --release --example clip_spike`

use std::time::Instant;

use wgpu::util::DeviceExt;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const MAX_K: usize = 16;

const SHADER: &str = r#"
struct Globals { viewport: vec2<f32>, count: u32, pad: u32 };
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var<uniform> clip_rect: array<vec4<f32>, 16>;
@group(0) @binding(2) var<uniform> clip_radius: array<vec4<f32>, 16>;

struct Inst { @location(0) rect: vec4<f32>, @location(1) color: vec4<f32> };
struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) frag: vec2<f32>,
};
const CORNERS = array<vec2<f32>, 6>(
    vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0),
    vec2(0.0, 1.0), vec2(1.0, 0.0), vec2(1.0, 1.0),
);
@vertex
fn vs_quad(@builtin(vertex_index) i: u32, inst: Inst) -> VsOut {
    let p = inst.rect.xy + CORNERS[i] * inst.rect.zw;
    var o: VsOut;
    o.pos = vec4(p.x / g.viewport.x * 2.0 - 1.0, 1.0 - p.y / g.viewport.y * 2.0, 0.0, 1.0);
    o.color = inst.color;
    o.frag = p;
    return o;
}
@vertex
fn vs_poly(@location(0) p: vec2<f32>) -> @builtin(position) vec4<f32> {
    return vec4(p.x / g.viewport.x * 2.0 - 1.0, 1.0 - p.y / g.viewport.y * 2.0, 0.0, 1.0);
}
@fragment
fn fs_poly() {}

fn rrect_cover(p: vec2<f32>, rect: vec4<f32>, radius: f32) -> f32 {
    let half_size = rect.zw * 0.5;
    let q = abs(p - (rect.xy + half_size)) - half_size + vec2(radius);
    let d = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - radius;
    return clamp(0.5 - d, 0.0, 1.0);
}
@fragment
fn fs_plain(in: VsOut) -> @location(0) vec4<f32> { return in.color; }

@fragment
fn fs_cover(in: VsOut) -> @location(0) vec4<f32> {
    var c = 1.0;
    for (var k = 0u; k < g.count; k = k + 1u) {
        c = c * rrect_cover(in.frag, clip_rect[k], clip_radius[k].x);
    }
    return vec4(in.color.rgb, in.color.a * c);
}
"#;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Method {
    None,
    Coverage,
    Stencil,
}

#[derive(Clone, Copy)]
struct Clip {
    rect: [f32; 4],
    radius: f32,
}

fn clips(w: u32, h: u32, k: usize, edge_test: bool) -> Vec<Clip> {
    let (w, h) = (w as f32, h as f32);
    (0..k)
        .map(|i| {
            let inset = i as f32 * 6.0;
            let (x, y, cw, ch) = if edge_test {
                (32.0, 32.0, w - 64.0, h - 64.0)
            } else {
                (w * 0.1, h * 0.1, w * 0.8, h * 0.8)
            };
            Clip {
                rect: [x + inset, y + inset, cw - 2.0 * inset, ch - 2.0 * inset],
                radius: (40.0 - i as f32 * 2.0).max(4.0),
            }
        })
        .collect()
}

/// Đa giác (tam giác quạt từ tâm) của rect bo góc; `seg` đoạn mỗi góc.
fn rrect_polygon(c: &Clip, seg: usize) -> Vec<[f32; 2]> {
    let [x, y, w, h] = c.rect;
    let r = c.radius.min(w / 2.0).min(h / 2.0);
    let centers = [
        (x + w - r, y + r, -std::f32::consts::FRAC_PI_2),
        (x + w - r, y + h - r, 0.0),
        (x + r, y + h - r, std::f32::consts::FRAC_PI_2),
        (x + r, y + r, std::f32::consts::PI),
    ];
    let mut ring = Vec::new();
    for (cx, cy, start) in centers {
        for s in 0..=seg {
            let a = start + std::f32::consts::FRAC_PI_2 * s as f32 / seg as f32;
            ring.push([cx + r * a.cos(), cy + r * a.sin()]);
        }
    }
    let center = [x + w / 2.0, y + h / 2.0];
    let mut tris = Vec::new();
    for i in 0..ring.len() {
        tris.push(center);
        tris.push(ring[i]);
        tris.push(ring[(i + 1) % ring.len()]);
    }
    tris
}

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    name: String,
    stencil4: bool,
}

fn init(software: bool) -> Option<Gpu> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        force_fallback_adapter: software,
        ..Default::default()
    }))
    .ok()?;
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).ok()?;
    let color4 = adapter
        .get_texture_format_features(FORMAT)
        .flags
        .sample_count_supported(4);
    let stencil4 = color4
        && adapter
            .get_texture_format_features(wgpu::TextureFormat::Stencil8)
            .flags
            .sample_count_supported(4);
    Some(Gpu {
        device,
        queue,
        name: adapter.get_info().name,
        stencil4,
    })
}

struct Scene {
    quads: Vec<f32>,
    count: u32,
}

fn fill_scene(w: u32, h: u32, edge_test: bool) -> Scene {
    let (w, h) = (w as f32, h as f32);
    let mut quads = Vec::new();
    if edge_test {
        quads.extend([0.0, 0.0, w, h, 1.0, 1.0, 1.0, 1.0]);
        return Scene { quads, count: 1 };
    }
    // 200 hình bán trong suốt lớn: thước đo fill-rate trong vùng clip.
    for i in 0..200 {
        let f = i as f32;
        let x = (f * 37.0) % (w * 0.5);
        let y = (f * 53.0) % (h * 0.5);
        quads.extend([x, y, w * 0.5, h * 0.5, 0.2, (f % 7.0) / 7.0, 0.5, 0.05]);
    }
    Scene { quads, count: 200 }
}

#[allow(clippy::too_many_arguments)]
fn run(
    gpu: &Gpu,
    (w, h): (u32, u32),
    samples: u32,
    method: Method,
    k: usize,
    edge_test: bool,
    frames: u32,
) -> (f64, Option<Vec<u8>>) {
    let device = &gpu.device;
    let clip_list = clips(w, h, k, edge_test);
    let scene = fill_scene(w, h, edge_test);

    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("spike"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let globals = {
        let mut bytes = Vec::new();
        for v in [w as f32, h as f32] {
            bytes.extend(v.to_le_bytes());
        }
        let count = if method == Method::Coverage {
            k as u32
        } else {
            0
        };
        bytes.extend(count.to_le_bytes());
        bytes.extend(0u32.to_le_bytes());
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: &bytes,
            usage: wgpu::BufferUsages::UNIFORM,
        })
    };
    let pack = |f: &dyn Fn(&Clip) -> [f32; 4]| {
        let mut bytes = vec![0u8; MAX_K * 16];
        for (i, c) in clip_list.iter().enumerate() {
            for (j, v) in f(c).iter().enumerate() {
                bytes[i * 16 + j * 4..i * 16 + j * 4 + 4].copy_from_slice(&v.to_le_bytes());
            }
        }
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: &bytes,
            usage: wgpu::BufferUsages::UNIFORM,
        })
    };
    let rect_buf = pack(&|c| c.rect);
    let radius_buf = pack(&|c| [c.radius, 0.0, 0.0, 0.0]);
    let uniform_entry = |binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[uniform_entry(0), uniform_entry(1), uniform_entry(2)],
    });
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &bgl,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: rect_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: radius_buf.as_entire_binding(),
            },
        ],
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(&bgl)],
        ..Default::default()
    });

    let stencil_face = |compare, pass_op| wgpu::StencilFaceState {
        compare,
        fail_op: wgpu::StencilOperation::Keep,
        depth_fail_op: wgpu::StencilOperation::Keep,
        pass_op,
    };
    let ds = |compare, pass_op| {
        Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Stencil8,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: wgpu::StencilState {
                front: stencil_face(compare, pass_op),
                back: stencil_face(compare, pass_op),
                read_mask: 0xff,
                write_mask: 0xff,
            },
            bias: Default::default(),
        })
    };
    let multisample = wgpu::MultisampleState {
        count: samples,
        mask: !0,
        alpha_to_coverage_enabled: false,
    };
    let quad_attrs = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4];
    let quad_layout = wgpu::VertexBufferLayout {
        array_stride: 32,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &quad_attrs,
    };
    let poly_attrs = wgpu::vertex_attr_array![0 => Float32x2];
    let poly_layout = wgpu::VertexBufferLayout {
        array_stride: 8,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &poly_attrs,
    };
    let content_pipeline = |fs: &str, depth_stencil| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("content"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_quad"),
                compilation_options: Default::default(),
                buffers: &[Some(quad_layout.clone())],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(fs),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FORMAT,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil,
            multisample,
            multiview_mask: None,
            cache: None,
        })
    };
    let poly_pipeline = |compare, pass_op| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("mask"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_poly"),
                compilation_options: Default::default(),
                buffers: &[Some(poly_layout.clone())],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_poly"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::empty(),
                })],
            }),
            primitive: Default::default(),
            depth_stencil: ds(compare, pass_op),
            multisample,
            multiview_mask: None,
            cache: None,
        })
    };
    let plain = content_pipeline("fs_plain", None);
    let cover = content_pipeline("fs_cover", None);
    let stencil_content = (method == Method::Stencil).then(|| {
        content_pipeline(
            "fs_plain",
            ds(wgpu::CompareFunction::Equal, wgpu::StencilOperation::Keep),
        )
    });
    let stencil_inc = (method == Method::Stencil).then(|| {
        poly_pipeline(
            wgpu::CompareFunction::Equal,
            wgpu::StencilOperation::IncrementClamp,
        )
    });

    let quads = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: &scene
            .quads
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<u8>>(),
        usage: wgpu::BufferUsages::VERTEX,
    });
    let polys: Vec<wgpu::Buffer> = clip_list
        .iter()
        .map(|c| {
            let verts = rrect_polygon(c, 16);
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: None,
                contents: &verts
                    .iter()
                    .flat_map(|p| p.iter().flat_map(|v| v.to_le_bytes()))
                    .collect::<Vec<u8>>(),
                usage: wgpu::BufferUsages::VERTEX,
            })
        })
        .collect();
    let poly_counts: Vec<u32> = clip_list
        .iter()
        .map(|c| rrect_polygon(c, 16).len() as u32)
        .collect();

    let size = wgpu::Extent3d {
        width: w,
        height: h,
        depth_or_array_layers: 1,
    };
    let resolve = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("resolve"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let resolve_view = resolve.create_view(&Default::default());
    let msaa = (samples > 1).then(|| {
        device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("msaa"),
                size,
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&Default::default())
    });
    let stencil = (method == Method::Stencil).then(|| {
        device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("stencil"),
                size,
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Stencil8,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&Default::default())
    });

    let draw = || {
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let (view, resolve_target) = match &msaa {
                Some(m) => (m, Some(&resolve_view)),
                None => (&resolve_view, None),
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: if samples > 1 {
                            wgpu::StoreOp::Discard
                        } else {
                            wgpu::StoreOp::Store
                        },
                    },
                })],
                depth_stencil_attachment: stencil.as_ref().map(|view| {
                    wgpu::RenderPassDepthStencilAttachment {
                        view,
                        depth_ops: None,
                        stencil_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(0),
                            store: wgpu::StoreOp::Discard,
                        }),
                    }
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &bind, &[]);
            match method {
                Method::Stencil => {
                    let inc = stencil_inc.as_ref().expect("stencil pipeline");
                    pass.set_pipeline(inc);
                    for (level, (buf, n)) in polys.iter().zip(&poly_counts).enumerate() {
                        pass.set_stencil_reference(level as u32);
                        pass.set_vertex_buffer(0, buf.slice(..));
                        pass.draw(0..*n, 0..1);
                    }
                    pass.set_pipeline(stencil_content.as_ref().expect("content pipeline"));
                    pass.set_stencil_reference(k as u32);
                }
                Method::Coverage => pass.set_pipeline(&cover),
                Method::None => pass.set_pipeline(&plain),
            }
            pass.set_vertex_buffer(0, quads.slice(..));
            pass.draw(0..6, 0..scene.count);
        }
        let readback = frames == 0 || edge_test;
        let buffer = readback.then(|| {
            let padded = (w * 4).div_ceil(256) * 256;
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: u64::from(padded) * u64::from(h),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            encoder.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture: &resolve,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(padded),
                        rows_per_image: Some(h),
                    },
                },
                size,
            );
            (buffer, padded)
        });
        gpu.queue.submit([encoder.finish()]);
        buffer
    };

    if edge_test {
        let (buffer, padded) = draw().expect("readback");
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, |r| r.expect("map"));
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        let data = buffer.slice(..).get_mapped_range().expect("range");
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for row in 0..h as usize {
            let start = row * padded as usize;
            out.extend_from_slice(&data[start..start + (w * 4) as usize]);
        }
        return (0.0, Some(out));
    }

    for _ in 0..10 {
        draw();
    }
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    let start = Instant::now();
    for _ in 0..frames {
        draw();
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
    }
    (
        start.elapsed().as_secs_f64() * 1000.0 / f64::from(frames),
        None,
    )
}

/// Độ phủ giải tích của rect bo góc tại pixel `(px, py)`, lấy mẫu 16x16.
fn analytic_cover(c: &Clip, px: u32, py: u32) -> f32 {
    let [x, y, w, h] = c.rect;
    let r = c.radius;
    let mut hit = 0;
    for sy in 0..16 {
        for sx in 0..16 {
            let p = (
                px as f32 + (sx as f32 + 0.5) / 16.0,
                py as f32 + (sy as f32 + 0.5) / 16.0,
            );
            let (cx, cy) = (x + w / 2.0, y + h / 2.0);
            let q = (
                (p.0 - cx).abs() - w / 2.0 + r,
                (p.1 - cy).abs() - h / 2.0 + r,
            );
            let d = (q.0.max(0.0).hypot(q.1.max(0.0))) + q.0.max(q.1).min(0.0) - r;
            hit += usize::from(d <= 0.0);
        }
    }
    hit as f32 / 256.0
}

fn edge_quality(gpu: &Gpu, method: Method, samples: u32) -> (f32, f32, usize, Vec<u8>) {
    let (w, h) = (256, 256);
    let (_, img) = run(gpu, (w, h), samples, method, 1, true, 0);
    let img = img.expect("image");
    let clip = clips(w, h, 1, true)[0];
    let (mut sum, mut max, mut partial) = (0.0f32, 0.0f32, 0);
    for y in 0..h {
        for x in 0..w {
            let got = f32::from(img[((y * w + x) * 4) as usize]) / 255.0;
            let err = (got - analytic_cover(&clip, x, y)).abs();
            sum += err;
            max = max.max(err);
            partial += usize::from(got > 0.02 && got < 0.98);
        }
    }
    (sum / (w * h) as f32 * 1000.0, max, partial, img)
}

fn write_png(path: &str, w: u32, h: u32, rgba: &[u8]) {
    let file = std::fs::File::create(path).expect("create png");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .expect("png header")
        .write_image_data(rgba)
        .expect("png data");
}

fn main() {
    let software = std::env::args().any(|a| a == "--software");
    let Some(gpu) = init(software) else {
        println!("no adapter");
        return;
    };
    println!(
        "adapter: {} (software={software}); stencil8 4x: {}",
        gpu.name, gpu.stencil4
    );
    println!(
        "\n== Chất lượng cạnh (cạnh bo góc r=40 trên 256x256; sai số so với độ phủ giải tích 16x16)"
    );
    println!("method      msaa  mean_err(x1e-3)  max_err  pixel_cạnh_trung_gian");
    let mut cases = vec![(Method::Coverage, 1), (Method::Stencil, 1)];
    if gpu.stencil4 {
        cases.extend([(Method::Coverage, 4), (Method::Stencil, 4)]);
    }
    for (method, samples) in cases {
        let (mean, max, partial, img) = edge_quality(&gpu, method, samples);
        println!("{method:<10?} {samples:>4}  {mean:>14.3}  {max:>8.3}  {partial:>8}");
        if !software {
            write_png(
                &format!("clip_spike_{method:?}_{samples}x.png").to_lowercase(),
                256,
                256,
                &img,
            );
        }
    }

    println!(
        "\n== Thời gian khung (ms/khung, wall-clock submit+wait, 200 quad bán trong suốt; máy này)"
    );
    println!("kích thước   msaa  K   none   coverage  stencil");
    for &(w, h) in &[(1280u32, 800u32), (3840, 2160)] {
        let frames = if w > 2000 { 30 } else { 100 };
        let msaas: &[u32] = if gpu.stencil4 { &[1, 4] } else { &[1] };
        for &samples in msaas {
            for k in [1usize, 4, 16] {
                let none = run(&gpu, (w, h), samples, Method::None, 0, false, frames).0;
                let cov = run(&gpu, (w, h), samples, Method::Coverage, k, false, frames).0;
                let st = run(&gpu, (w, h), samples, Method::Stencil, k, false, frames).0;
                println!("{w}x{h}  {samples:>4}  {k:>2}  {none:>6.2}  {cov:>8.2}  {st:>7.2}");
            }
        }
    }

    println!("\n== Byte attachment thêm (Stencil8 = 1 B/mẫu; coverage: 0 + uniform 2x256 B)");
    for &(w, h) in &[(1280u64, 800u64), (3840, 2160)] {
        for s in [1u64, 4] {
            println!(
                "{w}x{h} {s}x: stencil {:.2} MiB",
                (w * h * s) as f64 / (1024.0 * 1024.0)
            );
        }
    }
}
