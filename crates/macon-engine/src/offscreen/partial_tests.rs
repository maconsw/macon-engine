//! Đường P (chỉ vẽ lại vùng hỏng) và C (chỉ chép `R`) trên adapter thật (E-D3b, ADR 0017 QĐ-9, QĐ-10): mỗi khung phải bằng
//! TỪNG BYTE ảnh của bộ vẽ cờ tắt vẽ cả list. Cảnh ngẫu nhiên có mọi loại lệnh: hình, viền, bóng ngoài/trong, gradient, path,
//! ảnh, chữ, chữ màu, clip chữ nhật và bo góc, viewport (có path trong đó), segment lồng, ô 3D (ở lớp chính và
//! trong viewport), lớp (có target, làm phẳng, và lớp chứa viewport cùng ô 3D mà bộ vẽ một tầng bỏ).
//!
//! Đột biến ([`PartialMutation`], và đột biến damage) chứng minh oracle bắt được vùng hỏng thiếu. Mỗi test bật `test_watchdog` ở
//! dòng đầu.

use super::path_tests::polygon;
use super::scene3d_tests::{scene3d, small_scene};
use super::*;
use crate::damage::model::{Rng, Scene};
use crate::display_list::layer::{LayerPrimitive, LayerShape};
use crate::display_list::{
    ClipGroup, ClipShape, ImagePrimitive, PathPrimitive, RectPrimitive, SegmentKey,
    SegmentPrimitive, TextPrimitive, ViewportPrimitive,
};
use crate::geometry::{Point, Rect};
use crate::gpu::damage_tests::FONT;
use crate::gpu::{PARTIAL_MUTATION, PartialMutation};
use crate::graphics::effect::BoxShadow;
use crate::graphics::gradient::{GradientStop, LinearGradient, Paint, Spread};
use crate::graphics::path::FillRule;
use crate::graphics::scene3d::MeshHandle;
use crate::graphics::scene3d::tests::cube;
use crate::graphics::texture::TextureHandle;
use crate::profile::{DirectReason, RenderPath};
use crate::resource::ResourceBudget;
use crate::text::TextStyle;

/// Font chỉ có emoji màu (CBDT): glyph đi atlas màu.
const EMOJI: &[u8] = include_bytes!("../../tests/fonts/MaconTestEmoji.ttf");
const AREA: Size = Size::new(260.0, 200.0);
/// Số loại phần tử của [`Extra`].
const KINDS: usize = 15;

