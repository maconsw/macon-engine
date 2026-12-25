//! Chuỗi nền mờ thật trên GPU với texture dựng sẵn (#384, WP-BACKDROP 11.4): `Down`, `H`, `V` của `effect.wgsl` rồi
//! `fs_backdrop`, sáu cảnh của 6.1. Chưa nối vào bộ vẽ: gốc là texture cỡ vùng thu `A`, đã kẹp theo `read_P` ở CPU, vì cờ
//! đọc gốc của shader thuộc bk6.
//!
//! So hai định dạng của target mờ: `Rgba8UnormSrgb` (cách cũ, chỉ báo số) và `Rgba16Float` (ADR 0019 mục 12,
//! cổng G-K2 với ngưỡng 24 mã). Xem số: `cargo test -p macon-engine --lib backdrop_chain -- --nocapture`.

use std::sync::OnceLock;

use super::*;
use crate::geometry::Color;
use crate::gpu::backdrop_pass::{BackdropParams, BackdropPipelines, ContentImage};
use crate::gpu::compose::FilterTail;
use crate::gpu::compose::kit_tests::{Draw, Image};
use crate::gpu::format_tests::software_device;
use crate::gpu::lock::lock_gpu;
use crate::gpu::srgb_probe_tests::{adapter_errors, half_errors, half_value};
use crate::graphics::backdrop_ref::scenes::{Scene, scenes, tones};
use crate::graphics::backdrop_ref::{self, BlurPass, INTERVAL_LIMIT, Pane, Precision, Root, Tone};
use crate::graphics::blur_ref::{self, Bounds, IRect, Plane, Rgba};
use crate::graphics::effect::BackdropFilter;
use crate::graphics::layer_ref::{Code, TRANSPARENT};

const NARROW: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const WIDE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// Đích của khung (6.1).
const FRAME: (u32, u32) = (128, 96);
const SIGMAS: [f64; 5] = [4.0, 12.0, 24.0, 48.0, 128.0];
/// Opacity của tấm kính: 0,75 là của bảng 6.1, 1 là ca của `bk6`.
const OPACITIES: [f64; 2] = [0.75, 1.0];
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
    /// Pass `H` đọc lệch một texel.
    ShiftH,
    /// Vòng kiểm bỏ bước này (lỗi của chính cổng, không phải của ảnh).
    Skip(Step),
}

