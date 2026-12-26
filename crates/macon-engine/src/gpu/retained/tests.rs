//! Test CPU của máy trạng thái `R` (`policy`; `changes/E-D3.md` mục 5.1): mỗi ô của bảng trạng thái ×
//! sự kiện (mục 4.1) và mỗi nhánh của bộ chọn (mục 4.2) viết tay; mô hình tham chiếu ngẫu nhiên độc lập
//! (≥ 3.000 chuỗi seed cố định) so sau MỖI bước; mỗi đột biến phải làm mô hình đỏ.

use super::policy::{
    Decision, FrameDamage, FrameInput, FrameOutcome, K_SCENE, MUTATION, Mutation, N_LARGE_STREAK,
    PathCaps, RESERVE_FIRST, RETRY_AFTER_FRAMES, SceneBudget, SceneEvent, SceneMachine,
};
use crate::gpu::samples::{SampleChoice, choose_samples, pass_samples};
use crate::gpu::targets::book::{
    FramePins, IdlePolicy, MSAA_SAMPLES, PoolBook, TargetDesc, TargetFormat,
};
use crate::graphics::msaa::Msaa;
use crate::profile::{DirectReason, RenderPath, SceneTargetState};
use crate::resource::ledger::EngineCache;
use crate::resource::{Accounting, ResourceBudget};

// --- Ngân sách giả --------------------------------------------------------------------------------

/// Một lời gọi vào ngân sách, theo thứ tự.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Call {
    Hard(u64, bool),
    Reserve(u64, bool),
    /// Thả texture `R`.
    Free,
    Release(u64),
    Evict,
}

/// Kịch bản cấp `R` của một khung: trả lời của trần cứng và sổ, trước và sau khi đuổi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Grant {
    hard1: bool,
    ledger1: bool,
    hard2: bool,
    ledger2: bool,
}

impl Grant {
    const YES: Self = Self {
        hard1: true,
        ledger1: true,
        hard2: true,
        ledger2: true,
    };
    const NO: Self = Self {
        hard1: false,
        ledger1: false,
        hard2: false,
        ledger2: false,
    };
}

/// Ngân sách giả: trả lời theo [`Grant`], đếm `held`/`min` như sổ cái, ghi thứ tự lời gọi. Mô phỏng cả
/// texture `R` của bộ thực thi (`live`: byte texture còn sống; tạo ở [`Fake::sync`] như
/// `Retained::sync_texture`, thả ở `drop_texture`) và ghi vi phạm đầu tiên của "sổ ≥ texture sống" (sau MỖI
/// lời gọi) hoặc "Vắng ⇒ không texture".
#[derive(Debug)]
struct Fake {
    grant: Grant,
    evicted: bool,
    held: u64,
    min: u64,
    live: u64,
    /// Số lần thả texture (độ phủ).
    frees: u64,
    log: Vec<Call>,
    violation: Option<String>,
}

impl Fake {
    fn new() -> Self {
        Self {
            grant: Grant::YES,
            evicted: false,
            held: 0,
            min: 0,
            live: 0,
            frees: 0,
            log: Vec::new(),
            violation: None,
        }
    }

    fn arm(&mut self, grant: Grant) {
        self.grant = grant;
        self.evicted = false;
        self.log.clear();
    }

    /// Bất biến sau mỗi lời gọi: sổ giữ không ít hơn byte texture còn sống.
    fn check(&mut self, after: Call) {
        if self.held < self.live && self.violation.is_none() {
            self.violation = Some(format!(
                "sau {after:?}: sổ giữ {} < texture sống {} (log {:?})",
                self.held, self.live, self.log
            ));
        }
    }

    /// Như `Retained::sync_texture` sau `select`: `R` vừa cấp (`bytes > 0`, chưa có texture) ⇒ tạo texture.
    /// `R` Vắng mà texture còn ⇒ vi phạm (đường thả không thả texture).
    fn sync(&mut self, bytes: u64) {
        if bytes > 0 && self.live == 0 {
            self.live = bytes;
        } else if bytes == 0 && self.live > 0 && self.violation.is_none() {
            self.violation = Some(format!("R Vắng mà texture {} byte còn sống", self.live));
        }
    }
}

impl SceneBudget for Fake {
    fn hard_fits(&mut self, bytes: u64) -> bool {
        let ok = if self.evicted {
            self.grant.hard2
        } else {
            self.grant.hard1
        };
        self.log.push(Call::Hard(bytes, ok));
        self.check(Call::Hard(bytes, ok));
        ok
    }

    fn reserve(&mut self, bytes: u64) -> bool {
        let ok = if self.evicted {
            self.grant.ledger2
        } else {
            self.grant.ledger1
        };
        self.log.push(Call::Reserve(bytes, ok));
        if ok {
            self.held += bytes;
            self.min = bytes;
        } else {
            self.min = 0;
        }
        self.check(Call::Reserve(bytes, ok));
        ok
    }

    fn release(&mut self, bytes: u64) {
        self.log.push(Call::Release(bytes));
        self.held = self.held.saturating_sub(bytes);
        self.min = 0;
        self.check(Call::Release(bytes));
    }

    fn drop_texture(&mut self) {
        self.log.push(Call::Free);
        self.frees += u64::from(self.live > 0);
        self.live = 0;
        self.check(Call::Free);
    }

    fn evict_idle(&mut self) {
        self.log.push(Call::Evict);
        self.evicted = true;
        self.check(Call::Evict);
    }
}

// --- Bộ dựng đầu vào ------------------------------------------------------------------------------

/// Định dạng đích của các test máy `R`: 4 byte mỗi pixel (`Rgba8UnormSrgb`).
const FMT: TargetFormat = TargetFormat::Output { bytes_per_pixel: 4 };
const SIZE: (u32, u32) = (8, 4);
const TOTAL: u64 = 32;
const BYTES: u64 = 8 * 4 * 4;

fn damage(px: u64) -> FrameDamage {
    FrameDamage {
        full: false,
        px,
        total: TOTAL,
    }
}

fn input(damage: FrameDamage) -> FrameInput {
    FrameInput {
        damage,
        samples: 1,
        caps: PathCaps {
            partial: true,
            copy_only: true,
        },
    }
}

/// Như [`input`], với pass lớp chính `samples` mẫu.
fn input_at(damage: FrameDamage, samples: u32) -> FrameInput {
    FrameInput {
        samples,
        ..input(damage)
    }
}

const SMALL: u64 = 2; // a = 1/16 < 25 %
const AT_T: u64 = 8; // a = 25 %: đúng ngưỡng là lớn

const CLEAN: FrameOutcome = FrameOutcome {
    scope_error: false,
    dropped: false,
};

/// Máy + ngân sách giả, cờ bật, cỡ cố định.
struct Harness {
    m: SceneMachine,
    f: Fake,
}

impl Harness {
    fn new() -> Self {
        Self {
            m: SceneMachine::new(FMT),
            f: Fake::new(),
        }
    }

    /// Một khung đủ: đầu khung, chọn, kết thúc. Trả quyết định.
    fn frame(&mut self, enabled: bool, input: FrameInput, outcome: FrameOutcome) -> Decision {
        self.frame_full(enabled, false, SIZE, input, Grant::YES, outcome)
    }

    fn frame_full(
        &mut self,
        enabled: bool,
        b: bool,
        size: (u32, u32),
        input: FrameInput,
        grant: Grant,
        outcome: FrameOutcome,
    ) -> Decision {
        self.f.arm(grant);
        self.m.begin_frame(enabled, b, size, &mut self.f);
        if b {
            self.m.ensure_for_scene_reads(false, &mut self.f);
            self.f.sync(self.m.bytes());
        }
        let d = self.m.select(input, &mut self.f);
        self.f.sync(self.m.bytes());
        self.m.finish(d, outcome, input.samples);
        d
    }

    /// Đưa máy tới trạng thái `state` (cờ bật, cỡ `SIZE`, chuỗi lớn 0).
    fn at(state: SceneTargetState) -> Self {
        let mut h = Self::new();
        match state {
            SceneTargetState::Absent => {
                h.frame_full(true, false, SIZE, input(damage(SMALL)), Grant::NO, CLEAN);
            }
            SceneTargetState::Stale => {
                h.frame(
                    true,
                    input(damage(SMALL)),
                    FrameOutcome {
                        scope_error: true,
                        dropped: false,
                    },
                );
            }
            SceneTargetState::Valid => {
                h.frame(true, input(damage(SMALL)), CLEAN);
            }
        }
        assert_eq!(h.m.state(), state);
        assert_eq!(h.m.streak(), 0);
        h
    }

    fn assert_absent(&self) {
        assert_eq!(self.m.state(), SceneTargetState::Absent);
        assert_eq!(self.m.bytes(), 0);
        assert_eq!(self.f.held, 0, "Vắng ⇒ sổ không giữ byte nào");
        assert_eq!(self.f.min, 0, "Vắng ⇒ sàn hạn mức 0");
        assert_eq!(self.f.live, 0, "Vắng ⇒ không texture");
        assert_eq!(self.f.violation, None);
    }
}