fn renderer(retained: bool, msaa: Msaa) -> Option<OffscreenRenderer> {
    let config = OffscreenConfig::new()
        .with_prefer_software(true)
        .with_profile_level(ProfileLevel::Counters)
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

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

fn layer(content: DisplayList, opacity: f32) -> LayerPrimitive {
    LayerPrimitive::new(content)
        .expect("độ sâu lớp")
        .with_opacity(opacity)
}

/// Phần tử nhỏ của mọi loại lệnh, đặt trong segment riêng để damage của nó nhỏ.
#[derive(Clone)]
struct Extra {
    kind: usize,
    x: f32,
    y: f32,
    color: Color,
    shown: bool,
}

impl Extra {
    fn random(rng: &mut Rng, kind: usize) -> Self {
        let mut extra = Self {
            kind,
            x: rng.range(-10.0, AREA.width - 20.0),
            y: rng.range(-10.0, AREA.height - 15.0),
            color: Color::BLACK,
            shown: true,
        };
        extra.recolor(rng);
        extra
    }

    fn recolor(&mut self, rng: &mut Rng) {
        let alpha = [1.0, 0.55][rng.below(2)];
        self.color = Color::new(
            rng.range(0.0, 1.0),
            rng.range(0.0, 1.0),
            rng.range(0.0, 1.0),
            alpha,
        );
    }

    fn list(&self, texture: TextureHandle, mesh: MeshHandle, word: &str) -> DisplayList {
        let mut list = DisplayList::new();
        if !self.shown {
            return list;
        }
        let (x, y, color) = (self.x, self.y, self.color);
        let shape = RectPrimitive::new(rect(x, y, 31.3, 18.6), color);
        let shadow = BoxShadow::new(Point::new(2.0, 3.0), 2.5, color);
        let text = |x: f32, y: f32| {
            TextPrimitive::new(Point::new(x, y), word, color, TextStyle::new(13.0))
        };
        let corners = |x: f32, y: f32| {
            let path = polygon(&[[x, y + 4.0], [x + 27.0, y], [x + 19.5, y + 21.0]]);
            PathPrimitive::fill(path, FillRule::NonZero, color)
        };
        match self.kind {
            0 => list.push_rect(shape.rounded(5.0).bordered(1.5, Color::WHITE)),
            1 => list.push_rect(shape.rounded(4.0).with_shadow(shadow)),
            2 => list.push_rect(shape.with_inner_shadow(shadow)),
            3 => {
                let ramp = LinearGradient::new(
                    Point::new(x, y),
                    Point::new(x + 30.0, y + 9.0),
                    vec![
                        GradientStop::new(0.0, color),
                        GradientStop::new(1.0, Color::rgb(0.9, 0.8, 0.3)),
                    ],
                    Spread::Clamp,
                );
                list.push_rect(shape.with_paint(Paint::Linear(ramp.expect("gradient"))));
            }
            4 => list.push_path(corners(x, y)),
            5 => {
                let mut content = DisplayList::new();
                content.push_rect(shape);
                content.push_text(text(x + 1.0, y));
                let clip = ClipShape::rounded_rect(rect(x + 2.4, y + 1.7, 24.0, 15.0), 6.0);
                list.push_clip(ClipGroup::new(clip, content).expect("clip"));
            }
            6 => {
                let mut content = DisplayList::new();
                content.push_path(corners(3.0, 1.0));
                content.push_text(text(2.0, 2.0));
                list.push_viewport(ViewportPrimitive::new(
                    rect(x, y, 36.0, 24.0),
                    Color::new(0.1, 0.2, 0.3, 0.5),
                    content,
                ));
            }
            7 => list.push_image(
                ImagePrimitive::new(texture, rect(x, y, 22.7, 17.2)).with_opacity(color.a),
            ),
            8 => list.push_text(text(x, y)),
            // Đổi màu là xoay camera.
            10 => {
                let cell = rect(x, y, 30.0, 22.0);
                list.push(scene3d(small_scene(mesh, cell, color.r * 6.0)));
            }
            11 => {
                let mut content = DisplayList::new();
                content.push_rect(RectPrimitive::new(rect(2.0, 2.0, 9.0, 9.0), color));
                let cell = rect(6.0, 3.0, 26.0, 18.0);
                content.push(scene3d(small_scene(mesh, cell, color.g * 6.0)));
                list.push_viewport(ViewportPrimitive::new(
                    rect(x, y, 36.0, 24.0),
                    Color::rgb(0.2, 0.1, 0.3),
                    content,
                ));
            }
            // Lớp có target: hai hình chồng nhau, path (4 mẫu ở `Auto`), chữ. Đổi màu đổi cả độ mờ.
            12 => {
                let mut content = DisplayList::new();
                content.push_rect(shape.rounded(4.0));
                content.push_path(corners(x + 5.0, y + 3.0));
                content.push_text(text(x + 2.0, y + 1.0));
                list.push_layer(layer(content, 0.2 + 0.6 * color.r));
            }
            // Lớp làm phẳng, cắt theo hình của lớp.
            13 => {
                let mut content = DisplayList::new();
                content.push_rect(shape);
                let image = ImagePrimitive::new(texture, rect(x + 9.0, y + 4.0, 22.7, 17.2));
                content.push_image(image);
                let cut = LayerShape::rounded_rect(rect(x + 3.0, y + 2.0, 24.0, 15.0), 0.0);
                list.push_layer(layer(content, 1.0).with_shape(cut.expect("hình của lớp")));
            }
            // Lớp dưới clip bo góc, chứa viewport và ô 3D: cả hai bị bỏ (`DRAW_NESTING`), hình mỏng và ảnh thì vẽ.
            14 => {
                let mut content = DisplayList::new();
                content.push_rect(shape);
                content.push_rect(RectPrimitive::new(
                    rect(x, y + 9.0, 40.0, 0.4),
                    Color::WHITE,
                ));
                content.push_image(ImagePrimitive::new(texture, rect(x + 6.0, y, 14.0, 12.0)));
                content.push(scene3d(small_scene(mesh, rect(x, y, 20.0, 14.0), color.g)));
                content.push_viewport(ViewportPrimitive::new(
                    rect(x, y, 12.0, 12.0),
                    Color::WHITE,
                    DisplayList::new(),
                ));
                let mut layered = DisplayList::new();
                layered.push_layer(layer(content, 0.7));
                let clip = ClipShape::rounded_rect(rect(x + 2.4, y + 1.7, 27.0, 16.0), 6.0);
                list.push_clip(ClipGroup::new(clip, layered).expect("clip"));
            }
            _ => {
                let mut content = DisplayList::new();
                content.push_rect(RectPrimitive::new(rect(x, y, 40.0, 0.4), color));
                content.push_text(text(x, y + 1.0));
                let clip = ClipShape::Rect(rect(x + 3.0, y - 2.0, 20.0, 14.5));
                list.push_clip(ClipGroup::new(clip, content).expect("clip"));
            }
        }
        list
    }
}

/// Cảnh ngẫu nhiên đổi dần theo khung, dùng chung cho oracle offscreen và oracle cửa sổ (`gpu/window_scene_tests.rs`).
pub(crate) struct Script {
    pub(crate) rng: Rng,
    /// Font của mọi chữ trong cảnh.
    pub(crate) font: &'static [u8],
    pub(crate) clear: Color,
    word: &'static str,
    scene: Scene,
    /// `scene` của khung hiện tại, chung cho mọi bộ vẽ ([`Script::step`] dựng một lần mỗi khung).
    middle: std::sync::Arc<DisplayList>,
    extras: Vec<Extra>,
}

impl Script {
    pub(crate) fn new(seed: u64) -> Self {
        let (font, word) = if seed % 4 == 3 {
            (EMOJI, "😀😀")
        } else {
            (FONT, "Hàm gỡ")
        };
        let mut rng = Rng::new(0xED3B + seed);
        let mut part = || rng.range(0.0, 1.0);
        let clear = Color::new(part(), part(), part(), [1.0, 0.3][(seed % 2) as usize]);
        let scene = Scene::random(&mut rng, AREA, true);
        let extras = (0..KINDS + 4)
            .map(|i| Extra::random(&mut rng, i % KINDS))
            .collect();
        Self {
            rng,
            font,
            clear,
            word,
            scene,
            middle: std::sync::Arc::default(),
            extras,
        }
    }

    /// Một thay đổi ngẫu nhiên (`first`: không đổi gì), tên của nó, và sắc mới của texture nếu nó là đổi texture.
    pub(crate) fn step(&mut self, first: bool) -> (&'static str, Option<u8>) {
        let mut shade = None;
        let Self { rng, extras, .. } = self;
        let op = rng.below(14);
        let at = rng.below(extras.len());
        let name = match op {
            _ if first => "đầu",
            0..=2 => {
                extras[at].x += rng.range(-3.0, 3.0);
                extras[at].y += rng.range(-3.0, 3.0);
                "dời"
            }
            3 | 4 => {
                extras[at].recolor(rng);
                "đổi màu"
            }
            5 | 6 => {
                extras[at].shown = !extras[at].shown;
                "hiện/ẩn"
            }
            7 => {
                let other = rng.below(extras.len());
                extras.swap(at, other);
                "đổi thứ tự"
            }
            8 => {
                shade = Some(rng.below(256) as u8);
                "đổi texture"
            }
            9 | 10 => "không đổi",
            _ => self.scene.mutate(rng),
        };
        self.middle = std::sync::Arc::new(self.scene.list());
        (name, shade)
    }

    /// Danh sách của khung, với texture và lưới của bộ vẽ sẽ vẽ nó.
    pub(crate) fn list(&self, texture: TextureHandle, mesh: MeshHandle) -> DisplayList {
        let mut list = DisplayList::new();
        for (i, extra) in self.extras.iter().enumerate() {
            if i == self.extras.len() / 2 {
                list.push_segment(SegmentPrimitive::new(
                    SegmentKey(20_000),
                    std::sync::Arc::clone(&self.middle),
                ));
            }
            list.push_segment(SegmentPrimitive::new(
                SegmentKey(10_000 + i as u64),
                extra.list(texture, mesh, self.word),
            ));
        }
        list
    }
}

/// Bộ vẽ được thử (có `R`, P và C bật) và bộ vẽ cờ tắt; mỗi bên có texture, lưới và `TextSystem` riêng.
struct Twin {
    r: OffscreenRenderer,
    text: TextSystem,
    texture: TextureHandle,
    mesh: MeshHandle,
}

pub(crate) fn texels(shade: u8) -> DecodedImage {
    let pixels = (0..16_u8).flat_map(|i| [shade, i * 15, 255 - shade, 255]);
    DecodedImage::from_rgba8(4, 4, pixels.collect()).expect("image")
}

impl Twin {
    fn new(retained: bool, msaa: Msaa, font: &[u8]) -> Option<Self> {
        let mut r = renderer(retained, msaa)?;
        let texture = r.create_texture(&texels(40)).expect("texture");
        let text = TextSystem::with_font_data(font.to_vec()).expect("font");
        let mesh = r.create_mesh(&cube(1.0)).expect("mesh");
        Some(Self {
            r,
            text,
            texture,
            mesh,
        })
    }

    fn render(&mut self, list: &DisplayList, scale: f32, clear: Color) -> Result<Image, String> {
        self.r
            .render(list, AREA, scale, clear, Some(&mut self.text))
            .map_err(|e| e.to_string())
    }
}

/// Số khung theo đường.
#[derive(Debug, Default, Clone, Copy)]
struct Paths {
    partial: u32,
    copied: u32,
    full: u32,
    direct: u32,
    /// Khung mà `R` không có chỗ.
    no_room: u32,
    /// Khung mà bộ vẽ thẳng trả lỗi ngân sách.
    refused: u32,
    /// Trong đó, khung mà bộ vẽ có `R` vẫn vẽ được.
    only_direct_refused: u32,
}

impl Paths {
    fn add(&mut self, other: Self) {
        self.partial += other.partial;
        self.copied += other.copied;
        self.full += other.full;
        self.direct += other.direct;
        self.no_room += other.no_room;
        self.refused += other.refused;
        self.only_direct_refused += other.only_direct_refused;
    }
}

/// Pixel khác nhau đầu tiên của hai ảnh cùng cỡ.
fn first_difference(a: &Image, b: &Image) -> Option<(u32, u32)> {
    assert_eq!((a.width, a.height), (b.width, b.height));
    let (left, right) = (a.rgba.as_chunks::<4>().0, b.rgba.as_chunks::<4>().0);
    let at = left.iter().zip(right).position(|(a, b)| a != b)? as u32;
    Some((at % a.width, at / a.width))
}

/// Chạy chuỗi `steps` khung của hạt `seed` trên hai bộ vẽ mới. `Err`: khung đầu tiên khác ảnh vẽ thẳng. `tight`: thỉnh thoảng
/// đổi ngân sách chung của hai bộ vẽ sang một mức quanh phần đang giữ, từ thiếu cho cả khung vẽ thẳng tới đủ cho `R`.
fn run(seed: u64, steps: usize, tight: bool) -> Result<Option<Paths>, String> {
    let mut script = Script::new(seed);
    let font = script.font;
    // `Auto`: pass của viewport có path vẽ 4 mẫu, lớp chính về 4 mẫu khi path nằm ở đó.
    let msaa = if seed % 5 == 4 { Msaa::Auto } else { Msaa::Off };
    let (Some(on), Some(off)) = (Twin::new(true, msaa, font), Twin::new(false, msaa, font)) else {
        return Ok(None);
    };
    let mut twins = [on, off];
    let scale = [1.0, 1.25, 2.0][(seed % 3) as usize];
    let mut paths = Paths::default();
    let image_bytes = (AREA.width * scale) as u64 * (AREA.height * scale) as u64 * 4;
    for step in 0..steps {
        if tight && step > 0 && script.rng.chance(1, 4) {
            // Phần giữ của bộ vẽ thẳng, ảnh đích và buffer đọc về; `R` cần thêm một `image_bytes`.
            let base = twins[1].r.resource_stats().gpu_bytes_held + 2 * image_bytes;
            let room = script.rng.below(5 * image_bytes as usize / 2) as u64;
            let budget = ResourceBudget::new(base - image_bytes / 8 + room, 1 << 30);
            for t in &mut twins {
                t.r.set_budget(budget);
            }
        }
        let (name, shade) = script.step(step == 0);
        if let Some(shade) = shade {
            for t in &mut twins {
                let done = t.r.update_texture(t.texture, (0, 0), &texels(shade));
                done.expect("update");
            }
        }
        let [now, want] = twins.each_mut().map(|t| {
            let list = script.list(t.texture, t.mesh);
            t.render(&list, scale, script.clear)
        });
        let stats = twins[0].r.last_frame_stats();
        let at = format!(
            "hạt {seed} khung {step} ({name}, scale {scale}, {msaa:?}, {:?}, vùng {:?})",
            stats.render_path,
            twins[0].r.last_damage().rects
        );
        if tight && want.is_err() {
            // Không có ảnh để so. Bộ vẽ có `R` được phép vẽ được nhiều hơn (nó thả `R` ngay lúc xin ảnh đích), không được ít hơn.
            paths.refused += 1;
            paths.only_direct_refused += u32::from(now.is_ok());
            continue;
        }
        let (now, want) = match (now, want) {
            (Ok(now), Ok(want)) => (now, want),
            (now, want) => {
                let held = twins.each_ref().map(|t| t.r.resource_stats());
                let [now, want] = [now, want].map(|image| image.map(|_| "ảnh"));
                return Err(format!(
                    "{at}: có `R`: {now:?}, vẽ thẳng: {want:?}; giữ {held:?}"
                ));
            }
        };
        if let Some(pixel) = first_difference(&now, &want) {
            return Err(format!("{at}: khác ảnh vẽ thẳng ở {pixel:?}"));
        }
        match stats.render_path {
            Some(RenderPath::RetainedPartial) => paths.partial += 1,
            Some(RenderPath::RetainedCopyOnly) => paths.copied += 1,
            Some(RenderPath::RetainedFull) => paths.full += 1,
            _ => paths.direct += 1,
        }
        paths.no_room += u32::from(stats.direct_reason == Some(DirectReason::NoBudget));
    }
    Ok(Some(paths))
}

/// 30 chuỗi 40 khung, mỗi khung bằng từng byte ảnh vẽ thẳng. `Err`: khung khác đầu tiên; `None`: không có adapter.
fn run_all(tight: bool) -> Result<Option<Paths>, String> {
    let mut total = Paths::default();
    for seed in 0..30 {
        let Some(paths) = run(seed, 40, tight)? else {
            return Ok(None);
        };
        total.add(paths);
    }
    eprintln!("khung theo đường, ngân sách chật {tight}: {total:?}");
    Ok(Some(total))
}

/// Oracle P/C == D (QĐ-10). Mọi đường phải thật sự được đi.
#[test]
fn partial_and_copied_frames_equal_direct_frames() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(total) = run_all(false).unwrap_or_else(|e| panic!("{e}")) else {
        return;
    };
    assert!(
        total.partial > 400 && total.copied > 100 && total.full > 30,
        "{total:?}"
    );
}

