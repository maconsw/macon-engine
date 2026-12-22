# WP-T3: Texture API trong `Context` (kế hoạch, BƯỚC 0)

ENGINE-FX-PLAN hàng WP-T3. Nguồn: ADR 0013 (QĐ-5, QĐ-6, QĐ-8..QĐ-10, 4.1, V7–V10, V13, V15, V16), ADR 0014
mục 5.3, ADR 0015 (QĐ-5, QĐ-13), ADR 0018 (QĐ-9, QĐ-13), `changes/WP-T2.md` mục 8. Mã đọc bằng Strix ở
`1cc7927`; đường dẫn không ghi gốc nằm trong `crates/macon-engine/src/`. Chưa viết mã, chưa biên dịch thử.

KHÔNG làm: `Primitive::Image`, `images_skipped`, `PixelRegion` công khai (WP-IMG); `TargetPool`/RT1; trường
thống kê mới (WP-T4); `create_render_texture`; nâng trần 8192.

Các bảng giữa `<!-- gen:… -->` do `changes/WP-T3-model/check_plan.py --write` sinh; không sửa tay.

## 1. Hiện trạng và năm lỗ hổng phải đóng

`OffscreenRenderer` đã có tạo, cập nhật, huỷ, `texture_info` và `max_texture_dimension` (WP-T2). Đường cửa sổ có
kho nhưng chưa gọi được. Đọc mã cho thấy nối thẳng API vào `Context` là sai ở năm chỗ:

| # | Lỗ hổng | Bằng chứng | Đóng ở |
|---|---|---|---|
| G-1 | Cửa sổ không bao giờ công bố kết quả: texture ở `Pending` mãi. Offscreen công bố rồi **bỏ** danh sách chuyển trạng thái | `publish_textures` (`gpu/context.rs:799`) chỉ được gọi ở `offscreen.rs:457`, kết quả vào `_published`; `Renderer::render` (`gpu/surface.rs:188`) không gọi | t3b, t3f |
| G-2 | Cửa sổ không bao giờ báo "GPU xong": byte của texture đã huỷ nằm mãi ở `pending_release`, vẫn tính vào trần, tới khi một lần tạo thiếu chỗ phải chờ GPU (tối đa 10 s, trên luồng UI) | `gpu_idle` (`gpu/textures.rs:398`) chỉ được gọi ở `offscreen.rs:524` và trong `reclaim` (`gpu/textures.rs:239`) | t3c |
| G-3 | Phân giải kết quả mà không vẽ khung làm bản ghi damage lớn không trần. Hôm nay trần đến từ `MAX_OUTSTANDING_OPS`, chỉ đúng vì phân giải và lấy damage luôn đi cùng nhau | `publish` (`gpu/textures.rs:377`) làm cả hai; `record` (`graphics/texture.rs:707`) thêm một mục mỗi lần đổi revision | t3b |
| G-4 | Headless tạo bộ vẽ lười trong lúc `Context` đang mượn `&mut` sổ bộ nhớ, còn `attach_memory` cần chính sổ đó | `Driver::draw_frame` (`headless.rs:1293`) gọi `attach_memory(&self.memory)`; `Context` giữ `memory` (`runtime/context.rs:24`) | t3e |
| G-5 | Phát sự kiện texture qua `dispatch_follow_ups` là đệ quy: ứng dụng cập nhật texture trong mỗi `TextureStatus` làm tràn ngăn xếp | `Runner::dispatch_event` (`platform/mod.rs:272`) tự gọi lại chính nó cho sự kiện theo sau | t3f |

## 2. Mục công khai

Chữ ký chép từ ADR 0013 mục 4.1; `check_plan.py` so từng chữ ký với văn bản ADR. Không có mục `pub` nào ngoài ADR.
`flush_resources` chỉ có trên `OffscreenRenderer` (ADR không đặt nó trên `Context`). Các kiểu `TextureHandle`,
`TextureStatus`, `TextureFailure`, `TextureInfo` đã công khai từ WP-T1/T2.

<!-- gen:counts -->
Số mục `pub` mới: WP-T3 13, WP-T4 5. Test mới: WP-T3 60 (gồm 13 doctest), WP-T4 6.
<!-- /gen -->

<!-- gen:items-t3 -->
| Mục `pub` mới | Nguồn | Bước giao | Bước dùng đầu tiên | Trước bước giao, test dùng |
|---|---|---|---|---|
| `OffscreenRenderer::texture_status` | ADR 0013 4.1 | t3d | t3d | `TextureStore::status` |
| `OffscreenRenderer::flush_resources` | ADR 0013 4.1 | t3d | t3d | `Gpu::settle_textures` |
| `OffscreenRenderer::create_texture_blocking` | ADR 0013 4.1 | t3d | t3d | `Textures` / `TextureStore` |
| `OffscreenRenderer::update_texture_blocking` | ADR 0013 4.1 | t3d | t3d | `Textures` / `TextureStore` |
| `PlatformEvent::TextureStatus` | ADR 0013 4.1 | t3f | t3f | `Gpu::next_texture_report` |
| `Context::create_texture` | ADR 0013 4.1 | t3g | t3g | `Context::service()` |
| `Context::update_texture` | ADR 0013 4.1 | t3g | t3g | `Context::service()` |
| `Context::destroy_texture` | ADR 0013 4.1 | t3g | t3g | `Context::service()` |
| `Context::texture_info` | ADR 0013 4.1 | t3g | t3g | `Context::service()` |
| `Context::texture_status` | ADR 0013 4.1 | t3g | t3g | `Context::service()` |
| `Context::max_texture_dimension` | ADR 0013 4.1 | t3g | t3g | `Context::service()` |
| `Context::create_texture_blocking` | ADR 0013 4.1 | t3g | t3g | `Context::service()` |
| `Context::update_texture_blocking` | ADR 0013 4.1 | t3g | t3g | `Context::service()` |
<!-- /gen -->

- **Lỗi:** không biến thể `Error` mới (ADR 0013 QĐ-9). Bản blocking đổi `OutOfMemory` ⇒ `Budget`, `Validation` và
  `DeviceLost` ⇒ `Device`.
- **wasm32:** bốn hàm `*_blocking` có `cfg(not(target_arch = "wasm32"))`, kể cả phương thức trait tương ứng; tài liệu
  mở đầu bằng `Native-only, blocking`.
- **Tài liệu:** mỗi phương thức có `///` tiếng Việt, mục lỗi, và doctest `no_run`.

## 3. Kiểm kê: trạng thái × thao tác × kết quả

Trạng thái: **N** `Context` không có bộ vẽ; **H0** headless chưa tạo bộ vẽ; **P** lần tạo đang chờ; **PU** đã
`Ready`, có cập nhật chờ; **R** `Ready`; **F** `Failed`; **D** đã huỷ; **X** tay cầm của bộ vẽ khác; **L** mất device
sau khi `Ready`; **LP** mất device khi đang chờ, thao tác chưa có lỗi nào; **LD** đã huỷ rồi mất device. Ở **X** tay cầm còn
sống trong bộ vẽ của nó và trùng số ô với một texture sống của bộ vẽ này. "Lượt phát" là lúc engine phân giải kết quả và phát sự
kiện (mục 4.2). Ô do mô hình (mục 6) tính; mã test ở mục 7.

