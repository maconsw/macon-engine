//! Test của kế hoạch khung: từng luật K1–K11 (WP-RT1 3.3), khoảng sống và đỉnh, kế hoạch P/C theo `R`, và
//! bảng trạng thái một lần thử (4.3).

use super::*;
use crate::gpu::targets::book::{Ensured, IdlePolicy, PoolBook, Quota, TargetFormat};
use crate::resource::ledger::EngineCache;

mod cut_tests;

/// Hạn mức không dùng: test kế hoạch không gắn cache cho sổ pool.
struct NoQuota;

impl Quota for NoQuota {
    fn quota(&self) -> u64 {
        0
    }
    fn cache(&self) -> &EngineCache {
        unreachable!("test không gắn cache cho sổ pool")
    }
    fn report(&mut self, _: u64, _: u64) {}
}

/// Định dạng đích của các test kế hoạch: 4 byte mỗi pixel (`Rgba8UnormSrgb`).
const FMT: TargetFormat = TargetFormat::Output { bytes_per_pixel: 4 };
/// Đích 8 byte mỗi pixel (`Rgba16Float`), WP-MSAA 7.1.
const WIDE: TargetFormat = TargetFormat::Output { bytes_per_pixel: 8 };
const SURFACE: (u32, u32) = (64, 32);
const BG: [f64; 4] = [0.0, 0.0, 0.0, 1.0];
const ATT: TargetUsage = TargetUsage::ATTACHMENT;
const SAMPLED: TargetUsage = TargetUsage::SAMPLED;
const COPY_SRC: TargetUsage = TargetUsage::COPY_SRC;
const COPY_DST: TargetUsage = TargetUsage::COPY_DST;

fn desc(size: (u32, u32), samples: u32, usage: TargetUsage) -> TargetDesc {
    TargetDesc {
        size,
        format: FMT,
        samples,
        usage,
    }
}

/// Đích offscreen có `R`: đích render pass, nguồn đọc về, đích chép của `R`.
fn offscreen_surface() -> TargetDesc {
    desc(SURFACE, 1, ATT.union(COPY_SRC).union(COPY_DST))
}

/// Sổ pool đang trong khung, pin của khung, và môi trường kiểm.
struct Fx {
    book: PoolBook<NoQuota>,
    pins: FramePins,
    scene_valid: bool,
    surface: TargetDesc,
}

impl Fx {
    fn new() -> Self {
        let mut book = PoolBook::new(IdlePolicy::ADR);
        book.begin_frame();
        Self {
            book,
            pins: FramePins::default(),
            scene_valid: false,
            surface: offscreen_surface(),
        }
    }

    /// Có `R` (ô bền) với nội dung hợp lệ hay không.
    fn with_scene(mut self, valid: bool) -> Self {
        self.put_scene(TargetDesc::scene(SURFACE, FMT));
        self.scene_valid = valid;
        self
    }

    /// Đặt `R` với `desc`, ngoài pin của khung (trước khi khung pin nó; phép phá dùng để giả lập sổ lệch).
    fn put_scene(&mut self, desc: TargetDesc) {
        let got = self
            .book
            .ensure_persistent(TargetOwner::Scene, desc, &FramePins::EMPTY);
        assert!(matches!(got, Ok(Ensured::Ready(_))), "đặt R: {got:?}");
    }

    fn lend(&mut self, desc: TargetDesc) -> PoolSlot {
        self.book
            .acquire(desc, TargetKind::Viewport, &mut self.pins)
            .expect("cấp ô")
            .slot
    }

    /// Cấp ô và khai target tạm cho `desc`.
    fn declare(&mut self, plan: &mut FramePlan, desc: TargetDesc) -> TargetRef {
        let slot = self.lend(desc);
        TargetRef::Transient(
            plan.declare(desc, TargetKind::Viewport, slot)
                .expect("khai target tạm"),
        )
    }

    fn check(&self, plan: &FramePlan) -> Result<Lifetimes, PlanError> {
        plan.validate(&PlanEnv {
            surface: self.surface,
            scene_valid: self.scene_valid,
            pool: &self.book,
            pins: &self.pins,
        })
    }
}

fn draw(target: TargetRef, load: Load, reads: Vec<TargetRef>) -> PassDesc {
    PassDesc {
        target,
        load,
        store: Store::Store,
        resolve_to: None,
        depth: None,
        region: PixelRect::full(SURFACE),
        reads,
        work: PassWork::Draw(LayerIndex(0)),
        group: PassGroup::Scene,
    }
}

fn copy(src: TargetRef, target: TargetRef, rect: PixelRect) -> PassDesc {
    PassDesc {
        target,
        load: Load::Load,
        store: Store::Store,
        resolve_to: None,
        depth: None,
        region: rect,
        reads: Vec::new(),
        work: PassWork::Copy {
            src,
            rect,
            dst_origin: (0, 0),
        },
        group: PassGroup::Scene,
    }
}

fn err(kind: PlanErrorKind, pass: usize) -> Result<Lifetimes, PlanError> {
    Err(PlanError {
        kind,
        pass: Some(pass),
    })
}

fn kind_of(result: Result<Lifetimes, PlanError>) -> Option<PlanErrorKind> {
    result.err().map(|e| e.kind)
}

const VP: TargetDesc = TargetDesc::viewport((8, 4), FMT);
const VP2: TargetDesc = TargetDesc::viewport((5, 3), FMT);

#[test]
fn direct_frame_without_viewports_is_one_clear_pass_to_the_surface() {
    let fx = Fx::new();
    let mut plan = FramePlan::new();
    plan.root(
        PlanPath::Direct,
        LayerIndex(0),
        BG,
        Vec::new(),
        SURFACE,
        None,
    );
    assert_eq!(plan.passes().len(), 1);
    let pass = &plan.passes()[0];
    assert_eq!(pass.target, TargetRef::Surface);
    assert_eq!(pass.load, Load::Clear(BG));
    assert_eq!(pass.store, Store::Store);
    assert_eq!(pass.work, PassWork::Draw(LayerIndex(0)));
    assert!(pass.reads.is_empty() && pass.reads.capacity() == 0);
    let lifetimes = fx.check(&plan).expect("hợp lệ");
    assert_eq!(lifetimes.peak_bytes(), 0);
}

#[test]
fn viewport_passes_precede_the_root_and_live_until_it() {
    let mut fx = Fx::new();
    let mut plan = FramePlan::new();
    let a = fx.lend(VP);
    let b = fx.lend(VP2);
    let ta = plan
        .viewport(VP, a, LayerIndex(1), BG)
        .expect("khai viewport");
    let tb = plan
        .viewport(VP2, b, LayerIndex(2), BG)
        .expect("khai viewport");
    plan.root(
        PlanPath::Direct,
        LayerIndex(0),
        BG,
        vec![ta, tb],
        SURFACE,
        None,
    );
    let groups: Vec<_> = plan.passes().iter().map(|p| p.group).collect();
    assert_eq!(
        groups,
        [PassGroup::Viewport, PassGroup::Viewport, PassGroup::Scene]
    );
    assert_eq!(plan.transients()[0].kind, TargetKind::Viewport);
    let lifetimes = fx.check(&plan).expect("hợp lệ");
    assert_eq!(lifetimes.span(TargetId(0)), Some((0, 2)));
    assert_eq!(lifetimes.span(TargetId(1)), Some((1, 2)));
    assert_eq!(lifetimes.peak_bytes(), VP.bytes() + VP2.bytes());
}

#[test]
fn peak_counts_only_overlapping_lifetimes() {
    // Chuỗi: T0 sống ở pass 0–1, T1 ở pass 1–2 ⇒ đỉnh là tổng ở pass 1.
    let mut fx = Fx::new();
    let mut plan = FramePlan::new();
    let t0 = fx.declare(&mut plan, VP);
    let t1 = fx.declare(&mut plan, VP2);
    plan.push(draw(t0, Load::Clear(BG), Vec::new()));
    plan.push(draw(t1, Load::Clear(BG), vec![t0]));
    plan.push(draw(TargetRef::Surface, Load::Clear(BG), vec![t1]));
    let lifetimes = fx.check(&plan).expect("hợp lệ");
    assert_eq!(lifetimes.span(TargetId(0)), Some((0, 1)));
    assert_eq!(lifetimes.span(TargetId(1)), Some((1, 2)));
    assert_eq!(lifetimes.peak_bytes(), VP.bytes() + VP2.bytes());
    // Rời nhau: T0 ở pass 0–1, T1 ở pass 2–3 ⇒ đỉnh là cái lớn hơn.
    let mut fx = Fx::new();
    let mut plan = FramePlan::new();
    let t0 = fx.declare(&mut plan, VP);
    let t1 = fx.declare(&mut plan, VP2);
    plan.push(draw(t0, Load::Clear(BG), Vec::new()));
    plan.push(draw(TargetRef::Surface, Load::Clear(BG), vec![t0]));
    plan.push(draw(t1, Load::Clear(BG), Vec::new()));
    plan.push(draw(TargetRef::Surface, Load::Load, vec![t1]));
    let lifetimes = fx.check(&plan).expect("hợp lệ");
    assert_eq!(lifetimes.span(TargetId(1)), Some((2, 3)));
    assert_eq!(lifetimes.peak_bytes(), VP.bytes().max(VP2.bytes()));
}

#[test]
fn validate_rejects_unknown_target() {
    let fx = Fx::new();
    let mut plan = FramePlan::new();
    plan.push(draw(
        TargetRef::Surface,
        Load::Clear(BG),
        vec![TargetRef::Transient(TargetId(3))],
    ));
    assert_eq!(fx.check(&plan), err(PlanErrorKind::UnknownTarget, 0));
    // Cả ở đích resolve.
    let mut plan = FramePlan::new();
    let mut pass = draw(TargetRef::Surface, Load::Clear(BG), Vec::new());
    pass.resolve_to = Some(TargetRef::Transient(TargetId(0)));
    plan.push(pass);
    assert_eq!(fx.check(&plan), err(PlanErrorKind::UnknownTarget, 0));
}

#[test]
fn validate_rejects_read_before_write() {
    // Lớp cha đọc viewport chưa vẽ.
    let mut fx = Fx::new();
    let mut plan = FramePlan::new();
    let t = fx.declare(&mut plan, VP);
    plan.push(draw(TargetRef::Surface, Load::Clear(BG), vec![t]));
    plan.push(draw(t, Load::Clear(BG), Vec::new()));
    assert_eq!(fx.check(&plan), err(PlanErrorKind::ReadBeforeWrite, 0));
    // Viewport vẽ rồi bỏ (`Discard`): không có nội dung để đọc.
    let mut fx = Fx::new();
    let mut plan = FramePlan::new();
    let t = fx.declare(&mut plan, VP);
    let mut pass = draw(t, Load::Clear(BG), Vec::new());
    pass.store = Store::Discard;
    plan.push(pass);
    plan.push(draw(TargetRef::Surface, Load::Clear(BG), vec![t]));
    assert_eq!(fx.check(&plan), err(PlanErrorKind::ReadBeforeWrite, 1));
    // C khi `R` không hợp lệ.
    let fx = Fx::new().with_scene(false);
    let mut plan = FramePlan::new();
    plan.root(
        PlanPath::Cached,
        LayerIndex(0),
        BG,
        Vec::new(),
        SURFACE,
        None,
    );
    assert_eq!(fx.check(&plan), err(PlanErrorKind::ReadBeforeWrite, 0));
}

#[test]
fn validate_rejects_read_write_same() {
    let mut fx = Fx::new();
    let mut plan = FramePlan::new();
    let t = fx.declare(&mut plan, VP);
    plan.push(draw(t, Load::Clear(BG), vec![t]));
    assert_eq!(fx.check(&plan), err(PlanErrorKind::ReadWriteSame, 0));
    // Chép `R` lên chính nó.
    let fx = Fx::new().with_scene(true);
    let scene = TargetRef::Persistent(TargetOwner::Scene);
    let mut plan = FramePlan::new();
    plan.push(copy(scene, scene, PixelRect::full(SURFACE)));
    assert_eq!(fx.check(&plan), err(PlanErrorKind::ReadWriteSame, 0));
    // Đọc đích resolve của chính pass.
    let mut fx = Fx::new();
    let mut plan = FramePlan::new();
    let src = fx.declare(&mut plan, VP);
    let msaa = fx.declare(&mut plan, desc((8, 4), 4, ATT));
    plan.push(draw(src, Load::Clear(BG), Vec::new()));
    let mut pass = draw(msaa, Load::Clear(BG), vec![src]);
    pass.resolve_to = Some(src);
    plan.push(pass);
    assert_eq!(fx.check(&plan), err(PlanErrorKind::ReadWriteSame, 1));
}

#[test]
fn validate_rejects_load_without_content() {
    // `Load` trên target tạm mới.
    let mut fx = Fx::new();
    let mut plan = FramePlan::new();
    let t = fx.declare(&mut plan, VP);
    plan.push(draw(t, Load::Load, Vec::new()));
    assert_eq!(fx.check(&plan), err(PlanErrorKind::LoadWithoutContent, 0));
    // `Load` trên đích ở pass đầu.
    let fx = Fx::new();
    let mut plan = FramePlan::new();
    plan.push(draw(TargetRef::Surface, Load::Load, Vec::new()));
    assert_eq!(fx.check(&plan), err(PlanErrorKind::LoadWithoutContent, 0));
    // `Load` sau `Discard`.
    let mut fx = Fx::new();
    let mut plan = FramePlan::new();
    let t = fx.declare(&mut plan, VP);
    let mut pass = draw(t, Load::Clear(BG), Vec::new());
    pass.store = Store::Discard;
    plan.push(pass);
    plan.push(draw(t, Load::Load, Vec::new()));
    assert_eq!(fx.check(&plan), err(PlanErrorKind::LoadWithoutContent, 1));
    // `Load` sau `Store` thì được.
    let mut fx = Fx::new();
    let mut plan = FramePlan::new();
    let t = fx.declare(&mut plan, VP);
    plan.push(draw(t, Load::Clear(BG), Vec::new()));
    plan.push(draw(t, Load::Load, Vec::new()));
    plan.push(draw(TargetRef::Surface, Load::Clear(BG), vec![t]));
    assert!(fx.check(&plan).is_ok());
}

#[test]
fn validate_rejects_surface_reads() {
    let fx = Fx::new();
    let mut plan = FramePlan::new();
    plan.push(draw(TargetRef::Surface, Load::Clear(BG), Vec::new()));
    plan.push(draw(
        TargetRef::Surface,
        Load::Load,
        vec![TargetRef::Surface],
    ));
    // K5 đứng trước K3 trong một pass.
    assert_eq!(fx.check(&plan), err(PlanErrorKind::SurfaceRead, 1));
    let fx = Fx::new().with_scene(true);
    let mut plan = FramePlan::new();
    plan.push(draw(TargetRef::Surface, Load::Clear(BG), Vec::new()));
    plan.push(copy(
        TargetRef::Surface,
        TargetRef::Persistent(TargetOwner::Scene),
        PixelRect::full(SURFACE),
    ));
    assert_eq!(fx.check(&plan), err(PlanErrorKind::SurfaceRead, 1));
}

