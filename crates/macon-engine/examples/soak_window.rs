//! Soak cửa sổ thật: vẽ liên tục trong N giây, in số khung, RSS, bộ nhớ GPU engine giữ và lỗi khung theo chu kỳ.
//!
//! `cargo run --release --example soak_window -- [--seconds 60] [--report 10] [--max-growth-mib 32]`
//!
//! - Cần màn hình (Linux không màn hình: Xvfb). Cảnh mỗi khung giống `soak`; chế độ vẽ `RedrawMode::Continuous`.
//! - **Đổi cỡ và thu nhỏ/khôi phục KHÔNG tự động được**: API công khai (`Context`, `App`, `WindowConfig`) không có lệnh
//!   đổi cỡ, thu nhỏ hay khôi phục cửa sổ. Phải lái từ ngoài (trình quản lý cửa sổ, công cụ X11; xem
//!   `docs/research/stress-long-run.md`). Example chỉ đếm số sự kiện `Resized` nhận được để kiểm việc lái có tác dụng.
//! - Mỗi `--report` giây in: số khung, khung/giây, số lần `Resized`, kết quả khung khác thường (không present, thử lại,
//!   hết tài nguyên, lỗi GPU), RSS (MiB), `gpu_bytes_held`, số mục cache glyph.
//! - Kết thúc đo RSS MỚI ngay trong vòng lặp, khi cửa sổ và bộ vẽ còn sống, rồi so với RSS sau 20% thời gian đầu.
//! - "Khung" để xét đạt/trượt là khung ĐÃ PRESENT: lượt vẽ mà engine báo `Frame` (không present, thử lại, hết tài
//!   nguyên, lỗi GPU) không được tính.
//! - Thoát mã 1 khi: RSS tăng hơn `--max-growth-mib`, hoặc đo được RSS mà không có mốc đầu; có khung `GpuError`;
//!   không present khung nào; hai chu kỳ báo cáo liền nhau không có khung (treo vẽ; vì vậy mỗi lần thu nhỏ/che phải
//!   ngắn hơn một chu kỳ); lúc kết thúc đã quá một chu kỳ báo cáo (tối đa nửa `--seconds`) không có khung; cửa sổ bị
//!   đóng trước hạn; hoặc vòng lặp không trả về sau `--seconds` + 120 s (treo, do luồng canh).
//! - RSS không đo được (ngoài Windows/Linux): in `n/a` và không kết luận về rò rỉ.
//! - Không có adapter: in `SKIPPED` và thoát 0, trừ khi đặt `MACON_REQUIRE_GPU` (khi đó là lỗi).

use std::time::{Duration, Instant};

use macon_engine::geometry::Color;
use macon_engine::platform::{self, App, Context, PlatformEvent, RedrawMode, WindowConfig};
use macon_engine::{Error, FrameOutcome};

mod soak_common;
use soak_common::{SIZE, arg_value, rss_mib, scene};

/// Thời gian dư sau `--seconds` trước khi luồng canh coi là treo (gồm cả lúc tạo GPU).
const HANG_GRACE: Duration = Duration::from_secs(120);
/// Số chu kỳ báo cáo liền nhau không có khung nào thì coi là treo vẽ.
const MAX_IDLE_INTERVALS: u32 = 2;

/// Số liệu của cả lượt chạy.
#[derive(Debug, Default)]
struct Summary {
    /// Đã chạy đủ `--seconds` (không bị đóng sớm).
    completed: bool,
    /// Số lượt vẽ (`RedrawRequested`), kể cả lượt không ra màn hình.
    frames: u64,
    /// Số khung đã vẽ mà không có `Frame` nào báo là không present trọn vẹn.
    presented: u64,
    resizes: u64,
    unpresented: u64,
    retries: u64,
    exhausted: u64,
    gpu_errors: u64,
    /// Chuỗi dài nhất các chu kỳ báo cáo liền nhau không có khung nào.
    longest_idle: u32,
    baseline_mib: Option<f64>,
    peak_mib: f64,
    final_mib: Option<f64>,
    /// Thời gian từ khung present cuối tới lúc kết thúc.
    tail_gap: Duration,
    /// Đuôi không khung dài hơn mức này là trượt.
    tail_limit: Duration,
}

