//! Test của hai số hạng kính trong `fs_backdrop` (WP-GLASS `gl4`): hạt và viền sáng, với texture dựng sẵn. Tham chiếu là
//! `glass_ref` (`f64`) và khoảng 8 bit của `backdrop_ref`.

use super::*;
use crate::gpu::srgb_probe_tests::adapter_errors;
use crate::graphics::backdrop_ref::{self, INTERVAL_LIMIT, Pane, Root};
use crate::graphics::blur_ref::{Bounds, IRect, Plane};
use crate::graphics::glass_ref::{Glass, LayerPx};
use crate::graphics::layer_ref::Code;

const FLOAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;
/// Gốc của `B̂` trong mọi ca.
const COPY_ORIGIN: [i32; 2] = [-3, -2];
/// Gốc của ảnh nội dung trong [`params`].
const CONTENT_ORIGIN: [i32; 2] = [20, 3];
/// Dòng của `fs_backdrop` gọi hai số hạng.
const CALL: &str = "glass_terms(tone(blurred_backdrop(p, b)), p - params.anchor, distance)";

fn glass(noise: f32, highlight: f32) -> BackdropFilter {
    filter().with_noise(noise).with_highlight(highlight)
}

/// Bộ lọc chỉ có hạt và viền: màu nền không đổi.
fn only(noise: f32, highlight: f32) -> BackdropFilter {
    BackdropFilter::new(8.0)
        .with_noise(noise)
        .with_highlight(highlight)
}

/// [`WGSL`] sau các phép thay; mỗi chuỗi cần thay có đúng một chỗ.
fn edited(edits: &[(&str, &str)]) -> String {
    let mut source = WGSL.to_owned();
    for (from, to) in edits {
        assert_eq!(source.matches(from).count(), 1, "chuỗi cần thay: {from}");
        source = source.replace(from, to);
    }
    source
}

fn rounded(params: &BackdropParams) -> RoundedBox {
    let [x, y, w, h] = params.shape.map(f64::from);
    RoundedBox {
        x0: x,
        y0: y,
        x1: x + w,
        y1: y + h,
        radius: f64::from(params.radius),
    }
}

fn reference_glass(f: &BackdropFilter) -> Glass {
    Glass {
        saturation: f64::from(f.saturation),
        brightness: f64::from(f.brightness),
        tint: linear(f.tint),
        noise: f64::from(f.noise),
        highlight: f64::from(f.highlight),
    }
}

/// Mọi pixel của đích: chỉ số trong ảnh và toạ độ.
fn pixels() -> impl Iterator<Item = (usize, [i32; 2])> {
    (0..SIZE.0 * SIZE.1).map(|i| (i as usize, [(i % SIZE.0) as i32, (i / SIZE.0) as i32]))
}

/// Ảnh vào của một lệnh ghép.
struct Inputs {
    root: Image,
    copy: Image,
    blurred: Image,
    content: Image,
}

impl Inputs {
    fn new(root: Image, blurred: Image) -> Self {
        Self {
            copy: copy_of(&root, COPY_ORIGIN),
            root,
            blurred,
            content: Image::noisy((30, 34), 3),
        }
    }

    fn noisy() -> Self {
        Self::new(Image::noisy(SIZE, 1), Image::noisy((24, 22), 2))
    }

    /// Nền phẳng, không ảnh mờ.
    fn flat(code: Code) -> Self {
        Self::new(
            Image::new(SIZE, |_, _| code),
            Image::new((1, 1), |_, _| [0; 4]),
        )
    }

