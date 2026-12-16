//! Test của sổ pool target: mỗi dòng của bảng trạng thái 4.2 (WP-RT1) một test, bất biến P-1…P-11 trên ca cố
//! định, và cài đặt `Quota` cho `CacheLink`.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use super::book::*;
use crate::memory::{CacheDesc, CacheKind, CacheLink, MemoryLedger};
use crate::time::Instant;

/// Trạng thái của sổ hạn mức giả: cấp khi `!deny && held + bytes ≤ quota`.
#[derive(Debug, Default)]
struct QuotaState {
    quota: u64,
    held: u64,
    deny: bool,
    /// Lần `report` gần nhất: `(held, entries)`.
    reported: Option<(u64, u64)>,
}

/// Sổ hạn mức giả, chia sẻ với test để đọc và đổi giữa các thao tác.
#[derive(Debug, Clone, Default)]
struct FakeQuota(Rc<RefCell<QuotaState>>);

impl FakeQuota {
    fn with_quota(quota: u64) -> Self {
        let fake = Self::default();
        fake.0.borrow_mut().quota = quota;
        fake
    }
    fn held(&self) -> u64 {
        self.0.borrow().held
    }
    fn set_quota(&self, quota: u64) {
        self.0.borrow_mut().quota = quota;
    }
    fn set_deny(&self, deny: bool) {
        self.0.borrow_mut().deny = deny;
    }
    fn reported(&self) -> Option<(u64, u64)> {
        self.0.borrow().reported
    }
}

impl Quota for FakeQuota {
    fn quota(&self) -> u64 {
        self.0.borrow().quota
    }
    fn try_reserve(&mut self, bytes: u64) -> bool {
        let mut s = self.0.borrow_mut();
        let ok = !s.deny && s.held.checked_add(bytes).is_some_and(|h| h <= s.quota);
        if ok {
            s.held += bytes;
        }
        ok
    }
    fn release(&mut self, bytes: u64) {
        let mut s = self.0.borrow_mut();
        s.held = s
            .held
            .checked_sub(bytes)
            .expect("trả nhiều hơn đã đặt trước");
    }
    fn report(&mut self, held: u64, entries: u64) {
        self.0.borrow_mut().reported = Some((held, entries));
    }
}

const A: TargetDesc = TargetDesc::viewport((20, 20));
const B: TargetDesc = TargetDesc::viewport((24, 20));
const MS: u64 = 1_000_000;

/// Đồng hồ giả: mốc gốc cố định, thời điểm = gốc + `ms`.
struct Clock(Instant);

impl Clock {
    fn new() -> Self {
        Self(Instant::now())
    }
    fn at(&self, ms: u64) -> Instant {
        self.0 + Duration::from_nanos(ms * MS)
    }
}

fn new_book(policy: IdlePolicy, quota: Option<&FakeQuota>) -> PoolBook<FakeQuota> {
    let mut book = PoolBook::new(policy);
    if let Some(quota) = quota {
        book.attach(quota.clone());
    }
    book
}

/// `end_frame` lúc `t`; trả kết quả và số lần nguồn thời gian bị gọi.
fn end(book: &mut PoolBook<FakeQuota>, t: Instant, pins: FramePins) -> (FrameEnd, u32) {
    let mut reads = 0;
    let out = book.end_frame(
        || {
            reads += 1;
            t
        },
        pins,
    );
    (out, reads)
}

/// `fit_to_quota` lúc `t`; trả số lần nguồn thời gian bị gọi.
fn fit(book: &mut PoolBook<FakeQuota>, t: Instant, pins: &FramePins) -> u32 {
    let mut reads = 0;
    book.fit_to_quota(pins, || {
        reads += 1;
        t
    });
    reads
}

/// Một khung: cấp lần lượt `descs` (loại `Viewport`), rồi `end_frame` lúc `t`. Trả các ô đã cấp.
fn frame(book: &mut PoolBook<FakeQuota>, t: Instant, descs: &[TargetDesc]) -> Vec<Acquired> {
    book.begin_frame();
    let mut pins = FramePins::default();
    let got = descs
        .iter()
        .map(|d| book.acquire(*d, TargetKind::Viewport, &mut pins))
        .collect();
    end(book, t, pins);
    got
}

