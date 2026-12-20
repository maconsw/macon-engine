//! Test của tham chiếu CPU lớp (`super`, WP-LAYER b1, `changes/WP-LAYER.md` mục 5 hàng b1, 6.1, 6.2): ca tính tay
//! của kế hoạch (A.1, A.3, A.4, A.9, A.10) và ADR 0019 X19 (a), ba phản ví dụ lịch sử (`ε_q = EPS_Q_HIST`), tham số
//! `ε_q`, số đo ĐO-L3 (chỉ in), G-L3 trên 34 loại pixel và toàn bộ ảnh golden, X19 (b) phần không `Backdrop`,
//! X21 (a) trên hàm mặt nạ, hệ số lùi áp một lần, tập đầu vào so với quét dày (hộp mã: bằng nhau; đoạn `M` ở lần ghi
//! trung gian: khoảng bao chứa quét dày), golden CPU `layer_*` (so từng byte với ảnh đã lưu).
//! Chạy `cargo test -p macon-engine --lib layer_ref -- --nocapture` để thấy số đo.

use super::*;
use crate::graphics::golden_cpu;

/// Sai số cho phép khi so hai dạng của một công thức `f64`.
const TOL: f64 = 1e-12;
const SEED: u64 = 0x5EED_1A7E_0B01;

/// splitmix64: tất định, không phụ thuộc crate ngoài.
struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// `[0, 1)`.
    fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1_u64 << 53) as f64
    }

    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }

    fn code(&mut self) -> u8 {
        self.below(256) as u8
    }

    /// Màu premultiplied ngẫu nhiên: alpha `[0, 1)`, kênh màu `u · alpha`.
    fn premultiplied(&mut self) -> Lin {
        let a = self.unit();
        [self.unit() * a, self.unit() * a, self.unit() * a, a]
    }

    /// Nền ngẫu nhiên như A.1: alpha ∈ {0; 0,5; 1; ngẫu nhiên}, màu `u · alpha`, lưu 8 bit.
    fn background(&mut self) -> Code {
        let ba = [0.0, 0.5, 1.0, self.unit()][self.below(4)];
        store_exact([self.unit() * ba, self.unit() * ba, self.unit() * ba, ba])
    }
}

fn close(a: Lin, b: Lin) -> bool {
    (0..4).all(|i| (a[i] - b[i]).abs() <= TOL)
}

/// Lớp có target với tập mặt nạ tuỳ ý.
fn masked(opacity: f64, mask: Mask, content: Vec<Node>) -> Node {
    Node::Layer(Layer {
        opacity,
        mode: Mode::Target(mask),
        content,
    })
}

/// Một lớp `o` có target, mặt nạ 1, nội dung là các lá `prims` (dạng `interval(prims, o, bg)` của A.1).
fn group(prims: &[Lin], o: f64) -> Vec<Node> {
    vec![Node::target(
        o,
        1.0,
        prims.iter().map(|&p| Node::leaf(p)).collect(),
    )]
}

/// Công thức ghép CŨ của ADR 0019 (trước sửa 6): `(o · (C' over (M · N))) over B`.
fn old_compose(b: Lin, n: Lin, m: f64, o: f64, c: Lin) -> Lin {
    over(scale(over(c, scale(n, m)), o), b)
}

// ---------------------------------------------------------------- ca tính tay

