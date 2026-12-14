# WP-T1: bảng tài nguyên, sổ ba tầng, phần CPU của Texture API

ENGINE-FX-PLAN hàng WP-T1. Nguồn: ADR 0013 (QĐ-1, QĐ-3, QĐ-5 với bảng trạng thái/`content_revision`,
QĐ-8, QĐ-9) và ADR 0015 (QĐ-2, QĐ-3, QĐ-4, QĐ-13; chỗ gắn QĐ-14). Mọi kiểu mới là `pub(crate)`:
**0 thay đổi `pub`** (diff không có dòng `pub` nào thêm hay bớt). Không đụng `gpu/draw.rs`,
`gpu/pipeline.rs`, shader, `display_list.rs`. Không đổi `Cargo.toml`, `Cargo.lock`, `.github`.

## 1. Nội dung

| Tệp | Nội dung |
|---|---|
| `resource/mod.rs` | Đổi tên từ `resource.rs` (quy ước `foo/mod.rs` của repo; công cụ CODEMAP chỉ quét kiểu này). Nội dung cũ giữ nguyên, thêm `mod table`, `mod ledger` |
| `resource/table.rs` | `ResourceTable<T>` (từ `ImageTable`, **bỏ** `max_bytes`), `RawHandle`, `next_renderer_id`, `Removed<T>`; `content_revision` là bộ đếm 64 bit chung của bảng |
| `resource/ledger.rs` | `ResourceLedger` ba tầng, `ResourceGrant` RAII, `ReserveRequest`, `Refusal`, `ResourceKind`, `Retention`, `EngineCache`, `DeviceLedger` (tầng 2), `Evictable`/`NoPins`, `Eviction`, `LedgerSnapshot` |
| `graphics/texture.rs` | `TextureHandle`, `TextureStatus`, `TextureFailure`, `TextureInfo`, `PixelRegion`; `texture_bytes`, `update_region`; nhân alpha CPU; kho `Textures<G>` với bảng trạng thái của ADR 0013 QĐ-5 |
| `graphics/image.rs` | Bỏ `ImageTable` và test của nó (đã chuyển sang `resource/table/tests.rs`). `ImageHandle` giữ chữ ký công khai, bên trong bọc `RawHandle`. Sửa tài liệu `DecodeLimits::max_dimension` (hàm `create_image` không tồn tại; nêu giới hạn 8192 của device) |

Các module mới chưa có người gọi ngoài test cho tới WP-T2 (kho texture trong `Gpu`) và WP-RT1
(`TargetPool`). Khai báo module mang `#[cfg_attr(not(test), allow(dead_code))]`, cùng tiền lệ với
`ImageTable` cũ. Trong `cfg(test)`, lint `dead_code` vẫn bật, nên mọi mục đều phải có test dùng
tới.

## 2. Quyết định ngoài chữ của ADR (hoặc ADR để ngỏ)

