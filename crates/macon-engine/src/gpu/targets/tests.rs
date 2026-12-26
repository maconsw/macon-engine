//! Test của sổ pool target: mỗi dòng của bảng trạng thái 4.2 (WP-RT1) một test, bất biến P-1…P-11 trên ca cố
//! định, cài đặt `Quota` cho `EngineCache`, và sổ bóng của pool (`changes/WP-LAYER-POOL.md`, I-L1…I-L4).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

mod ledger;

use super::book::*;
use crate::gpu::plan::{Forbidden, PlanPhase, PlanStep};
use crate::memory::{CacheDesc, CacheKind, CacheLink, MemoryLedger};
use crate::resource::ledger::EngineCache;
use crate::time::Instant;

/// Trạng thái của sổ hạn mức giả.
#[derive(Debug, Default)]
struct QuotaState {
    quota: u64,
    deny: bool,
    /// Lần `report` gần nhất: `(held, entries)`.
    reported: Option<(u64, u64)>,
}

/// Hạn mức do test đặt trên một `MemoryLedger` THẬT (cấp khi `!deny && held + bytes ≤ quota`), chia sẻ với test để đọc và
/// đổi giữa các thao tác: đặt trước thừa hay thiếu của sổ pool hiện ngay ở phần giữ của nó.
#[derive(Debug, Clone)]
struct FakeQuota(Rc<RefCell<QuotaState>>, EngineCache);

impl Default for FakeQuota {
    fn default() -> Self {
        let link = CacheLink::register(
            &MemoryLedger::new(),
            CacheDesc::new("macon.viewport_pool", CacheKind::GpuLayer),
        )
        .expect("đăng ký");
        let fake = Self(Rc::default(), EngineCache::new(link));
        fake.apply();
        fake
    }
}

impl FakeQuota {
    fn with_quota(quota: u64) -> Self {
        let fake = Self::default();
        fake.set_quota(quota);
        fake
    }
    fn apply(&self) {
        let s = self.0.borrow();
        let limit = if s.deny { 0 } else { u64::MAX };
        self.1.link().force_quota(s.quota, limit);
    }
    fn held(&self) -> u64 {
        self.1.held()
    }
    fn set_quota(&self, quota: u64) {
        self.0.borrow_mut().quota = quota;
        self.apply();
    }
    fn set_deny(&self, deny: bool) {
        self.0.borrow_mut().deny = deny;
        self.apply();
    }
    fn try_reserve(&self, bytes: u64) -> bool {
        self.1.link().try_reserve(bytes).is_granted()
    }
    fn release(&self, bytes: u64) {
        assert!(bytes <= self.held(), "trả nhiều hơn đã đặt trước");
        self.1.link().release(bytes);
    }
    fn reported(&self) -> Option<(u64, u64)> {
        self.0.borrow().reported
    }
}

impl Quota for FakeQuota {
    fn quota(&self) -> u64 {
        self.0.borrow().quota
    }
    fn cache(&self) -> &EngineCache {
        &self.1
    }
    fn report(&mut self, held: u64, entries: u64) {
        self.1.report(held, entries);
        self.0.borrow_mut().reported = Some((held, entries));
    }
}

/// Định dạng đích của các test sổ: 4 byte mỗi pixel (`Rgba8UnormSrgb`).
const FMT: TargetFormat = TargetFormat::Output { bytes_per_pixel: 4 };
const A: TargetDesc = TargetDesc::viewport((20, 20), FMT);
const B: TargetDesc = TargetDesc::viewport((24, 20), FMT);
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

/// `ensure_persistent` của `R` ngoài pin (mô tả biểu diễn được: luôn `Ready`).
fn ensure(book: &mut PoolBook<FakeQuota>, desc: TargetDesc) -> Acquired {
    let got = book.ensure_persistent(TargetOwner::Scene, desc, &FramePins::EMPTY);
    assert!(
        matches!(got, Ok(Ensured::Ready(_))),
        "ensure_persistent: {got:?}"
    );
    match got {
        Ok(Ensured::Ready(acquired)) => acquired,
        _ => unreachable!(),
    }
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
        .map(|d| {
            book.acquire(*d, TargetKind::Viewport, &mut pins)
                .expect("cấp ô")
        })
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
    let got = book
        .acquire(A, TargetKind::Viewport, &mut pins)
        .expect("cấp ô");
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
    book.acquire(B, TargetKind::Scene, &mut pins)
        .expect("cấp ô");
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
    ensure(&mut book, TargetDesc::scene((32, 32), FMT));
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
    let desc = TargetDesc::scene((32, 16), FMT);
    let got = ensure(&mut book, desc);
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
    let a = book
        .acquire(A, TargetKind::Viewport, &mut pins)
        .expect("cấp ô");
    let b = book
        .acquire(A, TargetKind::Viewport, &mut pins)
        .expect("cấp ô");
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
    let got = book
        .acquire(A, TargetKind::Viewport, &mut pins)
        .expect("cấp ô");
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
    let got = book
        .acquire(A, TargetKind::Viewport, &mut pins)
        .expect("cấp ô");
    ensure(&mut book, TargetDesc::scene(A.size, FMT));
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
    book.acquire(A, TargetKind::Viewport, &mut FramePins::default())
        .expect("cấp ô");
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
    let got = book
        .acquire(A, TargetKind::Viewport, &mut pins)
        .expect("cấp ô");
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
    let again = book
        .acquire(A, TargetKind::Viewport, &mut pins)
        .expect("cấp ô");
    assert!(again.created);
}

