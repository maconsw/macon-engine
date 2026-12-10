//! Caret, hit test và vùng chọn tính từ glyph đã dàn của một `TextLayout` (cosmic-text không có
//! caret theo affinity dùng được, xem `docs/research/e6-spike.md`).
//!
//! Chỉ số là UTF-8 byte của chuỗi dựng layout và PHẢI nằm trên ranh giới grapheme; chỉ số sai là
//! lỗi (`TextIndexError`), không kẹp. Toạ độ là dp, gốc ở góc trên-trái hộp chữ.
//!
//! Phạm vi E6a: văn bản một hướng trái→phải (Latin, tiếng Việt). Glyph có level RTL được xử lý theo
//! cạnh đảo (best effort) nhưng BiDi hỗn hợp CHƯA được kiểm (E6b.1).

use std::collections::HashMap;
use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

use super::TextLayout;
use crate::geometry::{Point, Rect, Size};
use crate::text_index::{TextIndexError, check_grapheme_boundary};

/// Chọn một trong hai vị trí hiển thị của cùng một offset: cuối dòng bị xuống dòng mềm hay đầu dòng
/// kế tiếp.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Affinity {
    /// Caret bám vào ký tự đứng TRƯỚC offset (cuối dòng trên khi xuống dòng mềm).
    Upstream,
    /// Caret bám vào ký tự đứng SAU offset (đầu dòng dưới); mặc định.
    #[default]
    Downstream,
}

/// Vị trí caret: offset byte trên ranh giới grapheme kèm affinity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaretPosition {
    /// Offset byte (ranh giới grapheme) trong chuỗi dựng layout.
    pub index: usize,
    /// Affinity; chỉ có ý nghĩa ở chỗ xuống dòng mềm, nơi nó chọn dòng.
    pub affinity: Affinity,
}

/// Các điểm dừng của caret trên một dòng hiển thị.
pub(super) struct LineStops {
    /// Đỉnh dòng và chiều cao (dp).
    top: f32,
    height: f32,
    /// (offset byte toàn chuỗi, x dp), theo thứ tự offset tăng.
    stops: Vec<(usize, f32)>,
    /// Dòng tiếp theo là phần xuống dòng mềm của cùng đoạn.
    soft_end: bool,
}

/// Cạnh đầu/cuối của một glyph theo hướng đọc.
fn edges(glyph: &cosmic_text::LayoutGlyph) -> (f32, f32) {
    if glyph.level.is_rtl() {
        (glyph.x + glyph.w, glyph.x)
    } else {
        (glyph.x, glyph.x + glyph.w)
    }
}

// Bộ đếm thao tác của bảng điểm dừng, CHỈ cho test: kiểm độ phức tạp bằng số đếm xác định thay vì
// đồng hồ (xem `table_work_is_linear_in_the_text`).
#[cfg(test)]
thread_local! {
    static OPS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

#[inline]
fn count_ops(_n: usize) {
    #[cfg(test)]
    OPS.with(|c| c.set(c.get() + _n as u64));
}

/// Chỉ mục glyph của một dòng để tra x theo offset trong O(1) (trước đây quét mọi glyph cho từng
/// ranh giới: O(n²) với một dòng dài). Giữ đúng ngữ nghĩa cũ: glyph đầu tiên (theo thứ tự hiển thị)
/// có `start == at`, rồi glyph cuối cùng có `end == at`, rồi glyph đầu tiên chứa `at` ở giữa.
struct RunIndex<'a> {
    run: &'a cosmic_text::LayoutRun<'a>,
    by_start: HashMap<usize, usize>,
    by_end: HashMap<usize, usize>,
    inside: HashMap<usize, usize>,
}

impl<'a> RunIndex<'a> {
    /// `boundaries`: ranh giới grapheme tương đối đoạn, đã sắp tăng dần.
    fn new(run: &'a cosmic_text::LayoutRun<'a>, boundaries: &[usize]) -> Self {
        let mut by_start = HashMap::new();
        let mut by_end = HashMap::new();
        let mut inside = HashMap::new();
        for (i, g) in run.glyphs.iter().enumerate() {
            count_ops(1);
            by_start.entry(g.start).or_insert(i);
            by_end.insert(g.end, i); // ghi đè: glyph CUỐI cùng có `end` này
            // Các ranh giới nằm giữa cụm: tổng công việc tỉ lệ với số grapheme trong cụm.
            let from = boundaries.partition_point(|&b| b <= g.start);
            for &b in boundaries[from..].iter().take_while(|&&b| b < g.end) {
                count_ops(1);
                inside.entry(b).or_insert(i);
            }
        }
        Self {
            run,
            by_start,
            by_end,
            inside,
        }
    }

