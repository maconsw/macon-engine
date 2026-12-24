//! Bấm chọn: giá trị tính tay, dữ liệu hỏng, và so với cách duyệt thẳng mọi tam giác.

use glam::{DMat4, DVec3, Mat4, Quat, Vec3};

use super::Rng;
use super::viewer::orbit::Orbit;
use super::viewer::pick::{Hit, Mesh, Object, Ray, pick, scene_bounds};

const SIZE: (u32, u32) = (320, 200);

/// Tam giác vuông ở mặt phẳng z = 0, góc vuông ở gốc, cạnh 1 theo +X và 2 theo +Y.
fn triangle() -> Mesh {
    Mesh::new(
        vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 2.0, 0.0]],
        vec![0, 1, 2],
    )
    .unwrap()
}

fn at(mesh: &Mesh, transform: Mat4) -> Object<'_> {
    Object {
        mesh,
        transform: transform.to_cols_array_2d(),
    }
}

/// Tia từ z = 10 đi thẳng về −Z, tại `(x, y)`.
fn down(x: f64, y: f64) -> Ray {
    Ray {
        origin: DVec3::new(x, y, 10.0),
        dir: DVec3::NEG_Z,
        t_min: 0.0,
        t_max: 100.0,
    }
}

#[test]
fn the_nearest_object_wins_whatever_the_order() {
    let mesh = triangle();
    let far = at(&mesh, Mat4::from_translation(Vec3::Z * -3.0));
    let near = at(&mesh, Mat4::from_translation(Vec3::Z * 2.0));
    for (objects, object) in [([far, near], 1), ([near, far], 0)] {
        assert_eq!(
            pick(&objects, &down(0.25, 0.5)),
            Some(Hit {
                object,
                triangle: 0,
                distance: 8.0,
                point: DVec3::new(0.25, 0.5, 2.0),
            })
        );
    }
    assert_eq!(pick(&[far, near], &down(0.9, 1.9)), None);
    assert_eq!(pick(&[], &down(0.25, 0.5)), None);
}

#[test]
fn coincident_objects_give_the_first_one() {
    // Như thứ tự vẽ của engine (ADR 0020 QĐ-3): trùng nhau tuyệt đối thì vật đứng trước thắng.
    let mesh = triangle();
    let objects = [at(&mesh, Mat4::IDENTITY); 3];
    assert_eq!(pick(&objects, &down(0.25, 0.5)).unwrap().object, 0);
    // Trong một lưới cũng vậy.
    let positions = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 2.0, 0.0]];
    let twice = Mesh::new(positions, vec![0, 1, 2, 0, 1, 2]).unwrap();
    let hit = pick(&[at(&twice, Mat4::IDENTITY)], &down(0.25, 0.5)).unwrap();
    assert_eq!(hit.triangle, 0);
}

#[test]
fn near_and_far_limits_hide_objects() {
    let mesh = triangle();
    let objects = [
        at(&mesh, Mat4::from_translation(Vec3::Z * 2.0)),
        at(&mesh, Mat4::IDENTITY),
    ];
    let with = |t_min, t_max| {
        let ray = Ray {
            t_min,
            t_max,
            ..down(0.25, 0.5)
        };
        pick(&objects, &ray).map(|h| h.object)
    };
    assert_eq!(with(0.0, 100.0), Some(0));
    assert_eq!(with(8.5, 100.0), Some(1));
    assert_eq!(with(8.5, 9.5), None);
}

#[test]
fn mirrored_and_stretched_objects_are_hit_where_they_are_drawn() {
    let mesh = triangle();
    // Soi gương theo X, kéo dài theo Y: tam giác nằm ở x ∈ [−1, 0], y ∈ [0, 20].
    let objects = [at(&mesh, Mat4::from_scale(Vec3::new(-1.0, 10.0, 1.0)))];
    let hit = pick(&objects, &down(-0.25, 12.0)).unwrap();
    assert_eq!((hit.distance, hit.point.x), (10.0, -0.25));
    assert_eq!(pick(&objects, &down(0.25, 0.5)), None);
    // Nhìn từ phía sau: vẫn chọn được, vì engine vẽ cả hai mặt.
    let behind = Ray {
        origin: DVec3::new(-0.25, 12.0, -10.0),
        dir: DVec3::Z,
        ..down(0.0, 0.0)
    };
    assert_eq!(pick(&objects, &behind).unwrap().distance, 10.0);
}

