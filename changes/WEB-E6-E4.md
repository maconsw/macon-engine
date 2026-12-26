# WEB-E6-E4: gỡ bản đồ khỏi trang, và chữ Việt trên web

Kế hoạch cho issue #459, mục E6 và E4. Yêu cầu gốc: `docs/tech/macon-engine-requirements.md` của kho `city`, E4 và E6. Đọc mã ngày
2026-12-25 trên `e64c296a`, `winit` 0.30.13, `wgpu` 31.0.1. **Đã có mã (bước 1–9), đã biên dịch cho `wasm32`, chưa chạy trên trình
duyệt**: mọi kết luận về trình duyệt dưới đây là đọc mã. Chỗ mã khác kế hoạch: mục 6; mục đó đúng khi hai bên trái nhau.

Đạt khi:

- **E6:** ẩn rồi mở lại bản đồ 20 lần trên cùng trang, bộ nhớ không tăng dần; sau khi gỡ không còn vòng lặp, hàm nghe hay thiết bị GPU.
- **E4:** có ví dụ nạp font trên web; "Bến Suối · Trạm y tế" đủ dấu, rõ ở mọi mức phóng.

Hai mục độc lập. Làm E6 trước: ví dụ của E4 dùng `startMap`/`stopMap` của E6.

## 1. Mã hiện nay làm gì

### 1.1 winit có cho thoát vòng lặp trên web không: CÓ

| Bước | Chỗ trong `winit-0.30.13/src` | Việc |
|---|---|---|
| Xin thoát | `event_loop.rs:464`, `platform_impl/web/event_loop/runner.rs:770` | `ActiveEventLoop::exit` đặt cờ |
| Cuối lượt | `runner.rs:559` `run_until_cleared` | Sau `AboutToWait`: `apply_control_flow` sang `State::Exit`, rồi `handle_loop_destroyed` |
| Dọn | `runner.rs:688` `handle_loop_destroyed` | Phát `LoopExiting`; gỡ hàm nghe của trang (`pagehide`, `pointermove`, `wheel`, phím...); thả hàm xử lý, tức cả `Runner` của engine; `Canvas::remove_listeners` cho mọi canvas |
| Canvas | `web_sys/canvas.rs:504` `remove_listeners` | Gỡ hàm nghe của canvas, `ResizeObserver` (`resize_scaling.rs:274` gọi `disconnect`), `IntersectionObserver`, huỷ `requestAnimationFrame` |
| Dựng lại | `event_loop/mod.rs:73` (`spawn` truyền `true`), `runner.rs:719`, `event_loop.rs:131` | Vòng lặp chạy bằng `spawn_app` (engine đang dùng) thì được tạo `EventLoop` mới sau khi cái cũ đã dọn xong. Gọi sớm hơn: `RecreationAttempt` (`event_loop.rs:119`) |

Hai hệ quả:

1. **Phải thoát cả vòng lặp, không chỉ thả `Window`.** Khi vòng lặp còn chạy, `all_canvases` giữ một `DispatchRunner`, tức một đầu gửi
   của kênh (`async/dispatcher.rs:91`). `Inner` của cửa sổ chỉ bị thả khi mọi đầu gửi đã mất (`async/wrapper.rs:36`), mà `all_canvases` chỉ
   bỏ mục đó sau khi `Inner` bị thả (`window.rs:424`, `runner.rs:544`). Thêm nữa, hàm của `ResizeObserver` giữ chính `Rc<Canvas>`
   (`window_target.rs:75`). Vậy thả `Window` giữa chừng **không gỡ hàm nghe nào**. Cách "một vòng lặp, gỡ từng cửa sổ" của ADR 0018 QĐ-12 sẽ
   rò trên bản winit này; ghi lại ở bước w3 của `WP-WEB.md`.
2. **Dừng là bất đồng bộ.** Lời đánh thức từ trang vào vòng lặp qua `queueMicrotask` (`runner.rs:454`). Trang phải đợi báo đã dừng rồi mới
   dựng lại.

### 1.2 Engine đã có và còn thiếu

Đã có: `App` gọi `ctx.exit()` thì winit dọn như bảng trên; `WheelPosition` tự gỡ hàm nghe `wheel` khi bị thả cùng `Runner`.

