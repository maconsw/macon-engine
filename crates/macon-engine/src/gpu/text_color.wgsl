// Glyph màu: quad lấy mẫu atlas RGBA8 (đã nhân alpha TRONG sRGB mã hoá, KHÔNG phải định dạng *Srgb).
// Bỏ nhân (`rgb / a`, sRGB mã hoá) → giải mã sRGB → nhân alpha trong không gian tuyến tính: đầu ra
// premultiplied tuyến tính như mọi shader khác (blend premultiplied). `color.a` là độ mờ của màu chữ
// (rgb bị bỏ qua).

struct Instance {
    @location(0) dst: vec4<f32>,     // x, y, w, h
    @location(1) uv: vec4<f32>,      // u0, v0, u1, v1
    @location(2) color: vec4<f32>,   // chỉ dùng alpha
    @location(3) viewport: vec4<f32>, // w, h, 0, 0
};

struct VsOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) opacity: f32,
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
    out.opacity = inst.color.a;
    return out;
}

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let low = c / 12.92;
    let high = pow((c + vec3(0.055)) / 1.055, vec3(2.4));
    return select(high, low, c <= vec3(0.04045));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let texel = textureSample(atlas, atlas_sampler, in.uv);
    // Texel trong suốt: không đóng góp gì; không chia cho 0 (0/0 là NaN và NaN · 0 vẫn là NaN).
    if texel.a <= 0.0 {
        return vec4(0.0);
    }
    // Atlas premultiplied hợp lệ có `rgb <= a`; kẹp để đầu ra vẫn là màu premultiplied hợp lệ.
    let straight = min(texel.rgb / texel.a, vec3(1.0));
    let a = texel.a * in.opacity;
    return vec4(srgb_to_linear(straight) * a, a);
}
