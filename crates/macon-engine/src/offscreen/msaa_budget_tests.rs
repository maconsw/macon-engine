//! Ngân sách của vẽ 4 mẫu offscreen (WP-MSAA b4, `changes/WP-MSAA.md` 3.5, mục 4): khung xin chỗ cho attachment qua bốn
//! nhánh N1–N4, hạ cả khung xuống 1 mẫu khi thiếu chỗ (đếm một lần mỗi lần thử), attachment rảnh không bao giờ làm
//! bỏ primitive, và tổng byte giữ không vượt trần ở thời điểm nào. Bật 4 mẫu bằng `OffscreenConfig::with_msaa`; ca đổi số
//! mẫu giữa hai khung gọi thẳng `Gpu::set_samples`.
//!
//! Trần của mỗi ca tính ở đây bằng số học của chính test (đích + buffer đọc về + phần giữ cố định + instance +
//! attachment), không gọi phép nhận chỗ của engine.

use super::*;
use std::sync::LazyLock;

use crate::display_list::{RectPrimitive, TextPrimitive, ViewportPrimitive};
use crate::geometry::{Point, Rect};
use crate::gpu::damage_tests::FONT;
use crate::gpu::{MSAA_SAMPLES, RETRY_AFTER_FRAMES, admit_log};
use crate::profile::SceneTargetState;
use crate::resource::BYTES_PER_QUAD;
use crate::text::TextStyle;

/// Font chỉ có emoji màu (CBDT): mọi glyph cần atlas màu.
const EMOJI: &[u8] = include_bytes!("../../tests/fonts/MaconTestEmoji.ttf");
pub(super) const QUAD: u64 = BYTES_PER_QUAD as u64;
pub(super) const BACKGROUND: Color = Color::rgb(0.12, 0.14, 0.18);
/// Cỡ đích của phần lớn ca (dp = pixel ở scale 1), và một cỡ lớn hơn cho khung trước.
pub(super) const SIZE: (u32, u32) = (160, 96);
const LARGER: (u32, u32) = (200, 120);
/// Cỡ đích nhỏ: attachment của nó không đủ chỗ cho attachment của một khung `SIZE`.
const SMALL: (u32, u32) = (64, 48);

/// Đồng hồ đứng yên: ô rảnh của pool chỉ già theo số khung, không theo tốc độ máy (`T_IDLE`).
pub(super) static START: LazyLock<Instant> = LazyLock::new(Instant::now);

