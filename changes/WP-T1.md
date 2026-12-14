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

## 1. Nội dung

| Tệp | Nội dung |
|---|---|
| `resource/mod.rs` | Đổi tên từ `resource.rs` (quy ước `foo/mod.rs` của repo; công cụ CODEMAP chỉ quét kiểu này). Nội dung cũ giữ nguyên, thêm `mod table`, `mod ledger` |
| `resource/table.rs` | `ResourceTable<T>` (từ `ImageTable`, **bỏ** `max_bytes`), `RawHandle`, `next_renderer_id`, `Removed<T>`, `SATURATED_REVISION`; `content_revision` là bộ đếm 64 bit chung của bảng, bão hoà khi cạn (D20) |
| `resource/ledger.rs` | `ResourceLedger` (tầng 1 và 3), `ResourceGrant` RAII, `ReserveRequest`, `Refusal`, `ResourceKind`, `Retention`, `EngineCache`, `Evictable`/`NoPins`, `Eviction`, `ReleaseTicket`, `LedgerSnapshot`; vòng đời giải phóng Live → Releasing → AwaitingGpu → Freed (D19) |
| `graphics/texture.rs` | `TextureHandle`, `TextureStatus`, `TextureFailure`, `TextureInfo`, `PixelRegion`; `texture_bytes`, `update_region`; nhân alpha CPU; kho `Textures<G>` với bảng trạng thái của ADR 0013 QĐ-5; `Destroyed<G>` với `release` (thả phần GPU rồi nộp phiếu) |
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
| D5 (r2) | `ResourceGrant::commit() -> Result<ResourceId, Error>`; chỉ lỗi khi bảng của sổ hết ô (hơn 4 tỉ mục sống), khi đó grant được hoàn trả | Cần id để giải phóng sau này. Từ r2, commit sau mất device **thành công**: đối tượng có thật và chủ giữ nó, nên byte phải được tính (D21). r1 trả `Error::Device` và hoàn trả, tức làm mất byte của một đối tượng còn sống |
| D6 (r2) | `begin_release(id, last_submit) -> Result<ReleaseTicket, Error>` theo `ResourceId`, không theo `(kind, bytes)` như ADR 0015 4.1 | Thả hai lần thành `InvalidHandle`; L2c đối chiếu được tới từng mục; phiếu ràng buộc khoản chờ với chủ (D19) |
| D7 | `ResourceTable::remove` trả `Removed { value, revision }` | QĐ-13 coi huỷ là một lần đổi nội dung (+1), nên revision của lần huỷ phải tới được bên ghi damage |
| D8 | `update` trên texture `Failed` ⇒ `Error::InvalidHandle` và không đổi gì | ADR 0013 chỉ nói "`Failed` sau cập nhật nghĩa là nội dung không còn bảo đảm: ứng dụng nên huỷ". Coi `Failed` là trạng thái cuối, tránh phải định nghĩa `Failed → Pending` |
| D9 (r2) | Huỷ texture đang `Pending` (chưa có kết quả tạo) gọi `ResourceGrant::release(last_submit)`: commit rồi rời Live qua cùng hàm giải phóng, trong một lần khoá, trả phiếu | Nếu chỉ thả grant, byte biến khỏi `used` ngay trong khi GPU có thể đã cấp bộ nhớ (F6). r1 làm `commit` rồi `begin_release` ở hai lời gọi; r2 gộp vào một hàm của sổ và đi qua vòng đời D19 |
| D10 | CPU tạm thiếu chỗ ⇒ từ chối trước thang, không đuổi gì | Đuổi tài nguyên GPU không trả được byte CPU (F7) |
| D11 | CPU tạm của `update` là một grant 0 byte GPU (`Retention::Frame`), thả ngay khi ghi xong | ADR 0013 QĐ-3: bộ đệm tạm tính vào ngân sách CPU trong lúc tải. Cập nhật không đổi byte GPU |
| D12 | Mã hoá sRGB bằng bảng 65 536 mục (64 KiB, `Box<[u8; 65536]>`, dựng một lần mỗi tiến trình), đánh chỉ số bằng tuyến tính 16 bit | ADR để WP-T chọn "bằng số đo và test khứ hồi". Khứ hồi 8 bit bằng tuyệt đối ở mọi mã, sai số so `f64` tối đa 1/255 (mục 5). Không đo phương án dùng `powf` cho mỗi texel; bảng tránh 3 lần `powf` mỗi texel |
| D13 | `trim_cache` chỉ đếm mục **sống** của cache | Grant đang mở không đuổi được. `CacheLink` không có hàm đọc `held`, và WP này không sửa `memory/` |
| D14 | Bộ lọc đuổi là trait `Evictable` (có impl cho closure `Fn(ResourceId) -> bool` và `NoPins`); **mọi** hàm đuổi (`try_reserve`, `trim_cache`) nhận `&dyn Evictable` | QĐ-14: "cách bảo đảm là cấu trúc". WP-RT1 cài `Evictable` cho `FramePins` mà không đổi chữ ký |
| D15 (r1, sửa r2) | Byte của một đối tượng đã tạo chỉ rời `used` khi chủ **xác nhận** đã thả đối tượng GPU **và** GPU đã xong submit cuối của nó, ở **mọi** đường giải phóng: huỷ, đuổi, huỷ texture còn `Pending`, mất device (D19). Hệ quả cho thang: lời gọi `try_reserve` đã phải đuổi để có chỗ luôn bị từ chối; chủ thả, nộp phiếu rồi thử lại. Lời thử lại trước khi nộp phiếu bị từ chối mà **không** đuổi thêm (byte chờ chủ được tính là sẽ về khi tính phần thiếu) | Codex wp-t1-r1 #1 (đường đuổi), wp-t1-r2 #1 (đường huỷ làm đúng lỗi đó). ADR 0015 QĐ-5 đã viết điều kiện "GPU xong + engine thả mọi tham chiếu" cho `PendingRelease → Released`; r2 làm nó thành quy tắc kiểu. **Lệch chữ ADR 0015 QĐ-4 L2d:** ADR mô tả đuổi rồi bảo trì trả byte ngay trong cùng lời gọi; cách đó làm trần byte không phản ánh bộ nhớ đang bị giữ. Cần chủ dự án ghi nhận khi sửa ADR |
| D16 (r1) | `Textures::resolve(texture, op, result)` nhận `TextureOp::{Create, Update}`. Kết quả tạo và kết quả cập nhật theo dõi riêng (`Creation::{Pending(grant), Committed(id), Failed}` và số cập nhật chờ + lỗi cập nhật đầu tiên); trạng thái công khai chỉ suy ra bằng một hàm `settled_status` theo bảng QĐ-5. Tạo thành công ⇒ commit ngay, kể cả khi cập nhật sau đó lỗi | Codex wp-t1-r1 #2. Kết quả có thể tới theo bất kỳ thứ tự nào, nên phía GPU (WP-T2) phải nói kết quả thuộc thao tác nào; nó biết điều đó từ error scope của chính thao tác |
| D17 (r1) | `ResourceTable::reserve_revision()` kiểm (không cấp) còn revision phân biệt; `Textures::create`/`update` gọi nó trước `make` | Codex wp-t1-r1 #3: lỗi CPU không được tới sau khi GPU đã ghi |
| D18 (r1, **thay bằng D21 ở r2**) | r1: `ResourceId` mang thế hệ device; `begin_release`/`confirm_released` với id thế hệ cũ trả `Ok` và không đổi gì | Đã bỏ: sổ xoá byte của đối tượng chủ còn giữ lúc mất device, trái bất biến của D15. Hành vi "huỷ sau mất device là `Ok`" vẫn giữ (D21) |
| D19 (r2) | **Một vòng đời giải phóng** (bảng ngay dưới). Một hàm duy nhất rời Live (`State::release_entry`, dùng bởi `begin_release`, đuổi, `ResourceGrant::release`); một hàm duy nhất đưa byte của đối tượng đã tạo ra khỏi `used` (`State::maintain`, chỉ duyệt AwaitingGpu). Releasing và AwaitingGpu là hai kiểu riêng trong hai danh sách riêng; không còn `awaiting_owner: Option`. Giá trị AwaitingGpu chỉ được dựng trong `confirm_released`, hàm tiêu thụ `ReleaseTicket` (không `Clone`, không `Copy`, `#[must_use]`). `Destroyed<G>` giữ phần GPU và phiếu ở trường riêng tư; cách duy nhất để byte rời sổ là `Destroyed::release`, hàm thả phần GPU **trước** rồi mới nộp phiếu | Codex wp-t1-r2 #1: lỗi lặp lần hai (vòng 1 ở đường đuổi, vòng 2 ở đường huỷ). Vá thêm một đường thì đường kế tiếp vẫn có thể sai; quy tắc theo kiểu làm sai không biên dịch được, hoặc (với phiếu bị bỏ) chỉ sai về phía đếm thừa |
| D20 (r2) | **Cạn revision là bão hoà** (ADR-note ở 2.2) | Codex wp-t1-r2 #2 |
| D21 (r2) | **Mất device** (`ResourceLedger::device_lost`, thay `wipe_device_lost`) không giải phóng gì mà chủ còn giữ. Nó tăng thế hệ device: mọi mục và submit của thế hệ cũ không còn chờ GPU (không chờ callback, ADR 0014 9.5 (e)), rồi bảo trì trả các khoản AwaitingGpu. Mục sống vẫn sống (byte vẫn tính, hạn mức mềm vẫn giữ) tới khi chủ huỷ và nộp phiếu; khoản Releasing vẫn chờ phiếu. Grant mở lúc mất device commit bình thường. Huỷ sau mất device là `Ok` như trước | **Lệch chữ ADR 0015 QĐ-5** ("mục chờ trả bị xoá sổ ở lần bảo trì kế tiếp"; sơ đồ `Live ── mất device ──▶ Dead`). Xoá sổ trong khi chủ còn giữ đối tượng làm `used` nhỏ hơn byte đang bị giữ, trái bất biến của D15. Hệ quả: sau mất device, ngân sách chỉ trống lại khi chủ (kho texture, pool, cache lớp) thả đối tượng của device cũ. ADR 0013 đã yêu cầu ứng dụng huỷ texture `Failed`; pool và cache lớp phải thả hết khi dựng lại device (WP-T2, WP-RT1). Cần chủ dự án ghi nhận khi sửa ADR |