| # | Quyết định | Lý do |
|---|---|---|
| D1 | `Retention` có thêm `Explicit` bên cạnh `Frame` và `Retained(EngineCache)` | ADR 0015 4.1 chỉ có `Frame \| Retained`. Bảng QĐ-3 lại nói `AppTexture` "giữ lại nhưng không phải cache: chỉ trần cứng, không vào `MemoryLedger`", và `Atlas` cũng cố định. Hai biến thể của ADR không diễn tả được nhóm này. `Explicit` không bao giờ bị đuổi và không chạm tầng 3 |
| D2 | Thang từ chối đuổi **vừa đủ** phần thiếu, sau khi trừ byte chờ mà bảo trì trả được ngay. Thang chỉ đuổi mục GPU đã xong (`last_submit ≤ completed`), và không đuổi gì nếu mọi ứng viên cộng lại vẫn không đủ. Bước 4 (bảo trì) luôn chạy khi thiếu chỗ | Byte bị đuổi đi vào `pending_release` và vẫn nằm trong `used` tới bước 4, nên phép "thử lại sau mỗi bước" của bước 1–3 không bao giờ thành công trước bước 4 (phát hiện F3). Đuổi mục GPU chưa xong không trả được byte nào, chỉ làm mất cache. Thứ tự bước 1→2→3 và LRU trong mỗi bước giữ nguyên |
| D3 | Tầng 3 `Denied` mà các ứng viên của cache cộng lại vẫn nhỏ hơn `shortfall` thì không đuổi và không hỏi lại | Hỏi lại khi `MemoryLedger` không đổi chỉ tăng `reserve_denied` lần thứ hai |
| D4 | Tầng 2 (`DeviceLedger`) đã cài nhưng mặc định tắt; bật bằng `ResourceLedger::with_device` | M-4 của ADR 0014 còn chờ duyệt. Bác M-4 thì bỏ `with_device`, không phải đổi đường cấp |
| D5 | `ResourceGrant::commit() -> Result<ResourceId, Error>` | Cần id để `begin_release` sau này. Device mất giữa lúc cấp và lúc commit (thế hệ `epoch` đổi) ⇒ hoàn trả và trả `Error::Device` |
| D6 | `begin_release(id, last_submit)` theo `ResourceId`, không theo `(kind, bytes)` như ADR 0015 4.1 | Thả hai lần thành `InvalidHandle` (trong cùng thế hệ device; xem D18), và L2c đối chiếu được tới từng mục |
| D7 | `ResourceTable::remove` trả `Removed { value, revision }` | QĐ-13 coi huỷ là một lần đổi nội dung (+1), nên revision của lần huỷ phải tới được bên ghi damage |
| D8 | `update` trên texture `Failed` ⇒ `Error::InvalidHandle` và không đổi gì | ADR 0013 chỉ nói "`Failed` sau cập nhật nghĩa là nội dung không còn bảo đảm: ứng dụng nên huỷ". Coi `Failed` là trạng thái cuối, tránh phải định nghĩa `Failed → Pending` |
| D9 | Huỷ texture đang `Pending` (chưa xác nhận lần tạo) thì commit grant rồi `begin_release` | Nếu chỉ thả grant, byte biến khỏi `used` ngay trong khi GPU có thể đã cấp bộ nhớ (F6). Đi qua khoản chờ như texture đã xác nhận |
| D10 | CPU tạm thiếu chỗ ⇒ từ chối trước thang, không đuổi gì | Đuổi tài nguyên GPU không trả được byte CPU (F7) |
| D11 | CPU tạm của `update` là một grant 0 byte GPU (`Retention::Frame`), thả ngay khi ghi xong | ADR 0013 QĐ-3: bộ đệm tạm tính vào ngân sách CPU trong lúc tải. Cập nhật không đổi byte GPU |
| D12 | Mã hoá sRGB bằng bảng 65 536 mục (64 KiB, `Box<[u8; 65536]>`, dựng một lần mỗi tiến trình), đánh chỉ số bằng tuyến tính 16 bit | ADR để WP-T chọn "bằng số đo và test khứ hồi". Khứ hồi 8 bit bằng tuyệt đối ở mọi mã, sai số so `f64` tối đa 1/255 (mục 5). Không đo phương án dùng `powf` cho mỗi texel; bảng tránh 3 lần `powf` mỗi texel |
| D13 | `trim_cache` chỉ đếm mục **sống** của cache | Grant đang mở không đuổi được. `CacheLink` không có hàm đọc `held`, và WP này không sửa `memory/` |
| D14 | Bộ lọc đuổi là trait `Evictable` (có impl cho closure `Fn(ResourceId) -> bool` và `NoPins`); **mọi** hàm đuổi (`try_reserve`, `trim_cache`) nhận `&dyn Evictable` | QĐ-14: "cách bảo đảm là cấu trúc". WP-RT1 cài `Evictable` cho `FramePins` mà không đổi chữ ký |
| D15 (r1) | Byte của mục bị đuổi chỉ rời `used` khi chủ tài nguyên **xác nhận** đã thả đối tượng GPU: `take_evictions` → thả → `confirm_released(id)`, rồi lần bảo trì kế tiếp (GPU đã xong submit cuối của mục). Hệ quả: lời gọi `try_reserve` đã phải đuổi để có chỗ luôn bị từ chối; người gọi thả, xác nhận rồi thử lại. Lời thử lại trước khi xác nhận bị từ chối mà **không** đuổi thêm (byte chờ xác nhận được tính là sẽ về khi tính phần thiếu) | Codex wp-t1-r1 #1. **Lệch chữ ADR 0015 QĐ-4 L2d:** ADR mô tả đuổi rồi bảo trì trả byte ngay trong cùng lời gọi; cách đó làm trần byte không phản ánh bộ nhớ đang bị giữ. Cần chủ dự án ghi nhận khi sửa ADR |
| D16 (r1) | `Textures::resolve(texture, op, result)` nhận `TextureOp::{Create, Update}`. Kết quả tạo và kết quả cập nhật theo dõi riêng (`Creation::{Pending(grant), Committed(id), Failed}` và số cập nhật chờ + lỗi cập nhật đầu tiên); trạng thái công khai chỉ suy ra bằng một hàm `settled_status` theo bảng QĐ-5. Tạo thành công ⇒ commit ngay, kể cả khi cập nhật sau đó lỗi | Codex wp-t1-r1 #2. Kết quả có thể tới theo bất kỳ thứ tự nào, nên phía GPU (WP-T2) phải nói kết quả thuộc thao tác nào; nó biết điều đó từ error scope của chính thao tác |
| D17 (r1) | `ResourceTable::reserve_revision()` kiểm (không cấp) còn revision mới; `Textures::create`/`update` gọi nó trước `make` | Codex wp-t1-r1 #3: lỗi CPU không được tới sau khi GPU đã ghi |
| D18 (r1) | `ResourceId` mang thế hệ device. `begin_release` và `confirm_released` với id của thế hệ trước (sổ đã xoá khi mất device) trả `Ok` và không đổi gì; `Textures::destroy` sau mất device vì vậy trả `Ok` và trả slot | Codex wp-t1-r1 #4; ADR 0015 QĐ-5 "Mất device: … `destroy_*` ⇒ `Ok` (K7 của ADR 0013)"; ADR 0013 4.1 `destroy_texture` "luôn dùng được" |