| # | Thiếu | Bằng chứng |
|---|---|---|
| T-1 | Trang không có lệnh dừng; đang chờ GPU thì `App` cũng chưa nhận sự kiện nào để gọi `exit` | `platform/web.rs:51`; `platform/mod.rs:978` (`drain_proxy` giữ lại khi chưa có `state`) |
| T-2 | **GPU không được trả.** Trên web, `Drop` của device, buffer, texture và surface trong `wgpu` là hàm rỗng: bộ nhớ đợi trình duyệt dọn rác | `wgpu-31.0.1/src/backend/webgpu.rs:2946`, `:3218`, `:3294`, `:4732` |
| T-3 | Đóng ứng dụng trên web không đi qua `Retired::release` | `gpu_slot.rs:210` chỉ `take_if(closes_elsewhere)`; `gpu/release.rs:82` trả `false` trên `wasm32` |
| T-4 | Mỗi lần dựng lại móc thêm một móc panic, chồng mãi | `platform/web.rs:182`; chú thích ở `start` chỉ đúng khi trang có một vòng lặp suốt đời |
| T-5 | Trang không biết đã dừng; `data-macon-error` của lần hỏng trước còn lại sau lần chạy tốt | `platform/web.rs:149`, `:155` |
| T-6 | `Proxy` không bị đóng khi vòng lặp web dừng (`close()` chỉ gọi sau `run_app`). Hiện vẫn trả lỗi vì đầu nhận đã mất, nhưng chỉ ở lần gửi kế tiếp có `pending == 0` | `platform/mod.rs:343`, `runtime/scheduler.rs:267` |
| T-7 | Canvas bị gỡ khỏi trang mà không báo: `ResizeObserver` báo cỡ 0, engine coi như thu nhỏ và giữ nguyên mọi thứ | `platform/mod.rs:287`; `resize_scaling.rs:227` |

`GPUDevice.destroy()` theo chuẩn WebGPU trả mọi buffer và texture của device đó, nên **không cần** gọi `destroy()` từng tài nguyên lúc gỡ.

## 2. E6: thiết kế

### 2.1 API cộng thêm: một hàm

```rust
/// Stops the application that [`run_on_canvas`] started on `<canvas id="canvas_id">` and releases its GPU device.
/// **Experimental**; `wasm32` only.
///
/// Returns at once; the page must wait until `data-macon-state` on the canvas is `stopped` before it calls
/// `run_on_canvas` again. The application receives [`PlatformEvent::CloseRequested`] as its last event and is then
/// dropped; it cannot refuse. An application whose GPU is still being requested receives nothing.
///
/// Returns `true` if such an application is running or already stopping. Calling it again is harmless.
pub fn stop_on_canvas(canvas_id: &str) -> bool
```

Không đổi chữ ký `run_on_canvas`. Không thêm biến thể `PlatformEvent`. Thêm một giá trị `stopped` cho `data-macon-state` (trang đã được dặn
bỏ qua giá trị lạ).

Vì sao không phải `AppHandle::unmount()` (A-2): `fn main() -> Result<(), Error>` của ứng dụng hiện có sẽ vỡ, và nhiều canvas trên một vòng
lặp chưa làm được với winit này (1.1). Hàm nhận id đủ cho E6; A-2 vẫn để mở.

### 2.2 Ai làm gì

| Bên | Việc |
|---|---|
| Trang | Gọi hàm `wasm-bindgen` của ứng dụng (ví dụ: `stopMap`), hàm đó gọi `stop_on_canvas`. Đợi `stopped` nếu muốn mở lại. Gỡ canvas trước hay sau đều được: `MutationObserver` gắn thẳng vào canvas vẫn chạy khi nó rời trang |
| `App` | Nhận `CloseRequested` (lưu trạng thái nếu cần), rồi `Drop`. Đang chờ GPU thì chỉ có `Drop` |
| Engine | Đóng `Proxy`, bỏ bề mặt, `device.destroy()`, ghi `stopped` |
| winit | Gỡ hàm nghe, `ResizeObserver`, `requestAnimationFrame`, hẹn giờ; cho phép dựng lại |

Trạng thái: `starting` → `ready` → `stopped`; `starting` → `failed`. Lỗi giữ `failed`, không bị `stopped` đè. `App` tự gọi `exit()` cũng ra
`stopped`. Bộ nhớ wasm không trả lại hệ điều hành (chuẩn wasm không cho thu nhỏ); đạt nghĩa là **đi ngang** sau vài vòng.

### 2.3 Quyết định trong thiết kế

- **Yêu cầu dừng đi riêng, không dùng bit của `pending`.** `Proxy::post` chỉ đánh thức khi `pending` từ 0 sang khác 0, và lúc chờ GPU thì
  `pending` không được lấy ra. Nếu trang đã gọi `wake()` trước đó, một bit mới sẽ không đánh thức ai và lệnh dừng bị mất.
- **Dừng lúc đang chờ GPU: đợi yêu cầu được trả lời rồi mới dọn.** Bỏ ngang future thì `GPUDevice` tới sau không ai `destroy()`. Thời gian đợi đã
  có trần `ANSWER_LIMIT` = 30 s. Trong lúc đó trạng thái vẫn là `starting`.
