//! Dựng tham chiếu và so của Oracle 1 (WP-PATH b7, 6.1, 3.14): list của một lần vẽ, scissor và vùng lọt của clip, lớp
//! đặt trên đích theo mô hình cắt của adapter, tham chiếu `path_ref::Frame` theo thứ tự list, và phép so G-1/G-2/G-4.

use super::*;
use crate::offscreen::msaa_random_tests::length_px;

/// List của một lần vẽ: mỗi ca theo thứ tự, lớp theo thứ tự (`copies` lần mỗi lớp), trong chuỗi clip của ca.
pub(super) fn batch_list(cases: &[Case]) -> DisplayList {
    let mut list = DisplayList::new();
    for case in cases {
        let mut content = DisplayList::new();
        for layer in &case.layers {
            for _ in 0..layer.copies {
                content.push_path(layer.primitive());
            }
        }
        let Some((outer, inner)) = case.clips.split_first() else {
            for p in content.iter() {
                let Primitive::Path(p) = p else {
                    unreachable!()
                };
                list.push_path(p.clone());
            }
            continue;
        };
        for r in inner.iter().rev() {
            let mut wrapped = DisplayList::new();
            wrapped.push_clip(ClipGroup::new(ClipShape::Rect(*r), content).expect("clip"));
            content = wrapped;
        }
        list.push_clip(ClipGroup::new(ClipShape::Rect(*outer), content).expect("clip"));
    }
    list
}

/// Scissor (pixel `[x0, x1) × [y0, y1)`) của chuỗi clip `chain` trên đích `size`: mỗi hình như `gpu/clip.rs`
/// `PixelRect::from_clip` (gốc làm tròn, cỡ như `physical_size`), giao dần từ cả đích; `None` khi rỗng.
pub(super) fn scissor(chain: &[Rect], scale: f32, (width, height): (u32, u32)) -> Option<[i64; 4]> {
    chain
        .iter()
        .try_fold([0, 0, i64::from(width), i64::from(height)], |acc, r| {
            let x0 = (r.origin.x * scale).round() as i64;
            let y0 = (r.origin.y * scale).round() as i64;
            let w = length_px(r.size.width, scale);
            let h = length_px(r.size.height, scale);
            let b = [
                acc[0].max(x0),
                acc[1].max(y0),
                acc[2].min(x0 + w),
                acc[3].min(y0 + h),
            ];
            (b[0] < b[2] && b[1] < b[3]).then_some(b)
        })
}

/// Vùng trừ ở 4 mẫu trên adapter lọt scissor (WP-MSAA 3.9, như `msaa_random_tests::leak_zone`): hàng kề trên và cột
/// kề trái (kể cả góc) của mỗi scissor, trong đích.
pub(super) fn leak_zone(scissors: &[[i64; 4]], (width, height): (u32, u32)) -> Vec<bool> {
    let mut zone = vec![false; width as usize * height as usize];
    let mut mark = |x: i64, y: i64| {
        if (0..i64::from(width)).contains(&x) && (0..i64::from(height)).contains(&y) {
            zone[(y * i64::from(width) + x) as usize] = true;
        }
    };
    for &[x0, y0, x1, y1] in scissors {
        for x in x0 - 1..x1 {
            mark(x, y0 - 1);
        }
        for y in y0 - 1..y1 {
            mark(x0 - 1, y);
        }
    }
    zone
}

/// Lưới cache của `layer` ở `scale` (tolerance hiệu lực của bộ vẽ, pixel, `offset = 0`).
pub(super) fn mesh_for(layer: &Layer, scale: f32) -> Result<Mesh, Error> {
    let tolerance = effective_tolerance(layer.path.pixel_extent(scale));
    match layer.style {
        PathStyle::Fill(rule) => layer.path.fill_mesh(rule, scale, tolerance),
        PathStyle::Stroke(stroke) => layer.path.stroke_mesh(&stroke, scale, tolerance),
    }
}

/// Một lớp hợp lệ đặt trên đích: lưới dịch theo `offset` như bộ vẽ, nguồn màu, số lần vẽ, scissor của ca (`None`: rỗng)
/// và ô của ca.
pub(super) struct Placed {
    pub(super) slot: usize,
    pub(super) raster: Raster,
    pub(super) color: Color,
    pub(super) paint: Option<Paint>,
    pub(super) offset: Point,
    pub(super) copies: usize,
    pub(super) scissor: Option<[i64; 4]>,
}