## 3. Bảng phát hiện → bất biến → test

| # | Phát hiện (đọc mã hoặc ADR) | Bất biến / quy tắc | Test |
|---|---|---|---|
| F1 | `ImageTable` có ngân sách riêng `max_bytes` (bộ đếm thứ hai, ADR 0014 4.6) | Bảng không kế toán byte. Byte chỉ đi qua sổ (K3) | `resource::table::tests::*` (bảng không còn API byte); T-ledger |
| F2 | Ô có generation chạm `u32::MAX` bị loại, không quay vòng | Giữ nguyên | `slot_with_exhausted_generation_is_retired` |
| F3 | Byte bị đuổi vẫn trong `used` tới bước 4 (r1: tới khi chủ xác nhận, D15). Mục GPU chưa xong không trả được byte | D2 | `ladder_evicts_only_what_is_needed_in_lru_order`, `pinned_and_gpu_busy_entries_are_never_evicted`, `hopeless_request_evicts_nothing_but_still_runs_maintenance` (M9, M16) |
| F4 | `memory::Reservation` là enum, không RAII: hoàn trả tầng 3 phải gọi `release` tường minh | Grant giữ `EngineCache` (`Arc<CacheLink>`) và gọi `release` khi bị thả hoặc khi thất bại ở tầng 3 | `tier3_refusal_refunds_tiers_one_and_two_in_the_same_call`, `grant_dropped_while_unwinding_is_refunded`, L2c của mô hình (M5, M7) |
| F5 | `CacheLink` huỷ đăng ký khi bị thả: `Arc` cuối cùng bị thả ⇒ cache biến mất khỏi `MemoryStats` | Grant và mục sống giữ `Arc` nên tầng 3 còn hiệu lực tới tham chiếu cuối. Chủ cache (WP-RT1) phải giữ `EngineCache` suốt đời cache | Lần chạy test đầu tiên có 3 test đỏ đúng vì lý do này (test thả handle cache); đã sửa test |
| F6 | Huỷ texture `Pending` mà chỉ thả grant thì làm mất byte GPU có thể đã cấp | D9 | `destroy_works_in_every_state_and_releases_through_the_pending_queue` |
| F7 | CPU tạm không thể trả bằng đuổi GPU | D10 | `reserve_is_exact_at_the_gpu_and_cpu_boundary`, mô hình |
| F8 | Mất device khi còn grant mở | `epoch`: mục sống và khoản chờ bị xoá sổ ngay; grant cũ `commit` ⇒ `Err(Device)` và hoàn trả | `commit_after_device_loss_is_refused_and_refunded`; thao tác `wipe` trong mô hình |
| F9 | Chữ ký `remove -> T` của ADR 0015 4.1 làm mất revision của lần huỷ | D7 | `revision_is_monotonic_and_distinct_per_change` (M3) |
| F10 | `DecodeLimits::max_dimension` nhắc `create_image` (không tồn tại); 16384 so với 8192 | Sửa tài liệu theo ADR 0013 QĐ-8 | tài liệu (`cargo doc -D warnings` xanh) |
| F11 | Nhân alpha bản đầu: mỗi texel tra `OnceLock` hai lần rồi `extend_from_slice` ⇒ 12,0 ms p50 cho 1024² trên home1 | Đưa bảng ra ngoài vòng lặp, ghi vào bộ đệm đã cấp sẵn, chỉ số `u16` vào mảng 65 536 mục (để trình biên dịch bỏ được kiểm biên; chưa xem mã máy) ⇒ 7,5 ms | `premultiply_report` (số đo ở mục 5) |
| F12 | Thao tác thứ hai trong lúc `Pending` | Một sự kiện cho kết quả cuối; một thao tác lỗi ⇒ cả đợt `Failed` (r1: tạo và cập nhật theo dõi riêng, D16) | `operations_while_pending_coalesce_into_one_event` (M12) |
| F13 | Bảng QĐ-5: lỗi CPU không đổi gì; được nhận ⇒ +1; `Ready` không đổi; `Failed` +1; huỷ +1 | Đúng từng hàng | `cpu_errors_leave_texture_status_and_revision_untouched`, `update_bumps_the_revision_when_accepted`, `accepted_then_ready_keeps_the_revision_and_reports_once`, `failure_bumps_the_revision_and_refunds_the_creation_grant` (M11), `destroy_works_in_every_state_…` |

