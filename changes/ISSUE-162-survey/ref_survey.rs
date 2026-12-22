//! Khảo sát ISSUE-162 (tạm, không thuộc crate): đo lưới tô chồng. `apply.py` chép tệp này thành
//! `src/graphics/path_ref/tests/survey162.rs` trong một BẢN CHÉP của cây.
//!
//! Đơn vị "nút" là 1/256 px. "Nút chồng" là nút được từ hai tam giác phủ (luật top-left). Mô hình độ dịch: lưới đã
//! snap dời nguyên khối một số nguyên nút, nên mẫu `o` ở độ dịch `k` đọc nút `o − k` (mod 256).

use super::*;
use crate::display_list::{DisplayList, PathPrimitive};
use crate::geometry::{Color, Size};
use crate::graphics::msaa::Msaa;
use crate::graphics::path::{Mesh, survey162 as d};
use crate::offscreen::{OffscreenConfig, OffscreenRenderer};

/// Seed thứ `s` (0..10) là `SEED_BASE + s × SEED_STEP`; `s = 0` là đúng 2.000 lưới của test I-P8.
const SEED_BASE: u64 = 0x5eed_b100_f111;
const SEED_STEP: u64 = 0x1_0000_0001;
const SEEDS: u64 = 10;
const CASES_PER_SEED: usize = 2000;
const UI_SEED: u64 = 0x162;
const UI_CASES: usize = 16000;
/// Năm độ dịch (nút) để đếm mẫu mất/thêm của một biến thể so với lưới hiện nay, chỉ `X4`.
const DIFF_SHIFTS: [[i64; 2]; 5] = [[0, 0], [85, -85], [26, -26], [-154, 179], [1, 64]];
const UI_NAMES: [&str; 8] = [
    "tron",
    "vanh_khuyen",
    "bo_goc",
    "sao",
    "dau_tich",
    "mui_ten",
    "trai_tim",
    "bieu_do",
];

type Tri = [[i64; 2]; 3];
type Case = (usize, Vec<Seg>, FillRule, f32);

fn random_cases() -> Vec<Case> {
    let mut shapes = Vec::new();
    for seed in 0..SEEDS {
        let mut rng = Rng(SEED_BASE + seed * SEED_STEP);
        for case in 0..CASES_PER_SEED {
            let lattice = rng.chance(0.5);
            let segs = shifted(&random_shape(&mut rng, case % 6, lattice, true), 2.0);
            let rule = if rng.chance(0.5) {
                FillRule::NonZero
            } else {
                FillRule::EvenOdd
            };
            let scale = SCALE_CHOICES[rng.below(4)];
            shapes.push((case % 6, segs, rule, scale));
        }
    }
    shapes
}

