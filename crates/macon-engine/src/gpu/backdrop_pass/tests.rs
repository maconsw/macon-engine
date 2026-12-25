//! Test của lệnh ghép backdrop: byte uniform theo bảng C.1 của WP-GLASS, wgpu nhận shader ở đúng cỡ uniform, và pixel của hai entry
//! so với công thức `f64` của tham chiếu CPU. Texture vào dựng thẳng từ mã, không qua bộ vẽ.

use super::*;
use crate::geometry::Color;
use crate::graphics::backdrop_ref::Tone;
use crate::graphics::effect::{ColorMatrix, EffectEntry, Noise};
use crate::graphics::glass_ref::{self, Filter};
use crate::graphics::layer_ref::{self, Lin, RoundedBox};

use super::super::compose::encode_tail;
use super::super::compose::kit_tests::{Draw, Image};
use super::super::format_tests::software_device;
use super::super::lock::lock_gpu;
use super::super::scope::with_frame_scopes;

mod glass;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
/// Đích 64 px rộng: hàng 256 byte, không cần đệm khi đọc ngược.
const SIZE: (u32, u32) = (64, 48);

fn filter() -> BackdropFilter {
    BackdropFilter::new(8.0)
        .with_saturation(1.8)
        .with_brightness(0.9)
        .with_tint(Color::new(1.0, 0.8, 0.2, 0.12))
        .with_fallback(Color::new(0.2, 0.4, 0.6, 1.0))
}

fn params() -> BackdropParams {
    BackdropParams {
        filter: filter(),
        shape: [9.5, 6.25, 40.0, 30.5],
        radius: 7.0,
        copy_origin: [8, 5],
        blurred: Some((4, [-8, -16])),
        content: Some(ContentImage {
            origin: [20, 3],
            masked_here: true,
        }),
        opacity: 0.75,
        tail: FilterTail::default(),
        anchor: [9, 6],
        scale: 2.0,
    }
}

/// Đuôi trộn loại của nội dung: hạt, độ sáng, hàng alpha không đồng nhất (C.8), hạt.
fn tail() -> [EffectEntry; 4] {
    let mut m = ColorMatrix::IDENTITY.m;
    (m[18], m[19]) = (0.5, 0.25);
    [
        Noise::new(0.3).with_seed(1).into(),
        ColorMatrix::brightness(0.5).into(),
        ColorMatrix::new(m).into(),
        Noise::new(0.2).with_seed(2).into(),
    ]
}

/// [`tail`] viết theo kiểu của tham chiếu.
fn tail_ref() -> [Filter; 4] {
    let noise = |amount: f32, seed| Filter::Noise {
        amount: f64::from(amount),
        seed,
    };
    let mut m = glass_ref::IDENTITY;
    (m[18], m[19]) = (0.5, 0.25);
    [
        noise(0.3, 1),
        Filter::Matrix(glass_ref::brightness(0.5)),
        Filter::Matrix(m),
        noise(0.2, 2),
    ]
}

/// Mỗi trường nằm đúng offset của bảng `BackdropParamsGlass` (WP-GLASS C.1).
#[test]
fn backdrop_params_layout() {
    let bytes = params().encode();
    let word = |at: usize| <[u8; 4]>::try_from(&bytes[at..at + 4]).expect("4 byte");
    let float = |at: usize| f32::from_le_bytes(word(at));
    let int = |at: usize| i32::from_le_bytes(word(at));
    // `0,9 · ((1 − 1,8) · ℓ + 1,8 · I)`.
    for (at, want) in [
        (0, 1.466_928),
        (4, -0.514_944),
        (8, -0.051_984),
        (16, -0.153_072),
        (20, 1.105_056),
        (40, 1.568_016),
        // `tint` tuyến tính premultiplied: đỏ 1, alpha 0,12.
        (48, 0.12),
        (60, 0.12),
        (76, 1.0),
        (80, 9.5),
        (84, 6.25),
        (88, 40.0),
        (92, 30.5),
        (96, 7.0),
        (136, 0.75),
    ] {
        assert!((float(at) - want).abs() < 1e-6, "{at}: {}", float(at));
    }
    let ints = [112, 116, 120, 124, 128, 132, 140, 144].map(int);
    assert_eq!(ints, [8, 5, -8, -16, 20, 3, 4, 3]);
    // Đệm tới 160; số hạng kính: hạt 0, viền 0, bề rộng viền 1 dp; đuôi rỗng; sau đó là gốc neo và số ô.
    assert_eq!(&bytes[148..168], [0; 20]);
    assert_eq!(float(168), 2.0);
    assert_eq!(&bytes[172..528], [0; 356]);
    assert_eq!([528, 532, 536, 540].map(int), [9, 6, 0, 0]);

    let glass = BackdropParams {
        filter: filter().with_noise(0.25).with_highlight(0.5),
        ..params()
    };
    let glass = glass.encode();
    let want = [0.25f32, 0.5, 2.0, 0.0].map(f32::to_le_bytes).concat();
    assert_eq!(glass[160..176], want);
    assert_eq!(
        (&glass[..160], &glass[176..]),
        (&bytes[..160], &bytes[176..])
    );
    assert_eq!(f64::from(RIM_WIDTH_DP), glass_ref::RIM_WIDTH_DP);

    let bare = BackdropParams {
        blurred: None,
        content: None,
        ..params()
    };
    let bytes = bare.encode();
    assert_eq!(&bytes[120..136], [0; 16]);
    assert_eq!(&bytes[140..148], [0; 8]);

    let filtered = BackdropParams {
        tail: encode_tail(&tail()),
        ..params()
    };
    let bytes = filtered.encode();
    let int = |at: usize| i32::from_le_bytes(bytes[at..at + 4].try_into().expect("4 byte"));
    assert_eq!(&bytes[..176], &params().encode()[..176]);
    assert_eq!([176, 180, 184, 188].map(int), [2, 1, 1, 2]);
    assert_eq!([192, 196, 200, 204].map(int), [1, 0, 0, 2]);
    assert_eq!(int(208), 0.3f32.to_bits() as i32);
    assert_eq!(int(208 + 80), 0.5f32.to_bits() as i32);
    assert_eq!(int(208 + 240), 0.2f32.to_bits() as i32);
    assert_eq!([528, 532, 536].map(int), [9, 6, 4]);
}

