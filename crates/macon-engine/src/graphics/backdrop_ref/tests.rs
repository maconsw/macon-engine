//! Test của tham chiếu backdrop (WP-BACKDROP bk1): ca tính tay X19 (a) và A.4, bất biến X19 (b), hàm đọc gốc, cổng
//! G-K1 (thuật toán so lý tưởng), khoảng 8 bit chứa thuật toán, dấu của ảnh (G-K4) và số đo bề rộng khoảng.

use super::*;

/// SplitMix64.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1_u64 << 53) as f64
    }

    /// Màu premultiplied; alpha 0, 1 hay ở giữa.
    fn color(&mut self) -> Lin {
        let a = match self.next() % 4 {
            0 => 0.0,
            1 => 1.0,
            _ => self.unit(),
        };
        [a * self.unit(), a * self.unit(), a * self.unit(), a]
    }
}

fn near(got: Lin, want: Lin, tol: f64, what: &str) {
    for c in 0..4 {
        assert!(
            (got[c] - want[c]).abs() <= tol,
            "{what}: {got:?}, cần {want:?}"
        );
    }
}

const NONE: Lin = [0.0; 4];

/// X19 (a): bốn ca tính tay của công thức ghép.
#[test]
fn backdrop_ref_x19_hand_cases() {
    let black = [0.0, 0.0, 0.0, 0.5];
    let red = [0.25, 0.0, 0.0, 0.5];
    let gray = |v: f64, a: f64| [v, v, v, a];
    for (case, b, n, m, o, c, want) in [
        ("1", black, black, 1.0, 1.0, NONE, black),
        ("2, o 1", red, red, 1.0, 1.0, NONE, red),
        ("2, o 0,5", red, red, 1.0, 0.5, NONE, red),
        (
            "3",
            gray(0.2, 0.4),
            gray(0.1, 0.2),
            0.5,
            0.5,
            [0.3, 0.0, 0.0, 0.5],
            [0.2875, 0.1375, 0.1375, 0.525],
        ),
        (
            "4",
            gray(0.5, 1.0),
            gray(0.2, 1.0),
            1.0,
            0.5,
            NONE,
            gray(0.35, 1.0),
        ),
    ] {
        near(layer_ref::compose(b, n, m, o, c), want, 1e-12, case);
    }
}

/// X19 (b): bộ lọc đồng nhất không đổi nền; nội dung ghép src-over; `N` đục rút gọn về src-over.
#[test]
fn backdrop_ref_x19_invariants() {
    let mut rng = Rng(19);
    for n in 0..20_000 {
        let (b, c) = (rng.color(), rng.color());
        let (m, o) = (rng.unit(), rng.unit());
        let same = Tone::IDENTITY.apply(b);
        near(same, b, 1e-12, "lọc đồng nhất");
        near(
            layer_ref::compose(b, same, m, o, NONE),
            b,
            1e-12,
            &format!("ca {n}: không nội dung"),
        );
        near(
            layer_ref::compose(b, same, m, o, c),
            layer_ref::over(layer_ref::scale(c, o), b),
            1e-12,
            &format!("ca {n}: có nội dung"),
        );
        let solid = [rng.unit(), rng.unit(), rng.unit(), 1.0];
        let own = layer_ref::over(c, layer_ref::scale(solid, m));
        near(
            layer_ref::compose(b, solid, m, o, c),
            layer_ref::over(layer_ref::scale(own, o), b),
            1e-12,
            &format!("ca {n}: nền đục"),
        );
    }
}

