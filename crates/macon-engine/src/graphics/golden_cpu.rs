//! Ảnh tham chiếu sinh bằng CPU cho gradient và path (chỉ test). Tất định, không cần GPU, chạy ở mọi
//! job CI. Ảnh nằm trong `tests/golden/cpu/` và là đích so sánh (dung sai 3/255 mỗi kênh, như golden
//! hiện có) cho bộ vẽ GPU. Ảnh gradient đã là đích của bộ vẽ GPU (`tests/offscreen/paint.rs` dựng lại
//! tám ô bằng `RectPrimitive::with_paint`); ảnh path chờ phần GPU của E5.4. Test này khoá bộ nội suy
//! gradient và bộ tessellation path khỏi thay đổi ngoài ý muốn (dung sai CPU với CPU là 1/255 cho khác
//! biệt `powf` giữa nền tảng).
//!
//! # Sinh lại
//! `MACON_UPDATE_GOLDEN=1 cargo test -p macon-engine --lib golden_cpu`
//! rồi xem ảnh đổi và commit. Chỉ sinh lại khi chủ ý đổi hành vi.
//!
//! # Cách tạo ảnh
//! Gradient: mỗi pixel lấy mẫu tại tâm (`(x + 0.5) / scale` dp), ra Linear RGB premultiplied, hợp
//! lên nền trong Linear RGB (`src + nền * (1 - alpha)`) rồi mã hoá sRGB 8 bit. Path: lưới tam giác
//! của tessellation ở pixel vật lý, độ phủ mỗi pixel = tỉ lệ 4x4 mẫu con nằm trong ít nhất một tam
//! giác (hợp, nên tam giác chồng nhau ở chỗ nối nét không đếm hai lần), hợp lên nền như trên.
//! Đây là tham chiếu để so chứ không phải bộ vẽ: cạnh mượt theo 17 mức độ phủ.
//!
//! # Cạnh ở 4 mẫu (WP-MSAA b8, `changes/WP-MSAA.md` 6.3)
//! Tham chiếu của rasterizer 4 mẫu cho nửa mặt phẳng và tam giác: mỗi pixel đếm số mẫu nằm trong hình ở bốn vị trí chuẩn
//! [`STANDARD_POSITIONS`] (đơn vị 1/[`SAMPLE_UNIT`] pixel), lấy trung bình TUYẾN TÍNH rồi mã hoá như đích ([`Encoding`]):
//! sRGB hay `Unorm`. Dung sai [`LEVEL_TOLERANCE`] (1/255). Đỉnh ở lưới 1/16 pixel và toạ độ nguyên theo đơn vị đó, nên
//! phép xét trong/ngoài là số học nguyên chính xác; mẫu nằm đúng trên một cạnh (hoà, luật đỉnh-trái của GPU quyết) trả
//! `None` để bên gọi bỏ ca đó, không đoán. Bảng vị trí và mức resolve dùng chung với phép dò adapter
//! (`gpu/msaa_probe_tests.rs`); `tests/common/scissor_probe.rs` giữ hằng riêng vì không gọi mã engine, và test
//! `probe_constants_match_the_cpu_reference` ở đó đối chiếu hai bên. WP-PATH dùng lại phần này cho mép path.

use std::path::PathBuf;

use crate::geometry::{Color, Point};
use crate::graphics::gradient::{GradientStop, LinearGradient, Paint, RadialGradient, Spread};
use crate::graphics::path::{
    FillRule, LineCap, LineJoin, Mesh, Path, PathBuilder, PathStyle, StrokeStyle,
};

pub(crate) const SCALES: [(f32, &str); 4] =
    [(1.0, "1x"), (1.25, "1_25x"), (1.5, "1_5x"), (2.0, "2x")];
pub(crate) const BACKGROUND: Color = Color::rgb(0.1, 0.1, 0.1);
/// Dung sai so ảnh CPU với ảnh đã lưu (khác biệt `powf` giữa nền tảng).
const CPU_TOLERANCE: u8 = 1;

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb8(l: f32) -> u8 {
    let l = l.clamp(0.0, 1.0);
    let s = if l <= 0.003_130_8 {
        l * 12.92
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round() as u8
}

fn linear(color: Color) -> [f32; 3] {
    [
        srgb_to_linear(color.r),
        srgb_to_linear(color.g),
        srgb_to_linear(color.b),
    ]
}

/// `src` (Linear RGB premultiplied + alpha) trên `background` -> sRGB 8 bit RGBA đặc.
pub(crate) fn composite(src: [f32; 4], background: Color) -> [u8; 4] {
    let bg = linear(background);
    let rgb = [0, 1, 2].map(|i| linear_to_srgb8(src[i] + bg[i] * (1.0 - src[3])));
    [rgb[0], rgb[1], rgb[2], 255]
}

fn golden_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden")
        .join("cpu")
}

fn read_png(path: &std::path::Path) -> (u32, u32, Vec<u8>) {
    let file = std::fs::File::open(path).unwrap_or_else(|e| {
        panic!(
            "missing CPU golden {} ({e}); generate with MACON_UPDATE_GOLDEN=1",
            path.display()
        )
    });
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .expect("png header");
    let mut data = vec![0; reader.output_buffer_size().expect("png size")];
    let info = reader.next_frame(&mut data).expect("png data");
    assert_eq!(
        info.color_type,
        png::ColorType::Rgba,
        "golden must be RGBA8"
    );
    data.truncate(info.buffer_size());
    (info.width, info.height, data)
}