/// Hàm khoảng cách trùng từng byte với `rect.wgsl`, để mép lớp khớp mép hình vẽ thường.
#[test]
fn backdrop_shape_distance_matches_rect() {
    let body = |source: &'static str, name: &str| {
        let head = format!("fn {name}(");
        let from = source.find(&head).expect("hàm") + head.len();
        let rest = &source[from..];
        &rest[..rest.find("\n}").expect("hết hàm")]
    };
    assert_eq!(
        body(WGSL, "shape_distance"),
        body(include_str!("../rect.wgsl"), "rounded_box_distance")
    );
}

/// wgpu nhận cả hai entry ở 1 và 4 mẫu; cỡ uniform khai báo đúng bằng cỡ struct WGSL (nhỏ hơn 16 byte là lỗi).
#[test]
fn backdrop_uniform_size_matches_wgsl() {
    let _gpu = lock_gpu();
    let Some((device, _queue)) = software_device() else {
        return;
    };
    let errors = |samples, size| {
        let (_, errors) = with_frame_scopes(&device, || {
            BackdropPipelines::with_binding_size(&device, FORMAT, samples, size)
        });
        errors.validation
    };
    for samples in [1, 4] {
        assert_eq!(errors(samples, BACKDROP_PARAMS_SIZE), None, "{samples} mẫu");
    }
    assert!(errors(1, BACKDROP_PARAMS_SIZE - 16).is_some());
}

/// Màu sRGB alpha thẳng thành tuyến tính premultiplied, `f64`.
fn linear(c: Color) -> Lin {
    let a = f64::from(c.a);
    let [r, g, b] = [c.r, c.g, c.b].map(|v| layer_ref::decode(f64::from(v)) * a);
    [r, g, b, a]
}

/// `N₀` của tham chiếu: song tuyến từ ảnh bậc `d` có texel `at(x, y)`.
fn reference_blur(at: impl Fn(i64, i64) -> Lin, d: u32, origin: [i32; 2], p: [i64; 2]) -> Lin {
    let [(x, tx), (y, ty)] = [0, 1].map(|i| {
        let u = ((p[i] - i64::from(origin[i])) as f64 + 0.5) / f64::from(d) - 0.5;
        (u.floor() as i64, u - u.floor())
    });
    let mut sum = [0.0; 4];
    for (dx, dy, w) in [
        (0, 0, (1.0 - tx) * (1.0 - ty)),
        (1, 0, tx * (1.0 - ty)),
        (0, 1, (1.0 - tx) * ty),
        (1, 1, tx * ty),
    ] {
        let v = at(x + dx, y + dy);
        sum = [0, 1, 2, 3].map(|c| sum[c] + w * v[c]);
    }
    sum
}

/// `B̂` phủ trọn đích và quá mép: phần ngoài `root` mang màu lạ.
fn copy_of(root: &Image, origin: [i32; 2]) -> Image {
    Image::new((SIZE.0 + 6, SIZE.1 + 5), |x, y| {
        let (x, y) = (x as i32 + origin[0], y as i32 + origin[1]);
        if x < 0 || y < 0 || x >= SIZE.0 as i32 || y >= SIZE.1 as i32 {
            [255, 0, 255, 255]
        } else {
            root.codes[(y as u32 * SIZE.0 + x as u32) as usize]
        }
    })
}

