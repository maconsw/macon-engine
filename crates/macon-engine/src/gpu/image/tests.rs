//! Test CPU của quad ảnh (WP-IMG i1): G1–G4. Phép tính của shader được lặp lại ở đây bằng `f32` và so với số nguyên
//! đúng, như `sampling` của `changes/WP-IMG-model/model.py`.

use super::*;
use crate::display_list::ImagePrimitive;
use crate::geometry::{Point, Size};
use crate::gpu::target::viewport_placement;
use crate::graphics::texture::TextureHandle;

/// Độ dời của `Nearest`; `the_shader_uses_the_same_nearest_bias` buộc `image.wgsl` dùng đúng số này.
const NEAREST_BIAS: f32 = 1.0 / 256.0;
/// Bề rộng đích vẽ của các ca lấy mẫu.
const TARGET: i64 = 1920;

/// Một trục của một ca lấy mẫu: vùng nguồn `[sx, sx + sw)` vẽ ra đích `[x0, x0 + w)`.
#[derive(Debug, Clone, Copy)]
struct Axis {
    sx: i64,
    sw: i64,
    x0: i64,
    w: i64,
}

impl Axis {
    /// Toạ độ texel đúng ở tâm pixel `p`, dưới dạng `(tử, mẫu)`.
    fn exact(self, p: i64) -> (i128, i128) {
        let [sx, sw, x0, w, p] = [self.sx, self.sw, self.x0, self.w, p].map(i128::from);
        (2 * w * sx + (2 * (p - x0) + 1) * sw, 2 * w)
    }

    /// Các pixel nhìn thấy trên đích vẽ.
    fn visible(self) -> std::ops::Range<i64> {
        self.x0.max(0)..(self.x0 + self.w).min(TARGET)
    }

    /// Toạ độ texel `f32` mà shader tính ở pixel `p`, khi quad bị cắt còn `[cut, cut_end)`. Ca đặt lần lượt ở trục x
    /// và trục y, trục kia là một ca khác; hai trục phải cho cùng kết quả.
    fn texel(self, cut: i64, p: i64) -> f32 {
        let end = self.visible().end;
        let instance = |along_x: bool| {
            let pick = |a: i64, b: i64| if along_x { (a, b) } else { (b, a) };
            let (x0, y0) = pick(self.x0, 3);
            let (x1, y1) = pick(self.x0 + self.w, 10);
            let (cx0, cy0) = pick(cut, 4);
            let (cx1, cy1) = pick(end, 9);
            let (x, y) = pick(self.sx, 2);
            let (width, height) = pick(self.sw, 5);
            let quad = ImageQuad {
                dest: PixelBox { x0, y0, x1, y1 },
                cut: PixelBox {
                    x0: cx0,
                    y0: cy0,
                    x1: cx1,
                    y1: cy1,
                },
            };
            let source = PixelRegion {
                x: x as u32,
                y: y as u32,
                width: width as u32,
                height: height as u32,
            };
            quad.instance(source, ImageSampling::Nearest, 1.0, (1920, 1920))
        };
        let shade = |i: [f32; FLOATS_PER_IMAGE], axis: usize| {
            assert_eq!(i[axis], cut as f32, "góc quad, {self:?}");
            assert_eq!(i[2 + axis], end as f32, "mép kia của quad, {self:?}");
            assert_eq!(i[8 + axis], self.sx as f32 + 0.5, "mép kẹp dưới, {self:?}");
            let hi = (self.sx + self.sw) as f32 - 0.5;
            assert_eq!(i[10 + axis], hi, "mép kẹp trên, {self:?}");
            i[4 + axis] + (p as f32 + 0.5 - i[axis]) * i[6 + axis]
        };
        let t = shade(instance(true), 0);
        assert_eq!(t, shade(instance(false), 1), "hai trục khác nhau, {self:?}");
        t
    }

    /// Texel mà `Nearest` chọn từ toạ độ `t`.
    fn nearest(self, t: f32, bias: f32) -> i64 {
        let (lo, hi) = (self.sx as f32 + 0.5, (self.sx + self.sw) as f32 - 0.5);
        ((t + bias).floor() + 0.5).clamp(lo, hi) as i64
    }
}

