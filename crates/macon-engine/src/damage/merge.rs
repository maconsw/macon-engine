//! Gộp vùng damage (ADR 0017 QĐ-8 "Gộp vùng"; WP E-D2): biến danh sách hình chữ nhật hỏng (pixel vật
//! lý, đã là cũ ∪ mới) thành nhiều nhất K hình. Chỉ phía CPU, không đổi cách vẽ.
//!
//! # Hợp đồng ([`merge_regions`], ĐIỂM DUY NHẤT gộp vùng)
//! - **Bao phủ** (bất biến cứng): mọi pixel của mọi hình đầu vào nằm trong khung đều nằm trong ít nhất
//!   một hình đầu ra. Không bao giờ mất pixel.
//! - Số hình đầu ra `<= max(1, K)`; mỗi hình không rỗng và nằm trong khung; mỗi hình là hình bao của
//!   một nhóm hình đầu vào (nên chứa ít nhất một pixel đầu vào). Diện tích hợp đầu ra `>=` diện tích hợp
//!   đầu vào.
//! - **Kẹp**: hình đầu vào được kẹp vào khung; hình rỗng hoặc âm (`x0 >= x1` hay `y0 >= y1`, trước hay
//!   sau khi kẹp) bị bỏ.
//! - **Tất định**: kết quả chỉ phụ thuộc TẬP hình đầu vào (sau kẹp), không phụ thuộc thứ tự hay số lần
//!   lặp lại của chúng: đầu vào được khử trùng TRƯỚC mọi phép đếm (cả phép so trần [`N_MAX_REGIONS`])
//!   và sắp theo thứ tự toàn phần của [`PixelBox`] trước khi gộp, mọi phép chọn hoà khoá theo chỉ số
//!   trong dãy đã sắp. Không dùng bảng băm. Đầu ra đã sắp.
//!
//! # Thuật toán
//! Mỗi nhóm được coi là hình bao đặc của nó. "Phần thừa" của cặp `(a, b)` là
//! `diện_tích(hình_bao(a, b)) − diện_tích(a ∪ b)`: số pixel phải vẽ thêm khi thay hai hình bằng hình bao.
//! Vì `a`, `b` là hình bao của nhóm, khoảng trống đã lấp ở các bước trước được tính như pixel của nhóm:
//! ngưỡng là ngưỡng của TỪNG BƯỚC gộp, không phải trần phần thừa tổng so với pixel đầu vào.
//! 1. **Pha ngưỡng:** lặp: chọn cặp có tỷ lệ thừa `thừa / diện_tích(hình_bao)` nhỏ nhất; gộp nếu
//!    `thừa × 100 <= ngưỡng_% × diện_tích(hình_bao)`, ngược lại dừng. Dùng `<=` (không phải `<`) để ngưỡng
//!    0 % vẫn gộp cặp không thừa (hình chứa nhau, hai hình ghép khít thành một hình).
//! 2. **Pha K:** còn hơn K nhóm thì gộp cặp có phần thừa TUYỆT ĐỐI nhỏ nhất (thêm ít pixel nhất), bất
//!    kể ngưỡng, tới khi còn K.
//!
//! Hoà khoá: cặp `(i, j)` nhỏ nhất theo thứ tự từ điển (khoá, i, j). Mỗi nhóm `i` nhớ cặp tốt nhất của nó
//! với các nhóm `j > i` còn sống; sau một lần gộp chỉ dòng của nhóm mới và các dòng đang trỏ tới nhóm vừa
//! đổi/chết mới tính lại.
//!
//! # Độ phức tạp và trần
//! Dựng các dòng O(n²); mỗi lần gộp O(n) cho dòng của nhóm mới cộng O(n) cho mỗi dòng phải tính lại;
//! chọn cặp O(n). Thường O(n²); xấu nhất O(n³) (mọi dòng trỏ tới nhóm vừa gộp ở mọi bước). Vì vậy số hình
//! đầu vào KHÁC NHAU bị chặn theo cấu trúc bằng [`N_MAX_REGIONS`]: nhiều hơn thì kết quả là MỘT hình bao
//! của mọi hình đầu vào. Khử trùng (trước khi so trần) so tuyến tính với các hình khác nhau đã gom và
//! dừng gom ở hình khác nhau thứ `N_MAX + 1`: O(n × N_MAX) phép so khi đầu vào lặp nhiều, O(n + N_MAX²)
//! khi các hình đều khác nhau; một cấp phát cỡ `N_MAX`, dùng lại làm đầu ra khi vượt trần. Hình bao đó
//! là kết quả của chính phép gộp với K = 1, nên vẫn
//! giữ mọi bất biến trên; KHÔNG thêm điều kiện vẽ toàn khung mới (bảng "vẽ toàn khung khi" của QĐ-8 không
//! có điều kiện này). Hình bao lớn sẽ bị ngưỡng `T_partial` của bộ chọn đường vẽ (QĐ-9.2, E-D4) đưa về vẽ
//! toàn khung.
//!
//! Số mặc định chọn bằng bench CPU (`changes/E-D2.md`). K = 8 và trần 32 vùng ĐÃ CHỐT (chủ dự án 2026-12-20,
//! ADR 0017 QĐ-8); chỉ ngưỡng gộp 25 % còn TẠM, E-D4 chốt bằng benchmark RTX 5060 (issue #111).