/// Ảnh golden `name` đã lưu, giải mã: `(rộng, cao, RGBA8)`. Cho test cần so chặt hơn [`check`] (vd. golden lớp so
/// từng byte, dung sai 0).
pub(crate) fn stored(name: &str) -> (u32, u32, Vec<u8>) {
    read_png(&golden_dir().join(name))
}

/// Ghi ảnh RGBA8 ra `path`, tạo thư mục nếu thiếu.
pub(crate) fn write_png(path: &std::path::Path, width: u32, height: u32, rgba: &[u8]) {
    // Ảnh màu phẳng nhỏ hơn hẳn khi không lọc, ảnh gradient thì ngược lại: giữ bản nhỏ hơn. Pixel như nhau.
    let encode = |filter| {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::High);
        encoder.set_filter(filter);
        encoder
            .write_header()
            .expect("png header")
            .write_image_data(rgba)
            .expect("png data");
        out
    };
    let (plain, adaptive) = (encode(png::Filter::NoFilter), encode(png::Filter::Adaptive));
    let smaller = if plain.len() <= adaptive.len() {
        plain
    } else {
        adaptive
    };
    std::fs::create_dir_all(path.parent().expect("parent")).expect("create golden dir");
    std::fs::write(path, smaller).expect("create golden");
}

/// Cho phép tối đa `outlier_permille` phần nghìn pixel lệch quá `CPU_TOLERANCE` (nhưng không quá
/// `OUTLIER_LIMIT`): với path, một mẫu con sát cạnh tam giác có thể đổi bên giữa các nền tảng
/// (`sin`/`cos` của libm khác nhau ở bit cuối) và làm lệch một pixel cạnh vài mức độ phủ. Gradient
/// không có ngoại lệ (0).
const OUTLIER_LIMIT: u8 = 64;

/// So `rgba` (`width` x `height`) với golden `name`, hoặc ghi lại khi `MACON_UPDATE_GOLDEN` có đặt.
pub(crate) fn check(name: &str, width: u32, height: u32, rgba: &[u8], outlier_permille: usize) {
    let path = golden_dir().join(name);
    if std::env::var_os("MACON_UPDATE_GOLDEN").is_some() {
        write_png(&path, width, height, rgba);
        eprintln!("UPDATED {}", path.display());
        return;
    }
    let (w, h, golden) = read_png(&path);
    assert_eq!((w, h), (width, height), "{name}: size differs");
    let mut outliers = 0;
    let mut worst = 0;
    for (a, b) in rgba.chunks(4).zip(golden.chunks(4)) {
        let diff = a
            .iter()
            .zip(b)
            .map(|(x, y)| x.abs_diff(*y))
            .max()
            .unwrap_or(0);
        worst = worst.max(diff);
        outliers += usize::from(diff > CPU_TOLERANCE);
    }
    let allowed = (width * height) as usize * outlier_permille / 1000;
    assert!(
        outliers <= allowed && (outliers == 0 || worst <= OUTLIER_LIMIT),
        "{name}: {outliers} pixels differ by more than {CPU_TOLERANCE} (allowed {allowed}), worst {worst}"
    );
}

fn pt(x: f32, y: f32) -> Point {
    Point::new(x, y)
}

fn stop(offset: f32, color: Color) -> GradientStop {
    GradientStop::new(offset, color)
}

// ---------------------------------------------------------------- gradient

const CELL_W: f32 = 40.0;
const CELL_H: f32 = 24.0;
const GRADIENT_COLS: usize = 4;
const GRADIENT_ROWS: usize = 2;

/// Tám ô gradient (toạ độ cục bộ của ô, dp), theo thứ tự hàng.
fn gradient_cells() -> Vec<Paint> {
    let red = Color::rgb(1.0, 0.0, 0.0);
    let green = Color::rgb(0.0, 1.0, 0.0);
    let blue = Color::rgb(0.0, 0.0, 1.0);
    let transparent_red = Color::new(1.0, 0.0, 0.0, 0.0);
    let linear = |from: Point, to: Point, stops: Vec<GradientStop>, spread| {
        Paint::Linear(LinearGradient::new(from, to, stops, spread).expect("linear gradient"))
    };
    let radial = |center: Point, radius: f32, stops: Vec<GradientStop>, spread| {
        Paint::Radial(RadialGradient::new(center, radius, stops, spread).expect("radial gradient"))
    };
    vec![
        // 0: Clamp, hai đầu mút giữ màu.
        linear(
            pt(8.0, 0.0),
            pt(32.0, 0.0),
            vec![stop(0.0, red), stop(1.0, blue)],
            Spread::Clamp,
        ),
        // 1: đỏ trong suốt -> xanh đặc, không viền xám/đỏ nhờ premultiplied.
        linear(
            pt(4.0, 0.0),
            pt(36.0, 0.0),
            vec![stop(0.0, transparent_red), stop(1.0, blue)],
            Spread::Clamp,
        ),
        // 2: ba vùng với hai chuyển cứng.
        linear(
            pt(0.0, 0.0),
            pt(40.0, 0.0),
            vec![
                stop(0.0, red),
                stop(0.4, red),
                stop(0.4, green),
                stop(0.7, green),
                stop(0.7, blue),
                stop(1.0, blue),
            ],
            Spread::Clamp,
        ),
        // 3: đường chéo, Repeat (ba chu kỳ).
        linear(
            pt(0.0, 0.0),
            pt(14.0, 8.0),
            vec![stop(0.0, Color::BLACK), stop(1.0, Color::WHITE)],
            Spread::Repeat,
        ),
        // 4: Reflect.
        linear(
            pt(10.0, 0.0),
            pt(20.0, 0.0),
            vec![
                stop(0.0, Color::rgb(1.0, 1.0, 0.0)),
                stop(1.0, Color::rgb(1.0, 0.0, 1.0)),
            ],
            Spread::Reflect,
        ),
        // 5: xuyên tâm Clamp.
        radial(
            pt(20.0, 12.0),
            14.0,
            vec![stop(0.0, Color::WHITE), stop(1.0, Color::BLACK)],
            Spread::Clamp,
        ),
        // 6: xuyên tâm Repeat.
        radial(
            pt(20.0, 12.0),
            6.0,
            vec![stop(0.0, red), stop(1.0, Color::rgb(1.0, 1.0, 0.0))],
            Spread::Repeat,
        ),
        // 7: xuyên tâm Reflect, ba stop có alpha giảm dần.
        radial(
            pt(20.0, 12.0),
            8.0,
            vec![
                stop(0.0, blue),
                stop(0.5, Color::new(0.0, 1.0, 1.0, 0.5)),
                stop(1.0, Color::new(0.0, 1.0, 1.0, 0.0)),
            ],
            Spread::Reflect,
        ),
    ]
}

