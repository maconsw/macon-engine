//! Caret, hit test và vùng chọn tính từ glyph đã dàn của một `TextLayout` (cosmic-text không có
//! caret theo affinity dùng được, xem `docs/research/e6-spike.md`).
//!
//! Chỉ số là UTF-8 byte của chuỗi dựng layout và PHẢI nằm trên ranh giới grapheme; chỉ số sai là
//! lỗi (`TextIndexError`), không kẹp. Toạ độ là dp, gốc ở góc trên-trái hộp chữ.
//!
//! BiDi (E6b.1): hướng đoạn là `Auto` (ký tự mạnh đầu tiên, do `unicode-bidi` trong cosmic-text);
//! hướng `Ltr`/`Rtl` tường minh chưa hỗ trợ (cosmic-text 0.19 không cho đặt mức đoạn, và không dùng
//! hack chèn LRM/RLM). Mỗi điểm dừng caret có HAI vị trí hiển thị: cạnh cuối của glyph đứng trước
//! offset (`Upstream`) và cạnh đầu của glyph đứng sau (`Downstream`); chúng chỉ khác nhau ở ranh giới
//! giữa hai đoạn khác hướng. `hit_test` trả đúng cặp (offset, affinity) của vị trí hiển thị gần nhất,
//! và `selection_rects` ra nhiều đoạn khi vùng chọn logic bị tách trực quan.

use std::collections::HashMap;
use std::ops::Range;

use cosmic_text::Align;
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

/// Một điểm dừng caret: offset byte toàn chuỗi và hai vị trí x (dp) của nó.
#[derive(Clone, Copy)]
struct Stop {
    index: usize,
    /// x khi caret bám vào ký tự đứng TRƯỚC offset (cạnh cuối theo hướng đọc của nó).
    up: f32,
    /// x khi caret bám vào ký tự đứng SAU offset (cạnh đầu theo hướng đọc của nó).
    down: f32,
}

/// Hai x coi là một vị trí.
const SAME_X: f32 = 1e-3;

impl Stop {
    fn split(&self) -> bool {
        (self.up - self.down).abs() > SAME_X
    }
}

/// Các điểm dừng của caret trên một dòng hiển thị.
pub(super) struct LineStops {
    /// Đỉnh dòng và chiều cao (dp).
    top: f32,
    height: f32,
    /// Điểm dừng theo thứ tự offset tăng.
    stops: Vec<Stop>,
    /// Dòng tiếp theo là phần xuống dòng mềm của cùng đoạn.
    soft_end: bool,
}

impl LineStops {
    /// Dung lượng (phần tử) bộ đệm điểm dừng của dòng, cho kế toán bộ nhớ của cache chữ.
    pub(super) fn stops_capacity(&self) -> usize {
        self.stops.capacity()
    }

    /// Cỡ một điểm dừng (byte).
    pub(super) const STOP_SIZE: usize = std::mem::size_of::<Stop>();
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

/// Một cụm (khoảng byte `start..end` của đoạn) cùng khoảng x (px) mà MỌI glyph của nó phủ. Một cụm
/// có thể có nhiều glyph (chữ cái + dấu rời, vd. chấm của chữ Ả Rập có độ rộng 0): lấy hợp của chúng,
/// nếu không cạnh đầu/cuối rơi vào glyph không rộng.
struct Cluster {
    start: usize,
    end: usize,
    left: f32,
    right: f32,
    rtl: bool,
}

impl Cluster {
    /// Cạnh đầu theo hướng đọc.
    fn lead(&self) -> f32 {
        if self.rtl { self.right } else { self.left }
    }

    /// Cạnh cuối theo hướng đọc.
    fn trail(&self) -> f32 {
        if self.rtl { self.left } else { self.right }
    }
}

/// Chỉ mục cụm của một dòng để tra x theo offset trong O(1) (trước đây quét mọi glyph cho từng ranh
/// giới: O(n²) với một dòng dài).
struct RunIndex<'a> {
    run: &'a cosmic_text::LayoutRun<'a>,
    clusters: Vec<Cluster>,
    /// offset -> cạnh đầu ngoài cùng của các cụm BẮT ĐẦU ở offset đó.
    by_start: HashMap<usize, f32>,
    /// offset -> cạnh cuối ngoài cùng của các cụm KẾT THÚC ở offset đó.
    by_end: HashMap<usize, f32>,
    /// ranh giới nằm giữa một cụm -> chỉ số cụm đầu tiên chứa nó.
    inside: HashMap<usize, usize>,
    /// x (px) khi dòng không có glyph nào.
    empty_x: f32,
}

