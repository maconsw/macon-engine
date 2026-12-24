//! Dữ liệu 3D ở CPU (ADR 0020): lưới có kiểm hợp lệ, camera, camera xoay quanh vật, tia chọn vật.
//!
//! Chỉ có dữ liệu và toán, chưa vẽ gì: pass GPU là bước sau, bộ vẽ chuẩn ở CPU là `scene3d_ref` (chỉ cho test).
//!
//! Quy ước (ADR 0020 QĐ-2): hệ toạ độ thuận tay phải, Y hướng lên, camera nhìn theo −Z của nó. Mặt trước của tam giác
//! có thứ tự đỉnh ngược chiều kim đồng hồ. Depth **đảo**: mặt gần cho 1, mặt xa cho 0, lớn hơn là gần hơn. Pixel tính
//! từ góc trên-trái, y hướng xuống.

use std::fmt;
use std::sync::Arc;

use glam::{DMat4, DVec3, DVec4, Mat4, Vec3, Vec4};

use crate::geometry::{Color, Rect};
use crate::resource::table::RawHandle;

pub(crate) mod gltf_load;
#[cfg(test)]
pub(crate) mod tests;

/// Số đỉnh nhiều nhất của một lưới (đề xuất, chưa đo).
pub(crate) const MAX_MESH_VERTICES: usize = 1 << 22;
/// Số tam giác nhiều nhất của một lưới (đề xuất, chưa đo).
pub(crate) const MAX_MESH_TRIANGLES: usize = 1 << 22;
/// Trị tuyệt đối lớn nhất của một toạ độ (đỉnh, vị trí camera). Bình phương của nó còn xa trần `f32`.
pub(crate) const MAX_COORD: f32 = 1.0e9;
/// Byte GPU của một đỉnh: vị trí và pháp tuyến, mỗi thứ ba `f32`.
pub(crate) const VERTEX_BYTES: u64 = 24;
/// Byte GPU của một chỉ số `u32`.
pub(crate) const INDEX_BYTES: u64 = 4;

/// Lý do một lưới bị từ chối. Bản công khai sẽ là `Error::InvalidScene` (ADR 0020 QĐ-7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MeshError {
    /// Không có đỉnh hoặc không có tam giác nào.
    Empty,
    /// Số pháp tuyến khác số đỉnh.
    NormalCount { positions: usize, normals: usize },
    /// Số chỉ số không chia hết cho 3.
    PartialTriangle { indices: usize },
    /// Quá [`MAX_MESH_VERTICES`] đỉnh.
    TooManyVertices(usize),
    /// Quá [`MAX_MESH_TRIANGLES`] tam giác.
    TooManyTriangles(usize),
    /// Vị trí của đỉnh có số không hữu hạn hoặc vượt [`MAX_COORD`].
    BadPosition { vertex: usize },
    /// Pháp tuyến của đỉnh có số không hữu hạn hoặc dài bằng 0.
    BadNormal { vertex: usize },
    /// Chỉ số thứ `at` trỏ ra ngoài mảng đỉnh.
    IndexOutOfRange { at: usize, index: u32 },
}

impl fmt::Display for MeshError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Empty => write!(f, "mesh has no vertices or no triangles"),
            Self::NormalCount { positions, normals } => {
                write!(f, "mesh has {positions} positions but {normals} normals")
            }
            Self::PartialTriangle { indices } => {
                write!(f, "mesh index count {indices} is not a multiple of 3")
            }
            Self::TooManyVertices(n) => {
                write!(f, "mesh has {n} vertices, limit is {MAX_MESH_VERTICES}")
            }
            Self::TooManyTriangles(n) => {
                write!(f, "mesh has {n} triangles, limit is {MAX_MESH_TRIANGLES}")
            }
            Self::BadPosition { vertex } => {
                write!(
                    f,
                    "mesh position {vertex} is not finite or exceeds {MAX_COORD:e}"
                )
            }
            Self::BadNormal { vertex } => {
                write!(f, "mesh normal {vertex} is not finite or has zero length")
            }
            Self::IndexOutOfRange { at, index } => {
                write!(f, "mesh index {index} at {at} is out of range")
            }
        }
    }
}