#[test]
fn validate_checks_resolve_targets() {
    // Đích 1 mẫu: không được resolve.
    let mut fx = Fx::new();
    let mut plan = FramePlan::new();
    let t = fx.declare(&mut plan, VP);
    let mut pass = draw(t, Load::Clear(BG), Vec::new());
    pass.resolve_to = Some(TargetRef::Surface);
    plan.push(pass);
    assert_eq!(fx.check(&plan), err(PlanErrorKind::ResolveMismatch, 0));
    // Đích 4 mẫu, resolve vào target 1 mẫu cùng cỡ: K6 nhận; K7 nhận 4 mẫu (WP-MSAA b1); K13 từ chối vì pass
    // lưu (`Store`) attachment nhiều mẫu thay vì `Discard`.
    let resolve_case = |resolve: TargetDesc| {
        let mut fx = Fx::new();
        let mut plan = FramePlan::new();
        let msaa = fx.declare(&mut plan, desc((8, 4), 4, ATT));
        let r = fx.declare(&mut plan, resolve);
        let mut pass = draw(msaa, Load::Clear(BG), Vec::new());
        pass.resolve_to = Some(r);
        plan.push(pass);
        plan.push(draw(TargetRef::Surface, Load::Clear(BG), vec![r]));
        kind_of(fx.check(&plan))
    };
    assert_eq!(resolve_case(VP), Some(PlanErrorKind::MultisampleMisuse));
    // Khác cỡ, đích resolve nhiều mẫu, đích resolve không phải attachment.
    assert_eq!(
        resolve_case(TargetDesc::viewport((8, 5), FMT)),
        Some(PlanErrorKind::ResolveMismatch)
    );
    assert_eq!(
        resolve_case(desc((8, 4), 4, ATT.union(SAMPLED))),
        Some(PlanErrorKind::ResolveMismatch)
    );
    assert_eq!(
        resolve_case(desc((8, 4), 1, SAMPLED)),
        Some(PlanErrorKind::ResolveMismatch)
    );
    // Resolve trên pass chép.
    let fx = Fx::new().with_scene(true);
    let mut plan = FramePlan::new();
    let mut pass = copy(
        TargetRef::Persistent(TargetOwner::Scene),
        TargetRef::Surface,
        PixelRect::full(SURFACE),
    );
    pass.resolve_to = Some(TargetRef::Surface);
    plan.push(pass);
    assert_eq!(fx.check(&plan), err(PlanErrorKind::ResolveMismatch, 0));
}

/// K6 (WP-MSAA 3.4): đích resolve là target 1 mẫu nên không được có `TRANSIENT` (cùng luật K7 đặt cho đích vẽ 1
/// mẫu). Xuất phát từ kế hoạch hợp lệ resolve vào viewport, chỉ thêm `TRANSIENT` vào mô tả viewport và ô pool của
/// nó: K9 vẫn thấy `SAMPLED`, K10 vẫn thấy viewport được ghi rồi đọc, K7 chỉ xét đích vẽ (attachment 4 mẫu), nên chỉ
/// K6 bắt được. Đỏ trước msaab1-fix1: kế hoạch được nhận.
#[test]
fn validate_rejects_a_transient_resolve_target() {
    let case = |resolve: TargetDesc| {
        let mut fx = Fx::new();
        let mut plan = FramePlan::new();
        let msaa_desc = TargetDesc::msaa((8, 4), FMT);
        let slot = fx.lend(msaa_desc);
        let msaa = TargetRef::Transient(
            plan.declare(msaa_desc, TargetKind::MsaaAttachment, slot)
                .expect("khai attachment"),
        );
        let vp = fx.declare(&mut plan, resolve);
        let mut pass = draw(msaa, Load::Clear(BG), Vec::new());
        pass.store = Store::Discard;
        pass.resolve_to = Some(vp);
        plan.push(pass);
        plan.push(draw(TargetRef::Surface, Load::Clear(BG), vec![vp]));
        fx.check(&plan)
    };
    let checked = case(VP);
    assert!(checked.is_ok(), "hợp lệ: {checked:?}");
    let transient = TargetDesc {
        usage: VP.usage.union(TargetUsage::TRANSIENT),
        ..VP
    };
    assert_eq!(case(transient), err(PlanErrorKind::ResolveMismatch, 0));
}

/// Pass `Clear` + `Discard` + resolve trên đích 4 mẫu (WP-MSAA 3.4): hợp lệ vào viewport, vào đích của khung
/// (đường D), vào `R` (đường F, rồi chép), và hai pass cùng cỡ dùng lần lượt MỘT attachment (3.3). Attachment
/// sống đúng ở pass của nó và có trong đỉnh byte. Đỏ trước b1: K7 đòi 1 mẫu (`AttachmentMismatch`).
#[test]
fn validate_accepts_a_resolved_multisampled_pass() {
    let resolved = |msaa: TargetRef, to: TargetRef, reads: Vec<TargetRef>| {
        let mut pass = draw(msaa, Load::Clear(BG), reads);
        pass.store = Store::Discard;
        pass.resolve_to = Some(to);
        pass
    };
    // Vào viewport, rồi lớp chính lấy mẫu viewport.
    let mut fx = Fx::new();
    let mut plan = FramePlan::new();
    let msaa_desc = desc((8, 4), 4, ATT);
    let msaa = fx.declare(&mut plan, msaa_desc);
    let vp = fx.declare(&mut plan, VP);
    plan.push(resolved(msaa, vp, Vec::new()));
    plan.push(draw(TargetRef::Surface, Load::Clear(BG), vec![vp]));
    // Khẳng định trước khi đọc thời gian sống: kế hoạch bị từ chối là đỏ ở `assert!` (kit WP-MSAA), không ở `expect`.
    let checked = fx.check(&plan);
    assert!(checked.is_ok(), "hợp lệ: {checked:?}");
    let lifetimes = checked.expect("đã khẳng định ở trên");
    assert_eq!(lifetimes.span(TargetId(0)), Some((0, 0)));
    assert_eq!(lifetimes.span(TargetId(1)), Some((0, 1)));
    assert_eq!(lifetimes.peak_bytes(), msaa_desc.bytes() + VP.bytes());
    assert_eq!(msaa_desc.bytes(), 4 * VP.bytes());
    // Đường D: resolve thẳng vào đích của khung, lớp chính lấy mẫu viewport đã vẽ.
    let mut fx = Fx::new();
    let mut plan = FramePlan::new();
    let window = fx.declare(&mut plan, desc(SURFACE, 4, ATT));
    let vp = fx.declare(&mut plan, VP);
    plan.push(draw(vp, Load::Clear(BG), Vec::new()));
    plan.push(resolved(window, TargetRef::Surface, vec![vp]));
    assert!(fx.check(&plan).is_ok(), "{:?}", fx.check(&plan));
    // Đường F: resolve vào `R` (ghi toàn cỡ ⇒ có nội dung), rồi chép `R` lên đích.
    let mut fx = Fx::new().with_scene(false);
    let mut plan = FramePlan::new();
    let window = fx.declare(&mut plan, desc(SURFACE, 4, ATT));
    let scene = TargetRef::Persistent(TargetOwner::Scene);
    plan.push(resolved(window, scene, Vec::new()));
    plan.push(copy(scene, TargetRef::Surface, PixelRect::full(SURFACE)));
    assert!(fx.check(&plan).is_ok(), "{:?}", fx.check(&plan));
    // Hai viewport cùng cỡ dùng lần lượt cùng một attachment.
    let mut fx = Fx::new();
    let mut plan = FramePlan::new();
    let msaa = fx.declare(&mut plan, msaa_desc);
    let a = fx.declare(&mut plan, VP);
    let b = fx.declare(&mut plan, VP);
    plan.push(resolved(msaa, a, Vec::new()));
    plan.push(resolved(msaa, b, Vec::new()));
    plan.push(draw(TargetRef::Surface, Load::Clear(BG), vec![a, b]));
    let checked = fx.check(&plan);
    assert!(checked.is_ok(), "hợp lệ: {checked:?}");
    let lifetimes = checked.expect("đã khẳng định ở trên");
    assert_eq!(lifetimes.span(TargetId(0)), Some((0, 1)));
    assert_eq!(lifetimes.peak_bytes(), msaa_desc.bytes() + 2 * VP.bytes());
}

/// K13 (WP-MSAA 3.4, I-3): pass vẽ vào attachment nhiều mẫu phải `Clear`, `Discard`, resolve; không ai lấy mẫu
/// nó. `Load` trên attachment tạm là K4 (nó không bao giờ có nội dung); `Load` trên `R` 4 mẫu hợp lệ (có nội
/// dung) là K13. Mỗi vi phạm là pass duy nhất sai trong một kế hoạch hợp lệ.
#[test]
fn validate_rejects_load_store_or_read_of_multisampled() {
    let msaa_desc = TargetDesc::msaa((8, 4), FMT);
    assert_eq!(msaa_desc, desc((8, 4), 4, ATT));
    // Kế hoạch hợp lệ (attachment resolve vào viewport, lớp chính đọc viewport), rồi phá pass 0 bằng `poke`.
    let case = |poke: &dyn Fn(&mut PassDesc)| {
        let mut fx = Fx::new();
        let mut plan = FramePlan::new();
        let slot = fx.lend(msaa_desc);
        let msaa = TargetRef::Transient(
            plan.declare(msaa_desc, TargetKind::MsaaAttachment, slot)
                .expect("khai attachment"),
        );
        let vp = fx.declare(&mut plan, VP);
        let mut pass = draw(msaa, Load::Clear(BG), Vec::new());
        pass.store = Store::Discard;
        pass.resolve_to = Some(vp);
        poke(&mut pass);
        plan.push(pass);
        plan.push(draw(TargetRef::Surface, Load::Clear(BG), vec![vp]));
        fx.check(&plan)
    };
    assert!(case(&|_| {}).is_ok());
    // Lưu.
    assert_eq!(
        case(&|pass| pass.store = Store::Store),
        err(PlanErrorKind::MultisampleMisuse, 0)
    );
    // Không resolve.
    assert_eq!(
        case(&|pass| pass.resolve_to = None),
        err(PlanErrorKind::MultisampleMisuse, 0)
    );
    // Nạp: attachment tạm không có nội dung (K4).
    assert_eq!(
        case(&|pass| pass.load = Load::Load),
        err(PlanErrorKind::LoadWithoutContent, 0)
    );
    // Nạp `R` 4 mẫu có nội dung hợp lệ: K4 qua, K13 từ chối.
    let mut fx = Fx::new();
    fx.put_scene(desc(SURFACE, 4, ATT));
    fx.scene_valid = true;
    let mut plan = FramePlan::new();
    let mut pass = draw(
        TargetRef::Persistent(TargetOwner::Scene),
        Load::Load,
        Vec::new(),
    );
    pass.store = Store::Discard;
    pass.resolve_to = Some(TargetRef::Surface);
    plan.push(pass);
    assert_eq!(fx.check(&plan), err(PlanErrorKind::MultisampleMisuse, 0));
    // Lấy mẫu attachment ở pass sau: K13 đứng trước K2.
    let mut fx = Fx::new();
    let mut plan = FramePlan::new();
    let slot = fx.lend(msaa_desc);
    let msaa = TargetRef::Transient(
        plan.declare(msaa_desc, TargetKind::MsaaAttachment, slot)
            .expect("khai attachment"),
    );
    let vp = fx.declare(&mut plan, VP);
    let mut pass = draw(msaa, Load::Clear(BG), Vec::new());
    pass.store = Store::Discard;
    pass.resolve_to = Some(vp);
    plan.push(pass);
    plan.push(draw(TargetRef::Surface, Load::Clear(BG), vec![vp, msaa]));
    assert_eq!(fx.check(&plan), err(PlanErrorKind::MultisampleMisuse, 1));
}

/// K7 sau b1: số mẫu chỉ 1 hoặc 4; target 4 mẫu chỉ `ATTACHMENT` (cộng `TRANSIENT`); `TRANSIENT` không ở target 1
/// mẫu; định dạng của đích vẽ là định dạng đích của bộ vẽ (8 B/px khác 4 B/px). K10 của target nhiều mẫu: khai
/// mà không pass nào resolve từ nó là không dùng.
#[test]
fn validate_limits_sample_counts_usage_and_format() {
    let case = |target: TargetDesc, surface_format: TargetFormat| {
        let mut fx = Fx::new();
        fx.surface.format = surface_format;
        let mut plan = FramePlan::new();
        let t = fx.declare(&mut plan, target);
        let r = fx.declare(&mut plan, TargetDesc::viewport(target.size, target.format));
        let mut pass = draw(t, Load::Clear(BG), Vec::new());
        pass.store = Store::Discard;
        pass.resolve_to = Some(r);
        plan.push(pass);
        plan.push(draw(TargetRef::Surface, Load::Clear(BG), vec![r]));
        kind_of(fx.check(&plan))
    };
    let wide = WIDE;
    let transient = ATT.union(TargetUsage::TRANSIENT);
    assert_eq!(case(desc((8, 4), 4, ATT), FMT), None);
    assert_eq!(case(desc((8, 4), 4, transient), FMT), None);
    assert_eq!(case(TargetDesc::msaa((8, 4), wide), wide), None);
    // K6 nhận cả 2 và 8 mẫu (đích nhiều mẫu, resolve 1 mẫu cùng cỡ): K7 là luật từ chối.
    for (samples, usage, surface) in [
        (2, ATT, FMT),
        (8, ATT, FMT),
        (4, ATT.union(SAMPLED), FMT),
        (4, ATT.union(COPY_SRC), FMT),
        (4, ATT, wide),
    ] {
        assert_eq!(
            case(desc((8, 4), samples, usage), surface),
            Some(PlanErrorKind::AttachmentMismatch),
            "{samples} mẫu, {usage:?}, {surface:?}"
        );
    }
    // `TRANSIENT` trên target 1 mẫu.
    let mut fx = Fx::new();
    let mut plan = FramePlan::new();
    let t = fx.declare(&mut plan, desc((8, 4), 1, transient.union(SAMPLED)));
    plan.push(draw(t, Load::Clear(BG), Vec::new()));
    plan.push(draw(TargetRef::Surface, Load::Clear(BG), vec![t]));
    assert_eq!(fx.check(&plan), err(PlanErrorKind::AttachmentMismatch, 0));
    // Attachment khai mà không vẽ: không pass nào resolve từ nó (K10).
    let mut fx = Fx::new();
    let mut plan = FramePlan::new();
    fx.declare(&mut plan, TargetDesc::msaa((8, 4), FMT));
    plan.root(
        PlanPath::Direct,
        LayerIndex(0),
        BG,
        Vec::new(),
        SURFACE,
        None,
    );
    assert_eq!(
        fx.check(&plan),
        Err(PlanError {
            kind: PlanErrorKind::UnusedTransient,
            pass: None,
        })
    );
}

/// Pass 3D mẫu (ADR 0020 QĐ-6): vẽ vào viewport `VP` có depth, `samples` mẫu, rồi lớp chính lấy mẫu viewport. Trả kế
/// hoạch, chỉ số của pass 3D là 0; target tạm theo thứ tự: viewport, depth, rồi attachment màu nếu 4 mẫu.
fn depth_case(fx: &mut Fx, depth: TargetDesc, samples: u32) -> FramePlan {
    let mut plan = FramePlan::new();
    let vp = fx.declare(&mut plan, VP);
    let depth = fx.declare(&mut plan, depth);
    let mut pass = draw(vp, Load::Clear(BG), Vec::new());
    if samples > 1 {
        let msaa = fx.declare(&mut plan, TargetDesc::msaa(VP.size, FMT));
        pass.target = msaa;
        pass.store = Store::Discard;
        pass.resolve_to = Some(vp);
    }
    pass.depth = Some(depth);
    pass.work = PassWork::Scene3d(LayerIndex(0));
    plan.push(pass);
    plan.push(draw(TargetRef::Surface, Load::Clear(BG), vec![vp]));
    plan
}

/// Depth sống đúng ở pass của nó và nằm trong đỉnh byte. Tính tay (ADR 0020 QĐ-6): 32 pixel × 8 byte = 256 ở 1 mẫu,
/// × 36 byte = 1.152 ở 4 mẫu.
#[test]
fn validate_accepts_a_pass_with_matching_depth() {
    for (samples, peak) in [(1, 256), (4, 1152)] {
        let mut fx = Fx::new();
        let plan = depth_case(&mut fx, TargetDesc::depth(VP.size, samples), samples);
        let checked = fx.check(&plan);
        assert!(checked.is_ok(), "{samples} mẫu: {checked:?}");
        let lifetimes = checked.expect("đã khẳng định ở trên");
        assert_eq!(lifetimes.span(TargetId(1)), Some((0, 0)), "{samples} mẫu");
        assert_eq!(lifetimes.peak_bytes(), peak, "{samples} mẫu");
    }
}

