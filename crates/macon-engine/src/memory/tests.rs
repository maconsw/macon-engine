//! Test của sổ cái: vòng đời handle, chia hạn mức, hồ sơ/áp lực, và so với mô hình tham chiếu trên
//! chuỗi thao tác ngẫu nhiên (xorshift tự viết, hạt giống cố định; ADR 0017 QĐ-12.4, QĐ-16.2).

use super::*;

const L_UI: u64 = 8 * MIB; // UiLayout ở Balanced

fn desc(name: &'static str) -> CacheDesc {
    CacheDesc::new(name, CacheKind::UiLayout)
}

fn kind_held(ledger: &MemoryLedger, kind: CacheKind) -> u64 {
    ledger.memory_stats().kind(kind).unwrap().held
}

// ---------------------------------------------------------------- bảng hạn mức

#[test]
fn profile_table_matches_the_adr() {
    use CacheKind::*;
    use MemoryProfile::*;
    let n = MemoryPressure::Normal;
    for (kind, low, balanced, performance) in [
        (UiLayout, 4, 8, 16),
        (DisplayList, 4, 16, 32),
        (TextLayout, 32, 32, 32),
        (GpuLayer, 16, 64, 128),
    ] {
        assert_eq!(limit_for(kind, LowMemory, n), Some(low * MIB), "{kind:?}");
        assert_eq!(
            limit_for(kind, Balanced, n),
            Some(balanced * MIB),
            "{kind:?}"
        );
        assert_eq!(
            limit_for(kind, Performance, n),
            Some(performance * MIB),
            "{kind:?}"
        );
    }
    for kind in [Atlas, Other] {
        for profile in [LowMemory, Balanced, Performance] {
            for pressure in [n, MemoryPressure::Hidden, MemoryPressure::Low] {
                assert_eq!(limit_for(kind, profile, pressure), None);
            }
        }
    }
}

#[test]
fn pressure_lowers_to_the_low_memory_row_and_hidden_empties_gpu_layers() {
    use MemoryPressure::*;
    for profile in [
        MemoryProfile::LowMemory,
        MemoryProfile::Balanced,
        MemoryProfile::Performance,
    ] {
        for kind in [
            CacheKind::UiLayout,
            CacheKind::DisplayList,
            CacheKind::TextLayout,
        ] {
            let low = limit_for(kind, MemoryProfile::LowMemory, Normal);
            assert_eq!(limit_for(kind, profile, Low), low, "{profile:?} {kind:?}");
            assert_eq!(
                limit_for(kind, profile, Hidden),
                low,
                "{profile:?} {kind:?}"
            );
        }
        assert_eq!(limit_for(CacheKind::GpuLayer, profile, Hidden), Some(0));
        assert_eq!(
            limit_for(CacheKind::GpuLayer, profile, Low),
            Some(16 * MIB),
            "Low giữ GPU Layer ở mức LowMemory"
        );
    }
    // Không đổi trần 32 MiB của cache chữ trong R0-MEM (QĐ-13).
    assert_eq!(
        limit_for(CacheKind::TextLayout, MemoryProfile::Balanced, Hidden),
        Some(TEXT_LAYOUT_INTERIM_LIMIT)
    );
}

// ---------------------------------------------------------------- vòng đời (7.1 R0-MEM (5))

#[test]
fn duplicate_name_and_instance_is_rejected_but_another_instance_is_ok() {
    let mut ledger = MemoryLedger::new();
    let a = ledger.register_cache(desc("ui")).unwrap();
    assert_eq!(
        ledger.register_cache(desc("ui")).unwrap_err(),
        CacheError::DuplicateName {
            name: "ui",
            instance: 0
        }
    );
    let b = ledger.register_cache(desc("ui").with_instance(1)).unwrap();
    assert_eq!(
        ledger
            .memory_stats()
            .kind(CacheKind::UiLayout)
            .unwrap()
            .caches,
        2
    );
    ledger.unregister_cache(a).unwrap();
    ledger.unregister_cache(b).unwrap();
}

/// Codex r0-mem-r2 (nên sửa): tên tiền tố `"macon."` dành cho engine; app bị từ chối với mọi bản
/// thể (không cấp slot nào), còn cache của engine vẫn đăng ký được tên đó sau.
#[test]
fn engine_prefix_is_reserved_for_engine_caches() {
    let mut ledger = MemoryLedger::new();
    for instance in [0, 7] {
        assert_eq!(
            ledger
                .register_cache(desc("macon.viewport_pool").with_instance(instance))
                .unwrap_err(),
            CacheError::ReservedName {
                name: "macon.viewport_pool"
            }
        );
    }
    assert!(ledger.memory_stats().caches.is_empty());
    // Chỉ đúng tiền tố có dấu chấm.
    let app = ledger.register_cache(desc("maconsw.rows")).unwrap();
    let engine = CacheLink::register(&ledger, desc("macon.viewport_pool")).unwrap();
    assert_eq!(ledger.memory_stats().caches.len(), 2);
    drop(engine);
    ledger.unregister_cache(app).unwrap();
}

