//! Vẽ glyph COLR v1 (cây paint: gradient, biến đổi, trộn lớp) thành ảnh RGBA8 đã nhân alpha, trên CPU. Swash chỉ vẽ
//! COLR v0. Ở đây `skrifa` (cosmic-text re-export) đi cây paint, `zeno` (swash re-export) tô mặt nạ của từng hình.
//!
//! Ba bước: `walk.rs` đi thử cây và từ chối cây quá lớn, [`Recorder`] ghi lệnh vẽ theo toạ độ pixel (y hướng xuống, gốc
//! ở bút), rồi [`draw`] chạy lệnh trên một khung vừa đúng vùng có thể có mực, mỗi lệnh chỉ trong vùng cắt của nó.
//! Lớp trộn ở sRGB đã mã hoá, đã nhân alpha, cùng quy ước với atlas. Gradient nội suy ở sRGB đã mã hoá, alpha thẳng, như
//! Chrome; đặc tả OpenType đòi ánh sáng tuyến tính đã nhân alpha, nhưng Noto vẽ như vậy thì khác Chrome (ADR 0022).

use cosmic_text::skrifa::color::{
    Brush, ColorGlyphFormat, ColorPainter, ColorStop, CompositeMode, Extend, Transform,
};
use cosmic_text::skrifa::instance::{Location, LocationRef, Size};
use cosmic_text::skrifa::outline::{DrawSettings, OutlineGlyphCollection, OutlinePen};
use cosmic_text::skrifa::raw::TableProvider;
use cosmic_text::skrifa::raw::types::BoundingBox;
use cosmic_text::skrifa::{FontRef, GlyphId, MetadataProvider, Tag};
use swash::zeno::{Command, Mask, Vector};

use super::nesting::{Outlines, PaintWork};
use super::raster::GlyphBitmap;

mod walk;

/// Cạnh lớn nhất của ảnh (pixel), bằng cạnh atlas màu: glyph lớn hơn không có chỗ để vẽ.
const MAX_SIDE: i32 = 1024;
/// Toạ độ lớn nhất của một điểm (pixel); quá mức này là font hỏng.
const MAX_COORD: f32 = 16384.0;
/// Trần số lệnh vẽ cộng số điểm của mọi hình trong một glyph.
const MAX_COMMANDS: usize = 1 << 18;
/// Trần số lớp trộn lồng nhau (mỗi lớp là một khung `f32` RGBA).
const MAX_LAYERS: usize = 16;
/// Trần tổng công tô của một glyph: chặn font cố tình làm treo khung hình. Đơn vị là một pixel của một mặt nạ cắt; các
/// việc khác quy về đơn vị đó bằng những hệ số dưới đây. Trần là bốn lần glyph nặng nhất của hai font Noto COLRv1 thật ở
/// 200 px (đo 2026-12-25, ADR 0022 mục 5). Công tăng theo bình phương của cỡ.
const MAX_WORK: u64 = 4 * 14_030_128;
/// Tô một pixel bằng màu đặc (đo: 5 ns).
const FILL_WORK: u64 = 4;
/// Tô một pixel bằng gradient (đo: 27 tới 58 ns).
const GRADIENT_WORK: u64 = 32;
/// Cấp và trộn một pixel của một lớp (đo: 9 tới 33 ns, tuỳ chế độ trộn).
const LAYER_WORK: u64 = 16;
/// Chỉ số bảng màu nghĩa là "màu chữ".
const FOREGROUND: u16 = 0xFFFF;
/// Atlas màu không nhuộm theo màu chữ, nên màu chữ là xám cố định, đúng như swash làm với COLR v0.
const FOREGROUND_COLOR: Rgba = [128.0 / 255.0, 128.0 / 255.0, 128.0 / 255.0, 1.0];

/// Màu đã nhân alpha, mỗi kênh 0..=1 (trừ bảng màu: alpha thẳng).
type Rgba = [f32; 4];

/// Cách đặt glyph lên lưới pixel.
pub(super) struct Placement {
    /// Cỡ chữ (pixel mỗi em).
    pub(super) size: f32,
    pub(super) weight: u16,
    /// Lệch dưới pixel của bút (y hướng lên).
    pub(super) offset: (f32, f32),
    /// Độ nghiêng giả: x tăng thêm bao nhiêu mỗi đơn vị y.
    pub(super) skew: f32,
}

/// Vẽ `glyph` theo paint COLR v1 của nó. `None`: font hỏng, paint không có biên, hoặc vượt một giới hạn ở trên.
/// Ảnh rỗng (rộng hoặc cao bằng 0) khi paint hợp lệ nhưng không có mực.
pub(super) fn render(
    data: &[u8],
    index: u32,
    glyph: u16,
    placement: &Placement,
) -> Option<GlyphBitmap> {
    let font = FontRef::from_index(data, index).ok()?;
    let location = font
        .axes()
        .location([(Tag::new(b"wght"), f32::from(placement.weight))]);
    let recorder = record(&font, &location, glyph, placement)?;
    if recorder.failed {
        return None;
    }
    draw(&recorder.ops, recorder.ink)
}

