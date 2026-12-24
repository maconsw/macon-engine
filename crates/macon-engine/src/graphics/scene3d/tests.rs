//! Test của dữ liệu 3D ở CPU: kiểm lưới, phép chiếu, camera xoay quanh vật, tia chọn vật.

use super::*;

const SIZE: (u32, u32) = (320, 200);

/// Hình hộp lập phương tâm ở gốc, nửa cạnh `half`: 24 đỉnh, pháp tuyến theo mặt.
pub(crate) fn cube(half: f32) -> MeshData {
    let (mut positions, mut normals, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    for n in [Vec3::X, Vec3::Y, Vec3::Z] {
        for n in [n, -n] {
            let u = Vec3::new(n.y, n.z, n.x);
            let v = n.cross(u);
            let base = positions.len() as u32;
            for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                positions.push(((n + u * a + v * b) * half).to_array());
                normals.push(n.to_array());
            }
            indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
        }
    }
    MeshData::new(positions, normals, indices).expect("khối hợp lệ")
}

fn triangle() -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<u32>) {
    (
        vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 2.0, 0.0]],
        vec![[0.0, 0.0, 1.0]; 3],
        vec![0, 1, 2],
    )
}

fn camera() -> Camera {
    Camera::look_at(
        Vec3::new(3.0, 2.0, 5.0),
        Vec3::ZERO,
        Vec3::Y,
        0.9,
        0.1,
        1000.0,
    )
    .unwrap()
}

// ---- lưới ----

#[test]
fn mesh_keeps_its_data_and_reports_bounds_and_bytes() {
    let (p, n, i) = triangle();
    let mesh = MeshData::new(p.clone(), n.clone(), i).unwrap();
    assert_eq!(mesh.positions(), p);
    assert_eq!(mesh.normals(), n);
    assert_eq!(mesh.triangles(), [[0, 1, 2]]);
    assert_eq!(mesh.bounds().min, Vec3::ZERO);
    assert_eq!(mesh.bounds().max, Vec3::new(1.0, 2.0, 0.0));
    assert_eq!(mesh.gpu_bytes(), 3 * 24 + 3 * 4);
}

#[test]
fn mesh_normals_become_unit_length_even_at_extreme_magnitudes() {
    let (p, _, i) = triangle();
    let n = vec![[0.0, 0.0, 5.0], [3.0e38, 0.0, 3.0e38], [0.0, 1.0e-40, 0.0]];
    let mesh = MeshData::new(p, n, i).unwrap();
    let h = std::f32::consts::FRAC_1_SQRT_2;
    let want = [[0.0, 0.0, 1.0], [h, 0.0, h], [0.0, 1.0, 0.0]];
    for (got, want) in mesh.normals().iter().zip(want) {
        assert!((Vec3::from(*got) - Vec3::from(want)).length() < 1.0e-6);
    }
}

#[test]
fn mesh_without_vertices_or_triangles_is_empty() {
    let (p, n, _) = triangle();
    assert_eq!(MeshData::new(p, n, vec![]), Err(MeshError::Empty));
    assert_eq!(MeshData::new(vec![], vec![], vec![]), Err(MeshError::Empty));
}

#[test]
fn mesh_rejects_mismatched_counts() {
    let (p, n, i) = triangle();
    assert_eq!(
        MeshData::new(p.clone(), n[..2].to_vec(), i),
        Err(MeshError::NormalCount {
            positions: 3,
            normals: 2
        })
    );
    assert_eq!(
        MeshData::new(p, n, vec![0, 1, 2, 0]),
        Err(MeshError::PartialTriangle { indices: 4 })
    );
}

#[test]
fn mesh_rejects_an_index_past_the_last_vertex() {
    let (p, n, _) = triangle();
    for index in [3, u32::MAX] {
        assert_eq!(
            MeshData::new(p.clone(), n.clone(), vec![0, 1, 2, 0, index, 1]),
            Err(MeshError::IndexOutOfRange { at: 4, index })
        );
    }
}

#[test]
fn mesh_rejects_unusable_numbers() {
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, MAX_COORD * 1.01] {
        let (mut p, n, i) = triangle();
        p[1][2] = bad;
        assert_eq!(
            MeshData::new(p, n, i),
            Err(MeshError::BadPosition { vertex: 1 })
        );
    }
    for bad in [[f32::NAN, 0.0, 1.0], [0.0, f32::INFINITY, 0.0], [0.0; 3]] {
        let (p, mut n, i) = triangle();
        n[2] = bad;
        assert_eq!(
            MeshData::new(p, n, i),
            Err(MeshError::BadNormal { vertex: 2 })
        );
    }
}

