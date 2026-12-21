//! Mô hình vết lấy mẫu một trục của cài đặt làm mờ (chỉ test; bản Rust của `footprint`/`extents` ở phụ lục A.1 của
//! `changes/WP-BLUR.md`), số học hữu tỉ chính xác trên số nguyên, viết từ văn bản kế hoạch, không gọi hàm nào của
//! `blur_plan`.
//!
//! Thuật toán (một trục; hai trục độc lập vì mọi phép tách được):
//! - `d = 1`: `out(p)` đọc nguồn `q ∈ [u − K, u + K]` quanh điểm lấy mẫu `u = p − s` (song tuyến khi `s` lẻ: hai
//!   texel `⌊u⌋`, `⌊u⌋ + 1`).
//! - `d > 1`: hạ hộp `d × d` neo bội `d` (khối `j` = `[d·j, d·j + d − 1]`), chập ở `1/d` với bán kính `K`, phóng song
//!   tuyến tại `u = (p + 1/2 − s)/d − 1/2` (đọc `⌊u⌋` và `⌊u⌋ + 1` khi phần lẻ khác 0).
//! - `s` là độ dịch của `DropShadow` (0 cho `Blur`), hữu tỉ `s_num / s_den`.

/// `(q_min, q_max)`: nguồn xa nhất hai phía có trọng số khác 0 lên `out(p)` (toạ độ full-res).
pub(crate) fn footprint(p: i64, d: i64, k: i64, s_num: i64, s_den: i64) -> (i64, i64) {
    assert!(d >= 1 && k >= 0 && s_den >= 1);
    // u = num / den.
    let (num, den) = if d == 1 {
        (p * s_den - s_num, s_den)
    } else {
        (2 * (p * s_den - s_num) + s_den - d * s_den, 2 * d * s_den)
    };
    let j0 = num.div_euclid(den);
    let j1 = if num.rem_euclid(den) == 0 { j0 } else { j0 + 1 };
    let (lo, hi) = (j0 - k, j1 + k);
    if d == 1 {
        (lo, hi)
    } else {
        (d * lo, d * hi + d - 1)
    }
}

/// `(trái, phải)` của vết trên mọi pha: `trái = max(q − p)` (nguồn bên phải, nên ảnh tràn sang trái), `phải =
/// max(p − q)`; vét cạn bốn chu kỳ của lưới hạ mẫu và của độ dịch.
pub(crate) fn extents(d: i64, k: i64, s_num: i64, s_den: i64) -> (i64, i64) {
    let period = d * s_den;
    let mut left = i64::MIN;
    let mut right = i64::MIN;
    for p in 0..=4 * period {
        let (q_min, q_max) = footprint(p, d, k, s_num, s_den);
        left = left.max(q_max - p);
        right = right.max(p - q_min);
    }
    (left, right)
}
