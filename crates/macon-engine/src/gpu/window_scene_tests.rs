//! Đường cửa sổ có `R` (E-D4 bước 1, `gpu/scene_output.rs`): mỗi khung phải bằng TỪNG BYTE khung của bộ vẽ cờ tắt.
//!
//! Không có cửa sổ: mỗi khung vẽ lên một texture đại diện cho texture của bề mặt, qua đúng các hàm mà `Renderer::render` gọi,
//! theo đúng thứ tự (`begin_attempt`, `begin_window_scene`, `acquire_within_budget`, `draw_to_surface` hoặc
//! `PostMultipliedOutput::draw`, `submit_frame`, `settle_frame`, `end_attempt`). Ba kiểu bề mặt: nhận bản chép, không nhận
//! (blit, như canvas WebGPU), và `PostMultiplied`. Cảnh ngẫu nhiên là cảnh của oracle offscreen (`Script`).
//!
//! Cửa sổ thật có cờ bật: `platform::window_loss_tests`. Phép đo thời gian: [`timing_tests`] (chạy tay).

mod cut_tests;
mod panel_tests;
mod timing_tests;

use super::context::Gpu;
use super::frame_fault::{FrameFault, Stage, arm, disarm, lose};
use super::partial::{MUTATION as PARTIAL_MUTATION, Mutation as PartialMutation};
use super::retained::policy::RETRY_AFTER_FRAMES;
use super::scene_output::{MUTATION, Mutation, surface_usage};
use super::scope::with_frame_scopes;
use super::surface::{acquire_within_budget, begin_attempt, settle_frame};
use super::test_gpu;
use super::unpremultiply::{PostMultipliedOutput, software_device};
use crate::display_list::{
    DisplayList, RectPrimitive, SegmentKey, SegmentPrimitive, ViewportPrimitive,
};
use crate::geometry::{Color, Point, Rect, Size};
use crate::graphics::msaa::Msaa;
use crate::graphics::quads::{Camera2d, Quad, QuadGroupHandle, QuadGroupPrimitive};
use crate::graphics::scene3d::MeshHandle;
use crate::graphics::scene3d::tests::cube;
use crate::graphics::texture::TextureHandle;
use crate::offscreen::partial_tests::{Script, texels};
use crate::offscreen::scene3d_tests::{scene3d, small_scene};
use crate::profile::{
    DirectReason, FrameWork, ProfileLevel, RenderPath, SceneTargetState as SceneState,
};
use crate::resource::ResourceBudget;
use crate::text::TextSystem;
use crate::time::Instant;

use RenderPath::{Direct, RetainedCopyOnly, RetainedFull, RetainedPartial};

/// Mọi định dạng mà `surface_format` có thể chọn ở các backend của engine: có sRGB, không sRGB, dấu phẩy động, 10 bit.
const FORMATS: [wgpu::TextureFormat; 6] = [
    wgpu::TextureFormat::Bgra8UnormSrgb,
    wgpu::TextureFormat::Rgba8UnormSrgb,
    wgpu::TextureFormat::Bgra8Unorm,
    wgpu::TextureFormat::Rgba8Unorm,
    wgpu::TextureFormat::Rgba16Float,
    wgpu::TextureFormat::Rgb10a2Unorm,
];

/// Kiểu bề mặt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Nhận `copy_texture_to_texture`.
    Copy,
    /// Chỉ là đích vẽ.
    Blit,
    /// Chỉ là đích vẽ, alpha không nhân trước.
    Post,
}

const KINDS: [Kind; 3] = [Kind::Copy, Kind::Blit, Kind::Post];

/// Việc xảy ra trong một lần thử khung.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Turn {
    Draw,
    /// Cửa sổ thu nhỏ: cỡ 0.
    Hidden,
    /// Bề mặt mất hoặc lỗi thời: không có texture để vẽ.
    NoSurface,
    /// Lệnh của khung hỏng, không lệnh nào chạy.
    Fails,
}

/// Một khung của cửa sổ.
#[derive(Clone, Copy)]
struct Shot<'a> {
    list: &'a DisplayList,
    size: (u32, u32),
    scale: f32,
    clear: Color,
}

/// Kết quả một lần thử.
struct Shown {
    /// Byte của bề mặt; `None`: không có khung, hoặc khung lỗi.
    image: Option<Vec<u8>>,
    work: FrameWork,
    /// Đích trung gian không vừa ngân sách.
    refused: bool,
    /// Lỗi GPU của khung.
    error: Option<String>,
    /// Hình bị bỏ vì ngân sách trong khung.
    dropped: u64,
    /// Phần giữ vượt trần sau khung (`FrameOutcome::ResourceExhausted`).
    over: bool,
}

/// Bộ vẽ của một cửa sổ, không có cửa sổ.
struct Side {
    device: wgpu::Device,
    queue: wgpu::Queue,
    gpu: Gpu,
    post: Option<PostMultipliedOutput>,
    kind: Kind,
    format: wgpu::TextureFormat,
    attempt: u64,
}

impl Side {
    fn new(
        (device, queue): &(wgpu::Device, wgpu::Queue),
        retained: bool,
        kind: Kind,
        format: wgpu::TextureFormat,
    ) -> Self {
        let mut gpu = Gpu::new(device.clone(), queue.clone(), format).expect("bộ vẽ");
        gpu.retained.set_enabled(retained).expect("cờ");
        let post = (kind == Kind::Post)
            .then(|| PostMultipliedOutput::new(device, format).expect("PostMultiplied"));
        Self {
            device: device.clone(),
            queue: queue.clone(),
            gpu,
            post,
            kind,
            format,
            attempt: 0,
        }
    }

    fn bytes(&self, (w, h): (u32, u32)) -> u64 {
        let pixel = self.format.block_copy_size(None).expect("byte mỗi pixel");
        u64::from(w) * u64::from(h) * u64::from(pixel)
    }