pub(super) fn renderer(samples: u32, retained: bool) -> Option<OffscreenRenderer> {
    let config = OffscreenConfig::new()
        .with_prefer_software(true)
        .with_retained_target(retained)
        .with_msaa(if samples == 1 { Msaa::Off } else { Msaa::X4 });
    // Các test dùng hàm này nói về đường F và ngân sách của nó; P và C có oracle riêng (`partial_tests`).
    match OffscreenRenderer::new(config) {
        Ok(mut renderer) => {
            renderer.gpu.path_caps = crate::gpu::PathCaps::default();
            Some(renderer)
        }
        Err(e @ Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
            eprintln!("SKIPPED: {e}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

pub(super) fn text_system() -> TextSystem {
    TextSystem::with_font_data(FONT.to_vec()).expect("font thử")
}

pub(super) fn draw(
    r: &mut OffscreenRenderer,
    list: &DisplayList,
    size: (u32, u32),
    text: &mut TextSystem,
) -> (Result<Image, Error>, FrameWork) {
    r.render_attempt(
        1,
        ProfileLevel::Counters,
        list,
        Size::new(size.0 as f32, size.1 as f32),
        1.0,
        BACKGROUND,
        Some(text),
        &|| *START,
    )
}

/// Ảnh của một lần thử phải thành công (đỏ ở `assert!`, không ở `expect`).
pub(super) fn image(result: Result<Image, Error>, what: &str) -> Image {
    assert!(result.is_ok(), "{what}: {:?}", result.as_ref().err());
    result.expect("đã khẳng định ở trên")
}

/// Số lần hạ mẫu: (của lần thử vừa xong, cộng dồn của bộ vẽ).
pub(super) fn degraded(r: &OffscreenRenderer, work: &FrameWork) -> (u64, u64) {
    (
        work.effects_degraded,
        r.resource_stats().diagnostics.effects_degraded,
    )
}

/// Byte đích offscreen và buffer đọc về (mỗi hàng đệm tới bội của 256).
pub(super) fn target_bytes((w, h): (u32, u32)) -> u64 {
    let row = (u64::from(w) * 4).next_multiple_of(256);
    u64::from(w) * u64::from(h) * 4 + row * u64::from(h)
}

/// Byte attachment 4 mẫu, 4 byte mỗi pixel.
pub(super) fn attachment_bytes((w, h): (u32, u32)) -> u64 {
    u64::from(w) * u64::from(h) * 4 * 4
}

/// Phần giữ ngoài pool (atlas glyph và atlas màu nếu đã có).
pub(super) fn fixed_bytes(r: &OffscreenRenderer) -> u64 {
    r.resource_stats().gpu_bytes_held - r.gpu.pool_bytes().2
}

/// `n` hình 6 × 6 trải trên đích.
pub(super) fn rects(n: usize) -> DisplayList {
    let mut list = DisplayList::new();
    for i in 0..n {
        let (x, y) = ((i % 15) as f32 * 10.0, (i / 15 % 9) as f32 * 10.0);
        list.push_rect(
            RectPrimitive::new(
                Rect::new(Point::new(x + 1.0, y + 1.0), Size::new(6.0, 6.0)),
                Color::rgb(0.9, 0.3 + (i % 5) as f32 * 0.1, 0.2),
            )
            .rounded(1.5),
        );
    }
    list
}

/// Một dòng chữ; chuỗi không có dấu cách nên mỗi ký tự là một glyph.
pub(super) fn text(content: &str) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_text(TextPrimitive::new(
        Point::new(2.0, 20.0),
        content,
        Color::WHITE,
        TextStyle::new(12.0),
    ));
    list
}

/// `list` rồi `more` (cùng thứ tự vẽ).
pub(super) fn with(mut list: DisplayList, more: &DisplayList) -> DisplayList {
    for primitive in more.iter() {
        list.push(primitive.clone());
    }
    list
}

/// Một viewport `size` chứa một hình.
fn viewport(size: (u32, u32)) -> DisplayList {
    let mut content = DisplayList::new();
    content.push_rect(RectPrimitive::new(
        Rect::new(Point::new(2.0, 2.0), Size::new(6.0, 6.0)),
        Color::rgb(1.0, 0.0, 0.0),
    ));
    let mut list = DisplayList::new();
    list.push_viewport(ViewportPrimitive::new(
        Rect::new(
            Point::new(5.0, 5.0),
            Size::new(size.0 as f32, size.1 as f32),
        ),
        Color::rgb(0.0, 0.0, 1.0),
        content,
    ));
    list
}

/// Khung 1 mẫu: ảnh giống `Off` từng byte (I-7).
pub(super) fn same(off: &Image, x4: &Image, what: &str) {
    assert_eq!((off.width, off.height), (x4.width, x4.height), "{what}");
    assert_eq!(
        off.max_channel_diff(x4),
        Some(0),
        "{what}: khác ảnh Off từng byte"
    );
}

/// Khung 4 mẫu trên nền đục: mỗi kênh lệch `Off` tối đa 1 (6.2).
fn close(off: &Image, x4: &Image, what: &str) {
    assert_eq!((off.width, off.height), (x4.width, x4.height), "{what}");
    let diff = off.max_channel_diff(x4);
    assert!(diff.is_some_and(|d| d <= 1), "{what}: lệch {diff:?}");
}

/// Trần vừa đúng (đích + phần giữ cố định + instance + attachment): vẽ 4 mẫu, không hạ. Thiếu MỘT byte: cả khung 1 mẫu,
/// ảnh giống `Off` từng byte, không tạo attachment nào, đếm đúng một lần mỗi lần thử, kể cả lần thử vẽ lại vì atlas
/// glyph đầy (hai lần vẽ, một lần đếm).
#[test]
fn a_short_budget_draws_single_sample_and_counts_once() {
    let _watchdog = crate::gpu::test_watchdog();
    let list = with(rects(9), &text("Hồng4x"));
    for short in [0, 1] {
        let (Some(mut off), Some(mut x4)) = (renderer(1, false), renderer(MSAA_SAMPLES, false))
        else {
            return;
        };
        let (mut text_off, mut text_x4) = (text_system(), text_system());
        let what = format!("thiếu {short} byte");
        let (reference, off_work) = draw(&mut off, &list, SIZE, &mut text_off);
        let reference = image(reference, &what);
        let budget = fixed_bytes(&x4)
            + target_bytes(SIZE)
            + off_work.instance_bytes
            + attachment_bytes(SIZE)
            - short;
        x4.set_budget(ResourceBudget::new(budget, u64::MAX));
        for frame in 1..=2 {
            let (got, work) = draw(&mut x4, &list, SIZE, &mut text_x4);
            let got = image(got, &what);
            let what = format!("{what}, khung {frame}");
            if short == 0 {
                assert_eq!(x4.gpu.drawn_samples, [MSAA_SAMPLES], "{what}");
                assert_eq!(degraded(&x4, &work), (0, 0), "{what}");
                assert_eq!(x4.gpu.pool_bytes().2, attachment_bytes(SIZE), "{what}");
                close(&reference, &got, &what);
            } else {
                assert_eq!(x4.gpu.drawn_samples, [1], "{what}");
                assert_eq!(degraded(&x4, &work), (1, frame), "{what}");
                assert_eq!(work.targets_created, 0, "{what}: không tạo attachment");
                assert_eq!(x4.gpu.pool_bytes().2, 0, "{what}: không giữ attachment");
                same(&reference, &got, &what);
            }
        }
        if short == 1 {
            // Atlas đầy giữa khung: hai lần vẽ, cả hai 1 mẫu, đếm một lần. Lần vẽ đầu thiếu 6 glyph nên cần ít instance
            // hơn: trần thấp thêm chừng đó để nó cũng thiếu chỗ.
            x4.set_budget(ResourceBudget::new(budget - 6 * QUAD, u64::MAX));
            x4.gpu.fill_glyph_atlas();
            let other = with(rects(9), &text("Đặngqz"));
            let (redrawn, work) = draw(&mut x4, &other, SIZE, &mut text_x4);
            image(redrawn, "vẽ lại");
            let draws = x4.gpu.attempt_draws.iter();
            let samples: Vec<Vec<u32>> = draws
                .map(|passes| passes.iter().map(|pass| pass.samples).collect())
                .collect();
            assert_eq!(samples, [[1], [1]], "hai lần vẽ, đều hạ");
            assert_eq!(degraded(&x4, &work), (1, 3), "vẽ lại: đếm một lần");
        }
    }
}

/// Một ca của I-6: attachment rảnh của khung trước được thả TRƯỚC khi bỏ bất kỳ primitive nào.
struct IdleCase {
    name: &'static str,
    list: DisplayList,
    emoji: bool,
    /// Byte mà khung cần ngoài phần giữ và đích.
    need: u64,
    /// Phần thiếu của bộ vẽ 4 mẫu khi attachment rảnh chưa được thả.
    gap: u64,
}

/// Khung đầu để lại một attachment rảnh; trần của khung sau vừa với `Off`, và chỉ vừa với bộ vẽ 4 mẫu khi attachment đó
/// được thả. Attachment rảnh cùng cỡ thì sau khi thả không còn chỗ cho attachment mới (1 mẫu, đếm một lần); cỡ lớn hơn thì
/// còn (4 mẫu). `false`: không có adapter.
fn idle_msaa_yields_to(case: &IdleCase) -> bool {
    let IdleCase { name, list, .. } = case;
    for before in [SIZE, LARGER] {
        let what = format!("{name}, attachment rảnh {before:?}");
        let (Some(mut off), Some(mut x4)) = (renderer(1, false), renderer(MSAA_SAMPLES, false))
        else {
            return false;
        };
        let font = || {
            let data = if case.emoji { EMOJI } else { FONT };
            TextSystem::with_font_data(data.to_vec()).expect("font thử")
        };
        let (mut text_off, mut text_x4) = (font(), font());
        let (first, _) = draw(&mut x4, &rects(1), before, &mut text_x4);
        image(first, &what);
        let idle = attachment_bytes(before);
        assert_eq!(x4.gpu.pool_bytes().2, idle, "{what}: attachment rảnh");
        // `Off` vừa. Bộ vẽ 4 mẫu: attachment rảnh vừa lúc bắt đầu dựng, nhưng không vừa cùng cả nhu cầu.
        let budget = fixed_bytes(&off) + target_bytes(SIZE) + idle + case.need - case.gap;
        let budget = ResourceBudget::new(budget, u64::MAX);
        let held_at_start = fixed_bytes(&x4) + target_bytes(SIZE) + idle;
        assert!(held_at_start <= budget.max_gpu_bytes, "{what}: ca rỗng");
        off.set_budget(budget);
        x4.set_budget(budget);
        let (a, _) = draw(&mut off, list, SIZE, &mut text_off);
        let (b, work) = draw(&mut x4, list, SIZE, &mut text_x4);
        let a = image(a, &format!("{what}: Off"));
        let b = image(b, &what);
        assert_eq!(
            crate::resource::Diagnostics {
                effects_degraded: 0,
                ..x4.resource_stats().diagnostics
            },
            off.resource_stats().diagnostics,
            "{what}: bộ đếm như Off, trừ số lần hạ mẫu"
        );
        assert_eq!(x4.gpu.drawn_samples.len() as u32, work.passes, "{what}");
        if before == LARGER {
            let samples = &x4.gpu.drawn_samples;
            assert!(samples.iter().all(|&n| n == MSAA_SAMPLES), "{what}");
            assert_eq!(degraded(&x4, &work), (0, 0), "{what}");
            close(&a, &b, &what);
        } else {
            assert!(x4.gpu.drawn_samples.iter().all(|&n| n == 1), "{what}");
            assert_eq!(degraded(&x4, &work), (1, 1), "{what}");
            assert!(
                x4.gpu.msaa_targets().is_empty(),
                "{what}: attachment đã thả"
            );
            same(&a, &b, &what);
        }
    }
    true
}

/// I-6 cho hình, glyph, glyph màu (atlas màu tạo lười) và viewport, theo thứ tự đó: test dừng ở ca đỏ đầu tiên. Thiếu
/// một byte; viewport thiếu ngay ở texture của nó, trước nội dung. Chuỗi chữ dài có test riêng ngay dưới.
#[test]
fn idle_msaa_never_drops_a_primitive() {
    let _watchdog = crate::gpu::test_watchdog();
    let case = |name, list, emoji, need, gap| IdleCase {
        name,
        list,
        emoji,
        need,
        gap,
    };
    let view = 40 * 30 * 4 + 2 * QUAD;
    let cases = [
        case("hình", rects(40), false, 40 * QUAD, 1),
        case("glyph", text("ABCDEFGHIJ"), false, 10 * QUAD, 1),
        case(
            "glyph màu",
            text("😀😀"),
            true,
            4 * 1024 * 1024 + 2 * QUAD,
            1,
        ),
        case("viewport", viewport((40, 30)), false, view, QUAD + 1),
    ];
    for case in &cases {
        if !idle_msaa_yields_to(case) {
            return;
        }
    }
}

/// I-6 cho một chuỗi chữ dài: `Admit::room` cắt chuỗi TRƯỚC khi dàn, nên attachment rảnh phải được thả và chỗ tính lại
/// trước lúc cắt (3.5). Thiếu 300 trong 400 glyph. Test riêng, để đột biến của đường cắt (MS-12, MS-79) bị bắt ở chính ca
/// này.
#[test]
fn idle_msaa_never_cuts_a_long_text() {
    let _watchdog = crate::gpu::test_watchdog();
    idle_msaa_yields_to(&IdleCase {
        name: "chuỗi chữ dài",
        list: text(&"Đ".repeat(400)),
        emoji: false,
        need: 400 * QUAD,
        gap: 300 * QUAD,
    });
}

/// `R` đang giữ và một attachment rảnh cỡ khác: hình chỉ vừa khi có gì đó được thả ⇒ attachment rảnh bị thả, `R` ở lại (thứ
/// tự 3.5: attachment rảnh, ô rảnh khác, rồi `R`). Chỗ vừa thả đủ cho attachment của khung: vẽ 4 mẫu.
#[test]
fn idle_msaa_is_released_before_the_scene_target() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut x4) = renderer(MSAA_SAMPLES, false) else {
        return;
    };
    let mut text = text_system();
    image(draw(&mut x4, &rects(1), LARGER, &mut text).0, "4 mẫu");
    let idle = attachment_bytes(LARGER);
    x4.set_retained_target(true);
    // Khung cấp `R` vẽ 1 mẫu: pool không có attachment nào khác.
    x4.gpu.set_samples(1);
    image(draw(&mut x4, &rects(1), SIZE, &mut text).0, "cấp R");
    x4.gpu.set_samples(MSAA_SAMPLES);
    let scene = u64::from(SIZE.0) * u64::from(SIZE.1) * 4;
    assert_eq!(x4.gpu.pool_bytes(), (scene, idle, scene + idle));
    let budget = fixed_bytes(&x4) + target_bytes(SIZE) + scene + idle + 40 * QUAD - 1;
    x4.set_budget(ResourceBudget::new(budget, u64::MAX));
    admit_log::start();
    image(draw(&mut x4, &rects(40), SIZE, &mut text).0, "40 hình");
    let log = admit_log::take();
    assert_eq!(log.count(|s| s == admit_log::Step::Shed), 0, "{log:?}");
    assert_eq!(log.over, 0, "{log:?}");
    let drawn = attachment_bytes(SIZE);
    assert_eq!(
        x4.gpu.pool_bytes(),
        (scene, drawn, scene + drawn),
        "giữ R, thả attachment rảnh"
    );
    assert_eq!(x4.gpu.drawn_samples, [MSAA_SAMPLES]);
}

/// Texture viewport rảnh chiếm chỗ của một hình: bộ vẽ 4 mẫu thả nó trước khi bỏ hình (3.5), còn `Off` giữ nguyên hành vi
/// có từ trước (giữ texture, bỏ hình) và không duyệt ô nào của pool để tìm attachment.
#[test]
fn idle_viewports_yield_to_a_rect_only_when_msaa_is_requested() {
    let _watchdog = crate::gpu::test_watchdog();
    let view = 40 * 30 * 4;
    for samples in [1, MSAA_SAMPLES] {
        let Some(mut r) = renderer(samples, false) else {
            return;
        };
        let mut text = text_system();
        let list = viewport((40, 30));
        r.gpu.set_samples(1);
        image(draw(&mut r, &list, SIZE, &mut text).0, "viewport");
        r.gpu.set_samples(samples);
        assert_eq!(r.gpu.pool_bytes(), (0, view, view));
        let budget = fixed_bytes(&r) + target_bytes(SIZE) + view + 40 * QUAD - 1;
        r.set_budget(ResourceBudget::new(budget, u64::MAX));
        let scanned = r.gpu.pool_slots_scanned();
        let (result, work) = draw(&mut r, &rects(40), SIZE, &mut text);
        if samples == 1 {
            assert_eq!(r.gpu.pool_slots_scanned(), scanned, "Off: không duyệt ô");
        }
        let dropped = r.resource_stats().diagnostics.rects_dropped;
        let kept = r.gpu.pool_bytes().2;
        let got = (result.is_ok(), dropped, kept, degraded(&r, &work).0);
        let expected = if samples == 1 {
            (false, 1, view, 0)
        } else {
            (true, 0, 0, 1)
        };
        assert_eq!(got, expected, "{samples} mẫu");
    }
}

/// Texture của một viewport mới chỉ thiếu chỗ của attachment rảnh: attachment bị thả, texture viewport rảnh khác ở lại
/// (bậc đầu của thang), khi `R` vắng và khi `R` đang giữ (`R` cũng ở lại). Attachment đó nhỏ hơn attachment mà khung cần, nên
/// khung hạ xuống 1 mẫu (N4: không thả thêm gì).
#[test]
fn a_viewport_takes_the_room_of_idle_msaa_first() {
    let _watchdog = crate::gpu::test_watchdog();
    for retained in [false, true] {
        let Some(mut x4) = renderer(MSAA_SAMPLES, false) else {
            return;
        };
        let mut text = text_system();
        image(draw(&mut x4, &rects(1), SMALL, &mut text).0, "attachment");
        x4.set_retained_target(retained);
        let list = viewport((40, 30));
        x4.gpu.set_samples(1);
        image(draw(&mut x4, &list, SIZE, &mut text).0, "viewport");
        x4.gpu.set_samples(MSAA_SAMPLES);
        let scene = u64::from(retained) * u64::from(SIZE.0) * u64::from(SIZE.1) * 4;
        let (view, new) = (40 * 30 * 4, 50 * 30 * 4);
        let idle = attachment_bytes(SMALL) + view;
        assert_eq!(x4.gpu.pool_bytes(), (scene, idle, scene + idle));
        let budget = fixed_bytes(&x4) + target_bytes(SIZE) + scene + idle + new;
        x4.set_budget(ResourceBudget::new(budget, u64::MAX));
        let list = viewport((50, 30));
        image(draw(&mut x4, &list, SIZE, &mut text).0, "viewport mới");
        let kept = view + new;
        let what = format!("R {retained}");
        assert_eq!(x4.gpu.pool_bytes(), (scene, kept, scene + kept), "{what}");
        assert_eq!(x4.gpu.drawn_samples, [1, 1], "{what}");
    }
}

/// PRNG tất định (xorshift64*), như các test ngẫu nhiên khác của crate.
pub(super) struct Rng(pub(super) u64);

impl Rng {
    pub(super) fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 16) % n
    }
}

