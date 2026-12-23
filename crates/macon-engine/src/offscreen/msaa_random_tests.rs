//! Bộ ngẫu nhiên GPU của WP-MSAA b8 (`changes/WP-MSAA.md` 6.3, 6.5): 2.000 ca, hạt giống cố định [`SEED`], mỗi ca vẽ cùng
//! một display list ở `Off` và `X4`. Cảnh: hình (bo góc, viền, alpha), gradient tuyến tính và xuyên tâm, bóng ngoài và
//! trong, chữ, 0–4 viewport (cỡ trùng nhau, trùng cỡ đích, và khác nhau; có chữ và clip bên trong), clip lồng tới ba mức (cả
//! quanh viewport), bốn scale, nền đục và trong suốt, cờ `R`. Ngân sách theo sáu loại: đủ, thiếu vừa, thiếu nhiều, `R` vừa
//! khít và `R` thiếu một byte (hai điều kiện của 6.5, trên cảnh có viewport và ô rảnh của khung trước), và ngẫu nhiên quanh
//! các ngưỡng. Làn `R` lặp lại nguyên khung trước ở nửa số khung: cảnh mới mỗi khung là damage lớn liên tiếp, engine vẽ
//! thẳng và bỏ `R` (`N_LARGE_STREAK`), nên không có ca 6.5 nào nếu không lặp. Cỡ chữ lấy từ một tập nhỏ để atlas glyph
//! không đầy (khung vẽ lại thì `instance_bytes` cộng cả lần vẽ bỏ dở).
//!
//! Mỗi ca đòi:
//!
//! - **4 mẫu**: mỗi pixel lệch `Off` tối đa MỘT mã ở texel của đích, theo quy tắc nền của 6.3: nền đục ⇒ ảnh lệch ≤ 1/255
//!   mỗi kênh; nền trong suốt ⇒ không áp trần 1/255 lên ảnh mà đòi hai pixel đến được từ hai texel lệch tối đa một mã
//!   (`msaa_tests::one_texel_code_apart`). Adapter lọt scissor (phép dò trả `KnownLeak` trên device của chính bộ vẽ): pixel
//!   ngoài quy tắc đó chỉ được tha khi nằm ở hàng kề trên hay cột kề trái của một scissor mà cảnh dùng (tính như
//!   `gpu/clip.rs` `PixelRect::from_clip` và `gpu/target.rs` `viewport_placement`) VÀ lệch đúng kiểu mà phép dò chứng minh:
//!   phủ một phần, tối đa 3 trong 4 mẫu ([`leak_like`]); đếm và in số pixel được tha. Adapter sạch: không tha gì.
//! - **hạ mẫu**: ảnh giống từng byte `Off` (I-7) ở MỌI khung hạ mẫu hai bên cùng vẽ được, kể cả khi bộ đếm bỏ khác nhau;
//!   `effects_degraded` = 1 cho khung và cộng dồn đúng.
//! - **I-6**: `Off` vẽ đủ ⇒ `X4` vẽ đủ (cùng số pass, cùng byte instance); `Off` bỏ bớt ⇒ không bộ đếm nào của `X4` lớn hơn
//!   của `Off` (sáu bộ đếm: `over_budget`, `rects_dropped`, `viewports_skipped`, `glyphs_dropped`, `texts_skipped`, và
//!   `effects_skipped`, gradient tô bằng màu lùi khi thiếu chỗ cho dữ liệu), trừ dạng ngoại lệ đã chốt (`Off` giữ texture
//!   viewport rảnh của khung trước mà bỏ một hình; mục 10, b4 fix1). **Giới hạn:** I-6 giới hạn ngoại lệ theo THỨ TỰ
//!   (`X4` không bỏ gì đứng trước primitive đầu tiên mà `Off` bỏ), mà ở đây chỉ có bộ đếm: khi `Off` bỏ bớt và còn ô rảnh,
//!   mọi mức tăng ở bộ đếm của `X4` đều qua, kể cả khi `X4` bỏ một primitive SỚM hơn. Thứ tự và danh tính từng primitive
//!   do `msaa_budget_tests::x4_drops_the_primitives_that_off_drops` kiểm (đọc ảnh, cảnh cố định; đột biến MS-88: `X4` bỏ
//!   một hình để vẽ glyph sau nó). `X4` bỏ ít hơn `Off` thì hai ảnh khác nội dung: ca 4 mẫu đó chỉ kiểm bộ đếm, không so
//!   ảnh (đếm và in `unequal_drops`).
//! - I-5 (không bước nào vượt trần, nhật ký `admit_log`), một submit, mọi pass cùng số mẫu.
//! - 6.5: `R` giữ cỡ của khung, trần `đủ` ⇒ 4 mẫu, `R` bị thả, không cấp lại; trần `đủ − 1` ⇒ 1 mẫu, `R` giữ, không `Shed`,
//!   cùng đường với `Off`. Trần ≥ `đủ + R` ⇒ 4 mẫu và `R` giữ: cùng byte, không cấp lại, không `Absent` (N1, N2 không thả
//!   `R`; ô rảnh nhường trước `R`).
//!
//! Khẳng định nào đỏ cũng ghi test, mức MSAA, scale, hạt giống, số ca, pixel và kỳ vọng, để log CI (WARP, lavapipe) đủ
//! chẩn đoán. Trần của mỗi ca tính bằng số học của test như `msaa_scene_tests`; nhu cầu instance và texture viewport đo ở
//! một bộ vẽ `Off` thứ ba không giới hạn ngân sách.

use super::msaa_budget_tests::{
    START, attachment_bytes, degraded, fixed_bytes, renderer, target_bytes, text_system,
};
use super::msaa_tests::{one_texel_code_apart, probe};
use super::*;

use crate::display_list::{ClipGroup, ClipShape, RectPrimitive, TextPrimitive, ViewportPrimitive};
use crate::geometry::{Point, Rect};
use crate::gpu::msaa_probe_tests::scissor_probe::Verdict;
use crate::gpu::{MSAA_SAMPLES, admit_log};
use crate::graphics::effect::BoxShadow;
use crate::graphics::gradient::{GradientStop, LinearGradient, Paint, RadialGradient, Spread};
use crate::profile::SceneTargetState;
use crate::text::TextStyle;

