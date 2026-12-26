//! Phần nới của tứ giác ở 1 mẫu (`margin_reaches` của `quads.wgsl`): bản hẹp cho ảnh giống từng byte với bản rộng dùng ở 4 mẫu,
//! và vẽ ít fragment hơn. Cả pipeline có cạnh riêng.

use super::super::compose::kit_tests::{Image, over};
use super::super::pipeline_tests::software_device;
use super::*;
use crate::damage::model::Rng;

const SRGB: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const UNORM: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SIDE: u32 = 64;

/// Camera của một lượt: góc, px mỗi đơn vị bản đồ, tâm trên đích, cỡ đích.
#[derive(Debug, Clone, Copy)]
struct View {
    turn: f64,
    scale: f64,
    screen: [f64; 2],
    size: [u32; 2],
    seamless: bool,
    /// Bề rộng viền (px); 0: không viền.
    outline: f64,
    /// Cỡ nhỏ nhất của mỗi cạnh (px); 0: tắt.
    min_size: f64,
}

/// `v` quay theo `angle`.
fn turned(v: [f64; 2], angle: f64) -> [f64; 2] {
    let (sin, cos) = angle.sin_cos();
    [v[0] * cos - v[1] * sin, v[0] * sin + v[1] * cos]
}

/// `quads` (gốc nhóm ở 0) đã nằm trên GPU, và nhóm bind của camera `view`.
struct Scene {
    group: QuadGroup,
    camera: wgpu::BindGroup,
}

impl Scene {
    fn new(gpu: (&wgpu::Device, &wgpu::Queue), quads: &[Quad], view: View) -> Self {
        let (device, queue) = gpu;
        let mut group = QuadGroup::new(device, quads.len() as u32, [0.0, 0.0]);
        group.write_geometry(queue, 0, quads);
        group.write_colors(queue, 0, quads.iter().map(|quad| quad.color));
        // Mọi tổ hợp cạnh; pipeline thường không đọc buffer này.
        let count = quads.len() as u32;
        group.edges = Some(instance_buffer(
            device,
            "margin test edges",
            count,
            EDGE_BYTES,
        ));
        let choices: Vec<_> = (0..quads.len())
            .map(|i| {
                [
                    QuadEdges::TOP,
                    QuadEdges::RIGHT,
                    QuadEdges::BOTTOM,
                    QuadEdges::LEFT,
                ]
                .into_iter()
                .enumerate()
                .filter(|(k, _)| (i >> k) & 1 == 1)
                .fold(QuadEdges::NONE, |all, (_, edge)| all | edge)
            })
            .collect();
        group.write_edges(queue, 0, &choices);
        let [x, y] = view.screen;
        let [width, height] = view.size.map(f64::from);
        let (sin, cos) = view.turn.sin_cos();
        let record = [
            0.0,
            0.0,
            0.0,
            0.0,
            cos,
            sin,
            x,
            y,
            width,
            height,
            view.scale,
            f64::from(view.seamless),
            0.9,
            0.1,
            0.2,
            0.7,
            view.outline,
            view.min_size / 2.0,
            1.0,
        ]
        .map(|v| v as f32);
        let mut bytes = Vec::new();
        write_floats(&record, &mut bytes);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("margin test camera"),
            size: CAMERA_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&buffer, 0, &bytes);
        let camera = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("margin test camera"),
            layout: &camera_layout(device),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &buffer,
                    offset: 0,
                    size: wgpu::BufferSize::new(CAMERA_BYTES),
                }),
            }],
        });
        Self { group, camera }
    }

    fn draw(
        &self,
        gpu: (&wgpu::Device, &wgpu::Queue),
        root: &Image,
        format: wgpu::TextureFormat,
        pipeline: &wgpu::RenderPipeline,
    ) -> Vec<[u8; 4]> {
        over(gpu, root, format, |pass| {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &self.camera, &[0]);
            self.group.draw(pass);
        })
    }
}

