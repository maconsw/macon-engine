//! Texture của ứng dụng (ADR 0013): các kiểu công khai ([`TextureHandle`], [`TextureStatus`],
//! [`TextureFailure`], [`TextureInfo`]; dùng qua `OffscreenRenderer::create_texture` và các hàm cùng
//! nhóm), và phần thuần CPU của kho: kiểm kích thước, nhân alpha CPU, vòng đời tạo/cập nhật/huỷ với
//! trạng thái và `content_revision` của ADR 0013 QĐ-5 trên `ResourceTable` và `ResourceLedger`
//! (ADR 0015 QĐ-2, QĐ-4, QĐ-13).
//!
//! Phần GPU được truyền vào dưới dạng closure (`make` của `Textures::create`, `prepare`/`apply` của
//! `Textures::update`) và kết quả GPU bất đồng bộ của **từng** thao tác báo bằng
//! `Textures::resolve` với định danh `TextureOp` của chính thao tác đó, nên mọi quy tắc trạng
//! thái test được không cần GPU. Kho thật (`wgpu`) nằm ở `gpu/textures.rs`. Kho gắn với một sổ
//! (Codex wp-t1-r6): sổ sai bị từ chối trước mọi thay đổi.
//!
//! # Kết quả GPU gắn với từng thao tác (WP-T2, Codex wp-t1-r7)
//! Mỗi thao tác được nhận (tạo, cập nhật) có định danh `TextureOp` = (texture, revision cấp lúc
//! nhận). Revision là bộ đếm chung của bảng và thao tác chỉ được nhận khi còn revision phân biệt
//! (`ResourceTable::reserve_revision`), nên định danh không bao giờ trùng. Mỗi texture giữ danh
//! sách thao tác còn chờ kết quả (`outstanding`); `resolve` chỉ nhận kết quả của thao tác **có trong
//! danh sách đó**, nên kết quả muộn, trùng, của thao tác đã bỏ, hay của texture khác không bao giờ
//! được tính cho thao tác khác. Trạng thái: còn thao tác chờ ⇒ `Pending`; hết ⇒ `Failed` theo lỗi
//! GPU **đầu tiên** đã nhận (nếu có), ngược lại `Ready`. Một sự kiện mỗi lần danh sách về rỗng.
//!
//! # Bản ghi damage (ADR 0015 QĐ-13)
//! Mọi lần revision của một texture đổi (tạo, cập nhật được nhận, `Failed`, huỷ) đi qua **một** hàm
//! ghi kèm `(texture, revision)` vào bản ghi damage của kho; `Textures::take_damage` lấy và xoá
//! nó (đầu mỗi khung). Đây là chỗ revision nối vào damage: bên vẽ cộng biên đã ghi của các quad ảnh
//! có texture trong bản ghi. Ngoại lệ có chủ đích (Codex wpt2-r1 #1): texture tạo rồi huỷ giữa hai
//! lần lấy chưa khung nào vẽ và không khung nào vẽ được nữa, nên lúc huỷ mọi mục của nó bị bỏ và
//! không có mục huỷ. Với kho thật (kết quả GPU phân giải ngay trước khi lấy damage), bản ghi vì thế
//! không lớn theo số vòng tạo/huỷ. Huỷ là O(1) khấu hao (Codex wpt2-r2 #4): mục của texture ghi lần
//! lấy damage nó sinh ra, và bản ghi là một `ByTexture` (bỏ mọi mục của một texture mà không quét bản
//! ghi). Trần (WP-T3, D2): kết quả GPU phân giải được mà không cần khung nào, nên texture sống có quá
//! `1 + MAX_OUTSTANDING_OPS` mục chưa lấy thì chỉ giữ mục mới nhất. Bên đọc chỉ cần tập texture có
//! revision đổi, nên không mất thông tin nào nó dùng.
//!
//! # Hàng báo cáo (WP-T3, `changes/WP-T3.md` mục 4.3)
//! Mỗi lần danh sách chờ của một texture về rỗng, texture vào hàng báo cáo nếu chưa có trong đó.
//! `Textures::next_report` lấy từng báo cáo, mang trạng thái **lúc lấy**; texture lại `Pending` thì bỏ
//! (lần phân giải sau báo lại), texture đã huỷ rời hàng ngay lúc huỷ. Phân giải không lấy damage.
//!
//! # Lưu trữ (ADR 0013 QĐ-3 (b))
//! Đầu vào là `DecodedImage`: RGBA8, mã hoá sRGB, alpha thẳng. Texture lưu `Rgba8UnormSrgb`
//! **premultiplied tuyến tính**: với mỗi texel, giải mã sRGB → tuyến tính, nhân alpha, mã hoá sRGB
//! lại. Texel đục (`α = 255`) giữ nguyên byte; `α = 0` thành 0. Ảnh đục hoàn toàn tải thẳng, không
//! cấp bộ đệm tạm. Giải mã dùng bảng 256 mục (tuyến tính 16 bit); mã hoá dùng bảng 65 536 mục
//! (64 KiB) đánh chỉ số bằng giá trị tuyến tính 16 bit: khứ hồi 8 bit ở `α = 255` bằng tuyệt đối, sai
//! số so công thức `f64` ≤ 1/255 (test V2). Đường nóng tra bảng `(alpha, mã)` 64 KiB dựng sẵn từ hai
//! bảng đó (cùng giá trị từng byte); ảnh lớn chia băng cho tối đa 4 luồng tạm (mục 5 của
//! `changes/WP-T2.md`: số đo trước và sau). Ảnh đục được nhận ra bằng một lần quét alpha theo
//! khối. Mọi bảng dựng một lần mỗi tiến trình.
//!
//! # Byte của texture trong sổ (Codex wp-t1-r4 #1)
//! Đối tượng GPU tồn tại từ lúc `make` trả về nó; ngay lúc đó grant đổi sang `HeldGrant` (không hoàn
//! trả được). Mọi texture trong kho đều giữ đối tượng GPU, nên **mọi** kết quả GPU của lần tạo (thành
//! công, OOM, validation, mất device) giữ byte trong sổ: mất device không chứng minh GPU chưa cấp
//! bộ nhớ, và kho vẫn giữ đối tượng tới khi huỷ. Byte chỉ rời sổ khi chủ huỷ texture, thả phần GPU
//! (`Destroyed::release`) và GPU đã xong. Lỗi tạo chỉ đổi trạng thái công khai (`Failed`).
//! Cập nhật không đổi byte GPU; CPU tạm của nó là một grant chỉ có CPU, hoàn trả trong chính lời gọi
//! ở mọi kết cục (kể cả panic).

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::OnceLock;

use crate::error::Error;
use crate::graphics::image::DecodedImage;
use crate::resource::ledger::{
    Evictable, HeldGrant, LedgerId, Rejected, ReleaseTicket, ReserveRequest, ResourceId,
    ResourceKind, ResourceLedger, Retention,
};
use crate::resource::table::{RawHandle, ResourceTable};

/// Byte mỗi texel (RGBA8).
pub(crate) const BYTES_PER_TEXEL: u64 = 4;

/// Tay cầm tới một texture do bộ vẽ sở hữu. `Copy`, không giữ dữ liệu: huỷ tường minh bằng
/// `destroy_texture`, thả tay cầm không huỷ gì. Tay cầm đã huỷ, giả, hay của bộ vẽ khác cho
/// `Error::InvalidHandle`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextureHandle(RawHandle);

impl TextureHandle {
    /// Khoá damage cho tài nguyên của kho khác (`gpu/quads.rs`); id kho khác nhau nên không trùng texture nào.
    pub(crate) const fn from_raw(raw: RawHandle) -> Self {
        Self(raw)
    }
}

#[cfg(test)]
impl TextureHandle {
    /// Tay cầm giả cho test không cần kho texture.
    pub(crate) const fn fake(index: u32) -> Self {
        Self::fake_generation(index, 0)
    }

    /// Như [`Self::fake`], ở thế hệ `generation` của ô `index` (ô được dùng lại sau khi huỷ).
    #[cfg(test)]
    pub(crate) const fn fake_generation(index: u32, generation: u32) -> Self {
        Self(RawHandle {
            context: 0,
            index,
            generation,
        })
    }
}

