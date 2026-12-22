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
Số mục `pub` mới: WP-T3 13, WP-T4 5. Test mới: WP-T3 56 (gồm 13 doctest), WP-T4 6.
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
sau khi `Ready`; **LP** mất device khi đang chờ; **LD** đã huỷ rồi mất device. "Lượt phát" là lúc engine phân giải kết quả và phát sự
kiện (mục 4.2). Ô do mô hình (mục 6) tính; mã test ở mục 7.

<!-- gen:matrix -->
| Trạng thái | `create` | `create_blocking` | `update` | `update_blocking` | `destroy` | `texture_status` | lượt phát |
|---|---|---|---|---|---|---|---|
| **N** | `Err(Device)` (T19) | `Err(Device)` (T19) | `Err(Device)` (T19) | `Err(Device)` (T19) | `Err(Device)` (T19) | `Err(Device)` (T19) | không sự kiện (T19) |
| **H0** | `Ok`, `Pending`, revision +1 (T22) | `Ok`, `Ready`, revision +1 (T22) | `Err(InvalidHandle)` (T23) | `Err(InvalidHandle)` (T23) | `Err(InvalidHandle)` (T23) | `Err(InvalidHandle)` (T23) | không sự kiện (T23) |
| **P** | `Ok`, `Pending`, revision +1 (T21) | `Ok`, `Ready`, revision +1 (T21) | `Ok`, `Pending`, revision +1 (T21) | `Ok`, `Ready`, revision +1 (T21) | `Ok`, tay cầm chết (T21) | `Pending` (T21) | sự kiện `Ready` (T30) |
| **PU** | `Ok`, `Pending`, revision +1 (T21) | `Ok`, `Ready`, revision +1 (T21) | `Ok`, `Pending`, revision +1 (T21) | `Ok`, `Ready`, revision +1 (T21) | `Ok`, tay cầm chết (T21) | `Pending` (T21) | sự kiện `Ready` (T30) |
| **R** | `Ok`, `Pending`, revision +1 (T21) | `Ok`, `Ready`, revision +1 (T21) | `Ok`, `Pending`, revision +1 (T21) | `Ok`, `Ready`, revision +1 (T21) | `Ok`, tay cầm chết (T21) | `Ready` (T21) | không sự kiện (T30) |
| **F** | `Ok`, `Pending`, revision +1 (T21) | `Ok`, `Ready`, revision +1 (T21) | `Err(InvalidHandle)` (T21) | `Err(InvalidHandle)` (T21) | `Ok`, tay cầm chết (T21) | `Failed(Validation)` (T21) | không sự kiện (T30) |
| **D** | `Ok`, `Pending`, revision +1 (T21) | `Ok`, `Ready`, revision +1 (T21) | `Err(InvalidHandle)` (T21) | `Err(InvalidHandle)` (T21) | `Err(InvalidHandle)` (T21) | `Err(InvalidHandle)` (T21) | không sự kiện (T32) |
| **X** | `Ok`, `Pending`, revision +1 (T21) | `Ok`, `Ready`, revision +1 (T21) | `Err(InvalidHandle)` (T21) | `Err(InvalidHandle)` (T21) | `Err(InvalidHandle)` (T21) | `Err(InvalidHandle)` (T21) | không sự kiện (T30) |
| **L** | `Err(Device)` (T21) | `Err(Device)` (T21) | `Err(Device)` (T21) | `Err(Device)` (T21) | `Ok`, tay cầm chết (T21) | `Err(Device)` (T21) | không sự kiện (T30) |
| **LP** | `Err(Device)` (T21) | `Err(Device)` (T21) | `Err(Device)` (T21) | `Err(Device)` (T21) | `Ok`, tay cầm chết (T21) | `Err(Device)` (T21) | sự kiện `Failed(DeviceLost)` (T36) |
| **LD** | `Err(Device)` (T21) | `Err(Device)` (T21) | `Err(Device)` (T21) | `Err(Device)` (T21) | `Err(InvalidHandle)` (T21) | `Err(Device)` (T21) | không sự kiện (T30) |
<!-- /gen -->

Các ô ngoài bảng:

