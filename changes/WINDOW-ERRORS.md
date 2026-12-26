# WINDOW-ERRORS: lỗi GPU ở đường cửa sổ đi đâu (kiểm toán cho Desktop Beta)

Kiểm toán, chưa sửa mã sản phẩm. Số dòng là của `16a3008` (`main`), đường dẫn tính từ `crates/macon-engine/src/`. "#211" là
nhánh `fix/offscreen-oom-error` ở `43b3039`. Mã wgpu đọc là bản 31.0.1. Test tái hiện: `WINDOW-ERRORS-repro/`.

## 1. Kết luận

Đường cửa sổ KHÔNG có đúng lỗi của #202: `Renderer::render` đã đọc error scope trước khi xét kết quả
(`gpu/surface.rs:213-221`), và hỏi lại mất device sau `present`. Nhưng cùng lớp lỗi còn các lỗ hổng dưới đây.

- **#211 chặn được phần panic khi tạo buffer (W-1)**, vì cửa sổ dùng chung mã đó. Nó không sửa các lỗ hổng còn lại.
- **Nặng nhất sau #211 là W-2:** một lần cấp texture thất bại làm hỏng mọi khung sau có dùng texture đó, dù GPU đã có chỗ.
- **Còn hai đường panic trong wgpu (W-5, W-7)**, chỉ thấy bằng đọc mã. Cả hai đã sửa: W-5 ở PR #217 (`FIX-WIN-INIT.md`), W-7 ở mục 6.1.
- **Mất device thì app chỉ còn cách mở lại tiến trình (W-8).** Đây là quyết định sản phẩm, không phải lỗi mã.

## 2. Lỗ hổng

