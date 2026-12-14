# ADR 0018 — Web platform: Macon Engine và Macon UI chạy trên trình duyệt (WASM + WebGPU)

- **Trạng thái:** Đề xuất — **chủ dự án đã đồng ý 7 quyết định hướng đi (2026-12-14)**; các quyết định chi tiết QĐ-2, QĐ-3, QĐ-5, QĐ-6, QĐ-8 và hai mục ở 5.2–5.3 (job CI, phụ thuộc mới) **chưa được duyệt riêng**. **Chưa có mã nào đổi.** Không WP nào mở cho tới khi chủ dự án chốt mục 5.
- **Đã đồng ý (2026-12-14, chủ dự án):** (1) WASM + WebGPU; (2) dùng chung Macon Engine và Macon UI; (3) không tách repo `macon-web`; (4) web chạy một luồng ban đầu; (5) chưa hỗ trợ WebGL ở giai đoạn đầu; (6) Gallery chạy component native qua WASM; (7) Web không chặn Production desktop tháng 12.
- **Ngày:** 2026-12-14
- **Phạm vi:**
  - Quyết định kiến trúc để `macon-engine` và `macon-ui` biên dịch sang `wasm32-unknown-unknown` và chạy trên WebGPU, dùng cho Gallery trực tiếp, playground, trình soạn chủ đề (xem `plans/WEBSITE-PLAN.md`) và sau này là ứng dụng web.
  - Quy tắc "sẵn sàng cho web" áp cho mã mới ngay từ bây giờ để không tạo thêm nợ.
  - **Ngoài phạm vi:** website tài liệu (HTML, giữ SEO và truy cập), cầu nối accessibility DOM, hỗ trợ WebGL làm đường lùi, thread thật trên web.
- **Nguồn đo:** hai lần `cargo check -p macon-engine --target wasm32-unknown-unknown` trên home1 (2026-12-14, rev `d27c7bf`), và đọc mã (ghi `tệp:dòng`). Mọi chỗ ghi "đọc mã" là **chưa chạy**.
- **Ràng buộc từ chủ dự án:** Web **không** là điều kiện của bản Production desktop tháng 12; không tách repo `macon-web`; không viết lại Macon UI bằng JS; không egui/Tauri/WebView/JS runtime trong sản phẩm (mã Rust biên dịch sang WASM là mã của Macon, không phải runtime JS).

---

## 1. Bối cảnh — hiện trạng đo được

### 1.1 Kết quả biên dịch thử (đo)

| Lần | Thay đổi | Kết quả |
|---|---|---|
| 1 | Không sửa gì | **Thất bại ở `arboard`** (8 lỗi E0433/E0425: crate clipboard không có nền tảng wasm). Cargo dừng ở phụ thuộc, nên chưa thấy lỗi của `macon-engine` |
| 2 | **Chỉ trong nhánh thử, không commit:** `arboard` chuyển sang `cfg(not(target_arch = "wasm32"))` và một stub clipboard trả `Unavailable` | **Còn 1 lỗi** của `macon-engine`: `platform/mod.rs:418` `E0631`: `ControlFlow::WaitUntil` của `winit` (nền web) nhận `web_time::Instant`, mã engine dùng `std::time::Instant` |

Ý nghĩa: số lỗi **biên dịch** rất ít (1, sau 1 phụ thuộc), nhưng đó là giai đoạn kiểm kiểu; các giai đoạn sau (mượn, liên kết) có thể thêm lỗi: **chưa kiểm**. Lỗi duy nhất đã lộ ra cùng một nguyên nhân gốc với rủi ro chạy: `std::time::Instant::now()` **panic** trên `wasm32-unknown-unknown`.

### 1.2 Điểm chặn lúc CHẠY (đọc mã, chưa chạy)

| Điểm | Vị trí | Hệ quả trên web |
|---|---|---|
| Chặn chờ GPU | `pollster::block_on` ở `gpu/context.rs:272,285`, `gpu/surface.rs:57,65,473` | Không chặn được luồng chính; xin adapter/device phải bất đồng bộ |
| Đồng hồ | `Instant::now()` ở `platform/mod.rs:278,354,735…`, `gpu/context.rs:136`, `gpu/surface.rs:241,244` | Panic trên wasm32-unknown-unknown |
| Luồng | `std::thread::spawn` ở `gpu/lock.rs:154`; `std::thread::scope` ở `runtime/scheduler.rs:534`; `std::process::abort` ở `gpu/lock.rs:200` | Luồng thật cần `SharedArrayBuffer` (COOP/COEP); mặc định chạy một luồng |
| Clipboard | `platform/clipboard.rs` (`arboard`) | Thay bằng `navigator.clipboard` (bất đồng bộ, cần cử chỉ người dùng); đã nằm sau trait `ClipboardBackend` nên thay được |
| Font hệ thống và đĩa | `text/font.rs:134` (`std::fs::metadata`), font hệ thống | Không có font hệ thống: tải font qua mạng hoặc nhúng |
| Biến môi trường | `MACON_REQUIRE_GPU` ở `gpu/context.rs:278` | Không có trên web |
| Cửa sổ | `winit` khai `default-features = false, features = ["rwh_06","x11","wayland"]` (`crates/macon-engine/Cargo.toml:23`) | Backend web của `winit` 0.30 có sẵn; cần bộ tính năng theo nền tảng |

### 1.3 Phần tái dùng (đọc mã, chưa chạy trên web)
Bộ vẽ `wgpu` 31, layout, widget của macon-ui và `cosmic-text` (shaping bằng font nạp từ byte) không phụ thuộc hệ điều hành; shader WGSL dùng chung nếu tương thích WebGPU (**chưa kiểm**).

---

## 2. Quyết định đề xuất