Vòng đời giải phóng (D19), áp cho mọi đường:

| Trạng thái | Byte ở | Vào bằng | Rời bằng |
|---|---|---|---|
| Live | `held` | `ResourceGrant::commit` | `State::release_entry` (huỷ: `begin_release`; đuổi; `ResourceGrant::release`) ⇒ Releasing, trả `ReleaseTicket` cho chủ |
| Releasing (chờ chủ xác nhận đã thả đối tượng GPU) | `pending_release` (`LedgerSnapshot::releasing`) | `release_entry` | `confirm_released(ticket)` ⇒ AwaitingGpu. Mất device **không** đưa ra khỏi trạng thái này |
| AwaitingGpu (chỉ số submit cuối, thế hệ device) | `pending_release` | chỉ `confirm_released` | `maintain` khi GPU đã xong submit đó, hoặc device của mục đã mất ⇒ Freed |
| Freed | không còn | `maintain` | — |

Thả grant chưa commit (`Drop`) không thuộc vòng đời này: đó là hoàn trả L2b cho đối tượng **chưa có**
(`make` lỗi, panic khi unwind) hoặc mà GPU báo **tạo thất bại** (wgpu không cấp bộ nhớ cho đối tượng
lỗi). Grant mà đối tượng đã được tạo đi qua `ResourceGrant::release` (D9).

