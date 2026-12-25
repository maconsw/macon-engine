//! Sổ bóng của pool (`changes/WP-LAYER-POOL.md` 3.3.3, bước pb1), phần CPU: I-L1…I-L4 trên chuỗi thao tác ngẫu nhiên so với
//! một sổ tham chiếu tự cộng từ mảng ô, và từng luật trên ca cố định. Tiến độ GPU ở đây do test báo.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use super::*;
use crate::gpu::targets::progress::Progress;
use crate::resource::GpuHealth;
use crate::resource::ledger::{KIND_COUNT, ResourceKind};

type Book = PoolBook<FakeQuota>;

/// Bảng loại của kế hoạch (3.3.3), viết lại độc lập với mã.
fn table_kind(kind: TargetKind) -> ResourceKind {
    match kind {
        TargetKind::Viewport => ResourceKind::ViewportTarget,
        TargetKind::Scene => ResourceKind::SceneTarget,
        TargetKind::MsaaAttachment | TargetKind::Depth => ResourceKind::MsaaAttachment,
        TargetKind::Layer | TargetKind::EffectTransient => ResourceKind::EffectTransient,
    }
}

fn pending(book: &Book) -> u64 {
    book.ledger().pending_release()
}

/// Mở khung, cấp `descs`, submit `mark` (`None`: bỏ khung), đóng khung.
fn submitted(book: &mut Book, t: Instant, descs: &[TargetDesc], mark: Option<u64>) {
    book.begin_frame();
    let mut pins = FramePins::default();
    for desc in descs {
        book.acquire(*desc, TargetKind::Viewport, &mut pins)
            .expect("cấp ô");
    }
    if let Some(mark) = mark {
        book.note_submit(mark, &pins);
    }
    end(book, t, pins);
}

fn complete(book: &mut Book, mark: u64) -> u64 {
    let epoch = book.ledger().epoch();
    book.ledger_mut().complete_up_to(epoch, mark)
}

/// Một ô theo sổ tham chiếu.
#[derive(Debug, Clone, Copy)]
struct Seen {
    kind: ResourceKind,
    bytes: u64,
    last_submit: u64,
    epoch: u64,
}

/// Sổ tham chiếu: ô nào đang sống đọc từ mảng ô (theo `serial`), submit và tiến độ GPU do test giữ.
#[derive(Default)]
struct Truth {
    live: BTreeMap<u64, Seen>,
    waiting: Vec<Seen>,
    submit: u64,
    done: u64,
    epoch: u64,
}

impl Truth {
    fn slots(book: &Book) -> impl Iterator<Item = (usize, &Slot)> {
        (0..book.slot_count()).filter_map(|i| Some((i, book.slot(PoolSlot(i as u32))?)))
    }

    /// Submit mới dùng các ô bị pin.
    fn submitted(&mut self, book: &Book, pins: &FramePins) {
        self.submit += 1;
        let scene = book.persistent(TargetOwner::Scene).filter(|_| pins.scene());
        for (i, slot) in Self::slots(book) {
            let at = PoolSlot(i as u32);
            if pins.contains(at) || scene == Some(at) {
                self.live
                    .get_mut(&slot.serial())
                    .expect("ô sống")
                    .last_submit = self.submit;
            }
        }
    }

    /// Cập nhật theo mảng ô sau một thao tác.
    fn observe(&mut self, book: &Book) {
        let mut before = std::mem::take(&mut self.live);
        for (_, slot) in Self::slots(book) {
            let seen = before.remove(&slot.serial()).unwrap_or(Seen {
                kind: table_kind(slot.kind),
                bytes: slot.desc.bytes(),
                last_submit: self.submit,
                epoch: self.epoch,
            });
            self.live.insert(slot.serial(), seen);
        }
        self.waiting.extend(before.into_values());
        self.settle();
    }