const TEST: &str = "offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code";
/// Hạt giống của bộ ngẫu nhiên (in ở đầu và cuối lượt, và trong mọi thông báo đỏ).
const SEED: u64 = 0x5eed_0b08_4a4a_2000;
/// Số ca mỗi làn (`R` tắt, `R` bật): tổng 2.000.
const CASES_PER_LANE: u32 = 1_000;
const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];
/// Cỡ đích (dp).
const AREAS: [(f32, f32); 3] = [(64.0, 48.0), (96.0, 64.0), (80.0, 80.0)];
/// Cỡ viewport (dp): hai cỡ trùng nhau hay gặp, một cỡ khác; cỡ đích chọn riêng.
const VIEW_SIZES: [(f32, f32); 3] = [(12.0, 12.0), (16.0, 10.0), (20.0, 14.0)];
const OPAQUE: Color = Color::rgb(0.12, 0.14, 0.18);
const CHARS: [&str; 10] = ["a", "Đ", "H", "ồ", "n", "g", "4", "x", "q", "z"];
/// Cỡ chữ (dp): tập nhỏ cố định để atlas glyph không bao giờ đầy. Atlas đầy thì khung vẽ lại, `instance_bytes` cộng cả lần
/// vẽ bỏ dở (lượt đầu: ca 802 dư đúng phần đó so với trần), và atlas của `Off` và `X4` đầy ở glyph khác nhau.
const TEXT_SIZES: [f32; 4] = [9.0, 11.0, 13.0, 15.5];
const MAX_VIEWPORTS: u32 = 4;

/// PRNG tất định (xorshift64*), như các test ngẫu nhiên khác của crate.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn below(&mut self, n: u64) -> u64 {
        (self.next() >> 16) % n
    }

    fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1_u64 << 24) as f32
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }

    fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }

    fn color(&mut self, alpha: f32) -> Color {
        Color::new(self.unit(), self.unit(), self.unit(), alpha)
    }

    /// Màu ngẫu nhiên có alpha trong `[lo, hi)`.
    fn tint(&mut self, lo: f32, hi: f32) -> Color {
        let alpha = self.range(lo, hi);
        self.color(alpha)
    }
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

/// Một clip của cảnh: chuỗi hình clip từ ngoài vào trong (dp, toạ độ của đích mà nó cắt), và viewport chứa nó (`None`: lớp
/// chính).
#[derive(Clone)]
struct Clip {
    viewport: Option<Rect>,
    chain: Vec<Rect>,
}

/// Cảnh của một ca và những gì test cần biết về nó.
#[derive(Clone)]
struct Scene {
    list: DisplayList,
    clips: Vec<Clip>,
    viewports: u32,
    text: bool,
}

/// Dựng cảnh ngẫu nhiên.
struct Builder<'a> {
    rng: &'a mut Rng,
    area: Size,
    clips: Vec<Clip>,
    viewports: u32,
    /// Số viewport mà cảnh nhắm tới (0–4).
    wanted: u32,
    text: bool,
}

impl Builder<'_> {
    /// Hình ngẫu nhiên trong vùng `w × h` (dp): màu đặc hay gradient, bo góc, viền, alpha, bóng ngoài và trong.
    fn shape(&mut self, (w, h): (f32, f32)) -> RectPrimitive {
        let rng = &mut *self.rng;
        let (sw, sh) = (rng.range(2.0, 26.0), rng.range(2.0, 26.0));
        let (x, y) = (rng.range(-4.0, w - 2.0), rng.range(-4.0, h - 2.0));
        let alpha = if rng.chance(0.4) {
            1.0
        } else {
            rng.range(0.05, 1.0)
        };
        let mut shape = RectPrimitive::new(rect(x, y, sw, sh), rng.color(alpha));
        if rng.chance(0.6) {
            shape = shape.rounded(rng.range(0.0, 10.0));
        }
        if rng.chance(0.3) {
            let a = rng.unit();
            shape = shape.bordered(rng.range(0.25, 3.0), rng.color(a));
        }
        match rng.below(5) {
            0 => {
                let stops = vec![
                    GradientStop::new(0.0, rng.tint(0.2, 1.0)),
                    GradientStop::new(1.0, rng.tint(0.2, 1.0)),
                ];
                let spread =
                    [Spread::Clamp, Spread::Repeat, Spread::Reflect][rng.below(3) as usize];
                let to = Point::new(x + rng.range(1.0, sw), y + rng.range(0.0, sh));
                let gradient = LinearGradient::new(Point::new(x, y), to, stops, spread)
                    .expect("gradient tuyến tính");
                shape = shape.with_paint(Paint::Linear(gradient));
            }
            1 => {
                let stops = vec![
                    GradientStop::new(0.0, rng.color(1.0)),
                    GradientStop::new(1.0, rng.tint(0.0, 1.0)),
                ];
                let center = Point::new(x + sw / 2.0, y + sh / 2.0);
                let gradient =
                    RadialGradient::new(center, rng.range(1.0, 14.0), stops, Spread::Clamp)
                        .expect("gradient xuyên tâm");
                shape = shape.with_paint(Paint::Radial(gradient));
            }
            _ => {}
        }
        if rng.chance(0.3) {
            let alpha = rng.range(0.1, 1.0);
            shape = shape.with_shadow(BoxShadow::new(
                Point::new(rng.range(-3.0, 3.0), rng.range(-3.0, 3.0)),
                rng.range(0.0, 4.0),
                rng.color(alpha),
            ));
        }
        if rng.chance(0.15) {
            let alpha = rng.range(0.1, 1.0);
            shape = shape.with_inner_shadow(BoxShadow::new(
                Point::new(rng.range(-2.0, 2.0), rng.range(-2.0, 2.0)),
                rng.range(0.0, 3.0),
                rng.color(alpha),
            ));
        }
        shape
    }

    /// Một dòng chữ ngẫu nhiên (mỗi ký tự một glyph) trong vùng `w × h`.
    fn text(&mut self, (w, h): (f32, f32)) -> TextPrimitive {
        self.text = true;
        let rng = &mut *self.rng;
        let content: String = (0..1 + rng.below(8))
            .map(|_| CHARS[rng.below(CHARS.len() as u64) as usize])
            .collect();
        let alpha = rng.range(0.5, 1.0);
        TextPrimitive::new(
            Point::new(rng.range(-2.0, w - 4.0), rng.range(0.0, h - 4.0)),
            content,
            rng.color(alpha),
            TextStyle::new(TEXT_SIZES[rng.below(TEXT_SIZES.len() as u64) as usize]),
        )
    }

    /// Hình clip ngẫu nhiên trong vùng `w × h`: gốc lệch lưới pixel, có thể chạm hay ra ngoài mép.
    fn clip_rect(&mut self, (w, h): (f32, f32)) -> Rect {
        let rng = &mut *self.rng;
        let (cw, ch) = (rng.range(4.0, w), rng.range(4.0, h));
        let x = if rng.chance(0.15) {
            0.0
        } else {
            rng.range(-4.0, w - 3.0)
        };
        let y = if rng.chance(0.15) {
            0.0
        } else {
            rng.range(-4.0, h - 3.0)
        };
        rect(x, y, cw, ch)
    }

    /// Một viewport ở lớp chính (toạ độ của đích), nằm trọn trong đích; nội dung có hình, có khi chữ và clip.
    fn viewport(&mut self) -> ViewportPrimitive {
        self.viewports += 1;
        let (w, h) = if self.rng.chance(0.1) {
            (self.area.width, self.area.height)
        } else {
            VIEW_SIZES[self.rng.below(VIEW_SIZES.len() as u64) as usize]
        };
        let snap = |v: f32, rng: &mut Rng| if rng.chance(0.5) { v.floor() } else { v };
        let x = snap(self.rng.range(0.0, self.area.width - w), self.rng);
        let y = snap(self.rng.range(0.0, self.area.height - h), self.rng);
        let area = rect(x, y, w, h);
        let mut content = DisplayList::new();
        for _ in 0..1 + self.rng.below(3) {
            content.push_rect(self.shape((w, h)));
        }
        if self.rng.chance(0.25) {
            content.push_text(self.text((w, h)));
        }
        if self.rng.chance(0.4) {
            let clip = self.clip_rect((w, h));
            let mut inner = DisplayList::new();
            for _ in 0..1 + self.rng.below(2) {
                inner.push_rect(self.shape((w, h)));
            }
            let mut chain = vec![clip];
            if self.rng.chance(0.4) {
                let nested = self.clip_rect((w, h));
                let mut deeper = DisplayList::new();
                deeper.push_rect(self.shape((w, h)));
                self.clips.push(Clip {
                    viewport: Some(area),
                    chain: vec![clip, nested],
                });
                inner.push_clip(ClipGroup::new(ClipShape::Rect(nested), deeper).expect("clip"));
                chain.truncate(1);
            }
            self.clips.push(Clip {
                viewport: Some(area),
                chain,
            });
            content.push_clip(ClipGroup::new(ClipShape::Rect(clip), inner).expect("clip"));
        }
        let alpha = if self.rng.chance(0.5) {
            1.0
        } else {
            self.rng.unit()
        };
        let background = self.rng.color(alpha);
        ViewportPrimitive::new(area, background, content)
    }

    /// Nội dung của lớp chính hay của một clip ở độ sâu `depth` (chuỗi clip `chain`, toạ độ của đích).
    fn content(&mut self, depth: usize, chain: &[Rect]) -> DisplayList {
        let area = (self.area.width, self.area.height);
        let mut list = DisplayList::new();
        let items = if depth == 0 {
            2 + self.rng.below(9)
        } else {
            1 + self.rng.below(4)
        };
        for _ in 0..items {
            match self.rng.below(20) {
                0..=11 => list.push_rect(self.shape(area)),
                12..=13 => list.push_text(self.text(area)),
                14..=16 if depth < 3 => {
                    let clip = self.clip_rect(area);
                    let chain: Vec<Rect> = chain.iter().copied().chain([clip]).collect();
                    let inner = self.content(depth + 1, &chain);
                    self.clips.push(Clip {
                        viewport: None,
                        chain,
                    });
                    list.push_clip(ClipGroup::new(ClipShape::Rect(clip), inner).expect("clip"));
                }
                _ if self.viewports < self.wanted => list.push_viewport(self.viewport()),
                _ => list.push_rect(self.shape(area)),
            }
        }
        list
    }
}

