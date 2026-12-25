//! Test nét đứt (WP-PATH 3.16). Đối chiếu: path tự cắt bằng tay từng nét rồi vẽ nét liền (so lưới bằng nhau từng số), và
//! với đường cong là phép đi dọc đường bằng dây cung rất mịn, không dùng chung mã với phép cắt.

use super::dash::MAX_DASHES;
use super::*;
use crate::display_list::{PathPrimitive, RectPrimitive};

const TOLERANCE: f32 = 0.05;
const JOINS: [LineJoin; 3] = [LineJoin::Miter, LineJoin::Round, LineJoin::Bevel];
const CAPS: [LineCap; 3] = [LineCap::Butt, LineCap::Round, LineCap::Square];

fn pt(p: [f32; 2]) -> Point {
    Point::new(p[0], p[1])
}

fn solid(width: f32) -> StrokeStyle {
    StrokeStyle::new(width).expect("style")
}

fn dash(length: f32, gap: f32, offset: f32) -> Dash {
    Dash::new(length, gap)
        .and_then(|d| d.with_offset(offset))
        .expect("dash")
}

/// Mỗi phần tử là một đường con mở.
fn cut_by_hand(pieces: &[&[[f32; 2]]]) -> Path {
    let mut b = PathBuilder::new();
    for piece in pieces {
        b.move_to(pt(piece[0]));
        for &p in &piece[1..] {
            b.line_to(pt(p));
        }
    }
    b.finish().expect("path")
}

fn closed_square() -> Path {
    let mut b = PathBuilder::new();
    b.move_to(pt([0.0, 0.0]))
        .line_to(pt([40.0, 0.0]))
        .line_to(pt([40.0, 40.0]))
        .line_to(pt([0.0, 40.0]))
        .close();
    b.finish().expect("path")
}

fn curve(points: [[f32; 2]; 4]) -> Path {
    let mut b = PathBuilder::new();
    b.move_to(pt(points[0]))
        .cubic_to(pt(points[1]), pt(points[2]), pt(points[3]));
    b.finish().expect("path")
}

/// Nét đứt `d` trên `path` cho đúng lưới của nét liền trên `by_hand`, ở mọi kiểu nối, đầu nét và vài scale.
fn assert_same_as_by_hand(what: &str, path: &Path, d: Dash, by_hand: &Path) {
    for scale in [1.0, 1.5, 2.0] {
        for join in JOINS {
            for cap in CAPS {
                let style = solid(3.0).with_join(join).with_cap(cap);
                let expected = by_hand.stroke_mesh(&style, scale, TOLERANCE).expect("mesh");
                let got = path
                    .stroke_mesh(&style.with_dash(d), scale, TOLERANCE)
                    .expect("dashed mesh");
                assert!(!expected.indices.is_empty());
                assert!(got == expected, "{what}: scale {scale}, {join:?}, {cap:?}");
            }
        }
    }
}

#[test]
fn dashes_on_a_line_equal_the_line_cut_by_hand() {
    let line = cut_by_hand(&[&[[10.0, 20.0], [110.0, 20.0]]]);
    let cut = |spans: &[[f32; 2]]| {
        let mut b = PathBuilder::new();
        for &[x0, x1] in spans {
            b.move_to(pt([x0, 20.0])).line_to(pt([x1, 20.0]));
        }
        b.finish().expect("path")
    };
    let from_start = [
        [10.0, 26.0],
        [34.0, 50.0],
        [58.0, 74.0],
        [82.0, 98.0],
        [106.0, 110.0],
    ];
    assert_same_as_by_hand("pha 0", &line, dash(16.0, 8.0, 0.0), &cut(&from_start));
    let in_a_dash = [
        [10.0, 20.0],
        [28.0, 44.0],
        [52.0, 68.0],
        [76.0, 92.0],
        [100.0, 110.0],
    ];
    assert_same_as_by_hand(
        "pha trong nét",
        &line,
        dash(16.0, 8.0, 6.0),
        &cut(&in_a_dash),
    );
    let in_a_gap = [[14.0, 30.0], [38.0, 54.0], [62.0, 78.0], [86.0, 102.0]];
    for offset in [20.0, -4.0, 44.0] {
        assert_same_as_by_hand(
            "pha trong khoảng",
            &line,
            dash(16.0, 8.0, offset),
            &cut(&in_a_gap),
        );
    }
}

