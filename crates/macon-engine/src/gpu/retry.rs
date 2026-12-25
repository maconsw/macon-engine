//! Lịch thử lại chất lượng của lớp (QĐ-15 tối thiểu; WP-LAYER b9, bảng R-L ở `changes/WP-LAYER.md` 3.12): khung nào là
//! khung thử, và khi nào phải đánh thức vòng lặp cho lần thử kế. Một lịch chung cho mọi phần tử còn thiếu.
//!
//! Thuần dữ liệu: không wgpu, không đọc đồng hồ (người gọi đưa `now`). Mỗi khung qua hai pha: [`RetrySchedule::plan`] lúc lập
//! kế hoạch, rồi [`RetrySchedule::settle`] với đúng vé của khung đó khi có kết quả. Tên dòng trong chú thích (P1–P4, K1–K5,
//! E1–E4) là của bảng R-L.
//!
//! **Chặn trước khi nối trên web: vé trễ.** Lịch giả định kết quả của một khung về trước khi lập khung kế. Nếu về trễ một
//! khung trở lên, hạn cũ vẫn còn: mỗi khung lập trong lúc chờ lại là khung thử theo hạn (P1 không kiểm [`T_MIN`]), và
//! [`RetrySchedule::wake`] trả một hạn đã qua. Đề xuất: P1 và `wake` cùng lấy hạn không sớm hơn `last + T_MIN`; phải đổi
//! bảng R-L trước (WP-LAYER mục 10, ghi chú b9).
//!
//! Chưa nối vào khung (phần còn lại của b9 cần bộ vẽ lớp); chỉ test dùng.

#![cfg_attr(not(test), allow(dead_code))]

use std::time::Duration;

use crate::time::Instant;

mod book;
#[cfg(test)]
mod tests;

/// Số lần thử theo hạn thất bại mà sau đó lịch thôi thử theo hạn.
pub(crate) const N_RETRY_MAX: u32 = 6;

/// Số danh tính nhớ được trong một đợt thiếu.
pub(crate) const SEEN_MAX: usize = 64;

/// `T_MIN = T(1)`: khoảng tối thiểu giữa hai khung thử bất kỳ.
pub(crate) const T_MIN: Duration = Duration::from_millis(500);

/// Trần của `T(k)`.
const T_MAX: Duration = Duration::from_secs(8);

/// Danh tính của một lớp: chỉ số tiền tố của primitive `Layer` trong list khung, đếm cả lớp không được duyệt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct LayerOrdinal(pub(crate) u32);

impl LayerOrdinal {
    /// Danh tính chung của mọi lớp có chỉ số thật từ `u32::MAX` trở lên; lịch coi chúng là một phần tử.
    pub(crate) const OVERFLOW: Self = Self(u32::MAX);
}

/// Loại của một khung, quyết lúc lập kế hoạch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FrameKind {
    /// P1: khung thử theo hạn.
    Deadline,
    /// P2: khung thử vì ngân sách đổi.
    Generation,
    /// P3: khung thường; ngân sách đã đổi nhưng lần thử phải chờ đủ [`T_MIN`].
    Deferred,
    /// P4: khung thường.
    Plain,
}

/// Vé của một khung đã lập: giữ trong bản ghi khung rồi trả lại cho [`RetrySchedule::settle`].
#[derive(Debug)]
#[must_use = "khung đã lập phải báo kết quả bằng `settle`"]
pub(crate) struct FrameTicket {
    at: Instant,
    generation: u64,
    kind: FrameKind,
}

impl FrameTicket {
    /// Khung là khung thử: biên của các phần tử còn thiếu phải vào damage.
    pub(crate) fn is_retry(&self) -> bool {
        matches!(self.kind, FrameKind::Deadline | FrameKind::Generation)
    }
}

/// Trạng thái `(n, d, seen, gs, last, R)` của bảng R-L.
#[derive(Debug, Clone, Default)]
pub(crate) struct RetrySchedule {
    /// `n`: số lần thử theo hạn thất bại từ lần đặt lại cuối.
    failures: u32,
    /// `d`: hạn của lần thử kế.
    due: Option<Instant>,
    /// `seen`: danh tính đã thiếu trong đợt này, tăng dần, tối đa [`SEEN_MAX`].
    seen: Vec<LayerOrdinal>,
    /// `gs`: thế hệ ngân sách đã xử lý.
    generation: u64,
    /// `last`: lần thử gần nhất; giữ qua đợt và qua lần mất device.
    last: Option<Instant>,
    /// `R`: tập thiếu của khung trước, tăng dần, không trùng.
    deficient: Vec<LayerOrdinal>,
}