const STATES: [SceneTargetState; 3] = [
    SceneTargetState::Absent,
    SceneTargetState::Stale,
    SceneTargetState::Valid,
];

fn direct(reason: DirectReason) -> Decision {
    Decision {
        path: RenderPath::Direct,
        reason: Some(reason),
        copy: false,
    }
}

fn retained(path: RenderPath) -> Decision {
    Decision {
        path,
        reason: None,
        copy: true,
    }
}

// --- Bảng 4.1 -------------------------------------------------------------------------------------

#[test]
fn table_events_that_drop_the_target() {
    for event in [
        SceneEvent::FormatChanged,
        SceneEvent::DeviceLost,
        SceneEvent::QuotaBelow,
        SceneEvent::HardBudget,
        SceneEvent::LedgerChanged,
    ] {
        for state in STATES {
            let mut h = Harness::at(state);
            let held = h.f.held;
            h.f.arm(Grant::YES);
            h.m.event(event, &mut h.f);
            h.assert_absent();
            let expected: &[Call] = if held > 0 {
                &[Call::Free, Call::Release(BYTES)]
            } else {
                &[]
            };
            assert_eq!(h.f.log, expected, "{event:?} từ {state:?}");
        }
    }
}

#[test]
fn table_surface_lost_keeps_the_target() {
    for state in STATES {
        let mut h = Harness::at(state);
        let held = h.f.held;
        h.m.event(SceneEvent::SurfaceLost, &mut h.f);
        assert_eq!(h.m.state(), state);
        assert_eq!(h.f.held, held);
    }
}

/// Codex ed3a-r4 #1: mất device chốt Vắng. Từ mọi trạng thái, sau `DeviceLost`, khung ngay đó lẫn các khung
/// sau (ngân sách cấp hết, cờ bật, damage nhỏ hay lớn, cả khung đổi cỡ) đi D `Disabled`, KHÔNG hỏi ngân sách
/// (không `Hard`/`Reserve`), `R` Vắng, sổ 0 byte, `created` không tăng; phát lại sự kiện không đổi gì.
#[test]
fn table_device_lost_never_reallocates() {
    for state in STATES {
        let mut h = Harness::at(state);
        let created = h.m.counters().created;
        h.f.arm(Grant::YES);
        h.m.event(SceneEvent::DeviceLost, &mut h.f);
        h.assert_absent();
        assert!(h.m.device_lost());
        for (i, (size, px)) in [(SIZE, SMALL), (SIZE, TOTAL), ((4, 4), SMALL), ((4, 4), 0)]
            .into_iter()
            .enumerate()
        {
            let total = u64::from(size.0) * u64::from(size.1);
            let dmg = FrameDamage {
                full: false,
                px: px.min(total),
                total,
            };
            let d = h.frame_full(true, false, size, input(dmg), Grant::YES, CLEAN);
            assert_eq!(d, direct(DirectReason::Disabled), "từ {state:?}, khung {i}");
            assert!(
                h.f.log.is_empty(),
                "từ {state:?}, khung {i}: không hỏi ngân sách: {:?}",
                h.f.log
            );
            h.assert_absent();
            assert_eq!(h.m.counters().created, created, "từ {state:?}, khung {i}");
            h.f.arm(Grant::YES);
            h.m.event(SceneEvent::DeviceLost, &mut h.f);
            assert!(h.f.log.is_empty(), "phát lại DeviceLost khi Vắng");
        }
        // Sự kiện đầu lần thử không cần cỡ (lần thử trả sớm): vẫn Vắng.
        h.m.drop_if_unwanted(true, &mut h.f);
        h.assert_absent();
    }
}

/// `drop_if_unwanted` (sự kiện đầu lần thử, trước các đường trả sớm): cờ tắt ⇒ bỏ `R`; cờ bật ⇒ giữ; không
/// đếm khung, không xét đổi cỡ.
#[test]
fn table_attempt_events_drop_only_unwanted() {
    for state in STATES {
        let mut h = Harness::at(state);
        let held = h.f.held;
        h.f.arm(Grant::YES);
        h.m.drop_if_unwanted(true, &mut h.f);
        assert_eq!(h.m.state(), state, "cờ bật: giữ");
        assert_eq!(h.f.held, held);
        h.m.drop_if_unwanted(false, &mut h.f);
        h.assert_absent();
        let expected: &[Call] = if held > 0 {
            &[Call::Free, Call::Release(BYTES)]
        } else {
            &[]
        };
        assert_eq!(h.f.log, expected, "tắt cờ từ {state:?}");
    }
}

#[test]
fn table_resize_drops_and_goes_direct() {
    for state in STATES {
        let mut h = Harness::at(state);
        let d = h.frame_full(true, false, (4, 4), input(damage(SMALL)), Grant::YES, CLEAN);
        assert_eq!(d, direct(DirectReason::Resizing), "từ {state:?}");
        h.assert_absent();
        // Khung kế cùng cỡ mới: cấp và gieo.
        let d = h.frame_full(true, false, (4, 4), input(damage(SMALL)), Grant::YES, CLEAN);
        assert_eq!(d, retained(RenderPath::RetainedFull));
        assert_eq!(h.m.state(), SceneTargetState::Valid);
        assert_eq!(h.f.held, 4 * 4 * 4);
    }
}

#[test]
fn table_disable_without_scene_reads_drops() {
    for state in STATES {
        let mut h = Harness::at(state);
        let d = h.frame(false, input(damage(SMALL)), CLEAN);
        assert_eq!(d, direct(DirectReason::Disabled));
        h.assert_absent();
    }
}

#[test]
fn table_disable_with_recent_scene_reads_keeps() {
    for state in STATES {
        let mut h = Harness::at(state);
        h.f.arm(Grant::YES);
        h.m.begin_frame(false, true, SIZE, &mut h.f);
        assert_eq!(h.m.state(), state, "còn pass đọc cảnh: giữ");
        // Rồi K_SCENE khung không đọc cảnh: còn được muốn; khung thứ K_SCENE + 1 thì không.
        for _ in 0..K_SCENE {
            h.m.begin_frame(false, false, SIZE, &mut h.f);
        }
        assert_eq!(h.m.state(), state);
        h.m.begin_frame(false, false, SIZE, &mut h.f);
        h.assert_absent();
    }
}

#[test]
fn table_direct_frame_invalidates() {
    // Hợp lệ → D (chuỗi lớn) → Cũ.
    let mut h = Harness::at(SceneTargetState::Valid);
    for _ in 1..N_LARGE_STREAK {
        assert_eq!(
            h.frame(true, input(damage(AT_T)), CLEAN),
            retained(RenderPath::RetainedFull)
        );
    }
    assert_eq!(h.m.state(), SceneTargetState::Valid);
    let d = h.frame(true, input(damage(AT_T)), CLEAN);
    assert_eq!(d, direct(DirectReason::LargeDamageStreak));
    assert_eq!(h.m.state(), SceneTargetState::Stale);
    assert_eq!(h.f.held, BYTES, "D không bỏ R, chỉ làm Cũ");

    // Cũ → D → Cũ.
    let mut h = Harness::at(SceneTargetState::Valid);
    for i in 1..N_LARGE_STREAK {
        let dropped = i + 1 == N_LARGE_STREAK;
        h.frame(
            true,
            input(damage(AT_T)),
            FrameOutcome {
                scope_error: false,
                dropped,
            },
        );
    }
    assert_eq!(h.m.state(), SceneTargetState::Stale);
    assert_eq!(
        h.frame(true, input(FrameDamage::full(TOTAL)), CLEAN),
        direct(DirectReason::LargeDamageStreak)
    );
    assert_eq!(h.m.state(), SceneTargetState::Stale);

    // Vắng → D → Vắng.
    let mut h = Harness::at(SceneTargetState::Absent);
    for _ in 1..N_LARGE_STREAK {
        h.frame_full(true, false, SIZE, input(damage(AT_T)), Grant::NO, CLEAN);
    }
    let d = h.frame_full(true, false, SIZE, input(damage(AT_T)), Grant::YES, CLEAN);
    assert_eq!(d, direct(DirectReason::LargeDamageStreak));
    h.assert_absent();
}

