//! Bảng tay cầm có thế hệ dùng chung cho tài nguyên của một bộ vẽ (ADR 0015 QĐ-2).
//!
//! Tổng quát hoá `ImageTable` cũ của `graphics/image.rs`: tay cầm `(context, index, generation)`,
//! ô có generation chạm `u32::MAX` bị loại (không quay vòng), tay cầm giả, đã huỷ hoặc của bộ vẽ
//! khác là [`Error::InvalidHandle`], không panic. **Không** có ngân sách byte riêng: bảng chỉ
//! cấp/tra/thu hồi ô, byte đi qua sổ `ResourceLedger` (ADR 0014 4.6, K3 của ADR 0013).
//!
//! Mỗi mục mang `content_revision` (ADR 0015 QĐ-13): bộ đếm 64 bit chung của bảng, tăng đơn điệu,
//! không quay vòng; mỗi lần nhận mục mới, đổi nội dung ([`ResourceTable::bump_revision`]) hay thu
//! hồi ([`ResourceTable::remove`]) lấy một giá trị mới. Thao tác thất bại không đổi bộ đếm.
//!
//! # Cạn revision (bão hoà)
//! Bộ đếm tới [`SATURATED_REVISION`] (`u64::MAX`) thì **bão hoà**: mọi lần đổi sau đó (nhận mục,
//! đổi nội dung, thu hồi) vẫn thành công và lấy đúng giá trị đó. Cạn revision không bao giờ chặn
//! việc báo lỗi hay thu hồi. Từ lúc đó revision không còn phân biệt phiên bản: bên dùng revision
//! (cache, damage) phải coi [`SATURATED_REVISION`] là **luôn không hợp lệ** (luôn hỏng). Người gọi
//! sắp tạo nội dung mới (ghi GPU) hỏi trước bằng [`ResourceTable::reserve_revision`], hàm này báo lỗi
//! khi không còn revision phân biệt.
//!
//! # Dành ô trước (Codex wp-t1-r3 #1)
//! Ô của bảng là tài nguyên không đảo ngược được sau khi đối tượng GPU đã tồn tại. Người gọi sắp
//! tạo đối tượng GPU dành ô **trước** bằng [`ResourceTable::reserve_slot`] (hàm duy nhất của bảng có
//! thể báo "bảng đầy"), rồi sau khi đối tượng tồn tại điền ô bằng [`ResourceTable::insert_reserved`],
//! hàm **không thể lỗi**. Bỏ việc trước khi điền thì trả ô bằng [`ResourceTable::cancel_reservation`].
//! [`SlotReservation`] không `Clone`, không `Copy`, mang kiểu phần tử của bảng **và id của chính bảng
//! đã dành nó** (Codex wp-t1-r4 #3): mỗi chỗ dành được dùng đúng một lần, và đưa cho bảng khác (kể cả
//! cùng kiểu phần tử) là lỗi lập trình bị bắt **trước** khi bảng đó đổi gì (panic có tài liệu).
//!
//! Người gọi chạy mã có thể panic giữa lúc dành và lúc điền (vd. closure tạo đối tượng GPU) dùng
//! [`ResourceTable::reserve_guarded`]: [`ReservedSlot`] trả ô khi bị thả mà chưa điền, kể cả khi unwind
//! (Codex wp-t1-r4 #4).
//!
//! Tra cứu là O(1): chỉ số trực tiếp vào `Vec` rồi so generation.

use std::marker::PhantomData;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::Error;

/// Revision bão hoà: bộ đếm đã cạn. Không phân biệt phiên bản; bên dùng revision coi nó là luôn
/// không hợp lệ.
pub(crate) const SATURATED_REVISION: u64 = u64::MAX;

/// Tay cầm thô của một mục trong [`ResourceTable`]: id bộ vẽ, chỉ số ô, thế hệ của ô.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct RawHandle {
    pub(crate) context: u64,
    pub(crate) index: u32,
    pub(crate) generation: u32,
}