### 3.1 Hàng r1 (Codex wp-t1-r1)

Mỗi phát hiện được kiểm lại bằng mã trước khi sửa; cả bốn đúng.

| # | Phát hiện (đã kiểm trong mã) | Bất biến / quy tắc | Test |
|---|---|---|---|
| R1-1 (chặn) | `make_room` gọi `evict` rồi `maintain()` trong cùng lời gọi. Mục bị đuổi luôn có `last_submit ≤ completed` nên `maintain` trừ ngay byte của nó khỏi `pending_bytes`, trong khi đối tượng GPU chỉ được chủ thả sau khi đọc `take_evictions`. Lần cấp được duyệt khi đối tượng cũ còn bị giữ | D15. `used ≥ Σ byte đối tượng GPU còn sống` sau **mọi** thao tác. Thử lại trước khi xác nhận không đuổi thêm | `evicted_bytes_stay_in_used_until_the_owner_confirms_the_release` (đúng kịch bản của Codex, đối tượng GPU giả ghi lúc bị thả), `confirm_and_release_after_device_loss_are_ok`; mô hình T-ledger: khoản chờ có cờ chờ chủ, bộ chạy đóng vai chủ (giữ danh sách đối tượng sống, bước "chủ thả và xác nhận") và kiểm bất biến trên sau mỗi thao tác; ba test thang sửa theo luồng từ chối → thả → xác nhận → thử lại (M17, M24) |
| R1-2 (chặn) | `create` và `update` cùng `Pending` gộp vào một bộ đếm `outstanding` và một `failure`. Tạo thành công, cập nhật lỗi ⇒ grant của lần tạo không commit; nhánh lỗi `drop(entry.grant.take())` hoàn trả toàn bộ byte trong khi `entry.gpu` còn được giữ tới khi huỷ | D16. Byte của texture trong sổ = byte của đối tượng GPU còn sống (16 nếu lần tạo chưa lỗi, 0 nếu lỗi) sau mỗi bước; đúng một sự kiện cho kết quả cuối | `create_and_update_results_resolve_in_any_order_with_exact_accounting` (2 thứ tự × 2 kết quả tạo × 2 kết quả cập nhật, kiểm sau mỗi bước, cả huỷ và bảo trì), `update_failure_after_a_successful_create_keeps_the_creation_bytes` (M18, M19) |
| R1-3 (nên sửa) | `update` gọi `make` (ghi GPU) trước `bump_revision`; bộ đếm hết thì `Budget` tới sau khi nội dung đã đổi. `create` chỉ kiểm `can_insert` (slot), không kiểm revision trước `make` | D17. Lỗi CPU không bao giờ tới sau `make` | `exhausted_revision_counter_fails_before_any_gpu_work` (cả tạo và cập nhật: `make` không được gọi; texture, nội dung GPU, revision, sổ giữ nguyên); `exhausted_revision_counter_is_an_error_and_changes_nothing` thêm `reserve_revision` (M20, M21) |
| R1-4 (nên sửa) | Texture `Ready`, mất device: `wipe_device_lost` xoá mục khỏi sổ; `destroy` xoá khỏi bảng rồi `begin_release` trả `InvalidHandle`: người gọi nhận lỗi dù handle đã chết | D18. Huỷ sau mất device ⇒ `Ok`, slot trả lại, sổ về 0; huỷ lần hai vẫn `InvalidHandle` | `destroy_after_device_loss_is_ok_and_returns_the_slot` (`Ready` và `Pending`), `commit_after_device_loss_is_refused_and_refunded` (đổi: `begin_release` sau mất device là `Ok`) (M22, M23) |
| R1-5 | Phạm vi: ADR 0015 mô tả WP-T1 gồm tầng 1 và 3, chưa có `pending_release` hay tầng 2 | **Không làm trong r1, chờ chủ dự án.** Nguyên văn Codex ở mục 6 | — |

