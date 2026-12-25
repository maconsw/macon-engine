//! Chuỗi nền mờ thật trên GPU với texture dựng sẵn (#384, WP-BACKDROP 11.4): `Down`, `H`, `V` của `effect.wgsl` rồi
//! `fs_backdrop`, sáu cảnh của 6.1. Chưa nối vào bộ vẽ: gốc là texture cỡ vùng thu `A`, đã kẹp theo `read_P` ở CPU, vì cờ
//! đọc gốc của shader thuộc bk6.
//!
//! So hai định dạng của target mờ: `Rgba8UnormSrgb` (cách vẽ hiện nay, chỉ báo số) và `Rgba16Float` (cách vẽ đề nghị,
//! cổng G-K2 với ngưỡng 24 mã). Xem số: `cargo test -p macon-engine --lib backdrop_chain -- --nocapture`.

use std::sync::OnceLock;

use super::*;
use crate::geometry::Color;
use crate::gpu::backdrop_pass::{BackdropParams, BackdropPipelines, ContentImage};
use crate::gpu::compose::FilterTail;
use crate::gpu::compose::kit_tests::{Draw, Image};
use crate::gpu::format_tests::software_device;
use crate::gpu::lock::lock_gpu;
use crate::gpu::srgb_probe_tests::{adapter_errors, half_errors};
use crate::graphics::backdrop_ref::scenes::{Scene, scenes, tones};
use crate::graphics::backdrop_ref::{self, INTERVAL_LIMIT, Pane, Precision, Root, Tone};
use crate::graphics::blur_ref::{self, Bounds, IRect};
use crate::graphics::effect::BackdropFilter;
use crate::graphics::layer_ref::{Code, TRANSPARENT};

const NARROW: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const WIDE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// Đích của khung (6.1).
const FRAME: (u32, u32) = (128, 96);
const SIGMAS: [f64; 5] = [4.0, 12.0, 24.0, 48.0, 128.0];
/// Chấm nội dung: mã premultiplied, alpha 128.
const DOT: Code = [149, 63, 0, 128];

/// Sửa sai có chủ đích ở đầu vào của chuỗi; cổng phải bắt được.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Bug {
    /// `read_P` trả 0 ngoài `G_P` thay vì kẹp (PK-6).
    ReadZero,
    /// Vùng thu đọc nền lệch một pixel.
    Shift,
    /// σ lớn hơn 5 %.
    Sigma,
    /// Bão hoà 1,7 thay 1,8.
    Saturation,
}

/// GPU và các pipeline của chuỗi.
struct Kit {
    device: wgpu::Device,
    queue: wgpu::Queue,
    compose: BackdropPipelines,
}

fn size_of(b: &IRect) -> (u32, u32) {
    (b.width() as u32, b.height() as u32)
}

/// Ảnh mã của hộp `area` (toạ độ khung), pixel `q` có mã `at(q)`.
fn image(area: &IRect, at: impl Fn([i64; 2]) -> Code) -> Image {
    Image::new(size_of(area), |x, y| {
        at([area.x0 + i64::from(x), area.y0 + i64::from(y)])
    })
}

fn dot_code(shape: &IRect, [x, y]: [i64; 2]) -> Code {
    if x < shape.x0 + 12 && y < shape.y0 + 20 {
        DOT
    } else {
        TRANSPARENT
    }
}