    /// Texture mà bề mặt đưa ra cho một khung.
    fn surface(&self, size: (u32, u32)) -> wgpu::Texture {
        let supported = match self.kind {
            Kind::Copy => wgpu::TextureUsages::all(),
            Kind::Blit | Kind::Post => wgpu::TextureUsages::RENDER_ATTACHMENT,
        };
        // Như `Renderer`: cờ tắt thì bề mặt không xin thêm gì.
        let usage = if self.gpu.retained.enabled() {
            surface_usage(supported, self.post.is_some())
        } else {
            wgpu::TextureUsages::RENDER_ATTACHMENT
        };
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("surface stand-in"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: usage | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    /// Một lần thử khung, theo thứ tự của `Renderer::render`.
    fn frame(&mut self, turn: Turn, shot: Shot<'_>, text: Option<&mut TextSystem>) -> Shown {
        let level = ProfileLevel::Counters;
        self.frame_at(level, turn, shot, text)
    }

    fn frame_at(
        &mut self,
        level: ProfileLevel,
        turn: Turn,
        shot: Shot<'_>,
        text: Option<&mut TextSystem>,
    ) -> Shown {
        self.attempt += 1;
        let health = self.gpu.textures.health();
        begin_attempt(&mut self.gpu, &health, self.attempt, level);
        self.gpu.begin_window_scene();
        let mut shown = Shown {
            image: None,
            work: FrameWork::default(),
            refused: false,
            error: None,
            dropped: 0,
            over: false,
        };
        if turn == Turn::Hidden {
            shown.work = self.gpu.end_attempt();
            return shown;
        }
        self.gpu.open_texture_attempt();
        // `Renderer::apply_config`.
        if let Some(post) = &mut self.post {
            post.resized(shot.size, &mut self.gpu.acct);
        }
        self.gpu.acct.surface_bytes = 3 * self.bytes(shot.size);
        if turn == Turn::Fails {
            arm(Stage::Submit, FrameFault::Validation, health);
        }
        let over_budget = |gpu: &Gpu| gpu.acct.diagnostics.over_budget;
        let before = over_budget(&self.gpu);
        let device = self.device.clone();
        let (drawn, errors) = with_frame_scopes(&device, || self.draw(turn, shot, text));
        disarm();
        let failed = errors.out_of_memory || errors.validation.is_some();
        settle_frame(&mut self.gpu, self.post.as_mut(), failed);
        shown.dropped = over_budget(&self.gpu) - before;
        shown.over = self.gpu.acct.gpu_over_budget(self.gpu.gpu_bytes_held());
        shown.work = self.gpu.end_attempt();
        shown.error = errors.validation;
        match drawn {
            Ok(Some(target)) if !failed => shown.image = Some(self.read(&target)),
            Ok(_) => {}
            Err(()) => shown.refused = true,
        }
        shown
    }

    /// `Renderer::prepare_and_draw`. `Err`: khung bị từ chối; `Ok(None)`: bề mặt không có texture.
    fn draw(
        &mut self,
        turn: Turn,
        shot: Shot<'_>,
        text: Option<&mut TextSystem>,
    ) -> Result<Option<wgpu::Texture>, ()> {
        let Shot {
            list,
            size,
            scale,
            clear,
        } = shot;
        let target = self.surface(size);
        acquire_within_budget(&mut self.gpu, self.post.as_mut(), size, || ()).map_err(|_| ())?;
        if turn == Turn::NoSurface {
            return Ok(None);
        }
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let gpu = &mut self.gpu;
        match &mut self.post {
            None => {
                gpu.draw_to_surface(&view, &target, clear, list, text, scale, size);
            }
            Some(post) => {
                post.draw(gpu, &view, size, clear, list, text, scale, size)
                    .ok_or(())?;
            }
        }
        gpu.submit_frame(&Instant::now);
        Ok(Some(target))
    }

    /// Byte của `texture`, chờ GPU xong.
    fn read(&self, texture: &wgpu::Texture) -> Vec<u8> {
        let (w, h) = (texture.width(), texture.height());
        let row = (self.bytes((w, 1)) as usize).next_multiple_of(256);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: row as u64 * u64::from(h),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row as u32),
                    rows_per_image: Some(h),
                },
            },
            texture.size(),
        );
        self.queue.submit([encoder.finish()]);
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, |r| r.expect("map"));
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        let used = self.bytes((w, 1)) as usize;
        let mapped = buffer.slice(..).get_mapped_range().expect("mapped");
        mapped
            .chunks(row)
            .flat_map(|r| r[..used].to_vec())
            .collect()
    }
}

/// Bộ vẽ cờ bật và bộ vẽ cờ tắt trên cùng device.
struct Pair {
    sides: [Side; 2],
}

impl Pair {
    fn new(gpu: &(wgpu::Device, wgpu::Queue), kind: Kind, format: wgpu::TextureFormat) -> Self {
        Self {
            sides: [true, false].map(|retained| Side::new(gpu, retained, kind, format)),
        }
    }

    /// Một lần thử ở cả hai bên; trả việc của bên có `R`. Ảnh khác nhau thì panic.
    fn turn(&mut self, turn: Turn, shot: Shot<'_>) -> FrameWork {
        let [on, off] = self.sides.each_mut().map(|s| s.frame(turn, shot, None));
        assert_eq!(on.error.is_some(), turn == Turn::Fails, "{:?}", on.error);
        assert!(!on.refused && !off.refused, "khung bị từ chối");
        assert!(on.image == off.image, "{turn:?}: khác ảnh vẽ thẳng");
        on.work
    }
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

/// Một hình trắng nhỏ ở hoành độ `x`.
fn mark(x: f32) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(rect(x, 4.0, 3.0, 3.0), Color::WHITE));
    list
}

fn shot(list: &DisplayList) -> Shot<'_> {
    Shot {
        list,
        size: (64, 48),
        scale: 1.0,
        clear: Color::rgb(0.2, 0.3, 0.4),
    }
}

/// Số khung theo đường, và theo cách đưa `R` lên đích.
#[derive(Debug, Default, Clone, Copy)]
struct Paths {
    partial: u32,
    copy_only: u32,
    full: u32,
    direct: u32,
    no_room: u32,
    refused: u32,
    failed: u32,
    skipped: u32,
    outputs: (u64, u64),
}

