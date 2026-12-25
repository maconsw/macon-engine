//! Ảnh (`Primitive::Image`) qua API công khai: golden, sprite không rò màu, texture đã huỷ hay của bộ vẽ khác bị bỏ và đếm, ở
//! offscreen và headless (ADR 0013 V11, V12); texture đổi dưới danh sách không đổi (V14, V16). Golden của ô 3D
//! (`Primitive::Scene3d`, ADR 0020 QĐ-9) cũng ở đây. Cần adapter; thiếu thì
//! `skip_required` (với `MACON_REQUIRE_GPU` là lỗi).

mod common;
#[path = "../examples/scene3d_common/mod.rs"]
mod scene3d_common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::{renderer, renderer_with, skip_required as skip};
use macon_engine::display_list::{
    DisplayList, ImagePrimitive, ImageSampling, Primitive, RectPrimitive, SegmentKey,
    SegmentPrimitive,
};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::graphics::image::DecodedImage;
use macon_engine::graphics::texture::{PixelRegion, TextureHandle};
use macon_engine::graphics::{Camera3d, MeshData, MeshHandle, Object3d, Scene3dPrimitive};
use macon_engine::headless::{HeadlessConfig, TimeMode, run};
use macon_engine::offscreen::{Image, OffscreenConfig, OffscreenRenderer};
use macon_engine::platform::{App, Context, PlatformEvent};
use macon_engine::profile::RenderPath;
use macon_engine::{Error, ResourceBudget};

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

fn solid(texel: [u8; 4]) -> DecodedImage {
    DecodedImage::from_rgba8(4, 4, texel.repeat(16)).expect("image")
}

fn images_skipped(r: &OffscreenRenderer) -> u64 {
    r.resource_stats().diagnostics.images_skipped
}

/// V11, G2: atlas 24 × 24 gồm chín ô 8 × 8 sát nhau, ô giữa đỏ, tám ô quanh nó xanh. Vẽ ô đỏ bằng `Linear` ở 1,5x và 2x, tại
/// nhiều vị trí lẻ: không pixel nào có màu xanh (dung sai 1/255: sai số `f32` của toạ độ, mục 6 của `changes/WP-IMG.md`),
/// và phần trong của sprite đỏ hẳn.
#[test]
fn atlas_sprites_never_leak_into_each_other() {
    let _watchdog = common::watchdog!();
    let rgba = (0..24 * 24)
        .flat_map(|i| {
            let (x, y) = (i % 24, i / 24);
            let middle = (8..16).contains(&x) && (8..16).contains(&y);
            if middle { RED } else { BLUE }
        })
        .collect();
    let atlas = DecodedImage::from_rgba8(24, 24, rgba).expect("atlas");
    let sprite = PixelRegion {
        x: 8,
        y: 8,
        width: 8,
        height: 8,
    };
    for software in [true, false] {
        let Some(mut r) = renderer(software) else {
            return;
        };
        let texture = r.create_texture(&atlas).expect("create");
        for scale in [1.5, 2.0] {
            for step in 0..8 {
                let at = 2.0 + step as f32 * 0.37;
                let mut list = DisplayList::new();
                let area = rect(at, at + 0.21, 8.0, 8.0);
                list.push_image(ImagePrimitive::new(texture, area).with_source(sprite));
                let image = r
                    .render(&list, Size::new(16.0, 16.0), scale, Color::BLACK, None)
                    .expect("render");
                let mut red = 0;
                for (i, p) in image.rgba.as_chunks::<4>().0.iter().enumerate() {
                    let case = format!("{} {scale}x tại {at}: pixel {i}", r.adapter_name());
                    assert!(p[2] <= 1, "{case} rò màu của sprite bên cạnh: {p:?}");
                    assert!(
                        p[0] == 0 || p[0] >= 254,
                        "{case} không phải đỏ hay nền: {p:?}"
                    );
                    red += u32::from(p[0] > 0);
                }
                let side = (8.0 * scale) as u32;
                assert_eq!(red, side * side, "{scale}x tại {at}: số pixel của sprite");
            }
        }
    }
}

