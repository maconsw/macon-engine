//! Lịch thử lại theo từng phần tử (QĐ-15 đầy đủ; WP-LAYER-POOL pc0, bảng R-E ở `changes/WP-LAYER-POOL.md` 3.4.2). Khác
//! [`RetrySchedule`](super::RetrySchedule): mỗi phần tử có số lượt và hạn riêng, khung thử chỉ vẽ lại phần tử đến hạn, và
//! ngân sách đổi chỉ gây thử khi chi phí đầy đủ của phần tử vừa chỗ trống.
//!
//! Tối đa [`SEEN_MAX`] phần tử có lịch riêng; phần còn lại chung một lịch (**nhóm**, khoá `OVERFLOW` của bảng). Phần tử rời
//! nhóm sang lịch riêng mang theo số lượt nhóm đã tiêu, nên không phần tử nào được thử theo hạn quá [`N_RETRY_MAX`] lần trong
//! một đợt thiếu.
//!
//! Thuần dữ liệu như module cha. Mỗi khung: [`RetryBook::plan`] rồi [`RetryBook::settle`] với đúng vé của khung đó. Tên dòng
//! trong chú thích (P1–P3, K0–K6, E1–E4) là của bảng R-E.

use std::collections::BTreeMap;

use super::{LayerOrdinal, N_RETRY_MAX, SEEN_MAX, T_MIN, retry_delay};
use crate::time::Instant;

#[cfg(test)]
mod tests;

/// Một phần tử vẽ dưới chất lượng đầy đủ vì ngân sách hoặc vì quá lớn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Shortage {
    pub(crate) id: LayerOrdinal,
    /// Byte target cần để vẽ phần tử ở chất lượng đầy đủ.
    pub(crate) cost_full: u64,
    /// Nguyên nhân là giới hạn của device: chờ bao lâu cũng vậy, nên không thử theo hạn.
    pub(crate) too_large: bool,
}

/// Điều kiện lúc lập một khung.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Moment {
    pub(crate) now: Instant,
    /// Thế hệ ngân sách.
    pub(crate) generation: u64,
    /// Byte còn trống cho target.
    pub(crate) headroom: u64,
    /// Cửa sổ đang hiện; cửa sổ ẩn không thử theo hạn (E4).
    pub(crate) visible: bool,
}

/// Vé của một khung đã lập.
#[derive(Debug)]
#[must_use = "khung đã lập phải báo kết quả bằng `settle`"]
pub(crate) struct BookTicket {
    at: Instant,
    generation: u64,
    /// Phần tử được thử theo hạn, gồm mọi thành viên của nhóm khi nhóm đến hạn; tăng dần.
    timed: Vec<LayerOrdinal>,
    /// Nhóm đến hạn.
    group_timed: bool,
    /// Phần tử được thử vì ngân sách đổi và chi phí vừa chỗ trống; tăng dần.
    fit: Vec<LayerOrdinal>,
    /// Có thành viên của nhóm trong `fit`.
    group_fit: bool,
}

impl BookTicket {
    /// Phần tử mà khung phải vẽ lại (biên của chúng vào damage), tăng dần. Rỗng: khung thường.
    pub(crate) fn damage(&self) -> Vec<LayerOrdinal> {
        let mut out = [&self.timed[..], &self.fit[..]].concat();
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// Việc của vòng lặp sau khi ngân sách đổi (E1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FrameRequest {
    /// Không phần tử nào vừa chỗ trống: không xin khung.
    Nothing,
    /// Xin một khung ngay.
    Now,
    /// Đã xin một khung mà khung đó chưa lập.
    AlreadyAsked,
    /// Chưa đủ [`T_MIN`] từ lần thử trước: [`RetryBook::wake`] đã có hạn cho việc này.
    AtWake,
}

/// Lịch của một phần tử hay của nhóm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Slot {
    /// `n`: số lần thử theo hạn thất bại.
    failures: u32,
    /// `d`; `None` khi hết lượt hoặc quá lớn.
    due: Option<Instant>,
    too_large: bool,
}

