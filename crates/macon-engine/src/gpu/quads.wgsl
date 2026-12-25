// Nhóm tứ giác giữ trên GPU, vẽ qua camera 2D (ADR 0022, `gpu/quads.rs`). Kết quả ở pixel vật lý.

struct QuadCamera {
    // Tâm camera so với gốc nhóm (đơn vị bản đồ), tách hai phần để trừ không mất chính xác.
    center_high: vec2<f32>,
    center_low: vec2<f32>,
    turn: vec2<f32>,    // cos, sin của góc camera
    screen: vec2<f32>,  // tâm camera trên đích (px)
    size: vec2<f32>,    // cỡ đích (px)
    scale: f32,         // px mỗi đơn vị bản đồ
    pad: f32,
};

@group(0) @binding(0) var<uniform> camera: QuadCamera;

struct QuadInstance {
    @location(0) center: vec2<f32>,  // so với gốc nhóm
    @location(1) extent: vec2<f32>,    // nửa cỡ
    @location(2) turn: vec2<f32>,    // cos, sin của góc tứ giác
    @location(3) color: vec4<f32>,   // sRGB, alpha thẳng
};

// Không có varying nội suy: fragment tính toạ độ cục bộ từ `position`, như `image.wgsl`.
struct QuadOut {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) center: vec2<f32>,
    @location(1) @interpolate(flat) turn: vec2<f32>,
    @location(2) @interpolate(flat) extent: vec2<f32>,
    @location(3) @interpolate(flat) color: vec4<f32>,  // tuyến tính, đã nhân alpha
};

const CORNERS = array<vec2<f32>, 6>(
    vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(-1.0, 1.0),
    vec2(-1.0, 1.0), vec2(1.0, -1.0), vec2(1.0, 1.0),
);

// Nửa pixel cho mép khử răng cưa, thêm một chút vì GPU làm tròn vị trí đỉnh.
const MARGIN: f32 = 0.5625;

// `v` quay theo góc có (cos, sin) = `turn`.
fn turned(v: vec2<f32>, turn: vec2<f32>) -> vec2<f32> {
    return vec2(v.x * turn.x - v.y * turn.y, v.x * turn.y + v.y * turn.x);
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3(2.4)), c / 12.92, c <= vec3(0.04045));
}

@vertex
fn vs_quads(@builtin(vertex_index) index: u32, inst: QuadInstance) -> QuadOut {
    let offset = (inst.center - camera.center_high) - camera.center_low;
    let center = camera.screen + turned(offset, camera.turn) * camera.scale;
    let turn = turned(inst.turn, camera.turn);
    let extent = inst.extent * camera.scale;
    let pos = center + turned(CORNERS[index] * (extent + MARGIN), turn);
    var out: QuadOut;
    out.position = vec4(pos.x / camera.size.x * 2.0 - 1.0, 1.0 - pos.y / camera.size.y * 2.0, 0.0, 1.0);
    out.center = center;
    out.turn = turn;
    out.extent = extent;
    out.color = vec4(to_linear(inst.color.rgb) * inst.color.a, inst.color.a);
    return out;
}

@fragment
fn fs_quads(in: QuadOut) -> @location(0) vec4<f32> {
    let local = turned(in.position.xy - in.center, vec2(in.turn.x, -in.turn.y));
    // Phần của ô 1 px (theo trục tứ giác) nằm trong tứ giác, từng trục: đúng cả khi cạnh ngắn hơn 1 px.
    let cover = clamp(min(local + 0.5, in.extent) - max(local - 0.5, -in.extent), vec2(0.0), vec2(1.0));
    return in.color * (cover.x * cover.y);
}
