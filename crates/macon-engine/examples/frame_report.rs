//! Công cụ profiler khung (ADR 0017 R0-PROFILE): in bảng p50/p95/p99 từ chuỗi `FrameStats` và đo chi phí.
//!
//! Sáu chế độ (đối số đầu):
//!
//! - `overhead` (mặc định): lưới terminal R×C (mặc định 60×200 = 12.000 ô, tải của `term_grid_bench`) vẽ
//!   bằng MỘT `OffscreenRenderer`, đổi mức đo `Off`/`Counters`/`Timings`/`GpuTimings` xen kẽ theo khối để
//!   các mức chịu cùng nhiễu nền. In thời gian mỗi lần `render` (đồng hồ tường, gồm đọc ảnh về) theo
//!   mức, chênh lệch so với `Off`, và `FrameReport` của từng mức (pha CPU, GPU).
//! - `copy`: chi phí chép cả khung (đường F/P/C của QĐ-9 so với đường D), bằng wgpu trực tiếp trên
//!   cùng loại adapter: `copy_texture_to_texture` và một pass blit 1:1, ở 1920×1080 và 3840×2160, thời gian
//!   GPU (timestamp) và CPU (ghi lệnh + submit). Đường D là thời gian GPU vẽ lưới terminal bằng engine ở
//!   cùng độ phân giải; F ≈ D + chép. Phạm vi CPU của D và của hai đường chép KHÔNG như nhau (xem ghi chú
//!   in cuối bảng).
//! - `window`: mở cửa sổ thật, vẽ liên tục lưới terminal trong `--seconds` giây ở mức `--level`, gom
//!   `Context::frame_stats` mỗi sự kiện rồi in `FrameReport`. Cần màn hình; không chạy trên CI.
//! - `gradient` (WP-GRAD mục 5): mức `GpuTimings`, mỗi cảnh 5 khung khởi động rồi 200 khung đo, in p50/p95/p99
//!   thời gian GPU (timestamp) và CPU (`encode_ns + upload_ns`), số lượt vẽ, byte instance và số khung đo có
//!   lùi (`effects_skipped > 0`). Mẫu GPU về trễ nên được ghép với khung nguồn theo `GpuSample::attempt_id`:
//!   chỉ lấy mẫu của 200 khung đo (mẫu của khung khởi động bị loại), rồi vẽ thêm vài khung không đo để thu
//!   mẫu trễ của khung đo cuối. Cảnh: một hình toàn màn hình (màu đặc, gradient tuyến tính 2 và 8 stop,
//!   xuyên tâm 8 stop) và 1.000 hình (lưới 40 × 25; toàn màu đặc, toàn gradient 8 stop mỗi hình một bảng
//!   stop, bàn cờ màu đặc/gradient: cái giá của pipeline riêng là lượt vẽ bị gãy), ở 1920 × 1080 và
//!   2560 × 1440. Số trên adapter phần mềm (llvmpipe/lavapipe, WARP) không phải số ms của GPU thật.
//! - `shadow` (WP-SHADOW mục 5): cùng cách đo với `gradient` (5 khung khởi động, 200 khung đo, mẫu GPU ghép
//!   theo `attempt_id`), scale 1, σ 16 dp. Cảnh: 100 thẻ 300 × 200 dp bo góc 12 dp (lưới 10 × 10 chồng nhau)
//!   không bóng, bóng ngoài, bóng trong, cả hai; một bóng ngoài phủ cả đích (hình đặt ngoài đích, offset kéo
//!   hình bóng về) và một bóng trong phủ cả đích; ở 1920 × 1080 và 2560 × 1440. In thêm số bóng mỗi khung.
//! - `viewports` (WP-RT1 3.6): cảnh UI 1280 × 720 dp (400 hình) cộng M viewport 200 × 120 dp (30 hình mỗi cái), M
//!   ∈ {0, 4, 15}. Mức `Timings`: `--frames` khung khởi động mỗi cảnh, rồi `--rounds` vòng, mỗi vòng `--frames`
//!   khung mỗi cảnh (thứ tự cảnh xoay theo vòng để các cảnh chịu cùng nhiễu nền); in p50/p95/p99 thời gian mỗi lần
//!   `render` (đồng hồ tường, gồm đọc ảnh về: độ trễ "submit → xong" của offscreen) và `encode_ns`, rồi dòng "khung
//!   cuối" (primitive, lượt vẽ, pass, byte instance) của mỗi cảnh. Sau đó, mức `GpuTimings` như chế độ `gradient`
//!   (5 khung khởi động, 200 khung đo, mẫu GPU ghép theo `attempt_id`). Chỉ dùng API có từ trước WP-RT1, nên cùng
//!   tệp này dựng được trên `main` để so ABBA. Số trên adapter phần mềm không phải số ms của GPU thật.
//!
//! `cargo run --release --example frame_report -- [overhead|copy|window|gradient|shadow|viewports] [--rows 60] [--cols 200]
//! [--frames 60] [--rounds 8] [--software] [--seconds 10] [--level off|counters|timings|gpu]`
//!
//! Số đo là của máy chạy, bị nhiễu bởi tải nền; chạy lại vài lần. Không dùng thời gian làm cổng CI.

#[allow(dead_code)]
#[path = "term_grid_bench/workload.rs"]
mod workload;