/// Lịch của mọi phần tử đang thiếu.
#[derive(Debug, Clone, Default)]
pub(crate) struct RetryBook {
    /// Lịch riêng, tối đa [`SEEN_MAX`].
    own: BTreeMap<LayerOrdinal, Slot>,
    /// Lịch chung của các phần tử trong `missing` không có lịch riêng.
    group: Option<Slot>,
    /// Tập thiếu của kết quả gần nhất, tăng dần theo danh tính, không trùng.
    missing: Vec<Shortage>,
    /// `last`: lần thử gần nhất, mọi loại; giữ qua lần mất device.
    last: Option<Instant>,
    /// `gs`: thế hệ ngân sách đã xét.
    generation: u64,
    /// `xin`: đã xin một khung mà chưa khung nào được lập từ đó.
    asked: bool,
}

impl RetryBook {
    /// Lập một khung. Khung thử khi có phần tử đến hạn, hoặc ngân sách đã đổi và có phần tử vừa chỗ trống, và đã đủ
    /// [`T_MIN`] từ lần thử trước.
    pub(crate) fn plan(&mut self, m: Moment) -> BookTicket {
        self.asked = false;
        let mut ticket = BookTicket {
            at: m.now,
            generation: m.generation,
            timed: Vec::new(),
            group_timed: false,
            fit: Vec::new(),
            group_fit: false,
        };
        let is_due = |slot: &Slot| m.visible && slot.due.is_some_and(|due| m.now >= due);
        let group_due = self.group.as_ref().is_some_and(is_due);
        let timed: Vec<_> = self
            .missing
            .iter()
            .map(|s| s.id)
            .filter(|id| self.own.get(id).map_or(group_due, is_due))
            .collect();
        let fit = self.fitting(m.generation, m.headroom);
        if (!timed.is_empty() || !fit.is_empty()) && self.spaced(m.now) {
            // P1.
            self.last = Some(m.now);
            self.generation = m.generation;
            ticket.group_timed = group_due;
            ticket.group_fit = fit.iter().any(|id| !self.own.contains_key(id));
            ticket.timed = timed;
            ticket.fit = fit;
        } else if fit.is_empty() {
            // P3. Còn ở P2 thì giữ thế hệ cũ: lần thử chờ tới `last + T_MIN`.
            self.generation = m.generation;
        }
        ticket
    }

    /// Nhận kết quả của khung `ticket`: `missing` là các phần tử còn thiếu, thứ tự bất kỳ. Mục trùng danh tính (nhiều lớp cùng
    /// [`LayerOrdinal::OVERFLOW`]) gộp thành một, lấy chi phí nhỏ nhất, và quá lớn chỉ khi mọi mục đều quá lớn. `None`: khung
    /// không có kết quả, tính như tập của khung trước (E2).
    pub(crate) fn settle(&mut self, ticket: BookTicket, missing: Option<&[Shortage]>) {
        let next = match missing {
            Some(list) => normalized(list),
            None => self.missing.clone(),
        };
        // K0: phần tử đang có lịch riêng giữ nó; phần tử khác lấy chỗ trống theo thứ tự danh tính, hết chỗ thì vào nhóm.
        let kept = next.iter().filter(|s| self.own.contains_key(&s.id)).count();
        let mut free = SEEN_MAX - kept;
        let mut own = BTreeMap::new();
        let mut group_too_large = None;
        for s in &next {
            let before = match self.own.get(&s.id) {
                Some(slot) => Some(*slot),
                None if free > 0 => {
                    free -= 1;
                    // K0M: thành viên nhóm mang theo lịch của nhóm.
                    self.group.filter(|_| self.is_missing(s.id))
                }
                None => {
                    group_too_large = Some(group_too_large.unwrap_or(true) && s.too_large);
                    continue;
                }
            };
            let timed = ticket.timed.binary_search(&s.id).is_ok();
            let fit = ticket.fit.binary_search(&s.id).is_ok();
            own.insert(
                s.id,
                self.advance(before, timed, fit, s.too_large, ticket.at),
            );
        }
        self.group = group_too_large.map(|too_large| {
            let (timed, fit) = (ticket.group_timed, ticket.group_fit);
            self.advance(self.group, timed, fit, too_large, ticket.at)
        });
        // K1: phần tử không còn thiếu mất lịch.
        self.own = own;
        self.missing = next;
        if self.missing.is_empty() {
            self.generation = ticket.generation;
        }
    }

