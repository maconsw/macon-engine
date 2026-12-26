//! Cỡ nhỏ nhất và viền của lệnh vẽ nhóm (`with_min_size`, `with_outline`, ADR 0023 mục 7), so với tham chiếu CPU `reference_with`.

use super::*;

pub(super) const SHADE: Color = Color::new(0.1, 0.0, 0.3, 0.6);

/// Lệnh vẽ `group` qua `camera` với các tuỳ chọn `look`.
pub(super) fn draw_with(
    group: QuadGroupHandle,
    camera: Camera2d,
    look: Look,
) -> QuadGroupPrimitive {
    let mut quads = QuadGroupPrimitive::new(group, full(), camera)
        .with_seamless(look.seamless)
        .with_min_size(look.min_size as f32);
    if let Some((width, color)) = look.outline {
        quads = quads.with_outline(width as f32, color);
    }
    quads
}

/// Lô của `lots`, thêm hình cỡ 0 (một hay hai cạnh) và hình alpha 0: các hình này phải luôn ẩn.
pub(super) fn lots_and_hidden() -> Vec<Quad> {
    let mut quads = lots(7, 6, [0.0, 0.0]);
    quads[8].size[0] = 0.0;
    quads[16].size = [0.0; 2];
    quads[22].color.a = 0.0;
    quads
}

/// Vẽ với từng `look` ở 1 và 4 mẫu, camera xoay và không xoay, ba tỷ lệ màn hình; mỗi ảnh khớp tham chiếu và khác ảnh khi tắt.
pub(super) fn check(looks: &[Look]) {
    for msaa in [Msaa::Off, Msaa::X4] {
        let Some(mut r) = renderer_with(false, msaa) else {
            return;
        };
        let quads = lots_and_hidden();
        let group = r.create_quads(&quads).expect("create");
        for (camera, scale) in [
            (Camera2d::new([36.3, 22.6], 1.0), 1.0),
            (Camera2d::new([36.3, 22.6], 1.3).with_rotation(0.7), 1.5),
            (Camera2d::new([30.0, 20.0], 0.4).with_rotation(-0.2), 2.0),
        ] {
            let plain = reference(&quads, full(), &camera, scale, Color::WHITE);
            for &look in looks {
                if let Some(edges) = look.edges {
                    let edges: Vec<_> = (0..quads.len()).map(edges).collect();
                    r.set_quad_edges(group, 0, &edges).expect("edges");
                }
                let list = list_of(draw_with(group, camera, look));
                let image = r
                    .render(&list, SIZE, scale, Color::WHITE, None)
                    .expect("render");
                let expected = reference_with(&quads, full(), &camera, scale, Color::WHITE, look);
                let effect = expected.max_channel_diff(&plain);
                assert!(
                    effect.is_some_and(|d| d > 20),
                    "{look:?}: cảnh không thử gì"
                );
                let diff = image.max_channel_diff(&expected);
                assert!(
                    diff.is_some_and(|d| d <= 2),
                    "{msaa:?} {look:?} {camera:?} x{scale}: {diff:?}"
                );
            }
        }
        assert_eq!(skipped(&r), (0, 0));
    }
}

#[test]
fn a_minimum_size_matches_the_cpu_reference() {
    // 14 dp: hơn mọi cạnh; 9,5 dp: chỉ nới cạnh ngắn, trừ camera cuối.
    check(&[14.0, 9.5].map(|min_size| Look {
        min_size,
        ..Look::default()
    }));
}

#[test]
fn an_outline_matches_the_cpu_reference() {
    // Mảnh hơn 1 px, vài px, và rộng hơn cả hình.
    let widths = [0.4, 1.7, 30.0].map(|width| Look {
        outline: Some((width, SHADE)),
        ..Look::default()
    });
    check(&widths);
    check(&[Look {
        outline: Some((1.7, RED)),
        ..Look::default()
    }]);
}

#[test]
fn the_options_work_together() {
    let both = Look {
        min_size: 9.5,
        outline: Some((1.2, SHADE)),
        ..Look::default()
    };
    check(&[
        both,
        Look {
            seamless: true,
            ..both
        },
        Look {
            min_size: 0.0,
            seamless: true,
            ..both
        },
        Look {
            outline: None,
            seamless: true,
            ..both
        },
    ]);
}

