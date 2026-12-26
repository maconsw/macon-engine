//! Test CPU của `choose_samples` (WP-MSAA b4, `changes/WP-MSAA.md` 3.5, I-11): mô hình tham chiếu cộng bằng `u128`, vét
//! cạn trần quanh mọi ngưỡng trên mọi tổ hợp ô rảnh, ô bị pin, `R`, cỡ trùng, `reserved_gpu`, `pending_instance`; tràn
//! số ở từng số hạng; thời gian chờ sau khi cấp attachment lỗi.

use std::collections::BTreeSet;

use super::{AttachmentRetry, SampleChoice, choose_samples, distinct};
use crate::gpu::retained::policy::RETRY_AFTER_FRAMES;
use crate::gpu::targets::book::*;
use crate::resource::ledger::EngineCache;
use crate::resource::{Accounting, ResourceBudget};
use crate::time::Instant;

type Book = PoolBook<EngineCache>;

const FMT: TargetFormat = TargetFormat::Output { bytes_per_pixel: 8 };
/// Hai cỡ attachment, ba ô 1 mẫu (viewport) và `R`; byte khác nhau từng đôi và mọi tổng con của chúng khác nhau.
const A: TargetDesc = TargetDesc::msaa((4, 4), FMT);
const B: TargetDesc = TargetDesc::msaa((8, 5), FMT);
const V: TargetDesc = TargetDesc::viewport((7, 3), FMT);
const W: TargetDesc = TargetDesc::viewport((11, 1), FMT);
const SCENE: TargetDesc = TargetDesc::scene((13, 1), FMT);

fn acct(max_gpu: u64, max_cpu: u64) -> Accounting {
    Accounting {
        budget: ResourceBudget::new(max_gpu, max_cpu),
        ..Accounting::default()
    }
}

/// Sổ giữa một khung: `idle` là các ô rảnh, `lent` là các ô đã cấp trong khung (bị pin), và `R` nếu `scene`.
fn book(idle: &[TargetDesc], lent: &[TargetDesc], scene: bool) -> (Book, FramePins) {
    let mut book = Book::new(IdlePolicy::ADR);
    let now = Instant::now();
    let kind = |desc: &TargetDesc| match desc.samples {
        1 => TargetKind::Viewport,
        _ => TargetKind::MsaaAttachment,
    };
    if scene {
        let got = book.ensure_persistent(TargetOwner::Scene, SCENE, &FramePins::EMPTY);
        assert!(matches!(got, Ok(Ensured::Ready(_))), "{got:?}");
    }
    // Khung đầu cấp cả ô sẽ rảnh lẫn ô sẽ được cấp lại; khung hai chỉ xin lại phần `lent`.
    book.begin_frame();
    let mut pins = FramePins::default();
    for desc in idle.iter().chain(lent) {
        assert!(book.acquire(*desc, kind(desc), &mut pins).is_ok());
    }
    book.end_frame(|| now, pins);
    book.begin_frame();
    let mut pins = FramePins::default();
    for desc in lent {
        let got = book.acquire(*desc, kind(desc), &mut pins);
        assert!(got.is_ok_and(|acquired| !acquired.created), "{got:?}");
    }
    (book, pins)
}

/// Danh sách mà bộ vẽ đưa vào `choose_samples` khi các pass của khung cần `wanted`: mỗi cỡ một mô tả (`distinct`).
fn one_per_size(wanted: &[TargetDesc]) -> Vec<TargetDesc> {
    distinct(wanted.iter().map(|desc| desc.size).collect())
        .into_iter()
        .map(|size| TargetDesc::msaa(size, FMT))
        .collect()
}

fn sum(descs: &BTreeSet<(u32, u32)>) -> u128 {
    let bytes = |&(w, h): &(u32, u32)| u128::from(w) * u128::from(h) * 8 * 4;
    descs.iter().map(bytes).sum()
}

/// Một ca của mô hình: số hạng cố định và danh sách attachment mà khung xin.
struct Case<'a> {
    book: &'a Book,
    pins: &'a FramePins,
    idle: &'a [TargetDesc],
    scene: bool,
    reserved: u64,
    pending: u64,
    outside: u64,
    live: u64,
    wanted: &'a [TargetDesc],
}