#[test]
fn layer_ref_matches_hand_cases() {
    let (red, blue, green) = (opaque(RED), opaque(BLUE), opaque(GREEN));

    // A.1 cảnh thiết kế (`o = 0,5`): nhóm (chồng, chỉ đỏ) bề rộng 0; "từng hình" (mỗi hình nhân 0,5, target `o = 1`)
    // có bề rộng 1 và khác nhóm tới 48 mã.
    let design = [
        (
            WHITE,
            [189, 191, 230, 255],
            [238, 189, 189, 255],
            [176, 143, 194, 255],
            [177, 144, 195, 255],
        ),
        (
            dark(),
            [67, 76, 157, 255],
            [171, 70, 70, 255],
            [126, 64, 153, 255],
            [127, 65, 154, 255],
        ),
        (
            TRANSPARENT,
            [19, 41, 146, 128],
            [161, 26, 26, 128],
            [119, 46, 147, 191],
            [120, 47, 148, 192],
        ),
    ];
    for (bg, overlap, red_only, each_lo, each_hi) in design {
        assert_eq!(
            interval(bg, &group(&[red, blue], 0.5), EPS_Q_HIST),
            Interval::point(overlap)
        );
        assert_eq!(
            interval(bg, &group(&[red], 0.5), EPS_Q_HIST),
            Interval::point(red_only)
        );
        let each = group(&[scale(red, 0.5), scale(blue, 0.5)], 1.0);
        assert_eq!(
            interval(bg, &each, EPS_Q_HIST),
            Interval {
                lo: each_lo,
                hi: each_hi
            },
            "từng hình trên {bg:?}"
        );
    }
    assert_eq!(dark(), [89, 89, 89, 255]);

    // A.1 ca tệ nhất của tìm kiếm ngẫu nhiên: bề rộng 5 ở kênh xanh lá.
    let worst = [
        [
            0.6816551796383106,
            0.25742680414462354,
            0.23986551817198917,
            0.9426557961912138,
        ],
        [
            0.014546364777303322,
            0.15100886791137047,
            0.09828109320222674,
            0.43565512739249945,
        ],
        [
            0.03220739633116801,
            0.020844134981465395,
            0.017991205799587448,
            0.035583961077848,
        ],
    ];
    let bg = store_exact([
        0.08055786650888036,
        0.7069235778071337,
        0.11410613320347533,
        0.83876692133745,
    ]);
    let iv = interval(bg, &group(&worst, 0.9982263886084194), EPS_Q_HIST);
    assert_eq!(
        iv,
        Interval {
            lo: [172, 153, 135, 253],
            hi: [174, 158, 138, 254]
        }
    );
    assert_eq!(iv.width(), 5);

    // A.3: một target đỏ ghép với hệ số 0,25 / 0,125 / 0,5 trên nền trong suốt.
    for (k, want) in [
        (0.25, [117, 16, 16, 64]),
        (0.125, [84, 9, 9, 32]),
        (0.5, [161, 26, 26, 128]),
    ] {
        assert_eq!(
            interval(TRANSPARENT, &group(&[red], k), EPS_Q_HIST),
            Interval::point(want)
        );
    }

    // A.4: lồng (lớp cha `op` chứa lá `pp` rồi lớp con `oc` chứa lá `cp`) trên trắng: bảng bề rộng 9 cặp opacity.
    let nested = |pp: &[Lin], cp: &[Lin], oc: f64, op: f64| {
        let mut content: Vec<Node> = pp.iter().map(|&p| Node::leaf(p)).collect();
        content.push(Node::target(
            oc,
            1.0,
            cp.iter().map(|&p| Node::leaf(p)).collect(),
        ));
        interval(WHITE, &[Node::target(op, 1.0, content)], EPS_Q_HIST)
    };
    let widths = [
        (0.25, 0.25, [0, 0, 1]),
        (0.25, 0.5, [0, 0, 1]),
        (0.25, 0.75, [0, 0, 0]),
        (0.5, 0.25, [0, 0, 0]),
        (0.5, 0.5, [0, 0, 1]),
        (0.5, 0.75, [0, 1, 1]),
        (0.75, 0.25, [0, 0, 1]),
        (0.75, 0.5, [0, 1, 1]),
        (0.75, 0.75, [0, 0, 0]),
    ];
    for (oc, op, want) in widths {
        let got = [
            nested(&[red], &[], oc, op).width(),
            nested(&[], &[blue], oc, op).width(),
            nested(&[red], &[blue], oc, op).width(),
        ];
        assert_eq!(got, want, "A.4 bề rộng oc = {oc}, op = {op}");
    }
    assert_eq!(
        nested(&[red], &[], 0.75, 0.75),
        Interval::point([229, 141, 141, 255])
    );
    assert_eq!(
        nested(&[], &[blue], 0.75, 0.75),
        Interval::point([178, 181, 226, 255])
    );
    assert_eq!(
        nested(&[red], &[blue], 0.75, 0.75),
        Interval::point([168, 144, 200, 255])
    );
    assert_eq!(
        nested(&[red], &[blue], 0.5, 0.5),
        Interval {
            lo: [215, 190, 211, 255],
            hi: [216, 190, 211, 255]
        }
    );

    // A.9: nội dung xanh lá đục ghép `o` lên ô trắng/đen.
    for (o, bg, want) in [
        (1.0, WHITE, [40, 160, 60, 255]),
        (1.0, BLACK, [40, 160, 60, 255]),
        (0.75, WHITE, [141, 190, 145, 255]),
        (0.75, BLACK, [34, 140, 52, 255]),
    ] {
        let nodes = group(&[green], o);
        assert_eq!(interval(bg, &nodes, EPS_Q_HIST), Interval::point(want));
        assert_eq!(ideal(bg, &nodes), want);
    }

    // ADR 0019 X19 (a): bốn ca số của công thức `0019:134` (kèm giá trị của công thức cũ, khác ở (1)–(3)).
    let zero = [0.0; 4];
    let b2 = [0.25, 0.0, 0.0, 0.5];
    let x19 = [
        (
            [0.0, 0.0, 0.0, 0.5],
            [0.0, 0.0, 0.0, 0.5],
            1.0,
            1.0,
            zero,
            [0.0, 0.0, 0.0, 0.5],
            [0.0, 0.0, 0.0, 0.75],
        ),
        (b2, b2, 1.0, 1.0, zero, b2, [0.375, 0.0, 0.0, 0.75]),
        (b2, b2, 1.0, 0.5, zero, b2, [0.3125, 0.0, 0.0, 0.625]),
        (
            [0.2, 0.2, 0.2, 0.4],
            [0.1, 0.1, 0.1, 0.2],
            0.5,
            0.5,
            [0.3, 0.0, 0.0, 0.5],
            [0.2875, 0.1375, 0.1375, 0.525],
            [0.3075, 0.1575, 0.1575, 0.565],
        ),
        (
            [0.5, 0.5, 0.5, 1.0],
            [0.2, 0.2, 0.2, 1.0],
            1.0,
            0.5,
            zero,
            [0.35, 0.35, 0.35, 1.0],
            [0.35, 0.35, 0.35, 1.0],
        ),
    ];
    for (b, n, m, o, c, want, old) in x19 {
        let got = compose(b, n, m, o, c);
        assert!(close(got, want), "X19 (a): {got:?} != {want:?}");
        assert!(
            close(compose_split(b, n, m, o, c), want),
            "X19 (a) dạng S + (1 − A)·B"
        );
        assert!(
            close(old_compose(b, n, m, o, c), old),
            "giá trị của công thức cũ"
        );
    }

    // Biên hợp đồng ảnh: mã target (premultiplied) → alpha thẳng như `offscreen::Image`.
    assert_eq!(straight([161, 26, 26, 128]), [219, 39, 39, 128]);
    assert_eq!(straight([19, 41, 146, 128]), [30, 59, 199, 128]);
    assert_eq!(straight([5, 6, 7, 0]), [0, 0, 0, 0]);
    assert_eq!(straight([12, 34, 56, 255]), [12, 34, 56, 255]);
}

// ---------------------------------------------------------------- phản ví dụ lịch sử (ε_q = EPS_Q_HIST)

/// Ca `k = 1` (review r4, A.10 (1)): đen alpha `254,91/255`, `o = 1 − 0,035/255`, nền trắng.
fn case_k1() -> (Code, Vec<Node>) {
    (
        WHITE,
        group(&[[0.0, 0.0, 0.0, 254.91 / 255.0]], 1.0 - 0.035 / 255.0),
    )
}

/// Ca `k` lá đen alpha `0,09/255`, `o = 0,99`, nền trong suốt (review r3 `k = 20`, review r5 `k = 50`).
fn case_faint(k: usize) -> (Code, Vec<Node>) {
    (
        TRANSPARENT,
        group(&vec![[0.0, 0.0, 0.0, 0.09 / 255.0]; k], 0.99),
    )
}

#[test]
fn ideal_deviation_counterexample_k1() {
    let (bg, nodes) = case_k1();
    let iv = interval(bg, &nodes, EPS_Q_HIST);
    assert_eq!(
        iv,
        Interval::point([0, 0, 0, 255]),
        "RGB [0, 0], alpha [255, 255]"
    );
    let id = ideal(bg, &nodes);
    assert_eq!(id, [2, 2, 2, 255], "lý tưởng RGB 2");
    // Khoảng KHÔNG chứa lý tưởng: hành vi đúng của target 8 bit (6.1), không phải lỗi của oracle.
    assert_eq!(iv.distance(id, 0..3), 2);
}