#[test]
fn table_denied_allocation_counts_and_stays_absent() {
    let mut h = Harness::new();
    let d = h.frame_full(true, false, SIZE, input(damage(SMALL)), Grant::NO, CLEAN);
    assert_eq!(d, direct(DirectReason::NoBudget));
    h.assert_absent();
    assert_eq!(h.m.counters().direct_no_budget, 1);
    // Trần cứng từ chối ⇒ không hỏi sổ; đuổi rồi hỏi lại một lần.
    assert_eq!(
        h.f.log,
        [
            Call::Hard(BYTES, false),
            Call::Evict,
            Call::Hard(BYTES, false)
        ]
    );
    // Sổ từ chối (trần cứng đồng ý) ⇒ sàn về 0, không giữ byte.
    let g = Grant {
        hard1: true,
        ledger1: false,
        hard2: true,
        ledger2: false,
    };
    h.frame_full(true, false, SIZE, input(damage(SMALL)), g, CLEAN);
    h.assert_absent();
    assert_eq!(h.m.counters().direct_no_budget, 2);
    assert_eq!(
        h.f.log,
        [
            Call::Hard(BYTES, true),
            Call::Reserve(BYTES, false),
            Call::Evict,
            Call::Hard(BYTES, true),
            Call::Reserve(BYTES, false),
        ]
    );
}

#[test]
fn table_retry_after_evict_grants() {
    let mut h = Harness::new();
    let g = Grant {
        hard1: false,
        ledger1: true,
        hard2: true,
        ledger2: true,
    };
    let d = h.frame_full(true, false, SIZE, input(damage(SMALL)), g, CLEAN);
    assert_eq!(d, retained(RenderPath::RetainedFull));
    assert_eq!(
        h.f.log,
        [
            Call::Hard(BYTES, false),
            Call::Evict,
            Call::Hard(BYTES, true),
            Call::Reserve(BYTES, true),
        ]
    );
    assert_eq!((h.f.held, h.f.min), (BYTES, BYTES));
    assert_eq!(h.m.counters().created, 1);
}

#[test]
fn table_full_frame_validates() {
    for state in STATES {
        let mut h = Harness::at(state);
        let d = h.frame(true, input(FrameDamage::full(TOTAL)), CLEAN);
        assert_eq!(d, retained(RenderPath::RetainedFull), "từ {state:?}");
        assert_eq!(h.m.state(), SceneTargetState::Valid);
        assert_eq!((h.f.held, h.f.min), (BYTES, BYTES));
    }
}

#[test]
fn table_partial_and_copy_only_keep_valid() {
    let mut h = Harness::at(SceneTargetState::Valid);
    assert_eq!(
        h.frame(true, input(damage(SMALL)), CLEAN),
        retained(RenderPath::RetainedPartial)
    );
    assert_eq!(h.m.state(), SceneTargetState::Valid);
    assert_eq!(
        h.frame(true, input(damage(0)), CLEAN),
        retained(RenderPath::RetainedCopyOnly)
    );
    assert_eq!(h.m.state(), SceneTargetState::Valid);
}

#[test]
fn table_scope_error_and_dropped_invalidate() {
    for outcome in [
        FrameOutcome {
            scope_error: true,
            dropped: false,
        },
        FrameOutcome {
            scope_error: false,
            dropped: true,
        },
    ] {
        for state in [SceneTargetState::Stale, SceneTargetState::Valid] {
            let mut h = Harness::at(state);
            let d = h.frame(true, input(damage(SMALL)), outcome);
            assert!(d.writes_scene());
            assert_eq!(
                h.m.state(),
                SceneTargetState::Stale,
                "{outcome:?} từ {state:?}"
            );
            // Khung kế: Cũ ⇒ F (không P).
            let d = h.frame(true, input(damage(SMALL)), CLEAN);
            assert_eq!(d, retained(RenderPath::RetainedFull));
            assert_eq!(h.m.state(), SceneTargetState::Valid);
        }
    }
}

/// Lỗi cấp `R` (Codex ed3a-r1 #3): lỗi scope ở lần thử VỪA cấp `R` ⇒ thả `R`, trả sổ (Vắng); rồi
/// `RETRY_AFTER_FRAMES` khung muốn cấp đi D `NoBudget` (không gọi ngân sách), khung sau đó cấp lại. Lỗi ở
/// lần thử ghi vào `R` đã có ⇒ Cũ (giữ `R`), như ADR.
#[test]
fn table_allocation_failure_drops_and_waits() {
    let scope_error = FrameOutcome {
        scope_error: true,
        dropped: false,
    };
    let mut h = Harness::new();
    h.m.budget_key((1, 1));
    let d = h.frame(true, input(damage(SMALL)), scope_error);
    assert_eq!(d, retained(RenderPath::RetainedFull));
    assert_eq!(h.m.state(), SceneTargetState::Stale);
    h.f.arm(Grant::YES);
    h.m.end_attempt(true, &mut h.f);
    assert_eq!(h.f.log, [Call::Free, Call::Release(BYTES)]);
    h.assert_absent();
    for n in 1..=u64::from(RETRY_AFTER_FRAMES) {
        let d = h.frame(true, input(damage(SMALL)), CLEAN);
        assert_eq!(d, direct(DirectReason::NoBudget), "khung chờ {n}");
        assert!(h.f.log.is_empty(), "khung chờ không hỏi ngân sách");
        h.m.end_attempt(false, &mut h.f);
        h.assert_absent();
        assert_eq!(h.m.counters().direct_no_budget, n);
    }
    let d = h.frame(true, input(damage(SMALL)), CLEAN);
    assert_eq!(d, retained(RenderPath::RetainedFull));
    h.m.end_attempt(false, &mut h.f);
    assert_eq!(h.m.state(), SceneTargetState::Valid);
    assert_eq!(h.m.counters().created, 2);
    // Lỗi ở lần thử ghi vào `R` đã có: Cũ, không thả.
    h.frame(true, input(damage(SMALL)), scope_error);
    h.f.arm(Grant::YES);
    h.m.end_attempt(true, &mut h.f);
    assert!(h.f.log.is_empty());
    assert_eq!(h.m.state(), SceneTargetState::Stale);
}

/// Sau lỗi cấp `R`, `ResourceBudget` đổi ⇒ hết chờ: khung kế cấp lại ngay.
#[test]
fn table_budget_change_ends_the_wait() {
    let mut h = Harness::new();
    h.m.budget_key((1, 1));
    h.frame(
        true,
        input(damage(SMALL)),
        FrameOutcome {
            scope_error: true,
            dropped: false,
        },
    );
    h.m.end_attempt(true, &mut h.f);
    h.assert_absent();
    h.m.budget_key((1, 1));
    assert_eq!(
        h.frame(true, input(damage(SMALL)), CLEAN),
        direct(DirectReason::NoBudget)
    );
    h.m.budget_key((2, 1));
    assert_eq!(
        h.frame(true, input(damage(SMALL)), CLEAN),
        retained(RenderPath::RetainedFull)
    );
}

/// Codex ed3a-r2: MỌI đường thả `R` (năm sự kiện bỏ `R`, đổi cỡ, tắt cờ, lỗi cấp `R`) thả texture RỒI mới
/// trả byte về sổ; sổ không nhỏ hơn byte texture còn sống ở lời gọi nào.
#[test]
fn table_every_drop_frees_the_texture_before_release() {
    type Path = fn(&mut Harness);
    let paths: [(&str, Path); 8] = [
        ("DeviceLost", |h| {
            h.m.event(SceneEvent::DeviceLost, &mut h.f)
        }),
        ("FormatChanged", |h| {
            h.m.event(SceneEvent::FormatChanged, &mut h.f)
        }),
        ("QuotaBelow", |h| {
            h.m.event(SceneEvent::QuotaBelow, &mut h.f)
        }),
        ("HardBudget", |h| {
            h.m.event(SceneEvent::HardBudget, &mut h.f)
        }),
        ("LedgerChanged", |h| {
            h.m.event(SceneEvent::LedgerChanged, &mut h.f)
        }),
        ("đổi cỡ", |h| {
            h.m.begin_frame(true, false, (4, 4), &mut h.f)
        }),
        ("tắt cờ", |h| {
            h.m.begin_frame(false, false, SIZE, &mut h.f)
        }),
        ("lỗi cấp R", |h| h.m.end_attempt(true, &mut h.f)),
    ];
    for (name, path) in paths {
        let mut h = Harness::new();
        // Khung vừa cấp `R` (lần thử chưa kết thúc: lỗi scope lúc này là lỗi cấp `R`).
        h.frame(true, input(damage(SMALL)), CLEAN);
        assert_eq!((h.f.held, h.f.live), (BYTES, BYTES), "{name}");
        h.f.arm(Grant::YES);
        path(&mut h);
        assert_eq!(h.f.log, [Call::Free, Call::Release(BYTES)], "{name}");
        h.assert_absent();
    }
}

#[test]
fn table_counters_and_streak_reset() {
    let mut h = Harness::new();
    h.frame(true, input(damage(SMALL)), CLEAN); // cấp + F
    h.frame(true, input(damage(SMALL)), CLEAN); // P
    h.frame(true, input(damage(AT_T)), CLEAN); // F, chuỗi 1
    assert_eq!(h.m.streak(), 1);
    h.frame(true, input(damage(AT_T - 1)), CLEAN); // P, chuỗi 0
    assert_eq!(h.m.streak(), 0);
    let c = h.m.counters();
    assert_eq!(
        (c.created, c.seeds, c.copies, c.direct_no_budget),
        (1, 2, 4, 0)
    );
}

