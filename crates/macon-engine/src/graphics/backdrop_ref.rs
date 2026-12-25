//! Tham chiếu CPU của `Backdrop` (WP-BACKDROP 6.2; chỉ test, không thuộc API, không gọi mã nào của `gpu/`). Viết từ
//! **văn bản** kế hoạch (3.3–3.8) và ADR 0019. Phần mờ và target nội dung dùng lại `blur_ref`.
//!
//! # (a)–(c) Ảnh
//! Nền là ảnh mã 8 bit của target gốc ([`Root`]), đọc qua [`read_rule`].
//! - **(a) Lý tưởng** ([`ideal_blurred`]): Gaussian rời rạc cắt `6σ` ở độ phân giải đầy đủ.
//! - **(b) Thuật toán** ([`blurred`], [`composite`] với [`Precision::Exact`]): bảng P-K bằng `f64`, làm tròn một lần ở lần
//!   ghi cuối.
//! - **(c) Khoảng** (cùng hai hàm với [`Precision::Interval`]): mỗi lần ghi target 8 bit sinh hai cận, mỗi lần đọc texel
//!   `*Srgb` giải mã hai cận; lọc màu và công thức ghép tính bằng số học khoảng. Mặt nạ và kênh alpha lúc đọc coi là
//!   chính xác. [`Precision::Wide`]: như trên nhưng target của `Down`, `H`, `V` là `Rgba16Float` (#384, 11.4).
//!
//! Lọc màu, hạt và viền dùng `glass_ref`, công thức ghép dùng `layer_ref::compose`. [`composite`] ở chế độ khoảng lấy
//! khoảng của kính từ [`glass_interval`] (WP-GLASS gl1, nối ở gl4).
//!
//! # (d) Kế hoạch
//! [`composite_box`], [`capture`], [`read_rule`], [`level`], [`ranks`], [`plan`]. Thang H-K viết theo thủ tục
//! **liệt kê**: lập danh sách mọi tổ hợp (backdrop chạy hay lùi, số bước nội dung bỏ, nấc) theo thứ tự ưu tiên rồi lấy
//! tổ hợp đầu tiên vừa; không theo vòng lặp của 3.8.
//!
//! Tham chiếu và mã sản phẩm của bước này cùng một người viết (kế hoạch 5.2 muốn hai người), nên ca số cố định của kế
//! hoạch được ghim riêng ở test của hai phía.

use super::blur_ref::{self, Bounds, Demand, IRect, Plane, Rgba, StepPx};
use super::glass_ref::{self, Glass};
use super::layer_ref::{self, Code, Lin, RoundedBox, TRANSPARENT};

#[cfg(test)]
pub(crate) mod scenes;
#[cfg(test)]
mod tests;

// ---------------------------------------------------------------- (a)–(c): ảnh

/// Trần sai số sRGB của một adapter **đã đo** (#384), đầu vào của cổng G-K2. Mỗi adapter có một cặp riêng: gộp hai cặp
/// lấy số lớn hơn thì cổng rộng hơn sai số thật của cả hai. `gpu::srgb_probe_tests` đo và chọn cặp theo adapter đang chạy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SrgbErrors {
    /// `δ`: sai số giải mã sRGB khi đọc texel, tính theo mã.
    pub(crate) delta: f64,
    /// `ε_q`: chỗ làm tròn khi ghi target `*Srgb` **không trộn** (`Down`, `H`, `V`, `fs_backdrop`).
    /// [`layer_ref::EPS_Q`] là số của một lần ghi có trộn.
    pub(crate) eps: f64,
}

impl SrgbErrors {
    /// llvmpipe (Vulkan). Đo đủ 256 mã: `δ` từ −0,3424 tới +0,3206; `ε_q` 0,1577 (Mesa 25.2.8), 0,1587 (Mesa 26.2.4).
    pub(crate) const LLVMPIPE: Self = Self {
        delta: 0.35,
        eps: 0.16,
    };

    /// WARP (D3D12, `Microsoft Basic Render Driver`). Đo trong CI: `δ` 0,00004; `ε_q` 0,34326.
    pub(crate) const WARP: Self = Self {
        delta: 0.001,
        eps: 0.35,
    };

