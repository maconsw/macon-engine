//! Mô hình CPU tham chiếu của damage (chỉ test; ADR 0017 QĐ-8, WP E-D1).
//!
//! `Walk` duyệt list theo đúng đường của `Gpu::add_list` và gọi CÙNG các hàm hình học của bộ vẽ
//! (`rect_instance`, `rect_raster_quad`, `text_origin`, `glyph_quad`, `viewport_placement`,
//! `PixelRect::from_clip`, `quad_box`, `add_glyph_ink`), nên damage nó tính phải bằng đúng damage của bộ
//! vẽ GPU (test `offscreen_damage_*` so hai bên trên adapter thật).
//!
//! Oracle "lưới ô": mỗi pixel giữ mã băm của nền (màu xoá) gập với mã của từng lệnh phủ pixel đó theo thứ
//! tự vẽ. Lệnh phủ pixel khi tâm pixel nằm trong quad GPU rasterize (hình: quad đã nới vùng khử răng
//! cưa; glyph: cả quad ảnh glyph; viewport: quad blit), trong scissor. Mã của lệnh gồm mọi thứ quyết định
//! màu nó vẽ (chính primitive, `scale`, và với chữ/viewport cả `(mã hệ thống chữ, thế hệ chữ)`). Hai khung
//! khác mã ở một pixel thì ảnh vẽ toàn bộ CÓ THỂ khác ở đó; khác cỡ đích thì mọi pixel coi là khác. Damage
//! phải phủ mọi pixel như vậy (`check`).
//!
//! Ảnh (WP-IMG i3): mã của lệnh gồm cả số lần texture đã đổi, nên texture đổi dưới danh sách không đổi cũng là pixel đổi.
//! Mã của viewport gồm texture của mọi ảnh nhìn thấy trong nó. Bộ vẽ mô hình chỉ báo cho tracker đúng những gì `Gpu` báo:
//! tay cầm đã đổi và ảnh đã vẽ.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::time::Instant;

use cosmic_text::CacheKey;

use crate::damage::merge::MergeConfig;
use crate::damage::model::{Rng, Scene};
use crate::damage::{
    ClipShapeId, Damage, DamageTracker, FrameEnv, FrameEvents, FullReason, MUTATION, Mutation,
    PixelBox, add_glyph_ink, quad_box, rect_raster_quad,
};
use crate::display_list::{
    ClipGroup, ClipShape, DisplayList, ImagePrimitive, Primitive, RectPrimitive, SegmentKey,
    SegmentPrimitive, TextPrimitive, ViewportPrimitive,
};
use crate::geometry::{Color, Point, Rect, Size};
use crate::graphics::texture::TextureHandle;
use crate::text::{Raster, TextAlign, TextStyle, TextSystem};

use super::clip::PixelRect;
use super::image::{ImageQuad, clamp_source};
use super::instance::rect_instance;
use super::target::viewport_placement;
use super::text_render::{glyph_quad, text_origin};

/// Font cố định cho chữ của mô hình (không phụ thuộc font hệ thống).
pub(crate) const FONT: &[u8] = include_bytes!("../../tests/fonts/BeVietnamPro-Regular.ttf");
/// Font thứ hai: hệ thống chữ khác, hoặc nạp thêm để đổi thế hệ chữ.
const OTHER_FONT: &[u8] = include_bytes!("../../tests/fonts/MaconTestPrimary.ttf");

/// Giới hạn cỡ texture viewport của mô hình (mặc định của wgpu; cảnh test nhỏ hơn nhiều).
const MAX_DIMENSION: u32 = 8192;

/// Đích, tỉ lệ và màu xoá của một khung.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Target {
    pub(crate) physical: (u32, u32),
    pub(crate) scale: f32,
    pub(crate) clear: Color,
}

/// Ảnh "lưới ô" của một khung: mã băm mỗi pixel.
pub(crate) struct Grid {
    size: (u32, u32),
    cells: Vec<u64>,
}

/// Vùng pixel một lệnh phủ (đã cắt scissor) và mã của lệnh.
type Cover = (PixelBox, u64);

/// Lệch `(left, top)` và cỡ ảnh của một glyph.
type GlyphBox = ((i32, i32), (u32, u32));

fn hash_of(value: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// Pixel có tâm nằm trong quad `[x, y, rộng, cao]` (luật rasterize), cắt theo `scissor`.
fn raster_pixels(quad: [f32; 4], scissor: PixelBox) -> Option<PixelBox> {
    assert!(
        quad.iter().all(|v| v.is_finite()),
        "cảnh test không sinh toạ độ không hữu hạn: {quad:?}"
    );
    let [x, y, w, h] = quad;
    let edge = |v: f32| (v - 0.5).ceil() as i64;
    PixelBox::new(edge(x), edge(y), edge(x + w), edge(y + h))?.intersect(scissor)
}

/// Texture của mô hình.
#[derive(Debug, Clone, Copy)]
struct Texture {
    /// Số lần nội dung đã đổi.
    revision: u64,
    /// Chưa huỷ, chưa `Failed`.
    alive: bool,
}

/// Cỡ (texel) của mọi texture trong mô hình.
const TEXTURE_SIZE: (u32, u32) = (8, 8);

/// Bộ vẽ CPU tham chiếu: bản ghi damage riêng và cache ảnh glyph.
#[derive(Default)]
pub(crate) struct Model {
    pub(crate) tracker: DamageTracker,
    glyphs: HashMap<((u64, u64), CacheKey), Option<GlyphBox>>,
    /// Nhánh được dùng lại, theo loại nội dung.
    pub(crate) reused: Reused,
    textures: HashMap<TextureHandle, Texture>,
}

/// Đếm nhánh segment được dùng lại nguyên (không ghi bên trong), theo thứ nhánh chứa (ở bất kỳ tầng nào
/// của nhánh, kể cả trong clip).
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Reused {
    pub(crate) branches: u64,
    pub(crate) text: u64,
    pub(crate) clip: u64,
    pub(crate) viewport: u64,
    /// Viewport có viewport lồng trong nội dung.
    pub(crate) nested_viewport: u64,
    pub(crate) nested_segment: u64,
    pub(crate) image: u64,
}

impl Reused {
    fn add(&mut self, content: &DisplayList) {
        #[derive(Default)]
        struct Has {
            text: bool,
            clip: bool,
            viewport: bool,
            nested_viewport: bool,
            segment: bool,
            image: bool,
        }
        fn scan(list: &DisplayList, has: &mut Has) {
            for primitive in list.iter() {
                match primitive {
                    Primitive::Text(_) => has.text = true,
                    Primitive::Image(_) => has.image = true,
                    Primitive::Clip(group) => {
                        has.clip = true;
                        scan(group.content(), has);
                    }
                    Primitive::Viewport(v) => {
                        has.viewport = true;
                        if v.content
                            .iter_flat()
                            .any(|p| matches!(p, Primitive::Viewport(_)))
                        {
                            has.nested_viewport = true;
                        }
                    }
                    Primitive::Segment(s) => {
                        has.segment = true;
                        scan(s.content(), has);
                    }
                    _ => {}
                }
            }
        }
        let mut has = Has::default();
        scan(content, &mut has);
        self.branches += 1;
        self.text += u64::from(has.text);
        self.clip += u64::from(has.clip);
        self.viewport += u64::from(has.viewport);
        self.nested_viewport += u64::from(has.nested_viewport);
        self.nested_segment += u64::from(has.segment);
        self.image += u64::from(has.image);
    }
}

/// Bản sao của `list` mà mọi segment (cả trong clip và segment khác) có nội dung là `Arc` MỚI, bằng
/// `==`: không nhánh nào dùng lại được, damage đi đường ghi và so đầy đủ.
pub(crate) fn fresh_arcs(list: &DisplayList) -> DisplayList {
    let mut out = DisplayList::new();
    for primitive in list.iter() {
        match primitive {
            Primitive::Segment(s) => {
                out.push_segment(SegmentPrimitive::new(s.key(), fresh_arcs(s.content())));
            }
            Primitive::Clip(group) => out.push_clip(
                ClipGroup::new(group.shape().clone(), fresh_arcs(group.content())).expect("clip"),
            ),
            other => out.push(other.clone()),
        }
    }
    out
}

impl Model {
    /// Tạo texture `texture`.
    fn create(&mut self, texture: TextureHandle) {
        self.textures.insert(
            texture,
            Texture {
                revision: 0,
                alive: true,
            },
        );
    }

    /// `texture` đổi nội dung; `alive = false`: hỏng hoặc bị huỷ, vĩnh viễn. Như kho thật: texture đã chết không đổi nữa.
    fn change(&mut self, texture: TextureHandle, alive: bool) {
        if let Some(known) = self.textures.get_mut(&texture)
            && known.alive
        {
            known.revision += 1;
            known.alive = alive;
            self.tracker.texture_changed(texture);
        }
    }

    /// "Vẽ" `list` lên `target`: damage so với khung trước của mô hình, và lưới ô của khung.
    pub(crate) fn frame(
        &mut self,
        list: &DisplayList,
        text: Option<&mut TextSystem>,
        target: Target,
        events: FrameEvents,
    ) -> (Damage, Grid) {
        let identity = text.as_deref().map(TextSystem::identity);
        let mut covers = Vec::new();
        self.tracker.begin(FrameEnv::new(
            target.physical,
            target.scale,
            target.clear,
            identity,
        ));
        Walk {
            tracker: Some(&mut self.tracker),
            paused: false,
            reused: Some(&mut self.reused),
            text,
            identity,
            glyphs: &mut self.glyphs,
            target,
            covers: Some(&mut covers),
            textures: &self.textures,
        }
        .list(list, PixelRect::full(target.physical));
        let damage = self.tracker.finish(list, events);
        (damage, Grid::paint(target, &covers))
    }
}

/// Một lượt duyệt list, đúng thứ tự và đúng nhánh như `Gpu::add_list` (lớp chính, không giới hạn ngân
/// sách). `tracker = None`: chỉ dựng instance, không ghi damage (mốc so sánh của bench).
struct Walk<'a> {
    tracker: Option<&'a mut DamageTracker>,
    /// Đang ở trong nhánh dùng lại: không ghi, không tính biên (như `records_damage = false`).
    paused: bool,
    reused: Option<&'a mut Reused>,
    text: Option<&'a mut TextSystem>,
    identity: Option<(u64, u64)>,
    glyphs: &'a mut HashMap<((u64, u64), CacheKey), Option<GlyphBox>>,
    target: Target,
    covers: Option<&'a mut Vec<Cover>>,
    textures: &'a HashMap<TextureHandle, Texture>,
}