#[test]
fn s2_end_frame_measures_debt_then_settles() {
    let clock = Clock::new();
    let quota = FakeQuota::with_quota(1 << 20);
    let (mut book, mut pins, slot) = s2_fixture(&clock, &quota);
    // Thêm ô B rảnh (không dùng khung này): phần vượt hạn mức trả được bằng B trước.
    book.acquire(B, TargetKind::Viewport, &mut pins)
        .expect("cấp ô");
    let (out, _) = end(&mut book, clock.at(16), pins);
    assert_eq!(out.debt, 0);
    assert_eq!(quota.held(), A.bytes() + B.bytes());
    // Khung kế: cấp lại A (S2), hạn mức giảm giữa khung xuống dưới byte của A.
    book.begin_frame();
    let mut pins = FramePins::default();
    let a = book
        .acquire(A, TargetKind::Viewport, &mut pins)
        .expect("cấp ô");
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

/// ADR 0019 mục 12: target mờ nửa số thực là khoá riêng. Không lấy ô rảnh của target cùng cỡ ở định dạng đích, dù đích 4 hay
/// 8 byte mỗi pixel, và ngược lại; lấy lại được ô của chính nó. Byte theo kế hoạch: `L1` của S-BD4 1080p (296 × 190 px).
#[test]
fn half_float_targets_have_their_own_key_and_bytes() {
    let size = (296, 190);
    let half = TargetDesc::viewport(size, TargetFormat::Rgba16Float);
    assert_eq!(2 * half.bytes(), 899_840);
    for output in [FMT, WIDE] {
        let color = TargetDesc::viewport(size, output);
        for (first, second) in [(color, half), (half, color)] {
            let clock = Clock::new();
            let mut book = new_book(IdlePolicy::ADR, None);
            let old = frame(&mut book, clock.at(0), &[first])[0];
            let got = frame(&mut book, clock.at(16), &[second, first]);
            assert!(got[0].created, "{second:?} lấy ô của {first:?}");
            assert_eq!((got[1].created, got[1].slot), (false, old.slot));
            assert_eq!(book.bytes(), color.bytes() + half.bytes());
        }
    }
}

/// Pool tạo texture `Rgba16Float` thật cho target nửa số thực ở mọi định dạng đích, đếm 8 byte mỗi pixel.
#[test]
fn pool_creates_half_float_targets_at_any_output_format() {
    use crate::gpu::scope::with_frame_scopes;
    use crate::gpu::targets::{TargetPool, output_format};
    use wgpu::TextureFormat as Format;
    let _gpu = crate::gpu::test_gpu();
    let Some((device, _queue)) = crate::gpu::format_tests::software_device() else {
        return;
    };
    for format in [
        Format::Rgba8UnormSrgb,
        Format::Bgra8UnormSrgb,
        Format::Rgba16Float,
    ] {
        let output = output_format(format).expect("đích màu");
        let (made, errors) = with_frame_scopes(&device, || {
            let mut pool = TargetPool::new(&device, format, output, Default::default());
            let mut pins = FramePins::default();
            pool.begin_frame();
            let formats = [output, TargetFormat::Rgba16Float].map(|format| {
                let desc = TargetDesc::viewport((20, 10), format);
                let slot = pool
                    .acquire(&device, desc, TargetKind::EffectTransient, &mut pins)
                    .expect("ô");
                pool.target(slot).texture.format()
            });
            let bytes = pool.bytes();
            pool.end_frame(Instant::now, pins);
            (formats, bytes)
        });
        assert_eq!(errors, Default::default(), "{format:?}");
        let bytes = 200 * (8 + output.bytes_per_pixel());
        assert_eq!(made, ([format, Format::Rgba16Float], bytes));
    }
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
    book.acquire(B, TargetKind::Viewport, &mut pins)
        .expect("cấp ô");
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

/// Mốc hết tuổi lưu sẵn mà điểm kiểm sau sự kiện đọc (WP-RT1 fix1 A): `None` khi không có ô rảnh, `since + T_IDLE`
/// của ô rảnh cũ nhất sau `end_frame`, tính lại sau `fit_to_quota`; không bao giờ muộn hơn mốc thật (sau
/// `release_idle` có thể sớm hơn tới lần tính lại kế tiếp); `t_idle` không cộng được (`LEGACY`) thì `None`.
#[test]
fn idle_deadline_is_the_earliest_expiry_of_an_idle_slot() {
    let clock = Clock::new();
    let quota = FakeQuota::with_quota(1 << 20);
    let mut book = new_book(IdlePolicy::ADR, Some(&quota));
    assert_eq!(book.idle_deadline(), None);
    frame(&mut book, clock.at(0), &[A]);
    assert_eq!(book.idle_deadline(), Some(clock.at(1000)));
    frame(&mut book, clock.at(600), &[B]);
    assert_eq!(
        book.idle_deadline(),
        Some(clock.at(1000)),
        "A rảnh từ 0, B từ 0,6 s"
    );
    assert_eq!(fit(&mut book, clock.at(1200), &FramePins::EMPTY), 1);
    assert_eq!(book.idle_deadline(), Some(clock.at(1600)), "A đã thả");
    frame(&mut book, clock.at(1300), &[B]);
    assert_eq!(book.idle_deadline(), Some(clock.at(2300)), "B dùng lại");
    book.release_idle(&FramePins::EMPTY);
    assert!(
        book.idle_deadline().is_some(),
        "mốc cũ (sớm hơn) giữ tới lần tính lại"
    );
    assert_eq!(fit(&mut book, clock.at(1400), &FramePins::EMPTY), 0);
    assert_eq!(book.idle_deadline(), None);
    let mut legacy = new_book(IdlePolicy::LEGACY, None);
    frame(&mut legacy, clock.at(0), &[A]);
    assert_eq!((legacy.slot_count(), legacy.idle_deadline()), (1, None));
}

#[test]
fn s3_trim_drops_most_idle_then_highest_slot() {
    let clock = Clock::new();
    let quota = FakeQuota::with_quota(1 << 20);
    let mut book = new_book(IdlePolicy::ADR, Some(&quota));
    let c = TargetDesc::viewport((16, 20), FMT);
    let d = TargetDesc::viewport((12, 20), FMT);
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

/// WP-MSAA 3.3: attachment chỉ mang `TRANSIENT` khi adapter báo chắc chắn tiết kiệm bộ nhớ; báo không, hay không biết, thì
/// không.
#[test]
fn transient_attachments_need_a_certain_saving() {
    assert!(super::saves_memory(Some(true)));
    assert!(!super::saves_memory(Some(false)));
    assert!(!super::saves_memory(None), "không biết: không đặt cờ");
}

/// WP-MSAA 3.2: 4 mẫu cần CẢ `MULTISAMPLE_X4` lẫn `MULTISAMPLE_RESOLVE` ở định dạng đích; thiếu một trong hai là
/// `Error::Unsupported` nêu tên adapter và định dạng, không lùi âm thầm về 1 mẫu. Số mẫu khác (2, 8, 16) không thay được.
#[test]
fn unsupported_format_is_a_named_error() {
    use wgpu::TextureFormatFeatureFlags as Flags;
    let x4 = Flags::MULTISAMPLE_X4;
    let resolve = Flags::MULTISAMPLE_RESOLVE;
    let check =
        |flags| super::require_msaa(flags, "Adapter Thử", wgpu::TextureFormat::Rgba8UnormSrgb);
    for flags in [x4 | resolve, Flags::all()] {
        assert!(super::msaa_supported(flags), "{flags:?}");
        assert_eq!(check(flags), Ok(()), "{flags:?}");
    }
    let others = Flags::MULTISAMPLE_X2 | Flags::MULTISAMPLE_X8 | Flags::MULTISAMPLE_X16 | resolve;
    for flags in [
        Flags::empty(),
        x4,
        resolve,
        others,
        Flags::all() - x4,
        Flags::all() - resolve,
    ] {
        assert!(!super::msaa_supported(flags), "{flags:?}");
        let error = check(flags);
        assert!(
            matches!(&error, Err(crate::Error::Unsupported(detail))
                if detail.contains("Adapter Thử") && detail.contains("Rgba8UnormSrgb")),
            "{flags:?}: {error:?}"
        );
    }
}

/// WP-MSAA 3.7: khi cắt theo hạn mức, attachment nhiều mẫu rảnh bị thả TRƯỚC mọi ô rảnh khác (to nhất, không
/// giữ nội dung), bất kể `idle`, `since` hay chỉ số; giữa các attachment, rồi giữa các ô còn lại, thứ tự cũ
/// (idle lớn, since cũ, chỉ số lớn) giữ nguyên. Hai ca mà thứ tự cũ thả viewport trước: attachment ở chỉ số nhỏ
/// hơn (cùng idle, cùng since), và attachment ít idle hơn. Đỏ trước b1: thứ tự không xét số mẫu.
#[test]
fn idle_msaa_is_trimmed_before_viewports() {
    let clock = Clock::new();
    let msaa = TargetDesc::msaa((20, 20), FMT);
    let one_frame =
        |book: &mut PoolBook<FakeQuota>, t: Instant, cells: &[(TargetDesc, TargetKind)]| {
            book.begin_frame();
            let mut pins = FramePins::default();
            let slots: Vec<PoolSlot> = cells
                .iter()
                .map(|&(d, kind)| book.acquire(d, kind, &mut pins).expect("cấp ô").slot)
                .collect();
            end(book, t, pins);
            slots
        };
    let alive = |book: &PoolBook<FakeQuota>, slot: PoolSlot| book.slot(slot).is_some();
    // Ca 1: attachment ở ô 0, viewport ở ô 1, cùng khung (cùng idle, cùng since).
    let quota = FakeQuota::with_quota(1 << 20);
    let mut book = new_book(IdlePolicy::ADR, Some(&quota));
    let slots = one_frame(
        &mut book,
        clock.at(0),
        &[
            (msaa, TargetKind::MsaaAttachment),
            (A, TargetKind::Viewport),
        ],
    );
    assert_eq!(book.held(), msaa.bytes() + A.bytes());
    quota.set_quota(A.bytes());
    fit(&mut book, clock.at(8), &FramePins::EMPTY);
    assert!(!alive(&book, slots[0]), "attachment rảnh bị thả trước");
    assert!(alive(&book, slots[1]), "viewport còn vừa hạn mức thì giữ");
    assert_eq!(book.held(), A.bytes());
    // Ca 2: viewport rảnh lâu hơn (idle 1) attachment (idle 0); hạn mức hạ ở `end_frame` (bước 3).
    let quota = FakeQuota::with_quota(1 << 20);
    let mut book = new_book(IdlePolicy::ADR, Some(&quota));
    let vp = one_frame(&mut book, clock.at(0), &[(A, TargetKind::Viewport)])[0];
    let att = one_frame(
        &mut book,
        clock.at(16),
        &[(msaa, TargetKind::MsaaAttachment)],
    )[0];
    assert_eq!(state(&book, vp), idle(1, clock.at(0), true));
    assert_eq!(state(&book, att), idle(0, clock.at(16), true));
    quota.set_quota(A.bytes() + msaa.bytes() - 1);
    one_frame(&mut book, clock.at(32), &[]);
    assert!(!alive(&book, att), "attachment rảnh bị thả trước");
    assert_eq!(state(&book, vp), idle(2, clock.at(0), true));
    // Hai attachment: giữa chúng vẫn là thứ tự cũ (idle lớn trước), viewport sau cùng.
    let quota = FakeQuota::with_quota(1 << 20);
    let mut book = new_book(IdlePolicy::ADR, Some(&quota));
    let wide = TargetDesc::msaa((24, 20), FMT);
    let old = one_frame(
        &mut book,
        clock.at(0),
        &[(msaa, TargetKind::MsaaAttachment)],
    )[0];
    let both = one_frame(
        &mut book,
        clock.at(16),
        &[
            (A, TargetKind::Viewport),
            (wide, TargetKind::MsaaAttachment),
        ],
    );
    quota.set_quota(A.bytes() + wide.bytes());
    fit(&mut book, clock.at(24), &FramePins::EMPTY);
    assert!(!alive(&book, old), "attachment idle lớn hơn bị thả trước");
    assert!(alive(&book, both[0]) && alive(&book, both[1]));
    quota.set_quota(A.bytes());
    fit(&mut book, clock.at(24), &FramePins::EMPTY);
    assert!(alive(&book, both[0]) && !alive(&book, both[1]));
}

/// WP-MSAA 3.7 (b5): cuối khung, ô 1 mẫu xin hạn mức TRƯỚC attachment, bất kể chỉ số và bất kể attachment đã được đặt trước
/// từ khung cũ. Hạn mức chỉ đủ một trong hai thì texture viewport được giữ, attachment phải tạo lại ở khung sau.
#[test]
fn attachments_ask_for_the_quota_last() {
    let clock = Clock::new();
    let msaa = TargetDesc::msaa((20, 20), FMT);
    let viewport = (A, TargetKind::Viewport);
    let attachment = (msaa, TargetKind::MsaaAttachment);
    for (name, first) in [
        ("cùng mới", None),
        ("attachment đã đặt trước", Some(attachment)),
        ("viewport đã đặt trước", Some(viewport)),
    ] {
        let quota = FakeQuota::with_quota(msaa.bytes() + A.bytes() - 1);
        let mut book = new_book(IdlePolicy::ADR, Some(&quota));
        if let Some((desc, kind)) = first {
            book.begin_frame();
            let mut pins = FramePins::default();
            book.acquire(desc, kind, &mut pins).expect("cấp ô");
            end(&mut book, clock.at(0), pins);
            assert_eq!(book.held(), desc.bytes(), "{name}");
        }
        book.begin_frame();
        let mut pins = FramePins::default();
        for (desc, kind) in [attachment, viewport] {
            book.acquire(desc, kind, &mut pins).expect("cấp ô");
        }
        end(&mut book, clock.at(16), pins);
        assert!(book.has_idle(&A), "{name}: texture viewport được giữ");
        assert!(!book.has_idle(&msaa), "{name}: attachment phải nhường");
        assert_eq!(quota.held(), A.bytes(), "{name}");
    }
}

/// `unreserve_msaa` (b5: nhường hạn mức cho `R` giữa khung): chỉ trả đặt trước của attachment ĐANG DÙNG; ô vẫn sống, vẫn bị
/// pin, ô khác không đổi. `end_frame` xin lại: còn chỗ thì lại được giữ như trước.
#[test]
fn an_attachment_in_use_gives_its_reservation_back() {
    let clock = Clock::new();
    let (used, idle_desc) = (
        TargetDesc::msaa((20, 20), FMT),
        TargetDesc::msaa((24, 20), FMT),
    );
    let quota = FakeQuota::with_quota(1 << 20);
    let mut book = new_book(IdlePolicy::ADR, Some(&quota));
    frame(&mut book, clock.at(0), &[used, idle_desc, A]);
    let all = used.bytes() + idle_desc.bytes() + A.bytes();
    assert_eq!(quota.held(), all);
    book.begin_frame();
    let mut pins = FramePins::default();
    let slot = book
        .acquire(used, TargetKind::MsaaAttachment, &mut pins)
        .expect("cấp ô")
        .slot;
    let viewport = book
        .acquire(A, TargetKind::Viewport, &mut pins)
        .expect("cấp ô")
        .slot;
    book.unreserve_msaa();
    assert_eq!(quota.held(), all - used.bytes());
    assert_eq!(
        state(&book, slot),
        Some(SlotState::InUse { reserved: false })
    );
    assert_eq!(
        state(&book, viewport),
        Some(SlotState::InUse { reserved: true })
    );
    assert!(book.has_idle(&idle_desc));
    book.unreserve_msaa();
    assert_eq!(
        quota.held(),
        all - used.bytes(),
        "gọi lại không trả hai lần"
    );
    end(&mut book, clock.at(16), pins);
    assert_eq!(quota.held(), all, "xin lại ở end_frame");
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
    ensure(&mut book, TargetDesc::scene((8, 8), FMT));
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
    ensure(&mut book, A);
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
    let scene = ensure(&mut book, A);
    book.begin_frame();
    let mut pins = FramePins::default();
    let got = book
        .acquire(A, TargetKind::Viewport, &mut pins)
        .expect("cấp ô");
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
    let scene = ensure(&mut book, TargetDesc::scene((8, 8), FMT));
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
    let a = ensure(&mut book, A);
    let b = ensure(&mut book, A);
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
    ensure(&mut book, A);
    let b = ensure(&mut book, B);
    assert!(b.created);
    assert_eq!(book.created(), 2);
    assert_eq!(book.bytes(), B.bytes());
    assert_eq!(book.slot(b.slot).map(|s| s.desc), Some(B));
}

#[test]
fn s4_drop_persistent_is_deferred_while_pinned() {
    let mut book = new_book(IdlePolicy::ADR, None);
    ensure(&mut book, A);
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

/// Ca Codex r1: tạo `R` → pin → `ensure_persistent` với mô tả khác. Pin giữ ô vật lý của `R` không đổi trong
/// cả khung (bảng 4.2, S4): thay bị hoãn (`Deferred`), ô cũ giữ mô tả cũ; sau `end_frame` (pin nhả) lần gọi kế
/// thay ô.
#[test]
fn s4_pinned_scene_keeps_its_slot_when_the_desc_changes() {
    let clock = Clock::new();
    let mut book = new_book(IdlePolicy::ADR, None);
    book.begin_frame();
    let first = ensure(&mut book, A);
    let mut pins = FramePins::default();
    pins.pin_scene();
    assert_eq!(
        book.ensure_persistent(TargetOwner::Scene, B, &pins),
        Ok(Ensured::Deferred { kept: first.slot })
    );
    assert_eq!(book.persistent(TargetOwner::Scene), Some(first.slot));
    assert_eq!(book.persistent_desc(TargetOwner::Scene), Some(A));
    assert_eq!((book.created(), book.bytes()), (1, A.bytes()));
    // Cùng mô tả khi đang pin: dùng lại.
    assert_eq!(
        book.ensure_persistent(TargetOwner::Scene, A, &pins),
        Ok(Ensured::Ready(Acquired {
            slot: first.slot,
            created: false,
        }))
    );
    end(&mut book, clock.at(0), pins);
    let replaced = ensure(&mut book, B);
    assert!(replaced.created);
    assert_eq!(book.persistent_desc(TargetOwner::Scene), Some(B));
    assert_eq!((book.created(), book.bytes()), (2, B.bytes()));
    // Không có `R` mà pin đã bật: tạo (không có ô cũ để giữ).
    let mut book = new_book(IdlePolicy::ADR, None);
    book.begin_frame();
    let mut pins = FramePins::default();
    pins.pin_scene();
    assert!(matches!(
        book.ensure_persistent(TargetOwner::Scene, A, &pins),
        Ok(Ensured::Ready(Acquired { created: true, .. }))
    ));
}

/// Ca Codex r1: mô tả có `w·h·bpp·samples` tràn `u64`. `acquire` và `ensure_persistent` từ chối trước khi ghi
/// vào sổ (`TooLarge`): không ô, không pin, không đếm tạo.
#[test]
fn unrepresentable_descs_are_refused() {
    let huge = TargetDesc::viewport((u32::MAX, u32::MAX), FMT);
    let quota = FakeQuota::with_quota(u64::MAX);
    let mut book = new_book(IdlePolicy::ADR, Some(&quota));
    book.begin_frame();
    let mut pins = FramePins::default();
    for _ in 0..2 {
        assert_eq!(
            book.acquire(huge, TargetKind::Viewport, &mut pins),
            Err(TooLarge)
        );
    }
    assert_eq!(pins, FramePins::default());
    assert_eq!(
        book.ensure_persistent(TargetOwner::Scene, huge, &pins),
        Err(TooLarge)
    );
    // `R` có sẵn: mô tả tràn không thay nó.
    let scene = ensure(&mut book, A);
    assert_eq!(
        book.ensure_persistent(TargetOwner::Scene, huge, &FramePins::EMPTY),
        Err(TooLarge)
    );
    assert_eq!(book.persistent(TargetOwner::Scene), Some(scene.slot));
    assert_eq!(book.persistent_desc(TargetOwner::Scene), Some(A));
    assert_eq!(
        (book.slot_count(), book.created(), book.viewport_created()),
        (1, 1, 0)
    );
    assert_eq!(book.bytes(), A.bytes());
}

/// Biên của `checked_bytes`: `2^31 × (2^31 − 1) × 4` vừa `u64`, `2^31 × 2^31 × 4 = 2^64` tràn; số mẫu nhân vào.
#[test]
fn checked_bytes_stops_at_u64() {
    let fits = TargetDesc::viewport((1 << 31, (1 << 31) - 1), FMT);
    assert_eq!(fits.checked_bytes(), Some((1u64 << 33) * ((1 << 31) - 1)));
    assert_eq!(fits.bytes(), (1u64 << 33) * ((1 << 31) - 1));
    let over = TargetDesc::viewport((1 << 31, 1 << 31), FMT);
    assert_eq!(over.checked_bytes(), None);
    assert_eq!(over.bytes(), u64::MAX);
    let samples = TargetDesc {
        samples: 2,
        ..TargetDesc::viewport((1 << 31, 1 << 30), FMT)
    };
    assert_eq!(samples.checked_bytes(), None);
    // Vừa `u64`: được cấp.
    let mut book = new_book(IdlePolicy::ADR, None);
    book.begin_frame();
    let mut pins = FramePins::default();
    assert!(book.acquire(fits, TargetKind::Viewport, &mut pins).is_ok());
    assert_eq!(book.bytes(), fits.bytes());
}

/// Ca Codex r1: hai ô hợp lệ, mỗi ô `2^63` byte, cùng khung: tổng của sổ cộng bão hoà (không panic, không cuộn).
#[test]
fn byte_sums_of_two_large_slots_saturate() {
    let big = TargetDesc::viewport((1 << 31, 1 << 30), FMT);
    assert_eq!(big.checked_bytes(), Some(1 << 63));
    let mut book = new_book(IdlePolicy::ADR, None);
    book.begin_frame();
    let mut pins = FramePins::default();
    let a = book
        .acquire(big, TargetKind::Viewport, &mut pins)
        .expect("cấp ô");
    let b = book
        .acquire(big, TargetKind::Viewport, &mut pins)
        .expect("cấp ô");
    assert_ne!(a.slot, b.slot);
    assert_eq!(book.bytes(), u64::MAX);
    assert_eq!(book.bytes_transient(), u64::MAX);
    assert_eq!(book.held(), 0);
    // Thêm `R` cùng cỡ: `bytes_of` là một ô, tổng vẫn bão hoà.
    let scene = TargetDesc::scene((1 << 31, 1 << 30), FMT);
    assert!(matches!(
        book.ensure_persistent(TargetOwner::Scene, scene, &pins),
        Ok(Ensured::Ready(_))
    ));
    assert_eq!(book.bytes_of(TargetOwner::Scene), 1 << 63);
    assert_eq!(book.bytes(), u64::MAX);
    // Với sổ hạn mức: ô thứ hai không đặt trước được (sổ cũng là `u64`) nên bị thả cuối khung.
    let quota = FakeQuota::with_quota(u64::MAX);
    let mut book = new_book(IdlePolicy::ADR, Some(&quota));
    frame(&mut book, Clock::new().at(0), &[big, big]);
    assert_eq!(
        (quota.held(), book.held(), book.bytes()),
        (1 << 63, 1 << 63, 1 << 63)
    );
}

/// Tổng giữ sẵn không mất byte khi bão hoà: thả bớt ô thì về đúng tổng thật, `detach` đưa cả hai về 0.
#[test]
fn byte_totals_recover_after_saturating() {
    let clock = Clock::new();
    let big = TargetDesc::viewport((1 << 31, 1 << 30), FMT);
    let mut book = new_book(IdlePolicy::ADR, None);
    ensure(&mut book, TargetDesc::scene((30, 30), FMT));
    frame(&mut book, clock.at(0), &[big, big, A]);
    assert_eq!(book.bytes_transient(), u64::MAX);
    book.begin_frame();
    let mut pins = FramePins::default();
    book.acquire(big, TargetKind::Viewport, &mut pins)
        .expect("ô cùng khoá");
    book.release_idle(&pins);
    assert_eq!(book.bytes_transient(), 1 << 63);
    assert_eq!(book.bytes_of(TargetOwner::Scene), 30 * 30 * 4);
    end(&mut book, clock.at(1), pins);
    book.detach();
    assert_eq!(
        (book.bytes_transient(), book.bytes_of(TargetOwner::Scene)),
        (0, 0)
    );
}

/// WP-MSAA 3.5: `release_idle_msaa` chỉ thả attachment nhiều mẫu rảnh (không đụng ô bị pin, texture viewport rảnh, `R`) và
/// trả đúng số byte; `release_idle` thả nốt ô rảnh còn lại; cả hai trả byte đặt trước về sổ. `transient_bytes` đếm ô bị
/// pin vào tổng, không vào phần rảnh; `has_idle` không tính ô đang cấp.
#[test]
fn release_idle_msaa_frees_only_unpinned_attachments() {
    let clock = Clock::new();
    let quota = FakeQuota::with_quota(u64::MAX);
    let mut book = new_book(IdlePolicy::ADR, Some(&quota));
    let (m, other) = (
        TargetDesc::msaa((10, 10), FMT),
        TargetDesc::msaa((6, 5), FMT),
    );
    ensure(&mut book, TargetDesc::scene((30, 30), FMT));
    frame(&mut book, clock.at(0), &[A, m, m, other]);
    let held = A.bytes() + 2 * m.bytes() + other.bytes();
    assert_eq!(quota.held(), held);
    book.begin_frame();
    let mut pins = FramePins::default();
    let lent = book
        .acquire(m, TargetKind::MsaaAttachment, &mut pins)
        .expect("ô cùng khoá");
    let lent_other = book
        .acquire(other, TargetKind::MsaaAttachment, &mut pins)
        .expect("ô cùng khoá");
    assert!(!lent.created && !lent_other.created);
    assert_eq!(
        book.transient_bytes(&pins),
        Some(TransientBytes {
            total: held,
            idle: A.bytes() + m.bytes()
        })
    );
    assert!(book.has_idle(&m) && !book.has_idle(&other));
    assert_eq!(book.release_idle_msaa(&pins), m.bytes());
    assert_eq!(quota.held(), held - m.bytes());
    assert!(book.has_idle(&A) && !book.has_idle(&m));
    assert_eq!(book.release_idle_msaa(&pins), 0);
    assert_eq!(book.release_idle(&pins), A.bytes());
    assert_eq!(quota.held(), m.bytes() + other.bytes());
    assert_eq!(book.bytes_of(TargetOwner::Scene), 30 * 30 * 4);
    end(&mut book, clock.at(1), pins);
}

/// `idle_reclaimable` (phép đọc của `FrameRoom::fits`, WP-PATH 3.4) bằng đúng tổng byte mà thang `release_next_idle`
/// (`release_idle_msaa`, rồi `release_idle`) thả, và không thả gì. Hết ô rảnh thì không lần thả nào duyệt pool nữa.
#[test]
fn idle_reclaimable_matches_the_release_ladder() {
    let clock = Clock::new();
    let quota = FakeQuota::with_quota(u64::MAX);
    let mut book = new_book(IdlePolicy::ADR, Some(&quota));
    let (m, other) = (
        TargetDesc::msaa((10, 10), FMT),
        TargetDesc::msaa((6, 5), FMT),
    );
    ensure(&mut book, TargetDesc::scene((30, 30), FMT));
    frame(&mut book, clock.at(0), &[A, B, m, other]);
    book.begin_frame();
    let mut pins = FramePins::default();
    // Ô bị pin (một viewport, một attachment) không thả được.
    book.acquire(A, TargetKind::Viewport, &mut pins)
        .expect("ô cùng khoá");
    book.acquire(other, TargetKind::MsaaAttachment, &mut pins)
        .expect("ô cùng khoá");
    let held = (quota.held(), book.bytes());
    assert_eq!(book.idle_reclaimable(&pins), m.bytes() + B.bytes());
    assert_eq!((quota.held(), book.bytes()), held, "phép đọc đã thả");
    // Thang thật thả đúng ngần ấy, theo thứ tự này, rồi hết.
    assert_eq!(book.release_idle_msaa(&pins), m.bytes());
    assert_eq!(book.idle_reclaimable(&pins), B.bytes());
    assert_eq!(book.release_idle_msaa(&pins), 0);
    assert_eq!(book.release_idle(&pins), B.bytes());
    assert_eq!(book.idle_reclaimable(&pins), 0);
    let scanned = book.slots_scanned();
    assert_eq!(book.release_idle(&pins), 0);
    assert_eq!(book.slots_scanned(), scanned, "hết ô rảnh: không duyệt");
    end(&mut book, clock.at(1), pins);
}

/// Không giữ ô nhiều mẫu nào (luôn vậy ở `Off`) thì `release_idle_msaa` không duyệt ô nào, dù pool có bao nhiêu texture
/// viewport rảnh; có một attachment thì duyệt, và thôi duyệt ngay khi nó đã thả. Attachment bị hạn mức từ chối cuối khung
/// cũng rời bộ đếm.
#[test]
fn release_idle_msaa_scans_nothing_without_attachments() {
    let clock = Clock::new();
    let quota = FakeQuota::with_quota(u64::MAX);
    let mut book = new_book(IdlePolicy::ADR, Some(&quota));
    let m = TargetDesc::msaa((10, 10), FMT);
    let pins = FramePins::default();
    frame(&mut book, clock.at(0), &[A, A, B]);
    assert_eq!(book.release_idle_msaa(&pins), 0);
    assert_eq!(book.slots_scanned(), 0, "chỉ có viewport");
    frame(&mut book, clock.at(1), &[A, A, B, m]);
    assert_eq!(book.release_idle_msaa(&pins), m.bytes());
    assert_eq!(book.slots_scanned(), 4, "có một attachment");
    assert_eq!(book.release_idle_msaa(&pins), 0);
    assert_eq!(book.slots_scanned(), 4, "attachment đã thả");
    quota.set_deny(true);
    frame(&mut book, clock.at(2), &[m]);
    assert!(!book.has_idle(&m), "bị hạn mức từ chối");
    assert_eq!(book.release_idle_msaa(&pins), 0);
    assert_eq!(book.slots_scanned(), 4, "attachment bị từ chối");
}

#[test]
fn release_idle_never_frees_pinned_slots() {
    let clock = Clock::new();
    let quota = FakeQuota::with_quota(1 << 20);
    let mut book = new_book(IdlePolicy::ADR, Some(&quota));
    frame(&mut book, clock.at(0), &[A, B]);
    book.begin_frame();
    let mut pins = FramePins::default();
    let a = book
        .acquire(A, TargetKind::Viewport, &mut pins)
        .expect("cấp ô");
    let c = book
        .acquire(
            TargetDesc::viewport((4, 4), FMT),
            TargetKind::Viewport,
            &mut pins,
        )
        .expect("cấp ô");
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

/// ADR 0020 QĐ-6, tính tay: depth 4 byte mỗi mẫu; cả ô 3D ở 4 mẫu (màu, depth, ảnh kết quả) tốn 36 byte mỗi pixel, tức
/// 33.177.600 B ở 1280×720 và 74.649.600 B ở 1920×1080. Ở 1 mẫu tốn 8.
#[test]
fn depth_bytes_match_the_3d_budget_table() {
    let scene = |size, samples| {
        let color = TargetDesc::viewport(size, FMT).bytes();
        let depth = TargetDesc::depth(size, samples).bytes();
        let msaa = TargetDesc::msaa(size, FMT).bytes();
        color + depth + if samples > 1 { msaa } else { 0 }
    };
    assert_eq!(TargetDesc::depth((1920, 1080), 1).bytes(), 8_294_400);
    assert_eq!(TargetDesc::depth((1920, 1080), 4).bytes(), 33_177_600);
    assert_eq!(scene((1280, 720), 4), 33_177_600);
    assert_eq!(scene((1920, 1080), 4), 74_649_600);
    assert_eq!(scene((1280, 720), 1), 1280 * 720 * 8);
}

/// Depth cùng cỡ, cùng số byte với target màu vẫn là khoá khác: không ô nào được dùng lẫn. Ô depth rảnh dùng lại được và
/// byte của nó nằm trong phần giữ của sổ.
#[test]
fn idle_depth_is_reused_only_as_depth() {
    let clock = Clock::new();
    let quota = FakeQuota::with_quota(1 << 20);
    let mut book = new_book(IdlePolicy::ADR, Some(&quota));
    let color = TargetDesc::msaa((20, 20), FMT);
    let depth = TargetDesc::depth((20, 20), 4);
    assert_eq!(color.bytes(), depth.bytes());
    let first = frame(&mut book, clock.at(0), &[depth])[0];
    assert!(first.created);
    assert_eq!(quota.held(), 6400, "20 × 20 × 4 mẫu × 4 byte");
    let second = frame(&mut book, clock.at(8), &[color, depth]);
    assert!(second[0].created, "màu không lấy ô depth");
    assert!(!second[1].created, "depth lấy lại ô của nó");
    assert_eq!(second[1].slot, first.slot);
}

/// Pool tạo texture `Depth32Float` thật ở 1 và 4 mẫu, không lỗi validation, đính được vào render pass cùng một màu với
/// thao tác của ADR 0020 QĐ-3 (xoá về 0, bỏ sau pass).
#[test]
fn pool_creates_depth_textures_the_device_accepts() {
    use crate::gpu::scope::with_frame_scopes;
    use crate::gpu::targets::{TargetPool, output_format};
    let _gpu = crate::gpu::test_gpu();
    let Some((device, queue)) = crate::gpu::format_tests::software_device() else {
        return;
    };
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let output = output_format(format).expect("4 B/px");
    for samples in [1, 4] {
        let (made, errors) = with_frame_scopes(&device, || {
            let mut pool = TargetPool::new(&device, format, output, Default::default());
            let mut pins = FramePins::default();
            pool.begin_frame();
            let color = TargetDesc {
                samples,
                ..TargetDesc::msaa((20, 20), output)
            };
            let depth = TargetDesc::depth((20, 20), samples);
            let color = pool
                .acquire(&device, color, TargetKind::MsaaAttachment, &mut pins)
                .expect("màu");
            let depth = pool
                .acquire(&device, depth, TargetKind::Depth, &mut pins)
                .expect("depth");
            let mut encoder = device.create_command_encoder(&Default::default());
            drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("depth attachment"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: pool.view(color),
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: pool.view(depth),
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            }));
            queue.submit([encoder.finish()]);
            let texture = &pool.target(depth).texture;
            let made = (texture.format(), texture.sample_count(), pool.bytes());
            pool.end_frame(Instant::now, pins);
            made
        });
        assert_eq!(errors, Default::default(), "{samples} mẫu");
        let bytes = 2 * 20 * 20 * 4 * u64::from(samples);
        assert_eq!(made, (wgpu::TextureFormat::Depth32Float, samples, bytes));
    }
}

#[test]
fn target_bytes_follow_size_format_and_samples() {
    assert_eq!(TargetDesc::viewport((3, 5), FMT).bytes(), 60);
    assert_eq!(TargetDesc { samples: 4, ..A }.bytes(), 20 * 20 * 4 * 4);
    let huge = TargetDesc {
        size: (u32::MAX, u32::MAX),
        samples: u32::MAX,
        ..A
    };
    assert_eq!(huge.bytes(), u64::MAX);
    assert!(
        TargetDesc::scene((1, 1), FMT)
            .usage
            .contains(TargetUsage::COPY_SRC)
    );
    assert!(!A.usage.contains(TargetUsage::COPY_SRC));
    assert!(A.usage.contains(TargetUsage::NONE));
}

/// WP-MSAA 7.1: byte của mọi đích theo định dạng thật của bộ vẽ (`output_format`), không hằng 4 B/px.
/// Tính tay: 1920 × 1080 × 4 mẫu = 8.294.400 mẫu; × 8 B = 66.355.200 B, × 4 B = 33.177.600 B (31,64 MiB, bảng
/// 7.1). `R` và viewport cùng cỡ 1 mẫu: 16.588.800 B ở 8 B/px. Định dạng không có số byte mỗi pixel bị từ chối
/// có tên. Đỏ trước b1: `TargetFormat` không mang số byte, sổ chỉ biết 4 B/px.
#[test]
fn output_bytes_follow_the_target_format() {
    use crate::error::Error;
    use crate::gpu::retained::policy::scene_bytes;
    use crate::gpu::targets::output_format;
    let wide = output_format(wgpu::TextureFormat::Rgba16Float).expect("8 B/px");
    let srgb = output_format(wgpu::TextureFormat::Bgra8UnormSrgb).expect("4 B/px");
    assert_eq!(wide, TargetFormat::Output { bytes_per_pixel: 8 });
    assert_eq!(srgb, FMT);
    let size = (1920, 1080);
    let four = |format| TargetDesc {
        samples: 4,
        usage: TargetUsage::ATTACHMENT,
        ..TargetDesc::viewport(size, format)
    };
    assert_eq!(four(wide).bytes(), 66_355_200);
    assert_eq!(four(srgb).bytes(), 33_177_600);
    assert_eq!(TargetDesc::msaa(size, wide), four(wide));
    assert_eq!(TargetDesc::msaa(size, wide).bytes(), 66_355_200);
    assert_eq!(TargetDesc::msaa(size, srgb).bytes(), 33_177_600);
    assert_eq!(TargetDesc::viewport(size, wide).bytes(), 16_588_800);
    assert_eq!(TargetDesc::scene(size, wide).bytes(), 16_588_800);
    assert_eq!(scene_bytes(size, wide), 16_588_800);
    assert_eq!(scene_bytes(size, srgb), 8_294_400);
    for format in [
        wgpu::TextureFormat::Depth24PlusStencil8,
        wgpu::TextureFormat::Bc1RgbaUnormSrgb,
    ] {
        let got = output_format(format);
        let named = matches!(&got, Err(Error::Surface(m)) if m.contains(&format!("{format:?}")));
        assert!(named, "{format:?}: {got:?}");
    }
}

/// `checked_bytes` trả `Some(0)` cho cỡ 0 (tích không tràn), nên phép tính byte không tự chặn được attachment cỡ 0;
/// `TargetDesc::msaa` chặn nó bằng `debug_assert!` (WP-MSAA I-11: cỡ khác 0). Chỉ có ở bản debug.
#[test]
#[cfg(debug_assertions)]
fn msaa_attachment_of_zero_size_is_a_programming_error() {
    assert_eq!(TargetDesc::viewport((0, 4), FMT).checked_bytes(), Some(0));
    for size in [(0, 4), (4, 0), (0, 0)] {
        let got = std::panic::catch_unwind(|| TargetDesc::msaa(size, FMT));
        assert!(
            got.is_err(),
            "{size:?}: attachment cỡ 0 phải panic ở bản debug"
        );
    }
    assert_eq!(TargetDesc::msaa((1, 1), FMT).bytes(), 16);
}

#[test]
fn target_usage_flags_are_distinct_bits() {
    let flags = [
        TargetUsage::ATTACHMENT,
        TargetUsage::SAMPLED,
        TargetUsage::COPY_SRC,
        TargetUsage::COPY_DST,
        TargetUsage::TRANSIENT,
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
    let scene = ensure(&mut book, A);
    book.begin_frame();
    let mut pins = FramePins::default();
    let lent = book
        .acquire(A, TargetKind::Viewport, &mut pins)
        .expect("cấp ô");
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
fn engine_cache_quota_tracks_the_book() {
    let ledger = MemoryLedger::new();
    let link = CacheLink::register(
        &ledger,
        CacheDesc::new("macon.viewport_pool", CacheKind::GpuLayer),
    )
    .expect("đăng ký");
    let mut book: PoolBook<EngineCache> = PoolBook::new(IdlePolicy::ADR);
    book.attach(EngineCache::new(link));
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
    book.acquire(A, TargetKind::Viewport, &mut pins)
        .expect("cấp ô");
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

// ------------------------------------------------------------------------- mô hình tham chiếu (4.4)

/// Số kịch bản của mỗi mô hình (≥ 2.000) và số thao tác mỗi kịch bản.
const SEEDS: u64 = 2_000;
const STEPS: usize = 200;

/// xorshift64* (seed cố định; không thêm dependency).
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).max(1))
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }
    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len() as u64) as usize]
    }
}

