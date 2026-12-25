//! Test pass hiệu ứng (WP-BLUR bl4): danh sách pass của bảng P-B viết tay cho từng loại bước và chuỗi, và khớp với byte,
//! số pass của kế hoạch H-B (`effect_plan`) trên chuỗi ngẫu nhiên; mọi kế hoạch qua `FramePlan::validate`.

use super::super::effect_plan::{EffectLimits, EffectOutcome, effect_targets, plan_effects};
use super::super::plan::{
    EffectPass, LayerIndex, Load, PassDesc, PassGroup, PassWork, PlanEnv, Store,
};
use super::super::targets::book::{
    FramePins, IdlePolicy, PoolBook, Quota, TargetDesc, TargetFormat, TargetKind, TargetUsage,
};
use super::*;
use crate::damage::PixelBox;
use crate::geometry::Color;
use crate::gpu::clip::PixelRect;
use crate::resource::ledger::EngineCache;

const FMT: TargetFormat = TargetFormat::Output { bytes_per_pixel: 4 };
const SIZE: (u32, u32) = (64, 32);

struct NoQuota;

impl Quota for NoQuota {
    fn quota(&self) -> u64 {
        u64::MAX
    }

    fn cache(&self) -> &EngineCache {
        unreachable!("test không gắn cache cho sổ pool")
    }

    fn report(&mut self, _: u64, _: u64) {}
}

fn blur(sigma: f32) -> StepPx {
    StepPx::Blur { sigma }
}

fn shadow(sigma: f32) -> StepPx {
    StepPx::DropShadow {
        offset: [3.0, 4.0],
        sigma,
        color: Color::BLACK,
    }
}

/// Khung một lớp: pass nội dung vào `C`, pass hiệu ứng, pass gốc đọc ảnh cuối. Trả danh sách pass hiệu ứng dạng
/// `"<loại><bước>/<bậc> <nguồn>[,<bóng>]><đích>"`, tên ảnh cuối, tổng byte target và đỉnh theo khoảng sống.
fn frame(steps: &[StepPx], divisors: &[u32], first_slot: u32) -> (Vec<String>, String, u64, u64) {
    let mut book: PoolBook<NoQuota> = PoolBook::new(IdlePolicy::ADR);
    book.begin_frame();
    let mut pins = FramePins::default();
    let mut plan = FramePlan::new();
    let mut names = Vec::new();
    let mut bytes = 0;
    let mut declare = |plan: &mut FramePlan, name: String, desc: TargetDesc, kind| {
        let slot = book.acquire(desc, kind, &mut pins).expect("cấp ô").slot;
        bytes += desc.bytes();
        let target = TargetRef::Transient(plan.declare(desc, kind, slot).expect("khai target"));
        names.push((target, name));
        target
    };
    let fx = TargetKind::EffectTransient;
    let content = declare(
        &mut plan,
        "C".into(),
        TargetDesc::viewport(SIZE, FMT),
        TargetKind::Layer,
    );
    let descs = effect_targets(steps, divisors, SIZE, FMT);
    let targets = EffectTargets {
        x: descs.x.map(|d| declare(&mut plan, "X".into(), d, fx)),
        z: descs.z.map(|d| declare(&mut plan, "Z".into(), d, fx)),
        low: descs
            .low
            .iter()
            .map(|&(d, [a, b])| {
                let first = declare(&mut plan, format!("L1_{d}"), a, fx);
                (d, [first, declare(&mut plan, format!("L2_{d}"), b, fx)])
            })
            .collect(),
    };
    let draw = |target, reads, group| PassDesc {
        target,
        load: Load::Clear([0.0; 4]),
        store: Store::Store,
        resolve_to: None,
        depth: None,
        region: PixelRect::full(SIZE),
        reads,
        work: PassWork::Draw(LayerIndex(0)),
        group,
    };
    plan.push(draw(content, vec![], PassGroup::Layer));
    let mut slot = first_slot;
    let last = push_effect_passes(
        &mut plan, steps, divisors, SIZE, content, &targets, &mut slot,
    );
    let count = plan.passes().len() as u32 - 1;
    assert_eq!(slot, first_slot + count, "một ô uniform mỗi pass");
    plan.push(draw(TargetRef::Surface, vec![last], PassGroup::Scene));
    let name = |r: TargetRef| {
        names
            .iter()
            .find(|(t, _)| *t == r)
            .map_or_else(|| format!("{r:?}"), |(_, n)| n.clone())
    };
    let mut lines = Vec::new();
    for (i, pass) in plan.passes()[1..=count as usize].iter().enumerate() {
        let PassWork::Effect(EffectPass {
            kind,
            effect,
            divisor,
            uniform_slot,
        }) = pass.work
        else {
            panic!("{pass:?}");
        };
        assert_eq!(uniform_slot, first_slot + i as u32);
        // Các bước của mỗi hàng trong bảng khác nhau từng đôi, nên vị trí là chỉ số bước.
        let step = steps.iter().position(|s| *s == effect).expect("bước");
        assert_eq!(pass.group, PassGroup::Effect);
        assert_eq!(
            (pass.load, pass.store, pass.resolve_to),
            (Load::Clear([0.0; 4]), Store::Store, None)
        );
        let TargetRef::Transient(id) = pass.target else {
            panic!("{pass:?}");
        };
        let size = plan.transients()[usize::from(id.0)].desc.size;
        assert_eq!(pass.region, PixelRect::full(size), "phủ cả đích");
        let reads: Vec<String> = pass.reads.iter().map(|&r| name(r)).collect();
        lines.push(format!(
            "{kind:?}{step}/{divisor} {}>{}",
            reads.join(","),
            name(pass.target)
        ));
    }
    let env = PlanEnv {
        surface: TargetDesc {
            size: SIZE,
            format: FMT,
            samples: 1,
            usage: TargetUsage::ATTACHMENT.union(TargetUsage::COPY_SRC),
        },
        scene_valid: false,
        pool: &book,
        pins: &pins,
    };
    let lifetimes = plan
        .validate(&env)
        .unwrap_or_else(|e| panic!("{steps:?} {divisors:?}: {e:?}"));
    (lines, name(last), bytes, lifetimes.peak_bytes())
}