## 4. Kiểm chứng

### 4.1 Ánh xạ test theo ADR

| Mục ADR | Test |
|---|---|
| V1 (ADR 0013) / T-table (ADR 0015) | `resource/table/tests.rs`: khứ hồi và huỷ hai lần, ô tái dùng không làm sống lại handle cũ, handle của bộ vẽ khác, index và generation giả, ô hết generation bị loại, 1.000 vòng không phình, `iter`, revision đơn điệu và khác nhau sau mỗi lần đổi, thao tác thất bại không đổi bộ đếm, bộ đếm cạn ⇒ `Budget` mà không đổi gì |
| V2 | `srgb_round_trip_is_exact_for_every_code` (256 mã), `opaque_texels_are_unchanged_and_transparent_texels_are_zero`, `premultiplied_texels_match_the_f64_reference_within_one_step` (đủ 65 536 cặp `(c, a)`), `premultiplied_color_never_exceeds_its_straight_value` |
| V3 | `gpu_budget_is_exact_and_refusal_changes_nothing`, `cpu_scratch_budget_is_exact_and_refusal_changes_nothing` (bằng ngân sách: được; thiếu 1 byte: `Budget`, kho, sổ và revision giữ nguyên); `reserve_is_exact_at_the_gpu_and_cpu_boundary` ở mức sổ |
| T-ledger, mô hình | `reference_model_without_device_tier` (5 seed × 4.000 bước), `reference_model_with_device_tier` (3 seed × 4.000 bước) |
| T-ledger, ca cố định: hai grant mở không cùng vượt trần | `two_open_grants_cannot_jointly_exceed_the_budget` |
| … bảo trì giải phóng `pending_release` ngay trong lúc cấp (bước 4) rồi yêu cầu vẫn thất bại | `hopeless_request_evicts_nothing_but_still_runs_maintenance` (L2e: `used` giảm đúng bằng phần bảo trì trả) |
| … nhiều grant mở, một yêu cầu thất bại sau khi đuổi | `one_request_fails_after_eviction_while_other_grants_stay_open` |
| … tầng 3 từ chối sau khi tầng 1 đã cấp ⇒ tầng 1 hoàn trả | `tier3_refusal_refunds_tiers_one_and_two_in_the_same_call` (cả tầng 2) |
| … thang đúng thứ tự, gồm thả `R` trước khi bỏ primitive | `ladder_evicts_pool_then_layer_cache_then_scene_before_refusing` (tạo theo thứ tự ngược để LRU không quyết thứ tự giữa các bước) |
| … nhóm Khung không chạm `MemoryLedger` | `frame_group_never_touches_the_memory_ledger` |
| … B-1 của ADR 0014 9.5 | `device_tier_keeps_b1_and_refuses_after_the_cap_is_lowered`; mô hình kiểm B-1 sau mỗi lần cấp |
| `set_budget` hoãn (M-8) | `set_budget_is_deferred_until_applied`; thao tác `set_budget`/`apply_budget` trong mô hình |
| Đường đuổi nhận bộ lọc (chỗ gắn QĐ-14) | `pinned_and_gpu_busy_entries_are_never_evicted`, `trim_evicts_lru_unpinned_entries_down_to_the_quota`; mô hình pin ngẫu nhiên 30% mục sống ở mỗi bước |
| L3: tạo/huỷ 1.000 vòng không rò | `a_thousand_create_destroy_cycles_return_the_ledger_to_zero` (sổ, có `LayerCache` qua `MemoryLedger`), `a_thousand_create_destroy_cycles_do_not_leak` (kho texture: `Pending` và `Ready` xen kẽ) |
| QĐ-10 (luồng) | `texture_handle_is_plain_data` (`Send + Sync + Copy`) |

