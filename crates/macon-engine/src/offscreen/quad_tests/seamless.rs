//! `QuadGroupPrimitive::seamless` (ADR 0023, mục 6): hình đục chung cạnh không lộ nền, và những gì tuỳ chọn không được đổi.

use super::*;
use crate::display_list::PathPrimitive;
use crate::graphics::path::{FillRule, PathBuilder};

/// Màu lô; nền là trắng.
const INK: Color = Color::rgb(0.2, 0.4, 0.1);

/// Lưới `columns` × `rows` hình `size` đặt cách nhau `pitch`, quanh `middle`, cả lưới xoay `turn`.
fn tiles(
    (columns, rows): (usize, usize),
    pitch: [f64; 2],
    size: [f32; 2],
    middle: [f64; 2],
    turn: f64,
) -> Vec<Quad> {
    let (sin, cos) = turn.sin_cos();
    (0..columns * rows)
        .map(|i| {
            let x = ((i % columns) as f64 - (columns - 1) as f64 / 2.0) * pitch[0];
            let y = ((i / columns) as f64 - (rows - 1) as f64 / 2.0) * pitch[1];
            let center = [middle[0] + x * cos - y * sin, middle[1] + x * sin + y * cos];
            Quad::new(center, size, INK).with_rotation(turn as f32)
        })
        .collect()
}

/// Các pixel có tâm nằm trong hình `size` quanh `middle` xoay `turn`, cách mép ít nhất `inset` px.
fn inner(size: [f64; 2], middle: [f64; 2], turn: f64, inset: f64) -> Vec<(u32, u32)> {
    let (sin, cos) = turn.sin_cos();
    let (width, height) = (SIZE.width as u32, SIZE.height as u32);
    (0..width * height)
        .map(|i| (i % width, i / width))
        .filter(|&(x, y)| {
            let d = [
                f64::from(x) + 0.5 - middle[0],
                f64::from(y) + 0.5 - middle[1],
            ];
            (d[0] * cos + d[1] * sin).abs() < size[0] / 2.0 - inset
                && (d[1] * cos - d[0] * sin).abs() < size[1] / 2.0 - inset
        })
        .collect()
}

/// Camera mà một đơn vị bản đồ là một px, gốc ở góc trên trái.
fn identity() -> Camera2d {
    Camera2d::new([48.0, 32.0], 1.0)
}

/// Vẽ `quads` một mình trên nền trắng.
fn render(r: &mut OffscreenRenderer, quads: &[Quad], seamless: bool) -> Image {
    let group = r.create_quads(quads).expect("create");
    let quads = QuadGroupPrimitive::new(group, full(), identity()).with_seamless(seamless);
    let image = draw(r, &list_of(quads));
    r.destroy_quads(group).expect("destroy");
    image
}

/// Phần nền lộ nhiều nhất ở `pixels`: 0 là đúng màu lô, 1 là nền trắng (tuyến tính, kênh đỏ).
fn leak(image: &Image, pixels: &[(u32, u32)], ink: [u8; 4]) -> f64 {
    let light = |code: u8| srgb_to_linear(f64::from(code) / 255.0);
    let base = light(ink[0]);
    pixels
        .iter()
        .map(|&(x, y)| (light(image.pixel(x, y)[0]) - base) / (1.0 - base))
        .fold(0.0, f64::max)
}

/// Màu lô khi phủ trọn pixel.
fn ink_code(r: &mut OffscreenRenderer) -> [u8; 4] {
    let whole = Quad::new([48.0, 32.0], [200.0, 200.0], INK);
    render(r, &[whole], false).pixel(48, 32)
}