/// Cảnh ngẫu nhiên trên đích `area`.
fn random_scene(rng: &mut Rng, area: Size) -> Scene {
    let wanted = rng.below(u64::from(MAX_VIEWPORTS) + 1) as u32;
    let mut builder = Builder {
        rng,
        area,
        clips: Vec::new(),
        viewports: 0,
        wanted,
        text: false,
    };
    let mut list = builder.content(0, &[]);
    while builder.viewports < wanted {
        list.push_viewport(builder.viewport());
    }
    Scene {
        list,
        clips: builder.clips,
        viewports: builder.viewports,
        text: builder.text,
    }
}

/// Hình pixel `[x0, x1) × [y0, y1)`.
type Pixels = (i64, i64, i64, i64);

/// Cỡ pixel của cạnh `dp`, như `gpu/target.rs` `ceil_size`: làm tròn lên, phần dư tới 1/256 px bị bỏ.
pub(super) fn length_px(dp: f32, scale: f32) -> i64 {
    let px = (dp * scale).max(0.0);
    let whole = px.floor();
    whole as i64 + i64::from(px - whole > if whole > 0.0 { 1.0 / 256.0 } else { 0.0 })
}

/// Như `gpu/clip.rs` `PixelRect::from_clip`: gốc làm tròn, cỡ [`length_px`].
fn from_clip(r: Rect, scale: f32) -> Pixels {
    let x0 = (r.origin.x * scale).round() as i64;
    let y0 = (r.origin.y * scale).round() as i64;
    let w = length_px(r.size.width, scale);
    let h = length_px(r.size.height, scale);
    (x0, y0, x0 + w, y0 + h)
}

fn intersect(a: Pixels, b: Pixels) -> Option<Pixels> {
    let r = (a.0.max(b.0), a.1.max(b.1), a.2.min(b.2), a.3.min(b.3));
    (r.0 < r.2 && r.1 < r.3).then_some(r)
}

/// Vùng bị trừ trên adapter lọt (3.9): hàng kề trên và cột kề trái (kể cả góc) của scissor của mọi clip, trong toạ độ đích.
/// Scissor của clip = giao các hình của chuỗi và cỡ đích của nó (lớp chính, hay texture viewport rồi dời theo gốc của
/// viewport như `viewport_placement`).
fn leak_zone(clips: &[Clip], scale: f32, (width, height): (u32, u32)) -> Vec<bool> {
    let mut zone = vec![false; width as usize * height as usize];
    let mut mark = |x: i64, y: i64| {
        if (0..i64::from(width)).contains(&x) && (0..i64::from(height)).contains(&y) {
            zone[(y * i64::from(width) + x) as usize] = true;
        }
    };
    for clip in clips {
        let (origin, full) = match clip.viewport {
            Some(v) => {
                let (x, y, x1, y1) = from_clip(v, scale);
                ((x, y), (0, 0, x1 - x, y1 - y))
            }
            None => ((0, 0), (0, 0, i64::from(width), i64::from(height))),
        };
        let scissor = clip
            .chain
            .iter()
            .try_fold(full, |acc, r| intersect(acc, from_clip(*r, scale)));
        let Some((x0, y0, x1, y1)) = scissor else {
            continue;
        };
        let (x0, y0, x1, y1) = (x0 + origin.0, y0 + origin.1, x1 + origin.0, y1 + origin.1);
        for x in x0 - 1..x1 {
            mark(x, y0 - 1);
        }
        for y in y0 - 1..y1 {
            mark(x0 - 1, y);
        }
    }
    zone
}

