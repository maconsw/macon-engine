//! Test của kế hoạch khung: từng luật K1–K11 (WP-RT1 3.3), khoảng sống và đỉnh, kế hoạch P/C theo `R`, và
//! bảng trạng thái một lần thử (4.3).

use super::*;
use crate::gpu::targets::book::{IdlePolicy, PoolBook, Quota};

/// Hạn mức không dùng: test kế hoạch không gắn cache cho sổ pool.
struct NoQuota;

impl Quota for NoQuota {
    fn quota(&self) -> u64 {
        0
    }
    fn try_reserve(&mut self, _: u64) -> bool {
        false
    }
    fn release(&mut self, _: u64) {}
    fn report(&mut self, _: u64, _: u64) {}
}

const SURFACE: (u32, u32) = (64, 32);
const BG: [f64; 4] = [0.0, 0.0, 0.0, 1.0];
const ATT: TargetUsage = TargetUsage::ATTACHMENT;
const SAMPLED: TargetUsage = TargetUsage::SAMPLED;
const COPY_SRC: TargetUsage = TargetUsage::COPY_SRC;
const COPY_DST: TargetUsage = TargetUsage::COPY_DST;

fn desc(size: (u32, u32), samples: u32, usage: TargetUsage) -> TargetDesc {
    TargetDesc {
        size,
        format: TargetFormat::Output,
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
        self.book
            .ensure_persistent(TargetOwner::Scene, TargetDesc::scene(SURFACE));
        self.scene_valid = valid;
        self
    }

    fn lend(&mut self, desc: TargetDesc) -> PoolSlot {
        self.book
            .acquire(desc, TargetKind::Viewport, &mut self.pins)
            .slot
    }

    /// Cấp ô và khai target tạm cho `desc`.
    fn declare(&mut self, plan: &mut FramePlan, desc: TargetDesc) -> TargetRef {
        let slot = self.lend(desc);
        TargetRef::Transient(plan.declare(desc, TargetKind::Viewport, slot))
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
        region: rect,
        reads: Vec::new(),
        work: PassWork::Copy { src, rect },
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

const VP: TargetDesc = TargetDesc::viewport((8, 4));
const VP2: TargetDesc = TargetDesc::viewport((5, 3));

#[test]
fn direct_frame_without_viewports_is_one_clear_pass_to_the_surface() {
    let fx = Fx::new();
    let mut plan = FramePlan::new();
    plan.root(PlanPath::Direct, LayerIndex(0), BG, Vec::new(), SURFACE);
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
    let ta = plan.viewport(VP, a, LayerIndex(1), BG);
    let tb = plan.viewport(VP2, b, LayerIndex(2), BG);
    plan.root(PlanPath::Direct, LayerIndex(0), BG, vec![ta, tb], SURFACE);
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
    plan.root(PlanPath::Cached, LayerIndex(0), BG, Vec::new(), SURFACE);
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
    // Đích 4 mẫu, resolve vào target 1 mẫu cùng cỡ: K6 nhận; K7 từ chối (pipeline 1 mẫu, chừa chỗ MSAA).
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
    assert_eq!(resolve_case(VP), Some(PlanErrorKind::AttachmentMismatch));
    // Khác cỡ, đích resolve nhiều mẫu, đích resolve không phải attachment.
    assert_eq!(
        resolve_case(TargetDesc::viewport((8, 5))),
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
        fx.book.ensure_persistent(TargetOwner::Scene, scene_desc);
        fx.scene_valid = true;
        fx.surface = surface;
        let mut plan = FramePlan::new();
        plan.push(copy(scene, TargetRef::Surface, rect));
        kind_of(fx.check(&plan))
    };
    let scene_desc = TargetDesc::scene(SURFACE);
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
        case(offscreen_surface(), TargetDesc::scene((32, 32)), full),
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
    plan.root(PlanPath::Direct, LayerIndex(0), BG, Vec::new(), SURFACE);
    let unused = Err(PlanError {
        kind: PlanErrorKind::UnusedTransient,
        pass: None,
    });
    assert_eq!(fx.check(&plan), unused);
    // Vẽ mà không ai đọc.
    let mut fx = Fx::new();
    let mut plan = FramePlan::new();
    let slot = fx.lend(VP);
    plan.viewport(VP, slot, LayerIndex(1), BG);
    plan.root(PlanPath::Direct, LayerIndex(0), BG, Vec::new(), SURFACE);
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
    let slot = fx.book.acquire(VP, TargetKind::Viewport, &mut other).slot;
    let mut plan = FramePlan::new();
    let t = plan.viewport(VP, slot, LayerIndex(1), BG);
    plan.root(PlanPath::Direct, LayerIndex(0), BG, vec![t], SURFACE);
    assert_eq!(fx.check(&plan), err(PlanErrorKind::DeadTarget, 0));
    // Khai sai mô tả so với ô.
    let mut fx = Fx::new();
    let slot = fx.lend(VP);
    let mut plan = FramePlan::new();
    let t = plan.viewport(VP2, slot, LayerIndex(1), BG);
    plan.root(PlanPath::Direct, LayerIndex(0), BG, vec![t], SURFACE);
    assert_eq!(fx.check(&plan), err(PlanErrorKind::DeadTarget, 0));
    // Ô không tồn tại.
    let fx = Fx::new();
    let mut plan = FramePlan::new();
    let t = plan.viewport(VP, PoolSlot(7), LayerIndex(1), BG);
    plan.root(PlanPath::Direct, LayerIndex(0), BG, vec![t], SURFACE);
    assert_eq!(fx.check(&plan), err(PlanErrorKind::DeadTarget, 0));
    // Ô bền: `R` không có trong sổ.
    let fx = Fx::new();
    let mut plan = FramePlan::new();
    plan.root(PlanPath::Full, LayerIndex(0), BG, Vec::new(), SURFACE);
    assert_eq!(fx.check(&plan), err(PlanErrorKind::DeadTarget, 0));
}

#[test]
fn partial_and_cached_plans_need_a_valid_scene() {
    let region = PixelRect::new(2, 2, 10, 6);
    for (path, invalid) in [
        (PlanPath::Partial(region), PlanErrorKind::LoadWithoutContent),
        (PlanPath::Cached, PlanErrorKind::ReadBeforeWrite),
    ] {
        let mut plan = FramePlan::new();
        plan.root(path, LayerIndex(0), BG, Vec::new(), SURFACE);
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
            rect: PixelRect::full(SURFACE)
        }
    );
    // C: chỉ một pass chép.
    let mut plan = FramePlan::new();
    plan.root(PlanPath::Cached, LayerIndex(0), BG, Vec::new(), SURFACE);
    assert_eq!(plan.passes().len(), 1);
    // F: ghi `R` bằng `Clear` nên hợp lệ cả khi `R` chưa có nội dung (RA-10).
    let mut fx = Fx::new().with_scene(false);
    let mut plan = FramePlan::new();
    let slot = fx.lend(VP);
    let t = plan.viewport(VP, slot, LayerIndex(1), BG);
    plan.root(PlanPath::Full, LayerIndex(0), BG, vec![t], SURFACE);
    assert_eq!(plan.passes()[1].target, scene);
    assert_eq!(plan.passes()[1].load, Load::Clear(BG));
    assert!(fx.check(&plan).is_ok());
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