/// `read_P` (3.3) ở gốc `R` và gốc lớp, trong và ngoài `T_P`, ngoài `G_P`.
#[test]
fn backdrop_ref_read_rule_cases() {
    let dst = IRect::new(0, 0, 100, 80);
    for (q, want) in [
        ([0, 0], [0, 0]),
        ([99, 79], [99, 79]),
        ([-7, 40], [0, 40]),
        ([120, 95], [99, 79]),
    ] {
        assert_eq!(read_rule(q, &dst, &dst), Some(want), "R {q:?}");
    }
    let (region, target) = (IRect::new(10, 10, 100, 80), IRect::new(10, 30, 60, 70));
    for (q, want) in [
        ([10, 30], Some([0, 0])),
        ([59, 69], Some([49, 39])),
        // Trong `G_P`, ngoài `T_P`.
        ([60, 40], None),
        ([30, 29], None),
        // Kẹp về mép trái của `G_P`, trùng mép của `T_P`.
        ([-40, 50], Some([0, 20])),
        // Kẹp về mép phải của `G_P`, ngoài `T_P`.
        ([400, 50], None),
    ] {
        assert_eq!(read_rule(q, &region, &target), want, "lớp {q:?}");
    }
}

/// A.4: lọc màu và công thức ghép với `N` thật.
#[test]
fn backdrop_ref_filter_hand_cases() {
    let sat = Tone {
        saturation: 1.8,
        ..Tone::IDENTITY
    };
    let frosted = Tone {
        tint: [0.12; 4],
        ..sat
    };
    let n1 = frosted.apply([0.5, 0.25, 0.125, 1.0]);
    near(n1, [0.704_936, 0.308_936, 0.12, 1.0], 1e-9, "ca 1");
    let n2 = sat.apply([0.1, 0.05, 0.025, 0.2]);
    near(n2, [0.132_94, 0.042_94, 0.0, 0.2], 1e-9, "ca 2");
    let bright = Tone {
        brightness: 2.0,
        ..Tone::IDENTITY
    };
    near(bright.apply([0.4, 0.4, 0.4, 0.5]), [0.5; 4], 1e-9, "ca 3");
    let (b, c) = ([0.2, 0.2, 0.2, 0.4], [0.3, 0.0, 0.0, 0.5]);
    near(
        layer_ref::compose(b, n1, 0.5, 0.5, c),
        [0.363_117, 0.163_617, 0.14, 0.625],
        1e-9,
        "ca 4",
    );
    near(
        layer_ref::compose(b, n2, 0.5, 0.5, c),
        [0.291_617_5, 0.130_367_5, 0.125, 0.525],
        1e-9,
        "ca 5",
    );
}

/// Khoảng của lọc màu chứa giá trị tại mọi điểm trong khoảng đầu vào, kể cả hệ số âm và alpha 0.
#[test]
fn backdrop_ref_tone_interval_contains_points() {
    let mut rng = Rng(66);
    for n in 0..20_000 {
        let (p, q) = (rng.color(), rng.color());
        let lo = [0, 1, 2, 3].map(|c| p[c].min(q[c]));
        let hi = [0, 1, 2, 3].map(|c| p[c].max(q[c]));
        let tone = Tone {
            saturation: 4.0 * rng.unit(),
            brightness: 4.0 * rng.unit(),
            tint: rng.color(),
        };
        let (least, most) = tone.apply_interval(lo, hi);
        let inner = [0, 1, 2, 3].map(|c| lo[c] + rng.unit() * (hi[c] - lo[c]));
        for v in [lo, hi, p, q, inner] {
            let v = tone.apply(v);
            for c in 0..4 {
                assert!(
                    least[c] - 1e-12 <= v[c] && v[c] <= most[c] + 1e-12,
                    "ca {n}: {v:?} ngoài {least:?}..{most:?}"
                );
            }
        }
    }
}

