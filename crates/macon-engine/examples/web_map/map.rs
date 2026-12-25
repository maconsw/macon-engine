//! Phần không phụ thuộc trình duyệt của ví dụ `web_map`: đọc JSON, khung nhìn (dịch, phóng), bấm trúng, dựng cảnh và hộp thư
//! nhận dữ liệu từ ngoài vòng lặp. `tests/web_map.rs` kiểm tệp này, không cần GPU.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

// Repo không có `serde_json` trực tiếp; `gltf` (chỉ dùng cho ví dụ và test) re-export nó. Ứng dụng thật khai `serde_json`.
use gltf::json::Value;
use gltf::json::deserialize::from_str;
use macon_engine::display_list::{DisplayList, RectPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::input::{ButtonState, PinchPhase, PointerButton, ScrollDelta};
use macon_engine::platform::PlatformEvent;
use macon_engine::scheduler::Proxy;

/// Con trỏ đi quá chừng này (dp) kể từ lúc nhấn thì là kéo, không phải bấm.
const DRAG_START: f32 = 4.0;
/// Một dòng cuộn (chuột trên Firefox và native) tính bằng chừng này dp.
const LINE: f64 = 40.0;
/// Một dp cuộn đổi `ln(tỷ lệ)` chừng này: một nấc chuột trên Chrome (100 dp) phóng khoảng 1,16 lần.
const ZOOM_PER_DP: f64 = 0.0015;
/// Tỷ lệ nhỏ nhất và lớn nhất (dp trên một mét).
const SCALES: (f64, f64) = (0.01, 200.0);
/// Lề quanh bản đồ khi đưa cả bản đồ vào khung nhìn (dp).
const MARGIN: f64 = 24.0;
/// Toạ độ và cỡ lớn nhất nhận từ trang (mét).
const MAX_COORD: f64 = 1.0e7;
/// Lô hẹp hơn chừng này (dp) thì không vẽ viền: viền sẽ che hết màu.
const BORDER_FROM: f64 = 6.0;

/// Tình trạng của lô, quyết định màu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Free,
    Held,
    Sold,
}

impl State {
    fn parse(text: &str) -> Option<Self> {
        match text {
            "free" => Some(Self::Free),
            "held" => Some(Self::Held),
            "sold" => Some(Self::Sold),
            _ => None,
        }
    }

    pub fn color(self) -> Color {
        match self {
            Self::Free => Color::rgb(0.10, 0.45, 0.20),
            Self::Held => Color::rgb(0.85, 0.45, 0.05),
            Self::Sold => Color::rgb(0.55, 0.08, 0.10),
        }
    }
}

/// Một lô hình chữ nhật; toạ độ bản đồ tính bằng mét, `y` hướng xuống.
#[derive(Debug, Clone, PartialEq)]
pub struct Lot {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub state: State,
}

impl Lot {
    fn contains(&self, (x, y): (f64, f64)) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

/// Đọc `{"lots":[{"id":"A-1","x":0,"y":0,"w":10,"h":20,"state":"free"}]}`. Một lô sai, hoặc hai
/// lô cùng mã, thì từ chối cả gói.
pub fn parse_lots(json: &str) -> Result<Vec<Lot>, String> {
    let root: Value = from_str(json).map_err(|e| format!("JSON không đọc được: {e}"))?;
    let lots = root
        .get("lots")
        .and_then(Value::as_array)
        .ok_or("thiếu mảng `lots`")?;
    let lot = |(index, value): (usize, &Value)| {
        parse_lot(value).map_err(|reason| format!("lô thứ {}: {reason}", index + 1))
    };
    let lots: Vec<Lot> = lots.iter().enumerate().map(lot).collect::<Result<_, _>>()?;
    let mut seen = HashMap::new();
    for (index, lot) in lots.iter().enumerate() {
        if let Some(first) = seen.insert(lot.id.as_str(), index) {
            let (id, here, first) = (&lot.id, index + 1, first + 1);
            return Err(format!("lô thứ {here}: mã {id:?} trùng với lô thứ {first}"));
        }
    }
    Ok(lots)
}

fn parse_lot(value: &Value) -> Result<Lot, String> {
    let text = |name: &str| {
        let text = value.get(name).and_then(Value::as_str);
        text.ok_or_else(|| format!("thiếu chuỗi `{name}`"))
    };
    let number = |name: &str| {
        let number = value.get(name).and_then(Value::as_f64);
        number
            .filter(|n| n.abs() <= MAX_COORD)
            .ok_or_else(|| format!("`{name}` không phải số trong phạm vi cho phép"))
    };
    let lot = Lot {
        id: text("id")?.to_owned(),
        x: number("x")?,
        y: number("y")?,
        w: number("w")?,
        h: number("h")?,
        state: State::parse(text("state")?).ok_or("`state` phải là free, held hoặc sold")?,
    };
    if lot.w <= 0.0 || lot.h <= 0.0 {
        return Err("`w` và `h` phải lớn hơn 0".to_owned());
    }
    Ok(lot)
}

/// Phép đổi giữa toạ độ bản đồ (mét) và toạ độ cửa sổ (dp). Giữ bằng `f64`, chỉ đổi sang `f32` khi vẽ.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// Số dp trên một mét.
    pub scale: f64,
    /// Chỗ của gốc bản đồ trong cửa sổ (dp).
    pub origin: (f64, f64),
}