/// Ghi lệnh vẽ của `glyph`; người gọi phải xem `failed`. `None`: font hỏng hoặc cây paint quá lớn.
fn record<'a>(
    font: &FontRef<'a>,
    location: &'a Location,
    glyph: u16,
    placement: &Placement,
) -> Option<Recorder<'a>> {
    let glyph = GlyphId::from(glyph);
    // Trước mọi việc khác: `skrifa` không dừng giữa chừng được.
    walk::Walk::new(font.colr().ok()?).glyph(glyph)?;
    let upem = font
        .metrics(Size::unscaled(), LocationRef::default())
        .units_per_em;
    if upem == 0 {
        return None;
    }
    let scale = placement.size / f32::from(upem);
    let palettes = font.color_palettes();
    let palette = palettes.get(0).map_or_else(Vec::new, |palette| {
        let channel = |c: u8| f32::from(c) / 255.0;
        palette
            .colors()
            .iter()
            .map(|c| [c.red, c.green, c.blue, c.alpha].map(channel))
            .collect()
    });
    let mut recorder = Recorder {
        outlines: font.outline_glyphs(),
        nesting: Outlines::new(font),
        work: PaintWork::new(),
        location: LocationRef::from(location),
        palette,
        transforms: vec![Transform {
            xx: scale,
            yx: 0.0,
            xy: placement.skew * scale,
            yy: -scale,
            dx: placement.offset.0,
            dy: -placement.offset.1,
        }],
        clips: Vec::new(),
        ink: Area::EMPTY,
        ops: Vec::new(),
        commands: 0,
        layers: 0,
        failed: false,
    };
    font.color_glyphs()
        .get_with_format(glyph, ColorGlyphFormat::ColrV1)?
        .paint(location, &mut recorder)
        .ok()?;
    Some(recorder)
}

/// Vùng pixel nửa mở `[x0, x1) × [y0, y1)`.
#[derive(Clone, Copy)]
struct Area {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
}

impl Area {
    const EMPTY: Self = Self {
        x0: 0,
        y0: 0,
        x1: 0,
        y1: 0,
    };

    /// Chưa bị vùng cắt nào chặn; phải giao với khung mực trước khi đo.
    const ALL: Self = Self {
        x0: i32::MIN,
        y0: i32::MIN,
        x1: i32::MAX,
        y1: i32::MAX,
    };

    fn width(self) -> i32 {
        self.x1 - self.x0
    }

    fn height(self) -> i32 {
        self.y1 - self.y0
    }

    /// Số pixel.
    fn len(self) -> usize {
        if self.is_empty() {
            return 0;
        }
        self.width() as usize * self.height() as usize
    }

    /// Vị trí của pixel `(x, y)` (phải nằm trong vùng) khi xếp từng hàng.
    fn index(self, x: i32, y: i32) -> usize {
        (y - self.y0) as usize * self.width() as usize + (x - self.x0) as usize
    }

    fn is_empty(self) -> bool {
        self.x0 >= self.x1 || self.y0 >= self.y1
    }

    fn intersect(self, other: Self) -> Self {
        Self {
            x0: self.x0.max(other.x0),
            y0: self.y0.max(other.y0),
            x1: self.x1.min(other.x1),
            y1: self.y1.min(other.y1),
        }
    }

    fn union(self, other: Self) -> Self {
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self;
        }
        Self {
            x0: self.x0.min(other.x0),
            y0: self.y0.min(other.y0),
            x1: self.x1.max(other.x1),
            y1: self.y1.max(other.y1),
        }
    }
}

/// Một lệnh vẽ, toạ độ pixel. `area` là giao của mọi vùng cắt có hiệu lực (kể cả của lớp ngoài).
enum Op {
    /// Thu vùng cắt của lớp hiện tại theo một hình (luật nonzero).
    Clip {
        path: Vec<Command>,
        /// Tổng |dx| + |dy| của nét: trên số pixel mà nét đi qua.
        length: f32,
        area: Area,
    },
    Unclip,
    Fill {
        shader: Shader,
        area: Area,
    },
    PushLayer {
        mode: CompositeMode,
        area: Area,
    },
    PopLayer,
}

/// Màu tô theo điểm.
enum Shader {
    Solid(Rgba),
    Gradient {
        /// Pixel về đơn vị font.
        inverse: Transform,
        geometry: Geometry,
        /// Alpha thẳng.
        stops: Vec<(f32, Rgba)>,
        extend: Extend,
    },
}