    /// Trả số byte GPU đã xong rời sổ.
    fn settle(&mut self) -> u64 {
        let (epoch, done) = (self.epoch, self.done);
        let total = |w: &[Seen]| w.iter().map(|s| s.bytes).sum::<u64>();
        let before = total(&self.waiting);
        self.waiting
            .retain(|s| s.epoch == epoch && s.last_submit > done);
        before - total(&self.waiting)
    }

    fn check(&self, at: &str, book: &Book, fake: Option<&FakeQuota>) {
        let snapshot = book.ledger().snapshot();
        let mut kinds = [0_u64; KIND_COUNT];
        for seen in self.live.values() {
            kinds[seen.kind.index()] += seen.bytes;
        }
        // I-L1: tổng byte sổ = byte pool; ngoài khung không còn mục nào chưa commit, so theo loại.
        assert_eq!(
            snapshot.held_total + snapshot.reserved,
            book.bytes(),
            "{at}: I-L1"
        );
        if snapshot.reserved == 0 {
            assert_eq!(snapshot.held, kinds, "{at}: I-L1 theo loại");
        }
        // I-L2: ba số của hạn mức mềm.
        if let Some(fake) = fake {
            assert_eq!(
                book.ledger().held_cache(fake.cache()),
                book.held(),
                "{at}: I-L2"
            );
            assert_eq!(fake.held(), book.held(), "{at}: I-L2 MemoryLedger");
        }
        // I-L3: byte chờ = ô đã thả mà GPU chưa xong.
        let waiting: u64 = self.waiting.iter().map(|s| s.bytes).sum();
        assert_eq!(snapshot.pending_release, waiting, "{at}: I-L3");
        assert_eq!(snapshot.releasing, 0, "{at}: phiếu chưa nộp");
        assert_eq!(snapshot.evictions, 0, "{at}: sổ bóng không tự đuổi");
    }
}

