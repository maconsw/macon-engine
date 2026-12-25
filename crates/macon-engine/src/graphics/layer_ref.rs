//! Tham chiếu CPU của lớp (`Primitive::Layer`): ghép nhóm có opacity, lồng, lùi, mặt nạ SDF của hình (WP-LAYER b1,
//! `changes/WP-LAYER.md` 3.7, 3.10, 6.1, 6.2; chỉ test, không thuộc API, không gọi mã vẽ của engine).
//!
//! # Mô hình
//! Mọi giá trị màu là RGBA **tuyến tính premultiplied** `f64` ([`Lin`]). Một target `Rgba8UnormSrgb` lưu mỗi pixel
//! dưới dạng mã 8 bit ([`Code`]): RGB là `round(255 · enc(c))` với `c` tuyến tính premultiplied, alpha là
//! `round(255 · a)` (alpha tuyến tính). Ba mô hình dùng chung một mô tả pixel (cây [`Node`]):
//! - **8 bit theo từng lần ghi** ([`interval`]): mỗi lần ghi vào một target (lá src-over, ghép một lớp con) cho ra
//!   **tập** mã có thể. Giá trị trước làm tròn nằm cách điểm hoà `.5` ít hơn `ε_q` thì GPU được phép cho cả hai mã
//!   kề; ngược lại chỉ mã làm tròn đúng ([`round_options`]). Lần ghi **cuối** vào target gốc (đầu ra) làm tròn
//!   đúng; cổng G-L2 cộng ±1 cho nó.
//! - **Khoảng** ([`Interval`]): `[lo, hi]` mỗi kênh gom mọi tổ hợp mã của các lần ghi trung gian và mọi phần tử
//!   của **tập đầu vào** (6.1: tập giá trị nội dung của lá, tập `M` của mặt nạ, tập trạng thái target thay chuỗi lá
//!   của chữ). Tập là **tích theo kênh** (hộp mã của gradient `sample ± 3`, hộp trạng thái `T_d ± 1`) thì đầu mút đủ:
//!   mỗi bước đơn điệu theo từng mã, và `[lo, hi]` là min/max chính xác. `M` thì không: một số vô hướng đẩy cả màu
//!   và alpha của bộ đệm trung gian, nên khi lớp có mặt nạ ghép vào một target lớp khác, cực trị có thể nằm giữa
//!   đoạn (b1 tìm ra, trái giả thiết của 6.1). Mô hình vì vậy xét `M` liên tục trong từng lần ghi và **bao** mã
//!   theo kênh ([`Mask`]): khi mặt nạ là một đoạn, `[lo, hi]` là khoảng bao **bảo thủ** (chứa mọi trạng thái thực),
//!   không luôn là cực trị chính xác của chúng (bao theo kênh bỏ tương quan giữa các kênh). Test
//!   `interval_endpoints_match_dense_sweep` so với quét dày: bằng nhau với hộp mã (và đoạn `M` chỉ ở lần ghi cuối);
//!   với đoạn `M` ở lần ghi trung gian chỉ kiểm khoảng **chứa** quét dày, có ca rộng hơn.
//! - **`f64` lý tưởng** ([`ideal`]): mọi phép trong `f64`, không lượng tử hoá trung gian; nền là mã đã lưu; đầu ra
//!   làm tròn **một** lần. Chỉ là số đo (ĐO-L3), không là cổng, trừ pixel golden (G-L3: lý tưởng = `lo = hi`).
//!
//! # Ghép lớp: công thức `0019:134`
//! [`compose`] là công thức duy nhất của ADR 0019 QĐ-3 bước 4 với `N` là tham số:
//! `out = (1 − o) · B + o · (C' + (1 − a_C') · (M · N + (1 − M) · B))`. Lớp V1 không có `Backdrop`, nên mô hình tự
//! đặt `N := B` ([`compose_without_backdrop`]) và `C' = M · C` (mặt nạ nhân nội dung, QĐ-3 bước 2); dạng rút gọn là
//! `(o · M · C) over B` (3.7). [`compose_split`] là dạng `S + (1 − A) · B` của ADR.
//!
//! # Lùi (3.10)
//! Lớp [`Mode::Direct`] không có target: lá của nó ghi thẳng vào target gần nhất với màu nhân hệ số `a` (tích opacity
//! các lớp `Direct` trên đường; làm phẳng là `Direct` với `o = 1`). Lớp con có target trong lớp `Direct` dựng trong bộ
//! đệm riêng với hệ số 1 và ghép với `o_con · a`: hệ số kế thừa áp **đúng một lần**.
//!
//! # Mặt nạ SDF (ADR 0019 QĐ-3 "Mặt nạ `M`")
//! [`RoundedBox::mask`]: `M(p) = clamp(d_px(p) + 0,5, 0, 1)`, `d_px` là khoảng cách có dấu (dương bên trong) từ tâm
//! pixel tới mép hộp bo góc, dạng giải tích, pixel vật lý.
//!
//! # `ε_q`
//! Mọi hàm nhận `ε_q` làm tham số. [`EPS_Q_HIST`] (0,4) là giá trị của mô hình lịch sử (A.1, A.10), dùng cho ba test
//! hồi quy `ideal_deviation_counterexample_*`. [`EPS_Q`] là giá trị hiệu chuẩn cho cổng và số đo: **chờ b0** (đo
//! `ε_q` của alpha khi ghi target `*Srgb`); tới lúc đó bằng 0,4 theo 6.1 của kế hoạch. Khi b0 có số: đặt [`EPS_Q`],
//! chạy lại thủ tục cuối 6.1.
//!
//! # Golden
//! [`render_golden`] dựng năm ảnh `layer_*` của 6.2 từ hình học của cảnh. Ảnh lưu theo hợp đồng của
//! `offscreen::Image` (sRGB 8 bit, alpha **thẳng**; [`straight`]) để so trực tiếp với ảnh GPU đọc về; giá trị G-L3
//! của kế hoạch là mã target (premultiplied), trùng ảnh ở mọi pixel đục.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