- **Dọn ở `ApplicationHandler::exiting`** (winit gọi khi `LoopExiting`): một chỗ cho cả `stop_on_canvas`, `exit()` và lỗi khởi tạo. Chỉ trên
  `wasm32`; native giữ nguyên thứ tự hiện nay.
- **`device.destroy()` trong `Retired::release`**, sau khi thả bề mặt. Đường thay bộ vẽ đã mất GPU dùng chung hàm này nên cũng trả device cũ.
- **Canvas bị gỡ mà không báo.** Khi cỡ canvas là 0, cứ 5 s kiểm `isConnected` một lần. Hai lần kiểm liên tiếp thấy đã rời trang thì dừng như
  `stop_on_canvas`. Vậy: dừng sau 5–10 s; canvas được chuyển chỗ trong trang thì không bị dừng; canvas chỉ ẩn (`display: none`) thì sống tiếp và tốn một lần
  thức mỗi 5 s; canvas ẩn trước rồi mới bị gỡ vẫn bắt được.

### 2.4 Các bước

Mỗi bước là một commit, viết test đỏ trước. Không đụng `gpu/draw*`, `gpu/context.rs`.

**Bước 1. `runtime/scheduler.rs`: `Proxy` mang yêu cầu dừng.**

- `pub(crate) fn stop(&self) -> Result<(), Error>`: đặt `ProxyShared::stop: AtomicBool`, **luôn** gọi `waker.wake()`; đã đóng thì
  `Err(Error::EventLoop("closed"))`.
- `pub(crate) fn stop_requested(&self) -> bool`: không xoá cờ.
- Test: `stop_wakes_the_loop_even_with_a_request_pending` (gọi `wake()` rồi `stop()`: waker được gọi 2 lần);
  `stop_keeps_the_other_requests` (sau `stop()`, `take().woken` vẫn đúng); `stopping_a_closed_loop_is_an_error`.

**Bước 2. Tệp mới `platform/teardown.rs`: quyết định, không biết trình duyệt.**

```rust
pub(super) enum StopStep { Nothing, WaitForGpu, Leave { tell_app: bool } }
/// `opening`: bộ vẽ ĐẦU TIÊN đang được tạo. `running`: `App` đã nhận sự kiện đầu.
pub(super) fn stop_step(requested: bool, opening: bool, running: bool, exiting: bool) -> StopStep;

pub(super) const DETACH_CHECK: Duration = Duration::from_secs(5);
#[derive(Default)]
pub(super) struct DetachWatch { check_at: Option<Instant>, away: bool }
impl DetachWatch {
    pub(super) fn resized(&mut self, has_area: bool, now: Instant);   // có diện tích: xoá; cỡ 0: hẹn now + DETACH_CHECK nếu chưa hẹn
    pub(super) fn deadline(&self) -> Option<Instant>;
    /// `true`: dừng. Chỉ gọi `connected` khi đã tới hạn.
    pub(super) fn check(&mut self, now: Instant, connected: impl FnOnce() -> bool) -> bool;
}
```

- `exiting` thắng mọi cờ (`Nothing`); rồi `opening` (`WaitForGpu`); rồi `Leave { tell_app: running }`. Đang thay bộ vẽ đã mất GPU (có `state`)
  thì tính là `running`, không phải `opening`: xem rủi ro R-3.
- Test: đủ bảng của `stop_step`; `a_hidden_canvas_is_never_stopped` (100 lần kiểm, `connected` = true);
  `a_canvas_away_for_two_checks_stops`; `a_canvas_that_comes_back_between_checks_stays`; `a_canvas_with_an_area_is_not_checked`.

**Bước 3. `platform/page.rs`: chữ của trạng thái.**

- `pub(super) fn end_state(failed: bool) -> Option<&'static str>`: `None` khi đã hỏng, ngược lại `Some("stopped")`.
- `pub(super) fn may_write_start_error(state: Option<&str>) -> bool`: `false` chỉ với `starting` và `ready`. Thay điều kiện
  `!has_attribute(STATE)` trong `run_on_canvas`, nếu không thì lần chạy lại hỏng trên canvas `stopped` sẽ im lặng.
- `panic_may_report`: thêm `stopped` vào các trạng thái không ghi đè.

**Bước 4. Trả GPU: `gpu/release.rs`, `platform/gpu_slot.rs`.**

- `Retired::release`, nhánh `safe.is_ok()`: sau `drop(surface); drop(post);`, `if cfg!(target_arch = "wasm32") { gpu.core.device.destroy(); }`,
  rồi mới `drop(adapter); drop(gpu)`.
- `WindowRenderer::closes_elsewhere` đổi tên thành `closes_explicitly` và trả `cfg!(target_arch = "wasm32") || self.may_leave_thread()`, nên
  `GpuSlot::close` lấy bộ vẽ ra và gọi `close()` trên web. Trên native giá trị không đổi. Rà mọi chỗ gọi hàm cũ trước khi đổi tên.