<!-- gen:matrix -->
| Trạng thái | `create` | `create_blocking` | `update` | `update_blocking` | `destroy` | `texture_status` | lượt phát |
|---|---|---|---|---|---|---|---|
| **N** | `Err(Device)` (T23) | `Err(Device)` (T23) | `Err(Device)` (T23) | `Err(Device)` (T23) | `Err(Device)` (T23) | `Err(Device)` (T23) | không sự kiện (T23) |
| **H0** | `Ok`, `Pending`, revision +1 (T26) | `Ok`, `Ready`, revision +1 (T26) | `Err(InvalidHandle)` (T27) | `Err(InvalidHandle)` (T27) | `Err(InvalidHandle)` (T27) | `Err(InvalidHandle)` (T27) | không sự kiện (T27) |
| **P** | `Ok`, `Pending`, revision +1 (T25) | `Ok`, `Ready`, revision +1 (T25) | `Ok`, `Pending`, revision +1 (T25) | `Ok`, `Ready`, revision +1 (T25) | `Ok`, tay cầm chết (T25) | `Pending` (T25) | sự kiện `Ready` (T34) |
| **PU** | `Ok`, `Pending`, revision +1 (T25) | `Ok`, `Ready`, revision +1 (T25) | `Ok`, `Pending`, revision +1 (T25) | `Ok`, `Ready`, revision +1 (T25) | `Ok`, tay cầm chết (T25) | `Pending` (T25) | sự kiện `Ready` (T34) |
| **R** | `Ok`, `Pending`, revision +1 (T25) | `Ok`, `Ready`, revision +1 (T25) | `Ok`, `Pending`, revision +1 (T25) | `Ok`, `Ready`, revision +1 (T25) | `Ok`, tay cầm chết (T25) | `Ready` (T25) | không sự kiện (T34) |
| **F** | `Ok`, `Pending`, revision +1 (T25) | `Ok`, `Ready`, revision +1 (T25) | `Err(InvalidHandle)` (T25) | `Err(InvalidHandle)` (T25) | `Ok`, tay cầm chết (T25) | `Failed(Validation)` (T25) | không sự kiện (T34) |
| **D** | `Ok`, `Pending`, revision +1 (T25) | `Ok`, `Ready`, revision +1 (T25) | `Err(InvalidHandle)` (T25) | `Err(InvalidHandle)` (T25) | `Err(InvalidHandle)` (T25) | `Err(InvalidHandle)` (T25) | không sự kiện (T36) |
| **X** | `Ok`, `Pending`, revision +1 (T25) | `Ok`, `Ready`, revision +1 (T25) | `Err(InvalidHandle)` (T25) | `Err(InvalidHandle)` (T25) | `Err(InvalidHandle)` (T25) | `Err(InvalidHandle)` (T25) | không sự kiện (T34) |
| **L** | `Err(Device)` (T25) | `Err(Device)` (T25) | `Err(Device)` (T25) | `Err(Device)` (T25) | `Ok`, tay cầm chết (T25) | `Err(Device)` (T25) | không sự kiện (T34) |
| **LP** | `Err(Device)` (T25) | `Err(Device)` (T25) | `Err(Device)` (T25) | `Err(Device)` (T25) | `Ok`, tay cầm chết (T25) | `Err(Device)` (T25) | sự kiện `Failed(DeviceLost)` (T40) |
| **LD** | `Err(Device)` (T25) | `Err(Device)` (T25) | `Err(Device)` (T25) | `Err(Device)` (T25) | `Err(InvalidHandle)` (T25) | `Err(Device)` (T25) | không sự kiện (T34) |
<!-- /gen -->

Các ô ngoài bảng:

- `texture_info` trả lỗi như `texture_status` ở mọi trạng thái; khi `Ok` có thêm kích thước và byte.
- `max_texture_dimension`: `None` ở N và H0, không tạo bộ vẽ; ngược lại `Some`, kể cả sau mất device.
- Cửa sổ và headless cho cùng kết quả ở mọi ô từ P trở đi; test bảng chạy trên cả hai.
- **R1** Lời gọi **bị từ chối** (`Err` trước khi thao tác được nhận) giữ nguyên bảng, trạng thái, revision, damage, hàng
  báo cáo. Chỉ hai thứ có thể đã đổi:
  - byte chờ trả của texture đã huỷ có thể đã **giảm**, không bao giờ tăng: do rút tiến độ, do chờ GPU
    (`changes/WP-T2.md` mục 8, B3), hoặc do chính lời gọi này là nơi đầu tiên ghi nhận mất device;
  - ở H0, lời gọi tạo đã dựng bộ vẽ rồi mới bị từ chối (`Budget`, `InvalidSize`) thì bộ vẽ ở lại: từ đó
    `max_texture_dimension` là `Some`. Dựng thất bại (`NoAdapter`) thì không để lại gì.
- `Err` của bản blocking **sau khi đã nhận** không thuộc R1. Hậu điều kiện ở mục 4.6.
- Kích thước 0, vượt trần cạnh, vùng ngoài texture ⇒ `InvalidSize`; vượt ngân sách ⇒ `Budget`; quá 1.024 thao tác chờ
  trên một texture ⇒ `Budget`: kiểm trong kho, đã có test ở WP-T2; test bảng chạy lại chúng qua `Context`.
- Handle "sinh ra đã chết" (device mất giữa lần kiểm và lần tạo): `create_texture` trả `Ok`, lượt phát kế tiếp báo
  `Failed(DeviceLost)`.

## 4. Thiết kế

### 4.1 `ResourceService`

- `pub(crate) trait ResourceService` ở `runtime/resources.rs` (tệp mới, chỉ dữ liệu thuần, không import `gpu`). Phương
  thức trùng tám phương thức của `Context`.
- `Context` thêm trường `resources: Option<&'a mut dyn ResourceService>`, mặc định `None` trong `Context::new`, gán sau
  như `stats`. Vì vậy 13 chỗ dựng `Context` trong test không phải sửa; chỉ hai chỗ thật gán trường này:
  `platform/mod.rs:292` và `headless.rs:1184`.
- `Context::service()` (`pub(crate)`) trả `Err(Error::Device("no GPU renderer in this context"))` khi trường là `None`.
  Đây là đường test trước bước t3g.
- **Cửa sổ:** `platform` cài trait cho `Renderer`, uỷ quyền xuống `Gpu`. `state`, `text`, `memory`, `timers` là các trường
  rời nên mượn song song được. Trong test, `window_gpu` (`gpu/surface.rs:408`) dựng `Gpu` đúng đường cửa sổ mà không
  cần cửa sổ; trait cài cho `Gpu` để dùng được ở đó.
- **Headless:** kiểu riêng giữ `&mut Option<OffscreenRenderer>`, cấu hình, mức đo và ngân sách đang hiệu lực. Chỉ hai
  hàm **tạo** dựng bộ vẽ; lỗi `NoAdapter` trả qua chính lời gọi. Các hàm khác khi chưa có bộ vẽ trả `InvalidHandle`:
  mọi tay cầm lúc đó chắc chắn không thuộc bộ vẽ này.
- **G-4:** bộ vẽ tạo trong `event` dùng sổ riêng mà `OffscreenRenderer::new` đã gắn sẵn; ngay sau khi `event` trả về và
  trước mọi việc khác, driver gọi `attach_memory(&self.memory)`. `draw_frame` và service dùng chung một hàm dựng.
  Lỗi gắn sổ làm `run` trả `Err`, như hôm nay.
- Bất biến: **H1** headless chỉ tạo bộ vẽ ở lời gọi tạo hoặc ở khung đầu, lỗi trả qua chính lời gọi, lần sau được thử lại.
  **H2** sau khi `event` trả về, sổ `Context::memory` của runner thấy mọi cache của bộ vẽ lười. **A1** `Context` giữ nguyên
  các auto trait nó có ở `main`.
- **Khoá GPU:** cửa sổ không lấy `lock_gpu`, như `Renderer::render` hôm nay. Offscreen và headless lấy khoá trong từng
  phương thức, như hiện có. Xem câu hỏi Q1.

### 4.2 Phân giải và phát sự kiện (Q2)

Kết quả error scope của từng thao tác đã có ngay khi lời gọi trả về (`with_frame_scopes` chờ đồng bộ trên native).
Phần cần quyết là **khi nào** nó thành trạng thái công khai.

1. **Lượt phát** xảy ra khi `App::event` đã trả về và mọi lệnh hoãn (gồm `set_budget`) đã áp. Cửa sổ: trong
   `about_to_wait` (`platform/mod.rs:471`), nơi đã có tiền lệ phát `MemoryPressure`. Headless: một nguồn việc mới trong
   `Driver::step` (`headless.rs:1408`), mốc là lúc callback bắt đầu, dấu tạo là lúc callback trả về, như `Woken`.
2. Trong một `event`, texture vừa tạo luôn là `Pending`. Trừ bản blocking, không kết quả GPU nào được công bố giữa chừng một
   `event`: trạng thái chỉ đổi vì chính lời gọi của ứng dụng, hoặc thành `Err(Device)` khi mất device.
3. Một lượt làm theo thứ tự: rút tiến độ GPU, phân giải mọi thao tác chờ, rồi phát các báo cáo **có sẵn lúc bắt đầu
   lượt**. Báo cáo sinh trong lúc phát để lượt sau (E4); cửa sổ khi đó đặt `ControlFlow::WaitUntil(bây giờ)`, không đệ
   quy (G-5). Headless phát mỗi báo cáo ở một bước và tính vào `max_events`.