/// RGBA tuyến tính premultiplied.
pub(crate) type Lin = [f64; 4];
/// Mã 8 bit của một pixel trong target `*Srgb`: RGB là sRGB của giá trị premultiplied, alpha tuyến tính.
pub(crate) type Code = [u8; 4];

/// `ε_q` của mô hình lịch sử (kế hoạch 6.1, A.1, A.10): ba test hồi quy ghim giá trị này.
pub(crate) const EPS_Q_HIST: f64 = 0.4;
/// `ε_q` hiệu chuẩn cho cổng (G-L2, G-L3) và số đo. **Chờ b0**: chưa đo; tạm bằng [`EPS_Q_HIST`] theo kế hoạch 6.1.
pub(crate) const EPS_Q: f64 = EPS_Q_HIST;

/// `ε_M` của mặt nạ hình (kế hoạch 6.1): `|M_gpu − M_f64|` lớn nhất được phép cho cảnh nằm trong 256 px mỗi trục. Chốt bằng
/// `changes/WP-LAYER-b5/eps_mask.py` trước mọi test GPU có hình; không nới theo số đo. **Chỉ dùng khi bán kính dưới 64 px**:
/// từ 64 px, sai số mà WGSL cho phép ở `length` vượt số này. Cảnh lớn hơn phải chốt số riêng trước khi chạy GPU
/// (`changes/WP-LAYER.md`, nhật ký eng-split-blur).
pub(crate) const EPS_M: f64 = 7e-5;

/// Mã trong suốt (khởi đầu của mọi target lớp).
pub(crate) const TRANSPARENT: Code = [0, 0, 0, 0];

// ---------------------------------------------------------------- màu và làm tròn

/// sRGB → tuyến tính (IEC 61966-2-1), `f64`.
pub(crate) fn decode(v: f64) -> f64 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Tuyến tính → sRGB, kẹp vào `[0, 1]`, `f64`.
pub(crate) fn encode(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    if x <= 0.003_130_8 {
        12.92 * x
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    }
}

/// Màu đục từ mã sRGB 8 bit.
pub(crate) fn opaque(rgb: [u8; 3]) -> Lin {
    [
        decode(f64::from(rgb[0]) / 255.0),
        decode(f64::from(rgb[1]) / 255.0),
        decode(f64::from(rgb[2]) / 255.0),
        1.0,
    ]
}

/// Giá trị tuyến tính premultiplied mà mã `c` của target biểu diễn.
pub(crate) fn load(c: Code) -> Lin {
    [
        decode(f64::from(c[0]) / 255.0),
        decode(f64::from(c[1]) / 255.0),
        decode(f64::from(c[2]) / 255.0),
        f64::from(c[3]) / 255.0,
    ]
}

/// `s over d` (premultiplied).
pub(crate) fn over(s: Lin, d: Lin) -> Lin {
    [0, 1, 2, 3].map(|i| s[i] + (1.0 - s[3]) * d[i])
}

/// `k · p` (cả bốn kênh).
pub(crate) fn scale(p: Lin, k: f64) -> Lin {
    p.map(|c| k * c)
}

/// Giá trị trước làm tròn của bốn mã: `255 · enc(c)` cho RGB, `255 · a` (kẹp) cho alpha.
fn pre_codes(v: Lin) -> [f64; 4] {
    [
        255.0 * encode(v[0]),
        255.0 * encode(v[1]),
        255.0 * encode(v[2]),
        255.0 * v[3].clamp(0.0, 1.0),
    ]
}

/// Làm tròn đúng `floor(v + 0,5)`.
pub(crate) fn round_exact(v: f64) -> u8 {
    (v + 0.5).floor().clamp(0.0, 255.0) as u8
}