impl Walk<'_> {
    fn recording(&self) -> bool {
        self.tracker.is_some() && !self.paused
    }

    /// Như `Gpu::record_leaf`: biên chỉ được tính khi đang ghi.
    fn leaf(&mut self, ink: impl FnOnce() -> Option<PixelBox>) {
        if !self.paused
            && let Some(tracker) = self.tracker.as_deref_mut()
        {
            tracker.leaf(ink());
        }
    }

    fn cover(&mut self, quad: [f32; 4], scissor: PixelBox, id: impl FnOnce() -> u64) {
        if let Some(covers) = self.covers.as_deref_mut()
            && let Some(area) = raster_pixels(quad, scissor)
        {
            covers.push((area, id()));
        }
    }

    /// Ảnh được vẽ dưới `clip`: biên và số lần đổi của texture; `None` nếu `Gpu::add_image` bỏ nó (không xét ngân sách).
    fn image(&self, image: &ImagePrimitive, clip: PixelRect) -> Option<(PixelBox, u64)> {
        let texture = self.textures.get(&image.texture).filter(|t| t.alive)?;
        clamp_source(image.source, TEXTURE_SIZE)?;
        let quad = ImageQuad::place(&image.rect, self.target.scale, clip)?;
        (image.effective_opacity() > 0.0).then(|| (quad.visible(), texture.revision))
    }

    /// Texture và số lần đổi của mọi ảnh nhìn thấy trong nội dung viewport `list`; viewport lồng không được vẽ.
    fn block_images(
        &self,
        list: &DisplayList,
        clip: PixelRect,
        out: &mut Vec<(TextureHandle, u64)>,
    ) {
        for primitive in list.iter() {
            match primitive {
                Primitive::Image(image) => {
                    let drawn = self.image(image, clip);
                    out.extend(drawn.map(|(_, revision)| (image.texture, revision)));
                }
                Primitive::Clip(group) => {
                    let ClipShape::Rect(rect) = group.shape() else {
                        panic!("cảnh ngẫu nhiên chỉ có clip chữ nhật");
                    };
                    let inner = clip.intersect(PixelRect::from_clip(rect, self.target.scale));
                    if let Some(inner) = inner {
                        self.block_images(group.content(), inner, out);
                    }
                }
                Primitive::Segment(segment) => self.block_images(segment.content(), clip, out),
                _ => {}
            }
        }
    }

    fn list(&mut self, list: &DisplayList, clip: PixelRect) {
        let scissor = clip.pixel_box();
        let scale = self.target.scale;
        for primitive in list.iter() {
            match primitive {
                Primitive::Rect(rect) => {
                    let instance = rect_instance(rect, scale, self.target.physical);
                    let quad =
                        || rect_raster_quad([instance[0], instance[1], instance[2], instance[3]]);
                    if self.covers.is_some() {
                        self.cover(quad(), scissor, || {
                            hash_of((0_u8, scale.to_bits(), format!("{rect:?}")))
                        });
                    }
                    self.leaf(|| quad_box(quad(), scissor));
                }
                Primitive::Text(text) => {
                    let ink = self.text(text, scissor);
                    self.leaf(|| ink.and_then(|ink| ink.intersect(scissor)));
                }
                Primitive::Viewport(viewport) => {
                    let Some((dst, size)) =
                        viewport_placement(&viewport.rect, scale, MAX_DIMENSION)
                    else {
                        self.leaf(|| None);
                        continue;
                    };
                    // Như `Gpu::add_list`: viewport không nhìn thấy không được dựng.
                    if clip
                        .intersect(PixelRect::from_clip(&viewport.rect, scale))
                        .is_none()
                    {
                        self.leaf(|| None);
                        continue;
                    }
                    let quad = [dst.0 as f32, dst.1 as f32, size.0 as f32, size.1 as f32];
                    let identity = self.identity;
                    let mut images = Vec::new();
                    self.block_images(&viewport.content, PixelRect::full(size), &mut images);
                    if let Some(tracker) = self.tracker.as_deref_mut()
                        && let Some(block) = quad_box(quad, scissor)
                    {
                        for &(texture, _) in &images {
                            tracker.image(texture, block);
                        }
                    }
                    self.cover(quad, scissor, || {
                        let content = format!("{viewport:?}");
                        hash_of((2_u8, scale.to_bits(), identity, content, images))
                    });
                    self.leaf(|| quad_box(quad, scissor));
                }
                Primitive::Clip(group) => {
                    if !self.paused
                        && let Some(tracker) = self.tracker.as_deref_mut()
                    {
                        tracker.clip_group();
                    }
                    let ClipShape::Rect(rect) = group.shape() else {
                        panic!("mô hình damage chưa có clip bo góc")
                    };
                    if let Some(inner) = clip.intersect(PixelRect::from_clip(rect, scale)) {
                        self.list(group.content(), inner);
                    }
                }
                // Như `Gpu::add_list`: nhánh dùng lại được vẽ mà không ghi gì bên trong.
                Primitive::Segment(segment) => {
                    let entered = match self.tracker.as_deref_mut() {
                        Some(tracker) if !self.paused => {
                            Some(tracker.enter(segment, scissor, ClipShapeId::NONE))
                        }
                        _ => None,
                    };
                    match entered {
                        Some(true) => {
                            self.list(segment.content(), clip);
                            if let Some(tracker) = self.tracker.as_deref_mut() {
                                tracker.leave();
                            }
                        }
                        Some(false) => {
                            if let Some(reused) = self.reused.as_deref_mut() {
                                reused.add(segment.content());
                            }
                            self.paused = true;
                            self.list(segment.content(), clip);
                            self.paused = false;
                        }
                        None => self.list(segment.content(), clip),
                    }
                }
                Primitive::Image(image) => {
                    let drawn = self.image(image, clip);
                    if let Some((area, revision)) = drawn {
                        if let Some(tracker) = self.tracker.as_deref_mut() {
                            tracker.image(image.texture, area);
                        }
                        if let Some(covers) = self.covers.as_deref_mut() {
                            let id =
                                hash_of((4_u8, scale.to_bits(), format!("{image:?}"), revision));
                            covers.push((area, id));
                        }
                    }
                    self.leaf(|| drawn.map(|(area, _)| area));
                }
                Primitive::Path(_) => panic!("mô hình damage chưa có path"),
                // Như `Gpu::add_list` ở WP-LAYER b2: lớp chưa vẽ, lá damage rỗng.
                Primitive::Layer(_) => self.leaf(|| None),
                Primitive::Scene3d(_) => panic!("mô hình damage chưa có ô 3D"),
                Primitive::Quads(_) => panic!("mô hình damage chưa có nhóm hình"),
            }
        }
    }

    /// Như `TextRenderer::queue_text`: biên (chưa cắt clip) các quad glyph có ảnh, chỉ khi đang ghi.
    fn text(&mut self, text: &TextPrimitive, scissor: PixelBox) -> Option<PixelBox> {
        let record_ink = self.recording();
        let scale = self.target.scale;
        let identity = self.identity?;
        let system = self.text.as_deref_mut()?;
        let origin = text_origin(text, scale)?;
        let spans = crate::text::spans_for_draw(&text.text, &text.spans);
        let placed = system.layout_spans(&text.text, &text.style, &spans, scale);
        let mut ink = None;
        for (index, glyph) in placed.iter().enumerate() {
            let cached = *self
                .glyphs
                .entry((identity, glyph.key))
                .or_insert_with(|| match system.rasterize(glyph.key) {
                    Raster::Mask(bitmap) | Raster::Color(bitmap) => {
                        Some(((bitmap.left, bitmap.top), (bitmap.width, bitmap.height)))
                    }
                    Raster::Empty | Raster::Unsupported => None,
                });
            let Some((offset, size)) = cached else {
                continue;
            };
            let dst = glyph_quad(origin, glyph, offset, size);
            if record_ink {
                add_glyph_ink(&mut ink, dst);
            }
            if let Some(covers) = self.covers.as_deref_mut()
                && let Some(area) = raster_pixels(dst, scissor)
            {
                let id = hash_of((1_u8, scale.to_bits(), identity, format!("{text:?}"), index));
                covers.push((area, id));
            }
        }
        ink
    }
}

