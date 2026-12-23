//! Khối lập phương xoay trong một viewport, có chữ và nút 2D quanh nó.
//!
//! `cargo run --release --example cube`                    cửa sổ; nút hoặc phím cách để dừng/chạy, Esc để thoát
//! `cargo run --example cube -- --png <thư mục>`           ghi dãy PNG, không mở cửa sổ
//! `cargo run --example cube -- --check`                   kiểm ảnh headless, in `CHECK OK` hoặc `FAIL`
//! Thêm `--software` (chỉ `--png`, `--check`) để dùng adapter phần mềm, `--msaa off` để vẽ 1 mẫu mỗi pixel.
//!
//! Giới hạn: đây KHÔNG phải bộ vẽ 3D. Phép chiếu tính ở CPU, mỗi mặt là một `PathPrimitive` tô đặc, không có depth
//! buffer: bỏ mặt quay lưng chỉ đủ cho MỘT khối lồi; nhiều khối phải tự sắp từ xa tới gần, và khối đan vào nhau thì vẽ sai.
//! Mỗi khung dựng path mới nên cache lưới của engine không giúp được gì, và công tessellation của cửa sổ có trần mỗi khung
//! (path vượt trần bị hoãn, đếm ở `Diagnostics::paths_deferred`). Bao nhiêu mặt thì chạm trần: chưa đo.

use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use macon_engine::display_list::{
    DisplayList, PathPrimitive, RectPrimitive, TextPrimitive, ViewportPrimitive,
};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::graphics::msaa::Msaa;
use macon_engine::graphics::path::{FillRule, PathBuilder};
use macon_engine::headless::{self, HeadlessConfig, TimeMode};
use macon_engine::input::{ButtonState, Key, NamedKey, PointerButton};
use macon_engine::offscreen::{Image, OffscreenConfig, OffscreenRenderer};
use macon_engine::platform::{self, App, Context, PlatformEvent, RedrawMode, WindowConfig};
use macon_engine::text::{TextStyle, TextSystem};
use macon_engine::{Diagnostics, Error};

const WINDOW: Size = Size::new(640.0, 400.0);
const BACKGROUND: Color = Color::rgb(0.12, 0.13, 0.16);
const VIEWPORT_BACKGROUND: Color = Color::rgb(0.05, 0.06, 0.09);

/// Điểm hay hướng trong không gian: x sang phải, y lên trên, z về phía người xem.
type Vec3 = [f32; 3];

/// Đỉnh của khối cạnh 2 quanh gốc. Bit 0, 1, 2 của chỉ số chọn dấu của x, y, z.
const VERTICES: [Vec3; 8] = [
    [-1.0, -1.0, -1.0],
    [1.0, -1.0, -1.0],
    [-1.0, 1.0, -1.0],
    [1.0, 1.0, -1.0],
    [-1.0, -1.0, 1.0],
    [1.0, -1.0, 1.0],
    [-1.0, 1.0, 1.0],
    [1.0, 1.0, 1.0],
];

/// Sáu mặt, đỉnh đi ngược chiều kim đồng hồ khi nhìn từ ngoài: +z, -z, +x, -x, +y, -y.
const FACES: [[usize; 4]; 6] = [
    [4, 5, 7, 6],
    [1, 0, 2, 3],
    [5, 1, 3, 7],
    [0, 4, 6, 2],
    [6, 7, 3, 2],
    [0, 1, 5, 4],
];

/// Màu của từng mặt trong `FACES`, trước khi nhân độ sáng.
const COLORS: [Color; 6] = [
    Color::rgb(0.95, 0.45, 0.35),
    Color::rgb(0.95, 0.75, 0.30),
    Color::rgb(0.35, 0.80, 0.55),
    Color::rgb(0.30, 0.75, 0.85),
    Color::rgb(0.45, 0.60, 0.95),
    Color::rgb(0.75, 0.50, 0.90),
];