impl RetrySchedule {
    /// Lập một khung lúc `now` với thế hệ ngân sách `generation`.
    pub(crate) fn plan(&mut self, now: Instant, generation: u64) -> FrameTicket {
        let kind = if self.due.is_some_and(|due| now >= due) {
            FrameKind::Deadline
        } else if !self.generation_pending(generation) {
            FrameKind::Plain
        } else if self.last.is_none_or(|last| now >= last + T_MIN) {
            FrameKind::Generation
        } else {
            FrameKind::Deferred
        };
        let ticket = FrameTicket {
            at: now,
            generation,
            kind,
        };
        if ticket.is_retry() {
            self.last = Some(now);
        }
        if kind != FrameKind::Deferred {
            self.generation = generation;
        }
        ticket
    }

    /// Nhận kết quả của khung `ticket`: `deficient` là các lớp còn thiếu (thứ tự bất kỳ, được trùng). `None`: khung không có
    /// kết quả (lỗi validation, bỏ trước submit), tính như tập của khung trước (E3).
    pub(crate) fn settle(&mut self, ticket: FrameTicket, deficient: Option<&[LayerOrdinal]>) {
        if let Some(list) = deficient {
            self.deficient = list.to_vec();
            self.deficient.sort_unstable();
            self.deficient.dedup();
        }
        if self.deficient.is_empty() {
            self.end_episode(ticket.generation); // K1
        } else if self.remember_new() {
            // K2: phần tử mới đặt lại số lượt, nhưng không lùi một hạn đang chờ.
            let soonest = ticket.at + T_MIN;
            let due = match self.due {
                Some(due) if due > ticket.at => due.min(soonest),
                _ => soonest,
            };
            self.failures = 0;
            self.due = Some(self.last.map_or(due, |last| due.max(last + T_MIN)));
        } else {
            match ticket.kind {
                // K3.
                FrameKind::Deadline => {
                    self.failures += 1;
                    self.due = (self.failures < N_RETRY_MAX)
                        .then(|| ticket.at + retry_delay(self.failures + 1));
                }
                // K4: không tính lượt; đã hết lượt thì không sinh hạn mới.
                FrameKind::Generation => {
                    self.due = self.due.map(|due| due.max(ticket.at + T_MIN));
                }
                // K5.
                FrameKind::Deferred | FrameKind::Plain => {}
            }
        }
    }

    /// Mất device (E4): đợt thiếu kết thúc; khoảng tối thiểu từ lần thử trước vẫn giữ.
    pub(crate) fn device_lost(&mut self, generation: u64) {
        self.deficient.clear();
        self.end_episode(generation);
    }

    /// Hạn đánh thức cho vòng lặp ở thế hệ ngân sách `generation`; `None`: không cần khung nào. Ngân sách đổi khi chưa có
    /// lần thử nào thì không có hạn: người gọi xin một khung ngay lúc đổi (E1).
    pub(crate) fn wake(&self, generation: u64) -> Option<Instant> {
        let spaced = self
            .last
            .filter(|_| self.generation_pending(generation))
            .map(|last| last + T_MIN);
        self.due.into_iter().chain(spaced).min()
    }

    /// Các phần tử còn thiếu của khung có kết quả gần nhất (`FrameStats::effects_deficient`; damage của khung thử).
    pub(crate) fn deficient(&self) -> &[LayerOrdinal] {
        &self.deficient
    }

    /// Còn phần tử thiếu và ngân sách đã đổi mà chưa thử lại.
    fn generation_pending(&self, generation: u64) -> bool {
        !self.seen.is_empty() && generation != self.generation
    }

    fn end_episode(&mut self, generation: u64) {
        self.failures = 0;
        self.due = None;
        self.seen.clear();
        self.generation = generation;
    }

    /// Thêm các phần tử thiếu chưa gặp vào `seen`, nhỏ trước, tới [`SEEN_MAX`]. Trả `true` khi có thêm.
    fn remember_new(&mut self) -> bool {
        let known = self.seen.len();
        for id in &self.deficient {
            if self.seen.len() == SEEN_MAX {
                break;
            }
            if self.seen[..known].binary_search(id).is_err() {
                self.seen.push(*id);
            }
        }
        let added = self.seen.len() > known;
        self.seen.sort_unstable();
        added
    }
}

/// `T(k)`, `k ≥ 1`: 0,5 s nhân đôi sau mỗi lần, trần 8 s.
fn retry_delay(k: u32) -> Duration {
    T_MIN
        .saturating_mul(1u32.checked_shl(k - 1).unwrap_or(u32::MAX))
        .min(T_MAX)
}
