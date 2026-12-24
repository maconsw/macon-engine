//! Test của đuôi bộ lọc nội dung và lệnh ghép lớp không `Backdrop`: byte uniform theo bảng C.1 của WP-GLASS, băm CPU và
//! GPU cùng bit, pixel của shader so với tham chiếu `f64` (`graphics/glass_ref.rs`). Ảnh vào dựng sẵn, không qua bộ vẽ.

use super::super::backdrop_pass::{BackdropParams, BackdropPipelines, ContentImage};
use super::super::format_tests::software_device;
use super::super::scope::with_frame_scopes;
use super::kit_tests::{Draw, Image};
use super::*;
use crate::graphics::effect::{BackdropFilter, Blur, ColorMatrix, Effect, Noise};
use crate::graphics::glass_ref::{self, Filter, noise_hash, noise_value};
use crate::graphics::layer_ref::{self, Code, Lin, RoundedBox};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const FLOAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;
const SIZE: (u32, u32) = (64, 48);

fn noise(amount: f32, seed: u32) -> EffectEntry {
    Noise::new(amount).with_seed(seed).into()
}

fn brightness(b: f32) -> EffectEntry {
    ColorMatrix::brightness(b).into()
}

/// `a' = 0,5 · a + 0,25`: nhân mặt nạ trước hay sau ma trận cho hai kết quả khác nhau (C.8).
fn alpha_row() -> EffectEntry {
    let mut m = ColorMatrix::IDENTITY.m;
    (m[18], m[19]) = (0.5, 0.25);
    ColorMatrix::new(m).into()
}

/// Đuôi viết theo kiểu của tham chiếu.
fn reference(tail: &[EffectEntry]) -> Vec<Filter> {
    let filter = |entry: &EffectEntry| match *entry {
        EffectEntry::ColorMatrix(m) => Filter::Matrix(m.m.map(f64::from)),
        EffectEntry::Noise(n) => Filter::Noise {
            amount: f64::from(n.amount),
            seed: n.seed,
        },
        _ => panic!("không thuộc đuôi: {entry:?}"),
    };
    tail.iter().map(filter).collect()
}

const SHAPE: ShapeMask = ShapeMask {
    rect: [9.5, 6.25, 40.0, 30.5],
    radius: 7.0,
};

/// [`SHAPE`] của tham chiếu.
fn shape_ref() -> RoundedBox {
    RoundedBox {
        x0: 9.5,
        y0: 6.25,
        x1: 49.5,
        y1: 36.75,
        radius: 7.0,
    }
}

/// Mặt nạ của [`SHAPE`] tại tâm pixel `p`.
fn mask_at(p: [i32; 2]) -> f64 {
    shape_ref().mask(p.map(|c| f64::from(c) + 0.5))
}

fn params(tail: &[EffectEntry]) -> ComposeParams {
    ComposeParams {
        tail: encode_tail(tail),
        anchor: [9, 6],
        mask: Some(SHAPE),
        c_origin: [5, 3],
        opacity: 0.75,
    }
}

fn pixel(i: usize) -> [i32; 2] {
    let i = i as u32;
    [(i % SIZE.0) as i32, (i / SIZE.0) as i32]
}

/// Lệch mã lớn nhất giữa ảnh `got` và `want(p)`; quá `limit` là lỗi.
fn compare(got: &[Code], limit: u8, what: &str, want: impl Fn([i32; 2]) -> Lin) -> u8 {
    assert_eq!(got.len(), (SIZE.0 * SIZE.1) as usize);
    let mut worst = 0;
    for (i, code) in got.iter().enumerate() {
        let p = pixel(i);
        let want = layer_ref::store_exact(want(p));
        for (g, w) in code.iter().zip(want) {
            worst = worst.max(g.abs_diff(w));
        }
        assert!(
            worst <= limit,
            "{what}, pixel {p:?}: {code:?}, cần {want:?}"
        );
    }
    worst
}

// ---------------------------------------------------------------- mã hoá trên CPU

