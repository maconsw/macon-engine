//! Test GPU của byte theo định dạng thật (WP-MSAA b1, mục 7.1): bộ vẽ dựng thẳng bằng `Gpu::new` với đích
//! `Rgba16Float` (8 byte mỗi pixel). Đích offscreen công khai luôn `Rgba8UnormSrgb` và chưa có máy nào cho
//! surface 8 B/px (mục 9.3), nên đây là chỗ duy nhất kiểm trần cứng với đích rộng.

use super::context::Gpu;
use super::scope::with_frame_scopes;
use crate::display_list::{DisplayList, ViewportPrimitive};
use crate::geometry::{Color, Point, Rect, Size};
use crate::resource::{BYTES_PER_QUAD, ResourceBudget};

/// Đích 8 byte mỗi pixel.
const WIDE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const SURFACE: (u32, u32) = (32, 32);
/// Cỡ viewport (dp = pixel ở scale 1, toạ độ nguyên nên không làm tròn).
const VIEWPORT: (u32, u32) = (16, 8);

fn software_device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        force_fallback_adapter: true,
        ..Default::default()
    })) else {
        assert!(
            std::env::var_os("MACON_REQUIRE_GPU").is_none(),
            "MACON_REQUIRE_GPU set but no software adapter"
        );
        println!("SKIPPED: no software adapter");
        return None;
    };
    Some(pollster::block_on(adapter.request_device(&Default::default())).expect("device"))
}

/// Một viewport rỗng `VIEWPORT` ở góc trên trái.
fn one_viewport() -> DisplayList {
    let mut list = DisplayList::new();
    list.push_viewport(ViewportPrimitive::new(
        Rect::new(
            Point::new(0.0, 0.0),
            Size::new(VIEWPORT.0 as f32, VIEWPORT.1 as f32),
        ),
        Color::BLACK,
        DisplayList::new(),
    ));
    list
}

/// Byte mà sổ phải đếm cho texture của viewport: cỡ × 8 byte mỗi pixel × 1 mẫu.
fn wide_viewport_bytes() -> u64 {
    u64::from(VIEWPORT.0) * u64::from(VIEWPORT.1) * 8
}

/// Vẽ một khung `one_viewport` vào đích `WIDE` bằng bộ vẽ MỚI (không có ô rảnh của khung trước) với trần GPU
/// `fixed + BYTES_PER_QUAD + 8·w·h − short`: phần giữ lúc tạo, instance blit của viewport (dành trước khi vẽ
/// viewport), texture viewport theo định dạng thật. Trả (số viewport bị bỏ trong khung, byte của pool sau
/// khung, phần giữ sau khung, trần).
fn frame_short_by(device: &wgpu::Device, queue: &wgpu::Queue, short: u64) -> (u64, u64, u64, u64) {
    let mut gpu = Gpu::new(device.clone(), queue.clone(), WIDE).expect("bộ vẽ 8 B/px");
    assert_eq!(gpu.targets.output().bytes_per_pixel(), 8);
    let max_gpu = gpu.gpu_bytes_held() + BYTES_PER_QUAD as u64 + wide_viewport_bytes() - short;
    gpu.acct.budget = ResourceBudget::new(max_gpu, u64::MAX);
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("wide output"),
        size: wgpu::Extent3d {
            width: SURFACE.0,
            height: SURFACE.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: WIDE,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let skipped = gpu.acct.diagnostics.viewports_skipped;
    let list = one_viewport();
    let ((), errors) = with_frame_scopes(device, || {
        gpu.draw(&view, Color::BLACK, &list, None, 1.0, SURFACE);
        gpu.submit_frame(&crate::time::Instant::now);
    });
    assert_eq!(errors, Default::default(), "khung không lỗi GPU");
    (
        gpu.acct.diagnostics.viewports_skipped - skipped,
        gpu.targets.bytes(),
        gpu.gpu_bytes_held(),
        max_gpu,
    )
}

/// WP-MSAA 7.1, ca sát trần 8 B/px ở `Off`: trần vừa đúng phần giữ + instance blit + `8·w·h` thì vẽ viewport và
/// sổ của pool đếm `8·w·h`; thiếu 1 byte thì bỏ viewport (`viewports_skipped = 1`), không tạo texture. Đỏ
/// trước b1: sổ đếm `4·w·h` nên vẫn nhận viewport khi thiếu 1 byte (tổng giữ thật vượt trần, I-5).
#[test]
fn wide_format_viewport_respects_the_hard_budget() {
    let _gpu = crate::gpu::test_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let (skipped, pool, held, max_gpu) = frame_short_by(&device, &queue, 1);
    assert_eq!(skipped, 1, "thiếu 1 byte: viewport bị bỏ");
    assert_eq!(pool, 0, "thiếu 1 byte: không tạo texture viewport");
    assert!(held <= max_gpu, "phần giữ {held} > trần {max_gpu}");
    let (skipped, pool, held, max_gpu) = frame_short_by(&device, &queue, 0);
    assert_eq!(skipped, 0, "đủ chỗ: viewport được vẽ");
    assert_eq!(pool, wide_viewport_bytes(), "sổ đếm theo định dạng thật");
    assert!(held <= max_gpu, "phần giữ {held} > trần {max_gpu}");
}