### 4.2 Mô hình tham chiếu (T-ledger)

`resource/ledger/tests.rs`. PRNG xorshift64* tự viết, seed cố định, không thêm dependency.

- Mô hình giữ **danh sách** mục sống, khoản chờ và grant mở. Mọi tổng (`held` theo loại,
  `reserved`, `pending_release`, `used`, CPU, phần dùng của device) được cộng lại từ đầu sau mỗi
  thao tác. Mô hình không dùng bộ đếm tăng dần, không dùng bảng tay cầm, và đuổi bằng quét tuyến
  tính.
- Tầng 3: mô hình có `MemoryLedger` riêng với ba cache trùng tên. Hai sổ nhận cùng chuỗi lời gọi
  thì cho cùng `held` và cùng `reserve_denied`, nên bất kỳ khác biệt nào ở cách gọi tầng 3 đều lộ.
- Thao tác: `try_reserve` (mọi loại; nhóm `Frame`/`Explicit`/`Retained` của 3 cache; 0–20 MiB;
  25% có CPU tạm), `commit`, thả grant chưa commit (tiêm lỗi cấp phát sau khi cấp), `release_scratch`,
  `begin_release` (gọi lần hai phải `InvalidHandle`), `touch` (submit mới), `note_completed`,
  `complete_up_to`, `set_budget` (áp ngay hoặc hoãn), đổi hồ sơ/áp lực của hai `MemoryLedger` rồi
  `trim_cache`, mất device, hạ/nâng trần device.
- Sau **mỗi** thao tác: hai bên bằng nhau tới từng byte; danh sách mục bị đuổi bằng nhau cả thứ tự,
  bước và byte (vì vậy mỗi mục bị đuổi được đếm đúng một lần). L1 và B-1 ngay sau mỗi lần cấp. L2a và
  L2e ở mỗi lần từ chối. L2b ở mỗi lần thả grant. L2c (`reserved = Σ` grant mở, `held` của cache =
  mục sống + tier3 của grant mở, các đẳng thức của device). Grant mở khác không đổi qua mọi lời gọi.
  L3 khi không còn grant mở.
- Đóng sổ cuối mỗi seed: thả mọi grant, huỷ mọi mục, hoàn tất mọi submit ⇒ `used = 0` và mọi cache
  về 0.

### 4.3 Đột biến (mutation check)

Script tạm (`wpt1_mutants.py`, không commit) chạy trên bản sao ở home1. Mỗi đột biến đổi đúng một
chỗ, chạy `cargo test -p macon-engine --lib --locked -- resource:: graphics::texture graphics::image`,
rồi khôi phục. Kết quả: **16/16 bị giết**, không có đột biến nào lỗi biên dịch.