// --- Bộ chọn 4.2 ----------------------------------------------------------------------------------

#[test]
fn selector_branches() {
    // Cờ tắt, không đọc cảnh ⇒ D Disabled (không chạm ngân sách).
    let mut h = Harness::new();
    assert_eq!(
        h.frame(false, input(damage(SMALL)), CLEAN),
        direct(DirectReason::Disabled)
    );
    assert!(h.f.log.is_empty());

    // Cũ ⇒ F dù damage nhỏ.
    let mut h = Harness::at(SceneTargetState::Stale);
    assert_eq!(
        h.frame(true, input(damage(SMALL)), CLEAN),
        retained(RenderPath::RetainedFull)
    );

    // Cờ tắt mà có đọc cảnh (Hợp lệ) ⇒ F; mọi damage > 0 thành toàn khung.
    let mut h = Harness::at(SceneTargetState::Valid);
    let d = h.frame_full(false, true, SIZE, input(damage(SMALL)), Grant::YES, CLEAN);
    assert_eq!(d, retained(RenderPath::RetainedFull));
    assert_eq!(h.m.streak(), 1, "b ∧ a > 0 ⇒ a = 1");

    // Đọc cảnh và chuỗi lớn tới N: không đi D.
    let mut h = Harness::at(SceneTargetState::Valid);
    for _ in 0..N_LARGE_STREAK + 2 {
        let d = h.frame_full(true, true, SIZE, input(damage(SMALL)), Grant::YES, CLEAN);
        assert_eq!(d, retained(RenderPath::RetainedFull));
    }

    // Damage rỗng: C khi có năng lực, không thì F.
    let mut h = Harness::at(SceneTargetState::Valid);
    let mut no_copy = input(damage(0));
    no_copy.caps.copy_only = false;
    assert_eq!(
        h.frame(true, no_copy, CLEAN),
        retained(RenderPath::RetainedFull)
    );

    // Lớp chính 4 mẫu ⇒ F dù `R` cũng ở 4 mẫu (I-9); không có năng lực P ⇒ F.
    let mut h = Harness::at(SceneTargetState::Valid);
    for _ in 0..3 {
        assert_eq!(
            h.frame(true, input_at(damage(SMALL), MSAA_SAMPLES), CLEAN),
            retained(RenderPath::RetainedFull)
        );
    }
    let mut h = Harness::at(SceneTargetState::Valid);
    let mut no_partial = input(damage(SMALL));
    no_partial.caps.partial = false;
    assert_eq!(
        h.frame(true, no_partial, CLEAN),
        retained(RenderPath::RetainedFull)
    );

    // Ngưỡng: px · 100 ≥ 25 · total là lớn (F), dưới một pixel là nhỏ (P).
    let mut h = Harness::at(SceneTargetState::Valid);
    assert_eq!(
        h.frame(true, input(damage(AT_T)), CLEAN),
        retained(RenderPath::RetainedFull)
    );
    assert_eq!(
        h.frame(true, input(damage(AT_T - 1)), CLEAN),
        retained(RenderPath::RetainedPartial)
    );

    // E-D3a: năng lực mặc định (không P, không C) ⇒ mọi khung có `R` đi F.
    let mut h = Harness::at(SceneTargetState::Valid);
    for px in [0, SMALL, AT_T, TOTAL] {
        let d = h.frame(
            true,
            FrameInput {
                damage: damage(px),
                samples: 1,
                caps: PathCaps::default(),
            },
            CLEAN,
        );
        assert_eq!(d, retained(RenderPath::RetainedFull), "px = {px}");
    }
}

/// I-10: `R` vẽ ở số mẫu khác số mẫu của khung thì không được dùng lại pixel nào: khung đi F dù damage nhỏ (không P) hay
/// rỗng (không C), ở cả hai chiều; texture `R` giữ nguyên. Vẽ lại xong thì P, C lại được dùng như thường, và khung không
/// đổi số mẫu không bao giờ phải vẽ lại vì luật này.
#[test]
fn a_sample_change_never_reuses_the_scene_content() {
    for (before, after) in [(MSAA_SAMPLES, 1), (1, MSAA_SAMPLES)] {
        for px in [SMALL, 0] {
            let what = format!("{before} → {after} mẫu, damage {px}");
            let mut h = Harness::new();
            h.frame(true, input_at(damage(SMALL), before), CLEAN);
            assert_eq!(h.m.state(), SceneTargetState::Valid, "{what}");
            // Không đổi số mẫu: C được dùng lại ảnh ở cả 1 lẫn 4 mẫu.
            assert_eq!(
                h.frame(true, input_at(damage(0), before), CLEAN),
                retained(RenderPath::RetainedCopyOnly),
                "{what}: chưa đổi"
            );
            let d = h.frame(true, input_at(damage(px), after), CLEAN);
            assert_eq!(d, retained(RenderPath::RetainedFull), "{what}");
            assert_eq!(h.m.counters().created, 1, "{what}: giữ texture R");
            assert_eq!((h.f.held, h.f.live), (BYTES, BYTES), "{what}");
            // `R` nay ở `after`: damage rỗng đi C; damage nhỏ đi P chỉ ở 1 mẫu (I-9).
            assert_eq!(
                h.frame(true, input_at(damage(0), after), CLEAN),
                retained(RenderPath::RetainedCopyOnly),
                "{what}: đã vẽ lại"
            );
            let path = match after {
                1 => RenderPath::RetainedPartial,
                _ => RenderPath::RetainedFull,
            };
            assert_eq!(
                h.frame(true, input_at(damage(SMALL), after), CLEAN),
                retained(path),
                "{what}: đã vẽ lại"
            );
        }
    }
}

/// Số mẫu của nội dung `R` là số mẫu đã ENCODE, không phải số mẫu bộ chọn nhận: kế hoạch lùi có thể vẽ lớp chính 1 mẫu
/// trong khung xin 4 mẫu.
#[test]
fn the_scene_remembers_the_samples_it_was_drawn_with() {
    let mut h = Harness::new();
    h.frame(true, input_at(damage(SMALL), MSAA_SAMPLES), CLEAN);
    h.f.arm(Grant::YES);
    h.m.begin_frame(true, false, SIZE, &mut h.f);
    let d = h.m.select(input_at(damage(SMALL), MSAA_SAMPLES), &mut h.f);
    h.f.sync(h.m.bytes());
    h.m.finish(d, CLEAN, 1);
    assert_eq!(
        h.frame(true, input_at(damage(0), 1), CLEAN),
        retained(RenderPath::RetainedCopyOnly)
    );
}

/// I-9 đọc theo số mẫu HIỆU LỰC của pass lớp chính: cấu hình 4 mẫu, ba khung damage nhỏ liên tiếp, ngân sách cho nhánh N1
/// rồi N4, N4 (`choose_samples` thật). F (4 mẫu), F (1 mẫu nhưng `R` còn ở 4 mẫu, I-10), rồi P (1 mẫu, `R` đã ở 1 mẫu).
#[test]
fn a_degraded_root_pass_may_take_the_partial_path() {
    let book = PoolBook::<EngineCache>::new(IdlePolicy::ADR);
    let attachment = TargetDesc::msaa(SIZE, FMT);
    let effective = |max_gpu: u64| {
        let acct = Accounting {
            budget: ResourceBudget::new(max_gpu, u64::MAX),
            ..Accounting::default()
        };
        choose_samples(&acct, &book, &FramePins::EMPTY, 0, 0, &[attachment], false)
            .samples(MSAA_SAMPLES)
    };
    let mut h = Harness::new();
    // `R` đã Hợp lệ ở 4 mẫu, để khung đầu của ba khung đi F chỉ vì I-9.
    h.frame(true, input_at(damage(SMALL), MSAA_SAMPLES), CLEAN);
    let enough = attachment.bytes();
    let paths = [enough, enough - 1, enough - 1].map(|max_gpu| {
        let input = input_at(damage(SMALL), effective(max_gpu));
        h.frame(true, input, CLEAN).path
    });
    assert_eq!(
        paths,
        [
            RenderPath::RetainedFull,
            RenderPath::RetainedFull,
            RenderPath::RetainedPartial
        ]
    );
}

/// Nơi có path trong khung (WP-PATH 3.10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PathAt {
    /// Lớp chính có lượt path.
    Root,
    /// Chỉ nội dung viewport có path; lớp chính không có.
    ChildOnly,
    /// Không lớp nào có path.
    Nowhere,
}

/// Đường của khung damage nhỏ khi `R` Hợp lệ đã vẽ ở `content` mẫu và pass lớp chính vẽ ở `root` mẫu, năng lực P và C
/// giả bật.
fn path_after(content: u32, root: u32) -> RenderPath {
    let mut h = Harness::new();
    h.frame(true, input_at(damage(SMALL), content), CLEAN);
    assert_eq!(h.m.state(), SceneTargetState::Valid);
    h.frame(true, input_at(damage(SMALL), root), CLEAN).path
}