    /// x (px) của offset `at` (tương đối đoạn).
    fn x_at(&self, at: usize) -> f32 {
        count_ops(1);
        let glyphs = self.run.glyphs;
        if let Some(&i) = self.by_start.get(&at) {
            return edges(&glyphs[i]).0;
        }
        if let Some(&i) = self.by_end.get(&at) {
            return edges(&glyphs[i]).1;
        }
        if let Some(&i) = self.inside.get(&at) {
            // Giữa một cụm glyph (ligature, cụm nhiều grapheme): chia đều theo grapheme.
            let g = &glyphs[i];
            let (from, to) = edges(g);
            let cluster = &self.run.text[g.start..g.end];
            let total = cluster.graphemes(true).count().max(1);
            let before = self.run.text[g.start..at].graphemes(true).count();
            return from + (to - from) * before as f32 / total as f32;
        }
        match glyphs.first() {
            Some(first) if at <= first.start => edges(first).0,
            _ => glyphs.last().map_or(0.0, |last| edges(last).1),
        }
    }
}

impl TextLayout {
    pub(super) fn compute_lines(&self) -> Vec<LineStops> {
        let boundaries: Vec<usize> = self
            .text
            .grapheme_indices(true)
            .map(|(i, _)| i)
            .chain(std::iter::once(self.text.len()))
            .collect();
        let runs: Vec<_> = self.buffer.layout_runs().collect();
        let mut lines = Vec::with_capacity(runs.len());
        for (k, run) in runs.iter().enumerate() {
            let line_start = self.line_starts.get(run.line_i).copied().unwrap_or(0);
            let soft_start = k > 0 && runs[k - 1].line_i == run.line_i;
            let soft_end = runs.get(k + 1).is_some_and(|n| n.line_i == run.line_i);
            let lo = if soft_start {
                run.glyphs.iter().map(|g| g.start).min().unwrap_or(0)
            } else {
                0
            };
            let hi = if soft_end {
                run.glyphs
                    .iter()
                    .map(|g| g.end)
                    .max()
                    .unwrap_or(run.text.len())
            } else {
                run.text.len()
            };
            // Chỉ các ranh giới nằm trong [line_start + lo, line_start + hi] (tìm nhị phân).
            let first = boundaries.partition_point(|&b| b < line_start + lo);
            let last = boundaries.partition_point(|&b| b <= line_start + hi);
            count_ops(last - first);
            let local: Vec<usize> = boundaries[first..last]
                .iter()
                .map(|&b| b - line_start)
                .collect();
            let index = RunIndex::new(run, &local);
            let stops = boundaries[first..last]
                .iter()
                .map(|&b| (b, index.x_at(b - line_start) / self.scale))
                .collect();
            lines.push(LineStops {
                top: run.line_top / self.scale,
                height: run.line_height / self.scale,
                stops,
                soft_end,
            });
        }
        lines
    }

    fn lines(&self) -> &[LineStops] {
        self.stops.get_or_init(|| self.compute_lines())
    }

    /// Hình chữ nhật caret của `index` (dp): rộng 0, cao bằng dòng; UI tự vẽ bề dày. `index` phải là
    /// ranh giới grapheme của chuỗi dựng layout. Ở chỗ xuống dòng mềm, `affinity` chọn cuối dòng trên
    /// (`Upstream`) hay đầu dòng dưới (`Downstream`); ở nơi khác hai giá trị cho cùng kết quả.
    pub fn caret_rect(&self, index: usize, affinity: Affinity) -> Result<Rect, TextIndexError> {
        check_grapheme_boundary(&self.text, index)?;
        let lines = self.lines();
        if lines.is_empty() {
            return Ok(Rect::new(
                Point::new(0.0, 0.0),
                Size::new(0.0, self.base_line),
            ));
        }
        let mut found = lines.iter().filter_map(|line| {
            line.stops
                .iter()
                .find(|(b, _)| *b == index)
                .map(|&(_, x)| (line, x))
        });
        let first = found.next();
        let picked = match affinity {
            Affinity::Upstream => first,
            Affinity::Downstream => found.next_back().or(first),
        };
        let (line, x) = picked.ok_or(TextIndexError::OutOfRange)?;
        Ok(Rect::new(
            Point::new(x, line.top),
            Size::new(0.0, line.height),
        ))
    }