/// Trạng thái ô của mô hình, viết lại độc lập theo bảng 4.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MState {
    InUse {
        reserved: bool,
    },
    Idle {
        idle: u32,
        since: Instant,
        reserved: bool,
    },
    Persistent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MSlot {
    desc: TargetDesc,
    kind: TargetKind,
    state: MState,
}

impl MSlot {
    fn reserved(&self) -> bool {
        matches!(
            self.state,
            MState::InUse { reserved: true } | MState::Idle { reserved: true, .. }
        )
    }
}

/// Sổ hạn mức của mô hình (`QuotaBook {quota, held}` của 4.4, cộng cờ từ chối).
#[derive(Debug, Clone, Copy)]
struct MQuota {
    quota: u64,
    held: u64,
    deny: bool,
}

/// Mô hình pool: một `Vec` bản ghi, không tối ưu. `since` ghi bằng `t` mô hình tự giữ ở lần chuyển rảnh.
struct Model {
    slots: Vec<Option<MSlot>>,
    policy: IdlePolicy,
    memory: Option<MQuota>,
    created: u64,
    viewport_created: u64,
    in_frame: bool,
    /// Ô cấp trong khung đang mở (pin của khung).
    pinned: Vec<usize>,
    scene_pinned: bool,
    /// Số lần cắt thả một ô nhiều mẫu khi còn ô rảnh khác cũng thả được (WP-MSAA 3.7: thứ tự có tác dụng).
    msaa_first: u64,
}

