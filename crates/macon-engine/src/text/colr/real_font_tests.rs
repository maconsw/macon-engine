//! Quét một font COLR v1 thật (không có trong repo). Đường dẫn font ở `MACON_COLRV1_FONT`. `MACON_COLRV1_OUT` (tuỳ
//! chọn) là thư mục nhận ảnh PNG để so với một bộ vẽ khác. Chạy bản release, một luồng:
//!
//! ```sh
//! MACON_COLRV1_FONT=<font.ttf> cargo test -p macon-engine --release --lib real_font_tests -- --ignored --nocapture --test-threads=1
//! ```

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

use super::walk::Walk;
use super::*;
use crate::text::raster::Raster;
use crate::text::{TextStyle, TextSystem};
use crate::time::Instant;

/// Cỡ phải vẽ được mọi glyph.
const REQUIRED: [f32; 8] = [16.0, 32.0, 40.0, 64.0, 128.0, 160.0, 200.0, 256.0];

/// Cỡ chỉ đếm số glyph bị từ chối, không đòi vẽ được hết.
const REPORTED: [f32; 1] = [512.0];

/// Emoji của ảnh lưới: mặt, màu da, cờ, chuỗi ZWJ, phím, động vật, đồ ăn, vật có gradient và bóng.
const GRID: &str = "😀 😂 😍 🥰 😎 🤔 😱 🥶 🥵 🤯 🥳 😈 👻 👽 🤖 💩 🎃 😺 🙈 💀 \
    👍 👍🏻 👍🏼 👍🏽 👍🏾 👍🏿 👋🏽 🤝 🫱🏻‍🫲🏿 🙏🏾 👶🏼 👩🏽 🧔🏿 👵🏻 🕵🏾‍♀️ 👩🏿‍🚀 👨🏻‍🍳 🧑🏽‍💻 🧜🏼‍♀️ 🦸🏾‍♂️ \
    👨‍👩‍👧‍👦 👩‍❤️‍👨 👩🏻‍❤️‍💋‍👩🏿 🏃🏽‍♀️ 🧑‍🤝‍🧑 🐻‍❄️ 🐦‍⬛ ❤️‍🔥 😶‍🌫️ 👁️‍🗨️ \
    🇻🇳 🇺🇸 🇬🇧 🇧🇷 🇪🇸 🇲🇽 🇸🇦 🇰🇷 🇱🇰 🇧🇹 🏴󠁧󠁢󠁷󠁬󠁳󠁿 🏴󠁧󠁢󠁳󠁣󠁴󠁿 🏳️‍🌈 🏴‍☠️ 🏁 1️⃣ #️⃣ 🔟 🆗 ♻️ \
    🐶 🦊 🦁 🐸 🐙 🦋 🐢 🦚 🐬 🌸 🌈 🌍 🌕 ☀️ ⛈️ 🌊 🔥 ❄️ ⭐ 💎 \
    🍎 🍉 🍕 🍔 🍣 🍩 🍺 🍷 ⚽ 🎸 🚗 🚀 ✈️ 🏰 🗽 ⌚ 💡 🔮 🪩 🎁";

/// Font theo biến môi trường; `None` thì test tự bỏ qua, có báo.
fn font_data() -> Option<Vec<u8>> {
    let Some(path) = std::env::var_os("MACON_COLRV1_FONT") else {
        eprintln!("SKIPPED: chưa đặt MACON_COLRV1_FONT");
        return None;
    };
    Some(std::fs::read(&path).expect("đọc font ở MACON_COLRV1_FONT"))
}

fn out_dir() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("MACON_COLRV1_OUT")?);
    std::fs::create_dir_all(&dir).expect("tạo MACON_COLRV1_OUT");
    Some(dir)
}

/// Mọi glyph gốc trong danh sách paint v1.
fn base_glyphs(font: &FontRef<'_>) -> Vec<u16> {
    let colr = font.colr().expect("bảng COLR");
    let list = colr
        .base_glyph_list()
        .expect("danh sách paint v1")
        .expect("danh sách paint v1 đọc được");
    list.base_glyph_paint_records()
        .iter()
        .map(|record| record.glyph_id().to_u16())
        .collect()
}

fn placement(size: f32) -> Placement {
    Placement {
        size,
        weight: 400,
        offset: (0.0, 0.0),
        skew: 0.0,
    }
}

/// Mức dùng của một glyph so với từng trần, và trần đầu tiên bị vượt.
#[derive(Default)]
struct Usage {
    work: u64,
    commands: usize,
    layers: usize,
    side: i32,
    /// Bước và điểm của các nét, đếm ở `nesting.rs`.
    nested: (u32, usize),
    refused: Option<&'static str>,
}