/// Hình học gradient, đơn vị font.
enum Geometry {
    Linear {
        start: (f32, f32),
        /// `(p1 - p0) / |p1 - p0|²`.
        axis: (f32, f32),
    },
    Radial {
        start: (f32, f32),
        toward: (f32, f32),
        r0: f32,
        dr: f32,
    },
    /// Góc theo độ, chiều kim đồng hồ từ trục x dương (quy ước của skrifa).
    Sweep {
        center: (f32, f32),
        start: f32,
        end: f32,
    },
}

fn map(t: &Transform, x: f32, y: f32) -> (f32, f32) {
    (t.xx * x + t.xy * y + t.dx, t.yx * x + t.yy * y + t.dy)
}

/// `None` khi phép biến đổi suy biến (hình bẹp thành đoạn thẳng: không có mực).
fn invert(t: &Transform) -> Option<Transform> {
    let det = t.xx * t.yy - t.xy * t.yx;
    let k = det.recip();
    if !k.is_finite() {
        return None;
    }
    let (xx, xy, yx, yy) = (t.yy * k, -t.xy * k, -t.yx * k, t.xx * k);
    Some(Transform {
        xx,
        yx,
        xy,
        yy,
        dx: -(xx * t.dx + xy * t.dy),
        dy: -(yx * t.dx + yy * t.dy),
    })
}

fn premultiply([r, g, b, a]: Rgba) -> Rgba {
    [r * a, g * a, b * a, a]
}

/// Ghi lệnh vẽ của cây paint. Callback của skrifa không trả lỗi được, nên lỗi đọng ở `failed`.
struct Recorder<'a> {
    outlines: OutlineGlyphCollection<'a>,
    /// Để đếm công TRƯỚC khi `skrifa` đọc nét; `None` khi font không có gì để đếm (`nesting.rs`).
    nesting: Option<Outlines<'a>>,
    /// Phần công còn lại cho mọi nét của glyph màu này.
    work: PaintWork,
    location: LocationRef<'a>,
    /// Bảng màu 0, alpha thẳng.
    palette: Vec<Rgba>,
    /// Phép biến đổi tích luỹ (font sang pixel); luôn có ít nhất một phần tử.
    transforms: Vec<Transform>,
    /// Giao của mọi vùng cắt đang mở, qua cả ranh giới lớp.
    clips: Vec<Area>,
    /// Hợp của vùng cắt tại mọi lệnh tô.
    ink: Area,
    ops: Vec<Op>,
    /// Đã dùng bao nhiêu trong [`MAX_COMMANDS`].
    commands: usize,
    layers: usize,
    failed: bool,
}

impl Recorder<'_> {
    fn transform(&self) -> Transform {
        self.transforms.last().copied().unwrap_or_default()
    }

    fn push(&mut self, op: Op, cost: usize) {
        self.commands = self.commands.saturating_add(cost);
        if self.commands > MAX_COMMANDS {
            self.failed = true;
            return;
        }
        self.ops.push(op);
    }

    /// Giao của mọi vùng cắt đang mở.
    fn area(&self) -> Area {
        self.clips.last().copied().unwrap_or(Area::ALL)
    }

    fn clip(&mut self, path: PathPen) {
        if path.invalid {
            self.failed = true;
            return;
        }
        let area = self.area().intersect(path.area());
        self.clips.push(area);
        let cost = path.commands.len() + 1;
        let op = Op::Clip {
            path: path.commands,
            length: path.length,
            area,
        };
        self.push(op, cost);
    }

    /// Màu bảng `index` với alpha nhân thêm `alpha`, alpha thẳng; chỉ số lạ dùng màu chữ, như swash.
    fn color(&self, index: u16, alpha: f32) -> Rgba {
        let color = match index {
            FOREGROUND => None,
            _ => self.palette.get(usize::from(index)).copied(),
        };
        let [r, g, b, a] = color.unwrap_or(FOREGROUND_COLOR);
        [r, g, b, (a * alpha).clamp(0.0, 1.0)]
    }

    fn gradient(&self, geometry: Geometry, stops: &[ColorStop], extend: Extend) -> Option<Shader> {
        let stops: Vec<_> = stops
            .iter()
            .map(|s| (s.offset, self.color(s.palette_index, s.alpha)))
            .collect();
        Some(match stops[..] {
            [] => return None,
            [(_, only)] => Shader::Solid(premultiply(only)),
            _ => Shader::Gradient {
                inverse: invert(&self.transform())?,
                geometry,
                stops,
                extend,
            },
        })
    }

    /// `None`: không tô gì (gradient suy biến theo đặc tả).
    fn shader(&self, brush: &Brush<'_>) -> Option<Shader> {
        match *brush {
            Brush::Solid {
                palette_index,
                alpha,
            } => Some(Shader::Solid(premultiply(self.color(palette_index, alpha)))),
            Brush::LinearGradient {
                p0,
                p1,
                color_stops,
                extend,
            } => {
                let (dx, dy) = (p1.x - p0.x, p1.y - p0.y);
                let k = (dx * dx + dy * dy).recip();
                let axis = (dx * k, dy * k);
                let start = (p0.x, p0.y);
                k.is_finite()
                    .then_some(Geometry::Linear { start, axis })
                    .and_then(|g| self.gradient(g, color_stops, extend))
            }
            Brush::RadialGradient {
                c0,
                r0,
                c1,
                r1,
                color_stops,
                extend,
            } => {
                let geometry = Geometry::Radial {
                    start: (c0.x, c0.y),
                    toward: (c1.x - c0.x, c1.y - c0.y),
                    r0,
                    dr: r1 - r0,
                };
                self.gradient(geometry, color_stops, extend)
            }
            Brush::SweepGradient {
                c0,
                start_angle,
                end_angle,
                color_stops,
                extend,
            } => {
                let geometry = Geometry::Sweep {
                    center: (c0.x, c0.y),
                    start: start_angle,
                    end: end_angle,
                };
                self.gradient(geometry, color_stops, extend)
            }
        }
    }
}

