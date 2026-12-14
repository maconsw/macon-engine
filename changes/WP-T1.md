# WP-T1: bảng tài nguyên, sổ byte (tầng 1 và 3), phần CPU của Texture API

ENGINE-FX-PLAN hàng WP-T1. Nguồn: ADR 0013 (QĐ-1, QĐ-3, QĐ-5 với bảng trạng thái/`content_revision`,
QĐ-8, QĐ-9) và ADR 0015 (QĐ-2, QĐ-3, QĐ-4, QĐ-5, QĐ-13; chỗ gắn QĐ-14). Mọi kiểu mới là
`pub(crate)`: **0 thay đổi `pub`** (diff không có dòng `pub` nào thêm hay bớt). Không đụng
`gpu/draw.rs`, `gpu/pipeline.rs`, shader, `display_list.rs`. Không đổi `Cargo.toml`, `Cargo.lock`,
`.github`.

**Phạm vi (r2, PM quyết theo ADR 0015 mục 1.6 đã được chủ dự án duyệt):** WP-T1 gồm tầng 1 và tầng 3
của QĐ-4. **Tầng 2 (`DeviceLedger`) đã gỡ khỏi WP-T1**, cả mã lẫn test, không để lại mã tắt mặc
định: tầng 2 thuộc G2.5 sau khi M-4 của ADR 0014 được duyệt. `pending_release` với xác nhận của chủ
**được giữ**: nó là điều kiện đúng đắn của bất biến "`used` không nhỏ hơn byte của đối tượng GPU chủ
còn giữ" (mục 3.2, R2-1). M-3 chỉ nói về cận thời điểm VRAM thật được trả, không phải về việc này.