fn sample_paint(paint: &Paint, local: Point) -> [f32; 4] {
    match paint {
        Paint::Linear(g) => g.sample(local),
        Paint::Radial(g) => g.sample(local),
        Paint::Solid(c) => {
            let l = linear(*c);
            [l[0] * c.a, l[1] * c.a, l[2] * c.a, c.a]
        }
    }
}

fn render_gradients(scale: f32) -> (u32, u32, Vec<u8>) {
    let width = (CELL_W * GRADIENT_COLS as f32 * scale).ceil() as u32;
    let height = (CELL_H * GRADIENT_ROWS as f32 * scale).ceil() as u32;
    let cells = gradient_cells();
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let dp = pt((x as f32 + 0.5) / scale, (y as f32 + 0.5) / scale);
            let col = ((dp.x / CELL_W) as usize).min(GRADIENT_COLS - 1);
            let row = ((dp.y / CELL_H) as usize).min(GRADIENT_ROWS - 1);
            let local = pt(dp.x - col as f32 * CELL_W, dp.y - row as f32 * CELL_H);
            let src = sample_paint(&cells[row * GRADIENT_COLS + col], local);
            rgba.extend_from_slice(&composite(src, BACKGROUND));
        }
    }
    (width, height, rgba)
}

#[test]
fn gradients_match_cpu_golden_at_every_dpi() {
    for (scale, name) in SCALES {
        let (w, h, rgba) = render_gradients(scale);
        check(&format!("gradient_{name}.png"), w, h, &rgba, 0);
    }
}

#[test]
fn gradient_golden_spot_checks_do_not_depend_on_the_stored_files() {
    // Kiểm vài điểm theo công thức để golden không "khoá" một kết quả sai.
    let (w, _h, rgba) = render_gradients(1.0);
    let px = |x: u32, y: u32| {
        let i = ((y * w + x) * 4) as usize;
        [rgba[i], rgba[i + 1], rgba[i + 2]]
    };
    // Ô 0: trước điểm đầu (x < 8) là đỏ thuần, sau điểm cuối (x > 32) là xanh thuần.
    assert_eq!(px(2, 5), [255, 0, 0]);
    assert_eq!(px(38, 5), [0, 0, 255]);
    // Ô 2 (cột 2 bắt đầu ở x = 80): vùng xanh lục ở offset 0,4..0,7 = x 96..108.
    assert_eq!(px(80 + 20, 5), [0, 255, 0]);
    assert_eq!(px(80 + 5, 5), [255, 0, 0]);
    assert_eq!(px(80 + 35, 5), [0, 0, 255]);
}

// -------------------------------------------------------------------- path

/// Cạnh một ô path (dp).
pub(crate) const PATH_CELL: f32 = 40.0;
/// Số cột ô path.
pub(crate) const PATH_COLS: usize = 3;
/// Số hàng ô path.
pub(crate) const PATH_ROWS: usize = 2;
/// Mực của mọi ô path.
pub(crate) const PATH_INK: Color = Color::rgb(0.95, 0.55, 0.1);
const SUBSAMPLES: u32 = 4;

fn star(origin: Point) -> Path {
    // Ngũ giác sao: nối mỗi đỉnh thứ hai; vùng giữa quấn 2 lần (NonZero tô, EvenOdd để lỗ).
    let vertex = |i: usize| {
        let angle = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / 5.0;
        pt(
            origin.x + 20.0 + 16.0 * angle.cos(),
            origin.y + 20.0 + 16.0 * angle.sin(),
        )
    };
    let mut b = PathBuilder::new();
    b.move_to(vertex(0));
    for step in 1..5 {
        b.line_to(vertex(step * 2 % 5));
    }
    b.close();
    b.finish().expect("star")
}

