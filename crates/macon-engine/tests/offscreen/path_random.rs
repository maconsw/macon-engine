//! Ngẫu nhiên ngoài miền của path qua API công khai (WP-PATH b7, `changes/WP-PATH.md` 6.4 Oracle 3, 3.15). Phần trong
//! miền (Oracle 1, 2, 4) cần lưới của cache và tham chiếu `cfg(test)` nên nằm ở test đơn vị
//! `offscreen::path_tests::random` của thư viện; ở đây chỉ có những gì người dùng engine thấy được: kết quả `render` và
//! `Diagnostics`.
//!
//! Hạt giống [`SEED`], mỗi ca một hạt riêng theo chỉ số. Mỗi ca vẽ một tam giác hợp lệ làm nền rồi thêm một path thuộc một
//! lớp, ở `Msaa::Off` và `Msaa::X4` trên adapter phần mềm. Theo 3.15:
//! - **Bỏ và đếm, khung vẫn `Ok`** (`paths_dropped` + 1, các bộ đếm khác không đổi, ảnh đúng từng byte như list không có
//!   path đó): trường `StrokeStyle` công khai gán NaN/±∞/âm/0 (độ rộng) hay NaN/∞/< 1 (miter); độ rộng × scale vượt
//!   `MAX_PIXEL_COORD` (1e7 px); `offset` không hữu hạn hay × scale vượt 1e7 px; toạ độ tới `MAX_PATH_COORD` mà scale
//!   10,5/12,5/16/20 đẩy quá 1e7 px; path có bề ngang sau scale quá độ phân giải `f32` (> 1,05e7 px, toạ độ vẫn ≤ 1e7 px).
//! - **Hết công tessellation** (tô sao `{n/((n−1)/2)}`, `n` lẻ 151–251: số cặp xa vượt 4.096): `render` trả
//!   `Err(Budget)`, `paths_dropped` + 1, `over_budget` + 1.
//! - **Lớn mà còn trong miền** (tam giác cạnh tới 9e6 px phủ cả đích): vẽ, bộ đếm không đổi, pixel giữa đích là màu tô
//!   (không kiểm cạnh: ngoài miền chính xác của 3.14).
//!
//! `PathBuilder` từ chối toạ độ quá `MAX_PATH_COORD` (lỗi lúc dựng, không tới bộ vẽ). Không đo thời gian thật.

use macon_engine::Error;
use macon_engine::display_list::{DisplayList, PathPrimitive};
use macon_engine::geometry::{Color, Point, Size};
use macon_engine::graphics::msaa::Msaa;
use macon_engine::graphics::path::{FillRule, MAX_PATH_COORD, Path, PathBuilder, StrokeStyle};
use macon_engine::offscreen::{OffscreenConfig, OffscreenRenderer};

use super::BACKGROUND;
use crate::common;

/// Hạt giống của bộ sinh (in khi đỏ).
const SEED: u64 = 0x5eed_b007_0003_0015;
/// Số ca (mỗi ca vẽ ở hai chế độ).
const CASES: usize = 160;
/// `MAX_PIXEL_COORD` của engine (1e7 px; hằng `pub(crate)`, ghi ở 3.15 và rustdoc của `PathPrimitive`).
const MAX_PIXEL_COORD: f32 = 1.0e7;
/// Đích (dp).
const CANVAS: Size = Size::new(32.0, 32.0);
const INK: Color = Color::rgb(0.2, 0.9, 0.4);
const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];
/// Scale đẩy toạ độ ≤ `MAX_PATH_COORD` quá `MAX_PIXEL_COORD` (6.4).
const OVERFLOW_SCALES: [f32; 4] = [10.5, 12.5, 16.0, 20.0];

/// PRNG tất định (xorshift64*).
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        let mut rng = Self(seed | 1);
        for _ in 0..4 {
            rng.next();
        }
        rng
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1_u64 << 24) as f32
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn sign(&mut self) -> f32 {
        if self.next() & 1 == 0 { 1.0 } else { -1.0 }
    }
}

