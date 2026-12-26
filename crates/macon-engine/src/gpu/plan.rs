//! Kế hoạch khung (ADR 0015 QĐ-7, WP-RT1 3.1 và 3.3): danh sách pass dựng trên CPU, kiểm trước khi encode
//! (luật K1–K11 và K13 của WP-MSAA 3.4, K14 của ADR 0020, K15 của WP-LAYER-POOL, K16 của WP-BACKDROP), khoảng sống và đỉnh byte của target tạm, và máy
//! trạng thái một lần thử (bảng 4.3).
//!
//! Thuần CPU: không `wgpu`, không đọc đồng hồ. Target tạm là ô của sổ pool (`targets::book`), được khai vào kế
//! hoạch kèm mô tả và chỉ số ô; phép kiểm đọc sổ qua `PoolState` (K11).

use super::clip::PixelRect;
use super::effect_plan::StepPx;
use super::targets::book::{
    FramePins, MSAA_SAMPLES, PoolSlot, PoolState, TargetDesc, TargetFormat, TargetKind,
    TargetOwner, TargetUsage,
};

#[cfg(test)]
mod tests;

/// Chỉ số target tạm trong kế hoạch (thứ tự khai).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct TargetId(pub(crate) u16);

impl TargetId {
    fn index(self) -> usize {
        usize::from(self.0)
    }
}

/// Target mà một pass ghi, đọc hay resolve vào.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TargetRef {
    /// Đích của khung (bề mặt cửa sổ hoặc texture offscreen). Không bao giờ được đọc (K5).
    Surface,
    Transient(TargetId),
    Persistent(TargetOwner),
}

/// Thao tác nạp của pass. Màu xoá premultiplied tuyến tính (QĐ-8).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Load {
    Clear([f64; 4]),
    Load,
}

/// Thao tác lưu của pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Store {
    Store,
    /// Bỏ nội dung sau pass: attachment nhiều mẫu (K13), chỉ ảnh đã resolve được giữ.
    Discard,
}

/// Chỉ số lớp đã dựng của khung (`Vec<BuiltLayer>` ở RT1-b): lớp chính, một viewport hoặc một lớp (WP-LAYER 3.5).
/// Là chỉ số trong danh sách nút có target trải theo thứ tự hậu tố (lớp chính đứng cuối), nên chỉ nút có target mới
/// có chỉ số; không phải danh tính của lớp qua khung.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LayerIndex(pub(crate) u32);

/// Loại pass hiệu ứng của một lớp (bảng P-B, `changes/WP-BLUR.md` 3.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EffectPassKind {
    /// Trung bình hộp `d × d` xuống mức `d`.
    Down,
    /// Nhân Gaussian theo trục x.
    H,
    /// Nhân Gaussian theo trục y.
    V,
    /// Song tuyến từ mức `d` lên cỡ `T`.
    Up,
    /// Ảnh hiện tại trên bóng đã tô màu và dịch.
    Merge,
}

/// Một pass hiệu ứng: một tam giác phủ cả đích, 1 mẫu. Nguồn nằm ở `PassDesc::reads` theo thứ tự lấy mẫu: ảnh nguồn,
/// rồi ảnh bóng (chỉ `Merge`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct EffectPass {
    pub(crate) kind: EffectPassKind,
    /// Bước của chuỗi hiệu dụng `E*` mà pass thuộc về: tham số của shader.
    pub(crate) effect: StepPx,
    /// Bậc `d` của bước.
    pub(crate) divisor: u32,
    /// Ô uniform trong khung, đánh liên tiếp theo thứ tự pass (3.7).
    pub(crate) uniform_slot: u32,
}

/// Một đoạn liền `[first, end)` các lượt vẽ của một lớp mà pass bị cắt (WP-BACKDROP 3.4): giữa hai đoạn, pass khác đọc được
/// đích đang vẽ dở. Lớp dựng instance một lần; mọi đoạn của nó vẽ cùng đích, theo thứ tự (K16).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Segment {
    pub(crate) layer: LayerIndex,
    pub(crate) first: u32,
    /// Đoạn cuối: `u32::MAX`, tới hết lượt vẽ của lớp.
    pub(crate) end: u32,
    /// Đoạn tiếp nối: nội dung của đoạn trước còn trong đích, nên pass phải `Load`.
    pub(crate) continues: bool,
    /// Đoạn cuối của lớp.
    pub(crate) last: bool,
}

/// Một chỗ cắt pass của lớp chính ([`FramePlan::root_cut`]): trước lượt vẽ `at`, chép `rect` của `R` vào cả target tạm
/// `copy` (cỡ bằng `rect`); đoạn sau chỗ cắt đọc `copy`.
// Người nhận: bb5; hôm nay chỉ test.
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RootCut {
    pub(crate) at: u32,
    pub(crate) rect: PixelRect,
    pub(crate) copy: TargetId,
}

/// Việc của pass (C-8).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum PassWork {
    /// Vẽ một lớp đã dựng vào `target` (render pass).
    Draw(LayerIndex),
    /// Vẽ một đoạn lượt vẽ của lớp bị cắt vào `target` (render pass). Lớp không bị cắt luôn dùng `Draw`.
    Segment(Segment),
    /// Chép vùng `rect` của `src` vào hộp cùng cỡ của `target` có góc `dst_origin` (không phải render pass;
    /// `load`/`store` không dùng).
    Copy {
        src: TargetRef,
        rect: PixelRect,
        dst_origin: (u32, u32),
    },
    /// Pass hiệu ứng của một lớp (render pass, `gpu/effect_draw.rs`).
    Effect(EffectPass),
    /// Vẽ cảnh của nút ô 3D vào `target` (render pass có depth, `gpu/scene3d.rs`). Chỉ số là chỉ số nút, như `Draw`.
    Scene3d(LayerIndex),
}

/// Nhóm timestamp của pass (QĐ-12, 3.7). WP sau thêm `Blur`, `Composite`, ...
///
/// Trần đo là theo lần thử, không theo nhóm (`frame_timer::MAX_TIMED_PASSES` cặp query cho mọi nhóm cộng lại; pass
/// vượt trần đếm ở `gpu_passes_untimed`), nên thêm nhóm không đổi số query (WP-LAYER R-6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PassGroup {
    Scene,
    Viewport,
    /// Pass vẽ nội dung của một lớp vào target của nó (WP-LAYER 3.5): tách khỏi `Viewport` để thời gian của hai loại
    /// không trộn.
    Layer,
    /// Pass hiệu ứng của lớp (WP-BLUR 3.5).
    Effect,
    /// Pass 3D (ADR 0020), tách khỏi `Viewport` như nhóm `Layer`.
    Scene3d,
}