/// Trạng thái kết quả GPU của các thao tác đã được nhận trên một texture (tạo, cập nhật).
///
/// Lời gọi tạo/cập nhật kiểm phần CPU (kích thước, ngân sách, tay cầm), rồi làm việc GPU đồng bộ và
/// lấy kết quả error scope của chính nó; trạng thái công khai chỉ đổi khi bộ vẽ công bố kết quả đó
/// (offscreen: ở lần `render` hoặc `flush_resources` kế tiếp; bản `*_blocking` công bố ngay trong lời gọi).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextureStatus {
    /// Đã nhận, còn thao tác chưa có kết quả GPU. Vẽ được bình thường (theo thứ tự hàng đợi GPU).
    Pending,
    /// GPU đã xác nhận mọi thao tác đã nhận.
    ///
    /// On the web this only means that the engine sent the work: a GPU failure there is an error of a later frame and does
    /// not change the status.
    Ready,
    /// GPU báo lỗi cho một thao tác (lỗi đầu tiên được giữ): nội dung không còn bảo đảm, texture bị
    /// bỏ khi vẽ và không cập nhật được nữa; ứng dụng nên huỷ để trả chỗ.
    Failed(TextureFailure),
}

/// Loại lỗi GPU bất đồng bộ của một thao tác texture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextureFailure {
    /// GPU hết bộ nhớ.
    OutOfMemory,
    /// Lỗi validation của lớp đồ họa (lỗi cài đặt của engine).
    Validation,
    /// Mất device sau khi thao tác đã được nhận.
    DeviceLost,
}

/// Thông tin một texture.
///
/// `#[non_exhaustive]`: chỉ đọc; bên ngoài crate không dựng được bằng struct literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct TextureInfo {
    /// Rộng (pixel).
    pub width: u32,
    /// Cao (pixel).
    pub height: u32,
    /// Byte GPU tính vào `ResourceBudget` (`width × height × 4`).
    pub bytes: u64,
    /// Trạng thái kết quả GPU.
    pub status: TextureStatus,
}

/// Vùng chữ nhật theo pixel của texture: `[x, x + width) × [y, y + height)`.
///
/// Dùng làm vùng nguồn của ảnh ([`ImagePrimitive::with_source`]).
///
/// ```
/// use macon_engine::graphics::texture::PixelRegion;
///
/// // Sprite 16 × 16 thứ ba ở hàng đầu của một atlas.
/// let sprite = PixelRegion { x: 32, y: 0, width: 16, height: 16 };
/// assert_eq!(sprite.x + sprite.width, 48);
/// ```
///
/// [`ImagePrimitive::with_source`]: crate::display_list::ImagePrimitive::with_source
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PixelRegion {
    /// Cạnh trái (pixel của texture).
    pub x: u32,
    /// Cạnh trên.
    pub y: u32,
    /// Bề rộng.
    pub width: u32,
    /// Chiều cao.
    pub height: u32,
}

/// Số thao tác tối đa của **một** texture được chờ kết quả GPU cùng lúc. Đạt trần ⇒ cập nhật bị từ
/// chối đồng bộ (`Budget`) trước mọi việc GPU, tới khi một kết quả trả chỗ (D31 của WP-T1: từ chối,
/// không quấn, không bão hoà). Kho thật phân giải mọi kết quả ở mỗi khung nên chỉ chạm trần khi ứng
/// dụng cập nhật một texture hơn 1024 lần giữa hai khung.
pub(crate) const MAX_OUTSTANDING_OPS: usize = 1024;

/// Định danh một thao tác GPU đã được nhận (tạo hoặc cập nhật): texture và revision cấp cho thao tác
/// lúc nhận. Duy nhất trong kho (xem mục "Kết quả GPU gắn với từng thao tác" của module).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct TextureOp {
    texture: TextureHandle,
    op: u64,
}

impl TextureOp {
    /// Texture của thao tác.
    pub(crate) fn texture(self) -> TextureHandle {
        self.texture
    }
}

/// Danh sách theo thứ tự ghi, mỗi phần tử thuộc một texture, bỏ được mọi phần tử của một texture
/// trong O(1) khấu hao (Codex wpt2-r2 #4; bản ghi damage của kho, kết quả GPU chờ công bố của kho
/// thật).
///
/// Danh sách không đếm phần tử theo texture (một bảng băm trên đường ghi tốn hơn cả lần huỷ): người
/// gọi biết số đó từ mục của texture và đưa vào [`remove`](Self::remove); lần nén kiểm lại nó
/// (`debug_assert`).
///
/// [`remove`](Self::remove) chỉ đánh dấu texture (bia mộ) và cộng số phần tử chết; danh sách được
/// nén (một lần `retain`) khi phần tử chết chiếm ít nhất nửa. Mỗi lần nén tốn O(độ dài) và bỏ ít nhất
/// độ dài / 2 phần tử, mỗi phần tử bị bỏ tối đa một lần, nên tổng chi phí nén ≤ 2 × số lần ghi. Sau
/// mọi thao tác: độ dài vật lý < 2 × số phần tử sống, hoặc bằng 0.
///
/// [`keep_last`](Self::keep_last) bỏ mọi phần tử của một texture trừ phần tử vừa ghi, cũng O(1) khấu
/// hao: nó chỉ ghi vị trí phần tử đó làm **sàn** của texture. Vị trí chỉ đổi ở lần nén, và lần nén xoá
/// mọi sàn. Nén ngay ở đó thì không O(1): một texture ghi liên tục cạnh N texture đứng yên phải duyệt
/// cả N phần tử mỗi lần chạm trần.
#[derive(Debug)]
pub(crate) struct ByTexture<T> {
    items: Vec<(TextureHandle, T)>,
    /// Texture đã bỏ mà phần tử còn trong `items`.
    dead: HashSet<TextureHandle>,
    /// Texture chỉ còn giữ các phần tử từ vị trí này trở đi trong `items`.
    floors: HashMap<TextureHandle, usize>,
    /// Số phần tử đã bỏ còn trong `items`: của texture trong `dead`, hoặc dưới sàn của texture.
    dead_items: usize,
    /// Tổng số phần tử mà các lần nén đã duyệt (chỉ test: kiểm chi phí khấu hao).
    #[cfg(test)]
    scanned: usize,
}

impl<T> Default for ByTexture<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            dead: HashSet::new(),
            floors: HashMap::new(),
            dead_items: 0,
            #[cfg(test)]
            scanned: 0,
        }
    }
}

impl<T> ByTexture<T> {
    /// Ghi `item` của `texture` vào cuối. `texture` không được là texture đã bỏ (tay cầm đã huỷ
    /// không bao giờ sống lại: bảng generational).
    pub(crate) fn push(&mut self, texture: TextureHandle, item: T) {
        debug_assert!(!self.dead.contains(&texture), "a removed texture came back");
        self.items.push((texture, item));
    }

    /// Bỏ mọi phần tử của `texture`, mà người gọi biết là có đúng `count` phần tử trong danh sách.
    /// `count == 0` ⇒ không làm gì. O(1) khấu hao.
    pub(crate) fn remove(&mut self, texture: TextureHandle, count: usize) {
        if count == 0 {
            return;
        }
        self.dead.insert(texture);
        self.drop_items(count);
    }

    /// Giữ lại đúng phần tử vừa ghi, phải là của `texture`; `count` phần tử trước đó của nó (số người gọi
    /// biết là còn trong danh sách) bị bỏ. O(1) khấu hao.
    pub(crate) fn keep_last(&mut self, texture: TextureHandle, count: usize) {
        debug_assert!(
            self.items.last().is_some_and(|(last, _)| *last == texture),
            "the item just pushed belongs to another texture"
        );
        self.floors.insert(texture, self.items.len() - 1);
        self.drop_items(count);
    }

    fn drop_items(&mut self, count: usize) {
        self.dead_items += count;
        if self.dead_items * 2 >= self.items.len() {
            self.compact();
        }
    }