/// Tám loại hình kiểu UI (thứ tự [`UI_NAMES`]), tâm 22..30 dp, bán kính 3..18 dp.
fn ui_shape(rng: &mut Rng, kind: usize) -> (Vec<Seg>, FillRule) {
    let (cx, cy) = (rng.range(22.0, 30.0), rng.range(22.0, 30.0));
    let r = rng.range(3.0, 18.0);
    let g = |x: f64, y: f64| grid([cx + r * x, cy + r * y], false);
    let poly = |ps: &[(f64, f64)]| {
        let mut s: Vec<Seg> = ps
            .iter()
            .enumerate()
            .map(|(i, p)| {
                if i == 0 {
                    Seg::Move(g(p.0, p.1))
                } else {
                    Seg::Line(g(p.0, p.1))
                }
            })
            .collect();
        s.push(Seg::Close);
        s
    };
    let circle = |q: f64| {
        let c = 0.552_284_75 * q;
        vec![
            Seg::Move(g(q, 0.0)),
            Seg::Cubic(g(q, c), g(c, q), g(0.0, q)),
            Seg::Cubic(g(-c, q), g(-q, c), g(-q, 0.0)),
            Seg::Cubic(g(-q, -c), g(-c, -q), g(0.0, -q)),
            Seg::Cubic(g(c, -q), g(q, -c), g(q, 0.0)),
            Seg::Close,
        ]
    };
    match kind {
        0 => (circle(1.0), FillRule::NonZero),
        1 => {
            let mut s = circle(1.0);
            s.extend(circle(rng.range(0.5, 0.95)));
            (s, FillRule::EvenOdd)
        }
        2 => {
            let (w, h, q) = (1.0, rng.range(0.4, 1.0), rng.range(0.05, 0.35));
            let c = q * (1.0 - 0.552_284_75);
            let s = vec![
                Seg::Move(g(-w + q, -h)),
                Seg::Line(g(w - q, -h)),
                Seg::Cubic(g(w - c, -h), g(w, -h + c), g(w, -h + q)),
                Seg::Line(g(w, h - q)),
                Seg::Cubic(g(w, h - c), g(w - c, h), g(w - q, h)),
                Seg::Line(g(-w + q, h)),
                Seg::Cubic(g(-w + c, h), g(-w, h - c), g(-w, h - q)),
                Seg::Line(g(-w, -h + q)),
                Seg::Cubic(g(-w, -h + c), g(-w + c, -h), g(-w + q, -h)),
                Seg::Close,
            ];
            (s, FillRule::NonZero)
        }
        3 => {
            let a0 = rng.range(0.0, TAU);
            let p: Vec<_> = (0..5)
                .map(|i| {
                    let a = a0 + TAU * (i * 2 % 5) as f64 / 5.0;
                    (a.cos(), a.sin())
                })
                .collect();
            (poly(&p), FillRule::NonZero)
        }
        4 => {
            let p = [
                (-0.8, 0.0),
                (-0.6, -0.2),
                (-0.25, 0.15),
                (0.6, -0.7),
                (0.8, -0.5),
                (-0.25, 0.55),
            ];
            (poly(&p), FillRule::NonZero)
        }
        5 => {
            let b = rng.range(0.0, TAU);
            let (c, s) = (b.cos(), b.sin());
            let p: Vec<_> = [
                (-1.0, -0.2),
                (0.2, -0.2),
                (0.2, -0.6),
                (1.0, 0.0),
                (0.2, 0.6),
                (0.2, 0.2),
                (-1.0, 0.2),
            ]
            .iter()
            .map(|&(x, y): &(f64, f64)| (x * c - y * s, x * s + y * c))
            .collect();
            (poly(&p), FillRule::NonZero)
        }
        6 => {
            let s = vec![
                Seg::Move(g(0.0, 0.9)),
                Seg::Cubic(g(-1.4, 0.0), g(-0.7, -1.0), g(0.0, -0.4)),
                Seg::Cubic(g(0.7, -1.0), g(1.4, 0.0), g(0.0, 0.9)),
                Seg::Close,
            ];
            (s, FillRule::NonZero)
        }
        // Vùng dưới đường biểu đồ: 40 điểm.
        _ => {
            let mut p: Vec<_> = (0..40)
                .map(|i| (-1.0 + 2.0 * i as f64 / 39.0, rng.range(-1.0, 0.6)))
                .collect();
            p.extend([(1.0, 1.0), (-1.0, 1.0)]);
            (poly(&p), FillRule::NonZero)
        }
    }
}

fn ui_cases() -> Vec<Case> {
    let mut rng = Rng(UI_SEED);
    (0..UI_CASES)
        .map(|i| {
            let (s, r) = ui_shape(&mut rng, i % 8);
            (i % 8, s, r, SCALE_CHOICES[rng.below(4)])
        })
        .collect()
}

fn verts(m: &Mesh) -> Vec<[i64; 2]> {
    m.positions
        .iter()
        .map(|p| [snap(f64::from(p[0])), snap(f64::from(p[1]))])
        .collect()
}

/// Khoảng `[lo, hi]` nút x mà tam giác xoay dương phủ ở hàng `y` (luật top-left).
fn row(t: &Tri, y: i64) -> Option<(i64, i64)> {
    let (mut lo, mut hi) = (i64::MIN, i64::MAX);
    for k in 0..3 {
        let (a, b) = (t[k], t[(k + 1) % 3]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let c = dx * (y - a[1]);
        if dy == 0 {
            if !(c > 0 || (c == 0 && dx > 0)) {
                return None;
            }
        } else if dy < 0 {
            lo = lo.max(a[0] - c.div_euclid(-dy));
        } else {
            hi = hi.min(a[0] - (-c).div_euclid(dy) - 1);
        }
    }
    (lo <= hi).then_some((lo, hi))
}

fn separated(a: &Tri, b: &Tri) -> bool {
    let sep = |a: &Tri, b: &Tri| {
        (0..3).any(|k| {
            b.iter()
                .all(|&p| edge_function(a[k], a[(k + 1) % 3], p) <= 0)
        })
    };
    sep(a, b) || sep(b, a)
}

/// Diện tích giao (px²) của hai tam giác `f64`.
fn inter_area(a: [[f64; 2]; 3], b: [[f64; 2]; 3]) -> f64 {
    let cross = |a: [f64; 2], b: [f64; 2], p: [f64; 2]| {
        (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
    };
    let pos = |t: [[f64; 2]; 3]| {
        if cross(t[0], t[1], t[2]) < 0.0 {
            [t[0], t[2], t[1]]
        } else {
            t
        }
    };
    let (a, b) = (pos(a), pos(b));
    let mut poly = a.to_vec();
    for k in 0..3 {
        let (u, v) = (b[k], b[(k + 1) % 3]);
        let mut out = Vec::new();
        for i in 0..poly.len() {
            let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
            let (dp, dq) = (cross(u, v, p), cross(u, v, q));
            if dp >= 0.0 {
                out.push(p);
            }
            if (dp > 0.0 && dq < 0.0) || (dp < 0.0 && dq > 0.0) {
                let t = dp / (dp - dq);
                out.push([p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])]);
            }
        }
        poly = out;
        if poly.len() < 3 {
            return 0.0;
        }
    }
    (1..poly.len() - 1)
        .map(|i| cross(poly[0], poly[i], poly[i + 1]))
        .sum::<f64>()
        .abs()
        / 2.0
}

