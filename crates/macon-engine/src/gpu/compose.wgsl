// Lệnh ghép của lớp có `Backdrop` (WP-BACKDROP 3.6, ADR 0019 QĐ-3 bước 4). Mọi toạ độ là pixel vật lý trong target của gốc
// backdrop; mọi màu tuyến tính premultiplied. Texture chỉ đọc bằng `textureLoad` có kiểm biên.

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
};

const FLAG_CONTENT = 1u;      // lớp có ảnh nội dung
const FLAG_MASK_CONTENT = 2u; // chưa bộ lọc nào nhân mặt nạ vào nội dung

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

// Đúng phép tính của `rounded_box_distance` trong `rect.wgsl` (test so thân hai hàm).
fn shape_distance(p: vec2<f32>, half_size: vec2<f32>, radius: f32) -> f32 {
    let q = abs(p) - half_size + vec2(radius);
    return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - radius;
}

fn shape_mask(p: vec2<f32>) -> f32 {
    let half_size = params.mask_rect.zw * 0.5;
    let local = p - (params.mask_rect.xy + half_size);
    return clamp(0.5 - shape_distance(local, half_size, params.mask_radii.x), 0.0, 1.0);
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

// Nội dung của lớp tại `p`. Định nghĩa DUY NHẤT cho cả hai entry: bộ lọc cuối danh sách (WP-GLASS) thêm vào đây.
fn content_term(p: vec2<i32>, mask: f32) -> vec4<f32> {
    if (params.flags & FLAG_CONTENT) == 0u {
        return vec4(0.0);
    }
    let c = texel(content, p - params.c_origin);
    if (params.flags & FLAG_MASK_CONTENT) != 0u {
        return c * mask;
    }
    return c;
}

// Backdrop chạy thật. Tắt blend: kết quả thay nền, vì nền đã nằm trong công thức qua bản chép.
@fragment
fn fs_backdrop(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(position.xy);
    let mask = shape_mask(position.xy);
    let b = texel(bhat, p - params.bhat_origin);
    let n = tone(blurred_backdrop(p, b));
    let c = content_term(p, mask);
    let behind = mask * n + (1.0 - mask) * b;
    return (1.0 - params.opacity) * b + params.opacity * (c + (1.0 - c.a) * behind);
}

// Backdrop lùi về màu đặc, và phần nội dung tràn ngoài hình (ở đó mặt nạ bằng 0). Blend src-over.
@fragment
fn fs_backdrop_solid(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let mask = shape_mask(position.xy);
    let c = content_term(vec2<i32>(position.xy), mask);
    return params.opacity * (c + (1.0 - c.a) * mask * params.fallback);
}
