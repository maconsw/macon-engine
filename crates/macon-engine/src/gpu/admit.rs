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
//! Ngoại lệ: `R` được giữ cho pass đọc cảnh (tấm nền) của khung đang dựng thì không bị thả. Bước chỉ vừa khi thả `R` bị từ
//! chối, thứ giữ `R` ghi nhận, và cả khung được dựng lại một lần không có `R` ([`SceneHolder::keep_scene`]).
//!
//! Ô rảnh của pool đứng TRƯỚC `R` trong thang, ở mọi mức MSAA: attachment nhiều mẫu rảnh của khung trước, rồi ô rảnh khác
//! (texture viewport), rồi `R`, rồi mới bỏ nội dung. Không bước nào bị bỏ, và `R` không bị thả, vì ô rảnh. Khi một bước
//! thiếu chỗ GPU (tính cả `R`), phiên thả từng bậc ([`Admit::reclaim`]), tính lại chỗ rồi xét bước như trên. Bước vừa chỗ
//! không hỏi pool. Phép chọn số mẫu của khung KHÔNG đi qua đây (`gpu/samples.rs`).
//!
//! Phép tính thuần nằm ở [`Accounting::admission`]; ở đây là phần hành động (thả `R`) và nhật ký test.
//! Mọi nơi kiểm chỗ trong lúc vẽ (hình, glyph, atlas màu, texture viewport, đích offscreen, texture của ứng
//! dụng, kiểm cuối sau khi dựng) đi qua đây; không còn phép kiểm riêng.
//!
//! Nhánh "`R` vắng" (cờ tắt: luôn vậy). Không có `R` thì không có gì để thả và phép nhận chỗ chỉ còn là phép
//! so trước E-D3: chỗ instance `(gpu, cpu)` tính MỘT lần lúc mở phiên ([`Accounting::headroom_split`]), mỗi
//! bước so nhu cầu với chỗ đó; không đọc `R`, không gọi [`Accounting::admission`]. `R` chỉ được cấp sau khi
//! dựng xong (bộ chọn đường), nên vắng lúc bắt đầu khung là vắng suốt lúc dựng: bộ vẽ đọc `R` một lần mỗi
//! khung và mở phiên bằng [`Admit::absent`]. Bộ đếm [`probe`] (chỉ test) chứng minh điều đó bằng số lần
//! gọi, không bằng đồng hồ.

use crate::resource::{Accounting, Admission, Demand};

/// Byte `R` của `scene`: lần đọc trạng thái `R` để QUYẾT ĐỊNH (mở phiên, sau khi thả, đầu khung); đếm ở
/// [`probe`] khi test. Báo cáo (`ResourceStats`, `FrameStats`) đọc thẳng, không qua đây.
#[inline]
pub(crate) fn scene_bytes<S: SceneHolder>(scene: &S) -> u64 {
    #[cfg(test)]
    probe::note_read();
    scene.scene_bytes()
}

/// Thứ giữ `R` (bộ vẽ: [`super::retained::Retained`]; test CPU: giả).
pub(crate) trait SceneHolder {
    /// Byte `R` đang giữ (0 khi không có).
    fn scene_bytes(&self) -> u64;
    /// Thả `R` vì trần cứng (`SceneEvent::HardBudget`): thả texture, trả byte về sổ.
    fn shed_scene(&mut self);
    /// `R` đang được giữ cho pass đọc cảnh của khung đang dựng (ADR 0015 QĐ-4 bước 3): không thả, và ghi nhận rằng một bước
    /// thiếu chỗ vì nó. Chỉ gọi khi phép nhận chỗ định thả `R`.
    fn keep_scene(&mut self) -> bool {
        false
    }
    /// Thả bậc ô rảnh kế tiếp của pool (attachment nhiều mẫu rảnh, rồi ô rảnh khác); trả số byte đã thả, vốn nằm trong phần giữ của phiên. 0: không còn gì để thả.
    fn shed_idle(&mut self) -> u64;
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
    /// Lưới 3D của ứng dụng.
    AppMesh,
    /// Kiểm cuối sau khi dựng instance (trước khi encode và tạo buffer instance GPU).
    Frame,
    /// Attachment nhiều mẫu của khung, do phép chọn số mẫu cấp (chỉ nhật ký test: nó không qua phép nhận chỗ này).
    #[cfg(test)]
    Attachment,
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
    /// Chỗ instance còn lại `(gpu, cpu)` không tính `R` ([`Accounting::headroom_split`] của `held`,
    /// `used_here`), `None` khi phần đã có (không nhu cầu) đã vượt trần: tính lúc mở phiên và sau mỗi lần
    /// nhận thứ cấp GPU; nhánh "`R` vắng" so với nó.
    room: Option<(u64, u64)>,
    /// Không còn ô rảnh nào để thả: không hỏi lại trong phiên (ô chỉ chuyển rảnh ở cuối khung).
    exhausted: bool,
}

