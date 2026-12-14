//! Texture của ứng dụng, phần thuần CPU (ADR 0013; WP-T1): tay cầm, trạng thái, kiểm kích thước và
//! vùng cập nhật, nhân alpha CPU, và bảng trạng thái/`content_revision` của ADR 0013 QĐ-5 trên
//! `ResourceTable` và `ResourceLedger` (ADR 0015 QĐ-2, QĐ-4, QĐ-13).
//!
//! Mọi kiểu ở đây là `pub(crate)`: API công khai (`Context::create_texture`...) thuộc WP-T3, kho
//! texture trong `Gpu` thuộc WP-T2. Phần GPU được truyền vào dưới dạng closure (`make`) và kết
//! quả GPU bất đồng bộ báo bằng [`Textures::resolve`], nên mọi quy tắc trạng thái test được không
//! cần GPU.
//!
//! # Lưu trữ (ADR 0013 QĐ-3 (b))
//! Đầu vào là `DecodedImage`: RGBA8, mã hoá sRGB, alpha thẳng. Texture lưu `Rgba8UnormSrgb`
//! **premultiplied tuyến tính**: với mỗi texel, giải mã sRGB → tuyến tính, nhân alpha, mã hoá sRGB
//! lại. Texel đục (`α = 255`) giữ nguyên byte; `α = 0` thành 0. Ảnh đục hoàn toàn tải thẳng, không
//! cấp bộ đệm tạm. Giải mã dùng bảng 256 mục (tuyến tính 16 bit); mã hoá dùng bảng 65 536 mục
//! (64 KiB, dựng một lần mỗi tiến trình) đánh chỉ số bằng giá trị tuyến tính 16 bit: khứ hồi 8 bit ở
//! `α = 255` bằng tuyệt đối, sai số so công thức `f64` ≤ 1/255 (test V2).

use std::sync::OnceLock;

use crate::error::Error;
use crate::graphics::image::DecodedImage;
use crate::resource::ledger::{
    Evictable, Rejected, ReleaseTicket, ReserveRequest, ResourceGrant, ResourceId, ResourceKind,
    ResourceLedger, Retention,
};
use crate::resource::table::{RawHandle, ResourceTable};

/// Byte mỗi texel (RGBA8).
pub(crate) const BYTES_PER_TEXEL: u64 = 4;

/// Tay cầm tới một texture do bộ vẽ sở hữu. `Copy`, không giữ dữ liệu (ADR 0013 QĐ-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct TextureHandle(RawHandle);

/// Trạng thái kết quả GPU của thao tác gần nhất trên texture (ADR 0013 QĐ-5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextureStatus {
    /// Đã nhận, chưa có kết quả GPU. Vẽ được bình thường.
    Pending,
    /// GPU đã xác nhận.
    Ready,
    /// GPU báo lỗi: texture bị bỏ khi vẽ; ứng dụng nên huỷ để trả slot.
    Failed(TextureFailure),
}

/// Loại lỗi GPU bất đồng bộ (ADR 0013 QĐ-9 (B)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextureFailure {
    /// OOM bắt qua error scope.
    OutOfMemory,
    /// Lỗi validation của wgpu (lỗi cài đặt).
    Validation,
    /// Mất device sau khi thao tác đã được nhận.
    DeviceLost,
}

/// Thông tin một texture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TextureInfo {
    /// Rộng (pixel).
    pub(crate) width: u32,
    /// Cao (pixel).
    pub(crate) height: u32,
    /// Byte GPU tính vào `ResourceBudget`.
    pub(crate) bytes: u64,
    pub(crate) status: TextureStatus,
}

/// Vùng chữ nhật theo pixel của texture: `[x, x + width) × [y, y + height)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct PixelRegion {
    pub(crate) x: u32,
    pub(crate) y: u32,
    pub(crate) width: u32,
    pub(crate) height: u32,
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

