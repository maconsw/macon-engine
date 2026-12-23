//! Test của bảng D-L (WP-LAYER 3.4, b3): bản Rust của mô hình A.7. Phần 1 vét cạn 9.216 tổ hợp thô của 12 đầu vào
//! trừu tượng: mỗi tổ hợp khớp **đúng một** dòng của `ROWS`, và dòng đó cho cùng kết cục, số lần dựng và cỡ target với
//! một cài đặt thủ tục viết riêng trong test (theo trình tự 3.6, không gọi hàm nào của module). Phần 2 sinh 100.000 ca
//! hình học ngẫu nhiên (hộp nguyên trên lưới 16 × 16, như A.7), chạy `decide` qua đủ các giai đoạn như bộ vẽ sẽ gọi, và
//! so với cài đặt thủ tục thứ hai đi thẳng trên hình học (phép giao, hợp, chứa của riêng test).

use super::super::effect_plan::effect_target;
use super::*;

/// Kết cục độc lập của test (không dùng `Outcome` của module).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Kind {
    Cull,
    Flatten,
    Fallback,
    Acquire,
}

/// Cỡ target độc lập của test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Size {
    No,
    V,
    VPrime,
}

/// Một tổ hợp thô của 12 đầu vào (A.7 `KEYS`): opacity (0: `o == 0`, 1: `0 < o < 1`, 2: `o == 1`), hình (0: không,
/// 1: rect lưới, 2: khác) và mười cờ. `free` (ô rảnh cùng mô tả) và `ov2` (tràn lần hai) chỉ đổi bộ đếm phụ.
#[derive(Debug, Clone, Copy)]
struct Combo {
    o: u8,
    sh: u8,
    skd: bool,
    vp: bool,
    txt: bool,
    vt: bool,
    /// `I = ∅`.
    ie: bool,
    /// `I ⊆ V`.
    isub: bool,
    pre: bool,
    fin: bool,
    free: bool,
    ov2: bool,
}

fn combos() -> Vec<Combo> {
    let mut out = Vec::with_capacity(9216);
    for o in 0..3 {
        for sh in 0..3 {
            for bits in 0..1u32 << 10 {
                let b = |k: u32| bits >> k & 1 == 1;
                out.push(Combo {
                    o,
                    sh,
                    skd: b(0),
                    vp: b(1),
                    txt: b(2),
                    vt: b(3),
                    ie: b(4),
                    isub: b(5),
                    pre: b(6),
                    fin: b(7),
                    free: b(8),
                    ov2: b(9),
                });
            }
        }
    }
    out
}

/// Ràng buộc của đầu vào hợp lệ (3.4, A.7 `valid`).
fn valid(c: &Combo) -> bool {
    let v = c.vp || c.vt;
    !(!c.txt && c.vt
        || !c.skd && (c.vp || c.vt)
        || c.ie && !c.isub
        || !v && !c.ie && c.isub
        || !c.txt && !c.ie && !c.vp
        || !c.txt && !c.isub)
}

/// Cài đặt thủ tục trên đầu vào trừu tượng, theo trình tự 3.6: (kết cục, số lần dựng, cỡ target). `fx`: `E* ≠ ∅`
/// (bảng D-B): không làm phẳng.
fn procedure(c: &Combo, fx: bool) -> (Kind, u8, Size) {
    if c.o == 0 || !c.skd || !c.vp && !c.txt {
        return (Kind::Cull, 0, Size::No);
    }
    if c.o == 2 && c.sh != 2 && !fx {
        return (Kind::Flatten, 1, Size::No);
    }
    if (c.vp || c.vt) && !c.pre {
        return (Kind::Fallback, 1, Size::No);
    }
    if c.ie {
        return (Kind::Cull, 1, Size::No);
    }
    match (c.isub, c.fin) {
        (true, true) => (Kind::Acquire, 1, Size::V),
        (true, false) => (Kind::Fallback, 1, Size::No),
        (false, true) => (Kind::Acquire, 2, Size::VPrime),
        (false, false) => (Kind::Fallback, 2, Size::No),
    }
}

