//! Đo E3.1 trên cửa sổ thật: độ trễ hẹn redraw, độ trễ `Proxy::wake` từ luồng nền, và số khung
//! khi rảnh (`OnDemand` phải là 0). Chỉ in số đo; không có ngưỡng pass/fail.
//!
//! `cargo run --release --example timer_probe`
//! Số đo chỉ đúng cho máy và phiên hiển thị hiện tại.

use std::time::{Duration, Instant};

use macon_engine::display_list::DisplayList;
use macon_engine::geometry::Size;
use macon_engine::platform::{App, Context, PlatformEvent, WindowConfig, run};

const ROUNDS: usize = 40;
const DELAY: Duration = Duration::from_millis(50);
const IDLE: Duration = Duration::from_secs(2);

#[derive(Default)]
struct Probe {
    phase: u8,
    deadline: Option<Instant>,
    lateness_us: Vec<i64>,
    wake_sent: Option<Instant>,
    wake_us: Vec<i64>,
    frames_in_idle: u32,
    idle_start: Option<Instant>,
}

impl Probe {
    fn timer_round(&mut self, ctx: &mut Context) {
        self.deadline = Some(Instant::now() + DELAY);
        let _ = ctx.request_redraw_after(DELAY);
    }

    fn wake_round(&mut self, ctx: &mut Context) {
        let proxy = ctx.proxy();
        let sent = Instant::now();
        self.wake_sent = Some(sent);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(30));
            let _ = proxy.wake();
        });
    }
}

fn pct(v: &mut [i64], p: f64) -> i64 {
    v.sort_unstable();
    v[((v.len() - 1) as f64 * p) as usize]
}

impl App for Probe {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match (self.phase, event) {
            (0, PlatformEvent::Resized { .. }) => {
                self.phase = 1;
                self.timer_round(ctx);
            }
            (1, PlatformEvent::RedrawRequested) => {
                if let Some(d) = self.deadline.take() {
                    self.lateness_us
                        .push(Instant::now().duration_since(d).as_micros() as i64);
                }
                ctx.draw(DisplayList::default());
                if self.lateness_us.len() < ROUNDS {
                    self.timer_round(ctx);
                } else {
                    self.phase = 2;
                    self.wake_round(ctx);
                }
            }
            (2, PlatformEvent::Woken) => {
                if let Some(t) = self.wake_sent.take() {
                    // Trừ 30 ms ngủ cố định của luồng nền.
                    self.wake_us.push(t.elapsed().as_micros() as i64 - 30_000);
                }
                if self.wake_us.len() < ROUNDS {
                    self.wake_round(ctx);
                } else {
                    self.phase = 3;
                    self.idle_start = Some(Instant::now());
                    // Hẹn một lần duy nhất để kết thúc; mọi khung trong lúc chờ là khung thừa.
                    let _ = ctx.set_timer_after(IDLE);
                }
            }
            (3, PlatformEvent::RedrawRequested) => self.frames_in_idle += 1,
            (3, PlatformEvent::Timer(_)) => {
                let mut late = self.lateness_us.clone();
                let mut wake = self.wake_us.clone();
                println!(
                    "timer lateness us (n={}): p50={} p95={} max={}",
                    late.len(),
                    pct(&mut late, 0.5),
                    pct(&mut late, 0.95),
                    pct(&mut late, 1.0)
                );
                println!(
                    "proxy wake latency us (n={}): p50={} p95={} max={}",
                    wake.len(),
                    pct(&mut wake, 0.5),
                    pct(&mut wake, 0.95),
                    pct(&mut wake, 1.0)
                );
                println!(
                    "idle {:?}: frames={} (OnDemand phải là 0, trừ khung hệ điều hành yêu cầu)",
                    self.idle_start.map(|t| t.elapsed()).unwrap_or_default(),
                    self.frames_in_idle
                );
                ctx.exit();
            }
            _ => {}
        }
    }
}

fn main() {
    let config = WindowConfig {
        title: "timer_probe".into(),
        size: Size::new(320.0, 200.0),
    };
    if let Err(e) = run(config, Probe::default()) {
        eprintln!("lỗi: {e}");
        std::process::exit(1);
    }
}