- Test: `FakeRenderer` đã có `closed` và `ui_thread_only`; thêm `closing_releases_a_renderer_that_must_be_closed_explicitly`; các test đóng hiện có
  phải xanh nguyên văn.
- `device.destroy()` làm `lost` được trả lời với lý do `Destroyed`. `Proxy` đã đóng nên vòng lặp không bị gọi; kiểm thêm rằng callback trong
  `attach_health` không in lỗi ra console ở lý do này.

**Bước 5. `platform/mod.rs`: nối vào `Runner`.**

- Trường mới `detach: DetachWatch` (chỉ `wasm32`).
- `fn serve_stop(&mut self, event_loop) -> bool`: gọi `stop_step`; `Leave { tell_app: true }` thì `dispatch_event(CloseRequested)` rồi
  `event_loop.exit()` **dù `App` không gọi `exit`**; `tell_app: false` thì chỉ `exit()`.
- Gọi ở đầu `user_event`, ngay sau khi `finish_opening` có câu trả lời (trước `start`, để `App` không nhận gì), và trong `about_to_wait` khi
  `DetachWatch::check` trả `true`.
- `window_event`, nhánh `Resized`, và `start` với cỡ đầu tiên (lúc chờ GPU `window_event` bỏ mọi sự kiện, nên canvas mất lúc đó chỉ thấy được
  ở đây): `self.detach.resized(has_area(..), now)`. `about_to_wait`: thêm `self.detach.deadline()` vào chuỗi `earliest`.
- `fn exiting(&mut self, ..)`: trên `wasm32`, theo thứ tự `self.proxy.close()`, `self.opening = None`, `self.state = None` (chạy
  `Gfx::drop`), `self.wheel = None`, rồi `web::ended(canvas, self.error.is_some())`.
- Dừng khi bộ vẽ đầu tiên vừa tạo xong: bộ vẽ đó phải đi qua `close()`, không được `drop` thẳng.
- Test trên native, theo khuôn `ClipboardSim`: `a_stop_reaches_the_app_as_its_last_event`, `an_app_cannot_refuse_a_stop`,
  `a_stop_while_the_gpu_opens_never_reaches_the_app`.

**Bước 6. `platform/web.rs`: hàm công khai.**

- `thread_local! { static RUNNING: RefCell<Option<(String, Proxy)>> }`: đặt trong `start` ngay **trước** `spawn_app`, vì `spawn_app` chạy
  `resumed` ngay trong lời gọi và có thể hỏng ở đó. `ended` xoá.
- `stop_on_canvas`: chép `Proxy` ra khỏi `RefCell` rồi mới gọi `stop()`. Trang có thể gọi hàm này từ trong hàm JS mà `App` đang gọi.
- `opening`: xoá `data-macon-error`. Móc panic: cài một lần (`std::sync::Once`), đọc id canvas hiện tại từ một `Mutex<String>`.
- Kiểu công khai chỉ có `&str` và `bool`. `is_connected` cần tính năng `Node` của `web-sys`, winit đã bật.
- Sửa rustdoc của `run_on_canvas` (bỏ "gỡ khỏi trang" khỏi phần chưa có) và dịch sang tiếng Anh; `docs/SDK.md`, `docs/RELEASE_NOTES.md`,
  CODEMAP, dòng A-2 trong `WP-WEB.md`.

**Bước 7. Ví dụ `web_map`.**

- `main` trên web không tự chạy nữa: `init()` chỉ chạy `main` một lần cho mỗi module. Thêm hai hàm cho trang: `startMap(canvasId)` (ném `Error`
  khi hỏng) và `stopMap(canvasId) -> bool`.
- `Inbox::disconnect()` (bỏ `Proxy`), gọi trong `Drop` của `WebMap`. Thiếu nó thì `setLots` lúc bản đồ đã gỡ báo lỗi dù đã cất dữ liệu. Có nó thì gói
  gửi lúc đã gỡ được dùng ở lần mở sau. Test trong `tests/web_map.rs`: `data_sent_while_the_map_is_away_waits_for_the_next_run`.
- `index.html`: nút "Gỡ bản đồ", "Mở lại" (tạo `<canvas>` mới cùng id, gửi lại dữ liệu) và "Thử 20 lần" (mục 2.5). Hàm đợi:

```js
const stopped = (canvas) => new Promise((done) => {
  const check = () => canvas.dataset.maconState === "stopped" && (watch.disconnect(), done());
  const watch = new MutationObserver(check);
  watch.observe(canvas, { attributes: true, attributeFilter: ["data-macon-state"] });
  check();
});
```

### 2.5 Kiểm

