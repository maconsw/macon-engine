//! Oracle 2 và Oracle 4 của bộ ngẫu nhiên (WP-PATH b7, 6.4; CPU, cùng bộ sinh, `offset = 0`): số vòng quấn và khoảng
//! cách tới đường tâm làm phẳng ở `τ_o` theo đúng khoảng an toàn của 6.4; lưới tô bội ≤ 1; lưới nét: in phần trăm mẫu
//! bội > 1. Tách khỏi `random.rs` ở b7 fix4 (chỉ dời mã, không đổi logic); hàm hình học dùng chung (làm phẳng, khoảng
//! cách, số vòng quấn) là `pub(super)` cho Oracle 1 và nhãn hình của bộ sinh.

use super::*;

/// Đường con đã làm phẳng của oracle (pixel `f64`).
pub(super) struct Sub {
    pub(super) points: Vec<[f64; 2]>,
    pub(super) closed: bool,
}

impl Sub {
    /// Các đoạn; `close_all`: đóng ngầm cả đường con mở (luật tô).
    pub(super) fn segments(
        &self,
        close_all: bool,
    ) -> impl Iterator<Item = ([f64; 2], [f64; 2])> + '_ {
        let n = self.points.len();
        let closing = (self.closed || close_all) && n > 1;
        (0..n.saturating_sub(1))
            .map(|i| (self.points[i], self.points[i + 1]))
            .chain(closing.then(|| (self.points[n - 1], self.points[0])))
    }
}

fn norm(v: [f64; 2]) -> f64 {
    v[0].hypot(v[1])
}

fn second_difference(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    norm([a[0] - 2.0 * b[0] + c[0], a[1] - 2.0 * b[1] + c[1]])
}

/// Pixel của điểm dp: nhân `scale` bằng `f32` như `Path::prepare`.
fn to_pixel(p: [f32; 2], scale: f32) -> [f64; 2] {
    [f64::from(p[0] * scale), f64::from(p[1] * scale)]
}

/// Làm phẳng `segs` ở `scale` với sai số ≤ `tolerance` px (cận đạo hàm bậc hai, chia đều), độc lập với lyon.
pub(super) fn flatten(segs: &[Seg], scale: f32, tolerance: f64) -> Vec<Sub> {
    let mut subs: Vec<Sub> = Vec::new();
    let mut last = [0.0; 2];
    for s in segs {
        match *s {
            Seg::Move(p) => {
                last = to_pixel(p, scale);
                subs.push(Sub {
                    points: vec![last],
                    closed: false,
                });
            }
            Seg::Line(p) => {
                last = to_pixel(p, scale);
                subs.last_mut().expect("move").points.push(last);
            }
            Seg::Quad(c, p) => {
                let (p0, p1, p2) = (last, to_pixel(c, scale), to_pixel(p, scale));
                let n = (second_difference(p0, p1, p2) / (4.0 * tolerance))
                    .sqrt()
                    .ceil()
                    .max(1.0) as usize;
                let sub = subs.last_mut().expect("move");
                for i in 1..=n {
                    let t = i as f64 / n as f64;
                    sub.points.push(lerp(lerp(p0, p1, t), lerp(p1, p2, t), t));
                }
                last = p2;
            }
            Seg::Cubic(c1, c2, p) => {
                let (p0, p1) = (last, to_pixel(c1, scale));
                let (p2, p3) = (to_pixel(c2, scale), to_pixel(p, scale));
                let m = second_difference(p0, p1, p2).max(second_difference(p1, p2, p3));
                let n = (6.0 * m / (8.0 * tolerance)).sqrt().ceil().max(1.0) as usize;
                let sub = subs.last_mut().expect("move");
                for i in 1..=n {
                    let t = i as f64 / n as f64;
                    let (a, b, c) = (lerp(p0, p1, t), lerp(p1, p2, t), lerp(p2, p3, t));
                    sub.points.push(lerp(lerp(a, b, t), lerp(b, c, t), t));
                }
                last = p3;
            }
            Seg::Close => {
                if let Some(sub) = subs.last_mut() {
                    sub.closed = true;
                    // Đoạn vẽ sau `close` bắt đầu lại từ điểm đầu của đường con vừa đóng (`PathBuilder`).
                    last = sub.points[0];
                }
            }
        }
    }
    subs
}

