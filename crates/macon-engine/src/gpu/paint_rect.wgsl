// Hình chữ nhật tô gradient (WP-GRAD). Ghép SAU `rect.wgsl` trong cùng module (`pipeline.rs`): dùng lại
// `CORNERS` và `rounded_box_distance`. WP-GRAD không đổi `rect.wgsl` và pipeline màu đặc; issue #131 sau đó đổi
// `fs_main` của `rect.wgsl` (toạ độ từ tâm pixel), không đổi hai mục dùng lại này. Hình có cạnh dưới 1 px dùng lại
// `is_thin`, `thin_cover` và `thin_inner_share` (issue #263).
//
// Buffer paint (`gpu/paint.rs`): mảng u32, số thực là bit của f32. Header 4 từ (tuyến tính: Ax, Ay, t0, k
// với t = (dot(p, A) + t0) * k; xuyên tâm: Cx, Cy, s, k với t = length(p * s - C) * k; `s`, `k` chia đều
// các số hạng cho một luỹ thừa của 2 để giá trị rất lớn không tràn mà giữ tỉ lệ), rồi mỗi stop 5 từ
// (offset, r, g, b, a: Linear RGB premultiplied). Mọi giá trị ở pixel vật lý.

struct PaintInstance {
    @location(0) rect: vec4<f32>,    // x, y, w, h
    @location(1) paint: vec4<u32>,   // từ đầu header, số stop, cờ (bit 0 xuyên tâm, bit 1-2 spread, bit 3 viền), 0
    @location(2) border: vec4<f32>,  // linear RGBA, alpha thẳng
    @location(3) params: vec4<f32>,  // radius, border_width, viewport_w, viewport_h
};

// Không có varying nội suy: fragment chỉ đọc `position` (tâm pixel) và các trường `flat`, xem `fs_paint`.
struct PaintOut {
    @builtin(position) position: vec4<f32>,
    @location(1) @interpolate(flat) rect: vec4<f32>,
    @location(2) @interpolate(flat) paint: vec4<u32>,
    @location(3) @interpolate(flat) border: vec4<f32>,
    @location(4) @interpolate(flat) params: vec4<f32>,
};

@group(0) @binding(0) var<storage, read> paint_words: array<u32>;

const HEADER_WORDS: u32 = 4u;
const STOP_WORDS: u32 = 5u;
const MAX_STOPS: u32 = 32u;

@vertex
fn vs_paint(@builtin(vertex_index) index: u32, inst: PaintInstance) -> PaintOut {
    let corner = CORNERS[index];
    // Như `vs_main`: nới 1px mỗi phía để viền khử răng cưa không bị cắt.
    let pos = inst.rect.xy - vec2(1.0) + corner * (inst.rect.zw + vec2(2.0));
    let viewport = inst.params.zw;
    let ndc = vec2(pos.x / viewport.x * 2.0 - 1.0, 1.0 - pos.y / viewport.y * 2.0);
    var out: PaintOut;
    out.position = vec4(ndc, 0.0, 1.0);
    out.rect = inst.rect;
    out.paint = inst.paint;
    out.border = inst.border;
    out.params = inst.params;
    return out;
}

fn paint_f32(word: u32) -> f32 {
    return bitcast<f32>(paint_words[word]);
}

fn stop_color(stop: u32) -> vec4<f32> {
    return vec4(paint_f32(stop + 1u), paint_f32(stop + 2u), paint_f32(stop + 3u), paint_f32(stop + 4u));
}