4. Trước khi phát từng báo cáo: tay cầm đã huỷ ⇒ bỏ; texture lại `Pending` ⇒ bỏ, lần phân giải sau báo lại. Sự kiện
   mang trạng thái **lúc phát**.
5. `exit` trong một sự kiện texture dừng phát, như các sự kiện khác. Sau `exit` không phát gì.
6. `Ready` và `Failed` không xin khung ở WP này: chưa có primitive nào hiện texture. "Yêu cầu một khung khi `Failed`" của
   V16 (b) cần biết ảnh có đang hiển thị, nên chuyển sang WP-IMG.

Bất biến sự kiện:

- **E1** Mỗi texture có tối đa một báo cáo chờ; mỗi báo cáo thành tối đa một sự kiện.
- **E2** Không sự kiện nào cho tay cầm đã huỷ.
- **E3** Ứng dụng nhận sự kiện mà không cần vẽ khung nào; thứ tự với hẹn giờ, khung, `Woken` theo mốc và dấu tạo.
- **E4** Một lượt phát tối đa số báo cáo có lúc nó bắt đầu.
- **E5** Sự kiện `Ready` không sinh khung và không đổi revision.

### 4.3 Hàng báo cáo và damage

- `Textures` (`graphics/texture.rs`, thuần CPU) giữ hàng báo cáo: `resolve` (`:987`) ghi texture vào hàng nếu chưa có;
  `next_report` lấy từng báo cáo theo 4.2 mục 4. Huỷ gỡ báo cáo bằng cùng cách bia mộ của `ByTexture`.
- `publish` tách hai: phân giải kết quả, và lấy damage.
- **D1** Phân giải không lấy damage. Chỉ đầu một lần thử vẽ mới lấy.
- **D2** Số mục damage còn giữ của một texture sống ≤ 1 + `MAX_OUTSTANDING_OPS`, dù không khung nào được vẽ. Texture đã
  huỷ có thêm đúng một mục, mục huỷ. Bên đọc chỉ cần tập tay cầm có revision đổi (ADR 0015 QĐ-13), nên texture chạm trần
  chỉ giữ mục mới nhất của nó. Không dùng lại `ByTexture::remove` cho việc này: nó đánh dấu tay cầm là chết, và `push`
  (`:183`) có `debug_assert` cấm tay cầm đó quay lại.
- **Thuật toán nén** (Rust làm như lớp `DamageList` của mô hình). Mỗi mục có số thứ tự ghi. Texture chạm trần: ghi số thứ
  tự của mục mới nhất làm **sàn** của nó, cộng số mục cũ vào bộ đếm thừa, đặt `records` về 1, không duyệt danh sách. Chỉ
  duyệt khi mục thừa và mục chết chiếm ít nhất nửa danh sách; lượt duyệt bỏ chúng rồi xoá các sàn. Lấy damage bỏ qua mục
  dưới sàn. Dùng số thứ tự chứ không dùng revision, vì revision bão hoà khi cạn.
- **Chi phí:** một lượt duyệt n mục bỏ ít nhất n/2 mục, mỗi mục chỉ bị bỏ một lần. Tổng số mục duyệt ≤ 2 × số mục đã ghi,
  tức O(1) khấu hao; danh sách vật lý ≤ 2 × phần còn giữ. Nén ngay khi chạm trần **không** đạt: một texture cập nhật liên
  tục cạnh N texture đứng yên phải duyệt cả N mục sau mỗi 1.024 lần ghi. Mô hình đếm số mục duyệt (mục 6); thời gian thật
  là P9.
- `Diagnostics` không đếm lời gọi tạo bị từ chối: lỗi đã trả qua `Err` (ADR 0015 QĐ-6). Bộ đếm chỉ dành cho phần khung bị bỏ.

### 4.4 Trả byte trên đường cửa sổ (G-2)

- Thay "số lần GPU rảnh" (`idles`) bằng **số hiệu mốc**: mỗi submit của khung và mỗi lần chờ GPU cấp một số tăng dần.
  Huỷ ghi mốc `đã cấp + 1`, tức submit **sau** lần huỷ; việc ghi còn treo của texture có thể chỉ được submit lúc đó.
- Sau submit của khung (`Gpu::submit_frame`, `gpu/context.rs:392`), khi kho còn byte chờ thì đăng ký
  `Queue::on_submitted_work_done`. Callback chỉ ghi mốc vào ô tiến độ nguyên tử, không chạm sổ.
- **Ô tiến độ:** mỗi thế hệ device một `Arc<AtomicU64>`; callback giữ `Arc` của thế hệ đã đăng ký nó và gọi
  `fetch_max(mốc)`. Nhiều callback chạy trước một lần rút, theo thứ tự nào cũng để lại mốc lớn nhất. Thế hệ mới dùng ô mới,
  nên callback muộn ghi vào ô không ai đọc. `note_completed` (`resource/ledger.rs:1146`) kiểm thế hệ lần nữa và lấy max.
- Luồng giữ bộ vẽ rút ô đó ở đầu lần thử vẽ, ở lượt phát, và trong `create` khi thiếu chỗ, sau `poll(PollType::Poll)`
  không chặn: một `note_completed` với mốc đọc được rồi một `maintain` (`:1158`). Không có byte chờ thì không `poll`.
- **Hai mốc khác nhau.** *GPU xong* là khi submit hoàn thành, ở bên ngoài engine. *Engine đã xử lý* là lần rút tiến độ đầu
  tiên sau đó. Giữa hai mốc byte **vẫn** nằm trong `pending_release`, trong `gpu_bytes_held` và trong trần; đọc thống kê
  không rút tiến độ. Offscreen: `render` thành công tự chờ GPU rồi báo mốc, nên hai mốc trùng nhau ở cuối `render`.
- **Mất device** cũng vậy: byte chờ chỉ về khi engine ghi nhận nó, ở lượt phát, lần thử vẽ, lời gọi tạo, cập nhật, huỷ,
  hoặc bản blocking. Các hàm đọc (`texture_info`, `texture_status`, `resource_stats`) nhận `&self` và không ghi nhận.
- **B1** Byte chỉ rời sổ ở một lần engine xử lý (rút tiến độ hoặc chờ GPU) mà trước đó đã có một submit sau lần huỷ và GPU
  đã xong submit đó, hoặc device đã mất.
- **B2** Cửa sổ vẽ khung bình thường thì byte chờ về ở lần rút kế tiếp sau khi GPU xong, không lần nào chờ GPU **vì byte
  chờ** (lần chờ do trần upload 64 MiB là chuyện khác, xem dưới). `create` rút tiến độ trước, chỉ chờ khi vẫn
  thiếu và khoản chờ đủ bù (điều kiện hiện có của `reclaim_would_fit`).
- Cửa sổ đứng yên: không thêm lần đánh thức nào. Byte về ở sự kiện hoặc khung kế tiếp (Q6).
- `upload_pending` và trần 64 MiB giữ nguyên: ghi nhiều hơn trần mà không vẽ khung nào vẫn làm lời gọi chờ GPU.
  `docs/SDK.md` phải nêu điều đó cho đường cửa sổ. Khi tiến độ báo xong một submit, phần upload của submit đó về 0.

### 4.5 Ngân sách và mất device

- `set_budget` vẫn là lệnh hoãn (ADR 0013 K9). Service headless đọc ngân sách đang hiệu lực lúc `event` bắt đầu, kể cả
  khi chính lời gọi đó tạo bộ vẽ.
- **L1** Sau mất device, khi bộ vẽ đã có: tạo, cập nhật và hai hàm đọc trả `Err(Device)`, kể cả với tay cầm chết;
  `destroy_texture` trả `Ok` cho tay cầm sống và `InvalidHandle` cho tay cầm chết. Texture còn thao tác chờ được báo `Failed`
  đúng một lần, qua sự kiện hoặc `flush_resources`, trừ khi bị huỷ trước hoặc ứng dụng `exit`. Texture đã `Ready` hay đã
  báo `Failed` không sinh thêm sự kiện (Q3); báo cáo đã vào hàng trước khi mất device vẫn được phát.
