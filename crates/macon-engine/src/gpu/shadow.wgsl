// Bóng giải tích của hình chữ nhật bo góc (WP-SHADOW). Ghép SAU `rect.wgsl` trong cùng module
// (`pipeline.rs`): dùng lại `CORNERS` và `rounded_box_distance`. WP-SHADOW không đổi `rect.wgsl` và pipeline màu
// đặc; issue #131 sau đó đổi `fs_main` của `rect.wgsl` (toạ độ từ tâm pixel), không đổi hai mục dùng lại này. Vùng cắt của
// hình có cạnh dưới 1 px dùng lại `is_thin` và `thin_cover` (issue #263), để khớp độ phủ của chính hình.
// Thuật toán và ngữ nghĩa: `gpu/shadow.rs`; mô hình CPU cùng phép, cùng thứ tự: `gpu/shadow/model.rs`.
// Mọi giá trị ở pixel vật lý. Chỉ + - * / sqrt abs min max clamp select: không exp/sin/cos.

struct ShadowInstance {
    @location(0) shape: vec4<f32>,        // hình S: x, y, w, h
    @location(1) shadow_rect: vec4<f32>,  // hình bóng T (ngoài) hoặc lỗ H (trong): x, y, w, h
    @location(2) color: vec4<f32>,        // linear RGBA premultiplied
    @location(3) params: vec4<f32>,       // bán kính S, bán kính T/H, sigma px (0: sắc), viền px
    @location(4) quad: vec4<f32>,         // x0, y0, x1, y1 (đã cắt clip trên CPU)
    @location(5) extra: vec4<f32>,        // rộng đích, cao đích, loại (0 ngoài, 1 trong), 0
};

// Không có varying nội suy: fragment chỉ đọc `position` (tâm pixel) và các trường `flat`, xem `fs_shadow`.
struct ShadowOut {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) shape: vec4<f32>,
    @location(1) @interpolate(flat) shadow_rect: vec4<f32>,
    @location(2) @interpolate(flat) color: vec4<f32>,
    @location(3) @interpolate(flat) params: vec4<f32>,
    @location(4) @interpolate(flat) kind: f32,
};

// Số đoạn cầu phương mỗi số hạng biên của dải góc (`shadow::SEGMENTS`, chọn bằng đo).
const SHADOW_SEGMENTS: u32 = 8u;
// Cửa sổ của dải góc, số sigma mỗi phía (`shadow::WINDOW_SIGMAS`).
const SHADOW_WINDOW: f32 = 4.0;
// |z| lớn hơn số này thì Φ bão hoà.
const SHADOW_PHI_LIMIT: f32 = 5.0;

@vertex
fn vs_shadow(@builtin(vertex_index) index: u32, inst: ShadowInstance) -> ShadowOut {
    let corner = CORNERS[index];
    // Quad lấy nguyên từ CPU (`effect_chain_bounds`, đã cắt clip): shader không tự tính lề.
    let pos = select(inst.quad.xy, inst.quad.zw, corner > vec2(0.5));
    let size = inst.extra.xy;
    let ndc = vec2(pos.x / size.x * 2.0 - 1.0, 1.0 - pos.y / size.y * 2.0);
    var out: ShadowOut;
    out.position = vec4(ndc, 0.0, 1.0);
    out.shape = inst.shape;
    out.shadow_rect = inst.shadow_rect;
    out.color = inst.color;
    out.params = inst.params;
    out.kind = inst.extra.z;
    return out;
}

// Φ(z) = ½(1 + erf(z/√2)), erf theo Abramowitz–Stegun 7.1.28 (sai số tuyệt đối <= 3e-7).
fn shadow_phi(z: f32) -> f32 {
    let x = min(abs(z), SHADOW_PHI_LIMIT) * 0.70710678;
    let p = 1.0 + x * (0.0705230784 + x * (0.0422820123 + x * (0.0092705272 + x * (0.0001520143
        + x * (0.0002765672 + x * 0.0000430638)))));
    let p2 = p * p;
    let p4 = p2 * p2;
    let p8 = p4 * p4;
    let p16 = p8 * p8;
    let tail = 0.5 / p16;
    return select(tail, 1.0 - tail, z >= 0.0);
}

// Cung góc tham số hoá bằng nửa góc, u trong [0, 1]: t(u) tung độ, w(u) nửa bề rộng hàng.
fn shadow_arc_t(u: f32, b: f32, r: f32) -> f32 {
    return b - r + r * (2.0 * u / (1.0 + u * u));
}

fn shadow_arc_w(u: f32, a: f32, r: f32) -> f32 {
    return a - r + r * ((1.0 - u * u) / (1.0 + u * u));
}

fn shadow_u_of_t(t: f32, b: f32, r: f32) -> f32 {
    let v = clamp((t - (b - r)) / r, 0.0, 1.0);
    return v / (1.0 + sqrt(1.0 - v * v));
}

fn shadow_u_of_w(w: f32, a: f32, r: f32) -> f32 {
    let q = clamp((w - (a - r)) / r, 0.0, 1.0);
    return sqrt((1.0 - q) / (1.0 + q));
}