#[test]
fn ideal_deviation_counterexample_k20() {
    let (bg, nodes) = case_faint(20);
    let iv = interval(bg, &nodes, EPS_Q_HIST);
    assert_eq!(iv, Interval::point([0, 0, 0, 0]));
    let id = ideal(bg, &nodes);
    assert_eq!(id, [0, 0, 0, 2]);
    assert_eq!(iv.distance(id, 3..4), 2);
}

#[test]
fn ideal_deviation_counterexample_k50() {
    let (bg, nodes) = case_faint(50);
    let iv = interval(bg, &nodes, EPS_Q_HIST);
    assert_eq!(iv, Interval::point([0, 0, 0, 0]));
    let id = ideal(bg, &nodes);
    assert_eq!(id, [0, 0, 0, 4], "lý tưởng alpha 4,4167 ⇒ 4");
    assert_eq!(
        iv.distance(id, 3..4),
        4,
        "lệch 4 > 3: ±3 so với lý tưởng bị bác (C-L10)"
    );
}

// ---------------------------------------------------------------- tham số ε_q

/// Ca A.1: 1–3 lá ngẫu nhiên trong một lớp `o` ngẫu nhiên, nền ngẫu nhiên.
fn random_a1(rng: &mut Rng) -> (Code, Vec<Node>) {
    let k = 1 + rng.below(3);
    let prims: Vec<Lin> = (0..k).map(|_| rng.premultiplied()).collect();
    let o = rng.unit();
    let bg = rng.background();
    (bg, group(&prims, o))
}

/// Ca lồng hai tầng của A.1/A.5: cha đục mã nguyên, con đục mã nguyên `o2`, cha ghép `o1` lên xám 128.
fn random_nested(rng: &mut Rng) -> (Code, Vec<Node>) {
    let c1 = opaque([rng.code(), rng.code(), rng.code()]);
    let c2 = opaque([rng.code(), rng.code(), rng.code()]);
    let (o1, o2) = (rng.unit(), rng.unit());
    let child = Node::target(o2, 1.0, vec![Node::leaf(c2)]);
    let g = decode(128.0 / 255.0);
    let gray = store_exact([g, g, g, 1.0]);
    (
        gray,
        vec![Node::target(o1, 1.0, vec![Node::leaf(c1), child])],
    )
}

#[test]
fn interval_monotone_in_eps() {
    const SWEEP: [f64; 12] = [
        0.0, 0.05, 0.1, 0.2, 0.3, 0.35, 0.39, 0.4, 0.41, 0.42, 0.45, 0.49,
    ];
    let mut rng = Rng(SEED ^ 0xE95);
    let mut cases = vec![case_k1(), case_faint(20), case_faint(50)];
    cases.extend((0..1500).map(|_| random_a1(&mut rng)));
    cases.extend((0..300).map(|_| random_nested(&mut rng)));
    let mut grew = 0;
    for (n, (bg, nodes)) in cases.iter().enumerate() {
        let mut prev: Option<Interval> = None;
        for eps in SWEEP {
            let iv = interval(*bg, nodes, eps);
            if let Some(p) = prev {
                assert!(
                    iv.contains(&p),
                    "ca {n}: ε = {eps} cho {iv:?}, không chứa {p:?} của ε nhỏ hơn"
                );
                grew += usize::from(iv != p);
            }
            prev = Some(iv);
        }
    }
    // Ba ca hồi quy PHỤ THUỘC ε_q (A.10 (1c), tính): ở 0,42 phần lẻ 0,91 và 0,09 vào vùng hoà.
    let at = |case: &(Code, Vec<Node>), eps| interval(case.0, &case.1, eps);
    assert_eq!(
        at(&case_k1(), 0.42),
        Interval {
            lo: [0, 0, 0, 255],
            hi: [13, 13, 13, 255]
        }
    );
    assert_eq!(at(&case_faint(20), 0.42).hi, [0, 0, 0, 20]);
    assert_eq!(at(&case_faint(50), 0.42).hi, [0, 0, 0, 29]);
    println!(
        "interval_monotone_in_eps: {} ca × {} giá trị ε, {grew} lần khoảng nở ra",
        cases.len(),
        SWEEP.len()
    );
    // ĐO-L3: ba ca hồi quy ở `EPS_Q` (hiệu chuẩn: chờ b0, hiện bằng EPS_Q_HIST).
    for (name, case) in [
        ("k1", case_k1()),
        ("k20", case_faint(20)),
        ("k50", case_faint(50)),
    ] {
        println!(
            "  {name} ở EPS_Q = {EPS_Q}: khoảng {:?}, lý tưởng {:?}",
            at(&case, EPS_Q),
            ideal(case.0, &case.1)
        );
    }
}

// ---------------------------------------------------------------- ĐO-L3 (chỉ in)

/// Phân bố khoảng cách lý tưởng–khoảng, theo kênh màu và alpha.
#[derive(Default)]
struct Deviation {
    cases: usize,
    hist: [usize; 6],
    max_color: u8,
    max_alpha: u8,
}

impl Deviation {
    fn add(&mut self, iv: Interval, id: Code) {
        let (color, alpha) = (iv.distance(id, 0..3), iv.distance(id, 3..4));
        self.cases += 1;
        self.hist[usize::from(color.max(alpha)).min(5)] += 1;
        self.max_color = self.max_color.max(color);
        self.max_alpha = self.max_alpha.max(alpha);
    }
}

impl std::fmt::Display for Deviation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} ca; khoảng cách 0/1/2/3/4/≥5 mã: {:?}; lớn nhất màu {} alpha {}",
            self.cases, self.hist, self.max_color, self.max_alpha
        )
    }
}

/// Lá đối nghịch của A.10 (2): alpha gần 1 với phần lẻ bị ép, màu gần 0.
fn adversarial_prim(rng: &mut Rng) -> Lin {
    let a = (if rng.unit() < 0.7 {
        (rng.below(55) as f64 + 200.0 + [0.901, 0.91, 0.95, 0.99][rng.below(4)]) / 255.0
    } else {
        rng.unit()
    })
    .min(1.0);
    let channel = |rng: &mut Rng| [0.0, rng.unit() * 0.003, rng.unit()][rng.below(3)];
    let c = [channel(rng), channel(rng), channel(rng)];
    [c[0] * a, c[1] * a, c[2] * a, a]
}