/// Ba ảnh 8 × 8 cạnh nhau trên đích 32 × 12: `textures[i]` ở x = 1 + 10·i.
fn row(textures: [TextureHandle; 3]) -> DisplayList {
    let mut list = DisplayList::new();
    for (i, texture) in textures.into_iter().enumerate() {
        let area = rect(1.0 + 10.0 * i as f32, 2.0, 8.0, 8.0);
        list.push_image(ImagePrimitive::new(texture, area));
    }
    list
}

const ROW: Size = Size::new(32.0, 12.0);

/// Màu từng ô của [`row`]; pixel ngoài các ô phải là nền đen.
fn assert_row(image: &Image, cells: [[u8; 4]; 3]) {
    for y in 0..image.height {
        for x in 0..image.width {
            let cell = (x.wrapping_sub(1) / 10) as usize;
            let inside = x >= 1 && (x - 1) % 10 < 8 && (2..10).contains(&y) && cell < 3;
            let want = if inside { cells[cell] } else { BLACK };
            assert_eq!(image.pixel(x, y), want, "({x}, {y})");
        }
    }
}

/// V12, S2 (offscreen): texture đã huỷ (kể cả khi ô của nó đã có texture mới) và texture của bộ vẽ khác bị bỏ, đếm đúng số,
/// khung `Ok`, chỗ của chúng là nền; ảnh sống trong cùng danh sách vẫn vẽ.
#[test]
fn destroyed_and_foreign_textures_are_skipped() {
    let _watchdog = common::watchdog!();
    let (Some(mut r), Some(mut other)) = (renderer(true), renderer(true)) else {
        return;
    };
    let live = r.create_texture(&solid(RED)).expect("create");
    let gone = r.create_texture(&solid(BLUE)).expect("create");
    let foreign = other.create_texture(&solid(BLUE)).expect("create");
    let list = row([gone, live, foreign]);
    let draw = |r: &mut OffscreenRenderer| {
        let before = images_skipped(r);
        let image = r.render(&list, ROW, 1.0, Color::BLACK, None).expect("Ok");
        (image, images_skipped(r) - before)
    };

    let (image, skipped) = draw(&mut r);
    assert_row(&image, [BLUE, RED, BLACK]);
    assert_eq!(skipped, 1, "chỉ texture của bộ vẽ khác");

    r.destroy_texture(gone).expect("destroy");
    let (image, skipped) = draw(&mut r);
    assert_row(&image, [BLACK, RED, BLACK]);
    assert_eq!(skipped, 2);

    // Texture mới có thể nằm đúng ô vừa trống: tay cầm cũ không được trỏ vào nó.
    let reused = r.create_texture(&solid(BLUE)).expect("create");
    assert_ne!(reused, gone);
    let (image, skipped) = draw(&mut r);
    assert_row(&image, [BLACK, RED, BLACK]);
    assert_eq!(skipped, 2);

    // Bộ vẽ kia vẽ được texture của chính nó, và chỉ nó.
    let (image, skipped) = draw(&mut other);
    assert_row(&image, [BLACK, BLACK, BLUE]);
    assert_eq!(skipped, 2);
}

/// Vẽ một khung có hai ảnh của bộ vẽ khác, rồi đọc `images_skipped` ở hẹn giờ sau đó.
struct ForeignImage {
    texture: TextureHandle,
    seen: Arc<Mutex<Vec<u64>>>,
}

impl App for ForeignImage {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::Resized { .. } => ctx.request_redraw(),
            PlatformEvent::RedrawRequested => {
                let mut list = DisplayList::new();
                for x in [1.0, 11.0] {
                    list.push_image(ImagePrimitive::new(self.texture, rect(x, 2.0, 8.0, 8.0)));
                }
                ctx.draw(list);
                ctx.set_timer_after(Duration::from_millis(16)).unwrap();
            }
            PlatformEvent::Timer(_) => {
                let skipped = ctx.resource_stats().diagnostics.images_skipped;
                self.seen.lock().unwrap().push(skipped);
                ctx.exit();
            }
            _ => {}
        }
    }
}

