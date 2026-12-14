//! Test của gộp vùng: bảng ví dụ cố định, mô hình tham chiếu ngẫu nhiên độc lập (bitmap trên lưới nhỏ),
//! đột biến, khối lượng việc tất định (đếm số lần tính khoá) và bench (`merge_bench`, `#[ignore]`).

use std::time::Instant;

use super::*;
use crate::damage::model::Rng;
use crate::damage::{MUTATION, Mutation, union_area};

/// Hình thô (có thể rỗng/âm: dựng thẳng, không qua `PixelBox::new`).
const fn bx(x0: i64, y0: i64, x1: i64, y1: i64) -> PixelBox {
    PixelBox { x0, y0, x1, y1 }
}

const fn cfg(max_rects: usize, waste_pct: u32) -> MergeConfig {
    MergeConfig {
        max_rects,
        waste_pct,
    }
}

const FRAME: PixelBox = bx(0, 0, 100, 100);

/// Đặt đột biến cho luồng này tới khi bị huỷ.
struct Mutated;

impl Mutated {
    fn set(mutation: Mutation) -> Self {
        MUTATION.with(|m| m.set(mutation));
        Self
    }
}

impl Drop for Mutated {
    fn drop(&mut self) {
        MUTATION.with(|m| m.set(Mutation::None));
    }
}

/// Một dòng của bảng ví dụ: `(tên, khung, đầu vào, cấu hình, đầu ra kỳ vọng)`.
type Case = (
    &'static str,
    PixelBox,
    Vec<PixelBox>,
    MergeConfig,
    Vec<PixelBox>,
);