fn view(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

impl Kit {
    fn new() -> Option<Self> {
        let (device, queue) = software_device()?;
        let compose = BackdropPipelines::new(&device, NARROW, 1);
        Some(Self {
            device,
            queue,
            compose,
        })
    }

    /// Một pass hiệu ứng: `source` → target mới cỡ `size`, định dạng của `pipelines`.
    fn pass(
        &self,
        (pipelines, format): (&EffectPipelines, wgpu::TextureFormat),
        source: &wgpu::Texture,
        size: (u32, u32),
        pass: &EffectPass,
    ) -> wgpu::Texture {
        let target = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("backdrop chain target"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let uniform = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("backdrop chain params"),
            size: EFFECT_PARAMS_SIZE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bytes = params(pass, Kernel::default().of(pass));
        self.queue.write_buffer(&uniform, 0, &bytes);
        let group = |layout, resource| {
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource,
                }],
            })
        };
        let source = view(source);
        let groups = [
            group(&pipelines.params, uniform.as_entire_binding()),
            group(
                &pipelines.source,
                wgpu::BindingResource::TextureView(&source),
            ),
        ];
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut draw = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("backdrop chain"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view(&target),
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            draw.set_pipeline(pipelines.of(pass.kind));
            draw.set_bind_group(0, &groups[0], &[0]);
            draw.set_bind_group(1, &groups[1], &[]);
            draw.draw(0..3, 0..1);
        }
        self.queue.submit([encoder.finish()]);
        target
    }

    /// `Down` (khi `d > 1`), `H`, `V` ở bậc đầy đủ: ảnh `L1` hoặc `Y` cỡ `A/d`.
    fn blur(
        &self,
        effect: (&EffectPipelines, wgpu::TextureFormat),
        root: &Root,
        shape: &IRect,
        sigma: f64,
        bug: Option<Bug>,
    ) -> wgpu::Texture {
        let area = backdrop_ref::capture(shape, sigma);
        let d = blur_ref::d_sigma(sigma);
        let g = &root.region;
        let inside = |[x, y]: [i64; 2]| x >= g.x0 && x < g.x1 && y >= g.y0 && y < g.y1;
        let source = image(&area, |[x, y]| match bug {
            Some(Bug::ReadZero) if !inside([x, y]) => TRANSPARENT,
            Some(Bug::Shift) => root.code([x + 1, y]),
            _ => root.code([x, y]),
        });
        let mut texture = source.upload(&self.device, &self.queue, NARROW);
        let scale = if bug == Some(Bug::Sigma) { 1.05 } else { 1.0 };
        let step = StepPx::Blur {
            sigma: (sigma * scale) as f32,
        };
        let (w, h) = size_of(&area);
        assert_eq!((w % d, h % d), (0, 0));
        let down = (d > 1).then_some(EffectPassKind::Down);
        for kind in down
            .into_iter()
            .chain([EffectPassKind::H, EffectPassKind::V])
        {
            let pass = EffectPass {
                kind,
                effect: step,
                divisor: d,
                uniform_slot: 0,
            };
            texture = self.pass(effect, &texture, (w / d, h / d), &pass);
        }
        texture
    }

    /// Lệnh ghép thật với ảnh mờ `blurred`; mã của `Ŝ`, hàng trước.
    fn compose(
        &self,
        scene: &Scene,
        sigma: f64,
        blurred: &wgpu::Texture,
        tone: &Tone,
        bug: Option<Bug>,
    ) -> Vec<Code> {
        let s = &scene.shape;
        let at = |b: &IRect| [b.x0 as i32, b.y0 as i32];
        let area = backdrop_ref::capture(s, sigma);
        let upload = |i: Image| view(&i.upload(&self.device, &self.queue, NARROW));
        let copy = upload(image(s, |q| scene.root.code(q)));
        let content = upload(image(s, |q| dot_code(s, q)));
        let saturation = if bug == Some(Bug::Saturation) {
            1.7
        } else {
            tone.saturation
        };
        // Hai `tint` của 6.1 là trong suốt và trắng: alpha thẳng 1 trên cả ba kênh.
        let tint = Color::new(1.0, 1.0, 1.0, tone.tint[3] as f32);
        let params = BackdropParams {
            filter: BackdropFilter::new(sigma as f32)
                .with_saturation(saturation as f32)
                .with_brightness(tone.brightness as f32)
                .with_tint(tint),
            shape: [s.x0, s.y0, s.width(), s.height()].map(|v| v as f32),
            radius: 8.0,
            copy_origin: at(s),
            blurred: Some((blur_ref::d_sigma(sigma), at(&area))),
            content: Some(ContentImage {
                origin: at(s),
                masked_here: false,
            }),
            opacity: 0.75,
            tail: FilterTail::default(),
            anchor: at(s),
            scale: 1.0,
        };
        let draw = Draw {
            pipeline: &self.compose.run,
            layouts: &self.compose.layouts,
            params: &params.encode(),
            images: &[],
            input: NARROW,
            target: NARROW,
        };
        let frame = IRect::new(0, 0, i64::from(FRAME.0), i64::from(FRAME.1));
        let behind = image(&frame, |q| scene.root.code(q));
        let views = [(0, copy), (1, view(blurred)), (2, content)];
        let got = draw.over_views((&self.device, &self.queue), &behind, &views);
        (s.y0..s.y1)
            .flat_map(|y| (s.x0..s.x1).map(move |x| (y * frame.width() + x) as usize))
            .map(|i| got[i])
            .collect()
    }
}

/// Mã của lệnh ghép theo tham chiếu, nền mờ `n0`.
fn reference(scene: &Scene, tone: &Tone, n0: &Bounds, precision: Precision) -> Vec<(Code, Code)> {
    let delta = match precision {
        Precision::Exact => 0.0,
        Precision::Interval { delta, .. } | Precision::Wide { delta, .. } => delta,
    };
    let content = |q: [i64; 2]| {
        let code = dot_code(&scene.shape, q);
        (
            backdrop_ref::load(code, -delta),
            backdrop_ref::load(code, delta),
        )
    };
    let pane = Pane {
        shape: scene.rounded(),
        opacity: 0.75,
        glass: tone.glass(),
        scale: 1.0,
        content: &content,
    };
    backdrop_ref::composite(&scene.root, &pane, &scene.shape, n0, precision)
}

