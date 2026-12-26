//! Buffer paint của gradient (WP-GRAD): mã hoá gradient của hình chữ nhật thành mảng `u32` mà fragment
//! shader `paint_rect.wgsl` đọc (storage buffer chỉ đọc), dedupe trong một lớp, trần stop của khung và lý
//! do lùi.
//!
//! # Bố cục (mảng `u32`, little-endian, số thực là bit của `f32`)
//! - Header 4 từ. Tuyến tính: `Ax, Ay, t0, k` với `t = (dot(p, A) + t0) · k`; xuyên tâm: `Cx, Cy, s, k`
//!   với `t = length(p · s − C) · k`. `p` là tâm pixel ở pixel vật lý của lớp (`@builtin(position).xy`).
//! - Sau header, mỗi stop 5 từ: `offset, r, g, b, a`, màu Linear RGB premultiplied lấy nguyên từ bảng stop
//!   (cùng số [`LinearGradient::sample`]/[`RadialGradient::sample`] dùng).
//!
//! Một gradient `n` stop chiếm `16 + 20n` byte. Instance của hình (64 B như hình tô đặc) mang chỉ số từ
//! đầu header, số stop và cờ (loại, spread, có viền); xem [`paint_instance`].
//!
//! # Header tính trên CPU bằng `f64`
//! Tuyến tính: `A = d / (scale · |d|²)`, `t0 = −dot(start, d) / |d|²` (`d = end − start`, dp). `Repeat` và
//! `Reflect` rút `t0` về một chu kỳ (`mod 1`, `mod 2`) để `f32` giữ đúng pha; `|t0| ≥ 2^53` cho pha 0 như
//! `sample`. Xuyên tâm: `C = center · scale`, `1 / r = 1 / (radius · scale)`.
//!
//! Không số nào bị kẹp riêng: kẹp riêng một số (vd. tâm) mà không đổi số liên quan (bán kính) làm sai tỉ
//! lệ khoảng cách/bán kính, tức sai cả đầu mút của `Clamp`. Thay vào đó mọi số hạng của `t` được chia cho
//! CÙNG một luỹ thừa của 2 (phép chia chính xác trong `f32`, không đổi bit nào của phần định trị), để mọi
//! phép trong shader hữu hạn với `|p| <= 2^16`:
//! - Tuyến tính: `e = max(0, ⌈log2(max(|Ax|, |Ay|) · 2^16 + |t0|)⌉ − 60)`; header là `A · 2^−e`,
//!   `t0 · 2^−e` và `k = 2^min(e, 64)`.
//! - Xuyên tâm: `m = max(0, ⌈log2(max(|Cx|, |Cy|, 2^16))⌉ − 60)`, `s = 2^−m` (nhân `p` với `s` là chính
//!   xác khi `s >= 2^−126`; nhỏ hơn thì `|C| > 2^186` px và phần của `p` không đáng kể); header là `C · s`,
//!   `s` và `k = min(2^m / r, 2^64)`.
//!
//! Với hình học thường (`e = m = 0`) header là `A, t0, 1` và `C, 1, 1 / r`: `t` trong shader trùng từng bit
//! với công thức không chia. `k` chỉ chạm trần `2^64` khi tuyến tính có `|A| > 2^108` px⁻¹ hay `|t0| > 2^124`,
//! xuyên tâm có bán kính dưới `2^−64` px hay `|C| / r > 2^124`; khi đó `t` của cả lớp bị co cùng một tỉ lệ
//! dương: giữ dấu, giữ đường/điểm `t = 0`, nên `Clamp` vẫn đúng đầu mút, trừ ở pixel cách đường/điểm đó dưới
//! `2^−64` px (dải `|t| < 1` sau khi co hẹp hơn thế). Test `huge_geometry_keeps_the_clamp_end` kiểm vài ca
//! như vậy. Miền sai số đã kiểm: tài liệu của `RectPrimitive`, mục "Gradient".

use std::collections::HashMap;

use crate::graphics::gradient::{GradientStop, LinearGradient, Paint, RadialGradient, Spread};

use super::pipeline::{
    PerSamples, create_paint_rect_pipeline, create_path_pipeline, paint_buffer_layout,
};

/// Trần tổng số stop **mới tải** (gradient đã dedupe không cộng) của mọi lớp trong một khung. Gradient làm
/// tổng vượt trần đi phương án lùi (`fill`), theo thứ tự vẽ.
pub(super) const MAX_FRAME_PAINT_STOPS: u64 = 65_536;
/// Từ (`u32`) của header một gradient.
pub(super) const HEADER_WORDS: usize = 4;
/// Từ (`u32`) của một stop.
pub(super) const STOP_WORDS: usize = 5;

/// Cận của toạ độ pixel `|p|` dùng khi chọn số mũ chia (mọi đích có cạnh `<= 2^16` px).
const PIXEL_BOUND: f64 = 65_536.0; // 2^16
/// Sau khi chia, mỗi số hạng của `t` (trước thừa số `k`) có độ lớn `<= 2^60`: tổng, hiệu và bình phương
/// (`length`) đều hữu hạn trong `f32` (`< 2^128`).
const TERM_LOG2: i32 = 60;
/// Trần của thừa số `k`: `|t| < 2^62 · 2^64`, hữu hạn trong `f32` (kể cả qua `Repeat`/`Reflect`).
const FACTOR_LOG2: i32 = 64;
/// Từ `|t| >= 2^53` pha của `Repeat`/`Reflect` không còn biểu diễn được (như `gradient::apply_spread`).
const PHASE_LIMIT: f64 = 9_007_199_254_740_992.0;

/// Cờ loại gradient (bit 0) trong từ `flags` của instance.
const KIND_RADIAL: u32 = 1;
/// Bit 3 của `flags`: hình có viền (pha viền với gradient ở dải viền, như đường màu đặc).
const FLAG_BORDER: u32 = 1 << 3;

/// Lý do một gradient đi phương án lùi (tô `fill`). Công khai chỉ có tổng (`effects_skipped`); lý do
/// đếm riêng ở bộ đếm nội bộ để test đọc.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PaintFallback {
    /// Tổng stop của khung vượt [`MAX_FRAME_PAINT_STOPS`], hoặc buffer paint của lớp vượt giới hạn binding
    /// của device. Tất định theo list và device.
    FrameStopCap,
    /// Ngân sách đủ cho hình nhưng không đủ cho dữ liệu gradient. Phụ thuộc trạng thái ngoài list: khung
    /// được coi như có primitive bị bỏ (damage toàn khung, `R` Cũ), nên khung sau vẽ đủ khi ngân sách đủ.
    Budget,
    /// Device không có storage buffer ở fragment shader (hoặc binding quá nhỏ cho một gradient).
    Unsupported,
}

impl PaintFallback {
    /// Chỉ số trong mảng bộ đếm theo lý do.
    pub(crate) const fn index(self) -> usize {
        match self {
            Self::FrameStopCap => 0,
            Self::Budget => 1,
            Self::Unsupported => 2,
        }
    }
}

/// Khoá dedupe trong một lớp: cùng bảng stop (cùng `Arc`), cùng loại/spread, cùng header (hình học đã đổi
/// sang pixel của lớp, gồm phần dịch theo `offset` của path nếu có), cùng hệ số alpha (bit `f32` của
/// [`Place::alpha`]). Hai gradient cùng nội dung ở hai `Arc` khác nhau KHÔNG gộp; hai lần dịch cho cùng header thì
/// gộp ([`encode_translated`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct PaintKey {
    table: usize,
    flags: u32,
    header: [u32; HEADER_WORDS],
    alpha: u32,
}

/// Chỗ đặt gradient trong target đang dựng (WP-LAYER 3.6, 3.10): gốc pixel `origin` của target trong toạ độ khung
/// (target lớp; `[0, 0]` ở gốc và viewport) và hệ số `alpha` nhân vào màu premultiplied của mọi stop (lớp lùi; 1 ở mọi
/// nơi khác). Gốc 0 và hệ số 1 cho đúng từng bit như trước WP-LAYER.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Place {
    pub(super) origin: [f64; 2],
    pub(super) alpha: f32,
}

impl Place {
    /// Gốc 0, hệ số 1: không đổi gì (chỉ test: bộ vẽ dựng `Place` từ build, `LayerBuild::paint_place`).
    #[cfg(test)]
    pub(super) const IDENTITY: Self = Self {
        origin: [0.0, 0.0],
        alpha: 1.0,
    };
}

/// Một gradient đã quy về pixel vật lý của lớp, chờ ghi vào buffer paint.
#[derive(Debug)]
pub(super) struct EncodedPaint<'a> {
    key: PaintKey,
    stops: &'a [GradientStop],
    /// Màu premultiplied của stop: mượn bảng của gradient, hoặc bản đã nhân [`Place::alpha`] khi hệ số khác 1.
    colors: std::borrow::Cow<'a, [[f32; 4]]>,
}

impl EncodedPaint<'_> {
    /// Số stop.
    pub(super) fn stop_count(&self) -> u32 {
        self.stops.len() as u32
    }

    /// Byte gradient chiếm trong buffer paint: `16 + 20n`.
    pub(super) fn bytes(&self) -> u64 {
        ((HEADER_WORDS + STOP_WORDS * self.stops.len()) * 4) as u64
    }

    /// Cờ loại/spread (bit 0: xuyên tâm; bit 1-2: spread).
    pub(super) fn flags(&self) -> u32 {
        self.key.flags
    }
}