/// Chỗ của phiên (xem [`Admit::room`]): `None` khi phần đã có vượt trần (kể cả nhu cầu 0 cũng không vừa).
fn session_room(acct: &Accounting, held: u64, used_here: u64) -> Option<(u64, u64)> {
    acct.fits(held, used_here, Demand::default())
        .then(|| acct.headroom_split(held, used_here))
}

impl<'a, S: SceneHolder> Admit<'a, S> {
    /// Mở phiên, đọc byte `R` một lần.
    pub(crate) fn new(acct: &'a Accounting, scene: &'a mut S, held: u64, used_here: u64) -> Self {
        let scene_now = scene_bytes(scene);
        Self::open(acct, scene, held, used_here, scene_now)
    }

    /// Mở phiên khi người gọi đã biết `R` vắng (đọc một lần đầu khung, xem tài liệu module): không đọc `R`.
    pub(crate) fn absent(
        acct: &'a Accounting,
        scene: &'a mut S,
        held: u64,
        used_here: u64,
    ) -> Self {
        debug_assert_eq!(scene.scene_bytes(), 0, "phiên `R` vắng mà `R` còn giữ");
        Self::open(acct, scene, held, used_here, 0)
    }

    fn open(acct: &'a Accounting, scene: &'a mut S, held: u64, used_here: u64, now: u64) -> Self {
        Self {
            acct,
            scene,
            held,
            used_here,
            scene_now: now,
            room: session_room(acct, held, used_here),
            exhausted: false,
        }
    }

    /// Thiếu chỗ GPU cho `demand` (tính cả `R`) ⇒ thả ô rảnh của pool từng bậc tới khi đủ hoặc hết, tính lại chỗ.
    /// `true`: có thứ được thả, người gọi xét lại. Gọi TRƯỚC khi cắt chuỗi chữ dài theo [`Admit::room`]; [`Admit::admit`]
    /// tự gọi trước khi bỏ bước hay thả `R`. Chỉ thiếu CPU: không thả (không giúp gì).
    pub(crate) fn reclaim(&mut self, demand: Demand) -> bool {
        let mut released = false;
        while !self.exhausted
            && self
                .acct
                .gpu_short(self.held, self.scene_now, self.used_here, demand)
        {
            let freed = self.scene.shed_idle();
            if freed == 0 {
                self.exhausted = true;
                break;
            }
            debug_assert!(freed <= self.held, "ô rảnh nằm ngoài phần giữ");
            self.held = self.held.saturating_sub(freed);
            released = true;
            #[cfg(test)]
            log::push(log::Step::ReleaseIdle, 0, self.acct.budget.max_gpu_bytes);
        }
        if released {
            self.room = session_room(self.acct, self.held, self.used_here);
        }
        released
    }

    /// Nhu cầu vừa chỗ của phiên khi `R` vắng.
    #[inline]
    fn fits_room(&self, demand: Demand) -> bool {
        self.room.is_some_and(|(gpu_room, cpu_room)| {
            demand.instance.saturating_add(demand.gpu) <= gpu_room && demand.instance <= cpu_room
        })
    }

    /// Byte instance tối đa còn có thể vừa (không tính `R`), `(gpu, cpu)`: để cắt trước chuỗi chữ dài.
    pub(crate) fn room(&self) -> (u64, u64) {
        self.room.unwrap_or((0, 0))
    }

    /// Xin chỗ cho `demand` (xem tài liệu module). `true`: làm được (nếu cần, `R` đã được thả TRƯỚC);
    /// `false`: bỏ bước này (nếu `R` góp vào phần thiếu GPU, `R` đã được thả TRƯỚC).
    #[inline]
    pub(crate) fn admit(&mut self, item: Item, demand: Demand) -> bool {
        #[cfg(test)]
        let absent = self.scene_now == 0 && !mutated(Mutation::AbsentUsesAdmission);
        #[cfg(not(test))]
        let absent = self.scene_now == 0;
        if absent {
            // Nhánh "`R` vắng": phép so trước E-D3 (instance và thứ cấp GPU vừa chỗ GPU, instance vừa chỗ
            // CPU). Trùng `admission(held, 0, ..) == Fits` khi các tổng không tràn `u64` (test
            // `absent_branch_matches_the_admission`).
            let ok = self.fits_room(demand) || (self.reclaim(demand) && self.fits_room(demand));
            #[cfg(test)]
            self.observe(item, demand, ok);
            #[cfg(not(test))]
            let _ = item;
            if ok && demand.gpu > 0 {
                self.grant_gpu(demand.gpu);
            }
            return ok;
        }
        self.admit_with_scene(item, demand)
    }

