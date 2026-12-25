// Bộ lọc nội dung `ColorMatrix`, `Noise` và mặt nạ hình của lớp (WP-GLASS A.3.1, A.3.3; ADR 0019 QĐ-6). Nối trước
// `compose.wgsl` và `effect.wgsl`: một định nghĩa cho pass ghép và pass riêng. Mọi màu tuyến tính premultiplied.

const KIND_COLOR_MATRIX = 1u;
const KIND_NOISE = 2u;

const FLAG_MASK_CONTENT = 2u; // chưa bộ lọc nào nhân mặt nạ vào nội dung

// Đuôi bộ lọc gộp vào pass ghép: ô `i` là phần tử thứ `i` của đuôi, đúng thứ tự danh sách.
struct FilterTail {
    kinds: vec4<u32>,
    seeds: vec4<u32>,
    params: array<vec4<f32>, 20>, // ô `i` ở [5i, 5i + 5): 20 hệ số theo hàng, hoặc biên độ hạt ở số đầu
};

// Đúng phép tính của `rounded_box_distance` trong `rect.wgsl` (test so thân hai hàm).
fn shape_distance(p: vec2<f32>, half_size: vec2<f32>, radius: f32) -> f32 {
    let q = abs(p) - half_size + vec2(radius);
    return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - radius;
}

// Khoảng cách có dấu (px, âm bên trong) từ tâm pixel `p` tới mép hình `rect` (x, y, w, h).
fn rect_distance(p: vec2<f32>, rect: vec4<f32>, radius: f32) -> f32 {
    let half_size = rect.zw * 0.5;
    return shape_distance(p - (rect.xy + half_size), half_size, radius);
}

// Mặt nạ của pixel có tâm cách mép `distance`.
fn coverage(distance: f32) -> f32 {
    return clamp(0.5 - distance, 0.0, 1.0);
}

// Mặt nạ tại tâm pixel `p` của hình `rect`. Chưa đúng khi hình có cạnh dưới 1 px: không có nhánh `thin_cover` của
// `rect.wgsl` (issue #263). Phải xử lý trước khi công khai lớp có hình (WP-LAYER b8).
fn shape_mask(p: vec2<f32>, rect: vec4<f32>, radius: f32) -> f32 {
    return coverage(rect_distance(p, rect, radius));
}

fn lowbias32(value: u32) -> u32 {
    var v = value;
    v ^= v >> 16u;
    v *= 0x7feb352du;
    v ^= v >> 15u;
    v *= 0x846ca68bu;
    v ^= v >> 16u;
    return v;
}

// `at`: pixel tương đối gốc neo, ép `u32` bù hai. Chỉ phép nguyên, nên cùng bit với `glass_ref::noise_hash`.
fn noise_hash(at: vec2<i32>, seed: u32) -> u32 {
    let p = bitcast<vec2<u32>>(at);
    return lowbias32(p.x ^ lowbias32(p.y ^ lowbias32(seed)));
}

// 24 bit cao của băm, trong [-0,5, 0,5), chính xác trong `f32`.
fn noise_value(at: vec2<i32>, seed: u32) -> f32 {
    return f32(noise_hash(at, seed) >> 8u) * 0x1p-24 - 0.5;
}

// Hạt đơn sắc theo tỷ lệ alpha, kẹp [0, a]; alpha không đổi.
fn apply_noise(c: vec4<f32>, amount: f32, seed: u32, at: vec2<i32>) -> vec4<f32> {
    let grain = amount * noise_value(at, seed) * c.a;
    return vec4(clamp(c.rgb + grain, vec3(0.0), vec3(c.a)), c.a);
}

// Năm bước của QĐ-6 với ma trận 4 x 5 xếp liền theo hàng: alpha 0 giữ trong suốt, bỏ nhân alpha, nhân, kẹp, nhân lại.
fn apply_matrix(c: vec4<f32>, m: array<vec4<f32>, 5>) -> vec4<f32> {
    if c.a <= 0.0 {
        return vec4(0.0);
    }
    let x = vec4(c.rgb / c.a, c.a);
    let y = clamp(
        vec4(
            dot(m[0], x) + m[1].x,
            dot(vec4(m[1].yzw, m[2].x), x) + m[2].y,
            dot(vec4(m[2].zw, m[3].xy), x) + m[3].z,
            dot(vec4(m[3].w, m[4].xyz), x) + m[4].w,
        ),
        vec4(0.0),
        vec4(1.0),
    );
    return vec4(y.rgb * y.a, y.a);
}

// Áp `count` ô đầu lần lượt, không gộp, không sắp lại.
fn apply_tail(c: vec4<f32>, tail: FilterTail, count: u32, at: vec2<i32>) -> vec4<f32> {
    var t = tail; // biến cục bộ để chỉ số động hợp lệ
    var color = c;
    for (var i = 0u; i < count; i++) {
        let k = 5u * i;
        if t.kinds[i] == KIND_COLOR_MATRIX {
            let m = array(t.params[k], t.params[k + 1u], t.params[k + 2u], t.params[k + 3u], t.params[k + 4u]);
            color = apply_matrix(color, m);
        } else if t.kinds[i] == KIND_NOISE {
            color = apply_noise(color, t.params[k].x, t.seeds[i], at);
        }
    }
    return color;
}
