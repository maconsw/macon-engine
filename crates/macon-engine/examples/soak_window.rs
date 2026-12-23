//! Soak cửa sổ thật: vẽ liên tục trong N giây, in số khung, RSS, bộ nhớ GPU engine giữ và lỗi khung theo chu kỳ.
//!
//! `cargo run --release --example soak_window -- [--seconds 60] [--report 10] [--max-growth-mib 32] [--max-stall 10]
//! [--max-fps N]`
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
//! - Trượt NGAY (in `FAIL t=..s: lý do`, thoát vòng lặp, không đợi hết giờ) khi: cửa sổ bị thu nhỏ (`Resized` cỡ 0),
//!   hoặc quá `--max-stall` giây (mặc định 10) không present khung nào (ẩn, che mà hệ điều hành ngừng cấp khung, treo
//!   vẽ, máy ngủ). Giá trị đang dùng bị kẹp về nửa `--seconds` và hai lần `--report`, và in ở dòng đầu; lúc kết thúc
//!   khoảng trống cuối còn không được dài hơn `--report`. Cửa sổ bị che mà vẫn present được (vd. Windows) thì KHÔNG
//!   phát hiện được.
//! - `--max-fps N` (mặc định tắt: API không cho biết tần số quét): trượt khi trung bình một chu kỳ báo cáo quá N
//!   khung/giây.
//! - Thoát mã 1 còn khi: RSS tăng hơn `--max-growth-mib`, hoặc đo được RSS mà không có mốc đầu; có khung `GpuError`;
//!   không present khung nào; cửa sổ bị đóng trước hạn; `--max-fps` không phải số dương; hoặc (do luồng canh) vòng
//!   lặp im lặng quá `--max-stall` + 5 s (treo trong lời gọi GPU/driver) hay không trả về sau `--seconds` + 120 s.
//! - RSS không đo được (ngoài Windows/Linux): in `n/a` và không kết luận về rò rỉ.
//! - Không có adapter: in `SKIPPED` và thoát 0, trừ khi đặt `MACON_REQUIRE_GPU` (khi đó là lỗi).

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use macon_engine::geometry::Color;
use macon_engine::platform::{self, App, Context, PlatformEvent, RedrawMode, WindowConfig};
use macon_engine::{Error, FrameOutcome};

mod soak_common;
use soak_common::{SIZE, arg_value, rss_mib, scene};

/// Thời gian dư sau `--seconds` trước khi luồng canh coi là treo (gồm cả lúc tạo GPU).
const HANG_GRACE: Duration = Duration::from_secs(120);
/// `--max-stall` mặc định: số giây không present khung nào thì trượt.
const DEFAULT_MAX_STALL_SECS: u64 = 10;
/// Phần luồng canh chờ thêm sau `--max-stall`, để thông báo chi tiết của vòng lặp ra trước.
const WATCHDOG_MARGIN: Duration = Duration::from_secs(5);

/// `--max-stall` đang dùng: số đã yêu cầu (ít nhất 1 s), kẹp về nửa `--seconds` và hai chu kỳ báo cáo, để lượt ngắn
/// hay ngưỡng quá lớn không làm phép kiểm lỏng đi.
fn effective_max_stall(requested: u64, run: Duration, report: Duration) -> Duration {
    Duration::from_secs(requested.max(1))
        .min(run / 2)
        .min(report.saturating_mul(2))
}

/// Dòng đầu log: ghi các ngưỡng đang dùng để log làm bằng chứng được.
fn config_line(
    seconds: u64,
    report: u64,
    requested: u64,
    max_stall: Duration,
    max_fps: Option<f64>,
) -> String {
    let max_fps = max_fps.map_or("tắt".to_string(), |f| f.to_string());
    format!(
        "soak cửa sổ: {seconds} s, báo cáo mỗi {report} s, max-stall {:.1} s (yêu cầu {requested} s), max-fps {max_fps}",
        max_stall.as_secs_f64()
    )
}

/// Đọc `--max-fps` (không có là tắt). Giá trị hỏng là lỗi, không lặng lẽ tắt phép kiểm.
fn parse_max_fps(args: &[String]) -> Result<Option<f64>, String> {
    let Some(i) = args.iter().position(|a| a == "--max-fps") else {
        return Ok(None);
    };
    args.get(i + 1)
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|f| f.is_finite() && *f > 0.0)
        .map(Some)
        .ok_or_else(|| "--max-fps cần một số dương".to_string())
}

