//! Lớp có hình bo góc (WP-LAYER b5, `changes/WP-LAYER.md` 3.4, 3.7, 3.10, 6.1): golden `layer_shape_*` (X21 (a)), mặt nạ ở
//! hình lệch lưới so với mô hình CPU (1 và 4 mẫu, dưới clip bo góc), làm phẳng rect lưới, nội dung lớn hơn hình và lùi theo
//! hộp bao của hình.
//!
//! Mặt nạ của mô hình là đoạn `M ± EPS_M` (`layer_ref::EPS_M`, chốt trước khi có test ở đây).

use super::*;
use crate::graphics::layer_ref::{Mask, RoundedBox};

fn shape(r: Rect, radius: f32) -> LayerShape {
    LayerShape::rounded_rect(r, radius).expect("hình hợp lệ")
}

/// Hình `r` (dp) ở pixel, từ đúng các số `f32` mà engine nhận.
fn box_of(r: Rect, radius: f32, scale: f32) -> RoundedBox {
    let [x, y, w, h] = [r.origin.x, r.origin.y, r.size.width, r.size.height].map(f64::from);
    RoundedBox::from_dp([x, y, x + w, y + h], f64::from(radius), f64::from(scale)).expect("hình")
}

/// Hộp pixel làm tròn ra ngoài.
fn outer(b: &RoundedBox) -> PixelBox {
    pixel_box(
        b.x0.floor() as i64,
        b.y0.floor() as i64,
        b.x1.ceil() as i64,
        b.y1.ceil() as i64,
    )
}

/// Cảnh golden hình (6.2): nền kẻ ô 8 dp, ô `(0, 0)` đen, và hai lớp của `layer_ref::SHAPE_LAYERS`.
fn golden_scene() -> DisplayList {
    let mut list = DisplayList::new();
    for (i, j) in (0..12u8).flat_map(|i| (0..8u8).map(move |j| (i, j))) {
        let (x, y) = (8.0 * f32::from(i), 8.0 * f32::from(j));
        let c = if (i + j) % 2 == 0 {
            Color::BLACK
        } else {
            Color::WHITE
        };
        list.push_rect(solid(rect(x, y, x + 8.0, y + 8.0), c));
    }
    let r = |b: [f64; 4]| rect(b[0] as f32, b[1] as f32, b[2] as f32, b[3] as f32);
    for (at, radius, opacity, content) in lr::SHAPE_LAYERS {
        let content = list_of(&[solid(r(content), color(lr::GREEN))]);
        list.push_layer(layer(content, opacity as f32).with_shape(shape(r(at), radius as f32)));
    }
    list
}