/// Một bước của chuỗi mà cổng từng pass kiểm.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Blur(BlurPass),
    /// Lệnh ghép ở opacity thứ `.0` của [`OPACITIES`], lọc màu thứ `.1`.
    Compose(usize, usize),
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
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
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

    /// Bản chép của `source` mà texel `x` là texel `x + 1`.
    fn shifted(&self, source: &wgpu::Texture) -> wgpu::Texture {
        let target = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("backdrop chain shifted"),
            size: source.size(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: source.format(),
            usage: source.usage(),
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let mut from = source.as_image_copy();
        from.origin.x = 1;
        let mut size = source.size();
        size.width -= 1;
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_texture(from, target.as_image_copy(), size);
        self.queue.submit([encoder.finish()]);
        target
    }

    /// Giá trị của một target `Rgba16Float`; `f16` đổi sang `f64` là chính xác.
    fn read(&self, texture: &wgpu::Texture) -> Rgba {
        assert_eq!(texture.format(), WIDE);
        let (w, h) = (texture.width(), texture.height());
        let row = (8 * w).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("backdrop chain readback"),
            size: u64::from(row) * u64::from(h),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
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
        let bytes = buffer.slice(..).get_mapped_range().expect("mapped");
        let values: Vec<f64> = bytes
            .chunks(row as usize)
            .flat_map(|line| line[..8 * w as usize].as_chunks::<2>().0)
            .map(|b| half_value(u16::from_le_bytes(*b)))
            .collect();
        [0, 1, 2, 3].map(|c| {
            let channel = values.iter().skip(c).step_by(4).copied();
            Plane::new(w as usize, h as usize, channel.collect())
        })
    }

    /// Ảnh mờ cuối của [`Self::chain`]: `L1` hoặc `Y` cỡ `A/d`.
    fn blur(
        &self,
        effect: (&EffectPipelines, wgpu::TextureFormat),
        root: &Root,
        shape: &IRect,
        sigma: f64,
        bug: Option<Bug>,
    ) -> wgpu::Texture {
        let (_, last) = self
            .chain(effect, root, shape, sigma, bug)
            .pop()
            .expect("ít nhất hai pass");
        last
    }

    /// `Down` (khi `d > 1`), `H`, `V` ở bậc đầy đủ, target của từng pass.
    fn chain(
        &self,
        effect: (&EffectPipelines, wgpu::TextureFormat),
        root: &Root,
        shape: &IRect,
        sigma: f64,
        bug: Option<Bug>,
    ) -> Vec<(BlurPass, wgpu::Texture)> {
        let area = backdrop_ref::capture(shape, sigma);
        let d = blur_ref::d_sigma(sigma);
        let g = &root.region;
        let inside = |[x, y]: [i64; 2]| x >= g.x0 && x < g.x1 && y >= g.y0 && y < g.y1;
        let source = image(&area, |[x, y]| match bug {
            Some(Bug::ReadZero) if !inside([x, y]) => TRANSPARENT,
            Some(Bug::Shift) => root.code([x + 1, y]),
            _ => root.code([x, y]),
        });
        let source = source.upload(&self.device, &self.queue, NARROW);
        let scale = if bug == Some(Bug::Sigma) { 1.05 } else { 1.0 };
        let step = StepPx::Blur {
            sigma: (sigma * scale) as f32,
        };
        let (w, h) = size_of(&area);
        assert_eq!((w % d, h % d), (0, 0));
        let mut done: Vec<(BlurPass, wgpu::Texture)> = Vec::new();
        for &step_pass in BlurPass::of(d) {
            let input = done.last().map_or(&source, |(_, texture)| texture);
            let shifted =
                (bug == Some(Bug::ShiftH) && step_pass == BlurPass::H).then(|| self.shifted(input));
            let pass = EffectPass {
                kind: match step_pass {
                    BlurPass::Down => EffectPassKind::Down,
                    BlurPass::H => EffectPassKind::H,
                    BlurPass::V => EffectPassKind::V,
                },
                effect: step,
                divisor: d,
                uniform_slot: 0,
            };
            let input = shifted.as_ref().unwrap_or(input);
            let target = self.pass(effect, input, (w / d, h / d), &pass);
            done.push((step_pass, target));
        }
        done
    }

    /// Lệnh ghép thật với ảnh mờ `blurred`; mã của `Ŝ`, hàng trước.
    fn compose(
        &self,
        scene: &Scene,
        sigma: f64,
        blurred: &wgpu::Texture,
        (tone, opacity): (&Tone, f64),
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
            opacity: opacity as f32,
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
fn reference(
    scene: &Scene,
    (tone, opacity): (&Tone, f64),
    n0: &Bounds,
    precision: Precision,
) -> Vec<(Code, Code)> {
    let delta = precision.delta();
    let content = |q: [i64; 2]| {
        let code = dot_code(&scene.shape, q);
        (
            backdrop_ref::load(code, -delta),
            backdrop_ref::load(code, delta),
        )
    };
    let pane = Pane {
        shape: scene.rounded(),
        opacity,
        glass: tone.glass(),
        scale: 1.0,
        content: &content,
    };
    backdrop_ref::composite(&scene.root, &pane, &scene.shape, n0, precision)
}

/// Ba ảnh tham chiếu của một ca (cảnh, σ), mỗi ảnh theo [`cases`].
struct Want {
    /// Thuật toán P-K `f64`.
    algorithm: Vec<Vec<(Code, Code)>>,
    /// Gaussian lý tưởng `f64`.
    ideal: Vec<Vec<(Code, Code)>>,
    /// Khoảng của target mờ `Rgba16Float`.
    wide: Vec<Vec<(Code, Code)>>,
}

/// Mọi cách ghép: (số thứ tự opacity, số thứ tự lọc, lọc, opacity).
fn cases() -> Vec<(usize, usize, Tone, f64)> {
    let tones = tones();
    (0..OPACITIES.len())
        .flat_map(|o| (0..tones.len()).map(move |t| (o, t, tones[t], OPACITIES[o])))
        .collect()
}

impl Want {
    fn new(scene: &Scene, sigma: f64, wide: Precision) -> Self {
        let run = |n0: &Bounds, precision| {
            cases()
                .iter()
                .map(|(_, _, tone, opacity)| reference(scene, (tone, *opacity), n0, precision))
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

/// G-K2 của cả chuỗi khi target mờ là `Rgba16Float`: ở opacity 0,75 mọi cảnh, mọi pixel trong khoảng, khoảng không quá 24 mã;
/// ở opacity 0,75 và 1 ảnh thật lệch thuật toán `f64` không quá 3 mã. Cùng chuỗi với target 8 bit lệch quá 3 mã ở cảnh (e), `d = 1`: nguyên nhân là lượng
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
        // [opacity][8 bit, f16], mỗi định dạng: so thuật toán, so lý tưởng.
        let mut errors = [[[Error::default(); 2]; 2]; OPACITIES.len()];
        let (mut width, mut strict) = (0, 0);
        for (sigma, cell) in SIGMAS.into_iter().zip(cells) {
            let want = cell.get().expect("tham chiếu");
            for (which, (pipelines, format)) in effects.iter().enumerate() {
                let blurred =
                    kit.blur((pipelines, *format), &scene.root, &scene.shape, sigma, None);
                for (i, (o, t, tone, opacity)) in cases().iter().enumerate() {
                    let got = kit.compose(scene, sigma, &blurred, (tone, *opacity), None);
                    errors[*o][which][0].add((sigma, *t), &got, &want.algorithm[i]);
                    errors[*o][which][1].add((sigma, *t), &got, &want.ideal[i]);
                    // Ở opacity 1 khoảng cộng dồn quá rộng để làm cổng (11.5): cổng là từng pass.
                    if *format == WIDE && *opacity == 0.75 {
                        let range = &want.wide[i];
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
        for (opacity, errors) in OPACITIES.iter().zip(errors) {
            for (name, [algorithm, ideal]) in ["8 bit", "f16"].iter().zip(errors) {
                println!(
                    "MEASURED chuỗi {}, opacity {opacity}, target mờ {name}: so thuật toán {algorithm}; so lý tưởng {ideal}",
                    scene.name
                );
            }
            let wide = errors[1][0];
            assert!(
                wide.most <= 3,
                "{}, opacity {opacity}: f16 lệch {wide}",
                scene.name
            );
        }
        println!(
            "MEASURED chuỗi {}, f16: khoảng rộng nhất {width} mã, {strict} kênh ngoài khoảng khi không nới 1 mã",
            scene.name
        );
        assert!(width <= INTERVAL_LIMIT, "{}: rộng {width} mã", scene.name);
        let narrow = errors[0][0][0];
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
    let want = reference(scene, (tone, 0.75), &n0, precision);
    let pipelines = EffectPipelines::new(&kit.device, WIDE);
    let missed = |bug| {
        let blurred = kit.blur((&pipelines, WIDE), &scene.root, &scene.shape, sigma, bug);
        outside(
            &kit.compose(scene, sigma, &blurred, (tone, 0.75), bug),
            &want,
            1,
        )
    };
    assert_eq!(missed(None), 0);
    for bug in [Bug::ReadZero, Bug::Shift, Bug::Sigma, Bug::Saturation] {
        let n = missed(Some(bug));
        println!("MEASURED đột biến {bug:?}, cảnh (c), f16: {n} kênh ngoài khoảng");
        assert!(n > 0, "{bug:?} lọt cổng");
    }
}

/// Kết quả của một bước trong cổng từng pass.
#[derive(Debug)]
struct Checked {
    step: Step,
    /// Pixel-kênh ngoài khoảng. Target `Rgba16Float`: không nới; lệnh ghép: nới 1 mã như G-K2.
    missed: usize,
    /// Pixel-kênh của lệnh ghép ngoài khoảng khi không nới 1 mã.
    strict: usize,
    /// Bề rộng lớn nhất của khoảng (mã).
    width: f64,
}

/// Cổng từng pass của một ca: khoảng của mỗi bước tính từ đầu vào đọc lại từ GPU, nên không cộng dồn. Đầu vào của pass đầu
/// là mã của gốc theo `read_P` của tham chiếu, không phải texture đã đưa lên: đọc gốc sai cũng phải đỏ.
fn per_pass(
    kit: &Kit,
    pipelines: &EffectPipelines,
    scene: &Scene,
    sigma: f64,
    precision: Precision,
    bug: Option<Bug>,
) -> Vec<Checked> {
    let (root, shape, d) = (&scene.root, &scene.shape, blur_ref::d_sigma(sigma));
    let mut checked = Vec::new();
    let mut check = |step, run: &dyn Fn() -> Checked| {
        if bug != Some(Bug::Skip(step)) {
            checked.push(run());
        }
    };
    let area = backdrop_ref::capture(shape, sigma);
    let mut input = backdrop_ref::read_bounds(root, &area, precision.delta());
    let chain = kit.chain((pipelines, WIDE), root, shape, sigma, bug);
    for (pass, target) in &chain {
        let got = kit.read(target);
        let step = Step::Blur(*pass);
        check(step, &|| {
            let want = pass.run(&input, sigma, d, precision);
            let (mut missed, mut width) = (0, 0.0_f64);
            for (c, plane) in got.iter().enumerate() {
                assert_eq!(plane.v.len(), want.lo[c].v.len());
                let ends = want.lo[c].v.iter().zip(&want.hi[c].v);
                for (g, (lo, hi)) in plane.v.iter().zip(ends) {
                    missed += usize::from(g < lo || g > hi);
                    width =
                        width.max(backdrop_ref::to_code(*hi, c) - backdrop_ref::to_code(*lo, c));
                }
            }
            Checked {
                step,
                missed,
                strict: missed,
                width,
            }
        });
        input = Bounds::exact(got);
    }
    let (_, blurred) = chain.last().expect("ít nhất hai pass");
    let n0 = backdrop_ref::upsample(&input, shape, sigma, d);
    for (o, t, tone, opacity) in &cases() {
        let step = Step::Compose(*o, *t);
        check(step, &|| {
            let got = kit.compose(scene, sigma, blurred, (tone, *opacity), bug);
            let want = reference(scene, (tone, *opacity), &n0, precision);
            let widths = want
                .iter()
                .flat_map(|(lo, hi)| [0, 1, 2, 3].map(|c| hi[c] - lo[c]));
            Checked {
                step,
                missed: outside(&got, &want, 1),
                strict: outside(&got, &want, 0),
                width: f64::from(widths.max().unwrap_or(0)),
            }
        });
    }
    checked
}

/// Các bước cổng phải kiểm ở `sigma`, viết tay chứ không lấy từ vòng kiểm: bỏ sót một pass là đỏ.
fn expected_steps(sigma: f64) -> Vec<Step> {
    let mut steps = vec![Step::Blur(BlurPass::H), Step::Blur(BlurPass::V)];
    // σ 4 px là bậc 1; các σ khác của `SIGMAS` đều có `Down`.
    if sigma > 8.0 {
        steps.insert(0, Step::Blur(BlurPass::Down));
    }
    for o in 0..2 {
        steps.extend([0, 1, 2, 3].map(|t| Step::Compose(o, t)));
    }
    steps
}

/// Các bước không đạt: thiếu trong vòng kiểm, có pixel ngoài khoảng, hoặc khoảng rộng quá ngưỡng.
fn failures(sigma: f64, checked: &[Checked]) -> Vec<Step> {
    let bad = |step: &Step| {
        let mut found = checked.iter().filter(|c| c.step == *step);
        match (found.next(), found.next()) {
            (Some(c), None) => c.missed > 0 || c.width > f64::from(INTERVAL_LIMIT),
            _ => true,
        }
    };
    expected_steps(sigma).into_iter().filter(bad).collect()
}

/// Cổng của `bk6` (ADR 0019 mục 12.6): sáu cảnh, năm σ, từng pass `Down`, `H`, `V` và lệnh ghép ở opacity 0,75 và 1.
#[test]
fn backdrop_chain_per_pass_in_interval() {
    let _gpu = lock_gpu();
    let Some(kit) = Kit::new() else {
        return;
    };
    let precision = wide_precision(&kit);
    let pipelines = EffectPipelines::new(&kit.device, WIDE);
    for scene in &scenes() {
        // `Down`, `H`, `V`, ghép ở từng opacity: rộng nhất (mã), kênh ngoài khoảng, kênh ngoài khi không nới.
        let mut rows = [(0.0_f64, 0, 0); 5];
        for sigma in SIGMAS {
            let checked = per_pass(&kit, &pipelines, scene, sigma, precision, None);
            for c in &checked {
                let row = &mut rows[match c.step {
                    Step::Blur(pass) => pass as usize,
                    Step::Compose(o, _) => 3 + o,
                }];
                *row = (row.0.max(c.width), row.1 + c.missed, row.2 + c.strict);
            }
            assert_eq!(failures(sigma, &checked), [], "{}, σ {sigma}", scene.name);
        }
        let names = ["Down", "H", "V", "ghép 0,75", "ghép 1"];
        for (name, (width, missed, strict)) in names.iter().zip(rows) {
            println!(
                "MEASURED từng pass {}, {name}: khoảng rộng nhất {width:.3} mã, {missed} kênh ngoài khoảng, {strict} khi không nới",
                scene.name
            );
        }
    }
}

/// Mỗi sửa sai làm đỏ đúng bước của nó, ở bậc 1 và bậc 2. `H` lệch chỉ đỏ ở `H` (`V` tính từ đầu ra thật của `H`), nên bỏ một pass
/// khỏi vòng kiểm là mất hẳn lỗi của pass đó: bỏ bước nào thì chính bước đó phải đỏ.
#[test]
fn backdrop_per_pass_gate_catches_mutants() {
    let _gpu = lock_gpu();
    let Some(kit) = Kit::new() else {
        return;
    };
    let precision = wide_precision(&kit);
    let pipelines = EffectPipelines::new(&kit.device, WIDE);
    let scene = &scenes()[2];
    assert!(scene.name.starts_with('c'));
    let [down, h, v] = [BlurPass::Down, BlurPass::H, BlurPass::V].map(Step::Blur);
    // Lọc 1 và 3 có bão hoà 1,8 (hai lọc kia cũng đổi, vì đột biến đặt 1,7 cho mọi lọc).
    let composes: Vec<_> = expected_steps(4.0).split_off(2);
    for (sigma, first) in [(4.0, h), (12.0, down)] {
        let red = |bug| {
            let checked = per_pass(&kit, &pipelines, scene, sigma, precision, bug);
            let red = failures(sigma, &checked);
            println!("MEASURED đột biến {bug:?}, từng pass, cảnh (c), σ {sigma}: đỏ ở {red:?}");
            red
        };
        assert_eq!(red(None), []);
        assert_eq!(red(Some(Bug::ReadZero)), [first]);
        assert_eq!(red(Some(Bug::ShiftH)), [h]);
        assert_eq!(red(Some(Bug::Sigma)), [h, v]);
        assert_eq!(red(Some(Bug::Saturation)), composes);
        for step in expected_steps(sigma) {
            assert_eq!(red(Some(Bug::Skip(step))), [step]);
        }
    }
}
