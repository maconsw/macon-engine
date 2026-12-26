// Viền chỉ ở một số cạnh của mỗi tứ giác (ADR 0023 mục 8). Nối sau `quads.wgsl`; chỉ dùng cho nhóm có buffer cạnh khi lệnh vẽ có viền.

// Bit của các cạnh KHÔNG có viền (`QuadEdges::hidden_bits`).
const HIDE_TOP: u32 = 1u;
const HIDE_RIGHT: u32 = 2u;
const HIDE_BOTTOM: u32 = 4u;
const HIDE_LEFT: u32 = 8u;

// Không khe: ruột kéo dài qua cạnh không viền chừng này (px), hơn dải mờ rộng nhất cộng nửa ô pixel.
const SEAM_GROW: f32 = 2.0;

struct QuadEdgesOut {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) center: vec2<f32>,
    @location(1) @interpolate(flat) turn: vec2<f32>,
    @location(2) @interpolate(flat) extent: vec2<f32>,
    @location(3) @interpolate(flat) color: vec4<f32>,
    @location(4) @interpolate(flat) fade: vec2<f32>,
    @location(5) @interpolate(flat) edge: vec4<f32>,
    @location(6) @interpolate(flat) core: vec4<f32>,  // ruột trong viền: tâm so với tâm hình, rồi nửa cỡ; nửa cỡ 0: không có
    @location(7) @interpolate(flat) hidden: u32,
};

// Hai cạnh có bit `x_bit` và `y_bit` có viền không.
fn bordered(hidden: u32, x_bit: u32, y_bit: u32) -> vec2<bool> {
    return (vec2(hidden) & vec2(x_bit, y_bit)) == vec2(0u);
}

@vertex
fn vs_quads_edges(
    @builtin(vertex_index) index: u32,
    inst: QuadInstance,
    @location(4) hidden: u32,
) -> QuadEdgesOut {
    let quad = placed(index, inst);
    let width = vec2(camera.outline_width);
    let low = bordered(hidden, HIDE_LEFT, HIDE_TOP);
    let high = bordered(hidden, HIDE_RIGHT, HIDE_BOTTOM);
    // Cả hai cạnh có viền thì phép tính là `extent - width`, đúng từng bit như `fs_quads`.
    let solid = quad.extent - 0.5 * (select(vec2(0.0), width, low) + select(vec2(0.0), width, high));
    let open = vec2(select(0.0, -SEAM_GROW, quad.fade.x > 0.0));
    let from_low = select(open, width, low);
    let from_high = select(open, width, high);
    var core = vec4(0.5 * (from_low - from_high), quad.extent - 0.5 * (from_low + from_high));
    // Viền phủ hết hình thì phần kéo dài cũng không phải ruột.
    if any(solid <= vec2(0.0)) {
        core = vec4(0.0);
    }
    var out: QuadEdgesOut;
    out.position = quad.position;
    out.center = quad.center;
    out.turn = quad.turn;
    out.extent = quad.extent;
    out.color = quad.color;
    out.fade = quad.fade;
    out.edge = quad.edge;
    out.core = core;
    out.hidden = hidden;
    return out;
}

@fragment
fn fs_quads_edges(in: QuadEdgesOut) -> @location(0) vec4<f32> {
    let quad = QuadOut(in.position, in.center, in.turn, in.extent, in.color, in.fade, in.edge);
    let from_center = in.position.xy - in.center;
    let place = turned(from_center, vec2(in.turn.x, -in.turn.y));
    let local = abs(place);
    let reach = pixel_reach(in.turn);
    let core = in.core.zw;
    let from_core = abs(place - in.core.xy);
    if all(from_core + reach <= core) && all(local + reach <= in.extent) {
        return in.color;
    }
    let cover = shape_cover(quad, from_center, local, reach);
    var inside = 0.0;
    if all(core > vec2(0.0)) && all(from_core - reach < core) {
        let area = quad_area(from_center - turned(in.core.xy, in.turn), in.turn, core);
        if in.fade.x > 0.0 {
            // Dải mờ ngoài cạnh có viền toàn là viền. Dải mờ ngoài cạnh không viền chia như ngay trong mép: nhân vào cả hai phần.
            let along = seam_cover(local, in.extent, in.fade);
            let low = bordered(in.hidden, HIDE_LEFT, HIDE_TOP);
            let high = bordered(in.hidden, HIDE_RIGHT, HIDE_BOTTOM);
            let near = select(low, high, place > vec2(0.0));
            let edged = select(vec2(1.0), along, near);
            let open = select(along, vec2(1.0), near);
            inside = min(area, edged.x * edged.y) * (open.x * open.y);
        } else {
            inside = min(area, cover);
        }
    }
    return in.color * inside + in.edge * (cover - inside);
}