impl Model {
    fn new(policy: IdlePolicy) -> Self {
        Self {
            slots: Vec::new(),
            policy,
            memory: None,
            created: 0,
            viewport_created: 0,
            in_frame: false,
            pinned: Vec::new(),
            scene_pinned: false,
            msaa_first: 0,
        }
    }

    fn reserved_sum(&self) -> u64 {
        self.slots
            .iter()
            .flatten()
            .filter(|s| s.reserved())
            .map(|s| s.desc.bytes())
            .sum()
    }

    fn drop_slot(&mut self, i: usize) {
        let Some(slot) = self.slots[i].take() else {
            return;
        };
        if slot.reserved()
            && let Some(m) = self.memory.as_mut()
        {
            m.held -= slot.desc.bytes();
        }
    }

    fn put(&mut self, slot: MSlot) -> usize {
        self.created += 1;
        match self.slots.iter().position(Option::is_none) {
            Some(i) => {
                self.slots[i] = Some(slot);
                i
            }
            None => {
                self.slots.push(Some(slot));
                self.slots.len() - 1
            }
        }
    }

    fn attach(&mut self, quota: u64) {
        for i in 0..self.slots.len() {
            self.drop_slot(i);
        }
        self.memory = Some(MQuota {
            quota,
            held: 0,
            deny: false,
        });
    }

    fn begin(&mut self) {
        self.in_frame = true;
    }

    fn acquire(&mut self, desc: TargetDesc, kind: TargetKind) -> Result<(usize, bool), TooLarge> {
        if !representable(desc) {
            return Err(TooLarge);
        }
        // S3 + acquire khớp khoá đầy đủ: idle nhỏ nhất, rồi chỉ số nhỏ nhất.
        let mut best: Option<(u32, usize)> = None;
        for (i, slot) in self.slots.iter().enumerate() {
            if let Some(MSlot {
                desc: d,
                state: MState::Idle { idle, .. },
                ..
            }) = slot
                && *d == desc
                && best.is_none_or(|b| (*idle, i) < b)
            {
                best = Some((*idle, i));
            }
        }
        if let Some((_, i)) = best {
            let slot = self.slots[i].as_mut().expect("ứng viên sống");
            let reserved = slot.reserved();
            slot.state = MState::InUse { reserved };
            slot.kind = kind;
            self.pinned.push(i);
            return Ok((i, false));
        }
        // S0 + acquire: tạo.
        if kind == TargetKind::Viewport {
            self.viewport_created += 1;
        }
        let i = self.put(MSlot {
            desc,
            kind,
            state: MState::InUse { reserved: false },
        });
        self.pinned.push(i);
        Ok((i, true))
    }

    fn persistent(&self) -> Option<usize> {
        self.slots
            .iter()
            .position(|s| s.is_some_and(|s| s.state == MState::Persistent))
    }

    /// S4: cùng mô tả thì dùng lại; khác thì thay, trừ khi `R` đang bị pin (hoãn, giữ ô cũ).
    fn ensure_persistent(&mut self, desc: TargetDesc) -> Result<Ensured, TooLarge> {
        if !representable(desc) {
            return Err(TooLarge);
        }
        let ready = |i: usize, created| {
            Ok(Ensured::Ready(Acquired {
                slot: PoolSlot(i as u32),
                created,
            }))
        };
        if let Some(i) = self.persistent() {
            if self.slots[i].is_some_and(|s| s.desc == desc) {
                return ready(i, false);
            }
            if self.scene_pinned {
                return Ok(Ensured::Deferred {
                    kept: PoolSlot(i as u32),
                });
            }
            self.drop_slot(i);
        }
        let i = self.put(MSlot {
            desc,
            kind: TargetKind::Scene,
            state: MState::Persistent,
        });
        ready(i, true)
    }