// Vị trí trên gradient sau spread, trong [0, 1] (cùng phép với `gradient::apply_spread`).
fn gradient_position(p: vec2<f32>, header: u32, flags: u32) -> f32 {
    let h = vec4(paint_f32(header), paint_f32(header + 1u), paint_f32(header + 2u), paint_f32(header + 3u));
    var t: f32;
    if (flags & 1u) == 0u {
        t = (p.x * h.x + p.y * h.y + h.z) * h.w;
    } else {
        t = length(p * h.z - h.xy) * h.w;
    }
    let spread = (flags >> 1u) & 3u;
    if spread == 0u {
        return clamp(t, 0.0, 1.0);
    }
    if spread == 1u {
        return t - floor(t);
    }
    let m = t - 2.0 * floor(t * 0.5);
    return select(m, 2.0 - m, m > 1.0);
}

// Màu Linear RGB premultiplied tại tâm pixel `p`, chọn stop như `StopTable::color_at`.
fn gradient_color(p: vec2<f32>, paint: vec4<u32>) -> vec4<f32> {
    let t = gradient_position(p, paint.x, paint.z);
    let first = paint.x + HEADER_WORDS;
    let count = min(paint.y, MAX_STOPS);
    if t < paint_f32(first) {
        return stop_color(first);
    }
    // `next` = số stop có offset <= t (offset không giảm: dừng ở stop đầu tiên > t, như `partition_point`).
    var next = 1u;
    for (var i = 1u; i < count; i++) {
        if paint_f32(first + i * STOP_WORDS) > t {
            break;
        }
        next = i + 1u;
    }
    if next >= count {
        return stop_color(first + (count - 1u) * STOP_WORDS);
    }
    let a = first + (next - 1u) * STOP_WORDS;
    let b = first + next * STOP_WORDS;
    // offset[b] > t >= offset[a] nên mẫu số dương.
    let f = (t - paint_f32(a)) / (paint_f32(b) - paint_f32(a));
    let ca = stop_color(a);
    return ca + (stop_color(b) - ca) * f;
}

@fragment
fn fs_paint(in: PaintOut) -> @location(0) vec4<f32> {
    let half_size = in.rect.zw * 0.5;
    // Toạ độ so với tâm hình tính từ tâm pixel, KHÔNG nội suy từ đỉnh: rasterizer D3D (WARP) snap đỉnh về
    // lưới 1/256 px (fixed point 16.8), làm varying lệch tới 1/512 px so với tâm pixel thật và đổi độ phủ
    // SDF đủ một byte sRGB ở chỗ kẹp với kênh tối (CI #130). Cùng phép tính và thứ tự với tham chiếu CPU.
    // Giả định: `position.xy` cùng hệ toạ độ với `rect` (pixel vật lý của đích, gốc trên-trái), vì viewport
    // của pass là cả đích (không `set_viewport`), `params.zw` là cỡ đích và 1 mẫu mỗi pixel (`position.xy`
    // là tâm pixel). Thêm viewport/offset, MSAA hay sample shading thì phải xem lại.
    let local = in.position.xy - (in.rect.xy + half_size);
    let outer = rounded_box_distance(local, half_size, in.params.x);
    let thin = is_thin(half_size);
    var outer_cover = clamp(0.5 - outer, 0.0, 1.0);
    if thin {
        outer_cover = thin_cover(local, half_size);
    }
    var color = gradient_color(in.position.xy, in.paint);
    if (in.paint.z & 8u) != 0u {
        // Có viền: trộn viền với gradient ở dải viền theo độ phủ trong, ở premultiplied (gradient đã
        // premultiplied, không chia alpha được khi a = 0). Đường màu đặc trộn ở alpha thẳng: hai đường chỉ
        // khác ở dải viền/nền khi alpha hai bên khác nhau.
        var inner_cover = clamp(0.5 - (outer + in.params.y), 0.0, 1.0);
        if thin {
            inner_cover = thin_inner_share(local, half_size, in.params.y, outer_cover);
        }
        let border = vec4(in.border.rgb * in.border.a, in.border.a);
        color = mix(border, color, inner_cover);
    }
    // Đầu ra premultiplied tuyến tính, nhân độ phủ ngoài (blend premultiplied, `pipeline.rs`).
    return color * outer_cover;
}