/// Bốn ảnh tham chiếu của một ca (cảnh, σ), mỗi ảnh theo bốn lọc.
struct Want {
    /// Thuật toán P-K `f64`.
    algorithm: Vec<Vec<(Code, Code)>>,
    /// Gaussian lý tưởng `f64`.
    ideal: Vec<Vec<(Code, Code)>>,
    /// Khoảng của target mờ `Rgba16Float`.
    wide: Vec<Vec<(Code, Code)>>,
}

impl Want {
    fn new(scene: &Scene, sigma: f64, wide: Precision) -> Self {
        let run = |n0: &Bounds, precision| {
            tones()
                .iter()
                .map(|tone| reference(scene, tone, n0, precision))
                .collect()
        };
        let d = blur_ref::d_sigma(sigma);
        let blurred =
            |precision| backdrop_ref::blurred(&scene.root, &scene.shape, sigma, d, precision);
        let ideal = backdrop_ref::ideal_blurred(&scene.root, &scene.shape, sigma);
        Self {
            algorithm: run(&blurred(Precision::Exact), Precision::Exact),
            ideal: run(&Bounds::exact(ideal), Precision::Exact),
            wide: run(&blurred(wide), wide),
        }
    }
}

/// Lệch của ảnh GPU so một ảnh `f64` đã làm tròn, cộng dồn qua các ca.
#[derive(Clone, Copy, Default)]
struct Error {
    most: u8,
    /// σ và số thứ tự lọc của ca lệch nhất.
    at: (f64, usize),
    /// Lệch nhất ở bậc `d = 1` và ở `d > 1` (Q4 đặt hai trần khác nhau).
    level: [u8; 2],
    sum: u64,
    count: u64,
    over: u64,
}