#[test]
fn mesh_count_limits_are_inclusive() {
    let (v, t) = (MAX_MESH_VERTICES, MAX_MESH_TRIANGLES);
    assert_eq!(check_counts(v, v, 3 * t), Ok(()));
    assert_eq!(
        check_counts(v + 1, v + 1, 3),
        Err(MeshError::TooManyVertices(v + 1))
    );
    assert_eq!(
        check_counts(3, 3, 3 * (t + 1)),
        Err(MeshError::TooManyTriangles(t + 1))
    );
}

#[test]
fn bounds_give_center_and_enclosing_radius() {
    let b = Aabb {
        min: Vec3::new(-1.0, 0.0, 2.0),
        max: Vec3::new(3.0, 4.0, 4.0),
    };
    assert_eq!(b.center(), Vec3::new(1.0, 2.0, 3.0));
    assert_eq!(b.radius(), 3.0);
}

// ---- camera ----

#[test]
fn projection_puts_known_points_on_known_pixels() {
    // Mắt ở z = 5 nhìn gốc, góc mở 90°: ở khoảng cách 5 nửa chiều cao đích ứng với 5 đơn vị.
    let c = Camera::look_at(
        Vec3::new(0.0, 0.0, 5.0),
        Vec3::ZERO,
        Vec3::Y,
        std::f32::consts::FRAC_PI_2,
        1.0,
        9.0,
    )
    .unwrap();
    let at = |x: f64, y: f64, z: f64| c.project(DVec3::new(x, y, z), SIZE).unwrap();
    let near = |a: DVec3, b: DVec3| assert!((a - b).length() < 1.0e-5, "{a} khác {b}");
    // Depth đảo: near × (far − d) / (d × (far − near)), ở đây (9 − d) / (8d).
    near(at(0.0, 0.0, 0.0), DVec3::new(160.0, 100.0, 0.1));
    // +X sang phải, +Y lên trên (pixel y nhỏ đi), một tỷ lệ cho hai trục.
    near(at(5.0, 5.0, 0.0), DVec3::new(260.0, 0.0, 0.1));
    near(at(0.0, 0.0, 4.0), DVec3::new(160.0, 100.0, 1.0));
    near(at(0.0, 0.0, -4.0), DVec3::new(160.0, 100.0, 0.0));
}

#[test]
fn projection_hides_points_outside_near_and_far() {
    let c = Camera::look_at(Vec3::Z * 5.0, Vec3::ZERO, Vec3::Y, 1.0, 1.0, 9.0).unwrap();
    for z in [4.1, 5.0, 6.0, -4.1] {
        assert_eq!(c.project(DVec3::new(0.0, 0.0, z), SIZE), None, "z = {z}");
    }
}

/// Dung sai đặt trước khi chạy: 1e-6 đơn vị cảnh ở khoảng cách tới 100 (depth đảo, near 0,1, far 1000, `f64`).
#[test]
fn unproject_inverts_project() {
    let c = camera();
    let mut seen = 0;
    for x in -4..=4 {
        for y in -4..=4 {
            for z in -9..=1 {
                let p = DVec3::new(f64::from(x) * 0.7, f64::from(y) * 0.6, f64::from(z) * 10.0);
                let Some(px) = c.project(p, SIZE) else {
                    continue;
                };
                let back = c.unproject(px, SIZE).unwrap();
                assert!((back - p).length() < 1.0e-6, "{p} về {back}");
                seen += 1;
            }
        }
    }
    assert!(seen > 700, "chỉ {seen} điểm nằm trong khoảng nhìn");
}

#[test]
fn camera_rejects_parameters_without_a_projection() {
    let make = |eye: Vec3, up: Vec3, fov, near, far| {
        Camera::look_at(eye, Vec3::ZERO, up, fov, near, far).is_ok()
    };
    let eye = Vec3::Z;
    assert!(make(eye, Vec3::Y, 1.0, 0.1, 10.0));
    assert!(!make(Vec3::ZERO, Vec3::Y, 1.0, 0.1, 10.0));
    assert!(!make(eye, Vec3::Z * -3.0, 1.0, 0.1, 10.0));
    assert!(!make(eye, Vec3::ZERO, 1.0, 0.1, 10.0));
    assert!(!make(Vec3::splat(f32::NAN), Vec3::Y, 1.0, 0.1, 10.0));
    assert!(!make(Vec3::Z * 2.0e9, Vec3::Y, 1.0, 0.1, 10.0));
    for fov in [0.0, -1.0, 3.2, f32::NAN] {
        assert!(!make(eye, Vec3::Y, fov, 0.1, 10.0), "fov {fov}");
    }
    for (near, far) in [
        (0.0, 1.0),
        (-1.0, 1.0),
        (1.0, 1.0),
        (2.0, 1.0),
        (f32::NAN, 1.0),
        (0.1, f32::INFINITY),
    ] {
        assert!(!make(eye, Vec3::Y, 1.0, near, far), "{near}..{far}");
    }
}