    fn drop_persistent(&mut self, scene_pinned: bool) -> DropOutcome {
        match self.persistent() {
            None => DropOutcome::Absent,
            Some(_) if scene_pinned => DropOutcome::Deferred,
            Some(i) => {
                self.drop_slot(i);
                DropOutcome::Dropped
            }
        }
    }

    fn release_idle(&mut self, pinned: &[usize]) {
        for i in 0..self.slots.len() {
            let transient = self.slots[i].is_some_and(|s| s.state != MState::Persistent);
            if transient && !pinned.contains(&i) {
                self.drop_slot(i);
            }
        }
    }

    /// Trả đặt trước của mọi ô nhiều mẫu đang dùng (b5). Trả số ô đã trả.
    fn unreserve_msaa(&mut self) -> u64 {
        let mut returned = 0;
        for i in 0..self.slots.len() {
            if let Some(slot) = self.slots[i].as_mut()
                && slot.desc.samples != 1
                && slot.state == (MState::InUse { reserved: true })
            {
                slot.state = MState::InUse { reserved: false };
                let bytes = slot.desc.bytes();
                if let Some(m) = self.memory.as_mut() {
                    m.held -= bytes;
                }
                returned += 1;
            }
        }
        returned
    }

    /// Bước 3: cắt ô `Idle` đã đặt trước, không bị pin: hết các ô nhiều mẫu (WP-MSAA 3.7) rồi mới tới ô khác;
    /// trong mỗi nhóm theo khoá (idle lớn, since cũ, chỉ số lớn).
    fn trim(&mut self, pinned: &[usize]) {
        let Some(quota) = self.memory.map(|m| m.quota) else {
            return;
        };
        let group = |multisampled: bool| {
            let mut order: Vec<(u32, Instant, usize)> = self
                .slots
                .iter()
                .enumerate()
                .filter_map(|(i, s)| match s {
                    Some(MSlot {
                        desc,
                        state:
                            MState::Idle {
                                idle,
                                since,
                                reserved: true,
                            },
                        ..
                    }) if !pinned.contains(&i) && (desc.samples != 1) == multisampled => {
                        Some((*idle, *since, i))
                    }
                    _ => None,
                })
                .collect();
            order.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(b.2.cmp(&a.2)));
            order
        };
        let (multisampled, others) = (group(true), group(false));
        let others_left = !others.is_empty();
        let order: Vec<_> = multisampled.into_iter().chain(others).collect();
        for (_, _, i) in order {
            if self.reserved_sum() <= quota {
                break;
            }
            if others_left && self.slots[i].is_some_and(|s| s.desc.samples != 1) {
                self.msaa_first += 1;
            }
            self.drop_slot(i);
        }
    }

    /// `end_frame`; trả (nợ, số lần đọc đồng hồ).
    fn end(&mut self, t: Instant) -> (u64, u32) {
        self.in_frame = false;
        let debt = match self.memory {
            Some(m) => self
                .slots
                .iter()
                .flatten()
                .filter(|s| s.state == MState::InUse { reserved: true })
                .map(|s| s.desc.bytes())
                .sum::<u64>()
                .saturating_sub(m.quota),
            None => 0,
        };
        let any_transient = self
            .slots
            .iter()
            .flatten()
            .any(|s| s.state != MState::Persistent);
        if any_transient {
            // S3, ô không dùng trong khung (đã Idle trước lần gọi).
            for i in 0..self.slots.len() {
                let Some(MSlot {
                    state:
                        MState::Idle {
                            idle,
                            since,
                            reserved,
                        },
                    ..
                }) = self.slots[i]
                else {
                    continue;
                };
                let n = idle + 1;
                let age = t.saturating_duration_since(since);
                if n > self.policy.n_idle || age >= self.policy.t_idle {
                    self.drop_slot(i);
                } else if let Some(slot) = self.slots[i].as_mut() {
                    slot.state = MState::Idle {
                        idle: n,
                        since,
                        reserved,
                    };
                }
            }
            // S1, S2. Attachment nhiều mẫu nhường (WP-MSAA 3.7): trả đặt trước, rồi xin sau mọi ô 1 mẫu.
            self.unreserve_msaa();
            let in_use = |multisampled: bool| {
                let slots = self.slots.iter().enumerate();
                slots
                    .filter(move |(_, s)| {
                        s.is_some_and(|s| {
                            matches!(s.state, MState::InUse { .. })
                                && (s.desc.samples != 1) == multisampled
                        })
                    })
                    .map(|(i, _)| i)
            };
            let order: Vec<usize> = in_use(false).chain(in_use(true)).collect();
            for i in order {
                let Some(slot) = self.slots[i] else {
                    continue;
                };
                let MState::InUse { reserved } = slot.state else {
                    continue;
                };
                let bytes = slot.desc.bytes();
                let keep = match (reserved, self.memory.as_mut()) {
                    (true, _) => Some(true),
                    (false, Some(m)) => {
                        if !m.deny && m.held + bytes <= m.quota {
                            m.held += bytes;
                            Some(true)
                        } else {
                            None
                        }
                    }
                    (false, None) => Some(false),
                };
                self.slots[i] = keep.map(|reserved| MSlot {
                    state: MState::Idle {
                        idle: 0,
                        since: t,
                        reserved,
                    },
                    ..slot
                });
            }
            self.trim(&[]);
        }
        self.slots.retain(Option::is_some);
        self.pinned.clear();
        self.scene_pinned = false;
        (debt, u32::from(any_transient))
    }

    /// `fit_to_quota`; trả số lần đọc đồng hồ.
    fn fit(&mut self, t: Instant) -> u32 {
        let pinned = self.pinned.clone();
        let any_idle = self
            .slots
            .iter()
            .flatten()
            .any(|s| matches!(s.state, MState::Idle { .. }));
        if any_idle {
            for i in 0..self.slots.len() {
                if let Some(MSlot {
                    state: MState::Idle { since, .. },
                    ..
                }) = self.slots[i]
                    && t.saturating_duration_since(since) >= self.policy.t_idle
                    && !pinned.contains(&i)
                {
                    self.drop_slot(i);
                }
            }
        }
        self.trim(&pinned);
        u32::from(any_idle)
    }
}

/// Mô tả biểu diễn được: `w·h·4·samples` (tính trong `u128`) không vượt `u64::MAX`.
fn representable(desc: TargetDesc) -> bool {
    let bytes = u128::from(desc.size.0) * u128::from(desc.size.1) * 4 * u128::from(desc.samples);
    bytes <= u128::from(u64::MAX)
}

fn project(state: SlotState) -> MState {
    match state {
        SlotState::InUse { reserved } => MState::InUse { reserved },
        SlotState::Idle {
            idle,
            since,
            reserved,
        } => MState::Idle {
            idle,
            since,
            reserved,
        },
        SlotState::Persistent(_) => MState::Persistent,
    }
}

/// Cài đặt thật + sổ giả, cùng giao diện với mô hình cho các ca cố định.
struct Real {
    book: PoolBook<FakeQuota>,
    pins: FramePins,
    fake: Option<FakeQuota>,
}

/// Hai bên (cài đặt, mô hình) chạy cùng chuỗi thao tác của ca cố định.
trait Pool {
    fn begin(&mut self);
    fn take(&mut self, desc: TargetDesc) -> (usize, bool);
    fn end_at(&mut self, t: Instant) -> (u64, u32);
    fn fit_at(&mut self, t: Instant) -> u32;
    fn viewports_created(&self) -> u64;
    fn transients(&self) -> usize;
    fn held_bytes(&self) -> u64;
}

impl Pool for Real {
    fn begin(&mut self) {
        self.book.begin_frame();
    }
    fn take(&mut self, desc: TargetDesc) -> (usize, bool) {
        let got = self
            .book
            .acquire(desc, TargetKind::Viewport, &mut self.pins)
            .expect("cấp ô");
        (got.slot.0 as usize, got.created)
    }
    fn end_at(&mut self, t: Instant) -> (u64, u32) {
        let pins = std::mem::take(&mut self.pins);
        let (out, reads) = end(&mut self.book, t, pins);
        (out.debt, reads)
    }
    fn fit_at(&mut self, t: Instant) -> u32 {
        fit(&mut self.book, t, &FramePins::EMPTY)
    }
    fn viewports_created(&self) -> u64 {
        self.book.viewport_created()
    }
    fn transients(&self) -> usize {
        self.book.transient_count(TargetKind::Viewport)
    }
    fn held_bytes(&self) -> u64 {
        self.fake.as_ref().map_or(0, FakeQuota::held)
    }
}

impl Pool for Model {
    fn begin(&mut self) {
        Model::begin(self);
    }
    fn take(&mut self, desc: TargetDesc) -> (usize, bool) {
        self.acquire(desc, TargetKind::Viewport)
            .expect("mô tả của ca cố định")
    }
    fn end_at(&mut self, t: Instant) -> (u64, u32) {
        self.end(t)
    }
    fn fit_at(&mut self, t: Instant) -> u32 {
        self.fit(t)
    }
    fn viewports_created(&self) -> u64 {
        self.viewport_created
    }
    fn transients(&self) -> usize {
        self.slots
            .iter()
            .flatten()
            .filter(|s| s.state != MState::Persistent && s.kind == TargetKind::Viewport)
            .count()
    }
    fn held_bytes(&self) -> u64 {
        self.memory.map_or(0, |m| m.held)
    }
}

fn real(policy: IdlePolicy, quota: Option<u64>) -> Real {
    let fake = quota.map(FakeQuota::with_quota);
    Real {
        book: new_book(policy, fake.as_ref()),
        pins: FramePins::default(),
        fake,
    }
}

fn model(policy: IdlePolicy, quota: Option<u64>) -> Model {
    let mut model = Model::new(policy);
    if let Some(quota) = quota {
        model.attach(quota);
    }
    model
}

/// Kịch bản bảng 2.3 (c): 60 khung cách 16 ms; `Some(desc)` = khung có một viewport.
fn table_c_frames(column: usize) -> Vec<Option<TargetDesc>> {
    (0..60u32)
        .map(|i| match column {
            // p = 1, 2, 3, 5, 60: cỡ (20 + 4·(i mod p)) × 20.
            0..=4 => {
                let p = [1, 2, 3, 5, 60][column];
                Some(TargetDesc::viewport((20 + 4 * (i % p), 20), FMT))
            }
            // Có/vắng xen kẽ, vắng 1, 2, 3 khung.
            _ => {
                let gap = column as u32 - 4;
                (i % (gap + 1) == 0).then_some(TargetDesc::viewport((20, 20), FMT))
            }
        })
        .collect()
}

fn run_frames(pool: &mut dyn Pool, clock: &Clock, frames: &[Option<TargetDesc>]) -> u64 {
    for (i, f) in frames.iter().enumerate() {
        pool.begin();
        if let Some(desc) = f {
            pool.take(*desc);
        }
        pool.end_at(clock.at(i as u64 * 16));
    }
    pool.viewports_created()
}

/// Bảng 2.3 (c), cột theo thứ tự: p = 1, 2, 3, 5, 60; vắng 1, 2, 3 khung.
const TABLE_C_MEASURED_TODAY: [u64; 8] = [1, 60, 60, 60, 60, 30, 20, 15];
const TABLE_C_MODEL_ADR: [u64; 8] = [1, 2, 3, 60, 60, 1, 1, 15];

#[test]
fn table_c_matches_the_plan_in_the_model_and_the_book() {
    let ample = Some(1u64 << 30);
    let cases: [(&str, IdlePolicy, Option<u64>, [u64; 8]); 4] = [
        // Dòng "Mô hình" của kế hoạch (N_IDLE = 2, hạn mức đủ, đồng hồ giả).
        ("adr, hạn mức đủ", IdlePolicy::ADR, ample, TABLE_C_MODEL_ADR),
        // Hạn mức 0: không giữ gì qua khung, mọi khung có viewport tạo texture.
        (
            "adr, hạn mức 0",
            IdlePolicy::ADR,
            Some(0),
            [60, 60, 60, 60, 60, 30, 20, 15],
        ),
        // Chính sách b2 (hành vi hôm nay): bằng dòng "đo" của kế hoạch.
        (
            "legacy, hạn mức đủ",
            IdlePolicy::LEGACY,
            ample,
            TABLE_C_MEASURED_TODAY,
        ),
        // Không gắn sổ (chỉ test): giữ như hạn mức đủ.
        ("adr, không sổ", IdlePolicy::ADR, None, TABLE_C_MODEL_ADR),
    ];
    for (name, policy, quota, expected) in cases {
        let clock = Clock::new();
        let mut from_model = [0; 8];
        let mut from_book = [0; 8];
        for column in 0..8 {
            let frames = table_c_frames(column);
            from_model[column] = run_frames(&mut model(policy, quota), &clock, &frames);
            from_book[column] = run_frames(&mut real(policy, quota), &clock, &frames);
        }
        println!("MODEL pool table_c case=\"{name}\" model={from_model:?} book={from_book:?}");
        assert_eq!(from_model, expected, "{name}: mô hình");
        assert_eq!(from_book, expected, "{name}: cài đặt");
    }
}