    /// Chạy `params` (gốc `B̂` là [`COPY_ORIGIN`]) bằng `pipeline`.
    fn draw(
        &self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        layouts: &[wgpu::BindGroupLayout; 2],
        pipeline: &wgpu::RenderPipeline,
        input: wgpu::TextureFormat,
        params: &BackdropParams,
    ) -> Vec<Code> {
        let params = BackdropParams {
            copy_origin: COPY_ORIGIN,
            ..*params
        };
        let draw = Draw {
            pipeline,
            layouts,
            params: &params.encode(),
            images: &[(0, &self.copy), (1, &self.blurred), (2, &self.content)],
            input,
            target: FORMAT,
        };
        let got = draw.over((device, queue), &self.root);
        assert_eq!(got.len(), (SIZE.0 * SIZE.1) as usize);
        got
    }

    /// Lệch mã lớn nhất giữa ảnh `got` của `fs_backdrop` và `glass_pixel`.
    fn worst(&self, got: &[Code], params: &BackdropParams) -> (u8, [i32; 2]) {
        let glass = reference_glass(&params.filter);
        let mut worst = (0, [0; 2]);
        for (i, p) in pixels() {
            let q = p.map(i64::from);
            let b = self.root.at(q[0], q[1]);
            let n0 = params.blurred.map_or(b, |(d, origin)| {
                reference_blur(|x, y| self.blurred.at(x, y), d, origin, q)
            });
            let layer = LayerPx {
                shape: rounded(params),
                scale: f64::from(params.scale),
                opacity: f64::from(params.opacity),
                content: params.content.map_or([0.0; 4], |c| {
                    let [x, y] = [0, 1].map(|i| i64::from(p[i] - c.origin[i]));
                    self.content.at(x, y)
                }),
                tail: &[],
            };
            let want = layer_ref::store_exact(glass_ref::glass_pixel(b, n0, &glass, &layer, p));
            for (g, w) in got[i].iter().zip(want) {
                worst = worst.max((g.abs_diff(w), p));
            }
        }
        worst
    }
}

/// Hạt và viền theo `glass_ref` tại mọi pixel, lệch tối đa 1 mã (ảnh vào `Rgba32Float`): có và không mờ, có và không nội
/// dung, hai scale, tham số vừa và lớn nhất.
#[test]
fn glass_shader_matches_reference() {
    let _gpu = lock_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let pipelines = BackdropPipelines::new(&device, FORMAT, 1);
    let inputs = Inputs::noisy();
    let base = params();
    for filter in [
        only(0.3, 0.0),
        only(0.0, 0.35),
        glass(0.03, 0.35),
        glass(1.0, 1.0),
    ] {
        for scale in [1.0, 2.5] {
            for blurred in [None, Some((1, [16, 10])), Some((4, [-8, -16]))] {
                for content in [None, base.content] {
                    let case = BackdropParams {
                        filter,
                        scale,
                        blurred,
                        content,
                        ..base
                    };
                    let got = inputs.draw(
                        (&device, &queue),
                        &pipelines.layouts,
                        &pipelines.run,
                        FLOAT,
                        &case,
                    );
                    let (diff, p) = inputs.worst(&got, &case);
                    assert!(diff <= 1, "{case:?}, pixel {p:?}: lệch {diff} mã");
                }
            }
        }
    }
}

/// I-G1: hạt 0 và viền 0 cho đúng từng byte ảnh của shader không gọi hai số hạng, ở cả hai định dạng ảnh vào.
#[test]
fn glass_zero_terms_equal_backdrop() {
    let _gpu = lock_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let bare = edited(&[(CALL, "tone(blurred_backdrop(p, b))")]);
    let bare = BackdropPipelines::from_source(&device, &bare, FORMAT, 1, BACKDROP_PARAMS_SIZE);
    let full = BackdropPipelines::new(&device, FORMAT, 1);
    let inputs = Inputs::noisy();
    for format in [FLOAT, FORMAT] {
        for blurred in [None, Some((1, [16, 10])), Some((4, [-8, -16]))] {
            for scale in [1.0, 2.5] {
                for base in [BackdropFilter::new(8.0), filter()] {
                    let run = |pipelines: &BackdropPipelines, noise, highlight| {
                        let case = BackdropParams {
                            filter: base.with_noise(noise).with_highlight(highlight),
                            blurred,
                            scale,
                            ..params()
                        };
                        let gpu = (&device, &queue);
                        inputs.draw(gpu, &pipelines.layouts, &pipelines.run, format, &case)
                    };
                    let want = run(&bare, 0.0, 0.0);
                    assert!(run(&full, 0.0, 0.0) == want, "{format:?}, {blurred:?}");
                    // Phép so có nghĩa: từng số hạng khác 0 thì đổi ảnh.
                    assert!(run(&full, 0.1, 0.0) != want);
                    assert!(run(&full, 0.0, 0.1) != want);
                }
            }
        }
    }
}