fn spread_bits(spread: Spread) -> u32 {
    match spread {
        Spread::Clamp => 0,
        Spread::Repeat => 1,
        Spread::Reflect => 2,
    }
}

/// Số mũ `n >= 0` nhỏ nhất (tới sai số làm tròn của `log2`, lệch thì `n` lớn hơn một) để
/// `magnitude · 2^−n <= 2^TERM_LOG2`. `magnitude` hữu hạn, dương.
fn excess_exponent(magnitude: f64) -> i32 {
    if magnitude <= 2f64.powi(TERM_LOG2) {
        0
    } else {
        // `magnitude <= 2^400` ở mọi chỗ gọi (toạ độ `f32`, scale `f32` dương), nên ép kiểu không tràn.
        (magnitude.log2().ceil() as i32 - TERM_LOG2).max(1)
    }
}

/// Pha của `t` theo chu kỳ `period` (như `gradient::apply_spread`): `|t| >= 2^53` cho 0.
fn phase(t: f64, period: f64) -> f64 {
    if t.abs() >= PHASE_LIMIT {
        0.0
    } else {
        t.rem_euclid(period)
    }
}

/// Toạ độ `value` (dp) dời `by` (dp), tính `f64`; `by = 0` trả đúng `value` (giữ từng bit của `encode`, kể cả `-0`).
fn shifted(value: f32, by: f32) -> f64 {
    if by == 0.0 {
        f64::from(value)
    } else {
        f64::from(value) + f64::from(by)
    }
}

/// Header của gradient tuyến tính có điểm đầu `start` (dp, `f64`, đã dời); hướng lấy từ `g`.
fn linear_header(g: &LinearGradient, start: [f64; 2], scale: f64) -> [f32; HEADER_WORDS] {
    let [sx, sy] = start;
    let dx = f64::from(g.end().x) - f64::from(g.start().x);
    let dy = f64::from(g.end().y) - f64::from(g.start().y);
    // `LinearGradient::new` từ chối `|d|² = 0` (và tràn) ở `f32`, nên ở `f64` càng dương.
    let length_squared = dx * dx + dy * dy;
    let t0 = -(sx * dx + sy * dy) / length_squared;
    let t0 = match g.spread() {
        Spread::Clamp => t0,
        Spread::Repeat => phase(t0, 1.0),
        Spread::Reflect => phase(t0, 2.0),
    };
    // `scale` và `|d|²` dương (dù dưới chuẩn trong `f32`) nên `per_px > 0` và mọi thương hữu hạn trong `f64`.
    let per_px = scale * length_squared;
    let (ax, ay) = (dx / per_px, dy / per_px);
    // Một số mũ cho cả ba số hạng: tỉ lệ giữa chúng (đường `t = 0`, hướng, chu kỳ) giữ nguyên.
    let e = excess_exponent(ax.abs().max(ay.abs()) * PIXEL_BOUND + t0.abs());
    let shrink = 2f64.powi(-e);
    [
        (ax * shrink) as f32,
        (ay * shrink) as f32,
        (t0 * shrink) as f32,
        2f64.powi(e.min(FACTOR_LOG2)) as f32,
    ]
}

/// Header của gradient xuyên tâm có tâm `center` (dp, `f64`, đã dời); bán kính lấy từ `g`.
fn radial_header(g: &RadialGradient, center: [f64; 2], scale: f64) -> [f32; HEADER_WORDS] {
    let (cx, cy) = (center[0] * scale, center[1] * scale);
    let inv_r = 1.0 / (f64::from(g.radius()) * scale);
    // Tâm và pixel chia cùng `2^m` (bán kính bù vào `k`): tỉ lệ khoảng cách/bán kính giữ nguyên.
    let m = excess_exponent(cx.abs().max(cy.abs()).max(PIXEL_BOUND));
    let s = 2f64.powi(-m);
    let k = (inv_r * 2f64.powi(m)).min(2f64.powi(FACTOR_LOG2));
    [(cx * s) as f32, (cy * s) as f32, s as f32, k as f32]
}

/// Quy gradient `paint` về pixel vật lý của lớp (`scale` = pixel/dp, hữu hạn và dương). `None` với
/// `Paint::Solid` (bộ vẽ coi như `fill`). Chỉ test: bộ vẽ gọi [`encode_placed`] với chỗ đặt của build.
#[cfg(test)]
pub(super) fn encode(paint: &Paint, scale: f32) -> Option<EncodedPaint<'_>> {
    encode_shifted(paint, scale, [0.0, 0.0], Place::IDENTITY)
}

/// Như `encode` cho target có gốc và hệ số `place` (WP-LAYER 3.6, 3.10): `t` tại pixel `p` của target bằng `t` của
/// gradient gốc tại pixel khung `p + origin`, màu mọi stop nhân `alpha`. Gốc 0 và hệ số 1 cho đúng từng bit như
/// `encode`.
pub(super) fn encode_placed(paint: &Paint, scale: f32, place: Place) -> Option<EncodedPaint<'_>> {
    encode_shifted(paint, scale, [0.0, 0.0], place)
}

/// Như `encode` cho gradient đặt trong hệ toạ độ của path rồi dịch theo `offset` (dp) của path (WP-PATH 3.1, 3.8):
/// `t` tại pixel `p` bằng `t` của gradient gốc tại `p / scale − offset`. Dịch tính bằng `f64`, không dựng
/// gradient mới bằng `f32`; `offset = 0` cho đúng từng bit như `encode`. Phần dịch nằm trong header, và khoá dedupe là
/// [`PaintKey`] (bảng stop, cờ, header đã mã hoá, hệ số alpha của `place`): hai path cùng gradient, cùng `place` mà khác
/// `offset` chỉ tải hai lần khi header khác. Header của
/// gradient tuyến tính chỉ phụ thuộc điểm đầu qua `t0 = −(sx·dx + sy·dy) / |d|²`, nên gradient ngang (`dy = 0`) cho cùng
/// header với hai `offset` chỉ khác nhau theo trục Y và dùng chung dữ liệu (gradient dọc: theo trục X).
///
/// `place`: gốc và hệ số của target như [`encode_placed`].
pub(super) fn encode_translated(
    paint: &Paint,
    scale: f32,
    offset: crate::geometry::Point,
    place: Place,
) -> Option<EncodedPaint<'_>> {
    encode_shifted(paint, scale, [offset.x, offset.y], place)
}

fn encode_shifted(
    paint: &Paint,
    scale: f32,
    offset: [f32; 2],
    place: Place,
) -> Option<EncodedPaint<'_>> {
    // Gốc của target ở dp: dời điểm đầu (tâm) đi `−origin / scale` (3.6). Gốc 0 không cộng gì (giữ từng bit).
    let shifted = |value: f32, by: f32, origin: f64| {
        let v = shifted(value, by);
        if origin == 0.0 {
            v
        } else {
            v - origin / f64::from(scale)
        }
    };
    let [ox, oy] = place.origin;
    let scale = f64::from(scale);
    let (header, flags, table, stops, colors) = match paint {
        Paint::Solid(_) => return None,
        Paint::Linear(g) => (
            linear_header(
                g,
                [
                    shifted(g.start().x, offset[0], ox),
                    shifted(g.start().y, offset[1], oy),
                ],
                scale,
            ),
            spread_bits(g.spread()) << 1,
            g.table_id(),
            g.stops(),
            g.premultiplied(),
        ),
        Paint::Radial(g) => (
            radial_header(
                g,
                [
                    shifted(g.center().x, offset[0], ox),
                    shifted(g.center().y, offset[1], oy),
                ],
                scale,
            ),
            KIND_RADIAL | spread_bits(g.spread()) << 1,
            g.table_id(),
            g.stops(),
            g.premultiplied(),
        ),
    };
    // Hệ số 1 mượn nguyên bảng (không nhân gì, giữ từng bit); khác 1 thì nhân cả bốn kênh premultiplied.
    let colors = if place.alpha == 1.0 {
        std::borrow::Cow::Borrowed(colors)
    } else {
        std::borrow::Cow::Owned(
            colors
                .iter()
                .map(|c| c.map(|channel| channel * place.alpha))
                .collect(),
        )
    };
    Some(EncodedPaint {
        key: PaintKey {
            table,
            flags,
            header: header.map(f32::to_bits),
            alpha: place.alpha.to_bits(),
        },
        stops,
        colors,
    })
}

/// Loại bản ghi path: màu đặc.
pub(super) const RECORD_SOLID: u32 = 0;
/// Loại bản ghi path: gradient (`header_word`, `stop_count`, `flags` trỏ tới gradient trong cùng buffer).
pub(super) const RECORD_GRADIENT: u32 = 1;

/// Buffer paint của MỘT lớp đang dựng. Tạo lười: lớp không có gradient không cấp phát gì (`Vec::new` và
/// `HashMap::new` không cấp phát).
#[derive(Debug, Default)]
pub(super) struct PaintLayer {
    /// Byte của buffer paint (bội của 4).
    pub(super) bytes: Vec<u8>,
    /// Khoá dedupe → từ đầu header.
    index: HashMap<PaintKey, u32>,
}

impl PaintLayer {
    /// Từ đầu header của gradient đã ghi trong lớp này (dedupe), nếu có.
    pub(super) fn find(&self, paint: &EncodedPaint<'_>) -> Option<u32> {
        if self.index.is_empty() {
            return None;
        }
        self.index.get(&paint.key).copied()
    }

