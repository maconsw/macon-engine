# Trạng thái nghiệm thu Core (ADR 0008 mục 4)

Cập nhật theo nhánh `ws/a-s7-gaps`. "Đã kiểm" = có test tự động hoặc số đo đã chạy trên **một máy Windows 11** (RTX 5060 + WARP). "Chưa kiểm tay" = chưa ai thao tác trực tiếp; **không** coi là đạt.

| # | Tiêu chí | Đã kiểm (bằng chứng) | Chưa kiểm / còn thiếu |
|---|---|---|---|
| 1 | Mở cửa sổ + khởi tạo GPU | Các example (`window`, `rects`, `input`, `frames`, `viewport`) chạy 4–6 s trên Windows, tạo adapter/surface, không panic | Chưa kiểm tay: đóng bằng chuột, kéo resize, minimize/khôi phục, đổi màn hình |
| 2 | Hình học, texture, text | Golden `shapes_*` (hình đặc, bo góc, viền) ở 100/125/150%; golden `viewport_1x`; chữ: test không `.notdef` + chỉ tô trong hộp đo; texture: atlas glyph và texture viewport | **Không có golden cho chữ** (phụ thuộc font hệ thống, cần font nhúng); **chưa có primitive ảnh/texture do người dùng cấp**; chưa xem ảnh chữ trong cửa sổ thật (chỉ ảnh offscreen) |
| 3 | Resize + DPI 100/125/150/200% | Offscreen render ở 1.0, 1.25, 1.5, 2.0 có test pixel (kích thước ceil, vị trí cạnh, viền) | **Chưa thử cửa sổ thật ở DPI ≠ 100%** (máy đo chỉ có 1x); sự kiện `ScaleFactorChanged` chưa kích hoạt thật |
| 4 | Vòng đời GPU resource/surface | Logic `needs_configure`/`frame_status`/`is_drawable` có test; tạo/huỷ renderer lặp; tràn atlas không panic | **Mất surface thật** (đổi GPU, sleep/resume, RDP, đổi màn hình) và minimize thật chưa kiểm |
| 5 | Event-driven vs continuous | Bộ đếm khung bằng test: idle 1000 sự kiện → 0 khung; OnDemand đúng N khung; Continuous đúng N rồi dừng. Đo thật: OnDemand 1 khung lúc khởi động rồi 0; Continuous 32–33 fps | ~32 fps thay vì tần số quét: nguyên nhân chưa xác định; chưa đo khi cửa sổ bị che/minimize thật |
| 6 | Offscreen + screenshot | `OffscreenRenderer` + `Image::write_png` + example `screenshot`, test pixel tự động | Chưa có chụp **cửa sổ đang chạy** (chỉ render offscreen cùng cảnh) |
| 7 | Nhúng custom viewport | `Primitive::Viewport` (nội dung là `DisplayList`), example `viewport` chạy liên tục, test pixel + golden | Chưa kiểm tay trong cửa sổ; chưa chuyển input vào viewport (việc của lớp UI); chưa có custom render pass/wgpu thô (`raw`, cần ADR) |
| 8 | Core độc lập Widget Engine | `macon-engine` hiện không có module `widget`/`state`/`events`/`layout` (ADR 0009 chuyển sang macon-ui) | Test tích hợp "không import widget…" thuộc script ranh giới của WS-B (PR #2): tôi chưa tự xác minh nội dung nó kiểm |
| 9 | Benchmark | `docs/research/benchmark.md` (một máy, không phải máy tham chiếu) | GPU time riêng (render pass) đã đo qua timestamp query, xem `hardening-core.md`; VRAM, độ trễ nhập→hiển thị, cảnh lớn: chưa đo; chưa có máy tham chiếu |
| 10 | CI Windows + Ubuntu | CI: `check` (ubuntu, windows), `cargo-deny`, `boundaries`, và job `gpu-linux` (lavapipe, `MACON_REQUIRE_GPU=1`): test GPU/font bị bỏ qua thì job FAIL; guard fail nếu 0 test qua hoặc không chọn được llvmpipe. Trên Ubuntu: 23 test offscreen qua, 0 SKIPPED; golden đo trên lavapipe lệch tối đa 1/255 (`offscreen-golden.md`). Chạy song song 20/20 lần sạch | Chỉ một image runner (ubuntu-latest, LLVM 22.1.2); chưa thử macOS; golden vẫn sinh từ WARP Windows |

## Rủi ro đã biết
- Tạo nhiều GPU device đồng thời (17 luồng) từng treo/quay 100% CPU/crash ngẫu nhiên. Đã tránh bằng khoá quanh `OffscreenRenderer::new`; nguyên nhân gốc chưa xác định. Chi tiết và số đo: `docs/research/gpu-concurrency.md`.
- `ttf-parser` (qua `cosmic-text`/`fontdb`) có advisory RUSTSEC-2026-0192 (unmaintained, không có bản vá). Đã chấp nhận có điều kiện trong `deny.toml` (`ignore` kèm lý do, xem lại trước 2027-03-10; gỡ khi fontdb chuyển sang skrifa). Lý do cục bộ đỏ còn CI xanh: cargo-deny 0.22.0 đổi mặc định `unmaintained` sang phạm vi `workspace`; `deny.toml` nay đặt `unmaintained = "all"` tường minh nên mọi phiên bản cho cùng kết quả.
