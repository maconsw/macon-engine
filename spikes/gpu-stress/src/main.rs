//! P2.5: tái hiện tối thiểu "tạo nhiều device đồng thời" chỉ với wgpu, không có mã engine.
//!
//! `gpu-stress-spike --mode own|shared-instance|shared-device --threads N --rounds R [--software] [--timeout S]`
//! Backend chọn bằng biến môi trường `WGPU_BACKEND` (vulkan, dx12, gl).
//! Mỗi vòng: (tạo theo mode) → clear texture 64x64 → copy ra buffer → đọc lại → huỷ.
//! Treo: quá `--timeout` giây thì in `HANG` rồi `abort`. Thoát 0 và in `OK` nếu mọi luồng xong.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Own,
    SharedInstance,
    SharedDevice,
}

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
}

fn instance() -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env())
}

fn create_gpu(instance: &wgpu::Instance, software: bool) -> Result<Gpu, String> {
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        force_fallback_adapter: software,
        ..Default::default()
    }))
    .map_err(|e| format!("adapter: {e}"))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
        .map_err(|e| format!("device: {e}"))?;
    Ok(Gpu { device, queue })
}

fn draw_and_read(gpu: &Gpu) -> Result<(), String> {
    const SIZE: u32 = 64;
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = texture.create_view(&Default::default());
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(SIZE * SIZE * 4),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::GREEN),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    }));
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SIZE * 4),
                rows_per_image: Some(SIZE),
            },
        },
        wgpu::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
    );
    gpu.queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |r| {
        r.expect("map_async");
    });
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|e| format!("poll: {e}"))?;
    let data = buffer
        .slice(..)
        .get_mapped_range()
        .map_err(|e| format!("range: {e}"))?;
    if data[1] != 255 {
        return Err(format!("pixel sai: {:?}", &data[..4]));
    }
    Ok(())
}

fn arg<T: std::str::FromStr>(name: &str, default: T) -> T {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn main() {
    let mode = match arg::<String>("--mode", "own".into()).as_str() {
        "own" => Mode::Own,
        "shared-instance" => Mode::SharedInstance,
        "shared-device" => Mode::SharedDevice,
        other => {
            eprintln!("mode không hợp lệ: {other}");
            std::process::exit(2);
        }
    };
    let threads: usize = arg("--threads", 8);
    let rounds: usize = arg("--rounds", 3);
    let timeout: u64 = arg("--timeout", 30);
    let software = std::env::args().any(|a| a == "--software");

    let finished = Arc::new(AtomicUsize::new(0));
    let (tx, rx) = mpsc::channel::<Result<(), String>>();
    let shared_instance = Arc::new(instance());
    let shared_gpu = if mode == Mode::SharedDevice {
        match create_gpu(&shared_instance, software) {
            Ok(g) => Some(Arc::new(g)),
            Err(e) => {
                eprintln!("LỖI tạo device chung: {e}");
                std::process::exit(2);
            }
        }
    } else {
        None
    };
    for _ in 0..threads {
        let (tx, finished) = (tx.clone(), finished.clone());
        let (shared_instance, shared_gpu) = (shared_instance.clone(), shared_gpu.clone());
        std::thread::spawn(move || {
            let result = (|| {
                for _ in 0..rounds {
                    match mode {
                        Mode::Own => draw_and_read(&create_gpu(&instance(), software)?)?,
                        Mode::SharedInstance => {
                            draw_and_read(&create_gpu(&shared_instance, software)?)?
                        }
                        Mode::SharedDevice => {
                            draw_and_read(shared_gpu.as_ref().ok_or("không có device chung")?)?
                        }
                    }
                }
                Ok(())
            })();
            finished.fetch_add(1, Ordering::SeqCst);
            let _ = tx.send(result);
        });
    }
    drop(tx);
    let mut errors = Vec::new();
    for _ in 0..threads {
        match rx.recv_timeout(Duration::from_secs(timeout)) {
            Ok(Ok(())) => {}
            Ok(Err(e)) => errors.push(e),
            Err(_) => {
                eprintln!(
                    "HANG: {}/{threads} luồng xong sau {timeout} s",
                    finished.load(Ordering::SeqCst)
                );
                std::process::abort();
            }
        }
    }
    if errors.is_empty() {
        println!("OK");
    } else {
        println!("ERR {}", errors.join(" | "));
        std::process::exit(1);
    }
}