fn blob(origin: Point) -> Path {
    let p = |x: f32, y: f32| pt(origin.x + x, origin.y + y);
    let mut b = PathBuilder::new();
    b.move_to(p(6.0, 20.0))
        .cubic_to(p(6.0, 2.0), p(34.0, 2.0), p(34.0, 20.0))
        .quad_to(p(34.0, 38.0), p(20.0, 34.0))
        .quad_to(p(6.0, 38.0), p(6.0, 20.0))
        .close();
    b.finish().expect("blob")
}

fn zigzag(origin: Point) -> Path {
    let p = |x: f32, y: f32| pt(origin.x + x, origin.y + y);
    let mut b = PathBuilder::new();
    b.move_to(p(5.0, 30.0))
        .line_to(p(15.0, 8.0))
        .line_to(p(22.0, 30.0))
        .line_to(p(26.0, 10.0))
        .line_to(p(35.0, 12.0));
    b.finish().expect("zigzag")
}

fn thin_curve(origin: Point) -> Path {
    let p = |x: f32, y: f32| pt(origin.x + x, origin.y + y);
    let mut b = PathBuilder::new();
    b.move_to(p(4.0, 34.0))
        .quad_to(p(20.0, -10.0), p(36.0, 34.0));
    b.finish().expect("thin curve")
}

/// Sáu ô path dưới dạng path (dp) và kiểu: sao NonZero, sao EvenOdd, cong Bézier, zigzag miter/butt, zigzag
/// round/round, nét mảnh 0,5 dp đầu vuông. Mỗi path đã đặt sẵn ở góc ô của nó (không cần `offset`). Bộ vẽ GPU dựng
/// lại cùng các ô bằng `PathPrimitive` từ đây.
pub(crate) fn path_shapes() -> Vec<(Path, PathStyle)> {
    let origin = |index: usize| {
        pt(
            (index % PATH_COLS) as f32 * PATH_CELL,
            (index / PATH_COLS) as f32 * PATH_CELL,
        )
    };
    let wide = StrokeStyle::new(4.0).expect("style");
    vec![
        (star(origin(0)), PathStyle::Fill(FillRule::NonZero)),
        (star(origin(1)), PathStyle::Fill(FillRule::EvenOdd)),
        (blob(origin(2)), PathStyle::Fill(FillRule::NonZero)),
        (zigzag(origin(3)), PathStyle::Stroke(wide)),
        (
            zigzag(origin(4)),
            PathStyle::Stroke(wide.with_join(LineJoin::Round).with_cap(LineCap::Round)),
        ),
        (
            thin_curve(origin(5)),
            PathStyle::Stroke(
                StrokeStyle::new(0.5)
                    .expect("style")
                    .with_cap(LineCap::Square),
            ),
        ),
    ]
}

/// Lưới của sáu ô [`path_shapes`] ở pixel vật lý (tolerance 0,05 px).
pub(crate) fn path_meshes(scale: f32) -> Vec<Mesh> {
    let tolerance = 0.05;
    path_shapes()
        .into_iter()
        .map(|(path, style)| {
            match style {
                PathStyle::Fill(rule) => path.fill_mesh(rule, scale, tolerance),
                PathStyle::Stroke(stroke) => path.stroke_mesh(&stroke, scale, tolerance),
            }
            .expect("mesh")
        })
        .collect()
}

/// Độ phủ mỗi pixel của hợp các tam giác trong `meshes` (một lưới = một lớp màu).
pub(crate) fn coverage(mesh: &Mesh, width: u32, height: u32) -> Vec<f32> {
    let n = SUBSAMPLES;
    let (sw, sh) = (width * n, height * n);
    let mut hit = vec![false; (sw * sh) as usize];
    for t in mesh.indices.chunks(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.positions[i as usize]);
        let edge = |p: [f32; 2], q: [f32; 2], x: f32, y: f32| {
            (q[0] - p[0]) * (y - p[1]) - (q[1] - p[1]) * (x - p[0])
        };
        let min_x = a[0].min(b[0]).min(c[0]);
        let max_x = a[0].max(b[0]).max(c[0]);
        let min_y = a[1].min(b[1]).min(c[1]);
        let max_y = a[1].max(b[1]).max(c[1]);
        let to_sub = |v: f32, limit: u32| ((v * n as f32).floor().max(0.0) as u32).min(limit);
        for sy in to_sub(min_y, sh - 1)..=to_sub(max_y, sh - 1) {
            for sx in to_sub(min_x, sw - 1)..=to_sub(max_x, sw - 1) {
                let (x, y) = ((sx as f32 + 0.5) / n as f32, (sy as f32 + 0.5) / n as f32);
                let (e0, e1, e2) = (edge(a, b, x, y), edge(b, c, x, y), edge(c, a, x, y));
                let inside =
                    (e0 >= 0.0 && e1 >= 0.0 && e2 >= 0.0) || (e0 <= 0.0 && e1 <= 0.0 && e2 <= 0.0);
                if inside {
                    hit[(sy * sw + sx) as usize] = true;
                }
            }
        }
    }
    let mut out = vec![0.0; (width * height) as usize];
    for y in 0..height {
        for x in 0..width {
            let mut count = 0;
            for j in 0..n {
                for i in 0..n {
                    count += u32::from(hit[((y * n + j) * sw + x * n + i) as usize]);
                }
            }
            out[(y * width + x) as usize] = count as f32 / (n * n) as f32;
        }
    }
    out
}