#[test]
fn an_empty_target_has_no_projection() {
    let c = camera();
    for size in [(0, 10), (10, 0)] {
        assert_eq!(c.view_proj(size), None);
        assert_eq!(c.project(DVec3::ZERO, size), None);
        assert_eq!(c.ray(0.0, 0.0, size), None);
    }
}

// ---- tia chọn ----

#[test]
fn ray_passes_through_the_point_that_projects_to_its_pixel() {
    let c = camera();
    let p = DVec3::new(0.4, -0.7, 0.9);
    let px = c.project(p, SIZE).unwrap();
    let ray = c.ray(px.x, px.y, SIZE).unwrap();
    let t = (p - ray.origin).length();
    assert!((ray.origin + ray.dir * t - p).length() < 1.0e-9);
    assert!((ray.dir.length() - 1.0).abs() < 1.0e-12);
}

#[test]
fn pick_finds_the_facing_side_of_a_cube() {
    let mesh = cube(1.0);
    // Mỗi trục, mỗi phía: mặt chạm có pháp tuyến hướng về camera, ở khoảng cách 5 − 1.
    for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
        for dir in [axis, -axis] {
            let up = if axis == Vec3::Y { Vec3::Z } else { Vec3::Y };
            let c = Camera::look_at(dir * 5.0, Vec3::ZERO, up, 0.8, 0.1, 100.0).unwrap();
            let hit = pick(&mesh, &Mat4::IDENTITY, &c.ray(170.3, 91.7, SIZE).unwrap()).unwrap();
            let v = mesh.triangles()[hit.triangle][0] as usize;
            assert_eq!(Vec3::from(mesh.normals()[v]), dir);
            assert!((hit.point.dot(dir.as_dvec3()) - 1.0).abs() < 1.0e-9);
            assert!(((hit.point - c.eye()).length() - hit.distance).abs() < 1.0e-9);
        }
    }
}

#[test]
fn pick_follows_the_model_matrix() {
    let mesh = cube(1.0);
    let c = Camera::look_at(Vec3::Z * 10.0, Vec3::ZERO, Vec3::Y, 0.8, 0.1, 100.0).unwrap();
    let ray = c.ray(160.0, 100.0, SIZE).unwrap();
    let scaled = Mat4::from_scale(Vec3::new(1.0, 1.0, 3.0));
    assert!((pick(&mesh, &scaled, &ray).unwrap().distance - 7.0).abs() < 1.0e-9);
    let moved = Mat4::from_translation(Vec3::X * 4.0);
    assert_eq!(pick(&mesh, &moved, &ray), None);
}

#[test]
fn pick_does_not_leak_through_shared_edges_and_corners() {
    let mesh = cube(1.0);
    let c = Camera::look_at(
        Vec3::new(3.0, 4.0, 5.0),
        Vec3::ZERO,
        Vec3::Y,
        0.8,
        0.1,
        100.0,
    )
    .unwrap();
    // Từ mắt tới các điểm trên đường chéo của mặt +Z, trên cạnh chung của +Z và +X, và tới góc gần nhất.
    let mut targets = vec![DVec3::ONE];
    for k in -9..=9 {
        let s = f64::from(k) / 10.0;
        targets.extend([
            DVec3::new(s, s, 1.0),
            DVec3::new(s, -s, 1.0),
            DVec3::new(1.0, s, 1.0),
        ]);
    }
    for p in targets {
        let to = p - c.eye();
        let ray = Ray {
            origin: c.eye(),
            dir: to.normalize(),
            t_min: 0.0,
            t_max: 100.0,
        };
        // Từ mắt này cả ba mặt +X, +Y, +Z đều thấy được, nên mọi điểm trên đều nằm trong đường bao của khối.
        let hit = pick(&mesh, &Mat4::IDENTITY, &ray);
        let hit = hit.unwrap_or_else(|| panic!("tia tới {p} lọt qua"));
        assert!((hit.point - p).length() < 1.0e-9, "{p}: {}", hit.point);
    }
}