fn inputs(c: &Combo, fx: bool) -> Inputs {
    Inputs {
        opacity: [OpacityClass::Zero, OpacityClass::Partial, OpacityClass::One][usize::from(c.o)],
        shape: [ShapeClass::None, ShapeClass::GridRect, ShapeClass::Other][usize::from(c.sh)],
        skd: c.skd,
        v_p: c.vp,
        text: c.txt,
        v_t: c.vt,
        ink_empty: c.ie,
        ink_inside: c.isub,
        pre_ok: c.pre,
        fin_ok: c.fin,
        effects: fx,
    }
}

fn kind_of(outcome: Outcome) -> Kind {
    match outcome {
        Outcome::Cull => Kind::Cull,
        Outcome::Flatten => Kind::Flatten,
        Outcome::Fallback => Kind::Fallback,
        Outcome::Acquire => Kind::Acquire,
    }
}

fn size_of(target: TargetSize) -> Size {
    match target {
        TargetSize::None => Size::No,
        TargetSize::V => Size::V,
        TargetSize::Rebuilt => Size::VPrime,
    }
}

/// PRNG splitmix64, seed cố định (không thêm phụ thuộc).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Số nguyên trong `[lo, hi)`.
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % (hi - lo) as u64) as i64
    }

    fn chance(&mut self, p: f64) -> bool {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64 <= p
    }
}

/// Hộp nửa mở `(x0, y0, x1, y1)` của test (không dùng `PixelBox` trong phép tính của tham chiếu).
type B = (i64, i64, i64, i64);

fn inter(a: Option<B>, b: Option<B>) -> Option<B> {
    let (a, b) = (a?, b?);
    let r = (a.0.max(b.0), a.1.max(b.1), a.2.min(b.2), a.3.min(b.3));
    (r.0 < r.2 && r.1 < r.3).then_some(r)
}

fn hull(a: Option<B>, b: Option<B>) -> Option<B> {
    match (a, b) {
        (None, x) | (x, None) => x,
        (Some(a), Some(b)) => Some((a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))),
    }
}

fn inside(inner: Option<B>, outer: Option<B>) -> bool {
    match (inner, outer) {
        (None, _) => true,
        (Some(_), None) => false,
        (Some(i), Some(o)) => o.0 <= i.0 && o.1 <= i.1 && i.2 <= o.2 && i.3 <= o.3,
    }
}

fn area(b: Option<B>) -> i64 {
    b.map_or(0, |b| (b.2 - b.0) * (b.3 - b.1))
}

/// Một ca hình học (A.7 `gen`).
#[derive(Debug, Clone, Copy)]
struct Case {
    o: u8,
    sh: u8,
    /// `S`; `None` khi không hình (cả mặt phẳng).
    s: Option<B>,
    k: Option<B>,
    d: B,
    ep: Option<B>,
    et: Option<B>,
    ink: Option<B>,
    txt: bool,
    cap_pre: i64,
    cap_fin: i64,
    /// Lề `ins` (trái, trên, phải, dưới) và gốc neo của lớp có hiệu ứng (D-B); `None`: `E* = ∅`.
    fx: Option<(B, (i64, i64))>,
}

fn rbox(rng: &mut Rng, p_none: f64) -> Option<B> {
    if rng.chance(p_none) {
        return None;
    }
    let (x0, y0) = (rng.range(0, 15), rng.range(0, 15));
    Some((x0, y0, rng.range(x0 + 1, 17), rng.range(y0 + 1, 17)))
}

fn subbox(rng: &mut Rng, b: Option<B>) -> Option<B> {
    let b = b?;
    if rng.chance(0.2) {
        return None;
    }
    let (x0, y0) = (rng.range(b.0, b.2), rng.range(b.1, b.3));
    Some((
        x0,
        y0,
        rng.range(x0 + 1, b.2 + 1),
        rng.range(y0 + 1, b.3 + 1),
    ))
}