/// Đã hỏng thì mọi callback không làm gì: `skrifa` vẫn đi hết cây, nhưng không lấy nét glyph và không tốn bộ nhớ.
impl ColorPainter for Recorder<'_> {
    fn push_transform(&mut self, transform: Transform) {
        if self.failed {
            return;
        }
        self.transforms.push(self.transform() * transform);
    }

    fn pop_transform(&mut self) {
        if self.failed {
            return;
        }
        self.transforms.pop();
    }

    fn push_clip_glyph(&mut self, glyph_id: GlyphId) {
        if self.failed {
            return;
        }
        // Trước khi lấy nét: `skrifa` đi hết cây glyph ghép rồi mới kiểm.
        if let Some(outlines) = &self.nesting
            && self.work.spend(outlines, glyph_id).is_err()
        {
            self.failed = true;
            return;
        }
        let mut path = PathPen::new(self.transform());
        // Không có nét: vùng cắt rỗng.
        if let Some(outline) = self.outlines.get(glyph_id) {
            let settings = DrawSettings::unhinted(Size::unscaled(), self.location);
            self.failed |= outline.draw(settings, &mut path).is_err();
        }
        self.clip(path);
    }

    fn push_clip_box(&mut self, clip_box: BoundingBox<f32>) {
        if self.failed {
            return;
        }
        let mut path = PathPen::new(self.transform());
        path.move_to(clip_box.x_min, clip_box.y_min);
        path.line_to(clip_box.x_max, clip_box.y_min);
        path.line_to(clip_box.x_max, clip_box.y_max);
        path.line_to(clip_box.x_min, clip_box.y_max);
        path.close();
        self.clip(path);
    }

    fn pop_clip(&mut self) {
        if self.failed {
            return;
        }
        self.clips.pop();
        self.push(Op::Unclip, 1);
    }

    fn fill(&mut self, brush: Brush<'_>) {
        if self.failed {
            return;
        }
        let Some(area) = self.clips.last().copied() else {
            // Tô không có biên: đặc tả coi glyph này là không hợp lệ.
            self.failed = true;
            return;
        };
        if let Some(shader) = self.shader(&brush) {
            self.ink = self.ink.union(area);
            self.push(Op::Fill { shader, area }, 1);
        }
    }

    fn push_layer(&mut self, composite_mode: CompositeMode) {
        if self.failed {
            return;
        }
        self.layers += 1;
        if self.layers > MAX_LAYERS {
            self.failed = true;
            return;
        }
        let area = self.area();
        let mode = composite_mode;
        self.push(Op::PushLayer { mode, area }, 1);
    }

    fn pop_layer(&mut self) {
        if self.failed {
            return;
        }
        self.layers = self.layers.saturating_sub(1);
        self.push(Op::PopLayer, 1);
    }
}

/// Thu nét glyph (đơn vị font) thành đường pixel, kèm khung bao của mọi điểm (kể cả điểm điều khiển).
struct PathPen {
    transform: Transform,
    commands: Vec<Command>,
    min: (f32, f32),
    max: (f32, f32),
    /// Điểm đầu của đường con hiện tại, điểm vừa thêm, và tổng |dx| + |dy| giữa các điểm liên tiếp.
    start: Vector,
    last: Vector,
    length: f32,
    invalid: bool,
}

impl PathPen {
    fn new(transform: Transform) -> Self {
        Self {
            transform,
            commands: Vec::new(),
            min: (f32::INFINITY, f32::INFINITY),
            max: (f32::NEG_INFINITY, f32::NEG_INFINITY),
            start: Vector::ZERO,
            last: Vector::ZERO,
            length: 0.0,
            invalid: false,
        }
    }