/// Một cặp tam giác giao nhau sau snap.
struct Pair {
    i: usize,
    j: usize,
    /// Số nút cả hai cùng phủ (có thể bằng 0).
    nodes: u64,
    /// Số nút chồng mà số vòng quấn của lưới chưa lọc có trị tuyệt đối ≤ 1 (chồng do tam giác lật), lấy ở nút giữa hàng.
    fold: u64,
    maxw: i64,
    pre: f64,
    post: f64,
    /// Một nút chồng (giữa hàng đầu tiên).
    at: Option<[i64; 2]>,
}

#[derive(Default)]
struct Found {
    pairs: Vec<Pair>,
    nodes: u64,
    fold: u64,
    /// Số cặp chồng theo pha `(y % 256) × 256 + x % 256`; rỗng nếu không có nút chồng.
    phase: Vec<u16>,
}

/// Tam giác xoay dương kèm dấu gốc sau snap.
fn signed_tris(m: &Mesh) -> Vec<(Tri, i64)> {
    let v = verts(m);
    m.indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter_map(|t| {
            let q = t.map(|i| v[i as usize]);
            let s = edge_function(q[0], q[1], q[2]).signum() as i64;
            Some((oriented(q)?, s))
        })
        .collect()
}

/// (số tam giác phủ nút `p`, số vòng quấn tại `p`).
fn cover(tris: &[(Tri, i64)], p: [i64; 2]) -> (usize, i64) {
    tris.iter()
        .filter(|(t, _)| inside_oriented(*t, p))
        .fold((0, 0), |(n, w), t| (n + 1, w + t.1))
}

/// Mọi cặp tam giác chồng sau snap của `m`; `raw`: lưới trước lọc (để phân loại chồng do lật).
fn find(m: &Mesh, raw: Option<&Mesh>) -> Found {
    let v = verts(m);
    let mut tris: Vec<(usize, Tri, [i64; 4])> = m
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .enumerate()
        .filter_map(|(k, t)| {
            let t = oriented(t.map(|i| v[i as usize]))?;
            let x = t.map(|p| p[0]);
            let y = t.map(|p| p[1]);
            let bb = [
                *x.iter().min()?,
                *x.iter().max()?,
                *y.iter().min()?,
                *y.iter().max()?,
            ];
            Some((k, t, bb))
        })
        .collect();
    tris.sort_by_key(|t| t.2[0]);
    let raw_tris = raw.map_or_else(Vec::new, signed_tris);
    let mut out = Found::default();
    for a in 0..tris.len() {
        for b in a + 1..tris.len() {
            let (ta, tb) = (&tris[a], &tris[b]);
            if tb.2[0] >= ta.2[1] {
                break;
            }
            if ta.2[2].max(tb.2[2]) >= ta.2[3].min(tb.2[3]) || separated(&ta.1, &tb.1) {
                continue;
            }
            let mut p = Pair {
                i: ta.0,
                j: tb.0,
                nodes: 0,
                fold: 0,
                maxw: 0,
                pre: 0.0,
                post: 0.0,
                at: None,
            };
            for y in ta.2[2].max(tb.2[2])..=ta.2[3].min(tb.2[3]) {
                let (Some(r), Some(s)) = (row(&ta.1, y), row(&tb.1, y)) else {
                    continue;
                };
                let (lo, hi) = (r.0.max(s.0), r.1.min(s.1));
                if lo > hi {
                    continue;
                }
                let n = hi - lo + 1;
                p.nodes += n as u64;
                p.maxw = p.maxw.max(n);
                let mid = [(lo + hi).div_euclid(2), y];
                p.at.get_or_insert(mid);
                if !raw_tris.is_empty() && cover(&raw_tris, mid).1.abs() <= 1 {
                    p.fold += n as u64;
                }
                if out.phase.is_empty() {
                    out.phase = vec![0; 65536];
                }
                for x in lo..=hi {
                    let k = (y.rem_euclid(256) * 256 + x.rem_euclid(256)) as usize;
                    out.phase[k] = out.phase[k].saturating_add(1);
                }
            }
            let f = |k: usize| {
                [0, 1, 2].map(|c| m.positions[m.indices[3 * k + c] as usize].map(f64::from))
            };
            p.pre = inter_area(f(p.i), f(p.j));
            let g = |t: &Tri| t.map(|q| q.map(|c| c as f64 / 256.0));
            p.post = inter_area(g(&ta.1), g(&tb.1));
            out.nodes += p.nodes;
            out.fold += p.fold;
            out.pairs.push(p);
        }
    }
    out
}