    /// Khoảng của cổng G-K2 trên adapter này.
    pub(crate) const fn precision(self) -> Precision {
        Precision::Interval {
            eps: self.eps,
            delta: self.delta,
        }
    }

    /// Khoảng khi mọi target mờ là `Rgba16Float` ghi lệch trong `half`; đọc nền và ghi cuối vẫn là `*Srgb` 8 bit.
    pub(crate) const fn wide(self, half: HalfErrors) -> Precision {
        Precision::Wide {
            eps: self.eps,
            delta: self.delta,
            half,
        }
    }

    /// Hai số đo `delta`, `eps` có nằm trong trần này không.
    pub(crate) fn cover(self, delta: f64, eps: f64) -> bool {
        delta <= self.delta && eps <= self.eps
    }
}

/// Trần sai số của một lần tính và ghi target `Rgba16Float`, đơn vị `2^-10` của giá trị (một ulp ở đầu mỗi quãng nhị
/// phân): giá trị `v` lưu thành số trong `[v·(1 − down·2^-10), v·(1 + up·2^-10)]`, thêm một bước `2^-24` của số dưới chuẩn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct HalfErrors {
    /// Lệch xuống nhiều nhất.
    pub(crate) down: f64,
    /// Lệch lên nhiều nhất.
    pub(crate) up: f64,
}

impl HalfErrors {
    /// llvmpipe: cắt về 0 (đo ở `gpu::srgb_probe_tests`: không lệch lên, lệch xuống dưới một ulp), cộng 0,02 mỗi phía cho
    /// tổng `f32` của shader.
    pub(crate) const LLVMPIPE: Self = Self {
        down: 1.02,
        up: 0.02,
    };

    /// WARP: cắt về 0, như llvmpipe: −0,99708 tới −0,00098 trong CI Windows (driver 10.0.26100.33648), cộng cùng chỗ cho tổng
    /// `f32`. Mới đo một bản, nhưng siết vẫn an toàn: trần hẹp chỉ làm cổng chặt hơn, và bản WARP ghi khác đi thì
    /// `half_store_errors_of_the_software_adapter` đỏ ngay trên máy đó. Khi ấy đo lại, đừng nới sẵn.
    pub(crate) const WARP: Self = Self {
        down: 1.02,
        up: 0.02,
    };

    /// Hai số đo có nằm trong trần này không.
    pub(crate) fn cover(self, down: f64, up: f64) -> bool {
        down <= self.down && up <= self.up
    }
}

/// Ngưỡng bề rộng khoảng của 6.1 (mã). Cảnh nào vượt thì khoảng cộng dồn không dùng làm cổng cho cảnh đó được.
pub(crate) const INTERVAL_LIMIT: u8 = 24;

/// Độ chính xác của một lượt tính.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Precision {
    /// Thuật toán `f64` (b): không lượng tử giữa các pass.
    Exact,
    /// Khoảng 8 bit (c).
    Interval {
        /// `ε_q` của mỗi lần ghi, `[0, 0,5]`.
        eps: f64,
        /// `δ` của mỗi lần đọc texel màu: mã `c` đọc ra một giá trị trong `[decode(c − δ), decode(c + δ)]`.
        delta: f64,
    },
    /// Khoảng khi `Down`, `H`, `V` ghi `Rgba16Float`: `eps` chỉ còn ở lần ghi cuối, `delta` chỉ còn ở lần đọc nền.
    Wide {
        /// Như [`Self::Interval`].
        eps: f64,
        /// Như [`Self::Interval`].
        delta: f64,
        /// Sai số của mỗi lần ghi target mờ.
        half: HalfErrors,
    },
}

impl Precision {
    /// `δ`; thuật toán giải mã chính xác.
    pub(crate) fn delta(self) -> f64 {
        match self {
            Self::Exact => 0.0,
            Self::Interval { delta, .. } | Self::Wide { delta, .. } => delta,
        }
    }
}