| Mã | Mức | Lỗ hổng | Lỗi đi đâu | #211 sửa? | Bằng chứng |
|---|---|---|---|---|---|
| W-1 | Chặn beta | Mất device hay hết bộ nhớ khi tạo buffer của khung: `create_buffer_init` `expect` (`gpu/batch.rs:144`, `gpu/draw.rs:2169`, `:2196`) | **panic**, app chết | có | test, đỏ trên `main` |
| W-2 | Chặn beta | Khung lỗi để lại tài nguyên hỏng (viewport trong pool, atlas màu): `settle_frame` (`gpu/surface.rs:451`) chỉ thả đích trung gian và attachment nhiều mẫu | báo `GpuError` ở khung lỗi VÀ mọi khung sau có dùng nó, dù GPU đã có chỗ | không: `distrust_frame_resources` chỉ được offscreen gọi | test, đỏ trên #211: 6/6 khung sau vẫn lỗi, cả viewport lẫn atlas màu |
| W-5 | Cao | Lần `configure` ĐẦU TIÊN thất bại (vd. cửa sổ rộng hơn 8192 px, swapchain không tạo được) rồi vẽ: `get_current_texture` (`gpu/surface.rs:300`) khi chưa cấu hình thành công lần nào là lỗi chí tử của wgpu | **panic** | không | chỉ đọc mã, xem 2.1 |
| W-4 | Cao | Hết bộ nhớ có kèm lỗi validation trong cùng khung bị báo là validation: `frame_after_draw` xét validation trước (`gpu/frame.rs:107`). Với OOM thật khi tạo texture, việc có lỗi kèm đó là SUY LUẬN, chưa xác minh (mục 5) | `GpuError(Device("GPU validation error…"))` thay vì `ResourceExhausted` như SDK hứa | không (offscreen thì có) | test, đỏ trên #211 (xem giới hạn ở mục 5) |
| W-6 | Cao | Lỗi GPU lúc tạo bộ vẽ (pipeline, atlas chữ 1 kênh, pass chia alpha) không nằm trong scope: `Renderer::new` (`gpu/surface.rs:56`), `window_gpu` (`:408`) | chỉ **stderr** (`GpuHealth::record_uncaptured`, `resource/mod.rs:261`); `run` không trả `Err`, mọi khung dùng tài nguyên hỏng lỗi mãi | không; `distrust` của nó cũng không tạo lại atlas chữ 1 kênh | chỉ đọc mã |
| W-8 | Cao, cần quyết định | Mất device là hết: engine không tạo lại device, app cũng không có API để làm; `platform::run` lần hai trong tiến trình bị winit từ chối (`EventLoopError::RecreationAttempt`) | `Frame(GpuError(Device))`, mỗi khung được yêu cầu | không | chỉ đọc mã; hợp đồng đã ghi ở SDK và ADR 0014 |
| W-3 (đã sửa, xem 6.1) | Trung bình (chỉ khi bật `GpuTimings`) | `begin_attempt` (`platform/mod.rs:287`) tạo vòng query TRƯỚC scope, và trước khi `render` đọc bộ đếm lỗi (`gpu/surface.rs:210`) | lỗi gốc: chỉ stderr; vòng hỏng được giữ nên mọi khung đo sau đó lỗi | không | test, đỏ trên #211: 6/6 khung sau vẫn lỗi |
| W-7 (đã sửa, xem 6.1) | Trung bình (chỉ `GpuTimings`, backend Vulkan) | `FrameTimer::harvest` gọi `device.poll` (`gpu/frame_timer.rs:312`); fence trả mất device thì wgpu gọi `handle_error_fatal`. `let _ =` không chặn được | **panic** | không | chỉ đọc mã. DX12 không đi đường này: `get_fence_value` luôn `Ok` |
| W-9 (đã sửa, xem 6.2) | Trung bình | Bề mặt `Lost`: engine chỉ `configure` lại (`gpu/surface.rs:308`), wgpu đòi tạo lại surface | thử lại, rồi `GpuError(Surface)`; cửa sổ có thể không hiện lại được | không | chỉ đọc mã; ADR 0014 mục 9 đã nêu "Hỏng surface" |
| W-10 (đã sửa phần lớn, xem 6.1) | Trung bình | Mất device khi app theo sự kiện đang rảnh: callback chỉ ghi `GpuHealth`, không đánh thức vòng lặp (`gpu/surface.rs:546`) | app chỉ biết ở khung kế, có thể rất lâu sau | không | chỉ đọc mã |
| W-11 (đã đóng, xem dưới bảng) | Thấp | App không phân biệt được mất device với validation, trừ khi so chuỗi: cả hai là `Error::Device(String)`, và chuỗi khác offscreen ("GPU device lost" so với "thiết bị GPU đã mất") | tới app, nhưng mơ hồ | không | `gpu/frame.rs:107`, `gpu/context.rs:637` |
| W-12 (đã sửa, xem 6.2) | Thấp | Lỗi của `present` không làm mất device: chạy sau khi bộ đếm đã đọc (`gpu/surface.rs:216`, `:244`) | chỉ stderr; khung báo `Success`. wgpu còn bỏ hẳn trạng thái `Lost`/`Outdated` của present, lần lấy texture kế mới thấy | không | chỉ đọc mã |
| W-13 (đã sửa, xem 6.2) | Thấp | Cửa sổ kéo rộng hơn `max_texture_dimension_2d` (8192, giới hạn mặc định mà engine xin) sau khi đã chạy | `GpuError` validation ở mọi khung tới khi thu nhỏ; thông báo đúng nhưng loại lỗi không gợi ý cách xử lý | không | chỉ đọc mã |

**W-11 đã đóng:** mất device là biến thể riêng `Error::DeviceLost(String)` ở mọi đường (ADR 0013 QĐ-9, ADR 0014 4.3); app
không còn phải so chuỗi. `Error::Device` giữ cho validation và lỗi tạo device.

### 2.1. Vì sao W-1 và W-5 xảy ra được ngoài đời

- **W-1.** Trên DX12, lấy texture bề mặt không hỏi device còn sống không (`wgpu-hal dx12/mod.rs`, `acquire_texture`). GPU bị
  reset lúc app rảnh thì lệnh đầu tiên chạm device là lệnh tạo tài nguyên của khung. Cảnh chỉ có hình và chữ một kênh thì đó
  chính là `create_buffer_init`: driver trả `DEVICE_REMOVED`, wgpu trả buffer hỏng, `expect` panic.
- **W-5.** wgpu giữ `configured_device` chỉ sau một `configure` thành công. Chuỗi: `Renderer::new` gọi `resize`, lỗi vào
  scope, `configured = None`; khung đầu gọi `apply_config` lần nữa, lại lỗi, rồi vẫn gọi `get_current_texture`; core trả
  `NotConfigured`, không có device để báo nên `handle_error_fatal` panic. Đã cấu hình được một lần thì cùng lỗi chỉ thành
  `CurrentSurfaceTexture::Validation`, tức `GpuError`. Không tái hiện được bằng test: cần cửa sổ thật.