fn state(book: &PoolBook<FakeQuota>, slot: PoolSlot) -> Option<SlotState> {
    book.slot(slot).map(|s| s.state)
}

fn idle(n: u32, since: Instant, reserved: bool) -> Option<SlotState> {
    Some(SlotState::Idle {
        idle: n,
        since,
        reserved,
    })
}

// ------------------------------------------------------------------------------------------------ S0

#[test]
fn s0_acquire_creates_an_in_use_slot_and_pins_it() {
    let mut book = new_book(IdlePolicy::ADR, None);
    book.begin_frame();
    let mut pins = FramePins::default();
    let got = book.acquire(A, TargetKind::Viewport, &mut pins);
    assert_eq!(
        got,
        Acquired {
            slot: PoolSlot(0),
            created: true
        }
    );
    assert_eq!(
        state(&book, got.slot),
        Some(SlotState::InUse { reserved: false })
    );
    assert!(pins.contains(got.slot));
    assert_eq!((book.created(), book.viewport_created()), (1, 1));
    // Loại khác `Viewport`: `targets_created` tăng, `viewport_textures_created` không.
    book.acquire(B, TargetKind::Scene, &mut pins);
    assert_eq!((book.created(), book.viewport_created()), (2, 1));
    assert_eq!(book.transient_count(TargetKind::Viewport), 1);
    assert_eq!(book.transient_count(TargetKind::Scene), 1);
}

#[test]
fn s0_end_frame_does_not_read_the_clock() {
    let clock = Clock::new();
    let mut book = new_book(IdlePolicy::ADR, Some(&FakeQuota::with_quota(1 << 20)));
    book.begin_frame();
    assert_eq!(end(&mut book, clock.at(0), FramePins::default()).1, 0);
    // Chỉ có ô bền (`R`): vẫn không có ô tạm.
    book.ensure_persistent(TargetOwner::Scene, TargetDesc::scene((32, 32)));
    book.begin_frame();
    assert_eq!(end(&mut book, clock.at(5), FramePins::default()).1, 0);
    assert_eq!(book.slot_count(), 1);
}

#[test]
fn s0_fit_to_quota_does_not_read_the_clock() {
    let quota = FakeQuota::with_quota(1 << 20);
    let mut book = new_book(IdlePolicy::ADR, Some(&quota));
    assert_eq!(fit(&mut book, Clock::new().at(0), &FramePins::EMPTY), 0);
    assert_eq!(quota.reported(), Some((0, 0)));
}

#[test]
fn s0_ensure_persistent_creates_a_slot() {
    let mut book = new_book(IdlePolicy::ADR, None);
    let desc = TargetDesc::scene((32, 16));
    let got = book.ensure_persistent(TargetOwner::Scene, desc);
    assert!(got.created);
    assert_eq!(
        state(&book, got.slot),
        Some(SlotState::Persistent(TargetOwner::Scene))
    );
    assert_eq!(book.slot(got.slot).map(|s| s.kind), Some(TargetKind::Scene));
    assert_eq!(book.persistent(TargetOwner::Scene), Some(got.slot));
    assert_eq!((book.created(), book.viewport_created()), (1, 0));
    assert_eq!(book.bytes_of(TargetOwner::Scene), 32 * 16 * 4);
    assert_eq!(book.bytes_transient(), 0);
}

#[test]
fn s0_other_events_change_nothing() {
    let mut book = new_book(IdlePolicy::ADR, None);
    book.release_idle(&FramePins::EMPTY);
    assert_eq!(
        book.drop_persistent(TargetOwner::Scene, &FramePins::EMPTY),
        DropOutcome::Absent
    );
    book.attach(FakeQuota::with_quota(0));
    assert_eq!((book.slot_count(), book.created(), book.bytes()), (0, 0, 0));
}

