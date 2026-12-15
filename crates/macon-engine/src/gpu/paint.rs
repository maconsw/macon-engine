//! Buffer paint của gradient (WP-GRAD): mã hoá gradient của hình chữ nhật thành mảng `u32` mà fragment
//! shader `paint_rect.wgsl` đọc (storage buffer chỉ đọc), dedupe trong một lớp, trần stop của khung và lý
//! do lùi.
//!
//! # Bố cục (mảng `u32`, little-endian, số thực là bit của `f32`)
//! - Header 4 từ. Tuyến tính: `Ax, Ay, t0, 0` với `t = dot(p, A) + t0`; xuyên tâm: `Cx, Cy, inv_r, 0` với
//!   `t = length(p − C) · inv_r`. `p` là tâm pixel ở pixel vật lý của lớp (`@builtin(position).xy`).
//! - Sau header, mỗi stop 5 từ: `offset, r, g, b, a`, màu Linear RGB premultiplied lấy nguyên từ bảng stop
//!   (cùng số [`LinearGradient::sample`]/[`RadialGradient::sample`] dùng).
//!
//! Một gradient `n` stop chiếm `16 + 20n` byte. Instance của hình (64 B như hình tô đặc) mang chỉ số từ
//! đầu header, số stop và cờ (loại, spread, có viền); xem [`paint_instance`].
//!
//! # Header tính trên CPU bằng `f64`
//! Tuyến tính: `A = d / (scale · |d|²)`, `t0 = −dot(start, d) / |d|²` (`d = end − start`, dp). `Repeat` và
//! `Reflect` rút `t0` về một chu kỳ (`mod 1`, `mod 2`) để `f32` giữ đúng pha; `|t0| ≥ 2^53` cho pha 0 như
//! `sample`. Xuyên tâm: `C = center · scale`, `inv_r = 1 / (radius · scale)`. Mọi số được kẹp để hữu hạn
//! trong `f32` (`A`, `t0` trong `±2^100`, tâm trong `±2^40`, `inv_r <= 2^80`), nên shader không ra NaN
//! hay vô cực với `p` trong đích. Miền đã kiểm (sai số ≤ 3/255 so với `sample`): pixel trong 4096 px vật
//! lý đầu, `|t| <= 9`, gradient dài từ 10 dp (mô hình ngẫu nhiên) và các ô golden. Sai số của `t` tỉ lệ với
//! độ lớn của các số trung gian `dot(p, A)` và `t0` (không chỉ với `|t|`): gradient rất ngắn đặt xa gốc
//! toạ độ của lớp lệch nhiều hơn. Ngoài miền màu vẫn hữu hạn, `Clamp` cho đúng màu đầu mút,
//! `Repeat`/`Reflect` cho một màu của gradient (không hứa đúng pha).

use std::collections::HashMap;

use crate::graphics::gradient::{GradientStop, LinearGradient, Paint, RadialGradient, Spread};

use super::pipeline::{PaintPipeline, create_paint_rect_pipeline};

/// Trần tổng số stop **mới tải** (gradient đã dedupe không cộng) của mọi lớp trong một khung. Gradient làm
/// tổng vượt trần đi phương án lùi (`fill`), theo thứ tự vẽ.
pub(super) const MAX_FRAME_PAINT_STOPS: u64 = 65_536;
/// Từ (`u32`) của header một gradient.
pub(super) const HEADER_WORDS: usize = 4;
/// Từ (`u32`) của một stop.
pub(super) const STOP_WORDS: usize = 5;

/// Kẹp các số của header tuyến tính để `f32` hữu hạn: `|dot(p, A)| <= 2 · 2^15 · 2^100` và `|t0| <= 2^100`.
const HEADER_LIMIT: f64 = 1.267_650_600_228_229_4e30; // 2^100
/// Kẹp toạ độ tâm (pixel) của gradient xuyên tâm.
const CENTER_LIMIT: f64 = 1_099_511_627_776.0; // 2^40
/// Kẹp `inv_r`: `|p − C| <= 2^41` nên `t <= 2^121`, hữu hạn trong `f32` (kể cả qua `Repeat`/`Reflect`).
const INV_RADIUS_LIMIT: f64 = 1.208_925_819_614_629_2e24; // 2^80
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
/// sang pixel của lớp). Hai gradient cùng nội dung ở hai `Arc` khác nhau KHÔNG gộp.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct PaintKey {
    table: usize,
    flags: u32,
    header: [u32; HEADER_WORDS],
}

/// Một gradient đã quy về pixel vật lý của lớp, chờ ghi vào buffer paint.
#[derive(Debug)]
pub(super) struct EncodedPaint<'a> {
    key: PaintKey,
    stops: &'a [GradientStop],
    colors: &'a [[f32; 4]],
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

/// `v` kẹp vào `±limit` rồi đổi `f32` (`v` luôn hữu hạn ở đây).
fn clamped(v: f64, limit: f64) -> f32 {
    v.clamp(-limit, limit) as f32
}

/// Pha của `t` theo chu kỳ `period` (như `gradient::apply_spread`): `|t| >= 2^53` cho 0.
fn phase(t: f64, period: f64) -> f64 {
    if t.abs() >= PHASE_LIMIT {
        0.0
    } else {
        t.rem_euclid(period)
    }
}

