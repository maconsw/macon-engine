//! Cạnh có viền của từng tứ giác (`set_quad_edges`, ADR 0023 mục 8): ảnh so với tham chiếu CPU `reference_with`, nhà nhiều lô không có
//! vạch giữa, và cái giá khi dùng hay không dùng.

use super::look::{SHADE, check, draw_with, lots_and_hidden};
use super::*;

const SIDES: [QuadEdges; 4] = [
    QuadEdges::TOP,
    QuadEdges::RIGHT,
    QuadEdges::BOTTOM,
    QuadEdges::LEFT,
];

/// Đủ 16 tổ hợp cạnh, lần lượt theo số thứ tự hình.
fn every_choice(i: usize) -> QuadEdges {
    (0..4)
        .filter(|k| i >> k & 1 == 1)
        .fold(QuadEdges::NONE, |edges, k| edges | SIDES[k])
}

/// Số hình trong nhóm thử của `check` không đủ để mỗi tổ hợp gặp cả hình đục lẫn hình mờ: đảo thứ tự cho lượt thứ hai.
fn every_choice_reversed(i: usize) -> QuadEdges {
    every_choice(47 - i)
}

#[test]
fn chosen_edges_match_the_cpu_reference() {
    // Mảnh hơn 1 px; vài px; hơn một nửa và dưới cả cạnh ngắn (7 đơn vị); rộng hơn cả hình.
    for edges in [every_choice, every_choice_reversed] {
        let looks = [0.4, 1.7, 4.5, 30.0].map(|width| Look {
            outline: Some((width, SHADE)),
            edges: Some(edges),
            ..Look::default()
        });
        check(&looks);
        check(&looks.map(|look| Look {
            seamless: true,
            ..look
        }));
        check(&looks.map(|look| Look {
            min_size: 9.5,
            seamless: true,
            ..look
        }));
    }
}

/// Viền của MỘT cạnh rộng bằng hay hơn cả hình một chút, `seamless`: toàn màu viền, kể cả pixel ở cạnh đối diện không viền.
#[test]
fn one_wide_edge_covers_the_whole_seamless_quad() {
    for msaa in [Msaa::Off, Msaa::X4] {
        let Some(mut r) = renderer_with(false, msaa) else {
            return;
        };
        for turn in [0.0, 0.3] {
            let quads = [Quad::new([48.3, 32.2], [4.0, 4.0], BLUE).with_rotation(turn)];
            let group = r.create_quads(&quads).expect("create");
            for (side, edges) in SIDES.into_iter().zip([
                (|_| QuadEdges::TOP) as fn(usize) -> QuadEdges,
                |_| QuadEdges::RIGHT,
                |_| QuadEdges::BOTTOM,
                |_| QuadEdges::LEFT,
            ]) {
                r.set_quad_edges(group, 0, &[side]).expect("edges");
                for width in [3.5, 4.0, 4.5, 5.9] {
                    let look = Look {
                        outline: Some((width, RED)),
                        seamless: true,
                        edges: Some(edges),
                        ..Look::default()
                    };
                    let camera = Camera2d::new([48.0, 32.0], 1.0);
                    let image = draw(&mut r, &list_of(draw_with(group, camera, look)));
                    let expected = reference_with(&quads, full(), &camera, 1.0, Color::WHITE, look);
                    let diff = image.max_channel_diff(&expected);
                    assert!(
                        diff.is_some_and(|d| d <= 2),
                        "{msaa:?} {side:?} rộng {width} xoay {turn}: {diff:?}"
                    );
                }
            }
        }
    }
}

