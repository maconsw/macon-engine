// Nhóm tứ giác giữ trên GPU, vẽ qua camera 2D (ADR 0023, `gpu/quads.rs`). Kết quả ở pixel vật lý.

struct QuadCamera {
    // Tâm camera so với gốc nhóm (đơn vị bản đồ), tách hai phần để trừ không mất chính xác.
    center_high: vec2<f32>,
    center_low: vec2<f32>,
    turn: vec2<f32>,    // cos, sin của góc camera
    screen: vec2<f32>,  // tâm camera trên đích (px)
    size: vec2<f32>,    // cỡ đích (px)
    scale: f32,         // px mỗi đơn vị bản đồ
    seamless: f32,      // 1: hình đục chung cạnh không lộ nền
    outline: vec4<f32>, // màu viền: sRGB, alpha thẳng
    outline_width: f32, // px; 0: không viền
    min_extent: f32,    // nửa cỡ nhỏ nhất của mỗi cạnh (px); 0: tắt
    alpha: f32,         // nhân vào alpha mọi hình (nội dung lớp vẽ thẳng vào cha); 1 ở mọi chỗ khác
};

@group(0) @binding(0) var<uniform> camera: QuadCamera;

struct QuadInstance {
    @location(0) center: vec2<f32>,  // so với gốc nhóm
    @location(1) extent: vec2<f32>,    // nửa cỡ
    @location(2) turn: vec2<f32>,    // cos, sin của góc tứ giác
    @location(3) color: vec4<f32>,   // sRGB, alpha thẳng
};

// Không có varying nội suy: fragment tính toạ độ cục bộ từ `position`, như `image.wgsl`.
struct QuadOut {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) center: vec2<f32>,
    @location(1) @interpolate(flat) turn: vec2<f32>,
    @location(2) @interpolate(flat) extent: vec2<f32>,
    @location(3) @interpolate(flat) color: vec4<f32>,  // tuyến tính, đã nhân alpha
    @location(4) @interpolate(flat) fade: vec2<f32>,   // bề rộng dải mờ ngoài mỗi cạnh (px); 0: độ phủ là diện tích
    @location(5) @interpolate(flat) edge: vec4<f32>,   // màu dải viền, cùng dạng với `color`
};

const CORNERS = array<vec2<f32>, 6>(
    vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(-1.0, 1.0),
    vec2(-1.0, 1.0), vec2(1.0, -1.0), vec2(1.0, 1.0),
);

// Phần nới thêm vì GPU làm tròn vị trí đỉnh.
const SNAP: f32 = 0.0625;

// Phần nới của hình, tính bằng `pixel_reach`. Pass 1 mẫu chỉ hỏi tâm pixel: 1 là vừa đủ cho mọi pixel chạm hình. Pass 4 mẫu
// bỏ mẫu nằm ngoài tam giác nên phải phủ TRỌN mọi pixel đó: 2. `create_quad_group_pipeline` đặt theo số mẫu.
override margin_reaches: f32 = 2.0;

// Chế độ không khe: tâm pixel lệch ra ngoài cạnh tới mức này (px) vẫn tính là ở trong. Bù làm tròn `f32` của hai hình chung cạnh.
const SLACK: f32 = 0.0625;

// `v` quay theo góc có (cos, sin) = `turn`.
fn turned(v: vec2<f32>, turn: vec2<f32>) -> vec2<f32> {
    return vec2(v.x * turn.x - v.y * turn.y, v.x * turn.y + v.y * turn.x);
}

// Nửa bề rộng của ô 1 px khi chiếu lên một trục của tứ giác có (cos, sin) = `turn`: 0,5 tới 0,71.
fn pixel_reach(turn: vec2<f32>) -> f32 {
    return 0.5 * (abs(turn.x) + abs(turn.y));
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3(2.4)), c / 12.92, c <= vec3(0.04045));
}

@vertex
fn vs_quads(@builtin(vertex_index) index: u32, inst: QuadInstance) -> QuadOut {
    return placed(index, inst);
}

// Góc thứ `index` của `inst` trên đích, và mọi thứ fragment cần.
fn placed(index: u32, inst: QuadInstance) -> QuadOut {
    let offset = (inst.center - camera.center_high) - camera.center_low;
    let center = camera.screen + turned(offset, camera.turn) * camera.scale;
    let turn = turned(inst.turn, camera.turn);
    let alpha = inst.color.a * camera.alpha;
    var extent = inst.extent * camera.scale;
    // Hình cỡ 0 phải ẩn.
    if all(inst.extent > vec2(0.0)) {
        extent = max(extent, vec2(camera.min_extent));
    }
    var fade = vec2(0.0);
    var margin = vec2(margin_reaches * pixel_reach(turn) + SNAP);
    // Hình bán trong suốt sẽ đậm lên ở chỗ hai dải chồng nhau, hình cỡ 0 phải ẩn: cả hai giữ diện tích chính xác.
    if camera.seamless > 0.0 && alpha >= 1.0 && all(extent > vec2(0.0)) {
        // Cạnh từ 2 px: dải 0,5 px, mép ngoài to thêm ít nhất. Cạnh tới 1 px: dải 1 px, để dịch camera không nhấp nháy.
        fade = 1.0 - 0.5 * clamp(2.0 * extent - 1.0, vec2(0.0), vec2(1.0));
        // Phủ mọi tâm pixel có màu; ở 4 mẫu thì phủ trọn các pixel đó.
        margin = (margin_reaches - 1.0) * pixel_reach(turn) + fade + SLACK + SNAP;
    }
    let pos = center + turned(CORNERS[index] * (extent + margin), turn);
    var out: QuadOut;
    out.position = vec4(pos.x / camera.size.x * 2.0 - 1.0, 1.0 - pos.y / camera.size.y * 2.0, 0.0, 1.0);
    out.center = center;
    out.turn = turn;
    out.extent = extent;
    out.color = vec4(to_linear(inst.color.rgb) * alpha, alpha);
    out.fade = fade;
    // Viền phủ lên màu hình, alpha của hình giữ nguyên.
    let ink = to_linear(camera.outline.rgb) * alpha;
    out.edge = vec4(mix(out.color.rgb, ink, camera.outline.a), alpha);
    return out;
}

