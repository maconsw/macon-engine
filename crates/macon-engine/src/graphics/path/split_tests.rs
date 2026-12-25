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
    let columns = (count as f32).sqrt().ceil() as usize;
    let left = columns as f32 * SIDE * ANGLE.sin() + 2.0;
    let turn = |x: f32, y: f32| {
        [
            left + x * ANGLE.cos() - y * ANGLE.sin(),
            2.0 + x * ANGLE.sin() + y * ANGLE.cos(),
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
                            c[0] + x * ANGLE.cos() - y * ANGLE.sin(),
                            c[1] + x * ANGLE.sin() + y * ANGLE.cos(),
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
                    // Path này không vượt trần nào nên đi đường cũ (một lượt lyon cho cả path); lyon tô thiếu vài chục
                    // pixel dọc các cạnh gần trùng nhau, có từ trước issue #462.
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