impl<'a> RunIndex<'a> {
    /// `boundaries`: ranh giới grapheme tương đối đoạn, đã sắp tăng dần. `empty_x`: xem trường cùng tên.
    fn new(run: &'a cosmic_text::LayoutRun<'a>, boundaries: &[usize], empty_x: f32) -> Self {
        let mut order: HashMap<(usize, usize), usize> = HashMap::new();
        let mut clusters: Vec<Cluster> = Vec::new();
        for g in run.glyphs {
            count_ops(1);
            let rtl = g.level.is_rtl();
            match order.get(&(g.start, g.end)) {
                Some(&i) => {
                    let c = &mut clusters[i];
                    c.left = c.left.min(g.x);
                    c.right = c.right.max(g.x + g.w);
                }
                None => {
                    order.insert((g.start, g.end), clusters.len());
                    clusters.push(Cluster {
                        start: g.start,
                        end: g.end,
                        left: g.x,
                        right: g.x + g.w,
                        rtl,
                    });
                }
            }
        }
        let mut by_start: HashMap<usize, f32> = HashMap::new();
        let mut by_end: HashMap<usize, f32> = HashMap::new();
        let mut inside = HashMap::new();
        for (i, c) in clusters.iter().enumerate() {
            let (lead, trail) = (c.lead(), c.trail());
            // Nhiều cụm cùng điểm: lấy cạnh ngoài cùng theo hướng đọc.
            by_start
                .entry(c.start)
                .and_modify(|x| *x = if c.rtl { x.max(lead) } else { x.min(lead) })
                .or_insert(lead);
            by_end
                .entry(c.end)
                .and_modify(|x| *x = if c.rtl { x.min(trail) } else { x.max(trail) })
                .or_insert(trail);
            // Các ranh giới nằm giữa cụm: tổng công việc tỉ lệ với số grapheme trong cụm.
            let from = boundaries.partition_point(|&b| b <= c.start);
            for &b in boundaries[from..].iter().take_while(|&&b| b < c.end) {
                count_ops(1);
                inside.entry(b).or_insert(i);
            }
        }
        Self {
            run,
            clusters,
            by_start,
            by_end,
            inside,
            empty_x,
        }
    }

    /// x (px) của offset `at` (tương đối đoạn): cạnh cuối của cụm đứng trước (`trailing`) hoặc cạnh
    /// đầu của cụm đứng sau; thiếu bên nào thì lấy bên kia.
    fn x_at(&self, at: usize, trailing: bool) -> f32 {
        count_ops(1);
        let lead = self.by_start.get(&at).copied();
        let trail = self.by_end.get(&at).copied();
        let picked = if trailing {
            trail.or(lead)
        } else {
            lead.or(trail)
        };
        if let Some(x) = picked {
            return x;
        }
        if let Some(&i) = self.inside.get(&at) {
            // Giữa một cụm (ligature, cụm nhiều grapheme): chia đều theo grapheme.
            let c = &self.clusters[i];
            let (from, to) = (c.lead(), c.trail());
            let cluster = &self.run.text[c.start..c.end];
            let total = cluster.graphemes(true).count().max(1);
            let before = self.run.text[c.start..at].graphemes(true).count();
            return from + (to - from) * before as f32 / total as f32;
        }
        let glyphs = self.run.glyphs;
        match glyphs.first() {
            Some(first) if at <= first.start => edges(first).0,
            _ => glyphs.last().map_or(self.empty_x, |last| edges(last).1),
        }
    }
}

