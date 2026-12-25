# WP-WEB: engine chạy trên trình duyệt (WebGPU)

ADR 0018 (E-W1, E-W1b, E-W2). Mục tiêu nhìn thấy được: một trang mở trong Chrome vẽ được cảnh đơn giản bằng engine qua
WebGPU. Nhánh `feat/wp-web-runtime`. Hành vi native không đổi.

Trạng thái: **bước w1 đã viết.** Bản build từ `main` đã chạy trong Chrome trên Windows (GPU NVIDIA, ghi ở issue
#320): `starting` rồi `ready`, cảnh vẽ đúng; chưa thử chạm và tương tác. Chrome ẩn (headless) dừng ở `starting`. Phần sửa sau
đó (mục 5) chưa chạy trên trình duyệt nào.

## 1. Các bước

| Bước | Nội dung | Cần trước | Xong khi |
|---|---|---|---|
| w1 (bước này) | Tạo GPU bất đồng bộ trên `<canvas>` có sẵn, vòng vẽ, ví dụ `web_canvas` và trang HTML | — | Trang chạy trong Chrome: thẻ gradient có bóng, bóng tròn chạy, nhấn thì đổi nền, console không lỗi |
| w2 | Error scope và xác nhận khung bất đồng bộ (QĐ-9), quy lỗi texture đúng thao tác, `read_pixels_async` (QĐ-13) | w1 chạy thật | Tiêm lỗi: đúng khung, đúng texture báo lỗi; ảnh đọc về khớp ảnh native trong ngưỡng |
| w3 | Nhiều canvas cùng lúc, `mount`/`unmount`, dùng chung thiết bị (A-2; QĐ-12 đã sửa 2026-12-25: hoãn tới khi winit sửa hoặc engine tự quản canvas) | w2, duyệt A-2 | 100 lần gắn/gỡ không rò listener, byte GPU về mức đầu |
| w4 | Chữ: tải font theo byte, báo bằng sự kiện (QĐ-6); clipboard bất đồng bộ (QĐ-10) | w1, duyệt A-3 | Cảnh có chữ tiếng Việt khớp ảnh native |
| w5 | Smoke test trình duyệt không đầu trên CI | w1, duyệt A-4 | Job xanh, có ảnh chụp khung đầu |

IME (QĐ-11) là E-W3, ngoài WP này.

Gỡ một canvas khỏi trang (E6 của #459) và ví dụ font (E4) có kế hoạch riêng, không đợi w3/w4: `changes/WEB-E6-E4.md`. Lưu ý cho w3: với
`winit` 0.30.13, thả một `Window` khi vòng lặp còn chạy không gỡ hàm nghe nào của canvas (mục 1.1 của tệp đó).

## 2. API và việc duyệt

| # | Mục | Trạng thái |
|---|---|---|
| A-1 | `macon_engine::platform::run_on_canvas(canvas_id: &str, config: WindowConfig, app: impl App + 'static) -> Result<(), Error>`, chỉ có trên `wasm32` | **Experimental, đã duyệt 2026-12-23** (Opus, theo uỷ quyền của chủ dự án) |
| A-1c | Hành vi thêm của A-1/A-1b (issue #320), không thêm mục API: yêu cầu GPU không được trả lời trong 30 s thì `failed`; lỗi `run_on_canvas` trả ngay cũng đặt `failed`; chạm đóng vai con trỏ | Đã duyệt (2026-12-23) |
| A-1d | Hai hành vi thêm của A-1 (issue #320), không thêm mục API: canvas được đặt `touch-action: none` trừ khi `style` của nó đã khai; `run_on_canvas` đặt một móc panic (gọi tiếp móc đã có) để panic thành `failed` | Đã duyệt 2026-12-24 (review Opus, chủ dự án giao). Ghi đè được bằng `style` inline hoặc `!important` |
| A-1b | Thuộc tính trên canvas mà trang đọc: `data-macon-state` (`starting`, `ready`, `failed`), `data-macon-error` | **Experimental, đã duyệt 2026-12-23** (Opus, theo uỷ quyền của chủ dự án) |
| A-1e | `platform::stop_on_canvas(canvas_id: &str) -> bool`, chỉ có trên `wasm32`; giá trị `stopped` của `data-macon-state`; canvas rời trang mà không báo thì tự dừng sau 5–10 s (`changes/WEB-E6-E4.md`) | **Experimental**. Sửa 2026-12-25 sau soát độc lập, việc kỹ thuật chủ dự án đã giao |
| A-2 | `mount(..) -> AppHandle`, `AppHandle::unmount()` (QĐ-12). ADR ghi tham số `HtmlCanvasElement`; dạng đó làm lộ kiểu `web-sys` ở API công khai. Đề xuất nhận id như A-1 | Chưa viết |
| A-3 | `read_pixels_async`, sự kiện nạp font, clipboard bất đồng bộ (sửa ADR 0016 QĐ-9) | Chưa viết |
| A-4 | Đổi workflow: job dựng trang và smoke test; phụ thuộc trực tiếp `web-sys`/`wasm-bindgen` nếu không muốn dùng bản mà `wgpu` re-export (mục 3.5) | Chưa làm |

A-2, A-3, A-4 vẫn chờ duyệt.

Giới hạn của phần đã duyệt:

- `run_on_canvas` không phải hợp đồng lâu dài: khi có `mount`/`unmount` (A-2) nó có thể bị bỏ hoặc thay mà không qua giai đoạn
  ngừng dùng.
- Chữ trong `data-macon-error` chỉ để người đọc. Trang phải bỏ qua giá trị `data-macon-state` lạ. Không thêm thuộc tính thứ ba
  khi chưa hỏi.

`platform::run` trên web vẫn trả `Error::EventLoop` (QĐ-12): hàm đó hứa chặn tới khi cửa sổ đóng, trình duyệt không cho.

## 3. Bước w1: cách làm

1. **Một hàm tạo bộ vẽ** (QĐ-3): `Renderer::open` là `async`. Native gọi nó qua `Renderer::new`, chỗ duy nhất có
   `pollster::block_on` trên đường tạo bộ vẽ của cửa sổ, cả lúc mở lẫn lúc thay bộ vẽ đã mất GPU. Tạo pipeline nằm trong scope lỗi chờ bằng `await`
   (`frame_scopes_async`), nên lỗi khởi tạo trên web vẫn thành `Err`.
2. **Không cần bộ chạy tác vụ.** `platform/opening.rs` giữ future; `Waker` của nó gửi `user_event` vào vòng lặp winit, vòng
   lặp hỏi lại. Không thêm `wasm-bindgen-futures`.
3. **Màu.** Canvas WebGPU không nhận định dạng sRGB (`get_capabilities` chỉ có `Bgra8Unorm`, `Rgba8Unorm`, có thể thêm
   `Rgba16Float`), còn engine xuất màu tuyến tính. Canvas được cấu hình bằng định dạng thường, khung vẽ qua view sRGB của
   nó (`canvas_draw_formats`, `canvas_config`). Thiếu bước này ảnh sẽ tối hơn native.
4. **Lỗi khung.** Trên web khung chạy không có error scope. Lỗi tới qua callback của thiết bị và được tính vào khung kế
   tiếp, một lần (`late_errors`). Hệ quả tới w2: không biết lỗi thuộc khung nào, hết bộ nhớ báo như lỗi validation, và
   texture hỏng vẫn báo `Ready`.
5. **Phụ thuộc.** Không đổi `Cargo.toml`. `web_sys` lấy từ `wgpu::web_sys`, được `wgpu` re-export; các tính năng
   `Document`, `Element`, `console`, `Window` của nó có là nhờ `winit` bật. Nếu `winit` bỏ một tính năng thì
   `platform/web.rs` không biên dịch, và job `wasm` của CI sẽ báo.
6. **Mất GPU (#310).** Cùng `serve_gpu`, cùng lịch thử và cùng sự kiện như native. Khác một điểm: `GpuHost::create` trả
   `Poll`. Trên web lần gọi đầu bắt đầu `Renderer::open` (`Runner::poll_renderer`), rồi trả `Pending`; `Waker` đánh thức vòng
   lặp, `serve_gpu` hỏi lại đúng việc đó. Lần thử đang chờ không tính là hỏng và không đặt mốc thức (`GpuSlot::waiting`): mốc
   của nó đã qua, để lại thì vòng lặp quay bận. `data-macon-state` giữ `ready` trong lúc phục hồi; ứng dụng biết qua
   `GpuRestored`, `GpuUnavailable`.
7. **Vòng đời trang (#303).** winit phát `suspended` khi trang vào bộ nhớ lùi/tới của trình duyệt, `resumed` khi trở lại.
   Lúc treo: ngừng vẽ, không hỏi lại lần thử GPU đang chờ. Bề mặt không bị thả (`SUSPEND_DROPS_SURFACE` chỉ bật trên
   Android). Trở lại: `Resized`, thay bộ vẽ nếu GPU đã mất, rồi một khung. Treo khi bộ vẽ đầu tiên còn đang tạo thì bỏ qua:
   `App` chưa nhận gì, việc tạo đi tiếp khi trang chạy lại.

8. **Con trỏ, cuộn, DPI (#459, E1), đọc mã `winit` 0.30.13.** Đủ sẵn: nhấn chuột thì canvas giữ con trỏ (`setPointerCapture`)
   nên kéo ra ngoài vẫn nhận `CursorMoved` và lần nhả; `wheel` bị `preventDefault` nên trang không cuộn; đổi cỡ và đổi tỷ lệ
   tới qua `ResizeObserver` (`devicePixelContentBox`) và `matchMedia`, thành `Resized` với cỡ pixel thật. Thiếu một điểm: `wheel`
   không mang vị trí, engine dùng chỗ của `CursorMoved` cuối cùng, sai khi trang trượt dưới con trỏ đứng yên. Đã sửa bằng một
   hàm nghe riêng (`WheelPosition`); winit xếp hàng nhiều `wheel` (vòng lặp bận, `ControlFlow::Poll`) thì mỗi lần vẫn giữ chỗ
   của nó (`WheelQueue`). Còn lại, chưa sửa: canvas có viền hay đệm thì toạ độ lệch (cách tránh ở README của `web_map`); `wheel` tính theo trang
   (`DOM_DELTA_PAGE`) bị winit bỏ; bút không được giữ con trỏ khi kéo ra ngoài.

Điểm "chưa kiểm" của ADR 0018 đã giải bằng đọc mã `wgpu` 31.0.1:

- QĐ-9 mục 1: `ErrorScopeGuard::pop` gọi `popErrorScope` ngay lúc gọi, không đợi lần poll đầu
  (`backend/webgpu.rs`, `pop_error_scope`). w2 làm được theo hợp đồng của ADR.

## 4. Dựng và mở trang

Công cụ cần có:

| Công cụ | Phiên bản | Lệnh |
|---|---|---|
| `wasm-bindgen-cli` | đúng `0.2.130` (phải trùng `wasm-bindgen` trong `Cargo.lock`) | `cargo install wasm-bindgen-cli --version 0.2.130 --locked` |
| Target Rust | theo toolchain đang dùng | `rustup target add wasm32-unknown-unknown` (home1 đã có) |
| Chrome | bản có WebGPU | Dùng Chrome sẵn có của người kiểm; mở `chrome://gpu` xem dòng WebGPU |

Các lệnh, từ gốc repo:

```sh
cargo build -p macon-engine --example web_canvas --target wasm32-unknown-unknown --release --locked
wasm-bindgen --target web --no-typescript --out-dir target/web_canvas target/wasm32-unknown-unknown/release/examples/web_canvas.wasm
cp crates/macon-engine/examples/web_canvas/index.html target/web_canvas/
python -m http.server 8080 --bind 127.0.0.1 --directory target/web_canvas
```

Rồi mở `http://localhost:8080/`. WebGPU cần `https` hoặc `localhost`; mở tệp trực tiếp (`file://`) không chạy.

home1 có target và `wasm-bindgen` 0.2.130 nhưng **không có trình duyệt nào** (đã tìm Chrome, Chromium, Firefox, `node`,
Xvfb), nên nó chỉ dựng được gói. Kiểm trên trình duyệt là kiểm tay, trên máy có Chrome và có màn hình:

1. Chép ba tệp của `target/web_canvas/` (`index.html`, `web_canvas.js`, `web_canvas_bg.wasm`) sang máy đó, phục vụ bằng lệnh
   `python -m http.server` ở trên. Dùng cửa sổ Chrome thường, không dùng chế độ ẩn (headless): nó không trả lời yêu cầu GPU.
2. Mở F12, rồi mở trang. Đúng khi: dòng trạng thái thành "Đang chạy.", cảnh vẽ ra, console không có lỗi.
3. Chuột: nhấn thì đổi nền. Đổi cỡ cửa sổ và thu phóng trang: hình vẫn nét, không méo.
4. Chạm (màn cảm ứng, hoặc thanh thiết bị của DevTools): chạm thì đổi nền; kéo ngón trên canvas thì trang không cuộn;
   `getComputedStyle(macon).touchAction` là `none`.
5. Mất GPU: mở `chrome://gpucrash` ở tab khác rồi quay lại. Console có các dòng `GPU recovery attempt` hoặc `GPU restored`,
   cảnh vẽ lại.
6. Hết hạn chờ: chạy bằng Chrome ẩn. Sau 30 s, `data-macon-state` là `failed` và `data-macon-error` nói trình duyệt không trả
   lời.
7. Panic: chưa có cách gây ra từ trang của ví dụ; cần sửa tạm `examples/web_canvas/main.rs` cho `panic!` khi nhấn, rồi kiểm
   `data-macon-state=failed` và thông báo ở console.

## 5. Chưa kiểm

- Lúc chạy trên trình duyệt: màu so với native, đổi cỡ, chuột, chạm, nhịp khung, mất GPU rồi phục hồi, rời trang rồi quay
  lại. Phần chờ của việc phục hồi chỉ có test với bộ vẽ giả trên native. (Khởi tạo và cảnh đầu đã thấy chạy, xem đầu tệp.)
- Bộ nhớ GPU của bộ vẽ cũ sau khi thay: `wgpu` trên web không huỷ device lúc thả, trình duyệt tự dọn.
- Issue #320, đã sửa trong mã nhưng chỉ kiểm biên dịch `wasm32` và test logic native: hạn chờ 30 s khi trình duyệt không
  trả lời yêu cầu GPU (cả lần đầu lẫn phục hồi), `data-macon-state=failed` cho lỗi trước khi xin GPU, nhật ký phục hồi ra
  console, chạm đóng vai con trỏ.
- Panic của `App` hay engine nay đặt `data-macon-state=failed`, và canvas được đặt `touch-action: none` (A-1d): chỉ kiểm biên
  dịch `wasm32` và test quyết định trên native (`platform/page.rs`).
- Lần thử phục hồi GPU sau một lần kéo dài vẫn giữ khoảng cách (issue #349): test trên native, chưa chạy trên web.
- Phục hồi GPU bỏ cuộc (`GpuUnavailable`) cũng giữ
  `ready`: `App` là bên được báo.
- Kích thước gói sau `wasm-bindgen`, hiệu năng.
- Trình duyệt ngoài Chrome.
- Ví dụ `web_map` và chỗ con trỏ lúc cuộn (#459): danh sách kiểm tay ở `crates/macon-engine/examples/web_map/README.md`.
- Tạo texture khi upload chờ vượt 64 MiB: đường đó chờ GPU đồng bộ, trên web `wgpu` trả lỗi thay vì chờ.

## 6. Kiểm đã chạy

Trên home1, cây của bước w1. Gate chia thành các phần chạy song song, mỗi phần là một lượt `remote-check.sh`:

| Lượt | Lệnh | Kết quả |
|---|---|---|
| `web-w1-lint` | `cargo fmt --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo doc` với `-D warnings`, `tools/check_boundaries.py` | Qua |
| `web-w1-test` | `cargo test --workspace --locked -- --skip offscreen_` | Qua: 0 test hỏng (44 test bị lọc bởi `--skip` ở crate chính) |
| `web-w1-wasm` | Với `RUSTFLAGS=-D warnings`, target `wasm32-unknown-unknown`: `cargo check`, `cargo clippy --lib --example web_canvas`, `cargo build --example web_canvas --release` | Qua; `web_canvas.wasm` 5.411.748 byte, chưa qua `wasm-bindgen` |
| `web-w1-tools` | `unittest` của `tools/`, `generate_codemap.py --check`, `check_user_docs.py` | Qua |

Sau khi merge main có #303 và #310, trên home1, mỗi lần một cổng:

| Lượt | Lệnh | Kết quả |
|---|---|---|
| `web-merge-wasm` | Với `RUSTFLAGS=-D warnings`, target `wasm32-unknown-unknown`: `cargo check`, `cargo clippy --lib --example web_canvas` | Qua |
| `web-merge-native` | `cargo fmt --check`, `clippy`, `doc`, `cargo test --workspace --locked -- --skip offscreen_`, ranh giới, CODEMAP, tài liệu, `unittest` của `tools/`, `cargo build --example web_canvas --release` cho `wasm32` | Qua: 0 test hỏng (44 test bị lọc ở crate chính); `web_canvas.wasm` 5.452.052 byte, chưa qua `wasm-bindgen` |

Ví dụ `web_map` và chỗ con trỏ lúc cuộn (#459), trên home1, 2026-12-25:

| Lượt | Lệnh | Kết quả |
|---|---|---|
| `eng-web-io-wasm` | Với `RUSTFLAGS=-D warnings`, target `wasm32-unknown-unknown`: `cargo check`, `cargo clippy --lib --example web_map --example web_canvas`, `cargo build --example web_map --release`, `wasm-bindgen` 0.2.130 | Qua; `web_map_bg.wasm` 4.411.429 byte sau `wasm-bindgen`; `web_map.js` có `setLots`, `onLotClick` |
| `eng-web-io-lint`, `-test`, `-tools` | `cargo fmt --check`, `clippy`, `doc`, `cargo test --workspace --locked -- --skip offscreen_`, ranh giới, CODEMAP, tài liệu, `unittest` của `tools/` | Qua, 0 test hỏng |

Theo soát PR #463 (#459), trên home1, 2026-12-25:

| Lượt | Lệnh | Kết quả |
|---|---|---|
| `webmap2-wasm` | Với `RUSTFLAGS=-D warnings`, đều kèm `--locked`: `cargo check -p macon-engine --target wasm32-unknown-unknown`, `cargo check -p macon-engine --tests --target wasm32-unknown-unknown`, `cargo clippy --lib --example web_map --example web_canvas`, `cargo build --example web_map --release` | Qua |

Gỡ, mở lại và font (`WEB-E6-E4.md`), sau khi gộp phần sửa của PR #463, trên home1, 2026-12-26:

| Lượt | Lệnh | Kết quả |
|---|---|---|
| `e6d-wasm-lint` | Với `RUSTFLAGS` và `RUSTDOCFLAGS` là `-D warnings`, target `wasm32-unknown-unknown`, `--locked`: `cargo check`, `cargo check --tests`, `cargo check --example web_map`, `cargo clippy --lib --example web_map --example web_canvas`, `cargo doc --no-deps` | Qua |
| `e6d-wasm-build` | `cargo build --example web_map --example web_canvas --release`, `wasm-bindgen` 0.2.130 | Qua; sau `wasm-bindgen`: `web_map_bg.wasm` 4.532.878 byte, `web_canvas_bg.wasm` 4.414.426 byte; `web_map.js` có `startMap`, `stopMap`, `setLots`, `setFont`, `onLotClick` |

Test mới của lần merge (native): `an_attempt_that_waits_for_the_gpu_does_not_spin_or_fail` (`platform/gpu_slot.rs`);
`platform_passes_the_window_msaa_to_the_renderer` nay kiểm cả `Renderer::open`.

Test mới của bước w1 (native): `platform::opening` (chưa xong thì không chặn, `Waker` đánh thức vòng lặp), định dạng canvas và view sRGB,
lỗi muộn chỉ tính một lần. Vòng khởi tạo trên trình duyệt chưa có test nào chạy.
