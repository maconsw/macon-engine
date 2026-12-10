//! So hai cách bắt OOM ở đường cửa sổ: (A) `push_error_scope(OutOfMemory)` + `pop` mỗi khung,
//! (B) `on_uncaptured_error` đặt cờ atomic. Đo chi phí mỗi khung và xem mỗi cách có bắt được lỗi không.
//! Không có cửa sổ thật: dùng texture offscreen làm mục tiêu (số đo là cận trên cho phần scope/cờ).
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

fn frame(device: &wgpu::Device, queue: &wgpu::Queue, view: &wgpu::TextureView) {
    let mut enc = device.create_command_encoder(&Default::default());
    {
        let _p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
    }
    queue.submit([enc.finish()]);
}

fn percentile(v: &mut [f64], p: f64) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[((v.len() as f64 - 1.0) * p) as usize]
}

fn main() {
    let software = std::env::args().any(|a| a == "--software");
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        force_fallback_adapter: software,
        ..Default::default()
    }))
    .expect("adapter");
    println!("adapter: {:?}", adapter.get_info().name);
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { required_limits: adapter.limits(), ..Default::default() })).expect("device");

    let uncaptured = Arc::new(AtomicU64::new(0));
    let flag = uncaptured.clone();
    device.on_uncaptured_error(Arc::new(move |e: wgpu::Error| {
        eprintln!("uncaptured: {e}");
        flag.fetch_add(1, Ordering::Relaxed);
    }));

    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: 1280, height: 720, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Bgra8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = tex.create_view(&Default::default());
    const N: usize = 2000;

    for _ in 0..50 {
        frame(&device, &queue, &view);
    }
    device.poll(wgpu::PollType::wait_indefinitely()).ok();

    let run = |label: &str, scoped: bool| {
        let mut t = Vec::with_capacity(N);
        for _ in 0..N {
            let s = Instant::now();
            if scoped {
                let scope = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
                frame(&device, &queue, &view);
                let _ = pollster::block_on(scope.pop());
            } else {
                frame(&device, &queue, &view);
            }
            t.push(s.elapsed().as_secs_f64() * 1000.0);
        }
        device.poll(wgpu::PollType::wait_indefinitely()).ok();
        let mean = t.iter().sum::<f64>() / t.len() as f64;
        println!(
            "{label}: mean {mean:.4} ms, p50 {:.4}, p99 {:.4}, max {:.4}",
            percentile(&mut t.clone(), 0.5),
            percentile(&mut t.clone(), 0.99),
            percentile(&mut t, 1.0)
        );
    };
    run("B no scope (uncaptured flag only)", false);
    run("A push/pop OutOfMemory scope per frame", true);
    run("B no scope again", false);
    run("A scope again", true);

    // Có bắt được lỗi không? Cấp phát vượt xa VRAM nhưng trong max_buffer_size.
    let max = device.limits().max_buffer_size;
    println!("max_buffer_size: {max}");
    // Giữ tối đa 3 buffer cỡ max_buffer_size (<= 12 GiB danh nghĩa); mỗi lần có scope OOM, đếm cả uncaptured.
    let mut held = Vec::new();
    for i in 0..3 {
        let before = uncaptured.load(Ordering::Relaxed);
        let scope = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: max,
            usage: wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let oom = pollster::block_on(scope.pop());
        device.poll(wgpu::PollType::wait_indefinitely()).ok();
        println!(
            "alloc #{i} ({max} B, scoped): scope_caught={:?} uncaptured_delta={}",
            oom.map(|e| e.to_string()),
            uncaptured.load(Ordering::Relaxed) - before
        );
        held.push(buf);
    }
    // Cùng cấp phát nhưng KHÔNG scope: chỉ on_uncaptured_error thấy.
    let before = uncaptured.load(Ordering::Relaxed);
    held.push(device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: max,
        usage: wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    }));
    device.poll(wgpu::PollType::wait_indefinitely()).ok();
    println!("alloc unscoped: uncaptured_delta={}", uncaptured.load(Ordering::Relaxed) - before);
}