/// I-G4: viền chỉ đổi pixel cách mép dưới `W = 1 dp × scale`, và làm sáng các pixel đó.
#[test]
fn highlight_confined_to_rim() {
    let _gpu = lock_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let pipelines = BackdropPipelines::new(&device, FORMAT, 1);
    let inputs = Inputs::flat([40, 60, 80, 255]);
    for scale in [1.0, 2.0, 3.5] {
        let run = |highlight| {
            let case = BackdropParams {
                filter: only(0.05, highlight),
                blurred: None,
                content: None,
                scale,
                ..params()
            };
            let gpu = (&device, &queue);
            inputs.draw(gpu, &pipelines.layouts, &pipelines.run, FLOAT, &case)
        };
        let (off, on) = (run(0.0), run(0.35));
        let shape = rounded(&params());
        let (mut rim, mut flat) = (0, 0);
        for (i, p) in pixels() {
            let d = shape.inside_distance(p.map(|c| f64::from(c) + 0.5));
            if d >= f64::from(scale) || d <= -0.5 {
                assert_eq!(on[i], off[i], "scale {scale}, pixel {p:?}, cách mép {d}");
                flat += 1;
            } else if d > -0.25 && d < 0.75 * f64::from(scale) {
                assert!(
                    (0..3).all(|c| on[i][c] > off[i][c]),
                    "scale {scale}, pixel {p:?}, cách mép {d}: {:?}, {:?}",
                    on[i],
                    off[i]
                );
                rim += 1;
            }
        }
        assert!(rim > 80 && flat > 1000, "viền {rim}, ngoài viền {flat}");
    }
}

/// Hình đối xứng trên nền phẳng cho viền đối xứng từng byte, ngang và dọc.
#[test]
fn highlight_symmetric_shape() {
    let _gpu = lock_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let pipelines = BackdropPipelines::new(&device, FORMAT, 1);
    let inputs = Inputs::flat([40, 60, 80, 255]);
    // Tâm hình trùng tâm đích.
    let case = BackdropParams {
        filter: only(0.0, 0.35),
        shape: [11.75, 8.25, 40.5, 31.5],
        blurred: None,
        content: None,
        scale: 3.0,
        ..params()
    };
    let gpu = (&device, &queue);
    let got = inputs.draw(gpu, &pipelines.layouts, &pipelines.run, FLOAT, &case);
    let at = |x: u32, y: u32| got[(y * SIZE.0 + x) as usize];
    for (i, p) in pixels() {
        let [x, y] = p.map(|c| c as u32);
        assert_eq!(got[i], at(SIZE.0 - 1 - x, y), "ngang, pixel {p:?}");
        assert_eq!(got[i], at(x, SIZE.1 - 1 - y), "dọc, pixel {p:?}");
    }
    // Có viền ở cả bốn cạnh, không có ở giữa.
    let middle = at(32, 24);
    for (x, y) in [(12, 24), (51, 24), (32, 9), (32, 38)] {
        assert!(at(x, y)[0] > middle[0] + 10, "cạnh ({x}, {y})");
    }
}

