//! Camera xoay quanh một điểm: vừa khung, xoay, phóng, dời, đều có giới hạn; và tia qua một pixel.
//!
//! Trạng thái giữ bằng `f64`; [`View`] là tham số `f32` đưa thẳng cho engine. Tia bấm chọn tính từ chính [`View`], nên
//! khớp với hình đã vẽ.

use glam::{DVec3, Vec3};

use super::pick::{Aabb, Ray};

/// Góc mở dọc (radian).
pub const FOV_Y: f32 = 0.8;

/// Trị tuyệt đối lớn nhất của toạ độ mà camera của engine nhận (ADR 0020 QĐ-4), chừa một ít cho làm tròn.
const MAX_COORD: f64 = 0.999e9;
/// Góc ngẩng lớn nhất (radian): dừng trước cực để hướng lên luôn xác định, hình không lật.
const MAX_PITCH: f64 = 1.55;
/// Dời được xa vật nhiều nhất bấy nhiêu lần bán kính của nó.
const MAX_PAN: f64 = 10.0;
/// Lùi được xa nhất bấy nhiêu lần khoảng cách vừa khung.
const MAX_ZOOM_OUT: f64 = 100.0;
/// Phần của cỡ toạ độ mà `f32` còn cho hướng nhìn đủ chính xác: vật nhỏ hơn, hay mắt gần hơn mức này, thì hình rung.
const RESOLVABLE: f64 = 1.0e-4;

/// Tham số camera của một khung, theo thứ tự của `Camera3d::new` (ADR 0020 mục 3).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub eye: [f32; 3],
    pub target: [f32; 3],
    pub up: [f32; 3],
    pub fov_y: f32,
    pub near: f32,
    pub far: f32,
}

impl View {
    /// Tia từ mắt qua điểm pixel `(x, y)` của ô cỡ `size`, giới hạn trong khoảng nhìn thấy. `None` khi điểm nằm ngoài ô
    /// hoặc ô có cạnh 0.
    pub fn ray(&self, x: f64, y: f64, size: (u32, u32)) -> Option<Ray> {
        let (w, h) = (f64::from(size.0), f64::from(size.1));
        // NaN không nằm trong khoảng nào.
        if w == 0.0 || h == 0.0 || !(0.0..=w).contains(&x) || !(0.0..=h).contains(&y) {
            return None;
        }
        let origin = Vec3::from(self.eye).as_dvec3();
        let forward = (Vec3::from(self.target).as_dvec3() - origin).normalize();
        let right = forward.cross(Vec3::from(self.up).as_dvec3()).normalize();
        let up = right.cross(forward);
        // Một pixel lệch bao nhiêu, trên mỗi đơn vị theo hướng nhìn.
        let per_pixel = 2.0 * (f64::from(self.fov_y) * 0.5).tan() / h;
        let along = forward + (right * (x - w * 0.5) - up * (y - h * 0.5)) * per_pixel;
        // `along` tiến 1 đơn vị theo hướng nhìn, nên độ dài của nó đổi độ sâu thành khoảng cách theo tia.
        let stretch = along.length();
        Some(Ray {
            origin,
            dir: along / stretch,
            t_min: f64::from(self.near) * stretch,
            t_max: f64::from(self.far) * stretch,
        })
    }
}

/// Camera xoay quanh một điểm. Mọi trạng thái tới được đều cho [`View`] mà engine nhận. Đầu vào không hữu hạn bị bỏ qua.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Orbit {
    home: DVec3,
    radius: f64,
    target: DVec3,
    yaw: f64,
    pitch: f64,
    distance: f64,
    min_distance: f64,
    max_distance: f64,
}

