//! Test danh sách hiệu ứng của lớp (WP-BLUR bl3: `LayerPrimitive::with_effects`, `effects()`, `==`): thuần dữ liệu,
//! không GPU. Luật cấu trúc theo thẻ (`check_chain`) có test ở `graphics/effect.rs`.

use std::sync::Arc;

use super::LayerPrimitive;
use crate::display_list::{DisplayList, Primitive};
use crate::error::Error;
use crate::geometry::{Color, Point};
use crate::graphics::effect::{
    Blur, DropShadow, Effect, MAX_EFFECT_SIGMA_DP, MAX_EFFECTS_PER_LAYER,
};

const RED: Color = Color::new(1.0, 0.0, 0.0, 0.5);

fn layer() -> LayerPrimitive {
    LayerPrimitive::new(DisplayList::new()).expect("lớp")
}

fn blur(sigma: f32) -> Effect {
    Blur::new(sigma).into()
}

fn shadow(color: Color) -> Effect {
    let mut shadow = DropShadow::new(Point::new(1.0, 2.0), 3.0, RED);
    shadow.color = color;
    shadow.into()
}

/// Bốn kênh theo bit (`==` của `f32` không phân biệt `-0,0` với `0,0`).
fn bits(color: Color) -> [u32; 4] {
    [color.r, color.g, color.b, color.a].map(f32::to_bits)
}

/// Màu `RED` với kênh `channel` (0..4 là r, g, b, a) đặt bằng `value`.
fn with_channel(channel: usize, value: f32) -> Color {
    let mut c = [RED.r, RED.g, RED.b, RED.a];
    c[channel] = value;
    Color::new(c[0], c[1], c[2], c[3])
}

/// X2: đúng `MAX_EFFECTS_PER_LAYER` bộ lọc thì được, thêm một thì `InvalidEffect`; lớp gốc (bản sao) không đổi.
/// Iterator vô hạn cũng trả lỗi, không treo.
#[test]
fn with_effects_errors() {
    let base = layer().with_effects([blur(1.0)]).expect("một bộ lọc");
    let full = base
        .clone()
        .with_effects([blur(2.0); MAX_EFFECTS_PER_LAYER])
        .expect("đủ trần");
    assert_eq!(full.effects(), [blur(2.0); 4]);
    for (case, result) in [
        ("năm bộ lọc", base.clone().with_effects([blur(2.0); 5])),
        (
            "vô hạn",
            base.clone().with_effects(std::iter::repeat(blur(2.0))),
        ),
    ] {
        match result {
            Err(Error::InvalidEffect(detail)) => {
                assert!(detail.contains("content filters"), "{case}: {detail}");
            }
            other => panic!("{case}: {other:?}"),
        }
    }
    assert_eq!(base.effects(), [blur(1.0)]);
}

/// Trường gán thẳng sau hàm dựng được kẹp lại lúc lưu (C-B11), nên `effects()` không bao giờ trả số không hữu hạn và
/// hai lớp dựng từ cùng tham số thô bằng nhau (I-B14).
#[test]
fn with_effects_stores_clamped() {
    let build = |content: &Arc<DisplayList>| {
        let mut nan = Blur::new(1.0);
        nan.sigma = f32::NAN;
        let mut big = Blur::new(1.0);
        big.sigma = f32::INFINITY;
        let mut drop = DropShadow::new(Point::new(0.0, 0.0), 1.0, RED);
        drop.offset = Point::new(f32::NAN, f32::NEG_INFINITY);
        drop.sigma = -5.0;
        LayerPrimitive::new(Arc::clone(content))
            .expect("lớp")
            .with_effects([nan.into(), big.into(), drop.into()])
            .expect("kẹp, không lỗi")
    };
    let content = Arc::new(DisplayList::new());
    let a = build(&content);
    assert_eq!(
        a.effects(),
        [
            blur(0.0),
            blur(MAX_EFFECT_SIGMA_DP),
            DropShadow::new(Point::new(0.0, 0.0), 0.0, RED).into(),
        ]
    );
    assert_eq!(a, build(&content), "cùng tham số thô thì bằng nhau");
    assert_eq!(a, a.clone());
}

/// C-B22: mỗi kênh màu × {NaN, +∞, −∞} bị từ chối ở mọi vị trí trong danh sách; kênh hữu hạn giữ đúng bit.
#[test]
fn with_effects_rejects_non_finite_color() {
    for channel in 0..4 {
        for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let bad = shadow(with_channel(channel, value));
            for list in [vec![bad], vec![blur(1.0), shadow(RED), bad]] {
                match layer().with_effects(list) {
                    Err(Error::InvalidEffect(detail)) => {
                        assert!(detail.contains("color"), "{detail}");
                    }
                    other => panic!("kênh {channel} = {value}: {other:?}"),
                }
            }
        }
        for value in [-0.0, -0.5, 1.5] {
            let color = with_channel(channel, value);
            let l = layer()
                .with_effects([blur(1.0), shadow(color)])
                .expect("màu hữu hạn");
            let [_, Effect::DropShadow(stored)] = l.effects() else {
                panic!("{:?}", l.effects());
            };
            assert_eq!(bits(stored.color), bits(color), "giữ bit màu");
            assert_eq!(l, l.clone());
        }
    }
}

/// `with_effects` thay cả danh sách (không nối); danh sách rỗng xoá hiệu ứng và bằng lớp chưa từng đặt.
#[test]
fn with_effects_replaces_list() {
    let l = layer();
    assert!(l.effects().is_empty());
    let one = l
        .clone()
        .with_effects([blur(1.0), shadow(RED)])
        .expect("hai");
    assert_eq!(one.effects(), [blur(1.0), shadow(RED)]);
    let two = one.clone().with_effects([blur(2.0)]).expect("một");
    assert_eq!(two.effects(), [blur(2.0)]);
    let none = two.with_effects([]).expect("rỗng");
    assert!(none.effects().is_empty());
    assert_eq!(none, l);
}

/// `==` của lớp và của display list gồm hiệu ứng: tham số, số phần tử và thứ tự.
#[test]
fn layer_equality_includes_effects() {
    let list = |effects: &[Effect]| {
        let l = layer()
            .with_effects(effects.iter().copied())
            .expect("hiệu ứng");
        let mut list = DisplayList::new();
        list.push(Primitive::Layer(l.clone()));
        (l, list)
    };
    let (a, a_list) = list(&[blur(1.0), shadow(RED)]);
    let (same, same_list) = list(&[blur(1.0), shadow(RED)]);
    assert_eq!(a, same);
    assert_eq!(a_list, same_list);
    for other in [
        &[][..],
        &[blur(1.0)],
        &[blur(1.5), shadow(RED)],
        &[shadow(RED), blur(1.0)],
        &[blur(1.0), shadow(Color::BLACK)],
    ] {
        let (b, b_list) = list(other);
        assert_ne!(a, b, "{other:?}");
        assert_ne!(a_list, b_list, "{other:?}");
    }
}