/// `ViewportPool` của `main` (`3ec7ca5`, `gpu/viewport.rs`) chép lại trên CPU, chỉ phần sổ: khoá theo cỡ, ô
/// đầu tiên khớp; cuối khung (1) thả ô không dùng, (2) cắt ô đã đặt trước theo hạn mức THEO CHỈ SỐ TĂNG, rồi
/// (3) `try_reserve` ô dùng trong khung (được thì giữ, không thì thả), (4) dồn ô. Khác bảng 4.2 (đặt trước
/// rồi mới cắt, cắt chỉ số lớn trước) khi hạn mức thiếu: báo cáo phần 1 mục 11.7 điểm 2.
#[derive(Default)]
struct OldPool {
    entries: Vec<Option<(TargetDesc, bool, bool)>>,
    created: u64,
    fake: Option<FakeQuota>,
}

impl OldPool {
    fn held(&self) -> u64 {
        self.entries
            .iter()
            .flatten()
            .filter(|e| e.2)
            .map(|e| e.0.bytes())
            .sum()
    }

    fn drop_entry(&mut self, slot: usize) {
        if let Some((desc, _, true)) = self.entries[slot].take()
            && let Some(fake) = &mut self.fake
        {
            fake.release(desc.bytes());
        }
    }

    fn trim(&mut self) {
        let Some(quota) = self.fake.as_ref().map(Quota::quota) else {
            return;
        };
        let mut held = self.held();
        for slot in 0..self.entries.len() {
            if held <= quota {
                break;
            }
            if let Some((desc, false, true)) = self.entries[slot] {
                held -= desc.bytes();
                self.drop_entry(slot);
            }
        }
    }
}

impl Pool for OldPool {
    fn begin(&mut self) {}
    fn take(&mut self, desc: TargetDesc) -> (usize, bool) {
        if let Some(slot) = self
            .entries
            .iter()
            .position(|e| e.is_some_and(|e| !e.1 && e.0 == desc))
        {
            if let Some(e) = &mut self.entries[slot] {
                e.1 = true;
            }
            return (slot, false);
        }
        self.created += 1;
        let entry = Some((desc, true, false));
        if let Some(free) = self.entries.iter().position(Option::is_none) {
            self.entries[free] = entry;
            (free, true)
        } else {
            self.entries.push(entry);
            (self.entries.len() - 1, true)
        }
    }
    fn end_at(&mut self, _t: Instant) -> (u64, u32) {
        for slot in 0..self.entries.len() {
            if self.entries[slot].is_some_and(|e| !e.1) {
                self.drop_entry(slot);
            }
        }
        for e in self.entries.iter_mut().flatten() {
            if e.2 {
                e.1 = false;
            }
        }
        self.trim();
        for slot in 0..self.entries.len() {
            let Some((desc, true, _)) = self.entries[slot] else {
                continue;
            };
            let keep = self
                .fake
                .as_mut()
                .is_none_or(|fake| fake.try_reserve(desc.bytes()));
            if keep {
                self.entries[slot] = Some((desc, false, true));
            } else {
                self.entries[slot] = Some((desc, false, false));
                self.drop_entry(slot);
            }
        }
        self.entries.retain(Option::is_some);
        (0, 0)
    }
    fn fit_at(&mut self, _t: Instant) -> u32 {
        self.trim();
        0
    }
    fn viewports_created(&self) -> u64 {
        self.created
    }
    fn transients(&self) -> usize {
        self.entries.iter().flatten().count()
    }
    fn held_bytes(&self) -> u64 {
        self.fake.as_ref().map_or(0, FakeQuota::held)
    }
}

/// Khung của ca hạn mức thiếu: ba cỡ viewport A (1.600 B), B (1.920 B), C (2.240 B), nhiều viewport mỗi khung,
/// tập và thứ tự đổi theo chu kỳ 4 khung; 24 khung.
fn short_quota_frames() -> Vec<Vec<TargetDesc>> {
    const C: TargetDesc = TargetDesc::viewport((28, 20), FMT);
    (0..24)
        .map(|i| match i % 4 {
            0 | 1 => vec![A, B, C],
            2 => vec![B, C],
            _ => vec![C, A],
        })
        .collect()
}

/// Bên chạy ca hạn mức thiếu: một `Pool` mà test đọc và đổi được hạn mức của sổ.
trait ShortQuota: Pool {
    fn quota(&self) -> u64;
    fn set_quota(&mut self, quota: u64);
}

impl ShortQuota for Real {
    fn quota(&self) -> u64 {
        self.fake.as_ref().map_or(u64::MAX, Quota::quota)
    }
    fn set_quota(&mut self, quota: u64) {
        if let Some(fake) = &self.fake {
            fake.set_quota(quota);
        }
    }
}

impl ShortQuota for Model {
    fn quota(&self) -> u64 {
        self.memory.map_or(u64::MAX, |m| m.quota)
    }
    fn set_quota(&mut self, quota: u64) {
        if let Some(memory) = &mut self.memory {
            memory.quota = quota;
        }
    }
}

impl ShortQuota for OldPool {
    fn quota(&self) -> u64 {
        self.fake.as_ref().map_or(u64::MAX, Quota::quota)
    }
    fn set_quota(&mut self, quota: u64) {
        if let Some(fake) = &self.fake {
            fake.set_quota(quota);
        }
    }
}

/// Chạy `frames` trên `pool`; hạn mức đổi thành `cut` (nếu có) trước khung 12, rồi `fit_to_quota` (điểm kiểm
/// sau sự kiện). Trả `viewport_textures_created` và số ô viewport sau mỗi khung; kiểm `held ≤ quota` sau mỗi
/// khung.
fn run_short_quota(
    pool: &mut dyn ShortQuota,
    cut: Option<u64>,
    clock: &Clock,
    frames: &[Vec<TargetDesc>],
) -> Vec<(u64, usize)> {
    let mut out = Vec::new();
    for (i, descs) in frames.iter().enumerate() {
        let t = clock.at(i as u64 * 16);
        if i == 12
            && let Some(cut) = cut
        {
            pool.set_quota(cut);
            pool.fit_at(t);
            assert!(pool.held_bytes() <= pool.quota(), "sau cắt: held > quota");
        }
        pool.begin();
        for desc in descs {
            pool.take(*desc);
        }
        pool.end_at(t);
        assert!(pool.held_bytes() <= pool.quota(), "khung {i}: held > quota");
        out.push((pool.viewports_created(), pool.transients()));
    }
    out
}

/// PM 2026-12-16 (điểm 2 của báo cáo RT1-b phần 1): `IdlePolicy::LEGACY` khi hạn mức của pool thiếu (ép cắt),
/// nhiều viewport, nhiều khung. Sổ khớp mô hình bảng 4.2 từng khung; số texture tạo và giữ của sổ và của
/// `ViewportPool` cũ (`OldPool`) được ghi (`MEASURED`), không khẳng định bằng nhau: thứ tự đặt trước/cắt khác
/// nhau là thay đổi đã chấp nhận (chỉ đổi số texture giữ/tạo lại; ảnh do A/B `rt1_ab_short_pool_quota` kiểm).
/// Hạn mức: 0, 1.600 (một A), 4.000 (hai ô nhỏ), 5.800 (đủ cả ba: 5.760), và 5.800 cắt về 1.920 trước khung 12.
#[test]
fn legacy_short_quota_matches_the_model_and_counts_textures() {
    let frames = short_quota_frames();
    let clock = Clock::new();
    for (start, cut) in [
        (0, None),
        (1_600, None),
        (4_000, None),
        (5_800, None),
        (5_800, Some(1_920)),
    ] {
        let from_book = run_short_quota(
            &mut real(IdlePolicy::LEGACY, Some(start)),
            cut,
            &clock,
            &frames,
        );
        let from_model = run_short_quota(
            &mut model(IdlePolicy::LEGACY, Some(start)),
            cut,
            &clock,
            &frames,
        );
        let mut old = OldPool {
            fake: Some(FakeQuota::with_quota(start)),
            ..OldPool::default()
        };
        let from_old = run_short_quota(&mut old, cut, &clock, &frames);
        let last = |v: &[(u64, usize)]| v.last().copied().unwrap_or_default();
        println!(
            "MEASURED rt1 legacy_short_quota quota={start} cut={cut:?} book_created={} book_kept={} \
             old_created={} old_kept={} differing_frames={}",
            last(&from_book).0,
            last(&from_book).1,
            last(&from_old).0,
            last(&from_old).1,
            from_book
                .iter()
                .zip(&from_old)
                .filter(|(a, b)| a != b)
                .count()
        );
        assert_eq!(from_book, from_model, "quota={start} cut={cut:?}");
    }
}

/// T-idle-first (3.2, 7.1): khung 1 có viewport, khung 2 không viewport lúc `+gap`, khung 3 có lại. Trả
/// (số ô viewport và byte giữ sau khung 2, `viewport_textures_created` sau khung 3, số lần đọc đồng hồ ở khung 2).
fn idle_first(pool: &mut dyn Pool, gap_ms: u64) -> (usize, u64, u64, u32) {
    let clock = Clock::new();
    pool.begin();
    pool.take(A);
    pool.end_at(clock.at(0));
    pool.begin();
    let (_, reads) = pool.end_at(clock.at(gap_ms));
    let after = (pool.transients(), pool.held_bytes());
    pool.begin();
    pool.take(A);
    pool.end_at(clock.at(gap_ms + 16));
    (after.0, after.1, pool.viewports_created(), reads)
}

#[test]
fn t_idle_first_drops_at_frame_two() {
    let q = Some(1u64 << 20);
    for pool in [
        &mut real(IdlePolicy::ADR, q) as &mut dyn Pool,
        &mut model(IdlePolicy::ADR, q),
    ] {
        assert_eq!(idle_first(pool, 1500), (0, 0, 2, 1));
    }
    for pool in [
        &mut real(IdlePolicy::ADR, q) as &mut dyn Pool,
        &mut model(IdlePolicy::ADR, q),
    ] {
        assert_eq!(idle_first(pool, 500), (1, A.bytes(), 1, 1));
    }
}

#[test]
fn t_idle_stalled_drops_at_frame_four() {
    for pool in [
        &mut real(IdlePolicy::ADR, None) as &mut dyn Pool,
        &mut model(IdlePolicy::ADR, None),
    ] {
        let clock = Clock::new();
        pool.begin();
        pool.take(A);
        pool.end_at(clock.at(0));
        // Đồng hồ đứng: khung 2, 3 giữ (idle 1, 2), khung 4 thả (idle 3 > N_IDLE).
        for (frame, left) in [(2, 1), (3, 1), (4, 0)] {
            pool.begin();
            pool.end_at(clock.at(0));
            assert_eq!(pool.transients(), left, "khung {frame}");
        }
    }
}

#[test]
fn t_idle_two_ages_drops_only_the_older() {
    for pool in [
        &mut real(IdlePolicy::ADR, None) as &mut dyn Pool,
        &mut model(IdlePolicy::ADR, None),
    ] {
        let clock = Clock::new();
        pool.begin();
        pool.take(A);
        pool.end_at(clock.at(0));
        pool.begin();
        pool.take(B);
        pool.end_at(clock.at(800));
        pool.begin();
        pool.end_at(clock.at(1200));
        // A rảnh từ 0 (tuổi 1,2 s): thả; B rảnh từ 0,8 s (tuổi 0,4 s): giữ, dồn về ô 0.
        assert_eq!(pool.transients(), 1);
        pool.begin();
        assert_eq!(pool.take(B), (0, false));
        assert_eq!(pool.take(A), (1, true));
        pool.end_at(clock.at(1216));
    }
}

#[test]
fn t_idle_reuse_keeps_a_slot_used_for_five_seconds() {
    for pool in [
        &mut real(IdlePolicy::ADR, None) as &mut dyn Pool,
        &mut model(IdlePolicy::ADR, None),
    ] {
        let clock = Clock::new();
        let mut t = 0;
        while t <= 5000 {
            pool.begin();
            pool.take(A);
            pool.end_at(clock.at(t));
            t += 16;
        }
        pool.begin();
        pool.end_at(clock.at(t));
        pool.begin();
        pool.take(A);
        pool.end_at(clock.at(t + 16));
        assert_eq!(pool.viewports_created(), 1);
    }
}

