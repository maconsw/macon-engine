//! Lớp chính bị cắt thành nhiều đoạn (WP-BACKDROP 3.4, bb1): kế hoạch, chép hộp con (K8), attachment tiếp nối (K13), và K16.

use super::*;

const SCENE: TargetRef = TargetRef::Persistent(TargetOwner::Scene);
/// Hộp chép của hai chỗ cắt.
const BOXES: [PixelRect; 2] = [PixelRect::new(3, 5, 11, 9), PixelRect::new(40, 0, 45, 3)];

/// Kế hoạch F cắt trước lượt vẽ 2 và 7; `attachment`: qua attachment có mô tả đó.
fn two_cuts(fx: &mut Fx, attachment: Option<TargetDesc>) -> FramePlan {
    let mut plan = FramePlan::new();
    let mut declare = |plan: &mut FramePlan, desc, kind| {
        let slot = fx.lend(desc);
        plan.declare(desc, kind, slot).expect("khai target tạm")
    };
    let attachment = attachment.map(|d| declare(&mut plan, d, TargetKind::MsaaAttachment));
    let mut cuts = Vec::new();
    for (at, rect) in [2, 7].into_iter().zip(BOXES) {
        let (_, _, w, h) = rect.scissor();
        let desc = TargetDesc::backdrop_copy((w, h), FMT);
        let copy = declare(&mut plan, desc, TargetKind::EffectTransient);
        cuts.push(RootCut { at, rect, copy });
    }
    plan.root_cut(LayerIndex(0), BG, Vec::new(), SURFACE, attachment, &cuts);
    plan
}

/// Hai chỗ cắt: ba đoạn nối nhau trên `R`, mỗi bản chép nằm giữa hai đoạn và được đoạn ngay sau đọc, rồi `R` lên đích.
#[test]
fn plan_split_segments_valid() {
    let mut fx = Fx::new().with_scene(false);
    let plan = two_cuts(&mut fx, None);
    let segment = |first, end, continues, last| {
        PassWork::Segment(Segment {
            layer: LayerIndex(0),
            first,
            end,
            continues,
            last,
        })
    };
    let copies = [0, 1].map(|i| TargetRef::Transient(TargetId(i)));
    let copied = |rect| PassWork::Copy {
        src: SCENE,
        rect,
        dst_origin: (0, 0),
    };
    let got: Vec<_> = plan
        .passes()
        .iter()
        .map(|p| (p.work, p.target, p.load, p.reads.clone()))
        .collect();
    let (clear, load) = (Load::Clear(BG), Load::Load);
    let end = u32::MAX;
    assert_eq!(
        got,
        [
            (segment(0, 2, false, false), SCENE, clear, vec![]),
            (copied(BOXES[0]), copies[0], load, vec![]),
            (segment(2, 7, true, false), SCENE, load, vec![copies[0]]),
            (copied(BOXES[1]), copies[1], load, vec![]),
            (segment(7, end, true, true), SCENE, load, vec![copies[1]]),
            (
                copied(PixelRect::full(SURFACE)),
                TargetRef::Surface,
                load,
                vec![]
            ),
        ]
    );
    let lifetimes = fx.check(&plan).expect("hợp lệ");
    assert_eq!(lifetimes.spans, [(1, 2), (3, 4)]);
    assert_eq!(lifetimes.peak_bytes, 8 * 4 * 4);
    assert_eq!(plan.root_samples(), 1);
}

/// Không chỗ cắt nào: đúng kế hoạch F cũ, từng trường (I-K1).
#[test]
fn plan_without_cuts_matches_the_old_plan() {
    let mut old = FramePlan::new();
    old.root(PlanPath::Full, LayerIndex(3), BG, vec![], SURFACE, None);
    let mut new = FramePlan::new();
    new.root_cut(LayerIndex(3), BG, vec![], SURFACE, None, &[]);
    assert_eq!(new, old);
}

