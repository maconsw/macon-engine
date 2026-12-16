//! Ảnh A/B của WP-RT1 (`changes/WP-RT1.md` mục 6, 7.3): vẽ một bộ cảnh và ghi byte RGBA của từng ảnh (hoặc thông
//! báo lỗi của lần vẽ) vào `CARGO_TARGET_TMPDIR/rt1-ab`, mỗi ca một tệp `<ca>.<rộng>x<cao>.rgba` (hoặc
//! `<ca>.err`). Chạy cùng tệp này trên `main` (A) và trên nhánh (B) rồi so `sha256sum` từng tệp: giống từng byte
//! là điều kiện của cổng b2. `#[ignore]`: không khẳng định gì, chỉ ghi. Chạy bằng
//! `cargo test -p macon-engine --test offscreen rt1_ab -- --ignored --nocapture --test-threads=1` rồi
//! `sha256sum target/tmp/rt1-ab/*`.
//!
//! Chỉ dùng API công khai, để cùng một tệp biên dịch được trên cả hai cây.

use std::path::{Path, PathBuf};

use macon_engine::Error;
use macon_engine::display_list::{DisplayList, RectPrimitive, TextPrimitive, ViewportPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::graphics::effect::BoxShadow;
use macon_engine::graphics::gradient::{
    GradientStop, LinearGradient, Paint, RadialGradient, Spread,
};
use macon_engine::offscreen::{Image, OffscreenConfig, OffscreenRenderer};
use macon_engine::text::{TextStyle, TextSystem};

use super::{
    BACKGROUND, SIZE, TEXT_SCENE_SIZE, profile_scene, shapes_scene, test_text_system, text_scene,
    viewport_scene,
};

/// Vùng của cảnh nhiều viewport (cảnh của `rt1_baseline.rs`).
const AREA: Size = Size::new(320.0, 80.0);
const SCALES: [(f32, &str); 4] = [(1.0, "1x"), (1.25, "1_25x"), (1.5, "1_5x"), (2.0, "2x")];

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

fn out_dir() -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("rt1-ab");
    std::fs::create_dir_all(&dir).expect("tạo thư mục rt1-ab");
    dir
}

/// Ghi kết quả một ca: byte RGBA của ảnh, hoặc thông báo lỗi.
fn record(name: &str, result: Result<Image, Error>) {
    let dir = out_dir();
    match result {
        Ok(image) => {
            let file = dir.join(format!("{name}.{}x{}.rgba", image.width, image.height));
            std::fs::write(&file, &image.rgba).expect("ghi ảnh");
            println!(
                "MEASURED rt1 ab case={name} width={} height={}",
                image.width, image.height
            );
        }
        Err(e) => {
            std::fs::write(dir.join(format!("{name}.err")), e.to_string()).expect("ghi lỗi");
            println!("MEASURED rt1 ab case={name} error={e}");
        }
    }
}

fn software(retained: bool) -> OffscreenRenderer {
    let config = OffscreenConfig::new()
        .with_prefer_software(true)
        .with_retained_target(retained);
    let r = OffscreenRenderer::new(config).expect("bộ vẽ phần mềm");
    println!(
        "MEASURED rt1 ab adapter retained={retained} name={}",
        r.adapter_name()
    );
    r
}

/// `m` viewport 12×12 dp xếp hàng, mỗi cái chứa một hình, cộng một hình UI (cảnh của `rt1_baseline.rs`).
fn viewports(m: usize) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        rect(0.0, 60.0, 30.0, 10.0),
        Color::WHITE,
    ));
    for i in 0..m {
        let mut content = DisplayList::new();
        content.push_rect(RectPrimitive::new(
            rect(2.0, 2.0, 6.0, 6.0),
            Color::rgb(1.0, 0.0, 0.0),
        ));
        let (x, y) = ((i % 20) as f32 * 15.0, (i / 20) as f32 * 15.0);
        list.push_viewport(ViewportPrimitive::new(
            rect(x, y, 12.0, 12.0),
            Color::rgb(0.0, 0.0, 1.0),
            content,
        ));
    }
    list
}

fn stop(offset: f32, color: Color) -> GradientStop {
    GradientStop::new(offset, color)
}

