//! Sáu cảnh, bốn lọc màu và chấm nội dung của cổng G-K2 (WP-BACKDROP 6.1), dùng chung cho test của tham chiếu và test GPU.

use super::{IRect, Lin, Root, RoundedBox, Tone};
use crate::graphics::layer_ref::Code;

/// Một cảnh của cổng.
pub(crate) struct Scene {
    /// Tên; chữ đầu là chữ của cảnh ở 6.1.
    pub(crate) name: &'static str,
    /// Nền.
    pub(crate) root: Root,
    /// `Ŝ` và hình (px); bán kính 8.
    pub(crate) shape: IRect,
}

impl Scene {
    /// Hình bo góc của lớp.
    pub(crate) fn rounded(&self) -> RoundedBox {
        let s = &self.shape;
        RoundedBox {
            x0: s.x0 as f64,
            y0: s.y0 as f64,
            x1: s.x1 as f64,
            y1: s.y1 as f64,
            radius: 8.0,
        }
    }
}

/// Gốc có mã `at(x, y)` trên `target`.
pub(crate) fn root(region: IRect, target: IRect, at: impl Fn(i64, i64) -> Code) -> Root {
    let codes = (target.y0..target.y1)
        .flat_map(|y| (target.x0..target.x1).map(move |x| (x, y)))
        .map(|(x, y)| at(x, y))
        .collect();
    Root {
        region,
        target,
        codes,
    }
}

/// Sáu cảnh (a)–(f) của 6.1, đích 128 × 96.
pub(crate) fn scenes() -> Vec<Scene> {
    let dst = IRect::new(0, 0, 128, 96);
    let checker = |x: i64, y: i64| {
        if (x.div_euclid(16) + y.div_euclid(16)) % 2 == 0 {
            [0, 0, 0, 255]
        } else {
            [255; 4]
        }
    };
    let middle = IRect::new(40, 28, 88, 68);
    vec![
        Scene {
            name: "a: bàn cờ",
            root: root(dst, dst, checker),
            shape: middle,
        },
        Scene {
            name: "b: gradient tối",
            root: root(dst, dst, |x, y| {
                [(x / 6) as u8, (y / 6) as u8, ((x + y) / 9) as u8, 255]
            }),
            shape: middle,
        },
        Scene {
            name: "c: sát mép đích",
            root: root(dst, dst, |x, y| {
                let [r, _, _, a] = checker(x, y);
                [r, (2 * x) as u8, 96, a]
            }),
            shape: IRect::new(96, 60, 128, 96),
        },
        Scene {
            name: "d: nền trong suốt một phần",
            root: root(dst, dst, |x, _| {
                if x < 60 {
                    [0, 0, 0, 128]
                } else if x < 80 {
                    [0; 4]
                } else {
                    [200, 60, 20, 255]
                }
            }),
            shape: middle,
        },
        Scene {
            name: "e: gốc lớp có nội dung lệch",
            root: root(
                IRect::new(8, 4, 120, 92),
                IRect::new(24, 20, 72, 60),
                |x, _| [250, (3 * (x - 24)) as u8, 40, 255],
            ),
            shape: middle,
        },
        Scene {
            name: "f: dải hẹp",
            root: root(dst, dst, |x, y| {
                [(160 + x / 8) as u8, (176 + y / 8) as u8, 192, 255]
            }),
            shape: middle,
        },
    ]
}

/// Bốn lọc màu của 6.1.
pub(crate) fn tones() -> [Tone; 4] {
    let make = |saturation, brightness, tint| Tone {
        saturation,
        brightness,
        tint,
    };
    [
        Tone::IDENTITY,
        make(1.8, 1.0, [0.0; 4]),
        make(1.0, 0.6, [0.12; 4]),
        make(1.8, 0.6, [0.12; 4]),
    ]
}

/// Chấm nội dung nửa trong suốt ở một góc hộp ghép.
pub(crate) fn dot(shape: IRect) -> impl Fn([i64; 2]) -> (Lin, Lin) {
    move |[x, y]| {
        let c = if x < shape.x0 + 12 && y < shape.y0 + 20 {
            [0.3, 0.05, 0.0, 0.5]
        } else {
            [0.0; 4]
        };
        (c, c)
    }
}