/// Id duy nhất của mỗi bảng trong tiến trình (khác `context`: hai bảng của cùng bộ vẽ có cùng
/// `context`), ghi trong mọi [`SlotReservation`] bảng cấp.
fn next_table_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Id duy nhất cho mỗi bộ vẽ trong tiến trình (`RendererId` của ADR 0015 QĐ-2), dùng làm `context`
/// của bảng.
pub(crate) fn next_renderer_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

struct Slot<T> {
    generation: u32,
    entry: Option<Entry<T>>,
}

struct Entry<T> {
    value: T,
    revision: u64,
}

/// Mục vừa bị thu hồi: giá trị và `content_revision` mới cấp lúc thu hồi (ADR 0015 QĐ-13: huỷ là
/// một lần đổi nội dung).
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Removed<T> {
    pub(crate) value: T,
    pub(crate) revision: u64,
}

/// Một ô đã dành, chưa điền (xem mục "Dành ô trước" của module). Chỉ [`ResourceTable::reserve_slot`]
/// dựng được; chỉ [`ResourceTable::insert_reserved`], [`ResourceTable::retire_reserved`] và
/// [`ResourceTable::cancel_reservation`] tiêu thụ được. Bỏ mà không tiêu thụ thì ô nằm lại (sai về
/// phía an toàn: bảng nhỏ đi một ô, không bao giờ cấp trùng).
#[must_use = "a reserved slot is lost until it is filled, retired or cancelled"]
#[derive(Debug)]
pub(crate) struct SlotReservation<T> {
    /// Id của bảng đã dành ô ([`next_table_id`]).
    table_id: u64,
    index: u32,
    /// Ô mới đẩy vào cuối `slots` (chưa từng cấp tay cầm nào); huỷ thì bỏ hẳn nếu nó vẫn ở cuối.
    fresh: bool,
    table: PhantomData<fn() -> T>,
}

/// Bảng generational của một bộ vẽ: cấp, tra và thu hồi ô; không kế toán byte.
pub(crate) struct ResourceTable<T> {
    /// Id riêng của bảng, kiểm ở mọi hàm tiêu thụ [`SlotReservation`].
    id: u64,
    context: u64,
    slots: Vec<Slot<T>>,
    free: Vec<u32>,
    live: usize,
    /// Số ô đã dành, chưa điền.
    reserved: usize,
    /// Số ô có người (sống + đã dành) tối đa. Ngoài test là không giới hạn: chỉ hết chỉ số `u32`
    /// mới làm bảng đầy.
    max_occupied: usize,
    /// Giá trị `content_revision` lớn nhất đã cấp (0: chưa cấp lần nào).
    revision: u64,
}

impl<T> ResourceTable<T> {
    /// Bảng rỗng của bộ vẽ `context`.
    pub(crate) fn new(context: u64) -> Self {
        Self {
            id: next_table_id(),
            context,
            slots: Vec::new(),
            free: Vec::new(),
            live: 0,
            reserved: 0,
            max_occupied: usize::MAX,
            revision: 0,
        }
    }

    /// Giới hạn số ô có người (sống + đã dành), để test ép "bảng đầy" mà không cấp hàng tỉ mục.
    #[cfg(test)]
    pub(crate) fn set_max_occupied(&mut self, max: usize) {
        self.max_occupied = max;
    }

    /// Id bộ vẽ của bảng.
    pub(crate) fn context(&self) -> u64 {
        self.context
    }

    /// Số mục đang sống.
    pub(crate) fn len(&self) -> usize {
        self.live
    }

    /// `true` nếu không còn mục sống.
    pub(crate) fn is_empty(&self) -> bool {
        self.live == 0
    }

    /// Số ô đã cấp (sống, rảnh hoặc đã loại); để kiểm bảng không phình.
    pub(crate) fn slot_count(&self) -> usize {
        self.slots.len()
    }

    /// `content_revision` lớn nhất đã cấp.
    pub(crate) fn last_revision(&self) -> u64 {
        self.revision
    }