/// X21 (a): golden `layer_shape_1x`, `layer_shape_2x`. Ngoài dải mặt nạ lệch golden CPU đã duyệt ≤ 3 mã (G-L1); trong dải
/// nằm trong khoảng của `M ± EPS_M` nới 3 mã; mọi pixel qua G-L2 (nới 1 mã). Hai lớp D-L L7, target = hộp hình.
#[test]
fn layer_shape_golden() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    for (scale, name) in [(1.0f32, "layer_shape_1x.png"), (2.0, "layer_shape_2x.png")] {
        let Some(mut rig) = Rig::new() else {
            return;
        };
        let (image, work) = rig.draw(&golden_scene(), (96.0, 64.0), scale, TRANSPARENT);
        let c = rig.r.gpu.layer_counts;
        assert_eq!(
            (c.layers, c.flattened, c.culled, c.fallbacks, c.rebuilds),
            (2, 0, 0, 0, 0),
            "{name}: bộ đếm"
        );
        assert_eq!(work.passes, 3, "{name}: passes");
        let boxes = lr::SHAPE_LAYERS.map(|(at, radius, ..)| {
            RoundedBox::from_dp(at, radius, f64::from(scale)).expect("hình")
        });
        for (record, shape) in layer_hooks::records().iter().zip(&boxes) {
            assert_eq!(record.row, LayerRow::L7, "{name}");
            assert_eq!(record.target, Some(outer(shape)), "{name}: T_L");
        }
        let (w, h, golden) = golden_cpu::stored(name);
        assert_eq!((w, h), (image.width, image.height), "{name}: cỡ golden");
        let (mut flat, mut band, mut widest, mut in_band) = (0, 0, 0, 0);
        for (i, (got, want)) in image
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .zip(golden.as_chunks::<4>().0)
            .enumerate()
        {
            let (x, y) = (i as u32 % w, i as u32 / w);
            let center = [f64::from(x) + 0.5, f64::from(y) + 0.5];
            let on_edge = |b: &RoundedBox| (1e-9..1.0 - 1e-9).contains(&b.mask(center));
            if boxes.iter().any(on_edge) {
                let (bg, nodes) = lr::pixel_nodes(lr::Scene::Shape, f64::from(scale), x, y);
                let iv = lr::interval(bg, &nodes, lr::EPS_Q);
                in_band += 1;
                widest = widest.max(iv.width());
                band = band.max(iv.distance(*got, 0..4));
            } else {
                let diff = got.iter().zip(want).map(|(a, b)| a.abs_diff(*b)).max();
                flat = flat.max(diff.unwrap_or(0));
            }
        }
        println!(
            "MEASURED layer b5 golden {name} max_diff_outside_band={flat} band_pixels={in_band} \
             widest_interval={widest} max_distance_in_band={band}"
        );
        assert!(in_band > 0, "{name}: có dải mặt nạ");
        assert!(flat <= 3, "{name}: lệch golden {flat} > 3 (G-L1)");
        assert!(band <= 3, "{name}: dải mặt nạ lệch khoảng {band} > 3");
        check_model(&image, name, |x, y| {
            lr::pixel_nodes(lr::Scene::Shape, f64::from(scale), x, y)
        });
    }
}

/// Mặt nạ của hình lệch lưới so với mô hình (G-L2): góc bo, viên thuốc (bán kính bị kẹp) và rect bán kính 0 lệch lưới; nội
/// dung phủ cả hình hoặc nhỏ hơn hình (target khác hộp hình); 1 và 4 mẫu; nền trắng và trong suốt; không clip và dưới một
/// clip bo góc (mặt nạ của clip nhân thêm một lần).
#[test]
fn layer_shape_matches_model() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let all = rect(0.0, 0.0, 96.0, 64.0);
    let inner = rect(16.0, 8.0, 64.0, 56.0);
    let cases = [
        ("bo góc", rect(10.3, 8.6, 50.7, 40.2), 9.4, all, 0.5),
        (
            "viên thuốc",
            rect(12.25, 6.5, 70.6, 58.1),
            999.0,
            inner,
            1.0,
        ),
        (
            "rect lệch lưới",
            rect(9.8, 10.3, 60.5, 44.9),
            0.0,
            all,
            0.75,
        ),
    ];
    let (clip_rect, clip_radius) = (rect(20.3, 13.6, 56.0, 50.4), 11.0);
    for msaa in [Msaa::Off, Msaa::X4] {
        let Some(mut rig) = Rig::with_msaa(msaa) else {
            return;
        };
        for (name, at, radius, content, opacity) in &cases {
            let primitive = layer(
                list_of(&[solid(*content, color(lr::GREEN))]),
                *opacity as f32,
            )
            .with_shape(shape(*at, *radius));
            for (scale, clipped, clear) in [1.0f32, 1.25, 2.0]
                .into_iter()
                .flat_map(|s| [false, true].map(|c| (s, c)))
                .flat_map(|(s, c)| [Color::WHITE, TRANSPARENT].map(|bg| (s, c, bg)))
            {
                let what = format!("{name}, {msaa:?}, scale {scale}, clip {clipped}, {clear:?}");
                let mut list = DisplayList::new();
                list.push_layer(primitive.clone());
                if clipped {
                    let mut outside = DisplayList::new();
                    outside.push_clip(rounded(clip_rect, clip_radius, list));
                    list = outside;
                }
                let (image, _) = rig.draw(&list, (96.0, 64.0), scale, clear);
                let samples = if msaa == Msaa::Off { 1 } else { 4 };
                assert_eq!(rig.r.gpu.drawn_samples, [samples; 2], "{what}: số mẫu");
                assert_eq!(only_record(&what).row, LayerRow::L7, "{what}");
                let LayerShape::RoundedRect { radius, .. } = shape(*at, *radius);
                let mask = box_of(*at, radius, scale);
                let clip = clipped.then(|| box_of(clip_rect, clip_radius, scale));
                let content = box_of(*content, 0.0, scale);
                let edges = [content.x0, content.y0, content.x1, content.y1];
                let target = outer(&mask).intersect(outer(&content)).expect("target");
                let bg = if clear == Color::WHITE {
                    lr::WHITE
                } else {
                    lr::TRANSPARENT
                };
                let mut on_edge = 0;
                check_model(&image, &what, |x, y| {
                    if !contains(target, x, y) {
                        return (bg, Vec::new());
                    }
                    let p = [f64::from(x) + 0.5, f64::from(y) + 0.5];
                    let mut m = mask.mask_within(p, lr::EPS_M);
                    if let Some(clip) = &clip {
                        let k = clip.mask_within(p, lr::EPS_M);
                        let ((lo, hi), (klo, khi)) = (m.ranges[0], k.ranges[0]);
                        m = Mask {
                            nominal: m.nominal * k.nominal,
                            ranges: vec![(lo * klo, hi * khi)],
                        };
                    }
                    on_edge += usize::from(0.05 < m.nominal && m.nominal < 0.95);
                    let leaf = rect_leaf(lr::GREEN, edges, x, y).into_iter().collect();
                    (bg, vec![Node::masked(*opacity, m, leaf)])
                });
                assert!(on_edge > 20, "{what}: {on_edge} pixel ở mép");
            }
        }
    }
}