use std::process::ExitCode;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use macon_engine::Error;
use macon_engine::display_list::{DisplayList, RectPrimitive, TextPrimitive, ViewportPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::graphics::effect::BoxShadow;
use macon_engine::graphics::gradient::{
    GradientStop, LinearGradient, Paint, RadialGradient, Spread,
};
use macon_engine::offscreen::{OffscreenConfig, OffscreenRenderer};
use macon_engine::platform::{self, App, Context, PlatformEvent, RedrawMode, WindowConfig};
use macon_engine::profile::{FrameReport, FrameStats, GpuSample, Percentiles, ProfileLevel};
use macon_engine::scheduler::TimerId;
use macon_engine::text::{FontFamily, TextStyle, TextSystem};
use workload::{Mode, Scenario, frame_lines, pieces};

const FONT_DP: f32 = 14.0;
const FONT: &[u8] = include_bytes!("../tests/fonts/BeVietnamPro-Regular.ttf");
const LEVELS: [ProfileLevel; 4] = [
    ProfileLevel::Off,
    ProfileLevel::Counters,
    ProfileLevel::Timings,
    ProfileLevel::GpuTimings,
];

struct Args {
    command: String,
    rows: usize,
    cols: usize,
    frames: usize,
    rounds: usize,
    software: bool,
    seconds: u64,
    level: ProfileLevel,
}

fn parse_level(name: &str) -> Result<ProfileLevel, String> {
    match name {
        "off" => Ok(ProfileLevel::Off),
        "counters" => Ok(ProfileLevel::Counters),
        "timings" => Ok(ProfileLevel::Timings),
        "gpu" => Ok(ProfileLevel::GpuTimings),
        other => Err(format!("mức đo lạ: {other}")),
    }
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args {
        command: "overhead".into(),
        rows: 60,
        cols: 200,
        frames: 60,
        rounds: 8,
        software: false,
        seconds: 10,
        level: ProfileLevel::GpuTimings,
    };
    let mut it = std::env::args().skip(1).peekable();
    if let Some(first) = it.peek()
        && !first.starts_with("--")
    {
        args.command = it.next().unwrap_or_default();
    }
    while let Some(flag) = it.next() {
        let mut value = |name: &str| it.next().ok_or(format!("{name} cần một giá trị"));
        let number = |v: String, name: &str| v.parse::<usize>().map_err(|e| format!("{name}: {e}"));
        match flag.as_str() {
            "--rows" => args.rows = number(value("--rows")?, "--rows")?,
            "--cols" => args.cols = number(value("--cols")?, "--cols")?,
            "--frames" => args.frames = number(value("--frames")?, "--frames")?,
            "--rounds" => args.rounds = number(value("--rounds")?, "--rounds")?,
            "--seconds" => args.seconds = number(value("--seconds")?, "--seconds")? as u64,
            "--level" => args.level = parse_level(&value("--level")?)?,
            "--software" => args.software = true,
            other => return Err(format!("đối số lạ: {other}")),
        }
    }
    if args.rows == 0 || args.cols == 0 || args.frames == 0 || args.rounds == 0 {
        return Err("rows, cols, frames, rounds phải > 0".into());
    }
    Ok(args)
}

fn style() -> TextStyle {
    TextStyle::new(FONT_DP).family(FontFamily::Monospace)
}

/// Hệ thống chữ với font nhúng (kết quả không phụ thuộc font của máy).
fn text_system() -> Result<TextSystem, String> {
    TextSystem::with_font_data(FONT.to_vec()).map_err(|e| e.to_string())
}

/// Khung `frame` của lưới `rows`×`cols` (một `TextPrimitive` mỗi hàng) và kích thước (dp) của lưới.
fn grid(text: &mut TextSystem, rows: usize, cols: usize, frame: usize) -> (DisplayList, Size) {
    let style = style();
    let cell = text.measure("M", &style);
    let mut list = DisplayList::new();
    for piece in pieces(
        Mode::Rows,
        &frame_lines(Scenario::Steady, frame, rows, cols),
    ) {
        list.push_text(TextPrimitive::new(
            Point::new(
                piece.col as f32 * cell.width,
                piece.row as f32 * cell.height,
            ),
            piece.text,
            Color::rgb(0.9, 0.9, 0.9),
            style,
        ));
    }
    let size = Size::new(
        (cols as f32 * cell.width).ceil(),
        (rows as f32 * cell.height).ceil(),
    );
    (list, size)
}

fn ms(ns: u64) -> f64 {
    ns as f64 / 1e6
}

fn row(p: Option<Percentiles>) -> String {
    p.map_or("— | — | — | 0".into(), |p| {
        format!(
            "{:.3} | {:.3} | {:.3} | {}",
            ms(p.p50),
            ms(p.p95),
            ms(p.p99),
            p.count
        )
    })
}

/// Bộ vẽ offscreen; `Ok(None)` (đã in `SKIPPED`) khi không có adapter.
fn renderer(software: bool, level: ProfileLevel) -> Result<Option<OffscreenRenderer>, String> {
    let config = OffscreenConfig::new()
        .with_prefer_software(software)
        .with_profile_level(level);
    match OffscreenRenderer::new(config) {
        Ok(r) => Ok(Some(r)),
        Err(e @ Error::NoAdapter(_)) => {
            println!("SKIPPED: {e}");
            Ok(None)
        }
        Err(e) => Err(e.to_string()),
    }
}

fn run_overhead(args: &Args) -> Result<(), String> {
    let Some(mut r) = renderer(args.software, ProfileLevel::Off)? else {
        return Ok(());
    };
    let mut text = text_system()?;
    let (list, size) = grid(&mut text, args.rows, args.cols, 0);
    println!(
        "## overhead: lưới {}x{} ({} ô), {} khung x {} vòng mỗi mức, adapter {}\n",
        args.rows,
        args.cols,
        args.rows * args.cols,
        args.frames,
        args.rounds,
        r.adapter_name()
    );
    // Khởi động: glyph vào atlas, bố cục vào bộ nhớ đệm, pipeline/driver ấm.
    for _ in 0..args.frames {
        r.render(&list, size, 1.0, Color::BLACK, Some(&mut text))
            .map_err(|e| e.to_string())?;
    }
    let mut wall: Vec<Vec<u64>> = vec![Vec::new(); LEVELS.len()];
    let mut stats: Vec<Vec<FrameStats>> = vec![Vec::new(); LEVELS.len()];
    for round in 0..args.rounds {
        // Đảo thứ tự mỗi vòng để mức nào cũng có lúc đứng đầu khối.
        for k in 0..LEVELS.len() {
            let i = (k + round) % LEVELS.len();
            r.set_profile_level(LEVELS[i]);
            for _ in 0..args.frames {
                let t = Instant::now();
                r.render(&list, size, 1.0, Color::BLACK, Some(&mut text))
                    .map_err(|e| e.to_string())?;
                wall[i].push(u64::try_from(t.elapsed().as_nanos()).unwrap_or(u64::MAX));
                stats[i].push(r.last_frame_stats());
            }
        }
    }
    let mean = |v: &[u64]| v.iter().sum::<u64>() as f64 / v.len().max(1) as f64;
    let base = Percentiles::of(wall[0].clone()).map_or(0, |p| p.p50);
    let base_mean = mean(&wall[0]);
    println!(
        "| mức | render p50 ms | p95 ms | p99 ms | n | p50 so với Off | trung bình ms | trung bình so với Off |"
    );
    println!("|---|---:|---:|---:|---:|---:|---:|---:|");
    for (i, level) in LEVELS.iter().enumerate() {
        let p = Percentiles::of(wall[i].clone());
        let delta = p.map_or(0.0, |p| {
            (p.p50 as f64 - base as f64) / base.max(1) as f64 * 100.0
        });
        let avg = mean(&wall[i]);
        println!(
            "| {level:?} | {} | {delta:+.2} % | {:.3} | {:+.2} % |",
            row(p),
            avg / 1e6,
            (avg - base_mean) / base_mean.max(1.0) * 100.0
        );
    }
    println!(
        "\n`FrameReport` dưới đây tính riêng từng mức; các mức xen kẽ theo khối nên \"id thiếu\" là id của \
         mức khác, không phải lần thử bị lỡ."
    );
    for (i, level) in LEVELS.iter().enumerate() {
        let last = stats[i].last().copied().unwrap_or_default();
        println!(
            "\n### FrameReport mức {level:?} (khung cuối: {} primitive, {} lượt vẽ, {} pass, {} byte instance, {} byte tải lên)\n",
            last.primitives, last.batches, last.passes, last.instance_bytes, last.bytes_uploaded
        );
        print!("{}", FrameReport::from_stats(&stats[i]));
    }
    Ok(())
}

// --- copy: chi phí chép cả khung -------------------------------------------------------------

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

const BLIT_WGSL: &str = r"
@group(0) @binding(0) var source: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    return textureLoad(source, vec2<i32>(position.xy), 0);
}
";