/// Chạy chuỗi `steps` khung của hạt `seed`, xen đổi cỡ, đổi DPI, thu nhỏ, mất bề mặt, khung lỗi và đổi màu nền. `Err`: khung
/// đầu tiên sai. `tight`: thỉnh thoảng đổi ngân sách chung sang một mức quanh phần đang giữ.
fn run(
    gpu: &(wgpu::Device, wgpu::Queue),
    kind: Kind,
    seed: u64,
    steps: usize,
    tight: bool,
    paths: &mut Paths,
) -> Result<(), String> {
    let format = FORMATS[seed as usize % FORMATS.len()];
    let msaa = if seed % 5 == 4 { Msaa::Auto } else { Msaa::Off };
    let mut script = Script::new(seed);
    let mut sides = Pair::new(gpu, kind, format).sides.map(|mut side| {
        side.gpu.set_msaa(msaa);
        let texture = side.gpu.create_texture_blocking(&texels(40));
        let mesh = side.gpu.create_mesh(&cube(1.0)).expect("mesh");
        let text = TextSystem::with_font_data(script.font.to_vec()).expect("font");
        (side, texture.expect("texture"), mesh, text)
    });
    let mut scale = [1.0, 1.25, 2.0][(seed % 3) as usize];
    let mut grow = (0, 0);
    let mut clear = script.clear;
    for step in 0..steps {
        let size = (
            (260.0 * scale) as u32 + grow.0,
            (200.0 * scale) as u32 + grow.1,
        );
        let mut turn = Turn::Draw;
        let mut change = "";
        if step > 0 {
            match script.rng.below(24) {
                0 | 1 => turn = Turn::Hidden,
                2 | 3 => turn = Turn::NoSurface,
                4 => turn = Turn::Fails,
                5 => {
                    grow = [(0, 0), (13, 5), (31, 0)][script.rng.below(3)];
                    change = "đổi cỡ, ";
                }
                6 => {
                    scale = [1.0, 1.25, 2.0][script.rng.below(3)];
                    change = "đổi DPI, ";
                }
                7 => {
                    let rng = &mut script.rng;
                    let mut part = || rng.range(0.0, 1.0);
                    clear = Color::new(part(), part(), part(), part());
                    change = "đổi nền, ";
                }
                _ => {}
            }
        }
        if tight && step > 0 && script.rng.chance(1, 4) {
            // Phần giữ của bộ vẽ thẳng, trừ một ít tới thừa cho `R`.
            let one = sides[1].0.bytes(size);
            let base = sides[1].0.gpu.gpu_bytes_held();
            let room = script.rng.below(5 * one as usize / 2) as u64;
            let budget = ResourceBudget::new(base - one / 8 + room, 1 << 30);
            for (side, ..) in &mut sides {
                side.gpu.acct.budget = budget;
            }
        }
        let (name, shade) = script.step(step == 0);
        if let Some(shade) = shade {
            for (side, texture, ..) in &mut sides {
                // Ngân sách chật thì lần cập nhật có thể bị từ chối, ở cả hai bên hay chỉ một bên: khi đó bỏ chuỗi còn lại.
                let done = side
                    .gpu
                    .update_texture_blocking(*texture, (0, 0), &texels(shade));
                if tight && done.is_err() {
                    return Ok(());
                }
                done.expect("update");
            }
        }
        let [on, off] = sides.each_mut().map(|(side, texture, mesh, text)| {
            let (texture, mesh): (TextureHandle, MeshHandle) = (*texture, *mesh);
            let list = script.list(texture, mesh);
            let shot = Shot {
                list: &list,
                size,
                scale,
                clear,
            };
            side.frame(turn, shot, Some(text))
        });
        let at = format!(
            "{kind:?} {format:?} hạt {seed} khung {step} ({change}{name}, {turn:?}, {size:?}, scale {scale}, {msaa:?}, {:?})",
            on.work.render_path
        );
        if on.refused && !off.refused {
            return Err(format!("{at}: `R` làm khung bị từ chối"));
        }
        if on.over && !off.over {
            return Err(format!("{at}: `R` làm phần giữ vượt trần"));
        }
        if off.refused {
            paths.refused += 1;
            continue;
        }
        match turn {
            Turn::Hidden | Turn::NoSurface => {
                paths.skipped += 1;
                continue;
            }
            Turn::Fails => {
                paths.failed += 1;
                if on.error.is_none() || off.error.is_none() {
                    return Err(format!("{at}: lỗi tiêm không tới khung"));
                }
                continue;
            }
            Turn::Draw => {}
        }
        if let Some(error) = on.error.as_ref().or(off.error.as_ref()) {
            return Err(format!("{at}: lỗi GPU {error}"));
        }
        if on.dropped > off.dropped {
            return Err(format!("{at}: `R` làm mất hình"));
        }
        // Bộ vẽ thẳng bỏ hình vì ngân sách mà bộ vẽ kia giữ được thì hai ảnh không so được.
        if on.dropped == off.dropped && on.image != off.image {
            return Err(format!("{at}: khác ảnh vẽ thẳng"));
        }
        match on.work.render_path {
            Some(RetainedPartial) => paths.partial += 1,
            Some(RetainedCopyOnly) => paths.copy_only += 1,
            Some(RetainedFull) => paths.full += 1,
            _ => paths.direct += 1,
        }
        paths.no_room += u32::from(on.work.direct_reason == Some(DirectReason::NoBudget));
    }
    let (copied, blitted) = sides[0].0.gpu.scene_output.outputs;
    paths.outputs.0 += copied;
    paths.outputs.1 += blitted;
    Ok(())
}

const SEEDS: u64 = 12;
const STEPS: usize = 30;

/// Mọi hạt của một kiểu bề mặt.
fn run_kind(gpu: &(wgpu::Device, wgpu::Queue), kind: Kind, tight: bool) -> Result<Paths, String> {
    let mut paths = Paths::default();
    for seed in 0..SEEDS {
        run(gpu, kind, seed, STEPS, tight, &mut paths)?;
    }
    eprintln!("{kind:?}, ngân sách chật {tight}: {paths:?}");
    Ok(paths)
}

/// Oracle của một kiểu bề mặt: mọi đường và mọi biến cố đều phải thật sự xảy ra, và `R` lên đích đúng cách của kiểu đó.
fn check_kind(kind: Kind) {
    let _gpu = test_gpu();
    let Some(gpu) = software_device() else {
        return;
    };
    let paths = run_kind(&gpu, kind, false).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        paths.partial > 60 && paths.copy_only > 15 && paths.full > 20 && paths.direct > 5,
        "{paths:?}"
    );
    assert!(paths.failed > 3 && paths.skipped > 20, "{paths:?}");
    let (copied, blitted) = paths.outputs;
    if kind == Kind::Blit {
        assert!(copied == 0 && blitted > 100, "{paths:?}");
    } else {
        // `PostMultiplied`: chép vào đích trung gian.
        assert!(copied > 100 && blitted == 0, "{paths:?}");
    }
}

#[test]
fn frames_copied_to_the_surface_equal_direct_frames() {
    check_kind(Kind::Copy);
}

#[test]
fn frames_blitted_to_the_surface_equal_direct_frames() {
    check_kind(Kind::Blit);
}

#[test]
fn frames_of_a_post_multiplied_surface_equal_direct_frames() {
    check_kind(Kind::Post);
}

/// Ngân sách chật: `R` nhường chỗ, không khung nào bị từ chối, mất hình hay vượt trần vì nó.
#[test]
fn a_tight_budget_costs_the_scene_and_nothing_else() {
    let _gpu = test_gpu();
    let Some(gpu) = software_device() else {
        return;
    };
    for kind in [Kind::Blit, Kind::Post] {
        let paths = run_kind(&gpu, kind, true).unwrap_or_else(|e| panic!("{e}"));
        assert!(paths.partial > 10 && paths.no_room > 5, "{paths:?}");
    }
}

/// Khung của phép kiểm ô 3D: nền, ô A và ô B (mỗi ô một lưới), một dải 2D đè lên ô A và lấn ra ngoài mép trái của nó, một dấu
/// ngoài cả hai ô. Mỗi phần một segment.
fn cells_list([a, b]: [MeshHandle; 2], turn: f32, dot: Color) -> DisplayList {
    let fill = |at, color| {
        let mut list = DisplayList::new();
        list.push_rect(RectPrimitive::new(at, color));
        list
    };
    let cell = |mesh, at, turn| {
        let mut list = DisplayList::new();
        list.push(scene3d(small_scene(mesh, at, turn)));
        list
    };
    let parts = [
        fill(rect(0.0, 0.0, 128.0, 96.0), Color::rgb(0.2, 0.3, 0.4)),
        cell(a, rect(8.0, 12.0, 30.0, 26.0), turn),
        cell(b, rect(50.0, 12.0, 30.0, 26.0), 0.3),
        fill(rect(3.0, 22.0, 18.0, 5.0), Color::rgb(0.85, 0.2, 0.25)),
        fill(rect(60.0, 60.0, 8.0, 8.0), dot),
    ];
    let mut list = DisplayList::new();
    for (key, part) in parts.into_iter().enumerate() {
        list.push_segment(SegmentPrimitive::new(SegmentKey(key as u64), part));
    }
    list
}

