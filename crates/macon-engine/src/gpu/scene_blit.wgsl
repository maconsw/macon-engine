// Chép 1:1 `R` lên đích của khung khi đích không nhận `copy_texture_to_texture` (`gpu/scene_output.rs`): một tam giác phủ cả
// đích, pipeline không trộn.

// `R`: cùng cỡ và cùng định dạng (view) với đích.
@group(0) @binding(0) var scene: texture_2d<f32>;

@vertex
fn vs_blit(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    // Đỉnh (-1, -1), (3, -1), (-1, 3).
    let x = f32((index << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(index & 2u) * 2.0 - 1.0;
    return vec4(x, y, 0.0, 1.0);
}

@fragment
fn fs_blit(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    return textureLoad(scene, vec2<i32>(position.xy), 0);
}