/// Tên cạnh đúng phía, và xoay theo hình: `TOP` ở trên khi chưa xoay, sang phải khi xoay 90° theo chiều kim đồng hồ.
#[test]
fn each_name_is_its_own_side() {
    let Some(mut r) = renderer() else { return };
    // Điểm trong dải viền ở giữa mỗi cạnh, theo thứ tự trên, phải, dưới, trái của MÀN HÌNH.
    let at = [(48, 23), (57, 32), (48, 40), (39, 32)];
    for quarter in 0..4 {
        let turn = quarter as f32 * std::f32::consts::FRAC_PI_2;
        let quad = Quad::new([48.0, 32.0], [20.0, 20.0], BLUE).with_rotation(turn);
        let group = r.create_quads(&[quad]).expect("create");
        let camera = Camera2d::new([48.0, 32.0], 1.0);
        let list = list_of(QuadGroupPrimitive::new(group, full(), camera).with_outline(3.0, RED));
        for (k, side) in SIDES.into_iter().enumerate() {
            r.set_quad_edges(group, 0, &[side]).expect("edges");
            let image = draw(&mut r, &list);
            for (place, (x, y)) in at.into_iter().enumerate() {
                let ink = place == (k + quarter) % 4;
                let expected = if ink {
                    [255, 0, 0, 255]
                } else {
                    [0, 0, 255, 255]
                };
                assert_eq!(
                    image.pixel(x, y),
                    expected,
                    "{side:?} xoay {quarter} × 90°, chỗ {place}"
                );
            }
            // Dải chạy tới hết hình: ở góc cũng là viền, không vát.
            if k == 0 && quarter == 0 {
                assert_eq!(image.pixel(38, 22), [255, 0, 0, 255], "góc trái");
                assert_eq!(image.pixel(57, 24), [255, 0, 0, 255], "góc phải");
            }
        }
    }
}

/// Lưới 3 × 2 lô cỡ 9 × 12 quanh giữa ảnh, xoay `turn`; mỗi lô chỉ có viền ở cạnh ngoài của cả lưới.
fn building(turn: f64) -> (Vec<Quad>, Vec<QuadEdges>) {
    let (sin, cos) = turn.sin_cos();
    (0..6)
        .map(|i| {
            let (column, row) = (i % 3, i / 3);
            let (x, y) = ((column as f64 - 1.0) * 9.0, (row as f64 - 0.5) * 12.0);
            let center = [48.0 + x * cos - y * sin, 32.0 + x * sin + y * cos];
            let quad = Quad::new(center, [9.0, 12.0], BLUE).with_rotation(turn as f32);
            let mut edges = [QuadEdges::TOP, QuadEdges::BOTTOM][row];
            match column {
                0 => edges = edges | QuadEdges::LEFT,
                2 => edges = edges | QuadEdges::RIGHT,
                _ => {}
            }
            (quad, edges)
        })
        .unzip()
}

/// Nhà sáu lô trông như một hình liền có viền: không vạch giữa, dải viền không đứt ở chỗ hai lô gặp nhau. Đối chứng: đủ bốn cạnh
/// thì có vạch.
#[test]
fn a_building_of_many_lots_looks_like_one_shape() {
    for msaa in [Msaa::Off, Msaa::X4] {
        let Some(mut r) = renderer_with(false, msaa) else {
            return;
        };
        for turn in [0.0, 0.13, 0.4, std::f64::consts::FRAC_PI_4] {
            let (lots, edges) = building(turn);
            let whole = Quad::new([48.0, 32.0], [27.0, 24.0], BLUE).with_rotation(turn as f32);
            let whole = r.create_quads(&[whole]).expect("create");
            let group = r.create_quads(&lots).expect("create");
            for width in [0.6, 1.0, 2.5] {
                let look = Look {
                    outline: Some((width, SHADE)),
                    seamless: true,
                    ..Look::default()
                };
                let camera = Camera2d::new([48.0, 32.0], 1.0);
                let expected = draw(&mut r, &list_of(draw_with(whole, camera, look)));
                let list = list_of(draw_with(group, camera, look));
                // Pixel có tâm trong nhà. Ngoài mép còn chấm đậm của `seamless` (ADR 0023 mục 6), không phải việc của viền.
                let (sin, cos) = turn.sin_cos();
                let inside: Vec<(u32, u32)> = (0..96)
                    .flat_map(|x| (0..64).map(move |y| (x, y)))
                    .filter(|&(x, y)| {
                        let (dx, dy) = (f64::from(x) - 47.5, f64::from(y) - 31.5);
                        (dx * cos + dy * sin).abs() < 13.5 && (dy * cos - dx * sin).abs() < 12.0
                    })
                    .collect();
                assert!(inside.len() > 600, "{} pixel", inside.len());
                let worst = |image: &Image| {
                    let diff = |&(x, y): &(u32, u32)| {
                        let (a, b) = (image.pixel(x, y), expected.pixel(x, y));
                        (0..4).map(|c| a[c].abs_diff(b[c])).max().unwrap_or(0)
                    };
                    inside.iter().map(diff).max().unwrap_or(0)
                };
                r.set_quad_edges(group, 0, &edges).expect("edges");
                let image = draw(&mut r, &list);
                let at = format!("{msaa:?} xoay {turn} viền {width}");
                assert!(worst(&image) <= 2, "{at}: lệch {}", worst(&image));
                r.set_quad_edges(group, 0, &[QuadEdges::ALL; 6])
                    .expect("edges");
                let lined = draw(&mut r, &list);
                assert!(worst(&lined) > 40, "{at}: đối chứng không có vạch");
            }
        }
    }
}