- `texture_info` trả lỗi như `texture_status` ở mọi trạng thái; khi `Ok` có thêm kích thước và byte.
- `max_texture_dimension`: `None` ở N và H0, không tạo bộ vẽ; ngược lại `Some`, kể cả sau mất device.
- Cửa sổ và headless cho cùng kết quả ở mọi ô từ P trở đi; test bảng chạy trên cả hai.
- Mọi `Err` giữ nguyên kho, sổ, revision, damage. Ngoại lệ có sẵn: byte của texture đã huỷ có thể đã được trả
  (`changes/WP-T2.md` mục 8, B3).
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
2. Trong một `event`, texture vừa tạo luôn là `Pending`. Trừ bản blocking, trạng thái không đổi giữa chừng một `event`.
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
- **D2** Số mục damage của một texture sống ≤ 1 + `MAX_OUTSTANDING_OPS`, dù không khung nào được vẽ. Chạm trần thì nén,
  giữ mục mới nhất của mỗi texture: bên đọc chỉ cần tập tay cầm có revision đổi (ADR 0015 QĐ-13). Nén là O(1) khấu
  hao. Không dùng lại `ByTexture::remove` cho việc này: nó đánh dấu tay cầm là chết, và `push` (`:183`) có
  `debug_assert` cấm tay cầm đó quay lại.
- `Diagnostics` không đếm lời gọi tạo bị từ chối: lỗi đã trả qua `Err` (ADR 0015 QĐ-6). Bộ đếm chỉ dành cho phần khung bị bỏ.

### 4.4 Trả byte trên đường cửa sổ (G-2)

- Thay "số lần GPU rảnh" (`idles`) bằng **số hiệu mốc**: mỗi submit của khung và mỗi lần chờ GPU cấp một số tăng dần.
  Huỷ ghi mốc `đã cấp + 1`, tức submit **sau** lần huỷ; việc ghi còn treo của texture có thể chỉ được submit lúc đó.
- Sau submit của khung (`Gpu::submit_frame`, `gpu/context.rs:392`), khi kho còn byte chờ thì đăng ký
  `Queue::on_submitted_work_done`. Callback chỉ ghi `(thế hệ device, mốc)` vào ô tiến độ nguyên tử, không chạm sổ.
- Luồng giữ bộ vẽ rút ô đó ở đầu lần thử vẽ, ở lượt phát, và trong `create` khi thiếu chỗ, sau `poll(PollType::Poll)`
  không chặn: `note_completed` cho từng báo rồi một `maintain` (`resource/ledger.rs:1146`, `:1158`). Không có byte chờ
  thì không `poll`.
- **B1** Byte chỉ rời sổ khi có một submit sau lần huỷ và GPU đã xong submit đó, hoặc device đã mất.
- **B2** Cửa sổ vẽ khung bình thường thì byte về mà không lần nào chờ GPU. `create` rút tiến độ trước, chỉ chờ khi vẫn
  thiếu và khoản chờ đủ bù (điều kiện hiện có của `reclaim_would_fit`).
- Cửa sổ đứng yên: không thêm lần đánh thức nào. Byte về ở sự kiện hoặc khung kế tiếp (Q6).
- `upload_pending` và trần 64 MiB giữ nguyên: ghi nhiều hơn trần mà không vẽ khung nào vẫn làm lời gọi chờ GPU.
  `docs/SDK.md` phải nêu điều đó cho đường cửa sổ. Khi tiến độ báo xong một submit, phần upload của submit đó về 0.

### 4.5 Ngân sách và mất device

- `set_budget` vẫn là lệnh hoãn (ADR 0013 K9). Service headless đọc ngân sách đang hiệu lực lúc `event` bắt đầu, kể cả
  khi chính lời gọi đó tạo bộ vẽ.
- **L1** Sau mất device: mọi thao tác trả `Err(Device)`, `destroy_texture` trả `Ok`. Thao tác đã nhận trước đó được báo
  đúng một lần là `Failed(DeviceLost)` qua sự kiện hoặc `flush_resources`; texture đã `Ready` không sinh sự kiện (Q3).

### 4.6 Bản blocking và `flush_resources`

- `*_blocking` gọi bản thường, phân giải **riêng** texture đó, rồi đổi `Failed` thành `Err`. `create_texture_blocking`
  lỗi thì tự huỷ texture: ứng dụng không có tay cầm để huỷ. `update_texture_blocking` lỗi thì texture ở `Failed`.