/// Mã mà GPU được phép lưu cho giá trị trước làm tròn `v`: hai mã kề `(⌊v⌋, ⌊v⌋ + 1)` khi phần lẻ cách `0,5` ít
/// hơn `eps`, ngược lại một mã làm tròn đúng (trả hai lần). `eps ∈ [0, 0,5]`; `eps = 0,5` là giới hạn: mọi `v` không
/// nguyên cho `(⌊v⌋, ⌊v⌋ + 1)`, tức hai mã kẹp `v` (test khoảng của `blur_ref` dùng điều này).
pub(crate) fn round_options(v: f64, eps: f64) -> (u8, u8) {
    let floor = v.floor();
    if (v - floor - 0.5).abs() < eps {
        let lo = floor.clamp(0.0, 255.0) as u8;
        (lo, lo.saturating_add(1))
    } else {
        let r = round_exact(v);
        (r, r)
    }
}

/// Mã làm tròn đúng của `v`.
pub(crate) fn store_exact(v: Lin) -> Code {
    pre_codes(v).map(round_exact)
}

/// Mã target (premultiplied) → mã của `offscreen::Image` (alpha thẳng): giải mã, chia alpha trong tuyến tính, kẹp
/// 1, mã hoá. `α = 0` ⇒ RGB 0; `α = 255` giữ nguyên.
pub(crate) fn straight(c: Code) -> [u8; 4] {
    let channel = |v: u8| match c[3] {
        0 => 0,
        255 => v,
        a => round_exact(
            255.0 * encode((decode(f64::from(v) / 255.0) / (f64::from(a) / 255.0)).min(1.0)),
        ),
    };
    [channel(c[0]), channel(c[1]), channel(c[2]), c[3]]
}

// ---------------------------------------------------------------- công thức 0019:134

/// Công thức ghép duy nhất của ADR 0019 QĐ-3 bước 4 (dạng nội suy), mọi đại lượng tuyến tính premultiplied:
/// `out = (1 − o) · B + o · (C' + (1 − a_C') · (M · N + (1 − M) · B))`.
pub(crate) fn compose(b: Lin, n: Lin, m: f64, o: f64, c: Lin) -> Lin {
    [0, 1, 2, 3]
        .map(|i| (1.0 - o) * b[i] + o * (c[i] + (1.0 - c[3]) * (m * n[i] + (1.0 - m) * b[i])))
}

/// Dạng `S + (1 − A) · B` của ADR: `S = o · (C' + (1 − a_C') · M · N)`, `A = o · (a_C' + (1 − a_C') · M)`.
pub(crate) fn compose_split(b: Lin, n: Lin, m: f64, o: f64, c: Lin) -> Lin {
    let a = o * (c[3] + (1.0 - c[3]) * m);
    [0, 1, 2, 3].map(|i| o * (c[i] + (1.0 - c[3]) * m * n[i]) + (1.0 - a) * b[i])
}

/// Lớp không `Backdrop` (V1): mô hình tự đặt `N := B`, không nhận `N` từ ngoài.
pub(crate) fn compose_without_backdrop(b: Lin, m: f64, o: f64, c: Lin) -> Lin {
    compose(b, b, m, o, c)
}

/// Ghép nội dung target `content` của lớp lên `b` với mặt nạ `m` và hệ số `factor` (`o`, hoặc `o · a` trong lớp lùi):
/// `C' = M · C`, rồi [`compose_without_backdrop`].
fn compose_layer(b: Lin, content: Lin, m: f64, factor: f64) -> Lin {
    compose_without_backdrop(b, m, factor, scale(content, m))
}

// ---------------------------------------------------------------- mô tả pixel

/// Tập giá trị của một lá (premultiplied, đã nhân độ phủ): `nominal` cho mô hình lý tưởng, `candidates` cho khoảng.
#[derive(Clone, Debug)]
pub(crate) struct Input {
    pub(crate) nominal: Lin,
    pub(crate) candidates: Vec<Lin>,
}

impl Input {
    /// Một giá trị (rect, viền, bóng, path màu mã nguyên: độ phủ tính `f64`).
    pub(crate) fn exact(v: Lin) -> Self {
        Self {
            nominal: v,
            candidates: vec![v],
        }
    }

    /// Màu đục có mã sRGB mỗi kênh trong `[lo, hi]` (gradient: `sample ± 3`), danh nghĩa `nominal`; ứng viên là tám
    /// đỉnh của hộp mã.
    pub(crate) fn opaque_box(nominal: [u8; 3], lo: [u8; 3], hi: [u8; 3]) -> Self {
        let mut candidates = Vec::with_capacity(8);
        for r in [lo[0], hi[0]] {
            for g in [lo[1], hi[1]] {
                for b in [lo[2], hi[2]] {
                    candidates.push(opaque([r, g, b]));
                }
            }
        }
        Self {
            nominal: opaque(nominal),
            candidates,
        }
    }
}