/// Như trên khi ngân sách đổi giữa chuỗi: `R` bị thả rồi cấp lại, hình bị bỏ, khung bị từ chối, và P, C vẫn được đi khi vừa chỗ.
/// Hai bộ vẽ có cùng ngân sách, nên `R` không được làm mất nội dung nào mà bộ vẽ thẳng còn vẽ được.
#[test]
fn partial_and_copied_frames_equal_direct_frames_on_a_tight_budget() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(total) = run_all(true).unwrap_or_else(|e| panic!("{e}")) else {
        return;
    };
    assert!(
        total.partial > 100 && total.copied > 30 && total.no_room > 50 && total.refused > 0,
        "{total:?}"
    );
}

/// `Err`: oracle đỏ; `Ok(true)`: không hạt nào đỏ; `Ok(false)`: không có adapter.
fn first_failure() -> Result<bool, String> {
    Ok(run_all(false)?.is_some())
}

/// Oracle đỏ với mỗi đột biến của đường P, và với mỗi đột biến làm damage thiếu vùng.
#[test]
fn every_partial_mutation_is_caught() {
    use crate::damage::{MUTATION as DAMAGE_MUTATION, Mutation as DamageMutation};
    let _watchdog = crate::gpu::test_watchdog();
    for mutation in [
        PartialMutation::SkipLastRegion,
        PartialMutation::RegionLosesColumns,
        PartialMutation::NoClear,
        PartialMutation::TrimTooMuch,
        PartialMutation::IgnoreClip,
        PartialMutation::ViewportsInSequence,
        PartialMutation::KeepOldViewports,
    ] {
        PARTIAL_MUTATION.with(|c| c.set(mutation));
        let result = first_failure();
        PARTIAL_MUTATION.with(|c| c.set(PartialMutation::None));
        match result {
            Ok(false) => return,
            Ok(true) => panic!("{mutation:?}: oracle không bắt được"),
            Err(e) => eprintln!("{mutation:?}: {e}"),
        }
    }
    for mutation in [
        DamageMutation::NoOldBounds,
        DamageMutation::NoGlyphInk,
        DamageMutation::NoTextureDamage,
    ] {
        DAMAGE_MUTATION.with(|c| c.set(mutation));
        let result = first_failure();
        DAMAGE_MUTATION.with(|c| c.set(DamageMutation::None));
        assert!(
            result.is_err(),
            "damage {mutation:?}: oracle không bắt được"
        );
        eprintln!("damage {mutation:?}: {}", result.unwrap_err());
    }
}

