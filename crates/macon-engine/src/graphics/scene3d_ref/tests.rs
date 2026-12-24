//! Test của bộ vẽ chuẩn: so với giá trị tính tay và với tia chọn vật, một đường tính độc lập với raster.

use std::f32::consts::FRAC_PI_2;

use super::*;
use crate::graphics::scene3d::pick;
use crate::graphics::scene3d::tests::cube;

pub(crate) const TARGET: Target = Target::new(64, 48);
const CLEAR: [f64; 4] = [0.0, 0.0, 0.0, 0.0];
const RED: [f64; 3] = [1.0, 0.0, 0.0];
const GREEN: [f64; 3] = [0.0, 1.0, 0.0];
const BLUE: [f64; 3] = [0.0, 0.0, 1.0];
/// Chỉ ánh sáng nền: màu ra đúng bằng màu vật.
const FLAT: Light = Light {
    to_light: Vec3::Z,
    diffuse: 0.0,
    ambient: 1.0,
};

fn opaque(c: [f64; 3]) -> [f64; 4] {
    [c[0], c[1], c[2], 1.0]
}

/// Mắt ở `z` nhìn gốc, góc mở 90°.
fn front(z: f32, near: f32, far: f32) -> Camera {
    Camera::look_at(Vec3::Z * z, Vec3::ZERO, Vec3::Y, FRAC_PI_2, near, far).unwrap()
}

/// Tứ giác `a b c d` (ngược chiều kim đồng hồ khi nhìn từ phía trước), pháp tuyến theo đỉnh.
pub(crate) fn quad(corners: [[f32; 3]; 4], normals: [[f32; 3]; 4]) -> MeshData {
    MeshData::new(corners.into(), normals.into(), vec![0, 1, 2, 0, 2, 3]).unwrap()
}

/// Hình vuông nửa cạnh `h` trong mặt z = 0, nhìn về +Z.
fn wall(h: f32) -> MeshData {
    quad(
        [[-h, -h, 0.0], [h, -h, 0.0], [h, h, 0.0], [-h, h, 0.0]],
        [[0.0, 0.0, 1.0]; 4],
    )
}

fn object(mesh: &MeshData, model: Mat4, color: [f64; 3]) -> Object<'_> {
    Object { mesh, model, color }
}

fn same(a: [f64; 4], b: [f64; 4]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1.0e-6)
}