impl PassGroup {
    /// Số nhóm (độ dài mảng theo nhóm của `GroupTimes`), như nhau ở mọi bản dựng: `index` của mọi nhóm phải nhỏ hơn số này
    /// (issue #506).
    pub(crate) const COUNT: usize = 5;

    /// Chỉ số của nhóm trong mảng theo nhóm.
    pub(crate) const fn index(self) -> usize {
        match self {
            Self::Scene => 0,
            Self::Viewport => 1,
            Self::Layer => 2,
            Self::Effect => 3,
            Self::Scene3d => 4,
        }
    }
}

/// Một pass của kế hoạch.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PassDesc {
    pub(crate) target: TargetRef,
    pub(crate) load: Load,
    pub(crate) store: Store,
    pub(crate) resolve_to: Option<TargetRef>,
    /// Depth của pass 3D (K14, ADR 0020 QĐ-3): luôn xoá về 0 đầu pass và bỏ sau pass, nên không có thao tác nạp/lưu
    /// riêng và không bao giờ có nội dung để đọc. `None` ở mọi pass 2D.
    pub(crate) depth: Option<TargetRef>,
    pub(crate) region: PixelRect,
    /// Target lấy mẫu qua bind group (K9). Pass không đọc gì: `Vec::new()`, không cấp phát (C-6).
    pub(crate) reads: Vec<TargetRef>,
    pub(crate) work: PassWork,
    pub(crate) group: PassGroup,
}

impl PassDesc {
    /// Pass vẽ 1 mẫu này, đổi sang vẽ vào attachment nhiều mẫu `attachment` (bỏ nội dung sau pass) rồi resolve vào đích
    /// cũ trong cùng pass (I-3); `None`: giữ nguyên.
    fn through(self, attachment: Option<TargetId>) -> Self {
        match attachment {
            Some(id) => Self {
                resolve_to: Some(self.target),
                target: TargetRef::Transient(id),
                store: Store::Discard,
                ..self
            },
            None => self,
        }
    }

    /// Mọi target pass đọc: `reads` và nguồn chép.
    fn sources(&self) -> impl Iterator<Item = TargetRef> + '_ {
        let copy = match self.work {
            PassWork::Copy { src, .. } => Some(src),
            PassWork::Draw(_) | PassWork::Segment(_) | PassWork::Effect(_) => None,
            PassWork::Scene3d(_) => None,
        };
        self.reads.iter().copied().chain(copy)
    }

    /// K16: pass này đứng được ngay sau đoạn chưa cuối `open`. Đoạn tiếp nối nạp đích, cùng lớp và cùng đích với đoạn trước,
    /// và vẽ tiếp từ lượt nó dừng; đoạn đầu bắt đầu ở lượt 0 khi không đoạn nào dở; pass khác không ghi đích đang vẽ dở.
    fn joins(&self, open: Option<(&Self, Segment)>) -> bool {
        match (self.work, open) {
            (PassWork::Segment(next), Some((held, before))) => {
                next.continues
                    && self.load == Load::Load
                    && (self.target, self.resolve_to) == (held.target, held.resolve_to)
                    && next.layer == before.layer
                    && next.first == before.end
                    && next.first <= next.end
            }
            (PassWork::Segment(next), None) => !next.continues && next.first == 0,
            (_, Some((held, _))) => {
                let writes = |r| r == held.target || Some(r) == held.resolve_to;
                !writes(self.target) && !self.resolve_to.is_some_and(writes)
            }
            (_, None) => true,
        }
    }

    /// Mọi target pass dùng: đích, đích resolve, depth, nguồn.
    fn refs(&self) -> impl Iterator<Item = TargetRef> + '_ {
        std::iter::once(self.target)
            .chain(self.resolve_to)
            .chain(self.depth)
            .chain(self.sources())
    }
}

/// Loại của một nút có target trong cây của khung (WP-LAYER 3.5): viewport hoặc lớp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NodeKind {
    Viewport,
    /// Lớp có target (WP-LAYER b4, `gpu/draw/layer.rs`).
    Layer,
    /// Ô 3D (ADR 0020, `gpu/scene3d.rs`): luôn là lá, `TreeNode::slot` là ảnh kết quả 1 mẫu.
    Scene3d(Scene3dSlots),
}

/// Ô của pool mà một ô 3D cần ngoài ảnh kết quả. Số mẫu của ô độc lập với phần 2D của khung (sửa 20 của ADR 0015).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Scene3dSlots {
    pub(crate) depth: PoolSlot,
    /// Attachment `MSAA_SAMPLES` mẫu; `None`: ô vẽ thẳng vào ảnh kết quả, 1 mẫu.
    pub(crate) attachment: Option<PoolSlot>,
}

impl NodeKind {
    /// Loại target (QĐ-3) của nút.
    pub(crate) const fn target(self) -> TargetKind {
        match self {
            Self::Viewport => TargetKind::Viewport,
            Self::Layer => TargetKind::Layer,
            Self::Scene3d(_) => TargetKind::Viewport,
        }
    }

    /// Nhóm timestamp của pass vẽ nút.
    pub(crate) const fn group(self) -> PassGroup {
        match self {
            Self::Viewport => PassGroup::Viewport,
            Self::Layer => PassGroup::Layer,
            Self::Scene3d(_) => PassGroup::Scene3d,
        }
    }

    /// Số target tạm mà nút khai trong kế hoạch, không kể attachment 2D dùng chung.
    pub(crate) const fn targets(self) -> usize {
        match self {
            Self::Viewport | Self::Layer => 1,
            // Ảnh kết quả, depth, và attachment riêng của ô.
            Self::Scene3d(slots) => 2 + slots.attachment.is_some() as usize,
        }
    }

    /// Nút vẽ bằng pipeline 2D, nên dùng chung số mẫu và attachment của khung. Ô 3D thì không.
    pub(crate) const fn is_2d(self) -> bool {
        match self {
            Self::Viewport | Self::Layer => true,
            Self::Scene3d(_) => false,
        }
    }
}

/// Một nút có target của cây khung (WP-LAYER 3.5). Các nút trải phẳng theo thứ tự **hậu tố**: con trước cha, anh em
/// theo thứ tự trong list; lớp chính không phải nút và đứng sau mọi nút. `children` cây con đứng ngay trước nút là con
/// trực tiếp của nó; các cây con còn lại sau nút cuối là con của lớp chính ([`tree_parents`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TreeNode {
    pub(crate) kind: NodeKind,
    pub(crate) desc: TargetDesc,
    pub(crate) slot: PoolSlot,
    /// Màu xoá của pass (premultiplied tuyến tính): nền của viewport, trong suốt với lớp.
    pub(crate) clear: [f64; 4],
    pub(crate) children: u32,
}