/// Mỗi phần của `parts` là một segment có khoá riêng.
fn segments(parts: Vec<DisplayList>) -> DisplayList {
    let mut list = DisplayList::new();
    for (i, part) in parts.into_iter().enumerate() {
        list.push_segment(SegmentPrimitive::new(SegmentKey(i as u64), part));
    }
    list
}

fn only(rect: RectPrimitive) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(rect);
    list
}

/// Viewport có path ở (`x`, 20) và một dấu nhỏ màu `shade` ở (`mark`, 100).
fn views(xs: &[f32], mark: (f32, f32), shade: f32) -> DisplayList {
    let mut parts: Vec<DisplayList> = xs
        .iter()
        .map(|&x| {
            let mut content = DisplayList::new();
            content.push_path(PathPrimitive::fill(
                polygon(&[[2.0, 3.0], [31.0, 9.0], [12.0, 28.0]]),
                FillRule::NonZero,
                Color::WHITE,
            ));
            let mut list = DisplayList::new();
            list.push_viewport(ViewportPrimitive::new(
                rect(x, 20.0, 36.0, 32.0),
                Color::rgb(0.1, 0.2, 0.6),
                content,
            ));
            list
        })
        .collect();
    parts.push(only(RectPrimitive::new(
        rect(mark.0, mark.1, 9.0, 9.0),
        Color::rgb(shade, 0.4, 0.2),
    )));
    segments(parts)
}

