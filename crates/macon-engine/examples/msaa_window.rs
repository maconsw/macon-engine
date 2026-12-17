//! Thử MSAA 4 mẫu trên cửa sổ thật (WP-MSAA b7).
//!
//! `cargo run -p macon-engine --example msaa_window -- x4` (mặc định) hoặc `-- off`. Đóng cửa sổ để thoát.
//! Thêm `--seconds N` để vẽ liên tục N giây rồi tự thoát; mỗi giây in `fps` và khoảng cách giữa hai khung
//! (p50, p95, lớn nhất, ms), thêm `(đổi cỡ)` nếu trong giây đó cửa sổ bị đổi cỡ. fps bị khoá ở tần số quét của màn hình.
//!
//! Chạy hai lần (`x4` rồi `off`) ở cùng cỡ cửa sổ và so: hình giống nhau (mép bo góc có thể khác rất ít), không
//! mất hình, không sọc, không đen; `x4` giữ thêm bộ nhớ GPU (dòng `gpu_bytes_held`) và `effects_degraded` đứng ở 0.
//! Kéo đổi cỡ vài lần và thu nhỏ rồi mở lại: không treo, stderr không có lỗi của wgpu. Nếu adapter không vẽ được
//! 4 mẫu thì chương trình thoát với lỗi `not supported by the GPU adapter` (kết quả hợp lệ, cần ghi lại).

use macon_engine::display_list::{DisplayList, RectPrimitive, TextPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::graphics::msaa::Msaa;
use macon_engine::platform::{self, App, Context, PlatformEvent, WindowConfig};
use macon_engine::text::TextStyle;
use std::time::{Duration, Instant};

struct MsaaApp {
    label: &'static str,
    /// Số khung đã vẽ từ lần đổi cỡ gần nhất.
    frames: u32,
    /// Vẽ liên tục tới hết thời gian này rồi thoát (`--seconds`); `None`: vẽ khi cần.
    run_for: Option<Duration>,
    start: Option<Instant>,
    last_frame: Option<Instant>,
    second_start: Option<Instant>,
    /// Khoảng cách giữa hai khung liên tiếp (ms) trong giây hiện tại và trong cả lượt.
    second: Vec<f64>,
    all: Vec<f64>,
    resized_this_second: bool,
    /// Đã in tổng và xin thoát: các sự kiện còn lại không đo nữa.
    finished: bool,
}

/// `p` trong `[0, 1]` của `v` (đã sắp xếp), ms.
fn pct(v: &[f64], p: f64) -> f64 {
    v[((v.len() - 1) as f64 * p).round() as usize]
}

fn summary(v: &mut [f64]) -> String {
    if v.is_empty() {
        return "không có khung".to_string();
    }
    v.sort_by(f64::total_cmp);
    format!(
        "khung={} p50={:.2}ms p95={:.2}ms max={:.2}ms",
        v.len(),
        pct(v, 0.5),
        pct(v, 0.95),
        v[v.len() - 1]
    )
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

fn scene() -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        rect(20.0, 20.0, 160.0, 100.0),
        Color::rgb(0.9, 0.3, 0.3),
    ));
    list.push_rect(
        RectPrimitive::new(rect(200.0, 20.0, 160.0, 100.0), Color::rgb(0.2, 0.7, 0.4))
            .rounded(16.0),
    );
    list.push_rect(
        RectPrimitive::new(rect(380.0, 20.0, 160.0, 100.0), Color::WHITE)
            .rounded(16.0)
            .bordered(4.0, Color::rgb(0.1, 0.3, 0.8)),
    );
    list.push_rect(
        RectPrimitive::new(
            rect(20.0, 140.0, 120.0, 120.0),
            Color::new(1.0, 1.0, 0.0, 0.5),
        )
        .rounded(60.0),
    );
    list.push_text(TextPrimitive::new(
        Point::new(160.0, 150.0),
        "Tiếng Việt: Ặ ữ Đ đ — Nguyễn Thị Ánh Tuyết",
        Color::WHITE,
        TextStyle::new(20.0).with_max_width(120.0),
    ));
    list
}

impl App for MsaaApp {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::CloseRequested => ctx.exit(),
            PlatformEvent::Resized { .. } => {
                self.frames = 0;
                self.resized_this_second = true;
                ctx.request_redraw();
            }
            PlatformEvent::RedrawRequested => {
                ctx.clear(Color::rgb(0.12, 0.12, 0.14));
                ctx.draw(scene());
                self.frames += 1;
                let now = Instant::now();
                if let (Some(run_for), false) = (self.run_for, self.finished) {
                    let start = *self.start.get_or_insert(now);
                    if let Some(last) = self.last_frame {
                        let dt = (now - last).as_secs_f64() * 1000.0;
                        self.second.push(dt);
                        self.all.push(dt);
                    }
                    self.last_frame = Some(now);
                    let second_start = *self.second_start.get_or_insert(now);
                    if now - second_start >= Duration::from_secs(1) {
                        let fps = self.second.len() as f64 / (now - second_start).as_secs_f64();
                        println!(
                            "msaa={} fps={fps:.1} {}{}",
                            self.label,
                            summary(&mut self.second),
                            if self.resized_this_second {
                                " (đổi cỡ)"
                            } else {
                                ""
                            }
                        );
                        self.second.clear();
                        self.resized_this_second = false;
                        self.second_start = Some(now);
                    }
                    if now - start >= run_for {
                        println!("msaa={} TỔNG {}", self.label, summary(&mut self.all));
                        self.finished = true;
                        ctx.exit();
                    } else {
                        ctx.request_redraw();
                    }
                }
                // Số đọc ở đầu khung là của khung trước: in từ khung thứ hai sau mỗi lần đổi cỡ.
                if self.frames == 2 {
                    let stats = ctx.resource_stats();
                    println!(
                        "msaa={} gpu_bytes_held={} effects_degraded={}",
                        self.label, stats.gpu_bytes_held, stats.diagnostics.effects_degraded
                    );
                }
                if self.run_for.is_none() && self.frames < 2 {
                    ctx.request_redraw();
                }
            }
            _ => {}
        }
    }
}

fn main() -> Result<(), macon_engine::Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let run_for = args
        .iter()
        .position(|a| a == "--seconds")
        .and_then(|i| args.get(i + 1))
        .and_then(|n| n.parse::<u64>().ok())
        .map(Duration::from_secs);
    let (label, msaa) = match args
        .first()
        .map(String::as_str)
        .filter(|a| *a != "--seconds")
    {
        None | Some("x4") => ("x4", Msaa::X4),
        Some("off") => ("off", Msaa::Off),
        Some(other) => {
            eprintln!("cách dùng: msaa_window [x4|off] (nhận được `{other}`)");
            std::process::exit(2);
        }
    };
    platform::run(
        WindowConfig::new(format!("Macon MSAA {label}"), Size::new(600.0, 300.0)).with_msaa(msaa),
        MsaaApp {
            label,
            frames: 0,
            run_for,
            start: None,
            last_frame: None,
            second_start: None,
            second: Vec::new(),
            all: Vec::new(),
            resized_this_second: false,
            finished: false,
        },
    )
}
