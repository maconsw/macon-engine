//! Test phần hiệu ứng của lượt biên (WP-BLUR bl4): lớp con có `E*` khác rỗng nở biên mà lớp cha thấy, và gốc neo của
//! lưới hạ mẫu.

use super::*;
use crate::display_list::{ClipGroup, ImagePrimitive};
use crate::geometry::{Color, Point, Rect, Size};
use crate::graphics::effect::{BackdropFilter, Blur, DropShadow, Effect, EffectEntry};
use crate::graphics::texture::TextureHandle;

fn px(x0: i64, y0: i64, x1: i64, y1: i64) -> PixelBox {
    PixelBox::new(x0, y0, x1, y1).expect("hộp khác rỗng")
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

/// Một hình chữ nhật đặc.
fn filled(r: Rect) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(r, Color::BLACK));
    list
}

fn layer(content: DisplayList, effects: &[Effect]) -> LayerPrimitive {
    LayerPrimitive::new(content)
        .expect("lớp")
        .with_effects(effects.iter().copied())
        .expect("hiệu ứng")
}

fn holding(layer: LayerPrimitive) -> DisplayList {
    let mut list = DisplayList::new();
    list.push(Primitive::Layer(layer));
    list
}

/// Chỗ cho chữ: không giới hạn (test không có chữ).
const ROOM: (u64, u64) = (u64::MAX, u64::MAX);

fn anchor(layer: &LayerPrimitive, scale: f32) -> (i64, i64) {
    effect_anchor(layer, scale, None, ROOM, Nesting::Full)
}

fn proven(list: &DisplayList, scale: f32, clip: PixelBox) -> Option<PixelBox> {
    let bounds = content_bounds(list, scale, clip, None, ROOM, Nesting::Full);
    assert_eq!((bounds.text_estimate, bounds.has_text), (None, false));
    bounds.proven
}

fn shadow(dx: f32, sigma: f32, alpha: f32) -> Effect {
    let color = Color::new(0.0, 0.0, 0.0, alpha);
    DropShadow::new(Point::new(dx, 0.0), sigma, color).into()
}

/// 3.4 "Lớp cha thấy lớp con nở": biên của lớp con nới tổng lề, cộng dồn qua các tầng, cắt theo clip của cha; nội dung
/// ngoài clip mà bộ lọc kéo vào vẫn góp; bước đồng nhất không nở.
#[test]
fn content_bounds_includes_child_effect_insets() {
    let far = px(-1000, -1000, 1000, 1000);
    let base = filled(rect(100.0, 100.0, 50.0, 20.0));
    let blur10: Effect = Blur::new(10.0).into();
    // `reach(10 px) = 51`, `reach(20 px) = 91`.
    let blurred = holding(layer(base.clone(), &[blur10]));
    assert_eq!(proven(&blurred, 1.0, far), Some(px(49, 49, 201, 171)));
    assert_eq!(proven(&blurred, 2.0, far), Some(px(109, 109, 391, 331)));
    // Hai tầng: 51 + 51.
    let nested = holding(layer(blurred.clone(), &[blur10]));
    assert_eq!(proven(&nested, 1.0, far), Some(px(-2, -2, 252, 222)));
    // Cắt theo clip của cha, sau khi nở.
    let clip = px(0, 0, 150, 60);
    assert_eq!(proven(&blurred, 1.0, clip), Some(px(49, 49, 150, 60)));

    // Nội dung nằm hẳn bên trái clip; bóng sắc dịch 100 px sang phải rơi vào trong.
    let clip = px(180, 0, 400, 400);
    let plain = holding(layer(base.clone(), &[]));
    assert_eq!(proven(&plain, 1.0, clip), None);
    let cast = holding(layer(base.clone(), &[shadow(100.0, 0.0, 1.0)]));
    assert_eq!(proven(&cast, 1.0, clip), Some(px(180, 100, 250, 120)));
    // Cùng ca qua nhóm clip của display list.
    let mut clipped = DisplayList::new();
    clipped.push(Primitive::Clip(
        ClipGroup::new(
            ClipShape::Rect(rect(180.0, 0.0, 220.0, 400.0)),
            cast.clone(),
        )
        .expect("clip"),
    ));
    assert_eq!(proven(&clipped, 1.0, far), Some(px(180, 100, 250, 120)));

    // Hình của lớp con cắt nội dung TRƯỚC bộ lọc: nở từ hình, không từ nội dung.
    let shape = LayerShape::rounded_rect(rect(100.0, 100.0, 10.0, 10.0), 0.0).expect("hình");
    let shaped = holding(layer(base.clone(), &[blur10]).with_shape(shape));
    assert_eq!(proven(&shaped, 1.0, far), Some(px(49, 49, 161, 161)));

    for identity in [shadow(100.0, 8.0, 0.0), Blur::new(0.2).into()] {
        let same = holding(layer(base.clone(), &[identity]));
        assert_eq!(proven(&same, 1.0, far), proven(&plain, 1.0, far));
    }
}