fn gen_case(rng: &mut Rng) -> Case {
    let txt = rng.chance(0.5);
    let ep = rbox(rng, 0.25);
    let et = if txt { rbox(rng, 0.1) } else { None };
    // Mực của lá đã chứng minh nằm trong `E_p`; mực chữ có thể ra ngoài ước lượng `E_t`.
    let mut ink = subbox(rng, ep);
    if txt {
        ink = hull(ink, rbox(rng, 0.2));
    }
    let sh = rng.range(0, 3) as u8;
    // Hình có hộp pixel khác rỗng (hình hợp lệ luôn có cạnh dương).
    let s = if sh == 0 { None } else { rbox(rng, 0.0) };
    let o = match rng.range(0, 10) {
        0 => 0,
        1..=6 => 1,
        _ => 2,
    };
    let cap_pre = [0, 4, 16, 64, 1000][rng.range(0, 5) as usize];
    let cap_fin = cap_pre - [0, 0, 2, 8, 64][rng.range(0, 5) as usize];
    Case {
        o,
        sh,
        s,
        k: rbox(rng, 0.1),
        d: (0, 0, 16, 16),
        ep,
        et,
        ink,
        txt,
        cap_pre,
        cap_fin,
        fx: None,
    }
}

/// Ca có hiệu ứng: lề ngẫu nhiên 0..=6 mỗi phía (gồm cả bốn lề 0: bóng sắc không dịch), gốc neo ngẫu nhiên, trần theo
/// diện tích `T` (bội 64).
fn gen_effect_case(rng: &mut Rng) -> Case {
    let mut inset = || rng.range(0, 7);
    let ins = (inset(), inset(), inset(), inset());
    let anchor = (rng.range(-9, 10), rng.range(-9, 10));
    let case = gen_case(rng);
    Case {
        cap_pre: case.cap_pre * 4,
        cap_fin: case.cap_fin * 4,
        fx: Some((ins, anchor)),
        ..case
    }
}

/// `T` của 3.4 tính riêng: `(V ⊕ ins) ∩ (KD ⊕ swap(ins))` nới từng cạnh ra lưới 8 px quanh gốc neo, từng pixel một.
fn target_of(v: Option<B>, kd: Option<B>, (l, t, r, b): B, (ax, ay): (i64, i64)) -> Option<B> {
    let grow = |x: Option<B>, l, t, r, b| x.map(|x: B| (x.0 - l, x.1 - t, x.2 + r, x.3 + b));
    let (mut x0, mut y0, mut x1, mut y1) = inter(grow(v, l, t, r, b), grow(kd, r, b, l, t))?;
    while (x0 - ax) % 8 != 0 {
        x0 -= 1;
    }
    while (y0 - ay) % 8 != 0 {
        y0 -= 1;
    }
    while (x1 - ax) % 8 != 0 {
        x1 += 1;
    }
    while (y1 - ay) % 8 != 0 {
        y1 += 1;
    }
    Some((x0, y0, x1, y1))
}

/// Cài đặt thủ tục thứ hai, đi thẳng trên hình học theo 3.4/3.6 (A.7 `proc`, `fixed=True`).
fn geometric(c: &Case) -> (Kind, u8, Option<B>) {
    if c.o == 0 {
        return (Kind::Cull, 0, None);
    }
    let s = c.s.unwrap_or((i64::MIN, i64::MIN, i64::MAX, i64::MAX));
    // `KD ⊕ swap(ins)`: nội dung ngoài clip vẫn góp vào pixel thấy khi bộ lọc tràn (D-B); không hiệu ứng: `KD`.
    let kd = inter(c.k, Some(c.d));
    let reach = match c.fx {
        Some(((l, t, r, b), _)) => kd.map(|k| (k.0 - r, k.1 - b, k.2 + l, k.3 + t)),
        None => kd,
    };
    let Some(skd) = inter(Some(s), reach) else {
        return (Kind::Cull, 0, None);
    };
    // Diện tích target của vùng nội dung `v`.
    let cost = |v: Option<B>| match c.fx {
        Some((ins, anchor)) => area(target_of(v, kd, ins, anchor)),
        None => area(v),
    };
    let vp = inter(c.ep, Some(skd));
    let vt = inter(c.et, Some(skd));
    if vp.is_none() && !c.txt {
        return (Kind::Cull, 0, None);
    }
    if c.o == 2 && c.sh != 2 && c.fx.is_none() {
        return (Kind::Flatten, 1, None);
    }
    let v = hull(vp, vt);
    let i = inter(c.ink, Some(skd));
    if v.is_some() && cost(v) > c.cap_pre {
        return (Kind::Fallback, 1, None);
    }
    if i.is_none() {
        return (Kind::Cull, 1, None);
    }
    if inside(i, v) {
        return if cost(v) <= c.cap_fin {
            (Kind::Acquire, 1, v)
        } else {
            (Kind::Fallback, 1, None)
        };
    }
    let v2 = inter(hull(v, i), Some(skd));
    if cost(v2) <= c.cap_fin {
        (Kind::Acquire, 2, v2)
    } else {
        (Kind::Fallback, 2, None)
    }
}

