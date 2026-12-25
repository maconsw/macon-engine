//! Mô hình tự dựng, dùng chung cho hai ví dụ 3D (`scene3d_headless`, `model_viewer`) và ảnh golden 3D (`tests/image.rs`).
//! Không GPU, không đọc tệp. Mặt trước mọi tam giác hướng ra ngoài.

use std::f32::consts::{PI, TAU};

use glam::{Mat4, Vec3};
use macon_engine::geometry::Color;
use macon_engine::graphics::Light3d;

/// Lưới tam giác: mỗi đỉnh một pháp tuyến, mỗi ba chỉ số một tam giác.
#[derive(Debug, Clone, Default)]
pub struct Shape {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
}

/// Một vật: lưới, chỗ đặt và màu.
#[derive(Debug, Clone)]
pub struct Solid {
    pub shape: Shape,
    pub transform: Mat4,
    pub color: Color,
}

/// Khối lập phương cạnh 2 quanh gốc, mỗi mặt bốn đỉnh riêng nên cạnh sắc.
fn cube() -> Shape {
    let mut shape = Shape::default();
    for axis in 0..3 {
        for sign in [1.0, -1.0] {
            let mut normal = [0.0; 3];
            normal[axis] = sign;
            let n = Vec3::from(normal);
            // `u × v = n`, nên đi (-u-v), (+u-v), (+u+v), (-u+v) là ngược chiều kim đồng hồ khi nhìn từ ngoài.
            let u = Vec3::new(normal[2], normal[0], normal[1]).abs();
            let v = n.cross(u);
            let first = shape.positions.len() as u32;
            for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                shape.positions.push((n + u * a + v * b).to_array());
                shape.normals.push(normal);
            }
            shape
                .indices
                .extend([0, 1, 2, 0, 2, 3].map(|corner| first + corner));
        }
    }
    shape
}

/// Vòng xuyến quanh trục Y: bán kính vòng `major`, bán kính ống `minor`, pháp tuyến trơn.
fn torus(major: f32, minor: f32, around: u32, tube: u32) -> Shape {
    let mut shape = Shape::default();
    for i in 0..around {
        let (sin_u, cos_u) = (TAU * i as f32 / around as f32).sin_cos();
        for j in 0..tube {
            let (sin_v, cos_v) = (TAU * j as f32 / tube as f32).sin_cos();
            let normal = Vec3::new(cos_v * cos_u, sin_v, cos_v * sin_u);
            let ring = Vec3::new(cos_u, 0.0, sin_u) * major;
            shape.positions.push((ring + normal * minor).to_array());
            shape.normals.push(normal.to_array());
            let at = |i: u32, j: u32| (i % around) * tube + j % tube;
            let (a, b, c, d) = (at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j));
            shape.indices.extend([a, b, c, a, c, d]);
        }
    }
    shape
}

/// Mô hình mẫu, cao khoảng 2 đơn vị quanh gốc: bệ, vòng xuyến nghiêng và khối lập phương lồng trong vòng.
pub fn model() -> Vec<Solid> {
    let tilt = Mat4::from_rotation_x(PI / 5.0);
    vec![
        Solid {
            shape: cube(),
            transform: Mat4::from_translation(Vec3::new(0.0, -0.95, 0.0))
                * Mat4::from_scale(Vec3::new(1.3, 0.08, 1.3)),
            color: Color::rgb(0.55, 0.6, 0.7),
        },
        Solid {
            shape: torus(0.8, 0.22, 48, 24),
            transform: tilt,
            color: Color::rgb(0.95, 0.55, 0.15),
        },
        Solid {
            shape: cube(),
            transform: Mat4::from_rotation_y(PI / 6.0) * tilt * Mat4::from_scale(Vec3::splat(0.34)),
            color: Color::rgb(0.2, 0.65, 0.85),
        },
    ]
}

/// Đèn chung: từ trên, bên phải, phía trước.
pub fn light() -> Light3d {
    Light3d::new([0.5, 1.0, 0.8], 0.85, 0.2)
}