/// Đường mảnh thu còn 0,05 px vẫn dày 3 px ở mọi góc xoay và vị trí lẻ: tổng độ phủ là diện tích mới, không nhấp nháy khi dịch.
#[test]
fn a_thin_road_keeps_its_minimum_width() {
    for msaa in [Msaa::Off, Msaa::X4] {
        let Some(mut r) = renderer_with(false, msaa) else {
            return;
        };
        for turn in [0.0, 0.3, std::f32::consts::FRAC_PI_4] {
            let road = Quad::new([0.0, 0.0], [4000.0, 5.0], Color::WHITE).with_rotation(turn);
            let group = r.create_quads(&[road]).expect("create");
            for shift in [[0.0, 0.0], [50.0, 50.0], [27.0, 61.0]] {
                let camera = Camera2d::new(shift, 0.01);
                let quads = QuadGroupPrimitive::new(group, full(), camera).with_min_size(3.0);
                let image = r
                    .render(&list_of(quads), SIZE, 1.0, Color::BLACK, None)
                    .expect("render");
                let light = |code: &[u8]| srgb_to_linear(f64::from(code[0]) / 255.0);
                let total: f64 = image.rgba.chunks(4).map(light).sum();
                assert!(
                    (total - 120.0).abs() < 1.0,
                    "{msaa:?} xoay {turn} dịch {shift:?}: {total} thay vì 120"
                );
            }
            r.destroy_quads(group).expect("destroy");
        }
    }
}

/// Tắt, hoặc bật mà không có tác dụng (bề rộng 0, alpha 0, cỡ nhỏ nhất dưới mọi cạnh): ảnh giống TỪNG BYTE khi không đặt gì.
#[test]
fn options_without_effect_change_no_byte() {
    for msaa in [Msaa::Off, Msaa::X4] {
        let Some(mut r) = renderer_with(false, msaa) else {
            return;
        };
        let group = r.create_quads(&lots_and_hidden()).expect("create");
        let camera = Camera2d::new([36.3, 22.6], 1.3).with_rotation(0.7);
        for seamless in [false, true] {
            let plain = QuadGroupPrimitive::new(group, full(), camera).with_seamless(seamless);
            let expected = draw(&mut r, &list_of(plain));
            let clear = Color::new(1.0, 0.0, 0.0, 0.0);
            for quads in [
                plain.with_min_size(0.0),
                plain.with_min_size(7.0),
                plain.with_outline(0.0, RED),
                plain.with_outline(3.0, clear),
            ] {
                let image = draw(&mut r, &list_of(quads));
                assert_eq!(image.max_channel_diff(&expected), Some(0), "{quads:?}");
            }
        }
    }
}

/// Khi tắt: nhóm không xoay giống TỪNG BYTE cùng cảnh vẽ bằng `Primitive::Rect`, là mã không dùng `quads.wgsl`.
///
/// Cảnh chọn để hai công thức độ phủ bằng nhau và tính đúng trong `f32`, nên không phụ thuộc card: kênh màu là 0 hay 1, toạ độ là
/// bội của 1/8, và hình từ 1 px trở lên chỉ lẻ pixel trên một trục (ở góc lẻ cả hai trục, SDF của rect khác diện tích).
#[test]
fn quads_without_options_match_rects_byte_for_byte() {
    // Trái, trên, rộng, cao (đơn vị bản đồ) và màu.
    let shapes = [
        ([8.0, 8.0, 24.0, 16.0], RED),
        ([20.5, 12.0, 20.0, 20.0], BLUE),
        ([44.0, 6.25, 16.0, 13.5], Color::BLACK),
        ([28.0, 4.0, 24.5, 40.0], Color::new(0.0, 1.0, 0.0, 0.6)),
        // Mảnh hay nhỏ hơn 1 px.
        ([4.0, 50.25, 80.0, 0.5], Color::BLACK),
        ([70.25, 4.0, 0.25, 48.0], RED),
        ([76.5, 20.25, 0.5, 0.25], BLUE),
    ];
    let quads = shapes.map(|([x, y, w, h], color)| {
        let center = [f64::from(x + w / 2.0), f64::from(y + h / 2.0)];
        Quad::new(center, [w, h], color)
    });
    for msaa in [Msaa::Off, Msaa::X4] {
        let Some(mut r) = renderer_with(false, msaa) else {
            return;
        };
        let group = r.create_quads(&quads).expect("create");
        for (zoom, scale) in [(1.0, 1.0), (0.5, 1.0), (0.5, 2.0), (2.0, 1.0)] {
            let camera = Camera2d::new([48.0, 32.0], zoom);
            let list = list_of(QuadGroupPrimitive::new(group, full(), camera));
            let image = r
                .render(&list, SIZE, scale, Color::WHITE, None)
                .expect("render quads");
            let mut rects = DisplayList::new();
            for ([x, y, w, h], color) in shapes {
                let at = camera.to_screen(full(), [f64::from(x), f64::from(y)]);
                let size = Size::new(w * zoom as f32, h * zoom as f32);
                rects.push_rect(RectPrimitive::new(Rect::new(at, size), color));
            }
            let expected = r
                .render(&rects, SIZE, scale, Color::WHITE, None)
                .expect("render rects");
            assert!(expected.rgba.chunks(4).any(|p| p != [255; 4]), "cảnh trống");
            assert_eq!(
                image.max_channel_diff(&expected),
                Some(0),
                "{msaa:?} zoom {zoom} x{scale}"
            );
        }
        assert_eq!(skipped(&r), (0, 0));
    }
}

