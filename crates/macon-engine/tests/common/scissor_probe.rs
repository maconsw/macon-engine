//! Phép dò adapter bằng wgpu thuần cho WP-MSAA (b0, `changes/WP-MSAA.md` 3.9): vẽ vài cảnh nhỏ ở 1 và 4 mẫu, đọc
//! ảnh đã resolve về và phân loại scissor 4 mẫu thành `Clean` (sạch), `KnownLeak` (lọt đúng một hàng trên và một cột
//! trái, như llvmpipe ở mục 2.4) hoặc `Other` (mọi sai khác còn lại).
//!
//! Không gọi mã engine: tệp được nạp vào `src/gpu/msaa_probe_tests.rs` bằng `#[path]` và vào `tests/common` (test
//! tích hợp, `tests/clip.rs` dùng qua `probe_scissor_of`), nên chỉ dùng `std` và `wgpu`. Bộ dựng cảnh [`render`] cũng phục vụ các phép
//! dò khác của `msaa_probe_tests` (vị trí mẫu, resolve sRGB).
//!
//! Dòng kết quả đi thẳng vào `std::io::stderr()` ([`line`]), không qua `eprintln!`: `cargo test` không có
//! `--nocapture` (job Windows) giữ lại đầu ra của `eprintln!` ở test qua, còn dòng ghi thẳng vẫn hiện trong log.

use std::collections::BTreeMap;
use std::io::Write;

use wgpu::util::DeviceExt;

/// Ghi một dòng kết quả thẳng vào stderr của tiến trình (không bị `cargo test` giữ lại).
pub fn line(text: &str) {
    let _ = writeln!(std::io::stderr().lock(), "{text}");
}

/// Hình chữ nhật theo pixel, gốc trên-trái, y hướng xuống, như tham số của `set_scissor_rect`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelRect {
    /// Cột trái.
    pub x: u32,
    /// Hàng trên.
    pub y: u32,
    /// Rộng (pixel).
    pub width: u32,
    /// Cao (pixel).
    pub height: u32,
}