/// V12 (nửa headless): tay cầm của bộ vẽ khác ⇒ khung vẫn ra, pixel là nền, đếm đúng hai ảnh.
#[test]
fn headless_skips_a_foreign_texture() {
    let _watchdog = common::watchdog!();
    let Some(mut other) = renderer(true) else {
        return;
    };
    let texture = other.create_texture(&solid(BLUE)).expect("create");
    let seen = Arc::new(Mutex::new(Vec::new()));
    let app = ForeignImage {
        texture,
        seen: Arc::clone(&seen),
    };
    let config = HeadlessConfig::new(ROW)
        .with_time(TimeMode::Virtual)
        .with_duration(Some(Duration::from_millis(200)))
        .with_prefer_software(true);
    let mut images: Vec<Image> = Vec::new();
    match run(config, app, |image| images.push(image.clone())) {
        Ok(()) => {}
        Err(Error::NoAdapter(reason)) => return skip(&reason),
        Err(e) => panic!("{e}"),
    }
    assert_eq!(images.len(), 1);
    let background = images[0].pixel(0, 0);
    assert!(
        images[0]
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| *p == background)
    );
    assert_eq!(*seen.lock().unwrap(), [2]);
}

/// Bộ vẽ phần mềm, `R` tắt hay bật.
fn retained(enabled: bool) -> Option<OffscreenRenderer> {
    renderer_with(
        OffscreenConfig::new()
            .with_prefer_software(true)
            .with_retained_target(enabled),
    )
}

/// [`row`] nằm trong một segment: cùng `Arc` nội dung ở mọi khung.
fn segment_row(textures: [TextureHandle; 3]) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_segment(SegmentPrimitive::new(SegmentKey(1), row(textures)));
    list
}

/// V14, V16 (I19): cùng một `Arc<DisplayList>`, `R` tắt và bật, ảnh ở gốc và trong segment: cập nhật (cả texture hay một vùng)
/// và huỷ hiện đúng ở khung kế tiếp, chỉ ảnh của texture đó đổi, và `FrameStats` báo đúng một vùng 8 × 8.
#[test]
fn texture_update_redraws_an_unchanged_list() {
    let _watchdog = common::watchdog!();
    for (enabled, make) in [
        (false, row as fn([TextureHandle; 3]) -> DisplayList),
        (true, row),
        (false, segment_row),
        (true, segment_row),
    ] {
        let Some(mut r) = retained(enabled) else {
            return;
        };
        let [a, b, c] = [RED, BLUE, RED].map(|t| r.create_texture(&solid(t)).expect("create"));
        let list = Arc::new(make([a, b, c]));
        let draw = |r: &mut OffscreenRenderer| {
            let image = r.render(&list, ROW, 1.0, Color::BLACK, None).expect("Ok");
            let stats = r.last_frame_stats();
            (image, stats.resource_damage_rects, stats.damage_px)
        };
        assert_row(&draw(&mut r).0, [RED, BLUE, RED]);
        let (image, rects, px) = draw(&mut r);
        assert_row(&image, [RED, BLUE, RED]);
        assert_eq!((rects, px), (0, 0));

        r.update_texture(b, (0, 0), &solid(RED)).expect("update");
        let (image, rects, px) = draw(&mut r);
        assert_row(&image, [RED, RED, RED]);
        assert_eq!((rects, px), (1, 64));

        // Một vùng: nửa trái (2 texel = 4 pixel) đổi, `Linear` chỉ trộn quanh ranh giới.
        let half = DecodedImage::from_rgba8(2, 4, BLUE.repeat(8)).expect("image");
        r.update_texture(b, (0, 0), &half).expect("update");
        let (image, rects, px) = draw(&mut r);
        assert_eq!((image.pixel(11, 5), image.pixel(18, 5)), (BLUE, RED));
        assert_eq!((rects, px), (1, 64));

        r.destroy_texture(b).expect("destroy");
        let (image, rects, px) = draw(&mut r);
        assert_row(&image, [RED, BLACK, RED]);
        assert_eq!((rects, px), (1, 64));
        let (image, rects, px) = draw(&mut r);
        assert_row(&image, [RED, BLACK, RED]);
        assert_eq!((rects, px), (0, 0));
    }
}

