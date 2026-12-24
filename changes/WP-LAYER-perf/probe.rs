//! Phép dò của WP-LAYER (chỉ chép vào cây đo ngoài repo): chỉ dùng API công khai, nên cùng một tệp chạy trên `main`.
//! `layer_probe <khung đo> <cảnh>...`: mỗi cảnh một dòng `PROBE`, trung vị ns của các khung sau 10 khung khởi động.
//! Cảnh: `s0` (lưới 400 hình, `viewports` M = 0 của `frame_report`), `direct` (nội dung S20 đặt thẳng), `r<n>` (n hình).
#![allow(missing_docs)]
use macon_engine::display_list::{DisplayList, RectPrimitive, TextPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::offscreen::{OffscreenConfig, OffscreenRenderer};
use macon_engine::profile::ProfileLevel;
use macon_engine::text::{TextStyle, TextSystem};

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

fn grid(n: usize) -> DisplayList {
    let mut list = DisplayList::new();
    for i in 0..n {
        let (col, row) = ((i % 20) as f32, (i / 20 % 20) as f32);
        let color = Color::rgb(0.2 + 0.03 * col, 0.25, 0.3 + 0.02 * row);
        list.push_rect(RectPrimitive::new(rect(col * 64.0, row * 36.0, 60.0, 32.0), color));
    }
    list
}

fn direct() -> DisplayList {
    let mut list = DisplayList::new();
    for j in 0..4 {
        for i in 0..5 {
            let (x, y) = (220.0 * i as f32, 140.0 * j as f32);
            list.push_rect(RectPrimitive::new(rect(x, y, 400.0, 300.0), Color::WHITE));
            for k in 0..29 {
                let (cx, cy) = (x + 8.0 + 13.0 * k as f32, y + 64.0 + 7.0 * k as f32);
                list.push_rect(RectPrimitive::new(rect(cx, cy, 12.0, 6.0), Color::BLACK));
            }
            let at = Point::new(x + 24.0, y + 24.0);
            let label = format!("Lớp {:02}", j * 5 + i);
            list.push_text(TextPrimitive::new(at, label, Color::BLACK, TextStyle::new(16.0)));
        }
    }
    list
}

fn median(xs: &mut [u64]) -> u64 {
    xs.sort_unstable();
    xs[xs.len() / 2]
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let frames: usize = args[0].parse().expect("số khung");
    let font = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fonts/BeVietnamPro-Regular.ttf"));
    for name in &args[1..] {
        let (list, scale) = match name.as_str() {
            "direct" => (direct(), 1.5),
            "s0" => (grid(400), 1.0),
            n => (grid(n[1..].parse().expect("số hình")), 1.0),
        };
        let mut text = TextSystem::with_font_data(font.to_vec()).expect("font");
        let config = OffscreenConfig::new().with_prefer_software(true).with_profile_level(ProfileLevel::Timings);
        let mut r = OffscreenRenderer::new(config).expect("adapter phần mềm");
        let (mut encode, mut upload, mut wall) = (vec![], vec![], vec![]);
        //PHASES let mut phases: Vec<Vec<u64>> = vec![vec![]; macon_engine::phase::NAMES.len()];
        for i in 0..frames + 10 {
            let started = std::time::Instant::now();
            let image = r.render(&list, Size::new(1280.0, 720.0), scale, Color::WHITE, Some(&mut text));
            let ns = started.elapsed().as_nanos() as u64;
            drop(std::hint::black_box(image.expect("khung")));
            if i >= 10 {
                let stats = r.last_frame_stats();
                wall.push(ns);
                encode.push(stats.encode_ns.expect("encode_ns"));
                upload.push(stats.upload_ns.unwrap_or(0));
                //PHASES for (kept, ns) in phases.iter_mut().zip(macon_engine::phase::take()) { kept.push(ns); }
            }
        }
        let (e, u, w) = (median(&mut encode), median(&mut upload), median(&mut wall));
        println!("PROBE scene={name} encode={e} upload={u} render={w} n={frames} adapter={}", r.adapter_name());
        //PHASES let shown: Vec<String> = phases.iter_mut().zip(macon_engine::phase::NAMES).map(|(v, k)| format!("{k}={}", median(v))).collect();
        //PHASES println!("PHASES scene={name} {}", shown.join(" "));
    }
}