#[test]
fn ideal_deviation_report() {
    let eps = EPS_Q;
    let mut rng = Rng(SEED ^ 0xD03);
    // (a) Bộ ca A.1 (PRNG của Rust, không phải seed Python: số không trùng A.1/A.5, cùng phân bố).
    let mut widths = Vec::new();
    let mut by_k: [Deviation; 3] = Default::default();
    let mut all = Deviation::default();
    for _ in 0..20_000 {
        let (bg, nodes) = random_a1(&mut rng);
        let Node::Layer(layer) = &nodes[0] else {
            unreachable!()
        };
        let k = layer.content.len();
        let (iv, id) = (interval(bg, &nodes, eps), ideal(bg, &nodes));
        widths.push(iv.width());
        by_k[k - 1].add(iv, id);
        all.add(iv, id);
    }
    widths.sort_unstable();
    let n = widths.len();
    let frac =
        |pred: &dyn Fn(u8) -> bool| widths.iter().filter(|&&w| pred(w)).count() as f64 / n as f64;
    println!(
        "ĐO-L3 (a) A.1, ε_q = {eps}: bề rộng p50 {} p90 {} p99 {} max {}; tỉ lệ bề rộng 0: {:.4}; > 3: {:.4}",
        widths[n / 2],
        widths[n * 9 / 10],
        widths[n * 99 / 100],
        widths[n - 1],
        frac(&|w| w == 0),
        frac(&|w| w > 3)
    );
    println!("  lý tưởng ngoài khoảng: {all}");
    for (k, d) in by_k.iter().enumerate() {
        println!("  k = {}: {d}", k + 1);
    }
    // (b) Lồng hai tầng, nội dung đục mã nguyên.
    let mut nested = Deviation::default();
    let mut nested_width = 0;
    for _ in 0..5_000 {
        let (bg, nodes) = random_nested(&mut rng);
        let iv = interval(bg, &nodes, eps);
        nested_width = nested_width.max(iv.width());
        nested.add(iv, ideal(bg, &nodes));
    }
    println!("ĐO-L3 (b) lồng hai tầng: bề rộng lớn nhất {nested_width}; {nested}");
    // (c) Bộ đối nghịch của A.10 (2), theo số lần ghi k.
    for k in 1..=3 {
        let mut d = Deviation::default();
        for _ in 0..6_000 {
            let prims: Vec<Lin> = (0..k).map(|_| adversarial_prim(&mut rng)).collect();
            let o = [
                1.0 - rng.unit() * 0.001,
                1.0 - rng.unit() * 0.05,
                rng.unit(),
            ][rng.below(3)];
            let bg = [WHITE, store_exact([0.9, 0.9, 0.9, 1.0]), TRANSPARENT][rng.below(3)];
            let nodes = group(&prims, o);
            d.add(interval(bg, &nodes, eps), ideal(bg, &nodes));
        }
        println!("ĐO-L3 (c) đối nghịch k = {k}: {d}");
    }
}

// ---------------------------------------------------------------- G-L3: 34 loại pixel và toàn bộ ảnh golden

/// Pixel đang phân loại: tâm theo dp và theo px, scale.
#[derive(Clone, Copy)]
struct Pt {
    dp: [f64; 2],
    px: [f64; 2],
    scale: f64,
}

/// Điều kiện thành viên của một loại pixel.
type Member = Box<dyn Fn(Pt) -> bool>;

/// Một loại pixel của golden: giá trị mã target, mô tả pixel dựng tay (không qua hình học) và điều kiện thành viên
/// theo hình học của cảnh (viết độc lập với `pixel_nodes`).
struct Class {
    scene: Scene,
    name: String,
    value: Code,
    bg: Code,
    nodes: Vec<Node>,
    member: Member,
}

fn inside(r: [f64; 4], p: [f64; 2]) -> bool {
    (r[0]..r[2]).contains(&p[0]) && (r[1]..r[3]).contains(&p[1])
}

/// Khoảng cách có dấu (px, dương bên trong) tới mép hộp bo góc theo hình học, viết độc lập với
/// `RoundedBox::inside_distance`: ngoài hộp co `r` là `r − khoảng cách tới hộp co`; trong hộp co là khoảng cách nhỏ
/// nhất tới bốn cạnh thẳng.
fn geometric_distance(b: [f64; 4], r: f64, p: [f64; 2]) -> f64 {
    let dx = (b[0] + r - p[0]).max(p[0] - (b[2] - r)).max(0.0);
    let dy = (b[1] + r - p[1]).max(p[1] - (b[3] - r)).max(0.0);
    let e = (dx * dx + dy * dy).sqrt();
    if e > 0.0 {
        r - e
    } else {
        (p[0] - b[0])
            .min(b[2] - p[0])
            .min(p[1] - b[1])
            .min(b[3] - p[1])
    }
}

/// Khoảng cách tới mép hình của lớp `layer` của golden hình tại pixel `p`, px.
fn shape_distance(layer: usize, p: Pt) -> f64 {
    let (shape, radius, _, _) = SHAPE_LAYERS[layer];
    geometric_distance(shape.map(|v| v * p.scale), radius * p.scale, p.px)
}

fn checker_black(p: Pt) -> bool {
    ((p.dp[0] / 8.0).floor() + (p.dp[1] / 8.0).floor()) as i64 % 2 == 0
}