/// V16 (I22): lời gọi texture bị từ chối (vùng ngoài texture, ngân sách CPU, tay cầm chết hay của bộ vẽ khác) không đổi ảnh
/// và không sinh damage.
#[test]
fn refused_texture_calls_leave_the_image_alone() {
    let _watchdog = common::watchdog!();
    for enabled in [false, true] {
        let (Some(mut r), Some(mut other)) = (retained(enabled), renderer(true)) else {
            return;
        };
        let [a, b, gone] = [RED, BLUE, BLUE].map(|t| r.create_texture(&solid(t)).expect("create"));
        let foreign = other.create_texture(&solid(BLUE)).expect("create");
        r.destroy_texture(gone).expect("destroy");
        let list = row([a, b, gone]);
        let draw =
            |r: &mut OffscreenRenderer| r.render(&list, ROW, 1.0, Color::BLACK, None).expect("Ok");
        let before = draw(&mut r);
        assert_row(&before, [RED, BLUE, BLACK]);

        let new = solid(BLUE);
        let refused = [
            r.update_texture(a, (1, 0), &new),
            r.update_texture(gone, (0, 0), &new),
            r.update_texture(foreign, (0, 0), &new),
            r.destroy_texture(gone),
            r.destroy_texture(foreign),
        ];
        assert!(matches!(refused[0], Err(Error::InvalidSize(_))));
        for result in &refused[1..] {
            assert!(matches!(result, Err(Error::InvalidHandle(_))), "{result:?}");
        }
        // Alpha thật cần bộ đệm nhân alpha trên CPU: ngân sách 0 từ chối nó.
        r.set_budget(ResourceBudget::new(1 << 30, 0));
        let result = r.update_texture(a, (0, 0), &solid([0, 0, 255, 128]));
        assert!(matches!(result, Err(Error::Budget(_))), "{result:?}");
        r.set_budget(ResourceBudget::default());

        assert_eq!(draw(&mut r), before);
        let stats = r.last_frame_stats();
        assert_eq!(
            (
                stats.full_redraw,
                stats.resource_damage_rects,
                stats.damage_px
            ),
            (false, 0, 0)
        );
    }
}

/// Texture 12 × 10 của golden: ô bàn cờ hai màu đổi dần; `alpha`: alpha giảm dần theo hàng.
fn checker(alpha: bool) -> DecodedImage {
    let rgba = (0..12 * 10_u32)
        .flat_map(|i| {
            let (x, y) = (i % 12, i / 12);
            let a = if alpha { 255 - 25 * y } else { 255 };
            let shade = (x * 20) as u8;
            if (x / 2 + y / 2) % 2 == 0 {
                [230, 60 + shade / 2, 30, a as u8]
            } else {
                [20, 90, 250 - shade, a as u8]
            }
        })
        .collect();
    DecodedImage::from_rgba8(12, 10, rgba).expect("image")
}

