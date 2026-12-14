//! T-table (ADR 0015 mục 7) và V1 (ADR 0013 mục 7): test bảng tay cầm, chuyển từ
//! `graphics/image.rs` (bảng `ImageTable` cũ), cộng `content_revision`.

use super::*;

fn table<T>() -> ResourceTable<T> {
    ResourceTable::new(next_renderer_id())
}

#[test]
fn handle_roundtrip_and_double_release() {
    let mut table = table();
    let handle = table.insert("a").expect("insert");
    assert_eq!(table.get(handle), Ok(&"a"));
    assert_eq!(table.remove(handle).map(|r| r.value), Ok("a"));
    assert!(matches!(table.get(handle), Err(Error::InvalidHandle(_))));
    assert!(matches!(table.remove(handle), Err(Error::InvalidHandle(_))));
    assert_eq!(table.len(), 0);
    assert!(table.is_empty());
}

#[test]
fn get_mut_changes_the_value_in_place() {
    let mut table = table();
    let handle = table.insert(1).expect("insert");
    *table.get_mut(handle).expect("live") += 41;
    assert_eq!(table.get(handle), Ok(&42));
}

#[test]
fn reused_slot_does_not_resurrect_the_old_handle() {
    let mut table = table();
    let old = table.insert(1).expect("insert");
    table.remove(old).expect("remove");
    let new = table.insert(2).expect("insert");
    assert_eq!(new.index, old.index, "the freed slot is reused");
    assert_ne!(old, new);
    assert!(matches!(table.get(old), Err(Error::InvalidHandle(_))));
    assert!(matches!(table.get_mut(old), Err(Error::InvalidHandle(_))));
    assert_eq!(table.get(new), Ok(&2));
}

#[test]
fn handle_from_another_table_is_rejected() {
    let mut a = table();
    let mut b = table::<u8>();
    let handle = a.insert(1).expect("insert");
    // Cùng chỉ số và generation ở bảng b vẫn bị từ chối vì khác bộ vẽ.
    b.insert(9).expect("insert");
    assert_ne!(a.context(), b.context());
    assert!(matches!(b.get(handle), Err(Error::InvalidHandle(_))));
    assert!(matches!(b.remove(handle), Err(Error::InvalidHandle(_))));
    assert!(matches!(
        b.bump_revision(handle),
        Err(Error::InvalidHandle(_))
    ));
    assert_eq!(b.len(), 1);
}

#[test]
fn forged_index_is_rejected_not_panicking() {
    let mut table = ResourceTable::<u8>::new(7);
    table.insert(1).expect("insert");
    for forged in [
        RawHandle {
            context: 7,
            index: u32::MAX,
            generation: 0,
        },
        RawHandle {
            context: 7,
            index: 0,
            generation: 5,
        },
        RawHandle {
            context: 7,
            index: 1,
            generation: 0,
        },
    ] {
        assert!(matches!(table.get(forged), Err(Error::InvalidHandle(_))));
        assert!(matches!(table.remove(forged), Err(Error::InvalidHandle(_))));
        assert!(matches!(
            table.revision(forged),
            Err(Error::InvalidHandle(_))
        ));
    }
    assert_eq!(table.len(), 1);
}

#[test]
fn slot_with_exhausted_generation_is_retired() {
    let mut table = ResourceTable::new(1);
    let first = table.insert(1).expect("insert");
    table.slots[0].generation = u32::MAX;
    let last = RawHandle {
        generation: u32::MAX,
        ..first
    };
    assert_eq!(table.remove(last).map(|r| r.value), Ok(1));
    // Ô không quay lại danh sách rảnh: lần cấp kế dùng ô mới, tay cầm cũ vẫn bị từ chối.
    let next = table.insert(2).expect("insert");
    assert_ne!(next.index, last.index);
    assert!(matches!(table.get(last), Err(Error::InvalidHandle(_))));
    assert!(matches!(table.get(first), Err(Error::InvalidHandle(_))));
    assert_eq!(table.slot_count(), 2);
}

#[test]
fn counts_stay_consistent_across_a_thousand_cycles() {
    let mut table = table();
    for round in 0..1_000u64 {
        let handles: Vec<_> = (0..5)
            .map(|i| table.insert(round * 10 + i).expect("insert"))
            .collect();
        assert_eq!(table.len(), 5);
        for handle in handles {
            assert!(table.remove(handle).is_ok());
        }
        assert_eq!(table.len(), 0);
    }
    // Ô được tái dùng: bảng không phình theo số lượt.
    assert!(table.slot_count() <= 5);
    assert_eq!(table.iter().count(), 0);
}

#[test]
fn iter_lists_only_live_entries_with_their_handles() {
    let mut table = table();
    let a = table.insert('a').expect("insert");
    let b = table.insert('b').expect("insert");
    let c = table.insert('c').expect("insert");
    table.remove(b).expect("remove");
    let live: Vec<_> = table.iter().map(|(h, v)| (h, *v)).collect();
    assert_eq!(live, vec![(a, 'a'), (c, 'c')]);
}

