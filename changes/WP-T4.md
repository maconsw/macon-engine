# WP-T4: thống kê texture, tài liệu và ghi chú phát hành (kế hoạch, BƯỚC 0)

ENGINE-FX-PLAN hàng WP-T4. Nguồn: ADR 0013 QĐ-11, ADR 0015 mục 4.2, `changes/WP-T3.md`. Mã đọc bằng Strix ở `1cc7927`.
Các bảng giữa `<!-- gen:… -->` do `changes/WP-T3-model/check_plan.py --write` sinh.

KHÔNG làm: `Diagnostics::images_skipped` (WP-IMG, câu hỏi Q5 của `changes/WP-T3.md`); đổi nghĩa trường cũ; đổi kế toán
của pool (#195).

## 1. Hiện trạng

- `ResourceStats` (`resource/mod.rs:174`) là `#[non_exhaustive]`, dựng ở đúng một chỗ: `Gpu::stats`
  (`gpu/context.rs:1059`). Thêm trường là cộng thêm.
- `Diagnostics::effects_skipped` và `effects_degraded` của ADR 0015 4.2 **đã có** (`resource/mod.rs:143`, `:149`).
- `gpu_bytes_held` đã gồm mọi byte của kho texture, kể cả byte chờ trả. WP này chỉ tách nó ra để đọc được.

## 2. Mục công khai và nghĩa

<!-- gen:items-t4 -->
| Mục `pub` mới | Nguồn | Bước giao | Bước dùng đầu tiên | Trước bước giao, test dùng |
|---|---|---|---|---|
| `ResourceStats::textures` | ADR 0015 4.2 | t4a | t4a | `TextureStore::len` |
| `ResourceStats::texture_bytes` | ADR 0015 4.2 | t4a | t4a | `ResourceLedger::snapshot` |
| `ResourceStats::pending_release_bytes` | ADR 0015 4.2 | t4a | t4a | `ResourceLedger::pending_release` |
| `ResourceStats::gpu_layer_bytes` | ADR 0015 4.2 | t4b | t4b | `TargetPool::bytes` |
| `ResourceStats::transient_peak_bytes` | ADR 0015 4.2 | t4b | t4b | `FrameWork::transient_peak_bytes` |
<!-- /gen -->

| Trường | Nghĩa chính xác | Khi không có |
|---|---|---|
| `textures` | Số tay cầm sống của ứng dụng, gồm cả `Pending` và `Failed` (chưa huỷ) | 0 |
| `texture_bytes` | Byte GPU của các texture đó: `held + reserved` của sổ kho | 0 |
| `pending_release_bytes` | Byte đã vô hiệu mà engine chưa xử lý xong: chờ GPU, hoặc GPU đã xong nhưng engine chưa rút tiến độ (`changes/WP-T3.md` 4.4). Hôm nay chỉ kho texture; thêm pool khi #195 có sổ pool | 0 |
| `gpu_layer_bytes` | Byte engine giữ qua khung và bỏ được: `R` cộng ô của pool, đọc từ `TargetPool::bytes` (`gpu/targets.rs:472`), nơi `R` được đếm đúng một lần. Cache lớp cộng thêm khi có WP-FXCACHE | 0 |
| `transient_peak_bytes` | Đỉnh byte target tạm của khung gần nhất, cùng nguồn với `FrameStats::transient_peak_bytes` (`profile.rs:351`), có ở mọi mức đo | 0 trước khung đầu |

Bất biến:

- **S1** `texture_bytes` và `pending_release_bytes` không chồng nhau; tổng hai số ≤ `gpu_bytes_held`.
- **S2** Sổ kho: `texture_bytes + phần chờ của kho = TextureStore::bytes()` sau mọi thao tác.
- **S3** `textures = 0` ⇒ `texture_bytes = 0`. Phần chờ của kho bằng 0 sau khi **engine đã xử lý** việc GPU xong một submit
  sau lần huỷ cuối. GPU xong mà engine chưa xử lý thì phần chờ còn nguyên (S5: đọc không `poll`).
- **S4** `gpu_layer_bytes ≥ scene_target_bytes`.
- **S5** Đọc thống kê là O(1), không khoá GPU và không `poll`. `Context::resource_stats` vẫn là ảnh chụp đầu sự kiện: texture
  tạo trong chính sự kiện đó chưa thấy. Tài liệu phải nói rõ.

| Thao tác hoặc thời điểm | `textures` | `texture_bytes` | phần chờ của kho |
|---|---|---|---|
| Tạo được nhận | tăng một | tăng cỡ texture | không đổi (\*) |
| Tạo hoặc cập nhật bị từ chối | không đổi | không đổi | không đổi (\*) |
| `create_texture_blocking` hỏng sau khi được nhận | không đổi | không đổi | tăng cỡ texture (\*); mất device: về 0 |
| Cập nhật được nhận | không đổi | không đổi | không đổi (\*) |
| `Ready`, `Failed` | không đổi | không đổi | không đổi |
| Huỷ | giảm một | giảm cỡ texture | tăng cỡ texture |
| GPU xong submit sau lần huỷ, engine **chưa** xử lý | không đổi | không đổi | **không đổi** |
| Engine xử lý lần xong đó: cửa sổ ở lượt phát, đầu lần thử vẽ, hoặc lần tạo thiếu chỗ; offscreen ở cuối `render` | không đổi | không đổi | giảm cỡ texture |
| Mất device, engine chưa ghi nhận | không đổi | không đổi | không đổi |
| Engine ghi nhận mất device: lượt phát, lần thử vẽ, tạo, cập nhật, huỷ | không đổi tới khi huỷ | không đổi tới khi huỷ | về 0 |
| Huỷ sau mất device | giảm một | giảm cỡ texture | 0 ngay khi lời gọi trả về |

(\*) Lời gọi có thể đồng thời xử lý khoản chờ **cũ**: tạo khi thiếu chỗ rút tiến độ hoặc chờ GPU, tạo và cập nhật khi chạm trần
upload chờ GPU. Khi đó phần chờ giảm thêm đúng các khoản đã xong. Bảng là phần chờ của kho texture; `pending_release_bytes` bằng nó
cho tới khi #195 cộng phần của pool (mục 6).

## 3. Test

<!-- gen:tests-t4 -->
| Mã | Test | Bước | Loại | Mục `pub` dùng | Đường nội bộ | Tiêu chí |
|---|---|---|---|---|---|---|
| T48 | `texture_fields_follow_the_life_cycle` | t4a | GPU lavapipe | `ResourceStats::textures`, `ResourceStats::texture_bytes`, `ResourceStats::pending_release_bytes` | — | QĐ-11, S3 |
| T49 | `texture_fields_never_overlap` | t4a | GPU lavapipe | `ResourceStats::textures`, `ResourceStats::texture_bytes`, `ResourceStats::pending_release_bytes` | — | QĐ-11, S1, S2 |
| T50 | `stats_snapshot_is_taken_before_the_event` | t4a | GPU lavapipe | `ResourceStats::textures`, `ResourceStats::texture_bytes`, `ResourceStats::pending_release_bytes` | — | S5 |
| T51 | `resource_stats_cost_timing` | t4a | đo (`#[ignore]`) | `ResourceStats::textures`, `ResourceStats::texture_bytes`, `ResourceStats::pending_release_bytes` | — | P8, S5 |
| T52 | `gpu_layer_bytes_sums_what_the_pool_keeps` | t4b | GPU lavapipe | `ResourceStats::gpu_layer_bytes` | — | 4.2, S4 |
| T53 | `transient_peak_equals_the_last_frame_stats` | t4b | GPU lavapipe | `ResourceStats::transient_peak_bytes` | — | 4.2 |
| cũ | `fixed_scene_stats_are_pinned` | t4a | đã có, mở rộng ở t4a và t4b | — | — | trường cũ giữ giá trị |
<!-- /gen -->

- `texture_fields_follow_the_life_cycle` đi qua từng hàng của bảng trên và so **từng trường** của `ResourceStats` với giá
  trị viết tay. Hai hàng "GPU xong" và "engine xử lý" kiểm ở hai thời điểm riêng, trên `window_gpu`: chờ GPU bằng `poll` của
  device mà không rút ô tiến độ, đọc thống kê, rồi mới rút. Phần này là test nội bộ của crate vì API công khai không tách được
  hai mốc. Phần còn lại
  nằm ở `tests/resource_snapshot.rs` (đã có trong `GPU_TESTS`) cùng test S1–S3.
- `fixed_scene_stats_are_pinned` là test đã có nhưng phải **mở rộng**, không chạy lại nguyên trạng. t4a thêm: `textures` và
  `texture_bytes` bằng 0 ở cảnh không texture; `pending_release_bytes` bằng phần chờ của pool, hôm nay là 0. t4b thêm: hai
  trường mới có giá trị tính tay từ kích thước viewport của cảnh.

## 4. Ngân sách hiệu năng (đăng ký trước khi đo)

| Mã | Đo gì | Ngưỡng | Đo bằng | Máy |
|---|---|---|---|---|
| P8 | Thời gian thêm của một lần `resource_stats` với 10.000 texture sống so với 0 | p50 ≤ +100 ns (đề xuất) | `resource_stats_cost_timing` | home1, lavapipe |
| P4 | Khung không dùng texture, như `changes/WP-T3.md` | p95 ≤ +5% | `frame_report` | home1, lavapipe |

`ResourceLedger::snapshot` có một phép cộng theo số phiếu chưa nộp. Kho nộp phiếu ngay khi huỷ nên số đó nhiều nhất là
một; nếu P8 trượt thì đọc thẳng các tổng có sẵn của sổ.

## 5. Thang bước

| Bước | Nội dung | Hoàn thành khi |
|---|---|---|
| **t4a** | Ba trường của ADR 0013 QĐ-11 trong `Gpu::stats`; sửa `///` của `gpu_bytes_held` | S1–S3, S5; P8; cổng đầy đủ xanh |
| **t4b** | `gpu_layer_bytes`, `transient_peak_bytes` | S4; không đọc `PoolBook::held` (`gpu/targets/book.rs:763`): đó là byte đặt trước danh nghĩa, không phải bộ nhớ GPU thật |
| **t4c** | Ví dụ `texture_window` in các trường mới; `docs/SDK.md` bảng thống kê; `docs/RELEASE_NOTES.md`; `check_user_docs`; `engine_contract` của macon-ui | `engine-compat` xanh trên commit cuối, trước khi merge |

Cần WP-T3 xong t3c (byte chờ trả đúng trên cửa sổ) trước t4a, và xong t3g trước t4c. t4a và t4b không phụ thuộc nhau.

**Ghi chú phát hành:** các mục `pub` mới của hai WP; `Context` thao tác tài nguyên có hiệu lực ngay; headless cần adapter khi
tạo tài nguyên; `gpu_bytes_held` tăng theo texture và byte chờ trả, nên ngân sách sát có thể bỏ primitive khác sớm hơn;
commit cuối trước thay đổi để người dùng ghim.

**`engine_contract`:** thêm ca trong repo macon-ui, không ở repo này. Ca tối thiểu: ứng dụng UI không vẽ và không tạo texture vẫn
chạy khi thiếu adapter; `match` trên `PlatformEvent` có nhánh `_` nên biến thể mới không làm hỏng biên dịch; `textures` và
`texture_bytes` bằng 0 khi UI không dùng texture. `pending_release_bytes` chỉ được so với 0 khi chưa có pb2 của #195: sau đó
đổi kích thước cửa sổ cũng làm nó khác 0 dù không có texture nào. Tôi **chưa đọc** repo macon-ui khi soạn kế hoạch này: WP triển khai phải đối chiếu tên test và cách
chạy `engine-compat` trước t4c.

## 6. Tương tác với #195

| Trường | #195 chưa có pb2 | Sau pb2 |
|---|---|---|
| `pending_release_bytes` | Chỉ kho texture | Cộng `pending_release` của sổ pool, qua `accounted()` |
| `gpu_layer_bytes` | `TargetPool::bytes` | Cùng nghĩa, đọc từ sổ pool; byte chờ của pool **không** tính ở đây |

Bên merge sau sửa phép cộng, test S1, và mọi chỗ so `pending_release_bytes` với 0 (`fixed_scene_stats_are_pinned`, `engine_contract`). Kế hoạch #195 giữ quy tắc "một nơi đọc" cho byte pool, nên t4b phải đi qua đúng hàm đó
nếu pb2 đã merge. Không cần #195 để bắt đầu WP-T4.

## 7. Câu hỏi cho chủ dự án

| # | Câu hỏi | Khuyến nghị | Hệ quả |
|---|---|---|---|
| **Q7** | Có giao `gpu_layer_bytes` và `transient_peak_bytes` ngay ở WP-T4 không? ADR 0015 4.2 đã duyệt chúng, nhưng không liên quan texture, và `transient_peak_bytes` đã có trong `FrameStats` | **Có**, ở bước riêng t4b | Hoãn: Beta vẫn đủ cho Texture API; t4b tách khỏi WP mà t4a, t4c không đổi |

`images_skipped`: xem Q5 của `changes/WP-T3.md`.

## 8. Việc chuyển sang WP triển khai

- `transient_peak_bytes` khi khung bị bỏ trước submit hoặc vẽ lại vì atlas đầy: giữ số của lần thử gần nhất, như `FrameStats`.
- Các mẫu dựng `ResourceStats` trong test của macon-ui, nếu có.