/// Hai pass cùng cỡ dùng lần lượt một depth: mỗi pass xoá nên không cần nội dung cũ.
#[test]
fn one_depth_serves_passes_in_turn() {
    let mut fx = Fx::new();
    let mut plan = FramePlan::new();
    let a = fx.declare(&mut plan, VP);
    let b = fx.declare(&mut plan, VP);
    let depth = fx.declare(&mut plan, TargetDesc::depth(VP.size, 1));
    for target in [a, b] {
        let mut pass = draw(target, Load::Clear(BG), Vec::new());
        pass.depth = Some(depth);
        pass.work = PassWork::Scene3d(LayerIndex(0));
        plan.push(pass);
    }
    plan.push(draw(TargetRef::Surface, Load::Clear(BG), vec![a, b]));
    let checked = fx.check(&plan);
    assert!(checked.is_ok(), "{checked:?}");
    let lifetimes = checked.expect("đã khẳng định ở trên");
    assert_eq!(lifetimes.span(TargetId(2)), Some((0, 1)));
}

/// K14: mỗi ca sai đúng một điều kiện.
#[test]
fn validate_rejects_mismatched_depth() {
    let good = TargetDesc::depth(VP.size, 1);
    for (what, bad) in [
        (
            "cỡ",
            TargetDesc {
                size: (9, 4),
                ..good
            },
        ),
        ("số mẫu", TargetDesc { samples: 4, ..good }),
        (
            "định dạng",
            TargetDesc {
                format: FMT,
                ..good
            },
        ),
        (
            "lấy mẫu được",
            TargetDesc {
                usage: ATT.union(SAMPLED),
                ..good
            },
        ),
        (
            "thiếu ATTACHMENT",
            TargetDesc {
                usage: TargetUsage::NONE,
                ..good
            },
        ),
    ] {
        let mut fx = Fx::new();
        let plan = depth_case(&mut fx, bad, 1);
        assert_eq!(
            fx.check(&plan),
            err(PlanErrorKind::DepthMismatch, 0),
            "{what}"
        );
    }
    // Depth 1 mẫu dưới màu 4 mẫu.
    let mut fx = Fx::new();
    let plan = depth_case(&mut fx, good, 4);
    assert_eq!(fx.check(&plan), err(PlanErrorKind::DepthMismatch, 0));
    // Pass 3D thiếu depth.
    let mut fx = Fx::new();
    let mut plan = depth_case(&mut fx, good, 1);
    plan.passes[0].depth = None;
    assert_eq!(fx.check(&plan), err(PlanErrorKind::DepthMismatch, 0));
    // Đích của khung không phải target depth.
    let mut fx = Fx::new();
    let mut plan = depth_case(&mut fx, good, 1);
    plan.passes[1].depth = Some(TargetRef::Surface);
    plan.passes[1].work = PassWork::Scene3d(LayerIndex(1));
    assert_eq!(fx.check(&plan), err(PlanErrorKind::DepthMismatch, 1));
    // Pass 2D, pass chép và pass hiệu ứng không có depth.
    let mut fx = Fx::new();
    let mut plan = depth_case(&mut fx, good, 1);
    plan.passes[0].work = PassWork::Draw(LayerIndex(0));
    assert_eq!(fx.check(&plan), err(PlanErrorKind::DepthMismatch, 0));
    let effect = PassWork::Effect(EffectPass {
        kind: EffectPassKind::H,
        effect: StepPx::Blur { sigma: 1.0 },
        divisor: 1,
        uniform_slot: 0,
    });
    let mut fx = Fx::new();
    let mut plan = depth_case(&mut fx, good, 1);
    plan.passes[0].work = effect;
    assert_eq!(fx.check(&plan), err(PlanErrorKind::DepthMismatch, 0));
    let mut fx = Fx::new().with_scene(true);
    let mut plan = FramePlan::new();
    let depth = fx.declare(&mut plan, TargetDesc::depth(SURFACE, 1));
    let scene = TargetRef::Persistent(TargetOwner::Scene);
    let mut pass = copy(scene, TargetRef::Surface, PixelRect::full(SURFACE));
    pass.depth = Some(depth);
    plan.push(pass);
    assert_eq!(fx.check(&plan), err(PlanErrorKind::DepthMismatch, 0));
}

/// Depth chịu các luật chung: K1, K11, K3, K2, K7, K10.
#[test]
fn depth_follows_the_common_target_rules() {
    let good = TargetDesc::depth(VP.size, 1);
    let case = || {
        let mut fx = Fx::new();
        let plan = depth_case(&mut fx, good, 1);
        (fx, plan)
    };
    let depth = TargetRef::Transient(TargetId(1));
    let (fx, mut plan) = case();
    plan.passes[0].depth = Some(TargetRef::Transient(TargetId(9)));
    assert_eq!(fx.check(&plan), err(PlanErrorKind::UnknownTarget, 0));
    // Ô không bị pin.
    let (mut fx, plan) = case();
    fx.pins = FramePins::default();
    fx.pins.insert(plan.transients[0].slot);
    assert_eq!(fx.check(&plan), err(PlanErrorKind::DeadTarget, 0));
    // Pass đọc chính depth của nó; pass sau đọc depth đã bị bỏ.
    let (fx, mut plan) = case();
    plan.passes[0].reads.push(depth);
    assert_eq!(fx.check(&plan), err(PlanErrorKind::ReadWriteSame, 0));
    let (fx, mut plan) = case();
    plan.passes[1].reads.push(depth);
    assert_eq!(fx.check(&plan), err(PlanErrorKind::ReadBeforeWrite, 1));
    // Vẽ màu vào target depth.
    let (fx, mut plan) = case();
    plan.passes[0].depth = None;
    plan.passes[0].work = PassWork::Draw(LayerIndex(0));
    plan.passes[0].target = depth;
    assert_eq!(fx.check(&plan), err(PlanErrorKind::AttachmentMismatch, 0));
    // Khai mà không pass nào gắn, 1 và 4 mẫu.
    for samples in [1, 4] {
        let mut fx = Fx::new();
        let mut plan = depth_case(&mut fx, TargetDesc::depth(VP.size, samples), samples);
        plan.passes[0].depth = None;
        plan.passes[0].work = PassWork::Draw(LayerIndex(0));
        assert_eq!(
            fx.check(&plan),
            Err(PlanError {
                kind: PlanErrorKind::UnusedTransient,
                pass: None,
            }),
            "{samples} mẫu"
        );
    }
}

/// ADR 0020 QĐ-8: kế hoạch của khung 2D không có depth ở pass nào.
#[test]
fn frames_without_3d_attach_no_depth() {
    for path in [
        PlanPath::Direct,
        PlanPath::Full,
        PlanPath::Partial(PixelRect::full((4, 4))),
        PlanPath::Cached,
    ] {
        let mut fx = Fx::new().with_scene(true);
        let mut plan = FramePlan::new();
        let slot = fx.lend(VP);
        let vp = plan
            .viewport(VP, slot, LayerIndex(1), BG)
            .expect("khai viewport");
        plan.root(path, LayerIndex(0), BG, vec![vp], SURFACE, None);
        assert!(plan.passes().iter().all(|pass| pass.depth.is_none()));
        assert!(
            plan.transients()
                .iter()
                .all(|decl| decl.kind != TargetKind::Depth)
        );
    }
}

#[test]
fn validate_rejects_draws_into_non_attachments() {
    let mut fx = Fx::new();
    let mut plan = FramePlan::new();
    let t = fx.declare(&mut plan, desc((8, 4), 1, SAMPLED));
    plan.push(draw(t, Load::Clear(BG), Vec::new()));
    assert_eq!(fx.check(&plan), err(PlanErrorKind::AttachmentMismatch, 0));
    let mut fx = Fx::new();
    let mut plan = FramePlan::new();
    let t = fx.declare(&mut plan, desc((8, 4), 4, ATT.union(SAMPLED)));
    plan.push(draw(t, Load::Clear(BG), Vec::new()));
    assert_eq!(fx.check(&plan), err(PlanErrorKind::AttachmentMismatch, 0));
}

#[test]
fn validate_checks_copies() {
    let scene = TargetRef::Persistent(TargetOwner::Scene);
    let full = PixelRect::full(SURFACE);
    let case = |surface: TargetDesc, scene_desc: TargetDesc, rect: PixelRect| {
        let mut fx = Fx::new();
        fx.put_scene(scene_desc);
        fx.scene_valid = true;
        fx.surface = surface;
        let mut plan = FramePlan::new();
        plan.push(copy(scene, TargetRef::Surface, rect));
        kind_of(fx.check(&plan))
    };
    let scene_desc = TargetDesc::scene(SURFACE, FMT);
    assert_eq!(case(offscreen_surface(), scene_desc, full), None);
    // Nguồn thiếu `COPY_SRC`.
    assert_eq!(
        case(
            offscreen_surface(),
            desc(SURFACE, 1, ATT.union(SAMPLED)),
            full
        ),
        Some(PlanErrorKind::CopyMismatch)
    );
    // Đích cửa sổ (chỉ `RENDER_ATTACHMENT`).
    assert_eq!(
        case(desc(SURFACE, 1, ATT), scene_desc, full),
        Some(PlanErrorKind::CopyMismatch)
    );
    // Vùng ngoài nguồn (nguồn nhỏ hơn đích), ngoài đích, rỗng.
    assert_eq!(
        case(offscreen_surface(), TargetDesc::scene((32, 32), FMT), full),
        Some(PlanErrorKind::CopyMismatch)
    );
    assert_eq!(
        case(offscreen_surface(), scene_desc, PixelRect::new(-1, 0, 8, 8)),
        Some(PlanErrorKind::CopyMismatch)
    );
    assert_eq!(
        case(offscreen_surface(), scene_desc, PixelRect::new(4, 4, 4, 8)),
        Some(PlanErrorKind::CopyMismatch)
    );
    // Vùng con hợp lệ.
    assert_eq!(
        case(offscreen_surface(), scene_desc, PixelRect::new(4, 4, 9, 8)),
        None
    );
    // Nguồn nhiều mẫu.
    assert_eq!(
        case(
            offscreen_surface(),
            desc(SURFACE, 4, ATT.union(COPY_SRC)),
            full
        ),
        Some(PlanErrorKind::CopyMismatch)
    );
}

#[test]
fn validate_rejects_reads_without_sampled_usage() {
    let mut fx = Fx::new();
    let mut plan = FramePlan::new();
    let t = fx.declare(&mut plan, desc((8, 4), 1, ATT.union(COPY_SRC)));
    plan.push(draw(t, Load::Clear(BG), Vec::new()));
    plan.push(draw(TargetRef::Surface, Load::Clear(BG), vec![t]));
    assert_eq!(fx.check(&plan), err(PlanErrorKind::NotSampled, 1));
}

#[test]
fn validate_rejects_unused_transients() {
    // Khai, không dùng.
    let mut fx = Fx::new();
    let mut plan = FramePlan::new();
    fx.declare(&mut plan, VP);
    plan.root(
        PlanPath::Direct,
        LayerIndex(0),
        BG,
        Vec::new(),
        SURFACE,
        None,
    );
    let unused = Err(PlanError {
        kind: PlanErrorKind::UnusedTransient,
        pass: None,
    });
    assert_eq!(fx.check(&plan), unused);
    // Vẽ mà không ai đọc.
    let mut fx = Fx::new();
    let mut plan = FramePlan::new();
    let slot = fx.lend(VP);
    plan.viewport(VP, slot, LayerIndex(1), BG)
        .expect("khai viewport");
    plan.root(
        PlanPath::Direct,
        LayerIndex(0),
        BG,
        Vec::new(),
        SURFACE,
        None,
    );
    assert_eq!(fx.check(&plan), unused);
    // Chỉ ghi bằng `Discard` rồi không đọc: chưa từng có nội dung.
    let mut fx = Fx::new();
    let mut plan = FramePlan::new();
    let t = fx.declare(&mut plan, VP);
    let mut pass = draw(t, Load::Clear(BG), Vec::new());
    pass.store = Store::Discard;
    plan.push(pass);
    assert_eq!(fx.check(&plan), unused);
}

#[test]
fn validate_rejects_dead_targets() {
    // Ô không bị pin (cấp vào pin khác).
    let mut fx = Fx::new();
    let mut other = FramePins::default();
    let slot = fx
        .book
        .acquire(VP, TargetKind::Viewport, &mut other)
        .expect("cấp ô")
        .slot;
    let mut plan = FramePlan::new();
    let t = plan
        .viewport(VP, slot, LayerIndex(1), BG)
        .expect("khai viewport");
    plan.root(PlanPath::Direct, LayerIndex(0), BG, vec![t], SURFACE, None);
    assert_eq!(fx.check(&plan), err(PlanErrorKind::DeadTarget, 0));
    // Khai sai mô tả so với ô.
    let mut fx = Fx::new();
    let slot = fx.lend(VP);
    let mut plan = FramePlan::new();
    let t = plan
        .viewport(VP2, slot, LayerIndex(1), BG)
        .expect("khai viewport");
    plan.root(PlanPath::Direct, LayerIndex(0), BG, vec![t], SURFACE, None);
    assert_eq!(fx.check(&plan), err(PlanErrorKind::DeadTarget, 0));
    // Ô không tồn tại.
    let fx = Fx::new();
    let mut plan = FramePlan::new();
    let t = plan
        .viewport(VP, PoolSlot(7), LayerIndex(1), BG)
        .expect("khai viewport");
    plan.root(PlanPath::Direct, LayerIndex(0), BG, vec![t], SURFACE, None);
    assert_eq!(fx.check(&plan), err(PlanErrorKind::DeadTarget, 0));
    // Ô bền: `R` không có trong sổ.
    let fx = Fx::new();
    let mut plan = FramePlan::new();
    plan.root(PlanPath::Full, LayerIndex(0), BG, Vec::new(), SURFACE, None);
    assert_eq!(fx.check(&plan), err(PlanErrorKind::DeadTarget, 0));
}

/// Ca Codex r1: cùng một ô `InUse` đã pin khai thành A và B; `Draw(A)`, `Draw(B, reads=[A])`,
/// `Draw(Surface, reads=[B])`. `declare` nhận B (WP-LAYER-POOL 3.2.2), và K3 so theo ô vật lý nên pass 1 bị từ chối.
#[test]
fn declare_allows_shared_slot() {
    let mut fx = Fx::new();
    let slot = fx.lend(VP);
    let mut plan = FramePlan::new();
    let a = TargetRef::Transient(
        plan.declare(VP, TargetKind::Viewport, slot)
            .expect("khai A"),
    );
    let b = plan.declare(VP, TargetKind::Viewport, slot);
    assert_eq!(b, Ok(TargetId(1)), "ô đã khai vẫn nhận id mới");
    assert_eq!(plan.transients()[1].slot, slot);
    let b = TargetRef::Transient(TargetId(1));
    plan.push(draw(a, Load::Clear(BG), Vec::new()));
    plan.push(draw(b, Load::Clear(BG), vec![a]));
    plan.push(draw(TargetRef::Surface, Load::Clear(BG), vec![b]));
    assert_eq!(fx.check(&plan), err(PlanErrorKind::ReadWriteSame, 1));
    // Ô khác thì khai được, và kế hoạch ba pass (đọc ô kia) hợp lệ.
    let mut plan = FramePlan::new();
    let a = fx.declare(&mut plan, VP);
    let b = fx.declare(&mut plan, VP);
    plan.push(draw(a, Load::Clear(BG), Vec::new()));
    plan.push(draw(b, Load::Clear(BG), vec![a]));
    plan.push(draw(TargetRef::Surface, Load::Clear(BG), vec![b]));
    assert!(fx.check(&plan).is_ok());
}