/// Một lần thử ở scale và nền của ca, đồng hồ đứng yên (ô rảnh chỉ già theo số khung).
fn frame(
    r: &mut OffscreenRenderer,
    list: &DisplayList,
    area: Size,
    scale: f32,
    clear: Color,
    text: &mut TextSystem,
) -> (Result<Image, Error>, FrameWork) {
    r.render_attempt(
        1,
        ProfileLevel::Counters,
        list,
        area,
        scale,
        clear,
        Some(text),
        &|| *START,
    )
}

/// Kết quả so ảnh 4 mẫu với `Off`.
#[derive(Default)]
struct Judged {
    /// Pixel khác byte nhưng trong một mã texel.
    differing: u64,
    /// Lệch lớn nhất (mã của ảnh) trong số đó.
    max: u8,
    /// Pixel ngoài một mã texel được tha vì lọt scissor (trong vùng trừ, lệch kiểu [`leak_like`]).
    excluded: u64,
}

/// Phán quyết cho một pixel `X4` so với pixel `Off` cùng chỗ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PixelVerdict {
    /// Giống từng byte.
    Same,
    /// Trong một mã texel theo quy tắc nền của 6.3.
    Within,
    /// Ngoài quy tắc đó, nhưng trong vùng trừ và lệch đúng kiểu lọt đã biết: được tha.
    Leak,
    /// Sai: test đỏ.
    Wrong,
}

/// Mã texel (sRGB, đã nhân alpha) cho ra kênh `c` của pixel ảnh `p` sau `read_back` (`straight_channel`).
fn texel_codes(p: [u8; 4], c: usize) -> impl Iterator<Item = u8> {
    (0..=255_u8).filter(move |&code| straight_channel(code, p[3]) == p[c])
}

/// Pixel `x4` có thể là pixel `off` bị lọt scissor kiểu phép dò chứng minh không (3.9, `tests/common/scissor_probe.rs`
/// `classify_scene`: pixel lọt có độ phủ một phần, 1..3 trong 4 mẫu, không bao giờ đủ 4). Mẫu không bị lọt giữ giá trị của
/// `Off`; mẫu bị lọt có giá trị bất kỳ trong `[0, 1]`; resolve lấy trung bình tuyến tính (texel đã nhân alpha, hợp màu là
/// tuyến tính nên qua cả blit viewport). Vậy mỗi kênh tuyến tính của texel `X4` nằm trong `[v/4, v/4 + 3/4]` với `v` của
/// texel `Off`: lệch quá phần đó (vd. `Off` đen, `X4` trắng: phủ đủ 4 mẫu) không phải kiểu lọt đã biết. Dung sai hai mã
/// phía `X4` (mức của phép dò ± 1 mã, cộng làm tròn). Pixel thuộc vùng của hai scissor (hàng trên của một cái, cột trái của
/// cái kia): phép dò chỉ đo từng scissor; với bảng vị trí chuẩn, mẫu 0 ở góc trên-trái không lọt ở hàng trên (lọt các mẫu
/// dưới) lẫn cột trái (lọt các mẫu phải), nên vẫn tối đa 3 mẫu: suy ra từ số đo 187/137 của 2.4, chưa có phép dò riêng.
fn leak_like(off: [u8; 4], x4: [u8; 4]) -> bool {
    const SLACK: u8 = 2;
    let within = |v: f32, code: u8| {
        srgb8_to_linear(code.saturating_add(SLACK)) >= v / 4.0
            && srgb8_to_linear(code.saturating_sub(SLACK)) <= v / 4.0 + 0.75
    };
    let (a, b) = (f32::from(off[3]) / 255.0, f32::from(x4[3]) / 255.0);
    let slack = f32::from(SLACK) / 255.0;
    b + slack >= a / 4.0
        && b - slack <= a / 4.0 + 0.75
        && (0..3).all(|c| {
            texel_codes(off, c).any(|t| {
                let v = srgb8_to_linear(t);
                texel_codes(x4, c).any(|u| within(v, u))
            })
        })
}

/// Phán quyết theo quy tắc nền của 6.3 (`opaque`: nền đục); `in_zone`: pixel ở vùng trừ của adapter lọt (adapter sạch: luôn
/// `false`).
fn pixel_verdict(off: [u8; 4], x4: [u8; 4], opaque: bool, in_zone: bool) -> PixelVerdict {
    if off == x4 {
        return PixelVerdict::Same;
    }
    let within = if opaque {
        (0..4).all(|c| off[c].abs_diff(x4[c]) <= 1)
    } else {
        one_texel_code_apart(off, x4)
    };
    if within {
        PixelVerdict::Within
    } else if in_zone && leak_like(off, x4) {
        PixelVerdict::Leak
    } else {
        PixelVerdict::Wrong
    }
}

/// So `x4` với `off` theo quy tắc nền của 6.3; pixel ngoài quy tắc chỉ được tha khi nằm trong `zone` và lệch kiểu lọt.
fn judge(off: &Image, x4: &Image, opaque: bool, zone: &[bool], what: &str) -> Judged {
    assert_eq!(
        (off.width, off.height),
        (x4.width, x4.height),
        "{what}: cỡ ảnh"
    );
    let mut judged = Judged::default();
    for y in 0..off.height {
        for x in 0..off.width {
            let (a, b) = (off.pixel(x, y), x4.pixel(x, y));
            let in_zone = zone[(y * off.width + x) as usize];
            let verdict = pixel_verdict(a, b, opaque, in_zone);
            assert!(
                verdict != PixelVerdict::Wrong,
                "{what} pixel=({x}, {y}) Off={a:?} X4={b:?} vùng trừ={in_zone}: X4 phải lệch Off tối đa một mã ở texel của \
                 đích ({}); trong vùng trừ của adapter lọt chỉ tha độ phủ một phần (tối đa 3/4 mẫu)",
                if opaque {
                    "nền đục: ảnh lệch <= 1/255 mỗi kênh"
                } else {
                    "nền trong suốt: hai pixel đến từ hai texel lệch <= 1 mã"
                }
            );
            match verdict {
                PixelVerdict::Within => {
                    judged.differing += 1;
                    judged.max = (0..4).fold(judged.max, |m, c| m.max(a[c].abs_diff(b[c])));
                }
                PixelVerdict::Leak => judged.excluded += 1,
                PixelVerdict::Same | PixelVerdict::Wrong => {}
            }
        }
    }
    judged
}