/// Bảng của WP-PATH 3.10: số mẫu của pass lớp chính (hàm thuần `pass_samples`, cùng hàm `draw.rs` dùng) theo cấu hình,
/// nơi có path và nhánh N1, N2, N4 (N3 thả `R`, không có gì để chọn); đường của `R` theo đúng số đó, không theo cấu hình
/// hay "khung có path". Cột số mẫu viết tay; đường suy từ nó: 4 mẫu ⇒ F; 1 mẫu ⇒ P khi `R` đã vẽ ở 1 mẫu, F khi `R` còn ở
/// 4 mẫu (I-10).
#[test]
fn root_samples_decide_the_retained_path() {
    use PathAt::{ChildOnly, Nowhere, Root};
    use SampleChoice::{Keep, ReleaseIdle, Single};
    let rows: [(Msaa, PathAt, SampleChoice, u32); 18] = [
        (Msaa::X4, Root, Keep, 4),
        (Msaa::X4, Root, ReleaseIdle, 4),
        (Msaa::X4, ChildOnly, Keep, 4),
        (Msaa::X4, Nowhere, ReleaseIdle, 4),
        (Msaa::X4, Root, Single, 1),
        (Msaa::X4, ChildOnly, Single, 1),
        (Msaa::X4, Nowhere, Single, 1),
        (Msaa::Auto, Root, Keep, 4),
        (Msaa::Auto, Root, ReleaseIdle, 4),
        (Msaa::Auto, Root, Single, 1),
        (Msaa::Auto, ChildOnly, Keep, 1),
        (Msaa::Auto, ChildOnly, ReleaseIdle, 1),
        (Msaa::Auto, ChildOnly, Single, 1),
        // Không pass nào xin nhiều mẫu: bộ vẽ không hỏi ngân sách, nhánh là giá trị giữ chỗ.
        (Msaa::Auto, Nowhere, Keep, 1),
        (Msaa::Off, Root, Keep, 1),
        (Msaa::Off, ChildOnly, Keep, 1),
        (Msaa::Off, Nowhere, Keep, 1),
        (Msaa::Off, Root, Single, 1),
    ];
    for (msaa, at, choice, want) in rows {
        let what = format!("{msaa:?}, path {at:?}, nhánh {choice:?}");
        let root = pass_samples(msaa, choice, at == Root);
        assert_eq!(root, want, "{what}: số mẫu của pass lớp chính");
        for content in [1, MSAA_SAMPLES] {
            let want_path = if root == 1 && content == 1 {
                RenderPath::RetainedPartial
            } else {
                RenderPath::RetainedFull
            };
            assert_eq!(
                path_after(content, root),
                want_path,
                "{what}, R vẽ ở {content} mẫu"
            );
        }
    }
}

/// `Auto`, path chỉ trong một viewport con (WP-PATH 3.10): pass của viewport đó xin 4 mẫu, pass lớp chính vẫn 1 mẫu ở mọi
/// nhánh, nên chuỗi khung thêm rồi bỏ path trong viewport (damage nhỏ) đi P suốt: số mẫu không bao giờ làm `R` phải vẽ lại.
#[test]
fn auto_path_only_in_a_child_viewport_keeps_the_root_single_sampled() {
    let mut h = Harness::new();
    h.frame(true, input_at(damage(SMALL), 1), CLEAN);
    for (frame, child_path) in [true, false, true, true, false].into_iter().enumerate() {
        for choice in [SampleChoice::Keep, SampleChoice::ReleaseIdle] {
            let child = pass_samples(Msaa::Auto, choice, child_path);
            let root = pass_samples(Msaa::Auto, choice, false);
            let what = format!("khung {frame}, path trong viewport {child_path}, nhánh {choice:?}");
            assert_eq!(
                (child, root),
                (if child_path { MSAA_SAMPLES } else { 1 }, 1),
                "{what}"
            );
            let d = h.frame(true, input_at(damage(SMALL), root), CLEAN);
            assert_eq!(d.path, RenderPath::RetainedPartial, "{what}");
        }
    }
}

#[test]
fn damage_fraction_and_threshold_are_exact() {
    assert_eq!(FrameDamage::full(TOTAL).fraction(), 1.0);
    assert_eq!(damage(8).fraction(), 0.25);
    assert_eq!(damage(0).fraction(), 0.0);
    // Không tràn ở cỡ lớn nhất.
    let big = FrameDamage {
        full: false,
        px: u64::MAX / 4,
        total: u64::MAX,
    };
    assert_eq!(big.fraction(), 0.25);
}

#[test]
fn reserve_first_hook_matches_standard_order() {
    // Sổ cấp, trần cứng từ chối: thứ tự ngược phải trả byte ngay; kết quả như thứ tự chuẩn.
    let _order = Order::reserve_first();
    let mut h = Harness::new();
    let g = Grant {
        hard1: false,
        ledger1: true,
        hard2: false,
        ledger2: true,
    };
    let d = h.frame_full(true, false, SIZE, input(damage(SMALL)), g, CLEAN);
    assert_eq!(d, direct(DirectReason::NoBudget));
    h.assert_absent();
    assert_eq!(
        h.f.log,
        [
            Call::Reserve(BYTES, true),
            Call::Hard(BYTES, false),
            Call::Release(BYTES),
            Call::Evict,
            Call::Reserve(BYTES, true),
            Call::Hard(BYTES, false),
            Call::Release(BYTES),
        ]
    );
}

/// Khung có tấm khi cờ tắt: cấp `R` trước khi chọn đường, kể cả ở khung đổi cỡ; không cấp được thì khung không còn pass đọc cảnh
/// và đi D `NoBudget`, và khung sau hỏi lại.
#[test]
fn table_panels_get_the_scene_before_the_frame() {
    let mut h = Harness::new();
    let small = input(damage(SMALL));
    for size in [SIZE, (4, 4)] {
        let d = h.frame_full(false, true, size, small, Grant::YES, CLEAN);
        assert_eq!(d, retained(RenderPath::RetainedFull), "{size:?}");
        assert_eq!(h.f.held, bytes_of(size));
        assert!(h.m.scene_reads());
    }
    let mut h = Harness::new();
    for i in 1..3 {
        let d = h.frame_full(false, true, SIZE, small, Grant::NO, CLEAN);
        assert_eq!(d, direct(DirectReason::NoBudget));
        assert!(!h.m.scene_reads(), "tấm lùi: không pass nào đọc cảnh");
        assert_eq!(h.m.counters().direct_no_budget, i, "đếm một lần mỗi khung");
        assert_eq!(h.f.log.len(), 3, "hỏi, đuổi, hỏi lại");
        h.assert_absent();
    }
    // Đang chờ: không hỏi ngân sách.
    h.f.arm(Grant::YES);
    h.m.begin_frame(false, true, SIZE, &mut h.f);
    assert!(!h.m.ensure_for_scene_reads(true, &mut h.f));
    assert_eq!(h.f.log, []);
    let d = h.m.select(small, &mut h.f);
    assert_eq!(d, direct(DirectReason::NoBudget));
}

/// Khung ngay sau khung có tấm: damage nhỏ vẫn là toàn khung; khung sau nữa được đi P. Không đổi gì thì vẫn C.
#[test]
fn table_the_frame_after_a_panel_is_redrawn_in_full() {
    for (px, first) in [
        (SMALL, RenderPath::RetainedFull),
        (0, RenderPath::RetainedCopyOnly),
    ] {
        let mut h = Harness::new();
        let small = input(damage(SMALL));
        h.frame_full(true, true, SIZE, small, Grant::YES, CLEAN);
        assert_eq!(h.frame(true, input(damage(px)), CLEAN), retained(first));
        let next = h.frame(true, small, CLEAN);
        assert_eq!(next, retained(RenderPath::RetainedPartial));
    }
}

/// Hết hạn của tấm: cờ tắt thì `R` bị thả ngoài khung; cờ bật thì giữ.
#[test]
fn table_forgetting_the_panel_drops_only_an_unwanted_scene() {
    for enabled in [false, true] {
        let mut h = Harness::new();
        let small = input(damage(SMALL));
        h.frame_full(enabled, true, SIZE, small, Grant::YES, CLEAN);
        h.m.forget_scene_reads(&mut h.f);
        assert_eq!(h.f.held, if enabled { BYTES } else { 0 });
    }
}

// --- Mô hình tham chiếu ---------------------------------------------------------------------------

/// Trạng thái của oracle (kiểu riêng, không dùng của `policy`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum St {
    Absent,
    Stale,
    Valid,
}

