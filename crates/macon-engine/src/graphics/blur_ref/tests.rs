//! Test của tham chiếu blur (WP-BLUR `bl1`, `changes/WP-BLUR.md` 6.1, 6.2, phụ lục A). Số kỳ vọng lấy từ phụ lục A
//! (mô hình Python của kế hoạch) hoặc tính tay; mỗi test có ca âm cho thấy phép so phân biệt được.

use super::*;
use crate::graphics::layer_ref::{BLACK, RED, RoundedBox, WHITE, opaque};

// ---------------------------------------------------------------- tiện ích

/// PRNG tự viết (xorshift64*), seed cố định.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn random_rgba(rng: &mut Rng, w: usize, h: usize) -> Rgba {
    let mut px: Vec<Lin> = Vec::with_capacity(w * h);
    for _ in 0..w * h {
        let a = rng.unit();
        px.push([rng.unit() * a, rng.unit() * a, rng.unit() * a, a]);
    }
    [0, 1, 2, 3].map(|c| Plane::new(w, h, px.iter().map(|p| p[c]).collect()))
}

// Họ hàm so sánh dùng chung (review r2, r3). Mọi phép so của tệp này đi qua chúng: hình dạng (cỡ, độ dài từng dãy),
// miền giá trị (bảng [`domain`] của mô hình) và thứ tự cận (`lo ≤ hi`, cả hai ảnh) được khẳng định trước khi duyệt, vì
// `Iterator::zip` bỏ phần dư của dãy dài hơn, `f64::max` bỏ qua NaN và cận đảo làm phép "nằm ngoài" thành sai (phép so
// xanh giả). Test `blur_ref_comparisons_reject_malformed` kiểm điều đó bằng hành vi; [`pairs`] là chỗ duy nhất gọi
// `Iterator::zip` (test `blur_ref_tests_zip_only_in_pairs` quét token của tệp).

/// Hai dãy cùng độ dài và khác rỗng, không thì panic với `what`.
fn assert_same_len(what: &str, a: usize, b: usize) {
    assert!(a == b && a > 0, "{what} khác độ dài hoặc rỗng ({a} và {b})");
}

/// Mọi giá trị trong miền `[0, 1]` của ảnh (bảng [`domain`] của mô hình; NaN, `±∞` ngoài miền), không thì panic với
/// `what`.
fn assert_in_domain<'a>(what: &str, values: impl IntoIterator<Item = &'a f64>) {
    assert!(
        values.into_iter().all(|&x| in_domain(Kind::Color, x)),
        "{what}: giá trị ngoài miền"
    );
}

/// Hai ảnh cùng cỡ và đúng hình (`v.len() = w·h`), không thì panic với `what`.
fn assert_same_shape(what: &str, a: &Plane, b: &Plane) {
    assert!(
        (a.w, a.h, a.v.len()) == (b.w, b.h, b.v.len()) && a.v.len() == a.w * a.h,
        "{what}: hai ảnh khác cỡ ({}×{} [{}], {}×{} [{}])",
        a.w,
        a.h,
        a.v.len(),
        b.w,
        b.h,
        b.v.len()
    );
}

/// Ảnh mã cỡ `w × h`: chiều rộng và độ dài của cả hai cận, không thì panic với `what`.
fn assert_code_shape(what: &str, c: &CodeImage, w: usize, h: usize) {
    assert!(
        c.w == w && c.lo.len() == w * h && c.hi.len() == w * h,
        "{what}: ảnh mã sai cỡ (w {}, lo {}, hi {}; muốn {w}×{h})",
        c.w,
        c.lo.len(),
        c.hi.len()
    );
}

/// Hai cận của một ảnh khoảng có `lo ≤ hi` ở mọi texel mọi kênh (hai cận cùng cỡ), không thì panic với `what`.
fn assert_bounds_ordered(what: &str, b: &Bounds) {
    for c in 0..4 {
        assert_same_shape(what, &b.lo[c], &b.hi[c]);
        assert!(
            pairs(&b.lo[c].v, &b.hi[c].v).all(|(l, h)| l <= h),
            "{what}: cận đảo (kênh {c})"
        );
    }
}

/// Ảnh mã có `lo ≤ hi` ở mọi pixel-kênh (hai cận cùng độ dài), không thì panic với `what`.
fn assert_code_ordered(what: &str, c: &CodeImage) {
    assert!(
        pairs(&c.lo, &c.hi).all(|(l, h)| (0..4).all(|k| l[k] <= h[k])),
        "{what}: cận đảo"
    );
}

/// Cặp phần tử của hai dãy cùng độ dài (khác thì panic): thay `Iterator::zip` trần.
fn pairs<'a, A, B>(a: &'a [A], b: &'a [B]) -> impl Iterator<Item = (&'a A, &'a B)> {
    assert_same_len("pairs: hai dãy", a.len(), b.len());
    a.iter().zip(b)
}

/// Sai khác lớn nhất từng texel; hai ảnh cùng cỡ, mọi giá trị hữu hạn.
fn max_diff(a: &Plane, b: &Plane) -> f64 {
    assert_same_shape("max_diff", a, b);
    assert_in_domain("max_diff", a.v.iter().chain(&b.v));
    pairs(&a.v, &b.v)
        .map(|(x, y)| (x - y).abs())
        .fold(0.0, f64::max)
}

/// Sai khác mã từng pixel-kênh màu (cận dưới) của hai ảnh mã cùng cỡ `w × h`, mỗi ảnh có `lo ≤ hi`.
fn code_diffs(a: &CodeImage, b: &CodeImage, w: usize, h: usize) -> Vec<u8> {
    assert_code_shape("code_diffs", a, w, h);
    assert_code_shape("code_diffs", b, w, h);
    assert_code_ordered("code_diffs", a);
    assert_code_ordered("code_diffs", b);
    pairs(&a.lo, &b.lo)
        .flat_map(|(x, y)| (0..3).map(move |c| x[c].abs_diff(y[c])))
        .collect()
}

/// [`max_diff`] từ chối hai ảnh khác cỡ: `zip` bỏ phần dư, nên không kiểm thì phép so chỉ xét phần chung (xanh giả).
#[test]
#[should_panic(expected = "max_diff: hai ảnh khác cỡ")]
fn blur_ref_max_diff_rejects_size_mismatch() {
    let _ = max_diff(&Plane::filled(4, 4, 0.0), &Plane::filled(4, 2, 0.0));
}

/// [`max_diff`] từ chối giá trị không hữu hạn: `f64::max` bỏ qua NaN, nên không kiểm thì ảnh hỏng cho sai khác 0.
#[test]
#[should_panic(expected = "max_diff: giá trị ngoài miền")]
fn blur_ref_max_diff_rejects_nan() {
    let nan = Plane::new(2, 2, vec![0.0, f64::NAN, 0.0, 0.0]);
    let _ = max_diff(&Plane::filled(2, 2, 0.0), &nan);
}

fn get(p: &Plane, x: i64, y: i64) -> f64 {
    if x < 0 || y < 0 || x >= p.w as i64 || y >= p.h as i64 {
        0.0
    } else {
        p.at(x as usize, y as usize)
    }
}

/// Chập 2D trực tiếp với nhân `w(i)·w(j)` (không tách).
fn direct_blur(p: &Plane, sigma: f64, cut: f64) -> Plane {
    let w = kernel(sigma, cut);
    let k = (w.len() / 2) as i64;
    let v = (0..p.w * p.h)
        .map(|n| {
            let (x, y) = ((n % p.w) as i64, (n / p.w) as i64);
            let mut acc = 0.0;
            for j in -k..=k {
                for i in -k..=k {
                    acc += w[(i + k) as usize] * w[(j + k) as usize] * get(p, x + i, y + j);
                }
            }
            acc
        })
        .collect();
    Plane::new(p.w, p.h, v)
}

/// Bóng dịch `off` lý tưởng, 2D trực tiếp: `Σ g(x − ox − qx)·g(y − oy − qy)·src(q)`, chuẩn hoá theo từng trục.
fn direct_shift(p: &Plane, sigma: f64, off: [f64; 2]) -> Plane {
    let r = kernel_radius(sigma, IDEAL_CUT_SIGMAS) as f64;
    let g = |t: f64| (-(t * t) / (2.0 * sigma * sigma)).exp();
    let v = (0..p.w * p.h)
        .map(|n| {
            let (bx, by) = ((n % p.w) as f64 - off[0], (n / p.w) as f64 - off[1]);
            let (mut acc, mut sx, mut sy) = (0.0, 0.0, 0.0);
            for qy in (by - r).ceil() as i64..=(by + r).floor() as i64 {
                sy += g(by - qy as f64);
            }
            for qx in (bx - r).ceil() as i64..=(bx + r).floor() as i64 {
                sx += g(bx - qx as f64);
                for qy in (by - r).ceil() as i64..=(by + r).floor() as i64 {
                    acc += g(bx - qx as f64) * g(by - qy as f64) * get(p, qx, qy);
                }
            }
            acc / (sx * sy)
        })
        .collect();
    Plane::new(p.w, p.h, v)
}

// ---------------------------------------------------------------- (a) lý tưởng

#[test]
fn blur_ref_ideal_separable_matches_direct_2d() {
    // Nhân: tổng 1, đối xứng, bán kính ⌈cut·σ⌉.
    for sigma in [0.3, 1.0, 2.5, 7.0] {
        let w = kernel(sigma, IDEAL_CUT_SIGMAS);
        assert_eq!(w.len(), 2 * (6.0 * sigma).ceil() as usize + 1, "σ {sigma}");
        assert!((w.iter().sum::<f64>() - 1.0).abs() < 1e-15, "σ {sigma}");
        assert!(w.iter().eq(w.iter().rev()), "σ {sigma}");
    }
    assert_eq!(kernel(2.5, CUT_SIGMAS).len(), 21, "⌈4 · 2,5⌉ = 10");

    let mut rng = Rng(0x00b1_0e01);
    let img = random_rgba(&mut rng, 20, 16);
    // Blur: bản tách hai trục (`ideal`) bằng chập 2D trực tiếp trong 1e-12, mọi kênh.
    for sigma in [0.3, 1.0, 2.5] {
        let sep = ideal(&img, None, &[StepPx::Blur { sigma }]).expect("lý tưởng");
        for c in 0..4 {
            let d = max_diff(&sep[c], &direct_blur(&img[c], sigma, IDEAL_CUT_SIGMAS));
            assert!(d <= 1e-12, "Blur σ {sigma} kênh {c}: {d:e}");
        }
    }
    // Ca âm: chập 2D cắt 3σ lệch lý tưởng (6σ) rõ hơn ngưỡng nhiều bậc, nên phép so trên phân biệt được cắt.
    let cut3 = direct_blur(&img[3], 2.5, 3.0);
    let sep = ideal(&img, None, &[StepPx::Blur { sigma: 2.5 }]).expect("lý tưởng");
    assert!(
        max_diff(&sep[3], &cut3) > 1e-4,
        "{:e}",
        max_diff(&sep[3], &cut3)
    );

    // DropShadow mờ, offset lẻ, có mặt nạ: tách hai trục bằng 2D trực tiếp trên `src = M·C`.
    let shape = RoundedBox {
        x0: 3.5,
        y0: 2.0,
        x1: 15.25,
        y1: 13.0,
        radius: 3.0,
    };
    let mask = mask_plane(20, 16, [0.0, 0.0], &shape);
    let color = [0.1, 0.05, 0.02, 0.6];
    let off = [2.25, -1.5];
    let step = StepPx::DropShadow {
        offset: off,
        sigma: 1.5,
        color,
    };
    let sep = ideal(&img, Some(&mask), &[step]).expect("lý tưởng");
    let src: Rgba = img.clone().map(|p| Plane::zip(&p, &mask, |a, m| m * a));
    let shadow = direct_shift(&src[3], 1.5, off);
    for c in 0..4 {
        let want = Plane::new(
            20,
            16,
            (0..320)
                .map(|i| src[c].v[i] + (1.0 - src[3].v[i]) * color[c] * shadow.v[i])
                .collect(),
        );
        let d = max_diff(&sep[c], &want);
        assert!(d <= 1e-12, "DropShadow kênh {c}: {d:e}");
    }
    // Ca âm: bỏ mặt nạ thì khác (mặt nạ thật sự vào nguồn bóng).
    let unmasked = ideal(&img, None, &[step]).expect("lý tưởng");
    assert!(max_diff(&unmasked[3], &sep[3]) > 1e-3);

    // Offset nguyên: bóng dịch lý tưởng đúng bằng chập dịch nguyên texel.
    let line: Vec<f64> = (0..40).map(|_| rng.unit()).collect();
    let shifted = ideal_shift_line(&line, 1.25, 3.0);
    let w = kernel(1.25, IDEAL_CUT_SIGMAS);
    let k = (w.len() / 2) as i64;
    for (p, got) in shifted.iter().enumerate() {
        let want: f64 = w
            .iter()
            .enumerate()
            .map(|(i, wj)| {
                let j = i as i64 - k;
                wj * usize::try_from(p as i64 - 3 + j)
                    .ok()
                    .and_then(|q| line.get(q))
                    .unwrap_or(&0.0)
            })
            .sum();
        assert!((got - want).abs() < 1e-15, "p {p}");
    }
}

// ---------------------------------------------------------------- (b) G-B1

/// Ba cặp màu của 6.1 (mã sRGB rect, nền tuyến tính).
const PAIRS: [(&str, [u8; 3], f64); 3] = [
    ("đỏ/trắng", RED, 1.0),
    ("đen/trắng", [0, 0, 0], 1.0),
    ("trắng/đen", [255, 255, 255], 0.0),
];

/// σ của A.4 (1).
const A4_SIGMAS: [f64; 19] = [
    0.25, 0.5, 1.0, 2.0, 4.0, 8.0, 9.0, 12.0, 16.0, 17.0, 24.0, 32.0, 33.0, 48.0, 64.0, 96.0,
    128.0, 192.0, 256.0,
];

/// Cảnh của A.4 `scene`: hai trục chỉ thị của rect `rw × rh` dời `phase`, miền = hộp căn 8 nới lề `pad` hai phía.
fn scene_axes(sigma: f64, rw: usize, rh: usize, phase: usize) -> (Vec<f64>, Vec<f64>) {
    let pad = 8 * (reach(sigma) as usize).div_ceil(8) + 8;
    let axis = |len: usize| {
        let n = 8 * (len + phase).div_ceil(8) + 2 * pad;
        (0..n)
            .map(|i| f64::from(u8::from((pad + phase..pad + phase + len).contains(&i))))
            .collect::<Vec<f64>>()
    };
    (axis(rw), axis(rh))
}

/// Max và trung bình (mã, ba kênh, mọi pixel) của `|mã(a_alg) − mã(a_ide)|` với ảnh `a = ax ⊗ ay`, ghép rect màu
/// `rgb` đục lên nền tuyến tính `bg`: `lin_c·a + (1 − a)·bg`, làm tròn một lần. Mỗi trục của thuật toán và lý tưởng
/// cùng độ dài, khác rỗng, mọi giá trị trong miền (G-B1 dùng trực tiếp hàm này: trục cụt hay NaN không được cho số).
fn q4_stats(rgb: [u8; 3], bg: f64, alg: (&[f64], &[f64]), ide: (&[f64], &[f64])) -> (u8, f64) {
    assert_same_len("q4_stats: hai trục", alg.0.len(), ide.0.len());
    assert_same_len("q4_stats: hai trục", alg.1.len(), ide.1.len());
    assert_in_domain(
        "q4_stats",
        [alg.0, alg.1, ide.0, ide.1].into_iter().flatten(),
    );
    let lin = opaque(rgb);
    let mut channels: Vec<(f64, u32)> = Vec::new();
    for &c in &lin[..3] {
        match channels.iter_mut().find(|(v, _)| *v == c) {
            Some((_, n)) => *n += 1,
            None => channels.push((c, 1)),
        }
    }
    let code =
        |c: f64, a: f64| layer_ref::round_exact(255.0 * layer_ref::encode(c * a + (1.0 - a) * bg));
    let symmetric = alg.0 == alg.1 && ide.0 == ide.1;
    let (mut max, mut sum) = (0u8, 0.0f64);
    for (j, (&ay, &iy)) in pairs(alg.1, ide.1).enumerate() {
        for (i, (&ax, &ix)) in pairs(alg.0, ide.0).enumerate() {
            if symmetric && i > j {
                break;
            }
            let weight = if symmetric && i < j { 2.0 } else { 1.0 };
            let (a, b) = (ax * ay, ix * iy);
            for &(c, n) in &channels {
                let d = code(c, a).abs_diff(code(c, b));
                max = max.max(d);
                sum += weight * f64::from(n) * f64::from(d);
            }
        }
    }
    (max, sum / (3 * alg.0.len() * alg.1.len()) as f64)
}