impl Case<'_> {
    fn acct(&self, max_gpu: u64, max_cpu: u64) -> Accounting {
        let mut a = acct(max_gpu, max_cpu);
        a.reserved_gpu = self.reserved;
        a.pending_instance = self.pending;
        a
    }

    /// Ba ngưỡng N1, N2, N3: trần nhỏ nhất để nhánh đó vừa, viết thẳng từ 3.5.
    fn thresholds(&self) -> [u128; 3] {
        let fixed = u128::from(self.reserved)
            + u128::from(self.pending)
            + u128::from(self.outside)
            + u128::from(self.live);
        let transient = u128::from(self.book.bytes_transient());
        let idle: u128 = self.idle.iter().map(|d| u128::from(d.bytes())).sum();
        let scene = if self.scene {
            u128::from(SCENE.bytes())
        } else {
            0
        };
        let all: BTreeSet<_> = self.wanted.iter().map(|d| d.size).collect();
        let missing: BTreeSet<_> = all
            .iter()
            .filter(|&&size| !self.idle.iter().any(|d| d.samples == 4 && d.size == size))
            .copied()
            .collect();
        [
            fixed + transient + scene + sum(&missing),
            fixed + transient - idle + scene + sum(&all),
            fixed + transient - idle + sum(&all),
        ]
    }

    fn choose(&self, max_gpu: u64, max_cpu: u64) -> SampleChoice {
        let a = self.acct(max_gpu, max_cpu);
        let wanted = one_per_size(self.wanted);
        choose_samples(
            &a,
            self.book,
            self.pins,
            self.outside,
            self.live,
            &wanted,
            false,
        )
    }
}

/// Mô hình đầy đủ: mọi tập ô rảnh của {A, B, V, A + A} × ô bị pin {không, W, A} × `R` × attachment xin (gồm cỡ trùng) ×
/// `reserved_gpu` × `pending_instance` × phần giữ ngoài pool × `live`; mỗi tổ hợp thử trần −1/0/+1 quanh cả ba ngưỡng,
/// và trần CPU −1/0 quanh instance. Nhánh chọn là nhánh đầu tiên vừa; N4 không thả `R` hay ô rảnh khác.
#[test]
fn choose_samples_matches_the_model_around_every_threshold() {
    let idle_sets: [&[TargetDesc]; 8] = [
        &[],
        &[A],
        &[B],
        &[V],
        &[A, B],
        &[A, V],
        &[A, B, V],
        &[A, A, V],
    ];
    let lent_sets: [&[TargetDesc]; 4] = [&[], &[W], &[A], &[W, A]];
    let wanted_sets: [&[TargetDesc]; 6] =
        [&[A], &[A, A], &[A, B], &[B, A, B], &[A, B, A, B, A], &[B]];
    let mut seen = [0_u64; 4];
    let mut cases = 0_u64;
    for idle in idle_sets {
        for lent in lent_sets {
            for scene in [false, true] {
                let (book, pins) = book(idle, lent, scene);
                for wanted in wanted_sets {
                    for (reserved, pending) in [(0, 0), (1_000, 0), (0, 640), (1_000, 640)] {
                        for (outside, live) in [(0, 0), (5_000, 128)] {
                            let case = Case {
                                book: &book,
                                pins: &pins,
                                idle,
                                scene,
                                reserved,
                                pending,
                                outside,
                                live,
                                wanted,
                            };
                            check_case(&case, &mut seen, &mut cases);
                        }
                    }
                }
            }
        }
    }
    println!(
        "MEASURED choose_samples cases={cases} n1={} n2={} n3={} n4={}",
        seen[0], seen[1], seen[2], seen[3]
    );
    assert!(
        seen.iter().all(|&n| n > 500),
        "phải phủ cả bốn nhánh: {seen:?}"
    );
}

fn check_case(case: &Case<'_>, seen: &mut [u64; 4], cases: &mut u64) {
    const ORDER: [SampleChoice; 4] = [
        SampleChoice::Keep,
        SampleChoice::ReleaseIdle,
        SampleChoice::ReleaseIdleAndScene,
        SampleChoice::Single,
    ];
    let thresholds = case.thresholds();
    for threshold in thresholds {
        for max in [threshold - 1, threshold, threshold + 1] {
            let expected = thresholds
                .iter()
                .position(|&needed| needed <= max)
                .unwrap_or(3);
            let max = u64::try_from(max).expect("ca nhỏ");
            let what = format!(
                "idle {:?} R {} xin {:?} reserved {} pending {} ngoài {} live {} trần {max} ngưỡng {thresholds:?}",
                case.idle,
                case.scene,
                case.wanted,
                case.reserved,
                case.pending,
                case.outside,
                case.live
            );
            assert_eq!(case.choose(max, u64::MAX), ORDER[expected], "{what}");
            seen[expected] += 1;
            *cases += 1;
            // Chỉ instance tốn CPU: thiếu CPU thì thả gì cũng không giúp, cả khung 1 mẫu.
            let cpu = case.pending + case.live;
            assert_eq!(case.choose(max, cpu), ORDER[expected], "{what}: vừa CPU");
            *cases += 1;
            if cpu > 0 {
                let short = case.choose(max, cpu - 1);
                assert_eq!(short, SampleChoice::Single, "{what}: thiếu CPU");
                *cases += 1;
            }
        }
    }
}

