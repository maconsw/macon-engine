# Trạng thái nghiệm thu Core (ADR 0008 mục 4)

Cập nhật theo nhánh `ws/a-s7-gaps`. "Đã kiểm" = có test tự động hoặc số đo đã chạy trên **một máy Windows 11** (RTX 5060 + WARP). "Chưa kiểm tay" = chưa ai thao tác trực tiếp; **không** coi là đạt.

| # | Tiêu chí | Đã kiểm (bằng chứng) | Chưa kiểm / còn thiếu |
|---|---|---|---|
| 1 | Mở cửa sổ + khởi tạo GPU | Các example (`window`, `rects`, `input`, `frames`, `viewport`) chạy 4–6 s trên Windows, tạo adapter/surface, không panic | Kiểm tay 2026-12-24 (mục dưới): kéo, đổi cỡ, thu nhỏ/khôi phục, đóng, rút màn hình phụ đạt; chưa phải commit phát hành đóng băng |
| 2 | Hình học, texture, text | Golden `shapes_*` (hình đặc, bo góc, viền) ở 100/125/150%; golden `viewport_1x`; chữ: test không `.notdef` + chỉ tô trong hộp đo; texture: atlas glyph và texture viewport | **Không có golden cho chữ** (phụ thuộc font hệ thống, cần font nhúng); **chưa có primitive ảnh/texture do người dùng cấp**; chưa xem ảnh chữ trong cửa sổ thật (chỉ ảnh offscreen) |
| 3 | Resize + DPI 100/125/150/200% | Offscreen render ở 1.0, 1.25, 1.5, 2.0 có test pixel (kích thước ceil, vị trí cạnh, viền) | Cửa sổ thật ở 100/125/150/200 % đạt khi kiểm tay 2026-12-24 (người kiểm đánh giá bằng mắt, log không ghi hệ số của từng mức); chưa phải commit phát hành đóng băng |
| 4 | Vòng đời GPU resource/surface | Logic `needs_configure`/`frame_status`/`is_drawable` có test; tạo/huỷ renderer lặp; tràn atlas không panic | Thu nhỏ, khoá máy, ngủ rồi thức (theo lời người kiểm, không có log), rút màn hình phụ đạt khi kiểm tay (mục dưới). **Chưa gây được mất surface hay device thật**; đổi GPU, RDP chưa kiểm |
| 5 | Event-driven vs continuous | Bộ đếm khung bằng test: idle 1000 sự kiện → 0 khung; OnDemand đúng N khung; Continuous đúng N rồi dừng. Đo thật: OnDemand 1 khung lúc khởi động rồi 0; Continuous 32–33 fps | ~32 fps thay vì tần số quét: nguyên nhân chưa xác định; chưa đo khi cửa sổ bị che/minimize thật |
| 6 | Offscreen + screenshot | `OffscreenRenderer` + `Image::write_png` + example `screenshot`, test pixel tự động | Chưa có chụp **cửa sổ đang chạy** (chỉ render offscreen cùng cảnh) |
| 7 | Nhúng custom viewport | `Primitive::Viewport` (nội dung là `DisplayList`), example `viewport` chạy liên tục, test pixel + golden | Chưa kiểm tay trong cửa sổ; chưa chuyển input vào viewport (việc của lớp UI); chưa có custom render pass/wgpu thô (`raw`, cần ADR) |
| 8 | Core độc lập Widget Engine | `macon-engine` hiện không có module `widget`/`state`/`events`/`layout` (ADR 0009 chuyển sang macon-ui) | Test tích hợp "không import widget…" thuộc script ranh giới của WS-B (PR #2): tôi chưa tự xác minh nội dung nó kiểm |
| 9 | Benchmark | `docs/research/benchmark.md` (một máy, không phải máy tham chiếu) | GPU time riêng (render pass) đã đo qua timestamp query, xem `hardening-core.md`; VRAM, độ trễ nhập→hiển thị, cảnh lớn: chưa đo; chưa có máy tham chiếu |
| 10 | CI Windows + Ubuntu | CI: `check` (ubuntu, windows), `cargo-deny`, `boundaries`, và job `gpu-linux` (lavapipe, `MACON_REQUIRE_GPU=1`): test GPU/font bị bỏ qua thì job FAIL; guard fail nếu 0 test qua hoặc không chọn được llvmpipe. Trên Ubuntu: 23 test offscreen qua, 0 SKIPPED; golden đo trên lavapipe lệch tối đa 1/255 (`offscreen-golden.md`). Chạy song song 20/20 lần sạch | Chỉ một image runner (ubuntu-latest, LLVM 22.1.2); chưa thử macOS; golden vẫn sinh từ WARP Windows |

## Kiểm tay 2026-12-24

Windows 11, RTX 5060, engine `4d8ff350`, sdk `deed8ed`, bản build release. **Chưa phải commit phát hành đóng băng.** Kết quả là câu trả lời của người kiểm (đạt, không đạt, bỏ qua), kèm log console của chương trình. Không mục nào không đạt.

| Mục | Chương trình | Kết quả | Ghi chú |
|---|---|---|---|
| Khung cửa sổ tự vẽ: không chớp trắng lúc mở; kéo, nhấp đúp, menu chuột phải; đổi cỡ bằng mép và góc; ba nút; Alt+Space > Close | `custom_frame` | ĐẠT | |
| Tỷ lệ màn hình 100, 125, 150, 200 % (từng mức); khoá máy rồi mở lại | `msaa_window x4` | ĐẠT | Mức tỷ lệ theo người kiểm trả lời, log không ghi hệ số |
| Tiêu đề tiếng Việt, nền tự đổi màu | `runtime_window` | ĐẠT | |
| Bốn hình con trỏ; phím và cuộn; Esc | `input` | ĐẠT (theo lời người kiểm) | Log không có sự kiện phím hay cuộn và cửa sổ đóng bằng `CloseRequested`, không phải Esc: phần phím, cuộn, Esc cần làm lại để có bằng chứng |
| Telex của Windows (gạch chân tại ô, đang soạn mà đổi ô); copy, cắt, dán; dán từ Notepad; hỏi trước khi đóng | `form` (macon-ui) | ĐẠT | |
| Phím L in `Ready`; thu nhỏ không làm mất `Ready` | `texture_window` | ĐẠT | Log chỉ có một lần bấm L, nên bước "bấm L rồi thu nhỏ ngay" không có bằng chứng trong log |
| Thu nhỏ trong lúc soak thì in `FAIL` và thoát | `soak_window` | BỎ QUA | Log kết thúc bằng `FAIL: dừng trước khi đủ thời lượng` (thoát trước 60 s), không phải dòng báo thu nhỏ; không dùng làm bằng chứng |
| Win+Ctrl+Shift+B (khởi động lại trình điều khiển đồ hoạ) | `image_window` | ĐẠT (ứng dụng vẫn vẽ) | Log không có `GpuRestored`: **chưa gây được mất device**, nên đây không phải bằng chứng phục hồi |
| Rút màn hình phụ | `image_window` | ĐẠT | |
| Ngủ máy rồi thức | `image_window` | ĐẠT (theo lời người kiểm) | Phiếu của lượt này ghi bỏ qua; chủ dự án xác nhận cùng ngày rằng đã thử và cửa sổ vẫn vẽ. Không có log |

Còn nợ: mất surface hoặc device thật, gồm nạp lại texture sau `GpuRestored` (issue #311); chạy lại danh sách này và soak 8 giờ trên commit phát hành đóng băng (issue #116). Soak thu nhỏ bị bỏ qua ở lượt kiểm tay này, đã có ở lượt chạy tự động dưới đây.

## Chạy tự động 2026-12-24

Cùng máy (Windows 11, RTX 5060, màn chính 1920x1080), engine `4d8ff350`, bản build release. **Chưa phải commit phát hành đóng băng.** Một script đổi cỡ, phóng to, thu nhỏ rồi mở lại, chụp cửa sổ và đóng từng chương trình. Chạy hai lượt: backend mặc định (Vulkan trên máy này) và `WGPU_BACKEND=dx12`. Người chạy kiểm riêng rằng lượt DX12 không nạp `vulkan-1.dll`; báo cáo của script không ghi mục này.

21 chương trình ví dụ cửa sổ:

- engine (7): `runtime_window`, `runtime_animation`, `custom_frame`, `msaa_window x4`, `image_window`, `texture_window`, `input`;
- macon-ui (10): `table`, `split`, `dock`, `canvas_grid`, `checkbox`, `focus_demo`, `image`, `custom_header`, `hello`, `form`;
- SDK (4): `form`, `settings`, `screens`, `header`.

Mỗi chương trình qua 7 cỡ (1280x800, 800x600, 420x300, 200x120, 1900x1040, 2600x1500, 1024x700), phóng to, thu nhỏ/mở lại 5 lần, rồi đóng. Ở cả hai lượt, cả 21 chương trình thoát mã 0; Windows không báo treo ở 7 cỡ và sau 5 lần thu nhỏ/mở; log không có dòng khớp `panic`, `error`, `lỗi`, `VUID`, `validation`.

`soak_window` chạy riêng: thu nhỏ sau 8 giây thì in `FAIL` (`cửa sổ bị thu nhỏ (Resized 0x0 dp)`) và tự thoát mã 1, ở cả hai lượt. Mục "Thu nhỏ trong lúc soak thì in `FAIL` và thoát" **đã đạt**. Dòng `FAIL: dừng trước khi đủ thời lượng` ở lượt kiểm tay là do đóng sớm, không phải dòng này.

Giới hạn của lượt này:

- Script không gửi phím hay chuột. `texture_window` vì thế không tạo texture nào.
- Ảnh chụp chỉ được đếm số màu trên lưới thưa, không so với ảnh chuẩn: không chứng minh nội dung vẽ đúng.
- Không phải phép đo hiệu năng.

## Rủi ro đã biết
- Tạo nhiều GPU device đồng thời (17 luồng) từng treo/quay 100% CPU/crash ngẫu nhiên. Đã tránh bằng khoá quanh `OffscreenRenderer::new`; nguyên nhân gốc chưa xác định. Chi tiết và số đo: `docs/research/gpu-concurrency.md`.
- `ttf-parser` (qua `cosmic-text`/`fontdb`) có advisory RUSTSEC-2026-0192 (unmaintained, không có bản vá). Đã chấp nhận có điều kiện trong `deny.toml` (`ignore` kèm lý do, xem lại trước 2027-03-10; gỡ khi có bản cosmic-text dùng fontdb 0.24 trở lên). Lý do cục bộ đỏ còn CI xanh: cargo-deny 0.22.0 đổi mặc định `unmaintained` sang phạm vi `workspace`; `deny.toml` nay đặt `unmaintained = "all"` tường minh nên mọi phiên bản cho cùng kết quả.