/// Hai target cùng ô `slot`, mỗi target một pass vẽ; `order` là chuỗi pass: `(target được vẽ hoặc None là đích, các
/// target được đọc)`.
fn shared_slot_plan(
    fx: &mut Fx,
    order: &[(Option<usize>, &[usize])],
) -> Result<Lifetimes, PlanError> {
    let slot = fx.lend(VP);
    let mut plan = FramePlan::new();
    let ids: Vec<TargetRef> = (0..2)
        .map(|_| {
            TargetRef::Transient(
                plan.declare(VP, TargetKind::Viewport, slot)
                    .expect("khai chung ô"),
            )
        })
        .collect();
    let mut cleared = false;
    for (target, reads) in order {
        let load = if target.is_none() && std::mem::replace(&mut cleared, true) {
            Load::Load
        } else {
            Load::Clear(BG)
        };
        let target = target.map_or(TargetRef::Surface, |t| ids[t]);
        plan.push(draw(target, load, reads.iter().map(|&r| ids[r]).collect()));
    }
    fx.check(&plan)
}

/// K15: B ghi đè ô của A khi A còn được đọc sau đó. Mọi luật theo id đều qua; chỉ K15 thấy.
#[test]
fn k15_rejects_overlap() {
    let overlap = Err(PlanError {
        kind: PlanErrorKind::AliasOverlap,
        pass: None,
    });
    // Cả hai được lớp chính đọc trong một pass.
    let both: &[(Option<usize>, &[usize])] = &[(Some(0), &[]), (Some(1), &[]), (None, &[0, 1])];
    assert_eq!(shared_slot_plan(&mut Fx::new(), both), overlap);
    // Xen kẽ: A 0–2, B 1–3.
    let crossed: &[(Option<usize>, &[usize])] =
        &[(Some(0), &[]), (Some(1), &[]), (None, &[0]), (None, &[1])];
    assert_eq!(shared_slot_plan(&mut Fx::new(), crossed), overlap);
    // Lồng: B 1–2 nằm trong A 0–3; và cùng ca với thứ tự khai ngược.
    let nested: &[(Option<usize>, &[usize])] =
        &[(Some(0), &[]), (Some(1), &[]), (None, &[1]), (None, &[0])];
    assert_eq!(shared_slot_plan(&mut Fx::new(), nested), overlap);
    let reversed: &[(Option<usize>, &[usize])] =
        &[(Some(1), &[]), (Some(0), &[]), (None, &[0]), (None, &[1])];
    assert_eq!(shared_slot_plan(&mut Fx::new(), reversed), overlap);
}

/// K15: khoảng sống rời nhau (kề nhau cũng là rời) thì chung ô được, ở cả hai thứ tự khai; đỉnh chỉ tính một ô.
#[test]
fn k15_accepts_disjoint() {
    for (x, y) in [(0, 1), (1, 0)] {
        let order: &[(Option<usize>, &[usize])] =
            &[(Some(x), &[]), (None, &[x]), (Some(y), &[]), (None, &[y])];
        let lifetimes = shared_slot_plan(&mut Fx::new(), order).expect("hợp lệ");
        assert_eq!(lifetimes.span(TargetId(x as u16)), Some((0, 1)));
        assert_eq!(lifetimes.span(TargetId(y as u16)), Some((2, 3)));
        assert_eq!(lifetimes.peak_bytes(), VP.bytes());
    }
}

/// `spans` chỉ đọc cấu trúc: không cần sổ, bỏ qua id chưa khai, target không pass nào dùng có đầu > cuối.
#[test]
fn spans_follow_structure_only() {
    let mut plan = FramePlan::new();
    for slot in 0..3 {
        plan.declare(VP, TargetKind::Viewport, PoolSlot(slot))
            .expect("khai");
    }
    let id = |i| TargetRef::Transient(TargetId(i));
    plan.push(draw(id(0), Load::Clear(BG), Vec::new()));
    plan.push(draw(id(1), Load::Clear(BG), vec![id(0), id(9)]));
    let mut last = draw(TargetRef::Surface, Load::Clear(BG), vec![id(0)]);
    last.depth = Some(id(1));
    plan.push(last);
    let spans = plan.spans();
    assert_eq!(spans.len(), 3);
    assert_eq!(spans[..2], [(0, 2), (1, 2)]);
    assert!(
        spans[2].0 > spans[2].1,
        "không pass nào dùng: {:?}",
        spans[2]
    );
}

/// Ca Codex r1: chép vùng con từ `R` hợp lệ vào target tạm mới rồi lấy mẫu target đó. Đích chỉ có nội dung khi
/// vùng chép phủ cả đích, hoặc khi đích vốn đã có.
#[test]
fn partial_copy_into_a_new_target_leaves_it_unwritten() {
    let scene = TargetRef::Persistent(TargetOwner::Scene);
    let d = desc((16, 8), 1, ATT.union(SAMPLED).union(COPY_DST));
    let part = PixelRect::new(0, 0, 8, 8);
    let case = |before: Option<Load>, rect: PixelRect, after: PassDesc| {
        let mut fx = Fx::new().with_scene(true);
        let mut plan = FramePlan::new();
        let t = fx.declare(&mut plan, d);
        if let Some(load) = before {
            plan.push(draw(t, load, Vec::new()));
        }
        plan.push(copy(scene, t, rect));
        let mut after = after;
        if after.target == TargetRef::Surface {
            after.reads = vec![t];
        } else {
            after.target = t;
            plan.push(after);
            after = draw(TargetRef::Surface, Load::Clear(BG), vec![t]);
        }
        plan.push(after);
        fx.check(&plan)
    };
    let read = draw(TargetRef::Surface, Load::Clear(BG), Vec::new());
    let load = draw(TargetRef::Transient(TargetId(0)), Load::Load, Vec::new());
    // Vùng con vào đích mới: đọc là K2, `Load` là K4.
    assert_eq!(
        case(None, part, read.clone()),
        err(PlanErrorKind::ReadBeforeWrite, 1)
    );
    assert_eq!(
        case(None, part, load.clone()),
        err(PlanErrorKind::LoadWithoutContent, 1)
    );
    // Phủ cả đích, hoặc đích đã có nội dung: hợp lệ.
    assert!(case(None, PixelRect::full((16, 8)), read.clone()).is_ok());
    assert!(case(Some(Load::Clear(BG)), part, read).is_ok());
    assert!(case(Some(Load::Clear(BG)), part, load).is_ok());
    // Vùng con lên `Surface` chưa có nội dung: `Load` sau đó là K4.
    let fx = Fx::new().with_scene(true);
    let mut plan = FramePlan::new();
    plan.push(copy(scene, TargetRef::Surface, part));
    plan.push(draw(TargetRef::Surface, Load::Load, Vec::new()));
    assert_eq!(fx.check(&plan), err(PlanErrorKind::LoadWithoutContent, 1));
}

/// `TargetId` là `u16`: khai báo thứ 65.536 nhận id cuối, khai báo thứ 65.537 bị từ chối, kế hoạch không đổi.
#[test]
fn declare_stops_at_the_last_target_id() {
    let mut plan = FramePlan::new();
    for i in 0..65_535 {
        plan.transients.push(TransientDecl {
            desc: VP,
            kind: TargetKind::Viewport,
            slot: PoolSlot(i),
        });
    }
    assert_eq!(
        plan.declare(VP, TargetKind::Viewport, PoolSlot(65_535)),
        Ok(TargetId(65_535))
    );
    assert_eq!(plan.transients().len(), MAX_TRANSIENTS);
    assert_eq!(
        plan.declare(VP, TargetKind::Viewport, PoolSlot(65_536)),
        Err(DeclareError::TooMany)
    );
    assert_eq!(
        plan.viewport(VP, PoolSlot(65_537), LayerIndex(1), BG),
        Err(DeclareError::TooMany)
    );
    assert_eq!(plan.transients().len(), MAX_TRANSIENTS);
    assert!(plan.passes().is_empty());
}

#[test]
fn partial_and_cached_plans_need_a_valid_scene() {
    let region = PixelRect::new(2, 2, 10, 6);
    for (path, invalid) in [
        (PlanPath::Partial(region), PlanErrorKind::LoadWithoutContent),
        (PlanPath::Cached, PlanErrorKind::ReadBeforeWrite),
    ] {
        let mut plan = FramePlan::new();
        plan.root(path, LayerIndex(0), BG, Vec::new(), SURFACE, None);
        assert_eq!(kind_of(Fx::new().with_scene(true).check(&plan)), None);
        assert_eq!(
            kind_of(Fx::new().with_scene(false).check(&plan)),
            Some(invalid),
            "{path:?}"
        );
    }
    // P: pass `Draw` lên `R` với `Load`, vùng hỏng, rồi `Copy` cả đích.
    let mut plan = FramePlan::new();
    plan.root(
        PlanPath::Partial(region),
        LayerIndex(0),
        BG,
        Vec::new(),
        SURFACE,
        None,
    );
    let scene = TargetRef::Persistent(TargetOwner::Scene);
    assert_eq!(plan.passes().len(), 2);
    assert_eq!(
        (
            plan.passes()[0].target,
            plan.passes()[0].load,
            plan.passes()[0].region
        ),
        (scene, Load::Load, region)
    );
    assert_eq!(
        plan.passes()[1].work,
        PassWork::Copy {
            src: scene,
            rect: PixelRect::full(SURFACE),
            dst_origin: (0, 0)
        }
    );
    // C: chỉ một pass chép.
    let mut plan = FramePlan::new();
    plan.root(
        PlanPath::Cached,
        LayerIndex(0),
        BG,
        Vec::new(),
        SURFACE,
        None,
    );
    assert_eq!(plan.passes().len(), 1);
    // F: ghi `R` bằng `Clear` nên hợp lệ cả khi `R` chưa có nội dung (RA-10).
    let mut fx = Fx::new().with_scene(false);
    let mut plan = FramePlan::new();
    let slot = fx.lend(VP);
    let t = plan
        .viewport(VP, slot, LayerIndex(1), BG)
        .expect("khai viewport");
    plan.root(PlanPath::Full, LayerIndex(0), BG, vec![t], SURFACE, None);
    assert_eq!(plan.passes()[1].target, scene);
    assert_eq!(plan.passes()[1].load, Load::Clear(BG));
    assert!(fx.check(&plan).is_ok());
}

/// Lớp chính nhiều mẫu (WP-MSAA b3, 3.3): pass `Draw` vẽ vào attachment đã khai với `Clear` và `Discard`, resolve vào
/// đích thật (`Surface` ở D, `R` ở F), vẫn đúng một pass vẽ; D không có target tạm nào khác nên đỉnh byte là của
/// attachment. P nạp nội dung cũ mà attachment không bao giờ có: bị từ chối (I-9).
#[test]
fn root_draws_into_the_attachment_and_resolves() {
    let msaa = TargetDesc::msaa(SURFACE, FMT);
    let scene = TargetRef::Persistent(TargetOwner::Scene);
    for (path, output, passes) in [
        (PlanPath::Direct, TargetRef::Surface, 1),
        (PlanPath::Full, scene, 2),
    ] {
        let mut fx = Fx::new().with_scene(false);
        let mut plan = FramePlan::new();
        let slot = fx.lend(msaa);
        let id = plan
            .declare(msaa, TargetKind::MsaaAttachment, slot)
            .expect("khai attachment");
        plan.root(path, LayerIndex(0), BG, Vec::new(), SURFACE, Some(id));
        assert_eq!(plan.passes().len(), passes, "{path:?}");
        let root = &plan.passes()[0];
        assert_eq!(
            (root.target, root.resolve_to),
            (TargetRef::Transient(id), Some(output)),
            "{path:?}"
        );
        assert_eq!(
            (root.load, root.store),
            (Load::Clear(BG), Store::Discard),
            "{path:?}"
        );
        let lifetimes = fx.check(&plan).expect("hợp lệ");
        assert_eq!(lifetimes.span(id), Some((0, 0)), "{path:?}");
        assert_eq!(lifetimes.peak_bytes(), msaa.bytes(), "{path:?}");
    }
    let mut fx = Fx::new().with_scene(true);
    let mut plan = FramePlan::new();
    let slot = fx.lend(msaa);
    let id = plan
        .declare(msaa, TargetKind::MsaaAttachment, slot)
        .expect("khai attachment");
    let path = PlanPath::Partial(PixelRect::new(0, 0, 4, 4));
    plan.root(path, LayerIndex(0), BG, Vec::new(), SURFACE, Some(id));
    assert_eq!(
        fx.check(&plan),
        err(PlanErrorKind::LoadWithoutContent, 0),
        "P không đi cùng attachment"
    );
}

/// Viewport nhiều mẫu (WP-MSAA b5, 3.3): hai viewport cùng cỡ và lớp chính, khung 4 mẫu. Mỗi pass viewport vẽ vào attachment
/// cùng cỡ với `Clear` và `Discard` rồi resolve vào texture của CHÍNH nó; hai pass cùng cỡ dùng MỘT `TargetId`, sống từ
/// pass đầu tới pass cuối dùng nó, nên đỉnh byte chỉ tính nó một lần. Số pass không đổi.
#[test]
fn viewports_of_one_size_resolve_from_one_attachment() {
    let (small, large) = (
        TargetDesc::msaa(VP.size, FMT),
        TargetDesc::msaa(SURFACE, FMT),
    );
    let mut fx = Fx::new();
    let mut plan = FramePlan::new();
    let mut attachments = Vec::new();
    let mut targets = Vec::new();
    for layer in [1, 2] {
        let slot = fx.lend(VP);
        let target = plan.viewport(VP, slot, LayerIndex(layer), BG);
        targets.push(target.expect("khai viewport"));
        let id = attach(&mut fx, &mut plan, &mut attachments, VP.size);
        plan.draw_last_through(id);
    }
    let root = attach(&mut fx, &mut plan, &mut attachments, SURFACE);
    let reads = targets.clone();
    plan.root(
        PlanPath::Direct,
        LayerIndex(0),
        BG,
        reads,
        SURFACE,
        Some(root),
    );
    assert_eq!(attachments.len(), 2);
    let shared = attachments[0].1;
    assert_eq!(plan.passes().len(), 3);
    for (pass, target) in plan.passes().iter().zip(&targets) {
        assert_eq!(pass.target, TargetRef::Transient(shared));
        assert_eq!(pass.resolve_to, Some(*target));
        assert_eq!((pass.load, pass.store), (Load::Clear(BG), Store::Discard));
    }
    assert_eq!(plan.root_samples(), MSAA_SAMPLES);
    let lifetimes = fx.check(&plan).expect("hợp lệ");
    assert_eq!(lifetimes.span(shared), Some((0, 1)));
    assert_eq!(lifetimes.span(root), Some((2, 2)));
    let peak = (2 * VP.bytes() + small.bytes()).max(2 * VP.bytes() + large.bytes());
    assert_eq!(lifetimes.peak_bytes(), peak);
}

#[test]
fn first_error_follows_pass_order() {
    // Pass 1 sai K9, pass 2 sai K5: báo pass 1.
    let mut fx = Fx::new();
    let mut plan = FramePlan::new();
    let t = fx.declare(&mut plan, desc((8, 4), 1, ATT));
    plan.push(draw(t, Load::Clear(BG), Vec::new()));
    plan.push(draw(TargetRef::Surface, Load::Clear(BG), vec![t]));
    plan.push(draw(
        TargetRef::Surface,
        Load::Load,
        vec![TargetRef::Surface],
    ));
    assert_eq!(fx.check(&plan), err(PlanErrorKind::NotSampled, 1));
}