impl Orbit {
    /// Nhìn thẳng (từ phía +Z) vào `bounds`, đủ xa để cả hộp nằm trong ô cỡ `size` dù xoay hướng nào. Ô có cạnh 0 (cửa sổ
    /// thu nhỏ) được coi là vuông. `None` khi hộp không hữu hạn, hoặc quá lớn hay quá xa gốc so với toạ độ của engine.
    pub fn fit(bounds: Aabb, size: (u32, u32)) -> Option<Self> {
        let home = (bounds.min + bounds.max) * 0.5;
        let offset = home.abs().max_element();
        // Vật suy biến thành điểm vẫn cần một cỡ.
        let radius = ((bounds.max - bounds.min).length() * 0.5)
            .max(offset * RESOLVABLE)
            .max(1.0e-6);
        let aspect = if size.0 > 0 && size.1 > 0 {
            f64::from(size.0) / f64::from(size.1)
        } else {
            1.0
        };
        let half = ((f64::from(FOV_Y) * 0.5).tan() * aspect.min(1.0)).atan();
        let distance = radius / half.sin() * 1.02;
        // Mắt phải còn trong tầm toạ độ của engine kể cả khi đã dời hết mức.
        let room = MAX_COORD - offset - radius * MAX_PAN;
        // Hộp có số không hữu hạn cho `home` không hữu hạn.
        if !home.is_finite() || distance > room {
            return None;
        }
        Some(Self {
            home,
            radius,
            target: home,
            yaw: 0.0,
            pitch: 0.0,
            distance,
            min_distance: (radius * 0.01).max(offset * RESOLVABLE),
            max_distance: (distance * MAX_ZOOM_OUT).min(room),
        })
    }

    /// Xoay mắt quanh điểm nhìn (radian): `yaw` dương sang phải, `pitch` dương lên trên. Góc ngẩng dừng trước cực.
    pub fn rotate(&mut self, yaw: f32, pitch: f32) {
        if yaw.is_finite() && pitch.is_finite() {
            self.yaw = (self.yaw + f64::from(yaw)).rem_euclid(std::f64::consts::TAU);
            self.pitch = (self.pitch + f64::from(pitch)).clamp(-MAX_PITCH, MAX_PITCH);
        }
    }

    /// Nhân khoảng cách với `factor` (nhỏ hơn 1 là lại gần), trong giới hạn. `factor` không dương bị bỏ qua.
    pub fn zoom(&mut self, factor: f32) {
        if factor.is_finite() && factor > 0.0 {
            self.distance =
                (self.distance * f64::from(factor)).clamp(self.min_distance, self.max_distance);
        }
    }

    /// Dời để điểm đang nhìn đi theo con trỏ `(dx, dy)` pixel trên ô cao `height` pixel. Không rời vật quá xa.
    pub fn pan(&mut self, dx: f32, dy: f32, height: u32) {
        if !(dx.is_finite() && dy.is_finite()) || height == 0 {
            return;
        }
        let forward = -self.back();
        let right = forward.cross(DVec3::Y).normalize();
        let up = right.cross(forward);
        let per_pixel = 2.0 * self.distance * (f64::from(FOV_Y) * 0.5).tan() / f64::from(height);
        let shift = (up * f64::from(dy) - right * f64::from(dx)) * per_pixel;
        let away = self.target + shift - self.home;
        self.target = self.home + away.clamp_length_max(self.radius * MAX_PAN);
    }

    /// Tham số camera hiện tại.
    pub fn view(&self) -> View {
        // Điểm xa nhất của vật, đo từ mắt.
        let reach = self.distance + self.target.distance(self.home) + self.radius;
        View {
            eye: (self.target + self.back() * self.distance)
                .as_vec3()
                .to_array(),
            target: self.target.as_vec3().to_array(),
            up: Vec3::Y.to_array(),
            fov_y: FOV_Y,
            near: (self.distance * 1.0e-3) as f32,
            far: (reach * 1.1) as f32,
        }
    }

    /// Hướng đơn vị từ điểm nhìn tới mắt.
    fn back(&self) -> DVec3 {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        let (sin_pitch, cos_pitch) = self.pitch.sin_cos();
        DVec3::new(cos_pitch * sin_yaw, sin_pitch, cos_pitch * cos_yaw)
    }
}