/// Bước, bậc, danh sách pass mong đợi và tên ảnh cuối.
type PassCase<'a> = (&'a [StepPx], &'a [u32], &'a [&'a str], &'a str);

/// Bảng P-B (3.5), từng hàng, và các chuỗi mà vai `C`/`X` đổi giữa hai bước.
#[test]
fn effect_passes_follow_the_pass_table() {
    let cases: [PassCase; 9] = [
        (&[], &[], &[], "C"),
        (&[blur(4.0)], &[1], &["H0/1 C>X", "V0/1 X>C"], "C"),
        (
            &[blur(12.0)],
            &[2],
            &[
                "Down0/2 C>L1_2",
                "H0/2 L1_2>L2_2",
                "V0/2 L2_2>L1_2",
                "Up0/2 L1_2>C",
            ],
            "C",
        ),
        (&[shadow(0.0)], &[1], &["Merge0/1 C,C>X"], "X"),
        (
            &[shadow(4.0)],
            &[1],
            &["H0/1 C>X", "V0/1 X>Z", "Merge0/1 C,Z>X"],
            "X",
        ),
        (
            &[shadow(30.0)],
            &[4],
            &[
                "Down0/4 C>L1_4",
                "H0/4 L1_4>L2_4",
                "V0/4 L2_4>L1_4",
                "Merge0/4 C,L1_4>X",
            ],
            "X",
        ),
        // Sau bóng, ảnh hiện tại ở `X`: `Blur` dùng `C` làm ảnh kia.
        (
            &[shadow(4.0), blur(4.0)],
            &[1, 1],
            &[
                "H0/1 C>X",
                "V0/1 X>Z",
                "Merge0/1 C,Z>X",
                "H1/1 X>C",
                "V1/1 C>X",
            ],
            "X",
        ),
        // Hai bóng: vai đổi hai lần, về `C`.
        (
            &[shadow(0.0), shadow(0.1)],
            &[1, 1],
            &["Merge0/1 C,C>X", "Merge1/1 X,X>C"],
            "C",
        ),
        // Hai bước cùng bậc dùng chung một cặp `L1`, `L2`.
        (
            &[blur(12.0), shadow(12.0)],
            &[2, 2],
            &[
                "Down0/2 C>L1_2",
                "H0/2 L1_2>L2_2",
                "V0/2 L2_2>L1_2",
                "Up0/2 L1_2>C",
                "Down1/2 C>L1_2",
                "H1/2 L1_2>L2_2",
                "V1/2 L2_2>L1_2",
                "Merge1/2 C,L1_2>X",
            ],
            "X",
        ),
    ];
    for (steps, divisors, passes, last) in cases {
        let (got, end, ..) = frame(steps, divisors, 5);
        assert_eq!(got, passes, "{steps:?}");
        assert_eq!(end, last, "{steps:?}");
    }
}

/// Mọi kế hoạch mà thang H-B trả cho chuỗi 1–4 bước: danh sách pass hợp lệ (`validate`), số pass và tổng byte target
/// đúng bằng số mà ngân sách đã kiểm; đỉnh theo khoảng sống không vượt số đó.
#[test]
fn effect_passes_match_the_checked_budget() {
    let pool = [
        blur(1.0),
        blur(12.0),
        blur(30.0),
        blur(200.0),
        shadow(0.0),
        shadow(1.0),
        shadow(12.0),
        shadow(64.0),
    ];
    let limits = EffectLimits {
        max_dimension: 8192,
        uniform_stride: 768,
        format: FMT,
    };
    let target = PixelBox::new(0, 0, i64::from(SIZE.0), i64::from(SIZE.1)).expect("T");
    let mut plans = 0;
    // Mọi chuỗi dài tới 3, và chuỗi dài 4 lấy thưa.
    for code in 0..8usize.pow(4) + 8usize.pow(3) + 8usize.pow(2) + 8 {
        let (len, mut rest) = match code {
            0..8 => (1, code),
            8..72 => (2, code - 8),
            72..584 => (3, code - 72),
            _ if code % 7 == 0 => (4, code - 584),
            _ => continue,
        };
        let steps: Vec<StepPx> = (0..len)
            .map(|_| {
                let step = pool[rest % 8];
                rest /= 8;
                step
            })
            .collect();
        for available in [u64::MAX, 30_000, 20_000, 12_000] {
            let outcome = plan_effects(target, &steps, limits, |d| d.gpu <= available);
            let EffectOutcome::Plan(plan) = outcome else {
                panic!("C một mình là 8.192 B: {outcome:?}");
            };
            let run = &steps[..plan.divisors.len()];
            let (passes, _, bytes, peak) = frame(run, &plan.divisors, 0);
            assert_eq!(passes.len() as u32, plan.passes, "{run:?}");
            assert_eq!(bytes, plan.demand.gpu, "{run:?} {:?}", plan.divisors);
            assert!(peak <= bytes);
            plans += 1;
        }
    }
    assert!(plans > 4_000, "{plans}");
}
