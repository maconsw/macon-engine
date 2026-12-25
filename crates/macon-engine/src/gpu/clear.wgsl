// Xoá một vùng của đích về màu xoá (đường P, `gpu/partial.rs`): quad phủ cả đích, scissor chọn vùng, pipeline không trộn.

const CORNERS = array<vec2<f32>, 6>(
    vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(-1.0, 1.0),
    vec2(-1.0, 1.0), vec2(1.0, -1.0), vec2(1.0, 1.0),
);

// Texture 1 × 1 cùng định dạng với đích, đã qua `LoadOp::Clear` với màu xoá của khung.
@group(0) @binding(0) var cleared: texture_2d<f32>;

@vertex
fn vs_clear(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    return vec4(CORNERS[index], 0.0, 1.0);
}

@fragment
fn fs_clear() -> @location(0) vec4<f32> {
    return textureLoad(cleared, vec2(0), 0);
}