fn q4_ok(d: u32, max: u8, mean: f64) -> bool {
    if d == 1 {
        max <= 3
    } else {
        max <= 8 && mean <= 1.0
    }
}

/// G-B1 (6.1): thuật toán `f64` của P-B (CPU, không lượng tử trung gian) so lý tưởng `f64`, ảnh cuối ghép trên nền,
/// mã sRGB 8 bit: `d = 1` max ≤ 3; `d > 1` max ≤ 8 và trung bình ≤ 1. Cảnh A.4: σ của A.4 (1) ở `d_σ`, rect 64 × 64 và
/// vạch 2 × 64, 1 × 64 với các pha của A.4, ba cặp màu. Rect tách được nên ảnh 2D là tích ngoài của hai trục
/// ([`blur_line`]); phần đầu khẳng định điều đó với [`run`] 2D ở mọi bậc.
#[test]
fn blur_algorithm_meets_q4() {
    // Tích ngoài của hai trục bằng `run` 2D (bốn kênh) ở bốn bậc; mã ghép bằng `composite`.
    let red = opaque(RED);
    for sigma in [4.0, 12.0, 24.0, 48.0] {
        let d = d_sigma(sigma);
        let (ax, ay) = scene_axes(sigma, 64, 64, 3);
        let (w, h) = (ax.len(), ay.len());
        let pad = 8 * (reach(sigma) as usize).div_ceil(8) + 8;
        let content = rect_image(w, h, [pad + 3, pad + 3, pad + 67, pad + 67], red);
        let out = run(
            &Bounds::exact(content),
            None,
            &[(StepPx::Blur { sigma }, d)],
            Store::Exact,
        )
        .expect("run");
        assert_eq!(out.image.lo, out.image.hi);
        let (bx, by) = (blur_line(&ax, sigma, d), blur_line(&ay, sigma, d));
        let outer = Plane::new(w, h, (0..w * h).map(|i| bx[i % w] * by[i / w]).collect());
        for c in 0..4 {
            let want = outer.map(|a| red[c] * a);
            let diff = max_diff(&out.image.lo[c], &want);
            assert!(diff <= 1e-12, "σ {sigma} d {d} kênh {c}: {diff:e}");
        }
        let codes = composite(WHITE, &out.image, 1.0, Store::Exact).expect("ghép");
        assert_code_shape("mã ghép", &codes, w, h);
        assert_eq!(codes.lo, codes.hi);
        let mismatched = (0..w * h)
            .filter(|&i| {
                let a = bx[i % w] * by[i / w];
                let want: [u8; 3] = [0, 1, 2].map(|c| {
                    layer_ref::round_exact(255.0 * layer_ref::encode(red[c] * a + (1.0 - a)))
                });
                codes.lo[i][..3] != want
            })
            .count();
        assert_eq!(mismatched, 0, "σ {sigma}: mã ghép 2D khác mã tích ngoài");
    }

    // Cổng G-B1 trên cảnh A.4.
    let mut report = Vec::new();
    for &(name, rgb, bg) in &PAIRS {
        for sigma in A4_SIGMAS {
            let d = d_sigma(sigma);
            for (shape, rw, rh, phases) in [
                ("rect 64x64", 64, 64, &[0, 3][..]),
                ("vạch 2x64", 2, 64, &[0, 3, 5][..]),
                ("vạch 1x64", 1, 64, &[0, 3, 5][..]),
            ] {
                let (mut max, mut mean) = (0u8, 0.0f64);
                for &phase in phases {
                    let (ax, ay) = scene_axes(sigma, rw, rh, phase);
                    let alg = (blur_line(&ax, sigma, d), blur_line(&ay, sigma, d));
                    let ide = (ideal_line(&ax, sigma), ideal_line(&ay, sigma));
                    let (m, a) = q4_stats(rgb, bg, (&alg.0, &alg.1), (&ide.0, &ide.1));
                    max = max.max(m);
                    mean = mean.max(a);
                }
                report.push(format!(
                    "{name} σ {sigma} d {d} {shape}: max {max}, trung bình {mean:.4}"
                ));
                assert!(
                    q4_ok(d, max, mean),
                    "G-B1 trượt: {}",
                    report.last().unwrap()
                );
            }
        }
    }
    println!(
        "G-B1 (thuật toán f64 so lý tưởng, mã):\n{}",
        report.join("\n")
    );

    // Ca âm (C-B2): cắt 3σ trượt Q4 ở đen/trắng d = 1, A.4 CUT=3: σ 2, 4, 8 px rect 64 max 4, 6, 8.
    for (sigma, want) in [(2.0, 4u8), (4.0, 6), (8.0, 8)] {
        let mut max = 0;
        for phase in [0, 3] {
            let (ax, ay) = scene_axes(sigma, 64, 64, phase);
            let alg = (
                blur_line_cut(&ax, sigma, 1, 3.0),
                blur_line_cut(&ay, sigma, 1, 3.0),
            );
            let ide = (ideal_line(&ax, sigma), ideal_line(&ay, sigma));
            max = max.max(q4_stats([0, 0, 0], 1.0, (&alg.0, &alg.1), (&ide.0, &ide.1)).0);
        }
        assert_eq!(max, want, "cắt 3σ, σ {sigma}");
        assert!(!q4_ok(1, max, 0.0));
    }
}

// ---------------------------------------------------------------- (c) khoảng

/// Nội dung là trạng thái mã của target nội dung: nền trong suốt, rect đục đỏ và rect nửa trong suốt (mã bất kỳ là
/// trạng thái hợp lệ của target `*Srgb`).
fn code_content(w: usize, h: usize) -> Rgba {
    let solid = layer_ref::load([220, 40, 40, 255]);
    let half = layer_ref::load([90, 140, 30, 128]);
    let mut img = rect_image(w, h, [16, 16, 40, 44], solid);
    let other = rect_image(w, h, [30, 8, 52, 24], half);
    for (c, plane) in img.iter_mut().enumerate() {
        *plane = Plane::zip(plane, &other[c], |a, b| if b > 0.0 { b } else { a });
    }
    img
}