const ALL_STEPS: [PlanStep; 8] = [
    PlanStep::Edit,
    PlanStep::Validate { ok: true },
    PlanStep::Validate { ok: false },
    PlanStep::Revalidate,
    PlanStep::Encode,
    PlanStep::Submit,
    PlanStep::Discard,
    PlanStep::EndFrame,
];

/// `phase` nhận đúng các bước `allowed` (kèm trạng thái kế), mọi bước khác bị cấm và không đổi trạng thái.
fn check_row(phase: PlanPhase, allowed: &[(PlanStep, PlanPhase)]) {
    for step in ALL_STEPS {
        let expected = allowed
            .iter()
            .find(|(s, _)| *s == step)
            .map(|(_, next)| *next)
            .ok_or(Forbidden { phase, step });
        assert_eq!(phase.step(step), expected, "{phase:?} + {step:?}");
    }
}

#[test]
fn phase_building() {
    check_row(
        PlanPhase::Building,
        &[
            (PlanStep::Edit, PlanPhase::Building),
            (PlanStep::Validate { ok: true }, PlanPhase::Sealed),
            (PlanStep::Validate { ok: false }, PlanPhase::Rejected),
        ],
    );
}

#[test]
fn phase_sealed() {
    check_row(PlanPhase::Sealed, &[(PlanStep::Encode, PlanPhase::Encoded)]);
}

#[test]
fn phase_rejected_revalidates_once() {
    check_row(
        PlanPhase::Rejected,
        &[(PlanStep::Revalidate, PlanPhase::Sealed)],
    );
    // Lặp lần hai: sau `Revalidate` đã `Sealed`, không còn `Revalidate`.
    assert!(PlanPhase::Sealed.step(PlanStep::Revalidate).is_err());
}

#[test]
fn phase_encoded() {
    check_row(
        PlanPhase::Encoded,
        &[
            (PlanStep::Submit, PlanPhase::Submitted),
            (PlanStep::Discard, PlanPhase::Discarded),
        ],
    );
}

#[test]
fn phase_submitted() {
    check_row(
        PlanPhase::Submitted,
        &[(PlanStep::EndFrame, PlanPhase::Retired)],
    );
}

#[test]
fn phase_discarded() {
    check_row(
        PlanPhase::Discarded,
        &[(PlanStep::EndFrame, PlanPhase::Retired)],
    );
}

#[test]
fn phase_retired() {
    check_row(PlanPhase::Retired, &[]);
}

// ------------------------------------------------------------------------- mô hình tham chiếu (4.4)

/// Số kịch bản mỗi phần của mô hình (≥ 2.000, bài học GRAD/SHADOW).
const SEEDS: u64 = 2_000;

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

/// Bộ kiểm tham chiếu, viết thẳng theo bảng K1–K11, K13 (WP-MSAA 3.4) và K14 (WP-3D mục 6): mỗi pass, từng luật theo
/// thứ tự K1, K11, K5, K3, K13 (lấy mẫu), K2, K4, K6, K7, K13 (thao tác), K14, K8, K9; sau pass cuối K10 rồi K15; nội dung của một target tìm bằng cách quét NGƯỢC các pass trước (O(n²)), không giữ trạng thái
/// chạy như cài đặt: pass gần nhất ghi target quyết định, trừ `Copy` vùng con (không phủ cả đích theo `pixel_box`)
/// không quyết định gì, nên quét tiếp. K3 so ô vật lý (ô của khai báo, chủ bền, đích). Khoảng sống và đỉnh tính
/// bằng cách duyệt từng chỉ số pass.
fn reference(plan: &FramePlan, env: &PlanEnv<'_>) -> Result<Lifetimes, PlanError> {
    let passes = &plan.passes;
    let decls = &plan.transients;
    let n = decls.len();
    let sources = |p: &PassDesc| -> Vec<TargetRef> {
        let mut out = p.reads.clone();
        if let PassWork::Copy { src, .. } = p.work {
            out.push(src);
        }
        out
    };
    let refs = |p: &PassDesc| -> Vec<TargetRef> {
        let mut out = vec![p.target];
        out.extend(p.resolve_to);
        out.extend(p.depth);
        out.extend(sources(p));
        out
    };
    let desc = |r: TargetRef| -> Option<TargetDesc> {
        match r {
            TargetRef::Surface => Some(env.surface),
            TargetRef::Transient(id) => decls.get(usize::from(id.0)).map(|d| d.desc),
            TargetRef::Persistent(owner) => env.pool.persistent_desc(owner),
        }
    };
    let live = |r: TargetRef| -> bool {
        match r {
            TargetRef::Surface => true,
            TargetRef::Transient(id) => decls.get(usize::from(id.0)).is_some_and(|d| {
                env.pool.lent(d.slot) == Some(d.desc) && env.pins.contains(d.slot)
            }),
            TargetRef::Persistent(owner) => env.pool.persistent_desc(owner).is_some(),
        }
    };
    // `rect`, đặt ở góc 0, phủ cả target `r` (cạnh bằng cỡ).
    let covers = |rect: PixelRect, r: TargetRef| -> bool {
        let b = rect.pixel_box();
        desc(r).is_some_and(|d| {
            (b.x1 - b.x0, b.y1 - b.y0) == (i64::from(d.size.0), i64::from(d.size.1))
        })
    };
    // Đoạn gần nhất trước pass `i`, và pass của nó.
    let segment_before = |i: usize| {
        passes[..i].iter().rev().find_map(|p| match p.work {
            PassWork::Segment(s) => Some((p, s)),
            _ => None,
        })
    };
    // Nội dung của `r` ngay trước pass `i`: pass gần nhất ghi `r` quyết định; `Copy` vùng con giữ nguyên nội
    // dung có trước nó nên không quyết định.
    let content_before = |i: usize, r: TargetRef| -> bool {
        for p in passes[..i].iter().rev() {
            if p.resolve_to == Some(r) {
                return true;
            }
            if p.target == r {
                match p.work {
                    PassWork::Copy {
                        rect, dst_origin, ..
                    } if dst_origin == (0, 0) && covers(rect, r) => return true,
                    PassWork::Copy { .. } => {}
                    PassWork::Draw(_)
                    | PassWork::Segment(_)
                    | PassWork::Effect(_)
                    | PassWork::Scene3d(_) => {
                        return p.store == Store::Store;
                    }
                }
            }
        }
        r == TargetRef::Persistent(TargetOwner::Scene) && env.scene_valid
    };
    // Ô vật lý của `r` (K3): hai id cùng ô là một.
    let phys = |r: TargetRef| -> (u8, u32) {
        match r {
            TargetRef::Surface => (0, 0),
            TargetRef::Transient(id) => (1, decls[usize::from(id.0)].slot.0),
            TargetRef::Persistent(TargetOwner::Scene) => (2, 0),
        }
    };
    for (i, p) in passes.iter().enumerate() {
        let fail = |kind| {
            Err(PlanError {
                kind,
                pass: Some(i),
            })
        };
        // Mọi pass trừ `Copy` là render pass.
        let is_draw = !matches!(p.work, PassWork::Copy { .. });
        let all = refs(p);
        let src = sources(p);
        if all
            .iter()
            .any(|r| matches!(r, TargetRef::Transient(id) if usize::from(id.0) >= n))
        {
            return fail(PlanErrorKind::UnknownTarget);
        }
        if all.iter().any(|&r| !live(r)) {
            return fail(PlanErrorKind::DeadTarget);
        }
        if src.contains(&TargetRef::Surface) {
            return fail(PlanErrorKind::SurfaceRead);
        }
        let writes: Vec<_> = std::iter::once(p.target)
            .chain(p.resolve_to)
            .chain(p.depth)
            .map(phys)
            .collect();
        if src.iter().any(|&r| writes.contains(&phys(r))) {
            return fail(PlanErrorKind::ReadWriteSame);
        }
        // K13 (lấy mẫu): bind group không đọc target nhiều mẫu.
        if p.reads
            .iter()
            .any(|&r| desc(r).is_some_and(|d| d.samples != 1))
        {
            return fail(PlanErrorKind::MultisampleMisuse);
        }
        if src.iter().any(|&r| !content_before(i, r)) {
            return fail(PlanErrorKind::ReadBeforeWrite);
        }
        if is_draw && p.load == Load::Load && !content_before(i, p.target) {
            return fail(PlanErrorKind::LoadWithoutContent);
        }
        let Some(t) = desc(p.target) else {
            return fail(PlanErrorKind::DeadTarget);
        };
        if let Some(r) = p.resolve_to {
            let good = is_draw
                && match desc(r) {
                    Some(d) => {
                        t.samples > 1
                            && d.samples == 1
                            && d.size == t.size
                            && d.format == t.format
                            && d.usage.contains(ATT)
                            && !d.usage.contains(TargetUsage::TRANSIENT)
                    }
                    None => false,
                };
            if !good {
                return fail(PlanErrorKind::ResolveMismatch);
            }
        }
        // K7: 1 mẫu không `TRANSIENT`; 4 mẫu không cờ đọc/chép nào; số mẫu khác bị từ chối.
        let pipeline_fits = match t.samples {
            1 => !t.usage.contains(TargetUsage::TRANSIENT),
            4 => [SAMPLED, COPY_SRC, COPY_DST]
                .iter()
                .all(|&flag| !t.usage.contains(flag)),
            _ => false,
        };
        if is_draw && (!t.usage.contains(ATT) || t.format != env.surface.format || !pipeline_fits) {
            return fail(PlanErrorKind::AttachmentMismatch);
        }
        // K13 (thao tác): vẽ vào target nhiều mẫu thì xoá, bỏ, resolve; đoạn tiếp nối nạp, đoạn chưa cuối lưu, và attachment
        // bị cắt không `TRANSIENT`.
        let (loads, stores) = match p.work {
            PassWork::Segment(s) => (s.continues, !s.last),
            _ => (false, false),
        };
        if is_draw
            && t.samples != 1
            && ((p.load == Load::Load) != loads
                || (p.store == Store::Store) != stores
                || p.resolve_to.is_none()
                || ((loads || stores) && t.usage.contains(TargetUsage::TRANSIENT)))
        {
            return fail(PlanErrorKind::MultisampleMisuse);
        }
        // K16.
        let open = segment_before(i).filter(|(_, s)| !s.last);
        let joined = match (p.work, open) {
            (PassWork::Segment(s), Some((q, before))) => {
                s.continues
                    && p.load == Load::Load
                    && (q.target, q.resolve_to) == (p.target, p.resolve_to)
                    && before.layer == s.layer
                    && before.end == s.first
                    && s.first <= s.end
            }
            (PassWork::Segment(s), None) => !s.continues && s.first == 0,
            (_, Some((q, _))) => {
                let held = [Some(q.target), q.resolve_to];
                !held.contains(&Some(p.target))
                    && (p.resolve_to.is_none() || !held.contains(&p.resolve_to))
            }
            (_, None) => true,
        };
        if !joined {
            return fail(PlanErrorKind::SegmentMismatch);
        }
        // K14: pass 3D và chỉ nó có depth, và mô tả của depth đúng từng trường.
        let is_3d = matches!(p.work, PassWork::Scene3d(_));
        if p.depth.is_some() != is_3d {
            return fail(PlanErrorKind::DepthMismatch);
        }
        if let Some(d) = p.depth {
            let wanted = TargetDesc {
                size: t.size,
                format: TargetFormat::Depth32Float,
                samples: t.samples,
                usage: ATT,
            };
            if desc(d) != Some(wanted) {
                return fail(PlanErrorKind::DepthMismatch);
            }
        }
        if let PassWork::Copy {
            src,
            rect,
            dst_origin,
        } = p.work
        {
            let good = match desc(src) {
                Some(s) => {
                    let b = rect.pixel_box();
                    let within = |size: (u32, u32)| {
                        b.x0 >= 0
                            && b.y0 >= 0
                            && b.x0 < b.x1
                            && b.y0 < b.y1
                            && b.x1 <= i64::from(size.0)
                            && b.y1 <= i64::from(size.1)
                    };
                    s.usage.contains(COPY_SRC)
                        && t.usage.contains(COPY_DST)
                        && s.format == t.format
                        && s.samples == 1
                        && t.samples == 1
                        && within(s.size)
                        && i64::from(dst_origin.0) + b.x1 - b.x0 <= i64::from(t.size.0)
                        && i64::from(dst_origin.1) + b.y1 - b.y0 <= i64::from(t.size.1)
                }
                None => false,
            };
            if !good {
                return fail(PlanErrorKind::CopyMismatch);
            }
        }
        if p.reads
            .iter()
            .any(|&r| desc(r).is_none_or(|d| !d.usage.contains(SAMPLED)))
        {
            return fail(PlanErrorKind::NotSampled);
        }
    }
    if segment_before(passes.len()).is_some_and(|(_, s)| !s.last) {
        return Err(PlanError {
            kind: PlanErrorKind::SegmentMismatch,
            pass: None,
        });
    }
    let mut spans = Vec::new();
    for (id, decl) in decls.iter().enumerate() {
        let me = TargetRef::Transient(TargetId(id as u16));
        // Được ghi: có nội dung ngay sau một pass ghi hay resolve vào nó.
        let written = (0..passes.len()).any(|i| {
            (passes[i].target == me || passes[i].resolve_to == Some(me))
                && content_before(i + 1, me)
        });
        let read = passes.iter().any(|p| sources(p).contains(&me));
        // Target nhiều mẫu: được dùng khi có pass vẽ vào nó và resolve (mọi pass đã hợp lệ ở đây).
        let resolved_from = passes
            .iter()
            .any(|p| p.target == me && p.resolve_to.is_some());
        let used = if decl.desc.format == TargetFormat::Depth32Float {
            passes.iter().any(|p| p.depth == Some(me))
        } else if decl.desc.samples != 1 {
            resolved_from
        } else {
            written && read
        };
        if !used {
            return Err(PlanError {
                kind: PlanErrorKind::UnusedTransient,
                pass: None,
            });
        }
        let used: Vec<usize> = (0..passes.len())
            .filter(|&i| refs(&passes[i]).contains(&me))
            .collect();
        spans.push((used[0], used[used.len() - 1]));
    }
    // K15: hai id cùng ô không cùng sống ở pass nào.
    let alive = |id: usize, i: usize| spans[id].0 <= i && i <= spans[id].1;
    if (0..n).any(|a| {
        (0..a).any(|b| {
            decls[a].slot == decls[b].slot && (0..passes.len()).any(|i| alive(a, i) && alive(b, i))
        })
    }) {
        return Err(PlanError {
            kind: PlanErrorKind::AliasOverlap,
            pass: None,
        });
    }
    let peak = (0..passes.len())
        .map(|i| {
            spans
                .iter()
                .zip(decls)
                .filter(|((first, last), _)| *first <= i && i <= *last)
                .map(|(_, d)| d.desc.bytes())
                .sum::<u64>()
        })
        .max()
        .unwrap_or(0);
    Ok(Lifetimes {
        spans,
        peak_bytes: peak,
    })
}

fn random_ref(rng: &mut Rng, n: usize) -> TargetRef {
    match rng.below(4) {
        0 => TargetRef::Surface,
        1 => TargetRef::Persistent(TargetOwner::Scene),
        // Có thể là id chưa khai (K1).
        _ => TargetRef::Transient(TargetId(rng.below(n as u64 + 1) as u16)),
    }
}

fn random_rect(rng: &mut Rng) -> PixelRect {
    if rng.chance(60) {
        return PixelRect::full(SURFACE);
    }
    let x0 = rng.below(70) as i64 - 4;
    let y0 = rng.below(40) as i64 - 4;
    PixelRect::new(x0, y0, x0 + rng.below(70) as i64, y0 + rng.below(40) as i64)
}