/// K8 kiểm hai hộp riêng: hộp nguồn trong nguồn, hộp cùng cỡ ở `dst_origin` trong đích. Chép không phủ cả đích thì đích chưa
/// có nội dung (K2).
#[test]
fn plan_copy_dst_origin_k8() {
    let source = PixelRect::new(50, 20, 60, 28);
    let mismatch = Some(PlanErrorKind::CopyMismatch);
    let unwritten = Some(PlanErrorKind::ReadBeforeWrite);
    for (size, origin, want) in [
        ((10, 8), (0, 0), None),
        ((10, 8), (1, 0), mismatch),
        ((10, 8), (0, 1), mismatch),
        ((9, 8), (0, 0), mismatch),
        ((10, 7), (0, 0), mismatch),
        ((10, 8), (u32::MAX, 0), mismatch),
        ((12, 8), (2, 0), unwritten),
        ((11, 8), (0, 0), unwritten),
    ] {
        let mut fx = Fx::new().with_scene(true);
        let mut plan = FramePlan::new();
        let t = fx.declare(&mut plan, TargetDesc::backdrop_copy(size, FMT));
        let mut pass = copy(SCENE, t, source);
        pass.work = PassWork::Copy {
            src: SCENE,
            rect: source,
            dst_origin: origin,
        };
        plan.push(pass);
        plan.push(draw(TargetRef::Surface, Load::Clear(BG), vec![t]));
        assert_eq!(kind_of(fx.check(&plan)), want, "{size:?} tại {origin:?}");
    }
}

/// K13: attachment nhiều mẫu của lớp bị cắt được lưu rồi nạp lại giữa các đoạn, mỗi đoạn vẫn resolve; pass không phải đoạn,
/// hay attachment `TRANSIENT`, thì không.
#[test]
fn plan_k13_continuation_only_flagged() {
    let msaa = desc(SURFACE, 4, ATT);
    let mut fx = Fx::new().with_scene(false);
    let mut plan = two_cuts(&mut fx, Some(msaa));
    let id = TargetRef::Transient(TargetId(0));
    let draws: Vec<_> = plan
        .passes()
        .iter()
        .filter(|p| matches!(p.work, PassWork::Segment(_)))
        .map(|p| (p.target, p.resolve_to, p.load, p.store))
        .collect();
    assert_eq!(
        draws,
        [
            (id, Some(SCENE), Load::Clear(BG), Store::Store),
            (id, Some(SCENE), Load::Load, Store::Store),
            (id, Some(SCENE), Load::Load, Store::Discard),
        ]
    );
    assert_eq!(kind_of(fx.check(&plan)), None);
    assert_eq!(plan.root_samples(), 4);
    // Cùng thao tác nhưng là pass `Draw` thường.
    plan.passes[0].work = PassWork::Draw(LayerIndex(0));
    assert_eq!(fx.check(&plan), err(PlanErrorKind::MultisampleMisuse, 0));

    let transient = desc(SURFACE, 4, ATT.union(TargetUsage::TRANSIENT));
    let mut fx = Fx::new().with_scene(false);
    let plan = two_cuts(&mut fx, Some(transient));
    assert_eq!(fx.check(&plan), err(PlanErrorKind::MultisampleMisuse, 0));
}

/// K16: mỗi cách nối hỏng một lỗi, ở đúng pass. PK-23 là hàng đầu: đoạn tiếp nối xoá mất phần đã vẽ.
#[test]
fn plan_rejects_broken_segments() {
    type Break = fn(&mut Vec<PassDesc>);
    fn at(passes: &mut [PassDesc], i: usize) -> &mut Segment {
        match &mut passes[i].work {
            PassWork::Segment(s) => s,
            work => panic!("pass {i} là {work:?}"),
        }
    }
    let cases: [(&str, Break, Option<usize>); 9] = [
        ("tiếp nối xoá", |p| p[2].load = Load::Clear(BG), Some(2)),
        ("hở lượt vẽ", |p| at(p, 2).first = 3, Some(2)),
        ("chồng lượt vẽ", |p| at(p, 4).first = 6, Some(4)),
        ("đổi lớp", |p| at(p, 2).layer = LayerIndex(1), Some(2)),
        ("đầu không ở 0", |p| at(p, 0).first = 1, Some(0)),
        ("mở lại", |p| at(p, 2).continues = false, Some(2)),
        ("nối sau đoạn cuối", |p| at(p, 2).last = true, Some(4)),
        ("không có đoạn cuối", |p| at(p, 4).last = false, None),
        (
            "pass khác ghi đích giữa hai đoạn",
            |p| p.insert(2, draw(SCENE, Load::Load, Vec::new())),
            Some(2),
        ),
    ];
    for (what, broken, pass) in cases {
        let mut fx = Fx::new().with_scene(false);
        let mut plan = two_cuts(&mut fx, None);
        assert_eq!(kind_of(fx.check(&plan)), None);
        broken(&mut plan.passes);
        let kind = PlanErrorKind::SegmentMismatch;
        assert_eq!(fx.check(&plan), Err(PlanError { kind, pass }), "{what}");
    }
}