/// Ô 3D qua bốn đường của cửa sổ: mỗi khung bằng từng byte khung của bộ vẽ cờ tắt, và đúng số ô có pass (D và F: cả hai; P: chỉ
/// ô nằm trong vùng hỏng; C: không ô nào). `Err`: khung đầu tiên sai.
fn cells_on_every_path(
    gpu: &(wgpu::Device, wgpu::Queue),
    kind: Kind,
    format: wgpu::TextureFormat,
    msaa: Msaa,
    scale: f32,
) -> Result<(), String> {
    let mut sides = Pair::new(gpu, kind, format).sides.map(|mut side| {
        side.gpu.set_msaa(msaa);
        let mut mesh = || side.gpu.create_mesh(&cube(1.0)).expect("mesh");
        let meshes = [mesh(), mesh()];
        (side, meshes)
    });
    let (green, white) = (Color::rgb(0.1, 0.8, 0.2), Color::WHITE);
    let px = |v: f32| (v * scale) as u32;
    let (small, wide) = ((px(128.0), px(96.0)), (px(144.0), px(96.0)));
    let mut before = None;
    // (tên, góc camera ô A, màu dấu, cỡ, huỷ lưới của ô B trước khung, việc, đường, số ô có pass, ảnh phải đổi)
    for (name, turn, dot, size, destroy, event, path, drawn, changed) in [
        (
            "đầu",
            0.2,
            green,
            small,
            false,
            Turn::Draw,
            RetainedFull,
            2,
            true,
        ),
        (
            "không đổi",
            0.2,
            green,
            small,
            false,
            Turn::Draw,
            RetainedCopyOnly,
            0,
            false,
        ),
        (
            "camera",
            0.9,
            green,
            small,
            false,
            Turn::Draw,
            RetainedPartial,
            1,
            true,
        ),
        (
            "dấu",
            0.9,
            white,
            small,
            false,
            Turn::Draw,
            RetainedPartial,
            0,
            true,
        ),
        (
            "khung lỗi",
            0.4,
            white,
            small,
            false,
            Turn::Fails,
            RetainedPartial,
            1,
            false,
        ),
        (
            "sau lỗi",
            0.4,
            white,
            small,
            false,
            Turn::Draw,
            RetainedFull,
            2,
            true,
        ),
        (
            "huỷ lưới",
            0.4,
            white,
            small,
            true,
            Turn::Draw,
            RetainedPartial,
            1,
            true,
        ),
        (
            "đổi cỡ",
            0.4,
            white,
            wide,
            false,
            Turn::Draw,
            Direct,
            2,
            true,
        ),
        (
            "cỡ mới",
            0.4,
            white,
            wide,
            false,
            Turn::Draw,
            RetainedFull,
            2,
            false,
        ),
        (
            "chép",
            0.4,
            white,
            wide,
            false,
            Turn::Draw,
            RetainedCopyOnly,
            0,
            false,
        ),
    ] {
        // Lớp chính nhiều mẫu thì không đi P (ADR 0015 QĐ-10): F thay chỗ, vẽ cả hai ô.
        let (path, drawn) = match path {
            RetainedPartial if msaa == Msaa::X4 => (RetainedFull, 2),
            _ => (path, drawn),
        };
        let at = format!("{kind:?} {format:?} {msaa:?} scale {scale}, {name}");
        let [on, off] = sides.each_mut().map(|(side, meshes)| {
            if destroy {
                side.gpu.destroy_mesh(meshes[1]).expect("destroy");
            }
            let list = cells_list(*meshes, turn, dot);
            let clear = Color::BLACK;
            let shot = Shot {
                list: &list,
                size,
                scale,
                clear,
            };
            side.frame(event, shot, None)
        });
        if on.refused || off.refused || on.dropped + off.dropped != 0 {
            return Err(format!("{at}: khung bị từ chối hay mất hình"));
        }
        if on.image != off.image {
            return Err(format!("{at}: khác ảnh vẽ thẳng"));
        }
        let failed = event == Turn::Fails;
        if [&on, &off].map(|s| (s.error.is_some(), s.image.is_none())) != [(failed, failed); 2] {
            return Err(format!("{at}: lỗi {:?}, {:?}", on.error, off.error));
        }
        let counts = sides.each_ref().map(|(side, _)| side.gpu.scene_counts);
        let have = (on.work.render_path, counts.map(|c| c.drawn));
        if have != (Some(path), [drawn, 2]) {
            return Err(format!("{at}: {have:?}, cần {path:?} và {drawn} ô"));
        }
        if counts.iter().any(|c| c.skipped + c.degraded != 0) {
            return Err(format!("{at}: ô bị bỏ hay hạ mẫu: {counts:?}"));
        }
        if !failed {
            if changed == (on.image == before) {
                return Err(format!("{at}: ảnh đổi hay không là sai"));
            }
            before = on.image;
        }
    }
    Ok(())
}

/// Mọi kiểu bề mặt, mọi định dạng, ba mức mẫu, hai scale.
#[test]
fn cells_3d_equal_direct_frames_on_every_window_path() {
    let _gpu = test_gpu();
    let Some(gpu) = software_device() else {
        return;
    };
    for kind in KINDS {
        for (i, format) in FORMATS.into_iter().enumerate() {
            let msaa = [Msaa::Off, Msaa::Auto, Msaa::X4][i % 3];
            let scale = [1.0, 1.25][i / 3];
            cells_on_every_path(&gpu, kind, format, msaa, scale).unwrap_or_else(|e| panic!("{e}"));
        }
    }
}

/// Phép kiểm trên bắt được ô nằm trong vùng hỏng mà không vẽ lại, và vùng hỏng bị thiếu.
#[test]
fn a_3d_cell_left_stale_in_a_window_is_caught() {
    let _gpu = test_gpu();
    let Some(gpu) = software_device() else {
        return;
    };
    for mutation in [
        PartialMutation::KeepOldViewports,
        PartialMutation::SkipLastRegion,
    ] {
        for kind in KINDS {
            PARTIAL_MUTATION.with(|c| c.set(mutation));
            let result = cells_on_every_path(&gpu, kind, FORMATS[0], Msaa::Auto, 1.0);
            PARTIAL_MUTATION.with(|c| c.set(PartialMutation::None));
            let error = result.expect_err("đột biến phải bị bắt");
            assert!(error.contains("khác ảnh"), "{mutation:?}: {error}");
        }
    }
}