/// So từng mẫu với vật gần nhất theo tia (dùng với [`FLAT`]). Raster snap đỉnh về 1/256 px nên mẫu sát biên có thể khác:
/// chỉ bỏ qua mẫu mà tia ở bốn điểm cách nó 1/128 px không cùng một kết quả. Trả số mẫu đã so và số bỏ qua.
fn compare_with_rays(mode: Mode, camera: &Camera, objects: &[Object<'_>]) -> (usize, usize) {
    let image = render(TARGET, mode, camera, &FLAT, CLEAR, objects);
    let size = (TARGET.width, TARGET.height);
    let nearest = |x: f64, y: f64| {
        let ray = camera.ray(x, y, size).unwrap();
        objects
            .iter()
            .filter_map(|o| Some((pick(o.mesh, &o.model, &ray)?.distance, opaque(o.color))))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(CLEAR, |(_, color)| color)
    };
    let (mut compared, mut skipped) = (0, 0);
    for y in 0..TARGET.height {
        for x in 0..TARGET.width {
            for (s, o) in mode.offsets().iter().enumerate() {
                let px = f64::from(x) + o[0] as f64 / NODES as f64;
                let py = f64::from(y) + o[1] as f64 / NODES as f64;
                let want = nearest(px, py);
                let e = 1.0 / 128.0;
                let around = [(e, e), (e, -e), (-e, e), (-e, -e)];
                if around.iter().any(|d| nearest(px + d.0, py + d.1) != want) {
                    skipped += 1;
                    continue;
                }
                let got = image.sample(x, y, s);
                assert_eq!(got, want, "pixel ({x}, {y}) mẫu {s}");
                compared += 1;
            }
        }
    }
    (compared, skipped)
}

#[test]
fn an_empty_scene_is_the_clear_color() {
    let clear = [0.1, 0.2, 0.3, 0.5];
    let image = render(
        TARGET,
        Mode::Msaa4,
        &front(5.0, 0.1, 10.0),
        &FLAT,
        clear,
        &[],
    );
    assert!(same(image.pixel(3, 4), clear));
    assert_eq!(image.depth(3, 4, 2), 0.0);
}

#[test]
fn a_facing_wall_has_the_analytic_depth_and_extent() {
    // Cách 4, góc mở 90°, cao 48 px: một đơn vị là 6 px. Tường nửa cạnh 2 phủ x 20..44, y 12..36.
    let mesh = wall(2.0);
    let image = render(
        TARGET,
        Mode::Aliased,
        &front(4.0, 1.0, 9.0),
        &FLAT,
        CLEAR,
        &[object(&mesh, Mat4::IDENTITY, RED)],
    );
    for y in 0..TARGET.height {
        for x in 0..TARGET.width {
            let inside = (20..44).contains(&x) && (12..36).contains(&y);
            let (color, depth) = if inside {
                (opaque(RED), 5.0 / 32.0)
            } else {
                (CLEAR, 0.0)
            };
            assert_eq!(image.pixel(x, y), color, "({x}, {y})");
            assert!((image.depth(x, y, 0) - depth).abs() < 1.0e-6, "({x}, {y})");
        }
    }
}

#[test]
fn an_edge_through_a_pixel_covers_half_of_its_four_samples() {
    // Một đơn vị là 6 px, tâm ở x = 32: cạnh phải ở 32 + 6 × 1,75 = 42,5.
    let mesh = wall(1.75);
    let image = render(
        TARGET,
        Mode::Msaa4,
        &front(4.0, 1.0, 9.0),
        &FLAT,
        CLEAR,
        &[object(&mesh, Mat4::IDENTITY, RED)],
    );
    assert!(same(image.pixel(41, 24), opaque(RED)));
    assert!(same(image.pixel(42, 24), [0.5, 0.0, 0.0, 0.5]));
    assert!(same(image.pixel(43, 24), CLEAR));
}

#[test]
fn coincident_walls_keep_the_first_in_the_list() {
    // ADR 0020 QĐ-3: hai mặt trùng nhau tuyệt đối thì depth bằng nhau từng bit, vật đứng trước thắng.
    let mesh = wall(2.0);
    let camera = front(4.0, 1.0, 9.0);
    for mode in Mode::ALL {
        for (first, second) in [(RED, GREEN), (GREEN, RED)] {
            let draw =
                |objects: &[Object<'_>]| render(TARGET, mode, &camera, &FLAT, CLEAR, objects);
            let both = draw(&[
                object(&mesh, Mat4::IDENTITY, first),
                object(&mesh, Mat4::IDENTITY, second),
            ]);
            assert_eq!(
                both,
                draw(&[object(&mesh, Mat4::IDENTITY, first)]),
                "{mode:?}"
            );
            assert!(same(both.pixel(32, 24), opaque(first)), "{mode:?}");
        }
    }
}

#[test]
fn crossing_walls_swap_at_their_intersection() {
    // Hai tường chéo nhau ở x = 0: nửa trái thấy tường này, nửa phải thấy tường kia, đường giao ở đúng giữa đích.
    let mesh = wall(3.0);
    let right_near = Mat4::from_rotation_y(-0.6);
    let left_near = Mat4::from_rotation_y(0.6);
    for mode in Mode::ALL {
        let image = render(
            TARGET,
            mode,
            &front(8.0, 1.0, 20.0),
            &FLAT,
            CLEAR,
            &[
                object(&mesh, right_near, RED),
                object(&mesh, left_near, GREEN),
            ],
        );
        for x in 27..37 {
            let want = if x < 32 { GREEN } else { RED };
            assert!(same(image.pixel(x, 24), opaque(want)), "{mode:?} x = {x}");
        }
    }
}

fn interlocked() -> (MeshData, [Mat4; 3]) {
    (
        cube(1.0),
        [
            Mat4::from_rotation_y(0.5),
            Mat4::from_translation(Vec3::new(0.8, 0.5, 0.4)) * Mat4::from_rotation_x(0.7),
            Mat4::from_translation(Vec3::new(-0.6, -0.7, 0.9)) * Mat4::from_rotation_z(0.4),
        ],
    )
}

fn corner_camera() -> Camera {
    let eye = Vec3::new(2.0, 2.5, 4.5);
    Camera::look_at(eye, Vec3::ZERO, Vec3::Y, 0.8, 0.1, 100.0).unwrap()
}

#[test]
fn interlocked_cubes_match_the_ray_oracle() {
    let (mesh, [a, b, c]) = interlocked();
    let objects = [
        object(&mesh, a, RED),
        object(&mesh, b, GREEN),
        object(&mesh, c, BLUE),
    ];
    for mode in Mode::ALL {
        let (compared, skipped) = compare_with_rays(mode, &corner_camera(), &objects);
        let all = compared + skipped;
        assert!(skipped * 50 < all, "{mode:?}: bỏ qua {skipped} / {all}");
    }
}

#[test]
fn object_order_does_not_change_the_image() {
    let (mesh, models) = interlocked();
    let light = Light {
        to_light: Vec3::new(1.0, 2.0, 3.0),
        diffuse: 0.7,
        ambient: 0.3,
    };
    let colors = [RED, GREEN, BLUE];
    let draw = |order: [usize; 3]| {
        let objects = order.map(|i| object(&mesh, models[i], colors[i]));
        render(
            TARGET,
            Mode::Msaa4,
            &corner_camera(),
            &light,
            CLEAR,
            &objects,
        )
    };
    let first = draw([0, 1, 2]);
    assert!(first.color.iter().any(|c| c[1] > 0.0), "ảnh trống");
    for order in [[0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
        assert_eq!(draw(order), first, "{order:?}");
    }
}

/// Sàn y = −1 chạy từ trước mặt ra sau lưng camera, rộng hơn đích nhiều lần.
fn floor() -> MeshData {
    quad(
        [
            [-500.0, -1.0, 500.0],
            [500.0, -1.0, 500.0],
            [500.0, -1.0, -500.0],
            [-500.0, -1.0, -500.0],
        ],
        [[0.0, 1.0, 0.0]; 4],
    )
}

#[test]
fn geometry_behind_the_camera_is_clipped() {
    let floor = floor();
    let objects = [object(&floor, Mat4::IDENTITY, GREEN)];
    let camera = front(3.0, 0.1, 100.0);
    let (compared, skipped) = compare_with_rays(Mode::Msaa4, &camera, &objects);
    assert!(skipped * 20 < compared, "bỏ qua {skipped} / {compared}");
    let image = render(TARGET, Mode::Aliased, &camera, &FLAT, CLEAR, &objects);
    assert_eq!(image.pixel(32, 47), opaque(GREEN));
    assert_eq!(image.pixel(32, 10), CLEAR);
    assert!(image.depth.iter().all(|d| (0.0..=1.0).contains(d)));
}

#[test]
fn near_and_far_planes_cut_a_cube_open() {
    // Mặt gần (z = 1) cắt mất mặt trước, mặt xa (z = -0,2) cắt mất mặt sau: nhìn xuyên qua khối, chỉ còn các vách bên.
    let mesh = cube(1.0);
    let tilt = Mat4::from_rotation_y(0.3) * Mat4::from_rotation_x(0.2);
    let objects = [object(&mesh, tilt, RED)];
    let camera = front(2.0, 1.0, 2.2);
    for mode in Mode::ALL {
        let (compared, skipped) = compare_with_rays(mode, &camera, &objects);
        assert!(skipped * 20 < compared, "bỏ qua {skipped} / {compared}");
    }
    let image = render(TARGET, Mode::Aliased, &camera, &FLAT, CLEAR, &objects);
    assert_eq!(image.pixel(32, 24), CLEAR);
    assert!(image.color.contains(&opaque(RED)));
}

/// Màu ở giữa đích của một tường đỏ đặt bằng `model`, đèn theo `to_light`, 0,25 nền và 0,75 đèn.
fn lit(mesh: &MeshData, model: Mat4, to_light: Vec3) -> f64 {
    let light = Light {
        to_light,
        diffuse: 0.75,
        ambient: 0.25,
    };
    let camera = front(4.0, 0.1, 20.0);
    let objects = [object(mesh, model, RED)];
    render(TARGET, Mode::Msaa4, &camera, &light, CLEAR, &objects).pixel(32, 24)[0]
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1.0e-5, "{a} khác {b}");
}

#[test]
fn light_follows_the_angle_to_the_normal() {
    let mesh = wall(1.0);
    let id = Mat4::IDENTITY;
    close(lit(&mesh, id, Vec3::Z * 9.0), 1.0);
    let s = std::f64::consts::FRAC_1_SQRT_2;
    close(lit(&mesh, id, Vec3::new(0.0, 1.0, 1.0)), 0.25 + 0.75 * s);
    close(lit(&mesh, id, Vec3::NEG_Z), 0.25);
}

#[test]
fn both_sides_are_lit_as_seen() {
    let mesh = wall(1.0);
    // Quay lưng: thấy mặt sau, pháp tuyến lật về phía mắt.
    close(lit(&mesh, Mat4::from_rotation_y(3.0), Vec3::Z), {
        0.25 + 0.75 * 3.0_f64.cos().abs()
    });
    // Ma trận soi gương đổi chiều đỉnh nhưng không đổi mặt nào đang hướng về mắt.
    close(
        lit(&mesh, Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0)), Vec3::Z),
        1.0,
    );
}

