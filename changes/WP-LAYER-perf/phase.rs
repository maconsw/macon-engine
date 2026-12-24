//! Mốc thời gian trong `Gpu::draw_frame`, chỉ có trong cây đo `phases` (`changes/WP-LAYER-perf/prepare.py`).
#![allow(missing_docs)]
use std::cell::RefCell;
use std::time::Instant;

pub const NAMES: [&str; 6] = ["begin", "build", "damage", "plan", "passes", "end"];
thread_local!(static MARKS: RefCell<Vec<Instant>> = const { RefCell::new(Vec::new()) });

pub(crate) fn mark() {
    MARKS.with_borrow_mut(|m| m.push(Instant::now()));
}

/// Các pha của lần vẽ cuối (khung vẽ lại vì atlas đầy chỉ tính lần sau).
pub fn take() -> Vec<u64> {
    MARKS.with_borrow_mut(|m| {
        let last = &m[m.len() - NAMES.len() - 1..];
        let out = last.windows(2).map(|w| (w[1] - w[0]).as_nanos() as u64).collect();
        m.clear();
        out
    })
}