/// Cha của từng nút trong danh sách hậu tố có số con `children` (`None`: con của lớp chính), dựng bằng một ngăn xếp.
/// `None` nếu số con không tạo được rừng hậu tố (một nút đòi nhiều con hơn số cây con đang chờ).
pub(crate) fn tree_parents(children: impl IntoIterator<Item = u32>) -> Option<Vec<Option<usize>>> {
    let mut parents = Vec::new();
    let mut pending: Vec<usize> = Vec::new();
    for (i, count) in children.into_iter().enumerate() {
        parents.push(None);
        let count = usize::try_from(count).ok()?;
        let start = pending.len().checked_sub(count)?;
        for child in pending.drain(start..) {
            parents[child] = Some(i);
        }
        pending.push(i);
    }
    Some(parents)
}

/// Kết quả của [`FramePlan::tree`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TreeOutcome {
    /// Target của các con trực tiếp của lớp chính, theo thứ tự (cho `reads` của pass lớp chính).
    pub(crate) root_reads: Vec<TargetRef>,
    /// Nút khai không được (chế độ không chặt), theo thứ tự gặp; cả cây con của chúng bị bỏ.
    pub(crate) failed: Vec<usize>,
}

/// Target tạm đã khai: mô tả, loại (thống kê) và ô của sổ pool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TransientDecl {
    pub(crate) desc: TargetDesc,
    pub(crate) kind: TargetKind,
    pub(crate) slot: PoolSlot,
}

/// Đường của lớp chính (3.3): D vẽ thẳng lên đích; F vẽ `R` rồi chép; P vẽ lại vùng hỏng của `R` rồi chép;
/// C chỉ chép `R`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlanPath {
    Direct,
    Full,
    Partial(PixelRect),
    Cached,
}

/// Môi trường của phép kiểm: mô tả của đích, `R` có nội dung hợp lệ không (máy trạng thái báo Hợp lệ), sổ
/// pool và pin của khung.
pub(crate) struct PlanEnv<'a> {
    pub(crate) surface: TargetDesc,
    pub(crate) scene_valid: bool,
    pub(crate) pool: &'a dyn PoolState,
    pub(crate) pins: &'a FramePins,
}

/// Luật bị vi phạm (bảng 3.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlanErrorKind {
    /// K1: target tạm chưa khai.
    UnknownTarget,
    /// K2: đọc target chưa có nội dung.
    ReadBeforeWrite,
    /// K3: pass đọc chính target nó ghi hay resolve vào (so theo ô vật lý, không theo id).
    ReadWriteSame,
    /// K4: `Load` khi target chưa có nội dung.
    LoadWithoutContent,
    /// K5: đọc `Surface`.
    SurfaceRead,
    /// K6: resolve sai (số mẫu, cỡ, định dạng, usage: đích resolve thiếu `ATTACHMENT` hoặc có `TRANSIENT`; hoặc
    /// trên pass chép).
    ResolveMismatch,
    /// K7: đích của pass `Draw` không hợp pipeline: thiếu `ATTACHMENT`, định dạng khác định dạng đích, số mẫu
    /// ngoài {1, `MSAA_SAMPLES`}, `TRANSIENT` trên target 1 mẫu, hoặc target nhiều mẫu có usage ngoài
    /// `ATTACHMENT | TRANSIENT`.
    AttachmentMismatch,
    /// K8: pass chép sai usage, định dạng, số mẫu hay vùng. Chép vùng con không làm đích có nội dung (K2).
    CopyMismatch,
    /// K9: target lấy mẫu thiếu `SAMPLED`.
    NotSampled,
    /// K10: target tạm khai mà không được dùng: 1 mẫu thì không được ghi hoặc không được đọc; nhiều mẫu thì
    /// không pass nào resolve từ nó; depth thì không pass nào gắn nó.
    UnusedTransient,
    /// K11: ô chết, không `InUse`, không bị pin, sai mô tả, hoặc chủ bền không có ô.
    DeadTarget,
    /// K13 (WP-MSAA 3.4): target nhiều mẫu bị lấy mẫu (`reads`), hoặc pass vẽ vào nó không `Clear`, không
    /// `Discard` hay không resolve. Chép từ/vào nó là K8; `Load` trên attachment tạm (không bao giờ có nội
    /// dung vì `Discard`) là K4. Ngoại lệ: các đoạn của một lớp bị cắt (`PassWork::Segment`) lưu nội dung cho đoạn sau và
    /// nạp nội dung của đoạn trước, trên attachment không `TRANSIENT`; mỗi đoạn vẫn resolve.
    MultisampleMisuse,
    /// K14 (ADR 0020 QĐ-3): pass 3D (`PassWork::Scene3d`) thiếu depth, hay pass khác có depth; hoặc target depth không phải
    /// `Depth32Float`, khác cỡ hay số mẫu của đích vẽ, hay có usage khác `ATTACHMENT`.
    DepthMismatch,
    /// K15 (WP-LAYER-POOL 3.2.2): hai `TargetId` cùng một ô vật lý mà khoảng sống chồng nhau. Nội dung theo id (K2, K4)
    /// chỉ đúng khi target sau bắt đầu sau pass dùng cuối của target trước. Thay luật K12 cũ (mỗi ô một id).
    AliasOverlap,
    /// K16 (WP-BACKDROP 3.4): các đoạn của một lớp bị cắt không nối thành một pass: đoạn tiếp nối xoá đích, đổi đích hay
    /// lớp, lượt vẽ hở hoặc chồng, pass khác ghi đích giữa hai đoạn, hoặc thiếu đoạn đầu hay đoạn cuối.
    SegmentMismatch,
}

/// Số target tạm tối đa của một kế hoạch: mọi giá trị của `TargetId(u16)`.
// Người nhận: chỉ test (trần của `declare` là `u16::try_from`).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const MAX_TRANSIENTS: usize = 1 << 16;

/// Lý do `declare` từ chối một khai báo (kế hoạch không đổi).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DeclareError {
    /// Kế hoạch đã có `MAX_TRANSIENTS` target tạm: hết `TargetId`.
    TooMany,
}

/// Lỗi đầu tiên của kế hoạch: luật và pass (`None` cho K10, K15 và đoạn cuối thiếu ở K16, luật trên toàn kế hoạch).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PlanError {
    pub(crate) kind: PlanErrorKind,
    pub(crate) pass: Option<usize>,
}

/// Khoảng sống của target tạm (`[dùng đầu, dùng cuối]` theo chỉ số pass) và đỉnh byte của chúng.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Lifetimes {
    spans: Vec<(usize, usize)>,
    peak_bytes: u64,
}