/// Khoảng của kính đủ (hạt, viền) chứa `backdrop_term` tại mọi điểm trong khoảng đầu vào; khoảng một điểm không nở;
/// hạt và viền bằng 0 cho đúng khoảng của lọc màu.
#[test]
fn glass_ref_interval_contains_points() {
    let mut rng = Rng(67);
    for n in 0..20_000 {
        let (p, q) = (rng.color(), rng.color());
        let lo = [0, 1, 2, 3].map(|c| p[c].min(q[c]));
        let hi = [0, 1, 2, 3].map(|c| p[c].max(q[c]));
        let mut glass = Glass {
            saturation: 4.0 * rng.unit(),
            brightness: 4.0 * rng.unit(),
            tint: rng.color(),
            noise: rng.unit(),
            highlight: rng.unit(),
        };
        let d_px = 4.0 * rng.unit() - 1.0;
        let at = [n % 97 - 40, n / 97];
        let inner = [0, 1, 2, 3].map(|c| lo[c] + rng.unit() * (hi[c] - lo[c]));
        let (least, most) = glass_interval(lo, hi, &glass, d_px, 2.0, at);
        for v in [lo, hi, p, q, inner] {
            let v = glass_ref::backdrop_term(v, &glass, d_px, 2.0, at);
            for c in 0..4 {
                assert!(
                    least[c] - 1e-12 <= v[c] && v[c] <= most[c] + 1e-12,
                    "ca {n}: {v:?} ngoài {least:?}..{most:?}"
                );
            }
        }
        let want = glass_ref::backdrop_term(p, &glass, d_px, 2.0, at);
        let (least, most) = glass_interval(p, p, &glass, d_px, 2.0, at);
        near(least, want, 1e-12, "cận dưới một điểm");
        near(most, want, 1e-12, "cận trên một điểm");

        (glass.noise, glass.highlight) = (0.0, 0.0);
        let tone = Tone {
            saturation: glass.saturation,
            brightness: glass.brightness,
            tint: glass.tint,
        };
        assert_eq!(
            glass_interval(lo, hi, &glass, d_px, 2.0, at),
            tone.apply_interval(lo, hi)
        );
    }
}

// ---------------------------------------------------------------- cảnh của cổng (6.1)

struct Scene {
    name: &'static str,
    root: Root,
    /// `Ŝ` và hình (px); bán kính 8.
    shape: IRect,
}

impl Scene {
    fn rounded(&self) -> RoundedBox {
        let s = &self.shape;
        RoundedBox {
            x0: s.x0 as f64,
            y0: s.y0 as f64,
            x1: s.x1 as f64,
            y1: s.y1 as f64,
            radius: 8.0,
        }
    }
}

fn root(region: IRect, target: IRect, at: impl Fn(i64, i64) -> Code) -> Root {
    let codes = (target.y0..target.y1)
        .flat_map(|y| (target.x0..target.x1).map(move |x| (x, y)))
        .map(|(x, y)| at(x, y))
        .collect();
    Root {
        region,
        target,
        codes,
    }
}

/// Sáu cảnh (a)–(f) của 6.1, đích 128 × 96.
fn scenes() -> Vec<Scene> {
    let dst = IRect::new(0, 0, 128, 96);
    let checker = |x: i64, y: i64| {
        if (x.div_euclid(16) + y.div_euclid(16)) % 2 == 0 {
            [0, 0, 0, 255]
        } else {
            [255; 4]
        }
    };
    let middle = IRect::new(40, 28, 88, 68);
    vec![
        Scene {
            name: "a: bàn cờ",
            root: root(dst, dst, checker),
            shape: middle,
        },
        Scene {
            name: "b: gradient tối",
            root: root(dst, dst, |x, y| {
                [(x / 6) as u8, (y / 6) as u8, ((x + y) / 9) as u8, 255]
            }),
            shape: middle,
        },
        Scene {
            name: "c: sát mép đích",
            root: root(dst, dst, |x, y| {
                let [r, _, _, a] = checker(x, y);
                [r, (2 * x) as u8, 96, a]
            }),
            shape: IRect::new(96, 60, 128, 96),
        },
        Scene {
            name: "d: nền trong suốt một phần",
            root: root(dst, dst, |x, _| {
                if x < 60 {
                    [0, 0, 0, 128]
                } else if x < 80 {
                    [0; 4]
                } else {
                    [200, 60, 20, 255]
                }
            }),
            shape: middle,
        },
        Scene {
            name: "e: gốc lớp có nội dung lệch",
            root: root(
                IRect::new(8, 4, 120, 92),
                IRect::new(24, 20, 72, 60),
                |x, _| [250, (3 * (x - 24)) as u8, 40, 255],
            ),
            shape: middle,
        },
        Scene {
            name: "f: dải hẹp",
            root: root(dst, dst, |x, y| {
                [(160 + x / 8) as u8, (176 + y / 8) as u8, 192, 255]
            }),
            shape: middle,
        },
    ]
}