- **L2** Lỗi của từng thao tác là nguyên nhân tới **trước**:
  1. mất device đã được ghi nhận lúc error scope của lời gọi đóng ⇒ `DeviceLost`, dù scope có lỗi;
  2. ngược lại scope có lỗi ⇒ giữ `OutOfMemory` hoặc `Validation`, kể cả khi mất device trước lúc phân giải;
  3. scope sạch mà mất device trước lúc phân giải ⇒ `DeviceLost`.

  Lỗi của texture là lỗi của thao tác hỏng đầu tiên theo thứ tự **nhận**. Ví dụ: tạo sạch, cập nhật `Validation`, mất
  device, phân giải ⇒ `DeviceLost`, vì lần tạo được nhận trước. Đây là hành vi đã merge: `classify` (`gpu/textures.rs:171`)
  và `publish` (`gpu/textures.rs:377`, `result.and(Err(DeviceLost))`). ADR không nêu thứ tự này, xem Q8.

### 4.6 Bản blocking và `flush_resources`

- `*_blocking` gọi bản thường, phân giải **riêng** texture đó, rồi đổi `Failed` thành `Err`. `create_texture_blocking`
  lỗi thì tự huỷ texture: ứng dụng không có tay cầm để huỷ. `update_texture_blocking` lỗi thì texture ở `Failed`.
- Texture có cập nhật bất đồng bộ đang chờ thì bản blocking phân giải tất cả và trả lỗi **đầu tiên** (L2). Vì vậy
  `update_texture_blocking` có thể trả `Err` dù chính lần ghi của nó thành công.
- **R2** `Err` sau khi đã nhận có hậu điều kiện như bản bất đồng bộ cộng phân giải (V15), không hoàn tác được: GPU có thể
  đã ghi. `update_texture_blocking`: texture ở `Failed`, revision +2 (một lúc nhận, một khi `Failed`), byte không đổi, và
  sự kiện `Failed` vẫn tới ở lượt phát. `create_texture_blocking`: không có tay cầm và không sự kiện; damage không đổi; byte
  của texture vào phần chờ trả rồi rời sổ theo B1, nên một lần tạo ngay sau đó có thể phải chờ GPU.
- Loại lỗi không phân biệt R1 với R2: `Budget` có thể là quá trần thao tác chờ (R1) hay hết bộ nhớ (R2). Tài liệu của
  `update_texture_blocking` phải nói cách phân biệt: gọi `texture_status`; `Failed` thì huỷ texture.

<!-- gen:post -->
| Lời gọi trả `Err` | Lỗi | Texture sau đó | Revision | Damage | Byte sống | Byte chờ | Sự kiện ở lượt phát |
|---|---|---|---|---|---|---|---|
| `update_blocking`, `OutOfMemory` | `Budget` | `Failed(OutOfMemory)` | +2 | thêm mục | không đổi | không đổi | `Failed(OutOfMemory)` |
| `update_blocking`, `Validation` | `Device` | `Failed(Validation)` | +2 | thêm mục | không đổi | không đổi | `Failed(Validation)` |
| `update_blocking`, mất device giữa lời gọi | `Device` | `Err(Device)` | +2 | thêm mục | không đổi | không đổi | `Failed(DeviceLost)` |
| `update_blocking` thành công, cập nhật chờ trước đó hỏng `Validation` | `Device` | `Failed(Validation)` | +2 | thêm mục | không đổi | không đổi | `Failed(Validation)` |
| `create_blocking`, `OutOfMemory` | `Budget` | không có tay cầm | — | không đổi | không đổi | +cỡ texture | không |
| `create_blocking`, `Validation` | `Device` | không có tay cầm | — | không đổi | không đổi | +cỡ texture | không |
| `create_blocking`, mất device giữa lời gọi | `Device` | không có tay cầm | — | không đổi | không đổi | không đổi | không |
| Từ chối: `update_blocking` khi đã `Failed` | `InvalidHandle` | `Failed(Validation)` | không đổi | không đổi | không đổi | không đổi | không |
| Từ chối: `update_blocking` khi đủ trần thao tác chờ | `Budget` | `Pending` | không đổi | không đổi | không đổi | không đổi | `Ready` |
| Từ chối: `create_blocking` vượt ngân sách | `Budget` | không có tay cầm | — | không đổi | không đổi | không đổi | không |
| Từ chối: `update_blocking` sau khi mất device | `Device` | `Err(Device)` | không đổi | không đổi | không đổi | không đổi | không |
<!-- /gen -->

Ba cột đầu là kết quả nhìn từ ứng dụng; phần còn lại là **thay đổi** so với ngay trước lời gọi. Kỳ vọng viết tay trong mô hình
(`WANT_POST`), không suy từ máy.

- `flush_resources` phân giải mọi thao tác rồi trả mọi chuyển trạng thái **chưa báo**, gồm cả những cái `render` đã
  phân giải trước đó. Nó không submit và không chờ GPU chép xong. Sau mất device: còn chuyển trạng thái chưa báo ⇒ `Ok`
  với danh sách đó (loại lỗi theo L2); không còn ⇒ `Err(Device)`.

## 5. Diễn giải ADR (không đổi ADR; chủ dự án có thể bác khi review)

| # | Chỗ ADR để ngỏ | Kế hoạch chọn |
|---|---|---|
| I-1 | "Lời gọi tài nguyên đầu tiên" tạo bộ vẽ headless (QĐ-5 mục 1) | Chỉ hàm tạo dựng bộ vẽ; hàm khác trả `InvalidHandle` |
| I-2 | `flush_resources` "trả danh sách chuyển trạng thái" | Mọi chuyển trạng thái chưa báo, mỗi texture một mục |
| I-3 | Tay cầm khi `create_texture_blocking` thất bại | Engine tự huỷ, trả slot và byte |
| I-4 | 5.3 (b) "đếm `Diagnostics`" sau khi hạ trần | Phần khung bị bỏ vì vượt ngân sách vẫn đếm như hôm nay; lời gọi tạo bị từ chối không đếm |
| I-5 | V16 giao cho cả WP-T3 và WP-IMG | WP-T3 kiểm trạng thái, revision, damage; phần pixel, `images_skipped` và xin khung ở WP-IMG. V14 ở WP-IMG |
| I-6 | Câu "`Err` không đổi gì" của `update_texture` (4.1) có áp cho bản blocking không | Chỉ cho lỗi CPU. Lỗi GPU của bản blocking theo V15: bằng bản bất đồng bộ cộng phân giải (R2) |

## 6. Mô hình tham chiếu

`changes/WP-T3-model/model.py` có hai bên độc lập. `Machine` là máy trạng thái tăng dần theo mục 4. `Oracle` chỉ giữ nhật
ký và tính lại từ đầu: kết quả mỗi lời gọi, trạng thái, sự kiện, revision, tập damage, byte. Sau mỗi bước hai bên phải
bằng nhau. Hai bên do cùng người viết nên có thể sai giống nhau, như đã xảy ra với L2. Vì vậy có lớp thứ ba: kỳ vọng viết tay.

- **Vét cạn:** mọi chuỗi đúng 4 thao tác, từ máy rỗng, trên các thao tác của hàm `actions`: khung, GPU xong, mất device, ba
  kiểu lượt phát, hai mức ngân sách, huỷ; tạo với kết quả sạch, `OutOfMemory`, mất device giữa lời gọi; `create_blocking`
  sạch, `Validation`, mất device; cập nhật sạch, `Validation`; `update_blocking` sạch, `OutOfMemory`, mất device. Các tổ hợp
  thao tác và lỗi khác, và chuỗi dài hơn, không nằm trong miền này.
- **Ngẫu nhiên:** cùng tập thao tác, seed cố định.
- **Viết tay:** L2, hai mốc của byte, số sự kiện của V10, hậu điều kiện R1/R2, tay cầm chéo giữa hai bộ vẽ, bốn ca ngân sách
  của ADR 0014 5.3.
- **Đột biến** của `Machine`: chỉ tính là bị bắt khi phép so báo sai lệch; ngoại lệ khác làm cả lượt kiểm hỏng.

