//! Thí nghiệm H6: vì sao vẽ liên tục chỉ ~32 FPS? Không dùng `platform`/`render` của engine;
//! mở cửa sổ winit + surface wgpu riêng và đổi từng biến một.
//!
//! `cargo run --release --example present_probe -- [--present fifo|mailbox|immediate|autovsync|autonovsync]
//!   [--loop chain|poll] [--latency N] [--seconds S] [--hidden-work-ms M]`
//!
//! `chain`: `request_redraw` ngay trong `RedrawRequested` (cách engine đang làm).
//! `poll`: `ControlFlow::Poll` và `request_redraw` trong `about_to_wait`.
//! In: số khung, FPS, khoảng cách giữa các khung (p50/p95/p99/max) và thời gian chặn trong
//! `get_current_texture` và `present`. Số đo chỉ đúng cho máy và phiên hiển thị hiện tại.

use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

#[derive(Clone, Copy, PartialEq)]
enum LoopKind {
    Chain,
    Poll,
}

struct Options {
    present_mode: wgpu::PresentMode,
    loop_kind: LoopKind,
    latency: u32,
    seconds: f64,
    work: Duration,
}

struct Gfx {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
}

struct Probe {
    options: Options,
    gfx: Option<Gfx>,
    started: Instant,
    last_frame: Option<Instant>,
    intervals: Vec<Duration>,
    acquire: Vec<Duration>,
    present: Vec<Duration>,
    frames: u32,
    failed: Option<String>,
}

fn percentile(sorted: &[Duration], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let index = ((sorted.len() as f64 * p).ceil() as usize).clamp(1, sorted.len()) - 1;
    sorted[index].as_secs_f64() * 1000.0
}

fn summary(label: &str, samples: &[Duration]) {
    let mut sorted = samples.to_vec();
    sorted.sort();
    println!(
        "{label:<22} p50 {:>7.2} ms  p95 {:>7.2} ms  p99 {:>7.2} ms  max {:>7.2} ms",
        percentile(&sorted, 0.50),
        percentile(&sorted, 0.95),
        percentile(&sorted, 0.99),
        percentile(&sorted, 1.0),
    );
}

impl Probe {
    fn create(&self, event_loop: &ActiveEventLoop) -> Result<Gfx, String> {
        let window = Arc::new(
            event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title("present_probe")
                        .with_inner_size(LogicalSize::new(400.0, 300.0)),
                )
                .map_err(|e| e.to_string())?,
        );
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance
            .create_surface(window.clone())
            .map_err(|e| e.to_string())?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .map_err(|e| e.to_string())?;
        let info = adapter.get_info();
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
            .map_err(|e| e.to_string())?;
        let caps = surface.get_capabilities(&adapter);
        println!(
            "adapter: {} ({:?}, {:?}); present modes hỗ trợ: {:?}",
            info.name, info.backend, info.device_type, caps.present_modes
        );
        if !caps.present_modes.contains(&self.options.present_mode)
            && !matches!(
                self.options.present_mode,
                wgpu::PresentMode::AutoVsync | wgpu::PresentMode::AutoNoVsync
            )
        {
            return Err(format!(
                "present mode {:?} không được hỗ trợ",
                self.options.present_mode
            ));
        }
        let size = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: caps.formats[0],
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: self.options.present_mode,
            desired_maximum_frame_latency: self.options.latency,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&device, &config);
        Ok(Gfx {
            window,
            surface,
            device,
            queue,
        })
    }

    fn draw(&mut self) {
        let Some(gfx) = self.gfx.as_ref() else {
            return;
        };
        let t0 = Instant::now();
        let frame = match gfx.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f)
            | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            other => {
                self.failed = Some(format!("get_current_texture: {other:?}"));
                return;
            }
        };
        let t1 = Instant::now();
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = gfx.device.create_command_encoder(&Default::default());
        let shade = (self.frames % 120) as f64 / 120.0;
        drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: shade,
                        g: 0.3,
                        b: 0.5,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        }));
        gfx.queue.submit([encoder.finish()]);
        if !self.options.work.is_zero() {
            let busy = Instant::now();
            while busy.elapsed() < self.options.work {
                std::hint::spin_loop();
            }
        }
        let t2 = Instant::now();
        gfx.queue.present(frame);
        let t3 = Instant::now();

        if let Some(last) = self.last_frame {
            self.intervals.push(t0 - last);
        }
        self.last_frame = Some(t0);
        self.acquire.push(t1 - t0);
        self.present.push(t3 - t2);
        self.frames += 1;
    }

    fn finish(&self, event_loop: &ActiveEventLoop) {
        let elapsed = self.started.elapsed().as_secs_f64();
        println!(
            "khung: {} trong {:.2} s = {:.1} FPS",
            self.frames,
            elapsed,
            f64::from(self.frames) / elapsed
        );
        summary("khoảng giữa các khung", &self.intervals);
        summary("get_current_texture", &self.acquire);
        summary("present", &self.present);
        event_loop.exit();
    }
}