/// Lần thử không vẽ (thu nhỏ, mất bề mặt) giữ `R`; khung lỗi, đổi cỡ và đổi DPI thì không dùng lại nội dung cũ.
#[test]
fn window_events_move_the_scene_as_the_adr_says() {
    let _gpu = test_gpu();
    let Some(gpu) = software_device() else {
        return;
    };
    let (a, b) = (mark(4.0), mark(20.0));
    for kind in KINDS {
        let mut pair = Pair::new(&gpu, kind, FORMATS[0]);
        let mut step = |turn, shot: Shot<'_>, path: Option<RenderPath>, state| {
            let work = pair.turn(turn, shot);
            assert_eq!(work.render_path, path, "{kind:?} {turn:?}");
            assert_eq!(work.scene_target, state, "{kind:?} {turn:?} {path:?}");
        };
        let valid = SceneState::Valid;
        step(Turn::Draw, shot(&a), Some(RetainedFull), valid);
        step(Turn::Draw, shot(&a), Some(RetainedCopyOnly), valid);
        step(Turn::Hidden, shot(&a), None, valid);
        step(Turn::NoSurface, shot(&b), None, valid);
        // Thay đổi của khung bị bỏ vẫn nằm trong damage của khung này.
        step(Turn::Draw, shot(&b), Some(RetainedPartial), valid);
        step(
            Turn::Fails,
            shot(&a),
            Some(RetainedPartial),
            SceneState::Stale,
        );
        step(Turn::Draw, shot(&a), Some(RetainedFull), valid);
        let dpi = Shot {
            scale: 1.5,
            ..shot(&a)
        };
        step(Turn::Draw, dpi, Some(RetainedFull), valid);
        step(Turn::Draw, dpi, Some(RetainedCopyOnly), valid);
        let wide = Shot {
            size: (80, 48),
            ..dpi
        };
        step(Turn::Draw, wide, Some(Direct), SceneState::Absent);
        step(Turn::Draw, wide, Some(RetainedFull), valid);
        step(Turn::Draw, wide, Some(RetainedCopyOnly), valid);
    }
}

/// Nhóm tứ giác trên cửa sổ có `R`: đổi camera, đổi màu, đổi hình và huỷ nhóm đều tới màn hình, ở cả bốn đường D, F, P, C.
#[test]
fn quad_groups_reach_the_window_on_every_path() {
    let _gpu = test_gpu();
    let Some(gpu) = software_device() else {
        return;
    };
    type Change = fn(&mut Gpu, QuadGroupHandle);
    let keep: Change = |_, _| {};
    let recolor: Change = |gpu, group| {
        let colors = [Color::WHITE; 3];
        gpu.set_quad_colors(group, 5, &colors).expect("màu");
    };
    let reshape: Change = |gpu, group| {
        let quads = [Quad::new([0.0, 0.0], [9.0, 5.0], Color::BLACK); 2];
        gpu.update_quads(group, 5, &quads).expect("hình");
    };
    let destroy: Change = |gpu, group| gpu.destroy_quads(group).expect("huỷ");
    // Ô nhỏ hơn `T_partial` của khung 64 × 48, và ô lớn bằng khung.
    let (small, whole) = (rect(8.0, 8.0, 24.0, 16.0), rect(0.0, 0.0, 64.0, 48.0));
    let quads: Vec<Quad> = (0..12)
        .map(|i| {
            let center = [f64::from(i % 4) * 7.0 - 10.0, f64::from(i / 4) * 6.0 - 6.0];
            let color = Color::rgb(i as f32 / 12.0, 0.8, 0.3);
            Quad::new(center, [6.0, 4.0], color).with_rotation(i as f32 * 0.4)
        })
        .collect();
    for kind in KINDS {
        for msaa in [Msaa::Off, Msaa::X4] {
            // Vẽ một phần chỉ có ở 1 mẫu; nhiều mẫu thì vẽ đủ vào `R`.
            let part = if msaa == Msaa::Off {
                RetainedPartial
            } else {
                RetainedFull
            };
            // (ô, dịch camera, thay đổi, đường, ảnh có đổi so với khung trước).
            let steps = [
                (small, 0.0, keep, RetainedFull, true),
                (small, 0.0, keep, RetainedCopyOnly, false),
                (small, 0.0, recolor, part, true),
                (small, 0.0, keep, RetainedCopyOnly, false),
                (small, 3.0, keep, part, true),
                (small, 3.0, reshape, part, true),
                (small, 3.0, keep, RetainedCopyOnly, false),
                // Bốn khung damage lớn liền nhau: khung thứ tư vẽ thẳng.
                (whole, 0.0, keep, RetainedFull, true),
                (whole, 2.0, keep, RetainedFull, true),
                (whole, 4.0, keep, RetainedFull, true),
                (whole, 6.0, keep, Direct, true),
                (whole, 6.0, recolor, Direct, true),
                // `R` đã cũ: vẽ đủ lại dù danh sách không đổi.
                (whole, 6.0, keep, RetainedFull, false),
                (whole, 6.0, keep, RetainedCopyOnly, false),
                (small, 6.0, keep, RetainedFull, true),
                (small, 6.0, keep, RetainedCopyOnly, false),
                (small, 6.0, destroy, part, true),
                (small, 6.0, keep, RetainedCopyOnly, false),
            ];
            let mut sides = Pair::new(&gpu, kind, FORMATS[0]).sides.map(|mut side| {
                side.gpu.set_msaa(msaa);
                let group = side.gpu.create_quads(&quads).expect("nhóm");
                (side, group)
            });
            let mut before: Option<Vec<u8>> = None;
            for (i, (view, shift, change, path, moved)) in steps.into_iter().enumerate() {
                let [on, off] = sides.each_mut().map(|(side, group)| {
                    change(&mut side.gpu, *group);
                    let camera = Camera2d::new([shift, 0.0], 1.0).with_rotation(0.2);
                    let mut list = mark(20.0);
                    list.push_quads(QuadGroupPrimitive::new(*group, view, camera));
                    side.frame(Turn::Draw, shot(&list), None)
                });
                let at = format!("{kind:?} {msaa:?} bước {i}");
                assert_eq!((&on.error, &off.error), (&None, &None), "{at}");
                assert_eq!(on.work.render_path, Some(path), "{at}");
                assert!(
                    on.image.is_some() && on.image == off.image,
                    "{at}: khác ảnh vẽ thẳng"
                );
                assert_eq!(on.image != before, moved, "{at}: ảnh đổi");
                before = on.image;
            }
        }
    }
}