// ------------------------------------------------------------------------------------------------ S1

#[test]
fn s1_is_not_a_candidate() {
    let mut book = new_book(IdlePolicy::ADR, None);
    book.begin_frame();
    let mut pins = FramePins::default();
    let a = book.acquire(A, TargetKind::Viewport, &mut pins);
    let b = book.acquire(A, TargetKind::Viewport, &mut pins);
    assert_ne!(a.slot, b.slot);
    assert!(b.created);
}

#[test]
fn s1_end_frame_reserves_or_drops() {
    let clock = Clock::new();
    // Cấp được: `Idle { 0, since: t, reserved: true }`.
    let quota = FakeQuota::with_quota(1 << 20);
    let mut book = new_book(IdlePolicy::ADR, Some(&quota));
    let got = frame(&mut book, clock.at(7), &[A]);
    assert_eq!(state(&book, got[0].slot), idle(0, clock.at(7), true));
    assert_eq!(quota.held(), A.bytes());
    assert_eq!(quota.reported(), Some((A.bytes(), 1)));
    // Bị từ chối: thả.
    let quota = FakeQuota::with_quota(1 << 20);
    quota.set_deny(true);
    let mut book = new_book(IdlePolicy::ADR, Some(&quota));
    frame(&mut book, clock.at(7), &[A]);
    assert_eq!((book.slot_count(), quota.held()), (0, 0));
    // Không gắn sổ: giữ, `reserved = false`.
    let mut book = new_book(IdlePolicy::ADR, None);
    let got = frame(&mut book, clock.at(7), &[A]);
    assert_eq!(state(&book, got[0].slot), idle(0, clock.at(7), false));
    assert_eq!(book.held(), 0);
}

#[test]
fn s1_survives_eviction_mid_frame() {
    let clock = Clock::new();
    let quota = FakeQuota::with_quota(1 << 20);
    let mut book = new_book(IdlePolicy::ADR, Some(&quota));
    book.begin_frame();
    let mut pins = FramePins::default();
    let got = book.acquire(A, TargetKind::Viewport, &mut pins);
    book.release_idle(&pins);
    quota.set_quota(0);
    assert_eq!(fit(&mut book, clock.at(1), &pins), 0);
    assert_eq!(
        state(&book, got.slot),
        Some(SlotState::InUse { reserved: false })
    );
}

#[test]
fn s1_s2_ignore_persistent_events() {
    let mut book = new_book(IdlePolicy::ADR, None);
    book.begin_frame();
    let mut pins = FramePins::default();
    let got = book.acquire(A, TargetKind::Viewport, &mut pins);
    book.ensure_persistent(TargetOwner::Scene, TargetDesc::scene(A.size));
    book.drop_persistent(TargetOwner::Scene, &pins);
    assert_eq!(
        state(&book, got.slot),
        Some(SlotState::InUse { reserved: false })
    );
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "attach chỉ gọi ngoài khung")]
fn s1_attach_in_frame_is_a_programming_error() {
    let mut book = new_book(IdlePolicy::ADR, None);
    book.begin_frame();
    book.attach(FakeQuota::default());
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "acquire chỉ gọi trong khung")]
fn acquire_outside_a_frame_is_a_programming_error() {
    let mut book = new_book(IdlePolicy::ADR, None);
    book.acquire(A, TargetKind::Viewport, &mut FramePins::default());
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "end_frame không có begin_frame")]
fn end_frame_twice_is_a_programming_error() {
    let mut book = new_book(IdlePolicy::ADR, None);
    book.begin_frame();
    book.end_frame(Instant::now, FramePins::default());
    book.end_frame(Instant::now, FramePins::default());
}

// ------------------------------------------------------------------------------------------------ S2

/// Sổ có ô A `Idle{reserved}` từ khung trước, và khung mới đã cấp lại A (S2).
fn s2_fixture(clock: &Clock, quota: &FakeQuota) -> (PoolBook<FakeQuota>, FramePins, PoolSlot) {
    let mut book = new_book(IdlePolicy::ADR, Some(quota));
    frame(&mut book, clock.at(0), &[A]);
    book.begin_frame();
    let mut pins = FramePins::default();
    let got = book.acquire(A, TargetKind::Viewport, &mut pins);
    assert!(!got.created);
    (book, pins, got.slot)
}