/// Lớp hợp lệ của `cases` trên đích, raster theo mô hình cắt `clipping` của adapter ([`leaving::clipping_on`]).
pub(super) fn place(
    cases: &[Case],
    scale: f32,
    target: Target,
    clipping: path_ref::Clipping,
) -> Vec<Placed> {
    let mut placed = Vec::new();
    for case in cases {
        let scissor = scissor(&case.clips, scale, (target.width, target.height));
        for layer in case.layers.iter().filter(|l| l.valid) {
            let mesh = mesh_for(layer, scale).unwrap_or_else(|e| {
                panic!(
                    "seed 0x{SEED:x}: lớp hợp lệ không có lưới ({e}): {}",
                    case.describe()
                )
            });
            placed.push(Placed {
                slot: case.slot(),
                raster: path_ref::path_raster_clipped(&mesh, layer.offset, scale, target, clipping),
                color: layer.color,
                paint: layer.paint.clone(),
                offset: layer.offset,
                copies: layer.copies,
                scissor,
            });
        }
    }
    placed
}

/// Tham chiếu của một lần vẽ ở một chế độ.
pub(super) struct Reference {
    pub(super) frame: Frame,
    pub(super) mode: Mode,
    /// Bề rộng đích (pixel).
    pub(super) width: usize,
    /// Pixel gần điểm gián đoạn của gradient mà một lớp phủ trong scissor của nó (G-4).
    pub(super) gradient: Vec<bool>,
    /// Bit `1 << ô` của mọi ca có mẫu phủ pixel trong scissor của ca.
    pub(super) owners: Vec<u8>,
    /// Số lần trộn hiệu lực của từng mẫu, chỉ trong scissor, đếm lại từ lớp alpha 1 như `Frame::draw`.
    pub(super) blends: Vec<u16>,
    /// `(mẫu không chắc, mẫu cách cạnh biên ≤ 1 px)` của từng ô, trong scissor của ca. Mỗi mẫu đếm một lần dù nhiều lớp
    /// của ca cùng đánh dấu nó (hợp theo mẫu như mặt nạ của `Frame`, review pathb7-r3 mục 7).
    pub(super) uncertain: [(usize, usize); PER_RENDER],
}

/// Vẽ `placed` theo thứ tự vào tham chiếu `mode`, mỗi lớp dưới scissor của ca (`Frame::draw_scissored`). Clip: nguồn
/// ngoài scissor là `[0; 4]` (premultiplied trong suốt): `mid`/`lo`/`hi` của mẫu đó không đổi, nhưng `Frame` vẫn đếm nó
/// là một lần trộn; vì vậy số lần trộn dùng để nhận nhờ khoảng trộn đếm lại riêng ở [`Reference::blends`], chỉ trong
/// scissor ([`judge`]). Mẫu không chắc và mẫu gần cạnh biên của lớp chỉ vào mặt nạ của `Frame` trong scissor của lớp:
/// cạnh không chắc ở chỗ lớp bị cắt không loại pixel của lớp khác.
pub(super) fn reference(placed: &[Placed], scale: f32, target: Target, mode: Mode) -> Reference {
    let background = golden_cpu::composite([0.0; 4], BACKGROUND);
    let mut frame = Frame::new(target, mode, background);
    let (n, width) = (mode.count(), target.width as usize);
    let mut gradient = vec![false; target.pixels()];
    let owners = RefCell::new(vec![0_u8; target.pixels()]);
    let mut blends = vec![0_u16; target.pixels() * n];
    let mut uncertain = [(0, 0); PER_RENDER];
    // Mặt nạ `(không chắc, gần cạnh biên)` theo mẫu của từng ô: hợp mọi lớp của ca (như `Frame::draw_scissored` hợp bằng
    // OR) rồi mới đếm, để mẫu thuộc nhiều lớp không bị đếm trùng.
    let mut masks: Vec<Option<(Vec<bool>, Vec<bool>)>> = vec![None; PER_RENDER];
    for p in placed {
        let Some(s) = p.scissor else { continue };
        let inside = |x: u32, y: u32| {
            let (x, y) = (i64::from(x), i64::from(y));
            s[0] <= x && x < s[2] && s[1] <= y && y < s[3]
        };
        let source = path_ref::path_source(p.color, p.paint.as_ref(), scale, p.offset);
        let bit = 1_u8 << p.slot;
        let first = |x: u32, y: u32| {
            if !inside(x, y) {
                return [0.0; 4];
            }
            owners.borrow_mut()[y as usize * width + x as usize] |= bit;
            source(x, y)
        };
        // Dưới scissor: nguồn và mặt nạ không chắc/gần cạnh biên ngoài scissor không vào ảnh (`Frame::draw_scissored`).
        frame.draw_scissored(&p.raster, &first, s);
        for _ in 1..p.copies {
            frame.draw_scissored(&p.raster, &source, s);
        }
        let copies = u16::try_from(p.copies).unwrap_or(u16::MAX);
        p.raster.for_each_cover(mode, |_, x, y, i| {
            if !inside(x, y) {
                return;
            }
            let k = (y as usize * width + x as usize) * n + i;
            blends[k] = if source(x, y)[3] >= 1.0 {
                1
            } else {
                blends[k].saturating_add(copies)
            };
            if let Some(paint) = &p.paint
                && path_ref::near_discontinuity(
                    paint,
                    path_ref::centre_in_path(x, y, scale, p.offset),
                )
            {
                gradient[y as usize * width + x as usize] = true;
            }
        });
        let u = p.raster.uncertainty(mode);
        let (unsure, near) = masks[p.slot].get_or_insert_with(|| {
            (
                vec![false; target.pixels() * n],
                vec![false; target.pixels() * n],
            )
        });
        for y in s[1]..s[3] {
            for x in s[0]..s[2] {
                for i in 0..n {
                    let k = (y as usize * width + x as usize) * n + i;
                    unsure[k] |= u.uncertain[k];
                    near[k] |= u.near[k];
                }
            }
        }
    }
    for (count, mask) in uncertain.iter_mut().zip(&masks) {
        if let Some((unsure, near)) = mask {
            let set = |m: &[bool]| m.iter().filter(|&&v| v).count();
            *count = (set(unsure), set(near));
        }
    }
    Reference {
        frame,
        mode,
        width,
        gradient,
        owners: owners.into_inner(),
        blends,
        uncertain,
    }
}