impl View {
    pub fn to_map(self, at: Point) -> (f64, f64) {
        (
            (f64::from(at.x) - self.origin.0) / self.scale,
            (f64::from(at.y) - self.origin.1) / self.scale,
        )
    }

    fn pan(&mut self, dx: f64, dy: f64) {
        self.origin.0 += dx;
        self.origin.1 += dy;
    }

    /// Phóng `factor` lần, giữ yên điểm bản đồ đang nằm dưới `at`.
    fn zoom(&mut self, at: Point, factor: f64) {
        self.place(self.to_map(at), at, self.scale * factor);
    }

    /// Đặt tỷ lệ (trong giới hạn) và đưa điểm bản đồ `(x, y)` về dưới `at`.
    fn place(&mut self, (x, y): (f64, f64), at: Point, scale: f64) {
        self.scale = scale.clamp(SCALES.0, SCALES.1);
        self.origin = (
            f64::from(at.x) - x * self.scale,
            f64::from(at.y) - y * self.scale,
        );
    }

    /// Khung nhìn chứa trọn `lots`, đặt giữa cửa sổ. `None` khi không có lô nào hoặc cửa sổ chưa có diện tích.
    fn fit(lots: &[Lot], size: Size) -> Option<Self> {
        let first = lots.first()?;
        if size.width <= 0.0 || size.height <= 0.0 {
            return None;
        }
        let (mut left, mut top) = (first.x, first.y);
        let (mut right, mut bottom) = (first.x, first.y);
        for lot in lots {
            (left, top) = (left.min(lot.x), top.min(lot.y));
            (right, bottom) = (right.max(lot.x + lot.w), bottom.max(lot.y + lot.h));
        }
        let (width, height) = (f64::from(size.width), f64::from(size.height));
        let room = |length: f64| (length - 2.0 * MARGIN).max(length / 2.0);
        let scale = (room(width) / (right - left)).min(room(height) / (bottom - top));
        let scale = scale.clamp(SCALES.0, SCALES.1);
        Some(Self {
            scale,
            origin: (
                width / 2.0 - (left + right) / 2.0 * scale,
                height / 2.0 - (top + bottom) / 2.0 * scale,
            ),
        })
    }
}

/// Nút chính đang được giữ.
struct Press {
    start: Point,
    last: Point,
    dragging: bool,
}

/// Việc ứng dụng phải làm sau một sự kiện.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Nothing,
    Redraw,
    /// Người dùng bấm lô mang mã này, hoặc bấm chỗ trống (`None`). Cũng phải vẽ lại.
    Clicked(Option<String>),
}

/// Bản đồ đang hiện.
pub struct Map {
    pub lots: Vec<Lot>,
    /// Mã của lô đang chọn.
    pub selected: Option<String>,
    /// `None`: chưa có gì để đặt khung nhìn.
    pub view: Option<View>,
    size: Size,
    press: Option<Press>,
    /// Tỷ lệ và điểm bản đồ giữa hai ngón lúc bắt đầu chụm.
    pinch: Option<(f64, (f64, f64))>,
}