/// Bảng ví dụ cố định.
fn table() -> Vec<Case> {
    let d = MergeConfig::DEFAULT;
    // N_MAX hình 1x1 rời nhau (cách 2 px) trong khung 100x100.
    let dots = |n: usize| -> Vec<PixelBox> {
        (0..n as i64)
            .map(|i| {
                bx(
                    (i % 16) * 3,
                    (i / 16) * 3,
                    (i % 16) * 3 + 1,
                    (i / 16) * 3 + 1,
                )
            })
            .collect()
    };
    let many = dots(N_MAX_REGIONS);
    let mut sorted_many = many.clone();
    sorted_many.sort_unstable();
    let last = many[N_MAX_REGIONS - 1];
    vec![
        ("rỗng", FRAME, vec![], d, vec![]),
        (
            "một hình",
            FRAME,
            vec![bx(10, 10, 20, 20)],
            d,
            vec![bx(10, 10, 20, 20)],
        ),
        (
            "tràn khung: kẹp",
            FRAME,
            vec![bx(-5, -5, 10, 10), bx(90, 95, 130, 140)],
            cfg(8, 0),
            vec![bx(0, 0, 10, 10), bx(90, 95, 100, 100)],
        ),
        (
            "ngoài khung hoặc chỉ chạm biên: bỏ",
            FRAME,
            vec![bx(100, 0, 120, 10), bx(-10, -10, 0, 0), bx(0, 100, 5, 110)],
            d,
            vec![],
        ),
        (
            "rỗng/âm: bỏ",
            FRAME,
            vec![bx(10, 10, 10, 20), bx(30, 30, 20, 40), bx(5, 5, 6, 6)],
            d,
            vec![bx(5, 5, 6, 6)],
        ),
        (
            "ghép khít, ngưỡng 0 %: gộp (thừa 0)",
            FRAME,
            vec![bx(0, 0, 10, 10), bx(10, 0, 20, 10)],
            cfg(8, 0),
            vec![bx(0, 0, 20, 10)],
        ),
        (
            "chứa nhau, ngưỡng 0 %: gộp",
            FRAME,
            vec![bx(10, 10, 20, 20), bx(0, 0, 50, 50)],
            cfg(8, 0),
            vec![bx(0, 0, 50, 50)],
        ),
        (
            "trùng lặp",
            FRAME,
            vec![bx(1, 1, 5, 5); 3],
            cfg(8, 0),
            vec![bx(1, 1, 5, 5)],
        ),
        (
            "hai hình xa: giữ",
            FRAME,
            vec![bx(80, 80, 90, 90), bx(0, 0, 10, 10)],
            cfg(8, 25),
            vec![bx(0, 0, 10, 10), bx(80, 80, 90, 90)],
        ),
        (
            "hai hình xa, K = 1: hình bao",
            FRAME,
            vec![bx(80, 80, 90, 90), bx(0, 0, 10, 10)],
            cfg(1, 25),
            vec![bx(0, 0, 90, 90)],
        ),
        (
            "K = 0 như K = 1",
            FRAME,
            vec![bx(80, 80, 90, 90), bx(0, 0, 10, 10)],
            cfg(0, 0),
            vec![bx(0, 0, 90, 90)],
        ),
        // Bao 10x25 = 250, hợp 200: thừa 50 = 20 % đúng bằng ngưỡng 20 (gộp, `<=`), trên ngưỡng 19.
        (
            "ngưỡng đúng bằng tỷ lệ thừa: gộp",
            FRAME,
            vec![bx(0, 0, 10, 10), bx(0, 15, 10, 25)],
            cfg(8, 20),
            vec![bx(0, 0, 10, 25)],
        ),
        (
            "ngưỡng dưới tỷ lệ thừa: giữ",
            FRAME,
            vec![bx(0, 0, 10, 10), bx(0, 15, 10, 25)],
            cfg(8, 19),
            vec![bx(0, 0, 10, 10), bx(0, 15, 10, 25)],
        ),
        (
            "ngưỡng trên 100 % như 100 %: gộp hết",
            FRAME,
            vec![bx(0, 0, 1, 1), bx(99, 99, 100, 100)],
            cfg(8, 1_000),
            vec![FRAME],
        ),
        // Hai cặp, K = 3 (một lần gộp ở pha K): cặp nhỏ thừa 1 px (tỷ lệ 1/3 ≈ 33 %), cặp lớn thừa 60 px
        // (tỷ lệ 60/3 660 ≈ 1,6 %). Pha K chọn cặp nhỏ (thừa TUYỆT ĐỐI ít nhất) dù tỷ lệ của nó cao hơn;
        // chọn theo tỷ lệ thì gộp cặp lớn (đột biến `MergeCountByRatio`).
        (
            "pha K: cặp thừa tuyệt đối nhỏ nhất, không theo tỷ lệ",
            FRAME,
            vec![
                bx(0, 0, 60, 30),
                bx(0, 31, 60, 61),
                bx(90, 90, 91, 91),
                bx(92, 90, 93, 91),
            ],
            cfg(3, 0),
            vec![bx(0, 0, 60, 30), bx(0, 31, 60, 61), bx(90, 90, 93, 91)],
        ),
        // A-B thừa 10/210 = 4,8 %; sau đó AB-C thừa 10/320 = 3,1 %: gộp dây chuyền.
        (
            "pha ngưỡng: gộp dây chuyền",
            FRAME,
            vec![bx(0, 22, 10, 32), bx(0, 0, 10, 10), bx(0, 11, 10, 21)],
            cfg(8, 5),
            vec![bx(0, 0, 10, 32)],
        ),
        // Pha ngưỡng chọn theo TỶ LỆ: cặp lớn (thừa 60/3 660 ≈ 1,6 %) gộp ở 2 %, cặp nhỏ (thừa 1/3 ≈
        // 33 %) thì không, dù phần thừa tuyệt đối của cặp nhỏ ít hơn.
        (
            "pha ngưỡng: theo tỷ lệ, không theo số tuyệt đối",
            FRAME,
            vec![
                bx(0, 0, 60, 30),
                bx(0, 31, 60, 61),
                bx(90, 90, 91, 91),
                bx(92, 90, 93, 91),
            ],
            cfg(8, 2),
            vec![bx(0, 0, 60, 61), bx(90, 90, 91, 91), bx(92, 90, 93, 91)],
        ),
        (
            "khung lệch gốc: kẹp theo khung",
            bx(10, 10, 50, 50),
            vec![bx(0, 0, 20, 20)],
            d,
            vec![bx(10, 10, 20, 20)],
        ),
        (
            "đúng N_MAX hình: gộp thường (ngưỡng 0, K lớn: giữ cả)",
            FRAME,
            many.clone(),
            cfg(1_000, 0),
            sorted_many.clone(),
        ),
        (
            "hơn N_MAX hình: hình bao",
            FRAME,
            many.iter().copied().chain([bx(70, 70, 72, 72)]).collect(),
            cfg(1_000, 0),
            vec![bx(0, 0, 72, 72)],
        ),
        // Trần đếm hình KHÁC NHAU: bản lặp không đẩy đầu vào qua trần.
        (
            "đúng N_MAX hình khác nhau + bản lặp: như N_MAX hình",
            FRAME,
            many.iter().copied().chain([last, many[0], last]).collect(),
            cfg(1_000, 0),
            sorted_many,
        ),
    ]
}