fn classes() -> Vec<Class> {
    let (red, blue, green) = (opaque(RED), opaque(BLUE), opaque(GREEN));
    let mut out = Vec::new();
    let mut add = |scene, name: String, value, bg, nodes, member: Member| {
        out.push(Class {
            scene,
            name,
            value,
            bg,
            nodes,
            member,
        });
    };
    // layer_opacity_*: 3 nền × 5 loại. Giá trị: A.10 (3).
    let opacity_values = [
        (
            "trắng",
            [
                WHITE,
                WHITE,
                [238, 189, 189, 255],
                [189, 191, 230, 255],
                [189, 191, 230, 255],
            ],
        ),
        (
            "tối 0,1",
            [
                [89, 89, 89, 255],
                [89, 89, 89, 255],
                [171, 70, 70, 255],
                [67, 76, 157, 255],
                [67, 76, 157, 255],
            ],
        ),
        (
            "trong suốt",
            [
                TRANSPARENT,
                TRANSPARENT,
                [161, 26, 26, 128],
                [19, 41, 146, 128],
                [19, 41, 146, 128],
            ],
        ),
    ];
    for (cell, (bg_name, values)) in opacity_values.into_iter().enumerate() {
        let ox = 64.0 * cell as f64;
        let r = [ox + 8.0, 8.0, ox + 40.0, 48.0];
        let b = [ox + 24.0, 16.0, ox + 56.0, 56.0];
        let v = [ox + 8.0, 8.0, ox + 56.0, 56.0];
        let in_cell = move |p: Pt| (ox..ox + 64.0).contains(&p.dp[0]);
        let bg = opacity_cell_bg(cell);
        let layer = |leaves: Vec<Lin>| {
            vec![Node::target(
                0.5,
                1.0,
                leaves.into_iter().map(Node::leaf).collect(),
            )]
        };
        let kinds: [(&str, Vec<Node>, Member); 5] = [
            (
                "ngoài V",
                vec![],
                Box::new(move |p| in_cell(p) && !inside(v, p.dp)),
            ),
            (
                "trong V trống",
                layer(vec![]),
                Box::new(move |p| inside(v, p.dp) && !inside(r, p.dp) && !inside(b, p.dp)),
            ),
            (
                "chỉ đỏ",
                layer(vec![red]),
                Box::new(move |p| inside(r, p.dp) && !inside(b, p.dp)),
            ),
            (
                "chỉ xanh",
                layer(vec![blue]),
                Box::new(move |p| inside(b, p.dp) && !inside(r, p.dp)),
            ),
            (
                "chồng",
                layer(vec![red, blue]),
                Box::new(move |p| inside(r, p.dp) && inside(b, p.dp)),
            ),
        ];
        for ((kind, nodes, member), value) in kinds.into_iter().zip(values) {
            add(
                Scene::Opacity,
                format!("opacity {bg_name} {kind}"),
                value,
                bg,
                nodes,
                member,
            );
        }
    }
    // layer_nested_1x: ô trái (lồng, 0,75/0,75) 5 loại; ô phải (làm phẳng, o = 1) 4 loại. Giá trị: A.10 (3).
    let (r, b) = NESTED_RECTS;
    let v = [4.0, 8.0, 44.0, 56.0];
    let o = NESTED_OPACITY;
    let left = |p: Pt| p.dp[0] < 48.0;
    let child = |leaves: Vec<Node>| Node::target(o, 1.0, leaves);
    let nested: [(&str, Code, Vec<Node>, Member); 5] = [
        (
            "ngoài V",
            WHITE,
            vec![],
            Box::new(move |p| left(p) && !inside(v, p.dp)),
        ),
        (
            "trong V trống",
            WHITE,
            vec![Node::target(o, 1.0, vec![])],
            Box::new(move |p| inside(v, p.dp) && !inside(r, p.dp) && !inside(b, p.dp)),
        ),
        (
            "chỉ đỏ",
            [229, 141, 141, 255],
            vec![Node::target(o, 1.0, vec![Node::leaf(red)])],
            Box::new(move |p| inside(r, p.dp) && !inside(b, p.dp)),
        ),
        (
            "chỉ xanh",
            [178, 181, 226, 255],
            vec![Node::target(o, 1.0, vec![child(vec![Node::leaf(blue)])])],
            Box::new(move |p| inside(b, p.dp) && !inside(r, p.dp)),
        ),
        (
            "xanh trên đỏ",
            [168, 144, 200, 255],
            vec![Node::target(
                o,
                1.0,
                vec![Node::leaf(red), child(vec![Node::leaf(blue)])],
            )],
            Box::new(move |p| inside(r, p.dp) && inside(b, p.dp)),
        ),
    ];
    for (kind, value, nodes, member) in nested {
        add(
            Scene::Nested,
            format!("lồng {kind}"),
            value,
            WHITE,
            nodes,
            member,
        );
    }
    let (r2, b2) = ([52.0, 8.0, 76.0, 40.0], [64.0, 24.0, 92.0, 56.0]);
    let flat = |leaves: Vec<Node>| vec![Node::direct(1.0, leaves)];
    let right: [(&str, Code, Vec<Node>, Member); 4] = [
        (
            "nền",
            WHITE,
            vec![],
            Box::new(move |p| !left(p) && !inside(r2, p.dp) && !inside(b2, p.dp)),
        ),
        (
            "chỉ đỏ",
            [220, 40, 40, 255],
            flat(vec![Node::leaf(red)]),
            Box::new(move |p| inside(r2, p.dp) && !inside(b2, p.dp)),
        ),
        (
            "chỉ xanh",
            [30, 60, 200, 255],
            flat(vec![Node::direct(1.0, vec![Node::leaf(blue)])]),
            Box::new(move |p| inside(b2, p.dp) && !inside(r2, p.dp)),
        ),
        (
            "xanh trên đỏ",
            [30, 60, 200, 255],
            flat(vec![
                Node::leaf(red),
                Node::direct(1.0, vec![Node::leaf(blue)]),
            ]),
            Box::new(move |p| inside(r2, p.dp) && inside(b2, p.dp)),
        ),
    ];
    for (kind, value, nodes, member) in right {
        add(
            Scene::Nested,
            format!("lồng ô phải {kind}"),
            value,
            WHITE,
            nodes,
            member,
        );
    }
    // layer_shape_*: {nền trắng, nền đen} và 2 lớp × 2 nền × M ∈ {0, 1}. Giá trị: A.10 (3), A.9.
    let shape_values = [
        [[40, 160, 60, 255], WHITE, [141, 190, 145, 255], WHITE],
        [[40, 160, 60, 255], BLACK, [34, 140, 52, 255], BLACK],
    ];
    for (black, bg_name, bg) in [(false, "trắng", WHITE), (true, "đen", BLACK)] {
        let on_bg = move |p: Pt| checker_black(p) == black;
        let outside_shapes = move |p: Pt| (0..2).all(|l| !inside(SHAPE_LAYERS[l].0, p.dp));
        add(
            Scene::Shape,
            format!("hình nền {bg_name}"),
            bg,
            bg,
            vec![],
            Box::new(move |p| on_bg(p) && outside_shapes(p)),
        );
        let values = shape_values[usize::from(black)];
        for (layer, side) in [(0, "trái"), (1, "phải")] {
            let (shape, _, opacity, _) = SHAPE_LAYERS[layer];
            for (full, m) in [(true, 1.0), (false, 0.0)] {
                let value = values[layer * 2 + usize::from(!full)];
                add(
                    Scene::Shape,
                    format!("hình {side} M={m} trên {bg_name}"),
                    value,
                    bg,
                    vec![Node::target(opacity, m, vec![Node::leaf(green)])],
                    Box::new(move |p| {
                        let d = shape_distance(layer, p);
                        let edge = if full { d >= 0.5 } else { d <= -0.5 };
                        on_bg(p) && inside(shape, p.dp) && edge
                    }),
                );
            }
        }
    }
    out
}