impl Error {
    fn add(&mut self, at: (f64, usize), got: &[Code], want: &[(Code, Code)]) {
        let level = &mut self.level[usize::from(blur_ref::d_sigma(at.0) > 1)];
        assert_eq!(got.len(), want.len());
        for (g, (w, _)) in got.iter().zip(want) {
            for c in 0..4 {
                let e = g[c].abs_diff(w[c]);
                *level = e.max(*level);
                if e > self.most {
                    (self.most, self.at) = (e, at);
                }
                self.sum += u64::from(e);
                self.count += 1;
                self.over += u64::from(e > 3);
            }
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mean = self.sum as f64 / self.count as f64;
        let (Self { most, over, .. }, [one, more], (sigma, tone)) = (self, self.level, self.at);
        write!(
            f,
            "max {most} (σ {sigma}, lọc {tone}; d = 1: {one}, d > 1: {more}), trung bình {mean:.3}, {over} kênh > 3 mã"
        )
    }
}

/// Số pixel-kênh ngoài `[lo − slack, hi + slack]`.
fn outside(got: &[Code], want: &[(Code, Code)], slack: u8) -> usize {
    let miss = |g: &Code, (lo, hi): &(Code, Code)| {
        let out = |c: &usize| {
            g[*c] < lo[*c].saturating_sub(slack) || g[*c] > hi[*c].saturating_add(slack)
        };
        (0..4).filter(out).count()
    };
    got.iter().zip(want).map(|(g, w)| miss(g, w)).sum()
}

/// Khoảng `Wide` của adapter đang chạy.
fn wide_precision(kit: &Kit) -> Precision {
    let info = kit.device.adapter_info();
    adapter_errors(&info).backdrop.wide(half_errors(&info))
}

/// G-K2 của cả chuỗi khi target mờ là `Rgba16Float`: mọi cảnh, mọi pixel trong khoảng, khoảng không quá 24 mã, và ảnh thật
/// lệch thuật toán `f64` không quá 3 mã. Cùng chuỗi với target 8 bit lệch quá 3 mã ở cảnh (e), `d = 1`: nguyên nhân là lượng
/// tử của target mờ, vì mô phỏng với giải mã sRGB đúng vẫn lệch 5 mã. Cảnh (c) 8 bit chỉ báo số: phần lớn độ lệch của nó trên
/// llvmpipe do adapter này giải mã sRGB lệch, giải mã đúng chỉ còn 4 mã.
#[test]
fn backdrop_chain_with_half_float_targets_in_interval() {
    let _gpu = lock_gpu();
    let Some(kit) = Kit::new() else {
        return;
    };
    let precision = wide_precision(&kit);
    let scenes = scenes();
    let cells: Vec<OnceLock<Want>> = (0..scenes.len() * SIGMAS.len())
        .map(|_| OnceLock::new())
        .collect();
    // Tham chiếu tính trên CPU, mỗi cảnh một luồng: bản test không tối ưu chạy lần lượt thì lâu.
    std::thread::scope(|scope| {
        for (scene, cells) in scenes.iter().zip(cells.chunks(SIGMAS.len())) {
            scope.spawn(move || {
                for (sigma, cell) in SIGMAS.into_iter().zip(cells) {
                    let _ = cell.set(Want::new(scene, sigma, precision));
                }
            });
        }
    });
    let effects = [NARROW, WIDE].map(|format| (EffectPipelines::new(&kit.device, format), format));
    for (scene, cells) in scenes.iter().zip(cells.chunks(SIGMAS.len())) {
        // [8 bit, f16], mỗi định dạng: so thuật toán, so lý tưởng.
        let mut errors = [[Error::default(); 2]; 2];
        let (mut width, mut strict) = (0, 0);
        for (sigma, cell) in SIGMAS.into_iter().zip(cells) {
            let want = cell.get().expect("tham chiếu");
            for (which, (pipelines, format)) in effects.iter().enumerate() {
                let blurred =
                    kit.blur((pipelines, *format), &scene.root, &scene.shape, sigma, None);
                for (t, tone) in tones().iter().enumerate() {
                    let got = kit.compose(scene, sigma, &blurred, tone, None);
                    errors[which][0].add((sigma, t), &got, &want.algorithm[t]);
                    errors[which][1].add((sigma, t), &got, &want.ideal[t]);
                    if *format == WIDE {
                        let range = &want.wide[t];
                        strict += outside(&got, range, 0);
                        let missed = outside(&got, range, 1);
                        assert_eq!(
                            missed, 0,
                            "{}, σ {sigma}, lọc {t}: ngoài khoảng",
                            scene.name
                        );
                        let widest = range
                            .iter()
                            .flat_map(|(lo, hi)| [0, 1, 2, 3].map(|c| hi[c] - lo[c]));
                        width = width.max(widest.max().unwrap_or(0));
                    }
                }
            }
        }
        for (name, [algorithm, ideal]) in ["8 bit", "f16"].iter().zip(errors) {
            println!(
                "MEASURED chuỗi {}, target mờ {name}: so thuật toán {algorithm}; so lý tưởng {ideal}",
                scene.name
            );
        }
        println!(
            "MEASURED chuỗi {}, f16: khoảng rộng nhất {width} mã, {strict} kênh ngoài khoảng khi không nới 1 mã",
            scene.name
        );
        assert!(width <= INTERVAL_LIMIT, "{}: rộng {width} mã", scene.name);
        let [[narrow, _], [wide, _]] = errors;
        assert!(wide.most <= 3, "{}: f16 lệch {wide}", scene.name);
        if scene.name.starts_with('e') {
            assert!(narrow.level[0] > 3, "{}: 8 bit lệch {narrow}", scene.name);
        }
    }
}

/// Khoảng 24 mã của cảnh (c) vẫn bắt được sửa sai ở đọc gốc, vùng thu, nhân và lọc màu.
#[test]
fn backdrop_chain_gate_catches_input_mutants_in_scene_c() {
    let _gpu = lock_gpu();
    let Some(kit) = Kit::new() else {
        return;
    };
    let precision = wide_precision(&kit);
    let scene = &scenes()[2];
    assert!(scene.name.starts_with('c'));
    let sigma = 12.0;
    let tone = &tones()[1];
    assert_eq!(tone.saturation, 1.8);
    let d = blur_ref::d_sigma(sigma);
    let n0 = backdrop_ref::blurred(&scene.root, &scene.shape, sigma, d, precision);
    let want = reference(scene, tone, &n0, precision);
    let pipelines = EffectPipelines::new(&kit.device, WIDE);
    let missed = |bug| {
        let blurred = kit.blur((&pipelines, WIDE), &scene.root, &scene.shape, sigma, bug);
        outside(&kit.compose(scene, sigma, &blurred, tone, bug), &want, 1)
    };
    assert_eq!(missed(None), 0);
    for bug in [Bug::ReadZero, Bug::Shift, Bug::Sigma, Bug::Saturation] {
        let n = missed(Some(bug));
        println!("MEASURED đột biến {bug:?}, cảnh (c), f16: {n} kênh ngoài khoảng");
        assert!(n > 0, "{bug:?} lọt cổng");
    }
}