const SIGMAS: [f64; 5] = [4.0, 12.0, 24.0, 48.0, 128.0];

fn codes(img: &Rgba) -> impl Iterator<Item = u8> {
    (0..4).flat_map(move |c| {
        img[c]
            .v
            .iter()
            .map(move |&v| layer_ref::round_exact(to_code(v, c)))
    })
}

/// G-K1: nền mờ của thuật toán so lý tưởng, mã sRGB, ở bậc đầy đủ `d_sigma(σ)`: `d = 1` lệch tối đa 3; `d > 1` tối đa 8
/// và trung bình tối đa 1. Các nấc hạ thô hơn bậc đầy đủ chỉ in số, không chặn.
#[test]
fn backdrop_algorithm_meets_q4() {
    for scene in scenes() {
        for sigma in SIGMAS {
            let ideal: Vec<u8> = codes(&ideal_blurred(&scene.root, &scene.shape, sigma)).collect();
            let full = blur_ref::d_sigma(sigma);
            for d in [1, 2, 4, 8].into_iter().filter(|d| *d >= full) {
                let got = blurred(&scene.root, &scene.shape, sigma, d, Precision::Exact).lo;
                let (mut most, mut sum, mut count) = (0, 0_u64, 0_u64);
                for (n, g) in codes(&got).enumerate() {
                    let diff = g.abs_diff(ideal[n]);
                    most = most.max(diff);
                    sum += u64::from(diff);
                    count += 1;
                }
                assert_eq!(count as usize, ideal.len());
                let mean = sum as f64 / count as f64;
                println!(
                    "MEASURED G-K1 {}, σ {sigma}, d {d}: max {most}, trung bình {mean:.3}",
                    scene.name
                );
                if d == full {
                    let ok = if d == 1 {
                        most <= 3
                    } else {
                        most <= 8 && mean <= 1.0
                    };
                    assert!(ok, "{}, σ {sigma}, d {d}: {most}, {mean}", scene.name);
                }
            }
        }
    }
}

/// Phần mờ khớp `Blur` trên lớp của `blur_ref` (cài đặt kia) khi không có pixel nào bị kẹp.
#[test]
fn backdrop_ref_blur_matches_layer_blur() {
    let dst = IRect::new(0, 0, 256, 256);
    let shape = IRect::new(112, 116, 141, 140);
    let source = root(dst, dst, |x, y| {
        [(x * 7 % 256) as u8, (y * 5 % 256) as u8, 30, 200]
    });
    for (sigma, d) in [(4.0, 1), (4.0, 2), (12.0, 2), (12.0, 8), (20.0, 4)] {
        let a = capture(&shape, sigma);
        assert!(a.x0 >= 0 && a.y0 >= 0 && a.x1 <= 256 && a.y1 <= 256);
        let layer = blur_ref::run(
            &Bounds::exact(read_image(&source, &a, 0.0)),
            None,
            &[(StepPx::Blur { sigma }, d)],
            blur_ref::Store::Exact,
        )
        .expect("miền")
        .image
        .lo;
        let own = blurred(&source, &shape, sigma, d, Precision::Exact).lo;
        for c in 0..4 {
            for y in shape.y0..shape.y1 {
                for x in shape.x0..shape.x1 {
                    let got = own[c].at((x - shape.x0) as usize, (y - shape.y0) as usize);
                    let want = layer[c].at((x - a.x0) as usize, (y - a.y0) as usize);
                    assert!((got - want).abs() < 1e-12, "σ {sigma}, d {d}: {got} {want}");
                }
            }
        }
    }
}