/// Pixel `p` của golden hình nằm trong dải mặt nạ (`−0,5 < d_px < 0,5`) của một lớp.
fn in_mask_band(p: Pt) -> bool {
    (0..2).any(|l| inside(SHAPE_LAYERS[l].0, p.dp) && shape_distance(l, p).abs() < 0.5)
}

#[test]
fn design_scenes_interval_equals_ideal() {
    let classes = classes();
    assert_eq!(classes.len(), 34, "15 + 5 + 4 + 10 loại (6.1, A.10 (3))");
    // (1) Mọi loại: bề rộng 0 và lý tưởng = lo = hi = giá trị của kế hoạch.
    for class in &classes {
        let iv = interval(class.bg, &class.nodes, EPS_Q);
        let id = ideal(class.bg, &class.nodes);
        assert_eq!(
            iv,
            Interval::point(class.value),
            "{}: khoảng {iv:?}",
            class.name
        );
        assert_eq!(id, class.value, "{}: lý tưởng", class.name);
    }
    // (2) Duyệt toàn bộ ảnh golden: mỗi pixel ngoài dải mặt nạ thuộc đúng một loại (theo hình học), bằng giá trị
    // của loại đó (đổi alpha thẳng như ảnh), và mô tả pixel của bộ dựng cho bề rộng 0 với lý tưởng = lo = hi.
    let mut hits = vec![0_usize; classes.len()];
    for (scene, scale, name) in GOLDENS {
        let (w, h, rgba) = render_golden(scene, scale);
        let mut band = 0;
        for py in 0..h {
            for px in 0..w {
                let ppx = [f64::from(px) + 0.5, f64::from(py) + 0.5];
                let p = Pt {
                    dp: ppx.map(|v| v / scale),
                    px: ppx,
                    scale,
                };
                let at = ((py * w + px) * 4) as usize;
                let pixel = &rgba[at..at + 4];
                let matched: Vec<usize> = (0..classes.len())
                    .filter(|&i| classes[i].scene == scene && (classes[i].member)(p))
                    .collect();
                if scene == Scene::Shape && in_mask_band(p) {
                    assert!(
                        matched.is_empty(),
                        "{name} ({px}, {py}): dải mặt nạ mà thuộc loại {matched:?}"
                    );
                    band += 1;
                    continue;
                }
                assert_eq!(
                    matched.len(),
                    1,
                    "{name} ({px}, {py}): pixel thuộc {} loại",
                    matched.len()
                );
                let class = &classes[matched[0]];
                hits[matched[0]] += 1;
                assert_eq!(
                    pixel,
                    straight(class.value).as_slice(),
                    "{name} ({px}, {py}): loại {}",
                    class.name
                );
                let (bg, nodes) = pixel_nodes(scene, scale, px, py);
                assert_eq!(
                    interval(bg, &nodes, EPS_Q),
                    Interval::point(class.value),
                    "{name} ({px}, {py}): khoảng của bộ dựng, loại {}",
                    class.name
                );
            }
        }
        println!("{name}: {w} × {h}, {band} pixel dải mặt nạ");
    }
    for (class, n) in classes.iter().zip(&hits) {
        assert!(
            *n > 0,
            "loại {} không có pixel nào trong golden",
            class.name
        );
        println!("  {}: {n} pixel", class.name);
    }
}

/// Golden `layer_*` là kết quả tất định của mô hình (`f64`, mã 8 bit làm tròn đúng), nên ảnh đã lưu phải trùng ảnh
/// sinh ra **từng byte**: `golden_cpu::check` (dung sai `CPU_TOLERANCE` = 1 cho `powf` khác nền tảng của
/// gradient/path) để lọt ảnh lệch một mức. Có `MACON_UPDATE_GOLDEN` thì `check` ghi ảnh trước, phép so sau đọc lại
/// đúng ảnh vừa ghi.
#[test]
fn layer_cpu_goldens_match_stored_images() {
    for (scene, scale, name) in GOLDENS {
        let (w, h, rgba) = render_golden(scene, scale);
        golden_cpu::check(name, w, h, &rgba, 0);
        let (sw, sh, stored) = golden_cpu::stored(name);
        assert_eq!((sw, sh), (w, h), "{name}: cỡ ảnh đã lưu");
        let diffs: Vec<usize> = (0..rgba.len()).filter(|&i| rgba[i] != stored[i]).collect();
        if let Some(&i) = diffs.first() {
            let px = (i / 4) as u32;
            panic!(
                "{name}: {} byte khác ảnh đã lưu (dung sai 0); đầu tiên ở pixel ({}, {}) kênh {}: sinh {}, lưu {}",
                diffs.len(),
                px % w,
                px / w,
                i % 4,
                rgba[i],
                stored[i]
            );
        }
    }
}

// ---------------------------------------------------------------- X19 (b), X21 (a), lùi

#[test]
fn x19_identity_filter_keeps_pixels() {
    let mut rng = Rng(SEED ^ 0x19);
    for n in 0..20_000 {
        let ba = [0.0, 0.5, 1.0, rng.unit()][n % 4];
        let b = [rng.unit() * ba, rng.unit() * ba, rng.unit() * ba, ba];
        let (m, o) = (rng.unit(), rng.unit());
        let c = rng.premultiplied();
        let src_over = over(scale(c, o), b);
        // Lọc đồng nhất: `N := B`, `C' = 0` ⇒ `out = B` với mọi `M`, `o`, alpha của `B`.
        assert!(
            close(compose_without_backdrop(b, m, o, [0.0; 4]), b),
            "C' = 0: {b:?} M {m} o {o}"
        );
        // Lớp không `Backdrop` (mô hình tự đặt `N := B`) và lớp có `N = B`: `out = (o · C') over B`.
        assert!(
            close(compose_without_backdrop(b, m, o, c), src_over),
            "N := B: {b:?} {c:?}"
        );
        assert!(
            close(compose(b, b, m, o, c), src_over),
            "N = B: {b:?} {c:?}"
        );
        // Ghép lớp của mô hình (`C' = M · C`) là rút gọn `(o · M · C) over B` của 3.7.
        assert!(
            close(compose_layer(b, c, m, o), over(scale(c, o * m), b)),
            "ghép lớp: {b:?} {c:?}"
        );
        // Dạng `S + (1 − A) · B` bằng dạng nội suy với `N` bất kỳ.
        let nn = rng.premultiplied();
        assert!(
            close(compose_split(b, nn, m, o, c), compose(b, nn, m, o, c)),
            "dạng S + (1 − A)·B"
        );
    }
}