/// Pipeline 1 mẫu với phần nới `reaches`; 2 là bản trước khi thu hẹp.
fn pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    reaches: f64,
    edged: bool,
) -> wgpu::RenderPipeline {
    let program = Program {
        source: EDGES_WGSL.into(),
        fragment: if edged { "fs_quads_edges" } else { "fs_quads" },
        edged,
    };
    build_pipeline(
        device,
        format,
        &camera_layout(device),
        1,
        None,
        reaches,
        program,
    )
}

/// Hình ngẫu nhiên có cạnh dài trong `[low, high)` px, đặt để một điểm trên biên (đôi khi là góc) rơi vào đích.
fn quad_on_target(rng: &mut Rng, view: View, low: f32, high: f32) -> Quad {
    let length =
        |rng: &mut Rng, low: f32, high: f32| f64::from(rng.range(low.ln(), high.ln()).exp());
    let long = length(rng, low, high);
    let short = if rng.chance(1, 2) {
        long * f64::from(rng.range(0.3, 1.0))
    } else {
        length(rng, 0.05, high)
    };
    let half = if rng.chance(1, 2) {
        [long, short]
    } else {
        [short, long]
    }
    .map(|v| v / 2.0);
    let turn = match rng.below(4) {
        0 => 0.0,
        1 => std::f64::consts::FRAC_PI_4,
        _ => f64::from(rng.range(-3.2, 3.2)),
    };
    let mut at = [0, 1].map(|a| f64::from(rng.range(-1.0, view.size[a] as f32 + 1.0)));
    if rng.chance(1, 4) {
        at = at.map(|v| (v * 2.0).round() / 2.0);
    }
    let along = if rng.chance(1, 3) {
        1.0
    } else {
        f64::from(rng.range(-1.0, 1.0))
    };
    let on_edge = if rng.chance(1, 2) {
        [along, 1.0]
    } else {
        [-1.0, along]
    };
    let from_center = turned([on_edge[0] * half[0], on_edge[1] * half[1]], turn);
    let offset = [0, 1].map(|a| at[a] - from_center[a] - view.screen[a]);
    let center = turned(offset, -view.turn).map(|v| v / view.scale);
    let alpha = if rng.chance(1, 2) {
        1.0
    } else {
        rng.range(0.0, 1.0)
    };
    let mut shade = || rng.range(0.0, 1.0);
    let color = Color::new(shade(), shade(), shade(), alpha);
    let size = half.map(|v| (2.0 * v / view.scale) as f32);
    Quad::new(center, size, color).with_rotation((turn - view.turn) as f32)
}

