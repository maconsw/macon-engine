//! Tải giả lập lưới terminal cho `term_grid_bench`: chỉ dùng `std`, tất định (không ngẫu nhiên thật).
//!
//! Tệp này được dùng chung bởi ví dụ `term_grid_bench` và bởi bench CPU trong crate
//! (`text/bench_draw.rs`, `#[ignore]`), để hai nơi đo cùng một tải và số đo so được với nhau.

use std::ops::Range;

/// Từ vựng mô phỏng đầu ra terminal (có vài từ tiếng Việt để có glyph nhiều byte).
const WORDS: &[&str] = &[
    "fn",
    "let",
    "mut",
    "pub",
    "struct",
    "impl",
    "match",
    "return",
    "Ok(())",
    "Err(e)",
    "cargo",
    "build",
    "--release",
    "warning:",
    "error[E0382]:",
    "src/main.rs:42:17",
    "=>",
    "->",
    "::",
    "{",
    "}",
    "(",
    ")",
    "[",
    "]",
    "0x7ffd1c",
    "1234",
    "3.14159",
    "\"hello\"",
    "foo_bar",
    "Tiếng",
    "Việt",
    "có",
    "dấu",
    "Nguyễn",
    "phở",
    "Hà",
    "Nội",
    "đường",
    "xanh",
    "COMPILING",
    "Finished",
    "dev",
    "profile",
    "target(s)",
    "in",
    "0.42s",
    "$",
    "~/work",
    "git",
    "status",
];

/// Kịch bản thay đổi nội dung giữa các khung.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scenario {
    /// Mọi khung giống hệt nhau.
    Steady,
    /// Mỗi khung dời lên một hàng: hàng mới ở cuối, các hàng còn lại giữ nguyên nội dung.
    Scroll,
    /// Mọi hàng đổi ở mọi khung.
    Churn,
    /// Mỗi khung đổi 10% số hàng (hàng `r` đổi ở các khung `f` có `f % 10 == r % 10`), như màn hình
    /// có vài dòng cập nhật; các hàng còn lại giữ nguyên.
    Partial,
}

impl Scenario {
    /// Cả bốn kịch bản, theo thứ tự in ra.
    pub const ALL: [Scenario; 4] = [
        Scenario::Steady,
        Scenario::Scroll,
        Scenario::Churn,
        Scenario::Partial,
    ];

    /// Tên dùng ở dòng lệnh và bảng.
    pub fn name(self) -> &'static str {
        match self {
            Scenario::Steady => "steady",
            Scenario::Scroll => "scroll",
            Scenario::Churn => "churn",
            Scenario::Partial => "partial",
        }
    }

    /// Chỉ số dòng nội dung hiển thị ở hàng `row` của khung `frame`.
    fn line_index(self, frame: usize, row: usize, rows: usize) -> u64 {
        match self {
            Scenario::Steady => row as u64,
            Scenario::Scroll => (frame + row) as u64,
            Scenario::Churn => (frame * rows + row) as u64,
            Scenario::Partial => {
                // Số lần hàng này đã đổi tới khung `frame`; mỗi phiên bản là một dòng mới.
                let version = (frame + 10 - row % 10) / 10;
                (row + rows * version) as u64
            }
        }
    }
}

/// Cách chia một khung thành các primitive chữ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Một primitive mỗi hàng.
    Rows,
    /// Bốn primitive (run) mỗi hàng, mỗi run một màu.
    Runs,
    /// Một primitive mỗi ô (mỗi ký tự).
    Cells,
    /// Một primitive mỗi hàng, mang bốn span khác màu.
    Spans,
}

impl Mode {
    /// Cả bốn chế độ, theo thứ tự in ra.
    pub const ALL: [Mode; 4] = [Mode::Rows, Mode::Runs, Mode::Cells, Mode::Spans];

    /// Tên dùng ở dòng lệnh và bảng.
    pub fn name(self) -> &'static str {
        match self {
            Mode::Rows => "rows",
            Mode::Runs => "runs",
            Mode::Cells => "cells",
            Mode::Spans => "spans",
        }
    }
}

/// Số run (hoặc span) mỗi hàng ở chế độ `Runs` và `Spans`; chỉ số màu là `run % RUNS`.
pub const RUNS: usize = 4;

