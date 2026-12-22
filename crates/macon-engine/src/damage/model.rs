//! Cảnh ngẫu nhiên có thể đột biến cho test damage (chỉ test): PRNG tự viết (splitmix64, hạt cố định),
//! cây lệnh gồm hình, chữ, ảnh (tuỳ chọn), viewport, nhóm clip và segment lồng; mỗi segment giữ `Arc<DisplayList>` của
//! lần dựng trước cho tới khi nhánh của nó bị sửa, nên khung sau dùng lại đúng con trỏ như lớp UI có
//! cache (U-P1). Dùng chung cho mô hình CPU (`gpu/damage_tests.rs`) và test GPU (`offscreen.rs`).

use std::sync::Arc;

use crate::display_list::{
    ClipGroup, ClipShape, DisplayList, ImagePrimitive, Primitive, RectPrimitive, SegmentKey,
    SegmentPrimitive, TextPrimitive, ViewportPrimitive,
};
use crate::geometry::{Color, Point, Rect, Size};
use crate::graphics::texture::TextureHandle;
use crate::text::TextStyle;

/// splitmix64: tất định, không phụ thuộc crate ngoài (ADR 0017 Q7).
pub(crate) struct Rng(u64);

impl Rng {
    pub(crate) fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub(crate) fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Số nguyên trong `[0, n)`; `n = 0` cho 0.
    pub(crate) fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next_u64() % n as u64) as usize
        }
    }

    /// `true` với xác suất `num / den`.
    pub(crate) fn chance(&mut self, num: u64, den: u64) -> bool {
        self.next_u64() % den < num
    }

    /// Số thực trong `[lo, hi)`, lượng tử 1/8 dp (có cả toạ độ lẻ pixel).
    pub(crate) fn range(&mut self, lo: f32, hi: f32) -> f32 {
        let steps = ((hi - lo) * 8.0).max(1.0) as usize;
        lo + self.below(steps) as f32 / 8.0
    }
}

/// Một lệnh của cảnh.
#[derive(Debug, Clone)]
pub(crate) enum Item {
    Rect(RectPrimitive),
    Text(TextPrimitive),
    Image(ImagePrimitive),
    Viewport(ViewportPrimitive),
    Clip(Rect, Vec<Item>),
    Seg(u64, Group),
}

/// Nội dung một segment và `Arc` của lần dựng trước (`None`: phải dựng lại, con trỏ mới).
#[derive(Debug, Clone)]
pub(crate) struct Group {
    items: Vec<Item>,
    built: Option<Arc<DisplayList>>,
}

const PALETTE: [Color; 6] = [
    Color::rgb(0.9, 0.2, 0.2),
    Color::rgb(0.2, 0.8, 0.3),
    Color::rgb(0.2, 0.4, 0.9),
    Color::new(1.0, 1.0, 1.0, 0.5),
    Color::rgb(0.95, 0.85, 0.1),
    Color::new(0.1, 0.1, 0.1, 0.8),
];
const WORDS: [&str; 9] = [
    "Ă",
    "Tiếng Việt",
    "Ệ ỗ ặ",
    "jgy",
    "xin chào",
    "ffi",
    "  ",
    "",
    "Đặng",
];
const MAX_DEPTH: usize = 3;

/// Cảnh có thể đột biến.
#[derive(Debug, Clone)]
pub(crate) struct Scene {
    root: Vec<Item>,
    next_key: u64,
    /// Kích thước khung (dp).
    pub(crate) size: Size,
    text: bool,
    /// Texture mà ảnh của cảnh dùng; rỗng: cảnh không có ảnh (và dãy số ngẫu nhiên y như khi chưa có ảnh).
    textures: Vec<TextureHandle>,
}

/// Kết quả một bước đột biến (để in khi test đỏ).
pub(crate) type Op = &'static str;

impl Scene {
    /// Cảnh ngẫu nhiên khung `size` dp; `text`: có sinh chữ không (cần `TextSystem` khi vẽ).
    pub(crate) fn random(rng: &mut Rng, size: Size, text: bool) -> Self {
        Self::with_images(rng, size, text, Vec::new())
    }

    /// Như [`Self::random`], thêm ảnh dùng `textures`: ở mọi mức và trong nội dung viewport.
    pub(crate) fn with_images(
        rng: &mut Rng,
        size: Size,
        text: bool,
        textures: Vec<TextureHandle>,
    ) -> Self {
        let mut scene = Self {
            root: Vec::new(),
            next_key: 1,
            size,
            text,
            textures,
        };
        let count = 3 + rng.below(6);
        for _ in 0..count {
            let item = scene.item(rng, 0);
            scene.root.push(item);
        }
        scene
    }

    fn color(rng: &mut Rng) -> Color {
        PALETTE[rng.below(PALETTE.len())]
    }