struct CopyBench {
    device: wgpu::Device,
    queue: wgpu::Queue,
    queries: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    readback: wgpu::Buffer,
    period: f64,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

impl CopyBench {
    fn new(software: bool) -> Result<Option<(Self, String)>, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter =
            match pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                force_fallback_adapter: software,
                ..Default::default()
            })) {
                Ok(adapter) => adapter,
                Err(e) => {
                    println!("SKIPPED: no adapter ({e})");
                    return Ok(None);
                }
            };
        let name = adapter.get_info().name;
        if !adapter.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            println!("SKIPPED-CAPABILITY: {name} has no TIMESTAMP_QUERY");
            return Ok(None);
        }
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_features: wgpu::Features::TIMESTAMP_QUERY,
            ..Default::default()
        }))
        .map_err(|e| e.to_string())?;
        let buffer = |label, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: 16,
                usage,
                mapped_at_creation: false,
            })
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("blit"),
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
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("blit"),
            source: wgpu::ShaderSource::Wgsl(BLIT_WGSL.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("blit"),
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("blit"),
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
                    format: FORMAT,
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
        let bench = Self {
            queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("copy bench"),
                ty: wgpu::QueryType::Timestamp,
                count: 2,
            }),
            resolve: buffer(
                "copy bench resolve",
                wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            ),
            readback: buffer(
                "copy bench readback",
                wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            ),
            period: f64::from(queue.get_timestamp_period()),
            pipeline,
            layout,
            device,
            queue,
        };
        Ok(Some((bench, name)))
    }

    fn texture(&self, size: (u32, u32), usage: wgpu::TextureUsages) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("copy bench"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    /// Một pass rỗng trên `view` ghi một timestamp (đầu hoặc cuối pass) vào chỉ số `index`.
    fn marker(&self, encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, index: u32) {
        let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("marker"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            timestamp_writes: Some(wgpu::RenderPassTimestampWrites {
                query_set: &self.queries,
                beginning_of_pass_write_index: (index == 1).then_some(1),
                end_of_pass_write_index: (index == 0).then_some(0),
            }),
            ..Default::default()
        });
    }

    /// Ghi resolve timestamp vào `encoder` (đã ghi hai timestamp) rồi submit. Không chờ GPU.
    fn submit(&self, mut encoder: wgpu::CommandEncoder) {
        encoder.resolve_query_set(&self.queries, 0..2, &self.resolve, 0);
        encoder.copy_buffer_to_buffer(&self.resolve, 0, &self.readback, 0, 16);
        self.queue.submit([encoder.finish()]);
    }

    /// Chờ GPU xong lần `submit` trước (bench, không phải đường cửa sổ) và trả ns GPU.
    fn wait(&self) -> Result<u64, String> {
        let (sender, receiver) = mpsc::channel();
        self.readback
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |r| {
                let _ = sender.send(r);
            });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| e.to_string())?;
        receiver
            .recv()
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        let ns = {
            let view = self
                .readback
                .slice(..)
                .get_mapped_range()
                .map_err(|e| e.to_string())?;
            let read = |i: usize| {
                let mut b = [0u8; 8];
                b.copy_from_slice(&view[i * 8..i * 8 + 8]);
                u64::from_le_bytes(b)
            };
            (read(1).saturating_sub(read(0)) as f64 * self.period).round() as u64
        };
        self.readback.unmap();
        Ok(ns)
    }

    /// GPU và CPU (ghi lệnh + submit, không tính chờ) của `frames` lần chép `R → T`, theo `path`.
    fn measure(
        &self,
        size: (u32, u32),
        path: &str,
        frames: usize,
    ) -> Result<(Vec<u64>, Vec<u64>), String> {
        use wgpu::TextureUsages as U;
        let source = self.texture(
            size,
            U::RENDER_ATTACHMENT | U::TEXTURE_BINDING | U::COPY_SRC,
        );
        let target = self.texture(size, U::RENDER_ATTACHMENT | U::COPY_DST);
        let target_view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let source_view = source.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("blit"),
            layout: &self.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&source_view),
            }],
        });
        let (mut gpu, mut cpu) = (Vec::new(), Vec::new());
        for i in 0..frames + 10 {
            let started = Instant::now();
            let mut encoder = self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            if path == "copy" {
                self.marker(&mut encoder, &target_view, 0);
                encoder.copy_texture_to_texture(
                    source.as_image_copy(),
                    target.as_image_copy(),
                    wgpu::Extent3d {
                        width: size.0,
                        height: size.1,
                        depth_or_array_layers: 1,
                    },
                );
                self.marker(&mut encoder, &target_view, 1);
            } else {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("blit"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &target_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    timestamp_writes: Some(wgpu::RenderPassTimestampWrites {
                        query_set: &self.queries,
                        beginning_of_pass_write_index: Some(0),
                        end_of_pass_write_index: Some(1),
                    }),
                    ..Default::default()
                });
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &bind_group, &[]);
                pass.draw(0..3, 0..1);
            }
            // CPU = tạo encoder + ghi lệnh + resolve timestamp + `queue.submit`, đo TRƯỚC khi chờ GPU. Đường D
            // (`encode_ns + upload_ns`) thì kết thúc trước lần submit resolve của chính nó: xem ghi chú in cuối.
            self.submit(encoder);
            let recorded = u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX);
            let ns = self.wait()?;
            if i >= 10 {
                gpu.push(ns);
                cpu.push(recorded);
            }
        }
        Ok((gpu, cpu))
    }
}

