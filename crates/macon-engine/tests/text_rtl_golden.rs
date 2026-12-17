//! F2: ảnh golden chữ RTL (Hebrew, Arabic) ở 100/125/150/200%. Cần adapter GPU (thiếu thì
//! `skip_required`; CI đặt `MACON_REQUIRE_GPU`). Golden chỉ chống hồi quy hình vẽ so với ảnh đã duyệt
//! bằng mắt, KHÔNG chứng minh tự nó là đúng ngữ pháp/chính tả. Font test: `tests/fonts/README.md`.

mod common;

use common::golden;
use macon_engine::display_list::{DisplayList, TextPrimitive};
use macon_engine::geometry::{Color, Point, Size};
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

/// So cảnh với golden `rtl_<script>_<dpi>.png` trên adapter phần mềm và mặc định, ở `Msaa::Off` và `Msaa::X4`.
fn check(script: &str, font: &[u8], lines: [&str; 2]) {
    let Some(mut renderers) = golden::renderers() else {
        return;
    };
    let mut system = TextSystem::with_font_data(font.to_vec()).expect("font");
    let list = scene(lines);
    for (scale, dpi) in SCALES {
        let name = format!("rtl_{script}_{dpi}.png");
        golden::check(&mut renderers, &name, GOLDEN_TOLERANCE, |r| {
            r.render(&list, SIZE, scale, BACKGROUND, Some(&mut system))
        });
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