/// Đủ bốn cạnh trong buffer phụ, hay tắt viền: ảnh giống TỪNG BYTE nhóm chưa từng đặt cạnh. Không cạnh nào: như không viền.
#[test]
fn edges_without_effect_change_no_byte() {
    for msaa in [Msaa::Off, Msaa::X4] {
        let Some(mut r) = renderer_with(false, msaa) else {
            return;
        };
        let quads = lots_and_hidden();
        let count = quads.len();
        let plain = r.create_quads(&quads).expect("create");
        let edged = r.create_quads(&quads).expect("create");
        let camera = Camera2d::new([36.3, 22.6], 1.3).with_rotation(0.7);
        for seamless in [false, true] {
            for (min_size, width) in [(0.0, 0.4), (0.0, 1.7), (0.0, 30.0), (9.5, 1.7)] {
                let look = Look {
                    min_size,
                    outline: Some((width, SHADE)),
                    seamless,
                    ..Look::default()
                };
                let bare = Look {
                    outline: None,
                    ..look
                };
                let image = |r: &mut OffscreenRenderer, group, look| {
                    draw(r, &list_of(draw_with(group, camera, look)))
                };
                let (lined, unlined) = (image(&mut r, plain, look), image(&mut r, plain, bare));
                assert_ne!(lined.max_channel_diff(&unlined), Some(0), "cảnh trống");
                // Buffer phụ phải có thật trước khi đặt lại đủ bốn cạnh.
                r.set_quad_edges(edged, 0, &vec![QuadEdges::NONE; count])
                    .expect("none");
                let at = format!("{msaa:?} {look:?}");
                let none = image(&mut r, edged, look);
                assert!(
                    none.max_channel_diff(&unlined).is_some_and(|d| d <= 1),
                    "{at}: không cạnh nào"
                );
                let off = image(&mut r, edged, bare);
                assert_eq!(off.max_channel_diff(&unlined), Some(0), "{at}: tắt viền");
                r.set_quad_edges(edged, 0, &vec![QuadEdges::ALL; count])
                    .expect("all");
                let all = image(&mut r, edged, look);
                assert_eq!(all.max_channel_diff(&lined), Some(0), "{at}: đủ cạnh");
            }
        }
    }
}

