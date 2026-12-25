//! Camera xoay quanh vật: vừa khung, xoay, phóng, dời, giới hạn, tia qua pixel.

use glam::{DVec3, Vec3};

use super::Rng;
use super::viewer::orbit::{FOV_Y, Orbit, View};
use super::viewer::pick::Aabb;

const SIZE: (u32, u32) = (320, 200);

fn boxed(min: [f64; 3], max: [f64; 3]) -> Aabb {
    Aabb {
        min: min.into(),
        max: max.into(),
    }
}

fn shifted_box() -> Aabb {
    boxed([9.0, -1.0, -2.0], [13.0, 5.0, 1.0])
}

fn dvec(p: [f32; 3]) -> DVec3 {
    Vec3::from(p).as_dvec3()
}

fn eye_distance(o: &Orbit) -> f64 {
    let v = o.view();
    (dvec(v.eye) - dvec(v.target)).length()
}

/// Pixel và độ sâu của `p`, tính riêng với mã được thử (chiếu xuôi, còn `View::ray` chiếu ngược).
fn project(v: &View, p: DVec3, size: (u32, u32)) -> (f64, f64, f64) {
    let forward = (dvec(v.target) - dvec(v.eye)).normalize();
    let right = forward.cross(dvec(v.up)).normalize();
    let up = right.cross(forward);
    let to = p - dvec(v.eye);
    let depth = to.dot(forward);
    let focal = f64::from(size.1) / 2.0 / (f64::from(v.fov_y) / 2.0).tan();
    (
        f64::from(size.0) / 2.0 + to.dot(right) / depth * focal,
        f64::from(size.1) / 2.0 - to.dot(up) / depth * focal,
        depth,
    )
}

/// Điều kiện của `Camera3d::new` (ADR 0020 QĐ-7): camera nào không đạt thì engine trả lỗi.
fn assert_usable(v: &View) {
    for c in v.eye.iter().chain(&v.target) {
        assert!(c.abs() <= 1.0e9, "{v:?}");
    }
    let forward = (dvec(v.target) - dvec(v.eye)).normalize();
    // Còn xa cực: ngưỡng của engine là 1e-6, `up` không bao giờ lật.
    assert!(forward.cross(dvec(v.up)).length() > 0.01, "{v:?}");
    assert!(v.near > 0.0 && v.far > v.near && v.far.is_finite(), "{v:?}");
}

#[test]
fn fit_shows_the_whole_box_from_every_side() {
    let b = shifted_box();
    for size in [(320, 200), (200, 320), (2000, 3), (3, 2000)] {
        let mut o = Orbit::fit(b, size).unwrap();
        for _ in 0..12 {
            o.rotate(0.55, 0.2);
            let v = o.view();
            for k in 0..8 {
                let side = |bit: usize| if k >> bit & 1 == 0 { b.min } else { b.max };
                let corner = DVec3::new(side(0).x, side(1).y, side(2).z);
                let (x, y, depth) = project(&v, corner, size);
                assert!((0.0..=f64::from(size.0)).contains(&x), "{size:?} x {x}");
                assert!((0.0..=f64::from(size.1)).contains(&y), "{size:?} y {y}");
                let range = f64::from(v.near)..=f64::from(v.far);
                assert!(range.contains(&depth), "{size:?} sâu {depth}");
            }
        }
    }
}

#[test]
fn fit_is_snug_along_the_narrow_side() {
    let b = boxed([-1.0; 3], [1.0; 3]);
    let half = f64::from(FOV_Y) / 2.0;
    let narrow = (half.tan() * 0.5).atan();
    for (size, half) in [((400, 200), half), ((200, 400), narrow)] {
        let exact = 3.0_f64.sqrt() / half.sin();
        let got = eye_distance(&Orbit::fit(b, size).unwrap());
        assert!((1.0..1.05).contains(&(got / exact)), "{got} so với {exact}");
    }
}

#[test]
fn fit_accepts_a_point_and_a_window_without_area() {
    let p = [100.0, 0.0, -3.0];
    for size in [(320, 200), (0, 200), (320, 0)] {
        let v = Orbit::fit(boxed(p, p), size).unwrap().view();
        assert_usable(&v);
        assert_eq!(v.target, [100.0, 0.0, -3.0]);
    }
}