    /// Ngân sách đổi vì nguyên nhân khác `B_eff` (E1): `m.generation` là thế hệ mới. Không đổi lịch nào.
    pub(crate) fn budget_changed(&mut self, m: Moment) -> FrameRequest {
        if self.fitting(m.generation, m.headroom).is_empty() {
            FrameRequest::Nothing
        } else if !self.spaced(m.now) {
            FrameRequest::AtWake
        } else if std::mem::replace(&mut self.asked, true) {
            FrameRequest::AlreadyAsked
        } else {
            FrameRequest::Now
        }
    }

    /// Mất device (E3): bỏ mọi lịch; khoảng tối thiểu từ lần thử trước vẫn giữ.
    pub(crate) fn device_lost(&mut self) {
        self.own.clear();
        self.group = None;
        self.missing.clear();
    }

    /// Hạn đánh thức cho vòng lặp; `None`: không cần khung nào. Không bao giờ sớm hơn `last + T_MIN`: hạn sớm hơn sẽ đánh
    /// thức vòng lặp lặp đi lặp lại mà khung chưa được thử. Cửa sổ ẩn chỉ còn hạn của lần thử do ngân sách đổi.
    pub(crate) fn wake(&self, generation: u64, headroom: u64, visible: bool) -> Option<Instant> {
        let earliest = self.last.map(|last| last + T_MIN);
        let timed = self
            .own
            .values()
            .chain(&self.group)
            .filter(|_| visible)
            .filter_map(|slot| slot.due)
            .map(|due| earliest.map_or(due, |at| due.max(at)));
        let pending = earliest.filter(|_| !self.fitting(generation, headroom).is_empty());
        timed.chain(pending).min()
    }

    /// `A`: phần tử có chi phí đầy đủ vừa `headroom`, khi thế hệ ngân sách `generation` chưa được xét.
    fn fitting(&self, generation: u64, headroom: u64) -> Vec<LayerOrdinal> {
        if generation == self.generation {
            return Vec::new();
        }
        self.missing
            .iter()
            .filter(|s| s.cost_full <= headroom)
            .map(|s| s.id)
            .collect()
    }

    fn spaced(&self, now: Instant) -> bool {
        self.last.is_none_or(|last| now >= last + T_MIN)
    }

    fn is_missing(&self, id: LayerOrdinal) -> bool {
        self.missing.binary_search_by_key(&id, |s| s.id).is_ok()
    }

    /// Lịch kế của một phần tử (hay nhóm) còn thiếu sau khung lập lúc `at`; `before`: lịch trước khung, `None` khi mới thiếu.
    fn advance(
        &self,
        before: Option<Slot>,
        timed: bool,
        fit: bool,
        too_large: bool,
        at: Instant,
    ) -> Slot {
        let after = |k| {
            let due = at + retry_delay(k);
            self.last.map_or(due, |last| due.max(last + T_MIN))
        };
        let Some(Slot {
            mut failures,
            mut due,
            too_large: was_too_large,
        }) = before
        else {
            // K2, K2T.
            return Slot {
                failures: 0,
                due: (!too_large).then(|| after(1)),
                too_large,
            };
        };
        if timed {
            // K3.
            failures += 1;
            due = (failures < N_RETRY_MAX).then(|| at + retry_delay(failures + 1));
        } else if fit {
            // K4: thử vì ngân sách đổi không tính lượt.
            due = due.map(|due| due.max(at + T_MIN));
        }
        // K6: quá lớn thì không có hạn; hết quá lớn mà còn lượt thì vào lại lịch.
        if too_large {
            due = None;
        } else if was_too_large && failures < N_RETRY_MAX {
            due = Some(after(failures + 1));
        }
        Slot {
            failures,
            due,
            too_large,
        }
    }
}

/// Sắp theo danh tính và gộp mục trùng.
fn normalized(list: &[Shortage]) -> Vec<Shortage> {
    let mut out = list.to_vec();
    out.sort_unstable_by_key(|s| s.id);
    out.dedup_by(|next, kept| {
        let same = next.id == kept.id;
        if same {
            kept.cost_full = kept.cost_full.min(next.cost_full);
            kept.too_large &= next.too_large;
        }
        same
    });
    out
}