| # | Chỗ đổi | Test đỏ (trích) |
|---|---|---|
| M1 | `table.rs` `position`: bỏ so generation | `reused_slot_does_not_resurrect_the_old_handle`, `forged_index_is_rejected_not_panicking` |
| M2 | `table.rs` `remove`: bỏ `slot.generation = next` | `reused_slot_does_not_resurrect_the_old_handle` |
| M3 | `table.rs` `bump_revision`: không ghi revision mới vào mục | `revision_is_monotonic_and_distinct_per_change` + 3 test texture |
| M4 | `ledger.rs` `refund`: bỏ `reserved -= gpu` | `reserve_is_exact_…`, `set_budget_is_deferred_…`, `commit_after_device_loss_…`, `one_request_fails_…` |
| M5 | `ledger.rs` `release_entry`: không trả hạn mức mềm | `ladder_evicts_pool_…`, `trim_evicts_…`, `a_thousand_create_destroy_cycles_…`, `one_request_fails_…` |
| M6 | `ledger.rs` ứng viên thang: bỏ bộ lọc pin | `pinned_and_gpu_busy_…`, cả hai mô hình |
| M7 | `ledger.rs` tầng 3 thất bại: không hoàn trả tầng 1 | `tier3_refusal_…`, `one_request_fails_…`, cả hai mô hình |
| M8 | `ledger.rs` thứ tự thang: chỉ theo LRU, bỏ thứ tự bước | `ladder_evicts_pool_then_layer_cache_then_scene_…`, cả hai mô hình |
| M9 | `ledger.rs` ứng viên thang: bỏ điều kiện GPU đã xong | `pinned_and_gpu_busy_…`, cả hai mô hình |
| M10 | `texture.rs` nhân alpha: bỏ nhân `a` | `premultiplied_texels_match_the_f64_reference_within_one_step` |
| M11 | `texture.rs` `resolve`: `Failed` không tăng revision | `failure_bumps_the_revision_and_refunds_the_creation_grant` |
| M12 | `texture.rs` `update`: không tăng `outstanding` | `operations_while_pending_coalesce_…`, `update_bumps_the_revision_…` |
| M13 | `texture.rs` `create`: không trả CPU tạm | `cpu_scratch_budget_is_exact_and_refusal_changes_nothing` |
| M14 | `texture.rs` `update_region`: cho vùng vượt 1 pixel | `update_region_must_lie_inside_the_texture`, `cpu_errors_leave_…` |
| M15 | `ledger.rs` `reserve`: bỏ kiểm trần cứng sau thang | `reserve_is_exact_…`, `hopeless_request_…`, `pinned_and_gpu_busy_…`, `gpu_budget_is_exact_…` |
| M16 | `ledger.rs` thang: đuổi cả khi ứng viên không đủ | `hopeless_request_…`, cả hai mô hình |

**Đột biến r1** (script tạm `wpt1_r1_mutants.py`, không commit; cùng cách chạy, lọc
`resource:: graphics::texture`): **8/8 bị giết**, không lỗi biên dịch.

| # | Chỗ đổi | Test đỏ |
|---|---|---|
| M17 | `ledger.rs` `PendingEntry::freeable`: bỏ điều kiện chủ đã xác nhận (bỏ ack) | `evicted_bytes_stay_in_used_until_the_owner_confirms_the_release`, `confirm_and_release_after_device_loss_are_ok`, 3 test thang, cả hai mô hình (bất biến `used ≥ Σ đối tượng sống`) |
| M24 | `ledger.rs` phần thiếu: không tính byte đã đuổi chờ xác nhận | `evicted_bytes_stay_…` ("no second eviction"), cả hai mô hình |
| M22 | `ledger.rs` `begin_release`: bỏ nhánh thế hệ device cũ | `destroy_after_device_loss_is_ok_and_returns_the_slot`, `commit_after_device_loss_…`, `confirm_and_release_after_device_loss_are_ok` |
| M23 | `ledger.rs` `confirm_released`: bỏ nhánh thế hệ device cũ | `confirm_and_release_after_device_loss_are_ok`, cả hai mô hình |
| M18 | `texture.rs` `settled_status`: bỏ qua lỗi cập nhật | `create_and_update_results_resolve_in_any_order_…`, `update_failure_after_a_successful_create_…`, `operations_while_pending_coalesce_…` |
| M19 | `texture.rs` `resolve`: kết quả tạo chờ cập nhật xong mới áp (gộp như bản cũ) | ba test trên |
| M20 | `texture.rs` `update`: bỏ `reserve_revision` | `exhausted_revision_counter_fails_before_any_gpu_work` |
| M21 | `texture.rs` `create`: bỏ `reserve_revision` | `exhausted_revision_counter_fails_before_any_gpu_work` |

Đột biến **tương đương** (không thể giết, đã kiểm bằng lập luận): bỏ nhánh `α = 255` hoặc `α = 0`
của `premultiply`. Nhánh chung cho cùng kết quả: `(L·255 + 127) / 255 = L` và
`encode[decode[c]] = c`; với `α = 0` thì mọi kênh bằng 0. Hai nhánh đó chỉ là đường tắt.

## 5. Ngân sách và số đo

Máy: home1, Intel Xeon E5-2660 v4 @ 2,00 GHz (28 luồng, dùng chung, `nice -n 10`), rustc 1.100.1,
`--release`. Đây **không** phải máy tham chiếu của ADR (Ryzen 7 5700X). Số chỉ để so bậc.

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
  vào sổ, kiểm health trước thao tác, error scope ⇒ `resolve` (WP-T2). Trường mới của
  `ResourceStats`/`Diagnostics` (`textures`, `texture_bytes`, `pending_release_bytes`,
  `images_skipped`) chưa thêm vì WP này giữ 0 thay đổi `pub` (WP-T2/T3).
