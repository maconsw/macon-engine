// Lệnh ghép của lớp có `Backdrop` (WP-BACKDROP 3.6, ADR 0019 QĐ-3 bước 4) và của lớp không `Backdrop` có đuôi bộ lọc
// (WP-GLASS A.3.3). Nối sau `filter.wgsl`. Mọi toạ độ là pixel vật lý trong đích của lệnh ghép; mọi màu tuyến tính
// premultiplied. Texture chỉ đọc bằng `textureLoad` có kiểm biên.

struct BackdropParams {
    w_rows: array<vec4<f32>, 3>, // ma trận bão hoà × độ sáng trên RGB, theo hàng
    tint: vec4<f32>,
    fallback: vec4<f32>,         // alpha 1
    mask_rect: vec4<f32>,        // x, y, w, h của hình
    mask_radii: vec4<f32>,       // bán kính ở x; ba số còn lại để dành
    bhat_origin: vec2<i32>,
    n_origin: vec2<i32>,         // gốc vùng thu `A`
    c_origin: vec2<i32>,
    opacity: f32,
    d: u32,                      // bậc của ảnh mờ; 0: không mờ, tầng nền đọc bản chép nền
    flags: u32,                  // xem FLAG_*
    glass: vec4<f32>,            // kính: biên độ hạt, độ sáng viền, bề rộng viền (px, dương), 0
    tail: FilterTail,
    anchor: vec2<i32>,           // gốc neo hạt
    count: u32,                  // số ô dùng của `tail`
};

const FLAG_CONTENT = 1u; // lớp có ảnh nội dung
const GLASS_NOISE_SEED = 0u; // chung cho mọi lớp (WP-GLASS Q-G2)

@group(0) @binding(0) var<uniform> params: BackdropParams;
@group(1) @binding(0) var bhat: texture_2d<f32>;
@group(1) @binding(1) var blurred: texture_2d<f32>;
@group(1) @binding(2) var content: texture_2d<f32>;

// Một tam giác phủ cả target; người gọi giới hạn bằng scissor.
@vertex
fn vs_backdrop(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(index & 1u) * 4 - 1);
    let y = f32(i32(index >> 1u) * 4 - 1);
    return vec4(x, y, 0.0, 1.0);
}

// Texel `q`; ngoài texture là trong suốt.
fn texel(image: texture_2d<f32>, q: vec2<i32>) -> vec4<f32> {
    if any(q < vec2(0)) || any(q >= vec2<i32>(textureDimensions(image))) {
        return vec4(0.0);
    }
    return textureLoad(image, q, 0);
}

// Nền đã mờ tại pixel `p`: phóng song tuyến từ bậc `d` (bậc 1 rơi đúng tâm texel).
fn blurred_backdrop(p: vec2<i32>, backdrop: vec4<f32>) -> vec4<f32> {
    if params.d == 0u {
        return backdrop;
    }
    let at = p - params.n_origin;
    if params.d == 1u {
        return texel(blurred, at);
    }
    let u = (vec2<f32>(at) + 0.5) / f32(params.d) - 0.5;
    let base = floor(u);
    let t = u - base;
    let q = vec2<i32>(base);
    let top = mix(texel(blurred, q), texel(blurred, q + vec2(1, 0)), t.x);
    let bottom = mix(texel(blurred, q + vec2(0, 1)), texel(blurred, q + vec2(1, 1)), t.x);
    return mix(top, bottom, t.y);
}

// Bão hoà và độ sáng trên màu đã bỏ nhân alpha, kẹp một lần, rồi phủ `tint`.
fn tone(n: vec4<f32>) -> vec4<f32> {
    var color = vec3(0.0);
    if n.a > 0.0 {
        let c = n.rgb / n.a;
        let w = params.w_rows;
        color = clamp(vec3(dot(w[0].xyz, c), dot(w[1].xyz, c), dot(w[2].xyz, c)), vec3(0.0), vec3(1.0)) * n.a;
    }
    return params.tint + (1.0 - params.tint.a) * vec4(color, n.a);
}

// Hai số hạng kính trên tầng nền đã phủ `tint` (WP-GLASS A.3.1, A.3.2): hạt neo theo lớp, rồi viền trắng phủ lên, giảm
// tuyến tính từ mép vào trong. `distance` âm bên trong hình. Hạt 0 và viền 0 trả đúng `n` từng bit: `n` từ `tone` có màu
// không vượt alpha nên phép kẹp của hạt không đổi nó.
fn glass_terms(n: vec4<f32>, at: vec2<i32>, distance: f32) -> vec4<f32> {
    let grained = apply_noise(n, params.glass.x, GLASS_NOISE_SEED, at);
    let rim = params.glass.y * clamp(1.0 + distance / params.glass.z, 0.0, 1.0);
    return rim + (1.0 - rim) * grained;
}

// Nội dung của lớp tại `p`: mặt nạ trước, rồi đuôi bộ lọc. Định nghĩa DUY NHẤT cho cả hai entry có `Backdrop`.
fn content_term(p: vec2<i32>, mask: f32) -> vec4<f32> {
    if (params.flags & FLAG_CONTENT) == 0u {
        return vec4(0.0);
    }
    var c = texel(content, p - params.c_origin);
    if (params.flags & FLAG_MASK_CONTENT) != 0u {
        c *= mask;
    }
    return apply_tail(c, params.tail, params.count, p - params.anchor);
}

// Backdrop chạy thật. Tắt blend: kết quả thay nền, vì nền đã nằm trong công thức qua bản chép.
@fragment
fn fs_backdrop(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(position.xy);
    let distance = rect_distance(position.xy, params.mask_rect, params.mask_radii.x);
    let mask = coverage(distance);
    let b = texel(bhat, p - params.bhat_origin);
    let n = glass_terms(tone(blurred_backdrop(p, b)), p - params.anchor, distance);
    let c = content_term(p, mask);
    let behind = mask * n + (1.0 - mask) * b;
    return (1.0 - params.opacity) * b + params.opacity * (c + (1.0 - c.a) * behind);
}

// Backdrop lùi về màu đặc, và phần nội dung tràn ngoài hình (ở đó mặt nạ bằng 0). Blend src-over.
@fragment
fn fs_backdrop_solid(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let mask = shape_mask(position.xy, params.mask_rect, params.mask_radii.x);
    let c = content_term(vec2<i32>(position.xy), mask);
    return params.opacity * (c + (1.0 - c.a) * mask * params.fallback);
}

// Lớp không `Backdrop`. Blend src-over.
struct ComposeParams {
    tail: FilterTail,
    mask_rect: vec4<f32>,
    mask_radii: vec4<f32>,
    anchor: vec2<i32>,
    c_origin: vec2<i32>,
    opacity: f32,
    flags: u32,
    count: u32,
};

@group(0) @binding(0) var<uniform> compose: ComposeParams;

@fragment
fn fs_compose(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(position.xy);
    var c = texel(content, p - compose.c_origin);
    if (compose.flags & FLAG_MASK_CONTENT) != 0u {
        c *= shape_mask(position.xy, compose.mask_rect, compose.mask_radii.x);
    }
    return compose.opacity * apply_tail(c, compose.tail, compose.count, p - compose.anchor);
}