#[test]
fn normals_stay_perpendicular_under_uneven_scale() {
    // Tường nghiêng 45° quanh X rồi kéo dài gấp 3 theo Y: mặt có dốc y = −3z, pháp tuyến ∝ (0, 1, 3).
    let model =
        Mat4::from_scale(Vec3::new(1.0, 3.0, 1.0)) * Mat4::from_rotation_x(-FRAC_PI_2 / 2.0);
    let want = 0.25 + 0.75 * 3.0 / 10.0_f64.sqrt();
    close(lit(&wall(1.0), model, Vec3::Z), want);
}

#[test]
fn normals_interpolate_in_perspective() {
    // Sàn có pháp tuyến đổi dần theo z. Màu ở pixel phải ứng với điểm mà tia của pixel chạm sàn.
    let (near, far) = (Vec3::Y, Vec3::new(0.0, 1.0, 1.0).normalize());
    let (z0, z1) = (0.0, -20.0);
    let mesh = quad(
        [
            [-9.0, -1.0, z0],
            [9.0, -1.0, z0],
            [9.0, -1.0, z1],
            [-9.0, -1.0, z1],
        ],
        [near, near, far, far].map(|n| n.to_array()),
    );
    let light = Light {
        to_light: Vec3::Y,
        diffuse: 1.0,
        ambient: 0.0,
    };
    let camera = front(2.0, 0.1, 100.0);
    let objects = [object(&mesh, Mat4::IDENTITY, RED)];
    let image = render(TARGET, Mode::Msaa4, &camera, &light, CLEAR, &objects);
    for y in [27, 30, 33] {
        let size = (TARGET.width, TARGET.height);
        let ray = camera.ray(32.5, f64::from(y) + 0.5, size).unwrap();
        let hit = pick(&mesh, &Mat4::IDENTITY, &ray).unwrap();
        let t = hit.point.z / f64::from(z1);
        let n = near.as_dvec3().lerp(far.as_dvec3(), t).normalize();
        // Đỉnh snap về 1/256 px nên điểm tính màu lệch chút ít.
        let got = image.pixel(32, y)[0];
        assert!((got - n.y).abs() < 2.0e-3, "y = {y}: {got} khác {}", n.y);
    }
}