/// Mọi lý do làm lượt chạy trượt; rỗng là đạt.
fn failures(s: &Summary, max_growth: f64) -> Vec<String> {
    let mut out = Vec::new();
    if !s.completed {
        out.push("dừng trước khi đủ thời lượng".to_string());
    }
    if s.presented == 0 {
        out.push(format!(
            "không present được khung nào ({} lượt vẽ)",
            s.frames
        ));
    } else if s.tail_gap > s.tail_limit {
        out.push(format!(
            "không present khung nào trong {} s cuối",
            s.tail_gap.as_secs()
        ));
    }
    if s.gpu_errors > 0 {
        out.push(format!("{} khung lỗi GPU", s.gpu_errors));
    }
    if s.longest_idle >= MAX_IDLE_INTERVALS {
        out.push(format!(
            "{} chu kỳ báo cáo liền nhau không có khung",
            s.longest_idle
        ));
    }
    match (s.baseline_mib, s.final_mib) {
        (Some(base), Some(end)) if end - base > max_growth => {
            out.push(format!("RSS tăng {:.0} MiB quá ngưỡng", end - base));
        }
        (None, Some(_)) => {
            out.push("không có mốc RSS: không vẽ khung nào sau 20% thời gian đầu".to_string());
        }
        _ => {}
    }
    out
}

struct SoakWindow<'a> {
    seconds: Duration,
    report: Duration,
    start: Option<Instant>,
    next_report: Instant,
    last_report: Instant,
    window_frames: u64,
    idle: u32,
    /// Lượt vẽ đang chờ: `Frame` (nếu có) tới ngay sau `RedrawRequested`; không có nghĩa là đã present.
    pending: Option<Instant>,
    last_presented: Option<Instant>,
    out: &'a mut Summary,
}

impl SoakWindow<'_> {
    /// Ghi một lượt vẽ.
    fn drawn(&mut self, now: Instant) {
        self.settle();
        self.out.frames += 1;
        self.pending = Some(now);
    }

    /// Tính lượt vẽ đang chờ (nếu còn) là một khung đã present.
    fn settle(&mut self) {
        if let Some(at) = self.pending.take() {
            self.out.presented += 1;
            self.window_frames += 1;
            self.last_presented = Some(at);
        }
    }

    /// Ghi kết quả khung mà engine báo về cho lượt vẽ vừa rồi.
    fn frame_outcome(&mut self, outcome: FrameOutcome) {
        // Engine chỉ phát `Frame` khi khung KHÔNG present trọn vẹn, nên lượt vẽ đang chờ không được tính.
        self.pending = None;
        match outcome {
            FrameOutcome::Success { .. } => self.out.unpresented += 1,
            FrameOutcome::NeedsRetry(_) => self.out.retries += 1,
            FrameOutcome::ResourceExhausted => self.out.exhausted += 1,
            FrameOutcome::GpuError(e) => {
                if self.out.gpu_errors == 0 {
                    eprintln!("lỗi GPU đầu tiên: {e}");
                }
                self.out.gpu_errors += 1;
            }
            _ => {}
        }
    }

    /// Kết thúc đủ thời lượng.
    fn finish(&mut self, now: Instant) {
        self.settle();
        if let Some(since) = self.last_presented.or(self.start) {
            self.out.tail_gap = now.saturating_duration_since(since);
        }
        // Một lần ẩn hợp lệ ngắn hơn một chu kỳ báo cáo; chu kỳ dài hơn nửa lượt chạy thì lấy nửa lượt chạy.
        self.out.tail_limit = self.report.min(self.seconds / 2);
        self.out.completed = true;
    }

    /// In một dòng báo cáo và cập nhật chuỗi chu kỳ không có khung.
    fn print_report(&mut self, now: Instant, elapsed: Duration, ctx: &Context) {
        self.settle();
        let rss = rss_mib();
        if let Some(r) = rss {
            self.out.peak_mib = self.out.peak_mib.max(r);
        }
        let stats = ctx.resource_stats();
        let o = &self.out;
        println!(
            "t={:>4.0}s frames={} presented={} fps={:.1} resized={} unpresented={} retry={} exhausted={} gpu_error={} rss={} MiB gpu_bytes_held={} glyph_cache={}",
            elapsed.as_secs_f64(),
            o.frames,
            o.presented,
            self.window_frames as f64 / (now - self.last_report).as_secs_f64(),
            o.resizes,
            o.unpresented,
            o.retries,
            o.exhausted,
            o.gpu_errors,
            rss.map_or("n/a".into(), |r| format!("{r:.0}")),
            stats.gpu_bytes_held,
            stats.glyph_cache_entries,
        );
        self.idle = if self.window_frames == 0 {
            self.idle + 1
        } else {
            0
        };
        self.out.longest_idle = self.out.longest_idle.max(self.idle);
        self.window_frames = 0;
        self.last_report = now;
    }

    /// Hẹn lần thức kế tiếp: mốc báo cáo hoặc mốc kết thúc, cái nào tới trước.
    fn schedule(&self, start: Instant, ctx: &mut Context) {
        let next = self.next_report.min(start + self.seconds);
        if let Err(e) = ctx.set_timer_after(next.saturating_duration_since(Instant::now())) {
            eprintln!("không hẹn giờ được: {e}");
            ctx.exit();
        }
    }

    fn tick(&mut self, ctx: &mut Context) {
        let Some(start) = self.start else {
            return;
        };
        let now = Instant::now();
        let elapsed = now - start;
        if now >= self.next_report {
            self.print_report(now, elapsed, ctx);
            while self.next_report <= now {
                self.next_report += self.report;
            }
        }
        if elapsed >= self.seconds {
            // Đo ở đây, khi cửa sổ và bộ vẽ còn sống: sau `platform::run` chúng đã bị huỷ.
            self.out.final_mib = rss_mib();
            self.finish(now);
            println!("diagnostics: {:?}", ctx.resource_stats().diagnostics);
            ctx.exit();
        } else {
            self.schedule(start, ctx);
        }
    }
}