#[test]
fn unregister_then_register_again_reuses_the_slot_with_a_new_generation() {
    let mut ledger = MemoryLedger::new();
    let a = ledger.register_cache(desc("ui")).unwrap();
    let (slot, generation) = (a.slot, a.generation);
    assert_eq!(ledger.try_reserve(&a, 100), Reservation::Granted);
    ledger.unregister_cache(a).unwrap();
    assert_eq!(
        kind_held(&ledger, CacheKind::UiLayout),
        0,
        "byte trả về loại"
    );
    let again = ledger.register_cache(desc("ui")).unwrap();
    assert_eq!(again.slot, slot, "slot được dùng lại");
    assert_eq!(again.generation, generation + 1, "thế hệ tăng");
    assert_eq!(ledger.cache_quota(&again), L_UI);
    ledger.unregister_cache(again).unwrap();
}

#[test]
fn a_handle_from_another_ledger_is_denied_and_counted() {
    let mut mine = MemoryLedger::new();
    let mut other = MemoryLedger::new();
    let foreign = other.register_cache(desc("ui")).unwrap();
    let own = mine.register_cache(desc("ui")).unwrap();
    assert_eq!(
        mine.try_reserve(&foreign, 64),
        Reservation::Denied { shortfall: 64 }
    );
    let stats = mine.memory_stats();
    assert_eq!(stats.invalid_handle_uses, 1);
    assert_eq!(
        stats.cache("ui", 0).unwrap().held,
        0,
        "không đổi gì trong sổ"
    );
    // Các thao tác khác cũng không đổi gì, và đều được đếm.
    mine.release(&foreign, 1);
    mine.report_cache(&foreign, 1, 1);
    mine.set_cache_weight(&foreign, 9);
    assert_eq!(mine.cache_quota(&foreign), 0);
    // Hủy nhầm sổ: handle được trả lại nguyên vẹn (Codex r0-mem-r2).
    let foreign = mine.unregister_cache(foreign).unwrap_err();
    let stats = mine.memory_stats();
    assert_eq!(stats.invalid_handle_uses, 5);
    assert_eq!(stats.caches.len(), 1);
    assert_eq!(stats.cache("ui", 0).unwrap().weight, 1);
    mine.unregister_cache(own).unwrap();
    // Sổ gốc quét SAU lời gọi sai: handle còn sống nên đăng ký và byte vẫn giữ.
    assert!(other.try_reserve(&foreign, 64).is_granted());
    assert_eq!(other.sweep_orphans(), 0, "không bị coi là mồ côi");
    let stats = other.memory_stats();
    assert_eq!(stats.caches_orphaned, 0);
    assert_eq!(stats.cache("ui", 0).unwrap().held, 64, "sổ kia không bị gỡ");
    // Handle trả lại vẫn hủy được ở đúng sổ.
    other.unregister_cache(foreign).unwrap();
    assert!(other.memory_stats().caches.is_empty());
    assert_eq!(other.memory_stats().invalid_handle_uses, 0);
}

#[test]
fn a_stale_generation_is_denied_and_counted() {
    let mut ledger = MemoryLedger::new();
    let a = ledger.register_cache(desc("ui")).unwrap();
    // Mã an toàn không giữ được handle cũ (unregister tiêu thụ nó): dựng tay để kiểm lưới thứ hai.
    let stale = CacheHandle {
        ledger: a.ledger,
        slot: a.slot,
        generation: a.generation,
        _alive: Arc::new(()),
    };
    ledger.unregister_cache(a).unwrap();
    let b = ledger.register_cache(desc("other")).unwrap();
    assert_eq!(b.slot, stale.slot);
    assert_eq!(
        ledger.try_reserve(&stale, 10),
        Reservation::Denied { shortfall: 10 }
    );
    assert_eq!(ledger.memory_stats().invalid_handle_uses, 1);
    assert_eq!(ledger.memory_stats().cache("other", 0).unwrap().held, 0);
    ledger.unregister_cache(b).unwrap();
}

#[test]
fn dropping_without_unregister_is_swept_returns_bytes_and_redistributes() {
    let mut ledger = MemoryLedger::new();
    let keep = ledger.register_cache(desc("keep")).unwrap();
    let lost = ledger.register_cache(desc("lost")).unwrap();
    assert_eq!(ledger.cache_quota(&keep), L_UI / 2);
    assert_eq!(ledger.try_reserve(&lost, 1000), Reservation::Granted);
    drop(lost);
    // Chưa quét: vẫn giữ.
    assert_eq!(kind_held(&ledger, CacheKind::UiLayout), 1000);
    assert_eq!(ledger.sweep_orphans(), 1);
    let stats = ledger.memory_stats();
    assert_eq!(stats.caches_orphaned, 1);
    assert_eq!(stats.kind(CacheKind::UiLayout).unwrap().held, 0);
    assert_eq!(ledger.cache_quota(&keep), L_UI, "hạn mức chia lại");
    assert_eq!(ledger.sweep_orphans(), 0);
    // Tên của cache mồ côi đăng ký lại được (đăng ký cũng quét).
    let lost2 = ledger.register_cache(desc("lost2")).unwrap();
    drop(lost2);
    let again = ledger.register_cache(desc("lost2")).unwrap();
    assert_eq!(ledger.memory_stats().caches_orphaned, 2);
    ledger.unregister_cache(again).unwrap();
    ledger.unregister_cache(keep).unwrap();
}

#[test]
fn weight_zero_is_raised_to_one() {
    let mut ledger = MemoryLedger::new();
    let a = ledger.register_cache(desc("a").with_weight(0)).unwrap();
    let b = ledger.register_cache(desc("b")).unwrap();
    assert_eq!(ledger.cache_quota(&a), ledger.cache_quota(&b));
    ledger.set_cache_weight(&a, 0);
    assert_eq!(ledger.memory_stats().cache("a", 0).unwrap().weight, 1);
    ledger.unregister_cache(a).unwrap();
    ledger.unregister_cache(b).unwrap();
}

