//! Bấm chọn: tia, hộp bao và vật gần nhất mà tia chạm.
//!
//! Hộp bao loại nhanh từng vật, rồi mới thử từng tam giác. Phép thử hộp chạy trong không gian cảnh, không nghịch đảo ma
//! trận, nên vật bị ép dẹt (engine vẫn vẽ) vẫn chọn được.
//!
//! Dữ liệu hỏng không gây panic: vật có ma trận engine không vẽ, tam giác có đỉnh không hữu hạn hay chỉ số trỏ ra ngoài
//! đều bị bỏ qua.

use glam::{DMat4, DVec3, Mat4, Vec3, Vec4};

/// Hộp bao theo trục.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    pub min: DVec3,
    pub max: DVec3,
}

impl Aabb {
    /// Hộp của các đỉnh hữu hạn; `None` khi không có đỉnh nào.
    fn of(positions: &[[f32; 3]]) -> Option<Self> {
        positions
            .iter()
            .map(|p| Vec3::from(*p).as_dvec3())
            .filter(|p| p.is_finite())
            .map(|p| Self { min: p, max: p })
            .reduce(Self::union)
    }

    fn union(self, other: Self) -> Self {
        Self {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }

    /// Hộp bao của hộp này sau khi đặt bằng `model`.
    fn transformed(&self, model: &DMat4) -> Self {
        let origin = model.w_axis.truncate();
        let mut out = Self {
            min: origin,
            max: origin,
        };
        for axis in 0..3 {
            let column = model.col(axis).truncate();
            let (a, b) = (column * self.min[axis], column * self.max[axis]);
            out.min += a.min(b);
            out.max += a.max(b);
        }
        out
    }

    /// Tia có đi qua hộp ở khoảng cách từ `ray.t_min` tới `limit` không. Hộp được nới một ít cho sai số làm tròn: chỉ được
    /// nhận thừa, không được loại nhầm vật mà phép thử tam giác nhận (hộp của vật phẳng dày 0).
    fn touches(&self, ray: &Ray, limit: f64) -> bool {
        let reach = self.min.abs().max(self.max.abs()) + ray.origin.abs();
        let pad = reach.max_element() * 1.0e-12;
        let (mut enter, mut leave) = (ray.t_min, limit);
        for axis in 0..3 {
            let low = self.min[axis] - pad - ray.origin[axis];
            let high = self.max[axis] + pad - ray.origin[axis];
            let dir = ray.dir[axis];
            if dir == 0.0 {
                if low > 0.0 || high < 0.0 {
                    return false;
                }
                continue;
            }
            let (a, b) = (low / dir, high / dir);
            enter = enter.max(a.min(b));
            leave = leave.min(a.max(b));
        }
        enter <= leave
    }
}

/// Tia trong không gian cảnh. `dir` dài 1; chỉ xét khoảng cách trong `[t_min, t_max]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ray {
    pub origin: DVec3,
    pub dir: DVec3,
    pub t_min: f64,
    pub t_max: f64,
}

/// Hình của một lưới để bấm chọn. `MeshData` của engine không cho đọc lại đỉnh, nên ứng dụng giữ bản riêng.
#[derive(Debug, Clone)]
pub struct Mesh {
    positions: Vec<[f32; 3]>,
    indices: Vec<u32>,
    bounds: Aabb,
}

impl Mesh {
    /// Nhận đỉnh và chỉ số (mỗi ba chỉ số một tam giác, phần lẻ bị bỏ). `None` khi không có đỉnh hữu hạn nào.
    pub fn new(positions: Vec<[f32; 3]>, indices: Vec<u32>) -> Option<Self> {
        let bounds = Aabb::of(&positions)?;
        Some(Self {
            positions,
            indices,
            bounds,
        })
    }
}

/// Một vật trong cảnh: lưới và ma trận đặt vật theo cột, như `Object3d` của engine.
#[derive(Debug, Clone, Copy)]
pub struct Object<'a> {
    pub mesh: &'a Mesh,
    pub transform: [[f32; 4]; 4],
}

