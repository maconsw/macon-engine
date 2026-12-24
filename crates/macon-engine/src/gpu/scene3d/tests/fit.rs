//! `SceneCell::hold` và `SceneCell::raise` (ADR 0020 QĐ-6): mô hình cộng bằng `u128` quanh mọi ngưỡng của thang, tràn số, và
//! số byte đã xin so với số byte pool cấp thật.

use super::*;
use crate::gpu::targets::book::{Ensured, IdlePolicy, TargetFormat, TargetOwner};
use crate::memory::CacheLink;

type Book = PoolBook<CacheLink>;

const FMT: TargetFormat = TargetFormat::Output { bytes_per_pixel: 4 };
const CELL: (u32, u32) = (16, 9);
const PIXELS: u128 = 16 * 9;
const RESULT: TargetDesc = TargetDesc::viewport(CELL, FMT);
const COLOR_4: TargetDesc = TargetDesc::msaa(CELL, FMT);
const DEPTH_4: TargetDesc = TargetDesc::depth(CELL, 4);
const DEPTH_1: TargetDesc = TargetDesc::depth(CELL, 1);
/// Texture không ô 3D nào dùng.
const OTHER: TargetDesc = TargetDesc::viewport((7, 3), FMT);
const RETAINED: TargetDesc = TargetDesc::scene((13, 5), FMT);

/// Target mà mỗi bước phải cấp và byte mỗi pixel, chép tay từ bảng QĐ-6. Bước giữ chỗ còn tính 4 byte depth 1 mẫu mỗi pixel
/// mà chưa cấp.
const AT_HOLD: &[(TargetDesc, u128)] = &[(RESULT, 4)];
const AT_RAISE: &[(TargetDesc, u128)] = &[(COLOR_4, 16), (DEPTH_4, 16)];

const ROOMS: [SampleChoice; 3] = [
    SampleChoice::Keep,
    SampleChoice::ReleaseIdle,
    SampleChoice::ReleaseIdleAndScene,
];

fn cell(result: TargetDesc, samples: u32, objects: usize) -> SceneCell {
    SceneCell {
        result,
        samples,
        clear: [0.0; 4],
        objects,
    }
}

fn acct(max_gpu: u64, max_cpu: u64) -> Accounting {
    Accounting {
        budget: ResourceBudget::new(max_gpu, max_cpu),
        ..Accounting::default()
    }
}

/// Sổ giữa một khung: các ô `idle` rảnh, các ô `lent` đã cấp trong khung, và `R` nếu `retained`.
fn book(idle: &[TargetDesc], lent: &[TargetDesc], retained: bool) -> (Book, FramePins) {
    let mut book = Book::new(IdlePolicy::ADR);
    let now = Instant::now();
    if retained {
        let got = book.ensure_persistent(TargetOwner::Scene, RETAINED, &FramePins::EMPTY);
        assert!(matches!(got, Ok(Ensured::Ready(_))), "{got:?}");
    }
    let mut pins = FramePins::default();
    book.begin_frame();
    for desc in idle.iter().chain(lent) {
        assert!(book.acquire(*desc, TargetKind::Viewport, &mut pins).is_ok());
    }
    book.end_frame(|| now, pins);
    let mut pins = FramePins::default();
    book.begin_frame();
    for desc in lent {
        let got = book.acquire(*desc, TargetKind::Viewport, &mut pins);
        assert!(got.is_ok_and(|acquired| !acquired.created), "{got:?}");
    }
    (book, pins)
}

fn total(descs: &[TargetDesc]) -> u128 {
    descs.iter().map(|d| u128::from(d.bytes())).sum()
}

/// Thang của một bước cần cấp `targets`: mỗi nấc là trần GPU nhỏ nhất để nấc đó vừa. Khung đọc `R` (`scene_reads`) không có
/// nấc thả `R`.
fn ladder(
    targets: &[(TargetDesc, u128)],
    idle: &[TargetDesc],
    lent: &[TargetDesc],
    (retained, scene_reads): (bool, bool),
    fixed: u128,
) -> Vec<(u128, SampleChoice)> {
    let scene = if retained { total(&[RETAINED]) } else { 0 };
    let all: u128 = targets.iter().map(|(_, bpp)| bpp * PIXELS).sum();
    let missing: u128 = targets
        .iter()
        .filter(|(desc, _)| !idle.contains(desc))
        .map(|(_, bpp)| bpp * PIXELS)
        .sum();
    let needs = [
        fixed + total(lent) + total(idle) + scene + missing,
        fixed + total(lent) + scene + all,
        fixed + total(lent) + all,
    ];
    needs
        .into_iter()
        .zip(ROOMS)
        .filter(|(_, room)| !scene_reads || *room != SampleChoice::ReleaseIdleAndScene)
        .collect()
}