#[test]
fn t_no_clock_reads_nothing_without_transient_slots() {
    for pool in [
        &mut real(IdlePolicy::ADR, Some(1 << 20)) as &mut dyn Pool,
        &mut model(IdlePolicy::ADR, Some(1 << 20)),
    ] {
        let clock = Clock::new();
        for i in 0..60 {
            pool.begin();
            assert_eq!(pool.end_at(clock.at(i * 16)), (0, 0));
        }
        assert_eq!(pool.fit_at(clock.at(2000)), 0);
    }
}

/// Thao tác của mô hình ngẫu nhiên.
#[derive(Debug, Clone, Copy)]
enum Op {
    Begin,
    Acquire(TargetDesc, TargetKind),
    EnsurePersistent(TargetDesc),
    PinScene,
    DropPersistent,
    SetQuota(u64),
    Deny(bool),
    Fit,
    ReleaseIdle,
    /// Attachment đang dùng trả đặt trước cho `R` (WP-MSAA b5).
    UnreserveMsaa,
    End,
    Attach(u64),
    /// Đồng hồ giả (ms): tiến, đứng (0) hoặc lùi (âm).
    Clock(i64),
}

/// Định dạng 8 byte mỗi pixel (`Rgba16Float`, WP-MSAA 7.1).
const WIDE: TargetFormat = TargetFormat::Output { bytes_per_pixel: 8 };

/// 14 khoá. Với mỗi cỡ: depth 1 và 4 mẫu (`TargetDesc::depth`), cộng 5 khoá màu: 2 cỡ × (viewport, viewport có `COPY_SRC`, attachment 4 mẫu `TargetDesc::msaa`; ở 4 B/px) và (viewport,
/// attachment 4 mẫu; ở 8 B/px). Cùng cỡ khác định dạng là khoá khác.
fn keys() -> [TargetDesc; 14] {
    let mut out = [A; 14];
    for (i, size) in [(20, 20), (24, 20)].into_iter().enumerate() {
        let base = TargetDesc::viewport(size, FMT);
        out[5 * i] = base;
        out[5 * i + 1] = TargetDesc {
            usage: base.usage.union(TargetUsage::COPY_SRC),
            ..base
        };
        out[5 * i + 2] = TargetDesc::msaa(size, FMT);
        out[5 * i + 3] = TargetDesc::viewport(size, WIDE);
        out[5 * i + 4] = TargetDesc::msaa(size, WIDE);
        out[10 + 2 * i] = TargetDesc::depth(size, 1);
        out[11 + 2 * i] = TargetDesc::depth(size, 4);
    }
    out
}

const QUOTAS: [u64; 6] = [0, 1600, 4000, 8000, 20_000, 1 << 20];
const SCENE_SIZES: [(u32, u32); 2] = [(20, 20), (24, 20)];

fn clock_step(rng: &mut Rng) -> Op {
    match rng.below(20) {
        0 => Op::Clock(-(rng.below(501) as i64)),
        1..=5 => Op::Clock(0),
        _ => Op::Clock(rng.below(1501) as i64),
    }
}

/// Mô tả không biểu diễn được: `w·h·4` tràn `u64`.
const HUGE: TargetDesc = TargetDesc::viewport((u32::MAX, u32::MAX), FMT);

/// Mô tả `R` của thao tác `EnsurePersistent`: 5 % không biểu diễn được.
fn scene_desc(rng: &mut Rng) -> TargetDesc {
    if rng.chance(5) {
        TargetDesc::scene((u32::MAX, u32::MAX), FMT)
    } else {
        TargetDesc::scene(rng.pick(&SCENE_SIZES), rng.pick(&[FMT, FMT, FMT, WIDE]))
    }
}

fn random_op(rng: &mut Rng, in_frame: bool) -> Op {
    let keys = keys();
    if in_frame {
        match rng.below(100) {
            0..=39 => {
                // 3 %: mô tả không biểu diễn được (`TooLarge`).
                let desc = if rng.chance(3) { HUGE } else { rng.pick(&keys) };
                // Loại chỉ để thống kê: attachment 4 mẫu thường là `MsaaAttachment`, đôi khi loại khác.
                let kind = match rng.below(100) {
                    0..=84 if desc.samples > 1 => TargetKind::MsaaAttachment,
                    0..=84 => TargetKind::Viewport,
                    85..=92 => TargetKind::Scene,
                    _ => TargetKind::MsaaAttachment,
                };
                Op::Acquire(desc, kind)
            }
            40..=59 => Op::End,
            60..=67 => clock_step(rng),
            68..=75 => Op::SetQuota(rng.pick(&QUOTAS)),
            76..=79 => Op::Deny(rng.chance(50)),
            80..=82 => Op::ReleaseIdle,
            83..=84 => Op::UnreserveMsaa,
            85..=89 => Op::Fit,
            90..=93 => Op::EnsurePersistent(scene_desc(rng)),
            94..=96 => Op::PinScene,
            _ => Op::DropPersistent,
        }
    } else {
        match rng.below(100) {
            0..=39 => Op::Begin,
            40..=54 => clock_step(rng),
            55..=62 => Op::SetQuota(rng.pick(&QUOTAS)),
            63..=67 => Op::Deny(rng.chance(50)),
            68..=77 => Op::Fit,
            78..=82 => Op::ReleaseIdle,
            83..=87 => Op::EnsurePersistent(scene_desc(rng)),
            88..=92 => Op::DropPersistent,
            _ => Op::Attach(rng.pick(&QUOTAS)),
        }
    }
}

/// So cài đặt với mô hình sau một thao tác: tập ô (khoá, trạng thái, idle, since, reserved, theo chỉ số),
/// bộ đếm, byte, phần giữ của sổ giả và lần `report` (P-5, P-6, P-7, P-8, P-10).
fn compare(
    at: &str,
    book: &PoolBook<FakeQuota>,
    fake: Option<&FakeQuota>,
    model: &Model,
    reported: bool,
) {
    let got: Vec<_> = (0..book.slot_count())
        .map(|i| {
            book.slot(PoolSlot(i as u32))
                .map(|s| (s.desc, s.kind, project(s.state)))
        })
        .collect();
    let want: Vec<_> = model
        .slots
        .iter()
        .map(|s| s.map(|s| (s.desc, s.kind, s.state)))
        .collect();
    assert_eq!(got, want, "{at}: tập ô");
    assert_eq!(
        (book.created(), book.viewport_created()),
        (model.created, model.viewport_created),
        "{at}: bộ đếm tạo"
    );
    let bytes: u64 = model.slots.iter().flatten().map(|s| s.desc.bytes()).sum();
    assert_eq!(book.bytes(), bytes, "{at}: byte");
    let slots = model.slots.iter().flatten();
    let msaa = slots.filter(|s| s.desc.samples > 1).count();
    assert_eq!(book.msaa_slots(), msaa, "{at}: số ô nhiều mẫu");
    let scene: u64 = model
        .slots
        .iter()
        .flatten()
        .filter(|s| s.state == MState::Persistent)
        .map(|s| s.desc.bytes())
        .sum();
    assert_eq!(book.bytes_of(TargetOwner::Scene), scene, "{at}: byte R");
    // Tổng giữ sẵn (`bytes_transient`, `bytes_of`) so với phép cộng đầy đủ trên chính các ô của sổ.
    let sum_where = |pick: fn(&Slot) -> bool| -> u64 {
        (0..book.slot_count())
            .filter_map(|i| book.slot(PoolSlot(i as u32)))
            .filter(|s| pick(s))
            .map(|s| s.desc.bytes())
            .sum()
    };
    let transient = sum_where(|s| s.lifetime() == TargetLifetime::Transient);
    let persistent = sum_where(|s| s.state == SlotState::Persistent(TargetOwner::Scene));
    assert_eq!(book.bytes_transient(), transient, "{at}: byte tạm giữ sẵn");
    assert_eq!(
        book.bytes_of(TargetOwner::Scene),
        persistent,
        "{at}: byte bền giữ sẵn"
    );
    assert_eq!(book.held(), model.reserved_sum(), "{at}: held");
    // Mốc hết tuổi lưu sẵn (điểm kiểm sau sự kiện) không bao giờ muộn hơn mốc thật của ô rảnh cũ nhất.
    let earliest = (0..book.slot_count())
        .filter_map(|i| match book.slot(PoolSlot(i as u32))?.state {
            SlotState::Idle { since, .. } => since.checked_add(model.policy.t_idle),
            _ => None,
        })
        .min();
    if let Some(earliest) = earliest {
        assert!(
            book.idle_deadline().is_some_and(|d| d <= earliest),
            "{at}: mốc hết tuổi {:?} muộn hơn {earliest:?}",
            book.idle_deadline()
        );
    }
    if let (Some(fake), Some(m)) = (fake, model.memory) {
        assert_eq!(fake.held(), m.held, "{at}: sổ giả");
        assert_eq!(book.held(), fake.held(), "{at}: P-7");
        if reported {
            let entries = model
                .slots
                .iter()
                .flatten()
                .filter(|s| s.reserved())
                .count() as u64;
            assert_eq!(fake.reported(), Some((m.held, entries)), "{at}: report");
        }
    }
}