fn run_copy(args: &Args) -> Result<(), String> {
    let Some((bench, name)) = CopyBench::new(args.software)? else {
        return Ok(());
    };
    let frames = args.frames * args.rounds;
    println!("## copy: chép cả khung, {frames} khung mỗi ô, adapter {name}\n");
    println!(
        "| độ phân giải | đường | GPU p50 ms | GPU p95 ms | GPU p99 ms | n | CPU ghi lệnh p50 ms | CPU p95 ms | CPU p99 ms | n |"
    );
    println!("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|");
    for size in [(1920u32, 1080u32), (3840, 2160)] {
        // Đường D: vẽ lưới terminal phủ cả khung bằng engine, thời gian GPU từ `FrameStats::gpu`.
        if let Some(mut r) = renderer(args.software, ProfileLevel::GpuTimings)? {
            let mut text = text_system()?;
            let cell = text.measure("M", &style());
            let rows = (size.1 as f32 / cell.height).ceil() as usize;
            let cols = (size.0 as f32 / cell.width).ceil() as usize;
            let (list, _) = grid(&mut text, rows, cols, 0);
            let target = Size::new(size.0 as f32, size.1 as f32);
            let (mut gpu, mut cpu) = (Vec::new(), Vec::new());
            for i in 0..frames + 10 {
                r.render(&list, target, 1.0, Color::BLACK, Some(&mut text))
                    .map_err(|e| e.to_string())?;
                let s = r.last_frame_stats();
                if i >= 10 {
                    gpu.extend(s.gpu.map(|g| g.ns));
                    cpu.extend(s.encode_ns.zip(s.upload_ns).map(|(e, u)| e + u));
                }
            }
            println!(
                "| {}x{} | D (vẽ lưới {}x{}, encode+upload) | {} | {} |",
                size.0,
                size.1,
                rows,
                cols,
                row(Percentiles::of(gpu)),
                row(Percentiles::of(cpu))
            );
        }
        for path in ["copy", "blit"] {
            let (gpu, cpu) = bench.measure(size, path, frames)?;
            let label = if path == "copy" {
                "chép copy_texture_to_texture"
            } else {
                "chép bằng pass blit 1:1"
            };
            println!(
                "| {}x{} | {label} | {} | {} |",
                size.0,
                size.1,
                row(Percentiles::of(gpu)),
                row(Percentiles::of(cpu))
            );
        }
    }
    println!(
        "\nGhi chú: `copy` đo giữa hai pass đánh dấu rỗng trên đích (gồm chi phí hai pass rỗng); `blit` là \
         thời gian của chính pass blit. F ≈ D + chép.\n\
         Phạm vi CPU KHÔNG như nhau: D = `encode_ns + upload_ns` của engine (dựng instance, ghi atlas, tạo buffer, \
         ghi lệnh vẽ và `queue.submit` của lệnh vẽ; KHÔNG gồm encoder và submit resolve timestamp, chạy sau \
         đó); hai đường chép = tạo encoder, ghi lệnh, resolve timestamp và `queue.submit` (gồm resolve). \
         Vì vậy CPU của đường chép bị tính CAO hơn một phần resolve so với D (chưa đo phần đó), còn D có thêm \
         việc dựng instance mà đường chép không có; chỉ so bậc độ lớn, không so sát từng chữ số."
    );
    Ok(())
}

// --- gradient: số đo gradient (WP-GRAD mục 5) ----------------------------------------------

/// Khung khởi động (pipeline gradient tạo lười ở khung đầu có gradient) và khung đo mỗi cảnh.
const GRADIENT_WARMUP: usize = 5;
const GRADIENT_FRAMES: usize = 200;
/// Số khung không đo tối đa vẽ thêm sau 200 khung đo để thu mẫu GPU về trễ.
const GRADIENT_DRAIN: usize = 8;
/// Lưới của cảnh 1.000 hình.
const GRID_COLS: usize = 40;
const GRID_ROWS: usize = 25;

/// 8 stop, màu theo `seed` (mỗi lời gọi một bảng stop riêng).
fn eight_stops(seed: usize) -> Vec<GradientStop> {
    (0..8)
        .map(|i| {
            let f = i as f32 / 7.0;
            let g = ((seed * 37 + i * 11) % 17) as f32 / 16.0;
            GradientStop::new(f, Color::new(f, g, 1.0 - f, 1.0))
        })
        .collect()
}

fn linear(
    from: Point,
    to: Point,
    stops: Vec<GradientStop>,
    spread: Spread,
) -> Result<Paint, String> {
    LinearGradient::new(from, to, stops, spread)
        .map(Paint::Linear)
        .map_err(|e| e.to_string())
}

/// Một hình phủ cả đích `size`: `solid`, `linear2`, `linear8` hay `radial8`.
fn full_screen(size: Size, kind: &str) -> Result<DisplayList, String> {
    let shape = RectPrimitive::new(
        Rect::new(Point::new(0.0, 0.0), size),
        Color::rgb(0.2, 0.3, 0.4),
    );
    let corner = Point::new(size.width, size.height);
    let shape = match kind {
        "solid" => shape,
        "linear2" => shape.with_paint(linear(
            Point::new(0.0, 0.0),
            corner,
            vec![
                GradientStop::new(0.0, Color::rgb(1.0, 0.0, 0.0)),
                GradientStop::new(1.0, Color::rgb(0.0, 0.0, 1.0)),
            ],
            Spread::Clamp,
        )?),
        "linear8" => shape.with_paint(linear(
            Point::new(0.0, 0.0),
            Point::new(size.width * 0.4, size.height * 0.4),
            eight_stops(0),
            Spread::Reflect,
        )?),
        _ => shape.with_paint(Paint::Radial(
            RadialGradient::new(
                Point::new(size.width * 0.5, size.height * 0.5),
                size.height * 0.3,
                eight_stops(1),
                Spread::Repeat,
            )
            .map_err(|e| e.to_string())?,
        )),
    };
    let mut list = DisplayList::new();
    list.push_rect(shape);
    Ok(list)
}