fn linear_header(g: &LinearGradient, scale: f64) -> [f32; HEADER_WORDS] {
    let (sx, sy) = (f64::from(g.start().x), f64::from(g.start().y));
    let dx = f64::from(g.end().x) - sx;
    let dy = f64::from(g.end().y) - sy;
    // `LinearGradient::new` từ chối `|d|² = 0` (và tràn) ở `f32`, nên ở `f64` càng dương.
    let length_squared = dx * dx + dy * dy;
    let t0 = -(sx * dx + sy * dy) / length_squared;
    let t0 = match g.spread() {
        Spread::Clamp => t0.clamp(-HEADER_LIMIT, HEADER_LIMIT),
        Spread::Repeat => phase(t0, 1.0),
        Spread::Reflect => phase(t0, 2.0),
    };
    let per_px = scale * length_squared;
    [
        clamped(dx / per_px, HEADER_LIMIT),
        clamped(dy / per_px, HEADER_LIMIT),
        t0 as f32,
        0.0,
    ]
}

fn radial_header(g: &RadialGradient, scale: f64) -> [f32; HEADER_WORDS] {
    let inv_r = (1.0 / (f64::from(g.radius()) * scale)).min(INV_RADIUS_LIMIT);
    [
        clamped(f64::from(g.center().x) * scale, CENTER_LIMIT),
        clamped(f64::from(g.center().y) * scale, CENTER_LIMIT),
        inv_r as f32,
        0.0,
    ]
}

/// Quy gradient `paint` về pixel vật lý của lớp (`scale` = pixel/dp, hữu hạn và dương). `None` với
/// `Paint::Solid` (bộ vẽ coi như `fill`).
pub(super) fn encode(paint: &Paint, scale: f32) -> Option<EncodedPaint<'_>> {
    let scale = f64::from(scale);
    let (header, flags, table, stops, colors) = match paint {
        Paint::Solid(_) => return None,
        Paint::Linear(g) => (
            linear_header(g, scale),
            spread_bits(g.spread()) << 1,
            g.table_id(),
            g.stops(),
            g.premultiplied(),
        ),
        Paint::Radial(g) => (
            radial_header(g, scale),
            KIND_RADIAL | spread_bits(g.spread()) << 1,
            g.table_id(),
            g.stops(),
            g.premultiplied(),
        ),
    };
    Some(EncodedPaint {
        key: PaintKey {
            table,
            flags,
            header: header.map(f32::to_bits),
        },
        stops,
        colors,
    })
}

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
        for (stop, color) in paint.stops.iter().zip(paint.colors) {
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
}

/// Trạng thái gradient của một bộ vẽ: hỗ trợ của device (đọc một lần khi tạo), pipeline (tạo lười ở hình
/// gradient đầu tiên được vẽ), stop đã tải trong khung đang vẽ và bộ đếm lùi theo lý do (cộng dồn).
pub(super) struct PaintState {
    supported: bool,
    byte_cap: u64,
    format: wgpu::TextureFormat,
    pipeline: Option<PaintPipeline>,
    /// Stop đã tải (sau dedupe) của mọi lớp trong khung đang vẽ.
    pub(super) frame_stops: u64,
    fallbacks: [u64; 3],
}

impl PaintState {
    pub(super) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let limits = device.limits();
        Self {
            supported: device_supports_paint(&limits),
            byte_cap: layer_byte_cap(&limits),
            format,
            pipeline: None,
            frame_stops: 0,
            fallbacks: [0; 3],
        }
    }

    /// Device có vẽ được gradient không (`false` ⇒ mọi gradient lùi với `PaintFallback::Unsupported`).
    pub(super) fn supported(&self) -> bool {
        self.supported
    }

    /// Byte buffer paint tối đa của một lớp.
    pub(super) fn byte_cap(&self) -> u64 {
        self.byte_cap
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

    /// Tạo pipeline nếu chưa có (lỗi validation rơi vào error scope của khung như mọi tài nguyên).
    pub(super) fn ensure_pipeline(&mut self, device: &wgpu::Device) {
        if self.pipeline.is_none() {
            self.pipeline = Some(create_paint_rect_pipeline(device, self.format));
        }
    }

    /// Pipeline, nếu đã tạo.
    pub(super) fn pipeline(&self) -> Option<&PaintPipeline> {
        self.pipeline.as_ref()
    }
}

/// `true` nếu thêm `new_stops` stop vào `frame_stops` (đã tải trong khung) vượt trần của khung.
pub(super) fn exceeds_frame_cap(frame_stops: u64, new_stops: u64) -> bool {
    frame_stops.saturating_add(new_stops) > MAX_FRAME_PAINT_STOPS
}

/// Device có vẽ được gradient không: một storage buffer ở fragment shader và binding đủ cho gradient lớn
/// nhất (`16 + 20 · 32` byte).
pub(super) fn device_supports_paint(limits: &wgpu::Limits) -> bool {
    let largest = (HEADER_WORDS + STOP_WORDS * crate::graphics::gradient::MAX_GRADIENT_STOPS) * 4;
    limits
        .max_storage_buffers_per_shader_stage
        .min(limits.max_storage_buffers_in_fragment_stage)
        >= 1
        && limits.max_storage_buffer_binding_size >= largest as u64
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
            p[0] * f(h) + p[1] * f(h + 1) + f(h + 2)
        } else {
            let (dx, dy) = (p[0] - f(h), p[1] - f(h + 1));
            (dx * dx + dy * dy).sqrt() * f(h + 2)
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
        // A = d / (scale · |d|²) = (20, 0) / (2 · 400) = (0,025; 0); t0 = −dot(start, d)/|d|² = −200/400.
        let expected: Vec<u32> = [
            0.025_f32, 0.0, -0.5, 0.0, // header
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
        assert_eq!(
            &w[0..4],
            &[30.0_f32, 18.0, 1.0 / 12.0, 0.0].map(f32::to_bits)
        );
        assert_eq!(w.len(), 4 + 2 * 5);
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
            for scale in [0.5, 1.0, 3.0] {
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
}