use super::PixelBox;
#[cfg(test)]
use super::{Mutation, mutated};

/// Trần số hình đầu vào (hợp lệ sau kẹp, KHÁC NHAU: bản lặp không đếm) mà phép gộp tham lam xử lý;
/// nhiều hơn thì gộp thô về hình bao của mọi hình đầu vào. Chọn từ bench CPU, ĐÃ CHỐT (ADR 0017
/// QĐ-8).
pub(crate) const N_MAX_REGIONS: usize = 32;

/// Tham số gộp vùng. Số mặc định ([`MergeConfig::DEFAULT`]) chọn từ bench CPU: K đã chốt, ngưỡng còn tạm
/// (ADR 0017 QĐ-8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MergeConfig {
    /// K: số hình đầu ra tối đa; 0 được coi như 1.
    pub(crate) max_rects: usize,
    /// Ngưỡng phần thừa (phần trăm diện tích hình bao của cặp) dưới hoặc bằng nó thì hai nhóm được gộp
    /// dù chưa vượt K. Trên 100 được coi như 100 (luôn gộp).
    pub(crate) waste_pct: u32,
}

impl MergeConfig {
    /// Mặc định: K = 8 ĐÃ CHỐT; ngưỡng 25 % còn TẠM, E-D4 chốt bằng benchmark RTX 5060 (issue #111).
    pub(crate) const DEFAULT: Self = Self {
        max_rects: 8,
        waste_pct: 25,
    };
}