- QĐ-14 (`FramePins`, PL1, nợ `pinned_over_quota_bytes`) và chuyển mục pool `Frame → Retained` cuối
  khung (đặt trước tầng 3 cho mục rảnh) thuộc WP-RT1. Đường đuổi đã nhận `&dyn Evictable`.
- `pending_release` và bảo trì phụ thuộc M-3 và M-9; tầng 2 phụ thuộc M-4 (ADR 0014, chờ duyệt). Sổ
  cài theo hướng "được duyệt"; phương án lùi khi bị bác chưa cài.
- **Chờ chủ dự án (Codex wp-t1-r1, mục 5, nguyên văn):** "Nên sửa | [ADR 0015](/D:/maconsw/wt/eng-wpt1/docs/adr/0015-gpu-resource-contract.md:81) | ADR mô tả WP-T1 gồm tầng 1 và 3, **chưa có** `pending_release` hay tầng 2; thay đổi này đã cài cả hai ([ledger.rs:299](/D:/maconsw/wt/eng-wpt1/crates/macon-engine/src/resource/ledger.rs:299), [ledger.rs:388](/D:/maconsw/wt/eng-wpt1/crates/macon-engine/src/resource/ledger.rs:388)). Báo cáo thay đổi xác nhận tầng 2 mặc định tắt ([WP-T1.md:36](/D:/maconsw/wt/eng-wpt1/changes/WP-T1.md:36)). Chưa xác minh có quyết định mới cho phép mở rộng phạm vi này. | Đối chiếu quyết định phạm vi được duyệt và cập nhật tài liệu tương ứng, hoặc đưa phần vượt phạm vi về WP được chỉ định." r1 không đổi phạm vi này.
- D15 lệch chữ ADR 0015 QĐ-4 L2d (đuổi rồi bảo trì trả byte trong cùng lời gọi). ADR chưa sửa: việc của chủ dự án.
- `fixed_scene_stats_are_pinned` (`tests/resource_snapshot.rs`) đỏ trên home1 ở lệnh cổng
  `--skip offscreen_`. Brief `e-d1.md` của PM ghi nó đỏ sẵn trên Linux/lavapipe, kể cả trên `main`.
  Tôi **không** tự chạy trên `main` để xác nhận. Lệnh cổng của PM (`--skip
  fixed_scene_stats_are_pinned`) không có test nào đỏ.
- Số đo chỉ có trên home1 (không phải máy tham chiếu), chỉ có bản release.
- Không chạy GPU, cửa sổ hay golden: WP này không đụng đường vẽ.

## 7. Lệnh đã chạy

Cục bộ: chỉ `cargo fmt --all`, `python tools/generate_codemap.py` và
`python tools/generate_codemap.py --check` ("CODEMAP: khớp mã").

Trên home1 (`bash /d/maconsw/pm/tools/remote-check.sh /d/maconsw/wt/eng-wpt1 eng-wpt1 "…"`), lượt
cuối, `REMOTE_EXIT=0`:

```sh
cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings \
  && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked \
  && cargo test --workspace --locked -- --skip offscreen_ 2>&1 | grep -E "^test result|FAILED|panicked|^error" \
  && python3 tools/check_boundaries.py
# fmt, clippy, doc: xanh. Lib: 552 passed, 0 failed, 6 ignored. Mọi tệp test tích hợp xanh trừ
# fixed_scene_stats_are_pinned (mục 6). check_boundaries: "Ranh giới kiến trúc: OK".
cargo test --workspace --locked -- --skip fixed_scene_stats_are_pinned
# Không có FAILED; lib 554 passed (gồm cả test offscreen_).
python3 wpt1_mutants.py                     # 16/16 KILLED (M10, M13 chạy lại sau F11: KILLED)
# r1:
cargo test -p macon-engine --lib --locked -- resource:: graphics::texture   # 63 passed, 0 failed
python3 wpt1_r1_mutants.py                  # 8/8 KILLED
cargo test --release -p macon-engine --lib --locked -- --ignored --nocapture lookup_timing premultiply_report
```