impl Map {
    pub fn new(size: Size) -> Self {
        Self {
            lots: Vec::new(),
            selected: None,
            view: None,
            size,
            press: None,
            pinch: None,
        }
    }

    /// Thay toàn bộ dữ liệu. Khung nhìn giữ nguyên (chỉ gói đầu tiên có lô mới đặt nó); lô đang chọn được giữ nếu mã còn.
    pub fn set_lots(&mut self, lots: Vec<Lot>) {
        self.lots = lots;
        let lots = &self.lots;
        self.selected
            .take_if(|id| !lots.iter().any(|lot| lot.id == *id));
        self.fit_once();
    }

    fn fit_once(&mut self) {
        if self.view.is_none() {
            self.view = View::fit(&self.lots, self.size);
        }
    }

    pub fn event(&mut self, event: &PlatformEvent) -> Outcome {
        match *event {
            // Đổi DPI cũng tới đây: cỡ tính bằng dp nên khung nhìn không phải đổi theo hệ số.
            PlatformEvent::Resized { size, .. } => {
                self.resize(size);
                Outcome::Redraw
            }
            PlatformEvent::PointerButton {
                button: PointerButton::Primary,
                state,
                position,
            } => match state {
                ButtonState::Pressed => {
                    self.press = Some(Press {
                        start: position,
                        last: position,
                        dragging: false,
                    });
                    Outcome::Nothing
                }
                ButtonState::Released => self.release(position),
            },
            PlatformEvent::PointerMoved { position } => self.drag(position),
            // Chạm bị huỷ, hoặc mất focus khi còn giữ nút: lần nhả sau đó (nếu có) không phải là bấm.
            PlatformEvent::PointerLeft | PlatformEvent::FocusChanged(false) => {
                self.press = None;
                Outcome::Nothing
            }
            PlatformEvent::Scroll { delta, position } => self.wheel(delta, position),
            // Engine đã huỷ lần nhấn trước khi báo chụm, nên ở đây không đụng `press`.
            PlatformEvent::Pinch {
                phase,
                center,
                scale,
                ..
            } => self.pinch(phase, center, f64::from(scale)),
            _ => Outcome::Nothing,
        }
    }

    /// Giữ điểm giữa của khung nhìn ở giữa.
    fn resize(&mut self, size: Size) {
        let old = std::mem::replace(&mut self.size, size);
        if let Some(view) = &mut self.view {
            view.pan(
                f64::from(size.width - old.width) / 2.0,
                f64::from(size.height - old.height) / 2.0,
            );
        }
        self.fit_once();
    }

    fn drag(&mut self, to: Point) -> Outcome {
        let (Some(press), Some(view)) = (&mut self.press, &mut self.view) else {
            return Outcome::Nothing;
        };
        let far = (to.x - press.start.x).hypot(to.y - press.start.y) > DRAG_START;
        press.dragging |= far;
        if !press.dragging {
            return Outcome::Nothing;
        }
        // `last` còn là `start` ở bước đầu, nên quãng dưới ngưỡng không bị mất: chỗ đã nắm luôn nằm dưới con trỏ.
        view.pan(
            f64::from(to.x - press.last.x),
            f64::from(to.y - press.last.y),
        );
        press.last = to;
        Outcome::Redraw
    }

    fn release(&mut self, at: Point) -> Outcome {
        match self.press.take() {
            Some(press) if !press.dragging => {
                self.selected = self.hit(at).map(|lot| lot.id.clone());
                Outcome::Clicked(self.selected.clone())
            }
            _ => Outcome::Nothing,
        }
    }

    /// Tính từ lúc bắt đầu chụm, nên chạm giới hạn phóng rồi kéo tiếp cũng không trôi.
    fn pinch(&mut self, phase: PinchPhase, center: Point, scale: f64) -> Outcome {
        match (phase, &mut self.view, self.pinch) {
            (PinchPhase::Started, Some(view), _) => {
                self.pinch = Some((view.scale, view.to_map(center)));
                Outcome::Nothing
            }
            (PinchPhase::Moved, Some(view), Some((start, held))) => {
                view.place(held, center, start * scale);
                Outcome::Redraw
            }
            _ => {
                self.pinch = None;
                Outcome::Nothing
            }
        }
    }