/// Oracle viết thẳng từ bảng 4.1 và bộ chọn 4.2 của `changes/E-D3.md` (ADR 0017 QĐ-9.1, QĐ-9.2).
#[derive(Debug, Clone)]
struct Oracle {
    st: St,
    r_size: (u32, u32),
    last: Option<(u32, u32)>,
    resizing: bool,
    enabled: bool,
    b: bool,
    /// Khung có tấm mà `R` không cấp được.
    denied: bool,
    since: Option<u32>,
    streak: u32,
    created: u64,
    seeds: u64,
    copies: u64,
    no_budget: u64,
    held: u64,
    min: u64,
    /// `R` cấp trong lần thử này; số khung còn chờ sau lỗi cấp `R`; ngân sách hiện tại và lúc lỗi.
    fresh: bool,
    retry_in: u32,
    key: (u64, u64),
    failed_key: (u64, u64),
    alloc_failures: u64,
    waits: u64,
    waits_cleared: u64,
    /// Số mẫu mà `R` đã được vẽ (I-10), và số khung phải vẽ lại chỉ vì nó khác số mẫu của khung.
    r_samples: u32,
    resampled: u64,
    /// Đã mất device (chốt; bảng 4.1: Vắng được GIỮ sau sự kiện, Codex ed3a-r4).
    lost: bool,
}

fn bytes_of(size: (u32, u32)) -> u64 {
    u64::from(size.0) * u64::from(size.1) * 4
}

impl Oracle {
    fn new() -> Self {
        Self {
            st: St::Absent,
            r_size: (0, 0),
            last: None,
            resizing: false,
            enabled: false,
            b: false,
            denied: false,
            since: None,
            streak: 0,
            created: 0,
            seeds: 0,
            copies: 0,
            no_budget: 0,
            held: 0,
            min: 0,
            fresh: false,
            retry_in: 0,
            key: (0, 0),
            failed_key: (0, 0),
            alloc_failures: 0,
            waits: 0,
            waits_cleared: 0,
            r_samples: 1,
            resampled: 0,
            lost: false,
        }
    }

    fn budget_key(&mut self, key: (u64, u64)) {
        self.key = key;
        if self.retry_in > 0 && key != self.failed_key {
            self.retry_in = 0;
            self.waits_cleared += 1;
        }
    }

    /// Cuối lần thử: lỗi scope ở lần thử vừa cấp `R` ⇒ thả `R`, chờ 8 khung muốn cấp.
    fn end_attempt(&mut self, scope_error: bool, log: &mut Vec<Call>) {
        let fresh = self.fresh;
        self.fresh = false;
        if fresh && scope_error && self.st != St::Absent {
            self.drop_r(log);
            self.retry_in = 8;
            self.failed_key = self.key;
            self.alloc_failures += 1;
        }
    }

    /// Thả `R`: thả texture RỒI trả byte (Codex ed3a-r2).
    fn drop_r(&mut self, log: &mut Vec<Call>) {
        if self.st != St::Absent {
            log.push(Call::Free);
            log.push(Call::Release(bytes_of(self.r_size)));
            self.st = St::Absent;
            self.held = 0;
            self.min = 0;
        }
    }

    fn event(&mut self, event: SceneEvent, log: &mut Vec<Call>) {
        match event {
            SceneEvent::SurfaceLost => {}
            SceneEvent::DeviceLost => {
                self.lost = true;
                self.drop_r(log);
            }
            _ => self.drop_r(log),
        }
    }

    /// `R` được muốn: device còn, và cờ bật hoặc pass đọc cảnh trong `K_SCENE` khung.
    fn wanted(&self) -> bool {
        !self.lost && (self.enabled || matches!(self.since, Some(n) if n <= K_SCENE))
    }

    /// Sự kiện đầu lần thử không cần cỡ (lần thử có thể trả sớm): cờ, bỏ `R` nếu không còn được muốn.
    fn attempt_events(&mut self, enabled: bool, log: &mut Vec<Call>) {
        self.enabled = enabled;
        if !self.wanted() {
            self.drop_r(log);
        }
    }

    fn begin(&mut self, enabled: bool, b: bool, size: (u32, u32), log: &mut Vec<Call>) {
        self.enabled = enabled;
        self.b = b;
        self.denied = false;
        self.since = if b {
            Some(0)
        } else {
            self.since.map(|n| n + 1)
        };
        self.resizing = self.last.is_some() && self.last != Some(size);
        self.last = Some(size);
        if !self.wanted() || self.resizing {
            self.drop_r(log);
        }
    }

    /// Trần cứng rồi sổ; từ chối thì đuổi mục rảnh và hỏi lại một lần.
    fn allocate(&mut self, grant: Grant, log: &mut Vec<Call>) -> bool {
        let size = self.last.unwrap();
        let bytes = bytes_of(size);
        log.push(Call::Hard(bytes, grant.hard1));
        if grant.hard1 {
            log.push(Call::Reserve(bytes, grant.ledger1));
        }
        let mut ok = grant.hard1 && grant.ledger1;
        if !ok {
            log.push(Call::Evict);
            log.push(Call::Hard(bytes, grant.hard2));
            if grant.hard2 {
                log.push(Call::Reserve(bytes, grant.ledger2));
            }
            ok = grant.hard2 && grant.ledger2;
        }
        if ok {
            self.st = St::Stale;
            self.r_size = size;
            self.created += 1;
            self.fresh = true;
            self.held = bytes;
            self.min = bytes;
        }
        ok
    }

    /// Khung có tấm: `R` có trước khi dựng, hoặc khung không có tấm nào đọc cảnh nữa (ADR 0015 QĐ-4 bước 3). `wait`: chưa tới
    /// lượt thử.
    fn ensure(&mut self, wait: bool, grant: Grant, log: &mut Vec<Call>) -> bool {
        if !self.b || self.lost {
            return false;
        }
        if self.st != St::Absent {
            return true;
        }
        let ok = if wait {
            false
        } else if self.retry_in > 0 {
            self.retry_in -= 1;
            self.waits += 1;
            false
        } else {
            self.allocate(grant, log)
        };
        if !ok {
            self.b = false;
            self.denied = true;
            self.no_budget += 1;
        }
        ok
    }

    fn select(&mut self, input: FrameInput, grant: Grant, log: &mut Vec<Call>) -> Decision {
        let dmg = input.damage;
        if self.lost {
            return direct(DirectReason::Disabled);
        }
        if self.denied {
            return direct(DirectReason::NoBudget);
        }
        if !self.enabled && !self.b {
            return direct(DirectReason::Disabled);
        }
        let empty = !dmg.full && dmg.px == 0;
        let full = dmg.full || ((self.b || self.since == Some(1)) && !empty);
        let large = full || dmg.px * 100 >= 25 * dmg.total;
        self.streak = if large { self.streak + 1 } else { 0 };
        if self.streak >= 4 && !self.b {
            return direct(DirectReason::LargeDamageStreak);
        }
        match self.st {
            St::Absent => {
                if self.resizing {
                    return direct(DirectReason::Resizing);
                }
                if self.retry_in > 0 {
                    self.retry_in -= 1;
                    self.no_budget += 1;
                    self.waits += 1;
                    return direct(DirectReason::NoBudget);
                }
                if !self.allocate(grant, log) {
                    self.no_budget += 1;
                    return direct(DirectReason::NoBudget);
                }
                retained(RenderPath::RetainedFull)
            }
            St::Stale => retained(RenderPath::RetainedFull),
            St::Valid => {
                if !self.enabled || full || large {
                    retained(RenderPath::RetainedFull)
                } else if self.r_samples != input.samples {
                    self.resampled += 1;
                    retained(RenderPath::RetainedFull)
                } else if empty {
                    if input.caps.copy_only {
                        retained(RenderPath::RetainedCopyOnly)
                    } else {
                        retained(RenderPath::RetainedFull)
                    }
                } else if input.samples == 4 || !input.caps.partial {
                    retained(RenderPath::RetainedFull)
                } else {
                    retained(RenderPath::RetainedPartial)
                }
            }
        }
    }

    /// `drawn`: số mẫu đã encode của pass lớp chính.
    fn finish(&mut self, d: Decision, outcome: FrameOutcome, drawn: u32) {
        if matches!(
            d.path,
            RenderPath::RetainedFull | RenderPath::RetainedPartial
        ) {
            self.r_samples = drawn;
        }
        if d.path == RenderPath::RetainedFull {
            self.seeds += 1;
        }
        if d.copy {
            self.copies += 1;
        }
        self.st = match (self.st, d.path) {
            (St::Absent, _) => St::Absent,
            (_, RenderPath::Direct) => St::Stale,
            _ if outcome.scope_error || outcome.dropped => St::Stale,
            _ => St::Valid,
        };
    }

    fn public_state(&self) -> SceneTargetState {
        match self.st {
            St::Absent => SceneTargetState::Absent,
            St::Stale => SceneTargetState::Stale,
            St::Valid => SceneTargetState::Valid,
        }
    }
}