- Texture có cập nhật bất đồng bộ đang chờ thì bản blocking phân giải cả hai và trả lỗi **đầu tiên**.
- `flush_resources` phân giải mọi thao tác rồi trả mọi chuyển trạng thái **chưa báo**, gồm cả những cái `render` đã
  phân giải trước đó. Nó không submit và không chờ GPU chép xong. Sau mất device: còn chuyển trạng thái chưa báo ⇒ `Ok`
  với danh sách đó; không còn ⇒ `Err(Device)`.

## 5. Diễn giải ADR (không đổi ADR; chủ dự án có thể bác khi review)

| # | Chỗ ADR để ngỏ | Kế hoạch chọn |
|---|---|---|
| I-1 | "Lời gọi tài nguyên đầu tiên" tạo bộ vẽ headless (QĐ-5 mục 1) | Chỉ hàm tạo dựng bộ vẽ; hàm khác trả `InvalidHandle` |
| I-2 | `flush_resources` "trả danh sách chuyển trạng thái" | Mọi chuyển trạng thái chưa báo, mỗi texture một mục |
| I-3 | Tay cầm khi `create_texture_blocking` thất bại | Engine tự huỷ, trả slot và byte |
| I-4 | 5.3 (b) "đếm `Diagnostics`" sau khi hạ trần | Phần khung bị bỏ vì vượt ngân sách vẫn đếm như hôm nay; lời gọi tạo bị từ chối không đếm |
| I-5 | V16 giao cho cả WP-T3 và WP-IMG | WP-T3 kiểm trạng thái, revision, damage; phần pixel, `images_skipped` và xin khung ở WP-IMG. V14 ở WP-IMG |

## 6. Mô hình tham chiếu

`changes/WP-T3-model/model.py` có hai bên độc lập. `Machine` là máy trạng thái tăng dần theo mục 4. `Oracle` chỉ giữ nhật
ký và tính lại từ đầu: kết quả mỗi lời gọi, trạng thái, sự kiện, revision, tập damage, byte. Sau mỗi bước hai bên phải
bằng nhau. Phép thử gồm mọi chuỗi ngắn, chuỗi ngẫu nhiên có seed cố định, bốn ca ngân sách với kỳ vọng viết tay từ
ADR 0014 5.3, và đột biến của `Machine`.

<!-- gen:model -->
```text
window: 9824 chuỗi độ dài 4, 4648 sự kiện, 0 lệch
window: 500 chuỗi ngẫu nhiên độ dài 40, 1397 sự kiện, 0 lệch
offscreen: 9824 chuỗi độ dài 4, 4648 sự kiện, 0 lệch
offscreen: 500 chuỗi ngẫu nhiên độ dài 40, 1397 sự kiện, 0 lệch
ngân sách, cửa sổ: hai thứ tự gọi cùng cho Budget, Ok, Ok, Budget
ngân sách, headless, chưa có bộ vẽ: hai thứ tự gọi cùng cho Budget, Ok, Ok, Budget
đột biến: 14/14 bị bắt
```
<!-- /gen -->