    fn compact(&mut self) {
        if self.dead_items > 0 {
            let before = self.items.len();
            #[cfg(test)]
            {
                self.scanned += before;
            }
            let (dead, floors) = (&self.dead, &self.floors);
            let mut at = 0;
            self.items.retain(|(texture, _)| {
                let above = floors.get(texture).is_none_or(|&floor| at >= floor);
                at += 1;
                above && !dead.contains(texture)
            });
            debug_assert_eq!(
                before - self.items.len(),
                self.dead_items,
                "the counts given to `remove` and `keep_last` match the list"
            );
            self.dead = HashSet::new();
            self.floors = HashMap::new();
            self.dead_items = 0;
        }
    }

    /// Lấy mọi phần tử sống theo thứ tự ghi và làm rỗng danh sách (không giữ dung lượng cũ).
    pub(crate) fn take(&mut self) -> Vec<T> {
        self.compact();
        std::mem::take(&mut self.items)
            .into_iter()
            .map(|(_, item)| item)
            .collect()
    }

    /// Lấy ra mọi phần tử của `texture`, mà người gọi biết là có đúng `count` phần tử, theo thứ tự ghi; khác
    /// [`remove`](Self::remove), `texture` còn ghi tiếp được. Duyệt từ cuối danh sách tới phần tử cũ nhất của nó.
    #[cfg(any(test, not(target_arch = "wasm32")))]
    pub(crate) fn take_of(&mut self, texture: TextureHandle, count: usize) -> Vec<T>
    where
        T: Copy,
    {
        if count == 0 {
            return Vec::new();
        }
        let of_texture = self.items.iter().rev().filter(|(t, _)| *t == texture);
        let mut taken: Vec<T> = of_texture.take(count).map(|(_, item)| *item).collect();
        taken.reverse();
        self.floors.insert(texture, self.items.len());
        self.drop_items(count);
        taken
    }

    /// Không còn phần tử sống nào.
    pub(crate) fn is_empty(&self) -> bool {
        self.items.len() == self.dead_items
    }

    /// Số phần tử sống.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.items.len() - self.dead_items
    }

    /// Độ dài vật lý (sống + chết chưa nén): phần bộ nhớ thật sự giữ.
    #[cfg(test)]
    pub(crate) fn footprint(&self) -> usize {
        self.items.len()
    }

    /// Tổng số phần tử mà các lần nén đã duyệt.
    #[cfg(test)]
    pub(crate) fn scanned(&self) -> usize {
        self.scanned
    }
}

/// Hàng báo cáo của kho: texture vừa hết thao tác chờ, theo thứ tự phân giải. Mỗi texture có tối đa một
/// báo cáo (chủ giữ cờ `queued`). Huỷ để lại bia mộ; hàng được nén khi bia mộ chiếm ít nhất nửa, nên độ
/// dài vật lý < 2 × số báo cáo sống hoặc bằng 0, dù tạo rồi huỷ bao nhiêu lần mà không ai lấy.
///
/// Báo cáo có số thứ tự: một lượt phát dừng theo số của báo cáo cuối lúc nó bắt đầu, không theo số phần
/// tử, vì ứng dụng huỷ texture giữa lượt làm hàng bị nén.
#[derive(Debug, Default)]
struct Reports {
    items: VecDeque<(u64, TextureHandle)>,
    dead: HashSet<TextureHandle>,
    /// Số thứ tự của báo cáo ghi gần nhất.
    last: u64,
}

impl Reports {
    fn push(&mut self, texture: TextureHandle) {
        self.last += 1;
        self.items.push_back((self.last, texture));
    }

    /// Bỏ báo cáo của `texture`, đang có trong hàng.
    fn remove(&mut self, texture: TextureHandle) {
        self.dead.insert(texture);
        self.compact();
    }

    fn compact(&mut self) {
        if !self.dead.is_empty() && self.dead.len() * 2 >= self.items.len() {
            let dead = std::mem::take(&mut self.dead);
            self.items.retain(|(_, texture)| !dead.contains(texture));
        }
    }

    /// Có báo cáo sống nào có số thứ tự > `after` không.
    fn any_after(&self, after: u64) -> bool {
        let newer = self.items.iter().rev().take_while(|(n, _)| *n > after);
        newer.into_iter().any(|(_, t)| !self.dead.contains(t))
    }

    /// Báo cáo sống đầu tiên có số thứ tự ≤ `until`.
    fn pop(&mut self, until: u64) -> Option<TextureHandle> {
        while self.items.front().is_some_and(|&(n, _)| n <= until) {
            let (_, texture) = self.items.pop_front()?;
            if !self.dead.remove(&texture) {
                self.compact();
                return Some(texture);
            }
        }
        None
    }
}

/// Một lần đổi `content_revision` của texture (tạo, cập nhật được nhận, `Failed`, huỷ): bản ghi
/// damage do tài nguyên (ADR 0015 QĐ-13).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ResourceDamage {
    pub(crate) texture: TextureHandle,
    pub(crate) revision: u64,
}

/// Vùng mà một lần cập nhật ảnh `size` tại `origin` ghi vào texture `texture` (cùng đơn vị pixel).
/// Vùng phải nằm trọn trong texture (kiểm bằng `checked_add`), kích thước khác 0; sai ⇒
/// `InvalidSize`.
pub(crate) fn update_region(
    texture: (u32, u32),
    origin: (u32, u32),
    size: (u32, u32),
) -> Result<PixelRegion, Error> {
    let inside = |start: u32, len: u32, limit: u32| {
        len > 0 && start.checked_add(len).is_some_and(|end| end <= limit)
    };
    if !(inside(origin.0, size.0, texture.0) && inside(origin.1, size.1, texture.1)) {
        return Err(Error::InvalidSize(format!(
            "update of {}x{} at ({}, {}) does not fit inside the {}x{} texture",
            size.0, size.1, origin.0, origin.1, texture.0, texture.1
        )));
    }
    Ok(PixelRegion {
        x: origin.0,
        y: origin.1,
        width: size.0,
        height: size.1,
    })
}

/// Byte GPU của texture `width × height` (RGBA8), sau khi kiểm mỗi cạnh trong
/// `1..=max_dimension` (ADR 0013 QĐ-8). Cạnh 0 hoặc vượt giới hạn ⇒ `InvalidSize`; tràn số ⇒
/// `Budget`.
pub(crate) fn texture_bytes(width: u32, height: u32, max_dimension: u32) -> Result<u64, Error> {
    if width == 0 || height == 0 || width > max_dimension || height > max_dimension {
        return Err(Error::InvalidSize(format!(
            "texture is {width}x{height}; each side must be 1..={max_dimension} pixels (the GPU \
             limit, which can be below DecodeLimits::max_dimension)"
        )));
    }
    u64::from(width)
        .checked_mul(u64::from(height))
        .and_then(|texels| texels.checked_mul(BYTES_PER_TEXEL))
        .ok_or_else(|| Error::Budget(format!("{width}x{height} texture size overflows")))
}

/// Bảng tra của phép nhân alpha, dựng một lần mỗi tiến trình.
struct Luts {
    /// sRGB 8 bit → tuyến tính 16 bit (`round(linear × 65535)`), công thức chuẩn sRGB.
    decode: [u16; 256],
    /// Tuyến tính 16 bit → sRGB 8 bit (`round(srgb(i / 65535) × 255)`), 65 536 mục (64 KiB).
    encode: Box<[u8; 65_536]>,
    /// Kết quả của [`Luts::premultiply_channel`] cho mọi `(alpha, mã)`, 64 KiB: đường nóng tra một
    /// lần mỗi kênh thay cho giải mã, nhân, mã hoá (cùng giá trị từng byte, dựng từ hai bảng trên).
    premultiplied: Box<[[u8; 256]; 256]>,
}