impl Default for MergeConfig {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Gộp `rects` (pixel vật lý) trong khung `frame` theo `config`: xem hợp đồng ở đầu module.
pub(crate) fn merge_regions(
    rects: &[PixelBox],
    frame: PixelBox,
    config: MergeConfig,
) -> Vec<PixelBox> {
    merge_capped(rects, frame, config, N_MAX_REGIONS)
}

/// [`merge_regions`] với trần đầu vào `cap` (bench đo phép gộp tham lam ở n lớn hơn trần).
pub(crate) fn merge_capped(
    rects: &[PixelBox],
    frame: PixelBox,
    config: MergeConfig,
    cap: usize,
) -> Vec<PixelBox> {
    let hooks = Hooks::read();
    // Một lượt: kẹp, hình bao của mọi hình hợp lệ, và tập hình KHÁC NHAU (khử trùng TRƯỚC khi so trần,
    // nên trần đếm tập hình, không đếm bản lặp). Thấy hình khác nhau thứ `cap + 1` thì thôi gom, chỉ còn
    // lấy hình bao. Khử trùng bằng so tuyến tính với tối đa `cap` hình đã gom (đo nhanh hơn tìm nhị phân
    // trên dãy đã sắp: `changes/E-D2.md`). min/max giao hoán nên hình bao không phụ thuộc thứ tự.
    let mut bounds = bx_empty();
    let mut any = false;
    let mut boxes: Vec<PixelBox> = Vec::with_capacity(rects.len().min(cap).max(1));
    let mut over = false;
    for &r in rects {
        let Some(r) = clamp(r, frame, hooks) else {
            continue;
        };
        any = true;
        bounds = bounds.union(r);
        if !over && (hooks.count_dups || !boxes.contains(&r)) {
            over = boxes.len() >= cap;
            if !over {
                boxes.push(r);
            }
        }
    }
    if !any {
        return Vec::new();
    }
    let mut out = if over {
        boxes.clear();
        boxes.push(bounds);
        boxes
    } else {
        if !hooks.input_order {
            boxes.sort_unstable();
            // Chỉ còn bản lặp dưới đột biến `count_dups`.
            boxes.dedup();
        }
        let mut greedy = Greedy::new(&boxes);
        greedy.run(Phase::Waste(config.waste_pct.min(100)), usize::MAX, hooks);
        if !hooks.ignore_k {
            let by_ratio = hooks.count_by_ratio;
            greedy.run(Phase::Count { by_ratio }, config.max_rects.max(1), hooks);
        }
        #[cfg(test)]
        KEY_EVALS.with(|n| n.set(n.get() + greedy.evals));
        greedy.into_rects()
    };
    out.sort_unstable();
    if hooks.drop_edge
        && let Some(first) = out.first_mut()
        && first.x1 - first.x0 > 1
    {
        first.x1 -= 1;
    }
    out
}

/// Phần tử trung hoà của `PixelBox::union` (không phải hình hợp lệ; chỉ làm giá trị đầu của phép gộp
/// hình bao).
const fn bx_empty() -> PixelBox {
    PixelBox {
        x0: i64::MAX,
        y0: i64::MAX,
        x1: i64::MIN,
        y1: i64::MIN,
    }
}

/// Đột biến test của phép gộp, đọc MỘT lần mỗi lời gọi (khỏi đọc biến luồng trong vòng lặp). Ngoài test
/// mọi cờ là `false` hằng.
#[derive(Debug, Clone, Copy, Default)]
struct Hooks {
    drop_edge: bool,
    ignore_k: bool,
    input_order: bool,
    no_clamp: bool,
    keep_invalid: bool,
    inverted: bool,
    count_dups: bool,
    count_by_ratio: bool,
}

impl Hooks {
    #[cfg(test)]
    fn read() -> Self {
        Self {
            drop_edge: mutated(Mutation::MergeDropsEdge),
            ignore_k: mutated(Mutation::MergeIgnoresK),
            input_order: mutated(Mutation::MergeKeepsInputOrder),
            no_clamp: mutated(Mutation::MergeNoClamp),
            keep_invalid: mutated(Mutation::MergeKeepsInvalid),
            inverted: mutated(Mutation::MergeThresholdInverted),
            count_dups: mutated(Mutation::MergeCountsDuplicates),
            count_by_ratio: mutated(Mutation::MergeCountByRatio),
        }
    }