Mô hình thu nhỏ: trần thao tác chờ là 3, tối đa 4 texture cùng cỡ. Nó không mô tả panic trong `apply` (mô hình Rust của
WP-T2 đã phủ), thứ tự với hẹn giờ, hay luồng.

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
| T08 | `texture_report_cost_timing` | t3b | đo (`#[ignore]`) |  | `Textures::next_report` | P5 |
| T09 | `release_needs_a_submit_after_the_destroy` | t3c | CPU |  | `TextureStore::note_submit` | B1 |
| T10 | `late_progress_of_a_lost_device_is_ignored` | t3c | CPU |  | `TextureStore::drain_progress` | B1 |
| T11 | `window_gpu_returns_texture_bytes_without_waiting` | t3c | GPU lavapipe |  | `window_gpu`, `Gpu::submit_frame` | B2 |
| T12 | `create_polls_before_it_waits` | t3c | GPU lavapipe |  | `TextureStore::idle_count` | B2 |
| T13 | `texture_progress_poll_timing` | t3c | đo (`#[ignore]`) |  | `TextureStore::drain_progress` | P6 |
| T14 | `offscreen_texture_status_follows_the_contract` | t3d | GPU lavapipe | `OffscreenRenderer::texture_status` | — | V15 |
| T15 | `offscreen_flush_reports_each_transition_once` | t3d | GPU lavapipe | `OffscreenRenderer::flush_resources`, `OffscreenRenderer::texture_status` | — | V15, E1 |
| T16 | `offscreen_blocking_matches_async_plus_flush` | t3d | GPU lavapipe | 4 mục | — | V15 |
| T17 | `offscreen_blocking_create_failure_frees_the_slot` | t3d | GPU lavapipe | `OffscreenRenderer::create_texture_blocking` | — | V15 |
| T18 | `offscreen_flush_after_device_loss` | t3d | GPU lavapipe | `OffscreenRenderer::flush_resources` | — | V15, L1 |
| T19 | `context_without_renderer_refuses_every_texture_call` | t3e | CPU |  | `Context::service()` | V9 |
| T20 | `context_keeps_its_auto_traits` | t3e | biên dịch |  | `Context` | A1 |
| T21 | `texture_call_matrix_matches_the_contract` | t3e | GPU lavapipe |  | `Context::service()` | V15, V16 |
| T22 | `headless_first_resource_call_creates_the_renderer` | t3e | GPU lavapipe |  | `Context::service()` | V8, H1 |
| T23 | `headless_queries_do_not_create_the_renderer` | t3e | CPU |  | `Context::service()` | V8, H1 |
| T24 | `headless_create_reports_a_missing_adapter` | t3e | CPU |  | `Context::service()`, hàm dựng tiêm lỗi | V8, H1 |
| T25 | `headless_lazy_renderer_joins_the_runner_ledger` | t3e | GPU lavapipe |  | `Context::service()` | H2 |
| T26 | `budget_raise_takes_effect_in_the_next_event` | t3e | GPU lavapipe |  | `Context::service()` | V7a |
| T27 | `budget_cut_takes_effect_in_the_next_event` | t3e | GPU lavapipe |  | `Context::service()` | V7b |
| T28 | `budget_call_order_inside_an_event_is_irrelevant` | t3e | GPU lavapipe |  | `Context::service()` | V7c |
| T29 | `budget_order_holds_before_the_lazy_renderer` | t3e | GPU lavapipe |  | `Context::service()` | V7d |
| T30 | `headless_sends_one_event_per_transition` | t3f | GPU lavapipe | `PlatformEvent::TextureStatus` | `Context::service()` | V15, E1 |
| T31 | `headless_app_that_never_draws_gets_its_event` | t3f | GPU lavapipe | `PlatformEvent::TextureStatus` | `Context::service()` | V8, E3 |
| T32 | `destroy_while_pending_sends_no_event` | t3f | GPU lavapipe | `PlatformEvent::TextureStatus` | `Context::service()` | V15, E2 |
| T33 | `handler_that_updates_does_not_starve_the_loop` | t3f | GPU lavapipe | `PlatformEvent::TextureStatus` | `Context::service()` | E4 |
| T34 | `texture_event_order_with_timers_and_frames` | t3f | GPU lavapipe | `PlatformEvent::TextureStatus` | `Context::service()` | E3 |
| T35 | `ready_event_requests_no_frame` | t3f | GPU lavapipe | `PlatformEvent::TextureStatus` | `Context::service()` | V16, E5 |
| T36 | `device_loss_reports_pending_textures_once` | t3f | GPU lavapipe | `PlatformEvent::TextureStatus` | `Context::service()` | V15, L1 |
| T37 | `window_simulation_matches_headless_texture_events` | t3f | CPU | `PlatformEvent::TextureStatus` | `Textures::next_report` | V15, E3 |
| T38 | `script_rejects_texture_status_events` | t3f | CPU | `PlatformEvent::TextureStatus` | — | E3 |
| T39 | `public_texture_round_trip` | t3g | GPU lavapipe | 9 mục | — | V15 |
| T40 | `public_texture_errors_match_the_contract` | t3g | GPU lavapipe | 8 mục | — | V9, V15 |
| T41 | `public_budget_order_in_one_event` | t3g | GPU lavapipe | `Context::create_texture`, `Context::destroy_texture` | — | V7a, V7b, V7c, V7d |
| T42 | `public_create_in_the_first_event_before_any_frame` | t3g | GPU lavapipe | `Context::create_texture` | — | V8 |
| T43 | `examples/texture_window.rs` | t3g | cửa sổ thật, người xem | 9 mục | — | V10 |
| T50 | doctest `OffscreenRenderer::texture_status` | t3d | doctest `no_run` | `OffscreenRenderer::texture_status` | — | tài liệu |
| T51 | doctest `OffscreenRenderer::flush_resources` | t3d | doctest `no_run` | `OffscreenRenderer::flush_resources` | — | tài liệu |
| T52 | doctest `OffscreenRenderer::create_texture_blocking` | t3d | doctest `no_run` | `OffscreenRenderer::create_texture_blocking` | — | tài liệu |
| T53 | doctest `OffscreenRenderer::update_texture_blocking` | t3d | doctest `no_run` | `OffscreenRenderer::update_texture_blocking` | — | tài liệu |
| T54 | doctest `PlatformEvent::TextureStatus` | t3f | doctest `no_run` | `PlatformEvent::TextureStatus` | — | tài liệu |
| T55 | doctest `Context::create_texture` | t3g | doctest `no_run` | `Context::create_texture` | — | tài liệu |
| T56 | doctest `Context::update_texture` | t3g | doctest `no_run` | `Context::update_texture` | — | tài liệu |
| T57 | doctest `Context::destroy_texture` | t3g | doctest `no_run` | `Context::destroy_texture` | — | tài liệu |
| T58 | doctest `Context::texture_info` | t3g | doctest `no_run` | `Context::texture_info` | — | tài liệu |
| T59 | doctest `Context::texture_status` | t3g | doctest `no_run` | `Context::texture_status` | — | tài liệu |
| T60 | doctest `Context::max_texture_dimension` | t3g | doctest `no_run` | `Context::max_texture_dimension` | — | tài liệu |
| T61 | doctest `Context::create_texture_blocking` | t3g | doctest `no_run` | `Context::create_texture_blocking` | — | tài liệu |
| T62 | doctest `Context::update_texture_blocking` | t3g | doctest `no_run` | `Context::update_texture_blocking` | — | tài liệu |
| cũ | `virtual_ten_seconds_runs_to_the_end` | t3e | đã có | — | — | V8 (app không vẽ, không tạo tài nguyên) |
| cũ | `offscreen_texture_create_destroy_without_render_keeps_metadata_bounded` | t3b | đã có | — | — | D2 |
| cũ | `offscreen_texture_reclaim_waits_only_when_it_can_help` | t3c | đã có | — | — | B2 |
| cũ | `offscreen_texture_create_destroy_cycles_return_every_byte` | t3c | đã có | — | — | B1 |
| cũ | `queue_submit_lives_only_in_submit_frame_and_wait_idle` | t3c | đã có | — | — | S-1 của WP-RT1 |
| cũ | `offscreen_texture_device_loss_contract` | t3d | đã có | — | — | V6 |
| cũ | `headless_context_reports_real_resource_stats_after_the_first_frame` | t3e | đã có | — | — | ảnh chụp đầu sự kiện |
<!-- /gen -->

