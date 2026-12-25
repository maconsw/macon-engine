//! Texture rảnh của pool không bao giờ làm bỏ nội dung: khi ngân sách GPU thiếu, bộ vẽ thả chúng trước khi bỏ hình, chữ,
//! bóng, gradient, path, ảnh, clip hay viewport nào, ở mọi mức MSAA. Vì vậy khung chỉ phụ thuộc list, cỡ và ngân sách, không
//! phụ thuộc lịch sử: bộ vẽ đã dùng vẽ và đếm như bộ vẽ mới tạo cùng ngân sách.
//!
//! Trần của mỗi ca tính từ nhu cầu đo ở một bộ vẽ `Off` không giới hạn, không gọi phép nhận chỗ của engine. Phần cửa sổ:
//! `gpu/window_msaa_tests.rs`.

use super::msaa_budget_tests::{
    EMOJI, QUAD, Rng, SIZE, attachment_bytes, draw, fixed_bytes, image, rects, target_bytes, text,
    viewport, with,
};
use super::*;
use crate::display_list::{
    ClipGroup, ClipShape, ImagePrimitive, PathPrimitive, RectPrimitive, TextPrimitive,
    ViewportPrimitive,
};
use crate::geometry::{Point, Rect};
use crate::gpu::damage_tests::FONT;
use crate::graphics::effect::BoxShadow;
use crate::graphics::gradient::{GradientStop, LinearGradient, Spread};
use crate::graphics::path::{FillRule, PathBuilder};
use crate::resource::Diagnostics;
use crate::text::TextStyle;

