//! Phép nhận chỗ duy nhất của bộ vẽ (bất biến "thả `R` trước" của E-D3; Codex ed3a-r1 #1, #2).
//!
//! Bất biến: khi render target bền vững `R` đang được giữ, trước BẤT KỲ bước nào (a) tạo tài nguyên GPU
//! (atlas màu, texture viewport, đích offscreen, texture của ứng dụng) hoặc thêm instance, hay (b) bỏ một
//! primitive/glyph/viewport vì thiếu ngân sách, bộ vẽ hỏi MỘT LẦN [`Admit::admit`]:
//!
//! - vừa khi vẫn giữ `R` ⇒ làm, giữ `R`;
//! - chỉ vừa khi thả `R` ⇒ thả `R` TRƯỚC, rồi làm (không bao giờ vượt trần trong khi `R` còn);
//! - không vừa kể cả khi thả `R` ⇒ bỏ; nếu `R` góp vào phần thiếu GPU thì thả `R` TRƯỚC khi bỏ (QĐ-9.1
//!   "thả `R` trước khi bỏ bất kỳ primitive nào"). Thiếu chỉ ở CPU thì giữ `R` (thả không giúp gì).
//!
//! Phép tính thuần nằm ở [`Accounting::admission`]; ở đây là phần hành động (thả `R`) và nhật ký test.
//! Mọi nơi kiểm chỗ trong lúc vẽ (hình, glyph, atlas màu, texture viewport, đích offscreen, texture của ứng
//! dụng, kiểm cuối sau khi dựng) đi qua đây; không còn phép kiểm riêng.

use crate::resource::{Accounting, Admission, Demand};

/// Thứ giữ `R` (bộ vẽ: [`super::retained::Retained`]; test CPU: giả).
pub(crate) trait SceneHolder {
    /// Byte `R` đang giữ (0 khi không có).
    fn scene_bytes(&self) -> u64;
    /// Thả `R` vì trần cứng (`SceneEvent::HardBudget`): thả texture, trả byte về sổ.
    fn shed_scene(&mut self);
}

/// Loại bước đang xin chỗ (chỉ để ghi nhật ký test và đọc mã).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Item {
    /// Instance của một hình.
    Rect,
    /// Instance của một glyph (nhu cầu cộng dồn trong primitive chữ).
    Glyph,
    /// Atlas màu RGBA (tạo lười ở glyph màu đầu tiên).
    ColorAtlas,
    /// Texture của một viewport (cùng instance blit của nó).
    Viewport,
    /// Đích offscreen + buffer đọc về.
    Target,
    /// Texture của ứng dụng.
    AppTexture,
    /// Kiểm cuối sau khi dựng instance (trước khi encode và tạo buffer instance GPU).
    Frame,
}

/// Một phiên xin chỗ: ngân sách, thứ giữ `R`, phần giữ (KHÔNG gồm `R`) và instance đã dựng của lớp.
pub(crate) struct Admit<'a, S: SceneHolder> {
    acct: &'a Accounting,
    scene: &'a mut S,
    /// Byte GPU đang giữ không gồm `R`; cộng thêm phần GPU của mỗi lần nhận (thứ vừa cấp).
    held: u64,
    /// Instance đã dựng của lớp này lúc mở phiên.
    used_here: u64,
    /// Byte `R` (đọc lúc mở phiên, đọc lại sau mỗi lần thả). Phiên giữ `&mut` thứ giữ `R` nên không gì
    /// khác đổi được `R` giữa hai lần nhận; nhờ vậy mỗi glyph không phải hỏi lại `R` (đường nóng của chữ).
    scene_now: u64,
}

impl<'a, S: SceneHolder> Admit<'a, S> {
    pub(crate) fn new(acct: &'a Accounting, scene: &'a mut S, held: u64, used_here: u64) -> Self {
        let scene_now = scene.scene_bytes();
        Self {
            acct,
            scene,
            held,
            used_here,
            scene_now,
        }
    }

    /// Byte instance tối đa còn có thể vừa (không tính `R`), `(gpu, cpu)`: chỉ để cắt trước chuỗi chữ dài.
    pub(crate) fn room(&self) -> (u64, u64) {
        self.acct.headroom_split(self.held, self.used_here)
    }