### 2.1 Chữ ký khác ADR 0015 mục 4.1

| ADR 0015 4.1 | Cài đặt | Vì sao |
|---|---|---|
| `try_reserve(kind, retention, gpu, cpu_scratch, memory)` | `try_reserve(ReserveRequest, &dyn Evictable)` | Yêu cầu là một giá trị (`ReserveRequest::new(..).with_cpu_scratch(..)`); `MemoryLedger` đi theo `EngineCache` trong `Retention::Retained`; bộ lọc đuổi là tham số bắt buộc (D14) |
| `begin_release(kind, bytes, last_submit)` | `begin_release(ResourceId, last_submit) -> Result<ReleaseTicket, Error>` | D6, D19 |
| — | `confirm_released(ReleaseTicket) -> Result<(), Error>`, `take_evictions() -> Vec<Eviction>` (mỗi `Eviction` mang phiếu) | Chủ xác nhận đã thả đối tượng (D15, D19) |
| `ResourceGrant::commit(self)` | `commit(self) -> Result<ResourceId, Error>`; thêm `ResourceGrant::release(self, last_submit) -> Result<ReleaseTicket, Error>` | D5, D9 |
| `complete_up_to(submit)` | `complete_up_to(submit) -> u64` (byte đã trả); thêm `note_completed`, `maintain` | Tách ghi nhận hoàn tất khỏi bảo trì; số byte trả cho test L2e |
| `wipe_device_lost()` | `device_lost() -> u64` | Không xoá sổ đối tượng chủ còn giữ (D21) |
| `enum Refusal { RendererBudget, DeviceBudget, SoftQuota }` | `enum Refusal { RendererBudget, SoftQuota }` | Không có tầng 2 (D4) |
| `ResourceGrant { phần tầng 1, chỗ DeviceLedger, byte MemoryLedger }` | `ResourceGrant { tầng 1, CPU tạm, tầng 3, thế hệ device }` | Không có tầng 2 (D4) |
| `ResourceTable::remove -> T` | `remove -> Result<Removed<T>, Error>` | D7 |