impl Grid {
    fn paint(target: Target, covers: &[Cover]) -> Self {
        let (w, h) = target.physical;
        let background = hash_of((3_u8, format!("{:?}", target.clear)));
        let mut cells = vec![background; w as usize * h as usize];
        if let Some(frame) = PixelBox::full(target.physical) {
            for &(area, id) in covers {
                let Some(area) = area.intersect(frame) else {
                    continue;
                };
                for y in area.y0..area.y1 {
                    for x in area.x0..area.x1 {
                        let cell = &mut cells[y as usize * w as usize + x as usize];
                        *cell = hash_of((*cell, id));
                    }
                }
            }
        }
        Self {
            size: target.physical,
            cells,
        }
    }
}

/// Mặt nạ pixel của `damage` (các hình ĐÃ GỘP) trên đích `size`. Lỗi nếu: có hình ra ngoài đích hay
/// rỗng; `px_merged` khác số pixel của mặt nạ; `px` khác số pixel của hợp các hình TRƯỚC gộp (`raw`); có
/// pixel trước gộp nằm ngoài mặt nạ (gộp làm mất pixel). Trần K tuỳ cấu hình của tracker nên test tự kiểm.
pub(crate) fn damage_mask(damage: &Damage, size: (u32, u32)) -> Result<Vec<bool>, String> {
    let (w, h) = (i64::from(size.0), i64::from(size.1));
    let paint = |rects: &[PixelBox]| -> Result<Vec<bool>, String> {
        let mut mask = vec![false; (w * h) as usize];
        for r in rects {
            if r.x0 < 0 || r.y0 < 0 || r.x1 > w || r.y1 > h || r.x0 >= r.x1 || r.y0 >= r.y1 {
                return Err(format!(
                    "hình damage {r:?} rỗng hoặc ra ngoài đích {size:?}"
                ));
            }
            for y in r.y0..r.y1 {
                for x in r.x0..r.x1 {
                    mask[(y * w + x) as usize] = true;
                }
            }
        }
        Ok(mask)
    };
    let raw = paint(&damage.raw)?;
    let raw_px = raw.iter().filter(|&&m| m).count() as u64;
    if raw_px != damage.px {
        return Err(format!(
            "damage.px = {} nhưng hợp các hình trước gộp phủ {raw_px} pixel",
            damage.px
        ));
    }
    let mask = paint(&damage.rects)?;
    if let Some(i) = (0..raw.len()).find(|&i| raw[i] && !mask[i]) {
        return Err(format!(
            "pixel ({}, {}) hỏng trước gộp nhưng ngoài các hình đã gộp",
            i as i64 % w,
            i as i64 / w
        ));
    }
    let covered = mask.iter().filter(|&&m| m).count() as u64;
    if covered != damage.px_merged {
        return Err(format!(
            "damage.px_merged = {} nhưng hợp các hình đã gộp phủ {covered} pixel",
            damage.px_merged
        ));
    }
    Ok(mask)
}

/// Kiểm damage của khung `now` so với khung `before`: mọi pixel khác mã nằm trong damage, `px` đúng.
/// Trả số pixel khác mã.
pub(crate) fn check(before: &Grid, now: &Grid, damage: &Damage) -> Result<u64, String> {
    let mask = damage_mask(damage, now.size)?;
    let total = now.cells.len() as u64;
    if before.size != now.size {
        if damage.full.is_none() || damage.px != total {
            return Err(format!(
                "đổi cỡ {:?} -> {:?} mà damage không phải toàn khung ({:?}, {} px)",
                before.size, now.size, damage.full, damage.px
            ));
        }
        return Ok(total);
    }
    let w = now.size.0 as usize;
    let mut changed = 0;
    for (i, (a, b)) in before.cells.iter().zip(&now.cells).enumerate() {
        if a != b {
            changed += 1;
            if !mask[i] {
                return Err(format!(
                    "pixel ({}, {}) đổi nhưng ngoài damage ({:?}, {} hình, {} px)",
                    i % w,
                    i / w,
                    damage.full,
                    damage.rects.len(),
                    damage.px
                ));
            }
        }
    }
    Ok(changed)
}

/// Đặt đột biến cho luồng này tới khi bị huỷ.
pub(crate) struct Mutated;

impl Mutated {
    pub(crate) fn set(mutation: Mutation) -> Self {
        MUTATION.with(|m| m.set(mutation));
        Self
    }
}

impl Drop for Mutated {
    fn drop(&mut self) {
        MUTATION.with(|m| m.set(Mutation::None));
    }
}

// ---------------------------------------------------------------------------------------------------
// Dựng list cho bảng tất định.

fn rect(x: f32, y: f32, w: f32, h: f32, fill: Color) -> Primitive {
    Primitive::Rect(RectPrimitive::new(
        Rect::new(Point::new(x, y), Size::new(w, h)),
        fill,
    ))
}

fn list(items: Vec<Primitive>) -> DisplayList {
    let mut list = DisplayList::new();
    for item in items {
        list.push(item);
    }
    list
}

fn seg(key: u64, items: Vec<Primitive>) -> Primitive {
    Primitive::Segment(SegmentPrimitive::new(SegmentKey(key), list(items)))
}

fn clip(x: f32, y: f32, w: f32, h: f32, items: Vec<Primitive>) -> Primitive {
    let shape = ClipShape::Rect(Rect::new(Point::new(x, y), Size::new(w, h)));
    Primitive::Clip(ClipGroup::new(shape, list(items)).expect("clip hợp lệ"))
}

fn viewport(x: f32, y: f32, w: f32, h: f32, items: Vec<Primitive>) -> Primitive {
    Primitive::Viewport(ViewportPrimitive::new(
        Rect::new(Point::new(x, y), Size::new(w, h)),
        Color::BLACK,
        list(items),
    ))
}

fn text(x: f32, y: f32, s: &str, color: Color) -> Primitive {
    Primitive::Text(TextPrimitive::new(
        Point::new(x, y),
        s,
        color,
        TextStyle::new(14.0),
    ))
}

const RED: Color = Color::rgb(0.9, 0.1, 0.1);
const GREEN: Color = Color::rgb(0.1, 0.8, 0.2);
const BLUE: Color = Color::rgb(0.1, 0.2, 0.9);

