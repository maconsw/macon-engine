//! F2: ảnh golden chữ RTL (Hebrew, Arabic) ở 100/125/150/200%. Cần adapter GPU (thiếu thì
//! `skip_required`; CI đặt `MACON_REQUIRE_GPU`). Golden chỉ chống hồi quy hình vẽ so với ảnh đã duyệt
//! bằng mắt, KHÔNG chứng minh tự nó là đúng ngữ pháp/chính tả. Font test: `tests/fonts/README.md`.

mod common;

use macon_engine::display_list::{DisplayList, TextPrimitive};
use macon_engine::geometry::{Color, Point, Size};
use macon_engine::offscreen::Image;
use macon_engine::text::{TextStyle, TextSystem};

const HEBREW: &[u8] = include_bytes!("fonts/MaconTestHebrew.ttf");
const ARABIC: &[u8] = include_bytes!("fonts/MaconTestArabic.ttf");
const SCALES: [(f32, &str); 4] = [(1.0, "100"), (1.25, "125"), (1.5, "150"), (2.0, "200")];
const SIZE: Size = Size::new(280.0, 80.0);
const BACKGROUND: Color = Color::rgb(1.0, 1.0, 1.0);
/// Dung sai mỗi kênh (/255): cùng giá trị với golden hiện có (`tests/offscreen.rs`).
const GOLDEN_TOLERANCE: u8 = 3;

/// Hai dòng: RTL thuần, và RTL lẫn số/Latin (thứ tự hiển thị đảo từng đoạn).
fn scene(lines: [&str; 2]) -> DisplayList {
    let mut list = DisplayList::new();
    for (i, text) in lines.into_iter().enumerate() {
        list.push_text(TextPrimitive::new(
            Point::new(8.0, 6.0 + 36.0 * i as f32),
            text,
            Color::BLACK,
            TextStyle::new(28.0),
        ));
    }
    list
}

fn golden_path(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden")
        .join(name)
}

fn read_png(path: &std::path::Path) -> Image {
    let file = std::fs::File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .expect("png header");
    let mut rgba = vec![0; reader.output_buffer_size().expect("png size")];
    let info = reader.next_frame(&mut rgba).expect("png data");
    assert_eq!(
        info.color_type,
        png::ColorType::Rgba,
        "golden must be RGBA8"
    );
    rgba.truncate(info.buffer_size());
    Image {
        width: info.width,
        height: info.height,
        rgba,
    }
}

/// So cảnh với golden `<script>_<dpi>.png` trên adapter phần mềm và mặc định.
/// `MACON_UPDATE_GOLDEN=1` ghi lại golden từ adapter phần mềm.
fn check(script: &str, font: &[u8], lines: [&str; 2]) {
    let (Some(mut default), Some(mut software)) = (common::renderer(false), common::renderer(true))
    else {
        return;
    };
    let mut system = TextSystem::with_font_data(font.to_vec()).expect("font");
    let list = scene(lines);
    for (scale, dpi) in SCALES {
        let name = format!("rtl_{script}_{dpi}.png");
        let render = |r: &mut macon_engine::offscreen::OffscreenRenderer, s: &mut TextSystem| {
            r.render(&list, SIZE, scale, BACKGROUND, Some(s))
                .expect("render")
        };
        let from_software = render(&mut software, &mut system);
        if std::env::var_os("MACON_UPDATE_GOLDEN").is_some() {
            let path = golden_path(&name);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("create golden dir");
            from_software.write_png(&path).expect("write golden");
            eprintln!("UPDATED {}", path.display());
        }
        let golden = read_png(&golden_path(&name));
        for (label, image) in [
            ("software", from_software),
            ("default", render(&mut default, &mut system)),
        ] {
            let diff = image
                .max_channel_diff(&golden)
                .unwrap_or_else(|| panic!("{label}: size differs from golden {name}"));
            eprintln!("MEASURED {name} {label}: max channel diff {diff}/255");
            assert!(
                diff <= GOLDEN_TOLERANCE,
                "{label} differs from {name} by {diff}/255 (tolerance {GOLDEN_TOLERANCE})"
            );
        }
    }
}

#[test]
fn hebrew_matches_golden_at_100_125_150_200_percent() {
    let _watchdog = common::watchdog!();
    check("hebrew", HEBREW, ["שלום עולם", "אחד 123 abc שתיים"]);
}

#[test]
fn arabic_matches_golden_at_100_125_150_200_percent() {
    let _watchdog = common::watchdog!();
    check("arabic", ARABIC, ["مرحبا بالعالم", "واحد 123 abc اثنان"]);
}