impl TextLayout {
    /// x (px) của con trỏ trên dòng cứng `line` khi nó trống: mép canh lề, coi dòng là LTR vì không có ký tự
    /// để dò hướng. Không có bề rộng để canh (mọi dòng đều trống và không có `max_width`) thì là 0.
    fn empty_line_x(&self, line: usize) -> f32 {
        let width = self.buffer.size().0.unwrap_or(0.0);
        match self.buffer.lines.get(line).and_then(|l| l.align()) {
            Some(Align::Center) => width / 2.0,
            Some(Align::Right | Align::End) => width,
            _ => 0.0,
        }
    }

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
            // Cuối phần còn glyph của dòng.
            let shown = if soft_end {
                run.glyphs
                    .iter()
                    .map(|g| g.end)
                    .max()
                    .unwrap_or(run.text.len())
            } else {
                run.text.len()
            };
            // cosmic-text bỏ glyph của các dấu cách ở chỗ xuống dòng mềm. Ranh giới nằm giữa chúng
            // (trước đầu dòng dưới) thuộc dòng này và đứng ở cuối phần còn glyph.
            let next = runs
                .get(k + 1)
                .filter(|_| soft_end)
                .and_then(|n| n.glyphs.iter().map(|g| g.start).min())
                .unwrap_or(shown);
            // Ranh giới trong [line_start + lo, line_start + shown], thêm phần trước `next` (tìm nhị
            // phân).
            let first = boundaries.partition_point(|&b| b < line_start + lo);
            let last =
                boundaries.partition_point(|&b| b <= line_start + shown || b < line_start + next);
            count_ops(last - first);
            let local: Vec<usize> = boundaries[first..last]
                .iter()
                .map(|&b| b - line_start)
                .collect();
            let index = RunIndex::new(run, &local, self.empty_line_x(run.line_i));
            let stops = boundaries[first..last]
                .iter()
                .map(|&b| {
                    let at = (b - line_start).min(shown);
                    let up = index.x_at(at, true) / self.scale;
                    let down = index.x_at(at, false) / self.scale;
                    // Cùng một vị trí thì dùng đúng một giá trị (tránh lệch do làm tròn số thực).
                    let up = if (up - down).abs() > SAME_X { up } else { down };
                    Stop { index: b, up, down }
                })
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
        self.init_lazy(&self.stops, || self.compute_lines())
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
                .find(|s| s.index == index)
                .map(|&s| (line, s))
        });
        let first = found.next();
        let picked = match affinity {
            Affinity::Upstream => first,
            Affinity::Downstream => found.next_back().or(first),
        };
        let (line, stop) = picked.ok_or(TextIndexError::OutOfRange)?;
        let x = match affinity {
            Affinity::Upstream => stop.up,
            Affinity::Downstream => stop.down,
        };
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
        // Các vị trí hiển thị của dòng: mỗi điểm dừng một vị trí, hai nếu `up`/`down` khác nhau (ranh
        // giới BiDi). Thứ tự: theo điểm dừng, `Upstream` trước `Downstream`.
        let mut candidates: Vec<(f32, CaretPosition)> = Vec::with_capacity(line.stops.len() + 2);
        for (i, stop) in line.stops.iter().enumerate() {
            let pos = |affinity| CaretPosition {
                index: stop.index,
                affinity,
            };
            if stop.split() {
                candidates.push((stop.up, pos(Affinity::Upstream)));
                candidates.push((stop.down, pos(Affinity::Downstream)));
            } else if line.soft_end && i == last {
                candidates.push((stop.down, pos(Affinity::Upstream)));
            } else {
                candidates.push((stop.down, pos(Affinity::Downstream)));
            }
        }
        // Cực trị hữu hạn (vd. f32::MAX) làm các khoảng cách bằng nhau do làm tròn: kẹp vào khoảng
        // các vị trí của dòng trước khi so, nên ngoài hộp luôn snap về đầu/cuối dòng.
        let (lo, hi) = candidates
            .iter()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), c| {
                (lo.min(c.0), hi.max(c.0))
            });
        let x = if lo <= hi {
            point.x.clamp(lo, hi)
        } else {
            point.x
        };
        // Hoà: vị trí đứng trước trong thứ tự trên (cạnh đầu, offset nhỏ hơn).
        let best = candidates
            .iter()
            .enumerate()
            .min_by(|(i, a), (j, b)| (a.0 - x).abs().total_cmp(&(b.0 - x).abs()).then(i.cmp(j)))
            .map(|(_, c)| c.1);
        Ok(best.unwrap_or(CaretPosition {
            index: 0,
            affinity: Affinity::Downstream,
        }))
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
            // Hộp của từng grapheme trong vùng chọn: từ cạnh đầu của nó tới cạnh cuối của nó (theo
            // hướng đọc), nên đúng cả khi các grapheme kề nhau về logic nằm rời nhau trên màn hình.
            let mut boxes: Vec<(f32, f32)> = Vec::new();
            for pair in line.stops.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                if a.index < range.start || b.index > range.end {
                    continue;
                }
                boxes.push((a.down.min(b.up), a.down.max(b.up)));
            }
            // Theo thứ tự hiển thị, gộp các hộp chạm/chồng nhau.
            boxes.sort_by(|x, y| x.0.total_cmp(&y.0));
            let mut spans: Vec<(f32, f32)> = Vec::new();
            for (left, right) in boxes {
                match spans.last_mut() {
                    Some(last) if left <= last.1 + SAME_X => last.1 = last.1.max(right),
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
mod direction_trial;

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
                TextStyle::new(16.0).with_max_width(300.0)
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