/// Lớp của path thêm vào (3.15).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Class {
    /// Trường `StrokeStyle` gán thẳng giá trị sai.
    InvalidStroke,
    /// Độ rộng nét × scale > 1e7 px.
    WidthOverflow,
    /// `offset` không hữu hạn hay × scale > 1e7 px.
    InvalidOffset,
    /// Toạ độ ≤ `MAX_PATH_COORD` dp nhưng × scale > 1e7 px.
    CoordOverflow,
    /// Bề ngang sau scale quá độ phân giải (`tolerance` cần > trần 10 px).
    Resolution,
    /// Số cặp xa của phép tô vượt trần.
    Budget,
    /// Lớn mà còn trong miền: phải vẽ.
    HugeValid,
}

const CLASSES: [Class; 7] = [
    Class::InvalidStroke,
    Class::WidthOverflow,
    Class::InvalidOffset,
    Class::CoordOverflow,
    Class::Resolution,
    Class::Budget,
    Class::HugeValid,
];

/// Một ca: scale, path thêm vào và lớp của nó.
struct Case {
    index: usize,
    scale: f32,
    class: Class,
    extra: PathPrimitive,
    what: String,
}

fn pt(x: f32, y: f32) -> Point {
    Point::new(x, y)
}

fn polygon(points: &[[f32; 2]]) -> Path {
    let mut b = PathBuilder::new();
    b.move_to(pt(points[0][0], points[0][1]));
    for p in &points[1..] {
        b.line_to(pt(p[0], p[1]));
    }
    b.close();
    b.finish().expect("path hợp lệ")
}

/// Tam giác nền hợp lệ (không phủ tâm đích, để ca `HugeValid` đọc được màu tô).
fn base_triangle(rng: &mut Rng) -> Path {
    let x = rng.range(2.0, 10.0);
    let y = rng.range(2.0, 10.0);
    polygon(&[
        [x, y],
        [x + rng.range(3.0, 6.0), y],
        [x, y + rng.range(3.0, 6.0)],
    ])
}

fn small_stroke_path(rng: &mut Rng) -> Path {
    polygon(&[
        [rng.range(4.0, 28.0), rng.range(4.0, 28.0)],
        [rng.range(4.0, 28.0), rng.range(4.0, 28.0)],
        [rng.range(4.0, 28.0), rng.range(4.0, 28.0)],
    ])
}