#[test]
fn fit_refuses_a_box_no_camera_can_hold() {
    for bad in [f64::NAN, f64::INFINITY, 1.0e9] {
        assert_eq!(Orbit::fit(boxed([-bad; 3], [bad; 3]), SIZE), None, "{bad}");
    }
    // Vật nhỏ sát trần toạ độ: mắt sẽ ra ngoài trần.
    assert_eq!(Orbit::fit(boxed([0.9999e9; 3], [1.0e9; 3]), SIZE), None);
}

#[test]
fn rotate_right_and_up_moves_the_eye_there_and_keeps_the_distance() {
    let mut o = Orbit::fit(boxed([-1.0; 3], [1.0; 3]), SIZE).unwrap();
    let start = eye_distance(&o);
    let front = dvec(o.view().eye);
    assert!(front.x.abs() < 1.0e-6 && front.y.abs() < 1.0e-6 && front.z > 0.0);
    o.rotate(std::f32::consts::FRAC_PI_2, 0.0);
    let right = dvec(o.view().eye);
    assert!(
        (right - DVec3::X * start).length() < 1.0e-5 * start,
        "{right}"
    );
    o.rotate(0.0, 0.5);
    let raised = dvec(o.view().eye);
    assert!((raised.y - start * 0.5_f64.sin()).abs() < 1.0e-5 * start);
    assert!((eye_distance(&o) - start).abs() < 1.0e-5 * start);
}

#[test]
fn rotate_stops_before_the_poles_and_comes_straight_back() {
    let mut o = Orbit::fit(shifted_box(), SIZE).unwrap();
    for sign in [1.0, -1.0] {
        o.rotate(0.0, 100.0 * sign);
        let top = o.view();
        assert_usable(&top);
        o.rotate(0.0, 0.1 * sign);
        assert_eq!(o.view(), top, "đã ở giới hạn thì đứng yên");
        // Phần kéo quá không được tích lại.
        o.rotate(0.0, -0.1 * sign);
        assert_ne!(o.view(), top);
    }
}

#[test]
fn zoom_scales_the_distance_within_limits() {
    let mut o = Orbit::fit(shifted_box(), SIZE).unwrap();
    let start = eye_distance(&o);
    o.zoom(0.5);
    assert!((eye_distance(&o) - start * 0.5).abs() < 1.0e-5 * start);
    for factor in [0.1, 1.0e-30, 10.0, f32::MAX] {
        for _ in 0..50 {
            o.zoom(factor);
        }
        let v = o.view();
        assert_usable(&v);
        let d = eye_distance(&o) / start;
        assert!((1.0e-4..=1.1e2).contains(&d), "hệ số {factor}: {d}");
        o.zoom(factor);
        assert_eq!(o.view(), v, "đã ở giới hạn thì đứng yên");
    }
}

#[test]
fn pan_moves_the_focus_with_the_cursor() {
    let b = shifted_box();
    let mut o = Orbit::fit(b, SIZE).unwrap();
    o.rotate(0.7, 0.4);
    o.pan(30.0, -20.0, SIZE.1);
    let center = (b.min + b.max) * 0.5;
    let (x, y, _) = project(&o.view(), center, SIZE);
    assert!(
        (x - 190.0).abs() < 0.01 && (y - 80.0).abs() < 0.01,
        "{x} {y}"
    );
}

#[test]
fn pan_cannot_lose_the_model() {
    let b = shifted_box();
    let center = (b.min + b.max) * 0.5;
    for step in [500.0, f32::MAX] {
        let mut o = Orbit::fit(b, SIZE).unwrap();
        for _ in 0..200 {
            o.pan(step, step, SIZE.1);
        }
        let away = (dvec(o.view().target) - center).length();
        let radius = (b.max - b.min).length() * 0.5;
        assert!((radius..=radius * 10.001).contains(&away), "{away}");
        assert_usable(&o.view());
    }
}

#[test]
fn the_far_plane_still_holds_the_model_after_panning_and_turning() {
    let b = shifted_box();
    let mut o = Orbit::fit(b, SIZE).unwrap();
    o.zoom(0.2);
    o.pan(f32::MAX, 0.0, SIZE.1);
    let mut deepest = 0.0_f64;
    for _ in 0..16 {
        o.rotate(std::f32::consts::PI / 8.0, 0.0);
        let v = o.view();
        for corner in [b.min, b.max] {
            let (_, _, depth) = project(&v, corner, SIZE);
            assert!(depth <= f64::from(v.far), "sâu {depth}, xa {}", v.far);
            deepest = deepest.max(depth);
        }
    }
    let radius = (b.max - b.min).length() * 0.5;
    assert!(deepest > radius * 9.0, "vật chưa từng ở xa: {deepest}");
}

