//! Tham chiếu CPU của `Backdrop` (WP-BACKDROP 6.2; chỉ test, không thuộc API, không gọi mã nào của `gpu/`). Viết từ
//! **văn bản** kế hoạch (3.3–3.8) và ADR 0019. Phần mờ và target nội dung dùng lại `blur_ref`.
//!
//! # (d) Kế hoạch
//! [`composite_box`], [`capture`], [`read_rule`], [`level`], [`ranks`], [`plan`]. Thang H-K viết theo thủ tục
//! **liệt kê**: lập danh sách mọi tổ hợp (backdrop chạy hay lùi, số bước nội dung bỏ, nấc) theo thứ tự ưu tiên rồi lấy
//! tổ hợp đầu tiên vừa; không theo vòng lặp của 3.8.
//!
//! Tham chiếu và mã sản phẩm của bước này cùng một người viết (kế hoạch 5.2 muốn hai người), nên ca số cố định của kế
//! hoạch được ghim riêng ở test của hai phía.

use super::blur_ref::{self, Demand, IRect, StepPx};

// ---------------------------------------------------------------- (d): kế hoạch

/// Số backdrop được thử mỗi khung (ADR 0019 QĐ-8).
pub(crate) const MAX_BACKDROPS: usize = 8;

/// `Ŝ` (hay `G_P`): giao của hộp hình, clip tổ tiên và đích.
pub(crate) fn composite_box(shape: &IRect, clip: &IRect, dst: &IRect) -> Option<IRect> {
    shape.intersect(clip)?.intersect(dst)
}

/// `A = align8(Ŝ ⊕ r)`, lưới neo gốc khung.
pub(crate) fn capture(shape: &IRect, sigma: f64) -> IRect {
    let r = if sigma < blur_ref::SIGMA_IDENTITY_PX {
        0
    } else {
        blur_ref::reach(sigma)
    };
    let grown = IRect::new(shape.x0 - r, shape.y0 - r, shape.x1 + r, shape.y1 + r);
    blur_ref::align8(grown, [0, 0])
}

/// `read_P(q)`: texel của target gốc, hoặc `None` (trong suốt).
pub(crate) fn read_rule(q: [i64; 2], region: &IRect, target: &IRect) -> Option<[i64; 2]> {
    let nearest = |v: i64, lo: i64, hi: i64| if v < lo { lo } else { v.min(hi - 1) };
    let x = nearest(q[0], region.x0, region.x1);
    let y = nearest(q[1], region.y0, region.y1);
    let inside = x >= target.x0 && x < target.x1 && y >= target.y0 && y < target.y1;
    inside.then_some([x - target.x0, y - target.y0])
}

/// Một nấc của phần backdrop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Level {
    /// Bậc; 0 khi không mờ.
    pub(crate) divisor: u32,
    /// Cạnh dài nhất của target mờ; 0 khi không mờ.
    pub(crate) side: i64,
    /// `4·|Ŝ| + 8·|A|/d²`.
    pub(crate) bytes: u64,
    /// Số pass hiệu ứng.
    pub(crate) passes: u32,
    /// Số nấc đã hạ.
    pub(crate) degraded: u32,
}

/// Phần backdrop ở nấc `k` (bảng P-K).
pub(crate) fn level(shape: &IRect, sigma: f64, k: u32) -> Level {
    let copy = 4 * (shape.width() * shape.height()) as u64;
    if sigma < blur_ref::SIGMA_IDENTITY_PX {
        return Level {
            divisor: 0,
            side: 0,
            bytes: copy,
            passes: 0,
            degraded: 0,
        };
    }
    let full = blur_ref::d_sigma(sigma);
    let divisor = (full * 2_u32.pow(k)).min(8);
    let a = capture(shape, sigma);
    let d = i64::from(divisor);
    Level {
        divisor,
        side: a.width().max(a.height()) / d,
        bytes: copy + (8 * a.width() * a.height() / (d * d)) as u64,
        passes: if divisor == 1 { 2 } else { 3 },
        degraded: (divisor / full).trailing_zeros(),
    }
}