impl Lifetimes {
    /// Khoảng sống của target `id`.
    // Người nhận: WP-BLUR (dùng chung texture theo khoảng sống); hôm nay chỉ test.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn span(&self, id: TargetId) -> Option<(usize, usize)> {
        self.spans.get(id.index()).copied()
    }

    /// `transient_peak_bytes`: max theo chỉ số pass của tổng byte target tạm đang sống.
    pub(crate) fn peak_bytes(&self) -> u64 {
        self.peak_bytes
    }
}

/// Kế hoạch của một lần thử vẽ.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct FramePlan {
    passes: Vec<PassDesc>,
    transients: Vec<TransientDecl>,
    /// Trần số target tạm, thấp hơn `MAX_TRANSIENTS` (chỉ test: hết `TargetId` mà không cần 65.536 texture).
    #[cfg(test)]
    limit: Option<usize>,
}

impl FramePlan {
    /// Kế hoạch rỗng.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Kế hoạch rỗng chỉ nhận `limit` target tạm (chỉ test); `None`: như [`FramePlan::new`].
    #[cfg(test)]
    pub(crate) fn limited(limit: Option<usize>) -> Self {
        Self {
            limit,
            ..Self::default()
        }
    }

    /// Khai target tạm ở ô `slot` của sổ pool. Lỗi thì kế hoạch không đổi: đã có `MAX_TRANSIENTS` target (`TooMany`).
    /// Hai target được khai chung một ô; `validate` đòi khoảng sống của chúng rời nhau (K15).
    pub(crate) fn declare(
        &mut self,
        desc: TargetDesc,
        kind: TargetKind,
        slot: PoolSlot,
    ) -> Result<TargetId, DeclareError> {
        let Ok(index) = u16::try_from(self.transients.len()) else {
            return Err(DeclareError::TooMany);
        };
        #[cfg(test)]
        if self.limit.is_some_and(|limit| usize::from(index) >= limit) {
            return Err(DeclareError::TooMany);
        }
        self.transients.push(TransientDecl { desc, kind, slot });
        Ok(TargetId(index))
    }

    /// Thêm pass vào cuối.
    pub(crate) fn push(&mut self, pass: PassDesc) {
        self.passes.push(pass);
    }

    /// Các pass theo thứ tự encode.
    pub(crate) fn passes(&self) -> &[PassDesc] {
        &self.passes
    }

    /// Các pass, sửa được (chỉ test: tiêm lỗi kế hoạch để chạy đường lùi của bản phát hành, `draw.rs`).
    #[cfg(test)]
    pub(crate) fn passes_mut(&mut self) -> &mut [PassDesc] {
        &mut self.passes
    }

    /// Các target tạm đã khai.
    pub(crate) fn transients(&self) -> &[TransientDecl] {
        &self.transients
    }

    /// Khai target của một viewport và thêm pass vẽ nó (xoá bằng nền `clear`, lưu); trả tham chiếu để lớp cha
    /// đưa vào `reads`. Pass con phải đứng trước pass cha (thứ tự hậu tố, 3.3). Lỗi của `declare` thì không
    /// thêm gì.
    #[cfg(test)]
    pub(crate) fn viewport(
        &mut self,
        desc: TargetDesc,
        slot: PoolSlot,
        layer: LayerIndex,
        clear: [f64; 4],
    ) -> Result<TargetRef, DeclareError> {
        let node = TreeNode {
            kind: NodeKind::Viewport,
            desc,
            slot,
            clear,
            children: 0,
        };
        self.node(&node, layer, Vec::new())
    }

    /// Khai target của nút `node` (loại theo `node.kind`) và thêm pass vẽ nó vào target đó: xoá bằng `node.clear`, lưu,
    /// lấy mẫu `reads` (target của các con trực tiếp, pass của chúng đã đứng trước: thứ tự hậu tố, WP-LAYER 3.5), nhóm
    /// timestamp theo loại. Trả tham chiếu để cha đưa vào `reads`. Lỗi của `declare` thì không thêm gì.
    pub(crate) fn node(
        &mut self,
        node: &TreeNode,
        layer: LayerIndex,
        reads: Vec<TargetRef>,
    ) -> Result<TargetRef, DeclareError> {
        if let NodeKind::Scene3d(slots) = node.kind {
            debug_assert!(reads.is_empty(), "ô 3D là lá");
            return self.scene3d(node, slots, layer);
        }
        let id = self.declare(node.desc, node.kind.target(), node.slot)?;
        self.push(PassDesc {
            target: TargetRef::Transient(id),
            load: Load::Clear(node.clear),
            store: Store::Store,
            resolve_to: None,
            depth: None,
            region: PixelRect::full(node.desc.size),
            reads,
            work: PassWork::Draw(layer),
            group: node.kind.group(),
        });
        Ok(TargetRef::Transient(id))
    }

    /// Như [`FramePlan::node`] cho ô 3D: khai ảnh kết quả, depth và attachment nếu có, rồi thêm pass có depth (K14). Lỗi thì
    /// các khai báo trước đó còn lại: [`FramePlan::tree`] xoá chúng cùng cây con, người gọi khác phải bỏ kế hoạch.
    fn scene3d(
        &mut self,
        node: &TreeNode,
        slots: Scene3dSlots,
        layer: LayerIndex,
    ) -> Result<TargetRef, DeclareError> {
        let size = node.desc.size;
        let samples = slots.attachment.map_or(1, |_| MSAA_SAMPLES);
        let result = self.declare(node.desc, node.kind.target(), node.slot)?;
        let depth = TargetDesc::depth(size, samples);
        let depth = self.declare(depth, TargetKind::Depth, slots.depth)?;
        let attachment = slots
            .attachment
            .map(|slot| {
                let desc = TargetDesc::msaa(size, node.desc.format);
                self.declare(desc, TargetKind::MsaaAttachment, slot)
            })
            .transpose()?;
        let result = TargetRef::Transient(result);
        self.push(
            PassDesc {
                target: result,
                load: Load::Clear(node.clear),
                store: Store::Store,
                resolve_to: None,
                depth: Some(TargetRef::Transient(depth)),
                region: PixelRect::full(size),
                reads: Vec::new(),
                work: PassWork::Scene3d(layer),
                group: node.kind.group(),
            }
            .through(attachment),
        );
        Ok(result)
    }