impl ApplicationHandler for Probe {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gfx.is_some() {
            return;
        }
        match self.create(event_loop) {
            Ok(gfx) => {
                gfx.window.request_redraw();
                self.gfx = Some(gfx);
                self.started = Instant::now();
            }
            Err(e) => {
                eprintln!("LỖI: {e}");
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => {
                self.draw();
                if let Some(reason) = self.failed.take() {
                    eprintln!("LỖI: {reason}");
                    event_loop.exit();
                } else if self.started.elapsed().as_secs_f64() >= self.options.seconds {
                    self.finish(event_loop);
                } else if self.options.loop_kind == LoopKind::Chain
                    && let Some(gfx) = &self.gfx
                {
                    gfx.window.request_redraw();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if self.options.loop_kind == LoopKind::Poll
            && let Some(gfx) = &self.gfx
        {
            gfx.window.request_redraw();
        }
    }
}

fn parse() -> Result<Options, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .map(String::as_str)
    };
    let present_mode = match value("--present").unwrap_or("fifo") {
        "fifo" => wgpu::PresentMode::Fifo,
        "mailbox" => wgpu::PresentMode::Mailbox,
        "immediate" => wgpu::PresentMode::Immediate,
        "autovsync" => wgpu::PresentMode::AutoVsync,
        "autonovsync" => wgpu::PresentMode::AutoNoVsync,
        other => return Err(format!("--present không hợp lệ: {other}")),
    };
    let loop_kind = match value("--loop").unwrap_or("chain") {
        "chain" => LoopKind::Chain,
        "poll" => LoopKind::Poll,
        other => return Err(format!("--loop không hợp lệ: {other}")),
    };
    let parse_num = |name: &str, default: f64| -> Result<f64, String> {
        value(name).map_or(Ok(default), |v| {
            v.parse().map_err(|_| format!("{name} không phải số: {v}"))
        })
    };
    Ok(Options {
        present_mode,
        loop_kind,
        latency: parse_num("--latency", 2.0)? as u32,
        seconds: parse_num("--seconds", 5.0)?,
        work: Duration::from_secs_f64(parse_num("--hidden-work-ms", 0.0)? / 1000.0),
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let options = parse()?;
    println!(
        "present={:?} loop={} latency={} seconds={} work={:?}",
        options.present_mode,
        if options.loop_kind == LoopKind::Chain {
            "chain"
        } else {
            "poll"
        },
        options.latency,
        options.seconds,
        options.work
    );
    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(if options.loop_kind == LoopKind::Poll {
        ControlFlow::Poll
    } else {
        ControlFlow::Wait
    });
    let mut probe = Probe {
        options,
        gfx: None,
        started: Instant::now(),
        last_frame: None,
        intervals: Vec::new(),
        acquire: Vec::new(),
        present: Vec::new(),
        frames: 0,
        failed: None,
    };
    event_loop.run_app(&mut probe)?;
    Ok(())
}
