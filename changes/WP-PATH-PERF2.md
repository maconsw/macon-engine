# WP-PATH-PERF2: giới hạn hiệu năng còn lại của path sau b9 (kế hoạch, BƯỚC 0)

Nguồn: issue #175 ("[Theo dõi] WP-PATH: giới hạn hiệu năng còn lại sau b9"); `changes/WP-PATH.md` (3.4–3.6, 3.13–3.15, mục 4,
mục 7, 8.1–8.5, mục 10: b1 fix1 "(B2)", b1 quyết định PM, b2, b3); `changes/WP-PATH-perf.md` và mục 10 b9 của `WP-PATH.md`
**trên nhánh `feat/wp-path-b9`** (PR #171, chưa merge); `changes/WP-MSAA.md` 7.3 (quy tắc ABBA); `changes/WP-LAYER.md` C-L8,
3.6 (`:338-368`, `:391`). Nhánh `docs/wp-path-perf2-plan` từ `origin/main` `2518887`.

**Trạng thái: kế hoạch, chưa duyệt, chưa có mã sản phẩm.** Chưa chạy cargo nào cho kế hoạch này (máy dev không chạy cargo;
không gate cargo theo đề bài). Mọi số cần GPU hay cần chạy Rust ghi "chưa đo: cần home1" và nằm ở bước f0 hoặc f7.

**Số b9 là số lịch sử.** Kết luận b9 đang được đo lại. Số **thời gian** của b9 (ms, ns/đỉnh, ns/u) chỉ dùng để chọn hướng,
không làm cơ sở nghiệm thu: mọi ngân sách thời gian ở mục 7 so với cây B (`main`) đo **trong cùng lượt**. Số **tất định**
của probe b9 (V, I, `A`, công `u`) chỉ dùng để đối chiếu bản sao của mô hình Python (phụ lục A), và bản sao phải khớp đúng.

**Nhãn nguồn.** "suy ra từ mã" = đọc mã, chưa chạy. "tính" = mô hình Python cục bộ `changes/WP-PATH-PERF2/model.py`
(phụ lục A). "đếm từ tệp" = đọc tệp trong repo. "chưa đo: cần home1" = bước f0/f7. "chưa đo: cần RTX" = nợ #116. Mọi
`tệp:dòng` dưới `crates/macon-engine/src/` đọc ở `2518887`; lyon đọc ở `lyon_tessellation-1.0.23` (registry cục bộ, cùng
phiên bản `Cargo.lock`).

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
  của `ResourceBudget`, hành vi của `headless::run`) đều nêu thành câu hỏi cho chủ dự án ở 8.2, không tự quyết.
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
| C-F1 | ADR 0015 QĐ-3; `resource/mod.rs:189` (`gpu_bytes_held`); `memory/mod.rs:61-73` | Buffer lưới **thường trú trên GPU qua khung** (H-1b) là loại tài nguyên mới: không thuộc nhóm Khung, không phải texture của `GpuLayer`. Không tính vào ngân sách thì `max_gpu_bytes` hở | Đề xuất: tính vào `ResourceBudget` GPU như byte giữ **thả được** (thả trước khi bỏ primitive), đăng ký sổ `macon.path_gpu` loại `CacheKind::Other` + trần nội bộ. Đổi nghĩa con số công khai `gpu_bytes_held` ⇒ **Q-F1 (chủ dự án)** |
| C-F2 | WP-PATH 3.6, 3.14 | Hướng 1a (NDC trong vertex shader) phá tiền đề "tham chiếu dùng đúng bit NDC bộ vẽ ghi" | 1a bị bác (3.1); 1b giữ nguyên bit NDC. Mở lại 1a chỉ khi chủ dự án chấp nhận ảnh path không còn giống từng byte (Q-F5) |
| C-F3 | WP-PATH mục 7 hàng "Số draw call" | H-1b vẽ mỗi path một `draw_indexed` (bản ghi qua `instance_index`), nên số lời gọi vẽ = số path, dù `FrameStats::batches` (lượt sau gộp) không đổi | Q-F6 (PM): đổi nghĩa hàng đã đăng ký từ "lời gọi" thành "lượt" |
| C-F4 | `docs/SDK.md:336` | Bố cục đỉnh mới 8 B ⇒ byte khung `8·V + 4·I + 32`; path thường trú chỉ tốn 32 B mỗi khung (bản ghi) | Đổi số trong `SDK.md`, `RELEASE_NOTES.md` ("Thay đổi hành vi"); giá trị `FrameStats::instance_bytes`/`bytes_uploaded` đổi ⇒ Q-F4 |
| C-F5 | `headless.rs:1317` ("Headless chạy như cửa sổ"), `headless.rs:1912-1924`, `gpu/frame.rs:121-136`, `docs/SDK.md:424-437` | Câu "chạy như cửa sổ" chỉ đúng với ngân sách công; với `over_budget` headless dừng (`Err(Budget)`), cửa sổ bỏ, đếm, vẫn present. `SDK.md` mục 5 không nói | H-5; Q-F2 (chủ dự án) |
| C-F6 | PR #171 chưa merge | Kit đo (`frame_report` chế độ `path`, `changes/WP-PATH-perf/{run.sh,parse.py,probe_*.rs}`) chỉ có trên `feat/wp-path-b9` | f0 chờ #171 merge (hoặc PM cho chép kit); Q-F7 (PM) |
| C-F7 | `changes/WP-LAYER.md:391` | WP-LAYER (kế hoạch đã duyệt) sửa đúng chỗ ghi đỉnh path (`place_path`, `write_mesh`) | Thứ tự f3/f4 so với bước WP-LAYER tương ứng: Q-F7 (PM). Khoá thường trú có trường "khung toạ độ" để WP-LAYER cắm gốc lớp vào mà không đổi thiết kế |
| C-F8 | issue #175 "ghi vào R-10" | R-10 của WP-PATH là rủi ro "path hoãn"; số 85–91 ms/47–49 ms của B3 là số lịch sử b9 | Ghi ở 2.2 làm định hướng; ngân sách mới ở mục 7 không dựa vào nó |