// ---------------------------------------------------------------- chia hạn mức (7.1 R0-MEM (6))

#[test]
fn weights_one_one_two_split_a_quarter_a_quarter_and_a_half() {
    let mut ledger = MemoryLedger::new();
    let a = ledger.register_cache(desc("a")).unwrap();
    let b = ledger.register_cache(desc("b")).unwrap();
    let c = ledger.register_cache(desc("c").with_weight(2)).unwrap();
    assert_eq!(ledger.cache_quota(&a), L_UI / 4);
    assert_eq!(ledger.cache_quota(&b), L_UI / 4);
    assert_eq!(ledger.cache_quota(&c), L_UI / 2);
    // Chia lấy phần nguyên: với L không chia hết, Σq ≤ L và phần dư < số cache.
    ledger.set_memory_profile(MemoryProfile::Performance); // 16 MiB
    ledger.set_cache_weight(&c, 3);
    let total: u64 = [&a, &b, &c].iter().map(|h| ledger.cache_quota(h)).sum();
    assert!(total <= 16 * MIB && 16 * MIB - total < 3, "{total}");
    for h in [a, b, c] {
        ledger.unregister_cache(h).unwrap();
    }
}

#[test]
fn floors_that_fit_are_given_first_and_the_rest_is_split_by_weight() {
    let mut ledger = MemoryLedger::new();
    let a = ledger
        .register_cache(desc("a").with_min_bytes(2 * MIB))
        .unwrap();
    let b = ledger.register_cache(desc("b")).unwrap();
    // (8 - 2) MiB chia đôi.
    assert_eq!(ledger.cache_quota(&a), 2 * MIB + 3 * MIB);
    assert_eq!(ledger.cache_quota(&b), 3 * MIB);
    assert!(
        !ledger
            .memory_stats()
            .kind(CacheKind::UiLayout)
            .unwrap()
            .floors_unmet
    );
    ledger.unregister_cache(a).unwrap();
    ledger.unregister_cache(b).unwrap();
}

#[test]
fn floors_over_the_limit_shrink_proportionally_and_are_flagged() {
    let mut ledger = MemoryLedger::new();
    let a = ledger
        .register_cache(desc("a").with_min_bytes(6 * MIB))
        .unwrap();
    let b = ledger
        .register_cache(desc("b").with_min_bytes(10 * MIB))
        .unwrap();
    let c = ledger.register_cache(desc("c")).unwrap();
    // Σm = 16 MiB > L = 8 MiB: q_i = L · m_i / Σm.
    assert_eq!(ledger.cache_quota(&a), 3 * MIB);
    assert_eq!(ledger.cache_quota(&b), 5 * MIB);
    assert_eq!(ledger.cache_quota(&c), 0);
    assert!(
        ledger
            .memory_stats()
            .kind(CacheKind::UiLayout)
            .unwrap()
            .floors_unmet
    );
    ledger.unregister_cache(b).unwrap();
    assert!(
        !ledger
            .memory_stats()
            .kind(CacheKind::UiLayout)
            .unwrap()
            .floors_unmet
    );
    for h in [a, c] {
        ledger.unregister_cache(h).unwrap();
    }
}

#[test]
fn a_new_cache_is_denied_until_the_old_one_releases_and_the_kind_never_exceeds_its_limit() {
    let mut ledger = MemoryLedger::new();
    let old = ledger.register_cache(desc("old")).unwrap();
    assert_eq!(ledger.try_reserve(&old, L_UI), Reservation::Granted);
    let new = ledger.register_cache(desc("new")).unwrap();
    assert_eq!(ledger.cache_quota(&new), L_UI / 2);
    assert_eq!(
        ledger.cache_quota(&old),
        L_UI / 2,
        "q của cache cũ giảm ngay"
    );
    // Cache mới có chỗ theo q nhưng tổng loại đã đầy.
    assert_eq!(
        ledger.try_reserve(&new, 1),
        Reservation::Denied { shortfall: 1 }
    );
    // Cache cũ đang vượt hạn mức: bị từ chối tới khi về ≤ q.
    assert_eq!(
        ledger.try_reserve(&old, 1),
        Reservation::Denied {
            shortfall: L_UI / 2 + 1
        }
    );
    assert!(kind_held(&ledger, CacheKind::UiLayout) <= L_UI);
    // Cache cũ trả dần; cache mới chỉ được cấp phần đã trả.
    ledger.release(&old, MIB);
    assert_eq!(
        ledger.try_reserve(&new, 2 * MIB),
        Reservation::Denied { shortfall: MIB }
    );
    assert_eq!(ledger.try_reserve(&new, MIB), Reservation::Granted);
    assert!(kind_held(&ledger, CacheKind::UiLayout) <= L_UI);
    ledger.release(&old, L_UI / 2 - MIB);
    assert_eq!(
        ledger.try_reserve(&new, L_UI / 2 - MIB),
        Reservation::Granted
    );
    assert_eq!(kind_held(&ledger, CacheKind::UiLayout), L_UI);
    let stats = ledger.memory_stats();
    assert_eq!(stats.cache("new", 0).unwrap().reserve_denied, 2);
    assert_eq!(stats.cache("old", 0).unwrap().reserve_denied, 1);
    ledger.unregister_cache(old).unwrap();
    ledger.unregister_cache(new).unwrap();
}

