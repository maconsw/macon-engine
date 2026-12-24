//! Bộ vẽ 3D chuẩn ở CPU (chỉ cho test, ADR 0020 QĐ-9): ảnh mà pass 3D trên GPU phải khớp.
//!
//! - Ma trận vật và ma trận camera nhân bằng `f64`, tích đổi sang `f32` như GPU nhận (vật xa gốc không rung); phần còn lại
//!   tính bằng `f64`.
//! - Cắt theo mặt gần, mặt xa và một dải bảo vệ quanh đích, rồi dùng raster của `path_ref` (snap 1/256 px, luật
//!   top-left, một mẫu hay bốn mẫu chuẩn).
//! - Depth đảo, so từng mẫu: lớn hơn thì thay. Hai mặt trùng nhau tuyệt đối thì vật vẽ trước thắng.
//! - Màu tính một lần cho mỗi tam giác ở mỗi pixel, tại tâm pixel; tâm không bị phủ thì tại trọng tâm các mẫu bị phủ.
//! - Ảnh là trung bình các mẫu trong màu tuyến tính.
//!
//! # So với GPU
//! [`compare`] là luật chấp nhận ảnh GPU, ghi trước khi pass 3D chạy lần đầu.
//!
//! Pixel **không chắc**, không so: pixel mà bộ vẽ chuẩn tự đổi màu quá [`COLOR_TOLERANCE`] khi dời ảnh [`SHIFT`] px theo tám
//! hướng (cách snap đỉnh, mép tam giác, giao tuyến) hoặc khi đưa một vật lại gần [`DEPTH_SLACK`] (depth `f32`, hai mặt gần
//! nhau). Số pixel này có trần [`MAX_UNCERTAIN_RATIO`].
//!
//! Mọi pixel khác phải nằm trong khoảng [tối nhất, sáng nhất] nới [`COLOR_TOLERANCE`] mỗi kênh cho mỗi lần làm tròn 8 bit:
//! một lần, hoặc hai lần (lưu mẫu, rồi resolve) ở pixel có mẫu khác nhau. Hai đầu của khoảng là màu ở mẫu tối nhất và sáng
//! nhất mà tam giác phủ trong pixel, vì ở 4 mẫu phần cứng tự chọn điểm tính màu trong phần bị phủ (`centroid`). Màu là màu
//! vật nhân một hệ số, nên hai đầu đúng cho cả ba kênh. Ở 1 mẫu khoảng này là một điểm.
//!
//! Luật có hai chỗ sửa sau lần chạy GPU đầu tiên, lý do và số đo ở `changes/WP-3D.md` mục 8: hệ số hai lần làm tròn, và khoảng
//! áp dụng cho cả pixel phủ kín.

use std::collections::BTreeSet;

use glam::{DMat3, DMat4, DVec3, DVec4, Mat4, Vec3};

use super::path_ref::{Mode, NODES, Raster, Round, Target, blend, edge_function, resolve};
use super::scene3d::{Camera, Light, MeshData, usable_model};

pub(crate) mod tests;

/// Một vật: lưới, ma trận đặt vào cảnh, màu tuyến tính đặc.
pub(crate) struct Object<'a> {
    pub(crate) mesh: &'a MeshData,
    pub(crate) model: Mat4,
    pub(crate) color: [f64; 3],
}

/// Lệch tối đa mỗi kênh cho một lần làm tròn 8 bit (ADR 0020 QĐ-9).
const COLOR_TOLERANCE: u8 = 1;
/// Dời ảnh khi tìm pixel không chắc: hai nút snap.
const SHIFT: f64 = 2.0 / NODES as f64;
/// Sai số depth cho phép: 2⁻²⁰, tức 16 ulp của `f32` ở gần 1.
const DEPTH_SLACK: f64 = 1.0 / (1 << 20) as f64;
/// Trần tỉ lệ pixel không chắc trên pixel có vật.
const MAX_UNCERTAIN_RATIO: f64 = 0.05;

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

    /// Ảnh 8 bit như đích sRGB của GPU lưu: từng mẫu làm tròn, rồi resolve.
    fn codes(&self) -> Vec<[u8; 4]> {
        let store = |c: &[f64; 4]| blend(*c, [0; 4], Round::Mid);
        let pixels = self.color.chunks_exact(self.samples);
        pixels
            .map(|pixel| match pixel {
                [one] => store(one),
                many => resolve(&many.iter().map(store).collect::<Vec<_>>()),
            })
            .collect()
    }
}