## 2. Đối chiếu mã thật (`origin/main` `2518887`)

### 2.1 Đường ghi lưới mỗi khung (khung trúng cache)

| Bước | Mã | Chi phí theo khung (suy ra từ mã) |
|---|---|---|
| Tra cache, nhận chỗ `12·V + 4·I + 32` | `gpu/path.rs:481-559` (`draw_screened`), `gpu/draw.rs:2071` | O(1) + phép nhận chỗ |
| Kiểm giới hạn buffer lớp, chỉ số `u32` | `gpu/draw.rs:243-255` (`LayerRoom::exceeds_limits`) | O(1) |
| Ghi đỉnh: mỗi đỉnh `x = p + offset`, `ndc_x = (x / W · 2 − 1) as f32`, `ndc_y = (1 − y / H · 2) as f32` (tính `f64`), nối `record: u32`; mỗi chỉ số `+ base` | `gpu/path.rs:1017-1041` (`write_mesh`), gọi ở `gpu/draw.rs:2121-2130` | O(V + I) CPU, mỗi khung, kể cả khi không gì đổi |
| Dịch pixel làm tròn về bội 1/256 px | `graphics/path.rs:58-62` (`offset_pixels`) | O(1) |
| Tạo buffer đỉnh và buffer chỉ số của lớp (`create_buffer_init`, `VERTEX`/`INDEX`), +2 `buffers_created` | `gpu/draw.rs:1380-1398`, `:2198-2211` (`path_buffer`), trong `upload_ns` | O(12·V + 4·I) byte tải lên mỗi khung, 2 lần cấp phát mỗi lớp có path |
| Vẽ: một `draw_indexed(range, 0, 0..1)` mỗi lượt `Path` sau gộp | `gpu/draw.rs:1472-1483`; `gpu/batch.rs:24`, `:49-69` | O(số lượt) |
| Vertex shader: nhận NDC sẵn, chuyền `record` (flat) | `gpu/path.wgsl:12-29` | — |
| Fragment shader: đọc bản ghi `paint_words[record + …]` | `gpu/path.wgsl:31-39` | — |
| Cache lưới CPU: pixel, `offset = 0`, byte `8·cap + 4·cap + 256` | `gpu/path.rs:215-272` | giữ qua khung |