/// Ô `i` là phần tử thứ `i` của đuôi, đúng thứ tự danh sách; seed và biên độ không lẫn giữa hai hạt (PG-13, PG-14).
#[test]
fn compose_tail_encode_order() {
    let tail = encode_tail(&[noise(0.25, 1), brightness(0.5), noise(0.75, 2)]);
    assert_eq!(tail.kinds, [2, 1, 2, 0]);
    assert_eq!(tail.seeds, [1, 0, 2, 0]);
    assert_eq!(tail.count(), 3);
    let mut want = [[0.0; 20]; 4];
    want[0][0] = 0.25;
    (want[1][0], want[1][6], want[1][12], want[1][18]) = (0.5, 0.5, 0.5, 1.0);
    want[2][0] = 0.75;
    assert_eq!(tail.params, want);

    // Cùng nội dung trên byte: `params[5i]` ở offset 32 + 80i.
    let bytes: [u8; 352] = pack(tail.words());
    let mut expected = [0; 352];
    for (at, word) in [
        (0, 2u32),
        (4, 1),
        (8, 2),
        (16, 1),
        (24, 2),
        (32, 0x3e80_0000),
        (112, 0x3f00_0000),
        (136, 0x3f00_0000),
        (160, 0x3f00_0000),
        (184, 0x3f80_0000),
        (192, 0x3f40_0000),
    ] {
        expected[at..at + 4].copy_from_slice(&word.to_le_bytes());
    }
    assert_eq!(bytes, expected);

    assert_eq!(encode_tail(&[]), FilterTail::default());
    assert_eq!(encode_tail(&[noise(1.0, 7); 4]).seeds, [7; 4]);
}

/// Đuôi gộp vào pass ghép: các `ColorMatrix`, `Noise` sau bộ lọc cuối cùng cần pass riêng.
#[test]
fn trailing_filters_stop_at_the_last_spatial_filter() {
    let blur = EffectEntry::from(Effect::Blur(Blur::new(4.0)));
    let backdrop = EffectEntry::from(BackdropFilter::new(8.0));
    let (m, n) = (brightness(0.5), noise(0.5, 1));
    for (list, want) in [
        (vec![], 0),
        (vec![blur], 0),
        (vec![m, n], 2),
        (vec![backdrop, n, m], 2),
        (vec![m, blur, n], 1),
        (vec![backdrop, m, blur], 0),
    ] {
        assert_eq!(trailing_filters(&list), &list[list.len() - want..]);
    }
}

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("4 byte"))
}

fn floats<const N: usize>(bytes: &[u8], at: usize) -> [f32; N] {
    std::array::from_fn(|i| f32::from_bits(word(bytes, at + 4 * i)))
}

fn ints<const N: usize>(bytes: &[u8], at: usize) -> [i32; N] {
    std::array::from_fn(|i| word(bytes, at + 4 * i) as i32)
}

/// Mỗi trường nằm đúng offset của bảng `ComposeParams` (C.1).
#[test]
fn compose_params_layout() {
    let tail = [noise(0.25, 9), brightness(0.5)];
    let case = ComposeParams {
        anchor: [-9, 6],
        c_origin: [5, -3],
        ..params(&tail)
    };
    let bytes = case.encode();
    assert_eq!(bytes[..352], pack::<352>(encode_tail(&tail).words()));
    assert_eq!(floats(&bytes, 352), SHAPE.rect);
    assert_eq!(floats(&bytes, 368), [7.0, 0.0, 0.0, 0.0]);
    assert_eq!(ints(&bytes, 384), [-9, 6, 5, -3]);
    assert_eq!(floats(&bytes, 400), [0.75]);
    // Cờ nhân mặt nạ (bit 1) và số ô.
    assert_eq!(ints(&bytes, 404), [2, 2, 0]);

    let bare = ComposeParams { mask: None, ..case }.encode();
    assert_eq!(bare[352..384], [0; 32]);
    assert_eq!(ints(&bare, 404), [0, 2, 0]);
}