/// I-5, I-6, I-7 trên chuỗi khung ngẫu nhiên (cỡ, số hình, chữ, viewport, trần quanh các ngưỡng): sau mỗi lần vẽ, đích +
/// instance + mọi thứ bộ vẽ còn giữ (attachment của khung nằm lại pool) không vượt trần, và không bước nào giữa khung
/// vượt (`admit_log`); khung không bỏ gì ở `Off` thì cũng không bỏ gì ở đây (và cùng lượt vẽ, cùng byte instance); khung 1
/// mẫu giống `Off` từng byte. Chiều ngược lại không đòi: bộ vẽ 4 mẫu thả cả texture viewport rảnh trước khi bỏ một hình,
/// `Off` thì không (hành vi có từ trước, giữ nguyên), nên `Off` có thể bỏ nhiều hơn. Khung `Off` bỏ bớt thì `X4` không bỏ
/// nhiều hơn ở TỪNG bộ đếm (hình, viewport, glyph, tổng); danh tính primitive: `x4_drops_the_primitives_that_off_drops`.
#[test]
fn hard_budget_is_never_exceeded_mid_frame() {
    let _watchdog = crate::gpu::test_watchdog();
    let (Some(mut off), Some(mut x4)) = (renderer(1, false), renderer(MSAA_SAMPLES, false)) else {
        return;
    };
    let (mut text_off, mut text_x4) = (text_system(), text_system());
    let mut rng = Rng(0x0b45_eed0_b4b4);
    let sizes = [(64, 48), (96, 64), (128, 64)];
    let (mut four, mut single, mut short, mut refused, mut dropped) = (0, 0, 0, 0, 0);
    let mut fewer = 0;
    for frame in 0..400 {
        let size = sizes[rng.below(3) as usize];
        let mut list = rects(rng.below(30) as usize);
        if rng.below(3) == 0 {
            list = with(list, &text(&"aĐ".repeat(1 + rng.below(40) as usize)));
        }
        if rng.below(4) == 0 {
            list = with(list, &viewport((16 + rng.below(16) as u32, 16)));
        }
        // Nhu cầu của khung không attachment: đo ở `Off` với ngân sách rộng.
        off.set_budget(ResourceBudget::default());
        let (free, free_work) = draw(&mut off, &list, size, &mut text_off);
        image(free, "ngân sách rộng");
        let need = free_work.instance_bytes + free_work.transient_peak_bytes;
        let base = fixed_bytes(&off) + target_bytes(size) + need;
        let max = match rng.below(6) {
            0 => base - 1 - rng.below(need.max(1)),
            1 => base,
            2 => base + attachment_bytes(size) - 1 - rng.below(QUAD),
            3 => base + attachment_bytes(size),
            4 => base + rng.below(2 * attachment_bytes(size)),
            _ => base + attachment_bytes(sizes[rng.below(3) as usize]) - rng.below(3) * QUAD,
        };
        let budget = ResourceBudget::new(max, u64::MAX);
        off.set_budget(budget);
        x4.set_budget(budget);
        let what = format!("khung {frame} cỡ {size:?} trần {max} nhu cầu {need}");
        let marks = (
            off.resource_stats().diagnostics,
            x4.resource_stats().diagnostics,
        );
        let (a, off_work) = draw(&mut off, &list, size, &mut text_off);
        admit_log::start();
        let (b, work) = draw(&mut x4, &list, size, &mut text_x4);
        let log = admit_log::take();
        assert_eq!(log.over, 0, "{what}: vượt trần giữa khung");
        if work.passes > 0 {
            let held = x4.resource_stats().gpu_bytes_held;
            let total = target_bytes(size) + work.instance_bytes + held;
            assert!(total <= max, "{what}: tổng {total}");
        }
        let dropped_of = |now: crate::resource::Diagnostics, mark: crate::resource::Diagnostics| {
            (
                now.over_budget - mark.over_budget,
                now.rects_dropped - mark.rects_dropped,
                now.viewports_skipped - mark.viewports_skipped,
                now.glyphs_dropped - mark.glyphs_dropped,
            )
        };
        let off_drops = dropped_of(off.resource_stats().diagnostics, marks.0);
        let drops = dropped_of(x4.resource_stats().diagnostics, marks.1);
        assert!(
            drops.0 <= off_drops.0
                && drops.1 <= off_drops.1
                && drops.2 <= off_drops.2
                && drops.3 <= off_drops.3,
            "{what}: bỏ {drops:?}, Off {off_drops:?}"
        );
        if a.is_ok() {
            assert!(b.is_ok(), "{what}: {:?}", b.err());
            assert_eq!(drops, (0, 0, 0, 0), "{what}");
            assert_eq!(
                (off_work.passes, off_work.instance_bytes),
                (work.passes, work.instance_bytes),
                "{what}: cùng lượt vẽ"
            );
        }
        fewer += u32::from(drops.0 < off_drops.0);
        dropped += u32::from(off_drops != (0, 0, 0, 0));
        refused += u32::from(work.passes == 0);
        short += u32::from(degraded(&x4, &work).0 == 1);
        assert!(degraded(&x4, &work).0 <= 1, "{what}");
        if let (Ok(a), Ok(b)) = (a, b) {
            assert!(
                x4.gpu
                    .drawn_samples
                    .iter()
                    .all(|n| *n == x4.gpu.drawn_samples[0]),
                "{what}: một số mẫu cho cả khung"
            );
            if x4.gpu.drawn_samples[0] == MSAA_SAMPLES {
                four += 1;
                close(&a, &b, &what);
            } else {
                single += 1;
                same(&a, &b, &what);
            }
        }
    }
    println!(
        "MEASURED msaa b4 budget frames=400 four={four} single={single} degraded={short} refused={refused} \
         dropped={dropped} fewer_than_off={fewer}"
    );
    assert!(
        four > 50 && single > 50 && short > 50 && dropped > 20,
        "bộ ca lệch"
    );
}