#[test]
fn revision_is_monotonic_and_distinct_per_change() {
    let mut table = table();
    let a = table.insert(()).expect("insert");
    let b = table.insert(()).expect("insert");
    let ra = table.revision(a).expect("live");
    let rb = table.revision(b).expect("live");
    assert!(rb > ra);
    let ra2 = table.bump_revision(a).expect("live");
    assert!(ra2 > rb, "bump takes a fresh value from the shared counter");
    assert_eq!(table.revision(a), Ok(ra2));
    assert_eq!(
        table.revision(b),
        Ok(rb),
        "other entries keep their revision"
    );
    let removed = table.remove(a).expect("remove");
    assert!(removed.revision > ra2, "destroy is a content change");
    assert_eq!(table.last_revision(), removed.revision);
    // Ô của a được tái dùng: mục mới có revision mới, lớn hơn mọi giá trị cũ.
    let c = table.insert(()).expect("insert");
    assert_eq!(c.index, a.index);
    assert!(table.revision(c).expect("live") > removed.revision);
}

#[test]
fn failed_operations_do_not_change_the_revision_counter() {
    let mut table = table();
    let a = table.insert(()).expect("insert");
    table.remove(a).expect("remove");
    let before = table.last_revision();
    assert!(table.bump_revision(a).is_err());
    assert!(table.remove(a).is_err());
    assert!(table.revision(a).is_err());
    let foreign = RawHandle {
        context: table.context() + 1,
        ..a
    };
    assert!(table.bump_revision(foreign).is_err());
    assert_eq!(table.last_revision(), before);
}

/// Codex wp-t1-r2 #2: cạn revision là trạng thái bão hoà. Chỉ `reserve_revision` (hỏi trước khi
/// tạo nội dung mới) báo lỗi; đổi nội dung và thu hồi vẫn thành công với `SATURATED_REVISION`.
#[test]
fn exhausted_revision_counter_saturates_and_never_blocks_removal() {
    let mut table = table();
    let a = table.insert(1).expect("insert");
    let b = table.insert(2).expect("insert");
    // Sát cạn: còn đúng một revision phân biệt, và nó là giá trị bão hoà.
    table.set_last_revision(SATURATED_REVISION - 1);
    assert_eq!(table.reserve_revision(), Ok(()));
    assert_eq!(table.bump_revision(a), Ok(SATURATED_REVISION));
    // Tại cạn: không còn revision phân biệt; hỏi trước báo lỗi và không đổi gì.
    assert!(matches!(table.reserve_revision(), Err(Error::Budget(_))));
    assert_eq!(table.last_revision(), SATURATED_REVISION);
    // Đổi nội dung, thu hồi và nhận mục vẫn thành công, revision giữ ở mức bão hoà.
    assert_eq!(table.bump_revision(b), Ok(SATURATED_REVISION));
    let removed = table.remove(a).expect("removal is never blocked");
    assert_eq!((removed.value, removed.revision), (1, SATURATED_REVISION));
    assert!(matches!(table.remove(a), Err(Error::InvalidHandle(_))));
    let c = table.insert(3).expect("insert");
    assert_eq!(table.revision(c), Ok(SATURATED_REVISION));
    assert_eq!(table.remove(b).map(|r| r.revision), Ok(SATURATED_REVISION));
    assert_eq!(
        (table.len(), table.last_revision()),
        (1, SATURATED_REVISION)
    );
}

/// Codex wp-t1-r3 #1: dành ô trước. Bảng đầy chỉ lộ ở `reserve_slot`; điền ô đã dành không thể lỗi
/// kể cả khi bảng đầy lúc đó; huỷ chỗ dành trả bảng về như cũ (số ô không tăng).
#[test]
fn reserved_slots_fill_without_error_and_cancel_without_growth() {
    let mut table = table();
    let a = table.insert('a').expect("insert");
    table.set_max_occupied(2);
    let slot = table.reserve_slot().expect("one slot left");
    assert!(
        matches!(table.reserve_slot(), Err(Error::Budget(_))),
        "full: one live, one reserved"
    );
    assert!(matches!(table.insert('x'), Err(Error::Budget(_))));
    assert_eq!((table.len(), table.slot_count()), (1, 2));
    // Bảng đầy nhưng ô đã dành: điền được, không lỗi.
    let b = table.insert_reserved(slot, 'b');
    assert_eq!(table.get(b), Ok(&'b'));
    let revision = table.last_revision();
    // Huỷ chỗ dành của ô mới: bảng không phình; huỷ chỗ dành của ô rảnh: ô trở lại rảnh.
    table.set_max_occupied(usize::MAX);
    let fresh = table.reserve_slot().expect("slot");
    assert_eq!(table.slot_count(), 3);
    table.cancel_reservation(fresh);
    assert_eq!(table.slot_count(), 2);
    table.remove(a).expect("remove");
    let reused = table.reserve_slot().expect("free slot");
    table.cancel_reservation(reused);
    let c = table.insert('c').expect("insert");
    assert_eq!(c.index, a.index, "the cancelled free slot is free again");
    assert_ne!(c, a);
    assert_eq!(table.slot_count(), 2);
    assert!(table.last_revision() > revision);
}

