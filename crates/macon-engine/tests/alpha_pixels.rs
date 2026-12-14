//! T-α (ADR 0015 mục 7) sau WP-ALPHA: test pixel offscreen về hợp đồng màu và alpha, theo KỲ VỌNG MỚI của
//! ADR 0015 QĐ-8 (premultiplied tuyến tính bên trong, alpha thẳng ở biên `Image`). Trước WP-ALPHA tệp này ghi
//! nhận hành vi cũ (kể cả lỗi `a²` ở viewport); nay mọi probe so với hợp đồng mới.
//!
//! Sáu ca của ADR, nền cha luôn đục (trừ ca 5 và 6, vốn kiểm chính giá trị đọc về nên nền trong suốt):
//! 1. viewport nền trong suốt chứa hình `α = 0,5` (lỗi `a²` đã sửa);
//! 2. nền viewport `α = 0,5` (kèm một hình `α = 0,5` trên nền đó);
//! 3. glyph mặt nạ và glyph màu, trong viewport và vẽ trực tiếp;
//! 4. tint alpha của blit < 1: KHÔNG cấu hình được qua API công khai (tint của instance blit là hằng
//!    `(1, 1, 1, 1)`, chưa có API opacity), nên tệp này chỉ kiểm tint đơn vị
//!    (`case4_blit_tint_is_identity`); tint `< 1` được đo trong crate qua móc chỉ-test
//!    (`offscreen::tests::blit_tint_below_one_scales_premultiplied_rgba`);
//! 5. `α = 0` ⇒ RGB = 0 (đo ở giá trị ĐỌC VỀ, xem "Đường đọc về" dưới đây);
//! 6. `Image` đọc về là alpha thẳng đúng như `offscreen.rs` hứa (cũng đo ở giá trị đọc về).
//!
//! Thêm sau WP-ALPHA: `α = 0` ⇒ RGB = 0 ở MỌI đường đọc về (offscreen và headless; xoá, hình, nền viewport,
//! glyph mặt nạ, glyph màu), glyph màu bán trong suốt (atlas `α < 1`), texel trong suốt của glyph màu không
//! làm hỏng nền (chia 0), và nhiều lớp chồng bán trong suốt so với mô hình `over` CPU độc lập.
//!
//! # Cách đọc
//!
//! Mỗi probe so pixel đo được với MỘT công thức tính từ màu vào, không dán số. [`Expect`] mang hai giá trị:
//!
//! - `want`: hợp đồng QĐ-8 (test xanh khi và chỉ khi pixel khớp giá trị này trong `tol`);
//! - `before`: hành vi TRƯỚC WP-ALPHA (trộn alpha thẳng, nhân hai lần ở viewport, giá trị xoá không nhân,
//!   `Image` không đổi ở biên), chỉ để in và để chứng minh probe phân biệt được hai hợp đồng
//!   ([`Expect::separation`] ≥ 15 mã ở mọi probe phân biệt).
//!
//! Cả hai in ra dòng `MEASURED t_alpha ...` để báo cáo. Giá trị tính tay (mã thực, chưa làm tròn) ghi ở chú
//! thích từng ca; test tự tính lại từ công thức, không dùng số trong chú thích.
//!
//! # Đường đọc về
//!
//! Ca 1-3 đo màu trộn trên nền cha đục (`α = 1` ở đích), nên chỉ phụ thuộc shader và blend state. Ca 5, 6 và
//! các test đọc về nền trong suốt đo chính giá trị đọc về với `α < 1`, nên phụ thuộc cả biên `Image`: target
//! `Rgba8UnormSrgb` chứa `enc(lin(C)·a)` (premultiplied tuyến tính, mã hoá khi ghi) và `OffscreenRenderer` đổi
//! trên CPU (giải mã sRGB → chia alpha → mã hoá sRGB; `α = 0` ⇒ RGB = 0).
//!
//! # Ký hiệu
//!
//! `lin(c)` = giải mã sRGB, `enc(l)` = mã hoá sRGB (cả hai theo bộ chuyển của phần cứng cho `Rgba8UnormSrgb`),
//! `Cs` = màu nguồn tuyến tính, `a` = alpha, `Bd` = màu nền tuyến tính. Mọi phép trộn của engine chạy trong không
//! gian tuyến tính; kết quả ghi qua `enc`.
//!
//! # Ngưỡng
//!
//! Ngưỡng tính bằng "mã" (đơn vị /255 của kênh sRGB), từ các nguồn lượng tử hoá sau (mỗi ca ghi lại phép cộng):
//! - làm tròn lần ghi cuối vào `Rgba8UnormSrgb`: ≤ 0,5 mã;
//! - texture viewport lưu `enc(Cs·a)` 8 bit (≤ 0,5 mã trên màu đã nhân, độ dốc `dlin/dcode` ≈ 0,005 quanh `lin` 0,4)
//!   và alpha 8 bit (`a = 0,5` thành 128/255: sai 0,002);
//! - đạo hàm của `enc` ở vùng giữa ≈ 250 mã trên đơn vị tuyến tính, nên 0,002 sai số tuyến tính ≈ 0,5 mã.
//!
//! Tổng từng ca ≤ 1,6 mã (ca 6 phục hồi từ giá trị đã nhân nên ≤ 2,2 mã), ngưỡng đặt 2 hoặc 3 mã. Test lớp
//! chồng dùng mô hình lượng tử hoá từng lần ghi nên ngưỡng nhỏ hơn (xem chú thích của nó).

mod common;

use std::time::Duration;

