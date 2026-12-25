// Hình chữ nhật bo góc + viền bằng khoảng cách có dấu (SDF). Mọi giá trị ở pixel vật lý.

struct Instance {
    @location(0) rect: vec4<f32>,    // x, y, w, h
    @location(1) fill: vec4<f32>,    // linear RGBA
    @location(2) border: vec4<f32>,  // linear RGBA
    @location(3) params: vec4<f32>,  // radius, border_width, viewport_w, viewport_h
};

// Không có varying nội suy: fragment chỉ đọc `position` (tâm pixel) và các trường `flat`, xem `fs_main`.
struct VsOut {
    @builtin(position) position: vec4<f32>,
    @location(1) @interpolate(flat) rect: vec4<f32>,
    @location(2) @interpolate(flat) fill: vec4<f32>,
    @location(3) @interpolate(flat) border: vec4<f32>,
    @location(4) @interpolate(flat) params: vec4<f32>,
};

const CORNERS = array<vec2<f32>, 6>(
    vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0),
    vec2(0.0, 1.0), vec2(1.0, 0.0), vec2(1.0, 1.0),
);

@vertex
fn vs_main(@builtin(vertex_index) index: u32, inst: Instance) -> VsOut {
    let corner = CORNERS[index];
    // Nới 1px mỗi phía để viền khử răng cưa không bị cắt.
    let pos = inst.rect.xy - vec2(1.0) + corner * (inst.rect.zw + vec2(2.0));
    let viewport = inst.params.zw;
    let ndc = vec2(pos.x / viewport.x * 2.0 - 1.0, 1.0 - pos.y / viewport.y * 2.0);
    var out: VsOut;
    out.position = vec4(ndc, 0.0, 1.0);
    out.rect = inst.rect;
    out.fill = inst.fill;
    out.border = inst.border;
    out.params = inst.params;
    return out;
}

fn rounded_box_distance(p: vec2<f32>, half_size: vec2<f32>, radius: f32) -> f32 {
    let q = abs(p) - half_size + vec2(radius);
    return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - radius;
}

// Pipeline có xử lý hình có cạnh dưới 1 px không. Pipeline của lượt chỉ gồm hình thường đặt `false`: trình biên dịch shader bỏ
// hẳn nhánh hình mỏng, vốn được tính ở MỌI pixel dù kết quả bị bỏ (issue #241). Lượt có hình mỏng dùng `true` cho mọi hình.
override thin_rects: bool = true;

// Hình có cạnh dưới 1 px. Khoảng cách có dấu chỉ biết mép gần nhất nên không thấy mép đối diện cũng nằm trong pixel: hình
// rộng 0,01 px có độ phủ khoảng 0,5 (issue #263). Hình như vậy dùng `thin_cover`; mọi hình khác giữ công thức cũ.
fn is_thin(half_size: vec2<f32>) -> bool {
    return thin_rects && min(half_size.x, half_size.y) < 0.5;
}

// Diện tích phần chung của hộp nửa cạnh `half_size` (âm: hộp rỗng) và pixel có tâm `p` so với tâm hộp: tích độ dài phần
// chung trên hai trục. Bỏ qua bán kính góc: hình có cạnh dưới 1 px thì bán kính dưới 0,5 px.
fn thin_cover(p: vec2<f32>, half_size: vec2<f32>) -> f32 {
    let c = clamp(min(vec2(0.5) - (abs(p) - half_size), 2.0 * half_size), vec2(0.0), vec2(1.0));
    return c.x * c.y;
}

// Phần của độ phủ `outer_cover` thuộc vùng trong viền, ở hình `is_thin`: tỉ lệ trộn nền với viền.
fn thin_inner_share(p: vec2<f32>, half_size: vec2<f32>, border_width: f32, outer_cover: f32) -> f32 {
    return min(thin_cover(p, half_size - vec2(border_width)) / max(outer_cover, 1e-12), 1.0);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let half_size = in.rect.zw * 0.5;
    let radius = in.params.x;
    let border_width = in.params.y;
    // Toạ độ so với tâm hình tính từ tâm pixel, KHÔNG nội suy từ đỉnh (như `fs_paint`, issue #131): rasterizer
    // D3D (WARP) snap đỉnh về lưới 1/256 px nên varying lệch tới 1/512 px so với tâm pixel thật. Cùng giả định
    // với `fs_paint`: `position.xy` cùng hệ toạ độ với `rect` (pass không `set_viewport`, `params.zw` là cỡ
    // đích) và là tâm pixel (không sample shading; ở MSAA fragment chạy một lần mỗi pixel, tại tâm).
    let local = in.position.xy - (in.rect.xy + half_size);
    let outer = rounded_box_distance(local, half_size, radius);
    var outer_cover = clamp(0.5 - outer, 0.0, 1.0);
    var inner_cover = clamp(0.5 - (outer + border_width), 0.0, 1.0);
    if is_thin(half_size) {
        outer_cover = thin_cover(local, half_size);
        inner_cover = thin_inner_share(local, half_size, border_width, outer_cover);
    }
    let color = mix(in.border, in.fill, inner_cover);
    // Đầu ra premultiplied tuyến tính: `a = alpha màu · độ phủ`, RGB nhân `a` (blend premultiplied,
    // `pipeline.rs`). Trên nền bất kỳ cho cùng `Cs·a + Cd·(1 − a)` như trộn alpha thẳng trước đây.
    let a = color.a * outer_cover;
    return vec4(color.rgb * a, a);
}