/// Gốc backdrop: nền đã vẽ xong trước lớp, trên target `T_P`.
#[derive(Clone, Debug)]
pub(crate) struct Root {
    /// `G_P`.
    pub(crate) region: IRect,
    /// `T_P`.
    pub(crate) target: IRect,
    /// Mã đã lưu, hàng trước, cỡ `T_P`. Bản chép `B̂` chép mã nên không có sai số riêng.
    pub(crate) codes: Vec<Code>,
}

impl Root {
    /// Mã tại pixel khung `q` theo [`read_rule`].
    pub(crate) fn code(&self, q: [i64; 2]) -> Code {
        read_rule(q, &self.region, &self.target).map_or(TRANSPARENT, |[x, y]| {
            self.codes[(y * self.target.width() + x) as usize]
        })
    }
}

/// Texel đã lưu, giải mã lệch `offset` mã.
pub(crate) fn load(code: Code, offset: f64) -> Lin {
    [0, 1, 2, 3].map(|c| from_code(code[c], c, offset))
}

/// Hai cận của ảnh `region` của gốc khi sai số giải mã là `delta`.
pub(crate) fn read_bounds(root: &Root, region: &IRect, delta: f64) -> Bounds {
    Bounds {
        lo: read_image(root, region, -delta),
        hi: read_image(root, region, delta),
    }
}

/// Ảnh `region` của gốc, đọc qua [`read_rule`], giải mã lệch `offset` mã.
fn read_image(root: &Root, region: &IRect, offset: f64) -> Rgba {
    let (w, h) = (region.width() as usize, region.height() as usize);
    let texels: Vec<Lin> = (region.y0..region.y1)
        .flat_map(|y| (region.x0..region.x1).map(move |x| [x, y]))
        .map(|q| load(root.code(q), offset))
        .collect();
    [0, 1, 2, 3].map(|c| Plane::new(w, h, texels.iter().map(|t| t[c]).collect()))
}

/// Chập một trục với `weights` (độ dài lẻ), ngoài target là 0.
fn conv(line: &[f64], weights: &[f64]) -> Vec<f64> {
    let half = weights.len() / 2;
    let mut out = vec![0.0; line.len()];
    for (i, o) in out.iter_mut().enumerate() {
        for (j, w) in weights.iter().enumerate() {
            if let Some(v) = (i + j).checked_sub(half).and_then(|at| line.get(at)) {
                *o += w * v;
            }
        }
    }
    out
}

/// Trung bình từng nhóm `d` texel.
fn shrink(line: &[f64], d: usize) -> Vec<f64> {
    line.chunks(d)
        .map(|c| c.iter().sum::<f64>() / d as f64)
        .collect()
}

/// Song tuyến một trục của ảnh mức `d` tại các pixel `from..to` (tính từ gốc vùng thu): `u = (p + 0,5)/d − 0,5`.
fn enlarge(line: &[f64], d: i64, from: i64, to: i64) -> Vec<f64> {
    let texel = |i: i64| {
        usize::try_from(i)
            .ok()
            .and_then(|i| line.get(i))
            .copied()
            .unwrap_or(0.0)
    };
    (from..to)
        .map(|p| {
            let u = (p as f64 + 0.5) / d as f64 - 0.5;
            let i = u.floor();
            let t = u - i;
            (1.0 - t) * texel(i as i64) + t * texel(i as i64 + 1)
        })
        .collect()
}

/// Ghi một ảnh vào target theo `precision`: thuật toán giữ nguyên, khoảng làm tròn hai phía rồi giải mã hai cận.
fn write(b: Bounds, precision: Precision) -> Bounds {
    let (eps, delta) = match precision {
        Precision::Exact => return b,
        Precision::Interval { eps, delta } => (eps, delta),
        Precision::Wide { half, .. } => {
            let ulp = 2_f64.powi(-10);
            let least = 2_f64.powi(-24);
            return Bounds {
                lo: b
                    .lo
                    .map(|p| p.map(|v| (v * (1.0 - half.down * ulp) - least).max(0.0))),
                hi: b.hi.map(|p| p.map(|v| v * (1.0 + half.up * ulp) + least)),
            };
        }
    };
    let side = |img: &Rgba, upper: bool| {
        [0, 1, 2, 3].map(|c| {
            img[c].map(|v| {
                let (lo, hi) = layer_ref::round_options(to_code(v, c), eps);
                let (code, offset) = if upper { (hi, delta) } else { (lo, -delta) };
                from_code(code, c, offset)
            })
        })
    };
    Bounds {
        lo: side(&b.lo, false),
        hi: side(&b.hi, true),
    }
}