    /// Revision kế tiếp, chưa ghi vào bảng. Bão hoà ở [`SATURATED_REVISION`], không quay vòng, không
    /// lỗi.
    fn next_revision(&self) -> u64 {
        self.revision.saturating_add(1)
    }

    /// Kiểm trước, không cấp (bộ đếm không đổi), rằng bảng còn cấp được một revision **phân biệt**
    /// (nhỏ hơn [`SATURATED_REVISION`] hoặc bằng nó lần đầu). Người tạo nội dung mới (ghi GPU) gọi
    /// nó TRƯỚC việc không hoàn tác được; bộ đếm đã bão hoà ⇒ `Err(Budget)`. Báo lỗi và thu hồi
    /// không gọi hàm này: chúng luôn thành công (xem mục "Cạn revision" của module).
    pub(crate) fn reserve_revision(&self) -> Result<(), Error> {
        if self.revision == SATURATED_REVISION {
            return Err(Error::Budget(
                "resource revision counter is exhausted".into(),
            ));
        }
        Ok(())
    }

    /// Đặt revision lớn nhất đã cấp (chỉ cho test biên bộ đếm ở module khác).
    #[cfg(test)]
    pub(crate) fn set_last_revision(&mut self, revision: u64) {
        self.revision = revision;
    }

    /// `true` nếu số ô có người (sống + đã dành) đã chạm giới hạn: [`reserve_slot`](Self::reserve_slot)
    /// chắc chắn từ chối. (`false` chưa bảo đảm dành được: còn có thể hết chỉ số `u32`.)
    pub(crate) fn is_full(&self) -> bool {
        self.live + self.reserved >= self.max_occupied
    }

    /// Dành một ô cho mục sắp có. Hàm **duy nhất** của bảng báo "bảng đầy": hết chỉ số ô (hoặc chạm
    /// giới hạn của test) ⇒ `Err(Budget)` và bảng không đổi. Gọi TRƯỚC khi tạo đối tượng GPU.
    pub(crate) fn reserve_slot(&mut self) -> Result<SlotReservation<T>, Error> {
        if self.is_full() {
            return Err(table_full());
        }
        let (index, fresh) = match self.free.pop() {
            Some(index) => (index, false),
            None => {
                let index = u32::try_from(self.slots.len()).map_err(|_| table_full())?;
                self.slots.push(Slot {
                    generation: 0,
                    entry: None,
                });
                (index, true)
            }
        };
        self.reserved += 1;
        Ok(SlotReservation {
            table_id: self.id,
            index,
            fresh,
            table: PhantomData,
        })
    }