Kết luận: **cache tessellation chỉ bỏ được công lyon; chép, dịch, đổi NDC, cộng gốc chỉ số và tải lên vẫn O(V + I) mỗi
khung**, đúng điều đề bài đã kiểm. Không có buffer path nào sống qua khung.

### 2.2 Số tính: byte tải lên của khung trúng cache (A.2)

Ba cảnh `hit` của kit b9 (V, I là bộ đếm tất định của probe; P = số path):

| Cảnh | P | V | I | Hôm nay (B/khung) | Bố cục 8 B, không thường trú (B/khung) | Thường trú: một lần / mỗi khung |
|---|---:|---:|---:|---:|---:|---:|
| H1 (100 đa giác 64 đỉnh) | 100 | 6.400 | 18.600 | 154.400 | 128.800 (0,834×) | 125.600 / 3.200 (0,0207×) |
| H2 (một đa giác 10.000 đỉnh) | 1 | 10.000 | 21.510 | 206.072 | 166.072 (0,806×) | 166.040 / 32 |
| H3 (nét biểu đồ 10.000 đoạn) | 1 | 22.754 | 61.206 | 517.904 | 426.888 (0,824×) | 426.856 / 32 |

600 khung tĩnh (10 s ở 60 Hz), H3: hôm nay 310.742.400 B tải lên; thường trú 446.056 B. Cả ba cảnh thường trú cùng lúc:
718.496 B (0,69 MiB) GPU. **Lịch sử b9 (không nghiệm thu):** khung cuối của B3 (100 nét chuỗi Bézier `s2`, trúng cache) tốn
85–91 ms `encode_ns` và 47–49 ms `upload_ns` trên llvmpipe; Δ`upload_ns` H1..H3 148–216 µs/MiB, tức tải lên tỉ lệ theo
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
- Không cứu được (A.1): tô Bézier 1.000 cubic ở `s1` có `steps` = 51.053 nên riêng `390·steps` đã là 20,07 triệu > `U_PATH`
  (hướng quét không liên quan); biểu đồ quét ngang (gồm hai lần đếm `A`) vượt `U_PATH` từ khoảng 23.000 đoạn (22.000:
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
  `cos(θ/2) = 1 − τ/R`, nên phủ thừa = `h·τ/(R − τ)`): nét ≤ 4 dp ở scale ≤ 2 (`h` ≤ 4 px) phủ thừa ≤ 0,051 px khi `R` ≥
  4 px, ≤ 0,103 px khi `R` ≥ 2 px, ≤ 0,211 px khi `R` ≥ 1 px, 0,444 px khi `R` = 0,5 px. Cận khi `θ → 90°` (điểm gãy của
  Bézier): `0,414·h` = 1,657 px. M2, M3 không có công thức: phải đo.

## 3. Thiết kế: năm hướng, chọn hay bác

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
- *Lợi duy nhất 1b không có:* cuộn (đổi `offset` mỗi khung) không cần ghi lại đỉnh. Nếu chủ dự án ưu tiên cuộn path lớn và
  chấp nhận mất "giống từng byte" thì mở lại: **Q-F5**.

**1b. Lưới thường trú với bit NDC y hệt hôm nay: CHỌN.**

Ý chính: bit đỉnh do **đúng hàm CPU hôm nay** tính, chỉ một lần cho mỗi bộ (lưới, dịch pixel, khung toạ độ), rồi nằm trên
GPU qua khung; bản ghi màu không còn nằm trong đỉnh mà đi qua `@builtin(instance_index)` của một lời gọi vẽ riêng mỗi path.

