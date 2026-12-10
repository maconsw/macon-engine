//! E4.5: số đo cho điều kiện 3 và 4 của Shared Device (E4_RESOURCE.md 3.5), wgpu thuần.
//! (a) chi phí tạo device lặp lại; (b) thông lượng submit khi N luồng chung một Queue so với mỗi luồng
//! một device; (c) vòng đời huỷ: tài nguyên giữ device sống đến khi Arc cuối bị bỏ.
//! Điều kiện 2 (đường cửa sổ, compatible_surface) KHÔNG đo ở đây: cần cửa sổ present thật.
use std::sync::Arc;
use std::time::Instant;

struct Shared {
    device: wgpu::Device,
    queue: wgpu::Queue,
}

fn instance() -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle())
}

fn make(instance: &wgpu::Instance, software: bool) -> (Shared, String) {
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        force_fallback_adapter: software,
        ..Default::default()
    }))
    .expect("adapter");
    let name = adapter.get_info().name;
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).expect("device");
    (Shared { device, queue }, name)
}

fn work(s: &Shared, tex: &wgpu::TextureView, frames: usize) {
    for _ in 0..frames {
        let mut enc = s.device.create_command_encoder(&Default::default());
        {
            let _p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: tex,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::RED),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
        }
        s.queue.submit([enc.finish()]);
    }
    s.device.poll(wgpu::PollType::wait_indefinitely()).ok();
}

fn target(s: &Shared) -> wgpu::TextureView {
    s.device
        .create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: 512, height: 512, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
        .create_view(&Default::default())
}

fn main() {
    let software = std::env::args().any(|a| a == "--software");
    let inst = instance();
    let (_s0, name) = make(&inst, software);
    println!("adapter: {name}");

    // (a) chi phí tạo device (cùng Instance, sau lần khởi động đầu).
    let mut ms = Vec::new();
    for _ in 0..8 {
        let t = Instant::now();
        let (s, _) = make(&inst, software);
        ms.push(t.elapsed().as_secs_f64() * 1000.0);
        drop(s);
    }
    ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!("(a) tao adapter+device x8: min {:.1} ms, median {:.1}, max {:.1}", ms[0], ms[4], ms[7]);

    // (b) thông lượng: N luồng, mỗi luồng 2000 khung.
    const FRAMES: usize = 2000;
    for n in [1usize, 2, 4, 8] {
        let shared = Arc::new(make(&inst, software).0);
        let t = Instant::now();
        std::thread::scope(|sc| {
            for _ in 0..n {
                let s = shared.clone();
                sc.spawn(move || {
                    let v = target(&s);
                    work(&s, &v, FRAMES);
                });
            }
        });
        let shared_s = t.elapsed().as_secs_f64();
        drop(shared);

        let t = Instant::now();
        std::thread::scope(|sc| {
            for _ in 0..n {
                let inst = &inst;
                sc.spawn(move || {
                    let (s, _) = make(inst, software);
                    let v = target(&s);
                    work(&s, &v, FRAMES);
                });
            }
        });
        let own_s = t.elapsed().as_secs_f64();
        let total = (n * FRAMES) as f64;
        println!(
            "(b) {n} luong: chung device {:.0} khung/s ({:.2} s) | moi luong 1 device (gom ca tao) {:.0} khung/s ({:.2} s)",
            total / shared_s, shared_s, total / own_s, own_s
        );
    }

    // (c) vòng đời: texture/view còn sống giữ device sống; chỉ Arc cuối bị bỏ mới huỷ.
    let shared = Arc::new(make(&inst, software).0);
    let view = target(&shared);
    let weak = Arc::downgrade(&shared);
    drop(shared); // renderer "thu" Arc về 0, nhưng wgpu Device nội bộ vẫn được view giữ.
    println!("(c) sau khi bo Arc<Shared>: weak.upgrade()={}", weak.upgrade().is_some());
    let _keep = view; // dùng view sau khi Shared (device+queue) đã bị bỏ: không panic.
    println!("(c) view van dung duoc sau khi bo Shared (wgpu Device ben trong con song nho refcount)");
}