#[test]
fn unusable_input_changes_nothing() {
    let mut o = Orbit::fit(shifted_box(), SIZE).unwrap();
    o.rotate(0.3, 0.2);
    let before = o;
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        o.rotate(bad, 0.1);
        o.rotate(0.1, bad);
        o.zoom(bad);
        o.pan(bad, 1.0, SIZE.1);
        o.pan(1.0, bad, SIZE.1);
    }
    o.zoom(0.0);
    o.zoom(-1.0);
    o.pan(1.0, 1.0, 0);
    assert_eq!(o, before);
}

#[test]
fn every_reachable_view_is_one_the_engine_accepts() {
    let mut rng = Rng(7);
    let boxes = [
        shifted_box(),
        boxed([0.0; 3], [0.0; 3]),
        boxed([5.0e6; 3], [5.0e6 + 1.0; 3]),
        boxed([-3.0e7; 3], [3.0e7; 3]),
        boxed([1.0e-9; 3], [2.0e-9; 3]),
    ];
    for b in boxes {
        let mut o = Orbit::fit(b, SIZE).unwrap();
        for _ in 0..2000 {
            let big = 10.0_f32.powf(rng.range(-3.0, 6.0));
            match rng.below(3) {
                0 => o.rotate(rng.range(-big, big), rng.range(-big, big)),
                1 => o.zoom(10.0_f32.powf(rng.range(-2.0, 2.0))),
                _ => o.pan(rng.range(-big, big), rng.range(-big, big), SIZE.1),
            }
            assert_usable(&o.view());
        }
    }
}

// ---- tia qua pixel ----

#[test]
fn ray_goes_through_the_point_drawn_at_its_pixel() {
    let mut o = Orbit::fit(shifted_box(), SIZE).unwrap();
    o.rotate(0.9, -0.6);
    let v = o.view();
    let p = DVec3::new(10.0, 2.0, 0.5);
    let (x, y, depth) = project(&v, p, SIZE);
    let ray = v.ray(x, y, SIZE).unwrap();
    let t = (p - ray.origin).length();
    assert!((ray.origin + ray.dir * t - p).length() < 1.0e-9);
    assert!((ray.dir.length() - 1.0).abs() < 1.0e-12);
    // Khoảng của tia là khoảng nhìn thấy, đo dọc theo tia.
    let stretch = t / depth;
    assert!((ray.t_min / (f64::from(v.near) * stretch) - 1.0).abs() < 1.0e-9);
    assert!((ray.t_max / (f64::from(v.far) * stretch) - 1.0).abs() < 1.0e-9);
}

#[test]
fn ray_at_the_corner_has_the_slope_of_the_field_of_view() {
    // Nhìn thẳng từ +Z: góc trên-trái lệch trái tan(fov/2) × 1,6 và lên tan(fov/2).
    let v = Orbit::fit(boxed([-1.0; 3], [1.0; 3]), SIZE).unwrap().view();
    let d = v.ray(0.0, 0.0, SIZE).unwrap().dir;
    let slope = (f64::from(FOV_Y) / 2.0).tan();
    assert!((d.x / -d.z + slope * 1.6).abs() < 1.0e-9, "{d}");
    assert!((d.y / -d.z - slope).abs() < 1.0e-9, "{d}");
}

#[test]
fn there_is_no_ray_outside_the_window() {
    let v = Orbit::fit(shifted_box(), SIZE).unwrap().view();
    assert!(v.ray(320.0, 200.0, SIZE).is_some());
    for (x, y) in [
        (-0.1, 5.0),
        (5.0, -0.1),
        (320.1, 5.0),
        (5.0, 200.1),
        (f64::NAN, 5.0),
        (5.0, f64::INFINITY),
    ] {
        assert_eq!(v.ray(x, y, SIZE), None, "{x} {y}");
    }
    assert_eq!(v.ray(0.0, 0.0, (0, 200)), None);
    assert_eq!(v.ray(0.0, 0.0, (320, 0)), None);
}