1. **Bố cục đỉnh mới (mọi path, kể cả không thường trú)**, `gpu/path.rs`, `gpu/pipeline.rs`, `gpu/path.wgsl`:
   - đỉnh 8 B: `ndc: Float32x2`, stride 8, `step_mode: Vertex` (bỏ `record` khỏi đỉnh). Hàm mới `write_ndc(mesh, offset_px,
     frame, out)` = đúng biểu thức `gpu/path.rs:1029-1032` (cùng thứ tự phép `f64`, cùng một lần `as f32`); `write_mesh`
     hiện tại giữ dưới `#[cfg(test)]` làm oracle mã hoá cũ;
   - chỉ số **thô** (chỉ số trong lưới, không cộng `base`): chép nguyên `mesh.indices` (`u32` LE);
   - `vs_path` nhận `@builtin(instance_index) record: u32` thay `@location(1)` và chuyền `flat` như nay; `fs_path` không đổi.
     Đây là sửa `gpu/path.wgsl` (shader mới của WP-PATH, không phải shader "có sẵn" trước WP-PATH);
   - vẽ: mỗi path một `draw_indexed(first_index..first_index + I, base_vertex, record..record + 1)`; `record` là từ đầu bản
     ghi trong buffer paint (như nay). `BatchPlan` giữ nguyên (lượt `Path` vẫn gộp theo clip; `FrameStats::batches` không
     đổi); trong một lượt, bộ mã hoá duyệt danh sách `PathDraw` của lượt đó.
   - Giới hạn: `base_vertex` là `i32` ⇒ `LayerRoom::exceeds_limits` (`gpu/draw.rs:243-255`) đổi cận chỉ số đỉnh từ `u32::MAX`
     sang `i32::MAX`. Mọi tam giác vẫn vẽ theo đúng thứ tự cũ (thứ tự path, thứ tự chỉ số trong lưới), nên thứ tự trộn không
     đổi ⇒ ảnh giống từng byte (I-F1).
2. **Kho lưới thường trú** `gpu/path_store.rs` (mới, `pub(crate)`):
   - `ResidentKey { mesh: PathKey, offset_bits: [u64; 2], frame: FrameCoords }`, `FrameCoords { size: (u32, u32), origin:
     (i32, i32) }` (`origin` = (0, 0) tới khi WP-LAYER cắm gốc lớp; C-F7). `offset_bits` = bit `f64` của `offset_pixels`
     (đã làm tròn 1/256 px, nên cùng dịch ⇔ cùng bit).
   - `Resident { vertices: wgpu::Buffer, indices: wgpu::Buffer, index_count: u32, bytes: u64, last_used: u64 }`; byte =
     `8·V + 4·I` đúng bằng cỡ hai buffer.
   - **Nâng lên khi ổn định**: một bộ khoá được nâng lên kho ở lần dùng thứ hai **liên tiếp** (khung `k` và `k + 1`, cùng
     `ResidentKey`). Path cuộn (dịch đổi mỗi khung) không bao giờ được nâng, nên không cấp phát GPU mỗi khung; nó đi đường
     không thường trú (bố cục 8 B) với chi phí ≤ hôm nay (A.2: 0,81–0,83× byte).
   - **Tạo**: `create_buffer_init` một lần (đếm `buffers_created`, `bytes_uploaded` ở khung nâng lên).
   - **Ghim và thu hồi** theo mẫu cache CPU (3.4 của WP-PATH): mục dùng ở khung này không bị thu hồi; cuối khung thu hồi LRU
     ngoài tập đang dùng tới khi ≤ `PATH_GPU_BYTES` (đề xuất 8 MiB, Q-F8). Tập đang dùng lớn hơn trần: mục **mới** không được
     nâng (đi đường không thường trú), khác cache CPU (không có lý do hội tụ nào cần vượt trần ở đây).
   - **Áp lực bộ nhớ**: `Low` ⇒ thả mọi mục ngoài tập đang dùng; `Hidden` ⇒ thả hết; đổi cỡ đích hay scale ⇒ khoá đổi, mục cũ
     hết dùng và bị thu hồi cuối khung kế; mất device ⇒ thả hết.
   - **Sổ và ngân sách**: đăng ký lười `macon.path_gpu` (`CacheKind::Other`, như `macon.path_mesh`, `gpu/path.rs:963-978`).
     Đề xuất (Q-F1): byte của kho tính vào `ResourceBudget` GPU và `gpu_bytes_held`, là byte **thả được**: phép nhận chỗ của
     khung thả mục ngoài tập đang dùng của kho trước khi bỏ primitive; nâng lên chỉ khi vừa ngân sách mà không thả gì.