/// Bốn khung ở `Msaa::Auto`: khung thứ ba không cấp được attachment nên cả khung hạ về 1 mẫu, kể cả viewport KHÔNG nằm
/// trong vùng hỏng. Trả đường của từng khung, hay khung đầu tiên khác ảnh vẽ thẳng.
fn degraded_frames() -> Result<Option<Vec<Option<RenderPath>>>, String> {
    let (Some(on), Some(off)) = (
        Twin::new(true, Msaa::Auto, FONT),
        Twin::new(false, Msaa::Auto, FONT),
    ) else {
        return Ok(None);
    };
    let mut twins = [on, off];
    let mut paths = Vec::new();
    for frame in 0..4 {
        let list = views(&[20.0], (150.0, 100.0), frame as f32 / 4.0);
        let [now, want] = twins.each_mut().map(|t| {
            t.r.gpu.attachment_fault = (frame == 2).then_some(0);
            t.render(&list, 1.0, Color::BLACK)
        });
        if let Some(pixel) = first_difference(&now?, &want?) {
            return Err(format!("khung {frame}: khác ảnh vẽ thẳng ở {pixel:?}"));
        }
        paths.push(twins[0].r.last_frame_stats().render_path);
    }
    Ok(Some(paths))
}

/// Khung bị hạ mẫu, và khung hết hạ mẫu, vẽ đủ: viewport ngoài vùng hỏng đổi số mẫu mà damage không thấy.
#[test]
fn a_change_of_samples_outside_the_damage_redraws_everything() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(paths) = degraded_frames().unwrap_or_else(|e| panic!("{e}")) else {
        return;
    };
    let (full, partial) = (RenderPath::RetainedFull, RenderPath::RetainedPartial);
    assert_eq!(paths[..3], [full, partial, full].map(Some));
    PARTIAL_MUTATION.with(|c| c.set(PartialMutation::IgnoreDegraded));
    let mutated = degraded_frames();
    PARTIAL_MUTATION.with(|c| c.set(PartialMutation::None));
    assert!(mutated.is_err(), "đột biến không bị bắt: {mutated:?}");
}

/// Khung P chỉ vẽ lại viewport nằm trong vùng hỏng; khung C không có pass vẽ nào.
#[test]
fn only_damaged_viewports_are_redrawn() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut twin) = Twin::new(true, Msaa::Off, FONT) else {
        return;
    };
    // (vị trí dấu, màu dấu, số pass (P có thêm pass ghi màu xoá), đường).
    let frames = [
        ((150.0, 100.0), 0.0, 4, RenderPath::RetainedFull),
        ((150.0, 100.0), 0.5, 2, RenderPath::RetainedPartial),
        ((150.0, 100.0), 0.5, 0, RenderPath::RetainedCopyOnly),
        ((90.0, 30.0), 0.5, 3, RenderPath::RetainedPartial),
    ];
    for (i, (mark, shade, passes, path)) in frames.into_iter().enumerate() {
        let list = views(&[20.0, 80.0, 200.0], mark, shade);
        twin.render(&list, 1.0, Color::BLACK).expect("render");
        let stats = twin.r.last_frame_stats();
        assert_eq!(stats.render_path, Some(path), "khung {i}");
        assert_eq!(stats.passes, passes, "khung {i}");
        assert_eq!(twin.r.resource_stats().diagnostics.viewports_skipped, 0);
    }
}

/// Vùng xoá của P có đúng byte mà `LoadOp::Clear` ghi, với mọi mức sRGB của từng kênh và nhiều alpha: hai phép đổi sang 8 bit
/// của GPU được phép làm tròn khác nhau.
#[test]
fn cleared_regions_have_the_exact_clear_color() {
    let _watchdog = crate::gpu::test_watchdog();
    let (Some(mut on), Some(mut off)) = (renderer(true, Msaa::Off), renderer(false, Msaa::Off))
    else {
        return;
    };
    let size = Size::new(48.0, 48.0);
    let mark = |x: f32| only(RectPrimitive::new(rect(x, 4.0, 3.0, 3.0), Color::WHITE));
    let linear = |level: u32| ((level as f32 + 0.37) / 255.5).powf(2.2);
    let mut partial = 0;
    for level in 0..256_u32 {
        let clear = Color::new(
            linear(level),
            linear((level * 7 + 3) % 256),
            linear((level * 31 + 101) % 256),
            [1.0, 0.75, 0.3, 0.0][(level % 4) as usize],
        );
        for x in [2.0, 9.0] {
            let [now, want] = [&mut on, &mut off]
                .map(|r| r.render(&mark(x), size, 1.0, clear, None).expect("render"));
            assert_eq!(
                first_difference(&now, &want),
                None,
                "mức {level}: {clear:?}"
            );
        }
        let path = on.last_frame_stats().render_path;
        partial += u32::from(path == Some(RenderPath::RetainedPartial));
    }
    assert_eq!(partial, 256, "khung thứ hai của mỗi màu phải đi P");
}

/// Lỗi scope ở khung P: khung đó báo lỗi hoặc bỏ `R`, khung kế vẽ đủ và đúng ảnh.
#[test]
fn a_failed_partial_frame_is_followed_by_a_full_one() {
    let _watchdog = crate::gpu::test_watchdog();
    let (Some(mut on), Some(mut off)) = (
        Twin::new(true, Msaa::Off, FONT),
        Twin::new(false, Msaa::Off, FONT),
    ) else {
        return;
    };
    let list = |frame: f32| views(&[20.0], (150.0, 100.0), frame / 4.0);
    on.render(&list(0.0), 1.0, Color::BLACK).expect("render");
    OffscreenRenderer::force_scope_error();
    let _ = on.render(&list(1.0), 1.0, Color::BLACK);
    let failed = on.r.last_frame_stats().render_path;
    assert_eq!(failed, Some(RenderPath::RetainedPartial));
    let now = on.render(&list(1.0), 1.0, Color::BLACK).expect("render");
    let want = off.render(&list(1.0), 1.0, Color::BLACK).expect("render");
    assert_eq!(first_difference(&now, &want), None);
    let after = on.r.last_frame_stats().render_path;
    assert_eq!(after, Some(RenderPath::RetainedFull));
}