use macon_engine::Error;
use macon_engine::display_list::{DisplayList, RectPrimitive, TextPrimitive, ViewportPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::headless::{HeadlessConfig, HeadlessRunner, TimeMode};
use macon_engine::offscreen::{Image, OffscreenRenderer};
use macon_engine::platform::{App, Context, PlatformEvent};
use macon_engine::text::{TextStyle, TextSystem};

const MONO: &[u8] = include_bytes!("fonts/MaconTestMono.ttf");
const COLR_V0: &[u8] = include_bytes!("fonts/MaconTestColrV0.ttf");
/// U+E001 của font này là bitmap sbix đỏ `(255, 0, 0)` alpha 128 (alpha thẳng trong PNG; engine nhân alpha khi
/// rasterize nên texel atlas là `(128, 0, 0, 128)`), xem `tests/fonts/synth_color_fonts.py`.
const MULTI: &[u8] = include_bytes!("fonts/MaconTestMulti.ttf");
/// Emoji CBDT (Noto Color Emoji, tập con): bitmap tròn trong ô vuông nên ô có texel trong suốt hoàn toàn.
const EMOJI: &[u8] = include_bytes!("fonts/MaconTestEmoji.ttf");

/// Cỡ ảnh của các ca hình (pixel, scale 1).
const SIZE: Size = Size::new(64.0, 48.0);
/// Cỡ ảnh của ca chữ.
const TEXT_SIZE: Size = Size::new(96.0, 64.0);
/// Viewport của ca hình: ghép 1:1 vào `(8, 8)`, rộng 48, cao 32.
const VP: Rect = Rect::new(Point::new(8.0, 8.0), Size::new(48.0, 32.0));
/// Cỡ chữ của ca 3 (px).
const GLYPH_PX: f32 = 48.0;

// ---------------------------------------------------------------------------------------------
// Công thức: sRGB <-> tuyến tính theo định nghĩa (IEC 61966-2-1), không bảng, không dán số.

fn lin(code: f64) -> f64 {
    let c = code / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Mã sRGB (số thực, chưa làm tròn) của giá trị tuyến tính `l`.
fn enc(l: f64) -> f64 {
    let l = l.clamp(0.0, 1.0);
    let c = if l <= 0.003_130_8 {
        l * 12.92
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    };
    c * 255.0
}

type Rgb = [f64; 3];

fn lin3(code: [u8; 3]) -> Rgb {
    code.map(|c| lin(f64::from(c)))
}

/// Pixel đích `Cs·k + Bd·(1 − a)` (mọi kênh tuyến tính): `k` là hệ số của nguồn (`a` khi đúng, `a²` khi nhân hai lần).
fn blend(cs: Rgb, k: f64, a: f64, bd: Rgb) -> Rgb {
    std::array::from_fn(|i| cs[i] * k + bd[i] * (1.0 - a))
}

/// Mã `[r, g, b, alpha]` kỳ vọng từ giá trị tuyến tính và alpha (mã, thang 255).
fn codes(rgb: Rgb, alpha: f64) -> [f64; 4] {
    [enc(rgb[0]), enc(rgb[1]), enc(rgb[2]), alpha * 255.0]
}

/// Kỳ vọng của một probe: hợp đồng QĐ-8 (`want`) và hành vi trước WP-ALPHA (`before`, chỉ để in và tự kiểm
/// khoảng cách).
struct Expect {
    before: [f64; 4],
    want: [f64; 4],
    /// Ngưỡng (mã) của probe này.
    tol: f64,
}

impl Expect {
    /// Hai hợp đồng cho cùng một kết quả.
    fn same(want: [f64; 4], tol: f64) -> Self {
        Self {
            before: want,
            want,
            tol,
        }
    }

    /// Khoảng cách lớn nhất giữa hai hợp đồng trên một kênh (mã).
    fn separation(&self) -> f64 {
        dist(&self.before, &self.want)
    }
}

fn dist(a: &[f64; 4], b: &[f64; 4]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y).abs())
        .fold(0.0, f64::max)
}

fn rounded(v: [f64; 4]) -> [f64; 4] {
    v.map(|x| (x * 10.0).round() / 10.0)
}

/// So `got` với `want` (hợp đồng QĐ-8) trong `tol`; in dòng `MEASURED` (cả hành vi trước WP-ALPHA) để báo cáo.
fn check(case: &str, probe: &str, got: [u8; 4], e: &Expect) {
    let got_f = got.map(f64::from);
    let d_before = dist(&got_f, &e.before);
    let d_want = dist(&got_f, &e.want);
    let nearest = if e.separation() <= 2.0 * e.tol {
        "indistinguishable"
    } else if d_want <= e.tol {
        "qd8"
    } else if d_before <= e.tol {
        "before"
    } else {
        "neither"
    };
    eprintln!(
        "MEASURED t_alpha {case} {probe}: got {got:?}; qd8 {:?} (diff {d_want:.2}); before {:?} (diff {d_before:.2}); \
         separation {:.1}; tol {}; matches {nearest}",
        rounded(e.want),
        rounded(e.before),
        e.separation(),
        e.tol,
    );
    assert!(
        d_want <= e.tol,
        "{case} {probe}: got {got:?}, contract `qd8` expects {:?} (diff {d_want:.2} > tol {})",
        rounded(e.want),
        e.tol
    );
}

/// Mọi pixel có alpha 0 phải có RGB 0 (hợp đồng biên `Image`); trả số pixel alpha 0 đã kiểm.
fn assert_zero_alpha_has_zero_rgb(what: &str, image: &Image) -> usize {
    let mut zero = 0;
    for y in 0..image.height {
        for x in 0..image.width {
            let p = image.pixel(x, y);
            if p[3] == 0 {
                zero += 1;
                assert_eq!(
                    p, [0; 4],
                    "{what}: pixel ({x}, {y}) alpha 0 nhưng RGB khác 0"
                );
            }
        }
    }
    zero
}

// ---------------------------------------------------------------------------------------------
// Dựng cảnh.

fn color(code: [u8; 3], alpha: f32) -> Color {
    let [r, g, b] = code.map(|c| f32::from(c) / 255.0);
    Color::new(r, g, b, alpha)
}

fn rect(origin: (f32, f32), size: (f32, f32), fill: Color) -> RectPrimitive {
    RectPrimitive::new(
        Rect::new(Point::new(origin.0, origin.1), Size::new(size.0, size.1)),
        fill,
    )
}

fn list_of(rects: impl IntoIterator<Item = RectPrimitive>) -> DisplayList {
    let mut list = DisplayList::new();
    for r in rects {
        list.push_rect(r);
    }
    list
}

fn viewport(rect: Rect, background: Color, content: DisplayList) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_viewport(ViewportPrimitive::new(rect, background, content));
    list
}

fn renderer() -> Option<OffscreenRenderer> {
    common::renderer(true)
}

fn render(r: &mut OffscreenRenderer, list: &DisplayList, size: Size, clear: Color) -> Image {
    r.render(list, size, 1.0, clear, None).expect("render")
}

fn render_text(
    r: &mut OffscreenRenderer,
    text: &mut TextSystem,
    list: &DisplayList,
    clear: Color,
) -> Image {
    r.render(list, TEXT_SIZE, 1.0, clear, Some(text))
        .expect("render")
}

// ---------------------------------------------------------------------------------------------
// Ca 1.

/// Nền cha đục, mã sRGB. Xám trung bình để mọi kênh có nền khác 0 và khác 1.
const PARENT: [u8; 3] = [90, 130, 170];
/// Màu hình của ca 1 (mã sRGB), khác nhau từng kênh.
const SHAPE: [u8; 3] = [250, 200, 60];

