//! Texture rảnh của pool không bao giờ làm bỏ nội dung: khi ngân sách GPU thiếu, bộ vẽ thả chúng trước khi bỏ hình, chữ,
//! bóng, gradient, path, ảnh, clip hay viewport nào, ở mọi mức MSAA. Vì vậy khung chỉ phụ thuộc list, cỡ và ngân sách, không
//! phụ thuộc lịch sử: bộ vẽ đã dùng vẽ và đếm như bộ vẽ mới tạo cùng ngân sách. Ô 3D cũng vậy: chỗ giữ cho depth của nó
//! không bị texture rảnh lấy mất, và không làm bỏ phần 2D.
//!
//! Trần của mỗi ca tính từ nhu cầu đo ở một bộ vẽ `Off` không giới hạn, không gọi phép nhận chỗ của engine. Phần cửa sổ:
//! `gpu/window_msaa_tests.rs`.

use super::msaa_budget_tests::{
    EMOJI, QUAD, Rng, SIZE, attachment_bytes, draw, fixed_bytes, image, long_text, rects,
    target_bytes, text, viewport, with,
};
use super::scene3d_tests::{scene3d, small_scene};
use super::*;
use crate::display_list::layer::LayerPrimitive;
use crate::display_list::{
    ClipGroup, ClipShape, ImagePrimitive, PathPrimitive, Primitive, RectPrimitive, TextPrimitive,
    ViewportPrimitive,
};
use crate::geometry::{Point, Rect};
use crate::gpu::admit_log::{self, Step};
use crate::gpu::damage_tests::FONT;
use crate::graphics::effect::BoxShadow;
use crate::graphics::gradient::{GradientStop, LinearGradient, Spread};
use crate::graphics::path::{FillRule, PathBuilder};
use crate::graphics::scene3d::MeshHandle;
use crate::graphics::scene3d::tests::cube;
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

/// Bộ vẽ cùng hệ chữ, một texture 2 × 2 và một mesh của ứng dụng.
struct Bench {
    r: OffscreenRenderer,
    text: TextSystem,
    texture: TextureHandle,
    mesh: MeshHandle,
}

impl Bench {
    fn new(msaa: Msaa, retained: bool, font: &[u8]) -> Option<Self> {
        let mut r = renderer(msaa, retained)?;
        let texels = DecodedImage::from_rgba8(2, 2, vec![200; 16]).expect("ảnh thử");
        let texture = r.create_texture(&texels).expect("texture");
        let text = TextSystem::with_font_data(font.to_vec()).expect("font thử");
        let mesh = r.create_mesh(&cube(1.0)).expect("mesh");
        Some(Self {
            r,
            text,
            texture,
            mesh,
        })
    }