/// Hộp bao theo trục.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Aabb {
    pub(crate) min: Vec3,
    pub(crate) max: Vec3,
}

impl Aabb {
    /// Tâm hộp.
    pub(crate) fn center(&self) -> Vec3 {
        self.min * 0.5 + self.max * 0.5
    }

    /// Bán kính hình cầu tâm [`Aabb::center`] chứa cả hộp.
    pub(crate) fn radius(&self) -> f32 {
        (self.max * 0.5 - self.min * 0.5).length()
    }
}

/// Lưới tam giác đã kiểm. `clone` rẻ: dữ liệu dùng chung, không đổi được sau khi dựng.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MeshData(Arc<MeshInner>);

#[derive(Debug, PartialEq)]
struct MeshInner {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    indices: Vec<u32>,
    bounds: Aabb,
}

impl MeshData {
    /// Kiểm rồi nhận lưới: mỗi đỉnh một vị trí và một pháp tuyến, mỗi ba chỉ số một tam giác. Pháp tuyến được chuẩn hoá.
    pub(crate) fn new(
        positions: Vec<[f32; 3]>,
        normals: Vec<[f32; 3]>,
        indices: Vec<u32>,
    ) -> Result<Self, MeshError> {
        check_counts(positions.len(), normals.len(), indices.len())?;
        let mut bounds = Aabb {
            min: Vec3::INFINITY,
            max: Vec3::NEG_INFINITY,
        };
        for (vertex, p) in positions.iter().enumerate() {
            if !in_range(Vec3::from(*p)) {
                return Err(MeshError::BadPosition { vertex });
            }
            bounds.min = bounds.min.min(Vec3::from(*p));
            bounds.max = bounds.max.max(Vec3::from(*p));
        }
        let mut normals = normals;
        for (vertex, n) in normals.iter_mut().enumerate() {
            // `f64`: bình phương của mọi `f32` khác 0 vẫn khác 0 và hữu hạn.
            let unit = Vec3::from(*n).as_dvec3().try_normalize();
            *n = unit
                .ok_or(MeshError::BadNormal { vertex })?
                .as_vec3()
                .to_array();
        }
        let count = positions.len();
        if let Some(at) = indices.iter().position(|&i| i as usize >= count) {
            return Err(MeshError::IndexOutOfRange {
                at,
                index: indices[at],
            });
        }
        Ok(Self(Arc::new(MeshInner {
            positions,
            normals,
            indices,
            bounds,
        })))
    }

    /// Vị trí các đỉnh.
    pub(crate) fn positions(&self) -> &[[f32; 3]] {
        &self.0.positions
    }

    /// Pháp tuyến đơn vị của các đỉnh.
    pub(crate) fn normals(&self) -> &[[f32; 3]] {
        &self.0.normals
    }

    /// Các tam giác, theo chỉ số đỉnh.
    pub(crate) fn triangles(&self) -> &[[u32; 3]] {
        self.0.indices.as_chunks::<3>().0
    }

    /// Hộp bao của mọi đỉnh, kể cả đỉnh không tam giác nào dùng.
    pub(crate) fn bounds(&self) -> Aabb {
        self.0.bounds
    }

    /// Byte GPU của buffer đỉnh và buffer chỉ số.
    pub(crate) fn gpu_bytes(&self) -> u64 {
        self.0.positions.len() as u64 * VERTEX_BYTES + self.0.indices.len() as u64 * INDEX_BYTES
    }
}