/// 1.000 hình (lưới 40 × 25 phủ đích, khe 2 dp, vẽ theo hàng): `solid` (toàn màu đặc), `gradient` (toàn
/// gradient 8 stop, mỗi hình một bảng stop) hay `mixed` (bàn cờ theo `(cột + hàng) % 2`: trong một hàng hai
/// hình liền nhau khác loại; số cột chẵn nên ô cuối hàng và ô đầu hàng kế CÙNG loại, 24 chỗ nối như vậy, nên
/// thứ tự vẽ có 975 lần đổi loại, tức 976 lượt vẽ, chứ không phải 1.000).
fn shape_grid(size: Size, pattern: &str) -> Result<DisplayList, String> {
    let (w, h) = (
        size.width / GRID_COLS as f32,
        size.height / GRID_ROWS as f32,
    );
    let mut list = DisplayList::new();
    for i in 0..GRID_COLS * GRID_ROWS {
        let (col, row) = (i % GRID_COLS, i / GRID_COLS);
        let origin = Point::new(col as f32 * w, row as f32 * h);
        let shape = RectPrimitive::new(
            Rect::new(origin, Size::new(w - 2.0, h - 2.0)),
            Color::rgb(0.2, 0.3, 0.4),
        );
        let painted = match pattern {
            "solid" => false,
            "gradient" => true,
            _ => (col + row) % 2 == 0,
        };
        list.push_rect(if painted {
            shape.with_paint(linear(
                origin,
                Point::new(origin.x + w, origin.y + h),
                eight_stops(i),
                Spread::Clamp,
            )?)
        } else {
            shape
        });
    }
    Ok(list)
}

/// Số đo của một cảnh (chế độ `gradient`, `shadow`).
struct SceneMeasure {
    /// `FrameStats` của khung đo cuối (lượt vẽ, byte instance, số bóng).
    last: FrameStats,
    /// Số khung đo có lùi (`effects_skipped > 0`).
    fallback_frames: usize,
    /// Thời gian GPU (ns) của các khung đo, ghép theo `GpuSample::attempt_id`.
    gpu: Vec<u64>,
    /// `encode_ns + upload_ns` của các khung đo.
    cpu: Vec<u64>,
    /// Số mẫu GPU của khung khởi động bị loại.
    warmup_excluded: usize,
    /// Số khung không đo vẽ thêm để thu mẫu trễ.
    drained: usize,
}

impl SceneMeasure {
    /// Thêm cảnh báo nếu có khung lùi hay thiếu mẫu GPU.
    fn warn(&self, name: &str, (w, h): (f32, f32), warnings: &mut Vec<String>) {
        if self.fallback_frames > 0 {
            warnings.push(format!(
                "CẢNH BÁO: {name} {w}x{h}: {}/{GRADIENT_FRAMES} khung đo có lùi \
                 (effects_skipped > 0)",
                self.fallback_frames
            ));
        }
        if self.gpu.len() < GRADIENT_FRAMES {
            warnings.push(format!(
                "CẢNH BÁO: {name} {w}x{h}: chỉ {}/{GRADIENT_FRAMES} khung đo có mẫu GPU",
                self.gpu.len()
            ));
        }
    }
}

/// `GRADIENT_WARMUP` khung khởi động rồi `GRADIENT_FRAMES` khung đo của `list` trên đích `size` (scale 1).
fn measure_scene(
    r: &mut OffscreenRenderer,
    list: &DisplayList,
    size: Size,
    clear: Color,
) -> Result<SceneMeasure, String> {
    let mut samples: Vec<GpuSample> = Vec::new();
    for _ in 0..GRADIENT_WARMUP {
        r.render(list, size, 1.0, clear, None)
            .map_err(|e| e.to_string())?;
        samples.extend(r.last_frame_stats().gpu);
    }
    let mut cpu = Vec::new();
    let mut first = None;
    let mut last = FrameStats::default();
    let mut fallback_frames = 0usize;
    for _ in 0..GRADIENT_FRAMES {
        r.render(list, size, 1.0, clear, None)
            .map_err(|e| e.to_string())?;
        last = r.last_frame_stats();
        first.get_or_insert(last.frame_attempt_id);
        fallback_frames += usize::from(last.effects_skipped > 0);
        samples.extend(last.gpu);
        cpu.extend(last.encode_ns.zip(last.upload_ns).map(|(e, u)| e + u));
    }
    // Cửa sổ đo: id lần thử của 200 khung đo (mỗi `render` một lần thử, id liên tiếp).
    let window = first.unwrap_or(0)..=last.frame_attempt_id;
    // Mẫu về trễ: vẽ thêm (không đo) tới khi có mẫu của khung đo cuối hoặc của lần thử sau nó (mẫu
    // cuối đã về hoặc đã bị thay, `gpu_samples_dropped`), tối đa `GRADIENT_DRAIN` khung.
    let mut drained = 0;
    while drained < GRADIENT_DRAIN && !samples.iter().any(|s| s.attempt_id >= *window.end()) {
        r.render(list, size, 1.0, clear, None)
            .map_err(|e| e.to_string())?;
        samples.extend(r.last_frame_stats().gpu);
        drained += 1;
    }
    let gpu = samples
        .iter()
        .filter(|s| window.contains(&s.attempt_id))
        .map(|s| s.ns)
        .collect();
    let warmup_excluded = samples
        .iter()
        .filter(|s| s.attempt_id < *window.start())
        .count();
    Ok(SceneMeasure {
        last,
        fallback_frames,
        gpu,
        cpu,
        warmup_excluded,
        drained,
    })
}