#[test]
fn a_flattened_object_can_still_be_picked() {
    // Ma trận không nghịch đảo được, engine vẫn vẽ.
    let mesh = Mesh::new(
        vec![[-1.0, -1.0, 5.0], [1.0, -1.0, -5.0], [0.0, 1.0, 1.0]],
        vec![0, 1, 2],
    )
    .unwrap();
    let objects = [at(&mesh, Mat4::from_scale(Vec3::new(1.0, 1.0, 0.0)))];
    assert_eq!(pick(&objects, &down(0.0, 0.0)).unwrap().distance, 10.0);
}

#[test]
fn rays_do_not_slip_through_shared_edges() {
    let quad = Mesh::new(
        vec![
            [-1.0, -1.0, 0.0],
            [1.0, -1.0, 0.0],
            [1.0, 1.0, 0.0],
            [-1.0, 1.0, 0.0],
        ],
        vec![0, 1, 2, 0, 2, 3],
    )
    .unwrap();
    let turn = Mat4::from_rotation_y(0.7) * Mat4::from_rotation_x(0.3);
    for k in -9..=9 {
        let s = f64::from(k) / 10.0;
        let p = turn.as_dmat4().transform_point3(DVec3::new(s, s, 0.0));
        for origin in [DVec3::new(0.3, 0.1, 10.0), DVec3::new(-4.0, 3.0, 7.0)] {
            let ray = Ray {
                origin,
                dir: (p - origin).normalize(),
                t_min: 0.0,
                t_max: 100.0,
            };
            let hit = pick(&[at(&quad, turn)], &ray).expect("tia lọt qua đường chéo");
            assert!((hit.point - p).length() < 1.0e-9);
        }
    }
}

#[test]
fn rays_do_not_slip_between_adjacent_floor_tiles() {
    // Hai viên gạch là hai vật, hộp bao dày 0, chung cạnh x = 0,1: làm tròn ở phép thử hộp không được loại cả hai.
    let tile = |x0: f32| {
        Mesh::new(
            vec![
                [x0, -1.0, 0.0],
                [x0 + 1.0, -1.0, 0.0],
                [x0 + 1.0, 1.0, 0.0],
                [x0, 1.0, 0.0],
            ],
            vec![0, 1, 2, 0, 2, 3],
        )
        .unwrap()
    };
    let (left, right) = (tile(-1.0), tile(0.0));
    let place = Mat4::from_translation(Vec3::new(0.1, 0.2, 0.3));
    let floor = [at(&left, place), at(&right, place)];
    let seam = place.as_dmat4().transform_point3(DVec3::ZERO);
    let mut rng = Rng(11);
    for _ in 0..2000 {
        let p = seam + DVec3::Y * f64::from(rng.range(-0.99, 0.99));
        let from = [0; 3].map(|_| f64::from(rng.range(-5.0, 5.0)));
        let origin = DVec3::new(from[0], from[1], from[2].abs() + 1.0);
        let ray = Ray {
            origin,
            dir: (p - origin).normalize(),
            t_min: 0.0,
            t_max: 100.0,
        };
        assert!(pick(&floor, &ray).is_some(), "lọt ở {p} từ {origin}");
    }
}

#[test]
fn the_rim_of_a_flat_box_is_still_inside_it() {
    // Tia song song hai trục của hộp bao dày 0, đi đúng vào mép hộp.
    let mesh = triangle();
    let objects = [at(&mesh, Mat4::IDENTITY)];
    for (x, y) in [(0.0, 0.0), (0.0, 1.0), (0.5, 0.0), (1.0, 0.0), (0.0, 2.0)] {
        assert!(pick(&objects, &down(x, y)).is_some(), "{x} {y}");
    }
}