fn usage(font: &FontRef<'_>, glyph: u16, size: f32) -> Usage {
    if Walk::new(font.colr().unwrap())
        .glyph(GlyphId::from(glyph))
        .is_none()
    {
        return Usage {
            refused: Some("bước hoặc cây hỏng"),
            ..Usage::default()
        };
    }
    let location = Location::default();
    let Some(recorder) = record(font, &location, glyph, &placement(size)) else {
        return Usage {
            refused: Some("lỗi đọc"),
            ..Usage::default()
        };
    };
    let (mut open, mut layers) = (0_usize, 0);
    for op in &recorder.ops {
        match op {
            Op::PushLayer { .. } => open += 1,
            Op::PopLayer => open -= 1,
            _ => {}
        }
        layers = layers.max(open);
    }
    let ink = recorder.ink;
    let side = if ink.is_empty() {
        0
    } else {
        ink.width().max(ink.height())
    };
    let work = recorder.ops.iter().map(|op| work(op, ink)).sum();
    let refused = if recorder.commands > MAX_COMMANDS {
        Some("lệnh")
    } else if recorder.layers > MAX_LAYERS {
        Some("lớp")
    } else if recorder.failed {
        Some("hỏng hoặc không có biên")
    } else if side > MAX_SIDE {
        Some("cạnh")
    } else if work > MAX_WORK {
        Some("công")
    } else {
        None
    };
    Usage {
        work,
        commands: recorder.commands,
        layers,
        side,
        nested: recorder.work.used(),
        refused,
    }
}

/// Ảnh RGB có nền đặc, chia ô vuông; bút của mỗi ô ở cùng một chỗ.
struct Sheet {
    width: usize,
    cell: usize,
    pen: (i32, i32),
    rgb: Vec<u8>,
}

impl Sheet {
    fn new(columns: usize, count: usize, size: f32, background: u8) -> Self {
        // Khung emoji của Noto: rộng 1,25 em, từ -0,25 em tới 0,95 em; chừa lề 1/16 em.
        let unit = (size / 16.0) as usize;
        let cell = 22 * unit;
        let width = columns * cell;
        Self {
            width,
            cell,
            pen: (unit as i32, 17 * unit as i32),
            rgb: vec![background; width * cell * count.div_ceil(columns) * 3],
        }
    }

    fn stamp(&mut self, index: usize, bitmap: &GlyphBitmap) {
        let columns = self.width / self.cell;
        let (column, row) = (index % columns, index / columns);
        let inside = 0..self.cell as i32;
        for (i, p) in bitmap.data.as_chunks::<4>().0.iter().enumerate() {
            let (i, width) = (i as i32, bitmap.width as i32);
            let x = self.pen.0 + bitmap.left + i % width;
            let y = self.pen.1 - bitmap.top + i / width;
            if !(inside.contains(&x) && inside.contains(&y)) {
                continue;
            }
            let (x, y) = (
                column * self.cell + x as usize,
                row * self.cell + y as usize,
            );
            let at = (y * self.width + x) * 3;
            for (below, above) in self.rgb[at..at + 3].iter_mut().zip(p) {
                let rest = u16::from(*below) * u16::from(255 - p[3]);
                *below = above.saturating_add(((rest + 127) / 255) as u8);
            }
        }
    }