#[test]
fn pick_ignores_what_the_near_and_far_planes_hide() {
    let mesh = cube(1.0);
    let hit = |near, far| {
        let c = Camera::look_at(Vec3::Z * 5.0, Vec3::ZERO, Vec3::Y, 0.8, near, far).unwrap();
        pick(&mesh, &Mat4::IDENTITY, &c.ray(160.0, 100.0, SIZE).unwrap())
            .map(|h| h.distance.round())
    };
    assert_eq!(hit(0.1, 100.0), Some(4.0));
    // Mặt gần cắt mất mặt trước: thấy mặt trong của phía sau.
    assert_eq!(hit(5.0, 100.0), Some(6.0));
    assert_eq!(hit(0.1, 3.0), None);
}

#[test]
fn pick_survives_degenerate_input() {
    let ray = camera().ray(160.0, 100.0, SIZE).unwrap();
    let flat = MeshData::new(vec![[0.0; 3]; 3], vec![[0.0, 0.0, 1.0]; 3], vec![0, 1, 2]).unwrap();
    assert_eq!(pick(&flat, &Mat4::IDENTITY, &ray), None);
    assert_eq!(pick(&cube(1.0), &Mat4::ZERO, &ray), None);
    assert_eq!(
        pick(&cube(1.0), &Mat4::from_scale(Vec3::splat(f32::NAN)), &ray),
        None
    );
}

// ---- camera xoay quanh vật ----

const FOV: f32 = 0.8;

fn shifted_box() -> Aabb {
    Aabb {
        min: Vec3::new(9.0, -1.0, -2.0),
        max: Vec3::new(13.0, 5.0, 1.0),
    }
}

#[test]
fn fit_shows_the_whole_box_from_every_side() {
    let b = shifted_box();
    for size in [(320, 200), (200, 320)] {
        let mut o = OrbitCamera::fit(b, FOV, size.0 as f32 / size.1 as f32);
        for _ in 0..12 {
            o.orbit(0.55, 0.2);
            let c = o.camera().unwrap();
            for k in 0..8 {
                let pick = |bit: u32, lo: f32, hi: f32| if (k >> bit) & 1 == 0 { lo } else { hi };
                let corner = Vec3::new(
                    pick(0, b.min.x, b.max.x),
                    pick(1, b.min.y, b.max.y),
                    pick(2, b.min.z, b.max.z),
                );
                let px = c.project(corner.as_dvec3(), size).unwrap();
                assert!((0.0..=f64::from(size.0)).contains(&px.x), "{px}");
                assert!((0.0..=f64::from(size.1)).contains(&px.y), "{px}");
            }
        }
    }
}

#[test]
fn orbit_keeps_the_distance_and_stops_before_the_poles() {
    let b = shifted_box();
    let mut o = OrbitCamera::fit(b, FOV, 1.6);
    let distance = |o: &OrbitCamera| (o.camera().unwrap().eye() - b.center().as_dvec3()).length();
    let start = distance(&o);
    for pitch in [100.0, -200.0] {
        o.orbit(1.0, pitch);
        assert_eq!(o.pitch, OrbitCamera::MAX_PITCH * pitch.signum());
        assert!((distance(&o) - start).abs() < 1.0e-4 * start);
    }
    let before = o;
    o.orbit(f32::NAN, 0.1);
    o.orbit(0.1, f32::INFINITY);
    assert_eq!(o, before);
}

#[test]
fn zoom_scales_the_distance_within_limits() {
    let mut o = OrbitCamera::fit(shifted_box(), FOV, 1.6);
    let start = o.distance;
    o.zoom(0.5);
    assert_eq!(o.distance, start * 0.5);
    for bad in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        o.zoom(bad);
        assert_eq!(o.distance, start * 0.5, "hệ số {bad}");
    }
    for factor in [1.0e-3, 1.0e3] {
        for _ in 0..50 {
            o.zoom(factor);
        }
        assert!(o.camera().is_some(), "hệ số {factor}, cách {}", o.distance);
    }
}

#[test]
fn pan_moves_the_focus_with_the_cursor() {
    let b = shifted_box();
    let mut o = OrbitCamera::fit(b, FOV, 1.6);
    o.orbit(0.7, 0.4);
    o.pan(30.0, -20.0, SIZE.1);
    let px = o
        .camera()
        .unwrap()
        .project(b.center().as_dvec3(), SIZE)
        .unwrap();
    assert!((px.x - 190.0).abs() < 0.01, "{px}");
    assert!((px.y - 80.0).abs() < 0.01, "{px}");
    let before = o;
    o.pan(f32::NAN, 0.0, SIZE.1);
    o.pan(1.0, 1.0, 0);
    assert_eq!(o, before);
}