/// Tập giá trị của mặt nạ `M` tại pixel: hợp các đoạn đóng `ranges` (`M ± ε_M` là một đoạn; một giá trị là đoạn suy
/// biến); `nominal` cho lý tưởng. Mỗi đoạn được xét **liên tục** trong lần ghi (xem [`interval`]), không chỉ ở hai
/// đầu mút.
#[derive(Clone, Debug)]
pub(crate) struct Mask {
    pub(crate) nominal: f64,
    pub(crate) ranges: Vec<(f64, f64)>,
}

impl Mask {
    /// Mặt nạ một giá trị (không hình: 1).
    pub(crate) fn exact(m: f64) -> Self {
        Self {
            nominal: m,
            ranges: vec![(m, m)],
        }
    }

    /// `M ∈ [m − eps, m + eps] ∩ [0, 1]`.
    pub(crate) fn band(m: f64, eps: f64) -> Self {
        Self {
            nominal: m,
            ranges: vec![((m - eps).max(0.0), (m + eps).min(1.0))],
        }
    }
}

/// Cách một lớp ghép vào cha.
#[derive(Clone, Debug)]
pub(crate) enum Mode {
    /// Có target (D-L L7, L9): nội dung dựng trong bộ đệm trong suốt riêng, ghép một lần với `o · M`.
    Target(Mask),
    /// Không target: làm phẳng (L4, `o = 1`) hoặc lùi (L5, L8, L10): lá ghi thẳng vào target gần nhất, màu nhân hệ số.
    Direct,
}

/// Một lớp tại pixel đang xét.
#[derive(Clone, Debug)]
pub(crate) struct Layer {
    pub(crate) opacity: f64,
    pub(crate) mode: Mode,
    pub(crate) content: Vec<Node>,
}

/// Một phần tử phủ pixel đang xét, theo thứ tự vẽ.
#[derive(Clone, Debug)]
pub(crate) enum Node {
    /// Lá src-over (lá có độ phủ 0 không đưa vào: GPU không ghi).
    Leaf(Input),
    /// Trạng thái target **thay** chuỗi lá trước nó (oracle chữ `T_d ± 1`, `T_f`, 6.4): `nominal` cho lý tưởng.
    State {
        nominal: Code,
        candidates: Vec<Code>,
    },
    /// Lớp.
    Layer(Layer),
}

impl Node {
    /// Lá một giá trị.
    pub(crate) fn leaf(v: Lin) -> Self {
        Node::Leaf(Input::exact(v))
    }

    /// Lớp có target với mặt nạ một giá trị `m`.
    pub(crate) fn target(opacity: f64, m: f64, content: Vec<Node>) -> Self {
        Self::masked(opacity, Mask::exact(m), content)
    }

    /// Lớp có target với mặt nạ `mask`.
    pub(crate) fn masked(opacity: f64, mask: Mask, content: Vec<Node>) -> Self {
        Node::Layer(Layer {
            opacity,
            mode: Mode::Target(mask),
            content,
        })
    }

    /// Lớp không target (làm phẳng hoặc lùi).
    pub(crate) fn direct(opacity: f64, content: Vec<Node>) -> Self {
        Node::Layer(Layer {
            opacity,
            mode: Mode::Direct,
            content,
        })
    }

    /// Trạng thái target trong hộp mã `[lo, hi]`, danh nghĩa `nominal`; ứng viên là 16 đỉnh của hộp.
    pub(crate) fn state_box(nominal: Code, lo: Code, hi: Code) -> Self {
        let mut candidates = Vec::with_capacity(16);
        for r in [lo[0], hi[0]] {
            for g in [lo[1], hi[1]] {
                for b in [lo[2], hi[2]] {
                    for a in [lo[3], hi[3]] {
                        candidates.push([r, g, b, a]);
                    }
                }
            }
        }
        Node::State {
            nominal,
            candidates,
        }
    }
}

// ---------------------------------------------------------------- mô hình 8 bit theo lần ghi, khoảng

/// Khoảng đầu ra mỗi kênh, mã target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Interval {
    pub(crate) lo: Code,
    pub(crate) hi: Code,
}

impl Interval {
    /// Bề rộng lớn nhất trên bốn kênh (mã).
    pub(crate) fn width(&self) -> u8 {
        (0..4).map(|i| self.hi[i] - self.lo[i]).max().unwrap_or(0)
    }

    /// Khoảng cách (mã) từ `c` tới khoảng, lớn nhất trên các kênh `channels`; 0 khi nằm trong.
    pub(crate) fn distance(&self, c: Code, channels: std::ops::Range<usize>) -> u8 {
        channels
            .map(|i| {
                self.lo[i]
                    .saturating_sub(c[i])
                    .max(c[i].saturating_sub(self.hi[i]))
            })
            .max()
            .unwrap_or(0)
    }