    /// Nhận thứ cấp `gpu` byte GPU cố định (atlas màu, texture): cộng vào phần giữ, tính lại chỗ.
    fn grant_gpu(&mut self, gpu: u64) {
        self.held = self.held.saturating_add(gpu);
        self.room = session_room(self.acct, self.held, self.used_here);
    }

    /// Phép nhận chỗ đầy đủ với phần giữ và `R` hiện tại, kèm byte `R` thả được.
    fn verdict(&self, demand: Demand) -> (Admission, u64) {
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
        (verdict, scene_free)
    }

    /// [`Admit::admit`] khi `R` đang giữ: phép nhận chỗ đầy đủ; thiếu chỗ thì thả ô rảnh rồi xét lại, sau đó
    /// mới tới `R`.
    fn admit_with_scene(&mut self, item: Item, demand: Demand) -> bool {
        let (mut verdict, mut scene_free) = self.verdict(demand);
        if verdict != Admission::Fits && self.reclaim(demand) {
            (verdict, scene_free) = self.verdict(demand);
        }
        let (ok, shed) = match verdict {
            Admission::Fits => (true, false),
            Admission::FitsAfterShed => (true, true),
            Admission::NoFit { scene_short } => (false, scene_short && scene_free > 0),
        };
        let kept = shed && self.scene.keep_scene();
        let (ok, shed) = (ok && !kept, shed && !kept);
        #[cfg(test)]
        let shed = shed
            && !if ok {
                mutated(Mutation::AdmitAfterCreate)
            } else {
                mutated(Mutation::ShedAfterDeny)
            };
        if shed {
            self.scene.shed_scene();
            self.scene_now = scene_bytes::<S>(self.scene);
            #[cfg(test)]
            log::push(log::Step::Shed, 0, self.acct.budget.max_gpu_bytes);
        }
        #[cfg(test)]
        self.observe(item, demand, ok);
        #[cfg(not(test))]
        let _ = item;
        if ok && demand.gpu > 0 {
            self.grant_gpu(demand.gpu);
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

/// Nhật ký test: attachment nhiều mẫu vừa cấp, `total` là tổng GPU thật sau bước đó.
#[cfg(test)]
pub(super) fn note_attachment(total: u64, max: u64) {
    log::peak(total, false, max);
    log::push(log::Step::Grant(Item::Attachment), total, max);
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
        /// Một bậc ô rảnh của pool bị thả (trước `R`).
        ReleaseIdle,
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

/// Bộ đếm khối lượng việc tất định của luồng này (chỉ test): số lần đọc `R` để quyết định ([`scene_bytes`])
/// và số lần gọi [`Accounting::admission`]. Bằng chứng "cờ tắt không làm thêm việc mỗi hình/glyph/lớp" không
/// phụ thuộc nhiễu của máy đo.
#[cfg(test)]
pub(crate) mod probe {
    use std::cell::Cell;

    thread_local! {
        static SCENE_READS: Cell<u64> = const { Cell::new(0) };
    }

    pub(super) fn note_read() {
        SCENE_READS.with(|n| n.set(n.get() + 1));
    }

    /// Số đếm cộng dồn tới lúc gọi; người đọc lấy hiệu giữa hai lần.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) struct Work {
        /// Lần đọc byte `R` để quyết định.
        pub(crate) scene_reads: u64,
        /// Lần gọi `Accounting::admission`.
        pub(crate) admissions: u64,
    }

    impl Work {
        pub(crate) fn now() -> Self {
            Self {
                scene_reads: SCENE_READS.with(Cell::get),
                admissions: crate::resource::admission_calls(),
            }
        }

        /// Việc đã làm từ `earlier` tới nay.
        pub(crate) fn since(earlier: Self) -> Self {
            let now = Self::now();
            Self {
                scene_reads: now.scene_reads - earlier.scene_reads,
                admissions: now.admissions - earlier.admissions,
            }
        }
    }
}

#[cfg(test)]
mod attachment_tests;
#[cfg(test)]
mod tests;