/// Bản lặp không đổi kết quả ở sát trần: `N_MAX` hình rời khác nhau cộng một bản lặp (đếm thô `N_MAX + 1`)
/// cho đúng kết quả của `N_MAX` hình, ở mọi vị trí của bản lặp; thêm một hình KHÁC thì vượt trần.
#[test]
fn duplicates_do_not_push_the_input_over_the_cap() {
    let many: Vec<PixelBox> = (0..N_MAX_REGIONS as i64)
        .map(|i| {
            bx(
                (i % 16) * 3,
                (i / 16) * 3,
                (i % 16) * 3 + 1,
                (i / 16) * 3 + 1,
            )
        })
        .collect();
    let config = cfg(1_000, 0);
    let base = merge_regions(&many, FRAME, config);
    assert_eq!(base.len(), N_MAX_REGIONS, "đúng trần: gộp thường, giữ cả");
    for (at, &dup) in many.iter().enumerate() {
        let mut input = many.clone();
        input.insert(at, dup);
        assert_eq!(
            merge_regions(&input, FRAME, config),
            base,
            "bản lặp của hình {at}"
        );
    }
    let mut over = many.clone();
    over.push(bx(70, 70, 72, 72));
    assert_eq!(merge_regions(&over, FRAME, config), [bx(0, 0, 72, 72)]);
}

/// Pha K chọn theo phần thừa tuyệt đối: đột biến chọn theo tỷ lệ làm bảng ví dụ đỏ (ở dòng "pha K").
#[test]
fn table_catches_count_phase_by_ratio() {
    let _m = Mutated::set(Mutation::MergeCountByRatio);
    let failed: Vec<&str> = table()
        .into_iter()
        .filter(|(_, frame, input, config, expected)| {
            merge_regions(input, *frame, *config) != *expected
        })
        .map(|(name, ..)| name)
        .collect();
    assert!(
        failed.contains(&"pha K: cặp thừa tuyệt đối nhỏ nhất, không theo tỷ lệ"),
        "đột biến pha K theo tỷ lệ không làm bảng đỏ: {failed:?}"
    );
}

#[test]
fn merge_table_matches_expected_regions() {
    for (name, frame, input, config, expected) in table() {
        let out = merge_regions(&input, frame, config);
        assert_eq!(out, expected, "{name}");
        // Đảo thứ tự đầu vào: cùng kết quả.
        let mut reversed = input.clone();
        reversed.reverse();
        assert_eq!(
            merge_regions(&reversed, frame, config),
            expected,
            "{name}: đảo thứ tự"
        );
    }
}

/// Đếm số ca của mô hình ngẫu nhiên rơi vào từng nhánh (để chứng minh test không rỗng).
#[derive(Debug, Default)]
struct Coverage {
    cases: u64,
    /// Đầu vào có hình tràn khung (bị kẹp).
    clamped: u64,
    /// Đầu vào có hình rỗng/âm.
    invalid: u64,
    /// Hơn `N_MAX_REGIONS` hình: hình bao.
    capped: u64,
    /// Số hình khác nhau (sau kẹp) đúng bằng trần hoặc trần + 1.
    at_cap: u64,
    /// Bản lặp đẩy số hình hợp lệ thô qua trần, còn số hình khác nhau thì không.
    dup_over_cap: u64,
    /// Pha K đã chạy (ra đúng K hình từ nhiều hơn K nhóm).
    forced: u64,
    /// Pha K không chạy: kiểm điều kiện dừng của pha ngưỡng.
    settled: u64,
    /// Có ít nhất một lần gộp (đầu ra ít hơn số hình hợp lệ khác nhau).
    merged: u64,
}

/// Bitmap của một tập hình trên lưới `w x h` (mô hình ĐỘC LẬP: chỉ cắt theo lưới, không dùng mã gộp).
fn paint(rects: &[PixelBox], w: i64, h: i64) -> Vec<bool> {
    let mut mask = vec![false; (w * h) as usize];
    for r in rects {
        for y in r.y0.max(0)..r.y1.min(h) {
            for x in r.x0.max(0)..r.x1.min(w) {
                mask[(y * w + x) as usize] = true;
            }
        }
    }
    mask
}

fn count(mask: &[bool]) -> u64 {
    mask.iter().filter(|&&m| m).count() as u64
}