/// (1) Viewport nền trong suốt chứa hình `α = 0,5`, trên nền cha đục.
///
/// Texture viewport (sau khi vẽ hình `Cs, a` lên nền `(0,0,0,0)`) chứa `(Cs·a, a)` premultiplied. Blit ghép texel
/// đó bằng blend premultiplied, không nhân `a` lần nữa:
/// - QĐ-8 (`want`):  `Cs·a + Bd·(1 − a)`;
/// - trước WP-ALPHA: `Cs·a·a + Bd·(1 − a)` (`a²`: blit trộn alpha thẳng lên texel đã nhân).
///
/// Tính tay (`Cs = lin(250, 200, 60)`, `Bd = lin(90, 130, 170)`, `a = 0,5`): `want` = (192,3; 169,7; 130,1),
/// `before` = (146,6; 138,5; 127,0), alpha 255.
///
/// Đối chứng: cùng hình vẽ TRỰC TIẾP lên nền cha ra `Cs·a + Bd·(1 − a)` ở cả hai hợp đồng (chứng minh công thức
/// và ngưỡng đúng trước khi dùng chúng để kết luận về viewport).
#[test]
fn case1_transparent_viewport_with_half_alpha_shape() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer() else { return };
    let a = 0.5_f64;
    let (cs, bd) = (lin3(SHAPE), lin3(PARENT));
    let clear = color(PARENT, 1.0);
    // Ngưỡng: làm tròn 0,5 + texture 8 bit (màu ≤ 0,4 sau trọng số 0,5, alpha ≤ 0,3) + độ dốc ≈ 1,6; chọn 2.
    let tol = 2.0;
    let fill = color(SHAPE, a as f32);

    // Đối chứng: vẽ trực tiếp.
    let direct = list_of([rect((8.0, 8.0), (48.0, 32.0), fill)]);
    let image = render(&mut r, &direct, SIZE, clear);
    check(
        "case1",
        "direct control",
        image.pixel(32, 24),
        &Expect::same(codes(blend(cs, a, a, bd), 1.0), tol),
    );

    // Viewport nền trong suốt, hình phủ kín nội dung (cục bộ 0,0 cỡ 48x32).
    let content = list_of([rect((0.0, 0.0), (48.0, 32.0), fill)]);
    let list = viewport(VP, Color::new(0.0, 0.0, 0.0, 0.0), content);
    let image = render(&mut r, &list, SIZE, clear);
    let expect = Expect {
        before: codes(blend(cs, a * a, a, bd), 1.0),
        want: codes(blend(cs, a, a, bd), 1.0),
        tol,
    };
    assert!(expect.separation() >= 15.0, "oracle không phân biệt được");
    check("case1", "viewport", image.pixel(32, 24), &expect);
    // Ngoài viewport vẫn là nền cha.
    check(
        "case1",
        "outside viewport",
        image.pixel(2, 2),
        &Expect::same(codes(bd, 1.0), 1.0),
    );
}

// ---------------------------------------------------------------------------------------------
// Ca 2.

/// (2) Nền viewport `α = 0,5` (nội dung rỗng), rồi thêm một hình `α = 0,5` trên nền đó.
///
/// Probe A, chỉ nền: giá trị xoá nhân alpha nên texture chứa `(Cb·0,5, 0,5)` premultiplied và blit cho
/// `Cb·0,5 + Bd·0,5`. Trước WP-ALPHA ra cùng kết quả nhờ trùng hợp (texture "thẳng", blit trộn thẳng). Tính tay
/// (`Cb = lin(10, 20, 30)`): (64,9; 95,3; 125,7).
///
/// Probe B, hình `Cs, a = 0,5` trên nền đó (mở rộng của ca 2), `α_t = a + ab·(1 − a)` = 0,75, `ab = 0,5`:
/// - QĐ-8 (`want`, compositing premultiplied): `Cs·a + Cb·ab·(1 − a) + Bd·(1 − α_t)`; tính tay (`Cs` trắng):
///   (191,9; 196,9; 204,0);
/// - trước WP-ALPHA: `rgb·α_t + Bd·(1 − α_t)`, `rgb = Cs·a + Cb·(1 − a)` (texel thẳng, blit nhân `α_t`):
///   (169,9; 175,9; 184,2).
#[test]
fn case2_half_alpha_viewport_background() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer() else { return };
    let ab = 0.5_f64;
    let a = 0.5_f64;
    let bg_code = [10, 20, 30];
    let (cb, cs, bd) = (lin3(bg_code), lin3([255, 255, 255]), lin3(PARENT));
    let clear = color(PARENT, 1.0);
    let tol = 2.0;

    let content = list_of([rect(
        (16.0, 8.0),
        (16.0, 16.0),
        color([255, 255, 255], a as f32),
    )]);
    let list = viewport(VP, color(bg_code, ab as f32), content);
    let image = render(&mut r, &list, SIZE, clear);

    // Probe A: ngoài hình, chỉ nền viewport (cục bộ (4, 4) = pixel (12, 12)).
    check(
        "case2",
        "background only",
        image.pixel(12, 12),
        &Expect::same(codes(blend(cb, ab, ab, bd), 1.0), tol),
    );

    // Probe B: trong hình (cục bộ (24, 16) = pixel (32, 24)).
    let alpha_t = a + ab * (1.0 - a);
    let straight: Rgb = std::array::from_fn(|i| cs[i] * a + cb[i] * (1.0 - a));
    let before = blend(straight, alpha_t, alpha_t, bd);
    let premult_cb: Rgb = std::array::from_fn(|i| cs[i] * a + cb[i] * ab * (1.0 - a));
    let want: Rgb = std::array::from_fn(|i| premult_cb[i] + bd[i] * (1.0 - alpha_t));
    let expect = Expect {
        before: codes(before, 1.0),
        want: codes(want, 1.0),
        tol,
    };
    assert!(expect.separation() >= 15.0, "oracle không phân biệt được");
    check("case2", "shape on background", image.pixel(32, 24), &expect);
}

// ---------------------------------------------------------------------------------------------
// Ca 3.