/// Giá trị trước làm tròn của kênh `c` trong target `*Srgb`.
pub(crate) fn to_code(v: f64, c: usize) -> f64 {
    255.0
        * if c == 3 {
            v.clamp(0.0, 1.0)
        } else {
            layer_ref::encode(v)
        }
}

/// Ngược của [`to_code`] cho một mã đã lưu, giải mã lệch `offset` mã (alpha không qua sRGB nên không lệch).
fn from_code(code: u8, c: usize, offset: f64) -> f64 {
    let v = f64::from(code);
    if c == 3 {
        v / 255.0
    } else {
        layer_ref::decode(((v + offset) / 255.0).clamp(0.0, 1.0))
    }
}

/// Một pass mờ của bảng P-K.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BlurPass {
    /// Trung bình hộp `d × d`.
    Down,
    /// Nhân Gaussian theo hàng.
    H,
    /// Nhân Gaussian theo cột.
    V,
}

impl BlurPass {
    /// Các pass của bậc `d`, theo thứ tự chạy.
    pub(crate) fn of(d: u32) -> &'static [Self] {
        if d > 1 {
            &[Self::Down, Self::H, Self::V]
        } else {
            &[Self::H, Self::V]
        }
    }

    /// Đầu ra đã ghi của pass này khi đầu vào nằm trong `input`. Đầu vào đọc lại từ GPU là [`Bounds::exact`].
    pub(crate) fn run(self, input: &Bounds, sigma: f64, d: u32, precision: Precision) -> Bounds {
        let weights = blur_ref::kernel(sigma / f64::from(d), blur_ref::CUT_SIGMAS);
        let one = |p: &Plane| match self {
            Self::Down => p
                .rows(|r| shrink(r, d as usize))
                .cols(|c| shrink(c, d as usize)),
            Self::H => p.rows(|r| conv(r, &weights)),
            Self::V => p.cols(|c| conv(c, &weights)),
        };
        let all = |img: &Rgba| [0, 1, 2, 3].map(|c| one(&img[c]));
        write(
            Bounds {
                lo: all(&input.lo),
                hi: all(&input.hi),
            },
            precision,
        )
    }
}

/// Phép phóng song tuyến trong lệnh ghép: ảnh mờ `img` của vùng thu ở bậc `d` thành `N₀` trên `shape`. `d = 1`: `u = p` nên là
/// cắt hộp `Ŝ` ra khỏi `A`.
pub(crate) fn upsample(img: &Bounds, shape: &IRect, sigma: f64, d: u32) -> Bounds {
    let a = capture(shape, sigma);
    let crop = |img: &Rgba| {
        [0, 1, 2, 3].map(|c| {
            img[c]
                .rows(|r| enlarge(r, i64::from(d), shape.x0 - a.x0, shape.x1 - a.x0))
                .cols(|r| enlarge(r, i64::from(d), shape.y0 - a.y0, shape.y1 - a.y0))
        })
    };
    Bounds {
        lo: crop(&img.lo),
        hi: crop(&img.hi),
    }
}

/// Nền đã mờ `N₀` trên hộp ghép `shape` ở bậc `d` (bảng P-K): `σ < 0,25` là chính nền; `d = 1` là `H`, `V`; `d > 1` là
/// `Down`, `H`, `V` rồi song tuyến ngay trong lệnh ghép (không có lần ghi nào sau phép phóng). (b) với
/// [`Precision::Exact`], (c) với [`Precision::Interval`].
pub(crate) fn blurred(
    root: &Root,
    shape: &IRect,
    sigma: f64,
    d: u32,
    precision: Precision,
) -> Bounds {
    if sigma < blur_ref::SIGMA_IDENTITY_PX {
        return read_bounds(root, shape, precision.delta());
    }
    let area = capture(shape, sigma);
    let mut img = read_bounds(root, &area, precision.delta());
    for pass in BlurPass::of(d) {
        img = pass.run(&img, sigma, d, precision);
    }
    upsample(&img, shape, sigma, d)
}

