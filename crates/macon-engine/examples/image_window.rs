//! Ảnh (`Primitive::Image`) ở cửa sổ thật: một texture vẽ bốn cách, mỗi phím một thao tác.
//!
//! `cargo run -p macon-engine --example image_window`. Cửa sổ thật không chạy được trên CI (chỉ biên dịch ở đó); người xem
//! đối chiếu với hai bảng dưới.
//!
//! Từ trái sang: cả texture lấy mẫu `Linear`; cả texture `Nearest`; góc trên trái 8 × 8 texel phóng to (`Nearest`); cả
//! texture với opacity 0,5. Texture là bàn cờ cam và xanh, nửa dưới mờ dần trên nền màu lục xám.
//!
//! | Phím hay thao tác | Phải thấy |
//! |---|---|
//! | mở cửa sổ | bốn ảnh; console in `Ready` |
//! | `U` | ô trắng 16 × 16 texel ở góc trên trái của ảnh 1, 2 và 4; ảnh 3 (phóng to góc 8 × 8) trắng toàn bộ |
//! | `D` | cả bốn ảnh biến mất, không lỗi (ảnh dùng tay cầm đã huỷ bị bỏ) |
//! | `C` | bốn ảnh trở lại, không còn ô trắng |
//! | thu nhỏ rồi mở lại | bốn ảnh như trước |
//! | đổi DPI (kéo sang màn hình khác tỉ lệ) | bốn ảnh giữ cỡ theo dp; console in hệ số mới |

use macon_engine::Error;
use macon_engine::display_list::{DisplayList, ImagePrimitive, ImageSampling};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::graphics::image::DecodedImage;
use macon_engine::graphics::texture::{PixelRegion, TextureHandle};
use macon_engine::input::{ButtonState, Key};
use macon_engine::platform::{self, App, Context, PlatformEvent, WindowConfig};

/// Cạnh của texture (texel).
const SIDE: u32 = 64;
/// Cạnh của mỗi ảnh trên màn hình (dp).
const CELL: f32 = 104.0;

struct ImageWindow {
    /// Giữ cả sau khi huỷ: danh sách vẫn dùng tay cầm cũ, và engine bỏ ảnh đó.
    texture: Option<TextureHandle>,
}

/// Bàn cờ ô 8 texel; nửa dưới alpha giảm dần.
fn checker() -> Result<DecodedImage, Error> {
    let rgba = (0..SIDE * SIDE)
        .flat_map(|i| {
            let (x, y) = (i % SIDE, i / SIDE);
            let alpha = 255 - y.saturating_sub(SIDE / 2) * 7;
            if (x / 8 + y / 8) % 2 == 0 {
                [230, 120, 30, alpha as u8]
            } else {
                [30, 90, 230, alpha as u8]
            }
        })
        .collect();
    DecodedImage::from_rgba8(SIDE, SIDE, rgba)
}

fn scene(texture: TextureHandle) -> DisplayList {
    let image = |column: f32| {
        let origin = Point::new(16.0 + column * (CELL + 8.0), 32.0);
        ImagePrimitive::new(texture, Rect::new(origin, Size::new(CELL, CELL)))
    };
    let corner = PixelRegion {
        x: 0,
        y: 0,
        width: 8,
        height: 8,
    };
    let mut list = DisplayList::new();
    list.push_image(image(0.0));
    list.push_image(image(1.0).with_sampling(ImageSampling::Nearest));
    list.push_image(
        image(2.0)
            .with_source(corner)
            .with_sampling(ImageSampling::Nearest),
    );
    list.push_image(image(3.0).with_opacity(0.5));
    list
}

impl ImageWindow {
    fn act(&mut self, key: &str, ctx: &mut Context) -> Result<(), Error> {
        match key {
            "c" => {
                if let Some(old) = self.texture {
                    // Tay cầm đã huỷ bằng `D` thì huỷ lần nữa là lỗi vô hại.
                    let _ = ctx.destroy_texture(old);
                }
                self.texture = Some(ctx.create_texture(&checker()?)?);
            }
            "u" => {
                if let Some(texture) = self.texture {
                    let patch = DecodedImage::from_rgba8(16, 16, [255; 4].repeat(256))?;
                    ctx.update_texture(texture, (0, 0), &patch)?;
                }
            }
            "d" => {
                if let Some(texture) = self.texture {
                    ctx.destroy_texture(texture)?;
                }
            }
            _ => return Ok(()),
        }
        // Engine không tự xin khung khi nội dung texture đổi: ứng dụng xin, như khi đổi danh sách.
        ctx.request_redraw();
        Ok(())
    }

    fn create(&mut self, ctx: &mut Context) {
        match checker().and_then(|image| ctx.create_texture(&image)) {
            Ok(texture) => self.texture = Some(texture),
            Err(e) => {
                println!("lỗi: {e}");
                // Bỏ tay cầm đã chết để khung sau thử tạo lại.
                self.texture = None;
            }
        }
    }
}

impl App for ImageWindow {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::CloseRequested => ctx.exit(),
            PlatformEvent::Resized { size, scale_factor } => {
                println!(
                    "cỡ {} x {} dp, hệ số {scale_factor}",
                    size.width, size.height
                );
                ctx.request_redraw();
            }
            // Mọi texture cũ đã chết theo thiết bị: tạo lại.
            PlatformEvent::GpuRestored => self.create(ctx),
            PlatformEvent::Key {
                key: Key::Character(key),
                state: ButtonState::Pressed,
                repeat: false,
                ..
            } => {
                println!("phím {key}");
                if let Err(e) = self.act(&key.to_lowercase(), ctx) {
                    println!("  lỗi: {e}");
                }
            }
            PlatformEvent::TextureStatus { status, .. } => println!("sự kiện: {status:?}"),
            PlatformEvent::RedrawRequested => {
                if self.texture.is_none() {
                    self.create(ctx);
                }
                ctx.clear(Color::rgb(0.25, 0.35, 0.30));
                if let Some(texture) = self.texture {
                    ctx.draw(scene(texture));
                }
            }
            _ => {}
        }
    }
}

fn main() -> Result<(), Error> {
    platform::run(
        WindowConfig::new("Macon image_window", Size::new(480.0, 170.0)),
        ImageWindow { texture: None },
    )
}