3. **Byte khung** (`gpu/path.rs:69-74` `frame_bytes`, `LayerBuild::used`): path không thường trú `8·V + 4·I + 32`; path
   thường trú `32` (bản ghi). Bố cục đổi số công khai trong `SDK.md:336` (C-F4, Q-F4).
4. **Bất biến phải giữ**: I-F1 (ảnh giống từng byte), I-F2 (byte hạch toán = byte cấp phát), I-F3 (list không path giống hệt
   `main`, I-P1), I-F4 (kho ≤ trần, sổ báo đúng). Chi tiết mục 4.
5. **Cách đo**: mục 7 (T1–T3, T5; D1–D3, D5, D6).

### 3.2 H-2 Buffer pool thay cấp phát liên tục: BÁC (trong WP này)

- Sau H-1b, khung tĩnh có path không tạo buffer path nào (0 thay vì 2 mỗi lớp) và không tải đỉnh/chỉ số (A.2). Phần còn lại
  là path không thường trú (cuộn, trượt cache, khung nâng lên), nơi byte tải lên là chi phí chính (b9 lịch sử: Δ`upload_ns`
  tỉ lệ theo MiB); pool không giảm byte, chỉ bỏ cấp phát.
- Pool riêng cho path là "kiến trúc thứ hai" (WP-PATH 3.6); ring chung cho mọi buffer khung là nợ Q-P17. Đo f7 vẫn báo
  `buffers_created` và Δ`upload_ns` của cảnh cuộn (S1) để PM quyết ring chung sau, không có ngưỡng trong WP này.

### 3.3 H-3 Giới hạn `U_PATH`: không tăng; quét ngang khi quét dọc vượt trần: CHỌN

- **Không tăng `U_PATH`** (2.3: chi phí bậc hai là thật; 16 ms là ngân sách đã chốt).
- **Thay đổi** (`graphics/path.rs`, `Path::plan` `:1164-1189`, `Prepared::sweep_activity` `:806-837`):
  1. `sweep_activity(tolerance, axis)` nhận trục (`Y` như nay, `X` mới, cùng thuật toán trên toạ độ `x`).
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

- **Không** thay Oracle 2 (đã độc lập). Thêm công cụ `#[cfg(test)]` `graphics/stroke_deviation.rs` đo **mọi** lưới nét:
  - hình lý tưởng = tổng Minkowski của đường tâm với đĩa bán kính `w/2` (đầu tròn, nối tròn); khoảng cách điểm-đoạn tính
    chính xác cho đoạn thẳng (`f64`); đường cong làm phẳng ở `τ_o` = 0,001 px bằng chia đôi có chứng nhận (chia tới khi
    khoảng cách tới dây cung ≤ `τ_o` theo cận lồi của điểm điều khiển), cộng `τ_o` vào sai số;
  - phủ của lưới = rasterize như `path_ref` (hàm cạnh nguyên trên đỉnh đã snap), tại lưới mẫu dày 1/16 px trong dải
    `|d − w/2| ≤ 2 px`, cộng mẫu X4 và tâm pixel;
  - báo: phủ thừa lớn nhất (mẫu được phủ, `d − w/2` lớn nhất), phủ thiếu lớn nhất (mẫu không phủ, `w/2 − d` lớn nhất), số mẫu
    lệch vượt khoảng an toàn của Oracle 2 (`2τ + τ_o + r + ρ`), và số pixel X4/`Off` có mẫu lệch vượt khoảng.