Tiêu chí V của ADR 0013 ở WP này: V7, V8, V9, V10, V15 trọn; V16 phần trạng thái, revision, damage; V13 chạy lại. V1–V6 đã có ở
WP-T1/T2, chỉ chạy lại. V11, V12, V14 và phần pixel của V16 ở WP-IMG.

**V13:** mọi golden hiện có không đổi. Lệnh: các tệp golden trong `GPU_TESTS` với `MACON_REQUIRE_GPU=1`, không đặt
`MACON_UPDATE_GOLDEN`, và `git status` sạch sau khi chạy. Chạy ở t3h, sau commit mã cuối.

**Bốn ca ngân sách** chạy bằng `create_texture` cỡ biết trước, với trần đặt đúng biên và cộng trừ một byte. Ca (b) và (d)
không vẽ khung sau khi hạ trần: headless trả `Error::Budget` từ `run` khi khung vượt trần, là hành vi hiện có.

**Đột biến Rust (t3h):** ít nhất 14 đột biến ứng với 14 đột biến của mô hình, cộng: bỏ gắn sổ của bộ vẽ lười, bỏ kiểm thế
hệ ở ô tiến độ, chờ GPU trước khi rút tiến độ, phát sự kiện sau `exit`. Mỗi đột biến phải bị một test nêu tên bắt.