/// Một lần thử như `render_attempt`, nhưng trả ảnh cả khi khung bỏ primitive (`render` trả lỗi thay vì ảnh). Trần phải đủ
/// cho phần giữ và đích lúc bắt đầu, nên thang đuổi của đích không chạy ở cả hai đường.
fn draw_with_drops(
    r: &mut OffscreenRenderer,
    list: &DisplayList,
    size: (u32, u32),
    text: &mut TextSystem,
) -> Image {
    let _gpu = lock_gpu();
    let held = r.gpu.stats().gpu_bytes_held + target_bytes(size);
    assert!(held <= r.gpu.acct.budget.max_gpu_bytes, "trần của ca");
    r.gpu.begin_attempt(1, ProfileLevel::Counters);
    let texture = r.gpu.core.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("drops target"),
        size: wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    r.gpu.acct.reserved_gpu = target_bytes(size);
    let full = r
        .gpu
        .draw_frame(&view, None, BACKGROUND, list, Some(text), 1.0, size);
    assert!(!full, "atlas glyph không đầy");
    let bytes = r.read_back(&texture, size.0, size.1, &|| *START);
    r.gpu.end_attempt();
    r.gpu.acct.clear_reservations();
    into_straight(bytes.expect("đọc ảnh"), true)
}

/// Cảnh nhiều loại nội dung xen kẽ, mỗi primitive nằm trong một ô riêng không chồng nhau: hình, glyph (mỗi chữ một
/// primitive), và hai viewport cỡ `views` (mỗi cái một hình bên trong). Trả cảnh và `(tên, ô)` của từng primitive.
fn mixed_scene(views: [(u32, u32); 2], views_first: bool) -> (DisplayList, Vec<(String, Rect)>) {
    let mut list = DisplayList::new();
    let mut boxes = Vec::new();
    let cell = |x: f32, y: f32, w: f32, h: f32| Rect::new(Point::new(x, y), Size::new(w, h));
    let push_views = |list: &mut DisplayList, boxes: &mut Vec<(String, Rect)>| {
        for (i, (w, h)) in views.into_iter().enumerate() {
            let (x, y, w, h) = (2.0 + i as f32 * 60.0, 50.0, w as f32, h as f32);
            let mut content = DisplayList::new();
            content.push_rect(RectPrimitive::new(
                cell(2.0, 2.0, 6.0, 6.0),
                Color::rgb(1.0, 0.0, 0.0),
            ));
            let blue = Color::rgb(0.0, 0.0, 1.0);
            list.push_viewport(ViewportPrimitive::new(cell(x, y, w, h), blue, content));
            boxes.push((format!("viewport {i}"), cell(x + 10.0, y, w - 10.0, h)));
            boxes.push((format!("hình trong viewport {i}"), cell(x, y, 10.0, 10.0)));
        }
    };
    if views_first {
        push_views(&mut list, &mut boxes);
    }
    for i in 0..10 {
        let x = i as f32 * 15.0;
        for (row, y) in [(0, 2.0), (1, 14.0)] {
            list.push_rect(RectPrimitive::new(
                cell(x + 1.0, y, 6.0, 6.0),
                Color::rgb(0.9, 0.5, 0.2),
            ));
            boxes.push((format!("hình {row}.{i}"), cell(x, y - 1.0, 8.0, 8.0)));
        }
        list.push_text(TextPrimitive::new(
            Point::new(x + 2.0, 28.0),
            ["H", "E", "F"][i % 3],
            Color::WHITE,
            TextStyle::new(12.0),
        ));
        boxes.push((format!("glyph {i}"), cell(x, 25.0, 15.0, 20.0)));
        if i == 4 && !views_first {
            push_views(&mut list, &mut boxes);
        }
    }
    (list, boxes)
}