#[test]
fn mask_band_values() {
    // X21 (a): hình chữ nhật, scale 1, cạnh trái ở `x0`; tâm pixel `(x, 50)`.
    let left_edge =
        |x0: f64| RoundedBox::from_dp([x0, 0.0, x0 + 100.0, 100.0], 0.0, 1.0).expect("hộp");
    assert_eq!(left_edge(10.3).mask([9.5, 50.0]), 0.0, "d_px = −0,8");
    assert!(
        (left_edge(10.3).mask([10.5, 50.0]) - 0.7).abs() < TOL,
        "d_px = 0,2"
    );
    assert!(
        (left_edge(9.8).mask([9.5, 50.0]) - 0.2).abs() < TOL,
        "d_px = −0,3: tâm ngoài mép vẫn có M > 0"
    );
    assert_eq!(left_edge(10.0).mask([9.5, 50.0]), 0.0, "d_px = −0,5");
    assert_eq!(left_edge(9.0).mask([9.5, 50.0]), 1.0, "d_px = +0,5");
    // Bán kính: NaN ⇒ 0; kẹp `[0, min(w, h)/2]`; hộp rỗng hoặc không hữu hạn ⇒ None.
    assert_eq!(
        RoundedBox::from_dp([0.0, 0.0, 10.0, 20.0], f64::NAN, 2.0)
            .expect("hộp")
            .radius,
        0.0
    );
    assert_eq!(
        RoundedBox::from_dp([0.0, 0.0, 10.0, 20.0], 99.0, 2.0)
            .expect("hộp")
            .radius,
        10.0
    );
    assert_eq!(
        RoundedBox::from_dp([0.0, 0.0, 10.0, 20.0], -3.0, 1.0)
            .expect("hộp")
            .radius,
        0.0
    );
    assert!(RoundedBox::from_dp([5.0, 0.0, 5.0, 20.0], 1.0, 1.0).is_none());
    assert!(RoundedBox::from_dp([0.0, 0.0, f64::INFINITY, 20.0], 1.0, 1.0).is_none());
    // Ngẫu nhiên: `M = 0` ⇔ `d_px ≤ −0,5`, `M = 1` ⇔ `d_px ≥ 0,5`, ở giữa `M = d_px + 0,5`; `M` đơn điệu theo
    // `d_px`; khoảng cách giải tích bằng khoảng cách hình học viết độc lập.
    let mut rng = Rng(SEED ^ 0x21);
    let mut samples = Vec::new();
    let mut band = 0;
    for _ in 0..20_000 {
        let scale = [1.0, 1.25, 1.5, 2.0][rng.below(4)];
        let (x0, y0) = (rng.range(0.0, 40.0), rng.range(0.0, 40.0));
        let rect = [x0, y0, x0 + rng.range(0.5, 60.0), y0 + rng.range(0.5, 60.0)];
        let rbox = RoundedBox::from_dp(rect, rng.range(0.0, 30.0), scale).expect("hộp");
        let p = [
            rng.range(-5.0, 110.0) * scale,
            rng.range(-5.0, 110.0) * scale,
        ];
        let d = rbox.inside_distance(p);
        let geo = geometric_distance([rbox.x0, rbox.y0, rbox.x1, rbox.y1], rbox.radius, p);
        assert!((d - geo).abs() < 1e-9, "khoảng cách {d} so hình học {geo}");
        let m = rbox.mask(p);
        assert_eq!(m == 0.0, d <= -0.5, "d = {d}, M = {m}");
        assert_eq!(m == 1.0, d >= 0.5, "d = {d}, M = {m}");
        if -0.5 < d && d < 0.5 {
            assert!((m - (d + 0.5)).abs() < TOL);
            band += 1;
        }
        samples.push((d, m));
    }
    samples.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert!(
        samples.windows(2).all(|w| w[0].1 <= w[1].1),
        "M không đơn điệu theo d_px"
    );
    assert!(band > 100, "quá ít mẫu trong dải: {band}");
}

#[test]
fn layer_ref_fallback_scale_once() {
    let red = opaque(RED);
    // Cha lùi `o = 0,5` (không target), con có target `o = 0,5` chứa rect đỏ đục, nền trong suốt (3.10, A.3).
    let tree = [Node::direct(
        0.5,
        vec![Node::target(0.5, 1.0, vec![Node::leaf(red)])],
    )];
    let right = [117, 16, 16, 64];
    assert_eq!(
        interval(TRANSPARENT, &tree, EPS_Q_HIST),
        Interval::point(right)
    );
    assert_eq!(ideal(TRANSPARENT, &tree), right);
    // Hai cách sai lệch ≥ 32 mã alpha: áp hai lần (0,125), quên hệ số kế thừa (0,5).
    let twice = interval(TRANSPARENT, &group(&[red], 0.125), EPS_Q_HIST);
    let forgot = interval(TRANSPARENT, &group(&[red], 0.5), EPS_Q_HIST);
    assert_eq!(twice, Interval::point([84, 9, 9, 32]));
    assert_eq!(forgot, Interval::point([161, 26, 26, 128]));
    assert!(right[3].abs_diff(twice.lo[3]) >= 32 && right[3].abs_diff(forgot.lo[3]) >= 32);
    // Lùi trong lùi: hệ số là tích (0,25), lá ghi thẳng vào gốc.
    let both = [Node::direct(
        0.5,
        vec![Node::direct(0.5, vec![Node::leaf(red)])],
    )];
    assert_eq!(
        interval(TRANSPARENT, &both, EPS_Q_HIST),
        Interval::point(right)
    );
    // Lớp con có target trong lớp lùi bắt đầu bộ đệm với hệ số 1: nội dung bán trong suốt không bị nhân `a` trước
    // khi ghép (khác hẳn khi nhân hai lần).
    let half = scale(red, 0.5);
    let inner = [Node::direct(
        0.5,
        vec![Node::target(1.0, 1.0, vec![Node::leaf(half)])],
    )];
    assert_eq!(
        interval(TRANSPARENT, &inner, EPS_Q_HIST),
        interval(TRANSPARENT, &group(&[half], 0.5), EPS_Q_HIST)
    );
}

// ---------------------------------------------------------------- tập đầu vào: khoảng so với quét dày

/// Mọi mã trong `[lo, hi]` mỗi kênh của màu đục.
fn dense_opaque(nominal: [u8; 3], lo: [u8; 3], hi: [u8; 3]) -> Input {
    let mut candidates = Vec::new();
    for r in lo[0]..=hi[0] {
        for g in lo[1]..=hi[1] {
            for b in lo[2]..=hi[2] {
                candidates.push(opaque([r, g, b]));
            }
        }
    }
    Input {
        nominal: opaque(nominal),
        candidates,
    }
}