/// Hình là rect bán kính 0 trùng lưới pixel: `o = 1` làm phẳng (L4) và bằng `ClipGroup` cùng rect từng byte; `o = 0,5` có
/// target và bằng lớp không hình trong `ClipGroup` đó từng byte.
#[test]
fn layer_shape_grid_rect_is_a_clip() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let at = rect(12.0, 8.0, 84.0, 56.0);
    let size = (96.0, 64.0);
    for scale in [1.0, 1.5] {
        for (opacity, row) in [(1.0, LayerRow::L4), (0.5, LayerRow::L7)] {
            let what = format!("scale {scale}, o = {opacity}");
            let mut plain = DisplayList::new();
            if opacity == 1.0 {
                plain = leaves(1.0, true);
            } else {
                plain.push_layer(layer(leaves(1.0, true), opacity));
            }
            let mut want = DisplayList::new();
            want.push_clip(clipped(at, plain));
            let (want, _) = rig.draw(&want, size, scale, Color::WHITE);
            let mut list = DisplayList::new();
            list.push_layer(layer(leaves(1.0, true), opacity).with_shape(shape(at, 0.0)));
            let (got, _) = rig.draw(&list, size, scale, Color::WHITE);
            assert_eq!(only_record(&what).row, row, "{what}");
            same(&got, &want, &what);
        }
    }
}

/// Nội dung lớn hơn hình (3.6, D-L L7): target đúng hộp hình, không dựng lại. Hai chỗ cùng giữ mực trong `S`: scissor của
/// nội dung và `LayerFacts::effective_ink`. Bỏ riêng chỗ sau (PL-24) không thấy được ở đây
/// (`layer_decision_table_exhaustive` bắt nó); bỏ cả hai (M80), hay bỏ `∩ S` ở `LayerFacts::geometry` (M79), thì test này đỏ.
#[test]
fn layer_content_larger_than_shape() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let content = list_of(&[solid(rect(0.0, 0.0, 96.0, 64.0), color(lr::RED))]);
    let mut list = DisplayList::new();
    list.push_layer(layer(content, 0.5).with_shape(shape(rect(12.0, 8.0, 84.0, 56.0), 8.0)));
    let (_, work) = rig.draw(&list, (96.0, 64.0), 1.0, Color::WHITE);
    let c = rig.r.gpu.layer_counts;
    assert_eq!(
        (c.layers, c.rebuilds, c.overflow_after_rebuild),
        (1, 0, 0),
        "bộ đếm"
    );
    let record = only_record("nội dung lớn hơn hình");
    assert_eq!(record.row, LayerRow::L7);
    assert_eq!(record.target, Some(pixel_box(12, 8, 84, 56)), "T_L");
    assert_eq!(work.transient_peak_bytes, 72 * 48 * 4, "byte");
}