fn luts() -> &'static Luts {
    static LUTS: OnceLock<Luts> = OnceLock::new();
    LUTS.get_or_init(|| {
        let mut decode = [0u16; 256];
        for (code, slot) in decode.iter_mut().enumerate() {
            *slot = (srgb_to_linear(code as f64 / 255.0) * 65535.0).round() as u16;
        }
        let mut encode = Box::new([0u8; 65_536]);
        for (i, slot) in encode.iter_mut().enumerate() {
            *slot = (linear_to_srgb(i as f64 / 65535.0) * 255.0).round() as u8;
        }
        let mut luts = Luts {
            decode,
            encode,
            premultiplied: Box::new([[0u8; 256]; 256]),
        };
        let mut table = Box::new([[0u8; 256]; 256]);
        for (alpha, row) in table.iter_mut().enumerate() {
            for (code, slot) in row.iter_mut().enumerate() {
                *slot = luts.premultiply_channel(code as u8, alpha as u8);
            }
        }
        luts.premultiplied = table;
        luts
    })
}

impl Luts {
    /// Một kênh màu `c` nhân alpha `alpha` theo công thức: giải mã sRGB → tuyến tính 16 bit, nhân
    /// `alpha / 255` (làm tròn), mã hoá sRGB.
    fn premultiply_channel(&self, c: u8, alpha: u8) -> u8 {
        // `decode ≤ 65535` và `alpha ≤ 255` nên kết quả `≤ 65535`: ép `u16` không mất gì, và chỉ
        // số luôn trong bảng 65 536 mục (không cần kiểm biên).
        let premultiplied = (u32::from(self.decode[usize::from(c)]) * u32::from(alpha) + 127) / 255;
        self.encode[usize::from(premultiplied as u16)]
    }

    /// Nhân alpha một texel (xem [`premultiply_texel`]): một lần tra bảng mỗi kênh.
    #[inline]
    fn premultiply(&self, texel: [u8; 4]) -> [u8; 4] {
        match texel[3] {
            255 => texel,
            0 => [0; 4],
            alpha => {
                let row = &self.premultiplied[usize::from(alpha)];
                [
                    row[usize::from(texel[0])],
                    row[usize::from(texel[1])],
                    row[usize::from(texel[2])],
                    alpha,
                ]
            }
        }
    }
}

/// Giải mã sRGB (giá trị `[0, 1]`) sang tuyến tính.
pub(crate) fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Mã hoá tuyến tính (giá trị `[0, 1]`) sang sRGB.
pub(crate) fn linear_to_srgb(l: f64) -> f64 {
    if l <= 0.003_130_8 {
        l * 12.92
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    }
}

/// Nhân alpha một texel sRGB alpha thẳng, trả sRGB premultiplied tuyến tính (alpha giữ nguyên).
pub(crate) fn premultiply_texel(texel: [u8; 4]) -> [u8; 4] {
    luts().premultiply(texel)
}

/// Byte CPU tạm cần để tải `image`: 0 nếu mọi texel đục (tải thẳng), ngược lại cả ảnh.
pub(crate) fn scratch_bytes(image: &DecodedImage) -> u64 {
    // Quét theo khối 16 texel: phép AND alpha trong một khối không rẽ nhánh nên trình dịch vector
    // hoá được; vẫn dừng sớm ở khối đầu tiên có texel không đục.
    let (blocks, rest) = image.rgba().as_chunks::<64>();
    let opaque = |texels: &[u8]| {
        texels
            .as_chunks::<4>()
            .0
            .iter()
            .fold(255, |alpha, texel| alpha & texel[3])
            == 255
    };
    if blocks.iter().all(|block| opaque(block)) && opaque(rest) {
        0
    } else {
        image.rgba().len() as u64
    }
}

/// Dữ liệu sẵn sàng tải lên GPU.
#[derive(Debug)]
pub(crate) enum UploadPixels<'a> {
    /// Ảnh đục: chính dữ liệu của `DecodedImage`.
    Borrowed(&'a [u8]),
    /// Ảnh có alpha: bộ đệm tạm đã nhân alpha.
    Owned(Vec<u8>),
}

impl UploadPixels<'_> {
    /// Byte RGBA8 premultiplied, hàng liên tục.
    pub(crate) fn bytes(&self) -> &[u8] {
        match self {
            Self::Borrowed(bytes) => bytes,
            Self::Owned(bytes) => bytes,
        }
    }
}

/// Dữ liệu tải lên của `image` (ADR 0013 QĐ-3 (b)). Bộ đệm tạm cấp bằng `try_reserve_exact`: không
/// cấp được ⇒ `Budget`, không abort.
pub(crate) fn upload_pixels(image: &DecodedImage) -> Result<UploadPixels<'_>, Error> {
    upload_pixels_with(image, scratch_bytes(image))
}

/// Như [`upload_pixels`] khi người gọi đã có `scratch = scratch_bytes(image)` (tránh quét ảnh lần
/// hai trên đường tạo/cập nhật).
fn upload_pixels_with(image: &DecodedImage, scratch: u64) -> Result<UploadPixels<'_>, Error> {
    let rgba = image.rgba();
    if scratch == 0 {
        return Ok(UploadPixels::Borrowed(rgba));
    }
    let texels = rgba.as_chunks::<4>().0;
    let mut out: Vec<[u8; 4]> = Vec::new();
    out.try_reserve_exact(texels.len()).map_err(|_| {
        Error::Budget(format!(
            "cannot allocate {} bytes to premultiply a {}x{} texture",
            rgba.len(),
            image.width(),
            image.height()
        ))
    })?;
    // `try_reserve_exact` đã cấp đủ: `resize` không cấp lại.
    out.resize(texels.len(), [0; 4]);
    premultiply_bands(luts(), texels, &mut out);
    Ok(UploadPixels::Owned(out.into_flattened()))
}

/// Số texel tối thiểu để chia phép nhân alpha thành băng song song (dưới mức này chi phí dựng luồng
/// lớn hơn phần lợi).
const PARALLEL_TEXELS: usize = 1 << 18;

/// Số băng tối đa (luồng tạm) của một lần nhân alpha.
const MAX_BANDS: usize = 4;

/// Nhân alpha `src` vào `dst` (cùng độ dài). Ảnh từ [`PARALLEL_TEXELS`] texel được chia thành tối đa
/// [`MAX_BANDS`] băng liên tiếp: băng đầu chạy trên luồng gọi, mỗi băng còn lại một luồng tạm
/// (`std::thread::scope`, xong hết trước khi hàm trả về). Không dựng được luồng thì băng đó chạy trên
/// luồng gọi. Kết quả giống hệt bản tuần tự vì mỗi texel độc lập. Đo: `changes/WP-T2.md` mục 5.
fn premultiply_bands(luts: &Luts, src: &[[u8; 4]], dst: &mut [[u8; 4]]) {
    let sequential = |src: &[[u8; 4]], dst: &mut [[u8; 4]]| {
        for (out, texel) in dst.iter_mut().zip(src) {
            *out = luts.premultiply(*texel);
        }
    };
    let bands = spawn_fault::bands().unwrap_or_else(|| {
        std::thread::available_parallelism()
            .map_or(1, std::num::NonZeroUsize::get)
            .min(MAX_BANDS)
    });
    if bands < 2 || src.len() < PARALLEL_TEXELS {
        sequential(src, dst);
        return;
    }
    let band = src.len().div_ceil(bands);
    let mut not_spawned = Vec::new();
    std::thread::scope(|scope| {
        let mut parts = src.chunks(band).zip(dst.chunks_mut(band)).enumerate();
        let first = parts.next();
        for (index, (src, dst)) in parts {
            let spawned = !spawn_fault::refused(index)
                && std::thread::Builder::new()
                    .name("macon-premultiply".into())
                    .spawn_scoped(scope, move || sequential(src, dst))
                    .is_ok();
            if !spawned {
                not_spawned.push(index);
            }
        }
        if let Some((_, (src, dst))) = first {
            sequential(src, dst);
        }
    });
    for index in not_spawned {
        let start = index * band;
        let end = (start + band).min(src.len());
        sequential(&src[start..end], &mut dst[start..end]);
    }
}