## 3. Mọi điểm lỗi trên đường khung

| Bước | Tệp:dòng | Lỗi có thể có | Đi đâu |
|---|---|---|---|
| Tạo instance, surface, adapter, device | `gpu/surface.rs:56`, `:408` | không có surface, adapter, device; `X4` không hỗ trợ | `Err` của `run` (`platform/mod.rs:455`, `:166`) |
| Tạo pipeline, atlas, sampler lúc khởi tạo | `gpu/context.rs:182`, `gpu/text_render.rs:176`, `gpu/unpremultiply.rs:69` | OOM, validation | stderr (**W-6**) |
| `configure` lúc resize | `gpu/surface.rs:117` | OOM, validation | hoãn tới khung kế (`deferred`, `:272`); lỗi đầu tiên được giữ |
| `configure` đầu khung | `gpu/surface.rs:295` | như trên | scope của khung; lần đầu tiên: **W-5** |
| Lấy texture bề mặt | `gpu/surface.rs:300` | `Timeout`, `Outdated`, `Lost` | thử lại tối đa `MAX_FRAME_RETRIES`, rồi `GpuError(Surface)` (**W-9**) |
| như trên | như trên | `Occluded` | `Success { presented: false }` |
| như trên | như trên | `Validation`, mất device | `GpuError` |
| Texture viewport, lớp | `gpu/targets.rs:333` | OOM, validation | `GpuError` (**W-4**); ô hỏng còn lại (**W-2**) |
| Attachment nhiều mẫu | `gpu/targets.rs:333` | OOM, validation | `GpuError` (**W-4**); được thả, vẽ 1 mẫu vài khung |
| Đích trung gian `PostMultiplied` | `gpu/unpremultiply.rs:203` | OOM, validation | `GpuError` (**W-4**); được thả |
| Atlas màu | `gpu/text_render.rs:526` | OOM, validation | `GpuError` (**W-4**); atlas hỏng còn lại (**W-2**) |
| Nạp glyph | `gpu/text_render.rs:546` | validation; khung bị từ chối | scope của khung; khung bị từ chối ở submit KHÔNG làm mất glyph: khung sau vẽ đúng (test đạt) |
| Atlas đầy, vượt ngân sách | `gpu/text_render.rs:469` | hết chỗ | `NeedsRetry` một lần, rồi `ResourceExhausted`; số bỏ ở `Diagnostics` |
| Buffer instance, paint, path | `gpu/batch.rs:144`, `gpu/draw.rs:2169`, `:2196` | OOM, mất device | **panic** (**W-1**) |
| Pipeline tạo lười | `gpu/draw.rs:1311-1317` | validation | scope của khung; pipeline hỏng được giữ, `distrust` của #211 cũng không bỏ (đã sửa ở #493: khung lỗi bỏ mọi pipeline tạo trong lượt vẽ) |
| `submit` | `gpu/context.rs:392` | validation; OOM (kéo theo mất device) | `GpuError` |
| `present` | `gpu/surface.rs:244` | lỗi device | mất device, đọc lại ngay sau đó: `GpuError` |
| như trên | như trên | lỗi khác | stderr (**W-12**, đã sửa, xem 6.2) |
| Tạo vòng timer | `gpu/context.rs:263`, `gpu/frame_timer.rs:118` | OOM, validation | stderr (**W-3**, đã sửa, xem 6.1) |
| `map_async` của timer | `gpu/frame_timer.rs:278` | lỗi map | đếm `gpu_samples_dropped`, không ảnh hưởng khung |
| `poll` của timer | `gpu/frame_timer.rs:312` | mất device | **panic** trên Vulkan (**W-7**, đã sửa: bỏ hẳn `poll`, xem 6.1) |
| Hẹn giờ, `wake`, clipboard | `runtime/scheduler.rs:261`, `platform/mod.rs:50` | quá số hẹn, vòng lặp đã đóng, clipboard lỗi | `Err` hoặc sự kiện cho app |

Hành vi có chủ đích, đã ghi ở `runtime/frame.rs:32`: khung lỗi vẫn được `present` (có thể là khung đen), và engine không tự
vẽ lại sau `GpuError`/`ResourceExhausted`. App theo sự kiện phải tự xin khung nếu muốn thử lại.