pub(super) fn segment_distance(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (ax, ay) = (b[0] - a[0], b[1] - a[1]);
    let len2 = ax * ax + ay * ay;
    let t = if len2 > 0.0 {
        (((p[0] - a[0]) * ax + (p[1] - a[1]) * ay) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p[0] - a[0] - t * ax).hypot(p[1] - a[1] - t * ay)
}

pub(super) fn distance_to(subs: &[Sub], p: [f64; 2], close_all: bool) -> f64 {
    subs.iter()
        .flat_map(|sub| sub.segments(close_all))
        .map(|(a, b)| segment_distance(p, a, b))
        .fold(f64::INFINITY, f64::min)
}

/// Số vòng quấn của các đường con (đóng ngầm) quanh `p`.
pub(super) fn winding(subs: &[Sub], p: [f64; 2]) -> i32 {
    let mut w = 0;
    for (a, b) in subs.iter().flat_map(|sub| sub.segments(true)) {
        let cross = (b[0] - a[0]) * (p[1] - a[1]) - (p[0] - a[0]) * (b[1] - a[1]);
        if a[1] <= p[1] {
            if b[1] > p[1] && cross > 0.0 {
                w += 1;
            }
        } else if b[1] <= p[1] && cross < 0.0 {
            w -= 1;
        }
    }
    w
}

/// Hộp bao `[x0, y0, x1, y1]` (pixel, `offset = 0`) của lưới và của các điểm path (đầu mút và điểm điều khiển) nới
/// **cả** bề rộng nét `w·scale` mỗi phía (gấp đôi nửa bề rộng mà nét phủ quanh đường tâm: dư cho đầu nét vuông,
/// `w/2·√2`; mũi miter dài hơn nằm trong lưới): lưới rỗng (hình con) vẫn có vùng mẫu, và lưới thiếu tam giác vẫn bị so.
/// Đích của Oracle 2 đi từ gốc tới góc dưới phải (phần toạ độ âm không có mẫu để so).
fn layer_bounds(layer: &Layer, mesh: &Mesh, scale: f32) -> [f64; 4] {
    let reach = match layer.style {
        PathStyle::Stroke(s) => f64::from(s.width * scale),
        PathStyle::Fill(_) => 0.0,
    };
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    let mut add = |p: [f64; 2], r: f64| {
        b = [
            b[0].min(p[0] - r),
            b[1].min(p[1] - r),
            b[2].max(p[0] + r),
            b[3].max(p[1] + r),
        ];
    };
    for p in &mesh.positions {
        add([f64::from(p[0]), f64::from(p[1])], 0.0);
    }
    for s in &layer.segs {
        match *s {
            Seg::Move(p) | Seg::Line(p) => add(to_pixel(p, scale), reach),
            Seg::Quad(c, p) => {
                add(to_pixel(c, scale), reach);
                add(to_pixel(p, scale), reach);
            }
            Seg::Cubic(c1, c2, p) => {
                add(to_pixel(c1, scale), reach);
                add(to_pixel(c2, scale), reach);
                add(to_pixel(p, scale), reach);
            }
            Seg::Close => {}
        }
    }
    b
}

/// Phán quyết của Oracle 2 cho một lớp (6.4): path làm phẳng ở `τ_o`, khoảng an toàn, vùng loại quanh đầu mút gốc (nét
/// không `Round/Round`, `w × miter_limit`) và quanh đường con độ dài 0 (`w`).
struct Judge {
    subs: Vec<Sub>,
    margin: f64,
    stroke: bool,
    rule: FillRule,
    round: bool,
    width: f64,
    reach: f64,
    corners: Vec<[f64; 2]>,
    dots: Vec<[f64; 2]>,
}

impl Judge {
    fn new(layer: &Layer, mesh: &Mesh, raster: &Raster, scale: f32) -> Self {
        let max_coord = mesh
            .positions
            .iter()
            .flatten()
            .fold(0.0_f32, |m, v| m.max(v.abs()));
        let rho = f64::from(max_coord) * 2.0_f64.powi(-23);
        let tol = f64::from(effective_tolerance(layer.path.pixel_extent(scale)));
        let (stroke, rule, width, miter) = match layer.style {
            PathStyle::Stroke(s) => (
                true,
                FillRule::NonZero,
                f64::from(s.width * scale),
                f64::from(s.miter_limit),
            ),
            PathStyle::Fill(rule) => (false, rule, 0.0, 0.0),
        };
        let margin =
            if stroke { 2.0 * tol } else { tol } + ORACLE_TOLERANCE + raster.max_reach_px() + rho;
        let subs = flatten(&layer.segs, scale, ORACLE_TOLERANCE);
        let dots = subs
            .iter()
            .filter(|s| s.points.len() > 1 && s.points.iter().all(|p| *p == s.points[0]))
            .map(|s| s.points[0])
            .collect();
        let corners = layer
            .segs
            .iter()
            .filter_map(|s| match *s {
                Seg::Move(p) | Seg::Line(p) | Seg::Quad(_, p) | Seg::Cubic(_, _, p) => {
                    Some(to_pixel(p, scale))
                }
                Seg::Close => None,
            })
            .collect();
        Self {
            subs,
            margin,
            stroke,
            rule,
            round: layer.round(),
            width,
            reach: width * miter,
            corners,
            dots,
        }
    }

    /// `None`: mẫu trong khoảng an toàn hay vùng loại (chỉ đếm). `Some((oracle nói trong, khoảng cách tới biên))`.
    fn verdict(&self, p: [f64; 2]) -> Option<(bool, f64)> {
        let within = |points: &[[f64; 2]], r: f64| {
            points.iter().any(|c| norm([p[0] - c[0], p[1] - c[1]]) <= r)
        };
        let (inside, distance) = if self.stroke {
            if (!self.round && within(&self.corners, self.reach)) || within(&self.dots, self.width)
            {
                return None;
            }
            let d = distance_to(&self.subs, p, false);
            (d <= self.width / 2.0, d - self.width / 2.0)
        } else {
            let w = winding(&self.subs, p);
            let inside = match self.rule {
                FillRule::NonZero => w != 0,
                FillRule::EvenOdd => w % 2 != 0,
            };
            (inside, distance_to(&self.subs, p, true))
        };
        (distance.abs() > self.margin).then_some((inside, distance))
    }
}

/// Danh tính một mẫu lệch của Oracle 2: `(chỉ số scale, ca, lớp, chế độ 0 Off / 1 X4, x, y, chỉ số mẫu, lưới phủ mẫu)`.
/// `lưới phủ = true`: lưới phủ mà oracle nói ngoài; `false`: oracle nói trong mà lưới không phủ.
type MismatchId = (usize, usize, usize, u8, u32, u32, usize, bool);

/// Mẫu lệch của Oracle 2.
struct Mismatch {
    id: MismatchId,
    round: bool,
    text: String,
}

/// Mẫu lệch đã biết của Oracle 2 trên nét `Round/Round` của bộ sinh b7, đo ở b7 (cùng phát hiện lyon của b1 fix1, chưa
/// sửa), theo danh tính từng mẫu ([`MismatchId`]), mỗi danh tính một lần. Đúng đa tập, không nới: một mẫu lệch mới, một
/// mẫu đã ghi biến mất, một danh tính lặp, hay một mẫu đổi chỗ trong cùng lớp và cùng chiều đều đỏ
/// ([`check_known_mismatches`]).
const KNOWN_ROUND_STROKE_MISMATCHES: [MismatchId; 22] = [
    (0, 419, 0, 1, 112, 17, 0, true),
    (0, 419, 0, 1, 112, 17, 2, true),
    (1, 45, 0, 1, 73, 52, 2, true),
    (1, 236, 0, 0, 24, 52, 0, true),
    (1, 236, 0, 1, 21, 46, 1, true),
    (1, 245, 0, 0, 44, 42, 0, true),
    (1, 245, 0, 0, 49, 38, 0, true),
    (1, 245, 0, 1, 86, 61, 1, true),
    (3, 4, 0, 0, 8, 79, 0, true),
    (3, 4, 0, 0, 17, 67, 0, true),
    (3, 4, 0, 1, 14, 66, 2, true),
    (3, 4, 0, 1, 15, 81, 3, true),
    (3, 4, 0, 1, 16, 68, 2, true),
    (3, 4, 0, 1, 16, 76, 0, true),
    (3, 4, 0, 1, 19, 73, 1, true),
    (3, 4, 0, 1, 19, 74, 2, true),
    (3, 4, 0, 1, 22, 75, 0, true),
    (3, 301, 0, 0, 100, 106, 0, true),
    (3, 301, 0, 1, 97, 106, 0, true),
    (3, 301, 0, 1, 98, 129, 0, true),
    (3, 301, 0, 1, 99, 106, 1, true),
    // Chiều ngược của phát hiện b1: mẫu cách biên −0,1218 px (khoảng an toàn 0,1156 px) mà lưới không phủ.
    (3, 375, 2, 1, 247, 41, 1, false),
];

/// So mẫu lệch `found` với `known` theo danh tính, như **đa tập** (không theo số lượng gộp): Oracle 2 bốc mẫu có hoàn
/// lại nên một danh tính có thể xuất hiện nhiều lần, và số lần đó là một phần của kết quả tất định. `Err` liệt kê mọi
/// danh tính có số lần khác nhau: `(danh tính, số lần tìm thấy, số lần đã ghi)`.
fn check_known_mismatches(found: &[MismatchId], known: &[MismatchId]) -> Result<(), String> {
    let mut counts = BTreeMap::<MismatchId, (usize, usize)>::new();
    for &id in found {
        counts.entry(id).or_default().0 += 1;
    }
    for &id in known {
        counts.entry(id).or_default().1 += 1;
    }
    let differ: Vec<(MismatchId, usize, usize)> = counts
        .into_iter()
        .filter(|(_, (f, k))| f != k)
        .map(|(id, (f, k))| (id, f, k))
        .collect();
    if differ.is_empty() {
        return Ok(());
    }
    Err(format!(
        "mẫu lệch Round/Round khác đa tập đã ghi ở {} danh tính (danh tính, số lần tìm thấy, số lần đã ghi): {differ:?}",
        differ.len()
    ))
}

/// Oracle 2 và Oracle 4 (6.4) trên mọi lớp hợp lệ của bộ sinh (4 scale × 500 ca, `offset = 0`, lưới của cache):
/// - Oracle 2: ngoài khoảng an toàn (tô `tol + τ_o + r + ρ`, nét `2·tol + τ_o + r + ρ`) lưới phủ mẫu ⇔ oracle nói
///   trong. Tô mọi luật và nét không `Round/Round` trên polyline (chỉ mẫu cách mọi đầu mút gốc hơn `w × miter_limit`)
///   khớp 100 %; nét không `Round/Round` có đường cong không so (như b1: mỗi bước làm phẳng là một chỗ nối). Nét
///   `Round/Round` lệch đúng tập [`KNOWN_ROUND_STROKE_MISMATCHES`] (phát hiện lyon đã ghi ở b1 fix1; không nới).
/// - Oracle 4: lưới tô bội ≤ 1 ở mọi mẫu (I-P8 ở `offset = 0`); lưới nét: in phần trăm mẫu bội > 1, không cổng.
#[test]
fn random_meshes_match_the_winding_oracle() {
    let started = Instant::now();
    let (mut compared, mut skipped, mut left_out, mut meshes) =
        (0_usize, 0_usize, 0_usize, 0_usize);
    let (mut stroke_covered, mut stroke_overlap, mut fill_covered) = (0_usize, 0_usize, 0_usize);
    let mut bad: Vec<Mismatch> = Vec::new();
    let mut overlaps: Vec<String> = Vec::new();
    for scale_index in 0..golden_cpu::SCALES.len() {
        let scale = golden_cpu::SCALES[scale_index].0;
        for index in 0..CASES_PER_SCALE {
            let case = generate(scale_index, index);
            let mut rng = Rng::new(case_seed(scale_index, index) ^ 0x0a1e_0a1e);
            for (li, layer) in case.layers.iter().enumerate().filter(|(_, l)| l.valid) {
                let mesh =
                    mesh_for(layer, scale).unwrap_or_else(|e| panic!("{e}: {}", case.describe()));
                let bounds = layer_bounds(layer, &mesh, scale);
                let target = Target::new(
                    bounds[2].max(1.0).ceil() as u32 + 2,
                    bounds[3].max(1.0).ceil() as u32 + 2,
                );
                let raster = Raster::from_mesh(&mesh, target);
                let mult = [
                    raster.multiplicity(Mode::Msaa4),
                    raster.multiplicity(Mode::Aliased),
                ];
                meshes += 1;
                let stroke = matches!(layer.style, PathStyle::Stroke(_));
                if stroke {
                    stroke_covered += mult[0].iter().filter(|&&m| m > 0).count();
                    stroke_overlap += mult[0].iter().filter(|&&m| m > 1).count();
                } else {
                    fill_covered += mult[0].iter().filter(|&&m| m > 0).count();
                    let over = mult
                        .each_ref()
                        .map(|m| m.iter().filter(|&&c| c > 1).count());
                    if over != [0, 0] {
                        overlaps.push(format!(
                            "{scale_index}:{index} lớp {li}: mẫu bội > 1 [X4, Off] {over:?}; {}",
                            case.describe()
                        ));
                    }
                }
                if stroke && !layer.round() && layer.curved() {
                    left_out += 1;
                    continue;
                }
                let judge = Judge::new(layer, &mesh, &raster, scale);
                // Mẫu trong hộp bao của lưới và của path (nới 2 px), trong đích.
                let clamp = |v: f64, hi: u32| (v.max(0.0) as u32).min(hi - 1);
                let (x0, x1) = (
                    clamp(bounds[0] - 2.0, target.width),
                    clamp(bounds[2] + 2.0, target.width),
                );
                let (y0, y1) = (
                    clamp(bounds[1] - 2.0, target.height),
                    clamp(bounds[3] + 2.0, target.height),
                );
                for _ in 0..ORACLE_SAMPLES {
                    let mode = if rng.chance(0.8) {
                        Mode::Msaa4
                    } else {
                        Mode::Aliased
                    };
                    let x = x0 + rng.below((x1 - x0 + 1) as usize) as u32;
                    let y = y0 + rng.below((y1 - y0 + 1) as usize) as u32;
                    let s = rng.below(mode.count());
                    let o = mode.offsets()[s];
                    let nodes = path_ref::NODES as f64;
                    let p = [
                        f64::from(x) + o[0] as f64 / nodes,
                        f64::from(y) + o[1] as f64 / nodes,
                    ];
                    let Some((inside, distance)) = judge.verdict(p) else {
                        skipped += 1;
                        continue;
                    };
                    compared += 1;
                    let m = mult[usize::from(mode == Mode::Aliased)]
                        [(y as usize * target.width as usize + x as usize) * mode.count() + s];
                    if (m > 0) != inside {
                        bad.push(Mismatch {
                            id: (
                                scale_index,
                                index,
                                li,
                                u8::from(mode == Mode::Msaa4),
                                x,
                                y,
                                s,
                                m > 0,
                            ),
                            round: layer.round(),
                            text: format!(
                                "{scale_index}:{index} lớp {li} {} ({x}, {y}) mẫu {s}: oracle {inside}, bội {m}, cách \
                                 biên {distance:.4} (khoảng {:.4}); {}",
                                mode.name(),
                                judge.margin,
                                case.describe()
                            ),
                        });
                    }
                }
            }
        }
    }
    let pct = |a: usize, b: usize| 100.0 * a as f64 / b.max(1) as f64;
    eprintln!(
        "MEASURED path-random-oracle2 seed=0x{SEED:x} meshes={meshes} compared={compared} skipped={skipped} \
         left_out_curved_non_round_strokes={left_out} mismatches={} seconds={:.1}",
        bad.len(),
        started.elapsed().as_secs_f64()
    );
    eprintln!(
        "MEASURED path-random-oracle4 fill_overlap_meshes={} fill_covered_x4={fill_covered} stroke_overlap_x4={stroke_overlap}/{stroke_covered} \
         ({:.3} %)",
        overlaps.len(),
        pct(stroke_overlap, stroke_covered)
    );
    let first = |list: &[&Mismatch]| {
        list.iter()
            .take(5)
            .map(|b| b.text.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    };
    let other: Vec<&Mismatch> = bad.iter().filter(|b| !b.round).collect();
    assert!(
        other.is_empty(),
        "seed 0x{SEED:x}: {} mẫu lệch ở tô hay nét không Round/Round:\n{}",
        other.len(),
        first(&other)
    );
    let round: Vec<&Mismatch> = bad.iter().filter(|b| b.round).collect();
    let mut found: Vec<MismatchId> = round.iter().map(|b| b.id).collect();
    found.sort_unstable();
    // Tóm tắt theo lớp và chiều (như b7), rồi danh tính đầy đủ.
    let mut per_layer = BTreeMap::<(usize, usize, usize), [usize; 2]>::new();
    for id in &found {
        per_layer.entry((id.0, id.1, id.2)).or_default()[usize::from(!id.7)] += 1;
    }
    eprintln!("MEASURED path-random-round-stroke-mismatches {per_layer:?}");
    eprintln!(
        "MEASURED path-random-round-stroke-mismatch-ids n={} {found:?}",
        found.len()
    );
    let holes: Vec<&Mismatch> = round.iter().copied().filter(|b| !b.id.7).collect();
    let verdict = check_known_mismatches(&found, &KNOWN_ROUND_STROKE_MISMATCHES);
    assert!(
        verdict.is_ok(),
        "seed 0x{SEED:x}: {}\n{}\nmẫu trong nét mà lưới không phủ:\n{}",
        verdict.as_ref().err().map_or("", String::as_str),
        first(&round),
        first(&holes)
    );
    assert!(
        overlaps.is_empty(),
        "seed 0x{SEED:x}: {} lưới tô có mẫu bội > 1 (I-P8 ở offset 0):\n{}",
        overlaps.len(),
        overlaps[..overlaps.len().min(5)].join("\n")
    );
    assert!(compared > 300_000, "{compared} mẫu so");
}

/// So mẫu lệch Oracle 2 theo danh tính: đổi một mẫu đã ghi bằng mẫu khác **cùng lớp, cùng chiều** (số lượng theo lớp và
/// chiều không đổi) vẫn đỏ; thêm, bớt một mẫu cũng đỏ; cùng tập khác thứ tự thì qua.
#[test]
fn known_mismatches_compare_identities_not_counts() {
    let known = [
        (1, 45, 0, 1, 10, 20, 2, true),
        (1, 45, 0, 1, 11, 20, 0, true),
        (3, 375, 2, 0, 40, 41, 0, false),
    ];
    let mut reordered = known;
    reordered.reverse();
    assert_eq!(check_known_mismatches(&reordered, &known), Ok(()));
    let mut swapped = known;
    swapped[0] = (1, 45, 0, 1, 12, 20, 2, true);
    assert!(
        check_known_mismatches(&swapped, &known).is_err(),
        "đổi chỗ cùng lớp, cùng chiều"
    );
    let mut moved = known;
    moved[1].6 = 3;
    assert!(
        check_known_mismatches(&moved, &known).is_err(),
        "đổi chỉ số mẫu"
    );
    assert!(
        check_known_mismatches(&known[..2], &known).is_err(),
        "thiếu một mẫu"
    );
    let extra = [known[0], known[1], known[2], (0, 1, 0, 0, 1, 1, 0, true)];
    assert!(
        check_known_mismatches(&extra, &known).is_err(),
        "thừa một mẫu"
    );
}

/// So đa tập (Oracle 2 bốc mẫu có hoàn lại nên một danh tính có thể lặp): khác số lần xuất hiện là lỗi, và thông báo nêu
/// danh tính cùng hai số lần (review pathb7-r2 mục 8: `[A, A]` so với `[A]` từng báo "thừa [], thiếu []").
#[test]
fn known_mismatches_report_count_differences() {
    let a = (1, 45, 0, 1, 10, 20, 2, true);
    let b = (3, 375, 2, 0, 40, 41, 0, false);
    // `Ok` thành chuỗi rỗng: phép `contains` dưới đây đỏ ở `assert!`.
    let twice = check_known_mismatches(&[a, a, b], &[a, b])
        .err()
        .unwrap_or_default();
    assert!(
        twice.contains(&format!("({a:?}, 2, 1)")),
        "A hai lần, đã ghi một lần: {twice:?}"
    );
    assert!(!twice.contains(&format!("{b:?}")), "B khớp số lần: {twice}");
    let once = check_known_mismatches(&[a], &[a, a])
        .err()
        .unwrap_or_default();
    assert!(
        once.contains(&format!("({a:?}, 1, 2)")),
        "A một lần, đã ghi hai lần: {once:?}"
    );
    assert_eq!(check_known_mismatches(&[b, a, a], &[a, b, a]), Ok(()));
}