/// xorshift64* với seed cố định.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    /// `true` với xác suất `pct` %.
    fn pct(&mut self, pct: u64) -> bool {
        self.below(100) < pct
    }
}

/// Độ phủ: số lần mỗi đường và mỗi lý do D xuất hiện.
#[derive(Debug, Default)]
struct Coverage {
    full: u64,
    partial: u64,
    copy_only: u64,
    disabled: u64,
    no_budget: u64,
    streak: u64,
    resizing: u64,
    retry_granted: u64,
    events: u64,
    alloc_failures: u64,
    waits: u64,
    waits_cleared: u64,
    /// Số lần thả texture `R` (mỗi lần: thả rồi mới trả byte).
    frees: u64,
    /// Số bước đã kiểm "sổ ≥ texture sống".
    live_checks: u64,
    /// Số lần phát `DeviceLost` (kể cả phát lại), và số khung chạy sau khi mất device.
    device_lost: u64,
    lost_frames: u64,
    /// Số khung đi F chỉ vì `R` vẽ ở số mẫu khác (I-10).
    resampled: u64,
    /// Số lần thử trả sớm (chỉ sự kiện đầu lần thử, không khung).
    early: u64,
    /// Số khung có tấm mà `R` không cấp được, và số khung đổi cỡ có tấm được cấp `R` ở cỡ mới.
    panels_denied: u64,
    panels_resized: u64,
}

impl Coverage {
    fn add(&mut self, d: Decision) {
        match (d.path, d.reason) {
            (RenderPath::RetainedFull, _) => self.full += 1,
            (RenderPath::RetainedPartial, _) => self.partial += 1,
            (RenderPath::RetainedCopyOnly, _) => self.copy_only += 1,
            (_, Some(DirectReason::Disabled)) => self.disabled += 1,
            (_, Some(DirectReason::NoBudget)) => self.no_budget += 1,
            (_, Some(DirectReason::LargeDamageStreak)) => self.streak += 1,
            (_, Some(DirectReason::Resizing)) => self.resizing += 1,
            _ => {}
        }
    }

    fn merge(&mut self, o: &Self) {
        self.full += o.full;
        self.partial += o.partial;
        self.copy_only += o.copy_only;
        self.disabled += o.disabled;
        self.no_budget += o.no_budget;
        self.streak += o.streak;
        self.resizing += o.resizing;
        self.retry_granted += o.retry_granted;
        self.events += o.events;
        self.alloc_failures += o.alloc_failures;
        self.waits += o.waits;
        self.waits_cleared += o.waits_cleared;
        self.frees += o.frees;
        self.live_checks += o.live_checks;
        self.device_lost += o.device_lost;
        self.lost_frames += o.lost_frames;
        self.resampled += o.resampled;
        self.early += o.early;
        self.panels_denied += o.panels_denied;
        self.panels_resized += o.panels_resized;
    }
}

const SIZES: [(u32, u32); 3] = [(8, 4), (4, 4), (4, 8)];

fn random_damage(rng: &mut Rng, total: u64) -> FrameDamage {
    let quarter = total / 4;
    let px = match rng.below(100) {
        0..10 => return FrameDamage::full(total),
        10..25 => 0,
        25..60 => 1 + rng.below(quarter - 1),
        60..72 => quarter,
        72..92 => quarter + 1 + rng.below(total - quarter),
        _ => total,
    };
    FrameDamage {
        full: false,
        px,
        total,
    }
}

fn random_grant(rng: &mut Rng) -> Grant {
    Grant {
        hard1: rng.pct(75),
        ledger1: rng.pct(75),
        hard2: rng.pct(60),
        ledger2: rng.pct(60),
    }
}

/// Sự kiện rải ngẫu nhiên. `DeviceLost` chốt Vắng tới cuối chuỗi nên rải riêng (luồng ngẫu nhiên thứ hai,
/// khoảng 30 % chuỗi, ở một bước bất kỳ, rồi phát lại thỉnh thoảng) để phần lớn chuỗi vẫn phủ các nhánh khác.
const EVENTS: [SceneEvent; 5] = [
    SceneEvent::FormatChanged,
    SceneEvent::QuotaBelow,
    SceneEvent::HardBudget,
    SceneEvent::LedgerChanged,
    SceneEvent::SurfaceLost,
];