#[test]
fn a_dash_keeps_the_join_of_a_corner_and_each_contour_restarts() {
    let mut b = PathBuilder::new();
    b.move_to(pt([0.0, 0.0]))
        .line_to(pt([40.0, 0.0]))
        .line_to(pt([40.0, 40.0]))
        .move_to(pt([100.0, 0.0]))
        .line_to(pt([100.0, 30.0]));
    let path = b.finish().expect("path");
    let by_hand = cut_by_hand(&[
        &[[0.0, 0.0], [24.0, 0.0]],
        &[[32.0, 0.0], [40.0, 0.0], [40.0, 16.0]],
        &[[40.0, 24.0], [40.0, 40.0]],
        &[[100.0, 0.0], [100.0, 24.0]],
    ]);
    assert_same_as_by_hand("góc", &path, dash(24.0, 8.0, 0.0), &by_hand);
}

#[test]
fn a_dash_runs_through_the_start_of_a_closed_contour() {
    let by_hand = cut_by_hand(&[
        &[[20.0, 0.0], [40.0, 0.0], [40.0, 4.0]],
        &[[40.0, 12.0], [40.0, 36.0]],
        &[[36.0, 40.0], [12.0, 40.0]],
        &[[4.0, 40.0], [0.0, 40.0], [0.0, 20.0]],
        &[[0.0, 12.0], [0.0, 0.0], [12.0, 0.0]],
    ]);
    let pattern = dash(24.0, 8.0, 12.0);
    assert_same_as_by_hand("đóng", &closed_square(), pattern, &by_hand);
    // Đường con tự về điểm đầu rồi mới `close`: cạnh đóng dài 0, cùng kết quả.
    let mut b = PathBuilder::new();
    b.move_to(pt([0.0, 0.0]))
        .line_to(pt([40.0, 0.0]))
        .line_to(pt([40.0, 40.0]))
        .line_to(pt([0.0, 40.0]))
        .line_to(pt([0.0, 0.0]))
        .close();
    let returned = b.finish().expect("path");
    assert_same_as_by_hand("về điểm đầu rồi đóng", &returned, pattern, &by_hand);
    // Cùng hình mà không đóng: hai nét ở điểm đầu tách nhau.
    let open = cut_by_hand(&[&[
        [0.0, 0.0],
        [40.0, 0.0],
        [40.0, 40.0],
        [0.0, 40.0],
        [0.0, 0.0],
    ]]);
    let apart = cut_by_hand(&[
        &[[0.0, 0.0], [12.0, 0.0]],
        &[[20.0, 0.0], [40.0, 0.0], [40.0, 4.0]],
        &[[40.0, 12.0], [40.0, 36.0]],
        &[[36.0, 40.0], [12.0, 40.0]],
        &[[4.0, 40.0], [0.0, 40.0], [0.0, 20.0]],
        &[[0.0, 12.0], [0.0, 0.0]],
    ]);
    assert_same_as_by_hand("mở", &open, pattern, &apart);
}

#[test]
fn a_dash_longer_than_the_contour_is_the_solid_stroke() {
    let bend = curve([[0.0, 0.0], [10.0, 60.0], [70.0, -30.0], [90.0, 20.0]]);
    for (what, path) in [("vuông đóng", closed_square()), ("cong mở", bend)] {
        for offset in [0.0, 500.0] {
            assert_same_as_by_hand(what, &path, dash(1000.0, 5.0, offset), &path);
        }
    }
}