/// I-11: tràn `u64` ở bất kỳ số hạng nào ⇒ 1 mẫu, kể cả khi trần là `u64::MAX` (tổng bão hoà hay quấn vòng đều "vừa").
#[test]
fn choose_samples_overflow_falls_back_to_one_sample() {
    // 2^63 byte mỗi attachment (w·h·8·4), hai cỡ khác nhau: tổng quấn vòng về 0.
    let big = TargetDesc::msaa((1 << 30, 1 << 28), FMT);
    let other = TargetDesc::msaa((1 << 28, 1 << 30), FMT);
    assert_eq!((big.bytes(), other.bytes()), (1 << 63, 1 << 63));
    let too_large = TargetDesc::msaa((u32::MAX, u32::MAX), FMT);
    assert_eq!(too_large.checked_bytes(), None);
    let (empty, pins) = book(&[], &[], false);
    let a = acct(u64::MAX, u64::MAX);
    let choose = |a: &Accounting, outside, live, wanted: &[TargetDesc]| {
        choose_samples(
            a,
            &empty,
            &pins,
            outside,
            live,
            &one_per_size(wanted),
            false,
        )
    };
    let half = (1 << 63) - 1;
    // Đối chứng: không tràn thì vừa trần `u64::MAX`.
    assert_eq!(choose(&a, 0, 0, &[big]), SampleChoice::Keep);
    assert_eq!(choose(&a, half, 0, &[big]), SampleChoice::Keep);
    assert_eq!(
        choose(&a, 0, 0, &[big, big]),
        SampleChoice::Keep,
        "cỡ trùng"
    );
    let single = SampleChoice::Single;
    assert_eq!(choose(&a, 0, 0, &[too_large]), single, "một attachment");
    assert_eq!(choose(&a, 0, 0, &[big, other]), single, "tổng attachment");
    assert_eq!(choose(&a, half + 1, 0, &[big]), single, "phần giữ");
    assert_eq!(choose(&a, u64::MAX, 0, &[A]), single, "phần giữ bão hoà");
    assert_eq!(choose(&a, half, 1, &[big]), single, "live");
    let mut reserved = acct(u64::MAX, u64::MAX);
    reserved.reserved_gpu = half + 1;
    assert_eq!(choose(&reserved, 0, 0, &[big]), single, "reserved_gpu");
    let mut pending = acct(u64::MAX, u64::MAX);
    pending.pending_instance = half + 1;
    assert_eq!(choose(&pending, 0, 0, &[big]), single, "pending_instance");
    let mut cpu = acct(u64::MAX, u64::MAX);
    cpu.reserved_cpu = u64::MAX;
    assert_eq!(choose(&cpu, 0, 1, &[A]), single, "reserved_cpu");
    // Tổng ô tạm của chính sổ tràn: `bytes_transient` bão hoà, nên phép trừ ô rảnh sẽ sai nếu không kiểm.
    let (full, pins) = book(&[big, other], &[], false);
    let got = choose_samples(&a, &full, &pins, 0, 0, &[A], false);
    assert_eq!(got, single, "tổng ô tạm");
    // `R` tràn cùng phần khác nhưng thả được: vẫn 1 mẫu (tràn ở bất kỳ phép nào, I-11).
    let (scene, pins) = book(&[], &[], true);
    let got = choose_samples(&a, &scene, &pins, half, 0, &[big], false);
    assert_eq!(got, single, "R");
}

/// Khoá đếm số phép so (cả `==` lẫn thứ tự) của phép khử trùng.
#[derive(Debug, Clone, Copy)]
struct Counted(u32);

thread_local! {
    static COMPARISONS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

impl Ord for Counted {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        COMPARISONS.with(|n| n.set(n.get() + 1));
        self.0.cmp(&other.0)
    }
}