    /// Thêm pass của mọi nút có target của cây khung (WP-LAYER 3.5), theo đúng thứ tự hậu tố của `nodes`: nút `i` vẽ
    /// với `LayerIndex(i)` và lấy mẫu target của các con trực tiếp của nó; trả target các con của lớp chính. Nút có
    /// `skipped` bị bỏ cùng cả cây con của nó (`skipped` được ghi cho mọi nút con cháu, để bộ encode không ghép chúng).
    /// Sau khi khai target của nút, `attach(plan, i, cỡ)` có thể trả attachment nhiều mẫu mà pass vừa thêm vẽ qua
    /// ([`FramePlan::draw_last_through`]).
    ///
    /// Lỗi khai (của nút hay của `attach`): `strict` thì trả `Err(i)` ngay (người gọi dựng lại cả kế hoạch, như kế hoạch
    /// nhiều mẫu); không `strict` thì bỏ cả cây con của nút `i` (xoá các pass và target tạm của cây con đã thêm, để
    /// không còn target nào được ghi mà không ai đọc, K10), ghi `skipped` và báo `i` trong `failed`. Chế độ không
    /// chặt chỉ dùng khi `attach` không khai gì (khung 1 mẫu), nên phép xoá không bỏ attachment nào. Số con không tạo
    /// được rừng hậu tố (lỗi của bộ dựng): mọi nút bị bỏ.
    pub(crate) fn tree(
        &mut self,
        nodes: &[TreeNode],
        skipped: &mut [bool],
        strict: bool,
        mut attach: impl FnMut(&mut Self, usize, (u32, u32)) -> Result<Option<TargetId>, DeclareError>,
    ) -> Result<TreeOutcome, usize> {
        let mut outcome = TreeOutcome {
            root_reads: Vec::new(),
            failed: Vec::new(),
        };
        let Some(parents) = tree_parents(nodes.iter().map(|node| node.children)) else {
            debug_assert!(false, "số con của cây khung không tạo được rừng hậu tố");
            skipped.iter_mut().for_each(|skip| *skip = true);
            return Ok(outcome);
        };
        // Cha đứng sau con: duyệt ngược để cờ bỏ của cha lan xuống mọi con cháu.
        for i in (0..nodes.len()).rev() {
            if let Some(parent) = parents[i]
                && skipped[parent]
            {
                skipped[i] = true;
            }
        }
        // Cây con của nút `i` là đoạn liền `[first[i], i]` của danh sách hậu tố.
        let mut first: Vec<usize> = (0..nodes.len()).collect();
        for (child, parent) in parents.iter().enumerate() {
            if let Some(parent) = *parent {
                first[parent] = first[parent].min(first[child]);
            }
        }
        let mut reads: Vec<Vec<TargetRef>> = vec![Vec::new(); nodes.len()];
        let mut marks = Vec::with_capacity(nodes.len());
        for (i, node) in nodes.iter().enumerate() {
            marks.push((self.passes.len(), self.transients.len()));
            if skipped[i] {
                continue;
            }
            let index = LayerIndex(u32::try_from(i).unwrap_or(u32::MAX));
            let declared = self
                .node(node, index, std::mem::take(&mut reads[i]))
                .and_then(|target| {
                    if node.kind.is_2d()
                        && let Some(id) = attach(self, i, node.desc.size)?
                    {
                        self.draw_last_through(id);
                    }
                    Ok(target)
                });
            match declared {
                Ok(target) => match parents[i] {
                    Some(parent) => reads[parent].push(target),
                    None => outcome.root_reads.push(target),
                },
                Err(_) if strict => return Err(i),
                Err(_) => {
                    let (passes, transients) = marks[first[i]];
                    self.passes.truncate(passes);
                    self.transients.truncate(transients);
                    skipped[first[i]..=i]
                        .iter_mut()
                        .for_each(|skip| *skip = true);
                    outcome.failed.push(i);
                }
            }
        }
        Ok(outcome)
    }

    /// Pass vừa thêm vẽ qua attachment nhiều mẫu `attachment` đã khai: viewport khai đích TRƯỚC attachment, nên đích khai
    /// không được thì không có attachment thừa (K10).
    pub(crate) fn draw_last_through(&mut self, attachment: TargetId) {
        if let Some(pass) = self.passes.pop() {
            self.passes.push(pass.through(Some(attachment)));
        }
    }

    /// Số mẫu mà pass của lớp chính vẽ ở kế hoạch này (số mẫu của attachment nó vẽ vào); 1 khi nó vẽ thẳng lên đích hay
    /// lên `R`, hoặc khi không có pass vẽ lớp chính (C).
    pub(crate) fn root_samples(&self) -> u32 {
        self.passes
            .iter()
            .rev()
            .find(|pass| {
                pass.group == PassGroup::Scene
                    && matches!(pass.work, PassWork::Draw(_) | PassWork::Segment(_))
            })
            .and_then(|pass| match pass.target {
                TargetRef::Transient(id) => self.transients.get(id.index()),
                TargetRef::Surface | TargetRef::Persistent(_) => None,
            })
            .map_or(1, |decl| decl.desc.samples)
    }

    /// Thêm pass của lớp chính theo `path` (bảng 3.3): pass `Draw` cuối (đích `Surface` ở D, `R` ở F/P), rồi
    /// `Copy` của `R` lên đích ở F/P/C. `reads`: target viewport lớp chính lấy mẫu. `surface_size`: cỡ đích
    /// (cũng là cỡ `R`), vùng chép là cả đích. `attachment`: target nhiều mẫu đã khai mà pass `Draw` vẽ vào
    /// (`Discard`) rồi resolve vào đích thật của nó (WP-MSAA 3.3); `None`: vẽ thẳng, 1 mẫu. P nạp nội dung cũ nên
    /// không đi cùng attachment (K13 từ chối, I-9).
    pub(crate) fn root(
        &mut self,
        path: PlanPath,
        layer: LayerIndex,
        clear: [f64; 4],
        reads: Vec<TargetRef>,
        surface_size: (u32, u32),
        attachment: Option<TargetId>,
    ) {
        let full = PixelRect::full(surface_size);
        let scene = TargetRef::Persistent(TargetOwner::Scene);
        let draw = |target, load, region, reads| {
            PassDesc {
                target,
                load,
                store: Store::Store,
                resolve_to: None,
                depth: None,
                region,
                reads,
                work: PassWork::Draw(layer),
                group: PassGroup::Scene,
            }
            .through(attachment)
        };
        match path {
            PlanPath::Direct => {
                self.push(draw(TargetRef::Surface, Load::Clear(clear), full, reads));
                return;
            }
            PlanPath::Full => self.push(draw(scene, Load::Clear(clear), full, reads)),
            PlanPath::Partial(region) => self.push(draw(scene, Load::Load, region, reads)),
            PlanPath::Cached => {}
        }
        self.push(PassDesc {
            target: TargetRef::Surface,
            load: Load::Load,
            store: Store::Store,
            resolve_to: None,
            depth: None,
            region: full,
            reads: Vec::new(),
            work: PassWork::Copy {
                src: scene,
                rect: full,
                dst_origin: (0, 0),
            },
            group: PassGroup::Scene,
        });
    }