/// Mỗi trường nằm đúng offset của bảng `SingleFilterParams` (C.1).
#[test]
fn filter_params_layout() {
    let case = FilterParams {
        filter: noise(0.25, 9),
        anchor: [-9, 6],
        src_origin: [5, -3],
        mask: Some(SHAPE),
    };
    let bytes = case.encode();
    assert_eq!(ints(&bytes, 0), [2, 0, 0, 0, 9, 0, 0, 0]);
    assert_eq!(floats::<2>(&bytes, 32), [0.25, 0.0]);
    assert_eq!(ints(&bytes, 112), [-9, 6, 5, -3]);
    assert_eq!(floats(&bytes, 128), SHAPE.rect);
    assert_eq!(floats(&bytes, 144), [7.0, 0.0, 0.0, 0.0]);
    assert_eq!(ints(&bytes, 160), [2, 0, 0, 0]);

    let matrix = FilterParams {
        filter: alpha_row(),
        mask: None,
        ..case
    }
    .encode();
    assert_eq!(ints(&matrix, 0), [1, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(floats::<2>(&matrix, 32 + 4 * 18), [0.5, 0.25]);
    assert_eq!(ints(&matrix, 160), [0]);
}

/// wgpu nhận mọi entry; cỡ uniform khai báo đúng bằng cỡ struct WGSL (nhỏ hơn 16 byte là lỗi).
#[test]
fn compose_uniform_size_matches_wgsl() {
    let _gpu = crate::gpu::test_gpu();
    let Some((device, _queue)) = software_device() else {
        return;
    };
    let compose = |samples, size| {
        let (_, errors) = with_frame_scopes(&device, || {
            ComposePipeline::with_binding_size(&device, FORMAT, samples, size)
        });
        errors.validation
    };
    assert_eq!(compose(1, COMPOSE_PARAMS_SIZE), None);
    assert_eq!(compose(4, COMPOSE_PARAMS_SIZE), None);
    assert!(compose(1, COMPOSE_PARAMS_SIZE - 16).is_some());
    let filter = |size| {
        let (_, errors) = with_frame_scopes(&device, || {
            FilterPipelines::with_binding_size(&device, FORMAT, size)
        });
        errors.validation
    };
    assert_eq!(filter(FILTER_PARAMS_SIZE), None);
    assert!(filter(FILTER_PARAMS_SIZE - 16).is_some());
}

// ---------------------------------------------------------------- băm

/// Băm và giá trị hạt của WGSL bằng của tham chiếu **từng bit** (I-G3, D-G1), 4.096 điểm mỗi ca, gồm toạ độ âm và mép
/// miền `i32`. Mỗi `u32` ra bằng bốn byte của đích `Rgba8Unorm`.
#[test]
fn noise_hash_cpu_equals_gpu() {
    let _gpu = crate::gpu::test_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    const PROBE: &str = "
        @group(0) @binding(0) var<uniform> probe: vec4<i32>;
        @fragment
        fn fs_probe(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
            let at = vec2<i32>(position.xy) + probe.xy;
            let seed = bitcast<u32>(probe.z);
            if probe.w == 0 {
                return unpack4x8unorm(noise_hash(at, seed));
            }
            return unpack4x8unorm(bitcast<u32>(noise_value(at, seed)));
        }";
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("noise probe"),
        source: wgpu::ShaderSource::Wgsl(format!("{WGSL}{PROBE}").into()),
    });
    let layouts = [
        params_layout(&device, "noise probe", 16),
        images_layout(&device, "noise probe", &[]),
    ];
    let target = wgpu::TextureFormat::Rgba8Unorm;
    let pipeline = Fullscreen {
        shader: &shader,
        vertex: "vs_backdrop",
        layouts: &layouts,
        format: target,
        samples: 1,
    }
    .pipeline(&device, "fs_probe", None);
    let root = Image::new((64, 64), |_, _| [0; 4]);
    for (origin, seed) in [
        ([0, 0], 0),
        ([-32, -32], 1),
        ([i32::MIN, i32::MAX - 63], 2),
        ([8128, -8191], u32::MAX),
    ] {
        for value in [false, true] {
            let params: [u8; 16] =
                pack([origin[0], origin[1], seed as i32, value.into()].map(i32::to_le_bytes));
            let draw = Draw {
                pipeline: &pipeline,
                layouts: &layouts,
                params: &params,
                images: &[],
                input: FLOAT,
                target,
            };
            let got = draw.over((&device, &queue), &root);
            assert_eq!(got.len(), 4096);
            for (i, code) in got.iter().enumerate() {
                let at = [origin[0] + i as i32 % 64, origin[1] + i as i32 / 64];
                let want = if value {
                    (noise_value(at, seed) as f32).to_bits()
                } else {
                    noise_hash(at, seed)
                };
                assert_eq!(u32::from_le_bytes(*code), want, "{at:?} seed {seed}");
            }
        }
    }
}

