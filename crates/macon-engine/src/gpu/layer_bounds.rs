//! Lượt biên của lớp (WP-LAYER 3.6, C-L9): biên nội dung bảo thủ của một display list, tính trên CPU trước khi dựng
//! instance hay cấp target, cùng hộp pixel và lớp của hình lớp. Kết quả là [`ContentBounds`] của bảng D-L
//! (`gpu/layer_decide.rs`): `E_p` (biên đã chứng minh), `E_t` (ước lượng chữ) và cờ có chữ.
//!
//! Quy tắc theo loại lá (toạ độ khung, pixel, mỗi lá cắt theo clip của nó):
//! - rect: hộp phủ của hình, tức các pixel mà độ phủ SDF của `rect.wgsl` (`clamp(0,5 − d)`) có thể khác 0:
//!   `[floor(x), ceil(x + w))` mỗi trục. Không nới vòng khử răng cưa 1 px của quad (pixel ở đó cách mép ≥ 0,5 px nên
//!   độ phủ 0) và không nới lề damage: mép nguyên pixel cho đúng hộp của hình (số của kế hoạch: `V` = [10, 6]–[30, 26]
//!   px ở `layer_texel_edges_exact`, 600 × 450 px mỗi lớp của S20). Có bóng trong thì lấy quad rasterize (nới 1 px) cho
//!   chắc. Bóng ngoài: quad bóng của `effect_chain_bounds` (`gpu/effect_bounds.rs`; nới `⌈3σ⌉` và 1 px);
//! - path: hộp bao điểm điều khiển nới nét và lề của cull (`PathRequest::conservative_box`); path mà tessellation từ chối
//!   không được vẽ nên không góp;
//! - chữ (cần `TextSystem`, như đường vẽ): hộp bố cục, góc trên-trái là gốc chữ làm tròn pixel như đường vẽ, nới 1 em
//!   (cỡ chữ lớn nhất của kiểu và span) mỗi phía, vào `E_t`; cờ chữ khi chuỗi không rỗng (xem [`text_bounds`]);
//! - viewport: hộp ghép của nó (`viewport_placement`), vào `E_p`; chữ trong viewport bị hộp đó chặn, không đặt cờ;
//! - ảnh: đích của nó (`gpu/image.rs`, `image_box`), kể cả khi texture không vẽ được; opacity 0 hay toạ độ không hữu hạn
//!   thì không được vẽ nên không góp;
//! - nhóm tứ giác: hộp nhìn của nó (`PixelRect::from_clip`), kể cả khi nhóm không vẽ được; ô 3D: hộp ghép của nó
//!   (`viewport_placement`), như viewport;
//! - clip: nội dung cắt theo scissor của clip (`PixelRect::from_clip`; clip bo góc: hộp ngoài của nó, `ClipPx::outer_box`); giao rỗng thì nhóm không được vẽ, không góp;
//! - segment: như nội dung đặt tại chỗ;
//! - lớp lồng: `o == 0` không góp; ngược lại nội dung cắt theo hộp hình `S` của lớp con, cờ chữ hợp. Lớp con có chuỗi
//!   hiệu dụng `E*` khác rỗng (WP-BLUR 3.4): biên đó nới tổng lề của `E*` rồi mới cắt theo clip. Lớp con có `Backdrop` góp cả
//!   hộp hình `S` (WP-BACKDROP 3.4).
//!
//! # Nội dung nào được tính vào biên (quy tắc chung với đường vẽ)
//! Biên là cận trên của mực mà ĐƯỜNG VẼ phát ở cấp lớp này, nên chỉ lá mà đường vẽ vẽ mới góp. Lá nào được vẽ trong
//! nội dung một lớp do MỘT định nghĩa quyết: [`Nesting::draws`] với [`DRAW_NESTING`]. Bộ vẽ (`Gpu::add_list`, nội dung
//! lớp có target, làm phẳng hay lùi) bỏ và đếm `nested_skipped` đúng những lá mà lượt biên bỏ qua; lớp cull ở L3 không
//! dựng nên đếm cùng số qua [`nested_skipped`]; không nơi nào khác tự quyết. b4–b5 vẽ lớp một tầng (`changes/WP-LAYER.md` 3.1): viewport và lớp lồng trong nội dung lớp không được vẽ
//! nên không góp biên (hai quy tắc "viewport" và "lớp lồng" ở trên chỉ áp khi chúng được vẽ: b6 đổi
//! [`DRAW_NESTING`]). Cây kế hoạch của b3 (test) mô hình hoá V1 đầy đủ với `Nesting::Full` (chỉ có trong test).
//!
//! Lệnh bị kẹp sâu (`too_deep`) không còn trong list nên không góp. Hộp không hữu hạn của một lá (toạ độ NaN, vô cực)
//! là cả mặt phẳng (bảo thủ). Bộ vẽ gọi ở `gpu/draw/layer.rs` (b4) và tính mực của lá bằng cùng quy tắc
//! ([`quad_pixels`]); test `content_bounds_contains_ink` so với mực của từng lá.