impl Object<'_> {
    /// Ma trận đặt vật; `None` khi engine bỏ vật này lúc vẽ (ADR 0020 QĐ-7): không hữu hạn, hoặc hàng cuối khác
    /// (0, 0, 0, 1).
    fn model(&self) -> Option<DMat4> {
        let model = Mat4::from_cols_array_2d(&self.transform);
        (model.is_finite() && model.row(3) == Vec4::W).then(|| model.as_dmat4())
    }
}

/// Chỗ tia chạm cảnh.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// Số thứ tự vật trong danh sách.
    pub object: usize,
    /// Số thứ tự tam giác trong lưới của vật.
    pub triangle: usize,
    /// Khoảng cách từ gốc tia.
    pub distance: f64,
    /// Điểm chạm.
    pub point: DVec3,
}

/// Hộp bao của mọi vật vẽ được; `None` khi không có vật nào.
pub fn scene_bounds(objects: &[Object<'_>]) -> Option<Aabb> {
    objects
        .iter()
        .filter_map(|o| Some(o.mesh.bounds.transformed(&o.model()?)))
        .reduce(Aabb::union)
}

/// Vật gần nhất mà `ray` chạm, cả hai mặt. Bằng khoảng cách thì vật (rồi tam giác) đứng trước thắng, như thứ tự vẽ của
/// engine.
pub fn pick(objects: &[Object<'_>], ray: &Ray) -> Option<Hit> {
    let mut best: Option<Hit> = None;
    for (object, o) in objects.iter().enumerate() {
        let Some(model) = o.model() else { continue };
        let limit = best.map_or(ray.t_max, |hit| hit.distance);
        if !o.mesh.bounds.transformed(&model).touches(ray, limit) {
            continue;
        }
        if let Some((triangle, distance)) = nearest_triangle(o.mesh, &model, ray)
            && best.is_none_or(|hit| distance < hit.distance)
        {
            best = Some(Hit {
                object,
                triangle,
                distance,
                point: ray.origin + ray.dir * distance,
            });
        }
    }
    best
}

/// Tích có hướng của hai thành phần x, y. `cross2(a, b)` là số đối đúng từng bit của `cross2(b, a)`.
fn cross2(a: DVec3, b: DVec3) -> f64 {
    a.x * b.y - a.y * b.x
}

/// Tam giác gần nhất của `mesh` và khoảng cách tới nó.
///
/// Phép thử kín của Woop, Benthin và Wald (2013), như `pick` của engine: đưa đỉnh về hệ trục của tia, nơi tia là trục z.
/// Hai tam giác chung cạnh nhận hai hàm cạnh đối nhau đúng từng bit, nên tia không lọt qua cạnh chung.
fn nearest_triangle(mesh: &Mesh, model: &DMat4, ray: &Ray) -> Option<(usize, f64)> {
    let kz = ray.dir.abs().max_position();
    let (kx, ky) = ((kz + 1) % 3, (kz + 2) % 3);
    let scale = 1.0 / ray.dir[kz];
    let (sx, sy) = (ray.dir[kx] * scale, ray.dir[ky] * scale);
    let local = |i: u32| {
        let p = Vec3::from(*mesh.positions.get(i as usize)?).as_dvec3();
        let p = model.transform_point3(p) - ray.origin;
        Some(DVec3::new(
            p[kx] - sx * p[kz],
            p[ky] - sy * p[kz],
            p[kz] * scale,
        ))
    };
    let mut best: Option<(usize, f64)> = None;
    for (triangle, &[a, b, c]) in mesh.indices.as_chunks::<3>().0.iter().enumerate() {
        let (Some(a), Some(b), Some(c)) = (local(a), local(b), local(c)) else {
            continue;
        };
        let edges = DVec3::new(cross2(c, b), cross2(a, c), cross2(b, a));
        if edges.min_element() < 0.0 && edges.max_element() > 0.0 {
            continue;
        }
        let area = edges.element_sum();
        // Tam giác suy biến, hoặc nhìn đúng theo cạnh.
        if area == 0.0 {
            continue;
        }
        let distance = edges.dot(DVec3::new(a.z, b.z, c.z)) / area;
        // Đỉnh không hữu hạn cho NaN hoặc vô cực, không nằm trong khoảng nào.
        if (ray.t_min..=ray.t_max).contains(&distance) && best.is_none_or(|(_, d)| distance < d) {
            best = Some((triangle, distance));
        }
    }
    best
}