    /// Xin chỗ cho `demand` (xem tài liệu module). `true`: làm được (nếu cần, `R` đã được thả TRƯỚC);
    /// `false`: bỏ bước này (nếu `R` góp vào phần thiếu GPU, `R` đã được thả TRƯỚC).
    #[inline]
    pub(crate) fn admit(&mut self, item: Item, demand: Demand) -> bool {
        let scene = self.scene_now;
        #[cfg(test)]
        let (held, scene_free) = if mutated(Mutation::AdmitCountsScene) {
            // Đột biến: `R` tính như phần giữ cố định (bỏ `held_without_scene`).
            (self.held.saturating_add(scene), 0)
        } else {
            (self.held, scene)
        };
        #[cfg(not(test))]
        let (held, scene_free) = (self.held, scene);
        let verdict = self
            .acct
            .admission(held, scene_free, self.used_here, demand);
        let (ok, shed) = match verdict {
            Admission::Fits => (true, false),
            Admission::FitsAfterShed => (true, true),
            Admission::NoFit { scene_short } => (false, scene_short && scene_free > 0),
        };
        #[cfg(test)]
        let shed = shed
            && !if ok {
                mutated(Mutation::AdmitAfterCreate)
            } else {
                mutated(Mutation::ShedAfterDeny)
            };
        if shed {
            self.scene.shed_scene();
            self.scene_now = self.scene.scene_bytes();
            #[cfg(test)]
            log::push(log::Step::Shed, 0, self.acct.budget.max_gpu_bytes);
        }
        #[cfg(test)]
        self.observe(item, demand, ok);
        #[cfg(not(test))]
        let _ = item;
        if ok {
            self.held = self.held.saturating_add(demand.gpu);
        }
        ok
    }

    /// Nhật ký test: tổng GPU thật SAU bước (phần giữ + `R` còn lại + instance + nhu cầu) cho bước được
    /// nhận; bước bị bỏ ghi `Deny`.
    #[cfg(test)]
    fn observe(&self, item: Item, demand: Demand, ok: bool) {
        let max = self.acct.budget.max_gpu_bytes;
        if !ok {
            log::push(log::Step::Deny(item), 0, max);
            return;
        }
        let total = self
            .acct
            .reserved_gpu
            .saturating_add(self.held)
            .saturating_add(self.scene.scene_bytes())
            .saturating_add(self.acct.pending_instance)
            .saturating_add(self.used_here)
            .saturating_add(demand.instance)
            .saturating_add(demand.gpu);
        log::peak(total, self.scene.scene_bytes() > 0, max);
        // Bước chỉ thêm instance rất nhiều (hình, glyph): chỉ đo đỉnh, không ghi từng bước.
        if demand.gpu > 0 || item == Item::Frame {
            log::push(log::Step::Grant(item), total, max);
        }
    }
}

#[cfg(test)]
use super::retained::policy::{Mutation, mutated};

/// Nhật ký nhận chỗ của luồng này (chỉ test): thứ tự thả `R` / nhận / bỏ, và đỉnh tổng GPU.
#[cfg(test)]
pub(crate) mod log {
    use std::cell::RefCell;

    use super::Item;

    /// Một bước trong nhật ký.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum Step {
        /// `R` bị thả (trần cứng).
        Shed,
        /// Bước được nhận (chỉ bước cấp GPU cố định, và kiểm cuối `Frame`).
        Grant(Item),
        /// Bước bị bỏ vì thiếu chỗ.
        Deny(Item),
    }

    /// Nhật ký của một lần ghi.
    #[derive(Debug, Default, Clone)]
    pub(crate) struct Log {
        /// Các bước theo thứ tự, kèm tổng GPU sau bước (0 cho `Shed`/`Deny`) và trần lúc đó.
        pub(crate) steps: Vec<(Step, u64, u64)>,
        /// Tổng GPU lớn nhất sau một bước được nhận khi `R` còn giữ, và trần lúc đó.
        pub(crate) peak_with_scene: Option<(u64, u64)>,
        /// Số bước được nhận mà tổng GPU sau bước vượt trần.
        pub(crate) over: u64,
    }

    impl Log {
        /// Vị trí đầu tiên của bước khớp `pred`.
        pub(crate) fn first(&self, pred: impl Fn(Step) -> bool) -> Option<usize> {
            self.steps.iter().position(|&(s, _, _)| pred(s))
        }

        /// Số bước khớp `pred`.
        pub(crate) fn count(&self, pred: impl Fn(Step) -> bool) -> usize {
            self.steps.iter().filter(|&&(s, _, _)| pred(s)).count()
        }
    }

    thread_local! {
        static LOG: RefCell<Option<Log>> = const { RefCell::new(None) };
    }

    /// Bắt đầu ghi (xoá nhật ký cũ) trên luồng này.
    pub(crate) fn start() {
        LOG.with(|l| *l.borrow_mut() = Some(Log::default()));
    }

    /// Dừng ghi và trả nhật ký.
    pub(crate) fn take() -> Log {
        LOG.with(|l| l.borrow_mut().take()).unwrap_or_default()
    }

    pub(super) fn push(step: Step, total: u64, max: u64) {
        LOG.with(|l| {
            if let Some(log) = l.borrow_mut().as_mut() {
                log.steps.push((step, total, max));
            }
        });
    }

    pub(super) fn peak(total: u64, with_scene: bool, max: u64) {
        LOG.with(|l| {
            if let Some(log) = l.borrow_mut().as_mut() {
                if total > max {
                    log.over += 1;
                }
                if with_scene && log.peak_with_scene.is_none_or(|(p, _)| total > p) {
                    log.peak_with_scene = Some((total, max));
                }
            }
        });
    }
}

#[cfg(test)]
mod tests;