/// Hai hình gradient (tuyến tính, toả tròn), một hình có bóng ngoài và bóng trong; cả bộ lặp lại trong một
/// viewport.
fn paint_scene() -> DisplayList {
    let shapes = |dx: f32| {
        let mut list = DisplayList::new();
        let linear = LinearGradient::new(
            Point::new(dx + 4.0, 0.0),
            Point::new(dx + 44.0, 0.0),
            vec![
                stop(0.0, Color::rgb(1.0, 0.0, 0.0)),
                stop(1.0, Color::rgb(0.0, 0.0, 1.0)),
            ],
            Spread::Clamp,
        )
        .expect("linear");
        list.push_rect(
            RectPrimitive::new(rect(dx + 4.0, 4.0, 40.0, 20.0), Color::WHITE)
                .with_paint(Paint::Linear(linear)),
        );
        let radial = RadialGradient::new(
            Point::new(dx + 70.0, 14.0),
            12.0,
            vec![
                stop(0.0, Color::WHITE),
                stop(0.5, Color::new(0.0, 1.0, 0.0, 0.5)),
                stop(1.0, Color::rgb(0.0, 0.0, 0.0)),
            ],
            Spread::Reflect,
        )
        .expect("radial");
        list.push_rect(
            RectPrimitive::new(rect(dx + 52.0, 4.0, 36.0, 20.0), Color::WHITE)
                .rounded(6.0)
                .with_paint(Paint::Radial(radial)),
        );
        list.push_rect(
            RectPrimitive::new(rect(dx + 10.0, 32.0, 30.0, 16.0), Color::rgb(0.9, 0.9, 0.2))
                .rounded(4.0)
                .with_shadow(BoxShadow::new(
                    Point::new(3.0, 3.0),
                    2.5,
                    Color::new(0.0, 0.0, 0.0, 0.6),
                ))
                .with_inner_shadow(BoxShadow::new(
                    Point::new(-1.0, 1.0),
                    1.5,
                    Color::new(1.0, 0.0, 1.0, 0.5),
                )),
        );
        list
    };
    let mut list = shapes(0.0);
    list.push_viewport(ViewportPrimitive::new(
        rect(100.0, 2.0, 96.0, 56.0),
        Color::rgb(0.2, 0.2, 0.3),
        shapes(0.0),
    ));
    list
}

/// Viewport có chữ (font thử nhúng), chữ ngoài viewport, viewport lồng (bị bỏ), viewport cỡ 0 (bị bỏ) và
/// viewport tràn ra ngoài đích.
fn mixed_scene() -> DisplayList {
    let mut content = DisplayList::new();
    content.push_text(TextPrimitive::new(
        Point::new(4.0, 4.0),
        "Đặng",
        Color::WHITE,
        TextStyle::new(20.0),
    ));
    let mut nested = DisplayList::new();
    nested.push_rect(RectPrimitive::new(
        rect(0.0, 0.0, 8.0, 8.0),
        Color::rgb(1.0, 1.0, 0.0),
    ));
    content.push_viewport(ViewportPrimitive::new(
        rect(60.0, 4.0, 10.0, 10.0),
        Color::rgb(0.0, 1.0, 1.0),
        nested,
    ));
    let mut list = DisplayList::new();
    list.push_text(TextPrimitive::new(
        Point::new(2.0, 40.0),
        "Xin chào Việt Nam",
        Color::rgb(1.0, 0.8, 0.2),
        TextStyle::new(14.0),
    ));
    list.push_viewport(ViewportPrimitive::new(
        rect(10.0, 4.0, 90.0, 30.0),
        Color::BLACK,
        content,
    ));
    list.push_viewport(ViewportPrimitive::new(
        rect(110.0, 4.0, 0.0, 20.0),
        Color::WHITE,
        DisplayList::new(),
    ));
    let mut edge = DisplayList::new();
    edge.push_rect(RectPrimitive::new(
        rect(2.0, 2.0, 30.0, 30.0),
        Color::rgb(0.0, 1.0, 0.0),
    ));
    list.push_viewport(ViewportPrimitive::new(
        rect(140.0, 30.0, 40.0, 40.0),
        Color::rgb(0.5, 0.0, 0.5),
        edge,
    ));
    list
}

