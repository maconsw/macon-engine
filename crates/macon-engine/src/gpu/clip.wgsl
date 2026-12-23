
// Mặt nạ của clip bo góc (WP-CLIP). Ghép SAU mã nguồn của một pipeline (`gpu/clip/pipelines.rs`, `clipped_source`): entry
// fragment của pipeline đó đã đổi thành hàm thường `clip_content`, tham số của nó mang tên `ClipInput`. Mọi giá trị ở
// pixel vật lý.

struct ClipShapes {
    rects: array<vec4<f32>, 4>,  // x, y, w, h
    radii: vec4<f32>,
    count: vec4<u32>,            // số hình, 0, 0, 0
};

@group(2) @binding(0) var<uniform> clip_shapes: ClipShapes;

// Đúng phép tính của `rounded_box_distance` trong `rect.wgsl` (test so thân hai hàm); tên riêng vì hai tệp có thể cùng module.
fn clip_box_distance(p: vec2<f32>, half_size: vec2<f32>, radius: f32) -> f32 {
    let q = abs(p) - half_size + vec2(radius);
    return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - radius;
}

// Độ phủ NHỎ NHẤT của các hình tại tâm pixel `p`: hai clip chung cạnh không làm mép mỏng đi như khi nhân.
fn rounded_clip_mask(p: vec2<f32>) -> f32 {
    var mask = 1.0;
    for (var i = 0u; i < min(clip_shapes.count.x, 4u); i++) {
        let rect = clip_shapes.rects[i];
        let half_size = rect.zw * 0.5;
        // Cùng thứ tự phép tính với `fs_main` của `rect.wgsl`.
        let local = p - (rect.xy + half_size);
        let d = clip_box_distance(local, half_size, clip_shapes.radii[i]);
        mask = min(mask, clamp(0.5 - d, 0.0, 1.0));
    }
    return mask;
}

@fragment
fn fs_clipped(in: ClipInput) -> @location(0) vec4<f32> {
    // Đầu ra premultiplied: nhân cả RGBA.
    return clip_content(in) * rounded_clip_mask(in.position.xy);
}