/// Texture màu xoá hỏng lúc tạo ở khung P đầu tiên: chỉ khung đó lỗi, mọi khung P sau vẽ được và đúng ảnh.
#[test]
fn a_broken_clear_color_fails_only_its_own_frame() {
    use crate::gpu::frame_fault::{FrameFault, Stage, arm, disarm};
    let _watchdog = crate::gpu::test_watchdog();
    let (Some(mut on), Some(mut off)) = (
        Twin::new(true, Msaa::Off, FONT),
        Twin::new(false, Msaa::Off, FONT),
    ) else {
        return;
    };
    let list = |frame: u8| views(&[20.0], (150.0, 100.0), f32::from(frame) / 8.0);
    on.render(&list(0), 1.0, Color::BLACK).expect("render");
    let health = on.r.gpu.textures.health();
    arm(Stage::ClearColor, FrameFault::Validation, health);
    let broken = on.render(&list(1), 1.0, Color::BLACK);
    assert!(!disarm(), "lỗi tiêm không tới khung P");
    assert!(broken.is_err());
    let (mut paths, mut failed) = (Vec::new(), Vec::new());
    for frame in 2..8 {
        let now = on.render(&list(frame), 1.0, Color::BLACK);
        let path = on.r.last_frame_stats().render_path.expect("path");
        paths.push(path);
        let direct = off.render(&list(frame), 1.0, Color::BLACK);
        let direct = direct.expect("render");
        match now {
            Ok(now) => assert_eq!(first_difference(&now, &direct), None, "khung {frame}"),
            Err(e) => failed.push((frame, path, e)),
        }
    }
    assert!(failed.is_empty(), "đường {paths:?}, khung lỗi: {failed:#?}");
    assert_eq!(paths[0], RenderPath::RetainedFull);
    assert_eq!(paths[1..], [RenderPath::RetainedPartial; 5]);
}

/// Kế hoạch của khung P bị từ chối: khung lùi về D vẽ đủ mọi viewport, kể cả viewport ngoài vùng hỏng.
#[test]
fn a_refused_partial_plan_draws_every_viewport() {
    use crate::gpu::PlanFault;
    let _watchdog = crate::gpu::test_watchdog();
    let (Some(mut on), Some(mut off)) = (
        Twin::new(true, Msaa::Off, FONT),
        Twin::new(false, Msaa::Off, FONT),
    ) else {
        return;
    };
    for (frame, path) in [
        RenderPath::RetainedFull,
        RenderPath::Direct,
        RenderPath::RetainedFull,
        RenderPath::RetainedPartial,
    ]
    .into_iter()
    .enumerate()
    {
        let list = views(&[20.0, 80.0], (150.0, 100.0), frame as f32 / 4.0);
        on.r.gpu.plan_fault = (frame == 1).then_some(PlanFault::Root);
        let now = on.render(&list, 1.0, Color::BLACK).expect("render");
        let want = off.render(&list, 1.0, Color::BLACK).expect("render");
        assert_eq!(on.r.last_frame_stats().render_path, Some(path), "{frame}");
        assert_eq!(first_difference(&now, &want), None, "khung {frame}");
        assert_eq!(on.r.resource_stats().diagnostics.viewports_skipped, 0);
    }
}

// ------------------------------------------------------------------ lớp (WP-LAYER, việc 1–4 của E-D3 mục 10.9)

/// Vẽ xen kẽ viewport và lớp mờ (hai hình chồng nhau) ở từng `x` của `xs`, rồi một dấu nhỏ ở `mark`.
fn layers(xs: &[f32], mark: (f32, f32), shade: f32) -> DisplayList {
    let mut parts = Vec::new();
    for &x in xs {
        let mut inner = DisplayList::new();
        inner.push_rect(RectPrimitive::new(rect(3.0, 3.0, 12.0, 9.0), Color::WHITE));
        let mut list = DisplayList::new();
        list.push_viewport(ViewportPrimitive::new(
            rect(x, 60.0, 30.0, 20.0),
            Color::rgb(0.1, 0.2, 0.6),
            inner,
        ));
        parts.push(list);
        let mut content = DisplayList::new();
        let red = Color::rgb(0.9, 0.1, 0.1);
        content.push_rect(RectPrimitive::new(rect(x, 20.0, 24.0, 20.0), red));
        content.push_rect(RectPrimitive::new(
            rect(x + 8.0, 26.0, 24.0, 20.0),
            Color::WHITE,
        ));
        let mut list = DisplayList::new();
        list.push_layer(layer(content, 0.5));
        parts.push(list);
    }
    parts.push(only(RectPrimitive::new(
        rect(mark.0, mark.1, 9.0, 9.0),
        Color::rgb(shade, 0.4, 0.2),
    )));
    segments(parts)
}

/// Khung P chỉ vẽ lại lớp nằm trong vùng hỏng, khung C không vẽ lớp nào, và lớp không vẽ lại không phải là nội dung mất: khung
/// sau vẫn là P hay C.
#[test]
fn a_partial_frame_leaves_the_layers_outside_the_damage_alone() {
    let _watchdog = crate::gpu::test_watchdog();
    let (Some(mut on), Some(mut off)) = (
        Twin::new(true, Msaa::Off, FONT),
        Twin::new(false, Msaa::Off, FONT),
    ) else {
        return;
    };
    let away = (150.0, 150.0);
    // (vị trí dấu, màu dấu, số pass (P có thêm pass ghi màu xoá), đường).
    let frames = [
        (away, 0.0, 5, RenderPath::RetainedFull),
        (away, 0.5, 2, RenderPath::RetainedPartial),
        (away, 0.5, 0, RenderPath::RetainedCopyOnly),
        // Dấu chạm lớp thứ hai: chỉ pass của lớp đó, không pass của viewport nào.
        ((90.0, 30.0), 0.5, 3, RenderPath::RetainedPartial),
        ((90.0, 65.0), 0.5, 4, RenderPath::RetainedPartial),
    ];
    for (i, (mark, shade, passes, path)) in frames.into_iter().enumerate() {
        let list = layers(&[20.0, 80.0], mark, shade);
        let now = on.render(&list, 1.0, Color::BLACK).expect("render");
        let want = off.render(&list, 1.0, Color::BLACK).expect("render");
        let stats = on.r.last_frame_stats();
        assert_eq!(stats.render_path, Some(path), "khung {i}");
        assert_eq!(stats.passes, passes, "khung {i}");
        assert_eq!(on.r.last_damage().full.is_some(), i == 0, "khung {i}");
        assert_eq!(on.r.gpu.layer_counts.layers, 2, "khung {i}");
        assert_eq!(first_difference(&now, &want), None, "khung {i}");
    }
}

