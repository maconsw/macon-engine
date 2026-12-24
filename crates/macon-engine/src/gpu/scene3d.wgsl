// Pass 3D (ADR 0020): lưới tam giác đặc, một đèn hướng và ánh sáng nền, màu tuyến tính. Mọi dữ liệu của vật đi trong bản ghi
// theo instance (`scene3d.rs`, `record`), nên pipeline không có bind group.

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // Ma trận camera × ma trận vật, theo cột.
    @location(2) clip_x: vec4<f32>,
    @location(3) clip_y: vec4<f32>,
    @location(4) clip_z: vec4<f32>,
    @location(5) clip_w: vec4<f32>,
    // Ma trận phụ hợp của phần 3×3 (xyz), theo cột.
    @location(6) normal_x: vec4<f32>,
    @location(7) normal_y: vec4<f32>,
    @location(8) normal_z: vec4<f32>,
    // Màu vật; w: cường độ đèn.
    @location(9) color: vec4<f32>,
    // Hướng tới đèn, dài 1 (hoặc 0); w: ánh sáng nền.
    @location(10) light: vec4<f32>,
};

struct Fragment {
    @builtin(position) position: vec4<f32>,
    // `centroid`: ở mép không ngoại suy ra ngoài tam giác.
    @location(0) @interpolate(perspective, centroid) normal: vec3<f32>,
    @location(1) @interpolate(flat) color: vec4<f32>,
    @location(2) @interpolate(flat) light: vec4<f32>,
};

// Vectơ dài 1 cùng hướng; vectơ 0 giữ nguyên.
fn unit(v: vec3<f32>) -> vec3<f32> {
    let size = length(v);
    if size > 0.0 {
        return v / size;
    }
    return vec3(0.0);
}

@vertex
fn vs_scene3d(in: Vertex) -> Fragment {
    var out: Fragment;
    let p = in.position;
    out.position = in.clip_x * p.x + in.clip_y * p.y + in.clip_z * p.z + in.clip_w;
    let n = in.normal;
    out.normal = unit(in.normal_x.xyz * n.x + in.normal_y.xyz * n.y + in.normal_z.xyz * n.z);
    out.color = in.color;
    out.light = in.light;
    return out;
}

@fragment
fn fs_scene3d(in: Fragment, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // Mặt sau dùng pháp tuyến lật về phía camera (QĐ-2).
    let side = select(-1.0, 1.0, front);
    let facing = max(0.0, dot(unit(in.normal) * side, in.light.xyz));
    let k = min(1.0, in.light.w + in.color.w * facing);
    return vec4(in.color.rgb * k, 1.0);
}