### 2.2 ADR-note: chính sách cạn revision (D20)

Bộ đếm `content_revision` của một bảng là `u64`, tăng 1 mỗi lần đổi, không quay vòng. Thực tế không
bao giờ cạn, nhưng mã phải có hành vi xác định khi cạn.

- Revision đạt `SATURATED_REVISION` (`u64::MAX`) là trạng thái **Exhausted (bão hoà)**. Mọi lần đổi
  sau đó (nhận mục, đổi nội dung, báo `Failed`, thu hồi) **vẫn thành công** và lấy đúng giá trị đó.
- Cạn revision **không bao giờ chặn** việc báo lỗi hay thu hồi: sự kiện `Failed` vẫn phát (trạng
  thái vẫn đổi), `destroy` vẫn trả slot và đưa byte vào vòng đời giải phóng.
- Việc tạo nội dung mới (`create`, `update`) hỏi trước bằng `reserve_revision`. Khi bộ đếm đã bão
  hoà, hai thao tác này bị từ chối (`Error::Budget`) **trước** mọi thao tác GPU (D17), vì không còn
  revision phân biệt để báo nội dung mới.
- **Sau khi cạn, `content_revision` không còn phân biệt phiên bản.** Bên dùng revision (tập phụ thuộc
  của cache lớp ở ADR 0015 QĐ-11, damage do tài nguyên ở QĐ-13) phải coi revision bằng
  `SATURATED_REVISION` là **luôn không hợp lệ** (luôn hỏng): không bao giờ trúng cache, luôn cộng
  biên vào damage. WP-RT1 và WP-T3 phải cài quy tắc này khi nối revision vào cache và damage.
- Cần chủ dự án ghi nhận vào ADR 0015 QĐ-13 khi sửa ADR (QĐ-13 hiện chỉ nói "không quay vòng").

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
| F12 | Thao tác thứ hai trong lúc `Pending` | Một sự kiện cho kết quả cuối; một thao tác lỗi ⇒ cả đợt `Failed` (r1: tạo và cập nhật theo dõi riêng, D16) | `operations_while_pending_coalesce_into_one_event` (M12) |
| F13 | Bảng QĐ-5: lỗi CPU không đổi gì; được nhận ⇒ +1; `Ready` không đổi; `Failed` +1; huỷ +1 | Đúng từng hàng | `cpu_errors_leave_texture_status_and_revision_untouched`, `update_bumps_the_revision_when_accepted`, `accepted_then_ready_keeps_the_revision_and_reports_once`, `failure_bumps_the_revision_and_refunds_the_creation_grant` (M11), `destroy_works_in_every_state_…` |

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

Chưa chạy lại M1–M21, M24 trên mã r2. Với `reference_model`, tôi không tách xem lần đỏ đến từ phép so
từng byte với mô hình hay từ bất biến `used ≥ Σ đối tượng sống`; cả hai đều kiểm sau mỗi thao tác.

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
- QĐ-14 (`FramePins`, PL1, nợ `pinned_over_quota_bytes`) và chuyển mục pool `Frame → Retained` cuối
  khung (đặt trước tầng 3 cho mục rảnh) thuộc WP-RT1. Đường đuổi đã nhận `&dyn Evictable`.
- **Tầng 2 thuộc G2.5 sau khi M-4 được duyệt** (D4). Bảo trì tự hẹn lại (M-9) và cận thời điểm VRAM
  thật được trả (M-3) chưa cài; phương án lùi khi M-3 bị bác chưa cài.
- Quy tắc "revision bão hoà là luôn không hợp lệ" ở phía cache lớp và damage chưa có người dùng
  (WP-RT1, WP-T3) (2.2).
- Ba chỗ lệch chữ ADR 0015 cần chủ dự án ghi nhận khi sửa ADR: D15 (QĐ-4 L2d), D20 (QĐ-13), D21
  (QĐ-5, mất device).
- Phiếu bị bỏ mà không nộp thì byte nằm lại trong sổ mãi (đếm thừa). Chưa có cảnh báo debug cho
  trường hợp này.
- `ResourceGrant::commit` còn một đường lỗi: bảng của sổ hết ô (hơn 4 tỉ mục sống). Khi đó grant
  được hoàn trả trong khi đối tượng GPU có thể còn sống. Không thể xảy ra trong thực tế (bộ nhớ CPU
  cho 4 tỉ mục), nhưng chưa có test.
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