/// Điểm nằm trong một tam giác của lưới (kể cả trên cạnh).
fn covered(mesh: &Mesh, p: [f64; 2]) -> bool {
    mesh.indices.as_chunks::<3>().0.iter().any(|t| {
        let [a, b, c] = t.map(|i| mesh.positions[i as usize].map(f64::from));
        let side = |a: [f64; 2], b: [f64; 2]| {
            (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
        };
        let s = [side(a, b), side(b, c), side(c, a)];
        s.iter().all(|&v| v >= -1.0e-6) || s.iter().all(|&v| v <= 1.0e-6)
    })
}

#[test]
fn dashes_on_curves_follow_arc_length() {
    const STEPS: usize = 200_000;
    let (length, gap, offset, margin) = (9.0, 6.0, 4.0, 0.2);
    let on = |s: f64| (s + offset) % (length + gap) < length;
    let near_an_end = |s: f64| on(s - margin) != on(s + margin);
    let curves = [
        [[0.0, 0.0], [10.0, 60.0], [70.0, -30.0], [90.0, 20.0]],
        // Thẳng nhưng tốc độ theo tham số rất không đều.
        [[0.0, 0.0], [0.0, 0.0], [5.0, 0.0], [100.0, 0.0]],
        // Gập gắt giữa đường.
        [[0.0, 0.0], [100.0, 60.0], [0.0, 60.0], [100.0, 0.0]],
        [[0.0, 0.0], [300.0, 10.0], [-200.0, 200.0], [150.0, 150.0]],
    ];
    for points in curves {
        let path = curve(points);
        let style = solid(1.0).with_dash(dash(length as f32, gap as f32, offset as f32));
        let mesh = path.stroke_mesh(&style, 1.0, TOLERANCE).expect("mesh");
        let at = |t: f64| {
            let u = 1.0 - t;
            let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            [0, 1].map(|axis| {
                (0..4)
                    .map(|i| w[i] * f64::from(points[i][axis]))
                    .sum::<f64>()
            })
        };
        // Đi dọc đường bằng dây cung rất ngắn, lấy một điểm mỗi 0,25 px.
        let mut samples: Vec<(f64, [f64; 2])> = Vec::new();
        let (mut s, mut last) = (0.0, at(0.0));
        for i in 1..=STEPS {
            let p = at(i as f64 / STEPS as f64);
            s += (p[0] - last[0]).hypot(p[1] - last[1]);
            last = p;
            if s >= 0.25 * (samples.len() + 1) as f64 {
                samples.push((s, p));
            }
        }
        let total = s;
        let (mut drawn, mut empty) = (0, 0);
        for &(s, p) in &samples {
            if s < margin || s > total - margin || near_an_end(s) {
                continue;
            }
            if on(s) {
                assert!(covered(&mesh, p), "{points:?}: nét ở {s} bị thiếu");
                drawn += 1;
                continue;
            }
            // Khoảng trống có thể bị một nét khác của cùng đường đi ngang qua che.
            let crossed = samples
                .iter()
                .any(|&(o, q)| on(o) && (p[0] - q[0]).hypot(p[1] - q[1]) < 0.9 && !near_an_end(o));
            if !crossed {
                assert!(!covered(&mesh, p), "{points:?}: khoảng ở {s} bị vẽ");
                empty += 1;
            }
        }
        assert!(drawn > 100 && empty > 50, "{points:?}: {drawn}, {empty}");
    }
}

/// Đường bậc hai đi đường riêng trong phép cắt: so với cùng hình viết ở bậc ba (nâng bậc).
#[test]
fn quadratic_dashes_match_the_same_curve_written_as_a_cubic() {
    let [a, c, b] = [[0.0_f32, 0.0], [30.0, 90.0], [120.0, 0.0]];
    let mut builder = PathBuilder::new();
    builder.move_to(pt(a)).quad_to(pt(c), pt(b));
    let quadratic = builder.finish().expect("path");
    let toward = |p: [f32; 2]| [0, 1].map(|i| p[i] + (c[i] - p[i]) * 2.0 / 3.0);
    let cubic = curve([a, toward(a), toward(b), b]);
    let style = solid(2.0).with_dash(dash(10.0, 7.0, 3.0));
    let [p, q] = [quadratic, cubic].map(|path| {
        let mut stats = Vec::new();
        let mesh = path.stroke_mesh(&style, 1.0, TOLERANCE).expect("mesh");
        for y in 0..100 {
            for x in 0..240 {
                stats.push(covered(
                    &mesh,
                    [f64::from(x) * 0.5 + 0.21, f64::from(y) * 0.5 + 0.13],
                ));
            }
        }
        stats
    });
    let inside = p.iter().filter(|&&v| v).count();
    let differ = p.iter().zip(&q).filter(|(a, b)| a != b).count();
    assert!(inside > 300, "{inside}");
    assert!(differ * 50 < inside, "{differ} / {inside}");
}

#[test]
fn a_pattern_must_be_finite_and_positive() {
    for bad in [0.0, -0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        for result in [Dash::new(bad, 4.0), Dash::new(4.0, bad)] {
            assert!(matches!(result, Err(Error::InvalidPath(_))), "{bad}");
        }
    }
    let pattern = Dash::new(4.0, 2.0).expect("dash");
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(matches!(
            pattern.with_offset(bad),
            Err(Error::InvalidPath(_))
        ));
    }
}