    /// Ghi gradient (chưa có trong lớp) và trả từ đầu header của nó.
    pub(super) fn push(&mut self, paint: &EncodedPaint<'_>) -> u32 {
        let word = (self.bytes.len() / 4) as u32;
        for bits in paint.key.header {
            self.bytes.extend_from_slice(&bits.to_le_bytes());
        }
        for (stop, color) in paint.stops.iter().zip(paint.colors.iter()) {
            self.bytes
                .extend_from_slice(&stop.offset.to_bits().to_le_bytes());
            for channel in color {
                self.bytes
                    .extend_from_slice(&channel.to_bits().to_le_bytes());
            }
        }
        self.index.insert(paint.key, word);
        word
    }

    /// Byte của buffer paint.
    pub(super) fn len(&self) -> u64 {
        self.bytes.len() as u64
    }

    /// Ghi bản ghi path (8 từ, 32 B): `color` Linear premultiplied, rồi `[header_word, stop_count, flags, kind]`
    /// (`gradient` = từ đầu header và gradient đã ghi trong lớp; `None` là màu đặc). Trả từ đầu bản ghi.
    pub(super) fn push_record(
        &mut self,
        color: [f32; 4],
        gradient: Option<(u32, &EncodedPaint<'_>)>,
    ) -> u32 {
        let word = (self.bytes.len() / 4) as u32;
        for channel in color {
            self.bytes
                .extend_from_slice(&channel.to_bits().to_le_bytes());
        }
        let tail = match gradient {
            None => [0, 0, 0, RECORD_SOLID],
            Some((header, paint)) => [header, paint.stop_count(), paint.flags(), RECORD_GRADIENT],
        };
        for bits in tail {
            self.bytes.extend_from_slice(&bits.to_le_bytes());
        }
        word
    }
}

/// Phần của [`PaintState`] mà lần phát lại nội dung lớp trả về mốc trước lần dựng đầu (WP-LAYER 3.6 (iv), (v)).
#[derive(Debug, Clone, Copy)]
pub(super) struct PaintMark {
    frame_stops: u64,
    fallbacks: [u64; 3],
}

/// Trạng thái buffer paint của một bộ vẽ: hỗ trợ của device (đọc một lần khi tạo), layout bind group dùng chung
/// (tạo lười cùng pipeline đầu tiên cần nó), pipeline gradient và pipeline path theo số mẫu (mỗi biến thể tạo lười
/// ở pass đầu tiên cần nó với số mẫu đó, WP-MSAA 3.8), stop đã tải trong khung đang vẽ và bộ đếm lùi theo lý do
/// (cộng dồn).
pub(super) struct PaintState {
    /// Device có storage buffer ở fragment shader (bản ghi path cần, WP-PATH 3.8 bước 1).
    storage: bool,
    supported: bool,
    byte_cap: u64,
    format: wgpu::TextureFormat,
    layout: Option<wgpu::BindGroupLayout>,
    pipelines: PerSamples<wgpu::RenderPipeline>,
    path_pipelines: PerSamples<wgpu::RenderPipeline>,
    /// Stop đã tải (sau dedupe) của mọi lớp trong khung đang vẽ.
    pub(super) frame_stops: u64,
    fallbacks: [u64; 3],
    /// Móc test: byte buffer paint tối đa của một lớp thay giới hạn của device (WP-PATH 3.8, ca 31 B / 32 B).
    #[cfg(test)]
    byte_cap_override: Option<u64>,
}

impl PaintState {
    pub(super) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let limits = device.limits();
        Self {
            storage: device_has_fragment_storage(&limits),
            supported: device_supports_paint(&limits),
            byte_cap: layer_byte_cap(&limits),
            format,
            layout: None,
            pipelines: PerSamples::default(),
            path_pipelines: PerSamples::default(),
            frame_stops: 0,
            fallbacks: [0; 3],
            #[cfg(test)]
            byte_cap_override: None,
        }
    }

    /// Device có vẽ được gradient không (`false` ⇒ mọi gradient lùi với `PaintFallback::Unsupported`).
    pub(super) fn supported(&self) -> bool {
        self.supported
    }

    /// Device có storage buffer ở fragment shader không (`false` ⇒ path không vẽ được, kể cả màu đặc: bản ghi nằm trong
    /// buffer paint, WP-PATH 3.8 bước 1). [`Self::supported`] kéo theo cái này; ngược lại thì không (binding nhỏ hơn
    /// gradient lớn nhất: path vẽ được, gradient trên path lùi `Unsupported`).
    pub(super) fn storage(&self) -> bool {
        self.storage
    }

    /// Byte buffer paint tối đa của một lớp.
    pub(super) fn byte_cap(&self) -> u64 {
        #[cfg(test)]
        if let Some(cap) = self.byte_cap_override {
            return cap;
        }
        self.byte_cap
    }

    /// Đặt byte buffer paint tối đa của một lớp thay giới hạn của device (`None`: giới hạn của device; chỉ test).
    #[cfg(test)]
    pub(super) fn set_byte_cap(&mut self, cap: Option<u64>) {
        self.byte_cap_override = cap;
    }

    /// Đầu khung: chưa tải stop nào.
    pub(super) fn begin_frame(&mut self) {
        self.frame_stops = 0;
    }

    /// Đếm một lần lùi.
    pub(super) fn record_fallback(&mut self, reason: PaintFallback) {
        self.fallbacks[reason.index()] += 1;
    }

    /// Số lần lùi (cộng dồn) vì `reason`.
    pub(crate) fn fallbacks(&self, reason: PaintFallback) -> u64 {
        self.fallbacks[reason.index()]
    }

    /// Chụp trước lần dựng đầu của một lớp cần target (WP-LAYER 3.6 (iv), (v); bảng phân loại ở
    /// `gpu/context/replay.rs`). Destructure đầy đủ: thêm trường mà không xếp loại (khôi phục hay giữ) là lỗi biên dịch.
    pub(super) fn replay_mark(&self) -> PaintMark {
        let Self {
            // Khôi phục: stop đã tải của khung (nội dung bị bỏ không tải) và lần lùi theo lý do (góp `drop_mark`).
            frame_stops,
            fallbacks,
            // Giữ: hỗ trợ của device, giới hạn, pipeline và layout tạo lười.
            storage: _,
            supported: _,
            byte_cap: _,
            format: _,
            layout: _,
            pipelines: _,
            path_pipelines: _,
            #[cfg(test)]
                byte_cap_override: _,
        } = self;
        PaintMark {
            frame_stops: *frame_stops,
            fallbacks: *fallbacks,
        }
    }

    /// Trước một lần phát lại: phần khôi phục về `mark`.
    pub(super) fn begin_replay(&mut self, mark: &PaintMark) {
        let PaintMark {
            frame_stops,
            fallbacks,
        } = *mark;
        self.frame_stops = frame_stops;
        self.fallbacks = fallbacks;
    }

    /// Cull sau dựng (WP-LAYER L6): nội dung bị bỏ không được tải, stop của khung về `mark` (như lớp cull trước dựng).
    /// Lần lùi gradient của lần dựng đó giữ: lần dựng là kết quả cuối của lớp.
    pub(super) fn refund_stops(&mut self, mark: &PaintMark) {
        self.frame_stops = mark.frame_stops;
    }

    /// Lượt vẽ vừa gặp lỗi GPU: layout và pipeline tạo trong lượt có thể hỏng, lần vẽ sau tạo lại.
    pub(super) fn distrust(&mut self) {
        self.layout = None;
        self.pipelines = PerSamples::default();
        self.path_pipelines = PerSamples::default();
    }

    /// Tạo biến thể `samples` mẫu của pipeline gradient nếu chưa có (lỗi validation rơi vào error scope của khung như
    /// mọi tài nguyên).
    pub(super) fn ensure_pipeline(&mut self, device: &wgpu::Device, samples: u32) {
        let format = self.format;
        let layout = self
            .layout
            .get_or_insert_with(|| paint_buffer_layout(device));
        self.pipelines.ensure(samples, |samples| {
            create_paint_rect_pipeline(device, format, samples, layout, None)
        });
    }

    /// Tạo biến thể `samples` mẫu của pipeline path nếu chưa có (WP-PATH 3.7), như [`Self::ensure_pipeline`].
    pub(super) fn ensure_path_pipeline(&mut self, device: &wgpu::Device, samples: u32) {
        let format = self.format;
        let layout = self
            .layout
            .get_or_insert_with(|| paint_buffer_layout(device));
        self.path_pipelines.ensure(samples, |samples| {
            create_path_pipeline(device, format, samples, layout, None)
        });
    }

    /// Biến thể `samples` mẫu của pipeline gradient, nếu đã tạo.
    pub(super) fn pipeline(&self, samples: u32) -> Option<&wgpu::RenderPipeline> {
        self.pipelines.get(samples)
    }

    /// Biến thể `samples` mẫu của pipeline path, nếu đã tạo.
    pub(super) fn path_pipeline(&self, samples: u32) -> Option<&wgpu::RenderPipeline> {
        self.path_pipelines.get(samples)
    }

    /// Layout bind group của buffer paint, nếu đã có pipeline nào dùng nó.
    pub(super) fn layout(&self) -> Option<&wgpu::BindGroupLayout> {
        self.layout.as_ref()
    }
}

/// `true` nếu thêm `new_stops` stop vào `frame_stops` (đã tải trong khung) vượt trần của khung.
pub(super) fn exceeds_frame_cap(frame_stops: u64, new_stops: u64) -> bool {
    frame_stops.saturating_add(new_stops) > MAX_FRAME_PAINT_STOPS
}