/// Kiểm số lượng, trước khi đọc nội dung.
fn check_counts(positions: usize, normals: usize, indices: usize) -> Result<(), MeshError> {
    if positions == 0 || indices == 0 {
        return Err(MeshError::Empty);
    }
    if positions != normals {
        return Err(MeshError::NormalCount { positions, normals });
    }
    if !indices.is_multiple_of(3) {
        return Err(MeshError::PartialTriangle { indices });
    }
    if positions > MAX_MESH_VERTICES {
        return Err(MeshError::TooManyVertices(positions));
    }
    if indices / 3 > MAX_MESH_TRIANGLES {
        return Err(MeshError::TooManyTriangles(indices / 3));
    }
    Ok(())
}

/// Mọi toạ độ hữu hạn và không quá [`MAX_COORD`] (NaN cho `false`).
fn in_range(p: Vec3) -> bool {
    p.to_array().iter().all(|c| c.abs() <= MAX_COORD)
}

/// Tay cầm tới một lưới của kho (`gpu/meshes.rs`). Huỷ tường minh; thả tay cầm không huỷ gì.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct MeshHandle(pub(crate) RawHandle);

/// Một vật của cảnh: lưới, ma trận đặt vào cảnh, màu tuyến tính đặc.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SceneObject {
    pub(crate) mesh: MeshHandle,
    pub(crate) model: Mat4,
    pub(crate) color: [f64; 3],
}

/// Ô 3D trong danh sách vẽ (ADR 0020 QĐ-1): cảnh vẽ vào `rect` (dp) trên nền `background`. Bản nội bộ của
/// `Scene3dPrimitive` ở `changes/WP-3D.md` mục 9; chữ ký công khai chưa duyệt. `pub` chỉ vì `Primitive` là `pub`.
#[derive(Debug, Clone, PartialEq)]
pub struct Scene3dPrimitive {
    pub(crate) rect: Rect,
    /// Được phép trong suốt để thấy phần 2D bên dưới (QĐ-5).
    pub(crate) background: Color,
    pub(crate) camera: Camera,
    pub(crate) light: Light,
    /// Vẽ theo thứ tự này; chỉ quan trọng khi hai mặt trùng nhau tuyệt đối (vật đứng trước thắng).
    pub(crate) objects: Vec<SceneObject>,
}

/// Một đèn hướng và ánh sáng nền.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Light {
    /// Hướng từ vật tới đèn, không cần dài 1.
    pub(crate) to_light: Vec3,
    pub(crate) diffuse: f64,
    pub(crate) ambient: f64,
}

/// Ma trận đặt vật dùng được: hữu hạn, hàng cuối (0, 0, 0, 1) (ADR 0020 QĐ-7). Vật có ma trận khác thì bị bỏ.
pub(crate) fn usable_model(model: &Mat4) -> bool {
    model.is_finite() && model.row(3) == Vec4::W
}

/// Góc mở dọc nhỏ nhất và lớn nhất (radian).
const FOV_RANGE: (f32, f32) = (0.01, 3.13);

/// Camera phối cảnh đã kiểm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Camera {
    eye: DVec3,
    right: DVec3,
    up: DVec3,
    forward: DVec3,
    tan_half_fov: f64,
    near: f64,
    far: f64,
}

/// Tia trong không gian cảnh. `dir` dài 1; chỉ xét khoảng cách trong `[t_min, t_max]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Ray {
    pub(crate) origin: DVec3,
    pub(crate) dir: DVec3,
    pub(crate) t_min: f64,
    pub(crate) t_max: f64,
}