fn random_origin(rng: &mut Rng) -> (u32, u32) {
    if rng.chance(70) {
        return (0, 0);
    }
    (rng.below(12) as u32, rng.below(12) as u32)
}

/// Lớp chính ở đường F bị cắt 0–3 lần (WP-BACKDROP 3.4), 30 % qua attachment 4 mẫu (một phần năm có `TRANSIENT`: K13).
fn push_random_cut(
    rng: &mut Rng,
    fx: &mut Fx,
    plan: &mut FramePlan,
    fmt: TargetFormat,
    reads: Vec<TargetRef>,
) {
    let attachment = rng.chance(30).then(|| {
        let mut d = TargetDesc::msaa(SURFACE, fmt);
        if rng.chance(20) {
            d.usage = d.usage.union(TargetUsage::TRANSIENT);
        }
        let slot = fx.lend(d);
        plan.declare(d, TargetKind::MsaaAttachment, slot)
            .expect("khai attachment")
    });
    let mut at = 0;
    let mut cuts = Vec::new();
    for _ in 0..rng.below(4) {
        at += rng.below(4) as u32;
        let (w, h) = (1 + rng.below(20) as u32, 1 + rng.below(12) as u32);
        let (x, y) = (rng.below(44) as i64, rng.below(20) as i64);
        let d = TargetDesc::backdrop_copy((w, h), fmt);
        let slot = fx.lend(d);
        let copy = plan
            .declare(d, TargetKind::EffectTransient, slot)
            .expect("khai bản chép");
        let rect = PixelRect::new(x, y, x + i64::from(w), y + i64::from(h));
        cuts.push(RootCut { at, rect, copy });
    }
    plan.root_cut(LayerIndex(0), BG, reads, SURFACE, attachment, &cuts);
}

/// Phá một trường của đoạn.
fn break_segment(rng: &mut Rng, pass: &mut PassDesc) {
    let PassWork::Segment(s) = &mut pass.work else {
        return;
    };
    match rng.below(6) {
        0 => s.continues = !s.continues,
        1 => s.last = !s.last,
        2 => s.first += 1,
        3 => s.end += 1,
        4 => s.layer = LayerIndex(1),
        _ => pass.load = Load::Clear(BG),
    }
}

/// Kế hoạch tuỳ ý (4.4 (1)): 65 % dựng hợp lệ (30 % trong số đó bị phá một trường), còn lại ngẫu nhiên hoàn
/// toàn; tổng cộng khoảng một nửa hợp lệ (số in ở dòng `MODEL plan arbitrary`). Mỗi khai báo sau khai báo đầu có
/// 10 % khai lại ô của một khai báo trước (`declare` nhận; `validate` kiểm K3 theo ô vật lý và K15). Kế hoạch dựng có `R` thì 30 % thêm một target chép từ `R` (cả đích hay vùng
/// con, `random_rect`) rồi được lớp chính lấy mẫu.
///
/// WP-MSAA b1: 15 % kịch bản có đích 8 B/px (mọi mô tả dựng theo nó; mô tả ngẫu nhiên đôi khi lệch định dạng);
/// kế hoạch dựng vẽ 30 % viewport qua attachment 4 mẫu (`Clear` + `Discard` + resolve, viewport cùng cỡ dùng
/// chung một attachment, 20 % có `TRANSIENT`; 10 % đích resolve có `TRANSIENT`, K6 từ chối); `R` 4 mẫu chỉ
/// `ATTACHMENT` ở 10 % kịch bản có `R`; mô tả ngẫu nhiên có `TRANSIENT`; phép phá thêm `Store` trên pass bất kỳ.
fn arbitrary_case(rng: &mut Rng) -> (Fx, FramePlan) {
    let mut fx = Fx::new();
    let fmt = if rng.chance(15) { WIDE } else { FMT };
    let other = if fmt == FMT { WIDE } else { FMT };
    let with_format = |d: TargetDesc, format: TargetFormat| TargetDesc { format, ..d };
    let mut scene_multisampled = false;
    if rng.chance(70) {
        let size = if rng.chance(85) { SURFACE } else { (32, 32) };
        let usage = if rng.chance(85) {
            ATT.union(SAMPLED).union(COPY_SRC)
        } else {
            ATT.union(SAMPLED)
        };
        let scene = if rng.chance(10) {
            desc(size, 4, ATT)
        } else {
            desc(size, 1, usage)
        };
        scene_multisampled = scene.samples > 1;
        fx.put_scene(with_format(scene, fmt));
        fx.scene_valid = rng.chance(50);
    }
    if rng.chance(25) {
        fx.surface = desc(SURFACE, 1, ATT);
    }
    fx.surface.format = fmt;
    let constructive = rng.chance(65);
    let n = rng.below(7) as usize;
    let mut plan = FramePlan::new();
    let sizes = [(8, 4), (5, 3), SURFACE];
    for k in 0..n {
        let d = if constructive {
            TargetDesc::viewport(rng.pick(&sizes), fmt)
        } else {
            let mut usage = TargetUsage::NONE;
            for (flag, p) in [
                (ATT, 85),
                (SAMPLED, 70),
                (COPY_SRC, 30),
                (COPY_DST, 30),
                (TargetUsage::TRANSIENT, 15),
            ] {
                if rng.chance(p) {
                    usage = usage.union(flag);
                }
            }
            let format = rng.pick(&[fmt, fmt, fmt, other]);
            with_format(
                desc(rng.pick(&sizes), rng.pick(&[1, 1, 1, 4]), usage),
                format,
            )
        };
        let slot = match if constructive { 3 } else { rng.below(20) } {
            0 => {
                fx.book
                    .acquire(d, TargetKind::Viewport, &mut FramePins::default())
                    .expect("cấp ô")
                    .slot
            }
            1 => PoolSlot(99),
            2 => fx.lend(TargetDesc { samples: 2, ..d }),
            _ => fx.lend(d),
        };
        // Hai id một ô (K15): khai lại ô và mô tả của một khai báo trước.
        let (d, slot) = if k > 0 && rng.chance(10) {
            let prev = plan.transients[rng.below(k as u64) as usize];
            (prev.desc, prev.slot)
        } else {
            (d, slot)
        };
        let got = plan.declare(d, TargetKind::Viewport, slot);
        assert_eq!(got, Ok(TargetId(k as u16)), "declare {k}");
    }
    if constructive {
        let mut unread: Vec<TargetRef> = Vec::new();
        // Attachment 4 mẫu theo cỡ: viewport cùng cỡ dùng lần lượt một attachment (WP-MSAA 3.3).
        let mut attachments: Vec<((u32, u32), TargetRef)> = Vec::new();
        for id in 0..n {
            let me = TargetRef::Transient(TargetId(id as u16));
            let reads: Vec<TargetRef> = unread.iter().copied().filter(|_| rng.chance(30)).collect();
            unread.retain(|r| !reads.contains(r));
            let size = plan.transients[id].desc.size;
            if rng.chance(30) {
                let shared = attachments.iter().find(|(s, _)| *s == size).map(|a| a.1);
                let msaa = match shared {
                    Some(msaa) => Some(msaa),
                    None => {
                        let mut d = TargetDesc::msaa(size, fmt);
                        if rng.chance(20) {
                            d.usage = d.usage.union(TargetUsage::TRANSIENT);
                        }
                        // Số mẫu ngoài {1, 4}: K6 nhận, K7 từ chối.
                        if rng.chance(10) {
                            d.samples = rng.pick(&[2, 8]);
                        }
                        let slot = fx.lend(d);
                        plan.declare(d, TargetKind::MsaaAttachment, slot)
                            .ok()
                            .map(TargetRef::Transient)
                    }
                };
                if let Some(msaa) = msaa {
                    // Đích resolve có `TRANSIENT` (K6 từ chối, msaab1-fix1): mô tả và ô mới khớp nhau để K11 vẫn qua.
                    if rng.chance(10) {
                        let old = plan.transients[id].desc;
                        let d = TargetDesc {
                            usage: old.usage.union(TargetUsage::TRANSIENT),
                            ..old
                        };
                        let slot = fx.lend(d);
                        plan.transients[id] = TransientDecl {
                            desc: d,
                            kind: TargetKind::Viewport,
                            slot,
                        };
                    }
                    attachments.push((size, msaa));
                    let mut pass = draw(msaa, Load::Clear(BG), reads);
                    pass.store = Store::Discard;
                    pass.resolve_to = Some(me);
                    plan.push(pass);
                    unread.push(me);
                    continue;
                }
            }
            plan.push(draw(me, Load::Clear(BG), reads));
            unread.push(me);
        }
        // Target chép từ `R` (cả đích hay vùng con) rồi được lớp chính lấy mẫu: vùng con là K2 ở lớp chính.
        if fx.book.persistent(TargetOwner::Scene).is_some() && rng.chance(30) {
            let d = with_format(desc(SURFACE, 1, ATT.union(SAMPLED).union(COPY_DST)), fmt);
            let slot = fx.lend(d);
            if let Ok(id) = plan.declare(d, TargetKind::Viewport, slot) {
                let me = TargetRef::Transient(id);
                let scene = TargetRef::Persistent(TargetOwner::Scene);
                plan.push(copy(scene, me, random_rect(rng)));
                unread.push(me);
            }
        }
        if scene_multisampled && rng.chance(60) {
            // `R` 4 mẫu: lớp chính vẽ vào `R`, bỏ nội dung, resolve vào surface. Nạp `R` còn nội dung qua K4 và bị
            // K13 từ chối; xoá thì hợp lệ.
            let load = if rng.chance(50) {
                Load::Load
            } else {
                Load::Clear(BG)
            };
            let mut pass = draw(TargetRef::Persistent(TargetOwner::Scene), load, unread);
            pass.store = Store::Discard;
            pass.resolve_to = Some(TargetRef::Surface);
            plan.push(pass);
        } else {
            let root = if fx.book.persistent(TargetOwner::Scene).is_some() && rng.chance(50) {
                PlanPath::Full
            } else {
                PlanPath::Direct
            };
            if root == PlanPath::Full && rng.chance(50) {
                push_random_cut(rng, &mut fx, &mut plan, fmt, unread);
            } else {
                plan.root(root, LayerIndex(0), BG, unread, SURFACE, None);
            }
        }
        if rng.chance(30) {
            let i = rng.below(plan.passes.len() as u64) as usize;
            let pass = &mut plan.passes[i];
            match rng.below(10) {
                _ if matches!(pass.work, PassWork::Segment(_)) && rng.chance(50) => {
                    break_segment(rng, pass);
                }
                9 => pass.resolve_to = None,
                8 => pass.store = Store::Store,
                0 => pass.load = Load::Load,
                1 => pass.store = Store::Discard,
                2 => pass.resolve_to = Some(random_ref(rng, n)),
                3 => pass.reads.push(random_ref(rng, n)),
                4 => pass.target = random_ref(rng, n),
                5 => {
                    let j = rng.below(plan.passes.len() as u64) as usize;
                    plan.passes.swap(i, j);
                }
                // Target tạm không lấy mẫu được (K9): ô mới khớp mô tả mới để K11 vẫn qua.
                7 if n > 0 => {
                    let id = rng.below(n as u64) as usize;
                    let d = TargetDesc {
                        usage: ATT.union(COPY_SRC),
                        ..plan.transients[id].desc
                    };
                    let slot = fx.lend(d);
                    plan.transients[id] = TransientDecl {
                        desc: d,
                        kind: TargetKind::Viewport,
                        slot,
                    };
                }
                _ => {
                    plan.passes.remove(i);
                }
            }
        }
    } else {
        for _ in 0..1 + rng.below(12) {
            let work = if rng.chance(75) {
                PassWork::Draw(LayerIndex(0))
            } else {
                PassWork::Copy {
                    src: random_ref(rng, n),
                    rect: random_rect(rng),
                    dst_origin: random_origin(rng),
                }
            };
            plan.push(PassDesc {
                target: random_ref(rng, n),
                load: if rng.chance(50) {
                    Load::Clear(BG)
                } else {
                    Load::Load
                },
                store: if rng.chance(80) {
                    Store::Store
                } else {
                    Store::Discard
                },
                resolve_to: rng.chance(15).then(|| random_ref(rng, n)),
                depth: None,
                region: PixelRect::full(SURFACE),
                reads: (0..rng.below(4)).map(|_| random_ref(rng, n)).collect(),
                work,
                group: PassGroup::Scene,
            });
        }
    }
    if rng.chance(30) {
        attach_random_depth(rng, &mut fx, &mut plan);
    }
    (fx, plan)
}

/// Gắn depth vào một pass của `plan` (WP-3D mục 6): đúng mô tả của đích vẽ, hoặc sai đúng một trường, hoặc là một target
/// bất kỳ; đôi khi thêm pass thứ hai dùng chung depth, hay một pass đọc depth.
fn attach_random_depth(rng: &mut Rng, fx: &mut Fx, plan: &mut FramePlan) {
    let passes = plan.passes.len() as u64;
    if passes == 0 {
        return;
    }
    let i = rng.below(passes) as usize;
    let target = match plan.passes[i].target {
        TargetRef::Surface => Some(fx.surface),
        TargetRef::Transient(id) => plan.transients.get(id.index()).map(|t| t.desc),
        TargetRef::Persistent(owner) => fx.book.persistent_desc(owner),
    };
    let Some(target) = target else {
        return;
    };
    // Pass có depth là pass 3D; đôi khi giữ loại cũ (K14 từ chối).
    if rng.below(12) > 0 {
        plan.passes[i].work = PassWork::Scene3d(LayerIndex(0));
    }
    let mut d = TargetDesc::depth(target.size, target.samples);
    match rng.below(12) {
        0 => d.usage = d.usage.union(SAMPLED),
        1 => d.size.0 += 1,
        2 => d.samples = if d.samples == 1 { 4 } else { 1 },
        3 => d.format = target.format,
        _ => {}
    }
    let slot = fx.lend(d);
    let Ok(id) = plan.declare(d, TargetKind::Depth, slot) else {
        return;
    };
    let depth = TargetRef::Transient(id);
    match rng.below(12) {
        // Khai mà không gắn: K10.
        0 => {}
        1 => plan.passes[i].depth = Some(random_ref(rng, plan.transients.len())),
        _ => plan.passes[i].depth = Some(depth),
    }
    let j = rng.below(passes) as usize;
    match rng.below(12) {
        0 => plan.passes[j].depth = Some(depth),
        1 => plan.passes[j].reads.push(depth),
        2 => plan.passes[j].target = depth,
        _ => {}
    }
}

const ALL_KINDS: [PlanErrorKind; 15] = [
    PlanErrorKind::UnknownTarget,
    PlanErrorKind::ReadBeforeWrite,
    PlanErrorKind::ReadWriteSame,
    PlanErrorKind::LoadWithoutContent,
    PlanErrorKind::SurfaceRead,
    PlanErrorKind::ResolveMismatch,
    PlanErrorKind::AttachmentMismatch,
    PlanErrorKind::CopyMismatch,
    PlanErrorKind::NotSampled,
    PlanErrorKind::UnusedTransient,
    PlanErrorKind::DeadTarget,
    PlanErrorKind::MultisampleMisuse,
    PlanErrorKind::DepthMismatch,
    PlanErrorKind::AliasOverlap,
    PlanErrorKind::SegmentMismatch,
];