use crate::damage::{PixelBox, rect_raster_quad, union_opt};
use crate::display_list::layer::{LayerPrimitive, LayerShape};
use crate::display_list::{ClipShape, DisplayList, Primitive, RectPrimitive, TextPrimitive};
use crate::text::TextSystem;

use super::clip::PixelRect;
use super::clip::rounded::clip_px;
use super::effect_bounds::{quad_pixels, rect_shadow_bounds};
use super::effect_plan::{EffectChain, effective_chain};
use super::image::image_box;
use super::layer_decide::{ContentBounds, LayerShapeBox, OpacityClass};
use super::path::PathRequest;
use super::shadow::{ShadowKind, plan_shadow, shape_px};
use super::target::viewport_placement;
use super::text_render::{budget_cut, text_origin};

/// Lớp vẽ được bao nhiêu tầng (`changes/WP-LAYER.md` 3.1): quyết định lá nào trong nội dung một lớp được vẽ ở cấp lớp
/// đó. Một định nghĩa cho đường vẽ (bỏ và đếm `nested_skipped`) và lượt biên (không góp); xem đầu module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Nesting {
    /// b4–b5: một tầng. Viewport và lớp lồng trong nội dung lớp không được vẽ.
    OneLevel,
    /// V1 đầy đủ (b6): mọi lá được vẽ. Chỉ cây kế hoạch của b3 (test) dùng tới khi b6 vẽ được lồng.
    #[cfg(test)]
    Full,
}

/// Quy tắc lồng của bộ vẽ hiện tại (b4: một tầng). b6 đổi hằng này cùng lúc đường vẽ vẽ được lồng.
pub(crate) const DRAW_NESTING: Nesting = Nesting::OneLevel;

impl Nesting {
    /// `primitive` (gặp trong nội dung một lớp, kể cả trong clip hay segment của nội dung đó) được vẽ ở cấp lớp này,
    /// tức góp biên của lớp. `false`: đường vẽ bỏ và đếm `nested_skipped`, lượt biên bỏ qua. Liệt kê đủ biến thể:
    /// thêm loại lá mà không xếp loại là lỗi biên dịch.
    pub(crate) fn draws(self, primitive: &Primitive) -> bool {
        match primitive {
            Primitive::Rect(_)
            | Primitive::Path(_)
            | Primitive::Text(_)
            | Primitive::Image(_)
            | Primitive::Quads(_)
            // Ô 3D có target riêng nhưng không chứa gì của danh sách: nút con là lá của target lớp.
            | Primitive::Scene3d(_)
            | Primitive::Clip(_)
            | Primitive::Segment(_) => true,
            Primitive::Viewport(_) | Primitive::Layer(_) => match self {
                Self::OneLevel => false,
                #[cfg(test)]
                Self::Full => true,
            },
        }
    }
}

/// Hộp pixel ngoài của một clip, như đường vẽ (`Gpu::add_list`).
pub(super) fn clip_area(shape: &ClipShape, scale: f32) -> PixelRect {
    match shape {
        ClipShape::Rect(rect) => PixelRect::from_clip(rect, scale),
        ClipShape::RoundedRect { rect, radius } => clip_px(rect, *radius, scale).outer_box(),
    }
}