#[test]
fn broken_objects_are_skipped_and_the_rest_still_work() {
    let good = triangle();
    let nan = f32::NAN;
    // Tam giác đầu có đỉnh NaN, thứ hai có đỉnh vô cực, thứ ba trỏ ra ngoài, thứ tư và năm suy biến; chỉ thứ sáu lành.
    // Hai chỉ số cuối lẻ ra.
    let mixed = Mesh::new(
        vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 2.0, 0.0],
            [nan, 0.0, 0.0],
            [f32::INFINITY, 0.0, 0.0],
            [2.0, 0.0, 0.0],
        ],
        vec![0, 1, 3, 0, 4, 2, 0, 1, 99, 0, 0, 0, 0, 1, 5, 0, 1, 2, 0, 1],
    )
    .unwrap();
    let mut projective = Mat4::IDENTITY;
    projective.x_axis.w = 0.5;
    let objects = [
        at(&good, Mat4::from_scale(Vec3::new(1.0, nan, 1.0))),
        at(&good, Mat4::from_translation(Vec3::X * f32::INFINITY)),
        at(&good, projective),
        at(&good, Mat4::from_scale(Vec3::ZERO)),
        at(&mixed, Mat4::IDENTITY),
    ];
    let hit = pick(&objects, &down(0.25, 0.5)).unwrap();
    assert_eq!((hit.object, hit.triangle, hit.distance), (4, 5, 10.0));
    let bounds = scene_bounds(&objects).unwrap();
    assert_eq!(bounds.min, DVec3::ZERO);
    assert_eq!(bounds.max, DVec3::new(2.0, 2.0, 0.0));
}

#[test]
fn a_mesh_or_scene_without_usable_points_has_no_bounds() {
    assert!(Mesh::new(vec![], vec![]).is_none());
    assert!(Mesh::new(vec![[f32::NAN, 0.0, 0.0]], vec![0, 0, 0]).is_none());
    assert_eq!(scene_bounds(&[]), None);
    let mesh = triangle();
    let broken = at(&mesh, Mat4::from_scale(Vec3::splat(f32::NAN)));
    assert_eq!(scene_bounds(&[broken]), None);
}

#[test]
fn scene_bounds_cover_every_placed_object() {
    let mesh = triangle();
    let objects = [
        at(&mesh, Mat4::from_scale(Vec3::new(-3.0, 1.0, 1.0))),
        at(&mesh, Mat4::from_translation(Vec3::new(5.0, -7.0, 2.0))),
    ];
    let b = scene_bounds(&objects).unwrap();
    assert_eq!(b.min, DVec3::new(-3.0, -7.0, 0.0));
    assert_eq!(b.max, DVec3::new(6.0, 2.0, 2.0));
}

// ---- so với cách duyệt thẳng ----

/// Dữ liệu gốc của một vật ngẫu nhiên, để cách duyệt thẳng không đọc gì từ mã được thử.
struct Raw {
    positions: Vec<[f32; 3]>,
    indices: Vec<u32>,
    transform: Mat4,
    flat: bool,
    mirrored: bool,
}

impl Raw {
    /// Ba đỉnh của mỗi tam giác, đã đặt vào cảnh; `None` khi chỉ số trỏ ra ngoài.
    fn placed(&self) -> impl Iterator<Item = Option<[DVec3; 3]>> + '_ {
        let m: DMat4 = self.transform.as_dmat4();
        self.indices.as_chunks::<3>().0.iter().map(move |t| {
            let corner = |i: u32| {
                let p = self.positions.get(i as usize)?;
                Some(m.transform_point3(Vec3::from(*p).as_dvec3()))
            };
            Some([corner(t[0])?, corner(t[1])?, corner(t[2])?])
        })
    }
}

fn random_object(rng: &mut Rng) -> Raw {
    let mut positions = Vec::new();
    let mut indices = Vec::new();
    for _ in 0..1 + rng.below(20) {
        let base = positions.len() as u32;
        for _ in 0..3 {
            positions.push([0; 3].map(|_| rng.range(-1.0, 1.0)));
        }
        let corners = match rng.below(12) {
            0 => [base, base, base + 1],
            1 => {
                positions[base as usize + 1][rng.below(3)] = f32::NAN;
                [base, base + 1, base + 2]
            }
            2 => [base, base + 1, 1000],
            _ => [base, base + 1, base + 2],
        };
        indices.extend(corners);
    }
    let mut scale = Vec3::from([0; 3].map(|_| rng.range(0.05, 3.0)));
    let mirrored = rng.below(2) == 0;
    if mirrored {
        scale[rng.below(3)] *= -1.0;
    }
    let flat = rng.below(5) == 0;
    if flat {
        scale[rng.below(3)] = 0.0;
    }
    if rng.below(12) == 0 {
        scale.x = f32::NAN;
    }
    let turn = Quat::from_euler(
        glam::EulerRot::XYZ,
        rng.range(-3.0, 3.0),
        rng.range(-3.0, 3.0),
        rng.range(-3.0, 3.0),
    );
    let place = Vec3::from([0; 3].map(|_| rng.range(-4.0, 4.0)));
    Raw {
        positions,
        indices,
        transform: Mat4::from_scale_rotation_translation(scale, turn, place),
        flat,
        mirrored,
    }
}