/// Tiêm cho test nhánh "không dựng được luồng" của [`premultiply_bands`] (theo luồng gọi). Ngoài test:
/// số băng theo máy, không lần dựng nào bị từ chối.
mod spawn_fault {
    #[cfg(test)]
    std::thread_local! {
        /// `Some((băng, mặt nạ))`: dùng đúng số băng đó, và băng `i` có bit `i` trong mặt nạ coi như
        /// dựng luồng thất bại.
        pub(super) static FAULT: std::cell::Cell<Option<(usize, u32)>> =
            const { std::cell::Cell::new(None) };
    }

    /// Số băng do test đặt.
    #[cfg(test)]
    pub(super) fn bands() -> Option<usize> {
        FAULT.get().map(|(bands, _)| bands)
    }

    /// Lần dựng luồng cho băng `index` bị test từ chối.
    #[cfg(test)]
    pub(super) fn refused(index: usize) -> bool {
        FAULT
            .get()
            .is_some_and(|(_, mask)| (mask >> index) & 1 == 1)
    }

    #[cfg(not(test))]
    pub(super) fn bands() -> Option<usize> {
        None
    }

    #[cfg(not(test))]
    pub(super) fn refused(_: usize) -> bool {
        false
    }
}

/// Kế toán byte của texture. Cả hai trạng thái giữ byte trong sổ: texture luôn giữ đối tượng GPU.
enum Creation {
    /// Chưa có kết quả GPU: byte nằm ở `reserved` của grant (đối tượng đã tồn tại).
    Pending(HeldGrant),
    /// Đã có kết quả GPU (thành công **hoặc** lỗi): byte `held` trong sổ tới khi huỷ.
    Committed(ResourceId),
}

/// Một texture trong bảng. Trạng thái công khai chỉ suy ra bằng [`TextureEntry::status`].
///
/// Bất biến: `creation` là `Pending` khi và chỉ khi `created` còn trong `outstanding` (kết quả của
/// lần tạo là thao tác duy nhất commit grant, [`Textures::resolve`]).
struct TextureEntry<G> {
    width: u32,
    height: u32,
    bytes: u64,
    creation: Creation,
    /// Định danh (revision) của lần tạo.
    created: u64,
    /// Số lần [`Textures::take_damage`] đã chạy lúc tạo: bằng số hiện tại ⇔ texture tạo sau lần lấy
    /// damage trước (mọi mục damage của nó còn trong bản ghi).
    born: u64,
    /// Số mục damage của texture còn giữ trong bản ghi, đếm từ lần lấy thứ `counted`; `counted` cũ hơn
    /// [`Textures::takes`] thì không còn mục nào.
    records: usize,
    counted: u64,
    /// Texture đang có báo cáo trong hàng.
    queued: bool,
    /// Định danh (revision) của mọi thao tác đã nhận còn chờ kết quả GPU, kể cả lần tạo.
    outstanding: Vec<u64>,
    /// Lỗi GPU đầu tiên của một thao tác (chỉ đổi trạng thái công khai; byte vẫn giữ).
    failure: Option<TextureFailure>,
    gpu: G,
}

impl<G> TextureEntry<G> {
    /// Hàm trạng thái duy nhất (bảng ADR 0013 QĐ-5): còn thao tác chờ kết quả GPU ⇒ `Pending`; hết
    /// ⇒ `Failed` theo lỗi đầu tiên nếu có, ngược lại `Ready`.
    fn status(&self) -> TextureStatus {
        match (self.outstanding.is_empty(), self.failure) {
            (false, _) => TextureStatus::Pending,
            (true, Some(failure)) => TextureStatus::Failed(failure),
            (true, None) => TextureStatus::Ready,
        }
    }
}

/// Bỏ **có chủ đích** kết quả GPU của một cập nhật mà `apply` panic: rút định danh khỏi danh sách
/// chờ khi bị thả lúc unwind, nên kết quả muộn của nó (nếu có) bị `resolve` bỏ và không bao giờ được
/// tính cho thao tác khác (Codex wp-t1-r7 #1). `apply` trả về bình thường thì `armed = false`.
struct AbandonOnUnwind<'a> {
    outstanding: &'a mut Vec<u64>,
    op: u64,
    armed: bool,
}

impl Drop for AbandonOnUnwind<'_> {
    fn drop(&mut self) {
        if self.armed {
            self.outstanding.retain(|&op| op != self.op);
        }
    }
}

/// Một lần chuyển trạng thái cần báo cho ứng dụng (một `PlatformEvent::TextureStatus`, WP-T3): danh
/// sách thao tác chờ của texture đã về rỗng. `status` là trạng thái lúc giá trị này được trả.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StatusChange {
    pub(crate) texture: TextureHandle,
    pub(crate) status: TextureStatus,
    /// `content_revision` sau chuyển (`Ready`: không đổi; `Failed`: +1).
    pub(crate) revision: u64,
}

/// Texture vừa huỷ: phần GPU mà chủ còn giữ, phiếu giải phóng của sổ và revision của lần huỷ.
///
/// Byte của texture nằm trong `used` (trạng thái Releasing của sổ) chừng nào giá trị này còn sống.
/// Cách duy nhất để byte rời sổ là [`release`](Self::release): hàm tiêu thụ giá trị, thả phần GPU
/// **trước** rồi mới nộp phiếu, nên không thể nộp phiếu khi còn giữ phần GPU. Bỏ giá trị mà không gọi
/// `release` thì byte nằm lại trong sổ (đếm thừa, không bao giờ đếm thiếu).
#[derive(Debug)]
#[must_use = "the texture bytes stay in the ledger until `release` is called"]
pub(crate) struct Destroyed<G> {
    gpu: G,
    revision: u64,
    pending_ops: usize,
    ticket: ReleaseTicket,
}

impl<G> Destroyed<G> {
    /// `content_revision` của lần huỷ.
    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }

    /// Số thao tác đã nhận mà texture còn chờ kết quả GPU lúc huỷ (kết quả của chúng bị `resolve` bỏ).
    pub(crate) fn pending_ops(&self) -> usize {
        self.pending_ops
    }

    /// Phần GPU, còn giữ tới khi [`release`](Self::release).
    pub(crate) fn gpu(&self) -> &G {
        &self.gpu
    }

    /// Thả phần GPU rồi nộp phiếu cho `ledger` (Releasing → AwaitingGpu). Byte rời `used` ở lần bảo
    /// trì sau đó, khi GPU đã xong submit cuối của texture (H2, H3).
    ///
    /// Phiếu được kiểm **trước** khi thả phần GPU hay tiêu thụ phiếu: `ledger` không nhận phiếu (sổ
    /// khác) ⇒ `Err` với `InvalidHandle` và **chính giá trị này**, nguyên vẹn (phần GPU còn giữ, phiếu
    /// còn nộp được ở sổ đúng). Sau lần kiểm đó, nộp phiếu không thể bị từ chối: lời gọi giữ
    /// `&mut ledger` suốt từ lúc kiểm tới lúc nộp.
    pub(crate) fn release(self, ledger: &mut ResourceLedger) -> Result<(), Rejected<Self>> {
        if !ledger.accepts(&self.ticket) {
            return Err(Rejected {
                error: Error::InvalidHandle(
                    "the texture was released to a ledger that does not hold it".into(),
                ),
                value: self,
            });
        }
        let Self { gpu, ticket, .. } = self;
        drop(gpu);
        // Đã kiểm ở trên trong cùng lời gọi giữ `&mut ledger`: không bị từ chối. Nếu bị (lỗi lập
        // trình), phiếu bị bỏ và byte nằm lại trong sổ: đếm thừa, không bao giờ đếm thiếu.
        let _ = ledger.confirm_released(ticket);
        Ok(())
    }
}