#[test]
fn random_pool_operations_match_the_model() {
    let mut first_frame_forced = 0;
    let mut reads_total = 0u64;
    let mut ops_total = 0u64;
    let (mut deferred, mut refused) = (0u64, 0u64);
    let (mut msaa_first, mut unreserved) = (0u64, 0u64);
    for seed in 0..SEEDS {
        let mut rng = Rng::new(seed);
        let policy = if rng.chance(70) {
            IdlePolicy::ADR
        } else {
            IdlePolicy {
                n_idle: rng.below(4) as u32,
                t_idle: rng.pick(&[Duration::from_millis(500), T_IDLE, Duration::MAX]),
            }
        };
        let base = Instant::now();
        let mut offset = Duration::ZERO;
        let mut book: PoolBook<FakeQuota> = PoolBook::new(policy);
        let mut model = Model::new(policy);
        let mut fake = None;
        if rng.chance(80) {
            let q = rng.pick(&QUOTAS);
            let f = FakeQuota::with_quota(q);
            book.attach(f.clone());
            model.attach(q);
            fake = Some(f);
        }
        let mut pins = FramePins::default();
        // Ô và mô tả của `R` lúc bị pin (hoặc lúc được tạo khi pin đã bật).
        let mut pinned_scene: Option<(PoolSlot, TargetDesc)> = None;
        // Khoảng 1/4 kịch bản: khung đầu có viewport, rồi thời gian tiến quá T_IDLE.
        let mut script: Vec<Op> = Vec::new();
        if rng.chance(25) {
            first_frame_forced += 1;
            script = vec![
                Op::Begin,
                Op::Acquire(rng.pick(&keys()), TargetKind::Viewport),
                Op::End,
                Op::Clock(1001 + rng.below(500) as i64),
                Op::Begin,
                Op::End,
            ];
        }
        script.reverse();
        for step in 0..STEPS {
            let op = script
                .pop()
                .unwrap_or_else(|| random_op(&mut rng, model.in_frame));
            ops_total += 1;
            let at = format!("seed {seed} bước {step} {op:?}");
            let now = base + offset;
            let mut reported = false;
            match op {
                Op::Begin => {
                    book.begin_frame();
                    model.begin();
                }
                Op::Acquire(desc, kind) => {
                    let before = book.created();
                    let pinned_before = pins.clone();
                    let got = book.acquire(desc, kind, &mut pins);
                    let want = model.acquire(desc, kind);
                    assert_eq!(got.map(|g| (g.slot.0 as usize, g.created)), want, "{at}");
                    if let Ok(got) = got {
                        assert!(pins.contains(got.slot), "{at}: ô phải bị pin");
                        // P-6: đúng 1 mỗi texture tạo.
                        assert_eq!(book.created(), before + u64::from(got.created), "{at}: P-6");
                        // P-2: ô bền không bao giờ bị cho mượn.
                        assert_ne!(
                            Some(got.slot),
                            book.persistent(TargetOwner::Scene),
                            "{at}: P-2"
                        );
                    } else {
                        // Từ chối: sổ và pin không đổi (tập ô so ở `compare`).
                        assert_eq!(book.created(), before, "{at}: TooLarge");
                        assert_eq!(pins, pinned_before, "{at}: TooLarge pin");
                        refused += 1;
                    }
                }
                Op::EnsurePersistent(desc) => {
                    let got = book.ensure_persistent(TargetOwner::Scene, desc, &pins);
                    let want = model.ensure_persistent(desc);
                    assert_eq!(got, want, "{at}");
                    deferred += u64::from(matches!(got, Ok(Ensured::Deferred { .. })));
                    refused += u64::from(got.is_err());
                }
                Op::PinScene => {
                    pins.pin_scene();
                    model.scene_pinned = true;
                }
                Op::DropPersistent => {
                    let got = book.drop_persistent(TargetOwner::Scene, &pins);
                    assert_eq!(got, model.drop_persistent(model.scene_pinned), "{at}");
                }
                Op::SetQuota(q) => {
                    if let (Some(f), Some(m)) = (&fake, model.memory.as_mut()) {
                        f.set_quota(q);
                        m.quota = q;
                    }
                }
                Op::Deny(deny) => {
                    if let (Some(f), Some(m)) = (&fake, model.memory.as_mut()) {
                        f.set_deny(deny);
                        m.deny = deny;
                    }
                }
                Op::Fit => {
                    let pinned = model.pinned.clone();
                    let reads = fit(&mut book, now, &pins);
                    assert_eq!(reads, model.fit(now), "{at}: P-11");
                    reads_total += u64::from(reads);
                    reported = true;
                    // P-9: ô bị pin còn nguyên.
                    for i in pinned {
                        let state = book.slot(PoolSlot(i as u32)).map(|s| s.state);
                        assert!(matches!(state, Some(SlotState::InUse { .. })), "{at}: P-9");
                    }
                    if !model.in_frame
                        && let Some(m) = model.memory
                    {
                        assert!(book.held() <= m.quota, "{at}: P-1");
                    }
                }
                Op::ReleaseIdle => {
                    book.release_idle(&pins);
                    let pinned = model.pinned.clone();
                    model.release_idle(&pinned);
                    for i in pinned {
                        assert!(
                            book.slot(PoolSlot(i as u32)).is_some(),
                            "{at}: P-9 release_idle"
                        );
                    }
                }
                Op::UnreserveMsaa => {
                    book.unreserve_msaa();
                    unreserved += model.unreserve_msaa();
                }
                Op::End => {
                    let (out, reads) = end(&mut book, now, std::mem::take(&mut pins));
                    let (debt, want_reads) = model.end(now);
                    assert_eq!((out.debt, reads), (debt, want_reads), "{at}: nợ, P-11");
                    reads_total += u64::from(reads);
                    reported = true;
                    let live = (0..book.slot_count()).filter_map(|i| book.slot(PoolSlot(i as u32)));
                    for slot in live {
                        assert!(!matches!(slot.state, SlotState::InUse { .. }), "{at}: P-3");
                        if let SlotState::Idle { idle, since, .. } = slot.state {
                            assert!(reads == 1, "{at}: còn ô Idle mà không đọc đồng hồ");
                            assert!(idle <= policy.n_idle, "{at}: P-4 idle");
                            assert!(
                                now.saturating_duration_since(since) < policy.t_idle,
                                "{at}: P-4 tuổi"
                            );
                        }
                    }
                    if let Some(m) = model.memory {
                        assert!(book.held() <= m.quota, "{at}: P-1");
                    }
                }
                Op::Attach(q) => {
                    let f = FakeQuota::with_quota(q);
                    book.attach(f.clone());
                    model.attach(q);
                    fake = Some(f);
                    reported = true;
                }
                Op::Clock(ms) => {
                    let d = Duration::from_millis(ms.unsigned_abs());
                    offset = if ms < 0 {
                        offset.saturating_sub(d)
                    } else {
                        offset + d
                    };
                }
            }
            compare(&at, &book, fake.as_ref(), &model, reported);
            // Bảng 4.2, S4: khi `R` bị pin, ô vật lý của nó (chỉ số và mô tả) không đổi tới hết khung.
            let scene = book
                .persistent(TargetOwner::Scene)
                .zip(book.persistent_desc(TargetOwner::Scene));
            if !pins.scene() {
                pinned_scene = None;
            } else if let Some(kept) = pinned_scene {
                assert_eq!(scene, Some(kept), "{at}: pin giữ ô của R");
            } else {
                pinned_scene = scene;
            }
        }
        msaa_first += model.msaa_first;
    }
    println!(
        "MODEL pool random seeds={SEEDS} ops={ops_total} first_frame_forced={first_frame_forced} \
         clock_reads={reads_total} deferred={deferred} refused={refused} msaa_trimmed_first={msaa_first} \
         msaa_unreserved={unreserved}"
    );
    assert!(first_frame_forced >= SEEDS / 5);
    assert!(msaa_first > 0, "thiếu ca cắt attachment trước ô rảnh khác");
    assert!(
        unreserved > 0,
        "thiếu ca attachment trả đặt trước giữa khung"
    );
    assert!(
        deferred > 0 && refused > 0,
        "thiếu ca hoãn thay R hay từ chối mô tả"
    );
}

/// Bảng 4.3 viết lại cho mô hình vòng đời: (trạng thái, bước, trạng thái kế); mọi cặp khác bị cấm.
const PHASE_TABLE: [(PlanPhase, PlanStep, PlanPhase); 9] = [
    (PlanPhase::Building, PlanStep::Edit, PlanPhase::Building),
    (
        PlanPhase::Building,
        PlanStep::Validate { ok: true },
        PlanPhase::Sealed,
    ),
    (
        PlanPhase::Building,
        PlanStep::Validate { ok: false },
        PlanPhase::Rejected,
    ),
    (PlanPhase::Rejected, PlanStep::Revalidate, PlanPhase::Sealed),
    (PlanPhase::Sealed, PlanStep::Encode, PlanPhase::Encoded),
    (PlanPhase::Encoded, PlanStep::Submit, PlanPhase::Submitted),
    (PlanPhase::Encoded, PlanStep::Discard, PlanPhase::Discarded),
    (PlanPhase::Submitted, PlanStep::EndFrame, PlanPhase::Retired),
    (PlanPhase::Discarded, PlanStep::EndFrame, PlanPhase::Retired),
];

fn table_next(phase: PlanPhase, step: PlanStep) -> Option<PlanPhase> {
    PHASE_TABLE
        .iter()
        .find(|(p, s, _)| *p == phase && *s == step)
        .map(|(_, _, next)| *next)
}

const STEPS_ALL: [PlanStep; 8] = [
    PlanStep::Edit,
    PlanStep::Validate { ok: true },
    PlanStep::Validate { ok: false },
    PlanStep::Revalidate,
    PlanStep::Encode,
    PlanStep::Submit,
    PlanStep::Discard,
    PlanStep::EndFrame,
];

/// Một bước ngẫu nhiên ở `phase` (không áp vào lần thử): cài đặt phải trả đúng như bảng của mô hình, và bước
/// cấm trả `Forbidden` (trạng thái không đổi vì `step` nhận bản sao).
fn poke(rng: &mut Rng, phase: PlanPhase, at: &str) {
    let step = rng.pick(&STEPS_ALL);
    let want = table_next(phase, step).ok_or(Forbidden { phase, step });
    assert_eq!(phase.step(step), want, "{at}: {phase:?} + {step:?}");
}

fn advance(phase: &mut PlanPhase, step: PlanStep, at: &str) {
    let next = table_next(*phase, step).expect("bộ sinh chỉ đi bước hợp lệ");
    assert_eq!(phase.step(step), Ok(next), "{at}: {phase:?} + {step:?}");
    *phase = next;
}

#[test]
fn frame_lifecycle_matches_the_model() {
    let mut redraws = 0u64;
    let mut frames_with_debt = 0u64;
    for seed in 0..SEEDS {
        let mut rng = Rng::new(seed ^ 0x11FE);
        let clock = Clock::new();
        let pool_quota = FakeQuota::with_quota(rng.pick(&QUOTAS));
        let scene_quota = FakeQuota::with_quota(rng.pick(&[0, 1600, 1920, 1 << 20]));
        let scene_book = scene_quota.clone();
        let mut book = new_book(IdlePolicy::ADR, Some(&pool_quota));
        let mut model = Model::new(IdlePolicy::ADR);
        model.attach(pool_quota.quota());
        let attempts = 30;
        let mut ends = 0;
        for attempt in 0..attempts {
            let at = format!("seed {seed} lần thử {attempt}");
            let mut phase = PlanPhase::Building;
            book.begin_frame();
            model.begin();
            let mut pins = FramePins::default();
            for _ in 0..rng.below(4) {
                let desc = rng.pick(&keys());
                let got = book.acquire(desc, TargetKind::Viewport, &mut pins);
                let want = model.acquire(desc, TargetKind::Viewport);
                assert_eq!(got.map(|g| (g.slot.0 as usize, g.created)), want, "{at}");
                advance(&mut phase, PlanStep::Edit, &at);
            }
            // Đường F: tạo hay dùng lại `R`, đặt trước ở `macon.scene_target`, pin cả khung (C-18).
            if rng.chance(50) {
                let desc = TargetDesc::scene(rng.pick(&SCENE_SIZES), FMT);
                if let Some(old) = book.persistent_desc(TargetOwner::Scene)
                    && old != desc
                {
                    scene_book.release(old.bytes());
                }
                // `R` chưa bị pin ở đây (pin sau khi cấp): luôn `Ready`.
                let got = book.ensure_persistent(TargetOwner::Scene, desc, &pins);
                assert_eq!(got, model.ensure_persistent(desc), "{at}");
                let created = matches!(got, Ok(Ensured::Ready(Acquired { created: true, .. })));
                if !created || scene_book.try_reserve(desc.bytes()) {
                    pins.pin_scene();
                    model.scene_pinned = true;
                } else {
                    // Không cấp được `R`: khung đi D.
                    let out = book.drop_persistent(TargetOwner::Scene, &pins);
                    assert_eq!(out, model.drop_persistent(false), "{at}");
                }
                advance(&mut phase, PlanStep::Edit, &at);
            }
            // Hạn mức giảm (hay đổi) giữa khung.
            if rng.chance(30) {
                scene_quota.set_quota(rng.pick(&[0, 800, 1600]));
            }
            if rng.chance(20) {
                let q = rng.pick(&QUOTAS);
                pool_quota.set_quota(q);
                if let Some(m) = model.memory.as_mut() {
                    m.quota = q;
                }
            }
            poke(&mut rng, phase, &at);
            let ok = rng.chance(80);
            advance(&mut phase, PlanStep::Validate { ok }, &at);
            if !ok {
                poke(&mut rng, phase, &at);
                advance(&mut phase, PlanStep::Revalidate, &at);
            }
            poke(&mut rng, phase, &at);
            advance(&mut phase, PlanStep::Encode, &at);
            poke(&mut rng, phase, &at);
            let redraw = rng.chance(25);
            redraws += u64::from(redraw);
            let close = if redraw {
                PlanStep::Discard
            } else {
                PlanStep::Submit
            };
            advance(&mut phase, close, &at);
            poke(&mut rng, phase, &at);
            // `end_frame` đúng một lần, sau submit hoặc bỏ encoder (E-1).
            advance(&mut phase, PlanStep::EndFrame, &at);
            let t = clock.at(16 * (attempt as u64 + 1));
            let scene_pinned = pins.scene();
            let (out, _) = end(&mut book, t, pins);
            ends += 1;
            let (pool_debt, _) = model.end(t);
            let scene_held = scene_quota.held();
            let scene_over = scene_held.saturating_sub(scene_quota.quota());
            let debt = pinned_over_quota(out.debt, scene_pinned, scene_held, scene_quota.quota());
            let want = pool_debt + if scene_pinned { scene_over } else { 0 };
            assert_eq!(debt, want, "{at}: pinned_over_quota_bytes");
            frames_with_debt += u64::from(debt > 0);
            // Trả nợ `R` cuối khung (3.8): vượt hạn mức thì thả `R`, trả đặt trước.
            if scene_over > 0 {
                let out = book.drop_persistent(TargetOwner::Scene, &FramePins::EMPTY);
                assert_eq!(out, DropOutcome::Dropped, "{at}");
                model.drop_persistent(false);
                scene_book.release(scene_held);
            }
            for step in STEPS_ALL {
                assert!(phase.step(step).is_err(), "{at}: Retired + {step:?}");
            }
            // P-3, D-1.
            let in_use = (0..book.slot_count()).any(|i| {
                matches!(
                    book.slot(PoolSlot(i as u32)).map(|s| s.state),
                    Some(SlotState::InUse { .. })
                )
            });
            assert!(!in_use, "{at}: P-3");
            assert!(pool_quota.held() <= pool_quota.quota(), "{at}: D-1 pool");
            assert!(scene_quota.held() <= scene_quota.quota(), "{at}: D-1 R");
            compare(&at, &book, Some(&pool_quota), &model, true);
        }
        assert_eq!(ends, attempts, "seed {seed}: E-1");
    }
    println!("MODEL lifecycle seeds={SEEDS} redraws={redraws} frames_with_debt={frames_with_debt}");
    assert!(redraws > 0 && frames_with_debt > 0);
}