/// Một primitive chữ của khung, độc lập với kiểu của engine.
pub struct Piece {
    /// Hàng (từ 0).
    pub row: usize,
    /// Cột (ký tự) bắt đầu.
    pub col: usize,
    /// Nội dung.
    pub text: String,
    /// Chỉ số màu của cả primitive (`% RUNS`).
    pub color: usize,
    /// Span: (khoảng byte trong `text`, chỉ số màu).
    pub spans: Vec<(Range<usize>, usize)>,
}

/// Chia các hàng `lines` thành primitive theo `mode`.
pub fn pieces(mode: Mode, lines: &[String]) -> Vec<Piece> {
    let mut out = Vec::new();
    for (row, text) in lines.iter().enumerate() {
        match mode {
            Mode::Rows => out.push(Piece {
                row,
                col: 0,
                text: text.clone(),
                color: 0,
                spans: Vec::new(),
            }),
            Mode::Runs => {
                for (i, run) in split_runs(text, RUNS).into_iter().enumerate() {
                    out.push(Piece {
                        row,
                        col: text[..run.start].chars().count(),
                        text: text[run].to_owned(),
                        color: i % RUNS,
                        spans: Vec::new(),
                    });
                }
            }
            Mode::Cells => {
                for (col, (at, ch)) in text.char_indices().enumerate() {
                    out.push(Piece {
                        row,
                        col,
                        text: text[at..at + ch.len_utf8()].to_owned(),
                        color: col % RUNS,
                        spans: Vec::new(),
                    });
                }
            }
            Mode::Spans => out.push(Piece {
                row,
                col: 0,
                text: text.clone(),
                color: 0,
                spans: split_runs(text, RUNS)
                    .into_iter()
                    .enumerate()
                    .map(|(i, r)| (r, i % RUNS))
                    .collect(),
            }),
        }
    }
    out
}

/// Bộ sinh số giả ngẫu nhiên xorshift64* (tất định theo hạt giống).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

/// Dòng nội dung thứ `index`: đúng `cols` ký tự (không tính ký tự nhiều byte là nhiều cột), các từ
/// cách nhau một dấu cách. Cùng `index` luôn ra cùng chuỗi. `index` khác nhau thường ra chuỗi khác nhau (hạt giống khác
/// nhau, từ chọn ngẫu nhiên), nhưng không bảo đảm: lưới hẹp có ít chuỗi khả dĩ (với `cols = 1` chỉ còn một ký tự trong tập
/// từ vựng, nên chắc chắn trùng). Kết quả shape/cache chỉ có ý nghĩa với lưới đủ rộng, như mặc định 200 cột.
pub fn line(index: u64, cols: usize) -> String {
    let mut rng = Rng(index.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xDEAD_BEEF_CAFE_F00D | 1);
    let mut out = String::new();
    let mut count = 0;
    while count < cols {
        let word = WORDS[(rng.next() % WORDS.len() as u64) as usize];
        for ch in word.chars().chain(std::iter::once(' ')) {
            if count == cols {
                break;
            }
            out.push(ch);
            count += 1;
        }
    }
    out
}

/// Nội dung các hàng của khung `frame` (`rows` hàng, mỗi hàng `cols` ký tự).
pub fn frame_lines(scenario: Scenario, frame: usize, rows: usize, cols: usize) -> Vec<String> {
    (0..rows)
        .map(|row| line(scenario.line_index(frame, row, rows), cols))
        .collect()
}

/// Chia `text` thành `parts` khoảng byte liền nhau, mỗi khoảng gần bằng nhau về số ký tự và luôn
/// ở ranh giới ký tự; khoảng cuối nhận phần dư. Bỏ khoảng rỗng.
pub fn split_runs(text: &str, parts: usize) -> Vec<Range<usize>> {
    let chars: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
    let per = chars.len().div_ceil(parts.max(1)).max(1);
    let mut runs = Vec::new();
    let mut start = 0;
    while start < chars.len() {
        let end = (start + per).min(chars.len());
        let from = chars[start];
        let to = chars.get(end).copied().unwrap_or(text.len());
        runs.push(from..to);
        start = end;
    }
    runs
}

/// Trung vị và phân vị 95 của `samples` (đã sắp xếp tại chỗ); `(0, 0)` nếu rỗng.
pub fn median_p95(samples: &mut [f64]) -> (f64, f64) {
    if samples.is_empty() {
        return (0.0, 0.0);
    }
    samples.sort_by(f64::total_cmp);
    let at = |q: f64| samples[((samples.len() - 1) as f64 * q).round() as usize];
    (at(0.5), at(0.95))
}