/// Số âm hay không hữu hạn, và số tràn khi nhân tỷ lệ: bỏ lệnh vẽ và đếm. Kênh màu viền sai thì kẹp như màu hình.
#[test]
fn bad_options_skip_the_group() {
    let Some(mut r) = renderer() else { return };
    let quad = Quad::new([48.0, 32.0], [20.0, 20.0], BLUE);
    let group = r.create_quads(&[quad]).expect("create");
    let plain = QuadGroupPrimitive::new(group, full(), Camera2d::new([48.0, 32.0], 1.0));
    let mut expected = 0;
    for bad in [-1.0, f32::NAN, f32::INFINITY] {
        for quads in [plain.with_min_size(bad), plain.with_outline(bad, RED)] {
            let image = draw(&mut r, &list_of(quads));
            expected += 1;
            assert_eq!(skipped(&r), (expected, 0), "{quads:?}");
            assert_eq!(image.pixel(48, 32), [255; 4]);
        }
    }
    let odd = Color::new(7.0, f32::NAN, -1.0, 1.0);
    let image = draw(&mut r, &list_of(plain.with_outline(4.0, odd)));
    assert_eq!(skipped(&r), (expected, 0));
    assert_eq!(image.pixel(40, 32), [255, 0, 0, 255], "viền");
    assert_eq!(image.pixel(48, 32), [0, 0, 255, 255], "ruột");
}

/// Hình đục chung cạnh, `seamless` và viền: không pixel nào trong lòng lộ nền trắng.
#[test]
fn outlined_quads_that_share_edges_show_no_background() {
    let Some(mut r) = renderer() else { return };
    let quads: Vec<_> = (0..48)
        .map(|i| {
            let at = [f64::from(i % 8) * 9.0 + 16.5, f64::from(i / 8) * 8.0 + 12.0];
            let camera = Camera2d::new([48.0, 32.0], 1.0).with_rotation(-0.13);
            let at = camera.to_map(full(), Point::new(at[0] as f32, at[1] as f32));
            Quad::new(at, [9.0, 8.0], Color::BLACK).with_rotation(0.13)
        })
        .collect();
    let group = r.create_quads(&quads).expect("create");
    let camera = Camera2d::new([48.0, 32.0], 1.0);
    let lightest = |r: &mut OffscreenRenderer, seamless: bool| {
        let quads = QuadGroupPrimitive::new(group, full(), camera)
            .with_seamless(seamless)
            .with_outline(1.0, RED);
        let image = draw(r, &list_of(quads));
        let inside = (20..44).flat_map(|y| (24..72).map(move |x| (x, y)));
        // Hình đen, viền đỏ: kênh lục chỉ có thể tới từ nền.
        inside.map(|(x, y)| image.pixel(x, y)[1]).max()
    };
    assert_eq!(lightest(&mut r, true), Some(0));
    assert!(lightest(&mut r, false) > Some(80), "đối chứng");
}