/// Toạ độ ngẫu nhiên quanh `[0, n)` (có tràn hai phía).
fn coord(rng: &mut Rng, n: i64) -> i64 {
    rng.below((n + 8) as usize) as i64 - 4
}

fn random_rect(rng: &mut Rng, w: i64, h: i64) -> PixelBox {
    let (x0, y0) = (coord(rng, w), coord(rng, h));
    if rng.chance(1, 10) {
        // Rỗng hoặc âm.
        let (dx, dy) = (rng.below(4) as i64, rng.below(4) as i64);
        return bx(x0, y0, x0 - dx, y0 + dy);
    }
    let size = if rng.chance(1, 4) { 12 } else { 5 };
    let (dw, dh) = (1 + rng.below(size) as i64, 1 + rng.below(size) as i64);
    bx(x0, y0, x0 + dw, y0 + dh)
}

/// Đầu vào sát trần: `N_MAX − 1`, `N_MAX` hoặc `N_MAX + 1` hình KHÁC NHAU nằm trong khung, cộng 1–3 bản
/// lặp của chúng và vài hình rỗng (số hình hợp lệ thô vượt số hình khác nhau).
fn near_cap_input(rng: &mut Rng, w: i64, h: i64) -> Vec<PixelBox> {
    let target = N_MAX_REGIONS - 1 + rng.below(3);
    let mut input: Vec<PixelBox> = Vec::new();
    while input.len() < target {
        let (x0, y0) = (rng.below(w as usize) as i64, rng.below(h as usize) as i64);
        let dw = 1 + rng.below((w - x0).min(5) as usize) as i64;
        let dh = 1 + rng.below((h - y0).min(5) as usize) as i64;
        let r = bx(x0, y0, x0 + dw, y0 + dh);
        if !input.contains(&r) {
            input.push(r);
        }
    }
    for _ in 0..1 + rng.below(3) {
        input.push(input[rng.below(target)]);
    }
    for _ in 0..rng.below(3) {
        input.push(random_rect(rng, w, h));
    }
    input
}