#[test]
fn both_steps_match_the_model_around_every_threshold() {
    let idle_sets: [&[TargetDesc]; 7] = [
        &[],
        &[RESULT],
        &[OTHER],
        &[DEPTH_1, RESULT],
        &[COLOR_4, DEPTH_4],
        &[RESULT, COLOR_4, DEPTH_4],
        &[RESULT, COLOR_4, DEPTH_4, DEPTH_1, OTHER],
    ];
    // `RESULT` đang được ô khác của khung dùng thì ô này không dùng lại được nó.
    let lent_sets: [&[TargetDesc]; 3] = [&[], &[RESULT], &[OTHER, COLOR_4]];
    let mut seen = std::collections::BTreeMap::<String, u64>::new();
    for idle in idle_sets {
        for lent in lent_sets {
            for (retained, scene_reads) in
                [(false, false), (true, false), (false, true), (true, true)]
            {
                let (book, pins) = book(idle, lent, retained);
                for (raise, objects) in [(false, 0), (false, 3), (true, 3)] {
                    for (reserved, pending, outside, live) in
                        [(0, 0, 0, 0), (1_000, 640, 5_000, 128)]
                    {
                        // Bước giữ chỗ thêm 144 byte mỗi vật và một instance ghép ảnh 64 byte, ở cả GPU lẫn CPU; bước
                        // nâng thì chúng đã nằm trong `live`.
                        let own = if raise { 0 } else { 144 * objects as u64 + 64 };
                        let instances = pending + live + own;
                        let mut fixed = u128::from(reserved + outside + instances);
                        let targets = if raise {
                            AT_RAISE
                        } else {
                            fixed += 4 * PIXELS;
                            AT_HOLD
                        };
                        let ladder = ladder(targets, idle, lent, (retained, scene_reads), fixed);
                        let cell = cell(RESULT, 4, objects);
                        let ask = |max_gpu, max_cpu| {
                            let mut a = acct(max_gpu, max_cpu);
                            a.reserved_gpu = reserved;
                            a.pending_instance = pending;
                            if raise {
                                cell.raise(&a, &book, &pins, outside, live, scene_reads)
                            } else {
                                cell.hold(&a, &book, &pins, outside, live, scene_reads)
                            }
                        };
                        for need in ladder.iter().map(|(need, _)| *need) {
                            for max in [need - 1, need, need + 1] {
                                let expected = ladder.iter().find(|(need, _)| *need <= max);
                                let expected = expected.map(|(_, room)| *room);
                                let max = u64::try_from(max).unwrap();
                                assert_eq!(
                                    ask(max, instances),
                                    expected,
                                    "nâng {raise} rảnh {idle:?} đã cấp {lent:?} R {retained} đọc {scene_reads} trần {max}: {ladder:?}"
                                );
                                // Thiếu CPU: thả texture không giúp.
                                if instances > 0 {
                                    assert_eq!(ask(max, instances - 1), None);
                                }
                                *seen.entry(format!("{raise} {expected:?}")).or_default() += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    println!("MEASURED scene3d room {seen:?}");
    assert_eq!(seen.len(), 8, "ba nấc và từ chối, ở hai bước: {seen:?}");
}

#[test]
fn bytes_that_overflow_are_refused_even_under_the_largest_budget() {
    let (book, pins) = book(&[], &[], false);
    let a = acct(u64::MAX, u64::MAX);
    let ask = |size, objects, outside| {
        let cell = cell(TargetDesc::viewport(size, FMT), 4, objects);
        (
            cell.hold(&a, &book, &pins, outside, 0, false),
            cell.raise(&a, &book, &pins, outside, 0, false),
        )
    };
    let keep = Some(SampleChoice::Keep);
    assert_eq!(ask((1 << 30, 1 << 28), 0, 0), (keep, keep), "32 · 2^58");
    assert_eq!(
        ask((1 << 30, 1 << 29), 0, 0),
        (keep, None),
        "32 · 2^59 tràn, 8 · 2^59 không"
    );
    assert_eq!(ask((u32::MAX, u32::MAX), 0, 0), (None, None), "cỡ");
    assert_eq!(ask(CELL, usize::MAX, 0).0, None, "bản ghi");
    assert_eq!(ask(CELL, 0, u64::MAX), (None, None), "phần giữ");
}

/// Trần đúng bằng nhu cầu thì pool cấp đúng tới trần; bớt một byte thì ô về 1 mẫu, bớt nữa thì không cấp gì.
#[test]
fn the_pool_takes_exactly_the_bytes_that_were_asked_for() {
    let _gpu = crate::gpu::test_gpu();
    let pixels = u64::from(SIZE.0) * u64::from(SIZE.1);
    let instances = 2 * 144 + 64;
    for (max, expected) in [
        (36 * pixels + instances, Some((4, 36 * pixels))),
        (36 * pixels + instances - 1, Some((1, 8 * pixels))),
        (8 * pixels + instances, Some((1, 8 * pixels))),
        (8 * pixels + instances - 1, None),
    ] {
        let Some(mut rig) = Rig::new() else { return };
        let mut pins = FramePins::default();
        rig.pool.begin_frame();
        let mut cell = cell(TargetDesc::viewport(SIZE, rig.pool.output()), 4, 2);
        let a = acct(max, u64::MAX);
        let held = cell.hold(&a, rig.pool.book(), &pins, 0, 0, false);
        let drawn = held.map(|room| {
            assert_eq!(room, SampleChoice::Keep);
            cell.acquire_result(&rig.device, &mut rig.pool, &mut pins)
                .unwrap();
            let raised = cell.raise(&a, rig.pool.book(), &pins, 0, instances, false);
            assert!(matches!(raised, None | Some(SampleChoice::Keep)));
            if raised.is_none() {
                cell.samples = 1;
            }
            cell.acquire_slots(&rig.device, &mut rig.pool, &mut pins)
                .unwrap();
            (cell.samples, rig.pool.bytes())
        });
        assert_eq!(drawn, expected, "trần {max}");
        rig.pool.end_frame(Instant::now, pins);
    }
}