/// Byte texture 1 mẫu, 4 byte mỗi pixel (`R`, texture viewport).
fn texture_bytes((w, h): (u32, u32)) -> u64 {
    u64::from(w) * u64::from(h) * 4
}

/// Loại ngân sách của một ca.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Budget {
    /// Đủ cho mọi attachment và `R`: 4 mẫu.
    Enough,
    /// Đủ cho khung 1 mẫu, thiếu cho attachment: hạ mẫu, ảnh như `Off`.
    ShortForAttachments,
    /// Thiếu cả cho khung 1 mẫu: `Off` bỏ bớt.
    ShortForFrame,
    /// 6.5, `R` giữ cỡ của khung: trần đúng bằng `đủ` (thả `R` thì vừa khít).
    SceneExact,
    /// 6.5, `R` giữ cỡ của khung: trần `đủ − 1` (thả `R` vẫn thiếu một byte).
    SceneShort,
    /// Ngẫu nhiên giữa khung 1 mẫu và hơn mọi ngưỡng.
    Around,
}

/// Bộ đếm của cả lượt.
#[derive(Default, Debug)]
struct Tally {
    four: u32,
    single: u32,
    refused: u32,
    off_dropped: u32,
    traded: u32,
    /// Khung của làn `R` lặp lại nguyên khung trước.
    repeated: u32,
    /// Ca cả hai vẽ được mà số bỏ khác nhau (`X4` bỏ ít hơn): không so ảnh.
    unequal_drops: u32,
    scene_exact: u32,
    scene_short: u32,
    /// Ca 6.5 (cả hai loại) trên cảnh có viewport khi bộ vẽ 4 mẫu còn ô rảnh của khung trước.
    scene_with_views_and_idle: u32,
    scene_kept_at_n1_n2: u32,
    /// Trong số đó, ca bộ vẽ 4 mẫu có ô rảnh trước khung (ô rảnh phải nhường trước `R`).
    scene_kept_with_idle: u32,
    transparent_four: u32,
    viewports: [u32; 5],
    shared_size: u32,
    clipped: u32,
    texts: u32,
    differing_images: u32,
    differing_pixels: u64,
    max_opaque: u8,
    max_transparent: u8,
    zone_pixels: u64,
    excluded_pixels: u64,
    compared_pixels: u64,
}

impl Tally {
    /// Mọi bộ đếm, một dòng `tên=giá trị` (dòng `MEASURED` của lượt).
    fn line(&self) -> String {
        let t = self;
        format!(
            "four={} single={} refused={} off_dropped={} traded={} repeated={} unequal_drops={} scene_exact={} scene_short={} \
             scene_with_views_and_idle={} scene_kept_at_n1_n2={} scene_kept_with_idle={} transparent_four={} viewports={:?} shared_size={} \
             clipped={} texts={} differing_images={} differing_pixels={} max_diff_opaque={} max_diff_transparent={} \
             compared_pixels={} zone_pixels={} excluded_pixels={}",
            t.four,
            t.single,
            t.refused,
            t.off_dropped,
            t.traded,
            t.repeated,
            t.unequal_drops,
            t.scene_exact,
            t.scene_short,
            t.scene_with_views_and_idle,
            t.scene_kept_at_n1_n2,
            t.scene_kept_with_idle,
            t.transparent_four,
            t.viewports,
            t.shared_size,
            t.clipped,
            t.texts,
            t.differing_images,
            t.differing_pixels,
            t.max_opaque,
            t.max_transparent,
            t.compared_pixels,
            t.zone_pixels,
            t.excluded_pixels
        )
    }
}