- **Đối chứng của công cụ**: trên bộ ca b1, công cụ phải tìm lại **đúng** tập `KNOWN_ROUND_STROKE_MISMATCHES` (cùng ca, cùng
  mẫu theo danh tính) và phủ thừa lớn nhất 4,4625 px ở ca 394 (số b1 fix1, tất định). Không tìm lại được ⇒ công cụ sai, không đo.
- **Tập nét UI điển hình** (đăng ký trước, mục 7 D7): bề rộng 1; 1,5; 2; 3; 4 dp × scale 1; 1,25; 1,5; 2 × hình: vòng tròn
  bán kính 4, 8, 16 dp (bốn cubic), chữ nhật bo góc bán kính 2, 4, 8 dp, dấu tích (polyline 3 điểm, góc 90° và 60°), mũi tên
  chevron 30°, biểu đồ 200 điểm (hạt giống 11), đường chữ S Bézier gắt (bán kính cong nhỏ nhất 0,5 dp). 9 hình × 5 × 4 = 180
  lưới, cả `Round/Round` và (đối chứng) `Miter/Butt`.
- **Quy tắc "lộ ra mắt thường"** (đề xuất, PM chốt trước khi đo: Q-F9): mở bước sửa khi trên tập UI có lưới nào phủ thừa
  hoặc phủ thiếu **> 0,25 px**. Lý do: 0,25 px là 5 lần tolerance 0,05 px, cỡ khoảng cách giữa các mẫu X4 chuẩn theo một trục
  (1/4–1/2 px), nên lệch lớn hơn đổi được độ phủ một mẫu ở pixel mép trong mọi pha; mô hình M1 (A.3) dự đoán ≤ 0,211 px khi
  `R` ≥ 1 px nên ngưỡng tách được "đường cong bình thường" khỏi "điểm gãy". Không đạt chỉ dẫn tới **đề xuất** bước sửa (tự làm
  phẳng đường cong trước khi đưa lyon, nối tròn giữa các bước, xử lý nối phía trong), viết ở kế hoạch riêng, không trong WP này.

### 3.5 H-5 Hợp đồng `Err(Budget)` của headless: ghi tài liệu, CHỌN; đổi hành vi: hỏi chủ dự án

- **Hôm nay** (2.4): `headless::run` trả `Error::Budget` ở khung đầu có primitive bị bỏ vì ngân sách (gồm path vượt
  `U_PATH`, lưới vượt trần đỉnh, thiếu `ResourceBudget`), còn cửa sổ bỏ, đếm, present. Hành vi chung cho mọi primitive, có test.
- **Bước của WP này (không đổi hành vi)**: ghi `SDK.md` mục 5 và rustdoc của `headless::run`/`HeadlessRunner::run`: "khung có
  primitive bị bỏ vì ngân sách (`Diagnostics::over_budget` tăng; gồm path quá phức tạp) làm `run` trả `Error::Budget` ở
  khung đó; cửa sổ thì bỏ primitive, đếm và vẫn hiển thị"; sửa comment `headless.rs:1317` cho đúng phạm vi ("như cửa sổ về
  ngân sách công"). Test khẳng định hành vi đã ghi: `headless_stops_at_a_path_over_the_work_cap` (path tô vượt `U_PATH` cả hai
  hướng quét ⇒ `run` trả `Err(Budget)` ở khung 1, `on_frame` không được gọi).
- **Đổi hành vi** (không làm khi chưa có quyết định): (b) cấu hình công khai mới, ví dụ `HeadlessConfig::with_budget_errors`,
  để headless bỏ và đếm như cửa sổ; (c) đổi mặc định. Cả hai là API/hợp đồng công khai: **Q-F2 (chủ dự án)**. Khuyến nghị:
  (a) ngay, (b) nếu chủ dự án muốn headless dùng cho chụp ảnh UI có path lớn; không (c) (phá test và ứng dụng đang dựa vào lỗi).