/// Clip bo góc và hiệu ứng: clip bọc ngoài lớp cắt SAU khi nở (nội dung ngoài hộp clip vẫn góp qua bộ lọc), clip trong
/// lớp cắt TRƯỚC khi nở; cả hai theo hộp ngoài của hình, làm tròn ra ngoài.
#[test]
fn effect_bounds_respect_rounded_clips() {
    let far = px(-1000, -1000, 1000, 1000);
    let rounded = |r: Rect, content: DisplayList| {
        let mut list = DisplayList::new();
        let shape = ClipShape::RoundedRect {
            rect: r,
            radius: 6.0,
        };
        list.push(Primitive::Clip(
            ClipGroup::new(shape, content).expect("clip"),
        ));
        list
    };
    let base = filled(rect(100.0, 100.0, 50.0, 20.0));
    let blur: Effect = Blur::new(10.0).into();

    // Ngoài lớp: bóng của nội dung nằm hẳn ngoài clip rơi vào trong, rồi bị cắt theo hộp ngoài của clip.
    let cast = holding(layer(base.clone(), &[shadow(100.0, 0.0, 1.0)]));
    let outside = rounded(rect(180.5, 0.0, 60.0, 400.0), cast);
    assert_eq!(proven(&outside, 1.0, far), Some(px(180, 100, 241, 120)));

    // Trong lớp: nở `reach = 51` từ hộp ngoài [110, 131) × [100, 111), không từ nội dung; gốc neo cũng theo hộp đó.
    let inside = layer(rounded(rect(110.5, 90.5, 20.0, 20.0), base), &[blur]);
    assert_eq!(anchor(&inside, 1.0), (110, 100));
    assert_eq!(
        proven(&holding(inside), 1.0, far),
        Some(px(59, 49, 182, 162))
    );
}

/// Q-B10: gốc neo là góc trên-trái của hình lớp, không hình thì của biên nội dung chưa cắt; làm tròn xuống pixel.
#[test]
fn effect_anchor_follows_the_layer() {
    let blur: Effect = Blur::new(10.0).into();
    let content = filled(rect(-7.5, 20.25, 50.0, 20.0));
    let bare = layer(content.clone(), &[blur]);
    assert_eq!(anchor(&bare, 1.0), (-8, 20));
    assert_eq!(anchor(&bare, 2.0), (-15, 40));
    let shape = LayerShape::rounded_rect(rect(3.5, -4.5, 10.0, 10.0), 2.0).expect("hình");
    let shaped = layer(content, &[blur]).with_shape(shape);
    assert_eq!(anchor(&shaped, 1.0), (3, -5));
    let empty = layer(DisplayList::new(), &[blur]);
    assert_eq!(anchor(&empty, 1.0), (0, 0));
}

/// Ảnh trong lớp có hiệu ứng nở và neo như hình chữ nhật cùng chỗ, kể cả khi nằm ngoài clip mà bóng rơi vào trong; ảnh
/// trong suốt không góp.
#[test]
fn effect_layer_bounds_include_images() {
    let far = px(-1000, -1000, 1000, 1000);
    let content = |opacity: f32| {
        let area = rect(100.0, 100.0, 50.0, 20.0);
        let mut list = DisplayList::new();
        list.push_image(ImagePrimitive::new(TextureHandle::fake(0), area).with_opacity(opacity));
        list
    };
    let blur: Effect = Blur::new(10.0).into();
    let blurred = layer(content(1.0), &[blur]);
    assert_eq!(anchor(&blurred, 1.0), (100, 100));
    assert_eq!(
        proven(&holding(blurred), 1.0, far),
        Some(px(49, 49, 201, 171))
    );
    let cast = holding(layer(content(1.0), &[shadow(100.0, 0.0, 1.0)]));
    let clip = px(180, 0, 400, 400);
    assert_eq!(proven(&cast, 1.0, clip), Some(px(180, 100, 250, 120)));
    let hidden = holding(layer(content(0.0), &[blur]));
    assert_eq!(proven(&hidden, 1.0, far), None);
}

/// WP-BACKDROP 3.4 (QĐ-12): lớp con có `Backdrop` góp cả hộp ghép `Ŝ` vào biên của lớp cha, có nội dung hay không, để
/// bản chép nền không ra ngoài target của gốc.
#[test]
fn content_bounds_includes_backdrop_shape() {
    let far = px(-1000, -1000, 1000, 1000);
    let glass = |content: DisplayList, more: &[Effect], opacity: f32| {
        let shape = LayerShape::rounded_rect(rect(100.0, 100.0, 41.0, 20.0), 6.0).expect("hình");
        let filters = more.iter().copied().map(EffectEntry::from);
        LayerPrimitive::new(content)
            .expect("lớp")
            .with_shape(shape)
            .with_opacity(opacity)
            .with_effect_entries(
                std::iter::once(EffectEntry::from(BackdropFilter::new(8.0))).chain(filters),
            )
            .expect("hiệu ứng")
    };
    let slab = holding(glass(DisplayList::new(), &[], 1.0));
    // σ của tầng nền không nở biên: vùng thu là chỗ đọc, không phải chỗ vẽ.
    assert_eq!(proven(&slab, 1.0, far), Some(px(100, 100, 141, 120)));
    assert_eq!(proven(&slab, 1.5, far), Some(px(150, 150, 212, 180)));
    let clip = px(0, 0, 110, 110);
    assert_eq!(proven(&slab, 1.0, clip), Some(px(100, 100, 110, 110)));
    assert_eq!(proven(&slab, 1.0, px(0, 0, 100, 100)), None);
    let hidden = holding(glass(DisplayList::new(), &[], 0.0));
    assert_eq!(proven(&hidden, 1.0, far), None);

    // Hợp với phần tràn của nội dung: chấm 10 × 10 đổ bóng sắc sang trái 30 px.
    let dot = filled(rect(100.0, 100.0, 10.0, 10.0));
    let cast = holding(glass(dot, &[shadow(-30.0, 0.0, 1.0)], 1.0));
    assert_eq!(proven(&cast, 1.0, far), Some(px(70, 100, 141, 120)));
    // Qua một lớp cha có mờ: `Ŝ` nở theo lề của cha.
    let blur10: Effect = Blur::new(10.0).into();
    let nested = holding(layer(slab, &[blur10]));
    assert_eq!(proven(&nested, 1.0, far), Some(px(49, 49, 192, 171)));
}