/// Gọi `skip` với mỗi lá của `list` mà đường vẽ nội dung lớp (`Gpu::add_list`, `in_layer`) bỏ khi vẽ trong clip `clip`,
/// kèm clip của lá: cùng cách duyệt (nhóm clip giao rỗng không duyệt, segment như nội dung tại chỗ). Lớp mà D-L cull ở L3
/// (biên rỗng vì chỉ chứa lá như vậy) không dựng nên đếm bằng hàm này: cùng số như khi nội dung được vẽ (Codex layerb4-r6
/// mục 2).
pub(crate) fn nested_skipped(
    list: &DisplayList,
    scale: f32,
    clip: PixelRect,
    nesting: Nesting,
    skip: &mut dyn FnMut(&Primitive, PixelRect),
) {
    for primitive in list.iter() {
        if !nesting.draws(primitive) {
            skip(primitive, clip);
            continue;
        }
        match primitive {
            Primitive::Clip(group) => {
                if let Some(inner) = clip.intersect(clip_area(group.shape(), scale)) {
                    nested_skipped(group.content(), scale, inner, nesting, skip);
                }
            }
            Primitive::Segment(segment) => {
                nested_skipped(segment.content(), scale, clip, nesting, skip);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod effect_tests;

/// Biên nội dung của `list` ở `scale`, cắt theo clip tổ tiên `clip` (pixel, toạ độ khung), chỉ gồm lá mà `nesting` cho
/// là được vẽ (bộ vẽ truyền [`DRAW_NESTING`]). Chữ chỉ có biên khi có
/// `text` (không có `TextSystem` thì đường vẽ không vẽ chữ). Gọi bố cục chữ qua bộ nhớ đệm của `text` (cùng khoá với
/// đường vẽ). `room`: chỗ `(gpu, cpu)` byte lớn nhất đường vẽ có thể có cho instance chữ (bộ vẽ truyền hạn của ngân
/// sách): chữ dài hơn bị cắt TRƯỚC khi dàn bằng cùng hàm với đường vẽ (`budget_cut`), nên lượt biên không dàn phần
/// đường vẽ không bao giờ dàn. Biên chữ là biên của phần đầu đó; đường vẽ cắt theo chỗ còn lại (không quá `room`) nên
/// chỉ vẽ một phần đầu của nó. Bộ vẽ không gọi hàm này cho lớp L1 (`o = 0`) hay L2 (`S ∩ K ∩ D = ∅`): hai dòng đó không
/// duyệt nội dung (`Gpu::add_layer`).
pub(crate) fn content_bounds(
    list: &DisplayList,
    scale: f32,
    clip: PixelBox,
    mut text: Option<&mut TextSystem>,
    room: (u64, u64),
    nesting: Nesting,
) -> ContentBounds {
    let mut out = ContentBounds::default();
    add_list(&mut out, list, scale, clip, &mut text, room, nesting);
    out
}

/// Gốc neo của lưới hạ mẫu của một lớp có hiệu ứng (WP-BLUR 3.3, Q-B10), toạ độ khung: góc trên-trái của hình lớp, không
/// hình thì của biên nội dung CHƯA cắt theo clip tổ tiên, nên cuộn dưới mép clip không đổi lưới. Nội dung rỗng: gốc 0.
/// `room`, `nesting` như [`content_bounds`].
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn effect_anchor(
    layer: &LayerPrimitive,
    scale: f32,
    text: Option<&mut TextSystem>,
    room: (u64, u64),
    nesting: Nesting,
) -> (i64, i64) {
    let shape = layer_shape_box(layer.shape(), scale);
    let area = if shape == LayerShapeBox::None {
        let bounds = content_bounds(
            layer.content(),
            scale,
            PixelBox::EVERYTHING,
            text,
            room,
            nesting,
        );
        union_opt(bounds.proven, bounds.text_estimate)
    } else {
        shape.pixel_box()
    };
    area.map_or((0, 0), |b| (b.x0, b.y0))
}

/// Hình của một lớp ở pixel (3.4): hộp làm tròn ra ngoài của hình (toạ độ khung) và lớp của nó. "Rect lưới": bán
/// kính đã kẹp bằng 0 và bốn cạnh nhân `scale` (tính chính xác trong `f64`) là số nguyên.
pub(crate) fn layer_shape_box(shape: Option<&LayerShape>, scale: f32) -> LayerShapeBox {
    let Some(&LayerShape::RoundedRect { rect, radius }) = shape else {
        return LayerShapeBox::None;
    };
    let s = f64::from(scale);
    let x0 = f64::from(rect.origin.x) * s;
    let y0 = f64::from(rect.origin.y) * s;
    let x1 = (f64::from(rect.origin.x) + f64::from(rect.size.width)) * s;
    let y1 = (f64::from(rect.origin.y) + f64::from(rect.size.height)) * s;
    let edges = [x0, y0, x1, y1];
    if !edges.iter().all(|v| v.is_finite()) {
        return LayerShapeBox::Other(Some(PixelBox::EVERYTHING));
    }
    // Cạnh dương mà hụt về một điểm sau khi nhân scale: hình không phủ pixel nào (`Other(None)`).
    match pixel_span(x0, y0, x1, y1) {
        Some(pixels) if radius == 0.0 && edges.iter().all(|v| v.fract() == 0.0) => {
            LayerShapeBox::GridRect(pixels)
        }
        pixels => LayerShapeBox::Other(pixels),
    }
}

/// Hộp pixel `[floor(x0), ceil(x1)) × [floor(y0), ceil(y1))`; `None` nếu rỗng. Ép kiểu bão hoà.
fn pixel_span(x0: f64, y0: f64, x1: f64, y1: f64) -> Option<PixelBox> {
    PixelBox::new(
        x0.floor() as i64,
        y0.floor() as i64,
        x1.ceil() as i64,
        y1.ceil() as i64,
    )
}

fn add_list(
    out: &mut ContentBounds,
    list: &DisplayList,
    scale: f32,
    clip: PixelBox,
    text: &mut Option<&mut TextSystem>,
    room: (u64, u64),
    nesting: Nesting,
) {
    let proven = |out: &mut ContentBounds, b: Option<PixelBox>| {
        out.merge(ContentBounds {
            proven: b.and_then(|b| b.intersect(clip)),
            ..ContentBounds::default()
        });
    };
    for primitive in list.iter() {
        // Lá mà đường vẽ không vẽ ở cấp lớp này không góp (quy tắc chung, xem đầu module).
        if !nesting.draws(primitive) {
            continue;
        }
        match primitive {
            Primitive::Rect(rect) => proven(out, rect_bounds(rect, scale)),
            Primitive::Path(path) => {
                let request = PathRequest {
                    path: &path.path,
                    style: path.style,
                    scale,
                    offset: path.offset,
                    scissor: [0.0; 4],
                };
                let b = request.conservative_box().and_then(|[x0, y0, x1, y1]| {
                    if [x0, y0, x1, y1].iter().all(|v| v.is_finite()) {
                        pixel_span(x0, y0, x1, y1)
                    } else {
                        Some(PixelBox::EVERYTHING)
                    }
                });
                proven(out, b);
            }
            // Ảnh chết hay hỏng vẫn tính: biên chỉ cần chứa mọi mực.
            Primitive::Image(image) => {
                if image.effective_opacity() > 0.0 {
                    proven(out, image_box(&image.rect, scale));
                }
            }
            Primitive::Quads(quads) => {
                proven(
                    out,
                    Some(PixelRect::from_clip(&quads.rect, scale).pixel_box()),
                );
            }
            Primitive::Text(t) => {
                if let Some(system) = text.as_deref_mut()
                    && let Some((estimate, has_text)) = text_bounds(system, t, scale, room)
                {
                    // Móc test `TEXT_BOUNDS_SHIFT_PX` (3.6): dời ước lượng TRƯỚC khi cắt clip.
                    #[cfg(test)]
                    let estimate = super::draw::layer_hooks::shift_text(estimate);
                    out.merge(ContentBounds {
                        proven: None,
                        text_estimate: estimate.and_then(|b| b.intersect(clip)),
                        has_text,
                    });
                }
            }
            Primitive::Viewport(viewport) => {
                let b = viewport_placement(&viewport.rect, scale, u32::MAX).and_then(
                    |((x, y), (w, h))| {
                        let (x, y) = (i64::from(x), i64::from(y));
                        PixelBox::new(x, y, x + i64::from(w), y + i64::from(h))
                    },
                );
                proven(out, b);
            }
            Primitive::Scene3d(scene) => {
                let b = viewport_placement(&scene.rect, scale, u32::MAX).and_then(
                    |((x, y), (w, h))| {
                        let (x, y) = (i64::from(x), i64::from(y));
                        PixelBox::new(x, y, x + i64::from(w), y + i64::from(h))
                    },
                );
                proven(out, b);
            }
            Primitive::Clip(group) => match group.shape() {
                ClipShape::RoundedRect { rect, radius } => {
                    let outer = clip_px(rect, *radius, scale).outer_box();
                    if let Some(inner) = clip.intersect(outer.pixel_box()) {
                        add_list(out, group.content(), scale, inner, text, room, nesting);
                    }
                }
                ClipShape::Rect(rect) => {
                    if let Some(inner) =
                        clip.intersect(PixelRect::from_clip(rect, scale).pixel_box())
                    {
                        add_list(out, group.content(), scale, inner, text, room, nesting);
                    }
                }
            },
            Primitive::Segment(segment) => {
                add_list(out, segment.content(), scale, clip, text, room, nesting)
            }
            Primitive::Layer(layer) => {
                if OpacityClass::of(layer.opacity()) == OpacityClass::Zero {
                    continue;
                }
                let shape = layer_shape_box(layer.shape(), scale).pixel_box();
                // Tầng nền ghép trọn hộp hình, có nội dung hay không (WP-BACKDROP 3.4).
                if layer.backdrop().is_some() {
                    proven(out, shape);
                }
                let EffectChain { steps, insets } = effective_chain(layer.effects(), scale);
                if steps.is_empty() {
                    if let Some(inner) = shape.and_then(|s| clip.intersect(s)) {
                        add_list(out, layer.content(), scale, inner, text, room, nesting);
                    }
                    continue;
                }
                // Nội dung ngoài clip còn góp vào pixel trong clip (`KD ⊕ swap(ins)`); hình cắt trước bộ lọc.
                let reached = insets.swapped().grow(clip);
                if let Some(inner) = shape.and_then(|s| reached.intersect(s)) {
                    let mut child = ContentBounds::default();
                    add_list(
                        &mut child,
                        layer.content(),
                        scale,
                        inner,
                        text,
                        room,
                        nesting,
                    );
                    let spread =
                        |b: Option<PixelBox>| b.and_then(|b| insets.grow(b).intersect(clip));
                    out.merge(ContentBounds {
                        proven: spread(child.proven),
                        text_estimate: spread(child.text_estimate),
                        has_text: child.has_text,
                    });
                }
            }
        }
    }
}

/// Biên của một hình (xem đầu module), chưa cắt clip.
fn rect_bounds(rect: &RectPrimitive, scale: f32) -> Option<PixelBox> {
    let outer = rect
        .shadow
        .as_deref()
        .and_then(|shadow| plan_shadow(rect, shadow, ShadowKind::Outer, scale).ok());
    let outer = rect_shadow_bounds(rect, scale, outer.as_ref())
        .outer
        .and_then(quad_pixels);
    let quad = shape_px(rect, scale);
    let shape = if rect.inner_shadow.is_some() {
        quad_pixels(rect_raster_quad(quad))
    } else {
        quad_pixels(quad)
    };
    union_opt(shape, outer)
}

/// Ước lượng biên của một đoạn chữ (hộp bố cục nới 1 em, chưa cắt clip; `None` khi cỡ chữ không hợp lệ) và cờ chữ;
/// `None` khi đường vẽ bỏ đoạn này trước khi cắt theo ngân sách (gốc không hữu hạn). Chỉ dàn phần đầu vừa `room` (xem
/// [`content_bounds`]).
///
/// Cờ chữ (đầu vào "có chữ" của D-L, chặn cull L3 khi `V_p = ∅`) bật khi chuỗi KHÔNG rỗng, có glyph hay không
/// (quyết định PM, layerb4-fix5): đường vẽ (`TextRenderer::queue_text`) cắt chuỗi theo chỗ CÒN LẠI lúc vẽ, nhỏ hơn hay
/// bằng `room`, và ghi phần bị cắt vào `over_budget` trước khi dàn, kể cả khi chuỗi không sinh glyph (dòng trống) hay
/// cỡ chữ không hợp lệ. Lượt biên không biết chỗ còn lại, nên cull lớp ở L3 theo glyph có thể bỏ phần ghi đó và khung
/// không báo `Error::Budget` như vẽ thẳng (I-L1; Codex layerb4-r4 mục 3, layerb4-r5 mục 1).
fn text_bounds(
    system: &mut TextSystem,
    text: &TextPrimitive,
    scale: f32,
    room: (u64, u64),
) -> Option<(Option<PixelBox>, bool)> {
    let (ox, oy) = text_origin(text, scale)?;
    let has_text = !text.text.is_empty();
    let source = match budget_cut(&text.text, room) {
        (_, Some(cut)) => &text.text[..cut],
        (_, None) => text.text.as_str(),
    };
    let Some(extent) = system.layout_extent(source, &text.style, &text.spans, scale) else {
        return Some((None, has_text));
    };
    let s = f64::from(scale);
    let em = f64::from(extent.em) * s;
    let (ox, oy) = (f64::from(ox), f64::from(oy));
    let (left, right) = (f64::from(extent.x.0) * s, f64::from(extent.x.1) * s);
    let h = f64::from(extent.height) * s;
    let estimate = if [em, left, right, h].iter().all(|v| v.is_finite()) {
        pixel_span(ox + left - em, oy - em, ox + right + em, oy + h + em)
    } else {
        Some(PixelBox::EVERYTHING)
    };
    Some((estimate, has_text))
}