    /// `self` chứa `inner` ở mọi kênh.
    pub(crate) fn contains(&self, inner: &Interval) -> bool {
        (0..4).all(|i| self.lo[i] <= inner.lo[i] && inner.hi[i] <= self.hi[i])
    }

    /// Bao của hai khoảng.
    fn hull(self, other: Interval) -> Interval {
        Interval {
            lo: [0, 1, 2, 3].map(|i| self.lo[i].min(other.lo[i])),
            hi: [0, 1, 2, 3].map(|i| self.hi[i].max(other.hi[i])),
        }
    }

    fn point(c: Code) -> Interval {
        Interval { lo: c, hi: c }
    }
}

/// Nguồn của một lần ghi vào bộ đệm.
#[derive(Clone, Copy, Debug)]
enum Src {
    /// Lá src-over, đã nhân hệ số.
    Over(Lin),
    /// Ghép nội dung target của lớp con với `M` chạy liên tục trên đoạn `mask`.
    Layer {
        content: Lin,
        mask: (f64, f64),
        factor: f64,
    },
}

/// Kết quả của lần ghi ở hai đầu của tham số liên tục (`M`); hai phần tử bằng nhau khi không có tham số. Mỗi kênh
/// của kết quả tuyến tính theo `M` (`C' = M · C`, [`compose`] tuyến tính theo `C'` và `M`), nên min/max mỗi kênh
/// trên đoạn nằm ở hai đầu.
fn apply(src: Src, dst: Lin) -> [Lin; 2] {
    match src {
        Src::Over(p) => [over(p, dst); 2],
        Src::Layer {
            content,
            mask: (lo, hi),
            factor,
        } => [lo, hi].map(|m| compose_layer(dst, content, m, factor)),
    }
}

/// Một lần ghi vào bộ đệm: tập nguồn, hoặc thay trạng thái bằng tập mã.
enum Op {
    Write(Vec<Src>),
    Replace(Vec<Code>),
}

/// Trải `nodes` thành chuỗi lần ghi vào **một** bộ đệm, hệ số kế thừa `a`. Lớp có target được dựng trọn (tập trạng
/// thái của bộ đệm riêng) rồi thành một lần ghi ghép.
fn ops(nodes: &[Node], a: f64, eps: f64, out: &mut Vec<Op>) {
    for node in nodes {
        match node {
            Node::Leaf(input) => out.push(Op::Write(
                input
                    .candidates
                    .iter()
                    .map(|&p| Src::Over(scale(p, a)))
                    .collect(),
            )),
            Node::State { candidates, .. } => out.push(Op::Replace(candidates.clone())),
            Node::Layer(layer) => match &layer.mode {
                Mode::Direct => ops(&layer.content, a * layer.opacity, eps, out),
                Mode::Target(mask) => {
                    let mut child = Vec::new();
                    ops(&layer.content, 1.0, eps, &mut child);
                    let mut states = BTreeSet::from([TRANSPARENT]);
                    for op in &child {
                        states = step(&states, op, eps);
                    }
                    let mut sources = Vec::with_capacity(states.len() * mask.ranges.len());
                    for &c in &states {
                        for &range in &mask.ranges {
                            sources.push(Src::Layer {
                                content: load(c),
                                mask: range,
                                factor: layer.opacity * a,
                            });
                        }
                    }
                    out.push(Op::Write(sources));
                }
            },
        }
    }
}

/// Một lần ghi trung gian: mọi tổ hợp mã cho phép, mỗi kênh độc lập. Với tham số liên tục (`M` trên một đoạn), mỗi
/// kênh lấy mọi mã giữa mã thấp nhất ở đầu này và mã cao nhất ở đầu kia (bao theo kênh): giá trị trước làm tròn đơn
/// điệu theo `M`, nên đúng mọi `M` của đoạn cho mã trong bao. Chỉ lấy tổ hợp mã ở hai đầu là **không** đủ: `M` đẩy
/// cả màu và alpha của bộ đệm trung gian, hai kênh này tác động ngược chiều ở lần ghép sau, và bậc làm tròn của
/// chúng lệch nhau, nên cực trị của đầu ra có thể ở giữa đoạn (test `interval_endpoints_match_dense_sweep` tìm ra).
fn step(states: &BTreeSet<Code>, op: &Op, eps: f64) -> BTreeSet<Code> {
    match op {
        Op::Replace(codes) => codes.iter().copied().collect(),
        Op::Write(sources) => {
            let mut next = BTreeSet::new();
            for &t in states {
                let dst = load(t);
                for &src in sources {
                    let [e0, e1] = apply(src, dst).map(pre_codes);
                    let r: [(u8, u8); 4] = [0, 1, 2, 3].map(|i| {
                        let (a, b) = (round_options(e0[i], eps), round_options(e1[i], eps));
                        (a.0.min(b.0), a.1.max(b.1))
                    });
                    for c0 in r[0].0..=r[0].1 {
                        for c1 in r[1].0..=r[1].1 {
                            for c2 in r[2].0..=r[2].1 {
                                for c3 in r[3].0..=r[3].1 {
                                    next.insert([c0, c1, c2, c3]);
                                }
                            }
                        }
                    }
                }
            }
            next
        }
    }
}