    fn point(&mut self, x: f32, y: f32) -> Vector {
        let (x, y) = map(&self.transform, x, y);
        // Viết theo chiều "nằm trong" để NaN cũng là không hợp lệ.
        if !(x.abs() <= MAX_COORD && y.abs() <= MAX_COORD) {
            self.invalid = true;
        }
        self.min = (self.min.0.min(x), self.min.1.min(y));
        self.max = (self.max.0.max(x), self.max.1.max(y));
        self.advance(Vector::new(x, y))
    }

    fn advance(&mut self, to: Vector) -> Vector {
        self.length += (to.x - self.last.x).abs() + (to.y - self.last.y).abs();
        self.last = to;
        to
    }

    fn area(&self) -> Area {
        if self.commands.is_empty() || self.invalid {
            return Area::EMPTY;
        }
        Area {
            x0: self.min.0.floor() as i32,
            y0: self.min.1.floor() as i32,
            x1: self.max.0.ceil() as i32,
            y1: self.max.1.ceil() as i32,
        }
    }
}

impl OutlinePen for PathPen {
    fn move_to(&mut self, x: f32, y: f32) {
        let length = self.length;
        let p = self.point(x, y);
        // Nhấc bút: không có nét nào từ điểm trước.
        self.length = length;
        self.start = p;
        self.commands.push(Command::MoveTo(p));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.point(x, y);
        self.commands.push(Command::LineTo(p));
    }

    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        let c = self.point(cx0, cy0);
        let p = self.point(x, y);
        self.commands.push(Command::QuadTo(c, p));
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        let c0 = self.point(cx0, cy0);
        let c1 = self.point(cx1, cy1);
        let p = self.point(x, y);
        self.commands.push(Command::CurveTo(c0, c1, p));
    }

    fn close(&mut self) {
        self.advance(self.start);
        self.commands.push(Command::Close);
    }
}

/// Độ phủ 0..=255 trên `area`, đã giao với vùng cắt ngoài nó trong cùng lớp.
struct Clip {
    area: Area,
    coverage: Vec<u8>,
}

/// Một lớp trộn, chỉ rộng bằng vùng cắt lúc mở lớp: ngoài vùng đó lớp dưới không nhận gì. Vùng cắt mở trong lớp chỉ
/// thuộc lớp đó; vùng cắt bên ngoài áp dụng một lần, khi gộp lớp xuống.
struct Layer {
    area: Area,
    pixels: Vec<Rgba>,
    mode: CompositeMode,
    clips: Vec<Clip>,
}

impl Layer {
    fn new(area: Area, mode: CompositeMode) -> Self {
        Self {
            area,
            pixels: vec![[0.0; 4]; area.len()],
            mode,
            clips: Vec::new(),
        }
    }

    /// Trộn `source(x, y)` lên từng pixel của vùng cắt hiện tại.
    fn blend(&mut self, mode: CompositeMode, source: impl Fn(i32, i32) -> Rgba) {
        let clip = self.clips.last();
        let area = clip.map_or(self.area, |clip| clip.area);
        for y in area.y0..area.y1 {
            for x in area.x0..area.x1 {
                let coverage = clip.map_or(255, |clip| clip.coverage[area.index(x, y)]);
                if coverage == 0 {
                    continue;
                }
                let below = &mut self.pixels[self.area.index(x, y)];
                let mixed = composite(mode, source(x, y), *below);
                let k = f32::from(coverage) / 255.0;
                for (b, m) in below.iter_mut().zip(mixed) {
                    *b += (m - *b) * k;
                }
            }
        }
    }
}

/// Công của `op` trên khung `ink`, theo đơn vị của [`MAX_WORK`]; khớp với việc [`draw`] làm.
fn work(op: &Op, ink: Area) -> u64 {
    let area = |area: &Area| area.intersect(ink).len() as u64;
    match op {
        Op::Clip {
            area: clip, length, ..
        } => {
            let clip = clip.intersect(ink);
            if clip.is_empty() {
                return 0;
            }
            // `zeno` giữ mỗi hàng pixel là một danh sách nối, tìm từ đầu hàng cho mỗi pixel mà nét đi qua.
            let scan = 1 + clip.width() as u64 / 8;
            clip.len() as u64 + (*length as u64).saturating_mul(scan)
        }
        Op::Unclip => 0,
        Op::Fill { area: a, shader } => match shader {
            Shader::Solid(_) => FILL_WORK * area(a),
            Shader::Gradient { .. } => GRADIENT_WORK * area(a),
        },
        // Cấp khung, rồi trộn nó xuống lúc đóng lớp.
        Op::PushLayer { area: a, .. } => LAYER_WORK * area(a),
        Op::PopLayer => 0,
    }
}