/// `steps + 1` giá trị rời, đều trên `[m − eps, m + eps] ∩ [0, 1]` (mỗi giá trị là một đoạn suy biến), tính độc lập
/// với [`Mask::band`].
fn dense_mask(m: f64, eps: f64, steps: usize) -> Mask {
    let (lo, hi) = ((m - eps).max(0.0), (m + eps).min(1.0));
    Mask {
        nominal: m,
        ranges: (0..=steps)
            .map(|i| lo + (hi - lo) * i as f64 / steps as f64)
            .map(|v| (v, v))
            .collect(),
    }
}

/// Mọi mã trong hộp `[lo, hi]` của trạng thái target.
fn dense_state(nominal: Code, lo: Code, hi: Code) -> Node {
    let mut candidates = Vec::new();
    for r in lo[0]..=hi[0] {
        for g in lo[1]..=hi[1] {
            for b in lo[2]..=hi[2] {
                for a in lo[3]..=hi[3] {
                    candidates.push([r, g, b, a]);
                }
            }
        }
    }
    Node::State {
        nominal,
        candidates,
    }
}

fn code_box(rng: &mut Rng, half: u8) -> ([u8; 3], [u8; 3], [u8; 3]) {
    let nominal = [rng.code(), rng.code(), rng.code()];
    (
        nominal,
        nominal.map(|c| c.saturating_sub(half)),
        nominal.map(|c| c.saturating_add(half)),
    )
}

#[test]
fn interval_endpoints_match_dense_sweep() {
    let mut rng = Rng(SEED ^ 0xDE5);
    let (mut equal, mut contained, mut wider, mut widest) = (0, 0, 0, 0);
    for n in 0..360 {
        let bg = rng.background();
        let o = rng.unit();
        let (m0, em) = (rng.unit(), rng.range(0.0, 0.05));
        let mask = Mask::band(m0, em);
        match n % 3 {
            // Gradient (`sample ± 3`, đục) rồi một lá bán trong suốt, trong lớp có mặt nạ ghép lên gốc: hộp mã và đoạn
            // `M` ở lần ghi cuối (làm tròn đúng) ⇒ đầu mút bằng quét dày.
            0 => {
                let (nom, lo, hi) = code_box(&mut rng, 3);
                let top = Node::leaf(rng.premultiplied());
                let ends = [masked(
                    o,
                    mask.clone(),
                    vec![Node::Leaf(Input::opaque_box(nom, lo, hi)), top.clone()],
                )];
                let dense = [masked(
                    o,
                    dense_mask(m0, em, 10),
                    vec![Node::Leaf(dense_opaque(nom, lo, hi)), top],
                )];
                let (a, b) = (interval(bg, &ends, EPS_Q), interval(bg, &dense, EPS_Q));
                assert_eq!(
                    a, b,
                    "ca {n} (gradient, M lên gốc): đầu mút {a:?}, quét dày {b:?}"
                );
                equal += 1;
                widest = widest.max(a.width());
            }
            // Chữ: trạng thái target `T_d ± 1` thay chuỗi lá (lá trước nó bị thay), rồi ghép có mặt nạ lên gốc.
            1 => {
                let nominal = [rng.code(), rng.code(), rng.code(), rng.code()];
                let lo = nominal.map(|c| c.saturating_sub(1));
                let hi = nominal.map(|c| c.saturating_add(1));
                let under = Node::leaf(rng.premultiplied());
                let ends = [masked(
                    o,
                    mask.clone(),
                    vec![under.clone(), Node::state_box(nominal, lo, hi)],
                )];
                let dense = [masked(
                    o,
                    dense_mask(m0, em, 10),
                    vec![under, dense_state(nominal, lo, hi)],
                )];
                let (a, b) = (interval(bg, &ends, EPS_Q), interval(bg, &dense, EPS_Q));
                assert_eq!(
                    a, b,
                    "ca {n} (T_d ± 1, M lên gốc): đầu mút {a:?}, quét dày {b:?}"
                );
                equal += 1;
                widest = widest.max(a.width());
            }
            // Lồng: cha có lá bán trong suốt rồi con (gradient) ghép `o2` vào target của cha. (i) Mặt nạ con một giá
            // trị: hộp mã ⇒ bằng nhau. (ii) Mặt nạ con là đoạn: lần ghi vào cha là trung gian, nên chỉ hai đầu của `M`
            // là thiếu (cực trị có thể ở giữa); mô hình xét `M` liên tục ⇒ chứa mọi giá trị rời của quét dày.
            _ => {
                let (nom, lo, hi) = code_box(&mut rng, 3);
                let under = Node::leaf(rng.premultiplied());
                let o2 = rng.unit();
                let (m1, e1) = (rng.unit(), rng.range(0.0, 0.05));
                let child_mask = Mask::band(m1, e1);
                let tree = |m: Mask, leaf: Input| {
                    vec![Node::target(
                        o,
                        1.0,
                        vec![under.clone(), masked(o2, m, vec![Node::Leaf(leaf)])],
                    )]
                };
                let point = Mask::exact(child_mask.nominal);
                let a = interval(
                    bg,
                    &tree(point.clone(), Input::opaque_box(nom, lo, hi)),
                    EPS_Q,
                );
                let b = interval(bg, &tree(point, dense_opaque(nom, lo, hi)), EPS_Q);
                assert_eq!(
                    a, b,
                    "ca {n} (lồng, M con một giá trị): đầu mút {a:?}, quét dày {b:?}"
                );
                equal += 1;
                let a = interval(
                    bg,
                    &tree(child_mask.clone(), Input::opaque_box(nom, lo, hi)),
                    EPS_Q,
                );
                let b = interval(
                    bg,
                    &tree(dense_mask(m1, e1, 12), dense_opaque(nom, lo, hi)),
                    EPS_Q,
                );
                assert!(
                    a.contains(&b),
                    "ca {n} (lồng, đoạn M con): {a:?} không chứa quét dày {b:?}"
                );
                contained += 1;
                wider += usize::from(a != b);
                widest = widest.max(a.width());
            }
        }
    }
    println!(
        "interval_endpoints_match_dense_sweep: {equal} ca bằng nhau (hộp mã), {contained} ca đoạn M trung gian chứa \
         quét dày ({wider} ca rộng hơn quét dày 13 giá trị); bề rộng lớn nhất {widest}"
    );
}