/// Tìm pixel nằm sâu trong phần phủ kín của glyph: pixel mà cả 3x3 quanh nó giống hệt nhau và nằm trong `slack` mã
/// quanh `nominal` trên mọi kênh; chọn pixel gần trọng tâm của các pixel như vậy nhất. `None` nếu không có.
fn flat_interior(image: &Image, nominal: [u8; 3], slack: u8) -> Option<(u32, u32)> {
    let near = |x: u32, y: u32| {
        let p = image.pixel(x, y);
        (0..3).all(|i| p[i].abs_diff(nominal[i]) <= slack)
    };
    let flat = |x: u32, y: u32| {
        x > 0
            && y > 0
            && x + 1 < image.width
            && y + 1 < image.height
            && near(x, y)
            && (y - 1..=y + 1)
                .all(|yy| (x - 1..=x + 1).all(|xx| image.pixel(xx, yy) == image.pixel(x, y)))
    };
    let points: Vec<(u32, u32)> = (0..image.height)
        .flat_map(|y| (0..image.width).map(move |x| (x, y)))
        .filter(|&(x, y)| flat(x, y))
        .collect();
    if points.is_empty() {
        return None;
    }
    let n = points.len() as f64;
    let cx = points.iter().map(|p| f64::from(p.0)).sum::<f64>() / n;
    let cy = points.iter().map(|p| f64::from(p.1)).sum::<f64>() / n;
    points.into_iter().min_by(|a, b| {
        let d = |p: &(u32, u32)| (f64::from(p.0) - cx).powi(2) + (f64::from(p.1) - cy).powi(2);
        d(a).total_cmp(&d(b))
    })
}

/// Ba màu xuất hiện nhiều nhất trong ảnh (để báo lỗi khi không định vị được glyph).
fn common_colours(image: &Image) -> Vec<([u8; 4], usize)> {
    let mut counts: std::collections::HashMap<[u8; 4], usize> = std::collections::HashMap::new();
    for y in 0..image.height {
        for x in 0..image.width {
            *counts.entry(image.pixel(x, y)).or_default() += 1;
        }
    }
    let mut all: Vec<_> = counts.into_iter().collect();
    all.sort_by_key(|&(_, n)| std::cmp::Reverse(n));
    all.truncate(3);
    all
}

fn glyph_list(glyph: &str, opacity: f32) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_text(TextPrimitive::new(
        Point::new(4.0, 4.0),
        glyph,
        // Với glyph màu chỉ alpha được dùng (độ mờ); với glyph mặt nạ là màu chữ.
        Color::new(1.0, 1.0, 1.0, opacity),
        TextStyle::new(GLYPH_PX),
    ));
    list
}

fn full_canvas() -> Rect {
    Rect::new(Point::new(0.0, 0.0), TEXT_SIZE)
}

/// Một glyph ở `α = 0,5`, vẽ trực tiếp và trong viewport nền trong suốt phủ cả ảnh (cùng vị trí pixel).
///
/// Màu nguồn `Cs` của glyph không dán số: lần vẽ `α = 1` trực tiếp cho pixel phủ kín (bên trong glyph, 3x3 giống
/// hệt nhau, trong `slack` mã quanh màu danh nghĩa `nominal` của font); với `α = 1` trên nền đục cả hai hợp đồng
/// cho đúng `enc(Cs)`, nên `Cs = lin(pixel đó)`. Rồi `α = 0,5` được tính bằng công thức từ `Cs` đó:
/// `want` = `Cs·a + Bd·(1 − a)` cả trực tiếp lẫn trong viewport; `before` (viewport) = `Cs·a² + Bd·(1 − a)`.
fn glyph_case(name: &str, font: &[u8], glyph: &str, nominal: [u8; 3], slack: u8) {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer() else { return };
    // Font NHÚNG trong tệp test: lỗi nạp là lỗi thật (không phải thiếu môi trường), nên KHÔNG skip dù có hay không
    // `MACON_REQUIRE_GPU`. Chỉ việc thiếu adapter (ở `renderer()` phía trên) mới được bỏ qua theo quy ước.
    let mut text = TextSystem::with_font_data(font.to_vec())
        .unwrap_or_else(|e| panic!("{name}: failed to load embedded font fixture: {e}"));
    let a = 0.5_f64;
    let bd = lin3(PARENT);
    let clear = color(PARENT, 1.0);
    let tol = 2.0;

    let opaque = render_text(&mut r, &mut text, &glyph_list(glyph, 1.0), clear);
    let (x, y) = flat_interior(&opaque, nominal, slack).unwrap_or_else(|| {
        panic!(
            "{name}: không thấy vùng phủ kín gần {nominal:?} (±{slack}); các màu hay gặp nhất: {:?}",
            common_colours(&opaque)
        )
    });
    let [pr, pg, pb, pa] = opaque.pixel(x, y);
    assert_eq!(pa, 255, "{name}: nền đục");
    let source = lin3([pr, pg, pb]);
    let nominal_codes = [nominal[0], nominal[1], nominal[2], 255].map(f64::from);
    check(
        name,
        "anchor alpha 1 direct (vs font colour)",
        [pr, pg, pb, pa],
        &Expect::same(nominal_codes, f64::from(slack)),
    );

    let direct = render_text(&mut r, &mut text, &glyph_list(glyph, a as f32), clear);
    check(
        name,
        "direct alpha 0.5",
        direct.pixel(x, y),
        &Expect::same(codes(blend(source, a, a, bd), 1.0), tol),
    );

    let list = viewport(
        full_canvas(),
        Color::new(0.0, 0.0, 0.0, 0.0),
        glyph_list(glyph, a as f32),
    );
    let in_viewport = render_text(&mut r, &mut text, &list, clear);
    let expect = Expect {
        before: codes(blend(source, a * a, a, bd), 1.0),
        want: codes(blend(source, a, a, bd), 1.0),
        tol,
    };
    assert!(expect.separation() >= 15.0, "oracle không phân biệt được");
    check(name, "viewport alpha 0.5", in_viewport.pixel(x, y), &expect);
}

/// (3a) Glyph mặt nạ: pixel phủ kín ra `(C·a, a)` premultiplied. Trực tiếp và trong viewport nền trong suốt đều
/// `C·a + Bd·(1 − a)`. Tính tay (`C` trắng, `a = 0,5`, nền `PARENT`): `want` = (195,9; 205,2; 218,0); `before` ở
/// viewport (nhân `a` hai lần) = (149,1; 162,1; 179,0).
#[test]
fn case3_mask_glyph_direct_and_in_viewport() {
    glyph_case("case3 mask", MONO, "G", [255, 255, 255], 0);
}

