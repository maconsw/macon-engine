//! Bộ vẽ 3D chuẩn ở CPU (chỉ cho test, ADR 0020 QĐ-9): ảnh mà pass 3D trên GPU phải khớp.
//!
//! - Đỉnh đi qua ma trận `f32` như GPU nhận, phần còn lại tính bằng `f64`.
//! - Cắt theo mặt gần, mặt xa và một dải bảo vệ quanh đích, rồi dùng raster của `path_ref` (snap 1/256 px, luật
//!   top-left, một mẫu hay bốn mẫu chuẩn).
//! - Depth đảo, so từng mẫu: lớn hơn thì thay. Hai mặt trùng nhau tuyệt đối thì vật vẽ trước thắng.
//! - Màu tính một lần cho mỗi tam giác ở mỗi pixel, tại tâm pixel; tâm không bị phủ thì tại trọng tâm các mẫu bị phủ.
//! - Ảnh là trung bình các mẫu trong màu tuyến tính.

use std::collections::BTreeSet;

use glam::{DMat3, DMat4, DVec3, DVec4, Mat4, Vec3};

use super::path_ref::{Mode, NODES, Raster, Target, edge_function};
use super::scene3d::{Camera, MeshData};

mod tests;

/// Một vật: lưới, ma trận đặt vào cảnh, màu tuyến tính đặc.
pub(crate) struct Object<'a> {
    pub(crate) mesh: &'a MeshData,
    pub(crate) model: Mat4,
    pub(crate) color: [f64; 3],
}

/// Một đèn hướng và ánh sáng nền.
pub(crate) struct Light {
    /// Hướng từ vật tới đèn, không cần dài 1.
    pub(crate) to_light: Vec3,
    pub(crate) diffuse: f64,
    pub(crate) ambient: f64,
}

/// Kết quả: màu tuyến tính đã nhân alpha và depth của từng mẫu.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Image {
    target: Target,
    samples: usize,
    color: Vec<[f64; 4]>,
    depth: Vec<f64>,
}

impl Image {
    fn at(&self, x: u32, y: u32, sample: usize) -> usize {
        (y as usize * self.target.width as usize + x as usize) * self.samples + sample
    }

    /// Màu của một mẫu.
    pub(crate) fn sample(&self, x: u32, y: u32, sample: usize) -> [f64; 4] {
        self.color[self.at(x, y, sample)]
    }

    /// Depth của một mẫu (0 là nền).
    pub(crate) fn depth(&self, x: u32, y: u32, sample: usize) -> f64 {
        self.depth[self.at(x, y, sample)]
    }

    /// Màu của pixel: trung bình các mẫu.
    pub(crate) fn pixel(&self, x: u32, y: u32) -> [f64; 4] {
        let first = self.at(x, y, 0);
        let mut sum = [0.0; 4];
        for c in &self.color[first..first + self.samples] {
            for (s, v) in sum.iter_mut().zip(c) {
                *s += v / self.samples as f64;
            }
        }
        sum
    }
}