/// Lý tưởng (a): Gaussian rời rạc cắt `6σ` ở độ phân giải đầy đủ trên mặt phẳng `read_P` vô hạn.
///
/// Đọc kẹp nghĩa là pixel ngoài `G_P` lặp lại biên, nên trọng số của chúng dồn vào pixel biên: mỗi trục chỉ còn một
/// tổng trên `G_P`, không cần dựng vùng thu.
pub(crate) fn ideal_blurred(root: &Root, shape: &IRect, sigma: f64) -> Rgba {
    if sigma < blur_ref::SIGMA_IDENTITY_PX {
        return read_image(root, shape, 0.0);
    }
    let kernel = blur_ref::kernel(sigma, blur_ref::IDEAL_CUT_SIGMAS);
    let half = (kernel.len() / 2) as i64;
    let gather = |line: &[f64], first: i64, from: i64, to: i64| -> Vec<f64> {
        let last = line.len() as i64 - 1;
        (from..to)
            .map(|p| {
                (-half..=half)
                    .zip(&kernel)
                    .map(|(j, w)| w * line[(p + j - first).clamp(0, last) as usize])
                    .sum()
            })
            .collect()
    };
    let g = &root.region;
    read_image(root, g, 0.0).map(|p| {
        p.rows(|r| gather(r, g.x0, shape.x0, shape.x1))
            .cols(|c| gather(c, g.y0, shape.y0, shape.y1))
    })
}

/// Lọc màu của tầng nền (3.6 bước 4, 5): bão hoà và độ sáng gộp một ma trận, rồi `tint`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tone {
    /// Độ bão hoà.
    pub(crate) saturation: f64,
    /// Độ sáng.
    pub(crate) brightness: f64,
    /// Màu phủ, tuyến tính premultiplied.
    pub(crate) tint: Lin,
}

impl Tone {
    /// Không đổi màu.
    pub(crate) const IDENTITY: Self = Self {
        saturation: 1.0,
        brightness: 1.0,
        tint: [0.0; 4],
    };

    pub(crate) fn glass(&self) -> Glass {
        Glass {
            saturation: self.saturation,
            brightness: self.brightness,
            tint: self.tint,
            noise: 0.0,
            highlight: 0.0,
        }
    }

    /// `N` từ `N₀`.
    pub(crate) fn apply(&self, n0: Lin) -> Lin {
        layer_ref::over(
            self.tint,
            glass_ref::apply_matrix(n0, &glass_ref::glass_matrix(&self.glass())),
        )
    }

    /// Khoảng của `N` khi mỗi kênh của `N₀` ở trong `[lo, hi]`, số học khoảng (6.1 G-K2): hệ số âm đổi đầu mút,
    /// phép chia bỏ nhân alpha lấy thương lớn nhất và nhỏ nhất.
    pub(crate) fn apply_interval(&self, lo: Lin, hi: Lin) -> (Lin, Lin) {
        let matrix = glass_ref::glass_matrix(&self.glass());
        // Alpha có thể bằng 0: thương không bị chặn; số lớn hữu hạn này đã vượt mọi ngưỡng kẹp.
        let ratio = |x: f64, a: f64| if a > 0.0 { x / a } else { 1e12 };
        let straight = [0, 1, 2].map(|c| {
            let least = if hi[3] > 0.0 { lo[c] / hi[3] } else { 0.0 };
            (least, ratio(hi[c], lo[3]))
        });
        let color = |row: usize| {
            let (mut least, mut most) = (0.0, 0.0);
            for (k, (a, b)) in matrix[5 * row..5 * row + 3].iter().zip(straight) {
                least += (k * a).min(k * b);
                most += (k * a).max(k * b);
            }
            (least.clamp(0.0, 1.0) * lo[3], most.clamp(0.0, 1.0) * hi[3])
        };
        let [r, g, b] = [0, 1, 2].map(color);
        (
            layer_ref::over(self.tint, [r.0, g.0, b.0, lo[3]]),
            layer_ref::over(self.tint, [r.1, g.1, b.1, hi[3]]),
        )
    }
}