/// Bộ sinh số giả ngẫu nhiên tất định (xorshift64*).
struct Rng(u64);

impl Rng {
    /// Số nguyên trong `[lo, hi]`.
    fn int(&mut self, lo: i64, hi: i64) -> i64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let bits = self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 16;
        lo + (bits % (hi - lo + 1) as u64) as i64
    }
}

/// Các ca lấy mẫu của mô hình, kèm pixel phải thử (`Some`: pixel có tâm sát ngưỡng của `floor`).
fn cases() -> Vec<(Axis, Option<i64>)> {
    let mut out = Vec::new();
    let mut grid = |sxs: &[i64], sws: &[i64], ws: &[i64]| {
        for &sx in sxs {
            for &sw in sws {
                for x0 in [0, 13, -40] {
                    out.extend(ws.iter().map(|&w| (Axis { sx, sw, x0, w }, None)));
                }
            }
        }
    };
    grid(
        &[0, 5, 4096, 8000],
        &[1, 2, 7, 13, 64, 191],
        &[1, 3, 7, 13, 39, 64, 96, 191, 286, 1000],
    );
    grid(&[0, 5, 4096], &[2, 4, 6, 8, 10], &[37, 41, 47, 55, 61, 83]);
    let mut rng = Rng(7);
    for _ in 0..1500 {
        let sx = rng.int(0, 8000);
        let sw = rng.int(1, 8192 - sx);
        let (x0, w) = (rng.int(-9999, 999), rng.int(1, 20_000));
        out.push((Axis { sx, sw, x0, w }, None));
    }
    for _ in 0..6000 {
        let sx = rng.int(0, 8000);
        let sw = rng.int(1, 8192 - sx);
        let digits = rng.int(4, 8) as u32;
        let w = rng.int(1000, 10_i64.pow(digits));
        let edge = rng.int(1, sw) as f64 - f64::from(NEAREST_BIAS);
        let j = ((edge * w as f64 / sw as f64 - 0.5).round() as i64).clamp(0, w - 1);
        let p = rng.int(0, TARGET - 1);
        out.push((
            Axis {
                sx,
                sw,
                x0: p - j,
                w,
            },
            Some(p),
        ));
    }
    out.retain(|(axis, _)| !axis.visible().is_empty());
    out
}

/// Pixel thử của một ca: mọi pixel nếu đích hẹp; không thì hai đầu, giữa, 12 pixel ngẫu nhiên và pixel chỉ định.
fn pixels(axis: Axis, chosen: Option<i64>, rng: &mut Rng) -> Vec<i64> {
    let seen = axis.visible();
    if axis.w <= 100 {
        return seen.collect();
    }
    let (lo, hi) = (seen.start, seen.end - 1);
    let mut out = vec![lo, hi, (lo + hi) / 2];
    out.extend(chosen);
    out.extend((0..12).map(|_| rng.int(lo, hi)));
    out
}

/// Khoảng cách từ `a / b` tới số nguyên gần nhất, dưới dạng tử số trên mẫu `b`.
fn to_nearest_integer(a: i128, b: i128) -> i128 {
    let r = a.rem_euclid(b);
    r.min(b - r)
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(width, height))
}