const TARGET: Target = Target {
    physical: (100, 100),
    scale: 1.0,
    clear: Color::BLACK,
};

/// Hai khung liên tiếp trên một mô hình mới; kiểm oracle rồi trả damage của khung sau.
fn two_frames(
    before: &DisplayList,
    after: &DisplayList,
    mut text: Option<&mut TextSystem>,
) -> Result<Damage, String> {
    let mut model = Model::default();
    let none = FrameEvents::default();
    let (_, first) = model.frame(before, text.as_deref_mut(), TARGET, none);
    let (damage, second) = model.frame(after, text, TARGET, none);
    check(&first, &second, &damage)?;
    Ok(damage)
}

/// Bảng QĐ-8 (đường diff): mỗi dòng là `(tên, khung trước, khung sau, damage_px kỳ vọng)`.
/// Hình `x, y, w, h` nguyên ở `scale` 1: quad rasterize nới 1 px (`RECT_AA_PX`), biên nới thêm 1 px
/// (`PAD_PX`), nên hình 20x20 có biên 24x24 = 576 px.
fn diff_table() -> Vec<(&'static str, DisplayList, DisplayList, u64)> {
    let a = || rect(10.0, 10.0, 20.0, 20.0, RED);
    let a_green = || rect(10.0, 10.0, 20.0, 20.0, GREEN);
    let a_moved = || rect(50.0, 10.0, 20.0, 20.0, RED);
    // Chồng lên `a` ở [20, 30)².
    let over = || rect(20.0, 20.0, 20.0, 20.0, BLUE);
    let b = || rect(50.0, 60.0, 20.0, 20.0, BLUE);
    let base = list(vec![seg(1, vec![a()])]);
    let nested = |c: Color| {
        list(vec![seg(
            3,
            vec![
                rect(60.0, 10.0, 20.0, 20.0, BLUE),
                seg(4, vec![rect(60.0, 60.0, 20.0, 20.0, c)]),
            ],
        )])
    };
    let clipped = |w: f32| {
        list(vec![clip(
            0.0,
            50.0,
            w,
            w,
            vec![seg(2, vec![rect(10.0, 60.0, 20.0, 20.0, BLUE)])],
        )])
    };
    let in_viewport = |c: Color| {
        list(vec![viewport(
            10.0,
            10.0,
            30.0,
            20.0,
            vec![seg(7, vec![rect(0.0, 0.0, 5.0, 5.0, c)])],
        )])
    };
    let hidden = |c: Color| {
        list(vec![clip(
            200.0,
            200.0,
            10.0,
            10.0,
            vec![seg(1, vec![rect(200.0, 200.0, 5.0, 5.0, c)])],
        )])
    };
    vec![
        ("không đổi (cùng Arc)", base.clone(), base.clone(), 0),
        (
            "dựng lại cùng nội dung (Arc mới)",
            base.clone(),
            list(vec![seg(1, vec![a()])]),
            0,
        ),
        ("thêm segment", DisplayList::new(), base.clone(), 576),
        ("xoá segment", base.clone(), DisplayList::new(), 576),
        (
            "đổi màu trong segment",
            base.clone(),
            list(vec![seg(1, vec![a_green()])]),
            576,
        ),
        (
            "dời trong segment: cũ ∪ mới",
            base.clone(),
            list(vec![seg(1, vec![a_moved()])]),
            1152,
        ),
        (
            "đổi thứ tự hai segment chồng nhau",
            list(vec![seg(1, vec![a()]), seg(2, vec![over()])]),
            list(vec![seg(2, vec![over()]), seg(1, vec![a()])]),
            576,
        ),
        (
            "lồng: chỉ segment trong cùng đổi",
            nested(RED),
            nested(GREEN),
            576,
        ),
        // Biên [8, 30)² ∩ clip cũ, [8, 25)² ∩ clip mới (dịch theo y): hợp = 22 x 22.
        ("đổi clip của segment", clipped(30.0), clipped(25.0), 484),
        (
            "dời segment so với phần rời (hình chồng)",
            list(vec![over(), seg(1, vec![a()])]),
            list(vec![seg(1, vec![a()]), over()]),
            576,
        ),
        // Phần rời của một mức có MỘT biên (hộp bao mọi lệnh rời của mức): [18, 42)² ∪ [48, 72)x[58, 82)
        // = [18, 72)x[18, 82), dù chỉ một hình đổi (thô, chưa tách theo lệnh).
        (
            "phần rời đổi: hộp bao phần rời của mức",
            list(vec![over(), seg(1, vec![a()]), b()]),
            list(vec![
                rect(20.0, 20.0, 20.0, 20.0, GREEN),
                seg(1, vec![a()]),
                b(),
            ]),
            54 * 64,
        ),
        // Viewport 30x20 tại (10, 10): blit quad nới 1 px = 32 x 22.
        (
            "segment trong viewport: cả viewport",
            in_viewport(RED),
            in_viewport(GREEN),
            704,
        ),
        (
            "segment trong clip ngoài khung",
            hidden(RED),
            hidden(GREEN),
            0,
        ),
    ]
}

#[test]
fn diff_table_matches_expected_damage_and_covers_changed_cells() {
    for (name, before, after, expected) in diff_table() {
        let damage = two_frames(&before, &after, None).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(damage.full, None, "{name}");
        assert_eq!(damage.px, expected, "{name}: {damage:?}");
    }
}

/// Gộp vùng trong đường damage: 12 segment rời nhau cùng đổi màu cho 12 hình trước gộp (biên 14x14 =
/// 196 px mỗi hình). Damage công bố nhiều nhất K hình phủ chúng (oracle `check`: pixel đổi nằm trong
/// hình đã gộp, mọi pixel trước gộp nằm trong hình đã gộp), `px` vẫn là hợp thật trước gộp, `px_merged`
/// là hợp sau gộp. K = 1: đúng một hình bao.
#[test]
fn damage_rects_are_merged_but_px_stays_the_true_union() {
    let cells = |c: Color| {
        list(
            (0..12_u64)
                .map(|i| {
                    let (x, y) = (2.0 + (i % 4) as f32 * 25.0, 2.0 + (i / 4) as f32 * 33.0);
                    seg(i, vec![rect(x, y, 10.0, 10.0, c)])
                })
                .collect(),
        )
    };
    let (before, after) = (cells(RED), cells(GREEN));
    let damage = two_frames(&before, &after, None).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        (damage.full, damage.raw.len(), damage.px),
        (None, 12, 12 * 196)
    );
    let k = MergeConfig::DEFAULT.max_rects;
    assert!(
        (1..=k).contains(&damage.rects.len()),
        "{} hình, K = {k}",
        damage.rects.len()
    );
    assert!(damage.px_merged >= damage.px);
    for (k, waste_pct) in [(1, 0), (4, 0), (16, 0), (16, 100)] {
        let mut model = Model::default();
        model.tracker.merge = MergeConfig {
            max_rects: k,
            waste_pct,
        };
        let none = FrameEvents::default();
        let (_, first) = model.frame(&before, None, TARGET, none);
        let (damage, second) = model.frame(&after, None, TARGET, none);
        check(&first, &second, &damage).unwrap_or_else(|e| panic!("K = {k}: {e}"));
        assert!(
            damage.rects.len() <= k,
            "K = {k}: {} hình",
            damage.rects.len()
        );
        let px = |x0, y0, x1, y1| PixelBox::new(x0, y0, x1, y1).expect("hình");
        let expected = match (k, waste_pct) {
            // Hình bao của 12 biên: x [0, 89), y [0, 80).
            (1, _) | (_, 100) => vec![px(0, 0, 89, 80)],
            // Biên ô (cột c, hàng r) là [25c, 25c + 14) x [33r, 33r + 14). Ngưỡng 0 %: không cặp nào
            // thừa 0, pha K gộp 8 lần cặp thừa tuyệt đối ít nhất. Hai ô kề ngang thừa 11 x 14 = 154 px,
            // kề dọc 14 x 19 = 266 px; nhóm một hàng nối thêm ô kề ngang cũng thừa đúng 154 (khe 11 px).
            // Hoà khoá theo chỉ số nhỏ nhất (dãy sắp theo x0 rồi y0: chỉ số 3c + r) nên gộp xong hàng 0,
            // rồi hàng 1, rồi hai lần ở hàng 2: còn 4 nhóm.
            (4, _) => vec![
                px(0, 0, 89, 14),
                px(0, 33, 89, 47),
                px(0, 66, 64, 80),
                px(75, 66, 89, 80),
            ],
            // Ngưỡng 0 % và K đủ lớn: không gộp gì, đúng 12 hình trước gộp.
            _ => damage.raw.clone(),
        };
        assert_eq!(damage.rects, expected, "K = {k}, ngưỡng {waste_pct} %");
        assert_eq!(damage.px, 12 * 196, "K = {k}: px là hợp trước gộp");
    }
}