/// Cỡ ảnh path (pixel) ở `scale`.
pub(crate) fn path_image_size(scale: f32) -> (u32, u32) {
    (
        (PATH_CELL * PATH_COLS as f32 * scale).ceil() as u32,
        (PATH_CELL * PATH_ROWS as f32 * scale).ceil() as u32,
    )
}

/// Ảnh path 16 điểm con (golden `path_*`) ở `scale`: `(rộng, cao, RGBA)`.
pub(crate) fn render_paths(scale: f32) -> (u32, u32, Vec<u8>) {
    let (width, height) = path_image_size(scale);
    let ink_linear = linear(PATH_INK);
    let mut covered = vec![0.0_f32; (width * height) as usize];
    for mesh in path_meshes(scale) {
        for (total, c) in covered.iter_mut().zip(coverage(&mesh, width, height)) {
            // Các ô không chồng nhau; cộng rồi kẹp phòng sai số làm tròn.
            *total = (*total + c).min(1.0);
        }
    }
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for c in covered {
        let src = [ink_linear[0] * c, ink_linear[1] * c, ink_linear[2] * c, c];
        rgba.extend_from_slice(&composite(src, BACKGROUND));
    }
    (width, height, rgba)
}

#[test]
fn paths_match_cpu_golden_at_every_dpi() {
    for (scale, name) in SCALES {
        let (w, h, rgba) = render_paths(scale);
        check(&format!("path_{name}.png"), w, h, &rgba, 5);
    }
}

#[test]
fn path_golden_spot_checks_do_not_depend_on_the_stored_files() {
    let (w, _h, rgba) = render_paths(2.0);
    let ink = [242_u8, 140, 26];
    let px = |x_dp: f32, y_dp: f32| {
        let (x, y) = ((x_dp * 2.0) as u32, (y_dp * 2.0) as u32);
        let i = ((y * w + x) * 4) as usize;
        [rgba[i], rgba[i + 1], rgba[i + 2]]
    };
    let near = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 6);
    let bg = [26_u8, 26, 26]; // 0,1 sRGB = 25,5/255
    // Tâm sao NonZero (ô 0) được tô, tâm sao EvenOdd (ô 1, gốc x = 40) là lỗ.
    assert!(near(px(20.0, 21.0), ink), "{:?}", px(20.0, 21.0));
    assert!(near(px(60.0, 21.0), bg), "{:?}", px(60.0, 21.0));
    // Giữa blob (ô 2, gốc x = 80) được tô; góc ô trống.
    assert!(near(px(100.0, 20.0), ink));
    assert!(near(px(81.0, 1.0), bg));
}

// ------------------------------------------------------------------- cạnh ở 4 mẫu (WP-MSAA 6.3)

/// Vị trí chuẩn của 4 mẫu trong một pixel, đơn vị 1/[`SAMPLE_UNIT`] pixel từ góc trên-trái, theo chỉ số mẫu (vị trí chuẩn
/// của Vulkan và D3D; b0 đo đúng bảng này ở llvmpipe LLVM 15 và 22, WARP).
pub(crate) const STANDARD_POSITIONS: [(u32, u32); 4] = [(6, 2), (14, 6), (2, 10), (10, 14)];

/// Tiền đề 1 của tham chiếu CPU 4 mẫu (WP-PATH 3.14): vị trí 4 mẫu `found` mà phép dò đo trên một adapter (mẫu `i` ở
/// `found[i]`, phép dò ghi theo mặt nạ `1 << i`) là đúng TẬP của bảng chuẩn [`STANDARD_POSITIONS`], bất kể chỉ số. Tham
/// chiếu không phụ thuộc chỉ số mẫu: mỗi pixel chỉ dùng số mẫu được phủ (resolve trung bình đều, màu nguồn theo pixel; mẫu
/// không chắc, gần cạnh gộp theo pixel), và các phép so cạnh của WP-MSAA vẽ với mặt nạ mọi mẫu. Người gọi in `found` theo
/// thứ tự gốc để chẩn đoán backend.
///
/// Độ phân giải: phép dò (`gpu::msaa_probe_tests::sample_positions_on`) trả cột đầu tiên được phủ với ngưỡng
/// `(k + 0,5)/16`, nên giá trị `k` trên một trục nghĩa là tọa độ mẫu nằm trong ô 1/16 px `[(k − 0,5)/16; (k + 0,5)/16)`
/// (vd. `5,75/16` và `6/16` đều cho `6`). Hàm này vì thế xác nhận các ô đo trùng các ô của bảng chuẩn, không xác nhận tọa
/// độ chính xác (WP-PATH 3.14, tiền đề 1).
pub(crate) fn standard_positions_match(found: [(u32, u32); 4]) -> bool {
    let (mut found, mut standard) = (found, STANDARD_POSITIONS);
    found.sort_unstable();
    standard.sort_unstable();
    found == standard
}

/// Số đơn vị mỗi pixel của vị trí mẫu và đỉnh.
pub(crate) const SAMPLE_UNIT: i64 = 16;

/// Dung sai mỗi mức resolve và mỗi pixel cạnh so với GPU (mã 8 bit).
pub(crate) const LEVEL_TOLERANCE: u8 = 1;

/// Mã hoá của đích khi ghi kết quả resolve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Encoding {
    /// Định dạng `*UnormSrgb`: trung bình trên giá trị tuyến tính rồi mã hoá sRGB.
    Srgb,
    /// Định dạng `*Unorm`: trung bình thẳng trên mã.
    Unorm,
}