#[test]
fn the_offset_wraps_around_to_the_same_bits() {
    let pattern = Dash::new(4.0, 2.0).expect("dash");
    let bits = |offset: f32| pattern.with_offset(offset).expect("offset").key_bits();
    assert_eq!(bits(0.0), pattern.key_bits());
    for (offset, same) in [
        (6.0, 0.0),
        (-6.0, 0.0),
        (-0.0, 0.0),
        (-1.0e-30, 0.0),
        (7.5, 1.5),
        (-4.5, 1.5),
        (600.25, 0.25),
    ] {
        assert_eq!(bits(offset), bits(same), "{offset}");
    }
    assert_ne!(bits(1.0), bits(0.0));
}

#[test]
fn dashes_too_small_for_the_scale_are_an_invalid_path() {
    let line = cut_by_hand(&[&[[0.0, 0.0], [20.0, 0.0]]]);
    let run = |d: Dash, scale: f32, tolerance: f32| {
        line.stroke_mesh(&solid(1.0).with_dash(d), scale, tolerance)
    };
    for d in [dash(0.1, 4.0, 0.0), dash(4.0, 0.1, 0.0)] {
        assert!(matches!(run(d, 1.0, TOLERANCE), Err(Error::InvalidPath(_))));
        assert!(run(d, 2.0, TOLERANCE).is_ok(), "0,2 px là đủ");
    }
    // Tolerance lớn (path rất rộng): lyon gộp điểm gần nhau hơn tolerance.
    assert!(run(dash(1.0, 1.0, 0.0), 1.0, 1.0).is_ok());
    assert!(matches!(
        run(dash(1.0, 1.0, 0.0), 1.0, 1.5),
        Err(Error::InvalidPath(_))
    ));
}

#[test]
fn more_dashes_than_the_limit_is_a_budget_error() {
    let limit = MAX_DASHES as f32;
    let style = solid(1.0).with_dash(dash(1.0, 1.0, 0.0));
    let run = |lengths: &[f32]| {
        let mut b = PathBuilder::new();
        for (i, &length) in lengths.iter().enumerate() {
            b.move_to(pt([0.0, i as f32 * 4.0]))
                .line_to(pt([length, i as f32 * 4.0]));
        }
        let path = b.finish().expect("path");
        path.stroke_mesh(&style, 1.0, TOLERANCE)
    };
    let mesh = run(&[2.0 * limit]).expect("đúng trần");
    assert_eq!(mesh.indices.len() as u64, 6 * MAX_DASHES);
    // Trần tính trên cả path, không theo từng đường con.
    for lengths in [&[2.0 * limit + 1.0][..], &[limit + 1.0, limit + 1.0]] {
        match run(lengths) {
            Err(Error::Budget(message)) => assert!(message.contains("dashes"), "{message}"),
            other => panic!("{lengths:?}: {:?}", other.map(|m| m.indices.len())),
        }
    }
}