impl PixelRect {
    /// Hình `(x, y, rộng, cao)`.
    pub const fn new(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Pixel `(x, y)` nằm trong hình.
    pub fn contains(self, x: u32, y: u32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }
}

/// Một lệnh vẽ của [`render`]: tam giác (đỉnh theo pixel, ba đỉnh một tam giác) màu trắng đục, mặt nạ mẫu của
/// pipeline (`MultisampleState::mask`, bit `i` là mẫu `i`) và scissor (`None` = cả đích).
pub struct Draw {
    /// Mặt nạ mẫu của pipeline.
    pub mask: u64,
    /// Scissor của lệnh vẽ.
    pub scissor: Option<PixelRect>,
    /// Đỉnh theo pixel.
    pub triangles: Vec<[f32; 2]>,
}

/// Hai tam giác phủ đúng hình `[x0, x1] × [y0, y1]` (pixel).
pub fn quad(x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<[f32; 2]> {
    vec![[x0, y0], [x1, y0], [x0, y1], [x1, y0], [x1, y1], [x0, y1]]
}

/// Một tam giác lớn phủ trọn đích `width × height` (cạnh chéo nằm ngoài đích).
pub fn cover_all(width: u32, height: u32) -> Vec<[f32; 2]> {
    let (w, h) = (width as f32, height as f32);
    vec![[0.0, 0.0], [2.0 * w, 0.0], [0.0, 2.0 * h]]
}

/// Shader của phép dò: đỉnh đã ở toạ độ chuẩn hoá, mảnh luôn trắng đục. Không dùng `sample_index` hay
/// `@interpolate(.., sample)` (không bật sample shading, như bộ vẽ).
const SHADER: &str = "
@vertex
fn vs_main(@location(0) pos: vec2<f32>) -> @builtin(position) vec4<f32> {
    return vec4<f32>(pos, 0.0, 1.0);
}

@fragment
fn fs_main() -> @location(0) vec4<f32> {
    return vec4<f32>(1.0, 1.0, 1.0, 1.0);
}
";

/// Vẽ `draws` theo thứ tự vào một đích `width × height` định dạng `format` (4 byte mỗi pixel) với `samples` mẫu, nền
/// đen đục (`Clear`), rồi đọc về. Với `samples > 1`: attachment nhiều mẫu `Clear` + `Discard`, resolve vào texture
/// 1 mẫu trong cùng pass (cách WP-MSAA định làm, 3.3); `samples == 1`: vẽ thẳng vào texture đó. Trả về từng pixel
/// (thứ tự byte của `format`), hàng trên trước. Lỗi validation của wgpu là panic: phép dò hỏng, không phải kết quả.
///
/// Đọc ảnh chờ GPU không hạn (`PollType::wait_indefinitely`), nên bên gọi phải có hạn chót: test đơn vị giữ
/// `crate::gpu::test_gpu()` suốt test (watchdog đã ở pha chạy, `abort()` sau `TEST_DEADLINE_SECS` = 120 s,
/// `gpu/lock.rs`); test tích hợp đăng ký `common::watchdog!()`.
pub fn render(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
    (width, height): (u32, u32),
    samples: u32,
    draws: &[Draw],
) -> Vec<[u8; 4]> {
    assert_eq!(
        format.block_copy_size(None),
        Some(4),
        "phép dò chỉ đọc định dạng 4 byte mỗi pixel: {format:?}"
    );
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("msaa probe"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("msaa probe"),
        ..Default::default()
    });
    let mut masks: Vec<u64> = draws.iter().map(|d| d.mask).collect();
    masks.sort_unstable();
    masks.dedup();
    let pipelines: Vec<(u64, wgpu::RenderPipeline)> = masks
        .into_iter()
        .map(|mask| {
            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("msaa probe"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: 8,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![0 => Float32x2],
                    })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState {
                    count: samples,
                    mask,
                    alpha_to_coverage_enabled: false,
                },
                multiview_mask: None,
                cache: None,
            });
            (mask, pipeline)
        })
        .collect();

    let size = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let texture = |label, sample_count, usage| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size,
            mip_level_count: 1,
            sample_count,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    };
    let resolved = texture(
        "msaa probe resolved",
        1,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
    );
    let resolved_view = resolved.create_view(&wgpu::TextureViewDescriptor::default());
    let attachment = (samples > 1).then(|| {
        texture(
            "msaa probe attachment",
            samples,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        )
    });
    let attachment_view = attachment
        .as_ref()
        .map(|t| t.create_view(&wgpu::TextureViewDescriptor::default()));

    let (fw, fh) = (width as f32, height as f32);
    let vertices: Vec<u8> = draws
        .iter()
        .flat_map(|d| d.triangles.iter())
        .flat_map(|&[x, y]| [2.0 * x / fw - 1.0, 1.0 - 2.0 * y / fh])
        .flat_map(f32::to_le_bytes)
        .collect();
    assert!(!vertices.is_empty(), "phép dò không có tam giác nào");
    let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("msaa probe vertices"),
        contents: &vertices,
        usage: wgpu::BufferUsages::VERTEX,
    });

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
        let (view, resolve_target, store) = match &attachment_view {
            Some(view) => (view, Some(&resolved_view), wgpu::StoreOp::Discard),
            None => (&resolved_view, None, wgpu::StoreOp::Store),
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("msaa probe"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store,
                },
            })],
            ..Default::default()
        });
        pass.set_vertex_buffer(0, vertex_buffer.slice(..));
        let mut first = 0_u32;
        for draw in draws {
            let count = u32::try_from(draw.triangles.len()).expect("số đỉnh");
            let rect = draw.scissor.unwrap_or(PixelRect::new(0, 0, width, height));
            pass.set_scissor_rect(rect.x, rect.y, rect.width, rect.height);
            let pipeline = pipelines
                .iter()
                .find(|(mask, _)| *mask == draw.mask)
                .map(|(_, p)| p)
                .expect("pipeline của mặt nạ");
            pass.set_pipeline(pipeline);
            pass.draw(first..first + count, 0..1);
            first += count;
        }
    }

    let row = width * 4;
    let padded =
        row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("msaa probe readback"),
        size: u64::from(padded) * u64::from(height),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        resolved.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(height),
            },
        },
        size,
    );
    queue.submit([encoder.finish()]);
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, |r| r.expect("map"));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    let data = buffer
        .slice(..)
        .get_mapped_range()
        .expect("mapped")
        .to_vec();
    let (padded, row) = (padded as usize, row as usize);
    (0..height as usize)
        .flat_map(|y| {
            data[y * padded..y * padded + row]
                .as_chunks::<4>()
                .0
                .to_vec()
        })
        .collect()
}

/// Kết quả phép dò scissor 4 mẫu (3.9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Mọi cảnh 4 mẫu đúng từng pixel như 1 mẫu.
    Clean,
    /// Chỉ lệch ở hàng kề trên và cột kề trái của ô scissor, với mức phủ 1..3 mẫu của định dạng đích (kiểu lọt đã biết
    /// của llvmpipe).
    KnownLeak,
    /// Lệch kiểu khác (mô tả pixel đầu tiên); test cổng đỏ.
    Other(String),
}