/// Giá trị (mã 8 bit, chưa làm tròn) của pixel phủ `covered` trong 4 mẫu trắng trên nền đen: trung bình tuyến tính của bốn
/// mẫu (1 hay 0), rồi mã hoá theo `encoding`.
pub(crate) fn resolve_value(encoding: Encoding, covered: u32) -> f32 {
    debug_assert!(covered <= 4, "{covered} mẫu");
    let mean = covered as f32 / 4.0;
    match encoding {
        Encoding::Srgb => {
            let encoded = if mean <= 0.003_130_8 {
                mean * 12.92
            } else {
                1.055 * mean.powf(1.0 / 2.4) - 0.055
            };
            encoded * 255.0
        }
        Encoding::Unorm => mean * 255.0,
    }
}

/// [`resolve_value`] làm tròn tới mã gần nhất.
pub(crate) fn resolve_code(encoding: Encoding, covered: u32) -> u8 {
    resolve_value(encoding, covered).round() as u8
}

/// Mức resolve khi phủ 1, 2, 3, 4 mẫu.
pub(crate) fn resolve_levels(encoding: Encoding) -> [u8; 4] {
    [1, 2, 3, 4].map(|covered| resolve_code(encoding, covered))
}

/// Điểm theo đơn vị 1/[`SAMPLE_UNIT`] pixel.
pub(crate) type UnitPoint = [i64; 2];

/// Đa giác lồi (đỉnh theo đơn vị 1/[`SAMPLE_UNIT`] pixel, thứ tự nào cũng được): tam giác, hay phần của một hình vuông lớn
/// ở một phía của đường thẳng (nửa mặt phẳng, [`half_plane`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Convex(pub(crate) Vec<UnitPoint>);

/// Hàm cạnh của đoạn `a → b` tại `p`: dương ở một phía, âm ở phía kia, 0 trên đường thẳng.
fn edge(a: UnitPoint, b: UnitPoint, p: UnitPoint) -> i64 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

impl Convex {
    /// Điểm `p` (đơn vị 1/16 pixel) có nằm trong đa giác không: `Some(true)` khi mọi hàm cạnh cùng dấu ngặt,
    /// `Some(false)` khi có hai hàm cạnh trái dấu ngặt (ngoài hẳn), `None` khi `p` nằm đúng trên một cạnh (hoà).
    pub(crate) fn contains(&self, p: UnitPoint) -> Option<bool> {
        let n = self.0.len();
        let (mut positive, mut negative, mut zero) = (false, false, false);
        for i in 0..n {
            let e = edge(self.0[i], self.0[(i + 1) % n], p);
            positive |= e > 0;
            negative |= e < 0;
            zero |= e == 0;
        }
        match (positive && negative, zero) {
            (true, _) => Some(false),
            (false, true) => None,
            (false, false) => Some(true),
        }
    }

    /// Mặt nạ mẫu (bit `i` là mẫu `i` ở `positions`) mà đa giác phủ trong pixel `(x, y)`; `None` nếu một mẫu của pixel nằm
    /// đúng trên một cạnh.
    pub(crate) fn sample_mask(&self, x: u32, y: u32, positions: [(u32, u32); 4]) -> Option<u8> {
        let mut mask = 0;
        for (i, (sx, sy)) in positions.into_iter().enumerate() {
            let p = [
                i64::from(x) * SAMPLE_UNIT + i64::from(sx),
                i64::from(y) * SAMPLE_UNIT + i64::from(sy),
            ];
            if self.contains(p)? {
                mask |= 1 << i;
            }
        }
        Some(mask)
    }

    /// Đỉnh theo pixel (cho bộ vẽ GPU); chính xác ở `f32` vì đỉnh là bội của 1/16.
    pub(crate) fn pixels(&self) -> Vec<[f32; 2]> {
        self.0
            .iter()
            .map(|p| p.map(|v| v as f32 / SAMPLE_UNIT as f32))
            .collect()
    }
}

/// Nửa mặt phẳng ở phía `edge > 0` của đường `p → q` (y hướng xuống: bên PHẢI khi nhìn theo hướng `p → q`), cắt bởi hình
/// vuông `[lo, hi]²` (đơn vị 1/16 pixel). `p` và `q` phải nằm trên biên hình vuông và khác nhau; đỉnh của đa giác là `p`,
/// `q` và các góc ở phía đó hoặc nằm TRÊN đường cắt, nên đều ở lưới. Góc nằm trên đường chỉ có khi `p`, `q` cùng một cạnh
/// (đường chạy dọc cạnh, kể cả khi một đầu mút là góc): bỏ góc đó thì đa giác có một cạnh xiên và mất một phần hình (Codex
/// b8 vòng 1). Không góc nào ở hẳn phía `edge > 0` thì hình rỗng: trả đúng `p`, `q` (dưới ba đỉnh).
pub(crate) fn half_plane(p: UnitPoint, q: UnitPoint, lo: i64, hi: i64) -> Convex {
    let corners = [[lo, lo], [hi, lo], [hi, hi], [lo, hi]];
    let mut points = vec![p, q];
    if corners.iter().any(|&c| edge(p, q, c) > 0) {
        points.extend(corners.into_iter().filter(|&c| edge(p, q, c) >= 0));
    }
    // Sắp theo góc quanh trọng tâm để đỉnh đi theo một chiều (đa giác lồi).
    let n = points.len() as f64;
    let cx = points.iter().map(|v| v[0] as f64).sum::<f64>() / n;
    let cy = points.iter().map(|v| v[1] as f64).sum::<f64>() / n;
    points.sort_by(|a, b| {
        let angle = |v: &UnitPoint| (v[1] as f64 - cy).atan2(v[0] as f64 - cx);
        angle(a).total_cmp(&angle(b))
    });
    points.dedup();
    Convex(points)
}