**Tự động, không cần trình duyệt:** test của bước 1–5 và 7; cổng thường của repo; `cargo check` và `clippy` cho `wasm32`.

**Tự động trong trang: nút "Thử 20 lần".** Trước khi nạp module, trang bọc `EventTarget.prototype.addEventListener`/`removeEventListener`,
`ResizeObserver`, `IntersectionObserver`, `requestAnimationFrame`/`cancelAnimationFrame`, `GPUAdapter.prototype.requestDevice` và
`GPUDevice.prototype.destroy` để đếm. Mỗi vòng: `startMap`, đợi `ready`, gửi 60 lô, đợi 2 khung, `stopMap`, đợi `stopped`, gỡ canvas. Kết quả ghi vào
`<pre id="cycle">` dạng JSON để máy đọc được. Đạt khi:

| Số | Phải là |
|---|---|
| Device tạo / huỷ | 20 / 20 |
| Hàm nghe còn lại trên `window`, `document`, canvas và `MediaQueryList` sau mỗi vòng (trừ của chính trang) | 0. Không đếm hàm nghe trên `GPUDevice`: nó đi theo device |
| Observer chưa `disconnect`, `requestAnimationFrame` chưa chạy hay huỷ | 0 |
| Bộ nhớ wasm (`(await init()).memory.buffer.byteLength`) | Vòng 20 bằng vòng 5 |
| Lỗi console | 0 |

Edge `--headless=new` chạy được với GPU thật (yêu cầu, E10), nên đọc `#cycle` qua remote debugging được mà không cần người. Đưa vào CI cần đổi
workflow (A-4), ngoài kế hoạch này.

**Kiểm tay** (Chrome và Edge, ghi phiên bản, máy, GPU; thêm vào README của `web_map`):

1. "Gỡ bản đồ" lúc đang kéo: trạng thái `stopped`, trang cuộn bình thường, console sạch.
2. "Mở lại": bản đồ hiện, bấm trúng lô, cuộn phóng đúng con trỏ.
3. "Thử 20 lần" rồi xem Task Manager của trình duyệt, dòng "GPU Process": sau vòng 20 không cao hơn sau vòng 5 quá mức dao động giữa hai vòng liền nhau.
4. Bấm "Gỡ" ngay khi trạng thái còn `starting`: đi tới `stopped`, không qua `ready`.
5. Trong Console gõ `document.getElementById("macon").remove()`: sau 5–10 s, biến giữ canvas đó có `dataset.maconState === "stopped"`.
6. Đặt `display: none` cho khung 30 s rồi hiện lại: bản đồ vẫn chạy.
7. Chuyển canvas sang khung khác bằng `appendChild`: bản đồ vẫn chạy.
8. Gọi `startMap` ngay sau `stopMap`, không đợi: ném `Error`; đợi `stopped` rồi gọi lại thì chạy.
9. Mở lại trên **chính canvas cũ**, không tạo canvas mới: vẽ được.

### 2.6 Rủi ro

| # | Rủi ro | Cách xử |
|---|---|---|
| R-1 | Sau khi `App` panic, vòng lặp winit kẹt (`RefCell` còn bị mượn): không dừng hay dựng lại được | Ghi vào rustdoc: phải tải lại trang. Trạng thái giữ `failed` |
| R-2 | `wgpu` để vài closure cho JS dọn (`forget` ở `webgpu.rs:2827`, `:2846`); trình duyệt không có weak reference thì rò một ít mỗi lần mở | Đo ở vòng 20 so với vòng 5. Chrome và Edge có weak reference |
| R-3 | Dừng đúng lúc đang thay bộ vẽ mất GPU: device mới tới muộn không được `destroy()` | Đã xử (soát 2026-12-25): cũng đợi câu trả lời như lần mở đầu |
| R-4 | Khung cuối còn trên canvas sau `destroy()`, hoặc canvas trắng: chưa rõ trình duyệt làm gì | Kiểm tay 1; trang gỡ hay ẩn canvas nên không hứa gì |
| R-5 | Canvas cũ dùng lại: `getContext("webgpu")` trả context cũ, còn cấu hình của device đã huỷ | wgpu cấu hình lại bằng device mới; kiểm tay 9 |
| R-6 | React StrictMode gỡ rồi mở lại ngay lúc dựng | README nêu rõ: `await stopped(canvas)` trước khi mở |
| R-7 | Hẹn 5 s bị trình duyệt làm chậm ở tab nền | Vô hại: dừng muộn hơn |
| R-8 | `style`, `alt`, `tabindex`, `touch-action` engine đã đặt vẫn còn trên canvas | Không khôi phục; ghi vào rustdoc |

## 3. E4: chữ Việt trên web

### 3.1 API cộng thêm: không