    /// Caret hợp lệ GẦN NHẤT với `point` (dp), luôn thành công với điểm hữu hạn (trong hay ngoài hộp):
    /// dòng gần nhất theo y; trong dòng, điểm dừng gần nhất theo x (hoà: cạnh đầu, offset nhỏ hơn).
    /// Ngoài hộp snap về đầu/cuối dòng gần nhất. Điểm không hữu hạn là `NonFinitePoint`.
    pub fn hit_test(&self, point: Point) -> Result<CaretPosition, TextIndexError> {
        if !point.x.is_finite() || !point.y.is_finite() {
            return Err(TextIndexError::NonFinitePoint);
        }
        let lines = self.lines();
        let Some(line_index) = lines
            .iter()
            .position(|l| point.y < l.top + l.height)
            .or(lines.len().checked_sub(1))
        else {
            return Ok(CaretPosition {
                index: 0,
                affinity: Affinity::Downstream,
            });
        };
        let line = &lines[line_index];
        let last = line.stops.len().saturating_sub(1);
        // Cực trị hữu hạn (vd. f32::MAX) làm các khoảng cách bằng nhau do làm tròn: kẹp vào khoảng
        // các điểm dừng của dòng trước khi so, nên ngoài hộp luôn snap về đầu/cuối dòng.
        let (lo, hi) = line
            .stops
            .iter()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), s| {
                (lo.min(s.1), hi.max(s.1))
            });
        let x = if lo <= hi {
            point.x.clamp(lo, hi)
        } else {
            point.x
        };
        let best = line
            .stops
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                (a.1 - x)
                    .abs()
                    .total_cmp(&(b.1 - x).abs())
                    .then(a.0.cmp(&b.0))
            })
            .map_or((0, 0), |(i, &(index, _))| (i, index));
        let affinity = if line.soft_end && best.0 == last {
            Affinity::Upstream
        } else {
            Affinity::Downstream
        };
        Ok(CaretPosition {
            index: best.1,
            affinity,
        })
    }

    /// Các hình chữ nhật (dp) phủ vùng chọn `range` theo thứ tự hiển thị: một hoặc nhiều đoạn mỗi
    /// dòng (nhiều đoạn khi vùng logic bị tách trực quan). Vùng rỗng cho danh sách rỗng. Hai đầu
    /// phải là ranh giới grapheme và `start <= end`, nếu không là lỗi.
    pub fn selection_rects(&self, range: Range<usize>) -> Result<Vec<Rect>, TextIndexError> {
        if range.start > range.end {
            return Err(TextIndexError::OutOfRange);
        }
        check_grapheme_boundary(&self.text, range.start)?;
        check_grapheme_boundary(&self.text, range.end)?;
        let mut rects = Vec::new();
        if range.is_empty() {
            return Ok(rects);
        }
        for line in self.lines() {
            let mut spans: Vec<(f32, f32)> = Vec::new();
            for pair in line.stops.windows(2) {
                let ((a, xa), (b, xb)) = (pair[0], pair[1]);
                if a < range.start || b > range.end {
                    continue;
                }
                let (left, right) = (xa.min(xb), xa.max(xb));
                match spans.last_mut() {
                    Some(last) if left <= last.1 + 1e-3 && right >= last.0 - 1e-3 => {
                        last.0 = last.0.min(left);
                        last.1 = last.1.max(right);
                    }
                    _ => spans.push((left, right)),
                }
            }
            for (left, right) in spans {
                if right - left > 1e-4 {
                    rects.push(Rect::new(
                        Point::new(left, line.top),
                        Size::new(right - left, line.height),
                    ));
                }
            }
        }
        Ok(rects)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::{TextStyle, TextSystem};

    fn ops_to_build(text: &str, style: &TextStyle) -> u64 {
        let font = include_bytes!("../../tests/fonts/BeVietnamPro-Regular.ttf").to_vec();
        let mut system = TextSystem::with_font_data(font).unwrap();
        let layout = system.layout_text(text, style, &[]).unwrap();
        OPS.with(|c| c.set(0));
        layout.caret_rect(0, Affinity::Downstream).unwrap(); // dựng bảng điểm dừng
        OPS.with(Cell::get)
    }

    use std::cell::Cell;

    /// Công việc dựng bảng điểm dừng tỉ lệ với số ký tự (xác định, không phụ thuộc đồng hồ). Bản cũ
    /// quét mọi glyph cho mỗi ranh giới (~n²/2 = hàng trăm triệu thao tác ở 24k ký tự).
    #[test]
    fn table_work_is_linear_in_the_text() {
        let unit = "Tiếng Việt có dấu, the quick brown fox. ";
        for (chars, wrapped) in [(6_000usize, false), (24_000, false), (24_000, true)] {
            let text: String = unit.chars().cycle().take(chars).collect();
            let style = if wrapped {
                TextStyle::new(16.0).wrapped(300.0)
            } else {
                TextStyle::new(16.0)
            };
            let ops = ops_to_build(&text, &style);
            // Mỗi ký tự: tối đa vài thao tác (ranh giới, glyph, tra x); hệ số 8 còn dư xa.
            assert!(
                ops <= 8 * chars as u64,
                "{chars} chars (wrapped {wrapped}): {ops} operations"
            );
            assert!(
                ops >= chars as u64 / 2,
                "counter must actually count: {ops}"
            );
        }
        // Tỉ lệ xác định khi gấp 4 lần văn bản: tuyến tính ≈ 4, bình phương ≈ 16.
        let ops_of = |chars: usize| {
            let t: String = unit.chars().cycle().take(chars).collect();
            ops_to_build(&t, &TextStyle::new(16.0)) as f64
        };
        let ratio = ops_of(24_000) / ops_of(6_000);
        assert!((3.0..5.0).contains(&ratio), "ops ratio {ratio}");
    }
}
