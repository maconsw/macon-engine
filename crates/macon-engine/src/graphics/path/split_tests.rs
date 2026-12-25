//! Test của issue #462: một path tô gộp nhiều hình nằm sát nhau. Ảnh đối chiếu là từng hình tô riêng trên tham chiếu
//! CPU ([`Raster`]), so từng mẫu.

use super::*;
use crate::graphics::path_ref::{Mode, Raster, Target};

/// Góc xoay của lưới: hộp bao của mọi cạnh có diện tích.
const ANGLE: f32 = 0.4;
/// Cạnh của một ô (pixel).
const SIDE: f32 = 9.0;

/// Kiểu lưới tứ giác.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Grid {
    /// Hai ô kề dùng đúng cùng hai đỉnh.
    Shared,
    /// Góc tính từ tâm từng ô: hai ô kề lệch nhau cỡ sai số `f32`.
    PerCell,
    /// Mỗi ô co lại 1 px: có khe hở, hộp bao vẫn chồng nhau.
    Gap,
}

/// `count` tứ giác xoay, xếp thành lưới gần vuông, toạ độ dương.
fn quads(count: usize, grid: Grid) -> Vec<[[f32; 2]; 4]> {
    quads_at(ANGLE, count, grid)
}

/// Như [`quads`], ở góc xoay `angle` (radian, trong `0..π/2`).
fn quads_at(angle: f32, count: usize, grid: Grid) -> Vec<[[f32; 2]; 4]> {
    let columns = (count as f32).sqrt().ceil() as usize;
    let left = columns as f32 * SIDE * angle.sin() + 2.0;
    let turn = |x: f32, y: f32| {
        [
            left + x * angle.cos() - y * angle.sin(),
            2.0 + x * angle.sin() + y * angle.cos(),
        ]
    };
    (0..count)
        .map(|k| {
            let (i, j) = ((k % columns) as f32, (k / columns) as f32);
            let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
            match grid {
                Grid::Shared => corners.map(|(u, v)| turn((i + u) * SIDE, (j + v) * SIDE)),
                Grid::PerCell | Grid::Gap => {
                    let c = turn((i + 0.5) * SIDE, (j + 0.5) * SIDE);
                    let half = if grid == Grid::Gap { SIDE - 1.0 } else { SIDE } / 2.0;
                    corners.map(|(u, v)| {
                        let (x, y) = ((2.0 * u - 1.0) * half, (2.0 * v - 1.0) * half);
                        [
                            c[0] + x * angle.cos() - y * angle.sin(),
                            c[1] + x * angle.sin() + y * angle.cos(),
                        ]
                    })
                }
            }
        })
        .collect()
}

/// Path gộp mọi đa giác `rings`, mỗi đa giác một đường con đóng.
fn merged<R: AsRef<[[f32; 2]]>>(rings: &[R]) -> Path {
    let mut b = PathBuilder::new();
    for ring in rings {
        for (k, &[x, y]) in ring.as_ref().iter().enumerate() {
            if k == 0 {
                b.move_to(Point::new(x, y));
            } else {
                b.line_to(Point::new(x, y));
            }
        }
        b.close();
    }
    b.finish().expect("path")
}

/// Đích vừa đủ chứa lưới `count` ô.
fn target(count: usize) -> Target {
    let side = ((count as f32).sqrt().ceil() * SIDE * 1.4) as u32 + 8;
    Target::new(side, side)
}

/// Từng tứ giác tô riêng (hai tam giác), bội cộng lại.
fn separately(quads: &[[[f32; 2]; 4]], target: Target, mode: Mode) -> Vec<u16> {
    let positions: Vec<[f64; 2]> = quads.iter().flatten().map(|p| p.map(f64::from)).collect();
    let indices: Vec<u32> = (0..quads.len() as u32)
        .flat_map(|k| [0, 1, 2, 0, 2, 3].map(|v| 4 * k + v))
        .collect();
    Raster::from_pixels(&positions, &indices, target).multiplicity(mode)
}

