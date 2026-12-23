//! Adapter cho phép dò của test tích hợp: chọn backend theo đúng luật của engine (`src/gpu/backend.rs`, không công khai),
//! để phép dò chạy trên cùng backend với bộ vẽ. Chỉ dùng `wgpu` và `pollster`, vì `src/gpu/backend.rs` cũng nạp tệp này để
//! đối chiếu hai bản luật (`the_test_probe_picks_adapters_like_the_engine`).

/// Adapter mà bộ vẽ offscreen của engine chọn, không tạo bề mặt. `software` như `OffscreenConfig::prefer_software`.
pub fn request_adapter(software: bool) -> Option<wgpu::Adapter> {
    let chosen = wgpu::Backends::from_env();
    pick(chosen, cfg!(windows), software, |backends| {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            force_fallback_adapter: software,
            ..Default::default()
        }))
        .ok()?;
        let kind = adapter.get_info().device_type;
        Some((adapter, kind))
    })
}

/// Bản đối chiếu của `attempts` và `first_usable` trong engine: `open` mở adapter của một tập backend.
pub fn pick<T>(
    chosen: Option<wgpu::Backends>,
    windows: bool,
    software: bool,
    mut open: impl FnMut(wgpu::Backends) -> Option<(T, wgpu::DeviceType)>,
) -> Option<T> {
    let attempts = match chosen {
        Some(backends) if backends.is_empty() => Vec::new(),
        Some(backends) => vec![backends],
        None if windows => vec![
            wgpu::Backends::DX12,
            wgpu::Backends::VULKAN,
            wgpu::Backends::GL,
        ],
        None => vec![wgpu::Backends::default()],
    };
    let mut spare = None;
    for backends in attempts {
        if spare.is_some() && backends != wgpu::Backends::VULKAN {
            break;
        }
        match open(backends) {
            Some((value, kind)) if software || kind != wgpu::DeviceType::Cpu => return Some(value),
            Some((value, _)) => spare = spare.or(Some(value)),
            None => {}
        }
    }
    spare
}