/// Kho texture thuần CPU của một bộ vẽ: bảng tay cầm, trạng thái, revision; byte qua sổ.
///
/// # Một kho, một sổ (Codex wp-t1-r6 #2, #3)
/// Kho gắn với **đúng một** sổ từ lúc dựng ([`new`](Self::new)): mọi grant, mọi mục và mọi phiếu
/// của texture trong kho thuộc sổ đó. [`create`](Self::create) và [`destroy`](Self::destroy) nhận
/// `&mut ResourceLedger` và so danh tính của nó với sổ của kho ở **dòng đầu**, trước khi đọc tay
/// cầm hay đổi bất kỳ trạng thái nào (bảng, revision, phần GPU, cả hai sổ, kể cả gọi bộ lọc đuổi):
/// sai ⇒ `InvalidHandle`, không gì đổi, ở mọi trạng thái của texture.
/// [`resolve`](Self::resolve) không nhận sổ: grant của texture còn chờ (`HeldGrant`) mang chính sổ đã
/// cấp nó, và sổ đó là sổ của kho vì `create` đã kiểm; không có cách truyền sổ sai (theo kiểu).
pub(crate) struct Textures<G> {
    table: ResourceTable<TextureEntry<G>>,
    max_dimension: u32,
    ledger: LedgerId,
    /// Bản ghi damage do tài nguyên: mọi lần revision đổi kể từ lần [`take_damage`](Self::take_damage)
    /// trước. Chỉ [`record`](Self::record) ghi vào; chỉ [`record_destroy`](Self::record_destroy) bỏ.
    damage: ByTexture<ResourceDamage>,
    /// Số lần [`take_damage`](Self::take_damage) đã chạy.
    takes: u64,
    /// Texture vừa hết thao tác chờ mà chưa ai lấy báo cáo ([`next_report`](Self::next_report)).
    reports: Reports,
}

impl<G> Textures<G> {
    /// Kho rỗng của bộ vẽ `renderer`, cạnh tối đa `max_dimension` (giới hạn device), gắn với `ledger`
    /// (sổ của bộ vẽ đó) suốt đời kho.
    pub(crate) fn new(renderer: u64, max_dimension: u32, ledger: &ResourceLedger) -> Self {
        Self {
            table: ResourceTable::new(renderer),
            max_dimension,
            ledger: ledger.id(),
            damage: ByTexture::default(),
            takes: 0,
            reports: Reports::default(),
        }
    }

    /// `ledger` có phải sổ của kho không. Mọi thao tác nhận sổ gọi hàm này **trước** mọi việc khác.
    fn check_ledger(&self, ledger: &ResourceLedger) -> Result<(), Error> {
        if ledger.id() == self.ledger {
            Ok(())
        } else {
            Err(Error::InvalidHandle(
                "the texture store belongs to another resource ledger".into(),
            ))
        }
    }

    /// Chỗ **duy nhất** nối revision vào damage: ghi `(texture, revision)` mỗi lần revision của
    /// texture đổi (tạo, cập nhật được nhận, `Failed`, huỷ). Texture sống vượt `1 + MAX_OUTSTANDING_OPS`
    /// mục chưa lấy thì chỉ giữ mục vừa ghi (D2: phân giải không cần khung, nên không có gì khác chặn nó).
    fn record(&mut self, texture: TextureHandle, revision: u64) {
        self.damage
            .push(texture, ResourceDamage { texture, revision });
        // Mục huỷ được ghi sau khi texture rời bảng: không cần đếm (texture không còn bị bỏ nữa).
        if let Ok(entry) = self.table.get_mut(texture.0) {
            if entry.counted != self.takes {
                entry.counted = self.takes;
                entry.records = 0;
            }
            entry.records += 1;
            if entry.records > 1 + MAX_OUTSTANDING_OPS {
                self.damage.keep_last(texture, entry.records - 1);
                entry.records = 1;
            }
        }
    }

    /// Damage của lần huỷ `texture` (lần huỷ có revision `revision`). Texture tạo **sau** lần
    /// [`take_damage`](Self::take_damage) trước (`born`: mọi mục của nó còn trong bản ghi) chưa khung
    /// nào vẽ và không khung nào vẽ được nữa: mọi mục của nó bị bỏ, không ghi mục huỷ. Nhờ vậy bản ghi
    /// không lớn theo số vòng tạo/huỷ giữa hai lần lấy (Codex wpt2-r1 #1). O(1) khấu hao: biết
    /// "sinh sau lần lấy trước" từ chính mục của texture, bỏ mục bằng [`ByTexture::remove`], không
    /// quét bản ghi (Codex wpt2-r2 #4).
    fn record_destroy(&mut self, texture: TextureHandle, born: Option<usize>, revision: u64) {
        if let Some(records) = born {
            self.damage.remove(texture, records);
        } else {
            self.record(texture, revision);
        }
    }

    /// Số mục sống trong bản ghi damage chưa lấy (chỉ test: kiểm bản ghi bị chặn).
    #[cfg(test)]
    pub(crate) fn damage_len(&self) -> usize {
        self.damage.len()
    }

    /// Độ dài vật lý của bản ghi damage (chỉ test: `< 2 × damage_len()` hoặc 0).
    #[cfg(test)]
    pub(crate) fn damage_footprint(&self) -> usize {
        self.damage.footprint()
    }

    /// Tổng số mục mà các lần nén bản ghi damage đã duyệt (chỉ test).
    #[cfg(test)]
    pub(crate) fn damage_scanned(&self) -> usize {
        self.damage.scanned()
    }

    /// Số báo cáo sống và độ dài vật lý của hàng báo cáo (chỉ test).
    #[cfg(test)]
    pub(crate) fn reports_len(&self) -> (usize, usize) {
        let items = self.reports.items.len();
        (items - self.reports.dead.len(), items)
    }

    /// Đổi nội dung của `texture`: revision mới (bão hoà) và ghi damage cùng lúc.
    fn bump(&mut self, texture: TextureHandle) -> Result<u64, Error> {
        let revision = self.table.bump_revision(texture.0)?;
        self.record(texture, revision);
        Ok(revision)
    }

    /// Mốc của hàng báo cáo lúc này: [`next_report`](Self::next_report) với mốc đó chỉ lấy các báo cáo đã
    /// có, không lấy báo cáo sinh sau (E4).
    pub(crate) fn report_mark(&self) -> u64 {
        self.reports.last
    }

    /// Có báo cáo nào ghi sau mốc `after` không.
    pub(crate) fn has_report_after(&self, after: u64) -> bool {
        self.reports.any_after(after)
    }

    /// Lấy báo cáo kế tiếp tới mốc `until`, với trạng thái và revision **lúc này**. Texture lại `Pending`
    /// thì báo cáo của nó bị bỏ: lần phân giải sau ghi báo cáo mới.
    pub(crate) fn next_report(&mut self, until: u64) -> Option<StatusChange> {
        while let Some(texture) = self.reports.pop(until) {
            // Huỷ gỡ báo cáo của texture, nên tay cầm trong hàng luôn sống.
            let Ok(entry) = self.table.get_mut(texture.0) else {
                debug_assert!(false, "a destroyed texture kept its report");
                continue;
            };
            entry.queued = false;
            let status = entry.status();
            if status == TextureStatus::Pending {
                continue;
            }
            if let Ok(revision) = self.table.revision(texture.0) {
                return Some(StatusChange {
                    texture,
                    status,
                    revision,
                });
            }
        }
        None
    }

    /// Lấy và xoá bản ghi damage (đầu mỗi khung). Mỗi phần tử là một lần revision đổi, theo thứ tự.
    pub(crate) fn take_damage(&mut self) -> Vec<ResourceDamage> {
        self.takes += 1;
        self.damage.take()
    }

    /// Cạnh tối đa của texture.
    pub(crate) fn max_dimension(&self) -> u32 {
        self.max_dimension
    }

    /// Số texture sống.
    pub(crate) fn len(&self) -> usize {
        self.table.len()
    }

    /// Số ô của bảng (để kiểm bảng không phình).
    pub(crate) fn slot_count(&self) -> usize {
        self.table.slot_count()
    }

    /// `content_revision` lớn nhất đã cấp.
    pub(crate) fn last_revision(&self) -> u64 {
        self.table.last_revision()
    }