fn run_gradient(args: &Args) -> Result<(), String> {
    let Some(mut r) = renderer(args.software, ProfileLevel::GpuTimings)? else {
        return Ok(());
    };
    println!(
        "## gradient: {GRADIENT_FRAMES} khung đo sau {GRADIENT_WARMUP} khung khởi động mỗi cảnh, mức \
         GpuTimings, adapter {}\n",
        r.adapter_name()
    );
    println!(
        "| cảnh | đích | lượt vẽ | byte instance | khung lùi | GPU p50 ms | GPU p95 ms | GPU p99 ms | n | CPU p50 \
         ms | CPU p95 ms | CPU p99 ms | n |"
    );
    println!("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    let mut warnings = Vec::new();
    let (mut warmup_excluded, mut drain_frames) = (0usize, 0usize);
    for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0)] {
        let size = Size::new(w, h);
        let scenes = [
            ("1 hình màu đặc", full_screen(size, "solid")?),
            (
                "1 gradient tuyến tính 2 stop",
                full_screen(size, "linear2")?,
            ),
            (
                "1 gradient tuyến tính 8 stop",
                full_screen(size, "linear8")?,
            ),
            ("1 gradient xuyên tâm 8 stop", full_screen(size, "radial8")?),
            ("1.000 hình màu đặc", shape_grid(size, "solid")?),
            ("1.000 hình gradient 8 stop", shape_grid(size, "gradient")?),
            (
                "1.000 hình bàn cờ màu đặc/gradient",
                shape_grid(size, "mixed")?,
            ),
        ];
        for (name, list) in &scenes {
            let m = measure_scene(&mut r, list, size, Color::BLACK)?;
            warmup_excluded += m.warmup_excluded;
            drain_frames += m.drained;
            m.warn(name, (w, h), &mut warnings);
            println!(
                "| {name} | {w}x{h} | {} | {} | {} | {} | {} |",
                m.last.batches,
                m.last.instance_bytes,
                m.fallback_frames,
                row(Percentiles::of(m.gpu)),
                row(Percentiles::of(m.cpu))
            );
        }
    }
    println!(
        "\nGPU: timestamp của khung (`FrameStats::gpu`), ghép với khung nguồn theo `GpuSample::attempt_id`: chỉ \
         mẫu của {GRADIENT_FRAMES} khung đo được tính; {warmup_excluded} mẫu của khung khởi động bị loại; vẽ \
         thêm {drain_frames} khung không đo (mọi cảnh cộng lại) để thu mẫu trễ. `khung lùi`: số khung đo có \
         `effects_skipped > 0` (cảnh bình thường: 0). CPU: `encode_ns + upload_ns` (dựng instance, buffer \
         paint, ghi lệnh, submit) của từng khung đo. Số trên adapter phần mềm (llvmpipe/lavapipe, WARP) KHÔNG \
         phải số ms của GPU thật; ngân sách gradient chỉ nghiệm thu trên GPU thật."
    );
    if warnings.is_empty() {
        println!("Không cảnh nào có khung lùi hay thiếu mẫu GPU.");
    }
    for warning in &warnings {
        println!("{warning}");
    }
    Ok(())
}

// --- shadow: số đo bóng (WP-SHADOW mục 5) -----------------------------------------------------

/// Cạnh thẻ (dp) và lưới thẻ của cảnh 100 thẻ.
const CARD: Size = Size::new(300.0, 200.0);
const CARD_GRID: usize = 10;
/// σ (dp) của mọi bóng trong chế độ `shadow`.
const SHADOW_SIGMA_DP: f32 = 16.0;

/// 100 thẻ 300 × 200 dp bo góc 12 dp (lưới 10 × 10 trải đều trên đích, chồng nhau), mỗi thẻ mang `outer`
/// và/hoặc `inner` nếu có.
fn cards(size: Size, outer: Option<BoxShadow>, inner: Option<BoxShadow>) -> DisplayList {
    let step = |total: f32, card: f32| (total - card) / (CARD_GRID - 1) as f32;
    let (sx, sy) = (step(size.width, CARD.width), step(size.height, CARD.height));
    let mut list = DisplayList::new();
    for i in 0..CARD_GRID * CARD_GRID {
        let (col, row) = ((i % CARD_GRID) as f32, (i / CARD_GRID) as f32);
        let mut card = RectPrimitive::new(
            Rect::new(Point::new(col * sx, row * sy), CARD),
            Color::rgb(0.98, 0.98, 0.99),
        )
        .rounded(12.0);
        if let Some(s) = outer {
            card = card.with_shadow(s);
        }
        if let Some(s) = inner {
            card = card.with_inner_shadow(s);
        }
        list.push_rect(card);
    }
    list
}

/// Một bóng phủ cả đích: `inner` (hình bằng đích, bóng trong) hoặc `outer` (hình trong suốt bằng đích đặt
/// ngoài đích, offset kéo hình bóng phủ đúng đích: mọi pixel tính mặt nạ mờ, không pixel nào thoát sớm vì
/// nằm trong hình). Bo góc 16 dp, σ `SHADOW_SIGMA_DP`.
fn full_screen_shadow(size: Size, kind: &str) -> DisplayList {
    let color = Color::new(0.0, 0.0, 0.0, 0.4);
    let mut list = DisplayList::new();
    let shape = if kind == "inner" {
        RectPrimitive::new(Rect::new(Point::new(0.0, 0.0), size), Color::WHITE)
            .rounded(16.0)
            .with_inner_shadow(BoxShadow::new(Point::new(0.0, 0.0), SHADOW_SIGMA_DP, color))
    } else {
        let away = size.width + 64.0;
        RectPrimitive::new(
            Rect::new(Point::new(-away, 0.0), size),
            Color::new(0.0, 0.0, 0.0, 0.0),
        )
        .rounded(16.0)
        .with_shadow(BoxShadow::new(
            Point::new(away, 0.0),
            SHADOW_SIGMA_DP,
            color,
        ))
    };
    list.push_rect(shape);
    list
}

