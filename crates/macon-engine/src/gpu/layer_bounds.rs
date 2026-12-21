//! Lượt biên của lớp (WP-LAYER 3.6, C-L9): biên nội dung bảo thủ của một display list, tính trên CPU trước khi dựng
//! instance hay cấp target, cùng hộp pixel và lớp của hình lớp. Kết quả là [`ContentBounds`] của bảng D-L
//! (`gpu/layer_decide.rs`): `E_p` (biên đã chứng minh), `E_t` (ước lượng chữ) và cờ có chữ.
//!
//! Quy tắc theo loại lá (toạ độ khung, pixel, mỗi lá cắt theo clip của nó):
//! - rect: hộp phủ của hình, tức các pixel mà độ phủ SDF của `rect.wgsl` (`clamp(0,5 − d)`) có thể khác 0:
//!   `[floor(x), ceil(x + w))` mỗi trục. Không nới vòng khử răng cưa 1 px của quad (pixel ở đó cách mép ≥ 0,5 px nên
//!   độ phủ 0) và không nới lề damage: mép nguyên pixel cho đúng hộp của hình (số của kế hoạch: `V` = [10, 6]–[30, 26]
//!   px ở `layer_texel_edges_exact`, 600 × 450 px mỗi lớp của S20). Có bóng trong thì lấy quad rasterize (nới 1 px) cho
//!   chắc. Bóng ngoài: quad bóng của `effect_chain_bounds` (nới `reach(σ)` và 1 px);
//! - path: hộp bao điểm điều khiển nới nét và lề của cull (`PathRequest::conservative_box`); path mà tessellation từ chối
//!   không được vẽ nên không góp;
//! - chữ (cần `TextSystem`, như đường vẽ): hộp bố cục, góc trên-trái là gốc chữ làm tròn pixel như đường vẽ, nới 1 em
//!   (cỡ chữ lớn nhất của kiểu và span) mỗi phía, vào `E_t`; cờ chữ khi bố cục có glyph;
//! - viewport: hộp ghép của nó (`viewport_placement`), vào `E_p`; chữ trong viewport bị hộp đó chặn, không đặt cờ;
//! - clip: nội dung cắt theo scissor của clip (`PixelRect::from_clip`); giao rỗng thì nhóm không được vẽ, không góp;
//! - segment: như nội dung đặt tại chỗ;
//! - lớp lồng: `o == 0` không góp; ngược lại nội dung cắt theo hộp hình `S` của lớp con, cờ chữ hợp.
//!
//! Lệnh bị kẹp sâu (`too_deep`) không còn trong list nên không góp. Hộp không hữu hạn của một lá (toạ độ NaN, vô cực)
//! là cả mặt phẳng (bảo thủ). Bộ vẽ gọi ở `gpu/draw/layer.rs` (b4) và tính mực của lá bằng cùng quy tắc
//! ([`quad_pixels`]); test `content_bounds_contains_ink` so với mực của từng lá.

use crate::damage::{PixelBox, rect_raster_quad, union_opt};
use crate::display_list::layer::LayerShape;
use crate::display_list::{ClipShape, DisplayList, Primitive, RectPrimitive, TextPrimitive};
use crate::text::TextSystem;

use super::clip::PixelRect;
use super::layer_decide::{ContentBounds, LayerShapeBox, OpacityClass};
use super::path::PathRequest;
use super::shadow::{ShadowKind, effect_chain_bounds, plan_shadow, shape_px};
use super::target::viewport_placement;
use super::text_render::{budget_cut, text_origin};