fn renderer(msaa: Msaa, retained: bool) -> Option<OffscreenRenderer> {
    let config = OffscreenConfig::new()
        .with_prefer_software(true)
        .with_retained_target(retained)
        .with_msaa(msaa);
    match OffscreenRenderer::new(config) {
        Ok(renderer) => Some(renderer),
        Err(e @ Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
            eprintln!("SKIPPED: {e}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

/// Bộ vẽ cùng hệ chữ và một texture 2 × 2 của ứng dụng.
struct Bench {
    r: OffscreenRenderer,
    text: TextSystem,
    texture: TextureHandle,
}

impl Bench {
    fn new(msaa: Msaa, retained: bool, font: &[u8]) -> Option<Self> {
        let mut r = renderer(msaa, retained)?;
        let texels = DecodedImage::from_rgba8(2, 2, vec![200; 16]).expect("ảnh thử");
        let texture = r.create_texture(&texels).expect("texture");
        let text = TextSystem::with_font_data(font.to_vec()).expect("font thử");
        Some(Self { r, text, texture })
    }

    fn draw(&mut self, scene: &Scene, size: (u32, u32)) -> Seen {
        let before = counts(&self.r.resource_stats().diagnostics);
        let (result, work) = draw(&mut self.r, &scene(self.texture), size, &mut self.text);
        let after = counts(&self.r.resource_stats().diagnostics);
        Seen {
            image: result.map_err(|e| e.to_string()),
            dropped: std::array::from_fn(|i| after[i] - before[i]),
            instance_bytes: work.instance_bytes,
        }
    }

    /// Bỏ mọi texture rảnh: pool như của bộ vẽ mới.
    fn forget(&mut self) {
        self.r.gpu.release_idle_viewports();
    }

    /// Byte GPU mà `scene` cần khi không có gì thừa: phần giữ cố định, đích, instance và texture viewport.
    fn need(&mut self, scene: &Scene, size: (u32, u32)) -> u64 {
        self.forget();
        let seen = self.draw(scene, size);
        assert_eq!(seen.dropped, [0; 10], "ngân sách rộng mà vẫn bỏ");
        assert!(seen.image.is_ok(), "{:?}", seen.image.err());
        fixed_bytes(&self.r) + target_bytes(size) + seen.instance_bytes + self.r.gpu.pool_bytes().1
    }
}

/// Cảnh dựng cho một bộ vẽ: nhận texture của chính bộ vẽ đó.
type Scene = dyn Fn(TextureHandle) -> DisplayList;

/// Kết quả thấy được của một lần vẽ.
struct Seen {
    image: Result<Image, String>,
    dropped: [u64; 10],
    instance_bytes: u64,
}

/// Mọi bộ đếm "bỏ hay lùi" của `Diagnostics`.
fn counts(d: &Diagnostics) -> [u64; 10] {
    [
        d.over_budget,
        d.rects_dropped,
        d.glyphs_dropped,
        d.texts_skipped,
        d.viewports_skipped,
        d.effects_skipped,
        d.effects_degraded,
        d.paths_dropped,
        d.paths_deferred,
        d.images_skipped,
    ]
}

/// Bộ vẽ đã dùng (`used`) thấy đúng như bộ vẽ không có lịch sử (`fresh`).
fn assert_same(used: &Seen, fresh: &Seen, what: &str) {
    assert_eq!(
        (used.image.is_ok(), used.dropped, used.instance_bytes),
        (fresh.image.is_ok(), fresh.dropped, fresh.instance_bytes),
        "{what}: (vẽ được, bộ đếm, byte instance) của bộ vẽ đã dùng và bộ vẽ mới; lỗi {:?}",
        used.image.as_ref().err()
    );
    if let (Ok(a), Ok(b)) = (&used.image, &fresh.image) {
        assert_eq!(a.max_channel_diff(b), Some(0), "{what}: ảnh");
    }
}

fn at(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

fn gradient() -> LinearGradient {
    let stops = vec![
        GradientStop::new(0.0, Color::BLACK),
        GradientStop::new(1.0, Color::WHITE),
    ];
    LinearGradient::new(
        Point::new(0.0, 0.0),
        Point::new(20.0, 0.0),
        stops,
        Spread::Clamp,
    )
    .expect("gradient")
}

/// Loại primitive của [`push`]; 0 là hình đặc.
const TEXT: u64 = 1;
const SHADOW: u64 = 2;
const GRADIENT: u64 = 3;
const PATH: u64 = 4;
const PATH_GRADIENT: u64 = 5;
const IMAGE: u64 = 6;
const CLIP: u64 = 7;
const VIEWPORT: u64 = 8;
const KINDS: u64 = 9;

/// Thêm một primitive loại `kind`, cỡ `s` dp, ở `(x, y)`.
fn push(list: &mut DisplayList, kind: u64, (x, y, s): (f32, f32, f32), texture: TextureHandle) {
    let rect = RectPrimitive::new(at(x, y, s, s), Color::rgb(0.9, 0.4, 0.2)).rounded(1.5);
    let path = || {
        let mut path = PathBuilder::new();
        path.move_to(Point::new(0.0, 0.0))
            .line_to(Point::new(s, 0.0))
            .line_to(Point::new(s / 2.0, s))
            .close();
        PathPrimitive::fill(
            path.finish().expect("path"),
            FillRule::NonZero,
            Color::rgb(0.2, 0.8, 0.4),
        )
        .with_offset(Point::new(x, y))
    };
    match kind {
        TEXT => list.push_text(TextPrimitive::new(
            Point::new(x, y),
            "ĐaHồ",
            Color::WHITE,
            TextStyle::new(12.0),
        )),
        SHADOW => list.push_rect(
            rect.with_shadow(BoxShadow::css(1.0, 2.0, 4.0, 0.0, Color::BLACK))
                .with_inner_shadow(BoxShadow::css(0.0, 1.0, 2.0, 0.0, Color::WHITE)),
        ),
        GRADIENT => list.push_rect(rect.with_paint(gradient())),
        PATH => list.push_path(path()),
        PATH_GRADIENT => list.push_path(path().with_paint(gradient())),
        IMAGE => list.push_image(ImagePrimitive::new(texture, at(x, y, s, s))),
        CLIP => {
            let mut content = DisplayList::new();
            content.push_rect(rect);
            let shape = ClipShape::rounded_rect(at(x, y, s, s), 3.0);
            list.push_clip(ClipGroup::new(shape, content).expect("clip"));
        }
        VIEWPORT => {
            let mut content = DisplayList::new();
            content.push_rect(RectPrimitive::new(at(1.0, 1.0, 4.0, 4.0), Color::WHITE));
            let blue = Color::rgb(0.0, 0.0, 1.0);
            list.push_viewport(ViewportPrimitive::new(at(x, y, s, s), blue, content));
        }
        _ => list.push_rect(rect),
    }
}

/// Texture viewport rảnh chiếm hết chỗ mà nội dung khung cần: nó nhường, không gì bị bỏ. Từng loại nội dung một, trần đúng
/// bằng nhu cầu của khung (bộ vẽ mới vừa khít), texture rảnh to nhất mà lần kiểm đích đầu khung còn cho qua. Khung sau, khi
/// không còn texture rảnh nào, vẽ y như vậy.
#[test]
fn idle_viewports_yield_before_anything_is_dropped() {
    let _watchdog = crate::gpu::test_watchdog();
    let one = |kind| -> Box<Scene> {
        Box::new(move |texture| {
            let mut list = DisplayList::new();
            push(&mut list, kind, (10.0, 10.0, 24.0), texture);
            list
        })
    };
    let cases: [(&str, &[u8], Box<Scene>); 11] = [
        ("nhiều hình", FONT, Box::new(|_| rects(600))),
        ("chữ dài", FONT, Box::new(|_| text(&"Đ".repeat(400)))),
        ("chữ màu", EMOJI, Box::new(|_| text("😀😀"))),
        ("chữ", FONT, one(TEXT)),
        ("bóng", FONT, one(SHADOW)),
        ("gradient", FONT, one(GRADIENT)),
        ("path", FONT, one(PATH)),
        ("path gradient", FONT, one(PATH_GRADIENT)),
        ("ảnh", FONT, one(IMAGE)),
        ("clip bo góc", FONT, one(CLIP)),
        ("viewport", FONT, one(VIEWPORT)),
    ];
    for (name, font, scene) in &cases {
        let Some(mut free) = Bench::new(Msaa::Off, false, font) else {
            return;
        };
        let need = free.need(scene, SIZE);
        for msaa in [Msaa::Off, Msaa::X4, Msaa::Auto] {
            let what = format!("{name}, {msaa:?}");
            let (Some(mut used), Some(mut fresh)) =
                (Bench::new(msaa, false, font), Bench::new(msaa, false, font))
            else {
                return;
            };
            // Texture rảnh `w × h`: nhiều byte nhất mà phần giữ, đích và nó còn vừa trần, nên đầu khung không ai thả nó.
            let room = need - fixed_bytes(&used.r) - target_bytes(SIZE);
            let pixels = (room / 4) as u32;
            let (w, h) = (pixels.min(150), (pixels / 150).clamp(1, 80));
            used.r.gpu.set_msaa(Msaa::Off);
            image(
                draw(&mut used.r, &viewport((w, h)), SIZE, &mut used.text).0,
                &what,
            );
            used.r.gpu.set_msaa(msaa);
            let idle = u64::from(w) * u64::from(h) * 4;
            assert_eq!(used.r.gpu.pool_bytes().1, idle, "{what}: texture rảnh");
            assert!(idle > 0 && idle <= room, "{what}: ca rỗng");
            for bench in [&mut used, &mut fresh] {
                bench.r.set_budget(ResourceBudget::new(need, u64::MAX));
            }
            for frame in 1..=2 {
                let (a, b) = (used.draw(scene, SIZE), fresh.draw(scene, SIZE));
                let what = format!("{what}, khung {frame}");
                assert!(b.image.is_ok(), "{what}: bộ vẽ mới: {:?}", b.image.err());
                assert_same(&a, &b, &what);
            }
        }
    }
}

/// Hình không vừa dù mọi texture rảnh đã thả: bị bỏ như ở bộ vẽ mới, và pool chỉ bị duyệt MỘT lần, không một lần mỗi hình bị
/// bỏ. Khung đủ ngân sách không duyệt pool.
#[test]
fn a_frame_that_stays_short_scans_the_pool_once() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut used) = Bench::new(Msaa::Off, false, FONT) else {
        return;
    };
    let list = |_: TextureHandle| rects(600);
    let need = used.need(&list, SIZE);
    let scanned = |b: &Bench| b.r.gpu.pool_slots_scanned();
    image(
        draw(&mut used.r, &viewport((40, 30)), SIZE, &mut used.text).0,
        "viewport",
    );
    let before = scanned(&used);
    assert!(used.draw(&list, SIZE).image.is_ok());
    assert_eq!(scanned(&used), before, "đủ ngân sách: không duyệt");
    assert_eq!(
        used.r.gpu.pool_bytes().1,
        40 * 30 * 4,
        "vẫn giữ texture rảnh"
    );
    used.r
        .set_budget(ResourceBudget::new(need - 200 * QUAD, u64::MAX));
    let seen = used.draw(&list, SIZE);
    assert_eq!((seen.image.is_ok(), seen.dropped[1]), (false, 200));
    assert_eq!(scanned(&used), before + 1, "một ô, duyệt một lần");
    assert_eq!(used.r.gpu.pool_bytes().1, 0);
}

/// Chuỗi khung ngẫu nhiên với trần quanh nhu cầu: bộ vẽ đã dùng (texture viewport, attachment rảnh, `R` của khung trước) và
/// bộ vẽ không lịch sử cho cùng ảnh, cùng bộ đếm, cùng byte instance. Bộ vẽ không lịch sử: vứt mọi texture rảnh trước mỗi
/// khung, và cứ 12 khung thì tạo mới hẳn. Atlas màu không thả được nên không có emoji ở đây.
#[test]
fn a_tight_frame_does_not_depend_on_history() {
    let _watchdog = crate::gpu::test_watchdog();
    const SEED: u64 = 0x1d1e_b0d6_e700;
    const FRAMES: u32 = 80;
    let sizes = [(64, 48), (96, 64), SIZE];
    for (msaa, retained) in [
        (Msaa::Off, false),
        (Msaa::Off, true),
        (Msaa::X4, false),
        (Msaa::X4, true),
        (Msaa::Auto, false),
    ] {
        let bench = |msaa, retained| Bench::new(msaa, retained, FONT);
        let (Some(mut used), Some(mut plain), Some(mut free)) = (
            bench(msaa, retained),
            bench(msaa, false),
            bench(Msaa::Off, false),
        ) else {
            return;
        };
        let mut rng = Rng(SEED);
        let (mut tight, mut dropped, mut drawn) = (0, 0, 0);
        for frame in 0..FRAMES {
            if frame % 12 == 11 {
                let Some(new) = bench(msaa, false) else {
                    return;
                };
                plain = new;
            }
            plain.forget();
            let size = sizes[rng.below(3) as usize];
            let mut items = Vec::new();
            for _ in 0..rng.below(24) {
                let place = (
                    rng.below(u64::from(size.0)) as f32,
                    rng.below(u64::from(size.1)) as f32,
                    8.0 + rng.below(20) as f32,
                );
                items.push((rng.below(KINDS), place));
            }
            let few = rng.below(80) as usize;
            let scene = move |texture: TextureHandle| {
                let mut list = DisplayList::new();
                for &(kind, place) in &items {
                    push(&mut list, kind, place, texture);
                }
                with(list, &rects(few))
            };
            let base = free.need(&scene, size);
            let empty = fixed_bytes(&free.r) + target_bytes(size);
            let max = match rng.below(5) {
                0 | 1 => base,
                2 => empty + rng.below((base - empty).max(1)),
                3 => base + rng.below(2 * attachment_bytes(size)),
                _ => base + rng.below(4096),
            };
            let (scene_bytes, idle, _) = used.r.gpu.pool_bytes();
            tight += u32::from(
                idle > 0 && empty + scene_bytes + idle <= max && base + scene_bytes + idle > max,
            );
            for bench in [&mut used, &mut plain] {
                bench.r.set_budget(ResourceBudget::new(max, u64::MAX));
            }
            let what = format!(
                "seed={SEED:#x} {msaa:?} R={retained} khung {frame} cỡ {size:?} trần {max} nhu cầu {base} rảnh {idle}"
            );
            let (a, b) = (used.draw(&scene, size), plain.draw(&scene, size));
            assert_same(&a, &b, &what);
            if max >= base {
                assert!(a.image.is_ok(), "{what}: đủ chỗ mà lỗi {:?}", a.image.err());
            }
            drawn += u32::from(a.image.is_ok());
            dropped += u32::from(a.dropped[0] > 0);
        }
        println!(
            "MEASURED idle budget {msaa:?} retained={retained} frames={FRAMES} tight={tight} dropped={dropped} drawn={drawn}"
        );
        assert!(tight >= 5 && dropped >= 5 && drawn >= 30, "bộ ca lệch");
    }
}