/// Khoảng cách từ mắt tới tâm khối; mắt nằm trên trục z.
const EYE: f32 = 5.0;
/// Tiêu cự, theo cạnh ngắn của viewport: chọn để khối không chạm mép ở mọi góc.
const FOCAL: f32 = 1.2;
/// Hướng (dài 1) từ khối tới đèn, cố định theo người xem: từ trên, bên trái, phía trước.
const LIGHT: Vec3 = [-0.48, 0.64, 0.6];
/// Độ sáng của mặt không được đèn chiếu tới.
const AMBIENT: f32 = 0.25;
/// Tốc độ xoay quanh trục y và trục x (radian mỗi giây).
const YAW_RATE: f64 = 0.7;
const PITCH_RATE: f64 = 0.43;

fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Pháp tuyến ngoài (dài 1). Khối cạnh 2 quanh gốc nên nó trùng với tâm của mặt.
fn normal(face: [usize; 4]) -> Vec3 {
    let mut sum = [0.0; 3];
    for corner in face {
        for (total, c) in sum.iter_mut().zip(VERTICES[corner]) {
            *total += c / 4.0;
        }
    }
    sum
}

/// Xoay quanh trục y (`yaw`), rồi quanh trục x (`pitch`).
fn rotate([x, y, z]: Vec3, yaw: f32, pitch: f32) -> Vec3 {
    let (sin, cos) = yaw.sin_cos();
    let (x, z) = (x * cos + z * sin, z * cos - x * sin);
    let (sin, cos) = pitch.sin_cos();
    [x, y * cos - z * sin, y * sin + z * cos]
}

/// Chiếu phối cảnh lên viewport cỡ `view` (dp, y xuống dưới). Điểm phải ở trước mắt (`z < EYE`).
fn project([x, y, z]: Vec3, view: Size) -> Point {
    let scale = FOCAL * view.width.min(view.height) / (EYE - z);
    Point::new(view.width / 2.0 + x * scale, view.height / 2.0 - y * scale)
}

/// Độ sáng của mặt có pháp tuyến `normal` (đã xoay): ánh sáng nền cộng một đèn hướng.
fn brightness(normal: Vec3) -> f32 {
    AMBIENT + (1.0 - AMBIENT) * dot(normal, LIGHT).clamp(0.0, 1.0)
}

/// Góc xoay (`yaw`, `pitch`) theo thời gian, không theo số khung: màn hình 60 và 144 Hz xoay cùng tốc độ.
/// Tính bằng `f64` rồi đưa về một vòng để chạy nhiều ngày vẫn mượt.
fn angles(elapsed: Duration) -> (f32, f32) {
    let turn = |rate: f64| (elapsed.as_secs_f64() * rate % std::f64::consts::TAU) as f32;
    (turn(YAW_RATE), turn(PITCH_RATE))
}

/// Một mặt nhìn thấy được, đã chiếu.
struct Face {
    /// Vị trí trong `FACES`.
    index: usize,
    /// Bốn góc trên viewport (dp), cùng thứ tự với `FACES[index]`.
    corners: [Point; 4],
    light: f32,
}

/// Các mặt quay về phía mắt. Mỗi đỉnh chỉ chiếu một lần nên hai mặt kề dùng đúng cùng toạ độ ở cạnh chung.
fn visible_faces(yaw: f32, pitch: f32, view: Size) -> Vec<Face> {
    let corners = VERTICES.map(|v| project(rotate(v, yaw, pitch), view));
    let mut faces = Vec::with_capacity(3);
    for (index, face) in FACES.into_iter().enumerate() {
        let n = rotate(normal(face), yaw, pitch);
        // `n` cũng là tâm mặt. Phải xét hướng từ mặt tới mắt, không chỉ dấu của `n.z`: phép chiếu là phối cảnh.
        let to_eye = [-n[0], -n[1], EYE - n[2]];
        if dot(n, to_eye) > 0.0 {
            faces.push(Face {
                index,
                corners: face.map(|v| corners[v]),
                light: brightness(n),
            });
        }
    }
    faces
}

/// Khoảng cách từ `p` tới đoạn `a`-`b`.
fn segment_distance(p: Point, a: Point, b: Point) -> f32 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let length2 = dx * dx + dy * dy;
    let t = if length2 > 0.0 {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / length2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p.x - a.x - t * dx).hypot(p.y - a.y - t * dy)
}