/// Mọi góc, cạnh từ 0,05 px tới một triệu px, vị trí lẻ, camera xoay và phóng, nền có sẵn, đích sRGB và thường: ảnh giống TỪNG BYTE
/// với phần nới cũ. Đối chứng: không nới theo `pixel_reach` thì ảnh khác.
#[test]
fn the_single_sample_margin_changes_no_byte() {
    let _gpu = crate::gpu::test_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let gpu = (&device, &queue);
    let mut rng = Rng::new(0x465);
    let mut wrong = Vec::new();
    for (format, edged) in [(SRGB, false), (UNORM, false), (SRGB, true), (UNORM, true)] {
        let cameras = camera_layout(&device);
        let narrow = create_quad_group_pipeline(&device, format, &cameras, 1, None, edged);
        let wide = pipeline(&device, format, 2.0, edged);
        let bare = pipeline(&device, format, 0.0, edged);
        for (low, high) in [
            (0.05, 1.0),
            (1.0, 100.0),
            (100.0, 1e4),
            (1e4, 1e5),
            (1e5, 1e6),
        ] {
            let mut bare_differs = false;
            for round in 0..60 {
                let view = View {
                    turn: if rng.chance(1, 3) {
                        0.0
                    } else {
                        f64::from(rng.range(-3.2, 3.2))
                    },
                    scale: f64::from(rng.range(0.2, 5.0)),
                    screen: [0, 1].map(|_| f64::from(rng.range(0.0, SIDE as f32))),
                    size: [SIDE; 2],
                    seamless: edged && round % 2 == 1,
                    // Một phần ba lượt có viền, một phần ba có cỡ nhỏ nhất.
                    outline: if round % 3 == 1 { 1.3 } else { 0.0 },
                    min_size: if round % 3 == 2 { 4.7 } else { 0.0 },
                };
                let quads: Vec<_> = (0..40)
                    .map(|_| quad_on_target(&mut rng, view, low, high))
                    .collect();
                let root = Image::noisy((SIDE, SIDE), round);
                let scene = Scene::new(gpu, &quads, view);
                let old = scene.draw(gpu, &root, format, &wide);
                let new = scene.draw(gpu, &root, format, &narrow);
                let differ = old.iter().zip(&new).filter(|(a, b)| a != b).count();
                if differ > 0 {
                    wrong.push(format!(
                        "{format:?} cạnh riêng {edged} {low}..{high} px, lượt {round}: {differ} pixel"
                    ));
                }
                bare_differs |= old != scene.draw(gpu, &root, format, &bare);
            }
            assert!(
                bare_differs,
                "{format:?} {low}..{high}: bộ ngẫu nhiên không chạm mép hình"
            );
        }
    }
    assert!(wrong.is_empty(), "{} lượt lệch: {wrong:#?}", wrong.len());
}

/// Số fragment của cảnh `quad_bench` (100.000 lô 10 × 10 trên bước 12, cả lưới vừa 1.080 px), đếm trên GPU: mỗi fragment cộng 1
/// vào kênh đỏ. In ra cho `changes/ENG-MAP.md`.
#[test]
fn the_single_sample_margin_draws_fewer_fragments() {
    let _gpu = crate::gpu::test_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let gpu = (&device, &queue);
    let source = format!(
        "{}\n@fragment\nfn fs_count(in: QuadOut) -> @location(0) vec4<f32> {{\n    return vec4(1.0 / 255.0, 0.0, 0.0, 0.0);\n}}\n",
        include_str!("../quads.wgsl")
    );
    let count = 100_000;
    let columns = (count as f64).sqrt().ceil() as usize;
    let side = (count as f64).sqrt() * 12.0;
    let view = View {
        turn: 0.0,
        scale: 1080.0 / side,
        screen: [960.0, 540.0],
        size: [1920, 1080],
        seamless: false,
        outline: 0.0,
        min_size: 0.0,
    };
    let root = Image::new((1920, 1080), |_, _| [0; 4]);
    for rotation in [0.0, 0.3] {
        let quads: Vec<_> = (0..count)
            .map(|i| {
                let at = [i % columns, i / columns].map(|v| v as f64 * 12.0 - side / 2.0);
                Quad::new(at, [10.0, 10.0], Color::BLACK).with_rotation(rotation)
            })
            .collect();
        let exact = Scene::new(gpu, &quads, view);
        let seamless = Scene::new(
            gpu,
            &quads,
            View {
                seamless: true,
                ..view
            },
        );
        let [new, old, closed] =
            [(&exact, 1.0), (&exact, 2.0), (&seamless, 1.0)].map(|(scene, reaches)| {
                let program = Program {
                    source: source.as_str().into(),
                    fragment: "fs_count",
                    edged: false,
                };
                let layout = camera_layout(&device);
                let pipeline = build_pipeline(&device, UNORM, &layout, 1, None, reaches, program);
                let codes = scene.draw(gpu, &root, UNORM, &pipeline);
                codes.iter().map(|code| u64::from(code[0])).sum::<u64>()
            });
        println!("xoay {rotation}: {old} fragment trước, {new} sau, {closed} khi seamless");
        assert!(
            new * 10 < old * 8,
            "xoay {rotation}: {old} trước, {new} sau"
        );
    }
}