/// Khoảng của [`glass_ref::backdrop_term`] khi mỗi kênh của `N₀` ở trong `[lo, hi]`: lọc màu, hạt rồi viền.
pub(crate) fn glass_interval(
    lo: Lin,
    hi: Lin,
    g: &Glass,
    d_px: f64,
    scale: f64,
    at: [i32; 2],
) -> (Lin, Lin) {
    let tone = Tone {
        saturation: g.saturation,
        brightness: g.brightness,
        tint: g.tint,
    };
    let (mut least, mut most) = tone.apply_interval(lo, hi);
    // Hạt tỷ lệ với alpha: hạt âm nhỏ nhất ở alpha lớn, hạt dương lớn nhất ở alpha lớn.
    let grain = g.noise * glass_ref::noise_value(at, glass_ref::GLASS_NOISE_SEED);
    let (a, b) = (least[3], most[3]);
    for c in 0..3 {
        least[c] = (least[c] + (grain * a).min(grain * b)).clamp(0.0, a);
        most[c] = (most[c] + (grain * a).max(grain * b)).clamp(0.0, b);
    }
    // Viền phủ lên `N` với trọng số không âm: đơn điệu theo từng kênh.
    let rim = |n| glass_ref::apply_rim(n, g.highlight, d_px, glass_ref::RIM_WIDTH_DP * scale);
    (rim(least), rim(most))
}

/// Phần của lớp backdrop không phụ thuộc nền.
pub(crate) struct Pane<'a> {
    /// `S` (px).
    pub(crate) shape: RoundedBox,
    /// Opacity của lớp.
    pub(crate) opacity: f64,
    /// Lọc màu, hạt và viền. Gốc neo hạt là [`glass_ref::anchor`] của `shape`.
    pub(crate) glass: Glass,
    /// Pixel vật lý mỗi dp (bề rộng viền).
    pub(crate) scale: f64,
    /// `C'` tại pixel khung, hai cận; đã nhân mặt nạ và qua bộ lọc nội dung.
    pub(crate) content: &'a dyn Fn([i64; 2]) -> (Lin, Lin),
}

/// Mã của mọi pixel trong hộp ghép `shape` sau lệnh ghép (3.6 bước 1–7), cận dưới và trên; `n0` từ [`blurred`].
pub(crate) fn composite(
    root: &Root,
    pane: &Pane<'_>,
    shape: &IRect,
    n0: &Bounds,
    precision: Precision,
) -> Vec<(Code, Code)> {
    let mut out = Vec::new();
    let anchor = glass_ref::anchor(&pane.shape);
    for y in shape.y0..shape.y1 {
        for x in shape.x0..shape.x1 {
            let (i, j) = ((x - shape.x0) as usize, (y - shape.y0) as usize);
            let center = [x as f64 + 0.5, y as f64 + 0.5];
            let m = pane.shape.mask(center);
            let d_px = pane.shape.inside_distance(center);
            let at = [x as i32 - anchor[0], y as i32 - anchor[1]];
            let code = root.code([x, y]);
            let (c_lo, c_hi) = (pane.content)([x, y]);
            let pick = |img: &Rgba| [0, 1, 2, 3].map(|c| img[c].at(i, j));
            let o = pane.opacity;
            let (lo, hi, eps) = match precision {
                Precision::Exact => {
                    let b = load(code, 0.0);
                    let n =
                        glass_ref::backdrop_term(pick(&n0.lo), &pane.glass, d_px, pane.scale, at);
                    let v = layer_ref::compose(b, n, m, o, c_lo);
                    (v, v, 0.0)
                }
                Precision::Interval { eps, delta } | Precision::Wide { eps, delta, .. } => {
                    let (n_lo, n_hi) = glass_interval(
                        pick(&n0.lo),
                        pick(&n0.hi),
                        &pane.glass,
                        d_px,
                        pane.scale,
                        at,
                    );
                    // Kênh màu giảm theo `a_C'` nên lấy alpha của cận kia; alpha tăng theo `a_C'`.
                    let ends = |b: Lin, n: Lin, c: Lin, other: f64| {
                        let [r, g, bl, _] =
                            layer_ref::compose(b, n, m, o, [c[0], c[1], c[2], other]);
                        [r, g, bl, layer_ref::compose(b, n, m, o, c)[3]]
                    };
                    (
                        ends(load(code, -delta), n_lo, c_lo, c_hi[3]),
                        ends(load(code, delta), n_hi, c_hi, c_lo[3]),
                        eps,
                    )
                }
            };
            let code = |v: Lin, upper: bool| {
                [0, 1, 2, 3].map(|c| {
                    let (a, b) = layer_ref::round_options(to_code(v[c], c), eps);
                    if upper { b } else { a }
                })
            };
            out.push((code(lo, false), code(hi, true)));
        }
    }
    out
}