/// I-L1…I-L4 sau TỪNG thao tác, ≥ 100.000 thao tác.
#[test]
fn pool_ledger_matches_book_random() {
    let (mut ops, mut waited, mut freed, mut losses, mut dropped_pending) = (0u64, 0, 0, 0, 0u64);
    for seed in 0..300 {
        let mut rng = Rng::new(seed ^ 0x1ED6E2);
        let base = Instant::now();
        let mut offset = Duration::ZERO;
        let mut book: Book = PoolBook::new(IdlePolicy::ADR);
        let mut fake = None;
        let mut pins = FramePins::default();
        let mut truth = Truth::default();
        let mut in_frame = false;
        for step in 0..400 {
            ops += 1;
            let now = base + offset;
            let at = format!("seed {seed} bước {step}");
            if rng.chance(20) {
                match rng.below(20) {
                    // GPU báo xong tới một submit nào đó đã gửi (có thể lặp hay cũ).
                    0..=13 => {
                        let mark = rng.below(truth.submit + 1);
                        truth.done = truth.done.max(mark);
                        let want = truth.settle();
                        assert_eq!(complete(&mut book, mark), want, "{at}: byte trả");
                        freed += want;
                    }
                    // Báo muộn của device cũ: không gì đổi.
                    14..=17 if truth.epoch > 0 => {
                        let old = truth.epoch - 1;
                        assert_eq!(
                            book.ledger_mut().complete_up_to(old, u64::MAX),
                            0,
                            "{at}: báo muộn"
                        );
                    }
                    18 => {
                        truth.epoch += 1;
                        truth.done = 0;
                        let want = truth.settle();
                        assert_eq!(book.ledger_mut().device_lost(), want, "{at}: mất device");
                        losses += 1;
                    }
                    19 if !in_frame => {
                        book.detach();
                        fake = None;
                    }
                    _ => {}
                }
            } else {
                match random_op(&mut rng, in_frame) {
                    Op::Begin => {
                        book.begin_frame();
                        in_frame = true;
                    }
                    Op::Acquire(desc, kind) => {
                        let kind = match rng.below(6) {
                            0 => TargetKind::Layer,
                            1 => TargetKind::EffectTransient,
                            2 => TargetKind::Depth,
                            _ => kind,
                        };
                        let _ = book.acquire(desc, kind, &mut pins);
                    }
                    Op::EnsurePersistent(desc) => {
                        let _ = book.ensure_persistent(TargetOwner::Scene, desc, &pins);
                    }
                    Op::PinScene => pins.pin_scene(),
                    Op::DropPersistent => {
                        let reserved = book.ledger().reserved();
                        book.drop_persistent(TargetOwner::Scene, &pins);
                        dropped_pending += u64::from(book.ledger().reserved() < reserved);
                    }
                    Op::SetQuota(q) => {
                        if let Some(f) = &fake {
                            FakeQuota::set_quota(f, q);
                        }
                    }
                    Op::Deny(deny) => {
                        if let Some(f) = &fake {
                            FakeQuota::set_deny(f, deny);
                        }
                    }
                    Op::Fit => {
                        fit(&mut book, now, &pins);
                    }
                    Op::ReleaseIdle => {
                        book.release_idle(&pins);
                    }
                    Op::UnreserveMsaa => book.unreserve_msaa(),
                    Op::End => {
                        // 1/5 khung bị bỏ, không submit.
                        if rng.chance(80) {
                            truth.submitted(&book, &pins);
                            book.note_submit(truth.submit, &pins);
                        }
                        // I-L4: tới lúc nhả pin, mọi ô bị pin còn sống.
                        for i in 0..book.slot_count() {
                            let at_slot = PoolSlot(i as u32);
                            assert!(
                                !pins.contains(at_slot) || book.slot(at_slot).is_some(),
                                "{at}: I-L4"
                            );
                        }
                        end(&mut book, now, std::mem::take(&mut pins));
                        assert_eq!(book.ledger().reserved(), 0, "{at}: còn mục chưa commit");
                        in_frame = false;
                    }
                    Op::Attach(q) => {
                        let f = FakeQuota::with_quota(q);
                        book.attach(f.clone());
                        fake = Some(f);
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
            }
            truth.observe(&book);
            truth.check(&at, &book, fake.as_ref());
            waited += u64::from(pending(&book) > 0);
        }
    }
    println!(
        "MODEL pool ledger ops={ops} waited={waited} freed={freed} losses={losses} \
         dropped_pending={dropped_pending}"
    );
    assert!(ops >= 100_000);
    assert!(waited > 0 && freed > 0 && losses > 0 && dropped_pending > 0);
}

/// Hạn mức bằng đúng tổng các ô rảnh giữ được mọi ô: mỗi ô đặt trước một lần (hai lần thì ô thứ ba bị từ chối).
#[test]
fn pool_soft_quota_single_owner() {
    let clock = Clock::new();
    let quota = FakeQuota::with_quota(4 * A.bytes());
    let mut book = new_book(IdlePolicy::ADR, Some(&quota));
    submitted(&mut book, clock.at(0), &[A; 4], Some(1));
    assert_eq!(book.slot_count(), 4);
    assert_eq!(
        (
            book.held(),
            book.ledger().held_cache(quota.cache()),
            quota.held()
        ),
        (4 * A.bytes(), 4 * A.bytes(), 4 * A.bytes())
    );
    book.release_idle(&FramePins::EMPTY);
    assert_eq!(quota.held(), 0);
}

#[test]
fn pool_ledger_pending_until_submit_done() {
    let clock = Clock::new();
    let quota = FakeQuota::with_quota(1 << 20);
    let mut book = new_book(IdlePolicy::ADR, Some(&quota));
    submitted(&mut book, clock.at(0), &[A, B], Some(1));
    submitted(&mut book, clock.at(16), &[A], Some(2));
    assert_eq!(pending(&book), 0);
    book.release_idle(&FramePins::EMPTY);
    // Pool hết byte ngay (bộ đếm công khai không đổi), sổ giữ tới khi GPU xong submit cuối của từng ô.
    assert_eq!((book.bytes(), quota.held()), (0, 0));
    assert_eq!(pending(&book), A.bytes() + B.bytes());
    assert_eq!(complete(&mut book, 1), B.bytes());
    assert_eq!(pending(&book), A.bytes());
    assert_eq!(complete(&mut book, 2), A.bytes());
    assert_eq!(pending(&book), 0);
}

/// Ô tạo và thả trong cùng lần thử (chưa `commit`): chờ submit gần nhất lúc tạo, không về ngay.
#[test]
fn pool_ledger_release_before_commit() {
    let clock = Clock::new();
    let mut book = new_book(IdlePolicy::ADR, None);
    submitted(&mut book, clock.at(0), &[], Some(5));
    book.begin_frame();
    let scene = TargetDesc::scene((20, 20), FMT);
    ensure(&mut book, scene);
    assert_eq!(book.ledger().reserved(), scene.bytes());
    book.drop_persistent(TargetOwner::Scene, &FramePins::EMPTY);
    assert_eq!(
        (book.ledger().reserved(), pending(&book)),
        (0, scene.bytes())
    );
    assert_eq!(complete(&mut book, 4), 0);
    assert_eq!(complete(&mut book, 5), scene.bytes());
    end(&mut book, clock.at(16), FramePins::default());
}

/// Sau `end_frame` mọi ô vừa tạo là mục sống, nên attachment lỗi bị thả sau đó (`Gpu::finish_attachments`) đi đường mục
/// sống và chờ submit của khung.
#[test]
fn pool_ledger_commit_before_finish_attachments() {
    let clock = Clock::new();
    let quota = FakeQuota::with_quota(1 << 20);
    let mut book = new_book(IdlePolicy::ADR, Some(&quota));
    let msaa = TargetDesc::msaa((20, 20), FMT);
    submitted(&mut book, clock.at(0), &[A, msaa], Some(1));
    let snapshot = book.ledger().snapshot();
    assert_eq!((snapshot.open_grants, snapshot.live), (0, 2));
    assert_eq!(book.release_idle_msaa(&FramePins::EMPTY), msaa.bytes());
    assert_eq!(pending(&book), msaa.bytes());
    assert_eq!(quota.held(), A.bytes());
    assert_eq!(complete(&mut book, 1), msaa.bytes());
}

/// Khung bị bỏ, hạn mức 0: trong khung không ô bị pin nào rời sổ; `end_frame` nhả pin rồi mới thả (bản debug panic nếu
/// ngược lại, I-L4).
#[test]
fn pool_ledger_abandon_unpins_before_release() {
    let clock = Clock::new();
    let quota = FakeQuota::with_quota(0);
    let mut book = new_book(IdlePolicy::ADR, Some(&quota));
    submitted(&mut book, clock.at(0), &[], Some(3));
    book.begin_frame();
    let mut pins = FramePins::default();
    for desc in [A, B] {
        book.acquire(desc, TargetKind::Viewport, &mut pins)
            .expect("cấp ô");
    }
    book.release_idle(&pins);
    fit(&mut book, clock.at(1), &pins);
    assert_eq!(pending(&book), 0);
    end(&mut book, clock.at(2), pins);
    assert_eq!(book.slot_count(), 0);
    assert_eq!(pending(&book), A.bytes() + B.bytes());
    assert_eq!(complete(&mut book, 3), A.bytes() + B.bytes());
}

/// Tiến độ của một sổ, không device.
fn progress() -> (Arc<GpuHealth>, Progress) {
    let health = Arc::new(GpuHealth::default());
    (Arc::clone(&health), Progress::new(health))
}

/// `submitted` với mốc do `progress` cấp.
fn submit_with(progress: &mut Progress, book: &mut Book, t: Instant, descs: &[TargetDesc]) -> u64 {
    let mark = progress.issue();
    submitted(book, t, descs, Some(mark));
    mark
}

#[test]
fn pool_ledger_device_lost_frees_pending() {
    let clock = Clock::new();
    let mut book = new_book(IdlePolicy::ADR, None);
    let (health, mut progress) = progress();
    submit_with(&mut progress, &mut book, clock.at(0), &[A]);
    book.release_idle(&FramePins::EMPTY);
    assert_eq!(progress.drain(book.ledger_mut()), 0);
    assert_eq!(pending(&book), A.bytes());
    health.record_lost("test");
    assert_eq!(pending(&book), A.bytes(), "callback chỉ đặt cờ");
    // Byte do mất device trả không phải byte GPU báo xong.
    assert_eq!(progress.drain(book.ledger_mut()), 0);
    assert_eq!(pending(&book), 0);
}

#[test]
fn pool_ledger_release_live_after_device_lost() {
    let clock = Clock::new();
    let mut book = new_book(IdlePolicy::ADR, None);
    let (health, mut progress) = progress();
    submit_with(&mut progress, &mut book, clock.at(0), &[A]);
    health.record_lost("test");
    progress.drain(book.ledger_mut());
    assert_eq!(
        book.ledger().snapshot().held_total,
        A.bytes(),
        "ô sống ở lại"
    );
    book.release_idle(&FramePins::EMPTY);
    assert_eq!(pending(&book), 0, "không chờ GPU của device đã mất");
}

/// Báo muộn của device cũ (số submit trùng số của device mới) không trả byte của ô mới.
#[test]
fn pool_ledger_late_callback_old_device() {
    let clock = Clock::new();
    let mut book = new_book(IdlePolicy::ADR, None);
    let (health, mut progress) = progress();
    submit_with(&mut progress, &mut book, clock.at(0), &[A]);
    let old = progress.cell();
    health.record_lost("test");
    progress.drain(book.ledger_mut());
    let old_epoch = book.ledger().epoch() - 1;
    // Ô của thế hệ mới, submit rồi thả.
    let mark = submit_with(&mut progress, &mut book, clock.at(2000), &[B]);
    book.release_idle(&FramePins::EMPTY);
    let waiting = pending(&book);
    assert!(waiting >= B.bytes());
    old.fetch_max(u64::MAX, Ordering::Release);
    assert_eq!(book.ledger_mut().complete_up_to(old_epoch, mark), 0);
    progress.drain(book.ledger_mut());
    assert_eq!(pending(&book), waiting);
    assert_ne!(progress.cell().load(Ordering::Acquire), u64::MAX);
}

/// Callback chỉ ghi ô tiến độ; byte về ở lần rút của chủ sổ.
#[test]
fn pool_progress_cell_drained_on_owner_thread() {
    let clock = Clock::new();
    let mut book = new_book(IdlePolicy::ADR, None);
    let (_, mut progress) = progress();
    let mark = submit_with(&mut progress, &mut book, clock.at(0), &[A]);
    book.release_idle(&FramePins::EMPTY);
    let cell = progress.cell();
    std::thread::spawn(move || cell.fetch_max(mark, Ordering::Release))
        .join()
        .expect("callback");
    assert_eq!(pending(&book), A.bytes());
    assert_eq!(progress.drain(book.ledger_mut()), A.bytes());
    assert_eq!(pending(&book), 0);
}

/// Nhiều báo tới giữa hai lần rút, ô của báo giữa cũng về: byte trả = tổng byte rời sổ; rút lần hai trả 0.
#[test]
fn pool_drain_reports_bytes_of_every_report() {
    let clock = Clock::new();
    let quota = FakeQuota::with_quota(1 << 20);
    let mut book = new_book(IdlePolicy::ADR, Some(&quota));
    let (_, mut progress) = progress();
    let first = submit_with(&mut progress, &mut book, clock.at(0), &[A, B]);
    let second = submit_with(&mut progress, &mut book, clock.at(16), &[B]);
    let third = submit_with(&mut progress, &mut book, clock.at(32), &[]);
    book.release_idle(&FramePins::EMPTY);
    for mark in [second, first, third] {
        progress.cell().fetch_max(mark, Ordering::Release);
    }
    assert_eq!(progress.drain(book.ledger_mut()), A.bytes() + B.bytes());
    assert_eq!(progress.drain(book.ledger_mut()), 0);
}
