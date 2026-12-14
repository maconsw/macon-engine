// Glyph: quad có mặt nạ alpha từ atlas R8. Mọi giá trị ở pixel vật lý.

struct Instance {
    @location(0) dst: vec4<f32>,     // x, y, w, h
    @location(1) uv: vec4<f32>,      // u0, v0, u1, v1
    @location(2) color: vec4<f32>,   // linear RGBA
    @location(3) viewport: vec4<f32>, // w, h, 0, 0
};

struct VsOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) color: vec4<f32>,
};

const CORNERS = array<vec2<f32>, 6>(
    vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0),
    vec2(0.0, 1.0), vec2(1.0, 0.0), vec2(1.0, 1.0),
);

@group(0) @binding(0) var atlas: texture_2d<f32>;
@group(0) @binding(1) var atlas_sampler: sampler;

@vertex
fn vs_main(@builtin(vertex_index) index: u32, inst: Instance) -> VsOut {
    let corner = CORNERS[index];
    let pos = inst.dst.xy + corner * inst.dst.zw;
    let ndc = vec2(pos.x / inst.viewport.x * 2.0 - 1.0, 1.0 - pos.y / inst.viewport.y * 2.0);
    var out: VsOut;
    out.position = vec4(ndc, 0.0, 1.0);
    out.uv = mix(inst.uv.xy, inst.uv.zw, corner);
    out.color = inst.color;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let coverage = textureSample(atlas, atlas_sampler, in.uv).r;
    // Premultiplied tuyến tính: `vec4(C · cov · opacity, cov · opacity)`, `opacity` là alpha màu chữ.
    let a = in.color.a * coverage;
    return vec4(in.color.rgb * a, a);
}