impl Camera {
    /// Camera ở `eye` nhìn tới `target`. `fov_y` là góc mở dọc (radian). `None` khi tham số không cho một phép chiếu:
    /// số không hữu hạn hoặc quá [`MAX_COORD`], `eye` trùng `target`, `up` song song hướng nhìn, `fov_y` ngoài
    /// [`FOV_RANGE`], hoặc không có `0 < near < far`.
    pub(crate) fn look_at(
        eye: Vec3,
        target: Vec3,
        up: Vec3,
        fov_y: f32,
        near: f32,
        far: f32,
    ) -> Option<Self> {
        if !(in_range(eye) && in_range(target) && up.is_finite()) {
            return None;
        }
        if !(FOV_RANGE.0..=FOV_RANGE.1).contains(&fov_y) {
            return None;
        }
        if !(near > 0.0 && far > near && far.is_finite()) {
            return None;
        }
        let eye = eye.as_dvec3();
        let forward = (target.as_dvec3() - eye).try_normalize()?;
        let side = forward.cross(up.as_dvec3().try_normalize()?);
        if side.length() < 1.0e-6 {
            return None;
        }
        let right = side.normalize();
        Some(Self {
            eye,
            right,
            up: right.cross(forward),
            forward,
            tan_half_fov: (f64::from(fov_y) * 0.5).tan(),
            near: f64::from(near),
            far: f64::from(far),
        })
    }

    /// Vị trí camera.
    pub(crate) fn eye(&self) -> DVec3 {
        self.eye
    }

    /// Ma trận từ cảnh sang clip cho đích `size` pixel (depth đảo, `0 ≤ z ≤ w`). `size` có cạnh 0 thì `None`.
    pub(crate) fn view_proj(&self, size: (u32, u32)) -> Option<DMat4> {
        let aspect = aspect(size)?;
        let (r, u, f) = (self.right, self.up, self.forward);
        let view = DMat4::from_cols(
            DVec4::new(r.x, u.x, -f.x, 0.0),
            DVec4::new(r.y, u.y, -f.y, 0.0),
            DVec4::new(r.z, u.z, -f.z, 0.0),
            DVec4::new(-r.dot(self.eye), -u.dot(self.eye), f.dot(self.eye), 1.0),
        );
        // Ở khoảng cách d = −z: depth = z_clip / d = near × (far − d) / (d × (far − near)).
        let y = 1.0 / self.tan_half_fov;
        let k = self.near / (self.far - self.near);
        let proj = DMat4::from_cols(
            DVec4::new(y / aspect, 0.0, 0.0, 0.0),
            DVec4::new(0.0, y, 0.0, 0.0),
            DVec4::new(0.0, 0.0, k, -1.0),
            DVec4::new(0.0, 0.0, k * self.far, 0.0),
        );
        Some(proj * view)
    }

    /// Pixel và depth của điểm `p`; `None` khi điểm nằm ngoài khoảng `[near, far]`.
    pub(crate) fn project(&self, p: DVec3, size: (u32, u32)) -> Option<DVec3> {
        let m = self.view_proj(size)?;
        let d = (p - self.eye).dot(self.forward);
        if !(self.near..=self.far).contains(&d) {
            return None;
        }
        let ndc = m.project_point3(p);
        let (w, h) = (f64::from(size.0), f64::from(size.1));
        Some(DVec3::new(
            (ndc.x + 1.0) * 0.5 * w,
            (1.0 - ndc.y) * 0.5 * h,
            ndc.z,
        ))
    }

    /// Điểm trong cảnh của pixel và depth `p`: phép ngược của [`Camera::project`].
    pub(crate) fn unproject(&self, p: DVec3, size: (u32, u32)) -> Option<DVec3> {
        let [x, y] = self.slope(p.x, p.y, size)?;
        let d = self.near * self.far / (p.z * (self.far - self.near) + self.near);
        Some(self.eye + (self.forward + self.right * x + self.up * y) * d)
    }

    /// Độ lệch sang phải và lên trên của tia qua pixel `(x, y)`, trên mỗi đơn vị theo hướng nhìn.
    fn slope(&self, x: f64, y: f64, size: (u32, u32)) -> Option<[f64; 2]> {
        let aspect = aspect(size)?;
        let ndc = [
            x / f64::from(size.0) * 2.0 - 1.0,
            1.0 - y / f64::from(size.1) * 2.0,
        ];
        Some([
            ndc[0] * self.tan_half_fov * aspect,
            ndc[1] * self.tan_half_fov,
        ])
    }