/// Số mẫu chồng khi dịch lưới `k` nút.
fn at_shift(f: &Found, k: [i64; 2], mode: Mode) -> usize {
    if f.phase.is_empty() {
        return 0;
    }
    mode.offsets()
        .iter()
        .map(|o| {
            let (x, y) = ((o[0] - k[0]).rem_euclid(256), (o[1] - k[1]).rem_euclid(256));
            f.phase[(y * 256 + x) as usize] as usize
        })
        .sum()
}

#[derive(Default, Clone, Copy)]
struct Phases {
    /// Phần độ dịch (trên 256 × 256) có ít nhất một mẫu chồng, theo [`Mode::ALL`].
    p: [f64; 2],
    /// Số mẫu chồng nhiều nhất ở một độ dịch.
    worst: [usize; 2],
    zero: [bool; 2],
}

fn phases(f: &Found) -> Phases {
    let mut out = Phases::default();
    if f.phase.is_empty() {
        return out;
    }
    for (i, mode) in Mode::ALL.into_iter().enumerate() {
        out.zero[i] = at_shift(f, [0, 0], mode) > 0;
        let mut n = 0;
        for y in 0..256 {
            for x in 0..256 {
                let c = at_shift(f, [x, y], mode);
                n += usize::from(c > 0);
                out.worst[i] = out.worst[i].max(c);
            }
        }
        out.p[i] = n as f64 / 65536.0;
    }
    out
}

#[derive(Default, Clone, Copy)]
struct Acc {
    meshes: usize,
    /// Lưới có ít nhất một nút chồng, tức chồng ở ít nhất một độ dịch.
    hit: usize,
    p: [f64; 2],
    pmax: [f64; 2],
    worst: [usize; 2],
    zero: [usize; 2],
    nodes: u64,
    fold: u64,
    /// Mẫu phủ của lưới hiện nay, mẫu mất, mẫu thêm ([`DIFF_SHIFTS`], `X4`).
    base: usize,
    lost: usize,
    added: usize,
}

impl Acc {
    fn add(&mut self, f: &Found, ph: &Phases, diff: [usize; 3]) {
        self.meshes += 1;
        self.hit += usize::from(f.nodes > 0);
        for i in 0..2 {
            self.p[i] += ph.p[i];
            self.pmax[i] = self.pmax[i].max(ph.p[i]);
            self.worst[i] = self.worst[i].max(ph.worst[i]);
            self.zero[i] += usize::from(ph.zero[i]);
        }
        self.nodes += f.nodes;
        self.fold += f.fold;
        self.base += diff[0];
        self.lost += diff[1];
        self.added += diff[2];
    }

    fn merge(&mut self, o: &Acc) {
        self.meshes += o.meshes;
        self.hit += o.hit;
        for i in 0..2 {
            self.p[i] += o.p[i];
            self.pmax[i] = self.pmax[i].max(o.pmax[i]);
            self.worst[i] = self.worst[i].max(o.worst[i]);
            self.zero[i] += o.zero[i];
        }
        self.nodes += o.nodes;
        self.fold += o.fold;
        self.base += o.base;
        self.lost += o.lost;
        self.added += o.added;
    }

    fn line(&self, name: &str) {
        let n = self.meshes.max(1) as f64;
        println!(
            "S162 {name}: luoi={} chong={} P[X4,Off]=[{:.3e},{:.3e}] Pmax=[{:.4},{:.4}] mau_xau_nhat={:?} dich0={:?} nut={} nut_do_lat={} mau={} mat={} them={}",
            self.meshes,
            self.hit,
            self.p[0] / n,
            self.p[1] / n,
            self.pmax[0],
            self.pmax[1],
            self.worst,
            self.zero,
            self.nodes,
            self.fold,
            self.base,
            self.lost,
            self.added
        );
    }
}