#[test]
fn unusable_matrices_draw_nothing() {
    let mesh = cube(1.0);
    // Hàng cuối khác (0, 0, 0, 1): phép chiếu, không phải phép đặt vật.
    let mut projective = Mat4::IDENTITY;
    projective.x_axis.w = 0.1;
    let infinite = Mat4::from_scale(Vec3::splat(f32::INFINITY));
    for model in [Mat4::ZERO, infinite, projective] {
        let objects = [object(&mesh, model, RED)];
        let camera = front(4.0, 0.1, 20.0);
        let image = render(TARGET, Mode::Msaa4, &camera, &FLAT, CLEAR, &objects);
        assert!(image.color.iter().all(|c| *c == CLEAR));
    }
}

/// Cảnh như nhau, dời xa gốc `offset`.
fn boxes_around(offset: Vec3) -> (Camera, [Mat4; 2]) {
    let eye = offset + Vec3::new(2.0, 2.5, 4.5);
    let place = |at: Vec3, turn: Mat4| Mat4::from_translation(offset + at) * turn;
    (
        Camera::look_at(eye, offset, Vec3::Y, 0.8, 0.1, 100.0).unwrap(),
        [
            place(Vec3::ZERO, Mat4::from_rotation_y(0.5)),
            place(Vec3::new(1.0, 0.5, 0.5), Mat4::from_rotation_x(0.7)),
        ],
    )
}