/// I-G2: nền cuộn dưới bảng đứng yên (kể cả khi gốc vùng thu đổi theo) thì phần hạt của từng pixel không đổi.
#[test]
fn noise_static_when_background_scrolls() {
    let _gpu = lock_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let pipelines = BackdropPipelines::new(&device, FORMAT, 1);
    // Sọc dọc và ngang của hai mức xám đục.
    let grey = |x: i32, y: i32| {
        let light = (x.div_euclid(8) + y.div_euclid(6)).rem_euclid(2) == 0;
        let v = if light { 150 } else { 120 };
        [v, v, v, 255]
    };
    let shape = rounded(&params());
    let anchor = glass_ref::anchor(&shape);
    for (scroll, n_origin) in [([0, 0], [-4, -4]), ([5, 3], [-9, -7]), ([-13, 40], [-1, 0])] {
        let scene = |x: i32, y: i32| grey(x + scroll[0], y + scroll[1]);
        let inputs = Inputs::new(
            Image::new(SIZE, |x, y| scene(x as i32, y as i32)),
            Image::new((80, 64), |x, y| {
                scene(x as i32 + n_origin[0], y as i32 + n_origin[1])
            }),
        );
        let case = BackdropParams {
            filter: only(0.2, 0.0),
            blurred: Some((1, n_origin)),
            content: None,
            opacity: 1.0,
            anchor,
            ..params()
        };
        let gpu = (&device, &queue);
        let got = inputs.draw(gpu, &pipelines.layouts, &pipelines.run, FLOAT, &case);
        let mut inside = 0;
        for (i, p) in pixels() {
            if shape.mask(p.map(|c| f64::from(c) + 0.5)) < 1.0 {
                continue;
            }
            let grain = layer_ref::load(got[i])[0] - layer_ref::load(scene(p[0], p[1]))[0];
            let at = [p[0] - anchor[0], p[1] - anchor[1]];
            let want = 0.2 * glass_ref::noise_value(at, glass_ref::GLASS_NOISE_SEED);
            // Nửa bước mã ở mức xám sáng nhất (0,41 tuyến tính) là 0,003; biên độ hạt là 0,1.
            assert!(
                (grain - want).abs() < 0.004,
                "cuộn {scroll:?}, pixel {p:?}: hạt {grain}, cần {want}"
            );
            inside += 1;
        }
        assert!(inside > 1000, "{inside} pixel");
    }
}

/// I-G2: bảng dịch nguyên pixel thì ảnh dịch theo từng byte, kể cả khi góc trên-trái ở ngoài đích.
#[test]
fn glass_moves_with_the_panel() {
    let _gpu = lock_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let pipelines = BackdropPipelines::new(&device, FORMAT, 1);
    let inputs = Inputs::flat([120, 90, 60, 255]);
    let run = |x: f32, y: f32| {
        let mut case = BackdropParams {
            filter: glass(0.3, 0.35),
            shape: [x, y, 40.0, 30.5],
            blurred: None,
            content: None,
            ..params()
        };
        case.anchor = glass_ref::anchor(&rounded(&case));
        let gpu = (&device, &queue);
        inputs.draw(gpu, &pipelines.layouts, &pipelines.run, FLOAT, &case)
    };
    let (from, to) = (run(-5.5, -3.25), run(6.5, 5.75));
    let mut distinct = std::collections::BTreeSet::new();
    for (i, [x, y]) in pixels() {
        let (x, y) = (x as u32 + 12, y as u32 + 9);
        if x < SIZE.0 && y < SIZE.1 {
            assert_eq!(from[i], to[(y * SIZE.0 + x) as usize], "tới ({x}, {y})");
            distinct.insert(from[i]);
        }
    }
    assert!(distinct.len() > 20, "ảnh phải có hạt");
}

/// I-G7, phần shader: `fs_backdrop_solid` không đọc hạt và viền; nội dung và đuôi của nó giữ nguyên.
#[test]
fn glass_fallback_equals_backdrop_fallback() {
    let _gpu = lock_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let pipelines = BackdropPipelines::new(&device, FORMAT, 1);
    let inputs = Inputs::noisy();
    let run = |filter| {
        let case = BackdropParams {
            filter,
            tail: encode_tail(&tail()),
            ..params()
        };
        let gpu = (&device, &queue);
        inputs.draw(gpu, &pipelines.layouts, &pipelines.solid, FLOAT, &case)
    };
    assert!(run(glass(1.0, 1.0)) == run(filter()));
}