/// Ảnh tham chiếu `width × height` (một kênh, mã 8 bit) của các đa giác `shapes` trắng (hợp, như vẽ không trộn) trên nền
/// đen ở 4 mẫu tại `positions`, mã hoá `encoding`; kèm số mẫu phủ của từng pixel. `None` nếu một mẫu nào đó nằm đúng trên
/// một cạnh.
pub(crate) fn edge_image(
    shapes: &[Convex],
    (width, height): (u32, u32),
    positions: [(u32, u32); 4],
    encoding: Encoding,
) -> Option<Vec<(u8, u32)>> {
    let mut out = Vec::with_capacity(width as usize * height as usize);
    for y in 0..height {
        for x in 0..width {
            let mut mask = 0_u8;
            for shape in shapes {
                mask |= shape.sample_mask(x, y, positions)?;
            }
            let covered = mask.count_ones();
            out.push((resolve_code(encoding, covered), covered));
        }
    }
    Some(out)
}

/// Mức resolve tính ở đây khớp các giá trị thực (sRGB 136,96 / 187,52 / 224,61 / 255; `Unorm` 63,75 / 127,5 / 191,25 / 255),
/// không phụ thuộc phép dò hay ảnh nào đã lưu.
#[test]
fn resolve_levels_are_the_linear_mean_encoded() {
    assert_eq!(resolve_levels(Encoding::Srgb), [137, 188, 225, 255]);
    assert_eq!(resolve_levels(Encoding::Unorm), [64, 128, 191, 255]);
    for (covered, want) in [(1, 136.96), (2, 187.52), (3, 224.61)] {
        let got = resolve_value(Encoding::Srgb, covered);
        assert!(
            (got - want).abs() < 0.01,
            "{covered} mẫu: {got}, đúng {want}"
        );
    }
    assert_eq!(resolve_code(Encoding::Srgb, 0), 0);
}

/// Mỗi mẫu của bảng chuẩn nằm đúng chỗ, đúng chỉ số: tam giác nhỏ quanh vị trí `i` chỉ phủ mẫu `i`; và các hình tính tay.
#[test]
fn sample_masks_follow_the_standard_positions() {
    for (i, (sx, sy)) in STANDARD_POSITIONS.into_iter().enumerate() {
        let (sx, sy) = (i64::from(sx), i64::from(sy));
        let around = Convex(vec![[sx - 1, sy - 1], [sx + 2, sy - 1], [sx - 1, sy + 2]]);
        assert_eq!(
            around.sample_mask(0, 0, STANDARD_POSITIONS),
            Some(1 << i),
            "mẫu {i}"
        );
        // Cùng tam giác dời sang pixel (3, 5).
        let moved = Convex(around.0.iter().map(|p| [p[0] + 48, p[1] + 80]).collect());
        assert_eq!(moved.sample_mask(3, 5, STANDARD_POSITIONS), Some(1 << i));
        assert_eq!(moved.sample_mask(0, 0, STANDARD_POSITIONS), Some(0));
    }
    // Phản ví dụ của 3.5 (đỉnh ở lưới 1/16): tam giác (0; 0), (0,625; 0), (0; 0,625) phủ đúng mẫu 0, không phủ tâm.
    let corner = Convex(vec![[0, 0], [10, 0], [0, 10]]);
    assert_eq!(corner.sample_mask(0, 0, STANDARD_POSITIONS), Some(0b0001));
    // Nửa mặt phẳng x < 3, x < 7, x < 11 và y < 8 trong pixel đầu (đường dọc/ngang qua hình vuông [-32, 48]²).
    let left = left_half;
    assert_eq!(left(3).sample_mask(0, 0, STANDARD_POSITIONS), Some(0b0100));
    assert_eq!(left(7).sample_mask(0, 0, STANDARD_POSITIONS), Some(0b0101));
    assert_eq!(left(11).sample_mask(0, 0, STANDARD_POSITIONS), Some(0b1101));
    let top = half_plane([48, 8], [-32, 8], -32, 48);
    assert_eq!(top.sample_mask(0, 0, STANDARD_POSITIONS), Some(0b0011));
    // Đường đi qua đúng một mẫu là hoà: không đoán.
    assert_eq!(left(6).sample_mask(0, 0, STANDARD_POSITIONS), None);
}