/// Cảnh cho phép so khoảng: (tên, chuỗi có bậc, có mặt nạ, nền).
type IntervalScene = (&'static str, Vec<(StepPx, u32)>, bool, Code);

/// Sáu cảnh của phép so khoảng (`Blur` ba bậc, `DropShadow` sắc và mờ, chuỗi hai bước; có và không mặt nạ).
fn interval_scenes() -> Vec<IntervalScene> {
    let black = |a: f64| [0.0, 0.0, 0.0, a];
    let ds = |offset: [f64; 2], sigma: f64, color: Lin| StepPx::DropShadow {
        offset,
        sigma,
        color,
    };
    vec![
        (
            "Blur 3 d=1",
            vec![(StepPx::Blur { sigma: 3.0 }, 1)],
            false,
            WHITE,
        ),
        (
            "Blur 12 d=2",
            vec![(StepPx::Blur { sigma: 12.0 }, 2)],
            false,
            BLACK,
        ),
        (
            "Blur 5 ép d=8",
            vec![(StepPx::Blur { sigma: 5.0 }, 8)],
            true,
            WHITE,
        ),
        (
            "DS sắc lẻ",
            vec![(ds([2.5, -1.25], 0.0, black(0.6)), 1)],
            true,
            WHITE,
        ),
        (
            "DS 2 d=1 + Blur 1",
            vec![
                (ds([1.5, 3.0], 2.0, black(1.0)), 1),
                (StepPx::Blur { sigma: 1.0 }, 1),
            ],
            true,
            WHITE,
        ),
        (
            "Blur 2 + DS 10 d=2 màu",
            vec![
                (StepPx::Blur { sigma: 2.0 }, 1),
                (ds([-3.0, 2.0], 10.0, [0.2, 0.05, 0.4, 0.7]), 2),
            ],
            false,
            BLACK,
        ),
    ]
}

/// Đếm pixel-kênh mà `inner` nằm ngoài `[outer.lo, outer.hi]`; cả bốn vector mã phải đúng cỡ `w × h` (khoảng mất một
/// hàng mà giữ chiều rộng thì panic, không đếm thiếu) và **cả hai** ảnh có `lo ≤ hi` (cận đảo của `inner` làm phép
/// đếm thành 0: review r3 (3)).
fn outside(outer: &CodeImage, inner: &CodeImage, w: usize, h: usize) -> usize {
    assert_code_shape("outside: khoảng", outer, w, h);
    assert_code_shape("outside: ảnh", inner, w, h);
    assert_code_ordered("outside: khoảng", outer);
    assert_code_ordered("outside: ảnh", inner);
    let mut n = 0;
    for i in 0..w * h {
        for c in 0..4 {
            let (lo, hi) = (outer.lo[i][c], outer.hi[i][c]);
            n += usize::from(inner.lo[i][c] < lo || inner.hi[i][c] > hi);
        }
    }
    n
}

/// Ở `ε_q = 0,5` mỗi lần ghi cho hai mã kẹp giá trị trước làm tròn, mọi pass đơn điệu, nên khoảng chứa ảnh của thuật
/// toán `f64` không lượng tử (làm tròn một lần) ở mọi pixel-kênh. Ca âm: `ε_q = 0` (một đường lượng tử như GPU
/// "làm tròn đúng") **không** chứa thuật toán ở mọi pixel, nên phép kiểm không phải hằng đúng. Thêm: khoảng `EPS_Q`
/// chứa đường lượng tử `ε_q = 0`, và khoảng rộng dần theo `ε_q`.
#[test]
fn blur_ref_interval_contains_algorithm_unquantized_when_eps_large() {
    let (w, h) = (64, 64);
    let content = Bounds::exact(code_content(w, h));
    let shape = RoundedBox {
        x0: 10.5,
        y0: 12.0,
        x1: 47.25,
        y1: 50.0,
        radius: 6.0,
    };
    let mask = mask_plane(w, h, [0.0, 0.0], &shape);
    let mut nominal_misses = 0;
    for (name, steps, with_mask, bg) in interval_scenes() {
        let m = with_mask.then_some(&mask);
        let runs = |store| {
            let out = run(&content, m, &steps, store).expect(name);
            assert_bounds_ordered(name, &out.image);
            out
        };
        let codes = |store| composite(bg, &runs(store).image, 1.0, store).expect(name);
        let alg = codes(Store::Exact);
        let wide = codes(Store::Quantize { eps: 0.5 });
        assert_eq!(
            outside(&wide, &alg, w, h),
            0,
            "{name}: khoảng ε 0,5 không chứa thuật toán f64"
        );
        let q0 = Store::Quantize { eps: 0.0 };
        let nominal = codes(q0);
        assert_eq!(nominal.lo, nominal.hi, "{name}: ε 0 là một đường");
        nominal_misses += outside(&nominal, &alg, w, h);
        let gate = Store::Quantize {
            eps: layer_ref::EPS_Q,
        };
        let gate = codes(gate);
        assert_eq!(
            outside(&gate, &nominal, w, h),
            0,
            "{name}: khoảng EPS_Q không chứa đường ε 0"
        );
        assert_eq!(
            outside(&wide, &gate, w, h),
            0,
            "{name}: khoảng ε 0,5 không chứa khoảng EPS_Q"
        );
        let width = |c: &CodeImage| {
            pairs(&c.lo, &c.hi)
                .map(|(l, h)| (0..4).map(|k| h[k] - l[k]).max().unwrap())
                .max()
                .unwrap()
        };
        println!(
            "{name}: bề rộng lớn nhất EPS_Q {}, ε 0,5 {}",
            width(&gate),
            width(&wide)
        );
    }
    assert!(
        nominal_misses > 0,
        "ε 0 phải trượt ở ít nhất một pixel-kênh"
    );
    println!("ε 0: {nominal_misses} pixel-kênh ngoài đường lượng tử");
}

// ---------------------------------------------------------------- (b) DropShadow, mặt nạ

/// Thuật toán `f64` của `DropShadow` (và `Blur` có mặt nạ) so lý tưởng theo con số Q4 ở `d_σ`; bóng sắc offset nguyên
/// bằng lý tưởng từng mã. Ca âm: ép σ 2 px xuống `d = 8` trượt Q4 (phép so phân biệt bậc).
#[test]
fn blur_ref_dropshadow_algorithm_meets_q4() {
    let (w, h) = (96, 96);
    let shape = RoundedBox {
        x0: 30.0,
        y0: 28.0,
        x1: 62.5,
        y1: 60.0,
        radius: 5.0,
    };
    let mask = mask_plane(w, h, [0.0, 0.0], &shape);
    let content = rect_image(w, h, [24, 24, 68, 66], opaque(RED));
    let black = [0.0, 0.0, 0.0, 1.0];
    let stats = |chain: &[StepPx], levels: &[u32]| {
        let steps: Vec<(StepPx, u32)> = pairs(chain, levels).map(|(&s, &d)| (s, d)).collect();
        let alg = run(
            &Bounds::exact(content.clone()),
            Some(&mask),
            &steps,
            Store::Exact,
        )
        .expect("run");
        let alg = composite(WHITE, &alg.image, 1.0, Store::Exact).expect("ghép");
        let ide = composite(
            WHITE,
            &Bounds::exact(ideal(&content, Some(&mask), chain).expect("lý tưởng")),
            1.0,
            Store::Exact,
        )
        .expect("ghép");
        let diffs = code_diffs(&alg, &ide, w, h);
        let max = *diffs.iter().max().unwrap();
        let mean = diffs.iter().map(|&d| f64::from(d)).sum::<f64>() / diffs.len() as f64;
        (max, mean)
    };
    let ds = |offset: [f64; 2], sigma: f64| StepPx::DropShadow {
        offset,
        sigma,
        color: black,
    };
    for (chain, name) in [
        (vec![ds([1.5, 3.0], 2.0)], "DS 2 d=1"),
        (vec![ds([-4.0, 6.5], 12.0)], "DS 12 d=2"),
        (vec![StepPx::Blur { sigma: 3.0 }], "Blur 3 mặt nạ"),
        (
            vec![StepPx::Blur { sigma: 1.0 }, ds([2.0, 2.0], 9.0)],
            "Blur 1 + DS 9",
        ),
    ] {
        let levels: Vec<u32> = chain.iter().map(StepPx::full_level).collect();
        let (max, mean) = stats(&chain, &levels);
        let d = levels.iter().copied().max().unwrap();
        println!("{name}: max {max}, trung bình {mean:.4}");
        assert!(q4_ok(d, max, mean), "{name}: max {max}, trung bình {mean}");
    }
    let sharp = [ds([3.0, -2.0], 0.0)];
    assert_eq!(stats(&sharp, &[1]), (0, 0.0), "bóng sắc offset nguyên");
    let (max, mean) = stats(&[ds([1.5, 3.0], 2.0)], &[8]);
    assert!(
        !q4_ok(8, max, mean),
        "ép d = 8 ở σ 2 px: max {max}, trung bình {mean}"
    );
}

/// Giới hạn đang hở (#325): bóng `d = 1` có offset lẻ vượt Q4 khi σ dưới 2,5 px, vì ảnh đã mờ được dịch bằng song tuyến.
/// Số bằng của `changes/WP-BLUR-bl6/offset_q4.py`. Test đỏ khi thuật toán đổi: khi đó sửa WP-BLUR 11.8, đừng nới Q4.
#[test]
fn blur_ref_dropshadow_fractional_offset_exceeds_q4() {
    let worst = |sigma: f64, offset: [f64; 2]| {
        let (src, _) = scene_axes(sigma, 40, 40, 0);
        let blurred = conv_line(&src, &kernel(sigma, CUT_SIGMAS));
        let [alg_x, alg_y] = offset.map(|off| resample_line(&blurred, 1, src.len(), off));
        let [ide_x, ide_y] = offset.map(|off| ideal_shift_line(&src, sigma, off));
        [([0; 3], 1.0), ([255; 3], 0.0)]
            .map(|(rgb, bg)| q4_stats(rgb, bg, (&alg_x, &alg_y), (&ide_x, &ide_y)).0)
            .into_iter()
            .max()
            .unwrap()
    };
    for (sigma, want) in [(0.5, 52), (1.0, 17), (1.5, 7), (2.0, 4)] {
        let max = worst(sigma, [5.5, -3.25]);
        assert_eq!(max, want, "σ {sigma}, offset lẻ");
        assert!(!q4_ok(1, max, 0.0));
    }
    for sigma in [2.5, 3.0, 4.0, 8.0] {
        assert!(
            q4_ok(1, worst(sigma, [5.5, -3.25]), 0.0),
            "σ {sigma}, offset lẻ"
        );
    }
    for sigma in [0.25, 0.5, 1.0, 1.5, 2.0] {
        assert!(
            q4_ok(1, worst(sigma, [5.0, -3.0]), 0.0),
            "σ {sigma}, offset nguyên"
        );
    }
}

/// Lệch mã lớn nhất giữa hai cách vẽ bóng một trục `f(nguồn, r)`, `g(nguồn, r)`: mọi pha `r = i/32`, mọi cặp cỡ 1, 2,
/// 40 px của hai trục, bóng đen trên trắng và trắng trên đen. Nguồn đối xứng nên `r > 1/2` cho cùng giá trị khi hai
/// cách đối xứng (test dưới kiểm riêng); `pad` là lề 0 mỗi phía.
fn shadow_gap(
    pad: usize,
    f: impl Fn(&[f64], f64) -> Vec<f64>,
    g: impl Fn(&[f64], f64) -> Vec<f64>,
) -> u8 {
    let mut cols: Vec<(f64, f64)> = Vec::new();
    for len in [1, 2, 40] {
        let src: Vec<f64> = (0..len + 2 * pad)
            .map(|i| f64::from(u8::from((pad..pad + len).contains(&i))))
            .collect();
        for i in 0..=16 {
            let r = f64::from(i) / 32.0;
            let (a, b) = (f(&src, r), g(&src, r));
            assert_same_len("shadow_gap", a.len(), b.len());
            let round = |v: f64| (v * 1e13).round() / 1e13;
            cols.extend(pairs(&a, &b).map(|(&a, &b)| (round(a), round(b))));
        }
    }
    cols.sort_by(|p, q| p.0.total_cmp(&q.0).then(p.1.total_cmp(&q.1)));
    cols.dedup();
    let code = |v: f64| layer_ref::round_exact(255.0 * layer_ref::encode(v));
    let mut worst = 0;
    for (i, x) in cols.iter().enumerate() {
        for y in &cols[i..] {
            let (u, v) = (x.0 * y.0, x.1 * y.1);
            if (u - v).abs() > 1e-12 {
                worst = worst
                    .max(code(u).abs_diff(code(v)))
                    .max(code(1.0 - u).abs_diff(code(1.0 - v)));
            }
        }
    }
    worst
}

/// Chập một trục với [`shadow_kernel`].
fn shadow_line(src: &[f64], sigma: f64, r: f64) -> Vec<f64> {
    let w = shadow_kernel(sigma, r);
    let k = (w.len() / 2 - 1) as i64;
    (0..src.len() as i64)
        .map(|p| {
            w.iter()
                .enumerate()
                .map(|(i, wj)| wj * at(src, p + k - i as i64))
                .sum()
        })
        .collect()
}

/// Cách vẽ bóng của WP-BLUR 11.8 (#325), chưa nối bộ vẽ: đạt Q4 ngay từ σ 0,25 px với mọi offset lẻ mà không nhảy ở
/// ngưỡng. Số ghim bằng `PINNED_M` của `changes/WP-BLUR-bl6/phase_q4.py` (bản đó quét σ mỗi 1/64 px tới 2,5 px).
#[test]
fn blur_ref_shadow_kernel_meets_q4_without_a_jump() {
    for n in 0..=160 {
        let sigma = f64::from(n) / 64.0;
        for i in 0..32 {
            let r = f64::from(i) / 32.0;
            let w = shadow_kernel(sigma, r);
            assert!(w.iter().all(|&v| v >= 0.0), "σ {sigma}, r {r}");
            assert!((w.iter().sum::<f64>() - 1.0).abs() < 1e-12);
            if i == 0 {
                let whole = if n < 16 {
                    vec![1.0]
                } else {
                    kernel(sigma, CUT_SIGMAS)
                };
                assert_eq!(w[..w.len() - 1], whole[..], "σ {sigma}, offset nguyên");
                assert_eq!(w[w.len() - 1], 0.0);
            } else {
                let mut mirror = shadow_kernel(sigma, 1.0 - r);
                mirror.reverse();
                assert!(pairs(&w, &mirror).all(|(a, b)| (a - b).abs() < 1e-12));
            }
        }
    }
    let gap =
        |a: f64, b: f64| shadow_gap(6, |s, r| shadow_line(s, a, r), |s, r| shadow_line(s, b, r));
    let sharp = |sigma: f64| {
        shadow_gap(
            6,
            |s, r| shadow_line(s, sigma, r),
            |s, r| resample_line(s, 1, s.len(), r),
        )
    };
    assert_eq!(sharp(0.0), 0, "σ 0 giữ bóng sắc");
    assert_eq!(sharp(15.0 / 64.0), 119, "đổi so bóng sắc hiện nay");
    assert_eq!(
        gap(SIGMA_IDENTITY_PX - 1e-9, SIGMA_IDENTITY_PX),
        4,
        "ngưỡng"
    );
    let (mut below, mut across, mut above) = (0, 0, 0);
    for n in 0..=32 {
        let step = gap(f64::from(n) / 64.0, f64::from(n + 2) / 64.0);
        let side = match n {
            0..=14 => &mut below,
            15 => &mut across,
            _ => &mut above,
        };
        *side = step.max(*side);
    }
    assert_eq!([below, across, above], [17, 11, 27], "bước mỗi 1/32 px");
    for n in (16..=32).chain((40..=160).step_by(8)) {
        let sigma = f64::from(n) / 64.0;
        let pad = kernel_radius(sigma, IDEAL_CUT_SIGMAS) + 2;
        let max = shadow_gap(
            pad,
            |s, r| shadow_line(s, sigma, r),
            |s, r| ideal_shift_line(s, sigma, r),
        );
        assert!(q4_ok(1, max, 0.0), "σ {sigma}: {max}");
        assert!(max <= 1, "σ {sigma}: {max}, mô hình Python ra 1");
    }
}

// ---------------------------------------------------------------- (b) tầm, số pass

/// Tầm của [`reach_at`] bằng vết thật của [`blur_line`]: đáp ứng xung tại mọi pha khác 0 đúng trong `±tầm` và chạm
/// mép (bản Rust của A.1 (1), qua thuật toán chứ không qua công thức).
#[test]
fn blur_ref_reach_matches_pipeline_support() {
    for sigma in [0.25, 0.5, 1.0, 1.3, 2.0, 3.7, 8.0, 9.5, 16.0, 31.0, 64.0] {
        for d in [1, 2, 4, 8] {
            let r = reach_at(sigma, d);
            let n = (2 * r as usize + 64).div_ceil(8) * 8;
            let mut extent = 0;
            for phase in 0..8 {
                let q = n / 2 - 4 + phase;
                let mut line = vec![0.0; n];
                line[q] = 1.0;
                let out = blur_line(&line, sigma, d);
                for (p, v) in out.iter().enumerate() {
                    if *v != 0.0 {
                        extent = extent.max((p as i64 - q as i64).abs());
                    }
                }
            }
            assert_eq!(extent, r, "σ {sigma} d {d}");
        }
    }
    // Ca âm: tầm `⌈3σ⌉` (PB-6) nhỏ hơn vết thật ở σ 8 px.
    assert!(24 < reach_at(8.0, 1));
}

/// Số pass mà [`run`] thực chạy bằng bảng P-B của mô hình kế hoạch ([`plan_passes`]); và lỗi đầu vào.
#[test]
fn blur_ref_pipeline_passes_match_plan() {
    let content = Bounds::exact(code_content(64, 64));
    let ds = |sigma: f64| StepPx::DropShadow {
        offset: [1.0, -2.5],
        sigma,
        color: [0.0, 0.0, 0.0, 0.5],
    };
    let chain = [
        StepPx::Blur { sigma: 6.0 },
        ds(0.0),
        ds(3.0),
        StepPx::Blur { sigma: 20.0 },
    ];
    for k in 0..4 {
        for m in 0..=chain.len() {
            let plan: Vec<(StepPx, u32)> = chain[..m].iter().map(|&s| (s, s.level(k))).collect();
            let got = run(&content, None, &plan, Store::Exact)
                .expect("run")
                .passes;
            assert_eq!(got, plan_passes(&plan), "k {k} m {m}");
        }
    }
    let full: Vec<(StepPx, u32)> = chain.iter().map(|&s| (s, s.level(0))).collect();
    assert_eq!(plan_passes(&full), 2 + 1 + 3 + 4);

    // Lỗi đầu vào.
    let bad_size = Bounds::exact(code_content(60, 64));
    let blur = (StepPx::Blur { sigma: 2.0 }, 1);
    assert_eq!(
        run(&bad_size, None, &[blur], Store::Exact).unwrap_err(),
        RefError::InvalidInput
    );
    for bad in [
        (ds(0.0), 2),
        (StepPx::Blur { sigma: 0.2 }, 1),
        (StepPx::Blur { sigma: 2.0 }, 3),
    ] {
        assert_eq!(
            run(&content, None, &[bad], Store::Exact).unwrap_err(),
            RefError::InvalidInput
        );
    }
    let small_mask = Plane::filled(8, 8, 1.0);
    assert_eq!(
        run(&content, Some(&small_mask), &[blur], Store::Exact).unwrap_err(),
        RefError::InvalidInput
    );
    // Trần công việc: bốn bước σ 64 px ở d = 1 trên 256 × 256 vượt trần, từ chối trước khi chập.
    let big = Bounds::exact(filled(256, 256, [0.0; 4]));
    let heavy = [(StepPx::Blur { sigma: 64.0 }, 1); 4];
    assert!(work(256, 256, &heavy) > MAX_WORK);
    assert_eq!(
        run(&big, None, &heavy, Store::Exact).unwrap_err(),
        RefError::TooLarge
    );
    assert!(work(256, 256, &heavy[..1]) <= MAX_WORK);
}

/// Miền σ của [`run`] và [`ideal`] là `[0, MAX_BLUR_SIGMA_PX]` (3.3: `σ_px = min(σ_dp × scale, 256)`), kiểm trước
/// khi ước lượng công việc: ngoài miền (lớn hơn 256 tới `f64::MAX`, `±∞`, NaN, âm) ⇒ `InvalidInput`, không tràn số;
/// biên 256 thuộc miền.
#[test]
fn blur_ref_sigma_domain_checked_before_work() {
    let max = f64::from(MAX_BLUR_SIGMA_PX);
    let content = Bounds::exact(code_content(64, 64));
    for sigma in [
        max.next_up(),
        300.0,
        f64::MAX,
        f64::INFINITY,
        f64::NAN,
        -1.0,
        f64::NEG_INFINITY,
    ] {
        let steps = [
            StepPx::Blur { sigma },
            StepPx::DropShadow {
                offset: [1.0, 2.0],
                sigma,
                color: [0.0, 0.0, 0.0, 0.5],
            },
        ];
        for step in steps {
            for d in [8, 1] {
                assert_eq!(
                    run(&content, None, &[(step, d)], Store::Exact).unwrap_err(),
                    RefError::InvalidInput,
                    "σ {sigma} d {d} {step:?}"
                );
            }
            assert_eq!(
                ideal(&content.lo, None, &[step]).unwrap_err(),
                RefError::InvalidInput,
                "σ {sigma} {step:?}"
            );
        }
    }
    // Biên trên thuộc miền (bậc 8 và ảnh 8 × 8 cho rẻ).
    let small = Bounds::exact(code_content(8, 8));
    let edge = StepPx::Blur { sigma: max };
    assert!(run(&small, None, &[(edge, 8)], Store::Exact).is_ok());
    assert!(ideal(&small.lo, None, &[edge]).is_ok());
}

/// [`work`] và [`ideal_work`] bão hoà thay vì tràn với mọi đầu vào (σ ngoài miền cho `K = usize::MAX`; cỡ cực lớn).
#[test]
fn blur_ref_work_estimates_saturate() {
    assert_eq!(
        work(8, 8, &[(StepPx::Blur { sigma: f64::MAX }, 1)]),
        u64::MAX
    );
    assert_eq!(
        work(8, 8, &[(StepPx::Blur { sigma: f64::MAX }, 8)]),
        u64::MAX
    );
    assert_eq!(
        work(usize::MAX, usize::MAX, &[(StepPx::Blur { sigma: 1.0 }, 1)]),
        u64::MAX
    );
    assert_eq!(
        ideal_work(8, 8, &[StepPx::Blur { sigma: f64::MAX }]),
        u64::MAX
    );
    assert_eq!(ideal_work(usize::MAX, usize::MAX, &[]), u64::MAX);
}

/// Số đo đặt [`MAX_WORK`] (2.3, 6.2): thời gian của [`run`] ở khoảng `EPS_Q` (hai cận, bốn kênh) trên cảnh `Blur`
/// của `bl5` (rect 64 × 64 trong `T` đủ lề, không clip; σ ∈ {1, 4, 8, 12, 24, 48, 128} px ở `d_σ`). Thời gian chỉ in
/// (bản debug, máy khác nhau), không phải cổng. Khẳng định: mọi cảnh dưới trần và cảnh lớn nhất cách trần ít nhất 4
/// lần (chỗ cho chuỗi hai bước hay `DropShadow` của `bl6`). Ca âm: cùng cảnh σ 128 px ép `d = 1` vượt trần, bị từ chối
/// trước khi chập. Lý tưởng (a): in thời gian của [`ideal`] trên cảnh nhỏ (đơn vị [`ideal_work`]); cảnh σ 128 px 2D
/// vượt trần, bị từ chối.
#[test]
fn blur_ref_cost_report() {
    let v = IRect::new(0, 0, 64, 64);
    let kd = IRect::new(-4096, -4096, 4096, 4096);
    let scene = |sigma: f64| {
        let step = StepPx::Blur { sigma };
        let t = target(v, kd, step.insets(), [0, 0]).expect("T");
        let (w, h) = (t.width() as usize, t.height() as usize);
        let (x, y) = ((-t.x0) as usize, (-t.y0) as usize);
        let content = rect_image(w, h, [x, y, x + 64, y + 64], opaque(RED));
        (step, Bounds::exact(content))
    };
    let store = Store::Quantize {
        eps: layer_ref::EPS_Q,
    };
    let (mut largest, mut largest_bytes) = (0, 0);
    for sigma in [1.0, 4.0, 8.0, 12.0, 24.0, 48.0, 128.0] {
        let (step, content) = scene(sigma);
        let d = step.full_level();
        let (w, h) = (content.lo[0].w, content.lo[0].h);
        let steps = [(step, d)];
        let units = work(w, h, &steps);
        // Trần bộ nhớ (review r3 (4)): mọi cảnh `Blur` của `bl5` chạy được qua `run`.
        let bytes = model_bytes(w, h, RUN_PEAK_PLANES);
        assert!(bytes <= MAX_MODEL_BYTES, "σ {sigma}: {bytes} byte");
        largest_bytes = largest_bytes.max(bytes);
        let started = crate::time::Instant::now();
        let out = run(&content, None, &steps, store).expect("cảnh bl5 dưới trần");
        let elapsed = started.elapsed();
        assert_eq!(out.passes, step.passes(d), "σ {sigma}");
        println!(
            "σ {sigma} px, d {d}, T {w} × {h}: công việc {units}, {:.1} ms, {:.2} ns/đơn vị",
            elapsed.as_secs_f64() * 1e3,
            elapsed.as_secs_f64() * 1e9 / units as f64
        );
        largest = largest.max(units);
    }
    println!("trần {MAX_WORK}, cảnh lớn nhất {largest}");
    println!("bộ nhớ lớn nhất của run {largest_bytes} byte, trần {MAX_MODEL_BYTES}");
    assert!(
        largest.saturating_mul(4) <= MAX_WORK,
        "cảnh lớn nhất {largest}"
    );
    let (step, content) = scene(128.0);
    let (w, h) = (content.lo[0].w, content.lo[0].h);
    assert!(work(w, h, &[(step, 1)]) > MAX_WORK);
    assert_eq!(
        run(&content, None, &[(step, 1)], store).unwrap_err(),
        RefError::TooLarge
    );

    // Lý tưởng (a), [`ideal_work`]: chỉ in thời gian trên cảnh nhỏ (σ lớn tốn nhiều giây ở bản debug); `DropShadow`
    // (mỗi mẫu một `exp`) đo riêng. σ 128 px 2D vượt trần: `ideal` từ chối trước khi chập.
    let ds8 = StepPx::DropShadow {
        offset: [2.25, -1.5],
        sigma: 8.0,
        color: [0.0, 0.0, 0.0, 0.5],
    };
    for (sigma, step) in [(1.0, None), (4.0, None), (8.0, None), (8.0, Some(ds8))] {
        let (blur, content) = scene(sigma);
        let step = step.unwrap_or(blur);
        let (w, h) = (content.lo[0].w, content.lo[0].h);
        let units = ideal_work(w, h, &[step]);
        let started = crate::time::Instant::now();
        ideal(&content.lo, None, &[step]).expect("lý tưởng dưới trần");
        let elapsed = started.elapsed();
        println!(
            "lý tưởng {step:?}, T {w} × {h}: công việc {units}, {:.1} ms, {:.2} ns/đơn vị",
            elapsed.as_secs_f64() * 1e3,
            elapsed.as_secs_f64() * 1e9 / units as f64
        );
    }
    let (step, content) = scene(128.0);
    let (w, h) = (content.lo[0].w, content.lo[0].h);
    println!("lý tưởng σ 128 px: công việc {}", ideal_work(w, h, &[step]));
    assert!(ideal_work(w, h, &[step]) > MAX_WORK);
    assert_eq!(
        ideal(&content.lo, None, &[step]).unwrap_err(),
        RefError::TooLarge
    );
}

/// Trần công việc của [`ideal`] (6.2: trần cho cả (a)–(c)): [`ideal_work`] bằng số tính tay; cảnh vượt [`MAX_WORK`]
/// bị từ chối bằng `TooLarge` trước khi chập (như [`run`]); cảnh nhỏ chạy. Biên: σ 256 px trên 216 × 208 vượt trần,
/// trên 208 × 208 thì không (không chạy: ~1e9 đơn vị).
#[test]
fn blur_ref_ideal_work_capped() {
    let blur = |sigma| StepPx::Blur { sigma };
    let ds = |sigma| StepPx::DropShadow {
        offset: [2.25, -1.5],
        sigma,
        color: [0.0, 0.0, 0.0, 0.5],
    };
    // 20 × 16 = 320 texel. Blur σ 1 ⇒ K 6, 13 mẫu: 4·(2·13 + 2) = 112, cộng 4 (mặt nạ) = 116 mỗi texel.
    assert_eq!(ideal_work(20, 16, &[]), 4 * 320);
    assert_eq!(ideal_work(20, 16, &[blur(1.0)]), 116 * 320);
    // DropShadow σ 1,5 ⇒ K 9, 19 mẫu: 4·(2·19 + 2) + 12 = 172 (+ 4); bóng sắc: 4·(2 + 2) + 12 = 28 (+ 4).
    assert_eq!(ideal_work(20, 16, &[ds(1.5)]), 176 * 320);
    assert_eq!(ideal_work(20, 16, &[ds(0.0)]), 32 * 320);
    assert_eq!(
        ideal_work(20, 16, &[blur(1.0), ds(1.5)]),
        (112 + 172 + 4) * 320
    );
    // σ 256 ⇒ K 1.536, 3.073 mẫu: 4·(2·3.073 + 2) + 4 = 24.596 mỗi texel.
    let edge = [blur(f64::from(MAX_BLUR_SIGMA_PX))];
    assert_eq!(ideal_work(1, 1, &edge), 24_596);
    assert!(ideal_work(208, 208, &edge) <= MAX_WORK);
    assert!(ideal_work(216, 208, &edge) > MAX_WORK);
    let big = filled(216, 208, [0.25, 0.125, 0.0, 0.5]);
    assert_eq!(ideal(&big, None, &edge).unwrap_err(), RefError::TooLarge);
    // Dưới trần: chạy, giá trị hữu hạn.
    let small = filled(16, 8, [0.25, 0.125, 0.0, 0.5]);
    for chain in [&edge[..], &[ds(1.5)], &[blur(1.0), ds(0.0)]] {
        let out = ideal(&small, None, chain).expect("dưới trần");
        assert!(out.iter().all(|p| p.v.iter().all(|v| v.is_finite())));
    }
}

// ---------------------------------------------------------------- (d) kế hoạch

fn blur_dp(sigma: f32) -> EffectDp {
    EffectDp::Blur { sigma }
}

fn ds_dp(offset: [f32; 2], sigma: f32, alpha: f64) -> EffectDp {
    EffectDp::DropShadow {
        offset,
        sigma,
        color: [0.0, 0.0, 0.0, alpha],
    }
}

/// Byte, `T`, pass, uniform và thang của mô hình kế hoạch bằng số của phụ lục A (A.1 (2)(4), A.2b, A.2c, A.2d, A.6a,
/// A.6b, A.7 (1)(3)(6)(8)) và bảng 3.6.
#[test]
fn blur_ref_plan_bytes_fixed() {
    // A.7 (1), (3): bố trí `EffectParams`, `SIZE` 624, stride.
    let (offsets, size) = effect_params_layout();
    assert_eq!(offsets, [0, 528, 544, 560, 576, 584, 592, 600, 604, 608]);
    assert_eq!(size, 624);
    assert_eq!([32, 64, 128, 256].map(slot_stride), [640, 640, 640, 768]);
    let stride = slot_stride(256);

    // A.1 (2): bảng reach; ca âm: 8·⌈3σ/8⌉ + 11 (cắt 3σ) khác ở σ 8 px.
    for (sigma, want) in [
        (0.25, 19),
        (0.5, 19),
        (1.0, 19),
        (2.0, 19),
        (4.0, 27),
        (8.0, 43),
        (10.0, 51),
        (12.0, 59),
        (16.0, 75),
        (24.0, 107),
        (32.0, 139),
        (48.0, 203),
        (64.0, 267),
        (128.0, 523),
        (256.0, 1035),
    ] {
        assert_eq!(reach(sigma), want, "reach σ {sigma}");
    }
    assert_ne!(reach(8.0), 35);
    // A.1 (4): [Blur 10, DS (0, 4) 8] ⇒ (94, 90, 94, 98); ca âm: đổi dấu dy cho (94, 98, 94, 90).
    let chain = effective_chain(&[blur_dp(10.0), ds_dp([0.0, 4.0], 8.0, 0.5)], 1.0);
    assert_eq!(chain_insets(&chain), [94, 90, 94, 98]);
    let flipped = effective_chain(&[blur_dp(10.0), ds_dp([0.0, -4.0], 8.0, 0.5)], 1.0);
    assert_eq!(chain_insets(&flipped), [94, 98, 94, 90]);

    // E* (Q-B8): σ_px < 0,25 bỏ (0,04 dp × 5 = 0,2 px), alpha <= 0 bỏ (0, −0,0, −0,5), MIN_POSITIVE giữ;
    // σ 51,2 × 5 = 256; offset kẹp 2^14.
    let e = effective_chain(
        &[
            blur_dp(0.04),
            ds_dp([1.0, 1.0], 4.0, 0.0),
            ds_dp([1.0, 1.0], 4.0, -0.0),
            ds_dp([1.0, 1.0], 4.0, -0.5),
            ds_dp([1.0, 1.0], 4.0, f64::MIN_POSITIVE),
            blur_dp(51.2),
            ds_dp([3e38, -3e38], 0.0, 1.0),
        ],
        5.0,
    );
    assert_eq!(e.len(), 3, "{e:?}");
    assert_eq!(e[1], StepPx::Blur { sigma: 256.0 });
    assert!(matches!(
        e[2],
        StepPx::DropShadow {
            offset: [16_384.0, -16_384.0],
            ..
        }
    ));
    assert!(e[2].is_sharp());
    // Ngưỡng tính trên σ_px, không trên σ_dp: cùng 0,1 dp bị bỏ ở scale 1, giữ ở scale 2,5 (0,25 px) và 5 (0,5 px).
    assert!(effective_chain(&[blur_dp(0.1)], 1.0).is_empty());
    assert_eq!(
        effective_chain(&[blur_dp(0.1)], 2.5)[0],
        StepPx::Blur { sigma: 0.25 }
    );
    assert_eq!(
        effective_chain(&[blur_dp(0.1)], 5.0),
        [StepPx::Blur { sigma: 0.5 }]
    );

    // A.2b: lớp phủ cả đích, Blur σ; T và đỉnh lớp (C + hiệu ứng).
    for (w, h, rows) in [
        (
            1920,
            1080,
            &[
                (4.0, 1984, 1144, 18_157_568, 2),
                (8.0, 2016, 1176, 18_966_528, 2),
                (16.0, 2080, 1240, 15_475_200, 4),
                (32.0, 2208, 1368, 13_592_448, 4),
                (64.0, 2464, 1624, 16_506_336, 4),
                (96.0, 2720, 1880, 21_093_600, 4),
                (128.0, 2976, 2136, 26_221_536, 4),
                (192.0, 3488, 2648, 38_099_424, 4),
                (256.0, 4000, 3160, 52_140_000, 4),
            ][..],
        ),
        (
            2560,
            1440,
            &[
                (4.0, 2624, 1504, 31_571_968, 2),
                (8.0, 2656, 1536, 32_636_928, 2),
                (16.0, 2720, 1600, 26_112_000, 4),
                (32.0, 2848, 1728, 22_146_048, 4),
                (64.0, 3104, 1984, 25_403_136, 4),
                (96.0, 3360, 2240, 31_046_400, 4),
                (128.0, 3616, 2496, 37_230_336, 4),
                (192.0, 4128, 3008, 51_220_224, 4),
                (256.0, 4640, 3520, 67_372_800, 4),
            ][..],
        ),
    ] {
        let d = IRect::new(0, 0, w, h);
        for &(sigma, tw, th, peak, passes) in rows {
            let p = plan_layer(
                d,
                d,
                [0, 0],
                &[blur_dp(sigma as f32)],
                1.0,
                stride,
                MAX_TEXTURE_DIM_2D,
                |_| true,
            )
            .unwrap();
            assert_eq!(
                (p.target.width(), p.target.height()),
                (tw, th),
                "{w}x{h} σ {sigma}"
            );
            assert_eq!(p.out, Some(d));
            match p.outcome {
                Outcome::Plan {
                    demand,
                    effect_passes,
                    effects_degraded: 0,
                    effects_skipped: 0,
                    ..
                } => {
                    assert_eq!(demand.gpu, peak, "{w}x{h} σ {sigma}");
                    assert_eq!(effect_passes, passes);
                    assert_eq!(demand.instance, u64::from(passes) * 768);
                }
                ref o => panic!("{o:?}"),
            }
        }
    }

    // A.2c: DropShadow toàn đích 1080p.
    let d = IRect::new(0, 0, 1920, 1080);
    for (offset, sigma, ins, tw, th, peak) in [
        ([0.0, 4.0], 8.0, [43, 39, 43, 47], 2016, 1160, 28_062_720),
        ([0.0, 8.0], 16.0, [75, 67, 75, 83], 2080, 1224, 25_459_200),
    ] {
        let p = plan_layer(
            d,
            d,
            [0, 0],
            &[ds_dp(offset, sigma, 0.4)],
            1.0,
            stride,
            MAX_TEXTURE_DIM_2D,
            |_| true,
        )
        .unwrap();
        assert_eq!(p.insets, ins);
        assert_eq!((p.target.width(), p.target.height()), (tw, th));
        assert!(
            matches!(p.outcome, Outcome::Plan { demand: Demand { gpu, .. }, .. } if gpu == peak)
        );
    }
    // A.2d: S-DS.
    let p = plan_layer(
        IRect::new(0, 0, 320, 24),
        IRect::new(-1000, -1000, 1280, 720),
        [0, 0],
        &[ds_dp([0.0, 2.0], 4.0, 0.4)],
        1.0,
        stride,
        MAX_TEXTURE_DIM_2D,
        |_| true,
    )
    .unwrap();
    assert_eq!(p.insets, [27, 25, 27, 29]);
    assert_eq!(p.target, IRect::new(-32, -32, 352, 56));
    assert_eq!(p.out, Some(IRect::new(-32, -32, 352, 56)));
    assert!(matches!(
        p.outcome,
        Outcome::Plan {
            demand: Demand {
                gpu: 405_504,
                instance: 2304
            },
            effect_passes: 3,
            ..
        }
    ));
    // Gốc neo: cùng V, KD dời 3 px và neo dời 3 px ⇒ T dời đúng 3 px (lưới theo lớp, Q-B10); neo (0, 0) thì khác.
    let shifted = target(
        IRect::new(3, 0, 323, 24),
        IRect::new(-997, -1000, 1283, 720),
        p.insets,
        [3, 0],
    );
    assert_eq!(shifted, Some(IRect::new(-29, -32, 355, 56)));
    let frame = target(
        IRect::new(3, 0, 323, 24),
        IRect::new(-997, -1000, 1283, 720),
        p.insets,
        [0, 0],
    );
    assert_eq!(frame, Some(IRect::new(-24, -32, 352, 56)));
    // Out(L) = T ∩ KD khi KD cắt; V ngoài tầm ⇒ T rỗng.
    let clipped = plan_layer(
        d,
        IRect::new(100, 100, 300, 200),
        [0, 0],
        &[blur_dp(8.0)],
        1.0,
        stride,
        MAX_TEXTURE_DIM_2D,
        |_| true,
    )
    .unwrap();
    assert_eq!(clipped.target, IRect::new(56, 56, 344, 248));
    assert_eq!(clipped.out, Some(IRect::new(100, 100, 300, 200)));
    let far = IRect::new(5000, 5000, 5100, 5100);
    assert_eq!(
        plan_layer(
            far,
            d,
            [5000, 5000],
            &[blur_dp(8.0)],
            1.0,
            stride,
            MAX_TEXTURE_DIM_2D,
            |_| true
        ),
        None
    );
    assert_eq!(
        plan_layer(
            d,
            d,
            [0, 0],
            &[blur_dp(0.1)],
            1.0,
            stride,
            MAX_TEXTURE_DIM_2D,
            |_| true
        ),
        None
    );

    // A.6a, A.7 (6): T 256 × 256, [Blur 12 px (d_σ 2), DropShadow 4 px (d_σ 1)].
    let chain = [
        StepPx::Blur { sigma: 12.0 },
        StepPx::DropShadow {
            offset: [0.0, 0.0],
            sigma: 4.0,
            color: [0.0, 0.0, 0.0, 1.0],
        },
    ];
    let at_k = |steps: &[StepPx], k| steps.iter().map(|&s| (s, s.level(k))).collect::<Vec<_>>();
    for (k, bytes, passes) in [
        (0, 917_504, 7),
        (1, 688_128, 8),
        (2, 565_248, 8),
        (3, 532_480, 8),
    ] {
        assert_eq!(target_bytes(256, 256, &at_k(&chain, k)), bytes, "k {k}");
        assert_eq!(plan_passes(&at_k(&chain, k)), passes, "k {k}");
    }
    for (k, bytes) in [(0, 393_216), (1, 294_912), (2, 270_336), (3, 270_336)] {
        assert_eq!(
            target_bytes(256, 256, &at_k(&chain[..1], k)),
            bytes,
            "chỉ Blur k {k}"
        );
        assert_eq!(u64::from(plan_passes(&at_k(&chain[..1], k))) * stride, 3072);
    }
    assert_eq!(target_bytes(256, 256, &[]), 262_144);

    // A.6b, bảng 3.6: ngân sách chỉ phần target (móc DENY_EFFECT_BYTES); (byte, bậc, degraded, skipped).
    let table: [(u64, Option<&[u32]>, u32, u32); 12] = [
        (10_000_000, Some(&[2, 1]), 0, 0),
        (917_504, Some(&[2, 1]), 0, 0),
        (917_503, Some(&[4, 2]), 2, 0),
        (600_000, Some(&[8, 4]), 4, 0),
        (550_000, Some(&[8, 8]), 5, 0),
        (532_480, Some(&[8, 8]), 5, 0),
        (532_479, Some(&[2]), 0, 1),
        (500_000, Some(&[2]), 0, 1),
        (300_000, Some(&[4]), 1, 1),
        (270_000, Some(&[]), 0, 2),
        (262_144, Some(&[]), 0, 2),
        (262_143, None, 0, 3),
    ];
    for (avail, levels, degraded, skipped) in table {
        let got = ladder(256, 256, &chain, stride, |dm| dm.gpu <= avail);
        match (levels, got) {
            (
                Some(want),
                Outcome::Plan {
                    levels,
                    effects_degraded,
                    effects_skipped,
                    ..
                },
            ) => {
                assert_eq!(levels, want, "{avail}");
                assert_eq!(
                    (effects_degraded, effects_skipped),
                    (degraded, skipped),
                    "{avail}"
                );
            }
            (None, Outcome::LayerFallback { effects_skipped }) => {
                assert_eq!(effects_skipped, skipped)
            }
            (want, got) => panic!("{avail}: muốn {want:?}, được {got:?}"),
        }
    }

    // A.7 (8): T 8 × 8 Blur d = 1: 512 + 1536 = 2048 B; d = 2: 384 + 3072 = 3456 B (hạ bậc tăng tổng). Với nhu cầu
    // hai phần, 2047 B không vừa bậc nào (k = 1..3 còn lớn hơn) ⇒ bỏ bước; 2048 vừa k = 0. Ca âm: bỏ uniform
    // (PB-28) thì 2047 B vừa k = 0.
    let blur = [StepPx::Blur { sigma: 1.0 }];
    assert_eq!(target_bytes(8, 8, &[(blur[0], 1)]) + 2 * stride, 2048);
    assert_eq!(target_bytes(8, 8, &[(blur[0], 2)]) + 4 * stride, 3456);
    let two_part = |avail: u64| move |dm: Demand| dm.gpu + dm.instance <= avail;
    assert!(matches!(
        ladder(8, 8, &blur, stride, two_part(2047)),
        Outcome::Plan { ref levels, effects_skipped: 1, .. } if levels.is_empty()
    ));
    assert!(matches!(
        ladder(8, 8, &blur, stride, two_part(2048)),
        Outcome::Plan { ref levels, effects_skipped: 0, demand: Demand { gpu: 512, instance: 1536 }, .. }
            if *levels == [1]
    ));
    assert!(matches!(
        ladder(8, 8, &blur, stride, |dm| dm.gpu <= 2047),
        Outcome::Plan {
            effects_skipped: 0,
            ..
        }
    ));
    assert_eq!(
        ladder(8, 8, &blur, stride, two_part(255)),
        Outcome::LayerFallback { effects_skipped: 2 }
    );
}

/// Giới hạn cạnh (3.4): `T` có cạnh lớn hơn `max_texture_dimension_2d` ⇒ `TooLarge` ⇒ lùi cả lớp (`effects_skipped =
/// 1 + n`; tất định, không thử thang H-B); biên 8.192 / 8.200 px ở cả hai chiều. Giới hạn áp cho cạnh của `T` (target
/// `C` đầy đủ), không cho `T/d`: bậc thô không cứu được lớp. Offset `3e38` dp ở scale 3 ⇒ `∞` ⇒ kẹp `2^14` px ⇒ lùi.
#[test]
fn blur_ref_target_edge_limit_falls_back() {
    let stride = slot_stride(256);
    let kd = IRect::new(-20_000, -20_000, 20_000, 20_000);
    let calls = std::cell::Cell::new(0);
    let plan = |w: i64, h: i64, fx: &[EffectDp], scale: f32| {
        plan_layer(
            IRect::new(0, 0, w, h),
            kd,
            [0, 0],
            fx,
            scale,
            stride,
            MAX_TEXTURE_DIM_2D,
            |_| {
                calls.set(calls.get() + 1);
                true
            },
        )
        .expect("T")
    };
    let fallback = Outcome::LayerFallback { effects_skipped: 2 };
    // Blur 8 px: lề 43 ⇒ T = V nới 48 mỗi phía (V bội 8).
    let blur = [blur_dp(8.0)];
    for (w, h, edge_ok) in [
        (8096, 64, true),
        (8104, 64, false),
        (64, 8096, true),
        (64, 8104, false),
    ] {
        calls.set(0);
        let p = plan(w, h, &blur, 1.0);
        assert_eq!((p.target.width(), p.target.height()), (w + 96, h + 96));
        if edge_ok {
            assert!(
                matches!(
                    p.outcome,
                    Outcome::Plan {
                        effects_skipped: 0,
                        ..
                    }
                ),
                "{w}x{h}: {:?}",
                p.outcome
            );
            assert_eq!(calls.get(), 1, "{w}x{h}");
        } else {
            assert_eq!(p.outcome, fallback, "{w}x{h}");
            assert_eq!(calls.get(), 0, "{w}x{h}: TooLarge không thử thang");
        }
    }
    // Cạnh T sau bậc d: Blur 64 px (d_σ 8, lề 267 ⇒ nới 272). T rộng 8.200 (T/8 rộng 1.025) vẫn lùi; 8.192 chạy ở d 8.
    let wide = [blur_dp(64.0)];
    let p = plan(7656, 64, &wide, 1.0);
    assert_eq!(p.target.width(), 8200);
    assert_eq!(p.outcome, fallback);
    let p = plan(7648, 64, &wide, 1.0);
    assert_eq!(p.target.width(), 8192);
    assert!(matches!(p.outcome, Outcome::Plan { ref levels, .. } if *levels == [8]));
    // Offset 3e38 dp ở scale 3 ⇒ ∞ ⇒ kẹp 2^14 px: T rộng 64 + 16.384 ⇒ lùi.
    let p = plan(64, 64, &[ds_dp([3e38, 0.0], 0.0, 0.5)], 3.0);
    assert_eq!(p.insets, [0, 0, 16_384, 0]);
    assert_eq!(p.target.width(), 16_448);
    assert_eq!(p.outcome, fallback);
}

// ---------------------------------------------------------------- kiểm đầu vào (review r2)

/// Mặt nạ khác cỡ nội dung ⇒ `InvalidInput` ở cả [`run`] và [`ideal`] (review r2 (1): `ideal` từng panic trong
/// `Plane::zip`).
#[test]
fn blur_ref_mask_size_mismatch_rejected_by_run_and_ideal() {
    let content = Bounds::exact(code_content(64, 64));
    let small_mask = Plane::filled(8, 8, 1.0);
    let blur = StepPx::Blur { sigma: 2.0 };
    assert_eq!(
        run(&content, Some(&small_mask), &[(blur, 1)], Store::Exact).unwrap_err(),
        RefError::InvalidInput
    );
    assert_eq!(
        ideal(&content.lo, Some(&small_mask), &[blur]).unwrap_err(),
        RefError::InvalidInput
    );
}

/// Miền offset của `DropShadow` là `±OFFSET_CLAMP_PX` (kẹp của [`effective_chain`], 3.1) ở cả [`run`] và [`ideal`]:
/// biên thuộc miền (bóng sắc và mờ, từng trục); ngoài miền (hữu hạn ngay trên biên, `±f64::MAX`, `±∞`, NaN) ⇒
/// `InvalidInput`, không panic (review r2 (2): `−f64::MAX` từng tràn `j0 + 1` trong lấy mẫu song tuyến).
#[test]
fn blur_ref_offset_domain_checked() {
    let content = Bounds::exact(filled(8, 8, [0.1, 0.1, 0.1, 0.5]));
    let lim = f64::from(OFFSET_CLAMP_PX);
    let ds = |offset: [f64; 2], sigma: f64| StepPx::DropShadow {
        offset,
        sigma,
        color: [0.0, 0.0, 0.0, 0.5],
    };
    for sigma in [0.0, 1.0] {
        for o in [
            -f64::MAX,
            f64::MAX,
            lim.next_up(),
            (-lim).next_down(),
            1e300,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NAN,
        ] {
            for offset in [[o, 0.0], [0.0, o]] {
                let step = ds(offset, sigma);
                assert_eq!(
                    run(&content, None, &[(step, 1)], Store::Exact).unwrap_err(),
                    RefError::InvalidInput,
                    "run {step:?}"
                );
                assert_eq!(
                    ideal(&content.lo, None, &[step]).unwrap_err(),
                    RefError::InvalidInput,
                    "ideal {step:?}"
                );
            }
        }
        for o in [lim, -lim] {
            for offset in [[o, 0.0], [0.0, o]] {
                let step = ds(offset, sigma);
                assert!(
                    run(&content, None, &[(step, 1)], Store::Exact).is_ok(),
                    "{step:?}"
                );
                assert!(ideal(&content.lo, None, &[step]).is_ok(), "{step:?}");
            }
        }
    }
}

/// G-B1 dùng [`q4_stats`] trực tiếp: một trục của thuật toán cụt một phần tử ⇒ panic, không cho số (review r2 (3)).
#[test]
#[should_panic(expected = "q4_stats: hai trục khác độ dài")]
fn blur_ref_q4_stats_rejects_truncated_axis() {
    let (ax, ay) = scene_axes(4.0, 64, 64, 0);
    let ide = (ideal_line(&ax, 4.0), ideal_line(&ay, 4.0));
    let mut alg = (blur_line(&ax, 4.0, 1), blur_line(&ay, 4.0, 1));
    alg.0.pop();
    let _ = q4_stats([0, 0, 0], 1.0, (&alg.0, &alg.1), (&ide.0, &ide.1));
}

/// [`q4_stats`] từ chối giá trị không hữu hạn (NaN qua làm tròn mã có thể thành một mã hợp lệ và che lỗi).
#[test]
#[should_panic(expected = "q4_stats: giá trị ngoài miền")]
fn blur_ref_q4_stats_rejects_nan() {
    let (ax, ay) = scene_axes(4.0, 64, 64, 0);
    let ide = (ideal_line(&ax, 4.0), ideal_line(&ay, 4.0));
    let mut alg = (blur_line(&ax, 4.0, 1), blur_line(&ay, 4.0, 1));
    let mid = alg.1.len() / 2;
    alg.1[mid] = f64::NAN;
    let _ = q4_stats([0, 0, 0], 1.0, (&alg.0, &alg.1), (&ide.0, &ide.1));
}

/// [`outside`] khẳng định độ dài của bốn vector mã trước khi đếm: khoảng mất hàng cuối (giữ chiều rộng) ⇒ panic, không
/// đếm thiếu (review r2 (4)).
#[test]
#[should_panic(expected = "outside: ")]
fn blur_ref_outside_rejects_missing_row() {
    let inner = CodeImage {
        w: 8,
        lo: vec![[128; 4]; 64],
        hi: vec![[128; 4]; 64],
    };
    let mut outer = CodeImage {
        w: 8,
        lo: vec![[0; 4]; 64],
        hi: vec![[255; 4]; 64],
    };
    outer.lo.truncate(56);
    outer.hi.truncate(56);
    let _ = outside(&outer, &inner, 8, 8);
}

/// [`outside`] khẳng định thứ tự cận của **cả hai** ảnh (review r3 (3)): khoảng ngoài `[10, 20]` và ảnh trong có cận
/// đảo `[20, 10]` không được đếm là "nằm trong" (`20 < 10` và `10 > 20` đều sai nên phép đếm cũ cho 0: xanh giả).
#[test]
#[should_panic(expected = "outside: ảnh: cận đảo")]
fn blur_ref_outside_rejects_inverted_inner() {
    let outer = CodeImage {
        w: 8,
        lo: vec![[10; 4]; 64],
        hi: vec![[20; 4]; 64],
    };
    let inner = CodeImage {
        w: 8,
        lo: vec![[20; 4]; 64],
        hi: vec![[10; 4]; 64],
    };
    let _ = outside(&outer, &inner, 8, 8);
}

/// Thông điệp panic của `f`, hoặc `None` nếu `f` không panic.
fn panic_message(f: impl FnOnce()) -> Option<String> {
    let err = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).err()?;
    Some(
        err.downcast_ref::<String>()
            .cloned()
            .or_else(|| err.downcast_ref::<&str>().map(|m| (*m).to_string()))
            .unwrap_or_default(),
    )
}