// ---------------------------------------------------------------- pixel

/// `fs_compose` lệch tham chiếu tối đa 1 mã ở mọi pixel: đuôi rỗng tới đủ bốn ô, có và không mặt nạ, nền và nội dung
/// trong suốt một phần, gốc neo khác gốc ảnh. Ảnh vào `Rgba32Float`, như test lệnh ghép backdrop.
#[test]
fn compose_shader_matches_reference() {
    let _gpu = crate::gpu::test_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let pipeline = ComposePipeline::new(&device, FORMAT, 1);
    let root = Image::noisy(SIZE, 1);
    let content = Image::noisy((50, 40), 3);
    let tails = [
        vec![],
        vec![alpha_row()],
        vec![noise(0.4, 5)],
        vec![
            ColorMatrix::saturate(1.8).into(),
            noise(0.3, 1),
            ColorMatrix::contrast(1.4).into(),
            noise(0.2, 2),
        ],
    ];
    let mut worst = 0;
    for tail in &tails {
        for mask in [None, Some(SHAPE)] {
            let case = ComposeParams {
                mask,
                ..params(tail)
            };
            let draw = Draw {
                pipeline: &pipeline.pipeline,
                layouts: &pipeline.layouts,
                params: &case.encode(),
                images: &[(2, &content)],
                input: FLOAT,
                target: FORMAT,
            };
            let got = draw.over((&device, &queue), &root);
            let filters = reference(tail);
            let what = format!("{tail:?}, mặt nạ {}", mask.is_some());
            worst = worst.max(compare(&got, 1, &what, |p| {
                let c = content.at(i64::from(p[0] - 5), i64::from(p[1] - 3));
                let m = if mask.is_some() { mask_at(p) } else { 1.0 };
                let c = glass_ref::content_term(c, m, &filters, [p[0] - 9, p[1] - 6]);
                let b = root.at(p[0].into(), p[1].into());
                layer_ref::over(layer_ref::scale(c, 0.75), b)
            }));
        }
    }
    println!("MEASURED fs_compose: lệch nhiều nhất {worst} mã");
}

/// Mặt nạ nhân **trước** đuôi (PG-21): ở mép, hai thứ tự cách nhau nhiều hơn dung sai và GPU theo đúng thứ tự.
#[test]
fn compose_mask_before_tail_gpu() {
    let _gpu = crate::gpu::test_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let pipeline = ComposePipeline::new(&device, FORMAT, 1);
    let root = Image::new(SIZE, |_, _| [0, 0, 0, 255]);
    let content = Image::new(SIZE, |_, _| [200, 120, 60, 255]);
    let tail = [alpha_row()];
    let case = ComposeParams {
        c_origin: [0, 0],
        opacity: 1.0,
        ..params(&tail)
    };
    let draw = Draw {
        pipeline: &pipeline.pipeline,
        layouts: &pipeline.layouts,
        params: &case.encode(),
        images: &[(2, &content)],
        input: FLOAT,
        target: FORMAT,
    };
    let got = draw.over((&device, &queue), &root);
    let filters = reference(&tail);
    let (black, c) = ([0.0, 0.0, 0.0, 1.0], content.at(0, 0));
    compare(&got, 1, "mặt nạ trước đuôi", |p| {
        layer_ref::over(
            glass_ref::content_term(c, mask_at(p), &filters, [0; 2]),
            black,
        )
    });
    let told_apart = got.iter().enumerate().filter(|(i, code)| {
        let after = layer_ref::scale(
            glass_ref::apply_tail(c, &filters, [0; 2]),
            mask_at(pixel(*i)),
        );
        code[0].abs_diff(layer_ref::store_exact(layer_ref::over(after, black))[0]) > 2
    });
    assert!(told_apart.count() > 20, "ca không phân biệt hai thứ tự");
}