/// V11: golden ảnh ở 1x, 1,25x, 1,5x, 2x. Hàng trên: cả texture, `Linear` rồi `Nearest`, texture đục rồi có alpha. Hàng dưới:
/// một vùng nguồn, `Linear` rồi `Nearest`; opacity 0,5 của texture đục rồi có alpha.
#[test]
fn image_goldens_cover_scales_alpha_source_sampling_opacity() {
    let _watchdog = common::watchdog!();
    let Some(mut renderers) = common::golden::renderers() else {
        return;
    };
    let size = Size::new(112.0, 56.0);
    for (scale, name) in [
        (1.0, "image_1x.png"),
        (1.25, "image_1_25x.png"),
        (1.5, "image_1_5x.png"),
        (2.0, "image_2x.png"),
    ] {
        common::golden::check(&mut renderers, name, 3, |renderer| {
            let opaque = renderer.r.create_texture(&checker(false)).expect("create");
            let alpha = renderer.r.create_texture(&checker(true)).expect("create");
            let source = PixelRegion {
                x: 3,
                y: 2,
                width: 5,
                height: 4,
            };
            let mut list = DisplayList::new();
            // Nền hai màu để thấy alpha và opacity.
            list.push_rect(RectPrimitive::new(
                rect(0.0, 28.0, 112.0, 28.0),
                Color::rgb(0.2, 0.55, 0.3),
            ));
            let nearest = ImageSampling::Nearest;
            let cell = |i: u8, y: f32, texture| {
                ImagePrimitive::new(texture, rect(3.3 + 27.0 * f32::from(i), y, 24.0, 22.5))
            };
            for image in [
                cell(0, 2.6, opaque),
                cell(1, 2.6, opaque).with_sampling(nearest),
                cell(2, 2.6, alpha),
                cell(3, 2.6, alpha).with_sampling(nearest),
                cell(0, 30.4, opaque).with_source(source),
                cell(1, 30.4, opaque)
                    .with_source(source)
                    .with_sampling(nearest),
                cell(2, 30.4, opaque).with_opacity(0.5),
                cell(3, 30.4, alpha)
                    .with_opacity(0.5)
                    .with_sampling(nearest),
            ] {
                list.push_image(image);
            }
            let image = renderer.render(&list, size, scale, Color::rgb(0.9, 0.9, 0.85), None);
            for texture in [opaque, alpha] {
                renderer.r.destroy_texture(texture).expect("destroy");
            }
            image
        });
    }
}

/// Mô hình tự dựng trong một ô giữa khung 2D, có một dải 2D đè lên góc ô.
fn scene3d_list(r: &mut OffscreenRenderer) -> (DisplayList, Vec<MeshHandle>) {
    let (mut meshes, mut objects) = (Vec::new(), Vec::new());
    for solid in scene3d_common::model() {
        let shape = solid.shape;
        let data = MeshData::new(shape.positions, shape.normals, shape.indices).expect("mesh");
        let mesh = r.create_mesh(&data).expect("create mesh");
        meshes.push(mesh);
        objects.push(
            Object3d::new(mesh, solid.color).with_transform(solid.transform.to_cols_array_2d()),
        );
    }
    let camera = Camera3d::new(
        [1.6, 1.5, 3.4],
        [0.0, -0.1, 0.0],
        [0.0, 1.0, 0.0],
        0.7,
        0.1,
        50.0,
    )
    .expect("camera");
    let mut list = DisplayList::new();
    list.push(Primitive::Scene3d(
        Scene3dPrimitive::new(
            rect(10.0, 8.0, 180.0, 134.0),
            camera,
            scene3d_common::light(),
            objects,
        )
        .with_background(Color::rgb(0.1, 0.11, 0.16)),
    ));
    list.push_rect(RectPrimitive::new(
        rect(4.0, 20.0, 40.0, 8.0),
        Color::rgb(0.85, 0.2, 0.25),
    ));
    (list, meshes)
}