#[test]
fn removing_a_cache_raises_the_remaining_quotas() {
    let mut ledger = MemoryLedger::new();
    let a = ledger.register_cache(desc("a")).unwrap();
    let b = ledger.register_cache(desc("b")).unwrap();
    let c = ledger.register_cache(desc("c")).unwrap();
    assert_eq!(ledger.cache_quota(&a), L_UI / 3);
    ledger.unregister_cache(c).unwrap();
    assert_eq!(ledger.cache_quota(&a), L_UI / 2);
    assert_eq!(ledger.cache_quota(&b), L_UI / 2);
    ledger.unregister_cache(a).unwrap();
    ledger.unregister_cache(b).unwrap();
}

#[test]
fn unlimited_kinds_always_grant_and_only_record() {
    let mut ledger = MemoryLedger::with_profile(MemoryProfile::LowMemory);
    let atlas = ledger
        .register_cache(CacheDesc::new("atlas", CacheKind::Atlas))
        .unwrap();
    ledger.set_memory_pressure(MemoryPressure::Hidden);
    assert_eq!(ledger.cache_quota(&atlas), u64::MAX);
    assert_eq!(ledger.try_reserve(&atlas, 8 * MIB), Reservation::Granted);
    assert_eq!(kind_held(&ledger, CacheKind::Atlas), 8 * MIB);
    assert_eq!(ledger.kind_limit(CacheKind::Atlas), None);
    ledger.unregister_cache(atlas).unwrap();
}

#[test]
fn report_sets_held_and_counts_reports_over_quota() {
    let mut ledger = MemoryLedger::new();
    let a = ledger.register_cache(desc("a")).unwrap();
    assert_eq!(ledger.try_reserve(&a, 100), Reservation::Granted);
    ledger.report_cache(&a, 250, 3);
    let stats = ledger.memory_stats();
    let cache = stats.cache("a", 0).unwrap();
    assert_eq!(
        (cache.held, cache.entries, cache.over_quota_reports),
        (250, 3, 0)
    );
    assert_eq!(stats.kind(CacheKind::UiLayout).unwrap().held, 250);
    ledger.report_cache(&a, L_UI + 1, 4);
    assert_eq!(
        ledger
            .memory_stats()
            .cache("a", 0)
            .unwrap()
            .over_quota_reports,
        1
    );
    // Vượt do đối chiếu (I3): mọi đặt trước bị từ chối cho tới khi trả.
    assert!(!ledger.try_reserve(&a, 0).is_granted());
    ledger.release(&a, u64::MAX);
    assert_eq!(kind_held(&ledger, CacheKind::UiLayout), 0);
    ledger.unregister_cache(a).unwrap();
}

#[test]
fn lowering_the_limit_bounds_the_excess_and_blocks_growth_until_owners_evict() {
    let mut ledger = MemoryLedger::new();
    let gpu = ledger
        .register_cache(CacheDesc::new("layer", CacheKind::GpuLayer))
        .unwrap();
    assert_eq!(ledger.try_reserve(&gpu, 64 * MIB), Reservation::Granted);
    ledger.set_memory_profile(MemoryProfile::LowMemory);
    let (old, new) = (64 * MIB, 16 * MIB);
    let held = kind_held(&ledger, CacheKind::GpuLayer);
    assert!(held - new <= old - new, "(I2)");
    assert!(!ledger.try_reserve(&gpu, 1).is_granted(), "không tăng thêm");
    // Ẩn: GPU Layer về 0 (Q8).
    ledger.set_memory_pressure(MemoryPressure::Hidden);
    assert_eq!(ledger.kind_limit(CacheKind::GpuLayer), Some(0));
    assert_eq!(ledger.cache_quota(&gpu), 0);
    ledger.release(&gpu, held);
    assert_eq!(kind_held(&ledger, CacheKind::GpuLayer), 0);
    ledger.set_memory_pressure(MemoryPressure::Normal);
    assert_eq!(ledger.try_reserve(&gpu, 16 * MIB), Reservation::Granted);
    ledger.unregister_cache(gpu).unwrap();
}

#[test]
fn engine_links_unregister_on_drop_without_counting_an_orphan() {
    let mut ledger = MemoryLedger::new();
    let link =
        CacheLink::register(&ledger, CacheDesc::new("engine", CacheKind::TextLayout)).unwrap();
    assert!(link.try_reserve(10).is_granted());
    assert_eq!(link.quota(), TEXT_LAYOUT_INTERIM_LIMIT);
    drop(link);
    assert_eq!(ledger.sweep_orphans(), 0);
    let stats = ledger.memory_stats();
    assert_eq!((stats.caches.len(), stats.caches_orphaned), (0, 0));
    assert_eq!(stats.kind(CacheKind::TextLayout).unwrap().held, 0);
}