/// Đổi tuỳ chọn không tải thêm byte, lượt vẽ hay buffer, làm hỏng cả ô `rect`; clip, viewport và vẽ lại một phần khớp vẽ cả khung.
#[test]
fn the_options_cost_nothing_and_stay_inside_their_view() {
    let Some(mut r) = renderer_with(true, Msaa::Off) else {
        return;
    };
    let group = r.create_quads(&lots_and_hidden()).expect("create");
    let camera = Camera2d::new([36.3, 22.6], 1.0);
    let view = rect(10.0, 10.0, 40.0, 30.0);
    let plain = QuadGroupPrimitive::new(group, view, camera);
    let styled = plain.with_min_size(14.0).with_outline(1.5, RED);
    for _ in 0..3 {
        draw(&mut r, &list_of(plain));
    }
    let uploaded = r.gpu.quad_bytes_uploaded();
    let cost = |r: &OffscreenRenderer| {
        let stats = r.last_frame_stats();
        (stats.instance_bytes, stats.batches, stats.buffers_created)
    };
    let moved = Camera2d::new([36.0, 22.0], 1.0);
    draw(
        &mut r,
        &list_of(QuadGroupPrimitive::new(group, view, moved)),
    );
    let usual = cost(&r);
    let image = draw(&mut r, &list_of(styled));
    assert_eq!(cost(&r), usual, "như khi chỉ đổi camera");
    assert_eq!(r.gpu.quad_bytes_uploaded(), uploaded);
    assert_eq!(r.last_damage().px_merged, 40 * 30);
    for (x, y) in (0..96).flat_map(|x| (0..64).map(move |y| (x, y))) {
        let inside = (10..50).contains(&x) && (10..40).contains(&y);
        assert!(inside || image.pixel(x, y) == [255; 4], "{x},{y}");
    }
    for _ in 0..3 {
        draw(&mut r, &list_of(styled));
    }
    r.set_quad_colors(group, 0, &[RED; 20]).expect("colors");
    let partial = draw(&mut r, &list_of(styled));
    let path = r.last_frame_stats().render_path;
    assert_eq!(path, Some(RenderPath::RetainedPartial));
    r.set_retained_target(false);
    let whole = draw(&mut r, &list_of(styled));
    assert_eq!(partial.max_channel_diff(&whole), Some(0));

    let shape = ClipShape::rounded_rect(rect(12.0, 12.0, 36.0, 26.0), 12.0);
    let mut list = DisplayList::new();
    list.push_clip(ClipGroup::new(shape, list_of(styled)).expect("clip"));
    let clipped = draw(&mut r, &list);
    assert_eq!(clipped.pixel(12, 12), [255; 4], "góc bo");
    assert_eq!(clipped.pixel(30, 25), whole.pixel(30, 25));
}

/// Không khe ở hai chỗ dễ sai: dải mờ tính theo cỡ đã nới, và viền mảnh ở hình xoay 45° không vẽ gì ngoài độ phủ của hình.
#[test]
fn seamless_follows_the_drawn_size_and_its_own_coverage() {
    let grown = Look {
        min_size: 4.0,
        seamless: true,
        ..Look::default()
    };
    let thin = Look {
        outline: Some((0.02, Color::BLACK)),
        seamless: true,
        ..Look::default()
    };
    for msaa in [Msaa::Off, Msaa::X4] {
        let Some(mut r) = renderer_with(false, msaa) else {
            return;
        };
        // 11,588 px: ở 45°, hàng tâm pixel cách mép 0,57 px, chỗ độ phủ không khe đã bằng 0 mà ô pixel vẫn chạm hình.
        for (side, look) in [(0.2, grown), (11.588, thin)] {
            for turn in [0.0, 0.3, std::f32::consts::FRAC_PI_4] {
                for at in [[48.0, 32.0], [48.3, 32.1], [48.5, 32.5]] {
                    let quads = [Quad::new(at, [side; 2], RED).with_rotation(turn)];
                    let group = r.create_quads(&quads).expect("create");
                    let camera = Camera2d::new([48.0, 32.0], 1.0);
                    let list = list_of(draw_with(group, camera, look));
                    let image = r
                        .render(&list, SIZE, 1.0, Color::BLACK, None)
                        .expect("render");
                    let expected = reference_with(&quads, full(), &camera, 1.0, Color::BLACK, look);
                    let diff = image.max_channel_diff(&expected);
                    assert!(
                        diff.is_some_and(|d| d <= 2),
                        "{msaa:?} {look:?} xoay {turn} ở {at:?}: {diff:?}"
                    );
                    r.destroy_quads(group).expect("destroy");
                }
            }
        }
    }
}