/// Pixel lọt đếm theo vị trí quanh ô scissor, và số pixel theo giá trị kênh (để so với 187/137 của mục 2.4).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Leak {
    /// Pixel ở hàng kề trên, không kể góc.
    pub top_row: usize,
    /// Pixel ở cột kề trái, không kể góc.
    pub left_column: usize,
    /// Pixel ở góc trên-trái.
    pub corner: usize,
    /// Số pixel lọt theo giá trị kênh.
    pub values: BTreeMap<u8, usize>,
}

impl Leak {
    /// Tổng số pixel lọt.
    pub fn total(&self) -> usize {
        self.top_row + self.left_column + self.corner
    }

    /// Giá trị và số pixel, dạng `137x4,187x120` (rỗng thì `-`).
    pub fn values_text(&self) -> String {
        if self.values.is_empty() {
            return "-".to_owned();
        }
        self.values
            .iter()
            .map(|(v, n)| format!("{v}x{n}"))
            .collect::<Vec<_>>()
            .join(",")
    }
}

/// Mức resolve khi phủ 1, 2, 3, 4 mẫu trắng trên nền đen của đích sRGB: trung bình tuyến tính rồi mã hoá (tính:
/// 136,96 / 187,52 / 224,61 / 255; mục 2.4 đo 137/187/225 trên llvmpipe). Dung sai [`LEVEL_TOLERANCE`].
pub const SRGB_RESOLVE: [u8; 4] = [137, 187, 225, 255];
/// Như [`SRGB_RESOLVE`] cho định dạng `Unorm` (trung bình thẳng trên mã: 63,75 / 127,5 / 191,25 / 255).
pub const UNORM_RESOLVE: [u8; 4] = [64, 128, 191, 255];
/// Dung sai của mỗi mức resolve (mã 8 bit).
pub const LEVEL_TOLERANCE: u8 = 1;

/// Mức resolve 1..4 mẫu của `format` ([`SRGB_RESOLVE`] hoặc [`UNORM_RESOLVE`]). Panic với định dạng khác: phép dò
/// không biết mức phủ của nó.
pub fn resolve_levels(format: wgpu::TextureFormat) -> [u8; 4] {
    use wgpu::TextureFormat as F;
    match format {
        F::Rgba8UnormSrgb | F::Bgra8UnormSrgb => SRGB_RESOLVE,
        F::Rgba8Unorm | F::Bgra8Unorm => UNORM_RESOLVE,
        other => panic!("phép dò không biết mức resolve của {other:?}"),
    }
}

/// So ảnh một cảnh scissor (đích `width × height`; trong `rect` là trắng, ngoài là nền đen, mọi pixel đục) với kỳ
/// vọng. `levels` là mức resolve 1..4 mẫu của định dạng đích ([`resolve_levels`]). Ảnh phải có đúng `width × height`
/// pixel. Pixel lệch chỉ được chấp nhận khi nằm ở hàng kề trên hoặc cột kề trái của `rect` và có độ phủ một phần: xám
/// bằng một trong ba mức 1..3 mẫu ± [`LEVEL_TOLERANCE`]; khi đó cộng vào `leak`. Mọi lệch khác (kể cả cỡ ảnh sai) trả
/// `Err` mô tả pixel đầu tiên.
pub fn classify_scene(
    pixels: &[[u8; 4]],
    (width, height): (u32, u32),
    rect: PixelRect,
    levels: [u8; 4],
    leak: &mut Leak,
) -> Result<(), String> {
    let expected = width as usize * height as usize;
    if expected == 0 || pixels.len() != expected {
        return Err(format!(
            "ảnh có {} pixel, đích {width} × {height} cần {expected}",
            pixels.len()
        ));
    }
    for (i, p) in pixels.iter().enumerate() {
        let (x, y) = (i as u32 % width, i as u32 / width);
        if p[3] != 255 || p[0] != p[1] || p[1] != p[2] {
            return Err(format!("pixel ({x}, {y}) = {p:?}: không phải xám đục"));
        }
        let v = p[0];
        if rect.contains(x, y) {
            if v != 255 {
                return Err(format!("pixel ({x}, {y}) = {v} trong scissor {rect:?}"));
            }
            continue;
        }
        if v == 0 {
            continue;
        }
        let top = y + 1 == rect.y && x + 1 >= rect.x && x < rect.x + rect.width;
        let left = x + 1 == rect.x && y + 1 >= rect.y && y < rect.y + rect.height;
        if !(top || left) {
            return Err(format!(
                "pixel ({x}, {y}) = {v} ngoài scissor {rect:?}, không ở hàng trên/cột trái kề"
            ));
        }
        if v == 255 {
            return Err(format!(
                "pixel ({x}, {y}) = 255 ngoài scissor {rect:?}: phủ đủ, scissor lệch cả pixel"
            ));
        }
        if !levels[..3]
            .iter()
            .any(|&level| v.abs_diff(level) <= LEVEL_TOLERANCE)
        {
            return Err(format!(
                "pixel ({x}, {y}) = {v} ngoài scissor {rect:?}: không phải mức phủ 1..3 mẫu {:?} ± {LEVEL_TOLERANCE}",
                &levels[..3]
            ));
        }
        match (top, left) {
            (true, true) => leak.corner += 1,
            (true, false) => leak.top_row += 1,
            _ => leak.left_column += 1,
        }
        *leak.values.entry(v).or_default() += 1;
    }
    Ok(())
}