/// Duyệt mọi tam giác của mọi vật bằng Möller–Trumbore: không hộp bao, không đổi hệ trục.
fn brute_force(scene: &[Raw], ray: &Ray) -> Option<(usize, usize, f64)> {
    let mut best: Option<(usize, usize, f64)> = None;
    for (object, raw) in scene.iter().enumerate() {
        for (triangle, corners) in raw.placed().enumerate() {
            let Some([a, b, c]) = corners else { continue };
            let (ab, ac) = (b - a, c - a);
            let across = ray.dir.cross(ac);
            let det = ab.dot(across);
            if det == 0.0 || det.is_nan() {
                continue;
            }
            let from = ray.origin - a;
            let u = from.dot(across) / det;
            let q = from.cross(ab);
            let v = ray.dir.dot(q) / det;
            let t = ac.dot(q) / det;
            if u >= 0.0
                && v >= 0.0
                && u + v <= 1.0
                && (ray.t_min..=ray.t_max).contains(&t)
                && best.is_none_or(|(_, _, d)| t < d)
            {
                best = Some((object, triangle, t));
            }
        }
    }
    best
}

/// Dung sai đặt trước khi chạy: khoảng cách lệch tương đối tối đa 1e-6.
#[test]
fn picking_agrees_with_testing_every_triangle() {
    let mut rng = Rng(0x3D);
    let (mut hits, mut misses, mut mirrored, mut flat) = (0, 0, 0, 0);
    for round in 0..200 {
        let mut scene: Vec<Raw> = (0..1 + rng.below(7))
            .map(|_| random_object(&mut rng))
            .collect();
        if rng.below(4) == 0 {
            // Bản chép trùng khít: vật đứng trước phải thắng.
            let first = &scene[0];
            let copy = Raw {
                positions: first.positions.clone(),
                indices: first.indices.clone(),
                ..*first
            };
            scene.push(copy);
        }
        let meshes: Vec<Mesh> = scene
            .iter()
            .map(|r| Mesh::new(r.positions.clone(), r.indices.clone()).unwrap())
            .collect();
        let objects: Vec<Object<'_>> = meshes
            .iter()
            .zip(&scene)
            .map(|(m, r)| at(m, r.transform))
            .collect();
        let Some(bounds) = scene_bounds(&objects) else {
            continue;
        };
        let mut orbit = Orbit::fit(bounds, SIZE).unwrap();
        orbit.rotate(rng.range(-3.0, 3.0), rng.range(-1.5, 1.5));
        orbit.zoom(rng.range(0.1, 1.2));
        let view = orbit.view();
        for _ in 0..100 {
            let (x, y) = (rng.range(0.0, 320.0), rng.range(0.0, 200.0));
            let ray = view.ray(f64::from(x), f64::from(y), SIZE).unwrap();
            let got = pick(&objects, &ray);
            let want = brute_force(&scene, &ray);
            let place = format!("cảnh {round}, pixel ({x}, {y}): {got:?}, đúng {want:?}");
            let (Some(got), Some((object, triangle, distance))) = (got, want) else {
                assert!(got.is_none() && want.is_none(), "{place}");
                misses += 1;
                continue;
            };
            assert_eq!(got.object, object, "{place}");
            assert!((got.distance / distance - 1.0).abs() < 1.0e-6, "{place}");
            // Vật bị ép dẹt có nhiều tam giác nằm chồng trên một mặt phẳng: số thứ tự do sai số làm tròn quyết.
            if scene[object].flat {
                flat += 1;
            } else {
                assert_eq!(got.triangle, triangle, "{place}");
            }
            mirrored += usize::from(scene[object].mirrored);
            hits += 1;
        }
    }
    println!("trúng {hits}, trượt {misses}, soi gương {mirrored}, ép dẹt {flat}");
    assert!(hits > 1000 && misses > 1000 && mirrored > 300 && flat > 50);
}