#[test]
fn a_scene_far_from_the_origin_looks_like_the_same_scene_at_the_origin() {
    let mesh = cube(1.0);
    let draw = |offset: Vec3| {
        let (camera, [a, b]) = boxes_around(offset);
        let objects = [object(&mesh, a, RED), object(&mesh, b, GREEN)];
        render(TARGET, Mode::Msaa4, &camera, &FLAT, CLEAR, &objects)
    };
    let (here, there) = (draw(Vec3::ZERO), draw(Vec3::X * 1.0e6));
    assert!(here.color.contains(&opaque(GREEN)));
    assert!(here.color == there.color);
    for (a, b) in here.depth.iter().zip(&there.depth) {
        assert!((a - b).abs() < 1.0e-6, "{a} khác {b}");
    }
}

/// Cầu bán kính 1 có pháp tuyến mịn.
fn sphere() -> MeshData {
    const STACKS: u32 = 12;
    const SLICES: u32 = 16;
    let mut points = Vec::new();
    let mut indices = Vec::new();
    for i in 0..=STACKS {
        let (ring, y) = (i as f32 * std::f32::consts::PI / STACKS as f32).sin_cos();
        for j in 0..=SLICES {
            let (z, x) = (j as f32 * std::f32::consts::TAU / SLICES as f32).sin_cos();
            points.push([ring * x, y, ring * z]);
            if i < STACKS && j < SLICES {
                let a = i * (SLICES + 1) + j;
                let b = a + SLICES + 1;
                indices.extend([a, b + 1, b, a, a + 1, b + 1]);
            }
        }
    }
    MeshData::new(points.clone(), points, indices).unwrap()
}