/// Điểm tính màu của một tam giác trong một pixel.
#[derive(Clone, Copy, Default, PartialEq)]
enum ShadeAt {
    /// Tâm pixel; tâm không bị phủ thì trọng tâm các mẫu bị phủ.
    #[default]
    Standard,
    /// Điểm tối nhất trong các mẫu bị phủ và điểm chuẩn.
    Dimmest,
    /// Điểm sáng nhất.
    Brightest,
}

/// Một cách vẽ khác mà GPU được phép chọn.
#[derive(Clone, Copy, Default)]
struct Variant {
    /// Dời ảnh (px).
    shift: [f64; 2],
    /// Vật được đưa lại gần [`DEPTH_SLACK`].
    nearer: Option<usize>,
    shade: ShadeAt,
}

impl Variant {
    /// Mọi biến thể dùng để tìm pixel không chắc của cảnh có `objects` vật.
    fn risky(objects: usize) -> Vec<Self> {
        let standard = Self::default();
        let steps = [-SHIFT, 0.0, SHIFT];
        let shifts = steps.iter().flat_map(|&x| steps.map(|y| [x, y]));
        let mut out: Vec<Self> = shifts
            .filter(|&shift| shift != [0.0, 0.0])
            .map(|shift| Self { shift, ..standard })
            .collect();
        out.extend((0..objects).map(|i| Self {
            nearer: Some(i),
            ..standard
        }));
        out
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
    let standard = Variant::default();
    render_variant(target, mode, camera, light, clear, objects, &standard)
}

fn render_variant(
    target: Target,
    mode: Mode,
    camera: &Camera,
    light: &Light,
    clear: [f64; 4],
    objects: &[Object<'_>],
    variant: &Variant,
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
    for (i, object) in objects.iter().enumerate() {
        if !usable_model(&object.model) {
            continue;
        }
        let model = object.model.as_dmat4();
        let mut faces = Faces::new(
            object,
            &model,
            &view_proj,
            camera.eye(),
            target,
            variant.shift,
        );
        if variant.nearer == Some(i) {
            faces.nearer = DEPTH_SLACK;
        }
        faces.draw(&mut image, mode, object.color, light, variant.shade);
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
    /// Cộng vào depth của mọi mẫu.
    nearer: f64,
}

impl Faces {
    fn new(
        object: &Object<'_>,
        model: &DMat4,
        view_proj: &DMat4,
        eye: DVec3,
        target: Target,
        shift: [f64; 2],
    ) -> Self {
        // GPU nhận tích hai ma trận ở `f32`.
        let to_clip = (*view_proj * *model).as_mat4().as_dmat4();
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
            let local =
                triangle.map(|i| Vec3::from(object.mesh.positions()[i as usize]).as_dvec3());
            let world = local.map(|p| model.transform_point3(p));
            let front = (world[1] - world[0]).cross(world[2] - world[0]);
            let side = if front.dot(eye - world[0]) < 0.0 {
                -1.0
            } else {
                1.0
            };
            let corner = |k: usize| {
                let n = Vec3::from(object.mesh.normals()[triangle[k] as usize]);
                Vertex {
                    clip: to_clip * local[k].extend(1.0),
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
                [
                    (ndc.x + 1.0) * 0.5 * w + shift[0],
                    (1.0 - ndc.y) * 0.5 * h + shift[1],
                ]
            })
            .collect();
        let indices: Vec<u32> = (0..vertices.len() as u32).collect();
        Self {
            raster: Raster::from_pixels(&pixels, &indices, target),
            vertices,
            nearer: 0.0,
        }
    }

    fn draw(&self, image: &mut Image, mode: Mode, color: [f64; 3], light: &Light, shade: ShadeAt) {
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
            let mut k = self.shade(t, shade_at, light);
            if shade != ShadeAt::Standard && mode.count() > 1 {
                for g in group {
                    let other = self.shade(t, at(g.3), light);
                    k = match shade {
                        ShadeAt::Dimmest => k.min(other),
                        _ => k.max(other),
                    };
                }
            }
            let color = [color[0] * k, color[1] * k, color[2] * k, 1.0];
            for &(_, _, _, s) in group {
                let depth = self.depth(t, at(s)) + self.nearer;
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

    /// Hệ số ánh sáng của tam giác `t` ở điểm `p`.
    fn shade(&self, t: usize, p: [i64; 2], light: &Light) -> f64 {
        let v = &self.vertices[3 * t..3 * t + 3];
        // Chia w trước, rồi chuẩn hoá: thừa số 1/w chung không đổi hướng.
        let w = self.weights(t, p);
        let normal = v[0].normal * (w.x / v[0].clip.w)
            + v[1].normal * (w.y / v[1].clip.w)
            + v[2].normal * (w.z / v[2].clip.w);
        let to_light = light.to_light.as_dvec3().normalize_or_zero();
        let facing = normal.normalize_or_zero().dot(to_light).max(0.0);
        (light.ambient + light.diffuse * facing).min(1.0)
    }
}

/// Kết quả của [`compare`].
#[derive(Debug)]
pub(crate) struct Comparison {
    /// Pixel có màu khác nền trong ảnh chuẩn.
    pub(crate) covered: usize,
    /// Pixel không chắc, không so.
    pub(crate) uncertain: usize,
    /// Pixel chắc chắn mà lệch quá dung sai: vị trí, màu GPU, màu chuẩn.
    pub(crate) failures: Vec<(u32, u32, [u8; 4], [u8; 4])>,
}

impl Comparison {
    /// Số pixel không chắc có trong trần không.
    pub(crate) fn within_gate(&self) -> bool {
        self.uncertain as f64 <= MAX_UNCERTAIN_RATIO * self.covered as f64
    }
}

/// So ảnh 8 bit `gpu` (theo hàng) với ảnh chuẩn của cảnh.
pub(crate) fn compare(
    gpu: &[[u8; 4]],
    target: Target,
    mode: Mode,
    camera: &Camera,
    light: &Light,
    clear: [f64; 4],
    objects: &[Object<'_>],
) -> Comparison {
    assert_eq!(gpu.len(), target.pixels(), "ảnh GPU sai cỡ");
    let draw = |v: &Variant| render_variant(target, mode, camera, light, clear, objects, v).codes();
    let far = |a: [u8; 4], b: [u8; 4]| {
        let mut channels = a.iter().zip(b);
        channels.any(|(a, b)| a.abs_diff(b) > COLOR_TOLERANCE)
    };
    let image = render(target, mode, camera, light, clear, objects);
    let standard = image.codes();
    let roundings: Vec<u8> = image
        .color
        .chunks_exact(mode.count())
        .map(|pixel| {
            let store = |c: &[f64; 4]| blend(*c, [0; 4], Round::Mid);
            let mixed = pixel.iter().any(|c| store(c) != store(&pixel[0]));
            1 + u8::from(mixed)
        })
        .collect();
    let mut uncertain = vec![false; standard.len()];
    for variant in Variant::risky(objects.len()) {
        for (i, code) in draw(&variant).into_iter().enumerate() {
            uncertain[i] |= far(code, standard[i]);
        }
    }
    let [dim, bright] = [ShadeAt::Dimmest, ShadeAt::Brightest].map(|shade| {
        draw(&Variant {
            shade,
            ..Variant::default()
        })
    });
    let outside = |i: usize| {
        let slack = COLOR_TOLERANCE * roundings[i];
        (0..4).any(|c| {
            let low = dim[i][c].saturating_sub(slack);
            let high = bright[i][c].saturating_add(slack);
            !(low..=high).contains(&gpu[i][c])
        })
    };
    let background = blend(clear, [0; 4], Round::Mid);
    let failures = (0..standard.len()).filter(|&i| !uncertain[i] && outside(i));
    Comparison {
        covered: standard.iter().filter(|&&c| c != background).count(),
        uncertain: uncertain.iter().filter(|&&u| u).count(),
        failures: failures
            .map(|i| {
                let at = i as u32;
                (at % target.width, at / target.width, gpu[i], standard[i])
            })
            .collect(),
    }
}