/// So máy với oracle sau mỗi bước của chuỗi `seed`. `reserve_first`: thứ tự sổ trước (móc test); khi
/// đó không so thứ tự lời gọi, chỉ so kết quả (phải như thứ tự chuẩn).
fn run_seed(seed: u64, reserve_first: bool) -> Result<Coverage, String> {
    let mut rng = Rng::new(seed);
    let mut m = SceneMachine::new(FMT);
    let mut f = Fake::new();
    let mut o = Oracle::new();
    let mut cov = Coverage::default();
    let mut enabled = true;
    let mut b = false;
    let mut size = SIZES[0];
    let mut key = (1, 1);
    let steps = 40 + rng.below(81);
    // Mất device: luồng ngẫu nhiên riêng (không đổi luồng chính), xen giữa các bước khác.
    let mut lose = Rng::new(seed ^ 0x5EED_1057);
    let lost_step = lose.pct(30).then(|| lose.below(steps));
    let mut created_at_loss = None;
    // Số mẫu đã encode khác số mẫu bộ chọn nhận (kế hoạch lùi): luồng ngẫu nhiên riêng.
    let mut fallback = Rng::new(seed ^ 0x4A4A);
    // Hạn chờ của tấm nền: luồng ngẫu nhiên riêng.
    let mut scene_wait = Rng::new(seed ^ 0xB2B2);
    for step in 0..steps {
        let ctx = |what: &str| format!("seed {seed} bước {step}: {what}");
        if lost_step == Some(step) || (o.lost && lose.pct(5)) {
            let mut expected_log = Vec::new();
            f.arm(Grant::YES);
            m.event(SceneEvent::DeviceLost, &mut f);
            o.event(SceneEvent::DeviceLost, &mut expected_log);
            cov.device_lost += 1;
            created_at_loss.get_or_insert(o.created);
            if !reserve_first && f.log != expected_log {
                return Err(ctx(&format!(
                    "DeviceLost: lời gọi {:?} ≠ {expected_log:?}",
                    f.log
                )));
            }
        }
        let mut expected_log = Vec::new();
        if rng.pct(15) {
            let event = EVENTS[rng.below(EVENTS.len() as u64) as usize];
            f.arm(Grant::YES);
            m.event(event, &mut f);
            o.event(event, &mut expected_log);
            cov.events += 1;
            if !reserve_first && f.log != expected_log {
                return Err(ctx(&format!(
                    "{event:?}: lời gọi {:?} ≠ {expected_log:?}",
                    f.log
                )));
            }
        } else if lose.pct(5) {
            // Lần thử trả sớm (thiếu `TextSystem`, kích thước sai, thiếu ngân sách): chỉ sự kiện đầu lần thử
            // (`Retained::frame_events`), không khung; rồi cuối lần thử.
            if rng.pct(30) {
                enabled = !enabled;
            }
            f.arm(Grant::YES);
            m.budget_key(key);
            o.budget_key(key);
            m.drop_if_unwanted(enabled, &mut f);
            o.attempt_events(enabled, &mut expected_log);
            let scope_error = rng.pct(7);
            m.end_attempt(scope_error, &mut f);
            o.end_attempt(scope_error, &mut expected_log);
            cov.early += 1;
            if !reserve_first && f.log != expected_log {
                return Err(ctx(&format!(
                    "lần thử trả sớm: lời gọi {:?} ≠ {expected_log:?}",
                    f.log
                )));
            }
        } else {
            if rng.pct(10) {
                enabled = !enabled;
            }
            if rng.pct(12) {
                b = !b;
            }
            if rng.pct(8) {
                size = SIZES[rng.below(SIZES.len() as u64) as usize];
            }
            let total = u64::from(size.0) * u64::from(size.1);
            let input = FrameInput {
                damage: random_damage(&mut rng, total),
                samples: if rng.pct(10) { 4 } else { 1 },
                caps: PathCaps {
                    partial: rng.pct(60),
                    copy_only: rng.pct(60),
                },
            };
            let grant = random_grant(&mut rng);
            let outcome = FrameOutcome {
                scope_error: rng.pct(7),
                dropped: rng.pct(7),
            };
            if rng.pct(4) {
                key = (key.0 % 3 + 1, 1);
            }
            let before = o.st;
            let created = o.created;
            f.arm(grant);
            m.budget_key(key);
            o.budget_key(key);
            m.begin_frame(enabled, b, size, &mut f);
            o.begin(enabled, b, size, &mut expected_log);
            // `Gpu::draw_frame` gọi nó ở mọi khung có tấm, và chỉ ở đó.
            if b {
                let wait = scene_wait.pct(20);
                let have = m.ensure_for_scene_reads(wait, &mut f);
                f.sync(m.bytes());
                if have != o.ensure(wait, grant, &mut expected_log) {
                    return Err(ctx(&format!("`R` của tấm: {have}")));
                }
                cov.panels_denied += u64::from(o.denied);
                cov.panels_resized += u64::from(have && o.resizing);
                if m.scene_reads() != (have || o.lost) {
                    return Err(ctx("pass đọc cảnh khi không có `R`"));
                }
            }
            let d = m.select(input, &mut f);
            f.sync(m.bytes());
            let want = o.select(input, grant, &mut expected_log);
            if o.created > created && !(grant.hard1 && grant.ledger1) {
                cov.retry_granted += 1;
            }
            if d != want {
                return Err(ctx(&format!("quyết định {d:?} ≠ {want:?}")));
            }
            if !reserve_first && f.log != expected_log {
                return Err(ctx(&format!("lời gọi {:?} ≠ {expected_log:?}", f.log)));
            }
            // Bất biến: P/C chỉ khi Hợp lệ TRƯỚC khung; chép chỉ ở khung có `R` hợp lệ lúc chép.
            let pc = matches!(
                d.path,
                RenderPath::RetainedPartial | RenderPath::RetainedCopyOnly
            );
            if pc && before != St::Valid {
                return Err(ctx("P/C khi R chưa Hợp lệ"));
            }
            if d.copy && d.path == RenderPath::Direct {
                return Err(ctx("chép ở khung D (R chưa hợp lệ)"));
            }
            if o.lost {
                cov.lost_frames += 1;
            }
            let drawn = if fallback.pct(10) { 1 } else { input.samples };
            m.finish(d, outcome, drawn);
            o.finish(d, outcome, drawn);
            // Cuối lần thử: lỗi cấp `R` (lỗi scope ở lần thử vừa cấp `R`).
            f.arm(Grant::YES);
            let mut end_log = Vec::new();
            m.end_attempt(outcome.scope_error, &mut f);
            o.end_attempt(outcome.scope_error, &mut end_log);
            if !reserve_first && f.log != end_log {
                return Err(ctx(&format!(
                    "cuối lần thử: lời gọi {:?} ≠ {end_log:?}",
                    f.log
                )));
            }
            cov.add(d);
        }
        // So sau MỖI bước. Sổ không được nhỏ hơn texture còn sống tại MỌI lời gọi (kể cả giữa thả texture và
        // trả byte); `R` Vắng thì không còn texture.
        if let Some(v) = f.violation.take() {
            return Err(ctx(&v));
        }
        f.sync(m.bytes());
        if let Some(v) = f.violation.take() {
            return Err(ctx(&v));
        }
        if f.held < f.live {
            return Err(ctx(&format!("sổ giữ {} < texture sống {}", f.held, f.live)));
        }
        cov.live_checks += 1;
        // Bất biến (Codex ed3a-r4 #1), độc lập với oracle: device đã mất ⇒ không cấp `R` nữa: Vắng, sổ và
        // texture 0 byte, `created` đứng yên từ lúc mất.
        if let Some(at) = created_at_loss
            && (m.state() != SceneTargetState::Absent
                || m.bytes() != 0
                || f.held != 0
                || f.live != 0
                || m.counters().created != at)
        {
            return Err(ctx(&format!(
                "cấp R sau khi mất device: {:?}, {} byte, sổ {}, texture {}, created {} (lúc mất {at})",
                m.state(),
                m.bytes(),
                f.held,
                f.live,
                m.counters().created
            )));
        }
        if m.state() != o.public_state() {
            return Err(ctx(&format!(
                "trạng thái {:?} ≠ {:?}",
                m.state(),
                o.public_state()
            )));
        }
        let o_bytes = if o.st == St::Absent {
            0
        } else {
            bytes_of(o.r_size)
        };
        if m.bytes() != o_bytes {
            return Err(ctx(&format!("byte R {} ≠ {o_bytes}", m.bytes())));
        }
        if (f.held, f.min) != (o.held, o.min) {
            return Err(ctx(&format!(
                "sổ (held, min) {:?} ≠ {:?}",
                (f.held, f.min),
                (o.held, o.min)
            )));
        }
        let c = m.counters();
        let oc = (o.created, o.seeds, o.copies, o.no_budget);
        if (c.created, c.seeds, c.copies, c.direct_no_budget) != oc {
            return Err(ctx(&format!("bộ đếm {c:?} ≠ {oc:?}")));
        }
        if m.streak() != o.streak {
            return Err(ctx(&format!("chuỗi lớn {} ≠ {}", m.streak(), o.streak)));
        }
    }
    cov.alloc_failures = o.alloc_failures;
    cov.waits = o.waits;
    cov.waits_cleared = o.waits_cleared;
    cov.frees = f.frees;
    cov.resampled = o.resampled;
    Ok(cov)
}

const SEEDS: u64 = 3_000;

/// Chuỗi `seed` chạy ở thứ tự sổ trước khi nào (một phần tư số chuỗi).
fn reserve_first(seed: u64) -> bool {
    seed % 4 == 3
}

/// Bật móc thứ tự sổ trước cho luồng này trong phạm vi; trả lại khi huỷ.
struct Order;

impl Order {
    fn reserve_first() -> Self {
        RESERVE_FIRST.with(|r| r.set(true));
        Self
    }
}

impl Drop for Order {
    fn drop(&mut self) {
        RESERVE_FIRST.with(|r| r.set(false));
    }
}

fn run_all() -> Result<Coverage, String> {
    let mut total = Coverage::default();
    for seed in 0..SEEDS {
        let first = reserve_first(seed);
        let _order = first.then(Order::reserve_first);
        total.merge(&run_seed(seed, first)?);
    }
    Ok(total)
}

#[test]
fn reference_model_matches_on_random_sequences() {
    let result = run_all();
    assert!(result.is_ok(), "{}", result.err().unwrap_or_default());
    let cov = result.unwrap_or_default();
    eprintln!("độ phủ mô hình tham chiếu ({SEEDS} chuỗi): {cov:?}");
    for (name, n) in [
        ("F", cov.full),
        ("P", cov.partial),
        ("C", cov.copy_only),
        ("D Disabled", cov.disabled),
        ("D NoBudget", cov.no_budget),
        ("D LargeDamageStreak", cov.streak),
        ("D Resizing", cov.resizing),
        ("cấp sau khi đuổi", cov.retry_granted),
        ("sự kiện", cov.events),
        ("lỗi cấp R", cov.alloc_failures),
        ("chờ sau lỗi cấp R", cov.waits),
        ("ngân sách đổi hết chờ", cov.waits_cleared),
        ("thả texture R", cov.frees),
        ("kiểm sổ ≥ texture sống", cov.live_checks),
        ("mất device", cov.device_lost),
        ("khung sau khi mất device", cov.lost_frames),
        ("lần thử trả sớm", cov.early),
        ("vẽ lại vì số mẫu đổi", cov.resampled),
        ("tấm không có R", cov.panels_denied),
        ("tấm ở khung đổi cỡ", cov.panels_resized),
    ] {
        assert!(n > 0, "nhánh {name} chưa được phủ");
    }
}

/// Đặt đột biến cho luồng này trong phạm vi; về `Mutation::None` khi huỷ.
struct Mutant;

impl Mutant {
    fn set(m: Mutation) -> Self {
        MUTATION.with(|c| c.set(m));
        Self
    }
}

impl Drop for Mutant {
    fn drop(&mut self) {
        MUTATION.with(|c| c.set(Mutation::None));
    }
}

#[test]
fn every_mutation_is_caught_by_the_reference_model() {
    let mutations = [
        Mutation::NoStaleOnDirect,
        Mutation::PartialWhenStale,
        Mutation::NoReleaseOnDrop,
        Mutation::ReleaseBeforeFree,
        Mutation::CopyBeforeValid,
        Mutation::NoStaleOnScopeError,
        Mutation::NoStaleOnDropped,
        Mutation::AllocateOnResize,
        Mutation::LedgerBeforeHardNoRelease,
        Mutation::NoRetryAfterEvict,
        Mutation::StreakNeverResets,
        Mutation::ReuseAcrossSamples,
        Mutation::KeepOnDeviceLost,
        Mutation::KeepOnQuotaDrop,
        Mutation::KeepOnDisable,
        Mutation::BackdropTakesDirect,
        Mutation::KeepFailedAllocation,
        Mutation::RetryAllocationAtOnce,
        Mutation::ReallocateAfterDeviceLost,
    ];
    let mut caught = Vec::new();
    for m in mutations {
        let _mutant = Mutant::set(m);
        let err = run_all().expect_err(&format!("đột biến {m:?} không bị mô hình bắt"));
        caught.push(format!("{m:?}: {err}"));
    }
    for line in &caught {
        eprintln!("bắt được {line}");
    }
    assert_eq!(caught.len(), mutations.len());
    assert_eq!(caught.len(), 19);
}