#[test]
fn s2_is_not_a_candidate() {
    let clock = Clock::new();
    let quota = FakeQuota::with_quota(1 << 20);
    let (mut book, mut pins, slot) = s2_fixture(&clock, &quota);
    assert_eq!(
        state(&book, slot),
        Some(SlotState::InUse { reserved: true })
    );
    let again = book.acquire(A, TargetKind::Viewport, &mut pins);
    assert!(again.created);
}

#[test]
fn s2_end_frame_measures_debt_then_settles() {
    let clock = Clock::new();
    let quota = FakeQuota::with_quota(1 << 20);
    let (mut book, mut pins, slot) = s2_fixture(&clock, &quota);
    // Thêm ô B rảnh (không dùng khung này): phần vượt hạn mức trả được bằng B trước.
    book.acquire(B, TargetKind::Viewport, &mut pins);
    let (out, _) = end(&mut book, clock.at(16), pins);
    assert_eq!(out.debt, 0);
    assert_eq!(quota.held(), A.bytes() + B.bytes());
    // Khung kế: cấp lại A (S2), hạn mức giảm giữa khung xuống dưới byte của A.
    book.begin_frame();
    let mut pins = FramePins::default();
    let a = book.acquire(A, TargetKind::Viewport, &mut pins);
    assert_eq!(a.slot, slot);
    quota.set_quota(A.bytes() / 2);
    let (out, reads) = end(&mut book, clock.at(32), pins);
    // Vượt A + B − A/2; trả được B (rảnh) nên nợ là phần nằm ở A (bị pin): A − A/2.
    assert_eq!(out.debt, A.bytes() - A.bytes() / 2);
    assert_eq!(reads, 1);
    // Đã trả ở bước 3: không còn gì vượt hạn mức (D-1).
    assert!(quota.held() <= A.bytes() / 2);
    assert_eq!(book.slot_count(), 0);
}

#[test]
fn s2_survives_release_idle() {
    let clock = Clock::new();
    let quota = FakeQuota::with_quota(1 << 20);
    let (mut book, pins, slot) = s2_fixture(&clock, &quota);
    book.release_idle(&pins);
    quota.set_quota(0);
    fit(&mut book, clock.at(1), &pins);
    assert_eq!(
        state(&book, slot),
        Some(SlotState::InUse { reserved: true })
    );
    assert_eq!(quota.held(), A.bytes());
}

// ------------------------------------------------------------------------------------------------ S3

#[test]
fn acquire_matches_the_full_key() {
    let clock = Clock::new();
    let mut book = new_book(IdlePolicy::ADR, None);
    frame(&mut book, clock.at(0), &[A]);
    // Cùng cỡ, khác usage hoặc số mẫu: không dùng lại.
    let other_usage = TargetDesc {
        usage: A.usage.union(TargetUsage::COPY_SRC),
        ..A
    };
    let other_samples = TargetDesc { samples: 4, ..A };
    let got = frame(&mut book, clock.at(16), &[other_usage, other_samples, A]);
    assert_eq!(
        got.iter().map(|g| g.created).collect::<Vec<_>>(),
        [true, true, false]
    );
    assert_eq!(book.created(), 3);
}

