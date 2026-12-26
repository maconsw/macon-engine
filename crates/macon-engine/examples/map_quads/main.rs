//! Bản đồ 100.000 lô đất xoay (`graphics::quads`), chạy được cả trong trình duyệt (WebGPU, `wasm32`) lẫn trong cửa sổ native.
//!
//! Kéo để dịch, lăn chuột hoặc chụm hai ngón để phóng, nhấn phải để xoay bản đồ, nhấn trái một lô để tô vàng. Chỉ phần đổi được
//! tải lên GPU: dịch và phóng không ghi lại lô nào.
//!
//! Phố giữa các khu không mảnh hơn 3 dp (`with_min_size`) nên vẫn thấy khi thu nhỏ. Lô có viền sẫm theo màu của nó
//! (`with_outline`) khi phóng đủ lớn. Nhà ghép từ ba lô liền nhau chỉ có viền ở mép ngoài (`set_quad_edges`).
//!
//! Native: `cargo run -p macon-engine --release --example map_quads`. Web: như `web_canvas` (`changes/WP-WEB.md` mục 4), thay
//! tên ví dụ bằng `map_quads`; trang là `index.html` cạnh tệp này.

use macon_engine::display_list::{DisplayList, RectPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::graphics::quads::{
    Camera2d, Quad, QuadEdges, QuadGroupHandle, QuadGroupPrimitive,
};
use macon_engine::input::{ButtonState, PinchPhase, PointerButton, ScrollDelta};
use macon_engine::platform::{App, Context, PlatformEvent, WindowConfig};

const SIZE: Size = Size::new(960.0, 600.0);
const COLUMNS: usize = 400;
const ROWS: usize = 250;
/// Bước lưới và cỡ lô (mét).
const STEP: [f64; 2] = [12.0, 24.0];
const LOT: [f32; 2] = [10.0, 20.0];
/// Góc phần tư tây bắc của bản đồ: toạ độ lớn như hệ toạ độ quốc gia.
const ORIGIN: [f64; 2] = [602_000.0, 1_192_000.0];
/// Phố giữa hai khu: chỗ chừa ra và bề rộng mặt đường (mét), rồi bề rộng nhỏ nhất trên màn (dp).
const STREET_GAP: f64 = 30.0;
const STREET: f32 = 8.0;
const STREET_MIN: f32 = 3.0;
/// Từ mức phóng này (dp mỗi mét) lô có viền.
const OUTLINE_FROM: f64 = 1.0;
/// Kéo quá số dp này thì không còn là nhấn.
const CLICK_SLOP: f32 = 4.0;

struct Map {
    lots: Vec<Quad>,
    group: Option<QuadGroupHandle>,
    streets: Option<QuadGroupHandle>,
    camera: Camera2d,
    size: Size,
    pointer: Point,
    /// Chỗ nhấn nút trái, và đã kéo đi chưa.
    pressed: Option<(Point, bool)>,
    /// Mức phóng và điểm bản đồ giữa hai ngón lúc bắt đầu chụm.
    pinch: Option<(f64, [f64; 2])>,
}

/// Chỗ của lô `i` trong một nhà ba lô: 0 trái, 1 giữa, 2 phải. `None`: lô đứng riêng.
fn place_in_house(i: usize) -> Option<usize> {
    let (column, row) = (i % COLUMNS % 20, i / COLUMNS);
    (row % 4 == 1 && (4..7).contains(&column)).then(|| column - 4)
}

/// Lô thứ `i`: mỗi khu phố 20 × 10 lô nghiêng một góc riêng. Ba lô của một nhà chung cạnh và cùng màu.
fn lot(i: usize) -> Quad {
    let Some(place) = place_in_house(i) else {
        return single_lot(i);
    };
    let mut quad = single_lot(i + 1 - place);
    let (sin, cos) = f64::from(quad.rotation).sin_cos();
    let along = (place as f64 - 1.0) * STEP[0];
    quad.center[0] += along * cos;
    quad.center[1] += along * sin;
    quad.size[0] = STEP[0] as f32;
    quad
}

/// Cạnh có viền của lô `i`: hai lô của một nhà gặp nhau thì không.
fn outlined_edges(i: usize) -> QuadEdges {
    match place_in_house(i) {
        None => QuadEdges::ALL,
        Some(0) => QuadEdges::ALL.without(QuadEdges::RIGHT),
        Some(1) => QuadEdges::TOP | QuadEdges::BOTTOM,
        Some(_) => QuadEdges::ALL.without(QuadEdges::LEFT),
    }
}

/// Lô `i` đứng riêng, có lối đi quanh nó.
fn single_lot(i: usize) -> Quad {
    let (column, row) = (i % COLUMNS, i / COLUMNS);
    let block = column / 20 + row / 10 * 7;
    let angle = (block % 9) as f32 * 0.04 - 0.16;
    let green = 0.45 + (i * 7 % 10) as f32 * 0.03;
    Quad::new(
        [
            ORIGIN[0] + column as f64 * STEP[0] + (column / 20) as f64 * STREET_GAP,
            ORIGIN[1] + row as f64 * STEP[1] + (row / 10) as f64 * STREET_GAP,
        ],
        LOT,
        Color::rgb(0.25 + (block % 5) as f32 * 0.08, green, 0.4),
    )
    .with_rotation(angle)
}

/// Cỡ cả bản đồ (mét), từ tâm lô đầu tới hết khoảng chừa sau khu cuối.
fn extent() -> [f64; 2] {
    [
        COLUMNS as f64 * STEP[0] + (COLUMNS / 20) as f64 * STREET_GAP,
        ROWS as f64 * STEP[1] + (ROWS / 10) as f64 * STREET_GAP,
    ]
}

/// Mỗi khoảng chừa giữa hai khu một phố thẳng, chạy hết bản đồ.
fn streets() -> Vec<Quad> {
    let size = extent();
    let color = Color::rgb(0.55, 0.55, 0.58);
    let along = |axis: usize, lots: usize, count: usize| {
        (1..count).map(move |i| {
            let block = lots as f64 * STEP[axis] + STREET_GAP;
            let mut center = [ORIGIN[0] + size[0] / 2.0, ORIGIN[1] + size[1] / 2.0];
            center[axis] = ORIGIN[axis] + i as f64 * block - (STEP[axis] + STREET_GAP) / 2.0;
            let mut sides = size.map(|v| v as f32);
            sides[axis] = STREET;
            Quad::new(center, sides, color)
        })
    };
    along(0, 20, COLUMNS / 20)
        .chain(along(1, 10, ROWS / 10))
        .collect()
}

impl Map {
    fn new() -> Self {
        let size = extent();
        let middle = [0, 1].map(|axis| ORIGIN[axis] + size[axis] / 2.0);
        Self {
            lots: (0..COLUMNS * ROWS).map(lot).collect(),
            group: None,
            streets: None,
            camera: Camera2d::new(middle, 0.15),
            size: SIZE,
            pointer: Point::new(0.0, 0.0),
            pressed: None,
            pinch: None,
        }
    }

    fn view(&self) -> Rect {
        Rect::new(Point::new(0.0, 0.0), self.size)
    }

    /// Dời tâm để điểm bản đồ `anchor` nằm dưới con trỏ.
    fn keep_under_pointer(&mut self, anchor: [f64; 2]) {
        let now = self.camera.to_map(self.view(), self.pointer);
        self.camera.center[0] += anchor[0] - now[0];
        self.camera.center[1] += anchor[1] - now[1];
    }

    /// Lô nằm dưới con trỏ, lô vẽ sau trước. Nhóm lô không đặt cỡ nhỏ nhất nên so với cỡ thật; nếu đặt thì mỗi cạnh là
    /// `max(cạnh, min_size / zoom)`.
    fn lot_under_pointer(&self) -> Option<usize> {
        let at = self.camera.to_map(self.view(), self.pointer);
        self.lots.iter().rposition(|lot| {
            let (sin, cos) = f64::from(lot.rotation).sin_cos();
            let (x, y) = (at[0] - lot.center[0], at[1] - lot.center[1]);
            (x * cos + y * sin).abs() <= f64::from(lot.size[0]) / 2.0
                && (y * cos - x * sin).abs() <= f64::from(lot.size[1]) / 2.0
        })
    }

    fn paint_lot(&mut self, ctx: &mut Context) {
        let (Some(i), Some(group)) = (self.lot_under_pointer(), self.group) else {
            return;
        };
        self.lots[i].color = Color::rgb(1.0, 0.85, 0.1);
        if let Err(e) = ctx.set_quad_colors(group, i, &[self.lots[i].color]) {
            eprintln!("map_quads: {e}");
        }
    }

    fn create_lots(&self, ctx: &mut Context) -> Result<QuadGroupHandle, macon_engine::Error> {
        let group = ctx.create_quads(&self.lots)?;
        let edges: Vec<QuadEdges> = (0..self.lots.len()).map(outlined_edges).collect();
        // Thiếu cạnh thì bản đồ vẫn dùng được, chỉ có vạch trong nhà.
        if let Err(e) = ctx.set_quad_edges(group, 0, &edges) {
            eprintln!("map_quads: {e}");
        }
        Ok(group)
    }

    fn scene(&self) -> DisplayList {
        let mut list = DisplayList::new();
        if let Some(group) = self.group {
            let mut lots = QuadGroupPrimitive::new(group, self.view(), self.camera);
            if self.camera.zoom >= OUTLINE_FROM {
                // `with_seamless`: chỗ hai lô của một nhà gặp nhau không lộ nền.
                lots = lots
                    .with_seamless(true)
                    .with_outline(1.0, Color::new(0.0, 0.0, 0.0, 0.5));
            }
            list.push_quads(lots);
        }
        if let Some(streets) = self.streets {
            let streets = QuadGroupPrimitive::new(streets, self.view(), self.camera);
            list.push_quads(streets.with_min_size(STREET_MIN));
        }
        // Hình thường vẽ đè lên bản đồ: thước dài 100 m.
        let length = (100.0 * self.camera.zoom) as f32;
        let corner = Point::new(16.0, self.size.height - 24.0);
        list.push_rect(RectPrimitive::new(
            Rect::new(corner, Size::new(length, 8.0)),
            Color::rgb(0.1, 0.1, 0.15),
        ));
        list
    }
}

impl App for Map {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::CloseRequested => ctx.exit(),
            PlatformEvent::Resized { size, .. } => self.size = size,
            // GPU mới không có nhóm cũ: tạo lại ở khung kế tiếp.
            PlatformEvent::GpuRestored => (self.group, self.streets) = (None, None),
            PlatformEvent::PointerMoved { position } => {
                let anchor = self.camera.to_map(self.view(), self.pointer);
                self.pointer = position;
                let Some((start, dragged)) = &mut self.pressed else {
                    return;
                };
                let (dx, dy) = (position.x - start.x, position.y - start.y);
                *dragged |= dx.hypot(dy) > CLICK_SLOP;
                self.keep_under_pointer(anchor);
            }
            PlatformEvent::PointerButton {
                button,
                state,
                position,
            } => {
                self.pointer = position;
                match (button, state) {
                    (PointerButton::Primary, ButtonState::Pressed) => {
                        self.pressed = Some((position, false));
                        return;
                    }
                    (PointerButton::Primary, ButtonState::Released) => {
                        if self.pressed.take().is_some_and(|(_, dragged)| !dragged) {
                            self.paint_lot(ctx);
                        }
                    }
                    (PointerButton::Secondary, ButtonState::Pressed) => self.camera.rotation += 0.2,
                    _ => return,
                }
            }
            PlatformEvent::Scroll { delta, position } => {
                self.pointer = position;
                let lines = match delta {
                    ScrollDelta::Lines { y, .. } => y,
                    ScrollDelta::Points { y, .. } => y / 40.0,
                };
                let anchor = self.camera.to_map(self.view(), self.pointer);
                let zoom = self.camera.zoom * 1.2_f64.powf(f64::from(lines));
                self.camera.zoom = zoom.clamp(0.02, 200.0);
                self.keep_under_pointer(anchor);
            }
            // Chạm bị huỷ, vd. khi ngón thứ hai chạm: lần nhả theo sau không phải là nhấn.
            PlatformEvent::PointerLeft => {
                self.pressed = None;
                return;
            }
            PlatformEvent::Pinch {
                phase,
                center,
                scale,
                ..
            } => match (phase, self.pinch) {
                (PinchPhase::Started, _) => {
                    let held = self.camera.to_map(self.view(), center);
                    self.pinch = Some((self.camera.zoom, held));
                    return;
                }
                (PinchPhase::Moved, Some((zoom, held))) => {
                    self.camera.zoom = (zoom * f64::from(scale)).clamp(0.02, 200.0);
                    self.pointer = center;
                    self.keep_under_pointer(held);
                }
                _ => {
                    self.pinch = None;
                    return;
                }
            },
            PlatformEvent::RedrawRequested => {
                if self.group.is_none() {
                    match self.create_lots(ctx) {
                        Ok(group) => self.group = Some(group),
                        Err(e) => eprintln!("map_quads: {e}"),
                    }
                }
                if self.streets.is_none() {
                    match ctx.create_quads(&streets()) {
                        Ok(group) => self.streets = Some(group),
                        Err(e) => eprintln!("map_quads: {e}"),
                    }
                }
                ctx.clear(Color::rgb(0.93, 0.92, 0.88));
                ctx.draw(self.scene());
                return;
            }
            _ => return,
        }
        ctx.request_redraw();
    }
}

fn main() -> Result<(), macon_engine::Error> {
    let config = WindowConfig::new("Macon map_quads", SIZE).with_pinch(true);
    #[cfg(target_arch = "wasm32")]
    return macon_engine::platform::run_on_canvas("macon", config, Map::new());
    #[cfg(not(target_arch = "wasm32"))]
    macon_engine::platform::run(config, Map::new())
}