/// Điểm trên các cạnh chung của hai mặt nhìn thấy, cách đường viền ngoài của khối ít nhất `margin`: ở đó nền không được lọt qua.
fn seam_points(faces: &[Face], margin: f32) -> Vec<Point> {
    const STEPS: u16 = 40;
    let mut outline: Vec<([usize; 2], Point, Point)> = Vec::new();
    let mut shared = Vec::new();
    for face in faces {
        let vertices = FACES[face.index];
        for i in 0..4 {
            let j = (i + 1) % 4;
            let mut key = [vertices[i], vertices[j]];
            key.sort_unstable();
            // Gặp lần hai: cạnh nằm giữa hai mặt, không thuộc đường viền.
            if let Some(at) = outline.iter().position(|(k, ..)| *k == key) {
                shared.push(outline.swap_remove(at));
            } else {
                outline.push((key, face.corners[i], face.corners[j]));
            }
        }
    }
    let mut points = Vec::new();
    for (_, a, b) in shared {
        for step in 1..STEPS {
            let t = f32::from(step) / f32::from(STEPS);
            let p = Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
            if outline
                .iter()
                .all(|&(_, c, d)| segment_distance(p, c, d) >= margin)
            {
                points.push(p);
            }
        }
    }
    points
}

/// Thời gian xoay, dừng và chạy tiếp được. Mọi mốc là khoảng thời gian từ lúc ứng dụng bắt đầu.
struct Spin {
    /// Thời gian xoay đã tích tới lần dừng gần nhất.
    banked: Duration,
    /// Lúc bắt đầu chạy lại; `None` khi đang dừng.
    since: Option<Duration>,
}

impl Spin {
    fn started() -> Self {
        Self {
            banked: Duration::ZERO,
            since: Some(Duration::ZERO),
        }
    }

    fn running(&self) -> bool {
        self.since.is_some()
    }

    fn elapsed(&self, now: Duration) -> Duration {
        self.banked
            + self
                .since
                .map_or(Duration::ZERO, |since| now.saturating_sub(since))
    }

    fn toggle(&mut self, now: Duration) {
        self.banked = self.elapsed(now);
        self.since = if self.running() { None } else { Some(now) };
    }
}

/// Vùng viewport trong cửa sổ cỡ `window`; `None` khi không đủ chỗ (vd. cửa sổ thu nhỏ).
fn viewport_rect(window: Size) -> Option<Rect> {
    const MARGIN: f32 = 20.0;
    const TOP: f32 = 64.0;
    const SMALLEST: f32 = 40.0;
    let size = Size::new(window.width - 2.0 * MARGIN, window.height - TOP - MARGIN);
    (size.width >= SMALLEST && size.height >= SMALLEST)
        .then(|| Rect::new(Point::new(MARGIN, TOP), size))
}

/// Nút dừng/chạy, ở góc trên-phải.
fn button_rect(window: Size) -> Rect {
    Rect::new(
        Point::new(window.width - 120.0, 10.0),
        Size::new(100.0, 32.0),
    )
}

/// Nội dung viewport: mỗi mặt nhìn thấy là một path tô đặc.
fn cube_content(elapsed: Duration, view: Size) -> DisplayList {
    let mut list = DisplayList::new();
    let (yaw, pitch) = angles(elapsed);
    for face in visible_faces(yaw, pitch, view) {
        let [a, b, c, d] = face.corners;
        let mut builder = PathBuilder::new();
        builder.move_to(a).line_to(b).line_to(c).line_to(d).close();
        let base = COLORS[face.index];
        let color = Color::rgb(
            base.r * face.light,
            base.g * face.light,
            base.b * face.light,
        );
        match builder.finish() {
            Ok(path) => list.push_path(PathPrimitive::fill(path, FillRule::NonZero, color)),
            Err(e) => eprintln!("bỏ mặt {}: {e}", face.index),
        }
    }
    list
}

