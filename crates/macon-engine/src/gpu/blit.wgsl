// Ghép texture viewport lên khung: quad 1:1, lấy mẫu RGBA. Mọi giá trị ở pixel vật lý.

struct Instance {
    @location(0) dst: vec4<f32>,      // x, y, w, h
    @location(1) uv: vec4<f32>,       // u0, v0, u1, v1
    @location(2) tint: vec4<f32>,     // màu alpha thẳng nhân vào màu lấy mẫu (trắng đục = giữ nguyên)
    @location(3) viewport: vec4<f32>, // w, h, 0, 0
};

struct VsOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) tint: vec4<f32>,
};

const CORNERS = array<vec2<f32>, 6>(
    vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0),
    vec2(0.0, 1.0), vec2(1.0, 0.0), vec2(1.0, 1.0),
);

@group(0) @binding(0) var content: texture_2d<f32>;
@group(0) @binding(1) var content_sampler: sampler;

@vertex
fn vs_main(@builtin(vertex_index) index: u32, inst: Instance) -> VsOut {
    let corner = CORNERS[index];
    let pos = inst.dst.xy + corner * inst.dst.zw;
    let ndc = vec2(pos.x / inst.viewport.x * 2.0 - 1.0, 1.0 - pos.y / inst.viewport.y * 2.0);
    var out: VsOut;
    out.position = vec4(ndc, 0.0, 1.0);
    out.uv = mix(inst.uv.xy, inst.uv.zw, corner);
    out.tint = inst.tint;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // Texel đã là premultiplied tuyến tính (texture viewport vẽ bằng cùng hợp đồng): KHÔNG nhân alpha
    // lần nữa. Tint là màu alpha thẳng; đổi sang premultiplied rồi nhân CẢ RGBA, nên tint `(1, 1, 1, t)`
    // là nhân opacity `t` vào cả RGBA.
    let tint = vec4(in.tint.rgb * in.tint.a, in.tint.a);
    return textureSample(content, content_sampler, in.uv) * tint;
}