#[test]
fn dashes_count_toward_the_work_of_the_path() {
    let line = cut_by_hand(&[&[[0.0, 0.0], [100.0, 0.0]]]);
    let split = |style: StrokeStyle| {
        line.work_split(&MeshStyle::Stroke(style), 1.0, TOLERANCE)
            .expect("split")
    };
    let front = stroke_front_units(2);
    // Nét liền: công như trước khi có nét đứt. Hai bước: mô hình công đếm cả cạnh đóng ngầm của đường mở.
    let plain = split(solid(2.0));
    assert_eq!((plain.check, plain.lyon), (front, 2 * weights::STEP_STROKE));
    // Chu kỳ 10 px trên 100 px: 10 nét, mỗi nét một đoạn thẳng.
    let dashed = split(solid(2.0).with_dash(dash(5.0, 5.0, 0.0)));
    assert_eq!(
        (dashed.check, dashed.lyon),
        (
            front + 2 * weights::DASH_STEP + 10 * weights::DASH,
            10 * weights::STEP_STROKE
        )
    );
    // Đầu tròn: hai cung mỗi nét, nên nhiều nét rộng vượt trần công của path dù chưa tới trần số nét.
    let long = cut_by_hand(&[&[[0.0, 0.0], [2.0 * MAX_DASHES as f32, 0.0]]]);
    let round = solid(200.0)
        .with_cap(LineCap::Round)
        .with_dash(dash(1.0, 1.0, 0.0));
    assert!(matches!(
        long.stroke_mesh(&round, 1.0, TOLERANCE),
        Err(Error::Budget(_))
    ));
}

/// Mẩu nét ngắn hơn tolerance ở đầu hay cuối đường chéo: đầu `Square` không được xoay về trục toạ độ.
#[test]
fn a_sliver_at_an_end_does_not_draw_a_turned_square_cap() {
    let line = cut_by_hand(&[&[[0.0, 0.0], [60.0, 80.0]]]);
    for (what, d) in [
        ("cuối", dash(10.0, 9.995, 0.0)),
        ("đầu", dash(10.0, 9.995, 9.975)),
    ] {
        let style = solid(4.0).with_cap(LineCap::Square).with_dash(d);
        let mesh = line.stroke_mesh(&style, 1.0, TOLERANCE).expect("mesh");
        assert!(!mesh.positions.is_empty());
        for p in &mesh.positions {
            let away = (p[0] * 0.8 - p[1] * 0.6).abs();
            assert!(away < 2.01, "{what}: {p:?} cách đường {away}");
        }
    }
}

#[test]
fn a_contour_inside_a_gap_draws_nothing() {
    let line = cut_by_hand(&[&[[0.0, 0.0], [3.0, 0.0]]]);
    let style = solid(2.0).with_dash(dash(10.0, 10.0, 12.0));
    let mesh = line.stroke_mesh(&style, 1.0, TOLERANCE).expect("mesh");
    assert_eq!(mesh, Mesh::default());
}

/// `StrokeStyle` lớn thêm vì mẫu nét đứt, nhưng một lệnh vẽ thì không: `Primitive` rộng bằng biến thể lớn nhất.
#[test]
fn the_pattern_does_not_make_a_primitive_larger() {
    let (path, rect) = (size_of::<PathPrimitive>(), size_of::<RectPrimitive>());
    assert!(path <= rect, "{path} > {rect}");
}