    fn write(&self, path: &Path) {
        let file = std::io::BufWriter::new(std::fs::File::create(path).expect("tạo PNG"));
        let height = self.rgb.len() / 3 / self.width;
        let mut encoder = png::Encoder::new(file, self.width as u32, height as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .and_then(|mut w| w.write_image_data(&self.rgb))
            .expect("ghi PNG");
    }
}

/// Không glyph nào làm engine panic, và mọi glyph vẽ được ở các cỡ của [`REQUIRED`].
#[test]
#[ignore = "cần font COLR v1 thật ở MACON_COLRV1_FONT"]
fn every_glyph_of_a_real_font_is_drawn() {
    let Some(data) = font_data() else { return };
    let font = FontRef::new(&data).expect("font hợp lệ");
    let glyphs = base_glyphs(&font);
    let steps = |glyph: u16| {
        let mut walk = Walk::new(font.colr().unwrap());
        walk.glyph(GlyphId::from(glyph));
        (walk.steps, glyph)
    };
    let (most, glyph) = glyphs.iter().map(|g| steps(*g)).max().unwrap();
    println!(
        "{} glyph; bước lớn nhất {most} (glyph {glyph})",
        glyphs.len()
    );
    let mut bad = Vec::new();
    for size in REQUIRED.into_iter().chain(REPORTED) {
        let (mut drawn, mut empty, mut panics) = (0, 0, 0);
        let mut refused: BTreeMap<&str, Vec<u16>> = BTreeMap::new();
        let (mut work, mut commands, mut layers, mut side) = ((0, 0), (0, 0), (0, 0), (0, 0));
        let (mut nested_steps, mut nested_points) = ((0, 0), (0, 0));
        let mut times = Vec::new();
        for &glyph in &glyphs {
            let start = Instant::now();
            let result = catch_unwind(AssertUnwindSafe(|| {
                render(&data, 0, glyph, &placement(size))
            }));
            times.push((start.elapsed(), glyph));
            let used = catch_unwind(AssertUnwindSafe(|| usage(&font, glyph, size)));
            let (Ok(result), Ok(used)) = (result, used) else {
                panics += 1;
                bad.push((size, glyph, "panic"));
                continue;
            };
            work = work.max((used.work, glyph));
            commands = commands.max((used.commands, glyph));
            layers = layers.max((used.layers, glyph));
            side = side.max((used.side, glyph));
            nested_steps = nested_steps.max((used.nested.0, glyph));
            nested_points = nested_points.max((used.nested.1, glyph));
            assert_eq!(
                result.is_none(),
                used.refused.is_some(),
                "glyph {glyph}: phân loại phải khớp với `render`"
            );
            match result {
                Some(bitmap) if bitmap.data.is_empty() => empty += 1,
                Some(_) => drawn += 1,
                None => {
                    let reason = used.refused.unwrap();
                    refused.entry(reason).or_default().push(glyph);
                    if REQUIRED.contains(&size) {
                        bad.push((size, glyph, reason));
                    }
                }
            }
        }
        times.sort_unstable();
        let at = |percent: usize| times[(times.len() - 1) * percent / 100].0;
        println!(
            "{size} px: vẽ {drawn}, rỗng {empty}, từ chối {refused:?}, panic {panics}; lớn nhất (giá trị, glyph): \
             công {work:?}, lệnh {commands:?}, lớp {layers:?}, cạnh {side:?}, bước nét {nested_steps:?}, điểm nét {nested_points:?}; thời gian: trung vị {:?}, p99 {:?}, \
             lớn nhất {:?}",
            at(50),
            at(99),
            times[times.len() - 1]
        );
    }
    if let Some(dir) = out_dir() {
        const COLUMNS: usize = 40;
        const PER_SHEET: usize = 1000;
        let size = 128.0;
        for (n, chunk) in glyphs.chunks(PER_SHEET).enumerate() {
            let mut sheet = Sheet::new(COLUMNS, chunk.len(), size, 128);
            for (i, &glyph) in chunk.iter().enumerate() {
                if let Some(bitmap) = render(&data, 0, glyph, &placement(size)) {
                    sheet.stamp(i, &bitmap);
                }
            }
            sheet.write(&dir.join(format!("engine_{n}.png")));
        }
        let ids: Vec<_> = glyphs.iter().map(u16::to_string).collect();
        std::fs::write(dir.join("glyphs.txt"), ids.join("\n")).expect("ghi glyphs.txt");
    }
    assert!(bad.is_empty(), "glyph thật không vẽ được: {bad:?}");
}

/// Cả đường đi của chữ: dàn chuỗi (cờ, màu da, ZWJ) ra một glyph, rồi vẽ có màu.
#[test]
#[ignore = "cần font COLR v1 thật ở MACON_COLRV1_FONT"]
fn emoji_sequences_of_a_real_font_become_one_colour_glyph() {
    let Some(data) = font_data() else { return };
    let mut system = TextSystem::with_font_data(data).unwrap();
    let emoji: Vec<_> = GRID.split_whitespace().collect();
    let size = 128.0;
    let mut sheet = Sheet::new(10, emoji.len(), size, 255);
    let mut bad = Vec::new();
    for (i, text) in emoji.iter().enumerate() {
        let placed = system.layout(text, &TextStyle::new(size), 1.0);
        if placed.len() != 1 {
            bad.push(format!("{text}: {} glyph", placed.len()));
        }
        match placed.first().map(|glyph| system.rasterize(glyph.key)) {
            Some(Raster::Color(bitmap)) => sheet.stamp(i, &bitmap),
            _ => bad.push(format!("{text}: không có ảnh màu")),
        }
    }
    println!("{} emoji", emoji.len());
    if let Some(dir) = out_dir() {
        sheet.write(&dir.join("grid_engine.png"));
        std::fs::write(dir.join("grid.txt"), emoji.join("\n")).expect("ghi grid.txt");
    }
    assert!(bad.is_empty(), "{bad:?}");
}