/// Device có ít nhất một storage buffer ở fragment shader.
pub(super) fn device_has_fragment_storage(limits: &wgpu::Limits) -> bool {
    limits
        .max_storage_buffers_per_shader_stage
        .min(limits.max_storage_buffers_in_fragment_stage)
        >= 1
}

/// Device có vẽ được gradient không: một storage buffer ở fragment shader và binding đủ cho gradient lớn
/// nhất (`16 + 20 · 32` byte).
pub(super) fn device_supports_paint(limits: &wgpu::Limits) -> bool {
    let largest = (HEADER_WORDS + STOP_WORDS * crate::graphics::gradient::MAX_GRADIENT_STOPS) * 4;
    device_has_fragment_storage(limits) && limits.max_storage_buffer_binding_size >= largest as u64
}

/// Byte buffer paint tối đa của một lớp trên device có `limits`.
pub(super) fn layer_byte_cap(limits: &wgpu::Limits) -> u64 {
    limits
        .max_storage_buffer_binding_size
        .min(limits.max_buffer_size)
}

/// Instance (16 từ, 64 B) của hình tô gradient từ instance màu đặc `solid` của cùng hình
/// (`instance::rect_instance`): giữ `rect` (từ 0-3), viền (8-11) và `params` (12-15); từ 4-7 thành
/// `[header_word, stop_count, flags, 0]` (`flags` gồm cờ có viền).
pub(super) fn paint_instance(
    solid: &[f32; crate::resource::FLOATS_PER_QUAD],
    header_word: u32,
    paint: &EncodedPaint<'_>,
    bordered: bool,
) -> [u32; crate::resource::FLOATS_PER_QUAD] {
    let mut words = solid.map(f32::to_bits);
    let flags = paint.flags() | if bordered { FLAG_BORDER } else { 0 };
    words[4..8].copy_from_slice(&[header_word, paint.stop_count(), flags, 0]);
    words
}

