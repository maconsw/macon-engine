//! E3.3: chạy một `App` hẹn giờ không cửa sổ bằng thời gian ảo, ghi PNG theo khung.
//!
//! `cargo run --example runtime_headless -- [--software] [--check] [--out <thư mục>]`
//!
//! - Cảnh: ô vuông đỏ dịch 1 dp mỗi 16 ms trong 1 giây ảo (62 khung). Thời gian ảo nên chạy trong
//!   mili-giây và cho kết quả xác định.
//! - `--out <thư mục>`: ghi `frame_000.png`, `frame_001.png`, ...
//! - `--check`: so từng khung với ảnh dựng trực tiếp bằng `OffscreenRenderer` trên cùng adapter
//!   (không so với golden lưu sẵn: khác adapter có thể lệch vài đơn vị). Lệch thì thoát với mã lỗi.
//! - Không có adapter GPU: in `SKIPPED` và thoát 0, trừ khi đặt `MACON_REQUIRE_GPU` (khi đó là lỗi).

use std::path::PathBuf;
use std::time::Duration;

use macon_engine::Error;
use macon_engine::display_list::{DisplayList, RectPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::headless::{HeadlessConfig, TimeMode, run};
use macon_engine::offscreen::{Image, OffscreenConfig, OffscreenRenderer};
use macon_engine::platform::{App, Context, PlatformEvent};

const SIZE: Size = Size::new(96.0, 48.0);
const PERIOD: Duration = Duration::from_millis(16);
const TICKS: u32 = 62; // 62 * 16 ms = 992 ms trong 1 giây ảo

/// Khung thứ `frame` (1-based): ô vuông đỏ dịch sang phải 1 dp mỗi khung.
fn scene(frame: u32) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        Rect::new(Point::new(frame as f32, 18.0), Size::new(12.0, 12.0)),
        Color::rgb(1.0, 0.0, 0.0),
    ));
    list
}

struct Animation {
    ticks: u32,
    frames: u32,
}

impl App for Animation {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::Resized { .. } => {
                // Hẹn lỗi (quá nhiều hẹn giờ) không thể xảy ra với một hẹn duy nhất.
                let _ = ctx.set_timer_after(PERIOD);
            }
            PlatformEvent::Timer(_) => {
                self.ticks += 1;
                ctx.request_redraw();
                if self.ticks < TICKS {
                    let _ = ctx.set_timer_after(PERIOD);
                }
            }
            PlatformEvent::RedrawRequested => {
                self.frames += 1;
                ctx.draw(scene(self.frames));
            }
            _ => {}
        }
    }
}

/// Báo lỗi kiểm tra và thoát với mã 1 (không phải lỗi `Error` của engine).
fn fail(message: &str) -> ! {
    eprintln!("FAIL: {message}");
    std::process::exit(1)
}

fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let software = args.iter().any(|a| a == "--software");
    let check = args.iter().any(|a| a == "--check");
    let out: Option<PathBuf> = args
        .iter()
        .position(|a| a == "--out")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from);
    if let Some(dir) = &out {
        std::fs::create_dir_all(dir).map_err(|e| Error::Image(e.to_string()))?;
    }

    let config = HeadlessConfig {
        time: TimeMode::Virtual,
        duration: Some(Duration::from_secs(1)),
        prefer_software: software,
        ..HeadlessConfig::new(SIZE)
    };
    let mut images: Vec<Image> = Vec::new();
    let started = std::time::Instant::now();
    let result = run(
        config,
        Animation {
            ticks: 0,
            frames: 0,
        },
        |image| images.push(image.clone()),
    );
    match result {
        Ok(()) => {}
        Err(Error::NoAdapter(reason)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
            println!("SKIPPED: no GPU adapter ({reason})");
            return Ok(());
        }
        Err(e) => return Err(e),
    }
    println!(
        "{} khung trong 1 giây ảo, chạy thật {:?}",
        images.len(),
        started.elapsed()
    );
    if images.len() != TICKS as usize {
        fail(&format!("kỳ vọng {TICKS} khung, được {}", images.len()));
    }
    if let Some(dir) = &out {
        for (i, image) in images.iter().enumerate() {
            image.write_png(dir.join(format!("frame_{i:03}.png")))?;
        }
        println!("đã ghi {} PNG vào {}", images.len(), dir.display());
    }
    if check {
        let mut direct = OffscreenRenderer::new(OffscreenConfig {
            prefer_software: software,
        })?;
        for (i, image) in images.iter().enumerate() {
            let expected = direct.render(&scene(i as u32 + 1), SIZE, 1.0, Color::BLACK, None)?;
            if image != &expected {
                fail(&format!("khung {} khác ảnh dựng trực tiếp", i + 1));
            }
        }
        println!("CHECK OK: {} khung khớp ảnh dựng trực tiếp", images.len());
    }
    Ok(())
}