    #[cfg(not(test))]
    fn read() -> Self {
        Self::default()
    }
}

/// Kẹp `r` vào `frame` (từng toạ độ; `frame` hợp lệ nên `clamp` không panic); `None` nếu rỗng hoặc âm
/// (trước hay sau khi kẹp: hình âm vẫn âm sau kẹp).
fn clamp(r: PixelBox, frame: PixelBox, hooks: Hooks) -> Option<PixelBox> {
    let r = if hooks.no_clamp {
        r
    } else {
        PixelBox {
            x0: r.x0.clamp(frame.x0, frame.x1),
            y0: r.y0.clamp(frame.y0, frame.y1),
            x1: r.x1.clamp(frame.x0, frame.x1),
            y1: r.y1.clamp(frame.y0, frame.y1),
        }
    };
    (hooks.keep_invalid || (r.x0 < r.x1 && r.y0 < r.y1)).then_some(r)
}

/// Pha của phép gộp tham lam.
#[derive(Debug, Clone, Copy)]
enum Phase {
    /// Gộp cặp có tỷ lệ thừa nhỏ nhất khi tỷ lệ đó `<=` ngưỡng (phần trăm).
    Waste(u32),
    /// Gộp cặp có phần thừa tuyệt đối nhỏ nhất khi còn hơn K nhóm. `by_ratio` chỉ bật dưới đột biến test
    /// (chọn theo tỷ lệ như pha ngưỡng); ngoài test luôn `false`.
    Count { by_ratio: bool },
}

/// Một nhóm: hình bao và diện tích của nó (tính sẵn).
#[derive(Debug, Clone, Copy)]
struct Cluster {
    r: PixelBox,
    area: u64,
}

impl Cluster {
    fn new(r: PixelBox) -> Self {
        Self { r, area: r.area() }
    }
}

/// Khoá của một cặp: phần thừa và diện tích hình bao (pixel). Toạ độ đã kẹp vào khung (cỡ `u32`), nên
/// diện tích vừa `u64`; phép tính bão hoà (chỉ ảnh hưởng lựa chọn, không ảnh hưởng bao phủ).
#[derive(Debug, Clone, Copy)]
struct Key {
    waste: u64,
    bbox: u64,
}

/// Độ dài `hi − lo` nếu dương, ngược lại 0.
fn span(lo: i64, hi: i64) -> u64 {
    u64::try_from(hi.saturating_sub(lo)).unwrap_or(0)
}

impl Key {
    fn of(a: Cluster, b: Cluster) -> Self {
        let (p, q) = (a.r, b.r);
        let bbox = span(p.x0.min(q.x0), p.x1.max(q.x1))
            .saturating_mul(span(p.y0.min(q.y0), p.y1.max(q.y1)));
        let inter = span(p.x0.max(q.x0), p.x1.min(q.x1))
            .saturating_mul(span(p.y0.max(q.y0), p.y1.min(q.y1)));
        Self {
            waste: bbox
                .saturating_add(inter)
                .saturating_sub(a.area.saturating_add(b.area)),
            bbox,
        }
    }
}

impl Phase {
    /// Thứ tự của hai khoá trong pha này (tỷ lệ so bằng nhân chéo, chính xác).
    fn cmp(self, a: Key, b: Key) -> std::cmp::Ordering {
        match self {
            Self::Waste(_) | Self::Count { by_ratio: true } => (u128::from(a.waste)
                * u128::from(b.bbox))
            .cmp(&(u128::from(b.waste) * u128::from(a.bbox))),
            Self::Count { by_ratio: false } => a.waste.cmp(&b.waste),
        }
    }

    /// Cặp tốt nhất của pha có được gộp không (`live`: số nhóm còn sống, `k`: trần K của pha).
    fn accepts(self, key: Key, live: usize, k: usize, hooks: Hooks) -> bool {
        match self {
            Self::Waste(pct) => {
                let lhs = u128::from(key.waste) * 100;
                let rhs = u128::from(pct) * u128::from(key.bbox);
                if hooks.inverted {
                    lhs >= rhs
                } else {
                    lhs <= rhs
                }
            }
            Self::Count { .. } => live > k,
        }
    }
}

/// Không có cặp (dòng không có nhóm sống nào sau nó).
const NO_PAIR: u32 = u32::MAX;

/// Phép gộp tham lam trên các nhóm (mỗi nhóm là hình bao của nó) ở các ô cố định; nhóm bị gộp vào ô có
/// chỉ số nhỏ hơn, ô kia chết.
struct Greedy {
    clusters: Vec<Cluster>,
    alive: Vec<bool>,
    live: usize,
    /// `best[i]`: cặp tốt nhất `(khoá, j)` của nhóm sống `i` với các nhóm sống `j > i` (nhỏ nhất theo
    /// (khoá, j)); `j = NO_PAIR` nếu không có.
    best: Vec<(Key, u32)>,
    /// Số lần tính khoá (chỉ test: khối lượng việc tất định).
    #[cfg(test)]
    evals: u64,
}

impl Greedy {
    fn new(boxes: &[PixelBox]) -> Self {
        let n = boxes.len();
        let none = (Key { waste: 0, bbox: 0 }, NO_PAIR);
        Self {
            clusters: boxes.iter().copied().map(Cluster::new).collect(),
            alive: vec![true; n],
            live: n,
            best: vec![none; n],
            #[cfg(test)]
            evals: 0,
        }
    }

    fn key(&mut self, i: usize, j: usize) -> Key {
        #[cfg(test)]
        {
            self.evals += 1;
        }
        Key::of(self.clusters[i], self.clusters[j])
    }