<!-- gen:model -->
```text
window: 90256 chuỗi độ dài 4 từ máy rỗng, 19368 sự kiện, 0 lệch
window: 500 chuỗi ngẫu nhiên độ dài 40, 1206 sự kiện, 0 lệch
offscreen: 90256 chuỗi độ dài 4 từ máy rỗng, 19368 sự kiện, 0 lệch
offscreen: 500 chuỗi ngẫu nhiên độ dài 40, 1206 sự kiện, 0 lệch
ca viết tay: 17 chuỗi, 11 hậu điều kiện của Err, 2 ca tay cầm, đều đúng
ngân sách, cửa sổ: hai thứ tự gọi cùng cho Budget, Ok, Ok, Budget
ngân sách, headless, chưa có bộ vẽ: hai thứ tự gọi cùng cho Budget, Ok, Ok, Budget
damage, 20000 texture và 80000 cập nhật một texture: duyệt 1.22 mục mỗi mục ghi (nén ngay: 16.40)
đột biến: 22/22 bị bắt
```
<!-- /gen -->

<!-- gen:mutants -->
| Đột biến | Phản ví dụ đã rút gọn | Sai lệch |
|---|---|---|
| `no_coalescing` | `window: create_blocking → update_blocking(0, OutOfMemory)` | hàng báo cáo lớn hơn số texture |
| `event_after_destroy` | `window: create_blocking(Validation) → turn(destroy_other)` | sự kiện 0 |
| `drain_until_empty` | `window: create_blocking → turn(update_self)` | sự kiện 0 |
| `turn_takes_damage` | `window: create(OutOfMemory) → turn(update_self)` | damage chờ |
| `damage_uncapped` | `window: create_blocking(Validation) → create_blocking → update(1, Validation) → update(1) → update_blocking(1)` | damage của texture 1 vượt trần |
| `damage_cap_plus_one` | `window: create_blocking(Validation) → create_blocking → update(1, Validation) → update(1) → update_blocking(1)` | damage của texture 1 vượt trần |
| `damage_never_compacts` | `window: create(OutOfMemory) → turn(update_self) → create → turn(destroy_other)` | damage vật lý lớn hơn hai lần phần còn giữ |
| `early_release` | `window: create(OutOfMemory) → destroy(0) → turn` | byte |
| `done_is_processed` | `window: create_blocking(Validation) → frame → gpu_done` | byte |
| `frame_skips_drain` | `window: create_blocking → destroy(0) → frame → gpu_done → frame` | byte |
| `ready_bumps` | `window: create → turn(destroy_other)` | revision 0 |
| `failed_keeps_revision` | `window: create(OutOfMemory) → turn(update_self)` | revision 0 |
| `last_failure` | `window: create(OutOfMemory) → update(0, Validation) → turn(update_self)` | trạng thái sự kiện |
| `lost_is_ready` | `window: create → create(DeviceLost) → turn(update_self)` | trạng thái sự kiện |
| `lost_overrides` | `window: create(OutOfMemory) → lose → turn` | trạng thái sự kiện |
| `resolve_at_call` | `window: create(OutOfMemory)` | trạng thái 0 |
| `blocking_leaks` | `window: create_blocking(Validation)` | trạng thái 0 |
| `blocking_err_rolls_back` | `window: create(OutOfMemory) → create → update_blocking(1, OutOfMemory)` | revision 1 |
| `refused_bumps` | `window: create(OutOfMemory) → create_blocking → update(1, Validation) → update(1, Validation) → update(1) → update_blocking(1, OutOfMemory)` | bị từ chối mà đổi trạng thái |
| `budget_now` | `window: create_blocking(Validation) → budget(8) → create → create_blocking(Validation)` | byte |
| `query_creates` | `ca viết tay` | ca viết tay "truy vấn không tạo bộ vẽ" |
| `ignores_owner` | `ca viết tay` | ca viết tay "tay cầm của bộ vẽ khác" |
<!-- /gen -->

Mô hình thu nhỏ: trần thao tác chờ là 3, tối đa 4 texture cùng cỡ, ngân sách 2 hoặc 3 texture. Nó không mô tả: panic trong
`apply` (mô hình Rust của WP-T2 đã phủ), dùng lại ô với thế hệ mới (test của `resource/table.rs`), `flush_resources`, trần
upload, hết hạn chờ GPU, thứ tự với hẹn giờ, luồng.

## 7. Test

Test tích hợp công khai nằm ở `crates/macon-engine/tests/texture_context.rs` (thêm một dòng `GPU_TESTS`). Test trước t3g
đi qua đường nội bộ ghi trong bảng.