// ---------------------------------------------------------------- (d): kế hoạch

/// Số backdrop được thử mỗi khung (ADR 0019 QĐ-8).
pub(crate) const MAX_BACKDROPS: usize = 8;

/// `Ŝ` (hay `G_P`): giao của hộp hình, clip tổ tiên và đích.
pub(crate) fn composite_box(shape: &IRect, clip: &IRect, dst: &IRect) -> Option<IRect> {
    shape.intersect(clip)?.intersect(dst)
}

/// `A = align8(Ŝ ⊕ r)`, lưới neo gốc khung.
pub(crate) fn capture(shape: &IRect, sigma: f64) -> IRect {
    let r = if sigma < blur_ref::SIGMA_IDENTITY_PX {
        0
    } else {
        blur_ref::reach(sigma)
    };
    let grown = IRect::new(shape.x0 - r, shape.y0 - r, shape.x1 + r, shape.y1 + r);
    blur_ref::align8(grown, [0, 0])
}

/// `read_P(q)`: texel của target gốc, hoặc `None` (trong suốt).
pub(crate) fn read_rule(q: [i64; 2], region: &IRect, target: &IRect) -> Option<[i64; 2]> {
    let nearest = |v: i64, lo: i64, hi: i64| if v < lo { lo } else { v.min(hi - 1) };
    let x = nearest(q[0], region.x0, region.x1);
    let y = nearest(q[1], region.y0, region.y1);
    let inside = x >= target.x0 && x < target.x1 && y >= target.y0 && y < target.y1;
    inside.then_some([x - target.x0, y - target.y0])
}

/// Một nấc của phần backdrop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Level {
    /// Bậc; 0 khi không mờ.
    pub(crate) divisor: u32,
    /// Cạnh dài nhất của target mờ; 0 khi không mờ.
    pub(crate) side: i64,
    /// `4·|Ŝ| + 8·|A|/d²`.
    pub(crate) bytes: u64,
    /// Số pass hiệu ứng.
    pub(crate) passes: u32,
    /// Số nấc đã hạ.
    pub(crate) degraded: u32,
}

/// Phần backdrop ở nấc `k` (bảng P-K): `B̂` 4 byte mỗi pixel, hai target mờ `Rgba16Float` 8 byte mỗi pixel.
pub(crate) fn level(shape: &IRect, sigma: f64, k: u32) -> Level {
    let copy = 4 * (shape.width() * shape.height()) as u64;
    if sigma < blur_ref::SIGMA_IDENTITY_PX {
        return Level {
            divisor: 0,
            side: 0,
            bytes: copy,
            passes: 0,
            degraded: 0,
        };
    }
    let full = blur_ref::d_sigma(sigma);
    let divisor = (full * 2_u32.pow(k)).min(8);
    let a = capture(shape, sigma);
    let d = i64::from(divisor);
    Level {
        divisor,
        side: a.width().max(a.height()) / d,
        bytes: copy + (2 * 8 * a.width() * a.height() / (d * d)) as u64,
        passes: if divisor == 1 { 2 } else { 3 },
        degraded: (divisor / full).trailing_zeros(),
    }
}