`Context::load_font` và `Context::set_generic` đã đủ, và bản thử của `city` đã chạy được bằng hai hàm này. Trên web `TextSystem` là
`deterministic()`: font nạp đầu tiên tự thành sans, serif và mono (`text/font.rs:251`). Tải tệp là việc của trang. Không thêm hàm tải font vào
engine: sẽ kéo thêm `fetch`, huỷ, thử lại, bộ nhớ đệm mà trình duyệt đã làm sẵn.

### 3.2 Font

Đo bằng fontTools 4.65 trên `tests/fonts/BeVietnamPro-Regular.ttf` (OFL 1.1):

| Bản | Glyph | Thô | gzip -9 | brotli |
|---|---|---|---|---|
| Nguyên tệp | 527 | 132.948 byte | 51.576 | 44.925 |
| Cắt còn Latin cơ bản + tiếng Việt + vài dấu câu | 333 | 85.776 byte | 32.855 | 29.308 |

- Đủ cả 146 ký tự: 12 nguyên âm × 6 thanh × hoa/thường, cộng `đ`, `Đ`. Có `·` (U+00B7) và tám dấu tổ hợp cho chuỗi dạng NFD.
- **Dùng nguyên tệp.** Cắt chỉ bớt khoảng 19 KB khi nén, so với wasm 1,28 MB nén gzip của bản thử, mà thêm một bước dựng và một tệp phái sinh.
- **Phải là TTF/OTF.** Bộ đọc font của engine nhận dữ liệu SFNT, không nhận WOFF/WOFF2. Máy chủ nên bật nén cho `.ttf`; `python -m http.server`
  không nén nên khi thử sẽ thấy 133 KB.
- Chữ đậm cần thêm một tệp Bold; engine không làm đậm giả. Ví dụ chỉ dùng Regular.

### 3.3 Rõ ở mọi mức phóng

Engine dựng glyph đúng cỡ pixel vật lý (cỡ dp × scale), không kéo giãn ảnh, nên chữ nét ở mọi cỡ. Vấn đề là chi phí khi phóng **liên tục**: mỗi cỡ mới là
một bộ glyph mới, bộ nhớ glyph có 4.096 mục và một atlas 2048 × 2048, đầy thì khung đó thiếu chữ rồi dựng lại ở khung sau
(`gpu/text_render.rs:303`, `:483`). Vì vậy nhãn dùng **cỡ theo bậc**: 12, 14, 16, 20, 24, 32, 48 dp. Lấy bậc lớn nhất không vượt
`cỡ nhãn (mét) × scale`, chặn trong 12–48. Tâm nhãn đi theo bản đồ; nhãn không bao giờ bị ẩn vì thu nhỏ.

### 3.4 Các bước

**Bước 8. `examples/web_map/map.rs`: nhãn.**

- JSON có thêm mảng tuỳ chọn `labels: [{ "text": "Bến Suối", "x": 40, "y": 12, "size": 8 }]` (mét, `x`/`y` là tâm nhãn). Gói cũ không có `labels` vẫn đọc
  được. Lỗi báo như lô: `nhãn thứ 1: thiếu số "x"`.
- `pub fn label_size(meters: f64, scale: f64) -> f32` theo 3.3. `pub fn labels(&self, text: &mut TextSystem) -> Vec<TextPrimitive>`: đo bằng
  `measure` rồi đặt giữa. Vẽ sau các lô, chỉ khi đã có font.
- `pub fn check_font(bytes: &[u8]) -> Result<(), String>`: nhận bốn đầu tệp `00 01 00 00`, `OTTO`, `ttcf`, `true`; `wOFF`/`wOF2` trả "tệp WOFF không dùng
  được, cần TTF hoặc OTF"; còn lại "không phải tệp font". Bắt được cả trường hợp máy chủ trả trang HTML.
- `Mail` thêm `font: Option<Vec<u8>>`; `Inbox::send_font(bytes) -> Result<(), String>`.

**Bước 9. `main.rs` và trang.**

- Hàm cho trang `setFont(bytes: Vec<u8>)` (JS đưa `Uint8Array`). `App` lấy font ở `Resized` hoặc `Woken`, gọi `ctx.load_font` rồi `ctx.set_generic(SansSerif, id)`,
  rồi `request_redraw`. Gọi `set_generic` cả trên web để bản cửa sổ chạy cùng mã. `load_font` lỗi thì ghi console, bản đồ chạy tiếp không có nhãn.
- Trang tải font **song song** với wasm và không chặn bản đồ:

```js
const loadFont = async (signal) => {
  const reply = await fetch("./BeVietnamPro-Regular.ttf", { signal });
  if (!reply.ok) throw new Error(`font: HTTP ${reply.status}`);
  return new Uint8Array(await reply.arrayBuffer());
};
```