impl PartialOrd for Counted {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Counted {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Counted {}

/// Khử trùng cỡ attachment không còn bậc hai theo số viewport (3.5, điều kiện của b5): với `v` cỡ khác nhau hết, số phép so
/// không quá `2·v·(log2 v + 1)`, trong khi so từng đôi cần `v(v − 1)/2`. `v = 16` là lớp chính cộng 15 viewport, số lớn
/// nhất của bộ cảnh đo hiệu năng. Kết quả tăng dần, không trùng.
#[test]
fn distinct_sizes_do_not_cost_a_comparison_per_pair() {
    for v in [2_u32, 16, 64, 1_000, 10_000] {
        for copies in [1, 3] {
            // Thứ tự xáo tất định: nhân với một số lẻ nguyên tố cùng nhau với `v`.
            let items: Vec<Counted> = (0..v * copies).map(|i| Counted(i * 7_919 % v)).collect();
            let n = u64::from(v * copies);
            COMPARISONS.with(|c| c.set(0));
            let got = distinct(items);
            let cost = COMPARISONS.with(std::cell::Cell::get);
            let got: Vec<u32> = got.iter().map(|c| c.0).collect();
            assert_eq!(got, (0..v).collect::<Vec<_>>(), "v {v} × {copies}");
            let bound = 2 * n * u64::from(n.ilog2() + 1);
            println!(
                "MEASURED msaa b5 dedup sizes={v} copies={copies} comparisons={cost} bound={bound} pairs={}",
                n * (n - 1) / 2
            );
            assert!(
                cost <= bound,
                "v {v} × {copies}: {cost} phép so, trần {bound}"
            );
        }
    }
}

/// Số mẫu hiệu lực của khung: 1 khi và chỉ khi nhánh là N4.
#[test]
fn only_the_single_branch_lowers_the_samples() {
    use SampleChoice::{Keep, ReleaseIdle, ReleaseIdleAndScene, Single};
    let got = [Keep, ReleaseIdle, ReleaseIdleAndScene, Single].map(|choice| choice.samples(4));
    assert_eq!(got, [4, 4, 4, 1]);
}

/// Chờ sau khi cấp attachment lỗi: đúng [`RETRY_AFTER_FRAMES`] khung, chỉ khi lần thử lỗi đã TẠO attachment, và hết
/// ngay khi ngân sách đổi.
#[test]
fn a_failed_attachment_blocks_a_fixed_number_of_frames() {
    let key = (100, 200);
    let mut retry = AttachmentRetry::default();
    // Mỗi lần hỏi ở đây là một lần thử riêng.
    let blocks = |retry: &mut AttachmentRetry, budget| {
        retry.begin_attempt();
        retry.blocks(budget)
    };
    assert!(!blocks(&mut retry, key));
    assert!(
        !retry.end_attempt(true, key),
        "không tạo gì: không phải lỗi cấp"
    );
    assert!(!blocks(&mut retry, key));
    retry.created();
    assert!(!retry.end_attempt(false, key), "không lỗi");
    assert!(
        !retry.end_attempt(true, key),
        "lỗi ở lần thử sau, không tạo gì"
    );
    retry.created();
    assert!(retry.end_attempt(true, key));
    for i in 0..RETRY_AFTER_FRAMES {
        assert!(blocks(&mut retry, key), "khung {i}");
    }
    assert!(!blocks(&mut retry, key));
    retry.created();
    assert!(retry.end_attempt(true, key));
    assert!(blocks(&mut retry, key));
    assert!(!blocks(&mut retry, (101, 200)), "ngân sách đổi");
    assert!(!blocks(&mut retry, key), "đã hết chờ");
}

/// Lần thử vẽ hai lượt: lượt sau được đúng câu trả lời của lượt đầu và không bớt thêm, ở mọi vị trí của khung chờ, kể cả
/// khung cuối (còn 1) và khung không chờ.
#[test]
fn every_draw_of_an_attempt_shares_one_waiting_decision() {
    let key = (100, 200);
    for redrawn in 0..=RETRY_AFTER_FRAMES {
        let mut retry = AttachmentRetry::default();
        retry.begin_attempt();
        retry.created();
        assert!(retry.end_attempt(true, key));
        for i in 0..=RETRY_AFTER_FRAMES {
            let waiting = i < RETRY_AFTER_FRAMES;
            retry.begin_attempt();
            for draw in 0..=u32::from(i == redrawn) {
                let what = format!("vẽ lại ở khung {redrawn}, khung {i}, lượt {draw}");
                assert_eq!(retry.blocks(key), waiting, "{what}");
            }
            assert!(!retry.end_attempt(false, key));
        }
    }
}