<!-- gen:tests-t3 -->
| Mã | Test | Bước | Loại | Mục `pub` dùng | Đường nội bộ | Tiêu chí |
|---|---|---|---|---|---|---|
| T01 | `context_event_overhead_timing` | t3a | đo (`#[ignore]`) |  | `ClipboardSim::dispatch` | P1 |
| T02 | `texture_call_overhead_timing` | t3a | đo (`#[ignore]`) |  | `OffscreenRenderer::create_texture` (đã có) | P2 |
| T03 | `reports_coalesce_to_one_per_texture` | t3b | CPU |  | `Textures::next_report` | V15, E1 |
| T04 | `reports_skip_destroyed_and_pending_textures` | t3b | CPU |  | `Textures::next_report` | V15, E2 |
| T05 | `settling_without_a_frame_keeps_damage` | t3b | CPU |  | `Textures::take_damage` | V16, D1 |
| T06 | `damage_stays_bounded_without_frames` | t3b | CPU |  | `Textures::damage_len` | D2 |
| T07 | `offscreen_render_queues_reports` | t3b | GPU lavapipe |  | `Gpu::next_texture_report` | V15 |
| T08 | `damage_compaction_cost_timing` | t3b | đo (`#[ignore]`) |  | `Textures::damage_len` | P9 |
| T09 | `texture_report_cost_timing` | t3b | đo (`#[ignore]`) |  | `Textures::next_report` | P5 |
| T10 | `release_needs_a_submit_after_the_destroy` | t3c | CPU |  | `TextureStore::note_submit` | B1 |
| T11 | `completed_bytes_stay_pending_until_drained` | t3c | CPU |  | `TextureStore::drain_progress` | B1 |
| T12 | `late_progress_of_a_lost_device_is_ignored` | t3c | CPU |  | `TextureStore::drain_progress` | B1 |
| T13 | `window_gpu_returns_texture_bytes_without_waiting` | t3c | GPU lavapipe |  | `window_gpu`, `Gpu::submit_frame` | B2 |
| T14 | `create_polls_before_it_waits` | t3c | GPU lavapipe |  | `TextureStore::idle_count` | B2 |
| T15 | `texture_progress_poll_timing` | t3c | đo (`#[ignore]`) |  | `TextureStore::drain_progress` | P6 |
| T16 | `offscreen_texture_status_follows_the_contract` | t3d | GPU lavapipe | `OffscreenRenderer::texture_status` | — | V15 |
| T17 | `offscreen_flush_reports_each_transition_once` | t3d | GPU lavapipe | `OffscreenRenderer::flush_resources`, `OffscreenRenderer::texture_status` | — | V15, E1 |
| T18 | `offscreen_blocking_matches_async_plus_flush` | t3d | GPU lavapipe | 4 mục | — | V15 |
| T19 | `offscreen_blocking_create_failure_frees_the_slot` | t3d | GPU lavapipe | `OffscreenRenderer::create_texture_blocking` | — | V15 |
| T20 | `offscreen_blocking_errors_leave_the_listed_state` | t3d | GPU lavapipe | `OffscreenRenderer::create_texture_blocking`, `OffscreenRenderer::update_texture_blocking`, `OffscreenRenderer::texture_status` | — | V15 |
| T21 | `offscreen_device_loss_keeps_recorded_failures` | t3d | GPU lavapipe | `OffscreenRenderer::flush_resources` | — | L1 |
| T22 | `offscreen_flush_after_device_loss` | t3d | GPU lavapipe | `OffscreenRenderer::flush_resources` | — | V15, L1 |
| T23 | `context_without_renderer_refuses_every_texture_call` | t3e | CPU |  | `Context::service()` | V9 |
| T24 | `context_keeps_its_auto_traits` | t3e | biên dịch |  | `Context` | A1 |
| T25 | `texture_call_matrix_matches_the_contract` | t3e | GPU lavapipe |  | `Context::service()` | V15, V16 |
| T26 | `headless_first_resource_call_creates_the_renderer` | t3e | GPU lavapipe |  | `Context::service()` | V8, H1 |
| T27 | `headless_queries_do_not_create_the_renderer` | t3e | CPU |  | `Context::service()` | V8, H1 |
| T28 | `headless_create_reports_a_missing_adapter` | t3e | CPU |  | `Context::service()`, hàm dựng tiêm lỗi | V8, H1 |
| T29 | `headless_lazy_renderer_joins_the_runner_ledger` | t3e | GPU lavapipe |  | `Context::service()` | H2 |
| T30 | `budget_raise_takes_effect_in_the_next_event` | t3e | GPU lavapipe |  | `Context::service()` | V7a |
| T31 | `budget_cut_takes_effect_in_the_next_event` | t3e | GPU lavapipe |  | `Context::service()` | V7b |
| T32 | `budget_call_order_inside_an_event_is_irrelevant` | t3e | GPU lavapipe |  | `Context::service()` | V7c |
| T33 | `budget_order_holds_before_the_lazy_renderer` | t3e | GPU lavapipe |  | `Context::service()` | V7d |
| T34 | `headless_sends_one_event_per_transition` | t3f | GPU lavapipe | `PlatformEvent::TextureStatus` | `Context::service()` | V15, E1 |
| T35 | `headless_app_that_never_draws_gets_its_event` | t3f | GPU lavapipe | `PlatformEvent::TextureStatus` | `Context::service()` | V8, E3 |
| T36 | `destroy_while_pending_sends_no_event` | t3f | GPU lavapipe | `PlatformEvent::TextureStatus` | `Context::service()` | V15, E2 |
| T37 | `handler_that_updates_does_not_starve_the_loop` | t3f | GPU lavapipe | `PlatformEvent::TextureStatus` | `Context::service()` | E4 |
| T38 | `texture_event_order_with_timers_and_frames` | t3f | GPU lavapipe | `PlatformEvent::TextureStatus` | `Context::service()` | E3 |
| T39 | `ready_event_requests_no_frame` | t3f | GPU lavapipe | `PlatformEvent::TextureStatus` | `Context::service()` | V16, E5 |
| T40 | `device_loss_reports_pending_textures_once` | t3f | GPU lavapipe | `PlatformEvent::TextureStatus` | `Context::service()` | V15, L1 |
| T41 | `window_simulation_matches_headless_texture_events` | t3f | CPU | `PlatformEvent::TextureStatus` | `Textures::next_report` | V15, E3 |
| T42 | `script_rejects_texture_status_events` | t3f | CPU | `PlatformEvent::TextureStatus` | — | E3 |
| T43 | `public_texture_round_trip` | t3g | GPU lavapipe | 9 mục | — | V15 |
| T44 | `public_texture_errors_match_the_contract` | t3g | GPU lavapipe | 8 mục | — | V9, V15 |
| T45 | `public_budget_order_in_one_event` | t3g | GPU lavapipe | `Context::create_texture`, `Context::destroy_texture` | — | V7a, V7b, V7c, V7d |
| T46 | `public_create_in_the_first_event_before_any_frame` | t3g | GPU lavapipe | `Context::create_texture` | — | V8 |
| T47 | `examples/texture_window.rs` | t3g | cửa sổ thật, người xem | 9 mục | — | V10 |
| T54 | doctest `OffscreenRenderer::texture_status` | t3d | doctest `no_run` | `OffscreenRenderer::texture_status` | — | tài liệu |
| T55 | doctest `OffscreenRenderer::flush_resources` | t3d | doctest `no_run` | `OffscreenRenderer::flush_resources` | — | tài liệu |
| T56 | doctest `OffscreenRenderer::create_texture_blocking` | t3d | doctest `no_run` | `OffscreenRenderer::create_texture_blocking` | — | tài liệu |
| T57 | doctest `OffscreenRenderer::update_texture_blocking` | t3d | doctest `no_run` | `OffscreenRenderer::update_texture_blocking` | — | tài liệu |
| T58 | doctest `PlatformEvent::TextureStatus` | t3f | doctest `no_run` | `PlatformEvent::TextureStatus` | — | tài liệu |
| T59 | doctest `Context::create_texture` | t3g | doctest `no_run` | `Context::create_texture` | — | tài liệu |
| T60 | doctest `Context::update_texture` | t3g | doctest `no_run` | `Context::update_texture` | — | tài liệu |
| T61 | doctest `Context::destroy_texture` | t3g | doctest `no_run` | `Context::destroy_texture` | — | tài liệu |
| T62 | doctest `Context::texture_info` | t3g | doctest `no_run` | `Context::texture_info` | — | tài liệu |
| T63 | doctest `Context::texture_status` | t3g | doctest `no_run` | `Context::texture_status` | — | tài liệu |
| T64 | doctest `Context::max_texture_dimension` | t3g | doctest `no_run` | `Context::max_texture_dimension` | — | tài liệu |
| T65 | doctest `Context::create_texture_blocking` | t3g | doctest `no_run` | `Context::create_texture_blocking` | — | tài liệu |
| T66 | doctest `Context::update_texture_blocking` | t3g | doctest `no_run` | `Context::update_texture_blocking` | — | tài liệu |
| cũ | `virtual_ten_seconds_runs_to_the_end` | t3e | đã có, chạy lại | — | — | V8 (app không vẽ, không tạo tài nguyên) |
| cũ | `offscreen_texture_create_destroy_without_render_keeps_metadata_bounded` | t3b | đã có, chạy lại | — | — | D2 |
| cũ | `offscreen_texture_reclaim_waits_only_when_it_can_help` | t3c | đã có, chạy lại | — | — | B2 |
| cũ | `offscreen_texture_create_destroy_cycles_return_every_byte` | t3c | đã có, chạy lại | — | — | B1 |
| cũ | `queue_submit_lives_only_in_submit_frame_and_wait_idle` | t3c | đã có, chạy lại | — | — | S-1 của WP-RT1 |
| cũ | `offscreen_texture_device_loss_contract` | t3d | đã có, chạy lại | — | — | V6 |
| cũ | `headless_context_reports_real_resource_stats_after_the_first_frame` | t3e | đã có, chạy lại | — | — | ảnh chụp đầu sự kiện |
<!-- /gen -->

Tiêu chí V của ADR 0013 ở WP này: V7, V8, V9, V10, V15 trọn; V16 phần trạng thái, revision, damage; V13 chạy lại. V1–V6 đã có ở
WP-T1/T2, chỉ chạy lại. V11, V12, V14 và phần pixel của V16 ở WP-IMG.

**V13:** mọi golden hiện có không đổi. Lệnh: các tệp golden trong `GPU_TESTS` với `MACON_REQUIRE_GPU=1`, không đặt
`MACON_UPDATE_GOLDEN`, và `git status` sạch sau khi chạy. Chạy ở t3h, sau commit mã cuối.

**Bốn ca ngân sách** chạy bằng `create_texture` cỡ biết trước, với trần đặt đúng biên và cộng trừ một byte. Ca (b) và (d)
không vẽ khung sau khi hạ trần: headless trả `Error::Budget` từ `run` khi khung vượt trần, là hành vi hiện có.

**Đột biến Rust (t3h):** mỗi đột biến của bảng ở mục 6 một đột biến ứng với nó, cộng: bỏ gắn sổ của bộ vẽ lười, bỏ kiểm thế
hệ ở ô tiến độ, chờ GPU trước khi rút tiến độ, phát sự kiện sau `exit`. Mỗi đột biến phải bị một test nêu tên bắt.

## 8. Ngân sách hiệu năng (đăng ký trước khi đo; không nới)

P1, P2, P5, P6, P9 và mức 64 ms của P7 là số đề xuất của kế hoạch, không phải của ADR. Trượt thì ghi "KHÔNG ĐẠT" và hỏi chủ dự
án. Đo bản `--release`, xen kẽ ABBA giữa `main` và nhánh, ít nhất 24 vòng.