/// Khoảng đầu ra của pixel: target gốc khởi đầu bằng mã nền `bg`; mọi lần ghi vào gốc trừ lần cuối là trung gian
/// (tập mã theo `eps`), lần cuối làm tròn đúng.
pub(crate) fn interval(bg: Code, nodes: &[Node], eps: f64) -> Interval {
    let mut list = Vec::new();
    ops(nodes, 1.0, eps, &mut list);
    let Some((last, rest)) = list.split_last() else {
        return Interval::point(bg);
    };
    let mut states = BTreeSet::from([bg]);
    for op in rest {
        states = step(&states, op, eps);
    }
    let mut out: Option<Interval> = None;
    let mut add =
        |c: Code| out = Some(out.map_or(Interval::point(c), |i| i.hull(Interval::point(c))));
    match last {
        Op::Replace(codes) => codes.iter().for_each(|&c| add(c)),
        Op::Write(sources) => {
            for &t in &states {
                for &src in sources {
                    for v in apply(src, load(t)) {
                        add(store_exact(v));
                    }
                }
            }
        }
    }
    out.expect("lần ghi cuối có ít nhất một ứng viên")
}

// ---------------------------------------------------------------- mô hình f64 lý tưởng

fn ideal_buffer(nodes: &[Node], a: f64, start: Lin) -> Lin {
    let mut t = start;
    for node in nodes {
        t = match node {
            Node::Leaf(input) => over(scale(input.nominal, a), t),
            Node::State { nominal, .. } => load(*nominal),
            Node::Layer(layer) => match &layer.mode {
                Mode::Direct => ideal_buffer(&layer.content, a * layer.opacity, t),
                Mode::Target(mask) => {
                    let c = ideal_buffer(&layer.content, 1.0, [0.0; 4]);
                    compose_layer(t, c, mask.nominal, layer.opacity * a)
                }
            },
        };
    }
    t
}

/// Đầu ra lý tưởng: không lượng tử hoá trung gian, nền là mã đã lưu, làm tròn một lần.
pub(crate) fn ideal(bg: Code, nodes: &[Node]) -> Code {
    store_exact(ideal_buffer(nodes, 1.0, load(bg)))
}

// ---------------------------------------------------------------- mặt nạ SDF

/// Hộp bo góc, pixel vật lý.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RoundedBox {
    pub(crate) x0: f64,
    pub(crate) y0: f64,
    pub(crate) x1: f64,
    pub(crate) y1: f64,
    pub(crate) radius: f64,
}

impl RoundedBox {
    /// Hộp từ toạ độ dp nhân `scale`. Toạ độ không hữu hạn hoặc rộng/cao `<= 0` ⇒ `None`; bán kính NaN ⇒ 0, kẹp
    /// `[0, min(w, h) / 2]` (3.3).
    pub(crate) fn from_dp(rect: [f64; 4], radius: f64, scale: f64) -> Option<Self> {
        let [x0, y0, x1, y1] = rect.map(|v| v * scale);
        if ![x0, y0, x1, y1].iter().all(|v| v.is_finite()) || x1 <= x0 || y1 <= y0 {
            return None;
        }
        let r = if radius.is_nan() { 0.0 } else { radius * scale };
        Some(Self {
            x0,
            y0,
            x1,
            y1,
            radius: r.clamp(0.0, (x1 - x0).min(y1 - y0) / 2.0),
        })
    }

    /// Khoảng cách có dấu (px, dương bên trong) từ `p` tới mép: `−SDF` của hộp bo góc, dạng giải tích.
    pub(crate) fn inside_distance(&self, p: [f64; 2]) -> f64 {
        let cx = 0.5 * (self.x0 + self.x1);
        let cy = 0.5 * (self.y0 + self.y1);
        let qx = (p[0] - cx).abs() - 0.5 * (self.x1 - self.x0) + self.radius;
        let qy = (p[1] - cy).abs() - 0.5 * (self.y1 - self.y0) + self.radius;
        let outside = qx.max(0.0).hypot(qy.max(0.0));
        let inside = qx.max(qy).min(0.0);
        -(outside + inside - self.radius)
    }

    /// Mặt nạ `M(p) = clamp(d_px(p) + 0,5, 0, 1)` tại `p` (tâm pixel). Cùng công thức với `shape_mask`, nên cùng sai với hình
    /// có cạnh dưới 1 px (issue #263): so GPU với mô hình này không thấy lỗi đó.
    pub(crate) fn mask(&self, p: [f64; 2]) -> f64 {
        (self.inside_distance(p) + 0.5).clamp(0.0, 1.0)
    }