/// Một cảnh để so GPU với bộ vẽ chuẩn.
pub(crate) struct Case {
    pub(crate) name: &'static str,
    pub(crate) meshes: Vec<MeshData>,
    /// Lưới thứ mấy, ma trận, màu.
    pub(crate) objects: Vec<(usize, Mat4, [f64; 3])>,
    pub(crate) camera: Camera,
    pub(crate) light: Light,
    pub(crate) clear: [f64; 4],
}

impl Case {
    fn objects(&self) -> Vec<Object<'_>> {
        let objects = self.objects.iter();
        objects
            .map(|&(mesh, model, color)| object(&self.meshes[mesh], model, color))
            .collect()
    }

    /// So ảnh 8 bit `gpu` của cảnh này với bộ vẽ chuẩn.
    pub(crate) fn compare(&self, mode: Mode, gpu: &[[u8; 4]]) -> Comparison {
        let (camera, light) = (&self.camera, &self.light);
        compare(
            gpu,
            TARGET,
            mode,
            camera,
            light,
            self.clear,
            &self.objects(),
        )
    }

    /// Ảnh 8 bit của chính bộ vẽ chuẩn.
    fn codes(&self, mode: Mode) -> Vec<[u8; 4]> {
        let (camera, light) = (&self.camera, &self.light);
        render(TARGET, mode, camera, light, self.clear, &self.objects()).codes()
    }
}

const ORANGE: [f64; 3] = [0.8, 0.25, 0.1];
const TEAL: [f64; 3] = [0.05, 0.5, 0.4];
const SAND: [f64; 3] = [0.6, 0.5, 0.3];

pub(crate) fn cases() -> Vec<Case> {
    let light = |x: f32, y: f32, z: f32| Light {
        to_light: Vec3::new(x, y, z),
        diffuse: 0.8,
        ambient: 0.15,
    };
    let (cube_mesh, [a, b, c]) = interlocked();
    let (far_camera, [far_a, far_b]) = boxes_around(Vec3::new(1.0e6, 0.0, -1.0e6));
    let stretch = Mat4::from_translation(Vec3::new(-0.9, 0.0, 0.0))
        * Mat4::from_rotation_z(0.6)
        * Mat4::from_scale(Vec3::new(1.0, 0.45, 0.8));
    let mirror = Mat4::from_translation(Vec3::new(1.1, 0.2, 0.0))
        * Mat4::from_scale(Vec3::new(-0.9, 0.9, 0.9));
    let slope = [Vec3::Y, Vec3::new(0.0, 1.0, 1.0).normalize()].map(|n| n.to_array());
    let ramp = quad(
        [
            [-9.0, -1.0, 0.0],
            [9.0, -1.0, 0.0],
            [9.0, -1.0, -20.0],
            [-9.0, -1.0, -20.0],
        ],
        [slope[0], slope[0], slope[1], slope[1]],
    );
    vec![
        Case {
            name: "ba khối đan nhau",
            meshes: vec![cube_mesh.clone()],
            objects: vec![(0, a, ORANGE), (0, b, TEAL), (0, c, SAND)],
            camera: corner_camera(),
            light: light(1.0, 2.0, 3.0),
            clear: [0.02, 0.03, 0.05, 1.0],
        },
        Case {
            name: "sàn ra sau lưng camera",
            meshes: vec![floor(), cube_mesh.clone()],
            objects: vec![(0, Mat4::IDENTITY, SAND), (1, a, ORANGE)],
            camera: front(4.0, 0.1, 60.0),
            light: light(0.3, 1.0, 0.5),
            clear: CLEAR,
        },
        Case {
            name: "mặt gần và mặt xa cắt khối",
            meshes: vec![cube_mesh.clone()],
            objects: vec![(
                0,
                Mat4::from_rotation_y(0.3) * Mat4::from_rotation_x(0.2),
                TEAL,
            )],
            camera: front(2.0, 1.0, 2.2),
            light: light(-1.0, 1.0, 2.0),
            clear: CLEAR,
        },
        Case {
            name: "cầu mịn kéo giãn và soi gương, nền trong",
            meshes: vec![sphere()],
            objects: vec![(0, stretch, ORANGE), (0, mirror, TEAL)],
            camera: Camera::look_at(Vec3::Z * 4.0, Vec3::ZERO, Vec3::Y, 0.8, 0.1, 100.0).unwrap(),
            // Nền cộng đèn vượt 1 ở phần sáng nhất: phép chặn trên phải có mặt.
            light: Light {
                diffuse: 1.0,
                ..light(1.0, 1.0, 1.0)
            },
            clear: [0.05, 0.1, 0.02, 0.5],
        },
        Case {
            name: "cảnh cách gốc một triệu đơn vị",
            meshes: vec![cube_mesh],
            objects: vec![(0, far_a, ORANGE), (0, far_b, TEAL)],
            camera: far_camera,
            light: light(1.0, 2.0, 3.0),
            clear: CLEAR,
        },
        Case {
            name: "pháp tuyến nội suy theo phối cảnh",
            meshes: vec![ramp],
            objects: vec![(0, Mat4::IDENTITY, SAND)],
            camera: front(2.0, 0.1, 100.0),
            light: light(0.0, 1.0, 0.0),
            clear: CLEAR,
        },
    ]
}

