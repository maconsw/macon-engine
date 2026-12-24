//! Cửa sổ của `path_ab.rs` vào bộ sinh ngẫu nhiên b7, mà các mục của nó chỉ thấy được trong `path_tests::random`.
//! `prepare_ab.sh` chép tệp này vào cây đo thành `src/offscreen/path_tests/random/ab_scenes.rs`; không có trong repo.

use super::*;

/// Đích của một lần vẽ tám ca.
pub(in crate::offscreen) const RANDOM_SIZE: Size = CANVAS;

/// Ca `first..first + 8` (dưới 500) của scale `scale_index`, như test b7 vẽ, và số lớp sai mà bộ vẽ phải bỏ.
pub(in crate::offscreen) fn random_batch(scale_index: usize, first: usize) -> (DisplayList, u64) {
    let last = (first + PER_RENDER).min(CASES_PER_SCALE);
    let cases: Vec<Case> = (first..last).map(|i| generate(scale_index, i)).collect();
    let invalid = cases.iter().map(Case::invalid_layers).sum();
    (batch_list(&cases), invalid)
}

/// Chỉ số ca đầu của mỗi lần vẽ.
pub(in crate::offscreen) fn random_batches() -> impl Iterator<Item = usize> {
    (0..CASES_PER_SCALE).step_by(PER_RENDER)
}

/// Một ca S-Q10: chỉ số, mọi path theo thứ tự vẽ (đã lặp theo `copies`), chuỗi clip ngoài → trong.
pub(in crate::offscreen) type GradientCase = (usize, Vec<PathPrimitive>, Vec<Rect>);

/// `count` ca đầu theo `index` tăng dần ở scale 1x có ít nhất một lớp tô gradient (đặc tả S-Q10, 8.2 của kế hoạch).
pub(in crate::offscreen) fn gradient_cases(count: usize) -> Vec<GradientCase> {
    (0..)
        .map(|index| generate(0, index))
        .filter(|c| c.layers.iter().any(|l| l.paint.is_some()))
        .take(count)
        .map(|c| {
            let paths = c.layers.iter();
            let paths = paths.flat_map(|l| std::iter::repeat_n(l.primitive(), l.copies));
            (c.index, paths.collect(), c.clips.clone())
        })
        .collect()
}