fn run_shadow(args: &Args) -> Result<(), String> {
    let Some(mut r) = renderer(args.software, ProfileLevel::GpuTimings)? else {
        return Ok(());
    };
    println!(
        "## shadow: {GRADIENT_FRAMES} khung đo sau {GRADIENT_WARMUP} khung khởi động mỗi cảnh, mức \
         GpuTimings, scale 1, adapter {}\n",
        r.adapter_name()
    );
    println!(
        "| cảnh | đích | lượt vẽ | bóng/khung | byte instance | khung lùi | GPU p50 ms | GPU p95 ms | GPU p99 ms | n \
         | CPU p50 ms | CPU p95 ms | CPU p99 ms | n |"
    );
    println!("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    let outer = BoxShadow::new(
        Point::new(0.0, 4.0),
        SHADOW_SIGMA_DP,
        Color::new(0.0, 0.0, 0.0, 0.3),
    );
    let inner = BoxShadow::new(
        Point::new(0.0, 2.0),
        SHADOW_SIGMA_DP,
        Color::new(0.0, 0.0, 0.0, 0.25),
    );
    let clear = Color::rgb(0.93, 0.94, 0.95);
    let mut warnings = Vec::new();
    let (mut warmup_excluded, mut drain_frames) = (0usize, 0usize);
    for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0)] {
        let size = Size::new(w, h);
        let scenes = [
            ("100 thẻ không bóng", cards(size, None, None)),
            ("100 thẻ bóng ngoài σ 16 dp", cards(size, Some(outer), None)),
            ("100 thẻ bóng trong σ 16 dp", cards(size, None, Some(inner))),
            (
                "100 thẻ bóng ngoài + trong σ 16 dp",
                cards(size, Some(outer), Some(inner)),
            ),
            (
                "1 bóng ngoài toàn màn hình σ 16 dp",
                full_screen_shadow(size, "outer"),
            ),
            (
                "1 bóng trong toàn màn hình σ 16 dp",
                full_screen_shadow(size, "inner"),
            ),
        ];
        for (name, list) in &scenes {
            let m = measure_scene(&mut r, list, size, clear)?;
            warmup_excluded += m.warmup_excluded;
            drain_frames += m.drained;
            m.warn(name, (w, h), &mut warnings);
            println!(
                "| {name} | {w}x{h} | {} | {} | {} | {} | {} | {} |",
                m.last.batches,
                m.last.shadows,
                m.last.instance_bytes,
                m.fallback_frames,
                row(Percentiles::of(m.gpu)),
                row(Percentiles::of(m.cpu))
            );
        }
    }
    println!(
        "\nGPU: timestamp của khung (`FrameStats::gpu`), ghép với khung nguồn theo `GpuSample::attempt_id` như \
         chế độ `gradient`: chỉ mẫu của {GRADIENT_FRAMES} khung đo được tính; {warmup_excluded} mẫu của khung \
         khởi động bị loại; vẽ thêm {drain_frames} khung không đo (mọi cảnh cộng lại) để thu mẫu trễ. \
         `bóng/khung`: `FrameStats::shadows` của khung đo cuối. `khung lùi`: số khung đo có `effects_skipped > 0`. \
         CPU: `encode_ns + upload_ns` của từng khung đo. Số trên adapter phần mềm (llvmpipe/lavapipe, WARP) \
         KHÔNG phải số ms của GPU thật; ngân sách bóng (100 thẻ <= 0,3/0,5 ms, 1 bóng toàn màn hình <= \
         0,1/0,15 ms ở 1080p/1440p) chỉ nghiệm thu trên GPU thật."
    );
    if warnings.is_empty() {
        println!("Không cảnh nào có khung lùi hay thiếu mẫu GPU.");
    }
    for warning in &warnings {
        println!("{warning}");
    }
    Ok(())
}

// --- viewports: khung UI có M viewport (WP-RT1 3.6) -------------------------------------------

/// Số viewport của các cảnh `viewports` (WP-RT1 3.6).
const VIEWPORT_COUNTS: [usize; 3] = [0, 4, 15];
/// Đích của các cảnh `viewports` (dp, scale 1).
const VIEWPORT_TARGET: Size = Size::new(1280.0, 720.0);

/// Cảnh UI: 400 hình nền (lưới 20 × 20) và `m` viewport 200 × 120 dp (5 cột), mỗi viewport có màu xoá riêng và 30
/// hình bên trong.
fn viewport_scene(m: usize) -> DisplayList {
    let mut list = DisplayList::new();
    for i in 0..400 {
        let (col, row) = ((i % 20) as f32, (i / 20) as f32);
        list.push_rect(RectPrimitive::new(
            Rect::new(Point::new(col * 64.0, row * 36.0), Size::new(60.0, 32.0)),
            Color::rgb(0.2 + 0.03 * col, 0.25, 0.3 + 0.02 * row),
        ));
    }
    for k in 0..m {
        let (col, row) = ((k % 5) as f32, (k / 5) as f32);
        let mut content = DisplayList::new();
        for j in 0..30 {
            let (x, y) = ((j % 6) as f32, (j / 6) as f32);
            content.push_rect(RectPrimitive::new(
                Rect::new(
                    Point::new(4.0 + x * 32.0, 4.0 + y * 22.0),
                    Size::new(28.0, 18.0),
                ),
                Color::rgb(0.9, 0.5 + 0.08 * x, 0.2 + 0.1 * y),
            ));
        }
        list.push_viewport(ViewportPrimitive::new(
            Rect::new(
                Point::new(20.0 + col * 250.0, 20.0 + row * 160.0),
                Size::new(200.0, 120.0),
            ),
            Color::rgb(0.1, 0.1, 0.15),
            content,
        ));
    }
    list
}

