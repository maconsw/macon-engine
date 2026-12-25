//! Sổ tài nguyên của pool target, chế độ bóng (`changes/WP-LAYER-POOL.md` 3.3.3, bước pb1): mỗi ô của [`PoolBook`] có
//! đúng một mục trong một [`ResourceLedger`] riêng của pool, cùng chỉ số. Sổ này không từ chối gì (trần `u64::MAX`) và
//! không đổi quyết định nào của pool; nó hạch toán byte theo loại, byte chờ GPU của ô đã thả, và là chủ DUY NHẤT của
//! hạn mức mềm `macon.viewport_pool` (`retain`, `unretain`).
//!
//! Bất biến, kiểm sau mỗi thao tác ở bản debug ([`PoolLedger::assert_matches`]): I-L1 (byte sổ theo loại = byte ô), I-L2 (hạn
//! mức mềm: phần ô đã đặt trước = phần sổ giữ). Thuần CPU, không `wgpu`.
//!
//! [`PoolBook`]: super::book::PoolBook

use super::book::{Slot, TargetKind};
use crate::resource::ResourceBudget;
use crate::resource::ledger::{
    EngineCache, HeldGrant, ReserveRequest, ResourceId, ResourceKind, ResourceLedger, Retention,
};

/// Loại tài nguyên (ADR 0015 QĐ-3) của ô tạo cho `kind`. Target lớp là target tạm của hiệu ứng (Q-P2). Depth cùng nhóm
/// với attachment nhiều mẫu: chỉ là attachment, mỗi pass xoá rồi bỏ.
const fn resource_kind(kind: TargetKind) -> ResourceKind {
    match kind {
        TargetKind::Viewport => ResourceKind::ViewportTarget,
        TargetKind::Scene => ResourceKind::SceneTarget,
        TargetKind::MsaaAttachment | TargetKind::Depth => ResourceKind::MsaaAttachment,
        TargetKind::Layer | TargetKind::EffectTransient => ResourceKind::EffectTransient,
    }
}

/// Mục sổ của một ô.
enum Creation {
    /// Ô tạo trong lần thử đang chạy: byte ở `reserved` của sổ tới [`PoolLedger::commit_created`].
    Pending(HeldGrant),
    Committed(ResourceId),
    /// Sổ không ghi được ô (tổng byte tràn `u64`): ô vẫn sống như không có sổ, nhưng không giữ lại được trong cache.
    Untracked,
}

/// Phần của một ô trong sổ bóng.
struct Entry {
    creation: Creation,
    /// Loại lúc tạo: ô rảnh dùng lại cho loại khác không đổi mục sổ.
    kind: ResourceKind,
    bytes: u64,
    /// Submit lớn nhất đã dùng ô; ô chưa submit lần nào: submit gần nhất lúc tạo.
    last_submit: u64,
}

/// Sổ bóng của pool. Mảng mục song song với mảng ô của `PoolBook`.
pub(super) struct PoolLedger {
    ledger: ResourceLedger,
    entries: Vec<Option<Entry>>,
    /// Submit gần nhất của bộ vẽ mà pool biết.
    submit: u64,
}

impl PoolLedger {
    pub(super) fn new() -> Self {
        Self {
            ledger: ResourceLedger::new(ResourceBudget::new(u64::MAX, u64::MAX)),
            entries: Vec::new(),
            submit: 0,
        }
    }

    /// Ô `i` vừa được tạo cho `kind`, `bytes` byte.
    pub(super) fn create(&mut self, i: usize, kind: TargetKind, bytes: u64) {
        let kind = resource_kind(kind);
        // Sổ bóng không bao giờ tự đuổi ô nào của pool.
        let deny_all = |_: ResourceId| false;
        let creation = match self.ledger.try_reserve(
            ReserveRequest::new(kind, Retention::Frame, bytes),
            &deny_all,
        ) {
            Ok(grant) => Creation::Pending(grant.object_created()),
            Err(_) => Creation::Untracked,
        };
        if self.entries.len() <= i {
            self.entries.resize_with(i + 1, || None);
        }
        debug_assert!(self.entries[i].is_none(), "ô mới đè mục sổ còn sống");
        self.entries[i] = Some(Entry {
            creation,
            kind,
            bytes,
            last_submit: self.submit,
        });
    }

    /// Lần thử đã đóng khung: mọi ô vừa tạo thành mục sống, với mọi kết quả của lần thử (đối tượng GPU đã có).
    pub(super) fn commit_created(&mut self) {
        for slot in &mut self.entries {
            if let Some(Entry {
                creation: Creation::Pending(_),
                ..
            }) = slot
                && let Some(mut entry) = slot.take()
            {
                if let Creation::Pending(held) = entry.creation {
                    entry.creation = Creation::Committed(held.commit());
                }
                *slot = Some(entry);
            }
        }
    }