/// (3b) Glyph màu (COLR v0 tổng hợp: hộp đỏ 900x900 em, hộp xanh lam ở giữa `200..700`, xem
/// `tests/fonts/synth_color_fonts.py`): pixel phủ kín của hộp xanh lam gần `(0, 0, 255)` (bộ vẽ glyph màu cho
/// lệch vài mã, xem `slack`); `Cs` lấy từ chính pixel đó ở `α = 1`. `α` là độ mờ của màu chữ. Shader chữ màu bỏ
/// nhân (sRGB mã hoá), giải mã sRGB rồi nhân alpha tuyến tính: trực tiếp và trong viewport đều `Cs·a + Bd·(1 − a)`.
/// Tính tay với `Cs` danh nghĩa `(0, 0, 255)`: `want` = (63,9; 93,9; 218,0); `before` ở viewport = (63,9; 93,9; 179,0).
#[test]
fn case3_color_glyph_direct_and_in_viewport() {
    glyph_case("case3 color", COLR_V0, "\u{E000}", [0, 0, 255], 12);
}

// ---------------------------------------------------------------------------------------------
// Ca 4.

/// (4) Tint alpha của blit < 1. **Không cấu hình được qua API công khai**: instance blit của viewport ghi tint
/// cố định (`BLIT_TINT` = `(1, 1, 1, 1)` trong `gpu/draw.rs`) và không có API nào đặt opacity cho viewport hay
/// lớp, nên test tích hợp này chỉ khẳng định tint ĐƠN VỊ (blit viewport đục trả đúng màu nội dung từng kênh,
/// `T·1 + Bd·0`; đây cũng là điều kiện để ca 1 quy lỗi `a²` cũ cho texture chứ không cho tint).
///
/// Tint `t < 1` được đo trong crate (`offscreen::tests::blit_tint_below_one_scales_premultiplied_rgba`, chạy
/// trong `cargo test --workspace`) qua móc chỉ-test `set_test_blit_tint`, cùng shader, blend và đường đọc về:
/// QĐ-8 nhân CẢ RGBA của texel premultiplied với `t` rồi blend premultiplied, `T·t + Bd·(1 − Ta·t)`, với
/// `t` ∈ {1; 0,5; 0}. Móc đó không phải cấu hình hợp lệ của người dùng; khi có API opacity, ca này phải chuyển
/// sang API đó.
#[test]
fn case4_blit_tint_is_identity() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer() else { return };
    let clear = color(PARENT, 1.0);
    let bg = [30_u8, 140, 220];
    let shape = [240_u8, 60, 100];
    let content = list_of([rect((16.0, 8.0), (16.0, 16.0), color(shape, 1.0))]);
    let list = viewport(VP, color(bg, 1.0), content);
    let image = render(&mut r, &list, SIZE, clear);
    // Tint 1 và `α_t = 1`: pixel = màu nội dung, đúng từng mã (`enc(lin(c)) = c`), alpha 255.
    let want = |c: [u8; 3]| [f64::from(c[0]), f64::from(c[1]), f64::from(c[2]), 255.0];
    check(
        "case4",
        "viewport background",
        image.pixel(12, 12),
        &Expect::same(want(bg), 1.0),
    );
    check(
        "case4",
        "viewport shape",
        image.pixel(32, 24),
        &Expect::same(want(shape), 1.0),
    );
}

// ---------------------------------------------------------------------------------------------
// Ca 5.

/// (5) `α = 0` ⇒ RGB = 0 ở giá trị đọc về (đo cả đường đọc về, không chỉ shader: xem phần "Đường đọc về" đầu tệp).
///
/// Xoá nền bằng màu `C` với `α = 0`: QĐ-8 nhân alpha vào giá trị xoá và biên `Image` ép `α = 0 ⇒ RGB = 0`, nên đọc
/// về `(0, 0, 0, 0)` (`want`). Trước WP-ALPHA giá trị xoá giữ RGB thẳng nên đọc về `(C, 0)` = (255, 128, 64, 0).
/// Đồng thời: viewport nền `α = 0` (màu `C`, nội dung rỗng) trên nền cha đục không đóng góp gì ở cả hai hợp đồng
/// (`Cs·0 + Bd·1` = `PARENT`).
#[test]
fn case5_zero_alpha_readback() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer() else { return };
    let c = [255_u8, 128, 64];
    // Ngưỡng 1: `enc(lin(c)) = c` đúng tới làm tròn của một lần ghi.
    let image = render(&mut r, &DisplayList::new(), SIZE, color(c, 0.0));
    let expect = Expect {
        before: [f64::from(c[0]), f64::from(c[1]), f64::from(c[2]), 0.0],
        want: [0.0; 4],
        tol: 1.0,
    };
    assert!(expect.separation() >= 15.0, "oracle không phân biệt được");
    check("case5", "clear alpha 0", image.pixel(32, 24), &expect);
    assert_eq!(
        assert_zero_alpha_has_zero_rgb("case5 clear", &image),
        (image.width * image.height) as usize
    );

    let bd = lin3(PARENT);
    let list = viewport(VP, color(c, 0.0), DisplayList::new());
    let image = render(&mut r, &list, SIZE, color(PARENT, 1.0));
    check(
        "case5",
        "viewport background alpha 0 over opaque parent",
        image.pixel(32, 24),
        &Expect::same(codes(bd, 1.0), 1.0),
    );
}

// ---------------------------------------------------------------------------------------------
// Ca 6.

/// (6) `Image` đọc về là alpha THẲNG như `offscreen.rs` hứa (`Image`: "alpha thẳng, không nhân trước").
/// Phép đo gồm đường đọc về và biên CPU của `Image`, không chỉ shader (xem phần "Đường đọc về" đầu tệp).
///
/// Hình `C` = (230, 180, 120), `a = 0,5` vẽ lên nền trong suốt `(0,0,0,0)`: target sRGB chứa `enc(lin(C)·a)`
/// (premultiplied), biên đổi trên CPU (giải mã, chia alpha, mã hoá) nên đọc về `(C, a·255)` = (230, 180, 120,
/// 127,5) (`want`). Trước WP-ALPHA `Image` chứa nguyên byte đã nhân: (168,8; 131,3; 86,4; 127,5).
///
/// Ngưỡng của hợp đồng QĐ-8 là 3 mã: phục hồi `C` từ giá trị đã lượng tử 8 bit và nhân trước (sai số khuếch đại
/// `1/a = 2` lần: làm tròn 0,5 mã trên màu đã nhân ≈ 0,7 mã sau khi chia, alpha 8 bit ≈ 0,4 mã, làm tròn cuối
/// 0,5 mã; tổng ≈ 2,2).
#[test]
fn case6_half_alpha_readback() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer() else { return };
    let a = 0.5_f64;
    let c = [230_u8, 180, 120];
    let list = list_of([rect((8.0, 8.0), (48.0, 32.0), color(c, a as f32))]);
    let image = render(&mut r, &list, SIZE, Color::new(0.0, 0.0, 0.0, 0.0));
    let premult: Rgb = std::array::from_fn(|i| lin(f64::from(c[i])) * a);
    let expect = Expect {
        before: codes(premult, a),
        want: [f64::from(c[0]), f64::from(c[1]), f64::from(c[2]), a * 255.0],
        tol: 3.0,
    };
    assert!(expect.separation() >= 15.0, "oracle không phân biệt được");
    check(
        "case6",
        "half alpha shape on transparent",
        image.pixel(32, 24),
        &expect,
    );
}