fn run_viewports(args: &Args) -> Result<(), String> {
    let Some(mut r) = renderer(args.software, ProfileLevel::Timings)? else {
        return Ok(());
    };
    let scenes: Vec<(usize, DisplayList)> = VIEWPORT_COUNTS
        .iter()
        .map(|&m| (m, viewport_scene(m)))
        .collect();
    let clear = Color::rgb(0.95, 0.95, 0.95);
    println!(
        "## viewports: cảnh UI {}x{} (400 hình) cộng M viewport 200x120 (30 hình mỗi cái), mức Timings, {} khung \
         x {} vòng mỗi cảnh, adapter {}\n",
        VIEWPORT_TARGET.width,
        VIEWPORT_TARGET.height,
        args.frames,
        args.rounds,
        r.adapter_name()
    );
    // Khởi động: pipeline/driver ấm, texture viewport đã có trong pool.
    for (_, list) in &scenes {
        for _ in 0..args.frames {
            r.render(list, VIEWPORT_TARGET, 1.0, clear, None)
                .map_err(|e| e.to_string())?;
        }
    }
    let n = scenes.len();
    let mut wall: Vec<Vec<u64>> = vec![Vec::new(); n];
    let mut encode: Vec<Vec<u64>> = vec![Vec::new(); n];
    let mut last = vec![FrameStats::default(); n];
    for round in 0..args.rounds {
        // Xoay thứ tự cảnh mỗi vòng như chế độ `overhead`.
        for k in 0..n {
            let i = (k + round) % n;
            for _ in 0..args.frames {
                let t = Instant::now();
                r.render(&scenes[i].1, VIEWPORT_TARGET, 1.0, clear, None)
                    .map_err(|e| e.to_string())?;
                wall[i].push(u64::try_from(t.elapsed().as_nanos()).unwrap_or(u64::MAX));
                let stats = r.last_frame_stats();
                encode[i].extend(stats.encode_ns);
                last[i] = stats;
            }
        }
    }
    println!(
        "| viewports | render p50 ms | p95 ms | p99 ms | n | encode p50 ms | encode p95 ms | encode p99 ms | n |"
    );
    println!("|---|---:|---:|---:|---:|---:|---:|---:|---:|");
    for (i, (m, _)) in scenes.iter().enumerate() {
        println!(
            "| M={m} | {} | {} |",
            row(Percentiles::of(wall[i].clone())),
            row(Percentiles::of(encode[i].clone()))
        );
    }
    println!();
    for (i, (m, _)) in scenes.iter().enumerate() {
        let s = last[i];
        println!(
            "### viewports M={m} (khung cuối: {} primitive, {} lượt vẽ, {} pass, {} byte instance)",
            s.primitives, s.batches, s.passes, s.instance_bytes
        );
    }
    let Some(mut g) = renderer(args.software, ProfileLevel::GpuTimings)? else {
        return Ok(());
    };
    println!(
        "\n## viewports, mức GpuTimings: {GRADIENT_FRAMES} khung đo sau {GRADIENT_WARMUP} khung khởi động mỗi \
         cảnh\n"
    );
    println!(
        "| viewports | pass | GPU p50 ms | GPU p95 ms | GPU p99 ms | n | CPU p50 ms | CPU p95 ms | CPU p99 ms | n |"
    );
    println!("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    let mut warnings = Vec::new();
    for (m, list) in &scenes {
        let measured = measure_scene(&mut g, list, VIEWPORT_TARGET, clear)?;
        measured.warn(
            &format!("M={m}"),
            (VIEWPORT_TARGET.width, VIEWPORT_TARGET.height),
            &mut warnings,
        );
        println!(
            "| M={m} | {} | {} | {} |",
            measured.last.passes,
            row(Percentiles::of(measured.gpu)),
            row(Percentiles::of(measured.cpu))
        );
    }
    println!(
        "\nRender: đồng hồ tường của mỗi `render` (gồm chờ đọc ảnh về). GPU: timestamp của khung, ghép theo \
         `GpuSample::attempt_id`; CPU: `encode_ns + upload_ns`. Số trên adapter phần mềm (llvmpipe/lavapipe, WARP) \
         KHÔNG phải số ms của GPU thật; ngân sách chỉ nghiệm thu trên GPU thật."
    );
    for warning in &warnings {
        println!("{warning}");
    }
    Ok(())
}

// --- window: FrameReport trên cửa sổ thật -----------------------------------------------------

struct WindowProbe {
    text: TextSystem,
    rows: usize,
    cols: usize,
    level: ProfileLevel,
    started: Option<Instant>,
    duration: Duration,
    /// Hẹn giờ kết thúc phép đo. Độc lập với redraw: cửa sổ bị che hoặc thu nhỏ thì engine ngừng vẽ
    /// liên tục (`wants_continuous_frame` trả `false`), nhưng hẹn giờ vẫn tới hạn và gọi `exit`.
    deadline: Option<TimerId>,
    /// Lỗi đặt hẹn giờ, để `run_window` báo thay vì treo.
    timer_error: Arc<Mutex<Option<String>>>,
    /// Số khung app đã vẽ (`RedrawRequested` đã xử lý): ít hơn nhiều so với thời gian nghĩa là cửa sổ
    /// bị che hoặc thu nhỏ một phần phép đo.
    drawn: Arc<Mutex<usize>>,
    frame: usize,
    stats: Arc<Mutex<Vec<FrameStats>>>,
}

impl App for WindowProbe {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        self.stats.lock().unwrap().push(ctx.frame_stats());
        match event {
            PlatformEvent::Resized { .. } if self.started.is_none() => {
                self.started = Some(Instant::now());
                match ctx.set_timer_after(self.duration) {
                    Ok(id) => self.deadline = Some(id),
                    Err(e) => {
                        *self.timer_error.lock().unwrap() = Some(e.to_string());
                        ctx.exit();
                        return;
                    }
                }
                ctx.set_profile_level(self.level);
                ctx.set_redraw_mode(RedrawMode::Continuous);
                ctx.request_redraw();
            }
            PlatformEvent::CloseRequested => ctx.exit(),
            PlatformEvent::Timer(id) if Some(id) == self.deadline => ctx.exit(),
            PlatformEvent::RedrawRequested => {
                // Dự phòng: hẹn giờ là đường thoát chính, nhưng hết hạn thì không vẽ thêm.
                if self.started.is_some_and(|s| s.elapsed() >= self.duration) {
                    ctx.exit();
                    return;
                }
                self.frame += 1;
                *self.drawn.lock().unwrap() = self.frame;
                let (list, _) = grid(&mut self.text, self.rows, self.cols, self.frame);
                ctx.draw(list);
            }
            _ => {}
        }
    }
}

fn run_window(args: &Args) -> Result<(), String> {
    let stats = Arc::new(Mutex::new(Vec::new()));
    let timer_error = Arc::new(Mutex::new(None));
    let drawn = Arc::new(Mutex::new(0));
    let mut text = text_system()?;
    let (_, size) = grid(&mut text, args.rows, args.cols, 0);
    let probe = WindowProbe {
        text,
        rows: args.rows,
        cols: args.cols,
        level: args.level,
        started: None,
        duration: Duration::from_secs(args.seconds),
        deadline: None,
        timer_error: timer_error.clone(),
        drawn: drawn.clone(),
        frame: 0,
        stats: stats.clone(),
    };
    let began = Instant::now();
    platform::run(WindowConfig::new("frame_report", size), probe).map_err(|e| e.to_string())?;
    let wall = began.elapsed();
    if let Some(e) = timer_error.lock().unwrap().take() {
        return Err(format!("không đặt được hẹn giờ kết thúc phép đo: {e}"));
    }
    let stats = stats.lock().unwrap();
    println!(
        "## window: lưới {}x{}, {} s, mức {:?}\n",
        args.rows, args.cols, args.seconds, args.level
    );
    println!(
        "thời gian tường {:.1} s (đặt {} s), app vẽ {} khung. Ít khung so với {} s nghĩa là cửa sổ bị che \
         hoặc thu nhỏ: số đo đó không đại diện, chạy lại với cửa sổ hiện ở trên cùng.\n",
        wall.as_secs_f64(),
        args.seconds,
        drawn.lock().unwrap(),
        args.seconds
    );
    print!("{}", FrameReport::from_stats(&stats));
    Ok(())
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("lỗi: {e}");
            return ExitCode::from(2);
        }
    };
    let result = match args.command.as_str() {
        "overhead" => run_overhead(&args),
        "copy" => run_copy(&args),
        "window" => run_window(&args),
        "gradient" => run_gradient(&args),
        "shadow" => run_shadow(&args),
        "viewports" => run_viewports(&args),
        other => Err(format!(
            "chế độ lạ: {other} (overhead|copy|window|gradient|shadow|viewports)"
        )),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("lỗi: {e}");
            ExitCode::FAILURE
        }
    }
}