    /// Mặt nạ tại `p` khi khoảng cách sai tối đa `eps`: ngoài dải mép vẫn đúng một giá trị (0 hoặc 1).
    pub(crate) fn mask_within(&self, p: [f64; 2], eps: f64) -> Mask {
        let m = self.inside_distance(p) + 0.5;
        Mask {
            nominal: m.clamp(0.0, 1.0),
            ranges: vec![((m - eps).clamp(0.0, 1.0), (m + eps).clamp(0.0, 1.0))],
        }
    }
}

// ---------------------------------------------------------------- cảnh golden (6.2)

/// Đỏ của golden (mã sRGB).
pub(crate) const RED: [u8; 3] = [220, 40, 40];
/// Xanh dương của golden.
pub(crate) const BLUE: [u8; 3] = [30, 60, 200];
/// Xanh lá của golden hình.
pub(crate) const GREEN: [u8; 3] = [40, 160, 60];
/// Nền trắng.
pub(crate) const WHITE: Code = [255, 255, 255, 255];
/// Nền đen.
pub(crate) const BLACK: Code = [0, 0, 0, 255];

/// Nền "tối 0,1" của golden opacity: tuyến tính 0,1 lưu 8 bit.
pub(crate) fn dark() -> Code {
    store_exact([0.1, 0.1, 0.1, 1.0])
}

/// Ba cảnh golden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scene {
    /// Ba ô 64 × 64 dp (trắng, tối 0,1, trong suốt), mỗi ô một lớp `o = 0,5` với rect đỏ và xanh chồng nhau.
    Opacity,
    /// Nền kẻ ô 8 dp, hai lớp có hình bo góc 12 dp (`o = 1` và `0,75`), nội dung lớn hơn hình.
    Shape,
    /// Ô trái: lớp `0,75` chứa đỏ rồi lớp con `0,75` chứa xanh; ô phải: cùng nội dung, hai lớp `o = 1` (làm phẳng).
    Nested,
}

/// Năm ảnh golden CPU: cảnh, scale, tên tệp.
pub(crate) const GOLDENS: [(Scene, f64, &str); 5] = [
    (Scene::Opacity, 1.0, "layer_opacity_1x.png"),
    (Scene::Opacity, 1.5, "layer_opacity_1_5x.png"),
    (Scene::Shape, 1.0, "layer_shape_1x.png"),
    (Scene::Shape, 2.0, "layer_shape_2x.png"),
    (Scene::Nested, 1.0, "layer_nested_1x.png"),
];

/// Ô của golden opacity: nền theo chỉ số ô.
pub(crate) fn opacity_cell_bg(cell: usize) -> Code {
    [WHITE, dark(), TRANSPARENT][cell]
}

/// Hình học (dp) của cảnh. Rect là `[x0, y0, x1, y1]`.
impl Scene {
    /// Cỡ canvas (dp).
    pub(crate) fn size_dp(self) -> (f64, f64) {
        match self {
            Scene::Opacity => (192.0, 64.0),
            Scene::Shape | Scene::Nested => (96.0, 64.0),
        }
    }
}

/// Rect đỏ và xanh của ô opacity thứ `cell`.
pub(crate) fn opacity_rects(cell: usize) -> ([f64; 4], [f64; 4]) {
    let ox = 64.0 * cell as f64;
    (
        [ox + 8.0, 8.0, ox + 40.0, 48.0],
        [ox + 24.0, 16.0, ox + 56.0, 56.0],
    )
}

/// Hai lớp của golden hình: (hộp hình, bán kính, opacity, rect nội dung).
pub(crate) const SHAPE_LAYERS: [([f64; 4], f64, f64, [f64; 4]); 2] = [
    ([4.0, 8.0, 44.0, 56.0], 12.0, 1.0, [0.0, 0.0, 48.0, 64.0]),
    ([52.0, 8.0, 92.0, 56.0], 12.0, 0.75, [48.0, 0.0, 96.0, 64.0]),
];

/// Rect đỏ và xanh của golden lồng, ô trái (ô phải dời +48 dp).
pub(crate) const NESTED_RECTS: ([f64; 4], [f64; 4]) =
    ([4.0, 8.0, 28.0, 40.0], [16.0, 24.0, 44.0, 56.0]);

/// Opacity của lớp ngoài và lớp con ở ô trái của golden lồng.
pub(crate) const NESTED_OPACITY: f64 = 0.75;

fn shift(r: [f64; 4], dx: f64) -> [f64; 4] {
    [r[0] + dx, r[1], r[2] + dx, r[3]]
}