/// G-K2 cho riêng lệnh ghép: ảnh vào sRGB 8 bit như khi chạy thật, mỗi pixel nằm trong khoảng của `glass_interval` qua
/// `composite`, với `δ`, `ε_q` của adapter đang chạy. Ảnh mờ dựng sẵn nên khoảng không cộng dồn qua các pass mờ.
#[test]
fn glass_gpu_in_interval() {
    let _gpu = lock_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let errors = adapter_errors(&device.adapter_info()).backdrop;
    let delta = errors.delta;
    let pipelines = BackdropPipelines::new(&device, FORMAT, 1);
    let inputs = Inputs::noisy();
    let whole = IRect {
        x0: 0,
        y0: 0,
        x1: i64::from(SIZE.0),
        y1: i64::from(SIZE.1),
    };
    let root = Root {
        region: whole,
        target: whole,
        codes: inputs.root.codes.clone(),
    };
    // Texel của ảnh vào, giải mã lệch `offset` mã; ngoài ảnh là 0.
    let texel = |image: &Image, x: i64, y: i64, offset: f64| {
        let (w, h) = (i64::from(image.size.0), i64::from(image.size.1));
        if x < 0 || y < 0 || x >= w || y >= h {
            return [0.0; 4];
        }
        backdrop_ref::load(image.codes[(y * w + x) as usize], offset)
    };
    for filter in [only(0.03, 0.35), glass(0.03, 0.35), glass(0.3, 1.0)] {
        for scale in [1.0, 2.5] {
            for level in [(1, [16, 10]), (4, [-8, -16])] {
                let case = BackdropParams {
                    filter,
                    scale,
                    blurred: Some(level),
                    ..params()
                };
                let shape = rounded(&case);
                let blur = |offset: f64| {
                    let (d, origin) = level;
                    let at = |x, y| texel(&inputs.blurred, x, y, offset);
                    let v: Vec<Lin> = pixels()
                        .map(|(_, p)| reference_blur(at, d, origin, p.map(i64::from)))
                        .collect();
                    [0, 1, 2, 3].map(|c| {
                        let plane = v.iter().map(|v| v[c]).collect();
                        Plane::new(SIZE.0 as usize, SIZE.1 as usize, plane)
                    })
                };
                let n0 = Bounds {
                    lo: blur(-delta),
                    hi: blur(delta),
                };
                let content = |[x, y]: [i64; 2]| {
                    let m = shape.mask([x as f64 + 0.5, y as f64 + 0.5]);
                    let [cx, cy] = CONTENT_ORIGIN.map(i64::from);
                    let at = |offset| {
                        layer_ref::scale(texel(&inputs.content, x - cx, y - cy, offset), m)
                    };
                    (at(-delta), at(delta))
                };
                let pane = Pane {
                    shape,
                    opacity: f64::from(case.opacity),
                    glass: reference_glass(&filter),
                    scale: f64::from(scale),
                    content: &content,
                };
                let want = backdrop_ref::composite(&root, &pane, &whole, &n0, errors.precision());
                let gpu = (&device, &queue);
                let got = inputs.draw(gpu, &pipelines.layouts, &pipelines.run, FORMAT, &case);
                let mut width = 0;
                for (i, p) in pixels() {
                    let (lo, hi) = want[i];
                    for c in 0..4 {
                        assert!(
                            lo[c] <= got[i][c] && got[i][c] <= hi[c],
                            "{case:?}, pixel {p:?}, kênh {c}: {} ngoài {}..{}",
                            got[i][c],
                            lo[c],
                            hi[c]
                        );
                        width = width.max(hi[c] - lo[c]);
                    }
                }
                println!("MEASURED {filter:?}, scale {scale}, {level:?}: rộng nhất {width} mã");
                assert!(width <= INTERVAL_LIMIT, "khoảng rộng {width} mã");
            }
        }
    }
}