#[test]
fn comparison_accepts_its_own_image_and_checks_nearly_every_pixel() {
    for case in cases() {
        for mode in Mode::ALL {
            let result = case.compare(mode, &case.codes(mode));
            let (name, seen) = (case.name, (result.covered, result.uncertain));
            assert!(result.failures.is_empty(), "{name} {mode:?}");
            assert!(result.covered > 300, "{name} {mode:?}: {seen:?}");
            assert!(result.within_gate(), "{name} {mode:?}: {seen:?}");
            println!("{name} {mode:?}: có vật {}, không chắc {}", seen.0, seen.1);
        }
    }
}

#[test]
fn comparison_rejects_one_code_past_its_tolerance_and_half_a_pixel_of_motion() {
    for case in cases() {
        for mode in Mode::ALL {
            let codes = case.codes(mode);
            let off = |by: u8| -> Vec<[u8; 4]> {
                let bump = |c: &[u8; 4]| [c[0], c[1].checked_add(by).unwrap(), c[2], c[3]];
                codes.iter().map(bump).collect()
            };
            assert!(case.compare(mode, &off(1)).failures.is_empty());
            // Ở 4 mẫu, pixel có mẫu khác nhau được làm tròn hai lần.
            let too_far = if mode == Mode::Msaa4 { 3 } else { 2 };
            let result = case.compare(mode, &off(too_far));
            let certain = codes.len() - result.uncertain;
            // Pixel mép và pixel có pháp tuyến đổi nhanh có khoảng rộng hơn; chúng là số ít.
            let caught = result.failures.len();
            assert!(
                caught * 10 >= certain * 8,
                "{} {mode:?}: {caught}",
                case.name
            );

            let moved = Variant {
                shift: [0.5, 0.5],
                ..Variant::default()
            };
            let (camera, light) = (&case.camera, &case.light);
            let objects = case.objects();
            let moved = render_variant(TARGET, mode, camera, light, case.clear, &objects, &moved);
            let caught = case.compare(mode, &moved.codes()).failures.len();
            assert!(caught >= 5, "{} {mode:?}: {caught}", case.name);
        }
    }
}

#[test]
fn a_smooth_sphere_is_bright_where_it_faces_the_light() {
    let mesh = sphere();
    let light = Light {
        to_light: Vec3::Z,
        diffuse: 1.0,
        ambient: 0.0,
    };
    let objects = [object(&mesh, Mat4::IDENTITY, RED)];
    let camera = front(4.0, 0.1, 20.0);
    let image = render(TARGET, Mode::Aliased, &camera, &light, CLEAR, &objects);
    assert!(image.pixel(32, 24)[0] > 0.98);
}