/// `CacheLink::would_grant` (phép đo trước của sổ tài nguyên, Codex wp-t1-r6 #4) trả đúng câu trả
/// lời của `try_reserve` ngay sau đó, cả khi chỉ trần của loại thiếu, và không đổi gì (kể cả
/// `reserve_denied`).
#[test]
fn would_grant_agrees_with_try_reserve_and_changes_nothing() {
    let mut ledger = MemoryLedger::new();
    let links = [
        CacheLink::register(&ledger, CacheDesc::new("macon.a", CacheKind::GpuLayer)).unwrap(),
        CacheLink::register(&ledger, CacheDesc::new("macon.b", CacheKind::GpuLayer)).unwrap(),
    ];
    let mut held = [0u64; 2];
    let mut rng = Rng::new(0x0015_0006);
    let (mut granted, mut denied) = (0, 0);
    for step in 0..4_000 {
        if rng.next().is_multiple_of(10) {
            let profile = [
                MemoryProfile::LowMemory,
                MemoryProfile::Balanced,
                MemoryProfile::Performance,
            ][(rng.next() % 3) as usize];
            ledger.set_memory_profile(profile);
        }
        let i = (rng.next() % 2) as usize;
        if rng.next().is_multiple_of(3) && held[i] > 0 {
            let bytes = rng.next() % held[i] + 1;
            links[i].release(bytes);
            held[i] -= bytes;
            continue;
        }
        let bytes = rng.next() % (24 << 20);
        let before = ledger.memory_stats();
        let predicted = links[i].would_grant(bytes);
        assert_eq!(
            ledger.memory_stats(),
            before,
            "step {step}: would_grant changes nothing"
        );
        let actual = links[i].try_reserve(bytes).is_granted();
        assert_eq!(predicted, actual, "step {step}: cache {i}, {bytes} bytes");
        if actual {
            held[i] += bytes;
            granted += 1;
        } else {
            denied += 1;
        }
    }
    assert!(
        granted > 0 && denied > 0,
        "{granted} granted, {denied} denied"
    );
    let dead = CacheLink {
        ledger: ledger.share(),
        handle: None,
    };
    assert!(!dead.would_grant(0), "an unregistered link never grants");
}

// ---------------------------------------------------------------- mô hình tham chiếu ngẫu nhiên

/// xorshift64* với hạt giống cố định.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }

    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// Một dòng so sánh: tên, bản thể, loại, trọng số, sàn, giữ, hạn mức, số mục, bị từ chối, báo vượt.
type Row = (
    &'static str,
    u64,
    CacheKind,
    u32,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
);

/// Một cache trong mô hình.
#[derive(Debug, Clone)]
struct ModelCache {
    name: &'static str,
    instance: u64,
    kind: CacheKind,
    weight: u32,
    min_bytes: u64,
    held: u64,
    entries: u64,
    denied: u64,
    over: u64,
}

/// Mô hình tham chiếu: tính lại mọi thứ từ đầu, viết thẳng theo công thức QĐ-12.2.
#[derive(Debug, Default)]
struct Model {
    profile: MemoryProfile,
    pressure: MemoryPressure,
    caches: Vec<ModelCache>,
    orphaned: u64,
    invalid: u64,
}

impl Model {
    fn limit(&self, kind: CacheKind) -> Option<u64> {
        limit_for(kind, self.profile, self.pressure)
    }

    fn quota(&self, i: usize) -> u64 {
        let me = &self.caches[i];
        let Some(limit) = self.limit(me.kind) else {
            return u64::MAX;
        };
        let same = || self.caches.iter().filter(|c| c.kind == me.kind);
        let floors: u128 = same().map(|c| u128::from(c.min_bytes)).sum();
        let weights: u128 = same().map(|c| u128::from(c.weight)).sum();
        let limit = u128::from(limit);
        let q = if floors > limit {
            limit * u128::from(me.min_bytes) / floors
        } else {
            u128::from(me.min_bytes) + (limit - floors) * u128::from(me.weight) / weights
        };
        q as u64
    }

    fn held(&self, kind: CacheKind) -> u64 {
        self.caches
            .iter()
            .filter(|c| c.kind == kind)
            .map(|c| c.held)
            .sum()
    }

    fn find(&self, name: &str, instance: u64) -> usize {
        self.caches
            .iter()
            .position(|c| c.name == name && c.instance == instance)
            .expect("cache có trong mô hình")
    }

    fn try_reserve(&mut self, i: usize, bytes: u64) -> Reservation {
        let kind = self.caches[i].kind;
        if let Some(limit) = self.limit(kind) {
            let quota = self.quota(i);
            let over = |held: u64, cap: u64| {
                (u128::from(held) + u128::from(bytes)).saturating_sub(u128::from(cap))
            };
            let shortfall = over(self.caches[i].held, quota).max(over(self.held(kind), limit));
            if shortfall > 0 {
                self.caches[i].denied += 1;
                return Reservation::Denied {
                    shortfall: shortfall as u64,
                };
            }
            // (I1): mọi lần cấp thoả cả hai điều kiện tại thời điểm cấp.
            assert!(self.caches[i].held + bytes <= quota);
            assert!(self.held(kind) + bytes <= limit);
        }
        self.caches[i].held += bytes;
        Reservation::Granted
    }

    fn stats(&self) -> Vec<Row> {
        let mut out: Vec<_> = (0..self.caches.len())
            .map(|i| {
                let c = &self.caches[i];
                (
                    c.name,
                    c.instance,
                    c.kind,
                    c.weight,
                    c.min_bytes,
                    c.held,
                    self.quota(i),
                    c.entries,
                    c.denied,
                    c.over,
                )
            })
            .collect();
        out.sort_by_key(|t| (t.0, t.1));
        out
    }
}

fn ledger_rows(stats: &MemoryStats) -> Vec<Row> {
    let mut out: Vec<_> = stats
        .caches
        .iter()
        .map(|c| {
            (
                c.name,
                c.instance,
                c.kind,
                c.weight,
                c.min_bytes,
                c.held,
                c.quota,
                c.entries,
                c.reserve_denied,
                c.over_quota_reports,
            )
        })
        .collect();
    out.sort_by_key(|t| (t.0, t.1));
    out
}