/// G1, J-2: đích trùng `viewport_placement`, quad là phần của nó trong clip; đích rỗng hay không hữu hạn thì không vẽ.
#[test]
fn image_quad_follows_the_viewport_rounding() {
    let clip = PixelRect::new(5, 7, 90, 60);
    let origins = [-20.5, -0.3, 0.0, 0.5, 10.4, 33.333, 200.0];
    let sizes = [0.2, 1.0, 13.7, 64.0, 100.1];
    let (mut seen, mut hidden) = (0, 0);
    for scale in [0.5, 1.0, 1.25, 1.5, 1.75, 2.0] {
        for (i, x) in origins.into_iter().enumerate() {
            for (j, y) in origins.into_iter().enumerate() {
                let rect = rect(x, y, sizes[(i + j) % 5], sizes[(i + 2 * j) % 5]);
                let ((x0, y0), (w, h)) =
                    viewport_placement(&rect, scale, u32::MAX).expect("viewport vẽ được");
                let dest = PixelBox {
                    x0: x0.into(),
                    y0: y0.into(),
                    x1: i64::from(x0) + i64::from(w),
                    y1: i64::from(y0) + i64::from(h),
                };
                let cut = PixelBox {
                    x0: dest.x0.max(5),
                    y0: dest.y0.max(7),
                    x1: dest.x1.min(90),
                    y1: dest.y1.min(60),
                };
                let visible = cut.x0 < cut.x1 && cut.y0 < cut.y1;
                let want = visible.then_some(ImageQuad { dest, cut });
                let got = ImageQuad::place(&rect, scale, clip);
                assert_eq!(got, want, "{rect:?} ở {scale}");
                *(if visible { &mut seen } else { &mut hidden }) += 1;
            }
        }
    }
    assert!(seen > 50 && hidden > 50, "{seen} thấy, {hidden} khuất");

    // Đích lớn hơn mọi texture vẫn vẽ được.
    let huge = ImageQuad::place(&rect(-500_000.0, 0.0, 1.0e6, 64.0), 1.0, clip);
    let dest = huge.expect("đích rất lớn").dest;
    assert_eq!((dest.x0, dest.x1), (-500_000, 500_000));

    for size in [0.0, -5.0] {
        assert_eq!(
            ImageQuad::place(&rect(8.0, 8.0, size, 9.0), 1.0, clip),
            None
        );
        assert_eq!(
            ImageQuad::place(&rect(8.0, 8.0, 9.0, size), 1.0, clip),
            None
        );
    }
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        for slot in 0..4 {
            let mut v = [8.0, 8.0, 9.0, 9.0];
            v[slot] = bad;
            let got = ImageQuad::place(&rect(v[0], v[1], v[2], v[3]), 1.0, clip);
            assert_eq!(got, None, "{v:?}");
        }
        let got = ImageQuad::place(&rect(8.0, 8.0, 9.0, 9.0), bad, clip);
        assert_eq!(got, None, "scale {bad}");
    }
}

/// Vùng nguồn kẹp vào texture bằng phép cộng bão hoà; hết texel thì `None`.
#[test]
fn image_source_is_clamped_to_the_texture() {
    let region = |x, y, width, height| PixelRegion {
        x,
        y,
        width,
        height,
    };
    for (source, want) in [
        (None, Some(region(0, 0, 8, 6))),
        (Some(region(2, 1, 3, 4)), Some(region(2, 1, 3, 4))),
        (Some(region(5, 4, 9, 9)), Some(region(5, 4, 3, 2))),
        (
            Some(region(7, 5, u32::MAX, u32::MAX)),
            Some(region(7, 5, 1, 1)),
        ),
        (Some(region(8, 0, 1, 1)), None),
        (Some(region(0, 6, 1, 1)), None),
        (Some(region(u32::MAX, 0, u32::MAX, 1)), None),
        (Some(region(1, 1, 0, 3)), None),
        (Some(region(1, 1, 3, 0)), None),
    ] {
        assert_eq!(clamp_source(source, (8, 6)), want, "{source:?}");
    }
}

/// Bố cục của instance là hợp đồng với `image.wgsl` (i2).
#[test]
fn image_instance_layout_is_four_vec4() {
    let quad = ImageQuad {
        dest: PixelBox {
            x0: 10,
            y0: 20,
            x1: 18,
            y1: 36,
        },
        cut: PixelBox {
            x0: 12,
            y0: 20,
            x1: 17,
            y1: 30,
        },
    };
    let source = PixelRegion {
        x: 3,
        y: 5,
        width: 4,
        height: 4,
    };
    let want = [
        [12.0, 20.0, 17.0, 30.0],
        [4.0, 5.0, 0.5, 0.25],
        [3.5, 5.5, 6.5, 8.5],
        [0.75, 640.0, 480.0, 0.0],
    ];
    let linear = quad.instance(source, ImageSampling::Linear, 0.75, (640, 480));
    assert_eq!(linear.as_slice(), want.concat());
    let nearest = quad.instance(source, ImageSampling::Nearest, 0.75, (640, 480));
    assert_eq!((&nearest[..15], nearest[15]), (&linear[..15], 1.0));
    assert_eq!(size_of_val(&nearest), 64);
}

