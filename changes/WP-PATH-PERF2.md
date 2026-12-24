# WP-PATH-PERF2: giới hạn hiệu năng còn lại của path sau b9 (kế hoạch, BƯỚC 0)

Nguồn: issue #175 ("[Theo dõi] WP-PATH: giới hạn hiệu năng còn lại sau b9"); `changes/WP-PATH.md` (3.4–3.6, 3.13–3.15, mục 4,
mục 7, 8.1–8.5, mục 10: b1 fix1 "(B2)", b1 quyết định PM, b2, b3); `changes/WP-PATH-perf.md` và mục 10 b9 của `WP-PATH.md`
**trên nhánh `feat/wp-path-b9`** (PR #171, merge 2026-12-23); `changes/WP-MSAA.md` 7.3 (quy tắc ABBA); `changes/WP-LAYER.md` C-L8,
3.6 (`:338-368`, `:391`). Nhánh `docs/wp-path-perf2-plan` từ `origin/main` `2518887`; gộp `origin/main` `1f99b1f`
ngày 2026-12-21.

**Trạng thái: f1 xong; f0 đã đăng ký kit, còn nợ lượt thử trên home1 (mục 9, 2026-12-24); f2..f7 chưa làm, chưa có mã
sản phẩm.** PM quyết Q-F6..Q-F9 ngày 2026-12-20; chủ dự án quyết Q-F1..Q-F5 ngày
2026-12-21 (nguyên văn ở 8.2) và cho phép merge kế hoạch sau khi CI xanh và đã đồng bộ `main`. Kho GPU thường trú cần
ADR: chủ dự án đã quyết 2026-12-21, và ADR 0015 sửa 15 (PR #206, merge 2026-12-22, `938c9fd`) đã thêm hàng riêng ở bảng QĐ-3
(C-F1). f4 vẫn chưa triển khai: còn chờ f3 và các test resident/MSAA/byte chủ dự án đã duyệt (mục 5, 8.2). Q-F10 (hệ quả gradient và bóng của giá đứng riêng, fix4): chủ dự án chọn **A** ngày
2026-12-21 (8.2), gỡ chặn f0 và f3. Cổng cargo của repo chạy
trên home1 cho nhánh kế hoạch (mục 9); không cargo nào đo số của kế hoạch. Mọi số cần GPU hay cần chạy Rust ghi "chưa
đo: cần home1" và nằm ở bước f0 hoặc f7. Số byte của mô hình (vd. H3 517.904 → 36 B/khung) là số học trên V, I, P,
**không** phải benchmark GPU hay CPU (chủ dự án 2026-12-21).

**Số b9 là số lịch sử.** Kết luận b9 đang được đo lại. Số **thời gian** của b9 (ms, ns/đỉnh, ns/u) chỉ dùng để chọn hướng,
không làm cơ sở nghiệm thu: mọi ngân sách thời gian ở mục 7 so với cây B (`main`) đo **trong cùng lượt**. Số **tất định**
của probe b9 (V, I, `A`, công `u`) chỉ dùng để đối chiếu bản sao của mô hình Python (phụ lục A), và bản sao phải khớp đúng.

**Nhãn nguồn.** "suy ra từ mã" = đọc mã, chưa chạy. "tính" = mô hình Python cục bộ `changes/WP-PATH-PERF2/model.py`
(phụ lục A). "đếm từ tệp" = đọc tệp trong repo. "chưa đo: cần home1" = bước f0/f7. "chưa đo: cần RTX" = nợ #116. Mọi
`tệp:dòng` dưới `crates/macon-engine/src/` đọc ở cây của nhánh này (`97d73c2`; mã sản phẩm bằng `main` đã gộp ở
`408002a`); lyon đọc ở `lyon_tessellation-1.0.23` (registry cục bộ, cùng phiên bản `Cargo.lock`). Sửa ở fix5 (review r5):
bản trước trích `offscreen.rs`, `gpu/draw.rs`, `gpu/context.rs` theo `2518887` ở một số chỗ và theo cây hiện tại ở chỗ
khác; fix5 đối chiếu lại mọi tham chiếu `tệp:dòng` (79 chỗ) với cây hiện tại và chuyển hết sang cách đánh số đó (bảng
"giả định về mã hiện có", 8.4). Tiêu đề mục 2 giữ `2518887` là lúc đọc ban đầu.

## 0. Quyết định đã có, không đổi trong WP này

- **16 ms mỗi path** (release, home1; WP-PATH mục 7, "chốt", không nới). **`U_PATH` = 16.000.000** (D-2, PM 2026-12-18):
  KHÔNG tăng. `FRAME_TESSELLATION_UNITS` = 4.000.000, trọng số công (`graphics/path.rs:101-129`), trần thô D-3
  (`MAX_CROSSING_PAIRS` 4.096 trên `far`, `MAX_FLATTEN_STEPS` 2^18), `TOLERANCE_PX` = 0,05: không đổi.
- Cổng G-1..G-4 (Q-P5), bất biến I-P1..I-P11 của WP-PATH giữ nguyên nghĩa. Golden có sẵn không đổi tệp nào; không chạy
  `MACON_UPDATE_GOLDEN`.
- Q-P9, Q-P14: cache lưới CPU đăng ký `CacheKind::Other`, không tính vào `max_cpu_bytes`. Q-P17: không ring/arena chung ở
  V1 (ring dùng chung mọi loại buffer là nợ riêng, ngoài WP này).
- PM b1 (2026-12-18): lệch nét `Round/Round` của lyon chấp nhận cho V1 với ba điều kiện: (a) ghi `SDK.md`, (b) b9 đo độ lệch
  trên nét UI 1–4 px, (c) số lộ ra mắt thường thì mở bước sửa. (b) chưa làm ở b9 (không có công cụ). Tập
  `KNOWN_ROUND_STROKE_MISMATCHES` (10 ca, 21 mẫu ở b1; 22 mẫu theo danh tính ở b7) không nới.
- WebGPU Core, không compute shader (ADR 0015 Q11), không phụ thuộc mới, không đổi `Cargo.toml`, `Cargo.lock`, `deny.toml`,
  `rust-toolchain.toml`, `.github`, ADR. Test GPU ở module con / unit test của crate (C-P12), không thêm dòng `GPU_TESTS`.
- **Mọi mục mới là `pub(crate)`.** Chỗ nào cần API công khai hay đổi hợp đồng công khai (giá trị bộ đếm công khai, nghĩa
  của `ResourceBudget`, hành vi của `headless::run`) đều nêu thành câu hỏi cho chủ dự án ở 8.2, không tự quyết. Chủ dự án
  đã quyết Q-F1..Q-F5 và Q-F10 (2026-12-21, 8.2); ADR cho kho GPU: đã quyết và đã merge (C-F1); điều còn chờ
  chủ dự án là Q-F11 (8.2), không tự quyết. Q-F12 đã quyết 2026-12-24 (Opus theo ủy quyền, 8.2).
- **Ngoài phạm vi** (issue #175 có nêu, nhưng không thuộc năm hướng của đề bài): hai hàng CPU `render` `Off`/`Auto` "chưa
  đủ dữ liệu" (đang đo lại theo b9; số GPU thật là #116); `ns/u` của lần lặp chậm nhất 1,01–1,08 (đã báo ở b9, quy tắc D-4
  dùng trung vị); mọi số RTX (#116); chạy trên trình duyệt.

## 1. Ràng buộc cũ còn hiệu lực và mâu thuẫn mới (nêu, không chặn)

### 1.1 Ràng buộc cũ (C-*) mà các hướng phải giữ

| # | Nguồn | Nội dung | Hướng chạm tới |
|---|---|---|---|
| C-P5 | WP-PATH 1, ADR 0015 QĐ-3 | Buffer đỉnh/chỉ số/bản ghi path là byte "instance" nhóm **Khung** (chỉ trần cứng), tạo mỗi pass mỗi khung | H-1, H-2 |
| C-P6 | WP-PATH 1, `memory/mod.rs:72` | "Cache cần hạn mức phải có hàng riêng"; thêm `CacheKind` đổi kiểu `CacheKind::ALL` công khai | H-1 (bộ nhớ GPU thường trú) |
| C-P7 | WP-PATH 1 | Nét lyon chồng ở chỗ nối, trộn nhiều lần khi alpha < 1 | H-4 (đo lệch hình học, không đổi trộn) |
| C-P8 | WP-PATH 1 | lyon không ngắt giữa chừng; một path ở trần giữ luồng tới khi xong | H-3 |
| WP-PATH 3.6 | `changes/WP-PATH.md:397-399` | NDC tính trên CPU "để vertex shader không cần đọc storage … và không thêm binding uniform" | H-1 |
| WP-PATH 3.14 | `graphics/path_ref.rs:7`, `:134-146` | Tham chiếu CPU lấy đỉnh từ **cùng giá trị NDC `f32`** bộ vẽ ghi (pixel `f64` → NDC `f64` → `f32`), rồi snap 1/256 | H-1 |
| I-P8 | WP-PATH 4; `graphics/path.rs:1247-1260` | Lọc tam giác gập sau snap 1/256 ở `offset = 0`; dịch lẻ có 3/8.000 lần chồng đã biết (PM chấp nhận, b3) | H-1, H-3 |
| I-P2, mục 7 | WP-PATH 4, `:948` | "Số draw call = số lượt `Path` sau gộp (100 path liên tiếp cùng clip ⇒ 1)", đo bằng `FrameStats::batches` | H-1 |
| D-2 | WP-PATH 7 | `U_PATH` từ chối mọi chế độ, vào cache như lỗi khác | H-3, H-5 |
| SDK | `docs/SDK.md:336`, `:339` | "mỗi path vẽ trong khung tốn `12 × số đỉnh + 4 × số chỉ số + 32` byte … tính vào `ResourceBudget`"; path vượt 16.000.000 đơn vị ⇒ `over_budget`, offscreen `Error::Budget` | H-1, H-3, H-5 |
| C-L8, WP-LAYER 3.6 | `changes/WP-LAYER.md:60`, `:391` | Lá trong target lớp ghi với toạ độ trừ gốc lớp `g`; "Path: NDC tính với gốc và cỡ của target lớp" | H-1 (khoá thường trú gồm khung toạ độ) |

### 1.2 Mâu thuẫn mới

| # | Nguồn | Vấn đề | Cách xử lý |
|---|---|---|---|
| C-F1 | ADR 0015 QĐ-3; `resource/mod.rs:189` (`gpu_bytes_held`); `memory/mod.rs:61-73` | Buffer lưới **thường trú trên GPU qua khung** (H-1b) là loại tài nguyên mới: không thuộc nhóm Khung, không phải texture của `GpuLayer`. Không tính vào ngân sách thì `max_gpu_bytes` hở | **Q-F1, chủ dự án duyệt 2026-12-21**: byte kho (đang giữ và chờ trả) tính vào trần cứng `max_gpu_bytes`/`gpu_bytes_held`; cache thả được trước `R` và trước khi bỏ primitive; sổ `macon.path_gpu` loại `CacheKind::Other` + trần nội bộ (8 MiB ban đầu). Bảng QĐ-3 từng không có hàng cho loại này; chủ dự án quyết 2026-12-21 cần PR ADR riêng, và ADR 0015 sửa 15 (PR #206, merge 2026-12-22, `938c9fd`) đã thêm hàng "Lưới path thường trú trên GPU" (`docs/adr/0015-gpu-resource-contract.md:139`), chỗ trong thang từ chối (`:190`) và ca mất device, áp lực, đổi sổ (`:227`). f4 theo ADR đó (mục 5) |
| C-F2 | WP-PATH 3.6, 3.14 | Hướng 1a (NDC trong vertex shader) phá tiền đề "tham chiếu dùng đúng bit NDC bộ vẽ ghi" | 1a bị bác (3.1); 1b giữ nguyên bit NDC. Q-F5, chủ dự án 2026-12-21: không trong WP này; NDC giống từng bit, shader không đổi; transform trên GPU chỉ mở ở WP khác nếu đo cuộn (T2) còn không đạt; không nới `δ` ngầm |
| C-F3 | WP-PATH mục 7 hàng "Số draw call" (`changes/WP-PATH.md:948`) | Bản đầu của H-1b vẽ mỗi path một `draw_indexed`, nên lượt nhiều path (H1: 100 path, 1 lượt) cần 100 lời gọi, trái hàng đã đăng ký | Q-F6, PM quyết 2026-12-20: giữ nghĩa gốc, không nới ⇒ bố cục mới và kho chỉ cho path đứng riêng trong lượt; lượt nhiều path mã hoá như `main` (3.1); I-F11, D9 |
| C-F4 | `docs/SDK.md:336` | Bố cục đỉnh mới 8 B ⇒ byte khung của path đứng riêng `8·V + 4·I + 36`; path đứng riêng thường trú chỉ tốn 36 B mỗi khung (bản ghi 32 B, chỉ số bản ghi 4 B); path trong lượt nhiều path giữ `12·V + 4·I + 32` | Đổi số trong `SDK.md`, `RELEASE_NOTES.md` ("Thay đổi hành vi"); giá trị `FrameStats::instance_bytes`/`bytes_uploaded` đổi. Q-F4, chủ dự án duyệt 2026-12-21: ghi rõ thay đổi số công khai; không tăng số draw call, không đổi nghĩa `batches` |
| C-F5 | `headless.rs:1317` ("Headless chạy như cửa sổ"), `headless.rs:1912-1924`, `gpu/frame.rs:121-136`, `docs/SDK.md:424-437` | Câu "chạy như cửa sổ" chỉ đúng với ngân sách công; với `over_budget` headless dừng (`Err(Budget)`), cửa sổ bỏ, đếm, vẫn present. `SDK.md` mục 5 không nói | H-5. Q-F2, chủ dự án 2026-12-21: (a), giữ `Err(Budget)`, ghi rõ ở `SDK.md`/rustdoc, không đổi mặc định |
| C-F6 | PR #171 (kit b9) | Kit đo (`frame_report` chế độ `path`, `changes/WP-PATH-perf/{run.sh,parse.py,probe_*.rs}`) đã vào `main` (PR #171 merge 2026-12-23) | f0 không còn bị #171 chặn; còn chờ home1 yên (Q-F7, PM quyết 2026-12-20; bảng phụ thuộc ở mục 5) |
| C-F7 | `changes/WP-LAYER.md:391` | WP-LAYER (kế hoạch đã duyệt) sửa đúng chỗ ghi đỉnh path (`place_path`, `write_mesh`) | f2..f5 chỉ bắt đầu sau khi WP-LAYER b4 merge (Q-F7, PM quyết 2026-12-20). Khoá thường trú có trường "khung toạ độ" để WP-LAYER cắm gốc lớp vào mà không đổi thiết kế |
| C-F8 | issue #175 "ghi vào R-10" | R-10 của WP-PATH là rủi ro "path hoãn"; số 85–91 ms/47–49 ms của B3 là số lịch sử b9 | Ghi ở 2.2 làm định hướng; ngân sách mới ở mục 7 không dựa vào nó |

## 2. Đối chiếu mã thật (`origin/main` `2518887`)

### 2.1 Đường ghi lưới mỗi khung (khung trúng cache)

| Bước | Mã | Chi phí theo khung (suy ra từ mã) |
|---|---|---|
| Tra cache, nhận chỗ `12·V + 4·I + 32` | `gpu/path.rs:481-559` (`draw_screened`), `gpu/draw.rs:2060` | O(1) + phép nhận chỗ |
| Kiểm giới hạn buffer lớp, chỉ số `u32` | `gpu/draw.rs:242-254` (`LayerRoom::exceeds_limits`) | O(1) |
| Ghi đỉnh: mỗi đỉnh `x = p + offset`, `ndc_x = (x / W · 2 − 1) as f32`, `ndc_y = (1 − y / H · 2) as f32` (tính `f64`), nối `record: u32`; mỗi chỉ số `+ base` | `gpu/path.rs:1017-1041` (`write_mesh`), gọi ở `gpu/draw.rs:2110-2119` | O(V + I) CPU, mỗi khung, kể cả khi không gì đổi |
| Dịch pixel làm tròn về bội 1/256 px | `graphics/path.rs:58-62` (`offset_pixels`) | O(1) |
| Tạo buffer đỉnh và buffer chỉ số của lớp (`create_buffer_init`, `VERTEX`/`INDEX`), +2 `buffers_created` | `gpu/draw.rs:1376-1383`, `:2188-2202` (`path_buffer`), trong `upload_ns` | O(12·V + 4·I) byte tải lên mỗi khung, 2 lần cấp phát mỗi lớp có path |
| Vẽ: một `draw_indexed(range, 0, 0..1)` mỗi lượt `Path` sau gộp | `gpu/draw.rs:1460-1471`; `gpu/batch.rs:24`, `:58-86` | O(số lượt) |
| Vertex shader: nhận NDC sẵn, chuyền `record` (flat) | `gpu/path.wgsl:12-29` | — |
| Fragment shader: đọc bản ghi `paint_words[record + …]` | `gpu/path.wgsl:31-39` | — |
| Cache lưới CPU: pixel, `offset = 0`, byte `8·cap + 4·cap + 256` | `gpu/path.rs:215-272` | giữ qua khung |

Kết luận: **cache tessellation chỉ bỏ được công lyon; chép, dịch, đổi NDC, cộng gốc chỉ số và tải lên vẫn O(V + I) mỗi
khung**, đúng điều đề bài đã kiểm. Không có buffer path nào sống qua khung.

### 2.2 Số tính: byte tải lên của khung trúng cache (A.2)

Ba cảnh `hit` của kit b9 (V, I là bộ đếm tất định của probe; P = số path), và cảnh mới H4 (f0: H1 với một hình chữ nhật
1 × 1 dp xen giữa mỗi hai path, nên mỗi path đứng riêng; byte path như H1, byte hình chữ nhật như nhau ở hai cây):

| Cảnh | P | Lượt `Path` | V | I | Hôm nay (B/khung) | Bố cục 8 B, không thường trú (B/khung) | Thường trú: một lần / mỗi khung |
|---|---:|---:|---:|---:|---:|---:|---:|
| H1 (100 đa giác 64 đỉnh, liên tiếp, cùng clip) | 100 | 1 | 6.400 | 18.600 | 154.400 | không áp dụng: lượt nhiều path mã hoá như `main` (154.400, 1,000×) | không áp dụng |
| H2 (một đa giác 10.000 đỉnh) | 1 | 1 | 10.000 | 21.510 | 206.072 | 166.076 (0,806×) | 166.040 / 36 |
| H3 (nét biểu đồ 10.000 đoạn) | 1 | 1 | 22.754 | 61.206 | 517.904 | 426.892 (0,824×) | 426.856 / 36 |
| H4 (H1 xen hình chữ nhật, phần path) | 100 | 100 | 6.400 | 18.600 | 154.400 | 129.200 (0,837×) | 125.600 / 3.600 (0,0233×) |

Công thức (3.1): hôm nay `12·V + 4·I + 32·P`; path đứng riêng không thường trú `8·V + 4·I + 36·P` (bản ghi 32 B trong
buffer paint + chỉ số bản ghi 4 B trong buffer `step_mode: Instance`); thường trú `8·V + 4·I` một lần, rồi `36·P` mỗi khung;
path trong lượt nhiều path như hôm nay. Buffer path tạo mỗi khung mỗi lớp: hôm nay 2 (đỉnh 12 B, chỉ số); bản mới: 2 khi
lớp chỉ có lượt nhiều path (như `main`); 3 (đỉnh 8 B, chỉ số, bản ghi instance) khi lớp chỉ có path đứng riêng, có path
không thường trú; 1 (bản ghi instance) khi mọi path của lớp đứng riêng và đã thường trú; tới 4 khi lớp có cả hai loại
(đỉnh 12 B, đỉnh 8 B, chỉ số chung, bản ghi instance). Số lời gọi vẽ path = số lượt `Path` (đứng riêng hay nhiều path) = như `main` (Q-F6).
600 khung tĩnh (10 s ở 60 Hz), H3: hôm nay 310.742.400 B tải lên; thường trú, tính từ kho rỗng theo từng khung (khung 1
không thường trú 426.892 B; khung 2 nâng lên: lưới 426.856 B vào buffer thường trú cộng 36 B; 598 khung sau, 36 B mỗi
khung): 875.312 B; tính từ kho đã thường trú (600 × 36 B): 21.600 B. H2 và H3 thường trú cùng lúc: 592.896 B (0,57 MiB)
GPU; thêm H4: 718.496 B (0,69 MiB). H1 không đổi so với `main`. Mọi số ở đây là số học trên V, I, P, không phải benchmark
GPU hay CPU (chủ dự án 2026-12-21); thời gian chỉ đo ở f7.
**Lịch sử b9 (không nghiệm thu):** khung cuối của B3 (100 nét chuỗi Bézier `s2`, trúng cache; một lượt nhiều path, nên
không hưởng lợi của H-1b) tốn 85–91 ms `encode_ns` và 47–49 ms `upload_ns` trên llvmpipe; Δ`upload_ns` H1..H3 148–216 µs/MiB, tức tải lên tỉ lệ theo
byte, nên giảm byte là đòn bẩy chính.

### 2.3 Vì sao `U_PATH` từ chối biểu đồ (A.1)

- Mô hình công của tô (`graphics/path.rs:1164-1189`, `:1443-1460`): `u = 8.000 + 150·n + 3·tests + 170·steps + 220·steps
  + 7·A + 1.300·far + ⌊far²/16⌋`. `A` = hoạt động quét (`Prepared::sweep_activity`, `:806-837`): Σ qua cạnh, số đỉnh nằm
  hẳn trong khoảng **`y`** của cạnh, vì lyon quét **dọc** (`FillOptions` mặc định, `:1180`).
- Vùng tô biểu đồ (`chart_fill`, 10.000 đoạn, hạt giống 11, `FULL` 1200 × 600 dp): bản sao Python cho `A` dọc =
  **12.458.507**, khớp **đúng từng đơn vị** bộ đếm của probe b9; `7·A` = 87,2 triệu trong `u` = 92,7 triệu. `A` tăng bậc
  hai (1.000 đoạn: 121.454; 10.000: 12,46 triệu; probe 100.000: 1,24 tỉ) vì biểu đồ trải ngang: mỗi đường quét ngang cắt
  phần lớn các cạnh. Chi phí này là thật của lyon (b0: tô polyline 0,63–24 µs/đoạn), nên **tăng `U_PATH` là sai**: nó đưa
  path tốn hàng trăm ms trở lại.
- Cùng hình quét **ngang**: `A` = **9.999** (tuyến tính), `u` = 5.539.772 với một lần đếm `A`, **7.240.282** khi cộng cả
  lần đếm `A` dọc đã tiêu trước đó (quy tắc 3.3), ≤ `U_PATH` (A.1; phần đếm cặp 60.009 đơn vị không phụ thuộc hướng). lyon 1.0.23 có sẵn `FillOptions::with_sweep_orientation(Orientation::Horizontal)`
  (`lyon_tessellation-1.0.23/src/lib.rs:306-309`, `:463`, `:521-523`): sự kiện được xoay `(x, y) → (−y, x)`
  (`event_queue.rs:13-15`, `:498-505`), đỉnh ra xoay ngược (`fill.rs:905`, `:2287-2289`). Phép xoay là đổi chỗ và đổi dấu,
  **chính xác** trong `f32`.
- Không cứu được (A.1): tô Bézier 1.000 cubic ở `s1` (`segments` = 1.004, `steps` = 51.053) có công khi `A` = 0 là
  `8.000 + 150·segments + 390·steps` = 20,07 triệu > `U_PATH` (riêng `390·steps` = 19.910.670; hướng quét không liên
  quan); biểu đồ quét ngang (gồm hai lần đếm `A`) vượt `U_PATH` từ khoảng 23.000 đoạn (22.000:
  15,92 triệu; 23.000: 16,64 triệu, ước với phần đếm cặp tỉ lệ theo đoạn).

### 2.4 Headless và `Err(Budget)`

- `HeadlessRunner::draw_frame` (`headless.rs:1293-1345`) tạo `OffscreenRenderer` với ngân sách công của cửa sổ
  (`use_window_path_budget`, `:1316-1318`) rồi `render_attempt`; lỗi khung trả về `run`. `offscreen_result`
  (`gpu/frame.rs:121-136`) đổi `over_budget > 0` thành `Error::Budget` cho **mọi** loại primitive (hình, glyph, viewport,
  path). Test `set_budget_is_applied_by_the_headless_driver` (`headless.rs:1912-1924`) khẳng định `run` trả `Err(Budget)`.
- Cửa sổ: bỏ, đếm `over_budget`, vẫn present (suy ra từ mã và từ b9 mục 10 quan sát 3). `SDK.md` mục 5 (`:424-437`) không
  nói headless dừng ở lỗi ngân sách của khung; `:339` chỉ nói về `OffscreenRenderer::render`.
- Path vượt `U_PATH` là lỗi tất định theo list, vào cache (`Value::Failed`), nên trên cửa sổ path đó bị bỏ **mỗi khung**,
  còn headless dừng ở khung đầu.

### 2.5 Nét `Round/Round` (phát hiện B)

- Cơ chế đã chẩn đoán ở b1 fix1 (`WP-PATH.md:1544-1611`): M1 = miter không giới hạn ở bước làm phẳng của lyon, phủ thừa
  `h·(1/cos(θ/2) − 1)`, tới `0,414·h`; M2 = tam giác đỉnh phía trong ở chỗ nối (tới ≈ 1,5 px ở ca đo, không đổi theo
  tolerance); M3 = phủ thiếu tới 0,65 px, chưa rõ cơ chế. Số đo của b1 là trên nét rộng tới 48 px.
- Oracle 2 (`winding_oracle`, khoảng cách tới đường tâm ≤ w/2) **đã độc lập với lyon**; cái thiếu là (i) công cụ đo độ lệch
  trên **nét tùy ý** (b9 ghi "không có công cụ"), (ii) tập nét UI điển hình, (iii) quy tắc "lộ ra mắt thường" có số.
- Tính (A.3, chỉ M1, đường cong bán kính `R` làm phẳng ở `τ` = 0,05 px: góc quay giữa hai dây cung liên tiếp `θ` với
  `cos(θ/2) = 1 − τ/R`, nên phủ thừa = `h·τ/(R − τ)`): nét ≤ 4 dp ở scale ≤ 2 (`h` ≤ 4 px) phủ thừa ≤ 0,0506 px khi `R` ≥
  4 px, ≤ 0,1026 px khi `R` ≥ 2 px, ≤ 0,2105 px khi `R` ≥ 1 px, 0,4444 px khi `R` = 0,5 px. Cận khi `θ → 90°` (điểm gãy của
  Bézier): `0,414·h` = 1,657 px. M2, M3 không có công thức: phải đo.

## 3. Thiết kế: năm hướng, chọn hay bác

| Hướng | Quyết định | Tệp/hàm chính | Bất biến | Ngân sách (mục 7) | Bước |
|---|---|---|---|---|---|
| H-1a NDC trong vertex shader | **bác** (bit NDC, tiền đề `path_ref`, I-P8; Q-F5 = không, chủ dự án 2026-12-21) | — | — | — | — |
| H-1b lưới thường trú cho path đứng riêng, bit NDC y hệt | **chọn** | `gpu/path.rs` (`write_ndc`), `gpu/pipeline.rs`, `gpu/batch.rs` (`Batch::paths`), `gpu/draw.rs` (đứng riêng tạm, chuyển khi gộp, `place_path`, `encode_pass`, `LayerRoom`), mới `gpu/path_store.rs` | I-F1..I-F4, I-F7, I-F10..I-F12 | D1–D4, D6, D8, D9; T1, T1', T2, T3, T5, T6 | f3, f4 |
| H-2 pool buffer | **bác** trong WP này (H-1b bỏ phần lớn cấp phát; ring chung là nợ Q-P17) | — | — | chỉ báo số | — |
| H-3 `U_PATH` | **không tăng**; quét ngang khi quét dọc vượt trần | `graphics/path.rs` (`Path::plan`, `Prepared::sweep_activity`) | I-F5, I-F6, I-P8, Oracle 2 | D5, D6; T3, T4 | f2 |
| H-4 oracle nét `Round/Round` | **chọn**: công cụ đo chỉ test + tập nét UI + quy tắc có số | mới `graphics/stroke_deviation.rs` (`cfg(test)`) | I-F9 | D7 | f5 |
| H-5 headless `Err(Budget)` | **ghi tài liệu** (không đổi hành vi; Q-F2 = (a), chủ dự án 2026-12-21) | `docs/SDK.md` mục 5, rustdoc `headless::run`, `headless.rs:1317` | I-F8 | — | f1 |

### 3.1 H-1 Lưới ổn định trên GPU

**1a. Chuyển `offset` và NDC sang vertex shader (lưới pixel thường trú, uniform/storage chứa dịch và cỡ đích): BÁC.**

- *Bit NDC đổi.* CPU tính `f64` rồi làm tròn một lần sang `f32` (`gpu/path.rs:1029-1032`); vertex shader chỉ có `f32`, nên
  `x + offset`, `/ W`, `· 2`, `− 1` làm tròn ở từng phép. Theo hiểu biết của người viết (chưa kiểm câu chữ đặc tả): WGSL cho
  phép chia `f32` sai tới 2,5 ULP, và bộ dịch HLSL/DXC (D3D, WARP) có thể gộp nhân-cộng thành `mad`; kết quả khác nhau theo
  backend. Đỉnh gần điểm giữa hai nút snap 1/256 px sẽ snap sang nút khác ⇒ **ảnh `Off` và `X4` có path không còn giống từng
  byte `main`**, và không giống nhau giữa lavapipe, llvmpipe, WARP.
- *Tham chiếu mất tiền đề.* `path_ref` dựng đỉnh từ `to_ndc` CPU (`graphics/path_ref.rs:134-146`); với 1a tham chiếu không
  biết bit GPU, phải nới `δ` của 3.14 (mẫu không chắc tăng) và G-1/G-2 yếu đi. Đó là nới cổng, trái mục 0.
- *I-P8 yếu đi.* Lọc tam giác gập (`graphics/path.rs:1257`) đoán snap trên CPU; GPU snap khác ở đỉnh sát điểm giữa thì tam
  giác mảnh có thể gập trở lại (đã có 3/8.000 ca chồng ở dịch lẻ chỉ vì snap, b3).
- *Lợi duy nhất 1b không có:* cuộn (đổi `offset` mỗi khung) không cần ghi lại đỉnh. **Q-F5, chủ dự án 2026-12-21:
  không trong WP này.** Giữ NDC giống từng bit, shader không đổi; hướng transform trên GPU chỉ mở ở một WP khác nếu đo cuộn
  (T2, f7) còn không đạt; không nới `δ` ngầm.

**1b. Lưới thường trú với bit NDC y hệt hôm nay: CHỌN.**

Ý chính: bit đỉnh do **đúng hàm CPU hôm nay** tính, chỉ một lần cho mỗi bộ (lưới, dịch pixel, khung toạ độ), rồi nằm trên
GPU qua khung; bản ghi màu không còn nằm trong mỗi đỉnh mà nằm một lần mỗi path trong buffer `step_mode: Instance`. Một lời
gọi vẽ chỉ vẽ được một lưới thường trú (mỗi lưới một buffer), nên theo Q-F6 (PM quyết 2026-12-20: số lời gọi vẽ = số lượt
`Path` sau gộp, không nới) cách này **chỉ áp cho path đứng riêng trong lượt của nó**; lượt nhiều path giữ đúng mã hoá của
`main`.

0. **Path đứng riêng = lượt `Path` thực tế có đúng một path** (sửa review r3: bản trước phân loại tĩnh theo primitive
   liền kề trong list, sai khi có primitive không sinh lượt xen giữa). Quy tắc gộp của `BatchPlan::push`
   (`gpu/batch.rs:58-86`: cùng `kind`, cùng scissor, `count > 0`) **giữ nguyên**, không có `BatchKind` mới cho việc gộp;
   `Batch` thêm trường `paths: u32` (số path trong lượt `Path`). Một lượt `Path` có `paths == 1` khi **đóng** (lần `push`
   kế tạo lượt khác, hay hết lớp) là lượt đứng riêng và mã hoá theo bố cục mới (mục 1); `paths ≥ 2` mã hoá như `main`
   (mục 1'). Vậy "đứng riêng" quyết định trên **chuỗi lượt thực tế sau cull và bỏ**, bằng chính `BatchPlan::push`,
   không quét trước list. Các primitive không sinh lượt trong `main` cũng không sinh lượt ở đây, nên không tách hai path:
   path ngoài scissor (`PathCache::screen` trả `Drawn::Culled`, `gpu/path.rs:458-460`; `path_not_drawn` không đếm,
   `gpu/draw.rs:2141-2144`), path lưới rỗng (`indices == 0`, `gpu/draw.rs:2077-2079`), chữ không glyph (`push` với
   `count == 0`), nhóm clip giao rỗng (bỏ cả nhóm, `gpu/draw.rs:1688-1692`) hay nhóm mà mọi con đều không sinh lượt,
   primitive bị bỏ vì ngân sách hay lỗi (dòng trích trong mục 0 đọc ở `408002a`). Hệ quả: **với cùng chuỗi primitive được vẽ, chuỗi lượt (loại, scissor, số
   primitive) giống hệt `main`** và `FrameStats::batches` bằng `main` (I-F11). Mô hình A.7 có hai mô hình nhận chỗ
   **độc lập** (sửa review r4: bản trước tính cả hai vế bằng cùng một hàm): `main` chép `place_path`, `add_rect_shape`,
   `add_gradient_rect`, `add_shadowed_rect`, `LayerRoom::admit` và `BatchPlan::push`; fix3 mô hình đứng riêng tạm, cắt
   phần đuôi và ghi lại khi gộp, đóng lượt, trên buffer của riêng nó; hai bên chỉ so ở đầu ra. Ca chữ rỗng, nhóm clip
   rỗng, path bị cull trong nhóm clip khác xen giữa hai path cho `main` một lượt, quy tắc r3 hai lượt, quy tắc này một
   lượt; trên 3.000 list ngẫu nhiên với ngân sách đủ, quy tắc r3 lệch số lượt `main` ở 146 list, quy tắc này lệch quyết
   định, lượt, lời gọi hay byte ở 0. Ca review r3 nêu đầu tiên (path B cùng clip bị cull giữa A và C) không làm quy tắc
   r3 lệch (B là `Path` cùng clip nên A, C không đứng riêng), nhưng lớp lỗi là thật (ba ca trên).
   - *Nhận chỗ khi chưa biết lượt sẽ đóng thế nào* (phép nhận chỗ có trước `push`). Path mở lượt mới (lượt cuối của
     `BatchPlan` không phải `Path` cùng scissor) là **đứng riêng tạm**: nhận chỗ của path đứng riêng (`8·V + 4·I + 36`,
     hay `36` khi thường trú, mục 3); dữ liệu của nó (đỉnh 8 B, chỉ số thô, chỉ số bản ghi) là **phần đuôi** của các
     buffer lớp, vì không gì ghi vào các buffer đó trước khi lượt đóng. Path sẽ gộp vào lượt đang có đúng một path
     (dự đoán được trước phép nhận chỗ: điều kiện gộp chỉ phụ thuộc lượt cuối, loại và scissor) xin **một** phép nhận
     chỗ gồm `12·V + 4·I + 32` của nó cộng phần chuyển path trước sang mã hoá nhiều path (`12·V' + 4·I' + 32` trừ chỗ đã
     nhận của path trước: `4·V' − 4`, hay `12·V' + 4·I' − 4` khi path trước thường trú); vừa thì cắt phần đuôi của path
     trước, ghi cả hai bằng `write_mesh` (lưới CPU của path trước còn ghim trong khung, WP-PATH 3.4) rồi `push`; không vừa
     thì path mới bị bỏ như nay (`paths_dropped`, `over_budget`) và path trước vẫn đứng riêng. Path gộp vào lượt đã nhiều
     path xin `12·V + 4·I + 32` như `main`. Khi lượt đóng, phân loại là cuối cùng cho mã hoá, byte khung (mục 3, I-F2),
     lịch sử nâng lên và kho (dưới).
   - *Lịch sử và kho khi path bị chuyển* (fix8, review r8 chặn; thay "ngoại lệ chính thức" của fix7, vốn giữ khoá trong
     `cur` và giữ mục khi path bị chuyển, nên với H1 tĩnh path đầu, đứng riêng tạm ở mọi khung, được nâng ở khung 2 và
     ở lại kho, trái D3 "H1: kho 0 mục"; quyết định PM: ngân sách H1 là ràng buộc cứng). Phép nhận chỗ và phép nâng lên
     vẫn dùng phân loại **tạm** (chúng có trước `push`, khi chưa biết lượt sẽ đóng thế nào): path đứng riêng tạm vẽ không
     thường trú ghi khoá vào `cur` khi được nhận chỗ (mục 2, kết cục (iii)); path đứng riêng tạm có khoá trong `prev` được
     nâng lên ở phép nhận chỗ của nó (kết cục (ii)). Khi một path gộp vào làm path đứng riêng tạm `Q` chuyển sang mã hoá
     nhiều path, **cùng phép chuyển đó** (chỉ khi phép nhận chỗ của nó thành công; không vừa thì không đổi gì):
     (a) nếu chính lần nhận chỗ đứng riêng tạm của `Q` đã ghi khoá vào `cur` (khoá chưa có trong `cur` trước đó) thì khoá
     **rời** `cur`; khoá đã có từ một lần vẽ khác của cùng khung thì ở lại; (b) nếu `Q` dùng mục kho (kết cục (i)) hay
     vừa nâng lên (kết cục (ii)) và không còn lần vẽ đứng riêng tạm nào khác của lần thử này dùng mục đó (đếm lần dùng
     trong lần thử), `PathDraw` của `Q` bị cắt cùng phần đuôi (handle buffer của mục mà nó giữ drop **trước**; mục 2,
     "Handle ngoài bảng tra", fix9) rồi mục bị **thả** theo luật thả bắt buộc (mục 2: rời bảng tra, drop buffer ngay; byte trả ngay nếu
     `last_submit ≤ completed`, không thì vào đợt chờ trả `last_submit`; mục vừa nâng có `last_submit = submitted + 1`,
     nên byte của nó trả ở mốc GPU của submit kế). Thả là quyết định thật như thu hồi: lần thử bị bỏ sau đó không khôi
     phục nó. Hệ quả: khoá trong `cur` ⇔ có path đứng riêng **cuối** vẽ không thường trú; mục chỉ ở lại kho khi path dùng
     nó đứng riêng cuối. H1 (100 path một lượt) không bao giờ ghi `cur` nên không bao giờ nâng: kho 0 mục, 154.400 B và
     2 buffer path ở mọi khung từ kho rỗng (D1–D3). Sau một khung mà path đầu đứng riêng (vd. list chỉ có path đó), khung
     chuyển nâng path đó rồi thả ngay (+2 `buffers_created`, +1.256 B tải lên, byte trả theo mốc GPU), từ khung sau kho
     0 mục (bảng sinh 7.4, hàng "H1 sau một khung chỉ có path đầu"). Path đứng riêng ở khung `k` rồi bị chuyển ở `k + 1`:
     nâng ở `k + 1` rồi thả; path bị chuyển ở `k` rồi đứng riêng ở `k + 1`, `k + 2`: vẽ không thường trú ở `k + 1`, nâng ở
     `k + 2` (A.6, ca chuyển). Phương án đơn giản hơn đã cân nhắc: chỉ (a) (không nâng khi khung trước ở dạng gộp) giữ H1
     tĩnh 0 mục nhưng sau khung chuyển mục ở lại kho mãi (dùng mỗi khung qua tra cứu đứng riêng tạm, nên không bị LRU thu
     hồi): A.8 đột biến `convert_keeps_entry` đổi hàng "H1 sau một khung chỉ có path đầu" thành 1 mục, 1.256 B; chỉ (b)
     làm H1 tĩnh nâng rồi thả cứ hai khung một lần (đột biến `convert_keeps_history`: 155.656 B, 4 buffer ở khung 2). Không
     đổi hành vi mà chủ dự án đã duyệt: byte khung theo Q-F4 (phần chuyển như trước), thả theo luật thả bắt buộc và byte
     chờ trả theo Q-F1 (sát ngân sách là I-F10 (c)), Q-F10 không liên quan. Path gộp vào (lượt có một hay nhiều path)
     không bao giờ là đứng riêng tạm: không ghi `cur`, không nâng lên, không tra kho. Path bị bỏ vì ngân sách không sinh
     lượt, không vào `cur`.
   - *Path lưới rỗng xin chỗ như `main`* (thêm ở fix4, do mô hình A.7 sinh ra): `draw_screened` gọi `room.admit(V, I)`
     cả khi lưới rỗng (`gpu/path.rs:481-559`; `indices == 0` chỉ bị loại **sau** phép nhận chỗ, `gpu/draw.rs:2077-2079`),
     nên lưới rỗng ở `main` tốn một phép nhận chỗ `12·V + 4·I + 32` (`V = 0`: 32 B) và bị bỏ, đếm `over_budget`, khi không
     vừa. Giá đứng riêng `8·V + 36` lớn hơn khi `V = 0` (36 > 32), nên nếu HEAD tính lưới rỗng như path đứng riêng thì ở
     ngân sách đúng 32 B HEAD bỏ cái `main` nhận (khác biệt đầu tiên sai chiều; đột biến `lone_empty` của A.7). Quy tắc:
     path có `I = 0` xin đúng `12·V + 4·I + 32` như `main` (không ghi gì, không sinh lượt, nên không có phân loại). Path
     vẽ được luôn có `V ≥ 3`, nên `8·V + 4·I + 36 < 12·V + 4·I + 32` với mọi path sinh lượt.
   - *So với `main` khi ngân sách thiếu* (viết lại ở fix4, review r4: `main` có đường **lùi** gradient về màu đặc, và bóng
     bị bỏ, khi thiếu ngân sách; bản trước chỉ xét path và hình). Khi hai cây đã ra **cùng quyết định** cho mọi primitive
     trước, trạng thái paint (gradient đã có trong lớp, byte buffer paint, số stop) giống nhau và chỗ đã nhận của HEAD
     không lớn hơn của `main` (path đứng riêng rẻ hơn, phần chuyển trả đúng phần chênh); phép nhận chỗ đơn điệu theo chỗ
     còn lại (gồm byte thả được theo thang), nên ở **quyết định khác nhau đầu tiên** HEAD luôn rộng hơn: vẽ cái `main`
     bỏ, giữ gradient mà `main` lùi về màu đặc, hay giữ bóng mà `main` bỏ. Sau khác biệt đó **cả hai chiều** đều có thể:
     HEAD đã tiêu thêm chỗ (path `main` bỏ, gradient `main` lùi, bóng `main` bỏ) nên một primitive sau có thể bị bỏ hay
     lùi ở HEAD dù `main` vẽ đủ; và gradient đã có trong lớp HEAD làm primitive sau cùng gradient rẻ hơn ở HEAD. Khi khác
     biệt đầu tiên là một hiệu ứng lùi (gradient, bóng), `main` có thể không bỏ primitive nào (offscreen `Ok`, chỉ
     `effects_skipped`) mà HEAD bỏ một primitive sau (offscreen `Err(Budget)`): ca `gradient_then_rect` của A.7 (path
     4 đỉnh, 6 chỉ số, gradient 4 stop 96 B, rồi một hình; ngân sách 190 B: `main` lùi gradient vì `104 + 96 > 190`, vẽ
     hình vì `104 + 64 ≤ 190`; HEAD giữ gradient vì `92 + 96 ≤ 190`, bỏ hình vì `188 + 64 > 190`); bóng cũng vậy (ca
     `shadow_then_rect`: path rồi một hình có một bóng rồi một hình, ngân sách 254 B, 6.2). Đây là I-F10 (d), hệ quả của
     cùng lựa chọn Q-F4 (giá đứng riêng thấp hơn). **Chủ dự án chọn Q-F10 = A (2026-12-21, 8.2)**: giữ hạch toán theo byte
     thực tế, không cộng chỗ ảo để mô phỏng `main`; chấp nhận hệ quả này, ghi rõ trong `SDK.md` và `RELEASE_NOTES.md` ở
     f3 (nội dung dòng ở 8.2). Mô hình A.7 kiểm dưới ngân sách ngẫu nhiên:
     khác biệt đầu tiên mà HEAD khắt khe hơn: 0 trên 769 list có khác biệt; có HEAD khắt khe hơn
     sau đó: 227 list; `main` không bỏ gì mà HEAD bỏ: 2 list, cả hai đều bắt đầu bằng một hiệu ứng lùi (chiều ngược,
     HEAD `Ok` mà `main` `Err(Budget)`: 175 list); khi hai cây cùng quyết định, lượt, lời gọi và byte HEAD bằng đúng công
     thức theo phân loại cuối. Bản trước có I-F10 (b) "primitive xen giữa bị bỏ ⇒ HEAD giữ hai lượt": nay primitive bị
     bỏ ở cả hai cây không sinh lượt ở cả hai, nên hai path gộp như `main`; mục đó bỏ.
   - *Phương án không chọn (lịch sử Q-F10): nhận chỗ tương đương `main`.* HEAD quyết mọi phép nhận chỗ trên `here +
     Σ(giá main − giá HEAD)` của các path đứng riêng đã ghi, để mọi quyết định bằng đúng `main`. Bị bác vì bỏ đúng hệ quả
     đã duyệt ở Q-F4 ("cùng ngân sách nay vẽ được nhiều path hơn") và làm `instance_bytes` lệch với cách tính ngân sách;
     chủ dự án chọn A. Không bảng kỳ vọng nào của kế hoạch còn dùng phương án này.
1. **Bố cục đỉnh mới (chỉ path đứng riêng, thường trú hay không)**, `gpu/path.rs`, `gpu/pipeline.rs`, `gpu/draw.rs`;
   **`gpu/path.wgsl` giữ nguyên từng byte** (`PathVertex` vẫn là `@location(0) ndc`, `@location(1) record`):
   - buffer 0, đỉnh 8 B: `ndc: Float32x2` ở `@location(0)`, stride 8, `step_mode: Vertex`. Hàm mới `write_ndc(mesh,
     offset_px, frame, out)` = đúng biểu thức `gpu/path.rs:1029-1032` (cùng thứ tự phép `f64`, cùng một lần `as f32`);
   - buffer 1, bản ghi 4 B: `record: Uint32` ở `@location(1)`, stride 4, `step_mode: Instance`; một `u32` mỗi path đứng
     riêng của lớp (từ đầu bản ghi trong buffer paint, như nay), tạo mỗi khung mỗi lớp có path đứng riêng;
   - chỉ số **thô** (chỉ số trong lưới, không cộng `base`): chép nguyên `mesh.indices` (`u32` LE) vào buffer chỉ số của lớp
     (dùng chung với chỉ số đã cộng gốc của đường cũ, khác khoảng);
   - vẽ: path đứng riêng thứ `k` của lớp một lời gọi `draw_indexed(first_index..first_index + I, base_vertex, k..k + 1)`
     (= một lượt `Path` đứng riêng). Thuộc tính instance đọc ở `first_instance + 0` = `k`, nên shader thấy đúng `record` như nay;
   - pipeline thứ hai cho bố cục này (cùng WGSL, cùng blend, cùng biến thể mẫu), tạo lười ở path đứng riêng đầu tiên, nên list
     không path không tạo thêm pipeline (I-F3).
   - Đã cân nhắc và **bác**: `@builtin(instance_index)` làm `record` (không cần buffer 1). Nó buộc sửa `gpu/path.wgsl`, nay đã
     là shader có sẵn, và trên D3D12 `SV_InstanceID` không gồm `StartInstanceLocation` nên wgpu phải mô phỏng; còn thuộc tính
     `step_mode: Instance` với `first_instance` khác 0 là đường gốc của mọi backend (theo hiểu biết của người viết; R-F1).
   - Đã cân nhắc và **bác**: vẽ cả lượt nhiều path thường trú bằng một lời gọi. Các lưới thường trú nằm ở buffer khác nhau
     (hay khoảng không liền nhau của một arena), còn bản ghi màu phải theo path; gộp được chỉ khi đổi shader (bảng bản ghi
     theo khe ổn định) hay `multi_draw_indexed_indirect` (không thuộc WebGPU Core). Ghi thành nợ, ngoài WP này.
   - Mọi tam giác vẫn vẽ theo đúng thứ tự cũ (thứ tự path, thứ tự chỉ số trong lưới), nên thứ tự trộn không đổi ⇒ ảnh
     giống từng byte (I-F1).
   - **Giới hạn buffer của lớp** (viết lại ở fix7, review r7 mục 1; bản trước chỉ nêu cận `i32` và trích lệch một
     dòng). Mã hiện có (8.4 hàng 25–27): `LayerRoom::exceeds_limits` (`gpu/draw.rs:242-254`), gọi đầu `fits`/`admit`
     (`:258-263`, `:265-284`), **trước** phép nhận chỗ, loại path khi `v12 + 12·V > L`, `idx + 4·I > L` hay
     `v12/12 + V > u32::MAX` (`v12`, `idx` = byte đã ghi của buffer đỉnh và chỉ số path của lớp; `L` =
     `path_buffer_limit`, `:2130-2138`: `max_buffer_size` của device, test hạ qua `Gpu::set_path_buffer_limit`,
     `gpu/context.rs:985`). Path bị loại đếm `paths_dropped` và chỗ của lớp (`drop_mark`), **không** `over_budget`, không
     thả gì (`:2066-2070`; test `a_path_over_the_buffer_limit_releases_nothing`, `offscreen/path_tests.rs:861`;
     `SDK.md:341`: hiếm, `render` vẫn `Ok`). Quy tắc của HEAD, theo nguyên tắc Q-F10 = A (tính theo byte **thực** của bố
     cục mới, không mô phỏng `main`): cùng chỗ (trước phép nhận chỗ, cả với lưới rỗng), cùng kết cục và bộ đếm, nhưng
     kiểm **đúng các buffer path sẽ ghi**, theo cùng phân loại tạm với phép nhận chỗ (mục 0):
     - đứng riêng tạm không thường trú: `v8 + 8·V ≤ L`, `idx + 4·I ≤ L`, `inst + 4 ≤ L` (`v8`, `inst` = byte đã ghi của
       buffer đỉnh 8 B và buffer bản ghi của lớp) và `v8/8 + V ≤ i32::MAX` (`base_vertex` là `i32`);
     - đứng riêng tạm thường trú: `inst + 4 ≤ L`; buffer của mục kho là buffer riêng, nên phép nâng lên (mục 2) thêm điều
       kiện `8·V ≤ L` và `4·I ≤ L`, không thì từ chối nâng lên (path đi đường không thường trú, kiểm như trên);
     - gộp vào lượt đã nhiều path, và lưới rỗng: như `main` trên `v12` (`v12 + 12·V`, `idx + 4·I`, `v12/12 + V ≤
       u32::MAX`);
     - gộp vào lượt có đúng một path (chuyển, mục 0): **một** phép kiểm trên trạng thái sau chuyển: `v12 + 12·(V' + V) ≤
       L`, `idx − r' + 4·(I' + I) ≤ L` (`r'` = `4·I'` chỉ số thô của path trước khi nó không thường trú, 0 khi thường trú),
       `v12/12 + V' + V ≤ u32::MAX` và (fix9, review r9 chặn) bộ đếm chỉ số sau chuyển `(idx − r')/4 + I' + I ≤
       u32::MAX` (mục "Bộ đếm" dưới; `v8`, `inst` chỉ giảm). Vượt ⇒ path mới bị loại vì giới hạn như `main`, path
       trước vẫn đứng riêng (không cắt đuôi).
     Hệ quả (thay đổi hành vi, cùng lớp với I-F10 (a), (d); I-F10 (e)): khi hai cây đã cùng quyết định cho mọi
     primitive trước, buffer của HEAD không lớn hơn của `main` (`v12` của HEAD thiếu đúng phần của path đứng riêng, `v8`
     = `8·ΣV` ≤ `12·ΣV`, `idx` không lớn hơn (path thường trú không ghi chỉ số vào lớp), `inst` = 4 B mỗi path đứng riêng
     < 36 B đỉnh tối thiểu của nó ở `main`), nên ở
     khác biệt đầu tiên HEAD rộng hơn: vẽ path mà `main` loại vì giới hạn. Ví dụ review r7: `V` = 4, `I` = 6, `L` = 40 B:
     `main` cần 48 B buffer đỉnh nên loại (`paths_dropped` 1), HEAD cần 32 B (`v8`), 24 B, 4 B nên vẽ, dù ngân sách đủ ở cả
     hai. Sau khác biệt đó cả hai chiều đều có thể (HEAD đã ghi thêm nên path sau có thể bị loại ở HEAD mà `main` vẽ).
     **Ngoại lệ duy nhất** ở khác biệt đầu tiên: cận `i32::MAX` của `v8` chặt hơn cận `u32::MAX` của `main`; HEAD chỉ
     khắt khe hơn khi `main` nhận một lớp có hơn `i32::MAX` đỉnh, tức `L` ≥ `12·2^31` B = 24 GiB (ca `lone_i32` của A.7).
     Người dùng thấy được (path trước đây bị bỏ nay vẽ, `paths_dropped` đổi), nên ghi `SDK.md`/`RELEASE_NOTES.md` ở f3
     (8.2, Q-F10, mục tài liệu). Mô hình A.7 kiểm ca biên cho từng bố cục (`lone` 31/32 B và ví dụ 40 B, `main` 47/48 B;
     `lone_resident` 31/32 B; chuyển hai path `convert`, `convert_resident` 95/96 B: cả hai cây loại path thứ hai ở 95 B;
     ba path 143/144 B) và cùng 3.000 list với `L` ngẫu nhiên; đột biến `no_buffer_limit` (bỏ kiểm) và
     `limit_skips_conversion` (phép chuyển chỉ kiểm phần của path mới) đỏ (ghi vượt `L`). Test f3
     `buffer_limits_follow_the_new_layout` (I-F10 (e)), PF-29.
   - **Bộ đếm của `BatchPlan` và chỉ số `u32`** (fix8, review r8 mục 4; mã đọc bằng Strix ở `c411adf`, 8.4 hàng 28–29): `BatchPlan.path_indices: u32` (`gpu/batch.rs:49`), `push` đặt `first = *total` rồi `*total += count` không kiểm (`:71-72`), `place_path` đẩy `indices as u32` (`gpu/draw.rs:2120`), `encode_pass` vẽ `batch.first..batch.first + batch.count` (`:1402`). Nếu path thường trú vẫn đi qua `push` như hôm nay thì bộ đếm cộng cả chỉ số không nằm trong buffer chung của lớp: H3 thường trú (61.206 chỉ số) vẽ 70.173 lần trong một lớp: cộng mọi lượt vào bộ đếm `u32` như `push` hôm nay cho 4.295.008.638 > `u32::MAX` (debug: panic tràn; release: quấn, `first` sai, vẽ sai khoảng), dù mọi buffer đều nhỏ.
     Quy tắc của HEAD:
     - **tách bộ đếm vật lý khỏi lượt**: `path_indices` chỉ đếm chỉ số ghi vào buffer chỉ số chung của lớp (lượt nhiều
       path, chỉ số thô của path đứng riêng không thường trú), đúng bằng `idx/4`; lượt của path đứng riêng thường trú mang
       `first` = 0, `count` = `I` (vẽ `0..I` trong buffer riêng của mục kho, theo `PathDraw`, mục 2) và **không** cộng vào
       bộ đếm. Khi path bị chuyển (mục 0), `first` của lượt nhiều path đặt lại theo bộ đếm sau khi cắt đuôi. Không có bộ
       đếm logic nào cộng mọi lượt; nếu sau này cần (thống kê), nó là `u64` cộng `saturating_add`, không dùng làm chỉ số;
     - **chặn trước phép nhận chỗ**, cùng chỗ và cùng kết cục với giới hạn buffer ở trên (`exceeds_limits`; loại path,
       `paths_dropped`, `drop_mark`, không `over_budget`, không thả gì, `render` `Ok`), tính bằng `u64` (`saturating_add`)
       trên **trạng thái sau thao tác** của bố cục mới (sửa ở fix9, review r9 chặn: quy tắc fix8 `idx/4 + I` bỏ sót chỉ số
       của path thường trú khi nó bị chuyển: hai path cùng clip, path đầu thường trú, mỗi path 2^31 chỉ số ⇒ buffer chung
       nhận 4.294.967.296 chỉ số mà không path nào bị loại). Gọi `C` = bộ đếm (`= idx/4`), `K` = `inst/4`:
       - đứng riêng tạm không thường trú: `C + I ≤ u32::MAX`, `K + 1 ≤ u32::MAX` (chỉ số instance `k`);
       - đứng riêng tạm thường trú: `K + 1 ≤ u32::MAX` (không cộng `C`); phép nâng lên thêm `I ≤ u32::MAX`;
       - gộp vào lượt đã nhiều path: `C + I ≤ u32::MAX` (`main` không có phép này, `:242-254`);
       - chuyển (gộp vào lượt có đúng một path, mục 0): `C − r'/4 + I' + I ≤ u32::MAX`: chỉ số thô của path trước rời bộ
         đếm khi cắt đuôi, rồi cả `I'` (kể cả khi path trước thường trú: chỉ số của nó **vào** buffer chung lúc chuyển)
         và `I` vào; vượt ⇒ path mới bị loại như mọi giới hạn khác, path trước vẫn đứng riêng (thường trú thì vẫn vẽ từ
         mục, bộ đếm không đổi). Không có hành vi mới quan sát được: cùng kết cục đã duyệt của giới hạn buffer, và chỉ
         xảy ra khi `L` ≥ 16 GiB, nơi `main` vốn tràn;
       - lưới rỗng: không ghi chỉ số, không phép kiểm bộ đếm;
     - `push` dùng `checked_add` trên bộ đếm: `None` là lỗi lập trình (đã chặn ở trên): `debug_assert!` và release giữ
       `saturating_add` (không quấn); `first + count` ở `encode_pass` không tràn vì `first + count ≤` bộ đếm.
     Vì `idx + 4·I ≤ L`, phép chặn chỉ số chỉ có thể bắt khi `L` ≥ 16 GiB, đúng chỗ `main` vốn đã tràn (`*total += count`
     không kiểm): đó là lỗi có sẵn, HEAD sửa, không phải hành vi đã duyệt. A.7 ca `r8`: 70.173 path vẽ, bộ đếm vật lý 0, bộ đếm instance 70.173, không tràn; byte khung 2.526.228 B, buffer chỉ số bản ghi 280.692 B.
     Fix9 (review r9 mục 2): bộ đếm là trạng thái của **chính** mô hình nhận chỗ `Fix3Layer` của A.7 (`counter`, cộng ở
     mọi chỗ ghi chỉ số, kể cả phép chuyển), không còn mô hình riêng `batch_counters`. Ca giới hạn thật (L không chạm):
     `index_u32` (hai path đứng riêng không thường trú 2^31 chỉ số xen hình chữ nhật): path thứ hai bị loại;
     `index_u32_edge` (tổng đúng `u32::MAX`) nhận cả hai; `convert_u32` (ca review r9: path thường trú 2^31 rồi path cùng
     clip 2^31) và `convert_u32_lone` (path đầu không thường trú): path thứ hai bị loại ở phép chuyển, bộ đếm 0 / 2^31;
     `convert_u32_edge` (2^31 rồi 2^31 − 1) chuyển, bộ đếm đúng `u32::MAX`. Đột biến `resident_counts_indices` (như
     `push` hôm nay) tràn ở path 70.173 của ca `r8`, `no_count_check` (bỏ chặn) tràn ở path 2 của `index_u32` và
     `convert_u32`, `fix8_count_rule` (quy tắc fix8) tràn ở path 2 của `convert_u32` (bộ đếm 2^32); `--check` đòi cả ba.
     **Phép kiểm mọi giới hạn số học** (fix9, lớp lỗi lặp r8 → r9: giới hạn chỉ được kiểm ở đường mô hình đã nghĩ tới):
     (a) mọi giới hạn là tham số của mô hình (`Limits`: byte mỗi buffer, cận `u32` của chỉ số đỉnh, của bộ đếm, của
     chỉ số instance, cận `i32` của `base_vertex`); A.7 chạy cùng mô hình với cận nhỏ (cận `u32` 15, bản ghi 3, `i32` 7,
     L ∈ {∞, 8, 36, 48, 96} B), vét cạn mọi list ≤ 4 primitive trên bảng chữ chín ký tự (path đứng riêng, thường trú,
     cùng / khác clip, mục không vừa giới hạn, lưới rỗng, hình chữ nhật): mọi đường (đứng riêng, thường trú, gộp,
     chuyển, lưới rỗng, nâng lên bị từ chối) chạm biên; và 3.000 list ngẫu nhiên với L và cận đếm ngẫu nhiên theo quan hệ
     thật (ba cận `u32` bằng nhau, `i32` bằng nửa); (b) bất biến kiểm sau MỖI primitive bằng oracle độc lập
     (`LimitOracle`), tính từ sự kiện thô (path đã ghi: clip, `V`, `I`, có vẽ từ mục kho; primitive khác: loại, clip):
     tự dựng lượt và phân loại cuối, kiểm byte mỗi buffer ≤ L, chỉ số đỉnh, `base_vertex + V`, số chỉ số của buffer chung
     (= bộ đếm phải có, so với `counter` của mô hình), số bản ghi và cỡ mỗi mục kho dùng; (c) đột biến theo đường (mỗi
     đột biến bỏ mọi phép kiểm giới hạn của đúng một đường): `skip_lone`, `skip_resident`, `skip_merge`, `skip_convert`,
     `skip_promote`, cùng `no_buffer_limit`, `limit_skips_conversion`, ba đột biến bộ đếm: phép vét cạn cận nhỏ bắt mỗi
     cái ở phản ví dụ ngắn nhất (A.7); (d) ca review r9 thu nhỏ (cận đếm 15: path thường trú `I` = 9 rồi path cùng clip
     `I` = 9): path thứ hai bị loại ở phép chuyển; quy tắc fix8 tràn (bộ đếm 18); biên 6 + 9 = 15 nhận. Test CPU (không
     GPU) `path_counters_stay_within_u32`: ở f3 ca `index_u32`, `index_u32_edge`, `convert_u32_lone` (dựng `BatchPlan`
     và `LayerRoom`: path thứ hai bị loại với `paths_dropped` 1, `render` `Ok`; tổng đúng `u32::MAX` nhận), f4 (có kho)
     thêm ca `r8` (không tràn, `first` của lượt thường trú 0, bộ đếm vật lý 0), `convert_u32` và `convert_u32_edge`
     (path đầu thường trú bị chuyển); PF-29 mở rộng.
   - **Lớp chỉ có path thường trú** (fix8, review r8 mục 5). Mã hiện có dùng "buffer chỉ số path của lớp rỗng" thay cho
     "lớp không có lượt path" ở nhiều chỗ (rà bằng Strix `refs path_indices`, `has_path`, `probe_add_path`, 8.4 hàng
     29–30): `probe_add_path` trả `answer: !build.path_indices.is_empty()` (`gpu/draw.rs:356`); `BatchPlan::has_path`
     = `path_indices > 0` (`gpu/batch.rs:54-56`), dùng ở `gpu/draw.rs:698`, `:704-706` để chọn số mẫu
     (`requested_samples`, `gpu/samples.rs:14-16`: `Msaa::Auto` mà không có path ⇒ 1 mẫu); `encode_pass` tạo pipeline path
     khi `!path_indices.is_empty()` (`:1313`) và chỉ dựng `path_buffers` khi buffer chỉ số không rỗng (`:1370`), nhánh
     `BatchKind::Path` cần `Some((vertices, indices))` (`:1462-1471`); `LayerBuild::used` (`:201-210`), `BuiltLayer::used`
     (`:446-455`), `instance_bytes` (`:1306-1307`) và `exceeds_limits` (`:242-254`) đọc độ dài buffer. Lớp chỉ có path
     đứng riêng thường trú có buffer chỉ số chung **rỗng** (H2, H3, H4 từ khung 3), nên nếu giữ các điều kiện này: probe
     trả sai, `Msaa::Auto` chọn 1 mẫu thay vì số mẫu của path (ảnh khác `main`, vi phạm I-F1), pipeline không được tạo,
     lượt bị bỏ qua. Quy tắc của HEAD: "lớp có path" = có ít nhất một lượt `Path` (`BatchPlan` giữ cờ hay số lượt path,
     không suy từ bộ đếm chỉ số; `has_path` đổi định nghĩa, `probe_add_path` trả `build.plan.has_path()`); pipeline và
     buffer tạo theo **từng loại** lượt có mặt (pipeline 12 B khi có lượt nhiều path, pipeline mới khi có path đứng riêng;
     buffer đỉnh/chỉ số chung chỉ khi không rỗng; buffer chỉ số bản ghi khi có path đứng riêng); nhánh vẽ đọc `PathDraw`
     của lượt (buffer chung hay buffer của mục kho), không đọc `path_buffers` chung. Byte và giới hạn vẫn theo độ dài
     buffer (đúng nghĩa của chúng). Test f4: `a_layer_of_only_resident_paths_draws_like_main` (H2 ba khung với
     `Msaa::Auto`: khung 3 số mẫu như `main`, ảnh bằng `main` từng byte, Δ`buffers_created` 1, `probe_add_path` trả
     `true`) và `has_path_counts_resident_lone_paths` (CPU: `BatchPlan` có một lượt thường trú, bộ đếm 0 ⇒ `has_path`).
1'. **Lượt nhiều path: như `main`.** `write_mesh` (stride 12, `record` theo đỉnh, chỉ số cộng `base`), một `draw_indexed`
   mỗi lượt, byte khung `12·V + 4·I + 32`; không thường trú. `write_mesh` vẫn là mã sản phẩm và là oracle bit của `write_ndc`.
2. **Kho lưới thường trú** `gpu/path_store.rs` (mới, `pub(crate)`), chỉ nhận path đứng riêng:
   - `ResidentKey { mesh: PathKey, offset_bits: [u64; 2], frame: FrameCoords }`, `FrameCoords { size: (u32, u32), origin:
     (i32, i32) }` (`origin` = (0, 0) tới khi WP-LAYER cắm gốc lớp; C-F7). `offset_bits` = bit `f64` của `offset_pixels`
     (đã làm tròn 1/256 px, nên cùng dịch ⇔ cùng bit).
   - `Resident { vertices: wgpu::Buffer, indices: wgpu::Buffer, index_count: u32, bytes: u64, last_used: u64 }`; byte =
     `8·V + 4·I` đúng bằng cỡ hai buffer.
   - **Nâng lên khi ổn định**: một bộ khoá được nâng lên kho ở lần dùng thứ hai **liên tiếp** (khung `k` và `k + 1`, cùng
     `ResidentKey`). Path cuộn (dịch đổi mỗi khung) không bao giờ được nâng, nên không cấp phát GPU mỗi khung; nó đi đường
     không thường trú (bố cục 8 B) với chi phí ≤ hôm nay (A.2: 0,806–0,837× byte).
   - **Lịch sử nâng lên (trên CPU)**: hai thế hệ `prev`, `cur: HashSet<ResidentKey>`. Trong một khung, mỗi lần gặp path
     đứng riêng có đúng một trong bốn kết cục (sửa review r6 mục 1: bản trước ghi khoá vào `cur` **trước** phép nhận chỗ,
     nên path bị bỏ vì ngân sách vẫn thành ứng viên khung sau): (i) **thường trú**: dùng mục kho, không ghi `cur`;
     (ii) **nâng lên**: khoá có trong `prev`, phép nâng lên thành công (I-F4 (b)), không ghi `cur`; (iii) **vẽ không
     thường trú**: phép nhận chỗ (thang, `8·V + 4·I + 36`) **thành công**, path sinh lượt ⇒ ghi khoá vào `cur` (sau đó
     bị chuyển sang lượt nhiều path thì khoá rời `cur` ở phép chuyển; ở (i), (ii) bị chuyển thì mục bị thả: mục 0);
     (iv) **bị bỏ**: phép nhận chỗ thất bại (`paths_dropped`, `over_budget`) hay path bị loại vì giới hạn buffer (mục 1;
     `paths_dropped`, không `over_budget`), không sinh lượt ⇒ **không** ghi `cur`, nên
     không là ứng viên ở khung sau (tập: một khoá vẽ nhiều lần trong một khung ghi một lần). Ứng viên nâng lên mà phép
     nâng lên bị từ chối (trần hay ngân sách) đi tiếp như path chưa có trong `prev`: (iii) hay (iv). `prev` là `cur` của
     khung đã submit gần nhất. Path đứng riêng không thường trú có khoá trong `prev` là ứng viên nâng lên (theo trần và ngân
     sách, I-F4 (b)). Cuối mỗi khung **đã submit**: `prev ← cur`, `cur` xoá rỗng (đổi chỗ, giữ dung lượng). Hệ quả:
     - dùng lặp trong cùng khung không nâng trong khung đó (cần khung `k` và `k + 1`);
     - bỏ qua một khung (khoá có ở `k`, vắng ở `k + 1`, có lại ở `k + 2`) không nâng ở `k + 2`; nâng ở `k + 3` nếu có ở cả
       `k + 2` và `k + 3`;
     - path mới liên tục (mỗi khung khoá khác) không bao giờ nâng, và lịch sử không lớn dần;
     - path bị bỏ ở khung `k` (ngân sách 0 B hay thiếu 1 B) không nâng ở `k + 1` dù vẽ được ở `k + 1`; nâng ở `k + 2` nếu
       vẽ được ở cả `k + 1` và `k + 2` (test `a_rejected_path_is_not_a_promotion_candidate`, I-F12 (a)).
     Trần: `cur` giữ tối đa `MAX_PROMOTION_CANDIDATES` = 4.096 khoá; khoá sau đó (theo thứ tự list) không ghi, nên không
     nâng ở khung sau (tất định); khoá đã có trong `cur` vẽ lại thì không tính thêm. Mô hình A.6 kiểm trần bằng trần
     tham số hoá 2 trên ba khoá (lịch sử và oracle cùng trần; đột biến `no_candidate_cap` đỏ; fix7, review r7 mục 4); các
     phần khác của A.6 có ≤ 8 khoá mỗi thế hệ nên không chạm trần 4.096. Cỡ `ResidentKey` là 72 B (`PathKey` 40 B ở `gpu/path.rs:79-84`, `offset_bits` 16 B,
     `FrameCoords` 16 B; ước, kiểm bằng `size_of` ở f4), nên lịch sử ≤ 2 × 4.096 × 72 B = 589.824 B (0,56 MiB; A.5) cộng
     phần bảng băm; byte này là CPU, không tính vào `max_cpu_bytes` (như Q-P9) và không báo trong sổ `macon.path_gpu` (sổ đó chỉ báo
     byte GPU); số khoá của hai thế hệ đọc qua móc chỉ test. Xoá cả hai thế hệ khi: áp lực `Low`/`Hidden`, mất device, đổi
     sổ (`attach_memory`). Lần vẽ bị bỏ trước submit không đổi thế hệ (mục vòng đời dưới). Bất biến I-F12 (a).
   - **Tra kho sau cache CPU.** Path đứng riêng (tạm) vẫn tra cache lưới CPU như nay (`draw_screened`: công tessellation,
     hoãn, cùng thứ tự với `main`), rồi mới tra kho bằng `ResidentKey`. Lý do: công, hoãn và Δ`Diagnostics` của khung giống
     `main` (I-F1), và lưới CPU (ghim trong khung, WP-PATH 3.4) luôn có để chuyển path sang mã hoá nhiều path khi gộp (mục 0).
   - **Tạo** (nâng lên): `create_buffer_init` một lần (đếm `buffers_created`, `bytes_uploaded` ở khung nâng lên). Byte của
     mục tính vào kho và `gpu_bytes_held` (Q-F1) từ lúc tạo. `last_submit` của mục mới = `submitted + 1`: lệnh tải lên của
     `create_buffer_init` đi cùng submit kế của queue (theo hiểu biết của người viết về "pending writes" của wgpu; chưa kiểm
     ở 31.0.1, 8.3), nên trước mốc đó mục không trả ngay được; cách này bảo thủ cả khi wgpu giải phóng sớm hơn.
   - **Ghim và chỗ trong trần.** Mục dùng ở lần thử đang vẽ (tập ghim, xoá ở submit hay khi lần thử bị bỏ) không bị thu
     hồi. Phép nâng lên một mục `b` byte kiểm **theo thứ tự** (sửa review r6 mục 5): (1) **trần**: `byte kho + b >
     PATH_GPU_BYTES` (8 MiB: trần nội bộ ban đầu, Q-F1 và Q-F8; chốt bằng số f7) thì trước hết thu hồi tự nguyện mục rảnh
     trả ngay được theo LRU (quy tắc dưới) tới khi vừa; vẫn không vừa thì từ chối; (2) **ngân sách**: phép nhận chỗ
     `b + 36` (khung) vừa chỗ còn lại của ngân sách **mà không thả thêm gì** (không ô pool, không mục kho, không `R`);
     không vừa thì từ chối. Phép kiểm (2) là `Accounting::fits(held, used_here, Demand { gpu: b, instance: 36 })`
     (`resource/mod.rs:386-389`, đọc bằng Strix ở `c1f5059`; sửa ở fix10, review r10 mục 2, bản trước chỉ nêu phía GPU):
     **cả hai** phía, `cpu_ok` (`reserved_cpu + pending_instance + used_here + 36 ≤ max_cpu_bytes`, `:404`; lưới `b` là
     buffer GPU, không tốn CPU) **và** GPU (`reserved_gpu + held + instance + b + 36 ≤ max_gpu_bytes`, `:399-403`, `:388`).
     **Dùng mục có sẵn** (sửa ở fix10, review r10 mục 1, chặn: bản trước từ chối ngay khi 36 B chưa vừa): (a) ghim mục
     **trước**; (b) phép nhận chỗ thường 36 B instance qua thang của mục "Sổ và ngân sách" (ô rảnh của pool, mục kho
     rảnh trả ngay được **khác**, `R`), như mọi primitive; (c) thang không đủ ⇒ path bị bỏ (`over_budget`), bỏ ghim vừa
     thêm; thu hồi đã làm không hoàn tác. Trình tự từng bước của nâng lên, dùng mục, phép nhận chỗ, thả mục, chờ GPU:
     bảng 4.1. Thu hồi ở (1) là ngoại lệ nội bộ duy nhất của "không thả gì" (I-F4 (b)): nó chỉ thả mục kho
     rảnh, giảm byte giữ nên không làm (2) khó hơn, và là quyết định thật: (2) từ chối thì mục đã thu hồi **không** được
     khôi phục (mô hình A.6 đếm ca này: `evict_then_refused`). Bị từ chối ⇒ path đi đường không thường trú (kết cục (iii)
     hay (iv) ở trên). Vậy byte kho ≤ trần sau **mọi** thao tác (I-F4 (a)): không có đợt "thu hồi LRU sau submit", kho
     không vượt trần tạm thời. `last_used` của mục ghi ở submit (mục mới: `submitted + 1`).
   - **Mốc submit và mốc xong.** Kho đếm `submitted: u64` (tăng 1 mỗi lần bộ vẽ submit một khung) và `completed: u64` (chỉ
     số submit lớn nhất kho đã biết GPU xong). Mỗi mục có `last_submit` = chỉ số submit gần nhất có lệnh tham chiếu nó (mục
     mới: `submitted + 1`, ở trên). `completed` tiến ở:
     (i) offscreen: chỉ ở lần chờ GPU **đã xảy ra và thành công** ⇒ `completed ← submitted` (sửa review r5: bản trước
     coi mọi lời gọi `reclaim_textures` là đã chờ). Hai chỗ: (i-a) `render` trả `Ok`: `read_back` đã
     `poll(wait_indefinitely)` thành công (`offscreen.rs:885-889`; lỗi poll ⇒ `Err`, `:889`), và kho đặt mốc cùng chỗ
     `textures.gpu_idle()` (`offscreen.rs:522-524`, chỉ khi `result.is_ok()`); (i-b) `reclaim_textures` trả `Ok(true)`
     ở thang ngân sách của đích (`offscreen.rs:761`). Hành vi hiện có của `Gpu::reclaim_textures` (`gpu/context.rs:789-791`)
     → `TextureStore::reclaim` (`gpu/textures.rs:239-251`): `pending_release() == 0` ⇒ trả `Ok(false)` **ngay**
     (`:244-245`), **trước** `check_health` (`:247`) và `wait_idle` (`:248`), tức không chờ GPU; có byte chờ trả ⇒
     `wait_idle` (`queue.submit([])` rồi `poll(Wait)` có hạn, `:608-620`) thành công ⇒ `gpu_idle` (`:249`) ⇒ `Ok(true)`;
     mất device hay hết hạn ⇒ `Err`, không đổi gì. Vậy `Ok(true)` ⇔ `wait_idle` đã trả `Ok`; kho chỉ đặt mốc ở `Ok(true)`,
     không đặt ở `Ok(false)` hay `Err` (đột biến PF-26 = mô hình A.6 `mark_on_ok_false`; test
     `reclaim_without_pending_textures_keeps_completion`, I-F12 (b)). Các lần chờ khác của kho texture
     (`make_room_for_upload`, `gpu/textures.rs:587-599`, gọi trong `create`/`update`; `reclaim` bên trong `create`,
     `:204-206`, bỏ giá trị trả về) không tới được `Gpu` và **không** là mốc của kho (bảo thủ: byte chỉ tính lâu hơn);
     (ii) cửa sổ (không có lần chờ nào; Q-F1 cấm đợi GPU trên đường cửa sổ). Sửa review r3: mốc phải tiến **độc lập** với GPU
     timing và với byte chờ trả. Quy tắc: từ khi kho được tạo (lười), sau **mọi** submit `s` của bộ vẽ cửa sổ, đăng ký
     `Queue::on_submitted_work_done` với `s` (callback chỉ làm `AtomicU64::fetch_max(s)`, đúng cả khi callback tới không theo
     thứ tự); đầu **mọi** lần vẽ của cửa sổ mà kho có ít nhất một mục (sống hay chờ trả), kho gọi
     `device.poll(PollType::Poll)` đúng một lần (không chờ), rồi đọc nguyên tử vào `completed` và trả các đợt chờ đã tới mốc.
     Lệnh `poll` này là của kho, không dựa vào `FrameTimer`: `FrameTimer::harvest` bỏ `poll` khi không có bộ đo đang chờ
     (`gpu/frame_timer.rs:308-314`), và tắt GPU timing thì không có bộ đo nào. Byte chờ trả cũng không phải điều kiện: thu
     hồi tự nguyện và bước (2) của phép nhận chỗ chỉ dùng mục `last_submit ≤ completed`, nên kho chỉ có mục sống vẫn cần mốc
     tiến. `poll(Poll)` hai lần trong một khung (kho và `FrameTimer`) vô hại. Quy tắc "không `Wait`" của
     `gpu/frame_timer.rs:438-460` vẫn giữ, f4 thêm `path_store.rs` vào danh sách tệp của test đó;
     (iii) mất device ⇒ `completed ← submitted`, và kho thả hết (mục "Mất device" dưới).
     Hành vi `on_submitted_work_done` của wgpu 31.0.1 (callback gọi trong `poll(Poll)` hay cả trong `submit`; có cần `poll`
     không; WebGPU) **chưa xác minh**. Cách kiểm: test GPU thật ở **f3** (cổng riêng, trước khi f4 dựa vào nó)
     `submitted_work_done_advances_completion`: submit, đăng ký callback, rồi chỉ `poll(Poll)` lặp có giới hạn (không `Wait`)
     ⇒ `completed` = chỉ số submit; in tên adapter; chạy trên home1 (llvmpipe), CI lavapipe và WARP. Test của đường cửa sổ ở
     f4: `completion_advances_without_gpu_timing_or_pending_bytes` (I-F12 (e)). Lùi nếu không dùng được: ở cửa sổ
     `completed` chỉ tiến ở (iii) (cửa sổ không gọi `reclaim_textures`: nơi gọi duy nhất là `offscreen.rs:761`; sửa ở
     fix5, bản trước ghi "hay lần chờ có sẵn (`TextureStore::reclaim`)"), kho ngừng nâng khi byte kho chạm
     `PATH_GPU_BYTES` (an toàn, mất lợi ích) và báo PM.
   - **Thu hồi là quyết định thật** (sửa review r3, quyết định PM: bỏ cơ chế "thu hồi tạm + hoàn tác" của bản r3, vốn trả
     byte mà vẫn giữ `wgpu::Buffer` tới commit, nên kho đầy 8 MiB thu hồi tạm 4 MiB rồi nâng thêm 4 MiB thì GPU giữ 12 MiB khi
     sổ báo 8 MiB, trái I-F2, I-F4 và ADR 0015). Hai loại thả:
     - **thu hồi tự nguyện** (LRU lấy chỗ trong trần, bước (2) của phép nhận chỗ, ngân sách giảm I-F4 (c)): chỉ mục **rảnh**
       (không ghim) có `last_submit ≤ completed` (GPU đã xong mọi lệnh tham chiếu nó). Tách mục khỏi bảng tra, **drop
       `wgpu::Buffer` ngay và trả byte ngay** khỏi byte kho, sổ `macon.path_gpu` và `gpu_bytes_held`. Mục còn bay trong GPU
       (`last_submit > completed`) **không** thu hồi tự nguyện được: vẫn sống và tính vào trần tới khi GPU xong (Q-P5,
       ADR 0015);
     - **thả bắt buộc** (áp lực `Low`/`Hidden`, lỗi scope): mục rời bảng và buffer bị drop ngay, kể cả mục còn
       bay; byte của mục còn bay vào **chờ trả** theo **đợt** gắn chỉ số `last_submit` (wgpu tự giữ bộ nhớ tới khi GPU xong,
       như texture đã huỷ của ứng dụng: sổ texture giữ byte tới lần GPU rảnh kế, `gpu/textures.rs:341-365`, `:397-409`),
       vẫn tính vào byte kho, sổ và
       `gpu_bytes_held`; đợt `s` trả khi `completed ≥ s`, không đợt nào trả sớm hơn. Mục GPU đã xong thì trả ngay;
     - **mất device** (sửa review r4): không phải thả theo đợt. Device mất huỷ mọi tài nguyên của nó và không lệnh nào còn
       bay, nên kho drop **mọi** mục sống, **kể cả** mục tạo ở lần thử chưa submit (`last_submit = submitted + 1`, vd. nâng
       lên rồi lần thử bị bỏ), và xoá **mọi** đợt chờ trả; byte kho, sổ `macon.path_gpu` và phần của kho trong
       `gpu_bytes_held` về 0 ngay. Bản trước chỉ đặt `completed ← submitted` rồi thả bắt buộc, nên mục chưa submit vào đợt
       `submitted + 1` của device đã mất và giữ byte trong sổ (A.6: chuỗi nâng lên → lần thử bị bỏ → mất device để lại
       4.194.304 B chờ trả khi kho đã rỗng). Chỗ làm: đường lần thử trên device đã mất (`OffscreenRenderer::lost_attempt`,
       `offscreen.rs:536`, đã giữ khoá GPU, cùng chỗ thả `R` qua `Gpu::scene_events`; cửa sổ: cùng chỗ bộ vẽ cửa sổ phát
       hiện mất device), lần đầu kho thấy `Gpu::check_device` báo mất; lần thử đang dở bị bỏ, không submit. Drop
       `wgpu::Buffer` của device đã mất chỉ là thả handle (như `R` và texture ở cùng đường).
     Kho không giữ `wgpu::Buffer` ở nơi nào ngoài bảng tra (không có danh sách chờ hoàn tác). **Handle ngoài bảng tra**
     (fix9, review r9 mục 3: bản trước nói "chỉ trong bảng tra" mà 8.3 lại để `PathDraw` giữ handle): bản sao handle
     (`wgpu::Buffer` đếm tham chiếu, 8.3) chỉ nằm trong `PathDraw` của lần thử đang dựng, từ `place_path` tới hết
     `encode_pass`. Mã hiện có (đọc bằng Strix ở `adc6196`): `draw_frame` dựng lớp (`gpu/draw.rs:598-599`,
     `build_layer` `:1208-1253` chuyển `LayerBuild` thành `BuiltLayer`), rồi `encode_plan(.., built, children, ..)`
     (`:649`) chuyển quyền sở hữu cho `encode_pass` (`:1262-1282` tách `BuiltLayer`), nên mọi `PathDraw` drop khi
     `encode_pass` trả, trước submit; lệnh đã ghi do wgpu tự giữ (đợt chờ trả). Quy tắc thứ tự: **mọi handle ngoài bảng
     tra của một mục drop TRƯỚC khi kho trả byte của mục đó** (trả ngay hay vào đợt): (i) phép chuyển (mục 0) cắt
     `PathDraw` của path trước rồi mới thả mục; (ii) thu hồi tự nguyện, thang ngân sách, trần chỉ lấy mục không ghim, mà
     mục có `PathDraw` trong lần thử là ghim; (iii) áp lực, đổi sổ chỉ ngoài lần thử, lỗi scope sau submit (`encode_pass`
     đã trả); (iv) mất device giữa lần thử: bỏ lần thử (drop lớp đã dựng) trước khi kho thả mục. Kiểm: f4
     `path_draw_handles_drop_before_store_bytes` (bộ đếm `cfg(test)` handle cho mượn của kho: tăng khi `place_path` lấy
     handle, giảm khi `PathDraw` drop; `debug_assert!` bộ đếm của mục = 0 ở mọi đường trả byte; ca: chuyển một path thường
     trú mà GPU đã xong, nên byte trả ngay, và mất device giữa lần thử có path thường trú); mô hình A.6: thả mục khi
     còn `PathDraw` giữ handle là vi phạm, đột biến `release_before_cut`, `loss_releases_before_abandon` đỏ (bảng (C)).
     Vậy **bất biến sổ**: sau mọi
     thao tác, kể cả giữa lần thử, byte sổ = Σ cỡ buffer kho đang giữ + Σ byte các đợt chờ trả ≤ `PATH_GPU_BYTES` (I-F2,
     I-F4 (a)), và không byte đã trả nào còn handle sống. Trần và ngân sách tính `sống + chờ trả` (Q-F1). Khớp ADR 0015 (`docs/adr/0015-gpu-resource-contract.md:168`):
     việc đuổi đã làm hợp lệ trong thang từ chối không được hoàn tác.
   - **Lần thử** (lần vẽ):
     - **submit**: mọi mục mà lệnh của lần thử tham chiếu nhận `last_submit = s`, `last_used = s`; xoá tập ghim; đổi thế hệ
       lịch sử;
     - **lần vẽ bị bỏ trước submit** (chỉ offscreen: atlas glyph đầy ở lần vẽ đầu, `discard_frame` rồi vẽ lại cùng list,
       `offscreen.rs:811-826`; `discard_frame` chỉ được gọi ở đó). Sửa ở fix5: bản trước ghi "cửa sổ: lần vẽ có
       `NeedsRetry`", sai với mã: bộ vẽ cửa sổ luôn `submit_frame` sau khi vẽ (`gpu/surface.rs:353`) rồi present
       (`:244`), kể cả khi atlas tràn (khi đó trả `NeedsRetry(AtlasReset)`, `gpu/frame.rs:76-77`, để khung sau vẽ lại);
       với kho đó là một **submit** thường (mục dùng nhận `last_submit = s`, lịch sử đổi thế hệ). Lần vẽ bị bỏ:
       **không hoàn tác gì**. Mục đã thu hồi trong lần thử đã mất
       (buffer đã drop, byte đã trả): đó chỉ là chi phí hiệu năng (lần vẽ lại đi đường không thường trú cho các path đó, rồi
       chúng được nâng lại theo luật thường), không đổi ảnh (ảnh thường trú = ảnh không thường trú, I-F1); đếm bằng bộ đếm
       nội bộ `PathGpuStore::counters.lost_to_discard` (`pub(crate)`, như `PathCounters` ở `gpu/path.rs:305-317`; không phải
       API công khai). Mục nâng lên trong lần thử ở lại như mục thường (nội dung đúng với khoá; `last_submit` = `submitted +
       1`, đúng submit sẽ mang lệnh tải lên); xoá tập ghim; `cur` của lần thử bị bỏ, thế hệ lịch sử không đổi. Lần vẽ lại
       dùng mục đó nếu path vẫn đứng riêng, như lần thử không bị bỏ sẽ làm;
     - **lần thử lỗi nhưng vẫn submit** (offscreen trả `Err` vẫn gửi lệnh đã ghi, `offscreen.rs:828-835`, không
       `read_back`): là submit (GPU đã nhận lệnh); `completed` không tiến, nên mục mà lệnh đó tham chiếu không thu hồi tự
       nguyện được tới lần chờ GPU kế;
     - **lỗi scope** (OOM/validation) ở lần thử có tạo buffer thường trú: sau submit, mọi mục tạo trong lần thử đó bị thả
       bắt buộc (`last_submit = s`, nên vào chờ trả tới mốc), như attachment nhiều mẫu (`finish_attachments`,
       `gpu/context.rs:678-688`); nâng lại theo luật thường;
     - cửa sổ không vẽ được khung (surface `Lost`/`Outdated`/`Timeout`): không có lần vẽ, kho và lịch sử không đổi.
     Bất biến I-F12 (a)–(e). Mô hình tham chiếu A.6 **sinh** các tổ hợp thao tác theo hai cách và kiểm mọi bất biến sau
     mỗi thao tác: (i) ngẫu nhiên, 64.000 thao tác (hạt giống cố định) cho mỗi bảng trạng thái dưới, gồm mất device trong
     và ngoài lần thử; (ii) **vét cạn** từ kho rỗng trên một bảng chữ gồm vẽ ba khoá, nhận chỗ, các kiểu submit, lần thử
     bị bỏ, `reclaim_textures` và đọc ngược (ba thao tác chỉ ở lần thử offscreen; sửa review r6 mục 3: bản trước cho lần
     thử cửa sổ bị bỏ), huỷ texture, mất device trong và ngoài lần thử, áp lực, đổi sổ gắn được và lỗi, giảm ngân sách,
     GPU tiến. Mỗi lần vẽ có một trong bốn kết cục (dùng mục, nâng lên, vẽ không thường trú, bị bỏ vì ngân sách); vẽ
     không thường trú và bị bỏ qua đúng phép nhận chỗ `8·V + 4·I + 36` theo thang. Hai bảng trạng thái: (S) lịch sử
     trừu tượng hoá (vẽ = thử nâng lên khi chưa có mục), mọi chuỗi dài ≤ 10 thao tác: 4.820.529.669 chuỗi;
     (H) lịch sử `prev`/`cur` đúng quy tắc trên, so sau mỗi thao tác với oracle độc lập tính từ **sự kiện thô** (sửa
     review r6 mục 1): tập khoá **thực sự vẽ không thường trú** ở lần thử đang vẽ và ở khung đã submit ngay trước; nâng
     lên hợp lệ chỉ khi khoá có trong tập của khung đã submit ngay trước;
     oracle không đọc `prev`/`cur` của kho, chuỗi dài ≤ 11 thao tác: 44.568.132.836 chuỗi.
     **Giới hạn phạm vi của (H)**: lần nâng lên đầu cần ít nhất 5 thao tác
     (bắt đầu, vẽ, submit, bắt đầu, vẽ), nên sau nó chỉ còn ≤ 6 thao tác; tổ hợp dài hơn của lịch sử với thu hồi và mất
     device chỉ có ở phần ngẫu nhiên và ở (S). Vậy **mọi thứ tự** của nâng lên, lần thử bị bỏ, mất device có ở (S), và
     luật hai khung liên tiếp có ở (H). (S), (H) và phần ngẫu nhiên **không** có thao tác chuyển lượt và **không** chạm
     trần ứng viên (≤ 8 khoá mỗi thế hệ); hai điều đó chỉ kiểm ở các ca riêng của fix7 dưới. Ca riêng (review r6): path A
     4 MiB bị bỏ ở khung 1 offscreen vì ngân sách 0 B
     hay thiếu 1 B, khung 2 và 3 đủ: kết cục bị bỏ → vẽ không thường trú → nâng lên, `prev` rỗng sau khung 1; ngân sách đủ:
     vẽ không thường trú → nâng lên → dùng mục. Ca riêng của fix7 (review r7), (a) viết lại ở fix8 (review r8 chặn):
     (a) **chuyển lượt** (mục 0, "Lịch sử và kho khi path bị chuyển"): path A 4 MiB bị chuyển sang lượt nhiều path (phần
     chuyển + path gộp: một phép nhận chỗ 2 MiB) ở khung 1, ở khung 2, hay cả hai, ba khung offscreen; oracle nhận sự kiện
     thô "chuyển" và tự tính khoá rời `cur`, mục phải còn hay mất: chuyển ở khung 1 ⇒ vẽ không thường trú → vẽ không
     thường trú → nâng lên; chuyển ở khung 2 ⇒ vẽ không thường trú → nâng lên (rồi thả ở phép chuyển) → vẽ không thường
     trú; cả hai ⇒ ba lần vẽ không thường trú; kho 0 mục sau khung 1 và 2 ở mọi ca. Đột biến `convert_keeps_history` (giữ
     khoá) bị bắt ở phép chuyển của khung 1, `convert_keeps_entry` (giữ mục) ở phép chuyển của khung 2; cả hai cùng lúc là
     luật fix7, và bảng sinh A.8 (7.4) cho thấy nó đổi hàng H1 khung 2 thành 1 mục (D3 đỏ); (b) **trần
     ứng viên** tham số hoá 2 (lịch sử và oracle cùng trần) trên ba khoá 1 MiB: khung 1 ghi A, B, không ghi C; khung 2
     nâng A, B, vẽ C không thường trú; phần ngẫu nhiên (H) với trần 2: 0 vi phạm; đột biến `no_candidate_cap` bắt ở ca
     nhỏ (khung 1, vẽ C) và ở 32/32 hạt giống; (c) **offscreen sau `render` trả `Err`** (submit, không `read_back`; I-F10
     (c)): list không path ở ngân sách sát trần thì kho bỏ cái chuỗi kho tắt nhận, như cửa sổ. Bất biến thêm ở fix4: không mục, không đợt chờ trả nào của device đã mất
     (thế hệ device), và không đợt nào gắn mốc lớn hơn `submitted + 1`; ở fix5: `completed ≤` mốc GPU xong thật, và list
     không path đúng I-F3 (b) trong phạm vi của nó; ở fix6: sổ đang gắn báo đúng byte kho, không sổ nào báo khi chưa gắn
     (mục "Đổi sổ" dưới). Đột biến bị bắt ở mọi hạt giống và bởi phép vét cạn (S): "thu hồi trả byte mà không drop" (cơ
     chế r3), "mất device bỏ sót mục chưa submit" (bản fix3; phản ví dụ: bắt đầu cửa sổ → vẽ A → mất device), "đặt mốc
     khi `reclaim_textures` trả `Ok(false)`" (review r5; phản ví dụ: bắt đầu cửa sổ → submit → bắt đầu offscreen →
     `reclaim_textures`), "thang không thả mục kho" (PF-13), "`attach_memory` lỗi xoá byte chờ trả" và "chỉ đăng ký sổ
     mới khi có mục" (PF-28; phản ví dụ: bắt đầu cửa sổ → vẽ A → submit → gắn sổ lỗi / gắn sổ mới); bởi phép vét cạn
     (H): "nâng lên ngay khung đầu" (PF-3; phản ví dụ: bắt đầu → vẽ A), "submit không xoá `cur`" (PF-18), "lần thử bị bỏ
     vẫn đổi thế hệ" (PF-20; phản ví dụ: bắt đầu offscreen → vẽ A → lần thử bị bỏ), "path bị bỏ vì ngân sách vẫn ghi
     lịch sử" (PF-27; phản ví dụ: ngân sách 6 MiB → bắt đầu cửa sổ → vẽ A → vẽ B); ví dụ review r3 cho 12.582.912 B buffer
     khi sổ báo 8.388.608 B ở đột biến, và khớp sổ ở thiết kế này.
   - **Áp lực bộ nhớ**: `Low` ⇒ thả mọi mục ngoài tập ghim; `Hidden` ⇒ thả hết (cả hai là thả bắt buộc); mất device ⇒ thả
     hết và xoá mọi đợt chờ trả (mục "Mất device" trên). Đổi cỡ đích hay scale ⇒ khoá đổi, mục cũ hết dùng và rời kho khi
     cần chỗ trong trần (LRU), khi áp lực hay khi ngân sách giảm.
   - **Khoá GPU khi thả kho ngoài lần vẽ** (sửa review r4): `OffscreenRenderer::fit_memory` (`offscreen.rs:343-354`) hôm
     nay gọi `Gpu::fit_path_memory` **trước** khi lấy khoá GPU, vì cache lưới path chỉ ở CPU, và chỉ lấy `lock_gpu()`
     khi pool hay `R` có gì để thả. Drop `wgpu::Buffer` của kho là huỷ tài nguyên GPU, nên phải giữ khoá như huỷ
     texture. Quy tắc cho f4: (1) đường cache CPU giữ nguyên (`fit_path_memory` không khoá, không đổi); (2) thêm
     `Gpu::store_wants_fit()` (O(1), không khoá, không chạm GPU: kho có mục **và** mức áp lực của sổ là `Low`/`Hidden`,
     hay byte kho vượt hạn mức nội bộ) vào điều kiện lấy khoá của `fit_memory`, cạnh `expired || memory_over_quota()`;
     (3) phần thả kho (`Gpu::fit_store_memory`) chỉ chạy trong khối đã giữ `lock_gpu()` (gọi từ `Gpu::fit_memory`; trên
     offscreen nó chỉ được gọi trong khối đã giữ khoá, `offscreen.rs:350-353`; bộ vẽ cửa sổ gọi nó không khoá,
     `gpu/surface.rs:145-148`, vì cửa sổ không dùng khoá toàn cục; sửa ở fix5, bản trước ghi "vốn chỉ được gọi khi đã giữ
     khoá"); (4) `attach_memory` (đã giữ khoá, `offscreen.rs:330`) thả kho trong khoá đó; (5)
     `render` và mất device thả kho trong khoá của lần vẽ. Không có gì để thả thì `fit_memory` vẫn không chờ khoá (hợp
     đồng hiện có). Cửa sổ không dùng khoá toàn cục (`lock_gpu` chỉ ở offscreen): đường cửa sổ giữ nguyên. Điểm quan
     sát: chỗ drop buffer của kho gọi `super::lock::before_destroy()` (chỉ test, `gpu/lock.rs:73-83`; như `TargetPool` ở
     `gpu/targets.rs:547`). Kiểm chứng đồng thời: `fit_memory_releases_the_store_under_the_gpu_lock` (f4, offscreen,
     dùng khung có sẵn `waits_for_the_gpu_lock` của `offscreen.rs:1115`, như
     `trimming_or_reattaching_the_viewport_pool_holds_the_gpu_lock`, `:1186`): luồng chính giữ khoá GPU, luồng thử có bộ
     vẽ với một mục kho sống chạy `set_memory_pressure(Hidden)` rồi `fit_memory`; khẳng định `Locking` tới trước mọi
     việc khác, mọi `Destroying` có `holds_lock: true`, có ít nhất một `Destroying`, và sau đó kho 0 mục; ca đối chứng:
     kho rỗng, áp lực `Normal` ⇒ `fit_memory` không lấy khoá (luồng thử xong khi luồng chính còn giữ khoá).
   - **Đổi sổ (`attach_memory`)** (thêm ở fix6, review r6 mục 4). Mã hiện có (đọc ở d895f60, 8.4 hàng 21–24):
     `Gpu::attach_memory` (`gpu/context.rs:545-564`) cho `R` rời sổ cũ (`leave_ledger`, `:548-551`) **trước** bước có
     thể lỗi, rồi gắn pool (`targets.attach`) và cache giữ lại (`retained.attach`) vào sổ mới (`:552-555`); lỗi ⇒
     `targets.detach`, `retained.detach`, `path.detach` (`:556-559`): mọi cache của engine rời **mọi** sổ, như trước lần
     gắn đầu; thành công ⇒ `path.attach` (`:561`). `PathState::attach`/`detach` (`gpu/path.rs:943-952`) bỏ `CacheLink`
     cũ (drop ⇒ gỡ khỏi sổ cũ, `memory/mod.rs:1049-1053`); `PathState::report` (`gpu/path.rs:964-978`) đăng ký lười
     `macon.path_mesh` khi cache **có mục** (`:967`), lỗi đăng ký (chỉ có thể là tên trùng) ⇒ chạy không sổ, thử lại ở
     lần báo sau. Offscreen gọi trong `lock_gpu()` (`offscreen.rs:329-334`), cửa sổ không khoá (`gpu/surface.rs:137-142`).
     Quy tắc của kho (f4), theo cùng khuôn:
     (1) trong `Gpu::attach_memory`, **trước** bước có thể lỗi (cùng chỗ `R` rời sổ): thả bắt buộc **mọi** mục (không có
     lần thử đang vẽ nên không có tập ghim; mục GPU đã xong trả ngay, mục còn bay vào đợt chờ trả theo `last_submit`) và
     xoá cả hai thế hệ lịch sử; bỏ `CacheLink` của `macon.path_gpu` (gỡ khỏi sổ cũ);
     (2) **byte chờ trả không chuyển sổ**: chúng thuộc kho, không thuộc sổ nào. Sau đổi sổ (thành công hay lỗi) chúng vẫn
     tính vào byte kho, trần `PATH_GPU_BYTES`, trần cứng `max_gpu_bytes` và `Gpu::gpu_bytes_held`
     (`gpu/context.rs:706`, ở mức `Gpu`, không theo sổ), và chỉ trả khi `completed ≥ s` như mọi đợt (không trả sớm
     vì đổi sổ; không bỏ quên); sổ cũ không còn báo gì từ lúc (1);
     (3) thành công: kho báo cho sổ mới; đăng ký lười `macon.path_gpu` khi **byte kho > 0** (sống + chờ trả), **không**
     theo số mục như `PathState::report` (`:967`), vì sau (1) kho có thể 0 mục mà còn byte chờ trả; lỗi đăng ký (tên
     trùng) ⇒ kho chạy không sổ (byte vẫn trong `gpu_bytes_held` và trần), thử lại ở lần báo sau như `PathState::report`;
     (4) lỗi (`Err` từ `targets.attach`/`retained.attach`): kho rời mọi sổ cùng `path.detach` (`:556-559`), giữ byte chờ
     trả như (2) (không trừ khỏi byte kho, không trả đợt); lần `attach_memory` sau thành công thì kho đăng ký ở sổ mới
     theo (3). Bất biến (mô hình A.6, thao tác "gắn sổ mới"/"gắn sổ lỗi"): sổ đang gắn báo đúng byte kho; không gắn ⇒
     không sổ nào báo byte kho; GPU giữ thật ≤ byte kho ở mọi lúc. Đột biến PF-28 (`attach_fail_forgets_pending`,
     `register_on_entries_only`) bị bắt. Test (f4, unit test của crate):
     `attach_memory_moves_pending_store_bytes`: kho có một mục còn bay (offscreen: lần thử trả `Err` vẫn submit,
     `offscreen.rs:828-835`, nên `completed` không tiến; hay móc chỉ test giữ mốc), đổi sổ thành công ⇒ sổ cũ không còn
     `macon.path_gpu`, sổ mới báo đúng byte chờ trả, `gpu_bytes_held` không đổi; sau lần chờ GPU kế (`read_back`) byte về 0
     ở kho, sổ mới và `gpu_bytes_held`. Ca lỗi theo khuôn `a_failed_ledger_change_leaves_every_ledger_and_can_be_retried`
     (`offscreen/scene_pool_tests.rs:147`: cache chặn trong sổ mới ⇒ `Err(Budget)`): sau lỗi không sổ nào có
     `macon.path_gpu`, `gpu_bytes_held` vẫn gồm byte chờ trả; gắn lại thành công ⇒ sổ mới báo đúng byte đó.
   - **Sổ và ngân sách (Q-F1, chủ dự án duyệt 2026-12-21).** Đăng ký lười `macon.path_gpu` (`CacheKind::Other`, như
     `macon.path_mesh`, `gpu/path.rs:963-978`). Byte kho (sống + chờ trả) tính vào trần cứng `max_gpu_bytes` và
     `gpu_bytes_held`. Phép nhận chỗ thiếu chỗ thả theo thang: (1) ô rảnh của pool (như nay); (2) **thu hồi tự nguyện mục rảnh
     của kho trả ngay được** (`last_submit ≤ completed`), theo LRU, tới khi vừa; (3) `R`; (4) bỏ primitive. Bước (2) chỉ thả mục trả ngay
     được: mục `last_submit > completed` không thu hồi tự nguyện được (thả nó không cho chỗ trong khung này mà mất lưới);
     mục đó thả được ở lần vẽ sau khi GPU xong. Hệ quả theo đường:
     - offscreen: mỗi `render` thành công kết thúc bằng `read_back` (đã chờ GPU), nên đầu `render` kế mọi mục rảnh trả ngay
       được: bước (2) luôn đủ bù khi byte mục rảnh ≥ phần thiếu, và `R` giữ (R-F6). **Trừ** sau một `render` trả `Err`
       (vẫn submit mà không `read_back`, `offscreen.rs:828-835`; sửa ở fix7, review r7 mục 3): mục mà lần đó dùng hay tạo
       còn bay (`last_submit > completed`) tới lần chờ thành công kế, nên `render` kế ở ngân sách sát trần hành xử như cửa
       sổ dưới (I-F10 (c));
     - cửa sổ: mục dùng ở khung mà GPU chưa xong không thả được trong khung này; HEAD có thể đi tiếp tới `R` hay bỏ primitive
       mà `main` vẽ được (I-F10 (c)). Chủ dự án chấp nhận hệ quả này ở ngân sách sát (Q-F1); không bao giờ vượt trần
       (nâng lên chỉ khi vừa, I-F4 (b)) và không chờ GPU.
     Nâng lên chỉ khi vừa ngân sách mà không thả gì ngoài thu hồi nội bộ theo trần kho, theo đúng thứ tự trần rồi ngân
     sách ở mục "Ghim và chỗ trong trần" (I-F4 (b)).
   - **Ngân sách giảm lúc chạy** (`set_budget` chỉ gán, `offscreen.rs:627-629`, `gpu/surface.rs:151-153`): kho không làm gì
     trong `set_budget`; đầu lần vẽ kế tiếp, nếu `gpu_bytes_held > max_gpu_bytes` thì thu hồi tự nguyện mục rảnh trả ngay
     được theo LRU tới khi vừa hoặc hết mục như vậy (I-F4 (c)); mục còn bay ở lại tới một lần vẽ sau khi GPU xong. Thu hồi
     là thật: lần thử bị bỏ không hoàn tác nó.
3. **Byte khung** (`gpu/path.rs:69-74` `frame_bytes`, `LayerBuild::used`): path đứng riêng không thường trú
   `8·V + 4·I + 36`; path đứng riêng thường trú `36` (bản ghi 32 B + chỉ số bản ghi 4 B); path trong lượt nhiều path
   `12·V + 4·I + 32` như nay. Phép nhận chỗ có trước `push`, nên path mở lượt mới xin chỗ đứng riêng tạm, còn path gộp vào
   lượt đang có một path xin thêm phần chuyển path trước sang mã hoá nhiều path, cả hai trong một phép (mục 0); sau khi
   lượt đóng, byte khung đúng bằng công thức theo phân loại cuối (I-F2; A.7). Path đứng riêng tạm bị chuyển khi gộp thì
   khoá mà lần nhận chỗ của nó ghi vào `cur` rời `cur`, và mục kho nó dùng hay vừa nâng bị thả (byte theo mốc GPU) khi
   không còn lần dùng khác trong lần thử (mục 0, fix8; I-F12 (a); A.6 ca chuyển; bảng sinh 7.4). Lịch sử và kho vì thế
   theo phân loại cuối như byte khung; khung chuyển chỉ tốn thêm một lần tạo rồi thả mục (+2 `buffers_created`).
   Bố cục đổi số công khai trong `SDK.md:336` (C-F4, Q-F4).
4. **Bất biến phải giữ**: I-F1 (ảnh giống từng byte khi cả hai cây đủ tài nguyên), I-F2 (byte hạch toán = byte cấp phát),
   I-F3 (list không path giống hệt `main`, I-P1), I-F4 (kho ≤ trần, ngân sách), I-F10 (thay đổi do ngân sách chỉ theo hướng
   đã nêu), I-F11 (lời gọi vẽ path = lượt `Path` sau gộp), I-F12 (lịch sử và vòng đời). Chi tiết mục 4.
5. **Cách đo**: mục 7 (D1–D4, D6, D8, D9; T1, T1', T2, T3, T5, T6): cache trúng (T1, T1'), cuộn (T2), trượt cache (T3),
   GPU time (T5), list không path (T6); llvmpipe, một mình trên home1.

### 3.2 H-2 Buffer pool thay cấp phát liên tục: BÁC (trong WP này)

- Sau H-1b, khung tĩnh mà mọi path đứng riêng chỉ tạo một buffer path mỗi lớp (bản ghi instance, `4·P` byte; thay vì 2
  buffer `12·V + 4·I`) và không tải đỉnh/chỉ số (A.2). Phần còn lại là path không thường trú (cuộn, trượt cache, khung nâng
  lên) và lượt nhiều path (như `main`, 2 buffer mỗi lớp), nơi byte tải lên là chi phí chính (b9 lịch sử: Δ`upload_ns` tỉ lệ
  theo MiB); pool không giảm byte, chỉ bỏ cấp phát.
- Pool riêng cho path là "kiến trúc thứ hai" (WP-PATH 3.6); ring chung cho mọi buffer khung là nợ Q-P17. Đo f7 vẫn báo
  `buffers_created` và Δ`upload_ns` của cảnh cuộn (S1) để PM quyết ring chung sau, không có ngưỡng trong WP này.

### 3.3 H-3 Giới hạn `U_PATH`: không tăng; quét ngang khi quét dọc vượt trần: CHỌN

- **Không tăng `U_PATH`** (2.3: chi phí bậc hai là thật; 16 ms là ngân sách đã chốt).
- **Thay đổi** (`graphics/path.rs`, `Path::plan` `:1164-1189`, `Prepared::sweep_activity` `:806-837`):
  1. Hàm mới `sweep_activity_along(tolerance, axis)` (`Y` như nay, `X` mới, cùng thuật toán trên toạ độ `x`);
     `sweep_activity(&self, tolerance)` **giữ chữ ký** (= trục `Y`) và `work_split(style, scale, tolerance)` giữ chữ ký (trả
     công của hướng được chọn), vì probe b9 gọi cả hai (`probe_tess.rs:169`, `:201`; `probe_frame.rs:40` trên
     `feat/wp-path-b9`): probe biên dịch được trên cả `main` lẫn cây sau f2 (mục 5, "Probe theo cây").
  2. Tô: tính `u_dọc` như nay. Nếu `u_dọc ≤ U_PATH` ⇒ **quét dọc như nay** (lưới, công, ảnh không đổi từng byte cho mọi path
     đang vẽ được hôm nay). Nếu `u_dọc > U_PATH`: tiêu thêm `ACTIVITY_COUNT·steps` vào `u_kiểm` (đếm lần hai, cộng dồn như mọi
     phần kiểm trước, dừng ngay khi vượt), tính `u_ngang` với `A_x`; `u_ngang ≤ U_PATH` ⇒ lyon với
     `with_sweep_orientation(Horizontal)`, công `u_lyon` theo `A_x`; không thì `Err(Budget)` như nay.
  3. Hướng là hàm tất định của (path, scale, tolerance), nên `PathKey` không đổi và cache đúng (I-P5).
- **Trọng số**: `ACTIVITY` = 7 chỉ đo cho quét dọc. f7 đo `ns ≤ u` cho ca quét ngang (T4); vượt thì **không** nới mô hình:
  dừng hướng này, báo PM (giống D-4).
- **Bất biến**: I-F5 (path chấp nhận hôm nay giữ lưới dọc, giống từng byte), I-F6 (công một khung vẫn ≤ ngân sách + hai
  path, I-P9; công một path ≤ `U_PATH`), I-P8 nghiêm ngặt ở `offset = 0` cho lưới quét ngang (Oracle 4 trên 2.000 ca ép quét
  ngang bằng móc test), Oracle 2 (`winding_oracle`) 0 lệch cho tô quét ngang.
- **Hành vi đổi**: path hôm nay bị `Err(Budget)` vì `A` dọc nay được vẽ (`over_budget` không còn tăng; offscreen `Ok`).
  Ghi `RELEASE_NOTES.md` "Thay đổi hành vi" và `SDK.md:339`. Không đổi API. Q-F3.
- **Không giải quyết** (ghi tài liệu, không làm): tô Bézier dày (`steps` lớn), biểu đồ > khoảng 22.000 đoạn, nét 100.000
  đoạn (`u` nét = 20 triệu; không có hạng `A`). Đường riêng không qua lyon (dải hình thang cho biểu đồ đơn điệu, b9 đề xuất 4)
  bị **bác ở đây**: lưới mới khác lyon ⇒ ảnh path đang vẽ được đổi, thêm một bộ tessellate phải kiểm I-P8, Oracle 2 riêng;
  quét ngang đạt mục tiêu với một tham số của lyon.

### 3.4 H-4 Oracle hình học độc lập cho nét `Round/Round`: công cụ đo, CHỌN (chỉ test)

- **Không** thay Oracle 2 (đã độc lập). Thêm công cụ `#[cfg(test)]` `graphics/stroke_deviation.rs` đo **mọi** lưới nét. Lõi
  là một hàm `deviation(p) = d(p) − w/2` (`d` = khoảng cách tới đường tâm làm phẳng ở `τ_o`) cộng phép phủ của lưới; hai
  cách dùng **tách hẳn**, mỗi cách một tập mẫu và một `τ_o` riêng, không trộn số:
  - **(R) Tái hiện tập lịch sử** (đối chứng của công cụ, cổng của f5). Chạy đúng dòng mẫu và tham số đã sinh ra các số đã
    ghi, chỉ thay phép tính khoảng cách của oracle bằng `deviation`:
    - R1: `run_oracle(true)` của `graphics/path_ref.rs:3161` (1.000 ca `Rng(0x5eed_b100_0a1e)`, 400 mẫu mỗi ca: 80 % X4,
      20 % tâm; `τ_o` = `ORACLE_TOLERANCE` = 0,01, `:1532`; khoảng `2·tol + τ_o + r + ρ`) ⇒ số mẫu lệch theo ca bằng đúng
      `KNOWN_ROUND_STROKE_MISMATCHES` của `path_ref.rs:3259` (10 ca, 21 mẫu);
    - R2: bộ sinh b7 (`offscreen/path_tests/random/winding_oracle.rs`, 4 scale × 500 ca, cùng mẫu và khoảng) ⇒ đúng đa tập
      22 danh tính của `winding_oracle.rs:271` (so bằng `check_known_mismatches`);
    - R3: lượt quét của b1 fix1 (`changes/WP-PATH.md:1563-1569`: 183 lưới nét `Round/Round` của dòng ca `run_oracle(true)`,
      **mọi** mẫu X4 và tâm, `τ_o` = 0,002, tolerance lưới 0,05) ⇒ 35 ca có mẫu phủ thừa vượt khoảng, phủ thừa lớn nhất
      4,4625 px (ca 394), phủ thiếu lớn nhất 0,6547 px. Lượt b1 fix1 là test tạm không commit: R3 lệch thì **dừng, báo PM**
      kèm danh sách khác biệt; không chỉnh công cụ cho khớp (R1, R2 có mã commit nên là cổng cứng).
    R1–R3 dùng `τ_o` của lượt gốc (0,01; 0,01; 0,002), **không** dùng `τ_o` của phép đo dưới.
  - **(M) Đo trên tập nét UI** (D7): lưới mẫu dày bước 1/16 px gốc ở góc pixel, `τ_o` = 0,001 px, trên **miền hình học
    đầy đủ** (sửa review r3: bản trước giới hạn mẫu trong dải `|d − w/2| ≤ 2 px`, nên lệch nằm hẳn ngoài dải không bị đo).
    Miền đo = mọi mẫu được lưới phủ (rasterize từng tam giác trên hộp bao của chính nó, không cắt theo đích) ∪ mọi mẫu có
    `d ≤ w/2` (nét kỳ vọng; tìm trên hộp bao của từng đoạn làm phẳng nới `w/2`). Mẫu ngoài cả hai tập vừa không được phủ
    vừa nằm ngoài nét kỳ vọng nên không lệch: phủ thừa (mẫu được phủ, `d > w/2`) chỉ có ở tập thứ nhất, phủ thiếu (mẫu không
    phủ, `d < w/2`) chỉ có ở tập thứ hai. Vậy cực đại trên miền này là cực đại trên **mọi** mẫu 1/16 px của mặt phẳng, không
    có cận theo dải nào. Báo thêm số mẫu được phủ nằm ngoài đích (kỳ vọng 0 vì đích có lề 8 dp; khác 0 thì GPU cắt mất phần
    đó: báo riêng, vẫn tính vào phủ thừa). Lưới mẫu chứa mọi vị trí mẫu X4 (`STANDARD_POSITIONS` theo đơn vị 1/16 px,
    `graphics/golden_cpu.rs:518`, `:538`) và tâm (8/16), nên tập mẫu lịch sử nằm trong tập dày; số của (M) chỉ báo cho tập
    UI, không so với số R1–R3.
  - Khoảng cách điểm-đoạn tính chính xác cho đoạn thẳng (`f64`); đường cong làm phẳng ở `τ_o` bằng chia đôi có chứng nhận
    (chia tới khi khoảng cách tới dây cung ≤ `τ_o` theo cận lồi của điểm điều khiển). Phủ của lưới = rasterize như
    `path_ref` (hàm cạnh nguyên trên đỉnh đã snap 1/256 px).
  - Báo (mỗi lưới, cách M, trên miền đầy đủ ở trên): phủ thừa lớn nhất (mẫu được phủ, `deviation` lớn nhất), phủ thiếu lớn
    nhất (mẫu không phủ, `−deviation` lớn nhất), số mẫu lệch vượt khoảng an toàn của Oracle 2 (`2τ + τ_o + r + ρ`), số pixel X4/`Off` có mẫu lệch
    vượt khoảng; thêm (không ngưỡng) phủ thừa lớn nhất **theo đỉnh** lưới (đỉnh đã snap, `deviation` tại đỉnh, như cột "theo
    đỉnh" của b1 fix1).
  - **Sai số của số đo M** (để đọc D7 đúng): số báo là cực đại trên **mẫu**, không phải trên miền liên tục. Ba nguồn: (i)
    lấy mẫu: cực đại thật trên miền phủ có thể lớn hơn số báo (bước 1/16 px; không có cận chặt vì mẫu gần điểm cực đại có
    thể nằm ngoài lưới); (ii) `τ_o`: đường tâm làm phẳng cách đường cong thật (Hausdorff) ≤ `τ_o` theo **cả hai chiều** (cong →
    dây: cận lồi của điểm điều khiển; dây → cong: đường cong liên tục nối hai đầu dây và nằm trong dải `τ_o` quanh dây nên
    cắt mọi pháp tuyến của dây trong dải đó), nên với mọi điểm `p`, `|d_làm phẳng(p) − d_thật(p)| ≤ τ_o`, và số báo lệch
    số thật **hai phía**, tối đa `τ_o` (đoạn thẳng: 0). Dấu không cố định: điểm phía lồi của cung (vd. ngoài vòng tròn) có
    `d_làm phẳng ≥ d_thật`, điểm phía lõm có thể ngược lại; I-F9 (b2) vì thế dùng cận hai phía; (iii) snap: đỉnh lưới đã dời ≤ √2/512 px ≈ 0,0028 px, phần này là của lưới thật
    (GPU cũng vẽ đỉnh đã snap), không phải sai số. D7 so ngưỡng với số báo theo đúng định nghĩa này (đăng ký ở f0).
- **Tập nét UI điển hình** (đăng ký ở f0, D7; Q-F9). Mã fixture, toạ độ theo dp, đường tâm trước scale; mọi đường cong là
  cubic; tolerance lưới `TOLERANCE_PX` = 0,05; cỡ đích = hộp bao đường tâm + 8 dp mỗi phía, nhân scale, làm tròn lên; `k` =
  0,5522847498 (cung một phần tư bằng một cubic):

  | Mã | Hình | Đường tâm (dp) | Bán kính cong nhỏ nhất (dp) |
  |---|---|---|---|
  | `UI-C4`, `UI-C8`, `UI-C16` | vòng tròn đóng | tâm `(r + 8, r + 8)`, bán kính `r` ∈ {4, 8, 16}, bốn cubic hệ số `k` | ≈ `r` |
  | `UI-R2`, `UI-R4`, `UI-R8` | chữ nhật bo góc đóng | góc trên-trái `(8, 8)`, 32 × 20, bán kính góc `r` ∈ {2, 4, 8}, góc là cubic hệ số `k` | ≈ `r` |
  | `UI-K90`, `UI-K60` | dấu tích, polyline mở 3 điểm | đỉnh `P1 = (16, 24)`; `P0 = P1 + 8·(cos α0, sin α0)`, `P2 = P1 + 16·(cos α2, sin α2)`, `α0 = 270° − θ/2`, `α2 = 270° + θ/2` (y hướng xuống), `θ` ∈ {90°, 60°} | gãy (nối) |
  | `UI-V30` | chevron, polyline mở 3 điểm | như `UI-K*` với `θ` = 30°, hai cạnh 12 dp, `P1 = (16, 24)` | gãy (nối) |
  | `UI-G200` | biểu đồ, polyline mở 200 điểm | điểm `i` = 0..199 của công thức `chart_fill_points` (phụ lục A, bản sao `Lcg` hạt giống 11, 199 đoạn) trong vùng `(8, 8, 120, 40)`, bỏ hai điểm đóng | gãy (nối) |
  | `UI-S` | chữ S, hai cubic mở | `M(8, 20) C(8, 8) (12, 8) (12, 20) C(12, 32) (16, 32) (16, 20)` (hai "kẹp tóc" nối G1) | **0,5** (đúng, tại `t` = 0,5 mỗi cubic; A.4) |

  11 cấu hình × bề rộng {1; 1,5; 2; 3; 4} dp × scale {1; 1,25; 1,5; 2} = **220 lưới `Round/Round`**, cộng 220 lưới
  `Miter/Butt` đối chứng (cùng hình; không tính vào quy tắc D7), tổng 440 (tính, A.4). Bản đầu ghi "9 hình × 5 × 4 = 180":
  đếm sai (họ hình thay vì cấu hình); tập hình không đổi, số được sửa.
- **Quy tắc "lộ ra mắt thường"** (đề xuất, PM chốt trước khi đo: Q-F9): mở bước sửa khi trên tập UI có lưới nào phủ thừa
  hoặc phủ thiếu **> 0,25 px**. Ngưỡng giữ như đã đăng ký; cơ sở chỉ ở mức đã chứng minh (sửa review r5 mục 4: bản trước
  ghi "lệch lớn hơn đổi độ phủ một mẫu ở pixel mép trong mọi pha", chưa chứng minh và sai cho cạnh chéo): 0,25 px là 5 lần
  tolerance 0,05 px; với **một cạnh thẳng dọc hay ngang**, hình chiếu các mẫu X4 chuẩn (`graphics/golden_cpu.rs:518`:
  2, 6, 10, 14 phần 16 theo mỗi trục) cách nhau đúng 0,25 px, nên dời cạnh song song hơn 0,25 px chắc chắn đổi ít nhất
  một mẫu ở mọi pha; với cạnh chéo, khe giữa hình chiếu tới 0,3536 px (pháp tuyến (1, 1), A.4), nên ở đó lệch tới 0,3536
  px có pha không đổi mẫu nào. Với cạnh cong, nhiều cạnh hay số đo trên mẫu 1/16 px (sai số (i) của mục trên) không có
  chứng minh: ngưỡng là quy ước đăng ký (Q-F9), không phải ngưỡng nhìn thấy đã chứng minh.
  Mô hình M1 (A.3) dự đoán ≤ 0,2105 px khi `R` ≥ 1 px nên ngưỡng tách được "đường cong bình thường" khỏi "điểm gãy"
  theo mô hình đó. Không đạt chỉ dẫn tới **đề xuất** bước sửa (tự làm
  phẳng đường cong trước khi đưa lyon, nối tròn giữa các bước, xử lý nối phía trong), viết ở kế hoạch riêng, không trong WP này.

### 3.5 H-5 Hợp đồng `Err(Budget)` của headless: ghi tài liệu, CHỌN; không đổi hành vi (Q-F2 = (a))

- **Hôm nay** (2.4): `headless::run` trả `Error::Budget` ở khung đầu có primitive bị bỏ vì ngân sách (gồm path vượt
  `U_PATH`, lưới vượt trần đỉnh, thiếu `ResourceBudget`), còn cửa sổ bỏ, đếm, present. Hành vi chung cho mọi primitive, có test.
- **Bước của WP này (không đổi hành vi)**: ghi `SDK.md` mục 5 và rustdoc của `headless::run`/`HeadlessRunner::run`: "khung có
  primitive bị bỏ vì ngân sách (`Diagnostics::over_budget` tăng; gồm path quá phức tạp) làm `run` trả `Error::Budget` ở
  khung đó; cửa sổ thì bỏ primitive, đếm và vẫn hiển thị"; sửa comment `headless.rs:1317` cho đúng phạm vi ("như cửa sổ về
  ngân sách công"). Test khẳng định hành vi đã ghi: `headless_stops_at_a_path_over_the_work_cap` (path tô vượt `U_PATH` cả hai
  hướng quét ⇒ `run` trả `Err(Budget)` ở khung 1, `on_frame` không được gọi).
- **Đổi hành vi: không.** Q-F2, chủ dự án 2026-12-21: chọn (a), giữ `Err(Budget)` của headless, ghi rõ ở `SDK.md` và
  rustdoc, không đổi mặc định. Các phương án đã nêu, (b) cấu hình công khai mới (vd. `HeadlessConfig::with_budget_errors`)
  và (c) đổi mặc định, không làm trong WP này.

## 4. Bất biến

- **I-F1 Ảnh giống từng byte, khi cả hai cây nhận đủ tài nguyên.** Phạm vi: khung mà trên **cả hai** cây (`main` và HEAD)
  không phép nhận chỗ nào từ chối: Δ`Diagnostics` của khung bằng 0 ở mọi trường (`over_budget`, `paths_dropped`,
  `rects_dropped`, `glyphs_dropped`, `texts_skipped`, `viewports_skipped`, `effects_skipped`, `effects_degraded`,
  `paths_deferred`, …; `resource/mod.rs:116-160`), và lần `render` trả `Ok` ở cả hai. Trong phạm vi đó, cùng list, scale,
  cỡ đích, `Msaa` (`Off`, `X4`, `Auto`): ảnh có path sau f2, f3 và f4 bằng từng byte ảnh của `main` (A/B 6.2 trên home1, chạy
  với `ResourceBudget::default()` = 1 GiB/1 GiB, `resource/mod.rs:97-101`), ở khung không thường trú, khung nâng lên, khung
  thường trú và khung sau thu hồi (f2: trừ ca chỉ HEAD vẽ được, vốn ngoài phạm vi). A/B ghi Δ`Diagnostics` của từng khung ở
  cả hai cây; một ca đăng ký mà khác 0 ở một cây là lỗi của A/B (dừng, báo), không bị loại âm thầm. **Ngoại lệ duy nhất**
  (đã quyết 2026-12-24, mục 9 (a)): ca mà bộ sinh b7 cố ý sinh path sai có `paths_dropped` **đúng bằng** số path sai đã
  đăng ký ở cả hai cây, mọi trường khác vẫn 0, và vẫn thuộc phạm vi. Trên mọi adapter: byte
  NDC do `write_ndc` ghi bằng từng bit phần vị trí của `write_mesh` (test CPU), và ảnh qua G-1/G-2. Ngoài phạm vi: I-F10.
- **I-F2 Byte hạch toán = byte cấp phát.** Δ`instance_bytes` của khung = Σ`(8·V + 4·I + 36)` của path đứng riêng không
  thường trú + `36` mỗi path đứng riêng thường trú + Σ`(12·V + 4·I + 32)` của path trong lượt nhiều path + byte gradient mới.
  Δ`instance_bytes` tính theo phân loại **cuối** (lượt đã đóng, 3.1 mục 0): path đứng riêng tạm rồi gộp tính như path
  trong lượt nhiều path. **Bất biến sổ của kho, sau mọi thao tác** (kể cả giữa lần thử, không chỉ cuối khung; sửa review
  r3): byte sổ `macon.path_gpu` = phần của kho trong `gpu_bytes_held` = Σ cỡ buffer kho đang giữ (hai buffer mỗi mục sống)
  + Σ byte các đợt chờ trả (buffer đã drop, GPU chưa xong); kho không giữ `wgpu::Buffer` nào ngoài bảng tra, và handle
  trong `PathDraw` của lần thử drop trước khi kho trả byte của mục (3.1 mục 2, "Handle ngoài bảng tra").
  Test `store_ledger_matches_live_buffers_after_every_operation` (f4; móc chỉ test cộng `Buffer::size()` của mọi buffer
  trong bảng tra, kiểm sau từng bước của một chuỗi: nâng lên, thu hồi lấy chỗ trong trần, thang ngân sách, lần thử bị bỏ,
  submit, áp lực, lỗi scope, mất device sau nâng lên và lần thử bị bỏ); mô hình A.6 kiểm cùng bất biến trên 64.000
  thao tác ngẫu nhiên và trên mọi chuỗi ≤ 10 thao tác (vét cạn).
- **I-F3 (= I-P1), hai phạm vi** (sửa review r2b: kho có thể còn mục sau khi list có path dừng):
  - (a) **list không path** trên bộ vẽ mà kho chưa từng có mục (sửa review r8 mục 3: bản trước nói "bộ vẽ chưa từng nâng path nào: bộ đếm, buffer giống hệt `main`", mâu thuẫn D2: khung 1 của H2 trên bộ vẽ đó tốn 166.076 B và 3 buffer path, `main` 206.072 B và 2 buffer).
    Phạm vi so sánh: mỗi khung của một list không path, trên bộ vẽ mà kho chưa từng có mục (gồm mọi bộ vẽ chỉ vẽ list
    không path); so với `main` cùng chuỗi: ảnh, Δ`Diagnostics`, `FrameStats` (`instance_bytes`, `buffers_created`,
    `batches`), `gpu_bytes_held` giống hệt; kho không tạo, sổ không có `macon.path_gpu`; pipeline giống hệt chỉ khi bộ vẽ
    chưa từng vẽ path (pipeline bố cục mới tạo lười, 3.1 mục 1, sống theo bộ vẽ). Phạm vi ngân sách: như I-F1 (cả hai
    cây đủ tài nguyên). List có path **không** thuộc I-F3: số của chúng theo D1–D4, I-F1, I-F11 và bảng sinh 7.4 (hàng
    `L0` là phạm vi của (a); `--check` đòi hàng đó bằng `main` và chỉ hàng đó mang dấu I-F3 (a));
  - (b) list không path vẽ **sau** list có path thường trú trên cùng bộ vẽ. Luôn đúng: kho không tạo mục mới; mục cũ chỉ
    rời kho theo luật đã nêu (LRU theo trần, áp lực, ngân sách, mất device), không tự xoá vì có khung không path; phần của
    kho trong `gpu_bytes_held` = byte kho (sống + chờ trả) = byte sổ `macon.path_gpu`. **Phạm vi ngân sách** (sửa review r5
    mục 2: bản trước không nêu, nên giao với I-F10 (c)): ảnh và bộ đếm của khung (`instance_bytes`, `buffers_created`,
    `batches`, Δ`Diagnostics`) giống hệt cùng chuỗi khi kho tắt (móc của `resident_images_equal_non_resident_images`) khi,
    ở mỗi phép nhận chỗ của khung, một trong hai điều sau đúng: (b-i) **ngân sách đủ chứa kho**: phần giữ ngoài kho + byte
    khung đã nhận (gồm `pending_instance` của lớp ngoài) + yêu cầu + byte kho (sống và chờ trả) ≤ `max_gpu_bytes`, tức chuỗi kho tắt chạy với ngân sách
    `max_gpu_bytes − byte kho` cũng nhận; hay (b-ii) **mọi byte kho trả ngay được**: không đợt chờ trả, mọi mục
    `last_submit ≤ completed` (offscreen sau một `render` thành công: luôn đúng, vì `read_back` đã chờ GPU), nên bước (2)
    của thang thả đủ chỗ mà chuỗi kho tắt vốn có. Ngoài phạm vi đó (cửa sổ, mục còn bay hay byte chờ trả, ngân sách sát
    trần) là I-F10 (c): list không path có thể bỏ primitive (hay thả `R`) mà chuỗi kho tắt nhận; ảnh và Δ`Diagnostics` khi
    đó khác chuỗi kho tắt, còn phần byte vẫn đúng như trên. Test `a_path_free_list_after_resident_paths_keeps_only_store_bytes`
    (offscreen: H2 ba khung ⇒ kho một mục 166.040 B; rồi một list không path hai khung với ngân sách mặc định (b-i) và
    với ngân sách thiếu đúng 1 B so với chuỗi kho tắt cộng byte kho (b-ii: mục được thả ở bước (2), khung như kho tắt);
    rồi `set_memory_pressure(Low)` ⇒ kho 0 mục, `gpu_bytes_held` bằng chuỗi kho tắt) và
    `a_path_free_list_with_in_flight_store_bytes_is_i_f10_c` (ca cửa sổ, giả lập bằng móc đặt `completed` < `last_submit`
    như `budget_admission_releases_idle_resident_meshes_first`: list không path xin một hình chữ nhật; ngân sách = chuỗi
    kho tắt + byte kho ⇒ nhận như kho tắt (b-i); thiếu 1 B ⇒ bỏ, `over_budget` +1, chuỗi kho tắt nhận; byte kho không
    đổi). Mô hình A.6 kiểm cùng mệnh đề sau mọi phép nhận chỗ của lần thử không path (vét cạn và ngẫu nhiên; đột biến
    "thang không thả mục kho" bị bắt) và in ba ca của đoạn này (dòng cuối A.6).
- **I-F4 Trần kho và ngân sách.** Bản đầu ghi "tổng GPU không vượt `ResourceBudget` lúc nào"; câu đó sai khi ngân sách giảm
  lúc chạy: `OffscreenRenderer::set_budget` (`offscreen.rs:627-629`) và `set_budget` của cửa sổ (`gpu/surface.rs:151-153`)
  chỉ gán `acct.budget`, và hợp đồng công khai cho giữ texture đã tạo ("Texture đã tạo không bị thu hồi khi ngân sách
  giảm"), nên tổng có thể vượt ngân sách mới ngay sau lời gọi. Bất biến đúng:
  - (a) byte kho (sống + chờ trả) ≤ `PATH_GPU_BYTES` sau mọi thao tác;
  - (b) không cấp phát mới vượt: một lần nâng lên chỉ xảy ra khi, với ngân sách đang hiệu lực lúc đó, `gpu_bytes_held` (gồm
    byte chờ trả) + byte khung đã nhận của khung + `8·V + 4·I` của mục mới (+ `36` byte khung) ≤ `max_gpu_bytes` mà không
    phải thả gì. **Thứ tự và ngoại lệ** (sửa review r6 mục 5; bản trước ghi "không thả gì" mà mô hình thu hồi theo trần
    trước): (b1) kiểm trần kho trước; thiếu chỗ trong `PATH_GPU_BYTES` thì thu hồi nội bộ mục rảnh trả ngay được theo LRU
    (ngoại lệ duy nhất, chỉ giảm byte giữ); (b2) rồi kiểm ngân sách với `gpu_bytes_held` **sau** (b1), không thả thêm gì
    (không ô pool, không mục kho, không `R`), ở **cả hai** phía như `Accounting::fits` (`resource/mod.rs:386-389`; fix10,
    review r10 mục 2): GPU như câu trên, và CPU: `reserved_cpu` + `pending_instance` + byte instance đã nhận của lớp + `36`
    ≤ `max_cpu_bytes` (lưới mới là buffer GPU, không tốn CPU); (b1) không hoàn tác khi (b2) từ chối; bị từ chối ⇒ path
    đi đường không thường trú qua phép nhận chỗ thường (có thể bị bỏ, khi đó không vào `cur`, I-F12 (a)). Thiếu chỗ
    cho primitive thì thu hồi tự nguyện mục rảnh **trả ngay được** của kho (`last_submit ≤ completed`, 3.1 mục 2: drop
    buffer và trả byte ngay) trước `R` và trước khi bỏ primitive; mục chưa trả được không bị thu hồi (không cho chỗ trong
    khung); không chờ GPU trên đường cửa sổ; thu hồi đã làm không bao giờ hoàn tác (ADR 0015 `:168`). Quy tắc này áp
    cho **mọi** primitive, kể cả lần **dùng mục có sẵn** (36 B; fix10, review r10 mục 1, chặn): mục đang dùng được ghim
    trước, rồi thang chạy, chỉ khi thang không đủ mới bỏ path. Thang chỉ thả khi **phía GPU** thiếu (`Accounting::gpu_short`,
    `resource/mod.rs:379-382`; `gpu/draw.rs:1740`): chỉ thiếu CPU thì từ chối mà không thả gì. Trình tự: bảng 4.1;
  - (c) ngân sách giảm động: kho không đổi gì trong `set_budget` (giữ hợp đồng "chỉ gán"); ở **đầu lần vẽ kế tiếp** (trước
    mọi phép nhận chỗ, lúc mọi mục đều rảnh), nếu `gpu_bytes_held > max_gpu_bytes` thì kho thu hồi tự nguyện mục rảnh trả ngay
    được (`last_submit ≤ completed`; offscreen sau một `render` thành công: mọi mục) theo LRU tới khi `gpu_bytes_held ≤
    max_gpu_bytes` hoặc hết mục như vậy; mục còn bay ở lại, vẫn tính, tới một lần vẽ sau khi GPU xong (cửa sổ). Phần còn vượt
    sau đó thuộc tài nguyên khác (texture của ứng dụng, atlas) hay mục còn bay, và giữ đúng hợp đồng hiện có. Từ khung đó,
    (b) lại áp với ngân sách mới. Lần thử bị bỏ sau thu hồi này không hoàn tác nó (I-F12 (c)).
  Test: `shrinking_the_budget_evicts_the_store_on_the_next_frame` (offscreen, H2 + H3 thường trú, 592.896 B: `set_budget`
  xuống dưới `gpu_bytes_held` ⇒ ngay sau lời gọi kho chưa đổi; sau `render` kế: kho thu hồi LRU tới khi `gpu_bytes_held ≤
  max_gpu_bytes`, byte trả ngay (`render` trước đã `read_back`), byte chờ trả = 0 suốt lần `render` đó, path đi đường
  không thường trú hoặc bị bỏ đúng như `main` với cùng ngân sách;
  ca thứ hai: ngân sách dưới cả byte texture của ứng dụng ⇒ kho hết mục sống, texture giữ nguyên, `render` như `main`);
  `store_stays_within_its_cap` (a); `budget_admission_releases_idle_resident_meshes_first` (b; sửa kỳ vọng theo review r2b:
  ca offscreen, ngân sách thiếu đúng bằng byte một mục rảnh sau một `render` thành công ⇒ mục đó trả ngay, `R` giữ, không
  primitive nào bị bỏ; ca cửa sổ giả lập bằng móc đặt `completed` < `last_submit` của mục rảnh ⇒ kho không thả mục đó,
  thang đi tiếp tới `R` (I-F10 (c)), byte kho không đổi).
- **I-F5 Lưới dọc giữ nguyên.** Mọi path tô có `u_dọc ≤ U_PATH` có lưới (vị trí, chỉ số) giống từng bit `main`.
- **I-F6 (= I-P9, D-2).** Công một khung ≤ `FRAME_TESSELLATION_UNITS` + công hai path đơn lẻ; công một path, gồm lần đếm `A`
  thứ hai, ≤ `U_PATH`, vượt thì `Err(Budget)`.
- **I-F7 Cuộn không nâng.** Dịch đổi mỗi khung ⇒ 0 mục mới trong kho, 0 buffer thường trú tạo.
- **I-F8 Headless.** Hành vi ghi ở `SDK.md` mục 5 đúng bằng hành vi test khẳng định (H-5).
- **I-F9 Công cụ H-4 đúng.** (a) Tái hiện (3.4 cách R): R1 đúng `KNOWN_ROUND_STROKE_MISMATCHES` của `path_ref.rs` (10
  ca, 21 mẫu), R2 đúng đa tập 22 danh tính của `winding_oracle.rs`, R3 đúng số b1 fix1 (35 ca; 4,4625 px ca 394; 0,6547
  px), mỗi R với `τ_o` và tập mẫu của lượt gốc. (b) Ca tổng hợp có toạ độ biết trước (cách M, cùng lưới mẫu 1/16 px), số
  kỳ vọng do test tính **từ toạ độ**, không qua công cụ:
  - (b1) đoạn thẳng, không có sai số `τ_o`: đường tâm `(8, 8)–(40, 8)` px, `w` = 2 px, đầu tròn; lưới = hình chữ nhật hai
    tam giác, đỉnh nằm sẵn trên lưới nút 1/256 px (snap không dời), `x` ∈ `[8 + 1/256, 40 − 1/256]`, `y` ∈ `[7 − 77/256,
    9 + 77/256]` (dời ra 77/256 = 0,30078125 px; cố ý không có đầu tròn). Không cạnh nào trùng hàng hay cột mẫu 1/16 px,
    nên không có ca hoà. Hàng mẫu ngoài cùng được phủ là `y = 9 + 4/16` (và `7 − 4/16`) ⇒ phủ thừa báo **đúng bằng** 0,25 px;
    mẫu `(40, 8)` nằm trên đường tâm, ngay ngoài lưới ⇒ phủ thiếu báo **đúng bằng** 1 px (`f64` chính xác: mọi số dyadic).
    Số 0,25 chứ không 0,30078125 chính là sai số lấy mẫu (i) của 3.4; test ghi cả hai;
  - (b2) vòng tròn, có `τ_o`: đường tâm vòng tròn tâm `(40, 40)` px bán kính 24 px (bốn cubic hệ số `k`), `w` = 4 px; lưới
    = vành đa giác 256 cạnh, đỉnh ngoài ở bán kính `26 + 0,3` px, đỉnh trong `22 − 0,3` px, rồi snap 1/256 px. Test tính
    `m*` = phủ thừa lớn nhất trên **cùng tập mẫu** bằng khoảng cách tới **cubic** tính bằng phép chia đôi tới `1e-9` px (không
    dùng hàm làm phẳng của công cụ), rồi khẳng định cận **hai phía** `|số báo − m*| ≤ τ_o + 1e-9` (3.4 (ii): sai số làm
    phẳng không cố định dấu; cực đại trên cùng tập mẫu của hai hàm lệch nhau ≤ `τ_o` cũng lệch nhau ≤ `τ_o`; `1e-9` là
    sai số chia đôi của `m*`); tương tự cho phủ thiếu. Không khẳng
    định "0,3 ± `τ_o`": lấy mẫu (bước 1/16 px) và snap (≤ 0,0028 px) làm số mẫu khác 0,3 nhiều hơn `τ_o` = 0,001 px;
  - (b3) lệch ngoài mọi dải (sửa review r3): lưới của (b1) cộng một hình vuông lạc hai tam giác, `x` ∈ `[20 + 1/256,
    21 − 1/256]`, `y` ∈ `[14 + 1/256, 15 − 1/256]` (đỉnh trên lưới nút 1/256 px, không mẫu nào nằm trên cạnh). Mẫu được phủ
    xa nhất của hình vuông là hàng `y = 14 + 15/16`, có `d` = 6,9375 px ⇒ phủ thừa báo **đúng bằng** 6,9375 − 1 = 5,9375 px
    (dyadic); dải cũ `|d − w/2| ≤ 2 px` loại mọi mẫu của hình vuông (`d` ≥ 6,0625 px) và chỉ báo 0,25 px của (b1). Phủ thiếu
    giữ đúng 1 px như (b1).
- **I-F10 Thay đổi hành vi do ngân sách: chỉ theo hướng đã nêu.** Đây chính là nội dung Q-F4 (byte khung) và Q-F1 (byte kho)
  của chủ dự án, cộng Q-F3 cho path chỉ vẽ được bằng quét ngang, hệ quả (d) đã chấp nhận ở Q-F10 = A, và (e) giới hạn
  buffer theo cùng nguyên tắc A (fix7); không có thay đổi nào khác
  ngoài phạm vi I-F1. **Điều kiểm được** (viết lại ở fix4, review r4): khi hai cây đã ra cùng quyết định cho mọi primitive
  trước, ở quyết định nhận chỗ khác nhau đầu tiên HEAD luôn rộng hơn `main` (vẽ cái `main` bỏ, giữ gradient mà `main` lùi,
  giữ bóng mà `main` bỏ), trừ byte kho (c) và ngoại lệ cận `i32` của (e); sau khác biệt đó khác biệt có thể theo **cả hai chiều** (3.1 mục 0). Cụ thể:
  - (a) path đứng riêng tốn `8·V + 4·I + 36` (thường trú: `36`) thay `12·V + 4·I + 32`, ít hơn khi `V ≥ 2` (path vẽ được
    có `V ≥ 3`; lưới rỗng xin chỗ như `main`, 3.1 mục 0). Ngân sách nằm
    giữa hai mức thì HEAD vẽ path (và có thể còn chỗ cho primitive sau nó) còn `main` bỏ (`over_budget`, `paths_dropped`;
    offscreen `Err(Budget)`). Ảnh HEAD khi đó bằng ảnh của cùng list vẽ với ngân sách đủ (cùng mã hoá, I-F1). Vì HEAD đã
    vẽ thêm, một primitive sau đó có thể không còn chỗ ở HEAD dù `main` vẽ được (chỗ đã dùng cho path mà `main` bỏ); khi
    đó `main` đã bỏ path nên cũng đã `Err(Budget)` (offscreen);
  - (b) (bỏ ở fix3) bản trước: "primitive xen giữa hai path đứng riêng bị bỏ ⇒ HEAD giữ hai lượt". Đứng riêng nay quyết
    định trên chuỗi lượt thực tế (3.1 mục 0): primitive bị bỏ ở cả hai cây không sinh lượt ở cả hai, nên hai path gộp như
    `main`, `FrameStats::batches` bằng `main`;
  - (c) byte của kho tính vào ngân sách GPU (Q-F1): mục rảnh trả ngay được thả trước `R` và trước khi bỏ primitive; byte
    **chờ trả** và mục rảnh mà GPU chưa xong (3.1 mục 2) không cho chỗ trong khung, nên trước mốc GPU xong HEAD có thể
    thả `R` hay bỏ một primitive mà `main` giữ hay vẽ được. Hai đường có byte GPU chưa xong (mở rộng ở fix7, review r7
    mục 3; bản trước chỉ nêu cửa sổ): **cửa sổ**, mọi khung trước mốc `poll`/callback; **offscreen**, ở `render` ngay sau
    một `render` trả `Err` (vẫn submit mà không `read_back`, `offscreen.rs:828-835`): mục lần đó dùng hay tạo, và byte
    chờ trả của nó, còn tính tới lần chờ thành công kế (`read_back` của `render` `Ok`, `reclaim_textures` `Ok(true)`), nên
    `render` kế ở ngân sách sát trần có thể trả `Err(Budget)` (hay thả `R`) mà `main` không; `render` thành công kế đưa
    kho về trường hợp thường (mọi mục rảnh trả ngay được). Chiều ngược này bị chặn bởi byte kho ≤
    `PATH_GPU_BYTES` và chỉ có khi ngân sách đã sát trần; chủ dự án chấp nhận nó (Q-F1, 2026-12-21), không phải lỗi. Với
    list không path, I-F3 (b) nêu phạm vi ngân sách (b-i)/(b-ii) mà ở đó (c) không xảy ra (sửa review r5 mục 2); A.6 kiểm
    cả hai đường (ca list không path: cửa sổ mục còn bay; offscreen sau `render` `Err` ở 6 MiB nhận như kho tắt, ở 6 MiB
    − 1 B bỏ cái kho tắt nhận; offscreen sau `read_back` ở 6 MiB − 1 B nhận);
  - (d) (thêm ở fix4, review r4) hiệu ứng lùi: `main` lùi gradient về màu đặc (`PaintFallback::Budget`,
    `gpu/draw.rs:265-284`, `:2080-2082`, `:1946-1952`) hay bỏ bóng (`:1876-1886`) khi thiếu chỗ cho byte gradient hay bóng;
    HEAD còn nhiều chỗ hơn (a) có thể giữ hiệu ứng đó, tiêu thêm byte gradient hay bóng, nên một primitive **sau** có thể
    bị bỏ hay lùi ở HEAD trong khi `main` vẽ đủ, kể cả khi `main` không bỏ primitive nào: offscreen `main` `Ok` (chỉ
    `effects_skipped`), HEAD `Err(Budget)`; cửa sổ: HEAD bỏ, đếm `over_budget`. Ảnh HEAD khác ảnh `main` (gradient thay
    màu đặc, primitive sau bị bỏ). Chỉ xảy ra ở ngân sách nằm trong khoảng hẹp mà phần tiết kiệm của path đứng riêng
    quyết định được gradient hay bóng; A.7: 2 trên 3.000 list ngẫu nhiên, ca `gradient_then_rect` và `shadow_then_rect`.
    **Chủ dự án chấp nhận hệ quả này: Q-F10 = A (2026-12-21, 8.2)**, không phải lỗi; ghi trong `SDK.md` và
    `RELEASE_NOTES.md` ở f3. Biên của hai ca (A.7, phần giữ = 0; `keep` = path đứng riêng + hiệu ứng, `mkeep` = path
    nhiều path + hiệu ứng, `all` = `keep` + 64): gradient 187 / 188 / 199 / 200 / 251 / 252 B;
    với bóng: 251 / 252 / 263 / 264 / 315 / 316 B. Dưới `keep` (187, 251) hai cây cùng lùi (`effects_skipped` 1,
    `over_budget` 0, `Ok`); từ `keep`
    tới `mkeep − 1` (188–199, 252–263) HEAD giữ hiệu ứng và bỏ hình sau (`over_budget` 1, `rects_dropped` 1,
    `effects_skipped` 0, `Err(Budget)`), `main` lùi và vẽ đủ (`effects_skipped` 1, `Ok`); từ `mkeep` tới `all − 1`
    (200–251, 264–315) hai cây cùng giữ hiệu ứng, cùng bỏ hình; ở `all` (252, 316) HEAD vẽ đủ (`Ok`, mọi bộ đếm 0),
    `main` vẫn bỏ hình (lợi ích Q-F4).
  - (e) (thêm ở fix7, review r7 mục 1) giới hạn buffer của lớp (`max_buffer_size`) tính theo byte thực của bố cục mới
    (3.1 mục 1, "Giới hạn buffer của lớp"; nguyên tắc Q-F10 = A): ngân sách đủ mà buffer đỉnh 12 B của `main` vượt giới
    hạn thì `main` loại path (`paths_dropped`, không `over_budget`, `render` `Ok`) còn HEAD có thể vẽ (ví dụ r7: `V` = 4,
    `I` = 6, `L` = 40 B); ở khác biệt đầu tiên HEAD rộng hơn, trừ ngoại lệ cận `i32` khi `L` ≥ 24 GiB; sau đó cả hai
    chiều. A.7: ca biên theo bố cục và 6.000 lượt với `L` ngẫu nhiên (lượt có HEAD khắt khe hơn ở khác biệt đầu tiên: 0;
    không buffer nào ghi vượt `L`). Ghi `SDK.md`/`RELEASE_NOTES.md` ở f3 (8.2).
  Test: `a_budget_between_the_two_costs_draws_a_lone_path` (HEAD, offscreen: ngân sách = phần giữ + `8·V + 4·I + 36` đúng
  bằng ⇒ `Ok` và ảnh bằng ảnh ngân sách đủ; thiếu 1 B ⇒ `Err(Budget)`); A/B 6.2 nhóm "ngân sách" (cùng list, cùng ngân sách
  giữa hai mức trên hai cây, từ f3: `main` `Err(Budget)`, HEAD `Ok` và ảnh bằng ảnh ngân sách đủ của `main`; kỳ vọng theo
  từng giai đoạn ở 6.2);
  `a_dropped_neighbour_merges_like_main` (thay test (b) cũ: hai path cùng clip xen một hình chữ nhật bị bỏ vì ngân sách
  ở cả hai cây ⇒ một lượt, một lời gọi, `batches` như `main`, path trước chuyển sang mã hoá nhiều path);
  `pending_store_bytes_are_not_released_within_a_frame` (c);
  `a_failed_render_keeps_store_bytes_in_flight` (c, offscreen, f4; fix7, review r7 mục 3: H2 thường trú; `render` với
  H2 cộng một hình bị bỏ vì ngân sách đặt qua `set_budget` ⇒ `Err(Budget)`, vẫn submit, không `read_back`, mục H2 còn
  bay; rồi `render` một list không path ở ngân sách = phần giữ + byte kho + nhu cầu của list − 1 B ⇒ kho không thu hồi
  được mục còn bay, `Err(Budget)` (hay `R` bị thả), `gpu_bytes_held ≤ max_gpu_bytes`; ngân sách + 1 B ⇒ `Ok`; đối
  chứng: cùng chuỗi nhưng `render` trước thành công (có `read_back`) ⇒ ở ngân sách − 1 B mục được thu hồi, `Ok`; như ca
  offscreen sau `Err` của A.6);
  `empty_meshes_are_admitted_like_main` (f3, CPU qua móc ngân sách: path lưới rỗng `V = 0` ở ngân sách còn đúng 32 B ⇒
  HEAD nhận như `main`, `over_budget` 0, không lượt; `V = 5`, `I = 0` ⇒ xin `12·5 + 32` = 92 B như `main`);
  `a_kept_gradient_can_drop_a_later_primitive` (d; f3, offscreen, ca `gradient_then_rect` của A.7 với số đỉnh và chỉ số đọc
  từ `PathCounters` của một khung ngân sách đủ; QC 1 và 2 của Q-F10: mỗi ngân sách = phần giữ + 187, 188 (biên đủ), 190
  (ví dụ đăng ký), 199, 200, 251, 252 B khẳng định **đúng** `effects_skipped`, `over_budget`, `rects_dropped`, `Ok`/
  `Err(Budget)` theo bảng (d) trên; 188 so với 187 là cặp đủ / thiếu 1 B của việc giữ gradient, 252 so với 251 của vẽ
  đủ; phía `main` của cùng ca kiểm ở A/B 6.2 ca "gradient sát ngân sách");
  `a_kept_shadow_can_drop_a_later_primitive` (d; f3, như trên với ca `shadow_then_rect`: path rồi hình có một bóng rồi
  hình; ngân sách phần giữ + 251, 252, 254, 263, 264, 315, 316 B; `effects_skipped` đếm số bóng bỏ; A/B 6.2 ca "bóng sát
  ngân sách"); biến thể **cửa sổ** của hai test (QC 4: bộ vẽ cửa sổ với cùng list và ngân sách, theo khuôn
  `gpu/window_msaa_tests.rs`): HEAD bỏ hình, đếm `over_budget` 1, `rects_dropped` 1, khung vẫn present
  (`FrameOutcome` báo hết tài nguyên, `SDK.md:587`), không `Err`; trần cứng không vượt: `gpu_bytes_held ≤ max_gpu_bytes`
  sau mỗi khung (QC 4; khuôn test cửa sổ chưa kiểm, 8.3);
  `buffer_limits_follow_the_new_layout` (e; f3, offscreen, ngân sách đủ, giới hạn hạ qua `Gpu::set_path_buffer_limit`,
  path hình chữ nhật tô với `V`, `I` đọc từ `PathCounters`; khuôn `a_path_over_the_buffer_limit_releases_nothing`,
  `offscreen/path_tests.rs:861`): (1) một path đứng riêng: `L` = `max(8·V, 4·I)` ⇒ vẽ; − 1 B ⇒ loại (`paths_dropped`
  1, `over_budget` 0, không thả gì, `Ok`); `L` = `max(12·V, 4·I)` − 1 B (ví dụ r7 với `V` = 4, `I` = 6: 47 B, và 40 B)
  ⇒ vẽ, trong khi `main` loại ở đúng giới hạn đó (hành vi mới, ghi ở `SDK.md`); (2) hai path cùng clip: `L` =
  `max(12·(V + V'), 4·(I + I'))` ⇒ một lượt hai path; − 1 B ⇒ path thứ hai bị loại, path đầu vẽ đứng riêng; (3) ba
  path: biên của lượt nhiều path như `main`; (4) f4: path thường trú ở `L` < `8·V` không được nâng lên (đi đường không
  thường trú, rồi bị loại như (1)).
- **I-F11 Lời gọi vẽ path = lượt `Path` sau gộp; không đổi nghĩa `batches`** (hàng "Số draw call" của WP-PATH mục 7, nghĩa
  giữ theo Q-F6, Q-F4): quy tắc gộp của `BatchPlan::push` không đổi; mỗi lượt `Path` (đứng riêng hay nhiều path) đúng một
  `draw_indexed`. Với **cùng chuỗi primitive được vẽ** ở hai cây (mọi khung trong phạm vi I-F1, và mọi khung mà hai cây vẽ
  cùng tập primitive, kể cả khi có primitive bị cull, rỗng, bỏ hay lỗi), chuỗi lượt (loại, scissor, số primitive) và
  `FrameStats::batches` bằng `main`, cả khi xen giữa hai path cùng clip có: path ngoài scissor, path lưới rỗng, chữ không
  glyph, nhóm clip giao rỗng, nhóm clip mà mọi con bị cull (A.7). Test `lone_paths_follow_the_batch_plan` (CPU, f3: các ca
  trên, cộng path đầu/cuối lớp, xen hình chữ nhật, đổi clip, hai lớp; khẳng định số lượt, số lượt đứng riêng, số lời gọi
  bằng giá trị tính bằng `BatchPlan` của `main` trên chuỗi `push` thực tế) và A/B 6.2 cảnh H5 (so `batches` và bộ đếm
  lời gọi với `main`).
- **I-F12 Lịch sử nâng lên và vòng đời buffer thường trú** (3.1 mục 2):
  - (a) lịch sử: một khoá được nâng ở khung `k + 1` khi và chỉ khi path đó **thực sự được vẽ** không thường trú **như
    path đứng riêng tạm** ở khung đã submit `k` (phép nhận chỗ đứng riêng tạm thành công, sinh lượt; path bị bỏ vì ngân
    sách hay giới hạn buffer không tính, sửa review r6 mục 1; khoá ở trong `cur` khi trần ứng viên còn chỗ) và ở `k + 1`
    lại là path đứng riêng tạm (mở lượt mới), trong trần `PATH_GPU_BYTES` và ngân sách. Phép nâng lên dùng phân loại
    **tạm** lúc nhận chỗ; lịch sử và kho theo phân loại **cuối**: path bị chuyển sang lượt nhiều path thì khoá mà lần nhận
    chỗ đó ghi vào `cur` rời `cur`, mục nó dùng hay vừa nâng bị thả khi không còn lần dùng khác trong lần thử (3.1 mục 0;
    fix8, review r8 chặn, thay ngoại lệ "giữ khoá và mục" của fix7); nên H1 (một lượt nhiều path) có kho 0 mục ở mọi khung
    (D1–D3); số khoá mỗi thế hệ ≤ `MAX_PROMOTION_CANDIDATES`; lịch sử xoá rỗng ở `Low`/`Hidden`, mất device,
    `attach_memory`;
  - (b) thu hồi tự nguyện chỉ chạm mục rảnh có `last_submit ≤ completed`, drop buffer và trả byte ngay; thả bắt buộc (áp
    lực, lỗi scope) drop buffer ngay, byte của mục còn bay vào đợt chờ trả `last_submit`, vẫn tính vào kho, sổ
    và `gpu_bytes_held` (Q-F1) tới khi `completed ≥ last_submit`, rồi về 0; các đợt độc lập, đợt `s` không trả trước mốc
    `s` và không chờ đợt khác; `completed` không bao giờ vượt mốc GPU xong thật: offscreen chỉ tiến ở lần chờ đã thành
    công (`read_back` của `render` `Ok`; `reclaim_textures` trả `Ok(true)`), không ở `Ok(false)` (không chờ,
    `gpu/textures.rs:244-245`) hay `Err` (sửa review r5 mục 1); mục mới có `last_submit = submitted + 1`; mất device thả
    **mọi** mục (kể cả mục chưa
    submit) và **mọi** đợt chờ trả ngay, sổ về 0 (sửa review r4); không mục, không đợt nào của device đã mất còn trong sổ;
  - (c) (viết lại ở fix3) **sổ luôn khớp tài nguyên**: không thao tác nào hoàn tác, nên ở mọi thời điểm, kể cả giữa lần
    thử và sau lần vẽ bị bỏ, bất biến sổ của I-F2 đúng. Lần vẽ bị bỏ trước submit để lại thu hồi đã làm (mục mất: chi phí
    hiệu năng, nạp lại ở khung sau, không đổi ảnh; đếm ở bộ đếm nội bộ `lost_to_discard`, không phải API công khai), để
    mục nâng trong lần đó ở lại như mục thường, và không đổi lịch sử (`cur` của lần thử bị bỏ, thế hệ giữ nguyên); lần thử
    lỗi mà vẫn submit tính là khung;
  - (d) lỗi scope ở lần thử có tạo mục thường trú: mọi mục tạo ở lần thử đó rời kho (chờ trả theo đợt của submit đó);
  - (e) đường cửa sổ không chờ GPU: `completed` chỉ tiến qua callback và `poll(Poll)` (không `Wait`), và **tiến độc lập**
    với GPU timing và với byte chờ trả: callback đăng ký sau mọi submit từ khi kho tồn tại, `poll(Poll)` đầu mọi lần vẽ khi
    kho có mục (3.1 mục 2);
  - (f) (thêm ở fix6, review r6 mục 4) đổi sổ: sổ đang gắn báo đúng byte kho (sống + chờ trả); kho không gắn sổ (sau
    `attach_memory` lỗi) thì không sổ nào báo byte kho; byte chờ trả không mất, không trả sớm khi đổi sổ (thành công hay
    lỗi); GPU giữ thật ≤ byte kho (3.1 mục 2, "Đổi sổ").
  Test (f4): `history_promotes_only_on_consecutive_submitted_frames` (dùng lặp trong cùng khung: không nâng ở khung đó; bỏ
  qua một khung: nâng ở `k + 3`, không ở `k + 2`); `a_rejected_path_is_not_a_promotion_candidate` (a; sửa review r6
  mục 1; offscreen, H2 làm path A: khung 1 ngân sách = phần giữ + 0 B, và ca thứ hai phần giữ + `8·V + 4·I + 36` − 1 B
  (thiếu 1 B) ⇒ A bị bỏ (`paths_dropped` 1), số khoá của `cur` (móc chỉ test) không đổi, sau submit `prev` không có A;
  khung 2 ngân sách đủ ⇒ A vẽ không thường trú, **không** nâng (`buffers_created` không tăng vì kho, kho 0 mục); khung 3 ⇒
  A nâng; đối chứng: khung 1 đủ (phần giữ + `8·V + 4·I + 36`) ⇒ A nâng ở khung 2, dùng mục ở khung 3, như A.6 "ca riêng");
  `a_converted_lone_path_drops_its_history_and_entry` (a; fix8, review r8 chặn, thay
  `a_converted_lone_path_keeps_its_history_and_entry` của fix7; offscreen, list đổi giữa các khung, A và B cùng clip:
  (1) khung 1 `[A]`, khung 2 `[A, B]`, khung 3 `[A]`, khung 4 `[A]` ⇒ khung 2 A được nâng lên rồi chuyển: mục bị thả
  (sau `read_back` kho 0 mục, byte chờ trả 0, `buffers_created` của khung = 2 buffer lớp + 2 của mục, một lượt hai path,
  một lời gọi, ảnh bằng `main`), khung 3 A vẽ không thường trú (`prev` rỗng), khung 4 A nâng lên; (2) khung 1 `[A, B]`,
  khung 2 `[A]`, khung 3 `[A]` ⇒ khoá của A rời `cur` ở khung 1 (móc đếm khoá của `cur` về 0), khung 2 A vẽ không thường
  trú, khung 3 A nâng lên; như A.6 ca chuyển; (3) H1 năm khung từ kho rỗng ⇒ mỗi khung Δ`instance_bytes` 154.400 B, 2
  buffer path, kho 0 mục, `cur` 0 khoá sau mỗi khung (D1–D3, bảng sinh 7.4); (4) H1 sau một khung `[path đầu]` ⇒ khung 2
  tải lên 155.656 B, 4 buffer, kho 0 mục sau `read_back`, khung 3 như (3); (5) list `[A, rect, A, B]` (cùng khoá A vẽ
  đứng riêng rồi bị chuyển trong một khung) ⇒ khoá A ở lại `cur`, mục A (nếu có) không bị thả vì còn lần dùng đứng
  riêng cuối);
  `attach_memory_moves_pending_store_bytes` (f; 3.1 mục 2, "Đổi sổ": ca thành công và ca lỗi);
  `fresh_paths_every_frame_keep_the_history_bounded` (5.000 path đứng riêng mới mỗi khung trong 10 khung: 0 mục nâng, mỗi thế hệ ≤ 4.096 khoá); `the_candidate_cap_defers_the_rest` (5.000 tam giác
  tĩnh đứng riêng, 36 B mỗi lưới, tổng dưới trần 8 MiB: khung 2 nâng đúng 4.096 path đầu theo thứ tự list, khung 3 nâng
  904 path còn lại);
  `pressure_and_device_loss_clear_the_history`; `device_loss_clears_the_store` (sửa review r4; offscreen, móc có sẵn
  `TextureStore::simulate_device_lost`, `gpu/textures.rs:142`: (1) H2 thường trú, mất device ⇒ lần `render` kế trả
  `Error::Device`, kho 0 mục, byte chờ trả 0, sổ `macon.path_gpu` 0; (2) tổ hợp review r4: lần vẽ đầu có atlas đầy
  (`fill_atlas`) nâng H2 lên rồi bị bỏ (mục ở lại, `last_submit = submitted + 1`), rồi mất device ⇒ như (1), không đợt
  chờ trả nào còn; (3) mất device khi kho còn đợt chờ trả của một lần thả bắt buộc ⇒ đợt bị xoá, sổ 0);
  `fit_memory_releases_the_store_under_the_gpu_lock` (3.1 mục 2, "Khoá GPU khi thả kho ngoài lần vẽ");
  `evicted_bytes_stay_counted_until_the_gpu_is_done` (offscreen: một `render`
  trả `Err(Budget)` vẫn submit mà không `read_back` (H2 thường trú, đang dùng nên ghim, cộng một hình chữ nhật bị bỏ vì
  ngân sách đặt qua `set_budget`), nên
  `completed < last_submit`; thu hồi tự nguyện qua móc ⇒ từ chối (mục còn bay), kho và sổ không đổi;
  `set_memory_pressure(Hidden)` (thả bắt buộc) ⇒ buffer bị drop, byte chờ trả = cỡ mục, `gpu_bytes_held` không giảm;
  `render` thành công kế ⇒ sau `read_back` byte chờ trả 0; đối chứng: thu hồi qua móc sau một `render` thành công ⇒ drop
  và trả ngay);
  `reclaim_without_pending_textures_keeps_completion` (sửa review r5 mục 1; offscreen: H2 thường trú, một `render` trả
  `Err(Budget)` vẫn submit mà không `read_back` (như ca dưới), nên mục còn bay; rồi `render` với ngân sách mà đích không vừa
  cả sau thang (`offscreen.rs:750-763`), khi **không** có texture đã huỷ nào chờ: `reclaim_textures` trả `Ok(false)`,
  không chờ GPU (`TextureStore::idle_count` không đổi), `render` trả `Err(Budget)` ở `:764-771`, trước mọi vẽ và submit
  (nên không có `read_back` nào làm mốc tiến hợp lệ) ⇒ `completed` không đổi, mục vẫn không thu hồi tự nguyện được, byte
  chờ trả không giảm; ca đối chứng: huỷ một texture trước đó ⇒ `Ok(true)`, `idle_count` +1, `completed` =
  `submitted`, mục thu hồi được); `pending_waves_release_by_submit_index` (CPU, móc đặt `completed`: ba đợt chờ ở submit 3, 5, 7; `completed` = 5 ⇒ trả
  đúng hai đợt đầu, đợt 7 còn; callback tới theo thứ tự 7 rồi 3 ⇒ `completed` = 7 nhờ `fetch_max`, trả hết; không đợt nào
  trả trước mốc của nó); `submitted_work_done_advances_completion` (GPU thật, native: chuyển sang **f3**, cổng riêng; 3.1 mục 2, 8.3);
  `a_discarded_attempt_keeps_the_history` (atlas glyph đầy ở lần vẽ đầu, ép bằng móc có sẵn `fill_atlas`,
  `gpu/text_render.rs:326`, không có thu hồi: lịch sử và kho giống trước lần vẽ đó, mục nâng trong lần đó ở lại; khung đó
  tính một lần cho luật liên tiếp);
  `a_discarded_attempt_keeps_evictions_final` (thay `a_discarded_attempt_restores_evicted_meshes` của r3; offscreen, hai
  mục thường trú, ngân sách giảm qua `set_budget` để đầu lần vẽ thu hồi một mục và thang ngân sách thu hồi mục còn lại,
  cùng lần vẽ đầu có atlas đầy: ngay sau mỗi thu hồi, byte sổ = Σ cỡ buffer trong bảng tra + chờ trả và buffer đã drop
  (móc đếm buffer kho giữ); sau `discard_frame` hai mục không trở lại, `lost_to_discard` = 2; lần vẽ lại đi đường không
  thường trú cho hai path đó, ảnh bằng ảnh kho tắt; hai khung sau nâng lại theo luật thường);
  `completion_advances_without_gpu_timing_or_pending_bytes` (I-F12 (e), sửa review r3: test không dựng được surface thật
  (test của `gpu/surface.rs` chỉ kiểm logic, không có surface trên CI), nên f4 tách hàm "đầu lần vẽ cửa sổ" của kho
  (`PathGpuStore::begin_window_attempt`, tên do f4 đặt) mà bộ vẽ cửa sổ gọi, và test gọi đúng hàm đó trên device thật của
  offscreen: GPU timing tắt (`FrameTimer` không có bộ đo nào), kho có một mục rảnh, không có byte chờ trả, submit qua
  queue không có lần chờ nào; khẳng định trong số lần gọi có giới hạn `completed` tiến tới chỉ số submit chỉ nhờ
  `poll(Poll)` của kho, không có `poll(Wait)`, và mục rảnh trở thành thu hồi được; test nguồn
  `window_path_sources_never_wait_for_the_gpu` (`gpu/frame_timer.rs:438-460`) hôm nay chỉ khẳng định các tệp trong danh
  sách không chứa `wait_indefinitely`/`PollType::Wait` (sửa ở fix5: bản trước ghi test đó khẳng định lời gọi), nên f4
  thêm `path_store.rs` vào danh sách và thêm khẳng định nguồn mới: `gpu/surface.rs` gọi `begin_window_attempt`);
  `a_scope_error_evicts_meshes_created_in_the_attempt` (cờ lỗi tiêm `force_scope_error`, `offscreen.rs:606`).

### 4.1 Trình tự bước của thao tác kho và phép nhận chỗ (fix10, review r10)

Lớp lỗi lặp r6–r10: mô hình chép sai **trình tự** hay **điều kiện** của mã thật (lần dùng mục bị từ chối trước khi chạy
thang, phép nâng lên thiếu phía CPU, lần chờ xoá cả khoản chưa tới mốc, `Room` chỉ thả ô rảnh khi thả xong sẽ đủ).
Cách bám mã thay đổi ở fix10: mỗi thao tác kho hay nhận chỗ là **một chuỗi bước**, ghi dưới đây kèm chỗ trong mã thật
(cây `c1f5059`, đọc bằng Strix 0.2.12: `body`, `refs`) hay trong thiết kế f4 (mã chưa có). Bảng này **sinh** từ
`STEPS` của mô hình (`step_table()`); `--check` so từng ô (tên, thứ tự, chỗ trong mã, việc làm) và tự kiểm bằng đột
biến (bỏ từng hàng, đổi chỗ từng cặp hàng kề nhau của bản chép). Mô hình **chạy** đúng chuỗi đó (`run_steps`): bước `b`
của thao tác `t` là phương thức `t__b` (`--check` đòi tập phương thức `t__*` bằng tập bước, không thiếu, không thừa);
bước trả `AGAIN` quay về bước đầu (vòng lặp của mã thật); bước trả kết cục kết thúc thao tác; bảng hết mà không có kết
cục là lỗi. Sau **mỗi bước** mô hình kiểm các bất biến phải giữ cả giữa thao tác: GPU giữ thật ≤ sổ (không byte nào
trả khi buffer còn sống), mốc kho ≤ mốc GPU xong, khoá ghim có mục trong bảng tra. A.9 chạy mỗi thao tác trên các ca
viết tay (kỳ vọng tính tay từ mã ở cột thứ tư; mỗi ca quan sát kết cục **và** tài nguyên sau thao tác, kể cả khi từ
chối) và đòi **mọi** đột biến bước (bỏ một bước; đổi chỗ hai bước kề nhau) đỏ ở ít nhất một ca của thao tác đó, cùng
các đột biến có tên `no_cpu_limit`, `no_gpu_limit` (bỏ một phía của `Accounting::fits`), `wait_clears_deferred` (lần
chờ xoá hết khoản chờ), `release_only_if_enough` (`Room` bản trước), và (fix11, review r11) `budget_after_begin` (ca gán
ngân sách sau `begin`, bỏ qua thu hồi đầu khung của I-F4 (c)), `cpu_no_reserved`, `cpu_no_pending`, `cpu_no_used_here`,
`cpu_no_demand` (bỏ một số hạng ở phía CPU của `Accounting::totals`), và (issue #205) `gpu_no_pending` (bỏ
`pending_instance` ở phía GPU). Mọi phép so ngân sách của mô hình đi qua **một** hàm `totals()` chép `Accounting::totals`,
có phép kiểm tĩnh (phụ lục A, A.9). Mọi ca mở lần thử qua một hàm chung
(`a9_begin_frame`: ngân sách đặt trước `begin`), có phép kiểm tĩnh (AST) và cờ vòng đời (phụ lục A, A.9). Số dòng của
cột thứ tư đối chiếu lại một lượt ở fix11 (review r11 mục nhỏ: bản fix10 lệch ở `gpu/textures.rs`, `gpu/draw.rs`,
`gpu/admit.rs`, `offscreen.rs`, `gpu/targets.rs`, `resource/mod.rs`) bằng Strix 0.2.12 (`body`, `refs`, `outline`) ở
`origin/main` `c1f5059` (= cây của bảng). `room` là phép nhận chỗ của **mã hiện có**
(`main`, f3; A.7), `admit` là phép đó cộng bước `store` của f4. Bước `wait` của `reclaim` gộp `check_health` với
`wait_idle` (mất device ⇒ `Err`, không đổi gì: trong mô hình không có lần chờ, mất device là thao tác riêng).

<!-- bảng sinh trình tự bước (4.1): bắt đầu -->
| Thao tác | # | Bước (phương thức) | Mã thật (`c1f5059`) hay thiết kế | Việc làm |
|---|---|---|---|---|
| `use` | 1 | `pin` (`use__pin`) | f4 (3.1 mục 2, «Ghim và chỗ trong trần») | ghim mục cần dùng TRƯỚC thang (nhớ đã ghim trước chưa): thang không thu hồi được chính nó |
| `use` | 2 | `admit` (`use__admit`) | bảng `admit` | phép nhận chỗ thường 36 B instance (CPU và GPU) qua thang |
| `use` | 3 | `settle` (`use__settle`) | f4 | từ chối ⇒ bỏ ghim vừa thêm (thu hồi đã làm không hoàn tác); kết cục |
| `promote` | 1 | `cap` (`promote__cap`) | f4 (3.1 mục 2, «Ghim và chỗ trong trần» (1); I-F4 (b1)) | byte kho + lưới > trần ⇒ thu hồi tự nguyện LRU mục rảnh trả ngay được tới khi vừa; vẫn vượt ⇒ từ chối |
| `promote` | 2 | `budget` (`promote__budget`) | `resource/mod.rs:503-506` (`Accounting::fits`; `totals` `:511-525`); I-F4 (b2) | `Demand { gpu: lưới, instance: 36 }` vừa CPU VÀ GPU, không thả gì; không vừa ⇒ từ chối |
| `promote` | 3 | `create` (`promote__create`) | f4 (`create_buffer_init`) | tạo buffer và mục (`last_submit = submitted + 1`), byte kho += lưới, ghim, byte khung += 36; nâng lên |
| `admit` | 1 | `fits` (`admit__fits`) | `gpu/draw.rs:1736-1738`; `gpu/admit.rs:221`, `:226` | vừa CPU và GPU (`headroom`; `Admission::Fits`) ⇒ nhận, byte khung += n |
| `admit` | 2 | `gpu_short` (`admit__gpu_short`) | `gpu/draw.rs:1740`, `:1746`; `gpu/admit.rs:134-137`, `:228`; `resource/mod.rs:496-499` | phía GPU (gồm `R`) không thiếu, tức chỉ thiếu CPU ⇒ từ chối, không thả gì |
| `admit` | 3 | `pool` (`admit__pool`) | `gpu/draw.rs:1741-1744` (`release_next_idle`, `gpu/targets.rs:384-389`); `gpu/admit.rs:139-146` | thả bậc ô rảnh kế của pool; có ⇒ xét lại từ bước đầu |
| `admit` | 4 | `store` (`admit__store`) | f4 (3.1 mục 2, «Sổ và ngân sách», thang (2)) | thu hồi tự nguyện mục kho rảnh trả ngay được kế (LRU, không ghim); có ⇒ xét lại từ bước đầu |
| `admit` | 5 | `scene` (`admit__scene`) | `gpu/admit.rs:227-228`, `:237-242` (`FitsAfterShed`, `NoFit { scene_short }` ⇒ `shed_scene`) | `R` sống ⇒ thả `R` (cả khi rồi vẫn từ chối); xét lại từ bước đầu |
| `admit` | 6 | `reject` (`admit__reject`) | `gpu/draw.rs:1746`; `gpu/admit.rs:228` | từ chối (`over_budget` + 1) |
| `room` | 1 | `fits` (`room__fits`) | `gpu/draw.rs:1736-1738`; `gpu/admit.rs:221`, `:226` | vừa CPU và GPU ⇒ nhận |
| `room` | 2 | `gpu_short` (`room__gpu_short`) | `gpu/draw.rs:1740`, `:1746`; `gpu/admit.rs:134-137`, `:228` | chỉ thiếu CPU ⇒ từ chối, không thả gì |
| `room` | 3 | `pool` (`room__pool`) | `gpu/draw.rs:1741-1744`; `gpu/admit.rs:139-146` | thả bậc ô rảnh kế (thả là thật cả khi cuối cùng từ chối); có ⇒ xét lại từ bước đầu |
| `room` | 4 | `scene` (`room__scene`) | `gpu/admit.rs:227-228`, `:237-242` | `R` sống ⇒ thả `R`; xét lại từ bước đầu |
| `room` | 5 | `reject` (`room__reject`) | `gpu/draw.rs:1746`; `gpu/admit.rs:228` | từ chối |
| `release` | 1 | `unlink` (`release__unlink`) | f4 (3.1 mục 2, «Thu hồi là quyết định thật», «Handle ngoài bảng tra») | tách mục khỏi bảng tra và tập ghim, drop `wgpu::Buffer` (GPU chưa xong `last_submit` ⇒ wgpu còn giữ bộ nhớ) |
| `release` | 2 | `refund` (`release__refund`) | f4 (như byte chờ trả của texture, 3.1 mục 2) | `last_submit ≤ completed` ⇒ trả byte ngay; không ⇒ vào đợt chờ trả `last_submit` |
| `reclaim` | 1 | `pending` (`reclaim__pending`) | `gpu/textures.rs:244-246` | `pending_release() == 0` ⇒ `Ok(false)` ngay: không chờ, không đặt mốc |
| `reclaim` | 2 | `wait` (`reclaim__wait`) | `gpu/textures.rs:247-248` (`check_health`, `wait_idle` `:608`) | chờ GPU xong mọi việc đã gửi; wgpu bỏ khoản đã drop có mốc ≤ mốc xong, giữ khoản của lần thử chưa submit |
| `reclaim` | 3 | `idle` (`reclaim__idle`) | `gpu/textures.rs:249-250` (`gpu_idle`, `Ok(true)`); kho: f4 | sổ texture trả byte chờ; kho `completed ← submitted`, trả đợt tới mốc; `Ok(true)` |
| `read_back` | 1 | `wait` (`read_back__wait`) | `offscreen.rs:885-889` (`poll(wait_indefinitely)`, `:888`) | như bước `wait` của `reclaim` |
| `read_back` | 2 | `idle` (`read_back__idle`) | `offscreen.rs:524` (`gpu_idle` khi `render` `Ok`); kho: f4 | như bước `idle` của `reclaim` |
| `poll` | 1 | `learn` (`poll__learn`) | f4 (3.1 mục 2, «Mốc submit và mốc xong» (ii): `poll(Poll)`, đọc `AtomicU64`) | kho biết mốc GPU xong: `completed ← mốc của callback` |
| `poll` | 2 | `waves` (`poll__waves`) | f4 | trả các đợt chờ trả có mốc ≤ `completed` |
<!-- bảng sinh trình tự bước (4.1): hết -->

## 5. Các bước (PR nhỏ, tuần tự)

Cỡ gồm test: S < 300 dòng, M 300–700, L > 700. **Cổng chung mỗi bước** (home1, `remote-check.sh`): `cargo fmt --check`,
`cargo clippy --workspace --all-targets --locked -- -D warnings`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
--locked`, `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --test-threads=1` (một tiến trình GPU, không chạy song song),
`cargo check --target wasm32-unknown-unknown` với `-D warnings`, `python3 tools/check_boundaries.py`,
`generate_codemap --check`, `check_user_docs.py`, 0 dòng `SKIPPED:`. Mọi lượt đo chạy một mình trên home1.

| Bước | Nội dung và tệp | Test đỏ trước (hay khẳng định) | Cổng riêng | Cỡ |
|---|---|---|---|---|
| **f0** | **Đăng ký đo, không đổi sản phẩm.** Sau khi #171 merge và home1 yên (C-F6; chủ dự án 2026-12-21). Thêm vào kit `changes/WP-PATH-perf` (hoặc kit mới `changes/WP-PATH-PERF2-perf`, PM chọn): cảnh S1 (H3 dịch +1 dp mỗi khung), khởi động ≥ 3 khung trước mọi cảnh `hit` (để kho nâng lên), khối `hit`/`miss`/`scroll` đảo thứ tự theo vòng (bài học b9 fix1), probe `tess` thêm `chart-fill-{10k,20k}-{s1,s2}` (cùng `chart_fill(n, 11, FULL)` như `poly-fill-10k-*` của b9) gọi **đúng** `Path::tessellate` và `work_split` có sẵn, **không** móc ép hướng (mục 5, "Probe theo cây"); bộ điều khiển A/B `changes/WP-PATH-PERF2-ab/` (6.2: `path_ab.rs`, `ab_hooks_base.rs`, `prepare_ab.sh`; JSON có `path_batches_expected`, `path_draw_calls`; nhóm "ngân sách" có lượt đối chứng ngân sách đủ và hai ca "gradient sát ngân sách", "bóng sát ngân sách" với kỳ vọng theo Q-F10 = A đăng ký trước mọi lượt đo; quét S-Q10 theo đặc tả duy nhất ở 8.2, cảnh và mức đã ghim ở đó); parser đọc ngưỡng của mục 7 **nguyên văn** | test của parser (ngưỡng mục 7, ba kết luận, khoá mới; khoá `chart-fill-*` có `result=err` trên cây chưa có f2 là trạng thái chờ, không phải `RUN_FAILED`) | Lượt thử kit và A/B (`main` với chính nó: đúng kỳ vọng hàng f0 của bảng 6.2) trên home1 (số không dùng); commit đăng ký trước mọi lượt đo; `git diff` của `crates/*/src` rỗng | S |
| **f1** | H-5: `docs/SDK.md` mục 5 (`:424-437`), rustdoc `headless::run`, `HeadlessRunner::run`, comment `headless.rs:1317` | `headless_stops_at_a_path_over_the_work_cap` (sao `{363/181}`, bị trần cặp xa từ chối ở mọi hướng quét: `run` trả `Err(Budget)` ở khung 1, `on_frame` không gọi). **Khẳng định hành vi có sẵn**, không đỏ trước: ghi rõ trong PR. Q-F2 = (a): không thêm cấu hình, không đổi mặc định | `check_user_docs.py` | S |
| **f2** | H-3: `graphics/path.rs` (`sweep_activity` theo trục, `plan`: quét ngang khi `u_dọc > U_PATH`, đếm lần hai cộng dồn), móc `#[cfg(test)]` ép hướng; `SDK.md:339`, `RELEASE_NOTES.md` "Thay đổi hành vi" (ghi cả: không bảo đảm mọi path lớn đều vẽ được, Q-F3) | `chart_fill_is_accepted_by_a_horizontal_sweep` (10.000 đoạn: `main` `Err(Budget)`; sau: `Ok`, công = giá trị tính trong test bằng `A_x` vét cạn); `fills_within_the_cap_keep_the_vertical_mesh` (2.000 `fill_cases`, 3 ô tô của golden `path_*`, biểu đồ 1.000: lưới giống từng bit lưới ép dọc); `horizontal_activity_matches_a_brute_force_count`; `the_second_activity_count_is_charged`; `horizontal_fills_pass_the_winding_oracle` (2.000 ca ép ngang: Oracle 2 0 lệch, I-P8 nghiêm ngặt ở `offset = 0`); `a_path_over_the_cap_both_ways_is_still_a_budget_error` (tô Bézier 1.000 cubic `s1`; biểu đồ 30.000 đoạn); `the_sweep_choice_follows_the_cap_boundaries` (Q-F3 "kiểm các biên quyết định": trần truyền vào hàm nội bộ `#[cfg(test)]` của `plan`, `U_PATH` sản phẩm giữ nguyên; với một path cố định: trần = `u_dọc` ⇒ quét dọc, lưới bằng `main`; trần = `u_dọc − 1` ⇒ thử quét ngang; trần = `u_ngang` gồm lần đếm thứ hai ⇒ `Ok` ngang; trần = `u_ngang − 1` ⇒ `Err(Budget)`); GPU `chart_fill_draws_and_matches_the_reference` (G-1/G-2 trên lưới quét ngang) | A/B 6.2 (ảnh path không đổi; chỉ ca mới vẽ thêm) | M |
| **f3** | H-1 bố cục cho path đứng riêng: `gpu/draw.rs` (đứng riêng theo lượt thực tế: path mở lượt là đứng riêng tạm, chuyển sang mã hoá nhiều path khi path thứ hai gộp vào, phép nhận chỗ gồm phần chuyển; `LayerBuild` thêm `PathDraw`, buffer đỉnh 8 B và byte bản ghi instance, `encode_pass` mỗi lượt đứng riêng một `draw_indexed` có `base_vertex` và `first_instance`, cận `i32` cho buffer 8 B, `frame_bytes` theo loại), `gpu/batch.rs` (`Batch::paths`; quy tắc gộp không đổi), `gpu/path.rs` (`write_ndc`, chỉ số thô; `write_mesh` giữ cho lượt nhiều path), `gpu/pipeline.rs` (pipeline thứ hai, tạo lười: buffer 0 stride 8 `Vertex`, buffer 1 stride 4 `Instance`; `gpu/path.wgsl` không đổi); lưới rỗng xin chỗ như `main` (3.1 mục 0); `changes/WP-PATH-PERF2-ab/ab_hooks_lone.rs` (adapter A/B của cây có bộ đếm lời gọi path, 6.2); `SDK.md:336` và mục ngân sách sát với gradient hay bóng, `RELEASE_NOTES.md` "Thay đổi hành vi (không đổi chữ ký)" (giá path đứng riêng và hệ quả I-F10 (d) theo Q-F10 = A; giới hạn buffer theo bố cục mới, I-F10 (e), `SDK.md:341`; nội dung dòng ở 8.2) | `ndc_bytes_match_the_interleaved_encoding` (CPU, lưới ngẫu nhiên, dịch lẻ 1/256 px, cỡ đích 1–8192: từng bit); `lone_paths_follow_the_batch_plan` (CPU, I-F11: đứng riêng ⇔ lượt `Path` thực tế có một path khi đóng; ca: path đầu/cuối lớp, xen hình chữ nhật, đổi clip, hai lớp, và xen giữa hai path cùng clip: path ngoài scissor, path lưới rỗng, chữ không glyph, nhóm clip giao rỗng, nhóm clip mà mọi con bị cull ⇒ một lượt như `main`, như A.7); `a_merging_path_converts_the_lone_one` (path thứ hai gộp vào: phần đuôi đứng riêng của path trước bị cắt, cả hai ghi bằng `write_mesh`, byte khung = `12·V + 4·I + 32` mỗi path; biên ngân sách đúng bằng phần của path mới cộng phần chuyển ⇒ gộp, thiếu 1 B ⇒ path mới bị bỏ và path trước vẫn đứng riêng); `two_paths_share_one_draw_and_keep_colours` (có sẵn, giữ nguyên: lượt nhiều path vẫn một lượt, một lời gọi); `lone_paths_keep_their_records` (hai path đứng riêng xen một hình chữ nhật trong một lớp, không thường trú: màu đúng, path thứ hai có `base_vertex` ≠ 0 và `first_instance` = 1); `path_draw_calls_equal_merged_batches` (bộ đếm lời gọi `draw_indexed` của path, chỉ test: H1 ⇒ 1, H4 ⇒ 100, H5 ⇒ 1 mỗi biến thể, list trộn ⇒ đúng số lượt `Path`; I-F11); `frame_bytes_are_8v_4i_36` (path đứng riêng: biên ngân sách đúng bằng ⇒ `Ok`, thiếu 1 B ⇒ `Err(Budget)`; sửa số của `short_budget_drops_a_path_and_errs`, vốn một path đứng riêng); `multi_path_batches_keep_the_main_cost` (lượt hai path: biên `12·V + 4·I + 32` mỗi path như `main`); `a_budget_between_the_two_costs_draws_a_lone_path` và `a_dropped_neighbour_merges_like_main` (I-F10 (a), I-F11); `empty_meshes_are_admitted_like_main` (3.1 mục 0); `a_kept_gradient_can_drop_a_later_primitive` và `a_kept_shadow_can_drop_a_later_primitive` (I-F10 (d), QC của Q-F10: biên đủ và thiếu 1 B, bộ đếm đúng, biến thể cửa sổ); `vertex_base_is_capped_at_i32`; `buffer_limits_follow_the_new_layout` (I-F10 (e), PF-29: giới hạn buffer theo byte thực của bố cục mới, biên theo bố cục và khi chuyển, ví dụ review r7); `path_counters_stay_within_u32` (CPU, PF-29, 3.1 mục 1 "Bộ đếm": chặn `u32` trước phép nhận chỗ, ca `index_u32` và `index_u32_edge`; f4 thêm ca `r8`); `path_wgsl_is_unchanged` (SHA-256 của `gpu/path.wgsl` bằng của `main`, ghi trong PR); `first_instance_reads_the_record_on_this_adapter` (GPU: ba path đứng riêng, `first_instance` 0, 1, 2, ba màu khác nhau, so từng pixel tâm; in tên adapter); `submitted_work_done_advances_completion` (GPU thật, 3.1 mục 2: submit, đăng ký `on_submitted_work_done`, chỉ `poll(Poll)` lặp có giới hạn ⇒ callback tới, mốc = chỉ số submit; in tên adapter; kiểm hành vi wgpu 31.0.1 trước khi f4 dựa vào nó) | **A/B 6.2: 100 % ảnh giống từng byte `main` trong phạm vi I-F1, `batches` bằng `main` ở mọi khung trong phạm vi đó (gồm H5)**; **`submitted_work_done_advances_completion` `ok` trên home1 (llvmpipe) và CI (lavapipe, WARP)**, không `SKIPPED`; thiếu ⇒ f4 dùng đường lùi của 3.1 mục 2 và báo PM; `rt1_ab` 82/82 + bộ đếm (I-F3); **`first_instance` chạy thật trên WARP** (chủ dự án 2026-12-21): log job `check (windows-latest)` của PR có tên adapter WARP và `first_instance_reads_the_record_on_this_adapter` cùng `lone_paths_keep_their_records` là `ok`, không `SKIPPED`; job đó không đặt `MACON_REQUIRE_GPU` và WP này không đổi `.github`, nên PR dẫn nguyên văn dòng log; thiếu ⇒ f3 không merge, báo PM | M |
| **f4** | H-1 thường trú: mới `gpu/path_store.rs` (`PathGpuStore`, `ResidentKey`, nâng lên, ghim, LRU, áp lực, mất device), `gpu/draw.rs` (`place_path` tra kho, `PathDraw` trỏ buffer thường trú), phép nhận chỗ thả mục rảnh của kho (theo Q-F1), `gpu/context.rs` (đăng ký sổ lười; `store_wants_fit`, `fit_store_memory` trong khoá GPU), `offscreen.rs` (`fit_memory` lấy khoá khi kho cần thả; `lost_attempt` thả kho), CODEMAP; `changes/WP-PATH-PERF2-ab/ab_hooks_store.rs` (adapter A/B của cây có kho, 6.2); thêm `path_store.rs` vào danh sách của `window_path_sources_never_wait_for_the_gpu` | `a_static_path_is_promoted_on_its_second_frame` (khung 1 không thường trú, khung 2 +2 buffer mỗi path nâng lên, từ khung 3: 1 buffer path mỗi lớp (bản ghi instance), Δ`instance_bytes` = 36·P); `a_scrolling_path_is_never_promoted` (I-F7); `resident_key_follows_offset_size_and_scale`; `resident_images_equal_non_resident_images` (móc tắt kho, `Off`/`X4`/`Auto`); `store_stays_within_its_cap` (trần nhỏ qua móc); `store_bytes_are_reported_and_budgeted`; `shrinking_the_budget_evicts_the_store_on_the_next_frame` (I-F4 (c)); `budget_admission_releases_idle_resident_meshes_first`; `a_resident_use_runs_the_ladder_before_dropping` (fix10, review r10 mục 1: hai mục A, B, GPU đã xong; vẽ A ở ngân sách vừa đủ cả hai ⇒ dùng A, không thả; ngân sách = byte giữ ⇒ thang thu hồi B, dùng A; fix11, review r11 chặn: `set_budget` đặt trước `render`, nên thu hồi đầu khung của I-F4 (c) chạy trước thang; A, B cùng lưới M B, B dùng gần đây hơn: ngân sách M + 35 (dưới byte giữ) ⇒ đầu khung thu hồi A (LRU), A vẽ không thường trú, thang thu hồi B vẫn thiếu 1 B ⇒ path bị bỏ, `over_budget` +1, kho rỗng; B còn bay (móc đặt `completed` < `last_submit` như `budget_admission_releases_idle_resident_meshes_first`), ngân sách = byte giữ + 35 ⇒ thang không thu hồi được ⇒ path bị bỏ, `over_budget` +1, A và B còn, A không ghim; bảng 4.1 `use`, ca A.9 cùng tên); `promotion_checks_cpu_and_gpu_budgets` (fix10, review r10 mục 2: biên đủ và thiếu 1 B **riêng** ở `max_cpu_bytes` (36 B) và ở `max_gpu_bytes` (lưới + 36 B), mỗi ca kiểm `resident_len` và `over_budget`; thiếu CPU không thả gì); `pressure_low_and_hidden_release_the_store`; `device_loss_clears_the_store` (gồm nâng lên → lần thử bị bỏ → mất device); `fit_memory_releases_the_store_under_the_gpu_lock` (hai luồng, khoá GPU); `path_free_lists_never_create_the_store`; `retained_equals_direct_with_resident_paths` (F == D); `a_path_free_list_after_resident_paths_keeps_only_store_bytes` và `a_path_free_list_with_in_flight_store_bytes_is_i_f10_c` (I-F3 (b), phạm vi ngân sách); `reclaim_without_pending_textures_keeps_completion` (I-F12 (b), PF-26); `store_ledger_matches_live_buffers_after_every_operation` (I-F2); `a_rejected_path_is_not_a_promotion_candidate` (I-F12 (a), PF-27); `a_converted_lone_path_drops_its_history_and_entry` (I-F12 (a), luật chuyển fix8 của 3.1 mục 0, H1 0 mục; PF-27); `path_draw_handles_drop_before_store_bytes` (fix9, 3.1 mục 2 "Handle ngoài bảng tra": handle của `PathDraw` drop trước khi kho trả byte, ở phép chuyển và khi mất device giữa lần thử); `a_layer_of_only_resident_paths_draws_like_main` và `has_path_counts_resident_lone_paths` (3.1 mục 1, "Lớp chỉ có path thường trú": số mẫu `Msaa::Auto`, probe, pipeline); ca `r8` của `path_counters_stay_within_u32` (lượt thường trú không cộng vào bộ đếm vật lý); `a_failed_render_keeps_store_bytes_in_flight` (I-F10 (c) offscreen sau `render` `Err`); `attach_memory_moves_pending_store_bytes` (I-F12 (f), PF-28: đổi sổ thành công và lỗi khi kho còn byte chờ trả); các test I-F12 (lịch sử, trần ứng viên, byte chờ trả, đợt chờ theo mốc submit, lần vẽ bị bỏ, lần vẽ bị bỏ có thu hồi, mốc tiến không cần GPU timing hay byte chờ trả, lỗi scope; mục 4) | A/B 6.2 100 %; I-F2 bằng bộ đếm | L |
| **f5** | H-4: `graphics/stroke_deviation.rs` (`#[cfg(test)]`), tập nét UI (3.4) | `tool_reproduces_the_recorded_mismatch_sets` (I-F9 (a): R1, R2; cổng cứng), `tool_reproduces_the_b1_fix1_sweep` (R3; lệch ⇒ dừng, báo PM), `tool_reports_an_exact_offset_rectangle` (I-F9 (b1)), `tool_bounds_an_offset_circle` (I-F9 (b2)), `tool_measures_coverage_outside_any_band` (I-F9 (b3)); `ui_stroke_fixtures_are_the_registered_ones` (11 mã của 3.4, 220 + 220 lưới, bán kính nhỏ nhất của `UI-S` = 0,5 dp); `ui_stroke_deviation_is_recorded` (in số 220 lưới `Round/Round` và 220 đối chứng, không ngưỡng: quyết định theo D7) | Số vào mục 9; quy tắc D7 áp đúng như đăng ký | M |
| **f6** | Kit đột biến: thêm PF-1..PF-29 (6.3) vào `changes/WP-PATH-mutations/run.py` (cách chạy như b8) | — | ≥ 24/29 `KILLED` (f4 vắng: ≥ 10/12, bỏ 17 PF của kho), nền `PASS` | M |
| **f7** | Đo theo mục 7 (hai lượt ABBA, một lượt probe), một mình trên home1; kết luận ghi mục 9 | — | Mục 7 | M |

**Thứ tự và phụ thuộc (Q-F7, PM quyết 2026-12-20; chủ dự án 2026-12-21: f0 sau #171 và khi home1 yên, f2..f5 sau WP-LAYER
b4).** WP-LAYER b4 sửa cùng vùng ghi đỉnh path (`gpu/path.rs`, `gpu/draw.rs`, C-F7), nên mọi bước đụng mã path chờ nó
merge, và cây B của A/B được ghim lại sau đó (6.2). Trạng thái 2026-12-24: b4 chưa merge (PR #199 đóng, không merge; điều
kiện mở lại theo dõi ở #241), nên f2..f5 đang chờ. Quyết định của chủ dự án mà mỗi bước cần (sửa review r2b) ghi ở cột giữa:

| Bước | Bắt đầu khi | Lý do |
|---|---|---|
| f0 | #171 (kit b9) đã merge **và** home1 yên **và** Q-F10 đã quyết (có: A, 2026-12-21; kỳ vọng ca "gradient sát ngân sách" và "bóng sát ngân sách" của 6.2 theo A) **và** Q-F12 đã quyết (có: 2026-12-24; tập S-Q10 đăng ký 53 cảnh, không có hai ca đó) | chỉ tài liệu và kit đo; không đổi `crates/*/src` |
| f1 | ngay (độc lập); Q-F2 = (a) đã có (2026-12-21) | chỉ tài liệu và một test khẳng định hành vi có sẵn |
| ghim lại B | WP-LAYER b4 đã merge; làm xong trước commit sản phẩm đầu tiên của f2, f3, f5 | B1 của 6.2 "Lịch ghim cây B": A/B chỉ đo PERF2, không lẫn WP-LAYER |
| f2 | f0 đã commit đăng ký **và** WP-LAYER b4 đã merge **và** đã ghim lại B **và** Q-F3 duyệt (có, 2026-12-21) | đổi hành vi: path hôm nay bị từ chối nay vẽ được |
| f3 | f0 đã commit đăng ký **và** WP-LAYER b4 đã merge **và** đã ghim lại B **và** Q-F4 duyệt (có, 2026-12-21) **và** Q-F5 (không, 2026-12-21) **và** Q-F10 (A, 2026-12-21) | đổi số công khai của byte khung; cùng vùng `gpu/path.rs`/`gpu/draw.rs` với b4 |
| f4 | f3 đã merge **và** Q-F1 duyệt (có, 2026-12-21) **và** ADR cho kho GPU đã duyệt và merge (có: ADR 0015 sửa 15 (PR #206, merge 2026-12-22, `938c9fd`)) **và** WP có đủ test resident/MSAA/byte đã duyệt (8.2, "điều kiện chặn của f4"; thiếu thì f4 không merge) | kho thường trú tính vào ngân sách; loại tài nguyên theo hàng riêng của ADR 0015 QĐ-3 (`:139`) |
| f5 | f0 đã commit đăng ký (D7) **và** WP-LAYER b4 đã merge **và** đã ghim lại B | PM xếp f2..f5 sau WP-LAYER b4 |
| f6 | f2, f3, f5 đã merge, và f4 đã merge hoặc PM chọn dừng ở f3 (khi đó bỏ PF của kho) | kit đột biến chạy trên mã đã có |
| f7 | f6 xong | đo cuối, theo bộ nghiệm thu của nhánh đã chọn (mục 7) |

**Phương án lùi.** f1 vô hại một mình. f2 độc lập với f3/f4 về mã. f3 dừng được mà không cần f4 (đã có 0,806–0,837×
byte cho path đứng riêng, A.2). Q-F1 đã duyệt, và ADR 0015 sửa 15 đã merge, nên hai điều đó không còn chặn f4; f4 vẫn có
thể vắng khi thiếu test đã duyệt hay PM chọn dừng ở f3 (vd. R-F1). Khi dừng ở f3, f6 và f7 dùng **bộ nghiệm thu "dừng ở f3"** đăng ký ở mục 7
(sửa review r2b: bộ đầy đủ đòi kho hoạt động). f5 độc lập (chỉ test).

**Probe theo cây (giải phụ thuộc f0 ↔ f2).** Bản đầu bắt probe của f0 "ép quét ngang qua móc test", mà móc đó chỉ có từ f2.
Sửa: probe không cần móc nào.
- Probe `tess`/`frame` của kit (sao từ b9, chép vào cây đo bằng `prepare.sh path`) chỉ gọi mục có sẵn ở `main`
  (`Path::tessellate`, `work_split`, `Prepared::sweep_activity(tolerance)`, `frame_report`); f2 giữ chữ ký của chúng (3.3).
  Vậy cùng một tệp probe biên dịch trên `main`, trên cây f0 và trên mọi cây sau f2.
- Các ca `chart-fill-*` không ép hướng: trên cây chưa có f2 chúng bị `U_PATH` từ chối (`result=err`, trạng thái chờ đã
  đăng ký); trên cây sau f2, `plan` tự chọn quét ngang vì `u_dọc > U_PATH` (đúng hành vi sản phẩm cần đo ở T4). Việc lưới
  là lưới quét ngang được khẳng định ở test đơn vị của f2 (`chart_fill_is_accepted_by_a_horizontal_sweep`), không ở probe.
- Móc `#[cfg(test)]` ép hướng chỉ dùng cho test đơn vị của f2 (Oracle 2/4 trên 2.000 ca ép ngang, so lưới ép dọc), nằm
  trong mã của f2, không trong kit.
- Không cần vá probe riêng theo cây (kiểu vá b0 của WP-LAYER): nếu một bước sau buộc đổi chữ ký mà probe dùng, bước đó vá
  probe trong cùng PR và chạy lại lượt thử kit trên `main` và trên HEAD (cổng của bước đó).

## 6. Kiểm chứng

### 6.1 Oracle theo hướng

| Hướng | Oracle | Độc lập với cái được kiểm vì |
|---|---|---|
| H-1 | (a) bit NDC so `write_mesh` cũ; (b) A/B ảnh với `main`; (c) G-1/G-2 với `path_ref` (có sẵn); (d) bộ đếm `instance_bytes`, `buffers_created`, `gpu_bytes_held` so công thức `8·V + 4·I + 36` (đứng riêng), `12·V + 4·I + 32` (lượt nhiều path) và byte buffer; (e) bộ đếm lời gọi `draw_indexed` của path so số lượt `Path` (I-F11); (f) sổ kho so Σ `Buffer::size()` của buffer trong bảng tra + chờ trả sau mỗi thao tác (I-F2), cùng bất biến với mô hình A.6 | (a) mã cũ giữ nguyên làm oracle; (b) cây khác; (d) công thức tính độc lập từ `mesh.positions.len()`, `mesh.indices.len()`; (e) đếm ở chỗ gọi wgpu, không qua `BatchPlan` |
| H-3 | Oracle 2 (`winding_oracle`), Oracle 4 (bội), G-1/G-2, `A_x` vét cạn O(n²) trong test | oracle không dùng lyon; `A_x` vét cạn không dùng sắp xếp/tìm kiếm nhị phân |
| H-4 | (a) tái hiện R1–R3 trên đúng tập mẫu và `τ_o` của lượt gốc; (b) ca tổng hợp: số kỳ vọng tính từ toạ độ (b1: đúng bằng 0,25 px; b3: đúng bằng 5,9375 px, ngoài mọi dải), hay khoảng cách tới cubic tính riêng (b2) | (a) tập `known_*` có từ b1/b7, tất định, sinh bằng oracle khác; (b) không qua hàm làm phẳng của công cụ |
| H-5 | test khẳng định hành vi `run` | — |

### 6.2 A/B ảnh có path (`path_ab`, home1)

Hai cây `git archive` (B = `main`, SHA theo "Lịch ghim cây B" ngay dưới; A = HEAD). Bản đầu dùng "cùng một tệp test tạm" với khung nâng lên,
thường trú, thu hồi "qua móc", mà `main` không có kho lẫn móc. Sửa: bộ điều khiển là kit có commit (f0), tách phần chung
khỏi phần riêng của cây.

- **Lịch ghim cây B** (issue #205 mục 2, review r12; dùng chung cho 6.2, 7.2 và quét S-Q10). f0 có thể đăng ký trước khi
  WP-LAYER b4 merge, mà b4 sửa cùng vùng ghi đỉnh path (C-F7): giữ SHA của f0 thì A/B của f2..f7 đo cả WP-LAYER.
  1. **B0, ở f0**: SHA của `main` lúc đăng ký. Chỉ dùng cho lượt thử kit (A = B = B0, hàng f0 của bảng kỳ vọng). Không số
     nào của B0 làm cơ sở nghiệm thu f2..f7.
  2. **B1, ghim lại**: sau khi WP-LAYER b4 đã merge và **trước** commit sản phẩm đầu tiên của PERF2 (f2, f3 hay f5, bước nào
     trước). B1 là một commit của `main` chứa merge b4 và chưa chứa mã f2..f5. Ghim bằng một commit riêng chỉ đổi SHA và
     ngày trong kit; ngưỡng, cảnh và mức ngân sách không đổi. Rồi chạy lại lượt thử kit với A = B = B1: phải đúng hàng
     f0; lệch thì dừng, báo PM.
  3. Từ đó B = B1 cho mọi A/B của f2..f7. `prepare_ab.sh` từ chối cây B không phải B1 (đọc SHA trong kit) và B1 không chứa
     merge b4 (`git merge-base --is-ancestor`).
  4. Nếu giữa B1 và HEAD có commit ngoài PERF2 đổi `crates/*/src` (vd. WP-LAYER b5 trở đi), A **không** là HEAD của `main`
     mà là cây "B1 cộng các commit PERF2 theo thứ tự" (cherry-pick trên nhánh đo, ghi SHA), để hiệu A − B chỉ là PERF2.
     Cherry-pick xung đột thì dừng, báo PM; không tự ghim lại lần nữa.
- **Kit** `changes/WP-PATH-PERF2-ab/` (ngoài `crates/`, như probe b9; commit ở f0, trước mọi lượt A/B):
  - `path_ab.rs`: module `#[cfg(test)]` `offscreen::path_ab`, test `#[ignore]` `path_ab`. Chỉ dùng mục có ở **cả hai** cây:
    `OffscreenRenderer::{new, render, last_frame_stats, set_budget}` (công khai), `OffscreenRenderer::{attach_memory,
    fit_memory}` (`pub(crate)`, `offscreen.rs:357`, `:371`; module test nằm trong crate nên gọi được),
    `MemoryLedger::set_memory_pressure` (công khai, `memory/mod.rs:945`), `Diagnostics`, `ResourceBudget::default()`, `Msaa`;
    cộng bốn hàm của module `hooks` dưới đây. Ghi ảnh (PNG) và một dòng JSON mỗi (cảnh, chế độ, scale, ngân sách,
    khung), các trường (sửa review r4: bản trước thiếu hai trường mà H5 so):
    - `scene`, `mode`, `scale`, `budget` (`full` hay `tight`), `frame`, `result` (`ok` hay tên biến thể `Error`);
    - Δ`Diagnostics` mọi trường; `FrameStats::batches`, `instance_bytes`, `buffers_created`;
    - `path_batches_expected`: số lượt `Path` của khung **khi mọi primitive được vẽ**, đăng ký theo cảnh ở f0 trong bảng
      cảnh của kit (H1 1, H2 1, H3 1, H4 100, S1 1, mỗi biến thể H5 1; cảnh khác `-`), cùng giá trị ở hai cây; cảnh có
      trường này khai báo thêm `non_path_batches` (H1, H2, H3, S1, H5: 0; H4: 99), để parser kiểm ở **B** (`main`, không
      có bộ đếm theo loại) `batches = path_batches_expected + non_path_batches` ở mọi khung trong phạm vi I-F1;
    - `path_draw_calls`: số lời gọi `draw_indexed` của path trong khung, từ `hooks::path_draw_calls` (`-` khi `None`: cây
      chưa có f3); parser kiểm ở A từ f3 `path_draw_calls = path_batches_expected` (I-F11, D9);
    - `resident_len`: `hooks::resident_len` (`-` khi `None`).
  - `ab_hooks_base.rs` (cây không có bộ đếm lời gọi path và không có kho: `main`, cây f2): `resident_len(_) ->
    Option<usize> { None }`; `evict_resident(_) {}` (không có gì để thu hồi); `path_draw_calls(_) -> Option<u64> { None }`;
    `store_kind() -> &str { "none" }`.
  - `ab_hooks_lone.rs` (commit ở **f3**, cùng PR với bộ đếm): như `ab_hooks_base.rs` nhưng `path_draw_calls` đọc bộ đếm
    chỉ test của f3 (cùng bộ đếm mà `path_draw_calls_equal_merged_batches` dùng; tên do f3 đặt).
  - `ab_hooks_store.rs` (commit ở **f4**, cùng PR với kho): gọi móc chỉ test của `PathGpuStore` (tên do f4 đặt: số mục
    sống, thu hồi mọi mục rảnh), `path_draw_calls` như `ab_hooks_lone.rs`; `store_kind() = "store"`.
  - `prepare_ab.sh <ra> <A> <B>`: dựng hai cây như `prepare.sh abba` của b9 (cùng quy tắc thư mục ra, `guard`, LF), chép
    `path_ab.rs` thành `src/offscreen/path_ab.rs` và thêm `#[cfg(test)] mod path_ab;` cuối `src/offscreen.rs` ở **mỗi**
    cây; chọn adapter theo cây một cách tất định: có `src/gpu/path_store.rs` ⇒ `ab_hooks_store.rs`; không, mà
    `src/gpu/draw.rs` chứa tên bộ đếm lời gọi path của f3 (tên ghi vào `prepare_ab.sh` ở PR f3) ⇒ `ab_hooks_lone.rs`;
    không ⇒ `ab_hooks_base.rs`; chép thành `src/offscreen/path_ab/hooks.rs`; ghi lựa chọn vào `.bench/config`. `path_ab.rs` giống từng
    byte ở hai cây (kiểm bằng `cmp`).
- **Kịch bản mỗi cảnh** (cùng một `OffscreenRenderer`, sổ `MemoryLedger` của driver gắn bằng `attach_memory` ngay sau
  `new`, cùng list, hai cây chạy y hệt nhau):
  - khung 1, 2, 3: `render` ba lần liên tiếp. Ở A có kho: không thường trú, nâng lên, thường trú (A khẳng định bằng
    `resident_len`: 0, P', P' với P' = số path đứng riêng theo phân loại cuối; H1: P' = 0, fix8); ở B và A không kho: ba khung thường (cache CPU trúng từ khung 2);
  - khung 4 "sau thu hồi LRU": `hooks::evict_resident`, rồi `render`. A có kho: mục rảnh bị thu hồi, khung 4 là khung
    không thường trú (trúng cache CPU). B: thao tác tương ứng là **không làm gì** (không có kho), khung 4 là khung thường;
  - khung 5 "sau áp lực": `set_memory_pressure(Hidden)`, `fit_memory`, `set_memory_pressure(Normal)`, rồi `render`. Cùng lời gọi
    ở hai cây (`fit_memory` là `pub(crate)`, không phải API công khai): cả hai thả cache lưới CPU (và A thả kho, xoá lịch sử), khung 5 là khung trượt cache ở cả hai.
  So ảnh A với B **cùng (cảnh, chế độ, scale, khung)**. Thao tác khác nhau giữa hai cây chỉ là `hooks::evict_resident`,
  mà ở B là no-op, nên mọi khác biệt ảnh là của mã sản phẩm.
- **Cảnh**: 6 ô `path_*` × 4 scale × {`Off`, `X4`, `Auto`}; ô paint (#9–#11), alpha (#12), cực trị (#13); 500 ca đầu của bộ
  ngẫu nhiên b7 ở 1x và 2x; H1..H4; H5 (sửa review r3, kiểm số lượt): ba biến thể "hai path cùng clip, xen giữa một
  primitive không sinh lượt" (path ngoài scissor trong nhóm clip lồng; chữ không glyph; nhóm clip giao rỗng), mỗi biến thể
  `main` một lượt `Path` hai path; JSON so `batches` của A với B ở mọi khung, `batches` của B với
  `path_batches_expected` (H5 chỉ có lượt `Path`), và từ f3 `path_draw_calls` của A với `path_batches_expected`. Nhóm
  "ngân sách" (**ngoài** phạm vi I-F1, kỳ vọng theo giai đoạn ở bảng dưới), ba ca, ngân sách đặt qua `set_budget` trước
  khung 1, cùng giá trị ở cả hai cây:
  - "lone giữa hai mức" (I-F10 (a)): list H2, ngân sách = phần giữ + `8·V + 4·I + 36`;
  - "gradient sát ngân sách" (I-F10 (d), sửa review r4): ca `gradient_then_rect` của A.7 (path hình chữ nhật tô với
    gradient tuyến tính 4 stop, rồi một hình màu đặc cùng clip), ngân sách = phần giữ + `8·V + 4·I + 36 + 96` + 2 B, với
    `V`, `I` đọc từ `PathCounters` của lượt đối chứng (kỳ vọng `V` = 4, `I` = 6: phần giữ + 190 B; A.7);
  - "bóng sát ngân sách" (I-F10 (d), thêm ở fix6 theo quyết định Q-F10 = A): ca `shadow_then_rect` của A.7 (cùng path
    màu đặc, rồi một hình màu đặc có một bóng, rồi một hình màu đặc, cùng clip), ngân sách = phần giữ + `8·V + 4·I + 36`
    + 64 + 96 + 2 B (kỳ vọng phần giữ + 254 B; A.7): `main` bỏ bóng vì `104 + 64 + 96 > 254`, vẽ hai hình
    (`104 + 64 + 64 ≤ 254`); HEAD giữ bóng vì `92 + 64 + 96 ≤ 254`, bỏ hình cuối vì `252 + 64 > 254`.
  Mỗi ca chạy thêm **lượt đối chứng ngân sách đủ** (sửa review r4): cùng list, cùng kịch bản khung 1..5, trên một
  `OffscreenRenderer` mới với `ResourceBudget::default()`, ở **cả hai** cây; ảnh ghi với `budget` = `full`. Kỳ vọng "ảnh A
  bằng ảnh ngân sách đủ của B" so ảnh `tight` của A với ảnh `full` của B cùng (cảnh, chế độ, scale, khung); lượt `full`
  của A và B phải giống nhau từng byte (phạm vi I-F1). SHA-256 từng ảnh.
- **Ngưỡng**: trong phạm vi I-F1 (Δ`Diagnostics` = 0 và `Ok` ở cả hai cây, đọc từ JSON): **100 % giống** (f3, f4), và
  `FrameStats::batches` của A bằng B ở mọi khung đó (I-F11; mọi giai đoạn, cả lượt thử f0). f2:
  giống ở mọi cảnh trừ ca chỉ A vẽ được. Ca thuộc phạm vi I-F1 (mọi cảnh trừ nhóm "ngân sách") mà Δ`Diagnostics` khác 0 ở
  một cây: dừng, báo (I-F1). Ngoại lệ (mục 9 (a)): ở ca ngẫu nhiên b7 có path sai cố ý, `paths_dropped` phải đúng bằng số
  path sai đã đăng ký (không hơn, không kém), mọi trường khác 0. Kèm `rt1_ab` 82/82 và bộ đếm (I-F3).
- **Kỳ vọng theo giai đoạn** (sửa review r2b: lượt thử f0 có A = B = `main` nên không thể đòi "B `Err`, A `Ok`"). Đăng ký ở
  f0 cùng kit; parser đọc cây A (`store_kind`, có f3 hay chưa: `.bench/config` ghi SHA và bước) rồi áp đúng một hàng:

  | A là | Ảnh trong phạm vi I-F1 | "lone giữa hai mức" (mọi khung 1..5) | "gradient sát ngân sách" và "bóng sát ngân sách" (mọi khung 1..5, từng ca) | `resident_len` khung 1..5 của A |
  |---|---|---|---|---|
  | f0: `main` (lượt thử, A = B) | 100 % giống | A và B cùng `Err(Budget)`, cùng Δ`Diagnostics`, ảnh không có (không `read_back`) | A và B cùng `Ok`, `effects_skipped` 1, `over_budget` 0, `rects_dropped` 0, ảnh giống nhau (gradient: path màu đặc, hình được vẽ; bóng: không bóng, hai hình được vẽ) | `-` (`store_kind` = `none` ở cả hai) |
  | cây f2 | 100 % giống trừ ca chỉ A vẽ được | như hàng f0 (f2 không đổi byte khung) | như hàng f0 | `-` |
  | cây f3 | 100 % giống | B `Err(Budget)`; A `Ok`, ảnh A bằng ảnh ngân sách đủ của B | B như hàng f0; A `Err(Budget)`, `over_budget` 1, `rects_dropped` 1, `effects_skipped` 0 (Q-F10 = A, I-F10 (d)) | `-` |
  | cây f4 | 100 % giống | B `Err(Budget)`; A `Ok` mọi khung, ảnh A bằng ảnh ngân sách đủ của B; `resident_len` chỉ ghi, không khẳng định (nâng lên chỉ khi vừa ngân sách, I-F4 (b)) | như hàng cây f3 (byte kho có thể đổi kết cục từ khung 2: chỉ ghi khung 2..5, khẳng định khung 1) | cảnh ngoài nhóm "ngân sách": 0, P', P', 0, 0 (H1 0, 0, 0, 0, 0; H2, H3 0, 1, 1, 0, 0; H4 0, 100, 100, 0, 0; A.8) |

  Hàng f3/f4 của hai ca "sát ngân sách" theo Q-F10 = A (chủ dự án 2026-12-21, 8.2); phương án không chọn (nhận chỗ
  tương đương `main`) không có hàng nào. QC 2 của Q-F10: mọi cảnh trong phạm vi I-F1 (cùng quyết định vẽ ở hai cây) giữ
  100 % ảnh giống (golden không đổi); không trần bộ nhớ nào đổi (`ResourceBudget::default()`, hạn mức nội bộ của cache;
  `PATH_GPU_BYTES` là trần mới của f4, Q-F8), kiểm ở f3 bằng `git diff` của các hằng đó và ở mọi giai đoạn bằng
  `gpu_bytes_held ≤ max_gpu_bytes` sau mỗi khung của nhóm "ngân sách".

  Lệch hàng của giai đoạn mình: dừng, báo; không đổi hàng sau khi đã chạy.
- Lệnh mẫu (mỗi cây, nối tiếp, một tiến trình GPU): `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib path_ab --
  --ignored --nocapture --test-threads=1`, rồi `sha256sum` ảnh của hai cây và so JSON.

### 6.3 Đột biến (≥ 24/29 `KILLED`; f4 vắng: ≥ 10/12)

PF của kho (chỉ khi có f4): PF-1..PF-4, PF-12, PF-13, PF-17..PF-24, PF-26..PF-28 (17 PF); còn lại 12 PF. PF-23..PF-25 thêm
ở fix4 (review r4), PF-26 ở fix5 (review r5), PF-27 và PF-28 ở fix6 (review r6), PF-29 ở fix7 (review r7); ngưỡng giữ
cùng tỉ lệ khoảng 80 % như bản 22 PF (18/22, 8/10).

| # | Đột biến | Test phải đỏ |
|---|---|---|
| PF-1 | Khoá thường trú bỏ `offset_bits` | `resident_key_follows_offset_size_and_scale` |
| PF-2 | Khoá thường trú bỏ cỡ đích | như trên (đổi cỡ) |
| PF-3 | Nâng lên ở lần dùng đầu | `a_static_path_is_promoted_on_its_second_frame`, `a_scrolling_path_is_never_promoted`; mô hình A.6 (H) bắt cùng đột biến (`promote_first_frame`) |
| PF-4 | Byte kho không vào `gpu_bytes_held`/sổ | `store_bytes_are_reported_and_budgeted` |
| PF-5 | `first_instance` = `k + 1` (bản ghi của path đứng riêng kế) | `lone_paths_keep_their_records`, G-2 |
| PF-6 | `base_vertex` = 0 cho path đứng riêng thứ hai của lớp | `lone_paths_keep_their_records` |
| PF-7 | `frame_bytes` của path đứng riêng vẫn `12·V` | `frame_bytes_are_8v_4i_36` |
| PF-8 | `write_ndc` tính `f32` (bỏ `f64`) | `ndc_bytes_match_the_interleaved_encoding` |
| PF-9 | Luôn quét ngang | `fills_within_the_cap_keep_the_vertical_mesh` |
| PF-10 | Không tính công lần đếm `A` thứ hai | `the_second_activity_count_is_charged` |
| PF-11 | Quét ngang dù `u_ngang > U_PATH` | `a_path_over_the_cap_both_ways_is_still_a_budget_error` |
| PF-12 | `Hidden` không thả kho | `pressure_low_and_hidden_release_the_store` |
| PF-13 | Phép nhận chỗ bỏ primitive trước khi thả mục rảnh của kho | `budget_admission_releases_idle_resident_meshes_first`, `a_path_free_list_after_resident_paths_keeps_only_store_bytes` (ca (b-ii)); mô hình A.6 (S) bắt cùng đột biến (`ladder_skips_store`) |
| PF-14 | Công cụ H-4 dùng khoảng an toàn gấp đôi | `tool_reproduces_the_recorded_mismatch_sets` |
| PF-15 | Bỏ điều kiện đứng riêng: mọi path đi bố cục mới, mỗi path một lời gọi | `path_draw_calls_equal_merged_batches` |
| PF-16 | Đứng riêng theo hàng xóm trong list (quét trước, quy tắc r3) thay vì theo lượt thực tế của `BatchPlan` | `lone_paths_follow_the_batch_plan` (ca chữ không glyph, nhóm clip rỗng xen giữa), `path_draw_calls_equal_merged_batches` (H5) |
| PF-17 | Đầu khung không thu hồi kho khi `gpu_bytes_held > max_gpu_bytes` (ngân sách vừa giảm) | `shrinking_the_budget_evicts_the_store_on_the_next_frame` |
| PF-18 | Lịch sử không đổi thế hệ (giữ mọi khoá đã thấy): bỏ qua một khung vẫn nâng | `history_promotes_only_on_consecutive_submitted_frames`, `fresh_paths_every_frame_keep_the_history_bounded`; mô hình A.6 (H) bắt cùng đột biến (`cur_not_cleared`) |
| PF-19 | Thả bắt buộc trả byte ngay cả khi `last_submit > completed` (không chờ mốc GPU), hay thu hồi tự nguyện chạm mục còn bay | `evicted_bytes_stay_counted_until_the_gpu_is_done` |
| PF-20 | Lần vẽ bị bỏ (atlas đầy) vẫn đổi thế hệ lịch sử | `a_discarded_attempt_keeps_the_history`; mô hình A.6 (H) bắt cùng đột biến (`discard_swaps_history`) |
| PF-21 | Thu hồi trả byte mà không drop buffer (giữ tới submit, khôi phục khi lần thử bị bỏ: cơ chế r3) | `store_ledger_matches_live_buffers_after_every_operation`, `a_discarded_attempt_keeps_evictions_final` (mô hình A.6 bắt cùng đột biến) |
| PF-22 | Mọi đợt chờ trả về cùng lúc khi `completed` tiến bất kỳ (bỏ so chỉ số đợt) | `pending_waves_release_by_submit_index` |
| PF-23 | Mất device chỉ đặt `completed ← submitted` rồi thả bắt buộc (mục chưa submit vào đợt chờ trả của device đã mất; cơ chế bản fix3) | `device_loss_clears_the_store` (ca (2)); mô hình A.6 bắt cùng đột biến |
| PF-24 | `fit_memory` thả buffer kho trước khi lấy khoá GPU (trong `fit_path_memory`) | `fit_memory_releases_the_store_under_the_gpu_lock` |
| PF-25 | Lưới rỗng xin chỗ đứng riêng `8·V + 4·I + 36` | `empty_meshes_are_admitted_like_main`; mô hình A.7 bắt cùng đột biến (`lone_empty`) |
| PF-26 | Kho đặt `completed ← submitted` sau mọi lời gọi `reclaim_textures`, kể cả `Ok(false)` (không chờ GPU, `gpu/textures.rs:244-245`) | `reclaim_without_pending_textures_keeps_completion`; mô hình A.6 bắt cùng đột biến (`mark_on_ok_false`) |
| PF-27 | Path đứng riêng bị bỏ vì ngân sách vẫn ghi khoá vào `cur` (ghi trước phép nhận chỗ), hay (fix8) path bị chuyển giữ khoá trong `cur` hoặc giữ mục kho | `a_rejected_path_is_not_a_promotion_candidate`, `a_converted_lone_path_drops_its_history_and_entry`; mô hình A.6 (H) bắt cùng đột biến (`record_rejected`; `convert_keeps_history`, `convert_keeps_entry` ở ca chuyển và bảng 7.4) |
| PF-28 | Đổi sổ: `attach_memory` lỗi xoá byte chờ trả khỏi byte kho, hay kho chỉ đăng ký `macon.path_gpu` ở sổ mới khi có mục (theo số mục như `PathState::report`) | `attach_memory_moves_pending_store_bytes` (ca lỗi; ca thành công khi kho 0 mục còn byte chờ trả); mô hình A.6 (S) bắt cả hai (`attach_fail_forgets_pending`, `register_on_entries_only`) |
| PF-29 | Giới hạn buffer của path đứng riêng kiểm theo bố cục 12 B của `main` (hay bỏ kiểm `v8`/`inst`, hay phép chuyển chỉ kiểm phần của path mới, hay (fix8) bỏ kiểm tràn bộ đếm `u32` / cộng chỉ số của path thường trú vào bộ đếm, hay (fix9) phép chuyển kiểm bộ đếm theo `idx/4 + I`, bỏ sót chỉ số của path thường trú bị chuyển) | `buffer_limits_follow_the_new_layout` (ca (1) ở `max(8·V, 4·I)`, ca (2) ở biên chuyển − 1 B), `path_counters_stay_within_u32` (ca `convert_u32`); mô hình A.7 bắt cùng lớp đột biến (`no_buffer_limit`, `limit_skips_conversion`, `no_count_check`, `resident_counts_indices`, `fix8_count_rule`, và theo đường `skip_lone`, `skip_resident`, `skip_merge`, `skip_convert`, `skip_promote`) |

Đột biến chỉ wgpu validation bắt là `INFRA_ERROR`, không tính (quy tắc kit b8).

### 6.4 Adapter

llvmpipe LLVM 15 (home1): mọi cổng, A/B, đột biến, đo. lavapipe (CI `gpu-linux`), WARP (CI `check` Windows): test GPU của crate
(G-1/G-2 bắt thuộc tính instance đọc sai `first_instance` trên backend D3D12, R-F1). **`first_instance` trên WARP bắt buộc có
test thật** (chủ dự án 2026-12-21): cổng riêng của f3 (mục 5) đòi log CI Windows có tên adapter WARP và
`first_instance_reads_the_record_on_this_adapter` `ok`, không `SKIPPED`. A/B giống từng byte chỉ chạy trên home1 (không chạy
cargo trên máy Windows của chủ dự án); với WARP: bit NDC giống (test CPU) + test `first_instance` thật + G-1/G-2. RTX: #116.

## 7. Ngân sách đo (đăng ký trước; không nới sau)

Quy tắc chung: ngưỡng dưới đây chép nguyên văn vào kit ở f0 **trước** mọi lượt đo; không đạt ⇒ dừng bước, tìm nguyên nhân
hoặc báo PM; không đổi ngưỡng. "CHƯA ĐỦ DỮ LIỆU" không phải đạt.

### 7.1 Tất định (đúng bằng, mọi lần chạy)

| # | Đại lượng | Ngưỡng | Cách tính (phụ lục A.2 / A.1) |
|---|---|---|---|
| D1 | Khung tĩnh có path, từ khung 3 (mọi path đứng riêng đã nâng lên) | H2, H3, H4: Δ`buffers_created` do path = 1 mỗi lớp (bản ghi instance; hôm nay 2); byte đỉnh/chỉ số path tải lên = 0; Δ`instance_bytes` do path = 36·P: H2 36 B, H3 36 B, H4 3.600 B; kho H2 1 mục, H4 100 mục. H1 (lượt nhiều path): như `main`, 154.400 B và 2 buffer mỗi khung, kho 0 mục (cả khi khung trước chỉ có path đầu, hàng `H1t.3`) | `(RECORD_BYTES + 4) · P`; H1 `12·V + 4·I + 32·P`; bảng 7.4 |
| D2 | Khung không thường trú (khung 1, cuộn, kho tắt) | Δ`instance_bytes` do path = `8·V + 4·I + 36·P`: H2 166.076, H3 426.892, H4 129.200 B; 3 buffer path mỗi lớp (`main` 2); kho 0 mục. H1: 154.400 B, 2 buffer, kho 0 mục | A.2; bảng 7.4 |
| D3 | Khung nâng lên | byte kho tăng `8·V + 4·I` mỗi path đứng riêng: H2 166.040, H3 426.856, H4 125.600 B; +2 `buffers_created` mỗi path nâng lên (H4: 200; buffer path của khung: H2 3, H4 201). H1: kho 0 mục, 154.400 B, 2 buffer (fix8: path đầu đứng riêng tạm bị chuyển không để khoá ở `cur` nên không bao giờ được nâng); ca hiếm H1 sau một khung chỉ có path đầu, khung chuyển nâng rồi thả một mục: 155.656 B tải lên, 4 buffer; khung sau 0 mục (3.1 mục 0) | A.2; bảng 7.4 |
| D4 | Cảnh S1 (cuộn 60 khung) | kho 0 mục, 0 buffer thường trú; Δ`instance_bytes` = 426.892 B mỗi khung, 3 buffer path | A.2, I-F7; bảng 7.4 |
| D5 | Biểu đồ tô 10.000 đoạn ở `s1` (offscreen) | vẽ, `over_budget` 0; công path = **7.240.282** đơn vị (bản sao `A_x` = 9.999, phần đếm cặp 60.009) | A.1 |
| D6 | Ảnh có path | A/B 6.2, trong phạm vi I-F1: 100 % giống từng byte (f2 trừ ca chỉ HEAD vẽ được, f3, f4); nhóm "ngân sách": đúng hàng của giai đoạn trong bảng kỳ vọng 6.2 | 6.2 |
| D7 | Nét UI (H-4, 11 mã fixture của 3.4 × 5 bề rộng × 4 scale = 220 lưới `Round/Round`; 220 lưới `Miter/Butt` chỉ báo) | Báo phủ thừa/thiếu lớn nhất (cực đại trên mọi mẫu 1/16 px của miền hình học đầy đủ, cách M của 3.4; không giới hạn theo dải) từng lưới. **Mở bước sửa** nếu có lưới `Round/Round` > 0,25 px (Q-F9: PM chấp nhận làm đề xuất, đăng ký ở f0) | 3.4; A.3 dự đoán M1 ≤ 0,2105 px khi `R` ≥ 1 px |
| D8 | List không path | `rt1_ab` 82/82 + bộ đếm giống `main` (bảng 7.4: 0 B, 0 buffer path, 0 mục kho, bằng `main`) | I-F3 (a) |
| D9 | Số draw call (hàng gốc `changes/WP-PATH.md:948`, nghĩa giữ nguyên theo Q-F6, PM quyết 2026-12-20) | = số lượt `Path` sau gộp (100 path liên tiếp cùng clip ⇒ 1): `FrameStats::batches` bằng `main` ở H1..H5, và bộ đếm lời gọi `draw_indexed` của path (chỉ test) = số lượt `Path`: H1 1, H2 1, H3 1, H4 100, H5 1 mỗi biến thể | I-F11 |

### 7.2 Thời gian (llvmpipe, home1, một mình)

Cách đo: kit b9 (sau #171) cộng phần f0; bản release, `taskset` lõi 24–27, `LP_NUM_THREADS=4`; chờ loadavg 1 phút < 0,30;
`OTHERS_START = OTHERS_END = 0`; ABBA WP-MSAA 7.3 (`NOISE = 0,03`, `LOAD = 1,0`), 24 vòng, hai lượt, A = HEAD, B = B1
("Lịch ghim cây B", 6.2), A' = HEAD; mỗi cảnh 60 khung sau ≥ 3 khung khởi động; `hit`/`miss`/`scroll` đảo thứ tự theo vòng.
Kết luận một khoá: ĐẠT nếu trung vị A/B qua vòng sạch ≤ ngưỡng ở cả hai lượt; KHÔNG ĐẠT nếu trung vị và nhỏ nhất đều >
ngưỡng ở cả hai; còn lại CHƯA ĐỦ DỮ LIỆU. GPU time chỉ là tỉ số trên llvmpipe, không suy ms RTX.

| # | Đại lượng | Ngưỡng (tỉ số A/B) | Lý do của số |
|---|---|---|---|
| T1 | Δ`encode_ns` và Δ`upload_ns` (cảnh − nền) của khung trúng cache, H2 và H3 | ≤ **0,10** mỗi đại lượng | A.2: byte tải lên còn 0,00017× / 0,00007×; CPU mỗi path từ O(V + I) còn O(1). 0,10 chừa phí cố định mỗi path (một buffer bản ghi, một lời gọi vẽ) và nhiễu |
| T1' | Như T1, H4 (100 path nhỏ đứng riêng) và H1 (100 path nhỏ, một lượt) | H4 ≤ **1,00**; H1 ≤ **1,02** | H4: cùng số lời gọi vẽ với `main` (100, Q-F6), byte path còn 0,0233×; chỉ đòi không chậm hơn. H1: mã hoá như `main`, chỉ thêm bước phân loại O(số primitive); ngưỡng nhiễu WP-MSAA 7.3 như T2, T6 (bản đầu đặt 1,00 khi H1 còn đổi bố cục) |
| T2 | Δ(`encode_ns` + `upload_ns`) của S1 (cuộn) | ≤ **1,02** | A.2: byte 0,824×; đòi không chậm hơn quá ngưỡng nhiễu WP-MSAA 7.3 |
| T3 | Δ`encode_ns` khi trượt cache, nét 1.000 và 10.000 đoạn (ns/đoạn) | ≤ **1,02** | đường trượt không đổi trừ ghi 8 B |
| T4 | Probe, **chỉ cây A** (không tỉ số A/B: `main` từ chối các ca này): ns/u (trung vị) của `chart-fill-{10k,20k}-{s1,s2}`, phải `result=ok` (quét ngang tự chọn vì `u_dọc > U_PATH`) | ns/u ≤ **1,00** mỗi ca (D-4); `result=err` trên A ⇒ KHÔNG ĐẠT | công là cận ns trên home1; kéo theo ≤ 16 ms vì `u ≤ U_PATH` |
| T5 | `GpuTimings` của pass có path: H1, H2, H3, H4, S1 | ≤ **1,02** | bố cục hai buffer (đỉnh 8 B + bản ghi instance) không được làm GPU (llvmpipe) chậm hơn |
| T6 | `render` p50, list không path (7 khoá `render:*`, `vp:render:M*`) | ≤ **1,02** | I-P1 về thời gian, như WP-PATH mục 7 |

Báo số, không ngưỡng: `encode_ns`, `upload_ns`, `frame_ns` lớn nhất của khung nâng lên H4 (200 buffer trong một khung, R-F4);
đợt B3 của b9 (một lượt nhiều path: mã hoá như `main`, không có kho) để PM so với số lịch sử.

T2 không đạt không dẫn tới nới ngưỡng hay đổi thiết kế trong WP này: theo Q-F5 (chủ dự án 2026-12-21), đó là điều kiện
để đề xuất một WP khác cho transform trên GPU.

### 7.3 Bộ nghiệm thu khi dừng ở f3 (không có f4)

Sửa review r2b: bộ 7.1/7.2 đầy đủ đòi kho hoạt động (D1, D3, T1), nên khi f4 vắng (thiếu test đã duyệt hay PM chọn dừng, mục 5) f6 và
f7 dùng bộ dưới đây, đăng ký ở f0 cùng các ngưỡng khác. Kết luận ghi rõ "dừng ở f3: lợi ích kho (D1, D3, T1) chưa giao".

| # | Thay cho | Ngưỡng khi dừng ở f3 |
|---|---|---|
| D1, D3 | khung tĩnh thường trú, khung nâng lên | **không áp dụng** (không có kho) |
| D2' | D2 | mọi khung `hit` của H2, H3, H4 là khung không thường trú: Δ`instance_bytes` do path = `8·V + 4·I + 36·P` (H2 166.076, H3 426.892, H4 129.200 B), 3 buffer path mỗi lớp; H1 như `main` (154.400 B, 2 buffer) |
| D4' | D4 | như D4 (không có kho nên điều kiện "kho 0 mục" đúng hiển nhiên; chỉ kiểm byte mỗi khung) |
| D5–D9 | — | như 7.1; D6 dùng hàng "cây f3" của bảng kỳ vọng 6.2 |
| T1-f3 | T1 | Δ`encode_ns` và Δ`upload_ns` của khung trúng cache, H2 và H3, ≤ **1,00** (byte 0,806× / 0,824×, A.2; chỉ đòi không chậm hơn, như T1' H4) |
| T1', T2..T6 | — | như 7.2 |
| f6 | ≥ 24/29 | ≥ 10/12 (bỏ 17 PF của kho, 6.3) |

### 7.4 Bảng sinh "kịch bản × bất biến" (A.8)

Thêm ở fix8 (review r8: các mục của kế hoạch mâu thuẫn nhau, H1 ở 3.1 mục 0 so với D3, I-F3 (a) so với D2). Bảng dưới
**sinh** bởi `model.py` (A.8: `simulate_scene`, cùng mô hình kho, phân loại và phép chuyển với A.2 và A.6), chép nguyên
văn; không sửa tay. Mỗi hàng là một khung của một cảnh trên bộ vẽ offscreen từ kho rỗng, ngân sách đủ; "buffer path tạo"
gồm buffer path của lớp theo phân loại cuối và 2 buffer mỗi mục nâng lên; "mục kho" và "byte kho" đọc sau `read_back`
của khung. `--check` đòi: bảng này bằng đúng đầu ra A.8 (đổi từng số của bảng phải đỏ); các số của D1–D4, D8, D2' (7.1,
7.3), I-F3 (a), cột `resident_len` của 6.2 ghim vào ô của bảng (`PINS`); H1 0 mục kho ở mọi hàng; chỉ hàng list không
path mang dấu I-F3 (a) và hàng đó bằng `main`. Ngân sách thời gian (7.2) đọc tỉ số byte từ A.2, cùng nguồn.

<!-- bảng sinh A.8: bắt đầu -->
| Kịch bản (bộ vẽ offscreen, ngân sách đủ) | Mục | tải lên path (B) | Δ`instance_bytes` path (B) | buffer path tạo | mục kho sau khung | byte kho sau khung (B) | lời gọi vẽ path | `main`: tải lên / buffer / lời gọi | I-F3 (a) |
|---|---|---:|---:|---:|---:|---:|---:|---:|---|
| H1, khung 1 (`H1.1`) | → D2 | 154.400 | 154.400 | 2 | 0 | 0 | 1 | 154.400 / 2 / 1 | không (list có path) |
| H1, khung 2 (`H1.2`) | → D3 | 154.400 | 154.400 | 2 | 0 | 0 | 1 | 154.400 / 2 / 1 | không (list có path) |
| H1, khung 3 (`H1.3`) | → D1 | 154.400 | 154.400 | 2 | 0 | 0 | 1 | 154.400 / 2 / 1 | không (list có path) |
| H1 sau một khung chỉ có path đầu, khung 2 (`H1t.2`) | → 3.1 mục 0 | 155.656 | 154.400 | 4 | 0 | 0 | 1 | 154.400 / 2 / 1 | không (list có path) |
| H1 sau một khung chỉ có path đầu, khung 3 (`H1t.3`) | → D1 | 154.400 | 154.400 | 2 | 0 | 0 | 1 | 154.400 / 2 / 1 | không (list có path) |
| H2, khung 1 (`H2.1`) | → D2, D2' | 166.076 | 166.076 | 3 | 0 | 0 | 1 | 206.072 / 2 / 1 | không (list có path) |
| H2, khung 2 (`H2.2`) | → D3 | 166.076 | 36 | 3 | 1 | 166.040 | 1 | 206.072 / 2 / 1 | không (list có path) |
| H2, khung 3 (`H2.3`) | → D1, T1 | 36 | 36 | 1 | 1 | 166.040 | 1 | 206.072 / 2 / 1 | không (list có path) |
| H2, kho tắt (`H2.off`) | → D2, D2', T1-f3 | 166.076 | 166.076 | 3 | 0 | 0 | 1 | 206.072 / 2 / 1 | không (list có path) |
| H3, khung 1 (`H3.1`) | → D2, D2' | 426.892 | 426.892 | 3 | 0 | 0 | 1 | 517.904 / 2 / 1 | không (list có path) |
| H3, khung 2 (`H3.2`) | → D3 | 426.892 | 36 | 3 | 1 | 426.856 | 1 | 517.904 / 2 / 1 | không (list có path) |
| H3, khung 3 (`H3.3`) | → D1, T1 | 36 | 36 | 1 | 1 | 426.856 | 1 | 517.904 / 2 / 1 | không (list có path) |
| S1 (H3 cuộn), khung 3 (`S1`) | → D4, T2 | 426.892 | 426.892 | 3 | 0 | 0 | 1 | 517.904 / 2 / 1 | không (list có path) |
| H4, khung 1 (`H4.1`) | → D2, D2' | 129.200 | 129.200 | 3 | 0 | 0 | 100 | 154.400 / 2 / 100 | không (list có path) |
| H4, khung 2 (`H4.2`) | → D3 | 129.200 | 3.600 | 201 | 100 | 125.600 | 100 | 154.400 / 2 / 100 | không (list có path) |
| H4, khung 3 (`H4.3`) | → D1, T1' | 3.600 | 3.600 | 1 | 100 | 125.600 | 100 | 154.400 / 2 / 100 | không (list có path) |
| list không path, khung 3 (`L0`) | → I-F3 (a), D8 | 0 | 0 | 0 | 0 | 0 | 0 | 0 / 0 / 0 | có: bằng `main` |
<!-- bảng sinh A.8: hết -->

## 8. Rủi ro, câu hỏi, chưa kiểm

### 8.1 Rủi ro

| # | Rủi ro | Giảm |
|---|---|---|
| R-F1 | Thuộc tính `step_mode: Instance` với `first_instance` ≠ 0 đọc sai phần tử trên một backend (D3D12/WARP, Vulkan, WebGPU) | G-1/G-2 trên lavapipe và WARP ở CI; PF-5. Lùi: một lời gọi mỗi path với `first_instance` = 0 và buffer bản ghi riêng mỗi path (thêm buffer), hoặc bản ghi theo đỉnh như nay (stride 12) |
| R-F2 | Quét ngang của lyon ít được dùng: lỗi riêng, panic | Oracle 2/4 trên 2.000 ca ép ngang (f2); chỉ dùng khi quét dọc đã vượt trần, nên path đang vẽ không đổi |
| R-F3 | Lượt nhiều path (H1, đợt B1–B3, danh sách icon liên tiếp) không hưởng lợi của kho: Q-F6 giữ một lời gọi mỗi lượt | chấp nhận trong WP này (T1' H1 chỉ đòi không chậm hơn); gộp lưới thường trú trong một lời gọi cần đổi shader hay `multi_draw_indexed_indirect` (3.1): nợ, ngoài WP |
| R-F4 | Khung nâng lên tạo nhiều buffer một lúc (H4: 200) | báo số ở f7; sau f7 PM quyết có trần số path nâng lên mỗi khung |
| R-F5 | WP-LAYER sửa cùng chỗ ghi đỉnh | `FrameCoords.origin` để sẵn; f2..f5 sau WP-LAYER b4 (Q-F7, PM quyết 2026-12-20) |
| R-F6 | Thứ tự thả trong phép nhận chỗ (kho, ô rảnh pool, `R`) đổi số `direct_no_budget_frames` hay đường `R` | thả mục rảnh **trả ngay được** của kho **trước** `R` (tạo lại kho rẻ hơn vẽ lại toàn khung; Q-F1); test `budget_admission_releases_idle_resident_meshes_first` kiểm: offscreen (mọi mục rảnh trả ngay sau `read_back`) `R` giữ khi kho đủ bù; cửa sổ giả lập (mục rảnh chưa trả được) kho không thả, thang tới `R` (I-F10 (c)). Sửa review r2b: bản trước đòi `R` giữ cả khi byte thu hồi chưa về. Sửa review r3: thu hồi ở bước (2) là thật (drop buffer, trả byte ngay), không hoàn tác khi lần thử bị bỏ (R-F9) |
| R-F7 | Path vừa qua ngưỡng `U_PATH` (thêm một điểm) đổi từ lưới dọc sang ngang: pixel dời nhẹ | chấp nhận, ghi `SDK.md` (cả hai lưới đều qua G-1/G-2, Oracle 2) |
| R-F8 | Tập nét UI của H-4 không đại diện | Tập đề xuất PM đã chấp nhận (Q-F9, 2026-12-20); 11 mã fixture liệt kê chính xác ở 3.4 (220 lưới `Round/Round`; bản đầu đếm sai 180), đăng ký ở f0 |
| R-F9 | Lần thử bị bỏ (atlas đầy ở offscreen, `discard_frame`; cửa sổ không bỏ lần thử nào, 3.1 mục 2) sau khi đã thu hồi mục kho làm mất mục cache (thu hồi không hoàn tác, quyết định PM fix3) | chỉ là chi phí hiệu năng: lần vẽ lại đi đường không thường trú cho các path đó, nâng lại ở các khung sau; ảnh không đổi (I-F1). Đếm ở bộ đếm nội bộ `lost_to_discard` (không phải API công khai); f7 báo số (khung có atlas đầy hiếm) |

### 8.2 Câu hỏi và quyết định

**Chủ dự án** (đổi hợp đồng hay con số công khai). **Đã quyết 2026-12-21** (bình luận trên PR #193, áp cho head
`6db5870f`); nguyên văn từng quyết định ghi ngay dưới câu hỏi, không diễn lại. Nguyên văn phần chung: "Giữ quyết định PM
Q-F6..9. Ghi quyết định vào kế hoạch và cho phép merge kế hoạch sau CI xanh + đồng bộ main. Thực thi f0 sau #171 và home1
yên; f2..f5 sau Layer b4; first_instance trên WARP bắt buộc có test thật. Chưa coi mô hình 517904→36 B là benchmark
GPU/CPU." Chỗ áp trong kế hoạch: trạng thái (đầu tệp), bảng phụ thuộc (mục 5), cổng f3 và 6.4 (WARP), 2.2 và A.2
(không phải benchmark).

- **Q-F1** Byte của kho lưới thường trú (H-1b) tính vào `ResourceBudget::max_gpu_bytes` và `ResourceStats::gpu_bytes_held`,
  là byte thả được (thả trước khi bỏ primitive và trước `R`), sổ `macon.path_gpu` loại `CacheKind::Other`? Hệ quả cần chấp
  nhận cùng câu này: byte của mục đã thu hồi còn tính (chờ trả) tới khi GPU xong (như texture đã huỷ), nên sát trần, trên
  cửa sổ, có thể bỏ một primitive mà `main` vẽ được (I-F10 (c), chặn bởi `PATH_GPU_BYTES`); khi ngân sách giảm, kho thu hồi ở
  lần vẽ kế tiếp (I-F4). **Khuyến nghị: có.** Không duyệt thì dừng ở f3 (không có bộ nhớ GPU ngoài ngân sách).
  **Quyết định (nguyên văn):** "Có. Tính kho mesh GPU cả byte đang giữ lẫn chờ trả vào trần cứng
  max_gpu_bytes/gpu_bytes_held; cache thả được trước R và trước bỏ primitive; chấp nhận hệ quả ở ngân sách sát, nhưng cấm
  vượt trần/đợi GPU trên đường cửa sổ. 8 MiB chỉ là trần nội bộ ban đầu." Áp ở: 3.1 mục 2 ("Sổ và ngân sách", "Mốc submit
  và mốc xong", "Thu hồi và byte chờ trả"), I-F4, I-F10 (c), I-F12 (e), C-F1. ADR cho loại tài nguyên này:
  đã quyết và merge (ADR 0015 sửa 15 (PR #206, merge 2026-12-22, `938c9fd`); gạch "ADR 0015" dưới).
- **Q-F2** Hợp đồng headless khi khung có primitive bị bỏ vì ngân sách: (a) giữ, ghi tài liệu; (b) thêm cấu hình công khai để
  bỏ và đếm như cửa sổ; (c) đổi mặc định? **Khuyến nghị: (a) ở f1; (b) nếu cần; không (c).**
  **Quyết định (nguyên văn):** "A, giữ Err(Budget) headless, ghi rõ SDK/rustdoc. Không đổi mặc định." Áp ở: 3.5, f1,
  C-F5.
- **Q-F3** Path tô hôm nay bị `Err(Budget)` chỉ vì hoạt động quét dọc (vd. vùng tô biểu đồ 10.000 điểm) được vẽ bằng quét ngang
  (đổi hành vi, không đổi API; `U_PATH` giữ nguyên)? **Khuyến nghị: có.**
  **Quyết định (nguyên văn):** "Có. Quét ngang khi quét dọc vượt U_PATH, giữ nguyên U_PATH, kiểm oracle và các biên quyết
  định; không đảm bảo mọi path lớn đều vẽ được." Áp ở: 3.3, f2 (test `the_sweep_choice_follows_the_cap_boundaries`, ghi
  `SDK.md`/`RELEASE_NOTES.md` "không bảo đảm mọi path lớn đều vẽ được"), bảng phụ thuộc.
- **Q-F4** Byte khung của path đứng riêng trong lượt đổi từ `12·V + 4·I + 32` sang `8·V + 4·I + 36` (và `36` khi thường
  trú; path trong lượt nhiều path giữ `12·V + 4·I + 32`): giá trị
  `FrameStats::instance_bytes`/`bytes_uploaded` đổi, cùng ngân sách nay vẽ được nhiều path hơn (ngân sách giữa hai mức:
  `main` `Err(Budget)`, bản mới `Ok`; I-F10 (a), (b))? **Khuyến nghị: có**, ghi "Thay đổi hành vi".
  **Quyết định (nguyên văn):** "Có. Ghi rõ thay đổi số công khai: lone path 8V+4I+36, resident 36 B/khung; lượt nhiều path
  giữ 12V+4I+32. Không tăng số draw call, không đổi nghĩa batches." Áp ở: C-F4, 3.1 mục 0 và mục 3, I-F10 (a), I-F11 ("không đổi nghĩa batches": đứng riêng theo lượt thực tế, fix3), D9, f3,
  bảng phụ thuộc.
- **Q-F5** Có cần tối ưu cuộn path lớn bằng NDC trong vertex shader (1a), chấp nhận ảnh path không còn giống từng byte `main`
  và nới `δ` của tham chiếu? **Khuyến nghị: không** (3.1).
  **Quyết định (nguyên văn):** "Không trong WP này. Giữ NDC bit-exact, shader không đổi; hướng transform GPU chỉ mở WP khác
  nếu đo cuộn còn không đạt, không nới delta ngầm." Áp ở: 3.1 (1a), C-F2, cuối 7.2 (T2), bảng phụ thuộc.

- **Q-F10** (mới ở fix4, review r4; **đã quyết 2026-12-21: A**, #193) Hệ quả I-F10 (d) của giá đứng riêng thấp hơn
  (Q-F4): ở ngân sách sát, HEAD còn chỗ giữ một gradient (hay bóng) mà `main` lùi về màu đặc (hay bỏ), rồi bỏ một
  primitive **sau** mà `main` vẽ được, kể cả khi `main` không bỏ gì: offscreen `main` `Ok` (chỉ `effects_skipped`), HEAD
  `Err(Budget)`; cửa sổ: HEAD bỏ, đếm `over_budget` (3.1 mục 0, ca `gradient_then_rect` và `shadow_then_rect` của A.7; 2
  trên 3.000 list ngẫu nhiên, so với 175 list chiều ngược mà HEAD vẽ đủ còn `main` bỏ). Hai phương án đã nêu: (A) chấp
  nhận, giữ hạch toán theo byte thực tế; (B) nhận chỗ tương đương `main` (lịch sử ở 3.1 mục 0, "Phương án không chọn").
  **Quyết định (nguyên văn):** "Chọn A: giữ hạch toán theo byte thực tế, không cộng bộ nhớ ảo để mô phỏng hành vi cũ.
  Chấp nhận: ở ngân sách sát, gradient/shadow được giữ nhưng primitive phía sau có thể bị bỏ; PHẢI ghi rõ trong SDK và
  Release Notes. Yêu cầu QC: (1) kiểm thử biên ngân sách đủ và thiếu 1 byte; (2) giữ nguyên trần bộ nhớ và golden khi
  cùng quyết định vẽ; (3) nếu hồi quy đáng kể, mở WP riêng ưu tiên primitive trước hiệu ứng trang trí. Gỡ chặn Q-F10 cho
  f0 và f3. f4 VẪN CHỜ duyệt ADR 0015 về bộ nhớ mesh GPU." PM thêm (2026-12-21): test `gradient_then_rect` ở 190 B và
  ca bóng tương ứng; kiểm đúng `effects_skipped`, `over_budget`, `rects_dropped`, trần cứng, hành vi cửa sổ và offscreen;
  đăng ký kỳ vọng ngân sách ở f0. Áp ở:
  - **Kỳ vọng**: 6.2 ca "gradient sát ngân sách" và "bóng sát ngân sách" chỉ theo A (đăng ký ở f0); I-F10 (d) và test
    `a_kept_gradient_can_drop_a_later_primitive`, `a_kept_shadow_can_drop_a_later_primitive` (f3: QC 1 biên đủ / thiếu
    1 B, QC 4 bộ đếm đúng và biến thể cửa sổ); QC 2: 6.2 (phạm vi I-F1 giữ 100 % giống, không trần nào đổi).
  - **Tài liệu (f3)**, nội dung dòng (lời văn cuối do f3 viết, giữ đủ ý):
    - `docs/SDK.md` mục 4, tiểu mục "Path" (`:303`), ngay sau gạch "Chi phí" (`:336`), một gạch đầu dòng "Ngân sách sát với gradient hay
      bóng": path đứng riêng tốn ít byte khung hơn trước (`8·V + 4·I + 36`), nên ở ngân sách sát một gradient hay bóng
      trước đây lùi về màu đặc hay bị bỏ nay có thể được giữ, và một primitive vẽ **sau** nó có thể không còn chỗ: bị
      bỏ, đếm `rects_dropped`/`paths_dropped`/`glyphs_dropped` và `over_budget`; offscreen và headless trả
      `Error::Budget`, cửa sổ bỏ, đếm và vẫn present. Engine không ưu tiên primitive trước hiệu ứng; ứng dụng cần mọi
      primitive thì để dư ngân sách hay tự bỏ hiệu ứng.
    - `docs/RELEASE_NOTES.md`, "Chưa phát hành" → "**Thay đổi hành vi (không đổi chữ ký)**": giá byte khung của path
      đứng riêng đổi (`12·V + 4·I + 32` → `8·V + 4·I + 36`; cùng ngân sách vẽ được nhiều path hơn); hệ quả ở ngân sách
      sát: gradient hay bóng được giữ có thể làm primitive sau bị bỏ, kể cả khi bản trước không bỏ gì (offscreen/headless
      trước `Ok` nay có thể `Err(Budget)`); `max_gpu_bytes` mặc định và ảnh khi không có gì bị bỏ không đổi.
    - Giới hạn buffer của lớp (fix7, review r7 mục 1; cùng nguyên tắc A: byte thực của bố cục mới, I-F10 (e), 3.1 mục 1):
      `docs/SDK.md:341`, sau "buffer đỉnh hoặc chỉ số của lớp vượt giới hạn của device (hiếm)", thêm: giới hạn tính
      theo byte thực của bố cục mới (đỉnh 8 B của path đứng riêng ở buffer riêng, bản ghi 4 B mỗi path đứng riêng), nên
      một path trước đây bị bỏ vì giới hạn này nay có thể được vẽ, và (sau đó) một path khác có thể bị bỏ; vẫn không
      `over_budget`, `render` vẫn `Ok`. `docs/RELEASE_NOTES.md`, cùng mục "Thay đổi hành vi": một câu cùng ý.
  - **Đặc tả S-Q10: điều kiện mở WP "ưu tiên primitive trước hiệu ứng trang trí" (QC 3).** Đây là đặc tả **duy nhất**
    (issue #205 mục 3): nó chép quyết định của chủ dự án 2026-12-21 (PR #193, bình luận 7916548559) và thay đề xuất cũ của
    kế hoạch (đếm `main` `Ok` → HEAD `Err(Budget)`, đăng ký ở f0). Ngưỡng không đổi so với quyết định.
    - **Cảnh, ghim ở đây, trước f0** (53 cảnh, mỗi cảnh một lần; `Msaa::Off`, scale 1x, khung 1 của một
      `OffscreenRenderer` mới): ba ô paint `path_*` #9–#11; 50 ca đầu theo `index` tăng dần của bộ sinh b7
      (`generate` ở `offscreen/path_tests/random/generator.rs`, `SEED` = `0x5eed_b007_0064_2000` ở
      `offscreen/path_tests/random.rs:63`, scale 1x) có ít nhất một lớp với `paint` là gradient. Kit in danh sách `index`
      ở commit đăng ký f0.
    - **Ngoài tập cảnh** (Q-F12): hai ca "gradient sát ngân sách" và "bóng sát ngân sách" vẫn bắt buộc ở 6.2 và ở test
      f3 (`a_kept_gradient_can_drop_a_later_primitive`, `a_kept_shadow_can_drop_a_later_primitive`); `R`/`B`/`N` của hai
      ca báo riêng, **không** tính vào ngưỡng 1 % hay 10 %.
    - **S-Q10 không phủ bóng** (bộ sinh b7 không sinh bóng, ba ô `path_*` cũng không): hồi quy do giữ bóng dựa vào ca
      bóng của 6.2 (và test f3) và điều kiện mở (3).
    - **Mức ngân sách, ghim ở đây, trước f0**: `H + ⌊k·D/127⌋`, `k` = 0..127, bỏ mức trùng. `H` = phần giữ, `D` = byte
      instance để `main` vẽ đủ cảnh (gồm hiệu ứng), cả hai đọc ở cây B, tất định; cùng giá trị ngân sách ở hai cây. Kit ghi `H`, `D`,
      danh sách mức vào commit đăng ký trước lượt quét đầu tiên; ghim lại cây B (6.2) thì chỉ tính lại `H`, `D` theo cùng
      công thức.
    - **Đơn vị đếm**: cặp (cảnh, mức) duy nhất. `N` = số mức duy nhất của cảnh.
    - **Hồi quy `R`**: mức có ít nhất một primitive mà HEAD bỏ còn `main` vẽ, **kể cả khi cả hai cây cùng `Err(Budget)`**
      (gồm `main` `Ok` → HEAD `Err(Budget)`). **Lợi ích `B`**: đối xứng, mức có ít nhất một primitive mà `main` bỏ còn HEAD
      vẽ. Một mức có cả hai thì tính vào **cả** `R` lẫn `B`; không bù trừ trong mức, trong cảnh hay giữa các cảnh.
    - **Hiệu ứng không tính** vào `R` hay `B` (gradient lùi về màu đặc, bóng bị bỏ): báo riêng bằng `effects_skipped`.
    - **So theo từng primitive, không so tổng** (tổng bằng nhau vẫn có thể là hai primitive khác nhau). Không cần móc: phép
      nhận chỗ đi theo thứ tự vẽ và không rút lại quyết định cũ, nên kết cục của primitive `i` là hiệu của
      `paths_dropped` + `rects_dropped` + `glyphs_dropped` + `texts_skipped` + `viewports_skipped` giữa lượt vẽ
      tiền tố `i` primitive và tiền tố `i − 1`, cùng mức, bộ vẽ mới. Tự kiểm: không hiệu nào âm, và mọi mức của một cảnh ở
      cả hai cây có cùng số hiệu; lệch thì dừng, báo PM. (Sửa 2026-12-24: "tổng các hiệu bằng bộ đếm của list đầy đủ"
      đúng theo cách dựng, vì list đầy đủ là tiền tố cuối, nên không kiểm được gì.)
    - **Mở WP nếu một trong ba**: (1) có cảnh mà `R > 1 %` của `N` cảnh đó; (2) tổng `R` > 10 % tổng `B` của mọi cảnh (tổng
      `B` = 0 mà có hồi quy thì mở); (3) ứng dụng thật có hồi quy tái hiện được.
    - **Báo**: tử và mẫu tuyệt đối `R`/`B`/`N` từng cảnh và tổng, kèm số mức vừa `R` vừa `B`. Không đổi thước sau khi đo. Quét
      một lượt ở f7, kết quả ghi mục 9; chạm ngưỡng thì PM báo chủ dự án, không tự sửa trong WP này. Đây chỉ là
      ngưỡng mở WP, không miễn correctness, hard cap hay golden.
    - **Dự báo của mô hình** (A.7, chưa phải số đo): "gradient sát ngân sách" `R` = 12, `B` = 16, `N` = 128; "bóng sát ngân
      sách" `R` = 10, `B` = 18, `N` = 128. Hai cảnh này được dựng để chạm hệ quả I-F10 (d), nên nằm ngoài tập cảnh (Q-F12).
- **Q-F12** (mở 2026-12-22, issue #205 mục 3; **đã quyết 2026-12-24**: Opus quyết theo ủy quyền của chủ dự án) **Bỏ hai
  ca "sát ngân sách" khỏi S-Q10 trước f0** (55 → 53 cảnh). Lý do: theo dự báo trên, hai ca vượt ngưỡng 1 % ngay từ thiết
  kế (9,4 % và 7,8 % số mức), nên S-Q10 sẽ đòi mở WP "ưu tiên primitive" bất kể 53 cảnh còn lại; bỏ chúng thì ngưỡng
  mới phân biệt được cảnh thường với ca dựng sẵn. Hai ca vẫn bắt buộc ở 6.2 và test f3, `R`/`B`/`N` báo riêng, không tính
  vào ngưỡng; ngưỡng 1 % và 10 % giữ nguyên. Hệ quả: S-Q10 không phủ bóng, hồi quy bóng dựa vào 6.2 và điều kiện mở (3).
- **Duyệt hướng fix8 và điều kiện chặn của f4** (chủ dự án 2026-12-21, cùng bình luận 7916548559; ghi ở fix11, chỉ sao
  chép). Duyệt hướng fix8: lượt `Path` logic thực sự vẽ (không dùng độ dài buffer chung); pipeline/binding theo
  `PathDraw`; byte vật lý theo buffer. f4 **CHẶN** nếu thiếu: hai test f4 đã ghi; kiểm `Off`/`X4`/`Auto` ở khung trước
  và sau promotion; resident + streamed; cull/rỗng/bị từ chối; layer/viewport lồng; ảnh byte-exact khi cùng quyết định.
- **ADR 0015** (chủ dự án 2026-12-21, cùng bình luận; ghi ở fix11, chỉ sao chép): duyệt nguyên tắc: hàng GPU resident
  mesh riêng; trần nội bộ 8 MiB; `CacheKind::Other` chỉ để báo; hard cap tính held + reserved + pending_release đúng
  một lần; thả mục rảnh trước `R`/primitive, không đủ thì streamed; không đợi GPU trên đường cửa sổ. **Cần PR ADR
  riêng** sửa QĐ-3; chủ dự án review diff trước merge; f4 chưa triển khai trước ADR. **Trạng thái 2026-12-22: PR ADR
  riêng đã merge** (PR #206, `938c9fd`; bảng truy vết ở `changes/ADR-0015-resident-mesh.md`). ADR không còn chặn f4; các
  điều kiện khác của f4 (mục 5) giữ nguyên.

**PM** (đã quyết 2026-12-20; chủ dự án 2026-12-21: "Giữ quyết định PM Q-F6..9"):

- **Q-F6** Hàng "Số draw call" của WP-PATH mục 7 (`changes/WP-PATH.md:948`: "= số lượt `Path` sau gộp (vd. 100 path liên tiếp
  cùng clip ⇒ 1)", đo bằng `FrameStats::batches`). Bản đầu đề xuất đổi nghĩa thành "lượt" để H-1b vẽ mỗi path một lời gọi.
  **PM quyết 2026-12-20: KHÔNG đổi nghĩa; giữ định nghĩa gốc; nếu định nghĩa gốc không còn đo được sau thay đổi thì THÊM hàng
  mới "số lượt sau gộp" bên cạnh và giữ hàng gốc kèm cách đo tương đương; ngân sách không nới.** Hệ quả cho thiết kế (3.1): số
  lời gọi vẽ path phải bằng số lượt `Path` sau gộp, nên bố cục mới và kho thường trú chỉ áp cho path **đứng riêng** trong
  lượt; lượt nhiều path mã hoá như `main`. Khi đó mỗi lượt vẫn là đúng một lời gọi, `FrameStats::batches` vẫn đo đúng hàng gốc:
  không cần hàng mới; test `path_draw_calls_equal_merged_batches` đếm lời gọi trực tiếp làm cách đo kiểm chéo (D9).
- **Q-F7** Thứ tự. **PM quyết 2026-12-20:** f0 (đăng ký đo và probe, chỉ tài liệu/đo) làm ngay sau khi #171 (kit b9) merge;
  f1 (headless, tài liệu) độc lập; f2..f5 (đụng chỗ ghi đỉnh path) CHỈ SAU khi WP-LAYER b4 merge (cùng vùng
  `gpu/path.rs`/`gpu/draw.rs`). Bảng phụ thuộc ở mục 5.
- **Q-F8** `PATH_GPU_BYTES` = 8 MiB (bằng trần cache CPU; H2 và H3 thường trú cùng lúc dùng 0,57 MiB). **PM quyết
  2026-12-20: chấp nhận TẠM THỜI**; chốt chính thức bằng số đo f7 (byte kho đỉnh và số lần thu hồi của mọi cảnh f7, như cách
  chốt `α` của WP-BLUR), và còn phụ thuộc Q-F1 của chủ dự án (Q-F1 = không thì không có kho, trần không dùng). Q-F1 đã
  duyệt 2026-12-21, cùng câu "8 MiB chỉ là trần nội bộ ban đầu", khớp quyết định tạm thời này.
- **Q-F9** Tập nét UI (3.4) và ngưỡng "lộ ra mắt thường" 0,25 px (D7). **PM quyết 2026-12-20: chấp nhận làm ĐỀ XUẤT đăng ký**,
  với điều kiện liệt kê fixture chính xác trước khi đăng ký. Bảng fixture ở 3.4 (11 mã); đăng ký D7 ở f0 cùng các ngưỡng
  khác. Lưu ý cho PM: quyết định ghi "180 lưới" theo bản đầu, vốn đếm sai; tập hình đã đề xuất cho **220** lưới
  `Round/Round` (11 cấu hình × 5 bề rộng × 4 scale; A.4). Kế hoạch giữ nguyên tập hình và sửa số; nếu PM muốn đúng 180 thì
  bỏ hai cấu hình (đề xuất `UI-C16`, `UI-R8`: bán kính lớn nhất, A.3 dự đoán phủ thừa nhỏ nhất) trước khi đăng ký ở f0.
- **Q-F11** (mở ở fix10, review r10 mục 4; **chưa quyết, chờ chủ dự án**; không chặn f0–f3). Mã hiện có thả tài nguyên ở
  phép nhận chỗ **bị từ chối**: thiếu GPU thì `Gpu::instance_fits` thả từng bậc ô rảnh của pool (`gpu/draw.rs:1735-1748`)
  và `Admit` thả `R` khi `R` góp vào phần thiếu (`gpu/admit.rs:227-228`, `:237-242`, E-D3 "thả `R` trước khi tạo hay bỏ"), rồi mới
  từ chối. Ở khác biệt nhận chỗ của I-F10 (a) và (d), một cây từ chối (và thả) ở primitive mà cây kia nhận không thả,
  nên trạng thái sau khung khác: ô rảnh, `R` (khung sau dựng lại `R`: `scene_targets_created`, `scene_seeds`,
  `scene_copies`, `viewport_textures_created` của `ResourceStats`). Ví dụ (d): HEAD giữ gradient rồi bỏ hình sau, phép
  bỏ đó thả `R`, `main` lùi gradient, vẽ đủ, giữ `R`. Q-F10 = A và I-F10 chỉ nêu quyết định vẽ, ảnh, `Diagnostics` và
  `render` `Err(Budget)`; I-F10 (c) nêu "thả `R`" cho byte kho, không cho (a), (d). Câu hỏi: hệ quả trên bộ đếm tài
  nguyên của khung sau (thả ô rảnh, `R` ở phép bị từ chối) có thuộc phạm vi đã chấp nhận của Q-F10 = A không, hay cần
  ghi thêm vào I-F10 và `RELEASE_NOTES.md` ở f3? Kế hoạch không đổi hành vi và không tự quyết; mô hình A.7 (bảng 4.1
  `room`) nay tái hiện đúng tác dụng phụ này.

### 8.3 Chưa kiểm

| Điều | Kiểm ở |
|---|---|
| Câu chữ đặc tả WGSL về sai số phép chia `f32`, việc DXC gộp nhân-cộng (chỉ dùng làm lý do phụ để bác 1a; lý do chính là tiền đề của `path_ref`) | không cần nếu Q-F5 = không |
| Thuộc tính `step_mode: Instance` đọc phần tử `first_instance` khi `first_instance` ≠ 0 trên mọi backend của wgpu 31.0.1 (Vulkan, D3D12, Metal, WebGPU); `first_instance` ≠ 0 ở lời gọi trực tiếp không cần feature | f3 (CI lavapipe; WARP bằng test thật `first_instance_reads_the_record_on_this_adapter`, cổng riêng của f3) |
| `wgpu::Buffer` là handle đếm tham chiếu, giữ được trong `PathDraw` qua lúc mã hoá (registry cục bộ chỉ có wgpu 27.0.1, `Buffer` derive `Clone`; `Cargo.lock` dùng 31.0.1); thứ tự "handle drop trước khi trả byte" (3.1 mục 2) giữ được ở mọi đường | đầu f4; thứ tự: `path_draw_handles_drop_before_store_bytes` (f4) |
| Chi phí ns mỗi đơn vị `A_x` của lyon quét ngang (trọng số 7 chỉ đo cho quét dọc) | f7 (T4) |
| Test có sẵn nào khẳng định vùng tô biểu đồ bị từ chối (grep `chart`, `stress_` ở `graphics/path.rs`) | đầu f2 |
| Lưới lyon quét ngang có qua lọc I-P8 như lưới dọc | f2 (Oracle 4 ép ngang) |
| Độ lớn M2, M3 trên nét 1–4 dp | f5 |
| Số B3 và H1..H3 của b9 (đang đo lại) | #171; không dùng làm cơ sở |
| Chi phí khung nâng lên với nhiều path | f7 (báo số) |
| `Queue::on_submitted_work_done` của wgpu 31.0.1: callback gọi khi nào trên native (trong `device.poll(Poll)`, hay cả trong `submit`), có cần `poll` không, và trên WebGPU (mốc `completed` ở cửa sổ, 3.1 mục 2): **chưa xác minh** | native: **f3**, test GPU thật `submitted_work_done_advances_completion` (cổng riêng: `ok` trên home1, lavapipe, WARP); đường cửa sổ: f4 `completion_advances_without_gpu_timing_or_pending_bytes`; WebGPU: chưa kiểm (không chạy trình duyệt, mục 0); không dùng được ⇒ đường lùi đã ghi ở 3.1 |
| `create_buffer_init` của wgpu 31.0.1 đưa lệnh tải lên vào "pending writes" đi cùng submit kế (lý do `last_submit` của mục mới = `submitted + 1`, 3.1 mục 2); drop buffer có lệnh tải lên chưa submit hay còn bay thì wgpu tự hoãn giải phóng | đầu f4 (đọc mã wgpu 31.0.1 khi có trong registry); cách bảo thủ đúng cả khi sai (byte chỉ tính lâu hơn) |
| Runner `windows-latest` của job `check` có adapter WARP mà test GPU của crate dùng (job không đặt `MACON_REQUIRE_GPU`, nên thiếu adapter thì test in `SKIPPED`) | PR f3 (cổng riêng); thiếu ⇒ f3 không merge, báo PM |
| Dòng trích từ `offscreen.rs`, `gpu/draw.rs`, `gpu/context.rs`, `docs/SDK.md` sau khi gộp `main` `1f99b1f` (kế hoạch trích theo `2518887`) | đầu mỗi bước chạm các tệp đó |
| Số dòng `tệp:dòng` còn lại của kế hoạch và mô hình sau khi gộp `main` 2026-12-24 (issue #205 chỉ đối chiếu lại dòng của `attach_memory`, `fit_memory` ở 6.2 và của `Accounting` trong docstring mô hình: `totals` `resource/mod.rs:511`, `fits` `:503`, `gpu_short` `:496`) | đầu mỗi bước chạm các tệp đó |
| `size_of::<ResidentKey>()` = 72 B (ước: `PathKey` 40 B với đệm, `offset_bits` 16 B, `FrameCoords` 16 B) | f4 (test `size_of`) |
| Lượt b1 fix1 (R3 của 3.4: 183 lưới, mọi mẫu X4 và tâm, `τ_o` = 0,002) tái dựng được từ mô tả trong `WP-PATH.md:1563-1569` (test gốc không commit) | f5; lệch ⇒ báo PM, R1/R2 vẫn là cổng |
| Móc `fill_atlas` (`gpu/text_render.rs:326`) gọi được từ test offscreen để ép lần vẽ bị bỏ (I-F12 (c)) | f4 |
| Biến thể cửa sổ của `a_kept_gradient_can_drop_a_later_primitive`/`a_kept_shadow_can_drop_a_later_primitive` dựng được theo khuôn `gpu/window_msaa_tests.rs` (bộ vẽ cửa sổ không có cửa sổ thật, đặt ngân sách, đọc `Diagnostics` và kết cục khung) | f3; không dựng được ⇒ kiểm phía cửa sổ bằng móc ngân sách CPU của `LayerBuild` và báo PM |
| Đặt được kho có mục còn bay lúc `attach_memory` trong test offscreen (lần thử trả `Err` vẫn submit, `offscreen.rs:828-835`) mà không cần móc mốc | f4 (`attach_memory_moves_pending_store_bytes`); không được ⇒ móc chỉ test giữ `completed` |
| Lời văn cuối của dòng `SDK.md`/`RELEASE_NOTES.md` theo Q-F10 = A (nội dung ở 8.2) qua `check_user_docs.py` | f3 |
| Mọi số RTX, web | #116; nợ chung |


### 8.4 Giả định về mã hiện có (đối chiếu ở fix5)

Lớp lỗi của review r4 và r5: kế hoạch giả định hành vi mã hiện có mà chưa đọc mã. Fix5 đọc lại mọi khẳng định về hành vi
mã hiện có mà thiết kế dựa vào, và đối chiếu cả 79 tham chiếu `tệp:dòng` với cây `97d73c2`. Kết quả: 6 khẳng định hành vi
sai (hàng 1–6), 2 tham chiếu trỏ sai mã (hàng 7, 8), 11 tham chiếu (12 chỗ) lệch dòng do trộn hai cách đánh số (hàng 9); đã sửa
hết ở chỗ dùng. Các hàng "đúng" là điều thiết kế tiếp tục dựa vào. Hàng 21–24 thêm ở fix6 (review r6 mục 4), đọc bằng
Strix ở cây `d895f60` (cột `tệp:dòng` của các hàng đó theo cây này). Hàng 25–27 thêm ở fix7 (review r7 mục 1, 3), đọc
bằng Strix ở `627447f`; `gpu/draw.rs`, `offscreen.rs` không đổi từ `97d73c2`/`d895f60` nên số dòng trùng cây đầu tài liệu.
Hàng 28–30 thêm ở fix8 (review r8 mục 4, 5), đọc bằng Strix 0.2.8 (`body`, `refs`) ở `c411adf`; `gpu/batch.rs`,
`gpu/draw.rs`, `gpu/samples.rs` không đổi từ `97d73c2` (`git diff --stat` rỗng), nên số dòng trùng cây đầu tài liệu.

| # | Khẳng định (về mã hiện có) | `tệp:dòng` (cây `97d73c2`) | Đối chiếu |
|---|---|---|---|
| 1 | `reclaim_textures` luôn chờ GPU, nên sau nó đặt được `completed ← submitted` | `gpu/context.rs:789-791` → `gpu/textures.rs:239-251`: `pending_release() == 0` ⇒ `Ok(false)` ở `:244-245`, trước `check_health` `:247` và `wait_idle` `:248` | **SAI** (review r5 mục 1). Chỉ `Ok(true)` là đã chờ; sửa 3.1 mục 2 (i-b), I-F12 (b), PF-26 |
| 2 | Đường lùi cửa sổ có "lần chờ có sẵn (`TextureStore::reclaim`)" | nơi gọi `reclaim_textures` duy nhất: `offscreen.rs:761`; `reclaim` trong `create` bỏ giá trị trả về: `gpu/textures.rs:204-206` | **SAI**. Cửa sổ chỉ tiến ở mất device; sửa 3.1 mục 2 |
| 3 | Cửa sổ có "lần vẽ bị bỏ trước submit" khi `NeedsRetry` | `gpu/surface.rs:353` (`submit_frame` luôn), `:244` (present), `gpu/frame.rs:76-77` (`NeedsRetry(AtlasReset)`); `discard_frame` chỉ ở `offscreen.rs:816` | **SAI**. Với kho đó là submit thường; sửa 3.1 mục 2, R-F9 |
| 4 | `Gpu::fit_memory` chỉ được gọi khi đã giữ khoá GPU | offscreen: trong khoá, `offscreen.rs:350-353`; cửa sổ: không khoá, `gpu/surface.rs:145-148` | **SAI** cho cửa sổ (cửa sổ không dùng khoá toàn cục); sửa 3.1 mục 2 |
| 5 | Test nguồn `window_path_sources_never_wait_for_the_gpu` khẳng định bộ vẽ cửa sổ gọi một hàm | `gpu/frame_timer.rs:438-460`: chỉ cấm `wait_indefinitely`/`PollType::Wait` trong danh sách tệp | **SAI**. f4 thêm khẳng định nguồn mới; sửa I-F12 test |
| 6 | Lệch > 0,25 px đổi độ phủ một mẫu X4 ở mọi pha | vị trí mẫu `graphics/golden_cpu.rs:518`; A.4: khe 0,25 px chỉ với cạnh dọc/ngang, tới 0,3536 px với cạnh chéo | **SAI** cho cạnh chéo (review r5 mục 4); sửa 3.4, ngưỡng giữ |
| 7 | (i) trích `offscreen.rs:495-497` cho lần chờ của `read_back` | `:495-497` là `Gpu::scene_events`; lần chờ ở `offscreen.rs:885-889`, `gpu_idle` ở `:522-524` | **trỏ sai**; sửa |
| 8 | wgpu giữ bộ nhớ texture đã huỷ, trích `gpu/context.rs:678-687`, `gpu/textures.rs:392-404` | `context.rs:678-688` là `finish_attachments`; sổ texture giữ byte texture đã huỷ tới lần GPU rảnh: `gpu/textures.rs:341-365`, `:397-409` | **trỏ sai**; sửa |
| 9 | Dòng trích theo `2518887` trộn với dòng của cây hiện tại | `gpu/draw.rs` 2071→2060, 2121-2130→2110-2119, 1380-1398→1376-1383, 2198-2211→2188-2202, 1472-1483→1460-1471; `gpu/batch.rs` 49-69→58-86; `gpu/context.rs` 651-662→678-688; `offscreen.rs` 764-779→811-826, 781-786→828-835, 578-582→627-629 (hai chỗ), 559→606 | **lệch dòng**; chuyển hết sang cây hiện tại (đầu tài liệu) |
| 10 | `render` trả `Ok` ⇒ `read_back` đã chờ GPU xong mọi việc đã gửi | `offscreen.rs:876` (submit), `:885-889` (`poll(wait_indefinitely)`, lỗi ⇒ `Err`), `:522-524` (`gpu_idle` khi `Ok`) | đúng |
| 11 | `wait_idle` submit rồi chờ mọi việc đã gửi, có hạn; `make_room_for_upload` chờ trong `create`/`update` | `gpu/textures.rs:608-620`, `:587-599`, gọi ở `:272`, `:319` | đúng (không là mốc của kho) |
| 12 | Mất device: offscreen kiểm đầu lần thử, phần còn lại không chạm device, trong khoá GPU | `offscreen.rs:454` (khoá), `:473-474`, `:536-550`; `gpu/context.rs:637-642` | đúng |
| 13 | Cửa sổ phát hiện mất device đầu `render`, không vẽ | `gpu/surface.rs:202-209` | đúng |
| 14 | `FrameTimer::harvest` bỏ `poll` khi không có bộ đo đang chờ | `gpu/frame_timer.rs:308-312` | đúng |
| 15 | `set_budget` chỉ gán; "Texture đã tạo không bị thu hồi khi ngân sách giảm" | `offscreen.rs:626-629`, `gpu/surface.rs:151-153` | đúng |
| 16 | `fit_memory` của offscreen không lấy khoá khi không có gì để thả; `attach_memory` giữ khoá | `offscreen.rs:343-354`, `:328-330` | đúng |
| 17 | `lock_gpu` chỉ dùng ở offscreen; `before_destroy` là móc chỉ test, `TargetPool` gọi nó | Grep `lock_gpu()`: chỉ `offscreen.rs` và test của `gpu/lock.rs`; `gpu/lock.rs:73-83`, `gpu/targets.rs:545-549` | đúng |
| 18 | Lần thử lỗi vẫn submit, không `read_back`; atlas đầy ⇒ `discard_frame` rồi vẽ lại | `offscreen.rs:828-835`, `:811-826` | đúng |
| 19 | `draw_screened` gọi `room.admit` cả với lưới rỗng (cache trúng) | `gpu/path.rs:500-503` | đúng |
| 20 | `fill_atlas` là móc chỉ test; `TextureStore::simulate_device_lost`, `idle_count` chỉ test | `gpu/text_render.rs:324-326`; `gpu/textures.rs:142-144`, `:417-421` | đúng |
| 21 | `Gpu::attach_memory` cho `R` rời sổ cũ trước bước có thể lỗi, gắn pool rồi cache giữ lại vào sổ mới; lỗi ⇒ mọi cache rời mọi sổ; thành công ⇒ cache lưới path theo sổ mới (fix6, đọc ở `d895f60`) | `gpu/context.rs:545-564`: `leave_ledger` `:548-551`, `targets.attach`/`retained.attach` `:552-555`, nhánh lỗi `targets.detach`/`retained.detach`/`path.detach` `:556-559`, `path.attach` `:561` | đúng; quy tắc đổi sổ của kho theo cùng khuôn (3.1 mục 2, "Đổi sổ") |
| 22 | `PathState::attach`/`detach` bỏ `CacheLink` cũ; drop `CacheLink` gỡ cache khỏi sổ | `gpu/path.rs:943-946`, `:949-952`; `memory/mod.rs:972-975` (`CacheLink`), `:1049-1053` (`Drop`) | đúng |
| 23 | `PathState::report` đăng ký lười `macon.path_mesh` chỉ khi cache có mục; lỗi đăng ký (tên trùng) ⇒ chạy không sổ, thử lại ở lần báo sau | `gpu/path.rs:964-978` (`entries > 0` ở `:967`) | đúng; kho **không** chép điều kiện số mục (đăng ký khi byte kho > 0, PF-28) |
| 24 | `OffscreenRenderer::attach_memory` giữ khoá GPU; bộ vẽ cửa sổ không; `gpu_bytes_held` ở mức `Gpu`, không theo sổ; test có sẵn cho đổi sổ lỗi | `offscreen.rs:329-334` (`lock_gpu` `:330`); `gpu/surface.rs:137-142`; `gpu/context.rs:706`; `offscreen/scene_pool_tests.rs:147` (`a_failed_ledger_change_leaves_every_ledger_and_can_be_retried`) | đúng |
| 25 | `LayerRoom::exceeds_limits` kiểm riêng buffer đỉnh (12 B mỗi đỉnh) và buffer chỉ số path của lớp với giới hạn, và chỉ số đỉnh ≤ `u32::MAX`; `fits`/`admit` gọi nó **trước** phép nhận chỗ (fix7, đọc bằng Strix ở `627447f`; `gpu/draw.rs` không đổi từ `97d73c2`) | `gpu/draw.rs:240-254` (hàm `:242-254`; bản trước trích `:243-255`, lệch một dòng), `fits` `:258-263`, `admit` `:265-284` | đúng; quy tắc của HEAD theo bố cục mới (3.1 mục 1) |
| 26 | Giới hạn = `max_buffer_size` của device, test hạ được; path bị loại đếm `paths_dropped` và chỗ của lớp, không `over_budget`, không thả gì | `gpu/draw.rs:2130-2138` (`path_buffer_limit`), `:2066-2070` (nhánh `Drawn::Refused if over_limit` của `place_path`); `gpu/context.rs:985` (`Gpu::set_path_buffer_limit`); `offscreen/path_tests.rs:861` (`a_path_over_the_buffer_limit_releases_nothing`); `docs/SDK.md:341` | đúng |
| 27 | Offscreen trả `Err` sau khi vẽ vẫn submit mà không `read_back`, nên mục kho dùng ở lần đó còn bay tới lần chờ thành công kế (cơ sở của I-F10 (c) cho offscreen, fix7) | `offscreen.rs:828-835` (hàng 18), mốc chỉ tiến ở `:885-889`/`:522-524` (hàng 10) và `reclaim_textures` `Ok(true)` (hàng 1) | đúng (suy từ hàng 1, 10, 18; không đọc lại mã) |
| 28 | Bộ đếm chỉ số path của `BatchPlan` là `u32`, `push` đặt `first = *total` rồi cộng `count` không kiểm; `place_path` đẩy `indices as u32`; `encode_pass` vẽ `first..first + count`; `exceeds_limits` không kiểm số chỉ số so với `u32::MAX` (chỉ byte và số đỉnh) | `gpu/batch.rs:41-50` (`path_indices: u32` `:49`), `:58-86` (`:71`, `:72`), `Batch` `:31-38`; `gpu/draw.rs:2120`, `:1402`, `:242-254` | đúng; review r8 mục 4 đúng: nếu lượt thường trú đi qua `push` như nay thì tràn (3.1 mục 1, "Bộ đếm") |
| 29 | "Lớp có path" suy từ buffer chỉ số path của lớp: `has_path()` = `path_indices > 0`, dùng chọn số mẫu (`Msaa::Auto` không path ⇒ 1); `probe_add_path` trả `!build.path_indices.is_empty()`; nơi gọi probe chỉ là test | `gpu/batch.rs:54-56`; `gpu/draw.rs:698`, `:704-706`; `gpu/samples.rs:14-16`; `gpu/draw.rs:342-362` (`:356`); `offscreen/path_paint_tests.rs:429`, `:453`, `offscreen/path_tests.rs:884`, `:903` | đúng; review r8 mục 5 đúng, và rộng hơn review nêu: số mẫu `Auto` cũng sai cho lớp chỉ có path thường trú (3.1 mục 1, "Lớp chỉ có path thường trú") |
| 30 | `encode_pass` tạo pipeline path khi buffer chỉ số không rỗng, dựng `path_buffers` chỉ khi đó, nhánh `BatchKind::Path` cần `Some((vertices, indices))`; `instance_bytes` và `used` cộng độ dài buffer | `gpu/draw.rs:1262` (`encode_pass`), `:1313`, `:1370`, `:1462-1471`, `:1306-1307`; `LayerBuild::used` `:201-210`, `BuiltLayer::used` `:446-455` | đúng (hàng 29) |

### 8.5 Việc chuyển sang WP triển khai (fix10)

Không đổi hành vi; làm khi viết mã f4 (hay f3 với `room`), không chặn merge kế hoạch.

- Bảng 4.1 là đặc tả trình tự của f4: mỗi bước ghi "f4" phải thành đúng một nhánh hay hàm của `gpu/path_store.rs` /
  `gpu/draw.rs` theo cùng thứ tự; PR f4 dẫn tệp:dòng của từng bước vào bảng (thay chữ "f4") và chạy lại `model.py
  --check`. Bước `store` của `admit` chèn vào chuỗi thả ô rảnh **trước** `R` ở cả hai nhánh (`R` vắng: vòng lặp của
  `Gpu::instance_fits`, `gpu/draw.rs:1735-1748`; `R` sống: `Admit::reclaim`, `gpu/admit.rs:132-154`).
- Số dòng mã hiện có (fix11, review r11 mục nhỏ; đọc lại một lượt bằng Strix 0.2.12 `body`/`refs`/`outline` ở
  `origin/main` `c1f5059`, cây của bảng 4.1). Ghi chú của fix10 ở đây sai: nó cho rằng số đọc ở cây cũ lệch và thay
  bằng số lệch. Số đúng: `TextureStore::reclaim` `gpu/textures.rs:239-251` (`pending_release() == 0` `:244`,
  `check_health` `:247`, `wait_idle` `:248`, `gpu_idle` `:249`; tức số của 3.1 mục 2 và 8.4 vốn đúng); `read_back`
  `poll(wait_indefinitely)` `offscreen.rs:885-889` (`.poll` `:888`); `Gpu::instance_fits` `gpu/draw.rs:1730-1750`
  (phép kiểm `headroom` `:1736-1738`, `gpu_short` `:1740`, `release_next_idle` `:1741-1744`, từ chối `:1746`);
  `Gpu::instance_room` `:1758-1768`; `Admit::reclaim` `gpu/admit.rs:132-154` (`gpu_short` `:134-137`, thả ô rảnh
  `:139-146`); `Admit::admit_with_scene` `:220-251` (`verdict` `:221`, `Fits` `:226`, `FitsAfterShed`/`NoFit` `:227-228`,
  `shed_scene` `:237-242`); `TargetPool::release_next_idle` `gpu/targets.rs:384-389`; `Accounting::gpu_short`
  `resource/mod.rs:379-382`, `fits` `:386-389`, `totals` `:394-406` (CPU `:404`). Bảng 4.1 (sinh từ `STEPS`), docstring
  của mô hình và các chỗ dẫn trong thân bài đã theo số này; lịch sử (mục 9) giữ nguyên số đã ghi lúc đó.
- ADR 0015 sửa 15 là nguồn của hợp đồng kho; phần thân bài nói lại chỉ là chi tiết. Đầu f4 PM chốt các câu hỏi mà PR #206
  để mở (thứ tự thả so với `LayerCache`; `FramePins` hay tập ghim riêng; byte kho vào `ResourceLedger` hay cộng vào
  `gpu_bytes_held`; bảo trì Q-P16), và `Gpu::texture_budget` phải trừ thêm byte kho.
- Q-F11 (8.2): nếu chủ dự án đòi ghi hệ quả, thêm vào I-F10 và `RELEASE_NOTES.md` ở f3; không đổi mã.

## 9. Lịch sử và kết quả

- 2026-12-20: bản đầu (chỉ tài liệu). Đọc mã ở `origin/main` `2518887`, lyon 1.0.23, nhánh `feat/wp-path-b9` (`a02b471`) cho
  kit và số lịch sử. Mô hình `changes/WP-PATH-PERF2/model.py` chạy cục bộ (`MODEL_CHECK=OK`). Không chạy cargo.
- 2026-12-21: fix1 theo review Codex r1 (2 chặn, 8 nên sửa, 2 nhỏ) và quyết định PM Q-F6..Q-F9 (2026-12-20): I-F1 giới
  hạn ở khung cả hai cây đủ tài nguyên, thay đổi do ngân sách thành I-F10; I-F4 viết lại cho ngân sách giảm lúc chạy (thu
  hồi ở lần vẽ kế); lịch sử nâng lên hai thế hệ có trần và vòng đời buffer thường trú (I-F12); H-1b chỉ cho path đứng riêng
  (Q-F6); H-4 tách tái hiện tập lịch sử (R1–R3) khỏi phép đo dày, I-F9 có số kỳ vọng tính từ toạ độ, 11 mã fixture (220
  lưới, sửa số 180); probe f0 không cần móc của f2; bộ điều khiển A/B hai cây; `model.py --check` so đúng bằng, thêm A.4.
  Mô hình chạy lại cục bộ (`MODEL_CHECK=OK`). Không chạy cargo.
- 2026-12-21: fix2 theo review Codex r2b (4 chặn, 5 nên sửa, 1 nhỏ) và quyết định chủ dự án Q-F1..Q-F5 (2026-12-21, ghi
  nguyên văn ở 8.2). Gộp `origin/main` `1f99b1f` (không xung đột). Vòng đời kho: mốc submit/mốc xong, byte thu hồi trả
  ngay hay chờ theo đợt gắn chỉ số submit, commit/rollback của lần thử (khôi phục cả mục thu hồi trong lần vẽ bị bỏ), thang
  ngân sách chỉ thả mục trả ngay được (R-F6 sửa kỳ vọng); kỳ vọng A/B theo giai đoạn f0/f2/f3/f4 (6.2); bộ nghiệm thu "dừng ở
  f3" (7.3); điều kiện quyết định của chủ dự án trong bảng phụ thuộc; cận hai phía cho I-F9 (b2); I-F3 hai phạm vi; tổng 600
  khung tính từng khung từ kho rỗng (sửa số cũ); `model.py --check` thành một nguồn số: bảng `EXPECTED` gồm mọi số (cả A.3,
  tổng 600 khung, dòng ước lượng), kiểm khối đầu ra của phụ lục A và số trích ở thân bài. Thêm test và PF-21, PF-22 (6.3).
  Kết quả chạy trên home1 (`remote-check.sh`, cây ở `8751c75`): (1) `python3 -X utf8 changes/WP-PATH-PERF2/model.py
  --check` ⇒ `MODEL_CHECK=OK`, `python3 tools/generate_codemap.py --check` ⇒ khớp, `python3 -m unittest discover -s tools`
  ⇒ 307 test OK, `REMOTE_EXIT=0`; (2) cổng: `cargo fmt --check`, `cargo clippy --workspace --all-targets --locked -- -D
  warnings`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked`, `cargo test --workspace --locked --
  --skip offscreen_` (37 dòng `test result: ok`, 1.606 passed, 0 failed), `python3 tools/check_boundaries.py` (OK), rồi
  `model.py --check` lần nữa ⇒ `REMOTE_EXIT=0`. Test GPU `offscreen_*` bị bỏ qua theo lệnh cổng; không có mã sản phẩm mới.
- 2026-12-21: fix3 theo review Codex r3 (2 chặn, 2 nên sửa, 1 nhỏ) và quyết định thiết kế của PM: bỏ "thu hồi tạm + hoàn
  tác"; thu hồi tự nguyện chỉ chạm mục rảnh GPU đã xong, drop buffer và trả byte ngay, thả bắt buộc drop ngay và giữ byte
  chờ trả tới mốc; bất biến sổ kiểm sau mọi thao tác (I-F2, I-F12 (c) viết lại), mô hình tham chiếu ngẫu nhiên A.6 với
  đột biến cơ chế r3; đứng riêng theo lượt thực tế của `BatchPlan::push` (đứng riêng tạm, chuyển khi gộp; I-F10 (b) bỏ,
  I-F11 viết lại, cảnh A/B H5, mô hình A.7); mốc `completed` của cửa sổ tiến độc lập GPU timing và byte chờ trả (callback
  sau mọi submit, `poll(Poll)` đầu mọi lần vẽ khi kho có mục; test callback thật chuyển sang f3); miền đo H-4 là miền hình
  học đầy đủ (I-F9 (b3)); công thức `390·steps` của tô Bézier sửa cho khớp mô hình. Kiểm phát hiện bằng mã: chặn 2 đúng về
  lớp lỗi, nhưng ca đầu (path B cùng clip bị cull giữa A và C) không làm quy tắc r3 lệch; các ca chữ không glyph, nhóm
  clip rỗng, path bị cull trong nhóm clip khác thì có (A.7). Kết quả chạy trên home1 (`remote-check.sh`, cây ở `d7ef920`,
  một lượt nối bằng `&&` với `set -o pipefail`): `python3 -X utf8 changes/WP-PATH-PERF2/model.py --check` ⇒
  `MODEL_CHECK=OK`; `python3 tools/generate_codemap.py --check` ⇒ khớp; `python3 -m unittest discover -s tools` ⇒ 307 test
  OK; `cargo fmt --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings`; `RUSTDOCFLAGS="-D warnings"
  cargo doc --workspace --no-deps --locked`; `cargo test --workspace --locked -- --skip offscreen_` (37 dòng `test result:
  ok`, 1.610 passed, 0 failed); `python3 tools/check_boundaries.py` (OK) ⇒ `REMOTE_EXIT=0`. Test GPU `offscreen_*` bị bỏ
  qua theo lệnh cổng; không có mã sản phẩm mới.
- 2026-12-21: fix4 theo review Codex r4 (2 chặn, 4 nên sửa, 1 nhỏ); giữ quyết định Q-F1..Q-F9 và thiết kế thu hồi của PM.
  Kiểm cả 7 phát hiện bằng mã và mô hình: đều đúng. (1) Mất device thả mọi mục (kể cả mục chưa submit) và mọi đợt chờ trả,
  sổ về 0, thế hệ device mới (3.1 mục 2, I-F12 (b), PF-23); A.6 sinh tổ hợp thao tác bằng ngẫu nhiên và vét cạn mọi chuỗi
  ≤ 10 thao tác, kèm đột biến của bản fix3. (2) Phép nhận chỗ của `main` có đường lùi gradient về màu đặc và bỏ bóng, nên
  "HEAD không bao giờ khắt khe hơn" sai sau khác biệt đầu tiên: I-F10 viết lại thành điều đúng (khác biệt đầu tiên luôn về
  phía HEAD rộng hơn; sau đó cả hai chiều, thêm (d)), nêu phương án tương đương `main` không chọn kèm chi phí, câu hỏi
  Q-F10 cho chủ dự án (chặn f0 và f3), ca A/B "gradient sát ngân sách" và lượt đối chứng ngân sách đủ. Phát hiện thêm khi
  mô hình hoá: `draw_screened` gọi `room.admit` cả với lưới rỗng, nên lưới rỗng phải xin chỗ như `main` (PF-25).
  (3) A.7 viết lại thành hai mô hình độc lập (`main` và fix3, buffer riêng, so ở đầu ra). (4) `--check` kiểm số ghim theo
  hàng (`PINS`, 58 hàng, 139 trường) và tự kiểm bằng đột biến (139/139 bị bắt). (5) JSON A/B thêm số lượt Path và lời gọi
  path. (6) `fit_memory` thả kho trong khoá GPU (`store_wants_fit`, test hai luồng, PF-24). (7) Mô hình chỉ `use` mục đã
  có; số A.6 tính lại. Kết quả chạy trên home1 (`remote-check.sh`, cây ở `03a714c`, một lượt nối bằng `&&` với `set -o
  pipefail`, đầu ra `cargo test` ghi vào tệp rồi mới lọc): `python3 -X utf8 changes/WP-PATH-PERF2/model.py --check` ⇒
  `MODEL_CHECK=OK` (số ghim 139/139 bị bắt); `python3 tools/generate_codemap.py --check` ⇒ khớp; `python3 -m unittest
  discover -s tools` ⇒ 307 test OK; `cargo fmt --check`; `cargo clippy --workspace --all-targets --locked -- -D
  warnings`; `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked`; `cargo test --workspace --locked --
  --skip offscreen_` (37 dòng `test result: ok`, 1.610 passed, 0 failed); `python3 tools/check_boundaries.py` (OK) ⇒
  `REMOTE_EXIT=0`. Test GPU `offscreen_*` bị bỏ qua theo lệnh cổng; không có mã sản phẩm mới.
- 2026-12-21: fix5 theo review Codex r5 (1 chặn, 3 nên sửa, 1 nhỏ); giữ Q-F1..Q-F9, Q-F10 vẫn chờ chủ dự án (hai phương
  án giữ nguyên). Kiểm cả 4 phát hiện bằng mã: đều đúng. (1) `TextureStore::reclaim` trả `Ok(false)` ngay khi không có
  byte chờ trả, trước `wait_idle` (`gpu/textures.rs:244-245`): mốc `completed` của offscreen chỉ tiến ở lần chờ đã thành
  công (`read_back` của `render` `Ok`, `reclaim_textures` trả `Ok(true)`), không ở `Ok(false)`/`Err`; mô hình A.6 có
  `reclaim_textures` theo mã và đột biến `mark_on_ok_false` (PF-26, test `reclaim_without_pending_textures_keeps_completion`).
  (2) I-F3 (b) nêu phạm vi ngân sách (b-i) ngân sách đủ chứa kho, (b-ii) mọi byte kho trả ngay được; ngoài đó là I-F10
  (c); mô hình kiểm mệnh đề ở mọi phép nhận chỗ của lần thử không path, in ba ca, đột biến `ladder_skips_store` (PF-13);
  thêm test `a_path_free_list_with_in_flight_store_bytes_is_i_f10_c`. (3) A.6 có lịch sử `prev`/`cur` và oracle I-F12 (a)
  (bảng (H), vét cạn ≤ 11 thao tác, giới hạn phạm vi ghi ở 3.1), đột biến `promote_first_frame` (PF-3), `cur_not_cleared`
  (PF-18), `discard_swaps_history` (PF-20) đỏ; bảng (S) giữ lịch sử trừu tượng hoá cho phép kiểm sổ. (4) Cơ sở của ngưỡng
  0,25 px viết lại theo mức đã chứng minh (khe mẫu X4 0,25 px chỉ cho cạnh dọc/ngang, tới 0,3536 px cho cạnh chéo; A.4).
  Rà thêm toàn bộ kế hoạch (lớp lỗi r4, r5): bảng 8.4, 6 khẳng định hành vi sai (gồm khung cửa sổ có `NeedsRetry` vẫn
  submit, `Gpu::fit_memory` của cửa sổ không khoá, test nguồn chỉ cấm `Wait`), 2 tham chiếu trỏ sai mã, 11 tham chiếu
  lệch dòng; mọi `tệp:dòng` chuyển sang cây hiện tại. Kit đột biến 26 PF (≥ 21/26).
  Kết quả chạy trên home1 (`remote-check.sh`, cây ở `c20035e`, một lượt nối bằng `&&` với `set -o pipefail`, đầu ra
  `cargo test` ghi vào tệp rồi mới lọc): `cargo fmt --check`; `cargo clippy --workspace --all-targets --locked -- -D
  warnings`; `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked`; `cargo test --workspace --locked --
  --skip offscreen_` (37 dòng `test result: ok`, 1.610 passed, 0 failed); `python3 tools/check_boundaries.py` (OK);
  `python3 -X utf8 changes/WP-PATH-PERF2/model.py --check` ⇒ `MODEL_CHECK=OK` (số ghim 143/143 bị bắt); `python3
  tools/generate_codemap.py --check` ⇒ khớp; `python3 -m unittest discover -s tools` ⇒ 307 test OK ⇒ `REMOTE_EXIT=0`.
  Test GPU `offscreen_*` bị bỏ qua theo lệnh cổng; không có mã sản phẩm mới.
- 2026-12-21: fix6 theo review Codex r6 (1 chặn, 3 nên sửa, 1 nhỏ) và quyết định chủ dự án Q-F10 = A (2026-12-21, #193,
  nguyên văn ở 8.2). Kiểm cả 5 phát hiện bằng mã và mô hình: đều đúng. (1) Lớp lỗi r5/r6 (mô hình và oracle không độc
  lập, không phân biệt trạng thái): mỗi lần vẽ path đứng riêng có bốn kết cục (dùng mục, nâng lên, vẽ không thường trú,
  bị bỏ); chỉ path **thực sự vẽ** không thường trú vào `cur` (3.1 mục 2, I-F12 (a)); oracle của A.6 tính từ sự kiện thô,
  không đọc lịch sử của mô hình; ca ngân sách 0 B và thiếu 1 B; đột biến `record_rejected` (PF-27) đỏ ở mọi hạt giống
  và vét cạn (H); số A.6 tính lại (S ≤ 10 thao tác: 4.820.529.669 chuỗi; H ≤ 11: 44.568.132.836 chuỗi). (2) Bảng kỳ
  vọng 6.2 chỉ theo A, thêm ca "bóng sát ngân sách"; phương án B còn một đoạn lịch sử; I-F10 (d) có biên đủ/thiếu 1 B
  của hai ca (A.7) và bộ đếm đúng; dòng `SDK.md`/`RELEASE_NOTES.md` cho f3 và điều kiện mở WP riêng (ngưỡng đề xuất, chờ
  duyệt) ở 8.2. (3) Lần thử bị bỏ chỉ ở offscreen cả trong mô hình; phản ví dụ của `discard_swaps_history` bắt đầu
  bằng offscreen. (4) Đổi sổ: quy tắc byte chờ trả và lỗi đăng ký (3.1 mục 2 "Đổi sổ", I-F12 (f), 8.4 hàng 21–24, test
  `attach_memory_moves_pending_store_bytes`, PF-28; A.6 có thao tác gắn sổ mới/lỗi). (5) Thứ tự trần rồi ngân sách của
  phép nâng lên và ngoại lệ thu hồi nội bộ (3.1 mục 2, I-F4 (b)). Kit đột biến 28 PF (≥ 23/28).
  Kết quả chạy trên home1 (`remote-check.sh`, cây ở `02d986e`, một lượt nối bằng `&&` với `set -o pipefail`, đầu ra
  `cargo test` ghi vào tệp rồi mới lọc): `cargo fmt --check`; `cargo clippy --workspace --all-targets --locked -- -D
  warnings`; `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked`; `cargo test --workspace --locked --
  --skip offscreen_` (37 dòng `test result: ok`, 1.610 passed, 0 failed); `python3 tools/check_boundaries.py` (OK);
  `python3 -X utf8 changes/WP-PATH-PERF2/model.py --check` ⇒ `MODEL_CHECK=OK` (số ghim 157/157 bị bắt); `python3
  tools/generate_codemap.py --check` ⇒ khớp; `python3 -m unittest discover -s tools` ⇒ 307 test OK ⇒ `REMOTE_EXIT=0`.
  Test GPU `offscreen_*` bị bỏ qua theo lệnh cổng; không có mã sản phẩm mới.
- 2026-12-21: fix7 theo review Codex r7 (0 chặn, 3 nên sửa, 1 nhỏ); giữ Q-F1..Q-F10, phạm vi hẹp. Kiểm cả 4 phát hiện
  bằng mã (Strix) và mô hình: đều đúng. (1) Giới hạn buffer của lớp (`LayerRoom::exceeds_limits`, 8.4 hàng 25–26): quy
  tắc theo byte thực của bố cục mới (3.1 mục 1, nguyên tắc Q-F10 = A), hệ quả I-F10 (e) với ngoại lệ cận `i32`, dòng
  `SDK.md:341`/`RELEASE_NOTES.md` (8.2), test `buffer_limits_follow_the_new_layout`, PF-29; A.7 có giới hạn buffer ở cả
  hai cây, ca biên cho từng bố cục và khi chuyển hai path, ví dụ r7 (`L` = 40 B), 6.000 lượt với `L` ngẫu nhiên; đột
  biến `no_buffer_limit`, `limit_skips_conversion` đỏ. Trích `gpu/draw.rs:243-255` lệch một dòng, sửa thành `:242-254`.
  (2) Ngoại lệ chính thức của phân loại cuối (3.1 mục 0, mục 3, kết cục (iii) của mục 2, I-F12 (a)): lịch sử và phép nâng
  lên dùng phân loại tạm lúc nhận chỗ; chuyển không xoá khoá khỏi `cur`, không thả mục; A.6 ca chuyển ở khung 1, 2, cả
  hai; đột biến `convert_forgets`; test `a_converted_lone_path_keeps_its_history_and_entry`. (3) I-F10 (c) mở rộng cho
  offscreen sau `render` trả `Err` (submit, không `read_back`; 3.1 mục 2 "Sổ và ngân sách", 8.4 hàng 27); A.6 thêm hai
  ca list không path offscreen sau `Err` (6 MiB nhận, 6 MiB − 1 B bỏ); test `a_failed_render_keeps_store_bytes_in_flight`.
  (4) Trần ứng viên tham số hoá trong lịch sử và oracle của A.6 (trần 2 trên ba khoá: ca nhỏ và phần ngẫu nhiên), đột
  biến `no_candidate_cap`; giới hạn phạm vi của (S)/(H) ghi ở 3.1 mục 2. Số cũ của A.6, A.7 không đổi (phần mới dùng hạt
  giống và ca riêng). Kit đột biến 29 PF (≥ 24/29).
  Kết quả chạy trên home1 (`remote-check.sh`, cây ở `ee57484`, một lượt nối bằng `&&` với `set -o pipefail`, đầu ra
  `cargo test` ghi vào tệp rồi mới lọc): `cargo fmt --check`; `cargo clippy --workspace --all-targets --locked -- -D
  warnings`; `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked`; `cargo test --workspace --locked --
  --skip offscreen_` (37 dòng `test result: ok`, 1.636 passed, 0 failed); `python3 tools/check_boundaries.py` (OK);
  `python3 -X utf8 changes/WP-PATH-PERF2/model.py --check` ⇒ `MODEL_CHECK=OK` (số ghim 162/162 bị bắt); `python3
  tools/generate_codemap.py --check` ⇒ khớp; `python3 -m unittest discover -s tools` ⇒ 307 test OK ⇒ `REMOTE_EXIT=0`.
  Test GPU `offscreen_*` bị bỏ qua theo lệnh cổng; không có mã sản phẩm mới.
- 2026-12-21: fix8 theo review Codex r8 (1 chặn, 4 nên sửa); giữ Q-F1..Q-F10, phạm vi hẹp. Kiểm cả 5 phát hiện bằng mã
  (Strix 0.2.8) và mô hình: đều đúng; lớp lỗi chung là các mục của kế hoạch mâu thuẫn nhau mà không gì kiểm chéo.
  (1) Chặn: luật fix7 (chuyển giữ khoá trong `cur` và giữ mục) làm H1 tĩnh nâng path đầu ở khung 2 và giữ một mục từ
  đó, trái D3 (H1 0 mục; mô hình: luật fix7 đổi 10 ô của bảng 7.4, ô đầu tiên là `H1.2`). Thay bằng luật fix8 (3.1 mục
  0, mục 2 kết cục (iii), mục 3, I-F12 (a)): khoá do lần nhận chỗ của path bị chuyển ghi vào `cur` rời `cur`; mục nó
  dùng hay vừa nâng bị thả (byte theo mốc GPU) khi không còn lần dùng khác trong lần thử. H1 nay như `main` ở mọi khung
  (154.400 B, 2 buffer, 0 mục); ca hiếm (khung trước chỉ có path đầu) tốn một lần tạo rồi thả mục (155.656 B, 4 buffer,
  khung sau 0 mục). Phương án ít hơn (chỉ xoá khoá, hay chỉ thả mục) đều bị một ô của bảng 7.4 bác (đột biến
  `convert_keeps_entry`, `convert_keeps_history`). Không đổi hành vi đã duyệt: ảnh (I-F1), số lời gọi (Q-F6), thứ tự
  nhận chỗ (Q-F10 = A) không đổi; H1 trở lại đúng "như `main`" của D1–D3. A.6 ca chuyển tính lại (khung 1: drawn →
  drawn → promoted, mục A sau khung 3; khung 2: drawn → promoted → drawn, 0 mục; cả hai: drawn × 3); oracle bỏ lần vẽ
  bị chuyển khỏi tập khung và kiểm "có mục ⇔ còn lần dùng"; test đổi thành
  `a_converted_lone_path_drops_its_history_and_entry` (thêm H1 năm khung). (2) A.2 đọc mọi số từ `simulate_scene`
  (cùng `StoreModel`, oracle và phép chuyển của A.6) nên A.2 và A.6 không thể khác định nghĩa; ca H1 nhiều khung kiểm
  cùng lúc byte tải lên, buffer tạo và mục kho (hàng `H1.*`, `H1t.*` của bảng 7.4). (3) I-F3 (a) giới hạn vào list
  không path, nêu phạm vi so sánh (ảnh, Δ`Diagnostics`, `FrameStats`, `gpu_bytes_held`; pipeline chỉ khi bộ vẽ chưa từng
  vẽ path); hàng `L0` của bảng 7.4. (4) Bộ đếm `BatchPlan` (8.4 hàng 28): tách bộ đếm vật lý (chỉ chỉ số trong buffer
  chung) khỏi lượt thường trú, chặn `u32` trước phép nhận chỗ như giới hạn buffer, `push` dùng `checked_add`; A.7 ca
  `r8`, `index_u32`, `index_u32_edge`, đột biến `resident_counts_indices`, `no_count_check`; test
  `path_counters_stay_within_u32`, PF-29 mở rộng. (5) Lớp chỉ có path thường trú (8.4 hàng 29–30): rà mọi điều kiện
  "buffer chỉ số path rỗng" (probe, `has_path` và số mẫu `Msaa::Auto`, pipeline, `path_buffers`, nhánh vẽ); "lớp có
  path" theo lượt `Path`; test `a_layer_of_only_resident_paths_draws_like_main`, `has_path_counts_resident_lone_paths`.
  Kiểm chéo tự động mới: bảng sinh A.8 chép ở 7.4 (17 hàng × 9 cột), `--check` so từng ô, ghim D1–D4, D8, D2', I-F3 (a)
  và cột `resident_len` của 6.2 vào ô của bảng, đột biến tự động đổi từng số của bảng 7.4 và từng số ghim.
  Kết quả chạy trên home1 (`remote-check.sh`, cây ở `911983f`, một lượt nối bằng `&&` với `set -o pipefail`, đầu ra
  `cargo test` ghi vào tệp rồi mới lọc): `cargo fmt --check`; `cargo clippy --workspace --all-targets --locked -- -D
  warnings`; `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked`; `cargo test --workspace --locked --
  --skip offscreen_` (37 dòng `test result: ok`, 1.636 passed, 0 failed); `python3 tools/check_boundaries.py` (OK);
  `python3 -X utf8 changes/WP-PATH-PERF2/model.py --check` ⇒ `MODEL_CHECK=OK` (số ghim 200/200, bảng 7.4 235/235 bị
  bắt); `python3 tools/generate_codemap.py --check` ⇒ khớp; `python3 -m unittest discover -s tools` ⇒ 307 test OK ⇒
  `REMOTE_EXIT=0`. Test GPU `offscreen_*` bị bỏ qua theo lệnh cổng; không có mã sản phẩm mới.
- 2026-12-21: fix9 theo review Codex r9 (1 chặn, 2 nên sửa, 1 nhỏ); giữ Q-F1..Q-F10, phạm vi hẹp, không mã engine.
  Kiểm cả 4 phát hiện bằng mô hình (và mã Rust đọc bằng Strix 0.2.12 cho mục 3): đều đúng. Lớp lỗi lặp (r8 mục 4 →
  r9 chặn): giới hạn số học chỉ được kiểm ở những đường mô hình đã nghĩ tới. (1) Chặn: quy tắc fix8 `idx/4 + I ≤
  u32::MAX` bỏ sót chỉ số của path thường trú khi nó bị chuyển (hai path cùng clip, mỗi path 2^31 chỉ số ⇒ buffer chung
  4.294.967.296 chỉ số, không path nào bị loại). Thay bằng phép kiểm trên trạng thái sau thao tác ở mọi đường (3.1 mục
  1, "Bộ đếm"): phép chuyển kiểm `C − r'/4 + I' + I ≤ u32::MAX`; vượt ⇒ path mới bị loại như mọi giới hạn (kết cục đã
  duyệt; chỉ khi `L` ≥ 16 GiB, nơi `main` vốn tràn), nên không có câu hỏi mới cho chủ dự án. Thiết kế lại phép kiểm
  giới hạn của mô hình: mọi giới hạn là tham số (`Limits`), oracle độc lập `LimitOracle` từ sự kiện thô sau mỗi
  primitive, vét cạn với cận nhỏ (list ≤ 4 primitive × 5 bộ cận) để mọi đường chạm biên, đột biến theo từng đường; ca
  `convert_u32`, `convert_u32_lone`, `convert_u32_edge` (giới hạn thật) và ca r9 thu nhỏ. (2) Bộ đếm `BatchPlan` là
  trạng thái của chính `Fix3Layer` (bỏ `batch_counters`). (3) Handle của `PathDraw`: quy định nơi handle sống ngoài
  bảng tra (`place_path` tới hết `encode_pass`, `gpu/draw.rs:598-599`, `:649`, `:1262-1282`) và thứ tự "drop handle
  trước khi trả byte" (3.1 mục 2), test f4 `path_draw_handles_drop_before_store_bytes`; mô hình A.6 kiểm sau mọi thao
  tác, bảng vét cạn (C) có phép chuyển và trần ứng viên 2. (4) Nhỏ: `simulate_scene` dùng một hàm khoá cho lần vẽ và
  phép chuyển; ca hồi quy H1 cuộn (A.8).
  Kết quả chạy trên home1 (`remote-check.sh`, cây ở `331aa9f`, một lượt nối bằng `&&` với `set -o pipefail`; gate nhẹ
  vì diff chỉ chạm `changes/**`): `cargo fmt --check`; `python3 -X utf8 changes/WP-PATH-PERF2/model.py --check` ⇒
  `MODEL_CHECK=OK` (số ghim 200/200, bảng 7.4 235/235 bị bắt); `python3 -m unittest discover -s tools -p "test_*.py"` ⇒
  307 test OK; `python3 tools/generate_codemap.py --check` ⇒ khớp; `python3 tools/check_user_docs.py` ⇒ OK; `python3
  tools/check_boundaries.py` ⇒ OK ⇒ `REMOTE_EXIT=0`. Không chạy clippy, `cargo doc`, `cargo test` (không có mã sản phẩm).
- 2026-12-22: fix10 theo review Codex r10 (2 chặn, 2 nên sửa); vòng cuối, phạm vi hẹp, giữ Q-F1..Q-F10, không mã engine.
  Kiểm cả 4 phát hiện bằng mã Rust đọc bằng Strix 0.2.12 ở `c1f5059` (`body`, `refs`): đều đúng. Lớp lỗi lặp r6–r10:
  mô hình chép sai trình tự hay điều kiện của mã thật. (1) Chặn: lần dùng mục có sẵn từ chối ngay khi 36 B chưa vừa,
  trái I-F4 (b); nay ghim mục, chạy thang (ô rảnh, mục kho rảnh khác, `R`), chỉ bỏ path khi thang không đủ, bỏ ghim vừa
  thêm (3.1 mục 2 "Ghim và chỗ trong trần", I-F4 (b); test f4 `a_resident_use_runs_the_ladder_before_dropping`; ca
  Codex: A, B 100 B, ngân sách 200 B ⇒ thu hồi B, dùng A). (2) Chặn: phép nâng lên chỉ kiểm GPU; `Accounting::fits`
  (`resource/mod.rs:386-391`) kiểm `cpu_ok && gpu ≤ max_gpu_bytes`: thêm phía CPU (36 B instance; lưới không tốn CPU)
  vào 3.1 mục 2 (2), I-F4 (b2) và mô hình (cả kiểm cấp phát); thang chỉ thả khi phía GPU thiếu (`gpu_short`); test f4
  `promotion_checks_cpu_and_gpu_budgets`. (3) Lần chờ GPU của mô hình xoá cả khoản chờ của `submitted + 1`: nay chỉ bỏ
  khoản có mốc ≤ mốc GPU xong; bất biến mới của A.6 "byte wgpu còn giữ theo mốc = đợt chờ trả ở mốc đó"; đột biến
  `wait_clears_deferred` đỏ ở ca Codex (mục vừa nâng rồi chuyển, rồi `reclaim_textures`). (4) `Room.fits` (A.7) thả ô
  rảnh theo vòng lặp như `Gpu::instance_fits` (`gpu/draw.rs:1740-1753`) và `Admit` (`gpu/admit.rs:137-152`, `:223-241`),
  kể cả khi cuối cùng từ chối; chỉ thiếu CPU thì không thả; mọi quyết định của A.7 giữ nguyên, chỉ số list "thả theo thang
  khác nhau" đổi 129 → 76. Hệ quả quan sát được của tác dụng phụ đó ở khác biệt I-F10 (a), (d) chưa nêu trong Q-F10:
  câu hỏi Q-F11 (8.2), không tự quyết. Thiết kế lại cách mô hình bám mã: bảng trình tự bước 4.1 (8 thao tác, 26 bước,
  sinh từ `STEPS`, `--check` so từng ô và tự kiểm 51/51 đột biến bỏ hay đổi chỗ hàng), mô hình chạy theo bảng
  (`run_steps`, phương thức `thao tác__bước`, tên khớp bảng), bất biến kiểm sau mỗi bước; A.9: 36 ca, 44/44 đột biến
  bước (bỏ một bước, đổi chỗ hai bước kề nhau) đỏ, 4/4 đột biến có tên (`no_cpu_limit`, `no_gpu_limit`,
  `wait_clears_deferred`, `release_only_if_enough`) đỏ. Số A.6 đổi vì (1) (lần dùng mục nay có thể thu hồi mục khác):
  ngẫu nhiên lịch sử trừu tượng nâng lên 5.617 → 5.611, bị bỏ vì ngân sách 3.577 → 3.569; vét cạn (S) 77.606 → 77.307
  trạng thái, (H) 83.672 → 83.668, (C) 28.173 → 28.170 (số chuỗi không đổi); phần lịch sử `prev`/`cur` ngẫu nhiên
  không đổi. Việc không đổi hành vi chuyển sang WP triển khai: 8.5.
  Kết quả chạy trên home1 (`remote-check.sh`, cây ở `c7f0419`, một lượt nối bằng `&&` với `set -o pipefail`; gate nhẹ
  vì diff chỉ chạm `changes/**`): `cargo fmt --check`; `python3 -X utf8 changes/WP-PATH-PERF2/model.py --check` ⇒
  `MODEL_CHECK=OK` (số ghim 200/200, bảng 7.4 235/235, bảng 4.1 51/51 bị bắt; A.9 44/44); `python3 -m unittest discover
  -s tools -p "test_*.py"` ⇒ 307 test OK; `python3 tools/generate_codemap.py --check` ⇒ khớp; `python3
  tools/check_user_docs.py` ⇒ OK; `python3 tools/check_boundaries.py` ⇒ OK ⇒ `REMOTE_EXIT=0`. Không chạy clippy,
  `cargo doc`, `cargo test` (không có mã sản phẩm).
- 2026-12-22: fix11 theo review Codex r11 (1 chặn, 1 nên sửa, 1 nhỏ); phạm vi hẹp, chỉ `changes/WP-PATH-PERF2.md` và
  `model.py`, không mã engine. Kiểm cả 3 phát hiện bằng mã Rust đọc bằng Strix 0.2.12 ở `origin/main` `c1f5059`: đều
  đúng. (1) Chặn: `a9_store` gọi `begin` rồi mới gán ngân sách, bỏ qua thu hồi đầu khung của I-F4 (c). Nay mọi ca A.9
  mở lần thử qua một hàm chung `a9_begin_frame` (ngân sách đặt trước `begin`); kiểm tự động: phép kiểm tĩnh AST (không
  ca nào gọi `begin`/`act_begin` hay gán `budget`/`cpu_budget` ngoài hàm chung; 4/4 đoạn mã đột biến bị bắt), cờ
  `begun_with` (ngân sách đổi sau `begin` là vi phạm), đột biến `budget_after_begin` đỏ cả khi tắt cờ (ca Codex r11).
  Kỳ vọng đã đăng ký đổi, đăng ký lại kèm lý do: ca fix10 "thu hồi B vẫn thiếu 1 B" (A, B 100 B đã xong, 135 B) không
  xảy ra được khi ngân sách đặt đúng chỗ (đầu khung đưa byte giữ ≤ ngân sách, nên thu hồi một mục ≥ 36 B luôn đủ cho 36
  B), nên thành ca Codex r11 (đầu khung thu hồi A, A vẽ không thường trú, thang thu hồi B vẫn thiếu 1 B: bỏ, kho rỗng,
  sổ 0) và thêm ca "B còn bay" (235 B: thang không thu hồi được, bỏ, A và B còn, A không ghim); test f4
  `a_resident_use_runs_the_ladder_before_dropping` đồng bộ theo hai ca đó (mục 5, hàng f4); "thả hết vẫn thiếu" của
  `admit` đổi ngân sách 150 → 170 B (cùng kết cục, nay qua bậc kho). (2) Nên sửa: `cpu_other` luôn 0 nên bỏ nó không đổi
  đầu ra nào; mô hình tách `reserved_cpu`, `pending_instance` (vào cả hai phía như `live` của `Accounting::totals`), sáu
  ca `admit` mới (`reserved_cpu`, `pending_instance`, `used_here` 20 B; biên đủ / thiếu 1 B), đột biến
  `cpu_no_reserved`, `cpu_no_pending`, `cpu_no_used_here`, `cpu_no_demand` đều đỏ. A.9: 36 → 43 ca (`use` 7 → 8, `admit`
  9 → 15), 44/44 đột biến bước, 9/9 đột biến có tên đỏ; A.1–A.8 không đổi. (3) Nhỏ: số dòng của bảng 4.1 (sinh từ
  `STEPS`), 8.5, docstring mô hình và các chỗ dẫn cùng hàm trong thân bài (3.1 mục 2, I-F4 (b), Q-F11) đọc lại một lượt
  bằng Strix (`body`, `refs`, `outline`); ghi chú fix10 ở 8.5 sai (số cũ của `TextureStore::reclaim` vốn đúng), đã thay.
  Ghi vào 8.2 quyết định chủ dự án 2026-12-21 (PR #193, bình luận 7916548559): ngưỡng mở WP ưu tiên primitive, duyệt hướng
  fix8 và điều kiện chặn f4, ADR 0015 (cần PR ADR riêng sửa QĐ-3 trước f4); chỉ sao chép, không thêm phạm vi.
  Kết quả chạy trên home1 (`remote-check.sh`, cây ở `68b9f82`, một lượt nối bằng `&&`; gate nhẹ vì diff chỉ chạm
  `changes/**`): `cargo fmt --check`; `python3 -X utf8 changes/WP-PATH-PERF2/model.py --check` ⇒ `MODEL_CHECK=OK` (số
  ghim 200/200, bảng 7.4 235/235, bảng 4.1 51/51 bị bắt; A.9 43/43 ca, 44/44, vòng đời 4/4); `python3 -m unittest
  discover -s tools -p "test_*.py"` ⇒ 307 test OK; `python3 tools/generate_codemap.py --check` ⇒ khớp; `python3
  tools/check_user_docs.py` ⇒ OK; `python3 tools/check_boundaries.py` ⇒ OK ⇒ `REMOTE_EXIT=0`. Không chạy clippy,
  `cargo doc`, `cargo test` (không có mã sản phẩm).

- 2026-12-22: issue #205 (năm mục còn lại của review Codex r12), chỉ `changes/WP-PATH-PERF2.md` và `model.py`. Kiểm từng
  mục bằng mã ở `61bbb0e` (Strix 0.4.0): cả năm đúng. (1) `reserve()` thiếu `pending_instance` ở phía GPU của phép đối chiếu;
  phép kiểm phạm vi (b-i) cùng hàm cũng thiếu (review chưa nêu). Sửa bằng một `totals()` duy nhất, ca biên và phép kiểm
  AST (phụ lục A, A.9). Số cũ của A.1–A.8 không đổi; A.9: 43 → 45 ca, thêm sáu ca đối chiếu và ba đột biến. (2) Lịch ghim
  cây B: B1 sau WP-LAYER b4, trước mã PERF2 (6.2, mục 5). (3) Một đặc tả S-Q10 (8.2), cảnh và mức ngân sách ghim ở đây;
  A.7 thêm dự báo của hai ca "sát ngân sách", dẫn tới câu hỏi Q-F12. (4) ADR 0015: đã quyết cần ADR, và ADR đã merge
  (PR #206) sau khi issue được viết, nên ghi trạng thái mới. (5) `attach_memory`, `fit_memory` là `pub(crate)`.
- 2026-12-24: issue #205, gộp `main` và đối chiếu lại năm mục: `Accounting::totals` không đổi công thức,
  `attach_memory`/`fit_memory` vẫn `pub(crate)`, ADR 0015 vẫn có hàng kho; `model.py --check` qua. Sửa chỗ lỗi thời:
  #171 đã merge; b4 (PR #199) đóng chưa merge (#241); số dòng nêu ở bảng "chưa kiểm chứng". f2..f5 không làm.
- 2026-12-24: **f1 xong** (issue #175). Test `headless_stops_at_a_path_over_the_work_cap` khẳng định hành vi có sẵn;
  `docs/SDK.md` mục 5, rustdoc `headless::run` và `HeadlessRunner::run` ghi rõ; chú thích mà mục 5 trích ở
  `headless.rs:1317` nay nằm ở `headless/resources.rs`.
- 2026-12-24: **f0, phần đăng ký** (issue #175). Hai kit mới, không sửa kit b9 (parser b9 đòi đúng tập ca của nó, và băm
  kit gắn với log đã đo): `changes/WP-PATH-PERF2-perf` (T1..T6, bộ đếm D1..D5, D9) và `changes/WP-PATH-PERF2-ab` (6.2, S-Q10).
  Ngưỡng ở `rules.py`, test so với bảng 7.1..7.4. B0 = `4622479`; B1 chưa ghim nên `prepare.sh abba` và `prepare_ab.sh check`
  từ chối chạy. **Không lượt đo hay lượt A/B nào đã chạy**: home1 bận một phép đo độc quyền. Đã làm trên home1: biên dịch
  và in 50 ca gradient (`sq10_cases.txt`, thuần CPU).
  - **PM chạy để đóng f0** (home1 một mình; cây dựng trên máy dev, từ gốc repo; `H` = HEAD có kit, `B0` như trên; số thời
    gian của lượt thử không dùng):
    1. `bash changes/WP-PATH-PERF2-ab/prepare_ab.sh trial <ra1> $B0 $B0`, rồi `remote-check.sh <ra1> <tên>
       "bash changes/WP-PATH-PERF2-ab/run_ab.sh"`: phải 0 chỗ lệch ở hàng f0.
    2. Cùng cây: `"MODE=register bash changes/WP-PATH-PERF2-ab/run_ab.sh"`; commit dòng `SQ10_B`, các dòng `SQ10_LEVEL` và
       `SQ10_LEVELS done` thành `changes/WP-PATH-PERF2-ab/sq10_levels.txt` (SHA của B, `H`, `D`; ghim B1 thì in lại:
       `MODE=sweep` từ chối mức của cây B khác).
    3. `bash changes/WP-PATH-PERF2-perf/prepare.sh trial <ra2> $H $B0`, rồi `"ROUNDS=2 bash
       changes/WP-PATH-PERF2-perf/run.sh"`: bộ đếm phải đúng bảng 7.4.
    4. `bash changes/WP-PATH-PERF2-perf/prepare.sh probe <ra3> $H`, rồi `"MODE=probe ROUNDS=1 bash
       changes/WP-PATH-PERF2-perf/run.sh"`: `chart-fill-*` phải là `CHỜ f2`.
  - **Ở f7** (sau khi ghim B1, LAYER_B4 ở `pins.txt`; `A` = HEAD đo): cây `prepare.sh abba <ra> $A $B1` chạy hai lượt
    `run.sh` và hai lượt `MODE=abba bash changes/WP-PATH-perf/run.sh` (T6); cây `prepare.sh probe <ra> $A` một lượt
    `MODE=probe`; kết luận: `parse.py --verdict <lượt 1> <lượt 2> <probe> <b9 lượt 1> <b9 lượt 2>`. Ảnh:
    `prepare_ab.sh check <ra> $A $B1`, rồi `run_ab.sh` và `MODE=sweep`.
  - **Đã quyết (2026-12-24, review độc lập theo ủy quyền của chủ dự án)**: chỗ kế hoạch để ngỏ hay mâu thuẫn, chốt
    trong kit trước khi đo; không ngưỡng nào đổi.
    - (a) NHẬN: bộ sinh b7 cố ý sinh path sai nên `paths_dropped` khác 0 ngay ở `main`; số path sai phải đúng bằng số
      đăng ký, mọi trường khác 0. Ngoại lệ này đã ghi vào I-F1 và 6.2.
    - (b) GIỮ 53 cảnh. #9, #10, #11 là một cảnh khi vẽ `Off` ở 1x (chỉ khác số mẫu và scale), nên có ba cảnh trùng nhau
      và cảnh đó nặng gấp ba trong tổng `R`, `B`; khi báo thì kèm tổng `R`/`B` đã bỏ hai cảnh trùng. Muốn đổi tập cảnh
      hay cách tính ngưỡng thì **chủ dự án** quyết.
    - (c) NHẬN vòng sạch tối thiểu 8 mỗi lượt (WP-MSAA 7.3) và 3 cho probe (b9): thiếu vòng sạch chỉ ra CHƯA ĐỦ DỮ
      LIỆU, không thành ĐẠT.
    - (d) NHẬN: Δ của T3 trừ khung rỗng, của H4 trừ nền có cùng 99 hình xen; nền đó mới tách được phần path.
    - (e) NHẬN: ngân sách sát đặt ở `max_cpu_bytes`, phần giữ = byte ảnh trả về, như test
      `short_budget_drops_a_path_and_errs`; engine lấy phần nhỏ hơn của chỗ GPU và chỗ CPU. Phép kiểm
      `gpu_bytes_held ≤ max_gpu_bytes` vì vậy gần như luôn đúng, nên **f4 cần test trần GPU riêng**.
    - (f) NHẬN: `path_ab.rs` cần thêm `ab_scenes.rs` (bộ sinh b7 chỉ thấy được trong module của nó); tệp này chỉ vào
      cây đo.
    - (g) NHẬN: ca ngẫu nhiên b7 vẽ ở `Off` và `X4`; `Auto` đã có ở các cảnh khác của kit (trừ nhóm ngân sách).

## Phụ lục A. Mô hình Python (cục bộ, không cargo)

Lệnh (từ gốc repo): `python -X utf8 changes/WP-PATH-PERF2/model.py --check` (`-X utf8` cần trên Windows: bảng mã mặc
định làm `print` lỗi `UnicodeEncodeError`). Một nguồn số: mọi số mô hình sinh ra nằm trong một bảng (khoá → giá trị), và
`--check` (i) so bảng đó **đúng bằng** bảng `EXPECTED` (cùng tập khoá; gồm A.1 cả dòng ước lượng 15.000–25.000 đoạn, A.2 cả
tổng 600 khung, A.3 làm tròn 4 chữ số như in, A.4), không dung sai; (ii) kiểm các quan hệ (A dọc bản sao = bộ đếm probe b9,
A ngang < A dọc, lượt nhiều path giữ byte `main`, tổng 600 khung = khung 1 + khung 2 + 598 khung thường trú, ...); (iii) so
khối `text` dưới đây với từng dòng đầu ra của chính lần chạy; (iv) kiểm số ghim ở thân bài THEO HÀNG (`PINS`: mỗi hàng
bảng hay dòng văn có một neo duy nhất và một mẫu chứa số viết kiểu Việt, lấy từ `EXPECTED` qua mã chỉ tiêu) và số cũ đã sửa
(`STALE`) không còn; phép (iv) tự kiểm bằng đột biến (đổi chữ số cuối của từng số ghim trong đúng hàng của nó, và ví dụ
review r4 H2 của D2 thành 999.999), số đột biến bị bắt in ở dòng `số ghim theo hàng` ngay trước `MODEL_CHECK`; (v)
(fix8) so bảng 7.4 (giữa hai dấu `bảng sinh A.8`) với các dòng bảng của A.8 trong đầu ra, và tự kiểm bằng đột biến đổi
chữ số cuối của từng số trong bảng 7.4 (in cùng dòng `số ghim theo hàng`).
Dòng 15.000–25.000 đoạn là ước lượng về **nghĩa** (phần đếm cặp lấy tỉ lệ theo đoạn), còn phép tính tất định nên số được
kiểm đúng bằng. Đầu ra (2026-12-22, `--check`, issue #205):

```text
## A.1 Hoạt động quét A của vùng tô biểu đồ (dọc so ngang) và công u
- biểu đồ 1000 đoạn: A dọc (bản sao) = 121,454, A dọc (probe b9) = 121,454; A ngang = 999; phần đếm cặp suy ra = 6,009; u dọc = 1,405,957; u ngang (một lần đếm) = 562,772; u ngang gồm lần đếm A thứ hai = 733,282; ≤ U_PATH: True
- biểu đồ 10000 đoạn: A dọc (bản sao) = 12,458,507, A dọc (probe b9) = 12,458,507; A ngang = 9,999; phần đếm cặp suy ra = 60,009; u dọc = 92,679,328; u ngang (một lần đếm) = 5,539,772; u ngang gồm lần đếm A thứ hai = 7,240,282; ≤ U_PATH: True
- biểu đồ 15000 đoạn, quét ngang (gồm đếm hai lần): A = 14,999, u ước = 10,855,274 (≤ U_PATH: True)
- biểu đồ 20000 đoạn, quét ngang (gồm đếm hai lần): A = 19,999, u ước = 14,470,267 (≤ U_PATH: True)
- biểu đồ 21000 đoạn, quét ngang (gồm đếm hai lần): A = 20,999, u ước = 15,193,265 (≤ U_PATH: True)
- biểu đồ 22000 đoạn, quét ngang (gồm đếm hai lần): A = 21,999, u ước = 15,916,264 (≤ U_PATH: True)
- biểu đồ 23000 đoạn, quét ngang (gồm đếm hai lần): A = 22,999, u ước = 16,639,262 (≤ U_PATH: False)
- biểu đồ 25000 đoạn, quét ngang (gồm đếm hai lần): A = 24,999, u ước = 18,085,259 (≤ U_PATH: False)
- cỡ biểu đồ lớn nhất trong lưới thử còn ≤ U_PATH khi quét ngang: 22000 đoạn
- tô Bézier 1.000 cubic s1: công khi A = 0 (BASE + 150·segments + 390·steps, segments = 1,004, steps = 51,053; riêng 390·steps = 19,910,670) là 20,069,270 > U_PATH = 16,000,000: True (hướng quét không cứu được ca này)
## A.2 Byte tải lên và buffer tạo mỗi khung trúng cache (P path, V đỉnh, I chỉ số)
- mọi số dưới đây đọc từ simulate_scene (mô hình kho A.6 + phép chuyển lượt), cùng hàm với A.8
- H1: hôm nay 154,400 B/khung (+2 buffer path mỗi lớp); lượt nhiều path: như main, 154,400 B/khung (1.000×, +2 buffer path mỗi lớp), kho 0 mục ở khung 1..3
- H2: hôm nay 206,072 B/khung (+2 buffer path mỗi lớp); đứng riêng, không thường trú 166,076 B/khung (0.806×, +3 buffer path mỗi lớp); thường trú: 166,040 B một lần, rồi 36 B/khung (0.00017×, +1 buffer path mỗi lớp)
- H3: hôm nay 517,904 B/khung (+2 buffer path mỗi lớp); đứng riêng, không thường trú 426,892 B/khung (0.824×, +3 buffer path mỗi lớp); thường trú: 426,856 B một lần, rồi 36 B/khung (0.00007×, +1 buffer path mỗi lớp)
- H4: hôm nay 154,400 B/khung (+2 buffer path mỗi lớp); đứng riêng, không thường trú 129,200 B/khung (0.837×, +3 buffer path mỗi lớp); thường trú: 125,600 B một lần, rồi 3,600 B/khung (0.02332×, +1 buffer path mỗi lớp)
- H2, 600 khung tĩnh: hôm nay 123,643,200 B; thường trú từ kho rỗng (khung 1 không thường trú, khung 2 nâng lên, từ khung 3 thường trú) 353,680 B; từ kho đã thường trú 21,600 B; cuộn (offset đổi mỗi khung, không nâng lên): 99,645,600 B
- H3, 600 khung tĩnh: hôm nay 310,742,400 B; thường trú từ kho rỗng (khung 1 không thường trú, khung 2 nâng lên, từ khung 3 thường trú) 875,312 B; từ kho đã thường trú 21,600 B; cuộn (offset đổi mỗi khung, không nâng lên): 256,135,200 B
- H4, 600 khung tĩnh: hôm nay 92,640,000 B; thường trú từ kho rỗng (khung 1 không thường trú, khung 2 nâng lên, từ khung 3 thường trú) 2,411,200 B; từ kho đã thường trú 2,160,000 B; cuộn (offset đổi mỗi khung, không nâng lên): 77,520,000 B
- byte GPU thường trú, H2 và H3 cùng lúc: 592,896 B (0.57 MiB); thêm H4: 718,496 B (0.69 MiB)
- số học trên V, I, P; không phải benchmark GPU hay CPU (thời gian đo ở f7, mục 7.2)
## A.3 Phủ thừa M1 của nét Round/Round: h·τ/(R − τ) (h = nửa bề rộng px, τ = 0,05 px, R = bán kính cong px)
- R = 0.5 px: phủ thừa lớn nhất (w ≤ 4 dp, scale ≤ 2) = 0.4444 px
- R = 1.0 px: phủ thừa lớn nhất (w ≤ 4 dp, scale ≤ 2) = 0.2105 px
- R = 2.0 px: phủ thừa lớn nhất (w ≤ 4 dp, scale ≤ 2) = 0.1026 px
- R = 4.0 px: phủ thừa lớn nhất (w ≤ 4 dp, scale ≤ 2) = 0.0506 px
- cận không phụ thuộc R (θ → 90°): 0,414·h, ở w = 4 dp, scale 2: 1.657 px
## A.4 Tập nét UI của H-4 (3.4, D7)
- 11 cấu hình × 5 bề rộng × 4 scale = 220 lưới Round/Round; cộng 220 lưới Miter/Butt đối chứng: 440
- UI-S: bán kính cong nhỏ nhất (quét) = 0.500000 dp; tại t = 0,5: [0.5, 0.5] dp
- khe lớn nhất giữa hình chiếu mẫu X4 lên pháp tuyến cạnh thẳng: cạnh dọc/ngang 0.2500 / 0.2500 px; lớn nhất ở pháp tuyến (1, 1): 0.3536 px
## A.5 Số của thiết kế kho (3.1 mục 2)
- ResidentKey: 40 + 16 + 16 = 72 B; lịch sử hai thế hệ ≤ 2 × 4,096 × 72 = 589,824 B (0.56 MiB), chưa gồm bảng băm
- trần ứng viên: 5,000 tam giác, lưới 36 B mỗi tam giác, tổng 180,000 B < trần 8,388,608 B: True; khung 2 nâng 4,096, khung 3 nâng 904
## A.6 Mô hình tham chiếu ngẫu nhiên của kho và sổ (3.1 mục 2; bất biến kiểm sau MỖI thao tác)
- ngẫu nhiên (lịch sử trừu tượng hoá: vẽ = thử nâng lên, 8 khoá mỗi thế hệ): hạt giống SplitMix64 1..32 (32 chuỗi × 2,000 thao tác = 64,000); trần kho 8 MiB; vi phạm: 0
  đã chạy: nâng lên 5,611 (có thu hồi để lấy chỗ: 605), thu hồi tự nguyện 1,791, thả bắt buộc 1,968 (vào chờ trả: 1,114), đợt chờ trả đã trả 598, submit 11,554, lần thử bị bỏ 2,504 (mục mất vì thu hồi trong lần thử bị bỏ: 263), không nâng được 4,387 (sau khi đã thu hồi theo trần kho: 87), vẽ không thường trú 852, bị bỏ vì ngân sách 3,569, mất device 1,689 (giữa lần thử: 1,154; mục chưa submit bị thả: 525), reclaim_textures Ok(false) không chờ 698 / có chờ 82, attach_memory 763 (lỗi: 397; còn byte chờ trả lúc đổi sổ: 292), list không path: nhận chỗ trong phạm vi I-F3 (b) 2,415, khác chuỗi kho tắt ngoài phạm vi (I-F10 (c)) 144
- ngẫu nhiên (lịch sử prev/cur, 3 khoá mỗi thế hệ): hạt giống SplitMix64 1..32 (32 chuỗi × 2,000 thao tác = 64,000); trần kho 8 MiB; vi phạm: 0
  đã chạy: nâng lên 744 (có thu hồi để lấy chỗ: 1), thu hồi tự nguyện 148, thả bắt buộc 316 (vào chờ trả: 169), đợt chờ trả đã trả 117, submit 11,554, lần thử bị bỏ 2,504 (mục mất vì thu hồi trong lần thử bị bỏ: 20), không nâng được 93 (sau khi đã thu hồi theo trần kho: 0), vẽ không thường trú 7,063, bị bỏ vì ngân sách 3,136, mất device 1,689 (giữa lần thử: 1,154; mục chưa submit bị thả: 58), reclaim_textures Ok(false) không chờ 698 / có chờ 82, attach_memory 763 (lỗi: 397; còn byte chờ trả lúc đổi sổ: 63), list không path: nhận chỗ trong phạm vi I-F3 (b) 2,610, khác chuỗi kho tắt ngoài phạm vi (I-F10 (c)) 14
- đột biến 'thu hồi trả byte mà không drop buffer (cơ chế evicted_in_attempt của r3)': bắt ở 32/32 hạt giống; đầu tiên: hạt giống 1, thao tác 41 (vẽ path đứng riêng (dùng, nâng lên, không thường trú hay bị bỏ)): sổ 2,097,152 ≠ byte buffer sống 6,291,456 + chờ trả 0
- đột biến 'mất device bỏ sót mục chưa submit (bản fix3, review r4)': bắt ở 32/32 hạt giống; đầu tiên: hạt giống 1, thao tác 11 (mất device giữa lần thử): sổ còn 2,097,152 B của device đã mất
- đột biến 'đặt mốc completed khi reclaim_textures trả Ok(false) không chờ GPU (review r5)': bắt ở 32/32 hạt giống; đầu tiên: hạt giống 1, thao tác 143 (reclaim_textures (thang ngân sách của đích)): mốc sai thứ tự
- đột biến 'thang ngân sách không thả mục kho (I-F3 (b), review r5)': bắt ở 32/32 hạt giống; đầu tiên: hạt giống 1, thao tác 498 (nhận chỗ): I-F3 (b): list không path, ngân sách trong phạm vi mà kho bỏ còn chuỗi kho tắt nhận
- đột biến 'attach_memory lỗi xoá byte chờ trả khỏi kho (review r6, PF-28)': bắt ở 32/32 hạt giống; đầu tiên: hạt giống 1, thao tác 232 (attach_memory lỗi): GPU giữ thật 1,048,576 > sổ 0
- đột biến 'kho chỉ đăng ký sổ mới khi có mục (review r6, PF-28)': bắt ở 32/32 hạt giống; đầu tiên: hạt giống 1, thao tác 256 (attach_memory gắn được): sổ đang gắn báo 0 B ≠ byte kho 3,145,728
- đột biến 'nâng lên ngay khung đầu (review r5)': bắt ở 32/32 hạt giống; đầu tiên: hạt giống 1, thao tác 10 (vẽ path đứng riêng (dùng, nâng lên, không thường trú hay bị bỏ)): I-F12 (a): nâng (0, 2) mà khung đã submit ngay trước không vẽ nó (không thường trú)
- đột biến 'submit không xoá cur: bỏ qua một khung vẫn nâng (PF-18)': bắt ở 32/32 hạt giống; đầu tiên: hạt giống 1, thao tác 26 (submit): lịch sử của kho (prev [(0, 0), (0, 1), (0, 2)], cur [(0, 0), (0, 1), (0, 2)]) khác oracle (khung đã submit [(0, 0), (0, 1), (0, 2)], lần thử [])
- đột biến 'lần thử bị bỏ vẫn đổi thế hệ lịch sử (PF-20)': bắt ở 32/32 hạt giống; đầu tiên: hạt giống 1, thao tác 109 (lần thử bị bỏ (offscreen)): lịch sử của kho (prev [(0, 0), (0, 1), (0, 2)], cur []) khác oracle (khung đã submit [], lần thử [])
- đột biến 'path bị bỏ vì ngân sách vẫn ghi vào lịch sử (review r6, PF-27)': bắt ở 32/32 hạt giống; đầu tiên: hạt giống 1, thao tác 42 (vẽ path đứng riêng (dùng, nâng lên, không thường trú hay bị bỏ)): lịch sử của kho (prev [], cur [(0, 0), (0, 2)]) khác oracle (khung đã submit [], lần thử [(0, 2)])
- duyệt vét cạn (lịch sử trừu tượng hoá) mọi chuỗi ≤ 10 thao tác từ kho rỗng (bảng chữ: vẽ A/B/C 4/4/2 MiB (dùng, nâng lên, không thường trú hay bị bỏ), nhận chỗ, submit, submit + lỗi scope, lần thử bị bỏ, submit + đọc ngược và reclaim_textures (ba thao tác chỉ ở lần thử offscreen), mất device trong và ngoài lần thử, bắt đầu cửa sổ/offscreen, áp lực, gắn sổ mới, gắn sổ lỗi, huỷ texture, giảm ngân sách, GPU tiến): 4,820,529,669 chuỗi, 77,307 trạng thái khác nhau, 1,227,080 bước chuyển kiểm; vi phạm: None
  đột biến 'refund_without_drop': phản ví dụ ngắn nhất bắt đầu (offscreen) → vẽ A → vẽ B → submit + đọc ngược → bắt đầu (cửa sổ) → vẽ C
  đột biến 'device_loss_keeps_unsubmitted': phản ví dụ ngắn nhất bắt đầu (cửa sổ) → vẽ A → mất device
  đột biến 'mark_on_ok_false': phản ví dụ ngắn nhất bắt đầu (cửa sổ) → submit → bắt đầu (offscreen) → reclaim_textures
  đột biến 'ladder_skips_store': phản ví dụ ngắn nhất bắt đầu (offscreen) → vẽ A → vẽ C → submit + đọc ngược → ngân sách 6 MiB → bắt đầu (cửa sổ) → nhận chỗ 2 MiB
  đột biến 'attach_fail_forgets_pending': phản ví dụ ngắn nhất bắt đầu (cửa sổ) → vẽ A → submit → gắn sổ lỗi
  đột biến 'register_on_entries_only': phản ví dụ ngắn nhất bắt đầu (cửa sổ) → vẽ A → submit → gắn sổ mới
- duyệt vét cạn (lịch sử prev/cur) mọi chuỗi ≤ 11 thao tác từ kho rỗng (bảng chữ: vẽ A/B/C 4/4/2 MiB (dùng, nâng lên, không thường trú hay bị bỏ), nhận chỗ, submit, submit + lỗi scope, lần thử bị bỏ, submit + đọc ngược và reclaim_textures (ba thao tác chỉ ở lần thử offscreen), mất device trong và ngoài lần thử, bắt đầu cửa sổ/offscreen, áp lực, gắn sổ mới, gắn sổ lỗi, huỷ texture, giảm ngân sách, GPU tiến): 44,568,132,836 chuỗi, 83,668 trạng thái khác nhau, 1,472,500 bước chuyển kiểm; vi phạm: None
  đột biến 'promote_first_frame': phản ví dụ ngắn nhất bắt đầu (cửa sổ) → vẽ A
  đột biến 'cur_not_cleared': phản ví dụ ngắn nhất bắt đầu (cửa sổ) → vẽ A → submit
  đột biến 'discard_swaps_history': phản ví dụ ngắn nhất bắt đầu (offscreen) → vẽ A → lần thử bị bỏ
  đột biến 'record_rejected': phản ví dụ ngắn nhất ngân sách 6 MiB → bắt đầu (cửa sổ) → vẽ A → vẽ B
- mọi thứ tự của nâng lên, lần thử bị bỏ, mất device (mất device trong hay ngoài lần thử; mở đầu bắt đầu → vẽ A không thường trú → submit để A có trong prev): 12 chuỗi, thiết kế: 0 vi phạm; đột biến 'mất device bỏ sót mục chưa submit' bị bắt ở 4/12 (các chuỗi còn mục chưa submit lúc mất device); ví dụ review r4 (bắt đầu → nâng lên 4 MiB → bỏ → mất device): thiết kế sổ 0 B, đột biến sổ 4,194,304 B, bắt: True
- path A (lưới 4 MiB) bị bỏ vì ngân sách ở khung 1 (offscreen; khung 2, 3 đủ ngân sách; review r6): ngân sách khung 1 0 B: kết cục ba khung rejected → drawn → promoted, prev sau khung 1 []; đột biến record_rejected bắt ở thao tác 1 (khung 1, vẽ A), khi tắt phép so lịch sử với oracle bắt ở thao tác 4 (khung 2, vẽ A); ngân sách khung 1 thiếu 1 B: kết cục ba khung rejected → drawn → promoted, prev sau khung 1 []; đột biến record_rejected bắt ở thao tác 1 (khung 1, vẽ A), khi tắt phép so lịch sử với oracle bắt ở thao tác 4 (khung 2, vẽ A); ngân sách khung 1 đủ: kết cục ba khung drawn → promoted → resident, prev sau khung 1 ['A']; đột biến record_rejected bắt ở None, khi tắt phép so lịch sử với oracle bắt ở None
- ví dụ review r3 (kho 8 MiB, thu hồi một mục 4 MiB rồi nâng một mục 4 MiB trong cùng lần thử): đột biến giữ 12,582,912 B buffer, sổ 8,388,608 B; thiết kế fix3 giữ 8,388,608 B, sổ 8,388,608 B
- list không path xin 2 MiB sau khi kho có một mục 4 MiB (I-F3 (b) giao I-F10 (c)): cửa sổ, mục còn bay, ngân sách 6 MiB (đủ chứa kho, b-i): kho nhận, chuỗi kho tắt nhận, sổ kho 4,194,304 B; cửa sổ, mục còn bay, ngân sách 6 MiB − 1 B (ngoài phạm vi, I-F10 (c)): kho bỏ, chuỗi kho tắt nhận, sổ kho 4,194,304 B; offscreen sau read_back, ngân sách 6 MiB − 1 B (mục trả ngay được, b-ii): kho nhận, chuỗi kho tắt nhận, sổ kho 0 B; offscreen sau render Err (submit, không read_back), ngân sách 6 MiB (đủ chứa kho, b-i): kho nhận, chuỗi kho tắt nhận, sổ kho 4,194,304 B; offscreen sau render Err, ngân sách 6 MiB − 1 B (mục còn bay, ngoài phạm vi, I-F10 (c)): kho bỏ, chuỗi kho tắt nhận, sổ kho 4,194,304 B
- path A 4 MiB đứng riêng tạm bị chuyển sang lượt nhiều path (phần chuyển + path gộp 2 MiB), ba khung offscreen: chuyển ở khung 1: kết cục drawn → drawn → promoted, mục kho sau khung 1..3 [] / [] / ['A'] (sổ sau khung 3 4,194,304 B); đột biến convert_keeps_history bắt ở thao tác 1 (khung 1, chuyển A), convert_keeps_entry bắt ở None; chuyển ở khung 2: kết cục drawn → promoted → drawn, mục kho sau khung 1..3 [] / [] / [] (sổ sau khung 3 0 B); đột biến convert_keeps_history bắt ở None, convert_keeps_entry bắt ở thao tác 3 (khung 2, chuyển A); chuyển ở khung 1 và 2: kết cục drawn → drawn → drawn, mục kho sau khung 1..3 [] / [] / [] (sổ sau khung 3 0 B); đột biến convert_keeps_history bắt ở thao tác 1 (khung 1, chuyển A), convert_keeps_entry bắt ở None
- handle của PathDraw (fix9, review r9 mục 3: mọi handle ngoài bảng tra drop TRƯỚC khi trả byte): đột biến release_before_cut ở ba ca chuyển: bắt ở None, thao tác 3 (khung 2, chuyển A), None; loss_releases_before_abandon bắt ở 32/32 hạt giống (lịch sử trừu tượng)
- bảng (C) (fix9): lịch sử prev/cur, phép chuyển sau mỗi lần vẽ đứng riêng tạm, trần ứng viên 2, vét cạn ≤ 9 thao tác: 576,273,081 chuỗi, 28,170 trạng thái, 470,180 bước, vi phạm None; đột biến (phản ví dụ ngắn nhất): release_before_cut: bắt đầu (cửa sổ) → vẽ A → submit → bắt đầu (cửa sổ) → vẽ A → chuyển; loss_releases_before_abandon: bắt đầu (cửa sổ) → vẽ A → submit → bắt đầu (cửa sổ) → vẽ A → mất device; convert_keeps_history: bắt đầu (cửa sổ) → vẽ A → chuyển; convert_keeps_entry: bắt đầu (cửa sổ) → vẽ A → submit → bắt đầu (cửa sổ) → vẽ A → chuyển; no_candidate_cap: bắt đầu (cửa sổ) → vẽ A → vẽ B → vẽ C
- trần ứng viên 2 (thay 4,096; lịch sử prev/cur và oracle cùng trần), ba khoá 1 MiB, hai khung offscreen: kết cục drawn/drawn/drawn → promoted/promoted/drawn; đột biến no_candidate_cap (bỏ trần) bắt ở thao tác 2 (khung 1, vẽ C). Ngẫu nhiên (lịch sử prev/cur, 3 khoá mỗi thế hệ, 32 × 2,000 thao tác): vi phạm 0; khoá không ghi vì trần 161, nâng lên 730; đột biến no_candidate_cap bắt ở 32/32 hạt giống (đầu tiên: hạt giống 1)
## A.7 Path đứng riêng theo lượt thực tế và phép nhận chỗ (3.1 mục 0, I-F10, I-F11): main, fix3, r3 (bị bác)
- cull: lượt main 1; fix3 (lượt, đứng riêng, lời gọi path) = (1, 0, 1); r3 = (1, 0, 1)
- cull_other_clip: lượt main 1; fix3 (lượt, đứng riêng, lời gọi path) = (1, 0, 1); r3 = (2, 2, 2)
- empty_text: lượt main 1; fix3 (lượt, đứng riêng, lời gọi path) = (1, 0, 1); r3 = (2, 2, 2)
- empty_mesh: lượt main 1; fix3 (lượt, đứng riêng, lời gọi path) = (1, 0, 1); r3 = (1, 0, 1)
- empty_group: lượt main 1; fix3 (lượt, đứng riêng, lời gọi path) = (1, 0, 1); r3 = (2, 2, 2)
- invalid: lượt main 1; fix3 (lượt, đứng riêng, lời gọi path) = (1, 0, 1); r3 = (1, 0, 1)
- rect_between: lượt main 3; fix3 (lượt, đứng riêng, lời gọi path) = (3, 2, 2); r3 = (3, 2, 2)
- two_paths: lượt main 1; fix3 (lượt, đứng riêng, lời gọi path) = (1, 0, 1); r3 = (1, 0, 1)
- ngân sách gradient_then_rect (190 B): hạng main (1, 2), over_budget 0; hạng fix3 (2, 0), over_budget 1, lượt fix3 1
- ngân sách empty_mesh_at_32 (32 B): hạng main (2,), over_budget 0; hạng fix3 (2,), over_budget 0, lượt fix3 0; đột biến lone_empty: hạng (0,)
- ngân sách merge_at_edge (3,088 B): hạng main (2, 2), over_budget 0; hạng fix3 (2, 2), over_budget 0, lượt fix3 1
- ngân sách merge_short_1 (3,087 B): hạng main (2, 0), over_budget 1; hạng fix3 (2, 0), over_budget 1, lượt fix3 1
- ngân sách lone_between (1,292 B): hạng main (0,), over_budget 1; hạng fix3 (2,), over_budget 0, lượt fix3 1
- Q-F10 = A, ca gradient_then_rect (HEAD giữ hiệu ứng từ 188 B, main từ 200 B; HEAD vẽ đủ từ 252 B); mỗi ngân sách: (hạng, over_budget, effects_skipped, rects_dropped, paths_dropped) của main / HEAD: 187 B: ((1, 2), 0, 1, 0, 0) / ((1, 2), 0, 1, 0, 0); 188 B: ((1, 2), 0, 1, 0, 0) / ((2, 0), 1, 0, 1, 0); 190 B: ((1, 2), 0, 1, 0, 0) / ((2, 0), 1, 0, 1, 0); 199 B: ((1, 2), 0, 1, 0, 0) / ((2, 0), 1, 0, 1, 0); 200 B: ((2, 0), 1, 0, 1, 0) / ((2, 0), 1, 0, 1, 0); 251 B: ((2, 0), 1, 0, 1, 0) / ((2, 0), 1, 0, 1, 0); 252 B: ((2, 0), 1, 0, 1, 0) / ((2, 2), 0, 0, 0, 0)
- Q-F10 = A, ca shadow_then_rect (HEAD giữ hiệu ứng từ 252 B, main từ 264 B; HEAD vẽ đủ từ 316 B); mỗi ngân sách: (hạng, over_budget, effects_skipped, rects_dropped, paths_dropped) của main / HEAD: 251 B: ((2, 0, 2, 2), 0, 1, 0, 0) / ((2, 0, 2, 2), 0, 1, 0, 0); 252 B: ((2, 0, 2, 2), 0, 1, 0, 0) / ((2, 2, 2, 0), 1, 0, 1, 0); 254 B: ((2, 0, 2, 2), 0, 1, 0, 0) / ((2, 2, 2, 0), 1, 0, 1, 0); 263 B: ((2, 0, 2, 2), 0, 1, 0, 0) / ((2, 2, 2, 0), 1, 0, 1, 0); 264 B: ((2, 2, 2, 0), 1, 0, 1, 0) / ((2, 2, 2, 0), 1, 0, 1, 0); 315 B: ((2, 2, 2, 0), 1, 0, 1, 0) / ((2, 2, 2, 0), 1, 0, 1, 0); 316 B: ((2, 2, 2, 0), 1, 0, 1, 0) / ((2, 2, 2, 2), 0, 0, 0, 0)
- dự báo S-Q10 (8.2, issue #205), cảnh gradient_then_rect: nhu cầu đủ của main 264 B, N = 128 mức duy nhất, R = 12, B = 16 (vừa R vừa B: 6, không bù trừ); mức main Ok mà HEAD Err(Budget): 6
- dự báo S-Q10 (8.2, issue #205), cảnh shadow_then_rect: nhu cầu đủ của main 328 B, N = 128 mức duy nhất, R = 10, B = 18 (vừa R vừa B: 5, không bù trừ); mức main Ok mà HEAD Err(Budget): 5
- 3,000 list ngẫu nhiên (hạt giống 0xBA7C; path cull/rỗng/lỗi/gradient/thường trú, chữ rỗng, hình gradient, bóng, nhóm clip rỗng, lồng; trần buffer paint ngẫu nhiên): ngân sách đủ: cây khác quyết định 0, lệch lượt/lời gọi/byte 0; r3 khác số lượt main 146 (list không trần paint)
- cùng list, ngân sách ngẫu nhiên (cộng byte thả được theo thang 0/256/1.024 B): 769 list có quyết định khác nhau; khác biệt đầu tiên mà HEAD khắt khe hơn main: 0; theo loại của khác biệt đầu tiên: {'bóng 0→2': 74, 'glyph 0→2': 25, 'hình 0→2': 18, 'hình gradient 0→1': 9, 'hình gradient 0→2': 16, 'hình gradient 1→2': 19, 'path 0→1': 74, 'path 0→2': 475, 'path 1→2': 59}; sau khác biệt đầu tiên có primitive HEAD khắt khe hơn main: 227 list; main không bỏ gì mà HEAD bỏ (offscreen: main `Ok`, HEAD `Err(Budget)`): 2 list, trong đó khác biệt đầu tiên không phải hiệu ứng lùi: 0; chiều ngược (main bỏ, HEAD không bỏ gì: lợi ích Q-F4): 175 list
- list không khác quyết định: lệch lượt, lời gọi path, byte theo phân loại cuối, byte HEAD > main, hay byte xin ≠ byte ghi, hay vượt ngân sách: 0; nhánh đã chạy: lượt nhiều path 479, hiệu ứng lùi ở main 698, bỏ bóng 874, path bỏ vì trần paint 188, list có thả theo thang khác nhau 76, lưới rỗng được nhận 1,603
- đột biến của mô hình fix3 (số list bắt được trên 3,000): no_conversion 827; lone_empty 5; lone_never_merges 830
- giới hạn buffer, ca lone (V, I như list; ngân sách đủ): L = 31 B: hạng main (0,) (loại vì giới hạn 1), HEAD (0,) (1), số path mỗi lượt Path của HEAD (), lỗi 0, đột biến no_buffer_limit bị bắt; L = 32 B: hạng main (0,) (loại vì giới hạn 1), HEAD (2,) (0), số path mỗi lượt Path của HEAD (1,), lỗi 0, đột biến không bị bắt; L = 40 B: hạng main (0,) (loại vì giới hạn 1), HEAD (2,) (0), số path mỗi lượt Path của HEAD (1,), lỗi 0, đột biến không bị bắt; L = 47 B: hạng main (0,) (loại vì giới hạn 1), HEAD (2,) (0), số path mỗi lượt Path của HEAD (1,), lỗi 0, đột biến không bị bắt; L = 48 B: hạng main (2,) (loại vì giới hạn 0), HEAD (2,) (0), số path mỗi lượt Path của HEAD (1,), lỗi 0, đột biến không bị bắt
- giới hạn buffer, ca lone_resident (V, I như list; ngân sách đủ): L = 31 B: hạng main (0,) (loại vì giới hạn 1), HEAD (0,) (1), số path mỗi lượt Path của HEAD (), lỗi 0, đột biến no_buffer_limit bị bắt; L = 32 B: hạng main (0,) (loại vì giới hạn 1), HEAD (2,) (0), số path mỗi lượt Path của HEAD (1,), lỗi 0, đột biến không bị bắt
- giới hạn buffer, ca convert (V, I như list; ngân sách đủ): L = 95 B: hạng main (2, 0) (loại vì giới hạn 1), HEAD (2, 0) (1), số path mỗi lượt Path của HEAD (1,), lỗi 0, đột biến no_buffer_limit/limit_skips_conversion bị bắt; L = 96 B: hạng main (2, 2) (loại vì giới hạn 0), HEAD (2, 2) (0), số path mỗi lượt Path của HEAD (2,), lỗi 0, đột biến không bị bắt
- giới hạn buffer, ca convert_resident (V, I như list; ngân sách đủ): L = 95 B: hạng main (2, 0) (loại vì giới hạn 1), HEAD (2, 0) (1), số path mỗi lượt Path của HEAD (1,), lỗi 0, đột biến no_buffer_limit/limit_skips_conversion bị bắt; L = 96 B: hạng main (2, 2) (loại vì giới hạn 0), HEAD (2, 2) (0), số path mỗi lượt Path của HEAD (2,), lỗi 0, đột biến không bị bắt
- giới hạn buffer, ca multi (V, I như list; ngân sách đủ): L = 143 B: hạng main (2, 2, 0) (loại vì giới hạn 1), HEAD (2, 2, 0) (1), số path mỗi lượt Path của HEAD (2,), lỗi 0, đột biến no_buffer_limit bị bắt; L = 144 B: hạng main (2, 2, 2) (loại vì giới hạn 0), HEAD (2, 2, 2) (0), số path mỗi lượt Path của HEAD (3,), lỗi 0, đột biến không bị bắt
- giới hạn buffer, ca lone_i32 (V, I như list; ngân sách đủ): L = không giới hạn: hạng main (2,) (loại vì giới hạn 0), HEAD (0,) (1), số path mỗi lượt Path của HEAD (), lỗi 0, đột biến no_buffer_limit bị bắt
- cùng 3,000 list, giới hạn buffer L ngẫu nhiên 48..4,047 B (hạt giống 0x11B1) và cận đếm ngẫu nhiên giữ quan hệ thật (hạt giống 0xC0DE: cận u32 của chỉ số đỉnh, bộ đếm chỉ số và bản ghi bằng nhau, 64..1.023; cận i32 của base_vertex bằng nửa), mỗi list hai lượt (ngân sách đủ; ngân sách và thang như trên): 6,000 lượt; có path bị loại vì giới hạn ở main 1,619, ở HEAD 1,590, main loại nhiều hơn HEAD 704; bộ đếm của main vượt cận (lỗi có sẵn) 423; quyết định khác nhau 1,580; khác biệt đầu tiên mà HEAD khắt khe hơn: 0 (ngoại lệ i32 đã ghi, base_vertex vượt cận khi main còn nhận: 66); sau đó HEAD khắt khe hơn: 393; vượt giới hạn (oracle độc lập), lệch byte hay bộ đếm tràn: 0; đột biến (số list bắt được, ngân sách đủ): no_buffer_limit 821; limit_skips_conversion 172; resident_counts_indices 840; no_count_check 248; fix8_count_rule 17; skip_lone 655; skip_resident 0; skip_merge 46; skip_convert 266; skip_promote 150
- cận nhỏ (fix9, review r9), vét cạn mọi list dài ≤ 4 trên bảng chữ abcdefgzr (7,380 list) × 5 bộ cận (L∞: L ∞, u32 đỉnh 15, chỉ số 15, instance 3, i32 7; L8: L 8, u32 đỉnh 15, chỉ số 15, instance 3, i32 7; L36: L 36, u32 đỉnh 15, chỉ số 15, instance 3, i32 7; L48: L 48, u32 đỉnh 15, chỉ số 15, instance 3, i32 7; L96: L 96, u32 đỉnh 15, chỉ số 15, instance 3, i32 7): 36,900 lượt; vượt giới hạn (oracle độc lập sau mỗi primitive), lệch byte hay bộ đếm tràn: 0; quyết định khác nhau 19,706; bộ đếm của main vượt cận (lỗi có sẵn) 8,995; lượt có phép chuyển 6,070; số lượt mà mỗi đường chạm biên: đứng riêng 20,549, thường trú 151, gộp 2,276, chuyển 12,993, lưới rỗng 3,075, nâng lên bị từ chối 17,400
- cận nhỏ, đột biến (phản ví dụ ngắn nhất: list, bộ cận): no_buffer_limit a ở L8; limit_skips_conversion aa ở L48; resident_counts_indices c ở L∞; no_count_check g ở L∞; fix8_count_rule db ở L∞; skip_lone a ở L8; skip_resident aecf ở L∞; skip_merge aaa ở L∞; skip_convert aa ở L36; skip_promote c ở L8. Ca review r9 thu nhỏ (cận đếm 15, path thường trú I = 9 rồi path cùng clip I = 9): (vẽ, loại vì giới hạn, bộ đếm, bản ghi, tràn ở path, lỗi oracle) = (1, 1, 0, 1, None, 0); quy tắc fix8 (2, 0, 18, 0, 2, 1); biên I = 6 rồi 9 (tổng đúng 15) (2, 0, 15, 0, None, 0)
- bộ đếm BatchPlan trên Fix3Layer (review r8 mục 4, r9; giới hạn thật, L không chạm; (vẽ, loại vì giới hạn, bộ đếm, bản ghi instance, tràn ở path, lỗi oracle)): ca r8: (70173, 0, 0, 70173, None, 0); đột biến (tràn ở path, lỗi oracle) resident_counts_indices (70173, 140346), no_count_check (None, 0), fix8_count_rule (None, 0); ca index_u32: (1, 1, 2147483648, 1, None, 0); đột biến (tràn ở path, lỗi oracle) resident_counts_indices (None, 0), no_count_check (2, 1), fix8_count_rule (None, 0); ca index_u32_edge: (2, 0, 4294967295, 2, None, 0); đột biến (tràn ở path, lỗi oracle) resident_counts_indices (None, 0), no_count_check (None, 0), fix8_count_rule (None, 0); ca convert_u32: (1, 1, 0, 1, None, 0); đột biến (tràn ở path, lỗi oracle) resident_counts_indices (None, 2), no_count_check (2, 1), fix8_count_rule (2, 1); ca convert_u32_lone: (1, 1, 2147483648, 1, None, 0); đột biến (tràn ở path, lỗi oracle) resident_counts_indices (None, 0), no_count_check (2, 1), fix8_count_rule (None, 0); ca convert_u32_edge: (2, 0, 4294967295, 0, None, 0); đột biến (tràn ở path, lỗi oracle) resident_counts_indices (None, 2), no_count_check (None, 0), fix8_count_rule (None, 0); ca r8: tổng chỉ số nếu cộng mọi lượt vào u32 = 4,295,008,638 > 4,294,967,295, byte khung 2,526,228 B, buffer chỉ số bản ghi 280,692 B
## A.8 Bảng sinh kịch bản × bất biến (simulate_scene, cùng hàm với A.2 và A.6; chép ở 7.4)
| Kịch bản (bộ vẽ offscreen, ngân sách đủ) | Mục | tải lên path (B) | Δ`instance_bytes` path (B) | buffer path tạo | mục kho sau khung | byte kho sau khung (B) | lời gọi vẽ path | `main`: tải lên / buffer / lời gọi | I-F3 (a) |
|---|---|---:|---:|---:|---:|---:|---:|---:|---|
| H1, khung 1 (`H1.1`) | → D2 | 154.400 | 154.400 | 2 | 0 | 0 | 1 | 154.400 / 2 / 1 | không (list có path) |
| H1, khung 2 (`H1.2`) | → D3 | 154.400 | 154.400 | 2 | 0 | 0 | 1 | 154.400 / 2 / 1 | không (list có path) |
| H1, khung 3 (`H1.3`) | → D1 | 154.400 | 154.400 | 2 | 0 | 0 | 1 | 154.400 / 2 / 1 | không (list có path) |
| H1 sau một khung chỉ có path đầu, khung 2 (`H1t.2`) | → 3.1 mục 0 | 155.656 | 154.400 | 4 | 0 | 0 | 1 | 154.400 / 2 / 1 | không (list có path) |
| H1 sau một khung chỉ có path đầu, khung 3 (`H1t.3`) | → D1 | 154.400 | 154.400 | 2 | 0 | 0 | 1 | 154.400 / 2 / 1 | không (list có path) |
| H2, khung 1 (`H2.1`) | → D2, D2' | 166.076 | 166.076 | 3 | 0 | 0 | 1 | 206.072 / 2 / 1 | không (list có path) |
| H2, khung 2 (`H2.2`) | → D3 | 166.076 | 36 | 3 | 1 | 166.040 | 1 | 206.072 / 2 / 1 | không (list có path) |
| H2, khung 3 (`H2.3`) | → D1, T1 | 36 | 36 | 1 | 1 | 166.040 | 1 | 206.072 / 2 / 1 | không (list có path) |
| H2, kho tắt (`H2.off`) | → D2, D2', T1-f3 | 166.076 | 166.076 | 3 | 0 | 0 | 1 | 206.072 / 2 / 1 | không (list có path) |
| H3, khung 1 (`H3.1`) | → D2, D2' | 426.892 | 426.892 | 3 | 0 | 0 | 1 | 517.904 / 2 / 1 | không (list có path) |
| H3, khung 2 (`H3.2`) | → D3 | 426.892 | 36 | 3 | 1 | 426.856 | 1 | 517.904 / 2 / 1 | không (list có path) |
| H3, khung 3 (`H3.3`) | → D1, T1 | 36 | 36 | 1 | 1 | 426.856 | 1 | 517.904 / 2 / 1 | không (list có path) |
| S1 (H3 cuộn), khung 3 (`S1`) | → D4, T2 | 426.892 | 426.892 | 3 | 0 | 0 | 1 | 517.904 / 2 / 1 | không (list có path) |
| H4, khung 1 (`H4.1`) | → D2, D2' | 129.200 | 129.200 | 3 | 0 | 0 | 100 | 154.400 / 2 / 100 | không (list có path) |
| H4, khung 2 (`H4.2`) | → D3 | 129.200 | 3.600 | 201 | 100 | 125.600 | 100 | 154.400 / 2 / 100 | không (list có path) |
| H4, khung 3 (`H4.3`) | → D1, T1' | 3.600 | 3.600 | 1 | 100 | 125.600 | 100 | 154.400 / 2 / 100 | không (list có path) |
| list không path, khung 3 (`L0`) | → I-F3 (a), D8 | 0 | 0 | 0 | 0 | 0 | 0 | 0 / 0 / 0 | có: bằng `main` |
- resident_len khung 1..5 theo kịch bản 6.2 (khung 4 sau thu hồi mọi mục rảnh, khung 5 sau áp lực Hidden): H1 0, 0, 0, 0, 0; H2 0, 1, 1, 0, 0; H3 0, 1, 1, 0, 0; H4 0, 100, 100, 0, 0
- H1 cuộn (khoá đổi mỗi khung; ca hồi quy review r9), khung 1..3 (upload, instance, buffers, entries, store, calls): (154.400, 154.400, 2, 0, 0, 1); (154.400, 154.400, 2, 0, 0, 1); (154.400, 154.400, 2, 0, 0, 1)
- đột biến convert_keeps_history: đổi 2 ô: H1.2 upload 154,400 → 155,656; H1.2 buffers 2 → 4
- đột biến convert_keeps_entry: đổi 4 ô: H1t.2 entries 0 → 1; H1t.2 store 0 → 1,256; H1t.3 entries 0 → 1; H1t.3 store 0 → 1,256
- đột biến convert_keeps_history+convert_keeps_entry (luật fix7): đổi 10 ô: H1.2 upload 154,400 → 155,656; H1.2 buffers 2 → 4; H1.2 entries 0 → 1; H1.2 store 0 → 1,256; H1.3 entries 0 → 1; H1.3 store 0 → 1,256; H1t.2 entries 0 → 1; H1t.2 store 0 → 1,256; H1t.3 entries 0 → 1; H1t.3 store 0 → 1,256
## A.9 Trình tự bước của thao tác kho và phép nhận chỗ (4.1; fix10, review r10)
- use (3 bước: pin → admit → settle): 8 ca, thiết kế đúng kỳ vọng 8/8; đột biến bước (ca đỏ đầu tiên): bỏ pin: vừa, không thả; bỏ admit: vừa, không thả; bỏ settle: vừa, không thả; đổi pin↔admit: ca Codex r10: thang thu hồi B (ngân sách 200 B); đổi admit↔settle: vừa, không thả
- promote (3 bước: cap → budget → create): 5 ca, thiết kế đúng kỳ vọng 5/5; đột biến bước (ca đỏ đầu tiên): bỏ cap: trần: thu hồi A rồi nâng B; ngân sách chỉ đủ sau thu hồi; bỏ budget: GPU thiếu 1 B; bỏ create: trần: thu hồi A rồi nâng B; ngân sách chỉ đủ sau thu hồi; đổi cap↔budget: trần: thu hồi A rồi nâng B; ngân sách chỉ đủ sau thu hồi; đổi budget↔create: GPU thiếu 1 B
- admit (6 bước: fits → gpu_short → pool → store → scene → reject): 17 ca, thiết kế đúng kỳ vọng 17/17; đột biến bước (ca đỏ đầu tiên): bỏ fits: vừa; bỏ gpu_short: chỉ thiếu CPU: không thả gì; bỏ pool: bậc ô rảnh trước kho; bỏ store: bậc kho trước R; bỏ scene: bậc R; bỏ reject: thả hết vẫn thiếu (tác dụng phụ); đổi fits↔gpu_short: vừa; đổi gpu_short↔pool: chỉ thiếu CPU: không thả gì; đổi pool↔store: bậc ô rảnh trước kho; đổi store↔scene: bậc kho trước R; đổi scene↔reject: bậc R
- room (5 bước: fits → gpu_short → pool → scene → reject): 8 ca, thiết kế đúng kỳ vọng 8/8; đột biến bước (ca đỏ đầu tiên): bỏ fits: vừa; bỏ gpu_short: chỉ thiếu CPU; bỏ pool: thả một bậc; bỏ scene: bậc R; bỏ reject: thả hết vẫn thiếu (tác dụng phụ); đổi fits↔gpu_short: vừa; đổi gpu_short↔pool: chỉ thiếu CPU; đổi pool↔scene: bậc ô rảnh trước R; đổi scene↔reject: bậc R
- release (2 bước: unlink → refund): 2 ca, thiết kế đúng kỳ vọng 2/2; đột biến bước (ca đỏ đầu tiên): bỏ unlink: mục GPU đã xong: trả ngay; bỏ refund: mục GPU đã xong: trả ngay; đổi unlink↔refund: mục GPU đã xong: trả ngay
- reclaim (3 bước: pending → wait → idle): 3 ca, thiết kế đúng kỳ vọng 3/3; đột biến bước (ca đỏ đầu tiên): bỏ pending: không texture chờ: Ok(false), không chờ; bỏ wait: có texture chờ: chờ, Ok(true); bỏ idle: có texture chờ: chờ, Ok(true); đổi pending↔wait: không texture chờ: Ok(false), không chờ; đổi wait↔idle: có texture chờ: chờ, Ok(true)
- read_back (2 bước: wait → idle): 1 ca, thiết kế đúng kỳ vọng 1/1; đột biến bước (ca đỏ đầu tiên): bỏ wait: đợt chờ trả 1 sau lỗi scope; bỏ idle: đợt chờ trả 1 sau lỗi scope; đổi wait↔idle: đợt chờ trả 1 sau lỗi scope
- poll (2 bước: learn → waves): 1 ca, thiết kế đúng kỳ vọng 1/1; đột biến bước (ca đỏ đầu tiên): bỏ learn: cửa sổ: GPU xong submit 1; bỏ waves: cửa sổ: GPU xong submit 1; đổi learn↔waves: cửa sổ: GPU xong submit 1
- đột biến 'no_cpu_limit': ca đỏ đầu tiên use: CPU thiếu 1 B: không thả gì
- đột biến 'no_gpu_limit': ca đỏ đầu tiên use: ca Codex r10: thang thu hồi B (ngân sách 200 B)
- đột biến 'wait_clears_deferred': ca đỏ đầu tiên reclaim: ca Codex r10: mục vừa nâng rồi chuyển (đợt submitted + 1)
- đột biến 'release_only_if_enough': ca đỏ đầu tiên room: thả hết vẫn thiếu (tác dụng phụ)
- đột biến 'budget_after_begin': ca đỏ đầu tiên use: vừa, không thả
- đột biến 'cpu_no_reserved': ca đỏ đầu tiên admit: CPU: reserved_cpu 20 B, thiếu 1 B
- đột biến 'cpu_no_pending': ca đỏ đầu tiên admit: CPU: pending_instance 20 B, thiếu 1 B
- đột biến 'cpu_no_used_here': ca đỏ đầu tiên admit: CPU: used_here 20 B, thiếu 1 B
- đột biến 'cpu_no_demand': ca đỏ đầu tiên use: CPU thiếu 1 B: không thả gì
- đột biến 'gpu_no_pending': ca đỏ đầu tiên admit: GPU: pending_instance 20 B, thiếu 1 B
- vòng đời ca (fix11): lời gọi begin/gán ngân sách ngoài a9_begin_frame: không có; đột biến mã bị phép kiểm tĩnh bắt 4/4; 'budget_after_begin' khi tắt cờ (chỉ hành vi): ca đỏ đầu tiên use: ca Codex r11: ngân sách 135 B < byte giữ: đầu khung thu hồi A (LRU), A không thường trú, thang thu hồi B vẫn thiếu 1 B
- totals (issue #205): khớp số viết tay 8/8; đọc ngân sách ngoài totals/within: không có; đột biến mã bị phép kiểm tĩnh bắt 5/5
- đối chiếu với chuỗi kho tắt khi pending_instance 20 B: 6/6 ca đúng kỳ vọng; đột biến (ca đỏ đầu tiên): store_off_no_pending: kho rỗng, thiếu 1 B (20 + 80 > 99); scope_no_pending: A còn bay, thiếu 1 B (179 B): ngoài phạm vi, I-F10 (c); gpu_no_pending: kho rỗng, thiếu 1 B (20 + 80 > 99)
- tổng: 8 thao tác, 26 bước, 45 ca (thiết kế đúng 45); đột biến bước đỏ 44/44; tên bước của bảng 4.1 khớp phương thức mô hình: có
- số ghim theo hàng: 73 hàng, 200 trường; đột biến chủ ý (đổi chữ số cuối của từng số trong đúng hàng của nó, bản sao trong bộ nhớ): bắt 200/200; ví dụ review r4 (H2 của D2 thành 999.999): bắt: True; bảng 7.4 (bảng sinh A.8): đổi từng số, bắt 235/235; bảng 4.1 (bảng sinh trình tự bước): bỏ từng hàng bước, đổi chỗ từng cặp hàng kề nhau, bắt 51/51
MODEL_CHECK=OK
```

- A.1 khớp **đúng** bộ đếm `A` của probe b9 ở 1.000 và 10.000 đoạn (bản sao `Lcg`, `chart_points`, `sweep_activity` của mã
  sản phẩm). Phần đếm cặp (`3·tests + 1.300·far + ⌊far²/16⌋`) suy từ `u` đầy đủ đã ghi, coi là không phụ thuộc hướng quét
  (đếm cặp dùng hộp bao). Cỡ lớn nhất (22.000 đoạn) là ước lượng: phần đếm cặp lấy tỉ lệ theo số đoạn.
- A.2 chỉ dùng V, I, P (tất định). Không có số thời gian nào trong mô hình, và số byte không phải benchmark GPU hay CPU
  (chủ dự án 2026-12-21). Từ fix8 (review r8 mục 2) mọi số của A.2 đọc từ `simulate_scene`, tức chạy chính mô hình kho
  của A.6 (`StoreModel` cùng oracle, `act_draw`/`act_convert`/`act_submit`) trên từng cảnh, nên A.2 và A.6 dùng một định
  nghĩa phân loại và phép chuyển; H1 là một lượt nhiều path (path đầu đứng riêng tạm rồi bị chuyển ở mỗi khung). Tổng 600
  khung tính theo từng khung: từ kho rỗng, khung 1 không thường trú, khung 2 nâng lên (tải lưới vào buffer thường trú
  cộng bản ghi), từ khung 3 chỉ bản ghi; "từ kho đã thường trú" là 600 khung chỉ bản ghi.
- A.3 chỉ mô hình M1 trên cung tròn làm phẳng đúng `τ`; M2, M3 không có trong mô hình.
- A.5 tính số của thiết kế kho dùng ở 3.1 mục 2 và test `the_candidate_cap_defers_the_rest` (cỡ khoá là ước, f4 kiểm).
- A.4 đếm tập nét UI của 3.4 (11 mã) và kiểm bán kính cong nhỏ nhất của `UI-S` = 0,5 dp đúng bằng (tại `t` = 0,5 mỗi
  cubic: `3·g²/(8·h)`, `g` = 4, `h` = 12).
- A.4 cũng tính khe lớn nhất giữa hình chiếu các mẫu X4 chuẩn (`graphics/golden_cpu.rs:518`) lên pháp tuyến một cạnh
  thẳng, theo mọi pháp tuyến nguyên `(a, b)`, `|a|, |b| ≤ 8` (đủ: `|(a, b)| > 2√2` cho khe `≤ 1/|(a, b)|`): cơ sở của
  ngưỡng 0,25 px ở 3.4 (đúng cho cạnh dọc/ngang, không cho cạnh chéo).
- A.6 là mô hình tham chiếu của kho và sổ theo 3.1 mục 2 (fix6), không phải mã Rust: tài nguyên thật (buffer kho giữ,
  buffer đã drop mà wgpu còn giữ tới khi GPU xong) mô hình riêng với sổ (byte sổ, đợt chờ trả), mốc GPU xong thật
  (`gpu_done`) riêng với mốc kho đã biết (`completed`); mỗi mục và đợt chờ trả mang thế hệ device. Bất biến kiểm sau
  **mỗi** thao tác: sổ = byte buffer kho giữ + chờ trả = byte mục + chờ trả; GPU giữ thật ≤ sổ ≤ trần kho; `completed ≤`
  mốc GPU xong thật `≤ submitted`; không đợt nào tới mốc mà chưa trả (sau lần đọc mốc); không đợt nào gắn submit chưa có;
  không mục, đợt hay byte nào của device đã mất; cấp phát không vượt ngân sách; sổ đang gắn báo đúng byte kho, không gắn
  thì không sổ nào báo (fix6); ở lần thử không path, mỗi phép nhận chỗ trong phạm vi I-F3 (b) cho cùng quyết định với
  chuỗi kho tắt; (fix10, review r10 mục 3) với mỗi mốc lớn hơn mốc GPU xong, byte wgpu còn giữ của buffer đã drop đúng
  bằng đợt chờ trả của kho ở mốc đó (lần chờ GPU chỉ bỏ khoản có mốc ≤ mốc xong; khoản `submitted + 1` của lần thử chưa
  submit, vd. mục vừa nâng rồi bị chuyển, còn giữ); cấp phát không vượt phía CPU (fix10, mục 2). Từ fix10 mọi thao tác
  kho chạy theo bảng bước 4.1 và các bất biến "GPU giữ thật ≤ sổ", "mốc kho ≤ mốc GPU xong", "khoá ghim có mục" kiểm
  cả sau **mỗi bước**; lần dùng mục có sẵn ghim mục rồi chạy thang (fix10, mục 1), nên số của phần ngẫu nhiên và vét
  cạn đổi so với fix9. Mỗi lần vẽ có một trong bốn kết cục: dùng mục, nâng lên (thứ tự trần rồi ngân sách, 3.1 mục 2), vẽ không
  thường trú (phép nhận chỗ `8·V + 4·I + 36` theo thang thành công) hay bị bỏ (thất bại; không ghi lịch sử). **Oracle
  độc lập** (fix6, review r6 mục 1): bộ kiểm của mô hình nhận sự kiện thô từ bộ sinh thao tác (bắt đầu, kết cục từng lần
  vẽ suy từ byte khung và mục kho, submit, lần thử bị bỏ, xoá lịch sử), tự giữ tập khoá thực sự vẽ không thường trú ở
  lần thử đang vẽ và ở khung đã submit ngay trước, không đọc `prev`/`cur` của mô hình; kiểm mỗi lần nâng lên có khoá
  trong tập khung trước, và ở bảng (H) kiểm `prev`/`cur` của mô hình bằng đúng hai tập đó sau mỗi thao tác.
  `reclaim_textures` mô hình theo mã (`gpu/textures.rs:239-251`): không có texture đã huỷ chờ ⇒ `Ok(false)` không chờ;
  có ⇒ chờ rồi `Ok(true)`; chỉ lần chờ thật đặt mốc. Đọc ngược, `reclaim_textures` và lần thử bị bỏ chỉ có ở lần thử
  offscreen, như mã (8.4 hàng 3; sửa review r6 mục 3). Đổi sổ (`attach_memory`, ngoài lần thử) có hai thao tác: gắn
  được và lỗi, theo quy tắc "Đổi sổ" của 3.1 mục 2. Hai bảng trạng thái: (S) lịch sử trừu tượng hoá (vẽ = thử nâng lên
  khi chưa có mục), bao mọi chuỗi mà luật lịch sử cho phép; (H) lịch sử `prev`/`cur` đúng 3.1 mục 2. Tổ hợp thao tác
  sinh theo hai cách: ngẫu nhiên (64.000 thao tác mỗi bảng, 32 hạt giống; (S) 8 khoá, (H) 3 khoá mỗi thế hệ cỡ đích để
  có khoá lặp lại ở khung liên tiếp) và vét cạn từ kho rỗng ((S) mọi chuỗi ≤ 10 thao tác, (H) ≤ 11; trạng thái trùng
  được gộp nhưng số chuỗi vẫn đếm đủ), cộng 12 thứ tự viết tay của nâng lên, bỏ, mất device (mở đầu bằng một khung vẽ A
  không thường trú để lần vẽ A kế được nâng) và ca riêng của review r6 (path A bị bỏ ở khung 1 vì ngân sách 0 B hay
  thiếu 1 B, so với ngân sách đủ; đột biến `record_rejected` bắt ở khung 1 nhờ phép so lịch sử, và ở khung 2 nhờ oracle
  nâng lên khi tắt phép so). Giới hạn của (H): lần nâng lên đầu cần ≥ 5 thao tác, nên sau nó còn ≤ 6. Mười đột biến:
  của sổ (bắt ở mọi hạt giống của (S) và bởi vét cạn (S)): `refund_without_drop` (cơ chế r3),
  `device_loss_keeps_unsubmitted` (bản fix3), `mark_on_ok_false` (review r5 mục 1, PF-26), `ladder_skips_store` (PF-13,
  I-F3 (b)), `attach_fail_forgets_pending` và `register_on_entries_only` (review r6 mục 4, PF-28); của lịch sử (bắt ở mọi
  hạt giống của (H) và bởi vét cạn (H)): `promote_first_frame` (review r5 mục 3, PF-3), `cur_not_cleared` (PF-18),
  `discard_swaps_history` (PF-20), `record_rejected` (review r6 mục 1, PF-27). `--check` đòi mọi đột biến bị bắt như
  vậy, phản ví dụ ngắn nhất của mất device kết thúc bằng mất device, của `mark_on_ok_false` bằng `reclaim_textures`, của
  hai đột biến đổi sổ bằng "gắn sổ lỗi"/"gắn sổ mới", của `record_rejected` bằng một lần vẽ, của
  `discard_swaps_history` bắt đầu bằng lần thử offscreen, của `promote_first_frame` là bắt đầu → vẽ A, ca riêng r6 đúng
  kết cục đã nêu, ba ca list không path đúng như I-F3 (b), và mọi nhánh (gồm vẽ không thường trú, bị bỏ, đổi sổ lỗi,
  đổi sổ còn byte chờ trả) đều đã chạy ở cả hai bảng. Bộ sinh SplitMix64 tự viết nên số không phụ thuộc phiên bản
  Python. Fix7 (review r7): hai ca list không path offscreen sau `render` trả `Err` (không `read_back`; I-F10 (c)); ca
  chuyển path đứng riêng tạm sang lượt nhiều path ở khung 1, 2 hay cả hai (luật fix8 của 3.1 mục 0: khoá do lần nhận
  chỗ ghi rời `cur`, mục không còn lần dùng bị thả; oracle bỏ lần vẽ bị chuyển khỏi tập khung và kiểm "có mục ⇔ còn lần
  dùng"; đột biến `convert_keeps_history` bắt ở phép chuyển của khung 1, `convert_keeps_entry` ở phép chuyển của khung
  2, cả hai cùng lúc là luật fix7); trần ứng viên tham số hoá (`MAX_PROMOTION_CANDIDATES` trong lịch sử của mô hình và trong
  oracle, độc lập): ca nhỏ trần 2 trên ba khoá và 32 hạt giống (H) với trần 2, đột biến `no_candidate_cap`. **Giới hạn
  của A.6**: (S), (H) và phần ngẫu nhiên mặc định không có thao tác chuyển và có ≤ 8 khoá mỗi thế hệ, nên trần 4.096
  không bao giờ chạm ở đó; trần chỉ được kiểm ở phần trần 2, phép chuyển chỉ ở ba ca viết tay và ở các cảnh H1 của A.8
  (cùng mô hình, nhiều khung). Fix9 (review r9 mục 3 và lớp lỗi lặp): bảng vét cạn thứ ba (C) = (H) cộng phép chuyển
  sau mỗi lần vẽ đứng riêng tạm, trần ứng viên 2 (cận nhỏ, chạm được), ≤ 9 thao tác; bất biến mới "thả mục (trả byte)
  khi còn `PathDraw` giữ handle là vi phạm" (3.1 mục 2, "Handle ngoài bảng tra") kiểm ở mọi bảng; đột biến
  `release_before_cut`, `loss_releases_before_abandon`, `convert_keeps_history`, `convert_keeps_entry`,
  `no_candidate_cap` bị (C) bắt ở phản ví dụ ngắn nhất. A.6 không có buffer chỉ số hay đỉnh (cỡ mục là đầu vào), nên
  các giới hạn đếm và byte buffer của lớp nằm ở A.7; giới hạn số học của A.6 (trần kho 8 MiB trên mục 4/4/2 MiB, ngân
  sách 14 → 6 MiB, trần ứng viên 2 ở (C)) đều đã ở cỡ chạm được trong phép vét cạn.
- A.7 có hai mô hình nhận chỗ của một lớp, viết độc lập, mỗi bên có buffer riêng: `main` (chép `place_path`,
  `add_rect_shape`, `add_gradient_rect`, `add_shadowed_rect`, `LayerRoom::admit`, `paint_cap_fallback`,
  `BatchPlan::push`) và fix3 (đứng riêng tạm `8·V + 4·I + 36`, cắt đuôi và ghi lại `12·V + 4·I + 32` khi gộp, đóng lượt
  khi gặp primitive khác, lưới rỗng xin chỗ như `main`). Phép nhận chỗ chung của hai bên (`Room`, bảng 4.1 `room`)
  chép vòng lặp của `Gpu::instance_fits` và `Admit` (fix10, review r10 mục 4; bản trước chỉ thả ô rảnh khi thả xong sẽ
  đủ): thiếu GPU thì thả từng bậc ô rảnh rồi `R`, xét lại sau mỗi lần thả, và thả là thật **kể cả khi cuối cùng từ
  chối**; chỉ thiếu CPU thì từ chối mà không thả gì. Quyết định của mọi phép nhận chỗ không đổi so với bản trước (byte đã
  thả chỉ được dùng ở phép sau, mà bản trước cũng thả ở phép đó); chỉ trạng thái ô rảnh và `R` sau phép bị từ chối khác,
  nên số "list có thả theo thang khác nhau" đổi. Hai bên chỉ được so ở đầu ra: quyết định từng primitive (bỏ,
  lùi, đủ), lượt, lời gọi path, byte. Ca cull, lưới rỗng, chữ rỗng, nhóm clip rỗng, lỗi tất định xen giữa, ca sát ngân
  sách (`gradient_then_rect`, lưới rỗng ở 32 B, gộp ở mép); hai ca của Q-F10 = A (`gradient_then_rect`,
  `shadow_then_rect`) ở bảy ngân sách quanh các biên (đủ và thiếu 1 B của việc giữ hiệu ứng ở mỗi cây và của vẽ đủ ở
  HEAD), in `over_budget`, `effects_skipped`, `rects_dropped`, `paths_dropped` của mỗi cây; 3.000 list ngẫu nhiên có gradient, bóng, path thường trú,
  ngân sách đủ và ngẫu nhiên; quy tắc hàng xóm r3; ba đột biến của mô hình fix3 (không chuyển khi gộp, lưới rỗng tính
  giá đứng riêng, không bao giờ gộp) phải làm `--check` đỏ. Fix7 (review r7 mục 1): cả hai cây có giới hạn byte `L` của
  mỗi buffer path của lớp, kiểm trước phép nhận chỗ như `LayerRoom::exceeds_limits`: `main` trên bố cục 12 B, HEAD theo
  bố cục thực (3.1 mục 1); sau mỗi primitive kiểm không buffer nào đã ghi vượt `L` và chỉ số đỉnh trong cận. Ca biên
  (path hình chữ nhật tô `V` = 4, `I` = 6, ngân sách đủ): `lone` 31 / 32 / 40 / 47 / 48 B (HEAD vẽ từ 32 B, `main` từ
  48 B; 40 B là ví dụ r7), `lone_resident` 31 / 32 B, `convert` và `convert_resident` 95 / 96 B (hai cây cùng kết cục),
  `multi` 143 / 144 B, `lone_i32` (ngoại lệ: `V` = 2^31, `main` vẽ, HEAD loại); cùng 3.000 list với `L` ngẫu nhiên
  (hai lượt mỗi list: ngân sách đủ, ngân sách ngẫu nhiên). Hai đột biến (bỏ kiểm giới hạn; phép chuyển chỉ kiểm phần của
  path mới) phải bị bắt ở ca biên dưới và ở phần ngẫu nhiên. Fix8 (review r8 mục 4) thêm bộ đếm `BatchPlan` trong một
  mô hình riêng (`batch_counters`, chỉ path đứng riêng); fix9 (review r9 chặn và mục 2) bỏ mô hình đó: bộ đếm là trạng
  thái của `Fix3Layer` (cộng ở mọi chỗ ghi chỉ số, kể cả phép chuyển), mọi giới hạn số học là tham số (`Limits`), và
  oracle độc lập `LimitOracle` dựng lại bố cục từ sự kiện thô sau mỗi primitive (3.1 mục 1, "Phép kiểm mọi giới hạn số
  học"). Ca giới hạn thật: `r8`, `index_u32`, `index_u32_edge`, `convert_u32` (ca review r9), `convert_u32_lone`,
  `convert_u32_edge`; cận nhỏ: vét cạn list ≤ 4 primitive × 5 bộ cận, đủ mọi đường chạm biên; cùng 3.000 list với L và
  cận đếm ngẫu nhiên (quan hệ thật). `--check` đòi: thiết kế không vượt giới hạn nào, khác biệt đầu tiên HEAD không khắt
  khe hơn (trừ ngoại lệ `i32` đã ghi; `main` tràn bộ đếm là lỗi có sẵn, không tính), và mọi đột biến (theo đường, bộ
  đếm, byte) bị bắt.
- A.8 (fix8, review r8: các mục của kế hoạch mâu thuẫn nhau) là bảng **sinh** "kịch bản × bất biến": mỗi hàng là một
  khung của một cảnh chạy qua `simulate_scene` (cùng mô hình kho của A.6, cùng phép chuyển), cột là byte tải lên,
  `instance_bytes`, buffer path của lớp, mục kho và byte kho sau khung, lời gọi path, và cột `main`. `--check` so bảng
  này với bảng 7.4 của thân bài (từng ô) và với số ghim ở D1–D4, D8, D2', I-F3 (a), 6.2, 3.1 mục 0 (qua `C(k)`); đổi
  một số ở một mục mà không đổi ở mục kia thì `--check` đỏ (đột biến tự động đổi chữ số cuối của từng ô bảng 7.4 và của
  từng số ghim). Ba đột biến mô hình (`convert_keeps_history`, `convert_keeps_entry`, cả hai = luật fix7) phải đổi ít
  nhất một ô của bảng; luật fix7 đổi ô `H1.2` trước tiên. `--check` cũng kiểm chéo: H1 0 mục kho ở mọi khung; phạm vi
  I-F3 (a) (hàng `L0`) bằng `main`; hàng H2–H4 theo công thức 3.1 mục 1.
- A.9 (fix10, review r10) chạy **bảng trình tự bước** 4.1: mỗi thao tác (`use`, `promote`, `admit`, `room`, `release`,
  `reclaim`, `read_back`, `poll`) trên các ca viết tay, kỳ vọng tính tay từ mã (cột thứ tư của 4.1). Ca dựng trạng thái
  bằng bảng đúng rồi gắn bảng của lượt chạy và chạy **một** thao tác; quan sát gồm kết cục, kết cục suy từ tài nguyên
  (như oracle của A.6), mục, ghim, byte khung, `over_budget`, ô rảnh, `R`, mốc, đợt chờ trả, khoản wgpu còn giữ, và vi
  phạm bất biến, tức cả **tác dụng phụ còn lại sau phép bị từ chối**. Ca gồm: ca Codex r10 mục 1 (A, B 100 B, ngân
  sách 200 B: thang thu hồi B rồi dùng A), biên đủ / thiếu 1 B **riêng** ở phía CPU và phía GPU cho `use`, `promote`,
  `admit` (mục 2), ca Codex r10 mục 3 (mục vừa nâng rồi chuyển, rồi `reclaim_textures` có chờ: khoản `submitted + 1`
  còn giữ), và ca `room` "thả hết vẫn thiếu" (mục 4: bậc ô rảnh đã thả sau phép bị từ chối). Đột biến: mọi bảng có một
  bước bị bỏ hay hai bước kề nhau đổi chỗ, cùng `no_cpu_limit`, `no_gpu_limit`, `wait_clears_deferred`,
  `release_only_if_enough`; `--check` đòi thiết kế đúng kỳ vọng ở mọi ca, mọi đột biến đỏ ở ít nhất một ca của thao
  tác đó, và tên bước khớp phương thức. Giới hạn: kỳ vọng của bước thiết kế f4 (cột thứ tư ghi "f4") tính từ thiết kế,
  không từ mã; mã f4 phải theo đúng bảng (bảng là đặc tả).
  Fix11 (review r11): (chặn) **vòng đời của ca**: mọi ca mở lần thử qua một hàm chung `a9_begin_frame` (ngân sách,
  CPU, ô rảnh, `R` đặt **trước** `begin`, như `set_budget` giữa hai khung; `begin` thu hồi theo I-F4 (c)); bản fix10
  của `a9_store` gán ngân sách sau `begin`. Kiểm tự động: (i) phép kiểm tĩnh trên AST của chính `model.py` (không hàm
  `a9_*` nào khác và không ca nào của `A9_CASES` gọi `begin`/`act_begin` hay gán `budget`/`cpu_budget`), tự kiểm bằng
  bốn đoạn mã đột biến; (ii) cờ "ngân sách đặt trước begin" (`begun_with`): ngân sách đổi sau `begin` là vi phạm; (iii)
  đột biến `budget_after_begin` (gán sau `begin`) đỏ, cả khi tắt cờ (chỉ bằng hành vi: ca Codex r11). Ca đổi: "thu hồi
  B vẫn thiếu 1 B" (A, B 100 B đã xong, 135 B) không xảy ra được khi đầu khung đã thu hồi (byte giữ ≤ ngân sách nên
  thu hồi một mục ≥ 36 B luôn đủ cho 36 B), nên thành **ca Codex r11** (đầu khung thu hồi A theo LRU, A vẽ không
  thường trú, thang thu hồi B vẫn thiếu 1 B: bỏ, kho rỗng) và ca mới **"B còn bay"** (235 B, mục chưa xong: thang không
  thu hồi được, bỏ, A còn và không ghim); "thả hết vẫn thiếu" của `admit` đổi ngân sách 150 → 170 B (ở 150 B đầu khung
  đã thu hồi A, ca không còn qua bậc kho; kết cục giữ nguyên). (Nên sửa) **phía CPU từng thành phần**: mô hình tách
  `reserved_cpu` và `pending_instance` (bản fix10 gộp thành `cpu_other`, luôn 0); `pending_instance` vào cả hai phía như
  `live` của `Accounting::totals`; sáu ca `admit` mới: `reserved_cpu`, `pending_instance`, `used_here` 20 B, mỗi cái
  biên đủ và thiếu 1 B; đột biến `cpu_no_reserved`, `cpu_no_pending`, `cpu_no_used_here`, `cpu_no_demand` (bỏ một số
  hạng ở phía CPU) đều đỏ.
  Issue #205 mục 1 (review r12): `StoreModel.reserve` tự cộng ngân sách của chuỗi kho tắt và quên `pending_instance` ở phía
  GPU, nên báo sai I-F3 (b) ngay cả khi kho rỗng; phép kiểm phạm vi (b-i) cùng hàm thiếu cùng số hạng. Nay `totals()` là
  phép cộng duy nhất, `within()` là phép so duy nhất với `max_gpu_bytes` cho mọi phép nhận chỗ, phép đối chiếu và bất biến
  "không cấp phát vượt" (riêng phần giữ: `gpu_over_budget`, như mã Rust). Kiểm: (i) tám hàng số viết tay cho `totals`,
  bốn hàng đầu là số của test Rust có sẵn trong `resource/mod.rs`; (ii) sáu ca `reserve` và hai ca `admit` với
  `pending_instance` 20 B, biên đủ và thiếu 1 B, gồm ca Codex r12; (iii) đột biến `store_off_no_pending` (lỗi cũ),
  `scope_no_pending`, `gpu_no_pending` đều đỏ; (iv) phép kiểm tĩnh trên AST: `budget`, `cpu_budget`, `pending_instance`,
  `reserved_cpu` chỉ được đọc trong các hàm đó, tự kiểm bằng năm đoạn mã đột biến. Phần ngẫu nhiên và vét cạn của A.6 vẫn
  chạy với `pending_instance` = 0.