#[test]
fn acquire_prefers_the_least_idle_then_the_lowest_slot() {
    let clock = Clock::new();
    let mut book = new_book(IdlePolicy::ADR, None);
    // Khung 0: ba ô A (0, 1, 2). Khung 1: dùng lại ô 0 và ô 1 ⇒ ô 2 có idle 1, ô 0 và 1 có idle 0.
    frame(&mut book, clock.at(0), &[A, A, A]);
    let got = frame(&mut book, clock.at(16), &[A, A]);
    assert_eq!((got[0].slot, got[1].slot), (PoolSlot(0), PoolSlot(1)));
    assert_eq!(state(&book, PoolSlot(2)), idle(1, clock.at(0), false));
    // Khung 2: idle nhỏ nhất trước (ô 0, 1), rồi ô 2.
    let got = frame(&mut book, clock.at(32), &[A, A, A]);
    let slots: Vec<_> = got.iter().map(|g| g.slot).collect();
    assert_eq!(slots, [PoolSlot(0), PoolSlot(1), PoolSlot(2)]);
    // Ô cùng khoá có `idle` không giảm theo chỉ số (ô mới chỉ tạo khi mọi ô cùng khoá đang dùng), nên khoá
    // `idle` chọn cùng ô với khoá chỉ số; nó giữ thứ tự tất định cho mô hình (4.4).
}

#[test]
fn s3_acquire_with_another_key_leaves_it_alone() {
    let clock = Clock::new();
    let mut book = new_book(IdlePolicy::ADR, None);
    frame(&mut book, clock.at(0), &[A]);
    book.begin_frame();
    let mut pins = FramePins::default();
    book.acquire(B, TargetKind::Viewport, &mut pins);
    assert_eq!(state(&book, PoolSlot(0)), idle(0, clock.at(0), false));
}

#[test]
fn s3_unused_slot_ages_keeps_since_and_drops_after_n_idle() {
    let clock = Clock::new();
    let quota = FakeQuota::with_quota(1 << 20);
    let mut book = new_book(IdlePolicy::ADR, Some(&quota));
    frame(&mut book, clock.at(0), &[A]);
    for (n, t) in [(1, 16), (2, 32)] {
        frame(&mut book, clock.at(t), &[]);
        assert_eq!(state(&book, PoolSlot(0)), idle(n, clock.at(0), true));
    }
    frame(&mut book, clock.at(48), &[]);
    assert_eq!((book.slot_count(), quota.held()), (0, 0));
}

#[test]
fn idle_entries_expire_after_t_idle() {
    let clock = Clock::new();
    let mut book = new_book(IdlePolicy::ADR, None);
    frame(&mut book, clock.at(0), &[A]);
    // Tuổi 999 ms < T_IDLE: giữ. Tuổi đúng T_IDLE: thả (≥).
    frame(&mut book, clock.at(999), &[]);
    assert_eq!(book.slot_count(), 1);
    frame(&mut book, clock.at(1000), &[]);
    assert_eq!(book.slot_count(), 0);
}

#[test]
fn s3_fit_to_quota_drops_expired_slots_without_aging_the_rest() {
    let clock = Clock::new();
    let quota = FakeQuota::with_quota(1 << 20);
    let mut book = new_book(IdlePolicy::ADR, Some(&quota));
    frame(&mut book, clock.at(0), &[A]);
    frame(&mut book, clock.at(600), &[B]);
    // Lúc 1,2 s: A tuổi 1,2 s (thả), B tuổi 0,6 s (giữ, idle không đổi).
    assert_eq!(fit(&mut book, clock.at(1200), &FramePins::EMPTY), 1);
    assert_eq!(book.slot(PoolSlot(0)), None);
    assert_eq!(state(&book, PoolSlot(1)), idle(0, clock.at(600), true));
    assert_eq!(quota.held(), B.bytes());
    assert_eq!(quota.reported(), Some((B.bytes(), 1)));
}

