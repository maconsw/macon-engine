// Path 2D (WP-PATH b3). Ghép SAU `rect.wgsl` và `paint_rect.wgsl` trong cùng module (`pipeline.rs`): dùng lại
// `paint_words` (buffer paint của lớp, cùng layout bind group với pipeline gradient) và `paint_f32`.
//
// Đỉnh 12 B (`gpu/path.rs`, `write_mesh`): NDC `vec2<f32>` (tính bằng f64 trên CPU, y đã lật, đã cộng `offset`) và từ đầu
// bản ghi path trong buffer paint. Bản ghi 8 từ: màu Linear RGB premultiplied (4 số thực), rồi
// `[header_word, stop_count, flags, kind]`. `kind = 0`: màu đặc. `kind = 1`: gradient đã ghi trong cùng buffer (header ở
// `header_word`, header đã dịch theo `offset` của path trên CPU), màu lấy bằng `gradient_color` của `paint_rect.wgsl` tại
// tâm pixel (`position.xy`, không sample shading), như hình chữ nhật tô gradient.

const PATH_RECORD_GRADIENT: u32 = 1u;

struct PathVertex {
    @location(0) ndc: vec2<f32>,
    @location(1) record: u32,
};

// Không có varying nội suy: mọi đỉnh của một tam giác cùng bản ghi.
struct PathOut {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) record: u32,
};

@vertex
fn vs_path(vertex: PathVertex) -> PathOut {
    var out: PathOut;
    out.position = vec4(vertex.ndc, 0.0, 1.0);
    out.record = vertex.record;
    return out;
}

@fragment
fn fs_path(in: PathOut) -> @location(0) vec4<f32> {
    let r = in.record;
    if paint_words[r + 7u] == PATH_RECORD_GRADIENT {
        let paint = vec4(paint_words[r + 4u], paint_words[r + 5u], paint_words[r + 6u], 0u);
        return gradient_color(in.position.xy, paint);
    }
    return vec4(paint_f32(r), paint_f32(r + 1u), paint_f32(r + 2u), paint_f32(r + 3u));
}