/// Mô hình tham chiếu ngẫu nhiên (hạt cố định). Mỗi ca: khung `w x h` nhỏ, đầu vào ngẫu nhiên (có hình
/// tràn khung, rỗng, âm, lặp; một phần ca sát trần, xem [`near_cap_input`]), K và ngưỡng ngẫu nhiên. Kiểm
/// bằng bitmap độc lập:
/// - số hình `<= max(K, 1)`; mỗi hình không rỗng, trong khung; đầu ra đã sắp, không lặp;
/// - BAO PHỦ: mọi pixel đầu vào (trong khung) nằm trong đầu ra; đầu vào rỗng thì đầu ra rỗng;
/// - mỗi hình đầu ra chứa ít nhất một pixel đầu vào và nằm trong hình bao của các pixel đầu vào;
/// - TẤT ĐỊNH: kết quả chỉ phụ thuộc TẬP hình sau kẹp: bằng kết quả trên các hình khác nhau sau kẹp
///   (kể cả khi bản lặp đẩy số hình thô qua trần); hoán vị đầu vào, thêm bản lặp, thêm hình
///   rỗng/âm/ngoài khung: cùng đầu ra;
/// - hơn `N_MAX_REGIONS` hình hợp lệ KHÁC NHAU: đúng một hình bao của pixel đầu vào;
/// - đầu ra ít hơn K hình (pha K không chạy): mọi cặp hình đầu ra có tỷ lệ thừa (đếm pixel) TRÊN ngưỡng;
///   ngưỡng 0 % thì hợp đầu ra đúng bằng hợp đầu vào (chỉ gộp cặp không thừa).
fn run_model(seeds: std::ops::Range<u64>) -> Result<Coverage, String> {
    const KS: [usize; 8] = [0, 1, 2, 3, 4, 8, 16, 1_000];
    const PCTS: [u32; 7] = [0, 5, 10, 25, 50, 100, 150];
    let mut cov = Coverage::default();
    for seed in seeds {
        let mut rng = Rng::new(seed.wrapping_mul(0x9E37_79B9) ^ 0xE2D2);
        let (w, h) = (6 + rng.below(20) as i64, 4 + rng.below(16) as i64);
        let frame = bx(0, 0, w, h);
        let input: Vec<PixelBox> = match rng.below(10) {
            // Sát trần, có bản lặp.
            0 => near_cap_input(&mut rng, w, h),
            // Quanh và trên trần (chừng một nửa số hình là hợp lệ: rỗng/âm, ngoài khung).
            1 => {
                let n = N_MAX_REGIONS + rng.below(2 * N_MAX_REGIONS);
                (0..n).map(|_| random_rect(&mut rng, w, h)).collect()
            }
            2..=3 => {
                let n = 13 + rng.below(28);
                (0..n).map(|_| random_rect(&mut rng, w, h)).collect()
            }
            _ => {
                let n = rng.below(13);
                (0..n).map(|_| random_rect(&mut rng, w, h)).collect()
            }
        };
        let n = input.len();
        let config = cfg(KS[rng.below(KS.len())], PCTS[rng.below(PCTS.len())]);
        let k = config.max_rects.max(1);
        let at = || format!("hạt {seed} ({w}x{h}, {n} hình, {config:?})");
        let out = merge_regions(&input, frame, config);

        let valid: Vec<PixelBox> = input
            .iter()
            .copied()
            .filter(|r| r.x0 < r.x1 && r.y0 < r.y1 && r.x0 < w && r.x1 > 0 && r.y0 < h && r.y1 > 0)
            .collect();
        cov.cases += 1;
        if valid
            .iter()
            .any(|r| r.x0 < 0 || r.y0 < 0 || r.x1 > w || r.y1 > h)
        {
            cov.clamped += 1;
        }
        if input.iter().any(|r| r.x0 >= r.x1 || r.y0 >= r.y1) {
            cov.invalid += 1;
        }
        let input_mask = paint(&valid, w, h);
        if out.len() > k {
            return Err(format!("{}: {} hình, quá K = {k}", at(), out.len()));
        }
        if out.windows(2).any(|p| p[0] >= p[1]) {
            return Err(format!("{}: đầu ra chưa sắp hoặc lặp {out:?}", at()));
        }
        for r in &out {
            if r.x0 >= r.x1 || r.y0 >= r.y1 || r.x0 < 0 || r.y0 < 0 || r.x1 > w || r.y1 > h {
                return Err(format!("{}: hình {r:?} rỗng hoặc ra ngoài khung", at()));
            }
        }
        let out_mask = paint(&out, w, h);
        if let Some(i) = (0..input_mask.len()).find(|&i| input_mask[i] && !out_mask[i]) {
            return Err(format!(
                "{}: pixel ({}, {}) của đầu vào nằm ngoài đầu ra {out:?}",
                at(),
                i as i64 % w,
                i as i64 / w
            ));
        }
        // Hình bao của pixel đầu vào (độc lập: từ bitmap).
        let pixels: Vec<(i64, i64)> = (0..input_mask.len() as i64)
            .filter(|&i| input_mask[i as usize])
            .map(|i| (i % w, i / w))
            .collect();
        let bounds = pixels.iter().fold(None, |b: Option<PixelBox>, &(x, y)| {
            let p = bx(x, y, x + 1, y + 1);
            Some(b.map_or(p, |b| b.union(p)))
        });
        let Some(bounds) = bounds else {
            if !out.is_empty() {
                return Err(format!("{}: đầu vào rỗng nhưng đầu ra {out:?}", at()));
            }
            continue;
        };
        for r in &out {
            let inside = r.x0 >= bounds.x0 && r.y0 >= bounds.y0 && r.x1 <= bounds.x1;
            if !(inside && r.y1 <= bounds.y1) {
                return Err(format!("{}: hình {r:?} ra ngoài hình bao đầu vào", at()));
            }
            if !pixels.iter().any(|&(x, y)| r.contains(x, y)) {
                return Err(format!("{}: hình {r:?} không chứa pixel đầu vào", at()));
            }
        }
        // Hoán vị + bản lặp + rác: cùng đầu ra.
        let mut shuffled = input.clone();
        for extra in 0..rng.below(4) {
            if !input.is_empty() {
                shuffled.push(input[rng.below(input.len())]);
            }
            shuffled.push(match extra % 3 {
                0 => bx(3, 3, 1, 5),
                1 => bx(w, 0, w + 5, 2),
                _ => bx(-6, -6, -1, -1),
            });
        }
        for i in (1..shuffled.len()).rev() {
            shuffled.swap(i, rng.below(i + 1));
        }
        let again = merge_regions(&shuffled, frame, config);
        if again != out {
            return Err(format!(
                "{}: hoán vị + bản lặp + rác cho {again:?}, kỳ vọng {out:?}",
                at()
            ));
        }
        // Tập hình khác nhau sau kẹp (độc lập: kẹp bằng tay).
        let mut distinct = valid
            .iter()
            .map(|r| bx(r.x0.max(0), r.y0.max(0), r.x1.min(w), r.y1.min(h)))
            .collect::<Vec<_>>();
        distinct.sort_unstable();
        distinct.dedup();
        if (N_MAX_REGIONS..=N_MAX_REGIONS + 1).contains(&distinct.len()) {
            cov.at_cap += 1;
        }
        if distinct.len() <= N_MAX_REGIONS && valid.len() > N_MAX_REGIONS {
            cov.dup_over_cap += 1;
        }
        let from_set = merge_regions(&distinct, frame, config);
        if from_set != out {
            return Err(format!(
                "{}: {} hình hợp lệ, {} hình khác nhau: đầu vào cho {out:?}, tập hình cho \
                 {from_set:?}",
                at(),
                valid.len(),
                distinct.len()
            ));
        }
        if distinct.len() > N_MAX_REGIONS {
            cov.capped += 1;
            if out != [bounds] {
                return Err(format!(
                    "{}: {} hình khác nhau (> trần) nhưng không ra hình bao {bounds:?}: {out:?}",
                    at(),
                    distinct.len()
                ));
            }
            continue;
        }
        if out.len() < distinct.len() {
            cov.merged += 1;
        }
        if out.len() == k && distinct.len() > k {
            cov.forced += 1;
        }
        if out.len() < k {
            cov.settled += 1;
            // Pha K không chạy: pha ngưỡng dừng vì không còn cặp nào đạt ngưỡng.
            let pct = u64::from(config.waste_pct.min(100));
            for (i, a) in out.iter().enumerate() {
                for b in &out[i + 1..] {
                    let bbox = a.union(*b);
                    let bbox_px = bbox.area();
                    let union_px = count(&paint(&[*a, *b], w, h));
                    let waste = bbox_px - union_px;
                    if waste * 100 <= pct * bbox_px {
                        return Err(format!(
                            "{}: cặp {a:?} {b:?} thừa {waste}/{bbox_px} đạt ngưỡng mà không gộp",
                            at()
                        ));
                    }
                }
            }
            if pct == 0 && count(&out_mask) != count(&input_mask) {
                return Err(format!(
                    "{}: ngưỡng 0 % nhưng hợp đầu ra {} px khác hợp đầu vào {} px",
                    at(),
                    count(&out_mask),
                    count(&input_mask)
                ));
            }
        }
    }
    Ok(cov)
}