fn draw(ops: &[Op], ink: Area) -> Option<GlyphBitmap> {
    // Rỗng: khung 0×0, không chạy lệnh nào.
    let (ink, ops) = if ink.is_empty() {
        (Area::EMPTY, &[][..])
    } else {
        (ink, ops)
    };
    if ink.width() > MAX_SIDE || ink.height() > MAX_SIDE {
        return None;
    }
    let total = ops
        .iter()
        .fold(0_u64, |sum, op| sum.saturating_add(work(op, ink)));
    if total > MAX_WORK {
        return None;
    }
    let mut layers = vec![Layer::new(ink, CompositeMode::SrcOver)];
    for op in ops {
        let top = layers.last_mut()?;
        match op {
            Op::Clip { path, area, .. } => {
                let area = area.intersect(ink);
                let mut coverage = coverage(path, area);
                if let Some(outer) = top.clips.last() {
                    for y in area.y0..area.y1 {
                        for x in area.x0..area.x1 {
                            let m = &mut coverage[area.index(x, y)];
                            let o = outer.coverage[outer.area.index(x, y)];
                            *m = ((u16::from(*m) * u16::from(o) + 127) / 255) as u8;
                        }
                    }
                }
                top.clips.push(Clip { area, coverage });
            }
            Op::Unclip => {
                top.clips.pop();
            }
            Op::Fill { shader, .. } => top.blend(CompositeMode::SrcOver, |x, y| {
                shader.color(x as f32 + 0.5, y as f32 + 0.5)
            }),
            Op::PushLayer { mode, area } => layers.push(Layer::new(area.intersect(ink), *mode)),
            Op::PopLayer => {
                let source = layers.pop()?;
                layers
                    .last_mut()?
                    .blend(source.mode, |x, y| source.pixels[source.area.index(x, y)]);
            }
        }
    }
    let byte = |c: f32| (c * 255.0).round() as u8;
    let data = layers
        .first()?
        .pixels
        .iter()
        .flat_map(|&[r, g, b, a]| {
            let a = a.clamp(0.0, 1.0);
            // Sai số `f32` không được làm kênh màu vượt alpha.
            [r, g, b, a].map(|c| byte(c.clamp(0.0, a)))
        })
        .collect();
    Some(GlyphBitmap {
        width: ink.width() as u32,
        height: ink.height() as u32,
        left: ink.x0,
        top: -ink.y0,
        painted: true,
        data,
    })
}

/// Độ phủ khử răng cưa của `path` trên `area`.
fn coverage(path: &[Command], area: Area) -> Vec<u8> {
    let mut mask = vec![0; area.len()];
    if !path.is_empty() && !mask.is_empty() {
        Mask::new(path)
            .size(area.width() as u32, area.height() as u32)
            .offset((-area.x0 as f32, -area.y0 as f32))
            .render_into(&mut mask, None);
    }
    mask
}

impl Shader {
    /// Màu (đã nhân alpha) tại điểm pixel `(x, y)`.
    fn color(&self, x: f32, y: f32) -> Rgba {
        match self {
            Self::Solid(color) => *color,
            Self::Gradient {
                inverse,
                geometry,
                stops,
                extend,
            } => {
                let (x, y) = map(inverse, x, y);
                geometry.position(x, y).map_or([0.0; 4], |t| {
                    premultiply(sample(stops, extended(t, *extend)))
                })
            }
        }
    }
}

impl Geometry {
    /// Vị trí trên dải màu (0 ở mốc đầu, 1 ở mốc cuối); `None` nếu gradient không phủ điểm này.
    fn position(&self, x: f32, y: f32) -> Option<f32> {
        match *self {
            Self::Linear { start, axis } => Some((x - start.0) * axis.0 + (y - start.1) * axis.1),
            // Vòng tròn lớn nhất theo `t`, bán kính không âm, đi qua điểm:
            // |p - c0 - t (c1 - c0)| = r0 + t dr, tức a t² - 2 b t + c = 0.
            Self::Radial {
                start,
                toward,
                r0,
                dr,
            } => {
                let (px, py) = (x - start.0, y - start.1);
                let a = toward.0 * toward.0 + toward.1 * toward.1 - dr * dr;
                let b = px * toward.0 + py * toward.1 + r0 * dr;
                let c = px * px + py * py - r0 * r0;
                let valid = |t: &f32| t.is_finite() && r0 + t * dr >= 0.0;
                if a.abs() < 1e-3 {
                    return Some(c / (2.0 * b)).filter(valid);
                }
                let root = (b * b - a * c).sqrt();
                let (t0, t1) = ((b + root) / a, (b - root) / a);
                [t0.max(t1), t0.min(t1)].into_iter().find(valid)
            }
            Self::Sweep { center, start, end } => {
                // Trục y của font hướng lên, nên đổi dấu y để có chiều kim đồng hồ.
                let angle = (center.1 - y)
                    .atan2(x - center.0)
                    .to_degrees()
                    .rem_euclid(360.0);
                // `start == end` cho ±vô cực: hai phía của mốc, đúng nghĩa của `Pad`.
                Some((angle - start) / (end - start))
            }
        }
    }
}