- Mỗi lần mở là một `TextSystem` mới: trang giữ `Uint8Array` và gọi lại `setFont` sau `startMap`. Trang gửi chữ qua `.normalize("NFC")`.
- Nhãn mẫu: "Bến Suối · Trạm y tế", "Bờ sông", "Trung tâm", "Khu công nghiệp".
- README: thêm lệnh `cp` cho font **và** `OFL.txt` (giấy phép OFL phải đi cùng tệp font), bảng cỡ tải, cách nạp font. Bản cửa sổ dùng
  `include_bytes!` của font test. `docs/SDK.md`: một đoạn "Font trên web".

### 3.5 Kiểm

**Tự động** (`tests/web_map.rs`, CPU, không cần thêm dòng `GPU_TESTS`):

- `vietnamese_labels_have_every_glyph`: với cả 146 ký tự và chuỗi "Bến Suối · Trạm y tế", ở bảy bậc cỡ, `layout_text(..)?.glyph_report().missing == 0`; làm
  lại với chuỗi NFD.
- `the_label_size_moves_in_steps`: quét 200 mức `scale` trong khoảng cho phép, mọi kết quả thuộc bảy bậc và không giảm khi `scale` tăng; NaN và
  `size` âm bị từ chối lúc đọc JSON.
- `a_label_stays_centred_on_its_place_at_every_zoom`: tâm lệch ≤ 0,5 dp.
- `only_ttf_and_otf_bytes_are_taken_as_a_font`: TTF thật được nhận; `wOF2`, HTML, rỗng bị từ chối.
- `a_map_without_a_font_draws_no_label`.

**Kiểm tay** (Chrome, Edge):

1. Mở trang: lô hiện trước, nhãn hiện khi font về; tab Network ghi cỡ tệp font.
2. Phóng từ nhỏ nhất tới lớn nhất ở DPI 100, 150, 200 %: "Bến Suối · Trạm y tế" đủ dấu (nhìn kỹ `ế`, `ố`, `ạ`), nét, không nháy hay mất chữ.
3. Đổi tên tệp font trên máy chủ: có một lỗi ở console, bản đồ vẫn chạy.
4. Network "Slow 3G": bản đồ kéo được trong lúc chờ font.
5. Gỡ khi font đang tải, rồi mở lại: nhãn hiện đúng.

### 3.6 Rủi ro

- Bậc cỡ làm chữ nhảy cỡ khi phóng. Đổi lại glyph được dùng lại. Muốn mượt thì thêm bậc, không bỏ bậc.
- Chữ trên nền nhiều màu có thể khó đọc: engine chưa có viền chữ. Ví dụ dùng màu đậm; viền chữ là việc khác.
- Nhãn chồng nhau khi thu nhỏ: ví dụ không xử lý.
- Nhánh `feat/map-layer` (E2/E3) có camera nhưng ADR 0023 để chữ theo camera ngoài phạm vi; ứng dụng đặt chữ bằng `to_screen`. Cách làm ở đây hợp với hướng
  đó. Nếu nhánh kia vào trước thì chuyển nhãn sang `to_screen`.

## 4. Việc cần quyết

| # | Câu hỏi | Đề nghị |
|---|---|---|
| Q-1 | Tên và dạng API dừng | `stop_on_canvas(canvas_id) -> bool`, Experimental; để `AppHandle` (A-2) sau |
| Q-2 | Thêm giá trị `stopped` cho `data-macon-state` (A-1b) | Có: trang cần nó để biết lúc nào mở lại được |
| Q-3 | `App` có được từ chối dừng không | Không. `CloseRequested` là sự kiện cuối; trang đã gỡ rồi thì hỏi lại vô nghĩa |
| Q-4 | Canvas biến mất thì tự dừng sau 5–10 s | Có. Trang cất canvas ngoài trang rồi gắn lại (Vue `keep-alive`) sẽ phải mở lại; nếu cần giữ, thêm tuỳ chọn sau |
| Q-5 | Dừng khi đang xin GPU: đợi (tới 30 s) hay bỏ ngang | Đợi, để device luôn được `destroy()` |
| Q-6 | Ví dụ dùng font test của repo, trang chép lúc dựng | Có, kèm `OFL.txt`; không thêm bản sao vào repo |
| Q-7 | Sửa ADR 0018 QĐ-12 theo phát hiện 1.1 (gỡ từng cửa sổ trên một vòng lặp bị rò) | Có, khi làm A-2; bây giờ chỉ ghi ở `WP-WEB.md` |

Đã quyết sau soát độc lập 2026-12-25 (việc kỹ thuật chủ dự án đã giao): Q-1 tới Q-6 theo đề nghị, trong đó `stop_on_canvas` trả `false` sau
panic và `stopped` chỉ được ghi khi `App` đã bị thả; Q-7 sửa ADR ngay trong PR này.