/// G2, G3: toạ độ `f32` lệch dưới nửa độ dời; ảnh 1:1 rơi đúng tâm texel; `Nearest` chọn texel bên phải ở mọi ca hoà,
/// và chỉ sang texel kế khi tâm pixel cách biên không quá 1/128 texel.
#[test]
fn image_texel_coordinates_match_exact_arithmetic() {
    let mut rng = Rng(8);
    let (mut ties, mut wrong_without_bias) = (0, 0);
    for (axis, chosen) in cases() {
        for p in pixels(axis, chosen, &mut rng) {
            let cut = axis.visible().start;
            let t = axis.texel(cut, p);
            let (a, b) = axis.exact(p);
            let error = (f64::from(t) - a as f64 / b as f64).abs();
            assert!(error < 1.0 / 512.0, "lệch {error} texel, {axis:?} ở {p}");
            let floor = a.div_euclid(b) as i64;
            let want = floor.clamp(axis.sx, axis.sx + axis.sw - 1);
            let got = axis.nearest(t, NEAREST_BIAS);
            if a % b == 0 {
                ties += 1;
                wrong_without_bias += u32::from(axis.nearest(t, 0.0) != want);
                assert_eq!(got, want, "ca hoà, {axis:?} ở {p}");
            } else if got != want {
                let near = (b - a.rem_euclid(b)) * 128 <= b;
                assert!(got == want + 1 && near, "{got} thay {want}, {axis:?} ở {p}");
            }
        }
    }
    // Riêng các lưới tất định của `cases` có 650 ca.
    assert!(ties >= 650, "{ties} ca hoà");
    assert!(wrong_without_bias > 0, "không ca nào cần độ dời");

    for sx in [0, 5, 8000] {
        for x0 in [-9, 0, 700] {
            let axis = Axis {
                sx,
                sw: 64,
                x0,
                w: 64,
            };
            for p in axis.visible() {
                for cut in [axis.visible().start, p] {
                    assert_eq!(axis.texel(cut, p), (sx + p - x0) as f32 + 0.5);
                }
            }
        }
    }
}

/// G4 (Q5: chấp nhận dải sai số): cắt quad dời toạ độ dưới 1/512 texel, không đổi texel ở ca hoà, và chỉ đổi sang
/// texel kề khi tâm pixel cách ngưỡng của `floor` không quá 1/1024 texel.
#[test]
fn cutting_the_image_quad_keeps_its_texels() {
    let mut rng = Rng(9);
    let mut flips = 0;
    for (axis, chosen) in cases() {
        let start = axis.visible().start;
        for p in pixels(axis, chosen, &mut rng) {
            let whole = axis.texel(start, p);
            let kept = axis.nearest(whole, NEAREST_BIAS);
            for cut in [(start + 17).min(p), rng.int(start, p), p] {
                let t = axis.texel(cut, p);
                let shift = (f64::from(t) - f64::from(whole)).abs();
                assert!(
                    shift < 1.0 / 512.0,
                    "dời {shift} texel, {axis:?} ở {p}, cắt {cut}"
                );
                let got = axis.nearest(t, NEAREST_BIAS);
                if got == kept {
                    continue;
                }
                flips += 1;
                let (a, b) = axis.exact(p);
                assert_ne!(a % b, 0, "đổi texel ở ca hoà, {axis:?} ở {p}, cắt {cut}");
                // Ngưỡng của `floor`: `a/b + 1/256` là số nguyên.
                let gap = to_nearest_integer(256 * a + b, 256 * b);
                assert!(
                    (got - kept).abs() == 1 && gap * 1024 <= 256 * b,
                    "đổi {kept} thành {got} ngoài dải, {axis:?} ở {p}, cắt {cut}"
                );
            }
        }
    }
    assert!(flips > 0, "không ca nào chạm dải sai số");

    // Ví dụ của `changes/WP-IMG.md` 4.1: vì nó mà G4 không thể là "không đổi pixel nào".
    let axis = Axis {
        sx: 4551,
        sw: 1752,
        x0: 150,
        w: 10_709,
    };
    let at = |cut| axis.nearest(axis.texel(cut, 1537), NEAREST_BIAS);
    assert_eq!((at(150) - at(746)).abs(), 1);
}