// ---------------------------------------------------------------------------------------------
// Thêm sau WP-ALPHA: α = 0 ở mọi đường đọc về.

/// Màu RGB khác 0 dùng với `α = 0`: nếu RGB lọt qua biên thì thấy ngay.
const LOUD: [u8; 3] = [255, 128, 64];

/// App headless vẽ một khung: xoá bằng `clear`, vẽ `list`.
struct OneFrame {
    clear: Color,
    list: DisplayList,
}

impl App for OneFrame {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::Resized { .. } => ctx.request_redraw(),
            PlatformEvent::RedrawRequested => {
                ctx.clear(self.clear);
                ctx.draw(self.list.clone());
            }
            _ => {}
        }
    }
}

/// `α = 0` ⇒ RGB = 0 ở MỌI đường đọc về và mọi nguồn ghi: (a) xoá `(LOUD, 0)`; (b) hình `(LOUD, 0)` trên nền
/// trong suốt; (c) viewport nền `(LOUD, 0)`, nội dung hình `α = 0`; (d) glyph mặt nạ độ mờ 0; (e) glyph màu độ mờ 0;
/// (f) đường headless (`HeadlessRunner` → `OffscreenRenderer` → `on_frame`) với (a)+(b). Mọi pixel của mọi ảnh
/// phải đúng `(0, 0, 0, 0)` (không ngưỡng: nhân 0 là chính xác, biên ép RGB = 0).
#[test]
fn zero_alpha_is_zero_rgb_on_every_readback_path() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer() else { return };
    let transparent_loud = color(LOUD, 0.0);
    let all_zero = |what: &str, image: &Image| {
        let n = assert_zero_alpha_has_zero_rgb(what, image);
        assert_eq!(
            n,
            (image.width * image.height) as usize,
            "{what}: mọi pixel alpha 0"
        );
    };

    let image = render(&mut r, &DisplayList::new(), SIZE, transparent_loud);
    all_zero("(a) clear", &image);

    let shape = list_of([rect((8.0, 8.0), (48.0, 32.0), transparent_loud)]);
    let image = render(&mut r, &shape, SIZE, transparent_loud);
    all_zero("(b) shape alpha 0", &image);

    let list = viewport(
        VP,
        transparent_loud,
        list_of([rect((4.0, 4.0), (16.0, 16.0), transparent_loud)]),
    );
    let image = render(&mut r, &list, SIZE, Color::new(0.0, 0.0, 0.0, 0.0));
    all_zero("(c) viewport alpha 0", &image);

    let mut mono = TextSystem::with_font_data(MONO.to_vec()).expect("embedded font");
    let image = render_text(&mut r, &mut mono, &glyph_list("G", 0.0), transparent_loud);
    all_zero("(d) mask glyph opacity 0", &image);

    let mut colr = TextSystem::with_font_data(COLR_V0.to_vec()).expect("embedded font");
    let image = render_text(
        &mut r,
        &mut colr,
        &glyph_list("\u{E000}", 0.0),
        transparent_loud,
    );
    all_zero("(e) colour glyph opacity 0", &image);

    let config = HeadlessConfig::new(SIZE)
        .with_time(TimeMode::Virtual)
        .with_duration(Some(Duration::from_millis(100)))
        .with_prefer_software(true);
    let mut frames = 0;
    let app = OneFrame {
        clear: transparent_loud,
        list: shape,
    };
    match HeadlessRunner::new(config).run(app, |image| {
        frames += 1;
        all_zero("(f) headless", image);
    }) {
        Ok(()) => {}
        Err(Error::NoAdapter(reason)) => return common::skip_required(&reason),
        Err(e) => panic!("{e}"),
    }
    assert!(frames >= 1, "headless phải vẽ ít nhất một khung");
}

// ---------------------------------------------------------------------------------------------
// Thêm sau WP-ALPHA: glyph màu bán trong suốt (atlas α < 1).

