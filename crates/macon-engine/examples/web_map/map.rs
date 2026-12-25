//! Phần không phụ thuộc trình duyệt của ví dụ `web_map`: đọc JSON, khung nhìn (dịch, phóng), bấm trúng, dựng cảnh và nhãn, và hộp
//! thư nhận dữ liệu từ ngoài vòng lặp. `tests/web_map.rs` kiểm tệp này, không cần GPU.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

// Repo không có `serde_json` trực tiếp; `gltf` (chỉ dùng cho ví dụ và test) re-export nó. Ứng dụng thật khai `serde_json`.
use gltf::json::Value;
use gltf::json::deserialize::from_str;
use macon_engine::display_list::{DisplayList, RectPrimitive, TextPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::input::{ButtonState, PinchPhase, PointerButton, ScrollDelta};
use macon_engine::platform::PlatformEvent;
use macon_engine::scheduler::Proxy;
use macon_engine::text::TextStyle;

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
/// Các bậc cỡ chữ của nhãn (dp). Mỗi cỡ là một bộ glyph riêng trong bộ nhớ glyph của engine: phóng liên tục mà cỡ chữ đổi liên tục
/// thì bộ nhớ đó đầy và có khung thiếu chữ.
pub const LABEL_SIZES: [f32; 7] = [12.0, 14.0, 16.0, 20.0, 24.0, 32.0, 48.0];
const LABEL_COLOR: Color = Color::rgb(0.02, 0.02, 0.05);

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

/// Một nhãn; `x`, `y` là chỗ của tâm nhãn (mét).
#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    pub text: String,
    pub x: f64,
    pub y: f64,
    /// Cỡ chữ mong muốn trên bản đồ (mét); cỡ thật là một bậc của [`LABEL_SIZES`].
    pub size: f64,
}

/// Một gói dữ liệu của trang.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Data {
    pub lots: Vec<Lot>,
    pub labels: Vec<Label>,
}

/// Đọc `{"lots":[{"id":"A-1","x":0,"y":0,"w":10,"h":20,"state":"free"}],"labels":[{"text":"Bờ sông","x":5,"y":30,"size":8}]}`;
/// `labels` không bắt buộc. Một lô hay một nhãn sai, hoặc hai lô cùng mã, thì từ chối cả gói.
pub fn parse_data(json: &str) -> Result<Data, String> {
    let root: Value = from_str(json).map_err(|e| format!("JSON không đọc được: {e}"))?;
    let lots = root
        .get("lots")
        .and_then(Value::as_array)
        .ok_or("thiếu mảng `lots`")?;
    let lot = |(index, value): (usize, &Value)| {
        parse_lot(value).map_err(|reason| format!("lô thứ {}: {reason}", index + 1))
    };
    let label = |(index, value): (usize, &Value)| {
        parse_label(value).map_err(|reason| format!("nhãn thứ {}: {reason}", index + 1))
    };
    let labels = match root.get("labels") {
        Some(labels) => labels.as_array().ok_or("`labels` không phải mảng")?,
        None => &Vec::new(),
    };
    let lots: Vec<Lot> = lots.iter().enumerate().map(lot).collect::<Result<_, _>>()?;
    let mut seen = HashMap::new();
    for (index, lot) in lots.iter().enumerate() {
        if let Some(first) = seen.insert(lot.id.as_str(), index) {
            let (id, here, first) = (&lot.id, index + 1, first + 1);
            return Err(format!("lô thứ {here}: mã {id:?} trùng với lô thứ {first}"));
        }
    }
    Ok(Data {
        lots,
        labels: labels
            .iter()
            .enumerate()
            .map(label)
            .collect::<Result<_, _>>()?,
    })
}

fn text<'v>(value: &'v Value, name: &str) -> Result<&'v str, String> {
    let text = value.get(name).and_then(Value::as_str);
    text.ok_or_else(|| format!("thiếu chuỗi `{name}`"))
}

fn number(value: &Value, name: &str) -> Result<f64, String> {
    let number = value.get(name).and_then(Value::as_f64);
    number
        .filter(|n| n.abs() <= MAX_COORD)
        .ok_or_else(|| format!("`{name}` không phải số trong phạm vi cho phép"))
}

fn parse_label(value: &Value) -> Result<Label, String> {
    let label = Label {
        text: text(value, "text")?.to_owned(),
        x: number(value, "x")?,
        y: number(value, "y")?,
        size: number(value, "size")?,
    };
    if label.size <= 0.0 {
        return Err("`size` phải lớn hơn 0".to_owned());
    }
    Ok(label)
}

fn parse_lot(value: &Value) -> Result<Lot, String> {
    let lot = Lot {
        id: text(value, "id")?.to_owned(),
        x: number(value, "x")?,
        y: number(value, "y")?,
        w: number(value, "w")?,
        h: number(value, "h")?,
        state: State::parse(text(value, "state")?).ok_or("`state` phải là free, held hoặc sold")?,
    };
    if lot.w <= 0.0 || lot.h <= 0.0 {
        return Err("`w` và `h` phải lớn hơn 0".to_owned());
    }
    Ok(lot)
}

