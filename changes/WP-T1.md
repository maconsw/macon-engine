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
| `resource/table.rs` | `ResourceTable<T>` (từ `ImageTable`, **bỏ** `max_bytes`), `RawHandle`, `next_renderer_id`, `Removed<T>`, `SATURATED_REVISION`, `SlotReservation<T>` (dành ô trước, D22); `content_revision` là bộ đếm 64 bit chung của bảng, bão hoà khi cạn (D20) |
| `resource/ledger.rs` | `ResourceLedger` (tầng 1 và 3), `ResourceGrant` RAII, `ReserveRequest`, `Refusal`, `ResourceKind`, `Retention`, `EngineCache`, `Evictable`/`NoPins`, `Eviction`, `ReleaseTicket`, `Rejected<T>`, `LedgerSnapshot`; vòng đời giải phóng Live → Releasing → AwaitingGpu → Freed (D19) |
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
| D5 (r2, **sửa r3**) | r3: `ResourceGrant::commit() -> ResourceId`, **không thể lỗi** (D22). r2: `-> Result<ResourceId, Error>`, lỗi khi bảng của sổ hết ô và khi đó hoàn trả grant | Cần id để giải phóng sau này. Commit sau mất device **thành công**: đối tượng có thật và chủ giữ nó, nên byte phải được tính (D21). r1 trả `Error::Device` và hoàn trả; r2 còn hoàn trả khi bảng đầy (Codex wp-t1-r3 #1). Cả hai làm mất byte của một đối tượng còn sống |
| D6 (r2) | `begin_release(id, last_submit) -> Result<ReleaseTicket, Error>` theo `ResourceId`, không theo `(kind, bytes)` như ADR 0015 4.1 | Thả hai lần thành `InvalidHandle`; L2c đối chiếu được tới từng mục; phiếu ràng buộc khoản chờ với chủ (D19) |
| D7 | `ResourceTable::remove` trả `Removed { value, revision }` | QĐ-13 coi huỷ là một lần đổi nội dung (+1), nên revision của lần huỷ phải tới được bên ghi damage |
| D8 | `update` trên texture `Failed` ⇒ `Error::InvalidHandle` và không đổi gì | ADR 0013 chỉ nói "`Failed` sau cập nhật nghĩa là nội dung không còn bảo đảm: ứng dụng nên huỷ". Coi `Failed` là trạng thái cuối, tránh phải định nghĩa `Failed → Pending` |
| D9 (r2, sửa r3) | Huỷ texture đang `Pending` (chưa có kết quả tạo) gọi `ResourceGrant::release(last_submit) -> ReleaseTicket`, **không thể lỗi** (r3): byte `reserved → pending_release` ở Releasing qua cùng hàm dựng Releasing với huỷ và đuổi (`State::enter_releasing`); ô đã dành làm id của khoản chờ rồi được thu hồi ngay (`ResourceTable::retire_reserved`) | Nếu chỉ thả grant, byte biến khỏi `used` ngay trong khi GPU có thể đã cấp bộ nhớ (F6). r1 làm `commit` rồi `begin_release` ở hai lời gọi; r2 gộp vào một hàm nhưng còn đi qua `commit` có thể lỗi (Codex wp-t1-r3 #1) |
| D10 | CPU tạm thiếu chỗ ⇒ từ chối trước thang, không đuổi gì | Đuổi tài nguyên GPU không trả được byte CPU (F7) |
| D11 | CPU tạm của `update` là một grant 0 byte GPU (`Retention::Frame`), thả ngay khi ghi xong | ADR 0013 QĐ-3: bộ đệm tạm tính vào ngân sách CPU trong lúc tải. Cập nhật không đổi byte GPU |
| D12 | Mã hoá sRGB bằng bảng 65 536 mục (64 KiB, `Box<[u8; 65536]>`, dựng một lần mỗi tiến trình), đánh chỉ số bằng tuyến tính 16 bit | ADR để WP-T chọn "bằng số đo và test khứ hồi". Khứ hồi 8 bit bằng tuyệt đối ở mọi mã, sai số so `f64` tối đa 1/255 (mục 5). Không đo phương án dùng `powf` cho mỗi texel; bảng tránh 3 lần `powf` mỗi texel |
| D13 | `trim_cache` chỉ đếm mục **sống** của cache | Grant đang mở không đuổi được. `CacheLink` không có hàm đọc `held`, và WP này không sửa `memory/` |
| D14 | Bộ lọc đuổi là trait `Evictable` (có impl cho closure `Fn(ResourceId) -> bool` và `NoPins`); **mọi** hàm đuổi (`try_reserve`, `trim_cache`) nhận `&dyn Evictable` | QĐ-14: "cách bảo đảm là cấu trúc". WP-RT1 cài `Evictable` cho `FramePins` mà không đổi chữ ký |
| D15 (r1, sửa r2) | Byte của một đối tượng đã tạo chỉ rời `used` khi chủ **xác nhận** đã thả đối tượng GPU **và** GPU đã xong submit cuối của nó, ở **mọi** đường giải phóng: huỷ, đuổi, huỷ texture còn `Pending`, mất device (D19). Hệ quả cho thang: lời gọi `try_reserve` đã phải đuổi để có chỗ luôn bị từ chối; chủ thả, nộp phiếu rồi thử lại. Lời thử lại trước khi nộp phiếu bị từ chối mà **không** đuổi thêm (byte chờ chủ được tính là sẽ về khi tính phần thiếu) | Codex wp-t1-r1 #1 (đường đuổi), wp-t1-r2 #1 (đường huỷ làm đúng lỗi đó). ADR 0015 QĐ-5 đã viết điều kiện "GPU xong + engine thả mọi tham chiếu" cho `PendingRelease → Released`; r2 làm nó thành quy tắc kiểu. **Lệch chữ ADR 0015 QĐ-4 L2d:** ADR mô tả đuổi rồi bảo trì trả byte ngay trong cùng lời gọi; cách đó làm trần byte không phản ánh bộ nhớ đang bị giữ. r3: ADR đã sửa theo cài đặt (sửa 6, mục 3.5) |
| D16 (r1) | `Textures::resolve(texture, op, result)` nhận `TextureOp::{Create, Update}`. Kết quả tạo và kết quả cập nhật theo dõi riêng (`Creation::{Pending(grant), Committed(id), Failed}` và số cập nhật chờ + lỗi cập nhật đầu tiên); trạng thái công khai chỉ suy ra bằng một hàm `settled_status` theo bảng QĐ-5. Tạo thành công ⇒ commit ngay, kể cả khi cập nhật sau đó lỗi | Codex wp-t1-r1 #2. Kết quả có thể tới theo bất kỳ thứ tự nào, nên phía GPU (WP-T2) phải nói kết quả thuộc thao tác nào; nó biết điều đó từ error scope của chính thao tác |
| D17 (r1) | `ResourceTable::reserve_revision()` kiểm (không cấp) còn revision phân biệt; `Textures::create`/`update` gọi nó trước `make` | Codex wp-t1-r1 #3: lỗi CPU không được tới sau khi GPU đã ghi |
| D18 (r1, **thay bằng D21 ở r2**) | r1: `ResourceId` mang thế hệ device; `begin_release`/`confirm_released` với id thế hệ cũ trả `Ok` và không đổi gì | Đã bỏ: sổ xoá byte của đối tượng chủ còn giữ lúc mất device, trái bất biến của D15. Hành vi "huỷ sau mất device là `Ok`" vẫn giữ (D21) |
| D19 (r2) | **Một vòng đời giải phóng** (bảng ngay dưới). Một hàm duy nhất dựng Releasing (r3: `State::enter_releasing`, dùng bởi huỷ và đuổi qua `release_entry`, và bởi `ResourceGrant::release`; r2: `release_entry`); một hàm duy nhất đưa byte của đối tượng đã tạo ra khỏi `used` (`State::maintain`, chỉ duyệt AwaitingGpu). Releasing và AwaitingGpu là hai kiểu riêng trong hai danh sách riêng; không còn `awaiting_owner: Option`. Giá trị AwaitingGpu chỉ được dựng trong `confirm_released`, hàm tiêu thụ `ReleaseTicket` (không `Clone`, không `Copy`, `#[must_use]`). `Destroyed<G>` giữ phần GPU và phiếu ở trường riêng tư; cách duy nhất để byte rời sổ là `Destroyed::release`, hàm thả phần GPU **trước** rồi mới nộp phiếu | Codex wp-t1-r2 #1: lỗi lặp lần hai (vòng 1 ở đường đuổi, vòng 2 ở đường huỷ). Vá thêm một đường thì đường kế tiếp vẫn có thể sai; quy tắc theo kiểu làm sai không biên dịch được, hoặc (với phiếu bị bỏ) chỉ sai về phía đếm thừa |
| D20 (r2) | **Cạn revision là bão hoà** (ADR-note ở 2.2) | Codex wp-t1-r2 #2 |
| D21 (r2) | **Mất device** (`ResourceLedger::device_lost`, thay `wipe_device_lost`) không giải phóng gì mà chủ còn giữ. Nó tăng thế hệ device: mọi mục và submit của thế hệ cũ không còn chờ GPU (không chờ callback, ADR 0014 9.5 (e)), rồi bảo trì trả các khoản AwaitingGpu. Mục sống vẫn sống (byte vẫn tính, hạn mức mềm vẫn giữ) tới khi chủ huỷ và nộp phiếu; khoản Releasing vẫn chờ phiếu. Grant mở lúc mất device commit bình thường. Huỷ sau mất device là `Ok` như trước | **Lệch chữ ADR 0015 QĐ-5** ("mục chờ trả bị xoá sổ ở lần bảo trì kế tiếp"; sơ đồ `Live ── mất device ──▶ Dead`). Xoá sổ trong khi chủ còn giữ đối tượng làm `used` nhỏ hơn byte đang bị giữ, trái bất biến của D15. Hệ quả: sau mất device, ngân sách chỉ trống lại khi chủ (kho texture, pool, cache lớp) thả đối tượng của device cũ. ADR 0013 đã yêu cầu ứng dụng huỷ texture `Failed`; pool và cache lớp phải thả hết khi dựng lại device (WP-T2, WP-RT1). r3: ADR đã sửa theo cài đặt (sửa 6, mục 3.5) |
| D22 (r3) | **Dành trước mọi thứ không đảo ngược.** `try_reserve` dành **cùng lúc** byte (tầng 1, tầng 3, CPU tạm) và ô của mục trong bảng của sổ (`ResourceTable::reserve_slot`, kiểu `SlotReservation<T>` không `Clone`/`Copy`, mang kiểu phần tử của bảng). `Textures::create` dành ô của bảng texture trước khi xin grant. Sau khi đối tượng GPU tồn tại, mọi bước là hàm không thể lỗi: `ResourceTable::insert_reserved`, `ResourceGrant::commit -> ResourceId`, `ResourceGrant::release -> ReleaseTicket`. Bảng đầy là `Refusal::TableFull`, kiểm trước mọi việc đuổi. Thất bại trước khi đối tượng tồn tại trả ô bằng `cancel_reservation` (ô mới ở cuối bị bỏ hẳn: số ô không tăng). Không còn đường hoàn trả byte nào sau khi đối tượng đã tồn tại; chủ muốn bỏ đối tượng đi qua vòng đời D19 | Codex wp-t1-r3 #1, lớp lỗi lặp lần ba (r1 đường đuổi, r2 đường huỷ, r3 commit). Gốc chung: một bước có thể thất bại **sau** khi đối tượng GPU đã tồn tại. Quy định thiết kế của PM (A). Bảng điểm có thể thất bại ở mục 3.4 |
| D23 (r3) | **Tiến độ GPU theo `(thế hệ device, submit)`.** `note_completed(epoch, submit)` và `complete_up_to(epoch, submit)` nhận thế hệ device của submit; báo của thế hệ khác thế hệ hiện tại bị bỏ. `device_lost` tăng thế hệ và đặt tiến độ của thế hệ mới về 0. Thêm `ResourceLedger::epoch()` và `LedgerSnapshot::epoch` | Codex wp-t1-r3 #2: r2 giữ `completed` qua mất device và không nhận thế hệ trong callback, nên chỉ số submit đánh lại trên device mới, hoặc callback muộn của device cũ, làm submit mới bị coi là xong. Chỉ số submit chỉ "tăng dần trong một device" (ADR 0015 QĐ-5, sửa 6) |
| D24 (r3) | **Phiếu gắn với sổ, kiểm trước khi tiêu thụ.** Mỗi sổ có id riêng trong tiến trình (`next_ledger_id`), dùng làm ngữ cảnh của bảng mục, nên mọi `ResourceId` và `ReleaseTicket` mang sổ đã cấp. `confirm_released -> Result<(), Rejected<ReleaseTicket>>`: phiếu của sổ khác hoặc không còn chờ ở sổ này bị từ chối **trước** khi tiêu thụ và được trả lại cùng lỗi; sổ không đổi. `ResourceLedger::accepts(&ticket)` kiểm không tiêu thụ. `Destroyed::release -> Result<(), Rejected<Destroyed<G>>>` kiểm trước khi thả phần GPU; sai sổ thì trả lại chính giá trị. `Textures::destroy` gọi `begin_release` trước khi thu hồi ô, nên huỷ với sổ sai để texture nguyên vẹn. `ResourceLedger::new(budget)` bỏ tham số `renderer` (sổ tự lấy id) | Codex wp-t1-r3 #4: r2 tiêu thụ phiếu cả khi từ chối, khoản Releasing ở sổ đúng không còn cách xác nhận, byte bị giữ mãi |

Vòng đời giải phóng (D19), áp cho mọi đường:

| Trạng thái | Byte ở | Vào bằng | Rời bằng |
|---|---|---|---|
| Grant mở (ô đã dành, đối tượng chưa có hoặc chưa có kết quả GPU) | `reserved` | `try_reserve` | `commit` ⇒ Live; `ResourceGrant::release` ⇒ Releasing; thả (`Drop`, đối tượng chưa có hoặc tạo lỗi) ⇒ hoàn trả L2b. `commit` và `release` không thể lỗi (D22) |
| Live | `held` | `ResourceGrant::commit` | `State::release_entry` (huỷ: `begin_release`; đuổi) ⇒ Releasing, trả `ReleaseTicket` cho chủ |
| Releasing (chờ chủ xác nhận đã thả đối tượng GPU) | `pending_release` (`LedgerSnapshot::releasing`) | chỉ `State::enter_releasing` | `confirm_released(ticket)` ⇒ AwaitingGpu (phiếu sai sổ: trả lại, D24). Mất device **không** đưa ra khỏi trạng thái này |
| AwaitingGpu (chỉ số submit cuối, thế hệ device) | `pending_release` | chỉ `confirm_released` | `maintain` khi device của mục đã báo xong submit đó (D23), hoặc device của mục đã mất ⇒ Freed |
| Freed | không còn | `maintain` | — |

Thả grant chưa commit (`Drop`) không thuộc vòng đời này: đó là hoàn trả L2b cho đối tượng **chưa có**
(`make` lỗi, panic khi unwind) hoặc mà GPU báo **tạo thất bại** (wgpu không cấp bộ nhớ cho đối tượng
lỗi). Grant mà đối tượng đã được tạo đi qua `ResourceGrant::release` (D9).

### 2.1 Chữ ký khác ADR 0015 mục 4.1

| ADR 0015 4.1 | Cài đặt | Vì sao |
|---|---|---|
| `try_reserve(kind, retention, gpu, cpu_scratch, memory)` | `try_reserve(ReserveRequest, &dyn Evictable)` | Yêu cầu là một giá trị (`ReserveRequest::new(..).with_cpu_scratch(..)`); `MemoryLedger` đi theo `EngineCache` trong `Retention::Retained`; bộ lọc đuổi là tham số bắt buộc (D14) |
| `begin_release(kind, bytes, last_submit)` | `begin_release(ResourceId, last_submit) -> Result<ReleaseTicket, Error>` | D6, D19 |
| — | `confirm_released(ReleaseTicket) -> Result<(), Rejected<ReleaseTicket>>`, `accepts(&ReleaseTicket) -> bool`, `take_evictions() -> Vec<Eviction>` (mỗi `Eviction` mang phiếu) | Chủ xác nhận đã thả đối tượng (D15, D19); phiếu sai sổ được trả lại (D24) |
| `ResourceGrant::commit(self)` | `commit(self) -> ResourceId` (không thể lỗi); thêm `ResourceGrant::release(self, last_submit) -> ReleaseTicket` (không thể lỗi) | D5, D9, D22 |
| `complete_up_to(submit)` | `complete_up_to(epoch, submit) -> u64` (byte đã trả); thêm `note_completed(epoch, submit)`, `maintain`, `epoch()` | Tách ghi nhận hoàn tất khỏi bảo trì; số byte trả cho test L2e; tiến độ theo thế hệ device (D23) |
| `wipe_device_lost()` | `device_lost() -> u64` | Không xoá sổ đối tượng chủ còn giữ (D21) |
| `enum Refusal { RendererBudget, DeviceBudget, SoftQuota }` | `enum Refusal { RendererBudget, SoftQuota, TableFull }` | Không có tầng 2 (D4); bảng của sổ đầy khi dành ô (D22) |
| `ResourceGrant { phần tầng 1, chỗ DeviceLedger, byte MemoryLedger }` | `ResourceGrant { tầng 1, CPU tạm, tầng 3, thế hệ device, ô đã dành }` | Không có tầng 2 (D4); ô dành trước (D22) |
| `ResourceTable::insert -> Result<RawHandle, Error>` | giữ, cộng `reserve_slot -> Result<SlotReservation<T>, Error>`, `insert_reserved(slot, value) -> RawHandle`, `cancel_reservation(slot)`, `retire_reserved(slot) -> RawHandle`; bỏ `can_insert` | D22 |
| — | `ResourceLedger::new(budget)` (không nhận `renderer`) | Id của sổ là ngữ cảnh bảng mục (D24) |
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

### 3.3 Hàng r3 (Codex wp-t1-r3)

Mỗi phát hiện được kiểm bằng mã trước khi sửa; cả bốn đúng.

| # | Phát hiện (đã kiểm trong mã) | Bất biến / quy tắc | Test |
|---|---|---|---|
| R3-1 (chặn) | `State::commit` (r2) gọi `entries.insert`; bảng đầy thì `refund(grant)` rồi trả lỗi. Ở `resolve(Create, Ok)` đối tượng `entry.gpu` đã tồn tại, nên byte rời `used` khi chủ vẫn giữ đối tượng. `ResourceGrant::release` (huỷ `Pending`) đi qua cùng `commit` có thể lỗi. Lớp lỗi lặp lần ba | D22. Không bước nào có thể thất bại sau khi đối tượng GPU tồn tại (bảng 3.4). Bảng đầy ép được bằng giới hạn ô của test (`set_max_occupied`, `set_max_entries`), không cần hàng tỉ mục | Kịch bản của Codex: `creation_result_commits_even_when_the_ledger_table_is_full` (bảng sổ đầy khi kết quả tạo tới và khi huỷ `Pending`; đối tượng giả còn sống, byte còn trong `used`). `table_slots_are_reserved_with_the_grant_so_commit_cannot_fail`, `full_tables_and_make_failures_change_nothing`, `reserved_slots_fill_without_error_and_cancel_without_growth`, `retired_reservation_yields_a_unique_dead_handle`; hai mô hình tiêm "bảng đầy" (M29, M30, M38–M41) |
| R3-2 (nên sửa) | `device_lost` tăng `epoch` nhưng giữ `completed`; `note_completed(submit)` không nhận thế hệ. Mô hình r2 chép đúng hành vi đó (một `completed` chung) nên không bắt được | D23. Mô hình viết lại độc lập: một mốc đã báo cho **mỗi** thế hệ device, và bộ chạy giữ tiến độ **thật** của mỗi device (luôn `≥` mốc đã báo) để kiểm bất biến | `device_loss_resets_completion_for_the_new_device`, `late_completion_from_a_lost_device_is_ignored`; mô hình: mất device với chỉ số submit đánh lại (50%), callback muộn từ device bất kỳ (30%), mốc không đơn điệu (M33, M34) |
| R3-3 (nên sửa) | `changes/WP-T1.md` nêu ba chỗ lệch ADR 0015 đã chấp nhận (thang/xác nhận của chủ, revision bão hoà, mất device `Live ── mất device ──▶ Dead`) mà ADR chưa sửa | PM quyết: sửa ADR 0015 trong PR này, chỉ ba chỗ lệch, không đổi phạm vi, không thêm quyết định; ghi "đồng bộ theo cài đặt WP-T1 r3" ở đầu mục Lịch sử sửa 6 | Danh sách câu đã đổi ở mục 3.5 |
| R3-4 (nhỏ) | `confirm_released(ticket)` nhận phiếu theo giá trị; nhầm sổ thì `InvalidHandle` nhưng phiếu đã bị tiêu thụ, khoản Releasing ở sổ đúng không còn cách xác nhận | D24 | `a_ticket_sent_to_the_wrong_ledger_comes_back_and_still_confirms` (hai sổ, cùng chỉ số ô và thế hệ), `destroy_and_release_with_the_wrong_ledger_stay_recoverable`; mô hình sổ nộp nhầm 15% số lần, kiểm phiếu trả lại và hai sổ không đổi; mô hình kho texture huỷ và thả nhầm sổ (M36, M37) |

### 3.4 Điểm có thể thất bại (quy định thiết kế (B) của PM)

Mỗi bước có thể thất bại trên đường tạo, cập nhật, huỷ, giải phóng; trạng thái của đối tượng GPU lúc
đó; đường xử lý. Quy tắc: mọi hàng "có thể lỗi" nằm **trước** khi đối tượng GPU tồn tại, hoặc không
đổi gì khi lỗi. Sau khi đối tượng tồn tại chỉ còn hàm không thể lỗi (kiểu trả về không có `Err`),
trừ ba hàng đánh dấu "kiểu `Result`, không thể xảy ra" (lỗi lập trình; khi đó sai về phía đếm thừa).

| # | Bước | Đối tượng GPU | Xử lý khi lỗi | Tiêm lỗi trong test |
|---|---|---|---|---|
| P1 | `create`: `texture_bytes` (cạnh 0, vượt giới hạn, tràn) | chưa có | `Err`, không đổi gì | ca cố định |
| P2 | `create`/`update`: `reserve_revision` (revision cạn) | chưa có / không đổi | `Err(Budget)`, không đổi gì | ca cố định (M20, M21) |
| P3 | `create`: `reserve_slot` của bảng texture (bảng đầy) | chưa có | `Err(Budget)`, không đổi gì | mô hình kho, ca cố định (M30, M38) |
| P4 | `try_reserve`: CPU tạm | chưa có | `Refusal::RendererBudget`, không đuổi; ô texture trả | mô hình sổ và kho |
| P5 | `try_reserve`: `reserve_slot` của sổ (bảng đầy) | chưa có | `Refusal::TableFull`, kiểm trước mọi việc đuổi, sổ không đổi; ô texture trả | mô hình sổ và kho, ca cố định (M29, M40) |
| P6 | `try_reserve`: trần cứng sau thang | chưa có | `RendererBudget`; ô sổ và ô texture trả; đuổi và bảo trì đã làm giữ nguyên (L2d) | mô hình sổ và kho |
| P7 | `try_reserve`: tầng 3 `Denied` | chưa có | `SoftQuota`; tầng 1 và ô sổ trả trong cùng lời gọi | mô hình sổ |
| P8 | `create`/`update`: `upload_pixels` (cấp bộ đệm tạm) | chưa có / không đổi | `Err(Budget)`; grant thả (hoàn trả), ô texture trả | không tiêm (cấp phát thật; đường lỗi giống P9) |
| P9 | `create`: `make` (tạo phần GPU) | không có (tạo lỗi) | `Err`; grant thả (hoàn trả L2b), ô texture trả (M39) | mô hình kho 15%, ca cố định |
| — | `create` sau `make`: `release_scratch`, `insert_reserved` | **có** | không thể lỗi | — |
| P10 | GPU báo tạo lỗi (`resolve(Create, Err)`) | GPU không cấp bộ nhớ | grant thả (L2b); texture `Failed`, revision +1 | mô hình kho 25% |
| — | `resolve(Create, Ok)`: `ResourceGrant::commit` | **có** | không thể lỗi | bảng sổ đầy lúc đó: ca cố định, mô hình |
| P11 | `update`: tay cầm, `Failed`, vùng, grant CPU tạm (gồm ô sổ), `make` | có, không đổi | `Err`; texture, nội dung, trạng thái, revision giữ nguyên; grant CPU thả | mô hình kho (`make` 15%, bảng sổ đầy), ca cố định |
| P12 | `update` sau `make`: `bump_revision`, `get_mut` | có, nội dung đã ghi | kiểu `Result`, không thể xảy ra (tay cầm vừa kiểm trong cùng `&mut self`); nếu xảy ra: revision không tăng, byte không đổi | — |
| P13 | GPU báo cập nhật lỗi (`resolve(Update, Err)`) | có | byte giữ tới khi huỷ; `Failed` khi hết kết quả chờ | mô hình kho, ca cố định |
| P14 | `destroy`: tay cầm sai, huỷ lần hai | có | `Err(InvalidHandle)`, không đổi gì | ca cố định |
| P15 | `destroy`: `begin_release` (sổ sai) | có | `Err(InvalidHandle)` **trước** khi thu hồi ô; texture nguyên vẹn (M37) | mô hình kho 20% texture đã xác nhận, ca cố định |
| — | `destroy` texture `Pending`: `ResourceGrant::release` | **có** | không thể lỗi | bảng sổ đầy lúc đó: ca cố định, mô hình |
| P16 | `destroy`: `table.remove` sau `begin_release` | có | kiểu `Result`, không thể xảy ra (tay cầm vừa kiểm); nếu xảy ra: phiếu bỏ, byte nằm lại (đếm thừa) | — |
| P17 | `Destroyed::release` vào sổ sai | có, chưa thả | `Err(Rejected)` trả lại chính giá trị, phần GPU còn giữ, phiếu còn nộp được (M36) | mô hình kho 20%, ca cố định |
| P18 | `Destroyed::release`: `confirm_released` sau khi đã kiểm `accepts` | đã thả | kiểu `Result`, không thể xảy ra (cùng `&mut ledger` từ lúc kiểm); nếu xảy ra: phiếu bỏ, byte nằm lại (đếm thừa) | — |
| P19 | `confirm_released`: phiếu của sổ khác hoặc không còn chờ | đã hoặc chưa thả | `Err(Rejected)` trả lại phiếu trước khi tiêu thụ; sổ không đổi | mô hình sổ 15%, ca cố định (M35 tương đương) |
| P20 | `begin_release`, `touch`: id sai, huỷ lần hai | có | `Err(InvalidHandle)`, không đổi gì | mô hình sổ |
| P21 | mất device | có (chủ giữ) | mục sống và Releasing giữ byte; chỉ AwaitingGpu trả; tiến độ thế hệ mới về 0 | mô hình sổ và kho (M28, M34) |
| P22 | callback hoàn tất muộn, lộn xộn | — | thế hệ khác: bỏ; cùng thế hệ: lấy max | mô hình sổ và kho (M33) |
| P23 | panic khi unwind giữa cấp và commit | chưa có, hoặc bị thả cùng grant | grant `Drop` hoàn trả và trả ô; đối tượng (nếu có) bị thả cùng lúc | `grant_dropped_while_unwinding_is_refunded` |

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
| Kho texture, mô hình (r3) | `texture_reference_model_with_fault_injection` (4 seed × 3.000 bước) |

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
- ADR 0015 đã sửa trong PR này (sửa 6, chỉ ba chỗ lệch D15, D20, D21 và chữ ký 4.1; mục 3.5). Chủ
  dự án cần duyệt sửa 6 cùng PR.
- Phiếu bị bỏ mà không nộp thì byte nằm lại trong sổ mãi (đếm thừa). Chưa có cảnh báo debug cho
  trường hợp này.
- Ba bước sau khi đối tượng GPU tồn tại vẫn có kiểu `Result` nhưng không thể lỗi (bảng 3.4, P12,
  P16, P18): tay cầm hay phiếu vừa kiểm trong cùng lời gọi có `&mut`. Không có test tiêm lỗi cho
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