impl App for SoakWindow<'_> {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::CloseRequested => ctx.exit(),
            PlatformEvent::Resized { size, scale_factor } => {
                self.out.resizes += 1;
                if self.start.is_none() {
                    println!(
                        "cửa sổ {}x{} dp, scale {scale_factor}",
                        size.width, size.height
                    );
                    let now = Instant::now();
                    self.start = Some(now);
                    self.last_report = now;
                    self.next_report = now + self.report;
                    ctx.set_redraw_mode(RedrawMode::Continuous);
                    self.schedule(now, ctx);
                }
                ctx.request_redraw();
            }
            PlatformEvent::RedrawRequested => {
                ctx.clear(Color::BLACK);
                ctx.draw(scene(self.out.frames));
                self.drawn(Instant::now());
                if self.out.baseline_mib.is_none()
                    && self.start.is_some_and(|s| s.elapsed() >= self.seconds / 5)
                {
                    self.out.baseline_mib = rss_mib();
                }
            }
            PlatformEvent::Frame(outcome) => self.frame_outcome(outcome),
            PlatformEvent::MemoryPressure(level) => println!("áp lực bộ nhớ: {level:?}"),
            PlatformEvent::Timer(_) => self.tick(ctx),
            _ => {}
        }
    }
}

fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seconds: u64 = arg_value(&args, "--seconds", 60);
    let report: u64 = arg_value(&args, "--report", 10).max(1);
    let max_growth: f64 = arg_value(&args, "--max-growth-mib", 32.0);
    println!("soak cửa sổ: {seconds} s, báo cáo mỗi {report} s");

    // Vòng lặp treo thì hẹn giờ trong app không chạy: canh từ luồng riêng.
    let limit = Duration::from_secs(seconds).saturating_add(HANG_GRACE);
    std::thread::spawn(move || {
        std::thread::sleep(limit);
        eprintln!(
            "FAIL: vòng lặp không trả về sau {} s (treo)",
            limit.as_secs()
        );
        std::process::exit(1);
    });

    let mut out = Summary::default();
    let now = Instant::now();
    let app = SoakWindow {
        seconds: Duration::from_secs(seconds),
        report: Duration::from_secs(report),
        start: None,
        next_report: now,
        last_report: now,
        window_frames: 0,
        idle: 0,
        pending: None,
        last_presented: None,
        out: &mut out,
    };
    match platform::run(WindowConfig::new("Macon soak_window", SIZE), app) {
        Ok(()) => {}
        Err(Error::NoAdapter(reason)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
            println!("SKIPPED: no GPU adapter ({reason})");
            return Ok(());
        }
        Err(e) => return Err(e),
    }

    println!(
        "{} lượt vẽ, {} khung đã present, {} lần Resized",
        out.frames, out.presented, out.resizes
    );
    let measured = out.baseline_mib.zip(out.final_mib);
    if let Some((base, end)) = measured {
        println!(
            "RSS sau khởi động {base:.0} MiB -> cuối (đo lúc thoát) {end:.0} MiB (đỉnh quan sát {:.0}): tăng {:+.0} MiB, ngưỡng {max_growth:.0}",
            out.peak_mib.max(end),
            end - base,
        );
    }
    let failed = failures(&out, max_growth);
    if !failed.is_empty() {
        for reason in &failed {
            eprintln!("FAIL: {reason}");
        }
        std::process::exit(1);
    }
    if measured.is_some() {
        println!("SOAK OK");
    } else {
        println!("RSS không đo được trên nền tảng này: không kết luận về rò rỉ");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use macon_engine::RetryReason;

    fn healthy() -> Summary {
        Summary {
            completed: true,
            frames: 100,
            presented: 100,
            baseline_mib: Some(100.0),
            final_mib: Some(132.0),
            ..Summary::default()
        }
    }

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    /// Chạy giả `--seconds 90 --report 60`: mỗi giây một lượt vẽ, `outcome(giây)` là `Frame` engine báo (nếu có).
    fn simulate(draw_until: u64, outcome: impl Fn(u64) -> Option<FrameOutcome>) -> Summary {
        let start = Instant::now();
        let mut out = Summary::default();
        let mut app = SoakWindow {
            seconds: secs(90),
            report: secs(60),
            start: Some(start),
            next_report: start + secs(60),
            last_report: start,
            window_frames: 0,
            idle: 0,
            pending: None,
            last_presented: None,
            out: &mut out,
        };
        for t in 0..draw_until {
            app.drawn(start + secs(t));
            if let Some(o) = outcome(t) {
                app.frame_outcome(o);
            }
        }
        app.finish(start + secs(90));
        out
    }

    #[test]
    fn drawing_to_the_end_passes() {
        let s = simulate(90, |_| None);
        assert_eq!(s.presented, 90);
        assert_eq!(failures(&s, 32.0), Vec::<String>::new());
    }

    #[test]
    fn frames_that_never_reach_the_screen_are_not_a_pass() {
        let rejected = [
            FrameOutcome::Success { presented: false },
            FrameOutcome::NeedsRetry(RetryReason::SurfaceTimeout),
            FrameOutcome::ResourceExhausted,
        ];
        for o in rejected {
            let s = simulate(90, |_| Some(o.clone()));
            assert_eq!(s.presented, 0, "{o:?}");
            assert!(!failures(&s, 32.0).is_empty(), "{o:?}");
        }
    }

    #[test]
    fn rejected_frames_in_the_tail_do_not_count_as_drawing() {
        let s = simulate(90, |t| (t >= 10).then_some(FrameOutcome::ResourceExhausted));
        assert_eq!(s.presented, 10);
        assert!(!failures(&s, 32.0).is_empty());
    }

    #[test]
    fn drawing_that_stops_before_the_end_fails() {
        let s = simulate(10, |_| None);
        assert!(!failures(&s, 32.0).is_empty());
    }

    #[test]
    fn measurable_rss_without_a_baseline_fails() {
        let mut s = healthy();
        s.baseline_mib = None;
        assert_eq!(failures(&s, 32.0).len(), 1);
    }

    #[test]
    fn healthy_run_passes_at_the_growth_limit() {
        assert!(failures(&healthy(), 32.0).is_empty());
    }

    #[test]
    fn each_broken_condition_fails_alone() {
        let cases: [fn(&mut Summary); 5] = [
            |s| s.completed = false,
            |s| s.presented = 0,
            |s| s.gpu_errors = 1,
            |s| s.longest_idle = MAX_IDLE_INTERVALS,
            |s| s.final_mib = Some(132.5),
        ];
        for (i, broken) in cases.into_iter().enumerate() {
            let mut s = healthy();
            broken(&mut s);
            assert_eq!(failures(&s, 32.0).len(), 1, "case {i}");
        }
    }

    #[test]
    fn one_idle_interval_and_unmeasured_rss_are_not_failures() {
        let mut s = healthy();
        s.longest_idle = MAX_IDLE_INTERVALS - 1;
        s.final_mib = None;
        assert!(failures(&s, 32.0).is_empty());
    }
}