    /// Dành một ô như [`reserve_slot`](Self::reserve_slot), bọc trong [`ReservedSlot`]: ô được trả
    /// khi giá trị bị thả mà chưa [`insert`](ReservedSlot::insert), kể cả khi unwind vì panic.
    pub(crate) fn reserve_guarded(&mut self) -> Result<ReservedSlot<'_, T>, Error> {
        let slot = self.reserve_slot()?;
        Ok(ReservedSlot {
            table: self,
            slot: Some(slot),
        })
    }

    /// Chỗ dành `slot` có phải của bảng này không. Không phải ⇒ panic **trước** khi bảng đổi gì: đưa
    /// chỗ dành cho bảng khác là lỗi lập trình, không phải lỗi chạy (ô của bảng kia không hề được
    /// dành ở bảng này, nên không có cách xử lý nào đúng ngoài dừng).
    fn check_owner(&self, slot: &SlotReservation<T>) {
        assert!(
            slot.table_id == self.id,
            "slot reservation of table {} used on table {}",
            slot.table_id,
            self.id
        );
    }

    /// Điền ô đã dành bằng `value`, trả tay cầm mới. **Không thể lỗi**: ô đã được dành bởi bảng này
    /// và chưa dùng (chỗ dành bị tiêu thụ). Lấy revision mới (bão hoà).
    ///
    /// # Panics
    /// `slot` do bảng khác dành (lỗi lập trình); bảng này không đổi gì.
    pub(crate) fn insert_reserved(&mut self, slot: SlotReservation<T>, value: T) -> RawHandle {
        self.check_owner(&slot);
        let revision = self.next_revision();
        let cell = &mut self.slots[slot_position(slot.index)];
        cell.entry = Some(Entry { value, revision });
        self.reserved -= 1;
        self.live += 1;
        self.revision = revision;
        RawHandle {
            context: self.context,
            index: slot.index,
            generation: cell.generation,
        }
    }

    /// Bỏ chỗ dành mà không điền (việc tạo bị bỏ trước khi đối tượng tồn tại): ô trở lại như trước
    /// khi dành (ô mới ở cuối bị bỏ hẳn, nên số ô không tăng), không tay cầm nào được cấp.
    ///
    /// # Panics
    /// `slot` do bảng khác dành (lỗi lập trình); bảng này không đổi gì.
    pub(crate) fn cancel_reservation(&mut self, slot: SlotReservation<T>) {
        self.check_owner(&slot);
        self.reserved -= 1;
        if slot.fresh && slot_position(slot.index) == self.slots.len() - 1 {
            self.slots.pop();
        } else {
            self.free.push(slot.index);
        }
    }

    /// Dùng ô đã dành làm **định danh** cho một mục không bao giờ sống (đi thẳng vào giải phóng), rồi
    /// thu hồi ô ngay như [`remove`](Self::remove): tay cầm trả về là duy nhất và không bao giờ tra
    /// được. **Không thể lỗi**; không đổi bộ đếm revision (mục chưa từng có nội dung).
    ///
    /// # Panics
    /// `slot` do bảng khác dành (lỗi lập trình); bảng này không đổi gì.
    pub(crate) fn retire_reserved(&mut self, slot: SlotReservation<T>) -> RawHandle {
        self.check_owner(&slot);
        let cell = &mut self.slots[slot_position(slot.index)];
        let handle = RawHandle {
            context: self.context,
            index: slot.index,
            generation: cell.generation,
        };
        if let Some(next) = cell.generation.checked_add(1) {
            cell.generation = next;
            self.free.push(slot.index);
        }
        self.reserved -= 1;
        handle
    }

    /// Nhận `value`, trả tay cầm mới: [`reserve_slot`](Self::reserve_slot) rồi
    /// [`insert_reserved`](Self::insert_reserved). Bảng đầy thì `Err(Budget)` và bảng không đổi.
    /// Chỉ dùng khi không có việc không hoàn tác nào giữa hai bước.
    pub(crate) fn insert(&mut self, value: T) -> Result<RawHandle, Error> {
        let slot = self.reserve_slot()?;
        Ok(self.insert_reserved(slot, value))
    }

    /// Vị trí ô của `handle` nếu nó còn hợp lệ.
    fn position(&self, handle: RawHandle) -> Result<usize, Error> {
        if handle.context != self.context {
            return Err(Error::InvalidHandle(
                "resource handle belongs to another renderer".into(),
            ));
        }
        let position = slot_position(handle.index);
        match self.slots.get(position) {
            Some(slot) if slot.generation == handle.generation && slot.entry.is_some() => {
                Ok(position)
            }
            _ => Err(released()),
        }
    }

    fn entry(&self, handle: RawHandle) -> Result<&Entry<T>, Error> {
        let position = self.position(handle)?;
        self.slots[position].entry.as_ref().ok_or_else(released)
    }

    fn entry_mut(&mut self, handle: RawHandle) -> Result<&mut Entry<T>, Error> {
        let position = self.position(handle)?;
        self.slots[position].entry.as_mut().ok_or_else(released)
    }

    /// Giá trị của `handle` (O(1)).
    pub(crate) fn get(&self, handle: RawHandle) -> Result<&T, Error> {
        self.entry(handle).map(|entry| &entry.value)
    }

    /// Giá trị của `handle`, sửa được (O(1)).
    pub(crate) fn get_mut(&mut self, handle: RawHandle) -> Result<&mut T, Error> {
        self.entry_mut(handle).map(|entry| &mut entry.value)
    }

    /// `content_revision` hiện tại của `handle`.
    pub(crate) fn revision(&self, handle: RawHandle) -> Result<u64, Error> {
        self.entry(handle).map(|entry| entry.revision)
    }

    /// Đổi nội dung của `handle`: cấp revision mới (bão hoà) và trả nó. Chỉ lỗi khi tay cầm sai; khi
    /// đó bộ đếm không đổi.
    pub(crate) fn bump_revision(&mut self, handle: RawHandle) -> Result<u64, Error> {
        let position = self.position(handle)?;
        let revision = self.next_revision();
        let entry = self.slots[position].entry.as_mut().ok_or_else(released)?;
        entry.revision = revision;
        self.revision = revision;
        Ok(revision)
    }

    /// Thu hồi ô, trả giá trị và revision mới (huỷ là một lần đổi nội dung; bão hoà, nên cạn revision
    /// không chặn thu hồi). Tay cầm cũ không còn hợp lệ: gọi lần hai là `Err(InvalidHandle)`, bộ đếm
    /// không đổi.
    pub(crate) fn remove(&mut self, handle: RawHandle) -> Result<Removed<T>, Error> {
        let position = self.position(handle)?;
        let revision = self.next_revision();
        let slot = &mut self.slots[position];
        let entry = slot.entry.take().ok_or_else(released)?;
        // Ô hết generation bị loại: không vào danh sách rảnh, tay cầm cũ không bao giờ trùng mới.
        if let Some(next) = slot.generation.checked_add(1) {
            slot.generation = next;
            self.free.push(handle.index);
        }
        self.live -= 1;
        self.revision = revision;
        Ok(Removed {
            value: entry.value,
            revision,
        })
    }

    /// Mọi mục sống, theo thứ tự ô (O(số ô); cho đường đuổi và xoá sổ, không cho đường nóng).
    pub(crate) fn iter(&self) -> impl Iterator<Item = (RawHandle, &T)> {
        let context = self.context;
        self.slots.iter().enumerate().filter_map(move |(i, slot)| {
            let entry = slot.entry.as_ref()?;
            let index = u32::try_from(i).ok()?;
            Some((
                RawHandle {
                    context,
                    index,
                    generation: slot.generation,
                },
                &entry.value,
            ))
        })
    }
}