#[test]
fn s3_trim_drops_most_idle_then_highest_slot() {
    let clock = Clock::new();
    let quota = FakeQuota::with_quota(1 << 20);
    let mut book = new_book(IdlePolicy::ADR, Some(&quota));
    let c = TargetDesc::viewport((16, 20));
    let d = TargetDesc::viewport((12, 20));
    // Ô 0 = A (idle 2), ô 1 = B và ô 2 = C (idle 1, cùng since), ô 3 = D (idle 0).
    frame(&mut book, clock.at(0), &[A]);
    frame(&mut book, clock.at(16), &[B, c]);
    frame(&mut book, clock.at(32), &[d]);
    let order = |book: &PoolBook<FakeQuota>| {
        (0..4)
            .map(|i| book.slot(PoolSlot(i)).is_some())
            .collect::<Vec<_>>()
    };
    assert_eq!(order(&book), [true, true, true, true]);
    let total = A.bytes() + B.bytes() + c.bytes() + d.bytes();
    // Thiếu 1 byte: thả A (idle lớn nhất).
    quota.set_quota(total - 1);
    fit(&mut book, clock.at(40), &FramePins::EMPTY);
    assert_eq!(order(&book), [false, true, true, true]);
    // Thiếu thêm: B và C cùng idle, cùng since ⇒ chỉ số lớn (C) trước.
    quota.set_quota(total - A.bytes() - 1);
    fit(&mut book, clock.at(40), &FramePins::EMPTY);
    assert_eq!(order(&book), [false, true, false, true]);
    // Hai ô cùng idle luôn chuyển rảnh ở cùng một `end_frame`, nên cùng `since`: khoá `since` của thứ tự cắt
    // (3.2 bước 3) không bao giờ phân định một mình; nó chỉ để thứ tự tất định.
}

#[test]
fn s3_release_idle_drops_it() {
    let clock = Clock::new();
    let quota = FakeQuota::with_quota(1 << 20);
    let mut book = new_book(IdlePolicy::ADR, Some(&quota));
    frame(&mut book, clock.at(0), &[A]);
    book.release_idle(&FramePins::EMPTY);
    assert_eq!((book.slot_count(), quota.held()), (1, 0));
    assert_eq!(book.slot(PoolSlot(0)), None);
}

#[test]
fn s3_s4_attach_drops_them() {
    let clock = Clock::new();
    let old = FakeQuota::with_quota(1 << 20);
    let mut book = new_book(IdlePolicy::ADR, Some(&old));
    frame(&mut book, clock.at(0), &[A]);
    book.ensure_persistent(TargetOwner::Scene, TargetDesc::scene((8, 8)));
    let new = FakeQuota::with_quota(1 << 20);
    book.attach(new.clone());
    assert_eq!(old.held(), 0);
    assert_eq!(book.bytes(), 0);
    assert_eq!(book.persistent(TargetOwner::Scene), None);
    assert_eq!(new.reported(), Some((0, 0)));
}

#[test]
fn s3_ignores_persistent_events() {
    let clock = Clock::new();
    let mut book = new_book(IdlePolicy::ADR, None);
    frame(&mut book, clock.at(0), &[A]);
    book.ensure_persistent(TargetOwner::Scene, A);
    book.drop_persistent(TargetOwner::Scene, &FramePins::EMPTY);
    assert_eq!(state(&book, PoolSlot(0)), idle(0, clock.at(0), false));
}

#[test]
fn s3_stalled_or_backward_clock_still_drops_by_n_idle() {
    let clock = Clock::new();
    let mut book = new_book(IdlePolicy::ADR, None);
    frame(&mut book, clock.at(5000), &[A]);
    // Đứng (`t = since`) rồi lùi (`t < since`, lùi quá `T_IDLE`): tuổi 0, nhưng idle vẫn tăng.
    frame(&mut book, clock.at(5000), &[]);
    assert_eq!(state(&book, PoolSlot(0)), idle(1, clock.at(5000), false));
    frame(&mut book, clock.at(100), &[]);
    assert_eq!(state(&book, PoolSlot(0)), idle(2, clock.at(5000), false));
    frame(&mut book, clock.at(0), &[]);
    assert_eq!(book.slot_count(), 0);
}

// ------------------------------------------------------------------------------------------------ S4

#[test]
fn persistent_is_never_lent() {
    let mut book = new_book(IdlePolicy::ADR, None);
    let scene = book.ensure_persistent(TargetOwner::Scene, A);
    book.begin_frame();
    let mut pins = FramePins::default();
    let got = book.acquire(A, TargetKind::Viewport, &mut pins);
    assert!(got.created);
    assert_ne!(got.slot, scene.slot);
    assert_eq!(
        state(&book, scene.slot),
        Some(SlotState::Persistent(TargetOwner::Scene))
    );
}

