//! Test danh sách hiệu ứng của lớp (WP-BLUR bl3: `LayerPrimitive::with_effects`, `effects()`, `==`): thuần dữ liệu,
//! không GPU. Luật cấu trúc theo thẻ (`check_chain`) có test ở `graphics/effect.rs`.

use std::sync::Arc;

use super::{LayerPrimitive, LayerShape};
use crate::display_list::{DisplayList, Primitive};
use crate::error::Error;
use crate::geometry::{Color, Point, Rect, Size};
use crate::graphics::effect::{
    BackdropFilter, Blur, ColorMatrix, DropShadow, Effect, EffectEntry, EffectList,
    MAX_EFFECT_SIGMA_DP, MAX_EFFECTS_PER_LAYER, Noise,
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

/// Lớp rỗng có hình: điều kiện của `Backdrop`.
fn shaped() -> LayerPrimitive {
    let rect = Rect::new(Point::new(0.0, 0.0), Size::new(10.0, 10.0));
    layer().with_shape(LayerShape::rounded_rect(rect, 2.0).expect("hình"))
}

/// I-K18: `effects()` là dãy con các `Effect`, `effect_entries()` đủ danh sách; `==` so cả phần chưa công khai.
#[test]
fn effect_entry_projection() {
    let build = |sigma: f32| {
        shaped()
            .with_effect_entries([
                blur(1.0).into(),
                BackdropFilter::new(sigma).into(),
                shadow(RED).into(),
            ])
            .expect("ba hiệu ứng")
    };
    let l = build(8.0);
    assert_eq!(l.effects(), [blur(1.0), shadow(RED)]);
    assert_eq!(
        l.effect_entries(),
        [
            EffectEntry::from(blur(1.0)),
            BackdropFilter::new(8.0).into(),
            shadow(RED).into(),
        ]
    );
    assert_eq!(l.backdrop(), Some(&BackdropFilter::new(8.0)));
    assert_eq!(l, build(8.0));
    assert_ne!(l, build(9.0), "chỉ khác Backdrop");
    let public = shaped()
        .with_effects([blur(1.0), shadow(RED)])
        .expect("công khai");
    assert_ne!(l, public, "có và không Backdrop");
    assert_eq!(public.effects(), [blur(1.0), shadow(RED)]);
    let wrapped: Vec<EffectEntry> = public.effects().iter().map(|e| (*e).into()).collect();
    assert_eq!(public.effect_entries(), wrapped);
    assert_eq!(public.backdrop(), None);
}

/// X2 (phần `Backdrop`): hai `Backdrop`, `Backdrop` trên lớp không hình; `Backdrop` không tính vào trần bộ lọc.
#[test]
fn with_effect_entries_backdrop_errors() {
    let glass = EffectEntry::from(BackdropFilter::new(8.0));
    for (case, result, reason) in [
        (
            "hai Backdrop",
            shaped().with_effect_entries([glass, blur(1.0).into(), glass]),
            "more than one Backdrop",
        ),
        (
            "không hình",
            layer().with_effect_entries([glass]),
            "needs a layer shape",
        ),
    ] {
        match result {
            Err(Error::InvalidEffect(detail)) => {
                assert!(detail.contains(reason), "{case}: {detail}");
            }
            other => panic!("{case}: {other:?}"),
        }
    }
    let mut full = vec![EffectEntry::from(blur(1.0)); MAX_EFFECTS_PER_LAYER];
    full.push(glass);
    let l = shaped()
        .with_effect_entries(full)
        .expect("bốn bộ lọc và nền");
    assert_eq!(l.effect_entries().len(), 5);
}

/// Q-K2: `tint` (bốn kênh) và RGB của `fallback` không hữu hạn bị từ chối. Kênh hữu hạn ngoài `[0, 1]` giữ đúng bit.
#[test]
fn with_effect_entries_rejects_non_finite_backdrop_color() {
    let store = |filter: BackdropFilter| shaped().with_effect_entries([filter.into()]);
    for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let tints = (0..4).map(|c| BackdropFilter::new(8.0).with_tint(with_channel(c, value)));
        let fallbacks = (0..3).map(|c| {
            let mut filter = BackdropFilter::new(8.0);
            filter.fallback = Some(with_channel(c, value));
            filter
        });
        for filter in tints.chain(fallbacks) {
            match store(filter) {
                Err(Error::InvalidEffect(detail)) => {
                    assert!(detail.contains("color"), "{detail}");
                }
                other => panic!("{filter:?}: {other:?}"),
            }
        }
    }
    for channel in 0..4 {
        for value in [-0.0, -0.5, 1.5] {
            let tint = with_channel(channel, value);
            let l = store(BackdropFilter::new(8.0).with_tint(tint)).expect("hữu hạn");
            assert_eq!(bits(l.backdrop().expect("có").tint), bits(tint));
            assert_eq!(l, l.clone());
        }
    }
}

/// X4, I-K15: trường gán thẳng được kẹp lại lúc lưu; alpha của `fallback` luôn thành 1, kể cả từ NaN.
#[test]
fn with_effect_entries_forces_fallback_alpha() {
    for alpha in [0.0, 0.3, f32::NAN, f32::INFINITY] {
        let mut raw = BackdropFilter::new(8.0);
        raw.fallback = Some(with_channel(3, alpha));
        raw.sigma = f32::NAN;
        raw.saturation = f32::NAN;
        raw.brightness = f32::INFINITY;
        raw.noise = f32::NAN;
        raw.highlight = 7.0;
        let l = shaped()
            .with_effect_entries([raw.into()])
            .expect("kẹp, không lỗi");
        let stored = l.backdrop().expect("có");
        assert_eq!(stored.fallback, Some(with_channel(3, 1.0)), "{alpha}");
        assert_eq!(
            [stored.sigma, stored.saturation, stored.brightness],
            [0.0, 1.0, 4.0]
        );
        assert_eq!([stored.noise, stored.highlight], [0.0, 1.0]);
        assert_eq!(l, l.clone());
    }
}