    fn draw(&mut self, scene: &Scene, size: (u32, u32)) -> Seen {
        let before = counts(&self.r.resource_stats().diagnostics);
        let (result, work) = draw(
            &mut self.r,
            &scene(self.texture, self.mesh),
            size,
            &mut self.text,
        );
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

/// Cảnh dựng cho một bộ vẽ: nhận texture và mesh của chính bộ vẽ đó.
type Scene = dyn Fn(TextureHandle, MeshHandle) -> DisplayList;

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
/// Lớp nửa trong suốt: target của nó cũng là texture của pool, vừa xin chỗ vừa rảnh ở khung sau.
const LAYER: u64 = 9;
const KINDS: u64 = 10;
/// Ô 3D ([`cell`]): không thuộc [`KINDS`], chỉ bộ ca có ô 3D dùng.
const CELL: u64 = KINDS;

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
        LAYER => {
            let mut content = DisplayList::new();
            content.push_rect(rect);
            let layer = LayerPrimitive::new(content).expect("lớp");
            list.push(Primitive::Layer(layer.with_opacity(0.5)));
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
        Box::new(move |texture, _| {
            let mut list = DisplayList::new();
            push(&mut list, kind, (10.0, 10.0, 24.0), texture);
            list
        })
    };
    let cases: [(&str, &[u8], Box<Scene>); 12] = [
        ("nhiều hình", FONT, Box::new(|_, _| rects(600))),
        ("chữ dài", FONT, Box::new(|_, _| long_text(400))),
        ("chữ màu", EMOJI, Box::new(|_, _| text("😀😀"))),
        ("chữ", FONT, one(TEXT)),
        ("bóng", FONT, one(SHADOW)),
        ("gradient", FONT, one(GRADIENT)),
        ("path", FONT, one(PATH)),
        ("path gradient", FONT, one(PATH_GRADIENT)),
        ("ảnh", FONT, one(IMAGE)),
        ("clip bo góc", FONT, one(CLIP)),
        ("viewport", FONT, one(VIEWPORT)),
        ("lớp", FONT, one(LAYER)),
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

/// Ô 3D vuông cỡ `s` dp ở `(x, y)`.
fn cell(mesh: MeshHandle, (x, y, s): (f32, f32, f32)) -> Primitive {
    scene3d(small_scene(mesh, at(x, y, s, s), 0.3))
}

/// Trần vừa khít một khung có `R`, một ô 3D 4 mẫu và 300 hình SAU ô: lúc dựng các hình đó, ô mới chỉ giữ chỗ cho depth. Khung
/// trước để lại texture rảnh, có hoặc không có depth của chính ô (depth rảnh thì đứng thay phần giữ). Texture rảnh nhường;
/// `R`, 4 mẫu của ô và mọi hình còn nguyên, ảnh giống bộ vẽ không có texture rảnh. Bớt một byte thì vẫn không hình nào bị bỏ:
/// `R` hoặc số mẫu của ô nhường, như bộ vẽ kia.
#[test]
fn idle_viewports_yield_before_the_scene_target_and_a_waiting_cell() {
    let _watchdog = crate::gpu::test_watchdog();
    let place = (10.0, 10.0, 32.0);
    let scene = move |_: TextureHandle, mesh: MeshHandle| {
        let mut list = DisplayList::new();
        list.push(cell(mesh, place));
        with(list, &rects(300))
    };
    let samples = |b: &Bench| b.r.gpu.scene_counts;
    // Texture rảnh nhỏ vừa đủ để ô nhận chỗ mà chưa ai phải nhường, và lớn đủ để các hình sau ô thiếu chỗ.
    for (had_cell, view) in [(false, (120, 90)), (true, (80, 50))] {
        let before = move |_: TextureHandle, mesh: MeshHandle| {
            let mut list = viewport(view);
            if had_cell {
                list.push(cell(mesh, place));
            }
            list
        };
        // Nhu cầu: đo ở bộ vẽ không giới hạn, sau khi khung thứ hai đã dựng xong mọi thứ, trừ texture của khung trước.
        let Some(mut free) = Bench::new(Msaa::Auto, true, FONT) else {
            return;
        };
        let need = free.need(&scene, SIZE) + free.r.gpu.pool_bytes().0;
        assert!(free.r.gpu.pool_bytes().0 > 0, "ca rỗng: không có R");
        assert_eq!((samples(&free).drawn, samples(&free).degraded), (1, 0));
        for short in [0, 1] {
            let what = format!("khung trước có ô: {had_cell}, thiếu {short} byte");
            let bench = || Bench::new(Msaa::Auto, true, FONT);
            let (Some(mut used), Some(mut plain)) = (bench(), bench()) else {
                return;
            };
            for bench in [&mut used, &mut plain] {
                assert!(bench.draw(&before, SIZE).image.is_ok(), "{what}");
            }
            plain.forget();
            let (kept, idle, _) = used.r.gpu.pool_bytes();
            assert!(
                kept > 0 && idle >= u64::from(view.0 * view.1) * 4,
                "{what}: ca rỗng"
            );
            for bench in [&mut used, &mut plain] {
                bench
                    .r
                    .set_budget(ResourceBudget::new(need - short, u64::MAX));
            }
            for frame in 1..=2 {
                let what = format!("{what}, khung {frame}");
                admit_log::start();
                let a = used.draw(&scene, SIZE);
                let log = admit_log::take();
                let b = plain.draw(&scene, SIZE);
                assert!(b.image.is_ok(), "{what}: {:?}", b.image.err());
                assert_same(&a, &b, &what);
                assert_eq!(a.dropped, [0; 10], "{what}: bỏ nội dung");
                assert_eq!(samples(&used), samples(&plain), "{what}: ô 3D");
                let scenes = [&used, &plain].map(|b| b.r.gpu.pool_bytes().0);
                assert_eq!(scenes[0], scenes[1], "{what}: R");
                assert!(used.r.resource_stats().gpu_bytes_held <= need, "{what}");
                if short == 0 {
                    // `R` bị thả giữa khung có thể được tạo lại ngay, nên byte cuối khung không đủ: đọc cả nhật ký.
                    let shed = log.first(|step| step == Step::Shed);
                    assert!(shed.is_none(), "{what}: R bị thả: {:?}", log.steps);
                    assert_eq!(scenes[0], kept, "{what}: R");
                    // Khung 2 không đổi gì: chép từ `R`, không vẽ lại ô.
                    let drawn = u32::from(frame == 1);
                    assert_eq!(
                        (samples(&used).drawn, samples(&used).degraded),
                        (drawn, 0),
                        "{what}"
                    );
                }
                if frame == 1 {
                    let yielded = log.first(|step| step == Step::ReleaseIdle);
                    assert!(yielded.is_some(), "{what}: hình không thiếu chỗ, ca rỗng");
                }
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
    let list = |_: TextureHandle, _: MeshHandle| rects(600);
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
/// khung, và cứ 12 khung thì tạo mới hẳn. Atlas màu không thả được nên không có emoji ở đây. Bộ ca cuối có thêm ô 3D, `R`
/// bật: ô giữ chỗ cho depth trong khi phần 2D sau nó còn xin chỗ.
#[test]
fn a_tight_frame_does_not_depend_on_history() {
    let _watchdog = crate::gpu::test_watchdog();
    const SEED: u64 = 0x1d1e_b0d6_e700;
    const FRAMES: u32 = 80;
    let sizes = [(64, 48), (96, 64), SIZE];
    for (msaa, retained, cells) in [
        (Msaa::Off, false, false),
        (Msaa::Off, true, false),
        (Msaa::X4, false, false),
        (Msaa::X4, true, false),
        (Msaa::Auto, false, false),
        (Msaa::Off, true, true),
        (Msaa::X4, true, true),
        (Msaa::Auto, true, true),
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
                items.push((rng.below(KINDS + u64::from(cells)), place));
            }
            let few = rng.below(80) as usize;
            let scene = move |texture: TextureHandle, mesh: MeshHandle| {
                let mut list = DisplayList::new();
                for &(kind, place) in &items {
                    match kind {
                        CELL => list.push(cell(mesh, place)),
                        _ => push(&mut list, kind, place, texture),
                    }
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
                "seed={SEED:#x} {msaa:?} R={retained} 3D={cells} khung {frame} cỡ {size:?} trần {max} nhu cầu {base} rảnh {idle}"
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
            "MEASURED idle budget {msaa:?} retained={retained} cells={cells} frames={FRAMES} tight={tight} dropped={dropped} drawn={drawn}"
        );
        assert!(tight >= 5 && dropped >= 5 && drawn >= 30, "bộ ca lệch");
    }
}