    /// Như [`FramePlan::root`] ở đường F, nhưng pass vẽ `R` bị cắt trước lượt vẽ của mỗi `cuts` (tăng dần theo `at`,
    /// WP-BACKDROP 3.4): mỗi chỗ cắt chép hộp của `R` ra target tạm, và đoạn sau nó đọc bản chép. Mọi đoạn khai cả `reads`
    /// của lớp. Qua `attachment`, mỗi đoạn resolve vào `R` và để lại nội dung nhiều mẫu cho đoạn sau. Không có chỗ cắt:
    /// đúng kế hoạch của `root`.
    // Người nhận: bb5; hôm nay chỉ test.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn root_cut(
        &mut self,
        layer: LayerIndex,
        clear: [f64; 4],
        reads: Vec<TargetRef>,
        surface_size: (u32, u32),
        attachment: Option<TargetId>,
        cuts: &[RootCut],
    ) {
        if cuts.is_empty() {
            self.root(
                PlanPath::Full,
                layer,
                clear,
                reads,
                surface_size,
                attachment,
            );
            return;
        }
        let scene = TargetRef::Persistent(TargetOwner::Scene);
        for i in 0..=cuts.len() {
            let before = i.checked_sub(1).map(|i| cuts[i]);
            let next = cuts.get(i);
            let copied = before.map(|cut| TargetRef::Transient(cut.copy));
            let mut pass = PassDesc {
                target: scene,
                load: before.map_or(Load::Clear(clear), |_| Load::Load),
                store: Store::Store,
                resolve_to: None,
                depth: None,
                region: PixelRect::full(surface_size),
                reads: reads.iter().copied().chain(copied).collect(),
                work: PassWork::Segment(Segment {
                    layer,
                    first: before.map_or(0, |cut| cut.at),
                    end: next.map_or(u32::MAX, |cut| cut.at),
                    continues: before.is_some(),
                    last: next.is_none(),
                }),
                group: PassGroup::Scene,
            }
            .through(attachment);
            if next.is_some() {
                pass.store = Store::Store;
            }
            self.push(pass);
            if let Some(cut) = next {
                self.push(PassDesc {
                    target: TargetRef::Transient(cut.copy),
                    load: Load::Load,
                    store: Store::Store,
                    resolve_to: None,
                    depth: None,
                    region: cut.rect,
                    reads: Vec::new(),
                    work: PassWork::Copy {
                        src: scene,
                        rect: cut.rect,
                        dst_origin: (0, 0),
                    },
                    group: PassGroup::Scene,
                });
            }
        }
        // `R` lên đích: như mọi đường không vẽ thẳng.
        let none = Vec::new();
        self.root(PlanPath::Cached, layer, clear, none, surface_size, None);
    }

    /// Khoảng sống `(pass dùng đầu, pass dùng cuối)` của từng target tạm, theo thứ tự khai. Chỉ đọc cấu trúc của kế
    /// hoạch (không sổ, không luật nào): id chưa khai bị bỏ qua (K1 báo ở `validate`); target không pass nào dùng có
    /// đầu > cuối (K10 báo ở `validate`).
    pub(crate) fn spans(&self) -> Vec<(usize, usize)> {
        let mut spans = vec![(usize::MAX, 0); self.transients.len()];
        for (i, pass) in self.passes.iter().enumerate() {
            for r in pass.refs() {
                if let TargetRef::Transient(id) = r
                    && let Some((first, last)) = spans.get_mut(id.index())
                {
                    *first = (*first).min(i);
                    *last = i;
                }
            }
        }
        spans
    }

    /// Có hai target cùng một ô mà khoảng sống chồng nhau (K15). Gọi sau K10: mọi target đều được dùng. Xếp theo ô rồi
    /// theo pass đầu thì chỉ cần so hai target kề nhau.
    fn overlapping_alias(&self, spans: &[(usize, usize)]) -> bool {
        let mut by_slot: Vec<_> = self
            .transients
            .iter()
            .zip(spans)
            .map(|(decl, &(first, last))| (decl.slot, first, last))
            .collect();
        by_slot.sort_unstable();
        by_slot
            .windows(2)
            .any(|pair| pair[0].0 == pair[1].0 && pair[1].1 <= pair[0].2)
    }

    /// Kiểm K1–K11, K13, K14 và K16 theo thứ tự pass; trong một pass theo thứ tự K1, K11, K5, K3, K13 (lấy mẫu), K2,
    /// K4, K6, K7, K13 (thao tác), K16, K14, K8, K9; sau pass cuối là K16 (thiếu đoạn cuối), K10 rồi K15. K13 tách hai nửa để mỗi nửa có lỗi riêng: lấy
    /// mẫu attachment đứng trước K2 (attachment không bao giờ có nội dung nên K2 sẽ che nó), thao tác đứng sau
    /// K6/K7 (resolve và pipeline sai được báo bằng luật của chúng). Trả lỗi đầu tiên, hoặc khoảng sống khi
    /// hợp lệ.
    pub(crate) fn validate(&self, env: &PlanEnv<'_>) -> Result<Lifetimes, PlanError> {
        let n = self.transients.len();
        // Nội dung hiện có của từng target: tạm, `R`, đích.
        let mut content = Content {
            transients: vec![false; n],
            scene: env.scene_valid,
            surface: false,
        };
        let mut written = vec![false; n];
        let mut read = vec![false; n];
        // Target nhiều mẫu đã được resolve, hoặc depth đã được gắn vào một pass (K10 của hai loại không bao giờ được đọc).
        let mut resolved = vec![false; n];
        // Đoạn gần nhất của lớp bị cắt mà chưa phải đoạn cuối (K16).
        let mut open: Option<(&PassDesc, Segment)> = None;
        for (i, pass) in self.passes.iter().enumerate() {
            let fail = |kind| {
                Err(PlanError {
                    kind,
                    pass: Some(i),
                })
            };
            // K1
            if pass
                .refs()
                .any(|r| matches!(r, TargetRef::Transient(id) if id.index() >= n))
            {
                return fail(PlanErrorKind::UnknownTarget);
            }
            // K11
            if pass.refs().any(|r| !self.live(r, env)) {
                return fail(PlanErrorKind::DeadTarget);
            }
            // K5
            if pass.sources().any(|r| r == TargetRef::Surface) {
                return fail(PlanErrorKind::SurfaceRead);
            }
            // K3, theo ô vật lý: hai id trỏ cùng một ô là cùng một target.
            let writes = self.physical(pass.target);
            let resolves = pass.resolve_to.map(|r| self.physical(r));
            let depth = pass.depth.map(|r| self.physical(r));
            if pass
                .sources()
                .map(|r| self.physical(r))
                .any(|r| r == writes || Some(r) == resolves || Some(r) == depth)
            {
                return fail(PlanErrorKind::ReadWriteSame);
            }
            // K13, lấy mẫu: không pass nào đọc attachment nhiều mẫu qua bind group.
            if pass
                .reads
                .iter()
                .any(|&r| self.desc(r, env).is_some_and(|d| d.samples > 1))
            {
                return fail(PlanErrorKind::MultisampleMisuse);
            }
            // K2
            if pass.sources().any(|r| !content.has(r)) {
                return fail(PlanErrorKind::ReadBeforeWrite);
            }
            // Render pass: `Draw` và pass hiệu ứng, cùng luật.
            let is_draw = !matches!(pass.work, PassWork::Copy { .. });
            // K4
            if is_draw && pass.load == Load::Load && !content.has(pass.target) {
                return fail(PlanErrorKind::LoadWithoutContent);
            }
            let Some(target) = self.desc(pass.target, env) else {
                return fail(PlanErrorKind::DeadTarget);
            };
            // K6. Đích resolve là target 1 mẫu: như K7 với đích vẽ 1 mẫu, không được có `TRANSIENT` (K7 chỉ xét
            // `pass.target`, nên đích resolve phải được kiểm ở đây).
            if let Some(resolve) = pass.resolve_to {
                let ok = is_draw
                    && self.desc(resolve, env).is_some_and(|r| {
                        target.samples > 1
                            && r.samples == 1
                            && r.size == target.size
                            && r.format == target.format
                            && r.usage.contains(TargetUsage::ATTACHMENT)
                            && !r.usage.contains(TargetUsage::TRANSIENT)
                    });
                if !ok {
                    return fail(PlanErrorKind::ResolveMismatch);
                }
            }
            // K7
            let usage_fits = match target.samples {
                1 => !target.usage.contains(TargetUsage::TRANSIENT),
                MSAA_SAMPLES => TargetUsage::ATTACHMENT
                    .union(TargetUsage::TRANSIENT)
                    .contains(target.usage),
                _ => false,
            };
            if is_draw
                && !(target.usage.contains(TargetUsage::ATTACHMENT)
                    && target.format == env.surface.format
                    && usage_fits)
            {
                return fail(PlanErrorKind::AttachmentMismatch);
            }
            // K13, thao tác: pass vẽ vào attachment nhiều mẫu xoá, bỏ nội dung và resolve (I-3); chỉ đoạn của lớp bị cắt được
            // nạp nội dung đoạn trước và lưu cho đoạn sau, và attachment `TRANSIENT` không giữ được nội dung đó.
            let (loads, stores) = match pass.work {
                PassWork::Segment(segment) => (segment.continues, !segment.last),
                _ => (false, false),
            };
            let kept = (loads || stores) && target.usage.contains(TargetUsage::TRANSIENT);
            if is_draw
                && target.samples > 1
                && ((pass.load == Load::Load) != loads
                    || (pass.store == Store::Store) != stores
                    || pass.resolve_to.is_none()
                    || kept)
            {
                return fail(PlanErrorKind::MultisampleMisuse);
            }
            // K16
            if !pass.joins(open) {
                return fail(PlanErrorKind::SegmentMismatch);
            }
            if let PassWork::Segment(segment) = pass.work {
                open = (!segment.last).then_some((pass, segment));
            }
            // K14
            let is_3d = matches!(pass.work, PassWork::Scene3d(_));
            if pass.depth.is_some() != is_3d {
                return fail(PlanErrorKind::DepthMismatch);
            }
            if let Some(depth) = pass.depth {
                let ok = self.desc(depth, env).is_some_and(|d| {
                    d.format == TargetFormat::Depth32Float
                        && d.size == target.size
                        && d.samples == target.samples
                        && d.usage == TargetUsage::ATTACHMENT
                });
                if !ok {
                    return fail(PlanErrorKind::DepthMismatch);
                }
                if let TargetRef::Transient(id) = depth {
                    resolved[id.index()] = true;
                }
            }
            // K8
            if let PassWork::Copy {
                src,
                rect,
                dst_origin,
            } = pass.work
            {
                let ok = self.desc(src, env).is_some_and(|s| {
                    s.usage.contains(TargetUsage::COPY_SRC)
                        && target.usage.contains(TargetUsage::COPY_DST)
                        && s.format == target.format
                        && s.samples == 1
                        && target.samples == 1
                        && inside(rect, s.size)
                        && fits(rect, dst_origin, target.size)
                });
                if !ok {
                    return fail(PlanErrorKind::CopyMismatch);
                }
            }
            // K9
            if pass.reads.iter().any(|&r| {
                !self
                    .desc(r, env)
                    .is_some_and(|d| d.usage.contains(TargetUsage::SAMPLED))
            }) {
                return fail(PlanErrorKind::NotSampled);
            }
            // Pass hợp lệ: ghi nhận đọc, ghi, khoảng sống.
            for r in pass.sources() {
                if let TargetRef::Transient(id) = r {
                    read[id.index()] = true;
                }
            }
            // Pass `Draw` (xoá hoặc nạp cả đích) có nội dung khi `Store`. `Copy` chỉ ghi hộp đích: đích có nội dung
            // toàn bộ khi hộp đó phủ cả đích, hoặc khi đích vốn đã có; chép vùng con vào đích chưa có nội dung để
            // nó vẫn chưa có (đọc nó là lỗi K2).
            let stored = match pass.work {
                PassWork::Draw(_) | PassWork::Segment(_) | PassWork::Effect(_) => {
                    pass.store == Store::Store
                }
                PassWork::Scene3d(_) => pass.store == Store::Store,
                PassWork::Copy {
                    rect, dst_origin, ..
                } => {
                    let (_, _, w, h) = rect.scissor();
                    (dst_origin == (0, 0) && (w, h) == target.size) || content.has(pass.target)
                }
            };
            content.set(pass.target, stored);
            if let Some(resolve) = pass.resolve_to {
                content.set(resolve, true);
                if let TargetRef::Transient(id) = pass.target {
                    resolved[id.index()] = true;
                }
            }
            for r in [Some(pass.target), pass.resolve_to].into_iter().flatten() {
                if let TargetRef::Transient(id) = r
                    && content.has(r)
                {
                    written[id.index()] = true;
                }
            }
        }
        // K16: đoạn cuối phải có.
        if open.is_some() {
            return Err(PlanError {
                kind: PlanErrorKind::SegmentMismatch,
                pass: None,
            });
        }
        // K10: target 1 mẫu phải được ghi và được đọc; target nhiều mẫu không bao giờ được đọc (K13) nên thay
        // bằng: có ít nhất một pass resolve từ nó. Depth cũng vậy, ở mọi số mẫu: có ít nhất một pass gắn nó.
        let unused = |id: usize| {
            let desc = self.transients[id].desc;
            if desc.samples > 1 || desc.format == TargetFormat::Depth32Float {
                !resolved[id]
            } else {
                !written[id] || !read[id]
            }
        };
        if (0..n).any(unused) {
            return Err(PlanError {
                kind: PlanErrorKind::UnusedTransient,
                pass: None,
            });
        }
        // K15
        let spans = self.spans();
        if self.overlapping_alias(&spans) {
            return Err(PlanError {
                kind: PlanErrorKind::AliasOverlap,
                pass: None,
            });
        }
        // Đỉnh: cộng byte ở pass dùng đầu, trừ sau pass dùng cuối.
        let mut starts = vec![0u64; self.passes.len()];
        let mut ends = vec![0u64; self.passes.len()];
        for (decl, &(first, last)) in self.transients.iter().zip(&spans) {
            starts[first] = starts[first].saturating_add(decl.desc.bytes());
            ends[last] = ends[last].saturating_add(decl.desc.bytes());
        }
        let (mut live, mut peak) = (0u64, 0u64);
        for (start, end) in starts.iter().zip(&ends) {
            live = live.saturating_add(*start);
            peak = peak.max(live);
            live = live.saturating_sub(*end);
        }
        Ok(Lifetimes {
            spans,
            peak_bytes: peak,
        })
    }

    /// K11 cho một tham chiếu.
    fn live(&self, r: TargetRef, env: &PlanEnv<'_>) -> bool {
        match r {
            TargetRef::Surface => true,
            TargetRef::Transient(id) => self.transients.get(id.index()).is_some_and(|decl| {
                env.pool.lent(decl.slot) == Some(decl.desc) && env.pins.contains(decl.slot)
            }),
            TargetRef::Persistent(owner) => env.pool.persistent_desc(owner).is_some(),
        }
    }

    /// Ô vật lý của một tham chiếu (K3). Gọi sau K1: id chưa khai không tới đây.
    fn physical(&self, r: TargetRef) -> Physical {
        match r {
            TargetRef::Surface => Physical::Surface,
            TargetRef::Transient(id) => Physical::Slot(
                self.transients
                    .get(id.index())
                    .map_or(PoolSlot(u32::MAX), |decl| decl.slot),
            ),
            TargetRef::Persistent(owner) => Physical::Owner(owner),
        }
    }

    fn desc(&self, r: TargetRef, env: &PlanEnv<'_>) -> Option<TargetDesc> {
        match r {
            TargetRef::Surface => Some(env.surface),
            TargetRef::Transient(id) => self.transients.get(id.index()).map(|decl| decl.desc),
            TargetRef::Persistent(owner) => env.pool.persistent_desc(owner),
        }
    }
}

