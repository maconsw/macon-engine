// Pass hiệu ứng của lớp (WP-BLUR 3.5, 3.7): tam giác phủ cả đích, đọc nguồn bằng `textureLoad` (texel nguyên, không
// sampler). Mọi giá trị là premultiplied tuyến tính; texel ngoài nguồn là 0.

// Bố trí U-B: offset từng trường là hằng của `gpu/effect_draw.rs`. `mask_*`, `origin`, `flags` dành cho
// mặt nạ hình (cần pipeline hình của lớp, WP-LAYER b5).
struct EffectParams {
    weights: array<vec4<f32>, 33>, // w_j ở [j / 4][j % 4], 0 <= j <= k <= 128
    color: vec4<f32>,
    mask_rect: vec4<f32>,
    mask_radii: vec4<f32>,
    origin: vec2<f32>,
    offset: vec2<f32>,
    dir: vec2<i32>,
    k: u32,
    d: u32,
    flags: u32,
};

@group(0) @binding(0) var<uniform> params: EffectParams;
@group(1) @binding(0) var source: texture_2d<f32>;
@group(1) @binding(1) var shadow: texture_2d<f32>; // chỉ `fs_merge`; dùng kênh alpha

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4(corner * 2.0 - 1.0, 0.0, 1.0);
}

// WGSL không bảo đảm giá trị của `textureLoad` ngoài biên: kiểm tường minh.
fn texel(p: vec2<i32>) -> vec4<f32> {
    let size = vec2<i32>(textureDimensions(source));
    if any(p < vec2(0)) || any(p >= size) {
        return vec4(0.0);
    }
    return textureLoad(source, p, 0);
}

// Nhân Gaussian một trục theo `dir`, đối xứng, chính xác từng texel.
@fragment
fn fs_blur(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(position.xy);
    var sum = params.weights[0].x * texel(p);
    for (var j = 1u; j <= params.k; j++) {
        let at = i32(j) * params.dir;
        sum += params.weights[j / 4u][j % 4u] * (texel(p + at) + texel(p - at));
    }
    return sum;
}

// Trung bình hộp `d x d`.
@fragment
fn fs_down(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let d = i32(params.d);
    let base = vec2<i32>(position.xy) * d;
    var sum = vec4(0.0);
    for (var y = 0; y < d; y++) {
        for (var x = 0; x < d; x++) {
            sum += texel(base + vec2(x, y));
        }
    }
    return sum / f32(d * d);
}

// Song tuyến từ mức `d` lên độ phân giải đầy đủ.
@fragment
fn fs_up(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let u = (floor(position.xy) + 0.5) / f32(params.d) - 0.5;
    let base = floor(u);
    let f = u - base;
    let p = vec2<i32>(base);
    let top = mix(texel(p), texel(p + vec2(1, 0)), f.x);
    let bottom = mix(texel(p + vec2(0, 1)), texel(p + vec2(1, 1)), f.x);
    return mix(top, bottom, f.y);
}

fn shadow_alpha(p: vec2<i32>) -> f32 {
    let size = vec2<i32>(textureDimensions(shadow));
    if any(p < vec2(0)) || any(p >= size) {
        return 0.0;
    }
    return textureLoad(shadow, p, 0).a;
}

// Ảnh hiện tại trên bóng: bóng là alpha của ảnh mức `d`, dịch `offset` px bằng song tuyến, tô `color`.
@fragment
fn fs_merge(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let current = texel(vec2<i32>(position.xy));
    let u = (floor(position.xy) + 0.5 - params.offset) / f32(params.d) - 0.5;
    let base = floor(u);
    let f = u - base;
    let p = vec2<i32>(base);
    let top = mix(shadow_alpha(p), shadow_alpha(p + vec2(1, 0)), f.x);
    let bottom = mix(shadow_alpha(p + vec2(0, 1)), shadow_alpha(p + vec2(1, 1)), f.x);
    return current + (1.0 - current.a) * mix(top, bottom, f.y) * params.color;
}

// Một `ColorMatrix` hoặc `Noise` đứng trước `Blur`/`DropShadow` (WP-GLASS A.3.3). Offset từng trường: `FilterParams`
// trong `gpu/compose.rs`.
struct SingleFilterParams {
    kinds: vec4<u32>,             // chỉ ô đầu; entry đã định loại nên shader không đọc
    seeds: vec4<u32>,             // chỉ ô đầu
    params: array<vec4<f32>, 5>,
    anchor: vec2<i32>,            // gốc neo hạt, pixel của đích
    src_origin: vec2<i32>,        // gốc ảnh nguồn, pixel của đích
    mask_rect: vec4<f32>,
    mask_radii: vec4<f32>,
    flags: u32,                   // FLAG_MASK_CONTENT: pass đầu tiên đọc nội dung
};

@group(0) @binding(0) var<uniform> single: SingleFilterParams;

fn single_source(position: vec2<f32>) -> vec4<f32> {
    let c = texel(vec2<i32>(position) - single.src_origin);
    if (single.flags & FLAG_MASK_CONTENT) != 0u {
        return c * shape_mask(position, single.mask_rect, single.mask_radii.x);
    }
    return c;
}

@fragment
fn fs_color_matrix(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    return apply_matrix(single_source(position.xy), single.params);
}

@fragment
fn fs_noise(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(position.xy) - single.anchor;
    return apply_noise(single_source(position.xy), single.params[0].x, single.seeds.x, at);
}