/// Tên các primitive thiếu trong `got`: ô của nó khác ảnh đủ (lệch tối đa 1 mã mỗi kênh ở 4 mẫu).
fn missing<'a>(full: &Image, got: &Image, boxes: &'a [(String, Rect)]) -> Vec<&'a str> {
    let differs = |r: &Rect| {
        let (x0, y0) = (r.origin.x as u32, r.origin.y as u32);
        let (x1, y1) = (x0 + r.size.width as u32, y0 + r.size.height as u32);
        (y0..y1).any(|y| {
            (x0..x1).any(|x| {
                let (a, b) = (full.pixel(x, y), got.pixel(x, y));
                (0..4).any(|c| a[c].abs_diff(b[c]) > 1)
            })
        })
    };
    boxes
        .iter()
        .filter(|(_, r)| differs(r))
        .map(|(name, _)| name.as_str())
        .collect()
}

/// I-6 cho TỪNG primitive, đọc từ ảnh chứ không chỉ từ bộ đếm. Cảnh có hình, glyph, viewport và hình trong viewport; trần
/// quét từ lúc gần như không đủ chỗ cho gì tới lúc đủ hết; pool của `X4` có thêm một attachment rảnh.
///
/// - Không có texture viewport rảnh: `X4` bỏ ĐÚNG những primitive mà `Off` bỏ.
/// - Có một texture viewport rảnh (đúng khoá của viewport sắp vẽ, hoặc khoá khác): cũng vậy, trừ ngoại lệ đã biết. Thiếu chỗ
///   cho một hình thì `X4` thả texture đó rồi vẽ hình, còn `Off` bỏ hình và giữ texture
///   (`idle_viewports_yield_to_a_rect_only_when_msaa_is_requested`), nên byte của hình ấy có thể làm thiếu chỗ một primitive
///   SAU nó mà `Off` vẽ được. Test đòi mọi ngoại lệ đúng dạng này và còn xuất hiện (`changes/WP-MSAA.md` mục 10, b4 fix1).
#[test]
fn x4_drops_the_primitives_that_off_drops() {
    let _watchdog = crate::gpu::test_watchdog();
    let (Some(mut off), Some(mut x4)) = (renderer(1, false), renderer(MSAA_SAMPLES, false)) else {
        return;
    };
    let (mut text_off, mut text_x4) = (text_system(), text_system());
    // 128 byte: nhỏ hơn phần hình và glyph đứng trước viewport, nên `Off` cũng bỏ bớt cả ở đó.
    let small = (4, 2);
    let (mut cases, mut dropped, mut traded) = (0, 0, 0);
    for views_first in [false, true] {
        let views = [(40, 30), (30, 20)];
        let (list, boxes) = mixed_scene(views, views_first);
        off.set_budget(ResourceBudget::default());
        let (full, free) = draw(&mut off, &list, SIZE, &mut text_off);
        let full = image(full, "đủ chỗ");
        let blank = draw(&mut off, &DisplayList::new(), SIZE, &mut text_off).0;
        let blank = image(blank, "nền");
        assert_eq!(missing(&full, &blank, &boxes).len(), boxes.len(), "ô rỗng");
        let need = free.instance_bytes + free.transient_peak_bytes;
        for idle_view in [None, Some(views[0]), Some((24, 20))] {
            let held = idle_view.map_or(0, |(w, h)| u64::from(w) * u64::from(h) * 4);
            let mut extra = 0;
            while extra <= need + held {
                for (r, text, samples) in [
                    (&mut off, &mut text_off, 1),
                    (&mut x4, &mut text_x4, MSAA_SAMPLES),
                ] {
                    r.set_budget(ResourceBudget::default());
                    r.gpu.release_idle_viewports();
                    image(draw(r, &rects(1), small, text).0, "attachment");
                    if let Some(size) = idle_view {
                        // 1 mẫu: chỉ để lại texture viewport, không để lại attachment của khung đó.
                        r.gpu.set_samples(1);
                        image(draw(r, &viewport(size), SIZE, text).0, "viewport");
                        r.gpu.set_samples(samples);
                    }
                }
                let idle = attachment_bytes(small) + held;
                assert_eq!(
                    (off.gpu.pool_bytes().2, x4.gpu.pool_bytes().2),
                    (held, idle)
                );
                let max = fixed_bytes(&off) + target_bytes(SIZE) + idle + extra;
                let budget = ResourceBudget::new(max, u64::MAX);
                off.set_budget(budget);
                x4.set_budget(budget);
                let a = draw_with_drops(&mut off, &list, SIZE, &mut text_off);
                let b = draw_with_drops(&mut x4, &list, SIZE, &mut text_x4);
                let (a, b) = (missing(&full, &a, &boxes), missing(&full, &b, &boxes));
                let what = format!(
                    "viewport trước {views_first}, viewport rảnh {idle_view:?}, dư {extra}: X4 bỏ {b:?}, Off bỏ {a:?}"
                );
                let order = |name: &str| boxes.iter().position(|(other, _)| other == name);
                let more = b.iter().filter(|name| !a.contains(name));
                let mut trade = false;
                for extra in more {
                    // `X4` đã vẽ một primitive đứng trước mà `Off` bỏ.
                    let earlier = a
                        .iter()
                        .any(|name| !b.contains(name) && order(name) < order(extra));
                    assert!(idle_view.is_some() && earlier, "{what}");
                    trade = true;
                }
                if idle_view.is_none() {
                    assert_eq!(a, b, "{what}");
                }
                traded += u32::from(trade);
                cases += 1;
                dropped += u32::from(!a.is_empty());
                extra += 136;
            }
        }
    }
    println!(
        "MEASURED msaa b4 dropped identity cases={cases} off_dropped={dropped} traded={traded}"
    );
    assert!(traded > 0, "ngoại lệ đã biết không còn: sửa tài liệu I-6");
    assert!(cases > 100 && dropped > 50, "bộ ca lệch");
}