#[test]
fn random_regions_match_the_bitmap_reference_model() {
    let cov = run_model(0..4_000).unwrap_or_else(|e| panic!("{e}"));
    eprintln!("mô hình gộp vùng: {cov:?}");
    assert!(
        cov.clamped > 0
            && cov.invalid > 0
            && cov.capped > 0
            && cov.at_cap > 0
            && cov.dup_over_cap > 0
            && cov.forced > 0
            && cov.settled > 0
            && cov.merged > 0,
        "{cov:?}"
    );
}

/// Mỗi đột biến của phép gộp làm mô hình ngẫu nhiên đỏ.
#[test]
fn random_regions_catch_every_merge_mutation() {
    for mutation in [
        Mutation::MergeDropsEdge,
        Mutation::MergeIgnoresK,
        Mutation::MergeKeepsInputOrder,
        Mutation::MergeNoClamp,
        Mutation::MergeKeepsInvalid,
        Mutation::MergeThresholdInverted,
        Mutation::MergeCountsDuplicates,
    ] {
        let _m = Mutated::set(mutation);
        match run_model(0..4_000) {
            Ok(cov) => panic!("đột biến {mutation:?} không làm mô hình đỏ: {cov:?}"),
            Err(e) => eprintln!("{mutation:?} -> {e}"),
        }
    }
}