/// Cả cửa sổ: thanh trên với chữ và nút, viewport có khối, viền viewport.
fn scene(window: Size, elapsed: Duration, running: bool, behind_cube: Color) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        Rect::new(Point::new(0.0, 0.0), Size::new(window.width, 52.0)),
        Color::rgb(0.18, 0.20, 0.26),
    ));
    list.push_text(TextPrimitive::new(
        Point::new(20.0, 14.0),
        "Macon · Khối lập phương xoay",
        Color::WHITE,
        TextStyle::new(18.0),
    ));
    let button = button_rect(window);
    list.push_rect(RectPrimitive::new(button, Color::rgb(0.28, 0.42, 0.75)).rounded(8.0));
    list.push_text(TextPrimitive::new(
        Point::new(button.origin.x + 26.0, button.origin.y + 6.0),
        if running { "Dừng" } else { "Chạy" },
        Color::WHITE,
        TextStyle::new(16.0),
    ));
    if let Some(area) = viewport_rect(window) {
        list.push_viewport(ViewportPrimitive::new(
            area,
            behind_cube,
            cube_content(elapsed, area.size),
        ));
        list.push_rect(
            RectPrimitive::new(area, Color::new(0.0, 0.0, 0.0, 0.0))
                .bordered(1.0, Color::rgb(0.45, 0.50, 0.60)),
        );
    }
    list
}

struct CubeWindow {
    start: Instant,
    spin: Spin,
    size: Size,
}

impl CubeWindow {
    /// Đang xoay thì vẽ liên tục; dừng thì chỉ vẽ khi có việc.
    fn apply_mode(&self, ctx: &mut Context) {
        ctx.set_redraw_mode(if self.spin.running() {
            RedrawMode::Continuous
        } else {
            RedrawMode::OnDemand
        });
        ctx.request_redraw();
    }

    fn toggle(&mut self, ctx: &mut Context) {
        self.spin.toggle(self.start.elapsed());
        self.apply_mode(ctx);
    }
}

impl App for CubeWindow {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::CloseRequested
            | PlatformEvent::Key {
                key: Key::Named(NamedKey::Escape),
                ..
            } => ctx.exit(),
            PlatformEvent::Key {
                key: Key::Named(NamedKey::Space),
                state: ButtonState::Pressed,
                repeat: false,
                ..
            } => self.toggle(ctx),
            PlatformEvent::PointerButton {
                button: PointerButton::Primary,
                state: ButtonState::Pressed,
                position,
            } if button_rect(self.size).contains(position) => self.toggle(ctx),
            PlatformEvent::Resized { size, .. } => {
                self.size = size;
                self.apply_mode(ctx);
            }
            PlatformEvent::RedrawRequested => {
                let elapsed = self.spin.elapsed(self.start.elapsed());
                ctx.clear(BACKGROUND);
                ctx.draw(scene(
                    self.size,
                    elapsed,
                    self.spin.running(),
                    VIEWPORT_BACKGROUND,
                ));
            }
            _ => {}
        }
    }
}

/// Mở cửa sổ. Adapter không vẽ được 4 mẫu thì mở lại ở 1 mẫu, trong tiến trình MỚI: `winit` chỉ cho tạo vòng lặp sự
/// kiện một lần mỗi tiến trình, nên gọi `platform::run` lần hai luôn lỗi.
fn open_window(msaa: Msaa) -> Result<(), Error> {
    let app = CubeWindow {
        start: Instant::now(),
        spin: Spin::started(),
        size: WINDOW,
    };
    match platform::run(WindowConfig::new("Macon cube", WINDOW).with_msaa(msaa), app) {
        Err(Error::Unsupported(reason)) if msaa != Msaa::Off => {
            println!(
                "không vẽ được 4 mẫu ({reason}); mở lại với --msaa off, cạnh khối sẽ có răng cưa"
            );
            let status = std::env::current_exe()
                .and_then(|exe| Command::new(exe).args(["--msaa", "off"]).status())
                .map_err(|e| Error::Window(format!("không mở lại được: {e}")))?;
            if status.success() {
                Ok(())
            } else {
                Err(Error::Window(format!("lần mở lại thoát với {status}")))
            }
        }
        other => other,
    }
}

/// Các thời điểm `--check` vẽ qua đường headless: thời điểm đầu lặp lại ở cuối.
const CHECK_TIMES: [Duration; 3] = [
    Duration::from_millis(900),
    Duration::from_millis(2_300),
    Duration::from_millis(900),
];