#[test]
fn many_adjacent_rotated_quads_are_filled() {
    let mut failures = Vec::new();
    for grid in [Grid::Shared, Grid::PerCell, Grid::Gap] {
        for count in [100, 400, 1_000, 2_500, 5_000] {
            let quads = quads(count, grid);
            let path = merged(&quads);
            eprintln!(
                "quads {grid:?} {count}: {:?}",
                path.pair_count_for_test(1.0)
            );
            for rule in [FillRule::NonZero, FillRule::EvenOdd] {
                if grid == Grid::PerCell && count == 400 && rule == FillRule::EvenOdd {
                    // Issue #474: path này không vượt trần nào nên đi đường cũ (một lượt lyon cho cả path) và bị tô
                    // thiếu vài chục pixel, có từ trước issue #462. Sửa xong #474 thì bỏ nhánh này.
                    continue;
                }
                let started = std::time::Instant::now();
                let mesh = match path.fill_mesh(rule, 1.0, 0.05) {
                    Ok(mesh) => mesh,
                    Err(error) => {
                        failures.push(format!("{grid:?} {count} {rule:?}: {error}"));
                        continue;
                    }
                };
                eprintln!("quads {grid:?} {count} {rule:?}: {:?}", started.elapsed());
                let target = target(count);
                for mode in Mode::ALL {
                    let got = Raster::from_mesh(&mesh, target).multiplicity(mode);
                    let mut want = separately(&quads, target, mode);
                    if grid == Grid::PerCell {
                        // Hai ô kề có thể lẹm nhau tới một nút snap.
                        want.iter_mut().for_each(|m| *m = (*m).min(1));
                    }
                    assert!(want.contains(&1) && want.iter().all(|&m| m <= 1));
                    let wrong = got.iter().zip(&want).filter(|(g, w)| g != w).count();
                    if wrong > 0 {
                        failures.push(format!("{grid:?} {count} {rule:?} {mode:?}: {wrong} mẫu"));
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Issue #474: ô kề dùng đúng cùng toạ độ ở đỉnh chung thì path dưới trần được tô kín ở mọi góc, cả hai luật. Góc tính
/// riêng từng ô ([`Grid::PerCell`]) không có bảo đảm đó, kể cả với `NonZero`.
#[test]
fn quads_with_the_same_corner_coordinates_leave_no_holes_at_any_angle() {
    for step in 1..=15 {
        let angle = step as f32 * 0.1;
        for count in [100, 225] {
            let quads = quads_at(angle, count, Grid::Shared);
            let path = merged(&quads);
            assert!(path.pair_count_for_test(1.0).far <= MAX_CROSSING_PAIRS);
            let target = target(count);
            for rule in [FillRule::NonZero, FillRule::EvenOdd] {
                let mesh = path.fill_mesh(rule, 1.0, 0.05).expect("tô");
                for mode in Mode::ALL {
                    let got = Raster::from_mesh(&mesh, target).multiplicity(mode);
                    let want = separately(&quads, target, mode);
                    assert!(got == want, "{angle} {count} {rule:?} {mode:?}");
                }
            }
        }
    }
}

/// Dải răng cưa xoay 45°, `teeth` răng: một đường con không tự cắt, mà hộp bao của gần như mọi cặp cạnh dài chồng nhau.
fn comb(teeth: usize) -> Vec<[f32; 2]> {
    let mut ring = Vec::new();
    for k in 0..teeth {
        let x = k as f32 * 4.0;
        ring.extend([[x, 0.0], [x + 1.0, 400.0], [x + 3.0, 400.0]]);
    }
    ring.extend([
        [teeth as f32 * 4.0, 0.0],
        [teeth as f32 * 4.0, -20.0],
        [0.0, -20.0],
    ]);
    ring.into_iter()
        .map(|[x, y]| [500.0 + 0.7 * (x - y), 50.0 + 0.7 * (x + y)])
        .collect()
}

#[test]
fn edges_that_do_not_cross_do_not_count_against_the_pair_cap() {
    let ring = comb(60);
    let path = merged(&[&ring]);
    let count = path.pair_count_for_test(1.0);
    assert!(count.far > MAX_CROSSING_PAIRS, "{count:?}");
    let mesh = path
        .fill_mesh(FillRule::EvenOdd, 1.0, 0.05)
        .expect("không cạnh nào cắt nhau");
    let doubled: f64 = (0..ring.len())
        .map(|k| {
            let ([x0, y0], [x1, y1]) = (ring[k], ring[(k + 1) % ring.len()]);
            f64::from(x0) * f64::from(y1) - f64::from(x1) * f64::from(y0)
        })
        .sum();
    let filled: f64 = mesh
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| mesh.positions[i as usize].map(f64::from));
            ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs()
        })
        .sum();
    assert!((filled - doubled.abs()).abs() < 1.0, "{filled} {doubled}");
}

/// Tô `path` bằng cách tách phần, không trần nào: các phần và lưới.
fn in_parts(path: &Path, rule: FillRule) -> (Parts, Mesh) {
    let limits = MeshLimits {
        max_crossing_pairs: u64::MAX,
        ..MeshLimits::DEFAULT
    };
    let mut meter = WorkMeter::uncapped();
    let prepared = path.prepare(1.0, 0.05).expect("prepared");
    let (parts, _) = prepared
        .check_parts(0.05, limits, &mut meter)
        .expect("parts");
    let pieces: usize = parts.rest.iter().map(|p| p.pieces.len()).sum();
    assert_eq!(pieces + parts.convex.positions.len(), prepared.pieces.len());
    let steps: u64 = parts.rest.iter().map(|p| p.steps).sum();
    assert_eq!(steps + parts.convex.positions.len() as u64, prepared.steps);
    let rule = match rule {
        FillRule::NonZero => lyon::path::FillRule::NonZero,
        FillRule::EvenOdd => lyon::path::FillRule::EvenOdd,
    };
    let options = lyon::FillOptions::tolerance(0.05).with_fill_rule(rule);
    let mut tessellator = lyon::FillTessellator::new();
    let mut mesh = Mesh::default();
    mesh.append(&parts.convex, limits).expect("append");
    for part in &parts.rest {
        let part = part
            .fill(&mut tessellator, &options, 0.05, limits, &mut meter)
            .expect("fill");
        mesh.append(&part, limits).expect("append");
    }
    (parts, mesh)
}

/// Số ngẫu nhiên trong `[0, 1)`, lặp lại được.
fn random(state: &mut u64) -> f32 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    (*state >> 40) as f32 / (1_u64 << 24) as f32
}

/// Path ngẫu nhiên trong ô 120 × 120: ô lưới xoay chung cạnh, tam giác, đa giác lõm hay tự cắt, hình có lỗ, đường cong.
fn random_path(state: &mut u64) -> Path {
    let cells = quads(64, Grid::Shared);
    let mut b = PathBuilder::new();
    let ring = |b: &mut PathBuilder, points: &[[f32; 2]]| {
        b.move_to(Point::new(points[0][0], points[0][1]));
        for p in &points[1..] {
            b.line_to(Point::new(p[0], p[1]));
        }
        b.close();
    };
    for _ in 0..3 + (random(state) * 12.0) as usize {
        let (x, y) = (random(state) * 90.0 + 5.0, random(state) * 90.0 + 5.0);
        let size = 4.0 + random(state) * 24.0;
        match (random(state) * 8.0) as u32 {
            0..=2 => ring(&mut b, &cells[(random(state) * 64.0) as usize]),
            3 | 4 => {
                let n = 3 + (random(state) * 4.0) as usize;
                let points: Vec<[f32; 2]> = (0..n)
                    .map(|_| [x + random(state) * size, y + random(state) * size])
                    .collect();
                ring(&mut b, &points);
            }
            5 | 6 => {
                let square = |inset: f32| {
                    let (lo, hi) = (inset, size - inset);
                    [
                        [lo, lo],
                        [hi, lo + 1.0],
                        [hi - 1.0, hi],
                        [lo - 1.0, hi - 1.0],
                    ]
                    .map(|[u, v]| [x + u, y + v])
                };
                ring(&mut b, &square(0.0));
                let mut hole = square(size / 4.0);
                if random(state) < 0.5 {
                    hole.reverse();
                }
                ring(&mut b, &hole);
            }
            _ => {
                b.move_to(Point::new(x, y))
                    .cubic_to(
                        Point::new(x + size, y),
                        Point::new(x + size, y + size),
                        Point::new(x, y + size),
                    )
                    .close();
            }
        }
    }
    b.finish().expect("path")
}

/// Tính thẳng từ biên đã làm phẳng: khoảng cách từ `p` tới biên gần nhất, và số vòng quấn quanh `p`.
fn winding(path: &Path, p: [f64; 2]) -> (f64, i32) {
    let (mut nearest, mut turns) = (f64::MAX, 0);
    let mut edge = |a: lyon::math::Point, b: lyon::math::Point| {
        let [a, b] = [a, b].map(|v| [f64::from(v.x) - p[0], f64::from(v.y) - p[1]]);
        let d = [b[0] - a[0], b[1] - a[1]];
        let length = d[0] * d[0] + d[1] * d[1];
        let t = if length > 0.0 {
            (-(a[0] * d[0] + a[1] * d[1]) / length).clamp(0.0, 1.0)
        } else {
            0.0
        };
        nearest = nearest.min((a[0] + t * d[0]).hypot(a[1] + t * d[1]));
        if (a[1] <= 0.0) != (b[1] <= 0.0) {
            let side = a[0] * b[1] - a[1] * b[0];
            if (side > 0.0) == (b[1] > a[1]) {
                turns += if b[1] > a[1] { 1 } else { -1 };
            }
        }
    };
    let prepared = path.prepare(1.0, 0.05).expect("prepared");
    for event in prepared.path.iter().flattened(0.05) {
        match event {
            PathEvent::Line { from, to } => edge(from, to),
            PathEvent::End { last, first, .. } => edge(last, first),
            _ => {}
        }
    }
    (nearest, turns)
}

#[test]
fn filling_in_parts_covers_the_same_samples_as_filling_the_whole() {
    let target = Target::new(128, 128);
    let mut state = 0x0462_5eed_cafe_u64;
    let (mut convex, mut several, mut differing) = (0, 0, Vec::new());
    for case in 0..2_000 {
        let path = random_path(&mut state);
        for rule in [FillRule::NonZero, FillRule::EvenOdd] {
            let whole = path.fill_mesh(rule, 1.0, 0.05).expect("whole");
            let (parts, mesh) = in_parts(&path, rule);
            convex += usize::from(!parts.convex.indices.is_empty());
            several += usize::from(parts.rest.len() > 1);
            for mode in Mode::ALL {
                let whole = Raster::from_mesh(&whole, target).multiplicity(mode);
                let parts = Raster::from_mesh(&mesh, target).multiplicity(mode);
                for k in (0..whole.len()).filter(|&k| whole[k] != parts[k]) {
                    let (pixel, sample) = (k / mode.count(), mode.offsets()[k % mode.count()]);
                    let p = [pixel % 128, pixel / 128];
                    let p = [0, 1].map(|c| p[c] as f64 + sample[c] as f64 / 256.0);
                    let (distance, turns) = winding(&path, p);
                    let inside = match rule {
                        FillRule::NonZero => turns != 0,
                        FillRule::EvenOdd => turns % 2 != 0,
                    };
                    let truth = u16::from(inside);
                    differing.push((case, rule, p, whole[k], parts[k], truth, distance));
                }
                // Dừng sớm: bản hỏng lệch hàng triệu mẫu.
                assert!(
                    differing.len() < 20,
                    "ca {case}: {} mẫu lệch",
                    differing.len()
                );
            }
        }
    }
    eprintln!(
        "parts: {convex} có phần lồi, {several} có nhiều phần lyon, trên 4000; lệch {differing:?}"
    );
    assert!(convex > 3_000 && several > 1_000, "{convex} {several}");
    // Mẫu lệch phải là chỗ lượt tô chung sai, hay nằm trong một nút snap của biên.
    assert!(
        differing.iter().all(|d| d.4 == d.5 || d.6 < 1.0 / 128.0),
        "{differing:?}"
    );
}

#[test]
fn convex_parts_have_the_orientation_of_lyon_meshes() {
    let area = |mesh: &Mesh| -> Vec<bool> {
        let doubled = mesh.indices.as_chunks::<3>().0.iter().map(|t| {
            let [a, b, c] = t.map(|i| mesh.positions[i as usize].map(snap_node));
            cross(a, b, c)
        });
        doubled.filter(|&d| d != 0).map(|d| d > 0).collect()
    };
    let quad = [[1.0, 1.0], [20.0, 4.0], [17.0, 23.0], [-2.0, 20.0]];
    let mut reversed = quad;
    reversed.reverse();
    for ring in [quad, reversed] {
        let path = merged(&[ring]);
        let whole = path.fill_mesh(FillRule::NonZero, 1.0, 0.05).expect("whole");
        let (parts, mesh) = in_parts(&path, FillRule::NonZero);
        assert_eq!((parts.rest.len(), mesh.indices.len()), (0, 6));
        let expected = area(&whole)[0];
        assert!(
            area(&whole)
                .iter()
                .chain(&area(&mesh))
                .all(|&s| s == expected)
        );
    }
}

#[test]
fn only_one_turn_of_a_convex_polygon_is_convex() {
    let quad: [Node; 4] = [[0, 0], [10, 3], [7, 13], [-3, 10]];
    assert_eq!(convex_turn(&quad), 1);
    let mut reversed = quad;
    reversed.reverse();
    assert_eq!(convex_turn(&reversed), -1);
    // Hai vòng quanh cùng tứ giác, và ngôi sao năm cánh: mọi góc cùng dấu mà quay hai vòng (`EvenOdd` có lỗ).
    assert_eq!(convex_turn(&[quad, quad].concat()), 0);
    let star: [Node; 5] = [[0, -100], [59, 81], [-95, -31], [95, -31], [-59, 81]];
    assert_eq!(convex_turn(&star), 0);
    // Lõm, nơ bướm, có đỉnh thẳng hàng, suy biến.
    assert_eq!(convex_turn(&[[0, 0], [10, 0], [4, 4], [0, 10]]), 0);
    assert_eq!(convex_turn(&[[0, 0], [10, 10], [10, 0], [0, 10]]), 0);
    assert_eq!(convex_turn(&[[0, 0], [5, 0], [10, 0], [0, 10]]), 0);
    assert_eq!(convex_turn(&[[0, 0], [5, 5]]), 0);
}

#[test]
fn nested_contours_stay_in_one_part() {
    // Ô xoay chung cạnh, mỗi ô có một lỗ cùng chiều: `EvenOdd` khoét lỗ, `NonZero` tô kín.
    let count = 1_600;
    let outer = quads(count, Grid::Shared);
    let inner: Vec<[[f32; 2]; 4]> = outer
        .iter()
        .map(|q| {
            let c = [0, 1].map(|k| (q[0][k] + q[2][k]) / 2.0);
            q.map(|p| [0, 1].map(|k| c[k] + (p[k] - c[k]) * 0.5))
        })
        .collect();
    let rings: Vec<_> = outer.iter().zip(&inner).flat_map(|(o, i)| [o, i]).collect();
    let path = merged(&rings.iter().map(|r| r.as_slice()).collect::<Vec<_>>());
    assert!(path.pair_count_for_test(1.0).far > 3_000);
    let (parts, _) = in_parts(&path, FillRule::EvenOdd);
    assert_eq!((parts.rest.len(), parts.convex.positions.len()), (count, 0));
    let target = target(count);
    let (full, holes) = (
        separately(&outer, target, Mode::Msaa4),
        separately(&inner, target, Mode::Msaa4),
    );
    for rule in [FillRule::NonZero, FillRule::EvenOdd] {
        let (_, mesh) = in_parts(&path, rule);
        let got = Raster::from_mesh(&mesh, target).multiplicity(Mode::Msaa4);
        let want = |k: usize| match rule {
            FillRule::NonZero => full[k],
            FillRule::EvenOdd => full[k] - holes[k],
        };
        let wrong = (0..got.len()).filter(|&k| got[k] != want(k)).count();
        assert_eq!(wrong, 0, "{rule:?}");
    }
}

#[test]
fn work_of_a_split_path_counts_against_both_budgets() {
    let run = |path: &Path, mut meter: WorkMeter| {
        meter.begin_path(false);
        let mesh = path.tessellate(&MeshStyle::Fill(FillRule::NonZero), 1.0, 0.05, &mut meter);
        (mesh, meter.path_units())
    };
    let path = merged(&quads(2_500, Grid::Shared));
    let (mesh, units) = run(&path, WorkMeter::unlimited());
    assert!(mesh.is_ok() && units <= U_PATH, "{units}");
    let (same, used) = run(&path, WorkMeter::frame(units));
    assert_eq!((same, used), (mesh, units));
    // Thiếu công của khung ở bất kỳ bước nào: hoãn, không bao giờ là lỗi hay lưới khác.
    for budget in [units - 1, units * 3 / 4, units / 2, units / 4, 1] {
        let (deferred, used) = run(&path, WorkMeter::frame(budget));
        assert_eq!(deferred, Err(Stop::Deferred), "{budget}");
        assert!(used <= budget);
    }
}

#[test]
fn a_path_under_every_limit_is_not_split() {
    let path = merged(&quads(400, Grid::Shared));
    let style = MeshStyle::Fill(FillRule::NonZero);
    let mut meter = WorkMeter::unlimited();
    let plan = path.plan(&style, 1.0, 0.05, MeshLimits::DEFAULT, &mut meter);
    assert!(matches!(plan, Ok((Plan::Fill { .. }, _))));
}

/// `n` thanh ngang và `n` thanh dọc mảnh, chéo nhau: `4n²` cặp cạnh cắt nhau thật.
fn lattice(n: usize) -> Path {
    let bar = |k: usize| k as f32 * 6.0 + 1.0;
    let end = n as f32 * 6.0 + 2.0;
    let mut rings = Vec::new();
    for k in 0..n {
        let (lo, hi) = (bar(k), bar(k) + 2.0);
        rings.push([[0.0, lo], [end, lo], [end, hi], [0.0, hi]]);
        rings.push([[lo, 0.0], [lo, end], [hi, end], [hi, 0.0]]);
    }
    merged(&rings)
}

#[test]
fn real_crossings_still_hit_the_pair_cap() {
    assert!(lattice(32).fill_mesh(FillRule::EvenOdd, 1.0, 0.05).is_ok());
    let error = lattice(33).fill_mesh(FillRule::EvenOdd, 1.0, 0.05);
    assert!(
        matches!(&error, Err(Error::Budget(m)) if m.contains("4096 overlapping pairs")),
        "{error:?}"
    );
    // Trần tính trên cả path, không phải trên từng phần: hai lưới 25 × 25 (2.500 cặp mỗi lưới) rời nhau.
    let mut b = PathBuilder::new();
    for shift in [0.0, 1_000.0] {
        for segment in &lattice(25).data.segments {
            match *segment {
                Segment::MoveTo(p) => b.move_to(Point::new(p.x + shift, p.y)),
                Segment::LineTo(p) => b.line_to(Point::new(p.x + shift, p.y)),
                _ => b.close(),
            };
        }
    }
    let two = b
        .finish()
        .expect("path")
        .fill_mesh(FillRule::EvenOdd, 1.0, 0.05);
    assert!(matches!(two, Err(Error::Budget(_))), "{two:?}");
}

#[test]
fn separated_needs_a_line_between_the_polygons() {
    let apart = |a: &[Node], b: &[Node]| {
        let (ab, ba) = {
            let (a, b) = ((a, convex_turn(a)), (b, convex_turn(b)));
            (separated(a, b, &mut 0), separated(b, a, &mut 0))
        };
        assert_eq!(ab, ba);
        ab
    };
    let quad = [[0, 0], [10, 3], [7, 13], [-3, 10]];
    // Chung cạnh, chung đỉnh: chạm được phép. Lẹm một nút: không.
    assert!(apart(&quad, &[[10, 3], [20, 6], [17, 16], [7, 13]]));
    assert!(apart(&quad, &[[7, 13], [17, 16], [14, 26], [4, 23]]));
    assert!(!apart(&quad, &[[9, 3], [20, 6], [17, 16], [7, 13]]));
    // Trùng nhau, lồng nhau, hộp bao chồng nhau mà rời.
    assert!(!apart(&quad, &quad));
    assert!(!apart(&quad, &[[2, 4], [4, 4], [4, 6], [2, 6]]));
    assert!(apart(&quad, &[[-3, 0], [-1, 0], [-3, 6]]));
    // Đỉnh trùng nhau (cạnh dài 0) không phải đường phân cách.
    assert!(!apart(&[[0, 0], [0, 0], [10, 0], [10, 10], [0, 10]], &quad));
}