    fn rect(&self, rng: &mut Rng) -> Rect {
        Rect::new(
            Point::new(
                rng.range(-8.0, self.size.width),
                rng.range(-8.0, self.size.height),
            ),
            Size::new(rng.range(0.5, 40.0), rng.range(0.5, 30.0)),
        )
    }

    /// Ảnh ngẫu nhiên, nếu cảnh có ảnh; gồm cả opacity 0 (không nhìn thấy).
    fn image(&self, rng: &mut Rng, num: u64, den: u64) -> Option<ImagePrimitive> {
        if self.textures.is_empty() || !rng.chance(num, den) {
            return None;
        }
        let texture = self.textures[rng.below(self.textures.len())];
        let opacity = [1.0, 0.5, 0.0][rng.below(3)];
        Some(ImagePrimitive::new(texture, self.rect(rng)).with_opacity(opacity))
    }

    fn leaf(&mut self, rng: &mut Rng) -> Item {
        if let Some(image) = self.image(rng, 1, 3) {
            return Item::Image(image);
        }
        match rng.below(if self.text { 8 } else { 5 }) {
            0..=3 => {
                let mut r = RectPrimitive::new(self.rect(rng), Self::color(rng));
                if rng.chance(1, 3) {
                    r = r.rounded(rng.range(0.0, 8.0));
                }
                if rng.chance(1, 3) {
                    r = r.bordered(rng.range(0.5, 3.0), Self::color(rng));
                }
                Item::Rect(r)
            }
            4 => {
                let mut content = DisplayList::new();
                content.push_rect(RectPrimitive::new(self.rect(rng), Self::color(rng)));
                if let Some(mut image) = self.image(rng, 2, 3) {
                    // Gần gốc của viewport, để thường nằm trong nó.
                    image.rect.origin = Point::new(rng.range(-4.0, 12.0), rng.range(-4.0, 12.0));
                    content.push_image(image);
                }
                if rng.chance(1, 3) {
                    // Viewport lồng (bị bỏ) và segment trong nội dung viewport (vẽ như tại chỗ).
                    content.push_viewport(ViewportPrimitive::new(
                        self.rect(rng),
                        Self::color(rng),
                        DisplayList::new(),
                    ));
                    let mut inner = DisplayList::new();
                    inner.push_rect(RectPrimitive::new(self.rect(rng), Self::color(rng)));
                    content.push_segment(SegmentPrimitive::new(SegmentKey(9_999), inner));
                }
                Item::Viewport(ViewportPrimitive::new(
                    self.rect(rng),
                    Self::color(rng),
                    content,
                ))
            }
            _ => Item::Text(TextPrimitive::new(
                Point::new(
                    rng.range(-6.0, self.size.width),
                    rng.range(-6.0, self.size.height),
                ),
                WORDS[rng.below(WORDS.len())],
                Self::color(rng),
                TextStyle::new(rng.range(9.0, 20.0)),
            )),
        }
    }

    fn item(&mut self, rng: &mut Rng, depth: usize) -> Item {
        let kind = if depth >= MAX_DEPTH { 0 } else { rng.below(6) };
        match kind {
            4 => {
                let count = rng.below(4);
                let items = (0..count).map(|_| self.item(rng, depth + 1)).collect();
                Item::Clip(self.rect(rng), items)
            }
            5 => {
                let count = rng.below(5);
                let items = (0..count).map(|_| self.item(rng, depth + 1)).collect();
                let key = self.next_key;
                self.next_key += 1;
                Item::Seg(key, Group { items, built: None })
            }
            _ => self.leaf(rng),
        }
    }

    /// `DisplayList` của cảnh. Segment không bị sửa từ lần dựng trước giữ nguyên `Arc`.
    pub(crate) fn list(&mut self) -> DisplayList {
        build(&mut self.root)
    }