/// Mọi pixel của hai entry lệch công thức `f64` tối đa 1 mã: có và không mờ, có và không nội dung, hai cách nhân mặt nạ,
/// bộ lọc đồng nhất và đủ, trên nền trong suốt một phần. Ngoài hình, `fs_backdrop_solid` là nội dung tràn.
///
/// Đuôi bộ lọc của nội dung chạy ở cả hai entry (PG-16) và ở phần tràn ngoài hình (PG-20), chỉ với ảnh vào
/// `Rgba32Float`: hạt đẩy màu xuống vùng tối, nơi sai số giải mã sRGB của adapter lớn hơn 1 mã.
///
/// Phép tính của shader kiểm bằng ảnh vào `Rgba32Float`. Với ảnh vào sRGB như khi chạy thật, sai số giải mã của adapter
/// được bão hoà khuếch đại (llvmpipe: hai pixel lệch 2 mã), nên trần của riêng ca đó là 2 mã.
#[test]
fn backdrop_shader_matches_reference() {
    let _gpu = lock_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let pipelines = BackdropPipelines::new(&device, FORMAT, 1);
    let root = Image::noisy(SIZE, 1);
    let base = params();
    let tail_entries = tail();
    // `B̂` phủ trọn đích, gốc âm: mọi pixel của đích có nền trong bản chép.
    let copy_origin = [-3, -2];
    let copy = copy_of(&root, copy_origin);
    let blurred = Image::noisy((24, 22), 2);
    let content = Image::noisy((30, 34), 3);
    let shape = RoundedBox {
        x0: 9.5,
        y0: 6.25,
        x1: 49.5,
        y1: 36.75,
        radius: 7.0,
    };
    let plain = BackdropFilter::new(8.0);
    let mut compared = 0;
    for format in [wgpu::TextureFormat::Rgba32Float, FORMAT] {
        for filter in [plain, filter()] {
            let amplified = format == FORMAT && filter.saturation != 1.0;
            let mut worst = 0;
            for level in [None, Some((1, [16, 10])), Some((4, [-8, -16]))] {
                for (content_flags, filtered) in [
                    (None, false),
                    (Some(false), false),
                    (Some(true), false),
                    (Some(false), true),
                    (Some(true), true),
                ] {
                    if filtered && format == FORMAT {
                        continue;
                    }
                    let filters = if filtered { &tail_ref()[..] } else { &[] };
                    for solid in [false, true] {
                        let case = BackdropParams {
                            filter,
                            copy_origin,
                            blurred: level,
                            content: content_flags.map(|masked_here| ContentImage {
                                origin: [20, 3],
                                masked_here,
                            }),
                            tail: encode_tail(if filtered { &tail_entries } else { &[] }),
                            ..base
                        };
                        let draw = Draw {
                            pipeline: if solid {
                                &pipelines.solid
                            } else {
                                &pipelines.run
                            },
                            layouts: &pipelines.layouts,
                            params: &case.encode(),
                            images: &[(0, &copy), (1, &blurred), (2, &content)],
                            input: format,
                            target: FORMAT,
                        };
                        let got = draw.over((&device, &queue), &root);
                        assert_eq!(got.len(), root.codes.len());
                        let tone = Tone {
                            saturation: f64::from(filter.saturation),
                            brightness: f64::from(filter.brightness),
                            tint: linear(filter.tint),
                        };
                        for (i, code) in got.iter().enumerate() {
                            let (x, y) = ((i as u32 % SIZE.0), (i as u32 / SIZE.0));
                            let p = [i64::from(x), i64::from(y)];
                            let m = shape.mask([f64::from(x) + 0.5, f64::from(y) + 0.5]);
                            let b = root.at(p[0], p[1]);
                            let n = if solid {
                                linear(filter.effective_fallback())
                            } else {
                                tone.apply(match level {
                                    None => b,
                                    Some((d, origin)) => {
                                        reference_blur(|x, y| blurred.at(x, y), d, origin, p)
                                    }
                                })
                            };
                            let c = match content_flags {
                                None => [0.0; 4],
                                Some(masked) => glass_ref::content_term(
                                    content.at(p[0] - 20, p[1] - 3),
                                    if masked { m } else { 1.0 },
                                    filters,
                                    [x as i32 - 9, y as i32 - 6],
                                ),
                            };
                            let want = layer_ref::store_exact(layer_ref::compose(
                                b,
                                n,
                                m,
                                f64::from(case.opacity),
                                c,
                            ));
                            let diff = (0..4).map(|c| code[c].abs_diff(want[c])).max();
                            let diff = diff.expect("bốn kênh");
                            worst = worst.max(diff);
                            assert!(
                                diff <= if amplified { 2 } else { 1 },
                                "{format:?}, {case:?}, đặc {solid}, pixel {p:?}: {code:?}, cần {want:?}"
                            );

                            compared += 1;
                        }
                    }
                }
            }
            println!(
                "MEASURED {format:?}, bão hoà {}: lệch nhiều nhất {worst} mã",
                filter.saturation
            );
        }
    }
    assert_eq!(compared, (60 + 36) * SIZE.0 * SIZE.1);
}
