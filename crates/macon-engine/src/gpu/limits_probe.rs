//! ĐO-WEBGPU (ADR 0019 mục 8.1, chỉ test): nhu cầu storage buffer của gradient (WP-GRAD) có nằm trong
//! `Limits::default()` của wgpu không, và giới hạn thật của adapter phần mềm.
//!
//! Engine xin device với `..Default::default()` (`surface.rs`, `offscreen.rs`, `context.rs`), nên giới hạn
//! HIỆU LỰC là `Limits::default()` chứ không phải giới hạn của adapter. Test in cả hai (dòng `MEASURED limits
//! ...`), rồi khẳng định nhu cầu của thiết kế buffer paint nằm trong giới hạn hiệu lực và dựng thử một
//! pipeline có đúng một storage buffer chỉ đọc ở fragment (như pipeline gradient dự kiến).
//!
//! Số đầu vào lấy từ ADR 0019: QĐ-8 (`MAX_FRAME_PAINT_STOPS` đề xuất 65.536, chưa chốt) và mục 6 (buffer
//! paint ≤ 20 B/stop + 16 B/gradient). Một gradient có tối thiểu 2 stop (`graphics::gradient`).

use super::scope::{ScopeErrors, with_frame_scopes};

/// `MAX_FRAME_PAINT_STOPS` đề xuất của ADR 0019 QĐ-8 (chưa chốt, ĐO-MAX).
const MAX_FRAME_PAINT_STOPS: u64 = 65_536;
/// Byte mỗi stop trong buffer paint (ADR 0019 mục 6).
const STOP_BYTES: u64 = 20;
/// Byte đầu mỗi gradient trong buffer paint (ADR 0019 mục 6).
const GRADIENT_HEADER_BYTES: u64 = 16;
/// Số stop tối thiểu của một gradient: càng ít stop mỗi gradient thì càng nhiều đầu gradient.
const MIN_STOPS_PER_GRADIENT: u64 = 2;
/// Số storage buffer ở fragment của pipeline gradient dự kiến: một buffer paint của khung.
const PAINT_STORAGE_BUFFERS_IN_FRAGMENT: u32 = 1;

/// Buffer paint lớn nhất của một khung: mọi stop cộng đầu của số gradient nhiều nhất có thể.
fn worst_case_paint_buffer_bytes() -> u64 {
    MAX_FRAME_PAINT_STOPS * STOP_BYTES
        + (MAX_FRAME_PAINT_STOPS / MIN_STOPS_PER_GRADIENT) * GRADIENT_HEADER_BYTES
}

/// Fragment shader đọc một mảng `vec4` chỉ đọc, như shader gradient dự kiến đọc buffer paint.
const PROBE_WGSL: &str = "
@group(0) @binding(0) var<storage, read> paint: array<vec4<f32>>;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32(i & 1u), f32(i >> 1u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    return paint[u32(pos.x) % arrayLength(&paint)];
}
";

fn report(adapter: &str, which: &str, l: &wgpu::Limits) {
    eprintln!(
        "MEASURED limits [{adapter}] {which}: max_storage_buffers_per_shader_stage={} \
         max_storage_buffers_in_fragment_stage={} max_storage_buffers_in_vertex_stage={} \
         max_storage_buffer_binding_size={} max_buffer_size={} max_uniform_buffer_binding_size={} \
         max_bind_groups={} max_bindings_per_bind_group={}",
        l.max_storage_buffers_per_shader_stage,
        l.max_storage_buffers_in_fragment_stage,
        l.max_storage_buffers_in_vertex_stage,
        l.max_storage_buffer_binding_size,
        l.max_buffer_size,
        l.max_uniform_buffer_binding_size,
        l.max_bind_groups,
        l.max_bindings_per_bind_group,
    );
}

