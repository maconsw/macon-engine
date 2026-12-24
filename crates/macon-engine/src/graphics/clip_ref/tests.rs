//! Test của tham chiếu CPU clip bo góc: ca tính tay (T01) và golden `clip_*.png`.

use super::*;
use crate::graphics::golden_cpu::{self, SCALES};

fn near(got: f64, want: f64) {
    assert!((got - want).abs() < 1e-5, "được {got}, cần {want}");
}

#[test]
fn clip_ref_matches_hand_cases() {
    // V1: cạnh trái ở 10,3. Tâm 9,5 cách mép 0,8 px ra ngoài; tâm 10,5 sâu 0,2 px.
    let edge = Clip::Rounded([10.3, 0.0, 20.0, 20.0], 0.0);
    near(cover(&[edge], 1.0, 9, 10), 0.0);
    near(cover(&[edge], 1.0, 10, 10), 0.7);
    near(cover(&[edge], 1.0, 11, 10), 1.0);

    // V1 ở góc: tâm cung (10, 10), pixel (2, 3) cách tâm √(7,5² + 6,5²) = 9,924717, bán kính 10.
    let round = Clip::Rounded([0.0, 0.0, 20.0, 20.0], 10.0);
    near(cover(&[round], 1.0, 2, 3), 0.575_283);
    near(cover(&[round], 1.0, 0, 0), 0.0);
    near(cover(&[round], 1.0, 10, 10), 1.0);
    // Bán kính kẹp vào nửa cạnh ngắn; âm và NaN thành 0.
    let shape = |radius| ShapePx::from_dp([0.0, 0.0, 20.0, 8.0], radius, 1.5);
    assert_eq!(shape(99.0).r, 6.0);
    assert_eq!((shape(-1.0).r, shape(f32::NAN).r), (0.0, 0.0));

    // V4: hai clip trùng nhau bằng một clip, ở MỌI pixel; clip chặt hơn quyết định.
    for scale in [1.0, 1.25, 1.5, 2.0] {
        for y in -2..45 {
            for x in -2..45 {
                let one = cover(&[round], scale, x, y);
                assert_eq!(cover(&[round, round], scale, x, y), one, "({x}, {y})");
            }
        }
    }
    let other = Clip::Rounded([2.4, 0.0, 20.0, 20.0], 0.0);
    near(cover(&[other], 1.0, 2, 3), 0.6);
    near(cover(&[round, other], 1.0, 2, 3), 0.575_283);
    near(cover(&[other, round], 1.0, 2, 3), 0.575_283);

    // V5: hộp ngoài. `10 + 1,0000001192092896` không được tròn thành 11.
    let boxed = |rect, scale| ShapePx::from_dp(rect, 0.0, scale).outer_box();
    let above_one = f32::from_bits(1.0_f32.to_bits() + 1);
    assert_eq!(boxed([10.0, 10.0, above_one, 1.0], 1.0), [10, 10, 12, 11]);
    assert_eq!(boxed([10.3, -0.5, 20.0, 1.0], 1.0), [10, -1, 31, 1]);
    // Ví dụ của V5: cạnh phải đúng bằng 2923; với `f64`, mặt nạ ngoài hộp là 0.
    let wide = ShapePx::from_dp([-5_268.19, 0.0, 8_191.19, 10.0], 0.0, 1.0);
    assert_eq!(wide.outer_box()[2], 2923);
    assert_eq!(wide.mask(center(2923, 5)), 0.0);

    // Clip chữ nhật: gốc làm tròn, cỡ `ceil`, cạnh cứng; giao với clip bo góc vẫn là scissor.
    let hard = Clip::Rect([10.6, 0.0, 4.2, 20.0]);
    let row: Vec<f64> = (8..17).map(|x| cover(&[hard], 1.0, x, 5)).collect();
    assert_eq!(row, [0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0]);
    near(cover(&[edge, hard], 1.0, 10, 10), 0.0);
    near(cover(&[edge, hard], 1.0, 11, 10), 1.0);

    // Ghép từng lệnh (2.2): mép phủ 0,5, trắng trên đỏ trên nền đen ⇒ 0,5 trắng, 0,25 đỏ, 0,25 nền.
    let half = [Clip::Rounded([0.5, 0.0, 20.0, 20.0], 0.0)];
    let layer = |color| Draw {
        rect: [-5.0, -5.0, 40.0, 40.0],
        radius: 0.0,
        color,
        clips: half.to_vec(),
    };
    let stacked = [layer([255, 0, 0]), layer(WHITE)];
    let got = pixel([0, 0, 0], &stacked, 1.0, 0, 5);
    for (channel, want) in [0.75, 0.5, 0.5, 1.0].into_iter().enumerate() {
        near(got[channel], want);
    }
}

#[test]
fn clip_cpu_goldens_match_stored_images() {
    for (scale, name) in SCALES {
        let (w, h, rgba) = render_golden(scale);
        golden_cpu::check(&format!("clip_{name}.png"), w, h, &rgba, 0);
    }
}

/// Kiểm vài pixel theo số tính tay, để golden không "khoá" một kết quả sai.
#[test]
fn clip_golden_spot_checks_do_not_depend_on_the_stored_files() {
    let (w, h, rgba) = render_golden(1.0);
    assert_eq!((w, h), (216, 112));
    let px = |x: u32, y: u32| {
        let i = ((y * w + x) * 4) as usize;
        [rgba[i], rgba[i + 1], rgba[i + 2]]
    };
    // Góc ngoài cùng của mỗi ô bo góc là nền; giữa ô là nội dung.
    for (x, y) in [(8, 8), (80, 8), (152, 8), (8, 64), (52, 64), (80, 64)] {
        assert_eq!(px(x, y), PAGE, "({x}, {y})");
    }
    assert_eq!(px(36, 12), [37, 99, 235]);
    assert_eq!(px(100, 12), [191, 219, 254]);
    assert_eq!(px(180, 20), [250, 204, 21]);
    assert_eq!(px(180, 40), [91, 33, 182]);
    assert_eq!((px(14, 76), px(26, 76)), ([13, 148, 136], [219, 39, 119]));
    // Hàng cam bị clip chữ nhật cắt cứng ở x = 86 và 116.
    assert_eq!((px(85, 20), px(86, 20)), (WHITE, [234, 88, 12]));
    assert_eq!((px(115, 20), px(116, 20)), ([234, 88, 12], WHITE));
    assert_eq!((px(108, 70), px(108, 84), px(108, 97)), (WHITE, RED, WHITE));
    assert_eq!(px(146, 58), DARK);
    // Ca xấu: pixel (83, 67) cách tâm cung √(8,5² · 2) = 12,020815, bán kính 12, phủ 0,479185. Màu là
    // 0,479 trắng + 0,250 đỏ + 0,271 nền, nên hồng thay vì gần trắng: lục và lam tụt, đỏ gần như giữ.
    let [r, g, b] = px(83, 67);
    assert!(r > 238 && g < 225 && b < 225, "({r}, {g}, {b})");
}

/// `25 · 1,2` là 30 pixel dù tích `f32` là 30,000002: mô hình dùng cùng quy tắc làm tròn cỡ với engine (issue #240).
#[test]
fn rect_clip_ignores_f32_error_above_an_integer() {
    let (pixels, _) = Clip::Rect([0.0, 0.0, 25.0, 10.0]).at_scale(1.2);
    assert_eq!(pixels, [0, 0, 30, 12]);
}