    /// Đường dẫn tới mọi vùng chứa (gốc, nội dung clip, nội dung segment).
    fn containers(&self) -> Vec<Vec<usize>> {
        fn walk(items: &[Item], path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
            out.push(path.clone());
            for (i, item) in items.iter().enumerate() {
                if let Item::Clip(_, inner) | Item::Seg(_, Group { items: inner, .. }) = item {
                    path.push(i);
                    walk(inner, path, out);
                    path.pop();
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.root, &mut Vec::new(), &mut out);
        out
    }

    /// Vùng chứa ở `path`; mọi segment trên đường đi bị đánh dấu dựng lại (nhánh của chúng đổi).
    fn container_mut(&mut self, path: &[usize]) -> &mut Vec<Item> {
        let mut items = &mut self.root;
        for &i in path {
            items = match &mut items[i] {
                Item::Clip(_, inner) => inner,
                Item::Seg(_, group) => {
                    group.built = None;
                    &mut group.items
                }
                _ => unreachable!("đường dẫn chỉ đi qua vùng chứa"),
            };
        }
        items
    }

    /// Một đột biến ngẫu nhiên; trả tên thao tác.
    pub(crate) fn mutate(&mut self, rng: &mut Rng) -> Op {
        let containers = self.containers();
        let path = containers[rng.below(containers.len())].clone();
        let depth = path.len();
        match rng.below(9) {
            0 | 1 => {
                let item = self.item(rng, depth);
                let target = self.container_mut(&path);
                let at = rng.below(target.len() + 1);
                target.insert(at, item);
                "add"
            }
            2 => {
                let target = self.container_mut(&path);
                if target.is_empty() {
                    return "noop";
                }
                let at = rng.below(target.len());
                target.remove(at);
                "remove"
            }
            3 => {
                let target = self.container_mut(&path);
                if target.len() < 2 {
                    return "noop";
                }
                let (a, b) = (rng.below(target.len()), rng.below(target.len()));
                target.swap(a, b);
                "swap"
            }
            4 | 5 => {
                let leaf = self.leaf(rng);
                let target = self.container_mut(&path);
                let leaves: Vec<usize> = (0..target.len())
                    .filter(|&i| !matches!(target[i], Item::Clip(..) | Item::Seg(..)))
                    .collect();
                if leaves.is_empty() {
                    return "noop";
                }
                let at = leaves[rng.below(leaves.len())];
                let changed = match (&target[at], leaf) {
                    // Đổi nhỏ: chỉ màu hoặc chỉ vị trí, để có cả damage nhỏ.
                    (Item::Rect(old), _) if rng.chance(1, 2) => {
                        let mut r = old.clone();
                        r.fill = Self::color(rng);
                        Item::Rect(r)
                    }
                    (Item::Text(old), _) if rng.chance(1, 2) => {
                        let mut t = old.clone();
                        t.origin.x += 1.0;
                        Item::Text(t)
                    }
                    (_, leaf) => leaf,
                };
                target[at] = changed;
                "change"
            }
            6 => {
                let rect = self.rect(rng);
                let target = self.container_mut(&path);
                let clips: Vec<usize> = (0..target.len())
                    .filter(|&i| matches!(target[i], Item::Clip(..)))
                    .collect();
                if clips.is_empty() {
                    return "noop";
                }
                if let Item::Clip(r, _) = &mut target[clips[rng.below(clips.len())]] {
                    *r = rect;
                }
                "clip"
            }
            7 => {
                // Dựng lại một segment với nội dung y hệt (con trỏ mới, `==` vẫn đúng).
                let target = self.container_mut(&path);
                for item in target.iter_mut() {
                    if let Item::Seg(_, group) = item {
                        group.built = None;
                        return "touch";
                    }
                }
                "noop"
            }
            _ => "same",
        }
    }

    /// Thêm hai segment cùng khoá vào gốc (test khoá trùng).
    pub(crate) fn push_duplicate_keys(&mut self) {
        for _ in 0..2 {
            self.root.push(Item::Seg(
                u64::MAX,
                Group {
                    items: Vec::new(),
                    built: None,
                },
            ));
        }
    }
}

fn build(items: &mut [Item]) -> DisplayList {
    let mut list = DisplayList::new();
    for item in items {
        match item {
            Item::Rect(r) => list.push_rect(r.clone()),
            Item::Text(t) => list.push_text(t.clone()),
            Item::Image(i) => list.push_image(*i),
            Item::Viewport(v) => list.push_viewport(v.clone()),
            Item::Clip(rect, inner) => list.push_clip(
                ClipGroup::new(ClipShape::Rect(*rect), build(inner)).expect("clip hợp lệ"),
            ),
            Item::Seg(key, group) => {
                if group.built.is_none() {
                    group.built = Some(Arc::new(build(&mut group.items)));
                }
                let content = Arc::clone(group.built.as_ref().expect("vừa dựng"));
                list.push_segment(SegmentPrimitive::new(SegmentKey(*key), content));
            }
        }
    }
    list
}

/// Bản trải phẳng hoàn toàn của `list`: mọi segment (kể cả trong nhóm clip và nội dung viewport) thay
/// bằng nội dung của nó tại chỗ; cấu trúc clip/viewport giữ nguyên. Dựng bằng API công khai
/// (`iter_flat` ở mỗi tầng), như bộ dump golden của macon-ui sẽ làm.
pub(crate) fn flatten(list: &DisplayList) -> DisplayList {
    let mut out = DisplayList::new();
    for primitive in list.iter_flat() {
        match primitive {
            Primitive::Clip(group) => out.push_clip(
                ClipGroup::new(group.shape().clone(), flatten(group.content())).expect("clip"),
            ),
            Primitive::Viewport(v) => out.push_viewport(ViewportPrimitive::new(
                v.rect,
                v.background,
                flatten(&v.content),
            )),
            other => out.push(other.clone()),
        }
    }
    out
}