/// Khối lượng việc tất định (số lần tính khoá một cặp, không theo đồng hồ): đầu vào vượt trần chỉ tốn
/// O(n) (không tính khoá nào), và ở đúng trần, trên nhiều đầu vào ngẫu nhiên, số lần tính khoá nằm dưới
/// trần cấu trúc `n² + (n − 1)(n² + 2n)` (dựng dòng ở hai pha; mỗi lần gộp: dòng mới, khoá mới của
/// mọi dòng trước, và mọi dòng tính lại).
#[test]
fn merge_work_is_bounded_by_the_input_cap() {
    let evals = |input: &[PixelBox], config: MergeConfig| {
        KEY_EVALS.with(|n| n.set(0));
        std::hint::black_box(merge_regions(input, bx(0, 0, 1920, 1080), config));
        KEY_EVALS.with(std::cell::Cell::get)
    };
    let grid: Vec<PixelBox> = (0..10_000_i64)
        .map(|i| {
            let (x, y) = ((i % 100) * 19 + 2, (i / 100) * 10 + 2);
            bx(x, y, x + 8, y + 4)
        })
        .collect();
    assert_eq!(
        evals(&grid, MergeConfig::DEFAULT),
        0,
        "vượt trần: không gộp tham lam"
    );
    let n = N_MAX_REGIONS as u64;
    let mut rng = Rng::new(7);
    let mut worst = 0;
    for _ in 0..500 {
        let input: Vec<PixelBox> = (0..N_MAX_REGIONS)
            .map(|_| {
                let (x, y) = (rng.below(1900) as i64, rng.below(1060) as i64);
                let s = if rng.chance(1, 8) { 400 } else { 20 };
                bx(
                    x,
                    y,
                    x + 1 + rng.below(s) as i64,
                    y + 1 + rng.below(s) as i64,
                )
            })
            .collect();
        for config in [cfg(1, 0), cfg(8, 25), cfg(16, 50)] {
            worst = worst.max(evals(&input, config));
        }
    }
    eprintln!(
        "gộp {n} hình: tối đa {worst} lần tính khoá (n² = {})",
        n * n
    );
    assert!(
        worst <= n * n + (n - 1) * (n * n + 2 * n),
        "{worst} lần tính khoá"
    );
}

// ---------------------------------------------------------------------------------------------------
// Bench.

/// Các hình dạng đầu vào của bench, khung 1920x1080.
fn shapes() -> Vec<(&'static str, Vec<PixelBox>)> {
    let cells = |n: i64, cols: i64, sx: i64, sy: i64, x: i64, y: i64, w: i64, h: i64| {
        (0..n)
            .map(|i| {
                let (cx, cy) = (x + (i % cols) * sx, y + (i / cols) * sy);
                bx(cx, cy, cx + w, cy + h)
            })
            .collect::<Vec<_>>()
    };
    let mut clusters = cells(16, 4, 16, 16, 40, 40, 12, 12);
    clusters.extend(cells(16, 4, 16, 16, 1_800, 950, 12, 12));
    // Một hình lớn chứa 63 hình nhỏ (mọi dòng trỏ tới hình lớn ở bước đầu).
    let mut contained = cells(63, 9, 40, 40, 1_500, 100, 20, 20);
    contained.push(bx(1_490, 90, 1_880, 400));
    let mut contained_small = cells(31, 8, 40, 40, 1_500, 100, 20, 20);
    contained_small.push(bx(1_490, 90, 1_880, 400));
    vec![
        ("một vùng", vec![bx(100, 100, 300, 200)]),
        ("vài vùng gần (6)", cells(6, 3, 68, 28, 400, 300, 60, 20)),
        (
            "lưới 100x100 rải (10 000)",
            cells(10_000, 100, 19, 10, 2, 2, 8, 4),
        ),
        ("lưới 8x8 rải (64)", cells(64, 8, 240, 135, 50, 40, 10, 10)),
        ("lưới 8x4 rải (32)", cells(32, 8, 240, 270, 50, 40, 10, 10)),
        // Khử trùng tuyến tính tốn nhất: 32 hình khác nhau (vẫn ở trần) lặp lại tới gần 10 000.
        (
            "lưới 8x4 rải lặp 312 lần (9 984)",
            cells(32, 8, 240, 270, 50, 40, 10, 10).repeat(312),
        ),
        ("đường chéo (32)", cells(32, 1, 58, 32, 10, 10, 20, 20)),
        ("hai cụm xa (2x16)", clusters),
        ("hình lớn chứa 63 hình nhỏ (64)", contained),
        ("hình lớn chứa 31 hình nhỏ (32)", contained_small),
        (
            "hàng chữ terminal (48)",
            cells(48, 1, 0, 22, 0, 0, 1_920, 20),
        ),
        (
            "hàng chữ terminal (24)",
            cells(24, 1, 0, 44, 0, 0, 1_920, 20),
        ),
    ]
}

/// Phân vị (hạng gần nhất) của mẫu ns.
fn percentile(samples: &mut [f64], p: usize) -> f64 {
    samples.sort_unstable_by(f64::total_cmp);
    samples[(samples.len() - 1) * p / 100]
}