/// 6.3, 6.5: 2.000 ca ngẫu nhiên ở `Off` và `X4` (xem tài liệu module). In hạt giống, số ca, phân bố, số pixel lệch, số pixel
/// bị trừ trên adapter lọt và thời gian chạy.
#[test]
fn random_cases_match_off_within_one_texel_code() {
    let _watchdog = crate::gpu::test_watchdog();
    let started = Instant::now();
    let mut rng = Rng(SEED);
    let mut tally = Tally::default();
    let mut adapter = String::new();
    let mut verdicts = Vec::new();
    println!(
        "MEASURED msaa-random start test={TEST} seed={SEED:#x} cases={}",
        2 * CASES_PER_LANE
    );
    for retained in [false, true] {
        let (Some(mut off), Some(mut x4), Some(mut free)) = (
            renderer(1, retained),
            renderer(MSAA_SAMPLES, retained),
            renderer(1, false),
        ) else {
            return;
        };
        let mut texts = [text_system(), text_system(), text_system()];
        adapter = x4.adapter_name().to_owned();
        let (verdict, _) = probe(&x4);
        let leaking = match &verdict {
            Verdict::Clean => false,
            Verdict::KnownLeak => true,
            Verdict::Other(detail) => panic!("{adapter}: scissor 4 mẫu lệch kiểu lạ: {detail}"),
        };
        verdicts.push(format!("{verdict:?}"));
        let mut lowered = x4.resource_stats().diagnostics.effects_degraded;
        let mut setting = (AREAS[0], SCALES[0]);
        let mut previous: Option<(bool, Color, Scene)> = None;
        for index in 0..CASES_PER_LANE {
            let case = u32::from(retained) * CASES_PER_LANE + index;
            // Làn `R`: nửa số khung lặp lại nguyên khung trước (damage rỗng ngắt chuỗi damage lớn, nên `R` được cấp và
            // giữ, `N_LARGE_STREAK`); khung mới hay giữ cỡ và scale. Hai cách đều cho `R` giữ cỡ của khung (ca 6.5).
            let repeat = retained && previous.is_some() && rng.chance(0.5);
            if !repeat && (index == 0 || !(retained && rng.chance(0.6))) {
                setting = (
                    AREAS[rng.below(AREAS.len() as u64) as usize],
                    SCALES[rng.below(SCALES.len() as u64) as usize],
                );
            }
            let ((aw, ah), scale) = setting;
            let area = Size::new(aw, ah);
            let physical = ((aw * scale).ceil() as u32, (ah * scale).ceil() as u32);
            let (opaque, clear, scene) = match (&previous, repeat) {
                (Some(kept), true) => kept.clone(),
                _ => {
                    let opaque = rng.chance(0.75);
                    let clear = if opaque {
                        OPAQUE
                    } else if rng.chance(0.5) {
                        Color::new(0.0, 0.0, 0.0, 0.0)
                    } else {
                        rng.tint(0.1, 0.9)
                    };
                    (opaque, clear, random_scene(&mut rng, area))
                }
            };
            previous = Some((opaque, clear, scene.clone()));
            tally.repeated += u32::from(repeat);
            let list = &scene.list;

            // Nhu cầu của khung 1 mẫu: instance và texture viewport, đo ở bộ vẽ không giới hạn.
            let (unlimited, free_work) = frame(&mut free, list, area, scale, clear, &mut texts[2]);
            assert!(
                unlimited.is_ok(),
                "test={TEST} seed={SEED:#x} case={case}: bộ vẽ đo nhu cầu lỗi: {:?}",
                unlimited.err()
            );
            let passes = free.gpu.attempt_draws.last().cloned().unwrap_or_default();
            let views: Vec<(u32, u32)> = passes
                .iter()
                .filter_map(|pass| pass.slot.map(|(_, desc)| desc.size))
                .collect();
            let mut sizes: Vec<(u32, u32)> = views.iter().copied().chain([physical]).collect();
            sizes.sort_unstable();
            sizes.dedup();
            let attachments: u64 = sizes.iter().map(|&s| attachment_bytes(s)).sum();
            let need =
                free_work.instance_bytes + views.iter().map(|&v| texture_bytes(v)).sum::<u64>();
            let base = fixed_bytes(&x4) + target_bytes(physical) + need;
            let scene_bytes = u64::from(retained) * texture_bytes(physical);
            let scene_before = x4.gpu.pool_bytes().0;
            let scene_held = retained && scene_before == texture_bytes(physical);
            let pick = rng.below(if scene_held { 8 } else { 6 });
            let (class, max) = match pick {
                0 => (Budget::Enough, base + 4 * attachments + scene_bytes + 4096),
                1 => (Budget::ShortForAttachments, base + rng.below(attachments)),
                2 => (
                    Budget::ShortForFrame,
                    base - 1 - rng.below(need.max(1)).min(base - 1),
                ),
                3 | 4 => (
                    Budget::Around,
                    base + rng.below(2 * attachments + scene_bytes),
                ),
                5 => (Budget::Enough, base + attachments + scene_bytes),
                6 => (Budget::SceneExact, base + attachments),
                _ => (Budget::SceneShort, base + attachments - 1),
            };
            for r in [&mut off, &mut x4] {
                r.set_budget(ResourceBudget::new(max, u64::MAX));
            }
            let what = format!(
                "test={TEST} msaa=X4 seed={SEED:#x} case={case} R={retained} scale={scale} area={aw}x{ah} \
                 physical={physical:?} background={clear:?} budget={class:?} max={max} base={base} \
                 attachments={attachments} viewports={} clips={}",
                scene.viewports,
                scene.clips.len()
            );
            let marks = [&off, &x4].map(|r| r.resource_stats().diagnostics);
            let off_idle = off.gpu.pool_bytes().1;
            let x4_idle = x4.gpu.pool_bytes().1;
            let created_before = x4.gpu.retained.counters().created;
            let (a, off_work) = frame(&mut off, list, area, scale, clear, &mut texts[0]);
            admit_log::start();
            let (b, work) = frame(&mut x4, list, area, scale, clear, &mut texts[1]);
            let log = admit_log::take();
            assert_eq!(log.over, 0, "{what}: vượt trần giữa khung (I-5)");

            let drops = |r: &OffscreenRenderer, mark: crate::resource::Diagnostics| {
                let now = r.resource_stats().diagnostics;
                [
                    now.over_budget - mark.over_budget,
                    now.rects_dropped - mark.rects_dropped,
                    now.viewports_skipped - mark.viewports_skipped,
                    now.glyphs_dropped - mark.glyphs_dropped,
                    now.texts_skipped - mark.texts_skipped,
                    now.effects_skipped - mark.effects_skipped,
                ]
            };
            let (off_drops, x4_drops) = (drops(&off, marks[0]), drops(&x4, marks[1]));
            let more = off_drops.iter().zip(x4_drops).any(|(o, x)| x > *o);
            // Ngoại lệ (a) của I-6 giới hạn theo THỨ TỰ primitive bị bỏ; bộ đếm không cho biết thứ tự, nên khi `Off` bỏ bớt
            // và còn ô rảnh thì mọi mức tăng đều qua ở đây (giới hạn, tài liệu module). Thứ tự và danh tính:
            // `msaa_budget_tests::x4_drops_the_primitives_that_off_drops` (MS-88).
            assert!(
                !more || (off_drops != [0; 6] && off_idle > 0),
                "{what}: X4 bỏ {x4_drops:?}, Off bỏ {off_drops:?} [tổng, hình, viewport, glyph, chữ, gradient lùi], ô rảnh của Off \
                 {off_idle}: chỉ dạng ngoại lệ đã chốt của I-6 được phép"
            );
            tally.traded += u32::from(more);
            tally.off_dropped += u32::from(off_drops != [0; 6]);
            assert!(
                a.is_err() || b.is_ok(),
                "{what}: Off vẽ đủ mà X4 lỗi (I-6): {:?}",
                b.as_ref().err()
            );

            let samples = x4.gpu.drawn_samples.clone();
            let four = samples.first() == Some(&MSAA_SAMPLES);
            if work.passes > 0 {
                let held = x4.resource_stats().gpu_bytes_held;
                let total = target_bytes(physical) + work.instance_bytes + held;
                let off_total = target_bytes(physical)
                    + off_work.instance_bytes
                    + off.resource_stats().gpu_bytes_held;
                assert!(
                    total <= max,
                    "{what}: tổng {total} vượt trần (I-5): giữ {held} (pool {:?}), instance {} (Off {}, bộ đo {}), \
                     texture viewport {views:?}, tổng của Off {off_total}, bước nhận chỗ {:?}",
                    x4.gpu.pool_bytes(),
                    work.instance_bytes,
                    off_work.instance_bytes,
                    free_work.instance_bytes,
                    log.steps
                );
                assert!(
                    samples.iter().all(|s| *s == samples[0]),
                    "{what}: mọi pass cùng số mẫu: {samples:?}"
                );
                let one = u64::from(!four);
                lowered += one;
                assert_eq!(
                    degraded(&x4, &work),
                    (one, lowered),
                    "{what}: effects_degraded (khung, cộng dồn) với số mẫu {samples:?}"
                );
                assert_eq!(work.submits, 1, "{what}: một submit");
            } else {
                assert_eq!(degraded(&x4, &work).1, lowered, "{what}: lần thử không vẽ");
            }
            if class == Budget::Enough || (scene_held && max >= base + attachments + scene_bytes) {
                assert!(
                    b.is_ok() && four,
                    "{what}: đủ ngân sách mà không vẽ 4 mẫu: {samples:?} {:?}",
                    b.as_ref().err()
                );
            }
            if scene_held && max >= base + attachments + scene_bytes {
                // Giữ, không phải thả rồi cấp lại cùng cỡ: số byte của `R` đứng yên cả khi nó bị thả giữa khung rồi
                // `choose_path` cấp lại, nên kiểm cả số lần cấp. Ô rảnh phải nhường trước `R` (thang 3.5, I-6).
                assert_eq!(
                    (x4.gpu.pool_bytes().0, x4.gpu.retained.counters().created),
                    (scene_before, created_before),
                    "{what}: trần >= đủ + R: N1/N2 phải giữ R (byte, số lần cấp), ô rảnh trước khung {x4_idle}"
                );
                assert_ne!(
                    x4.gpu.retained.state(),
                    SceneTargetState::Absent,
                    "{what}: N1/N2 phải giữ R"
                );
                tally.scene_kept_at_n1_n2 += 1;
                tally.scene_kept_with_idle += u32::from(x4_idle > 0);
            }
            match class {
                Budget::SceneExact => {
                    assert!(
                        b.is_ok() && four,
                        "{what}: 6.5 trần đủ: phải 4 mẫu, có {samples:?} {:?}",
                        b.as_ref().err()
                    );
                    assert_eq!(degraded(&x4, &work).0, 0, "{what}: 6.5 trần đủ: không hạ");
                    assert_eq!(x4.gpu.pool_bytes().0, 0, "{what}: 6.5 trần đủ: R bị thả");
                    assert_eq!(
                        x4.gpu.retained.counters().created,
                        created_before,
                        "{what}: 6.5 trần đủ: R không được cấp lại"
                    );
                    tally.scene_exact += 1;
                    tally.scene_with_views_and_idle +=
                        u32::from(scene.viewports > 0 && x4_idle > 0);
                }
                Budget::SceneShort => {
                    assert!(
                        a.is_ok() && b.is_ok() && !four,
                        "{what}: 6.5 thiếu một byte: phải vẽ 1 mẫu, có {samples:?} {:?}",
                        b.as_ref().err()
                    );
                    assert_eq!(
                        degraded(&x4, &work).0,
                        1,
                        "{what}: 6.5 thiếu một byte: đếm hạ mẫu"
                    );
                    assert_eq!(
                        log.count(|s| s == admit_log::Step::Shed),
                        0,
                        "{what}: 6.5 thiếu một byte: không thả R: {log:?}"
                    );
                    assert_eq!(
                        (x4.gpu.pool_bytes().0, x4.gpu.retained.counters().created),
                        (scene_before, created_before),
                        "{what}: 6.5 thiếu một byte: R giữ, không cấp lại"
                    );
                    assert_ne!(x4.gpu.retained.state(), SceneTargetState::Absent, "{what}");
                    assert_eq!(
                        work.render_path, off_work.render_path,
                        "{what}: 6.5 thiếu một byte: cùng đường với Off"
                    );
                    tally.scene_short += 1;
                    tally.scene_with_views_and_idle +=
                        u32::from(scene.viewports > 0 && x4_idle > 0);
                }
                _ => {}
            }
            tally.viewports[scene.viewports as usize] += 1;
            tally.shared_size += u32::from(sizes.len() <= views.len());
            tally.clipped += u32::from(!scene.clips.is_empty());
            tally.texts += u32::from(scene.text);
            tally.refused += u32::from(work.passes == 0);

            let (Ok(a), Ok(b)) = (a, b) else {
                continue;
            };
            if !four {
                // I-7 không có ngoại lệ: khung hạ mẫu giống `Off` từng byte, xét TRƯỚC (và độc lập với) phép so bộ đếm bỏ.
                tally.single += 1;
                assert_eq!(
                    a.max_channel_diff(&b),
                    Some(0),
                    "{what}: khung hạ mẫu phải giống Off từng byte (I-7), số mẫu {samples:?}, X4 bỏ {x4_drops:?}, Off bỏ \
                     {off_drops:?}"
                );
            }
            if off_drops != x4_drops {
                // `X4` bỏ ít hơn `Off` (I-6 cho phép): hai ảnh 4 mẫu khác nội dung, không so được; I-6 đã kiểm ở bộ đếm.
                tally.unequal_drops += 1;
                continue;
            }
            assert_eq!(
                (work.passes, work.instance_bytes),
                (off_work.passes, off_work.instance_bytes),
                "{what}: cùng số pass và byte instance với Off (I-2, I-6)"
            );
            if off_drops == [0; 6] {
                // Trần của ca tính từ nhu cầu đo ở bộ vẽ không giới hạn: chỉ đúng khi `Off` vẽ đủ cùng số byte.
                assert_eq!(
                    off_work.instance_bytes, free_work.instance_bytes,
                    "{what}: Off vẽ đủ phải cùng byte instance với bộ vẽ đo nhu cầu"
                );
            }
            if four {
                tally.four += 1;
                tally.transparent_four += u32::from(!opaque);
                let zone = if leaking {
                    leak_zone(&scene.clips, scale, physical)
                } else {
                    vec![false; physical.0 as usize * physical.1 as usize]
                };
                let judged = judge(&a, &b, opaque, &zone, &what);
                tally.zone_pixels += zone.iter().filter(|z| **z).count() as u64;
                tally.excluded_pixels += judged.excluded;
                tally.differing_pixels += judged.differing;
                tally.differing_images += u32::from(judged.differing > 0);
                tally.compared_pixels += u64::from(a.width) * u64::from(a.height);
                if opaque {
                    tally.max_opaque = tally.max_opaque.max(judged.max);
                } else {
                    tally.max_transparent = tally.max_transparent.max(judged.max);
                }
            }
        }
    }
    let seconds = started.elapsed().as_secs_f64();
    println!(
        "MEASURED msaa-random test={TEST} seed={SEED:#x} cases={} adapter=\"{adapter}\" probe={verdicts:?} \
         seconds={seconds:.1} {}",
        2 * CASES_PER_LANE,
        tally.line()
    );
    // Trên adapter lọt, phần trừ phải thực sự được dùng (không thì không có bằng chứng nó đúng chỗ); adapter sạch không trừ gì.
    if verdicts.iter().any(|v| v == "KnownLeak") {
        assert!(
            tally.excluded_pixels > 0,
            "adapter lọt mà không pixel nào bị trừ: {tally:?}"
        );
    } else {
        assert_eq!(tally.excluded_pixels, 0, "{tally:?}");
    }
    let t = &tally;
    assert!(
        t.four > 500
            && t.single > 300
            && t.off_dropped > 100
            && t.scene_exact > 20
            && t.scene_short > 20
            && t.scene_with_views_and_idle > 10
            && t.transparent_four > 100
            && t.viewports.iter().all(|n| *n > 100)
            && t.shared_size > 100
            && t.clipped > 500
            && t.texts > 500,
        "bộ ca lệch: {tally:?}"
    );
}