Khung lỗi cứng 3 lần liên tiếp thì vòng lặp liên tục ngừng tự vẽ (`gpu/surface.rs:176`, `platform/mod.rs:367`). Với W-2, đó là
trạng thái không tự ra được: mỗi khung app xin thêm lại lỗi vì cùng tài nguyên hỏng.

## 4. unwrap, expect, panic, assert trong mã sản phẩm

Liệt kê bằng `strix refs`, bỏ mã test. Chưa tìm chỉ số ngoài mảng, chia cho 0 và panic bên trong thư viện (trừ các đường
wgpu đã nêu).

**Lỗi GPU kích hoạt được:** ba chỗ `create_buffer_init` (W-1), `get_current_texture` (W-5), `device.poll` (W-7, đã bỏ, xem 6.1).

**`expect`, `unreachable!`, `assert!` chạy cả ở release.** Đều là bất biến nội bộ; không thấy lỗi GPU nào làm sai chúng:

- `gpu/targets.rs:209`, `:244`, `:505`, `:518`, `:532`: sổ ô và mảng texture khớp nhau. Texture hỏng vẫn là một đối tượng.
- `graphics/path.rs:1539`, `:1541`; `text/cache.rs:371`; `memory/mod.rs:527`, `:554`: số đếm vừa `u32`, đã chuẩn bị.
- `resource/ledger.rs:1312`, `:1319`; `resource/table.rs:233`, `:411`; `graphics/texture.rs:968`: vé và ô của kho texture. Cửa
  sổ chưa có API texture.
- `gpu/blur_plan/footprint.rs:14`: tham số blur.

**`debug_assert`, chỉ ở bản debug:**

- `gpu/context.rs:327`, `:339`, `:350`, `:365`, `:378`, `:394`, `:421`, `:486`, `:493`
- `gpu/draw.rs:552`, `:593`, `:898`, `:935`, `:1181`, `:1319`, `:1640`
- `gpu/targets.rs:113`, `:164`, `:187`, `:287`, `:303`
- `gpu/targets/book.rs:135`, `:480`, `:496`, `:512`, `:525`, `:689`, `:702`
- `gpu/retained.rs:153`, `:162`, `:339`, `:347`, `:380` (cửa sổ không bật `R`)
- `gpu/admit.rs:113`, `:144`; `gpu/pipeline.rs:49`; `gpu/samples.rs:94`, `:114`; `gpu/plan.rs:445`
- `gpu/effect_bounds.rs:220`; `gpu/text_render.rs:329`; `gpu/unpremultiply.rs:137`, `:222`
- `graphics/texture.rs:184`, `:206`, `:834`
- `damage.rs:489`, `:577`, `:682`, `:713`, `:739`, `:741`, `:752`, `:994`; `damage/merge.rs:379`

Không chỗ nào kiểm pixel hay kết quả GPU, tức không có cái tương tự `debug_assert!` của #202. `gpu/textures.rs:685`, `:686` là
móc tiêm lỗi của test.

`Mutex` của `GpuHealth` chịu được poison (`resource/mod.rs:233`, `:250`).

## 5. Test tái hiện

Test nằm ngoài `src/` vì chúng đòi hành vi đúng nên đang đỏ; `stage.sh` ghép chúng vào một cây tạm. Khung chạy các hàm thật của
`Renderer::render` trên texture đại diện cho bề mặt. Không có `configure`, `get_current_texture`, `present`.

Chạy trên home1 (llvmpipe, `MACON_REQUIRE_GPU=1`, một luồng test). Đầu ra gốc, mã thoát và adapter: `WINDOW-ERRORS-repro/logs/`.
Cách kiểm của từng ca:

- **W-2 (viewport, atlas màu), W-3, glyph:** một lượt đối chứng không tiêm (1 khung tiêm + 6 khung, đều phải đạt, ảnh không
  rỗng), rồi một lượt tiêm: khung lỗi, sau đó 6 khung bình thường, ảnh cuối so với đối chứng.
- **W-1:** một khung đối chứng và một khung mất device, cùng một bộ vẽ. Không có khung sau (device đã mất).
- **W-4:** một khung đối chứng, rồi một khung tiêm trên bộ vẽ mới. Chỉ kiểm khung đó.