fn samples(m: &Mesh, k: [i64; 2], t: Target) -> Vec<u16> {
    let p: Vec<[f64; 2]> = m
        .positions
        .iter()
        .map(|p| {
            [
                f64::from(p[0]) + 4.0 + k[0] as f64 / 256.0,
                f64::from(p[1]) + 4.0 + k[1] as f64 / 256.0,
            ]
        })
        .collect();
    Raster::from_pixels(&p, &m.indices, t).multiplicity(Mode::Msaa4)
}

/// [mẫu phủ của `base`, mẫu mất, mẫu thêm] của `m`.
fn diff(base: &Mesh, m: &Mesh) -> [usize; 3] {
    let t = mesh_target(base);
    let t = Target::new(t.width + 8, t.height + 8);
    let same = base.positions == m.positions && base.indices == m.indices;
    let mut out = [0; 3];
    for k in DIFF_SHIFTS {
        let a = samples(base, k, t);
        out[0] += a.iter().filter(|&&c| c > 0).count();
        if same {
            continue;
        }
        for (x, y) in a.iter().zip(&samples(m, k, t)) {
            out[1] += usize::from(*x > 0 && *y == 0);
            out[2] += usize::from(*x == 0 && *y > 0);
        }
    }
    out
}

fn filtered(m: Option<Mesh>) -> Option<Mesh> {
    let mut m = m?;
    d::filter(&mut m);
    Some(m)
}

const VARIANTS: [&str; 5] = [
    "V0_nay",
    "V1_khong_loc",
    "V2_lam_tron_vao",
    "A_to_lai_khi_bo",
    "Ap_to_lai_khi_chong",
];
/// Chỉ số của A trong [`VARIANTS`].
const A: usize = 3;
/// Số lượt tô lại tối đa của A+.
const ROUNDS: usize = 4;

#[derive(Default)]
struct Part {
    acc: [Vec<Acc>; 5],
    /// Riêng các lưới mà bộ lọc có bỏ tam giác (tức được A tô lại).
    refilled_v0: Acc,
    refilled_a: Acc,
    errors: usize,
    plus_meshes: usize,
    plus_rounds: usize,
    notes: Vec<String>,
}

fn one(part: &mut Part, index: usize, (kind, segs, rule, scale): &Case) {
    let Some(path) = build(segs) else { return };
    let Some(raw) = d::raw(&path, *rule, *scale, MESH_TOLERANCE) else {
        part.errors += 1;
        return;
    };
    let v0 = filtered(Some(raw.clone())).unwrap();
    let dropped = raw.indices.len() != v0.indices.len();
    let v2 = filtered(d::snapped_input(&path, *rule, *scale, MESH_TOLERANCE));
    let refilled = d::refill(&raw, MESH_TOLERANCE);
    let (Some(v2), Some(mut re)) = (v2, refilled) else {
        part.errors += 1;
        return;
    };
    let a = if dropped {
        filtered(Some(re.clone())).unwrap()
    } else {
        v0.clone()
    };
    let mut plus = v0.clone();
    let mut rounds = 0;
    while rounds < ROUNDS && find(&plus, None).nodes > 0 {
        plus = filtered(Some(re.clone())).unwrap();
        re = d::refill(&re, MESH_TOLERANCE).unwrap();
        rounds += 1;
    }
    part.plus_meshes += usize::from(rounds > 0);
    part.plus_rounds = part.plus_rounds.max(rounds);
    for (v, m) in [&v0, &raw, &v2, &a, &plus].into_iter().enumerate() {
        let f = find(m, (v == 0).then_some(&raw));
        let ph = phases(&f);
        // Có nút chồng khi và chỉ khi có độ dịch cho mẫu chồng.
        assert_eq!(f.nodes > 0, ph.p != [0.0, 0.0], "lưới {index}");
        let df = if v == 0 { diff(&v0, &v0) } else { diff(&v0, m) };
        part.acc[v][*kind].add(&f, &ph, df);
        if dropped && v == 0 {
            part.refilled_v0.add(&f, &ph, df);
        }
        if dropped && v == A {
            part.refilled_a.add(&f, &ph, df);
        }
        // Lưới hiện nay có chồng không giải thích được bằng tam giác lật, hay A còn chồng.
        if (v == 0 && f.nodes > f.fold) || (v == A && f.nodes > 0) {
            let pre = f.pairs.iter().map(|p| p.pre).fold(0.0, f64::max);
            let post = f.pairs.iter().map(|p| p.post).fold(0.0, f64::max);
            let w = f.pairs.iter().map(|p| p.maxw).max().unwrap_or(0);
            part.notes.push(format!(
                "{} luoi {index} loai {kind} {rule:?} scale {scale} bo={} nut={} nut_do_lat={} rong={w}/256 dt_truoc={pre:.3e} dt_sau={post:.3e} P[X4,Off]=[{:.5},{:.5}]",
                VARIANTS[v],
                (raw.indices.len() - v0.indices.len()) / 3,
                f.nodes,
                f.fold,
                ph.p[0],
                ph.p[1]
            ));
        }
    }
}