/// Ô đã dành dùng làm định danh cho mục không bao giờ sống: tay cầm duy nhất, không bao giờ tra được,
/// ô được thu hồi ngay; bộ đếm revision không đổi.
#[test]
fn retired_reservation_yields_a_unique_dead_handle() {
    let mut table = table::<u8>();
    let slot = table.reserve_slot().expect("slot");
    let revision = table.last_revision();
    let dead = table.retire_reserved(slot);
    assert!(matches!(table.get(dead), Err(Error::InvalidHandle(_))));
    assert_eq!(table.last_revision(), revision);
    let live = table.insert(7).expect("insert");
    assert_eq!(live.index, dead.index, "the slot is reused");
    assert_ne!(live, dead, "with a new generation");
    assert!(matches!(table.remove(dead), Err(Error::InvalidHandle(_))));
    assert_eq!(table.get(live), Ok(&7));
}

/// Số đo cho `changes/WP-T1.md` (không phải cổng CI): p50/p95 thời gian của 100.000 lần tra cứu
/// ngẫu nhiên, với bảng 1.000 và 100.000 mục sống (tra cứu O(1): hai cỡ phải cho cùng bậc ns/lần).
/// Chạy: `cargo test --release -p macon-engine --lib lookup_timing -- --ignored --nocapture`.
#[test]
#[ignore = "đo thời gian, chạy tay"]
fn lookup_timing() {
    use crate::time::{Clock, SystemClock};
    use std::hint::black_box;

    const LOOKUPS: usize = 100_000;
    const RUNS: usize = 101;
    for live in [1_000usize, 100_000] {
        let mut table = table();
        let handles: Vec<_> = (0..live)
            .map(|i| table.insert(i as u64).expect("insert"))
            .collect();
        // Thứ tự truy cập giả ngẫu nhiên cố định (xorshift64), để không đo riêng truy cập tuần tự.
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let order: Vec<usize> = (0..LOOKUPS)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                (state % live as u64) as usize
            })
            .collect();
        let mut runs = Vec::with_capacity(RUNS);
        for _ in 0..RUNS {
            let start = SystemClock.now();
            let mut sum = 0u64;
            for &i in &order {
                sum = sum.wrapping_add(*table.get(black_box(handles[i])).expect("live"));
            }
            black_box(sum);
            runs.push(SystemClock.now() - start);
        }
        runs.sort();
        let p50 = runs[RUNS / 2];
        let p95 = runs[RUNS * 95 / 100];
        println!(
            "lookup_timing live={live} lookups={LOOKUPS} runs={RUNS}: p50 {:.3} ms ({:.2} ns/lookup), p95 {:.3} ms",
            p50.as_secs_f64() * 1e3,
            p50.as_secs_f64() * 1e9 / LOOKUPS as f64,
            p95.as_secs_f64() * 1e3,
        );
    }
}

/// Codex wp-t1-r4 #3: chỗ dành của bảng A đưa cho bảng B cùng kiểu phần tử. Mỗi hàm tiêu thụ chỗ dành
/// (`insert_reserved`, `cancel_reservation`, `retire_reserved`) phải từ chối (panic có tài liệu) **trước**
/// khi đổi gì ở B: mục sống, ô, chỗ dành, danh sách rảnh và revision của B giữ nguyên, chỗ dành của
/// chính B vẫn điền được.
#[test]
fn a_reservation_from_another_table_is_refused_without_touching_this_table() {
    type Consume = fn(&mut ResourceTable<u32>, SlotReservation<u32>);
    let consumers: [(&str, Consume); 3] = [
        ("insert_reserved", |t, s| {
            let _ = t.insert_reserved(s, 7);
        }),
        ("cancel_reservation", |t, s| t.cancel_reservation(s)),
        ("retire_reserved", |t, s| {
            let _ = t.retire_reserved(s);
        }),
    ];
    for (name, consume) in consumers {
        let mut a = table::<u32>();
        let mut b = table::<u32>();
        let live = b.insert(1).expect("insert");
        let own = b.reserve_slot().expect("reserve");
        // Ô 0 của A trùng chỉ số với mục sống của B.
        let foreign = a.reserve_slot().expect("reserve");
        let observe = |b: &ResourceTable<u32>| {
            (
                b.len(),
                b.slot_count(),
                b.reserved,
                b.free.clone(),
                b.last_revision(),
                b.get(live).copied(),
            )
        };
        let before = observe(&b);
        let target = &mut b;
        let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            consume(target, foreign)
        }));
        assert!(refused.is_err(), "{name}: a foreign reservation is refused");
        assert_eq!(observe(&b), before, "{name}: this table is untouched");
        let filled = b.insert_reserved(own, 2);
        assert_eq!((b.get(filled), b.get(live)), (Ok(&2), Ok(&1)), "{name}");
    }
}