/// Tiền đề 3.14 so TẬP vị trí, không so chỉ số mẫu (review pathb5-r2): tham chiếu CPU chỉ dùng số mẫu được phủ của mỗi
/// pixel (resolve trung bình đều, màu nguồn theo pixel), nên adapter đánh số bốn vị trí chuẩn theo thứ tự khác vẫn áp được.
/// Hoán chỉ số thì khớp; dời một toạ độ (một đơn vị 1/16 theo trục nào cũng vậy) hay lặp một vị trí thì không.
#[test]
fn standard_positions_match_ignores_sample_indices() {
    assert!(standard_positions_match(STANDARD_POSITIONS));
    let mut swapped = STANDARD_POSITIONS;
    swapped.swap(0, 3);
    assert!(
        standard_positions_match(swapped),
        "{swapped:?}: hoán chỉ số"
    );
    let mut reversed = STANDARD_POSITIONS;
    reversed.reverse();
    assert!(
        standard_positions_match(reversed),
        "{reversed:?}: đảo thứ tự"
    );
    for i in 0..4 {
        for (dx, dy) in [(1, 0), (0, 1)] {
            let mut moved = STANDARD_POSITIONS;
            moved[i] = (moved[i].0 + dx, moved[i].1 + dy);
            assert!(!standard_positions_match(moved), "{moved:?}: mẫu {i} dời");
        }
    }
    let mut repeated = STANDARD_POSITIONS;
    repeated[1] = repeated[0];
    assert!(
        !standard_positions_match(repeated),
        "{repeated:?}: lặp vị trí"
    );
}

/// Nửa mặt phẳng là đúng phía trái của `p → q` trong hình vuông, đỉnh ở lưới; ảnh tham chiếu mã hoá đúng mức.
#[test]
fn half_planes_and_edge_images_are_exact() {
    let shape = half_plane([-32, 40], [48, -24], -32, 48);
    for v in &shape.0 {
        assert!(v.iter().all(|c| (-32..=48).contains(c)), "{shape:?}");
    }
    // `edge > 0` của hướng lên-phải (y hướng xuống) là phía dưới-phải: gần góc (48, 48) trong, gần góc (-32, -32) ngoài.
    assert_eq!(shape.contains([47, 47]), Some(true));
    assert_eq!(shape.contains([-31, -31]), Some(false));
    let image = edge_image(&[left_half(8)], (2, 1), STANDARD_POSITIONS, Encoding::Srgb);
    assert_eq!(image, Some(vec![(188, 2), (0, 0)]));
    let image = edge_image(&[left_half(8)], (1, 1), STANDARD_POSITIONS, Encoding::Unorm);
    assert_eq!(image, Some(vec![(128, 2)]));
}

/// Hai đầu mút trên cùng một cạnh (Codex b8 vòng 1): đường cắt chạy dọc cạnh, phía `edge > 0` là cả hình vuông, hay rỗng
/// khi đi ngược chiều. Hình vuông `[0, 16]²` là đúng pixel (0, 0) và bốn mẫu (đơn vị 1/16: (6, 2), (14, 6), (2, 10),
/// (10, 14)) nằm hẳn bên trong, nên mặt nạ kỳ vọng tính tay từ toạ độ mẫu, không từ đa giác sinh ra: `0b1111` hay `0`.
#[test]
fn half_planes_along_a_side_cover_the_whole_square() {
    // Mỗi cặp đi theo chiều để `edge > 0` là phía trong: dọc cạnh trên theo +x (`edge` = 8·y), cạnh phải theo +y
    // (`edge` = −8·(x − 16)), cạnh dưới theo −x, cạnh trái theo −y; hai cặp có một đầu mút là góc, như bộ cạnh GPU sinh
    // được (`random_half_plane` lấy điểm biên kể cả góc).
    let along = [
        ([0, 0], [8, 0]),
        ([8, 0], [16, 0]),
        ([16, 0], [16, 8]),
        ([16, 4], [16, 12]),
        ([16, 16], [0, 16]),
        ([0, 12], [0, 4]),
    ];
    for (p, q) in along {
        let shape = half_plane(p, q, 0, 16);
        assert_eq!(
            shape.sample_mask(0, 0, STANDARD_POSITIONS),
            Some(0b1111),
            "{p:?} → {q:?}: {shape:?}"
        );
        // Ví dụ của Codex: mẫu 1 ở (14, 6) và một điểm sát góc đối diện đầu mút phải ở trong hình.
        assert_eq!(
            shape.contains([14, 6]),
            Some(true),
            "{p:?} → {q:?}: {shape:?}"
        );
        assert_eq!(
            shape.contains([15, 1]),
            Some(true),
            "{p:?} → {q:?}: {shape:?}"
        );
        // Ngược chiều: phía `edge > 0` nằm ngoài hình vuông, không mẫu nào.
        let outside = half_plane(q, p, 0, 16);
        assert_eq!(
            outside.sample_mask(0, 0, STANDARD_POSITIONS),
            Some(0),
            "{q:?} → {p:?}: {outside:?}"
        );
        assert!(outside.0.len() < 3, "{q:?} → {p:?}: {outside:?}");
    }
}

/// Nửa mặt phẳng `x < x0` (đơn vị 1/16) trong hình vuông `[-32, 48]²`.
fn left_half(x0: i64) -> Convex {
    half_plane([x0, -32], [x0, 48], -32, 48)
}

#[test]
fn cpu_golden_files_stay_small() {
    let dir = golden_dir();
    if std::env::var_os("MACON_UPDATE_GOLDEN").is_some() || !dir.exists() {
        return;
    }
    let total: u64 = std::fs::read_dir(&dir)
        .expect("golden dir")
        .map(|entry| entry.expect("entry").metadata().expect("metadata").len())
        .sum();
    assert!(total < 100 * 1024, "CPU golden files total {total} bytes");
}