/// Kết quả so một ảnh GPU với tham chiếu (G-1/G-2/G-4 của 6.1).
#[derive(Debug, Default)]
pub(super) struct Judged {
    pub(super) comparison: Comparison,
    /// Pixel bị loại (mẫu không chắc ∪ gần gián đoạn gradient ∪ vùng trừ lọt scissor).
    pub(super) excluded: Vec<bool>,
    /// Số pixel của từng mặt nạ (có thể chồng nhau): mẫu không chắc, gradient, vùng trừ.
    pub(super) uncertain_px: usize,
    pub(super) gradient_px: usize,
    pub(super) leak_px: usize,
    /// `(x, y, GPU, tham chiếu)` ngoài dung sai: của `Frame::compare_masked`, cộng pixel `Frame` nhận nhờ khoảng trộn
    /// mà không mẫu nào nhận quá 2 lần trộn hiệu lực (lần "trộn" trong suốt ngoài scissor không tính).
    pub(super) failures: Vec<(u32, u32, [u8; 4], [u8; 4])>,
    /// Pixel chỉ qua nhờ khoảng trộn (đã kiểm lại như trên).
    pub(super) interval_only: usize,
}

/// So ảnh `gpu` với `reference`: `Frame::compare_masked` với mặt nạ gradient ∪ `leak`, rồi kiểm lại mọi pixel mà nó
/// nhận nhờ khoảng trộn bằng số lần trộn hiệu lực [`Reference::blends`].
pub(super) fn judge(reference: &Reference, gpu: &[[u8; 4]], leak: &[bool]) -> Judged {
    let frame = &reference.frame;
    let width = reference.width;
    let skip: Vec<bool> = reference
        .gradient
        .iter()
        .zip(leak)
        .map(|(&g, &l)| g || l)
        .collect();
    let c = frame.compare_masked(gpu, &skip);
    let failed: std::collections::BTreeSet<(u32, u32)> =
        c.failures.iter().map(|f| (f.0, f.1)).collect();
    let image = frame.image();
    let n = reference.mode.count();
    let mut out = Judged {
        failures: c.failures.clone(),
        interval_only: c.interval_only,
        excluded: vec![false; gpu.len()],
        ..Judged::default()
    };
    for (i, (&got, &want)) in gpu.iter().zip(&image).enumerate() {
        let (x, y) = ((i % width) as u32, (i / width) as u32);
        let uncertain = frame.pixel_uncertain(x, y);
        out.uncertain_px += usize::from(uncertain);
        out.gradient_px += usize::from(reference.gradient[i]);
        out.leak_px += usize::from(leak[i]);
        out.excluded[i] = uncertain || skip[i];
        if out.excluded[i]
            || max_diff(got, want) <= path_ref::PIXEL_TOLERANCE
            || failed.contains(&(x, y))
        {
            continue;
        }
        // `Frame` đã nhận pixel này nhờ khoảng trộn: chỉ đúng khi có mẫu nhận > 2 lần trộn hiệu lực.
        let many = reference.blends[i * n..(i + 1) * n]
            .iter()
            .any(|&b| b > path_ref::MAX_BLENDS_AT_TOLERANCE);
        if !many {
            out.interval_only -= 1;
            out.failures.push((x, y, got, want));
        }
    }
    out.comparison = c;
    out
}