fn generate(index: usize) -> Case {
    let mut rng = Rng::new(SEED ^ (index as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    let class = CLASSES[index % CLASSES.len()];
    let mut scale = SCALES[rng.below(SCALES.len())];
    let (extra, what) = match class {
        Class::InvalidStroke => {
            let mut style = StrokeStyle::new(2.0).expect("style");
            let what = match rng.below(8) {
                0 => {
                    style.width = f32::NAN;
                    "width NaN"
                }
                1 => {
                    style.width = f32::INFINITY;
                    "width +inf"
                }
                2 => {
                    style.width = f32::NEG_INFINITY;
                    "width -inf"
                }
                3 => {
                    style.width = -rng.range(0.1, 10.0);
                    "width negative"
                }
                4 => {
                    style.width = 0.0;
                    "width 0"
                }
                5 => {
                    style.miter_limit = f32::NAN;
                    "miter NaN"
                }
                6 => {
                    style.miter_limit = f32::INFINITY;
                    "miter +inf"
                }
                _ => {
                    style.miter_limit = rng.range(-5.0, 0.99);
                    "miter < 1"
                }
            };
            (
                PathPrimitive::stroke(small_stroke_path(&mut rng), style, INK),
                format!("{what}: {style:?}"),
            )
        }
        Class::WidthOverflow => {
            let mut style = StrokeStyle::new(2.0).expect("style");
            style.width = MAX_PIXEL_COORD / scale * rng.range(1.01, 3.0);
            (
                PathPrimitive::stroke(small_stroke_path(&mut rng), style, INK),
                format!("width {} dp", style.width),
            )
        }
        Class::InvalidOffset => {
            let offset = match rng.below(4) {
                0 => pt(f32::INFINITY, 0.0),
                1 => pt(0.0, f32::NAN),
                2 => pt(f32::NEG_INFINITY, f32::INFINITY),
                _ => {
                    let v = rng.sign() * MAX_PIXEL_COORD / scale * rng.range(1.01, 3.0);
                    if rng.below(2) == 0 {
                        pt(v, 0.0)
                    } else {
                        pt(0.0, v)
                    }
                }
            };
            (
                PathPrimitive::fill(small_stroke_path(&mut rng), FillRule::NonZero, INK)
                    .with_offset(offset),
                format!("offset {offset:?}"),
            )
        }
        Class::CoordOverflow => {
            scale = OVERFLOW_SCALES[rng.below(OVERFLOW_SCALES.len())];
            // Một đỉnh trong (1e7 / scale; MAX_PATH_COORD] dp: hợp lệ ở dp, tràn sau scale.
            let far = rng.range(MAX_PIXEL_COORD / scale * 1.001, MAX_PATH_COORD);
            let (sx, sy) = (rng.sign(), rng.sign());
            let p = [sx * far, sy * rng.range(0.0, far)];
            let path = polygon(&[p, [p[0] - sx * 5.0, p[1]], [p[0], p[1] - sy * 5.0]]);
            let primitive = if rng.below(2) == 0 {
                PathPrimitive::fill(path, FillRule::EvenOdd, INK)
            } else {
                PathPrimitive::stroke(path, StrokeStyle::new(1.0).expect("style"), INK)
            };
            (primitive, format!("vertex {p:?} dp"))
        }
        Class::Resolution => {
            scale = [6.0, 8.0][rng.below(2)];
            // Bề ngang 2a × scale trong [1,06e7; 1,6e7] px, mọi toạ độ ≤ a × scale ≤ 1e7 px.
            let a = (rng.range(1.06e7, 1.6e7) / (2.0 * scale)).min(MAX_PATH_COORD);
            let path = polygon(&[[-a, 0.0], [a, 0.0], [0.0, a]]);
            (
                PathPrimitive::fill(path, FillRule::NonZero, INK),
                format!("half width {a} dp"),
            )
        }
        Class::Budget => {
            let n = 151 + 2 * rng.below(51);
            let k = (n - 1) / 2;
            let r = rng.range(10.0, 15.0);
            let points: Vec<[f32; 2]> = (0..n)
                .map(|i| {
                    let a = std::f32::consts::TAU * ((i * k) % n) as f32 / n as f32;
                    [16.0 + r * a.cos(), 16.0 + r * a.sin()]
                })
                .collect();
            (
                PathPrimitive::fill(polygon(&points), FillRule::NonZero, INK),
                format!("star {{{n}/{k}}}"),
            )
        }
        Class::HugeValid => {
            scale = [1.0, 1.25, 1.5, 2.0, 6.0, 9.0][rng.below(6)];
            // Cạnh góc vuông e × scale trong [1e5; 9e6] px (e ≤ `MAX_PATH_COORD` dp, nên ở scale nhỏ tới 1e6 × scale):
            // trong miền, phủ cả đích.
            let e = (rng.range(1.0e5, 9.0e6) / scale).min(MAX_PATH_COORD);
            let path = polygon(&[[0.0, 0.0], [e, 0.0], [0.0, e]]);
            (
                PathPrimitive::fill(path, FillRule::NonZero, INK),
                format!("leg {e} dp"),
            )
        }
    };
    Case {
        index,
        scale,
        class,
        extra,
        what,
    }
}

fn renderer_at(msaa: Msaa) -> Option<OffscreenRenderer> {
    common::renderer_with(
        OffscreenConfig::new()
            .with_prefer_software(true)
            .with_msaa(msaa),
    )
}

/// `(paths_dropped, over_budget, effects_skipped, effects_degraded, paths_deferred)` cộng dồn.
fn counters(r: &OffscreenRenderer) -> [u64; 5] {
    let d = r.resource_stats().diagnostics;
    [
        d.paths_dropped,
        d.over_budget,
        d.effects_skipped,
        d.effects_degraded,
        d.paths_deferred,
    ]
}

fn delta(after: [u64; 5], before: [u64; 5]) -> [u64; 5] {
    std::array::from_fn(|i| after[i] - before[i])
}

/// Oracle 3 ngoài miền (6.4, 3.15) trên [`CASES`] ca ngẫu nhiên, ở `Off` và `X4`: mỗi lớp đúng bộ đếm, đúng kết quả
/// `render`, không panic; lớp "bỏ" cho ảnh đúng từng byte như list không có path đó.
#[test]
fn out_of_domain_paths_are_dropped_and_counted() {
    let _watchdog = common::watchdog!(300);
    // Số lượt theo `(lớp, chế độ)`: mỗi chế độ chạy đủ `CASES` ca.
    let mut seen = std::collections::BTreeMap::<(Class, &str), usize>::new();
    for (msaa, mode) in [(Msaa::Off, "Off"), (Msaa::X4, "X4")] {
        let Some(mut r) = renderer_at(msaa) else {
            return;
        };
        for index in 0..CASES {
            let case = generate(index);
            let what = format!(
                "seed 0x{SEED:x} ca {} {msaa:?} scale {} {:?} ({})",
                case.index, case.scale, case.class, case.what
            );
            let mut rng = Rng::new(SEED ^ 0xba5e ^ index as u64);
            let mut base = DisplayList::new();
            base.push_path(PathPrimitive::fill(
                base_triangle(&mut rng),
                FillRule::NonZero,
                Color::WHITE,
            ));
            let before = counters(&r);
            let without = r
                .render(&base, CANVAS, case.scale, BACKGROUND, None)
                .unwrap_or_else(|e| panic!("{what}: list nền: {e}"));
            assert_eq!(delta(counters(&r), before), [0; 5], "{what}: list nền");
            let mut list = base.clone();
            list.push_path(case.extra.clone());
            let before = counters(&r);
            let result = r.render(&list, CANVAS, case.scale, BACKGROUND, None);
            let changed = delta(counters(&r), before);
            match case.class {
                Class::Budget => {
                    assert!(
                        matches!(result, Err(Error::Budget(_))),
                        "{what}: {:?}",
                        result.map(|_| ())
                    );
                    assert_eq!(changed, [1, 1, 0, 0, 0], "{what}");
                }
                Class::HugeValid => {
                    let image = result.unwrap_or_else(|e| panic!("{what}: {e}"));
                    assert_eq!(changed, [0; 5], "{what}");
                    let (cx, cy) = (image.width / 2, image.height / 2);
                    let got = image.pixel(cx, cy);
                    // `INK` theo mã sRGB 8 bit (0,2 / 0,9 / 0,4 × 255).
                    let want = [51_u8, 230, 102];
                    assert!(
                        (0..3).all(|k| got[k].abs_diff(want[k]) <= 3),
                        "{what}: pixel giữa đích {got:?}, mong đợi màu tô ≈ {want:?}"
                    );
                }
                _ => {
                    assert_eq!(changed, [1, 0, 0, 0, 0], "{what}");
                    assert!(
                        result.is_ok(),
                        "{what}: lỗi của path không phải lỗi khung: {:?}",
                        result.as_ref().err()
                    );
                    let image = result.expect("đã kiểm ở trên");
                    assert!(
                        image.rgba == without.rgba,
                        "{what}: ảnh khác list không có path bị bỏ"
                    );
                }
            }
            *seen.entry((case.class, mode)).or_default() += 1;
        }
    }
    eprintln!(
        "MEASURED path-random-out-of-domain seed=0x{SEED:x} cases={CASES} per_class_and_mode={seen:?}"
    );
    for class in CLASSES {
        for mode in ["Off", "X4"] {
            assert!(
                seen.get(&(class, mode)).copied().unwrap_or(0) >= 20,
                "{class:?} {mode}: {seen:?}"
            );
        }
    }
}

/// `PathBuilder` từ chối toạ độ quá `MAX_PATH_COORD` (ngẫu nhiên, hạt cố định): lỗi lúc dựng, không tới bộ vẽ; ngay dưới
/// trần thì dựng được.
#[test]
fn builder_rejects_coordinates_beyond_the_limit() {
    let mut rng = Rng::new(SEED ^ 0xb11d);
    for _ in 0..200 {
        let over = MAX_PATH_COORD * rng.range(1.0001, 4.0) * rng.sign();
        let inside = MAX_PATH_COORD * rng.range(0.5, 1.0) * rng.sign();
        let mut b = PathBuilder::new();
        if rng.below(2) == 0 {
            b.move_to(pt(over, 0.0))
                .line_to(pt(1.0, 1.0))
                .line_to(pt(0.0, 1.0));
        } else {
            b.move_to(pt(0.0, 0.0))
                .line_to(pt(1.0, over))
                .line_to(pt(0.0, 1.0));
        }
        assert!(
            b.finish().is_err(),
            "seed 0x{SEED:x}: toạ độ {over} dp phải bị từ chối"
        );
        let mut b = PathBuilder::new();
        b.move_to(pt(inside, 0.0))
            .line_to(pt(1.0, inside))
            .line_to(pt(0.0, 1.0));
        assert!(
            b.finish().is_ok(),
            "seed 0x{SEED:x}: toạ độ {inside} dp hợp lệ"
        );
    }
}