/// I-K4, I-K5 ở mô hình: nền mờ tại một pixel không đổi khi hộp ghép trượt trong cùng ô lưới, bị cắt hay nằm chỗ khác.
#[test]
fn backdrop_ref_pixel_independent_of_panel() {
    let scene = &scenes()[2];
    let whole = IRect::new(30, 20, 90, 70);
    for (sigma, d) in [(4.0, 1), (12.0, 2), (24.0, 4), (24.0, 8)] {
        let full = blurred(&scene.root, &whole, sigma, d, Precision::Exact).lo;
        for part in [
            IRect::new(31, 20, 91, 70),
            IRect::new(47, 33, 60, 51),
            IRect::new(36, 25, 96, 75),
        ] {
            let got = blurred(&scene.root, &part, sigma, d, Precision::Exact).lo;
            let both = part.intersect(&whole).expect("giao");
            for y in both.y0..both.y1 {
                for x in both.x0..both.x1 {
                    let at =
                        |img: &Rgba, b: &IRect| img[0].at((x - b.x0) as usize, (y - b.y0) as usize);
                    assert!(
                        (at(&got, &part) - at(&full, &whole)).abs() < 1e-12,
                        "σ {sigma}, d {d}, {part:?}"
                    );
                }
            }
        }
    }
}

/// Bốn lọc màu của 6.1.
fn tones() -> [Tone; 4] {
    let make = |saturation, brightness, tint| Tone {
        saturation,
        brightness,
        tint,
    };
    [
        Tone::IDENTITY,
        make(1.8, 1.0, NONE),
        make(1.0, 0.6, [0.12; 4]),
        make(1.8, 0.6, [0.12; 4]),
    ]
}

/// Chấm nội dung nửa trong suốt ở một góc hộp ghép.
fn dot(shape: IRect) -> impl Fn([i64; 2]) -> (Lin, Lin) {
    move |[x, y]| {
        let c = if x < shape.x0 + 12 && y < shape.y0 + 20 {
            [0.3, 0.05, 0.0, 0.5]
        } else {
            NONE
        };
        (c, c)
    }
}

/// Với `ε = 0,5` mọi lần ghi kẹp giá trị thật, nên khoảng phải chứa mã của thuật toán `f64`.
#[test]
fn backdrop_ref_interval_contains_algorithm_when_eps_large() {
    let wide = Precision::Interval {
        eps: 0.5,
        delta: 0.0,
    };
    for scene in scenes() {
        let content = dot(scene.shape);
        for sigma in [0.0, 4.0, 12.0, 24.0, 128.0] {
            let d = blur_ref::d_sigma(sigma);
            let blur = |precision| blurred(&scene.root, &scene.shape, sigma, d, precision);
            let (exact, loose) = (blur(Precision::Exact), blur(wide));
            // Bốn lọc màu, rồi kính đủ hạt và viền.
            let [.., last] = tones();
            let full = Glass {
                noise: 0.3,
                highlight: 0.35,
                ..last.glass()
            };
            let glasses = tones().map(|tone| tone.glass()).into_iter().chain([full]);
            for (t, glass) in glasses.enumerate() {
                let pane = Pane {
                    shape: scene.rounded(),
                    opacity: 0.75,
                    glass,
                    scale: 2.0,
                    content: &content,
                };
                let run = |n0: &Bounds, precision| {
                    composite(&scene.root, &pane, &scene.shape, n0, precision)
                };
                let (point, outer) = (run(&exact, Precision::Exact), run(&loose, wide));
                assert_eq!(point.len(), outer.len());
                for n in 0..point.len() {
                    for c in 0..4 {
                        let (lo, hi) = (outer[n].0[c], outer[n].1[c]);
                        let v = point[n].0[c];
                        assert!(
                            lo <= v && v <= hi,
                            "{}, σ {sigma}, lọc {t}, pixel {n}, kênh {c}: {v} ngoài {lo}..{hi}",
                            scene.name
                        );
                    }
                }
            }
        }
    }
}