/// `rect` không rỗng và nằm trong đích cỡ `size`.
fn inside(rect: PixelRect, size: (u32, u32)) -> bool {
    rect.intersect(PixelRect::full(size)) == Some(rect)
}

/// Hộp cùng cỡ với `rect`, góc ở `origin`, nằm trong đích cỡ `size`.
fn fits(rect: PixelRect, origin: (u32, u32), size: (u32, u32)) -> bool {
    let (_, _, w, h) = rect.scissor();
    let end = |start: u32, len: u32| u64::from(start) + u64::from(len);
    end(origin.0, w) <= u64::from(size.0) && end(origin.1, h) <= u64::from(size.1)
}

/// Ô vật lý mà một `TargetRef` trỏ tới. Ô tạm khác ô bền: K11 đòi ô tạm đang `InUse`, ô bền không bao giờ
/// `InUse` (P-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Physical {
    Surface,
    Slot(PoolSlot),
    Owner(TargetOwner),
}

/// Nội dung hiện có của từng target trong lúc duyệt kế hoạch.
struct Content {
    transients: Vec<bool>,
    scene: bool,
    surface: bool,
}

impl Content {
    fn has(&self, r: TargetRef) -> bool {
        match r {
            TargetRef::Surface => self.surface,
            TargetRef::Transient(id) => self.transients.get(id.index()).copied().unwrap_or(false),
            TargetRef::Persistent(TargetOwner::Scene) => self.scene,
        }
    }

