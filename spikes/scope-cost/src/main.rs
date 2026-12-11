//! Đo chi phí error scope ĐỒNG BỘ (validation + OOM, push + `pop().await` mỗi khung) so với không scope, ở các
//! tải khung khác nhau. wgpu thuần, offscreen (không có cửa sổ present thật: số là cận trên của phần scope,
//! không gồm present/vsync). Một máy, không phải máy chuẩn.
//! Chạy: `cargo run --release [-- --software]`.
use std::time::Instant;

fn frame(device: &wgpu::Device, queue: &wgpu::Queue, view: &wgpu::TextureView, passes: usize) {
    let mut enc = device.create_command_encoder(&Default::default());
    for _ in 0..passes {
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

fn stats(v: &mut [f64]) -> (f64, f64, f64) {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    (mean, v[v.len() / 2], v[(v.len() as f64 * 0.99) as usize])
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
        pollster::block_on(adapter.request_device(&Default::default())).expect("device");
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
    const N: usize = 1500;
    for passes in [1usize, 20, 200] {
        for _ in 0..30 {
            frame(&device, &queue, &view, passes);
        }
        device.poll(wgpu::PollType::wait_indefinitely()).ok();
        // Xen kẽ 3 vòng để giảm trôi nhiệt/nền.
        let mut plain = Vec::new();
        let mut scoped = Vec::new();
        for _round in 0..3 {
            for _ in 0..N {
                let s = Instant::now();
                frame(&device, &queue, &view, passes);
                plain.push(s.elapsed().as_secs_f64() * 1000.0);
            }
            device.poll(wgpu::PollType::wait_indefinitely()).ok();
            for _ in 0..N {
                let s = Instant::now();
                let v = device.push_error_scope(wgpu::ErrorFilter::Validation);
                let m = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
                frame(&device, &queue, &view, passes);
                let _ = pollster::block_on(m.pop());
                let _ = pollster::block_on(v.pop());
                scoped.push(s.elapsed().as_secs_f64() * 1000.0);
            }
            device.poll(wgpu::PollType::wait_indefinitely()).ok();
        }
        let (pm, p50, p99) = stats(&mut plain);
        let (sm, s50, s99) = stats(&mut scoped);
        println!(
            "{passes:>3} pass/khung: không scope mean {pm:.4} p50 {p50:.4} p99 {p99:.4} ms | 2 scope mean {sm:.4} p50 {s50:.4} p99 {s99:.4} ms | chênh mean {:+.4} ms",
            sm - pm
        );
    }
}