fn pixel(b: B) -> PixelBox {
    PixelBox::new(b.0, b.1, b.2, b.3).expect("hộp khác rỗng")
}

fn tuple(b: PixelBox) -> B {
    (b.x0, b.y0, b.x1, b.y1)
}

fn box_area(b: PixelBox) -> i64 {
    (b.x1 - b.x0) * (b.y1 - b.y0)
}

/// Chạy `decide` như bộ vẽ sẽ gọi (đầu module): giai đoạn A, kiểm `V`, dựng, giai đoạn B, kiểm target, dựng lại,
/// giai đoạn C. Ngân sách của ca là trần diện tích của hai lần kiểm.
fn driven(c: &Case) -> (Kind, u8, Option<B>) {
    let shape = match (c.sh, c.s) {
        (0, _) | (_, None) => LayerShapeBox::None,
        (1, Some(s)) => LayerShapeBox::GridRect(pixel(s)),
        (_, Some(s)) => LayerShapeBox::Other(Some(pixel(s))),
    };
    let mut facts = LayerFacts {
        bounds: ContentBounds {
            proven: c.ep.map(pixel),
            text_estimate: c.et.map(pixel),
            has_text: c.txt,
        },
        ink: Ink::NotBuilt,
        opacity: [OpacityClass::Zero, OpacityClass::Partial, OpacityClass::One][usize::from(c.o)],
        shape,
        clip: c.k.map(pixel),
        target: Some(pixel(c.d)),
        pre_ok: true,
        fin_ok: true,
        rebuilt: None,
        effects: c.fx.map(|(ins, _)| {
            let [left, top, right, bottom] = [ins.0, ins.1, ins.2, ins.3].map(|v| v as u32);
            Insets {
                left,
                top,
                right,
                bottom,
            }
        }),
    };
    // Diện tích target như bộ vẽ sẽ kiểm: `V` khi không hiệu ứng, `T` khi có.
    let kd = c.k.map(pixel).and_then(|k| k.intersect(pixel(c.d)));
    let cost = |v: PixelBox| match (facts.effects, c.fx) {
        (Some(insets), Some((_, anchor))) => box_area(
            effect_target(v, kd.expect("KD khác rỗng"), insets, anchor).expect("V khác rỗng"),
        ),
        _ => box_area(v),
    };
    let v = match decide(&facts) {
        Step::Cull => return (Kind::Cull, 0, None),
        Step::Flatten => return (Kind::Flatten, 1, None),
        Step::Fallback => return (Kind::Fallback, 1, None),
        Step::Build { v } => v,
        other => panic!("giai đoạn A trả {other:?}"),
    };
    if let Some(v) = v
        && cost(v) > c.cap_pre
    {
        facts.pre_ok = false;
        assert_eq!(decide(&facts), Step::Fallback, "L5 sau khi kiểm V thất bại");
        return (Kind::Fallback, 1, None);
    }
    facts.ink = Ink::Built(c.ink.map(pixel));
    match decide(&facts) {
        Step::Cull => (Kind::Cull, 1, None),
        Step::Acquire { rect } => {
            assert_eq!(Some(rect), v, "L7 cấp đúng V");
            if cost(rect) <= c.cap_fin {
                (Kind::Acquire, 1, Some(tuple(rect)))
            } else {
                facts.fin_ok = false;
                assert_eq!(decide(&facts), Step::Fallback, "L8");
                (Kind::Fallback, 1, None)
            }
        }
        Step::Rebuild { v2 } => {
            facts.rebuilt = Some(v2);
            let Step::Acquire { rect } = decide(&facts) else {
                panic!("giai đoạn C với fin_ok phải cấp V'");
            };
            assert_eq!(rect, v2, "L9 cấp đúng V'");
            if cost(rect) <= c.cap_fin {
                (Kind::Acquire, 2, Some(tuple(rect)))
            } else {
                facts.fin_ok = false;
                assert_eq!(decide(&facts), Step::Fallback, "L10");
                (Kind::Fallback, 2, None)
            }
        }
        other => panic!("giai đoạn B trả {other:?}"),
    }
}