#[test]
fn fit_accepts_a_single_point() {
    let p = Vec3::new(100.0, 0.0, 0.0);
    let o = OrbitCamera::fit(Aabb { min: p, max: p }, FOV, 1.0);
    let px = o.camera().unwrap().project(p.as_dvec3(), SIZE).unwrap();
    assert!((px.x - 160.0).abs() < 1.0e-3 && (px.y - 100.0).abs() < 1.0e-3);
}

// ---- kiểu đề xuất cho API (WP-3D mục 9) ----

fn camera3d(
    eye: [f32; 3],
    up: [f32; 3],
    fov: f32,
    near: f32,
    far: f32,
) -> Result<Camera3d, CameraError> {
    Camera3d::new(eye, [0.0; 3], up, fov, near, far)
}

const EYE: [f32; 3] = [0.0, 0.0, 5.0];
const UP: [f32; 3] = [0.0, 1.0, 0.0];

#[test]
fn camera3d_projects_like_the_camera_it_wraps() {
    let c = camera3d(EYE, UP, 0.8, 0.1, 100.0).unwrap();
    let want = Camera::look_at(Vec3::Z * 5.0, Vec3::ZERO, Vec3::Y, 0.8, 0.1, 100.0).unwrap();
    assert_eq!(*c.camera(), want);
}

#[test]
fn camera3d_names_the_parameter_it_refuses() {
    let (nan, inf) = (f32::NAN, f32::INFINITY);
    for bad in [nan, inf, -inf, MAX_COORD * 1.01] {
        let refused = Err(CameraError::BadPosition);
        assert_eq!(camera3d([0.0, bad, 5.0], UP, 1.0, 0.1, 10.0), refused);
        let target = Camera3d::new(EYE, [bad, 0.0, 0.0], UP, 1.0, 0.1, 10.0);
        assert_eq!(target, refused);
    }
    assert_eq!(
        camera3d([0.0; 3], UP, 1.0, 0.1, 10.0),
        Err(CameraError::NoDirection)
    );
    // Hướng nhìn là −Z: `up` cùng chiều, ngược chiều, gần song song, bằng 0, không hữu hạn.
    for up in [
        [0.0, 0.0, -2.0],
        [0.0, 0.0, 3.0],
        [1.0e-8, 0.0, 1.0],
        [0.0; 3],
        [nan, 1.0, 0.0],
        [0.0, inf, 0.0],
    ] {
        let got = camera3d(EYE, up, 1.0, 0.1, 10.0);
        assert_eq!(got, Err(CameraError::BadUp), "up {up:?}");
    }
    for fov in [0.0, -1.0, 3.2, nan, inf] {
        let got = camera3d(EYE, UP, fov, 0.1, 10.0);
        assert_eq!(got, Err(CameraError::BadFov), "fov {fov}");
    }
    for (near, far) in [
        (0.0, 1.0),
        (-1.0, 1.0),
        (1.0, 1.0),
        (2.0, 1.0),
        (nan, 1.0),
        (0.1, nan),
        (0.1, inf),
        (inf, inf),
    ] {
        let got = camera3d(EYE, UP, 1.0, near, far);
        assert_eq!(got, Err(CameraError::BadDepthRange), "{near}..{far}");
    }
}

/// Chuỗi này sẽ đi vào `Error::InvalidScene`, nơi lỗi lưới và lỗi camera dùng chung một biến thể (ADR 0020 QĐ-7).
#[test]
fn camera_errors_say_that_the_camera_is_wrong_and_differ() {
    let all = [
        CameraError::BadPosition,
        CameraError::NoDirection,
        CameraError::BadUp,
        CameraError::BadFov,
        CameraError::BadDepthRange,
    ]
    .map(|e| e.to_string());
    for (i, text) in all.iter().enumerate() {
        assert!(text.starts_with("camera "), "{text}");
        assert!(!all[..i].contains(text), "{text}");
    }
}

#[test]
fn light3d_keeps_usable_strengths() {
    let light = Light3d::new([0.0, 3.0, 0.0], 0.75, 0.25).light();
    let want = Light {
        to_light: Vec3::Y * 3.0,
        diffuse: 0.75,
        ambient: 0.25,
    };
    assert_eq!(light, want);
    // Quá 1 không bị kẹp ở đây: công thức màu kẹp tổng.
    assert_eq!(Light3d::new([0.0, 1.0, 0.0], 5.0, 0.0).light().diffuse, 5.0);
}