/// Bề rộng khoảng của một cảnh ở bậc đầy đủ.
#[derive(Debug, PartialEq)]
struct Width {
    /// Rộng nhất (mã), và ca đầu tiên đạt số đó.
    most: u8,
    sigma: f64,
    tone: usize,
    /// Số pixel-kênh rộng hơn [`INTERVAL_LIMIT`], cộng mọi ca.
    over: usize,
}

fn interval_width(scene: &Scene, sigmas: &[f64], precision: Precision) -> Width {
    let content = dot(scene.shape);
    let mut width = Width {
        most: 0,
        sigma: 0.0,
        tone: 0,
        over: 0,
    };
    for &sigma in sigmas {
        let d = blur_ref::d_sigma(sigma);
        let n0 = blurred(&scene.root, &scene.shape, sigma, d, precision);
        for (t, tone) in tones().into_iter().enumerate() {
            let pane = Pane {
                shape: scene.rounded(),
                opacity: 0.75,
                glass: tone.glass(),
                scale: 1.0,
                content: &content,
            };
            for (lo, hi) in composite(&scene.root, &pane, &scene.shape, &n0, precision) {
                for c in 0..4 {
                    let w = hi[c] - lo[c];
                    width.over += usize::from(w > INTERVAL_LIMIT);
                    if w > width.most {
                        (width.most, width.sigma, width.tone) = (w, sigma, t);
                    }
                }
            }
        }
    }
    width
}

/// Bề rộng khoảng của sáu cảnh ở cặp của llvmpipe bằng đúng cột llvmpipe của bảng ở 6.1, do mô hình Python
/// `changes/WP-BACKDROP-model/model.py` tính riêng.
#[test]
fn backdrop_ref_interval_widths_match_the_python_model() {
    assert_widths(
        SrgbErrors::LLVMPIPE,
        [
            ("a", (10, 24.0, 1, 0)),
            ("b", (12, 12.0, 1, 0)),
            ("c", (53, 12.0, 1, 54)),
            ("d", (12, 4.0, 1, 0)),
            ("e", (19, 12.0, 1, 0)),
            ("f", (12, 12.0, 1, 0)),
        ],
    );
}

/// Như test trên, ở cặp của WARP.
#[test]
fn backdrop_ref_interval_widths_on_warp_match_the_python_model() {
    assert_widths(
        SrgbErrors::WARP,
        [
            ("a", (6, 4.0, 1, 0)),
            ("b", (5, 48.0, 1, 0)),
            ("c", (29, 12.0, 1, 1)),
            ("d", (13, 4.0, 1, 0)),
            ("e", (20, 4.0, 0, 0)),
            ("f", (3, 4.0, 1, 0)),
        ],
    );
}