| QĐ | Nội dung | Lý do |
|---|---|---|
| QĐ-1 | Web là **một backend nền tảng** trong `macon-engine` (cùng crate, `cfg(target_arch = "wasm32")`); `macon-ui` giữ API. Không repo `macon-web` | Theo ý chủ dự án; tránh phân nhánh mã |
| QĐ-2 | **Một mô-đun thời gian duy nhất** (`time.rs`): `Instant` là `std::time::Instant` trên native và `web_time::Instant` trên wasm; **mọi** nơi trong engine và ui dùng kiểu này, `check_boundaries` cấm `std::time::Instant` ngoài mô-đun đó | Sửa tận gốc lỗi 1.1 và panic 1.2 bằng một điểm |
| QĐ-3 | **Khởi tạo GPU bất đồng bộ qua một hàm duy nhất**: native bọc `pollster::block_on` ở **một** chỗ; web dùng `async` thật (`wasm_bindgen_futures`) và sự kiện `GpuReady` phát vào vòng lặp | Hết `block_on` rải rác |
| QĐ-4 | Web chạy **một luồng**: `scheduler`/`gpu/lock` đặt sau `cfg`, bản web hợp tác (cooperative); `macon-ui` không dùng `std::thread` | Luồng thật là tuỳ chọn sau (COOP/COEP) |
| QĐ-5 | `arboard` chỉ phụ thuộc `cfg(not(wasm32))`; thêm backend `navigator.clipboard` cho trait `ClipboardBackend` sẵn có; đọc clipboard trả kết quả bất đồng bộ qua `PlatformEvent::ClipboardText` (đã bất đồng bộ về hợp đồng) | Đúng với hợp đồng ADR 0016 QĐ-9 |
| QĐ-6 | Font web: **không có font hệ thống**; `FontConfig` nạp từ byte (nhúng hoặc tải); tải bất đồng bộ báo bằng sự kiện; `text_generation` (E-TEXTGEN) tăng khi font về | Đúng với E-TEXTGEN |
| QĐ-7 | **Chỉ WebGPU** trong phiên bản đầu (không WebGL); bảng hỗ trợ trình duyệt do WP đo, không hứa trước | Giảm phạm vi; WebGPU phủ chưa đều (Safari, Firefox): **chưa kiểm** |
| QĐ-8 | IME và accessibility trên canvas: phiên bản đầu dùng bộ sự kiện IME của `winit` web; cầu nối DOM cho accessibility là ADR riêng sau | Rủi ro lớn nhất, tách khỏi đường găng |

## 3. Quy tắc "sẵn sàng cho web" cho mã MỚI (hiệu lực ngay khi duyệt)
1. Không thêm `Instant::now`, `SystemTime`, `std::thread`, `pollster`, `std::fs`, `std::env`, `std::process` ngoài mô-đun nền tảng/seam tương ứng.
2. Mọi I/O (đĩa, mạng, clipboard, font) đi qua trait hoặc sự kiện bất đồng bộ, không trả giá trị đồng bộ nếu trên web phải chờ.
3. macon-ui không phụ thuộc `std::time::Instant` trực tiếp: nhận thời gian từ host.
4. Kiểm bằng `cargo check --target wasm32-unknown-unknown` (CI: **thay đổi workflow cần chủ dự án duyệt riêng**, xem mục 5).

## 4. Gói việc đề xuất (ước lượng thô, ngày-agent)
| WP | Nội dung | Phụ thuộc | Ước lượng |
|---|---|---|---|
| E-W0 | Seam thời gian (QĐ-2), `arboard` theo `cfg` + stub, biên dịch sạch `cargo check -p macon-engine --target wasm32-unknown-unknown`; không đổi hành vi native (ảnh/golden y hệt) | duyệt ADR | 1,5 |
| E-W1 | Khởi tạo GPU bất đồng bộ (QĐ-3) và vòng lặp web của `winit`; demo tam giác trong trang HTML tối thiểu (chạy tay) | E-W0 | 3 |
| E-W2 | Luồng/scheduler theo `cfg` (QĐ-4), font web (QĐ-6), clipboard web (QĐ-5) | E-W1 | 3 |
| U-W1 | `macon-ui` biên dịch wasm32; ví dụ Gallery một màn chạy trên web | E-W2 | 2 |
| E-W3/U-W2 | IME, bảng hỗ trợ trình duyệt đo thật, hiệu năng (khung/giây, bộ nhớ), kích thước gói wasm | U-W1 | 3 |
Hoàn thành chung: ảnh render web **khớp** ảnh native trong ngưỡng đã chốt (so pixel, chủ đề sáng/tối), không panic trong 10 phút chạy; ghi số khung/giây và kích thước gói.

## 5. Điều cần chủ dự án duyệt
1. Duyệt ADR này (mở E-W0..).
2. Cho phép thêm **job CI** `cargo check --target wasm32-unknown-unknown` (chỉ engine trước, rồi ui): đổi workflow nên cần duyệt riêng.
3. Thêm phụ thuộc `web-time` (MIT/Apache-2.0) và, ở E-W1, `wasm-bindgen`/`wasm-bindgen-futures`/`web-sys` (cùng giấy phép): qua `cargo deny`.
4. Xếp ưu tiên: **sau** chuỗi E-D*/U-R* hiện tại và **không** chặn Production desktop.

## 6. Rủi ro / chưa kiểm
- Giai đoạn biên dịch sau kiểm kiểu chưa chạy: số lỗi thật có thể nhiều hơn 1.
- WebGPU chưa có ở mọi trình duyệt; hiệu năng và kích thước gói wasm chưa đo.
- IME (Telex/Unikey/Nhật), accessibility, bố cục chữ với font web chưa kiểm.
- `winit` web có thể đổi API giữa các phiên bản; ghim phiên bản.
