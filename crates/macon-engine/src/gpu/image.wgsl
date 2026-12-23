// Quad ảnh của ứng dụng (WP-IMG, `gpu/image.rs`). Mọi giá trị ở pixel vật lý hoặc texel; quad đã cắt theo clip trên CPU.

struct ImageInstance {
    @location(0) quad: vec4<f32>,    // x0, y0, x1, y1 của quad đã cắt (px)
    @location(1) texel: vec4<f32>,   // texel ở góc quad (x, y), bước mỗi pixel (x, y)
    @location(2) bounds: vec4<f32>,  // mép kẹp dưới (x, y), mép kẹp trên (x, y)
    @location(3) params: vec4<f32>,  // opacity, rộng đích, cao đích, 1 nếu `Nearest`
};

// Không có varying nội suy: fragment chỉ đọc `position` (tâm pixel) và các trường `flat`, xem `fs_image`.
struct ImageOut {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) origin: vec2<f32>,
    @location(1) @interpolate(flat) texel: vec4<f32>,
    @location(2) @interpolate(flat) bounds: vec4<f32>,
    @location(3) @interpolate(flat) params: vec2<f32>,  // opacity, 1 nếu `Nearest`
};

const CORNERS = array<vec2<f32>, 6>(
    vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0),
    vec2(0.0, 1.0), vec2(1.0, 0.0), vec2(1.0, 1.0),
);

// Độ dời của `Nearest` (texel): ca hoà luôn chọn texel bên phải, bên dưới. Đúng 1/256; `gpu/image/tests.rs` kiểm.
const NEAREST_BIAS: f32 = 0.00390625;

@group(0) @binding(0) var content: texture_2d<f32>;
@group(1) @binding(0) var content_sampler: sampler;

@vertex
fn vs_image(@builtin(vertex_index) index: u32, inst: ImageInstance) -> ImageOut {
    let pos = select(inst.quad.xy, inst.quad.zw, CORNERS[index] > vec2(0.5));
    let size = inst.params.yz;
    let ndc = vec2(pos.x / size.x * 2.0 - 1.0, 1.0 - pos.y / size.y * 2.0);
    var out: ImageOut;
    out.position = vec4(ndc, 0.0, 1.0);
    out.origin = inst.quad.xy;
    out.texel = inst.texel;
    out.bounds = inst.bounds;
    out.params = inst.params.xw;
    return out;
}

@fragment
fn fs_image(in: ImageOut) -> @location(0) vec4<f32> {
    // Toạ độ texel tính từ tâm pixel, KHÔNG nội suy từ đỉnh (D3D dời đỉnh về lưới 1/256 px, `changes/RECT-LOCAL-131.md`).
    var t = in.texel.xy + (in.position.xy - in.origin) * in.texel.zw;
    if in.params.y > 0.5 {
        t = floor(t + NEAREST_BIAS) + 0.5;
    }
    // Kẹp nửa texel: bộ lọc không đọc texel ngoài vùng nguồn.
    t = clamp(t, in.bounds.xy, in.bounds.zw);
    let uv = t / vec2<f32>(textureDimensions(content));
    // Texel đã premultiplied (tuyến tính sau khi lấy mẫu): opacity nhân cả RGBA, không nhân alpha lần nữa.
    return textureSampleLevel(content, content_sampler, uv, 0.0) * in.params.x;
}