/// `Noise` nằm trong danh sách nội bộ, không lộ ở `effects()`, tính vào trần bộ lọc nội dung (WP-GLASS `gl2`).
#[test]
fn with_effect_entries_accepts_noise() {
    let grain = |amount: f32| EffectEntry::from(Noise::new(amount).with_seed(3));
    let l = layer()
        .with_effect_entries([grain(9.0), blur(1.0).into()])
        .expect("hạt không cần hình");
    assert_eq!(l.effect_entries(), [grain(1.0), blur(1.0).into()]);
    assert_eq!(l.effects(), [blur(1.0)]);
    assert_eq!(l.backdrop(), None);
    let full = vec![grain(0.5); MAX_EFFECTS_PER_LAYER];
    let with = |more: EffectEntry| {
        let entries = full.iter().copied().chain([more]);
        shaped().with_effect_entries(entries)
    };
    assert!(with(BackdropFilter::new(1.0).into()).is_ok());
    assert!(matches!(with(grain(0.5)), Err(Error::InvalidEffect(_))));
}

/// `ColorMatrix` nằm trong danh sách nội bộ như `Noise`: không lộ ở `effects()`, không cần hình, tính vào trần bộ lọc;
/// hai ma trận liền nhau không gộp (ADR 0019 QĐ-6) và `==` so cả hệ số.
#[test]
fn with_effect_entries_accepts_color_matrix() {
    let dim = |b: f32| EffectEntry::from(ColorMatrix::brightness(b));
    let build = |b: f32| {
        layer()
            .with_effect_entries([dim(2.0), dim(b), blur(1.0).into()])
            .expect("ma trận không cần hình")
    };
    let l = build(0.5);
    assert_eq!(l.effect_entries(), [dim(2.0), dim(0.5), blur(1.0).into()]);
    assert_eq!(l.effects(), [blur(1.0)]);
    assert_eq!(l.backdrop(), None);
    assert_eq!(l, build(0.5));
    assert_ne!(l, build(0.25), "chỉ khác hệ số");
    let with = |more: EffectEntry| {
        let entries = [dim(0.5); MAX_EFFECTS_PER_LAYER].into_iter().chain([more]);
        shaped().with_effect_entries(entries)
    };
    assert!(with(BackdropFilter::new(1.0).into()).is_ok());
    assert!(matches!(with(dim(0.5)), Err(Error::InvalidEffect(_))));
}

/// I-B14 cho trường gán thẳng của `ColorMatrix` và `Noise`: lớp lưu bản đã chuẩn hoá, nên `==` với bản sao luôn đúng.
#[test]
fn with_effect_entries_normalizes_direct_fields() {
    let store = |entry: EffectEntry| {
        let l = layer()
            .with_effect_entries([entry])
            .expect("chuẩn hoá, không lỗi");
        assert_eq!(l, l.clone(), "{entry:?}");
        l.effect_entries()[0]
    };
    let stored_bits = |matrix: ColorMatrix| match store(matrix.into()) {
        EffectEntry::ColorMatrix(stored) => stored.m.map(f32::to_bits),
        other => panic!("{other:?}"),
    };
    for at in [0, 4, 19] {
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut matrix = ColorMatrix::brightness(0.5);
            matrix.m[at] = bad;
            assert_eq!(store(matrix.into()), ColorMatrix::IDENTITY.into());
        }
    }
    let top = f32::from_bits(0x5F80_0000);
    let mut inside = ColorMatrix::IDENTITY;
    inside.m[..5].copy_from_slice(&[-3.5, top, -top, 1.5, 0.1]);
    let want = inside.m.map(f32::to_bits);
    inside.m[5] = -0.0;
    assert_eq!(stored_bits(inside), want);
    let mut huge = ColorMatrix::IDENTITY;
    let mut want = huge.m;
    huge.m[..4].copy_from_slice(&[f32::MAX, f32::MAX, -f32::MAX, -f32::MAX]);
    want[..4].copy_from_slice(&[top, top, -top, -top]);
    assert_eq!(stored_bits(huge), want.map(f32::to_bits));
    for (raw, want) in [(f32::NAN, 0.0), (2.0, 1.0), (-1.0, 0.0)] {
        let mut noise = Noise::new(0.5).with_seed(9);
        noise.amount = raw;
        assert_eq!(store(noise.into()), Noise::new(want).with_seed(9).into());
    }
}

/// WP-BACKDROP 3.1, bảng `effect_ram` mốc `gl2` (cận đăng ký trước, không nới ở đây): cỡ kiểu và byte cấp cho danh sách
/// dài nhất, gồm đầu `Arc`.
#[test]
fn effect_list_stays_within_the_registered_memory() {
    use std::mem::size_of;
    let (effect, entry, list) = (
        size_of::<Effect>(),
        size_of::<EffectEntry>(),
        size_of::<EffectList>(),
    );
    let bytes = 2 * size_of::<usize>() + list + 5 * entry + MAX_EFFECTS_PER_LAYER * effect;
    eprintln!(
        "MEASURED size_of: Effect {effect} B, EffectEntry {entry} B, EffectList {list} B, LayerPrimitive {} B; mỗi lớp {bytes} B",
        size_of::<LayerPrimitive>()
    );
    assert!(effect <= 32 && entry <= 84 && bytes <= 612);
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