/// Khung có cả bản đồ và hai ô 3D trên cửa sổ có `R`: bản đồ nằm dưới ô A và lấn ra ngoài nó, ô B đứng riêng, mỗi thứ một
/// segment. Mỗi khung bằng từng
/// byte khung vẽ thẳng, đi đúng đường, và chỉ ô nằm trong vùng hỏng có pass 3D.
#[test]
fn a_map_and_3d_cells_reach_the_window_on_every_path() {
    #[derive(Clone, Copy, PartialEq)]
    enum Change {
        Keep,
        Recolor,
        Reshape,
        DropMesh,
        DropMap,
    }
    use Change::{DropMap, DropMesh, Keep, Recolor, Reshape};
    let _gpu = test_gpu();
    let Some(gpu) = software_device() else {
        return;
    };
    let quads: Vec<Quad> = (0..12)
        .map(|i| {
            let center = [
                f64::from(i % 4) * 9.0 - 13.0,
                f64::from(i / 4) * 10.0 - 10.0,
            ];
            let color = Color::rgb(i as f32 / 12.0, 0.8, 0.3);
            Quad::new(center, [8.0, 9.0], color).with_rotation(i as f32 * 0.4)
        })
        .collect();
    // (thay đổi, dịch bản đồ, góc camera ô B, khung lỗi, đường ở 1 mẫu, số ô có pass ở đường đó, ảnh đổi).
    let steps = [
        (Keep, 0.0, 0.3, false, RetainedFull, 2, true),
        (Keep, 0.0, 0.3, false, RetainedCopyOnly, 0, false),
        (Recolor, 0.0, 0.3, false, RetainedPartial, 1, true),
        (Keep, 3.0, 0.3, false, RetainedPartial, 1, true),
        (Reshape, 3.0, 0.3, false, RetainedPartial, 1, true),
        (Keep, 3.0, 0.9, false, RetainedPartial, 1, true),
        (Keep, 3.0, 0.9, false, RetainedCopyOnly, 0, false),
        (Keep, 5.0, 0.9, true, RetainedPartial, 1, false),
        (Keep, 5.0, 0.9, false, RetainedFull, 2, true),
        (DropMesh, 5.0, 0.9, false, RetainedPartial, 1, true),
        (DropMap, 5.0, 0.9, false, RetainedPartial, 1, true),
        (Keep, 5.0, 0.9, false, RetainedCopyOnly, 0, false),
    ];
    for kind in KINDS {
        for msaa in [Msaa::Off, Msaa::X4] {
            let mut sides = Pair::new(&gpu, kind, FORMATS[0]).sides.map(|mut side| {
                side.gpu.set_msaa(msaa);
                let group = side.gpu.create_quads(&quads).expect("nhóm");
                let mut mesh = || side.gpu.create_mesh(&cube(1.0)).expect("lưới");
                let meshes = [mesh(), mesh()];
                (side, group, meshes)
            });
            let mut before: Option<Vec<u8>> = None;
            for (i, (change, shift, turn, fails, path, drawn, moved)) in
                steps.into_iter().enumerate()
            {
                // Vẽ một phần chỉ có ở 1 mẫu; nhiều mẫu thì vẽ đủ vào `R`, cả hai ô.
                let (path, drawn) = match (msaa, path) {
                    (Msaa::X4, RetainedPartial) => (RetainedFull, 2),
                    _ => (path, drawn),
                };
                let at = format!("{kind:?} {msaa:?} bước {i}");
                let [on, off] = sides.each_mut().map(|(side, group, [a, b])| {
                    let gpu = &mut side.gpu;
                    match change {
                        Keep => {}
                        Recolor => gpu.set_quad_colors(*group, 5, &[Color::WHITE; 3]).unwrap(),
                        Reshape => {
                            let quad = Quad::new([-12.0, 0.0], [9.0, 5.0], Color::BLACK);
                            gpu.update_quads(*group, 0, &[quad; 2]).unwrap();
                        }
                        DropMesh => gpu.destroy_mesh(*a).unwrap(),
                        DropMap => gpu.destroy_quads(*group).unwrap(),
                    }
                    let camera = Camera2d::new([shift, 0.0], 1.0).with_rotation(0.2);
                    let view = rect(4.0, 8.0, 40.0, 34.0);
                    let mut parts = [(); 3].map(|()| DisplayList::new());
                    parts[0].push_quads(QuadGroupPrimitive::new(*group, view, camera));
                    let at = [rect(8.0, 12.0, 30.0, 26.0), rect(80.0, 50.0, 30.0, 26.0)];
                    parts[1].push(scene3d(small_scene(*a, at[0], 0.3)));
                    parts[2].push(scene3d(small_scene(*b, at[1], turn)));
                    let mut list = DisplayList::new();
                    for (key, part) in parts.into_iter().enumerate() {
                        list.push_segment(SegmentPrimitive::new(SegmentKey(key as u64), part));
                    }
                    let shot = Shot {
                        size: (128, 96),
                        ..shot(&list)
                    };
                    let turn = if fails { Turn::Fails } else { Turn::Draw };
                    let shown = side.frame(turn, shot, None);
                    (shown, side.gpu.scene_counts.drawn)
                });
                assert_eq!(on.0.work.render_path, Some(path), "{at}");
                assert_eq!((on.1, off.1), (drawn, 2), "{at}: ô có pass 3D");
                if fails {
                    assert!(on.0.image.is_none() && off.0.image.is_none(), "{at}");
                    continue;
                }
                assert_eq!((&on.0.error, &off.0.error), (&None, &None), "{at}");
                assert!(
                    on.0.image.is_some() && on.0.image == off.0.image,
                    "{at}: khác ảnh vẽ thẳng"
                );
                assert_eq!(on.0.image != before, moved, "{at}: ảnh đổi");
                before = on.0.image;
            }
        }
    }
}

/// Byte của nhóm đã huỷ về sổ ở đầu lần thử khung kế tiếp sau khi GPU xong, như texture.
#[test]
fn a_destroyed_quad_group_returns_its_bytes_at_the_next_attempt() {
    let _gpu = test_gpu();
    let Some(gpu) = software_device() else {
        return;
    };
    let mut side = Side::new(&gpu, true, Kind::Copy, FORMATS[0]);
    let quad = Quad::new([0.0, 0.0], [4.0, 4.0], Color::WHITE);
    let group = side.gpu.create_quads(&[quad; 10]).expect("nhóm");
    let list = mark(4.0);
    side.frame(Turn::Draw, shot(&list), None);
    side.gpu.destroy_quads(group).expect("huỷ");
    // Khung này gửi mốc; `read` chờ GPU xong nên mốc đã tới.
    side.frame(Turn::Draw, shot(&list), None);
    assert_eq!(side.gpu.quads.bytes(), 280, "chưa ai rút tiến độ");
    side.gpu.open_texture_attempt();
    assert_eq!(side.gpu.quads.bytes(), 0);
}

/// Mất GPU khi cửa sổ thu nhỏ: `R` được thả ngay ở lần thử đó, dù nó không vẽ gì.
fn a_lost_device_while_hidden() -> Option<bool> {
    let gpu = software_device()?;
    let mut side = Side::new(&gpu, true, Kind::Copy, FORMATS[0]);
    let list = mark(4.0);
    side.frame(Turn::Draw, shot(&list), None);
    assert!(side.gpu.targets.scene_bytes() > 0);
    lose(&gpu.0, &side.gpu.textures.health());
    let shown = side.frame(Turn::Hidden, shot(&list), None);
    Some(shown.work.scene_target == SceneState::Absent && side.gpu.targets.scene_bytes() == 0)
}