/// Thời gian CPU một lần gộp (µs): `(p50, p95)` của 201 mẫu sau 10 mẫu khởi động; mỗi mẫu là trung bình
/// của `reps` lần gọi liền nhau (lần gọi ngắn hơn độ phân giải đồng hồ).
fn time_merge(input: &[PixelBox], frame: PixelBox, config: MergeConfig, cap: usize) -> (f64, f64) {
    const RUNS: usize = 201;
    let reps = (4_096 / input.len().max(1)).max(1);
    let mut samples = Vec::with_capacity(RUNS);
    for run in 0..RUNS + 10 {
        let started = Instant::now();
        for _ in 0..reps {
            std::hint::black_box(merge_capped(
                std::hint::black_box(input),
                frame,
                config,
                cap,
            ));
        }
        let ns = started.elapsed().as_nanos() as f64 / reps as f64;
        if run >= 10 {
            samples.push(ns / 1e3);
        }
    }
    (percentile(&mut samples, 50), percentile(&mut samples, 95))
}

/// Đo (không chạy mặc định; số có nghĩa ở `--release`):
/// `cargo test --release -p macon-engine --lib merge_bench -- --ignored --nocapture`.
///
/// Bảng 1: mỗi hình dạng x K x ngưỡng: phần thừa (hợp đầu ra − hợp đầu vào) / hợp đầu vào, số hình đầu
/// ra, thời gian CPU p50/p95 (µs). Bảng 2: chi phí phép gộp tham lam theo n khi bỏ trần (để chọn trần),
/// trên đầu vào ngẫu nhiên tốn việc nhất (theo số lần tính khoá) trong 300 đầu vào mỗi n.
#[test]
#[ignore = "đo hiệu năng, chạy tay ở --release"]
fn merge_bench() {
    let frame = bx(0, 0, 1_920, 1_080);
    println!("hình dạng | n | K | ngưỡng % | thừa/hợp % | số hình | p50 µs | p95 µs");
    for (name, input) in shapes() {
        let union = union_area(&input) as f64;
        for k in [1, 2, 4, 8, 16] {
            for pct in [0, 5, 10, 25, 50] {
                let config = cfg(k, pct);
                let out = merge_regions(&input, frame, config);
                let waste = (union_area(&out) as f64 - union) / union * 100.0;
                let (p50, p95) = time_merge(&input, frame, config, N_MAX_REGIONS);
                println!(
                    "{name} | {} | {k} | {pct} | {waste:.1} | {} | {p50:.2} | {p95:.2}",
                    input.len(),
                    out.len()
                );
            }
        }
    }
    println!("trần (bỏ trần) | n | lần tính khoá | p50 µs | p95 µs");
    let mut rng = Rng::new(11);
    for n in [8, 16, 24, 32, 48, 64, 128] {
        let mut worst: (u64, Vec<PixelBox>) = (0, Vec::new());
        for _ in 0..300 {
            let input: Vec<PixelBox> = (0..n)
                .map(|_| {
                    let (x, y) = (rng.below(1_900) as i64, rng.below(1_060) as i64);
                    let s = if rng.chance(1, 8) { 400 } else { 20 };
                    bx(
                        x,
                        y,
                        x + 1 + rng.below(s) as i64,
                        y + 1 + rng.below(s) as i64,
                    )
                })
                .collect();
            KEY_EVALS.with(|c| c.set(0));
            std::hint::black_box(merge_capped(
                &input,
                frame,
                MergeConfig::DEFAULT,
                usize::MAX,
            ));
            let evals = KEY_EVALS.with(std::cell::Cell::get);
            if evals > worst.0 {
                worst = (evals, input);
            }
        }
        let (p50, p95) = time_merge(&worst.1, frame, MergeConfig::DEFAULT, usize::MAX);
        println!(
            "ngẫu nhiên tốn nhất | {n} | {} | {p50:.2} | {p95:.2}",
            worst.0
        );
        let grid = shapes().swap_remove(2).1;
        let (p50, p95) = time_merge(&grid[..n], frame, MergeConfig::DEFAULT, usize::MAX);
        KEY_EVALS.with(|c| c.set(0));
        std::hint::black_box(merge_capped(
            &grid[..n],
            frame,
            MergeConfig::DEFAULT,
            usize::MAX,
        ));
        let evals = KEY_EVALS.with(std::cell::Cell::get);
        println!("lưới rải (phần đầu) | {n} | {evals} | {p50:.2} | {p95:.2}");
    }
}