fn survey(shapes: &[Case], names: &[&str], tag: &str) {
    let n = shapes.len().div_ceil(8);
    let parts: Vec<Part> = std::thread::scope(|s| {
        let hs: Vec<_> = shapes
            .chunks(n)
            .enumerate()
            .map(|(c, chunk)| {
                s.spawn(move || {
                    let mut part = Part {
                        acc: std::array::from_fn(|_| vec![Acc::default(); names.len()]),
                        ..Part::default()
                    };
                    for (i, case) in chunk.iter().enumerate() {
                        one(&mut part, c * n + i, case);
                    }
                    part
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for (v, variant) in VARIANTS.iter().enumerate() {
        let mut all = Acc::default();
        for (k, name) in names.iter().enumerate() {
            let mut a = Acc::default();
            for p in &parts {
                a.merge(&p.acc[v][k]);
            }
            if v == 0 {
                a.line(&format!("{tag} {variant} {name}"));
            }
            all.merge(&a);
        }
        all.line(&format!("{tag} {variant} TONG"));
    }
    let (mut v0, mut a) = (Acc::default(), Acc::default());
    for p in &parts {
        v0.merge(&p.refilled_v0);
        a.merge(&p.refilled_a);
    }
    v0.line(&format!("{tag} CHI_LUOI_TO_LAI V0_nay"));
    a.line(&format!("{tag} CHI_LUOI_TO_LAI A"));
    println!(
        "S162 {tag} loi={} Ap_so_luoi_to_lai={} Ap_so_luot_nhieu_nhat={}",
        parts.iter().map(|p| p.errors).sum::<usize>(),
        parts.iter().map(|p| p.plus_meshes).sum::<usize>(),
        parts.iter().map(|p| p.plus_rounds).max().unwrap_or(0)
    );
    for note in parts.iter().flat_map(|p| &p.notes) {
        println!("S162 {tag} {note}");
    }
}

#[test]
fn s2_random() {
    let names = ["loai0", "loai1", "loai2", "loai3", "loai4", "loai5"];
    survey(&random_cases(), &names, "NGAU_NHIEN");
}

#[test]
fn s3_ui() {
    survey(&ui_cases(), &UI_NAMES, "UI");
}

/// Ba ca đã ghi ở `KNOWN_ODD_OFFSET_OVERLAPS`.
#[test]
fn s1_known_cases() {
    let cases = fill_cases();
    let mut by_phase = Vec::new();
    for c in &cases {
        let Some(m) = &c.mesh else { continue };
        let f = find(m, None);
        for (k, o) in ODD_OFFSETS.iter().enumerate() {
            let s = crate::graphics::path::offset_pixels(pt(o[0], o[1]), 1.0)
                .map(|v| (v * 256.0) as i64);
            let n = Mode::ALL.map(|mode| at_shift(&f, s, mode));
            if n != [0, 0] {
                by_phase.push((c.case, k, n));
            }
        }
    }
    println!("S162 theo_pha={by_phase:?} da_biet={KNOWN_ODD_OFFSET_OVERLAPS:?}");
    for (case, _, _) in KNOWN_ODD_OFFSET_OVERLAPS {
        let c = &cases[case];
        let path = build(&c.segs).unwrap();
        let raw = d::raw(&path, c.rule, c.scale, MESH_TOLERANCE).unwrap();
        let m = c.mesh.as_ref().unwrap();
        let f = find(m, Some(&raw));
        let ph = phases(&f);
        println!(
            "S162 ca {case}: tam_giac_tho={} sau_loc={} nut={} nut_do_lat={} P[X4,Off]=[{:.4},{:.4}] dich0={:?}",
            raw.indices.len() / 3,
            m.indices.len() / 3,
            f.nodes,
            f.fold,
            ph.p[0],
            ph.p[1],
            ph.zero
        );
        let (all, kept) = (signed_tris(&raw), signed_tris(m));
        for p in &f.pairs {
            let at = p.at.map(|at| {
                let (drawn, winding) = cover(&all, at);
                (drawn, winding, cover(&kept, at).0)
            });
            println!(
                "S162   cap ({}, {}) nut={} rong={}/256 dt_truoc={:.3e} dt_sau={:.4e} (boi_tho, so_vong, boi_sau_loc)={at:?}",
                p.i, p.j, p.nodes, p.maxw, p.pre, p.post
            );
        }
    }
}

fn encode_srgb(l: f64) -> i64 {
    let s = if l <= 0.003_130_8 {
        12.92 * l
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round() as i64
}

#[derive(Default)]
struct GpuTally {
    renders: usize,
    /// Lần vẽ mà CPU dự đoán có pixel đậm hơn do chồng.
    cpu_bad: usize,
    /// Lần vẽ mà GPU (alpha 0,5) lệch quá 1 mã so với hình không chồng.
    gpu_bad: usize,
    agree: usize,
    /// Pixel GPU lệch quá 1 mã so với dự đoán CÓ tính chồng (alpha 0,5) và so với độ phủ (alpha 1).
    half_miss: usize,
    one_miss: usize,
}

/// Vẽ `path` ở độ dịch `k` nút (cộng `base` px) bằng llvmpipe và so với tham chiếu CPU của cùng lưới.
#[allow(clippy::too_many_arguments)]
fn gpu_one(
    r: &mut OffscreenRenderer,
    mesh: &Mesh,
    path: &Path,
    rule: FillRule,
    scale: f32,
    mode: Mode,
    base: f64,
    k: [i64; 2],
    tally: &mut GpuTally,
    print: bool,
) {
    let px = k.map(|v| base + v as f64 / 256.0);
    let off = pt(
        (px[0] / f64::from(scale)) as f32,
        (px[1] / f64::from(scale)) as f32,
    );
    assert_eq!(crate::graphics::path::offset_pixels(off, scale), px);
    let mut img = |a: f32| {
        let mut list = DisplayList::new();
        let black = Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a,
        };
        list.push_path(PathPrimitive::fill(path.clone(), rule, black).with_offset(off));
        let white = Color {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 1.0,
        };
        r.render(&list, Size::new(100.0, 100.0), scale, white, None)
            .expect("render")
    };
    let (half, one) = (img(0.5), img(1.0));
    let t = Target::new(half.width, half.height);
    let positions: Vec<[f64; 2]> = mesh
        .positions
        .iter()
        .map(|p| [f64::from(p[0]) + px[0], f64::from(p[1]) + px[1]])
        .collect();
    let mult = Raster::from_pixels(&positions, &mesh.indices, t).multiplicity(mode);
    let n = mode.count();
    let (mut cpu_bad, mut gpu_bad) = (false, false);
    for y in 0..half.height {
        for x in 0..half.width {
            let s = &mult[(y * half.width + x) as usize * n..][..n];
            let mean = |f: &dyn Fn(u16) -> f64| s.iter().map(|&m| f(m)).sum::<f64>() / n as f64;
            let clean = encode_srgb(mean(&|m| if m > 0 { 0.5 } else { 1.0 }));
            let overlapped = encode_srgb(mean(&|m| 0.5_f64.powi(i32::from(m))));
            let solid = encode_srgb(mean(&|m| if m > 0 { 0.0 } else { 1.0 }));
            let (h, o) = (
                i64::from(half.pixel(x, y)[0]),
                i64::from(one.pixel(x, y)[0]),
            );
            cpu_bad |= (overlapped - clean).abs() > 1;
            gpu_bad |= (h - clean).abs() > 1;
            tally.half_miss += usize::from((h - overlapped).abs() > 1);
            tally.one_miss += usize::from((o - solid).abs() > 1);
            if print && (h - clean).abs() > 1 {
                let covered = s.iter().filter(|&&m| m > 0).count();
                println!(
                    "S162   pixel ({x}, {y}) phu={covered}/{n} alpha1={o} alpha05_khong_chong={clean} alpha05_GPU={h} alpha05_CPU_co_chong={overlapped}"
                );
            }
        }
    }
    tally.renders += 1;
    tally.cpu_bad += usize::from(cpu_bad);
    tally.gpu_bad += usize::from(gpu_bad);
    tally.agree += usize::from(cpu_bad == gpu_bad);
}

fn gpu(msaa: Msaa) -> OffscreenRenderer {
    let config = OffscreenConfig::new()
        .with_prefer_software(true)
        .with_msaa(msaa);
    OffscreenRenderer::new(config).expect("gpu")
}

impl GpuTally {
    fn line(&self, name: &str) {
        println!(
            "S162 GPU {name}: lan_ve={} CPU_du_doan_chong={} GPU_thay_chong={} khop={} pixel_lech_du_doan_alpha05={} pixel_lech_do_phu_alpha1={}",
            self.renders, self.cpu_bad, self.gpu_bad, self.agree, self.half_miss, self.one_miss
        );
    }
}

/// GPU: ba ca đã biết ở độ dịch đã ghi và ở nhiều độ dịch khác; các lưới ngẫu nhiên chồng ngay ở độ dịch 0.
#[test]
fn s4_gpu() {
    let cases = fill_cases();
    let modes = [(Mode::Msaa4, Msaa::X4), (Mode::Aliased, Msaa::Off)];
    assert_eq!(Mode::ALL[0].count(), 4);
    let zero: Vec<(usize, Case, Mesh, [bool; 2])> = random_cases()
        .into_iter()
        .enumerate()
        .filter_map(|(i, c)| {
            let path = build(&c.1)?;
            let mesh = filtered(d::raw(&path, c.2, c.3, MESH_TOLERANCE))?;
            let f = find(&mesh, None);
            let z = Mode::ALL.map(|mode| at_shift(&f, [0, 0], mode) > 0);
            (z != [false, false]).then_some((i, c, mesh, z))
        })
        .collect();
    for (mi, (mode, msaa)) in modes.into_iter().enumerate() {
        let mut r = gpu(msaa);
        println!("S162 GPU adapter={} {msaa:?}", r.adapter_name());
        for (case, k, want) in KNOWN_ODD_OFFSET_OVERLAPS {
            let c = &cases[case];
            let path = build(&c.segs).unwrap();
            let mesh = c.mesh.as_ref().unwrap();
            let shift = [ODD_OFFSETS[k][0], ODD_OFFSETS[k][1]]
                .map(|v| (f64::from(v) * 256.0).round() as i64);
            println!(
                "S162 GPU ca {case} {msaa:?} dich{k} mong_doi_mau={}",
                want[mi]
            );
            let mut at = GpuTally::default();
            gpu_one(
                &mut r, mesh, &path, c.rule, c.scale, mode, 4.0, shift, &mut at, true,
            );
            at.line(&format!("ca {case} {msaa:?} dich_da_ghi"));
            // 64 độ dịch giả ngẫu nhiên (đa số sạch), rồi tối đa 64 độ dịch CPU dự đoán chồng, trải đều trên tập đó.
            let mut rng = Rng(0x162 + case as u64);
            let random: Vec<[i64; 2]> = (0..64)
                .map(|_| [rng.below(256) as i64, rng.below(256) as i64])
                .collect();
            let f = find(mesh, None);
            let hits: Vec<[i64; 2]> = (0..65536_i64)
                .map(|v| [v % 256, v / 256])
                .filter(|&k| at_shift(&f, k, mode) > 0)
                .collect();
            let step = (hits.len() / 64).max(1);
            for (name, shifts) in [
                ("dich_ngau_nhien", random),
                (
                    "dich_du_doan_chong",
                    hits.iter().step_by(step).take(64).copied().collect(),
                ),
            ] {
                let mut tally = GpuTally::default();
                for k in shifts {
                    gpu_one(
                        &mut r, mesh, &path, c.rule, c.scale, mode, 4.0, k, &mut tally, false,
                    );
                }
                tally.line(&format!("ca {case} {msaa:?} {name}"));
            }
        }
        for (i, (_, segs, rule, scale), mesh, z) in &zero {
            if z[mi] {
                let path = build(segs).unwrap();
                println!("S162 GPU luoi {i} {msaa:?} dich0");
                let mut tally = GpuTally::default();
                gpu_one(
                    &mut r,
                    mesh,
                    &path,
                    *rule,
                    *scale,
                    mode,
                    0.0,
                    [0, 0],
                    &mut tally,
                    true,
                );
                tally.line(&format!("luoi {i} {msaa:?} dich0"));
            }
        }
    }
}

/// Dạng kiểm đề xuất cho CI: "không chồng ở mọi độ dịch" khi và chỉ khi không có nút chồng, nên chỉ cần một lượt
/// [`find`] mỗi lưới, không duyệt 256 × 256 độ dịch. Chạy trên 2.000 lưới của test I-P8, lưới hiện nay.
#[test]
fn s5_every_phase_check() {
    let cases = fill_cases();
    let start = std::time::Instant::now();
    let meshes = cases.iter().filter_map(|c| c.mesh.as_ref());
    let (mut n, mut hit) = (0, 0);
    for m in meshes {
        n += 1;
        hit += usize::from(find(m, None).nodes > 0);
    }
    println!(
        "S162 kiem_moi_pha luoi={n} luoi_chong={hit} thoi_gian={:.2}s",
        start.elapsed().as_secs_f64()
    );
}