/// Error scope báo lỗi ở lần thử vừa TẠO attachment (GPU hết bộ nhớ thật dù sổ còn chỗ): texture hỏng không được dùng
/// lại, và [`RETRY_AFTER_FRAMES`] khung sau đi 1 mẫu (đếm hạ mẫu) trước khi thử lại, như `R`; `ResourceBudget` đổi thì
/// thử lại ngay. Lỗi ở lần thử DÙNG LẠI attachment không phải lỗi cấp: không chờ.
#[test]
fn a_failed_attachment_waits_before_it_is_retried() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut x4) = renderer(MSAA_SAMPLES, false) else {
        return;
    };
    let mut text = text_system();
    let list = rects(5);
    let mut step = |x4: &mut OffscreenRenderer, what: &str| {
        let (result, work) = draw(x4, &list, SIZE, &mut text);
        image(result, what);
        (x4.gpu.drawn_samples.clone(), degraded(x4, &work).0)
    };
    let (four, one) = ((vec![MSAA_SAMPLES], 0), (vec![1], 1));
    OffscreenRenderer::force_scope_error();
    assert_eq!(step(&mut x4, "tạo lỗi"), four);
    assert!(x4.gpu.msaa_targets().is_empty(), "attachment lỗi bị thả");
    for i in 0..RETRY_AFTER_FRAMES {
        assert_eq!(step(&mut x4, "chờ"), one, "khung chờ {i}");
    }
    assert_eq!(step(&mut x4, "thử lại"), four);
    OffscreenRenderer::force_scope_error();
    assert_eq!(step(&mut x4, "lỗi khi dùng lại"), four);
    assert_eq!(step(&mut x4, "không chờ"), four);
    // Tạo mới (cỡ khác) lại lỗi, rồi ngân sách đổi.
    x4.gpu.release_idle_viewports();
    OffscreenRenderer::force_scope_error();
    assert_eq!(step(&mut x4, "tạo lỗi lần hai"), four);
    assert_eq!(step(&mut x4, "chờ"), one);
    x4.set_budget(ResourceBudget::new(1 << 29, 1 << 29));
    assert_eq!(step(&mut x4, "ngân sách đổi"), four);
}

