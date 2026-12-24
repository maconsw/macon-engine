# WP-T4: thống kê texture, tài liệu và ghi chú phát hành (kế hoạch, BƯỚC 0)

ENGINE-FX-PLAN hàng WP-T4. Nguồn: ADR 0013 QĐ-11, ADR 0015 mục 4.2, `changes/WP-T3.md`. Mã đọc bằng Strix ở `4214f36`.
Các bảng giữa `<!-- gen:… -->` do `changes/WP-T3-model/check_plan.py --write` sinh.

KHÔNG làm: `Diagnostics::images_skipped` (WP-IMG, Q5 ở `changes/WP-T3.md` mục 12); đổi nghĩa trường cũ; đổi kế toán
của pool (#195).

**Phạm vi Beta:** t4a và t4c, tức ba trường của ADR 0013 QĐ-11. Bước t4b (`gpu_layer_bytes`, `transient_peak_bytes`) hoãn sau Beta (mục 7); phần
thiết kế của nó giữ lại ở đây cho lúc làm.

## 1. Hiện trạng

- `ResourceStats` (`resource/mod.rs:179`) là `#[non_exhaustive]`, dựng ở đúng một chỗ: `Gpu::stats`
  (`gpu/context.rs:1132`). Thêm trường là cộng thêm.
- `Diagnostics::effects_skipped` và `effects_degraded` của ADR 0015 4.2 **đã có** (`resource/mod.rs:143`, `:149`).
- `gpu_bytes_held` đã gồm mọi byte của kho texture, kể cả byte chờ trả. WP này chỉ tách nó ra để đọc được.

## 2. Mục công khai và nghĩa

<!-- gen:items-t4 -->
| Mục `pub` mới | Nguồn | Bước giao | Bước dùng đầu tiên | Trước bước giao, test dùng |
|---|---|---|---|---|
| `ResourceStats::textures` | ADR 0015 4.2 | t4a | t4a | `TextureStore::len` |
| `ResourceStats::texture_bytes` | ADR 0015 4.2 | t4a | t4a | `ResourceLedger::snapshot` |
| `ResourceStats::pending_release_bytes` | ADR 0015 4.2 | t4a | t4a | `ResourceLedger::pending_release` |
| `ResourceStats::gpu_layer_bytes` | ADR 0015 4.2 | t4b (sau Beta) | t4b | `TargetPool::bytes` |
| `ResourceStats::transient_peak_bytes` | ADR 0015 4.2 | t4b (sau Beta) | t4b | `FrameWork::transient_peak_bytes` |
<!-- /gen -->

| Trường | Nghĩa chính xác | Khi không có |
|---|---|---|
| `textures` | Số tay cầm sống của ứng dụng, gồm cả `Pending` và `Failed` (chưa huỷ) | 0 |
| `texture_bytes` | Byte GPU của các texture đó: `held + reserved` của sổ kho | 0 |
| `pending_release_bytes` | Byte đã vô hiệu mà engine chưa xử lý xong: chờ GPU, hoặc GPU đã xong nhưng engine chưa rút tiến độ (`changes/WP-T3.md` 4.4). Hôm nay chỉ kho texture; thêm pool khi #195 có sổ pool | 0 |
| `gpu_layer_bytes` | Byte engine giữ qua khung và bỏ được: `R` cộng ô của pool, đọc từ `TargetPool::bytes` (`gpu/targets.rs:487`), nơi `R` được đếm đúng một lần. Cache lớp cộng thêm khi có WP-FXCACHE | 0 |
| `transient_peak_bytes` | Đỉnh byte target tạm của khung gần nhất, cùng nguồn với `FrameStats::transient_peak_bytes` (`profile.rs:352`), có ở mọi mức đo | 0 trước khung đầu |

Bất biến:

- **S1** `texture_bytes` và `pending_release_bytes` không chồng nhau; tổng hai số ≤ `gpu_bytes_held`.
- **S2** Sổ kho: `texture_bytes + phần chờ của kho = TextureStore::bytes()` sau mọi thao tác.
- **S3** `textures = 0` ⇒ `texture_bytes = 0`. Phần chờ của kho bằng 0 sau khi **engine đã xử lý** việc GPU xong một submit
  sau lần huỷ cuối. GPU xong mà engine chưa xử lý thì phần chờ còn nguyên (S5: đọc không `poll`).
- **S4** (sau Beta, t4b) `gpu_layer_bytes ≥ scene_target_bytes`.
- **S5** Đọc thống kê là O(1), không khoá GPU và không `poll`. `Context::resource_stats` vẫn là ảnh chụp đầu sự kiện: texture
  tạo trong chính sự kiện đó chưa thấy. Tài liệu phải nói rõ.

Vòng đời của ba trường ở t4a, chiếu từ cùng nguồn với `changes/WP-T3.md` 3.3 (tên trạng thái ở 3.1). Các cột số là thay đổi trong
thao tác. "Phần chờ của kho" bằng `pending_release_bytes` cho tới khi #195 cộng phần của pool (mục 6).

<!-- gen:life -->
| Thao tác hoặc thời điểm | Trạng thái | Lời gọi | `textures` | `texture_bytes` | Phần chờ của kho | Đã ghi nhận mất device | Kiểm bằng |
|---|---|---|---|---|---|---|---|
| `create` | P PU R D0 D | nhận | +1 | +cỡ texture | 0 | — | T59, t4a, công khai |
| `create` | F DG X | nhận | +1 | +cỡ texture | 0 | — | T60, t4a, trong crate |
| `create_blocking` | P PU R D0 D | nhận | +1 | +cỡ texture | 0 | — | T59, t4a, công khai |
| `create_blocking` | F DG X | nhận | +1 | +cỡ texture | 0 | — | T60, t4a, trong crate |
| `create` | L LP | từ chối hoặc hỏng | 0 | 0 | 0 | có | T60, t4a, trong crate |
| `create_blocking` | L LP | từ chối hoặc hỏng | 0 | 0 | 0 | có | T60, t4a, trong crate |
| `create` | LD | từ chối hoặc hỏng | 0 | 0 | −cỡ texture | có | T60, t4a, trong crate |
| `create_blocking` | LD | từ chối hoặc hỏng | 0 | 0 | −cỡ texture | có | T60, t4a, trong crate |
| `create` (`OutOfMemory`) | E | nhận | +1 | +cỡ texture | 0 | — | T60, t4a, trong crate |
| `create` (`Validation`) | E | nhận | +1 | +cỡ texture | 0 | — | T60, t4a, trong crate |
| `create` (`DeviceLost`) | E | nhận | +1 | +cỡ texture | 0 | **không** | T60, t4a, trong crate |
| `create_blocking` (`OutOfMemory`) | E | từ chối hoặc hỏng | 0 | 0 | +cỡ texture | — | T60, t4a, trong crate |
| `create_blocking` (`Validation`) | E | từ chối hoặc hỏng | 0 | 0 | +cỡ texture | — | T60, t4a, trong crate |
| `create_blocking` (`DeviceLost`) | E | từ chối hoặc hỏng | 0 | 0 | 0 | có | T60, t4a, trong crate |
| `create` | B BS | từ chối hoặc hỏng | 0 | 0 | 0 | — | T60, t4a, trong crate |
| `create_blocking` | B | từ chối hoặc hỏng | 0 | 0 | 0 | — | T60, t4a, trong crate |
| `create` | BD BG | nhận | +1 | +cỡ texture | −cỡ texture | — | T60, t4a, trong crate |
| `create` | BSG | từ chối hoặc hỏng | 0 | 0 | −cỡ texture | — | T60, t4a, trong crate |
| `update` | P PU R | nhận | 0 | 0 | 0 | — | T59, t4a, công khai |
| `update_blocking` | P PU R | nhận | 0 | 0 | 0 | — | T59, t4a, công khai |
| `update` | F DG X | từ chối hoặc hỏng | 0 | 0 | 0 | — | T60, t4a, trong crate |
| `update_blocking` | F DG X PV | từ chối hoặc hỏng | 0 | 0 | 0 | — | T60, t4a, trong crate |
| `update` | D0 D PC | từ chối hoặc hỏng | 0 | 0 | 0 | — | T59, t4a, công khai |
| `update_blocking` | D0 D PC | từ chối hoặc hỏng | 0 | 0 | 0 | — | T59, t4a, công khai |
| `update` | L LP | từ chối hoặc hỏng | 0 | 0 | 0 | có | T60, t4a, trong crate |
| `update_blocking` | L LP | từ chối hoặc hỏng | 0 | 0 | 0 | có | T60, t4a, trong crate |
| `update` | LD | từ chối hoặc hỏng | 0 | 0 | −cỡ texture | có | T60, t4a, trong crate |
| `update_blocking` | LD | từ chối hoặc hỏng | 0 | 0 | −cỡ texture | có | T60, t4a, trong crate |
| `update` (`OutOfMemory`) | R | nhận | 0 | 0 | 0 | — | T60, t4a, trong crate |
| `update` (`Validation`) | R | nhận | 0 | 0 | 0 | — | T60, t4a, trong crate |
| `update` (`DeviceLost`) | R | nhận | 0 | 0 | 0 | **không** | T60, t4a, trong crate |
| `update_blocking` (`OutOfMemory`) | R | từ chối hoặc hỏng | 0 | 0 | 0 | — | T60, t4a, trong crate |
| `update_blocking` (`Validation`) | R | từ chối hoặc hỏng | 0 | 0 | 0 | — | T60, t4a, trong crate |
| `update_blocking` (`DeviceLost`) | R | từ chối hoặc hỏng | 0 | 0 | 0 | có | T60, t4a, trong crate |
| `destroy` | P PU R | nhận | −1 | −cỡ texture | +cỡ texture | — | T59, t4a, công khai |
| `destroy` | F | nhận | −1 | −cỡ texture | +cỡ texture | — | T60, t4a, trong crate |
| `destroy` | D0 D | từ chối hoặc hỏng | 0 | 0 | 0 | — | T59, t4a, công khai |
| `destroy` | DG X | từ chối hoặc hỏng | 0 | 0 | 0 | — | T60, t4a, trong crate |
| `destroy` | L LP | nhận | −1 | −cỡ texture | 0 | có | T60, t4a, trong crate |
| `destroy` | LD | từ chối hoặc hỏng | 0 | 0 | 0 | **không** | T60, t4a, trong crate |
| hàm đọc | P PU R D0 D | — | 0 | 0 | 0 | — | T59, t4a, công khai |
| hàm đọc | F DG X | — | 0 | 0 | 0 | — | T60, t4a, trong crate |
| hàm đọc | L LP LD | — | 0 | 0 | 0 | **không** | T60, t4a, trong crate |
| lượt phát | P PU R F D0 D X | — | 0 | 0 | 0 | — | T63, t4c, trong crate |
| lượt phát | DG | — | 0 | 0 | −cỡ texture | — | T63, t4c, trong crate |
| lượt phát | L LP | — | 0 | 0 | 0 | có | T63, t4c, trong crate |
| lượt phát | LD | — | 0 | 0 | −cỡ texture | có | T63, t4c, trong crate |
| lần thử vẽ | P PU PE PV R F D0 X D Fo | — | 0 | 0 | 0 | — | T60, t4a, trong crate |
| lần thử vẽ | DG | — | 0 | 0 | −cỡ texture | — | T60, t4a, trong crate |
| lần thử vẽ | L LP LPo | — | 0 | 0 | 0 | có | T60, t4a, trong crate |
| lần thử vẽ | LD | — | 0 | 0 | −cỡ texture | có | T60, t4a, trong crate |
| lần thử vẽ | Po | — | 0 | 0 | 0 | — | T59, t4a, công khai |
| lần thử vẽ | Do | — | 0 | 0 | −cỡ texture | — | T59, t4a, công khai |
| GPU xong | P PU R F D0 D DG X | — | 0 | 0 | 0 | — | T60, t4a, trong crate |
| GPU xong | L LP LD | — | 0 | 0 | 0 | **không** | T60, t4a, trong crate |
| mất device | P PU R F D0 D DG X | — | 0 | 0 | 0 | **không** | T60, t4a, trong crate |
<!-- /gen -->

Bảng không có hàng nào chạm trần upload 64 MiB: khi đó tạo và cập nhật rút tiến độ, rồi chờ GPU nếu vẫn vượt trần, nên phần chờ
**cũ** cũng có thể về. Byte upload không nằm trong trường nào ở mục 2, cũng không nằm trong `gpu_bytes_held` (`changes/WP-T3.md` 4.4).

"Lần thử vẽ" là lần thử có submit. Lần thử bị bỏ trước submit không làm phần chờ của D và Do giảm.

## 3. Test

<!-- gen:tests-t4 -->
| Mã | Test | Bước | Loại | Mục `pub` dùng | Đường nội bộ | Nơi | Tiêu chí |
|---|---|---|---|---|---|---|---|
| T59 | `texture_fields_follow_the_life_cycle` | t4a | GPU lavapipe | 6 mục | — | công khai | QĐ-11, S3 |
| T60 | `texture_fields_match_the_internal_rows` | t4a | GPU lavapipe | 6 mục | `window_gpu`, `Gpu::open_texture_attempt`, `TextureStore::simulate_device_lost`, `TextureStore::drain_progress` | trong crate | QĐ-11, S3 |
| T61 | `texture_fields_never_overlap` | t4a | GPU lavapipe | `ResourceStats::textures`, `ResourceStats::texture_bytes`, `ResourceStats::pending_release_bytes` | `TextureStore::bytes` | trong crate | QĐ-11, S1, S2 |
| T62 | `resource_stats_cost_timing` | t4a | đo (`#[ignore]`) | `ResourceStats::textures`, `ResourceStats::texture_bytes`, `ResourceStats::pending_release_bytes` | — | trong crate | P8 |
| T63 | `texture_fields_settle_at_the_event_turn` | t4c | GPU lavapipe | `ResourceStats::textures`, `ResourceStats::texture_bytes`, `ResourceStats::pending_release_bytes` | `window_gpu`, `TextureStore::simulate_device_lost`, `Gpu::next_texture_report` | trong crate | QĐ-11, S3 |
| T64 | `stats_snapshot_is_taken_before_the_event` | t4c | GPU lavapipe | 4 mục | — | công khai | S5 |
| T65 | `gpu_layer_bytes_sums_what_the_pool_keeps` | t4b (sau Beta) | GPU lavapipe | `ResourceStats::gpu_layer_bytes` | — | công khai | 4.2, S4 |
| T66 | `transient_peak_equals_the_last_frame_stats` | t4b (sau Beta) | GPU lavapipe | `ResourceStats::transient_peak_bytes` | — | công khai | 4.2 |
| cũ | `fixed_scene_stats_are_pinned` | t4a | đã có, mở rộng ở t4a | — | — | — | trường cũ giữ giá trị |
<!-- /gen -->

- Ba test chia nhau **mọi** hàng của bảng ở mục 2, so từng trường của `ResourceStats` với giá trị trong bảng:
  - `texture_fields_follow_the_life_cycle` (t4a, `tests/resource_snapshot.rs`, đã có trong `GPU_TESTS`): hàng dựng được bằng API công
    khai của `OffscreenRenderer`, gồm cả hai hàm `*_blocking` thành công. Vì vậy t4a cần t3d;
  - `texture_fields_match_the_internal_rows` (t4a, trong crate): hàng cần tiêm lỗi, mất device giả, hoặc hai mốc "GPU xong" và "engine
    rút tiến độ" tách nhau. Hai mốc kiểm trên `window_gpu`: chờ GPU bằng `poll` của device mà không rút ô tiến độ, đọc
    thống kê, rồi mới rút;
  - `texture_fields_settle_at_the_event_turn` (t4c, trong crate): hàng "lượt phát", chỉ có từ t3f.
- **T61 đạt qua T60 và T63**, không có hàm test riêng tên `texture_fields_never_overlap`. Cả hai đọc ba trường bằng helper
  `texture_fields` (`src/gpu/window_texture_tests.rs`); mỗi lần đọc, helper kiểm `texture_bytes + pending_release_bytes` bằng
  `TextureStore::bytes()` (S2) và không quá `gpu_bytes_held` (S1).
- `stats_snapshot_is_taken_before_the_event` ở t4c, vì phải tạo texture trong một sự kiện.
- `fixed_scene_stats_are_pinned` là test đã có nhưng phải **mở rộng**, không chạy lại nguyên trạng. t4a thêm: `textures` và
  `texture_bytes` bằng 0 ở cảnh không texture; `pending_release_bytes` bằng phần chờ của pool, hôm nay là 0. Sau Beta, t4b thêm: hai
  trường mới có giá trị tính tay từ kích thước viewport của cảnh.

## 4. Ngân sách hiệu năng (đăng ký trước khi đo)

<!-- gen:perf-t4 -->
| Mã | Đo gì | Ngưỡng | Số nền | Phép so | Máy |
|---|---|---|---|---|---|
| P8 | Thời gian thêm của một lần `resource_stats` với 10.000 texture sống so với 0 | p50 ≤ +100 ns (đề xuất) | không cần | t4a: `resource_stats_cost_timing` | home1, lavapipe |
<!-- /gen -->

P4 (khung không dùng texture) chạy lại ở t4a; ngưỡng và số nền ở bảng của `changes/WP-T3.md` mục 8.

`ResourceLedger::snapshot` có một phép cộng theo số phiếu chưa nộp. Kho nộp phiếu ngay khi huỷ nên số đó nhiều nhất là
một; nếu P8 trượt thì đọc thẳng các tổng có sẵn của sổ.

**P8: CHƯA ĐO** (#380). T62 đã có ở `src/offscreen/texture_tests.rs`. Nó đo `OffscreenRenderer::resource_stats`, tức
`Gpu::stats`; `Context::resource_stats` chỉ trả ảnh chụp nên không phụ thuộc số texture. Đã chạy thử trên home1 ở bản debug,
cổng thường (không độc quyền): test chạy được, và một đột biến tạm thêm vòng lặp theo số texture vào `Gpu::stats` cho hiệu
khoảng +208 µs (bản đúng: −0,2 ns). Số debug không dùng để kết luận.

Cách kiểm P8 (đề xuất, viết trước khi có số bản release; quy tắc lấy theo P2 ở `docs/research/beta-budgets.md` 1.2, 1.3):

- home1, cổng độc quyền, máy vắng (loadavg 1 phút < 0,30, chờ tối đa 30 phút), `LP_NUM_THREADS=4`. Dựng trước bằng
  `cargo test --release -p macon-engine --locked --lib resource_stats_cost_timing --no-run`.
- Bảy tiến trình, mỗi tiến trình một lần:
  `MACON_REQUIRE_GPU=1 taskset -c 24-27 cargo test --release -p macon-engine --locked --lib resource_stats_cost_timing -- --ignored --nocapture`.
  Tiến trình có tải ngoài ≥ 1 lõi thì loại; cần ≥ 5 tiến trình sạch. Một lượt, không đo lại để chọn số.
- Mỗi tiến trình, theo khoảng tin cậy của dòng `resource_stats_cost`: đạt khi cận trên ≤ +100 ns; trượt khi cận dưới > +100 ns;
  còn lại không kết luận được. Khoảng của `resource_stats_control` phải nằm trong ±100 ns, nếu không thì không kết luận được.
  Mọi tiến trình sạch phải cùng kết luận.

## 5. Thang bước

| Bước | Nội dung | Hoàn thành khi |
|---|---|---|
| **t4a** | Ba trường của ADR 0013 QĐ-11 trong `Gpu::stats`; sửa `///` của `gpu_bytes_held` | S1–S3; P4, P8; cổng đầy đủ xanh |
| **t4b** | **Sau Beta.** `gpu_layer_bytes`, `transient_peak_bytes`, kèm tài liệu, ví dụ và ghi chú phát hành của chính chúng | S4; không đọc `PoolBook::held` (`gpu/targets/book.rs:790`): đó là byte đặt trước danh nghĩa, không phải bộ nhớ GPU thật |
| **t4c** | Ví dụ `texture_window` in ba trường của t4a; `docs/SDK.md` bảng thống kê; `docs/RELEASE_NOTES.md`; `check_user_docs`; `engine_contract` của macon-ui | S5; hàng "lượt phát" của bảng ở mục 2; `engine-compat` xanh trên commit cuối, trước khi merge |

Phụ thuộc (bảng sinh ở `changes/WP-T3.md` mục 9):

- t4a cần t3d: byte chờ trả đúng trên cửa sổ từ t3c, bản blocking của `OffscreenRenderer` từ t3d. Vì vậy t4a cũng chờ PR sửa ADR 0013 và 0014 và PR
  thêm `Error::DeviceLost`, như t3d.
- t4c cần t3g và t4a. Tài liệu, ví dụ và ghi chú phát hành của nó chỉ nêu ba trường của t4a, nên **không** chờ t4b.
- t4b không cần bước nào và không bước nào chờ nó. Beta không đòi S4 hay hai test của nó.

**Ghi chú phát hành:** t3h viết phần của WP-T3, t4c thêm phần của WP-T4. Nội dung chung: các mục `pub` mới của hai WP; `Context` thao tác tài nguyên có hiệu lực ngay; headless cần adapter khi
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

## 7. Quyết định

Quyết theo ủy quyền của chủ dự án, 2026-12-22 (cách ghi như `changes/WP-T3.md` mục 12).

| # | Câu hỏi | Quyết | Lý do |
|---|---|---|---|
| **Q7** | Có giao `gpu_layer_bytes` và `transient_peak_bytes` ngay ở WP-T4 không? | **Hoãn sau Beta**, trái khuyến nghị của kế hoạch | ADR 0013 QĐ-11 chỉ cần ba trường của t4a, nên t4b không giúp gì cho điều kiện Beta mà lại chặn t4c. `transient_peak_bytes` đã có trong `FrameStats`. Cách đếm byte của pool còn đang đổi ở #195 và #207: công khai bây giờ là khoá nghĩa quá sớm. `ResourceStats` là `#[non_exhaustive]` nên thêm sau vẫn là cộng thêm |

ADR 0015 4.2 không đổi: nó vẫn duyệt hai trường, chỉ thời điểm giao lùi lại. Issue #219 giữ t4b.

## 8. Việc chuyển sang WP triển khai

- `transient_peak_bytes` khi khung bị bỏ trước submit hoặc vẽ lại vì atlas đầy: giữ số của lần thử gần nhất, như `FrameStats`.
- Các mẫu dựng `ResourceStats` trong test của macon-ui, nếu có.