    /// Tia từ camera qua điểm pixel `(x, y)`, giới hạn trong khoảng nhìn thấy.
    pub(crate) fn ray(&self, x: f64, y: f64, size: (u32, u32)) -> Option<Ray> {
        let [x, y] = self.slope(x, y, size)?;
        let along = self.forward + self.right * x + self.up * y;
        // `along` tiến 1 đơn vị theo hướng nhìn, nên độ dài của nó đổi khoảng cách tới mặt phẳng thành khoảng cách theo tia.
        let stretch = along.length();
        Some(Ray {
            origin: self.eye,
            dir: along / stretch,
            t_min: self.near * stretch,
            t_max: self.far * stretch,
        })
    }
}

/// Tỷ lệ rộng/cao của đích; `None` khi có cạnh 0.
fn aspect(size: (u32, u32)) -> Option<f64> {
    (size.0 > 0 && size.1 > 0).then(|| f64::from(size.0) / f64::from(size.1))
}

/// Chỗ tia chạm lưới.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Hit {
    /// Số thứ tự tam giác trong lưới.
    pub(crate) triangle: usize,
    /// Khoảng cách từ gốc tia, trong không gian cảnh.
    pub(crate) distance: f64,
    /// Điểm chạm, trong không gian cảnh.
    pub(crate) point: DVec3,
}

/// Tích có hướng của hai thành phần x, y. `cross2(a, b)` là số đối đúng từng bit của `cross2(b, a)`.
fn cross2(a: DVec3, b: DVec3) -> f64 {
    a.x * b.y - a.y * b.x
}

/// Tam giác gần nhất của `mesh` (đặt bằng `model`) mà `ray` chạm, cả hai mặt. Bằng khoảng cách thì lấy tam giác có số
/// thứ tự nhỏ. Kín ở cạnh chung: tia đi đúng cạnh hay đỉnh chung của hai tam giác luôn chạm ít nhất một.
pub(crate) fn pick(mesh: &MeshData, model: &Mat4, ray: &Ray) -> Option<Hit> {
    // Phép thử kín của Woop, Benthin và Wald (2013): đưa đỉnh về hệ trục của tia, nơi tia là trục z. Hàm cạnh của một cạnh
    // chung tính từ cùng hai điểm nên hai tam giác nhận hai số đối nhau đúng từng bit.
    let model = model.as_dmat4();
    let kz = ray.dir.abs().max_position();
    let (kx, ky) = ((kz + 1) % 3, (kz + 2) % 3);
    let scale = 1.0 / ray.dir[kz];
    let (sx, sy) = (ray.dir[kx] * scale, ray.dir[ky] * scale);
    let local = |i: u32| {
        let p = model.transform_point3(Vec3::from(mesh.positions()[i as usize]).as_dvec3());
        let p = p - ray.origin;
        DVec3::new(p[kx] - sx * p[kz], p[ky] - sy * p[kz], p[kz] * scale)
    };
    let mut best: Option<(usize, f64)> = None;
    for (triangle, corners) in mesh.triangles().iter().enumerate() {
        let [a, b, c] = corners.map(local);
        let edges = DVec3::new(cross2(c, b), cross2(a, c), cross2(b, a));
        if edges.min_element() < 0.0 && edges.max_element() > 0.0 {
            continue;
        }
        let area = edges.element_sum();
        if area == 0.0 {
            continue;
        }
        let distance = edges.dot(DVec3::new(a.z, b.z, c.z)) / area;
        // NaN (ma trận hỏng) không nằm trong khoảng nào.
        if (ray.t_min..=ray.t_max).contains(&distance) && best.is_none_or(|(_, d)| distance < d) {
            best = Some((triangle, distance));
        }
    }
    best.map(|(triangle, distance)| Hit {
        triangle,
        distance,
        point: ray.origin + ray.dir * distance,
    })
}