/// Một lần thử khung tiêu đúng MỘT khung chờ, kể cả khi nó vẽ hai lượt vì atlas glyph đầy: cả hai lượt 1 mẫu dù ngân sách
/// đủ cho 4 mẫu, và khung kế tiếp mới thử cấp lại. Lần vẽ lại rơi vào khung chờ cuối (còn chờ 1), rồi vào khung chờ đầu:
/// tổng số khung chờ luôn là [`RETRY_AFTER_FRAMES`].
#[test]
fn a_redraw_spends_one_waiting_frame() {
    let _watchdog = crate::gpu::test_watchdog();
    for redrawn in [RETRY_AFTER_FRAMES - 1, 0] {
        let Some(mut x4) = renderer(MSAA_SAMPLES, false) else {
            return;
        };
        let mut text_x4 = text_system();
        let list = rects(5);
        OffscreenRenderer::force_scope_error();
        image(draw(&mut x4, &list, SIZE, &mut text_x4).0, "tạo lỗi");
        let passes = |x4: &OffscreenRenderer| -> Vec<Vec<u32>> {
            let draws = x4.gpu.attempt_draws.iter();
            draws
                .map(|passes| passes.iter().map(|pass| pass.samples).collect())
                .collect()
        };
        for i in 0..RETRY_AFTER_FRAMES {
            let what = format!("vẽ lại ở khung chờ {redrawn}, khung chờ {i}");
            let (result, work) = if i == redrawn {
                x4.gpu.fill_glyph_atlas();
                let list = with(rects(5), &text("Đặngqz"));
                draw(&mut x4, &list, SIZE, &mut text_x4)
            } else {
                draw(&mut x4, &list, SIZE, &mut text_x4)
            };
            image(result, &what);
            let draws = if i == redrawn { 2 } else { 1 };
            assert_eq!(passes(&x4), vec![vec![1]; draws], "{what}");
            assert_eq!(work.effects_degraded, 1, "{what}: đếm một lần");
            assert_eq!(work.targets_created, 0, "{what}: không tạo attachment");
        }
        let (result, work) = draw(&mut x4, &list, SIZE, &mut text_x4);
        image(result, "thử lại");
        let what = format!("vẽ lại ở khung chờ {redrawn}: khung kế tiếp thử lại");
        assert_eq!(passes(&x4), [[MSAA_SAMPLES]], "{what}");
        assert_eq!(
            (work.effects_degraded, work.targets_created),
            (0, 1),
            "{what}"
        );
    }
}