/// Ca cố định của kế hoạch (WP-GLASS A.6): ba đuôi trộn loại, bốn pixel, mã viết sẵn, ±1. Chạy ở lệnh ghép thường và ở
/// lệnh ghép có `Backdrop` σ 0 (nội dung đục nên không thấy nền).
#[test]
fn compose_mixed_tail_order_gpu() {
    let _gpu = crate::gpu::test_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let compose = ComposePipeline::new(&device, FORMAT, 1);
    let backdrop = BackdropPipelines::new(&device, FORMAT, 1);
    let root = Image::new(SIZE, |_, _| [0, 0, 0, 255]);
    let content = Image::new((32, 16), |_, _| [231, 231, 231, 255]);
    let rect = [0.0, 0.0, 32.0, 16.0];
    let (n1, n2, half) = (noise(0.5, 1), noise(0.5, 2), brightness(0.5));
    for (tail, want) in [
        ([n1, half, n2], [155, 204, 168, 181]),
        ([half, n1, n2], [157, 223, 146, 161]),
        ([n1, half, n1], [176, 223, 87, 84]),
    ] {
        let plain = ComposeParams {
            tail: encode_tail(&tail),
            anchor: [0; 2],
            mask: Some(ShapeMask { rect, radius: 0.0 }),
            c_origin: [0; 2],
            opacity: 1.0,
        };
        let glass = BackdropParams {
            filter: BackdropFilter::new(0.0),
            shape: rect,
            radius: 0.0,
            copy_origin: [0; 2],
            blurred: None,
            content: Some(ContentImage {
                origin: [0; 2],
                masked_here: true,
            }),
            opacity: 1.0,
            tail: encode_tail(&tail),
            anchor: [0; 2],
        };
        for input in [FLOAT, FORMAT] {
            let draws = [
                Draw {
                    pipeline: &compose.pipeline,
                    layouts: &compose.layouts,
                    params: &plain.encode(),
                    images: &[(2, &content)],
                    input,
                    target: FORMAT,
                },
                Draw {
                    pipeline: &backdrop.run,
                    layouts: &backdrop.layouts,
                    params: &glass.encode(),
                    images: &[(0, &root), (1, &root), (2, &content)],
                    input,
                    target: FORMAT,
                },
            ];
            for (i, draw) in draws.iter().enumerate() {
                let got = draw.over((&device, &queue), &root);
                for (x, w) in (8..12).zip(want) {
                    let code = got[8 * SIZE.0 as usize + x];
                    let near = |v: u8| i32::from(v).abs_diff(w) <= 1;
                    assert!(
                        code[..3].iter().all(|v| near(*v)) && code[3] == 255,
                        "lệnh {i}, {input:?}, x {x}, {tail:?}: {code:?}, cần {w}"
                    );
                }
            }
        }
    }
}

