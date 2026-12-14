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
//! Tổng từng ca ≤ 1,6 mã (ca 6 phục hồi từ giá trị đã nhân nên ≤ 2,2 mã), ngưỡng đặt 2 hoặc 3 mã.

mod common;

use macon_engine::display_list::{DisplayList, RectPrimitive, TextPrimitive, ViewportPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::offscreen::{Image, OffscreenRenderer};
use macon_engine::text::{TextStyle, TextSystem};

const MONO: &[u8] = include_bytes!("fonts/MaconTestMono.ttf");
const COLR_V0: &[u8] = include_bytes!("fonts/MaconTestColrV0.ttf");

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
