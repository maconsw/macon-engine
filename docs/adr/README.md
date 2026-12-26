# Quyết định kiến trúc (ADR)

Thư mục này chứa các ADR (Architecture Decision Record) chính thức của `macon-engine`: mỗi tệp ghi một quyết định kiến trúc, lý do và hệ quả, để người đến sau hiểu vì sao mã như hiện nay mà không phải đoán.

## Định dạng một ADR

Tên tệp: `NNNN-ten-ngan.md` (số 4 chữ số, tiếng Anh không dấu cho phần tên). Nội dung tiếng Việt có dấu, gồm:

- **Trạng thái** — Đề xuất, Chấp nhận, Chấp nhận có điều kiện, Bị thay thế (kèm số ADR thay thế) hoặc Bị bỏ. Kèm ngày.
- **Bối cảnh** — hiện trạng đã kiểm bằng mã, vấn đề và ràng buộc. Số dòng mã (`file:dòng`) ghi kèm commit mốc vì có thể trôi theo thời gian.
- **Quyết định** — phương án chọn, phương án bị loại và lý do; tiêu chí kiểm chứng khi cần.
- **Hệ quả** — thay đổi API công khai, rủi ro, việc phải làm theo.
- **Còn mở** — những câu chưa quyết, ghi rõ ai quyết. Điều chưa kiểm chứng phải được đánh dấu là chưa kiểm chứng, không viết như sự thật.

ADR đã chấp nhận không sửa lại ý nghĩa; thay đổi quyết định bằng một ADR mới ghi rõ nó thay thế ADR nào.

## Quy ước số hiệu

- Số tăng dần, không tái dùng, không đánh lại.
- Số mới tiếp sau 0013. Texture API là 0013; G1 (sở hữu GPU) là 0014; hợp đồng tài nguyên G3 là 0015; Text API (E-TXT) là 0016; Retained UI và Incremental Rendering (R0-ADR) là 0017.
- Số 0018 là Web platform (PR #100). **Số 0019 là ADR API hiệu ứng công khai** (ADR-FX trong kế hoạch hiệu ứng). ADR 0013 (mục 4.3) và ADR 0015 (phạm vi) nhắc ADR đó bằng số cũ 0018 của kế hoạch PM; số đúng là 0019 (ADR 0019 mục 11, M-1).
- Số giữ chỗ không chặn số sau: 0016 được dùng khi 0015 chưa có văn bản. Số giữ chỗ không được cấp cho ADR khác.
- Các số 0007, 0008, 0009, 0011, 0013 đã được mã và tài liệu trong repo nhắc tới (bảng dưới). Coi các số này là đã dùng, kể cả khi văn bản chưa có ở đây.

## Chỉ mục

| Số | Tên | Trạng thái | Tệp |
|---|---|---|---|
| 0013 | Texture API công khai | Chấp nhận (2026-12-14) | [0013-texture-api.md](0013-texture-api.md) |
| 0014 | Sở hữu GPU và SharedGpu | Chấp nhận có điều kiện (2026-12-12) | [0014-gpu-ownership-sharedgpu.md](0014-gpu-ownership-sharedgpu.md) |
| 0015 | Hợp đồng tài nguyên GPU (G3) và hạ tầng đích vẽ dùng chung | Chấp nhận (2026-12-14) | [0015-gpu-resource-contract.md](0015-gpu-resource-contract.md) |
| 0016 | Text API: font qua `Context`, font hệ thống, clipboard, đậm/nghiêng | Chấp nhận (2026-12-13); mục 10 (canh lề, hướng đoạn) chấp nhận 2026-12-25 | [0016-text-api.md](0016-text-api.md) |
| 0017 | Retained UI và Incremental Rendering | Chấp nhận (2026-12-13) | [0017-retained-ui-incremental-rendering.md](0017-retained-ui-incremental-rendering.md) |
| 0018 | Web platform: Macon trên trình duyệt (WASM + WebGPU) | Chấp nhận (2026-12-14); CI và phụ thuộc mới chờ duyệt riêng | [0018-web-platform-support.md](0018-web-platform-support.md) |
| 0019 | API hiệu ứng công khai: paint, bóng, lớp và hiệu ứng lớp | Chấp nhận (2026-12-14) | [0019-effects-api.md](0019-effects-api.md) |
| 0020 | API cảnh 3D: `Scene3d`, `create_mesh`, `destroy_mesh` | Chấp nhận, API Experimental (chủ dự án duyệt chữ ký 2026-12-25) | [0020-scene3d-api.md](0020-scene3d-api.md) |
| 0021 | Cây trợ năng: trình đọc màn hình trên Windows | Chấp nhận (2026-12-24); API chốt sau A0; mục 9 (bổ sung) chấp nhận 2026-12-25 | [0021-accessibility-tree.md](0021-accessibility-tree.md) |
| 0022 | Emoji màu COLR v1: vẽ trên CPU, không thêm crate | Chấp nhận (2026-12-25); màu gradient tạm theo Chrome, chờ review | [0022-colr-v1-emoji.md](0022-colr-v1-emoji.md) |
| 0023 | Nhóm tứ giác giữ trên GPU và camera 2D | Chấp nhận, API Experimental (2026-12-25) | [0023-quad-groups-camera.md](0023-quad-groups-camera.md) |
| 0024 | Icon khay hệ thống: thư viện, ngoại lệ giấy phép, API | Đề xuất (2026-12-27), chờ chủ dự án duyệt | [0024-tray-icon.md](0024-tray-icon.md) |

## Được tham chiếu nhưng chưa có văn bản trong repo này

Các ADR sau được mã hoặc tài liệu nhắc tới, nhưng văn bản của chúng không nằm trong repo này. Đừng suy diễn nội dung từ chỗ tham chiếu. Danh sách nơi tham chiếu lấy bằng `git grep` trên cây hiện tại.

| Số | Nơi tham chiếu |
|---|---|
| 0007 | `deny.toml:2` (giấy phép `MIT OR Apache-2.0`) |
| 0008 | `crates/macon-engine/tests/offscreen.rs:522`; `docs/research/benchmark.md:1`; `docs/research/core-acceptance-status.md:1` |
| 0009 | `deny.toml:26` (engine không phụ thuộc UI); `tools/check_boundaries.py:2,51`; `docs/research/core-acceptance-status.md:14` |
| 0011 | `docs/research/e3-runtime.md:3` (ghi là nằm ở repo macon-ui, trạng thái Proposed/Draft v1); `docs/research/e4-texture-api-spike.md:25` |

ADR 0013 (Texture API) đã có văn bản ở thư mục này, trạng thái Chấp nhận (2026-12-14); các chỗ tham chiếu cũ (`crates/macon-engine/src/graphics/image.rs:341`, `docs/RELEASE_ALPHA_BETA.md:14`, `docs/RELEASE_NOTES.md:72`, `docs/research/e4-texture-api-spike.md:1`) trỏ tới nó. Tài liệu `docs/architecture/DEPENDENCY_RULES.md` (được `deny.toml` và `tools/check_boundaries.py` nhắc) không có trong repo này.