/// Lớp ngoài vùng hỏng lùi vì ngân sách ở khung 2 và hết lùi ở khung 3: ảnh của nó đổi mà danh sách thì không, nên cả hai khung
/// phải vẽ đủ.
#[test]
fn a_layer_fallback_outside_the_damage_redraws_everything() {
    use crate::gpu::{LayerCheck, LayerDenial, layer_hooks};
    let _watchdog = crate::gpu::test_watchdog();
    for check in [LayerCheck::Pre, LayerCheck::Final] {
        let (Some(mut on), Some(mut off)) = (
            Twin::new(true, Msaa::Off, FONT),
            Twin::new(false, Msaa::Off, FONT),
        ) else {
            return;
        };
        let (full, partial) = (RenderPath::RetainedFull, RenderPath::RetainedPartial);
        let mut images = Vec::new();
        for (i, path) in [full, partial, full, full, partial].into_iter().enumerate() {
            let list = layers(&[20.0], (150.0, 150.0), i as f32 / 8.0);
            layer_hooks::set_deny((i == 2).then_some(layer_hooks::Deny {
                check,
                cause: LayerDenial::Demand,
                select: layer_hooks::Select::All,
            }));
            let now = on.render(&list, 1.0, Color::BLACK);
            let want = off.render(&list, 1.0, Color::BLACK);
            layer_hooks::reset();
            let (now, want) = (now.expect("render"), want.expect("render"));
            let stats = on.r.last_frame_stats();
            assert_eq!(first_difference(&now, &want), None, "{check:?} khung {i}");
            assert_eq!(stats.render_path, Some(path), "{check:?} khung {i}");
            let fallbacks = on.r.gpu.layer_counts.fallbacks;
            assert_eq!(fallbacks, u32::from(i == 2), "{check:?} khung {i}");
            assert_eq!(stats.effects_degraded, 0, "{check:?} khung {i}");
            images.push(now);
        }
        // Tiền đề: phần chồng nhau của lớp thật sự khác khi lùi.
        assert_ne!(
            images[1].pixel(32, 30),
            images[2].pixel(32, 30),
            "{check:?}"
        );
    }
}

/// Kế hoạch làm mất lớp trong vùng hỏng: khung sau vẽ đủ. Kế hoạch P bị từ chối cả lớp chính: khung lùi về D với mọi lớp.
#[test]
fn a_partial_plan_that_loses_a_layer_is_followed_by_a_full_frame() {
    use crate::gpu::PlanFault;
    let _watchdog = crate::gpu::test_watchdog();
    for (fault, path, lost) in [
        (PlanFault::FirstLayer, RenderPath::RetainedPartial, true),
        (PlanFault::Root, RenderPath::Direct, false),
    ] {
        let (Some(mut on), Some(mut off)) = (
            Twin::new(true, Msaa::Off, FONT),
            Twin::new(false, Msaa::Off, FONT),
        ) else {
            return;
        };
        let list = |shade| layers(&[20.0, 80.0], (90.0, 30.0), shade);
        on.render(&list(0.0), 1.0, Color::BLACK).expect("render");
        let want = off.render(&list(0.5), 1.0, Color::BLACK).expect("render");

        on.r.gpu.plan_fault = Some(fault);
        let now = on.render(&list(0.5), 1.0, Color::BLACK).expect("render");
        let stats = on.r.last_frame_stats();
        assert_eq!(stats.render_path, Some(path), "{fault:?}");
        assert_eq!(first_difference(&now, &want).is_some(), lost, "{fault:?}");

        let back = on.render(&list(0.5), 1.0, Color::BLACK).expect("render");
        let path = on.r.last_frame_stats().render_path;
        assert_eq!(path, Some(RenderPath::RetainedFull), "{fault:?}");
        assert_eq!(first_difference(&back, &want), None, "{fault:?}");
    }
}

/// Target của lớp nằm trong sổ của pool (`EffectTransient`) như mọi ô khác, tách khỏi viewport, `R`, và rời sổ khi bị thả.
#[test]
fn layer_targets_are_in_the_pool_ledger() {
    use crate::resource::ledger::ResourceKind;
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut twin) = Twin::new(true, Msaa::Off, FONT) else {
        return;
    };
    let held = |twin: &Twin| {
        let held = twin.r.gpu.pool_ledger_held();
        [
            ResourceKind::EffectTransient,
            ResourceKind::ViewportTarget,
            ResourceKind::SceneTarget,
        ]
        .map(|kind| held[kind.index()])
    };
    let frame = AREA.width as u64 * AREA.height as u64 * 4;
    for i in 0..3 {
        let list = layers(&[20.0, 80.0], (150.0, 150.0), i as f32 / 4.0);
        twin.render(&list, 1.0, Color::BLACK).expect("render");
        assert_eq!(twin.r.gpu.layer_counts.layers, 2, "khung {i}");
        // Mỗi lớp 32 x 26 pixel (hợp của hai hình), có thể nới một pixel mỗi phía cho viền khử răng cưa.
        let [layer, view, scene] = held(&twin);
        assert_eq!((view, scene), (2 * 30 * 20 * 4, frame), "khung {i}");
        let (least, most) = (2 * 32 * 26 * 4, 2 * 34 * 28 * 4);
        assert!((least..=most).contains(&layer), "khung {i}: {layer}");
        assert_eq!(twin.r.gpu.pool_bytes().2, layer + view + scene, "khung {i}");
    }
    twin.r.gpu.release_idle_viewports();
    assert_eq!(held(&twin), [0, 0, frame]);
}

// ------------------------------------------------------------------ số đo tất định

