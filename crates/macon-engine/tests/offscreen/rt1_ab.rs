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

/// Hạn mức `GpuLayer` của hồ sơ mặc định (`Balanced`): 64 MiB.
const GPU_LAYER_LIMIT: u64 = 64 << 20;
/// Số khung của ca hạn mức pool thiếu.
const SQUEEZE_FRAMES: u32 = 24;

/// Khung `frame` (1-based) của ca hạn mức thiếu: nền xám, rồi viewport cỡ A (20×20 dp), B (24×20), C (28×20)
/// theo chu kỳ 4 khung như `targets::tests::short_quota_frames` (A B C, A B C, B C, C A); nội dung đổi màu
/// theo khung.
fn squeeze_scene(frame: u32) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        rect(0.0, 0.0, 120.0, 40.0),
        Color::rgb(0.5, 0.5, 0.5),
    ));
    let sizes: &[f32] = match (frame - 1) % 4 {
        0 | 1 => &[20.0, 24.0, 28.0],
        2 => &[24.0, 28.0],
        _ => &[28.0, 20.0],
    };
    let mut x = 2.0;
    for &w in sizes {
        let mut content = DisplayList::new();
        content.push_rect(RectPrimitive::new(
            rect(2.0, 2.0, w - 4.0, 8.0),
            Color::rgb(
                (frame % 5) as f32 / 4.0,
                0.0,
                1.0 - (frame % 3) as f32 / 2.0,
            ),
        ));
        list.push_viewport(ViewportPrimitive::new(
            rect(x, 4.0, w, 20.0),
            Color::rgb(0.0, 0.0, 1.0),
            content,
        ));
        x += w + 4.0;
    }
    list
}

/// App của ca hạn mức thiếu: đăng ký một cache `GpuLayer` có sàn `64 MiB − 8.000` để hạn mức của
/// `macon.viewport_pool` còn 4.000 B (phần dư 8.000 chia đôi theo trọng số), giữ được hai trong ba texture; trước
/// khung 13 đăng ký lại với sàn `64 MiB − 3.840` (hạn mức pool 1.920: một texture) để runner cắt pool sau sự kiện.
/// Mỗi khung in số texture viewport đã tạo, đang giữ và hạn mức (số texture được phép khác giữa A và B: thứ tự
/// đặt trước/cắt đã đổi ở b2; ảnh phải giống từng byte).
struct Squeeze {
    frames: u32,
    cache: Option<macon_engine::memory::CacheHandle>,
}

impl Squeeze {
    fn squeeze(&mut self, ctx: &mut macon_engine::platform::Context, room: u64) {
        use macon_engine::memory::{CacheDesc, CacheKind};
        if let Some(old) = self.cache.take() {
            ctx.unregister_cache(old).expect("hủy cache ép");
        }
        let desc = CacheDesc::new("rt1.squeeze", CacheKind::GpuLayer)
            .with_min_bytes(GPU_LAYER_LIMIT - room);
        self.cache = Some(ctx.register_cache(desc).expect("cache ép"));
    }
}

impl macon_engine::platform::App for Squeeze {
    fn event(
        &mut self,
        event: macon_engine::platform::PlatformEvent,
        ctx: &mut macon_engine::platform::Context,
    ) {
        use macon_engine::platform::PlatformEvent;
        const PERIOD: std::time::Duration = std::time::Duration::from_millis(16);
        match event {
            PlatformEvent::Resized { .. } => {
                if self.cache.is_none() {
                    self.squeeze(ctx, 8_000);
                    ctx.set_timer_after(PERIOD).expect("hẹn giờ");
                }
            }
            PlatformEvent::Timer(_) => {
                if self.frames == 12 {
                    self.squeeze(ctx, 3_840);
                }
                ctx.request_redraw();
                if self.frames + 1 < SQUEEZE_FRAMES {
                    ctx.set_timer_after(PERIOD).expect("hẹn giờ");
                }
            }
            PlatformEvent::RedrawRequested => {
                self.frames += 1;
                let stats = ctx.resource_stats();
                let memory = ctx.memory_stats();
                let pool = memory.cache("macon.viewport_pool", 0);
                println!(
                    "MEASURED rt1 ab short_pool_quota frame={} viewport_textures={} \
                     viewport_textures_created={} pool_held={:?} pool_quota={:?}",
                    self.frames,
                    stats.viewport_textures,
                    stats.viewport_textures_created,
                    pool.map(|c| c.held),
                    pool.map(|c| c.quota)
                );
                ctx.draw(squeeze_scene(self.frames));
            }
            _ => {}
        }
    }
}

/// Ca hạn mức `macon.viewport_pool` thiếu (PM 2026-12-16, điểm 2 của báo cáo RT1-b phần 1): headless, đồng hồ
/// ảo, 24 khung nhiều viewport, hạn mức ép cắt ở cuối khung và sau sự kiện. Ghi ảnh từng khung như
/// `rt1_ab_images`; chạy trên `main` và nhánh rồi so `sha256sum`.
#[test]
#[ignore = "ảnh A/B của WP-RT1: chạy tay trên main và trên nhánh, so sha256"]
fn rt1_ab_short_pool_quota() {
    use macon_engine::headless::{HeadlessConfig, TimeMode, run};
    let config = HeadlessConfig::new(Size::new(120.0, 40.0))
        .with_time(TimeMode::Virtual)
        .with_duration(Some(std::time::Duration::from_secs(2)))
        .with_prefer_software(true);
    let mut frame = 0;
    run(
        config,
        Squeeze {
            frames: 0,
            cache: None,
        },
        |image| {
            frame += 1;
            record(&format!("short_pool_quota_f{frame:02}"), Ok(image.clone()));
        },
    )
    .expect("headless");
    assert_eq!(frame, SQUEEZE_FRAMES, "số khung");
}