/// Đích trung gian cỡ mới chỉ vừa khi `R` cỡ cũ nhường chỗ. `true`: khung được vẽ.
fn a_larger_staging_needs_the_room_of_the_scene(gpu: &(wgpu::Device, wgpu::Queue)) -> bool {
    let mut side = Side::new(gpu, true, Kind::Post, FORMATS[0]);
    let list = mark(4.0);
    let old = shot(&list);
    side.frame(Turn::Draw, old, None);
    let new = Shot {
        size: (128, 48),
        ..old
    };
    let scene = side.gpu.targets.scene_bytes();
    assert_eq!(scene, side.bytes(old.size));
    // Bề mặt (3 ảnh) và đích trung gian đổi cỡ; phần còn lại như cũ.
    let rest = side.gpu.gpu_bytes_held() - scene - 4 * side.bytes(old.size);
    let room = rest + 4 * side.bytes(new.size) + scene / 2;
    side.gpu.acct.budget = ResourceBudget::new(room, 1 << 30);
    let shown = side.frame(Turn::Draw, new, None);
    assert_eq!(shown.error, None);
    !shown.refused && shown.image.is_some()
}

/// Texture màu xoá hỏng trong một khung P: khung lỗi đó không được làm hỏng khung P sau. Trả lỗi của khung P sau.
fn after_a_broken_clear_color(gpu: &(wgpu::Device, wgpu::Queue)) -> Option<String> {
    let mut side = Side::new(gpu, true, Kind::Copy, FORMATS[0]);
    let (a, b) = (mark(4.0), mark(20.0));
    side.frame(Turn::Draw, shot(&a), None);
    let health = side.gpu.textures.health();
    arm(Stage::ClearColor, FrameFault::Validation, health);
    // `frame` gỡ lỗi chưa dùng, nên `error` cho biết lỗi đã tới.
    let broken = side.frame(Turn::Draw, shot(&b), None);
    assert!(broken.error.is_some(), "lỗi tiêm không tới khung P");
    assert_eq!(broken.work.render_path, Some(RetainedPartial));
    let full = side.frame(Turn::Draw, shot(&a), None);
    assert_eq!(full.work.render_path, Some(RetainedFull));
    let partial = side.frame(Turn::Draw, shot(&b), None);
    assert_eq!(partial.work.render_path, Some(RetainedPartial));
    partial.error
}

/// Pipeline blit hỏng ở khung đầu tiên dùng nó: khung lỗi đó không được làm hỏng lần blit sau. Trả lỗi của lần blit sau.
fn after_a_broken_blit(gpu: &(wgpu::Device, wgpu::Queue)) -> Option<String> {
    let mut side = Side::new(gpu, true, Kind::Blit, FORMATS[0]);
    let list = mark(4.0);
    let health = side.gpu.textures.health();
    arm(Stage::SceneBlit, FrameFault::Validation, health);
    // `frame` gỡ lỗi chưa dùng, nên `error` cho biết lỗi đã tới.
    let broken = side.frame(Turn::Draw, shot(&list), None);
    assert!(broken.error.is_some(), "lỗi tiêm không tới lần blit");
    assert_eq!(side.gpu.scene_output.outputs, (0, 1));
    // `R` cấp trong khung lỗi cũng bị thả: vài khung vẽ thẳng rồi nó mới trở lại và được blit.
    for _ in 0..=RETRY_AFTER_FRAMES {
        let next = side.frame(Turn::Draw, shot(&list), None);
        if side.gpu.scene_output.outputs == (0, 2) {
            return next.error;
        }
        assert_eq!(next.error, None);
    }
    panic!("`R` không trở lại sau khung lỗi");
}

#[test]
fn a_hidden_window_drops_the_scene_of_a_lost_device() {
    let _gpu = test_gpu();
    assert_ne!(a_lost_device_while_hidden(), Some(false));
}

#[test]
fn the_scene_makes_room_for_a_larger_staging() {
    let _gpu = test_gpu();
    if let Some(gpu) = software_device() {
        assert!(a_larger_staging_needs_the_room_of_the_scene(&gpu));
    }
}

/// Texture viewport rảnh nhường chỗ TRƯỚC `R`, và `R` chỉ nhường khi vẫn thiếu: cho đích trung gian của `PostMultiplied`, và
/// cho khung có list rỗng mà phần giữ đã vượt trần từ trước (kể cả khi `R` vắng).
#[test]
fn idle_viewports_yield_before_the_scene_of_the_window() {
    let _gpu = test_gpu();
    let Some(gpu) = software_device() else {
        return;
    };
    let mut hidden = DisplayList::new();
    hidden.push_viewport(ViewportPrimitive::new(
        rect(0.0, 0.0, 32.0, 16.0),
        Color::WHITE,
        DisplayList::new(),
    ));
    let empty = DisplayList::new();
    let limit = |side: &mut Side, bytes| side.gpu.acct.budget = ResourceBudget::new(bytes, 1 << 30);
    // (`R`, ô rảnh của pool).
    let kept = |side: &Side| (side.gpu.targets.scene_bytes(), side.gpu.pool_bytes().1);
    for kind in KINDS {
        let mut side = Side::new(&gpu, true, kind, FORMATS[0]);
        let size = shot(&hidden).size;
        let scene = side.bytes(size);
        let view = side.bytes((32, 16));
        for short in [0, 1] {
            let expected = if short == 0 { scene } else { 0 };
            limit(&mut side, 1 << 40);
            side.frame(Turn::Draw, shot(&hidden), None);
            assert_eq!(kept(&side), (scene, view), "{kind:?}");
            if let Some(post) = &mut side.post {
                post.resized((8, 8), &mut side.gpu.acct);
                let held = side.gpu.gpu_bytes_held();
                limit(&mut side, held + scene - view - short);
                let post = side.post.as_mut().expect("Post");
                assert!(post.staging(&mut side.gpu, size).is_some(), "{short}");
                assert_eq!(kept(&side), (expected, 0), "đích trung gian, {short}");
                limit(&mut side, 1 << 40);
                side.frame(Turn::Draw, shot(&hidden), None);
                assert_eq!(kept(&side), (scene, view), "{kind:?}");
            }
            let held = side.gpu.gpu_bytes_held();
            limit(&mut side, held - view - short);
            let shown = side.frame(Turn::Draw, shot(&empty), None);
            assert!(!shown.over && !shown.refused, "{kind:?} {short}");
            assert_eq!((shown.dropped, shown.error), (0, None));
            assert_eq!(kept(&side), (expected, 0), "{kind:?} {short}: list rỗng");
        }
        // `R` vắng vì không đủ chỗ: ô rảnh vẫn nhường.
        let rest = side.gpu.gpu_bytes_held();
        limit(&mut side, rest + view + scene / 4);
        let shown = side.frame(Turn::Draw, shot(&hidden), None);
        assert_eq!((shown.dropped, kept(&side)), (0, (0, view)), "{kind:?}");
        limit(&mut side, rest);
        let shown = side.frame(Turn::Draw, shot(&empty), None);
        assert!(!shown.over, "{kind:?}: `R` vắng");
        assert_eq!((shown.dropped, kept(&side)), (0, (0, 0)), "{kind:?}");
    }
}