/// Không dùng thì không tốn gì. Lần đầu tắt một cạnh: 4 byte GPU mỗi hình của nhóm, tải 4 byte mỗi hình được nêu; khung vẫn 256 byte,
/// một lượt, một buffer. Huỷ nhóm trả hết.
#[test]
fn edges_cost_memory_only_when_used() {
    let Some(mut r) = renderer() else { return };
    let base = r.resource_stats().gpu_bytes_held;
    let count = 1000;
    let group = r.create_quads(&lots(100, 10, [0.0, 0.0])).expect("create");
    let state = |r: &OffscreenRenderer| {
        let held = r.resource_stats().gpu_bytes_held - base;
        (held, r.gpu.quad_bytes_uploaded())
    };
    let outlined = QuadGroupPrimitive::new(group, full(), Camera2d::new([40.0, 30.0], 1.0))
        .with_outline(1.0, SHADE);
    let start = state(&r);
    assert_eq!(start.0, 28 * count);
    r.set_quad_edges(group, 7, &[QuadEdges::ALL; 5])
        .expect("đủ cạnh");
    assert_eq!(state(&r), start, "đủ cạnh thì không cần buffer");
    let cost = |r: &mut OffscreenRenderer| {
        draw(r, &list_of(outlined));
        let stats = r.last_frame_stats();
        (stats.instance_bytes, stats.batches, stats.buffers_created)
    };
    assert_eq!(cost(&mut r), (256, 1, 1));
    assert!(!r.gpu.quad_edge_pipeline_created());
    // Khung đã vẽ giữ thêm đích: từ đây so phần tăng.
    let drawn = state(&r);
    r.set_quad_edges(group, 7, &[QuadEdges::TOP, QuadEdges::ALL])
        .expect("tắt cạnh");
    assert_eq!(state(&r), (drawn.0 + 4 * count, drawn.1 + 8));
    r.set_quad_edges(group, 0, &[QuadEdges::NONE; 3])
        .expect("lần hai");
    assert_eq!(state(&r), (drawn.0 + 4 * count, drawn.1 + 8 + 12));
    // Tắt viền: vẫn pipeline thường.
    draw(&mut r, &list_of(outlined.with_outline(0.0, SHADE)));
    assert!(!r.gpu.quad_edge_pipeline_created());
    assert_eq!(cost(&mut r), (256, 1, 1));
    assert!(r.gpu.quad_edge_pipeline_created());
    r.destroy_quads(group).expect("destroy");
    draw(&mut r, &DisplayList::new());
    draw(&mut r, &DisplayList::new());
    assert_eq!(state(&r).0, drawn.0 - 28 * count);
}

/// Đặt một đoạn: hình ngoài đoạn giữ đủ bốn cạnh. `update_quads` và `set_quad_colors` không đổi cạnh.
#[test]
fn edges_stay_until_they_are_set_again() {
    let Some(mut r) = renderer() else { return };
    let mut quads = lots(7, 6, [0.0, 0.0]);
    let group = r.create_quads(&quads).expect("create");
    r.set_quad_edges(group, 10, &[QuadEdges::NONE; 6])
        .expect("edges");
    r.set_quad_edges(group, 12, &[QuadEdges::LEFT; 2])
        .expect("edges");
    for quad in &mut quads[8..14] {
        quad.rotation += 0.5;
        quad.color = RED;
    }
    r.update_quads(group, 8, &quads[8..14]).expect("update");
    r.set_quad_colors(group, 13, &[BLUE]).expect("colors");
    quads[13].color = BLUE;
    let look = Look {
        outline: Some((1.7, SHADE)),
        edges: Some(|i| match i {
            12 | 13 => QuadEdges::LEFT,
            10..16 => QuadEdges::NONE,
            _ => QuadEdges::ALL,
        }),
        ..Look::default()
    };
    let camera = Camera2d::new([36.3, 22.6], 1.0);
    let image = draw(&mut r, &list_of(draw_with(group, camera, look)));
    let expected = reference_with(&quads, full(), &camera, 1.0, Color::WHITE, look);
    assert!(image.max_channel_diff(&expected).is_some_and(|d| d <= 2));
}

/// Buffer phụ không vừa ngân sách: `Budget`, không byte, không cạnh nào đổi; nới ra thì được. Byte của nhóm vừa huỷ dùng lại được.
#[test]
fn edges_count_against_the_budget() {
    let Some(mut r) = renderer() else { return };
    let quads = lots(100, 100, [0.0, 0.0]);
    let group = r.create_quads(&quads).expect("create");
    let spare = r.create_quads(&quads[..2000]).expect("create");
    let (held, uploaded) = (
        r.resource_stats().gpu_bytes_held,
        r.gpu.quad_bytes_uploaded(),
    );
    r.set_budget(ResourceBudget::new(held + 39_999, u64::MAX));
    let refused = r.set_quad_edges(group, 0, &[QuadEdges::TOP]);
    assert!(matches!(refused, Err(Error::Budget(_))), "{refused:?}");
    assert_eq!(r.resource_stats().gpu_bytes_held, held);
    assert_eq!(r.gpu.quad_bytes_uploaded(), uploaded);
    // 56.000 byte của nhóm kia bù đủ.
    r.destroy_quads(spare).expect("destroy");
    r.set_quad_edges(group, 0, &[QuadEdges::TOP])
        .expect("lấy lại byte");
    assert_eq!(r.resource_stats().gpu_bytes_held, held - 28 * 2000 + 40_000);
}