#[test]
fn s4_is_untouched_by_pool_events() {
    let clock = Clock::new();
    let quota = FakeQuota::with_quota(0);
    let mut book = new_book(IdlePolicy::ADR, Some(&quota));
    let scene = book.ensure_persistent(TargetOwner::Scene, TargetDesc::scene((8, 8)));
    for t in [0, 2000, 4000] {
        frame(&mut book, clock.at(t), &[]);
    }
    assert_eq!(fit(&mut book, clock.at(9000), &FramePins::EMPTY), 0);
    book.release_idle(&FramePins::EMPTY);
    assert_eq!(book.persistent(TargetOwner::Scene), Some(scene.slot));
    assert_eq!(book.held(), 0);
    assert!(!book.over_quota());
}

#[test]
fn s4_ensure_with_the_same_desc_reuses() {
    let mut book = new_book(IdlePolicy::ADR, None);
    let a = book.ensure_persistent(TargetOwner::Scene, A);
    let b = book.ensure_persistent(TargetOwner::Scene, A);
    assert_eq!(
        b,
        Acquired {
            slot: a.slot,
            created: false
        }
    );
    assert_eq!(book.created(), 1);
}

#[test]
fn s4_ensure_with_another_desc_replaces() {
    let mut book = new_book(IdlePolicy::ADR, None);
    book.ensure_persistent(TargetOwner::Scene, A);
    let b = book.ensure_persistent(TargetOwner::Scene, B);
    assert!(b.created);
    assert_eq!(book.created(), 2);
    assert_eq!(book.bytes(), B.bytes());
    assert_eq!(book.slot(b.slot).map(|s| s.desc), Some(B));
}

#[test]
fn s4_drop_persistent_is_deferred_while_pinned() {
    let mut book = new_book(IdlePolicy::ADR, None);
    book.ensure_persistent(TargetOwner::Scene, A);
    let mut pins = FramePins::default();
    pins.pin_scene();
    assert_eq!(
        book.drop_persistent(TargetOwner::Scene, &pins),
        DropOutcome::Deferred
    );
    assert_eq!(book.bytes(), A.bytes());
    assert_eq!(
        book.drop_persistent(TargetOwner::Scene, &FramePins::EMPTY),
        DropOutcome::Dropped
    );
    assert_eq!(book.bytes(), 0);
}

#[test]
fn release_idle_never_frees_pinned_slots() {
    let clock = Clock::new();
    let quota = FakeQuota::with_quota(1 << 20);
    let mut book = new_book(IdlePolicy::ADR, Some(&quota));
    frame(&mut book, clock.at(0), &[A, B]);
    book.begin_frame();
    let mut pins = FramePins::default();
    let a = book.acquire(A, TargetKind::Viewport, &mut pins);
    let c = book.acquire(
        TargetDesc::viewport((4, 4)),
        TargetKind::Viewport,
        &mut pins,
    );
    book.release_idle(&pins);
    // A (S2) và ô mới (S1) bị pin: giữ. B rảnh: thả.
    assert_eq!(
        state(&book, a.slot),
        Some(SlotState::InUse { reserved: true })
    );
    assert_eq!(
        state(&book, c.slot),
        Some(SlotState::InUse { reserved: false })
    );
    assert_eq!(book.slot(PoolSlot(1)), None);
    assert_eq!(quota.held(), A.bytes());
}

// ------------------------------------------------------------------------------------------- khác

#[test]
fn target_bytes_follow_size_format_and_samples() {
    assert_eq!(TargetDesc::viewport((3, 5)).bytes(), 60);
    assert_eq!(TargetDesc { samples: 4, ..A }.bytes(), 20 * 20 * 4 * 4);
    let huge = TargetDesc {
        size: (u32::MAX, u32::MAX),
        samples: u32::MAX,
        ..A
    };
    assert_eq!(huge.bytes(), u64::MAX);
    assert!(
        TargetDesc::scene((1, 1))
            .usage
            .contains(TargetUsage::COPY_SRC)
    );
    assert!(!A.usage.contains(TargetUsage::COPY_SRC));
    assert!(A.usage.contains(TargetUsage::NONE));
}