## 8. Ngân sách hiệu năng (đăng ký trước khi đo; không nới)

P1, P2, P5, P6 và mức 64 ms của P7 là số đề xuất của kế hoạch, không phải của ADR. Trượt thì ghi "KHÔNG ĐẠT" và hỏi chủ dự
án. Đo bản `--release`, xen kẽ ABBA giữa `main` và nhánh, ít nhất 24 vòng.

| Mã | Đo gì | Ngưỡng | Đo bằng | Máy |
|---|---|---|---|---|
| P1 | Thời gian thêm của một sự kiện không đụng texture | p50 ≤ +100 ns | `context_event_overhead_timing` | home1, CPU |
| P2 | Thời gian thêm của tạo rồi huỷ ảnh 1×1 qua `Context` so với gọi thẳng `OffscreenRenderer` | p50 ≤ +1 µs | `texture_call_overhead_timing` | home1, lavapipe |
| P3 | Tạo ảnh 1024² qua `Context`, cột "lời gọi" | có alpha p95 ≤ 4 ms; đục p95 ≤ 2 ms (ADR 0013 6.2) | `offscreen_texture_upload_timing` mở rộng | home1, lavapipe |
| P4 | Khung không dùng texture | p95 ≤ +5% | ví dụ `frame_report` | home1, lavapipe |
| P5 | Phân giải và lấy N báo cáo | tỉ lệ 100k/10k ≤ 14 | `texture_report_cost_timing` | home1, CPU |
| P6 | Rút tiến độ khi có byte chờ | p95 ≤ 50 µs | `texture_progress_poll_timing` | home1, lavapipe |
| P7 | Luồng UI bị chặn trong `create_texture` ở cửa sổ (R-4, X-M) | 1024² như P3; 4096² có alpha p95 ≤ 64 ms | ví dụ `texture_window`, chế độ đo | RTX 5060, người ngồi máy (#116) |

P7 không chặn merge nhưng chặn việc tuyên bố đạt trên GPU thật.

## 9. Thang bước

Mỗi bước là một PR. Hoàn thành khi test của bước ở mục 7 xanh, test cũ xanh, cổng đầy đủ trên home1 xanh với
`MACON_REQUIRE_GPU=1`, `cargo check` cho `wasm32-unknown-unknown` (có và không `--tests`) sạch cảnh báo, và codemap khớp.

| Bước | Nội dung | Điều kiện hoàn thành thêm |
|---|---|---|
| **t3a** | Hai bench P1, P2 trên mã chưa đổi; ghi số nền của P1–P4. Kiểm bằng biên dịch thử: `Context` hôm nay có `Send` không; `&mut dyn` trong `Context` có biên dịch với cách mượn ở 4.1 không | Số nền hai lượt ghi vào tài liệu này; không đổi mã sản phẩm |
| **t3b** | Hàng báo cáo, tách phân giải khỏi damage, trần damage (4.3); mô hình `ownership_model` của WP-T1/T2 thêm phân giải không kèm lấy damage | D1, D2; P5 |
| **t3c** | Mốc submit, ô tiến độ, `poll` không chặn (4.4) | B1, B2; P6; `reclaim` vẫn trả `Ok(false)` ngay khi không có byte chờ |
| **t3d** | Công khai bốn phương thức của `OffscreenRenderer` | Doctest; sửa `///` nói "`render` là mốc công bố" ở `create_texture`, `update_texture` |
| **t3e** | `ResourceService`, trường `resources`, hai cài đặt, headless lười, bốn ca ngân sách | V7, V8, V9; P2 |
| **t3f** | Biến thể `PlatformEvent::TextureStatus`, lượt phát ở cửa sổ và headless | E1–E5, L1; P1; `engine_owned_name` (`headless.rs:390`) coi sự kiện là của engine; tài liệu "Thứ tự phát" cập nhật |
| **t3g** | Công khai tám phương thức của `Context`; ví dụ `texture_window`; `docs/SDK.md` (mẫu luồng nền giải mã rồi `Proxy::wake`), tài liệu của `Context` và câu "không vẽ thì không cần adapter" | V7–V10, V15; ví dụ biên dịch trên CI |
| **t3h** | P3, P4 và kết luận hiệu năng, đột biến, V13, người chạy ví dụ cửa sổ, `docs/RELEASE_NOTES.md` | Mọi ngưỡng có kết luận; biên bản V10 |

Sự kiện (t3f) đứng trước phương thức `Context` (t3g) để API công khai ra đời đã đủ hợp đồng. Ghi chú phát hành có hai đổi
hành vi: thao tác tài nguyên có hiệu lực ngay trong `event`; headless cần adapter khi tạo tài nguyên.

**V10, việc của người xem:** chạy `texture_window`; phím tạo, cập nhật, huỷ texture; cửa sổ in `gpu_bytes_held` và sự kiện.
Đạt khi mỗi thao tác có đúng một sự kiện, byte về giá trị đầu sau khi huỷ và vẽ vài khung, và thu nhỏ, phục hồi không làm
mất sự kiện. Các trường `textures`, `texture_bytes` chỉ có từ WP-T4, nên ví dụ in chúng ở t4c.

## 10. Tương tác với PR đang mở

#195 đọc ở head `7f77d012`, còn mở. #193 **đã merge** vào `main` (`23aa323`) sau khi nhánh này tách ra; đối chiếu bản đã merge.
Cả hai là kế hoạch, chưa có mã.

| Điểm chạm | Phía WP-T3 | Phía kia | Quy tắc |
|---|---|---|---|
| Ô tiến độ và `Queue::on_submitted_work_done` | t3c, `Gpu::submit_frame` (`gpu/context.rs:392`) | #195 bước pb1, mục 3.3.3: cùng cơ chế cho sổ pool | Một ô duy nhất trong `Gpu`. Bên merge trước giao ô; bên sau thêm sổ của mình vào chỗ rút. t3c dùng cùng quy tắc `note_completed` từng báo rồi một `maintain` |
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

Q1 chặn t3e, Q2 và Q4 chặn t3f, Q3 chặn t3d. Q6 không chặn. Q5 chỉ ảnh hưởng WP-T4.

## 13. Việc chuyển sang WP triển khai

- `Context` có `Send` hôm nay không, và trait có cần giới hạn `Send` trên native không (t3a).
- Hàm dựng bộ vẽ headless nhận lỗi tiêm để test thiếu adapter mà không cần máy không có adapter (t3e).
- `poll(PollType::Poll)` có chạy callback của submit vừa xong trên lavapipe và DX12 đúng như tài liệu wgpu không (t3c).
- Bao nhiêu khung trễ giữa lần huỷ và lúc byte về, trên cửa sổ thật (t3h, ghi cùng V10).
- OOM thật trên đường cửa sổ: chỉ kiểm bằng tiêm lỗi như WP-T2. Issue #202 (OOM thật với ảnh không đục) do việc khác xử
  lý; t3d phải rebase lên bản sửa đó nếu nó đã merge.

## 14. Đã chạy khi soạn kế hoạch

Mọi lệnh chạy trên home1 qua `remote-check.sh`; máy dev không chạy cargo hay Python.

| Lệnh | Kết quả |
|---|---|
| `check_plan.py --static` rồi `check_plan.py --write` | 18 mục, 62 test, 48 neo mã, 0 lỗi; mô hình như khối ở mục 6; 4,7 s |
| `cargo fmt --check`, `generate_codemap.py --check`, `check_user_docs.py`, `check_boundaries.py` | xanh |
| `python3 -m unittest discover -s tools -p test_*.py` | 307 test, OK |

Gate nhẹ, vì diff chỉ có `changes/**`: không chạy clippy, test Rust hay build. Mô hình đã bắt hai lỗi của chính oracle khi soạn
(vẫn phân giải kết quả của texture đã huỷ; tính một lần rút tiến độ không có sau khi mất device), không lỗi nào của thiết kế.
Lỗi thứ hai tìm bằng đọc lại mã, lỗi thứ nhất bằng chuỗi vét cạn.