    fn wheel(&mut self, delta: ScrollDelta, at: Point) -> Outcome {
        let dp = match delta {
            ScrollDelta::Lines { y, .. } => f64::from(y) * LINE,
            ScrollDelta::Points { y, .. } => f64::from(y),
        };
        match &mut self.view {
            Some(view) if dp != 0.0 => {
                view.zoom(at, (dp * ZOOM_PER_DP).exp());
                Outcome::Redraw
            }
            _ => Outcome::Nothing,
        }
    }

    /// Lô nhìn thấy trên cùng dưới `at`, theo đúng thứ tự vẽ của [`Map::scene`]: lô đang chọn, rồi lô nằm sau trong dữ liệu.
    pub fn hit(&self, at: Point) -> Option<&Lot> {
        let at = self.view?.to_map(at);
        let under = |lot: &&Lot| lot.contains(at);
        let is_selected = |lot: &&Lot| self.selected.as_ref() == Some(&lot.id);
        let selected = self.lots.iter().find(is_selected).filter(under);
        selected.or_else(|| self.lots.iter().rev().find(under))
    }

    /// Dựng lại cảnh từ dữ liệu, bỏ các lô nằm ngoài cửa sổ. Đủ cho vài nghìn lô.
    pub fn scene(&self) -> DisplayList {
        let mut list = DisplayList::new();
        let Some(view) = self.view else { return list };
        let (width, height) = (f64::from(self.size.width), f64::from(self.size.height));
        let mut top = None;
        for lot in &self.lots {
            let (x, y) = (
                view.origin.0 + lot.x * view.scale,
                view.origin.1 + lot.y * view.scale,
            );
            let (w, h) = (lot.w * view.scale, lot.h * view.scale);
            if x >= width || y >= height || x + w <= 0.0 || y + h <= 0.0 {
                continue;
            }
            let rect = Rect::new(
                Point::new(x as f32, y as f32),
                Size::new(w as f32, h as f32),
            );
            let shape = RectPrimitive::new(rect, lot.state.color());
            if self.selected.as_ref() == Some(&lot.id) {
                top = Some(shape.bordered(3.0, Color::rgb(1.0, 0.9, 0.1)));
            } else if w.min(h) >= BORDER_FROM {
                list.push_rect(shape.bordered(1.0, Color::WHITE));
            } else {
                list.push_rect(shape);
            }
        }
        // Vẽ sau cùng để viền của lô bên cạnh không đè lên viền chọn.
        if let Some(shape) = top {
            list.push_rect(shape);
        }
        list
    }
}

/// Hộp thư giữa trang và ứng dụng. Mọi bản `clone` là cùng một hộp; gọi được trước khi vòng lặp chạy, trong lúc nó chạy, và từ
/// chính hàm mà ứng dụng gọi ra.
#[derive(Clone, Default)]
pub struct Inbox(Rc<RefCell<Mail>>);

#[derive(Default)]
struct Mail {
    lots: Option<Vec<Lot>>,
    proxy: Option<Proxy>,
}

impl Inbox {
    /// Đọc `json`, để vào hộp rồi đánh thức vòng lặp. Trả số lô. Gói chưa kịp lấy bị gói sau thay; gói hỏng không đụng tới
    /// dữ liệu đang hiện.
    pub fn send(&self, json: &str) -> Result<usize, String> {
        let lots = parse_lots(json)?;
        let count = lots.len();
        let proxy = {
            let mut mail = self.0.borrow_mut();
            mail.lots = Some(lots);
            mail.proxy.clone()
        };
        // Chưa có `proxy`: ứng dụng chưa chạy, nó tự lấy ở sự kiện đầu tiên.
        if let Some(proxy) = proxy {
            proxy.wake().map_err(|e| format!("bản đồ đã dừng ({e})"))?;
        }
        Ok(count)
    }

    /// Ứng dụng gọi ở sự kiện đầu tiên, với `ctx.proxy()`.
    pub fn connect(&self, proxy: Proxy) {
        self.0.borrow_mut().proxy = Some(proxy);
    }

    /// Gói mới nhất, nếu có.
    pub fn take(&self) -> Option<Vec<Lot>> {
        self.0.borrow_mut().lots.take()
    }
}