/// Màn hình cài đặt: nền, 14 mục bên trái, 12 thẻ có bóng, mỗi thẻ có hai dòng chữ và một nút. `hot`: thẻ có nút sáng;
/// `caret`: con trỏ hiện; `note`: chữ ở thẻ cuối.
fn settings(hot: usize, caret: bool, note: &str) -> DisplayList {
    let ink = Color::rgb(0.1, 0.1, 0.15);
    let label = |x: f32, y: f32, s: &str, size: f32| {
        TextPrimitive::new(Point::new(x, y), s, ink, TextStyle::new(size))
    };
    let mut parts = vec![only(RectPrimitive::new(
        rect(0.0, 0.0, 220.0, 800.0),
        Color::rgb(0.93, 0.93, 0.95),
    ))];
    for i in 0..14 {
        let mut row = DisplayList::new();
        let line = format!("Mục cài đặt {i}");
        row.push_text(label(20.0, 20.0 + 36.0 * i as f32, &line, 15.0));
        parts.push(row);
    }
    for i in 0..12_usize {
        let (x, y) = (
            250.0 + 510.0 * (i % 2) as f32,
            20.0 + 128.0 * (i / 2) as f32,
        );
        let mut card = only(
            RectPrimitive::new(rect(x, y, 490.0, 110.0), Color::WHITE)
                .rounded(10.0)
                .with_shadow(BoxShadow::css(
                    0.0,
                    2.0,
                    8.0,
                    0.0,
                    Color::new(0.0, 0.0, 0.0, 0.2),
                )),
        );
        let body = if i == 11 {
            note
        } else {
            "Mô tả ngắn của mục này"
        };
        card.push_text(label(x + 16.0, y + 12.0, "Tiêu đề thẻ", 18.0));
        card.push_text(label(x + 16.0, y + 44.0, body, 14.0));
        parts.push(card);
        let color = if i == hot {
            Color::rgb(0.2, 0.5, 1.0)
        } else {
            Color::rgb(0.6, 0.7, 0.9)
        };
        let button = RectPrimitive::new(rect(x + 390.0, y + 70.0, 84.0, 28.0), color);
        parts.push(only(button.rounded(6.0)));
    }
    let shown = if caret {
        ink
    } else {
        Color::new(0.0, 0.0, 0.0, 0.0)
    };
    parts.push(only(RectPrimitive::new(
        rect(600.0, 64.0, 2.0, 18.0),
        shown,
    )));
    segments(parts)
}

/// Terminal 40 dòng × 120 cột, mỗi dòng một segment; dòng `at` có nội dung khác.
fn terminal(at: usize, text: &str) -> DisplayList {
    let line = "0123456789".repeat(12);
    let row = |i: usize| {
        let mut list = DisplayList::new();
        list.push_text(TextPrimitive::new(
            Point::new(4.0, 19.0 * i as f32),
            if i == at { text } else { &line },
            Color::WHITE,
            TextStyle::new(14.0),
        ));
        list
    };
    segments((0..40).map(row).collect())
}

/// Số lệnh vẽ, instance, pixel phủ và pass của P/C so với vẽ cả list, ở vài thay đổi thường gặp trên 1280 × 800 (E-D3b; số
/// tất định, KHÔNG phải thời gian). Ảnh vẫn so với vẽ thẳng.
#[test]
fn small_changes_draw_a_small_part_of_the_screen() {
    let _watchdog = crate::gpu::test_watchdog();
    let (Some(mut on), Some(mut off)) = (
        Twin::new(true, Msaa::Off, FONT),
        Twin::new(false, Msaa::Off, FONT),
    ) else {
        return;
    };
    on.r.gpu.draw_cost = Some(Default::default());
    let size = Size::new(1280.0, 800.0);
    let plain = "Mô tả ngắn của mục này";
    let line = "0123456789".repeat(12);
    let cases = [
        (
            "nút sáng chuyển thẻ",
            settings(3, true, plain),
            settings(4, true, plain),
        ),
        (
            "con trỏ nháy",
            settings(3, true, plain),
            settings(3, false, plain),
        ),
        (
            "một thẻ đổi chữ",
            settings(3, true, plain),
            settings(3, true, "Đã lưu"),
        ),
        (
            "terminal một dòng",
            terminal(20, &line),
            terminal(20, "$ cargo test"),
        ),
        (
            "không đổi",
            settings(3, true, plain),
            settings(3, true, plain),
        ),
    ];
    for (name, before, after) in cases {
        let mut frame = |list: &DisplayList| {
            let [now, want] = [&mut on, &mut off].map(|t| {
                t.r.render(list, size, 1.0, Color::BLACK, Some(&mut t.text))
                    .expect("render")
            });
            assert_eq!(first_difference(&now, &want), None, "{name}");
        };
        frame(&before);
        frame(&before);
        frame(&after);
        let stats = on.r.last_frame_stats();
        let [whole, drawn] = on.r.gpu.draw_cost.expect("đã bật phép đếm");
        let screen = 1280 * 800;
        eprintln!(
            "MEASURED ed3b \"{name}\" {:?}: damage {} px ({:.2} %), lệnh {} -> {}, instance {} -> {}, pixel phủ {} -> {} \
             ({:.2} %)",
            stats.render_path,
            stats.damage_px_merged,
            stats.damage_px_merged as f64 * 100.0 / f64::from(screen),
            whole.draws,
            drawn.draws,
            whole.instances,
            drawn.instances,
            whole.pixels,
            drawn.pixels,
            drawn.pixels as f64 * 100.0 / whole.pixels as f64,
        );
        let expected = if name == "không đổi" {
            RenderPath::RetainedCopyOnly
        } else {
            RenderPath::RetainedPartial
        };
        assert_eq!(stats.render_path, Some(expected), "{name}");
        assert!(
            drawn.pixels * 4 < whole.pixels,
            "{name}: {drawn:?} / {whole:?}"
        );
        assert!(
            drawn.instances < whole.instances,
            "{name}: {drawn:?} / {whole:?}"
        );
    }
}