/// Lớp có hình bo góc bị từ chối ngân sách (L5 trước dựng, L8 sau dựng): nội dung nhân 0,5 vẽ thẳng, cắt theo hộp bao của
/// hình (không mặt nạ), từng byte. Hình trùng lưới và lệch lưới.
#[test]
fn fallback_shape_scissors_bbox() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let size = (96.0, 64.0);
    let mut want = DisplayList::new();
    want.push_clip(clipped(rect(12.0, 8.0, 84.0, 56.0), leaves(0.5, true)));
    let (want, _) = rig.draw(&want, size, 1.0, Color::WHITE);
    for at in [rect(12.0, 8.0, 84.0, 56.0), rect(12.3, 8.6, 83.7, 55.2)] {
        for (check, row) in [
            (LayerCheck::Pre, LayerRow::L5),
            (LayerCheck::Final, LayerRow::L8),
        ] {
            let what = format!("{at:?}, {check:?}");
            let mut list = DisplayList::new();
            list.push_layer(layer(leaves(1.0, true), 0.5).with_shape(shape(at, 8.0)));
            layer_hooks::set_deny(Some(Deny {
                check,
                cause: LayerDenial::Demand,
                select: Select::All,
            }));
            let (got, work) = rig.draw(&list, size, 1.0, Color::WHITE);
            let c = rig.r.gpu.layer_counts;
            assert_eq!((c.layers, c.fallbacks), (0, 1), "{what}");
            assert_eq!(work.effects_skipped, 1, "{what}: effects_skipped");
            assert_eq!(only_record(&what).row, row, "{what}");
            same(&got, &want, &what);
        }
    }
}

/// Lớp có hình, lớp không hình và viewport xen kẽ: mỗi lượt ghép lấy đúng target và đúng instance của nó. Mỗi cột bằng từng
/// byte cột đó khi khung chỉ có phần tử ấy, và chung một buffer ghép.
#[test]
fn layer_shapes_mix_with_other_composites() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let push = |list: &mut DisplayList, i: u8| {
        let x = 32.0 * f32::from(i);
        let c = color([40 * i, 220 - 40 * i, 90]);
        let area = rect(x + 2.0, 2.0, x + 30.0, 30.0);
        let content = list_of(&[solid(area, c)]);
        match i {
            0 | 3 => list.push_layer(layer(content, 0.5).with_shape(shape(area, 9.0))),
            1 | 4 => list.push_layer(layer(content, 0.5)),
            _ => list.push_viewport(ViewportPrimitive::new(area, c, DisplayList::new())),
        }
    };
    let size = (160.0, 32.0);
    let mut all = DisplayList::new();
    (0..5).for_each(|i| push(&mut all, i));
    let (image, work) = rig.draw(&all, size, 1.0, Color::WHITE);
    assert_eq!((work.layers, work.passes), (4, 6));
    assert_eq!(work.buffers_created, 2, "một buffer nội dung, một ghép");
    for i in 0..5u8 {
        let mut single = DisplayList::new();
        push(&mut single, i);
        let (alone, _) = rig.draw(&single, size, 1.0, Color::WHITE);
        let left = 32 * u32::from(i);
        for (x, y) in (left..left + 32).flat_map(|x| (0..32).map(move |y| (x, y))) {
            assert_eq!(image.pixel(x, y), alone.pixel(x, y), "cột {i} ({x}, {y})");
        }
        assert_ne!(alone.pixel(left + 16, 16), [255; 4], "cột {i} có mực");
        let rounded = matches!(i, 0 | 3);
        assert_eq!(
            alone.pixel(left + 2, 2) == [255; 4],
            rounded,
            "cột {i}: góc của hình bo"
        );
    }
}