/// Khung present trong một chu kỳ `period` có nhanh hơn `max_fps` không.
fn fps_fault(frames: u64, period: Duration, max_fps: f64) -> Option<String> {
    let fps = frames as f64 / period.as_secs_f64();
    (fps > max_fps).then(|| {
        format!(
            "{fps:.1} khung/s trong {:.1} s, quá --max-fps {max_fps} (khung không bị vsync chặn: cửa sổ có thể không còn hiển thị)",
            period.as_secs_f64()
        )
    })
}

/// Mốc sống của vòng lặp, cho luồng canh đọc: số ms kể từ `epoch` cộng 1.
struct Heartbeat {
    epoch: Instant,
    last: AtomicU64,
}

impl Heartbeat {
    /// Chưa có mốc nào: lúc tạo GPU chỉ có giới hạn tổng.
    const IDLE: u64 = 0;
    /// Lượt đã xong: không canh mốc sống nữa (dọn dẹp chỉ còn giới hạn tổng).
    const DISARMED: u64 = u64::MAX;

    fn new(epoch: Instant) -> Self {
        Self {
            epoch,
            last: AtomicU64::new(Self::IDLE),
        }
    }

    /// Vòng lặp còn sống lúc `now`. Chỉ luồng vòng lặp ghi.
    fn beat(&self, now: Instant) {
        if self.last.load(Ordering::Relaxed) != Self::DISARMED {
            let ms = now.saturating_duration_since(self.epoch).as_millis() as u64;
            self.last.store(ms + 1, Ordering::Relaxed);
        }
    }

    fn disarm(&self) {
        self.last.store(Self::DISARMED, Ordering::Relaxed);
    }

    /// Thời gian im lặng tính tới `now`; `None` khi không canh.
    fn silent(&self, now: Instant) -> Option<Duration> {
        match self.last.load(Ordering::Relaxed) {
            Self::IDLE | Self::DISARMED => None,
            v => Some(
                now.saturating_duration_since(self.epoch)
                    .saturating_sub(Duration::from_millis(v - 1)),
            ),
        }
    }
}

/// Luồng canh có nên trượt không, khi đã chạy `running` và vòng lặp im lặng `silent`.
fn watchdog_fault(
    running: Duration,
    limit: Duration,
    silent: Option<Duration>,
    max_stall: Duration,
) -> Option<String> {
    if running >= limit {
        return Some(format!(
            "vòng lặp không trả về sau {} s (treo)",
            limit.as_secs()
        ));
    }
    silent
        .filter(|s| *s > max_stall.saturating_add(WATCHDOG_MARGIN))
        .map(|s| {
            format!(
                "vòng lặp không phản hồi trong {:.1} s, quá --max-stall {:.1} s (treo, vd. trong lời gọi GPU/driver), sau {:.0} s chạy",
                s.as_secs_f64(),
                max_stall.as_secs_f64(),
                running.as_secs_f64()
            )
        })
}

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
    baseline_mib: Option<f64>,
    peak_mib: f64,
    final_mib: Option<f64>,
    /// Lý do cửa sổ làm hỏng lượt chạy (kèm thời điểm); có thì dừng ngay.
    fault: Option<String>,
}

/// Cỡ cửa sổ (dp) vừa báo có làm trượt không: thu nhỏ thì báo cỡ 0.
fn minimized_fault(width: f32, height: f32) -> Option<String> {
    (width <= 0.0 || height <= 0.0)
        .then(|| format!("cửa sổ bị thu nhỏ (Resized {width}x{height} dp)"))
}

/// Khoảng `gap` không present khung nào có làm trượt không.
fn stall_fault(gap: Duration, max_stall: Duration) -> Option<String> {
    (gap > max_stall).then(|| {
        format!(
            "không present khung nào trong {:.1} s, quá giới hạn {:.1} s (cửa sổ bị ẩn/che hoặc ngừng vẽ)",
            gap.as_secs_f64(),
            max_stall.as_secs_f64()
        )
    })
}

/// Lúc hẹn thức kế tiếp: mốc báo cáo, mốc kết thúc, hoặc lúc khung present cuối (`seen`) vừa quá cũ.
fn next_wake(next_report: Instant, end: Instant, seen: Instant, max_stall: Duration) -> Instant {
    // Dư 1 ms: thức đúng mốc thì khoảng cách mới bằng giới hạn, chưa quá.
    let stale = seen + max_stall + Duration::from_millis(1);
    next_report.min(end).min(stale)
}