/// Lớp thứ `i` (thứ tự tiền tố) được thử hay không: đủ điều kiện và có ít hơn [`MAX_BACKDROPS`] lớp đủ điều kiện đứng
/// trước.
pub(crate) fn ranks(eligible: &[bool]) -> Vec<bool> {
    (0..eligible.len())
        .map(|i| {
            let before = eligible[..i].iter().filter(|e| **e).count();
            eligible[i] && before < MAX_BACKDROPS
        })
        .collect()
}

/// Kết cục của một lớp backdrop không bị cull.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Plan {
    /// `None`: lùi cả lớp. Bên trong: bậc backdrop (`None`: lùi đặc hoặc `Ŝ = ∅`) và bậc các bước nội dung còn chạy.
    pub(crate) running: Option<(Option<u32>, Vec<u32>)>,
    /// Byte target và uniform.
    pub(crate) demand: Demand,
    /// `effect_passes`.
    pub(crate) effect_passes: u32,
    /// `effects_degraded`.
    pub(crate) degraded: u32,
    /// `effects_skipped`.
    pub(crate) skipped: u32,
}

/// Giới hạn của device: cạnh texture lớn nhất và stride ô uniform.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Limits {
    /// `max_texture_dimension_2d`.
    pub(crate) max_dim: i64,
    /// Stride ô uniform.
    pub(crate) stride: u64,
}

/// Thang H-K bằng liệt kê. `shape` là `Ŝ`; `capture` là được thử chạy thật; `content` là `T` và `E*`.
pub(crate) fn plan(
    shape: Option<&IRect>,
    sigma: f64,
    capture: bool,
    content: Option<(&IRect, &[StepPx])>,
    limits: Limits,
    fits: impl Fn(Demand) -> bool,
) -> Plan {
    let chain = content.map_or(&[][..], |(_, chain)| chain);
    let n = chain.len();
    let backdrop = u32::from(shape.is_some());
    let whole = Plan {
        running: None,
        demand: Demand {
            gpu: 0,
            instance: 0,
        },
        effect_passes: 0,
        degraded: 0,
        skipped: 1 + backdrop + n as u32,
    };
    if content.is_some_and(|(t, _)| t.width().max(t.height()) > limits.max_dim) {
        return whole;
    }
    // (backdrop chạy, số bước nội dung bỏ, nấc) theo thứ tự ưu tiên.
    let run = (0..4).map(|k| (true, 0, k));
    let solid = (0..=n).flat_map(|dropped| (0..4).map(move |k| (false, dropped, k)));
    run.filter(|_| capture)
        .chain(solid)
        .filter_map(|(running, dropped, k)| {
            let part = match shape {
                Some(s) if running => Some(level(s, sigma, k)),
                None if running => return None,
                _ => None,
            };
            if part.is_some_and(|p| p.side > limits.max_dim) {
                return None;
            }
            let steps: Vec<(StepPx, u32)> = chain[..n - dropped]
                .iter()
                .map(|s| (*s, s.level(k)))
                .collect();
            let own = content.map_or(0, |(t, _)| {
                blur_ref::target_bytes(t.width() as u64, t.height() as u64, &steps)
            });
            let effect_passes = blur_ref::plan_passes(&steps) + part.map_or(0, |p| p.passes);
            let lowered: u32 = steps
                .iter()
                .map(|(s, d)| (d / s.full_level()).trailing_zeros())
                .sum();
            Some(Plan {
                running: Some((
                    part.map(|p| p.divisor),
                    steps.iter().map(|(_, d)| *d).collect(),
                )),
                demand: Demand {
                    gpu: own + part.map_or(0, |p| p.bytes),
                    instance: u64::from(effect_passes + 1) * limits.stride,
                },
                effect_passes,
                degraded: lowered + part.map_or(0, |p| p.degraded),
                skipped: dropped as u32 + if part.is_none() { backdrop } else { 0 },
            })
        })
        .find(|p| fits(p.demand))
        .unwrap_or(whole)
}