#[test]
fn arbitrary_plans_match_the_reference_checker() {
    let mut valid = 0;
    let mut kinds = [0u32; 15];
    // Kế hoạch hợp lệ có lớp chính bị cắt, ở 1 mẫu và 4 mẫu (WP-BACKDROP 3.4).
    let mut cut_valid = [0u32; 2];
    // Kế hoạch hợp lệ có pass gắn depth 1 mẫu và 4 mẫu (WP-3D mục 6).
    let mut depth_valid = [0u32; 2];
    let (mut shared, mut partial) = (0u32, 0u32);
    // Kế hoạch hợp lệ có hai id chung một ô (khoảng sống rời, K15).
    let mut shared_valid = 0u32;
    // Kế hoạch hợp lệ có pass vẽ vào attachment 4 mẫu (WP-MSAA b1), và kế hoạch hợp lệ với đích 8 B/px.
    let (mut msaa_valid, mut wide_valid) = (0u32, 0u32);
    // Ca mà K7/K13/K6 từ chối (WP-MSAA b1): số mẫu ngoài {1, 4}, pass nhiều mẫu không resolve, nạp `R` 4 mẫu còn nội
    // dung, đích resolve có `TRANSIENT`; và kế hoạch hợp lệ resolve `R` 4 mẫu vào surface. Mỗi ca bị từ chối chỉ
    // được đếm khi CHÍNH pass mà `validate` báo (`PlanError.pass`) có nguyên nhân đó, và nguyên nhân ấy là duy nhất
    // trong các điều kiện của luật.
    let (mut odd_samples, mut unresolved, mut scene_load, mut scene_resolved) =
        (0u32, 0u32, 0u32, 0u32);
    let mut transient_resolve = 0u32;
    for seed in 0..SEEDS {
        let mut rng = Rng::new(seed);
        let (fx, plan) = arbitrary_case(&mut rng);
        let slots: Vec<PoolSlot> = plan.transients.iter().map(|t| t.slot).collect();
        let is_shared = (1..slots.len()).any(|i| slots[..i].contains(&slots[i]));
        shared += u32::from(is_shared);
        partial += u32::from(plan.passes.iter().any(|p| {
            matches!(p.work, PassWork::Copy { rect, .. } if matches!(p.target, TargetRef::Transient(_))
                && rect != PixelRect::full(SURFACE))
        }));
        let got = fx.check(&plan);
        let env = PlanEnv {
            surface: fx.surface,
            scene_valid: fx.scene_valid,
            pool: &fx.book,
            pins: &fx.pins,
        };
        assert_eq!(got, reference(&plan, &env), "seed {seed}: {plan:?}");
        let multisampled = plan.passes.iter().any(|p| {
            matches!(p.target, TargetRef::Transient(TargetId(id))
                if plan.transients.get(usize::from(id)).is_some_and(|t| t.desc.samples > 1))
        });
        let samples = |r: TargetRef| plan.desc(r, &env).map_or(1, |d| d.samples);
        let draws = || {
            plan.passes
                .iter()
                .filter(|p| matches!(p.work, PassWork::Draw(_)))
        };
        let to_scene = |p: &&PassDesc| p.target == TargetRef::Persistent(TargetOwner::Scene);
        // Pass `Draw` bị từ chối bằng luật `kind` (`PlanError.pass`), hoặc `None`.
        let rejected = |kind: PlanErrorKind| match &got {
            Err(e) if e.kind == kind => e
                .pass
                .and_then(|i| plan.passes.get(i))
                .filter(|p| matches!(p.work, PassWork::Draw(_))),
            _ => None,
        };
        // Pass không lấy mẫu target nhiều mẫu: lỗi K13 của nó là nửa thao tác, không phải nửa lấy mẫu.
        let samples_none = |p: &PassDesc| p.reads.iter().all(|&r| samples(r) == 1);
        // K7: số mẫu ngoài {1, 4} tự nó đủ để K7 từ chối, bất kể usage hay định dạng.
        odd_samples += u32::from(
            rejected(PlanErrorKind::AttachmentMismatch)
                .is_some_and(|p| ![1, 4].contains(&samples(p.target))),
        );
        // K13 thao tác: thiếu resolve tự nó đủ để từ chối.
        unresolved +=
            u32::from(rejected(PlanErrorKind::MultisampleMisuse).is_some_and(|p| {
                samples(p.target) > 1 && samples_none(p) && p.resolve_to.is_none()
            }));
        // K13 thao tác vào `R` 4 mẫu với `Discard` và resolve đúng: chỉ còn `Load` là nguyên nhân (K4 đã qua, nên `R`
        // có nội dung).
        scene_load += u32::from(rejected(PlanErrorKind::MultisampleMisuse).is_some_and(|p| {
            to_scene(&p)
                && samples(p.target) > 1
                && samples_none(p)
                && p.load == Load::Load
                && p.store == Store::Discard
                && p.resolve_to.is_some()
        }));
        // K6: mọi điều kiện khác của K6 đúng, chỉ `TRANSIENT` của đích resolve sai.
        transient_resolve += u32::from(rejected(PlanErrorKind::ResolveMismatch).is_some_and(|p| {
            let target = plan.desc(p.target, &env);
            let resolve = p.resolve_to.and_then(|r| plan.desc(r, &env));
            target.zip(resolve).is_some_and(|(t, r)| {
                t.samples > 1
                    && r.samples == 1
                    && r.size == t.size
                    && r.format == t.format
                    && r.usage.contains(ATT)
                    && r.usage.contains(TargetUsage::TRANSIENT)
            })
        }));
        scene_resolved += u32::from(
            got.is_ok()
                && draws()
                    .filter(to_scene)
                    .any(|p| samples(p.target) > 1 && p.resolve_to.is_some()),
        );
        match got {
            Ok(lifetimes) => {
                valid += 1;
                shared_valid += u32::from(is_shared);
                assert_eq!(plan.spans(), lifetimes.spans, "seed {seed}: spans");
                for p in plan.passes.iter().filter(|p| p.depth.is_some()) {
                    depth_valid[usize::from(samples(p.target) > 1)] += 1;
                }
                msaa_valid += u32::from(multisampled);
                if let Some(p) = plan
                    .passes
                    .iter()
                    .find(|p| matches!(p.work, PassWork::Segment(s) if s.continues))
                {
                    cut_valid[usize::from(samples(p.target) > 1)] += 1;
                }
                wide_valid += u32::from(fx.surface.format == WIDE);
            }
            Err(e) => kinds[ALL_KINDS.iter().position(|k| *k == e.kind).unwrap_or(0)] += 1,
        }
    }
    println!(
        "MODEL plan arbitrary seeds={SEEDS} valid={valid} by_kind={kinds:?} shared_slot={shared} \
         shared_valid={shared_valid} \
         partial_copy={partial} msaa_valid={msaa_valid} wide_valid={wide_valid} odd_samples={odd_samples} \
         unresolved={unresolved} scene_load={scene_load} scene_resolved={scene_resolved} \
         transient_resolve={transient_resolve} depth_valid={depth_valid:?} cut_valid={cut_valid:?}"
    );
    assert!(
        cut_valid.iter().all(|&count| count > 0),
        "thiếu kế hoạch hợp lệ bị cắt ở 1 mẫu hay 4 mẫu"
    );
    assert!(
        depth_valid.iter().all(|&count| count > 0),
        "thiếu kế hoạch hợp lệ có depth 1 mẫu hay 4 mẫu"
    );
    assert!(
        shared > 0 && shared_valid > 0 && partial > 0,
        "thiếu ca hai id một ô (bị từ chối hay hợp lệ) hay chép vùng con"
    );
    assert!(
        msaa_valid > 0 && wide_valid > 0,
        "thiếu kế hoạch hợp lệ có attachment 4 mẫu hay đích 8 B/px"
    );
    assert!(
        odd_samples > 0
            && unresolved > 0
            && scene_load > 0
            && scene_resolved > 0
            && transient_resolve > 0,
        "thiếu ca số mẫu lạ, pass nhiều mẫu không resolve, nạp R 4 mẫu, resolve R 4 mẫu, hay đích resolve có \
         TRANSIENT"
    );
    // Khoảng một nửa hợp lệ, và mọi luật đều có ca bị vi phạm.
    assert!(
        (SEEDS / 5..=SEEDS * 4 / 5).contains(&valid),
        "hợp lệ {valid}/{SEEDS}"
    );
    for (kind, count) in ALL_KINDS.iter().zip(kinds) {
        assert!(count > 0, "không ca nào vi phạm {kind:?}");
    }
}

/// Một khung từ cảnh (4.4 (2)): viewport cấp một tầng (lồng bị bỏ, cỡ 0 bị bỏ, như `draw.rs`), lớp chính theo
/// đường. Trả fixture, kế hoạch và số viewport được vẽ.
struct SceneCase {
    fx: Fx,
    plan: FramePlan,
    path: PlanPath,
    drawn: usize,
    scene_present: bool,
    /// Cỡ đích của từng pass vẽ, theo thứ tự (các viewport rồi lớp chính).
    sizes: Vec<(u32, u32)>,
    /// Target của từng viewport.
    targets: Vec<TargetRef>,
    /// Attachment 4 mẫu theo cỡ (WP-MSAA b5: cả khung 4 mẫu, pass cùng cỡ dùng chung), khai ở pass đầu tiên dùng nó như
    /// `draw.rs`; rỗng: khung 1 mẫu.
    attachments: Vec<((u32, u32), TargetId)>,
}

impl SceneCase {
    /// Attachment của pass vẽ cỡ `size`.
    fn attachment(&self, size: (u32, u32)) -> Option<TargetId> {
        self.attachments
            .iter()
            .find(|(s, _)| *s == size)
            .map(|(_, id)| *id)
    }

    /// Đỉnh byte tính thẳng: ở pass thứ `i`, mọi texture viewport đã vẽ (sống tới lớp chính) cộng mọi attachment có pass
    /// cùng cỡ ở cả hai phía của `i` (kể cả `i`).
    fn peak(&self) -> u64 {
        let textures = |i: usize| -> u64 {
            let drawn = &self.sizes[..self.drawn.min(i + 1)];
            drawn
                .iter()
                .map(|&s| TargetDesc::viewport(s, FMT).bytes())
                .sum()
        };
        let attachments = |i: usize| -> u64 {
            let alive =
                |s: &(u32, u32)| self.sizes[..=i].contains(s) && self.sizes[i..].contains(s);
            self.attachments
                .iter()
                .filter(|(s, _)| alive(s))
                .map(|(s, _)| TargetDesc::msaa(*s, FMT).bytes())
                .sum()
        };
        (0..self.sizes.len())
            .map(|i| textures(i) + attachments(i))
            .max()
            .unwrap_or(0)
    }
}

/// Attachment cỡ `size` của khung 4 mẫu: khai ở lần dùng đầu, các pass sau cùng cỡ dùng lại.
fn attach(
    fx: &mut Fx,
    plan: &mut FramePlan,
    attachments: &mut Vec<((u32, u32), TargetId)>,
    size: (u32, u32),
) -> TargetId {
    if let Some((_, id)) = attachments.iter().find(|(s, _)| *s == size) {
        return *id;
    }
    let desc = TargetDesc::msaa(size, FMT);
    let slot = fx.lend(desc);
    let id = plan
        .declare(desc, TargetKind::MsaaAttachment, slot)
        .expect("khai attachment");
    attachments.push((size, id));
    id
}

fn scene_case(rng: &mut Rng) -> SceneCase {
    let mut fx = Fx::new();
    let path = match rng.below(4) {
        0 => PlanPath::Direct,
        1 => PlanPath::Full,
        2 => PlanPath::Partial(PixelRect::new(
            rng.below(8) as i64,
            rng.below(8) as i64,
            9 + rng.below(50) as i64,
            9 + rng.below(20) as i64,
        )),
        _ => PlanPath::Cached,
    };
    let scene_present = path != PlanPath::Direct && rng.chance(90);
    if scene_present {
        fx.put_scene(TargetDesc::scene(SURFACE, FMT));
        fx.scene_valid = rng.chance(50);
        fx.pins.pin_scene();
    }
    let mut plan = FramePlan::new();
    let mut reads = Vec::new();
    let (mut sizes, mut attachments) = (Vec::new(), Vec::new());
    let msaa = rng.chance(40);
    // C không dựng lớp nào nên không có viewport.
    let count = if path == PlanPath::Cached {
        0
    } else {
        rng.below(21)
    };
    for v in 0..count {
        let size = if rng.chance(10) {
            (0, 1 + rng.below(30) as u32)
        } else if rng.chance(50) {
            // Cỡ lặp lại, gồm cả cỡ đích: dùng chung attachment.
            rng.pick(&[(8, 4), (5, 3), SURFACE])
        } else {
            (1 + rng.below(40) as u32, 1 + rng.below(40) as u32)
        };
        // Luật bỏ viewport (cỡ 0, lồng trong viewport) là của `draw.rs` (`viewport_placement`,
        // `allow_viewports`), không của kế hoạch: bộ sinh này không gọi `viewport` cho chúng, như `draw.rs`. Vị
        // trí (kể cả ngoài đích) không vào kế hoạch.
        if size.0 == 0 || size.1 == 0 {
            continue;
        }
        let desc = TargetDesc::viewport(size, FMT);
        let slot = fx.lend(desc);
        reads.push(
            plan.viewport(desc, slot, LayerIndex(v as u32 + 1), BG)
                .expect("khai viewport"),
        );
        sizes.push(size);
        if msaa {
            let id = attach(&mut fx, &mut plan, &mut attachments, size);
            plan.draw_last_through(id);
        }
    }
    let drawn = sizes.len();
    // C không có pass vẽ lớp chính nên không có attachment của nó.
    let attachment = if path == PlanPath::Cached {
        None
    } else {
        sizes.push(SURFACE);
        msaa.then(|| attach(&mut fx, &mut plan, &mut attachments, SURFACE))
    };
    let targets = reads.clone();
    plan.root(path, LayerIndex(0), BG, reads, SURFACE, attachment);
    SceneCase {
        fx,
        plan,
        path,
        drawn,
        scene_present,
        sizes,
        targets,
        attachments,
    }
}

impl SceneCase {
    fn env(&self) -> PlanEnv<'_> {
        PlanEnv {
            surface: self.fx.surface,
            scene_valid: self.fx.scene_valid,
            pool: &self.fx.book,
            pins: &self.fx.pins,
        }
    }
}