/// Mất device khi nhóm đã có buffer cạnh: đổi cạnh là `DeviceLost`; huỷ vẫn được và trả đủ byte của cả nhóm lẫn cạnh, dù huỷ là
/// lời gọi đầu tiên thấy device mất hay tới sau.
#[test]
fn a_lost_device_returns_the_bytes_of_the_edges() {
    let Some(mut r) = renderer() else { return };
    let base = r.resource_stats().gpu_bytes_held;
    let groups = [(); 2].map(|()| {
        let group = r.create_quads(&lots(10, 10, [0.0, 0.0])).expect("create");
        r.set_quad_edges(group, 0, &[QuadEdges::TOP])
            .expect("edges");
        group
    });
    assert_eq!(r.resource_stats().gpu_bytes_held, base + 2 * 32 * 100);
    r.simulate_device_lost();
    for (group, left) in groups.into_iter().zip([1, 0]) {
        assert_eq!(r.destroy_quads(group), Ok(()));
        assert_eq!(r.resource_stats().gpu_bytes_held, base + left * 32 * 100);
        // Nhóm còn lại (nếu có) vẫn chỉ báo mất device.
        let refused = r.set_quad_edges(groups[1], 0, &[QuadEdges::ALL]);
        assert!(matches!(refused, Err(Error::DeviceLost(_))), "{refused:?}");
    }
}

/// Lượt có cạnh riêng nằm giữa lượt thường, trong clip bo góc, ở 1 và 4 mẫu, và vẽ lại một phần: cùng ảnh với vẽ thẳng.
#[test]
fn edged_groups_mix_with_clips_and_plain_groups() {
    for msaa in [Msaa::Off, Msaa::X4] {
        let Some(mut r) = renderer_with(true, msaa) else {
            return;
        };
        let view = rect(12.0, 8.0, 40.0, 40.0);
        let quad = Quad::new([0.0, 0.0], [30.0, 30.0], BLUE);
        let [plain, edged] = [(); 2].map(|()| r.create_quads(&[quad]).expect("create"));
        r.set_quad_edges(edged, 0, &[QuadEdges::TOP])
            .expect("edges");
        let at = |group, view| {
            QuadGroupPrimitive::new(group, view, Camera2d::new([0.0, 0.0], 1.0))
                .with_outline(4.0, RED)
        };
        let mut inner = list_of(at(edged, view));
        inner.push_quads(at(plain, rect(52.0, 8.0, 40.0, 40.0)));
        let shape = ClipShape::rounded_rect(rect(0.0, 0.0, 96.0, 64.0), 20.0);
        let mut list = DisplayList::new();
        list.push_clip(ClipGroup::new(shape, inner.clone()).expect("clip"));
        for list in [&inner, &list] {
            let image = draw(&mut r, list);
            let (red, blue) = ([255, 0, 0, 255], [0, 0, 255, 255]);
            // Hình của mỗi nhóm: 17..47 (hay 57..87) × 13..43.
            assert_eq!(image.pixel(32, 14), red, "{msaa:?}: trên");
            assert_eq!(image.pixel(18, 30), blue, "{msaa:?}: trái tắt");
            assert_eq!(image.pixel(32, 41), blue, "{msaa:?}: dưới tắt");
            assert_eq!(image.pixel(58, 30), red, "{msaa:?}: nhóm thường");
            assert_eq!(image.pixel(72, 41), red, "{msaa:?}: nhóm thường");
        }
        for _ in 0..3 {
            draw(&mut r, &list);
        }
        r.set_quad_edges(edged, 0, &[QuadEdges::BOTTOM | QuadEdges::LEFT])
            .expect("edges");
        let partial = draw(&mut r, &list);
        r.set_retained_target(false);
        let whole = draw(&mut r, &list);
        assert_eq!(partial.max_channel_diff(&whole), Some(0), "{msaa:?}");
        assert_eq!(partial.pixel(32, 41), [255, 0, 0, 255], "{msaa:?}");
        assert_eq!(partial.pixel(32, 14), [0, 0, 255, 255], "{msaa:?}");
    }
}