fn union(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

/// Diện tích phần pixel `(px, py)` nằm trong `rect` (dp nhân `scale`): độ phủ `f64`.
fn coverage(rect: [f64; 4], scale: f64, px: u32, py: u32) -> f64 {
    let [x0, y0, x1, y1] = rect.map(|v| v * scale);
    let (fx, fy) = (f64::from(px), f64::from(py));
    let w = (x1.min(fx + 1.0) - x0.max(fx)).max(0.0);
    let h = (y1.min(fy + 1.0) - y0.max(fy)).max(0.0);
    w * h
}

/// Lá màu `color` của `rect` tại pixel (`dpi` là scale), nếu độ phủ khác 0.
fn rect_leaf(color: [u8; 3], rect: [f64; 4], dpi: f64, px: u32, py: u32) -> Option<Node> {
    let cov = coverage(rect, dpi, px, py);
    (cov > 0.0).then(|| Node::leaf(scale(opaque(color), cov)))
}

/// Mô tả pixel `(px, py)` của cảnh ở `scale`: mã nền và cây phần tử. Biên `V` của lớp có target = hộp bao nội dung ∩
/// hộp hình (D-L, 3.4); pixel ngoài `V` không có lần ghi ghép.
pub(crate) fn pixel_nodes(scene: Scene, scale: f64, px: u32, py: u32) -> (Code, Vec<Node>) {
    let center = [(f64::from(px) + 0.5) / scale, (f64::from(py) + 0.5) / scale];
    match scene {
        Scene::Opacity => {
            let cell = ((center[0] / 64.0) as usize).min(2);
            let (red, blue) = opacity_rects(cell);
            let mut nodes = Vec::new();
            if coverage(union(red, blue), scale, px, py) > 0.0 {
                let content = [
                    rect_leaf(RED, red, scale, px, py),
                    rect_leaf(BLUE, blue, scale, px, py),
                ];
                nodes.push(Node::target(
                    0.5,
                    1.0,
                    content.into_iter().flatten().collect(),
                ));
            }
            (opacity_cell_bg(cell), nodes)
        }
        Scene::Shape => {
            let even = ((center[0] / 8.0).floor() + (center[1] / 8.0).floor()) as i64 % 2 == 0;
            let bg = if even { BLACK } else { WHITE };
            let mut nodes = Vec::new();
            for (shape, radius, opacity, content) in SHAPE_LAYERS {
                // Nội dung phủ trọn hình nên `V` = hộp hình.
                if coverage(shape, scale, px, py) > 0.0 {
                    let rbox = RoundedBox::from_dp(shape, radius, scale).expect("hình hợp lệ");
                    let center = [f64::from(px) + 0.5, f64::from(py) + 0.5];
                    let mask = rbox.mask_within(center, EPS_M);
                    let leaves = rect_leaf(GREEN, content, scale, px, py)
                        .into_iter()
                        .collect();
                    nodes.push(Node::masked(opacity, mask, leaves));
                }
            }
            (bg, nodes)
        }
        Scene::Nested => {
            let (red, blue) = NESTED_RECTS;
            if center[0] < 48.0 {
                let mut nodes = Vec::new();
                // `V` của lớp con = rect xanh; `V` của lớp ngoài = hộp bao của đỏ và `V` con.
                if coverage(union(red, blue), scale, px, py) > 0.0 {
                    let mut content: Vec<Node> =
                        rect_leaf(RED, red, scale, px, py).into_iter().collect();
                    if coverage(blue, scale, px, py) > 0.0 {
                        let leaves = rect_leaf(BLUE, blue, scale, px, py).into_iter().collect();
                        content.push(Node::target(NESTED_OPACITY, 1.0, leaves));
                    }
                    nodes.push(Node::target(NESTED_OPACITY, 1.0, content));
                }
                (WHITE, nodes)
            } else {
                let (red, blue) = (shift(red, 48.0), shift(blue, 48.0));
                let child = Node::direct(
                    1.0,
                    rect_leaf(BLUE, blue, scale, px, py).into_iter().collect(),
                );
                let mut content: Vec<Node> =
                    rect_leaf(RED, red, scale, px, py).into_iter().collect();
                content.push(child);
                (WHITE, vec![Node::direct(1.0, content)])
            }
        }
    }
}

/// Cỡ ảnh pixel của cảnh ở `scale`.
pub(crate) fn image_size(scene: Scene, scale: f64) -> (u32, u32) {
    let (w, h) = scene.size_dp();
    ((w * scale).round() as u32, (h * scale).round() as u32)
}

/// Ảnh golden của cảnh: mỗi pixel là lý tưởng [`ideal`] (bằng `lo = hi` ngoài dải mặt nạ, G-L3), đổi sang alpha
/// thẳng ([`straight`]).
pub(crate) fn render_golden(scene: Scene, scale: f64) -> (u32, u32, Vec<u8>) {
    let (w, h) = image_size(scene, scale);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for py in 0..h {
        for px in 0..w {
            let (bg, nodes) = pixel_nodes(scene, scale, px, py);
            rgba.extend_from_slice(&straight(ideal(bg, &nodes)));
        }
    }
    (w, h, rgba)
}