/// Glyph màu mà CHÍNH atlas bán trong suốt: bitmap sbix đỏ alpha 128 (`MULTI`, U+E001), texel `(128, 0, 0, 128)`
/// (đỏ đã nhân trong sRGB mã hoá). Shader bỏ nhân: `128/128 = 1` (sRGB) → `lin(1) = 1` → nhân alpha tuyến tính
/// `a = 128/255 · độ mờ`: đầu ra `(a, 0, 0, a)`.
///
/// - Trên nền cha đục (trực tiếp và trong viewport nền trong suốt): `(1·a + Bd_r·(1 − a), Bd_g·(1 − a),
///   Bd_b·(1 − a))`. Tính tay, độ mờ 1 (`a` = 0,50196): (196,1; 93,7; 123,6); độ mờ 0,5 (`a` = 0,25098):
///   (155,0; 113,7; 149,1).
/// - Trên nền trong suốt, đọc về (alpha thẳng): `(255, 0, 0)` với alpha `a·255` = 128 (độ mờ 1) và 64 (độ mờ 0,5).
///   Target lưu `enc(a)` (187,8 và 137,2); biên chia lại nên R về 255 trong `⌈0,5·255/α⌉` mã (1 và 2).
///
/// Bỏ nhân alpha tuyến tính ở shader (`vec4(rgb, a)` với blend premultiplied) cho R = 255 trên nền đục, chia trong
/// sai không gian (`lin(128/255)/a`) cho R ≈ 0,43·a: cả hai lệch > 15 mã. Ngưỡng 2 mã trên nền đục (làm tròn
/// cuối 0,5 mã + alpha texel 8 bit), 3 mã ở đọc về (thêm khuếch đại `1/a`).
#[test]
fn translucent_colour_glyph_is_premultiplied_in_linear_space() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer() else { return };
    let mut text = TextSystem::with_font_data(MULTI.to_vec())
        .unwrap_or_else(|e| panic!("failed to load embedded font fixture: {e}"));
    let glyph = "\u{E001}";
    let bd = lin3(PARENT);
    let atlas_alpha = 128.0 / 255.0;
    for opacity in [1.0_f64, 0.5] {
        let a = atlas_alpha * opacity;
        let red: Rgb = [a, 0.0, 0.0];
        let over_parent: Rgb = std::array::from_fn(|i| red[i] + bd[i] * (1.0 - a));
        let want = codes(over_parent, 1.0);
        // Trước WP-ALPHA: shader xuất `(lin(1), 0, 0, a)` thẳng và trộn alpha thẳng: cùng kết quả trực tiếp.
        let direct = render_text(
            &mut r,
            &mut text,
            &glyph_list(glyph, opacity as f32),
            color(PARENT, 1.0),
        );
        let nominal = want.map(|c| c.round() as u8);
        let (x, y) = flat_interior(&direct, [nominal[0], nominal[1], nominal[2]], 2).unwrap_or_else(|| {
            panic!(
                "opacity {opacity}: không thấy vùng phủ kín gần {nominal:?}; các màu hay gặp nhất: {:?}",
                common_colours(&direct)
            )
        });
        let case = format!("colour glyph translucent atlas, opacity {opacity}");
        check(
            &case,
            "direct over opaque",
            direct.pixel(x, y),
            &Expect::same(want, 2.0),
        );

        let list = viewport(
            full_canvas(),
            Color::new(0.0, 0.0, 0.0, 0.0),
            glyph_list(glyph, opacity as f32),
        );
        let in_viewport = render_text(&mut r, &mut text, &list, color(PARENT, 1.0));
        let before: Rgb = std::array::from_fn(|i| red[i] * a + bd[i] * (1.0 - a));
        let expect = Expect {
            before: codes(before, 1.0),
            want,
            tol: 2.0,
        };
        assert!(expect.separation() >= 15.0, "oracle không phân biệt được");
        check(
            &case,
            "viewport over opaque",
            in_viewport.pixel(x, y),
            &expect,
        );

        let alone = render_text(
            &mut r,
            &mut text,
            &glyph_list(glyph, opacity as f32),
            Color::new(0.0, 0.0, 0.0, 0.0),
        );
        let before_readback = [enc(a), 0.0, 0.0, a * 255.0];
        let expect = Expect {
            before: before_readback,
            want: [255.0, 0.0, 0.0, a * 255.0],
            tol: 3.0,
        };
        assert!(expect.separation() >= 15.0, "oracle không phân biệt được");
        check(&case, "readback on transparent", alone.pixel(x, y), &expect);
        assert_zero_alpha_has_zero_rgb(&case, &alone);
    }
}

/// Texel trong suốt hoàn toàn của glyph màu (góc ô vuông quanh emoji tròn, CBDT) không đóng góp gì: shader
/// không chia cho `α = 0` (0/0 = NaN, và NaN · 0 vẫn là NaN; ghi NaN vào đích UNORM cho 0, tức một chấm ĐEN trên
/// nền). Kiểm: emoji vẽ lên hai nền đục khác nhau (không nền nào đen); không pixel nào đen tuyệt đối `(0, 0, 0)`
/// ở cả hai ảnh (emoji này không có màu đen tuyệt đối), còn pixel nền đúng bằng nền ở cả hai ảnh, và có mực.
///
/// Lưu ý (ghi trong `changes/WP-ALPHA.md`): bỏ phép chặn `α = 0` của shader thì `min(NaN, 1)` có thể trả 1 (minNum
/// của IEEE) tuỳ trình biên dịch, khi đó đầu ra là `(..)·0 = 0`, đúng; test này chỉ bắt được khi NaN thật sự lọt
/// tới đích.
#[test]
fn colour_glyph_transparent_texels_leave_the_background_untouched() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer() else { return };
    let mut text = TextSystem::with_font_data(EMOJI.to_vec())
        .unwrap_or_else(|e| panic!("failed to load embedded font fixture: {e}"));
    let list = glyph_list("😀", 1.0);
    let (p1, p2) = (PARENT, [200_u8, 60, 40]);
    let one = render_text(&mut r, &mut text, &list, color(p1, 1.0));
    let two = render_text(&mut r, &mut text, &list, color(p2, 1.0));
    let mut background = 0;
    let mut inked = 0;
    for y in 0..one.height {
        for x in 0..one.width {
            let (a, b) = (one.pixel(x, y), two.pixel(x, y));
            assert_ne!(
                &a[..3],
                &[0, 0, 0],
                "pixel ({x}, {y}) đen tuyệt đối trên nền {p1:?}"
            );
            assert_ne!(
                &b[..3],
                &[0, 0, 0],
                "pixel ({x}, {y}) đen tuyệt đối trên nền {p2:?}"
            );
            if a[..3] == p1 && b[..3] == p2 {
                background += 1;
            } else {
                inked += 1;
            }
        }
    }
    assert!(inked > 200, "emoji phải được vẽ ({inked} pixel có mực)");
    assert!(background > 0, "phải còn pixel nền");
}

// ---------------------------------------------------------------------------------------------
// Thêm sau WP-ALPHA: nhiều lớp chồng bán trong suốt so với mô hình `over` CPU độc lập.

/// Pixel của một đích `Rgba8UnormSrgb` trong mô hình: RGB tuyến tính ĐÃ NHÂN alpha và alpha.
#[derive(Clone, Copy, Debug)]
struct Px {
    rgb: Rgb,
    a: f64,
}

impl Px {
    const CLEAR: Px = Px {
        rgb: [0.0; 3],
        a: 0.0,
    };

    /// Đầu ra shader của hình màu `code` (sRGB) với alpha `a`: `(lin(C)·a, a)` (premultiplied tuyến tính).
    fn shape(code: [u8; 3], a: f64) -> Px {
        Px {
            rgb: lin3(code).map(|c| c * a),
            a,
        }
    }

    /// Ghi vào đích 8 bit: RGB lưu `round(enc(·))` (đọc lại bằng `lin`), alpha lưu `round(a·255)`.
    fn stored(self) -> Px {
        Px {
            rgb: self.rgb.map(|c| lin(enc(c).round())),
            a: (self.a * 255.0).round() / 255.0,
        }
    }
}