| Mã | Đo gì | Ngưỡng | Đo bằng | Máy |
|---|---|---|---|---|
| P1 | Thời gian thêm của một sự kiện không đụng texture | p50 ≤ +100 ns | `context_event_overhead_timing` | home1, CPU |
| P2 | Thời gian thêm của tạo rồi huỷ ảnh 1×1 qua `Context` so với gọi thẳng `OffscreenRenderer` | p50 ≤ +1 µs | `texture_call_overhead_timing` | home1, lavapipe |
| P3 | Tạo ảnh 1024² qua `Context`, cột "lời gọi" | có alpha p95 ≤ 4 ms; đục p95 ≤ 2 ms (ADR 0013 6.2) | `offscreen_texture_upload_timing` mở rộng | home1, lavapipe |
| P4 | Khung không dùng texture | p95 ≤ +5% | ví dụ `frame_report` | home1, lavapipe |
| P5 | Phân giải và lấy N báo cáo | tỉ lệ 100k/10k ≤ 14 | `texture_report_cost_timing` | home1, CPU |
| P9 | Thời gian mỗi lần đổi revision khi một texture được cập nhật liên tục, không lấy damage, cạnh N texture đứng yên | tỉ lệ N = 100k / N = 1k ≤ 2 | `damage_compaction_cost_timing` | home1, CPU |
| P6 | Rút tiến độ khi có byte chờ | p95 ≤ 50 µs | `texture_progress_poll_timing` | home1, lavapipe |
| P7 | Luồng UI bị chặn trong `create_texture` ở cửa sổ (R-4, X-M) | 1024² như P3; 4096² có alpha p95 ≤ 64 ms | ví dụ `texture_window`, chế độ đo | RTX 5060, người ngồi máy (#116) |

P7 không chặn merge nhưng chặn việc tuyên bố đạt trên GPU thật.

## 9. Thang bước

Mỗi bước là một PR. Hoàn thành khi test của bước ở mục 7 xanh, test cũ xanh, cổng đầy đủ trên home1 xanh với
`MACON_REQUIRE_GPU=1`, `cargo check` cho `wasm32-unknown-unknown` (có và không `--tests`) sạch cảnh báo, và codemap khớp.

| Bước | Nội dung | Điều kiện hoàn thành thêm |
|---|---|---|
| **t3a** | Hai bench P1, P2 trên mã chưa đổi; ghi số nền của P1–P4. Kiểm bằng biên dịch thử: `Context` hôm nay có `Send` không; `&mut dyn` trong `Context` có biên dịch với cách mượn ở 4.1 không | Số nền hai lượt ghi vào tài liệu này; không đổi mã sản phẩm |
| **t3b** | Hàng báo cáo, tách phân giải khỏi damage, trần damage (4.3); mô hình `ownership_model` của WP-T1/T2 thêm phân giải không kèm lấy damage | D1, D2; P5, P9 |
| **t3c** | Mốc submit, ô tiến độ, `poll` không chặn (4.4) | B1, B2; P6; `reclaim` vẫn trả `Ok(false)` ngay khi không có byte chờ |
| **t3d** | Công khai bốn phương thức của `OffscreenRenderer` | Doctest; R1, R2, L2; sửa `///` nói "`render` là mốc công bố" ở `create_texture`, `update_texture` |
| **t3e** | `ResourceService`, trường `resources`, hai cài đặt, headless lười, bốn ca ngân sách | V7, V8, V9; P2 |
| **t3f** | Biến thể `PlatformEvent::TextureStatus`, lượt phát ở cửa sổ và headless | E1–E5, L1, L2; P1; `engine_owned_name` (`headless.rs:390`) coi sự kiện là của engine; tài liệu "Thứ tự phát" cập nhật |
| **t3g** | Công khai tám phương thức của `Context`; ví dụ `texture_window`; `docs/SDK.md` (mẫu luồng nền giải mã rồi `Proxy::wake`), tài liệu của `Context` và câu "không vẽ thì không cần adapter" | V7–V10, V15; ví dụ biên dịch trên CI |
| **t3h** | P3, P4 và kết luận hiệu năng, đột biến, V13, người chạy ví dụ cửa sổ, `docs/RELEASE_NOTES.md` | Mọi ngưỡng có kết luận; biên bản V10 |

Sự kiện (t3f) đứng trước phương thức `Context` (t3g) để API công khai ra đời đã đủ hợp đồng. Ghi chú phát hành có hai đổi
hành vi: thao tác tài nguyên có hiệu lực ngay trong `event`; headless cần adapter khi tạo tài nguyên.

**V10, việc của người xem:** chạy `texture_window`; phím tạo, cập nhật, huỷ texture; cửa sổ in `gpu_bytes_held` và sự kiện.
Đạt khi mọi hàng dưới đây đúng, và thu nhỏ rồi phục hồi không làm mất sự kiện. Số sự kiện là E1, E2 và Q4, không phải "mỗi thao
tác một sự kiện"; mô hình chạy cùng kịch bản, trừ hàng cuối.

| Bước, mỗi bước một phím | Sự kiện sau phím đó | `gpu_bytes_held` |
|---|---|---|
| Tạo một texture | đúng một `Ready` | tăng cỡ texture |
| Cập nhật một lần | đúng một `Ready` | không đổi |
| Cập nhật ba lần trong cùng một phím | đúng một `Ready` | không đổi |
| Huỷ texture đang `Ready` | không | chưa giảm ngay; về giá trị đầu sau vài khung |
| Tạo rồi huỷ trong cùng một phím | không | tăng, rồi về giá trị đầu sau vài khung |
| Tạo ảnh vượt `max_texture_dimension` | không; lời gọi trả `Err(InvalidSize)` | không đổi |

Các trường `textures`, `texture_bytes` chỉ có từ WP-T4, nên ví dụ in chúng ở t4c.

## 10. Tương tác với PR đang mở

#195 đọc ở head `7f77d012`, còn mở. #193 **đã merge** vào `main` (`23aa323`) sau khi nhánh này tách ra; đối chiếu bản đã merge.
Cả hai là kế hoạch, chưa có mã.

| Điểm chạm | Phía WP-T3 | Phía kia | Quy tắc |
|---|---|---|---|
| Ô tiến độ và `Queue::on_submitted_work_done` | t3c, `Gpu::submit_frame` (`gpu/context.rs:392`) | #195 bước pb1, mục 3.3.3: cùng cơ chế cho sổ pool | Một ô duy nhất trong `Gpu`. Bên merge trước giao ô; bên sau thêm sổ của mình vào chỗ rút. Quy tắc rút: `note_completed` rồi một `maintain`. Ô giữ mốc lớn nhất (4.4) cho cùng kết quả với ghi từng báo, vì `note_completed` lấy max |
| Hẹn bảo trì khi cửa sổ đứng yên | Không thêm (Q6) | #195 Q-P16 (a): chỉ cho sổ pool | Khi pb1 có, thêm điều kiện "sổ texture còn byte chờ" vào hẹn đó |
| `about_to_wait` (`platform/mod.rs:471`) | Lượt phát, `WaitUntil(bây giờ)` khi còn báo cáo | pb1, pc2 thêm hạn vào `min` | Mỗi bên thêm một vế; bên sau rebase |
| Ngân sách kho: `texture_budget` (`gpu/context.rs:734`) | Không đổi công thức | #195 bước pb2 thay `targets.bytes()` bằng `accounted().total` (B2-3) | Độc lập. Sau pb2, bốn ca ngân sách phải chạy lại: byte chờ của pool làm trần kho nhỏ hơn |
| `reclaim_textures` (`gpu/context.rs:789`) và mốc GPU rảnh | t3c đổi cách đánh số mốc | #193 mục 3.1 dựa vào `Ok(false)` khi không có byte chờ, vào `gpu_idle` ở `offscreen.rs:524` và `idle_count` | Giữ hai hành vi và ba chỗ gọi. Kho của f4 trên cửa sổ hôm nay không có mốc hoàn thành; khi t3c có trước, f4 đọc cùng ô tiến độ. f4 còn chờ ADR (#206) nên t3c nhiều khả năng tới trước |
| Một sổ chung texture và pool | Không làm | #195 để lại cho WP riêng sau pb2 | WP-T3 chỉ dùng sổ hiện có của kho |

- **Giả định:** WP-T3 không cần #195 merge trước, và không cần mã nào của #193. Sổ `ResourceLedger` mà kho dùng đã ở `main`.
- **Thứ tự đề xuất:** t3a, t3b, t3c trước pb1 nếu được. t3e và t3f không chạy song song với WP nào sửa `Context` hoặc
  `Commands`. #199 (WP-LAYER b4) sửa `gpu/context.rs`, `offscreen.rs`, `resource/mod.rs`: merge nó trước t3c rồi rebase. #206, #207, #208 là PR ADR đang chờ duyệt; kế hoạch này không dựa vào chúng.

## 11. Rủi ro

- Lời gọi tạo ảnh lớn chặn luồng UI (nhân alpha, chờ error scope). P7 đo; tài liệu khuyên giải mã ở luồng nền.
- Trên Windows, vòng lặp kéo giãn cửa sổ có thể hoãn `about_to_wait`: sự kiện texture tới muộn, không mất.
- Thêm `dyn` vào `Context` có thể làm mất `Send` hoặc tính hiệp biến của kiểu công khai này. t3a kiểm, test
  `context_keeps_its_auto_traits` giữ (A1).

## 12. Câu hỏi cho chủ dự án

| # | Câu hỏi | Khuyến nghị | Hệ quả |
|---|---|---|---|
| **Q1** | ADR 0013 (mục 9) và ENGINE-FX-PLAN đòi "G2 kết luận" trước khi merge đường cửa sổ của WP-T3. G2 chưa bắt đầu và cần người ngồi máy. Có bỏ điều kiện này không? | **Bỏ cho WP-T3.** Cửa sổ tiếp tục không lấy khoá GPU, đúng như khung cửa sổ hôm nay; G2 khi làm phải đưa cả `ResourceService` vào gate | Không bỏ: t3a–t3d vẫn merge được; từ t3e, đường cửa sổ chờ G2, tức Desktop Beta chờ G2 |
| **Q2** | ADR 0013 QĐ-5 nói trạng thái phân giải "khi error scope của khung chứa thao tác trả về", headless "ở lần `render` kế tiếp". Có cho phân giải ngay sau `App::event`, không cần khung? | **Có** (mục 4.2) | Giữ nguyên chữ: ứng dụng chờ `Ready` mới vẽ sẽ không bao giờ nhận sự kiện nếu không tự xin khung; headless không vẽ thì `Pending` mãi. Chặn t3f |
| **Q3** | K7 nói sau mất device mọi thao tác trả `Error::Device`; QĐ-9 nói `Failed(DeviceLost)` báo qua `texture_status`. Hai câu không cùng đúng | `texture_status` và `texture_info` trả `Err(Device)`; `Failed(DeviceLost)` tới qua sự kiện và `flush_resources` | Khớp `texture_info` đã merge ở WP-T2. Chọn ngược lại phải đổi hành vi đã có |
| **Q4** | ADR đòi một sự kiện "mỗi lần chuyển". Bản blocking có thể chuyển nhiều lần trong một `event` | Gộp: mỗi texture một sự kiện mỗi lượt, mang trạng thái lúc phát | Không gộp thì hàng chờ lớn theo số lời gọi, trái bất biến B1 của WP-T2 |
| **Q5** | `Diagnostics::images_skipped` thuộc WP-T4 hay WP-IMG? ENGINE-FX-PLAN ghi ở cả hai | **WP-IMG** | Ở WP-T4 nó luôn bằng 0 vì chưa có `Primitive::Image`; ADR 0014 5.4 khuyên tránh trường như vậy |
| **Q6** | Cửa sổ đứng yên có cần tự thức để trả byte texture không? | **Không ở WP-T3**; dùng hẹn bảo trì của #195 khi có | Tới lúc đó, `gpu_bytes_held` của cửa sổ đứng yên chỉ giảm ở sự kiện kế tiếp; lần tạo kế tiếp vẫn đúng |
| **Q8** | Thao tác đã bị error scope báo `OutOfMemory` hoặc `Validation`, rồi mất device trước lúc phân giải: báo lỗi nào? ADR 0013 QĐ-9 có hai hàng cùng khớp và không nêu thứ tự | **Giữ lỗi đã ghi** (L2) | Đúng với mã đã merge và cho biết nguyên nhân thật; ứng dụng vẫn thấy mất device qua `Err(Device)` ở lời gọi kế tiếp. Chọn `DeviceLost` luôn thắng: phải sửa `publish` đã merge, L2 và mô hình |

Q1 chặn t3e, Q2 và Q4 chặn t3f, Q3 và Q8 chặn t3d. Q6 không chặn. Q5 chỉ ảnh hưởng WP-T4.

## 13. Việc chuyển sang WP triển khai

- `Context` có `Send` hôm nay không, và trait có cần giới hạn `Send` trên native không (t3a).
- Hàm dựng bộ vẽ headless nhận lỗi tiêm để test thiếu adapter mà không cần máy không có adapter (t3e).
- `poll(PollType::Poll)` có chạy callback của submit vừa xong trên lavapipe và DX12 đúng như tài liệu wgpu không (t3c).
- Bao nhiêu khung trễ giữa lần huỷ và lúc byte về, trên cửa sổ thật (t3h, ghi cùng V10).
- OOM thật trên đường cửa sổ: chỉ kiểm bằng tiêm lỗi như WP-T2. Issue #202 (OOM thật với ảnh không đục) do việc khác xử
  lý; t3d phải rebase lên bản sửa đó nếu nó đã merge.

## 14. Rà cùng lớp sau Codex r1

Ba lỗi chặn của r1 thuộc ba lớp. Mỗi bất biến (R, H, A, E, D, B, L, S), mỗi hàng bảng ở đây và ở `changes/WP-T4.md` được hỏi
lại ba câu, rồi đối chiếu với mã đọc bằng Strix:

1. **Câu tuyệt đối** ("mọi", "không", "đúng một"): có lời gọi nào phạm không, kể cả bản blocking và headless chưa có bộ vẽ?
2. **Hai nguyên nhân cùng lúc**: khi hai hàng cùng khớp thì hàng nào thắng, và mã đã merge chọn gì?
3. **Mốc thời gian**: sự việc xảy ra, hay engine thấy nó? Ai là người thấy đầu tiên?

| Lớp | Chỗ sai tìm thêm ngoài r1 | Sửa ở |
|---|---|---|
| 1 | Lời gọi tạo ở H0 bị từ chối vẫn để lại bộ vẽ | R1 |
| 1 | "Trạng thái không đổi giữa chừng một `event`": chính `update` đổi nó sang `Pending` | 4.2 mục 2 |
| 1 | "Mọi thao tác trả `Err(Device)`": huỷ tay cầm chết trả `InvalidHandle`; "đúng một lần" không đúng khi huỷ hoặc `exit` | L1 |
| 1 | "Tạo, cập nhật: byte chờ không đổi": có thể giảm khi lời gọi xử lý khoản cũ | WP-T4 mục 2 |
| 2 | Hai thao tác hỏng vì hai lý do trên cùng texture; mất device giữa lời gọi | L2 |
| 2 | Huỷ sau mất device: hàng "Huỷ" nói byte chờ tăng, thật ra 0 | WP-T4 mục 2 |
| 3 | Mất device: byte về khi engine ghi nhận; hàm đọc không ghi nhận | 4.4 |
| 3 | Mô hình không rút tiến độ ở đầu lần thử vẽ như 4.4 viết | `model.py`, đột biến `frame_skips_drain` |

Các mục còn lại (H1, H2, A1, E1–E5, D1, S1, S2, S4) đứng vững với ba câu trên. Rà bằng đọc nên không loại trừ hết.

Hai điều Codex nêu mà kết quả khác đề xuất: D2 với texture đã huỷ tách thành điều kiện riêng (thêm đúng mục huỷ); và nén
damage không chỉ thiếu chứng minh mà **sai**: cách nén cũ không phải O(1) khấu hao, nên 4.3 đổi thuật toán.

## 15. Đã chạy

Chạy trên home1 qua `remote-check.sh`. Máy dev chỉ chạy Python của kế hoạch khi soạn, không chạy cargo.

| Lệnh | Kết quả |
|---|---|
| `model.py --check`, `check_plan.py` | 18 mục, 66 test, 48 neo mã, 0 lỗi; mô hình như khối ở mục 6; mỗi lệnh 17 s với 8 tiến trình |
| `cargo fmt --check`, `generate_codemap.py --check`, `check_user_docs.py`, `check_boundaries.py` | xanh |
| `python3 -m unittest discover -s tools -p test_*.py` | 307 test, OK |

Gate nhẹ, vì diff chỉ có `changes/**`: không chạy clippy, test Rust hay build.