    /// Tạo texture từ `image`. Kiểm CPU đồng bộ (kích thước, revision còn cấp được), **dành** ô trong
    /// bảng texture rồi byte và ô trong sổ (một grant), nhân alpha, rồi gọi `make` với byte
    /// premultiplied để tạo và ghi phần GPU. Mọi lỗi trả `Err`; bảng texture và revision giữ nguyên
    /// (ô dành được trả), sổ không còn grant hay reservation nào của lời gọi (grant bị thả là hoàn
    /// trả, L2a) và `used` không tăng (L2e). Ngoại lệ có chủ đích (ADR 0015 L2d): thang từ chối của
    /// sổ có thể đã **đuổi** mục cache Giữ lại (byte sang `pending_release`, hạn mức mềm trả, danh
    /// sách ở [`ResourceLedger::take_evictions`]) và bảo trì có thể đã trả khoản chờ, rồi vẫn từ chối;
    /// việc đuổi không được hoàn tác. Lỗi CPU không bao giờ tới sau `make`. `make` panic thì cả hai
    /// ô và grant cũng được trả khi unwind (`ReservedSlot`, `ResourceGrant`). Hợp đồng của `make`:
    /// trả `Err` hoặc panic thì không để lại đối tượng GPU nào. `make` trả đối tượng ⇒ grant đổi
    /// ngay sang `HeldGrant`, rồi việc ghi texture vào bảng **không thể lỗi** (ô đã dành). Thành công
    /// ⇒ texture `Pending` với revision mới (ghi damage); trả định danh của lần tạo để báo kết quả
    /// GPU sau bằng [`resolve`](Self::resolve).
    pub(crate) fn create(
        &mut self,
        ledger: &mut ResourceLedger,
        pins: &dyn Evictable,
        image: &DecodedImage,
        make: impl FnOnce(&[u8]) -> Result<G, Error>,
    ) -> Result<TextureOp, Error> {
        self.check_ledger(ledger)?;
        let (width, height) = (image.width(), image.height());
        let bytes = texture_bytes(width, height, self.max_dimension)?;
        self.table.reserve_revision()?;
        // Revision mà `insert` dưới đây sẽ cấp: kho giữ `&mut self` suốt lời gọi nên không ai cấp
        // revision xen giữa (bộ lọc đuổi chỉ chạm sổ).
        let created = self.table.last_revision().saturating_add(1);
        // Ô của kho: trả khi `slot` bị thả mà chưa điền (lỗi trả sớm, hoặc unwind vì `make` panic).
        let slot = self
            .table
            .reserve_guarded()
            .map_err(|_| Error::Budget("too many textures".into()))?;
        // Mọi bước có thể thất bại còn lại, trước và gồm cả `make`. Lỗi ⇒ `slot` trả ô, grant bị thả
        // là hoàn trả: đối tượng GPU chưa tồn tại.
        let scratch = scratch_bytes(image);
        let request = ReserveRequest::new(ResourceKind::AppTexture, Retention::Explicit, bytes)
            .with_cpu_scratch(scratch);
        let grant = ledger
            .try_reserve(request, pins)
            .map_err(|refusal| refusal.to_error(ResourceKind::AppTexture, bytes))?;
        let pixels = upload_pixels_with(image, scratch)?;
        let gpu = make(pixels.bytes())?;
        // Đối tượng GPU vừa tồn tại: đổi token ngay, trước mọi việc khác. Từ đây byte không bao giờ
        // được hoàn trả, và không còn bước nào có thể lỗi.
        let mut held = grant.object_created();
        drop(pixels);
        held.release_scratch();
        let handle = TextureHandle(slot.insert(TextureEntry {
            width,
            height,
            bytes,
            creation: Creation::Pending(held),
            created,
            born: self.takes,
            records: 0,
            counted: self.takes,
            queued: false,
            outstanding: vec![created],
            failure: None,
            gpu,
        }));
        debug_assert_eq!(self.table.revision(handle.0).ok(), Some(created));
        self.record(handle, created);
        Ok(TextureOp {
            texture: handle,
            op: created,
        })
    }