/// Mọi lý do làm lượt chạy trượt; rỗng là đạt.
fn failures(s: &Summary, max_growth: f64) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(fault) = &s.fault {
        out.push(fault.clone());
    } else if !s.completed {
        out.push("dừng trước khi đủ thời lượng".to_string());
    }
    if s.presented == 0 {
        out.push(format!(
            "không present được khung nào ({} lượt vẽ)",
            s.frames
        ));
    }
    if s.gpu_errors > 0 {
        out.push(format!("{} khung lỗi GPU", s.gpu_errors));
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
    max_stall: Duration,
    /// Lượt vẽ đang chờ: `Frame` (nếu có) tới ngay sau `RedrawRequested`; không có nghĩa là đã present.
    pending: Option<Instant>,
    last_presented: Option<Instant>,
    /// Trần khung/giây của một chu kỳ báo cáo; `None` là không kiểm.
    max_fps: Option<f64>,
    heartbeat: Arc<Heartbeat>,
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
            self.check_gap(at);
            self.out.presented += 1;
            self.window_frames += 1;
            self.last_presented = Some(at);
        }
    }

    /// Trượt nếu từ khung present cuối (chưa có thì từ lúc bắt đầu) tới `now` đã quá `--max-stall`.
    fn check_gap(&mut self, now: Instant) {
        if let Some(since) = self.last_presented.or(self.start)
            && let Some(reason) = stall_fault(now.saturating_duration_since(since), self.max_stall)
        {
            self.fail(now, reason);
        }
    }

    /// Kiểm định kỳ, kể cả khi không còn lượt vẽ nào.
    fn check_stall(&mut self, now: Instant) {
        self.settle();
        self.check_gap(now);
    }

    /// Ghi nhận cỡ cửa sổ vừa báo.
    fn resized(&mut self, now: Instant, width: f32, height: f32) {
        self.out.resizes += 1;
        if let Some(reason) = minimized_fault(width, height) {
            self.fail(now, reason);
        }
    }

    /// In ngay lý do trượt đầu tiên kèm thời điểm; vòng lặp thoát sau sự kiện này.
    fn fail(&mut self, now: Instant, reason: String) {
        if self.out.fault.is_none() {
            let at = self
                .start
                .map_or(Duration::ZERO, |s| now.saturating_duration_since(s));
            let message = format!("t={:.1}s: {reason}", at.as_secs_f64());
            eprintln!("FAIL {message}");
            self.out.fault = Some(message);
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

    /// Đóng chu kỳ báo cáo đang đếm: trượt nếu quá `--max-fps`, trả về khung/giây.
    fn close_period(&mut self, now: Instant) -> f64 {
        self.settle();
        let period = now.saturating_duration_since(self.last_report);
        let frames = std::mem::take(&mut self.window_frames);
        self.last_report = now;
        if let Some(reason) = self.max_fps.and_then(|max| fps_fault(frames, period, max)) {
            self.fail(now, reason);
        }
        frames as f64 / period.as_secs_f64()
    }

    /// Sau mỗi sự kiện: ghi mốc sống, hoặc thôi canh khi lượt đã xong.
    fn alive(&self, now: Instant, closing: bool) {
        if closing || self.out.completed || self.out.fault.is_some() {
            self.heartbeat.disarm();
        } else if self.start.is_some() {
            self.heartbeat.beat(now);
        }
    }

    /// Kết thúc đủ thời lượng.
    fn finish(&mut self, now: Instant) {
        self.check_stall(now);
        // Đuôi không được lỏng hơn một chu kỳ báo cáo không khung.
        if let Some(since) = self.last_presented.or(self.start)
            && let Some(reason) = stall_fault(
                now.saturating_duration_since(since),
                self.max_stall.min(self.report),
            )
        {
            self.fail(now, reason);
        }
        // Chu kỳ dở dang cuối chỉ xét tốc độ khi đủ dài (kể cả lượt ngắn hơn một chu kỳ).
        if now.saturating_duration_since(self.last_report) >= self.report.min(self.seconds) / 2 {
            self.close_period(now);
        }
        self.out.completed = self.out.fault.is_none();
    }

    /// In một dòng báo cáo.
    fn print_report(&mut self, now: Instant, elapsed: Duration, ctx: &Context) {
        let fps = self.close_period(now);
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
            fps,
            o.resizes,
            o.unpresented,
            o.retries,
            o.exhausted,
            o.gpu_errors,
            rss.map_or("n/a".into(), |r| format!("{r:.0}")),
            stats.gpu_bytes_held,
            stats.glyph_cache_entries,
        );
    }

    /// Hẹn lần thức kế tiếp (xem `next_wake`).
    fn schedule(&self, start: Instant, ctx: &mut Context) {
        let next = next_wake(
            self.next_report,
            start + self.seconds,
            self.last_presented.unwrap_or(start),
            self.max_stall,
        );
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
        self.check_stall(now);
        if self.out.fault.is_some() {
            return;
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
        let closing = matches!(event, PlatformEvent::CloseRequested);
        match event {
            PlatformEvent::CloseRequested => ctx.exit(),
            PlatformEvent::Resized { size, scale_factor } => {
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
                self.resized(Instant::now(), size.width, size.height);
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
        if self.out.fault.is_some() {
            ctx.exit();
        }
        self.alive(Instant::now(), closing);
    }
}

fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seconds: u64 = arg_value(&args, "--seconds", 60);
    let report: u64 = arg_value(&args, "--report", 10).max(1);
    let max_growth: f64 = arg_value(&args, "--max-growth-mib", 32.0);
    let max_stall: u64 = arg_value(&args, "--max-stall", DEFAULT_MAX_STALL_SECS).max(1);
    let max_fps = match parse_max_fps(&args) {
        Ok(v) => v,
        Err(reason) => {
            eprintln!("FAIL: {reason}");
            std::process::exit(1);
        }
    };
    let requested = max_stall;
    let max_stall = effective_max_stall(
        max_stall,
        Duration::from_secs(seconds),
        Duration::from_secs(report),
    );
    println!(
        "{}",
        config_line(seconds, report, requested, max_stall, max_fps)
    );

    // Vòng lặp treo (vd. kẹt trong lời gọi GPU) thì hẹn giờ trong app không chạy: canh từ luồng riêng.
    let heartbeat = Arc::new(Heartbeat::new(Instant::now()));
    let watched = Arc::clone(&heartbeat);
    let limit = Duration::from_secs(seconds).saturating_add(HANG_GRACE);
    std::thread::spawn(move || {
        let began = Instant::now();
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let now = Instant::now();
            let running = now.saturating_duration_since(began);
            if let Some(reason) = watchdog_fault(running, limit, watched.silent(now), max_stall) {
                eprintln!("FAIL: {reason}");
                std::process::exit(1);
            }
        }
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
        max_stall,
        pending: None,
        last_presented: None,
        max_fps,
        heartbeat,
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

    /// Cửa sổ giả `--seconds 90 --report 60 --max-stall 10`.
    fn window(start: Instant, out: &mut Summary) -> SoakWindow<'_> {
        SoakWindow {
            seconds: secs(90),
            report: secs(60),
            start: Some(start),
            next_report: start + secs(60),
            last_report: start,
            window_frames: 0,
            max_stall: secs(10),
            pending: None,
            last_presented: None,
            max_fps: None,
            heartbeat: Arc::new(Heartbeat::new(start)),
            out,
        }
    }

    /// Chạy giả: mỗi giây một lượt vẽ, `outcome(giây)` là `Frame` engine báo (nếu có).
    fn simulate(draw_until: u64, outcome: impl Fn(u64) -> Option<FrameOutcome>) -> Summary {
        let start = Instant::now();
        let mut out = Summary::default();
        let mut app = window(start, &mut out);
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
            |s| s.fault = Some("t=1.0s: x".to_string()),
            |s| s.final_mib = Some(132.5),
        ];
        for (i, broken) in cases.into_iter().enumerate() {
            let mut s = healthy();
            broken(&mut s);
            assert_eq!(failures(&s, 32.0).len(), 1, "case {i}");
        }
    }

    #[test]
    fn unmeasured_rss_is_not_a_failure() {
        let mut s = healthy();
        s.final_mib = None;
        assert!(failures(&s, 32.0).is_empty());
    }

    #[test]
    fn a_zero_sized_window_is_minimized() {
        assert!(minimized_fault(0.0, 0.0).is_some());
        assert!(minimized_fault(800.0, 0.0).is_some());
        assert!(minimized_fault(0.0, 600.0).is_some());
        assert!(minimized_fault(800.0, 600.0).is_none());
    }

    #[test]
    fn only_a_gap_past_the_limit_is_a_stall() {
        assert!(stall_fault(secs(10), secs(10)).is_none());
        assert!(stall_fault(secs(10) + Duration::from_millis(1), secs(10)).is_some());
    }

    #[test]
    fn minimizing_fails_at_once_with_the_time() {
        let start = Instant::now();
        let mut out = Summary::default();
        window(start, &mut out).resized(start + secs(25), 0.0, 0.0);
        let fault = out.fault.clone().unwrap_or_default();
        assert!(fault.starts_with("t=25.0s: "), "{fault}");
        assert_eq!(failures(&out, 32.0)[0], fault);
    }

    #[test]
    fn a_stall_is_reported_without_any_further_frame() {
        let start = Instant::now();
        let mut out = Summary::default();
        let mut app = window(start, &mut out);
        app.drawn(start + secs(5));
        app.check_stall(start + secs(15));
        assert_eq!(app.out.fault, None);
        app.check_stall(start + secs(16));
        let fault = out.fault.unwrap_or_default();
        assert!(fault.starts_with("t=16.0s: "), "{fault}");
    }

    #[test]
    fn a_stall_that_recovers_still_fails() {
        let s = simulate(90, |t| {
            (20..40)
                .contains(&t)
                .then_some(FrameOutcome::Success { presented: false })
        });
        assert!(s.fault.is_some());
        assert!(!failures(&s, 32.0).is_empty());
    }

    #[test]
    fn the_timer_wakes_when_the_last_frame_gets_too_old() {
        let start = Instant::now();
        let at = |n| start + secs(n);
        let wake = next_wake(at(60), at(90), at(5), secs(10));
        assert!(wake > at(15) && wake < at(16));
        assert_eq!(next_wake(at(12), at(90), at(5), secs(10)), at(12));
        assert_eq!(next_wake(at(60), at(14), at(5), secs(10)), at(14));
    }

    /// Cửa sổ giả với `--seconds`, `--report`, `--max-stall` như `main` tính.
    fn configured(
        start: Instant,
        (seconds, report, max_stall): (u64, u64, u64),
        out: &mut Summary,
    ) -> SoakWindow<'_> {
        let mut app = window(start, out);
        app.seconds = secs(seconds);
        app.report = secs(report);
        app.next_report = start + secs(report);
        app.max_stall = effective_max_stall(max_stall, secs(seconds), secs(report));
        app
    }

    #[test]
    fn max_stall_is_capped_by_the_run_and_the_report_period() {
        let used = |m, s, r| effective_max_stall(m, secs(s), secs(r));
        assert_eq!(used(7, 90, 60), secs(7));
        assert_eq!(used(10, 10, 10), secs(5));
        assert_eq!(used(3600, 28800, 60), secs(120));
        assert_eq!(used(10, 90, 2), secs(4));
        assert_eq!(used(0, 90, 10), secs(1));
    }

    #[test]
    fn a_short_run_that_stops_early_fails() {
        let start = Instant::now();
        let mut out = Summary::default();
        let mut app = configured(start, (10, 10, 10), &mut out);
        for t in 0..=3 {
            app.drawn(start + secs(t));
        }
        app.finish(start + secs(10));
        assert!(out.fault.is_some());
    }

    #[test]
    fn the_tail_is_never_looser_than_one_report_period() {
        let start = Instant::now();
        let mut out = Summary::default();
        let mut app = configured(start, (90, 2, 10), &mut out);
        for t in 0..=87 {
            app.drawn(start + secs(t));
        }
        app.finish(start + secs(90));
        assert!(out.fault.is_some());
    }

    #[test]
    fn the_first_line_shows_the_values_in_use() {
        let line = config_line(10, 10, 10, secs(5), None);
        assert!(line.contains("max-stall 5.0 s (yêu cầu 10 s)"), "{line}");
        assert!(line.contains("max-fps tắt"), "{line}");
        let line = config_line(90, 60, 10, secs(10), Some(75.0));
        assert!(line.contains("max-fps 75"), "{line}");
    }

    #[test]
    fn max_fps_is_off_unless_given_and_rejects_junk() {
        let parse = |a: &[&str]| {
            let owned: Vec<String> = a.iter().map(|s| s.to_string()).collect();
            parse_max_fps(&owned)
        };
        assert_eq!(parse(&[]), Ok(None));
        assert_eq!(parse(&["--max-fps", "75"]), Ok(Some(75.0)));
        for bad in [
            &["--max-fps"][..],
            &["--max-fps", "7x"],
            &["--max-fps", "0"],
            &["--max-fps", "NaN"],
        ] {
            assert!(parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn only_a_period_above_max_fps_is_too_fast() {
        assert!(fps_fault(750, secs(10), 75.0).is_none());
        assert!(fps_fault(751, secs(10), 75.0).is_some());
    }

    /// Vẽ `per_sec` khung mỗi giây trong khoảng `[from, to)`.
    fn draw_at(app: &mut SoakWindow<'_>, start: Instant, from: u64, to: u64, per_sec: u32) {
        for t in from..to {
            for i in 0..per_sec {
                app.drawn(start + secs(t) + secs(1) / per_sec * i);
            }
        }
    }

    #[test]
    fn a_report_period_that_draws_too_fast_fails() {
        let start = Instant::now();
        let mut out = Summary::default();
        let mut app = configured(start, (90, 10, 10), &mut out);
        app.max_fps = Some(75.0);
        // Dồn một giây 200 khung: trung bình chu kỳ vẫn dưới ngưỡng.
        draw_at(&mut app, start, 0, 9, 60);
        draw_at(&mut app, start, 9, 10, 200);
        app.close_period(start + secs(10));
        assert_eq!(app.out.fault, None);
        draw_at(&mut app, start, 10, 20, 200);
        app.close_period(start + secs(20));
        let fault = out.fault.unwrap_or_default();
        assert!(fault.starts_with("t=20.0s: "), "{fault}");
    }

    #[test]
    fn a_run_shorter_than_one_report_period_still_checks_max_fps() {
        let start = Instant::now();
        let mut out = Summary::default();
        let mut app = configured(start, (20, 60, 10), &mut out);
        app.max_fps = Some(75.0);
        draw_at(&mut app, start, 0, 20, 200);
        app.finish(start + secs(20));
        assert!(out.fault.is_some());
    }

    #[test]
    fn a_tiny_leftover_period_is_not_judged_for_speed() {
        let start = Instant::now();
        let mut out = Summary::default();
        let mut app = configured(start, (21, 10, 10), &mut out);
        app.max_fps = Some(75.0);
        draw_at(&mut app, start, 0, 20, 60);
        app.close_period(start + secs(20));
        draw_at(&mut app, start, 20, 21, 200);
        app.finish(start + secs(21));
        assert_eq!(out.fault, None);
    }

    #[test]
    fn the_heartbeat_counts_silence_only_while_armed() {
        let start = Instant::now();
        let beat = Heartbeat::new(start);
        assert_eq!(beat.silent(start + secs(50)), None);
        beat.beat(start + secs(3));
        assert_eq!(beat.silent(start + secs(10)), Some(secs(7)));
        beat.disarm();
        beat.beat(start + secs(11));
        assert_eq!(beat.silent(start + secs(50)), None);
    }

    #[test]
    fn the_watchdog_fails_a_silent_loop_soon_after_max_stall() {
        let judge = |silent| watchdog_fault(secs(3600), secs(28920), silent, secs(10));
        assert_eq!(judge(None), None);
        // Để thông báo chi tiết của vòng lặp ra trước.
        assert_eq!(judge(Some(secs(15))), None);
        assert!(judge(Some(secs(16))).is_some());
        assert!(watchdog_fault(secs(28920), secs(28920), None, secs(10)).is_some());
    }

    #[test]
    fn the_loop_stops_reporting_alive_once_the_run_is_over() {
        let start = Instant::now();
        let ended: [fn(&mut SoakWindow<'_>) -> bool; 3] = [
            |app| {
                app.out.completed = true;
                false
            },
            |app| {
                app.out.fault = Some("x".to_string());
                false
            },
            |_| true,
        ];
        for end in ended {
            let mut out = Summary::default();
            let mut app = window(start, &mut out);
            app.alive(start + secs(1), false);
            assert_eq!(app.heartbeat.silent(start + secs(3)), Some(secs(2)));
            let closing = end(&mut app);
            app.alive(start + secs(4), closing);
            assert_eq!(app.heartbeat.silent(start + secs(30)), None);
        }
    }
}