/// Nhiều ký tự lớn trong một viewport và ngoài viewport: atlas glyph tràn (cảnh `atlas_flood_scene`).
fn flood_scene() -> DisplayList {
    let chars: String = ('\u{20}'..='\u{24F}')
        .chain('\u{370}'..='\u{4FF}')
        .filter(|c| !c.is_control())
        .collect();
    let mut content = DisplayList::new();
    content.push_text(TextPrimitive::new(
        Point::new(0.0, 0.0),
        chars.clone(),
        Color::WHITE,
        TextStyle::new(120.0).with_max_width(780.0),
    ));
    let mut list = DisplayList::new();
    list.push_viewport(ViewportPrimitive::new(
        rect(0.0, 0.0, 80.0, 60.0),
        Color::BLACK,
        content,
    ));
    list.push_text(TextPrimitive::new(
        Point::new(0.0, 0.0),
        chars,
        Color::WHITE,
        TextStyle::new(160.0).with_max_width(780.0),
    ));
    list
}

#[test]
#[ignore = "ảnh A/B của WP-RT1: chạy tay trên main và trên nhánh, so sha256"]
fn rt1_ab_images() {
    let mut text = test_text_system();
    let mut r = software(false);
    for (scale, tag) in SCALES {
        record(
            &format!("shapes_{tag}"),
            r.render(&shapes_scene(), SIZE, scale, BACKGROUND, None),
        );
        record(
            &format!("viewport_{tag}"),
            r.render(&viewport_scene(), SIZE, scale, BACKGROUND, None),
        );
        record(
            &format!("viewport_transparent_{tag}"),
            r.render(
                &viewport_scene(),
                SIZE,
                scale,
                Color::new(0.0, 0.0, 0.0, 0.0),
                None,
            ),
        );
        record(
            &format!("profile_{tag}"),
            r.render(&profile_scene(), SIZE, scale, BACKGROUND, Some(&mut text)),
        );
        record(
            &format!("text_{tag}"),
            r.render(
                &text_scene(),
                TEXT_SCENE_SIZE,
                scale,
                BACKGROUND,
                Some(&mut text),
            ),
        );
        record(
            &format!("paint_{tag}"),
            r.render(
                &paint_scene(),
                Size::new(200.0, 75.0),
                scale,
                BACKGROUND,
                None,
            ),
        );
        record(
            &format!("mixed_{tag}"),
            r.render(&mixed_scene(), SIZE, scale, BACKGROUND, Some(&mut text)),
        );
    }
    for m in [0, 1, 15, 16, 20] {
        for (scale, tag) in [(1.0, "1x"), (1.5, "1_5x"), (2.0, "2x")] {
            record(
                &format!("viewports_m{m}_{tag}"),
                r.render(&viewports(m), AREA, scale, BACKGROUND, None),
            );
        }
    }
    // Atlas glyph tràn giữa khung (chữ trong và ngoài viewport), rồi khung kế vẽ lại cảnh thường.
    let mut flood = TextSystem::with_font_data(super::TEST_FONT.to_vec()).expect("font");
    let mut a = software(false);
    record(
        "flood_first",
        a.render(
            &flood_scene(),
            Size::new(800.0, 600.0),
            1.0,
            BACKGROUND,
            Some(&mut flood),
        ),
    );
    record(
        "flood_then_profile",
        a.render(&profile_scene(), SIZE, 1.0, BACKGROUND, Some(&mut flood)),
    );
    // `R` bật: khung đầu và khung lặp lại đều đi F (E-D3a), có và không viewport.
    let mut f = software(true);
    for m in [0, 2, 20] {
        for (scale, tag) in [(1.0, "1x"), (1.5, "1_5x")] {
            for frame in ["first", "again"] {
                record(
                    &format!("retained_m{m}_{tag}_{frame}"),
                    f.render(&viewports(m), AREA, scale, BACKGROUND, None),
                );
            }
        }
    }
    record(
        "retained_mixed_1x",
        f.render(&mixed_scene(), SIZE, 1.0, BACKGROUND, Some(&mut text)),
    );
}