/// Biên nội dung của `list` ở `scale`, cắt theo clip tổ tiên `clip` (pixel, toạ độ khung). Chữ chỉ có biên khi có
/// `text` (không có `TextSystem` thì đường vẽ không vẽ chữ). Gọi bố cục chữ qua bộ nhớ đệm của `text` (cùng khoá với
/// đường vẽ). `room`: chỗ `(gpu, cpu)` byte lớn nhất đường vẽ có thể có cho instance chữ (bộ vẽ truyền hạn của ngân
/// sách): chữ dài hơn bị cắt TRƯỚC khi dàn bằng cùng hàm với đường vẽ (`budget_cut`), nên lượt biên không dàn phần
/// đường vẽ không bao giờ dàn. Biên chữ là biên của phần đầu đó; đường vẽ cắt theo chỗ còn lại (không quá `room`) nên
/// chỉ vẽ một phần đầu của nó.
pub(crate) fn content_bounds(
    list: &DisplayList,
    scale: f32,
    clip: PixelBox,
    mut text: Option<&mut TextSystem>,
    room: (u64, u64),
) -> ContentBounds {
    let mut out = ContentBounds::default();
    add_list(&mut out, list, scale, clip, &mut text, room);
    out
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

/// Pixel mà quad `[x, y, rộng, cao]` (pixel) có thể phủ; không hữu hạn ⇒ cả mặt phẳng; cạnh `<= 0` ⇒ không pixel nào.
/// Bộ vẽ tính mực của lá trong lớp bằng cùng hàm (3.6, `gpu/draw/layer.rs`).
pub(crate) fn quad_pixels(quad: [f32; 4]) -> Option<PixelBox> {
    let [x, y, w, h] = quad.map(f64::from);
    if !(x.is_finite() && y.is_finite() && w.is_finite() && h.is_finite()) {
        return Some(PixelBox::EVERYTHING);
    }
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    pixel_span(x, y, x + w, y + h)
}

fn add_list(
    out: &mut ContentBounds,
    list: &DisplayList,
    scale: f32,
    clip: PixelBox,
    text: &mut Option<&mut TextSystem>,
    room: (u64, u64),
) {
    let proven = |out: &mut ContentBounds, b: Option<PixelBox>| {
        out.merge(ContentBounds {
            proven: b.and_then(|b| b.intersect(clip)),
            ..ContentBounds::default()
        });
    };
    for primitive in list.iter() {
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
            Primitive::Text(t) => {
                if let Some(system) = text.as_deref_mut()
                    && let Some((estimate, glyphs)) = text_bounds(system, t, scale, room)
                {
                    // Móc test `TEXT_BOUNDS_SHIFT_PX` (3.6): dời ước lượng TRƯỚC khi cắt clip.
                    #[cfg(test)]
                    let estimate = super::draw::layer_hooks::shift_text(estimate);
                    out.merge(ContentBounds {
                        proven: None,
                        text_estimate: estimate.and_then(|b| b.intersect(clip)),
                        has_text: glyphs,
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
            Primitive::Clip(group) => match group.shape() {
                ClipShape::Rect(rect) => {
                    if let Some(inner) =
                        clip.intersect(PixelRect::from_clip(rect, scale).pixel_box())
                    {
                        add_list(out, group.content(), scale, inner, text, room);
                    }
                }
            },
            Primitive::Segment(segment) => {
                add_list(out, segment.content(), scale, clip, text, room)
            }
            Primitive::Layer(layer) => {
                if OpacityClass::of(layer.opacity()) == OpacityClass::Zero {
                    continue;
                }
                let shape = layer_shape_box(layer.shape(), scale).pixel_box();
                if let Some(inner) = shape.and_then(|s| clip.intersect(s)) {
                    add_list(out, layer.content(), scale, inner, text, room);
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
    let outer = effect_chain_bounds(rect, scale, outer.as_ref())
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

/// Ước lượng biên của một đoạn chữ (hộp bố cục nới 1 em, chưa cắt clip) và cờ có glyph; `None` khi đường vẽ không
/// vẽ đoạn này (gốc không hữu hạn, cỡ chữ không hợp lệ). Chỉ dàn phần đầu vừa `room` (xem [`content_bounds`]).
fn text_bounds(
    system: &mut TextSystem,
    text: &TextPrimitive,
    scale: f32,
    room: (u64, u64),
) -> Option<(Option<PixelBox>, bool)> {
    let (ox, oy) = text_origin(text, scale)?;
    let source = match budget_cut(&text.text, room) {
        (_, Some(cut)) => &text.text[..cut],
        (_, None) => text.text.as_str(),
    };
    let extent = system.layout_extent(source, &text.style, &text.spans, scale)?;
    let s = f64::from(scale);
    let em = f64::from(extent.em) * s;
    let (ox, oy) = (f64::from(ox), f64::from(oy));
    let w = f64::from(extent.size.width) * s;
    let h = f64::from(extent.size.height) * s;
    let estimate = if [em, w, h].iter().all(|v| v.is_finite()) {
        pixel_span(ox - em, oy - em, ox + w + em, oy + h + em)
    } else {
        Some(PixelBox::EVERYTHING)
    };
    Some((estimate, extent.glyphs))
}