// Tích phân của `clamp(y + 0.5, 0, 1)` từ `y0` tới `y1`. Hai hiệu tính riêng để không mất chính xác khi `y` lớn.
fn ramp_between(y0: f32, y1: f32) -> f32 {
    let c0 = clamp(y0 + 0.5, 0.0, 1.0);
    let c1 = clamp(y1 + 0.5, 0.0, 1.0);
    return 0.5 * (c1 - c0) * (c1 + c0) + (max(y1 - 0.5, 0.0) - max(y0 - 0.5, 0.0));
}

// Diện tích có dấu, trong ô 1 px quanh gốc, của phần nằm giữa cạnh `a`→`b` và đáy ô.
fn edge_area(a: vec2<f32>, b: vec2<f32>) -> f32 {
    let x0 = clamp(a.x, -0.5, 0.5);
    let x1 = clamp(b.x, -0.5, 0.5);
    if x0 == x1 {
        return 0.0;
    }
    let slope = (b.y - a.y) / (b.x - a.x);
    let y0 = a.y + (x0 - a.x) * slope;
    let y1 = a.y + (x1 - a.x) * slope;
    let rise = y1 - y0;
    var height = clamp(0.5 * (y0 + y1) + 0.5, 0.0, 1.0);
    if abs(rise) > 1e-3 {
        height = clamp(ramp_between(y0, y1) / rise, 0.0, 1.0);
    }
    return (x1 - x0) * height;
}

// Đúng diện tích tứ giác nửa cỡ `extent` trong ô 1 px có tâm ở `from_center` so với tâm hình.
fn quad_area(from_center: vec2<f32>, turn: vec2<f32>, extent: vec2<f32>) -> f32 {
    let u = turned(vec2(extent.x, 0.0), turn);
    let v = turned(vec2(0.0, extent.y), turn);
    let a = -from_center - u - v;
    let b = -from_center + u - v;
    let c = -from_center + u + v;
    let d = -from_center - u + v;
    let area = edge_area(a, b) + edge_area(b, c) + edge_area(c, d) + edge_area(d, a);
    return clamp(abs(area), 0.0, 1.0);
}

@fragment
fn fs_quads(in: QuadOut) -> @location(0) vec4<f32> {
    let from_center = in.position.xy - in.center;
    let local = abs(turned(from_center, vec2(in.turn.x, -in.turn.y)));
    let reach = pixel_reach(in.turn);
    // Phần ruột trong viền; không viền thì là cả hình.
    let core = in.extent - camera.outline_width;
    // Đa số pixel của hình lớn nằm trọn bên trong.
    if all(local + reach <= core) {
        return in.color;
    }
    let cover = shape_cover(in, from_center, local, reach);
    if camera.outline_width <= 0.0 {
        return in.color * cover;
    }
    var inside = 0.0;
    if all(core > vec2(0.0)) && all(local - reach < core) {
        inside = min(quad_area(from_center, in.turn, core), cover);
    }
    return in.color * inside + in.edge * (cover - inside);
}

// Độ phủ không khe theo từng trục: 1 tới cạnh, rồi giảm thẳng về 0 trong dải `fade`.
fn seam_cover(local: vec2<f32>, extent: vec2<f32>, fade: vec2<f32>) -> vec2<f32> {
    let past = max(local - extent - SLACK, vec2(0.0)) / fade;
    return 1.0 - min(past, vec2(1.0));
}

// Độ phủ của cả hình, gồm viền.
fn shape_cover(in: QuadOut, from_center: vec2<f32>, local: vec2<f32>, reach: f32) -> f32 {
    if all(local + reach <= in.extent) {
        return 1.0;
    }
    // Không khe: độ phủ là 1 khi tâm pixel nằm trong hình. Trong vùng lát kín, tâm pixel nào cũng thuộc một hình, nên hình đó
    // che hết nền.
    if in.fade.x > 0.0 {
        let cover = seam_cover(local, in.extent, in.fade);
        return cover.x * cover.y;
    }
    if any(local - reach >= in.extent) {
        return 0.0;
    }
    // Độ phủ là đúng diện tích tứ giác trong ô pixel: cộng qua mọi pixel luôn ra diện tích của hình, nên hình nhỏ hay mảnh hơn
    // 1 px không nhấp nháy khi dịch, ở mọi góc xoay.
    return quad_area(from_center, in.turn, in.extent);
}