    /// Thay vùng kích thước `image` tại `origin` (ADR 0013 4.1). Sổ phải là sổ của kho (dòng đầu).
    /// Kiểm CPU theo thứ tự: sổ, tay cầm, trạng thái (`Failed` ⇒ `InvalidHandle`: nội dung đã mất,
    /// ứng dụng huỷ rồi tạo lại), vùng (`InvalidSize`), số thao tác chờ (`Budget` ở
    /// [`MAX_OUTSTANDING_OPS`]), revision còn cấp được (`Budget`), CPU tạm từ sổ của kho (`Budget`).
    /// Rồi phần GPU chạy **hai giai đoạn tách theo kiểu** (Codex wp-t1-r6 #1, r7):
    ///
    /// 1. `prepare(vùng, byte premultiplied) -> Result<P, Error>`: mọi việc **có thể lỗi** của phía
    ///    GPU (kiểm device, dựng bố cục bản chép). Giai đoạn này **không nhận phần GPU**: kho giữ nó và
    ///    `&mut self` không cho ai khác mượn, nên không có đường nào đổi nội dung texture ở đây (người
    ///    gọi không được giữ bản sao tay cầm GPU ngoài kho; `gpu/textures.rs` không giữ). `Err` ⇒ lời
    ///    gọi trả chính lỗi đó; nội dung, trạng thái, revision, bản ghi damage và sổ không đổi.
    ///    **Panic tiếp tục unwind** (không thành `Err`); khi đó cũng không gì đổi (CPU tạm hoàn trả
    ///    khi unwind).
    /// 2. `apply(&mut phần GPU, vùng, byte, P)`: ghi vào texture; kiểu trả về `()`, nên khi giai đoạn
    ///    1 đã thành công thì cập nhật luôn được nhận. **Trước** khi `apply` chạy: revision +1, ghi
    ///    damage, và định danh mới vào danh sách chờ. `apply` panic (coi như đã ghi: nội dung không còn
    ///    bảo đảm) thì unwind tiếp; revision và damage đã ghi, và định danh bị **rút** khỏi danh sách
    ///    chờ (kết quả GPU của nó bị bỏ có chủ đích, không bao giờ tính cho thao tác khác); trạng thái
    ///    là trạng thái của các thao tác còn lại; CPU tạm hoàn trả khi unwind.
    ///
    /// Lỗi CPU không bao giờ tới sau `prepare`. Thành công ⇒ `Pending`; trả định danh của cập nhật.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn update<P>(
        &mut self,
        ledger: &mut ResourceLedger,
        pins: &dyn Evictable,
        texture: TextureHandle,
        origin: (u32, u32),
        image: &DecodedImage,
        prepare: impl FnOnce(PixelRegion, &[u8]) -> Result<P, Error>,
        apply: impl FnOnce(&mut G, PixelRegion, &[u8], P),
    ) -> Result<TextureOp, Error> {
        self.check_ledger(ledger)?;
        let entry = self.table.get(texture.0)?;
        if let TextureStatus::Failed(failure) = entry.status() {
            return Err(Error::InvalidHandle(format!(
                "texture failed on the GPU ({failure:?}); destroy it and create a new one"
            )));
        }
        let region = update_region(
            (entry.width, entry.height),
            origin,
            (image.width(), image.height()),
        )?;
        if entry.outstanding.len() >= MAX_OUTSTANDING_OPS {
            return Err(Error::Budget(
                "too many operations on this texture are waiting for their GPU result".into(),
            ));
        }
        self.table.reserve_revision()?;
        let scratch = scratch_bytes(image);
        // Grant chỉ có CPU tạm (không đối tượng GPU nào của riêng nó: byte GPU của texture nằm ở
        // grant/mục của lần tạo). Thả nó (kể cả khi unwind) là hoàn trả, đúng nghĩa L2b.
        let grant = if scratch > 0 {
            let request = ReserveRequest::new(ResourceKind::AppTexture, Retention::Frame, 0)
                .with_cpu_scratch(scratch);
            Some(
                ledger
                    .try_reserve(request, pins)
                    .map_err(|refusal| refusal.to_error(ResourceKind::AppTexture, 0))?,
            )
        } else {
            None
        };
        let pixels = upload_pixels_with(image, scratch)?;
        // Giai đoạn 1: bước cuối có thể lỗi; không có phần GPU trong tay.
        let prepared = prepare(region, pixels.bytes())?;
        // Tay cầm vừa kiểm trong cùng `&mut self`, `reserve_revision` bảo đảm còn revision: hai bước
        // dưới không lỗi. Nếu lỗi (lỗi lập trình) thì chưa gì chạm GPU.
        let op = self.bump(texture)?;
        let entry = self.table.get_mut(texture.0)?;
        entry.outstanding.push(op);
        let TextureEntry {
            outstanding, gpu, ..
        } = entry;
        let mut abandon = AbandonOnUnwind {
            outstanding,
            op,
            armed: true,
        };
        // Giai đoạn 2: không thể lỗi theo kiểu.
        apply(gpu, region, pixels.bytes(), prepared);
        abandon.armed = false;
        drop(abandon);
        drop(pixels);
        if let Some(grant) = grant {
            grant.abort_before_object();
        }
        Ok(TextureOp { texture, op })
    }

    /// Huỷ `texture` ở mọi trạng thái (H1: tay cầm chết ngay), kể cả sau mất device và khi bộ đếm
    /// revision đã cạn (`Ok`, slot trả lại). Revision +1 (ghi damage; texture tạo sau lần
    /// `take_damage` trước thì bỏ mọi mục damage của nó, xem `record_destroy`). Byte GPU chuyển sang trạng thái
    /// Releasing của sổ; phần GPU trả cho chủ trong [`Destroyed`], và byte chỉ rời sổ sau khi chủ gọi
    /// [`Destroyed::release`] và GPU đã xong submit `last_submit` (H2, H3). Kết quả GPU tới sau của mọi
    /// thao tác của texture bị `resolve` bỏ. Lần hai ⇒ `InvalidHandle`.
    ///
    /// Thứ tự: danh tính sổ được kiểm ở dòng đầu, ở **mọi** trạng thái (r6 #2: trước đó texture còn
    /// `Pending` bỏ qua `ledger` và giải phóng ở sổ gốc, còn texture đã xác nhận bị từ chối). Sai sổ
    /// ⇒ `InvalidHandle`, texture và cả hai sổ không đổi. Sau đó `begin_release` của texture đã xác
    /// nhận chạy **trước** khi thu hồi ô (không còn bị từ chối: mục sống ở chính sổ này). Texture còn
    /// `Pending` đi qua [`HeldGrant::begin_release`], không thể lỗi.
    pub(crate) fn destroy(
        &mut self,
        ledger: &mut ResourceLedger,
        texture: TextureHandle,
        last_submit: u64,
    ) -> Result<Destroyed<G>, Error> {
        self.check_ledger(ledger)?;
        let committed = match self.table.get(texture.0)?.creation {
            Creation::Committed(id) => Some(ledger.begin_release(id, last_submit)?),
            Creation::Pending(_) => None,
        };
        // Tay cầm vừa kiểm trong cùng `&mut self`: không lỗi. Nếu lỗi (lỗi lập trình), phiếu bị bỏ
        // và byte nằm lại trong sổ: đếm thừa, không bao giờ đếm thiếu.
        let removed = self.table.remove(texture.0)?;
        let entry = removed.value;
        if entry.queued {
            self.reports.remove(texture);
        }
        let born = (entry.born == self.takes).then_some(entry.records);
        self.record_destroy(texture, born, removed.revision);
        let ticket = match (entry.creation, committed) {
            // Đang chờ lần tạo: đối tượng đã tồn tại, nên byte đi qua cùng vòng đời giải phóng như
            // texture đã xác nhận, không hoàn trả thẳng.
            (Creation::Pending(held), _) => held.begin_release(last_submit),
            (Creation::Committed(_), Some(ticket)) => ticket,
            (Creation::Committed(_), None) => {
                unreachable!("a committed texture got its ticket before the slot was released")
            }
        };
        Ok(Destroyed {
            gpu: entry.gpu,
            revision: removed.revision,
            pending_ops: entry.outstanding.len(),
            ticket,
        })
    }

    /// Kết quả GPU của **đúng** thao tác `op` (phía GPU biết nó từ error scope của chính thao tác).
    /// Chỉ nhận khi `op` còn trong danh sách chờ của texture; ngược lại (texture đã huỷ, kết quả trùng
    /// hay muộn, thao tác đã bị bỏ vì `apply` panic) ⇒ `None`, không đổi gì. Khi nhận: rút `op`; nếu
    /// `op` là lần tạo thì grant commit (với **mọi** kết quả, không thể lỗi: kho vẫn giữ đối tượng
    /// GPU, mất device không chứng minh GPU chưa cấp bộ nhớ; byte giữ tới khi huỷ); lỗi đầu tiên được
    /// giữ để suy `Failed`. Danh sách chờ về rỗng ⇒ trả lần chuyển cần báo theo
    /// [`TextureEntry::status`]: `Ready` (revision không đổi) hoặc `Failed` (revision +1, ghi damage),
    /// và ghi texture vào hàng báo cáo nếu chưa có. Còn thao tác chờ ⇒ `None` (gộp: một sự kiện cho kết
    /// quả cuối). Không lấy damage (D1).
    pub(crate) fn resolve(
        &mut self,
        op: TextureOp,
        result: Result<(), TextureFailure>,
    ) -> Option<StatusChange> {
        let texture = op.texture;
        let entry = self.table.get_mut(texture.0).ok()?;
        let at = entry.outstanding.iter().position(|&o| o == op.op)?;
        entry.outstanding.swap_remove(at);
        if op.op == entry.created {
            // Chỗ giữ tạm trong lúc lấy grant ra; bị ghi đè ngay dưới đây bằng id thật.
            let placeholder = Creation::Committed(ResourceId::placeholder());
            if let Creation::Pending(held) = std::mem::replace(&mut entry.creation, placeholder) {
                // Đối tượng tồn tại với mọi kết quả: commit (không thể lỗi).
                entry.creation = Creation::Committed(held.commit());
            }
        }
        if let Err(failure) = result {
            entry.failure.get_or_insert(failure);
        }
        if !entry.outstanding.is_empty() {
            return None;
        }
        let status = entry.status();
        if !std::mem::replace(&mut entry.queued, true) {
            self.reports.push(texture);
        }
        // Tay cầm vừa tra thành công nên hai lời gọi dưới đây không lỗi; `bump` bão hoà nên cạn
        // revision không làm mất sự kiện `Failed` (revision báo ra khi đó là `SATURATED_REVISION`, mà
        // bên dùng coi là luôn không hợp lệ).
        let revision = match status {
            TextureStatus::Failed(_) => self.bump(texture),
            _ => self.table.revision(texture.0),
        }
        .ok()?;
        Some(StatusChange {
            texture,
            status,
            revision,
        })
    }

    /// Thông tin của `texture`.
    pub(crate) fn info(&self, texture: TextureHandle) -> Result<TextureInfo, Error> {
        let entry = self.table.get(texture.0)?;
        Ok(TextureInfo {
            width: entry.width,
            height: entry.height,
            bytes: entry.bytes,
            status: entry.status(),
        })
    }

    /// Số thao tác của `texture` còn chờ kết quả GPU.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn pending_ops(&self, texture: TextureHandle) -> Result<usize, Error> {
        self.table.get(texture.0).map(|e| e.outstanding.len())
    }

    /// Trạng thái của `texture`.
    pub(crate) fn status(&self, texture: TextureHandle) -> Result<TextureStatus, Error> {
        self.table.get(texture.0).map(TextureEntry::status)
    }

    /// `content_revision` của `texture` (ADR 0015 QĐ-13).
    pub(crate) fn revision(&self, texture: TextureHandle) -> Result<u64, Error> {
        self.table.revision(texture.0)
    }

    /// Phần GPU của `texture` (để vẽ; `Failed` vẫn trả, bộ vẽ tự bỏ theo trạng thái).
    pub(crate) fn gpu(&self, texture: TextureHandle) -> Result<&G, Error> {
        self.table.get(texture.0).map(|entry| &entry.gpu)
    }
}

#[cfg(test)]
mod ownership_model;
#[cfg(test)]
mod tests;