/// Các cảnh kín: tên, hình, pixel nằm trong lòng. Sáu lô xoay 0,13 rad của issue #459, lưới có góc chung, lưới 0,3 px.
type Closed = (&'static str, Vec<Quad>, Vec<(u32, u32)>);
fn closed_scenes() -> Vec<Closed> {
    let mut scenes = Vec::new();
    for turn in [0.0, 0.13, 0.4, std::f64::consts::FRAC_PI_4] {
        for middle in [[48.0, 32.0], [48.5, 32.5], [48.27, 32.61]] {
            for (name, count, size) in [
                ("6 lô", (6, 1), [8.0, 30.0]),
                ("góc chung", (6, 5), [5.3, 4.1]),
                ("0,3 px", (60, 60), [0.3, 0.3]),
            ] {
                let quads = tiles(count, size, size.map(|v| v as f32), middle, turn);
                let whole = [size[0] * count.0 as f64, size[1] * count.1 as f64];
                scenes.push((name, quads, inner(whole, middle, turn, 1.5)));
            }
        }
    }
    scenes
}

/// Hình cùng màu chung cạnh: mọi pixel trong lòng đúng TỪNG BYTE màu lô, ở 1 và 4 mẫu. Đối chứng: không bật thì lộ nền.
#[test]
fn shared_edges_show_no_background() {
    for msaa in [Msaa::Off, Msaa::X4] {
        let Some(mut r) = renderer_with(false, msaa) else {
            return;
        };
        let ink = ink_code(&mut r);
        for (name, quads, pixels) in closed_scenes() {
            assert!(pixels.len() > 100, "{name}: {} pixel", pixels.len());
            let image = render(&mut r, &quads, true);
            let wrong = pixels.iter().filter(|&&(x, y)| image.pixel(x, y) != ink);
            assert_eq!(wrong.count(), 0, "{msaa:?} {name}, {:?}", quads[0]);
        }
        let (_, quads, pixels) = &closed_scenes()[3];
        let plain = render(&mut r, quads, false);
        assert!(leak(&plain, pixels, ink) > 0.1, "{msaa:?}: đối chứng");
    }
}

/// Phần nới ra ngoài: mỗi cạnh của hình từ 2 px trở lên rộng thêm khoảng 0,3 px, và ảnh ở 4 mẫu giống ở 1 mẫu.
#[test]
fn outer_edges_grow_by_a_third_of_a_pixel() {
    let (Some(mut one), Some(mut four)) = (
        renderer_with(false, Msaa::Off),
        renderer_with(false, Msaa::X4),
    ) else {
        return;
    };
    for turn in [0.0, 0.13, 0.7, std::f64::consts::FRAC_PI_4] {
        for side in [0.05, 0.3, 1.0, 1.5, 20.0] {
            let mut grown = 0.0;
            for step in 0..10 {
                let at = [48.0 + f64::from(step) * 0.1, 32.0 + f64::from(step) * 0.3];
                let quad = Quad::new(at, [side; 2], Color::BLACK).with_rotation(turn as f32);
                let image = render(&mut one, &[quad], true);
                let same = image.max_channel_diff(&render(&mut four, &[quad], true));
                assert!(same <= Some(1), "{side} px xoay {turn}: {same:?}");
                let light = |code: &[u8]| 1.0 - srgb_to_linear(f64::from(code[0]) / 255.0);
                let area: f64 = image.rgba.chunks(4).map(light).sum();
                grown += (area.sqrt() - f64::from(side)) / 20.0;
            }
            println!("{side} px xoay {turn}: mỗi cạnh thêm {grown:.3} px");
            if side >= 2.0 {
                assert!((0.2..0.36).contains(&grown), "xoay {turn}: {grown}");
            }
        }
    }
}

/// Hình bán trong suốt, hình cỡ 0 và hình alpha 0 vẽ như khi không bật; hình sau vẫn đè hình trước.
#[test]
fn hidden_and_translucent_quads_do_not_change() {
    let Some(mut r) = renderer() else { return };
    let mut quads = tiles((5, 4), [9.0, 8.0], [9.0, 8.0], [48.3, 32.2], 0.3);
    for (i, quad) in quads.iter_mut().enumerate() {
        match i % 4 {
            0 => quad.size[0] = 0.0,
            1 => quad.size = [0.0; 2],
            2 => quad.color.a = 0.0,
            _ => quad.color.a = 0.5,
        }
    }
    let plain = render(&mut r, &quads, false);
    let seamless = render(&mut r, &quads, true);
    assert_eq!(plain.max_channel_diff(&seamless), Some(0));
    let stacked = [RED, BLUE].map(|color| Quad::new([48.0, 32.0], [20.0, 20.0], color));
    let image = render(&mut r, &stacked, true);
    assert_eq!(image.pixel(48, 32), [0, 0, 255, 255]);
}

/// Bật hay tắt là đổi lệnh vẽ (cả ô hỏng), không tải thêm byte hay thêm lượt; clip bo góc, viewport và vẽ lại một phần khớp
/// ảnh vẽ cả khung.
#[test]
fn seamless_works_with_clips_viewports_and_partial_frames() {
    let Some(mut r) = renderer_with(true, Msaa::Off) else {
        return;
    };
    let quads = tiles((12, 9), [6.0; 2], [6.0; 2], [48.0, 32.0], 0.13);
    let group = r.create_quads(&quads).expect("create");
    let ink = ink_code(&mut r);
    let everything = QuadGroupPrimitive::new(group, full(), identity()).with_seamless(true);
    let shape = ClipShape::rounded_rect(rect(20.0, 10.0, 50.0, 40.0), 12.0);
    let mut list = DisplayList::new();
    list.push_clip(ClipGroup::new(shape, list_of(everything)).expect("clip"));
    let image = draw(&mut r, &list);
    let inside: Vec<_> = (22..68).map(|x| (x, 30)).collect();
    assert!(inside.iter().all(|&(x, y)| image.pixel(x, y) == ink));
    assert_eq!(image.pixel(21, 11), [255; 4], "góc bo");
    let mut list = DisplayList::new();
    list.push_viewport(ViewportPrimitive::new(
        full(),
        Color::WHITE,
        list_of(everything),
    ));
    let image = draw(&mut r, &list);
    assert!(inside.iter().all(|&(x, y)| image.pixel(x, y) == ink));

    let plain = list_of(everything.with_seamless(false));
    for _ in 0..3 {
        draw(&mut r, &plain);
    }
    let list = list_of(everything);
    draw(&mut r, &list);
    let stats = r.last_frame_stats();
    let cost = (stats.instance_bytes, stats.batches, stats.buffers_created);
    // Như khi không bật: `camera_moves_upload_the_same_bytes_for_any_group_size`.
    assert_eq!(cost, (256, 1, 1));
    assert_eq!(r.last_damage().px_merged, 96 * 64);
    let small = QuadGroupPrimitive::new(group, rect(8.0, 8.0, 24.0, 16.0), identity());
    let list = list_of(small.with_seamless(true));
    for _ in 0..3 {
        draw(&mut r, &list);
    }
    r.set_quad_colors(group, 0, &[RED; 40]).expect("colors");
    let partial = draw(&mut r, &list);
    let path = r.last_frame_stats().render_path;
    assert_eq!(path, Some(RenderPath::RetainedPartial));
    r.set_retained_target(false);
    let whole = draw(&mut r, &list);
    assert_eq!(partial.max_channel_diff(&whole), Some(0));
}

/// Khảo sát của ADR 0023 mục 6 trên GPU thật của máy chạy test: nền lộ nhiều nhất ở các cảnh kín, theo cách vẽ. Hai cách (c), (d)
/// dựng bằng hình đã nới; cách (a) dựng bằng path, vốn là hình học trần ở 4 mẫu. In ra cho `changes/ENG-MAP.md`.
#[test]
fn survey_of_seamless_ways() {
    let (Some(mut one), Some(mut four)) = (
        renderer_with(false, Msaa::Off),
        renderer_with(false, Msaa::X4),
    ) else {
        return;
    };
    let ink = ink_code(&mut one);
    let grown = |quads: &[Quad]| -> Vec<Quad> {
        let grow = |quad: &Quad| Quad {
            size: quad.size.map(|v| v + 1.0),
            ..*quad
        };
        quads.iter().map(grow).collect()
    };
    let paths = |quads: &[Quad]| {
        let mut builder = PathBuilder::new();
        for quad in quads {
            let (sin, cos) = quad.rotation.sin_cos();
            let [w, h] = quad.size.map(|v| v / 2.0);
            let corner = |x: f32, y: f32| {
                let [cx, cy] = quad.center.map(|v| v as f32);
                Point::new(cx + x * cos - y * sin, cy + x * sin + y * cos)
            };
            builder
                .move_to(corner(-w, -h))
                .line_to(corner(w, -h))
                .line_to(corner(w, h))
                .line_to(corner(-w, h))
                .close();
        }
        let path = builder.finish().expect("path");
        let mut list = DisplayList::new();
        list.push_path(PathPrimitive::fill(path, FillRule::NonZero, INK));
        list
    };
    let mut worst = std::collections::BTreeMap::<_, f64>::new();
    for (name, quads, pixels) in closed_scenes() {
        let mut note = |way, image: Image| {
            let most = worst.entry((name, way)).or_default();
            *most = most.max(leak(&image, &pixels, ink));
        };
        note("nay", render(&mut one, &quads, false));
        note("nay, 4 mẫu", render(&mut four, &quads, false));
        note("c: nới 0,5 px", render(&mut one, &grown(&quads), false));
        let under = [grown(&quads), quads.clone()].concat();
        note("d: lót bản nới", render(&mut one, &under, false));
        note("c*: seamless", render(&mut one, &quads, true));
        if quads.len() < 100 {
            note("a: trần, 4 mẫu", draw(&mut four, &paths(&quads)));
        }
    }
    for ((name, way), leak) in &worst {
        println!("{name} | {way} | {leak:.3}");
    }
    let at = |way| worst[&("6 lô", way)];
    assert!(at("nay") > 0.2 && at("c*: seamless") == 0.0, "{worst:?}");
}