/// Vẽ `objects` theo thứ tự lên nền `clear` (tuyến tính, đã nhân alpha).
pub(crate) fn render(
    target: Target,
    mode: Mode,
    camera: &Camera,
    light: &Light,
    clear: [f64; 4],
    objects: &[Object<'_>],
) -> Image {
    let samples = mode.count();
    let mut image = Image {
        target,
        samples,
        color: vec![clear; target.pixels() * samples],
        depth: vec![0.0; target.pixels() * samples],
    };
    let Some(view_proj) = camera.view_proj((target.width, target.height)) else {
        return image;
    };
    // GPU nhận hai ma trận `f32`.
    let view_proj = view_proj.as_mat4().as_dmat4();
    for object in objects.iter().filter(|o| o.model.is_finite()) {
        let model = object.model.as_dmat4();
        let faces = Faces::new(object, &model, &view_proj, camera.eye(), target);
        faces.draw(&mut image, mode, object.color, light);
    }
    image
}

/// Đỉnh trong không gian clip cùng pháp tuyến trong không gian cảnh; cả hai tuyến tính khi cắt.
#[derive(Clone, Copy)]
struct Vertex {
    clip: DVec4,
    normal: DVec3,
}

/// Cắt đa giác lồi theo mặt gần, mặt xa và dải bảo vệ `|x|, |y| ≤ GUARD × w` (đủ xa đích để không đổi mép thấy được).
fn clip(polygon: Vec<Vertex>) -> Vec<Vertex> {
    const GUARD: f64 = 8.0;
    let planes = [
        DVec4::new(0.0, 0.0, -1.0, 1.0),
        DVec4::new(0.0, 0.0, 1.0, 0.0),
        DVec4::new(1.0, 0.0, 0.0, GUARD),
        DVec4::new(-1.0, 0.0, 0.0, GUARD),
        DVec4::new(0.0, 1.0, 0.0, GUARD),
        DVec4::new(0.0, -1.0, 0.0, GUARD),
    ];
    planes.iter().fold(polygon, |polygon, plane| {
        let mut out = Vec::with_capacity(polygon.len() + 1);
        for (i, &a) in polygon.iter().enumerate() {
            let b = polygon[(i + 1) % polygon.len()];
            let (da, db) = (plane.dot(a.clip), plane.dot(b.clip));
            if da >= 0.0 {
                out.push(a);
            }
            if (da >= 0.0) != (db >= 0.0) {
                // Luôn đi từ đỉnh ngoài vào đỉnh trong, để hai tam giác chung cạnh có cùng giao điểm.
                let (from, to, t) = if da < 0.0 {
                    (a, b, da / (da - db))
                } else {
                    (b, a, db / (db - da))
                };
                out.push(Vertex {
                    clip: from.clip + (to.clip - from.clip) * t,
                    normal: from.normal + (to.normal - from.normal) * t,
                });
            }
        }
        out
    })
}

/// Tam giác của một vật sau khi cắt: ba đỉnh liên tiếp là một tam giác.
struct Faces {
    vertices: Vec<Vertex>,
    raster: Raster,
}

impl Faces {
    fn new(
        object: &Object<'_>,
        model: &DMat4,
        view_proj: &DMat4,
        eye: DVec3,
        target: Target,
    ) -> Self {
        let linear = DMat3::from_mat4(*model);
        // Ma trận phụ hợp = định thức × nghịch đảo chuyển vị, không cần ma trận khả nghịch. Ma trận soi gương đảo dấu cả nó
        // lẫn `front` ở dưới, nên hai lần đảo bù nhau trong `side`.
        let normals = DMat3::from_cols(
            linear.y_axis.cross(linear.z_axis),
            linear.z_axis.cross(linear.x_axis),
            linear.x_axis.cross(linear.y_axis),
        );
        let mut vertices = Vec::new();
        for triangle in object.mesh.triangles() {
            let world = triangle.map(|i| {
                let p = Vec3::from(object.mesh.positions()[i as usize]);
                model.transform_point3(p.as_dvec3())
            });
            let front = (world[1] - world[0]).cross(world[2] - world[0]);
            let side = if front.dot(eye - world[0]) < 0.0 {
                -1.0
            } else {
                1.0
            };
            let corner = |k: usize| {
                let n = Vec3::from(object.mesh.normals()[triangle[k] as usize]);
                Vertex {
                    clip: *view_proj * world[k].extend(1.0),
                    normal: (normals * n.as_dvec3()).normalize_or_zero() * side,
                }
            };
            let polygon = clip(vec![corner(0), corner(1), corner(2)]);
            for k in 2..polygon.len() {
                vertices.extend([polygon[0], polygon[k - 1], polygon[k]]);
            }
        }
        let (w, h) = (f64::from(target.width), f64::from(target.height));
        let pixels: Vec<[f64; 2]> = vertices
            .iter()
            .map(|v| {
                let ndc = v.clip / v.clip.w;
                [(ndc.x + 1.0) * 0.5 * w, (1.0 - ndc.y) * 0.5 * h]
            })
            .collect();
        let indices: Vec<u32> = (0..vertices.len() as u32).collect();
        Self {
            raster: Raster::from_pixels(&pixels, &indices, target),
            vertices,
        }
    }

    fn draw(&self, image: &mut Image, mode: Mode, color: [f64; 3], light: &Light) {
        let mut centres = BTreeSet::new();
        self.raster.for_each_cover(Mode::Aliased, |t, x, y, _| {
            centres.insert((t, x, y));
        });
        let mut covers = Vec::new();
        self.raster
            .for_each_cover(mode, |t, x, y, s| covers.push((t, x, y, s)));
        // `for_each_cover` đi hết mẫu của một pixel rồi mới sang pixel khác.
        for group in covers.chunk_by(|a, b| (a.0, a.1, a.2) == (b.0, b.1, b.2)) {
            let (t, x, y, _) = group[0];
            let at = |s: usize| {
                let o = mode.offsets()[s];
                [i64::from(x) * NODES + o[0], i64::from(y) * NODES + o[1]]
            };
            let shade_at = if centres.contains(&(t, x, y)) {
                [
                    i64::from(x) * NODES + NODES / 2,
                    i64::from(y) * NODES + NODES / 2,
                ]
            } else {
                let n = group.len() as i64;
                [0, 1].map(|axis| group.iter().map(|g| at(g.3)[axis]).sum::<i64>() / n)
            };
            let color = self.shade(t, shade_at, color, light);
            for &(_, _, _, s) in group {
                let depth = self.depth(t, at(s));
                let i = image.at(x, y, s);
                if depth > image.depth[i] {
                    image.depth[i] = depth;
                    image.color[i] = color;
                }
            }
        }
    }

    /// Trọng số của ba đỉnh tam giác `t` ở điểm `p` (nút), tuyến tính trên màn hình.
    fn weights(&self, t: usize, p: [i64; 2]) -> DVec3 {
        let v = &self.raster.vertices()[3 * t..3 * t + 3];
        let e = |a: usize, b: usize| edge_function(v[a], v[b], p) as f64;
        let e = DVec3::new(e(1, 2), e(2, 0), e(0, 1));
        e / e.element_sum()
    }

    fn depth(&self, t: usize, p: [i64; 2]) -> f64 {
        let v = &self.vertices[3 * t..3 * t + 3];
        let z = |k: usize| v[k].clip.z / v[k].clip.w;
        self.weights(t, p).dot(DVec3::new(z(0), z(1), z(2)))
    }

    fn shade(&self, t: usize, p: [i64; 2], color: [f64; 3], light: &Light) -> [f64; 4] {
        let v = &self.vertices[3 * t..3 * t + 3];
        // Chia w trước, rồi chuẩn hoá: thừa số 1/w chung không đổi hướng.
        let w = self.weights(t, p);
        let normal = v[0].normal * (w.x / v[0].clip.w)
            + v[1].normal * (w.y / v[1].clip.w)
            + v[2].normal * (w.z / v[2].clip.w);
        let to_light = light.to_light.as_dvec3().normalize_or_zero();
        let facing = normal.normalize_or_zero().dot(to_light).max(0.0);
        let k = (light.ambient + light.diffuse * facing).min(1.0);
        [color[0] * k, color[1] * k, color[2] * k, 1.0]
    }
}