**Thu hẹp phạm vi (r7, quyết định của chủ dự án 2026-12-14: "bỏ update/prepare/apply khỏi WP-T1, đưa
sang WP-T2").** Lý do PM đã ghi cho chủ dự án: bảy vòng Codex; vòng 4–7 lần lượt tìm thêm các khía
cạnh của **cùng một** hợp đồng chưa quan sát được (trạng thái lệch khi phần GPU lỗi hoặc panic trên
đường cập nhật texture), trong khi đường đó chưa có người gọi thật (`make`, `prepare`, `apply` thật
thuộc WP-T2). r7 xoá đường đó khỏi mã, test, mô hình và danh sách đột biến; không để lại mã tắt, mã
giữ chỗ hay TODO.

**KHÔNG thuộc WP-T1 (chuyển sang WP-T2 theo chủ dự án 2026-12-14):**

- cập nhật vùng texture: `Textures::update` và hai giai đoạn `prepare`/`apply` (D32), kiểm vùng
  cập nhật (`update_region`, `PixelRegion` nội bộ), CPU tạm của cập nhật (D11), từ chối cập nhật
  texture `Failed` (D8);
- bộ đếm cập nhật chờ (`updates`), lỗi cập nhật đầu tiên (`update_failure`), giới hạn của bộ đếm
  (D31) và việc gộp kết quả cập nhật vào trạng thái (phần cập nhật của D16);
- `resolve(Update)`: `TextureOp` bỏ cùng nó; `resolve(texture, result)` chỉ nhận kết quả của lần tạo;
- revision tăng theo cập nhật (bảng ADR 0013 QĐ-5, hàng "cập nhật được nhận ⇒ +1") và damage do cập
  nhật nội dung (ADR 0015 QĐ-13);
- hợp đồng của `make` (trả `Err` hoặc panic thì không để lại đối tượng GPU nào; đối tượng tạo rồi bỏ
  trong `make` chưa được submit): cài và kiểm bằng `make` thật ở WP-T2. `create` của WP-T1 giữ nó là
  giả định có tài liệu.

**Giữ nguyên (đã qua review):** `ResourceTable<T>` có thế hệ; `ResourceLedger` ba tầng
(`held_cache_bytes`, `trim_cache`, L2a–L2e, `set_budget`, `try_reserve`); vòng đời giải phóng Live →
Releasing → AwaitingGpu → Freed; `create`/`destroy`/`resolve` của lần tạo (danh tính sổ gắn kho, dành
ô trước, `Pending`/`Committed`/`Failed`); bộ lọc đuổi chỉ được hỏi khi có thể phải đuổi; mô hình sở
hữu độc lập và L2 tự động. Tiêu chí nghiệm thu chuyển cho WP-T2: mục 8.

## 1. Nội dung

| Tệp | Nội dung |
|---|---|
| `resource/mod.rs` | Đổi tên từ `resource.rs` (quy ước `foo/mod.rs` của repo; công cụ CODEMAP chỉ quét kiểu này). Nội dung cũ giữ nguyên, thêm `mod table`, `mod ledger` |
| `resource/table.rs` | `ResourceTable<T>` (từ `ImageTable`, **bỏ** `max_bytes`), `RawHandle`, `next_renderer_id`, `Removed<T>`, `SATURATED_REVISION`, `SlotReservation<T>` (dành ô trước, D22; mang id của bảng, D27), `ReservedSlot` (trả ô khi bị thả, kể cả unwind, D28); `content_revision` là bộ đếm 64 bit chung của bảng, bão hoà khi cạn (D20) |
| `resource/ledger.rs` | `ResourceLedger` (tầng 1 và 3), `ResourceGrant` RAII (đối tượng chưa tồn tại) và `HeldGrant` (đối tượng đã tồn tại, không hoàn trả; D25), `ReserveRequest`, `Refusal`, `ResourceKind`, `Retention`, `EngineCache`, `Evictable`/`NoPins`, `Eviction`, `ReleaseTicket`, `Rejected<T>`, `LedgerSnapshot`, `TrimOutcome` (r5, D30), `LedgerId` (r6, D33); vòng đời giải phóng Live → Releasing → AwaitingGpu → Freed (D19) |
| `graphics/texture/ownership_model.rs` (r4, chỉ test) | Mô hình sở hữu ngẫu nhiên độc lập với mã (mục 4.2) |
| `graphics/texture.rs` | `TextureHandle`, `TextureStatus`, `TextureFailure`, `TextureInfo`; `texture_bytes`; nhân alpha CPU; kho `Textures<G>` với trạng thái của lần tạo theo bảng ADR 0013 QĐ-5 (r6: gắn với một sổ, D33; r7: bỏ `update`, `PixelRegion`, `update_region`, `TextureOp`, chuyển WP-T2); `Destroyed<G>` với `release` (thả phần GPU rồi nộp phiếu) |
| `graphics/image.rs` | Bỏ `ImageTable` và test của nó (đã chuyển sang `resource/table/tests.rs`). `ImageHandle` giữ chữ ký công khai, bên trong bọc `RawHandle`. Sửa tài liệu `DecodeLimits::max_dimension` (hàm `create_image` không tồn tại; nêu giới hạn 8192 của device) |

Các module mới chưa có người gọi ngoài test cho tới WP-T2 (kho texture trong `Gpu`) và WP-RT1
(`TargetPool`). Khai báo module mang `#[cfg_attr(not(test), allow(dead_code))]`, cùng tiền lệ với
`ImageTable` cũ. Trong `cfg(test)`, lint `dead_code` vẫn bật, nên mọi mục đều phải có test dùng
tới.

## 2. Quyết định ngoài chữ của ADR (hoặc ADR để ngỏ)

| # | Quyết định | Lý do |
|---|---|---|
| D1 | `Retention` có thêm `Explicit` bên cạnh `Frame` và `Retained(EngineCache)` | ADR 0015 4.1 chỉ có `Frame \| Retained`. Bảng QĐ-3 lại nói `AppTexture` "giữ lại nhưng không phải cache: chỉ trần cứng, không vào `MemoryLedger`", và `Atlas` cũng cố định. Hai biến thể của ADR không diễn tả được nhóm này. `Explicit` không bao giờ bị đuổi và không chạm tầng 3 |
| D2 | Thang từ chối đuổi **vừa đủ** phần thiếu, sau khi trừ byte chờ sẽ về mà không cần đuổi thêm. Thang chỉ đuổi mục GPU đã xong, và không đuổi gì nếu mọi ứng viên cộng lại vẫn không đủ. Bước 4 (bảo trì) luôn chạy khi thiếu chỗ | Byte bị đuổi đi vào `pending_release` và vẫn nằm trong `used`, nên phép "thử lại sau mỗi bước" của bước 1–3 không bao giờ thành công trước bước 4 (phát hiện F3). Đuổi mục GPU chưa xong không trả được byte nào, chỉ làm mất cache. Thứ tự bước 1→2→3 và LRU trong mỗi bước giữ nguyên |
| D3 | Tầng 3 `Denied` mà các ứng viên của cache cộng lại vẫn nhỏ hơn `shortfall` thì không đuổi và không hỏi lại | Hỏi lại khi `MemoryLedger` không đổi chỉ tăng `reserve_denied` lần thứ hai |
| D4 (r2) | **Không có tầng 2.** `DeviceLedger`, `ResourceLedger::with_device`, `Refusal::DeviceBudget` và test của chúng đã bị xoá | Phạm vi WP-T1 theo ADR 0015 mục 1.6 là tầng 1 và 3. Tầng 2 cần M-4 (chưa duyệt) và thuộc G2.5. (r0–r1 đã cài tầng 2, tắt mặc định; Codex wp-t1-r1 #5 và wp-t1-r2 #3) |
| D5 (r2, **sửa r3**, r4) | r4: `commit` chuyển sang `HeldGrant::commit() -> ResourceId` (D25). r3: `ResourceGrant::commit() -> ResourceId`, **không thể lỗi** (D22). r2: `-> Result<ResourceId, Error>`, lỗi khi bảng của sổ hết ô và khi đó hoàn trả grant | Cần id để giải phóng sau này. Commit sau mất device **thành công**: đối tượng có thật và chủ giữ nó, nên byte phải được tính (D21). r1 trả `Error::Device` và hoàn trả; r2 còn hoàn trả khi bảng đầy (Codex wp-t1-r3 #1). Cả hai làm mất byte của một đối tượng còn sống |
| D6 (r2) | `begin_release(id, last_submit) -> Result<ReleaseTicket, Error>` theo `ResourceId`, không theo `(kind, bytes)` như ADR 0015 4.1 | Thả hai lần thành `InvalidHandle`; L2c đối chiếu được tới từng mục; phiếu ràng buộc khoản chờ với chủ (D19) |
| D7 | `ResourceTable::remove` trả `Removed { value, revision }` | QĐ-13 coi huỷ là một lần đổi nội dung (+1), nên revision của lần huỷ phải tới được bên ghi damage |
| D8 (**r7: chuyển WP-T2**, không còn mã) | `update` trên texture `Failed` ⇒ `Error::InvalidHandle` và không đổi gì | ADR 0013 chỉ nói "`Failed` sau cập nhật nghĩa là nội dung không còn bảo đảm: ứng dụng nên huỷ". Coi `Failed` là trạng thái cuối, tránh phải định nghĩa `Failed → Pending` |
| D9 (r2, sửa r3, r4) | Huỷ texture đang `Pending` (chưa có kết quả tạo) gọi `ResourceGrant::release(last_submit) -> ReleaseTicket` (r4: `HeldGrant::begin_release`, D25), **không thể lỗi** (r3): byte `reserved → pending_release` ở Releasing qua cùng hàm dựng Releasing với huỷ và đuổi (`State::enter_releasing`); ô đã dành làm id của khoản chờ rồi được thu hồi ngay (`ResourceTable::retire_reserved`) | Nếu chỉ thả grant, byte biến khỏi `used` ngay trong khi GPU có thể đã cấp bộ nhớ (F6). r1 làm `commit` rồi `begin_release` ở hai lời gọi; r2 gộp vào một hàm nhưng còn đi qua `commit` có thể lỗi (Codex wp-t1-r3 #1) |
| D10 | CPU tạm thiếu chỗ ⇒ từ chối trước thang, không đuổi gì | Đuổi tài nguyên GPU không trả được byte CPU (F7) |
| D11 (**r7: chuyển WP-T2**, không còn mã) | CPU tạm của `update` là một grant 0 byte GPU (`Retention::Frame`), thả ngay khi ghi xong | ADR 0013 QĐ-3: bộ đệm tạm tính vào ngân sách CPU trong lúc tải. Cập nhật không đổi byte GPU |
| D12 | Mã hoá sRGB bằng bảng 65 536 mục (64 KiB, `Box<[u8; 65536]>`, dựng một lần mỗi tiến trình), đánh chỉ số bằng tuyến tính 16 bit | ADR để WP-T chọn "bằng số đo và test khứ hồi". Khứ hồi 8 bit bằng tuyệt đối ở mọi mã, sai số so `f64` tối đa 1/255 (mục 5). Không đo phương án dùng `powf` cho mỗi texel; bảng tránh 3 lần `powf` mỗi texel |
| D13 (r0–r4, **thay bằng D30 ở r5**) | ~~`trim_cache` chỉ đếm mục **sống** của cache~~. Từ r5, `trim_cache` so `held` của cache theo L2c (mục sống + tầng 3 của grant mở) với hạn mức (D30); mã và D30 là nguồn đúng (Codex wp-t1-r6 #5) | Lý do cũ (không còn áp dụng): grant đang mở không đuổi được; `CacheLink` không có hàm đọc `held`. D30 giữ ý "grant mở không đuổi được" và tính phần của nó vào nợ |
| D14 | Bộ lọc đuổi là trait `Evictable` (có impl cho closure `Fn(ResourceId) -> bool` và `NoPins`); **mọi** hàm đuổi (`try_reserve`, `trim_cache`) nhận `&dyn Evictable` | QĐ-14: "cách bảo đảm là cấu trúc". WP-RT1 cài `Evictable` cho `FramePins` mà không đổi chữ ký |
| D15 (r1, sửa r2) | Byte của một đối tượng đã tạo chỉ rời `used` khi chủ **xác nhận** đã thả đối tượng GPU **và** GPU đã xong submit cuối của nó, ở **mọi** đường giải phóng: huỷ, đuổi, huỷ texture còn `Pending`, mất device (D19). Hệ quả cho thang: lời gọi `try_reserve` đã phải đuổi để có chỗ luôn bị từ chối; chủ thả, nộp phiếu rồi thử lại. Lời thử lại trước khi nộp phiếu bị từ chối mà **không** đuổi thêm (byte chờ chủ được tính là sẽ về khi tính phần thiếu) | Codex wp-t1-r1 #1 (đường đuổi), wp-t1-r2 #1 (đường huỷ làm đúng lỗi đó). ADR 0015 QĐ-5 đã viết điều kiện "GPU xong + engine thả mọi tham chiếu" cho `PendingRelease → Released`; r2 làm nó thành quy tắc kiểu. **Lệch chữ ADR 0015 QĐ-4 L2d:** ADR mô tả đuổi rồi bảo trì trả byte ngay trong cùng lời gọi; cách đó làm trần byte không phản ánh bộ nhớ đang bị giữ. r3: ADR đã sửa theo cài đặt (sửa 6, mục 3.5) |
| D16 (r1, sửa r4, **thu hẹp r7**) | r7: chỉ còn kết quả của lần tạo: `Textures::resolve(texture, result)`, `TextureOp` bỏ; trạng thái suy bằng một hàm `TextureEntry::status` từ `creation` và `creation_failure`; phần cập nhật chuyển WP-T2. Trước r7: `Textures::resolve(texture, op, result)` nhận `TextureOp::{Create, Update}`. Kết quả tạo và kết quả cập nhật theo dõi riêng (r4: `Creation::{Pending(HeldGrant), Committed(id)}` cộng `creation_failure`; r1–r3: `Creation::{Pending(grant), Committed(id), Failed}`; và số cập nhật chờ + lỗi cập nhật đầu tiên); trạng thái công khai chỉ suy ra bằng một hàm `settled_status` theo bảng QĐ-5. Có kết quả tạo ⇒ commit ngay, kể cả khi cập nhật sau đó lỗi; r4: commit với **mọi** kết quả tạo (D25) | Codex wp-t1-r1 #2. Kết quả có thể tới theo bất kỳ thứ tự nào, nên phía GPU (WP-T2) phải nói kết quả thuộc thao tác nào; nó biết điều đó từ error scope của chính thao tác |
| D17 (r1) | `ResourceTable::reserve_revision()` kiểm (không cấp) còn revision phân biệt; `Textures::create` gọi nó trước `make` (r1–r6 cả `update`; r7: `update` chuyển WP-T2) | Codex wp-t1-r1 #3: lỗi CPU không được tới sau khi GPU đã ghi |
| D18 (r1, **thay bằng D21 ở r2**) | r1: `ResourceId` mang thế hệ device; `begin_release`/`confirm_released` với id thế hệ cũ trả `Ok` và không đổi gì | Đã bỏ: sổ xoá byte của đối tượng chủ còn giữ lúc mất device, trái bất biến của D15. Hành vi "huỷ sau mất device là `Ok`" vẫn giữ (D21) |
| D19 (r2) | **Một vòng đời giải phóng** (bảng ngay dưới). Một hàm duy nhất dựng Releasing (r3: `State::enter_releasing`, dùng bởi huỷ và đuổi qua `release_entry`, và bởi `ResourceGrant::release`; r2: `release_entry`); một hàm duy nhất đưa byte của đối tượng đã tạo ra khỏi `used` (`State::maintain`, chỉ duyệt AwaitingGpu). Releasing và AwaitingGpu là hai kiểu riêng trong hai danh sách riêng; không còn `awaiting_owner: Option`. Giá trị AwaitingGpu chỉ được dựng trong `confirm_released`, hàm tiêu thụ `ReleaseTicket` (không `Clone`, không `Copy`, `#[must_use]`). `Destroyed<G>` giữ phần GPU và phiếu ở trường riêng tư; cách duy nhất để byte rời sổ là `Destroyed::release`, hàm thả phần GPU **trước** rồi mới nộp phiếu | Codex wp-t1-r2 #1: lỗi lặp lần hai (vòng 1 ở đường đuổi, vòng 2 ở đường huỷ). Vá thêm một đường thì đường kế tiếp vẫn có thể sai; quy tắc theo kiểu làm sai không biên dịch được, hoặc (với phiếu bị bỏ) chỉ sai về phía đếm thừa |
| D20 (r2) | **Cạn revision là bão hoà** (ADR-note ở 2.2) | Codex wp-t1-r2 #2 |
| D21 (r2) | **Mất device** (`ResourceLedger::device_lost`, thay `wipe_device_lost`) không giải phóng gì mà chủ còn giữ. Nó tăng thế hệ device: mọi mục và submit của thế hệ cũ không còn chờ GPU (không chờ callback, ADR 0014 9.5 (e)), rồi bảo trì trả các khoản AwaitingGpu. Mục sống vẫn sống (byte vẫn tính, hạn mức mềm vẫn giữ) tới khi chủ huỷ và nộp phiếu; khoản Releasing vẫn chờ phiếu. Grant mở lúc mất device commit bình thường. Huỷ sau mất device là `Ok` như trước | **Lệch chữ ADR 0015 QĐ-5** ("mục chờ trả bị xoá sổ ở lần bảo trì kế tiếp"; sơ đồ `Live ── mất device ──▶ Dead`). Xoá sổ trong khi chủ còn giữ đối tượng làm `used` nhỏ hơn byte đang bị giữ, trái bất biến của D15. Hệ quả: sau mất device, ngân sách chỉ trống lại khi chủ (kho texture, pool, cache lớp) thả đối tượng của device cũ. ADR 0013 đã yêu cầu ứng dụng huỷ texture `Failed`; pool và cache lớp phải thả hết khi dựng lại device (WP-T2, WP-RT1). r3: ADR đã sửa theo cài đặt (sửa 6, mục 3.5) |
| D22 (r3) | **Dành trước mọi thứ không đảo ngược.** `try_reserve` dành **cùng lúc** byte (tầng 1, tầng 3, CPU tạm) và ô của mục trong bảng của sổ (`ResourceTable::reserve_slot`, kiểu `SlotReservation<T>` không `Clone`/`Copy`, mang kiểu phần tử của bảng). `Textures::create` dành ô của bảng texture trước khi xin grant. Sau khi đối tượng GPU tồn tại, mọi bước là hàm không thể lỗi: `ResourceTable::insert_reserved`, `ResourceGrant::commit -> ResourceId`, `ResourceGrant::release -> ReleaseTicket`. Bảng đầy là `Refusal::TableFull`, kiểm trước mọi việc đuổi. Thất bại trước khi đối tượng tồn tại trả ô bằng `cancel_reservation` (ô mới ở cuối bị bỏ hẳn: số ô không tăng). Không còn đường hoàn trả byte nào sau khi đối tượng đã tồn tại; chủ muốn bỏ đối tượng đi qua vòng đời D19 | Codex wp-t1-r3 #1, lớp lỗi lặp lần ba (r1 đường đuổi, r2 đường huỷ, r3 commit). Gốc chung: một bước có thể thất bại **sau** khi đối tượng GPU đã tồn tại. Quy định thiết kế của PM (A). Bảng điểm có thể thất bại ở mục 3.4 |
| D23 (r3) | **Tiến độ GPU theo `(thế hệ device, submit)`.** `note_completed(epoch, submit)` và `complete_up_to(epoch, submit)` nhận thế hệ device của submit; báo của thế hệ khác thế hệ hiện tại bị bỏ. `device_lost` tăng thế hệ và đặt tiến độ của thế hệ mới về 0. Thêm `ResourceLedger::epoch()` và `LedgerSnapshot::epoch` | Codex wp-t1-r3 #2: r2 giữ `completed` qua mất device và không nhận thế hệ trong callback, nên chỉ số submit đánh lại trên device mới, hoặc callback muộn của device cũ, làm submit mới bị coi là xong. Chỉ số submit chỉ "tăng dần trong một device" (ADR 0015 QĐ-5, sửa 6) |
| D25 (r4) | **Quy tắc kiểu: byte rời sổ ở đâu.** Grant tách thành hai token. `ResourceGrant` = "đối tượng GPU chưa từng tồn tại": thả hoặc `abort_before_object()` là hoàn trả L2b (đường duy nhất byte rời sổ không qua xác nhận của chủ). `ResourceGrant::object_created(self) -> HeldGrant` gọi **ngay** khi đối tượng tồn tại (`Textures::create`: dòng ngay sau `make` trả về). `HeldGrant` không có `Drop`, không có hoàn trả: chỉ `commit(self) -> ResourceId` hoặc `begin_release(self, last_submit) -> ReleaseTicket`, cả hai không thể lỗi; bỏ nó thì byte và ô nằm lại (đếm thừa). Kết quả GPU của lần tạo (thành công, OOM, validation, mất device) đều `commit`: texture luôn giữ đối tượng GPU (`TextureEntry::gpu`), mất device không chứng minh GPU chưa cấp bộ nhớ. Lỗi tạo chỉ ghi `creation_failure` để suy `Failed`. `Destroyed::ticket` không còn là `Option` | Codex wp-t1-r4 #1, lớp lỗi lặp lần bốn: r3 vẫn hoàn trả ở nhánh `Err(failure)` của `resolve(Create)`, kể cả `DeviceLost`, trong khi `entry.gpu` còn trong bảng. Quy định (B) của PM. **Đổi hành vi so với r1–r3 và chữ cũ của ADR 0015 QĐ-4** ("bị thả mà chưa commit (tạo thất bại: OOM hoặc validation …, lỗi device …): hoàn trả"): texture tạo lỗi nay giữ byte tới khi ứng dụng huỷ và chủ thả (ADR 0013 vốn yêu cầu huỷ texture `Failed`). ADR 0015 đã đồng bộ (sửa 7, mục 3.7). Hệ quả phụ: thả cả kho texture không còn hoàn trả byte của texture `Pending` (r3 có lỗ này vì `ResourceGrant` có `Drop`) |
| D26 (r4) | **Không gọi mã của người gọi khi giữ khoá.** `try_reserve` và `trim_cache` chạy ba bước: (1) dưới khoá, chụp id các mục có thể bị đuổi (`State::evictable_ids`, `State::cache_ids`; rỗng khi chắc chắn không cần đuổi hoặc chắc chắn bị từ chối trước đuổi: khi đó bộ lọc không được gọi); (2) thả khoá, hỏi bộ lọc từng id (`Allowed::ask`); (3) khoá lại, tính lại toàn bộ từ trạng thái hiện tại, chỉ mang qua tập id được phép. Kiểm lại bằng thế hệ: id có thế hệ, mục đổi trong bước (2) mang id khác nên không bị đuổi bằng câu trả lời cũ; mục mới commit trong bước (2) không ở trong tập nên không bị đuổi ở lời gọi đó. Theo kiểu: hàm của `State` chỉ nhận `Allowed` (dữ liệu thuần), không nhận `&dyn Evictable`. Thêm `ResourceTable::is_full` cho bước (1) | Codex wp-t1-r4 #2: `try_reserve` giữ mutex của sổ khi gọi `pins.can_evict`; closure thả một `ResourceGrant` mở (`Drop` khoá cùng mutex) ⇒ tự deadlock; `cache_candidates` (tầng 3, `trim_cache`) cũng vậy. Đã tái hiện: 3 test treo quá 20 s trên mã r3 |
| D27 (r4) | **`SlotReservation` mang id của bảng.** Mỗi `ResourceTable` có id riêng trong tiến trình (`next_table_id`, khác `context`: hai bảng của cùng bộ vẽ có cùng `context`). `insert_reserved`, `cancel_reservation`, `retire_reserved` kiểm id **trước** khi đổi gì; sai ⇒ panic có tài liệu (`# Panics`), bảng nhận không đổi | Codex wp-t1-r4 #3: chỗ dành của bảng A đưa cho bảng B cùng kiểu ghi đè mục sống của B (tái hiện: cả ba hàm làm hỏng B trên mã r3). Panic thay cho `Result`: đây là lỗi lập trình, và giữ chữ ký "không thể lỗi" của D22 |
| D28 (r4) | **`ReservedSlot`: trả ô khi unwind.** `ResourceTable::reserve_guarded() -> ReservedSlot<'_, T>`; `ReservedSlot::insert(value) -> RawHandle` (không thể lỗi); bị thả mà chưa điền thì `cancel_reservation`. `Textures::create` dùng nó, nên nhánh lỗi không còn trả ô bằng tay | Codex wp-t1-r4 #4: `make` panic và bên gọi bắt unwind thì ô texture bị mất (tái hiện trên mã r3: số ô tăng, ô nằm lại) |
| D29 (r4) | **Thế hệ device của mục là thế hệ lúc đối tượng được tạo.** `object_created` ghi thế hệ hiện tại vào grant (trước đó: thế hệ lúc cấp) | Mô hình sở hữu r4 (mục 4.2) dựng trường hợp device mất giữa lúc cấp và lúc tạo: đối tượng thuộc device mới, được dùng trong submit của device mới, nhưng sổ coi mục thuộc device đã mất nên trả byte ngay khi chủ nộp phiếu, trước khi GPU mới xong. Không phải phát hiện của Codex; tìm ra khi viết mô hình. Test `an_object_created_after_device_loss_waits_for_the_new_device`, đột biến N8 |
| D30 (r5) | **`held` của một cache: một định nghĩa (L2c).** `State::held_cache_bytes(cache)` = Σ tầng 3 của mục sống của cache + Σ tầng 3 của grant mở của cache. Tầng 3 của grant mở theo dõi theo cache trong `State::open_soft` (thêm ở `reserve`, gỡ ở `refund` và `settle`; không giữ phần tử 0 byte để không giữ liên kết cache sống thay chủ). `trim_cache` so hàm này với hạn mức sau **mỗi** lần đuổi và trả `TrimOutcome { evicted, pinned_over_quota }`; `ResourceLedger::held_cache` (số liệu, test) đọc cùng hàm. Tầng 3 của `try_reserve` vẫn so ở `MemoryLedger::try_reserve` (nó còn kiểm trần của loại); `held` ở đó bằng `held_cache_bytes` theo L2c, kiểm sau mọi bước của hai mô hình. Phần vượt nằm ở **grant mở** (không đuổi được: đối tượng chưa commit) được tính vào nợ cùng với mục bị lọc | Codex wp-t1-r5 #1. ADR 0015 QĐ-14 chỉ nói nợ do mục bị pin; grant mở là trường hợp ADR không nêu, xử lý như pin (không đuổi, ghi nợ, trả ở lần cắt sau khi grant commit). Đếm nợ vào `FrameStats` là việc của WP-RT1. **Chủ dự án duyệt 2026-12-14 (issue #109)**: ghi nợ phần vượt ở grant mở, không hoàn byte khi chủ còn giữ tài nguyên GPU, grant mở tính vào `held_cache_bytes()`; đếm và hẹn trả nợ thuộc WP-RT1. Đã ghi vào chữ của ADR 0015 QĐ-14 (sửa 11, mục 3.14) |
| D31 (r5; **r7: chuyển WP-T2**, không còn mã) | **Bộ đếm cập nhật chờ đầy ⇒ từ chối trước `make`.** `Textures::update` trả `Error::Budget` khi `updates == u32::MAX`, kiểm sau vùng và trước `reserve_revision`, CPU tạm và `make`; một kết quả cập nhật trả lại chỗ | Codex wp-t1-r5 #3. Cùng chính sách với revision cạn (D20): từ chối đồng bộ ở bước CPU, không quấn, không panic. Không bão hoà bộ đếm như revision: bão hoà sẽ làm `resolve` sau đó về `Ready` sớm khi còn cập nhật chưa có kết quả |
| D32 (r6; **r7: chuyển WP-T2**, không còn mã; tiêu chí ở mục 8) | **`update` hai giai đoạn, tách theo kiểu.** `Textures::update<P>(…, prepare: FnOnce(PixelRegion, &[u8]) -> Result<P, Error>, apply: FnOnce(&mut G, PixelRegion, &[u8], P))`. `prepare` chứa mọi việc có thể lỗi của phía GPU và **không nhận phần GPU** (kho giữ nó, `&mut self` không cho ai khác mượn). `apply` ghi phần GPU và có kiểu trả về `()`. Revision tăng **trước** khi `apply` chạy; số cập nhật chờ và trạng thái đổi sau `apply`. `apply` panic giữa chừng: revision đã tăng (damage thừa, không bao giờ thiếu), trạng thái không đổi, không có cập nhật nào chờ kết quả GPU (một kết quả muộn của nó bị `resolve` bỏ vì `updates == 0`) | Codex wp-t1-r6 #1 (chặn): r5 đưa `&mut G` cho `make` rồi dùng `?`; closure ghi G rồi trả `Err` thì nội dung đổi mà revision và trạng thái không đổi (tái hiện: `r6_repro_update_make_that_writes_then_fails`, mục 3.10). Chọn phương án (a) của PM, không chọn (b) (lỗi mang cờ "G đã đổi" và `update` tự tăng revision ở mọi nhánh `Err`): với (a), viết sai không biên dịch được (đột biến U2: COMPILE_ERROR), còn (b) chỉ đúng nếu mọi `make` báo cờ đúng. **Hợp đồng cài được ở WP-T2:** `prepare` kiểm device còn sống (`Health`), tính bố cục bản chép (`bytes_per_row = 4 × width`, vùng → `origin`/`extent`) và trả nó; `apply` gọi `Queue::write_texture` (trả `()`, không có lỗi đồng bộ) trong error scope của thao tác, kết quả scope ⇒ `resolve(handle, TextureOp::Update, …)`. Giới hạn kiểu không ép được: nếu `G` chứa tay cầm `Clone` (vd. `wgpu::Texture`) và `prepare` bắt một bản sao giữ ngoài kho để ghi, kiểu không chặn; WP-T2 không giữ bản sao tay cầm texture ngoài kho (mục 6) |
| D33 (r6) | **Một kho, một sổ.** Thêm `LedgerId` (bằng id sổ, cũng là ngữ cảnh bảng mục, D24) và `ResourceLedger::id()`. `Textures::new(renderer, max_dimension, &ResourceLedger)` ghi danh tính sổ; `create`, `destroy` (r6 cả `update`) gọi `check_ledger` ở **dòng đầu**, trước tay cầm, bảng, revision, closure, bộ lọc đuổi và cả hai sổ: sai ⇒ `InvalidHandle`, không gì đổi, ở mọi trạng thái. `resolve` không nhận sổ: `HeldGrant` của texture còn chờ mang chính sổ đã cấp nó, và sổ đó là sổ của kho vì `create` đã kiểm, nên sổ sai bất khả thi theo kiểu | Codex wp-t1-r6 #2, #3: r5 `destroy` với texture `Pending` bỏ qua `ledger` và giải phóng ở sổ gốc trong khi texture đã xác nhận bị từ chối; `update` lấy CPU tạm từ sổ bất kỳ, ảnh đục không chạm sổ nào (tái hiện: hai test `r6_repro_…`, mục 3.10). Gắn ở mức kho, không ở từng texture: mọi texture của kho được cấp từ sổ của kho (`create` kiểm), nên danh tính từng texture luôn trùng danh tính kho; lưu ở từng mục chỉ lặp lại. Trả `Err` (không panic như D27): API đã trả `InvalidHandle` cho sổ sai ở `Destroyed::release` và `begin_release`. Hệ quả: các test cũ dùng một kho với nhiều sổ (`gpu_budget_…`, `cpu_scratch_…`) đổi sang một kho mỗi sổ; đột biến M37 (thứ tự r2 của `destroy`) thành tương đương (mục 4.3) |
| D34 (r6) | **Chỉ hỏi bộ lọc khi có thể phải đuổi.** `State::evictable_ids`: phần thang như r5 (chỉ khi `!fits_renderer(gpu)`, cùng phép so của `reserve_bytes`); phần tầng 3 chỉ khi `gpu > 0` **và** `!EngineCache::would_grant(gpu)`. `CacheLink::would_grant` đọc `memory::State::would_grant`, dùng **cùng** hàm `shortfall_at` với `MemoryLedger::try_reserve` (tách ra từ đó, không đổi hành vi): hạn mức của cache so `held` của cache (bằng `held_cache_bytes` theo L2c, đẳng thức kiểm sau mọi bước của hai mô hình) **và** trần của loại `GpuLayer`. Không đổi gì, không đếm `reserve_denied`. Trạng thái đổi giữa bước (1) và (3) (bộ lọc tái nhập, cache khác): nếu bước (3) cần đuổi mà bước (1) không thấy, tập được phép rỗng nên không đuổi gì và yêu cầu bị từ chối (sai về phía an toàn, như mục mới commit trong bước (2), D26) | Codex wp-t1-r6 #4: r5 gọi bộ lọc với mọi yêu cầu Giữ lại có `gpu > 0`, kể cả khi đủ chỗ, trái chú thích `evictable_ids` và D26; bộ lọc là mã của người gọi, có thể có tác dụng phụ (tái hiện: `the_filter_is_called_only_when_an_eviction_may_be_needed`, mục 3.10). **Lệch một chữ của yêu cầu PM** ("dùng CÙNG hàm `held_cache_bytes()`"): chỉ so `held_cache_bytes + gpu` với hạn mức của cache thì bỏ sót trường hợp trần của loại thiếu khi một cache khác đang vượt hạn mức; khi đó bộ lọc không được hỏi và yêu cầu bị từ chối thay vì đuổi LRU của chính cache như r5 (`the_filter_is_asked_when_only_the_kind_limit_is_short`, đột biến F2). Phần hạn mức của cache vẫn là cùng đại lượng `held_cache_bytes`. Đây là thay đổi duy nhất ở `memory/` của WP-T1 |
| D24 (r3) | **Phiếu gắn với sổ, kiểm trước khi tiêu thụ.** Mỗi sổ có id riêng trong tiến trình (`next_ledger_id`), dùng làm ngữ cảnh của bảng mục, nên mọi `ResourceId` và `ReleaseTicket` mang sổ đã cấp. `confirm_released -> Result<(), Rejected<ReleaseTicket>>`: phiếu của sổ khác hoặc không còn chờ ở sổ này bị từ chối **trước** khi tiêu thụ và được trả lại cùng lỗi; sổ không đổi. `ResourceLedger::accepts(&ticket)` kiểm không tiêu thụ. `Destroyed::release -> Result<(), Rejected<Destroyed<G>>>` kiểm trước khi thả phần GPU; sai sổ thì trả lại chính giá trị. `Textures::destroy` gọi `begin_release` trước khi thu hồi ô, nên huỷ với sổ sai để texture nguyên vẹn. `ResourceLedger::new(budget)` bỏ tham số `renderer` (sổ tự lấy id) | Codex wp-t1-r3 #4: r2 tiêu thụ phiếu cả khi từ chối, khoản Releasing ở sổ đúng không còn cách xác nhận, byte bị giữ mãi |

Vòng đời giải phóng (D19), áp cho mọi đường:

| Trạng thái | Byte ở | Vào bằng | Rời bằng |
|---|---|---|---|
| `ResourceGrant` (ô đã dành, đối tượng **chưa** tồn tại) | `reserved` | `try_reserve` | `object_created` ⇒ `HeldGrant`; thả hoặc `abort_before_object` ⇒ hoàn trả L2b (D25) |
| `HeldGrant` (đối tượng đã tồn tại, chưa có kết quả GPU) | `reserved` | `ResourceGrant::object_created` | `commit` ⇒ Live (mọi kết quả GPU của lần tạo); `begin_release` ⇒ Releasing. Không thể lỗi, không hoàn trả (D22, D25) |
| Live | `held` | `HeldGrant::commit` | `State::release_entry` (huỷ: `begin_release`; đuổi) ⇒ Releasing, trả `ReleaseTicket` cho chủ |
| Releasing (chờ chủ xác nhận đã thả đối tượng GPU) | `pending_release` (`LedgerSnapshot::releasing`) | chỉ `State::enter_releasing` | `confirm_released(ticket)` ⇒ AwaitingGpu (phiếu sai sổ: trả lại, D24). Mất device **không** đưa ra khỏi trạng thái này |
| AwaitingGpu (chỉ số submit cuối, thế hệ device) | `pending_release` | chỉ `confirm_released` | `maintain` khi device của mục đã báo xong submit đó (D23), hoặc device của mục đã mất ⇒ Freed |
| Freed | không còn | `maintain` | — |

Thả `ResourceGrant` không thuộc vòng đời này: đó là hoàn trả L2b, chỉ có nghĩa khi đối tượng **chưa
từng** tồn tại (lỗi trước hoặc trong `make`, panic khi unwind). r1–r3 còn hoàn trả khi GPU báo tạo
thất bại; r4 bỏ đường đó (D25): đối tượng đã tồn tại thì grant đã là `HeldGrant`.

### 2.1 Chữ ký khác ADR 0015 mục 4.1

| ADR 0015 4.1 | Cài đặt | Vì sao |
|---|---|---|
| `try_reserve(kind, retention, gpu, cpu_scratch, memory)` | `try_reserve(ReserveRequest, &dyn Evictable)` | Yêu cầu là một giá trị (`ReserveRequest::new(..).with_cpu_scratch(..)`); `MemoryLedger` đi theo `EngineCache` trong `Retention::Retained`; bộ lọc đuổi là tham số bắt buộc (D14) |
| `begin_release(kind, bytes, last_submit)` | `begin_release(ResourceId, last_submit) -> Result<ReleaseTicket, Error>` | D6, D19 |
| — | `confirm_released(ReleaseTicket) -> Result<(), Rejected<ReleaseTicket>>`, `accepts(&ReleaseTicket) -> bool`, `take_evictions() -> Vec<Eviction>` (mỗi `Eviction` mang phiếu) | Chủ xác nhận đã thả đối tượng (D15, D19); phiếu sai sổ được trả lại (D24) |
| `ResourceGrant::commit(self)` | `ResourceGrant::object_created(self) -> HeldGrant`, `ResourceGrant::abort_before_object(self)`; `HeldGrant::commit(self) -> ResourceId`, `HeldGrant::begin_release(self, last_submit) -> ReleaseTicket` (không thể lỗi); `release_scratch` ở cả hai | D5, D9, D22, D25 |
| `complete_up_to(submit)` | `complete_up_to(epoch, submit) -> u64` (byte đã trả); thêm `note_completed(epoch, submit)`, `maintain`, `epoch()` | Tách ghi nhận hoàn tất khỏi bảo trì; số byte trả cho test L2e; tiến độ theo thế hệ device (D23) |
| `wipe_device_lost()` | `device_lost() -> u64` | Không xoá sổ đối tượng chủ còn giữ (D21) |
| `enum Refusal { RendererBudget, DeviceBudget, SoftQuota }` | `enum Refusal { RendererBudget, SoftQuota, TableFull }` | Không có tầng 2 (D4); bảng của sổ đầy khi dành ô (D22) |
| `ResourceGrant { phần tầng 1, chỗ DeviceLedger, byte MemoryLedger }` | `ResourceGrant { tầng 1, CPU tạm, tầng 3, thế hệ device, ô đã dành }` | Không có tầng 2 (D4); ô dành trước (D22) |
| `ResourceTable::insert -> Result<RawHandle, Error>` | giữ, cộng `reserve_slot -> Result<SlotReservation<T>, Error>`, `reserve_guarded -> Result<ReservedSlot<'_, T>, Error>`, `insert_reserved(slot, value) -> RawHandle`, `cancel_reservation(slot)`, `retire_reserved(slot) -> RawHandle` (ba hàm này panic nếu chỗ dành của bảng khác), `is_full`; bỏ `can_insert` | D22, D26, D27, D28 |
| — | `ResourceId::placeholder()` (id không thuộc sổ nào) | Chỗ giữ tạm khi `resolve` lấy `HeldGrant` ra khỏi mục để commit |
| — | `ResourceLedger::new(budget)` (không nhận `renderer`) | Id của sổ là ngữ cảnh bảng mục (D24) |
| — | `ResourceLedger::id() -> LedgerId`; `trim_cache(..) -> TrimOutcome` (ADR ghi `-> u64` tới sửa 8; sửa 9 đồng bộ), `held_cache(&EngineCache) -> u64` | D30, D33 |
| — (ADR 0013 4.1 mô tả API công khai, WP-T3) | `Textures::new(renderer, max_dimension, &ResourceLedger)`; `Textures::resolve(texture, result)` (r7; r6 còn `Textures::update<P>(…, prepare, apply)` và `TextureOp`, chuyển WP-T2) | D16, D33 |
| `ResourceTable::remove -> T` | `remove -> Result<Removed<T>, Error>` | D7 |

### 2.2 ADR-note: chính sách cạn revision (D20)

Bộ đếm `content_revision` của một bảng là `u64`, tăng 1 mỗi lần đổi, không quay vòng. Thực tế không
bao giờ cạn, nhưng mã phải có hành vi xác định khi cạn.

- Revision đạt `SATURATED_REVISION` (`u64::MAX`) là trạng thái **Exhausted (bão hoà)**. Mọi lần đổi
  sau đó (nhận mục, đổi nội dung, báo `Failed`, thu hồi) **vẫn thành công** và lấy đúng giá trị đó.
- Cạn revision **không bao giờ chặn** việc báo lỗi hay thu hồi: sự kiện `Failed` vẫn phát (trạng
  thái vẫn đổi), `destroy` vẫn trả slot và đưa byte vào vòng đời giải phóng.
- Việc tạo nội dung mới (`create`; cập nhật ở WP-T2) hỏi trước bằng `reserve_revision`. Khi bộ đếm đã bão
  hoà, hai thao tác này bị từ chối (`Error::Budget`) **trước** mọi thao tác GPU (D17), vì không còn
  revision phân biệt để báo nội dung mới.
- **Sau khi cạn, `content_revision` không còn phân biệt phiên bản.** Bên dùng revision (tập phụ thuộc
  của cache lớp ở ADR 0015 QĐ-11, damage do tài nguyên ở QĐ-13) phải coi revision bằng
  `SATURATED_REVISION` là **luôn không hợp lệ** (luôn hỏng): không bao giờ trúng cache, luôn cộng
  biên vào damage. WP-RT1 và WP-T3 phải cài quy tắc này khi nối revision vào cache và damage.
- r3: đã ghi vào ADR 0015 QĐ-13 (sửa 6, mục 3.5); chủ dự án duyệt cùng PR.

## 3. Bảng phát hiện → bất biến → test

| # | Phát hiện (đọc mã hoặc ADR) | Bất biến / quy tắc | Test |
|---|---|---|---|
| F1 | `ImageTable` có ngân sách riêng `max_bytes` (bộ đếm thứ hai, ADR 0014 4.6) | Bảng không kế toán byte. Byte chỉ đi qua sổ (K3) | `resource::table::tests::*` (bảng không còn API byte); T-ledger |
| F2 | Ô có generation chạm `u32::MAX` bị loại, không quay vòng | Giữ nguyên | `slot_with_exhausted_generation_is_retired` |
| F3 | Byte bị đuổi vẫn trong `used` tới bước 4 (r1–r2: tới khi chủ nộp phiếu, D15). Mục GPU chưa xong không trả được byte | D2 | `ladder_evicts_only_what_is_needed_in_lru_order`, `pinned_and_gpu_busy_entries_are_never_evicted`, `hopeless_request_evicts_nothing_but_still_runs_maintenance` (M9, M16) |
| F4 | `memory::Reservation` là enum, không RAII: hoàn trả tầng 3 phải gọi `release` tường minh | Grant giữ `EngineCache` (`Arc<CacheLink>`) và gọi `release` khi bị thả hoặc khi thất bại ở tầng 3 | `tier3_refusal_refunds_tier_one_in_the_same_call`, `grant_dropped_while_unwinding_is_refunded`, L2c của mô hình (M5, M7) |
| F5 | `CacheLink` huỷ đăng ký khi bị thả: `Arc` cuối cùng bị thả ⇒ cache biến mất khỏi `MemoryStats` | Grant và mục sống giữ `Arc` nên tầng 3 còn hiệu lực tới tham chiếu cuối. Chủ cache (WP-RT1) phải giữ `EngineCache` suốt đời cache | Lần chạy test đầu tiên có 3 test đỏ đúng vì lý do này (test thả handle cache); đã sửa test |
| F6 | Huỷ texture `Pending` mà chỉ thả grant thì làm mất byte GPU có thể đã cấp | D9 | `destroy_works_in_every_state_and_releases_through_the_pending_queue`, `destroyed_texture_bytes_stay_in_used_while_the_owner_holds_the_gpu_object` (ca `Pending`), `releasing_an_open_grant_waits_for_the_owner_and_the_gpu` |
| F7 | CPU tạm không thể trả bằng đuổi GPU | D10 | `reserve_is_exact_at_the_gpu_and_cpu_boundary`, mô hình |
| F8 (sửa r2) | Mất device khi còn grant mở, mục sống, khoản chờ | D21: chỉ khoản AwaitingGpu về; mục sống và Releasing chờ chủ; grant mở commit bình thường | `device_loss_does_not_skip_the_owner_confirmation`, `destroy_after_device_loss_is_ok_and_returns_the_slot`; thao tác mất device trong mô hình |
| F9 | Chữ ký `remove -> T` của ADR 0015 4.1 làm mất revision của lần huỷ | D7 | `revision_is_monotonic_and_distinct_per_change` (M3) |
| F10 | `DecodeLimits::max_dimension` nhắc `create_image` (không tồn tại); 16384 so với 8192 | Sửa tài liệu theo ADR 0013 QĐ-8 | tài liệu (`cargo doc -D warnings` xanh) |
| F11 | Nhân alpha bản đầu: mỗi texel tra `OnceLock` hai lần rồi `extend_from_slice` ⇒ 12,0 ms p50 cho 1024² trên home1 | Đưa bảng ra ngoài vòng lặp, ghi vào bộ đệm đã cấp sẵn, chỉ số `u16` vào mảng 65 536 mục (để trình biên dịch bỏ được kiểm biên; chưa xem mã máy) ⇒ 7,5 ms | `premultiply_report` (số đo ở mục 5) |
| F12 (**r7: chuyển WP-T2**) | Thao tác thứ hai trong lúc `Pending` (chỉ cập nhật tạo ra được) | r7: WP-T1 chỉ có một thao tác GPU (lần tạo); kết quả thứ hai của lần tạo không phát sự kiện, không đổi gì. Gộp nhiều thao tác: WP-T2 | `accepted_then_ready_keeps_the_revision_and_reports_once`, `every_creation_result_settles_once_with_exact_accounting`, mô hình kho (r1–r6: `operations_while_pending_coalesce_into_one_event`, M12) |
| F13 | Bảng QĐ-5: lỗi CPU không đổi gì; được nhận ⇒ +1; `Ready` không đổi; `Failed` +1; huỷ +1 | Đúng từng hàng, phần của tạo và huỷ (r7: hàng "cập nhật được nhận ⇒ +1" chuyển WP-T2) | `cpu_errors_leave_texture_status_and_revision_untouched`, `accepted_then_ready_keeps_the_revision_and_reports_once`, `failure_bumps_the_revision_and_keeps_the_creation_bytes` (M11; r4 đổi tên: byte nay giữ, D25), `destroy_works_in_every_state_…` |

Các mục 3.1–3.10 là nhật ký từng vòng: giữ nguyên chữ của vòng đó, kể cả tên test đã xoá cùng đường
cập nhật ở r7 (danh sách ở mục 3.12). Ánh xạ hiện hành: 3.4, 3.4b, 4.1.

### 3.1 Hàng r1 (Codex wp-t1-r1)

Mỗi phát hiện được kiểm lại bằng mã trước khi sửa; cả bốn đúng. R1-1 và R1-4 được làm lại ở r2
(mục 3.2).

| # | Phát hiện (đã kiểm trong mã) | Bất biến / quy tắc | Test |
|---|---|---|---|
| R1-1 (chặn) | `make_room` gọi `evict` rồi `maintain()` trong cùng lời gọi. Mục bị đuổi luôn có `last_submit ≤ completed` nên `maintain` trừ ngay byte của nó khỏi `pending_bytes`, trong khi đối tượng GPU chỉ được chủ thả sau khi đọc `take_evictions`. Lần cấp được duyệt khi đối tượng cũ còn bị giữ | D15. `used ≥ Σ byte đối tượng GPU còn sống` sau **mọi** thao tác. Thử lại trước khi xác nhận không đuổi thêm. r1 chỉ sửa đường đuổi; r2 làm thành vòng đời chung (R2-1) | `evicted_bytes_stay_in_used_until_the_owner_confirms_the_release`; mô hình T-ledger kiểm bất biến sau mỗi thao tác; ba test thang theo luồng từ chối → thả → nộp phiếu → thử lại (M17, M24) |
| R1-2 (chặn) | `create` và `update` cùng `Pending` gộp vào một bộ đếm `outstanding` và một `failure`. Tạo thành công, cập nhật lỗi ⇒ grant của lần tạo không commit; nhánh lỗi `drop(entry.grant.take())` hoàn trả toàn bộ byte trong khi `entry.gpu` còn được giữ tới khi huỷ | D16. Byte của texture trong sổ = byte của đối tượng GPU còn sống (16 nếu lần tạo chưa lỗi, 0 nếu lỗi) sau mỗi bước; đúng một sự kiện cho kết quả cuối | `create_and_update_results_resolve_in_any_order_with_exact_accounting` (2 thứ tự × 2 kết quả tạo × 2 kết quả cập nhật, kiểm sau mỗi bước, cả huỷ và bảo trì), `update_failure_after_a_successful_create_keeps_the_creation_bytes` (M18, M19) |
| R1-3 (nên sửa) | `update` gọi `make` (ghi GPU) trước `bump_revision`; bộ đếm hết thì `Budget` tới sau khi nội dung đã đổi. `create` chỉ kiểm `can_insert` (slot), không kiểm revision trước `make` | D17. Lỗi CPU không bao giờ tới sau `make` | `exhausted_revision_counter_fails_before_any_gpu_work` (cả tạo và cập nhật: `make` không được gọi; texture, nội dung GPU, revision, sổ giữ nguyên) (M20, M21) |
| R1-4 (nên sửa) | Texture `Ready`, mất device: `wipe_device_lost` xoá mục khỏi sổ; `destroy` xoá khỏi bảng rồi `begin_release` trả `InvalidHandle`: người gọi nhận lỗi dù handle đã chết | Huỷ sau mất device ⇒ `Ok`, slot trả lại; huỷ lần hai vẫn `InvalidHandle`. r1 dùng thế hệ device trong id (D18); r2 thay bằng D21 | `destroy_after_device_loss_is_ok_and_returns_the_slot` (`Ready` và `Pending`) |
| R1-5 | Phạm vi: ADR 0015 mô tả WP-T1 gồm tầng 1 và 3, chưa có `pending_release` hay tầng 2 | r1 không đổi phạm vi; r2 xử lý (R2-3) | — |

### 3.2 Hàng r2 (Codex wp-t1-r2)

Mỗi phát hiện được kiểm bằng mã trước khi sửa; cả bốn đúng.

| # | Phát hiện (đã kiểm trong mã) | Bất biến / quy tắc | Test |
|---|---|---|---|
| R2-1 (chặn) | `begin_release` tạo khoản chờ với `awaiting_owner: None` (`ledger.rs`, `release_entry(id, last_submit, false)`). `maintain` vì vậy trả byte khi submit xong, trong khi chủ vẫn giữ `Destroyed::gpu`. Test cũ giữ biến `destroyed` rồi kiểm `complete_up_to(3) == 16` mà không kiểm đối tượng đã được thả. Cùng lớp lỗi với R1-1, ở đường huỷ | D19 (một vòng đời, quy tắc theo kiểu), D15 (mọi đường), D21 (mất device). Bất biến `used ≥ Σ byte đối tượng GPU chủ còn giữ (kể cả đã thả mà GPU chưa xong)` kiểm sau **mọi** thao tác của mô hình tham chiếu, ở đường huỷ, đuổi, thả grant đã tạo đối tượng và mất device | Kịch bản của Codex, đường huỷ: `destroyed_texture_bytes_stay_in_used_while_the_owner_holds_the_gpu_object` (đối tượng GPU giả ghi lúc bị thả; giữ `Destroyed`, `complete_up_to(3)` rồi `complete_up_to(u64::MAX)` và `maintain` đều trả 0, byte vẫn tính; `release` thả đối tượng rồi byte về; texture `Ready` và `Pending`). Đường đuổi: `evicted_bytes_stay_in_used_until_the_owner_confirms_the_release` (thêm `complete_up_to(u64::MAX)` khi chủ còn giữ). Mất device: `device_loss_does_not_skip_the_owner_confirmation`, `destroy_after_device_loss_is_ok_and_returns_the_slot`. Thả grant: `releasing_an_open_grant_waits_for_the_owner_and_the_gpu`. Mô hình: `reference_model` (M25–M28) |
| R2-2 (nên sửa) | Revision đã là `u64::MAX`: `resolve` ghi `entry.status = Failed` rồi `bump_revision(..).ok()?` trả `None` (mất sự kiện, revision không tăng, trạng thái đã đổi). `remove` gọi `next_revision()?` nên `destroy` trả `Budget` và không thu hồi | D20 (ADR-note 2.2): bộ đếm bão hoà; chỉ `reserve_revision` (trước khi tạo nội dung mới) báo cạn. `Failed` vẫn phát, `destroy` vẫn thu hồi | `exhausted_revision_counter_saturates_and_never_blocks_removal` (bảng: sát cạn và tại cạn), `revision_saturation_never_blocks_failure_events_or_destroy` (texture: tạo và cập nhật sát cạn; `Failed` của lần tạo và của cập nhật tại cạn; huỷ `Failed` và `Ready` tại cạn), `exhausted_revision_counter_fails_before_any_gpu_work` (tạo/cập nhật tại cạn bị từ chối trước GPU) |
| R2-3 (nên sửa) | Phạm vi: tầng 2 và `pending_release` ngoài phạm vi ADR 0015 mục 1.6 | PM quyết: gỡ tầng 2 (D4), giữ `pending_release` có xác nhận của chủ (đầu tệp) | Test tầng 2 đã xoá (`device_tier_keeps_b1_…`, `reference_model_with_device_tier`); `reference_model` chạy 8 seed không tầng 2 |
| R2-4 (nhỏ) | `changes/WP-T1.md` chứa đường dẫn máy cụ thể và lệnh dùng script ngoài repo | Liên kết tương đối hoặc tên tệp trong repo; lệnh cargo ghi theo cách chạy ở gốc repo; script ngoài repo ghi rõ là phụ thuộc môi trường ngoài repo | Mục 6, 7 |

### 3.3 Hàng r3 (Codex wp-t1-r3)

Mỗi phát hiện được kiểm bằng mã trước khi sửa; cả bốn đúng.

| # | Phát hiện (đã kiểm trong mã) | Bất biến / quy tắc | Test |
|---|---|---|---|
| R3-1 (chặn) | `State::commit` (r2) gọi `entries.insert`; bảng đầy thì `refund(grant)` rồi trả lỗi. Ở `resolve(Create, Ok)` đối tượng `entry.gpu` đã tồn tại, nên byte rời `used` khi chủ vẫn giữ đối tượng. `ResourceGrant::release` (huỷ `Pending`) đi qua cùng `commit` có thể lỗi. Lớp lỗi lặp lần ba | D22. Không bước nào có thể thất bại sau khi đối tượng GPU tồn tại (bảng 3.4). Bảng đầy ép được bằng giới hạn ô của test (`set_max_occupied`, `set_max_entries`), không cần hàng tỉ mục | Kịch bản của Codex: `creation_result_commits_even_when_the_ledger_table_is_full` (bảng sổ đầy khi kết quả tạo tới và khi huỷ `Pending`; đối tượng giả còn sống, byte còn trong `used`). `table_slots_are_reserved_with_the_grant_so_commit_cannot_fail`, `full_tables_and_make_failures_change_nothing`, `reserved_slots_fill_without_error_and_cancel_without_growth`, `retired_reservation_yields_a_unique_dead_handle`; hai mô hình tiêm "bảng đầy" (M29, M30, M38–M41) |
| R3-2 (nên sửa) | `device_lost` tăng `epoch` nhưng giữ `completed`; `note_completed(submit)` không nhận thế hệ. Mô hình r2 chép đúng hành vi đó (một `completed` chung) nên không bắt được | D23. Mô hình viết lại độc lập: một mốc đã báo cho **mỗi** thế hệ device, và bộ chạy giữ tiến độ **thật** của mỗi device (luôn `≥` mốc đã báo) để kiểm bất biến | `device_loss_resets_completion_for_the_new_device`, `late_completion_from_a_lost_device_is_ignored`; mô hình: mất device với chỉ số submit đánh lại (50%), callback muộn từ device bất kỳ (30%), mốc không đơn điệu (M33, M34) |
| R3-3 (nên sửa) | `changes/WP-T1.md` nêu ba chỗ lệch ADR 0015 đã chấp nhận (thang/xác nhận của chủ, revision bão hoà, mất device `Live ── mất device ──▶ Dead`) mà ADR chưa sửa | PM quyết: sửa ADR 0015 trong PR này, chỉ ba chỗ lệch, không đổi phạm vi, không thêm quyết định; ghi "đồng bộ theo cài đặt WP-T1 r3" ở đầu mục Lịch sử sửa 6 | Danh sách câu đã đổi ở mục 3.5 |
| R3-4 (nhỏ) | `confirm_released(ticket)` nhận phiếu theo giá trị; nhầm sổ thì `InvalidHandle` nhưng phiếu đã bị tiêu thụ, khoản Releasing ở sổ đúng không còn cách xác nhận | D24 | `a_ticket_sent_to_the_wrong_ledger_comes_back_and_still_confirms` (hai sổ, cùng chỉ số ô và thế hệ), `destroy_and_release_with_the_wrong_ledger_stay_recoverable`; mô hình sổ nộp nhầm 15% số lần, kiểm phiếu trả lại và hai sổ không đổi; mô hình kho texture huỷ và thả nhầm sổ (M36, M37) |

### 3.4 Kiểm kê: mọi chỗ byte, grant hay ô rời sổ (r4, làm lại từ mã)

Bảng r3 ("điểm có thể thất bại") **bỏ**: nó liệt kê điểm lỗi, không liệt kê điểm byte rời sổ, và
coi `resolve(Create, Err)` là "GPU không cấp bộ nhớ", nên bỏ sót lỗi r4 #1. Bảng dưới làm lại từ mã
r4 (r5: cập nhật số dòng theo mã r5, thêm L15, X7) bằng cách đọc mọi chỗ trừ `reserved`, `held_total`, `pending_bytes`, `cpu_reserved`, gọi
`release` của tầng 3, trả hay thu hồi ô, và mọi giá trị mang byte có thể bị thả (`ResourceGrant`,
`HeldGrant`, `ReleaseTicket`, `SlotReservation`, `ReservedSlot`, `Destroyed`, `Textures`). Dòng mã
theo commit r5 `3f05b70` (r7: số dòng của `texture.rs` không cập nhật lại; hàng X7, X8 bỏ vì
`update` chuyển WP-T2). "Đối tượng" là đối tượng GPU của byte đó: **chưa tạo**, **đã tạo** (chủ giữ),
**đã thả** (chủ đã thả, GPU có thể chưa xong).

Bất biến kiểm ở mỗi dòng: `used ≥ Σ byte đối tượng GPU mà chủ còn giữ hoặc GPU còn có thể dùng`.
Ngoài các test riêng ghi ở cột cuối, mô hình sở hữu r4 (mục 4.2) đi qua mọi dòng và kiểm bất biến sau
**mỗi** bước.

**Sổ (`resource/ledger.rs`).**

| # | Chỗ (tệp:dòng) | Điều kiện | Cái rời sổ | Đối tượng lúc đó | Vì sao bất biến giữ | Test |
|---|---|---|---|---|---|---|
| L1 | `ledger.rs:827` `State::reserve` | yêu cầu bị từ chối sau khi dành ô (CPU, trần cứng, tầng 3) | ô của sổ (`cancel_reservation`) | chưa tạo (chưa có grant) | không có byte của đối tượng nào | `table_slots_are_reserved_with_the_grant_so_commit_cannot_fail`, `reference_model` (L2a) |
| L2 | `ledger.rs:854-855` `State::reserve_bytes` | tầng 3 `Denied` sau khi tầng 1 đã cấp | tầng 1 và CPU tạm của chính yêu cầu | chưa tạo | như L1 | `tier3_refusal_refunds_tier_one_in_the_same_call`, `one_request_fails_after_eviction_while_other_grants_stay_open` (M7) |
| L3 | `ledger.rs:747` `State::evict` ← thang `make_room` (765), tầng 3 `reserve_soft`, `trim_cache` (1143) | mục Giữ lại được bộ lọc cho phép, GPU đã xong (thang); r5: `trim_cache` đuổi tới khi `held` của cache **theo L2c** (mục sống + tầng 3 của grant mở, `held_cache_bytes` 565) `≤` hạn mức, phần còn vượt là nợ `pinned_over_quota` | ô của mục (qua L5); `held → pending_release` | đã tạo, chủ giữ | byte vẫn trong `used` tới L10 | `evicted_bytes_stay_in_used_until_the_owner_confirms_the_release`, `eviction_filter_that_drops_an_open_grant_does_not_deadlock_*` (M24, M26) |
| L4 | `ledger.rs:729` `State::enter_releasing` | mục rời Live (huỷ, đuổi, `HeldGrant::begin_release`) | **chỉ tầng 3** (hạn mức mềm `MemoryLedger`) | đã tạo, chủ giữ | QĐ-5: hạn mức mềm đo cache, trả ngay khi rời Live; tầng 1 vẫn trong `used` | `ladder_evicts_pool_then_layer_cache_then_scene_before_refusing`, `releasing_an_open_grant_waits_for_the_owner_and_the_gpu` (M5) |
| L5 | `ledger.rs:741-743` `State::release_entry` ← `begin_release` (huỷ), L3 | id sống ở sổ này | ô (`entries.remove`); `held → pending_release` | đã tạo, chủ giữ | `used` không đổi | `destroyed_texture_bytes_stay_in_used_while_the_owner_holds_the_gpu_object` (`Ready`), `device_loss_does_not_skip_the_owner_confirmation` (M25) |
| L6 | `ledger.rs:868` `State::refund` ← `ResourceGrant::abort_before_object` (1334), `Drop for ResourceGrant` (1341) | grant chưa đổi sang `HeldGrant` | ô, tầng 1, CPU tạm, tầng 3, số grant mở | **chưa từng tạo** (theo kiểu: `ResourceGrant` chỉ tồn tại trước `object_created`, 1326) | không có đối tượng | `grant_dropped_while_unwinding_is_refunded`, `two_open_grants_cannot_jointly_exceed_the_budget`, `full_tables_and_make_failures_change_nothing`, `a_panic_in_make_returns_the_texture_slot_and_the_grant`, `reference_model` (M4, M40) |
| L7 | `ledger.rs:884` `State::settle` ← `commit` (901), `release_grant` (911) | `HeldGrant::commit` / `begin_release` | `reserved`, CPU tạm, số grant mở; **trong cùng khoá** byte vào `held` (commit) hoặc `pending_release` (`enter_releasing`) | đã tạo | `used` không đổi | `creation_result_commits_even_when_the_ledger_table_is_full`, `every_creation_failure_keeps_the_bytes_until_the_owner_drops_the_object`, `releasing_an_open_grant_waits_for_the_owner_and_the_gpu` (M29, M41, N1, N5) |
| L8 | `ledger.rs:913` `State::release_grant` | `HeldGrant::begin_release` | ô dành (`retire_reserved`, làm id của khoản chờ) | đã tạo, chủ giữ | byte vào Releasing | `retired_reservation_yields_a_unique_dead_handle`, `destroyed_texture_bytes_stay_…` (`Pending`) (M41) |
| L9 | `ledger.rs:932` `State::confirm_released` | phiếu của sổ này, đang chờ | Releasing → AwaitingGpu | đã thả (chủ thả trước khi nộp: `Destroyed::release` dòng `texture.rs:364`) | `used` không đổi | `evicted_bytes_stay_…`, `destroyed_texture_bytes_stay_…` (M25–M27) |
| L10 | `ledger.rs:959` `State::maintain` ← `make_room` (765), `maintain` (1133), `complete_up_to` (1126), `device_lost` (1173) | khoản AwaitingGpu mà device của mục đã báo xong submit cuối, hoặc device đó đã mất | **byte tầng 1 rời `used`: chỗ duy nhất cho đối tượng đã tạo** | đã thả, GPU xong (thế hệ device = lúc tạo đối tượng, D29) | chủ đã thả và GPU không còn chạm | `destroyed_texture_bytes_stay_…`, `device_loss_does_not_skip_…`, `an_object_created_after_device_loss_waits_for_the_new_device`, `late_completion_from_a_lost_device_is_ignored`, `device_loss_resets_completion_for_the_new_device`, ba mô hình (M27, M28, M33, M34, N8) |
| L11 | `ledger.rs:1251` `Grant::release_scratch` (của `ResourceGrant` và `HeldGrant`) | bộ đệm tạm đã thả | **chỉ CPU tạm** | không đổi | byte GPU không đổi | `cpu_scratch_budget_is_exact_and_refusal_changes_nothing`, mô hình sở hữu (kiểm CPU) (M13) |
| L12 | `HeldGrant` bị bỏ (không có `Drop`) | lỗi lập trình hoặc thả cả kho | **không gì** (byte ở `reserved`, ô nằm lại) | đã tạo | đếm thừa | `abandoned_held_grants_and_tickets_never_return_bytes`, `dropping_the_store_never_refunds_created_textures` (N5) |
| L13 | `ReleaseTicket` bị bỏ (`ledger.rs:392`) | chủ không nộp | **không gì** (byte ở Releasing) | đã tạo hoặc đã thả | đếm thừa | `abandoned_held_grants_and_tickets_never_return_bytes` |
| L14 | `confirm_released` trả `Rejected` | phiếu sổ khác hoặc không còn chờ | không gì; phiếu trả lại | — | không đổi | `a_ticket_sent_to_the_wrong_ledger_comes_back_and_still_confirms` (M35 tương đương) |
| L15 (r5) | `ledger.rs:877`, `888` `State::open_soft_sub` ← L6, L7 (thêm ở `reserve`, `open_soft_add`) | grant rời trạng thái mở | tầng 3 của grant khỏi phần "grant mở" của `held_cache_bytes` (sổ phụ của L2c, không phải byte của `used`). Commit: chuyển sang mục sống, `held` của cache không đổi; hoàn trả, giải phóng: giảm cùng `MemoryLedger::release` (L4, L6) | chưa tạo (L6) hoặc đã tạo (L7) | `held_cache_bytes` = `held` của cache trong `MemoryLedger` (L2c), kiểm sau mọi bước của hai mô hình | `trim_counts_open_grants_toward_the_quota`, `trim_reports_open_grants_and_pins_as_over_quota_debt`, `reference_model`, mô hình sở hữu (R2, R4–R6) |

**Bảng (`resource/table.rs`).** Bảng không kế toán byte; chỉ ô.

| # | Chỗ | Điều kiện | Cái rời | Đối tượng | Test |
|---|---|---|---|---|---|
| T1 | `table.rs:266` `cancel_reservation` ← L1, L6, `ReservedSlot::drop` (416) | bỏ việc trước khi điền | ô dành | chưa tạo | `reserved_slots_fill_without_error_and_cancel_without_growth`, `a_panic_in_make_returns_the_texture_slot_and_the_grant` (M38, M39, N4) |
| T2 | `table.rs:282` `retire_reserved` ← L8 | | ô dành (generation +1) | đã tạo | `retired_reservation_yields_a_unique_dead_handle` |
| T3 | `table.rs:361` `remove` ← L5, `Textures::destroy` (`texture.rs:551`) | tay cầm sống | ô của mục | đã tạo, trả cho chủ | `handle_roundtrip_and_double_release`, `destroy_works_in_every_state_…` |
| T4 | `table.rs:232` `check_owner` | chỗ dành của bảng khác | không gì: panic **trước** khi đổi | — | `a_reservation_from_another_table_is_refused_without_touching_this_table` (N6) |
| T5 | `SlotReservation` bị bỏ (`table.rs:90`) | không còn đường nào trong mã (sổ bọc trong `Grant`, kho dùng `ReservedSlot`) | ô nằm lại (đếm thừa) | — | hệ quả kiểm ở `abandoned_held_grants_…` (bảng sổ đầy vì ô bị bỏ) |

**Kho texture (`graphics/texture.rs`).**

| # | Chỗ | Điều kiện | Cái rời sổ | Đối tượng | Test |
|---|---|---|---|---|---|
| X1 | `texture.rs:428-429` `create` | kích thước sai, revision cạn | chưa dành gì | chưa tạo | `texture_size_is_checked_per_side_and_in_bytes`, `exhausted_revision_counter_fails_before_any_gpu_work` (M21) |
| X2 | `texture.rs:433` `create` | bảng texture đầy | chưa dành gì | chưa tạo | `full_tables_and_make_failures_change_nothing` (M30) |
| X3 | `texture.rs:440` `create` | sổ từ chối (r5: có thể **sau khi** thang đã đuổi cache, L2d) | ô texture (T1 qua `ReservedSlot`); mục cache bị đuổi thì như L3 | chưa tạo | `gpu_budget_is_exact_and_refusal_changes_nothing`, `cpu_scratch_budget_…`, `full_tables_…`, `creation_refused_after_eviction_keeps_the_table_and_reports_the_eviction` (r5) |
| X4 | `texture.rs:442-443` `create` | `upload_pixels` hoặc `make` trả `Err` | grant (L6), ô texture (T1) | chưa tạo (hợp đồng của `make`: `Err` không để lại đối tượng) | `full_tables_and_make_failures_change_nothing`, hai mô hình kho (M39) |
| X5 | `texture.rs:443` `create` | `make` panic, bên gọi bắt unwind | grant (L6), ô texture (T1), cùng khi unwind | chưa tạo (hợp đồng như X4) | `a_panic_in_make_returns_the_texture_slot_and_the_grant`, mô hình sở hữu (N4) |
| X6 | `texture.rs:446`, `448` `create` | `make` trả đối tượng | `object_created` ngay dòng kế; rồi CPU tạm (L11) | đã tạo | chỉ CPU rời | `cpu_scratch_budget_…` (M13) |
| X7, X8 | `update` (r5–r6) | — | **chuyển WP-T2 (r7)**: không còn mã; grant CPU tạm của cập nhật thuộc WP-T2 | — | — |
| X9 | `texture.rs:593` `resolve(Create, _)` | **mọi** kết quả: `Ok`, `OutOfMemory`, `Validation`, `DeviceLost` | không gì: `HeldGrant::commit` (L7), `reserved → held` | đã tạo, kho giữ | byte giữ tới X10/X11 | `every_creation_failure_keeps_the_bytes_until_the_owner_drops_the_object` (3 lỗi × mất device báo trước/sau), `every_creation_result_settles_once_with_exact_accounting` (4 kết quả tạo; r1–r6: `create_and_update_results_resolve_in_any_order_with_exact_accounting`), `failure_bumps_the_revision_and_keeps_the_creation_bytes`, ba mô hình (N1, N5) |
| X10 | `texture.rs:546`, `551` `destroy` (`Committed`) | | L5 rồi T3 | đã tạo, trả cho chủ trong `Destroyed` | `used` không đổi | `destroy_and_release_with_the_wrong_ledger_stay_recoverable` (M37) |
| X11 | `texture.rs:556` `destroy` (`Pending`) | | `HeldGrant::begin_release` (L7, L8) | đã tạo, trả cho chủ | `used` không đổi | `destroy_works_in_every_state_…`, `destroyed_texture_bytes_stay_…` (`Pending`), `creation_result_commits_even_when_the_ledger_table_is_full` |
| X12 | `texture.rs:355-367` `Destroyed::release` | sổ nhận phiếu | thả phần GPU (364) **rồi** nộp phiếu (L9) | đã thả ngay trước | `used` không đổi | `destroyed_texture_bytes_stay_…`, `destroy_and_release_with_the_wrong_ledger_…` (M36) |
| X13 | `texture.rs:367` `let _ = confirm_released` | không thể xảy ra (đã kiểm `accepts` trong cùng `&mut`) | phiếu bỏ (L13) | đã thả | đếm thừa | không dựng được qua API; hệ quả: L13 |
| X14 | thả cả `Textures` | dựng lại bộ vẽ, lỗi lập trình | không gì (`Pending`: L12; `Committed`: mục sống) | thả cùng kho, GPU có thể chưa xong | đếm thừa | `dropping_the_store_never_refunds_created_textures` |

Chỗ có kiểu `Result` mà không thể lỗi sau khi đối tượng tồn tại (r3 P12, P16, P18): `destroy`
(`table.remove` sau `begin_release`) và X13 còn nguyên; chỗ thứ ba (`update` sau `make`:
`bump_revision`, `get_mut`) bỏ cùng `update` ở r7. Nếu xảy ra thì sai về phía đếm thừa.

### 3.4b Kiểm kê r6 (thu hẹp r7): đường đổi trạng thái texture

Kiểm kê 3.4 chỉ phủ đường "byte, grant hay ô rời sổ". Codex wp-t1-r6 tìm lỗi ở chỗ khác: hợp đồng lỗi
của chính các API texture (`update` khi phần GPU lỗi sau khi đã ghi; `destroy`/`update` với sổ
sai). Bảng dưới phủ mọi **đường đổi trạng thái texture**: thao tác × trạng thái của texture × sổ
(đúng/sai) × kết cục của closure (`Ok`/`Err`/panic). Trạng thái: `Pending` (chờ kết quả tạo), `Ready`
(đã xác nhận), `Failed`, Releasing (đã huỷ: tay cầm chết, `Destroyed` ở tay chủ, byte ở Releasing của
sổ). Mỗi ô có test, hoặc lý do bất khả thi **theo kiểu** hay theo mã. Hai mô hình (mô hình kho
`texture_reference_model_with_fault_injection`, mô hình sở hữu) đi qua mọi ô không ghi "bất khả thi"
và kiểm bất biến của ô sau **mỗi** bước (mục 4.2). r7: các hàng `update` và `resolve(Update)` bỏ
cùng mã (chuyển WP-T2, mục 8).

Bất biến của mọi ô: (i) sổ sai ⇒ `InvalidHandle`, không closure nào chạy, bộ lọc đuổi không được
hỏi, kho và **cả hai** sổ không đổi; (ii) revision theo bảng ADR 0013 QĐ-5, phần của tạo và huỷ:
tạo cấp revision mới, `Ready` không đổi, `Failed` +1, huỷ +1, lời gọi thất bại không đổi (r6 còn
"nội dung quan sát được đổi ⇔ revision tăng" cho cập nhật: nay là tiêu chí (c) của WP-T2); (iii) lời
gọi thất bại không để lại grant, ô hay CPU tạm (L2a, L2e).

| Thao tác | Trạng thái | Sổ đúng, closure `Ok` | Sổ đúng, closure `Err` | Sổ đúng, closure panic | Sổ sai |
|---|---|---|---|---|---|
| `create` (`make`) | (texture mới) | `upload_receives_premultiplied_bytes`, `cpu_scratch_budget_…`, hai mô hình | `full_tables_and_make_failures_change_nothing`, `cpu_errors_leave_…`, hai mô hình (X4) | `a_panic_in_make_returns_the_texture_slot_and_the_grant`, mô hình sở hữu (X5) | `create_with_the_wrong_ledger_changes_nothing` (ảnh đục và có alpha), hai mô hình (10% mỗi lần tạo) |
| `update`, `resolve(Update)` | mọi trạng thái | **chuyển WP-T2 (r7)**: không còn mã | — | — | — |
| `destroy` (không closure) | `Pending`, `Ready`, `Failed` | `destroy_works_in_every_state_…`, `destroy_with_the_wrong_ledger_changes_nothing_in_every_state` (phần sổ đúng, sổ về 0), hai mô hình | — (không có closure: bất khả thi theo kiểu) | — | `destroy_with_the_wrong_ledger_changes_nothing_in_every_state` (cả `Pending`, ô của r6 #2), `destroy_and_release_with_the_wrong_ledger_stay_recoverable`, hai mô hình (20%, mọi trạng thái) |
| `destroy` | Releasing | `InvalidHandle` (lần hai): `destroy_after_device_loss_is_ok_…`, `every_operation_on_a_destroyed_texture_changes_nothing` | — | — | `every_operation_on_a_destroyed_texture_changes_nothing` |
| `Destroyed::release` (không closure) | Releasing | X12: `destroyed_texture_bytes_stay_…`, hai mô hình | — | — | `destroy_and_release_with_the_wrong_ledger_stay_recoverable`, hai mô hình (20%): phiếu và phần GPU trả lại nguyên vẹn (D24) |
| `resolve` (kết quả tạo; không closure, không sổ) | `Pending` | X9: `every_creation_failure_keeps_…`, `every_creation_result_settles_once_…`, hai mô hình | — | — | **bất khả thi theo kiểu**: `resolve` không nhận sổ; `HeldGrant` mang sổ đã cấp nó (= sổ của kho, `create` đã kiểm, D33) |
| `resolve` | `Ready`, `Failed` | `None`, không đổi: `every_creation_result_settles_once_…` ("settled"), `accepted_then_ready_…`, `failure_bumps_the_revision_…`; mô hình kho (r7: kết quả muộn không đổi revision, đúng một sự kiện mỗi lần tạo) | — | — | như trên |
| `resolve` | Releasing | `None`, không đổi: `every_operation_on_a_destroyed_texture_changes_nothing` | — | — | như trên |
| đuổi (`evict`) | mọi trạng thái | **bất khả thi theo mã**: texture là `AppTexture` + `Retention::Explicit`; `ladder_step()` là `None` và `Retention::cache()` là `None`, nên texture không bao giờ vào `evictable_ids`, `ladder_candidates`, `cache_candidates` hay `cache_ids`. Mô hình sở hữu kiểm mọi mục bị đuổi là mục sống của chủ tài nguyên Giữ lại (`collect_evictions`), nên một texture bị đuổi làm nó đỏ | — | — | — |

### 3.5 Câu ADR 0015 đã đổi (sửa 6, R3-3)

Để chủ dự án xem. Không đổi phạm vi, không thêm quyết định; mỗi câu khớp một D của tệp này.

| Chỗ | Câu cũ | Câu mới (tóm tắt) | Theo |
|---|---|---|---|
| QĐ-4 L2c | `pending_release = Σ byte tài nguyên đã thả và GPU chưa xong` | `= Σ byte tài nguyên đã rời trạng thái sống mà chưa trả (chờ chủ xác nhận đã thả đối tượng GPU, hoặc chờ GPU xong; QĐ-5)` | D15, D19 |
| QĐ-4 L2d (2) | bảo trì bước 4: `pending_release` giảm, `used` giảm | thêm "**chỉ** cho khoản mà chủ đã xác nhận thả đối tượng GPU và GPU đã xong"; thêm câu: byte của mục vừa đuổi không được trả trong chính lời gọi đó, yêu cầu đã phải đuổi bị từ chối, chủ thả, xác nhận rồi thử lại, lời thử lại trước khi xác nhận không đuổi thêm | D15 |
| QĐ-5 sơ đồ | `Live ── … ──▶ Invalidated ──(ngay)──▶ PendingRelease ──GPU xong + engine thả mọi tham chiếu──▶ Released`; `└── mất device ──▶ Dead (xoá sổ ở lần bảo trì kế tiếp)` | `PendingRelease ──chủ thả đối tượng GPU + xác nhận, rồi GPU xong (hoặc device của mục đã mất)──▶ Released`; PendingRelease gồm Releasing ──xác nhận──▶ AwaitingGpu; mất device không đưa mục nào sang trạng thái khác, chỉ bỏ điều kiện "GPU xong" cho mục của device đã mất. Thêm "đuổi" vào cạnh đầu | D15, D19, D21 |
| QĐ-5 gạch mới | — | "Xác nhận của chủ": byte của đối tượng đã tạo chỉ rời `used` khi chủ đã xác nhận thả **và** GPU xong submit cuối; mọi đường; bất biến `used ≥ Σ byte đối tượng chủ còn giữ` | D15, D19 |
| QĐ-5 gạch mới | — | "Mất device": mục sống và khoản chờ xác nhận ở nguyên trong sổ tới khi chủ thả; khoản đã thả trả ở lần bảo trì kế tiếp; tiến độ hoàn tất ghi theo device, báo của device đã mất bị bỏ, device mới bắt đầu ở "chưa xong submit nào"; hệ quả cho ngân sách | D21, D23 |
| QĐ-5 "Đánh dấu hoàn tất" | mỗi submit mang một chỉ số tăng dần | … tăng dần **trong một device** | D23 |
| QĐ-13 gạch mới | — | "Cạn bộ đếm là bão hoà": tới `u64::MAX` mọi lần đổi vẫn thành công và lấy giá trị đó; `Failed` và huỷ không bị chặn; tạo và cập nhật bị từ chối ở bước CPU trước GPU; bên dùng coi giá trị bão hoà là luôn không hợp lệ | D17, D20 |
| 4.1 | `begin_release(kind, bytes, last_submit)`, `complete_up_to(submit)`, `wipe_device_lost()` | `begin_release(id, last_submit) -> Result<ReleaseTicket, Error>`, `confirm_released(ticket) -> Result<(), Rejected<ReleaseTicket>>`, `complete_up_to(epoch, submit) -> u64`, `device_lost() -> u64` | D6, D19, D21, D23, D24 |
| Lịch sử | — | mục "sửa 6", mở đầu bằng "đồng bộ theo cài đặt WP-T1 r3" | R3-3 |

Không đổi: L2b, bảng QĐ-4 về `commit()` (vốn không có đường lỗi, nay cài đặt khớp), mục 4.1 phần
khác (vẫn là "đề xuất, chưa freeze"; ánh xạ đầy đủ ở mục 2.1), QĐ-14.

### 3.6 Hàng r4 (Codex wp-t1-r4)

Mỗi phát hiện được kiểm bằng mã **và** bằng test tái hiện viết trước khi sửa (6 test, cả 6 đỏ trên
mã r3 ở home1: 3 test deadlock hết 20 s, `every_creation_failure_keeps_…` (`used` 0 thay vì 16),
`a_panic_in_make_…` (số ô 2 thay vì 1), `a_reservation_from_another_table_…` (không panic, B bị ghi
đè)). Cả năm phát hiện đúng.

| # | Phát hiện (đã kiểm) | Bất biến / quy tắc | Test |
|---|---|---|---|
| R4-1 (chặn) | `resolve(Create, Err(failure))` thả grant (hoàn trả) với mọi lỗi, kể cả `DeviceLost`, trong khi `entry.gpu` còn trong bảng. Mô hình r3 không tiêm `DeviceLost` vào kết quả tạo và coi lỗi tạo là 0 byte | D25 (token kiểu), D29. Kiểm kê 3.4 làm lại từ mã | `every_creation_failure_keeps_the_bytes_until_the_owner_drops_the_object`, `dropping_the_store_never_refunds_created_textures`, `abandoned_held_grants_and_tickets_never_return_bytes`; mô hình kho r3 tiêm cả ba lỗi tạo; mô hình sở hữu r4 (N1, N5, N7, N8) |
| R4-2 (chặn) | `try_reserve` giữ mutex khi `ladder_candidates`/`cache_candidates` gọi `pins.can_evict`; closure thả grant mở ⇒ `Drop` khoá cùng mutex ⇒ deadlock. `trim_cache` cũng vậy | D26 | `eviction_filter_that_drops_an_open_grant_does_not_deadlock_the_ladder` / `_the_soft_quota` / `_trim` (luồng riêng, hạn 20 s; ca thang còn kiểm sổ tính lại sau bộ lọc: không đuổi gì vì grant vừa thả đủ chỗ); mô hình sở hữu với bộ lọc tái nhập (thả grant, commit grant, trả CPU tạm) trên luồng có hạn 120 s (N2, N3, N9) |
| R4-3 (nên sửa) | `SlotReservation<T>` không mang danh tính bảng; `insert_reserved` ghi `slots[index]` của bảng khác | D27 | `a_reservation_from_another_table_is_refused_without_touching_this_table` (cả ba hàm; B không đổi, chỗ dành của B vẫn điền được) (N6) |
| R4-4 (nên sửa) | `Textures::create` trả ô chỉ ở nhánh `Err`; `make` panic thì ô mất | D28 | `a_panic_in_make_returns_the_texture_slot_and_the_grant`; mô hình sở hữu: `make` panic 10% (N4, M39) |
| R4-5 (nhỏ) | ADR 0015 4.1 nêu chữ ký khác mã | Đồng bộ (sửa 7) | Mục 3.7 |

### 3.7 Câu ADR 0015 đã đổi (sửa 7, r4)

PM cho phép đồng bộ ADR 0015 theo cài đặt, không đổi phạm vi. Để chủ dự án xem.

| Chỗ | Câu cũ | Câu mới (tóm tắt) | Theo |
|---|---|---|---|
| QĐ-4, gạch `ResourceGrant` | "`ResourceGrant` là RAII và giữ phần của cả ba tầng" | thêm: là token "đối tượng chưa tồn tại"; `object_created()` đổi sang `HeldGrant` ngay khi đối tượng tồn tại, từ đó không còn đường hoàn trả | D25 |
| QĐ-4, gạch `commit()` | "`commit()` sau khi tạo tài nguyên thành công (error scope sạch)" | "`HeldGrant::commit()` khi có kết quả GPU của lần tạo, **với mọi kết quả** (thành công, OOM, validation, mất device)"; kết quả lỗi chỉ đổi trạng thái công khai; byte rời sổ qua vòng đời QĐ-5; chủ bỏ trước khi có kết quả thì `HeldGrant::begin_release` | D25 |
| QĐ-4, gạch hoàn trả | "Bị thả mà chưa `commit` (tạo thất bại: OOM hoặc validation bắt qua error scope, lỗi device, panic khi unwind): hoàn trả cả ba tầng" | "`ResourceGrant` bị bỏ **trước khi đối tượng tồn tại** (lỗi trước hoặc trong lời gọi tạo, panic khi unwind): hoàn trả cả ba tầng" | D25 (**đổi hành vi**: lỗi tạo không còn hoàn trả) |
| QĐ-4 L2b | "thả một grant đã mở mà chưa `commit`" | thêm "(chỉ có ở `ResourceGrant`, khi đối tượng GPU chưa tồn tại)" | D25 |
| 4.1, phần `resource/` | `remove -> Result<T, Error>`; `try_reserve(kind, retention, gpu, cpu_scratch, memory)`; `Retention { Frame, Retained }`; `ResourceGrant::commit(self)`; `Refusal { RendererBudget, DeviceBudget, SoftQuota }` | `remove -> Result<Removed<T>, Error>`; thêm `reserve_slot`, `reserve_guarded`, `insert_reserved`, `cancel_reservation`, `retire_reserved`, `reserve_revision`; `try_reserve(ReserveRequest, &dyn Evictable)`, `trim_cache`, `take_evictions`, `note_completed`, `maintain`, `epoch`; `Retention { Frame, Explicit, Retained }`; `ReserveRequest`, trait `Evictable` (gọi ngoài khoá); `ResourceGrant { object_created, abort_before_object }`, `HeldGrant { commit -> ResourceId, begin_release -> ReleaseTicket }`; `Refusal { RendererBudget, SoftQuota, TableFull }` với ghi chú `DeviceBudget` thêm ở G2.5 nếu M-4. Đoạn mở đầu ghi "đồng bộ theo cài đặt WP-T1 r4; tầng 2 thêm ở G2.5 nếu M-4" | D1, D5–D7, D14, D22, D25–D28 |
| Lịch sử | — | mục "sửa 7", mở đầu bằng "đồng bộ theo cài đặt WP-T1 r4" | R4-5 |

Không đổi: tiêu đề "ĐỀ XUẤT, CHƯA FREEZE" của mục 4, phần `gpu/` của 4.1, mục 4.2, mô tả khái niệm
`try_reserve(kind, bytes)` ở đầu QĐ-4, QĐ-5, QĐ-14.

### 3.8 Hàng r5 (Codex wp-t1-r5)

Mỗi phát hiện kiểm bằng mã; ba phát hiện về hành vi có test viết **trước** khi sửa, chạy trên mã r4
ở home1: `trim_counts_open_grants_toward_the_quota` đỏ (`left: 0, right: 12582912`: cắt không đuổi gì),
`update_counter_at_its_limit_is_refused_before_make` đỏ (panic `attempt to add with overflow` ở
`texture.rs:512`, sau khi `make` đã ghi GPU và revision đã tăng),
`creation_refused_after_eviction_keeps_the_table_and_reports_the_eviction` đỏ vì lỗi của chính test
(cache bị huỷ đăng ký khi bản cuối của liên kết bị thả cùng mục bị đuổi; sửa test, không sửa mã): nó
mô tả hành vi đúng theo ADR và qua trên mã r4. Cả năm phát hiện đúng.

**Nguyên nhân gốc của #1.** Hai mô hình r4 không có bất biến nào so quyết định cắt với `held` của
cache theo L2c: mô hình của sổ (`Model::trim`) chép đúng phép tính sai của cài đặt (chỉ cộng mục
sống), còn mô hình sở hữu không kiểm L2c. Đẳng thức L2c của `MemoryLedger` có kiểm, nhưng chỉ cho
`MemoryLedger`, không cho phép so của `trim_cache`. r5 sửa cả ba: một hàm `held_cache_bytes` ở sổ
(D30), `Model::trim` tính `held` theo L2c từ danh sách mục sống và grant mở, và mô hình sở hữu kiểm
L2a–L2e thành hàm riêng sau mỗi bước (mục 4.2).

| # | Phát hiện (đã kiểm) | Bất biến / quy tắc | Test |
|---|---|---|---|
| R5-1 (chặn) | `trim_cache` cộng tầng 3 của mục sống rồi dừng khi `held ≤ quota`; grant mở bị bỏ. Ví dụ của Codex dựng lại ở hạn mức `LowMemory`: mục sống 12 MiB + grant mở 12 MiB, hạn mức 16 MiB: không đuổi, tổng giữ 24 MiB | D30 | `trim_counts_open_grants_toward_the_quota`, `trim_reports_open_grants_and_pins_as_over_quota_debt`; `reference_model` (nợ so với mô hình, `held_cache` so với L2c); mô hình sở hữu: `check_l2c_cache_held`, `check_trim` (R1, R1M, R1L, R2, R5–R8) |
| R5-2 (nên sửa) | Tài liệu `create` hứa "bảng, sổ và revision giữ nguyên" khi lỗi, trong khi thang có thể đuổi cache rồi vẫn từ chối | ADR 0015 L2d (1), L2e **cho phép** đuổi khi thất bại ("Một lần thất bại vẫn có thể làm cache nhỏ đi hoặc `pending_release` giảm"); sửa tài liệu, không đổi hành vi | `creation_refused_after_eviction_keeps_the_table_and_reports_the_eviction` (bảng, revision; L2a, L2e; mục bị đuổi, hạn mức mềm trả; chủ nộp phiếu rồi thử lại được); mô hình sở hữu `check_failed_call`, `check_movements` |
| R5-3 (nên sửa) | `entry.updates += 1` (`u32`) không kiểm tràn, sau `make` và sau khi revision tăng | D31 | `update_counter_at_its_limit_is_refused_before_make` (R9) |
| R5-4 (nên sửa) | ADR 0015 1.6 bước 3 ghi WP-T1 "chưa có `pending_release`", bước 4 dành nó cho G2.5 | Đồng bộ theo quyết định phạm vi (đoạn "Phạm vi" ở đầu tệp này); giữ rõ phần G2.5 còn chờ duyệt | Mục 3.9 |
| R5-5 (nhỏ) | ADR 0015 dẫn `resource.rs:…` sau khi tệp đã thành `resource/mod.rs` | Cập nhật đường dẫn và số dòng | Mục 3.9 |

### 3.9 Câu ADR 0015 đã đổi (sửa 8, r5)

Để chủ dự án xem. Không đổi phạm vi; chỉ chỗ lệch kỹ thuật.

| Chỗ | Câu cũ | Câu mới | Theo |
|---|---|---|---|
| 1.4, gạch `Accounting` | "(`resource.rs:199-212`) … (`resource.rs:218-256`)" | "(`resource/mod.rs:210-223`; ở mốc `ca8b31a` là `resource.rs:199-212`) … (`resource/mod.rs:229-267`; mốc: `resource.rs:218-256`)" | R5-5 |
| 1.4, gạch `ResourceStats` | "(`resource.rs:96`, `:126`)" | "(`resource/mod.rs:107`, `:137`; mốc: `resource.rs:96`, `:126`)" | R5-5 |
| 1.6, bước 3 | "(tầng 1 và tầng 3, chưa có `pending_release`, chưa có tầng 2)" | "(tầng 1 và tầng 3, cùng `pending_release` thuần CPU với xác nhận của chủ và bảo trì theo tiến độ báo vào sổ; chưa có tầng 2)", thêm câu: `pending_release` ở trong WP-T1 theo quyết định phạm vi của PM (`changes/WP-T1.md`), vì nó là điều kiện đúng đắn của bất biến "`used` không nhỏ hơn byte của đối tượng GPU chủ còn giữ" (QĐ-5); M-3 nói về cận thời điểm trả VRAM thật | R5-4 |
| 1.6, bước 4 | "G2.5 … khi M-3, M-4, M-9 có kết luận: `pending_release`, bảo trì, `DeviceLedger`. Bác M-3 thì dùng phương án lùi của QĐ-5" | "… (còn chờ duyệt): H1–H5 và cận thời điểm trả VRAM thật (M-3), `DeviceLedger` và tầng 2 (M-4), bảo trì tự hẹn lại 9.5 (b)–(e) (M-9). Bác M-3 thì dùng phương án lùi của QĐ-5 (trả byte ngay khi thả đối tượng wgpu, thay vòng đời chờ của WP-T1)" | R5-4 |
| 1.6, bước 5 | "(nối `pending_release` vào sổ, …)" | "(nối `pending_release` của sổ vào submit và callback hoàn tất thật của `Gpu`, …)" | R5-4 |
| QĐ-4, gạch `ResourceBudget` | "(`resource.rs:218-250`)" | "(`resource/mod.rs:229-261`)" | R5-5 |
| 4.2, khối mã | "`// resource.rs — struct đã #[non_exhaustive]`" | "`// resource/mod.rs — …`" | R5-5 |
| 4.2, `ResourceStats` | "(`resource.rs:130-133`)" | "(`resource/mod.rs:141-144`)" | R5-5 |
| Lịch sử | — | mục "sửa 8", mở đầu bằng "đồng bộ theo cài đặt WP-T1 r5" | R5-4, R5-5 |

Không đổi: bảng 1.6 hàng ADR 0014 (nó tóm tắt cách ADR 0014 xếp `pending_release` vào M-3, không
phải phạm vi WP-T1), câu "Phần này phụ thuộc M-3" ở QĐ-5 gạch "`PendingRelease` tính vào trần
cứng", đề xuất "`resource/table.rs` hoặc giữ trong `resource.rs`" ở 3 (văn bản đề xuất), QĐ-4 L2,
QĐ-14 (nợ do grant mở là quyết định D30, chưa đưa vào ADR).

### 3.10 Hàng r6 (Codex wp-t1-r6)

Mỗi phát hiện kiểm bằng mã và bằng test tái hiện viết **trước** khi sửa, trên mã r5 (`f723761`) ở
home1 (`cargo test -p macon-engine --lib --locked -- r6_repro the_filter_is`): 4 failed, 2 passed.

- `r6_repro_update_make_that_writes_then_fails`: `content changed <=> revision bumped`, `left: true,
  right: false` (closure ghi `G` rồi trả `Err`; nội dung đổi, revision không đổi);
- `r6_repro_destroy_pending_with_the_wrong_ledger`: `the wrong ledger is refused` (huỷ `Pending`
  với sổ sai trả `Ok`);
- `r6_repro_update_with_the_wrong_ledger`: `alpha 255: Ok(2)` (sổ sai được nhận; ảnh đục không
  chạm sổ nào);
- `the_filter_is_called_only_when_an_eviction_may_be_needed`: `room in the GPU budget and in the
  quota`, `left: 1, right: 0`;
- qua (đúng dự kiến): `the_filter_is_asked_when_only_the_kind_limit_is_short` (r5 luôn hỏi bộ lọc;
  test này giữ cổng mới không bỏ sót trần của loại), `an_entry_committed_inside_the_filter_…`.

Ba test texture viết trên API r5 (`make` một giai đoạn, kho không gắn sổ) nên không còn biên dịch
sau khi sửa; chúng được thay bằng các test ở cột cuối, cùng ý và rộng hơn. Cả năm phát hiện đúng.

**Nguyên nhân chung.** Hợp đồng lỗi của các API mới chỉ được viết trong tài liệu ("lỗi ⇒ texture,
trạng thái, revision giữ nguyên"; "sổ đã cấp nó"), chưa được ép bằng kiểu hay danh tính; và kiểm kê
3.4 chỉ đi theo đường byte rời sổ. r6 ép bằng kiểu (D32) và danh tính (D33), và thêm kiểm kê 3.4b.

| # | Phát hiện (đã kiểm) | Bất biến / quy tắc | Test |
|---|---|---|---|
| R6-1 (chặn) | `update` (r5 `texture.rs:471`, `510-514`, `523-526`) đưa `&mut G` cho `make` rồi `?`: closure ghi `G` hoặc GPU rồi trả `Err` thì hàm thoát trước khi tăng revision và đánh dấu `Pending`; trái tài liệu dòng 465 | D32: giai đoạn có thể lỗi không nhận `G`; giai đoạn ghi không trả lỗi; revision tăng trước khi ghi | `update_changes_the_content_if_and_only_if_the_revision_moves` (4 trạng thái × 4 kết cục × đục/alpha); hai mô hình kiểm "nội dung đổi ⇔ revision tăng" sau mỗi cập nhật (U1, U2, U3) |
| R6-2 (nên sửa) | `destroy` (r5 `texture.rs:545`) với `Creation::Pending` bỏ qua `ledger`, xoá texture rồi `held.begin_release()` ở sổ gốc; texture đã xác nhận bị sổ sai từ chối. Test r4 `destroy_and_release_with_the_wrong_ledger_…` resolve trước nên không phủ nhánh `Pending` | D33: danh tính sổ kiểm ở dòng đầu, mọi trạng thái | `destroy_with_the_wrong_ledger_changes_nothing_in_every_state`, `every_operation_on_a_destroyed_texture_changes_nothing`; hai mô hình (S1, S2, S5) |
| R6-3 (nên sửa) | `update` (r5 `texture.rs:497`) nhận sổ bất kỳ và cấp CPU tạm từ sổ đó; ảnh đục không chạm sổ | D33 | `update_with_the_wrong_ledger_changes_nothing`, `create_with_the_wrong_ledger_changes_nothing`; hai mô hình (S3, S4, S5) |
| R6-4 (nên sửa) | `evictable_ids` (r5 `ledger.rs:684`) thu id của cache và gọi bộ lọc với mọi yêu cầu Giữ lại có `gpu > 0`, kể cả khi đủ chỗ; trái chú thích dòng 674-675 và D26 | D34 | `the_filter_is_called_only_when_an_eviction_may_be_needed` (đủ chỗ, đúng biên hạn mức: 0 lần; thiếu hạn mức, thiếu trần cứng: ≥ 1), `the_filter_is_asked_when_only_the_kind_limit_is_short`, `would_grant_agrees_with_try_reserve_and_changes_nothing` (4.000 bước, ba hồ sơ) (F1, F2, F3) |
| R6-5 (nhỏ) | ADR 0015 4.1 ghi `trim_cache(..) -> u64`, mã trả `TrimOutcome`; D13 mâu thuẫn D30 | Đồng bộ ADR (sửa 9, mục 3.11); D13 đánh dấu đã thay bằng D30 | — |

Codex còn ghi "mã mới chưa được nối vào đường chạy ngoài test": đúng, và đúng phạm vi WP-T1 (mục 1:
WP-T2 cài `make`, `prepare`, `apply` thật và nối kho vào `Gpu`). r6 không nối thêm. Hợp đồng của
`update` cài được bằng wgpu: xem D32. Ghi chú của Codex về commit `73e7a23` (hai ý trong một commit)
là lịch sử đã đẩy; r6 không viết lại lịch sử.

### 3.11 Câu ADR 0015 đã đổi (sửa 9, r6)

| Chỗ | Câu cũ | Câu mới | Theo |
|---|---|---|---|
| 4.1, `ResourceLedger` | `trim_cache(&mut self, cache, pins) -> u64` | `-> TrimOutcome` (`{ evicted, pinned_over_quota }`); thêm `held_cache(&self, cache) -> u64`, `id(&self) -> LedgerId` | R6-5, D30, D33 |
| 4.1, đoạn mở đầu phần `resource/` | "đồng bộ theo cài đặt WP-T1 r4" | thêm "(r5, r6: `trim_cache`, `held_cache`, `id`)" | R6-5 |
| Lịch sử | — | mục "sửa 9" | R6-5 |

Không đổi: mọi QĐ. Hai giai đoạn của `update` (D32) và "một kho, một sổ" (D33) là API `pub(crate)` của
kho texture, không có trong ADR 0015; ADR 0013 4.1 mô tả API công khai `update_texture` của WP-T3,
không đổi.

### 3.12 Hàng r7 (Codex wp-t1-r7) và quyết định của chủ dự án

Mỗi phát hiện kiểm bằng mã r6 (`a220324`) trước khi xử lý; cả ba đúng. Không viết test tái hiện cho
R7-1: theo quyết định của chủ dự án, đường cập nhật bị gỡ khỏi WP-T1 thay vì sửa.

| # | Phát hiện (đã kiểm) | Kiểm bằng mã | Xử lý r7 |
|---|---|---|---|
| R7-1 (chặn) | `apply` chạy trước `entry.updates += 1`. A đang chờ; B ghi GPU rồi panic nên không được đếm; kết quả của B tới trước thì `resolve(Update)` trừ số chờ của A và có thể báo `Ready`; lỗi tới sau của A bị bỏ vì `updates == 0` | Đúng: `texture.rs:558` (`apply`) trước `:559` (`updates += 1`); `resolve(Update)` (`:640-648`) chỉ đếm, không biết kết quả thuộc cập nhật nào. Mục 6 r6 đã ghi rủi ro này mà không chặn | Mã bị xoá (quyết định dưới). Thành tiêu chí (a) của WP-T2 (mục 8), kèm đúng kịch bản của Codex làm test bắt buộc |
| R7-2 (nên sửa) | ADR 0015 4.1 ghi `ResourceTable::new(context: RendererId)`, mã nhận `context: u64` | Đúng: `table.rs:118` `pub(crate) fn new(context: u64)`; không có kiểu `RendererId` trong `src` | Sửa ADR thành `u64` (sửa 10, mục 3.13). Không thêm kiểu: ngữ cảnh của bảng là id bộ vẽ cho kho texture nhưng là id sổ cho bảng mục của sổ (D24), nên tên `RendererId` sai cho trường hợp thứ hai |
| R7-3 (nhỏ) | Tài liệu `update` viết `prepare` "lỗi (hay panic) ⇒ `Err`", mã gọi `prepare(...)?` không bắt panic | Đúng: panic của `prepare` tiếp tục unwind | Tự hết: `prepare` và tài liệu của nó bị xoá. Tiêu chí (b) của WP-T2 ghi đúng: lỗi trả `Err`, panic tiếp tục unwind |
| QĐ chủ dự án (2026-12-14) | "Bỏ update/prepare/apply khỏi WP-T1, đưa sang WP-T2" | — | Đầu tệp ("Thu hẹp phạm vi"), mục 8 |

Test xoá cùng mã cập nhật (r7): `update_region_must_lie_inside_the_texture`,
`update_counter_at_its_limit_is_refused_before_make`, `update_bumps_the_revision_when_accepted`,
`operations_while_pending_coalesce_into_one_event`,
`update_failure_after_a_successful_create_keeps_the_creation_bytes`,
`update_with_the_wrong_ledger_changes_nothing`,
`update_changes_the_content_if_and_only_if_the_revision_moves`. Đổi tên và thu về phần tạo:
`create_and_update_results_resolve_in_any_order_with_exact_accounting` →
`every_creation_result_settles_once_with_exact_accounting`. Bỏ phần cập nhật, giữ phần tạo/huỷ:
`cpu_scratch_budget_is_exact_and_refusal_changes_nothing`,
`cpu_errors_leave_texture_status_and_revision_untouched` (thêm: huỷ bằng tay cầm của kho khác ⇒
`InvalidHandle`), `accepted_then_ready_keeps_the_revision_and_reports_once`,
`failure_bumps_the_revision_and_keeps_the_creation_bytes` (thay "cập nhật bị từ chối" bằng "kết
quả muộn không đổi gì"), `exhausted_revision_counter_fails_before_any_gpu_work`,
`revision_saturation_never_blocks_failure_events_or_destroy` (bỏ ca `Failed` của cập nhật tại cạn),
`every_operation_on_a_destroyed_texture_changes_nothing`, `texture_handle_is_plain_data`.

### 3.13 Câu ADR 0015 đã đổi (sửa 10, r7)

| Chỗ | Câu cũ | Câu mới | Theo |
|---|---|---|---|
| 4.1, khối mã `resource/table.rs` | `pub(crate) fn new(context: RendererId) -> Self;` | `pub(crate) fn new(context: u64) -> Self;   // id bộ vẽ (`next_renderer_id`), hoặc id sổ cho bảng mục của sổ` | R7-2, D24 |
| 4.1, đoạn mở đầu phần `resource/` | "(r5, r6: `trim_cache`, `held_cache`, `id`; …" | thêm "r7: `ResourceTable::new(context: u64)`;" | R7-2 |
| Lịch sử | — | mục "sửa 10" (đồng bộ chữ ký theo cài đặt WP-T1 r7; lý do không thêm kiểu `RendererId`) | R7-2 |

Không đổi: mọi QĐ; câu "`context` = `RendererId` (G3-1)" ở mục 3 (nói về handle của bộ vẽ, không
về chữ ký); câu QĐ-13 "Tạo nội dung mới (tạo, cập nhật) bị từ chối ở bước CPU, trước mọi thao tác
GPU" (sửa 6): đó là quy tắc của hợp đồng, vẫn đúng cho cập nhật ở WP-T2, không mô tả mã WP-T1. ADR
0015 không có chữ ký hay mô tả `update`/`prepare`/`apply` nào do WP-T1 thêm (D32 chỉ ghi ở tệp này,
mục 3.11), nên không có câu nào khác phải gỡ.

### 3.14 Câu ADR 0015 đã đổi (sửa 11, sửa 12; quyết định của chủ dự án 2026-12-14)

Chỉ tài liệu, không đổi mã. Mỗi câu đối chiếu với `resource/ledger.rs` và test trước khi viết; không
có câu nào lệch mã nên không có test đỏ trước.

| Chỗ | Câu cũ | Câu mới | Theo |
|---|---|---|---|
| QĐ-14, gạch mới sau "Hạn mức mềm giảm giữa khung khi mục đang bị pin" | — | gạch "Nợ do grant đang mở": điều kiện; bất biến N1 (`held_cache_bytes()` = mục sống + grant mở, L2c), N2 (nợ = `max(0, held_cache_bytes() − hạn mức)`), N3 (không lời gọi nào của sổ đuổi hay hoàn trả grant mở); `trim_cache`, `try_reserve`, `set_budget` khi có nợ; việc của WP-RT1; test pin | D30, issue #109 |
| QĐ-5, gạch cuối "Mất device" | "Mục chờ trả bị xoá sổ ở lần bảo trì kế tiếp, không chờ callback (ADR 0014 9.5 (e)). Cache lớp mất toàn bộ; khung sau vẽ toàn khung (ADR 0017 QĐ-8 "phục hồi device")." | "Mục và byte của chúng ở lại sổ tới khi chủ thả đối tượng và xác nhận (gạch "Mất device" ở trên); khoản đã xác nhận được trả ở lần bảo trì kế tiếp, không chờ submit hay callback của device đã mất (ADR 0014 9.5 (e)). Cache lớp mất toàn bộ nội dung: chủ cache thả mọi mục của device cũ và byte rời sổ theo cùng đường xác nhận. Khung sau vẽ toàn khung (ADR 0017 QĐ-8, gạch "Vẽ toàn khung khi": mất device)." Câu đầu "chết" thành "không dùng được nữa" | issue #112, D19, D21 |
| Lịch sử | — | mục "sửa 11" (issue #109), "sửa 12" (issue #112) | — |

Đối chiếu: `ResourceLedger::device_lost` chỉ tăng thế hệ device rồi `maintain()`, nên chỉ khoản
AwaitingGpu (chủ đã xác nhận) được trả (`device_loss_does_not_skip_the_owner_confirmation`,
`destroy_after_device_loss_is_ok_and_returns_the_slot`). Issue #109 gọi việc giảm hạn mức là
`set_budget`; trong mã, hạn mức của cache giảm qua `MemoryLedger` (`set_memory_profile`,
`set_memory_pressure`, đăng ký cache, trọng số), còn `ResourceLedger::set_budget` đổi trần cứng và
`apply_budget` không chuyển byte nào. QĐ-14 ghi rõ cả hai. Không đổi: các gạch khác của QĐ-14 (kể cả
cận "đúng một khung" của nợ do pin), sơ đồ và gạch "Mất device" đầu QĐ-5, ADR 0017/0018/0019.

## 4. Kiểm chứng

### 4.1 Ánh xạ test theo ADR

| Mục ADR | Test |
|---|---|
| V1 (ADR 0013) / T-table (ADR 0015) | `resource/table/tests.rs`: khứ hồi và huỷ hai lần, ô tái dùng không làm sống lại handle cũ, handle của bộ vẽ khác, index và generation giả, ô hết generation bị loại, 1.000 vòng không phình, `iter`, revision đơn điệu và khác nhau sau mỗi lần đổi, thao tác thất bại không đổi bộ đếm, bộ đếm cạn ⇒ bão hoà (D20) |
| V2 | `srgb_round_trip_is_exact_for_every_code` (256 mã), `opaque_texels_are_unchanged_and_transparent_texels_are_zero`, `premultiplied_texels_match_the_f64_reference_within_one_step` (đủ 65 536 cặp `(c, a)`), `premultiplied_color_never_exceeds_its_straight_value` |
| V3 | `gpu_budget_is_exact_and_refusal_changes_nothing`, `cpu_scratch_budget_is_exact_and_refusal_changes_nothing` (bằng ngân sách: được; thiếu 1 byte: `Budget`, kho, sổ và revision giữ nguyên); `reserve_is_exact_at_the_gpu_and_cpu_boundary` ở mức sổ |
| T-ledger, mô hình | `reference_model` (8 seed × 4.000 bước) |
| T-ledger, ca cố định: hai grant mở không cùng vượt trần | `two_open_grants_cannot_jointly_exceed_the_budget` |
| … bảo trì giải phóng `pending_release` ngay trong lúc cấp (bước 4) rồi yêu cầu vẫn thất bại | `hopeless_request_evicts_nothing_but_still_runs_maintenance` (L2e: `used` giảm đúng bằng phần bảo trì trả) |
| … nhiều grant mở, một yêu cầu thất bại sau khi đuổi | `one_request_fails_after_eviction_while_other_grants_stay_open` |
| … tầng 3 từ chối sau khi tầng 1 đã cấp ⇒ tầng 1 hoàn trả | `tier3_refusal_refunds_tier_one_in_the_same_call` |
| … thang đúng thứ tự, gồm thả `R` trước khi bỏ primitive | `ladder_evicts_pool_then_layer_cache_then_scene_before_refusing` (tạo theo thứ tự ngược để LRU không quyết thứ tự giữa các bước) |
| … nhóm Khung không chạm `MemoryLedger` | `frame_group_never_touches_the_memory_ledger` |
| QĐ-5 vòng đời, mất device | `device_loss_does_not_skip_the_owner_confirmation`, `releasing_an_open_grant_waits_for_the_owner_and_the_gpu`, `evicted_bytes_stay_in_used_until_the_owner_confirms_the_release`, `destroyed_texture_bytes_stay_in_used_while_the_owner_holds_the_gpu_object`, `destroy_after_device_loss_is_ok_and_returns_the_slot` |
| `set_budget` hoãn (M-8) | `set_budget_is_deferred_until_applied`; thao tác `set_budget`/`apply_budget` trong mô hình |
| Đường đuổi nhận bộ lọc (chỗ gắn QĐ-14) | `pinned_and_gpu_busy_entries_are_never_evicted`, `trim_evicts_lru_unpinned_entries_down_to_the_quota`; mô hình pin ngẫu nhiên 30% mục sống ở mỗi bước |
| L3: tạo/huỷ 1.000 vòng không rò | `a_thousand_create_destroy_cycles_return_the_ledger_to_zero` (sổ, có `LayerCache` qua `MemoryLedger`), `a_thousand_create_destroy_cycles_do_not_leak` (kho texture: `Pending` và `Ready` xen kẽ) |
| QĐ-10 (luồng) | `texture_handle_is_plain_data` (`Send + Sync + Copy`) |
| D22: ô dành cùng grant, `commit` không thể lỗi | `table_slots_are_reserved_with_the_grant_so_commit_cannot_fail`, `creation_result_commits_even_when_the_ledger_table_is_full`, `full_tables_and_make_failures_change_nothing`, `reserved_slots_fill_without_error_and_cancel_without_growth`, `retired_reservation_yields_a_unique_dead_handle` |
| D23: tiến độ theo (thế hệ, submit) | `device_loss_resets_completion_for_the_new_device`, `late_completion_from_a_lost_device_is_ignored` |
| D24: phiếu gắn với sổ | `a_ticket_sent_to_the_wrong_ledger_comes_back_and_still_confirms`, `destroy_and_release_with_the_wrong_ledger_stay_recoverable` |
| Kho texture, mô hình (r3) | `texture_reference_model_with_fault_injection` (4 seed × 3.000 bước; r4: tiêm cả ba lỗi tạo, lỗi tạo giữ byte) |
| D25: byte của đối tượng đã tạo không bao giờ hoàn trả | `every_creation_failure_keeps_the_bytes_until_the_owner_drops_the_object`, `dropping_the_store_never_refunds_created_textures`, `abandoned_held_grants_and_tickets_never_return_bytes`, `failure_bumps_the_revision_and_keeps_the_creation_bytes` |
| D26: bộ lọc gọi ngoài khoá | `eviction_filter_that_drops_an_open_grant_does_not_deadlock_the_ladder`, `…_the_soft_quota`, `…_trim`; r5: `an_entry_committed_inside_the_filter_is_not_evicted_by_that_call` (ca cố định cho N9) |
| D27: chỗ dành gắn với bảng | `a_reservation_from_another_table_is_refused_without_touching_this_table` |
| D28: trả ô khi unwind | `a_panic_in_make_returns_the_texture_slot_and_the_grant` |
| D29: thế hệ device lúc tạo đối tượng | `an_object_created_after_device_loss_waits_for_the_new_device` |
| Mô hình sở hữu (r4, r5, r7) | `ownership_model_with_fault_injection_and_reentrant_filters` (r5: 7 seed × 3.000 bước; r7: không còn thao tác cập nhật, trên luồng có hạn 120 s; kiểm L2a–L2e, QĐ-14 và độ phủ, mục 4.2) |
| D30: `held` L2c của cache, nợ cắt (r5) | `trim_counts_open_grants_toward_the_quota`, `trim_reports_open_grants_and_pins_as_over_quota_debt`, `trim_evicts_lru_unpinned_entries_down_to_the_quota` |
| L2d, L2e: tạo texture bị từ chối sau khi đuổi (r5) | `creation_refused_after_eviction_keeps_the_table_and_reports_the_eviction` |
| D31, D32 (r5, r6) | **chuyển WP-T2 (r7)**: test `update_counter_at_its_limit_is_refused_before_make`, `update_changes_the_content_if_and_only_if_the_revision_moves` xoá cùng mã; tiêu chí ở mục 8 |
| D16 (r7): kết quả của lần tạo, một sự kiện, kết quả muộn không đổi gì | `every_creation_result_settles_once_with_exact_accounting`, `accepted_then_ready_keeps_the_revision_and_reports_once`, `failure_bumps_the_revision_and_keeps_the_creation_bytes`; mô hình kho |
| D33: một kho, một sổ (r6) | `create_with_the_wrong_ledger_changes_nothing`, `destroy_with_the_wrong_ledger_changes_nothing_in_every_state`, `every_operation_on_a_destroyed_texture_changes_nothing`; hai mô hình kho (r6 còn `update_with_the_wrong_ledger_changes_nothing`, xoá ở r7) |
| D34: chỉ hỏi bộ lọc khi có thể phải đuổi (r6) | `the_filter_is_called_only_when_an_eviction_may_be_needed`, `the_filter_is_asked_when_only_the_kind_limit_is_short`, `memory::tests::would_grant_agrees_with_try_reserve_and_changes_nothing` |
| Kiểm kê r6: đường đổi trạng thái texture | mục 3.4b |

### 4.2 Mô hình tham chiếu (T-ledger)

`resource/ledger/tests.rs`. PRNG xorshift64* tự viết, seed cố định, không thêm dependency.

- Mô hình giữ **danh sách** mục sống, khoản Releasing, khoản AwaitingGpu và grant mở. Mọi tổng
  (`held` theo loại, `reserved`, `pending_release`, phần Releasing, `used`, CPU) được cộng lại từ
  đầu sau mỗi thao tác. Mô hình không dùng bộ đếm tăng dần, không dùng bảng tay cầm, và đuổi bằng
  quét tuyến tính.
- Tầng 3: mô hình có `MemoryLedger` riêng với ba cache trùng tên. Hai sổ nhận cùng chuỗi lời gọi
  thì cho cùng `held` và cùng `reserve_denied`, nên bất kỳ khác biệt nào ở cách gọi tầng 3 đều lộ.
- Bộ chạy đóng vai **chủ**: giữ danh sách đối tượng GPU (còn giữ, hoặc đã thả mà GPU chưa xong theo
  submit và thế hệ device) và các phiếu chưa nộp từ huỷ, đuổi và `ResourceGrant::release`. Đối tượng
  chỉ được thả ở bước "chủ thả và nộp phiếu" (một phiếu ngẫu nhiên, hoặc mọi phiếu).
- Thao tác: `try_reserve` (mọi loại; nhóm `Frame`/`Explicit`/`Retained` của 3 cache; 0–20 MiB;
  25% có CPU tạm), `commit`, thả grant chưa commit (tiêm lỗi cấp phát sau khi cấp),
  `ResourceGrant::release`, `release_scratch`, `begin_release` (gọi lần hai phải `InvalidHandle`),
  `touch` (submit mới), `note_completed`, `complete_up_to`, `set_budget` (áp ngay hoặc hoãn), đổi
  hồ sơ/áp lực của hai `MemoryLedger` rồi `trim_cache`, mất device, chủ thả và nộp phiếu.
- Sau **mỗi** thao tác: hai bên bằng nhau tới từng byte; danh sách mục bị đuổi bằng nhau cả thứ tự,
  bước và byte; số phiếu ở tay chủ bằng số khoản Releasing; **`used ≥ Σ byte đối tượng GPU còn
  sống`**. L1 ngay sau mỗi lần cấp. L2a và L2e ở mỗi lần từ chối. L2b ở mỗi lần thả grant. L2c
  (`reserved = Σ` grant mở, `held` của cache = mục sống + tier3 của grant mở). Grant mở khác không
  đổi qua mọi lời gọi. L3 khi không còn grant mở.
- Đóng sổ cuối mỗi seed: thả mọi grant, chủ nộp mọi phiếu, huỷ mọi mục rồi nộp phiếu, hoàn tất mọi
  submit ⇒ `used = 0`, không còn đối tượng sống, mọi cache về 0.

**r3: mô hình viết lại độc lập với mã (R3-2).** Mô hình r2 dùng một `completed` chung cho mọi thế hệ,
chép đúng hành vi sai của mã. Bản r3 viết từ ADR (QĐ-5 sửa 6) và bất biến:

- Tiến độ: mô hình giữ **một mốc đã báo cho mỗi thế hệ device** (`reported[e]`). Một khoản xong
  GPU khi thế hệ của nó đã mất, hoặc submit cuối của nó `≤ reported[e]`. Mất device thêm thế hệ mới
  với mốc 0. Báo của thế hệ khác thế hệ hiện tại bị bỏ.
- Bộ chạy giữ **tiến độ thật** của mỗi device (`truth[e]`, luôn `≥` mốc đã báo) và dùng nó, không dùng
  sổ, để quyết đối tượng GPU nào còn sống. Bất biến `used ≥ Σ byte đối tượng GPU còn sống` vì thế kiểm
  được cả khi sổ tin vào một mốc sai.
- Tiêm lỗi ở mọi điểm của bảng 3.4 thuộc sổ: CPU, bảng sổ đầy (giới hạn ô của test, đổi ngẫu nhiên
  quanh số ô đang dùng), trần cứng, tầng 3, thả grant sau khi cấp (cấp phát lỗi), mất device với chỉ
  số submit đánh lại (50%), callback muộn và lộn xộn từ thế hệ bất kỳ, nộp phiếu nhầm sổ (15%; sổ thứ
  hai giữ hai khoản Releasing ở ô 0 và 1, nên chỉ số ô của phiếu thường trùng; kiểm phiếu trả lại và cả hai sổ không đổi).
- Mô hình kho texture (`texture_reference_model_with_fault_injection`, mới ở r3): kho và sổ thật,
  phía GPU giả. Tiêm: bảng texture đầy, bảng sổ đầy, CPU tạm thiếu, `make` lỗi (15%), kết quả tạo và
  cập nhật tới không theo thứ tự và lỗi (25%), mất device, callback muộn, huỷ và thả nhầm sổ (20%).
  Sau mỗi bước: `used ≥ Σ byte đối tượng giả còn sống` (cờ sống do chính đối tượng giả giữ), số texture
  và trạng thái khớp mô hình, mọi `Destroyed` bị trả lại vẫn nộp được ở sổ đúng.

**r4: mô hình sở hữu viết độc lập (`graphics/texture/ownership_model.rs`).** Viết từ bất biến của ADR
0015 (QĐ-4, QĐ-5) và ADR 0013 (QĐ-5), không từ cấu trúc của sổ hay kho, và không dùng lại mô hình r3.
Khác hai mô hình cũ ở ba chỗ:

- Mô hình **không đoán** sổ đuổi mục nào hay bảo trì lúc nào. Nó giữ **sự thật vật lý**: mỗi đối
  tượng GPU (giả, tự đánh dấu "chủ không còn giữ" trong `Drop`), device đã tạo nó (lúc đối tượng tồn
  tại, không phải lúc cấp), submit cuối chạm nó, chủ đã nộp phiếu chưa; tiến độ thật và mốc đã báo của
  mỗi device. Sau **mọi** bước kiểm hai cận: cận dưới `used ≥ Σ byte đối tượng chủ còn giữ hoặc GPU
  thật còn có thể dùng`; cận trên `used ≤ Σ byte đối tượng chủ còn giữ hoặc chưa trả theo mốc đã báo
  ở một lần bảo trì tường minh + Σ byte grant chưa có đối tượng`. Cộng: đẳng thức `used`, CPU tạm của
  grant mở, số grant mở, L1 sau mỗi lần cấp. Đóng: sổ về 0, kho rỗng, mọi đối tượng đã thả.
- **Bộ lọc tái nhập**: mỗi lần sổ hỏi `can_evict`, bộ lọc có thể thả một `ResourceGrant` (khoá sổ),
  commit một `HeldGrant` (khoá sổ, thêm mục sống), hoặc trả CPU tạm; 25% từ chối. Sau lời gọi kiểm:
  không mục nào bị từ chối hay vừa commit trong lúc bộ lọc chạy bị đuổi. Cả lần chạy nằm trên một
  luồng có hạn 120 s (deadlock ⇒ đỏ).
- Tiêm lỗi: `make` lỗi (20%) hoặc panic (10%, bắt unwind; kiểm số texture và số ô không đổi); kết
  quả tạo `Ok`/`OutOfMemory`/`Validation`/`DeviceLost` đều nhau, `DeviceLost` kèm mất device báo trước,
  sau, hoặc không báo; cập nhật cùng đợt (`make` lỗi 20%) và lỗi cập nhật; huỷ mọi trạng thái; thả nhầm
  sổ (20%); tài nguyên Giữ lại 0–16 MiB ở hai cache với CPU tạm, đối tượng tạo sau mất device, bỏ
  trước khi có đối tượng, commit hoặc giải phóng sau khi có; đổi hồ sơ `MemoryLedger` rồi cắt cache;
  mất device xen kẽ (chỉ số submit đặt lại 50%); báo hoàn tất lộn xộn (30% từ device bất kỳ, không
  đơn điệu, không vượt tiến độ thật).

**r5: đồng nhất thức L2 của ADR 0015 thành bất biến tự động.** Mô hình sở hữu thêm, mỗi cái một hàm
viết từ chữ của ADR (không từ mã), và chủ ghi cache của mỗi grant và mục sống (không hỏi sổ):

- `check_l2c_cache_held` (sau **mọi** bước): `held` của mỗi cache trong `MemoryLedger` = Σ byte mục
  sống Giữ lại của cache + Σ tầng 3 của grant mở của cache, và `ResourceLedger::held_cache` báo cùng
  giá trị;
- `check_l2c_reserved_and_budget` (sau mọi bước): `reserved` = Σ tầng 1 của grant mở (grant chưa có
  đối tượng, grant đã có đối tượng, texture còn chờ kết quả tạo); ngân sách hiệu lực là ngân sách mô
  hình đã áp (M-8);
- `check_failed_call` (L2a, L2e; sau mọi lời gọi không tạo grant: tạo texture lỗi, cấp lỗi, cập nhật,
  cắt): không grant mới, tổng reservation không tăng, `used` không tăng, mỗi mục bị đuổi đếm một lần;
- `check_dropped_grant` (L2b; thả hoặc `abort_before_object` một grant): `reserved`, CPU tạm và `held`
  của **đúng** cache của nó giảm đúng phần của nó, mục sống, khoản chờ và cache khác không đổi;
- `check_movements` (L2d; sau mọi lời gọi có thể đuổi): `held` chỉ đổi theo `E` và commit của bộ lọc
  tái nhập; `reserved` chỉ theo grant của chính lời gọi và việc của bộ lọc; `pending_release` chỉ tăng
  theo `E` và chỉ giảm tối đa bằng byte chủ đã nộp phiếu mà GPU đã xong theo mốc đã báo; ngân sách
  không đổi trong lời gọi (`set_budget` hoãn);
- `check_trim` (QĐ-14): nợ báo về = `held` L2c − hạn mức; còn nợ thì không còn mục sống nào của cache mà
  bộ lọc cho đuổi, và nợ không lớn hơn byte của mục bị lọc, mục mới commit trong bộ lọc và grant mở.

Thao tác mới: `set_budget` giảm (kể cả dưới `used`) hoặc tăng, kiểm không gì đổi trước khi áp;
`apply_budget`, kiểm chỉ ngân sách đổi; đổi hồ sơ **và** áp lực của `MemoryLedger` (gồm `Hidden`,
hạn mức `GpuLayer` về 0) rồi cắt. Các thao tác này chạy xen với grant mở và khoản chờ. Độ phủ được
đếm qua 7 seed và khẳng định khác 0: ngân sách giảm, tăng, giảm dưới `used`, đặt khi có grant mở, khi
có khoản chờ; cắt khi cache vượt hạn mức và có grant mở của nó; cắt có nợ; cắt có đuổi; lời gọi bị
từ chối sau khi đã đuổi. Mô hình của sổ (`resource/ledger/tests.rs`): `Model::held_cache` theo L2c,
`Model::trim` dùng nó và trả nợ, so với `TrimOutcome::pinned_over_quota` của sổ; `check` so thêm
`ResourceLedger::held_cache` với L2c.

**r6: đường đổi trạng thái texture trong cả hai mô hình kho (kiểm kê 3.4b).** Phần GPU giả của hai
mô hình ghi **nội dung quan sát được** (số lần ghi: `ModelGpu::writes` ở mô hình kho, `Obj::writes`
ở mô hình sở hữu). Thao tác mới, ngẫu nhiên, trên **mọi** trạng thái của texture:

- sổ thứ hai làm "sổ sai": tạo (10%), cập nhật (10%, ảnh đục hoặc có alpha), huỷ (20%, mọi trạng
  thái, kể cả `Pending`) với sổ sai trước lời gọi thật. Kiểm: `InvalidHandle`; không closure nào
  chạy; bộ lọc đuổi không được hỏi (mô hình sở hữu: bộ lọc panic nếu bị hỏi); kho, nội dung mọi
  đối tượng và **cả hai** sổ không đổi;
- cập nhật: `prepare` được (70%), `prepare` lỗi (12%), `prepare` panic (6%), `apply` ghi rồi panic
  (12%), bắt unwind. Kiểm sau **mỗi** cập nhật: nội dung đổi ⇔ revision tăng; revision không lùi;
  `apply` chạy đúng khi mô hình dự đoán (sổ đúng, không `Failed`, đủ CPU tạm, `prepare` không lỗi);
  được nhận ⇒ trả đúng revision mới và `Pending`; không được nhận ⇒ trạng thái không đổi; sổ sai
  không đổi. Mô hình sở hữu còn kiểm L2a–L2e của lời gọi như r5 (grant CPU tạm được hoàn trả cả
  khi panic).

**r7: bỏ đường cập nhật khỏi hai mô hình kho.** Mô hình kho: bỏ thao tác cập nhật và kết quả cập
nhật, bỏ `MTexture::updates`/`update_failed` và `ModelGpu` (phần GPU giả là `FakeGpu`); trạng thái
mong đợi chỉ suy từ kết quả tạo; thao tác "kết quả tạo" (25%, cả cho texture đã có kết quả) kiểm
thêm: `resolve` trả sự kiện **đúng khi** texture còn chờ kết quả tạo, và kết quả muộn không đổi
revision. Mô hình sở hữu: bỏ thao tác cập nhật, kết quả cập nhật và `wrong_ledger_update`; phần lựa
chọn của hai thao tác đó dồn cho tạo (`0..=11 | 22..=27`) và kết quả tạo (`12..=21 | 28..=31`);
`Obj::writes` bỏ, `everything()` so trạng thái giữ/nộp phiếu của mọi đối tượng thay cho số lần ghi.
Các bất biến L2a–L2e, hai cận của `used`, bộ lọc tái nhập và độ phủ giữ nguyên.

### 4.3 Đột biến (mutation check)

Cách làm: script tạm (không commit) chạy trên bản sao ở home1. Mỗi đột biến đổi đúng một chỗ, chạy
`cargo test -p macon-engine --lib --locked -- resource:: graphics::texture` (r0 thêm
`graphics::image`), rồi khôi phục. Người khác chạy lại bằng cách áp tay đúng thay đổi ở cột "Chỗ
đổi" rồi chạy lệnh trên.

**r0: 16/16 bị giết**, không có đột biến nào lỗi biên dịch.

| # | Chỗ đổi | Test đỏ (trích) |
|---|---|---|
| M1 | `table.rs` `position`: bỏ so generation | `reused_slot_does_not_resurrect_the_old_handle`, `forged_index_is_rejected_not_panicking` |
| M2 | `table.rs` `remove`: bỏ `slot.generation = next` | `reused_slot_does_not_resurrect_the_old_handle` |
| M3 | `table.rs` `bump_revision`: không ghi revision mới vào mục | `revision_is_monotonic_and_distinct_per_change` + 3 test texture |
| M4 | `ledger.rs` `refund`: bỏ `reserved -= gpu` | `reserve_is_exact_…`, `set_budget_is_deferred_…`, `commit_after_device_loss_…` (test đã thay ở r2), `one_request_fails_…` |
| M5 | `ledger.rs` `release_entry`: không trả hạn mức mềm | `ladder_evicts_pool_…`, `trim_evicts_…`, `a_thousand_create_destroy_cycles_…`, `one_request_fails_…` |
| M6 | `ledger.rs` ứng viên thang: bỏ bộ lọc pin | `pinned_and_gpu_busy_…`, mô hình |
| M7 | `ledger.rs` tầng 3 thất bại: không hoàn trả tầng 1 | `tier3_refusal_…`, `one_request_fails_…`, mô hình |
| M8 | `ledger.rs` thứ tự thang: chỉ theo LRU, bỏ thứ tự bước | `ladder_evicts_pool_then_layer_cache_then_scene_…`, mô hình |
| M9 | `ledger.rs` ứng viên thang: bỏ điều kiện GPU đã xong | `pinned_and_gpu_busy_…`, mô hình |
| M10 | `texture.rs` nhân alpha: bỏ nhân `a` | `premultiplied_texels_match_the_f64_reference_within_one_step` |
| M11 | `texture.rs` `resolve`: `Failed` không tăng revision | `failure_bumps_the_revision_and_refunds_the_creation_grant` |
| M12 | `texture.rs` `update`: không tăng `outstanding` | `operations_while_pending_coalesce_…`, `update_bumps_the_revision_…` |
| M13 | `texture.rs` `create`: không trả CPU tạm | `cpu_scratch_budget_is_exact_and_refusal_changes_nothing` |
| M14 | `texture.rs` `update_region`: cho vùng vượt 1 pixel | `update_region_must_lie_inside_the_texture`, `cpu_errors_leave_…` |
| M15 | `ledger.rs` `reserve`: bỏ kiểm trần cứng sau thang | `reserve_is_exact_…`, `hopeless_request_…`, `pinned_and_gpu_busy_…`, `gpu_budget_is_exact_…` |
| M16 | `ledger.rs` thang: đuổi cả khi ứng viên không đủ | `hopeless_request_…`, mô hình |

**r1: 8/8 bị giết**, không lỗi biên dịch (trên mã r1).

| # | Chỗ đổi | Test đỏ |
|---|---|---|
| M17 | `PendingEntry::freeable`: bỏ điều kiện chủ đã xác nhận (bỏ ack). Mã này không còn ở r2; đột biến tương ứng là M27 | `evicted_bytes_stay_…`, mô hình |
| M24 | phần thiếu: không tính byte đã đuổi chờ xác nhận | `evicted_bytes_stay_…` ("no second eviction"), mô hình |
| M22 | `begin_release`: bỏ nhánh thế hệ device cũ. **Không còn ở r2** (nhánh đã bỏ cùng D18) | — |
| M23 | `confirm_released`: bỏ nhánh thế hệ device cũ. **Không còn ở r2** | — |
| M18 | `texture.rs` `settled_status`: bỏ qua lỗi cập nhật | `create_and_update_results_resolve_in_any_order_…`, `update_failure_after_a_successful_create_…`, `operations_while_pending_coalesce_…` |
| M19 | `texture.rs` `resolve`: kết quả tạo chờ cập nhật xong mới áp (gộp như bản cũ) | ba test trên |
| M20 | `texture.rs` `update`: bỏ `reserve_revision` | `exhausted_revision_counter_fails_before_any_gpu_work` |
| M21 | `texture.rs` `create`: bỏ `reserve_revision` | `exhausted_revision_counter_fails_before_any_gpu_work` |

**r2: 4/4 bị giết**, không lỗi biên dịch (script tạm `wpt1_r2_mutants.py`). Mỗi đột biến giữ API của
chủ chạy được (phiếu vẫn nộp được, nhờ một khoản Releasing 0 byte để lại làm chỗ nộp), nên chỉ thời
điểm trả byte sai. Đó đúng là lỗi mà bất biến phải bắt.

| # | Chỗ đổi (`ledger.rs`) | Test đỏ |
|---|---|---|
| M25 | bỏ ack ở huỷ: `begin_release` chuyển byte thẳng sang AwaitingGpu | `destroyed_texture_bytes_stay_in_used_while_the_owner_holds_the_gpu_object`, `destroy_after_device_loss_is_ok_and_returns_the_slot`, `device_loss_does_not_skip_the_owner_confirmation`, `reference_model` |
| M26 | bỏ ack ở đuổi: `evict` chuyển byte thẳng sang AwaitingGpu | `evicted_bytes_stay_in_used_until_the_owner_confirms_the_release`, 3 test thang, `reference_model` |
| M27 | `maintain` bỏ qua ack: trả cả khoản Releasing mà GPU đã xong | 9 test: hai test texture trên, `device_loss_does_not_skip_…`, `evicted_bytes_stay_…`, 3 test thang, `releasing_an_open_grant_…`, `reference_model` |
| M28 | mất device bỏ qua ack: `device_lost` trả mọi khoản Releasing | `device_loss_does_not_skip_the_owner_confirmation`, `reference_model` |

Ở r2 chưa chạy lại M1–M21, M24 trên mã r2. Việc này đã làm ở r3 (bảng dưới).

**r3: chạy lại mọi đột biến cũ còn áp dụng và thêm 13 đột biến mới.** Script tạm `wpt1_r3_mutants.py`
(không commit) chạy trên home1. Lệnh mỗi đột biến: `cargo test -p macon-engine --lib --locked --
resource:: graphics::texture`. Trên mã chưa đổi (đối chứng), lệnh này cho 73 passed, 0 failed,
2 ignored. Chỗ đổi của đột biến cũ được viết lại theo mã r3 (cùng ý, khác dòng). Kết quả:
**35 KILLED, 1 COMPILE_ERROR (dự kiến), 2 SURVIVED (cả hai dự kiến, giải thích dưới), 3 không còn
áp dụng.**

| # | Chỗ đổi | Kết quả r3 | Test đỏ (trích) |
|---|---|---|---|
| M1 | `table.rs` `position`: bỏ so generation | KILLED | `reused_slot_…`, `forged_index_…`, `retired_reservation_yields_a_unique_dead_handle` |
| M2 | `table.rs` `remove`: không tăng generation | KILLED | `reused_slot_…`, `reserved_slots_fill_…`, hai mô hình |
| M3 | `table.rs` `bump_revision`: không ghi revision | KILLED | `revision_is_monotonic_…` + 4 test texture |
| M4 | `ledger.rs` `refund`: bỏ `reserved -= gpu` | KILLED | 12 test, gồm hai mô hình |
| M5 | `enter_releasing`: không trả hạn mức mềm | KILLED | 7 test, gồm `reference_model` |
| M6 | ứng viên thang: bỏ bộ lọc pin | KILLED | `pinned_and_gpu_busy_…`, `reference_model` |
| M7 | tầng 3 thất bại: không hoàn trả tầng 1 | KILLED | `tier3_refusal_…`, `one_request_fails_…`, `reference_model` |
| M8 | thứ tự thang: chỉ theo LRU | KILLED | `ladder_evicts_pool_…`, `reference_model` |
| M9 | ứng viên thang: bỏ điều kiện GPU đã xong | KILLED | `pinned_and_gpu_busy_…`, `reference_model` |
| M10 | nhân alpha: bỏ nhân `a` | KILLED | `premultiplied_texels_match_…` |
| M11 | `resolve`: `Failed` không tăng revision | KILLED | `failure_bumps_the_revision_…`, `create_and_update_results_…` |
| M12 | `update`: không tăng số cập nhật chờ | KILLED | 6 test, gồm mô hình kho |
| M13 | `create`: không trả CPU tạm | KILLED | `cpu_scratch_budget_…`, mô hình kho |
| M14 | `update_region`: cho vượt 1 pixel | KILLED | `update_region_must_lie_…`, `cpu_errors_leave_…` |
| M15 | `reserve`: bỏ kiểm trần cứng sau thang | KILLED | 11 test, gồm hai mô hình |
| M16 | thang: đuổi cả khi ứng viên không đủ | KILLED | `hopeless_request_…`, `reference_model` |
| M17 | (r1) bỏ ack ở `PendingEntry::freeable` | không áp dụng | mã đã bỏ ở r2; ý tương ứng là M25–M27 |
| M18 | `settled_status`: bỏ qua lỗi cập nhật | KILLED | 5 test, gồm mô hình kho |
| M19 | `resolve`: kết quả tạo chờ cập nhật xong mới áp | KILLED | 4 test, gồm mô hình kho |
| M20 | `update`: bỏ `reserve_revision` | KILLED | `exhausted_revision_counter_…`, `revision_saturation_…` |
| M21 | `create`: bỏ `reserve_revision` | KILLED | `exhausted_revision_counter_…` |
| M22, M23 | (r1) nhánh thế hệ device cũ ở `begin_release`/`confirm_released` | không áp dụng | nhánh đã bỏ cùng D18 ở r2 |
| M24 | phần thiếu: không tính khoản Releasing đã xong GPU | KILLED | `evicted_bytes_stay_…`, `reference_model` |
| M25 | huỷ bỏ ack: `begin_release` chuyển thẳng sang AwaitingGpu | KILLED | 7 test, gồm hai mô hình |
| M26 | đuổi bỏ ack | KILLED | 5 test, gồm `reference_model` |
| M27 | `maintain` trả cả khoản Releasing GPU đã xong | KILLED | 11 test, gồm hai mô hình |
| M28 | mất device trả mọi khoản Releasing | KILLED | `device_loss_does_not_skip_…`, hai mô hình |
| **M29** | **hoàn trả sau khi đối tượng tồn tại** (hành vi r2): `commit` không dùng ô dành trước, chèn mới; bảng đầy ⇒ hoàn trả grant | KILLED | `creation_result_commits_even_when_the_ledger_table_is_full`, hai mô hình |
| **M30** | **ô không dành trước**: `create` dành ô texture sau `make` | KILLED | `full_tables_and_make_failures_change_nothing`, mô hình kho |
| **M31** | **`commit` trả `Err`**: đổi kiểu thành `Result<ResourceId, Error>` có nhánh lỗi | COMPILE_ERROR (dự kiến) | `error[E0308]: mismatched types` ở 3 chỗ gọi. Kiểu trả về không có `Err` là chính rào chắn: muốn thêm đường lỗi phải sửa mọi chỗ gọi |
| **M32** | **bỏ tiêm lỗi**: tắt bảng đầy, callback muộn và đánh số submit lại trong cả hai mô hình, cùng lúc gắn M29 và M33; chỉ chạy hai mô hình | SURVIVED (dự kiến) | 5 passed. Chứng minh M29 và M33 bị giết **nhờ** tiêm lỗi: bỏ tiêm thì hai mô hình không còn thấy hai lỗi đó |
| M33 | `note_completed` bỏ qua thế hệ device (hành vi r2) | KILLED | `late_completion_from_a_lost_device_is_ignored`, hai mô hình |
| M34 | mất device không đặt lại tiến độ (hành vi r2) | KILLED | `device_loss_resets_completion_for_the_new_device`, hai mô hình |
| M35 | `find_releasing`: bỏ kiểm id sổ của phiếu | SURVIVED: **tương đương** | xem dưới |
| M36 | `Destroyed::release`: bỏ kiểm `accepts` trước khi thả phần GPU | KILLED | `destroy_and_release_with_the_wrong_ledger_stay_recoverable`, mô hình kho |
| M37 | `destroy`: thu hồi ô texture trước `begin_release` (thứ tự r2) | KILLED | cùng hai test trên |
| M38 | `cancel_reservation`: không bỏ ô mới ở cuối (bảng phình) | KILLED | `reserved_slots_fill_…` + 4 test texture |
| M39 | `create` lỗi: không trả ô texture đã dành | KILLED | 5 test, gồm mô hình kho |
| M40 | thả grant: không trả ô của sổ | KILLED | hai mô hình |
| M41 | `release_grant`: hoàn trả byte dù đối tượng đã tồn tại | KILLED | 8 test, gồm hai mô hình |

**M35 tương đương (đã kiểm bằng mã).** Sau khi bỏ phép so id sổ, `find_releasing` vẫn tìm bằng
`r.id == ticket.id`. `ResourceId` là `RawHandle` gồm cả `context` (id sổ, D24), và mọi khoản Releasing
của một sổ mang `context` của chính sổ đó. Phiếu của sổ khác vì thế không bao giờ khớp, và lỗi vẫn là
`InvalidHandle` với phiếu trả lại. Phép so giữ lại vì nó cho thông báo lỗi rõ hơn và không dựa vào
cách so `RawHandle`.

Với `reference_model`, tôi không tách xem lần đỏ đến từ phép so từng byte với mô hình hay từ bất biến
`used ≥ Σ đối tượng sống`; cả hai đều kiểm sau mỗi thao tác.

**r4: chạy lại M1–M41 trên mã r4 và thêm 9 đột biến mới (N1–N9).** Script tạm `wpt1_r4_mutants.py`
(không commit; viết từ script r3, chỗ đổi viết lại theo mã r4, cùng ý). Lệnh mỗi đột biến như r3.
Đối chứng: 80 passed, 0 failed, 2 ignored (lần chạy chính), 83 passed (lần chạy lại, sau khi thêm ba
test kiểm kê). Kết quả (47 đột biến): **43 KILLED, 1 COMPILE_ERROR (M31, dự kiến), 3 SURVIVED (M32, N7 dự kiến;
M35 tương đương như r3), M17/M22/M23 không áp dụng như r3.** Lần chạy chính có M29 và M32 lỗi biên
dịch vì chỗ đổi của script sai (mượn `grant` sau khi đã chuyển `grant.slot`); sửa script rồi chạy lại
M29, M32 cùng N5, N8 trên mã cuối.

| # | Chỗ đổi (r4) | Kết quả | Test đỏ (trích; số test) |
|---|---|---|---|
| M1–M16, M18–M21, M24 | như r3, chỗ mới | KILLED cả 21 | như r3; mô hình sở hữu giết thêm M2, M4, M6, M7, M13 |
| M25–M28 | bỏ ack (huỷ, đuổi, `maintain`, mất device) | KILLED cả 4 | 10, 6, 13, 4 test |
| M29 | `commit` không dùng ô dành trước (hành vi r2) | KILLED (lần chạy lại) | `creation_result_commits_even_when_the_ledger_table_is_full`, hai mô hình r3 |
| M30 | ô texture dành sau `make` | KILLED | `full_tables_and_make_failures_change_nothing`, mô hình kho |
| M31 | `HeldGrant::commit -> Result` có nhánh `Err` | COMPILE_ERROR (dự kiến) | `E0308` ở 3 chỗ gọi, như r3 |
| M32 | bỏ tiêm lỗi ở hai mô hình r3 + M29 + M33, chỉ chạy hai mô hình r3 | SURVIVED (dự kiến) | 5 passed: hai lỗi chỉ bị bắt nhờ tiêm lỗi |
| M33, M34 | tiến độ không theo thế hệ device | KILLED | 4 test mỗi cái, gồm mô hình sở hữu |
| M35 | bỏ so id sổ của phiếu | SURVIVED: tương đương | lý do như r3 (dưới) |
| M36–M38, M40, M41 | như r3 | KILLED | 3, 2, 7, 2, 9 test |
| M39 | `ReservedSlot::drop` không trả ô (mọi đường) | KILLED | 7 test, gồm `a_panic_in_make_…` |
| **N1** | hoàn trả ở nhánh kết quả tạo `DeviceLost` (lỗi r4 #1) | KILLED | `every_creation_failure_keeps_…`, `create_and_update_results_…`, mô hình kho r3, mô hình sở hữu |
| **N2** | `try_reserve` gọi bộ lọc khi giữ khoá (lỗi r4 #2) | KILLED | hai test deadlock (thang, tầng 3), mô hình sở hữu |
| **N3** | `trim_cache` gọi bộ lọc khi giữ khoá | KILLED | `…_does_not_deadlock_trim`, mô hình sở hữu |
| **N4** | `ReservedSlot` chỉ trả ô khi không panic (hành vi r3, lỗi r4 #4) | KILLED | `a_panic_in_make_…`, mô hình sở hữu |
| **N5** | `HeldGrant` có hoàn trả: mọi lỗi tạo hoàn trả (hành vi r3) | KILLED | 7 test, gồm `dropping_the_store_…` và cả ba mô hình |
| **N6** | `check_owner` không kiểm (lỗi r4 #3) | KILLED | `a_reservation_from_another_table_…` |
| **N7** | bỏ tiêm `DeviceLost` vào kết quả tạo ở hai mô hình texture + N1; chỉ chạy hai mô hình | SURVIVED (dự kiến) | 2 passed: N1 chỉ bị hai mô hình bắt **nhờ** tiêm `DeviceLost` (đúng lỗ của mô hình r3) |
| **N8** | `object_created` giữ thế hệ lúc cấp (D29) | KILLED | `an_object_created_after_device_loss_…`, `reference_model`, mô hình sở hữu |
| **N9** | bộ lọc không kiểm lại: mục không được hỏi (mới commit trong lúc bộ lọc chạy) coi như được đuổi | KILLED | chỉ mô hình sở hữu (không có ca cố định riêng) |

**r5: chạy lại cả 47 đột biến cũ (M1–M41, N1–N9) trên mã r5 và thêm 13 đột biến mới (R1–R10, cùng
R1M, R1L, R3M chạy R1/R3 chỉ với một mô hình).** Script tạm `wpt1_r5_mutants.py` (không commit; là
script r4 cộng các đột biến R; mọi chỗ đổi cũ còn khớp đúng một lần trên mã r5, kiểm bằng `--sites`).
Lệnh mỗi đột biến như r3. Đối chứng: 87 passed, 0 failed, 2 ignored. Kết quả (60 đột biến): **53
KILLED, 1 COMPILE_ERROR (M31, dự kiến), 6 SURVIVED: M32, N7 (dự kiến như r4), M35 (tương đương như r3),
N9 (thụt lùi, đã sửa, dưới), R1L (dưới).**

- **N9** sống ở lần chạy chính: ở r4 chỉ mô hình sở hữu bắt nó, và chỉ khi chuỗi ngẫu nhiên dựng được
  ca "bộ lọc commit một grant của chính cache rồi lời gọi cần đuổi tới mục đó". Chuỗi r5 khác (thêm
  thao tác) nên không còn ca đó. Thêm ca cố định `an_entry_committed_inside_the_filter_is_not_evicted_by_that_call`;
  chạy lại N9 trên mã cuối: **KILLED** (đối chứng 88 passed).
- **R1L** (R1 chỉ với mô hình của sổ) sống: chuỗi của mô hình đó không dựng được ca "cache có mục sống
  `≤` hạn mức `<` mục sống + grant mở, và có mục đuổi được" ở lúc cắt. R1 vẫn bị giết bởi mô hình sở
  hữu một mình (R1M, nhờ `check_l2c_cache_held` và `check_trim`) và bởi `trim_counts_open_grants_toward_the_quota`.
  Chưa chỉnh mô hình của sổ để dựng ca này (mục 6).

| # | Chỗ đổi (r5) | Kết quả | Test đỏ (trích; số test) |
|---|---|---|---|
| M1–M16, M18–M21, M24 | như r4 | KILLED cả 21 | như r4; test r5 giết thêm M5, M12, M15, M38, M39 (`creation_refused_after_eviction_…`, `trim_*`, `update_counter_…`) |
| M25–M30, M33, M34, M36–M41 | như r4 | KILLED cả 14 | 11, 7, 15, 5, 3, 2, 4, 4, 3, 2, 8, 8, 2, 9 test |
| M31 | `HeldGrant::commit -> Result` | COMPILE_ERROR (dự kiến) | `E0308` ở 3 chỗ gọi |
| M32, N7 | bỏ tiêm lỗi ở các mô hình kèm lỗi tương ứng | SURVIVED (dự kiến, như r4) | 5 passed, 2 passed |
| M35 | bỏ so id sổ của phiếu | SURVIVED: tương đương | như r3 |
| N1–N6, N8 | như r4 | KILLED cả 7 | 5, 3, 2, 2, 7, 1, 3 test |
| N9 | như r4 | SURVIVED lần chính; **KILLED** sau khi thêm ca cố định | `an_entry_committed_inside_the_filter_…` |
| **R1** | `trim_cache` so hạn mức chỉ với mục sống (lỗi r5 #1) | KILLED | `trim_counts_open_grants_toward_the_quota`, mô hình sở hữu |
| **R1M** | R1, chỉ chạy mô hình sở hữu | KILLED | mô hình sở hữu (bất biến tự động, không cần ca cố định) |
| **R1L** | R1, chỉ chạy mô hình của sổ | SURVIVED | 1 passed (trên) |
| **R2** | số liệu `held_cache` tính riêng, chỉ mục sống | KILLED | `reference_model`, hai test `trim_*`, mô hình sở hữu |
| **R3** | `set_budget` áp ngay, không hoãn | KILLED | `set_budget_is_deferred_until_applied`, `reference_model`, mô hình sở hữu |
| **R3M** | R3, chỉ chạy mô hình sở hữu | KILLED | mô hình sở hữu (`check_l2c_reserved_and_budget`, kiểm `set_budget` không đổi gì) |
| **R4** | thả grant hoàn trả tầng 3 gấp đôi (L2b trừ sai phần) | KILLED | `reference_model`, mô hình sở hữu |
| **R5** | thả grant không gỡ phần tầng 3 mở | KILLED | `reference_model`, mô hình sở hữu |
| **R6** | commit/giải phóng grant không gỡ phần tầng 3 mở (đếm đôi) | KILLED | 5 test, gồm ba test `trim_*` |
| **R7** | nợ cắt luôn 0 | KILLED | `trim_reports_open_grants_and_pins_…`, `reference_model`, mô hình sở hữu |
| **R8** | cắt không dừng ở hạn mức | KILLED | `reference_model`, hai test `trim_*` (mô hình sở hữu không đoán sổ đuổi bao nhiêu) |
| **R9** | `update` không kiểm bộ đếm trước `make` (lỗi r5 #3) | KILLED | `update_counter_at_its_limit_is_refused_before_make` |
| **R10** | `apply_budget` không áp | KILLED | `set_budget_is_deferred_until_applied`, `reference_model`, mô hình sở hữu |

**r6: chạy lại cả 60 đột biến cũ (M1–M41, N1–N9, R1–R10, R1M, R1L, R3M) trên mã r6 và thêm 11 đột
biến mới (S1–S5, U1–U3, F1–F3).** Script tạm `wpt1_r6_mutants.py` (không commit; nằm ngoài worktree;
là script r5 cộng các đột biến S/U/F; mọi chỗ đổi cũ còn khớp đúng một lần trên mã r6, kiểm bằng
`--sites`). Lệnh mỗi đột biến như r3; S/U như r3, F chạy thêm `memory::`. Đối chứng: 94 passed, 0
failed, 2 ignored. Lần chạy dùng mã của commit `13c029f` (trước khi thêm
`every_operation_on_a_destroyed_texture_changes_nothing`). Kết quả (71 đột biến): **64 KILLED, 2
COMPILE_ERROR (M31, U2: dự kiến, rào chắn kiểu), 5 SURVIVED: M32, N7 (dự kiến như r4), M35 (tương
đương như r3), R1L (như r5, mục 6), M37 (mới tương đương ở r6, dưới).** N9 bị giết ở lần chạy chính
(ca cố định của r5).

- **M37 tương đương từ r6 (đã kiểm bằng mã).** M37 đổi thứ tự của `destroy` về r2 (thu hồi ô texture
  trước `begin_release`). Ở r4–r5 nó bị giết vì `begin_release` của texture đã xác nhận có thể bị sổ
  sai từ chối sau khi ô đã mất. Từ r6, `check_ledger` chạy ở dòng đầu (D33), nên `begin_release` chỉ
  chạy với sổ của kho, nơi id của texture đã xác nhận luôn sống: chỉ `destroy` gỡ nó, và texture
  (`AppTexture`, `Explicit`) không bao giờ bị đuổi. `begin_release` không còn lỗi được, nên thứ tự
  không quan sát được. Thứ tự r4 giữ lại (sai về phía an toàn nếu sau này có đường lỗi mới).
- **F1 chỉ bị một test cố định giết** (`the_filter_is_called_only_when_an_eviction_may_be_needed`):
  không mô hình nào đếm số lần gọi bộ lọc khi đủ chỗ (gọi thừa không đổi byte nào). Mô hình sở hữu
  kiểm bộ lọc tái nhập, không kiểm "không gọi khi không cần".

| # | Chỗ đổi (r6) | Kết quả | Test đỏ (trích; số test) |
|---|---|---|---|
| M1–M16, M18–M21, M24 | như r5 | KILLED cả 21 | 3, 5, 8, 12, 14, 3, 4, 2, 2, 1, 2, 8, 3, 2, 14, 2, 5, 4, 2, 1, 2 test |
| M25–M30, M33, M34, M36, M38–M41 | như r5 | KILLED cả 13 | 11, 7, 15, 5, 3, 2, 4, 4, 3, 8, 8, 2, 9 test |
| M31 | `HeldGrant::commit -> Result` | COMPILE_ERROR (dự kiến) | `E0308` ở 3 chỗ gọi |
| M32, N7 | bỏ tiêm lỗi ở các mô hình kèm lỗi tương ứng | SURVIVED (dự kiến, như r4) | 5 passed, 2 passed |
| M35 | bỏ so id sổ của phiếu | SURVIVED: tương đương | như r3 |
| M37 | `destroy` thu hồi ô trước `begin_release` | SURVIVED: **tương đương từ r6** | trên |
| N1–N6, N8, N9 | như r5 | KILLED cả 8 | 5, 3, 3, 2, 7, 1, 3, 2 test |
| R1–R10, R1M, R3M | như r5 | KILLED cả 12 | 2, 4, 3, 3, 2, 6, 4, 3, 1, 3; R1M 1, R3M 1 |
| R1L | R1, chỉ mô hình của sổ | SURVIVED (như r5) | 1 passed |
| **S1** | `destroy` không kiểm danh tính sổ (`Pending` bỏ qua sổ, giải phóng ở sổ gốc; lỗi r6 #2) | KILLED | `destroy_with_the_wrong_ledger_changes_nothing_in_every_state`, hai mô hình kho (3) |
| **S2** | `destroy` chỉ kiểm danh tính sổ khi texture đã xác nhận (không kiểm ở `Pending`) | KILLED | cùng 3 test |
| **S3** | `update` không kiểm danh tính sổ (dùng sổ sai; lỗi r6 #3) | KILLED | `update_with_the_wrong_ledger_changes_nothing`, hai mô hình kho (3) |
| **S4** | `create` không kiểm danh tính sổ | KILLED | `create_with_the_wrong_ledger_changes_nothing`, hai mô hình kho (3) |
| **S5** | `check_ledger` luôn `Ok` (mọi đường) | KILLED | 5 test |
| **U1** | revision tăng **sau** `apply` (phần GPU lỗi sau khi đã chạm `G` thì revision không tăng; lỗi r6 #1 trong cấu trúc mới) | KILLED | `update_changes_the_content_if_and_only_if_the_revision_moves`, hai mô hình kho (3) |
| **U2** | giai đoạn có thể lỗi nhận `&mut G` (hợp đồng r5) | COMPILE_ERROR (dự kiến) | `E0593` ở mọi chỗ gọi: kiểu hai giai đoạn là rào chắn |
| **U3** | `update` tăng revision mà không ghi (bỏ `apply`) | KILLED | cùng 3 test như U1 (chiều "revision tăng ⇒ nội dung đổi") |
| **F1** | bộ lọc luôn được hỏi cho yêu cầu Giữ lại có `gpu > 0` (hành vi r5, lỗi r6 #4) | KILLED | `the_filter_is_called_only_when_an_eviction_may_be_needed` (1, trên) |
| **F2** | phép đo trước chỉ so `held_cache_bytes + gpu` với hạn mức của cache (bỏ trần của loại) | KILLED | `the_filter_is_asked_when_only_the_kind_limit_is_short` (1) |
| **F3** | `would_grant` luôn `true` (bộ lọc không bao giờ được hỏi cho tầng 3) | KILLED | 6 test, gồm `would_grant_agrees_…`, `reference_model` |

**r7: chạy lại các đột biến cũ còn liên quan trên mã r7 và thêm 2 đột biến mới (T1, T2).** Script
tạm `wpt1_r7_mutants.py` (không commit; nằm ngoài worktree, chép vào gốc repo chỉ trong lúc
`remote-check.sh` đóng gói rồi xoá ngay): script r6 **trừ 10 đột biến chỉ phục vụ đường cập nhật**,
loại khỏi danh sách vì mã của chúng không còn (chuyển WP-T2): M12 (`updates += 1`), M14
(`update_region`), M18 (lỗi cập nhật trong trạng thái), M19 (kết quả tạo chờ cập nhật), M20
(`reserve_revision` của `update`), R9 (bộ đếm cập nhật chờ), S3 (sổ của `update`), U1, U2, U3 (hai
giai đoạn). Chỗ đổi của N1, N5, M31 (dòng commit trong `resolve`) và N7 (mảng lỗi của mô hình kho)
viết lại theo mã r7, cùng ý; mọi chỗ đổi khớp đúng một lần (`--sites`). Lệnh mỗi đột biến như r6.
Đối chứng: 88 passed, 0 failed, 2 ignored (95 của mã r6 cuối trừ 7 test xoá). Kết quả (63 đột biến):
**57 KILLED, 1 COMPILE_ERROR (M31, dự kiến), 5 SURVIVED: M32, N7 (dự kiến như r4), M35 (tương đương
như r3), M37 (tương đương từ r6), R1L (như r5, mục 6)**: đúng tập sống của r6, không đột biến nào
đổi kết cục.

| # | Chỗ đổi (r7) | Kết quả | Số test đỏ |
|---|---|---|---|
| M1–M11, M13, M15, M16, M21, M24 | như r6 | KILLED cả 16 | M1 3, M2 5, M3 2, M4 12, M5 14, M6 3, M7 4, M8 2, M9 2, M10 1, M11 2, M13 3, M15 14, M16 2, M21 1, M24 2 |
| M25–M30, M33, M34, M36, M38–M41 | như r6 | KILLED cả 13 | 11, 7, 15, 5, 3, 2, 3, 4, 3, 8, 8, 2, 9 |
| M31 | `HeldGrant::commit -> Result` | COMPILE_ERROR (dự kiến) | `E0308` ở 3 chỗ gọi |
| M32, N7 | bỏ tiêm lỗi ở các mô hình kèm lỗi tương ứng | SURVIVED (dự kiến, như r4) | 5 passed, 2 passed |
| M35 | bỏ so id sổ của phiếu | SURVIVED: tương đương | như r3 |
| M37 | `destroy` thu hồi ô trước `begin_release` | SURVIVED: tương đương từ r6 | như r6 |
| N1–N6, N8, N9 | như r6 (N1, N5: chỗ commit mới) | KILLED cả 8 | 5, 3, 3, 2, 7, 1, 3, 2 |
| R1–R8, R10, R1M, R3M | như r6 | KILLED cả 11 | R1 2, R2 4, R3 3, R4 3, R5 2, R6 6, R7 4, R8 3, R10 3, R1M 1, R3M 1 |
| R1L | R1, chỉ mô hình của sổ | SURVIVED (như r5) | 1 passed |
| S1, S2, S4, S5 | như r6 | KILLED cả 4 | 3, 3, 3, 4 |
| F1–F3 | như r6 | KILLED cả 3 | 1, 1, 6 |
| **T1** | `TextureEntry::status` bỏ lỗi tạo (texture tạo lỗi báo `Ready`) | KILLED | 5 (`every_creation_failure_keeps_…`, `every_creation_result_settles_once_…`, `failure_bumps_the_revision_…`, `revision_saturation_…`, …) |
| **T2** | `resolve` bỏ guard `Pending` (áp lại kết quả cho texture đã có kết quả) | KILLED | 5 (gồm `accepted_then_ready_…`, `every_creation_result_settles_once_…`, mô hình sở hữu) |

Đột biến **tương đương** (không thể giết, đã kiểm bằng lập luận): bỏ nhánh `α = 255` hoặc `α = 0`
của `premultiply`. Nhánh chung cho cùng kết quả: `(L·255 + 127) / 255 = L` và
`encode[decode[c]] = c`; với `α = 0` thì mọi kênh bằng 0. Hai nhánh đó chỉ là đường tắt.

## 5. Ngân sách và số đo

Máy: home1, một máy Linux dùng chung, Intel Xeon E5-2660 v4 @ 2,00 GHz (28 luồng, `nice -n 10`),
rustc 1.100.1, `--release`. Đây **không** phải máy tham chiếu của ADR (Ryzen 7 5700X). Số chỉ để so
bậc. Số đo có từ r0; r1 và r2 không đổi bảng tay cầm hay nhân alpha nên không đo lại.

**Tra cứu handle O(1).** `get` = so `context`, lấy `slots[index]`, so `generation`; không vòng lặp,
không cấp phát. Đo bằng `resource::table::tests::lookup_timing` (`#[ignore]`): 101 lượt, mỗi lượt
100.000 lần `get` theo thứ tự giả ngẫu nhiên cố định.

| Mục sống | p50 cho 100.000 lần tra (lượt 1 / lượt 2) | ns mỗi lần tra (p50) | p95 |
|---|---|---|---|
| 1.000 | 0,831 ms / 0,694 ms | 8,3 / 6,9 | 0,860 / 0,704 ms |
| 100.000 | 1,789 ms / 1,610 ms | 17,9 / 16,1 | 1,820 / 1,625 ms |

Hai lượt là hai lần chạy trên home1 cùng ngày, cùng mã bảng (giữa hai lần chỉ đổi phần nhân alpha). Bảng
100.000 mục (vài MiB) không vừa cache L2, nên mỗi lần tra chậm gấp khoảng 2 do bộ nhớ. Số việc mỗi
lần tra không đổi theo số mục.

**1.000 vòng tạo/huỷ không rò (L3):** đạt. Sổ về `used = held = reserved = cpu = pending = 0`,
`MemoryLedger` về 0, bảng dùng ≤ 2 ô (sổ) và ≤ 1 ô (kho texture).

**Nhân alpha (thông tin cho WP-T2, không phải ngân sách của WP-T1):** đo bằng
`graphics::texture::tests::premultiply_report` (`#[ignore]`), ảnh 1024² không đục, 21 lượt, gồm cả
cấp 4 MiB bộ đệm tạm.

| Bản | p50 | max |
|---|---|---|
| Đầu (tra bảng trong vòng lặp, `extend_from_slice`) | 12,04 ms | 14,05 ms |
| Sau F11 | 7,52 ms | 12,51 ms |

Mục tiêu của WP-T2 là tạo cộng tải 1024² không đục ≤ 4 ms p95 trên máy tham chiếu. Riêng phần CPU
đo ở home1 đã gấp gần 2 lần con số đó. Tôi chưa đo trên Ryzen 5700X. **Đây là rủi ro thật cho ngân
sách của WP-T2.** Hướng giảm: bỏ lượt quét `scratch_bytes` thứ hai, dùng lại bộ đệm tạm giữa các lần
tải, chia băng theo hàng. Việc chọn hướng thuộc WP-T2 vì cần số đo trên máy tham chiếu.

**Sai số V2 thật:** tối đa 1/255; 255 trên 65.536 cặp `(c, a)` lệch 1 so với tham chiếu `f64`. Khứ
hồi 8 bit bằng tuyệt đối ở mọi mã.

## 6. Chưa làm, chưa kiểm

- Chưa nối vào `Gpu`/`OffscreenRenderer`/`Context`: kho texture trong `Gpu`, `gpu_bytes_held` qua sổ,
  `Accounting::headroom`/`viewport_fits` thành phép kiểm trên sổ, đăng ký atlas và ước tính surface
  vào sổ, kiểm health trước thao tác, error scope ⇒ `resolve`, gọi `Destroyed::release` và nộp phiếu
  của `take_evictions` (WP-T2). Trường mới của `ResourceStats`/`Diagnostics` (`textures`,
  `texture_bytes`, `pending_release_bytes`, `images_skipped`) chưa thêm vì WP này giữ 0 thay đổi
  `pub` (WP-T2/T3).
- QĐ-14 (`FramePins`, PL1, đếm nợ `pinned_over_quota_bytes` vào `FrameStats`, trả nợ ngay khi pin
  nhả) và chuyển mục pool `Frame → Retained` cuối khung (đặt trước tầng 3 cho mục rảnh) thuộc WP-RT1.
  Đường đuổi đã nhận `&dyn Evictable`; r5: `trim_cache` đã báo nợ (`TrimOutcome::pinned_over_quota`,
  D30), chưa ai đếm hay hẹn trả nó.
- **Tầng 2 thuộc G2.5 sau khi M-4 được duyệt** (D4). Bảo trì tự hẹn lại (M-9) và cận thời điểm VRAM
  thật được trả (M-3) chưa cài; phương án lùi khi M-3 bị bác chưa cài.
- Quy tắc "revision bão hoà là luôn không hợp lệ" ở phía cache lớp và damage chưa có người dùng
  (WP-RT1, WP-T3) (2.2).
- ADR 0015 đã sửa trong PR này (sửa 6, chỉ ba chỗ lệch D15, D20, D21 và chữ ký 4.1; mục 3.5; sửa 7
  ở r4: QĐ-4 gạch `ResourceGrant`/L2b và 4.1 phần `resource/`; mục 3.7; sửa 8 ở r5: 1.6 bước 3–5
  và đường dẫn `resource/mod.rs`; mục 3.9; sửa 9 ở r6: mục 3.11; sửa 10 ở r7: `ResourceTable::new(context: u64)`, mục 3.13; sửa 11: nợ do grant mở trong QĐ-14 theo quyết định của chủ dự án cho issue #109; sửa 12: câu mất device của QĐ-5, issue #112; mục 3.14). Chủ dự án cần duyệt sửa 6–12 cùng PR.
- Phiếu bị bỏ mà không nộp thì byte nằm lại trong sổ mãi (đếm thừa). Chưa có cảnh báo debug cho
  trường hợp này.
- r4 đổi hành vi (D25): texture tạo lỗi (OOM, validation, mất device) giữ byte tới khi ứng dụng huỷ
  và chủ thả. Chưa kiểm wgpu thật cấp bộ nhớ thế nào khi tạo lỗi hay khi mất device; chính sách
  không dựa vào điều đó. Nếu chủ dự án muốn hoàn trả ngay cho OOM/validation (lỗi "chứng minh" không
  cấp), cần một đường có kiểu riêng mà r4 cố ý không có (PM yêu cầu `HeldGrant` không hoàn trả).
- Hợp đồng của `make` (trả `Err` hoặc panic thì không để lại đối tượng GPU nào; đối tượng tạo rồi bỏ
  trong `make` phải chưa được submit) là giả định, không kiểm được ở WP này: tiêu chí (d) của WP-T2
  (mục 8).
- r7: cập nhật texture chuyển WP-T2 (đầu tệp, mục 8). Các rủi ro r6 (bản sao tay cầm GPU ngoài kho,
  `apply` panic sau khi ghi, kết quả GPU của một `apply` đã panic) không còn mã nào ở WP-T1; chúng
  thành tiêu chí (a)–(c) của WP-T2.
- r6 (D33): danh tính sổ gắn ở mức kho. Chưa có người gọi ngoài test dựng kho (WP-T2); `Gpu` dựng
  lại sổ khi dựng lại device thì phải dựng lại cả kho.
- Mô hình sở hữu không đoán sổ đuổi mục nào; thứ tự thang và LRU do mô hình r3 so từng byte. r5:
  mô hình của sổ không dựng được ca R1 (R1L sống, mục 4.3); ca đó do mô hình sở hữu và
  `trim_counts_open_grants_toward_the_quota` giữ. Nợ do grant mở (D30) chủ dự án đã duyệt
  2026-12-14 (issue #109) và đã vào chữ của QĐ-14 (sửa 11).
- Chưa có test cố định dựng đúng ca "hạn mức giảm khi còn grant mở, rồi `try_reserve` cho cache đang
  nợ". Câu `try_reserve` của QĐ-14 (sửa 11) được giữ bởi cơ chế chung (phần thiếu tính trên `held`
  L2c: `one_request_fails_after_eviction_while_other_grants_stay_open`) và bởi các bước ngẫu nhiên
  của mô hình sở hữu (hạ hạn mức rồi cắt, xen với cấp), không bởi một ca riêng.
- Câu "thao tác ⇒ `Error::Device`" của QĐ-5 (K7 của ADR 0013) chưa có mã ở WP-T1: kiểm health trước
  thao tác thuộc WP-T2. Phần WP-T1 giữ: huỷ sau mất device là `Ok` và byte ở lại sổ tới khi chủ thả.
- Ba bước sau khi đối tượng GPU tồn tại vẫn có kiểu `Result` nhưng không thể lỗi (bảng 3.4, đoạn cuối;
  r3 gọi là P12, P16, P18): tay cầm hay phiếu vừa kiểm trong cùng lời gọi có `&mut`. Không có test tiêm lỗi cho
  chúng vì không dựng được trạng thái đó qua API; nếu xảy ra thì sai về phía đếm thừa.
- `upload_pixels` (P8) không được tiêm lỗi: đó là cấp phát thật. Đường lỗi giống P9 (`make` lỗi), đã
  tiêm.
- `fixed_scene_stats_are_pinned` (`tests/resource_snapshot.rs`) đỏ trên home1 ở lệnh cổng
  `--skip offscreen_`, ở r0, r1 và r2. Brief `e-d1.md` của PM ghi nó đỏ sẵn trên Linux/lavapipe, kể
  cả trên `main`. Tôi **không** tự chạy trên `main` để xác nhận. Lệnh cổng của PM (`--skip
  fixed_scene_stats_are_pinned`) không có test nào đỏ.
- Số đo chỉ có trên home1 (không phải máy tham chiếu), chỉ có bản release.
- Không chạy GPU, cửa sổ hay golden: WP này không đụng đường vẽ.

## 7. Lệnh đã chạy

Cục bộ: chỉ `cargo fmt --all`, `python tools/generate_codemap.py` và
`python tools/generate_codemap.py --check` ("CODEMAP: khớp mã").

Mọi lệnh cargo khác chạy trên home1. Một script của PM đồng bộ worktree sang đó rồi chạy lệnh ở gốc
repo; script này nằm ngoài repo (**phụ thuộc môi trường ngoài repo**). Các lệnh dưới đây chạy được
như nhau ở gốc repo trên bất kỳ máy Linux nào có toolchain của repo.

Cục bộ ở r3 còn chạy `python -m unittest discover -s tools -p "test_*.py"` (126 test, OK).

r7 (cục bộ: `git merge origin/main` (sạch, chỉ ADR 0017/0019), `cargo fmt --all`, `python
tools/generate_codemap.py` rồi `--check` ("CODEMAP: khớp mã"), `python tools/check_user_docs.py`
("check_user_docs: OK")). Trên home1, mã của commit "Move texture update out of WP-T1":

```sh
cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings \
  && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked \
  && cargo test --workspace --locked -- --skip fixed_scene_stats_are_pinned \
  && python3 tools/check_boundaries.py
# REMOTE_EXIT=0: 37 dòng "test result", cả 37 "ok" (lib 629 passed, 7 ignored: r6 636 trừ 7 test
# xoá); chỉ cảnh báo sẵn "unused workspace dependency"; check_boundaries: "Ranh giới kiến trúc: OK".
# Gồm ownership_model_with_fault_injection_and_reentrant_filters (7 seed × 3.000 bước) và
# texture_reference_model_with_fault_injection (4 seed × 3.000 bước), cả hai không còn thao tác cập nhật.
python3 wpt1_r7_mutants.py   # script tạm, ngoài worktree: 63 đột biến (mục 4.3)
```

r6 (cục bộ: `cargo fmt --all`, `python tools/generate_codemap.py` rồi `--check` ("CODEMAP: khớp
mã")). Trên home1:

```sh
# Test tái hiện, viết trước khi sửa, trên mã r5 (f723761): 4 failed, 2 passed (mục 3.10).
cargo test -p macon-engine --lib --locked -- r6_repro the_filter_is
cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings \
  && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked \
  && cargo test --workspace --locked -- --skip fixed_scene_stats_are_pinned \
  && python3 tools/check_boundaries.py
# REMOTE_EXIT=0: 37 dòng "test result", cả 37 "ok" (lib 636 passed, 7 ignored); doc-test 41 passed;
# chỉ cảnh báo sẵn "unused workspace dependency"; check_boundaries: "Ranh giới kiến trúc: OK".
cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings \
  && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked \
  && cargo test --workspace --locked -- --skip offscreen_ 2>&1 | grep -E "^test result|FAILED|panicked|^error" \
  && python3 tools/check_boundaries.py
# Lib 625 passed (11 offscreen_ lọc), các tệp tích hợp trước resource_snapshot xanh;
# fixed_scene_stats_are_pinned đỏ như r0–r5 (mục 6), cargo dừng ở tệp đó.
python3 wpt1_r6_mutants.py   # script tạm, ngoài worktree: 71 đột biến (mục 4.3)
```

r5 (cục bộ: `cargo fmt --all`, `python tools/generate_codemap.py` rồi `--check` ("CODEMAP: khớp mã"),
`python -m unittest discover -s tools -p "test_*.py"` (134 test, OK), `python tools/check_boundaries.py`
(OK)). Trên home1:

```sh
# Test tái hiện, viết trước khi sửa, trên mã r4: 3 failed (mục 3.8; một do lỗi của chính test).
cargo test -p macon-engine --lib --locked -- trim_counts_open_grants_toward_the_quota \
  update_counter_at_its_limit creation_refused_after_eviction
cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings \
  && cargo test -p macon-engine --lib --locked -- resource:: graphics::texture   # 87 passed, 2 ignored
cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings \
  && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked \
  && cargo test --workspace --locked -- --skip fixed_scene_stats_are_pinned \
  && python3 tools/check_boundaries.py
# REMOTE_EXIT=0: 37 dòng "test result", cả 37 "ok" (lib 584 passed, 6 ignored). check_boundaries: OK.
# Chạy lại trên mã cuối (sau ca cố định N9): REMOTE_EXIT=0, 37/37 "ok", lib 585 passed, 6 ignored,
# doctest 17 passed, check_boundaries: OK.
python3 wpt1_r5_mutants.py           # script tạm: mục 4.3 (60 đột biến)
cargo clippy --workspace --all-targets --locked -- -D warnings && python3 wpt1_r5_mutants.py N9 R1L
# đối chứng 88 passed; N9 KILLED, R1L SURVIVED
```

r4 (cục bộ: `cargo fmt --all`, `python tools/generate_codemap.py` rồi `--check` ("CODEMAP: khớp mã"),
`python -m unittest discover -s tools -p "test_*.py"` (126 test, OK)). Trên home1:

```sh
# Test tái hiện, viết trước khi sửa, trên mã r3: 6 failed (3 deadlock hết 20 s; mục 3.6).
cargo test -p macon-engine --lib --locked -- a_reservation_from_another_table eviction_filter_that_drops \
  every_creation_failure_keeps a_panic_in_make
cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings \
  && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked \
  && cargo test --workspace --locked -- --skip offscreen_ 2>&1 | grep -E "^test result|FAILED|panicked|^error" \
  && python3 tools/check_boundaries.py
# fmt, clippy, doc xanh (chỉ cảnh báo sẵn "unused workspace dependency"). Lib: 578 passed, 0 failed,
# 6 ignored. fixed_scene_stats_are_pinned đỏ như r0–r3 (mục 6). check_boundaries: OK.
cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings \
  && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked \
  && cargo test --workspace --locked -- --skip fixed_scene_stats_are_pinned \
  && python3 tools/check_boundaries.py
# REMOTE_EXIT=0: 37 dòng "test result", cả 37 "ok". check_boundaries: OK.
cargo test -p macon-engine --lib --locked -- resource:: graphics::texture   # 83 passed, 0 failed, 2 ignored
python3 wpt1_r4_mutants.py   # script tạm: mục 4.3
```

r3, `REMOTE_EXIT=0` cho cả hai lệnh cổng:

```sh
cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings \
  && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked \
  && cargo test --workspace --locked -- --skip offscreen_ 2>&1 | grep -E "^test result|FAILED|panicked|^error" \
  && python3 tools/check_boundaries.py
# fmt, clippy, doc: xanh (chỉ có cảnh báo sẵn "unused workspace dependency macon-engine" ở
# Cargo.toml, không thuộc WP này). Lib: 568 passed, 0 failed, 6 ignored. Các tệp test tích hợp
# trước resource_snapshot xanh; fixed_scene_stats_are_pinned đỏ như r0–r2 (mục 6).
# check_boundaries: "Ranh giới kiến trúc: OK".
cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings \
  && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked \
  && cargo test --workspace --locked -- --skip fixed_scene_stats_are_pinned \
  && python3 tools/check_boundaries.py
# 37 dòng "test result", cả 37 "ok", không có FAILED hay panicked. Lib 570 passed (gồm test
# offscreen_), doctest 17 passed. check_boundaries: OK.
cargo test -p macon-engine --lib --locked -- resource:: graphics::texture   # 73 passed, 0 failed, 2 ignored
python3 wpt1_r3_mutants.py   # script tạm: 35 KILLED, 1 COMPILE_ERROR, 2 SURVIVED (mục 4.3)
```

r2, `REMOTE_EXIT=0` cho cả hai lệnh cổng:

```sh
cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings \
  && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked \
  && cargo test --workspace --locked -- --skip offscreen_ 2>&1 | grep -E "^test result|FAILED|panicked|^error" \
  && python3 tools/check_boundaries.py
# fmt, clippy, doc: xanh. Lib: 558 passed, 0 failed, 6 ignored. Các tệp test tích hợp trước
# resource_snapshot xanh; fixed_scene_stats_are_pinned đỏ (mục 6) nên cargo dừng ở tệp đó.
# check_boundaries: "Ranh giới kiến trúc: OK".
cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings \
  && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked \
  && cargo test --workspace --locked -- --skip fixed_scene_stats_are_pinned \
  && python3 tools/check_boundaries.py
# 37 dòng "test result", không có FAILED hay panicked. Lib 560 passed (gồm test offscreen_),
# doctest 17 passed. check_boundaries: OK.
cargo test -p macon-engine --lib --locked -- resource:: graphics::texture   # 63 passed, 0 failed
python3 wpt1_r2_mutants.py                  # script tạm: 4/4 KILLED (M25–M28)
```

r0 và r1 (lịch sử): cùng lệnh cổng, xanh trừ `fixed_scene_stats_are_pinned`; lib 552 passed (r0);
16/16 và 8/8 đột biến bị giết; số đo bằng
`cargo test --release -p macon-engine --lib --locked -- --ignored --nocapture lookup_timing premultiply_report`.

## 8. Chuyển sang WP-T2 (quyết định của chủ dự án 2026-12-14)

Phạm vi chuyển: đúng danh sách "KHÔNG thuộc WP-T1" ở đầu tệp. Điểm khởi đầu nếu WP-T2 muốn dùng lại:
mã và test của đường cập nhật ở commit r6 `a220324` (`Textures::update`, `TextureOp`, D31, D32, các
test liệt kê ở mục 3.12), kèm các rủi ro dưới đây mà mã đó **chưa** đáp ứng.

**Tiêu chí nghiệm thu của WP-T2** (rút từ Codex wp-t1-r4 tới r7; mỗi tiêu chí phải có test, hoặc
rào chắn kiểu có đột biến `COMPILE_ERROR` chứng minh):

- **(a) Kết quả GPU gắn với từng thao tác, không chỉ bộ đếm.** Mỗi cập nhật nhận một định danh riêng
  **trước** khi có thể chạm GPU; `resolve` nhận định danh đó, không nhận loại thao tác. Một `apply`
  panic sau khi đã ghi GPU vẫn được theo dõi (hoặc bị đánh dấu "kết quả bỏ" có chủ đích) để kết quả
  GPU của nó không bao giờ bị tính cho cập nhật khác (R7-1). Test bắt buộc, đúng kịch bản Codex r7:
  cập nhật A đang chờ; B ghi rồi panic; kết quả của B tới trước; A báo lỗi ⇒ trạng thái cuối
  `Failed` theo lỗi của A, không có `Ready` sớm, không mất lỗi của A. Mô hình ngẫu nhiên phải tiêm
  `apply` panic xen giữa các cập nhật đang chờ và kết quả tới theo mọi thứ tự.
- **(b) `prepare` không nhận `&mut G` và không giữ bản sao tay cầm GPU.** Giai đoạn có thể lỗi không
  có đường nào đổi nội dung texture: không nhận phần GPU theo kiểu (đột biến U2 của r6 phải vẫn là
  `COMPILE_ERROR`), và không bắt bản sao tay cầm (`wgpu::Texture` là `Clone`) giữ ngoài kho. Kiểu
  không chặn được bản sao: WP-T2 phải có cách kiểm ghi lại được (test hoặc lint, hoặc rà soát có
  ghi trong `changes/`). Hợp đồng lỗi viết đúng mã: lỗi ⇒ `Err` với nội dung, trạng thái và revision
  không đổi; panic tiếp tục unwind (không biến thành `Err`), trạng thái sau unwind được mô tả và có
  test (R7-3).
- **(c) Nội dung quan sát được của G đổi ⇔ revision tăng ⇔ damage ghi nhận** (ADR 0015 QĐ-13). Kiểm
  sau **mọi** cập nhật ở mọi kết cục (`Ok`, `Err`, panic ở từng giai đoạn) và mọi trạng thái
  (`Pending`, `Ready`, `Failed`, đã huỷ), trong ca cố định và trong mô hình ngẫu nhiên; chiều
  "revision tăng ⇒ damage" kiểm ở chỗ damage thật được ghi (nơi WP-T2/WP-RT1/WP-T3 nối revision vào
  damage), không chỉ ở revision. Revision bão hoà vẫn là "luôn không hợp lệ" (2.2).
- **(d) Hợp đồng của `make`.** `make` thật trả `Err` hoặc panic thì không còn đối tượng GPU nào, và
  đối tượng tạo dở chưa được submit; kết quả GPU của lần tạo tới qua error scope của chính lần tạo.
  Test với `make` thật ở cổng GPU (`MACON_REQUIRE_GPU=1`), gồm lỗi OOM/validation tiêm được.

Yêu cầu khác của đường cập nhật đã có ở WP-T1 r1–r6, phải giữ ở WP-T2: lỗi CPU không bao giờ tới sau
lúc chạm GPU (D17: revision cạn và bộ đếm cập nhật chờ đầy bị từ chối đồng bộ trước GPU, không quấn,
D31); CPU tạm của cập nhật lấy từ **sổ của kho**, sổ sai ⇒ `InvalidHandle` trước mọi việc, ở mọi
trạng thái và cả ảnh đục (D33); grant CPU tạm của cập nhật được hoàn trả ở mọi kết cục, kể cả panic
(L2a, L2e); texture `Failed` không cập nhật được (D8, đề xuất); vùng cập nhật kiểm bằng
`checked_add`, kích thước khác 0.

**Rủi ro cho WP-T2.** Vòng 4–7 của WP-T1 cho thấy hợp đồng này bị tìm lỗi theo từng khía cạnh khi
chỉ được viết trong tài liệu. Kiểm kê 3.4b nên được làm lại cho đường cập nhật **trước** khi viết mã
(thao tác × trạng thái × sổ × kết cục của từng giai đoạn × thứ tự kết quả), và mỗi ô có test hoặc
lý do bất khả thi theo kiểu.