    /// Giữ ô `i` lại trong `cache`: đặt trước hạn mức mềm đúng một lần. `false`: bị từ chối, không gì đổi.
    pub(super) fn retain(&mut self, i: usize, cache: &EngineCache) -> bool {
        self.committed(i)
            .is_some_and(|id| self.ledger.retain(id, cache))
    }

    /// Trả đặt trước của ô `i`; ô vẫn sống.
    pub(super) fn unretain(&mut self, i: usize) {
        let released = self.committed(i).is_some_and(|id| self.ledger.unretain(id));
        debug_assert!(released, "ô đã đặt trước không có trong hạn mức mềm");
    }

    fn committed(&self, i: usize) -> Option<ResourceId> {
        match self.entries.get(i)?.as_ref()?.creation {
            Creation::Committed(id) => Some(id),
            Creation::Pending(_) | Creation::Untracked => None,
        }
    }

    /// Ô `i` bị thả, handle GPU thả ngay sau đó: hạn mức mềm trả ngay, byte chờ GPU xong submit cuối đã dùng ô.
    pub(super) fn release(&mut self, i: usize) {
        let Some(entry) = self.entries.get_mut(i).and_then(Option::take) else {
            debug_assert!(false, "thả ô không có mục sổ");
            return;
        };
        let ticket = match entry.creation {
            Creation::Pending(held) => held.begin_release(entry.last_submit),
            Creation::Committed(id) => match self.ledger.begin_release(id, entry.last_submit) {
                Ok(ticket) => ticket,
                Err(_) => {
                    debug_assert!(false, "mục sổ của ô sống đã mất");
                    return;
                }
            },
            Creation::Untracked => return,
        };
        let confirmed = self.ledger.confirm_released(ticket).is_ok();
        debug_assert!(confirmed, "phiếu của chính sổ này bị từ chối");
        self.ledger.maintain();
    }

    /// Submit `mark` vừa gửi, dùng các ô mà `used` nhận.
    pub(super) fn note_submit(&mut self, mark: u64, used: impl Fn(usize) -> bool) {
        self.submit = mark;
        for (i, entry) in self.entries.iter_mut().enumerate() {
            if let Some(entry) = entry
                && used(i)
            {
                entry.last_submit = mark;
            }
        }
    }

    /// Dồn mảng mục như `PoolBook` dồn mảng ô.
    pub(super) fn compact(&mut self) {
        self.entries.retain(Option::is_some);
    }

    pub(super) fn ledger(&self) -> &ResourceLedger {
        &self.ledger
    }

    pub(super) fn ledger_mut(&mut self) -> &mut ResourceLedger {
        &mut self.ledger
    }

    /// I-L1 và I-L2 với các ô `slots` của `PoolBook` (`debug_assert`: bản phát hành không duyệt gì).
    pub(super) fn assert_matches(&self, slots: &[Option<Slot>], cache: Option<&EngineCache>) {
        if !cfg!(debug_assertions) {
            return;
        }
        let snapshot = self.ledger.snapshot();
        let mut held = [0_u64; crate::resource::ledger::KIND_COUNT];
        let (mut pending, mut soft) = (0_u64, 0_u64);
        for i in 0..slots.len().max(self.entries.len()) {
            let slot = slots.get(i).and_then(Option::as_ref);
            let entry = self.entries.get(i).and_then(Option::as_ref);
            debug_assert_eq!(slot.is_some(), entry.is_some(), "I-L1: ô {i} và mục sổ");
            let (Some(slot), Some(entry)) = (slot, entry) else {
                continue;
            };
            debug_assert_eq!(slot.desc.bytes(), entry.bytes, "I-L1: byte ô {i}");
            soft += slot.reserved_bytes();
            match entry.creation {
                Creation::Committed(_) => held[entry.kind.index()] += entry.bytes,
                Creation::Pending(_) => pending += entry.bytes,
                Creation::Untracked => {}
            }
        }
        debug_assert_eq!(snapshot.held, held, "I-L1: byte theo loại");
        debug_assert_eq!(snapshot.reserved, pending, "I-L1: byte ô vừa tạo");
        if let Some(cache) = cache {
            debug_assert_eq!(self.ledger.held_cache(cache), soft, "I-L2: sổ pool");
            #[cfg(test)]
            assert_eq!(cache.held(), soft, "I-L2: MemoryLedger");
        }
    }
}