/// Lớp thứ `i` (thứ tự tiền tố) được thử hay không: đủ điều kiện và có ít hơn [`MAX_BACKDROPS`] lớp đủ điều kiện đứng
/// trước.
pub(crate) fn ranks(eligible: &[bool]) -> Vec<bool> {
    (0..eligible.len())
        .map(|i| {
            let before = eligible[..i].iter().filter(|e| **e).count();
            eligible[i] && before < MAX_BACKDROPS
        })
        .collect()
}

/// Kết cục của một lớp backdrop không bị cull.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Plan {
    /// `None`: lùi cả lớp. Bên trong: bậc backdrop (`None`: lùi đặc hoặc `Ŝ = ∅`) và bậc các bước nội dung còn chạy.
    pub(crate) running: Option<(Option<u32>, Vec<u32>)>,
    /// Byte target và uniform.
    pub(crate) demand: Demand,
    /// `effect_passes`.
    pub(crate) effect_passes: u32,
    /// `effects_degraded`.
    pub(crate) degraded: u32,
    /// `effects_skipped`.
    pub(crate) skipped: u32,
}

/// Giới hạn của device: cạnh texture lớn nhất và stride ô uniform.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Limits {
    /// `max_texture_dimension_2d`.
    pub(crate) max_dim: i64,
    /// Stride ô uniform.
    pub(crate) stride: u64,
}

/// Thang H-K bằng liệt kê. `shape` là `Ŝ`; `capture` là được thử chạy thật; `content` là `T` và `E*`.
pub(crate) fn plan(
    shape: Option<&IRect>,
    sigma: f64,
    capture: bool,
    content: Option<(&IRect, &[StepPx])>,
    limits: Limits,
    fits: impl Fn(Demand) -> bool,
) -> Plan {
    let chain = content.map_or(&[][..], |(_, chain)| chain);
    let n = chain.len();
    let backdrop = u32::from(shape.is_some());
    let whole = Plan {
        running: None,
        demand: Demand {
            gpu: 0,
            instance: 0,
        },
        effect_passes: 0,
        degraded: 0,
        skipped: 1 + backdrop + n as u32,
    };
    if content.is_some_and(|(t, _)| t.width().max(t.height()) > limits.max_dim) {
        return whole;
    }
    // (backdrop chạy, số bước nội dung bỏ, nấc) theo thứ tự ưu tiên.
    let run = (0..4).map(|k| (true, 0, k));
    let solid = (0..=n).flat_map(|dropped| (0..4).map(move |k| (false, dropped, k)));
    run.filter(|_| capture)
        .chain(solid)
        .filter_map(|(running, dropped, k)| {
            let part = match shape {
                Some(s) if running => Some(level(s, sigma, k)),
                None if running => return None,
                _ => None,
            };
            if part.is_some_and(|p| p.side > limits.max_dim) {
                return None;
            }
            let steps: Vec<(StepPx, u32)> = chain[..n - dropped]
                .iter()
                .map(|s| (*s, s.level(k)))
                .collect();
            let own = content.map_or(0, |(t, _)| {
                blur_ref::target_bytes(t.width() as u64, t.height() as u64, &steps)
            });
            let effect_passes = blur_ref::plan_passes(&steps) + part.map_or(0, |p| p.passes);
            let lowered: u32 = steps
                .iter()
                .map(|(s, d)| (d / s.full_level()).trailing_zeros())
                .sum();
            Some(Plan {
                running: Some((
                    part.map(|p| p.divisor),
                    steps.iter().map(|(_, d)| *d).collect(),
                )),
                demand: Demand {
                    gpu: own + part.map_or(0, |p| p.bytes),
                    instance: u64::from(effect_passes + 1) * limits.stride,
                },
                effect_passes,
                degraded: lowered + part.map_or(0, |p| p.degraded),
                skipped: dropped as u32 + if part.is_none() { backdrop } else { 0 },
            })
        })
        .find(|p| fits(p.demand))
        .unwrap_or(whole)
}
