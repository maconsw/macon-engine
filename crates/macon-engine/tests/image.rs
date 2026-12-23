//! Ảnh (`Primitive::Image`) qua API công khai: golden, sprite không rò màu, texture đã huỷ hay của bộ vẽ khác bị bỏ và đếm, ở
//! offscreen và headless (ADR 0013 V11, V12). Cần adapter; thiếu thì `skip_required` (với `MACON_REQUIRE_GPU` là lỗi).

mod common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::{renderer, skip_required as skip};
use macon_engine::Error;
use macon_engine::display_list::{DisplayList, ImagePrimitive, ImageSampling, RectPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::graphics::image::DecodedImage;
use macon_engine::graphics::texture::{PixelRegion, TextureHandle};
use macon_engine::headless::{HeadlessConfig, TimeMode, run};
use macon_engine::offscreen::{Image, OffscreenRenderer};
use macon_engine::platform::{App, Context, PlatformEvent};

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