/// Vẽ lần lượt `CHECK_TIMES`, mỗi hẹn giờ một khung, rồi đọc bộ đếm sau khung cuối.
struct CheckApp<'a> {
    ticks: usize,
    diagnostics: &'a mut Option<Diagnostics>,
}

impl App for CheckApp<'_> {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        const PERIOD: Duration = Duration::from_millis(16);
        match event {
            PlatformEvent::Resized { .. } => {
                // Một hẹn giờ không thể vượt trần số hẹn.
                let _ = ctx.set_timer_after(PERIOD);
            }
            PlatformEvent::Timer(_) => {
                self.ticks += 1;
                if self.ticks > CHECK_TIMES.len() {
                    *self.diagnostics = Some(ctx.resource_stats().diagnostics);
                    ctx.exit();
                } else {
                    ctx.request_redraw();
                    let _ = ctx.set_timer_after(PERIOD);
                }
            }
            PlatformEvent::RedrawRequested => {
                if let Some(&time) = self.ticks.checked_sub(1).and_then(|i| CHECK_TIMES.get(i)) {
                    ctx.clear(BACKGROUND);
                    ctx.draw(scene(WINDOW, time, true, VIEWPORT_BACKGROUND));
                }
            }
            _ => {}
        }
    }
}

fn check_run(msaa: Msaa, software: bool) -> Result<(Vec<Image>, Option<Diagnostics>), Error> {
    let config = HeadlessConfig::new(WINDOW)
        .with_time(TimeMode::Virtual)
        .with_duration(Some(Duration::from_secs(5)))
        .with_prefer_software(software)
        .with_msaa(msaa);
    let (mut images, mut diagnostics) = (Vec::new(), None);
    let app = CheckApp {
        ticks: 0,
        diagnostics: &mut diagnostics,
    };
    headless::run(config, app, |image| images.push(image.clone()))?;
    Ok((images, diagnostics))
}

/// Báo lỗi kiểm tra và thoát với mã 1 (không phải lỗi `Error` của engine).
fn fail(message: &str) -> ! {
    eprintln!("FAIL: {message}");
    std::process::exit(1)
}

/// Kiểm ảnh: khối có xoay, vẽ lại giống từng byte, không gì bị bỏ hay hoãn, không có khe giữa hai mặt kề.
fn check(msaa: Msaa, software: bool) -> Result<(), Error> {
    let (first, diagnostics) = check_run(msaa, software)?;
    let (second, _) = check_run(msaa, software)?;
    let [a, b, again] = first.as_slice() else {
        fail(&format!("kỳ vọng 3 khung, được {}", first.len()));
    };
    if a == b {
        fail("hai thời điểm cho cùng một ảnh");
    }
    if a != again || first != second {
        fail("vẽ lại cùng thời điểm cho ảnh khác");
    }
    if diagnostics != Some(Diagnostics::default()) {
        fail(&format!("có phần bị bỏ, hoãn hay hạ mức: {diagnostics:?}"));
    }

    // Khe hở: vẽ cùng khối trên nền đen và nền trắng. Pixel trên cạnh chung của hai mặt phải giống nhau; khác là nền lọt qua.
    let Some(area) = viewport_rect(WINDOW) else {
        fail("cửa sổ mẫu không có chỗ cho viewport");
    };
    let mut renderer = OffscreenRenderer::new(
        OffscreenConfig::new()
            .with_prefer_software(software)
            .with_msaa(msaa),
    )?;
    let mut text = TextSystem::new()?;
    let mut pixels = 0;
    for step in 0..24 {
        let time = Duration::from_millis(370) * step;
        let mut render = |color| {
            let list = scene(WINDOW, time, true, color);
            renderer.render(&list, WINDOW, 1.0, BACKGROUND, Some(&mut text))
        };
        let (black, white) = (render(Color::BLACK)?, render(Color::WHITE)?);
        let at = |p: Point| ((area.origin.x + p.x) as u32, (area.origin.y + p.y) as u32);
        let (x, y) = at(Point::new(4.0, 4.0));
        if black.pixel(x, y) == white.pixel(x, y) {
            fail("đổi màu nền không đổi ảnh: phép kiểm khe hở không có tác dụng");
        }
        let (yaw, pitch) = angles(time);
        for p in seam_points(&visible_faces(yaw, pitch, area.size), 2.0) {
            let (x, y) = at(p);
            if black.pixel(x, y) != white.pixel(x, y) {
                fail(&format!("khe hở ở pixel ({x}, {y}), thời điểm {time:?}"));
            }
            pixels += 1;
        }
    }
    if pixels == 0 {
        fail("không có điểm nào trên cạnh chung để kiểm");
    }
    println!(
        "CHECK OK: {} khung headless, {pixels} điểm trên cạnh chung không lọt nền ({msaa:?}, {})",
        first.len() + second.len(),
        renderer.adapter_name()
    );
    Ok(())
}