    fn set(&mut self, r: TargetRef, valid: bool) {
        match r {
            TargetRef::Surface => self.surface = valid,
            TargetRef::Transient(id) => {
                if let Some(slot) = self.transients.get_mut(id.index()) {
                    *slot = valid;
                }
            }
            TargetRef::Persistent(TargetOwner::Scene) => self.scene = valid,
        }
    }
}

/// Trạng thái một lần thử vẽ (bảng 4.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlanPhase {
    Building,
    Sealed,
    /// `validate` lỗi (bản phát hành): bỏ nhóm lỗi rồi kiểm lại đúng một lần.
    Rejected,
    Encoded,
    Submitted,
    Discarded,
    Retired,
}

/// Sự kiện của một lần thử vẽ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlanStep {
    /// `declare`, `push`, cấp ô, bỏ viewport.
    Edit,
    Validate {
        ok: bool,
    },
    /// Bỏ nhóm lỗi (C-9) và kiểm lại; còn lỗi thì khung đi D không viewport. Cả hai thành `Sealed`.
    Revalidate,
    Encode,
    /// `Gpu::submit_frame`.
    Submit,
    /// `Gpu::discard_frame` (vẽ lại vì atlas đầy).
    Discard,
    /// `targets.end_frame`, nhả pin, trả nợ.
    EndFrame,
}

/// Sự kiện cấm ở trạng thái hiện tại (bản debug: `debug_assert` ở người gọi).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Forbidden {
    pub(crate) phase: PlanPhase,
    pub(crate) step: PlanStep,
}

impl PlanPhase {
    /// Trạng thái sau `step`, hoặc `Forbidden` (trạng thái không đổi).
    pub(crate) fn step(self, step: PlanStep) -> Result<Self, Forbidden> {
        use PlanPhase as P;
        use PlanStep as S;
        match (self, step) {
            (P::Building, S::Edit) => Ok(P::Building),
            (P::Building, S::Validate { ok: true }) => Ok(P::Sealed),
            (P::Building, S::Validate { ok: false }) => Ok(P::Rejected),
            (P::Rejected, S::Revalidate) => Ok(P::Sealed),
            (P::Sealed, S::Encode) => Ok(P::Encoded),
            (P::Encoded, S::Submit) => Ok(P::Submitted),
            (P::Encoded, S::Discard) => Ok(P::Discarded),
            (P::Submitted | P::Discarded, S::EndFrame) => Ok(P::Retired),
            _ => Err(Forbidden { phase: self, step }),
        }
    }
}