/// Đưa `t` về đoạn có mốc màu. `Pad` giữ nguyên: [`sample`] kéo dài màu ở hai đầu.
fn extended(t: f32, extend: Extend) -> f32 {
    match extend {
        Extend::Repeat => t.rem_euclid(1.0),
        Extend::Reflect => 1.0 - (t.rem_euclid(2.0) - 1.0).abs(),
        _ => t,
    }
}

/// Màu tại `t` trên các mốc đã xếp tăng dần (không rỗng).
fn sample(stops: &[(f32, Rgba)], t: f32) -> Rgba {
    let next = stops.partition_point(|(offset, _)| *offset <= t);
    match (next.checked_sub(1).map(|i| stops[i]), stops.get(next)) {
        (Some((a, from)), Some((b, to))) => {
            let k = (t - a) / (b - a);
            std::array::from_fn(|i| from[i] + (to[i] - from[i]) * k)
        }
        (Some((_, last)), None) => last,
        (None, first) => first.map_or([0.0; 4], |(_, color)| *color),
    }
}

/// Trộn `s` lên `d` (đều đã nhân alpha), theo W3C Compositing and Blending Level 1 mà đặc tả COLR dẫn tới.
fn composite(mode: CompositeMode, s: Rgba, d: Rgba) -> Rgba {
    use CompositeMode as M;
    let (sa, da) = (s[3], d[3]);
    // Porter-Duff: phần giữ lại của nguồn và của nền.
    let (keep_s, keep_d) = match mode {
        M::Clear => (0.0, 0.0),
        M::Src => (1.0, 0.0),
        M::Dest => (0.0, 1.0),
        M::DestOver => (1.0 - da, 1.0),
        M::SrcIn => (da, 0.0),
        M::DestIn => (0.0, sa),
        M::SrcOut => (1.0 - da, 0.0),
        M::DestOut => (0.0, 1.0 - sa),
        M::SrcAtop => (da, 1.0 - sa),
        M::DestAtop => (1.0 - da, sa),
        M::Xor => (1.0 - da, 1.0 - sa),
        M::Plus => (1.0, 1.0),
        M::SrcOver | M::Unknown => (1.0, 1.0 - sa),
        _ => {
            if sa <= 0.0 {
                return d;
            }
            if da <= 0.0 {
                return s;
            }
            let straight = |c: Rgba| [c[0] / c[3], c[1] / c[3], c[2] / c[3]];
            let mixed = blend_colors(mode, straight(d), straight(s));
            let channel = |i: usize| (1.0 - da) * s[i] + (1.0 - sa) * d[i] + sa * da * mixed[i];
            return [channel(0), channel(1), channel(2), sa + da - sa * da];
        }
    };
    std::array::from_fn(|i| (s[i] * keep_s + d[i] * keep_d).min(1.0))
}

/// Hàm trộn `B(cb, cs)` trên màu alpha thẳng: `b` là nền, `s` là nguồn.
fn blend_colors(mode: CompositeMode, b: [f32; 3], s: [f32; 3]) -> [f32; 3] {
    use CompositeMode as M;
    let separable: fn(f32, f32) -> f32 = match mode {
        M::HslHue => return with_luminosity(with_saturation(s, saturation(b)), luminosity(b)),
        M::HslSaturation => {
            return with_luminosity(with_saturation(b, saturation(s)), luminosity(b));
        }
        M::HslColor => return with_luminosity(s, luminosity(b)),
        M::HslLuminosity => return with_luminosity(b, luminosity(s)),
        M::Screen => |b, s| b + s - b * s,
        M::Overlay => |b, s| hard_light(s, b),
        M::Darken => f32::min,
        M::Lighten => f32::max,
        M::ColorDodge => |b, s| {
            if b <= 0.0 {
                0.0
            } else if s >= 1.0 {
                1.0
            } else {
                (b / (1.0 - s)).min(1.0)
            }
        },
        M::ColorBurn => |b, s| {
            if b >= 1.0 {
                1.0
            } else if s <= 0.0 {
                0.0
            } else {
                1.0 - ((1.0 - b) / s).min(1.0)
            }
        },
        M::HardLight => hard_light,
        M::SoftLight => |b, s| {
            if s <= 0.5 {
                return b - (1.0 - 2.0 * s) * b * (1.0 - b);
            }
            let d = if b <= 0.25 {
                ((16.0 * b - 12.0) * b + 4.0) * b
            } else {
                b.sqrt()
            };
            b + (2.0 * s - 1.0) * (d - b)
        },
        M::Difference => |b, s| (b - s).abs(),
        M::Exclusion => |b, s| b + s - 2.0 * b * s,
        M::Multiply => |b, s| b * s,
        // Các chế độ Porter-Duff đã xử lý ở `composite`.
        _ => |_, s| s,
    };
    std::array::from_fn(|i| separable(b[i], s[i]))
}

