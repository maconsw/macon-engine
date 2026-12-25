// Ghép target của một lớp có hình lên cha (WP-LAYER 3.7): `(o · M · C) over B`. Nối sau `filter.wgsl`, nơi định nghĩa mặt
// nạ `shape_mask`. Mọi giá trị ở pixel vật lý trong đích của lệnh ghép.

struct Instance {
    @location(0) dst: vec4<f32>,      // x, y, w, h của target lớp, số nguyên
    @location(1) shape: vec4<f32>,    // x, y, w, h của hình, chưa cắt theo clip
    @location(2) params: vec4<f32>,   // bán kính, opacity, 0, 0
    @location(3) viewport: vec4<f32>, // w, h, 0, 0
};

struct VsOut {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) origin: vec2<f32>,
    @location(1) @interpolate(flat) shape: vec4<f32>,
    @location(2) @interpolate(flat) params: vec2<f32>,
};

const CORNERS = array<vec2<f32>, 6>(
    vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0),
    vec2(0.0, 1.0), vec2(1.0, 0.0), vec2(1.0, 1.0),
);

@group(0) @binding(0) var content: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) index: u32, inst: Instance) -> VsOut {
    let pos = inst.dst.xy + CORNERS[index] * inst.dst.zw;
    let ndc = vec2(pos.x / inst.viewport.x * 2.0 - 1.0, 1.0 - pos.y / inst.viewport.y * 2.0);
    var out: VsOut;
    out.position = vec4(ndc, 0.0, 1.0);
    out.origin = inst.dst.xy;
    out.shape = inst.shape;
    out.params = inst.params.xy;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // `position` là tâm pixel, cả ở pass 4 mẫu (không sample shading).
    let mask = shape_mask(in.position.xy, in.shape, in.params.x);
    let texel = textureLoad(content, vec2<i32>(in.position.xy - in.origin), 0);
    return in.params.y * mask * texel;
}