/// Một hàng của bảng 6.1: chữ đầu tên cảnh, rồi rộng nhất, σ và lọc của ca đó, số pixel-kênh vượt ngưỡng.
type WidthRow = (&'static str, (u8, f64, usize, usize));

fn assert_widths(errors: SrgbErrors, want: [WidthRow; 6]) {
    let scenes = scenes();
    // Mỗi cảnh một luồng: bản test không tối ưu chạy lần lượt thì lâu.
    let got: Vec<_> = std::thread::scope(|scope| {
        let runs: Vec<_> = scenes
            .iter()
            .map(|scene| {
                let sigmas = &[0.0, 4.0, 12.0, 24.0, 48.0, 128.0];
                scope.spawn(move || interval_width(scene, sigmas, errors.precision()))
            })
            .collect();
        let widths = runs.into_iter().map(|run| run.join().expect("luồng"));
        scenes
            .iter()
            .zip(widths)
            .map(|(scene, w)| (&scene.name[..1], (w.most, w.sigma, w.tone, w.over)))
            .collect()
    });
    println!("MEASURED bề rộng khoảng ở {errors:?}: {got:?}");
    assert_eq!(got, want);
}

/// Giải mã chính xác và `ε_q = 0,4` vẫn cho hai số đã báo trước khi đo (khoá `interval_exact_decode_c` của mô hình Python).
#[test]
fn backdrop_ref_scene_c_width_before_the_measurement() {
    let before = Precision::Interval {
        eps: layer_ref::EPS_Q,
        delta: 0.0,
    };
    let width = |sigma| interval_width(&scenes()[2], &[sigma], before).most;
    assert_eq!([width(4.0), width(12.0)], [23, 30]);
}

/// Ngưỡng 24 mã **không đạt** ở cảnh (c) trên cả hai adapter đã đo (năm cảnh kia đạt: cột cuối của hai test bề rộng). Vì vậy bk6 không được dùng khoảng cộng
/// dồn làm cổng cho cảnh (c): bước đó đọc lại target sau từng pass và so từng pass với đầu vào GPU thật, vẫn ngưỡng 24
/// (11.3, #384). Test này đỏ khi cảnh (c) thôi vượt ngưỡng; lúc đó xem lại quyết định, đừng nới [`INTERVAL_LIMIT`].
#[test]
fn backdrop_ref_scene_c_exceeds_the_interval_limit() {
    assert_eq!(INTERVAL_LIMIT, 24);
    let scene = &scenes()[2];
    assert_eq!(scene.name, "c: sát mép đích");
    for errors in [SrgbErrors::LLVMPIPE, SrgbErrors::WARP] {
        let width = interval_width(scene, &[12.0], errors.precision());
        assert!(width.most > INTERVAL_LIMIT, "{errors:?}: {width:?}");
    }
}

/// G-K4: dấu của ảnh thuật toán. Dấu là FNV-1a 64 bit (repo không có hàm băm sha256 và không thêm phụ thuộc cho test);
/// lệch dấu nghĩa là tham chiếu đã đổi ảnh, phải xem lại ảnh rồi mới sửa số.
#[test]
fn backdrop_cpu_images_pinned() {
    let pins: [(&str, u64); 6] = [
        ("a", 0xa2f5_ff92_7431_33e5),
        ("b", 0xf2d9_c3c7_63f2_f00d),
        ("c", 0xbd9c_dea6_7133_665e),
        ("d", 0xb7d2_d4bc_1e99_c076),
        ("e", 0x16b6_ddac_e302_e00a),
        ("f", 0x6ac3_38b0_496c_6eab),
    ];
    let mut got = Vec::new();
    for scene in scenes() {
        let content = dot(scene.shape);
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for sigma in [0.0, 4.0, 24.0, 128.0] {
            let d = blur_ref::d_sigma(sigma);
            let n0 = blurred(&scene.root, &scene.shape, sigma, d, Precision::Exact);
            for tone in tones() {
                for y in scene.shape.y0..scene.shape.y1 {
                    for x in scene.shape.x0..scene.shape.x1 {
                        let at = |c: usize| {
                            n0.lo[c]
                                .at((x - scene.shape.x0) as usize, (y - scene.shape.y0) as usize)
                        };
                        let v = layer_ref::compose(
                            layer_ref::load(scene.root.code([x, y])),
                            tone.apply([at(0), at(1), at(2), at(3)]),
                            scene.rounded().mask([x as f64 + 0.5, y as f64 + 0.5]),
                            0.75,
                            content([x, y]).0,
                        );
                        for (c, v) in v.into_iter().enumerate() {
                            // Đẩy khỏi điểm hoà để sai khác ULP giữa các thư viện toán không đổi mã.
                            let code = layer_ref::round_exact(to_code(v, c) + 1e-7);
                            hash = (hash ^ u64::from(code)).wrapping_mul(0x0100_0000_01b3);
                        }
                    }
                }
            }
        }
        got.push((&scene.name[..1], hash));
    }
    println!("MEASURED dấu ảnh {got:#x?}");
    assert_eq!(got, pins);
}