/// Độ dời trong `image.wgsl` bằng [`NEAREST_BIAS`] từng bit, và `fs_image` dùng nó đúng như [`Axis::nearest`]. Chỉ đọc văn
/// bản shader; `offscreen::image_tests::nearest_bias_is_one_part_in_256` kiểm trên GPU.
#[test]
fn the_shader_uses_the_same_nearest_bias() {
    let source: Vec<&str> = include_str!("../image.wgsl")
        .lines()
        .map(|line| line.split("//").next().unwrap_or("").trim())
        .collect();
    let declared: Vec<f32> = source
        .iter()
        .filter_map(|line| line.strip_prefix("const NEAREST_BIAS: f32 = "))
        .map(|value| value.trim_end_matches(';').parse().expect("số f32"))
        .collect();
    assert_eq!(declared, [NEAREST_BIAS]);
    let uses: Vec<&str> = source
        .iter()
        .copied()
        .filter(|line| line.contains("NEAREST_BIAS") && !line.starts_with("const "))
        .collect();
    assert_eq!(uses, ["t = floor(t + NEAREST_BIAS) + 0.5;"]);
}

/// S5: `with_opacity` kẹp, trường gán thẳng thì bộ vẽ kẹp lúc vẽ; các hàm dựng khác đặt đúng trường của mình.
#[test]
fn image_builders_follow_the_contract() {
    let area = rect(1.0, 2.0, 3.0, 4.0);
    let plain = ImagePrimitive::new(TextureHandle::fake(0), area);
    assert_eq!(
        (plain.texture, plain.rect, plain.source),
        (TextureHandle::fake(0), area, None)
    );
    assert_eq!(
        (plain.sampling, plain.opacity),
        (ImageSampling::Linear, 1.0)
    );
    let source = PixelRegion {
        x: 1,
        y: 2,
        width: 3,
        height: 4,
    };
    let built = plain
        .with_source(source)
        .with_sampling(ImageSampling::Nearest);
    let mut expected = plain;
    expected.source = Some(source);
    expected.sampling = ImageSampling::Nearest;
    assert_eq!(built, expected);
    for (set, want) in [
        (0.0, 0.0),
        (0.25, 0.25),
        (1.0, 1.0),
        (-0.5, 0.0),
        (1.5, 1.0),
        (f32::INFINITY, 1.0),
        (f32::NEG_INFINITY, 0.0),
        (f32::NAN, 0.0),
    ] {
        assert_eq!(plain.with_opacity(set).opacity, want, "with_opacity({set})");
        let mut assigned = plain;
        assigned.opacity = set;
        assert_eq!(assigned.effective_opacity(), want, "opacity = {set}");
    }
}

/// Biên lớp của ảnh là đích của nó cắt theo clip; ảnh không vẽ gì thì không góp.
#[test]
fn layer_bounds_cover_the_image_quad() {
    use crate::display_list::{ClipGroup, ClipShape, DisplayList};
    use crate::gpu::layer_bounds::{DRAW_NESTING, content_bounds};

    let target = PixelRect::new(0, 0, 100, 100);
    let bounds = |image: ImagePrimitive| {
        let mut content = DisplayList::new();
        content.push_image(image);
        let clip = ClipShape::Rect(rect(0.0, 0.0, 20.0, 60.0));
        let mut list = DisplayList::new();
        list.push_clip(ClipGroup::new(clip, content).expect("clip"));
        let room = (u64::MAX, u64::MAX);
        content_bounds(&list, 1.5, target.pixel_box(), None, room, DRAW_NESTING).proven
    };
    let image = ImagePrimitive::new(TextureHandle::fake(0), rect(4.3, 5.0, 40.0, 7.1));
    let clip = PixelRect::new(0, 0, 30, 90);
    let quad = ImageQuad::place(&image.rect, 1.5, clip).expect("nhìn thấy");
    assert_eq!(bounds(image), Some(quad.visible()));
    assert_eq!(bounds(image.with_opacity(0.0)), None);
    for hidden in [rect(4.0, 5.0, 0.0, 7.0), rect(f32::NAN, 5.0, 9.0, 7.0)] {
        assert_eq!(bounds(ImagePrimitive::new(image.texture, hidden)), None);
    }
}