#[test]
fn scene_plans_are_valid_exactly_when_their_inputs_are() {
    let (mut msaa_direct, mut msaa_full, mut msaa_partial) = (0, 0, 0);
    let (mut msaa_viewports, mut shared, mut shared_with_root) = (0, 0, 0);
    for seed in 0..SEEDS {
        let mut rng = Rng::new(seed ^ 0x5CE7E);
        let case = scene_case(&mut rng);
        let got = case.plan.validate(&case.env());
        assert_eq!(got, reference(&case.plan, &case.env()), "seed {seed}");
        let passes = case.plan.passes();
        let draws = passes
            .iter()
            .filter(|p| matches!(p.work, PassWork::Draw(_)))
            .count();
        let root_draw = usize::from(case.path != PlanPath::Cached);
        assert_eq!(draws, case.drawn + root_draw, "seed {seed}: số pass Draw");
        // Pass con đứng trước pass cha: mọi pass `Viewport` trước pass `Scene` đầu tiên.
        let first_scene = passes
            .iter()
            .position(|p| p.group == PassGroup::Scene)
            .unwrap_or(passes.len());
        assert!(
            passes[first_scene..]
                .iter()
                .all(|p| p.group == PassGroup::Scene),
            "seed {seed}: pass viewport sau pass cảnh"
        );
        assert_eq!(first_scene, case.drawn, "seed {seed}");
        if case.path == PlanPath::Direct && case.drawn == 0 {
            assert_eq!(passes.len(), 1, "seed {seed}");
            assert_eq!(passes[0].load, Load::Clear(BG), "seed {seed}");
        }
        // Đích của pass lớp chính: vẽ thẳng và lưu, hoặc vào attachment, bỏ nội dung và resolve vào đích đó.
        if root_draw == 1 {
            let output = match case.path {
                PlanPath::Direct => TargetRef::Surface,
                _ => TargetRef::Persistent(TargetOwner::Scene),
            };
            // Như pass của lớp chính: mỗi viewport vẽ thẳng vào target của nó, hoặc qua attachment CÙNG CỠ.
            let outputs = case.targets.iter().copied().chain([output]);
            for ((pass, output), size) in passes.iter().zip(outputs).zip(&case.sizes) {
                let expected = match case.attachment(*size) {
                    Some(id) => (TargetRef::Transient(id), Store::Discard, Some(output)),
                    None => (output, Store::Store, None),
                };
                assert_eq!(
                    (pass.target, pass.store, pass.resolve_to),
                    expected,
                    "seed {seed}"
                );
            }
        }
        let samples = if case.attachments.is_empty() { 1 } else { 4 };
        assert_eq!(case.plan.root_samples(), samples, "seed {seed}");
        let expected = match case.path {
            _ if case.path != PlanPath::Direct && !case.scene_present => {
                Some((PlanErrorKind::DeadTarget, case.drawn))
            }
            PlanPath::Partial(_) if !case.fx.scene_valid || !case.attachments.is_empty() => {
                Some((PlanErrorKind::LoadWithoutContent, case.drawn))
            }
            PlanPath::Cached if !case.fx.scene_valid => Some((PlanErrorKind::ReadBeforeWrite, 0)),
            _ => None,
        };
        assert_eq!(
            got.as_ref().err().map(|e| (e.kind, e.pass)),
            expected.map(|(kind, pass)| (kind, Some(pass))),
            "seed {seed}"
        );
        if !case.attachments.is_empty() {
            let viewports = &case.sizes[..case.drawn];
            if got.is_ok() {
                msaa_viewports += u32::from(case.drawn > 0);
                shared += u32::from(case.attachments.len() < case.sizes.len());
                shared_with_root += u32::from(viewports.contains(&SURFACE));
            }
            match (case.path, got.is_ok()) {
                (PlanPath::Direct, true) => msaa_direct += 1,
                (PlanPath::Full, true) => msaa_full += 1,
                (PlanPath::Partial(_), false) => msaa_partial += 1,
                _ => {}
            }
        }
        if let Ok(lifetimes) = got {
            assert_eq!(lifetimes.peak_bytes(), case.peak(), "seed {seed}: đỉnh");
            for (size, id) in &case.attachments {
                let first = case.sizes.iter().position(|s| s == size);
                let last = case.sizes.iter().rposition(|s| s == size);
                assert_eq!(
                    lifetimes.span(*id),
                    first.zip(last),
                    "seed {seed}: khoảng sống attachment {size:?}"
                );
            }
            for (v, target) in case.targets.iter().enumerate() {
                let TargetRef::Transient(id) = *target else {
                    panic!("seed {seed}: target của viewport {v} là {target:?}");
                };
                assert_eq!(
                    lifetimes.span(id),
                    Some((v, case.drawn)),
                    "seed {seed}: khoảng sống viewport {v}"
                );
            }
        }
    }
    println!(
        "MODEL plan scene seeds={SEEDS} msaa_direct={msaa_direct} msaa_full={msaa_full} \
         msaa_partial_rejected={msaa_partial} msaa_viewports={msaa_viewports} shared={shared} \
         shared_with_root={shared_with_root}"
    );
    assert!(
        msaa_viewports > 100 && shared > 100 && shared_with_root > 100,
        "thiếu khung 4 mẫu có viewport, cỡ dùng chung, hay viewport cỡ đích"
    );
    assert!(
        msaa_direct > 0 && msaa_full > 0 && msaa_partial > 0,
        "thiếu lớp chính 4 mẫu ở D, F hay P"
    );
}

/// Mười phép phá của 4.4 (3), và phép 11 (review r1): khai lại ô của viewport đầu (`declare` nhận) và thêm pass ghi nó, đọc viewport đầu (K3 theo ô vật lý).
const BREAKS: [&str; 11] = [
    "đảo thứ tự con/cha",
    "Clear thành Load",
    "đọc chính mình",
    "xoá pass ghi",
    "Discard trước Load",
    "khai thừa",
    "Surface thành nguồn",
    "resolve_to với 1 mẫu",
    "ô chết",
    "Copy thiếu usage",
    "hai id một ô",
];

/// Áp phép phá `which` lên ca hợp lệ; trả lỗi mong đợi, hoặc `None` nếu phép không áp được cho ca này.
fn apply_break(case: &mut SceneCase, which: usize) -> Option<(PlanErrorKind, Option<usize>)> {
    let root = case.drawn; // chỉ số pass `Draw` của lớp chính (không có ở C)
    let has_root_draw = case.path != PlanPath::Cached;
    let plan = &mut case.plan;
    match which {
        0 if case.drawn > 0 && has_root_draw => {
            let pass = plan.passes.remove(root);
            plan.passes.insert(0, pass);
            Some((PlanErrorKind::ReadBeforeWrite, Some(0)))
        }
        1 if case.drawn > 0 => {
            let k = case.drawn - 1;
            plan.passes[k].load = Load::Load;
            Some((PlanErrorKind::LoadWithoutContent, Some(k)))
        }
        1 if case.path == PlanPath::Direct => {
            plan.passes[0].load = Load::Load;
            Some((PlanErrorKind::LoadWithoutContent, Some(0)))
        }
        2 if case.drawn > 0 => {
            let target = plan.passes[0].target;
            plan.passes[0].reads.push(target);
            Some((PlanErrorKind::ReadWriteSame, Some(0)))
        }
        3 if case.drawn > 0 => {
            plan.passes.remove(0);
            Some((PlanErrorKind::ReadBeforeWrite, Some(root - 1)))
        }
        4 if case.drawn > 0 => {
            let mut again = plan.passes[0].clone();
            plan.passes[0].store = Store::Discard;
            again.load = Load::Load;
            plan.passes.insert(1, again);
            Some((PlanErrorKind::LoadWithoutContent, Some(1)))
        }
        5 => {
            let slot = case.fx.lend(VP);
            let id = plan.declare(VP, TargetKind::Viewport, slot);
            let declared = case.drawn + case.attachments.len();
            assert_eq!(id, Ok(TargetId(declared as u16)), "khai thừa");
            Some((PlanErrorKind::UnusedTransient, None))
        }
        6 if has_root_draw => {
            plan.passes[root].reads.push(TargetRef::Surface);
            Some((PlanErrorKind::SurfaceRead, Some(root)))
        }
        6 => {
            plan.passes[0].work = PassWork::Copy {
                src: TargetRef::Surface,
                rect: PixelRect::full(SURFACE),
                dst_origin: (0, 0),
            };
            Some((PlanErrorKind::SurfaceRead, Some(0)))
        }
        // Pass 4 mẫu thì resolve của nó đúng: phép này chỉ áp cho pass 1 mẫu.
        7 if case.attachments.is_empty() => {
            plan.passes[0].resolve_to = Some(TargetRef::Surface);
            Some((PlanErrorKind::ResolveMismatch, Some(0)))
        }
        8 if case.drawn > 0 => {
            let dead = plan.transients[0].slot;
            let mut pins = FramePins::default();
            for decl in &plan.transients {
                if decl.slot != dead {
                    pins.insert(decl.slot);
                }
            }
            if case.fx.pins.scene() {
                pins.pin_scene();
            }
            case.fx.pins = pins;
            Some((PlanErrorKind::DeadTarget, Some(0)))
        }
        8 if case.path != PlanPath::Direct => {
            case.fx
                .book
                .drop_persistent(TargetOwner::Scene, &FramePins::EMPTY);
            Some((PlanErrorKind::DeadTarget, Some(0)))
        }
        9 if case.path != PlanPath::Direct => {
            // Sổ lệch: `R` bị thay dù khung đã pin nó (pool đúng thì hoãn, `Deferred`).
            case.fx.put_scene(desc(SURFACE, 1, ATT.union(SAMPLED)));
            Some((PlanErrorKind::CopyMismatch, Some(plan.passes.len() - 1)))
        }
        10 if case.drawn > 0 => {
            let first = plan.transients[0];
            let alias = plan.declare(first.desc, first.kind, first.slot);
            let alias = TargetRef::Transient(alias.expect("khai chung ô"));
            let mut pass = plan.passes[0].clone();
            pass.target = alias;
            pass.store = Store::Store;
            pass.resolve_to = None;
            pass.reads = vec![case.targets[0]];
            plan.passes.insert(1, pass);
            Some((PlanErrorKind::ReadWriteSame, Some(1)))
        }
        _ => None,
    }
}

#[test]
fn broken_scene_plans_are_rejected_with_the_right_rule() {
    let mut applied = [0u32; 11];
    for seed in 0..SEEDS {
        let mut rng = Rng::new(seed ^ 0xB4EA4);
        let mut case = scene_case(&mut rng);
        if case.plan.validate(&case.env()).is_err() {
            continue;
        }
        let first = rng.below(11) as usize;
        let Some((which, expected)) = (0..11)
            .map(|k| (first + k) % 11)
            .find_map(|which| apply_break(&mut case, which).map(|e| (which, e)))
        else {
            continue;
        };
        applied[which] += 1;
        let got = case.plan.validate(&case.env()).err();
        assert_eq!(
            got.map(|e| (e.kind, e.pass)),
            Some(expected),
            "seed {seed}: phép phá «{}»",
            BREAKS[which]
        );
        assert_eq!(
            case.plan.validate(&case.env()),
            reference(&case.plan, &case.env()),
            "seed {seed}"
        );
    }
    println!("MODEL plan breaks seeds={SEEDS} applied={applied:?}");
    for (name, count) in BREAKS.iter().zip(applied) {
        assert!(count >= 20, "phép phá «{name}» chỉ áp {count} lần");
    }
}

// ------------------------------------------------------------------------------- đo thời gian (a5)

/// Đo dựng + `validate` kế hoạch (ngân sách ADR 0015 6.2: ≤ 0,05 ms p95), chỉ bản release:
///
/// `cargo test -p macon-engine --release --locked --lib plan_build_time -- --ignored --nocapture`
///
/// Hai khung: khung 1.000 hình không viewport (kế hoạch 1 pass: hình không vào kế hoạch, chúng là instance của
/// lớp) và khung 15 viewport (16 pass, 15 target tạm). Ô pool cấp trước (không đo): `acquire` là việc của pool
/// hôm nay, không của kế hoạch. 10.000 lần đo sau 1.000 lần khởi động, mỗi lần một mẫu.
#[test]
#[ignore = "đo thời gian; chạy bản release với --ignored"]
fn plan_build_time() {
    const WARMUP: usize = 1_000;
    const ITERS: usize = 10_000;
    const BUDGET_NS: u128 = 50_000;
    if cfg!(debug_assertions) {
        println!("SKIPPED: plan_build_time chỉ đo bản release");
        return;
    }
    for (case, viewports) in [("frame_1000_shapes", 0u32), ("frame_15_viewports", 15)] {
        let mut fx = Fx::new();
        let descs: Vec<TargetDesc> = (0..viewports)
            .map(|i| TargetDesc::viewport((12 + i, 12), FMT))
            .collect();
        let slots: Vec<PoolSlot> = descs.iter().map(|d| fx.lend(*d)).collect();
        let mut samples = Vec::with_capacity(ITERS);
        let mut passes = 0;
        for i in 0..WARMUP + ITERS {
            let start = crate::time::Instant::now();
            let mut plan = FramePlan::new();
            let mut reads = Vec::new();
            for (v, (desc, slot)) in descs.iter().zip(&slots).enumerate() {
                reads.push(
                    plan.viewport(*desc, *slot, LayerIndex(v as u32 + 1), BG)
                        .expect("khai viewport"),
                );
            }
            plan.root(PlanPath::Direct, LayerIndex(0), BG, reads, SURFACE, None);
            let lifetimes = fx.check(&plan).expect("kế hoạch hợp lệ");
            std::hint::black_box((&plan, &lifetimes));
            let elapsed = start.elapsed().as_nanos();
            passes = plan.passes().len();
            if i >= WARMUP {
                samples.push(elapsed);
            }
        }
        samples.sort_unstable();
        let at = |q: usize| samples[(samples.len() * q / 100).min(samples.len() - 1)];
        let (p50, p95, max) = (at(50), at(95), samples[samples.len() - 1]);
        println!(
            "MEASURED rt1 plan_build case={case} viewports={viewports} passes={passes} iters={ITERS} \
             p50_ns={p50} p95_ns={p95} max_ns={max}"
        );
        assert!(
            p95 <= BUDGET_NS,
            "{case}: p95 {p95} ns vượt ngân sách {BUDGET_NS} ns"
        );
    }
}

/// Pass hiệu ứng luân phiên đọc/ghi một cặp target (ping-pong, WP-BLUR 3.5): hợp lệ, kể cả khi pass cuối ghi `cur` mà
/// không đọc nó; hai target sống tới pass đọc cuối. Đọc và ghi cùng một target trong một pass vẫn bị K3 chặn.
#[test]
fn plan_validate_effect_ping_pong() {
    let mut fx = Fx::new();
    let mut plan = FramePlan::new();
    let cur = fx.declare(&mut plan, VP);
    let other = fx.declare(&mut plan, VP);
    let effect = |target, source, slot| PassDesc {
        work: PassWork::Effect(EffectPass {
            kind: EffectPassKind::H,
            effect: StepPx::Blur { sigma: 1.0 },
            divisor: 1,
            uniform_slot: slot,
        }),
        group: PassGroup::Effect,
        ..draw(target, Load::Clear([0.0; 4]), vec![source])
    };
    plan.push(draw(cur, Load::Clear([0.0; 4]), vec![]));
    plan.push(effect(other, cur, 0));
    plan.push(effect(cur, other, 1));
    plan.push(effect(other, cur, 2));
    plan.push(effect(cur, other, 3));
    plan.push(draw(TargetRef::Surface, Load::Clear(BG), vec![cur]));
    let lifetimes = fx.check(&plan).expect("ping-pong hợp lệ");
    assert_eq!(lifetimes.span(TargetId(0)), Some((0, 5)));
    assert_eq!(lifetimes.span(TargetId(1)), Some((1, 4)));
    assert_eq!(lifetimes.peak_bytes(), 2 * VP.bytes());
    plan.passes[2].reads = vec![cur];
    assert_eq!(fx.check(&plan), err(PlanErrorKind::ReadWriteSame, 2));
}

/// Pass hiệu ứng là render pass: `validate` áp đúng các luật của pass vẽ. Đổi mọi pass `Draw` của kế hoạch tuỳ ý thành
/// `Effect` không đổi kết quả, và kết quả khớp bộ kiểm tham chiếu.
#[test]
fn effect_passes_follow_the_draw_rules() {
    let mut rejected = 0;
    for seed in 0..2_000 {
        let (fx, mut plan) = arbitrary_case(&mut Rng::new(seed));
        // Trừ K14: chỉ pass 3D có depth (`validate_rejects_mismatched_depth`).
        for pass in &mut plan.passes {
            pass.depth = None;
            if let PassWork::Scene3d(layer) = pass.work {
                pass.work = PassWork::Draw(layer);
            }
        }
        let before = fx.check(&plan);
        for pass in &mut plan.passes {
            if let PassWork::Draw(_) = pass.work {
                pass.work = PassWork::Effect(EffectPass {
                    kind: EffectPassKind::Merge,
                    effect: StepPx::Blur { sigma: 1.0 },
                    divisor: 1,
                    uniform_slot: 0,
                });
            }
        }
        let after = fx.check(&plan);
        assert_eq!(after, before, "seed {seed}");
        let env = PlanEnv {
            surface: fx.surface,
            scene_valid: fx.scene_valid,
            pool: &fx.book,
            pins: &fx.pins,
        };
        assert_eq!(after, reference(&plan, &env), "seed {seed}");
        rejected += usize::from(after.is_err());
    }
    assert!(rejected > 100, "{rejected}");
}
