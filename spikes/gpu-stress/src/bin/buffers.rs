//! P2.6: buffer instance tạo mới mỗi khung (3 buffer, như engine hiện tại) so với buffer cố định + `write_buffer`.
//! wgpu thuần, một pipeline instanced đơn giản, đích 1280x800. Cùng dữ liệu cho cả hai cách.
//!
//! `buffers [--software] [--frames 500] [--rects 300] [--glyphs 2500]`
//! Ghi: thời gian CPU dựng + submit (p50/p95) và thời gian tường tới khi GPU xong (p50/p95/p99).

use std::time::{Duration, Instant};

use wgpu::util::DeviceExt;

const STRIDE: u64 = 64; // BYTES_PER_QUAD của engine (xem render.rs)
const SHADER: &str = r#"
struct Inst { @location(0) rect: vec4<f32>, @location(1) color: vec4<f32>, @location(2) a: vec4<f32>, @location(3) b: vec4<f32> };
@vertex fn vs(@builtin(vertex_index) v: u32, i: Inst) -> @builtin(position) vec4<f32> {
    var c = array<vec2<f32>, 6>(vec2(0.,0.), vec2(1.,0.), vec2(0.,1.), vec2(1.,0.), vec2(1.,1.), vec2(0.,1.));
    let p = i.rect.xy + c[v] * i.rect.zw;
    return vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
@fragment fn fs() -> @location(0) vec4<f32> { return vec4(0.3, 0.5, 0.8, 1.0); }
"#;

fn arg<T: std::str::FromStr>(name: &str, default: T) -> T {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn pct(sorted: &[Duration], p: usize) -> f64 {
    sorted[(sorted.len() * p / 100).min(sorted.len() - 1)].as_secs_f64() * 1000.0
}

fn instance_bytes(count: usize, seed: u32) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(count * STRIDE as usize);
    for i in 0..count {
        let x = ((i as u32 * 37 + seed) % 100) as f32 / 110.0;
        let y = ((i as u32 * 53 + seed) % 100) as f32 / 110.0;
        for f in [
            x, y, 0.01_f32, 0.01, 0.3, 0.5, 0.8, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ] {
            bytes.extend_from_slice(&f.to_le_bytes());
        }
    }
    bytes
}

fn main() {
    let software = std::env::args().any(|a| a == "--software");
    let frames: usize = arg("--frames", 500);
    let counts = [arg("--rects", 300usize), arg("--glyphs", 2500usize), 1usize];
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        force_fallback_adapter: software,
        ..Default::default()
    }))
    .expect("adapter");
    println!(
        "adapter: {} ({:?}); instance mỗi khung: {:?} (3 buffer)",
        adapter.get_info().name,
        adapter.get_info().backend,
        counts
    );
    let (device, queue) =
        pollster::block_on(adapter.request_device(&Default::default())).expect("device");
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: 1280,
            height: 800,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = target.create_view(&Default::default());
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let attrs: Vec<wgpu::VertexAttribute> = (0..4)
        .map(|i| wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: i * 16,
            shader_location: i as u32,
        })
        .collect();
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: None,
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: STRIDE,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &attrs,
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });
    let data: Vec<Vec<u8>> = counts
        .iter()
        .enumerate()
        .map(|(i, &c)| instance_bytes(c, i as u32))
        .collect();
    let persistent: Vec<wgpu::Buffer> = counts
        .iter()
        .map(|&c| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: c as u64 * STRIDE,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        })
        .collect();

    // Một khung; `fresh` = tạo buffer mới, ngược lại ghi vào buffer cố định. Trả (CPU tới submit, tường tới khi GPU xong).
    let frame = |fresh: bool| -> (Duration, Duration) {
        let start = Instant::now();
        let created: Vec<wgpu::Buffer>;
        let buffers: &[wgpu::Buffer] = if fresh {
            created = data
                .iter()
                .map(|d| {
                    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: None,
                        contents: d,
                        usage: wgpu::BufferUsages::VERTEX,
                    })
                })
                .collect();
            &created
        } else {
            for (buffer, d) in persistent.iter().zip(&data) {
                queue.write_buffer(buffer, 0, d);
            }
            &persistent
        };
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&pipeline);
            for (buffer, &count) in buffers.iter().zip(&counts) {
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..6, 0..count as u32);
            }
        }
        queue.submit([encoder.finish()]);
        let cpu = start.elapsed();
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        (cpu, start.elapsed())
    };

    println!("| Cách | CPU tới submit p50 / p95 | Tường tới khi GPU xong p50 / p95 / p99 |");
    println!("|---|---|---|");
    for round in 0..2 {
        for fresh in [round == 0, round != 0] {
            for _ in 0..20 {
                frame(fresh);
            }
            let mut cpu = Vec::new();
            let mut wall = Vec::new();
            for _ in 0..frames {
                let (c, w) = frame(fresh);
                cpu.push(c);
                wall.push(w);
            }
            cpu.sort();
            wall.sort();
            println!(
                "| {} (lượt {}) | {:.3} / {:.3} ms | {:.3} / {:.3} / {:.3} ms |",
                if fresh {
                    "tạo mới 3 buffer/khung"
                } else {
                    "buffer cố định + write_buffer"
                },
                round + 1,
                pct(&cpu, 50),
                pct(&cpu, 95),
                pct(&wall, 50),
                pct(&wall, 95),
                pct(&wall, 99)
            );
        }
    }
}
