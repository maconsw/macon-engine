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

/// Các ô của [`quads_at`] với đỉnh chung lấy đúng toạ độ của ô đứng trước nhất có đỉnh đó, theo chỉ số nút lưới chứ không
/// theo khoảng cách: hình mà phép hàn đỉnh phải cho.
fn exact_corners(quads: &[[[f32; 2]; 4]]) -> Vec<[[f32; 2]; 4]> {
    let columns = (quads.len() as f32).sqrt().ceil() as usize;
    let mut corners = HashMap::new();
    let weld = |(k, quad): (usize, &[[f32; 2]; 4])| {
        let (i, j) = (k % columns, k / columns);
        let nodes = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
        [0, 1, 2, 3].map(|c| *corners.entry(nodes[c]).or_insert(quad[c]))
    };
    quads.iter().enumerate().map(weld).collect()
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
                    let want = if grid == Grid::PerCell {
                        separately(&exact_corners(&quads), target, mode)
                    } else {
                        separately(&quads, target, mode)
                    };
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

/// Issue #474: lưới ô kề nhau được tô kín, không mẫu nào phủ hai lần, ở mọi góc và cả hai luật, dù đỉnh chung trùng từng
/// bit hay tính riêng từng ô.
#[test]
fn adjacent_quads_leave_no_holes_at_any_angle() {
    let mut failures = Vec::new();
    for step in 1..=30 {
        // 0,08, 0,51 và 0,60 rad là các góc từng mất cả ô.
        let angle = [0.08, 0.51, 0.6]
            .get(step - 1)
            .copied()
            .unwrap_or(step as f32 * 0.05);
        for (count, grid) in [
            (100, Grid::Shared),
            (100, Grid::PerCell),
            (225, Grid::PerCell),
        ] {
            let quads = quads_at(angle, count, grid);
            let path = merged(&quads);
            let target = target(count);
            let want = Mode::ALL.map(|mode| separately(&exact_corners(&quads), target, mode));
            for rule in [FillRule::NonZero, FillRule::EvenOdd] {
                let mesh = path.fill_mesh(rule, 1.0, 0.05).expect("tô");
                let got = Mode::ALL.map(|mode| Raster::from_mesh(&mesh, target).multiplicity(mode));
                if got != want {
                    failures.push(format!("{angle} {count} {grid:?} {rule:?}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Như trên với ô lõm hình chữ V: không có đường con lồi nào nên cả path vẫn qua một lượt lyon, chỉ nhờ hàn đỉnh.
#[test]
fn adjacent_concave_tiles_leave_no_holes() {
    let columns = 12;
    let outline = [
        (0.0, 0.0),
        (0.5, 0.3),
        (1.0, 0.0),
        (1.0, 1.0),
        (0.5, 1.3),
        (0.0, 1.0),
    ];
    let mut failures = Vec::new();
    for step in 1..=30 {
        let angle = step as f32 * 0.05;
        let mut corners = HashMap::new();
        let (mut tiles, mut halves) = (Vec::new(), Vec::new());
        for k in 0..columns * columns {
            let (i, j) = (k % columns, k / columns);
            let turn = |x: f32, y: f32| {
                [
                    x * angle.cos() - y * angle.sin(),
                    x * angle.sin() + y * angle.cos(),
                ]
            };
            let c = turn((i as f32 + 0.5) * SIDE, (j as f32 + 0.5) * SIDE);
            let c = [c[0] + 120.0, c[1] + 4.0];
            let tile = outline.map(|(u, v)| {
                let [x, y] = turn((u - 0.5) * SIDE, (v - 0.5) * SIDE);
                [c[0] + x, c[1] + y]
            });
            // Nút lưới của mỗi đỉnh, tính theo nửa ô.
            let nodes = [(0, 0), (1, 0), (2, 0), (2, 1), (1, 1), (0, 1)];
            let mut at = 0;
            let [a, b, d, e, f, g] = nodes.map(|(u, v)| {
                at += 1;
                *corners.entry((2 * i + u, j + v)).or_insert(tile[at - 1])
            });
            tiles.push(tile);
            halves.extend([[a, b, f, g], [b, d, e, f]]);
        }
        let path = merged(&tiles);
        let target = Target::new(260, 280);
        let want = separately(&halves, target, Mode::Msaa4);
        assert!(want.contains(&1) && want.iter().all(|&m| m <= 1));
        for rule in [FillRule::NonZero, FillRule::EvenOdd] {
            let mesh = path.fill_mesh(rule, 1.0, 0.05).expect("tô");
            let got = Raster::from_mesh(&mesh, target).multiplicity(Mode::Msaa4);
            let wrong = got.iter().zip(&want).filter(|(g, w)| g != w).count();
            if wrong > 0 {
                failures.push(format!("{angle} {rule:?}: {wrong}"));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn only_rounding_noise_between_contours_is_welded() {
    // Hai tam giác, đỉnh đầu của tam giác sau cách đỉnh cuối của tam giác trước `gap` px; toạ độ lớn nhất 1.024.
    let pair = |gap: f32| {
        merged(&[
            [[1000.0, 1000.0], [1024.0, 1000.0], [1010.0, 1020.0]],
            [[1010.0 + gap, 1020.0], [1024.0, 1000.0], [1024.0, 1024.0]],
        ])
    };
    let ulp = 1.0 / 16_384.0;
    let welded = pair(ulp).weld(1.0, &mut 0).expect("hàn");
    assert_eq!((welded.len(), welded[3]), (6, point(1010.0, 1020.0)));
    // Trùng từng bit: không có gì để đổi. Hở một nút snap: là hình thật, giữ nguyên.
    assert_eq!(pair(0.0).weld(1.0, &mut 0), None);
    assert_eq!(pair(1.0 / 256.0).weld(1.0, &mut 0), None);
    // Đúng 2^-21 của 1.024 thì hàn, thêm một `ulp` thì không.
    assert!(pair(8.0 * ulp).weld(1.0, &mut 0).is_some());
    assert_eq!(pair(9.0 * ulp).weld(1.0, &mut 0), None);
    // Khoảng hàn không bao giờ quá nửa nút snap, dù toạ độ lớn.
    assert!(pair(ulp).weld(32.0, &mut 0).is_some());
    assert_eq!(pair(2.0 * ulp).weld(32.0, &mut 0), None);
    // Hàn ở mọi vị trí so với biên các ô tra cứu (mỗi ô 64 `ulp`), cả hai trục, cả hai chiều.
    for k in 0..130 {
        for (axis, step) in [(0, ulp), (0, -ulp), (1, ulp), (1, -ulp)] {
            let mut first = [1010.0, 1010.0];
            first[axis] += k as f32 * ulp;
            let mut second = first;
            second[axis] += step;
            let path = merged(&[
                [[1000.0, 1000.0], [1024.0, 1000.0], first],
                [second, [1024.0, 1000.0], [1024.0, 1024.0]],
            ]);
            let welded = path.weld(1.0, &mut 0).map(|ends| ends[3].to_array());
            assert_eq!(welded, Some(first), "{k} {axis} {step}");
        }
    }
    // Một đường con thì không hàn.
    let single = merged(&[[[1000.0, 1000.0], [1024.0, 1000.0], [1000.0 + ulp, 1000.0]]]);
    assert_eq!(single.weld(1.0, &mut 0), None);
}

/// Toạ độ ngoài miền bị từ chối trước khi hàn: ở đó mọi đỉnh rơi vào một ô và phép hàn tốn `n²` bước.
#[test]
fn coordinates_out_of_range_are_refused_before_welding() {
    let path = merged(&quads(1_000, Grid::PerCell));
    let style = MeshStyle::Fill(FillRule::NonZero);
    for scale in [1.0e6, 1.0e15, 1.0e30] {
        let mut meter = WorkMeter::unlimited();
        meter.begin_path(false);
        let plan = path.plan(&style, scale, 0.05, MeshLimits::DEFAULT, &mut meter);
        assert!(
            matches!(plan, Err(Stop::Failed(Error::InvalidPath(_)))),
            "{scale}"
        );
        assert_eq!(
            meter.used(),
            fill_front_units(path.segment_count() as u64),
            "{scale}"
        );
    }
}

/// Trong miền toạ độ, số bước của phép hàn tăng theo số đỉnh, và được tính vào công của khung.
#[test]
fn welding_visits_a_bounded_number_of_corners() {
    for grid in [Grid::Shared, Grid::PerCell, Grid::Gap] {
        let path = merged(&quads(5_000, grid));
        let largest = path.control_bounds().into_iter().fold(0.0, f32::max);
        for scale in [1.0e-3, 1.0, 0.99 * MAX_PIXEL_COORD / largest] {
            path.check_pixel_range(scale).expect("trong miền");
            let mut visited = 0;
            path.weld(scale, &mut visited);
            assert!(visited <= 20_000, "{grid:?} {scale}: {visited}");
        }
    }
    // Ca xấu: đỉnh dày nhất mà không đỉnh nào hàn được, cách nhau 9 `ulp` (khoảng hàn là 8).
    let ulp = 1.0 / 16_384.0;
    let corner = |k: usize| {
        let at = |k: usize| 1_023.0 + k as f32 * 9.0 * ulp;
        [at(k % 99), at(k / 99)]
    };
    let rings: Vec<[[f32; 2]; 3]> = (0..3_267)
        .map(|k| [0, 1, 2].map(|c| corner(3 * k + c)))
        .chain([[[1_024.0, 0.0], [1_024.0, 1.0], [1_023.0, 0.0]]])
        .collect();
    let path = merged(&rings);
    let mut visited = 0;
    assert_eq!(path.weld(1.0, &mut visited), None);
    let ends = 3 * rings.len() as u64;
    assert!(visited > 20 * ends && visited <= 100 * ends, "{visited}");
    // Công: phần của khung là phần của path cộng công hàn.
    let mut meter = WorkMeter::unlimited();
    meter.begin_path(false);
    path.prepare_fill(1.0, 0.05, &mut meter).expect("prepared");
    let units = weights::WELD * path.segment_count() as u64 + weights::TEST * visited;
    assert_eq!((meter.used(), meter.path_units()), (units, 0));
}

/// Tường gạch so le (đỉnh chữ T): `columns` × `rows` viên 16 × 8 px, hàng lẻ lùi nửa viên, xoay `angle` quanh gốc.
fn bricks(angle: f32, columns: usize, rows: usize) -> Vec<[[f32; 2]; 4]> {
    let left = rows as f32 * 8.0 * angle.sin() + 2.0;
    (0..columns * rows)
        .map(|k| {
            let (i, j) = ((k % columns) as f32, (k / columns) as f32);
            let x = 16.0 * i + if (k / columns) % 2 == 1 { 8.0 } else { 0.0 };
            [(0.0, 0.0), (16.0, 0.0), (16.0, 8.0), (0.0, 8.0)].map(|(u, v)| {
                let (x, y) = (x + u, 8.0 * j + v);
                [
                    left + x * angle.cos() - y * angle.sin(),
                    2.0 + x * angle.sin() + y * angle.cos(),
                ]
            })
        })
        .collect()
}

/// Số mẫu hở và số mẫu phủ nhiều lần của `mesh` ở lòng tường [`bricks`] (cách mép ngoài hơn 1/16 px).
fn brick_faults(
    mesh: &Mesh,
    angle: f32,
    columns: usize,
    rows: usize,
    mode: Mode,
) -> (usize, usize) {
    let (sin, cos) = f64::from(angle).sin_cos();
    let left = f64::from(rows as f32 * 8.0 * angle.sin() + 2.0);
    let target = Target::new(200, 200);
    let covers = Raster::from_mesh(mesh, target).multiplicity(mode);
    let (mut inside, mut holes, mut doubled) = (0, 0, 0);
    for (k, &m) in covers.iter().enumerate() {
        let (pixel, sample) = (k / mode.count(), mode.offsets()[k % mode.count()]);
        let x = (pixel % 200) as f64 + sample[0] as f64 / 256.0 - left;
        let y = (pixel / 200) as f64 + sample[1] as f64 / 256.0 - 2.0;
        let (u, v) = (x * cos + y * sin, y * cos - x * sin);
        let edge = 1.0 / 16.0;
        let (right, bottom) = (16.0 * columns as f64, 8.0 * rows as f64);
        if u > 8.0 + edge && u < right - edge && v > edge && v < bottom - edge {
            inside += 1;
            holes += usize::from(m == 0);
        }
        doubled += usize::from(m > 1);
    }
    assert!(inside > 1_000 * mode.count(), "{inside}");
    (holes, doubled)
}

/// Đỉnh chữ T: đỉnh của viên này nằm giữa cạnh viên kia nên sau snap cạnh chung có thể hở một nút. So với cách tô trước
/// khi có phép hàn và tách phần (một lượt lyon, đỉnh thô). Tô theo phần để hở 104 mẫu ở cảnh này.
#[test]
fn staggered_bricks_are_no_worse_than_filling_the_whole() {
    let (columns, rows) = (7, 12);
    let (mut before, mut now) = ((0, 0), (0, 0));
    for step in 0..=30 {
        let angle = step as f32 * 0.05;
        let path = merged(&bricks(angle, columns, rows));
        for rule in [FillRule::NonZero, FillRule::EvenOdd] {
            let whole = in_one(&path, rule);
            let mesh = path.fill_mesh(rule, 1.0, 0.05).expect("tô");
            for mode in Mode::ALL {
                let faults = |mesh: &Mesh| brick_faults(mesh, angle, columns, rows, mode);
                let (a, b) = (faults(&whole), faults(&mesh));
                before = (before.0 + a.0, before.1 + a.1);
                now = (now.0 + b.0, now.1 + b.1);
            }
        }
    }
    eprintln!("bricks tổng (hở, phủ nhiều lần): trước {before:?}, nay {now:?}");
    // Mốc phải kín: nếu chính nó hở thì phép so dưới không bắt được gì.
    assert_eq!(before, (0, 0));
    assert_eq!(now, (0, 0));
}

/// Tường gạch so le vượt trần khi tô chung: lần tách đầu bỏ vì đỉnh chữ T, tô chung bị từ chối, rồi vẫn tô theo phần
/// chứ không mất cả tường. Dự phòng này có giới hạn: sau snap các viên kề nhau lẹm nhau một nút, mỗi chỗ lẹm là cặp thật, nên
/// ở góc này tường 2.000 viên (4.618 cặp) vẫn vượt trần và bị từ chối.
#[test]
fn staggered_bricks_above_the_pair_cap_are_filled_in_parts() {
    let (columns, rows) = (25, 40);
    let path = merged(&bricks(0.4, columns, rows));
    let limits = MeshLimits::DEFAULT;
    let mut meter = WorkMeter::uncapped();
    let prepared = path.prepare_fill(1.0, 0.05, &mut meter).expect("prepared");
    assert!(prepared.has_convex_contours());
    let first = prepared.check_parts(0.05, limits, true, &mut meter);
    assert!(matches!(first, Ok(None)), "không gặp đỉnh chữ T");
    let whole = prepared.check_fill(0.05, limits, &mut meter);
    assert!(
        matches!(&whole, Err(Stop::Failed(Error::Budget(_)))),
        "tô chung không vượt trần"
    );
    for rule in [FillRule::NonZero, FillRule::EvenOdd] {
        let mut meter = WorkMeter::unlimited();
        meter.begin_path(false);
        let plan = path.plan(&MeshStyle::Fill(rule), 1.0, 0.05, limits, &mut meter);
        assert!(matches!(plan, Ok((Plan::FillParts { .. }, _))), "{rule:?}");
        let mesh = path.fill_mesh(rule, 1.0, 0.05).expect("tô");
        let area: f64 = mesh
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|&t| {
                let [a, b, c] = t.map(|i| mesh.positions[i as usize]);
                let side = |p: [f32; 2], axis: usize| f64::from(p[axis] - a[axis]);
                (side(b, 0) * side(c, 1) - side(b, 1) * side(c, 0)).abs() / 2.0
            })
            .sum();
        let expected = (columns * rows * 16 * 8) as f64;
        assert!((area / expected - 1.0).abs() < 1e-3, "{rule:?}: {area}");
    }
}

#[test]
fn only_a_corner_inside_an_edge_is_a_tee() {
    let tee = |a: &[Node], b: &[Node]| {
        let bounds = |ring: &[Node]| {
            let of = |axis: usize| ring.iter().map(move |v| v[axis]);
            [of(0).min(), of(1).min(), of(0).max(), of(1).max()].map(|v| v.expect("đỉnh"))
        };
        let (a, b) = ((a, bounds(a)), (b, bounds(b)));
        let found = meets_in_a_tee(a, b, &mut 0);
        assert_eq!(found, meets_in_a_tee(b, a, &mut 0));
        found
    };
    let at = |x: i64, y: i64| [[x, y], [x + 100, y], [x + 100, y + 50], [x, y + 50]];
    let wall = at(0, 0);
    // Chung cả cạnh, chung một đỉnh, rời hẳn.
    assert!(!tee(&wall, &at(100, 0)));
    assert!(!tee(&wall, &at(100, 50)));
    assert!(!tee(&wall, &at(50, 60)));
    // Lùi nửa viên: chạm đúng, hở hay lẹm tới hai nút; ba nút thì là khe thật.
    for gap in -2..=2 {
        assert!(tee(&wall, &at(50, 50 + gap)), "{gap}");
    }
    assert!(!tee(&wall, &at(50, 53)));
    // Đỉnh ngoài hai đầu cạnh, dù nằm trên đường thẳng của cạnh.
    assert!(!tee(&wall, &[[101, 50], [200, 50], [200, 99]]));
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
        .check_parts(0.05, limits, false, &mut meter)
        .expect("parts")
        .expect("không xét đỉnh chữ T");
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

/// Tô cả `path` bằng một lượt lyon, không tách.
fn in_one(path: &Path, rule: FillRule) -> Mesh {
    let rule = match rule {
        FillRule::NonZero => lyon::path::FillRule::NonZero,
        FillRule::EvenOdd => lyon::path::FillRule::EvenOdd,
    };
    let options = lyon::FillOptions::tolerance(0.05).with_fill_rule(rule);
    let prepared = path.prepare(1.0, 0.05).expect("prepared");
    let mut tessellator = lyon::FillTessellator::new();
    let mut meter = WorkMeter::uncapped();
    prepared
        .fill(
            &mut tessellator,
            &options,
            0.05,
            MeshLimits::DEFAULT,
            &mut meter,
        )
        .expect("fill")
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
            let whole = in_one(&path, rule);
            let (parts, _) = in_parts(&path, rule);
            let mesh = path.fill_mesh(rule, 1.0, 0.05).expect("mesh");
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
        assert!(meter.path_units() <= U_PATH);
        (mesh, meter.used())
    };
    let path = merged(&quads(2_500, Grid::Shared));
    let (mesh, units) = run(&path, WorkMeter::unlimited());
    assert!(mesh.is_ok(), "{units}");
    let (same, used) = run(&path, WorkMeter::frame(units));
    assert_eq!((same, used), (mesh, units));
    // Thiếu công của khung ở bất kỳ bước nào: hoãn, không bao giờ là lỗi hay lưới khác.
    for budget in [units - 1, units * 3 / 4, units / 2, units / 4, 1] {
        let (deferred, used) = run(&path, WorkMeter::frame(budget));
        assert_eq!(deferred, Err(Stop::Deferred), "{budget}");
        assert!(used <= budget);
    }
}

/// Issue #476: lưới đa giác lồi rời nhau không qua phép đếm cặp và không qua lyon.
#[test]
fn disjoint_convex_contours_skip_the_pair_count_and_lyon() {
    let style = MeshStyle::Fill(FillRule::NonZero);
    for grid in [Grid::Shared, Grid::PerCell, Grid::Gap] {
        for count in [2, 400, 5_000] {
            let path = merged(&quads(count, grid));
            let mut meter = WorkMeter::unlimited();
            meter.begin_path(false);
            let plan = path.plan(&style, 1.0, 0.05, MeshLimits::DEFAULT, &mut meter);
            let Ok((Plan::FillParts { parts, .. }, lyon_units)) = plan else {
                panic!("{grid:?} {count}: không tô theo phần");
            };
            assert_eq!((parts.rest.len(), lyon_units), (0, 0), "{grid:?} {count}");
            let front = fill_front_units(path.segment_count() as u64);
            let contours = weights::CONTOUR * count as u64;
            let tests = (meter.path_units() - front - contours) / weights::TEST;
            eprintln!(
                "work {grid:?} {count}: {} đơn vị, {tests} phép so; đếm cặp hết {} phép so",
                meter.path_units(),
                path.pair_count_for_test(1.0).tests
            );
            assert!(tests <= 250 * count as u64, "{grid:?} {count}: {tests}");
        }
    }
}

/// Path không có hai đa giác lồi mà dưới mọi trần thì tô chung như trước.
#[test]
fn a_path_without_convex_contours_is_split_only_above_a_limit() {
    let arrow = |x: f32| [[x, 0.0], [x + 8.0, 4.0], [x, 8.0], [x + 3.0, 4.0]];
    let square = [[90.0, 0.0], [98.0, 0.0], [98.0, 8.0], [90.0, 8.0]];
    let is_split = |rings: &[[[f32; 2]; 4]]| {
        let style = MeshStyle::Fill(FillRule::NonZero);
        let mut meter = WorkMeter::unlimited();
        let plan = merged(rings).plan(&style, 1.0, 0.05, MeshLimits::DEFAULT, &mut meter);
        matches!(plan, Ok((Plan::FillParts { .. }, _)))
    };
    assert!(!is_split(&[arrow(0.0), arrow(20.0), square]));
    assert!(is_split(&[
        arrow(0.0),
        square,
        square.map(|[x, y]| [x + 20.0, y])
    ]));
}

/// Thử tách không làm mất path nào trước đây tô được: vừa trần khi tô chung mà không vừa khi tách thì tô chung.
#[test]
fn a_path_that_fits_only_as_a_whole_is_still_filled() {
    // Tám thanh chéo nhau thành một phần: tách chỉ thêm công, không bớt cặp nào.
    let path = lattice(4);
    let mut meter = WorkMeter::unlimited();
    meter.begin_path(false);
    let prepared = path.prepare(1.0, 0.05).expect("prepared");
    meter
        .charge(fill_front_units(path.segment_count() as u64))
        .expect("front");
    let lyon_units = prepared
        .check_fill(0.05, MeshLimits::DEFAULT, &mut meter)
        .expect("check");
    let whole = meter.path_units() + lyon_units;
    let mut capped = WorkMeter {
        path_cap: whole,
        ..WorkMeter::unlimited()
    };
    capped.begin_path(false);
    let style = MeshStyle::Fill(FillRule::EvenOdd);
    let mesh = path.tessellate(&style, 1.0, 0.05, &mut capped);
    assert_eq!(mesh, Ok(in_one(&path, FillRule::EvenOdd)));
    assert_eq!(capped.path_units(), whole);
    // Công của lần thử vẫn tính vào khung.
    assert!(capped.used() > whole);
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

/// Đo #476 (bản release, máy rảnh, độc quyền): thời gian nhỏ nhất của 60 lần chuẩn bị path 5.000 ô, ba vòng.
/// `cargo test --release -p macon-engine --lib --locked measure_merged_quads -- --ignored --nocapture --test-threads=1`
#[test]
#[ignore = "phép đo, chạy tay"]
fn measure_merged_quads() {
    for round in 0..3 {
        for grid in [Grid::Shared, Grid::PerCell, Grid::Gap] {
            for count in [1_000, 5_000] {
                let path = merged(&quads(count, grid));
                let least = |run: &dyn Fn()| {
                    let once = |_| {
                        let started = std::time::Instant::now();
                        run();
                        started.elapsed()
                    };
                    (0..60).map(once).min().expect("60 lần")
                };
                let whole = least(&|| {
                    let mesh = path.fill_mesh(FillRule::NonZero, 1.0, 0.05);
                    std::hint::black_box(mesh).expect("tô");
                });
                let weld = least(&|| {
                    std::hint::black_box(path.weld(1.0, &mut 0));
                });
                eprintln!("measure {round} {grid:?} {count}: {whole:?}, trong đó hàn {weld:?}");
            }
        }
    }
}