## 5. Còn nợ

- Đã trả 2026-12-26: mọi cổng `wasm32` (`cargo check`, `clippy`, `cargo doc`, dựng `web_map`, `wasm-bindgen`) qua; số liệu ở `WP-WEB.md`,
  lượt `e6d-wasm-lint` và `e6d-wasm-build`.
- Mọi kiểm trên trình duyệt ở 2.5 và 3.5.
- Số đo: thời gian từ `stopMap` tới `stopped`, từ `startMap` tới `ready` lần hai, byte GPU sau 20 vòng, chi phí khung khi nhãn đổi bậc.

## 6. Mã khác kế hoạch ở đâu

| Chỗ | Kế hoạch | Mã, và lý do |
|---|---|---|
| Đang phục hồi GPU | Coi là `running`, dừng ngay | `StopStep::WaitForGpu` khi `opening` còn chờ, dù là bộ vẽ đầu hay bộ vẽ thay; có câu trả lời thì `CloseRequested` rồi đóng bộ vẽ. Đang nghỉ giữa hai lần thử thì dừng ngay (`teardown::serve_turn` hỏi trước và sau `serve_gpu`) |
| Đang mở mà xin dừng | Dừng trước `start` | Quyết trước cả `web::opened` (`teardown::opened`): trang không thấy `ready`; GPU lỗi hay hết 30 s cũng ra `stopped` |
| Ghi `stopped` | Trong `exiting` | Trường cuối của `Runner` (`web::Ended`), sau `App::drop` và sau khi huỷ device. `exiting` chỉ đóng `Proxy`; phần còn lại theo thứ tự trường như native (ứng dụng, GPU, cửa sổ) |
| `end_state` | Nhận `failed: bool` | Nhận trạng thái canvas đang mang, nên lỗi do panic cũng được giữ |
| `CloseRequested` là sự kiện cuối | `exit()` sau khi phát | `LoopState::leave`: `deliver_to_app` coi như ứng dụng gọi `exit` trong đó, nên phản hồi clipboard và hàng đợi còn lại của winit cũng không tới |
| Device dựng bộ vẽ hỏng | Không nêu | `keep_or_destroy` (`gpu/surface.rs`) và `connected` (`gpu_slot.rs`) huỷ device trên web |
| `DetachWatch` | Ở `teardown.rs` | Ở `page.rs`, vì chỉ web dùng |
| Id của móc panic | `Mutex<String>` | `thread_local`: móc chạy trên chính luồng đó |
| `Inbox::disconnect()` | Gọi trong `Drop` của `WebMap` | `Inbox::connect` trả `Connection`, thả nó là ngắt. `startMap` hỏng cũng thả một `WebMap`, và bản đó không được cắt thư của bản đồ đang chạy |
| Đếm hàm nghe của `MediaQueryList` | `addEventListener` | Thêm `addListener`/`removeListener`: `winit` dùng hai hàm này |

Chưa làm: device tới sau hạn 30 s không ai `destroy()` (future đã bị bỏ), và `App` tự gọi `exit()` đúng lúc đang xin lại GPU cũng vậy. Cả hai
đợi trình duyệt dọn rác.

### 6.1 Bộ nhớ quy trình GPU trả trễ (issue #459, đọc mã 2026-12-26)

Game đo trên `cbff781d`: 20 vòng không nghỉ thì bộ nhớ riêng của quy trình GPU tăng 22 tới 59 MB từ vòng 5 tới vòng 20, một phút sau thì thấp
hơn mức đầu. 20 thiết bị tạo, 20 huỷ. Những gì còn lại sau `device.destroy()`, theo mã `wgpu-31.0.1/src/backend/webgpu.rs`:

| Còn lại | Chỗ | Nhận xét |
|---|---|---|
| Canvas context vẫn `configure` với device đã huỷ | `Drop` của `WebSurface` (`:4731`) rỗng; `unconfigure` chỉ được gọi cho canvas thử `rgba16float` (`:4459`) | Context giữ `GPUDevice` tới khi trình duyệt dọn canvas. Ứng viên rõ nhất, chưa đo |
| Hàm nghe `lost` và `uncapturederror` | `closure.forget()` (`:2843`, `:2874`) | Đợi trình duyệt dọn rác. Của engine chỉ giữ `Arc<GpuHealth>` (`gpu/surface.rs`, `attach_health`), không giữ device |

Không sửa: bộ nhớ có về, và chưa có số đo nào chỉ ra phần trễ là do hai chỗ trên. Muốn biết thì đo bước 18 hai lần, một lần thêm
`canvas.getContext("webgpu").unconfigure()` vào `closeMap` của `index.html` trước `old.remove()`; chỉ khi số khác rõ mới đưa vào engine.