fn hard_light(b: f32, s: f32) -> f32 {
    if s <= 0.5 {
        2.0 * b * s
    } else {
        let s = 2.0 * s - 1.0;
        b + s - b * s
    }
}

fn luminosity([r, g, b]: [f32; 3]) -> f32 {
    0.3 * r + 0.59 * g + 0.11 * b
}

fn min_max([r, g, b]: [f32; 3]) -> (f32, f32) {
    (r.min(g).min(b), r.max(g).max(b))
}

fn saturation(c: [f32; 3]) -> f32 {
    let (min, max) = min_max(c);
    max - min
}

fn with_saturation(c: [f32; 3], saturation: f32) -> [f32; 3] {
    let (min, max) = min_max(c);
    if max <= min {
        return [0.0; 3];
    }
    c.map(|v| (v - min) * saturation / (max - min))
}

/// `SetLum` rồi `ClipColor` của W3C.
fn with_luminosity(c: [f32; 3], target: f32) -> [f32; 3] {
    let shift = target - luminosity(c);
    let mut c = c.map(|v| v + shift);
    let (min, max) = min_max(c);
    if min < 0.0 {
        c = c.map(|v| target + (v - target) * target / (target - min));
    }
    if max > 1.0 {
        c = c.map(|v| target + (v - target) * (1.0 - target) / (max - target));
    }
    c
}

#[cfg(test)]
mod graph_tests;
#[cfg(test)]
mod real_font_tests;
#[cfg(test)]
pub(super) mod test_font;

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgba = [1.0, 0.0, 0.0, 1.0];
    const HALF_BLUE: Rgba = [0.0, 0.0, 0.5, 0.5];

    /// Giá trị tính tay từ công thức W3C.
    #[test]
    fn composite_modes_match_hand_computed_values() {
        use CompositeMode as M;
        let olive: Rgba = [0.5, 0.5, 0.0, 1.0];
        for (mode, source, below, want) in [
            (M::SrcOver, HALF_BLUE, RED, [0.5, 0.0, 0.5, 1.0]),
            (M::SrcIn, RED, HALF_BLUE, [0.5, 0.0, 0.0, 0.5]),
            (M::SrcOut, RED, HALF_BLUE, [0.5, 0.0, 0.0, 0.5]),
            (M::DestIn, HALF_BLUE, RED, [0.5, 0.0, 0.0, 0.5]),
            (M::Xor, RED, RED, [0.0; 4]),
            (M::Plus, HALF_BLUE, RED, [1.0, 0.0, 0.5, 1.0]),
            (M::Multiply, HALF_BLUE, RED, [0.5, 0.0, 0.0, 1.0]),
            (M::Screen, olive, RED, [1.0, 0.5, 0.0, 1.0]),
            (M::Difference, olive, RED, [0.5, 0.5, 0.0, 1.0]),
            // Độ sáng của `olive` là 0,445; đỏ (độ sáng 0,3) cộng 0,145 rồi kéo kênh vượt 1 về 1.
            (
                M::HslLuminosity,
                olive,
                RED,
                [1.0, 0.207_143, 0.207_143, 1.0],
            ),
        ] {
            let got = composite(mode, source, below);
            assert!(
                got.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-4),
                "{mode:?}: {got:?}, cần {want:?}"
            );
        }
    }

    /// Mọi chế độ cho kết quả hữu hạn, kênh màu không vượt alpha (quy ước của atlas), kể cả ở biên 0 và 1.
    #[test]
    fn every_composite_mode_stays_premultiplied() {
        let levels = [0.0, 0.25, 0.5, 1.0];
        let mut colors = Vec::new();
        for alpha in levels {
            for r in levels {
                for g in levels {
                    colors.push(premultiply([r, g, 1.0 - r, alpha]));
                }
            }
        }
        for raw in 0..=27 {
            let mode = CompositeMode::new(raw);
            for source in &colors {
                for below in &colors {
                    let got = composite(mode, *source, *below);
                    assert!(
                        got.iter().all(|c| (-1e-4..=got[3] + 1e-4).contains(c)) && got[3] <= 1.0001,
                        "{mode:?} {source:?} {below:?}: {got:?}"
                    );
                }
            }
        }
    }
}