#[test]
fn layer_decision_table_exhaustive() {
    // Phần 1: vét cạn mọi tổ hợp thô (A.7: 3 × 3 × 2^10 = 9.216), kể cả tổ hợp vi phạm ràng buộc.
    let all = combos();
    assert_eq!(all.len(), 9216);
    let mut per_row = std::collections::BTreeMap::<Row, usize>::new();
    let mut valid_count = 0;
    for c in &all {
        let i = inputs(c, false);
        let hits: Vec<Row> = ROWS
            .iter()
            .filter(|r| (r.when)(&i))
            .map(|r| r.row)
            .collect();
        assert_eq!(hits.len(), 1, "tổ hợp {c:?} khớp {hits:?}");
        let spec = row(&i);
        assert_eq!(spec.row, hits[0]);
        assert_eq!(
            (kind_of(spec.outcome), spec.builds, size_of(spec.target)),
            procedure(c, false),
            "tổ hợp {c:?}, dòng {:?}",
            spec.row
        );
        // Hai đầu vào phụ không đổi dòng (chúng không là đầu vào của bảng).
        let _ = (c.free, c.ov2);
        if valid(c) {
            valid_count += 1;
            *per_row.entry(spec.row).or_default() += 1;
        }
    }
    // Số của A.7: 2.448 tổ hợp hợp lệ, phân bố theo dòng.
    assert_eq!(valid_count, 2448);
    let expected = [
        (Row::L1, 816),
        (Row::L2, 288),
        (Row::L3, 96),
        (Row::L4, 416),
        (Row::L5, 352),
        (Row::L6, 192),
        (Row::L7, 64),
        (Row::L8, 64),
        (Row::L9, 80),
        (Row::L10, 80),
    ];
    assert_eq!(per_row.into_iter().collect::<Vec<_>>(), expected);
    // Mỗi dòng có giai đoạn đúng với cột "Giai đoạn" của D-L.
    let phases: Vec<Phase> = ROWS.iter().map(|r| r.phase).collect();
    assert_eq!(
        phases,
        [
            Phase::A,
            Phase::A,
            Phase::A,
            Phase::A,
            Phase::A,
            Phase::B,
            Phase::B,
            Phase::B,
            Phase::C,
            Phase::C
        ]
    );

    // Phần 2: 100.000 ca hình học, `decide` qua các giai đoạn so với cài đặt thủ tục trên hình học.
    let mut rng = Rng(20_261_220);
    let mut seen = std::collections::BTreeMap::<(Kind, u8), usize>::new();
    for n in 0..100_000 {
        let case = gen_case(&mut rng);
        let expected = geometric(&case);
        assert_eq!(driven(&case), expected, "ca {n}: {case:?}");
        *seen.entry((expected.0, expected.1)).or_default() += 1;
    }
    println!("MEASURED layer_decide random outcomes {seen:?}");
    // Mọi kết cục của bảng đều được gặp (L1–L3, L4, L5, L6, L7, L8, L9, L10).
    for key in [
        (Kind::Cull, 0),
        (Kind::Flatten, 1),
        (Kind::Fallback, 1),
        (Kind::Cull, 1),
        (Kind::Acquire, 1),
        (Kind::Acquire, 2),
        (Kind::Fallback, 2),
    ] {
        assert!(
            seen.get(&key).copied().unwrap_or(0) > 0,
            "không gặp {key:?}"
        );
    }
}