/// Hai bảng tra của phép nhân alpha, dựng một lần mỗi tiến trình.
struct Luts {
    /// sRGB 8 bit → tuyến tính 16 bit (`round(linear × 65535)`), công thức chuẩn sRGB.
    decode: [u16; 256],
    /// Tuyến tính 16 bit → sRGB 8 bit (`round(srgb(i / 65535) × 255)`), 65 536 mục (64 KiB).
    encode: Box<[u8; 65_536]>,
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
        Luts { decode, encode }
    })
}

impl Luts {
    /// Nhân alpha một texel (xem [`premultiply_texel`]).
    #[inline]
    fn premultiply(&self, texel: [u8; 4]) -> [u8; 4] {
        match texel[3] {
            255 => texel,
            0 => [0; 4],
            alpha => {
                let a = u32::from(alpha);
                let channel = |c: u8| {
                    // `decode ≤ 65535` và `a ≤ 254` nên kết quả `≤ 65535`: ép `u16` không mất gì,
                    // và chỉ số luôn trong bảng 65 536 mục (không cần kiểm biên).
                    let premultiplied = (u32::from(self.decode[usize::from(c)]) * a + 127) / 255;
                    self.encode[usize::from(premultiplied as u16)]
                };
                [
                    channel(texel[0]),
                    channel(texel[1]),
                    channel(texel[2]),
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
    if image
        .rgba()
        .as_chunks::<4>()
        .0
        .iter()
        .all(|texel| texel[3] == 255)
    {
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
    let rgba = image.rgba();
    if scratch_bytes(image) == 0 {
        return Ok(UploadPixels::Borrowed(rgba));
    }
    let mut out = Vec::new();
    out.try_reserve_exact(rgba.len()).map_err(|_| {
        Error::Budget(format!(
            "cannot allocate {} bytes to premultiply a {}x{} texture",
            rgba.len(),
            image.width(),
            image.height()
        ))
    })?;
    // `try_reserve_exact` đã cấp đủ: `resize` không cấp lại.
    out.resize(rgba.len(), 0);
    let luts = luts();
    for (dst, src) in out
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(rgba.as_chunks::<4>().0)
    {
        *dst = luts.premultiply(*src);
    }
    Ok(UploadPixels::Owned(out))
}

/// Thao tác GPU mà một kết quả thuộc về. Phía GPU (WP-T2) biết điều này từ error scope của chính
/// thao tác; kết quả của tạo và của cập nhật có thể tới theo bất kỳ thứ tự nào.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextureOp {
    /// Lần tạo texture.
    Create,
    /// Một lần cập nhật vùng.
    Update,
}

/// Kết quả lần tạo, kèm kế toán byte của texture.
enum Creation {
    /// Chưa có kết quả GPU: byte nằm ở `reserved` của grant.
    Pending(ResourceGrant),
    /// GPU xác nhận: byte `held` trong sổ tới khi huỷ, **kể cả** khi một cập nhật sau đó lỗi.
    Committed(ResourceId),
    /// GPU báo lỗi khi tạo: grant đã hoàn trả, texture không giữ bộ nhớ GPU.
    Failed(TextureFailure),
}

/// Một texture trong bảng. Kết quả tạo và kết quả cập nhật được theo dõi **riêng**; trạng thái công
/// khai chỉ suy ra từ hai phần đó bằng [`TextureEntry::settled_status`].
struct TextureEntry<G> {
    width: u32,
    height: u32,
    bytes: u64,
    /// Trạng thái đã báo gần nhất.
    status: TextureStatus,
    creation: Creation,
    /// Số cập nhật đã nhận, chưa có kết quả GPU.
    updates: u32,
    /// Lỗi GPU đầu tiên của các cập nhật trong đợt chờ.
    update_failure: Option<TextureFailure>,
    gpu: G,
}

impl<G> TextureEntry<G> {
    /// Hàm chuyển trạng thái duy nhất (bảng ADR 0013 QĐ-5): còn kết quả nào chờ ⇒ `Pending` (thao
    /// tác trong lúc `Pending` gộp); tạo lỗi ⇒ `Failed` theo lỗi tạo; tạo xong mà một cập nhật lỗi
    /// ⇒ `Failed` theo lỗi cập nhật; còn lại ⇒ `Ready`.
    fn settled_status(&self) -> TextureStatus {
        match (&self.creation, self.updates) {
            (Creation::Pending(_), _) | (_, 1..) => TextureStatus::Pending,
            (Creation::Failed(failure), 0) => TextureStatus::Failed(*failure),
            (Creation::Committed(_), 0) => match self.update_failure {
                Some(failure) => TextureStatus::Failed(failure),
                None => TextureStatus::Ready,
            },
        }
    }
}

/// Một lần chuyển trạng thái cần báo cho ứng dụng (một `PlatformEvent::TextureStatus`, WP-T3).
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
    /// `None`: lần tạo đã lỗi trên GPU, texture không giữ byte nào trong sổ.
    ticket: Option<ReleaseTicket>,
}

impl<G> Destroyed<G> {
    /// `content_revision` của lần huỷ.
    pub(crate) fn revision(&self) -> u64 {
        self.revision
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
        if let Some(ticket) = &self.ticket
            && !ledger.accepts(ticket)
        {
            return Err(Rejected {
                error: Error::InvalidHandle(
                    "the texture was released to a ledger that does not hold it".into(),
                ),
                value: self,
            });
        }
        let Self { gpu, ticket, .. } = self;
        drop(gpu);
        if let Some(ticket) = ticket {
            // Đã kiểm ở trên trong cùng lời gọi giữ `&mut ledger`: không bị từ chối. Nếu bị (lỗi lập
            // trình), phiếu bị bỏ và byte nằm lại trong sổ: đếm thừa, không bao giờ đếm thiếu.
            let _ = ledger.confirm_released(ticket);
        }
        Ok(())
    }
}

/// Kho texture thuần CPU của một bộ vẽ: bảng tay cầm, trạng thái, revision; byte qua sổ.
pub(crate) struct Textures<G> {
    table: ResourceTable<TextureEntry<G>>,
    max_dimension: u32,
}

impl<G> Textures<G> {
    /// Kho rỗng của bộ vẽ `renderer`, cạnh tối đa `max_dimension` (giới hạn device).
    pub(crate) fn new(renderer: u64, max_dimension: u32) -> Self {
        Self {
            table: ResourceTable::new(renderer),
            max_dimension,
        }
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
    /// premultiplied để tạo và ghi phần GPU. Mọi lỗi trả `Err` và **không đổi gì**: bảng, sổ và
    /// revision giữ nguyên (ô dành được trả, grant bị thả là hoàn trả); lỗi CPU không bao giờ tới sau
    /// `make`. Sau `make`, việc ghi texture vào bảng **không thể lỗi** (ô đã dành). Thành công ⇒
    /// texture `Pending` với revision mới; kết quả GPU báo sau bằng [`resolve`](Self::resolve).
    pub(crate) fn create(
        &mut self,
        ledger: &mut ResourceLedger,
        pins: &dyn Evictable,
        image: &DecodedImage,
        make: impl FnOnce(&[u8]) -> Result<G, Error>,
    ) -> Result<TextureHandle, Error> {
        let (width, height) = (image.width(), image.height());
        let bytes = texture_bytes(width, height, self.max_dimension)?;
        self.table.reserve_revision()?;
        let slot = self
            .table
            .reserve_slot()
            .map_err(|_| Error::Budget("too many textures".into()))?;
        // Mọi bước có thể thất bại còn lại, trước và gồm cả `make`. Lỗi ⇒ trả ô dành, grant (nếu
        // đã có) bị thả là hoàn trả; đối tượng GPU chưa tồn tại.
        let made = (|| -> Result<(ResourceGrant, G), Error> {
            let request = ReserveRequest::new(ResourceKind::AppTexture, Retention::Explicit, bytes)
                .with_cpu_scratch(scratch_bytes(image));
            let mut grant = ledger
                .try_reserve(request, pins)
                .map_err(|refusal| refusal.to_error(ResourceKind::AppTexture, bytes))?;
            let pixels = upload_pixels(image)?;
            let gpu = make(pixels.bytes())?;
            drop(pixels);
            grant.release_scratch();
            Ok((grant, gpu))
        })();
        let (grant, gpu) = match made {
            Ok(made) => made,
            Err(error) => {
                self.table.cancel_reservation(slot);
                return Err(error);
            }
        };
        // Đối tượng GPU đã tồn tại: từ đây không còn bước nào có thể lỗi.
        let handle = self.table.insert_reserved(
            slot,
            TextureEntry {
                width,
                height,
                bytes,
                status: TextureStatus::Pending,
                creation: Creation::Pending(grant),
                updates: 0,
                update_failure: None,
                gpu,
            },
        );
        Ok(TextureHandle(handle))
    }

    /// Thay vùng kích thước `image` tại `origin` (ADR 0013 4.1). Kiểm CPU (tay cầm, trạng thái, vùng,
    /// revision còn cấp được, CPU tạm) rồi gọi `make` với phần GPU, vùng và byte premultiplied. Lỗi ⇒
    /// `Err`, texture, trạng thái và revision giữ nguyên; lỗi CPU không bao giờ tới sau `make`.
    /// Thành công ⇒ `Pending`, revision +1. Texture `Failed` không cập nhật được (`InvalidHandle`):
    /// nội dung đã mất, ứng dụng huỷ rồi tạo lại.
    pub(crate) fn update(
        &mut self,
        ledger: &mut ResourceLedger,
        pins: &dyn Evictable,
        texture: TextureHandle,
        origin: (u32, u32),
        image: &DecodedImage,
        make: impl FnOnce(&mut G, PixelRegion, &[u8]) -> Result<(), Error>,
    ) -> Result<u64, Error> {
        let entry = self.table.get(texture.0)?;
        if let TextureStatus::Failed(failure) = entry.status {
            return Err(Error::InvalidHandle(format!(
                "texture failed on the GPU ({failure:?}); destroy it and create a new one"
            )));
        }
        let region = update_region(
            (entry.width, entry.height),
            origin,
            (image.width(), image.height()),
        )?;
        self.table.reserve_revision()?;
        let scratch = scratch_bytes(image);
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
        let pixels = upload_pixels(image)?;
        make(
            &mut self.table.get_mut(texture.0)?.gpu,
            region,
            pixels.bytes(),
        )?;
        drop(pixels);
        // Bộ đệm tạm đã thả: grant chỉ có phần CPU, thả là hoàn trả.
        drop(grant);
        // Không lỗi: tay cầm đã kiểm và `reserve_revision` bảo đảm còn revision.
        let revision = self.table.bump_revision(texture.0)?;
        let entry = self.table.get_mut(texture.0)?;
        entry.updates += 1;
        entry.status = entry.settled_status();
        Ok(revision)
    }

    /// Huỷ `texture` ở mọi trạng thái (H1: tay cầm chết ngay), kể cả sau mất device và khi bộ đếm
    /// revision đã cạn (`Ok`, slot trả lại). Byte GPU chuyển sang trạng thái Releasing của sổ; phần
    /// GPU trả cho chủ trong [`Destroyed`], và byte chỉ rời sổ sau khi chủ gọi
    /// [`Destroyed::release`] và GPU đã xong submit `last_submit` (H2, H3). Lần hai ⇒
    /// `InvalidHandle`.
    ///
    /// Thứ tự: bước duy nhất có thể bị sổ từ chối (`begin_release` của texture đã xác nhận, khi
    /// `ledger` không phải sổ đã cấp nó) chạy **trước** khi thu hồi ô, nên bị từ chối thì texture còn
    /// nguyên. Texture còn `Pending` đi qua [`ResourceGrant::release`], không thể lỗi.
    pub(crate) fn destroy(
        &mut self,
        ledger: &mut ResourceLedger,
        texture: TextureHandle,
        last_submit: u64,
    ) -> Result<Destroyed<G>, Error> {
        let committed = match self.table.get(texture.0)?.creation {
            Creation::Committed(id) => Some(ledger.begin_release(id, last_submit)?),
            Creation::Pending(_) | Creation::Failed(_) => None,
        };
        // Tay cầm vừa kiểm trong cùng `&mut self`: không lỗi. Nếu lỗi (lỗi lập trình), phiếu bị bỏ
        // và byte nằm lại trong sổ: đếm thừa, không bao giờ đếm thiếu.
        let removed = self.table.remove(texture.0)?;
        let entry = removed.value;
        let ticket = match entry.creation {
            // Đang chờ lần tạo: GPU có thể đã cấp bộ nhớ, nên byte đi qua cùng vòng đời giải phóng
            // như texture đã xác nhận, không hoàn trả thẳng.
            Creation::Pending(grant) => Some(grant.release(last_submit)),
            Creation::Committed(_) => committed,
            Creation::Failed(_) => None,
        };
        Ok(Destroyed {
            gpu: entry.gpu,
            revision: removed.revision,
            ticket,
        })
    }

    /// Kết quả GPU của **một** thao tác `op` đã nhận trên `texture`, theo bất kỳ thứ tự nào. Kết quả
    /// tạo được áp ngay vào kế toán: thành công ⇒ grant commit, không thể lỗi (byte giữ tới khi huỷ,
    /// kể cả khi một cập nhật sau đó lỗi); lỗi ⇒ grant hoàn trả (GPU không giữ bộ nhớ). Trả lần
    /// chuyển trạng thái cần báo: chỉ khi mọi thao tác đang chờ đã có kết quả (gộp), `Ready`
    /// (revision không đổi) hoặc `Failed` (revision +1) theo [`TextureEntry::settled_status`].
    /// Texture đã huỷ, hoặc không có thao tác `op` đang chờ ⇒ `None`, không đổi gì.
    pub(crate) fn resolve(
        &mut self,
        texture: TextureHandle,
        op: TextureOp,
        result: Result<(), TextureFailure>,
    ) -> Option<StatusChange> {
        let entry = self.table.get_mut(texture.0).ok()?;
        match op {
            TextureOp::Create => {
                // Chỗ giữ tạm trong lúc lấy grant ra; luôn bị ghi đè ngay dưới đây.
                let placeholder = Creation::Failed(TextureFailure::DeviceLost);
                entry.creation = match std::mem::replace(&mut entry.creation, placeholder) {
                    Creation::Pending(grant) => match result {
                        // Đối tượng GPU tồn tại: commit không thể lỗi (ô của sổ dành lúc cấp).
                        Ok(()) => Creation::Committed(grant.commit()),
                        // Lần tạo thất bại: GPU không giữ bộ nhớ, thả grant là hoàn trả.
                        Err(failure) => Creation::Failed(failure),
                    },
                    settled => {
                        entry.creation = settled;
                        return None;
                    }
                };
            }
            TextureOp::Update => {
                if entry.updates == 0 {
                    return None;
                }
                entry.updates -= 1;
                if let Err(failure) = result {
                    entry.update_failure.get_or_insert(failure);
                }
            }
        }
        let status = entry.settled_status();
        if status == entry.status {
            // Còn kết quả chờ: gộp, chưa báo.
            return None;
        }
        entry.status = status;
        // Tay cầm vừa tra thành công nên hai lời gọi dưới đây không lỗi; `bump_revision` bão hoà nên
        // cạn revision không làm mất sự kiện `Failed` (revision báo ra khi đó là
        // `SATURATED_REVISION`, mà bên dùng coi là luôn không hợp lệ).
        let revision = match status {
            TextureStatus::Failed(_) => self.table.bump_revision(texture.0),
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
            status: entry.status,
        })
    }

    /// Trạng thái của `texture`.
    pub(crate) fn status(&self, texture: TextureHandle) -> Result<TextureStatus, Error> {
        self.table.get(texture.0).map(|entry| entry.status)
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
mod tests;