/// Cỡ chữ (dp) của nhãn cao `meters` mét ở tỷ lệ `scale`: bậc lớn nhất không vượt cỡ đúng. Nhãn không bao giờ nhỏ hơn bậc đầu, nên
/// vẫn đọc được khi thu nhỏ hết cỡ.
pub fn label_size(meters: f64, scale: f64) -> f32 {
    let exact = meters * scale;
    let fits = |size: &&f32| f64::from(**size) <= exact;
    *LABEL_SIZES
        .iter()
        .rev()
        .find(fits)
        .unwrap_or(&LABEL_SIZES[0])
}

/// Từ chối thứ mà engine không đọc được, kể cả trang HTML mà máy chủ trả thay cho tệp không có.
pub fn check_font(bytes: &[u8]) -> Result<(), String> {
    match bytes.get(..4) {
        Some([0, 1, 0, 0] | b"OTTO" | b"ttcf" | b"true") => Ok(()),
        Some(b"wOFF" | b"wOF2") => Err("tệp WOFF không dùng được, cần TTF hoặc OTF".to_owned()),
        _ => Err("không phải tệp font".to_owned()),
    }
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
    pub labels: Vec<Label>,
    /// Đã có font. Chưa có thì không vẽ nhãn: trên web không có font hệ thống nào thay.
    pub has_font: bool,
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
            labels: Vec::new(),
            has_font: false,
            selected: None,
            view: None,
            size,
            press: None,
            pinch: None,
        }
    }

    /// Thay toàn bộ dữ liệu. Khung nhìn giữ nguyên (chỉ gói đầu tiên có lô mới đặt nó); lô đang chọn được giữ nếu mã còn.
    pub fn set_data(&mut self, data: Data) {
        self.lots = data.lots;
        self.labels = data.labels;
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

    /// Nhãn nằm trong cửa sổ, vẽ sau `scene`. `measure` đo chữ (`Context::measure_text`). Tâm nhãn đi theo bản đồ, còn cỡ chữ đi
    /// theo bậc.
    pub fn labels(&self, mut measure: impl FnMut(&str, &TextStyle) -> Size) -> Vec<TextPrimitive> {
        let Some(view) = self.view.filter(|_| self.has_font) else {
            return Vec::new();
        };
        let mut shown = Vec::new();
        for label in &self.labels {
            let style = TextStyle::new(label_size(label.size, view.scale));
            let size = measure(&label.text, &style);
            let (w, h) = (f64::from(size.width), f64::from(size.height));
            let x = view.origin.0 + label.x * view.scale - w / 2.0;
            let y = view.origin.1 + label.y * view.scale - h / 2.0;
            let inside = x < f64::from(self.size.width) && y < f64::from(self.size.height);
            if inside && x + w > 0.0 && y + h > 0.0 {
                let origin = Point::new(x as f32, y as f32);
                shown.push(TextPrimitive::new(origin, &label.text, LABEL_COLOR, style));
            }
        }
        shown
    }
}

/// Hộp thư giữa trang và ứng dụng. Mọi bản `clone` là cùng một hộp; gọi được trước khi vòng lặp chạy, trong lúc nó chạy, và từ
/// chính hàm mà ứng dụng gọi ra.
#[derive(Clone, Default)]
pub struct Inbox(Rc<RefCell<Mail>>);

#[derive(Default)]
struct Mail {
    data: Option<Data>,
    font: Option<Vec<u8>>,
    proxy: Option<Proxy>,
}

impl Inbox {
    /// Đọc `json`, để vào hộp rồi đánh thức vòng lặp. Trả số lô. Gói chưa kịp lấy bị gói sau thay; gói hỏng không đụng tới
    /// dữ liệu đang hiện.
    pub fn send(&self, json: &str) -> Result<usize, String> {
        let data = parse_data(json)?;
        let count = data.lots.len();
        self.0.borrow_mut().data = Some(data);
        self.wake()?;
        Ok(count)
    }

    /// Như `send`, cho byte của một tệp TTF hoặc OTF. Mỗi lần ứng dụng chạy là một hệ thống chữ mới, nên phải gửi lại.
    pub fn send_font(&self, bytes: Vec<u8>) -> Result<(), String> {
        check_font(&bytes)?;
        self.0.borrow_mut().font = Some(bytes);
        self.wake()
    }

    fn wake(&self) -> Result<(), String> {
        let proxy = self.0.borrow().proxy.clone();
        // Chưa có `proxy`: ứng dụng chưa chạy, nó tự lấy ở sự kiện đầu tiên.
        proxy.map_or(Ok(()), |proxy| {
            proxy.wake().map_err(|e| format!("bản đồ đã dừng ({e})"))
        })
    }

    /// Ứng dụng gọi ở sự kiện đầu tiên, với `ctx.proxy()`, và giữ kết quả tới khi nó kết thúc.
    pub fn connect(&self, proxy: Proxy) -> Connection {
        self.0.borrow_mut().proxy = Some(proxy);
        Connection(self.clone())
    }

    /// Gói mới nhất, nếu có.
    pub fn take(&self) -> Option<Data> {
        self.0.borrow_mut().data.take()
    }

    pub fn take_font(&self) -> Option<Vec<u8>> {
        self.0.borrow_mut().font.take()
    }
}

/// Ứng dụng đang nhận thư. Bị thả (bản đồ bị gỡ) thì thư gửi sau đó nằm chờ lần chạy kế tiếp thay vì báo lỗi.
pub struct Connection(Inbox);

impl Drop for Connection {
    fn drop(&mut self) {
        self.0.0.borrow_mut().proxy = None;
    }
}