/// `V` là hộp bao của `V_p ∪ V_t` sau khi giao `SKD`, không phải `(E_p ∪ E_t) ∩ SKD` (PL-50, 3.4): hai phần nằm hai bên
/// clip cho `V = ∅`, nên lớp không chữ bị cull ở giai đoạn A thay vì dựng.
#[test]
fn layer_bounds_are_the_hull_of_clipped_parts() {
    let facts = LayerFacts {
        bounds: ContentBounds {
            proven: Some(pixel((0, 0, 2, 2))),
            text_estimate: Some(pixel((10, 10, 12, 12))),
            has_text: true,
        },
        ink: Ink::NotBuilt,
        opacity: OpacityClass::Partial,
        shape: LayerShapeBox::None,
        clip: Some(pixel((4, 4, 8, 8))),
        target: Some(pixel((0, 0, 16, 16))),
        pre_ok: true,
        fin_ok: true,
        rebuilt: None,
        effects: None,
    };
    let g = facts.geometry();
    assert_eq!((g.v_p, g.v_t, g.v), (None, None, None));
    // Có chữ: dựng với `V = ∅` (hộp dựng `W = SKD`).
    assert_eq!(decide(&facts), Step::Build { v: None });
    let no_text = LayerFacts {
        bounds: ContentBounds {
            text_estimate: None,
            has_text: false,
            ..facts.bounds
        },
        ..facts
    };
    assert_eq!(decide(&no_text), Step::Cull, "L3");
}

/// D-B (WP-BLUR 3.6): D-L với `E* ≠ ∅`. Vét cạn lại mọi tổ hợp thô: vẫn đúng một dòng, không bao giờ L4 (làm phẳng bỏ
/// mất hiệu ứng), mọi dòng khác như D-L. Rồi 100.000 ca hình học với `SKD_fx = S ∩ (KD ⊕ swap(ins))` và ngân sách tính
/// trên `T`.
#[test]
fn effect_decision_table_exhaustive() {
    for c in &combos() {
        let i = inputs(c, true);
        let hits: Vec<Row> = ROWS
            .iter()
            .filter(|r| (r.when)(&i))
            .map(|r| r.row)
            .collect();
        assert_eq!(hits.len(), 1, "tổ hợp {c:?} khớp {hits:?}");
        assert_ne!(hits[0], Row::L4, "tổ hợp {c:?}");
        let spec = row(&i);
        assert_eq!(
            (kind_of(spec.outcome), spec.builds, size_of(spec.target)),
            procedure(c, true),
            "tổ hợp {c:?}, dòng {:?}",
            spec.row
        );
    }
    let mut rng = Rng(20_261_222);
    let mut seen = std::collections::BTreeMap::<(Kind, u8), usize>::new();
    // Ca mà nội dung chỉ nằm ngoài `KD` nhưng bộ lọc kéo vào: D-L cắt bỏ, D-B phải dựng.
    let mut only_reached = 0;
    for n in 0..100_000 {
        let case = gen_effect_case(&mut rng);
        let expected = geometric(&case);
        assert_eq!(driven(&case), expected, "ca {n}: {case:?}");
        *seen.entry((expected.0, expected.1)).or_default() += 1;
        let plain = geometric(&Case { fx: None, ..case });
        only_reached += usize::from(plain == (Kind::Cull, 0, None) && expected.0 == Kind::Acquire);
    }
    println!("MEASURED effect_decide random outcomes {seen:?}, only_reached {only_reached}");
    for key in [
        (Kind::Cull, 0),
        (Kind::Fallback, 1),
        (Kind::Cull, 1),
        (Kind::Acquire, 1),
        (Kind::Acquire, 2),
        (Kind::Fallback, 2),
    ] {
        assert!(seen.contains_key(&key), "không gặp {key:?}");
    }
    assert!(!seen.contains_key(&(Kind::Flatten, 1)));
    assert!(only_reached > 0);
}