fn shadow_mass(u: f32, y: f32, b: f32, r: f32, sigma: f32) -> f32 {
    return shadow_phi((shadow_arc_t(u, b, r) - y) / sigma);
}

// Dải góc trên (t trong [b - r, b]) của mặt nạ mờ tại (x, y). Mỗi số hạng biên Φ((x ± w)/σ) xét riêng trong
// cửa sổ ±4σ theo t và theo w; ngoài cửa sổ w số hạng bão hoà nên cộng khối lượng chính xác.
fn shadow_band(x: f32, y: f32, a: f32, b: f32, r: f32, sigma: f32) -> f32 {
    let window = SHADOW_WINDOW * sigma;
    let t_lo = max(b - r, y - window);
    let t_hi = min(b, y + window);
    if t_lo >= t_hi {
        return 0.0;
    }
    let u_lo = shadow_u_of_t(t_lo, b, r);
    let u_hi = shadow_u_of_t(t_hi, b, r);
    var total = 0.0;
    for (var side = 0u; side < 2u; side++) {
        let sgn = select(-1.0, 1.0, side == 0u);
        let m = -sgn * x;
        let ua = clamp(shadow_u_of_w(m + window, a, r), u_lo, u_hi);
        let ub = clamp(shadow_u_of_w(m - window, a, r), u_lo, u_hi);
        var term: f32;
        if side == 0u {
            term = shadow_mass(ua, y, b, r, sigma) - shadow_mass(u_lo, y, b, r, sigma);
        } else {
            term = shadow_mass(u_hi, y, b, r, sigma) - shadow_mass(ub, y, b, r, sigma);
        }
        if ub > ua {
            let du = (ub - ua) / f32(SHADOW_SEGMENTS);
            var prev = shadow_mass(ua, y, b, r, sigma);
            for (var k = 0u; k < SHADOW_SEGMENTS; k++) {
                let next = shadow_mass(ua + du * f32(k + 1u), y, b, r, sigma);
                let w = shadow_arc_w(ua + du * (f32(k) + 0.5), a, r);
                term = term + (next - prev) * shadow_phi((x + sgn * w) / sigma);
                prev = next;
            }
        }
        total = total + sgn * term;
    }
    return total;
}

// Mặt nạ mờ (σ > 0) của hình nửa cạnh (a, b), bán kính r, tại toạ độ cục bộ (x, y), chưa kẹp.
fn shadow_blur(x: f32, y: f32, a: f32, b: f32, r: f32, sigma: f32) -> f32 {
    let yb = b - r;
    var v = (shadow_phi((x + a) / sigma) - shadow_phi((x - a) / sigma))
        * (shadow_phi((yb - y) / sigma) - shadow_phi((-yb - y) / sigma));
    if r > 0.0 {
        v = v + shadow_band(x, y, a, b, r, sigma) + shadow_band(x, -y, a, b, r, sigma);
    }
    return v;
}

@fragment
fn fs_shadow(in: ShadowOut) -> @location(0) vec4<f32> {
    // Toạ độ cục bộ tính từ tâm pixel, KHÔNG nội suy từ đỉnh (bài học WARP của `paint_rect.wgsl`): giả định
    // viewport của pass là cả đích (không `set_viewport`), `extra.xy` là cỡ đích, 1 mẫu mỗi pixel.
    let p = in.position.xy;
    let shape_half = in.shape.zw * 0.5;
    let local_shape = p - (in.shape.xy + shape_half);
    let d = rounded_box_distance(local_shape, shape_half, in.params.x);
    let inner = in.kind > 0.5;
    var clip: f32;
    if is_thin(shape_half) {
        // Hình rỗng cũng vào đây và có độ phủ 0, nên không cắt bóng ngoài (issue #262).
        let cover = thin_cover(local_shape, shape_half - vec2(select(0.0, in.params.w, inner)));
        clip = select(1.0 - cover, cover, inner);
    } else if inner {
        // Vùng bên trong viền (`inner_cover` của `rect.wgsl`; không viền: độ phủ của hình).
        clip = clamp(0.5 - (d + in.params.w), 0.0, 1.0);
    } else {
        // Bóng ngoài bị cắt trong vùng của chính hình.
        clip = 1.0 - clamp(0.5 - d, 0.0, 1.0);
    }
    if clip <= 0.0 {
        return vec4(0.0);
    }
    let shadow_half = in.shadow_rect.zw * 0.5;
    var mask = 0.0;
    if shadow_half.x > 0.0 && shadow_half.y > 0.0 {
        let local = p - (in.shadow_rect.xy + shadow_half);
        var raw: f32;
        if in.params.z > 0.0 {
            raw = shadow_blur(local.x, local.y, shadow_half.x, shadow_half.y, in.params.y, in.params.z);
        } else {
            raw = 0.5 - rounded_box_distance(local, shadow_half, in.params.y);
        }
        mask = clamp(raw, 0.0, 1.0);
    }
    var cover: f32;
    if inner {
        cover = (1.0 - mask) * clip;
    } else {
        cover = mask * clip;
    }
    // Đầu ra premultiplied tuyến tính (blend premultiplied, `pipeline.rs`).
    return in.color * cover;
}
