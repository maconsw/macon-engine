//! Đo thời gian layout_text/caret_rect/hit_test/selection_rects theo độ dài văn bản (E6a P2).
//! `cargo run --release --example text_bench`. Số đo là của máy chạy, không phải ngân sách.

use std::time::Instant;

use macon_engine::geometry::Point;
use macon_engine::text::{Affinity, TextStyle, TextSystem};

fn corpus(kind: &str, chars: usize) -> String {
    let unit = match kind {
        "latin" => "The quick brown fox jumps over the lazy dog. ",
        "vietnamese" => "Tiếng Việt có dấu: Nguyễn Thị Minh Khai đang ăn phở ở Hà Nội. ",
        "hebrew" => "שלום עולם, זהו מבחן של טקסט עברי ארוך. ",
        "arabic" => "مرحبا بالعالم، هذا اختبار لنص عربي طويل. ",
        "bidi" => "Hello שלום World עולם 123 مرحبا test. ",
        _ => "Hello Việt Nam 123, naïve café — ligature office ffi! ",
    };
    unit.chars().cycle().take(chars).collect()
}

fn ms(f: impl FnOnce()) -> f64 {
    let t = Instant::now();
    f();
    t.elapsed().as_secs_f64() * 1e3
}

fn main() {
    let latin = include_bytes!("../tests/fonts/BeVietnamPro-Regular.ttf").to_vec();
    let hebrew = include_bytes!("../tests/fonts/MaconTestHebrew.ttf").to_vec();
    let arabic = include_bytes!("../tests/fonts/MaconTestArabic.ttf").to_vec();
    println!(
        "kind        chars  wrap   layout   caret1st caret100  hit100  selAll  hit/call(us)  (ms)"
    );
    for kind in ["latin", "vietnamese", "mixed", "hebrew", "arabic", "bidi"] {
        // Mỗi loại dùng font phủ được chữ của nó; `bidi` dùng Hebrew (có Basic Latin) và Arabic dự phòng.
        let font = match kind {
            "hebrew" | "bidi" => hebrew.clone(),
            "arabic" => arabic.clone(),
            _ => latin.clone(),
        };
        for chars in [1_000usize, 10_000, 100_000] {
            for wrap in [false, true] {
                let mut s = TextSystem::with_font_data(font.clone()).unwrap();
                let text = corpus(kind, chars);
                let style = if wrap {
                    TextStyle::new(16.0).with_max_width(480.0)
                } else {
                    TextStyle::new(16.0)
                };
                let mut layout = None;
                let t_layout = ms(|| layout = Some(s.layout_text(&text, &style, &[]).unwrap()));
                let layout = layout.unwrap();
                let size = layout.size();
                // Lần hỏi đầu tiên dựng bảng điểm dừng.
                let mut mid = text.len() / 2;
                while !text.is_char_boundary(mid) {
                    mid -= 1;
                }
                // `unwrap`: un offset sai sẽ lỗi ngay, không đo nhầm một lần gọi thất bại.
                let t_first = ms(|| {
                    layout.caret_rect(mid, Affinity::Downstream).unwrap();
                });
                // 100 lần caret rải đều (chỉ số hợp lệ: ranh giới char).
                let idx: Vec<usize> = (0..100)
                    .map(|i| {
                        let mut b = text.len() * i / 100;
                        while !text.is_char_boundary(b) {
                            b -= 1;
                        }
                        b
                    })
                    .collect();
                let t_caret = ms(|| {
                    for &i in &idx {
                        layout.caret_rect(i, Affinity::Downstream).ok();
                    }
                });
                let t_hit = ms(|| {
                    for i in 0..100 {
                        let f = i as f32 / 100.0;
                        layout
                            .hit_test(Point::new(f * size.width, f * size.height))
                            .ok();
                    }
                });
                let t_sel = ms(|| {
                    layout.selection_rects(0..text.len()).ok();
                });
                println!(
                    "{kind:<11}{chars:>7}  {:<5}{t_layout:>9.2}{t_first:>9.3}{t_caret:>9.3}{t_hit:>8.3}{t_sel:>8.3}{:>14.1}",
                    if wrap { "yes" } else { "no" },
                    t_hit * 10.0
                );
            }
        }
    }
}
