//! Texture của ứng dụng ở cửa sổ thật: mỗi phím một thao tác, console in sự kiện, `gpu_bytes_held` và ba số liệu texture của `ResourceStats`.
//!
//! `cargo run -p macon-engine --example texture_window`. Cửa sổ thật không chạy được trên CI (chỉ biên dịch ở đó); người
//! xem đối chiếu với bảng dưới. Ví dụ không vẽ texture nào, nên cửa sổ chỉ có màu nền.
//!
//! | Phím | Việc | Sự kiện sau phím đó | `gpu_bytes_held` | `textures` | `texture_bytes` | `pending_release_bytes` |
//! |---|---|---|---|---|---|---|
//! | `C` | tạo một texture | một `Ready` | tăng cỡ texture | +1 | tăng cỡ texture | không đổi |
//! | `U` | cập nhật một lần | một `Ready` | không đổi | không đổi | không đổi | không đổi |
//! | `3` | cập nhật ba lần | một `Ready` | không đổi | không đổi | không đổi | không đổi |
//! | `D` | huỷ texture mới nhất | không | giảm sau vài khung | -1 | giảm cỡ texture | có thể tăng cỡ texture, rồi về như cũ |
//! | `X` | tạo rồi huỷ ngay | không | tăng, rồi về như cũ sau vài khung | không đổi | không đổi | có thể tăng cỡ texture, rồi về như cũ |
//! | `B` | tạo ảnh vượt `max_texture_dimension` | không; in `InvalidSize` | không đổi | không đổi | không đổi | không đổi |
//! | `K` | tạo rồi cập nhật bằng bản `*_blocking` | một `Ready` | tăng cỡ texture | +1 | tăng cỡ texture | không đổi |
//! | `L` | luồng nền dựng ảnh rồi `Proxy::wake` | một `Ready` | tăng cỡ texture | +1 | tăng cỡ texture | không đổi |
//!
//! Sau mỗi phím, ví dụ tự xin vài khung để byte của texture đã huỷ có dịp về. Thu nhỏ rồi mở lại không được làm mất sự kiện.

use std::sync::mpsc::{Receiver, Sender, channel};

use macon_engine::Error;
use macon_engine::geometry::{Color, Size};
use macon_engine::graphics::image::DecodedImage;
use macon_engine::graphics::texture::TextureHandle;
use macon_engine::input::{ButtonState, Key};
use macon_engine::platform::{self, App, Context, PlatformEvent, WindowConfig};

/// Cạnh của mọi texture ví dụ tạo (pixel): 256 KiB mỗi texture.
const SIDE: u32 = 256;
/// Số khung xin sau mỗi phím.
const FRAMES: u32 = 4;

struct TextureWindow {
    textures: Vec<TextureHandle>,
    /// Số khung còn phải xin.
    frames: u32,
    decoded: (Sender<DecodedImage>, Receiver<DecodedImage>),
}

fn image(width: u32, height: u32, shade: u8) -> Result<DecodedImage, Error> {
    let texels = width as usize * height as usize;
    DecodedImage::from_rgba8(width, height, [shade, 128, 200, 255].repeat(texels))
}

impl TextureWindow {
    fn new() -> Self {
        Self {
            textures: Vec::new(),
            frames: 0,
            decoded: channel(),
        }
    }

    fn newest(&self) -> Result<TextureHandle, Error> {
        let newest = self.textures.last().copied();
        newest.ok_or_else(|| Error::InvalidHandle("no texture yet: press C".into()))
    }

    fn update(&self, ctx: &mut Context, times: u8) -> Result<(), Error> {
        let texture = self.newest()?;
        for shade in 0..times {
            ctx.update_texture(texture, (8, 8), &image(16, 16, shade)?)?;
        }
        Ok(())
    }

    fn act(&mut self, key: &str, ctx: &mut Context) -> Result<(), Error> {
        match key {
            "c" => {
                let texture = ctx.create_texture(&image(SIDE, SIDE, 40)?)?;
                self.textures.push(texture);
            }
            "u" => self.update(ctx, 1)?,
            "3" => self.update(ctx, 3)?,
            "d" => {
                ctx.destroy_texture(self.newest()?)?;
                self.textures.pop();
            }
            "x" => {
                let texture = ctx.create_texture(&image(SIDE, SIDE, 80)?)?;
                ctx.destroy_texture(texture)?;
            }
            "b" => {
                let side = ctx.max_texture_dimension().unwrap_or(0) + 1;
                let texture = ctx.create_texture(&image(side, 1, 0)?)?;
                self.textures.push(texture);
            }
            "k" => {
                let texture = ctx.create_texture_blocking(&image(SIDE, SIDE, 120)?)?;
                self.textures.push(texture);
                ctx.update_texture_blocking(texture, (0, 0), &image(16, 16, 0)?)?;
                println!("  sau bản blocking: {:?}", ctx.texture_status(texture)?);
            }
            "l" => {
                let (sender, proxy) = (self.decoded.0.clone(), ctx.proxy());
                std::thread::spawn(move || {
                    // Ứng dụng thật giải mã tệp ảnh ở đây (`decode_png`).
                    if let Ok(image) = image(SIDE, SIDE, 160)
                        && sender.send(image).is_ok()
                    {
                        // Lỗi nghĩa là vòng lặp đã đóng: không còn ai nhận ảnh.
                        let _ = proxy.wake();
                    }
                });
            }
            _ => {}
        }
        Ok(())
    }

    fn show_frames(&mut self, ctx: &mut Context) {
        self.frames = FRAMES;
        ctx.request_redraw();
    }
}

impl App for TextureWindow {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::CloseRequested => ctx.exit(),
            PlatformEvent::Resized { .. } => ctx.request_redraw(),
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
                self.show_frames(ctx);
            }
            PlatformEvent::Woken => {
                while let Ok(image) = self.decoded.1.try_recv() {
                    match ctx.create_texture(&image) {
                        Ok(texture) => self.textures.push(texture),
                        Err(e) => println!("  lỗi: {e}"),
                    }
                }
                self.show_frames(ctx);
            }
            PlatformEvent::TextureStatus { texture, status } => {
                println!("  sự kiện: {status:?}");
                if let Ok(info) = ctx.texture_info(texture) {
                    println!("  {}x{}, {} byte", info.width, info.height, info.bytes);
                }
            }
            PlatformEvent::RedrawRequested => {
                let stats = ctx.resource_stats();
                println!(
                    "  khung: gpu_bytes_held = {}, textures = {}, texture_bytes = {}, pending_release_bytes = {}",
                    stats.gpu_bytes_held,
                    stats.textures,
                    stats.texture_bytes,
                    stats.pending_release_bytes
                );
                ctx.clear(Color::rgb(0.10, 0.20, 0.30));
                self.frames = self.frames.saturating_sub(1);
                if self.frames > 0 {
                    ctx.request_redraw();
                }
            }
            _ => {}
        }
    }
}

fn main() -> Result<(), Error> {
    platform::run(
        WindowConfig::new("Macon texture_window", Size::new(480.0, 270.0)),
        TextureWindow::new(),
    )
}