| Test | `main` `16a3008` | #211 `43b3039` |
|---|---|---|
| W-1 mất device giữa khung | **đỏ**: panic "Failed to get mapped range… 'rect instances'" | đạt: `GpuError(Device("GPU device lost…"))` |
| W-2 texture viewport hỏng | không chạy (1) | **đỏ**: 6/6 khung sau vẫn lỗi |
| W-2 atlas màu hỏng | không chạy (1) | **đỏ**: 6/6 khung sau vẫn lỗi |
| W-3 vòng timer hỏng | không chạy (1) | **đỏ**: 6/6 khung sau vẫn lỗi; lỗi gốc ra ngoài scope |
| W-4 hết bộ nhớ khi tạo viewport | không chạy (1) | **đỏ**: `GpuError(validation)` thay vì `ResourceExhausted` |
| Glyph nạp trong khung bị từ chối | không chạy (1) | đạt: khung sau giống từng byte ảnh đối chứng |

(1) Cần móc `gpu::frame_fault` chỉ có ở #211. Mã `settle_frame`, `begin_attempt` và `frame_after_draw` của cửa sổ không đổi giữa
hai cây, nên suy ra `main` cũng vậy.

Giới hạn của W-4: móc tiêm tạo texture bằng một mô tả sai và tự đặt cờ hết bộ nhớ. Test chỉ chứng minh: khi một khung có CẢ
cờ hết bộ nhớ lẫn lỗi validation thì cửa sổ báo validation. Ở lượt W-2 viewport, các khung sau không tạo lại texture, chỉ dùng
texture hỏng, và báo validation (`TextureView … is invalid`); đó là khung KHÁC khung cấp phát. Chuỗi "OOM thật → lỗi validation
ngay trong cùng khung" CHƯA được xác minh.

Bản đầu của test W-1 báo `Success` trên #211 vì móc không chờ callback mất device. Đó đúng là độ trễ đã ghi ở `runtime/frame.rs:32`
(khung kế mới báo lỗi), không phải lỗ hổng mới.

Giới hạn: tài nguyên hỏng và mất device là thật (`device.destroy()`); nhãn "hết bộ nhớ" là giả, như ở #211. Adapter là
llvmpipe, chưa thử trên card thật.

## 6. Đề xuất sửa, theo thứ tự

1. **Merge #211** (W-1). Thêm `device_lost_mid_frame_is_reported_not_a_panic` vào mã test của crate.
2. **W-2, W-3:** `Renderer::render` gọi `distrust_frame_resources` khi `scope_failed`. Hàm đó cần khung đã đóng, nên gọi cạnh
   `settle_frame`. Đưa `begin_attempt` vào trong scope như #211 làm cho offscreen, hoặc đọc bộ đếm lỗi trước nó.
3. **W-4:** `frame_after_draw` xét hết bộ nhớ trước validation. Sửa cả test đang chốt thứ tự cũ (`gpu/frame.rs:311`). Thứ tự
   với mất device: xem câu hỏi 2.
4. **W-5:** `prepare_and_draw` đọc kết quả `configure` trước khi lấy texture; chưa cấu hình được lần nào thì trả
   `GpuError(Surface)`, không gọi `get_current_texture`.
5. **W-6:** bọc phần tạo bộ vẽ trong `with_frame_scopes`; có lỗi thì `run` trả `Err`.
6. **W-7:** không gọi `poll` khi device đã mất. Cách này chỉ thu hẹp cửa sổ lỗi; muốn hết hẳn thì wgpu phải trả lỗi.
7. **W-10, W-11, W-12:** callback mất device đánh thức vòng lặp và phát đúng một `Frame`; thống nhất thông báo; đọc lại bộ đếm
   sau `present`.
8. **W-8, W-9:** tạo lại surface, rồi device. Việc lớn, cần quyết định trước.

Lúc kiểm toán, các đề xuất này chưa được viết hay chạy thử; phần đã làm sau đó ghi ở 6.1 trở đi. Mục 2 đến 5 là thay đổi nhỏ, tách được thành từng PR. Tôi đề nghị coi mục 1 đến 5 là điều kiện của beta.

### 6.1. Đã sửa ở nhánh `fix/window-redraw-loop` (2026-12-22)

- **Issue #226.** `Gpu::wants_path_frame` đọc van path, van chỉ đổi khi có khung submit. `surface::path_frame_due` chỉ nghe nó
  khi chính lần thử này đã submit và vòng lặp không dừng tự vẽ. Cửa sổ bị che cũng không submit, nên lúc nó hiện lại
  (`Occluded(false)`) `platform` xin một khung nếu còn path bị hoãn (`Renderer::has_deferred_paths`).