/// Vùng trừ đúng là hàng kề trên và cột kề trái (kể cả góc) của scissor: không thiếu, không dời, không rộng hơn (Codex b8
/// vòng 1: bộ ngẫu nhiên chỉ thấy vùng thiếu hay dời, và chỉ trên adapter lọt). Toạ độ kỳ vọng tính tay. CPU, mọi adapter.
#[test]
fn leak_zone_is_the_row_above_and_the_column_left_of_each_scissor() {
    let marked = |clips: &[Clip], scale: f32, size: (u32, u32)| -> Vec<(u32, u32)> {
        leak_zone(clips, scale, size)
            .iter()
            .enumerate()
            .filter(|(_, z)| **z)
            .map(|(i, _)| (i as u32 % size.0, i as u32 / size.0))
            .collect()
    };
    let main = |chain: Vec<Rect>| Clip {
        viewport: None,
        chain,
    };
    // Lớp chính, scale 1: scissor [2, 6) × [3, 5).
    assert_eq!(
        marked(&[main(vec![rect(2.0, 3.0, 4.0, 2.0)])], 1.0, (10, 8)),
        [(1, 2), (2, 2), (3, 2), (4, 2), (5, 2), (1, 3), (1, 4)]
    );
    // Hai mức lồng: scissor là giao [0, 8)² ∩ [4, 14) × [3, 13) = [4, 8) × [3, 8).
    let nested = main(vec![rect(0.0, 0.0, 8.0, 8.0), rect(4.0, 3.0, 10.0, 10.0)]);
    assert_eq!(
        marked(&[nested], 1.0, (10, 10)),
        [
            (3, 2),
            (4, 2),
            (5, 2),
            (6, 2),
            (7, 2),
            (3, 3),
            (3, 4),
            (3, 5),
            (3, 6),
            (3, 7)
        ]
    );
    // Clip trong viewport gốc (2, 1) cỡ 6 × 6: scissor [1, 4)² của texture viewport, dời về đích thành [3, 6) × [2, 5).
    let inside = Clip {
        viewport: Some(rect(2.0, 1.0, 6.0, 6.0)),
        chain: vec![rect(1.0, 1.0, 3.0, 3.0)],
    };
    assert_eq!(
        marked(&[inside], 1.0, (10, 8)),
        [(2, 1), (3, 1), (4, 1), (5, 1), (2, 2), (2, 3), (2, 4)]
    );
    // Scale 2: (1, 1) cỡ 2 × 1 dp thành [2, 6) × [2, 4).
    assert_eq!(
        marked(&[main(vec![rect(1.0, 1.0, 2.0, 1.0)])], 2.0, (8, 6)),
        [(1, 1), (2, 1), (3, 1), (4, 1), (5, 1), (1, 2), (1, 3)]
    );
    // Scissor ở gốc đích: hàng và cột kề nằm ngoài ảnh. Chuỗi rỗng giao (hai hình rời): không scissor nào.
    let none: Vec<(u32, u32)> = Vec::new();
    assert_eq!(
        marked(&[main(vec![rect(0.0, 0.0, 3.0, 3.0)])], 1.0, (6, 6)),
        none
    );
    let disjoint = main(vec![rect(0.0, 0.0, 2.0, 2.0), rect(4.0, 4.0, 2.0, 2.0)]);
    assert_eq!(marked(&[disjoint], 1.0, (8, 8)), none);
}