#[test]
fn light3d_counts_negative_or_non_finite_strengths_as_zero() {
    for bad in [-0.5, f32::MIN, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let diffuse = Light3d::new([0.0, 1.0, 0.0], bad, 0.25).light();
        assert_eq!((diffuse.diffuse, diffuse.ambient), (0.0, 0.25), "{bad}");
        let ambient = Light3d::new([0.0, 1.0, 0.0], 0.75, bad).light();
        assert_eq!((ambient.diffuse, ambient.ambient), (0.75, 0.0), "{bad}");
    }
}

#[test]
fn light3d_without_a_finite_direction_has_none() {
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let light = Light3d::new([1.0, bad, 0.0], 1.0, 0.25).light();
        assert_eq!(light.to_light, Vec3::ZERO, "{bad}");
        assert_eq!(light.ambient, 0.25);
    }
}

fn handle(index: u32) -> MeshHandle {
    MeshHandle::from_raw(RawHandle {
        context: 1,
        index,
        generation: 0,
    })
}

const RED: Color = Color::rgb(1.0, 0.0, 0.0);

#[test]
fn object3d_starts_at_identity_and_takes_a_column_major_transform() {
    let object = Object3d::new(handle(3), RED);
    assert_eq!((object.mesh, object.color), (handle(3), RED));
    assert_eq!(object.model(), Some(Mat4::IDENTITY));

    let mut columns = Mat4::IDENTITY.to_cols_array_2d();
    columns[3] = [1.0, 2.0, 3.0, 1.0];
    let moved = object.with_transform(columns);
    assert_eq!(moved.transform, columns);
    let model = moved.model().unwrap();
    assert_eq!(model.transform_point3(Vec3::ZERO), Vec3::new(1.0, 2.0, 3.0));
}

#[test]
fn object3d_refuses_a_matrix_that_is_not_finite_or_not_affine() {
    let with = |column: usize, row: usize, value: f32| {
        let mut m = Mat4::IDENTITY.to_cols_array_2d();
        m[column][row] = value;
        Object3d::new(handle(0), RED).with_transform(m).model()
    };
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(with(1, 2, bad), None, "{bad}");
        assert_eq!(with(3, 0, bad), None, "{bad}");
    }
    // Hàng cuối khác (0, 0, 0, 1).
    assert_eq!(with(0, 3, 0.5), None);
    assert_eq!(with(3, 3, 2.0), None);
    assert_eq!(with(3, 3, 0.0), None);
}

/// Ma trận suy biến hợp lệ (ADR 0020 QĐ-2): vật dẹt vẫn là vật.
#[test]
fn object3d_accepts_flattening_and_mirroring_matrices() {
    for scale in [
        Vec3::new(1.0, 0.0, 1.0),
        Vec3::ZERO,
        Vec3::new(-1.0, 1.0, 1.0),
    ] {
        let m = Mat4::from_scale(scale);
        let object = Object3d::new(handle(0), RED).with_transform(m.to_cols_array_2d());
        assert_eq!(object.model(), Some(m), "{scale}");
    }
}

#[test]
fn scene3d_primitive_is_transparent_until_given_a_background() {
    use crate::geometry::{Point, Size};
    let rect = Rect::new(Point::new(10.0, 20.0), Size::new(300.0, 200.0));
    let camera = camera3d(EYE, UP, 0.8, 0.1, 100.0).unwrap();
    let light = Light3d::new([0.0, 1.0, 0.0], 0.8, 0.2);
    let objects = vec![Object3d::new(handle(0), RED), Object3d::new(handle(1), RED)];
    let scene = Scene3dPrimitive::new(rect, camera, light, objects.clone());
    assert_eq!(
        (scene.rect, scene.camera, scene.light),
        (rect, camera, light)
    );
    assert_eq!(*scene.objects, objects[..]);
    assert_eq!(scene.background.a, 0.0);

    let painted = scene.clone().with_background(RED);
    assert_eq!(painted.background, RED);
    // Bản sao dùng chung danh sách vật; cảnh không có vật nào vẫn hợp lệ.
    assert!(Arc::ptr_eq(&painted.objects, &scene.objects));
    assert!(
        Scene3dPrimitive::new(rect, camera, light, [])
            .objects
            .is_empty()
    );
}