/// Phép so của [`glass_shader_matches_reference`] bắt mọi đột biến của hai số hạng: dấu, gốc neo, thứ tự với `tint` và mặt
/// nạ, thứ tự hạt và viền, kẹp, seed, alpha của viền.
#[test]
fn glass_shader_mutants_are_caught() {
    let _gpu = lock_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    const BEHIND: &str = "let behind = mask * n + (1.0 - mask) * b;";
    const GRAIN: &str = "apply_noise(n, params.glass.x, GLASS_NOISE_SEED, at)";
    const RIM: &str = "clamp(1.0 + distance / params.glass.z, 0.0, 1.0)";
    const COVER: &str = "return rim + (1.0 - rim) * grained;";
    let mutants: [(&str, &[(&str, &str)]); 14] = [
        ("dấu hạt", &[("c.rgb + grain", "c.rgb - grain")]),
        (
            "bỏ kẹp hạt",
            &[(
                "clamp(c.rgb + grain, vec3(0.0), vec3(c.a))",
                "c.rgb + grain",
            )],
        ),
        (
            "hạt neo theo khung",
            &[(
                CALL,
                "glass_terms(tone(blurred_backdrop(p, b)), p, distance)",
            )],
        ),
        (
            "hạt neo theo vùng thu",
            &[(
                CALL,
                "glass_terms(tone(blurred_backdrop(p, b)), p - params.n_origin, distance)",
            )],
        ),
        (
            "trước `tint`",
            &[(
                CALL,
                "tone(glass_terms(blurred_backdrop(p, b), p - params.anchor, distance))",
            )],
        ),
        (
            "sau mặt nạ",
            &[
                (CALL, "tone(blurred_backdrop(p, b))"),
                (
                    BEHIND,
                    "let behind = glass_terms(mask * n + (1.0 - mask) * b, p - params.anchor, distance);",
                ),
            ],
        ),
        ("bỏ hạt", &[(GRAIN, "n")]),
        (
            "seed",
            &[("GLASS_NOISE_SEED = 0u", "GLASS_NOISE_SEED = 1u")],
        ),
        (
            "dấu khoảng cách",
            &[("1.0 + distance /", "1.0 - distance /")],
        ),
        ("bỏ kẹp viền", &[(RIM, "(1.0 + distance / params.glass.z)")]),
        ("viền không nhân `highlight`", &[("params.glass.y * ", "")]),
        (
            "bề rộng viền 1 px",
            &[("distance / params.glass.z", "distance")],
        ),
        (
            "viền trước hạt",
            &[
                (GRAIN, "n"),
                (
                    COVER,
                    "return apply_noise(rim + (1.0 - rim) * n, params.glass.x, GLASS_NOISE_SEED, at);",
                ),
            ],
        ),
        (
            "viền không phủ alpha",
            &[(
                COVER,
                "return vec4(vec3(rim), 0.0) + (1.0 - rim) * grained;",
            )],
        ),
    ];
    let inputs = Inputs::noisy();
    let case = BackdropParams {
        filter: glass(0.6, 0.35),
        scale: 2.5,
        content: None,
        ..params()
    };
    let worst = |source: &str| {
        let kind = BackdropPipelines::from_source(&device, source, FORMAT, 1, BACKDROP_PARAMS_SIZE);
        let got = inputs.draw((&device, &queue), &kind.layouts, &kind.run, FLOAT, &case);
        inputs.worst(&got, &case).0
    };
    assert!(worst(WGSL) <= 1);
    for (name, edits) in mutants {
        let diff = worst(&edited(edits));
        println!("MEASURED đột biến {name}: lệch {diff} mã");
        assert!(diff > 1, "đột biến không bị bắt: {name}");
    }
}