// ---------------------------------------------------------------- hành động của từng nhánh (N1–N4) khi `R` đang giữ

/// Bộ vẽ 4 mẫu giữa hai khung, đang giữ `R` cỡ `SIZE`, một texture viewport rảnh và một attachment rảnh cỡ `SMALL`.
struct LoadedPool {
    x4: OffscreenRenderer,
    text: TextSystem,
    scene: u64,
    view: u64,
    /// Byte mọi ô rảnh.
    idle: u64,
}

impl LoadedPool {
    /// Số hình của khung được xét.
    const RECTS: usize = 7;

    fn new() -> Option<Self> {
        let mut x4 = renderer(MSAA_SAMPLES, false)?;
        let mut text = text_system();
        image(draw(&mut x4, &rects(1), SMALL, &mut text).0, "attachment");
        x4.set_retained_target(true);
        // Khung 1 mẫu: để lại `R` và texture viewport, không để lại attachment.
        x4.gpu.set_samples(1);
        let list = viewport((40, 30));
        image(draw(&mut x4, &list, SIZE, &mut text).0, "R và viewport");
        x4.gpu.set_samples(MSAA_SAMPLES);
        let (scene, view) = (u64::from(SIZE.0) * u64::from(SIZE.1) * 4, 40 * 30 * 4);
        let idle = attachment_bytes(SMALL) + view;
        assert_eq!(
            x4.gpu.pool_bytes(),
            (scene, idle, scene + idle),
            "pool của ca"
        );
        Some(Self {
            x4,
            text,
            scene,
            view,
            idle,
        })
    }

    /// Vẽ một khung `RECTS` hình cỡ `SIZE`, trần = phần giữ ngoài pool + đích + instance + một attachment cỡ `SIZE` + `pool`.
    /// Trả số mẫu đã vẽ, số lần hạ, và byte pool sau khung `(R, tạm)`.
    fn frame(&mut self, pool: u64, short: u64) -> (Vec<u32>, u64, (u64, u64)) {
        let need = Self::RECTS as u64 * QUAD + attachment_bytes(SIZE) + pool - short;
        let max = fixed_bytes(&self.x4) + target_bytes(SIZE) + need;
        self.x4.set_budget(ResourceBudget::new(max, u64::MAX));
        admit_log::start();
        let list = rects(Self::RECTS);
        let (result, work) = draw(&mut self.x4, &list, SIZE, &mut self.text);
        assert_eq!(admit_log::take().over, 0, "vượt trần giữa khung");
        image(result, "khung được xét");
        let (scene, transient, _) = self.x4.gpu.pool_bytes();
        let samples = self.x4.gpu.drawn_samples.clone();
        (samples, degraded(&self.x4, &work).0, (scene, transient))
    }
}

/// N4 (không vừa kể cả khi thả hết): GIỮ `R` và texture viewport rảnh, chỉ thả attachment rảnh. Dùng phép nhận chỗ chung
/// (`Admit::admit`) ở đây sẽ thả `R` rồi vẫn từ chối, và khung sau cấp lại `R`.
#[test]
fn a_refused_attachment_keeps_the_scene_target_and_other_idle_slots() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut pool) = LoadedPool::new() else {
        return;
    };
    let got = pool.frame(0, 1);
    assert_eq!(got, (vec![1], 1, (pool.scene, pool.view)));
    assert!(pool.x4.gpu.retained.state() != SceneTargetState::Absent);
    let created = pool.x4.gpu.retained.counters().created;
    assert_eq!(created, 1, "R không bị thả rồi cấp lại trong khung");
}

/// N1 không thả gì; N2 (vừa khi thả ô rảnh) giữ `R`; N3 (chỉ vừa khi thả cả `R`) thả ô rảnh và `R`.
#[test]
fn an_attachment_releases_idle_slots_then_the_scene_only_when_that_is_enough() {
    let _watchdog = crate::gpu::test_watchdog();
    let new = attachment_bytes(SIZE);
    for (name, short) in [("N1", 0), ("N2", 1)] {
        let Some(mut pool) = LoadedPool::new() else {
            return;
        };
        let got = pool.frame(pool.scene + pool.idle, short);
        let kept = if short == 0 { pool.idle } else { 0 };
        assert_eq!(got, (vec![4], 0, (pool.scene, kept + new)), "{name}");
    }
    let Some(mut pool) = LoadedPool::new() else {
        return;
    };
    let got = pool.frame(pool.scene, 1);
    assert_eq!(got, (vec![4], 0, (0, new)), "N3 thả ô rảnh và R");
    assert!(pool.x4.gpu.retained.state() == SceneTargetState::Absent);
}