/// Chữ: biên là các quad glyph đã phát (gồm phần tràn hộp bố cục), không rỗng, và phủ pixel đổi.
#[test]
fn text_damage_is_the_glyph_ink() {
    let mut system = TextSystem::with_font_data(FONT.to_vec()).expect("font");
    let before = list(vec![seg(1, vec![text(10.0, 10.0, "Ệ ỗ jgy", RED)])]);
    let after = list(vec![seg(1, vec![text(10.0, 10.0, "Ệ ỗ jgy", GREEN)])]);
    let damage = two_frames(&before, &after, Some(&mut system)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((damage.full, damage.rects.len()), (None, 1));
    assert!(damage.px > 0);
    // Chữ toàn khoảng trắng không phát quad: không damage.
    let blank = |c| list(vec![seg(1, vec![text(10.0, 10.0, "   ", c)])]);
    let damage = two_frames(&blank(RED), &blank(GREEN), Some(&mut system)).expect("oracle");
    assert_eq!(damage.px, 0);
}

/// Chỉ đổi canh lề: damage phủ mực ở chỗ cũ lẫn chỗ mới, không lan sang khoảng giữa.
#[test]
fn changing_only_the_alignment_damages_the_old_and_the_new_ink() {
    let mut system = TextSystem::with_font_data(FONT.to_vec()).expect("font thử");
    let scene = |align| {
        let style = TextStyle::new(12.0).with_max_width(60.0).with_align(align);
        let origin = Point::new(2.0, 2.0);
        list(vec![Primitive::Text(TextPrimitive::new(
            origin,
            "l",
            Color::BLACK,
            style,
        ))])
    };
    let (left, right) = (scene(TextAlign::Left), scene(TextAlign::Right));
    let damage = two_frames(&left, &right, Some(&mut system)).expect("damage phủ mọi ô đổi");
    assert_eq!(damage.full, None);
    assert!(damage.raw.iter().any(|r| r.x0 < 10), "{:?}", damage.raw);
    assert!(damage.raw.iter().any(|r| r.x1 > 55), "{:?}", damage.raw);
    let same = two_frames(&right, &right, Some(&mut system)).expect("khung y hệt");
    assert_eq!(same.px, 0);
}

/// Khoá trùng khi dãy khoá đổi: toàn khung, đếm khoá trùng của khung này.
#[test]
fn duplicate_keys_force_a_full_frame_when_keys_change() {
    let a = || rect(10.0, 10.0, 20.0, 20.0, RED);
    let before = list(vec![seg(9, vec![a()]), seg(9, vec![a()])]);
    let after = list(vec![
        seg(9, vec![a()]),
        seg(9, vec![a()]),
        seg(1, vec![a()]),
    ]);
    let damage = two_frames(&before, &after, None).expect("oracle");
    assert_eq!(damage.full, Some(FullReason::DuplicateKeys));
    assert_eq!((damage.px, damage.duplicate_keys), (10_000, 1));
    // Cảnh ngẫu nhiên có khoá trùng (cùng đường dựng như mô hình ngẫu nhiên).
    let mut rng = Rng::new(5);
    let mut scene = Scene::random(&mut rng, Size::new(100.0, 100.0), false);
    let mut model = Model::default();
    let none = FrameEvents::default();
    model.frame(&scene.list(), None, TARGET, none);
    scene.push_duplicate_keys();
    let (damage, _) = model.frame(&scene.list(), None, TARGET, none);
    assert_eq!(damage.full, Some(FullReason::DuplicateKeys));
    assert_eq!(damage.duplicate_keys, 1);
}

/// Khoá trùng trong một mức với dãy khoá KHÔNG đổi giữa các khung (ADR 0017 QĐ-8): vẫn toàn khung
/// `DuplicateKeys` và đếm ở mọi khung còn khoá trùng, dù đường so ghép được theo vị trí. Ba chỗ: ở gốc,
/// trong mức con được ghi lại (dãy khoá của nó không đổi), và trong nhánh dùng lại nguyên (cùng `Arc`,
/// không ghi lại bên trong). Hết khoá trùng thì khung sau đi đường diff thường và damage phủ pixel đổi.
/// Đột biến bỏ điều kiện này thì các khung đó không còn toàn khung (test bắt được).
#[test]
fn duplicate_keys_force_full_frames_even_when_the_key_sequence_is_unchanged() {
    let a = || rect(10.0, 10.0, 20.0, 20.0, RED);
    let b = |c: Color| rect(50.0, 10.0, 20.0, 20.0, c);
    let twins = |c: Color| vec![seg(9, vec![a()]), seg(9, vec![b(c)])];
    let shared = Arc::new(list(twins(BLUE)));
    let shared_seg =
        || Primitive::Segment(SegmentPrimitive::new(SegmentKey(1), Arc::clone(&shared)));
    let other = |c: Color| seg(2, vec![rect(10.0, 60.0, 20.0, 20.0, c)]);
    type Build<'a> = Box<dyn Fn(Color) -> DisplayList + 'a>;
    // (tên, list theo màu, nhánh dùng lại phải có)
    let cases: Vec<(&str, Build<'_>, bool)> = vec![
        ("ở gốc", Box::new(|c| list(twins(c))), false),
        (
            "trong mức con ghi lại",
            Box::new(|c| list(vec![seg(1, twins(c)), other(c)])),
            false,
        ),
        (
            "trong nhánh dùng lại",
            Box::new(|c| list(vec![shared_seg(), other(c)])),
            true,
        ),
    ];
    let unique = |c: Color| list(vec![seg(9, vec![a()]), seg(8, vec![b(c)])]);
    let none = FrameEvents::default();
    for (name, build, reuses) in &cases {
        let mut model = Model::default();
        let (first, _) = model.frame(&build(BLUE), None, TARGET, none);
        assert_eq!(
            (first.full, first.duplicate_keys),
            (Some(FullReason::First), 1),
            "{name}"
        );
        for c in [BLUE, GREEN, GREEN] {
            let (d, _) = model.frame(&build(c), None, TARGET, none);
            assert_eq!(
                (d.full, d.duplicate_keys, d.px),
                (Some(FullReason::DuplicateKeys), 1, 10_000),
                "{name}"
            );
        }
        assert_eq!(model.reused.branches > 0, *reuses, "{name}: nhánh dùng lại");
        // Hết khoá trùng: diff thường, damage phủ pixel đổi.
        let (_, before) = model.frame(&build(GREEN), None, TARGET, none);
        let (d, now) = model.frame(&unique(GREEN), None, TARGET, none);
        assert_eq!((d.full, d.duplicate_keys), (None, 0), "{name}");
        check(&before, &now, &d).unwrap_or_else(|e| panic!("{name}: {e}"));
        // Đột biến bỏ điều kiện `DuplicateKeys`: khung có khoá trùng không còn toàn khung.
        let _m = Mutated::set(Mutation::IgnoreFull(FullReason::DuplicateKeys));
        let mut model = Model::default();
        model.frame(&build(BLUE), None, TARGET, none);
        let (d, _) = model.frame(&build(GREEN), None, TARGET, none);
        assert_eq!(d.full, None, "{name}: đột biến không lộ");
    }
}

/// Bảng toàn khung (QĐ-8) cho điều kiện thuộc môi trường khung: đổi cỡ, scale, màu xoá, hệ thống chữ,
/// thế hệ chữ; cùng thứ tự ưu tiên. Mỗi dòng cũng chạy với đột biến bỏ điều kiện đó: oracle phải đỏ.
#[test]
fn environment_changes_force_full_frames_and_ignoring_them_is_caught() {
    let content = list(vec![
        text(5.0, 5.0, "Tiếng Việt", BLUE),
        seg(1, vec![rect(10.0, 40.0, 20.0, 20.0, RED)]),
    ]);
    let none = FrameEvents::default();
    let at = |physical, scale, clear| Target {
        physical,
        scale,
        clear,
    };
    let base = at((100, 100), 1.0, Color::BLACK);
    // (tên, đích sau, đổi hệ thống chữ, nạp thêm font, lý do kỳ vọng, chỉ một điều kiện đổi)
    let cases = [
        ("không đổi", base, false, false, None, true),
        (
            "đổi cỡ",
            at((101, 100), 1.0, Color::BLACK),
            false,
            false,
            Some(FullReason::Resized),
            true,
        ),
        (
            "đổi scale",
            at((100, 100), 1.5, Color::BLACK),
            false,
            false,
            Some(FullReason::Scale),
            true,
        ),
        (
            "đổi màu xoá",
            at((100, 100), 1.0, RED),
            false,
            false,
            Some(FullReason::Clear),
            true,
        ),
        (
            "hệ thống chữ khác",
            base,
            true,
            false,
            Some(FullReason::TextGeneration),
            true,
        ),
        (
            "thế hệ chữ đổi",
            base,
            false,
            true,
            Some(FullReason::TextGeneration),
            true,
        ),
        (
            "đổi cỡ và scale: ưu tiên cỡ",
            at((90, 100), 2.0, Color::BLACK),
            false,
            false,
            Some(FullReason::Resized),
            false,
        ),
        (
            "đổi scale và màu: ưu tiên scale",
            at((100, 100), 2.0, RED),
            false,
            false,
            Some(FullReason::Scale),
            false,
        ),
    ];
    for (name, after, swap, reload, expected, alone) in cases {
        // Đột biến chỉ chạy khi một điều kiện đổi (nhiều điều kiện thì điều kiện sau vẫn bắt được).
        for mutated in [false, true].into_iter().filter(|&m| !m || alone) {
            let mut first = TextSystem::with_font_data(FONT.to_vec()).expect("font");
            let mut other = TextSystem::with_font_data(OTHER_FONT.to_vec()).expect("font");
            let mut model = Model::default();
            let (_, before) = model.frame(&content, Some(&mut first), base, none);
            if reload {
                let identity = first.identity();
                first.load_font(OTHER_FONT.to_vec()).expect("font");
                assert_ne!(
                    first.identity(),
                    identity,
                    "{name}: nạp font phải đổi thế hệ chữ"
                );
            }
            let system = if swap { &mut other } else { &mut first };
            let guard = match (mutated, expected) {
                (true, Some(reason)) => Some(Mutated::set(Mutation::IgnoreFull(reason))),
                (true, None) => continue,
                (false, _) => None,
            };
            let (damage, now) = model.frame(&content, Some(system), after, none);
            drop(guard);
            let verdict = check(&before, &now, &damage);
            if mutated {
                assert!(
                    verdict.is_err(),
                    "{name}: bỏ điều kiện {expected:?} mà oracle không đỏ"
                );
            } else {
                verdict.unwrap_or_else(|e| panic!("{name}: {e}"));
                assert_eq!(damage.full, expected, "{name}");
                if expected.is_some() {
                    assert_eq!(
                        damage.px,
                        u64::from(after.physical.0) * u64::from(after.physical.1)
                    );
                }
            }
        }
    }
    // Có/không có `TextSystem` cũng là đổi hệ thống chữ (list không có chữ).
    let plain = list(vec![seg(1, vec![rect(10.0, 40.0, 20.0, 20.0, RED)])]);
    let mut system = TextSystem::with_font_data(FONT.to_vec()).expect("font");
    let mut model = Model::default();
    model.frame(&plain, None, base, none);
    let (damage, _) = model.frame(&plain, Some(&mut system), base, none);
    assert_eq!(damage.full, Some(FullReason::TextGeneration));
}

/// Đột biến trên bảng tất định: bỏ biên cũ, bỏ biên glyph thì oracle đỏ.
#[test]
fn dropping_old_bounds_or_glyph_ink_is_caught_by_the_oracle() {
    let moved_before = list(vec![seg(1, vec![rect(10.0, 10.0, 20.0, 20.0, RED)])]);
    let moved_after = list(vec![seg(1, vec![rect(50.0, 10.0, 20.0, 20.0, RED)])]);
    two_frames(&moved_before, &moved_after, None).expect("không đột biến: oracle xanh");
    {
        let _m = Mutated::set(Mutation::NoOldBounds);
        assert!(two_frames(&moved_before, &moved_after, None).is_err());
    }
    let mut system = TextSystem::with_font_data(FONT.to_vec()).expect("font");
    let before = list(vec![seg(1, vec![text(10.0, 10.0, "xin chào", RED)])]);
    let after = list(vec![seg(1, vec![text(11.0, 10.0, "xin chào", RED)])]);
    two_frames(&before, &after, Some(&mut system)).expect("không đột biến: oracle xanh");
    let _m = Mutated::set(Mutation::NoGlyphInk);
    assert!(two_frames(&before, &after, Some(&mut system)).is_err());
}

/// Nhánh cùng con trỏ nội dung nhưng clip tại chỗ đặt đã đổi KHÔNG được dùng lại (biên đã ghi bị cắt
/// theo clip cũ): damage như dòng "đổi clip" của bảng. Đột biến bỏ điều kiện clip thì oracle đỏ (ca này
/// hiếm trong mô hình ngẫu nhiên nên kiểm ở đây).
#[test]
fn reusing_a_branch_requires_the_same_clip() {
    let content = Arc::new(list(vec![rect(10.0, 60.0, 20.0, 20.0, BLUE)]));
    let clipped = |w: f32| {
        list(vec![clip(
            0.0,
            50.0,
            w,
            w,
            vec![Primitive::Segment(SegmentPrimitive::new(
                SegmentKey(2),
                Arc::clone(&content),
            ))],
        )])
    };
    let damage = two_frames(&clipped(30.0), &clipped(25.0), None).expect("oracle");
    assert_eq!((damage.full, damage.px), (None, 484));
    // Cùng clip: dùng lại, không damage.
    let mut model = Model::default();
    let none = FrameEvents::default();
    model.frame(&clipped(30.0), None, TARGET, none);
    let (damage, _) = model.frame(&clipped(30.0), None, TARGET, none);
    assert_eq!((damage.px, model.reused.branches), (0, 1));
    let _m = Mutated::set(Mutation::ReuseIgnoresClip);
    assert!(two_frames(&clipped(30.0), &clipped(25.0), None).is_err());
}

// ---------------------------------------------------------------------------------------------------
// Mô hình ngẫu nhiên.

const SCALES: [f32; 3] = [1.0, 1.25, 1.5];
const CLEARS: [Color; 3] = [
    Color::BLACK,
    Color::rgb(1.0, 1.0, 1.0),
    Color::rgb(0.2, 0.3, 0.4),
];

/// Tổng kết một lượt mô hình ngẫu nhiên.
#[derive(Debug, Default)]
struct Tally {
    frames: u64,
    partial: u64,
    /// Khung không toàn khung có pixel đổi (test có nội dung, không rỗng).
    partial_changed: u64,
    changed_px: u64,
    damage_px: u64,
    /// Khung diff: số hình trước gộp, sau gộp, và diện tích hợp sau gộp (cộng mọi khung diff).
    raw_rects: u64,
    merged_rects: u64,
    merged_px: u64,
    /// Khung diff có texture đổi đang hiện, và số khung trong đó có pixel đổi mà danh sách bằng khung trước.
    texture_frames: u64,
    texture_only: u64,
    /// Nhánh dùng lại (cộng mọi hạt).
    reused: Reused,
}

impl Reused {
    fn plus(self, o: Self) -> Self {
        Self {
            branches: self.branches + o.branches,
            text: self.text + o.text,
            clip: self.clip + o.clip,
            viewport: self.viewport + o.viewport,
            nested_viewport: self.nested_viewport + o.nested_viewport,
            nested_segment: self.nested_segment + o.nested_segment,
            image: self.image + o.image,
        }
    }
}

/// Cảnh ngẫu nhiên qua `steps` bước mỗi hạt: đột biến cảnh, đôi khi đổi cỡ/scale/màu xoá/hệ thống chữ.
/// Mỗi khung kiểm oracle; `check_reasons`: kiểm cả lý do toàn khung đúng bảng QĐ-8 (và không toàn khung
/// khi môi trường giữ nguyên), và damage bằng ĐÚNG damage của một mô hình thứ hai chạy song song trên
/// bản sao `fresh_arcs` của cùng list (không nhánh nào dùng lại được): dùng lại nhánh không đổi kết quả.
///
/// `images`: cảnh có ảnh, và giữa hai khung texture có thể đổi, hỏng hay bị huỷ. Từ khi một texture chết, biên của nhánh dùng
/// lại có thể thừa hộp của ảnh không còn vẽ, nên phép so với mô hình thứ hai dừng ở hạt đó; oracle vẫn kiểm mọi khung.
fn run_model(
    seeds: std::ops::Range<u64>,
    steps: usize,
    check_reasons: bool,
    images: bool,
) -> Result<Tally, String> {
    let textures: Vec<TextureHandle> = if images {
        (0..4).map(TextureHandle::fake).collect()
    } else {
        Vec::new()
    };
    let mut systems = [
        TextSystem::with_font_data(FONT.to_vec()).expect("font"),
        TextSystem::with_font_data(OTHER_FONT.to_vec()).expect("font"),
    ];
    let none = FrameEvents::default();
    let mut tally = Tally::default();
    for seed in seeds {
        let mut rng = Rng::new(seed.wrapping_mul(0x5851_F42D_4C95_7F2D) ^ 0xD1B5);
        let text = seed % 2 == 0;
        let mut scene =
            Scene::with_images(&mut rng, Size::new(150.0, 110.0), text, textures.clone());
        let mut model = Model::default();
        let mut fresh = Model::default();
        for &texture in &textures {
            model.create(texture);
            fresh.create(texture);
        }
        let mut died = false;
        let mut last_list = scene.list();
        let mut target = Target {
            physical: (200, 150),
            scale: 1.0,
            clear: Color::BLACK,
        };
        let mut which: usize = 0;
        let (damage, mut before) = {
            let list = scene.list();
            if check_reasons {
                let system = pick(&mut systems, text, which);
                fresh.frame(&fresh_arcs(&list), system, target, none);
            }
            let system = pick(&mut systems, text, which);
            model.frame(&list, system, target, none)
        };
        if check_reasons && damage.full != Some(FullReason::First) {
            return Err(format!("hạt {seed}: khung đầu {:?}", damage.full));
        }
        for step in 0..steps {
            let op = scene.mutate(&mut rng);
            let mut next = target;
            if rng.chance(1, 12) {
                next.physical.0 = if next.physical.0 == 200 { 190 } else { 200 };
            }
            if rng.chance(1, 12) {
                next.scale = SCALES[(SCALES.iter().position(|&s| s == next.scale).unwrap_or(0)
                    + 1
                    + rng.below(2))
                    % SCALES.len()];
            }
            if rng.chance(1, 12) {
                next.clear = CLEARS[(CLEARS.iter().position(|&c| c == next.clear).unwrap_or(0)
                    + 1
                    + rng.below(2))
                    % CLEARS.len()];
            }
            let next_which = if text && rng.chance(1, 12) {
                1 - which
            } else {
                which
            };
            let expected = if next.physical != target.physical {
                Some(FullReason::Resized)
            } else if next.scale != target.scale {
                Some(FullReason::Scale)
            } else if next.clear != target.clear {
                Some(FullReason::Clear)
            } else if next_which != which {
                Some(FullReason::TextGeneration)
            } else {
                None
            };
            if images && rng.chance(1, 2) {
                let texture = textures[rng.below(textures.len())];
                // Hạt chia hết cho 3: không texture nào chết, mọi khung so được với mô hình thứ hai.
                let alive = seed % 3 == 0 || !rng.chance(1, 12);
                died |= !alive;
                model.change(texture, alive);
                fresh.change(texture, alive);
            }
            let list = scene.list();
            let reference = (check_reasons && !died).then(|| {
                let system = pick(&mut systems, text, next_which);
                fresh.frame(&fresh_arcs(&list), system, next, none).0
            });
            let system = pick(&mut systems, text, next_which);
            let (damage, now) = model.frame(&list, system, next, none);
            let at = || format!("hạt {seed} bước {step} ({op})");
            if let Some(reference) = reference
                && reference != damage
            {
                return Err(format!(
                    "{}: damage khi dùng lại nhánh {damage:?} khác khi không dùng lại {reference:?}",
                    at()
                ));
            }
            if check_reasons && damage.full != expected {
                return Err(format!(
                    "{}: lý do {:?}, kỳ vọng {expected:?}",
                    at(),
                    damage.full
                ));
            }
            let changed = check(&before, &now, &damage).map_err(|e| format!("{}: {e}", at()))?;
            let k = MergeConfig::DEFAULT.max_rects;
            if damage.rects.len() > k {
                return Err(format!(
                    "{}: {} hình, quá K = {k}",
                    at(),
                    damage.rects.len()
                ));
            }
            tally.frames += 1;
            tally.changed_px += changed;
            tally.damage_px += damage.px;
            if damage.full.is_none() {
                tally.raw_rects += damage.raw.len() as u64;
                tally.merged_rects += damage.rects.len() as u64;
                tally.merged_px += damage.px_merged;
                tally.partial += 1;
                if changed > 0 {
                    tally.partial_changed += 1;
                }
                tally.texture_frames += u64::from(damage.resource_rects > 0);
                tally.texture_only += u64::from(changed > 0 && list == last_list);
            }
            before = now;
            last_list = list;
            target = next;
            which = next_which;
        }
        if fresh.reused.branches > 0 {
            return Err(format!("hạt {seed}: bản sao Arc mới vẫn dùng lại nhánh"));
        }
        tally.reused = tally.reused.plus(model.reused);
    }
    Ok(tally)
}

/// Hệ thống chữ `which` khi cảnh có chữ.
fn pick(systems: &mut [TextSystem; 2], text: bool, which: usize) -> Option<&mut TextSystem> {
    if text {
        Some(&mut systems[which])
    } else {
        None
    }
}

/// Mô hình tham chiếu ngẫu nhiên (hạt cố định): damage phủ mọi ô đổi, `px` đúng, rơi về toàn khung đúng
/// bảng và chỉ khi bảng đòi.
#[test]
fn random_scenes_damage_covers_every_changed_cell() {
    let tally = run_model(0..48, 30, true, false).unwrap_or_else(|e| panic!("{e}"));
    eprintln!("mô hình damage: {tally:?}");
    // Không rỗng: phần lớn khung đi đường diff, và hơn một phần mười số khung là khung diff có pixel
    // đổi thật (phần còn lại: đột biến "same"/"touch"/ngoài khung/bị che, không đổi pixel nào).
    assert!(tally.partial * 2 > tally.frames, "{tally:?}");
    assert!(tally.partial_changed * 10 > tally.frames, "{tally:?}");
    assert!(tally.changed_px > 0 && tally.damage_px >= tally.changed_px);
    // Nhánh dùng lại thật sự xảy ra, gồm nhánh chứa chữ, clip, viewport (có viewport lồng) và segment
    // lồng: các ca này cũng qua oracle và khớp mô hình không dùng lại ở trên.
    let r = tally.reused;
    assert!(
        r.branches > 0
            && r.text > 0
            && r.clip > 0
            && r.viewport > 0
            && r.nested_viewport > 0
            && r.nested_segment > 0,
        "{r:?}"
    );
}

/// WP-IMG D1: cảnh ngẫu nhiên có ảnh mà texture đổi, hỏng hay bị huỷ giữa hai khung: damage vẫn phủ mọi ô đổi, cả khi danh
/// sách không đổi và khi ảnh nằm trong nhánh dùng lại.
#[test]
fn random_image_scenes_damage_covers_every_changed_cell() {
    let tally = run_model(0..48, 30, true, true).unwrap_or_else(|e| panic!("{e}"));
    eprintln!("mô hình damage có ảnh: {tally:?}");
    assert!(tally.partial * 2 > tally.frames, "{tally:?}");
    assert!(
        tally.texture_frames * 20 > tally.frames && tally.texture_only * 50 > tally.frames,
        "{tally:?}"
    );
    assert!(tally.reused.image > 0, "{tally:?}");
}

/// Đột biến trên mô hình ngẫu nhiên: mỗi đột biến làm oracle đỏ (không kiểm lý do, chỉ kiểm pixel).
#[test]
fn random_scenes_catch_every_mutation() {
    let mutations = [
        Mutation::NoOldBounds,
        Mutation::NoGlyphInk,
        Mutation::IgnoreFull(FullReason::Resized),
        Mutation::IgnoreFull(FullReason::Scale),
        Mutation::IgnoreFull(FullReason::Clear),
        Mutation::IgnoreFull(FullReason::TextGeneration),
        Mutation::ReuseUnconditionally,
        Mutation::MergeDropsEdge,
        Mutation::NoTextureDamage,
    ];
    for mutation in mutations {
        let _m = Mutated::set(mutation);
        match run_model(0..48, 30, false, mutation == Mutation::NoTextureDamage) {
            Ok(tally) => panic!("đột biến {mutation:?} không làm mô hình đỏ: {tally:?}"),
            Err(e) => eprintln!("{mutation:?} -> {e}"),
        }
    }
}

// ---------------------------------------------------------------------------------------------------
// Hiệu năng và bộ nhớ bản ghi.

/// `n` segment, mỗi segment một hình 8x8 (biến thể `alt` đổi màu), xếp lưới trong khung 1920x1080.
fn segments(n: usize, alt: bool) -> Vec<Arc<DisplayList>> {
    (0..n)
        .map(|i| {
            let (x, y) = ((i % 200) as f32 * 9.0, ((i / 200) % 110) as f32 * 9.0);
            let fill = if alt { GREEN } else { RED };
            Arc::new(list(vec![rect(x, y, 8.0, 8.0, fill)]))
        })
        .collect()
}

fn root(base: &[Arc<DisplayList>], alt: &[Arc<DisplayList>], changed: usize) -> DisplayList {
    let mut list = DisplayList::new();
    for (i, (b, a)) in base.iter().zip(alt).enumerate() {
        let content = if i < changed { a } else { b };
        list.push_segment(SegmentPrimitive::new(
            SegmentKey(i as u64),
            Arc::clone(content),
        ));
    }
    list
}

const BENCH_TARGET: Target = Target {
    physical: (1920, 1080),
    scale: 1.0,
    clear: Color::BLACK,
};

/// Duyệt `list` như lớp chính của bộ vẽ (không chữ, không ô lưới); `tracker = None`: không ghi damage
/// (như mức `Off`).
fn bench_walk(tracker: Option<&mut DamageTracker>, list: &DisplayList) {
    let (mut glyphs, textures) = (HashMap::new(), HashMap::new());
    Walk {
        tracker,
        paused: false,
        reused: None,
        text: None,
        identity: None,
        glyphs: &mut glyphs,
        target: BENCH_TARGET,
        covers: None,
        textures: &textures,
    }
    .list(list, PixelRect::full(BENCH_TARGET.physical));
}

/// Một khung: duyệt `list` (có hoặc không ghi damage) rồi tính damage. Trả thời gian (ns) của lượt
/// duyệt và của `finish` (0 khi không ghi).
fn timed_frame(tracker: Option<&mut DamageTracker>, list: &DisplayList) -> (u128, u128) {
    let started = Instant::now();
    match tracker {
        Some(tracker) => {
            tracker.begin(FrameEnv::new(
                BENCH_TARGET.physical,
                1.0,
                Color::BLACK,
                None,
            ));
            bench_walk(Some(&mut *tracker), list);
            let walked = started.elapsed().as_nanos();
            let finishing = Instant::now();
            std::hint::black_box(tracker.finish(list, FrameEvents::default()));
            (walked, finishing.elapsed().as_nanos())
        }
        None => {
            bench_walk(None, list);
            (started.elapsed().as_nanos(), 0)
        }
    }
}

/// Bộ nhớ bản ghi tuyến tính theo số segment (byte/segment không đổi theo cỡ).
#[test]
fn record_memory_is_linear_in_segments() {
    let per_segment = |n: usize| {
        let (base, alt) = (segments(n, false), segments(n, true));
        let mut tracker = DamageTracker::default();
        timed_frame(Some(&mut tracker), &root(&base, &alt, 0));
        timed_frame(Some(&mut tracker), &root(&base, &alt, 0));
        let (count, bytes) = tracker.recorded();
        assert_eq!(count, n);
        bytes / n
    };
    let (small, large) = (per_segment(1_000), per_segment(10_000));
    assert!(
        large <= small * 2 && small <= 2 * large,
        "{small} vs {large} byte/segment"
    );
}

/// Đo (không chạy mặc định; số có nghĩa ở `--release`):
/// `cargo test --release -p macon-engine --lib damage_bench -- --ignored --nocapture`.
///
/// "Phần damage" = (lượt duyệt có ghi + `finish`) − lượt duyệt không ghi trên cùng list, lấy phân vị của
/// hiệu từng khung. Hai cách đo trong cùng một lần chạy, mỗi cách một tracker riêng (cùng dãy khung):
/// - **lạnh** (cách của lần đo đầu): list vừa chép, lượt có ghi chạy TRƯỚC lượt không ghi, nên nó chịu
///   luôn lần đọc đầu (cache miss) nội dung list mà bộ vẽ đằng nào cũng phải đọc khi dựng instance;
/// - **nóng**: sau đó (list đã được đọc), hai lượt đổi thứ tự luân phiên; chỉ còn chi phí riêng của
///   damage (bản ghi, so, trả node).
#[test]
#[ignore = "đo hiệu năng, chạy tay ở --release"]
fn damage_bench() {
    const RUNS: usize = 201;
    let percentile = |samples: &mut [u128], p: usize| {
        samples.sort_unstable();
        samples[(samples.len() - 1) * p / 100] as f64 / 1e6
    };
    println!(
        "segment | khung | duyệt+damage p50 ms | chỉ duyệt p50 ms | lạnh: phần damage p50 ms | lạnh: p95 ms | \
         nóng: phần damage p50 ms | nóng: p95 ms | nóng: finish p50 ms | Off: forget p50 ms | \
         byte bản ghi/segment"
    );
    for n in [100, 1_000, 10_000] {
        let (base, alt) = (segments(n, false), segments(n, true));
        for (name, changed) in [("không đổi", 0), ("đổi 1", 1), ("đổi 10%", n / 10)] {
            // Khung chẵn dùng nội dung gốc, khung lẻ đổi `changed` segment đầu: mỗi khung so với khung
            // trước có đúng `changed` segment khác. Root dựng lại mỗi khung (như lớp UI), ngoài phần đo.
            let lists = [root(&base, &alt, 0), root(&base, &alt, changed)];
            let (mut cold_tracker, mut tracker) =
                (DamageTracker::default(), DamageTracker::default());
            // Mức `Off`: phần damage duy nhất còn lại của bộ vẽ là `forget` mỗi khung (không tính biên:
            // `offscreen_profile_off_computes_no_damage_geometry`).
            let mut off_tracker = DamageTracker::default();
            let (mut total, mut walk_only, mut cold, mut warm, mut finish, mut off) = (
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
            );
            for run in 0..RUNS + 10 {
                let list = lists[run % 2].clone();
                let (cold_walked, cold_finished) = timed_frame(Some(&mut cold_tracker), &list);
                let (cold_bare, _) = timed_frame(None, &list);
                let ((walked, finished), (bare, _)) = if (run / 2) % 2 == 0 {
                    let recorded = timed_frame(Some(&mut tracker), &list);
                    (recorded, timed_frame(None, &list))
                } else {
                    let bare = timed_frame(None, &list);
                    (timed_frame(Some(&mut tracker), &list), bare)
                };
                let forgetting = Instant::now();
                off_tracker.forget();
                let forgot = forgetting.elapsed().as_nanos();
                if run >= 10 {
                    off.push(forgot);
                    total.push(walked + finished);
                    walk_only.push(bare);
                    cold.push((cold_walked + cold_finished).saturating_sub(cold_bare));
                    warm.push((walked + finished).saturating_sub(bare));
                    finish.push(finished);
                }
            }
            let (_, bytes) = tracker.recorded();
            println!(
                "{n} | {name} | {:.4} | {:.4} | {:.4} | {:.4} | {:.4} | {:.4} | {:.4} | {:.6} | {}",
                percentile(&mut total, 50),
                percentile(&mut walk_only, 50),
                percentile(&mut cold, 50),
                percentile(&mut cold, 95),
                percentile(&mut warm, 50),
                percentile(&mut warm, 95),
                percentile(&mut finish, 50),
                percentile(&mut off, 50),
                bytes / n
            );
        }
    }
}