/// Cỡ đích của phép dò scissor.
pub const SCISSOR_SIZE: (u32, u32) = (32, 32);

/// Các ô scissor: ở gốc (mục 2.4: không lọt), giữa, một pixel, chạm mép trái, chạm mép phải-dưới.
pub const SCISSOR_CASES: [PixelRect; 6] = [
    PixelRect::new(0, 0, 8, 8),
    PixelRect::new(5, 7, 10, 6),
    PixelRect::new(13, 3, 1, 1),
    PixelRect::new(2, 20, 20, 9),
    PixelRect::new(0, 12, 6, 5),
    PixelRect::new(18, 22, 14, 10),
];

/// Kết quả [`probe_scissor`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScissorReport {
    /// Phân loại ở 4 mẫu.
    pub verdict: Verdict,
    /// Pixel lọt cộng qua mọi cảnh 4 mẫu (dừng ở cảnh `Other` đầu tiên).
    pub leak: Leak,
    /// Số cảnh mỗi số mẫu (ô scissor × hình).
    pub scenes: usize,
}

/// Cảnh của ô `rect`: một lệnh vẽ trắng có scissor `rect`, hình là tam giác lớn (`big`) hoặc hai tam giác phủ đích.
fn scissor_scene(rect: PixelRect, big: bool) -> Draw {
    let (w, h) = SCISSOR_SIZE;
    Draw {
        mask: !0,
        scissor: Some(rect),
        triangles: if big {
            cover_all(w, h)
        } else {
            quad(0.0, 0.0, w as f32, h as f32)
        },
    }
}

/// Dò scissor trên `device` (định dạng `format`, 4 byte mỗi pixel, nên là định dạng đích thật của bộ vẽ). Bước 1: mọi
/// cảnh ở 1 mẫu phải đúng từng pixel, nếu không thì panic (phép dò hoặc adapter hỏng ngay ở 1 mẫu, không xét 4 mẫu).
/// Bước 2: cùng các cảnh ở 4 mẫu, phân loại bằng [`classify_scene`].
pub fn probe_scissor(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
) -> ScissorReport {
    let levels = resolve_levels(format);
    let scenes: Vec<(PixelRect, bool)> = SCISSOR_CASES
        .iter()
        .flat_map(|&rect| [(rect, true), (rect, false)])
        .collect();
    for &(rect, big) in &scenes {
        let pixels = render(
            device,
            queue,
            format,
            SCISSOR_SIZE,
            1,
            &[scissor_scene(rect, big)],
        );
        let mut leak = Leak::default();
        let result = classify_scene(&pixels, SCISSOR_SIZE, rect, levels, &mut leak);
        assert!(
            result.is_ok() && leak.total() == 0,
            "scissor 1 mẫu sai ({rect:?}, tam giác lớn: {big}): {result:?}, {leak:?}"
        );
    }
    let mut leak = Leak::default();
    for &(rect, big) in &scenes {
        let pixels = render(
            device,
            queue,
            format,
            SCISSOR_SIZE,
            4,
            &[scissor_scene(rect, big)],
        );
        if let Err(detail) = classify_scene(&pixels, SCISSOR_SIZE, rect, levels, &mut leak) {
            return ScissorReport {
                verdict: Verdict::Other(format!("tam giác lớn: {big}; {detail}")),
                leak,
                scenes: scenes.len(),
            };
        }
    }
    let verdict = if leak.total() == 0 {
        Verdict::Clean
    } else {
        Verdict::KnownLeak
    };
    ScissorReport {
        verdict,
        leak,
        scenes: scenes.len(),
    }
}