/// ADR 0020 QĐ-8 qua API công khai: đổi camera, ma trận hay màu của vật, hoặc huỷ lưới của nó, thì ô 3D được vẽ lại, chỉ một
/// phần khung được vẽ, và ảnh bằng ảnh của bộ vẽ không giữ `R`. Khung không đổi thì chỉ chép, và không đếm gì.
#[test]
fn a_changed_3d_cell_is_redrawn_in_part() {
    let _watchdog = common::watchdog!();
    let (Some(mut kept), Some(mut plain)) = (retained(true), retained(false)) else {
        return;
    };
    let solid = &scene3d_common::model()[0].shape;
    let (positions, normals) = (solid.positions.clone(), solid.normals.clone());
    let data = MeshData::new(positions, normals, solid.indices.clone()).expect("mesh");
    let meshes = [&mut kept, &mut plain].map(|r| r.create_mesh(&data).expect("create mesh"));
    let size = Size::new(200.0, 150.0);
    let list = |mesh: MeshHandle, eye: [f32; 3], scale: f32, color: Color| {
        let transform = [
            [scale, 0.0, 0.0, 0.0],
            [0.0, scale, 0.0, 0.0],
            [0.0, 0.0, scale, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let camera = Camera3d::new(eye, [0.0; 3], [0.0, 1.0, 0.0], 0.8, 0.1, 50.0).expect("camera");
        let object = Object3d::new(mesh, color).with_transform(transform);
        let cell = rect(20.0, 20.0, 40.0, 40.0);
        let light = scene3d_common::light();
        // Mỗi phần một segment: damage so chung một khối mọi lệnh ngoài segment.
        let mut back = DisplayList::new();
        back.push_rect(RectPrimitive::new(
            rect(0.0, 0.0, 200.0, 150.0),
            Color::rgb(0.2, 0.3, 0.4),
        ));
        let mut scene = DisplayList::new();
        scene.push(Primitive::Scene3d(Scene3dPrimitive::new(
            cell,
            camera,
            light,
            [object],
        )));
        let mut list = DisplayList::new();
        list.push_segment(SegmentPrimitive::new(SegmentKey(0), back));
        list.push_segment(SegmentPrimitive::new(SegmentKey(1), scene));
        list
    };
    let (near, side) = ([1.6, 1.5, 3.4], [-2.6, 0.9, 2.4]);
    let (red, blue) = (Color::rgb(0.9, 0.1, 0.1), Color::rgb(0.1, 0.1, 0.9));
    let mut before: Option<Image> = None;
    for (case, eye, scale, color, destroy) in [
        ("đầu", near, 1.0, red, false),
        ("camera", side, 1.0, red, false),
        ("ma trận", side, 0.5, red, false),
        ("màu", side, 0.5, blue, false),
        ("huỷ lưới", side, 0.5, blue, true),
    ] {
        let draw = |r: &mut OffscreenRenderer, mesh| {
            let list = list(mesh, eye, scale, color);
            let skipped = r.resource_stats().diagnostics.mesh_draws_skipped;
            let image = r.render(&list, size, 1.0, Color::BLACK, None).expect("Ok");
            let diagnostics = r.resource_stats().diagnostics;
            assert_eq!(diagnostics.scenes_skipped, 0, "{case}");
            let path = r.last_frame_stats().render_path;
            (image, path, diagnostics.mesh_draws_skipped - skipped)
        };
        if destroy {
            kept.destroy_mesh(meshes[0]).expect("destroy mesh");
            plain.destroy_mesh(meshes[1]).expect("destroy mesh");
        }
        let (want, _, _) = draw(&mut plain, meshes[1]);
        let (image, path, skipped) = draw(&mut kept, meshes[0]);
        assert_eq!(skipped, u64::from(destroy), "{case}");
        assert!(image == want, "{case}: khác ảnh vẽ thẳng");
        if let Some(before) = before.replace(image) {
            assert_eq!(path, Some(RenderPath::RetainedPartial), "{case}");
            assert!(before != want, "{case}: ảnh phải đổi");
        }
        let (image, path, skipped) = draw(&mut kept, meshes[0]);
        assert_eq!(
            (path, skipped),
            (Some(RenderPath::RetainedCopyOnly), 0),
            "{case}"
        );
        assert!(image == want, "{case}: chép");
    }
}

/// Golden của một ô 3D ở 1 và 4 mẫu, mỗi mức một ảnh, ghi từ adapter phần mềm. Dung sai của ADR 0020 QĐ-9: 1/255 ở 1 mẫu,
/// 2/255 ở 4 mẫu. Pixel cạnh cạnh vật (vùng 3×3 trong golden lệch quá 8/255) là "không chắc" khi khác adapter: phải nằm trong
/// khoảng màu của vùng đó, và tối đa 1% số pixel được dùng luật này.
#[test]
fn scene3d_goldens_cover_one_and_four_samples() {
    let _watchdog = common::watchdog!();
    let Some(mut renderers) = common::golden::renderers() else {
        return;
    };
    let mut goldens = Vec::new();
    for (pair, name, tolerance) in [(0, "scene3d_1.png", 1u8), (2, "scene3d_4.png", 2)] {
        let path = common::golden::golden_path(name);
        for (i, renderer) in renderers[pair..pair + 2].iter_mut().enumerate() {
            let (list, meshes) = scene3d_list(&mut renderer.r);
            let size = Size::new(200.0, 150.0);
            let image = renderer.render(&list, size, 1.0, Color::rgb(0.9, 0.9, 0.85), None);
            let diagnostics = renderer.r.resource_stats().diagnostics;
            assert_eq!(
                (diagnostics.scenes_skipped, diagnostics.mesh_draws_skipped),
                (0, 0)
            );
            assert_eq!(
                diagnostics.effects_degraded, 0,
                "ô phải được vẽ đúng số mẫu"
            );
            for mesh in meshes {
                renderer.r.destroy_mesh(mesh).expect("destroy mesh");
            }
            if i == 0 && std::env::var_os("MACON_UPDATE_GOLDEN").is_some() {
                image.write_png(&path).expect("write golden");
                eprintln!("UPDATED {}", path.display());
            }
            let golden = common::golden::read_png(&path);
            assert_scene3d(&renderer.label(), &image, &golden, tolerance);
            for (what, image) in [("ảnh", &image), ("golden", &golden)] {
                assert_band(&format!("{} {what}", renderer.label()), image);
            }
        }
        goldens.push(common::golden::read_png(&path));
    }
    assert_ne!(goldens[0], goldens[1], "4 mẫu phải khác 1 mẫu ở cạnh vật");
}

/// Dải đỏ 2D (x 4..44, y 20..28) nằm TRÊN ô 3D (x từ 10) và lấn ra ngoài mép trái của ô; quanh nó là nền khung và nội dung ô.
fn assert_band(label: &str, image: &Image) {
    let near = |x, y, [r, g, b]: [u8; 3]| {
        let have = image.pixel(x, y);
        let same = (0..4).all(|c| have[c].abs_diff([r, g, b, 255][c]) <= 1);
        assert!(same, "{label} pixel ({x}, {y}): {have:?}");
    };
    let (red, frame, cell) = ([217, 51, 64], [230, 230, 217], [26, 28, 41]);
    for y in [20, 24, 27] {
        for x in 4..44 {
            near(x, y, red);
        }
        near(3, y, frame);
    }
    for y in [19, 28] {
        near(4, y, frame);
        near(9, y, frame);
        near(10, y, cell);
    }
}

fn assert_scene3d(label: &str, image: &Image, golden: &Image, tolerance: u8) {
    let (w, h) = (golden.width, golden.height);
    assert_eq!((image.width, image.height), (w, h), "{label}");
    let mut on_edge = 0;
    for (x, y) in (0..h).flat_map(|y| (0..w).map(move |x| (x, y))) {
        let (have, want) = (image.pixel(x, y), golden.pixel(x, y));
        if (0..4).all(|c| have[c].abs_diff(want[c]) <= tolerance) {
            continue;
        }
        let (mut low, mut high) = (want, want);
        for (nx, ny) in (y.saturating_sub(1)..(y + 2).min(h))
            .flat_map(|ny| (x.saturating_sub(1)..(x + 2).min(w)).map(move |nx| (nx, ny)))
        {
            let near = golden.pixel(nx, ny);
            for c in 0..4 {
                (low[c], high[c]) = (low[c].min(near[c]), high[c].max(near[c]));
            }
        }
        let edge = (0..4).any(|c| high[c] - low[c] > 8);
        let between = (0..4).all(|c| {
            have[c] >= low[c].saturating_sub(tolerance)
                && have[c] <= high[c].saturating_add(tolerance)
        });
        assert!(
            edge && between,
            "{label} pixel ({x}, {y}): {have:?}, golden {want:?}, vùng {low:?}..{high:?}"
        );
        on_edge += 1;
    }
    eprintln!("MEASURED scene3d {label}: {on_edge} pixel cạnh vật khác golden");
    assert!(
        on_edge * 100 <= w * h,
        "{label}: {on_edge} pixel cạnh vật khác golden"
    );
}