/// Ô đã dành, giữ bảng của nó: [`insert`](Self::insert) điền ô (không thể lỗi); bị thả mà chưa điền
/// (lỗi trả sớm, hoặc unwind vì panic) thì ô được trả như [`ResourceTable::cancel_reservation`].
#[must_use = "dropping a reserved slot returns it to the table"]
pub(crate) struct ReservedSlot<'a, T> {
    table: &'a mut ResourceTable<T>,
    /// `None` chỉ sau khi đã điền (giá trị đang bị tiêu thụ).
    slot: Option<SlotReservation<T>>,
}

impl<T> ReservedSlot<'_, T> {
    /// Điền ô bằng `value`, trả tay cầm mới. **Không thể lỗi.**
    pub(crate) fn insert(mut self, value: T) -> RawHandle {
        match self.slot.take() {
            Some(slot) => self.table.insert_reserved(slot, value),
            None => unreachable!("a reserved slot is filled only while it is consumed"),
        }
    }
}

impl<T> Drop for ReservedSlot<'_, T> {
    fn drop(&mut self) {
        if let Some(slot) = self.slot.take() {
            self.table.cancel_reservation(slot);
        }
    }
}

fn table_full() -> Error {
    Error::Budget("too many resources".into())
}

fn released() -> Error {
    Error::InvalidHandle("resource handle is released or unknown".into())
}

/// Chỉ số ô sang vị trí `Vec`. Chỉ số không vừa `usize` (nền tảng 16 bit) thành `usize::MAX`, tức
/// luôn ngoài bảng: tra cứu trả `InvalidHandle`, không panic.
fn slot_position(index: u32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}

#[cfg(test)]
mod tests;