/// Nhu cầu của WP-GRAD nằm trong `l`.
fn assert_fits(what: &str, l: &wgpu::Limits) {
    let need = worst_case_paint_buffer_bytes();
    assert!(
        l.max_storage_buffers_per_shader_stage >= PAINT_STORAGE_BUFFERS_IN_FRAGMENT,
        "{what}: max_storage_buffers_per_shader_stage"
    );
    assert!(
        l.max_storage_buffers_in_fragment_stage >= PAINT_STORAGE_BUFFERS_IN_FRAGMENT,
        "{what}: max_storage_buffers_in_fragment_stage"
    );
    assert!(
        l.max_storage_buffer_binding_size >= need,
        "{what}: max_storage_buffer_binding_size {} < {need}",
        l.max_storage_buffer_binding_size
    );
    assert!(
        l.max_buffer_size >= need,
        "{what}: max_buffer_size {} < {need}",
        l.max_buffer_size
    );
}

/// Dựng buffer paint cỡ lớn nhất, pipeline có một storage buffer chỉ đọc ở fragment và bind group của chúng;
/// mọi lỗi validation hay hết bộ nhớ là test hỏng. Chỉ TẠO tài nguyên: không submit lượt vẽ và không kiểm
/// layout dữ liệu gradient, nên chưa chứng minh shader gradient chạy đúng.
fn build_probe_pipeline(device: &wgpu::Device) {
    let ((), errors) = with_frame_scopes(device, || {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("limits probe"),
            source: wgpu::ShaderSource::Wgsl(PROBE_WGSL.into()),
        });
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("limits probe"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("limits probe"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            ..Default::default()
        });
        let _pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("limits probe"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("limits probe paint buffer"),
            size: worst_case_paint_buffer_bytes(),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let _group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("limits probe"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
    });
    assert_eq!(errors, ScopeErrors::default(), "pipeline và buffer paint");
}

/// Giới hạn hiệu lực của engine (`Limits::default()`) và của adapter phần mềm chứa được thiết kế buffer
/// paint của WP-GRAD (một storage buffer chỉ đọc ở fragment, tới `MAX_FRAME_PAINT_STOPS` stop). In giới hạn
/// của adapter phần mềm và của adapter mặc định (nếu có), để ghi vào `docs/research/odo-webgpu.md`.
#[test]
fn paint_buffer_design_fits_default_limits() {
    // Khoá GPU toàn cục + watchdog (khai báo trước nên huỷ sau cùng, sau cả device): xem `gpu::lock`.
    let _gpu = crate::gpu::test_gpu();

    // Phần thuần số học: không cần GPU.
    let default = wgpu::Limits::default();
    report("Limits::default()", "effective", &default);
    assert_fits("Limits::default()", &default);
    eprintln!(
        "MEASURED paint buffer worst case = {} B ({} stop x {} B + {} gradient x {} B); \
         uniform default {} B would hold {} stop",
        worst_case_paint_buffer_bytes(),
        MAX_FRAME_PAINT_STOPS,
        STOP_BYTES,
        MAX_FRAME_PAINT_STOPS / MIN_STOPS_PER_GRADIENT,
        GRADIENT_HEADER_BYTES,
        default.max_uniform_buffer_binding_size,
        default.max_uniform_buffer_binding_size / STOP_BYTES,
    );

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    for software in [true, false] {
        let adapter =
            match pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                force_fallback_adapter: software,
                ..Default::default()
            })) {
                Ok(adapter) => adapter,
                Err(e) => {
                    let kind = if software { "software" } else { "default" };
                    eprintln!("request_adapter (software={software}) failed: {e}");
                    if software {
                        assert!(
                            std::env::var_os("MACON_REQUIRE_GPU").is_none(),
                            "MACON_REQUIRE_GPU set but no software adapter: {e}"
                        );
                    }
                    eprintln!("SKIPPED: no {kind} adapter");
                    continue;
                }
            };
        let info = adapter.get_info();
        let name = format!(
            "{} / {:?} / {:?}",
            info.name, info.backend, info.device_type
        );
        eprintln!("adapter (software={software}): {name}");
        report(&name, "adapter.limits()", &adapter.limits());
        // Như engine: chỉ xin thêm TIMESTAMP_QUERY, giới hạn mặc định.
        let timestamps = adapter.features() & wgpu::Features::TIMESTAMP_QUERY;
        let (device, _queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                required_features: timestamps,
                ..Default::default()
            }))
            .unwrap_or_else(|e| panic!("request_device on [{name}] failed: {e}"));
        let limits = device.limits();
        report(&name, "device.limits()", &limits);
        assert_fits(&name, &limits);
        build_probe_pipeline(&device);
    }
}