/// Trong vùng trừ chỉ tha độ phủ một phần (tối đa 3 trong 4 mẫu, [`leak_like`]), không tha mọi lệch (Codex b8 vòng 1: `Off`
/// đen, `X4` trắng từng được tha). Giá trị kỳ vọng tính tay từ mức resolve sRGB (1..3 mẫu: tuyến tính 0,25 / 0,5 / 0,75 =
/// mã 137 / 188 / 225; phép dò cho ± 1). CPU, mọi adapter.
#[test]
fn only_a_partial_cover_inside_the_zone_is_excused() {
    use PixelVerdict::{Leak, Same, Within, Wrong};
    let grey = |v: u8| [v, v, v, 255];
    let (black, white) = (grey(0), grey(255));
    // Phủ đủ 4 mẫu không phải kiểu lọt đã biết, kể cả trong vùng trừ.
    assert_eq!(pixel_verdict(black, white, true, true), Wrong);
    assert_eq!(pixel_verdict(white, black, true, true), Wrong);
    // Trắng lọt 1, 2, 3 mẫu lên nền đen (mức ± 1): tha, nhưng chỉ trong vùng trừ.
    for v in [136, 137, 138, 187, 188, 189, 224, 225, 226] {
        assert_eq!(pixel_verdict(black, grey(v), true, true), Leak, "đen → {v}");
        assert_eq!(
            pixel_verdict(black, grey(v), true, false),
            Wrong,
            "đen → {v}"
        );
    }
    // Đen lọt 1, 2, 3 mẫu lên nền trắng.
    for v in [225, 188, 137] {
        assert_eq!(
            pixel_verdict(white, grey(v), true, true),
            Leak,
            "trắng → {v}"
        );
    }
    // Quá 3/4 mẫu ở phía nào cũng sai: trắng lên đen tới 228 (tuyến tính 0,76 > 0,75), đen lên trắng còn 100 (0,13 < 0,25).
    assert_eq!(pixel_verdict(black, grey(228), true, true), Wrong);
    assert_eq!(pixel_verdict(white, grey(100), true, true), Wrong);
    // Màu: đỏ đặc lọt một mẫu lên nền (40, 50, 60): tuyến tính (3 · nền + đỏ) / 4 = mã (141, 43, 52).
    assert_eq!(
        pixel_verdict([40, 50, 60, 255], [141, 43, 52, 255], true, true),
        Leak
    );
    // Quy tắc nền vẫn đi trước: giống, và lệch một mã.
    assert_eq!(
        pixel_verdict([40, 50, 60, 255], [40, 50, 60, 255], true, false),
        Same
    );
    assert_eq!(
        pixel_verdict([40, 50, 60, 255], [41, 50, 60, 255], true, false),
        Within
    );
    // Nền trong suốt (ảnh đã chia alpha): trắng đặc lọt 3 mẫu lên texel rỗng là alpha 0,75, trắng thẳng; 4 mẫu (alpha 1) sai.
    let clear = [0, 0, 0, 0];
    assert_eq!(
        pixel_verdict(clear, [255, 255, 255, 191], false, true),
        Leak
    );
    assert_eq!(
        pixel_verdict(clear, [255, 255, 255, 191], false, false),
        Wrong
    );
    assert_eq!(pixel_verdict(clear, white, false, true), Wrong);
}