/// Hệ số lớn nhất của `f32` (C-G10): kênh R ra đúng 0, không vô cực hay NaN, ở cả lệnh ghép lẫn pass riêng.
#[test]
fn color_matrix_gpu_huge_coeffs() {
    let _gpu = crate::gpu::test_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let compose = ComposePipeline::new(&device, FORMAT, 1);
    let filters = FilterPipelines::new(&device, FORMAT);
    let root = Image::new(SIZE, |_, _| [0; 4]);
    let white = Image::new(SIZE, |_, _| [255; 4]);
    let mut assigned = ColorMatrix::IDENTITY;
    assigned.m[..5].copy_from_slice(&[f32::MAX, f32::MAX, -f32::MAX, -f32::MAX, 0.0]);
    for entry in [
        ColorMatrix::new(assigned.m).into(),
        EffectEntry::from(assigned).effective(),
    ] {
        let merged = ComposeParams {
            tail: encode_tail(&[entry]),
            anchor: [0; 2],
            mask: None,
            c_origin: [0; 2],
            opacity: 1.0,
        };
        let separate = FilterParams {
            filter: entry,
            anchor: [0; 2],
            src_origin: [0; 2],
            mask: None,
        };
        let draws = [
            Draw {
                pipeline: &compose.pipeline,
                layouts: &compose.layouts,
                params: &merged.encode(),
                images: &[(2, &white)],
                input: FORMAT,
                target: FORMAT,
            },
            Draw {
                pipeline: filters.of(&entry),
                layouts: &filters.layouts,
                params: &separate.encode(),
                images: &[(0, &white)],
                input: FORMAT,
                target: FORMAT,
            },
        ];
        for draw in &draws {
            let got = draw.over((&device, &queue), &root);
            assert!(got.iter().all(|c| *c == [0, 255, 255, 255]), "{:?}", got[0]);
        }
    }
}

/// Pass riêng (`fs_color_matrix`, `fs_noise`) ghi thay đích, lệch tham chiếu tối đa 1 mã; nhân mặt nạ khi là bước đầu.
#[test]
fn separate_filter_passes_match_reference() {
    let _gpu = crate::gpu::test_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let pipelines = FilterPipelines::new(&device, FORMAT);
    let root = Image::noisy(SIZE, 1);
    let source = Image::noisy((50, 40), 3);
    let mut worst = 0;
    for filter in [
        ColorMatrix::saturate(1.8).into(),
        alpha_row(),
        noise(0.4, 5),
    ] {
        for mask in [None, Some(SHAPE)] {
            let case = FilterParams {
                filter,
                anchor: [9, 6],
                src_origin: [5, 3],
                mask,
            };
            let draw = Draw {
                pipeline: pipelines.of(&filter),
                layouts: &pipelines.layouts,
                params: &case.encode(),
                images: &[(0, &source)],
                input: FLOAT,
                target: FORMAT,
            };
            let got = draw.over((&device, &queue), &root);
            let tail = reference(&[filter]);
            let what = format!("{filter:?}, mặt nạ {}", mask.is_some());
            worst = worst.max(compare(&got, 1, &what, |p| {
                let c = source.at(i64::from(p[0] - 5), i64::from(p[1] - 3));
                let m = if mask.is_some() { mask_at(p) } else { 1.0 };
                glass_ref::content_term(c, m, &tail, [p[0] - 9, p[1] - 6])
            }));
        }
    }
    println!("MEASURED pass riêng: lệch nhiều nhất {worst} mã");
}

/// Hình của lớp sang tham số mặt nạ: nhân `scale`, trừ gốc của đích, bán kính theo pixel; hình ngoài miền số không có mặt
/// nạ.
#[test]
fn shape_mask_of_a_layer_shape() {
    use crate::display_list::layer::LayerShape;
    use crate::geometry::{Point, Rect, Size};

    let shape = |x, w| {
        let rect = Rect::new(Point::new(x, 7.5), Size::new(w, 20.0));
        LayerShape::rounded_rect(rect, 4.0).expect("hình")
    };
    let mask = |origin| ShapeMask::of(&shape(10.5, 40.0), 2.0, origin);
    let want = |rect| Some(ShapeMask { rect, radius: 8.0 });
    assert_eq!(mask((0, 0)), want([21.0, 15.0, 80.0, 40.0]));
    assert_eq!(mask((20, -3)), want([1.0, 18.0, 80.0, 40.0]));
    assert_eq!(ShapeMask::of(&shape(0.0, 1e6), 1.0, (0, 0)), None);
    assert_eq!(ShapeMask::of(&shape(-1e6, 40.0), 1.0, (0, 0)), None);
}