/// Camera xoay quanh một điểm, để xem mô hình.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct OrbitCamera {
    target: Vec3,
    yaw: f32,
    pitch: f32,
    distance: f32,
    fov_y: f32,
    home: Vec3,
    radius: f32,
}

impl OrbitCamera {
    /// Góc ngẩng lớn nhất (radian): dừng trước cực để hướng lên luôn xác định.
    pub(crate) const MAX_PITCH: f32 = 1.55;

    /// Nhìn thẳng (từ phía +Z) vào `bounds`, đủ xa để cả vật nằm trong đích có tỷ lệ rộng/cao `aspect`.
    pub(crate) fn fit(bounds: Aabb, fov_y: f32, aspect: f32) -> Self {
        let fov_y = if fov_y.is_finite() {
            fov_y.clamp(FOV_RANGE.0, FOV_RANGE.1)
        } else {
            1.0
        };
        let aspect = if aspect.is_finite() && aspect > 0.0 {
            aspect
        } else {
            1.0
        };
        let home = bounds.center();
        // Vật suy biến thành điểm vẫn cần một cỡ, đủ lớn để `f32` tách được mắt khỏi đích.
        let radius = bounds
            .radius()
            .max(home.abs().max_element() * 1.0e-4)
            .max(1.0e-6);
        let half = ((fov_y * 0.5).tan() * aspect.min(1.0)).atan();
        Self {
            target: home,
            yaw: 0.0,
            pitch: 0.0,
            distance: radius / half.sin() * 1.02,
            fov_y,
            home,
            radius,
        }
    }

    /// Xoay thêm (radian). Góc ngẩng bị kẹp; số không hữu hạn bị bỏ qua.
    pub(crate) fn orbit(&mut self, yaw: f32, pitch: f32) {
        if yaw.is_finite() && pitch.is_finite() {
            self.yaw = (self.yaw + yaw).rem_euclid(std::f32::consts::TAU);
            self.pitch = (self.pitch + pitch).clamp(-Self::MAX_PITCH, Self::MAX_PITCH);
        }
    }

    /// Nhân khoảng cách với `factor` (nhỏ hơn 1 là lại gần), kẹp theo cỡ vật. `factor` không dương hay không hữu hạn bị bỏ
    /// qua.
    pub(crate) fn zoom(&mut self, factor: f32) {
        if factor.is_finite() && factor > 0.0 {
            let (min, max) = (self.radius * 0.01, self.radius * 1000.0);
            self.distance = (self.distance * factor).clamp(min, max);
        }
    }

    /// Dời để điểm đang nhìn đi theo con trỏ `(dx, dy)` pixel trên đích cao `height` pixel.
    pub(crate) fn pan(&mut self, dx: f32, dy: f32, height: u32) {
        let Some(camera) = self.camera() else {
            return;
        };
        if !(dx.is_finite() && dy.is_finite()) || height == 0 {
            return;
        }
        let per_pixel = 2.0 * f64::from(self.distance) * camera.tan_half_fov / f64::from(height);
        let shift = camera.up * f64::from(dy) - camera.right * f64::from(dx);
        let target = (self.target.as_dvec3() + shift * per_pixel).as_vec3();
        if in_range(target) {
            self.target = target;
        }
    }

    /// Camera hiện tại. `None` khi vật quá nhỏ so với toạ độ của nó để `f32` tách được mắt khỏi đích.
    pub(crate) fn camera(&self) -> Option<Camera> {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        let (sin_pitch, cos_pitch) = self.pitch.sin_cos();
        let back = Vec3::new(cos_pitch * sin_yaw, sin_pitch, cos_pitch * cos_yaw);
        let reach = self.distance + self.target.distance(self.home) + self.radius;
        Camera::look_at(
            self.target + back * self.distance,
            self.target,
            Vec3::Y,
            self.fov_y,
            self.distance * 1.0e-3,
            reach * 1.1,
        )
    }
}