- **W-3.** `surface::begin_attempt` bọc phần tạo vòng timer bằng scope có đếm lỗi, bỏ ngay vòng hỏng; lỗi tính vào khung. Từ
  #218, `settle_frame` đã bỏ vòng hỏng sau khung lỗi, nên phần còn lại của W-3 là lỗi gốc bị mất và khung bị từ chối.
- **W-7.** Bỏ hẳn `device.poll` thay vì hỏi mất device trước nó. `Queue::submit` của wgpu-core 31.0.1 tự gọi
  `Device::maintain(Poll)` và chạy callback map; lỗi ở đó không đi qua `handle_error_fatal`.
- **W-10.** `GpuHealth::on_lost` → `Proxy::device_lost` → `Runner::drain_proxy` phát đúng một `Frame`; `LossReport` nhớ khung nào
  đã báo. **Còn lại:** wgpu chỉ gọi callback bên trong một lời gọi của engine (`Device::lose`, `maintain`). App đứng yên hoàn
  toàn không gọi gì, nên vẫn chưa biết ngay; muốn vậy phải dò định kỳ, chưa làm.

### 6.2. Đã sửa ở nhánh `fix/window-batch` (2026-12-23)

Kiểm bằng test đơn vị và quét nguồn trên adapter phần mềm. Chưa mục nào chạy trên cửa sổ thật.

- **W-12.** `surface::present_checked` present trong scope riêng có đếm lỗi: lỗi thành kết quả của khung, là lỗi cứng, và bề
  mặt được cấu hình lại ở khung sau. **Còn lại:** wgpu 31.0.1 bỏ trạng thái `Lost`/`Outdated` của present
  (`wgpu_core.rs:1916`), lần lấy texture kế mới thấy; engine không đọc được.
- **W-13.** `window_gpu` xin `max_texture_dimension_2d` thật của adapter. Texture của app và viewport giữ 8192
  (`target::scene_texture_limit`). Cửa sổ vượt cả giới hạn thật thì vẫn lỗi ở mọi khung như trước.
- **W-9.** `recovery_after` tách `Lost` khỏi `Outdated`; `surface::recover_surface` tạo bề mặt mới từ cửa sổ, thả bề mặt cũ rồi
  mới cấu hình. Cấu hình lỗi thì `configured` về `None`, nên khung sau cấu hình lại trước khi lấy texture (không panic như W-5).
  **Còn lại:** không phục hồi mất device (W-8); định dạng bề mặt giữ như lúc mở cửa sổ, nên nếu bề mặt mới không nhận định
  dạng đó thì khung báo lỗi cấu hình.

## 7. Câu hỏi cho chủ dự án

1. **Mất device ở beta:** chấp nhận "báo lỗi, người dùng mở lại app", hay engine phải tự tạo lại device? Đề nghị: beta chỉ báo
   lỗi, nhưng báo ngay (W-10) và bằng một loại lỗi riêng. Tự phục hồi để sau, theo ADR 0014.
2. **Vừa hết bộ nhớ vừa mất device trong một khung:** offscreen (#211) báo hết bộ nhớ trước, cửa sổ báo mất device trước. Giữ
   khác nhau hay thống nhất? Đề nghị giữ mất device trước ở cửa sổ, vì đó là lỗi không phục hồi được.
3. **Sau `ResourceExhausted`**, engine có nên tự vẽ lại một lần không? Hiện app theo sự kiện có thể để khung đen tới sự kiện
   kế tiếp. Đề nghị: có, đúng một lần, sau khi W-2 đã sửa.
4. **Biến thể lỗi mới** (vd. `Error::DeviceLost`): thêm bây giờ khi API còn alpha? `Error` đã `#[non_exhaustive]`.
5. **Cửa sổ rộng hơn 8192 px (đã quyết 2026-12-22: xin giới hạn thật, xem 6.2):** xin giới hạn thật của adapter, hay kẹp kích thước và để hệ thống kéo giãn?
6. **Kiểm trên card thật:** cho phép một lượt gây GPU reset (`dxcap -forcetdr`) và một lượt hết VRAM với ví dụ cửa sổ không?
   Cả hai có thể làm gián đoạn máy.