const NAMES: [&str; 3] = ["a", "b", "c"];
const KINDS: [CacheKind; 4] = [
    CacheKind::UiLayout,
    CacheKind::DisplayList,
    CacheKind::GpuLayer,
    CacheKind::Atlas,
];
const PROFILES: [MemoryProfile; 3] = [
    MemoryProfile::LowMemory,
    MemoryProfile::Balanced,
    MemoryProfile::Performance,
];
const PRESSURES: [MemoryPressure; 3] = [
    MemoryPressure::Normal,
    MemoryPressure::Hidden,
    MemoryPressure::Low,
];

/// Số byte ngẫu nhiên: thường nhỏ, đôi khi cỡ hạn mức, để chạm cả hai nhánh.
fn amount(rng: &mut Rng) -> u64 {
    match rng.below(4) {
        0 => rng.below(4096),
        1 => rng.below(MIB),
        2 => rng.below(8 * MIB),
        _ => rng.below(40 * MIB),
    }
}

fn run_scenario(seed: u64, steps: usize) {
    let mut rng = Rng::new(seed);
    let mut ledger = MemoryLedger::new();
    let mut foreign_ledger = MemoryLedger::new();
    let foreign = foreign_ledger.register_cache(desc("foreign")).unwrap();
    let mut model = Model::default();
    let mut handles: Vec<(CacheHandle, &'static str, u64)> = Vec::new();
    // Phần vượt cho phép theo loại: chỉ đổi khi hạn mức giảm (I2) hoặc khi đối chiếu (I3).
    let mut prev_held = [0_u64; KIND_COUNT];
    for step in 0..steps {
        let limits_before: Vec<Option<u64>> =
            CacheKind::ALL.iter().map(|&k| model.limit(k)).collect();
        let mut reported = false;
        let op = rng.below(13);
        match op {
            0 | 1 => {
                let name = NAMES[rng.below(3) as usize];
                let instance = rng.below(2);
                let kind = KINDS[rng.below(4) as usize];
                let d = CacheDesc::new(name, kind)
                    .with_instance(instance)
                    .with_weight(rng.below(4) as u32)
                    .with_min_bytes(if rng.below(3) == 0 {
                        amount(&mut rng)
                    } else {
                        0
                    });
                // Đăng ký cũng quét mồ côi.
                let orphans = model.caches.len() - handles.len();
                let live: Vec<(&str, u64)> = handles.iter().map(|h| (h.1, h.2)).collect();
                model
                    .caches
                    .retain(|c| live.contains(&(c.name, c.instance)));
                model.orphaned += orphans as u64;
                let duplicate = model
                    .caches
                    .iter()
                    .any(|c| c.name == name && c.instance == instance);
                match ledger.register_cache(d.clone()) {
                    Ok(handle) => {
                        assert!(!duplicate, "seed {seed} bước {step}: phải trùng");
                        model.caches.push(ModelCache {
                            name,
                            instance,
                            kind,
                            weight: d.weight,
                            min_bytes: d.min_bytes,
                            held: 0,
                            entries: 0,
                            denied: 0,
                            over: 0,
                        });
                        handles.push((handle, name, instance));
                    }
                    Err(CacheError::DuplicateName { .. }) => {
                        assert!(duplicate, "seed {seed} bước {step}")
                    }
                    Err(e) => panic!("seed {seed} bước {step}: {e}"),
                }
            }
            2 if !handles.is_empty() => {
                let (handle, name, instance) =
                    handles.swap_remove(rng.below(handles.len() as u64) as usize);
                let i = model.find(name, instance);
                model.caches.remove(i);
                ledger.unregister_cache(handle).unwrap();
            }
            3 if !handles.is_empty() => {
                // Drop không hủy: mô hình vẫn giữ tới lần quét.
                handles.swap_remove(rng.below(handles.len() as u64) as usize);
            }
            4..=6 if !handles.is_empty() => {
                let h = &handles[rng.below(handles.len() as u64) as usize];
                let i = model.find(h.1, h.2);
                let bytes = amount(&mut rng);
                let expected = model.try_reserve(i, bytes);
                assert_eq!(
                    ledger.try_reserve(&h.0, bytes),
                    expected,
                    "seed {seed} bước {step}"
                );
            }
            7 if !handles.is_empty() => {
                let h = &handles[rng.below(handles.len() as u64) as usize];
                let i = model.find(h.1, h.2);
                let bytes = amount(&mut rng);
                model.caches[i].held -= bytes.min(model.caches[i].held);
                ledger.release(&h.0, bytes);
            }
            8 if !handles.is_empty() => {
                let h = &handles[rng.below(handles.len() as u64) as usize];
                let i = model.find(h.1, h.2);
                let (bytes, entries) = (amount(&mut rng), rng.below(100));
                let c = &mut model.caches[i];
                c.held = bytes;
                c.entries = entries;
                if bytes > model.quota(i) {
                    model.caches[i].over += 1;
                }
                ledger.report_cache(&h.0, bytes, entries);
                reported = true;
            }
            9 if !handles.is_empty() => {
                let h = &handles[rng.below(handles.len() as u64) as usize];
                let i = model.find(h.1, h.2);
                let weight = rng.below(5) as u32;
                model.caches[i].weight = weight.max(1);
                ledger.set_cache_weight(&h.0, weight);
            }
            10 => {
                let profile = PROFILES[rng.below(3) as usize];
                model.profile = profile;
                ledger.set_memory_profile(profile);
            }
            11 => {
                let pressure = PRESSURES[rng.below(3) as usize];
                model.pressure = pressure;
                ledger.set_memory_pressure(pressure);
            }
            12 => {
                // Bước "chủ đuổi": mọi chủ trả về ≤ hạn mức của mình; sau đó H_k ≤ L_k.
                for h in &handles {
                    let i = model.find(h.1, h.2);
                    let excess = model.caches[i].held.saturating_sub(model.quota(i));
                    model.caches[i].held -= excess;
                    ledger.release(&h.0, excess);
                }
                for kind in CacheKind::ALL {
                    let live_held: u64 = handles
                        .iter()
                        .map(|h| model.find(h.1, h.2))
                        .filter(|&i| model.caches[i].kind == kind)
                        .map(|i| model.caches[i].held)
                        .sum();
                    if let Some(limit) = model.limit(kind) {
                        assert!(
                            live_held <= limit,
                            "seed {seed} bước {step}: {kind:?} sau khi đuổi"
                        );
                    }
                }
                // Dùng nhầm handle của sổ khác: không đổi gì.
                model.invalid += 1;
                assert_eq!(
                    ledger.try_reserve(&foreign, 7),
                    Reservation::Denied { shortfall: 7 }
                );
            }
            _ => {
                let orphans = model.caches.len() - handles.len();
                let live: Vec<(&str, u64)> = handles.iter().map(|h| (h.1, h.2)).collect();
                model
                    .caches
                    .retain(|c| live.contains(&(c.name, c.instance)));
                model.orphaned += orphans as u64;
                assert_eq!(ledger.sweep_orphans(), orphans, "seed {seed} bước {step}");
            }
        }
        // So từng cache và bộ đếm với mô hình.
        let stats = ledger.memory_stats();
        assert_eq!(
            ledger_rows(&stats),
            model.stats(),
            "seed {seed} bước {step} op {op}"
        );
        assert_eq!(
            stats.caches_orphaned, model.orphaned,
            "seed {seed} bước {step}"
        );
        assert_eq!(
            stats.invalid_handle_uses, model.invalid,
            "seed {seed} bước {step}"
        );
        assert_eq!(
            (stats.profile, stats.pressure),
            (model.profile, model.pressure)
        );
        for (k, kind) in CacheKind::ALL.iter().enumerate() {
            let ks = stats.kind(*kind).unwrap();
            assert_eq!(
                ks.held,
                model.held(*kind),
                "seed {seed} bước {step} {kind:?}"
            );
            assert_eq!(ks.limit, model.limit(*kind));
            let Some(limit) = ks.limit else {
                prev_held[k] = ks.held;
                continue;
            };
            // Σ q_i ≤ L_k.
            let quotas: u64 = stats
                .caches
                .iter()
                .filter(|c| c.kind == *kind)
                .map(|c| c.quota)
                .sum();
            assert!(
                quotas <= limit,
                "seed {seed} bước {step} {kind:?}: Σq {quotas} > L {limit}"
            );
            // (I2): phần vượt không tăng ngoài đối chiếu; khi hạn mức vừa giảm thì bị chặn bởi mức giảm.
            if !reported && ks.held > limit {
                assert!(
                    ks.held <= prev_held[k],
                    "seed {seed} bước {step} {kind:?}: vượt tăng từ {} lên {}",
                    prev_held[k],
                    ks.held
                );
                if let Some(Some(before)) = limits_before.get(k)
                    && *before > limit
                    && prev_held[k] <= *before
                {
                    assert!(
                        ks.held - limit <= before - limit,
                        "seed {seed} bước {step} {kind:?}"
                    );
                }
            }
            prev_held[k] = ks.held;
        }
    }
    for (handle, _, _) in handles {
        ledger.unregister_cache(handle).unwrap();
    }
    foreign_ledger.unregister_cache(foreign).unwrap();
}

#[test]
fn ledger_matches_the_reference_model_on_random_operation_sequences() {
    for seed in 0..64 {
        run_scenario(seed, 400);
    }
}

// ------------------------------------------- ví dụ cache của app (`Context::register_cache`)

/// Chi phí thực một hàng như ví dụ ở rustdoc của `Context::register_cache`.
fn example_cost(row: &[u8]) -> u64 {
    (row.len() + size_of::<Box<[u8]>>() + 2 * size_of::<usize>()) as u64
}

/// Bản sao logic `store`/`trim` của ví dụ, chạy trên sổ cái (không cần `Context`).
struct ExampleRows {
    rows: std::collections::LinkedList<Box<[u8]>>,
    held: u64,
}

impl ExampleRows {
    fn trim(&mut self, ledger: &mut MemoryLedger, cache: &CacheHandle) {
        let quota = ledger.cache_quota(cache);
        while self.held > quota {
            let Some(row) = self.rows.pop_front() else {
                break;
            };
            let freed = example_cost(&row);
            ledger.release(cache, freed);
            self.held -= freed;
        }
    }

    fn store(&mut self, ledger: &mut MemoryLedger, cache: &CacheHandle, row: Vec<u8>) {
        let row = row.into_boxed_slice();
        let bytes = example_cost(&row);
        if let Reservation::Denied { shortfall } = ledger.try_reserve(cache, bytes) {
            let mut freed = 0;
            while freed < shortfall {
                let Some(old) = self.rows.pop_front() else {
                    break;
                };
                freed += example_cost(&old);
            }
            ledger.release(cache, freed);
            self.held -= freed;
            if !ledger.try_reserve(cache, bytes).is_granted() {
                return;
            }
        }
        self.held += bytes;
        self.rows.push_back(row);
    }

    /// Byte app thực sự giữ, đo lại từ dữ liệu (không dùng `held`).
    fn measured(&self) -> u64 {
        self.rows.iter().map(|row| example_cost(row)).sum()
    }
}

#[test]
fn example_app_cache_reserves_the_bytes_it_really_holds() {
    // Vec có capacity lớn hơn len: đặt trước theo `len` sẽ thiếu.
    let mut spare = Vec::with_capacity(4096);
    spare.extend_from_slice(&[7; 10]);
    assert!(spare.capacity() >= 4096 && spare.len() == 10);
    let empty_with_capacity: Vec<u8> = Vec::with_capacity(4096);
    assert_eq!(empty_with_capacity.len(), 0, "đặt trước theo len là 0 byte");
    let boxed = spare.into_boxed_slice();
    assert_eq!(boxed.len(), 10, "into_boxed_slice bỏ phần dư");
    assert_eq!(boxed.into_vec().capacity(), 10, "len == capacity");

    let mut ledger = MemoryLedger::new();
    let cache = ledger
        .register_cache(CacheDesc::new("app.rows", CacheKind::DisplayList))
        .unwrap();
    let mut app = ExampleRows {
        rows: Default::default(),
        held: 0,
    };
    // Hàng 1 MiB với capacity gấp đôi: đủ nhiều để chạm trần loại (16 MiB ở Balanced) và đuổi.
    let mut evicted = false;
    for i in 0..40_usize {
        let mut row = Vec::with_capacity(2 * 1024 * 1024);
        row.resize(1024 * 1024 + i, 0);
        let before = app.rows.len();
        app.store(&mut ledger, &cache, row);
        evicted |= app.rows.len() <= before;
        let stats = ledger.memory_stats();
        let held = stats.cache("app.rows", 0).unwrap().held;
        assert_eq!(held, app.held, "sổ khớp phần app đặt trước (bước {i})");
        assert_eq!(held, app.measured(), "đặt trước = byte thực giữ (bước {i})");
        assert!(held <= ledger.cache_quota(&cache), "bước {i}");
    }
    assert!(evicted, "phải chạm hạn mức và đuổi");
    // Hạ hồ sơ: hạn mức giảm, `trim` đầu sự kiện kế tiếp đưa phần giữ về dưới hạn mức mới.
    ledger.set_memory_profile(MemoryProfile::LowMemory);
    app.trim(&mut ledger, &cache);
    let held = ledger.memory_stats().cache("app.rows", 0).unwrap().held;
    assert_eq!(held, app.measured());
    assert!(held <= ledger.cache_quota(&cache));
    // Hàng rỗng nhưng capacity lớn: chi phí chỉ là nút, không phải 0 và không phải 4096.
    let node = example_cost(&[]);
    let before = app.held;
    app.store(&mut ledger, &cache, Vec::with_capacity(4096));
    assert_eq!(app.held - before, node);
    assert_eq!(app.held, app.measured());
}

// ---------------------------------------------------------------- chi phí đường nóng

/// Chi phí `try_reserve` + `release` và `report_cache` (qua API công khai, gồm khoá `Mutex` không
/// tranh chấp). Không phải test hồi quy: `#[ignore]`, chạy tay:
/// `cargo test -p macon-engine --release --lib memory::tests::hot_path_cost -- --ignored --nocapture`.
#[test]
#[ignore = "bench thủ công, in số đo"]
fn hot_path_cost() {
    use std::hint::black_box;
    use std::time::Instant;
    const N: u64 = 2_000_000;
    let mut ledger = MemoryLedger::new();
    let handles: Vec<CacheHandle> = (0..16)
        .map(|i| {
            ledger
                .register_cache(desc("bench").with_instance(i))
                .unwrap()
        })
        .collect();
    let cache = &handles[7];
    let capacity_before = ledger.state().slots.capacity();
    let t = Instant::now();
    for i in 0..N {
        let granted = ledger.try_reserve(cache, black_box(64 + (i & 7)));
        if granted.is_granted() {
            ledger.release(cache, 64 + (i & 7));
        }
    }
    let pair = t.elapsed().as_nanos() as f64 / N as f64;
    let t = Instant::now();
    for i in 0..N {
        ledger.report_cache(cache, black_box(i & 0xffff), 3);
    }
    let report = t.elapsed().as_nanos() as f64 / N as f64;
    let t = Instant::now();
    let mut sum = 0;
    for _ in 0..N {
        sum += ledger.cache_quota(black_box(cache));
    }
    black_box(sum);
    let quota = t.elapsed().as_nanos() as f64 / N as f64;
    assert_eq!(
        ledger.state().slots.capacity(),
        capacity_before,
        "không cấp phát"
    );
    println!("| thao tác | ns/lần (16 cache sống) |");
    println!("|---|---:|");
    println!("| try_reserve + release | {pair:.1} |");
    println!("| report_cache | {report:.1} |");
    println!("| cache_quota | {quota:.1} |");
    for h in handles {
        ledger.unregister_cache(h).unwrap();
    }
}