#[test]
fn a_broken_clear_color_is_not_kept() {
    let _gpu = test_gpu();
    if let Some(gpu) = software_device() {
        assert_eq!(after_a_broken_clear_color(&gpu), None);
    }
}

#[test]
fn a_broken_blit_pipeline_is_not_kept() {
    let _gpu = test_gpu();
    if let Some(gpu) = software_device() {
        assert_eq!(after_a_broken_blit(&gpu), None);
    }
}

/// Mỗi luật của đường cửa sổ có một đột biến, và mỗi đột biến bị một phép kiểm ở trên bắt.
#[test]
fn every_window_mutation_is_caught() {
    let _gpu = test_gpu();
    let Some(gpu) = software_device() else {
        return;
    };
    let with = |mutation, check: &dyn Fn() -> Result<(), String>| {
        MUTATION.with(|c| c.set(mutation));
        let result = check();
        MUTATION.with(|c| c.set(Mutation::None));
        match result {
            Ok(()) => panic!("{mutation:?}: không phép kiểm nào bắt được"),
            Err(e) => eprintln!("{mutation:?}: {e}"),
        }
    };
    let oracle = |kind| run_kind(&gpu, kind, false).map(|_| ());
    let holds = |ok: bool, what: &str| if ok { Ok(()) } else { Err(what.to_owned()) };
    with(Mutation::AlwaysCopy, &|| oracle(Kind::Blit));
    with(Mutation::NoBlit, &|| oracle(Kind::Blit));
    for kind in KINDS {
        with(Mutation::IgnoreFailure, &|| oracle(kind));
    }
    with(Mutation::NoEarlyEvents, &|| {
        holds(a_lost_device_while_hidden() != Some(false), "R còn giữ")
    });
    with(Mutation::StagingKeepsScene, &|| {
        let drawn = a_larger_staging_needs_the_room_of_the_scene(&gpu);
        holds(drawn, "khung bị từ chối")
    });
    with(Mutation::KeepBrokenBlit, &|| {
        after_a_broken_blit(&gpu).map_or(Ok(()), Err)
    });
    PARTIAL_MUTATION.with(|c| c.set(PartialMutation::KeepBrokenClear));
    let error = after_a_broken_clear_color(&gpu);
    PARTIAL_MUTATION.with(|c| c.set(PartialMutation::None));
    assert!(error.is_some(), "KeepBrokenClear: không bắt được");
    // Vùng hỏng thiếu cũng phải lộ qua đường cửa sổ, không chỉ qua offscreen.
    for mutation in [PartialMutation::SkipLastRegion, PartialMutation::NoClear] {
        PARTIAL_MUTATION.with(|c| c.set(mutation));
        let result = oracle(Kind::Blit);
        PARTIAL_MUTATION.with(|c| c.set(PartialMutation::None));
        assert!(result.is_err(), "{mutation:?}: không bắt được");
    }
}

/// Vùng được xoá ở khung P có đúng byte mà `LoadOp::Clear` ghi, và blit giữ nguyên byte đó, ở mọi định dạng bề mặt.
#[test]
fn cleared_regions_have_the_exact_clear_color_in_every_format() {
    let _gpu = test_gpu();
    let Some(gpu) = software_device() else {
        return;
    };
    let linear = |level: u32| ((level as f32 + 0.37) / 255.5).powf(2.2);
    for format in FORMATS {
        let mut pair = Pair::new(&gpu, Kind::Blit, format);
        for level in (0..256_u32).step_by(3) {
            let clear = Color::new(
                linear(level),
                linear((level * 7 + 3) % 256),
                linear((level * 31 + 101) % 256),
                [1.0, 0.75, 0.3, 0.0][(level % 4) as usize],
            );
            for (x, path) in [(2.0, None), (30.0, Some(RetainedPartial))] {
                let list = mark(x);
                let shot = Shot {
                    clear,
                    ..shot(&list)
                };
                let work = pair.turn(Turn::Draw, shot);
                if path.is_some() {
                    assert_eq!(work.render_path, path, "{format:?} mức {level}");
                }
            }
        }
    }
}

/// Cờ tắt: đường cửa sổ làm đúng việc của [`Gpu::draw`], không thêm lệnh, texture, `usage` hay đăng ký sổ nào.
#[test]
fn a_window_without_the_flag_does_the_work_of_a_plain_draw() {
    let _gpu = test_gpu();
    let Some(gpu) = software_device() else {
        return;
    };
    let mut plain = Gpu::new(gpu.0.clone(), gpu.1.clone(), FORMATS[0]).expect("bộ vẽ");
    let mut side = Side::new(&gpu, false, Kind::Copy, FORMATS[0]);
    for gpu in [&mut plain, &mut side.gpu] {
        gpu.draw_cost = Some(Default::default());
    }
    let health = plain.textures.health();
    for (attempt, x) in [4.0, 4.0, 20.0, 9.0].into_iter().enumerate() {
        let list = mark(x);
        let shot = shot(&list);
        begin_attempt(
            &mut plain,
            &health,
            attempt as u64 + 1,
            ProfileLevel::Counters,
        );
        plain.open_texture_attempt();
        let target = side.surface(shot.size);
        assert_eq!(
            target.usage(),
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC
        );
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        plain.draw(&view, shot.clear, &list, None, shot.scale, shot.size);
        plain.submit_frame(&Instant::now);
        let want = plain.end_attempt();
        let shown = side.frame(Turn::Draw, shot, None);
        assert_eq!(shown.work, want, "khung {attempt}");
        assert_eq!(shown.work.direct_reason, Some(DirectReason::Disabled));
        assert!(shown.image == Some(side.read(&target)), "khung {attempt}");
        assert_eq!(side.gpu.last_plan, plain.last_plan);
        assert_eq!(side.gpu.draw_cost, plain.draw_cost);
        assert_ne!(plain.draw_cost, Some(Default::default()), "phép đếm tắt");
    }
    assert_eq!(side.gpu.targets.scene_bytes(), 0);
    assert_eq!(side.gpu.retained.ledger_held(), None);
    assert_eq!(side.gpu.scene_output.outputs, (0, 0));
}

/// Bề mặt chỉ được xin `COPY_DST` khi nó có, và không xin cho `PostMultiplied`.
#[test]
fn the_surface_is_asked_only_for_what_it_supports() {
    use wgpu::TextureUsages as Usage;
    let draw = Usage::RENDER_ATTACHMENT;
    assert_eq!(surface_usage(draw, false), draw);
    assert_eq!(surface_usage(Usage::all(), false), draw | Usage::COPY_DST);
    assert_eq!(surface_usage(Usage::all(), true), draw);
}