#[test]
fn target_usage_flags_are_distinct_bits() {
    let flags = [
        TargetUsage::ATTACHMENT,
        TargetUsage::SAMPLED,
        TargetUsage::COPY_SRC,
        TargetUsage::COPY_DST,
    ];
    for (i, a) in flags.iter().enumerate() {
        for (j, b) in flags.iter().enumerate() {
            assert_eq!(a.contains(*b), i == j, "cờ {i} chứa cờ {j}");
        }
    }
    let all = flags.iter().fold(TargetUsage::NONE, |u, f| u.union(*f));
    assert!(flags.iter().all(|f| all.contains(*f)));
    assert!(!TargetUsage::NONE.contains(TargetUsage::COPY_DST));
}

#[test]
fn slot_lifetime_follows_its_state() {
    let mut book = new_book(IdlePolicy::ADR, None);
    let scene = book.ensure_persistent(TargetOwner::Scene, A);
    book.begin_frame();
    let mut pins = FramePins::default();
    let lent = book.acquire(A, TargetKind::Viewport, &mut pins);
    let lifetime = |slot| book.slot(slot).map(Slot::lifetime);
    assert_eq!(lifetime(lent.slot), Some(TargetLifetime::Transient));
    assert_eq!(
        lifetime(scene.slot),
        Some(TargetLifetime::Persistent(TargetOwner::Scene))
    );
    assert_eq!(book.lent(lent.slot), Some(A));
    assert_eq!(book.lent(scene.slot), None);
    assert_eq!(book.persistent_desc(TargetOwner::Scene), Some(A));
}

#[test]
fn pinned_over_quota_adds_the_scene_part_only_when_pinned() {
    assert_eq!(pinned_over_quota(5, true, 100, 60), 45);
    assert_eq!(pinned_over_quota(5, false, 100, 60), 5);
    assert_eq!(pinned_over_quota(0, true, 50, 60), 0);
}

#[test]
fn legacy_and_adr_policies_match_the_plan() {
    assert_eq!((N_IDLE, T_IDLE), (2, Duration::from_secs(1)));
    assert_eq!(
        IdlePolicy::ADR,
        IdlePolicy {
            n_idle: 2,
            t_idle: T_IDLE
        }
    );
    assert_eq!(IdlePolicy::LEGACY.n_idle, 0);
    assert_eq!(IdlePolicy::LEGACY.t_idle, Duration::MAX);
}

#[test]
fn cache_link_quota_tracks_the_book() {
    let ledger = MemoryLedger::new();
    let link = CacheLink::register(
        &ledger,
        CacheDesc::new("macon.viewport_pool", CacheKind::GpuLayer),
    )
    .expect("đăng ký");
    let mut book: PoolBook<CacheLink> = PoolBook::new(IdlePolicy::ADR);
    book.attach(link);
    let quota = ledger
        .memory_stats()
        .cache("macon.viewport_pool", 0)
        .map(|c| c.quota)
        .expect("cache");
    assert!(
        quota >= A.bytes(),
        "hạn mức mặc định {quota} < {}",
        A.bytes()
    );
    let t = Instant::now();
    book.begin_frame();
    let mut pins = FramePins::default();
    book.acquire(A, TargetKind::Viewport, &mut pins);
    book.end_frame(|| t, pins);
    let stats = ledger.memory_stats();
    let cache = stats.cache("macon.viewport_pool", 0).expect("cache");
    assert_eq!((cache.held, cache.entries), (A.bytes(), 1));
    assert_eq!(book.held(), A.bytes());
    book.release_idle(&FramePins::EMPTY);
    assert_eq!(
        ledger
            .memory_stats()
            .cache("macon.viewport_pool", 0)
            .map(|c| c.held),
        Some(0)
    );
}