/// Ghi các từ `u32` vào `out` dạng little-endian.
pub(super) fn write_words(words: &[u32], out: &mut Vec<u8>) {
    for word in words {
        out.extend_from_slice(&word.to_le_bytes());
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::geometry::{Color, Point};

    fn stop(offset: f32, color: Color) -> GradientStop {
        GradientStop::new(offset, color)
    }

    fn words(bytes: &[u8]) -> Vec<u32> {
        let (chunks, rest) = bytes.as_chunks::<4>();
        assert!(rest.is_empty(), "buffer paint phải là bội của 4 byte");
        chunks.iter().map(|c| u32::from_le_bytes(*c)).collect()
    }

    // ------------------------------------------------------------ mô hình CPU của `fs_paint`

    /// Đọc buffer paint đúng như `paint_rect.wgsl` (cùng thuật toán, `f32`): màu Linear RGB premultiplied
    /// tại tâm pixel `p` (pixel vật lý) cho instance có `header` (từ đầu header) và `flags`.
    fn model(words: &[u32], header: u32, count: u32, flags: u32, p: [f32; 2]) -> [f32; 4] {
        let f = |i: u32| f32::from_bits(words[i as usize]);
        let h = header;
        let mut t = if flags & KIND_RADIAL == 0 {
            (p[0] * f(h) + p[1] * f(h + 1) + f(h + 2)) * f(h + 3)
        } else {
            let (dx, dy) = (p[0] * f(h + 2) - f(h), p[1] * f(h + 2) - f(h + 1));
            (dx * dx + dy * dy).sqrt() * f(h + 3)
        };
        t = match (flags >> 1) & 3 {
            0 => t.clamp(0.0, 1.0),
            1 => t - t.floor(),
            _ => {
                let m = t - 2.0 * (t * 0.5).floor();
                if m > 1.0 { 2.0 - m } else { m }
            }
        };
        let first = h + HEADER_WORDS as u32;
        let count = count.min(32);
        let color = |s: u32| [f(s + 1), f(s + 2), f(s + 3), f(s + 4)];
        if t < f(first) {
            return color(first);
        }
        let mut next = 1;
        for i in 1..count {
            if f(first + i * STOP_WORDS as u32) > t {
                break;
            }
            next = i + 1;
        }
        if next >= count {
            return color(first + (count - 1) * STOP_WORDS as u32);
        }
        let a = first + (next - 1) * STOP_WORDS as u32;
        let b = first + next * STOP_WORDS as u32;
        let fraction = (t - f(a)) / (f(b) - f(a));
        let (ca, cb) = (color(a), color(b));
        std::array::from_fn(|i| ca[i] + (cb[i] - ca[i]) * fraction)
    }

    // ------------------------------------------------------------ byte chính xác

    #[test]
    fn linear_gradient_encodes_header_and_stops_exactly() {
        let red = Color::rgb(1.0, 0.0, 0.0);
        let half_blue = Color::new(0.0, 0.0, 1.0, 0.5);
        let g = LinearGradient::new(
            Point::new(10.0, 0.0),
            Point::new(30.0, 0.0),
            vec![stop(0.0, red), stop(1.0, half_blue)],
            Spread::Clamp,
        )
        .expect("gradient");
        let paint = Paint::Linear(g);
        let encoded = encode(&paint, 2.0).expect("gradient");
        assert_eq!(encoded.bytes(), 16 + 2 * 20);
        assert_eq!(encoded.flags(), 0);
        let mut layer = PaintLayer::default();
        assert_eq!(layer.push(&encoded), 0);
        assert_eq!(layer.len(), 56);
        // A = d / (scale · |d|²) = (20, 0) / (2 · 400) = (0,025; 0); t0 = −dot(start, d)/|d|² = −200/400;
        // hình học thường nên không chia (k = 1).
        let expected: Vec<u32> = [
            0.025_f32, 0.0, -0.5, 1.0, // header
            0.0, 1.0, 0.0, 0.0, 1.0, // stop 0: đỏ đặc
            1.0, 0.0, 0.0, 0.5, 0.5, // stop 1: xanh nửa trong suốt, premultiplied
        ]
        .iter()
        .map(|v| v.to_bits())
        .collect();
        assert_eq!(words(&layer.bytes), expected);
        // Little-endian: byte đầu của 0,025 là byte thấp.
        assert_eq!(&layer.bytes[0..4], &0.025_f32.to_bits().to_le_bytes());
    }

    #[test]
    fn radial_gradient_encodes_center_and_inverse_radius_in_pixels() {
        let g = RadialGradient::new(
            Point::new(20.0, 12.0),
            8.0,
            vec![stop(0.0, Color::WHITE), stop(1.0, Color::BLACK)],
            Spread::Reflect,
        )
        .expect("gradient");
        let paint = Paint::Radial(g);
        let encoded = encode(&paint, 1.5).expect("gradient");
        assert_eq!(encoded.flags(), KIND_RADIAL | 2 << 1);
        let mut layer = PaintLayer::default();
        layer.push(&encoded);
        let w = words(&layer.bytes);
        // Tâm nhỏ: `s = 1`, `k = 1 / r`.
        assert_eq!(
            &w[0..4],
            &[30.0_f32, 18.0, 1.0, 1.0 / 12.0].map(f32::to_bits)
        );
        assert_eq!(w.len(), 4 + 2 * 5);
    }

    /// Tâm và bán kính cùng rất lớn: tâm, pixel và `1 / r` được chia/nhân cùng một luỹ thừa của 2, không
    /// kẹp riêng tâm (kẹp riêng làm `t ≈ 1e-7` thay vì `10` ở ca dưới).
    #[test]
    fn huge_radial_center_is_scaled_with_the_radius() {
        let g = RadialGradient::new(
            Point::new(1e20, -3e19),
            1e19,
            vec![stop(0.0, Color::WHITE), stop(1.0, Color::BLACK)],
            Spread::Clamp,
        )
        .expect("gradient");
        let paint = Paint::Radial(g);
        let h = encode(&paint, 2.0)
            .expect("gradient")
            .key
            .header
            .map(f32::from_bits);
        // |Cx| = 2e20 px ∈ (2^67, 2^68] ⇒ m = 68 − 60 = 8. Số dựng là `f32` (1e19 không đúng bằng 1e19).
        let wide = |v: f32| f64::from(v) * 2.0;
        assert_eq!(h[2], 2f32.powi(-8));
        assert_eq!(h[0], (wide(1e20) / 256.0) as f32);
        assert_eq!(h[1], (wide(-3e19) / 256.0) as f32);
        assert_eq!(h[3], (256.0 / wide(1e19)) as f32);
        // Ở pixel (0,5; 0,5): t = |p·s − C'|·k ≈ |C| / r = √(1e40 + 9e38) / 1e19 ≈ 10,44.
        let (dx, dy) = (0.5 * h[2] - h[0], 0.5 * h[2] - h[1]);
        let t = (dx * dx + dy * dy).sqrt() * h[3];
        assert!((t - 10.440_307).abs() < 1e-5, "t {t}");
    }

    #[test]
    fn repeat_and_reflect_reduce_the_offset_to_one_period() {
        let make = |spread| {
            Paint::Linear(
                LinearGradient::new(
                    Point::new(1000.25, 0.0),
                    Point::new(1001.25, 0.0),
                    vec![stop(0.0, Color::BLACK), stop(1.0, Color::WHITE)],
                    spread,
                )
                .expect("gradient"),
            )
        };
        let t0 = |spread| f32::from_bits(encode(&make(spread), 1.0).expect("g").key.header[2]);
        assert_eq!(t0(Spread::Clamp), -1000.25);
        // −1000,25 = −1001 + 0,75 = −1002 + 1,75.
        assert_eq!(t0(Spread::Repeat), 0.75);
        assert_eq!(t0(Spread::Reflect), 1.75);
    }

    #[test]
    fn solid_paint_is_not_encoded() {
        assert!(encode(&Paint::Solid(Color::WHITE), 1.0).is_none());
    }

    #[test]
    fn headers_stay_finite_for_extreme_geometry() {
        let stops = || vec![stop(0.0, Color::BLACK), stop(1.0, Color::WHITE)];
        let far_linear = LinearGradient::new(
            // Xa gốc nhất mà `|d|²` vẫn hữu hạn trong `f32` (`d` phải lớn hơn ulp của toạ độ).
            Point::new(-1e25, 1e25),
            Point::new(-1e25 + 4e18, 1e25),
            stops(),
            Spread::Repeat,
        )
        .expect("far linear");
        let wide = LinearGradient::new(
            Point::new(-1e18, 0.0),
            Point::new(1e18, 3.0),
            stops(),
            Spread::Repeat,
        )
        .expect("wide");
        let short = LinearGradient::new(
            Point::new(0.0, 0.0),
            Point::new(1e-18, 0.0),
            stops(),
            Spread::Reflect,
        )
        .expect("short");
        let far = |spread| {
            RadialGradient::new(Point::new(-f32::MAX, f32::MAX), 1e-30, stops(), spread)
                .expect("far")
        };
        let huge = RadialGradient::new(Point::new(0.0, 0.0), f32::MAX, stops(), Spread::Clamp)
            .expect("huge");
        let paints: Vec<Paint> = vec![
            far_linear.into(),
            wide.into(),
            short.into(),
            far(Spread::Clamp).into(),
            far(Spread::Repeat).into(),
            far(Spread::Reflect).into(),
            huge.into(),
        ];
        for paint in &paints {
            for scale in [1e-30, 0.5, 1.0, 3.0, 1e30] {
                let encoded = encode(paint, scale).expect("gradient");
                for bits in encoded.key.header {
                    assert!(f32::from_bits(bits).is_finite(), "{paint:?} {scale}");
                }
                let mut layer = PaintLayer::default();
                let header = layer.push(&encoded);
                for p in [[0.5, 0.5], [32767.5, 32767.5]] {
                    let c = model(
                        &words(&layer.bytes),
                        header,
                        encoded.stop_count(),
                        encoded.flags(),
                        p,
                    );
                    assert!(c.iter().all(|v| v.is_finite()), "{paint:?} {scale} {p:?}");
                }
            }
        }
    }

    // ------------------------------------------------------------ dedupe và trần

    #[test]
    fn dedupe_needs_the_same_arc_and_the_same_geometry() {
        let stops = vec![stop(0.0, Color::BLACK), stop(1.0, Color::WHITE)];
        let g = LinearGradient::new(
            Point::new(0.0, 0.0),
            Point::new(10.0, 0.0),
            stops.clone(),
            Spread::Clamp,
        )
        .expect("gradient");
        let shared = Arc::new(Paint::Linear(g.clone()));
        let same_arc = Arc::clone(&shared);
        let same_table = Paint::Linear(g.clone()); // clone: cùng Arc bảng stop
        let moved = Paint::Linear(
            LinearGradient::new(
                Point::new(5.0, 0.0),
                Point::new(15.0, 0.0),
                stops.clone(),
                Spread::Clamp,
            )
            .expect("gradient"),
        );
        let equal_content = Paint::Linear(
            LinearGradient::new(
                Point::new(0.0, 0.0),
                Point::new(10.0, 0.0),
                stops,
                Spread::Clamp,
            )
            .expect("gradient"),
        );
        let mut layer = PaintLayer::default();
        let first = encode(&shared, 1.0).expect("g");
        assert_eq!(layer.find(&first), None);
        let header = layer.push(&first);
        assert_eq!(
            layer.find(&encode(&same_arc, 1.0).expect("g")),
            Some(header)
        );
        assert_eq!(
            layer.find(&encode(&same_table, 1.0).expect("g")),
            Some(header)
        );
        // Cùng Arc bảng stop nhưng khác hình học (`start` dời): không gộp.
        let moved_table = Paint::Linear(
            LinearGradient::new(
                Point::new(5.0, 0.0),
                Point::new(15.0, 0.0),
                g.stops().to_vec(),
                Spread::Clamp,
            )
            .expect("g"),
        );
        assert_eq!(layer.find(&encode(&moved, 1.0).expect("g")), None);
        assert_eq!(layer.find(&encode(&moved_table, 1.0).expect("g")), None);
        // Cùng nội dung, Arc khác: không gộp (khoá là con trỏ).
        assert_eq!(layer.find(&encode(&equal_content, 1.0).expect("g")), None);
        // Cùng Arc, khác scale (hình học pixel khác): không gộp.
        assert_eq!(layer.find(&encode(&shared, 2.0).expect("g")), None);
        assert_eq!(layer.len(), 56, "dedupe không ghi thêm byte");
    }

    #[test]
    fn frame_cap_allows_exactly_the_cap() {
        assert!(!exceeds_frame_cap(0, MAX_FRAME_PAINT_STOPS));
        assert!(!exceeds_frame_cap(MAX_FRAME_PAINT_STOPS - 32, 32));
        assert!(exceeds_frame_cap(MAX_FRAME_PAINT_STOPS, 1));
        assert!(exceeds_frame_cap(MAX_FRAME_PAINT_STOPS - 31, 32));
        assert!(exceeds_frame_cap(u64::MAX, 2));
    }

    #[test]
    fn memory_is_twenty_bytes_per_stop_plus_sixteen_per_gradient() {
        let mut layer = PaintLayer::default();
        for i in 0..1_000 {
            let stops = (0..8).map(|s| stop(s as f32 / 7.0, Color::WHITE)).collect();
            let g = LinearGradient::new(
                Point::new(i as f32, 0.0),
                Point::new(i as f32 + 10.0, 0.0),
                stops,
                Spread::Clamp,
            )
            .expect("gradient");
            let paint = Paint::Linear(g);
            let encoded = encode(&paint, 1.0).expect("g");
            assert_eq!(encoded.bytes(), 16 + 8 * 20);
            layer.push(&encoded);
        }
        assert_eq!(layer.len(), 176_000);
    }

    #[test]
    fn empty_layer_does_not_allocate() {
        let layer = PaintLayer::default();
        assert_eq!((layer.bytes.capacity(), layer.index.capacity()), (0, 0));
    }

    #[test]
    fn device_support_needs_a_fragment_storage_buffer() {
        let default = wgpu::Limits::default();
        assert!(device_supports_paint(&default));
        let none = wgpu::Limits {
            max_storage_buffers_per_shader_stage: 0,
            max_storage_buffers_in_fragment_stage: 0,
            ..wgpu::Limits::default()
        };
        assert!(!device_supports_paint(&none));
        assert!(!device_supports_paint(&wgpu::Limits {
            max_storage_buffers_in_fragment_stage: 0,
            ..wgpu::Limits::default()
        }));
        assert!(!device_supports_paint(&wgpu::Limits {
            max_storage_buffer_binding_size: 16 + 20 * 32 - 1,
            ..wgpu::Limits::default()
        }));
        assert!(device_supports_paint(&wgpu::Limits {
            max_storage_buffer_binding_size: 16 + 20 * 32,
            ..wgpu::Limits::default()
        }));
        assert_eq!(layer_byte_cap(&default), 128 << 20);
    }

    #[test]
    fn paint_instance_keeps_geometry_and_border_and_sets_the_paint_words() {
        let solid: [f32; 16] = std::array::from_fn(|i| i as f32 + 0.5);
        let g = Paint::Radial(
            RadialGradient::new(
                Point::new(0.0, 0.0),
                1.0,
                vec![
                    stop(0.0, Color::BLACK),
                    stop(0.5, Color::WHITE),
                    stop(1.0, Color::BLACK),
                ],
                Spread::Repeat,
            )
            .expect("g"),
        );
        let encoded = encode(&g, 1.0).expect("g");
        let words = paint_instance(&solid, 44, &encoded, true);
        for i in (0..4).chain(8..16) {
            assert_eq!(words[i], solid[i].to_bits(), "từ {i}");
        }
        assert_eq!(
            &words[4..8],
            &[44, 3, KIND_RADIAL | 1 << 1 | FLAG_BORDER, 0]
        );
        let plain = paint_instance(&solid, 0, &encoded, false);
        assert_eq!(plain[6], KIND_RADIAL | 1 << 1);
        let mut bytes = Vec::new();
        write_words(&plain, &mut bytes);
        assert_eq!(bytes.len(), crate::resource::BYTES_PER_QUAD);
    }

    // ------------------------------------------------------------ mô hình đọc buffer so với `sample`

    /// PRNG tất định (xorshift64*), không phụ thuộc crate ngoài.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
        }

        fn unit(&mut self) -> f32 {
            (self.next() >> 40) as f32 / (1u64 << 24) as f32
        }

        fn range(&mut self, lo: f32, hi: f32) -> f32 {
            lo + (hi - lo) * self.unit()
        }

        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }
    }

    fn srgb8(linear: f32) -> u8 {
        let l = linear.clamp(0.0, 1.0);
        let s = if l <= 0.003_130_8 {
            l * 12.92
        } else {
            1.055 * l.powf(1.0 / 2.4) - 0.055
        };
        (s * 255.0).round() as u8
    }

    /// Như golden CPU: màu premultiplied trên nền 0,1 sRGB (Linear 0,0100), mã hoá sRGB 8 bit; kèm alpha.
    fn composite(c: [f32; 4]) -> [u8; 4] {
        let bg = 0.010_022_825;
        [
            srgb8(c[0] + bg * (1.0 - c[3])),
            srgb8(c[1] + bg * (1.0 - c[3])),
            srgb8(c[2] + bg * (1.0 - c[3])),
            (c[3].clamp(0.0, 1.0) * 255.0).round() as u8,
        ]
    }

    fn random_stops(rng: &mut Rng) -> Vec<GradientStop> {
        let n = 2 + rng.below(31) as usize;
        let mut offsets: Vec<f32> = match rng.below(4) {
            // Dồn ở đầu hoặc cuối.
            0 => (0..n).map(|_| rng.range(0.0, 0.1)).collect(),
            1 => (0..n).map(|_| rng.range(0.9, 1.0)).collect(),
            _ => (0..n).map(|_| rng.unit()).collect(),
        };
        offsets.sort_by(f32::total_cmp);
        // Khoảng cách giữa hai offset kề nhau: 0 (chuyển cứng) hoặc >= 0,05 (độ dốc màu <= 20 mỗi đơn vị
        // `t`, để sai số `t` của `f32`, vài `1e-5`, không bị phóng đại quá dung sai). Offset bị đẩy quá 1
        // thì kẹp về 1 (thành chuyển cứng ở đầu cuối).
        for i in 1..n {
            if rng.below(5) == 0 {
                offsets[i] = offsets[i - 1];
            } else if offsets[i] - offsets[i - 1] < 0.05 {
                offsets[i] = (offsets[i - 1] + 0.05).min(1.0);
            }
        }
        offsets
            .into_iter()
            .map(|offset| {
                let alpha = if rng.below(3) == 0 { rng.unit() } else { 1.0 };
                stop(
                    offset,
                    Color::new(rng.unit(), rng.unit(), rng.unit(), alpha),
                )
            })
            .collect()
    }

    /// `t` chính xác (`f64`) của `paint` tại điểm `p` (dp) và các điểm gián đoạn của màu theo `t`.
    fn exact_t(paint: &Paint, p: [f64; 2]) -> f64 {
        match paint {
            Paint::Linear(g) => {
                let (sx, sy) = (f64::from(g.start().x), f64::from(g.start().y));
                let (dx, dy) = (f64::from(g.end().x) - sx, f64::from(g.end().y) - sy);
                ((p[0] - sx) * dx + (p[1] - sy) * dy) / (dx * dx + dy * dy)
            }
            Paint::Radial(g) => {
                (p[0] - f64::from(g.center().x)).hypot(p[1] - f64::from(g.center().y))
                    / f64::from(g.radius())
            }
            Paint::Solid(_) => unreachable!(),
        }
    }

    /// Khoảng cách theo `t` tới điểm gián đoạn gần nhất: chuyển cứng (hai stop trùng offset, đo trên `t`
    /// sau `Repeat`/`Reflect`) và chỗ nối của `Repeat` (`t` nguyên).
    fn distance_to_discontinuity(t: f64, stops: &[GradientStop], spread: Spread) -> f64 {
        let mut best = f64::INFINITY;
        if spread == Spread::Repeat {
            best = best.min((t - t.round()).abs());
        }
        // `Clamp`: ngoài `[0, 1]` màu không đổi (đầu mút), nên chuyển cứng ở offset 0 hay 1 chỉ là điểm
        // gián đoạn khi `t` chưa kẹp ở gần nó; dùng `t` chưa kẹp.
        let local = match spread {
            Spread::Clamp => t,
            Spread::Repeat => t - t.floor(),
            Spread::Reflect => {
                let m = t.rem_euclid(2.0);
                if m > 1.0 { 2.0 - m } else { m }
            }
        };
        for pair in stops.windows(2) {
            if pair[0].offset == pair[1].offset {
                best = best.min((local - f64::from(pair[0].offset)).abs());
            }
        }
        best
    }

    /// 4.1: mô hình đọc buffer (thuật toán của `fs_paint`, `f32`, đọc đúng mảng do bộ mã hoá sinh) khớp
    /// `sample` trong 3/255 (hợp lên nền như golden) trên 2.000 ca ngẫu nhiên × 8 điểm, trong miền chính
    /// xác: điểm ở pixel vật lý `[0, 4096)`, `|t| <= 9`. Điểm sát điểm gián đoạn (`< 1e-4 · (1 + |t|)`
    /// theo `t`) bị loại và đếm; phải < 1 %.
    #[test]
    fn buffer_model_matches_cpu_sample_on_random_cases() {
        const SEED: u64 = 0x5eed_0019_67ad_0001;
        const CASES: usize = 2_000;
        const POINTS: usize = 8;
        let mut rng = Rng(SEED);
        let (mut compared, mut excluded) = (0usize, 0usize);
        for case in 0..CASES {
            let scale = [1.0_f32, 1.25, 1.5, 2.0][case % 4];
            let spread = [Spread::Clamp, Spread::Repeat, Spread::Reflect][rng.below(3) as usize];
            let stops = random_stops(&mut rng);
            // Gốc gradient quanh giữa vùng `[0, 2048)` dp; điểm lấy quanh gradient để `|t| <= 9`.
            let origin = Point::new(rng.range(900.0, 1100.0), rng.range(900.0, 1100.0));
            let radial = rng.below(2) == 1;
            let length = if radial {
                rng.range(5.0, 300.0)
            } else {
                rng.range(10.0, 100.0)
            };
            let angle = rng.range(0.0, std::f32::consts::TAU);
            let axis = (angle.cos(), angle.sin());
            let paint = if radial {
                RadialGradient::new(origin, length, stops.clone(), spread).map(Paint::Radial)
            } else {
                let end = Point::new(origin.x + length * axis.0, origin.y + length * axis.1);
                LinearGradient::new(origin, end, stops.clone(), spread).map(Paint::Linear)
            }
            .expect("gradient hợp lệ");
            let encoded = encode(&paint, scale).expect("gradient");
            let mut layer = PaintLayer::default();
            // Gradient khác ghi trước để header không ở từ 0.
            let filler = Paint::Linear(
                LinearGradient::new(
                    Point::new(0.0, 0.0),
                    Point::new(1.0, 0.0),
                    vec![stop(0.0, Color::BLACK), stop(1.0, Color::WHITE)],
                    Spread::Clamp,
                )
                .expect("g"),
            );
            layer.push(&encode(&filler, scale).expect("g"));
            let header = layer.push(&encoded);
            let words = words(&layer.bytes);
            for _ in 0..POINTS {
                // Dọc trục `u` chu kỳ (−8..9 với tuyến tính, 0..8 với xuyên tâm, khoảng cách <= 800 dp),
                // lệch ngang `w` dp; rồi bắt về tâm pixel vật lý.
                let (u, w) = if radial {
                    (rng.range(0.0, 8.0_f32.min(800.0 / length)), 0.0)
                } else {
                    (rng.range(-8.0, 9.0), rng.range(-200.0, 200.0))
                };
                // Xuyên tâm: mỗi điểm một hướng.
                let dir = if radial {
                    let a = rng.range(0.0, std::f32::consts::TAU);
                    (a.cos(), a.sin())
                } else {
                    axis
                };
                let along = u * length;
                let at = [
                    origin.x + along * dir.0 - w * dir.1,
                    origin.y + along * dir.1 + w * dir.0,
                ];
                let px = [(at[0] * scale).floor() + 0.5, (at[1] * scale).floor() + 0.5];
                assert!(px.iter().all(|v| (0.0..4096.0).contains(v)), "{px:?}");
                let dp = [px[0] / scale, px[1] / scale];
                let t = exact_t(&paint, [f64::from(dp[0]), f64::from(dp[1])]);
                if distance_to_discontinuity(t, &stops, spread) < 1e-4 * (1.0 + t.abs()) {
                    excluded += 1;
                    continue;
                }
                compared += 1;
                let gpu = model(&words, header, encoded.stop_count(), encoded.flags(), px);
                let cpu = match &paint {
                    Paint::Linear(g) => g.sample(Point::new(dp[0], dp[1])),
                    Paint::Radial(g) => g.sample(Point::new(dp[0], dp[1])),
                    Paint::Solid(_) => unreachable!(),
                };
                let (a, b) = (composite(gpu), composite(cpu));
                let diff = a
                    .iter()
                    .zip(b)
                    .map(|(x, y)| x.abs_diff(y))
                    .max()
                    .unwrap_or(0);
                assert!(
                    diff <= 3,
                    "seed {SEED:#x} ca {case} điểm {px:?} (scale {scale}, t {t}): model {gpu:?} → \
                     {a:?}, sample {cpu:?} → {b:?}; paint {paint:?}"
                );
            }
        }
        let total = compared + excluded;
        eprintln!("MEASURED paint model: {compared} điểm so, {excluded} loại (gần điểm gián đoạn)");
        assert!(
            excluded * 100 < total,
            "loại {excluded}/{total} điểm, phải < 1 %"
        );
    }

    // ------------------------------------------------------------ path (WP-PATH b2)

    #[test]
    fn path_record_is_eight_words_after_the_gradient() {
        let g = Paint::Linear(
            LinearGradient::new(
                Point::new(0.0, 0.0),
                Point::new(10.0, 0.0),
                vec![stop(0.0, Color::BLACK), stop(1.0, Color::WHITE)],
                Spread::Repeat,
            )
            .expect("g"),
        );
        let mut layer = PaintLayer::default();
        let encoded = encode(&g, 1.0).expect("g");
        let header = layer.push(&encoded);
        let solid = layer.push_record([0.25, 0.5, 0.125, 0.5], None);
        let shaded = layer.push_record([1.0, 0.0, 0.0, 1.0], Some((header, &encoded)));
        let w = words(&layer.bytes);
        assert_eq!(solid as usize, HEADER_WORDS + 2 * STOP_WORDS);
        assert_eq!(shaded, solid + 8);
        assert_eq!(w.len(), shaded as usize + 8);
        let f = |i: u32| f32::from_bits(w[i as usize]);
        assert_eq!(
            [f(solid), f(solid + 1), f(solid + 2), f(solid + 3)],
            [0.25, 0.5, 0.125, 0.5]
        );
        assert_eq!(
            &w[solid as usize + 4..solid as usize + 8],
            &[0, 0, 0, RECORD_SOLID]
        );
        assert_eq!(
            &w[shaded as usize + 4..shaded as usize + 8],
            &[header, 2, encoded.flags(), RECORD_GRADIENT]
        );
    }

    /// Gradient của path dịch theo `offset` (3.8): mô hình đọc buffer tại pixel `p` khớp `sample` của gradient gốc
    /// tại `p / scale − offset` trong 3/255, trên 1.000 ca ngẫu nhiên × 8 điểm; với `offset = 0` header trùng từng
    /// bit với `encode`.
    #[test]
    fn translated_gradient_header_matches_a_translated_gradient() {
        const SEED: u64 = 0x5eed_0b2a_7a45_0001;
        let mut rng = Rng(SEED);
        let (mut compared, mut excluded) = (0usize, 0usize);
        for case in 0..1_000 {
            let scale = [1.0_f32, 1.25, 1.5, 2.0][case % 4];
            let spread = [Spread::Clamp, Spread::Repeat, Spread::Reflect][rng.below(3) as usize];
            let stops = random_stops(&mut rng);
            // Gốc đủ xa trục để mọi điểm thử (gốc ± 1,5 × 200 ± 150) có pixel dương.
            let origin = Point::new(rng.range(500.0, 900.0), rng.range(500.0, 900.0));
            let offset = Point::new(rng.range(-150.0, 150.0), rng.range(-150.0, 150.0));
            let radial = rng.below(2) == 1;
            let length = rng.range(10.0, 200.0);
            let angle = rng.range(0.0, std::f32::consts::TAU);
            let paint = if radial {
                RadialGradient::new(origin, length, stops.clone(), spread).map(Paint::Radial)
            } else {
                let end = Point::new(
                    origin.x + length * angle.cos(),
                    origin.y + length * angle.sin(),
                );
                LinearGradient::new(origin, end, stops.clone(), spread).map(Paint::Linear)
            }
            .expect("gradient hợp lệ");
            // `offset = 0`: đúng từng bit như `encode`.
            let plain = encode(&paint, scale).expect("g");
            let zero =
                encode_translated(&paint, scale, Point::new(0.0, 0.0), Place::IDENTITY).expect("g");
            assert_eq!(zero.key, plain.key, "ca {case}");
            let encoded = encode_translated(&paint, scale, offset, Place::IDENTITY).expect("g");
            let mut layer = PaintLayer::default();
            let header = layer.push(&encoded);
            let words = words(&layer.bytes);
            for _ in 0..8 {
                // Điểm quanh gradient (hệ path), dời theo `offset`, bắt về tâm pixel vật lý.
                let at = [
                    origin.x + rng.range(-1.5, 1.5) * length + offset.x,
                    origin.y + rng.range(-1.5, 1.5) * length + offset.y,
                ];
                let px = [(at[0] * scale).floor() + 0.5, (at[1] * scale).floor() + 0.5];
                assert!(px.iter().all(|v| (0.0..4096.0).contains(v)), "{px:?}");
                let local = [
                    f64::from(px[0]) / f64::from(scale) - f64::from(offset.x),
                    f64::from(px[1]) / f64::from(scale) - f64::from(offset.y),
                ];
                let t = exact_t(&paint, local);
                if distance_to_discontinuity(t, &stops, spread) < 1e-4 * (1.0 + t.abs()) {
                    excluded += 1;
                    continue;
                }
                compared += 1;
                let gpu = model(&words, header, encoded.stop_count(), encoded.flags(), px);
                let p = Point::new(local[0] as f32, local[1] as f32);
                let cpu = match &paint {
                    Paint::Linear(g) => g.sample(p),
                    Paint::Radial(g) => g.sample(p),
                    Paint::Solid(_) => unreachable!(),
                };
                let diff = composite(gpu)
                    .iter()
                    .zip(composite(cpu))
                    .map(|(x, y)| x.abs_diff(y))
                    .max()
                    .unwrap_or(0);
                assert!(
                    diff <= 3,
                    "seed {SEED:#x} ca {case} điểm {px:?} offset {offset:?} (t {t}): {gpu:?} / {cpu:?}"
                );
            }
        }
        eprintln!("MEASURED translated paint: {compared} điểm so, {excluded} loại");
        assert!(excluded * 100 < compared + excluded);
    }

    // ------------------------------------------------------------ hình học lớn

    /// Buffer của một lớp như bộ vẽ ghi: một gradient đệm rồi `paint` (header không ở từ 0).
    struct Layer {
        words: Vec<u32>,
        header: u32,
        count: u32,
        flags: u32,
    }

    fn layer_of(paint: &Paint, scale: f32) -> Layer {
        let filler = Paint::Linear(
            LinearGradient::new(
                Point::new(0.0, 0.0),
                Point::new(1.0, 0.0),
                vec![stop(0.0, Color::BLACK), stop(1.0, Color::WHITE)],
                Spread::Clamp,
            )
            .expect("g"),
        );
        let encoded = encode(paint, scale).expect("gradient");
        let mut layer = PaintLayer::default();
        layer.push(&encode(&filler, scale).expect("g"));
        let header = layer.push(&encoded);
        Layer {
            words: words(&layer.bytes),
            header,
            count: encoded.stop_count(),
            flags: encoded.flags(),
        }
    }

    /// Lệch lớn nhất mỗi kênh (hợp lên nền như golden) giữa mô hình đọc buffer tại tâm pixel `px` và
    /// `sample` tại cùng điểm đổi về dp (`px / scale`, `f32` như golden).
    fn model_diff(paint: &Paint, layer: &Layer, scale: f32, px: [f32; 2]) -> u8 {
        let gpu = model(&layer.words, layer.header, layer.count, layer.flags, px);
        let dp = Point::new(px[0] / scale, px[1] / scale);
        let cpu = match paint {
            Paint::Linear(g) => g.sample(dp),
            Paint::Radial(g) => g.sample(dp),
            Paint::Solid(_) => unreachable!(),
        };
        composite(gpu)
            .iter()
            .zip(composite(cpu))
            .map(|(x, y)| x.abs_diff(y))
            .max()
            .unwrap_or(0)
    }

    fn spread_of(paint: &Paint) -> (Spread, &[GradientStop]) {
        match paint {
            Paint::Linear(g) => (g.spread(), g.stops()),
            Paint::Radial(g) => (g.spread(), g.stops()),
            Paint::Solid(_) => unreachable!(),
        }
    }

    /// 64 tâm pixel rải trên `[0, 4096)²` px.
    fn grid_points() -> impl Iterator<Item = [f32; 2]> {
        (0..64).map(|i| {
            let (col, row) = ((i % 8) as f32, (i / 8) as f32);
            [col * 511.0 + 3.5, row * 509.0 + 5.5]
        })
    }

    /// Bốn stop không trùng offset, màu và alpha khác nhau (đầu mút khác hẳn nhau).
    fn smooth_stops() -> Vec<GradientStop> {
        vec![
            stop(0.0, Color::new(0.9, 0.1, 0.1, 1.0)),
            stop(0.3, Color::new(0.1, 0.8, 0.2, 0.6)),
            stop(0.7, Color::new(0.2, 0.3, 0.9, 1.0)),
            stop(1.0, Color::new(0.95, 0.9, 0.1, 0.8)),
        ]
    }

    /// Tâm VÀ bán kính cùng lớn (các cặp của review grad-r1 và vài cặp `t` không nguyên để `Repeat` có điểm
    /// so), điểm đầu xa của gradient tuyến tính dài, ba spread, bốn scale, 64 điểm trên `[0, 4096)²` px: mô
    /// hình đọc buffer khớp `sample` ≤ 3/255. Gồm `Clamp` ngoài bán kính (`t ≈ 10`, `5`) và trong bán kính
    /// (`t ≈ 0,33`). Chỉ loại điểm sát chỗ nối `Repeat` (không có chuyển cứng); ca `t` nguyên (`1e20/1e19`…)
    /// nằm trên chỗ nối ở mọi điểm nên `Repeat` của chúng bị loại hết, đếm riêng. Kẹp tâm riêng (bản cũ) cho
    /// `t ≈ 1e-7` ở `1e20/1e19` `Clamp`, tức stop đầu thay stop cuối: test này đỏ.
    #[test]
    fn large_center_and_radius_match_cpu_sample() {
        let radial_cases: [((f32, f32), f32); 10] = [
            ((1e20, 0.0), 1e19),
            ((1e20, 0.0), 2e19),
            ((1e12, 0.0), 1e11),
            ((1e6, 0.0), 1e5),
            ((1e20, -7e19), 3e19),
            ((-1e12, 4e11), 3e11),
            ((1e6, 2.5e5), 1.3e5),
            ((0.0, -1e12), 4e11),
            ((1e20, 0.0), 3e20),
            ((1e12, 0.0), 2.5e12),
        ];
        // `|end − start|` < 1,8e19 (`LinearGradient::new` đòi `|d|²` hữu hạn trong `f32`).
        let linear_cases: [((f32, f32), (f32, f32)); 3] = [
            ((1e20, 0.0), (8.5e19, 0.0)),
            ((-1e12, 5e11), (-7e11, 4e11)),
            ((1e6, 2e5), (8.8e5, 2e5)),
        ];
        let mut paints = Vec::new();
        for spread in [Spread::Clamp, Spread::Repeat, Spread::Reflect] {
            for ((x, y), r) in radial_cases {
                paints.push(Paint::Radial(
                    RadialGradient::new(Point::new(x, y), r, smooth_stops(), spread)
                        .expect("gradient"),
                ));
            }
            for ((sx, sy), (ex, ey)) in linear_cases {
                paints.push(Paint::Linear(
                    LinearGradient::new(
                        Point::new(sx, sy),
                        Point::new(ex, ey),
                        smooth_stops(),
                        spread,
                    )
                    .expect("gradient"),
                ));
            }
        }
        let (mut compared, mut excluded, mut worst) = (0usize, 0usize, 0u8);
        for paint in &paints {
            let (spread, stops) = spread_of(paint);
            for scale in [1.0_f32, 1.25, 1.5, 2.0] {
                let layer = layer_of(paint, scale);
                for px in grid_points() {
                    let dp = [f64::from(px[0] / scale), f64::from(px[1] / scale)];
                    let t = exact_t(paint, dp);
                    assert!(t.abs() <= 11.0, "{paint:?} t {t}");
                    if distance_to_discontinuity(t, stops, spread) < 1e-4 * (1.0 + t.abs()) {
                        assert_eq!(spread, Spread::Repeat, "chỉ chỗ nối `Repeat` bị loại");
                        excluded += 1;
                        continue;
                    }
                    compared += 1;
                    let diff = model_diff(paint, &layer, scale, px);
                    worst = worst.max(diff);
                    assert!(
                        diff <= 3,
                        "{px:?} scale {scale} t {t}: lệch {diff}/255; paint {paint:?}"
                    );
                }
            }
        }
        eprintln!(
            "MEASURED large geometry: {compared} điểm so, {excluded} loại (chỗ nối Repeat), lệch tối đa \
             {worst}/255"
        );
        // 13 hình × 3 spread × 4 scale × 64 điểm; loại: `Repeat` của 3 ca `t` nguyên (768) và phần
        // `t` gần 10 của `1e6/1e5`.
        assert_eq!(compared + excluded, 13 * 3 * 4 * 64);
        assert!(compared >= 9_000, "so {compared}");
    }

    /// Hình học cực đoan (ngoài miền sai số) vẫn cho đúng đầu mút của `Clamp`, như `sample`: hướng gradient
    /// ngắn ở scale rất nhỏ (bản cũ kẹp riêng `Ax`, `Ay` về `±2^100` làm xoay đường `t = 0`), tâm và bán kính
    /// lớn ở scale rất lớn (tâm vượt `2^40` px), bán kính `1e-30` (thừa số `k` chạm trần). Mọi tâm pixel ở
    /// đây cách đường/điểm `t = 0` ít nhất 0,2 px, nên màu là stop đầu hay stop cuối, không mơ hồ.
    #[test]
    fn huge_geometry_keeps_the_clamp_end() {
        let ends = || vec![stop(0.0, Color::BLACK), stop(1.0, Color::WHITE)];
        let cases: [(Paint, f32); 4] = [
            // `A ≈ (4e32, −2e32)` px⁻¹, đường `t = 0`: `2x = y` qua gốc.
            (
                Paint::Linear(
                    LinearGradient::new(
                        Point::new(0.0, 0.0),
                        Point::new(2e-3, -1e-3),
                        ends(),
                        Spread::Clamp,
                    )
                    .expect("g"),
                ),
                1e-30,
            ),
            // Tâm 1e50 px, bán kính 1e49 px: `t ≈ 10` (ngoài bán kính).
            (
                Paint::Radial(
                    RadialGradient::new(Point::new(1e20, 0.0), 1e19, ends(), Spread::Clamp)
                        .expect("g"),
                ),
                1e30,
            ),
            // Cùng tâm, bán kính lớn hơn khoảng cách: `t ≈ 0,5` (trong bán kính).
            (
                Paint::Radial(
                    RadialGradient::new(Point::new(1e20, 0.0), 2e20, ends(), Spread::Clamp)
                        .expect("g"),
                ),
                1e30,
            ),
            // Bán kính 1e-30 px: `k` chạm trần, mọi pixel ngoài bán kính.
            (
                Paint::Radial(
                    RadialGradient::new(Point::new(100.3, 50.7), 1e-30, ends(), Spread::Clamp)
                        .expect("g"),
                ),
                1.0,
            ),
        ];
        let mut compared = 0;
        for (paint, scale) in &cases {
            let layer = layer_of(paint, *scale);
            for px in grid_points().chain([[0.5, 0.5], [1.5, 0.5], [0.5, 1.5], [100.5, 50.5]]) {
                let diff = model_diff(paint, &layer, *scale, px);
                assert!(
                    diff <= 3,
                    "{px:?} scale {scale}: lệch {diff}/255; {paint:?}"
                );
                compared += 1;
            }
        }
        assert_eq!(compared, 4 * 68);
    }

    /// Như `buffer_model_matches_cpu_sample_on_random_cases`, nhưng gốc gradient (điểm đầu, tâm) xa gốc toạ
    /// độ: `|O|` log-đều trong `[1e3, 1e20]` dp (tuyến tính `[1e3, 1e19]`), hướng bất kỳ (phần lớn ngoài
    /// đích); chiều dài/bán kính `L = |O| / ρ`, `ρ` đều trong `[0,2; 9]` (tuyến tính: `L <= 1e19`); điểm đều
    /// trên `[0, 4096)²` px. Điểm có `|t| > 9` không so (đếm); điểm sát điểm gián đoạn loại như ca gần (đếm,
    /// < 2 %).
    #[test]
    fn buffer_model_matches_cpu_sample_far_from_the_origin() {
        const SEED: u64 = 0x5eed_0019_67ad_0002;
        const CASES: usize = 2_000;
        const POINTS: usize = 8;
        let mut rng = Rng(SEED);
        let (mut compared, mut excluded, mut outside, mut worst) = (0usize, 0usize, 0usize, 0u8);
        for case in 0..CASES {
            let scale = [1.0_f32, 1.25, 1.5, 2.0][case % 4];
            let spread = [Spread::Clamp, Spread::Repeat, Spread::Reflect][rng.below(3) as usize];
            let stops = random_stops(&mut rng);
            let radial = rng.below(2) == 1;
            // `LinearGradient::new` đòi `|d|²` hữu hạn trong `f32` (`|d| < 1,8e19`): gốc tới 1e19 dp và
            // `L <= 1e19` với tuyến tính, tới 1e20 dp với xuyên tâm.
            let top = if radial { 20.0 } else { 19.0 };
            let distance = 10f32.powf(rng.range(3.0, top));
            let angle = rng.range(0.0, std::f32::consts::TAU);
            let origin = Point::new(distance * angle.cos(), distance * angle.sin());
            let min_ratio = if radial {
                0.2
            } else {
                (distance / 1e19).max(0.2)
            };
            let length = distance / rng.range(min_ratio, 9.0);
            let paint = if radial {
                RadialGradient::new(origin, length, stops.clone(), spread).map(Paint::Radial)
            } else {
                let axis = rng.range(0.0, std::f32::consts::TAU);
                let end = Point::new(
                    origin.x + length * axis.cos(),
                    origin.y + length * axis.sin(),
                );
                LinearGradient::new(origin, end, stops.clone(), spread).map(Paint::Linear)
            }
            .expect("gradient hợp lệ");
            let layer = layer_of(&paint, scale);
            for _ in 0..POINTS {
                let px = [
                    rng.range(0.0, 4095.0).floor() + 0.5,
                    rng.range(0.0, 4095.0).floor() + 0.5,
                ];
                let t = exact_t(&paint, [f64::from(px[0] / scale), f64::from(px[1] / scale)]);
                if t.abs() > 9.0 {
                    outside += 1;
                    continue;
                }
                if distance_to_discontinuity(t, &stops, spread) < 1e-4 * (1.0 + t.abs()) {
                    excluded += 1;
                    continue;
                }
                compared += 1;
                let diff = model_diff(&paint, &layer, scale, px);
                worst = worst.max(diff);
                assert!(
                    diff <= 3,
                    "seed {SEED:#x} ca {case} điểm {px:?} (scale {scale}, t {t}): lệch {diff}/255; \
                     paint {paint:?}"
                );
            }
        }
        eprintln!(
            "MEASURED paint model far: {compared} điểm so, {excluded} loại (gần điểm gián đoạn), \
             {outside} ngoài |t| <= 9, lệch tối đa {worst}/255"
        );
        let total = compared + excluded;
        assert!(
            excluded * 50 < total,
            "loại {excluded}/{total} điểm, phải < 2 %"
        );
        assert!(compared >= 12_000, "so {compared}");
    }
}
