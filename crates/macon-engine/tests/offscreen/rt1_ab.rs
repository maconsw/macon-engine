//! Ảnh A/B của WP-RT1 (`changes/WP-RT1.md` mục 6, 7.3): vẽ một bộ cảnh và ghi byte RGBA của từng ảnh (hoặc thông
//! báo lỗi của lần vẽ) vào `CARGO_TARGET_TMPDIR/rt1-ab`, mỗi ca một tệp `<ca>.<rộng>x<cao>.rgba` (hoặc
//! `<ca>.err`). Chạy cùng tệp này trên `main` (A) và trên nhánh (B) rồi so `sha256sum` từng tệp: giống từng byte
//! là điều kiện của cổng b2. `#[ignore]`: không khẳng định gì, chỉ ghi. Chạy bằng
//! `cargo test -p macon-engine --test offscreen rt1_ab -- --ignored --nocapture --test-threads=1` rồi
//! `sha256sum target/tmp/rt1-ab/*`.
//!
//! Ngoài cổng A/B, `x4_matches_off_in_every_ab_case` (chạy mặc định) vẽ cùng 82 ca ở `Msaa::X4` và so với `Msaa::Off` trong
//! bộ nhớ (WP-MSAA 6.2); nó không ghi tệp nào và không đổi gì ở hai test `#[ignore]`.
//!
//! Chỉ dùng API công khai.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use macon_engine::Error;
use macon_engine::display_list::{DisplayList, RectPrimitive, TextPrimitive, ViewportPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::graphics::effect::BoxShadow;
use macon_engine::graphics::gradient::{
    GradientStop, LinearGradient, Paint, RadialGradient, Spread,
};
use macon_engine::graphics::msaa::Msaa;
use macon_engine::offscreen::{Image, OffscreenConfig, OffscreenRenderer};
use macon_engine::profile::FrameStats;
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

/// Nơi nhận kết quả từng ca: tên, ảnh hoặc lỗi, và số đo THẬT của đúng khung đó.
type Sink<'a> = &'a mut dyn FnMut(String, Result<Image, Error>, FrameStats);

fn software(retained: bool, msaa: Msaa) -> OffscreenRenderer {
    let config = OffscreenConfig::new()
        .with_prefer_software(true)
        .with_retained_target(retained)
        .with_msaa(msaa);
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

/// 58 ca của `rt1_ab_images`, vẽ ở `msaa`.
fn image_cases(msaa: Msaa, sink: Sink<'_>) {
    let mut shot = |r: &mut OffscreenRenderer,
                    name: String,
                    (list, size): (&DisplayList, Size),
                    scale: f32,
                    clear: Color,
                    text: Option<&mut TextSystem>| {
        let result = r.render(list, size, scale, clear, text);
        sink(name, result, r.last_frame_stats());
    };
    let transparent = Color::new(0.0, 0.0, 0.0, 0.0);
    let mut text = test_text_system();
    let mut r = software(false, msaa);
    for (scale, tag) in SCALES {
        for (name, list, size, clear) in [
            ("shapes", shapes_scene(), SIZE, BACKGROUND),
            ("viewport", viewport_scene(), SIZE, BACKGROUND),
            ("viewport_transparent", viewport_scene(), SIZE, transparent),
            ("profile", profile_scene(), SIZE, BACKGROUND),
            ("text", text_scene(), TEXT_SCENE_SIZE, BACKGROUND),
            ("paint", paint_scene(), Size::new(200.0, 75.0), BACKGROUND),
            ("mixed", mixed_scene(), SIZE, BACKGROUND),
        ] {
            let with_text = matches!(name, "profile" | "text" | "mixed");
            let text = with_text.then_some(&mut text);
            let name = format!("{name}_{tag}");
            shot(&mut r, name, (&list, size), scale, clear, text);
        }
    }
    for m in [0, 1, 15, 16, 20] {
        for (scale, tag) in [(1.0, "1x"), (1.5, "1_5x"), (2.0, "2x")] {
            let name = format!("viewports_m{m}_{tag}");
            shot(&mut r, name, (&viewports(m), AREA), scale, BACKGROUND, None);
        }
    }
    // Atlas glyph tràn giữa khung (chữ trong và ngoài viewport), rồi khung kế vẽ lại cảnh thường.
    let mut flood = TextSystem::with_font_data(super::TEST_FONT.to_vec()).expect("font");
    let mut a = software(false, msaa);
    for (name, list, size) in [
        ("flood_first", flood_scene(), Size::new(800.0, 600.0)),
        ("flood_then_profile", profile_scene(), SIZE),
    ] {
        let text = Some(&mut flood);
        shot(&mut a, name.into(), (&list, size), 1.0, BACKGROUND, text);
    }
    // `R` bật: khung đầu và khung lặp lại đều đi F (E-D3a), có và không viewport.
    let mut f = software(true, msaa);
    for m in [0, 2, 20] {
        for (scale, tag) in [(1.0, "1x"), (1.5, "1_5x")] {
            for frame in ["first", "again"] {
                let name = format!("retained_m{m}_{tag}_{frame}");
                shot(&mut f, name, (&viewports(m), AREA), scale, BACKGROUND, None);
            }
        }
    }
    let mixed = (&mixed_scene(), SIZE);
    let text = Some(&mut text);
    shot(
        &mut f,
        "retained_mixed_1x".into(),
        mixed,
        1.0,
        BACKGROUND,
        text,
    );
}

#[test]
#[ignore = "ảnh A/B của WP-RT1: chạy tay trên main và trên nhánh, so sha256"]
fn rt1_ab_images() {
    image_cases(Msaa::Off, &mut |name, result, _| record(&name, result));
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
/// đặt trước/cắt đã đổi ở b2; ảnh phải giống từng byte). Số đo của mỗi khung đọc ở lần hẹn giờ kế tiếp; lần hẹn giờ sau
/// khung cuối chỉ đọc, không xin khung.
struct Squeeze {
    frames: u32,
    cache: Option<macon_engine::memory::CacheHandle>,
    measured: Arc<Mutex<Measured>>,
}

/// Số đo của ca hạn mức thiếu.
#[derive(Default)]
struct Measured {
    /// `Context::frame_stats` sau từng khung, theo thứ tự khung.
    frames: Vec<FrameStats>,
    /// `Diagnostics::effects_degraded` sau khung mới nhất (cộng dồn).
    degraded: u64,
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
                if self.frames > 0 {
                    let mut measured = self.measured.lock().expect("khoá");
                    measured.frames.push(ctx.frame_stats());
                    measured.degraded = ctx.resource_stats().diagnostics.effects_degraded;
                }
                if self.frames == SQUEEZE_FRAMES {
                    return;
                }
                if self.frames == 12 {
                    self.squeeze(ctx, 3_840);
                }
                ctx.request_redraw();
                ctx.set_timer_after(PERIOD).expect("hẹn giờ");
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

/// Ca hạn mức `macon.viewport_pool` thiếu (PM 2026-12-16, điểm 2 của báo cáo RT1-b phần 1), vẽ ở `msaa`: headless, đồng hồ
/// ảo, 24 khung nhiều viewport, hạn mức ép cắt ở cuối khung và sau sự kiện. Mỗi khung đi kèm số đo của chính nó, kể cả
/// khung cuối. Trả số khung đã hạ xuống 1 mẫu theo `Diagnostics`, đã đối chiếu với tổng của từng khung.
fn short_pool_cases(msaa: Msaa, sink: Sink<'_>) -> u64 {
    use macon_engine::headless::{HeadlessConfig, TimeMode, run};
    let config = HeadlessConfig::new(Size::new(120.0, 40.0))
        .with_time(TimeMode::Virtual)
        .with_duration(Some(std::time::Duration::from_secs(2)))
        .with_prefer_software(true)
        .with_msaa(msaa);
    let measured = Arc::new(Mutex::new(Measured::default()));
    let mut images = Vec::new();
    run(
        config,
        Squeeze {
            frames: 0,
            cache: None,
            measured: Arc::clone(&measured),
        },
        |image| images.push(image.clone()),
    )
    .expect("headless");
    let measured = measured.lock().expect("khoá");
    let count = SQUEEZE_FRAMES as usize;
    assert_eq!(
        (images.len(), measured.frames.len()),
        (count, count),
        "{msaa:?}: số ảnh và số khung có số đo"
    );
    let mut degraded = 0;
    for (frame, (image, stats)) in (1_u64..).zip(images.into_iter().zip(&measured.frames)) {
        // Số đo đúng của khung này, đã đo thật (mức `Counters`), không phải giá trị mặc định.
        assert_eq!(
            (stats.frame_attempt_id, stats.presented_frame_id),
            (frame, Some(frame)),
            "{msaa:?}, khung {frame}: số đo của khung khác"
        );
        assert!(stats.passes > 0, "{msaa:?}, khung {frame}: chưa đo");
        degraded += stats.effects_degraded;
        sink(format!("short_pool_quota_f{frame:02}"), Ok(image), *stats);
    }
    assert_eq!(
        measured.degraded, degraded,
        "{msaa:?}: `Diagnostics` khác tổng của từng khung"
    );
    degraded
}

/// Ghi ảnh từng khung như `rt1_ab_images`; chạy trên `main` và nhánh rồi so `sha256sum`.
#[test]
#[ignore = "ảnh A/B của WP-RT1: chạy tay trên main và trên nhánh, so sha256"]
fn rt1_ab_short_pool_quota() {
    short_pool_cases(Msaa::Off, &mut |name, result, _| record(&name, result));
}

/// Mã 8 bit của texel đích (sRGB, màu đã nhân alpha ở không gian tuyến tính) đã cho ra kênh `code` với alpha `alpha` trong
/// ảnh đọc về. Ảnh chia alpha nên giãn mã ra: làm tròn ở đây trả lại đúng mã texel.
fn texel_code(code: u8, alpha: u8) -> u8 {
    let c = f64::from(code) / 255.0;
    let linear = if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    };
    let premultiplied = linear * f64::from(alpha) / 255.0;
    let encoded = if premultiplied <= 0.003_130_8 {
        premultiplied * 12.92
    } else {
        1.055 * premultiplied.powf(1.0 / 2.4) - 0.055
    };
    (encoded * 255.0).round() as u8
}

/// Hai pixel có do hai texel lệch nhau tối đa MỘT mã mỗi kênh không (WP-MSAA 6.2). Nền đục: đúng bằng lệch tối đa 1/255
/// trong ảnh. Nền trong suốt: một mã texel thành nhiều mã trong ảnh.
fn one_texel_code_apart(a: [u8; 4], b: [u8; 4]) -> bool {
    a[3].abs_diff(b[3]) <= 1
        && (0..3).all(|c| texel_code(a[c], a[3]).abs_diff(texel_code(b[c], b[3])) <= 1)
}

/// Phép so đúng ở các ca tính tay (WP-MSAA 2.4: texel 161 và 160 với alpha 186 ra 186 và 184 trong ảnh).
#[test]
fn one_texel_code_is_the_unit_of_the_x4_comparison() {
    assert_eq!((texel_code(186, 186), texel_code(184, 186)), (161, 160));
    assert!(one_texel_code_apart(
        [61, 186, 157, 186],
        [61, 184, 157, 186]
    ));
    assert!(!one_texel_code_apart(
        [61, 186, 157, 186],
        [61, 182, 157, 186]
    ));
    assert!(one_texel_code_apart([10, 20, 30, 255], [10, 21, 30, 255]));
    assert!(!one_texel_code_apart([10, 20, 30, 255], [10, 22, 30, 255]));
    assert!(!one_texel_code_apart([0, 0, 0, 200], [0, 0, 0, 202]));
}

/// WP-MSAA 6.2: cùng 82 ca, `X4` so với `Off` trên cùng adapter: cùng kết quả (ảnh cùng cỡ hoặc cùng lỗi), mỗi pixel lệch
/// tối đa một mã ở texel của đích, và cùng số pass, lượt vẽ, byte instance. Không khung nào bị hạ: hạn mức thiếu của
/// `macon.viewport_pool` chỉ quyết texture nào được giữ qua khung, không quyết số mẫu.
#[test]
fn x4_matches_off_in_every_ab_case() {
    let _watchdog = super::common::watchdog!(300);
    if super::renderer(true).is_none() {
        return;
    }
    let collect = |msaa| {
        let mut cases = Vec::new();
        let mut sink = |name: String, result, stats| cases.push((name, result, stats));
        image_cases(msaa, &mut sink);
        let degraded = short_pool_cases(msaa, &mut sink);
        (cases, degraded)
    };
    let ((off, off_degraded), (x4, x4_degraded)) = (collect(Msaa::Off), collect(Msaa::X4));
    assert_eq!((off.len(), x4.len()), (82, 82), "số ca");
    // Khung headless cuối cùng không có khung nào sau nó để lộ việc hạ mẫu qua bộ đếm cộng dồn: kiểm riêng.
    for (cases, msaa) in [(&off, Msaa::Off), (&x4, Msaa::X4)] {
        let (name, _, last) = &cases[81];
        assert_eq!(
            (name.as_str(), last.effects_degraded),
            ("short_pool_quota_f24", 0),
            "{msaa:?}: khung headless cuối bị hạ"
        );
    }
    let (mut equal, mut differing, mut worst) = (0, 0, 0);
    let (mut passes, mut batches, mut instance_bytes) = (0_u64, 0_u64, 0_u64);
    for ((name, a, off_stats), (x4_name, b, x4_stats)) in off.iter().zip(&x4) {
        assert_eq!(name, x4_name);
        let counts = |s: &FrameStats| (s.passes, s.batches, s.instance_bytes, s.render_path);
        assert_eq!(counts(off_stats), counts(x4_stats), "{name}");
        assert_eq!(x4_stats.effects_degraded, 0, "{name}: phải vẽ ở 4 mẫu");
        passes += u64::from(x4_stats.passes);
        batches += x4_stats.batches;
        instance_bytes += x4_stats.instance_bytes;
        let (a, b) = match (a, b) {
            (Ok(a), Ok(b)) => (a, b),
            (a, b) => {
                assert_eq!(a, b, "{name}: cùng lỗi");
                equal += 1;
                continue;
            }
        };
        assert_eq!((a.width, a.height), (b.width, b.height), "{name}");
        equal += usize::from(a == b);
        let pixels = |image: &Image| image.rgba.as_chunks::<4>().0.to_vec();
        for (i, (p, q)) in pixels(a).into_iter().zip(pixels(b)).enumerate() {
            if p == q {
                continue;
            }
            assert!(
                one_texel_code_apart(p, q),
                "{name}: pixel {i} lệch hơn một mã texel: Off {p:?}, X4 {q:?}"
            );
            differing += 1;
            worst = (0..4).fold(worst, |w, c| w.max(p[c].abs_diff(q[c])));
        }
    }
    println!(
        "MEASURED msaa b6 ab x4-vs-off cases=82 equal={equal} differing_pixels={differing} \
         max_image_diff={worst} passes={passes} batches={batches} instance_bytes={instance_bytes} \
         short_pool_degraded={x4_degraded}"
    );
    assert_eq!((off_degraded, x4_degraded), (0, 0), "không khung nào hạ");
}

/// `Msaa::Auto` trên mọi khung A/B (WP-PATH b5, I-P1): không khung nào có path nên mọi pass vẽ 1 mẫu như `Off`; 82/82 ảnh
/// giống `Off` từng byte, cùng bộ đếm công việc (pass, lượt, byte instance, buffer tạo mới, đường của `R`), không khung nào
/// hạ mẫu (không pass nào xin attachment). Buffer tạo mới không phụ thuộc đồng hồ: buffer instance được tạo mới mỗi khung
/// theo byte của từng lớp. Texture tạo mới và byte giữ KHÔNG so ở đây: `render` dùng đồng hồ thật và ô rảnh của pool hết
/// tuổi sau `T_IDLE`, nên chúng phụ thuộc thời gian giữa hai khung (đối chứng `Off` ↔ `Off` của pathb5-fix1: chèn 1,1 s sau
/// `viewports_m15_1x` thì `viewports_m15_2x` tạo 15 texture thay vì 14). Hai bộ đếm đó, số submit và pipeline được so trên
/// đồng hồ ảo ở `offscreen::path_msaa_tests::auto_path_free_counters_equal_off_on_a_virtual_clock`.
#[test]
fn auto_path_free_frames_equal_off() {
    let _watchdog = super::common::watchdog!(300);
    if super::renderer(true).is_none() {
        return;
    }
    let collect = |msaa| {
        let mut cases = Vec::new();
        let mut sink = |name: String, result, stats| cases.push((name, result, stats));
        image_cases(msaa, &mut sink);
        let degraded = short_pool_cases(msaa, &mut sink);
        (cases, degraded)
    };
    let ((off, off_degraded), (auto, auto_degraded)) = (collect(Msaa::Off), collect(Msaa::Auto));
    assert_eq!((off.len(), auto.len()), (82, 82), "số ca");
    let mut equal = 0;
    for ((name, a, off_stats), (auto_name, b, auto_stats)) in off.iter().zip(&auto) {
        assert_eq!(name, auto_name);
        let counts = |s: &FrameStats| {
            (
                s.passes,
                s.batches,
                s.instance_bytes,
                s.buffers_created,
                s.render_path,
            )
        };
        assert_eq!(counts(off_stats), counts(auto_stats), "{name}");
        assert_eq!(auto_stats.effects_degraded, 0, "{name}: không hạ mẫu");
        assert_eq!(a, b, "{name}: Auto khác Off");
        equal += 1;
    }
    println!("MEASURED path b5 ab auto-vs-off cases=82 equal={equal}");
    assert_eq!((off_degraded, auto_degraded), (0, 0), "không khung nào hạ");
}