/// `over` premultiplied tuyến tính, viết từ định nghĩa (Porter-Duff): `src + dst·(1 − src.a)` trên cả RGB lẫn A;
/// kết quả được ghi vào đích 8 bit.
fn over(src: Px, dst: Px) -> Px {
    Px {
        rgb: std::array::from_fn(|i| src.rgb[i] + dst.rgb[i] * (1.0 - src.a)),
        a: src.a + dst.a * (1.0 - src.a),
    }
    .stored()
}

/// Giá trị `Image` hứa cho pixel mô hình: sRGB alpha thẳng (mã thực); `α = 0` ⇒ `(0, 0, 0, 0)`.
fn straight(p: Px) -> [f64; 4] {
    if p.a == 0.0 {
        return [0.0; 4];
    }
    [
        enc(p.rgb[0] / p.a),
        enc(p.rgb[1] / p.a),
        enc(p.rgb[2] / p.a),
        p.a * 255.0,
    ]
}

/// Một lớp hình của test lớp chồng: gốc và cỡ (dp), màu sRGB, alpha.
struct Layer {
    origin: (f32, f32),
    size: (f32, f32),
    code: [u8; 3],
    a: f64,
}

/// Ba lớp chồng nhau (theo thứ tự vẽ).
const LAYERS: [Layer; 3] = [
    Layer {
        origin: (4.0, 4.0),
        size: (40.0, 28.0),
        code: [220, 40, 40],
        a: 0.6,
    },
    Layer {
        origin: (20.0, 12.0),
        size: (40.0, 28.0),
        code: [40, 200, 90],
        a: 0.5,
    },
    Layer {
        origin: (12.0, 20.0),
        size: (24.0, 24.0),
        code: [60, 80, 230],
        a: 0.4,
    },
];
/// `(x, y, chỉ số lớp phủ)`: không lớp, chỉ 1, 1+2, 1+2+3, chỉ 2, chỉ 3.
const PROBES: [(u32, u32, &[usize]); 6] = [
    (2, 2, &[]),
    (8, 8, &[0]),
    (40, 16, &[0, 1]),
    (24, 24, &[0, 1, 2]),
    (50, 36, &[1]),
    (16, 40, &[2]),
];

fn layer_list() -> DisplayList {
    list_of(
        LAYERS
            .iter()
            .map(|l| rect(l.origin, l.size, color(l.code, l.a as f32))),
    )
}

/// Mô hình: nền `base` (đã ghi vào đích) rồi lần lượt các lớp phủ điểm đo.
fn composite(base: Px, covering: &[usize]) -> Px {
    covering.iter().fold(base, |dst, &i| {
        over(Px::shape(LAYERS[i].code, LAYERS[i].a), dst)
    })
}

/// Nhiều lớp chồng bán trong suốt khớp `over` premultiplied tuyến tính tính trên CPU (mô hình độc lập ở trên,
/// lượng tử hoá 8 bit sau MỖI lần ghi như đích `Rgba8UnormSrgb`), ở bốn cấu hình:
/// 1. nền trong suốt `(0,0,0,0)`, đọc về alpha thẳng;
/// 2. nền xoá bán trong suốt `((200, 180, 40), 0,5)` (giá trị xoá nhân alpha), đọc về alpha thẳng;
/// 3. nền cha đục `PARENT`;
/// 4. cùng các lớp trong viewport nền trong suốt phủ cả ảnh, trên nền cha đục: texture = cấu hình 1 (chưa đổi ở
///    biên), rồi blit `over(texel, nền cha)`.
///
/// Ngưỡng: mô hình đã chứa mọi bước lượng tử hoá, nên chỉ còn lệch do làm tròn ở điểm `x,5` (mỗi lần ghi trước
/// có thể lệch 1 mã) và độ chính xác số thực của blend: alpha 1 mã; RGB `1 + 1/a` mã khi đọc về nền không đục
/// (biên chia `a` khuếch đại lệch 1 mã của lần ghi trước), 2 mã khi nền đục (`a = 1`). Ví dụ tính tay điểm 1+2+3
/// trên nền trong suốt (không lượng tử hoá): `a` = 1 − 0,4·0,5·0,4 = 0,88; R tuyến tính đã nhân =
/// `lin(60)·0,4 + (lin(40)·0,5 + lin(220)·0,6·0,5)·0,6` = 0,0181 + (0,0106 + 0,2147)·0,6 = 0,1533, thẳng
/// 0,1742, `enc` = 115,9.
#[test]
fn stacked_translucent_layers_match_linear_premultiplied_over() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer() else { return };
    let parent = Px::shape(PARENT, 1.0).stored();
    let clear_half = ([200_u8, 180, 40], 0.5);
    let configs: [(&str, Color, Px); 3] = [
        ("transparent", Color::new(0.0, 0.0, 0.0, 0.0), Px::CLEAR),
        (
            "half alpha clear",
            color(clear_half.0, clear_half.1 as f32),
            Px::shape(clear_half.0, clear_half.1).stored(),
        ),
        ("opaque parent", color(PARENT, 1.0), parent),
    ];
    let compare = |config: &str, image: &Image, model: &dyn Fn(&[usize]) -> Px| {
        for &(x, y, covering) in &PROBES {
            let px = model(covering);
            let want = straight(px);
            let rgb_tol = if px.a > 0.0 { 1.0 + 1.0 / px.a } else { 0.0 };
            let got = image.pixel(x, y).map(f64::from);
            let d_rgb = (0..3).map(|i| (got[i] - want[i]).abs()).fold(0.0, f64::max);
            let d_a = (got[3] - want[3]).abs();
            eprintln!(
                "MEASURED t_alpha stacked {config} ({x},{y}) layers {covering:?}: got {got:?}; model {:?}; \
                 diff rgb {d_rgb:.2} (tol {rgb_tol:.2}), alpha {d_a:.2} (tol 1)",
                rounded(want)
            );
            assert!(
                d_rgb <= rgb_tol && d_a <= 1.0,
                "{config} ({x},{y}) layers {covering:?}: got {got:?}, model {:?}",
                rounded(want)
            );
        }
        assert_zero_alpha_has_zero_rgb(config, image);
    };
    for (name, clear, base) in configs {
        let image = render(&mut r, &layer_list(), SIZE, clear);
        compare(name, &image, &|covering| composite(base, covering));
    }
    let list = viewport(
        Rect::new(Point::new(0.0, 0.0), SIZE),
        Color::new(0.0, 0.0, 0.0, 0.0),
        layer_list(),
    );
    let image = render(&mut r, &list, SIZE, color(PARENT, 1.0));
    compare("viewport over opaque parent", &image, &|covering| {
        over(composite(Px::CLEAR, covering), parent)
    });
}