/// Họ hàm so sánh kiểm bằng hành vi (review r3, nhỏ 6): mọi phép so của tệp ([`pairs`], [`max_diff`], [`q4_stats`],
/// [`outside`], [`code_diffs`]) panic với thông điệp rõ khi hai đầu vào khác cỡ, có giá trị ngoài miền hay cận đảo,
/// thay vì cho một con số. Ca hợp lệ cùng bảng không panic (phép kiểm không phải hằng sai).
#[test]
fn blur_ref_comparisons_reject_malformed() {
    let code = |lo: u8, hi: u8, n: usize| CodeImage {
        w: 8,
        lo: vec![[lo; 4]; n],
        hi: vec![[hi; 4]; n],
    };
    let (ax, ay) = scene_axes(4.0, 64, 64, 0);
    let ide = (ideal_line(&ax, 4.0), ideal_line(&ay, 4.0));
    let alg = (blur_line(&ax, 4.0, 1), blur_line(&ay, 4.0, 1));
    let with = |axis: &[f64], v: f64| {
        let mut a = axis.to_vec();
        a[axis.len() / 2] = v;
        a
    };
    let poked = |v: f64| Plane::new(2, 2, vec![0.0, v, 0.0, 0.0]);
    let zero = Plane::filled(2, 2, 0.0);
    type Probe<'a> = (&'a str, Box<dyn FnOnce() + 'a>, Option<&'a str>);
    let cases: Vec<Probe> = vec![
        (
            "pairs khác độ dài",
            Box::new(|| {
                let _ = pairs(&[1, 2], &[1]).count();
            }),
            Some("pairs: hai dãy khác độ dài"),
        ),
        (
            "pairs rỗng",
            Box::new(|| {
                let _ = pairs::<u8, u8>(&[], &[]).count();
            }),
            Some("pairs: hai dãy khác độ dài"),
        ),
        (
            "max_diff khác cỡ",
            Box::new(|| {
                let _ = max_diff(&zero, &Plane::filled(2, 1, 0.0));
            }),
            Some("max_diff: hai ảnh khác cỡ"),
        ),
        (
            "max_diff NaN",
            Box::new(|| {
                let _ = max_diff(&zero, &poked(f64::NAN));
            }),
            Some("max_diff: giá trị ngoài miền"),
        ),
        (
            "max_diff 2",
            Box::new(|| {
                let _ = max_diff(&poked(2.0), &zero);
            }),
            Some("max_diff: giá trị ngoài miền"),
        ),
        (
            "max_diff hợp lệ",
            Box::new(|| assert_eq!(max_diff(&poked(0.5), &zero), 0.5)),
            None,
        ),
        (
            "q4_stats trục cụt",
            Box::new(|| {
                let _ = q4_stats([0; 3], 1.0, (&alg.0[1..], &alg.1), (&ide.0, &ide.1));
            }),
            Some("q4_stats: hai trục khác độ dài"),
        ),
        (
            "q4_stats −0,5",
            Box::new(|| {
                let bad = with(&alg.1, -0.5);
                let _ = q4_stats([0; 3], 1.0, (&alg.0, &bad), (&ide.0, &ide.1));
            }),
            Some("q4_stats: giá trị ngoài miền"),
        ),
        (
            "q4_stats hợp lệ",
            Box::new(|| {
                let _ = q4_stats([0; 3], 1.0, (&alg.0, &alg.1), (&ide.0, &ide.1));
            }),
            None,
        ),
        (
            "outside mất hàng",
            Box::new(|| {
                let _ = outside(&code(0, 255, 56), &code(9, 9, 64), 8, 8);
            }),
            Some("outside: khoảng: ảnh mã sai cỡ"),
        ),
        (
            "outside khoảng đảo",
            Box::new(|| {
                let _ = outside(&code(20, 10, 64), &code(15, 15, 64), 8, 8);
            }),
            Some("outside: khoảng: cận đảo"),
        ),
        (
            "outside ảnh đảo",
            Box::new(|| {
                let _ = outside(&code(10, 20, 64), &code(20, 10, 64), 8, 8);
            }),
            Some("outside: ảnh: cận đảo"),
        ),
        (
            "outside hợp lệ",
            Box::new(|| assert_eq!(outside(&code(10, 20, 64), &code(5, 15, 64), 8, 8), 256)),
            None,
        ),
        (
            "code_diffs khác cỡ",
            Box::new(|| {
                let _ = code_diffs(&code(9, 9, 64), &code(9, 9, 56), 8, 8);
            }),
            Some("code_diffs: ảnh mã sai cỡ"),
        ),
        (
            "code_diffs đảo",
            Box::new(|| {
                let _ = code_diffs(&code(9, 9, 64), &code(9, 8, 64), 8, 8);
            }),
            Some("code_diffs: cận đảo"),
        ),
    ];
    let mut failures = Vec::new();
    for (name, f, want) in cases {
        let got = panic_message(f);
        let ok = match (&got, want) {
            (Some(m), Some(w)) => m.contains(w),
            (None, None) => true,
            _ => false,
        };
        if !ok {
            failures.push(format!("{name}: muốn {want:?}, được {got:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Trần bộ nhớ trung gian (review r3 (4)), kiểm trong [`check`] trước mọi bản sao: ca của review (target 8.192 × 8.192,
/// chuỗi rỗng) dưới trần công việc nhưng vượt trần bộ nhớ của [`run`] và [`ideal`], nên phần cỡ của [`check`]
/// ([`size_ok`]) từ chối; kiểm bằng phép tính, không dựng ảnh. Biên thật qua [`check`] với ảnh 4 kênh (~45 MB):
/// [`run`] nhận 1.176 × 1.176 và từ chối 1.184 × 1.184 (`MAX_MODEL_BYTES / (8 · RUN_PEAK_PLANES)` = 1.398.101 texel);
/// chính [`run`] cũng từ chối 1.184 × 1.184.
#[test]
fn blur_ref_memory_capped_before_allocation() {
    assert!(work(8192, 8192, &[]) <= MAX_WORK);
    assert!(ideal_work(8192, 8192, &[]) <= MAX_WORK);
    for (name, peak) in [("run", RUN_PEAK_PLANES), ("ideal", IDEAL_PEAK_PLANES)] {
        assert!(model_bytes(8192, 8192, peak) > MAX_MODEL_BYTES, "{name}");
        assert!(!size_ok(8192, 8192, true, peak), "{name}");
        assert!(!size_ok(8192, 8192, false, peak), "{name}");
    }
    // `composite` chỉ cấp ảnh mã (8 byte mỗi texel): 8.192² vừa đúng trần.
    assert_eq!(
        model_bytes(8192, 8192, COMPOSITE_PEAK_PLANES),
        MAX_MODEL_BYTES
    );
    assert!(size_ok(8192, 8192, false, COMPOSITE_PEAK_PLANES));
    assert_eq!(MAX_MODEL_BYTES / (8 * RUN_PEAK_PLANES), 1_398_101);
    for (side, want) in [
        (1176, Ok((1176, 1176))),
        (1184, Err(RefError::InvalidInput)),
    ] {
        assert_eq!(
            size_ok(side, side, true, RUN_PEAK_PLANES),
            want.is_ok(),
            "{side}"
        );
        let img = filled(side, side, [0.1, 0.1, 0.1, 0.5]);
        let input = Input {
            lo: &img,
            hi: &img,
            grid: true,
            peak_planes: RUN_PEAK_PLANES,
            mask: None,
            steps: Vec::new(),
            store: Store::Exact,
            opacity: 1.0,
        };
        assert_eq!(check(&input), want, "{side}");
    }
    // Qua mô hình: `run` khai đúng số kênh đỉnh của nó, nên từ chối 1.184² trước khi sao chép (nội dung ~90 MB).
    let content = Bounds::exact(filled(1184, 1184, [0.1, 0.1, 0.1, 0.5]));
    assert_eq!(
        run(&content, None, &[], Store::Exact).unwrap_err(),
        RefError::InvalidInput
    );
}

/// Một chỗ dùng định danh `zip` trong mã Rust (xem [`zip_uses`]).
#[derive(Debug, PartialEq)]
enum ZipUse {
    /// Gọi dạng phương thức `x.zip(..)` (kể cả có khoảng trắng hay xuống dòng quanh dấu chấm).
    Method,
    /// Dạng đường dẫn `Đoạn::zip` (`Plane::zip`, `Iterator::zip`, `iter::zip`); giữ đoạn đứng trước.
    Path(String),
    /// Dạng khác (hàm tự do `zip(..)` đã nhập, tên biến, ...).
    Other,
}

/// `src` với chú thích (`//`, `/* */` lồng), chuỗi (thường, `r#".."#`) và ký tự (`'x'`, `'\n'`) thay bằng khoảng
/// trắng, giữ xuống dòng; nhãn đời sống (`'a`) giữ nguyên.
fn strip_code(src: &str) -> Vec<char> {
    let c: Vec<char> = src.chars().collect();
    let ident = |ch: char| ch.is_alphanumeric() || ch == '_';
    let mut out = Vec::with_capacity(c.len());
    let mut i = 0;
    while i < c.len() {
        let rest = &c[i..];
        let hashes = rest[1..].iter().take_while(|&&ch| ch == '#').count();
        let raw =
            rest[0] == 'r' && (i == 0 || !ident(c[i - 1])) && rest.get(1 + hashes) == Some(&'"');
        let skip = if rest.starts_with(&['/', '/']) {
            rest.iter().position(|&ch| ch == '\n').unwrap_or(rest.len())
        } else if rest.starts_with(&['/', '*']) {
            let (mut depth, mut j) = (0, 0);
            while j < rest.len() {
                if rest[j..].starts_with(&['/', '*']) {
                    depth += 1;
                    j += 2;
                } else if rest[j..].starts_with(&['*', '/']) {
                    depth -= 1;
                    j += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    j += 1;
                }
            }
            j.min(rest.len())
        } else if raw {
            // Thân bắt đầu sau `r`, `#`·n, `"`; kết thúc ở `"` theo sau đúng n dấu `#`.
            let closes = |j: usize| {
                rest[j] == '"'
                    && rest[j + 1..].iter().take_while(|&&ch| ch == '#').count() >= hashes
            };
            (2 + hashes..rest.len())
                .find(|&j| closes(j))
                .map_or(rest.len(), |j| (j + 1 + hashes).min(rest.len()))
        } else if rest[0] == '"' {
            let mut j = 1;
            while j < rest.len() && rest[j] != '"' {
                j += if rest[j] == '\\' { 2 } else { 1 };
            }
            (j + 1).min(rest.len())
        } else if rest[0] == '\'' && rest.get(1) == Some(&'\\') {
            // `'\x'`: ký tự thoát ở chỉ số 2 (có thể là `'`), dấu đóng tìm từ chỉ số 3.
            rest.get(3..)
                .and_then(|r| r.iter().position(|&ch| ch == '\''))
                .map_or(rest.len(), |j| j + 4)
        } else if rest[0] == '\'' && rest.get(2) == Some(&'\'') {
            3
        } else {
            0
        };
        if skip == 0 {
            out.push(rest[0]);
            i += 1;
        } else {
            out.extend(
                rest[..skip]
                    .iter()
                    .map(|&ch| if ch == '\n' { '\n' } else { ' ' }),
            );
            i += skip;
        }
    }
    out
}

/// Mọi chỗ dùng định danh `zip` (nguyên từ) trong mã Rust `src`, sau [`strip_code`]: (dòng, dạng). Dạng đọc từ token
/// đứng trước, bỏ qua khoảng trắng: `.` là [`ZipUse::Method`]; `::` là [`ZipUse::Path`] với đoạn trước nó.
fn zip_uses(src: &str) -> Vec<(usize, ZipUse)> {
    let code = strip_code(src);
    let ident = |ch: char| ch.is_alphanumeric() || ch == '_';
    // Chỉ số của ký tự khác khoảng trắng cuối cùng trước `end`.
    let back = |end: usize| code[..end].iter().rposition(|ch| !ch.is_whitespace());
    let mut uses = Vec::new();
    for (i, word) in code.windows(3).enumerate() {
        let starts = i == 0 || !ident(code[i - 1]);
        let ends = code.get(i + 3).is_none_or(|&ch| !ident(ch));
        if *word != ['z', 'i', 'p'] || !starts || !ends {
            continue;
        }
        let line = 1 + code[..i].iter().filter(|&&ch| ch == '\n').count();
        let kind = match back(i) {
            Some(k) if code[k] == '.' => ZipUse::Method,
            Some(k) if k > 0 && code[k] == ':' && code[k - 1] == ':' => {
                let end = back(k - 1).map_or(0, |e| e + 1);
                let start = code[..end]
                    .iter()
                    .rposition(|&ch| !ident(ch))
                    .map_or(0, |k| k + 1);
                ZipUse::Path(code[start..end].iter().collect())
            }
            _ => ZipUse::Other,
        };
        uses.push((line, kind));
    }
    uses
}

/// Dòng `[đầu, cuối]` (đánh số từ 1) của hàm tự do `fn name` trong `src`: từ dòng khai báo tới dòng `}` đầu tiên ở cột 0.
fn fn_lines(src: &str, name: &str) -> (usize, usize) {
    let head = format!("fn {name}");
    let lines: Vec<&str> = src.lines().collect();
    let start = lines
        .iter()
        .position(|l| l.starts_with(&head))
        .expect("khai báo");
    let end = start
        + lines[start..]
            .iter()
            .position(|l| *l == "}")
            .expect("cuối hàm");
    (start + 1, end + 1)
}

/// `Iterator::zip` bỏ phần dư của dãy dài hơn, nên trong tệp test này chỉ [`pairs`] gọi nó (sau khi khẳng định cùng độ
/// dài); `Plane::zip` (kiểm cỡ) được dùng ở dạng đường dẫn. Quét **token** của chính tệp bằng [`zip_uses`] (bỏ chú
/// thích, chuỗi, ký tự; không phụ thuộc khoảng trắng hay xuống dòng), sau khi tự kiểm bộ quét trên các dạng viết khác
/// nhau (review r3, nhỏ 6: quét chuỗi `.zip(` cũ bỏ sót `.zip (b)` và `Iterator::zip(a, b)`). Giới hạn: không thấy
/// `zip` sinh bởi macro hay gọi qua hàm của module khác; phần còn lại của phép so được kiểm bằng hành vi
/// (`blur_ref_comparisons_reject_malformed`).
#[test]
fn blur_ref_tests_zip_only_in_pairs() {
    let path = |p: &str| ZipUse::Path(p.to_string());
    let probes = [
        ("a.zip(b)", vec![ZipUse::Method]),
        ("a.zip (b)", vec![ZipUse::Method]),
        ("a\n    .zip(b)", vec![ZipUse::Method]),
        ("a . zip(b)", vec![ZipUse::Method]),
        ("Iterator::zip(a, b)", vec![path("Iterator")]),
        ("std::iter::zip(a, b)", vec![path("iter")]),
        (
            "use std::iter::zip;\nzip(a, b)",
            vec![path("iter"), ZipUse::Other],
        ),
        ("Plane :: zip(&p, &q, f)", vec![path("Plane")]),
        ("// a.zip(b)\n/* a.zip(b) /* x */ a.zip(b) */", vec![]),
        ("let s = \"a.zip(b)\"; let t = 'z';", vec![]),
        ("let s = r#\"a.zip(\"b\")\"#;", vec![]),
        ("fn f<'a>(x: &'a [u8]) { x.zip(y) }", vec![ZipUse::Method]),
        ("unzip(a); zipper.zip_with(b); zip_uses(c)", vec![]),
    ];
    for (src, want) in probes {
        let got: Vec<ZipUse> = zip_uses(src).into_iter().map(|(_, u)| u).collect();
        assert_eq!(got, want, "bộ quét: {src:?}");
    }
    let src = include_str!("tests.rs");
    let (start, end) = fn_lines(src, "pairs");
    let uses = zip_uses(src);
    let bad: Vec<&(usize, ZipUse)> = uses
        .iter()
        .filter(|(line, u)| match u {
            ZipUse::Method => !(start..=end).contains(line),
            ZipUse::Path(p) => p != "Plane",
            ZipUse::Other => true,
        })
        .collect();
    assert!(bad.is_empty(), "zip ngoài pairs: {bad:?}");
    let in_pairs = uses.iter().filter(|(_, u)| *u == ZipUse::Method).count();
    assert_eq!(
        in_pairs, 1,
        "pairs gọi Iterator::zip đúng một lần: {uses:?}"
    );
}

/// Phần đầu vào mà một mô hình nhận; một ca xấu chỉ áp cho mô hình nhận phần bị hỏng.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    /// Nội dung (mọi kênh; cận dưới và trên như nhau).
    Content,
    /// Riêng cận trên của nội dung.
    Hi,
    /// Ảnh là target `T` (cạnh bội 8).
    Grid,
    /// Mặt nạ.
    Mask,
    /// Bước của chuỗi.
    Steps,
    /// Bậc của bước.
    Levels,
    /// Cách ghi (`ε_q`).
    Store,
    /// Opacity của ghép.
    Opacity,
}

/// Đầu vào chung của bảng phản chiếu; mỗi mô hình lấy phần nó nhận.
#[derive(Clone)]
struct Case {
    content: Bounds,
    mask: Option<Plane>,
    steps: Vec<(StepPx, u32)>,
    store: Store,
    opacity: f64,
}

/// Một mô hình ảnh: tên (đúng tên hàm), phần đầu vào nó nhận, lời gọi.
type Model = (
    &'static str,
    &'static [Part],
    fn(&Case) -> Result<(), RefError>,
);

/// [`run`] và hậu điều kiện: kết quả có `lo ≤ hi`.
fn model_run(c: &Case) -> Result<(), RefError> {
    run(&c.content, c.mask.as_ref(), &c.steps, c.store)
        .map(|r| assert_bounds_ordered("run: kết quả", &r.image))
}

fn model_ideal(c: &Case) -> Result<(), RefError> {
    let chain: Vec<StepPx> = c.steps.iter().map(|&(s, _)| s).collect();
    ideal(&c.content.lo, c.mask.as_ref(), &chain).map(drop)
}

/// [`composite`] và hậu điều kiện: ảnh mã đúng cỡ, `lo ≤ hi`.
fn model_composite(c: &Case) -> Result<(), RefError> {
    composite(WHITE, &c.content, c.opacity, c.store).map(|out| {
        let (w, h) = c.content.size();
        assert_code_shape("composite: kết quả", &out, w, h);
        assert_code_ordered("composite: kết quả", &out);
    })
}

/// Mọi mô hình ảnh công khai-trong-crate của `blur_ref.rs`. Thêm mô hình là phải thêm vào đây:
/// `blur_ref_models_listed` quét mã và đòi mọi hàm tự do `pub(crate)` nhận ảnh hay bước nằm ở đây hoặc ở
/// [`NOT_MODELS`].
const MODELS: &[Model] = &[
    (
        "run",
        &[
            Part::Content,
            Part::Hi,
            Part::Grid,
            Part::Mask,
            Part::Steps,
            Part::Levels,
            Part::Store,
        ],
        model_run,
    ),
    (
        "ideal",
        &[Part::Content, Part::Mask, Part::Steps],
        model_ideal,
    ),
    (
        "composite",
        &[Part::Content, Part::Hi, Part::Store, Part::Opacity],
        model_composite,
    ),
];

/// Ca hợp lệ: nội dung 8 × 8, mặt nạ, `Blur` rồi `DropShadow` mờ ở bậc 1, khoảng `EPS_Q`, opacity 1.
fn base_case() -> Case {
    Case {
        content: Bounds::exact(filled(8, 8, [0.1, 0.1, 0.1, 0.5])),
        mask: Some(Plane::filled(8, 8, 1.0)),
        steps: vec![
            (StepPx::Blur { sigma: 1.0 }, 1),
            (
                StepPx::DropShadow {
                    offset: [1.5, -2.0],
                    sigma: 1.0,
                    color: [0.0, 0.0, 0.0, 0.5],
                },
                1,
            ),
        ],
        store: Store::Quantize {
            eps: layer_ref::EPS_Q,
        },
        opacity: 1.0,
    }
}

/// Ca hợp lệ với nội dung `img` (hai cận như nhau) và mặt nạ 1 cùng cỡ: chỉ nội dung khác ca gốc.
fn with_content(img: Rgba) -> Case {
    let (w, h) = (img[0].w, img[0].h);
    Case {
        content: Bounds::exact(img),
        mask: Some(Plane::filled(w, h, 1.0)),
        ..base_case()
    }
}

/// Ca hợp lệ với một bước duy nhất `(step, d)`.
fn with_step(step: StepPx, d: u32) -> Case {
    Case {
        steps: vec![(step, d)],
        ..base_case()
    }
}

/// Ảnh 8 × 8 hợp lệ với texel `(3, 2)` kênh `c` đổi thành `v`.
fn poke(c: usize, v: f64) -> Rgba {
    let mut img = filled(8, 8, [0.1, 0.1, 0.1, 0.5]);
    img[c].v[2 * 8 + 3] = v;
    img
}

/// Bảng ca xấu: (tên, phần bị hỏng, ca). Mỗi ca chỉ hỏng một phần so với [`base_case`].
fn bad_cases() -> Vec<(String, Part, Case)> {
    let mut rows: Vec<(String, Part, Case)> = Vec::new();
    let mut add = |name: String, part: Part, case: Case| rows.push((name, part, case));
    let ok = [0.1, 0.1, 0.1, 0.5];
    // Nội dung: cỡ 0, độ dài khác w·h, kênh khác cỡ, giá trị không hữu hạn, cạnh quá giới hạn.
    for (w, h) in [(0, 0), (0, 8), (8, 0)] {
        add(
            format!("cỡ {w}×{h}"),
            Part::Content,
            with_content(filled(w, h, ok)),
        );
    }
    let mut short = filled(8, 8, ok);
    short[3] = Plane {
        w: 8,
        h: 8,
        v: vec![0.5; 63],
    };
    add("v.len ≠ w·h".into(), Part::Content, with_content(short));
    let mut ragged = filled(8, 8, ok);
    ragged[1] = Plane::filled(16, 8, 0.1);
    add("kênh khác cỡ".into(), Part::Content, with_content(ragged));
    for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for c in [0, 3] {
            add(
                format!("nội dung {v} kênh {c}"),
                Part::Content,
                with_content(poke(c, v)),
            );
        }
    }
    // Giá trị hữu hạn ngoài miền `[0, 1]` (review r3 (1); `f64::MAX` từng làm `M·C` thành `∞` mà `run` vẫn `Ok`):
    // màu và alpha, dưới và trên, ngay trên dung sai.
    for (c, v) in [
        (0, f64::MAX),
        (1, -0.1),
        (2, 1.5),
        (0, 1.0 + 1e-6),
        (3, 1.5),
        (3, -1.0),
    ] {
        add(
            format!("nội dung {v} kênh {c}"),
            Part::Content,
            with_content(poke(c, v)),
        );
    }
    let edge = MAX_TEXTURE_DIM_2D as usize + GRID_PX as usize;
    add(
        format!("cạnh {edge}"),
        Part::Content,
        with_content(filled(edge, 8, ok)),
    );
    add(
        format!("cao {edge}"),
        Part::Content,
        with_content(filled(8, edge, ok)),
    );
    // Riêng cận trên.
    let mut hi_size = base_case();
    hi_size.content.hi = filled(16, 8, ok);
    add("hi khác cỡ lo".into(), Part::Hi, hi_size);
    let mut hi_nan = base_case();
    hi_nan.content.hi = poke(1, f64::NAN);
    add("hi NaN".into(), Part::Hi, hi_nan);
    // Thứ tự cận (review r3 (2)): cận trên dưới cận dưới ở một texel (màu, alpha); ca của review (RGB `lo` 1, `hi` 0,
    // alpha 1: `composite` từng trả khoảng mã đảo `(255, 0)`).
    for c in [0, 3] {
        let mut inv = base_case();
        inv.content.hi = poke(c, 0.05);
        add(format!("hi < lo kênh {c}"), Part::Hi, inv);
    }
    let mut flip = base_case();
    flip.content = Bounds {
        lo: filled(8, 8, [1.0, 1.0, 1.0, 1.0]),
        hi: filled(8, 8, [0.0, 0.0, 0.0, 1.0]),
    };
    add("RGB lo 1, hi 0".into(), Part::Hi, flip);
    // Lưới của target.
    add(
        "8×12 không bội 8".into(),
        Part::Grid,
        with_content(filled(8, 12, ok)),
    );
    // Mặt nạ: ca của review r2 (1), độ dài sai, không hữu hạn.
    let mut mask_small = with_content(filled(64, 64, ok));
    mask_small.mask = Some(Plane::filled(8, 8, 1.0));
    add("mặt nạ 8×8, nội dung 64×64".into(), Part::Mask, mask_small);
    let mut mask_short = base_case();
    mask_short.mask = Some(Plane {
        w: 8,
        h: 8,
        v: vec![1.0; 56],
    });
    add("mặt nạ v.len ≠ w·h".into(), Part::Mask, mask_short);
    for v in [f64::NAN, f64::INFINITY, 2.0, -1.0, 1.0 + 1e-6] {
        let mut m = base_case();
        m.mask = Some(Plane::filled(8, 8, v));
        add(format!("mặt nạ {v}"), Part::Mask, m);
    }
    // Bước: σ ngoài miền (Blur và DropShadow), Blur dưới ngưỡng, offset ngoài miền, màu ngoài [0, 1].
    let max = f64::from(MAX_BLUR_SIGMA_PX);
    let lim = f64::from(OFFSET_CLAMP_PX);
    let ds = |offset: [f64; 2], sigma: f64, color: Lin| StepPx::DropShadow {
        offset,
        sigma,
        color,
    };
    let black = [0.0, 0.0, 0.0, 0.5];
    for sigma in [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        -1.0,
        max.next_up(),
        f64::MAX,
    ] {
        add(
            format!("Blur σ {sigma}"),
            Part::Steps,
            with_step(StepPx::Blur { sigma }, 1),
        );
        add(
            format!("DS σ {sigma}"),
            Part::Steps,
            with_step(ds([1.0, 1.0], sigma, black), 1),
        );
    }
    add(
        "Blur σ 0,2".into(),
        Part::Steps,
        with_step(StepPx::Blur { sigma: 0.2 }, 1),
    );
    for o in [
        -f64::MAX,
        f64::MAX,
        lim.next_up(),
        (-lim).next_down(),
        f64::NAN,
        f64::INFINITY,
    ] {
        for (offset, sigma) in [([o, 0.0], 0.0), ([0.0, o], 1.0)] {
            add(
                format!("offset {offset:?} σ {sigma}"),
                Part::Steps,
                with_step(ds(offset, sigma, black), 1),
            );
        }
    }
    for c in [f64::NAN, 1.5, -0.1] {
        add(
            format!("màu {c}"),
            Part::Steps,
            with_step(ds([1.0, 1.0], 1.0, [c, 0.0, 0.0, 0.5]), 1),
        );
    }
    // Bậc.
    for d in [0, 3, 16] {
        add(
            format!("bậc {d}"),
            Part::Levels,
            with_step(StepPx::Blur { sigma: 1.0 }, d),
        );
    }
    add(
        "bóng sắc bậc 2".into(),
        Part::Levels,
        with_step(ds([1.0, 1.0], 0.0, black), 2),
    );
    // Cách ghi và opacity.
    for eps in [f64::NAN, -0.1, 0.6, f64::INFINITY] {
        let mut s = base_case();
        s.store = Store::Quantize { eps };
        add(format!("ε_q {eps}"), Part::Store, s);
    }
    for opacity in [f64::NAN, -0.1, 1.5, f64::INFINITY] {
        let mut s = base_case();
        s.opacity = opacity;
        add(format!("opacity {opacity}"), Part::Opacity, s);
    }
    rows
}

/// Ca biên hợp lệ: mọi mô hình nhận.
fn edge_cases() -> Vec<(String, Case)> {
    let lim = f64::from(OFFSET_CLAMP_PX);
    let mut rows = vec![("gốc".to_string(), base_case())];
    for o in [lim, -lim] {
        for (offset, sigma) in [([o, 0.0], 0.0), ([0.0, o], 1.0)] {
            let step = StepPx::DropShadow {
                offset,
                sigma,
                color: [0.0, 0.0, 0.0, 0.5],
            };
            rows.push((format!("offset {offset:?} σ {sigma}"), with_step(step, 1)));
        }
    }
    let max = f64::from(MAX_BLUR_SIGMA_PX);
    rows.push((
        "Blur σ 256 bậc 8".into(),
        with_step(StepPx::Blur { sigma: max }, 8),
    ));
    rows.push((
        "Blur σ 0,25".into(),
        with_step(
            StepPx::Blur {
                sigma: SIGMA_IDENTITY_PX,
            },
            1,
        ),
    ));
    for eps in [0.0, 0.5] {
        let mut s = base_case();
        s.store = Store::Quantize { eps };
        rows.push((format!("ε_q {eps}"), s));
    }
    for opacity in [0.0, 1.0] {
        let mut s = base_case();
        s.opacity = opacity;
        rows.push((format!("opacity {opacity}"), s));
    }
    let mut no_mask = base_case();
    no_mask.mask = None;
    rows.push(("không mặt nạ".into(), no_mask));
    // Biên của miền: 0 và 1 ở mọi kênh, mặt nạ 0; lệch cỡ ULP (như tổng trọng số chuẩn hoá) nằm trong dung sai.
    for color in [[0.0; 4], [1.0; 4]] {
        rows.push((
            format!("nội dung {color:?}"),
            with_content(filled(8, 8, color)),
        ));
    }
    rows.push(("alpha 1 + 1e-12".into(), with_content(poke(3, 1.0 + 1e-12))));
    let mut mask0 = base_case();
    mask0.mask = Some(Plane::filled(8, 8, 0.0));
    rows.push(("mặt nạ 0".into(), mask0));
    rows
}

/// Bảng phản chiếu (review r2): mọi ca xấu của [`bad_cases`] qua **mọi** mô hình của [`MODELS`] nhận phần bị hỏng đều
/// trả `InvalidInput`, không panic, không `Ok`; mọi ca biên hợp lệ qua mọi mô hình đều `Ok`. Mô hình quên gọi hàm kiểm
/// chung thì ít nhất các ca nội dung (mọi mô hình nhận nội dung) đỏ.
#[test]
fn blur_ref_every_model_rejects_bad_input() {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    let call = |m: &Model, c: &Case| catch_unwind(AssertUnwindSafe(|| (m.2)(c)));
    let mut failures = Vec::new();
    for (name, case) in edge_cases() {
        for m in MODELS {
            match call(m, &case) {
                Ok(Ok(())) => {}
                Ok(Err(e)) => failures.push(format!("biên {name} × {}: {e:?}", m.0)),
                Err(_) => failures.push(format!("biên {name} × {}: panic", m.0)),
            }
        }
    }
    let rows = bad_cases();
    for (name, part, case) in &rows {
        let takers: Vec<&Model> = MODELS.iter().filter(|m| m.1.contains(part)).collect();
        assert!(
            !takers.is_empty(),
            "{name}: không mô hình nào nhận {part:?}"
        );
        for m in takers {
            match call(m, case) {
                Ok(Err(RefError::InvalidInput)) => {}
                Ok(Ok(())) => failures.push(format!("{name} × {}: Ok", m.0)),
                Ok(Err(e)) => failures.push(format!("{name} × {}: {e:?}", m.0)),
                Err(_) => failures.push(format!("{name} × {}: panic", m.0)),
            }
        }
    }
    for m in MODELS {
        assert!(m.1.contains(&Part::Content), "{} phải nhận nội dung", m.0);
    }
    assert!(
        failures.is_empty(),
        "{} lỗi:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// Hàm tự do `pub(crate)` nhận ảnh hay bước mà không phải mô hình ảnh, kèm lý do (xem [`MODELS`]).
const NOT_MODELS: [(&str, &str); 6] = [
    (
        "work",
        "ước lượng của run (gọi sau check), bão hoà với mọi đầu vào, không đọc ảnh",
    ),
    ("ideal_work", "ước lượng của ideal, như work"),
    (
        "chain_insets",
        "(d) kế hoạch, không ảnh: E* do effective_chain sinh (offset kẹp ±2^14 px, σ ≤ 256)",
    ),
    ("target_bytes", "(d) kế hoạch, như chain_insets"),
    ("plan_passes", "(d) kế hoạch, như chain_insets"),
    ("ladder", "(d) kế hoạch, như chain_insets"),
];

/// Danh sách mô hình đầy đủ: mọi hàm tự do `pub(crate)` của `blur_ref.rs` có tham số kiểu ảnh hay bước (`Plane`,
/// `Rgba`, `Bounds`, `CodeImage`, `StepPx`) nằm ở [`MODELS`] (nên qua bảng phản chiếu) hoặc [`NOT_MODELS`], và hai
/// danh sách không có tên thừa. Thêm mô hình mà quên liệt kê ⇒ đỏ ở đây.
#[test]
fn blur_ref_models_listed() {
    let src = include_str!("../blur_ref.rs");
    let head = "\npub(crate) fn ";
    let mut found: Vec<&str> = Vec::new();
    for (at, _) in src.match_indices(head) {
        let rest = &src[at + head.len()..];
        let name_end = rest.find(['(', '<']).expect("tên hàm");
        let open = rest.find('(').expect("tham số");
        let mut depth = 0;
        let close = rest[open..]
            .char_indices()
            .find_map(|(i, ch)| {
                depth += match ch {
                    '(' => 1,
                    ')' => -1,
                    _ => 0,
                };
                (depth == 0).then_some(open + i)
            })
            .expect("ngoặc đóng");
        let params = &rest[open..close];
        if ["Plane", "Rgba", "Bounds", "CodeImage", "StepPx"]
            .iter()
            .any(|t| params.contains(t))
        {
            found.push(&rest[..name_end]);
        }
    }
    let mut listed: Vec<&str> = MODELS
        .iter()
        .map(|m| m.0)
        .chain(NOT_MODELS.iter().map(|m| m.0))
        .collect();
    found.sort_unstable();
    listed.sort_unstable();
    assert_eq!(
        found, listed,
        "hàm nhận ảnh hay bước chưa liệt kê, hoặc tên thừa"
    );
}

/// Ép kiểu từ `f64` của module không tràn (review r2 (2)): lấy mẫu song tuyến với offset `±f64::MAX` (chỉ số `j0` bão
/// hoà ở `i64::MAX`, `j0 + 1` bão hoà) cho 0, không panic; tầm của σ ngoài miền bão hoà ở `i64::MAX` thay vì số âm;
/// nhân một trục từ chối σ ngoài miền thay vì cấp bộ nhớ theo nó.
#[test]
fn blur_ref_casts_saturate() {
    let line = [1.0; 8];
    for off in [-f64::MAX, f64::MAX] {
        for d in [1, 8] {
            assert_eq!(
                resample_line(&line, d, 8, off),
                vec![0.0; 8],
                "off {off} d {d}"
            );
        }
    }
    for d in [1, 2, 4, 8] {
        assert_eq!(reach_at(f64::MAX, d), i64::MAX, "d {d}");
        assert_eq!(reach_at(f64::INFINITY, d), i64::MAX, "d {d}");
    }
    for sigma in [
        0.0,
        -1.0,
        f64::NAN,
        f64::from(MAX_BLUR_SIGMA_PX).next_up(),
        f64::MAX,
    ] {
        let k = std::panic::catch_unwind(|| kernel(sigma, CUT_SIGMAS));
        assert!(k.is_err(), "kernel σ {sigma}");
        let s = std::panic::catch_unwind(|| ideal_shift_line(&line, sigma, 0.0));
        assert!(s.is_err(), "ideal_shift_line σ {sigma}");
    }
    let off = std::panic::catch_unwind(|| ideal_shift_line(&line, 1.0, -f64::MAX));
    assert!(off.is_err(), "ideal_shift_line offset −f64::MAX");
}

/// SHA-256 (FIPS 180-4), hex. Crate không có phụ thuộc băm; chỉ để ghim ảnh golden của G-B4.
fn sha256(data: &[u8]) -> String {
    /// `n` số nguyên tố đầu.
    fn primes(n: usize) -> Vec<u32> {
        (2..)
            .filter(|p| (2..*p).take_while(|d| d * d <= *p).all(|d| p % d != 0))
            .take(n)
            .collect()
    }
    /// 32 bit đầu phần lẻ của căn bậc `root` của `p`, tính bằng số nguyên.
    fn fraction(p: u32, root: u32) -> u32 {
        let target = u128::from(p) << (32 * root);
        let (mut lo, mut hi) = (0u128, 1u128 << 40);
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if mid.pow(root) <= target {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo as u32
    }
    let k: Vec<u32> = primes(64).into_iter().map(|p| fraction(p, 3)).collect();
    let mut state: Vec<u32> = primes(8).into_iter().map(|p| fraction(p, 2)).collect();
    let mut message = data.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend((data.len() as u64 * 8).to_be_bytes());
    for block in message.as_chunks::<64>().0 {
        let mut w: Vec<u32> = block
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| u32::from_be_bytes(*b))
            .collect();
        for i in 16..64 {
            let (a, b) = (w[i - 15], w[i - 2]);
            let s0 = a.rotate_right(7) ^ a.rotate_right(18) ^ (a >> 3);
            let s1 = b.rotate_right(17) ^ b.rotate_right(19) ^ (b >> 10);
            w.push(
                w[i - 16]
                    .wrapping_add(s0)
                    .wrapping_add(w[i - 7])
                    .wrapping_add(s1),
            );
        }
        let mut v = state.clone();
        for i in 0..64 {
            let (a, e) = (v[0], v[4]);
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & v[5]) ^ (!e & v[6]);
            let t1 = v[7]
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(k[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let t2 = s0.wrapping_add((a & v[1]) ^ (a & v[2]) ^ (v[1] & v[2]));
            v.rotate_right(1);
            v[0] = t1.wrapping_add(t2);
            v[4] = v[4].wrapping_add(t1);
        }
        for i in 0..8 {
            state[i] = state[i].wrapping_add(v[i]);
        }
    }
    state.iter().map(|word| format!("{word:08x}")).collect()
}

/// Hai vectơ của FIPS 180-4.
#[test]
fn sha256_known_vectors() {
    assert_eq!(
        sha256(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

/// G-B4 (6.1): SHA-256 của ảnh thuật toán `f64` (mã 8 bit, cả `T`, từng hàng) cho bảy σ × ba cặp màu của cổng `bl5`.
/// Đổi `blur_ref` mà đổi ảnh thì đỏ: PM duyệt ảnh mới (PNG ghi ra `target/`) rồi mới đổi số.
const GOLDEN: [[&str; 7]; 3] = [
    [
        "4f085779f402d0938e247e43ca679d567fd9ae77dfc8ebca68e0eac95ce41bab",
        "b2bfa346043d4ed72cce627c6613348a3d25044080bd76fc112b1de37703ce76",
        "2b51aae9431bc7d6fe8cfede984d9f8fab8240a6d1929f0a865b5446e940d605",
        "d7b717cedb689666fc212fd18f66dc9c3e9f058061944c509f2a2126d2795ea8",
        "5792cc4eac50006c2b56d1975982db99d226c18cd6a3fc5d837b45eeb728cbf9",
        "e3cf6118ec5342133fbd11bd873147cf817c44459d06b2c6fcfa5458025983fb",
        "faa9f99ab0b3d28f69aeaee8c41562f074a021fa4a079ffab58d5b70f9f9ac76",
    ],
    [
        "cd60052fba0520a224e934241e5938d0858101c7ceb9026c8dd39146c94b9e8a",
        "19bde1d99b557396196ee1004634b63d0ea4f4c1ff03547c78bf8fabcc574921",
        "24d21328c1bc27da17d266270e2842f4a8a8e9df39d227d4f101b17f52bc3789",
        "e2d6729f401a02c378cea84d3f7dfa1c3712be0915adc4365468262cae92d78d",
        "bf475009a6f54cf478eef922474bc8482cfc7fbd14b11ac01beafeed8a4e767e",
        "2573e0460513bdc2922122c0988bf56ed21c931a9602b50de5a22ab94ee9ffe1",
        "4280a5bf1eb5ef929b161a5513bc23e018f31b44a953b6d230f0da039ab23753",
    ],
    [
        "78123afd2ef9be062690f92a4be621687bbf7d5ca946d299638574e3bb2d1519",
        "52713081d813a563467fc5673e8ab45f347429098fb59f687335c98558274aa6",
        "9ddf19e19128127ec6cee1bba6d9643b2dbe59c672c92ce439cd53217b412069",
        "65cf8656faf4598def6b10982acafc8a5ba289113f1230a9ff7c0b45f47f8172",
        "531ed1eedd59bfe09c68ee68cbff213ce03e0097d165834a9273eca258d61716",
        "0163239471ffc310160ba2efb4fff963db6fac90ee22ae188e05cce3aaa433d9",
        "32e853fe4801131baad6c4717d4cfdce953083f189301fa90f7904831f8c7943",
    ],
];

/// Một cảnh golden CPU (G-B4): rect 64 × 64 màu `fill` trong lớp có chuỗi `chain`, ghép trên `bg`. Trả dòng báo khi sha256
/// của ảnh khác `pin`. Mọi giá trị trước làm tròn phải cách điểm hoà `x,5` ít nhất `1e-9` mã, nên `exp`/`powf` khác nhau
/// giữa các OS không đổi được ảnh (quyết định PM 2026-12-21, phương án (a)).
fn golden_scene(
    name: &str,
    fill: [u8; 3],
    bg: Code,
    chain: &[StepPx],
    pin: &str,
) -> Option<String> {
    let kd = IRect::new(-4096, -4096, 4096, 4096);
    let t = target(IRect::new(0, 0, 64, 64), kd, chain_insets(chain), [0, 0]).expect("T");
    let (w, h) = (t.width() as usize, t.height() as usize);
    let (x, y) = ((-t.x0) as usize, (-t.y0) as usize);
    let content = rect_image(w, h, [x, y, x + 64, y + 64], opaque(fill));
    let steps: Vec<_> = chain.iter().map(|s| (*s, s.full_level())).collect();
    let run = run(&Bounds::exact(content), None, &steps, Store::Exact).expect("mô hình");
    let image = composite(bg, &run.image, 1.0, Store::Exact).expect("ghép");
    let below = layer_ref::load(bg);
    for i in 0..w * h {
        for c in 0..4 {
            let layer = &run.image.lo;
            let v = layer[c].v[i] + (1.0 - layer[3].v[i]) * below[c];
            let pre = pre_code(v, c == 3);
            let gap = (pre - pre.floor() - 0.5).abs();
            assert!(gap >= 1e-9, "{name}: pixel {i} kênh {c} ở điểm hoà ({pre})");
        }
    }
    let bytes: Vec<u8> = image.lo.iter().flatten().copied().collect();
    let got = sha256(&bytes);
    // PNG để PM duyệt (Q-B5: không commit): khi ảnh đổi, hoặc khi đặt `MACON_BLUR_GOLDEN_PNG`.
    if got != pin || std::env::var_os("MACON_BLUR_GOLDEN_PNG").is_some() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/blur-golden");
        let path = std::path::Path::new(dir).join(format!("{}.png", name.replace('/', "-")));
        crate::graphics::golden_cpu::write_png(&path, w as u32, h as u32, &bytes);
    }
    (got != pin).then(|| format!("GOLDEN {name} T {w} x {h}: {got}"))
}

/// Mã của nền xám `v` (tuyến tính 0 hoặc 1).
fn golden_bg(v: f64) -> Code {
    let c = (v * 255.0).round() as u8;
    [c, c, c, 255]
}

/// G-B4: ảnh golden CPU của `Blur` không đổi.
#[test]
fn blur_golden_scenes_pinned() {
    let mut wrong = Vec::new();
    for (&(name, fg, bg), pins) in pairs(&PAIRS, &GOLDEN) {
        for (&sigma, &pin) in pairs(&[1.0, 4.0, 8.0, 12.0, 24.0, 48.0, 128.0], pins) {
            let name = format!("{name}_sigma{sigma}");
            let chain = [StepPx::Blur { sigma }];
            wrong.extend(golden_scene(&name, fg, golden_bg(bg), &chain, pin));
        }
    }
    assert!(wrong.is_empty(), "ảnh golden đổi:\n{}", wrong.join("\n"));
}

/// Màu nội dung của các cảnh golden có bóng (`offscreen::layer_tests::effect_tests::shadow_tests` dùng cùng màu).
const SHADOW_FILL: [u8; 3] = [40, 80, 200];

/// G-B4 của bl6: bóng sắc và ba bậc × ba cặp (màu bóng, nền), offset lẻ; cuối cùng là chuỗi bốn bước trên nền trắng.
const SHADOW_GOLDEN: [[&str; 4]; 3] = [
    [
        "3746077cdf648745640aee63f0d8f32cb95ea1226249be7468085928ae588f1c",
        "25f495e363d00a60b5e4c9c961c0e3b303267af7a4c6e3daf87e4fe525f8d166",
        "7f395c5ba68f41c8bd36f58e1751e4fed26d9b61817d772ee30f3b14e9b9ad02",
        "9480a21ed220030bb97fd276020dce4355719d19f9f5e3aa9cc2369f848d1c8a",
    ],
    [
        "4a63fa71286a9da1052d1afa3e9d7868397a6c3a2f68cc89075b56fd5ab2e4b6",
        "e7fd8bbe190df06e5e357b7b403577407cbba534609730018c070de2e5f64c16",
        "027e7bff58f0d9318a814b9a183b66424cc03d69c8d783e960e173af6bb1ddcb",
        "ea6f2cbc62562b4e8a1e87f33e3356914068b67cd050146e938236a23b127eca",
    ],
    [
        "4046028c4a26bc6518314a8bbf2021ca2809829a5f9b8d26fd22eb272b86e514",
        "33b56902f4b24b5c154a741d73f74198068c5673d58ed7dc09ddd62d1c198f3c",
        "ca3b41264b5f8e7ce8dccb334d20125cd57ea543e596dfddd6f5d5d3a736458c",
        "f75cf42079cba80f3810480b2867014ac59ff3c817953bd387de1022d9a064ba",
    ],
];
const CHAIN_GOLDEN: &str = "c77a297a637a0f69323a83be301b3c4606ab8bcd55b6133bae5fc681a0039b4f";

/// G-B4: ảnh golden CPU của `DropShadow` không đổi.
#[test]
fn dropshadow_golden_scenes_pinned() {
    let shadow = |offset: [f64; 2], sigma: f64, color: Lin| StepPx::DropShadow {
        offset,
        sigma,
        color,
    };
    let mut wrong = Vec::new();
    for (&(name, shade, bg), pins) in pairs(&PAIRS, &SHADOW_GOLDEN) {
        for (&sigma, &pin) in pairs(&[0.0, 4.0, 12.0, 48.0], pins) {
            let name = format!("bóng_{name}_sigma{sigma}");
            let chain = [shadow([5.5, -3.25], sigma, opaque(shade))];
            wrong.extend(golden_scene(&name, SHADOW_FILL, golden_bg(bg), &chain, pin));
        }
    }
    let chain = [
        StepPx::Blur { sigma: 2.0 },
        shadow([3.0, 4.0], 5.0, opaque([0; 3])),
        StepPx::Blur { sigma: 12.0 },
        shadow([-6.5, 0.0], 0.0, layer_ref::scale(opaque(RED), 0.6)),
    ];
    wrong.extend(golden_scene(
        "chuỗi_bốn_bước_trắng",
        SHADOW_FILL,
        WHITE,
        &chain,
        CHAIN_GOLDEN,
    ));
    assert!(wrong.is_empty(), "ảnh golden đổi:\n{}", wrong.join("\n"));
}

/// Điều kiện (3) của G-B2 (issue #325): mô hình adapter chưa có sai số đọc nền, nên `composite` chỉ nhận nền mã 0/255.
#[test]
fn adapter_composite_takes_exact_backgrounds_only() {
    let layer = Bounds::exact(rect_image(8, 8, [2, 2, 6, 6], opaque([220, 40, 40])));
    for errors in [AdapterErrors::LLVMPIPE, AdapterErrors::WARP] {
        let (adapter, exact_reads) = (errors.model(), Store::Quantize { eps: errors.store });
        for bg in [[0, 0, 0, 255], [255; 4], [0, 255, 0, 255]] {
            assert!(composite(bg, &layer, 1.0, adapter).is_ok(), "{bg:?}");
        }
        // Mỗi mã ở từng kênh riêng, hai kênh kia hợp lệ.
        for code in [1, 30, 96, 254] {
            for channel in 0..3 {
                let mut bg = [0, 255, 0, 255];
                bg[channel] = code;
                assert_eq!(
                    composite(bg, &layer, 1.0, adapter).err(),
                    Some(RefError::InvalidInput),
                    "{bg:?}"
                );
                assert!(composite(bg, &layer, 1.0, exact_reads).is_ok(), "{bg:?}");
            }
        }
    }
}

/// Lần ghép cuối dùng `ε_q` có trộn, các pass dùng `ε_q` không trộn: đổi một hằng chỉ đổi đúng chỗ của nó.
#[test]
fn adapter_composite_uses_the_blend_error() {
    let store = |eps, blend| Store::Adapter {
        eps,
        load: 0.0,
        blend,
    };
    // Trước làm tròn là mã 100,3: `ε_q` 0,25 cho cả 100 lẫn 101, `ε_q` 0 chỉ cho 100.
    let v = layer_ref::decode(100.3 / 255.0);
    let layer = Bounds::exact(filled(8, 8, [v, v, v, 1.0]));
    let ends = |store| {
        let image = composite([0, 0, 0, 255], &layer, 1.0, store).expect("ghép");
        (image.lo[0][0], image.hi[0][0])
    };
    assert_eq!(ends(store(0.5, 0.0)), (100, 100));
    assert_eq!(ends(store(0.0, 0.25)), (100, 101));
    // Pass mờ của ảnh phẳng: chỉ `eps` tới được đây.
    let content = Bounds::exact(filled(8, 8, [v, v, v, 1.0]));
    let steps = [(StepPx::Blur { sigma: 1.0 }, 1)];
    let image = |store| run(&content, None, &steps, store).expect("mô hình").image;
    assert_eq!(image(store(0.1, 0.0)), image(store(0.1, 0.5)));
    assert_ne!(image(store(0.0, 0.1)), image(store(0.5, 0.1)));
}

/// Khoảng của mô hình adapter phủ khoảng cùng `ε_q` đọc chính xác, và rộng hơn thật.
#[test]
fn adapter_interval_contains_exact_reads() {
    let content = Bounds::exact(rect_image(48, 48, [16, 16, 32, 32], opaque([220, 40, 40])));
    let steps = [(StepPx::Blur { sigma: 3.0 }, 1)];
    let image = |store| run(&content, None, &steps, store).expect("mô hình").image;
    let errors = AdapterErrors::LLVMPIPE;
    let exact = image(Store::Quantize { eps: errors.store });
    let adapter = image(errors.model());
    let mut wider = 0;
    for c in 0..4 {
        for i in 0..48 * 48 {
            let (e, a) = (
                (exact.lo[c].v[i], exact.hi[c].v[i]),
                (adapter.lo[c].v[i], adapter.hi[c].v[i]),
            );
            assert!(a.0 <= e.0 && e.1 <= a.1, "kênh {c} texel {i}: {a:?} {e:?}");
            wider += usize::from(a.0 < e.0 || e.1 < a.1);
        }
    }
    assert!(wider > 0, "sai số đọc không có tác dụng");
}