/// Ghi dãy ảnh cách nhau 0,5 giây vào thư mục `dir`.
fn write_pngs(dir: &Path, msaa: Msaa, software: bool) -> Result<(), Error> {
    const COUNT: u32 = 12;
    std::fs::create_dir_all(dir).map_err(|e| Error::Image(e.to_string()))?;
    let mut renderer = OffscreenRenderer::new(
        OffscreenConfig::new()
            .with_prefer_software(software)
            .with_msaa(msaa),
    )?;
    let mut text = TextSystem::new()?;
    for i in 0..COUNT {
        let list = scene(
            WINDOW,
            Duration::from_millis(500) * i,
            true,
            VIEWPORT_BACKGROUND,
        );
        renderer
            .render(&list, WINDOW, 1.0, BACKGROUND, Some(&mut text))?
            .write_png(dir.join(format!("cube_{i:02}.png")))?;
    }
    println!(
        "đã ghi {COUNT} PNG vào {} (adapter: {})",
        dir.display(),
        renderer.adapter_name()
    );
    Ok(())
}

fn usage(problem: &str) -> ! {
    eprintln!(
        "{problem}\ncách dùng: cube [--png <thư mục> | --check] [--software] [--msaa auto|off]"
    );
    std::process::exit(2)
}

fn main() -> Result<(), Error> {
    let (mut png, mut run_check, mut software, mut msaa) = (None, false, false, Msaa::Auto);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--png" => match args.next() {
                Some(dir) => png = Some(dir),
                None => usage("--png cần một thư mục"),
            },
            "--check" => run_check = true,
            "--software" => software = true,
            "--msaa" => match args.next().as_deref() {
                Some("auto") => msaa = Msaa::Auto,
                Some("off") => msaa = Msaa::Off,
                _ => usage("--msaa nhận auto hoặc off"),
            },
            other => usage(&format!("đối số lạ: {other}")),
        }
    }
    let result = match png {
        Some(dir) => write_pngs(Path::new(&dir), msaa, software),
        None if run_check => check(msaa, software),
        None => open_window(msaa),
    };
    match result {
        Err(Error::NoAdapter(reason)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
            println!("SKIPPED: no GPU adapter ({reason})");
            Ok(())
        }
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: Size = Size::new(600.0, 316.0);
    const EPS: f32 = 1e-5;

    /// Lưới góc quét: mỗi 5 độ trên cả hai trục, gồm các góc nhìn thẳng mặt và nhìn thẳng cạnh.
    fn sweep() -> impl Iterator<Item = (f32, f32)> {
        (0..72_u16).flat_map(|yaw| {
            (0..72_u16).map(move |pitch| {
                (
                    f32::from(yaw * 5).to_radians(),
                    f32::from(pitch * 5).to_radians(),
                )
            })
        })
    }

    fn close(a: Vec3, b: Vec3) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < EPS)
    }

    /// Diện tích có dấu trên màn hình (y xuống dưới): âm khi mặt quay về người xem.
    fn signed_area(corners: [Point; 4]) -> f32 {
        (0..4)
            .map(|i| {
                let (a, b) = (corners[i], corners[(i + 1) % 4]);
                (a.x * b.y - b.x * a.y) / 2.0
            })
            .sum()
    }

    #[test]
    fn face_normals_are_the_six_outward_axes() {
        let mut axes: Vec<[i32; 3]> = FACES
            .iter()
            .map(|&face| {
                let n = normal(face);
                for &corner in &face {
                    assert!((dot(n, VERTICES[corner]) - 1.0).abs() < EPS, "{face:?}");
                }
                n.map(|c| c.round() as i32)
            })
            .collect();
        axes.sort_unstable();
        let expected = [
            [-1, 0, 0],
            [0, -1, 0],
            [0, 0, -1],
            [0, 0, 1],
            [0, 1, 0],
            [1, 0, 0],
        ];
        assert_eq!(axes, expected);
    }

    #[test]
    fn yaw_turns_about_y_then_pitch_about_x() {
        let quarter = std::f32::consts::FRAC_PI_2;
        assert!(close(
            rotate([0.0, 0.0, 1.0], quarter, 0.0),
            [1.0, 0.0, 0.0]
        ));
        assert!(close(
            rotate([0.0, 1.0, 0.0], quarter, 0.0),
            [0.0, 1.0, 0.0]
        ));
        assert!(close(
            rotate([0.0, 1.0, 0.0], 0.0, quarter),
            [0.0, 0.0, 1.0]
        ));
        // Yaw đưa +z sang +x, trục mà pitch không đụng tới; làm ngược thứ tự thì ra -y.
        assert!(close(
            rotate([0.0, 0.0, 1.0], quarter, quarter),
            [1.0, 0.0, 0.0]
        ));
    }

    #[test]
    fn projection_centers_flips_y_and_enlarges_near_points() {
        let center = project([0.0; 3], VIEW);
        assert_eq!(center, Point::new(300.0, 158.0));
        let up = project([0.0, 1.0, 0.0], VIEW);
        assert!(up.y < center.y && (up.x - center.x).abs() < EPS);
        let near = project([1.0, 0.0, 1.0], VIEW).x - center.x;
        let far = project([1.0, 0.0, -1.0], VIEW).x - center.x;
        assert!(near > far && far > 0.0, "gần {near}, xa {far}");
    }

    #[test]
    fn one_to_three_faces_show_at_every_angle() {
        for (yaw, pitch) in sweep() {
            let count = visible_faces(yaw, pitch, VIEW).len();
            assert!((1..=3).contains(&count), "{count} mặt ở {yaw}, {pitch}");
        }
    }

    #[test]
    fn every_corner_is_finite_and_inside_the_view() {
        for (yaw, pitch) in sweep() {
            let faces = visible_faces(yaw, pitch, VIEW);
            assert!(!faces.is_empty());
            for p in faces.iter().flat_map(|f| f.corners) {
                assert!(p.x.is_finite() && p.y.is_finite());
                assert!(
                    (0.0..=VIEW.width).contains(&p.x) && (0.0..=VIEW.height).contains(&p.y),
                    "{p:?} ở {yaw}, {pitch}"
                );
            }
        }
    }

    #[test]
    fn culling_agrees_with_the_winding_on_screen() {
        let mut compared = 0;
        for (yaw, pitch) in sweep() {
            let shown: Vec<usize> = visible_faces(yaw, pitch, VIEW)
                .iter()
                .map(|f| f.index)
                .collect();
            for (i, face) in FACES.iter().enumerate() {
                let area =
                    signed_area(face.map(|v| project(rotate(VERTICES[v], yaw, pitch), VIEW)));
                // Mặt gần như nằm nghiêng hẳn: dấu của diện tích chỉ còn là sai số làm tròn.
                if area.abs() > 0.1 {
                    assert_eq!(shown.contains(&i), area < 0.0, "mặt {i} ở {yaw}, {pitch}");
                    compared += 1;
                }
            }
        }
        assert!(compared > 0);
    }

    #[test]
    fn neighbouring_faces_share_identical_corners() {
        let mut shared = 0;
        for (yaw, pitch) in sweep() {
            let mut seen: [Option<Point>; 8] = [None; 8];
            for face in visible_faces(yaw, pitch, VIEW) {
                for (vertex, p) in FACES[face.index].into_iter().zip(face.corners) {
                    if let Some(first) = seen[vertex] {
                        assert_eq!(
                            (first.x.to_bits(), first.y.to_bits()),
                            (p.x.to_bits(), p.y.to_bits())
                        );
                        shared += 1;
                    }
                    seen[vertex] = Some(p);
                }
            }
        }
        assert!(shared > 0);
    }

    #[test]
    fn light_falls_off_with_the_angle_and_never_reaches_black() {
        let toward = brightness(LIGHT);
        let away = brightness(LIGHT.map(|c| -c));
        let side = brightness([0.0, 0.0, 1.0]);
        assert!((toward - 1.0).abs() < 1e-3, "{toward}");
        assert!((away - AMBIENT).abs() < EPS, "{away}");
        assert!(away < side && side < toward);
    }

    #[test]
    fn a_face_is_lit_by_its_rotated_normal() {
        // Xoay nửa vòng: mặt sau quay ra trước và phải sáng như mặt trước lúc chưa xoay.
        let front = &visible_faces(0.0, 0.0, VIEW)[0];
        let back = &visible_faces(std::f32::consts::PI, 0.0, VIEW)[0];
        assert_ne!(front.index, back.index);
        assert!((front.light - back.light).abs() < 1e-4);
        assert!((front.light - brightness([0.0, 0.0, 1.0])).abs() < EPS);
    }

    #[test]
    fn angles_follow_time_and_stay_bounded() {
        let (y1, p1) = angles(Duration::from_secs(1));
        let (y2, p2) = angles(Duration::from_secs(2));
        assert!(y1 > 0.0 && p1 > 0.0);
        assert!((y2 - 2.0 * y1).abs() < EPS && (p2 - 2.0 * p1).abs() < EPS);
        // Sau 30 ngày góc vẫn trong một vòng, và 1/144 giây vẫn làm góc đổi.
        let late = Duration::from_secs(30 * 86_400);
        let (a, b) = (angles(late), angles(late + Duration::from_secs(1) / 144));
        assert!((0.0..std::f32::consts::TAU + EPS).contains(&a.0));
        assert_ne!(a, b);
    }

    #[test]
    fn pausing_freezes_the_angle_and_resuming_continues_from_it() {
        let secs = Duration::from_secs;
        let mut spin = Spin::started();
        assert!(spin.running());
        assert_eq!(spin.elapsed(secs(3)), secs(3));
        spin.toggle(secs(3));
        assert!(!spin.running());
        assert_eq!(spin.elapsed(secs(10)), secs(3));
        spin.toggle(secs(10));
        assert!(spin.running());
        assert_eq!(spin.elapsed(secs(12)), secs(5));
    }

    #[test]
    fn seam_points_lie_on_shared_edges_away_from_the_outline() {
        // Nhìn thẳng một mặt: không có cạnh chung nào.
        assert!(seam_points(&visible_faces(0.0, 0.0, VIEW), 2.0).is_empty());
        let faces = visible_faces(0.6, 0.5, VIEW);
        assert_eq!(faces.len(), 3);
        let points = seam_points(&faces, 2.0);
        assert!(points.len() >= 15, "{}", points.len());
        // Lùi vào `margin` thì mọi điểm lân cận 1 px vẫn nằm trong một mặt nào đó.
        for p in points {
            for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                let q = Point::new(p.x + dx, p.y + dy);
                let inside = faces.iter().any(|f| {
                    (0..4).all(|i| {
                        let (a, b) = (f.corners[i], f.corners[(i + 1) % 4]);
                        (b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x) <= 0.1
                    })
                });
                assert!(inside, "{q:?} nằm ngoài khối");
            }
        }
    }

    #[test]
    fn viewport_follows_the_window_and_vanishes_when_there_is_no_room() {
        assert_eq!(
            viewport_rect(Size::new(640.0, 400.0)),
            Some(Rect::new(Point::new(20.0, 64.0), Size::new(600.0, 316.0)))
        );
        assert_eq!(viewport_rect(Size::new(0.0, 0.0)), None);
        assert_eq!(viewport_rect(Size::new(640.0, 80.0)), None);
    }
}