    /// Chạy một pha tới khi nó dừng; `k` chỉ dùng ở pha K.
    fn run(&mut self, phase: Phase, k: usize, hooks: Hooks) {
        if self.live <= 1 || (matches!(phase, Phase::Count { .. }) && self.live <= k) {
            return;
        }
        for i in 0..self.clusters.len() {
            self.best[i] = self.row_min(phase, i);
        }
        while self.live > 1 {
            // Cặp nhỏ nhất theo (khoá, i, j): duyệt `i` tăng, chỉ thay khi nhỏ hơn hẳn.
            let mut top: Option<(Key, usize, usize)> = None;
            for (i, &(key, j)) in self.best.iter().enumerate() {
                if j != NO_PAIR && top.is_none_or(|(t, _, _)| phase.cmp(key, t).is_lt()) {
                    top = Some((key, i, j as usize));
                }
            }
            let Some((key, i, j)) = top else {
                return;
            };
            if !phase.accepts(key, self.live, k, hooks) {
                return;
            }
            self.merge(phase, i, j);
        }
    }

    /// Cặp tốt nhất của nhóm `i` với các nhóm sống `j > i`.
    fn row_min(&mut self, phase: Phase, i: usize) -> (Key, u32) {
        let mut best = (Key { waste: 0, bbox: 0 }, NO_PAIR);
        if !self.alive[i] {
            return best;
        }
        for j in i + 1..self.clusters.len() {
            if self.alive[j] {
                let key = self.key(i, j);
                if best.1 == NO_PAIR || phase.cmp(key, best.0).is_lt() {
                    // `j` < số nhóm <= `N_MAX_REGIONS` (hoặc trần của bench), vừa `u32`.
                    best = (key, u32::try_from(j).unwrap_or(NO_PAIR - 1));
                }
            }
        }
        best
    }

    /// Gộp nhóm `j` vào nhóm `i` (`i < j`) rồi sửa các dòng bị ảnh hưởng.
    fn merge(&mut self, phase: Phase, i: usize, j: usize) {
        debug_assert!(i < j && self.alive[i] && self.alive[j]);
        self.clusters[i] = Cluster::new(self.clusters[i].r.union(self.clusters[j].r));
        self.alive[j] = false;
        self.best[j].1 = NO_PAIR;
        self.live -= 1;
        self.best[i] = self.row_min(phase, i);
        let (iu, ju) = (
            u32::try_from(i).unwrap_or(NO_PAIR - 1),
            u32::try_from(j).unwrap_or(NO_PAIR - 1),
        );
        // Dòng `r > j` không chứa `i` hay `j`. Dòng `r < i` chứa cặp `(r, i)` vừa đổi: khoá mới `c` nhỏ
        // hơn khoá đang nhớ (theo (khoá, j)) thì thay. Nếu dòng đang trỏ tới `i` hay `j` thì khoá đang nhớ
        // là cận dưới của mọi cặp còn lại của dòng (các cặp khác không đổi), nên `c` không lớn hơn nó vẫn
        // là nhỏ nhất (`i` nhỏ hơn mọi chỉ số khác cùng khoá ở sau chỉ số cũ); lớn hơn thì tính lại cả dòng.
        // Dòng `i < r < j` chỉ mất cặp `(r, j)`: đang trỏ tới `j` thì tính lại.
        for r in 0..j {
            if r == i || !self.alive[r] {
                continue;
            }
            let (old, p) = self.best[r];
            if r < i {
                let c = self.key(r, i);
                self.best[r] = if p == NO_PAIR {
                    (c, iu)
                } else if p == iu || p == ju {
                    if phase.cmp(c, old).is_le() {
                        (c, iu)
                    } else {
                        self.row_min(phase, r)
                    }
                } else {
                    match phase.cmp(c, old) {
                        std::cmp::Ordering::Less => (c, iu),
                        std::cmp::Ordering::Equal if iu < p => (c, iu),
                        _ => (old, p),
                    }
                };
            } else if p == ju {
                self.best[r] = self.row_min(phase, r);
            }
        }
    }

    fn into_rects(self) -> Vec<PixelBox> {
        self.clusters
            .into_iter()
            .zip(self.alive)
            .filter_map(|(c, alive)| alive.then_some(c.r))
            .collect()
    }
}

#[cfg(test)]
thread_local! {
    /// Số lần luồng này tính khoá một cặp (đo khối lượng việc tất định, không theo đồng hồ).
    static KEY_EVALS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
mod tests;
