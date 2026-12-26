# WP-PATH: vẽ path (tô, nét) trên GPU, tô `Paint`, khớp với MSAA (kế hoạch, BƯỚC 0)

ADR 0015 (QĐ-3, QĐ-4, QĐ-7, QĐ-10, Q11), ADR 0017 (QĐ-8, QĐ-9.2, QĐ-10, QĐ-12), ADR 0019 (Q1, mục 9, 4.2, `LayerShape`),
ADR 0018 mục 3; `ENGINE-FX-PLAN.md` (PM, ngoài repo) dòng WP-PATH (`:134`), đường găng (`:72`), L-DRAW (`:81`), D-1
(`:249`, `:289`); `changes/WP-MSAA.md` (đặc biệt C-13, 3.5, 3.9, mục 8, 9.4); `changes/WP-GRAD.md`, `changes/WP-SHADOW.md`,
`changes/WP-RT1.md` (mẫu cấu trúc, buffer paint, golden, kit đột biến). Nhánh `feat/wp-path-plan` từ `origin/main`
`3acba33`.

**Trạng thái (2026-12-22): b0–b8 đã merge (PR #153, #156, #159, #161, #163, #166, #168, #169, #170; mục 10). b9 (đo,
PR #171) và bộ đo RTX 5060 (PR #203) chưa merge.** Kế hoạch đã được duyệt: chủ dự án duyệt Q-P1 đến Q-P12, Q-P18 và Q-P19 theo khuyến nghị
(2026-12-17, 8.5); PM đã trả lời Q-P13 đến Q-P17 (8.4). Khi viết kế hoạch chưa chạy cargo nào: home1 lúc đó đang dành cho một lượt đo
của repo khác, máy dev không chạy cargo (đề bài). Mọi số cần GPU hay cần chạy Rust ghi "chưa đo: cần home1" và nằm trong
bước b0.

**Nhãn nguồn.** "đếm từ tệp" = đọc tệp trong repo bằng Python cục bộ (lệnh ở phụ lục A). "tính" = số học hoặc mô hình
Python cục bộ (phụ lục A). "suy ra từ mã" = đọc mã, chưa chạy. "ghi trong mã" = số có sẵn trong comment của repo, không
có log kèm. "chưa đo: cần home1" = bước b0. Mọi `tệp:dòng` dưới `crates/macon-engine/src/` đọc ở `3acba33`.

## 0. Quyết định đã có, không đổi trong WP này

- Chủ dự án (ADR 0019 Q1, sửa 8; `ENGINE-FX-PLAN.md:289`): MSAA/PATH đi trước WP-LAYER/WP-BLUR; Beta gồm gradient, bóng,
  MSAA/PATH (ADR 0019 mục 9, `:851`).
- WP-RT1 đã merge (#135, #136). Kế hoạch WP-MSAA đã merge (#137); **mã MSAA chưa viết**. WP-PATH dựa trên **giao diện**
  của kế hoạch đó: `Msaa { Off, X4 }` mặc định `Off` (WP-MSAA 3.1), `PerSamples<T>` và `create_*_pipeline(.., samples)`
  (3.8), `choose_samples` (3.5), `TargetKind::MsaaAttachment` (3.3), luật K13 (3.4), quy tắc bỏ qua `msaa-scissor-leak`
  (3.9), quy tắc ABBA 7.3, câu trả lời PM 9.4 (Q-M4..Q-M12).
- WebGPU Core, không xin thêm feature. Không compute shader ở Beta (ADR 0015 Q11, `0015:674`).
- Không đổi `Cargo.toml`, `Cargo.lock`, `deny.toml`, `rust-toolchain.toml`, `.github`, ADR, shader **có sẵn** trong WP
  này. Shader **mới** (`gpu/path.wgsl`) thuộc bước b3 trở đi, như `paint_rect.wgsl` của WP-GRAD.
- Không thêm phụ thuộc: `lyon_tessellation` đã có trong cây (2.2). Mọi phương án cần crate mới ghi thành câu hỏi (Q-P2).

## 1. Mâu thuẫn và chỗ ADR không nói (nêu, không chặn)

| # | Nguồn | Vấn đề | Cách xử lý trong kế hoạch |
|---|---|---|---|
| C-P1 | `ENGINE-FX-PLAN.md:134` "Golden CPU sẵn có ≤3/255 (với MSAA bật)"; WP-MSAA C-13 | Golden path CPU lấy 4×4 = 16 điểm con, 17 mức phủ (`graphics/golden_cpu.rs:15-17`, `:299`, `:393-432`); MSAA 4x có 5 mức. **Tính** (mô hình nửa mặt phẳng, màu golden, 2.4): 74,7 % pixel mép (16 điểm phủ một phần) lệch > 3/255, trung bình 17,1, p95 46, lớn nhất 71. WP-MSAA đo cùng loại với trắng/nền 0,1: 76,8 %, lớn nhất 76 (khớp số 76 ở 2.4) | Cổng không khả thi như đã ghi. Sửa theo 6.1: so với tham chiếu CPU **cùng 4 vị trí mẫu, cùng lưới** ≤ 3/255; golden 16 điểm giữ làm chuẩn nhìn mắt với ngân sách thống kê tất định (Q-P5, nối Q-M12) |
| C-P2 | `ENGINE-FX-PLAN.md:134` "tắt MSAA thì dung sai riêng" | Không nói dung sai nào. **Tính** (2.4): 1 mẫu so 16 điểm, mọi pixel mép lệch > 3/255, trung bình 65,1, p95 143, lớn nhất 153 | Tham chiếu 1 mẫu tại tâm pixel, ≤ 3/255 (6.1). Không đặt "dung sai riêng" kiểu nới |
| C-P3 | ADR 0019, ADR 0015 | Không ADR nào định nghĩa `Primitive::Path`, `Paint` trên path, hay chính sách lỗi lúc vẽ path. ADR 0019 chỉ nhắc path ở `LayerShape` "về sau" (`0019:121`) và loại clip path khỏi phạm vi (`0019:8`) | Kế hoạch đề xuất API (3.1) theo mẫu `RectPrimitive`; PM/chủ dự án duyệt chữ ký ở Q-P1, Q-P7, Q-P8; không sửa ADR |
| C-P4 | ADR 0015 QĐ-10 (`0015:366`) "samples theo cấu hình MSAA của bộ vẽ"; WP-MSAA 3.5 "cả khung chung một số mẫu"; WP-MSAA mục 8 "cờ lớp có path" | Ba câu không cùng một mô hình. Chế độ "4x chỉ ở pass có path" (3.10) là cách hiểu mới của QĐ-10 | Đề xuất `Msaa::Auto` (cộng thêm, enum `#[non_exhaustive]`), số mẫu theo **pass**; chủ dự án quyết Q-P3 (nối Q-M3); PM gom vào đề xuất sửa chữ ADR (như C-14 của WP-MSAA) |
| C-P5 | ADR 0015 QĐ-3 (`0015:127-136`) | Bảng loại tài nguyên không có buffer đỉnh/chỉ số hay cache lưới CPU. Buffer instance hôm nay cũng không có hàng riêng (đếm bằng `Demand::instance`, `resource/mod.rs:258-273`) | Buffer đỉnh/chỉ số/bản ghi path là byte "instance" của khung (3.6). Cache lưới là bộ nhớ CPU giữ qua khung: xem C-P6 |
| C-P6 | `memory/mod.rs:72` "Cache cần hạn mức phải có hàng riêng"; `CacheKind::ALL: [Self; KIND_COUNT]` công khai (`:35`, `:78`) | Thêm `CacheKind::PathMesh` là cộng thêm với enum `#[non_exhaustive]` (`:60`), nhưng đổi kiểu của hằng công khai `ALL` (`[_; 6]` → `[_; 7]`): phá semver nhỏ | V1: hạn mức nội bộ (3.4), đăng ký `CacheKind::Other` (chỉ ghi nhận). Hàng riêng cần chủ dự án duyệt (Q-P9) |
| C-P7 | `lyon_tessellation-1.0.23/src/stroke.rs:41-48`; `graphics/golden_cpu.rs:15-16` | Nét của lyon là dải tam giác **chồng nhau** ở chỗ tự cắt và nối; golden CPU lấy **hợp** (không đếm hai lần). GPU trộn mỗi tam giác một lần: màu đặc không khác, màu có alpha < 1 bị trộn hai lần ở chỗ chồng (trái ngữ nghĩa SVG "tô một lần") | V1 ghi giới hạn trong tài liệu; tham chiếu CPU mô hình đúng hành vi GPU (đếm bội, 6.4); đo diện tích chồng ở b0. Phương án sửa (stencil, hoặc WP-LAYER) ở Q-P6 |
| C-P8 | `ENGINE-FX-PLAN.md:134` "lưới quá lớn ⇒ `Err` không treo"; `graphics/path.rs:64-69` | Chặn có sẵn không treo, nhưng comment ghi trường hợp xấu nhất khoảng **0,25 s** (65.536 cặp, release, "máy này"; ghi trong mã, không log). ADR không có ngân sách CPU tessellation mỗi khung | b0 đo lại trên home1; nếu trường hợp xấu nhất > một khung thì đề xuất hạ trần (Q-P12). Cache (3.4) để path không đổi không tessellate lại |
| C-P9 | `graphics/path.rs:529-536` (`MIN_RELATIVE_TOLERANCE`) | Ở tolerance cố định 0,05 px, path có cạnh hộp bao > 0,05 × 2^20 ≈ 52.429 px bị **từ chối** (`InvalidPath`), dù toạ độ hợp lệ (≤ 1e6 dp) | Tolerance hiệu lực = `max(TOLERANCE_PX, extent × 2^−20 × 1,01)` (3.3): path rất lớn mịn kém đi chứ không mất |
| C-P10 | `graphics/path.rs:611-639` | `FillRule`, `LineJoin`, `LineCap` công khai nhưng **không** `#[non_exhaustive]`. Thêm biến thể sau Beta là phá API | Q-P10 |
| C-P11 | `ENGINE-FX-PLAN.md:56`, `:134` (WP-PATH sau WP-MSAA) | WP-MSAA mới có kế hoạch. b3 cần tham số `samples` và `PerSamples` (WP-MSAA b2); b5 cần cấu hình công khai (WP-MSAA b6) | Thứ tự ràng buộc ở mục 5; b0–b2 không phụ thuộc mã MSAA |
| C-P12 | CLAUDE.md ("thêm test GPU ⇒ một dòng `GPU_TESTS`") và đề bài (không đổi `.github`) | Không thêm được tệp `tests/*.rs` GPU mới | Test GPU vào module con của `tests/offscreen.rs` (`tests/offscreen/path.rs`, `path_random.rs`), như WP-GRAD G-15 và WP-MSAA C-10 |
| C-P13 | `graphics/path.rs:6`, `:38` ("MSAA ở E5.5", "bước GPU của E5.4") | Tên cũ của bước; `allow(dead_code)` vì renderer chưa gọi | b3 bỏ các `allow(dead_code)` khi renderer gọi; sửa câu tài liệu |
| C-P14 | `display_list.rs:12-14`, `lib.rs:22`, `docs/SDK.md:262`, `:578`, `docs/RELEASE_NOTES.md:112` | Ghi "CHƯA hỗ trợ path" | Sửa ở b3 |
| C-P15 | `ENGINE-FX-PLAN.md:134` cột "Mắt: Không" | Chất lượng mép ở `Off` (răng cưa) và ở 4x (5 mức) là lựa chọn thẩm mỹ, không cổng tự động nào nói "đủ đẹp" | Ảnh golden mới (6.2) nộp cho PM duyệt từng ảnh; chủ dự án quyết mặc định (Q-P3, Q-P4) |

## 2. Hiện trạng thật của mã (`3acba33`)

### 2.1 Bảng hiện trạng

| Hạng mục | Hiện trạng | Nguồn |
|---|---|---|
| `Primitive` | `Rect`, `Text`, `Viewport`, `Clip`, `Segment`; **không có `Path`**; `#[non_exhaustive]` | `display_list.rs:557-571` |
| Chỗ duyệt biến thể | `nested`, `limit_content`, `Drop`, `PartialEq` (tự viết), `has_text`, `loose_skeleton`, `add_list` của bộ vẽ | `display_list.rs:575-582`, `:602-619`, `:645-662`, `:669-713`, `:827-838`, `:898-916`; `gpu/draw.rs:892-1097` |
| API path công khai (CPU) | `PathBuilder` (`move_to`, `line_to`, `quad_to`, `cubic_to`, `close`, `finish`), `Path` (`segment_count`), `FillRule {NonZero, EvenOdd}`, `LineJoin {Miter, Round, Bevel}`, `LineCap {Butt, Round, Square}`, `StrokeStyle` (`#[non_exhaustive]`, `new`, `with_join`, `with_cap`, `with_miter_limit`) | `graphics/path.rs:88-269`, `:273-281`, `:611-697` |
| Lưu `Path` | `Arc<[Segment]>`; `Clone` chỉ tăng đếm; `PartialEq` derive ⇒ so **nội dung** O(số đoạn) (không có lối tắt con trỏ vì `Segment` không `Eq`) | `graphics/path.rs:272-275`, `:74-81` |
| Kiểm khi dựng | toạ độ hữu hạn, `|x| ≤ MAX_PATH_COORD = 1e6` dp, ≤ `MAX_PATH_SEGMENTS = 100_000` đoạn, path rỗng/một điểm ⇒ `Error::InvalidPath` | `graphics/path.rs:33`, `:35`, `:127-142`, `:211-257` |
| Tessellation | `fill_mesh(rule, scale, tolerance)`, `stroke_mesh(style, scale, tolerance)` là `pub(crate)`, **chỉ test gọi** (`cfg_attr(not(test), allow(dead_code))`); ra `Mesh { positions: Vec<[f32; 2]>, indices: Vec<u32> }` ở pixel vật lý | `graphics/path.rs:702-705`, `:809-899` |
| Chặn chi phí | `MIN/MAX_TOLERANCE` 0,01/10 px; `MIN_RELATIVE_TOLERANCE` 2^−20; `MAX_FLATTEN_STEPS` 2^21; `MAX_CROSSING_PAIRS` 2^16 (tô); `MAX_OVERLAP_TESTS` 4·2^20; `MAX_PIXEL_COORD` 1e7; `MAX_MESH_VERTICES` 2^20, `MAX_MESH_INDICES` 6·2^20 (≤ 32 MiB mỗi lưới) | `graphics/path.rs:39-72`, `:529-607`, `:1411-1415` |
| Số thời gian có sẵn | "đa giác sao 1001 cạnh … 1,9 giây ở bản release, 10001 cạnh hơn 60 giây trước khi chạm giới hạn đỉnh. Với 65.536 cặp, trường hợp xấu nhất khoảng 0,25 giây (release, máy này)". Các test `stress_*` in thời gian bằng `eprintln!` | ghi trong mã: `graphics/path.rs:64-67`; test `stress_*` ở `:1666-1987` |
| Golden path | **Ảnh CPU**, không phải ảnh GPU: `tests/golden/cpu/path_{1x,1_25x,1_5x,2x}.png`, 6 ô (sao NonZero, sao EvenOdd, blob Bézier, zigzag miter/butt, zigzag round/round, nét 0,5 dp đầu vuông), tolerance 0,05 px, mực `rgb(0,95; 0,55; 0,1)` trên nền 0,1 | `graphics/golden_cpu.rs:296-390`, `:434-460` |
| Dung sai golden CPU | CPU so CPU: 1/255, cho phép 5 ‰ pixel lệch tới `OUTLIER_LIMIT = 64` (libm khác nhau) | `graphics/golden_cpu.rs:28`, `:104-137`, `:458` |
| Trần cỡ golden CPU | tổng `tests/golden/cpu/` < 100 KiB; hiện **45.424 B** (đếm từ tệp) | `graphics/golden_cpu.rs:482-492` |
| Pipeline GPU | 4 pipeline cảnh tạo sớm + paint/bóng lười; mọi cái `PrimitiveState::default()` (TriangleList, không cull), `MultisampleState::default()`, blend `PREMULTIPLIED_ALPHA_BLENDING` | `gpu/pipeline.rs:9`, `:52-54`, `:127-129`, `:188-190`, `:267-269` |
| Lượt vẽ | `BatchKind {Rect, PaintRect, Shadow, Glyph, ColorGlyph, Viewport}`; gộp lượt liên tiếp cùng loại, cùng scissor | `gpu/batch.rs:12-23`, `:49-76` |
| Buffer | Buffer instance `VERTEX` tạo **mỗi pass mỗi khung** bằng `create_buffer_init`, chia theo `max_buffer_size`; vẽ `draw(0..6, instances)`. **Không có buffer chỉ số, không `draw_indexed`, không ring/arena** (grep `BufferUsages::INDEX`, `draw_indexed`: rỗng) | `gpu/batch.rs:111-150`; `gpu/draw.rs:768-809` |
| Buffer paint (WP-GRAD) | Mỗi lớp một storage buffer chỉ đọc ở fragment, mảng `u32`; dedupe trong lớp; trần `MAX_FRAME_PAINT_STOPS = 65_536` mỗi khung; trần byte lớp `min(max_storage_buffer_binding_size, max_buffer_size)`; hỗ trợ device đọc một lần | `gpu/paint.rs:44`, `:223-264`, `:336-350`; `gpu/draw.rs:1321-1347`; `gpu/paint_rect.wgsl:25`, `:76` (`gradient_color`) |
| Clip | `PixelRect::from_clip`: gốc làm tròn, cỡ `ceil`; scissor đặt mỗi lượt | `gpu/clip.rs:34-45`, `:67-75`; `gpu/draw.rs:826-827` |
| Ngân sách | Một phép nhận chỗ `Accounting::admission` (GPU + CPU, `R`); hình xin `Demand::instance` qua `instance_fits`; bỏ ⇒ `rects_dropped` + `over_budget`; offscreen biến `over_budget` thành `Err` | `resource/mod.rs:258-341`; `gpu/draw.rs:1102-1138`; `offscreen.rs:688-690` |
| Damage | Biên lệnh lá = `quad_box` (floor/ceil + `PAD_PX = 1`), báo qua `record_leaf`; phần rời so `==` | `damage.rs:132`, `:145-161`; `gpu/draw.rs:882-886` |
| MSAA | Chưa có mã; `choose_path` đặt `msaa: false`; luật `msaa ⇒ F` có sẵn | `gpu/draw.rs:439`; `gpu/retained/policy.rs:479` |
| Tài liệu người dùng | "Chưa hỗ trợ … path"; `graphics::path` "chỉ là phần CPU" | `docs/SDK.md:262`, `:578`; `docs/RELEASE_NOTES.md:112` |

### 2.2 lyon và phụ thuộc

| Crate | Phiên bản (`Cargo.lock`) | Giấy phép (Cargo.toml của crate, registry cục bộ) | Có trong cây |
|---|---|---|---|
| `lyon_tessellation` | 1.0.23 (`Cargo.lock:909-916`) | MIT OR Apache-2.0 | có, phụ thuộc trực tiếp (`crates/macon-engine/Cargo.toml:24`, `lyon_tessellation = "1"`) |
| `lyon_path` | 1.0.19 (`:899-905`) | MIT OR Apache-2.0 | có (gián tiếp) |
| `lyon_geom` | 1.0.20 (`:888-895`) | MIT OR Apache-2.0 | có (gián tiếp) |
| `float_next_after` | 1.0.0 | MIT | có (gián tiếp) |
| `euclid`, `arrayvec`, `num-traits` | 0.22.14, 0.7.x, 0.2.19 | MIT OR Apache-2.0 | có (gián tiếp) |
| `lyon_algorithms` (có `walk_along_path`, `RepeatedPattern`: dựng nét đứt) | 1.0.22 | MIT OR Apache-2.0 | **không** trong `Cargo.lock`; chỉ có trong cache registry cục bộ |

- `deny.toml:9-12` cho phép MIT và Apache-2.0: mọi crate lyon đang dùng đã qua `cargo deny` của CI.
- Đã dùng: chỉ `graphics/path.rs` (biên dịch vào bản phát hành, kể cả wasm32, nhưng renderer chưa gọi) và
  `graphics/golden_cpu.rs` (test). Không kiểu lyon nào lộ ra API công khai (test `public_api_does_not_mention_lyon`,
  `graphics/path.rs:1355-1366`; `check_boundaries.py`).
- **V1 không cần phụ thuộc mới.** Nét đứt bằng `lyon_algorithms` là phụ thuộc mới (sửa `Cargo.toml`, `Cargo.lock`, kiểm
  `deny.toml`): chủ dự án duyệt (Q-P2). Phương án không phụ thuộc: tự cắt nét đứt trên đường đã làm phẳng của
  `lyon_path` (re-export `lyon_tessellation::path`, `lyon_tessellation-1.0.23/src/lib.rs:192`).
- Tolerance mặc định của lyon là 0,1 (`lyon_tessellation-1.0.23/src/lib.rs:367`); golden CPU dùng 0,05
  (`graphics/golden_cpu.rs:358`).

### 2.3 Golden `path_*` hiện có (đếm từ tệp, phụ lục A.1)

| Tệp | Cỡ (px) | Pixel nền | Pixel mực | Pixel mép (khác cả hai) | Byte |
|---|---|---:|---:|---:|---:|
| `path_1x.png` | 120 × 80 | 7.464 | 1.463 | 673 (7,01 %) | 2.354 |
| `path_1_25x.png` | 150 × 100 | 11.731 | 2.368 | 901 (6,01 %) | 2.950 |
| `path_1_5x.png` | 180 × 120 | 17.001 | 3.504 | 1.095 (5,07 %) | 3.613 |
| `path_2x.png` | 240 × 160 | 30.519 | 6.494 | 1.387 (3,61 %) | 4.779 |

Đây là ảnh CPU (lưới tam giác của lyon, phủ 16 điểm con). Chưa có đường vẽ GPU nào để so với chúng.

### 2.4 Số tính: mép theo số mẫu (Python cục bộ, phụ lục A.2)

Mô hình: 200.000 pixel bị một cạnh thẳng ngẫu nhiên cắt qua (góc đều, vị trí đều trên khoảng cắt pixel), seed
`0x5eed9a7e`. Phủ theo: lưới 4×4 (như golden CPU), 4 vị trí chuẩn đơn vị 1/16 px `(6,2) (14,6) (2,10) (10,14)` (như
WP-MSAA 6.3), 1 mẫu ở tâm, và diện tích chính xác (cắt đa giác). Hợp lên nền tuyến tính, mã hoá sRGB 8 bit; lệch là
kênh lớn nhất, đơn vị 1/255.

| So | Màu | Tập pixel | > 3/255 | Trung bình | p95 | Lớn nhất |
|---|---|---|---:|---:|---:|---:|
| 4 mẫu so 16 điểm | trắng / 0,1 | 16 điểm phủ một phần (149.799) | 74,7 % | 18,30 | 50 | **76** |
| 1 mẫu so 16 điểm | trắng / 0,1 | 16 điểm phủ một phần | 100 % | 69,39 | 152 | 162 |
| 4 mẫu so 16 điểm | mực golden / 0,1 | 16 điểm phủ một phần (149.799) | **74,7 %** | 17,09 | 46 | 71 |
| 1 mẫu so 16 điểm | mực golden / 0,1 | 16 điểm phủ một phần | **100 %** | 65,14 | 143 | 153 |
| 4 mẫu so diện tích | mực golden / 0,1 | mọi pixel bị cắt (200.000) | 77,5 % | 16,48 | 54 | 91 |
| 1 mẫu so diện tích | mực golden / 0,1 | mọi pixel bị cắt | 85,8 % | 51,01 | 141 | 153 |
| 16 điểm so diện tích | mực golden / 0,1 | mọi pixel bị cắt | 49,1 % | 5,89 | 20 | 71 |
| **GPU 4 mẫu (lưu sRGB 8 bit mỗi mẫu, resolve tuyến tính) so tham chiếu 4 mẫu số thực** | mực golden / 0,1 | mọi pixel bị cắt | 0 % | 0,17 | 1 | **1** |
| như trên | trắng / 0,1 | mọi pixel bị cắt | 0 % | 0,00 | 0 | 0 |
| như trên | 200.000 ca màu, alpha, nền, số mẫu phủ ngẫu nhiên (seed 7) | — | 0 % | — | — | **1** (177.555 ca lệch 0, 22.445 ca lệch 1) |

- Hàng 1 khớp WP-MSAA C-13 ở số lớn nhất (76). Tỉ lệ 74,7 % so với 76,8 % của WP-MSAA khác vì bộ sinh khác (WP-MSAA
  dùng mô hình riêng của nó; bảng này dùng đúng script ở phụ lục A.2).
- Hai hàng cuối là cơ sở của cổng mới (6.1): khi tham chiếu dùng **cùng 4 vị trí**, chỉ còn sai số lượng tử 8 bit mỗi mẫu
  (≤ 1/255 trong mô hình). GPU thật còn sai số làm tròn của resolve: WP-MSAA 2.4 đo 187 ở phủ 2/4 trắng/đen, mô hình làm
  tròn đúng cho 188. Vậy kỳ vọng ≤ 2/255; cổng giữ **3/255** như mọi golden (không nới, không siết quá số đã có bằng chứng).
- 1 mẫu: mỗi pixel là mực hoặc nền, nên so với tham chiếu 1 mẫu thì chỉ lệch ở pixel có mẫu không chắc (3.14, 6.1).

### 2.5 Điều chưa có số (chưa đo: cần home1)

Thời gian tessellation theo số đoạn, số đỉnh/chỉ số mỗi đoạn của lyon (tô, nét, các kiểu nối), trường hợp xấu nhất ở các
trần, `size_of` của kiểu mới, diện tích chồng của nét, độ chính xác điểm con (snap đỉnh) của llvmpipe/WARP: tất cả ở b0.

## 3. Thiết kế

### 3.1 API công khai (đề xuất; chủ dự án duyệt Q-P1, Q-P7, Q-P8)

```rust
// graphics/path.rs (cạnh FillRule, StrokeStyle; không kiểu lyon)
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum PathStyle { Fill(FillRule), Stroke(StrokeStyle) }

// display_list.rs
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct PathPrimitive {
    pub path: Path,                 // dp; Arc bên trong, clone không cấp phát
    pub style: PathStyle,
    pub color: Color,               // màu tô; khi có `paint` là màu lùi (như `RectPrimitive::fill`)
    pub paint: Option<Arc<Paint>>,  // gradient; toạ độ cùng hệ với `path` (trước `offset`)
    pub offset: Point,              // dịch (dp), áp sau tessellation
}
impl PathPrimitive {
    pub fn fill(path: Path, rule: FillRule, color: Color) -> Self;
    pub fn stroke(path: Path, style: StrokeStyle, color: Color) -> Self;
    #[must_use] pub fn with_paint(self, paint: impl Into<Paint>) -> Self;  // Solid(c) ⇒ color = c, paint = None
    #[must_use] pub fn with_offset(self, offset: Point) -> Self;
}
// Primitive::Path(PathPrimitive); DisplayList::push_path(&mut self, path: PathPrimitive)
```

- `size_of` (tính, padding căn 8): `Path` 24 (con trỏ béo `Arc<[_]>` 16 + `PathId` 8) + `PathStyle` ≈ 16 + `Color` 16 +
  `Option<Arc<Paint>>` 8 + `Point` 8 ≈ 72 B < 112 B của `Primitive` hiện tại (`docs/research/odo-ram-before.md:11`, do `TextPrimitive` 112).
  Dự kiến `Primitive` không phình. **Chưa đo: cần home1** (b0, snippet ĐO-RAM).
- `offset` có mặt vì display list không có biến đổi (ADR 0019 `:8` loại transform). Không có nó, cuộn một biểu đồ là đổi
  mọi điểm, tức một `Path` mới mỗi khung và cache (3.4) luôn trượt. Với nó, path đứng yên trong hệ của mình, chỉ
  `offset` đổi. Câu hỏi Q-P7.
- `paint` theo hệ của path (dịch cùng `offset`), để gradient không "trôi" khi cuộn. Với `RectPrimitive` (không có
  `offset`) quy tắc "cùng hệ với hình học" vẫn là một (Q-P8).
- `Path` thêm trường riêng `id: PathId` (`u64`), cấp ở `PathBuilder::finish` từ một `AtomicU64` của tiến trình, **không bao giờ
  cấp lại**; `clone` giữ nguyên `id`. `Path` bất biến sau `finish`, nên cùng `id` ⇒ cùng nội dung. Dùng làm khoá cache (3.4).
- `PartialEq` của `Path` viết tay: cùng `id` ⇒ bằng nhau, khác `id` thì so nội dung (không so `id`). Đúng vì `Path` chỉ dựng
  qua `finish`, mọi toạ độ hữu hạn (`graphics/path.rs:132-139`), nên không có NaN làm "cùng path mà khác nhau".
- `Primitive` không đổi gì khác; `nested()` của `Path` là `None` (lệnh lá); `Drop`, `==`, `has_text`, `loose_skeleton`
  thêm một nhánh.

### 3.2 Phạm vi V1

| Có trong V1 | KHÔNG có trong V1 (lý do) |
|---|---|
| Tô `NonZero`/`EvenOdd`, đường con mở được đóng ngầm (`graphics/path.rs:316`) | Nét đứt (dash): lyon_tessellation không có; cần crate mới hoặc tự viết (Q-P1, Q-P2) |
| Nét: độ rộng, `Butt/Round/Square`, `Miter/Round/Bevel`, miter limit (đúng `StrokeStyle` sẵn có) | Nét căn trong/ngoài, nét không đổi độ dày khi scale (hairline cố định 1 px): chưa có yêu cầu |
| Màu đặc có alpha; gradient tuyến tính/xuyên tâm qua buffer paint | Bóng cho path, blur, clip theo path (`ClipShape::Path`), path làm `LayerShape`: thuộc WP-LAYER/WP-BLUR (mục 9) |
| `offset` (dịch) | Biến đổi affine (xoay, co giãn): ADR 0019 loại transform |
| Răng cưa ở `Off`, 4 mẫu ở `X4`/`Auto` | Phủ giải tích ở `Off` (3.10) |
| Nét mảnh hơn 1 px vẽ đúng hình học (có thể đứt ở `Off`) | Kẹp độ rộng tối thiểu |
| Màu có alpha trên nét chồng: trộn nhiều lần (C-P7, ghi tài liệu) | "Tô một lần" bằng stencil (Q-P6) |

### 3.3 Tessellation và tolerance

- Một chỗ gọi: `gpu/path.rs` (mới) gọi `Path::fill_mesh`/`stroke_mesh` có sẵn. Không viết lại chặn chi phí: mọi `Err` của
  chúng giữ nghĩa (`Budget` cho lưới/công quá lớn, `InvalidPath` cho dữ liệu sai ở scale này).
- `TOLERANCE_PX = 0,05` px vật lý, **cùng hằng với golden CPU** (`graphics/golden_cpu.rs:358`), để ảnh GPU so được với
  lưới của golden. b0 đo số đỉnh và thời gian ở 0,05 và 0,1; đổi sang 0,1 chỉ khi b0 cho thấy vượt ngân sách mục 7, và khi
  đó phải sinh lại `path_*` (PM duyệt từng ảnh).
- Tolerance hiệu lực = `max(TOLERANCE_PX, extent_px × 2^−20 × 1,01)`, kẹp `MAX_TOLERANCE` (C-P9). `extent_px` có sẵn
  trong `Prepared` (`graphics/path.rs:360-366`); thêm một hàm `pub(crate)` trả hộp bao pixel mà không dựng path lyon.
  Ngoài miền (cạnh > 10 × 2^20 / 1,01 ≈ 1,04e7 px, chỉ khi toạ độ gần `MAX_PIXEL_COORD`): vẫn `InvalidPath`, đếm (3.15).
- Tolerance theo **pixel vật lý**, nên không phụ thuộc DPI; scale (dp → px) đổi lưới, nên scale nằm trong khoá cache.
- Cull trước tessellation: hộp bao điểm điều khiển (bao cả Bézier), nét nở thêm `w/2 × max(miter_limit, √2)` (đủ cho
  miter, đầu vuông, nối tròn), cộng `offset`, giao scissor của lệnh. Rỗng ⇒ không tessellate, không instance, không đếm
  (như culling bóng, `gpu/draw.rs:1210-1212`, `gpu/shadow.rs:341-353`). `w` là độ rộng nét pixel do **cùng một hàm** với
  tessellation tính và kiểm (`stroke_pixel_width`, tích `f32`, b2 fix3): kiểu hay độ rộng mà tessellation từ chối
  (`InvalidPath`) không bao giờ bị cull.

### 3.4 Cache lưới (CPU, qua khung)

- **Khoá** `PathKey`: `PathId` của `Path` (3.1), bit của kiểu (`FillRule` hoặc độ rộng, nối, đầu, miter limit), bit của
  `scale`, bit của tolerance hiệu lực. Hai path cùng nội dung dựng hai lần có hai `id`, **không** gộp (như khoá dedupe G-18
  của WP-GRAD).
- **Cache không giữ `Path`.** Bản trước khoá theo con trỏ `Arc` và giữ một `clone` để con trỏ không bị tái dùng. Như vậy cache
  giữ sống cả dữ liệu path mà trần không đếm: 8 MiB / 64 B = 131.072 mục lỗi, mỗi mục có thể giữ một path tới 100.000 đoạn
  (≈ 2,7 MiB với `Segment` 28 B), dù ứng dụng đã bỏ chúng (tính). `Weak` **không** cứu được: với `Arc<[_]>`, dữ liệu nằm ngay
  trong khối cấp phát của `Arc`, và một `Weak` đủ giữ cả khối đó. Khoá bằng số không cấp lại thì không cần giữ gì.
- **Kiểm "địa chỉ bị tái dùng" một cách tất định.** Thả một `Path` rồi dựng `Path` khác không bảo đảm bộ cấp phát trả lại cùng địa
  chỉ; nếu địa chỉ khác nhau thì khoá đúng lẫn khoá theo địa chỉ đều trượt, test xanh mà không kiểm gì. b2 thêm móc `#[cfg(test)]` trong
  `gpu/path.rs`: `cache_address(&Path) -> usize` trả địa chỉ giả đã đăng ký cho `PathId` đó (bảng `thread_local!`), không có thì trả
  `Arc::as_ptr`. Mã sản phẩm không gọi móc này; chỉ bản vá PA-33 gọi. `a_new_path_never_hits_a_dead_paths_entry`:
  1. dựng P1, đăng ký địa chỉ giả `X`, tra cache (trượt, có mục), rồi thả P1;
  2. dựng P2 có hình khác, đăng ký cùng `X`; khẳng định tiền đề `P1.id != P2.id` và hai `cache_address` bằng nhau (thiếu thì test đỏ,
     không qua rỗng);
  3. tra P2 với cùng kiểu, scale, tolerance: đòi `path_cache_misses` tăng đúng 1, `path_cache_hits` không tăng, và hộp bao lưới là của P2.

  Với PA-33 khoá thành `PathId(cache_address(path) as u64)`: bước 3 trúng mục của P1 nên đỏ. b2 chạy tay đột biến này một lần (test
  phải đỏ ở bước 3, log ghi mục 10) trước khi coi test là oracle; b8 chạy lại trong kit bằng `cargo test --lib`.
- **Giá trị**, một trong ba:
  - *lưới*: `Mesh` ở pixel vật lý với `offset = 0`, hộp bao lưới;
  - *lỗi*: loại `Err`. Cùng khoá ⇒ cùng kết quả (tessellation tất định theo `Path`, kiểu, scale, tolerance), nên dùng lại
    không đổi ảnh, và path lỗi ở trần (C-P8, khoảng 0,25 s) không tốn lại công mỗi khung. Bộ đếm (3.15) vẫn cộng mỗi khung;
  - *cỡ*: chỉ `(V, I)`, cho lưới đã dựng mà bị từ chối chỗ (3.5). Khung sau xin chỗ bằng `(V, I)` **trước** khi tessellate:
    vẫn không vừa thì bỏ luôn, không tốn công. Thiếu chỗ đứng trước thiếu công (b2 fix3): công đã biết mà không vừa ngân sách
    khung thì chỉ **kiểm** chỗ (`FrameRoom::fits`, không ghi nhận); không có chỗ ⇒ bỏ (`Refused`, không vào lịch sử hoãn), có
    chỗ ⇒ hoãn mà không giữ chỗ. Áp cho cả lưới **đã nằm trong cache**: khung nào mà mọi lần dùng nó đều bị từ chối
    chỗ thì cuối khung nó đổi thành mục cỡ, để lưới không vẽ được không bị ghim. Lưới **mới** dựng mà bị từ chối chỗ chỉ giữ payload
    tới cuối khung (để lần dùng sau trong cùng khung nhận chỗ không phải tessellate lại) khi tổng byte các lưới như vậy của khung còn
    ≤ `REFUSED_HOLD_BYTES` = 1 MiB; vượt thì thành mục cỡ ngay (b2 fix1). Cận 1 MiB chỉ chặn **payload** của lưới mới bị từ chối
    còn giữ tới cuối khung; metadata vẫn tăng theo số khoá bị từ chối: mỗi khoá để lại một mục (lưới giữ hay mục cỡ), mỗi mục
    hạch toán ít nhất `PATH_ENTRY_BYTES` = 256 B, và mục ghim theo tập đang dùng như mọi mục khác (b2 fix2, sửa câu cũ "bộ nhớ trong
    khung không tăng theo số khoá bị từ chối").

  Hoãn vì hết ngân sách khung **không** phải là lỗi và không bao giờ vào cache. Mỗi mục kèm khung dùng gần nhất (số thứ tự
  khung, không đồng hồ: web không cần `Instant`).
- **Byte tính vào trần** = `8·capacity(positions) + 4·capacity(indices) + PATH_ENTRY_BYTES` (`shrink_to_fit` trước khi lưu;
  `Vec` lớn dần có thể dư tới gần gấp đôi). `PATH_ENTRY_BYTES` ≥ `size_of` của khoá, giá trị và nút LRU, b2 chốt; mục lỗi và mục
  cỡ tính đúng số đó. Vậy trần bao cả payload lẫn metadata; dữ liệu `Path` thuộc về display list, không thuộc cache.
- **Trần 8 MiB áp cho byte hạch toán theo mục, không cho dung lượng của bảng băm** (b2 fix2). `remove` và `retain` của `HashMap`
  giữ vùng cấp phát, nên sau một khung có tập ghim lớn rồi khung rỗng, byte hạch toán về 0 mà bảng mục và bảng hoãn vẫn giữ ô của
  khung lớn. Chính sách thu nhỏ: cuối mỗi `end_frame` và khi chuyển sang `Low`, bảng nào (mục, hoãn) còn ít hơn 1/4 dung lượng
  (so `4 × số mục < dung lượng`, không chia nguyên trước: dung lượng sau `remove` có thể không chia hết cho 4, b2 fix3) mà
  dung lượng lớn hơn `TABLE_SHRINK_MIN` = 64 mục thì `shrink_to_fit`. Hậu điều kiện: dung lượng mỗi bảng ≤ `max(64, 4 × số mục)`.
  Ngưỡng 1/4 để bảng dao động quanh một cỡ không cấp phát lại mỗi khung. `Hidden` vẫn thay cả hai bảng bằng bảng mới.
- **Tập đang dùng được ghim.** Mục dùng ở khung gần nhất (kể cả mục lỗi, mục cỡ) không bị thu hồi. LRU chỉ thu hồi mục
  **không** dùng ở khung đó, chạy cuối khung, tới khi tổng ≤ `PATH_CACHE_BYTES` = 8 MiB (đề xuất, chưa đo; b0 đo cảnh mẫu).
  Lưới lớn hơn 8 MiB cũng được giữ chừng nào còn được vẽ. Vậy cache ≤ `max(PATH_CACHE_BYTES, B_dùng)`, với `B_dùng` =
  **byte thực được hạch toán** của mọi mục ghim theo công thức ở gạch đầu dòng trên (mục lỗi, mục cỡ góp đúng `PATH_ENTRY_BYTES`).
  Đây là đổi so với bản trước (trần cứng 8 MiB): Q-P19. Không có ghim thì cam kết hội tụ của 3.5 **sai**. Khi E-D3b có đường P,
  path thấy được nhưng nằm ngoài vùng hỏng vẫn tính là đang dùng.
- **`B_dùng` không bị chặn bởi byte path của khung.** Chỉ phần *độ dài* lưới bị chặn: mọi lưới được ghim đã được nhận chỗ, nên
  `8V + 4I ≤ 12V + 4I + 32` (3.5), tổng ≤ `max_cpu_bytes`. Ba phần nằm ngoài cận đó:
  - capacity dư: `shrink_to_fit` không hứa `capacity == len`, nên tính theo capacity thật, không theo `V`, `I`;
  - metadata của mục có lưới: với `PATH_ENTRY_BYTES` = 64 (giả định, b2 chốt), lưới `V ≤ 7` đã tốn cache nhiều hơn byte khung (một
    tam giác: 100 B so với 80 B);
  - mục lỗi và mục cỡ: 0 byte được nhận chỗ. Khung có 200.000 path lỗi khác nhau ghim 12,21 MiB, trên trần 8 MiB, mà byte path
    của khung là 0 (tính, A.10; cùng giả định 64 B). Phần này tỉ lệ với số khoá khác nhau trong list, thứ ứng dụng đã phải giữ.

  Test (b2, trần đặt bằng `10 × PATH_ENTRY_BYTES`): `pinned_error_and_size_entries_are_charged` (tập ghim chỉ gồm 100 mục lỗi, rồi chỉ
  gồm 100 mục cỡ vì ngân sách instance = 0: byte nhận chỗ = 0, `path_cache_bytes` = `100 × PATH_ENTRY_BYTES` ở mọi khung còn vẽ chúng,
  không mục nào bị thu hồi; khung rỗng kế tiếp ⇒ ≤ trần), `a_cached_mesh_refused_for_a_frame_keeps_only_its_size`.
- **Áp lực bộ nhớ.** `CacheKind::Other` có hạn mức **vô hạn** (`memory/mod.rs:71-72`, `:121`), nên "hạn mức hạ" (chữ của bản
  trước) không bao giờ xảy ra. b2 đọc mức áp lực: khi **chuyển sang** `Low` thì thu hồi mọi mục ngoài tập đang dùng; khi chuyển
  sang `Hidden` thì xoá hết, một lần mỗi lần chuyển, không phải mỗi khung. Xoá hết là trả cả vùng cấp phát của bảng mục và bảng hoãn,
  và bỏ lịch sử hoãn: sau đó path từng bị hoãn lại đợi đủ `DEFER_MAX` khung như path mới (b2 fix1). Đăng ký như `gpu/retained.rs:113` với
  `CacheKind::Other` (C-P6, Q-P9).
- Không tính cache vào `ResourceBudget::max_cpu_bytes`: trần đó hôm nay chỉ nhìn instance của khung
  (`resource/mod.rs:329-341`). Đây là điều ADR 0015 không nói (C-P5); hỏi PM ở Q-P14.

### 3.5 Ngân sách đỉnh/chỉ số và lỗi

- Mỗi lưới vẫn chịu `MAX_MESH_VERTICES`/`MAX_MESH_INDICES` (≤ 32 MiB) có sẵn.
- Byte của path trong khung = `12·V + 4·I + 32` (3.6) cộng byte paint mới (nếu có). Xin chỗ **trước khi** ghi, qua
  `instance_fits` (một phép nhận chỗ, có thể thả `R` theo E-D3). `PathCache::draw` nhận chỗ qua trait `FrameRoom` (b2 fix3):
  `admit` xin và ghi nhận, `fits` chỉ kiểm (cho mục cỡ bị hoãn vì thiếu công); b3 cài cả hai trên phép nhận chỗ của lớp. `LayerBuild::used()`/`BuiltLayer::used()` cộng byte path.
- Trần thiết bị: tổng byte đỉnh, hay tổng byte chỉ số, của **một lớp** vượt `max_buffer_size` ⇒ path làm vượt bị bỏ
  (đếm `paths_dropped`, góp `drop_mark`, không `over_budget`: giới hạn device, tất định theo list). Mặc định WebGPU
  256 MiB; hiếm.
- **Ngân sách công tessellation cộng dồn mỗi khung.** Phép nhận chỗ chỉ nhìn byte (V, I), và ngưỡng 16 ms ở mục 7 chỉ áp
  cho **một** path; chưa có gì chặn tổng công khi nhiều path trượt cache trong cùng khung (danh sách mới, đổi scale, cache
  bị xoá vì áp lực bộ nhớ). Quy tắc:
  - **Đơn vị công tất định**, không đo giờ (ảnh và bộ đếm phải tất định; web không có `Instant`): mỗi path trượt cache tốn
    `u = w_0 + w_n × n + w_s × steps + w_p × pairs + w_t × tests`. `w_0` là phí nền của mọi lần trượt; `n` = số đoạn (đổi toạ độ,
    sắp xếp); `steps` (ước lượng làm phẳng, cộng phần nét), `pairs` (cặp chồng khi tô), `tests` (phép so hộp bao lúc đếm cặp)
    là các số `graphics/path.rs` tính **trước khi gọi lyon** (`Prepared::steps`, `:512-517`; `overlapping_pairs`, `:553-606`;
    `stroke_extra_steps`, `:904`). Trọng số nguyên chốt ở b0 từ µs/đơn vị đo trên home1. Mọi phép nhân, cộng đều bão hoà. Path
    lỗi (`Err`) cũng tốn `u` của phần đã chạy. Tách theo lúc tiêu: `u = u_kiểm + u_lyon`, `u_kiểm = w_0 + w_n × n + w_t × tests`
    (tiêu trong lúc kiểm trước), `u_lyon = w_s × steps + w_p × pairs` (chưa tiêu, chỉ biết sau kiểm trước). Nét không đếm cặp nên
    `tests = pairs = 0`. Mỗi đơn vị vào `used` đúng một lần.
  - **Phần kiểm trước cũng phải bị chặn.** Đếm cặp là O(n²) và tự nó chỉ dừng ở `MAX_OVERLAP_TESTS` = 4.194.304 phép so, "vài
    chục ms" theo comment của mã (`path.rs:70-72`): đã vượt cả ngân sách 4 ms **trước khi** biết `u`. Tính: 2.896 cạnh nằm ngang
    xếp chồng cho 4.191.960 phép so mà gần như không có cặp nào. Hôm nay `tests` là biến cục bộ, hàm không trả ra. b2 truyền một
    đồng hồ công vào `overlapping_pairs`: hết phần còn lại của khung thì dừng và trả "hoãn" (khác `Err(Budget)`, không vào cache).
  - **Ngân sách** `FRAME_TESSELLATION_UNITS` (đề xuất: tương đương 4 ms release trên home1; chốt ở b0, mục 7).
    `used` = công đã tiêu trong khung (mọi lớp, cả nội dung viewport). Với mỗi path trượt cache, theo thứ tự:
    1. `used > 0` và `used + w_0 + w_n × n > ngân sách` ⇒ **hoãn** ngay, O(1), không chạm vào đoạn nào;
    2. chạy kiểm trước, mỗi đơn vị của `u_kiểm` cộng vào `used` **khi nó xảy ra**; đơn vị kế tiếp sẽ làm `used` vượt ngân sách ⇒
       dừng, **hoãn** (phần đã chạy vẫn tính);
    3. biết `u_lyon`: `used + u_lyon > ngân sách` ⇒ **hoãn**; không thì cộng `u_lyon` vào `used` rồi gọi lyon. Chỉ so `u_lyon`, vì
       `u_kiểm` đã nằm trong `used`. Bản trước so cả `u`, tức tính `u_kiểm` hai lần và hoãn oan. Tính (A.9): path A tốn 400, path B
       có `u_kiểm = 300`, `u_lyon = 300`, ngân sách 1.000 ⇒ B vừa khít (`used` = 1.000), quy tắc cũ lại hoãn B và đòi ngân sách 1.300.

    Path trượt **đầu tiên** của khung bỏ qua cả ba phép chặn (bảo đảm tiến triển). Thêm một ngoại lệ chống bỏ đói: path đã bị hoãn
    `DEFER_MAX = 4` khung liền cũng được chạy, tối đa **một** path như vậy mỗi khung, path cũ nhất trước. Thiếu nó thì danh sách
    đổi mỗi khung (một path mới, lớn, đứng trước path B) làm B không bao giờ được vẽ, vì path mới luôn là "đầu tiên".
  - **Đây là mô hình công, không phải đồng hồ.** Cận của một khung là `≤ ngân sách + công của tối đa hai path đơn lẻ` **tính bằng
    đơn vị** (I-P9). Trọng số khớp trên home1 nên con số ms chỉ là phép đo ở b0/b9, không phải cận trên cho máy khác, và lyon không
    ngắt giữa chừng được: một path ở trần vẫn giữ luồng tới khi xong (C-P8, Q-P12). Ngân sách cũng không chặn công chép lưới từ
    cache (O(V + I) mỗi khung) hay chi phí tô trên GPU.
  - **Path bị hoãn**: không vẽ ở khung này, `paths_deferred += 1`, `record_leaf(None)` và `drop_mark` (khung coi như có
    primitive bị bỏ: damage toàn khung kế tiếp, `R` Cũ, như hàng "bỏ" của 3.12). Không cộng `over_budget`, không
    `paths_dropped`.
  - **Hội tụ**: mọi path có kết quả sau tối đa `N` khung, `N` = số path trượt cache ở khung đầu (gồm mục cỡ nay đã vừa chỗ), **với
    điều kiện** suốt `N` khung đó:
    1. list (gồm kiểu, `offset`, clip), scale và cỡ đích không đổi: đổi scale hay kiểu là đổi `PathKey`, đổi cỡ đích làm path đang bị
       cull thành thấy được;
    2. cửa sổ không chuyển sang `Hidden` (chuyển là xoá cache, 3.4);
    3. không path nào bị từ chối chỗ (ngân sách instance và `max_buffer_size` đủ cho cả list).

    Chứng minh: theo 1 và 2, kết quả của mọi path trong list được ghim nên không mất; theo 3, không có mục cỡ mới và không lưới nào đổi
    thành mục cỡ, nên không path nào trượt lại; mỗi khung có path trượt thì path trượt đầu tiên chạy xong và thành một mục (lưới hoặc
    lỗi). Vậy số path trượt giảm ít nhất 1 mỗi khung. Mất một điều kiện thì đếm lại từ khung kế tiếp với `N` mới. Phản ví dụ (A.11):
    bốn path đổi scale ở khung 3 ⇒ đủ ở khung 6, không phải 4; list có path bị từ chối chỗ ⇒ 3 khung dù `N` = 2, vì path đứng trước
    vừa có lưới lấy chỗ của path giữa và nhả chỗ cho một mục cỡ phía sau. Bản trước không ghim nên **sai**. Mô phỏng (A.8), trần 8 MiB, mỗi path vượt ngân sách khung:

    | Danh sách | Bản trước, 1.000 khung | Có ghim |
    |---|---|---|
    | `[A 9 MiB, B nhỏ]` | 0 khung đủ, B không bao giờ hiện | đủ từ khung 2, cache 9 MiB |
    | ba lưới 5 MiB | 0 khung đủ, path thứ ba không bao giờ hiện | đủ từ khung 3, cache 15 MiB |
    | mười lưới 1 MiB | 0 khung đủ, path thứ mười không bao giờ hiện | đủ từ khung 10, cache 10 MiB |
    | tám lưới 1 MiB (vừa trần) | đủ từ khung 8 | đủ từ khung 8 |

  - **Redraw tự xin phải dừng** (bảo đảm riêng, **không** cần điều kiện nào của phần hội tụ). Một *đợt tự xin* bắt đầu ở khung
    không do bộ vẽ tự xin (ứng dụng xin, đổi scale, đổi cỡ) và gồm các khung tự xin liền sau. Trong một đợt, một *chuỗi redraw* bắt
    đầu ở khung đầu đợt, hoặc ở khung tự xin có **tập khoá path khác khung trước** (list đổi: mất điều kiện 1 của hội tụ, đếm lại
    với `N` mới), tối đa `MAX_CHAIN_RESTARTS` = 4 lần mỗi đợt. Bộ vẽ chỉ xin khung tiếp khi khung này có path hoãn **và** số khung
    đã tự xin trong chuỗi còn nhỏ hơn số path hoãn ở khung đầu chuỗi. Vậy số khung tự xin của **mỗi chuỗi** ≤ số path hoãn ở khung
    đầu chuỗi đó, mỗi đợt có ≤ `1 + MAX_CHAIN_RESTARTS` chuỗi, nên mỗi đợt dừng kể cả khi mỗi khung là các `Path` mới; số đợt thì
    do bên ngoài quyết. Tập khoá là multiset `PathKey` đã tới `draw_screened` trong khung, so bằng dấu cộng vòng của băm cố định
    (không phụ thuộc thứ tự; path bị cull không vào). Đủ điều kiện hội tụ (kể cả khi list đổi ở khung tự xin rồi giữ nguyên, trừ
    ngoại lệ ngay dưới) thì chuỗi vẽ xong trước khi chạm van. **Ngoại lệ:** cam kết hội tụ cho list vừa đổi chỉ áp khi chưa hết
    `MAX_CHAIN_RESTARTS` lần mở lại trong đợt; ứng dụng đổi list liên tục sau lần mở thứ 4 thì lần đổi kế tiếp không mở chuỗi
    mới, van có thể thôi xin ngay ở khung đầu của list mới (vd. chuỗi đang chạy bắt đầu với 1 path hoãn và đã xin 1 khung), và
    phần path hoãn còn lại chờ khung do ứng dụng tự yêu cầu; khung đó mở đợt mới nên list giữ nguyên lại được tự xin tới hội tụ.
    Trần này giữ có chủ ý: nó là cận trên bảo đảm đợt tự xin luôn dừng khi ứng dụng liên tục tạo `Path` mới (b3 fix3, mục 10).
    Thiếu điều kiện thì van có thể chạm: dừng xin, ảnh thiếu path, `paths_deferred` còn lớn hơn 0 nên ứng dụng thấy được. Cận
    số lần mở lại là hằng chứ không phải cận tổng số khung tự xin: một chuỗi hợp lệ cần tới `N` khung với `N` không bị chặn
    bởi hằng nào, nên cận tổng bằng hằng sẽ phá cam kết hội tụ (b3 fix2, mục 10).
  - **Ai xin khung kế tiếp**: hôm nay bộ vẽ không tự xin khung; yêu cầu redraw đi từ lệnh của ứng dụng
    (`headless.rs:1242-1253`, `outcome.request_redraw`). Hoãn cần một kênh mới "khung chưa đủ, xin khung tiếp" từ bộ vẽ
    tới vòng lặp cửa sổ và headless. b3 đọc mã vòng lặp (`platform`, `headless`) để chọn chỗ nối trong ranh giới của
    `check_boundaries.py` (`runtime/` không import `gpu`); nếu cần kiểu công khai mới: Q-P18.
  - **Theo chế độ**: cửa sổ và headless bật ngân sách; offscreen công khai (`render` một lần, không có hạn khung) **không**
    đặt ngân sách khung, vì ảnh thiếu path mà trả `Ok` trái I-P4. Một móc `pub(crate)` bật ngân sách trong offscreen cho
    test. Mọi path vẫn chịu trần mỗi path có sẵn.
  - Test (b2 phần CPU, b3 headless): `frame_budget_defers_misses_and_counts_them`, `first_miss_of_a_frame_always_runs`,
    `failed_tessellation_is_cached_and_not_rerun` (`path_cache_misses` không tăng ở khung 2 với path lỗi),
    `deferred_paths_appear_within_the_bound` (số khung ≤ `N`), `offscreen_ignores_the_frame_budget`. Thêm cho hội tụ (b2):
    `an_oversized_mesh_does_not_starve_the_next_path` (`[A, B]`, lưới A lớn hơn trần), `a_working_set_above_the_cap_converges` (ba
    lưới 5/8 trần), `a_zero_cap_cache_still_converges`, `a_changing_list_does_not_starve_an_old_miss`,
    `a_rejected_mesh_is_not_tessellated_again`, `a_scale_change_or_hidden_restarts_the_bound` (đổi scale, rồi `Hidden`, giữa lúc còn path
    hoãn: đủ trong `N` khung **tính từ lúc đổi**). Cho hạch toán (b2): `overlap_count_stops_at_the_remaining_budget`,
    `deferral_is_never_cached_as_an_error`, `work_units_saturate`, `a_miss_is_deferred_only_for_the_work_left` (đo `u` của A và B khi
    chạy riêng; B có `tests > 0`. Ngân sách đúng `u_A + u_B`: cả hai chạy, `tessellate_units` = ngân sách. Bớt 1 đơn vị: B hoãn,
    `tessellate_units = u_A + u_kiểm_B`). Trần cache trong test đặt nhỏ bằng tham số, không dựng lưới
    9 MiB thật. Van redraw (b3): `self_requested_redraws_stop_within_the_bound` (móc chỉ-test xoá cache mỗi khung); b3 fix2:
    `a_new_list_opens_a_new_redraw_chain`, `new_paths_every_frame_still_stop_the_valve`,
    `reordering_the_same_paths_keeps_the_chain` (CPU), `a_new_list_on_a_requested_frame_is_drawn_to_completion` (headless).
  - Đo (chưa đo: b0/b9 cần home1): khung có 100 path khác `Arc` mỗi khung, 1.000 đoạn mỗi path (tô và nét), và khung có
    10 path ở trần chặn, cùng trượt cache; báo `tessellate_units`, `tessellate_ns`, `paths_deferred`, `render` p50 và lớn
    nhất mỗi khung, theo cách đo của mục 7.

### 3.6 Buffer đỉnh, chỉ số, bản ghi

| Thứ | Bố cục | Byte |
|---|---|---|
| Đỉnh | `pos: f32x2` (NDC, tính trên CPU bằng `f64` rồi đổi `f32`), `record: u32` | 12 B |
| Chỉ số | `u32`, đã cộng gốc đỉnh của path trong lớp (để nhiều path chung một `draw_indexed`) | 4 B |
| Bản ghi path | 8 từ trong **buffer paint của lớp**: `[r, g, b, a]` (Linear premultiplied, `f32`) + `[header_word, stop_count, flags, kind]` | 32 B |

- Ghi trên CPU mỗi khung từ lưới trong cache: cộng `offset × scale`, đổi sang NDC, gắn số bản ghi, cộng gốc chỉ số. O(V + I),
  không tessellate lại. NDC trên CPU thay vì trong vertex shader để vertex shader không cần đọc storage (cỡ đích nằm trong
  instance ở đường hình, không có instance ở đây) và không thêm binding uniform.
- Bản ghi dùng chung storage buffer với dữ liệu gradient của lớp (`PaintLayer`, `gpu/paint.rs:226-264`, thêm
  `push_record`): một binding, cùng trần byte của lớp, cùng điều kiện hỗ trợ (`device_supports_paint`, `:336-343`). Lớp
  không có path và không có gradient: không buffer, không bind group (như hôm nay).
- Cấp phát: `create_buffer_init` `VERTEX` và `INDEX` **mỗi pass mỗi khung**, như buffer instance hôm nay
  (`gpu/batch.rs:119-142`); đếm vào `buffers_created`. Không ring/arena trong V1: buffer hôm nay đều tạo mỗi khung, một
  ring chỉ cho path là kiến trúc thứ hai. Ring dùng chung mọi loại là việc riêng, chỉ làm khi số đo (mục 7) cho thấy cần
  (ghi nợ).
- Theo ADR 0015 QĐ-3, đây là bộ nhớ nhóm **Khung** (chỉ trần cứng), không qua `TargetPool`, không vào `GpuLayer`.

### 3.7 Pipeline path và shader

- `create_path_pipeline(device, format, samples)` theo mẫu WP-MSAA 3.8; `PathState { pipelines: PerSamples<PathPipeline>, .. }`
  tạo **lười** ở khung đầu có path (như paint, `gpu/paint.rs:317-321`): danh sách không path không tạo gì, mô tả pipeline
  của khung không path giống hệt `main` (I-P1).
- Tối đa 2 biến thể (1 và 4 mẫu). Một pipeline cho cả màu đặc và gradient (rẽ nhánh theo `kind` của bản ghi, `flat`),
  khác WP-GRAD (pipeline riêng) vì ở đây không có "đường không paint" cần giữ nguyên shader.
- Vertex: stride 12, `Float32x2` + `Uint32`, `step_mode: Vertex`; `TriangleList`, `cull_mode: None` (lyon không hứa chiều
  tam giác), không depth/stencil; blend `BLEND` premultiplied (`gpu/pipeline.rs:9`); `MultisampleState { count: samples,
  mask: !0, alpha_to_coverage_enabled: false }`.
- Bind group 0 = buffer paint. Để một bind group dùng được cho cả `paint_rect` và `path`, `BindGroupLayout` chuyển về
  `PaintState` (tạo một lần), hai pipeline cùng tham chiếu. Đổi này không đổi shader có sẵn.
- WGSL: `concat!(rect.wgsl, paint_rect.wgsl, path.wgsl)` như `PAINT_RECT_WGSL` (`gpu/pipeline.rs:67`): `path.wgsl` mới gọi
  lại `gradient_color(p, paint)` (`gpu/paint_rect.wgsl:76`); **không sửa một byte** của hai tệp cũ. `fs_path` dùng
  `@builtin(position).xy` (tâm pixel khi không có sample shading). Cấm `@interpolate(.., sample)` và `sample_index`
  (WP-MSAA 3.6).
- Lượt vẽ: `BatchKind::Path`, `count` = số chỉ số; path liên tiếp cùng scissor gộp thành một `draw_indexed`. Path xen kẽ
  hình khác làm gãy lượt (như `PaintRect`).

### 3.8 Tô `Paint`

- `Paint::Solid(c)` ⇒ `color = c` (chuẩn hoá ở `with_paint`, gán thẳng xử như vậy lúc vẽ, không đếm).
- Gradient: `encode` có sẵn (`gpu/paint.rs:193-221`) cộng hàm mới `encode_translated(paint, scale, offset)` dịch header
  bằng `f64` trên CPU (tuyến tính: `t0 −= dot(offset·scale, A)`; xuyên tâm: `C += offset·scale`, cùng phép chia luỹ thừa 2
  của `:132-189`). Khoá dedupe gồm cả phần dịch.
- **Chỗ cho bản ghi tính trước gradient.** Khác `add_gradient_rect` (`gpu/draw.rs:1272-1317`): ở hình chữ nhật, lùi màu đặc
  ghi instance vào `rect_bytes` (`:1301`), không cần buffer paint; ở path, **cả bản ghi màu đặc** (32 B) nằm trong buffer
  paint của lớp, chịu cùng trần `byte_cap` (`gpu/paint.rs:297`, `:346-350`; phép so `paint.len() + new_bytes > byte_cap`
  ở `gpu/draw.rs:1172`). Thứ tự quyết định của một path (sau cull, 3.3):
  1. device không có storage ở fragment ⇒ bỏ path (`paths_dropped`, xem dòng cuối mục này);
  2. `paint.len() + 32 > byte_cap` ⇒ **bỏ path**: `paths_dropped += 1`, góp `drop_mark`, không `over_budget`, không
     `effects_skipped`, offscreen `Ok` (giới hạn device, tất định theo list, cùng hàng với "vượt `max_buffer_size`" ở 3.15;
     `drop_mark` vì chỗ còn lại phụ thuộc lệnh trước trong lớp, như trần stop, `gpu/context.rs:727-734`). Kiểm **trước**
     tessellation: path không vẽ được thì không tốn công lưới;
  3. gradient (không phải `Solid`): device không hỗ trợ paint ⇒ lùi `Unsupported`; gradient chưa có trong lớp làm tổng stop
     của khung vượt trần, hoặc `paint.len() + 32 + new_bytes > byte_cap` ⇒ lùi `FrameStopCap` (cùng lý do với hình chữ nhật,
     `:1263-1264`);
  4. ngân sách instance (`12·V + 4·I + 32 + new_bytes`): không vừa nhưng vừa khi bỏ `new_bytes` ⇒ lùi `Budget` (góp
     `drop_mark`); không vừa cả khi bỏ ⇒ bỏ path (`paths_dropped`, `over_budget`, `Err(Budget)` ở offscreen).
  Lùi = cùng lưới, bản ghi màu đặc `color` (32 B, chỗ đã có ở bước 2), `effects_skipped += 1`.
- Ca biên (b4, móc `#[cfg(test)]` mới đặt `byte_cap` của `PaintState`; chưa có móc nào như vậy, grep `byte_cap`):
  `paint_buffer_with_31_bytes_left_drops_the_path` (lớp còn 31 B: path màu đặc và path gradient đều bị bỏ,
  `paths_dropped = 1` mỗi path, `effects_skipped = 0`, offscreen `Ok`, ảnh = list không có path),
  `paint_buffer_with_32_bytes_left_draws_a_solid_record` (còn 32 B: path màu đặc vẽ đúng; path gradient vẽ màu `color`,
  `effects_skipped = 1`, lý do `FrameStopCap`, `paths_dropped = 0`), và ca hai path nối nhau còn 63 B (path đầu vào, path sau
  bị bỏ).
- Màu gradient tính **một lần mỗi pixel mỗi tam giác** ở tâm (không sample shading); mỗi mẫu được tam giác phủ nhận màu đó
  và trộn source-over theo bội (định nghĩa tham chiếu ở 6.1). Lấy mẫu ở tâm giống golden gradient
  (`graphics/golden_cpu.rs:240-262`); phép trộn theo bội khác `độ phủ × màu` ở chỗ nét chồng (6.1, ca tự cắt).
- Device không có storage ở fragment (chỉ chạm được bằng móc chỉ-test, WP-GRAD G-13): path **không vẽ được cả màu đặc**
  vì bản ghi nằm trong buffer paint ⇒ bỏ path, đếm `paths_dropped`. Ghi rõ; không thêm pipeline thứ hai cho ca không xảy ra
  trên Core.

### 3.9 Clip

- Scissor nguyên pixel của lượt như mọi primitive (`gpu/clip.rs`); không khử răng cưa cạnh clip (`display_list.rs:372-374`).
- Ở 4 mẫu trên llvmpipe, scissor lọt một hàng trên và một cột trái (WP-MSAA C-12, 2.4): mọi test path có clip ở 4x theo
  quy tắc `SKIPPED-CAPABILITY: msaa-scissor-leak` của WP-MSAA 3.9, không nới dung sai.
- Cull (3.3) dùng chính scissor của lệnh.

### 3.10 Tương tác với MSAA

| Cấu hình | Pass có path | Pass không path | Chất lượng mép path |
|---|---|---|---|
| `Off` (mặc định của WP-MSAA) | 1 mẫu | 1 mẫu | răng cưa, 2 mức (2.4: trung bình 65/255 so 16 điểm ở pixel mép) |
| `X4` (WP-MSAA) | 4 mẫu | 4 mẫu (ảnh UI không đổi, tốn 31,64–56,25 MiB) | 5 mức |
| **`Auto` (đề xuất)** | 4 mẫu | 1 mẫu | 5 mức; khung không path giống hệt `Off` |

- **`Auto`** (Q-P3): sau khi dựng lớp, mỗi lớp biết nó có lượt `Path` hay không (`BatchPlan`). `choose_samples` của
  WP-MSAA nhận danh sách lớp có path, tính byte attachment chỉ cho **các cỡ khác nhau của các lớp có path**, đi đúng thang
  N1–N4 của WP-MSAA 3.5 (tính trước rồi mới thả; `R` chỉ thả ở N3). N4 ⇒ các pass đó 1 mẫu, `effects_degraded += 1` một
  lần mỗi khung. Lớp không path luôn 1 mẫu, không attachment. Pipeline 4x của các loại khác (hình, chữ, blit…) cũng cần
  cho pass có path: tạo lười ở khung `Auto` đầu có path.
- Khung không có path ở `Auto`: không attachment, không pipeline 4x.
- **Đường vẽ của `R` theo số mẫu hiệu lực của pass gốc** (I-9 của WP-MSAA, Q-M14), không theo cấu hình và không theo "khung có
  path": `choose_path` nhận `msaa = (số mẫu của pass gốc > 1)`, sau khi đã chọn nhánh N1–N4. Chỉ pass gốc vẽ vào `R`; viewport con
  vẽ lại toàn bộ mỗi khung vào texture riêng và đã resolve trước khi blit (WP-MSAA 3.5), nên số mẫu của nó không đụng tới `R`.

  | Cấu hình | Path nằm ở | Nhánh | Pass gốc | Pass viewport có path | `msaa` | Đường khi `R` Hợp lệ, damage nhỏ |
  |---|---|---|---|---|---|---|
  | `X4` | bất kỳ, kể cả không có | N1, N2 | 4 | 4 | `true` | F |
  | `X4` | bất kỳ, kể cả không có | N4 | 1 | 1 | `false` | P nếu `R` đã vẽ ở 1 mẫu; F nếu `R` còn ở 4 mẫu (I-10) |
  | `Auto` | lớp gốc | N1, N2 | 4 | 4 | `true` | F |
  | `Auto` | lớp gốc | N4 | 1 | 1 | `false` | như hàng 2 |
  | `Auto` | chỉ viewport con | N1, N2 | **1** | 4 | `false` | như hàng 2 |
  | `Auto` | chỉ viewport con | N4 | 1 | 1 | `false` | như hàng 2 |
  | `Auto` | không có | — | 1 | — | `false` | như hàng 2 |
  | `Off` | bất kỳ | — | 1 | 1 | `false` | P |

  Nhánh N3 thả `R` nên khung đi D hoặc F, không có gì để chọn. "P" là được phép khi E-D3b bật năng lực P; tới đó mọi hàng là F.
  Test CPU ở b5 (năng lực P giả, hàm thuần đổi số mẫu từng pass thành `FrameInput`): `root_samples_decide_the_retained_path` chạy
  mọi hàng của bảng, gồm N4 ở `X4` và ở `Auto`; `auto_path_only_in_a_child_viewport_keeps_the_root_single_sampled` (pass gốc 1
  mẫu, pass con 4 mẫu, đi P; thêm hay bỏ path trong viewport con không làm `R` phải vẽ lại vì số mẫu).
- **Khuyến nghị mặc định sau WP-PATH: `Auto`** (Q-P3). Lý do: UI không path giống từng byte (WP-MSAA đo 82/82 ảnh giống
  giữa 1x và 4x), chỉ trả bộ nhớ khi có path, và path ở `Off` lệch trung bình 65/255 ở pixel mép (2.4). Rủi ro: lần đầu có
  path, một attachment cỡ cửa sổ xuất hiện (31,64 MiB ở 1080p, 56,25 MiB ở 1440p, WP-MSAA 7.1); quanh ngưỡng ngân sách,
  path đổi giữa mượt và răng cưa (WP-MSAA R-6). V1 không có độ trễ chống nhấp nháy; đo ở b5.
- **Đổi số mẫu giữa hai khung** (WP-MSAA I-10): `R` vẽ ở số mẫu khác thì phải vẽ lại toàn bộ. Với `Auto`, số mẫu của `R` là
  của **pass gốc**, nên thêm path đầu tiên hay xoá path cuối cùng của lớp gốc cũng là đổi số mẫu. Path là primitive đầu tiên
  mà ảnh 4 mẫu khác ảnh 1 mẫu, nên chỉ ở đây lỗi này mới thấy được bằng ảnh: b5 thêm
  `degrading_to_one_sample_redraws_every_path` (khung 1 ở 4 mẫu, hạ ngân sách tới N4, khung 2 chỉ đổi một path nhỏ ở góc khác;
  ảnh phải giống từng byte `Off`, path không đổi cũng vậy).
- **`Off` không có phủ giải tích** (Q-P4). Các cách đã cân nhắc: (a) dải viền 1 px quanh mép (kiểu NanoVG): lyon không
  sinh, phải tự dựng; hỏng với lỗ, tự cắt, nét mảnh; chồng với phần tô gây trộn hai lần; (b) độ phủ chính xác mỗi pixel
  (kiểu Vello): cần compute shader, trái ADR 0015 Q11; (c) siêu mẫu 4x không MSAA: tốn hơn MSAA. Không cách nào rẻ và đúng
  cho Beta; `Auto` cho cùng kết quả với chi phí đã biết.

### 3.11 Alpha và blend

- Đầu ra premultiplied tuyến tính, `PREMULTIPLIED_ALPHA_BLENDING`, như mọi pipeline sau WP-ALPHA.
- Tô: lưới của lyon fill không chồng (b1 kiểm bằng đếm bội trên lưới ngẫu nhiên, đòi bội = 1), nên màu alpha < 1 đúng.
  **I-P8 là đích của b2; ở b1 có 2 ca đã biết** (ca 705, 1767 của bộ sinh: tam giác mảnh của lyon chung cạnh cùng phía,
  hoặc đổi chiều sau snap; mục 10, b1 fix1). b2 lọc tam giác suy biến/mảnh sau snap trong tessellation CPU để khôi phục.
- Nét: chồng ở chỗ nối/tự cắt (C-P7): alpha < 1 tối hơn ở đó. Tham chiếu CPU trộn từng tam giác **tại từng mẫu** theo thứ
  tự vẽ (định nghĩa ở 6.1, dùng chung cho màu đặc G-1/G-2 và gradient G-4), nên cổng không che lỗi khác; ca tự cắt có giá
  trị tính tay (6.1) và golden riêng (`path_alpha_msaa4_1x`, 6.2) cho PM thấy giới hạn. Diện tích chồng đo ở b0.
- Đọc về offscreen đích trong suốt: chia alpha trên CPU (hợp đồng `docs/SDK.md:439`); pixel mép có alpha `k/4` chịu sai số
  làm tròn đã ghi ở đó. Test so trên nền đặc như golden: 3/255 của G-1/G-2/G-4 **chỉ** nói về nền đặc, trước phép chia alpha.
  Chia cho alpha khuếch đại sai số tuyến tính `1/α` lần (4 lần ở alpha 1/4), nên ca nền trong suốt so ảnh premultiplied với tham
  chiếu premultiplied, không lấy dung sai của nền đặc áp cho ảnh đã chia.
- Nhiều lớp alpha nhỏ chồng nhau cộng dồn sai số lượng tử: xem "Khoảng trộn" ở 6.1.

### 3.12 Damage, retained `R`

- Biên lệnh lá = hộp bao **lưới** (đã cộng `offset`, pixel) qua `quad_box` (`damage.rs:145-161`, floor/ceil + 1 px): phủ
  mọi pixel có mẫu trong tam giác (4 mẫu hay 1 mẫu đều nằm trong pixel). Bị cull ⇒ `record_leaf(None)`. Bị bỏ ⇒ `None` và
  `drop_mark` (khung coi như có primitive bị bỏ, damage toàn khung, `R` Cũ).
- **Làm ở b3, không đợi b6.** `match primitive` trong `add_list` (`gpu/draw.rs:897-1095`) không có nhánh `_` (trong crate,
  `#[non_exhaustive]` không ép), nên b3 thêm `Primitive::Path` là phải viết nhánh path ngay. `record_leaf`
  (`gpu/draw.rs:882-886`) là kênh duy nhất báo lệnh lá cho damage (`damage.rs:664-670`, `leaf` cộng biên vào phần rời):
  nhánh path gọi `record_leaf(None)` cho path đang vẽ thì damage bỏ sót vùng của nó và F vẽ lên `R` cũ ra ảnh sai. Hai lựa
  chọn: (a) b3 báo biên lưới thật và kiểm retained = direct có path; (b) b3 ép đường vẽ toàn khung (`drop_mark` mỗi khung có
  path) tới b6. **Chọn (a)**: biên lưới có sẵn trong cache (3.4, hộp bao cộng `offset`), một lời gọi `quad_box`; (b) là một
  đường tạm b6 phải gỡ, và mỗi khung có path sẽ đổi `R` thành Cũ, làm sai số liệu `R` của b3–b5. b3 thêm test
  `retained_equals_direct_with_paths_off` (F == D từng byte qua chuỗi khung: thêm, đổi `offset`, đổi màu, xoá path rời ở
  `Off`) và `changed_loose_path_damages_its_mesh_bounds`. b6 giữ phần còn lại: segment, `X4`, P, bộ đếm so nội dung.
- Đổi path: `PartialEq` của `PathPrimitive` (lối tắt `PathId` 3.1, rồi nội dung). Segment cùng `Arc` vẫn đi đường dùng lại
  nhánh không so (`damage.rs` mục "Dùng lại nhánh không đổi").
- Chi phí so phần rời: path rời (không trong segment) đổi `Arc` mỗi khung bị so nội dung O(số đoạn) mỗi khung. Ghi
  `SDK.md`: path lớn nên nằm trong segment hoặc giữ `Arc`.
- `R`/F: path vẽ lên `R` như mọi primitive. P: tắt khi **pass gốc** vẽ ở 4 mẫu (3.10; I-9 của WP-MSAA). Ở `Off`, rasterize tam giác
  không phụ thuộc scissor (ADR 0017 `:603`), nên P (khi E-D3b có) không cần luật riêng cho path; oracle của E-D3b phải có
  path.

### 3.13 Offscreen, headless, web

- Offscreen: không đổi đường đọc về; resolve (khi 4x) xong trước khi chép (WP-MSAA 3.6).
- Headless: chỉ truyền display list; không có thời gian trong path, cache theo số khung.
- Web (ADR 0018 mục 3): lyon đã biên dịch cho wasm32 (job `wasm`); chỉ số `u32`, storage buffer chỉ đọc ở fragment, stride
  12 đều trong Core; không `Instant`, luồng, `std::fs`. Gate mỗi bước có `cargo check --target wasm32-unknown-unknown`.
  **Chưa chạy trên trình duyệt** (nợ chung).

### 3.14 Độ chính xác cạnh

| Nguồn sai | Cỡ | Nguồn số |
|---|---|---|
| Làm phẳng đường cong | ≤ tolerance hiệu lực (0,05 px thường) | 3.3 |
| `f32` của đỉnh | `ulp(|p|)`: 2^−7 px ở `|p|` = 2^16 px; 1 px ở 1e7 px (`MAX_PIXEL_COORD`) | tính |
| Đổi NDC (CPU `f64` → `f32`) và về pixel trên GPU | ≈ 1e−7 tương đối: ≈ 4e−4 px ở 4096 px | tính |
| Snap đỉnh của rasterizer | 1/2^b px; Vulkan cho phép tối thiểu 4 bit (1/16 px), D3D12 8 bit (1/256 px); llvmpipe, WARP: chưa đo | b0 |
| Cắt tam giác theo khối cắt (đỉnh ngoài đích) | llvmpipe cắt theo viewport (không guard band ở 0,5–1.000 px ngoài đích) rồi snap đỉnh mới: cạnh phần trong dời < 1 nút (≤ 0,5 nút ở mép đích, giảm dần về đỉnh trong); đỉnh mới lệch giao điểm chính xác ≤ `2^−19 × M` px | b7 fix1 đo (mục 10) |
| Luật hoà (mẫu nằm đúng trên cạnh) | D3D bắt buộc top-left; Vulkan chỉ đòi "đúng một trong hai tam giác chung cạnh" (luật do driver chọn); tham chiếu CPU hiện coi điểm trên cạnh là "trong" ở mọi cạnh (`graphics/golden_cpu.rs:411-412`) | suy ra từ mã; luật của từng adapter: b0 dò |

- **Mẫu nằm đúng trên cạnh là chuyện thường, không tránh được** (tính, phụ lục A.4). Bản đầu viết "mẫu của 4 vị trí chuẩn
  không trùng cạnh nằm trên lưới 1/4 px": **sai**. Phản ví dụ: mẫu `(6,2)/16` nằm đúng trên đoạn `(1/4,0)–(1/2,1/4)`, và ở 1x
  với toạ độ dp nguyên nằm trên đoạn `(0,0)–(3,1)` (mọi điểm hữu tỉ nằm trên một đường qua hai điểm lưới). Mẫu tâm nằm trên
  đường chéo `(0,0)–(1,1)` ở mọi scale, và trên cạnh đứng `x = k × scale` khi `k × scale` lẻ 1/2: `k ≡ 2 (mod 4)` ở 1,25x,
  `k` lẻ ở 1,5x (bản đầu chỉ nêu 1,5x). Trên 3.000 đoạn ngẫu nhiên đầu mút dp nguyên (A.4): 2.394 mẫu X4 và 3.438 mẫu tâm
  nằm đúng trên cạnh.
- **Tham chiếu CPU rasterize như phần cứng** (b1, thay dải ε cũ):
  1. Đỉnh lấy từ **cùng giá trị NDC `f32`** bộ vẽ ghi vào buffer, đổi về pixel bằng `f64`, rồi **snap** về lưới `1/2^b` px
     (làm tròn gần nhất; `b` của adapter đo ở b0, dự kiến 8).
  2. Hàm cạnh tính **nguyên** bằng `i128` trên toạ độ đã snap, không sai số. `i64` không đủ cho cả miền: ở `±1e7` px và `b = 8`
     một tích đã tới 2,6e19, vượt `2^63` ≈ 9,2e18 (A.6); `i64` chỉ an toàn khi `|toạ độ| < 2^22` px.
  3. Mẫu có hàm cạnh = 0 quyết bằng **luật hoà của adapter** (b0 dò; mặc định top-left: với tam giác xoay dương trong hệ
     y xuống, cạnh `u → v` gồm điểm trên nó khi `dy < 0`, hoặc `dy = 0` và `dx > 0`). Hai tam giác chung cạnh chéo qua tâm
     pixel: mỗi tâm thuộc đúng một tam giác (A.4, kết quả `[1, 1, 1, 1]`). Mẫu trên cạnh **không bị loại**.
- **Tiền đề của tham chiếu** (không phải hệ quả của việc bật MSAA). Tham chiếu chỉ đúng trên adapter có đủ bốn điều (điều
  4 thêm ở b7 fix1; "ba điều" ở bản trước b7 fix3 là sót):
  1. *Bốn mẫu ở vị trí chuẩn.* **Đã đo** ở WP-MSAA b0 (`changes/WP-MSAA.md` mục 10): llvmpipe LLVM 15 (home1), lavapipe LLVM 22
     (CI Linux) và WARP (CI Windows) đều trả `(6,2) (14,6) (2,10) (10,14)`/16. RTX: chưa đo (#116). Vị trí khác thì tham chiếu
     sai dù GPU đúng: dải `x ∈ [0; 3/16)` phủ một mẫu chuẩn (137 trên nền đen) nhưng không phủ mẫu nào của lưới 2×2 ở
     `1/4`, `3/4` (0).
  2. *Snap về lưới `1/2^b`, làm tròn gần nhất.* Chưa đo; b0 dò `b`.
  3. *Một luật hoà cố định.* Chưa đo; b0 dò.
  4. *Cắt theo khối cắt đúng một mô hình* (b7 fix1). Tam giác có đỉnh ngoài khối cắt NDC `|x|, |y| ≤ 1` (đích, vì viewport là
     cả đích) hoặc được rasterize nguyên (`Clipping::None`, adapter có guard band đủ rộng), hoặc bị cắt theo bốn mặt của
     khối cắt thành đa giác quạt (`Clipping::Exact`: giao điểm chính xác, đổi về pixel, snap như đỉnh gốc). Phép dò
     `clipping_on` vẽ trên chính device tam giác có một đỉnh cách mép trên 2 px và 1.000 px, ở `Off` và `X4`, chọn mô hình
     khớp ảnh (0 pixel ngoài dung sai) khi mô hình kia lệch; bốn phán quyết phải trùng nhau, không thì **đỏ**, không so.
     **Đã đo** trên llvmpipe LLVM 15.0.7 (home1): cắt. Lavapipe CI (LLVM 22.1.2): log b7 cho đúng cùng tập pixel lệch như
     home1 với mô hình không cắt (10 ở 1x, 21 ở 1,5x), tức cùng hành vi; phép dò chạy ở đó từ b7 fix1. WARP, RTX: chưa đo
     (phép dò chạy trong job `check` Windows từ b7 fix1). **Phạm vi:** chỉ Oracle 1 của bộ ngẫu nhiên (cùng phép dò và ca
     tối giản `leaving_edge_minimal_case`) dùng mô hình do phép dò chọn; từ b7 fix4 ca tối giản chạy chính phép dò trên
     cùng device và phải khớp đúng mô hình phép dò chọn (bằng chứng thứ hai, độc lập với tam giác của phép dò); các tham
     chiếu khác (`path_ref::path_raster`: golden, `path_tests`, `path_paint_tests`) dựng bằng `Clipping::None`. Với tam
     giác nằm hẳn trong khối cắt hai mô hình cho cùng raster; các test đó chưa được kiểm riêng là không có tam giác
     vượt khối cắt (chúng xanh trên llvmpipe, adapter có cắt). Đỉnh nằm đúng trên mặt cắt sinh đỉnh trùng và tam giác
     suy biến theo luật dấu của bộ cắt, giữ có chủ đích (b7 fix3, mục 10).

  Vài phép dò không chứng minh mọi phép viewport transform và snap đều theo mô hình; bộ ngẫu nhiên b7 mới là chỗ mô hình bị
  bác nếu sai. **b7 đã bác mô hình bản đầu ở đúng chỗ này** (42 pixel, cạnh có đầu mút ngoài đích) và b7 fix1 sửa bằng tiền
  đề 4 (mục 10): nguyên nhân là bước cắt của GPU, không phải phép đổi viewport `f32` (lệch xuất hiện như nhau ở đỉnh cách
  mép 0,5 px và 1.000 px, và mất hẳn khi dời cả tam giác vào trong đích). Test G-1/G-2 gọi phép dò vị trí mẫu trên chính
  adapter đang chạy trước khi so; khác bảng chuẩn ⇒ **đỏ** với lý do riêng, không so tiếp. *Độ phân giải của phép dò* (b5 fix4): ở cột `k` hình phủ tới `(k + 0,5)/16` px, và phép dò trả cột đầu
  tiên được phủ, nên kết quả `k` trên một trục chỉ nói tọa độ mẫu nằm trong ô rộng 1/16 px `[(k − 0,5)/16; (k + 0,5)/16)`
  (mẫu nằm đúng mép ô thuộc ô nào là tuỳ luật hoà của adapter). Ví dụ `5,75/16` và `6/16` đều cho `6`. Vậy tiền đề 1 được
  kiểm tới mức "mỗi mẫu nằm trong ô 1/16 px của đúng một vị trí chuẩn" (`standard_positions_match` so các ô đó như một tập),
  không phải tới tọa độ chính xác: lệch dưới 0,5/16 px mỗi trục so với bảng chuẩn không bị phép dò bắt.
- **Đỉnh mới của phép cắt** (b7 fix1): GPU tính giao điểm bằng `f32` (`dp` mỗi đầu, `dp_out − dp_in`, `t`, `in − out`,
  `t × (…)`, `out + …`, rồi `× W/2 + W/2`: 8 phép làm tròn). Lệch so với giao điểm chính xác ≤ `6u·|in − out| + 3u·M ≤ 15u·M`
  px, `u = 2^−24`, `M = max(|toạ độ| của hai đỉnh cha và đỉnh mới, W, H)`; nhân 2 dự phòng: `δ_cắt = 2^−19 × M`
  (`path_ref::CLIP_SLACK`). Đỉnh mới không chắc khi cách điểm giữa hai nút ít hơn `δ_cắt`, rồi như mọi đỉnh không chắc. Cận
  này tỉ lệ với toạ độ đỉnh cha: ≈ 0,12 nút khi `M` = 256 px, ≈ 0,5 nút ở 1.000 px, ≈ 5 nút ở 10.000 px (khi đó mọi mẫu mà hai
  mô hình khác nhau đều không chắc, nên phép dò dừng ở 1.000 px). `δ_cắt` lớn hơn `δ` của đỉnh gốc 8 lần ở cùng `M`, và `M`
  gồm cả đỉnh cha ngoài đích: miền chính xác dưới đây (`δ ≤ 2^−9`, đỉnh trên lưới luôn chắc, `r = √2 × 2^−b`) chỉ nói về đỉnh
  gốc (b7 fix3).
- **Mẫu không chắc** (thay ε): GPU đổi NDC `f32` về pixel bằng `f32`, lệch so với `f64` tối đa
  `δ(v) = 2^−22 × max(|x_v|, |y_v|, W, H)` px (hai phép làm tròn `f32`, mỗi phép ≤ `2^−24 × max(|x|, W)`, nhân 2 dự phòng).
  Toạ độ đỉnh **không chắc** khi cách điểm giữa hai nút snap < `δ(v)` (GPU có thể snap sang nút bên kia). Đỉnh trên lưới
  1/4 px (dp nguyên ở 4 scale) cách điểm giữa `2^−9` px > `δ` khi `max(…) ≤ 2^13`: luôn chắc chắn (A.4: 5.972/5.972). Mẫu
  **không chắc** khi cách (Euclid) một **cạnh biên** có đầu mút không chắc ít hơn `r = √2 × 2^−b × ⌊1 + δ/2^−b⌋` px
  (snap hai bên lệch nhau tối đa `⌊1 + δ/2^−b⌋` nút mỗi trục). **Cạnh trong** = cặp chỉ số đỉnh (không thứ tự)
  thuộc **đúng hai** tam giác mà hai đỉnh còn lại nằm ở **hai phía khác nhau, khác 0** của cạnh; chỉ khi đó dời cạnh mới không
  đổi bội. Mọi cạnh khác là **cạnh biên**: dùng một lần, dùng từ ba lần trở lên, hai tam giác cùng phía, hoặc có tam giác suy
  biến. Cạnh chồng của nét (không chung chỉ số) cũng là cạnh biên. Bản trước chỉ đếm số lần dùng: **sai**. Phản ví dụ:
  `A(0,0) B(1,0) C(0,1) D(1,1)`, tam giác `ABC` và `ABD` dùng chung `AB` nhưng cùng phía; bội dưới `AB` là 0, trên `AB` là 2 (A.6).
  Chưa biết lyon có sinh cấu hình này không (nét gập ngược là chỗ đáng ngờ): b1 đếm số cạnh cùng phía trên lưới ngẫu nhiên.
- **Trần loại, riêng từng chế độ lấy mẫu.** Pixel có ít nhất một mẫu không chắc bị loại khỏi phép so và đếm. Tỉ lệ loại
  tính **trên mẫu của chính chế độ đó**: `số mẫu không chắc / số mẫu cách một cạnh biên ≤ 1 px`, với mẫu = 4 vị trí chuẩn ở
  `X4`/`Auto`, tâm pixel ở `Off`. **Cổng này chỉ áp cho tập đã chọn**: 6 ô golden × 4 scale × 2 chế độ, tỉ lệ ≤ 1 % ở từng
  mục. Nó phát hiện bộ so loại quá tay; nó **không** phải tính chất của mọi path hợp lệ. Phản ví dụ (A.6, đích rộng 4096,
  `b = 8`): hình chữ nhật `x ∈ [10,5 + 1/512; 20]`, `y ∈ [0; 1000]` có cạnh trái nằm đúng giữa hai nút snap, ở `Off` loại 1.000
  trong 4.036 mẫu (**24,8 %**); cùng hình ở `x = 10,375 + 1/512` loại 6,2 % mẫu ở `X4`. Vì vậy:
  - bộ ngẫu nhiên (6.4) in tỉ lệ gộp và tỉ lệ lớn nhất, không đặt cổng 1 % cho từng ca;
  - hình chữ nhật trên thành ca riêng `half_snap_edge_matches_one_snap_state`: không loại, đòi **cả cột** pixel khớp đúng một
    trong hai tham chiếu (cạnh snap sang trái hoặc sang phải), cho `Off` và `X4`;
  - báo cả tỉ lệ **pixel**: ở `X4` một pixel bị loại khi bất kỳ mẫu nào trong bốn mẫu không chắc, nên tỉ lệ pixel gần gấp ba
    tỉ lệ mẫu trong A.6 (1024 px: 0,61 % so với 0,21 %; 4096 px: 1,36 % so với 0,47 %);
  - G-4 báo **hợp** của hai mặt nạ loại (mẫu không chắc và gián đoạn gradient), không báo riêng từng cái.

  Bằng chứng cho tập đã chọn (tính, A.4, đoạn ngẫu nhiên
  đầu mút thực, `b = 8`): đích 1024 px: 23,3 % đỉnh không chắc, tỉ lệ loại X4 0,212 %, Off 0,201 %; đích 4096 px: 74,0 % đỉnh
  không chắc, X4 0,474 %, Off 0,484 %. Trần cũ (pixel có mẫu cách cạnh < 2/256 px, trên pixel mép) **không khả thi cả với
  ảnh đúng**: mô hình 2.4 cho 6,51 % pixel mép 16 điểm bị loại ở X4 (4,90 % mọi pixel bị cắt), 1,19 % ở Off; và một cạnh
  đứng tại `x = k + 0,5` loại 100 % pixel dọc cạnh ở Off.
- **Miền chính xác** (ghi rustdoc, như gradient): mọi đỉnh và cỡ đích `≤ 2^13` px ⇒ với **đỉnh gốc** `δ ≤ 2^−9` (đỉnh trên
  lưới vẫn chắc chắn vì phép so là `<`), `r = √2 × 2^−b`. **Đỉnh mới của phép cắt** (`Clipping::Exact`, b7 fix3 tách riêng):
  `δ_cắt = 2^−19 × M` với `M` gồm hai đỉnh cha, nên ở `M = 2^13` px `δ_cắt = 2^−6` px = 4 nút và `r = √2 × ⌊1 + 4⌋ = 5√2`
  nút; đỉnh mới không nằm trên lưới nên không có bảo đảm "luôn chắc" (rustdoc `path_ref::CLIP_SLACK`). Trong miền, GPU khớp
  tham chiếu theo G-1/G-2 ở mọi pixel trừ pixel có mẫu không chắc; tỉ lệ pixel bị loại phụ thuộc hình, không có cận chung.
  Ngoài miền: `r` lớn dần, ảnh hữu hạn, không panic; test ngoài miền chỉ kiểm hữu hạn và bộ đếm, không kiểm G-1.
- **Ca bắt buộc** (b1 CPU, b3 `Off`, b5 `X4`): `edge_through_a_standard_sample` (cạnh `(0,0)–(24,8)` px: qua mẫu `(6,2)/16`
  mỗi 3 px), `diagonal_through_pixel_centres` (tam giác `(0,0) (40,40) (0,40)` ở 1x: cạnh chéo qua mọi tâm `(k+½, k+½)`),
  `vertical_edges_through_pixel_centres` (hình chữ nhật dp `x ∈ [1, 21]` ở 1,5x: cạnh `x = 1,5` và `31,5` qua mọi tâm của
  cột; top-left: cột 1 trong, cột 31 ngoài), `shared_diagonal_counts_each_centre_once` (hai tam giác chung đường chéo). Cả
  bốn ca: 0 pixel loại (đỉnh trên lưới), 0 pixel ngoài dung sai. Nếu b0 thấy adapter không theo top-left: tham chiếu dùng
  luật dò được của adapter đó, ghi vào 6.6; nếu `b < 8`: dừng, hỏi PM (trần 1 % chỉ có bằng chứng cho `b = 8`).

### 3.15 Bộ đếm và chính sách lỗi lúc vẽ

| Tình huống | Vẽ | Đếm | Offscreen |
|---|---|---|---|
| Cull (ngoài scissor) | không | không | `Ok` |
| Không vừa ngân sách instance | không | `paths_dropped`, `over_budget`, `drop_mark` | `Err(Budget)` (như hình) |
| Tessellation `Err(Budget)` (lưới/công quá lớn) | không | `paths_dropped`, `over_budget` | `Err(Budget)` ("lưới quá lớn ⇒ `Err`", `ENGINE-FX-PLAN.md:134`) |
| Tessellation `Err(InvalidPath)` (tràn `MAX_PIXEL_COORD` sau scale, trường `StrokeStyle` công khai bị gán NaN) | không | `paths_dropped` | `Ok` (tất định theo list, như bóng ngoài miền) (Q-P13) |
| Device không có storage ở fragment | không | `paths_dropped` | `Ok` |
| Vượt `max_buffer_size` của lớp, buffer paint của lớp còn < 32 B cho bản ghi (3.8 bước 2) | không | `paths_dropped`, góp `drop_mark` (chỗ còn lại phụ thuộc các lệnh **trước** trong lớp, kể cả nhánh damage dùng lại, như trần stop: `gpu/context.rs:727-734`) | `Ok` |
| Gradient lùi (gồm ca còn ≥ 32 B nhưng không đủ cho bản ghi + gradient) | lưới với `color` | `effects_skipped` (+ `drop_mark` nếu `Budget` hoặc `FrameStopCap`, như `gpu/context.rs:742-743`) | `Ok` |
| Hết ngân sách công tessellation của khung (3.5) | không, khung này | `paths_deferred`, `drop_mark` | không xảy ra (offscreen không đặt ngân sách khung, 3.5) |
| Kết quả `Err` đã nằm trong cache (3.4) | không | như hàng `Err` tương ứng, mỗi khung vẽ | như hàng tương ứng |

- Công khai mới: `Diagnostics::paths_dropped` (struct `#[non_exhaustive]`, cộng thêm; Q-P11). `FrameStats::instance_bytes`
  và `bytes_uploaded` gồm byte path (sửa rustdoc), `buffers_created` gồm buffer đỉnh/chỉ số.
- Nội bộ `pub(crate)` cho test (như G-5 của WP-GRAD): `path_vertices`, `path_indices`, `path_cache_hits`,
  `path_cache_misses`, `path_cache_bytes`, `paths_culled`, `paths_deferred`, `tessellate_units` (công cộng dồn của khung,
  3.5), `tessellate_ns` (ở mức `Timings`, phần của `encode_ns`). `paths_deferred` công khai hay không: Q-P18.

### 3.16 Nét đứt (issue #459, mục E8; Experimental, 2026-12-26)

- **API nhỏ nhất:** `Dash::new(length, gap)`, `Dash::with_offset(offset)`, trường `StrokeStyle::dash: Option<Dash>`,
  `StrokeStyle::with_dash(dash)`. Một cặp nét/khoảng, đơn vị dp như `width`. Không phá người dùng cũ: `StrokeStyle` đã
  `#[non_exhaustive]` nên thêm trường được, và vẫn `Copy` (vì thế mẫu là hai số, không phải `Vec`). Trường của `Dash` để
  riêng: `Dash` nào cũng hợp lệ, không phải kiểm lại như các trường công khai của `StrokeStyle`.
- **Cắt trên CPU, trước lyon, ở pixel vật lý** (`graphics/path/dash.rs`): mỗi nét là một đường con mở. Đường cong được cắt
  thành đường cong con theo độ dài cung (cầu phương Gauss 5 điểm trên từng bước tham số, nội suy thẳng trong một bước:
  đầu nét lệch tối đa 0,75 × tolerance), không theo tham số `t`. Góc nằm trong một nét giữ kiểu nối; `cap` áp cho cả hai đầu mỗi nét.
- **Mỗi đường con bắt đầu lại mẫu** (như SVG). Đường con khép kín mà nét cuối chạm điểm đầu và mẫu cũng bắt đầu bằng nét
  thì hai nét nối làm một, có kiểu nối ở điểm đầu. Không co giãn mẫu cho vừa chu vi.
- **Pha:** `offset` như `stroke-dashoffset`, rút về `[0, length + gap)` lúc dựng. Đổi pha là khoá cache khác: **dựng lại
  lưới**. Cách khác là cắt trong shader (đổi pha không dựng lại): cần độ dài cung ở mỗi đỉnh, tính đầu nét và chỗ nối
  trong fragment, và thêm byte cho mọi đỉnh path; không làm ở bản này. Vì pha được rút gọn, hoạt cảnh lặp lại `n` pha chỉ
  dựng `n` lưới rồi trúng cache.
- **Chặn chi phí:** 0, âm, NaN, vô cực ⇒ `InvalidPath` lúc dựng. Nét hay khoảng dưới `max(1/8 px, tolerance)` sau scale ⇒
  `InvalidPath` (tessellation và cull dùng chung phép kiểm). Hơn 16.384 nét một path ⇒ `Budget`, đếm trước khi cắt. Công:
  60 mỗi bước làm phẳng để đo độ dài, 300 mỗi nét, cộng công lyon của path đã cắt; tất cả vào `U_PATH` và ngân sách khung.
  Hai trọng số này là **ước lượng, chưa đo** (nợ).
- Mẩu nét ngắn hơn tolerance do đầu đường cắt cụt thì bỏ: lyon gộp hai đầu của nó thành một điểm và vẽ đầu `Square`
  theo trục toạ độ thay vì theo hướng đường.
- **Nét liền không đổi:** cùng đường mã, lưới, công. Khoá cache vẫn 40 byte (loại, nối và đầu nét gói vào một `u32`).
  `PathPrimitive` lớn thêm nhưng không vượt `RectPrimitive`, nên cỡ một lệnh vẽ không đổi.

## 4. Bất biến

- **I-P1** Display list không có path ⇒ ảnh, mô tả pipeline (không pipeline path nào được tạo), số pass, số submit, số
  lượt, `instance_bytes`, `buffers_created`, `targets_created`, byte giữ: **giống hệt `main`**, ở `Off` và ở `Auto`.
  *Điều kiện (b5 fix4):* ở `Auto`, I-P1 áp dụng cho chuỗi khung chưa từng có khung vẽ 4 mẫu. Sau một khung 4 mẫu, attachment
  của nó ở lại pool như ô rảnh, nên byte giữ cao hơn `Off` đúng bằng byte các attachment đó; chúng được thả theo thang thả ô
  rảnh chung với texture viewport (`idle > N_IDLE` = 2, tức cuối khung thứ ba không dùng nó, hoặc tuổi `≥ T_IDLE` = 1 s), và
  từ đó byte giữ bằng `Off` (test `auto_attachments_after_a_path_frame_age_out_like_off`, đồng hồ ảo).
- **I-P2** Path không thêm pass. Số lượt vẽ = số lượt `Path` sau gộp (tất định theo list và clip).
- **I-P3** Trên nền đặc và adapter thoả tiền đề của 3.14: ảnh GPU của một path = tham chiếu CPU của **cùng lưới** (cùng số mẫu)
  ≤ 3/255 ở pixel có mỗi mẫu nhận tối đa 2 lần trộn, và nằm trong khoảng trộn (6.1) ở pixel có nhiều lần trộn hơn; trừ pixel có
  mẫu không chắc (đếm; ≤ 1 % mẫu chỉ là cổng của tập golden). Mẫu nằm đúng trên cạnh quyết bằng luật hoà, không bị loại.
- **I-P4** Không path nào bị bỏ hay hoãn mà không đếm (`paths_dropped`, `paths_deferred`); `Err(Budget)` của offscreen khi
  và chỉ khi có `over_budget` (như hôm nay).
- **I-P5** Path không đổi (`PathId`, kiểu, scale) ⇒ không tessellate lại khi còn trong cache, kể cả khi kết quả là `Err`
  (`path_cache_misses` = 0 từ khung 2). Ngoại lệ: mục cỡ nay đã vừa chỗ thì tessellate lại để có lưới (3.4).
- **I-P9** Công tessellation một khung, tính bằng đơn vị của 3.5 và gồm cả kiểm trước, ≤ ngân sách + công của tối đa hai path
  đơn lẻ. Không phát biểu gì về ms.
- **I-P6** Byte cache sau mỗi khung ≤ `max(PATH_CACHE_BYTES, B_dùng)`, `B_dùng` = byte thực được hạch toán của tập dùng ở khung đó:
  `Σ (8·capacity(positions) + 4·capacity(indices) + PATH_ENTRY_BYTES)`, gồm cả mục lỗi và mục cỡ (3.4). Không suy `B_dùng` từ byte path
  của khung. Byte khung ≤ trần cứng ở mọi lần tạo buffer.
- **I-P10** Cache không giữ sống dữ liệu `Path` nào: thả bản `Path` cuối của ứng dụng là giải phóng nó (3.4).
- **I-P11** Hai bảo đảm riêng (3.5):
  - *hội tụ, có điều kiện*: list (gồm kiểu, clip), scale và cỡ đích không đổi, cửa sổ không chuyển sang `Hidden`, không path nào bị từ
    chối chỗ ⇒ mọi path có kết quả sau tối đa `N` khung, `N` = số path trượt cache ở khung đầu;
  - *redraw, không điều kiện*: trong mỗi chuỗi redraw, số khung bộ vẽ tự xin ≤ số path hoãn ở khung đầu chuỗi; mỗi đợt tự xin có
    ≤ `1 + MAX_CHAIN_RESTARTS` chuỗi (chuỗi mới khi tập khoá path đổi ở khung tự xin), nên số khung tự xin liền nhau luôn hữu hạn;
  - *ngoại lệ của hội tụ khi list đổi*: list đổi ở khung tự xin chỉ được đếm lại với `N` mới khi đợt chưa hết
    `MAX_CHAIN_RESTARTS` lần mở lại; ứng dụng đổi list liên tục sau lần mở thứ 4 thì phần path hoãn còn lại chờ khung do ứng
    dụng tự yêu cầu (khung đó mở đợt mới).
- **I-P7** `Auto`: pass không có path luôn 1 mẫu và không có attachment; pass có path 4 mẫu trừ khi N4; N4 ⇒ ảnh giống
  từng byte ảnh `Off` cùng list (I-7 của WP-MSAA).
- **I-P8** Lưới tô của lyon không chồng (bội mẫu = 1). **I-P8 là đích của b2; ở b1 có 2 ca đã biết** (PM, 2026-12-18): b1 kiểm
  I-P8 ngoài lưới có tam giác diện tích 0 hoặc cạnh chung cùng phía sau snap, và khẳng định đúng tập ca chồng đã biết; b2
  lọc tam giác suy biến/mảnh sau snap trong tessellation CPU rồi đổi lại thành test nghiêm ngặt (mục 10, b1 fix1).

## 5. Các bước (PR nhỏ, tuần tự trên L-DRAW trừ b0, b1)

Độ lớn gồm test: S < 300 dòng, M 300–700, L > 700. **Cổng chung mỗi bước** (khi home1 rảnh): lệnh CI của CLAUDE.md mục 2
trên home1 qua `remote-check.sh`, cộng `RUSTDOCFLAGS="-D warnings" cargo doc`, `generate_codemap --check`,
`check_boundaries.py`, `cargo check --target wasm32-unknown-unknown`, 0 dòng `SKIPPED:`, `SKIPPED-CAPABILITY:` chỉ theo
WP-MSAA 3.9. GPU chạy `MACON_REQUIRE_GPU=1 … --nocapture`, không `--ignored`.

Ràng buộc với WP-MSAA (C-P11): b0–b2 không cần mã MSAA. b3 bắt đầu sau khi WP-MSAA b2 (`samples`, `PerSamples`) đã merge;
b5 sau WP-MSAA b6 (cấu hình công khai) và b0 (kết quả scissor).

| Bước | Nội dung và tệp | Test đỏ trước | Cổng riêng | Cỡ |
|---|---|---|---|---|
| **b0** | **Dò/đo, cần home1; không đổi sản phẩm.** (1) `cargo test --release -p macon-engine --lib graphics::path::tests::stress -- --nocapture`: thời gian các ca có sẵn. (2) Bench tạm (module `cfg(test)` trong `src/graphics/`, **không commit**, như snippet ĐO-RAM): µs/đoạn, đỉnh/đoạn, chỉ số/đoạn cho polyline tô và nét (Butt/Miter, Round/Round) N = 1.000/10.000/100.000, chuỗi Bézier, ở tolerance 0,05 và 0,1, scale 1 và 2; trường hợp xấu nhất ở `MAX_CROSSING_PAIRS`, `MAX_FLATTEN_STEPS`. (3) ĐO-RAM: `size_of::<PathPrimitive>()`, `Primitive`. (4) Diện tích chồng (bội > 1) của lưới nét trong 6 ô golden. (5) Snap điểm con (`b`), luật hoà (dò bằng bốn ca cạnh của 3.14) của llvmpipe, và WARP qua CI (vị trí mẫu: WP-MSAA b0 đã đo, dùng lại phép dò); sai số của **một** lần trộn sRGB 8 bit so với giá trị thực (`ε_q` của 6.1). (6) µs theo `n`, `steps`, `pairs`, `tests` và phí nền mỗi lần trượt để chốt trọng số và `FRAME_TESSELLATION_UNITS` (3.5); khung nhiều path trượt cache (mục 7) | Không có mã sản phẩm để đỏ | Log có tên lượt và `REMOTE_EXIT=0`; số ghi vào mục 10; **ngưỡng mục 7 chốt và commit trước b1**; `git diff` của `crates/` rỗng | S |
| **b1** | Tham chiếu CPU (L-CPU, chỉ test): `graphics/golden_cpu.rs` (hoặc `graphics/path_ref.rs` `cfg(test)`): mẫu 16/4/1, rasterize như 3.14 (snap `1/2^b`, hàm cạnh nguyên, luật hoà, mẫu không chắc), đếm bội, trộn từng tam giác tại từng mẫu (6.1); oracle số vòng quấn độc lập (6.4); golden CPU mới `path_msaa4_*`, `path_aliased_*` (6.2, **PM duyệt từng ảnh trước khi commit**) | `four_sample_reference_counts_the_standard_positions` (nửa mặt phẳng biết trước), `aliased_reference_samples_the_pixel_centre`, `fill_meshes_never_overlap` (bội = 1, 2.000 lưới ngẫu nhiên), `winding_oracle_agrees_with_lyon_away_from_edges`, `msaa4_vs_16_point_statistics_are_recorded` (số của 6 ô, nối 6.1), bốn ca cạnh của 3.14 (gồm `shared_diagonal_counts_each_centre_once`), `uncertain_samples_stay_under_one_percent_per_mode` (6 ô × 4 scale, X4 và Off), `per_sample_blend_counts_overlap_twice` (pixel bội 2/1/1 của ca tự cắt 6.1), `same_side_shared_edge_is_a_boundary_edge`, `edge_function_is_exact_at_the_coordinate_limit` (`i128`, ±1e7 px), `blend_interval_contains_every_rounding`, `alpha_channel_is_stored_linear` | Tổng `tests/golden/cpu/` < 100 KiB (vượt ⇒ dừng, hỏi PM, không sửa trần); ảnh mới nộp PM | M |
| **b2** | Phần CPU của bộ vẽ path, chưa nối vào `draw.rs`: mới `gpu/path.rs` (`PathKey`, `PathCache` LRU, tolerance hiệu lực, cull, ghi đỉnh NDC/chỉ số đã cộng gốc/bản ghi), `gpu/paint.rs` (`push_record`, `encode_translated`), `graphics/path.rs` (`PathId`, `Path::eq` lối tắt, hộp bao `pub(crate)`, đồng hồ công trong `overlapping_pairs`) | `cache_hits_on_the_same_arc_and_misses_on_a_new_one`, `cache_key_separates_scale_and_style`, `cache_stays_within_cap_or_working_set`, `cache_never_keeps_path_data_alive`, `cache_charges_capacity_and_entry_overhead`, `pinned_error_and_size_entries_are_charged`, `a_cached_mesh_refused_for_a_frame_keeps_only_its_size`, `a_new_path_never_hits_a_dead_paths_entry`, `huge_path_gets_a_coarser_tolerance_not_an_error`, `culled_path_is_never_tessellated`, `vertices_carry_the_offset_and_rebased_indices`, `translated_gradient_header_matches_a_translated_gradient` (so `sample`), `frame_budget_defers_misses_and_counts_them`, `first_miss_of_a_frame_always_runs`, `failed_tessellation_is_cached_and_not_rerun`, nhóm hội tụ và nhóm hạch toán của 3.5 (3.4, 3.5) | Thuần CPU; không đổi hành vi (A/B không cần); PA-33 chạy tay, `a_new_path_never_hits_a_dead_paths_entry` phải đỏ (3.4) | M |
| **b3** | API công khai + vẽ 1 mẫu, màu đặc: `display_list.rs`, `graphics/path.rs` (`PathStyle`, bỏ `allow(dead_code)`), `gpu/batch.rs` (`BatchKind::Path`), `gpu/pipeline.rs` (`create_path_pipeline`), mới `gpu/path.wgsl`, `gpu/draw.rs` (nhánh `add_list`, byte lớp, `encode_pass` với `draw_indexed`), `gpu/paint.rs` (layout dùng chung), `resource/mod.rs` (`paths_dropped`), `gpu/context.rs` (`drop_mark`), `damage/model.rs`, nhánh path của `add_list` gọi `record_leaf` với hộp bao lưới (3.12), kênh "xin khung tiếp" cho path hoãn (3.5); `SDK.md`, `RELEASE_NOTES.md`, CODEMAP | `path_cells_match_the_aliased_reference` (6 ô × 4 scale, `tests/offscreen/path.rs`), bốn ca cạnh của 3.14 ở `Off`, `half_snap_edge_matches_one_snap_state`, `many_faint_layers_stay_in_the_blend_interval`, `path_free_lists_create_no_path_pipeline`, `two_paths_share_one_draw_and_keep_colours`, `short_budget_drops_a_path_and_errs`, `nan_stroke_width_drops_without_error`, `huge_coordinates_are_counted_not_panicking`, `offset_moves_the_mesh_not_the_cache`, `path_in_headless_matches_offscreen`, `retained_equals_direct_with_paths_off`, `changed_loose_path_damages_its_mesh_bounds`, `deferred_paths_appear_within_the_bound`, `self_requested_redraws_stop_within_the_bound`, `offscreen_ignores_the_frame_budget` | **A/B `rt1_ab` 82/82 giống từng byte với `main`** + bộ đếm I-P1; **F == D từng byte với path ở `Off`**; golden 17 GPU và 8 CPU không đổi; doctest `PathPrimitive` | L |
| **b4** | Paint trên path: `gpu/path.rs`, `gpu/path.wgsl` (nhánh gradient), `gpu/draw.rs` (thứ tự quyết định 3.8: chỗ bản ghi trước gradient), móc `#[cfg(test)]` đặt `byte_cap` | `gradient_path_matches_the_reference` (golden `path_paint_*`), `gradient_follows_the_offset`, `path_gradient_falls_back_to_colour` (trần stop, ngân sách, device không hỗ trợ qua móc chỉ-test), `semi_transparent_gradient_stroke_crossing` (giá trị tính ở 6.1), `paint_buffer_with_31_bytes_left_drops_the_path`, `paint_buffer_with_32_bytes_left_draws_a_solid_record` | A/B 82/82; `effects_skipped`, `paths_dropped` đúng số | M |
| **b5** | MSAA: cờ "lớp có path", `Msaa::Auto` nếu Q-P3 duyệt (`graphics/msaa.rs`), `choose_samples` theo pass, pipeline 4x lười cho pass có path | `path_cells_match_the_msaa4_reference` (`X4` và `Auto`), bốn ca cạnh của 3.14 và `half_snap_edge_matches_one_snap_state` ở `X4`, `degrading_to_one_sample_redraws_every_path` (xanh ngay tới khi E-D3b có P/C: canh chừng, WP-MSAA 6.5), `auto_gives_attachments_only_to_path_layers` (`targets_created`), `root_samples_decide_the_retained_path` và `auto_path_only_in_a_child_viewport_keeps_the_root_single_sampled` (CPU, 3.10), `auto_path_free_frames_equal_off` (A/B 82/82 ở `Auto`), `auto_short_budget_draws_paths_aliased_and_counts_once` (ảnh = `Off`, `effects_degraded` = 1), clip 4x theo WP-MSAA 3.9 | Thống kê so 16 điểm trong ngân sách 6.1; số dòng `msaa-scissor-leak` báo theo adapter | L |
| **b6** | Damage và `R` phần còn lại (biên lưới và F == D ở `Off` đã có từ b3): segment, `X4`, P, bộ đếm so nội dung | `changed_path_in_segment_damages_only_its_bounds`, `retained_equals_direct_with_paths_x4`, `a_four_sample_root_pass_never_takes_the_partial_path`, `unchanged_path_arc_skips_content_compare` (bộ đếm so) | Ảnh F == D từng byte | M |
| **b7** | Ngẫu nhiên GPU ≥ 2.000 ca + oracle CPU: `tests/offscreen/path_random.rs`, `src/offscreen/path_tests.rs` (móc nội bộ) | — | 6.4 | L |
| **b8** | Kit đột biến `changes/WP-PATH-mutations/run.py` (theo kit RT1) | — | 6.5: ≥ 15 KILLED | M |
| **b9** | Commit 1: quy tắc đo (dùng lại WP-MSAA 7.3) và chế độ `path` của `examples/frame_report.rs`, đăng ký **trước** khi đo. Rồi đo; kết quả vào mục 10 | test của parser (nếu đổi) | Mục 7 | M |

**Phương án lùi.** b0–b2 vô hại khi dừng. b3 công khai API cùng lúc vẽ được (bài học G-3 của WP-GRAD). Nếu `Auto` không
được duyệt, b5 chỉ kiểm path ở `X4`, mặc định giữ `Off`.

## 6. Kiểm chứng

### 6.1 Sửa cổng ≤ 3/255 (đề xuất, Q-P5)

| Cổng | So với | Dung sai | Loại trừ | Bằng chứng khả thi |
|---|---|---|---|---|
| **G-1** path ở `X4`/`Auto` | tham chiếu CPU **cùng lưới, cùng 4 vị trí** `(6,2) (14,6) (2,10) (10,14)`/16, rasterize như 3.14 (snap, hàm cạnh nguyên, luật hoà), trộn từng tam giác tại từng mẫu (định nghĩa ở dưới) | ≤ 3/255 mọi kênh khi mỗi mẫu nhận ≤ 2 lần trộn; nhiều hơn: ≤ 3/255 **hoặc** trong khoảng trộn ± 1 (ở dưới). **0 pixel ngoài dung sai** | pixel có mẫu không chắc (3.14), đếm; trên tập golden: ≤ 1 % **mẫu X4** cách cạnh biên ≤ 1 px | A.7: lệch ≤ 2 sau 2 lần trộn, cộng resolve ≤ 1 (WP-MSAA mục 10) |
| **G-2** path ở `Off` | tham chiếu CPU cùng lưới, 1 mẫu ở tâm, rasterize như 3.14 | như G-1, 0 pixel ngoài dung sai | như G-1; trên tập golden: ≤ 1 % **tâm pixel** cách cạnh biên ≤ 1 px (tâm nằm đúng trên cạnh: luật hoà, không loại) | mỗi pixel là mực hoặc nền (màu đặc) |
| **G-3** chuẩn nhìn mắt | golden 16 điểm có sẵn `path_*` | không phải dung sai từng pixel. Tập `P` = pixel mà G-1 **không** loại (cùng tập với G-1). (a) pixel của `P` mà 16 điểm phủ 0 hoặc 16 **và** 4 mẫu cùng phủ: ≤ 3/255; (b) pixel của `P` mà 16 điểm phủ một phần: trung bình lệch ≤ `m₄(P) + 3`, lớn nhất ≤ `M₄(P) + 3`, với `m₄(P)`, `M₄(P)` = thống kê **tham chiếu 4 mẫu so 16 điểm trên cùng lưới, trên đúng tập `P`**, tính tất định cùng lần chạy | pixel G-1 loại (không tính vào cả hai vế) | suy từ G-1 (6 ô dùng mực đục, alpha 1, nên không tích luỹ sai số trộn và luôn thuộc ca 3/255): mỗi pixel của `P` có `|GPU − ref₄| ≤ 3` mỗi kênh ⇒ `|d(GPU, 16) − d(ref₄, 16)| ≤ 3` (bất đẳng thức tam giác, chuẩn max kênh) ⇒ trung bình và lớn nhất lệch ≤ 3 |
| **G-4** gradient trên path | tham chiếu G-1 (hoặc G-2 ở `Off`) với màu nguồn mỗi tam giác = `sample(tâm pixel)` cho **mọi mẫu của pixel**, trộn source-over theo bội tại từng mẫu rồi resolve (định nghĩa ở dưới) | như G-1 | **hợp** của mặt nạ G-1/G-2 và pixel gần điểm gián đoạn của gradient (quy tắc WP-GRAD 2.6), báo một con số chung | như G-1 + WP-GRAD; ca tự cắt tính được ở dưới |

- **Phép trộn tham chiếu (G-1, G-2, G-4)**: mỗi mẫu `s` bắt đầu bằng màu nền (mã sRGB 8 bit như đích). Duyệt tam giác theo
  thứ tự chỉ số (thứ tự GPU vẽ trong một `draw_indexed`); tam giác phủ `s` (3.14) trộn
  `dst = src + (1 − src.a) × dst` trong Linear premultiplied, rồi lưu lại 8 bit đúng như attachment `Rgba8UnormSrgb`: RGB là mã
  sRGB, **alpha tuyến tính**. `src` = màu bản ghi (màu đặc) hoặc `sample(tâm pixel)` của gradient: fragment shader chạy một lần mỗi pixel
  mỗi tam giác ở tâm (không sample shading, 3.7), nên mọi mẫu được tam giác đó phủ nhận cùng một `src`. Resolve: trung bình
  Linear của các mẫu, mã hoá 8 bit. **Không** dùng `độ phủ × màu`: ở chỗ nét chồng, hai tam giác alpha 0,5 cho alpha 0,75,
  còn nhân độ phủ hình học cho 0,5 (bản đầu sai ở đây, và 3.8 viết theo bản đầu: đã sửa).
- **Khoảng trộn (nhiều lớp).** Lập luận "mỗi bước lệch rất ít nên tổng ≤ 3" không đúng khi trộn nhiều lần. Nếu mỗi lần trộn
  lệch tối đa `ε`, tổng bị chặn bởi `ε·[1 − (1 − α)^m]/α`: hệ số 1,5 ở `α = 0,5, m = 2`, nhưng **63,4** ở `α = 0,01, m = 100`.
  Lượng tử 8 bit còn làm màu **đứng lại** trước khi tới đích, và chỗ đứng phụ thuộc cách làm tròn. Tính (A.7), trắng
  `α = 0,01` trên nền 0,1: sau 100 lớp, tham chiếu 8 bit ra 212 và đứng ở đó; chỉ xê dịch ngưỡng làm tròn `±0,1` mã đã cho
  204..219. Sau 400 lớp phép tính số thực ra 253.

  Cách so: tham chiếu chạy thêm hai lần, ngưỡng làm tròn dời `−ε_q` và `+ε_q`, cho `lo` và `hi` tại từng mẫu. Phép trộn đơn điệu
  theo `dst`, nên mọi cách làm tròn có sai số trong `±ε_q` đều rơi vào `[lo, hi]`. Pixel qua khi lệch ≤ 3/255 so với tham chiếu,
  **hoặc** nằm trong `[resolve(lo) − 1, resolve(hi) + 1]`. `ε_q = 0,1` mã là **giả định**, b0 đo (bảng chưa kiểm). Với giả định
  đó, lệch lớn nhất trên lưới thử là 1, 2, 3, 4 mã sau 1, 2, 3, 4 lần trộn: 3/255 (gồm 1 của resolve) chỉ có bằng chứng cho
  **≤ 2 lần trộn**. Đây không phải nới dung sai chung: pixel ≤ 2 lần trộn vẫn 3/255, và test in số pixel chỉ qua nhờ khoảng.
  Số lần trộn đếm **mọi** lần trộn lên mẫu đó, kể cả từ nhiều path chồng nhau, không chỉ bội trong một lưới; một lớp alpha 1
  ghi đè hết nên đếm lại từ đó.
- **Ca nhiều lớp** (`many_faint_layers_stay_in_the_blend_interval`, b3): 400 path chữ nhật `α = 0,01` chồng khít, trắng trên nền
  tối và tối trên nền trắng; GPU phải trong khoảng. Tham chiếu trộn số thực không lượng tử (253) nằm ngoài khoảng nên bị bắt.
- **Ca tự cắt tính được** (`semi_transparent_gradient_stroke_crossing`, b4, mọi chế độ; tính, phụ lục A.5): nét qua
  `(10,10) → (50,50) → (50,10) → (10,50)` dp, rộng 8, `Butt`, scale 1, gradient tuyến tính `(10,0) → (50,0)` từ sRGB
  `(1,0,0)` alpha 0,5 tới `(0,0,1)` alpha 0,5, nền 0,1 đặc. Pixel `(29,29)` (bội 2 ở cả bốn góc pixel, `t = 0,4875`):
  mong đợi `[167, 8, 163]` (số thực) / `[167, 9, 164]` (lưu 8 bit mỗi lần trộn); cách cũ `độ phủ × sample` cho
  `[140, 16, 137]` (lệch 27). Pixel bội 1: `(19,19)` → `[167, 16, 99]`, `(40,19)` → `[99, 16, 167]` (ba cách trùng nhau).
  Test đòi GPU ≤ 3/255 so số "lưu 8 bit", và tham chiếu CPU đếm bội từ **lưới thật** của lyon tại ba pixel đó đúng 2, 1, 1
  (nếu lyon chèn thêm tam giác chồng ở giữa đoạn thẳng thì ca này đỏ ở b1: ghi lại, chọn pixel khác, không nới).
- Không nới: 3/255 giữ như mọi golden ở pixel ≤ 2 lần trộn; số pixel loại luôn được đếm, có trần trên tập golden (3.14);
  ngân sách G-3 suy từ G-1 trên cùng tập. G-3 không bắt thêm lỗi nào ngoài G-1 (nó là hệ quả); nó ghi số nhìn mắt cho PM và bắt lỗi của chính bộ so (tập pixel lệch,
  thống kê tính sai). Bản đầu ghi trung bình `m₄ + 1` mà không có chứng minh: sai, đã bỏ.
- Số dự kiến của G-3 (b) từ mô hình nửa mặt phẳng (2.4, mực golden; A.5): tham chiếu 4 mẫu so 16 điểm trung bình 17,09, lớn
  nhất 71; GPU mô hình (lưu 8 bit mỗi mẫu) so 16 điểm trung bình 17,20, lớn nhất 71; lệch từng pixel giữa hai số trong
  `[−1, 1]`, trung bình 0,112. Số thật của 6 ô sẽ khác (đường cong, nét 0,5 dp ở 1x mảnh hơn 1 px: mẫu có thể trượt cả
  pixel); b1 tính số thật.
- Bằng chứng biết đỏ: đột biến PA-1, PA-11, PA-25 (6.5) phải đỏ ở G-1/G-2.

### 6.2 Golden mới (PM duyệt từng ảnh; không ai chạy `MACON_UPDATE_GOLDEN` trước khi được duyệt)

| # | Tệp (`tests/golden/cpu/`) | Nội dung | Số mẫu | Bước |
|---|---|---|---|---|
| 1–4 | `path_msaa4_{1x,1_25x,1_5x,2x}.png` | 6 ô của `path_*` (cùng lưới, cùng màu) | 4 vị trí chuẩn | b1 |
| 5–8 | `path_aliased_{1x,1_25x,1_5x,2x}.png` | 6 ô như trên | 1 (tâm) | b1 |
| 9–10 | `path_paint_msaa4_{1x,2x}.png` | sao EvenOdd gradient tuyến tính Repeat, blob gradient xuyên tâm có alpha, zigzag nét gradient, có `offset` lẻ | 4 | b4 |
| 11 | `path_paint_aliased_1x.png` | như 9 | 1 | b4 |
| 12 | `path_alpha_msaa4_1x.png` | tô alpha 0,5 có lỗ (EvenOdd, NonZero ngược chiều); nét alpha 0,5 tự cắt và nối Miter/Round: **cho thấy trộn hai lần** (C-P7) | 4 | b1 |
| 13 | `path_extreme_msaa4_1x.png` | hình nhỏ hơn 1 px, nét 0,25 px, đoạn độ dài 0, điểm lặp, đường con một điểm xen kẽ, toạ độ lẻ 1/3 px | 4 | b1 |

- **Trạng thái (2026-12-18): #1–#13 đã commit, PM duyệt từng ảnh.** #9–#11 duyệt 2026-12-18, commit `51df52a` cùng test so
  `path_reference_matches_paint_goldens` (`graphics/path_ref.rs`; ảnh của `paint_cells_frame`, `CPU_TOLERANCE`, ngoại lệ 5‰,
  không mặt nạ): đúng byte ứng viên, chép nhị phân, không sinh lại. `path_paint_msaa4_1x.png` 120×80, 5.038 B, SHA-256
  `55e3c9a590319e1213c63c48b44c2507ad6ccb9ba5d03d85daa83bb42292ca41`; `path_paint_msaa4_2x.png` 240×160, 12.214 B,
  `f01a76f8421ead4fdea542932c10d30655d3b480c9b6e2b6f93fe9fb6fc5ad75`; `path_paint_aliased_1x.png` 120×80, 3.567 B,
  `579d7bdcd987a34c7f79121e673058137d08c16367da32d54abaa12ef7396887`. Thư mục `tests/golden/cpu/`: 21 tệp, 84.000 B
  (82,0 KiB) < 100 KiB.
- Golden có sẵn: 17 GPU, 4 `gradient_*`, 4 `path_*`: **không đổi tệp nào** (`path_*` giữ làm chuẩn nhìn mắt, G-3).
- Không thêm golden GPU (`tests/golden/*.png`): GPU so với tham chiếu CPU.
- Cỡ: bộ `path_*` hiện tại 13.696 B (đếm từ tệp); hai bộ mới cùng nội dung ≈ 27 KB, 5 tệp còn lại ước 10–20 KB ⇒ tổng
  thư mục ước 83–93 KB < 100 KiB (ước lượng; vượt ⇒ dừng, hỏi PM).
- Quy trình nộp: ảnh, ảnh phóng 8× vùng mép, ảnh hiệu với `path_*` 16 điểm, số pixel và lệch lớn nhất; commit golden tách
  riêng.

### 6.3 A/B byte-exact: khung không path giống hệt `main`

`rt1_ab` (82 ảnh, `tests/offscreen/rt1_ab.rs`) trên `main` và trên nhánh, cùng máy, SHA-256 từng ảnh: **82/82 giống**, ở b3,
b4, b5 (cả `Off` và `Auto`), b6 và cây cuối. Kèm so số pass, lượt, `instance_bytes`, `buffers_created`, submit,
`targets_created`, byte giữ, và bộ đếm "pipeline đã tạo" (không pipeline path nào). Thêm vào cảnh `rt1_ab` một list có path
**không** được (đổi baseline); ca có path nằm ở `tests/offscreen/path.rs`.

### 6.4 Mô hình tham chiếu CPU ngẫu nhiên (b1 CPU, b7 GPU)

- **Bộ sinh** (seed cố định, in seed và chỉ số ca khi lỗi): đa giác sao `{n/k}` tự cắt; lỗ lồng hai chiều; chuỗi Bézier bậc
  2/3; đoạn độ dài 0, điểm lặp, thẳng hàng gập ngược, đường con một điểm xen kẽ; hình nhỏ hơn 1 px; nét 0,1–40 dp, mọi
  `LineJoin`/`LineCap`, miter limit 1–50; `offset` lẻ; scale 1/1,25/1,5/2; clip lồng; màu đặc (đặc và alpha), gradient;
  toạ độ tới `MAX_PATH_COORD` với scale đẩy tới `MAX_PIXEL_COORD` (ca `InvalidPath` có đếm); trường `StrokeStyle` công khai
  bị gán NaN/∞/âm. NaN/∞ ở toạ độ và path rỗng: `PathBuilder` từ chối (kiểm ở
  `graphics/path.rs:127-142`; test có sẵn `rejects_empty_single_point_and_coincident_paths`, `:1006`), nên không vào được
  display list.
- **Oracle 1 (GPU = tham chiếu cùng lưới):** G-1/G-2/G-4, ≥ 2.000 ca GPU (4 scale × ≥ 500), nhiều ca mỗi `render`. Bộ sinh thêm
  toạ độ ở giữa hai nút snap và cụm hàng trăm lớp alpha nhỏ. In tỉ lệ loại gộp, tỉ lệ lớn nhất của một ca, và số pixel chỉ qua nhờ
  khoảng trộn.
- **Oracle 2 (lưới = hình, độc lập với lyon):** tô: số vòng quấn của path làm phẳng ở `τ_o = 0,01` px tại từng mẫu, theo luật tô.
  Nét `Round/Round`: trong ⇔ khoảng cách tới đường tâm (cũng làm phẳng ở `τ_o`) ≤ w/2; kiểu khác chỉ so mẫu cách đầu mút và chỗ
  nối > `w × miter_limit`. CPU, mọi job CI. Mẫu cách biên **của oracle** hơn khoảng an toàn phải khớp lưới **100 %**:
  - tô: `tolerance hiệu lực + τ_o + r + ρ`; nét: `2 × tolerance hiệu lực + τ_o + r + ρ` (một lần cho đường tâm, một lần cho cung
    nối/đầu tròn); `ρ = 2^−23 × max |toạ độ|` cho đỉnh `f32`.
  - Oracle cũng là xấp xỉ, nên hai đường có thể lệch về hai phía của đường thật: cách nhau tới 0,06 px ở tolerance 0,05. Ngưỡng của
    bản trước (`tolerance hiệu lực + r` = 0,0555 ở `b = 8`) nhỏ hơn thế, tức có thể đỏ oan (tính, A.6).
  - Mẫu trong khoảng an toàn không so, chỉ đếm. Giả định: lyon làm phẳng trong đúng tolerance đã xin, tính theo từng điểm dọc
    đường cong; b1 đỏ thì tìm ca nhỏ nhất và ghi lại, không nới. Oracle có chứng nhận (chia đường cong tới khi phân định được
    từng mẫu) tốt hơn nhưng để sau.
  - b1 fix1 (mục 10): giả định trên đúng với tô và nét kiểu khác, sai với nét `Round/Round` của lyon 1.0.23. Lưới nét đặt
    miter không giới hạn ở mỗi bước làm phẳng quay dưới 90°, và tam giác nối đỉnh phía trong ở chỗ nối phủ ra ngoài nét; độ
    lệch không phụ thuộc tolerance. Oracle giữ nguyên; các mẫu lệch đã biết được khẳng định đúng tập
    (`known_round_stroke_mismatches_are_exactly_the_recorded_ones`), là phát hiện sản phẩm chờ PM. Bộ ngẫu nhiên b7 so tập
    đó **theo danh tính từng mẫu** (scale, ca, lớp, chế độ, x, y, chỉ số mẫu, chiều; 22 mẫu) từ b7 fix1, không theo số mẫu
    mỗi lớp: một mẫu lệch dời chỗ trong cùng lớp và cùng chiều cũng đỏ.
- **Oracle 3 (bộ đếm):** `paths_dropped`, `over_budget`, `effects_skipped` đúng lớp ca (3.15); không panic; ảnh hữu hạn.
- **Oracle 4 (bội):** lưới tô bội = 1 (I-P8; đích của b2, ở b1 có 2 ca đã biết); lưới nét: báo phần trăm mẫu bội > 1
  (không cổng, số vào mục 10).

### 6.5 Kit đột biến (≥ 15; dự kiến 44)

Kit `changes/WP-PATH-mutations/run.py` theo kit RT1 (`changes/WP-RT1-mutations/run.py`): chạy trên home1, cây không có
`.git`, vá trong bộ nhớ, khớp đúng một lần, khôi phục ở `finally`, nền phải `PASS`, nhóm tiến trình riêng có timeout;
`KILLED` chỉ khi panic ở dòng `assert*!` của tệp oracle đã khai; lỗi validation của wgpu là `INFRA_ERROR`.

| # | Đột biến | Oracle phải đỏ |
|---|---|---|
| PA-1 | Đổi chỗ ánh xạ `NonZero`/`EvenOdd` | G-1/G-2 ô sao |
| PA-2 | Không nhân `scale` vào độ rộng nét | G-1 ô zigzag ở 1,25–2x |
| PA-3 | Bỏ `offset` khi ghi đỉnh | `offset_moves_the_mesh_not_the_cache` |
| PA-4 | Cộng `offset` hai lần (cache lưu lưới đã dịch) | như trên, khung 2 |
| PA-5 | Khoá cache bỏ `scale` | `cache_key_separates_scale_and_style`, render 1x rồi 2x |
| PA-6 | Khoá cache bỏ kiểu (tô/nét cùng `Arc`) | như trên |
| PA-7 | Bỏ thu hồi LRU | `cache_stays_within_cap_or_working_set` |
| PA-8 | Không cộng gốc chỉ số | `two_paths_share_one_draw_and_keep_colours` |
| PA-9 | Số bản ghi lệch 1 | như trên |
| PA-10 | Màu bản ghi không nhân alpha | G-1 ca alpha, golden 12 |
| PA-11 | `cull_mode: Back` | G-1/G-2 (lyon trộn chiều tam giác) |
| PA-12 | Lượt `Path` không đặt scissor | test clip |
| PA-13 | Gộp lượt `Path` qua đổi clip | test clip |
| PA-14 | Byte path không vào `LayerBuild::used()` | `short_budget_drops_a_path_and_errs`, trần cứng giữa khung |
| PA-15 | Path bỏ không cộng `over_budget` | như trên (offscreen phải `Err`) |
| PA-16 | `InvalidPath` cộng `over_budget` | `nan_stroke_width_drops_without_error` |
| PA-17 | Cull nét không nở theo độ rộng | ca nét sát cạnh clip |
| PA-18 | Không nâng tolerance cho path rất lớn | `huge_path_gets_a_coarser_tolerance_not_an_error` |
| PA-19 | Biên damage là hộp điểm điều khiển, không nở theo nét | `changed_path_in_segment_damages_only_its_bounds` |
| PA-20 | `Path::eq` trả `true` khi khác `PathId` mà không so nội dung | damage: path đổi nội dung không có damage |
| PA-21 | `Auto` bỏ qua cờ có path (mọi pass 4x) | `auto_gives_attachments_only_to_path_layers` |
| PA-22 | `Auto` không đặt cờ (pass có path 1 mẫu) | `path_cells_match_the_msaa4_reference` |
| PA-23 | Gradient không dịch theo `offset` | `gradient_follows_the_offset` |
| PA-24 | Gradient lùi vẽ trong suốt thay `color` | `path_gradient_falls_back_to_colour` |
| PA-25 | NDC không lật trục y | mọi golden path |
| PA-26 | Kiểm chỗ bản ghi 32 B sau gradient (hoặc bỏ hẳn) | `paint_buffer_with_31_bytes_left_drops_the_path` |
| PA-27 | Tham chiếu/bộ vẽ gradient dùng `độ phủ × sample` thay trộn theo bội | `semi_transparent_gradient_stroke_crossing` |
| PA-28 | Bỏ ngân sách công cộng dồn (mọi path trượt đều chạy) | `frame_budget_defers_misses_and_counts_them` |
| PA-29 | `Err` không vào cache | `failed_tessellation_is_cached_and_not_rerun` |
| PA-30 | Nhánh path của `add_list` gọi `record_leaf(None)` khi đã vẽ | `retained_equals_direct_with_paths_off` |
| PA-31 | Tham chiếu coi điểm trên cạnh là "trong" ở mọi cạnh (bỏ luật hoà) | `shared_diagonal_counts_each_centre_once`, `vertical_edges_through_pixel_centres` |
| PA-32 | LRU thu hồi cả mục dùng ở khung này (bỏ ghim) | `an_oversized_mesh_does_not_starve_the_next_path`, `a_working_set_above_the_cap_converges` |
| PA-33 | Khoá bằng địa chỉ `Arc` thay `PathId` (bản vá gọi `cache_address`, 3.4) | `a_new_path_never_hits_a_dead_paths_entry`, với hai `PathId` khác nhau có cùng địa chỉ giả; đỏ ở bước 3 của test |
| PA-34 | Đếm cặp không tính công, không dừng theo ngân sách | `overlap_count_stops_at_the_remaining_budget` |
| PA-35 | Bỏ ngoại lệ `DEFER_MAX` | `a_changing_list_does_not_starve_an_old_miss` |
| PA-36 | Bỏ van redraw | `self_requested_redraws_stop_within_the_bound` |
| PA-37 | Cạnh dùng hai lần luôn là cạnh trong, không xét phía | `same_side_shared_edge_is_a_boundary_edge` |
| PA-38 | Hàm cạnh của tham chiếu dùng `i64` quấn vòng | `edge_function_is_exact_at_the_coordinate_limit` |
| PA-39 | Tham chiếu trộn số thực, chỉ lượng tử một lần ở cuối | `many_faint_layers_stay_in_the_blend_interval` |
| PA-40 | Tham chiếu lưu alpha bằng mã sRGB | `alpha_channel_is_stored_linear` |
| PA-41 | Khoảng trộn chỉ dời ngưỡng ở lần trộn cuối | `blend_interval_contains_every_rounding` |
| PA-42 | `msaa` gửi bộ chọn đường là "có pass nào 4 mẫu" thay vì số mẫu của pass gốc | `auto_path_only_in_a_child_viewport_keeps_the_root_single_sampled` |
| PA-43 | Bước 3 của ngân sách so cả `u` thay vì `u_lyon` | `a_miss_is_deferred_only_for_the_work_left` |
| PA-44 | Mục lỗi, mục cỡ tính 0 byte vào cache | `pinned_error_and_size_entries_are_charged` |

Đột biến chỉ wgpu hay `debug_assert` bắt ghi là khoảng trống, không tính.

### 6.6 Adapter

| Adapter | Chạy ở | Trong WP |
|---|---|---|
| llvmpipe LLVM 15.0.7 | home1 | mọi cổng, ngẫu nhiên, đột biến; clip 4x theo nhánh "lọt" (WP-MSAA 3.9); cắt tam giác theo khối cắt (**đo** b7 fix1, 3.14 tiền đề 4) |
| lavapipe của CI | job `gpu-linux` | cổng `tests/offscreen.rs`; ngẫu nhiên b7 ở bước lib (log b7: cùng tập pixel lệch như home1 với mô hình không cắt, tức cùng cách cắt; phép dò cắt chạy từ b7 fix1) |
| WARP | job `check` Windows | snap 8 bit và top-left dự kiến (D3D bắt buộc); `b`, luật hoà theo b0; cắt tam giác: phép dò chạy từ b7 fix1, chưa đọc số (job không `--nocapture`) |
| cả ba adapter trên | WP-MSAA b0 | vị trí 4 mẫu **đã đo**: đúng bảng chuẩn |
| RTX 5060 | tay | vị trí mẫu, `b`, luật hoà phải dò trước khi tin G-1 ở đó; ms: nợ #116 |
| Web | chỉ biên dịch | nợ chung |

## 7. Ngân sách và cách đo

Ngưỡng có nhãn "đề xuất" được **chốt ở b0** (sau số đo, trước b1) và commit vào mục này; sau đó không nới. Không đạt ⇒
dừng bước, tìm nguyên nhân hoặc đề xuất hạ trần cho PM; không đổi ngưỡng.

| Đại lượng | Ngưỡng | Cách đo | Trạng thái |
|---|---|---|---|
| Khung không path: ảnh, bộ đếm | 82/82 giống `main`; I-P1 | 6.3 | tất định, mọi bước từ b3 |
| Khung không path: CPU `render` p50 | ≤ +2 % so `main`, ba kết luận, hai lượt | ABBA theo WP-MSAA 7.3 (`tải_ngoài`, `NOISE = 0.03`, `LOAD = 1.0`, `changes/WP-RT1-perf/parse.py:44-45`), 7 khoá `render:*`, `vp:render:M*`; "chưa đủ dữ liệu" không phải là đạt | b9: **chưa đủ dữ liệu** (3/7 khoá đạt, 4 không phân giải, 0 không đạt; trung vị A/B −0,68..+1,65 %; mục 10, b9). `Auto` một lượt: chưa đủ dữ liệu (3/7 đạt, 0 không đạt). b9 fix1: không đo thêm, 8/9 cặp (lượt, khoá) không phân giải do IQR A/A' vượt ±2 %, không do thiếu vòng (mục 10, b9 fix1). **Đo lại 2026-12-23** (thay kết luận trên): `Off` hai lượt vẫn **chưa đủ dữ liệu** (5/7 đạt, 0 không đạt; trung vị A/B −1,27..+0,81 %); `Auto` một lượt vẫn **chưa đủ dữ liệu** (6/7 đạt, 0 không đạt; −0,69..+0,31 %) |
| Bộ nhớ khung của path | đúng `12·V + 4·I + 32` + byte paint mới | bộ đếm `path_vertices`, `path_indices`, `instance_bytes` | tất định, b3; b9 fix1 (`pfix1`, `pfix2`): khớp ở H1..H3 |
| Ví dụ: nét polyline 10.000 đoạn (Miter/Butt, rộng 2) | **đo b0**: V = 30.665, I = 63.351 ⇒ 621.416 B ≈ 0,59 MiB mỗi khung (ước cũ theo dải 2 đỉnh mỗi điểm: V ≈ 20.002, I ≈ 60.000, 0,46 MiB) | bench b0 (mục 10) | đã đo |
| Cache CPU | ≤ `max(PATH_CACHE_BYTES = 8 MiB, B_dùng)`, byte hạch toán thật (I-P6; đề xuất, Q-P19) | `path_cache_bytes` sau chuỗi thao tác ngẫu nhiên, gồm path lỗi và path bị từ chối chỗ | tất định |
| Tessellation khi trượt cache | **chốt**: nét Butt/Miter của polyline ≤ 2 µs/đoạn (đo 0,12–0,14 ở 1.000–100.000 đoạn). **Đề xuất đổi** (PM duyệt): bỏ "tô ≤ 1 µs/đoạn" và "nét Bézier ≤ 2 µs/đoạn" (đo: tô 0,63–24 µs/đoạn polyline, 3,6–33 Bézier; nét Bézier tới 2,35), thay bằng: mọi ca bench có `ns đo ≤ u` của mô hình công (khối dưới bảng) | bench b0; b9 (7.1): Δ p50 `encode_ns` (khối `miss` − khối `hit`) / số đoạn của `frame_report path`, và probe kit đo thẳng `Path::tessellate` (ns) so với `tessellate_units`; `tessellate_ns` chưa cài | nét polyline: chốt; b9 fix1 **đạt** (126–146 ns/đoạn ở 1.000 và 10.000 đoạn, hai lượt `pfix1`, `pfix2`; 99.999 đoạn: `U_PATH` từ chối, không áp dụng); `ns ≤ u` (D-4): b9 fix1 **đạt**, 30/30 ca, ns/u trung vị ≤ 0,76 (lượt b9 `p1`, `p2` bỏ vì sai lệch thứ tự) |
| Một path (trường hợp xấu nhất) | **chốt**: ≤ 16 ms (release, home1), không nới. Đo b0: **không đạt** (236–929 ms ở các trần hôm nay; 2,34–2,37 s ở path không chạm trần nào) ⇒ Q-P12: đề xuất `U_PATH` và trần thô mới (hai hàng dưới) | `stress_*`, bench b0 (mục 10) | đã đo, không đạt; đề xuất chờ PM |
| Trần công mỗi path `U_PATH` (mới) | **đề xuất** 16.000.000 đơn vị: `u` (mô hình dưới bảng) vượt ⇒ `Err(Budget)` ở mọi chế độ, vào cache như lỗi khác; phần kiểm trước cộng dồn và dừng ngay khi vượt | bench b0: mọi cấu hình đo có `u ≤ U_PATH` tốn ≤ 15,05 ms | chờ PM (thiết kế mới) |
| Trần thô (chốt chặn cuối, Q-P12) | **đề xuất**: `MAX_CROSSING_PAIRS` 65.536 → 4.096 và chỉ đếm **cặp xa** (hai đoạn không chung đầu mút); `MAX_FLATTEN_STEPS` 2^21 → 2^18; giữ `MAX_OVERLAP_TESTS` = 4.194.304 (đo 7,3–7,9 ms), `MAX_MESH_VERTICES`, `MAX_MESH_INDICES` | bench b0 | chờ PM |
| Công tessellation cộng dồn mỗi khung | **chốt** `FRAME_TESSELLATION_UNITS` = 4.000.000 đơn vị, 1 đơn vị = 1 ns release home1 (tức 4 ms như đã đăng ký): ngân sách **công**, không phải deadline; trọng số ở khối dưới bảng | bench b0 (mục 10); `tessellate_units` tất định | chốt; hạng mới của mô hình chờ PM |
| Nhiều path trượt cache cùng khung (100 path × 1.000 đoạn khác `Arc` mỗi khung; 10 path ở trần chặn) | `tessellate_units` ≤ ngân sách + hai path đơn lẻ (I-P9, tất định); `render` lớn nhất mỗi khung và `paths_deferred` báo số. Bench b0 (không ngân sách): 100 tô 63,9–76,1 ms, 100 nét Miter 12,1–13,2 ms, 100 nét Bézier `s2` 185–237 ms, 10 path W1 2,51–2,59 s; theo mô hình: 5 / 19 / 1 path mỗi khung ⇒ 20 / 6 / 100 khung (tính) | `frame_report path` (b9), bench b0 | b9 fix1: I-P9 **đạt** (công lớn nhất mỗi khung ≤ 3.997.826, 0 khung vượt cận), I-P11 **đạt** (50 / 6 / 100 khung cho 100 path, app tự xin 0); `render`, `paths_deferred`: số ở mục 10, b9 fix1 |
| Khung có path, cache trúng: CPU thêm | đề xuất: ≤ 0,1 µs/đỉnh (chép, dịch, NDC) | b9 (7.1): (p50 `encode_ns` cảnh − p50 nền) / V ở mức `Timings` (`frame_report path`, phần `hit`; V, I từ probe `path_counters` của khung trúng); `tessellate_ns` chưa cài, không dùng | b9 fix1 **đạt**: Δ`encode_ns` 7,0–18,1 ns/đỉnh (H1..H3, hai lượt `pfix1`, `pfix2`; lượt b9 `p1`, `p2` bỏ vì sai lệch thứ tự) |
| Số draw call | = số lượt `Path` sau gộp (vd. 100 path liên tiếp cùng clip ⇒ 1) | `FrameStats::batches` | tất định |
| Số pass | không đổi vì path | `FrameStats::passes` | tất định |
| Bộ nhớ MSAA | đúng công thức WP-MSAA 7.1, chỉ cho cỡ của lớp có path (`Auto`) | `ResourceStats`, `transient_peak_bytes` | tất định, b5 |
| GPU: biểu đồ 10.000 đoạn | ≤ 0,5 ms (1080p, RTX) (`ENGINE-FX-PLAN.md:134`) | `GpuTimings` trên RTX | nợ #116; llvmpipe chỉ cho tỉ số, không suy ms RTX; b9: chưa đo |

**Chốt ở b0 (2026-12-18; số đo và tên lượt ở mục 10).** "Chốt" là ngưỡng đã có số và không đổi gì đã đăng ký; "đề xuất" là chỗ
số đo đòi đổi một ngân sách hoặc thiết kế đã đăng ký, chờ PM duyệt (D-1 đến D-4 ở cuối khối). Không ngưỡng nào bị nới.

- **Đơn vị**: 1 đơn vị công = 1 ns release trên home1 (tất định khi chạy: chỉ đếm, không đo giờ). `FRAME_TESSELLATION_UNITS` =
  4.000.000 (**chốt**). Mọi phép nhân, cộng bão hoà như 3.5.
- **Mô hình** (đề xuất thay dòng `u` của 3.5, chưa sửa 3.5; ba hạng cuối của tô và hạng cuối của nét là mới, D-1):
  - tô: `u = w_0 + w_n·n + w_t·tests + w_s·steps + w_a·A + w_p·far + ⌊far²/16⌋`;
  - nét: `u = w_0 + w_n·n + w_s·steps_gốc + w_r·steps_thêm`.

  `far` = cặp mà `overlapping_pairs` đếm **và** hai đoạn không chung đầu mút nào (thay `pairs`: chỗ nối của hai Bézier kề nhau
  hôm nay là một cặp nhưng gần như không tốn gì; sao 363 đỉnh: 65.340 cặp, đều là cặp xa; chuỗi 20.000 cung: 20.001 cặp, 0 cặp
  xa). **b2 fix2 siết định nghĩa**: chỉ miễn hai đoạn liền nhau của một đường con gặp nhau ở chỗ nối (cả hai thẳng, hoặc chung
  đúng một đầu mút); cặp chung đầu mút mà không liền nhau, và đường cong với dây cung của nó, là cặp xa (mục 10, b2 fix2, mục 2).
  PM đã duyệt ngoại lệ `at_junction` (2026-12-18): hai Bézier liền nhau được miễn cả khi cắt nhau ở lòng; chi phí của nhóm này
  đo ở b2 fix3 (mục 10).
  `A` = hoạt động quét (mục 10, (6)). `steps_gốc` = `Prepared::steps`, `steps_thêm` = `stroke_extra_steps`. Tách theo lúc tiêu:
  `u_kiểm = w_0 + w_n·n + w_t·tests + công đếm A`, phần còn lại là `u_lyon`.

  | Trọng số | Tô | Nét | Từ số đo nào |
  |---|---|---|---|
  | `w_0` | 8.000 | 8.000 | phí nền một path 1–5 µs |
  | `w_n` | 150 | 100 | `prepare` 25 (thẳng) – 89 (Bézier) ns/đoạn; tô thêm sắp xếp ≈ 53 ns/đoạn |
  | `w_t` | 3 | — | đếm cặp 1,76 ns/phép so (W6) cộng phần sắp xếp |
  | `w_s` | 220 | 100 (`steps_gốc`) | tô: vòng tròn 99.998 đỉnh 140 ns/bước phần lyon; nét: polyline 122–132 ns/đoạn, Bézier ≈ 95 ns/bước |
  | `w_a` (mới) | 7 | — | lyon 4,3–4,4 ns mỗi đơn vị `A` |
  | `w_p` (trên `far`) | 1.300 | — | sao: 1,06 µs/cặp ở 1.769 cặp |
  | `⌊far²/16⌋` (mới) | có | — | sao: chi phí mỗi cặp tăng tới 3,74 µs ở 61.074 cặp |
  | `w_r` (mới) | — | 30 | phần Round thêm của polyline ≈ 25 ns/bước |
  | công đếm `A` trong `u_kiểm` | chưa chốt | — | bản đo 42–164 ns/bước (gồm làm phẳng); b2 đo bản trong mã rồi chốt, tạm 170·`steps` |

  Trọng số của các hạng đã đăng ký (`w_0`, `w_n`, `w_t`, `w_s` tách tô/nét) **chốt** theo bảng; `w_p` đi cùng D-1 vì nó tính trên
  `far`; `w_a`, `w_r` và hạng bậc hai chờ D-1.

  Cách tính: quy hoạch tuyến tính trên trung vị từng cấu hình ≥ 0,1 ms của M2: cực tiểu tỉ số lớn nhất `u`/ns với ràng buộc
  `u ≥ ns` ở mọi cấu hình, rồi làm tròn lên. Kiểm lại: tô `u`/ns = 1,03–2,50 (87 cấu hình M2, trung vị 1,69), 1,01–6,72 (94 cấu hình
  M3 vòng 1, gồm chuỗi cung; 6,72 ở chuỗi cung `t0,05` vì `steps` ước 3 bước cho mỗi cung dài 0,3 px), 1,03–6,70 (47 cấu hình M4, 3 vòng); nét 1,00–5,00 (62 cấu hình
  M2; 5,00 ở nét Round trên Bézier, `stroke_extra_steps` đếm thừa). So với lần lặp chậm nhất thay vì trung vị: 0,74–0,80 (tô), 0,87 (nét).
  Mô hình không phải cận ms (3.5); hình chưa đo (vd. răng lược toàn cạnh dọc) có thể vượt.
- **`U_PATH` = 16.000.000** (đề xuất, D-2). Trên các cấu hình đã đo, path có `u ≤ U_PATH` tốn tối đa 15,05 ms (tô) và 10,08 ms
  (nét). Cái giá: path tốn ≤ 16 ms mà bị từ chối, hôm nay vẫn vẽ được: tô loops16 (11,6 ms), sao chữ S 101 (12,7 ms), chuỗi 20.000
  cung ở `t0,05` (6,1 ms); nét 12 cấu hình 6,1–14,8 ms, gồm polyline 100.000 đoạn Miter (12,9–13,2 ms) và nét Round trên Bézier. Sửa
  `stroke_extra_steps` (chỉ tính cung ở chỗ nối giữa các đoạn, không ở mỗi bước làm phẳng) gỡ được phần Round; b2 sửa rồi khớp lại `w_r`.
- **Trần thô** (đề xuất theo Q-P12, D-3; vẫn là chốt chặn cuối nếu mô hình sai):
  - `MAX_CROSSING_PAIRS` 65.536 → **4.096, đếm trên `far`**. Sao 4.004 cặp xa: 5,49–5,51 ms; 8.384: 14,9–15,3 ms; W1 65.340: 236–265 ms.
    Đếm trên `far` để chuỗi Bézier kề nhau không bị trần cặp từ chối (chúng bị `A` và `U_PATH` chặn nếu đắt). Test
    `stress_chain_of_adjacent_curves_is_accepted_up_to_the_pair_cap` đổi lý do: chuỗi 70.000 cung bị `U_PATH` từ chối (`w_n·n` đã
    vượt 10,5e6, cộng `w_s·steps` > 16e6), không phải trần cặp.
  - `MAX_FLATTEN_STEPS` 2^21 → **2^18**. Ở 2^21, W4 và W5 chạy lyon 47–929 ms rồi mới trả `Err` ở trần đỉnh. 2^18 vẫn giữ nét Round
    Bézier 1.000 đoạn `s2 t0,05` (208.206 bước ước, 1,8 ms); xuống 2^17 (polyline nét 131.072 đoạn ≈ 16–17 ms) chỉ sau khi sửa
    `stroke_extra_steps`.
  - Giữ `MAX_OVERLAP_TESTS` = 4.194.304: kiểm trước ở trần tốn 7,3 ms (W6, tổng 7,7–8,0 ms), dưới 16 ms; comment mã "vài chục ms" cao
    hơn số đo. Giữ `MAX_MESH_VERTICES`, `MAX_MESH_INDICES`, `MAX_PATH_SEGMENTS`.
- **Nếu PM không duyệt D-1/D-2**: chỉ hạ hai trần thô thì **không** đưa tô về 16 ms: W7 có 99.999 bước, 0 cặp mà tốn 2,34 s. Muốn
  thế phải tách trần bước riêng cho tô ở khoảng 4.096 (vùng nhiễu mạnh: 3.000 bước 3,2 ms, 6.000 bước 9,9 ms, 10.000 bước 24,3 ms),
  khi đó vòng tròn 10.000 đỉnh (2,1 ms) và tô Bézier 1.000 đoạn ở `t0,05` (18.498 bước, 4,8 ms) bị từ chối, và vẫn không có cận cho
  hình chưa đo. Không khuyến nghị.
- **Quyết định cần PM** (b0 không sửa mã sản phẩm; b2 làm theo câu trả lời, b1 không phụ thuộc):
  - **D-1** thêm `A`, `far`, `⌊far²/16⌋`, `w_r` vào mô hình 3.5 (đổi thiết kế đã đăng ký; tách `w_s` tô/nét chỉ là chọn trọng số, đã chốt);
  - **D-2** `U_PATH` = 16.000.000 (lỗi `Budget` mới; đổi hành vi với các path liệt kê ở trên);
  - **D-3** `MAX_CROSSING_PAIRS` = 4.096 trên `far`, `MAX_FLATTEN_STEPS` = 2^18 (sửa `graphics/path.rs` và test `stress_*` ở b2);
  - **D-4** bỏ ngưỡng µs/đoạn cho tô và nét Bézier, thay bằng `ns ≤ u` ở hàng "Tessellation khi trượt cache".
  - **Quyết định của PM (2026-12-18): duyệt D-1, D-2, D-3, D-4** như đề xuất, để thực hiện Q-P12 mà chủ dự án đã duyệt (hạ trần khi
    một path ở trần tốn hơn một khung). Ngân sách 16 ms KHÔNG bị nới; các trần chỉ siết lại. Điều kiện: (a) nếu lỗi `Budget` của D-2
    là biến thể công khai mới của một kiểu lỗi công khai, **chữ ký phải trình chủ dự án trước khi viết ở b2** (tinh thần Q-P18); nếu
    là chi tiết nội bộ của `Err` hiện có thì không cần; (b) b2 phải ghi hành vi mới (path bị từ chối ở `U_PATH`) vào `RELEASE_NOTES.md`
    mục "Thay đổi hành vi"; (c) chi phí đếm `A` trong mã sản phẩm đo ở b2/b9, không nới `U_PATH` nếu đắt, mà tìm cách đếm rẻ hơn.

- **Cách đo b0** (home1, khi được dùng): bản release, `taskset`, `LP_NUM_THREADS=4` như các lượt trước; mỗi số 5 lần, báo
  trung vị và khoảng; ghi loadavg và `tải_ngoài` (WP-MSAA 7.3) kèm từng lượt. Một lượt chạy khi có tiến trình cargo/GPU khác
  trên home1 thì không dùng làm số ngân sách.
- **ABBA b9**: B = `main` ngay trước b3 (SHA ghi lúc đăng ký), A = cây cuối, cấu hình `Off` (và một lượt `Auto` để kiểm
  I-P1 về thời gian). Quy tắc kết luận và "đủ phân giải" đúng như WP-MSAA 7.3; không áp ngược cho số cũ.

### 7.1 Đăng ký b9 (2026-12-19)

Ghi trước mọi số đo của b9, commit riêng; không sửa sau khi có số. Lỗi của kit lộ ra khi đo chỉ được sửa như sửa lỗi, ghi ở mục
10 (b9), không đổi quy tắc dưới đây. Không ngưỡng, hằng ngân sách, trọng số mô hình nào đổi; `Msaa` mặc định giữ `Off`.
Trước commit này chỉ có lượt thử kit trên cây làm việc (biên dịch, clippy, một vòng `path` dừng ở B4; mục 10, b9): số của nó
không dùng cho kết luận nào; điều duy nhất nó đổi là B4 đo ở offscreen thay vì headless (dưới).

- **Kit.** `changes/WP-PATH-perf/` (`prepare.sh`, `run.sh`, `parse.py`, `test_parse.py`, `probe_tess.rs`, `probe_frame.rs`),
  chép từ `changes/WP-MSAA-perf/` có chỉnh; phần ABBA, `tải_ngoài`, phép kiểm thước đo giữ nguyên. Chế độ mới `path` của
  `examples/frame_report.rs` (chỉ thêm; sáu chế độ cũ không đổi) dùng hình chung `examples/frame_report/path_fixtures.rs`.
  Cây đo dựng bằng `git archive` NGOÀI repo (`prepare.sh`), chép sang home1 bằng `remote-check.sh`.
- **Cây.** B = `78b0fb4185760d11cb6cd01922e3ea1a68d23440` (merge #159, b2): commit first-parent của `main` ngay trước
  `4a4ce94` (merge #161, b3). A = `9e3c9eb0fc1b8178fc10ccb88e52196b19bbdb85` (`origin/main` sau b8, merge #170).
  `git diff 78b0fb4 9e3c9eb` không chạm `crates/macon-engine/examples`, `Cargo.toml`, `crates/macon-engine/Cargo.toml`,
  `Cargo.lock`: `frame_report.rs` của A và B giống nhau.
- **Máy.** home1, một mình: không cargo, agent hay bench khác. `run.sh` in tiến trình khác ở đầu và cuối lượt
  (`OTHERS_START`, `OTHERS_END`); khác 0 ⇒ lượt không dùng, chạy lại. Release, `taskset` bốn lõi cuối (24–27),
  `LP_NUM_THREADS=4`, llvmpipe (`--software`); loadavg và `tải_ngoài` mỗi vòng. Lượt dài chạy nền, log ra tệp, `REMOTE_EXIT`
  thật. Số llvmpipe không phải ms GPU thật.
- **Hàng "Khung không path: CPU `render` p50".** ABBA đúng WP-MSAA 7.3: 24 vòng (chẵn A B B A, lẻ B A A B, hai A' chèn đối
  xứng, xoay theo `(vòng / 2) mod 3`), mỗi lần `frame_report overhead` rồi `viewports`, `--software --rounds 2`; 7 khoá
  `render:{Off,Counters,Timings,GpuTimings}`, `vp:render:M{0,4,15}`; `NOISE = 0.03`, `LOAD = 1.0`; ngưỡng +2 %; "đủ phân
  giải" = ≥ 8 vòng sạch cả A/B lẫn A/A' và IQR A/A' trong ±2 %; ba kết luận; kết luận chung là khoá xấu nhất.
  - Trước ABBA: một lượt `MODE=gauge` (6 vòng, k = 0 1 2 2 1 0 tiến trình bận) phải in `GAUGE=PASS`. Không đạt ⇒ không chạy
    ABBA, báo PM.
  - `Off`: hai lượt đầy đủ (`prepare.sh abba`), kết luận bằng `parse.py --verdict <lượt 1> <lượt 2> --rounds 24`. Hàng ĐẠT
    khi và chỉ khi `VERDICT=ĐẠT`.
  - `Auto`: một lượt (`prepare.sh auto`). A và A' là A thêm đúng một dòng `.with_msaa(macon_engine::graphics::msaa::Msaa::Auto)`
    sau `.with_profile_level(level)` của `frame_report.rs`; B giữ nguyên (ở B chưa có `Msaa::Auto`), tức so `Auto` của cây
    cuối với `main` trước path. Kết luận một lượt (`parse.py --verdict-one`), mỗi khoá: KHÔNG ĐẠT nếu đủ phân giải và trung vị
    A/B > +2 %, hoặc ≥ 8 vòng sạch hai phía và trung vị A/B > +2 % và > |A/A'| lớn nhất; ĐẠT nếu đủ phân giải và trung vị
    ≤ +2 %; còn lại CHƯA ĐỦ DỮ LIỆU. Lượt này là bằng chứng I-P1 về thời gian ở `Auto`, không đổi kết luận của hàng (theo
    `Off`, hai lượt); KHÔNG ĐẠT hay CHƯA ĐỦ DỮ LIỆU ghi đúng như vậy và báo PM.
- **Chế độ `path`.** `prepare.sh path`: cây = HEAD, mã sản phẩm phải giống A (`git diff --quiet A HEAD --
  crates/macon-engine/src crates/macon-engine/Cargo.toml Cargo.toml Cargo.lock`), cộng hai probe `cfg(test)` chép vào cây đo
  (`src/graphics/path/perf_probe.rs`, `src/offscreen/perf_probe.rs`), không vào repo, như mã đo tạm của b0/b2. Lý do:
  `tessellate_ns` không có trong mã (3.15 định là bộ đếm `pub(crate)`, chưa cài) và `tessellate_units` chỉ đọc được qua
  `#[cfg(test)] Gpu::path_counters`; ví dụ chỉ dùng API công khai và b9 không đổi mã sản phẩm hay API. `MODE=path`: 5 vòng,
  mỗi vòng `frame_report path --software --rounds 1 --frames 60` rồi bản test release `perf_probe` (`MACON_REQUIRE_GPU=1`).
  Hai lượt P1, P2.
  - Mỗi số của một vòng là trung vị trong vòng; báo trung vị và khoảng qua các vòng sạch (`tải_ngoài < 1,0`). Cần ≥ 3 vòng
    sạch, không thì mọi hàng thời gian là CHƯA ĐỦ DỮ LIỆU.
  - Số tất định (V, I, byte, công, số khung, I-P9) phải giống nhau ở mọi vòng; lệch ⇒ `parse.py` trả mã 1 và hàng dựa trên
    số đó là CHƯA ĐỦ DỮ LIỆU (trừ khi kịch bản khác đã KHÔNG ĐẠT rõ).
  - Hàng thời gian, một lượt: ĐẠT nếu mọi khoá có trung vị qua vòng sạch ≤ ngưỡng; KHÔNG ĐẠT nếu có khoá mà trung vị VÀ giá
    trị nhỏ nhất qua vòng sạch đều > ngưỡng; còn lại CHƯA ĐỦ DỮ LIỆU. Hai lượt (`parse.py --path-verdict`): cùng ĐẠT ⇒ ĐẠT,
    cùng KHÔNG ĐẠT ⇒ KHÔNG ĐẠT, còn lại CHƯA ĐỦ DỮ LIỆU.
- **Từng hàng** (khoá `PATH_VERDICT` của `parse.py` trong ngoặc):
  - *Khung có path, cache trúng: CPU thêm* (`hit_cpu_per_vertex`): offscreen, `Timings`, 60 khung mỗi cảnh mỗi vòng sau khởi
    động. Nền = cảnh `viewports` M = 0 (400 hình); H1 = nền + 100 đa giác lồi 64 đỉnh (V = 6.400), H2 = nền + một đa giác
    10.000 đỉnh, H3 = nền + nét biểu đồ 10.000 đoạn Miter/Butt rộng 2. Số = (p50 `encode_ns` của cảnh − p50 của nền) / V; V, I
    lấy từ probe (`path_counters`, khung cache trúng) và chỉ dùng khi Δ`instance_bytes` của ví dụ = `12V + 4I + 32P` của probe
    = `instance_bytes` của probe (không khớp ⇒ CHƯA ĐỦ DỮ LIỆU). Khung trúng không tessellate, nên phần CPU thêm nằm trong
    `encode_ns`. Ngưỡng ≤ 100 ns/đỉnh ở cả ba cảnh. Báo thêm, không kết luận: Δ(`encode_ns` + `upload_ns`)/V, Δ`render`/V.
  - *Tessellation khi trượt cache, nét Butt/Miter polyline* (`miss_stroke_per_segment`): offscreen (không ngân sách khung),
    nét biểu đồ 1.000 / 10.000 / 99.999 đoạn vẽ; khối `miss` dựng `Path` mới mỗi khung (dựng ngoài phần đo), khối `hit` dùng
    lại một `Path`, thứ tự đảo theo vòng. Số = (p50 `encode_ns` miss − p50 hit) / số đoạn vẽ. Ngưỡng ≤ 2.000 ns/đoạn. Số này
    gồm cả việc ngoài tessellation (chèn cache, thu hồi), nên KHÔNG ĐẠT chỉ khi probe đo thẳng `Path::tessellate` (ca
    `poly-miter-*-s1`) cũng KHÔNG ĐẠT theo cùng quy tắc; không thì CHƯA ĐỦ DỮ LIỆU. Ca mà mọi khung trả lỗi (99.999 đoạn: dự
    kiến `U_PATH` từ chối, D-2) ghi "không áp dụng", không vào kết luận và không tính là đạt.
  - *`ns ≤ u`, D-4* (`ns_le_u`): probe `tess`, 30 ca: biểu đồ tô / nét Miter-Butt / nét Round-Round ở 1.000, 10.000,
    100.000 đoạn, chuỗi Bézier tô / Miter / Round ở 1.000 và 10.000 cubic, scale 1 và 2; tolerance hiệu lực của bộ vẽ;
    `WorkMeter::unlimited()` (như offscreen); 3–30 lần tới ≥ 0,2 s, trung vị trong vòng. Số = ns trung vị / `units` (công đã
    tiêu, chính là `tessellate_units` của path; ca bị từ chối so thời gian tới lúc từ chối với công đã tiêu tới đó; ca có
    `units` = 0 không có tỉ số). Ngưỡng ns/u ≤ 1 ở mọi ca. Báo thêm ns/u của lần chậm nhất và ns/đoạn (8.3, "công của lyon
    tuyến tính"), không kết luận. KHÔNG ĐẠT không nới mô hình: báo ca và tỉ số cho PM.
  - *Chi phí đếm `A`*, điều kiện (c) của PM (`acount`): probe gọi `Prepared::sweep_activity` của mã sản phẩm trên mọi ca tô của
    `tess` và đa giác đều 1.000 / 10.000 / 99.999 đỉnh, scale 1. Số = ns trung vị / `Prepared::steps`. Ngưỡng ≤
    `weights::ACTIVITY_COUNT` = 170 ns/bước (công mô hình tính cho việc đếm) ở mọi ca. KHÔNG ĐẠT: không nới `U_PATH`, đề
    xuất PM cách đếm rẻ hơn.
  - *Nhiều path trượt cache cùng khung*: B1 = 100 vùng tô biểu đồ × 1.000 đoạn, B2 = 100 nét Miter × 1.000 đoạn, B3 = 100
    nét chuỗi Bézier × 1.000 cubic ở scale 2, B4 = 10 sao `{363/181}` (W1 của b0, dự kiến trần cặp từ chối trong kiểm trước);
    mọi path mới mỗi đợt. B4 không chạy ở headless: path bị từ chối làm khung trả `Err(Budget)` (I-P4) và `headless::run`
    dừng ở lỗi khung đầu (hành vi có sẵn, test `set_budget_is_applied_by_the_headless_driver`; thấy ở lượt thử kit, mục 10
    b9); B4 đo ở offscreen (phần `reject`: mỗi khung 10 path mới, báo p50 `encode_ns`, p50 `render`, số khung lỗi, số path
    bị bỏ) và ở probe (I-P9).
    - I-P9 (`ip9`, tất định): probe, offscreen với `set_path_frame_budget(FRAME_TESSELLATION_UNITS)`, vẽ lại list tới khung
      đầu không còn path hoãn; mỗi khung `units` ≤ 4.000.000 + tổng hai `min(u, U_PATH)` lớn nhất của list (`u` không tính
      được ⇒ `U_PATH`). ĐẠT khi không khung nào vượt.
    - I-P11 (`ip11_frames`, tất định): headless, đồng hồ ảo, ngân sách cửa sổ; 1 đợt khởi động + 1 đợt đo mỗi vòng. Số khung
      từ khung đầu của đợt tới khung đầu không còn path hoãn ≤ số path, và app không phải tự xin khung nào (khung sau do bộ vẽ
      tự xin). ĐẠT khi B1, B2, B3 đều thoả.
    - Báo số, không ngưỡng: `frame_ns`, `encode_ns`, `upload_ns` lớn nhất mỗi khung, Σ`paths_deferred`, Σ`paths_dropped`
      của đợt đo.
  - *`create_buffer_init`* (8.3, R-10): buffer đỉnh/chỉ số của path tạo trong `upload_ns` (`Gpu::path_buffer`). Báo Δ`upload_ns`
    của H1..H3 so nền (µs/khung, µs/MiB) và `upload_ns` lớn nhất của đợt; không ngưỡng.
  - *Bộ nhớ khung của path*: cột "khớp" của phần `hit` (tất định).
  - *Chưa đo ở b9*: GPU RTX (biểu đồ 10.000 đoạn ≤ 0,5 ms), `path-clip-probe` trên adapter thật, GPU path ở `Off`/`X4`/`Auto`,
    `Msaa::Auto` làm mặc định: nợ #116. Độ lệch trên các nét UI điển hình 1–4 px (PM b1 (b)): không có công cụ đo độ lệch trên
    nét tùy ý (oracle `path_ref` chỉ chạy bộ ca ngẫu nhiên cố định của b1); làm công cụ mới ngoài phạm vi b9 ⇒ "chưa đo",
    đề xuất PM.
- **Hàng "GPU: biểu đồ 10.000 đoạn" trên RTX** (`gpu_chart_10k`; PM đăng ký 2026-12-22, commit riêng, trước lượt đo: **chưa có số
  nào khi đăng ký**). Theo đề xuất ở `changes/WP-PATH-perf-rtx.md` mục 1.1; ngưỡng ≤ 0,5 ms của bảng mục 7 không đổi. Không sửa
  sau khi có số.
  - *Đại lượng*: p50 thời gian GPU theo `GpuTimings` của mỗi vòng, cảnh `H3` (biểu đồ 10.000 đoạn, chỉ nét), 1920 × 1080 px,
    `Msaa::Off`, 200 khung sau 5 khung khởi động; 5 vòng mỗi lượt, hai lượt P1, P2, bằng kit `changes/WP-PATH-perf-rtx/`. Vòng
    dùng được: sạch (`tải_ngoài < 1,0` lõi) và mẫu của vòng hợp lệ (đủ 200 mẫu, không khung bỏ, không path bị bỏ; [gpu.valid]).
  - *Một lượt*: < 3 vòng dùng được ⇒ CHƯA ĐỦ DỮ LIỆU; trung vị qua vòng dùng được ≤ 0,5 ms ⇒ ĐẠT; trung vị VÀ giá trị nhỏ
    nhất > 0,5 ms ⇒ KHÔNG ĐẠT; còn lại CHƯA ĐỦ DỮ LIỆU.
  - *Hai lượt*: cùng ĐẠT ⇒ ĐẠT, cùng KHÔNG ĐẠT ⇒ KHÔNG ĐẠT, còn lại CHƯA ĐỦ DỮ LIỆU.
  - Số là của cả khung `H3`, gồm phần cố định (xoá đích, một lượt vẽ), không phải Δ so `blank`: ĐẠT chặt hơn đòi hỏi, KHÔNG ĐẠT có
    thể do phần cố định.
  - `X4`, `Auto`, `H1`, `H2` và Δ so `blank`: chỉ là số liệu, không tiêu chí.
  - Parser của kit kết luận hàng này theo đúng quy tắc trên (`CONCLUDED_ROWS`, cài 2026-12-24, trước mọi số đo).

## 8. Rủi ro, câu hỏi, chưa kiểm

### 8.1 Rủi ro

| # | Rủi ro | Giảm |
|---|---|---|
| R-1 | Tessellation một path ở trần mất hàng trăm ms (C-P8): khung giật; ngân sách công không ngắt được nó | cache (I-P5); b0 đo; Q-P12 hạ trần |
| R-2 | Path rời đổi `Arc` mỗi khung: tessellate và so nội dung mỗi khung | `offset` (Q-P7); `SDK.md` khuyên giữ `Arc`/segment; bộ đếm trượt cache |
| R-3 | Nét màu alpha tối ở chỗ chồng (C-P7) | ghi tài liệu, golden 12; Q-P6 |
| R-4 | `Auto` làm xuất hiện attachment 31–56 MiB khi có path đầu tiên; nhấp nháy quanh ngưỡng | N1–N4 của WP-MSAA; `effects_degraded`; đo b5 |
| R-5 | Scissor lọt ở llvmpipe 4x (C-12 WP-MSAA) | quy tắc 3.9 WP-MSAA; bằng chứng WARP |
| R-6 | WP-MSAA đổi giao diện khi cài | b3/b5 kiểm lại 3.7, 3.10 trước khi bắt đầu |
| R-7 | Golden mới vượt trần 100 KiB | dừng, hỏi PM |
| R-8 | Snap đỉnh của adapter thô (`b < 8`) hoặc luật hoà khác top-left: tham chiếu lệch, nhiều mẫu không chắc | b0 dò `b` và luật hoà; tham chiếu theo adapter; trần ≤ 1 % mẫu mỗi chế độ (3.14) chỉ cho tập golden và chỉ có bằng chứng với `b = 8`: `b < 8` ⇒ dừng, hỏi PM |
| R-9 | Lưới lyon có cạnh chữ T (T-junction): khe hoặc chồng ở mẫu nằm đúng cạnh | oracle 2 và 4 (6.4) bắt; chưa kiểm |
| R-10 | Path hoãn (3.5) làm hình hiện trễ vài khung khi nhiều path mới cùng lúc | đếm `paths_deferred`; chặn `N` khung cho `N` path khi đủ điều kiện của I-P11, số khung tự xin luôn bị chặn; đo b0/b9 |
| R-12 | Tập đang dùng lớn hơn 8 MiB làm cache phình theo cảnh. Phần độ dài lưới ≤ byte path đã nhận chỗ của khung; phần **không** bị byte đó chặn: capacity dư, metadata mỗi mục, mục lỗi và mục cỡ (200.000 path lỗi: 12,21 MiB với 0 byte nhận chỗ, A.10) | `path_cache_bytes`; mục rời list bị thu hồi ngay cuối khung kế; Q-P19 |
| R-11 | Kênh "xin khung tiếp" cho path hoãn chạm ranh giới `runtime`/`gpu` | b3 đọc mã vòng lặp trước khi viết; Q-P18 |

### 8.2 Câu hỏi

**Chủ dự án**

- **Q-P1** Phạm vi V1: tô + nét (nối, đầu, miter limit), **không** nét đứt? **Khuyến nghị: có.** Nét đứt ở bản sau, tự viết
  trên đường đã làm phẳng của `lyon_path` (không phụ thuộc mới).
- **Q-P2** Thêm phụ thuộc mới (`lyon_algorithms` cho nét đứt)? **Khuyến nghị: không.** Nếu chủ dự án muốn: duyệt sửa
  `Cargo.toml`, `Cargo.lock`; giấy phép MIT OR Apache-2.0 đã nằm trong `deny.toml`.
- **Q-P3** Thêm `Msaa::Auto` (4x chỉ ở pass có path) và đặt làm mặc định sau WP-PATH? **Khuyến nghị: có** (nối Q-M3). Khung
  không path giống hệt `Off`.
- **Q-P4** Ở `Off` path răng cưa, không phủ giải tích ở V1? **Khuyến nghị: có** (3.10: các cách khác cần compute shader
  hoặc hình học riêng dễ sai).
- **Q-P5** Sửa cổng ≤ 3/255 của WP-PATH thành G-1..G-4 (6.1)? **Khuyến nghị: có** (gom với Q-M12; không sửa ADR).
- **Q-P6** Nét màu alpha trộn nhiều lần ở chỗ chồng: chấp nhận cho V1 và ghi tài liệu? **Khuyến nghị: có.** Sửa sau bằng
  WP-LAYER (vẽ nét đặc vào lớp, ghép với opacity) hoặc stencil (`Stencil8`, +1 B/mẫu: 7,91 MiB ở 1080p 4x, tính).
- **Q-P7** Có `offset` (dịch) trong `PathPrimitive` V1? **Khuyến nghị: có** (cache khi cuộn).
- **Q-P8** Toạ độ `paint` theo hệ của path (dịch cùng `offset`)? **Khuyến nghị: có.**
- **Q-P9** Cache lưới: hạn mức nội bộ + `CacheKind::Other` (V1), hay thêm `CacheKind::PathMesh` (đổi kiểu `CacheKind::ALL`)?
  **Khuyến nghị: nội bộ ở V1.**
- **Q-P10** Đổi `FillRule`, `LineJoin`, `LineCap` thành `#[non_exhaustive]` trước Beta (phá API nhỏ bây giờ)? **Khuyến nghị:
  có**, cùng PR b3.
- **Q-P11** Trường công khai `Diagnostics::paths_dropped`? **Khuyến nghị: có.**
- **Q-P12** Nếu b0 đo trường hợp xấu nhất của một path > 16 ms: hạ `MAX_CROSSING_PAIRS`/`MAX_FLATTEN_STEPS`? **Khuyến
  nghị: có**, theo số đo.
- **Q-P18** (mới, vòng review 1) Ngân sách công tessellation cộng dồn mỗi khung (3.5): path trượt cache khi hết ngân sách
  được **hoãn** sang khung sau (không vẽ ở khung này, đếm `paths_deferred`, bộ vẽ xin khung tiếp), offscreen công khai không
  áp ngân sách khung? Và `paths_deferred` có thành trường công khai của `Diagnostics` (cộng thêm, như `paths_dropped`)
  không? **Khuyến nghị: có** cho cả hai; nếu kênh "xin khung tiếp" cần kiểu công khai mới, b3 nêu chữ ký trước khi viết.
- **Q-P19** (mới, 2026-12-17) Cache lưới được vượt 8 MiB khi chính khung đang vẽ cần nhiều hơn, kể cả metadata
  của path lỗi hay bị từ chối chỗ (3.4)? **Khuyến nghị: có.** Nếu
  giữ 8 MiB là trần cứng thì phải bỏ cam kết "hiện đủ sau `N` khung": cảnh có tổng lưới trên 8 MiB sẽ thiếu hình mãi (mô phỏng
  ở 3.5), hoặc phải tessellate lại mỗi khung và bỏ ngân sách công.

**PM**

- **Q-P13** `InvalidPath` lúc vẽ: đếm `paths_dropped`, offscreen `Ok` (3.15)? **Khuyến nghị: có.**
- **Q-P14** Cache CPU không tính vào `ResourceBudget::max_cpu_bytes` ở V1? **Khuyến nghị: có**, ghi nợ ADR 0015 (C-P5).
- **Q-P15** Test GPU ở module con của `tests/offscreen.rs` (C-P12)? **Khuyến nghị: có.**
- **Q-P16** Merge trước khi có số RTX (nợ #116), bằng bằng chứng tất định? **Khuyến nghị: có**, như GRAD/SHADOW/RT1/MSAA.
- **Q-P17** Không ring/arena buffer ở V1 (3.6)? **Khuyến nghị: có.**

### 8.3 Chưa kiểm

| Điều | Kiểm ở |
|---|---|
| Thời gian tessellation, đỉnh/chỉ số mỗi đoạn, trường hợp xấu nhất ở trần | b0 |
| `size_of` của `PathPrimitive`, `Primitive` sau thay đổi | b0 |
| Diện tích chồng của nét lyon | b0, b1 |
| Snap điểm con, luật hoà của llvmpipe, lavapipe CI, WARP (vị trí mẫu: **đã đo**, WP-MSAA mục 10) | b0 |
| Vị trí mẫu, snap, luật hoà của RTX | #116 |
| Sai số một lần trộn sRGB 8 bit của từng adapter (`ε_q = 0,1` mã là giả định) | b0; lớn hơn 0,1 thì tính lại A.7 trước b1 |
| Lyon có sinh hai tam giác cùng phía một cạnh không | b1 (đếm) |
| Lyon giữ tolerance đã xin theo từng điểm của đường cong | b1 (oracle 2) |
| Tỉ lệ mẫu không chắc trên 6 ô thật (mô hình A.4 chỉ có đoạn thẳng ngẫu nhiên) | b1 |
| Lyon không chèn tam giác chồng giữa đoạn thẳng của nét (bội 2/1/1 ở ca tự cắt) | b1 |
| Trọng số công `w_0`, `w_n`, `w_s`, `w_p`, `w_t`, `FRAME_TESSELLATION_UNITS` | b0 |
| Thời gian của phần kiểm trước ở `MAX_OVERLAP_TESTS` (comment mã: vài chục ms) | b0 |
| Công của lyon có thật sự tuyến tính theo `steps` và `pairs` không (mô hình `u`) | b0; b9 so `tessellate_units` với `tessellate_ns` (đã đo, mục 10 b9) |
| `PATH_ENTRY_BYTES`, `size_of` của `Segment` (28 B là tính) | b2 |
| Chỗ nối kênh "xin khung tiếp" trong vòng lặp cửa sổ và headless | đầu b3 |
| Lưới tô lyon không chồng, không cạnh chữ T | b1 (oracle 2, 4) |
| Thống kê tham chiếu 4 mẫu so 16 điểm trên 6 ô thật | b1 |
| Cỡ PNG golden mới | b1, b4 |
| Resolve 4 mẫu của GPU ≤ 2/255 so tham chiếu số thực trên WARP, RTX | b5; RTX: #116 |
| Chi phí `create_buffer_init` đỉnh/chỉ số mỗi khung | b9 (đã đo, không ngưỡng, mục 10 b9) |
| ms trên GPU thật | #116 |
| `Auto` trên cửa sổ thật, `PostMultiplied` | sau WP-MSAA b7; tay |
| Web: chạy trong trình duyệt | nợ chung |
| Đường P (E-D3b) với path | E-D3b |
| Mã WP-MSAA thật khớp giao diện kế hoạch (`PerSamples`, `choose_samples`) | đầu b3, b5 |
| Số dòng của bảng 2.1 khi `main` đi tiếp | đầu mỗi bước |

### 8.4 Trả lời của PM (2026-12-16)

Câu của PM (Q-P13 đến Q-P17) được trả lời theo khuyến nghị: **Q-P13** có (đếm `paths_dropped`, offscreen `Ok`);
**Q-P14** có, ghi nợ ADR 0015 (C-P5) vào lô chữ ADR chờ chủ dự án duyệt; **Q-P15** có (test GPU ở module con, không đổi
`.github`); **Q-P16** có, merge trước khi có số RTX bằng bằng chứng tất định (nợ #116); **Q-P17** có (không ring/arena ở V1).
Các câu Q-P1 đến Q-P12 là của chủ dự án: kế hoạch tiếp tục với khuyến nghị làm mặc định, đổi sau là rẻ (nay đã trả lời: 8.5).
Mọi sửa chữ ADR (C-P1 đến C-P6, C-13) gom vào lô chờ chủ dự án duyệt, không tự sửa ADR.

### 8.5 Quyết định của chủ dự án (2026-12-17)

Chủ dự án duyệt 2026-12-17. Mọi câu dưới đây **duyệt như khuyến nghị** ở 8.2:

| Câu | Quyết định |
|---|---|
| Q-P1 | Duyệt như khuyến nghị: V1 có tô và nét (nối, đầu, miter limit), không nét đứt |
| Q-P2 | Duyệt như khuyến nghị: không thêm phụ thuộc mới |
| Q-P3 | `Msaa::Auto`: thêm ở WP-PATH, đặt mặc định sau WP-PATH nếu QC đạt |
| Q-P4 | Duyệt như khuyến nghị: ở `Off` path răng cưa, không phủ giải tích ở V1 |
| Q-P5 | Duyệt như khuyến nghị: cổng ≤ 3/255 thành G-1 đến G-4 (6.1) |
| Q-P6 | Duyệt như khuyến nghị: chấp nhận nét màu alpha trộn nhiều lần ở V1, ghi tài liệu |
| Q-P7 | Duyệt như khuyến nghị: có `offset` trong `PathPrimitive` |
| Q-P8 | Duyệt như khuyến nghị: toạ độ `paint` theo hệ của path, dịch cùng `offset` |
| Q-P9 | Duyệt như khuyến nghị: hạn mức nội bộ và `CacheKind::Other` ở V1 |
| Q-P10 | Duyệt như khuyến nghị: `FillRule`, `LineJoin`, `LineCap` thành `#[non_exhaustive]`, cùng PR b3 |
| Q-P11 | Duyệt như khuyến nghị: trường công khai `Diagnostics::paths_dropped` |
| Q-P12 | Duyệt như khuyến nghị: b0 đo trường hợp xấu nhất > 16 ms thì hạ trần theo số đo |
| Q-P18 | Duyệt như khuyến nghị: hoãn path khi hết ngân sách công của khung, offscreen công khai không áp ngân sách đó, `paths_deferred` công khai. Nếu cần kiểu API công khai mới để xin khung tiếp theo thì **phải trình chữ ký trước khi viết** |
| Q-P19 | Duyệt như khuyến nghị: cache lưới được vượt 8 MiB khi chính khung đang vẽ cần nhiều hơn |

## 9. WP-LAYER / WP-BLUR cần gì từ path (chỉ ghi)

- **Hàm biên chung**: hộp bao lưới (đã cộng `offset`, nở theo nét) là biên nội dung của path; WP-LAYER cộng dồn lề hiệu ứng
  trên cùng một hàm `effect_chain_bounds` (ADR 0019 QĐ-12, `0019:307-311`; P1-1 của chủ dự án, `0019:966`).
- **Số mẫu theo lớp**: lớp (target tạm của WP-LAYER) chứa path cần pass vẽ 4 mẫu ở `Auto` (cờ "lớp có path" của 3.10 lan
  vào target lớp); pass ghép, blur luôn 1 mẫu (ADR 0015 QĐ-10).
- **Nét alpha**: ghép nhóm opacity của WP-LAYER sửa được C-P7 (vẽ nét đặc vào lớp, ghép một lần với alpha).
- **Bóng cho path**: qua `Effect::DropShadow` trên lớp (WP-BLUR), không có bóng giải tích cho path.
- **`LayerShape::Path`, `ClipShape::Path`**: cần mặt nạ độ phủ (R8, 1 hoặc 4 mẫu) dựng từ cùng lưới trong cache, hoặc
  stencil; loại target mới thuộc ADR 0015. Cache lưới của WP-PATH (khoá theo `PathId`, kiểu, scale) dùng lại được.
- **Damage**: biên damage của lớp có path gồm vùng ảnh hưởng của chuỗi hiệu ứng (ADR 0017 QĐ-8, M-9); phía path chỉ đưa hộp
  bao lưới.

## 10. Lịch sử và kết quả

- 2026-12-16: bản đầu. Đọc mã ở `3acba33`. Không chạy cargo (home1 dành cho repo khác; máy dev không chạy). Số ở 2.3 đếm
  từ tệp, ở 2.4 tính bằng Python cục bộ (phụ lục A).
- 2026-12-16, sửa sau review vòng 1 (Codex: không chặn, cần sửa; 6 nên sửa + 1 nhỏ). Đọc lại mã ở `3acba33`, tính lại
  bằng Python cục bộ (A.1, A.4, A.5); không chạy cargo (home1 đang dành cho lượt đo khác).
  1. 3.14, 6.1 G-1/G-2: câu "mẫu 4x không trùng cạnh trên lưới 1/4 px" **sai** (A.4: `(6,2)/16` nằm trên
     `(1/4,0)–(1/2,1/4)`; mẫu tâm trùng cạnh ở 1,25x và 1,5x, không chỉ 1,5x). Dải ε thay bằng tham chiếu rasterize như phần
     cứng (snap, hàm cạnh nguyên, luật hoà top-left) và lớp "mẫu không chắc" theo `δ`; trần loại tính trên mẫu của từng chế
     độ. Trần cũ không khả thi cả với ảnh đúng (6,51 % pixel mép ở X4); trần mới có bằng chứng 0,20–0,48 %. Thêm bốn ca cạnh.
  2. 6.1 G-3: bỏ ngưỡng trung bình `m₄ + 1` (không có chứng minh); cùng tập `P` với G-1, biên `+3` suy từ G-1.
  3. 3.8, 3.11, 6.1 G-4: tham chiếu trộn source-over theo bội tại từng mẫu rồi resolve; thêm ca nét gradient bán trong suốt
     tự cắt có giá trị tính (A.5).
  4. 3.8, 3.15: chỗ cho bản ghi 32 B kiểm trước gradient; lớp còn < 32 B ⇒ bỏ path, `paths_dropped`, offscreen `Ok`; ca 31 B
     và 32 B. Thêm (tự thấy khi sửa): bỏ vì chỗ của lớp (< 32 B, vượt `max_buffer_size`) góp `drop_mark`, vì chỗ còn lại
     phụ thuộc lệnh trước trong lớp như trần stop (`gpu/context.rs:727-734`); bản đầu không góp.
  5. 3.4, 3.5, mục 7: `Err` vào cache; ngân sách công tessellation cộng dồn mỗi khung (đơn vị tất định), hoãn path, I-P9,
     Q-P18; ca đo nhiều path trượt cache (chưa đo: b0/b9 cần home1).
  6. 3.12, mục 5: biên lưới qua `record_leaf` và F == D có path ở `Off` chuyển vào b3 (nhánh `match` không có `_`, nên b3
     phải viết nhánh path; `record_leaf(None)` cho path đã vẽ làm F sai).
  7. Mục trả lời PM đổi 8.1 → 8.4; A.1 có script thật (chạy lại: khớp 2.3 và tổng 13.696 B).
- 2026-12-17, **sửa theo phân tích thuật toán** (nguồn: Codex `gpt-6.1-sol`, reasoning xhigh, 2026-12-17, tệp
  `pm/macon-engine/results/codex-sol-algo-answer.md`, mục B; đó là suy luận của một mô hình, từng ý đã đối chiếu mã ở
  `2afadaa` và tính lại bằng Python cục bộ, A.6–A.8; không chạy cargo). Cả tám ý đều đúng, hai ý đã được xử lý một phần:
  1. **B1** cam kết "`N` path hiện sau `N` khung" sai khi tập lưới lớn hơn cache: ghim tập đang dùng, chống bỏ đói, van redraw
     (3.4, 3.5, I-P6, I-P10, I-P11, Q-P19, PA-32, PA-35, PA-36).
  2. **B2** ngân sách là mô hình công, không phải cận ms; kiểm trước O(n²) phải tự dừng (3.5, I-P9, PA-34). Bản trước đã cộng
     công kiểm trước vào cận, nhưng không chặn nó theo khung.
  3. **B3** cache giữ sống dữ liệu path: khoá bằng `PathId`, không giữ `Arc` (3.1, 3.4, PA-33). Tham chiếu yếu không đủ với
     `Arc<[_]>`.
  4. **B4** tiền đề của tham chiếu ghi rõ, kèm số đo vị trí mẫu của WP-MSAA b0; hàm cạnh dùng `i128` (3.14, 6.6, PA-38). Bản
     trước đã giao b0 dò `b` và luật hoà.
  5. **B5** trần 1 % chỉ cho tập golden; phản ví dụ 24,8 % thành ca test (3.14, 6.1).
  6. **B6** cạnh trong cần hai tam giác ở hai phía (3.14, PA-37).
  7. **B7** khoảng trộn cho pixel có trên 2 lần trộn; alpha lưu tuyến tính (3.11, 6.1, PA-39 đến PA-41).
  8. **B8** khoảng an toàn của oracle 2 gồm cả sai số của oracle; nét cần hai lần tolerance (6.4).

  Tự thấy khi đối chiếu: `CacheKind::Other` có hạn mức vô hạn nên "hạn mức hạ ⇒ xoá" của bản trước không bao giờ chạy (3.4).
  Ý tưởng ghi coverage hợp vào stencil để nét alpha không tối ở chỗ chồng trùng với phương án đã có ở Q-P6, không đổi gì.
- 2026-12-17, **sửa sau review vòng 1 của bản sửa thuật toán** (Codex: không chặn, 5 nên sửa; cả năm đúng khi đọc lại kế hoạch và mã;
  tính lại bằng Python cục bộ, A.9–A.11; không chạy cargo):
  1. 3.10, 3.12, b5, b6: đường vẽ của `R` theo số mẫu hiệu lực của **pass gốc** (I-9 của WP-MSAA, Q-M14). Câu "khung có path ⇒
     `msaa = true`" sai ở N4 và khi chỉ viewport con có path. Thêm bảng, hai test CPU, PA-42.
  2. 3.5: bước 3 chỉ so `u_lyon`; bản trước tính công kiểm trước hai lần (ngân sách cần 1.300 thay vì 1.000 ở ca A.9). PA-43.
  3. 3.4, I-P6, R-12, mục 7, Q-P19: trần cache theo byte hạch toán thật của tập ghim; mục lỗi/cỡ, metadata, capacity dư không bị byte
     path của khung chặn (A.10). Lưới có sẵn mà bị từ chối chỗ cả khung đổi thành mục cỡ; thiếu luật này thì cả cận độ dài cũng sai.
     PA-44.
  4. 3.5, I-P5, I-P11, R-10: tách hội tụ (có điều kiện) khỏi cận redraw (không điều kiện, theo từng chuỗi). Tự thấy thêm hai điều kiện
     mà 3.5 cũng thiếu: cỡ đích không đổi (cull), không path nào bị từ chối chỗ (A.11: 3 khung dù `N` = 2).
  5. 3.4, b2, PA-33: va chạm địa chỉ giả qua móc chỉ-test; b2 chạy tay PA-33 để chứng minh test biết đỏ.
- 2026-12-18, **ghi quyết định của chủ dự án** (8.5) và cập nhật trạng thái, 8.4. Chỉ tài liệu. Cùng PR (chủ dự án xem trước khi
  merge): sửa chữ C-P4, C-P5, C-P6 ở ADR 0015 (sửa 14) và C-P3 ở ADR 0019 (sửa 9). C-P1, C-P2 nằm ở `ENGINE-FX-PLAN.md`
  (ngoài repo), PM sửa riêng.
- 2026-12-18, **b0: dò và đo trên home1, không đổi sản phẩm.** Nhánh `feat/wp-path-b0` từ `main` `9e6ad9c`; `crates/` không
  đổi. Mã đo là hai tệp `cfg(test)` tạm, **không commit**: `src/graphics/path_b0_bench.rs` (module con của `graphics::path`,
  dùng `Prepared`, `overlapping_pairs` chép lại để đếm `tests`) và `src/gpu/path_b0_probe.rs` (module con của
  `gpu::msaa_probe_tests`, dùng lại `probes()`, `TARGET_FORMAT` và `tests/common/scissor_probe.rs` của WP-MSAA b0). Hai tệp
  được chép vào một cây dàn dựng **ngoài repo** (`git archive HEAD` + hai tệp), rồi `remote-check.sh` chạy trên cây đó; kit,
  log thô và script phân tích ở `pm/tmp-path-b0` (ngoài repo, tệp `.rs` xoá khi xong b0, log giữ lại).

  | Lượt `remote-check` | Lệnh | `REMOTE_EXIT` |
  |---|---|---|
  | `path-b0-chk1` | `cargo check -p macon-engine --tests --locked` (cây dàn dựng; 0 cảnh báo của crate) | 0 |
  | `path-b0-m1-1218` | `run.sh`, `ROUNDS=5`: dựng release một lần; chờ loadavg < 1,0; `size_of`, diện tích chồng, ba phép dò GPU; rồi 5 vòng (stress, bench) | 0 |
  | `path-b0-m2-1218` | như trên, `ROUNDS=3` (lượt lặp độc lập) | 0 |
  | `path-b0-ovchk-1218` | `cargo test -p macon-engine --locked --lib graphics::path::b0_bench::overlap -- --nocapture --test-threads=1` (đối chứng bộ đếm chồng, không đo giờ) | 0 |
  | `path-b0-m3-1218` | như M2, kit thêm số `shared` (cặp chung đầu mút) và chuỗi cung kề nhau. **Bị dừng ở phía máy dev sau 600 s** (giới hạn thời gian chạy nền của công cụ, đặt thiếu), giữa vòng 2: không có `REMOTE_EXIT`. Chỉ dùng vòng 1 (đủ mọi cấu hình) cho số `shared` (tất định) và để đối chiếu; lượt M4 kiểm lúc bắt đầu thấy không còn tiến trình nào của M3 trên home1 | không có |
  | `path-b0-m4-1218` | `run.sh` với `ROUNDS=3 SKIP_STRESS=1 BENCH=timed_activity_and_caps` (3 vòng phần hoạt động quét, trần và chuỗi cung) | 0 |

  **Cách đo.** Mọi phép đo dưới `taskset -c 24-27`, `--test-threads=1`, bản release; phép dò GPU thêm `MACON_REQUIRE_GPU=1
  LP_NUM_THREADS=4`. rustc 1.100.1, home1 28 lõi. Mỗi lệnh bọc bởi `runm.py` (dòng `LOAD`): `tải_ngoài` (WP-MSAA 7.3) 0,002–0,159
  lõi ở M1, 0,008–0,122 lõi ở M2, −0,037–0,159 lõi ở M3, M4; loadavg 1 phút 0,84–1,13 trước và sau mọi lệnh; không có tiến trình cargo/GPU nào khác chạy
  cùng. Mỗi cấu hình bench: trong một vòng lặp 3–30 lần (tới khi đủ khoảng 0,2 s) lấy trung vị; bảng dưới báo **trung vị qua các
  vòng [nhỏ nhất..lớn nhất]**, 5 vòng M1 và 3 vòng M2. Hai lượt lệch nhau ≤ 8 % ở mọi cấu hình bench trừ hai: nét Bézier 10.000
  đoạn `s2 t0,05` (M1 18,10 ms, M2 23,49 ms, +30 %) và khung 100 nét Bézier `s2` (M1 219,5–220,1 ms, M2 185,4–186,6 ms, −16 %);
  hai số này ghi cả hai lượt, ngưỡng tính theo số lớn hơn. Ca `stress_*` chỉ chạy một lần mỗi vòng nên khoảng rộng hơn.

  Khối trả lời câu hỏi mục 8.5 (duyệt 2026-12-17) mà việc b0 dẫn chiếu **không có trên nhánh này**: nó nằm ở commit `9489d38` của
  nhánh `docs/adr-sync-2026-12-18`, chưa merge. b0 dùng các khuyến nghị đã nêu ở 8.2 (Q-P12: hạ trần theo số đo). Khi merge
  nhánh đó có thể xung đột ở dòng cuối của mục này.

  **(1) `stress_*` có sẵn** (`cargo test --release -p macon-engine --lib graphics::path::tests::stress -- --nocapture`, 8 vòng:
  5 của M1, 3 của M2; trung vị M1 [khoảng của cả 8 vòng]; `Err` = trả `Err(Budget)` đúng như test mong đợi):

  | Ca | ms | Ca | ms |
  |---|---|---|---|
  | arc chain 20.000, tô | 10,40 [8,27..10,49] | circle 99.998, tô | 34,03 [28,27..37,10] |
  | arc chain 70.000, tô (`Err`, cặp) | 12,92 [12,56..19,35] | circle 99.998, nét | 8,42 [8,16..10,03] |
  | star 101/50 tô NonZero / EvenOdd | 8,57 [7,77..13,23] / 7,64 [6,95..10,96] | 3.000 hình vuông, tô | 8,60 [8,56..9,46] |
  | star 301/150 tô NonZero / EvenOdd | 156,97 [156,03..217,32] / 147,36 [145,68..160,29] | 3.000 đường cong rời, tô, tolerance nhỏ nhất | 103,18 [102,15..109,70] |
  | star 601, 1001 tô (`Err`, cặp) | 0,34..0,46 | 5.000 đường cong, tô (`Err`, cặp) | 8,33 [7,37..9,54] |
  | star 10.001 tô (`Err`) | 1,15 [1,09..1,26] | 5.000 đường cong, nét (`Err`, trần đỉnh) | 59,87 [59,56..85,36] |
  | star 99.998 tô (`Err`) | 3,4..4,7 | đường cong dài, tô / nét | 0,28 [0,19..0,37] / 0,15 [0,14..0,30] |
  | star 99.998, nét | 12,23 [12,19..13,06] | `finish` 100.000 đoạn / quét đủ | 0,32 [0,30..0,34] / 0,62 [0,57..0,75] |

  **(2) Bench lưới** (polyline là biểu đồ vùng nhiễu, Bézier là chuỗi cubic nối nhau, nét rộng 2; ms là tổng `prepare` + kiểm
  trước + lyon; trung vị M2 [khoảng của 8 vòng M1+M2]; đỉnh/chỉ số đọc từ lưới, không phụ thuộc lượt):

  | Hình, phép | N | ms | µs/đoạn | V/đoạn, I/đoạn |
  |---|---|---|---|---|
  | polyline, tô (cả 4 tổ hợp tolerance × scale như nhau) | 1.000 | 0,633–0,752 [0,631..1,006] | 0,63–0,75 | 1,0 / 3,0 |
  | | 10.000 | 23,95 [23,91..24,63] | 2,4 | 1,0 / 3,0 |
  | | 100.000 | 2.338–2.381 [2.306..2.402] | 23–24 | 1,0 / 3,0 |
  | polyline, nét Miter/Butt (4 tổ hợp như nhau) | 1.000 | 0,128 [0,121..0,129] | 0,13 | 2,0 / 6,0 |
  | | 10.000 | 1,364 [1,292..1,383] | 0,14 | 3,07 / 6,34 |
  | | 100.000 | 12,95 [12,03..13,22] | 0,13 | 2,46 / 6,03 |
  | polyline, nét Round/Round (`s1 t0,05` … `s2 t0,05`) | 1.000 | 0,24–0,30 | 0,24–0,30 | 4,6–6,6 / 13,9–19,8 |
  | | 10.000 | 2,46–3,21 | 0,25–0,32 | 5,5–8,1 / 13,5–21,4 |
  | | 100.000 | 24,6–44,0 | 0,25–0,44 | 5,6–8,3 / 13,0–21,0 |
  | Bézier, tô (`s1 t0,1` … `s2 t0,05`) | 1.000 | 3,57–6,47 | 3,6–6,5 | 9,2–18,0 / 27,7–53,9 |
  | | 10.000 | 172,3–333,5 | 17–33 | 9,5–18,5 / 28,5–55,6 |
  | | 100.000 | `Err` sau 8,8–14,4 ms (cặp > 65.536, hoặc bước > 2^21 ở `s2 t0,05`) | — | — |
  | Bézier, nét Miter/Butt | 1.000 | 0,96–1,91 | 0,96–1,91 | 18,7–36,2 / 56–109 |
  | | 10.000 | 10,0–13,7; `s2 t0,05`: 18,10 (M1) / 23,49 (M2) | 1,0–2,35 | 19,7–37,7 / 58–113 |
  | | 100.000 | `Err` ở trần đỉnh sau 67,8–73,0 ms; `s2 t0,05`: `Err` ở trần bước sau 8,7–9,2 ms | — | — |
  | Bézier, nét Round/Round | 1.000 | 1,03–2,00 | 1,0–2,0 | 20,1–37,8 / 60–113 |
  | | 10.000 | 11,2–26,3 | 1,1–2,6 | 22,9–42,8 / 65–125 |
  | | 100.000 | `Err` ở trần bước (ước 6,3e6–2,0e7) sau 8,7–9,4 ms | — | — |

  Nét polyline 10.000 đoạn (ví dụ của mục 7): V = 30.665, I = 63.351 ⇒ `12·V + 4·I + 32` = 621.416 B ≈ 0,59 MiB mỗi khung; ước
  cũ (V ≈ 20.002, I ≈ 60.000, 0,46 MiB) thấp hơn 23 %.

  **Trường hợp xấu nhất ở trần** (trung vị M1 / M2, khoảng của 8 vòng):

  | Ca | Đạt tới | ms |
  |---|---|---|
  | W1 sao 363 đỉnh, tô, `s1` | 65.340 cặp (trần 65.536) | NonZero 250,9 / 251,0 (`t0,1`), 264,3 / 264,8 (`t0,05`); EvenOdd 235,4–249,2; khoảng 235,3..265,3 |
  | W1b sao 367 | 66.794 cặp ⇒ `Err` ở đếm cặp | 0,272 / 0,273 |
  | W2 sao 361 cạnh cong | 64.980 cặp, 78.698–157.035 bước | 254,8 / 255,0 (`s1 t0,1`); 272,1 / 271,1 (`s1 t0,05`); 289,8 / 289,2 (`s2 t0,05`); khoảng 253,9..297,7 |
  | W3 như W2, bán kính 4e5 (tolerance sàn 0,77) | 64.980 cặp | 416,7 / 420,3 [415,9..420,6] |
  | W4 84×84 vòng cong | 2.032.128 bước (trần 2^21) | tô `Err` ở trần đỉnh sau 929,3 / 901,0 [889,8..936,6]; nét `Err` ở trần đỉnh sau 63,4 / 48,2 [48,0..64,1] |
  | W5 polyline 100.000, nét Round rộng 36 | 2.000.038 bước | `Err` ở trần đỉnh sau 46,9 / 51,3 [46,8..51,8] |
  | W6 770 hình chữ nhật xếp chồng | 4.148.760 phép so (trần 4.194.304) | 7,79 / 7,72 [7,67..8,03], trong đó kiểm trước 7,3 |
  | W6b 1.540 hình chữ nhật | vượt trần phép so ⇒ `Err` | 7,63 / 7,66 [7,60..8,08] |
  | W7 vùng tô 100.000 đoạn (không chạm trần nào) | 0 cặp, 99.999 bước | 2.337,7 / 2.364,2 [2.329,7..2.370,6] |
  | W7 polyline 100.000, nét, `s2` | 100.000 bước | 12,29 / 13,08 |

  Một path ở trần chặn tốn 236–929 ms trước khi xong hoặc trả `Err`, và một path **không** chạm trần nào tốn 2,34 s: ngưỡng
  16 ms của mục 7 **không đạt**. Comment mã (C-P8, "khoảng 0,25 s") đúng cho W1 nhưng không phải trường hợp xấu nhất.

  **(3) ĐO-RAM** (`size_of`, align; M1 và M2 giống hệt): `Primitive` = 112 (8); gương `Primitive` hôm nay = 112 (khớp kiểu thật,
  nên gương đúng); gương có thêm biến thể `Path(PathPrimitive)` = **112**, tức thêm path **không** làm `Primitive` lớn hơn.
  `PathPrimitive` theo 3.1 (`Path` có `id: u64` + `PathStyle` + `Color` + `Option<Arc<Paint>>` + `offset: Point`) = 72; `Path`
  có `id` = 24; `PathStyle` = 12; `Path` hôm nay = 16; `Segment` = **28** (đã đo, khớp số tính ở 3.4); `StrokeStyle` 12, `Color`
  16, `Point` 8, `Option<Arc<Paint>>` 8. Biến thể lớn nhất vẫn là `TextPrimitive` = 112 (`RectPrimitive` 88, `ViewportPrimitive`
  40, `ClipGroup` 32, `SegmentPrimitive` 24, `Mesh` 48).

  **(4) Diện tích chồng của lưới** (6 ô của `golden_cpu::path_meshes`, tolerance 0,05, 4 scale; bội đếm tại mẫu theo luật
  top-left, ba lưới mẫu: 16 điểm, 4 mẫu chuẩn, tâm): **0** px² có bội > 1 ở cả 6 ô × 4 scale × 3 lưới mẫu, gồm 3 ô nét
  (zigzag Miter/Butt 8 tam giác, Round/Round 42–46, nét 0,5 dp đầu Square 42–60). Đối chứng bộ đếm (`path-b0-ovchk-1218`): nét
  tự cắt của 6.1 (`(10,10)→(50,50)→(50,10)→(10,50)`, rộng 8, Butt) cho 63,25 px² chồng ở 16 điểm, 66 px² ở 4 mẫu, bội lớn nhất 2;
  pixel `(29,29)` bội 2 ở cả 16 điểm, `(19,19)` và `(40,19)` bội 1: đúng 2/1/1 mà ca `semi_transparent_gradient_stroke_crossing`
  cần. Vậy bộ đếm thấy được chồng, và 6 ô golden không có chồng nào (chưa phải chứng minh cho mọi nét: b1 làm trên lưới ngẫu nhiên).

  **(5) Rasterizer của llvmpipe** (LLVM 15.0.7, Mesa 23.2.1, Vulkan, home1; dò ở M1, M2 cho kết quả giống từng dòng):
  - **Snap điểm con: `b = 8`, làm tròn gần nhất.** Cạnh trái của hình chữ nhật đặt tại `x = 10,5 + k·2^−12` px (qua tâm cột
    10): tâm được phủ với `k = 0..8`, không phủ từ `k = 9` (cạnh phải: ngược lại); bước `2^−8`: chỉ `k = 0` phủ. Tức đỉnh snap về
    lưới 1/256 px và `k·2^−12 ≤ 1/512` về nút dưới, trên 1/512 về nút trên. Ca hoà đúng 1/512 (`k = 8`) trên nút chẵn làm tròn về
    nút dưới (tương thích với hoà về số chẵn hoặc về −∞; chưa thử nút lẻ). Giống nhau ở 1 mẫu, từng mẫu trong 4 mẫu, trục x và y.
    Vị trí 4 mẫu đo lại: đúng bảng chuẩn (như WP-MSAA b0).
  - **Luật hoà: top-left ở cả bốn ca cạnh của 3.14**, không ca nào "cả hai" hay "không ai":
    `edge_through_a_standard_sample`: 1 mẫu 8/8 mẫu trên cạnh thuộc tam giác bên trái-trên; 4 mẫu: mẫu 0 và mẫu 3 mỗi mẫu 8/8 như
    vậy, mẫu 1, 2 không có ca hoà. `diagonal_through_pixel_centres`: 40/40 tâm thuộc tam giác trên. Hai tam giác chung cạnh đứng
    `x = 10,5`: 19/19 tâm thuộc tam giác phải; chung cạnh ngang `y = 10,5`: 19/19 thuộc tam giác dưới. `vertical_edges_through_pixel_centres`
    (1,5x, 1 mẫu): cột 1 trong 14/14, cột 31 ngoài 0/14, hàng 1 trong 29/29, hàng 16 ngoài 0/29; ở 4 mẫu không có mẫu nằm trên cạnh.
    Vậy hai tiền đề còn lại của 3.14 (snap `1/2^b` gần nhất, luật hoà cố định) **đạt trên llvmpipe home1**.
  - **`ε_q` của một lần trộn sRGB 8 bit**: đích 256×256 ghi một lần (không trộn), rồi một hình phủ kín trộn premultiplied
    source-over với alpha khác nhau mỗi hàng; so với giá trị thực tính ở `f64` từ mã đích đọc lại. Ghi không trộn: sai số 0. Một
    lần trộn, RGB: sai số lớn nhất 0,8997 mã ⇒ **`ε_q` = 0,3997** (lệch khỏi làm tròn gần nhất), 22.028/196.608 giá trị (11,2 %) khác
    làm tròn gần nhất; ca xấu nhất `x = 86, y = 204`, kênh B, đích 87, `α = 0,001818`, giá trị thực 87,1003, GPU 88. Alpha
    (lưu tuyến tính): sai số lớn nhất 0,5 (đúng điểm giữa, 152 ca), `ε_q` = 0. Giống nhau ở 1 và 4 mẫu, `Rgba8UnormSrgb` và
    `Bgra8UnormSrgb`. Giả định `ε_q = 0,1` của 6.1 **sai** trên llvmpipe; tính lại A.7 với `ε_q = 0,4` (phụ lục A.12): lệch lớn nhất
    trên lưới thử vẫn là 1, 2, 3, 4 mã sau 1..4 lần trộn, nên cổng 3/255 cho ≤ 2 lần trộn **giữ**. Khoảng trộn nhiều lớp rộng ra:
    trắng `α = 0,01` trên nền 0,1, 400 lớp: `[184, 246]`, số thực 253 vẫn ngoài khoảng (PA-39 vẫn bị bắt); tối 0,1 trên trắng,
    400 lớp: `[37, 204]`, số thực 46,4 **nằm trong** khoảng, nên nửa "tối trên trắng" của `many_faint_layers_stay_in_the_blend_interval`
    không bắt được PA-39 nữa; nửa "trắng trên tối" vẫn bắt. b1/b3 dùng `ε_q = 0,4` cho llvmpipe (hoặc `ε_q` của adapter đang chạy).
  - **WARP và lavapipe CI: không đo ở b0.** Hai adapter đó chỉ chạy qua CI, mà b0 không commit mã. Số duy nhất đã có là của WP-MSAA
    b0 (mục 10 của `changes/WP-MSAA.md`, CI run 49941845166): vị trí 4 mẫu đúng bảng chuẩn ở cả hai; resolve 2/4 mẫu của WARP ra 188
    (thực 187,52; llvmpipe ra 187). Đó là resolve, không phải trộn, nên không suy ra `ε_q` trộn, `b` hay luật hoà của WARP. Theo 3.14,
    test G-1/G-2 phải dò trên adapter đang chạy; b1 thêm phép dò `b`, luật hoà và `ε_q` vào bộ dò dùng chung để CI in số.

  **(6) Mô hình công và trọng số.** Từ 155 cấu hình không lỗi của M2 (91 tô, 64 nét) và 20 cấu hình `Err`; M1 cho cùng số tới ≤ 8 %
  (trừ hai ca ở trên); M3 vòng 1 và M4 (3 vòng) thêm chuỗi cung và số `shared`. Đơn vị: **1 đơn vị = 1 ns release trên home1.**
  - **Phí nền** (tam giác, tô hay nét): 1–5 µs mỗi path, gồm cấp phát `Mesh`. `prepare`: 25 ns/đoạn thẳng, 89 ns/đoạn Bézier;
    sắp xếp trong kiểm trước ≈ 53 ns/đoạn; đếm cặp ≈ 1,76 ns/phép so (W6: 7,3 ms cho 4.148.760 phép so).
  - **Công của lyon khi tô không tuyến tính theo `steps` và `pairs`** (bảng chưa kiểm của 8.3: câu trả lời là **không**). Cùng
    `n` = 100.000 đoạn, 0 cặp, cùng `steps`, phần lyon: vùng tô phẳng 24,6 ms, vùng nhiễu 349 ms, vùng nhiễu mạnh 2.360 ms. Đại lượng giải
    thích được là **hoạt động quét** `A` = Σ qua mọi đỉnh của path đã làm phẳng, số cạnh mà đường quét ngang qua đỉnh đó cắt (tính
    được trước lyon: làm phẳng, sắp xếp y, hai tìm kiếm nhị phân mỗi cạnh). Với vùng tô, lyon tốn ≈ 4,3–4,4 ns mỗi đơn vị `A`
    (`A` = 1,97e6 / 7,94e7 / 5,37e8 ở ba ca trên). `A` nằm giữa `n` và `n²`. Với sao, chi phí mỗi cặp tăng theo số cặp:
    1,06 µs/cặp ở 1.769 cặp, 1,37 ở 4.004, 1,79 ở 8.384, 3,74 ở 61.074.
  - **Phần lớn "cặp" của đường cong là chỗ nối kề nhau, và chúng gần như không tốn gì.** `overlapping_pairs` đếm mỗi chỗ nối hai
    Bézier là một cặp (comment ở `graphics/path.rs:547-552`). Số cặp chung đầu mút (`shared`, M3/M4): chuỗi cung 20.000 có 20.001 cặp
    thì 20.001 là chung đầu mút, tô hết 5,94 ms [5,93..5,95] (`t0,5`, 3 vòng M4); chuỗi Bézier 1.000–10.000 đoạn và lưới vòng: mọi cặp
    đều chung đầu mút; sao: 0 cặp chung (cạnh thẳng kề nhau đã bị `only_touches` loại); sao chữ S 101: 101 trong 5.050. Hạng cặp của
    mô hình vì vậy tính trên **cặp xa** `far = pairs − shared`. Chuỗi cung (M4, 3 vòng, `t0,5`): 2.000 cung 0,571 ms, 5.000 cung
    1,441 ms, 20.000 cung 5,936 ms, 60.000 cung 18,52 ms [18,47..18,52]; ở `t0,05` gần như không đổi (lyon làm phẳng cung 0,3 px
    thành một đoạn, trong khi `steps` ước gấp 3).
  - **Mô hình 3.5 như đã đăng ký** (`w_0 + w_n·n + w_s·steps + w_p·pairs + w_t·tests`), khớp tốt nhất bằng bình phương tối thiểu
    trên 89 cấu hình tô ≥ 0,1 ms: dự đoán / đo từ **0,014** đến 1,67. Tức có path tốn gấp 70 lần số mô hình cho phép; không bộ trọng
    số nào của mô hình đó chặn được thời gian tô.
  - **Mô hình đề xuất**: công thức, trọng số, cách tính và kết quả kiểm ở khối "Chốt ở b0" của mục 7. Tóm tắt: thêm `A`, cặp xa
    `far` thay `pairs`, `⌊far²/16⌋` và tách `w_s` tô/nét; trên trung vị từng cấu hình ≥ 0,1 ms, `u`/ns = 1,03–2,50 (tô, M2), 1,03–6,70
    (tô, M4), 1,00–5,00 (nét, M2). Lần lặp chậm nhất: 0,74–0,80 (tô), 0,87 (nét). Nét Round trên đường cong bị đếm thừa:
    `stroke_extra_steps` tính `steps × cung` cho nối Round, nhưng V của Round chỉ hơn Miter 3–14 % trên chuỗi Bézier trong khi `steps`
    gấp 8 lần, nên tỉ số 5,00 rơi vào đó. Chưa tính: công đếm `A` trong kiểm trước, 42–164 ns mỗi bước trong bản đo (gồm làm phẳng).
  - **Khung nhiều path trượt cache** (bench, chưa có bộ vẽ, chưa có ngân sách; 8 vòng, mỗi vòng 7 lần lặp; trung vị M1 / M2):

    | Khung | ms mỗi khung | `u` mỗi path (mô hình đề xuất) | Path mỗi khung ở 4.000.000 đơn vị ⇒ số khung để đủ (tính) |
    |---|---|---|---|
    | 100 polyline tô × 1.000 đoạn, `s1` / `s2` | 65,7 / 65,4 [63,9..76,1] (`s1`); 64,8 [64,4..67,7] (`s2`) | 768.625 | 5 ⇒ 20 khung |
    | 100 polyline nét Miter × 1.000, `s1` / `s2` | 12,2 [12,1..13,2] | 208.000 | 19 ⇒ 6 khung |
    | 100 Bézier nét Miter × 1.000, `s2` | 219,5–220,1 (M1); 185,4–186,6 (M2) | 2.710.400 (theo cấu hình lưới `bez1000 s2 t0,05`) | 1 ⇒ 100 khung |
    | 10 path W1 (sao 363, trần cặp) | 2.512,7–2.579,2 | không tessellate: `Err` ở đếm cặp nếu trần cặp hạ (mục 7) | trần hôm nay: mỗi khung một path 236–265 ms ⇒ 10 khung giật; trần đề xuất: 10 path trả `Err` trong kiểm trước (≤ 0,27 ms mỗi path, đo ở W1b với trần hôm nay; trần thấp hơn dừng sớm hơn), một khung |

  **Mâu thuẫn giữa kế hoạch và số đo** (không phải giữa kế hoạch và mã; mã khớp kế hoạch ở mọi chỗ b0 chạm tới):
  1. Mô hình công của 3.5 thiếu hạng hoạt động quét và hạng bậc hai theo số cặp, và hạng `pairs` tính cả chỗ nối kề nhau vốn rẻ;
     với các hạng đã đăng ký, công tô bị đánh giá thấp tới 70 lần. Cần thêm `A` (tính mới trong kiểm trước), đếm cặp xa và
     `⌊far²/16⌋`; đổi thiết kế đã đăng ký ⇒ **PM duyệt** trước b2 (D-1 của mục 7).
  2. `w_s` phải tách tô (220) và nét (100, cộng 30 cho phần nét thêm); `stroke_extra_steps` đếm thừa nối Round trên đường cong tới
     8 lần, nên trần bước từ chối oan nét Round trên Bézier (vd. 1.000 đoạn `s2 t0,05`: 208.206 bước ước, 1,8 ms thật).
  3. Ngưỡng đề xuất "tô ≤ 1 µs/đoạn" không đạt từ 10.000 đoạn và với mọi chuỗi Bézier; "nét Butt/Miter ≤ 2 µs/đoạn" đạt với polyline
     (0,13–0,14) nhưng không đạt ở nét Bézier 10.000 đoạn `s2 t0,05` của M2 (2,35). Công tô không tỉ lệ với số đoạn nên ngưỡng theo
     đoạn không dùng được cho tô.
  4. Một path ở trần chặn ≤ 16 ms không đạt (236–929 ms; 2,34 s ở path không chạm trần nào). Hạ riêng `MAX_CROSSING_PAIRS` và
     `MAX_FLATTEN_STEPS` không đủ cho tô: W7 chỉ có 99.999 bước, 0 cặp. Hạ `MAX_CROSSING_PAIRS` trên số cặp hôm nay còn từ chối oan
     chuỗi Bézier kề nhau (chuỗi 20.000 cung: 20.001 cặp, 6 ms). Đề xuất ở mục 7 (D-2, D-3).
  5. `ε_q` đo được 0,40, không phải 0,1 (xem (5)).

  **Không đo được ở b0**: snap, luật hoà và `ε_q` của WARP và lavapipe CI (cần CI, b0 không commit mã); mọi số trên RTX (#116);
  `render` p50 và lớn nhất mỗi khung, `tessellate_ns`, `tessellate_units`, `paths_deferred` (chưa có bộ vẽ: b3/b9); CPU khi cache
  trúng (≤ 0,1 µs/đỉnh: chưa có cache, b2/b9); công đếm `A` trong mã sản phẩm (chỉ có bản đo); hình xấu hơn các hình đã thử (vd.
  răng lược toàn cạnh dọc: `A` có thể gần `n²`, chưa đo). Ngưỡng chốt và đề xuất: mục 7.
- 2026-12-18, **b1: tham chiếu CPU (L-CPU, chỉ test).**
  - Nhánh `feat/wp-path-b1` tách từ `main` `a2b002f`.
  - Mã chỉ nằm ở hai chỗ:
    - `src/graphics/path_ref.rs` (mới, `#[cfg(test)]`);
    - `src/graphics/golden_cpu.rs`: một số mục chuyển sang `pub(crate)`, thêm `PATH_INK` và `path_image_size`, hành vi không đổi.
  - Không đổi mã sản phẩm, Cargo, shader, CI hay API công khai.
  - Commit:
    - `e04103b`: test đỏ (thân hàm là `todo!`);
    - `b1481db`: tham chiếu xanh, kèm CODEMAP.
  - Log thô và ảnh nằm ở `pm/tmp-path-b1` (ngoài repo).

  | Lượt `remote-check` | Lệnh | `REMOTE_EXIT` |
  |---|---|---|
  | `path-b1-red1-1218` | `cargo test … --lib graphics::path_ref`: 15/15 test của kế hoạch đỏ vì `todo!` (đỏ đúng lý do) | 101 |
  | `path-b1-green1-1218` | clippy + test: clippy đỏ (`chunks_exact_to_as_chunks`, `unnecessary_lazy_evaluations`); đã sửa | 101 |
  | `path-b1-green2-1218` | clippy + `--lib graphics::`: 178 qua, 2 đỏ (`fill_meshes_never_overlap`, `winding_oracle_agrees_with_lyon_away_from_edges`; xem dưới) | 101 |
  | `path-b1-diag1-1218`, `path-b1-diag2-1218` | test chẩn đoán tạm, không commit: rút gọn ca đỏ, quét đủ mẫu cho oracle | 101 / 0 |
  | `path-b1-green3-1218` | clippy sạch; `--lib graphics::` 179 qua, 0 đỏ, 3 bỏ qua; lượt `--ignored` của hai test chờ PM: cả hai đỏ như ghi dưới | 101 (chỉ do lượt `--ignored`) |
  | `path-b1-cand1-1218` | test tạm, không commit: in base64 8 ảnh ứng viên golden | 0 |
  | `path-b1-goldpatch1-1218` | tệp vá golden (không commit) với ảnh ứng viên chép tạm vào `tests/golden/cpu/`: clippy sạch, test xanh. Sau lượt này đã xoá ảnh và hoàn tác | 0 |
  | `path-b1-gate1-1218` | cổng engine đầy đủ. Dừng ở phía máy dev sau khoảng 1 phút (giới hạn thời gian đặt thiếu). Kiểm qua `path-b1-pscheck1-1218`: không còn tiến trình nào trên home1 | không có |
  | `path-b1-gate2-1218` | cổng engine đầy đủ ở `b1481db` + tài liệu: fmt, clippy, doc, `MACON_REQUIRE_GPU=1 cargo test --workspace` (1.433 qua, 0 đỏ, 34 bỏ qua), ranh giới, unittest tools, CODEMAP, `check_user_docs`, wasm | 0 |

  **Mô hình đã dựng**, đúng 3.14 và 6.1:
  - Đỉnh đi qua NDC `f32` rồi snap về lưới 1/256 px, làm tròn hoà về số chẵn.
  - Hàm cạnh tính bằng `i128`. Luật hoà top-left. Tam giác suy biến không phủ mẫu nào.
  - Vị trí mẫu: 4 vị trí chuẩn cho X4, tâm pixel cho Off.
  - Mỗi tam giác trộn tại từng mẫu, lưu 8 bit: RGB là mã sRGB, alpha tuyến tính. Ba lượt `mid`, `lo`, `hi`.
  - `ε_q` RGB = 0,40 (số đo b0). `ε_q` alpha = 0, vì `ceil`/`floor` đã gồm cả hai cách hoà.
  - Mẫu không chắc theo `δ` và `r`. Cạnh biên là mọi cạnh trừ cạnh trong (đúng 2 tam giác, đỉnh đối ở hai phía).
  - Cổng G-1/G-2: lệch ≤ 3/255. Riêng pixel có mẫu trộn quá 2 lần được qua nếu nằm trong `[resolve(lo) − 1, resolve(hi) + 1]`.
  - Không nới hằng số nào; mọi hằng số theo kế hoạch hoặc theo số đo b0.

  **Test.** 15 tên của hàng b1 đều có. Thêm `winding_oracle_holds_for_fills_and_non_round_strokes` (phần của Oracle 2 không
  mâu thuẫn, xem dưới). Mọi test xanh trừ hai test đánh `#[ignore]` chờ PM (lý do ghi trong thuộc tính và doc). Golden mới:
  không test nào cần (6.2).

  **Số đo.**
  - `msaa4_vs_16_point_statistics_are_recorded` (G-3): so tham chiếu X4 với ảnh 16 điểm (`render_paths`).
    - Ở mọi ô và mọi scale, (a) lệch 0 và "khác" lệch 0.
    - Bảng dưới là (b), cột "Gộp 4 scale" tính trên 14.100 pixel mỗi ô.
    - Mẫu không chắc gộp sáu ô: 2/5.772 (1x), 0/7.294 (1,25x), 0/8.840 (1,5x), 3/11.940 (2x).

    | Ô | Gộp 4 scale: pixel (b), lệch TB, max | 1x | 1,25x | 1,5x | 2x | Pixel loại (gộp) |
    |---|---|---|---|---|---|---|
    | sao NonZero | 582; 19,57; 71 | 90; 20,87; 71 | 140; 16,73; 71 | 168; 17,48; 71 | 184; 23,01; 71 | 0 |
    | sao EvenOdd | 750; 19,82; 71 | 116; 20,28; 71 | 180; 17,32; 71 | 216; 17,89; 71 | 238; 23,24; 71 | 0 |
    | blob Bézier | 492; 17,72; 90 | 84; 17,31; 90 | 114; 15,88; 71 | 126; 19,02; 71 | 168; 18,21; 71 | 2 |
    | zigzag Miter/Butt | 850; 21,27; 90 | 152; 23,95; 90 | 185; 20,35; 71 | 220; 19,84; 90 | 293; 21,55; 71 | 0 |
    | zigzag Round/Round | 798; 20,79; 90 | 143; 21,72; 90 | 170; 20,66; 71 | 209; 18,79; 71 | 276; 21,89; 71 | 2 |
    | nét 0,5 dp Square | 579; 22,23; 153 | 86; 25,07; 153 | 112; 21,06; 71 | 156; 23,25; 71 | 225; 21,03; 90 | 1 |

    Mô hình nửa mặt phẳng ở 6.1 dự kiến trung bình 17,09 và lớn nhất 71. Số thật lớn hơn ở đường cong và ở nét 0,5 dp tại 1x
    (lớn nhất 153: nét mảnh hơn 1 px nên mẫu trượt gần cả pixel), đúng như 6.1 đã báo trước.
  - `uncertain_samples_stay_under_one_percent_per_mode`: tỉ lệ mẫu không chắc lớn nhất là 0,269 % (1x, ô blob, X4: 2/744).
    Ngoài ra chỉ có 2x ô Round/Round X4 (2/2.368) và 2x ô 0,5 dp X4 (1/1.402) khác 0. Off: 0 ở mọi ô.
  - `blend_interval_contains_every_rounding`: sau 1..16 lần trộn, `mid` lệch khỏi `lo`/`hi` tối đa 1..16 mã.
  - Lưới nét, oracle 4: phần trăm mẫu X4 có bội > 1 (không cổng).
    - Bộ sinh của `fill_meshes_never_overlap`: 1.247.289/2.256.293 = 55,28 %.
    - Bộ sinh của Oracle 2: 469.880/996.092 = 47,17 %.

  **Mâu thuẫn với kế hoạch** (số đo bác kế hoạch; không phải mã sai so với kế hoạch). Hai test liên quan đánh
  `#[ignore]`, không nới hằng số, chờ PM.
  1. **I-P8 ("lưới tô của lyon không chồng") sai** (`fill_meshes_never_overlap`).
     - 2.000 lưới tô ngẫu nhiên, 4.837.378 mẫu phủ. Có 2 lưới có mẫu bội 2, cả hai thuộc nhóm đoạn suy biến.
     - Số cạnh: 123 cạnh chung cùng phía, 64.305 cạnh một tam giác, 29 suy biến, 57.778 cạnh trong.
     - Ca 705 (NonZero, 1,25x), rút gọn còn `M(22.5,11.5) M(31.5,10.5) L(21.805128,15.720316) L(5.5,24.5) L(2,35.5)`:
       - Hai tam giác mảnh của lyon chung một cạnh mà nằm cùng phía, nên chồng nhau ngay ở `f32` trước khi snap.
       - Hai mẫu X4 nằm đúng trên cạnh chung.
     - Ca 1767 (EvenOdd, 2x), rút gọn còn `M(22,7.5) L(17.212561,8.325420) L(7.5,10) L(5.5,24)`:
       - Một tam giác mảnh đổi chiều sau snap (dấu diện tích ở `f32` là −1, sau snap là +1).
       - Một mẫu Off bị phủ hai lần.
     - Hệ quả: các ca này có pixel trộn hai lần (C-P7 cho tô), và tham chiếu có đếm.
     - PM chọn một trong hai:
       - đổi I-P8 thành "bội > 1 hiếm, có đếm";
       - lọc tam giác mảnh hoặc cạnh cùng phía ở b2.
  2. **Oracle 2 cho nét `Round/Round` đỏ** (`winding_oracle_agrees_with_lyon_away_from_edges`). Lưới của lyon phủ mẫu cách
     đường tâm hơn `w/2 + khoảng an toàn`.
     - Khoảng an toàn là `2·tol + τ_o + r + ρ` = 0,1155 px.
     - Lượt thường (lấy mẫu): 1.000 lưới, 314.997 mẫu so, 85.003 mẫu trong khoảng an toàn, 21 mẫu lệch.
     - Quét đủ mẫu (`diag2`): 38 trong 199 ca nét `Round/Round` lệch.
       - Xa nhất: ca 394 (1,25x, w 38,76, 5 đoạn), 480 mẫu, 4,463 px; ca 904, 2,467 px.
     - Ca rút gọn nhỏ nhất:
       - ca 14: một `Quad` duy nhất `M(39.3839,29.8794) Q(52.378,41.7295; 28.3253,14.8893)`, w 11,48 dp, 1,5x, 1 mẫu, 0,133 px;
       - ca 89: polyline 6 đoạn, w 6,76, 2x, 1 mẫu, 0,1296 px.
     - Nguyên nhân chưa xác định: chưa tách được giữa cách lyon dựng nét và giả định "lyon làm phẳng trong đúng tolerance" của 6.4.
     - Theo 6.4: không nới, đã ghi ca nhỏ nhất.
     - Phần còn lại của Oracle 2 khớp 100 % ngoài khoảng an toàn: tô mọi luật, và nét kiểu khác. Lượt chạy:
       801 lưới, 241.062 mẫu so, 79.338 mẫu bị loại.

  **Lệch kế hoạch có chủ đích:**
  - Nét kiểu khác (không `Round/Round`) trong Oracle 2 chỉ dùng polyline. Lý do: khi đó mọi chỗ nối là đầu mút gốc đã biết.
  - Vùng loại quanh đầu mút có bán kính `w × miter_limit` (6.4). Thêm vùng loại bán kính `w` quanh đường con độ dài 0:
    lyon vẽ đầu nét ở đó, còn khoảng cách tới đường tâm không mô tả được.
  - `mesh_target` không đòi toạ độ dương: mũi nối Miter có thể ra phía âm, và phần đó không có mẫu để so.

  **Golden (6.2): chưa commit, chờ PM duyệt từng ảnh.**
  - Đã sinh 8 ảnh ứng viên `path_msaa4_{1x,1_25x,1_5x,2x}` và `path_aliased_*` từ `golden_cells`.
  - Ảnh nằm ở `pm/tmp-path-b1/golden-candidates/`. Ở đó có:
    - `README.md`: tên, cỡ, SHA-256, mô tả, số mẫu không chắc;
    - ảnh hiệu so với `path_*` 16 điểm;
    - ảnh phóng 8× vùng mép.
  - Cỡ: 8 ảnh tổng 14.647 B. Thư mục `tests/golden/cpu/` sẽ thành 60.071 B < 100 KiB.
  - Mẫu không chắc ở 1x X4: 2 mẫu.
  - Tệp vá test so golden: `pm/tmp-path-b1/golden-tests.patch`.
    - Nội dung: `check` thành `pub(crate)`, và test `path_reference_matches_msaa4_and_aliased_goldens` (ngoại lệ 5‰).
    - Đã chạy xanh với ảnh ứng viên ở lượt `path-b1-goldpatch1-1218`.

  **Chưa làm hoặc chưa kiểm ở b1:**
  - Golden #12 `path_alpha_msaa4_1x` và #13 `path_extreme_msaa4_1x` của 6.2 (ghi bước b1): chưa sinh, chưa có cảnh.
  - Phép dò `b`, luật hoà và `ε_q` cho CI (b0 mục 10 (5)): chưa làm. Bộ dò nằm ở `gpu/`, ngoài hai tệp được phép của b1.
  - Tham chiếu chưa dùng NDC thật của bộ vẽ: đường đỉnh hiện tại là pixel → NDC `f32` → pixel. b2/b3 phải nối với biến đổi thật.
  - WARP và lavapipe: chưa đo.
  - Chưa so tham chiếu với ảnh GPU nào. `Frame::compare` mới chỉ được kiểm bằng dữ liệu tự dựng.
- 2026-12-18, **b1 fix1: vòng sửa sau PM kiểm b1.**
  - Chỉ đổi test, tham chiếu CPU `cfg(test)`, golden và tài liệu. Không đổi mã sản phẩm, Cargo, shader, CI hay API công khai.
  - Commit:
    - `859f73b`: thêm 8 golden đã duyệt và test so golden;
    - `1e8de98`: tách test I-P8 (B1);
    - `a7a18f5`: khẳng định các mẫu lệch đã biết của Oracle 2 cho nét `Round/Round` (B2);
    - `93d7c83`: CODEMAP (184 test đơn vị trong `graphics`);
    - commit tài liệu này.
  - Log thô và ảnh nằm ở `pm/tmp-path-b1/fix1`, `pm/tmp-path-b1/golden-candidates2` (ngoài repo).

  | Lượt `remote-check` | Lệnh | `REMOTE_EXIT` |
  |---|---|---|
  | `path-b1f1-diag1-1218` | cây dàn dựng ngoài repo (`199c32c` + test chẩn đoán tạm, không commit): `sha256sum` và trích `stroke.rs` của `lyon_tessellation-1.0.23` trong registry home1, rồi `cargo test --release … diag_b2_round_strokes` (quét đủ mẫu, ba tolerance) | 0 |
  | `path-b1f1-t1-1218` | worktree: fmt, clippy `-D warnings`, `--lib graphics::path_ref`: 16 qua, 2 đỏ đúng lý do (hai hằng `KNOWN_*` còn rỗng, log in tập thật); golden mới xanh | 101 |
  | `path-b1f1-diag2-1218` | cây dàn dựng (`a7a18f5` + `golden-tests2.patch` + hai test tạm): chẩn đoán theo cơ chế và phủ thiếu; sinh hai ảnh ứng viên #12, #13 | 0 |
  | `path-b1f1-goldpatch2-1218` | cây dàn dựng (`a7a18f5` + `golden-tests2.patch` + hai ảnh ứng viên): fmt, clippy, test so golden và `golden_cpu`: 11 qua | 0 |
  | `path-b1f1-gate1-1218` | cổng engine đầy đủ ở `93d7c83` + tài liệu này: fmt, clippy, doc, `MACON_REQUIRE_GPU=1 cargo test --workspace -- --nocapture` (1.437 qua, 0 đỏ, 32 bỏ qua; b1 là 1.433 / 34: hai `#[ignore]` của `path_ref` đã bỏ, thêm hai test), 0 dòng `SKIPPED:`, ranh giới, unittest tools (282), CODEMAP, `check_user_docs`, wasm | 0 |

  **(A) Golden đã duyệt.**
  - 8 ảnh `path_msaa4_{1x,1_25x,1_5x,2x}`, `path_aliased_*` chép nguyên byte từ `pm/tmp-path-b1/golden-candidates`.
  - SHA-256 của tệp và của blob trong index khớp README ở đó. Không chạy `MACON_UPDATE_GOLDEN`.
  - `tests/golden/cpu/`: 16 tệp, 60.071 B < 100 KiB.
  - Test `path_reference_matches_msaa4_and_aliased_goldens` (tệp vá b1) xanh trên home1 (`path-b1f1-t1-1218`).

  **(B1) I-P8 (quyết định PM: I-P8 là đích của b2; ở b1 có 2 ca đã biết).**
  - `fill_meshes_never_overlap` (`#[ignore]`) được tách thành hai test xanh, cùng bộ sinh `fill_cases` (seed cố định, 2.000 lưới).
  - `fill_meshes_never_overlap_away_from_degenerate_triangles`:
    - Loại lưới có tam giác diện tích 0 sau snap, hoặc có cạnh chung mà hai tam giác cùng phía sau snap (`EdgeKind::SameSide`).
    - Tam giác mảnh đổi chiều khi snap (ca 1767) thuộc tiêu chí thứ hai: đỉnh đối của nó sang cùng phía với tam giác kề.
    - Lưới đối chứng (hai tam giác chồng, không chung cạnh) không bị loại và bị phát hiện chồng, nên tiêu chí loại không che
      phép kiểm.
    - Số đo: 2.000 lưới, 99 bị loại, 1.901 được kiểm, 4.579.898 mẫu phủ, 0 chồng. Cạnh: 123 cùng phía, 29 suy biến.
  - `known_overlap_cases_are_exactly_the_recorded_ones`:
    - Khẳng định đúng tập `[(705, [2 mẫu X4, 0 mẫu Off]), (1767, [0, 1])]`, và mọi ca chồng đều thuộc tiêu chí loại.
    - Khi b2 lọc tam giác suy biến/mảnh trong tessellation CPU, test này đỏ. Lúc đó thay cả hai test bằng
      `fill_meshes_never_overlap` nghiêm ngặt.
  - Mục 3.11, 4 (I-P8) và 6.4 (Oracle 4) đã ghi: I-P8 là đích của b2; ở b1 có 2 ca đã biết.

  **(B2) Oracle 2, nét `Round/Round`: chẩn đoán.** Kết luận: **lưới của lyon lệch hơn dung sai tài liệu của nó; không do giả
  định của oracle về cung tròn.** Oracle giữ nguyên. Đây là **phát hiện sản phẩm**: lưới nét `Round/Round` phủ mẫu cách hình
  học lý tưởng (mọi điểm cách đường tâm ≤ w/2) tới **4,46 px** ở tolerance 0,05 (ca 394, w = 48,45 px).
  - Nguồn (đọc trong registry home1, `stroke.rs` SHA-256 `bafa0a84…aa6af0`, giống bản cục bộ):
    - Tài liệu `StrokeOptions::tolerance` (`lib.rs:347-352`): "Maximum allowed distance to the path when building an
      approximation". Mục "Flattening and tolerance" (`lib.rs:166-173`): khoảng cách lớn nhất giữa đường cong và bản làm phẳng.
    - Cung tròn của nối và đầu nét: `tessellate_arc` (`stroke.rs:2660-2700`) đặt đỉnh tại `position_on_path + n × w/2` với `n`
      đơn vị (`stroke.rs:2724-2726`). Vậy đa giác **nội tiếp** vòng bán kính w/2, không bao giờ ra ngoài.
    - Số đoạn cung (`num_arc_subdivisions`, `stroke.rs:2797-2817`): `2^round(log2(ceil(φ / s)))` với
      `s = 2·acos((h − τ′)/h)`, `h = w/2`, `τ′ = min(τ, h)`. Vì làm tròn `log2`, số đoạn có thể chỉ bằng `ceil(φ/s)/√2`.
      Khi đó độ lệch vào trong của cung tới `h·(1 − cos(√2·acos(1 − τ/h))) ≈ 2τ`, gấp đôi dung sai tài liệu, nhưng chỉ
      vào trong. Đầu nét tròn bị bỏ hẳn khi `h < τ` (`stroke.rs:2522`).
    - Bước làm phẳng của đường cong (`fixed_width_step_impl`, `stroke.rs:1572-1590`; `flattened_step`, `:1764-1828`): khi
      hai dây cung liên tiếp quay góc `θ < 90°` (`v0·v1 > 0`), lyon đặt `LineJoin::Miter` không có giới hạn miter. Đỉnh hai
      phía đặt ở `position ± normal × h`, với `normal` dài `1/cos(θ/2)` (`compute_normal`, `math_utils.rs:16`).
      - Công thức phủ thừa: **`h·(1/cos(θ/2) − 1)`**, tới `h·(√2 − 1) ≈ 0,414·h` khi `θ → 90°`.
      - `θ` không bị tolerance chặn: dây cung gần chỗ cong gắt rất ngắn nên quay gắt mà vẫn sát đường cong trong `τ`.
    - Đỉnh phía trong ở chỗ nối thật (`compute_join_side_positions_fixed_width`, `stroke.rs:1649-1755`; đỉnh sau
      `:1739`): đỉnh cách đường tâm ≤ w/2, nhưng tam giác nối nó với đỉnh của đoạn kề có thể phủ ra ngoài nét.
  - Thực nghiệm (test tạm, không commit; dựng lưới lyon trực tiếp với `VertexSource` của từng đỉnh. Ở tolerance 0,05 lưới
    tự dựng giống từng đỉnh, từng chỉ số với `Path::stroke_mesh`, kiểm ở mọi ca). 183 lưới nét `Round/Round` của dòng ca
    `run_oracle(true)`. Quét đủ mẫu X4 và tâm. Oracle làm phẳng ở `τ_o = 0,002`, khoảng `2τ + τ_o + r + ρ`:

    | Tolerance lyon | Ca có mẫu phủ thừa vượt khoảng | Phủ thừa lớn nhất | Phủ thiếu lớn nhất |
    |---|---|---|---|
    | 0,05 | 35 | 4,4625 px | 0,6547 px |
    | 0,01 | 30 | 2,0934 px | 0,6547 px |
    | 0,001 | 18 | 1,7147 px | 0,6547 px |

    - Lệch không giảm về 0 khi tolerance nhỏ 50 lần. Có ca tăng: ca 784 lệch 0 → 0,83 → 1,71 px. Vậy lệch không phải là một
      dung sai tính được từ tolerance, và không có công thức khoảng an toàn nào theo tolerance sửa được oracle.
    - Theo đỉnh lưới (tolerance 0,05):
      - đỉnh trên cung và cạnh (`|pos − pop| = w/2`): cách đường tâm − w/2 lớn nhất 0,0000 px (nút đầu mút) và 0,0018 px
        (bước làm phẳng, sai số `τ_o` của oracle);
      - đỉnh miter của bước làm phẳng: tới 4,75 px, `|pos − pop|/h` tới 1,4067 (`θ ≈ 90°`);
      - đỉnh sau ở chỗ nối: tới 0,0195 px.
    - Khớp công thức ở đỉnh tệ nhất:
      - ca 394: `|pos − pop|/h` = 1,2024 (`θ` = 67,4°), `h·(tỉ − 1)` = 4,904 px; đo 4,751 px (đỉnh), 4,4625 px (mẫu);
      - ca 28: 1,1676, công thức 0,7932, đo 0,7932;
      - ca 14: 1,1046, công thức 0,9006, đo 0,9000.
    - Theo tam giác phủ mẫu lệch (tolerance 0,05): 947 mẫu thuộc tam giác có đỉnh miter của bước làm phẳng (M1, tới 4,4625 px).
      104 mẫu thuộc tam giác có đỉnh sau ở chỗ nối (M2, tới 1,4756 px). **0** mẫu thuộc tam giác chỉ có đỉnh trên vòng (cung
      tròn không gây lệch).
    - Mỗi ca lệch chỉ thuộc một cơ chế:
      - M2 không đổi theo tolerance: ca 89 có 0,1296 px ở cả ba tolerance (polyline 6 đoạn, không đường cong); các ca 143,
        269, 279, 509, 773 cũng vậy.
      - M1 giảm nhưng không biến mất: ca 394 có 4,46 → 0,98 → 0 px; ca 28 có 0,57 → 1,39 → 0,77 px.
    - Theo phần gần nhất của đường tâm (tolerance 0,05): đầu nét 0 mẫu; nối 595 mẫu (tới 4,4625, mũi miter quanh đỉnh gốc
      gần chỗ cong gắt); đoạn thẳng 88 (tới 1,4756); đường cong 368 (tới 2,4739). Chỗ nhiều phần path gần nhau (cắt nhau):
      319 mẫu, tới 0,9799.
    - Phủ thiếu (mẫu trong nét mà lưới không phủ), cơ chế M3 chưa xác định:
      - 5 ca (333, 533, 638, 758, 773), tới 0,6547 px, không đổi theo tolerance;
      - gần đoạn thẳng, phần lớn ở chỗ nhiều phần path gần nhau;
      - lượt lấy mẫu 400 mẫu mỗi ca chưa gặp, nên không có trong tập `known_*`.
  - Giả định sai của 6.4: "nét: `2 × tolerance` (một lần cho đường tâm, một lần cho cung nối/đầu tròn)", tức coi viền nét
    của lyon là phần bù đúng của đường tâm đã làm phẳng trong `τ`, cộng cung tròn sai trong `τ`. Sai ở ba điểm:
    - M1: miter tại bước làm phẳng, lệch `h·(1/cos(θ/2) − 1)`;
    - M2: tam giác đỉnh phía trong ở chỗ nối;
    - cung tròn: lệch tới ≈ 2τ, nhưng chỉ vào trong. Chưa gây lệch nào vượt khoảng, nên không đổi.
    PM đoán dung sai phải tính theo công thức cung tròn bán kính w/2: thực nghiệm bác (0 mẫu lệch từ cung).
  - Test (thay `winding_oracle_agrees_with_lyon_away_from_edges`, đã `#[ignore]`):
    - `known_round_stroke_mismatches_are_exactly_the_recorded_ones` chạy Oracle 2 trên mọi ca, gồm nét `Round/Round`, và
      khẳng định ba điều:
      - tô và nét kiểu khác: 0 lệch;
      - mọi mẫu lệch là lưới phủ mẫu oracle nói ở ngoài;
      - tập `(ca, số mẫu)` đúng bằng `[(94, 2), (123, 3), (279, 1), (509, 1), (639, 1), (668, 1), (698, 1), (773, 1),
        (778, 3), (904, 7)]` (21 mẫu trên 314.997 mẫu so). Cơ chế theo chẩn đoán: M2 ở ca 279, 509, 773; M1 ở các ca còn lại.
    - Khi lưới nét được sửa, test đỏ. Lúc đó thay bằng `winding_oracle_agrees_with_lyon_away_from_edges` nghiêm ngặt.
    - `winding_oracle_holds_for_fills_and_non_round_strokes` giữ nguyên: 801 lưới, 241.062 mẫu so, 0 lệch.
  - Số của b1 ("38 trong 199 ca", khoảng 0,1155 px với `τ_o` 0,01) đếm trên lượt chẩn đoán khác. Ở đây là 35 trong 183, với
    `τ_o` 0,002. Chưa đối chiếu lại cách đếm của b1.
  - Không còn `#[ignore]` nào trong `path_ref.rs`.

  **(C) Golden #12, #13: ứng viên, chưa commit, chờ PM.**
  - Ảnh và README ở `pm/tmp-path-b1/golden-candidates2/`. README ghi tên, cỡ, byte, SHA-256, mô tả từng ô, số mẫu theo ô,
    mẫu không chắc. Kèm ảnh phóng 8×.
  - `path_alpha_msaa4_1x.png`: 120×80, 1.640 B, `fab17b34…3b00e28c`. 0 mẫu không chắc.
    - Hàng tô (sao EvenOdd, vuông lồng ngược chiều, vuông lồng cùng chiều) không mẫu nào trộn hai lần.
    - Hàng nét (polyline tự cắt Miter/Butt và Round/Round, vòng Bézier tự cắt) có 68 / 68 / 39 mẫu trộn hai lần (C-P7).
  - `path_extreme_msaa4_1x.png`: 120×80, 1.470 B, `d69f5e64…63f029a5`. 1 mẫu không chắc (ô toạ độ 1/3 px).
    - Nội dung: hình < 1 px, nét 0,25 px, đoạn độ dài 0, điểm lặp, đường con một điểm xen kẽ, toạ độ lẻ 1/3 px.
  - Cỡ nếu thêm: 60.071 + 3.110 = 63.181 B < 100 KiB.
  - Tệp vá `pm/tmp-path-b1/golden-tests2.patch` (chưa commit) gồm:
    - `alpha_cells`, `extreme_cells` (dựng cảnh, `cfg(test)`);
    - test `path_reference_matches_alpha_and_extreme_goldens`: so như `path_*`, và khẳng định hàng tô của #12 không trộn
      hai lần, hàng nét có.
    - Đã xanh với ảnh ứng viên ở `path-b1f1-goldpatch2-1218`. Áp xong phải sinh lại CODEMAP.

  **Chưa làm hoặc chưa kiểm ở b1 fix1:**
  - Cơ chế M3 (phủ thiếu tới 0,65 px) chưa xác định.
  - Chưa so lưới nét với lyon bản khác 1.0.23, và chưa thử cách sửa (giới hạn miter ở bước làm phẳng, hay bộ dựng nét khác).
  - Không có test đột biến cho Oracle 2: theo nhánh (iv) oracle không đổi. Tập `known_*` khác 0 cho thấy oracle bắt được lệch
    thật của lưới.
  - Phần "chưa kiểm" của b1 vẫn còn: phép dò `b`/luật hoà/`ε_q` cho CI, NDC thật, WARP và lavapipe, so với ảnh GPU.
- 2026-12-18, **b1: quyết định của PM sau fix1 và hai golden cuối.**
  - **Golden #12 `path_alpha_msaa4_1x` và #13 `path_extreme_msaa4_1x`: PM đã xem và duyệt** đúng các byte (SHA-256 `fab17b34...3b00e28c`,
    `d69f5e64...63f029a5`), thêm cùng test so golden. `tests/golden/cpu/` còn 63.181 B < 100 KiB. Hàng tô của #12 không mẫu nào trộn hai lần;
    hàng nét có mẫu trộn hai lần ở chỗ tự cắt (C-P7); #13 có đúng một mẫu không chắc.
  - **Phát hiện lyon (nét Round/Round phủ thừa tới 4,46 px ở tolerance 0,05): PM chấp nhận cho V1, có điều kiện.** Lý do: tham chiếu CPU
    so GPU với **cùng lưới tam giác của lyon**, nên độ lệch của lyon so với hình học lý tưởng KHÔNG làm sai cổng GPU-so-CPU (đích của
    b3 trở đi); đây là vấn đề chất lượng hình, tỉ lệ theo bề rộng nét (M1 tối đa 0,414 x nửa bề rộng; M2 tối đa khoảng 1,5 px trên ca đo).
    Điều kiện: (a) b2/b3 ghi giới hạn này vào tài liệu người dùng (SDK.md) như giới hạn của V1; (b) b9 đo độ lệch trên các nét UI điển hình
    (1 đến 4 px) và ghi số; (c) nếu số đó lộ ra mắt thường, mở bước sửa: tự làm phẳng đường cong trước khi stroke (loại M1) và xử lý nối
    phía trong (M2). Không nới `known_*`: tập lệch chính xác 10 ca, 21 mẫu vẫn là đối chứng; đổi lyon hay cách dựng nét thì test đỏ để
    xem lại. 5 ca phủ thiếu tới 0,65 px chưa rõ cơ chế: ghi là việc chẩn đoán còn mở của b2.
  - **I-P8** vẫn là đích của b2 (lọc tam giác suy biến sau snap để khôi phục bội = 1); `known_overlap_cases_*` sẽ đỏ khi đó và đổi thành
    test nghiêm ngặt.
- 2026-12-18, **b2: phần CPU của bộ vẽ path (chưa nối `draw.rs`).** Nhánh `feat/wp-path-b2`, chưa push.
  - **Commit.**
    - `1e4eafa` test đỏ trước (riêng commit);
    - `5c327bb` mã: `graphics/path.rs` (PathId, hộp bao, đồng hồ công, mô hình công D-1, trần D-2/D-3, lọc I-P8, sửa
      `stroke_extra_steps`), `gpu/path.rs` mới (khoá, cache, ngân sách khung, hoãn/chống bỏ đói, cull, áp lực bộ nhớ, ghi đỉnh),
      `gpu/paint.rs` (`encode_translated`, `push_record`), CODEMAP;
    - `a416833` `docs/SDK.md` (giới hạn nét Round của V1) và `docs/RELEASE_NOTES.md` ("Chưa phát hành", Thay đổi hành vi);
    - `0e03169` ghi số đo của `ACTIVITY_COUNT` vào doc của hằng (giá trị không đổi), CODEMAP;
    - `79bb835` bỏ liên kết doc tới hằng `pub(crate)` trong `//!` của module công khai (gate lỗi `cargo doc`), CODEMAP;
    - commit ghi mục này.
  - **Đỏ trước, xanh sau.** `path-b2-red1-1218` (`REMOTE_EXIT=101`): 44 test đỏ (todo hoặc đúng khẳng định mong đợi), 41 qua.
    Đỏ: 25 test `gpu::path` (cả danh sách b2 cộng `memory_pressure_evicts_once_per_transition`,
    `work_per_path_is_capped_at_u_path_in_every_mode`, `at_most_one_starved_path_runs_per_frame`,
    `offscreen_frames_have_no_frame_budget`), 2 test `gpu::paint` (`path_record_is_eight_words_after_the_gradient`,
    `translated_gradient_header_matches_a_translated_gradient`), 16 test `graphics::path` (PathId, hộp bao, bão hoà, dừng đếm cặp
    theo ngân sách, trần cặp xa, trần bước 2^18, trần `U_PATH`, công tiêu đúng bằng `work_split`, `A` so vét cạn, ước lượng nối
    tròn, hướng sau snap, hai test `stress_*`), và `path_ref::fill_meshes_never_overlap` (đỏ đúng ở ca 705 X4 và 1767 Off).
    `equality_uses_the_id_first_then_the_content` qua ngay ở lượt đỏ: `eq` derive cũ đã so nội dung; test chỉ giữ hành vi.
    Xanh: `path-b2-g3-1218` (`REMOTE_EXIT=0`): clippy `-D warnings` sạch, 118 test lọc (`gpu::path`, `graphics::path`,
    `gpu::paint`, `graphics::path_ref`) qua, gồm cả 44 test đỏ.
  - **Sửa test sau lượt đỏ (lỗi của test, không nới khẳng định):**
    - `arc_chain`: điểm cuối cung cuối đặt đúng bằng điểm đầu. Trước đó sai số `f32` để lại một cạnh đóng dài ≈ 0, làm cung đầu
      và cung cuối thành một cặp xa (chuỗi 100 và 70.000 cung: `far` = 1 thay vì 0).
    - `pair_cap_counts_only_far_pairs`: chữ X hai đường con có **4** cặp xa (khi tô, mỗi đường con có thêm cạnh đóng), không
      phải 1; trần 3 từ chối, trần 4 nhận.
    - `stress_large_legitimate_paths_are_not_rejected`: 3.000 đường cong rời ở `MIN_TOLERANCE` ước 282.000 bước, chạm trần bước
      2^18 trước trần công; khẳng định đổi thành `Err(Budget)` của trần bước, và thêm ca tolerance 0,02 (≈ 199.000 bước) chạm
      `U_PATH`.
    - `fill_meshes_keep_one_orientation_after_snapping`: cho phép tam giác diện tích 0 sau snap (không phủ mẫu nào, lọc giữ lại);
      mọi tam giác diện tích khác 0 cùng một hướng.
    - `cache_never_keeps_path_data_alive`: ngân sách `Some(0)` làm path lỗi bị hoãn ngay ở phí đầu, không tới bước kiểm toạ độ;
      ngân sách đổi thành công của lưới đầu + phí đầu của path lỗi.
    - `translated_gradient_header_matches_a_translated_gradient`: gốc 200..600 cho điểm thử ở pixel âm (khẳng định phạm vi của
      chính test đỏ); đổi gốc thành 500..900.
    - Clippy: hằng `17.212_561` → `17.212_56` (cùng giá trị `f32`, theo gợi ý `excessive_precision`).
    - Mã: `⌊far²/16⌋` nay bão hoà cả tổng khi `far²` tràn (test `work_units_saturate` đỏ ở lượt `path-b2-g1-1218`).
  - **Quyết định cài đặt trong phạm vi b2.**
    - `PATH_ENTRY_BYTES` = **256**. Cận dưới `size_of` khoá + mục + hai từ của bảng băm: 160 B (in ở
      `cache_charges_capacity_and_entry_overhead`, lượt gate); bảng băm thêm một byte điều khiển mỗi ô và tải tối đa 7/8.
    - `ACTIVITY_COUNT` = **170** (giữ số tạm, nay chốt). Đo bản trong mã (`Prepared::sweep_activity`, release, home1, test tạm
      không commit trong bản chép `pm/tmp-path-b2/meas/tree`, lượt `path-b2-meas2-1218`, `REMOTE_EXIT=0`; `path-b2-meas1-1218`
      `REMOTE_EXIT=101` vì ca 100.000 đoạn vượt `MAX_PATH_SEGMENTS`, sửa thành 99.998). Kiểm home1 trước bằng remote-check
      (`path-b2-idle1-1218`: không có tiến trình cargo/rustc nào; loadavg 1 phút 1,84 do lượt build của chính b2 vừa xong; đầu lượt
      đo 0,25). 5 vòng, mỗi vòng trung vị của 3–200 lần gọi; ns trên bước ước lượng, **trung vị 5 vòng [nhỏ nhất..lớn nhất]**:
      vòng 99.998 đoạn 150,8–152,2 [114,0..152,7]; vòng 10.000: 118,6–119,2 [89,2..120,0]; Bézier 10.000 nối nhau 99,5–115,4
      [78,1..115,9]; vòng 1.000: 80,6–80,9 [60,6..81,8]; Bézier 1.000: 71,5–78,5 [53,6..78,6]; sao 61: 65,6–65,8 [57,5..66,2];
      chuỗi 20.000 cung: 35,2–70,6 [26,4..70,7]. Lớn nhất 152,7 < 170 (tăng theo `log n` do sắp xếp; `n` ≤ 100.000). Vòng đầu
      nhanh hơn các vòng sau ≈ 25 % ở mọi cấu hình (chưa rõ lý do, có thể tần số CPU).
    - Nối tròn: `stroke_extra_steps` tính một cung ở mỗi chỗ nối giữa hai đoạn vẽ và ở mỗi chỗ quay gắt trong đường cong (1 mỗi
      bậc 2, 3 mỗi bậc 3), thay cho mỗi bước làm phẳng. Polyline không đổi. `w_r` = 30 giữ nguyên: kiểm bằng Python cục bộ trên log
      b0 (`pm/tmp-path-b2/wr/wr_check.py`, kết quả `wr_check.out`), 45 cấu hình nét Round trên đường cong (Bézier, loops) của M1–M4:
      `u_mới`/ns trung vị nhỏ nhất **1,32**, so với lần lặp chậm nhất nhỏ nhất **1,07** (cả hai ở Bézier 10.000 `s2 t0,05`, M3).
      Giả định: hình `bez*`/`loops*` của b0 là Bézier bậc 3 (kit b0 không còn mã nguồn); nếu là bậc 2 (1 chỗ quay mỗi đoạn) thì
      lần chậm nhất xuống 0,94.
    - Cache: lỗi tất định (`Budget`, `InvalidPath`) vào cache, hoãn thì không. Lần thử trượt đầu tiên của khung và path bị hoãn
      lâu nhất đã ≥ `DEFER_MAX` khung liền (theo thứ tự lần hoãn đầu) được miễn ngân sách khung; trần `U_PATH` áp ở mọi chế độ.
      Mục cỡ: biết trước công, hoãn nếu công không vừa, rồi xin chỗ, rồi mới tessellate lại; bị từ chối chỗ thì tính là trúng, không
      tessellate. Bản ghi hoãn của path không xuất hiện trong một khung bị bỏ (đếm lại từ đầu). Cull dùng hộp bao điểm điều khiển
      (đã nhân scale, cộng offset), nét nới `w·s/2 × max(miter_limit, √2)`, thêm lề 1 px; `NaN` không cull.
    - `encode_translated` dời điểm đầu (tuyến tính) hay tâm (xuyên tâm) bằng `f64` trước khi tính header; `offset = 0` dùng đúng
      giá trị cũ nên header trùng từng bit với `encode` (test kiểm 1.000 ca).
  - **(a) I-P8.** `drop_folded_triangles` (chỉ lưới tô): snap toạ độ pixel về lưới 1/256 (`round_ties_even`, `i128`), bỏ tam giác
    có hướng sau snap khác 0 và ngược hướng chung (dấu tổng diện tích có hướng `f64`); tam giác diện tích 0 sau snap được giữ (không
    phủ mẫu nào). `known_overlap_cases_are_exactly_the_recorded_ones` (705, 1767) thay bằng `fill_meshes_never_overlap` nghiêm ngặt
    trên mọi ca tô (đỏ ở lượt đỏ đúng hai ca đó; xanh từ `path-b2-g1-1218`). Lượt gate: 2.000 lưới, 4.837.378 mẫu phủ (bằng đúng lượt đỏ: lọc không làm mất mẫu nào), 0 ca chồng. Tập `known_round_stroke_mismatches_*` không
    đổi (lọc chỉ áp cho lưới tô; test xanh ở `path-b2-g3-1218`). Giới hạn: snap tính ở `offset = 0`; `offset` không là bội của
    1/256 px có thể đổi kết quả snap của tam giác mảnh (chưa kiểm; b3 vẽ với offset thật).
  - **(b)** `docs/SDK.md` mục 9: một đoạn giới hạn V1 của nét Round (phủ thừa tới 4,46 px ở tolerance 0,05; M1 tối đa 0,414 × nửa
    bề rộng; M2 tới khoảng 1,5 px; phủ thiếu tới 0,65 px). Không ghi số hiệu WP/ADR (theo `check_user_docs.py`).
  - **(c) Chẩn đoán M3** (phủ thiếu tới 0,65 px, 5 ca). Chạy trong bản chép từ `git archive HEAD` ở `pm/tmp-path-b2/m3/tree`
    (mã chẩn đoán `diag_m3.rs`, không commit), lượt `path-b2-m3-1-1218` (`REMOTE_EXIT=101`, lỗi cú pháp của mã chẩn đoán),
    `path-b2-m3-2-1218` và `path-b2-m3-3-1218` (`REMOTE_EXIT=0`). Kết luận: **cả 5 ca là lỗi của lưới lyon 1.0.23, không phải của
    oracle**, ở phía trong (phía sau) của chỗ nối khi hình chiếu của đỉnh phía sau `P = h·tan(φ/2)` (φ là góc lệch hướng) vượt độ dài
    cạnh kề. Hai cơ chế:
    - **(a) một phía**: đúng một cạnh kề ngắn hơn `P`. `back_vertex_overshoots` (`stroke.rs:1700`) là false nên lyon vẫn dùng đỉnh
      miter phía sau M; tứ giác cạnh dài dừng ở M, phần chữ nhật còn lại trông vào cạnh ngắn, mà tứ giác cạnh ngắn bị lộn nên không
      phủ. Cùng đỉnh M gây phủ thừa M2: M2 và M3(a) rất có thể là hai mặt của một lỗi (ca 773 có cả hai; chưa kiểm trên mọi ca M2).
      Ca 533, 758, 773 (và 638 ở tolerance ≤ 0,01).
    - **(b) gập**: cả hai cạnh ngắn hơn `P` và φ > 90°, nối không phải Miter còn trong giới hạn. Lyon bỏ đỉnh sau
      (`stroke.rs:1702-1713`), thay góc sau bằng đỉnh trước của cạnh kia (`:1900-1911`), bỏ tam giác lõi của nối (`:1957`): góc sau
      của tứ giác mỗi cạnh xoay (180° − φ), khoét một nêm sâu `h(1 − cos(180° − φ))` ở nối. Ca 333, 638 (tolerance 0,05). Công thức
      dự đoán 1,20 px trên ca rút gọn, đo 1,19 px.
    - Phép thử quy trách nhiệm: thêm chữ nhật lý tưởng của hai cạnh kề quanh đúng loại nối của ca thì độ thiếu về mức dung sai cung
      (0,07 / 0,01 / 0,001 px ở τ 0,05 / 0,01 / 0,001); thêm quanh loại kia thì không đổi.
    - Ca nhỏ nhất (3 điểm, w 20 px, Round/Round): (a) `M(20,60) L(60,60) L(60,62)` thiếu 1,125 px (mẫu oracle) / 1,30 (quét dày);
      (b) `M(58,60) L(60,60) L(51,72)` thiếu 1,125 / 1,19.
    - Theo kiểu nối: Bevel thiếu giống Round; Miter (giới hạn lớn) có (a), lớn hơn (tới 6,8 px trong quét tổng hợp), không có (b).
      Phát hiện phụ: Miter ở đúng 180° làm `compute_normal` trả 0, nối co về một điểm, thiếu 9,5–9,9 px với h 10 (oracle bỏ qua mẫu
      quanh góc nên không thấy).
    - Theo tolerance: với đoạn thẳng không đổi; khi cạnh ngắn là dây cung của đường cong thì đổi (638 tăng, 758 mất ở τ 0,001).
    - Chưa kiểm: mọi ca M2 có trùng điều kiện (a) không; phân loại M3 trên cả 183 lưới; chưa vá lyon để xác nhận; chưa có công thức
      đóng cho độ thiếu lớn nhất của (a). Không sửa trong b2 (không bắt buộc).
  - **PA-33** (chạy tay ngoài worktree): bản chép `pm/tmp-path-b2/pa33/tree`, vá một dòng `PathKey::new`: `id: path.id()` →
    `id: cache_address(path) as u64` (diff ở `pm/tmp-path-b2/pa33/pa33.diff`). Lượt `path-b2-pa33-1218` (`REMOTE_EXIT=101`):
    `a_new_path_never_hits_a_dead_paths_entry` **đỏ ở bước 3** (`gpu/path.rs:876`): bounds `[0, 0, 10, 10]` (lưới của P1 đã thả)
    thay vì `[100, 100, 130, 130]`. Bản không vá: xanh.
  - **Thay đổi hành vi.** `Path::fill_mesh`/`stroke_mesh` là `pub(crate)`, chưa lộ ra API công khai: app hiện không gặp trần mới.
    Doc hàm và `docs/RELEASE_NOTES.md` ghi: trần bước 2^18 (trước 2^21), trần cặp 4.096 trên cặp xa (trước 65.536 trên mọi cặp),
    trần công `U_PATH` (cùng `Err(Budget)`), lọc I-P8, `Path::clone` dùng chung dữ liệu (`Arc`), `==` vẫn so nội dung. Không có
    mục `pub` mới, không biến thể `Error` mới.
  - **Gate.** `path-b2-gate3-1218` (`REMOTE_EXIT=0`, cây sạch ở `79bb835`): đủ lệnh gate của brief (fmt, clippy, doc,
    `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture`, boundaries, unittest `tools` 282 test OK, CODEMAP `--check`,
    `check_user_docs`, wasm). 37 nhóm test: 1.478 qua, 0 đỏ, 32 ignored; không có dòng `FAILED`. 31 dòng `panicked` đều là test có
    sẵn chủ ý gây panic (`gpu::targets`, `shadow_ref`, `retained_tests`, `resource::table`), không có ở path. `SKIPPED-CAPABILITY`
    chỉ có các dòng `msaa-scissor-leak` đã biết của llvmpipe và VRAM của adapter phần mềm. Test của issue #157 không đỏ.
    Lượt trước `path-b2-gate2-1218` (`REMOTE_EXIT=101`): `cargo doc` lỗi vì `//!` của `graphics::path` (module công khai) liên kết
    tới `U_PATH`, `MAX_CROSSING_PAIRS` (`pub(crate)`); sửa ở `79bb835` rồi chạy lại cả gate.
  - **Các lượt khác:** `path-b2-g1-1218` (101: 52 qua, 4 đỏ ở `graphics::path`), `path-b2-g2-1218` (101: 116 qua, 2 đỏ; clippy 2
    lỗi), `path-b2-idle2-1218` (0: không còn tiến trình cargo sau khi dừng `path-b2-gate1-1218`). `path-b2-gate1-1218` bị dừng
    ở máy dev khi đang biên dịch (ảnh chụp có một dòng doc làm lệch CODEMAP), không có `REMOTE_EXIT`.
  - **Chưa làm hoặc chưa kiểm ở b2:**
    - Chưa nối `draw.rs`, chưa shader, chưa đăng ký cache path vào sổ cái bộ nhớ (`CacheLink`, `CacheKind`): b3.
    - Bộ đếm `PathCounters` chưa đưa vào `FrameStats`: b3.
    - Snap I-P8 chỉ đảm bảo ở `offset = 0` (xem (a)).
    - A/B 82/82 không chạy (không bắt buộc ở b2).
- 2026-12-18, **b2 fix1: sửa sau review Codex pathb2-r1** ("CẦN SỬA TRƯỚC KHI MERGE", không có chặn: 5 nên sửa, 2 nhỏ). Đọc lại mã
  ở từng vị trí; **cả bảy ý đúng**, không ý nào bị bác. Mọi lệnh cargo chạy trên home1 qua `remote-check.sh`.
  1. **Lưới mới bị từ chối tích luỹ trong khung** (`gpu/path.rs`, `tessellate`): đúng, lưới vẫn `insert(Value::Mesh)` tới `end_frame`.
     Quyết định PM: giữ payload chỉ trong cận `REFUSED_HOLD_BYTES` = 1 MiB (1/8 `PATH_CACHE_BYTES`) mỗi khung, vượt thì thành mục cỡ
     ngay (3.4). Bộ đếm `held` chỉ tăng trong khung, đặt lại ở `begin_frame`. Test `refused_new_meshes_beyond_the_hold_keep_only_their_size`
     (64 đa giác 2.000 cạnh bị từ chối, kiểm byte **trước** `end_frame` ≤ 1 MiB + 64 × `PATH_ENTRY_BYTES`), `a_key_refused_then_admitted_in_the_same_frame_draws`
     (trong cận: dùng lại lưới, không tessellate lại; ngoài cận: tessellate lại từ mục cỡ, hộp bao đúng). Đỏ ở `pathb2-fix1-red1`
     (giữ 2.326.604 B; lưới của q vẫn đầy đủ), xanh ở `pathb2-fix1-g1`.
  2. **`Hidden` giữ vùng cấp phát**: đúng (`HashMap::clear`, bảng hoãn không xoá). Nay thay cả hai bảng bằng bảng mới, bỏ `starved`, `held`.
     **Lịch sử hoãn không giữ qua lần chuyển** (doc của `set_pressure`, 3.4). Test `hidden_returns_table_memory_and_drops_deferral_history`:
     `capacity()` của hai bảng = 0, bảng hoãn rỗng, path bị hoãn 3 khung trước `Hidden` được vẽ ở khung `DEFER_MAX + 1` sau đó (giữ
     lịch sử thì khung 2). Đỏ ở `pathb2-fix1-red1` (capacity 224), xanh ở `pathb2-fix1-g2`.
  3. **Literal `0x00de_ad00_0000_usize`**: đúng. `rustc --target wasm32-unknown-unknown` trên tệp một dòng (`pathb2-fix1-red4`): literal cũ
     lỗi `overflowing_literals` (deny mặc định), literal mới `0xdead_0000_usize` qua. **Không thêm được** `cargo check --tests` cho wasm32
     vào cổng: biên dịch test cho wasm32 đã đỏ trước sửa vì lỗi có sẵn ngoài path (`pathb2-fix1-red2`, `-red4`: lib test 19 lỗi có sẵn,
     14 ở `offscreen.rs` (chưa đọc từng lỗi) và 5 ở `runtime/clipboard.rs` (`std::time::Instant` khác `web_time::Instant`); test tích hợp
     `hardening_repro*` lỗi `Send` của wgpu webgpu), và rustc dừng ở lỗi
     kiểu trước pha lint nên không thấy lỗi literal. home1 không có đích 32 bit native khác (`rustup target list --installed`: wasm32, x86_64).
  4. **`fill_meshes_never_overlap` bỏ qua ca lỗi**: đúng. `FillCase::raster` nay là `Result` kèm lý do; test in mã ca, luật, scale, lỗi và
     đoạn của mọi ca dựng lưới thất bại, khẳng định 0 ca thất bại và đủ 2.000 lưới (không có danh sách ca được bỏ qua). `pathb2-fix1-g3`:
     2.000 lưới, 0 lỗi dựng, 4.837.378 mẫu phủ, 0 chồng. Chỉ siết test, mã không đổi nên không có lượt đỏ.
  5. **Phát biểu "không mẫu nào bị phủ hai lần"**: đúng là rộng hơn phần đã kiểm. `docs/RELEASE_NOTES.md` và doc `Path::fill_mesh` nay giới
     hạn vào bộ 2.000 lưới CPU ở `offset = 0`; ca offset lẻ thành điều bắt buộc của b3 (gạch đầu dòng ngay dưới).
  6. **`offscreen_frames_have_no_frame_budget` yếu**: đúng. Nay 40 đa giác 400 cạnh, tiền đề tổng công > `FRAME_TESSELLATION_UNITS`;
     `Some(FRAME_TESSELLATION_UNITS)` có path hoãn, `None` cho đủ 40 lưới, 0 hoãn, công tiêu = tổng công. Đột biến tay (`begin_frame`
     luôn đặt ngân sách khung, `pathb2-fix1-mut6`, không commit): test đỏ (17 lưới, 23 hoãn).
  7. **Release notes về `Path::clone`**: đúng, `main` đã có `segments: Arc<[Segment]>` với `#[derive(Clone)]`. Câu mới: số nhận dạng nội
     bộ (khoá cache, bản `clone` giữ cùng số) và lối tắt `==` theo số; `clone` dùng chung dữ liệu như trước. Gạch "Thay đổi hành vi"
     của b2 ở trên giữ nguyên như bản ghi lịch sử; câu đúng là câu này.
  - **Gate.** `pathb2-fix1-gate1` (`REMOTE_EXIT=0`, cây ở `b30f3c2` cộng bản ghi này chưa commit, chỉ `changes/WP-PATH.md`): fmt,
    clippy `-D warnings`, doc `-D warnings`, `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture`, unittest `tools`
    (282 OK), boundaries, CODEMAP `--check`, `check_user_docs`, wasm `cargo check`. 37 nhóm test: 1.481 qua, 0 đỏ, 32 ignored; không có
    dòng `FAILED`, không `Traceback`. 31 dòng `panicked` đều là test chủ ý gây panic có sẵn (`shadow_ref` 19, `gpu::targets` 6,
    `resource::table` 3, `offscreen::retained_tests` 3 lần do đột biến/device lost). `SKIPPED-CAPABILITY` chỉ là `msaa-scissor-leak` đã
    biết của llvmpipe và VRAM của adapter phần mềm. Test của issue #157 xanh. `fill overlap`: 2.000 lưới, 0 lỗi dựng, 0 chồng.
  - **Chưa kiểm ở fix1:** biên dịch test cho đích 32 bit (mục 3); ca offset lẻ của I-P8 (b3); cận `REFUSED_HOLD_BYTES` chưa đo trên
    cảnh thật (b3 nối `draw.rs`); đột biến cho mục 4 (chỉ siết điều kiện, không có lượt đỏ).
- 2026-12-18, **b2 fix2: sửa sau review Codex pathb2-r2** ("CẦN SỬA TRƯỚC KHI MERGE", không chặn: 4 nên sửa, 1 nhỏ). Đọc lại mã ở
  từng vị trí; **cả năm ý đúng**, không ý nào bị bác. Mọi lệnh cargo chạy trên home1 qua `remote-check.sh`.
  - **Commit.** Test đỏ riêng: `fca4fe6` (mục 1), `5c4bc96` (mục 3), `507c598` (mục 2). Mã: `5c154ba` (mục 1), `da397e4` (mục 3),
    `93c8a3e` (mục 2), `a52662c` (mục 2, dữ liệu test stress), `6762461` (mục 4, chỉ test), `2a1f90e` (mục 5, tài liệu); commit ghi
    mục này. Mỗi commit đổi mã hay test có CODEMAP sinh lại.
  - **Lượt đỏ** `pathb2-fix2-red1` (`REMOTE_EXIT=101`): 6 test mới đỏ đúng khẳng định: bảng mục giữ dung lượng 1.710 (khung rỗng) và
    1.773 (sau `Low`) cho 0 mục; nét `width = −100` trả `Culled`; cặp xa 0 thay vì 1 (cubic với dây cung), 0 thay vì 2.380 (quạt 40),
    2 thay vì 3 (cạnh chồng khít). **Lượt xanh** `pathb2-fix2-g1` (`REMOTE_EXIT=101`): 126 qua, 1 đỏ
    (`stress_large_legitimate_paths_are_not_rejected`, xem mục 2); `pathb2-fix2-g2` (`REMOTE_EXIT=0`): fmt, clippy `-D warnings`, 127
    test lọc (`gpu::path`, `graphics::path`, `graphics::path_ref`, `gpu::paint`) qua.
  1. **Bảng giữ dung lượng sau khung lớn** (`gpu/path.rs`, `evict_to`, `end_frame`): đúng, `HashMap::remove`/`retain` không trả vùng
     cấp phát, chỉ `Hidden` thay bảng. Quyết định PM: chính sách thu nhỏ có tên (`TABLE_SHRINK_MIN` = 64): cuối `end_frame` và khi
     chuyển sang `Low`, bảng (mục, hoãn) còn < 1/4 dung lượng mà dung lượng > 64 thì `shrink_to_fit`; 3.4 và doc `PATH_CACHE_BYTES`
     ghi trần 8 MiB áp cho byte hạch toán theo mục. Test `tables_shrink_after_a_large_frame` (1.000 mục ghim và 999 bản ghi hoãn rồi
     khung rỗng, trần 0) và `low_pressure_shrinks_the_entry_table` (1.000 mục dưới trần, `Low`): dung lượng ≤ `max(64, 4 × số mục)`.
  2. **Cặp chung đầu mút không vào `far`** (`graphics/path.rs`, `pair_count`): đúng. Kiểm phản ví dụ của Codex bằng tay: cubic
     (0, 0)–(3, 0), điều khiển (1, 1), (2, −1) có `y(t) = 3t(1 − t)(1 − 2t)`, cắt dây cung ở `t = 0,5`, (1,5; 0). Quạt `k` đường cong
     từ một đỉnh có `k + 3·k(k − 1)/2` cặp chồng hộp bao chung đầu mút, trước đây `far` = 0. Cạnh thẳng chồng khít ở hai đường con chung
     đầu mút cũng đã có: được đếm vào `pairs` nhưng không vào `far`. Doc `MAX_CROSSING_PAIRS` gọi trần là "chặn trên số giao điểm" là sai.
     - **Cài đặt, lệch khỏi chữ của quyết định PM (cần PM xem):** quyết định ghi "cặp chung đầu mút có ít nhất một đường cong phải vào
       `far`". Làm đúng chữ thì mọi chỗ nối của hai Bézier liền nhau thành cặp xa: chuỗi 20.000 cung (D-3, test
       `stress_chain_of_adjacent_curves_is_limited_by_work_not_pairs`, số đo b0: 20.001 cặp, tô 5,94 ms) và mọi path trơn trên 4.096
       đường cong bị trần cặp từ chối. Bản cài đặt chỉ miễn **hai đoạn liền nhau của cùng một đường con** (kể cả đoạn cuối với đoạn đầu)
       mà cả hai thẳng, hoặc chỉ chung đúng một đầu mút (`Piece::at_junction`). Mỗi chỗ nối miễn nhiều nhất một cặp, nên số cặp được miễn
       ≤ số đoạn, không tăng theo bình phương. Mọi cặp khác là cặp xa: đường cong với dây cung (đường con hai đoạn, chung cả hai đầu mút),
       quạt, cạnh chồng khít không liền nhau. Hai đoạn thẳng chung đầu mút chỉ chạm nhau vẫn miễn như cũ (`only_touches`). Cặp liền nhau
       vẫn có thể cắt nhau ở lòng: doc nêu rõ trần **không** là cận trên số giao điểm, và công của nhóm này chỉ nằm trong các hạng theo
       đoạn và bước (chưa đo riêng). Nếu PM muốn đúng chữ, đổi `at_junction` thành "cả hai thẳng" và chấp nhận từ chối chuỗi đường cong.
     - Doc `MAX_CROSSING_PAIRS`, `pair_count`, `PairCount::far`, thông báo lỗi ("do not meet at a joint"), §7 (định nghĩa `far`) và
       `docs/RELEASE_NOTES.md` sửa theo. Test: `a_curve_and_its_chord_that_cross_are_a_far_pair` (far 1, trần 0 từ chối),
       `curves_fanning_out_of_one_vertex_are_far_pairs` (quạt 40: 2.380 cặp xa, tô được; quạt 100: 14.950, `Budget` của trần cặp trước
       lyon; debug 0,6–1,0 ms), `lines_sharing_an_endpoint_are_far_only_when_they_overlap` (hai tam giác chung đỉnh: 0; dùng lại đúng một
       cạnh: 3). Test cũ về chuỗi cung, Bézier kề nhau và chữ X (4 cặp xa) không đổi khẳng định.
     - `stress_large_legitimate_paths_are_not_rejected` đỏ ở `pathb2-fix2-g1`: mỗi hình "đường cong rời" là chữ S cắt dây cung của nó
       (đúng mẫu Codex nêu) nên nay là một cặp xa mỗi hình, và các hàng cách 40 với hình cao 40 nên hộp bao chạm nhau: tổng vượt 4.096,
       ca tolerance 0,02 bị trần cặp từ chối trước trần công. Sửa dữ liệu (`a52662c`): hàng cách 45 để hình thật sự rời; khẳng định
       giữ nguyên (tolerance 0,02 vẫn chạm `U_PATH`, 1.000 hình ở 0,5 vẫn tô được).
     - **Đo lại chi phí đếm `A`** (yêu cầu của PM) trong bản chép `pm/tmp-path-b2/fix2-meas/tree` (mã ở `93c8a3e` cộng test đo tạm
       không commit `meas_fix2.rs`), release. Kiểm home1 trước: `pathb2-fix2-idle1` (không có tiến trình cargo/rustc; loadavg 1 phút
       1,96 do các lượt của chính fix2). Lượt đo `pathb2-fix2-meas1` (`REMOTE_EXIT=0`; đầu lượt loadavg 1,80, không cargo/rustc; sau
       biên dịch 4,89 do chính lượt này). 5 vòng, mỗi vòng trung vị của 3–200 lần gọi; ns trên bước ước lượng, **khoảng trung vị 5 vòng
       theo cấu hình [nhỏ nhất..lớn nhất]**: vòng 99.998 đoạn 112,4–113,0 [111,9..134,9]; vòng 10.000: 88,0–88,2 [87,4..93,7]; vòng
       1.000: 59,3–59,6 [58,3..66,5]; Bézier 10.000: 74,0–78,9 [73,7..79,0]; Bézier 1.000: 53,4–58,6 [53,2..60,1]; chuỗi 20.000 cung:
       26,2–52,4 [26,2..57,9]; sao 61: 54,5–55,3 [50,6..58,6]; quạt 40: 58,2–63,1 [58,0..63,3]; quạt 100: 68,0–74,6 [67,5..74,8].
       **Lớn nhất 134,9 < `ACTIVITY_COUNT` = 170**: không vượt, giữ 170. Số đo thấp hơn b2 ≈ 25 % ở vòng 99.998 đoạn (b2: tới 152,7) dù
       mã đếm `A` không đổi; giống chênh lệch giữa các vòng đã ghi ở b2 (chưa rõ lý do).
     - Cùng lượt, số đo phụ: đếm cặp quạt 100 (14.950 cặp xa, 19.900 phép so) 0,109 ms; tô quạt 40 trung vị 2,85 ms [2,84..3,09] trong
       khi mô hình tính 6,59 triệu đơn vị (≈ 6,6 ms, dư ≈ 2,3 lần); quạt 100 bị từ chối sau 0,047 ms (trung vị). Chưa đo thời gian lyon
       tô quạt 100 với quy tắc cũ (trước đây `far` = 0).
  3. **Cull trước khi kiểm kiểu nét** (`gpu/path.rs`, `is_culled`): đúng, `width = −100`, `miter_limit = 4` cho lề −199 và `Culled`.
     Sửa: `is_culled` trả false khi `scale` không hữu hạn dương hay kiểu nét bị `StrokeStyle::new`/`with_miter_limit` từ chối, để path
     tới đường kiểm tra lỗi (`InvalidPath`, vào cache như lỗi tất định). Thêm `scale` âm (cùng loại: hộp bao lật nằm ngoài scissor, trước
     đây cũng `Culled`). Test `invalid_style_or_scale_is_an_error_not_culled` (sửa `width`, `miter_limit` trực tiếp; `scale` −1; kiểu hợp
     lệ ngoài scissor vẫn `Culled`).
  4. **`fill_meshes_never_overlap` không kiểm vùng phủ**: đúng, `covered` chỉ được in. Thêm so vùng phủ với Oracle 2 của 6.4 (`Judge`,
     số vòng quấn trên path làm phẳng ở `τ_o`, độc lập với lyon; ngoài khoảng an toàn: phủ ⇔ oracle nói trong): mọi mẫu của ca 705
     (9.782 mẫu so, 895 trong) và 1767 (25.305, 4.604), 128 mẫu ngẫu nhiên mỗi lưới khác; tổng 288.628 mẫu so, 41.109 trong, 0 lệch.
     Khẳng định không qua rỗng (mỗi ca so đủ > 1.000 mẫu, > 100 trong; tổng > 100.000, > 10.000). Mã đúng nên không có lượt đỏ trên mã
     thật; **đột biến** chạy tay ở bản chép `pm/tmp-path-b2/fix2-mut4/tree` (không commit; đột biến chọn bằng biến môi trường trong
     `drop_folded_triangles`, kèm bản test cũ đổi tên `old_fill_meshes_never_overlap`), lượt `pathb2-fix2-mut4`: không đột biến: cả hai
     test xanh; giữ một tam giác mỗi lưới: test mới **đỏ** (35.911 mẫu lệch), test cũ xanh; bỏ tam giác diện tích lớn nhất mỗi lưới: test
     mới **đỏ** (12.195 mẫu lệch), test cũ xanh. `REMOTE_EXIT` của lượt là 0 vì lệnh cuối là `echo`; mã thật của từng lần chạy in ở
     `MUT_*_EXIT` (0, 101, 101).
  5. **Câu "bộ nhớ trong khung không tăng theo số khoá bị từ chối"** (3.4): đúng là sai. Sửa 3.4 và doc `REFUSED_HOLD_BYTES`: cận 1 MiB
     chỉ chặn payload; mỗi khoá bị từ chối vẫn để lại một mục ≥ 256 B. Doc ở `gpu/path.rs:24` (vị trí Codex nêu) là doc của
     `PATH_ENTRY_BYTES`, không chứa câu đó; câu sai chỉ ở 3.4. Doc `REFUSED_HOLD_BYTES` bỏ thêm câu "đỉnh bộ nhớ trong khung chỉ vượt
     byte cuối khung thêm ≤ 1 MiB cộng `PATH_ENTRY_BYTES` mỗi khoá mới" (chưa chứng minh, thay bằng phát biểu về metadata).
  - **Gate.** `pathb2-fix2-gate1` (`REMOTE_EXIT=0`, cây ở `2a1f90e` cộng bản ghi này chưa commit, chỉ `changes/WP-PATH.md`): fmt,
    clippy `-D warnings`, doc `-D warnings`, `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture`, boundaries
    ("Ranh giới kiến trúc: OK"), unittest `tools` (282 OK), CODEMAP `--check`, `check_user_docs` (OK), wasm `cargo check`. 37 nhóm test:
    1.487 qua, 0 đỏ, 32 ignored; không có dòng `FAILED`, không `Traceback`. 31 dòng `panicked` đều là test chủ ý gây panic có sẵn
    (`shadow_ref` 19, `gpu::targets` 6, `resource::table` 3, `offscreen::retained_tests` 3). Dòng "check_user_docs: 1 vi phạm" giữa
    các dấu chấm của unittest là ca thử của chính công cụ. `SKIPPED-CAPABILITY` chỉ là `msaa-scissor-leak` đã biết của llvmpipe và
    VRAM của adapter phần mềm. Test `gpu::lock` (issue #157) xanh. `fill coverage`: 288.628 mẫu so, 0 lệch.
  - **Chưa kiểm ở fix2:** thời gian lyon của cặp đoạn liền nhau cắt nhau ở lòng (nhóm được miễn khỏi `far`); quạt 100 với quy tắc cũ;
    chính sách thu nhỏ bảng trên cảnh thật (b3); các mục "chưa kiểm" của fix1 vẫn còn.
- 2026-12-18, **b2 fix3: vòng sửa cuối sau review Codex pathb2-r3** ("CẦN SỬA TRƯỚC KHI MERGE", không chặn: 4 nên sửa, 1 nhỏ). Đọc
  lại mã ở từng vị trí; **cả năm ý đúng**, không ý nào bị bác. Mọi lệnh cargo chạy trên home1 qua `remote-check.sh`.
  - **Commit.** Test đỏ riêng: `e0bbacd` (mục 1), `e60ee98` (mục 2), `feb6b0e` (mục 4), `e6dc91e` (mục 5; tách vị từ
    `needs_shrink` giữ công thức cũ), `7451cf7` (mục 3, chỉ test). Mã: `93e0844` (mục 1), `34fef07` (mục 2), `80ede8c` (mục 4),
    `dc5a291` (mục 5); tài liệu 3.3–3.5 và §7: `222f892`; commit ghi mục này. `e0bbacd` chưa sinh lại CODEMAP (sót), các commit sau
    có.
  - **Lượt đỏ** `pathb2-fix3-red1` (`REMOTE_EXIT=101`): đúng 4 test mới đỏ ở đúng khẳng định: mục cỡ không chỗ sau path đã tiêu
    ngân sách ra `Deferred` (mong `Refused`); nét `width = scale = 1e-30` ra `Culled`; `needs_shrink(427, 1_710)` sai; phạm vi quét
    lyon dừng ở dòng 1.310. Ca mục 3 xanh. **Lượt xanh** `pathb2-fix3-g1` (`REMOTE_EXIT=0`): fmt, clippy `-D warnings`, 132 test lọc
    (`gpu::path`, `graphics::path`, `graphics::path_ref`, `gpu::paint`) qua.
  1. **Mục cỡ: kiểm công trước chỗ** (`gpu/path.rs`, `PathCache::draw`, nhánh `Lookup::Size`): đúng. A trượt trước tiêu hết ngân
     sách, B (mục cỡ) không có chỗ vẫn nhận `Deferred` và vào lịch sử hoãn. Sửa: `draw` nhận chỗ qua trait `FrameRoom` (`pub(crate)`):
     `admit` xin và ghi nhận, `fits` chỉ kiểm. Nhánh mục cỡ: công vừa thì `admit` rồi tessellate lại; công không vừa thì `fits`:
     không chỗ ⇒ `Refused` (không vào lịch sử hoãn), có chỗ ⇒ `Deferred` mà không giữ chỗ. Mỗi lần vẽ gọi đúng một trong hai. Test
     `a_size_entry_without_room_is_refused_before_the_work_check` (A đứng trước B: `Refused`, bộ đếm hoãn 0, bảng hoãn rỗng; khung
     sau B có chỗ mà thiếu công: `Deferred`, một lần kiểm, không lần xin nào; khung không ngân sách: xin đúng một lần bằng cỡ đã kiểm).
     Test cũ dùng `Policy(closure)` (kiểm và xin cùng trả lời). b3 cài `FrameRoom` trên phép nhận chỗ của lớp.
  2. **Cull và tessellation kiểm độ rộng khác nhau** (`gpu/path.rs`, `is_culled`; `graphics/path.rs`, `Path::plan`): đúng, `width =
     scale = 1e-30` qua cull (kiểm riêng từng thừa số, lề tính `f64`) mà tích `f32` bằng 0, nên `Culled` thay vì `InvalidPath`. Sửa: hàm
     chung `stroke_pixel_width` (kiểm như `StrokeStyle::new`/`with_miter_limit`, rồi tích `f32` trong `(0, MAX_PIXEL_COORD]`), `plan`
     và `is_culled` cùng gọi; lỗi ⇒ không cull. Test `stroke_width_in_pixels_is_checked_like_tessellation_before_culling` (path ngoài
     scissor; miter 0,5 và NaN với width hợp lệ; tích hụt về 0; tích vô cực; tích 1,2e7: đều `InvalidPath`, `culled` = 0; đối chứng
     kiểu hợp lệ bị cull). Ca miter trong `invalid_style_or_scale_is_an_error_not_culled` bỏ `width = −100` (thử riêng từng điều kiện).
     Hai ca tích vượt giới hạn xanh cả trước khi sửa (lề lớn đã chặn cull); giữ làm chốt chặn.
  3. **Ngoại lệ `at_junction`: PM đã duyệt ngoại lệ at_junction (2026-12-18).** Hai đoạn liền nhau chung đúng một chỗ nối được miễn
     `far`; làm đúng chữ cũ sẽ từ chối chuỗi cung dài (D-3); số cặp miễn ≤ số đoạn. Bổ sung theo Codex:
     - Test `adjacent_curves_crossing_inside_are_exempt_and_filled_right` (`path_ref.rs`): hai cung lò xo cắt nhau ngay trên chỗ nối,
       thành vòng có số vòng quấn −2 (NonZero tô, EvenOdd thủng), ba cạnh thẳng khép ở xa, scale 4. `PairCount { pairs: 3, far: 0 }`;
       so mọi mẫu với Oracle 2 (số vòng quấn, độc lập lyon) ở cả hai luật: 90.884 mẫu so, 597 mẫu trong vòng (NonZero trong, EvenOdd
       ngoài), 0 lệch. Khẳng định không qua rỗng: > 100 mẫu trong vòng, > 10.000 mẫu so.
     - **Đo chi phí** trong bản chép `pm/tmp-path-b2/fix3/tree` (`git archive` ở `222f892` cộng test đo tạm không commit
       `meas_fix3.rs`), release. Kiểm home1 trước: `pathb2-fix3-idle1` có cargo của người khác (build `macon-ui`, loadavg 6,0) nên
       chưa đo; `pathb2-fix3-idle2`: loadavg 0,08, không cargo. Kit chờ loadavg < 1,0, quá 20 phút thì bỏ không đo. Lượt
       `pathb2-fix3-meas4` (`REMOTE_EXIT=0`; đầu lượt loadavg 0,96, không cargo khác; tải ngoài 0,08 lõi; `taskset` 4 lõi). Ba lượt
       trước hỏng vì lỗi của kit, không có số (`meas1`, `meas2`: `expect` gặp trần 100.000 đoạn và trần bước; `meas3`: tìm nhị phân
       bắt đầu ở 500, đã trên trần, nên chỉ đo thời gian từ chối). Hai hình, mỗi chỗ nối là một cặp liền nhau cắt nhau ở lòng:
       *lò xo* (hàng 200 cung, mỗi cặp liền nhau cắt nhau 1 lần ngay trên chỗ nối) và *bện* (đường con hai cung chữ S chạy ngược nhau, cắt
       nhau 2 lần ngoài chỗ nối). Tolerance hiệu lực 0,05; mọi hình `far` = 0. Tô đầy đủ bằng đồng hồ không trần (đo cả path mà
       `U_PATH` từ chối); 5 vòng × 5 lần; **trung vị các trung vị [khoảng trung vị 5 vòng]**, công mô hình (triệu đơn vị):

       | Hình | Đoạn | Công | Trong `U_PATH` | Thời gian (ms) | ms / triệu đơn vị |
       |---|---|---|---|---|---|
       | lò xo 100 | 104 | 2,79 | có | 2,04 [2,04..2,04] | 0,73 |
       | lò xo 200 | 204 | 8,37 | có | 6,44 [6,42..6,51] | 0,77 |
       | **lò xo 453** (lớn nhất trong trần) | 465 | 15,99 | có | **13,83 [13,70..13,85]** | 0,86 |
       | lò xo 454 | 466 | 16,01 | không | 13,86 [13,74..13,90] | 0,87 |
       | lò xo 1.000 | 1.020 | 32,33 | không | 32,29 [32,22..32,37] | 1,00 |
       | lò xo 2.000 | 2.040 | 60,25 | không | 64,96 [64,88..70,93] | 1,08 |
       | bện 50 | 200 | 4,41 | có | 2,48 [2,48..2,60] | 0,56 |
       | bện 100 | 400 | 9,04 | có | 5,10 [5,06..5,19] | 0,56 |
       | **bện 171** (lớn nhất trong trần) | 684 | 15,93 | có | **9,01 [8,93..9,27]** | 0,57 |
       | bện 172 | 688 | 16,01 | không | 9,05 [8,96..9,06] | 0,57 |
       | bện 500 | 2.000 | 47,40 | không | 27,09 [27,01..27,67] | 0,57 |

       **Kết luận:** path lớn nhất mà trần nhận tô trong 13,83 ms (lần chậm nhất 14,04 ms) < 16 ms; không vượt, không cần PM xem lại.
       Thời gian tăng tuyến tính theo số cặp (lò xo ≈ 32 µs mỗi cung từ 200 cung), không thấy bùng nổ do giao điểm. Mô hình công
       không tính giao điểm của cặp được miễn nhưng vẫn đủ trên các ca trong trần (0,56–0,86 ms mỗi triệu đơn vị). Lưu ý: với lò xo
       tỉ lệ tăng theo kích thước (1,00 ở 1.000 cung, 1,08 ở 2.000, hai ca này bị trần từ chối) vì công mô hình mỗi cung giảm còn thời
       gian mỗi cung không đổi; một bố cục khác ngay dưới trần có tỉ lệ ≈ 1,08 sẽ tốn ≈ 17 ms. **Chưa đo** bố cục như vậy.
  4. **Phạm vi quét `public_api_does_not_mention_lyon`** (`graphics/path.rs`): đúng, `split("#[cfg(test)]").next()` dừng ở
     `#[cfg(test)]` của `WorkMeter::uncapped` (dòng 1.310 trên 1.521 dòng mã sản phẩm). Sửa: dừng ở `#[cfg(test)]` ngay trước
     `\nmod tests {` cuối tệp (kiểm phần giữa chỉ là thuộc tính đó), khẳng định phạm vi chứa `Collector::finish` (mục cuối), và quét
     thêm dòng `///`, `#[` ngay trên mỗi mục `pub` (doc công khai). **Đột biến** chạy tay trong cùng bản chép (`pathb2-fix3-meas3`):
     thêm sau `WorkMeter::uncapped` một `pub const` có doc nhắc lyon, hay một `pub fn mutant_lyon`: test đỏ cả hai
     (`MUT4_doc_EXIT=101`, `MUT4_sig_EXIT=101`, thông báo chỉ đúng dòng đột biến).
  5. **Thu nhỏ bảng chia nguyên** (`gpu/path.rs`, `shrink_tables`): đúng, `len < capacity / 4` bỏ sót `len = ⌊capacity / 4⌋` khi dung
     lượng không chia hết cho 4; dung lượng sau `remove`/`retain` là `len + growth_left` của hashbrown, nên ra số như 1.710 (đã thấy ở
     lượt đỏ của fix2). Sửa: `needs_shrink` so `len.saturating_mul(4) < capacity`, giữ `TABLE_SHRINK_MIN`. Test
     `the_shrink_rule_keeps_capacity_within_four_times_the_entries` (427/1.710 phải thu nhỏ; vét mọi dung lượng < 2.000 và mọi số mục:
     không thu nhỏ ⇒ hậu điều kiện đã đúng) và `tables_with_entries_left_shrink_near_the_threshold` (bảng còn 447 mục sau khung 1.000
     mục, dung lượng quanh ngưỡng 1.788). Ca bảng thật không tất định ở đúng ngưỡng (vị trí ô xoá theo băm ngẫu nhiên), nên lượt đỏ dựa
     vào vị từ.
  - **Gate.** `pathb2-fix3-gate1` (`REMOTE_EXIT=0`, in `GATE_ALL_OK`; cây ở `222f892` cộng bản ghi này chưa commit, chỉ
    `changes/WP-PATH.md`): fmt, clippy `-D warnings`, doc `-D warnings`, `MACON_REQUIRE_GPU=1 cargo test --workspace --locked --
    --nocapture`, boundaries ("Ranh giới kiến trúc: OK"), unittest `tools` (282 OK), CODEMAP `--check` (khớp), `check_user_docs` (OK),
    wasm `cargo check` với `-D warnings`, nối bằng `&&`, không lọc qua grep. 37 nhóm test: 1.492 qua (fix2: 1.487, cộng 5 test mới),
    0 đỏ, 32 ignored; không dòng `FAILED`, không `Traceback`. 31 dòng `panicked` đều là test chủ ý gây panic có sẵn (`shadow_ref` 19,
    `gpu::targets` 6, `resource::table` 3, `offscreen::retained_tests` 3). Dòng "check_user_docs: 1 vi phạm" là ca thử của chính công
    cụ. `SKIPPED-CAPABILITY` chỉ là `msaa-scissor-leak` đã biết của llvmpipe và VRAM của adapter phần mềm. Test `gpu::lock` (issue
    #157) xanh ngay lượt đầu. `fill coverage`: 288.628 mẫu so, 0 lệch; ca mục 3: 90.884 mẫu so, 0 lệch.
  - **Chưa kiểm ở fix3:** bố cục cặp liền nhau cắt nhau mà sát trần có tỉ lệ ms/đơn vị > 1 (mục 3); `FrameRoom` trên phép nhận chỗ thật
    (b3); path có toạ độ vượt `MAX_PIXEL_COORD` sau scale mà nằm ngoài scissor vẫn `Culled` thay vì `InvalidPath` (cull chỉ kiểm độ
    rộng nét, Codex không nêu, chưa sửa); các mục "chưa kiểm" của fix1, fix2 vẫn còn (trừ thời gian của cặp liền nhau cắt nhau, nay đã
    đo).
- **Bắt buộc của b3 (từ b2 fix1, review Codex pathb2-r1, mục 5).** Kiểm I-P8 (không mẫu nào bị phủ hai lần) khi `offset` **không
  chia hết cho 1/256 px**: các ca tô của `fill_cases` (2.000 lưới) và hai ca 705, 1767, vẽ qua đường ghi lưới thật với vài offset lẻ
  (vd. 1/512 px, 1/3 px, 0,1 px, cả âm), đếm bội mẫu như `fill_meshes_never_overlap`. Tới khi ca này xanh, phát biểu I-P8 ở
  `docs/RELEASE_NOTES.md` và doc của `Path::fill_mesh` chỉ áp cho `offset = 0`. Đỏ thì snap phải tính sau khi cộng offset (lọc lúc
  ghi lưới) hoặc offset phải được làm tròn về lưới 1/256 px trước khi ghi.
- 2026-12-18, **b3: API công khai, vẽ path màu đặc ở 1 mẫu, nối bộ vẽ path vào renderer.** Nhánh `feat/wp-path-b3` (từ
  `78b0fb4`), chưa push.
  - **Commit.**
    - `7ce55d1` test đỏ trước, cùng API công khai và phần CPU mà test cần biên dịch (`PathStyle`, `PathPrimitive`,
      `Primitive::Path`, `push_path`, `paths_dropped`/`paths_deferred`, `#[non_exhaustive]` cho `FillRule`/`LineJoin`/`LineCap`;
      nhánh `draw.rs` còn là `record_leaf(build, || None)`);
    - `1d1092f` CPU: `offset_pixels` làm tròn dịch về lưới 1/256 px; `Path::check_pixel_range` là phép kiểm duy nhất cho
      tessellation và cull (nợ 1 của b2); `PathCache::screen`; test I-P8 dịch lẻ thành tập ca đã biết (dưới đây); CODEMAP;
    - `8d2613a` GPU: `BatchKind::Path`, `create_path_pipeline` + `gpu/path.wgsl` (layout buffer paint dùng chung với gradient,
      `PaintState` tạo lười), nhánh path của `add_list` (`add_path`/`place_path`, `LayerRoom` cài `FrameRoom` trên
      `instance_fits`), `encode_pass` vẽ bằng `draw_indexed`, byte path trong `used()`, đếm 3.15 (`path_not_drawn`, `room_drops`
      góp `drop_mark`), `record_leaf` với hộp bao lưới đã dịch, van redraw (`RedrawValve`, cập nhật ở `submit_frame`) và kênh xin
      khung ở headless (`use_window_path_budget`, `needs_redraw`) và cửa sổ (`SurfaceRenderer::wants_path_frame`), cache đăng ký
      lười `macon.path_mesh` (`CacheKind::Other`, Q-P9) và nhận mức áp lực (`Gpu::fit_path_memory`, cả ở `OffscreenRenderer::fit_memory`
      không cần khoá GPU); bỏ hết `allow(dead_code)` của path (C-P13): mục chỉ test dùng (`fill_mesh`, `stroke_mesh`,
      `Stop::into_error`, `PathRequest::new`, `encode_translated` chờ b4) thành `#[cfg(test)]`; doc `instance_bytes`,
      `bytes_uploaded`, `buffers_created`; câu C-P14 ở `display_list.rs`, `lib.rs`; CODEMAP;
    - `554193c` `docs/SDK.md` (mục 4 "Path", `Primitive` sáu biến thể, `Diagnostics`, mục 9) và `docs/RELEASE_NOTES.md`
      ("Chưa phát hành": phá vỡ, hành vi, thêm mới);
    - commit ghi mục này.
  - **Đỏ trước, xanh sau.** `path-b3-red1-1218`, `-red2-`, `-red3-1218` (`REMOTE_EXIT=101`): 22 test đỏ đúng lý do (path không
    vẽ, bộ đếm 0, `Culled` thay `InvalidPath`, I-P8 dịch lẻ 6 lần chồng). Xanh: `path-b3-green5-1218` (`REMOTE_EXIT=0`): clippy
    `-D warnings` rồi `offscreen::path_tests`, `gpu::path`, `graphics::path`, `gpu::pipeline_tests`: 139 qua. Các lượt giữa:
    `green1` (lỗi biên dịch `paint.pipeline`), `green2` (6 lỗi `dead_code` sau khi bỏ `allow`), `green3` (clippy sạch), `green4`
    (136 qua, 3 đỏ: ba điều dưới đây), cả bốn `REMOTE_EXIT` đúng như kết quả. `path-b3-diag1-1218`, `path-b3-diag2-1218`
    (`REMOTE_EXIT=101`: test chẩn đoán tạm chủ ý `panic!` sau khi in). `path-b3-full1-1218` (`REMOTE_EXIT=0`, cây cuối trước khi
    tách commit): `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --test-threads=1`, 37 nhóm, 1.515 qua, 0 đỏ, 32 ignored.
    `path-b3-c1-1218` (`REMOTE_EXIT=0`, cây của `1d1092f` đúng từng tệp): fmt `--check`, clippy `-D warnings`, 116 test `gpu::path`
    và `graphics::path` qua (test GPU của renderer vẫn đỏ ở commit này, như mong đợi).
  - **Ba test đỏ ở `green4`, kiểm bằng mã thật:**
    1. `huge_coordinates_are_counted_not_panicking`: `(3, 0)` thay `(2, 0)`. Lượt chẩn đoán `path-b3-diag1-1218` (test tạm, không
       commit): tam giác "khổng lồ trong miền" ±4e5 dp × 20 có bề ngang 1,6e7 px, cần tolerance ≥ 15,26 px > `MAX_TOLERANCE` 10, nên
       `InvalidPath` là đúng. Lỗi ở dữ liệu test, không ở bộ vẽ: đổi thành ±2e5 dp (bề ngang 8e6 px, cần 7,6 px).
    2. `changed_loose_path_damages_its_mesh_bounds`: test đòi hộp lưới cũ, mới là đúng một hình damage; mô hình damage gộp mọi lá rời
       của một mức (`open.loose`), nên hình là hộp gộp với hình chữ nhật không đổi (`{9,9,107,62}` = lưới cũ ∪ hình chữ nhật). Hành
       vi có sẵn, chung với hình chữ nhật; test đã nói quá: nay đòi mỗi hộp lưới nằm trong một hình damage và mọi hình nằm trong hộp
       bao của hai hộp lưới và hộp hình chữ nhật (nới 3 px), giữ khẳng định mọi pixel đổi nằm trong damage.
    3. I-P8 dịch lẻ: còn 3 lần chồng sau khi làm tròn về 1/256 px (6 khi chưa làm tròn). Giả thuyết "hoà làm tròn chẵn đổi chiều
       khi dịch lẻ số nút" bị bác: làm tròn về 1/128 px vẫn 3 lần (ca khác) ở `diag1`. `path-b3-diag2-1218` (test tạm): cả 5 lần chồng
       đã thấy là hai tam giác mảnh **cùng hướng** với lọc, không đỉnh nào gần điểm giữa hai nút; chúng chồng nhau thật sau snap,
       ở `offset = 0` không mẫu nào rơi vào phần chồng. Lọc I-P8 (chỉ bỏ tam giác lật) và cả hai cách sửa của mục "Bắt buộc của b3"
       đều không bỏ được loại này. Làm theo phương án lùi đã ghi: giữ làm tròn 1/256 px (bỏ được 3 ca do snap), test thành
       `fill_overlaps_at_odd_offsets_are_the_recorded_ones` (tập đúng `(272, 0,1 px, [1, 0])`, `(614, (−2,6; 0,7), [1, 0])`,
       `(1623, 1/3 px, [0, 1])` theo `[X4, Off]`), phát biểu I-P8 ở `RELEASE_NOTES.md`, `SDK.md` và doc `Path::fill_mesh`,
       `offset_pixels` chỉ cho `offset = 0` kèm số đo dịch lẻ (3 trên 8.000 lần dịch). **PM đã quyết 2026-12-18: chấp nhận, theo
       dõi bằng issue** (giữ vậy; không làm tròn dịch về pixel nguyên, không lọc thêm phần chồng cùng hướng; phạm vi bảo đảm ghi ở
       `SDK.md`, `RELEASE_NOTES.md`, b3 fix1).
  - **A/B `rt1_ab` (I-P1).** Hai cây `git archive` (`origin/main` `78b0fb4` và HEAD `554193c`), cùng một `rt1_ab.rs` tạm in
    `last_frame_stats()` và `resource_stats()` sau mỗi ca (API công khai, mức `Counters`; không commit); lệnh
    `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen rt1_ab -- --ignored --nocapture --test-threads=1 &&
    sha256sum target/tmp/rt1-ab/*`; `path-b3-ab-main-1218`, `path-b3-ab-head-1218`, cả hai `2 passed`, `REMOTE_EXIT=0`.
    **82/82 tệp giống từng SHA-256** (81 ảnh và `flood_first.err`). Dòng số chọn lọc của 58 ca (`passes`, `batches`,
    `instance_bytes`, `bytes_uploaded`, `buffers_created`, `targets_created`, `gpu_bytes_held`): 58/58 giống. Dòng `Debug` đủ hai
    struct: 58/58 giống sau khi bỏ hai trường mới của `Diagnostics` (`paths_dropped: 0, paths_deferred: 0` ở cả 58 ca). Số submit
    và mô tả pipeline không có ở API công khai: `path_free_lists_create_no_path_pipeline` kiểm không có pipeline path, số buffer
    và số lượt.
  - **Các cổng riêng của b3.** F == D từng byte với path ở `Off`: `retained_equals_direct_with_paths_off` (F đi đường không
    `Direct` ít nhất một lần, tâm ngôi sao có mực). Byte khung đúng `12V + 4I + 32`: `short_budget_drops_a_path_and_errs` (ngân
    sách đúng bằng ⇒ `Ok`, `instance_bytes` bằng; thiếu 1 byte ⇒ `Err(Budget)`, `(paths_dropped, over_budget) = (1, 1)`). Golden 17
    GPU và 8 CPU: test có sẵn xanh trong lượt đầy đủ, không ghi golden mới, không chạy `MACON_UPDATE_GOLDEN`. Doctest
    `display_list::PathPrimitive` qua. Diff sản phẩm so `main` (trừ test, tham chiếu CPU): +941 −145 dòng, dưới 1.500.
  - **Nợ 2 của b2: thời gian bản release sát `U_PATH`.** Cây `git archive` HEAD + test đo tạm `meas_b3.rs` (không commit) và kit
    chờ máy rảnh của b2 fix3; `path-b3-meas1-1218` (`REMOTE_EXIT=0`): đầu lượt có `cargo test` của `macon-ui` (loadavg 5,5), kit chờ
    673 s tới loadavg 0,99, không cargo khác, tải ngoài 0,007 lõi, `taskset` 4 lõi. Tolerance như cache (0,05). 5 vòng × 5 lần;
    trung vị các trung vị [khoảng 5 vòng], lần chậm nhất:

    | Hình | Đoạn | Công (triệu) | Trong trần | Thời gian (ms) | Chậm nhất (ms) |
    |---|---|---|---|---|---|
    | lò xo 453 (lớn nhất trong trần) | 465 | 15,99 | có | **13,80 [13,70..13,87]** | 14,88 |
    | lò xo 454 | 466 | 16,01 | không | 13,83 [13,75..13,96] | 14,26 |
    | quạt 26 | 78 | 3,87 | có | 2,00 [2,00..2,01] | 2,21 |
    | quạt 52 (lớn nhất: trần cặp 4.096, không phải `U_PATH`) | 156 | 12,64 | có | 5,70 [5,66..5,78] | 6,02 |
    | quạt 53 | 159 | — | không (`Budget`, trần cặp) | 0,05 | 0,08 |
    | chữ S dày 818 | 832 | 8,00 | có | 3,96 [3,92..4,04] | 4,34 |
    | chữ S dày 1.637 (lớn nhất trong trần) | 1.665 | 15,99 | có | **7,91 [7,80..8,02]** | 8,92 |
    | chữ S dày 1.638 | 1.666 | 16,00 | không | 7,91 [7,82..8,15] | 8,49 |

    "Chữ S dày" là cách hiểu của b3 (giao việc không định nghĩa): đường mở gồm `n` cung S Bézier bậc 3 (bước 30 px, hàng 60 cung),
    nét 48 px nối và đầu `Round`. **Không bố cục nào trong trần vượt 16 ms** (lớn nhất 13,80 ms, lần chậm nhất 14,88 ms): không dừng.
  - **API công khai so `origin/main`** (`git diff` dòng `pub` không giới hạn, và tập mục `pub` của `CODEMAP.json`; công cụ
    `tools/api_surface.py` không có ở repo engine, bản của `macon-ui` cần khoá `crate_api` mà CODEMAP engine không có): thêm
    `display_list::PathPrimitive` (`#[non_exhaustive]`; trường `path`, `style`, `color`, `paint`, `offset`; `fill`, `stroke`,
    `with_paint`, `with_offset`), `Primitive::Path(PathPrimitive)`, `DisplayList::push_path`, `graphics::path::PathStyle`
    (`#[non_exhaustive]`, `Fill(FillRule)`, `Stroke(StrokeStyle)`), `Diagnostics::paths_dropped`, `Diagnostics::paths_deferred`;
    `#[non_exhaustive]` cho `FillRule`, `LineJoin`, `LineCap`. Không mục công khai nào khác, không bỏ dòng `pub` nào.
  - **Khác giao việc, bác bỏ hay tự quyết:**
    - `docs/RELEASE_NOTES.md:112` (C-P14, nay dòng 117) nằm trong "Giới hạn đã biết", phần mô tả alpha.1 tại tag; đầu tệp ghi
      KHÔNG sửa nội dung của alpha.1, nên không sửa dòng đó; thay bằng mục "Chưa phát hành".
    - Test GPU của b3 ở `src/offscreen/path_tests.rs` (cần móc nội bộ: bộ đếm cache, `last_damage`, ngân sách công), không ở
      `tests/offscreen/path.rs` như bảng bước; không thêm test tích hợp nên không đổi `GPU_TESTS` (cũng không được đổi `.github`).
    - Đăng ký cache vào sổ và nhận mức áp lực không có tên trong dòng b3 của bảng bước nhưng là 3.4 (Q-P9 đã duyệt), và cần để bỏ
      `allow(dead_code)` của `set_pressure`; đăng ký lười để list không path không đổi sổ (A/B trên).
  - **Gate.** `path-b3-gate1-1218` (`REMOTE_EXIT=0`, in `GATE_ALL_OK`; cây ở `554193c` cộng mục này chưa commit, chỉ
    `changes/WP-PATH.md`): fmt `--check`, clippy `-D warnings`, doc `-D warnings`, `MACON_REQUIRE_GPU=1 cargo test --workspace
    --locked -- --nocapture`, boundaries ("Ranh giới kiến trúc: OK"), unittest `tools` (282 OK), CODEMAP `--check` (khớp),
    `check_user_docs` (OK), wasm `cargo check` với `-D warnings`, nối bằng `&&`, không lọc qua grep. 37 nhóm test: 1.515 qua (b2 fix3:
    1.492), 0 đỏ, 32 ignored; không dòng `FAILED`, không `Traceback`. 31 dòng `panicked` đều là test chủ ý gây panic có sẵn
    (`shadow_ref` 19, `gpu::targets` 6, `resource::table` 3, `offscreen::retained_tests` 3). Dòng "check_user_docs: 1 vi phạm" là ca
    thử của chính công cụ; `E0599` là doctest `compile_fail` có sẵn (`CacheHandle` không `Clone`). `SKIPPED-CAPABILITY` chỉ là
    `msaa-scissor-leak` đã biết của llvmpipe và VRAM của adapter phần mềm. Test `gpu::lock` (issue #157) xanh ngay lượt đầu.
  - **Chưa kiểm ở b3:** path ở `Msaa::X4` (b5; doc ghi chưa kiểm); cửa sổ thật (đường `wants_path_frame` của cửa sổ chỉ biên dịch,
    headless có test `deferred_paths_appear_within_the_bound`, `self_requested_redraws_stop_within_the_bound`); trình duyệt;
    WARP, GPU thật; gradient trên path (b4); áp lực bộ nhớ trên cache path qua đường cửa sổ và headless (test b2 kiểm `set_pressure`
    trực tiếp, chưa có test qua `fit_memory`); số submit của I-P1 (không có ở API công khai).
- 2026-12-18, **b3 fix1: vòng sửa sau review Codex pathb3-r1** ("CẦN SỬA TRƯỚC KHI MERGE", không chặn: 5 "nên sửa" + 1 nhỏ).
  Nhánh `feat/wp-path-b3` từ `6ff821b`, chưa push. Mỗi mục kiểm trên mã thật trước khi sửa: **cả sáu đúng**.
  - **Commit.** Đỏ: `0439dde` (mục 1), `25f2f16` (mục 2), `13ca32a` (mục 3), `829cf2e` (mục 6), `d7e6874` (sửa dữ liệu test mục
    2, xem dưới). Xanh: `ae97465` (mục 2), `860d923` (mục 1), `a7267b4` (mục 3), `49d6834` (mục 6). Tài liệu: `a285ac2` (mục 5;
    câu phạm vi I-P8 của `SDK.md` cũng nằm ở commit này vì cùng hunk với dòng trần cache), `4ab1fd0` (mục 4), `f2bcc13` CODEMAP;
    commit ghi mục này.
  - **Mục 1 (`LayerRoom::fits` thả tài nguyên): đúng.** `fits` và `admit` cùng gọi `Gpu::instance_fits`, phép này thả ô rảnh của
    pool rồi `R` trước khi trả lời. Sửa: `fits` gọi `Gpu::instance_room`, phép chỉ đọc cho cùng đáp án (phép nhận chỗ đơn điệu
    theo phần giữ và chỉ thả khi thiếu GPU, nên đáp án = phép so với phần giữ trừ `TargetPool::idle_reclaimable`, tổng byte
    mà thang `release_next_idle` sẽ thả; "chỉ vừa khi thả `R`" là vừa, như `admit`); thu hồi giữ ở `admit`. Test:
    `checking_room_for_a_deferred_path_releases_nothing` (GPU, `R` đang giữ, trần GPU chỉ vừa khi thả `R` và thiếu 1 byte: `fits`
    không đổi `(byte R, byte GPU giữ)`; `admit` vẫn thả `R`), `idle_reclaimable_matches_the_release_ladder` (CPU, `Off` và 4
    mẫu: phép đọc bằng đúng tổng thang thả, không thả gì). Lượt đỏ: `(6144, 4200448)` thành `(0, 4194304)` sau `fits`.
  - **Mục 2 (cull trước kiểm miền tolerance): đúng.** `is_culled` chỉ kiểm toạ độ ±1e7 px; path ±8e6 px rộng 1,6e7 px cần
    tolerance 15,3 px > 10 px. Sửa: `graphics::path::check_resolution` là phép kiểm duy nhất (tessellation qua `check_work`,
    cull qua `PathRequest::tolerance`, cùng `effective_tolerance`), kiểm trước khi cull. Test
    `a_path_too_wide_for_any_tolerance_is_an_error_wherever_the_clip_is` (CPU, tô và nét; scissor cắt qua và scissor ngoài
    theo y ⇒ cùng `InvalidPath`, `culled = 0`; path rộng 8e6 px vẫn cull). Bản đỏ đầu đặt ±8e6 dp ở scale 1, vượt
    `MAX_PATH_COORD` (1e6 dp) lúc dựng, đỏ **sai lý do** (`pathb3-fix1-red1`); `d7e6874` đổi thành ±8e5 dp ở scale 10 (vẫn ±8e6
    px), lượt `pathb3-fix1-red2` đỏ đúng lý do (`Fill(NonZero) ngoài theo y: Culled`).
  - **Mục 3 (cổng loại G-2 đo trên toàn ảnh): đúng.** Sửa: `Comparison::near` đếm pixel có mẫu cách cạnh biên ≤ 1 px (mặt nạ
    `near` có sẵn; mẫu không chắc là tập con), cổng `Comparison::exclusion_within_gate` là `excluded × 100 ≤ near`, theo từng
    ảnh golden `path_aliased_*`; tỉ lệ toàn ảnh chỉ in. Số đo (`pathb3-fix1-green1`): loại 0/1.447, 0/1.812, 0/2.201, 0/2.963
    tâm gần cạnh ở 1x, 1,25x, 1,5x, 2x. Test CPU `g2_exclusion_gate_counts_near_edge_centres` (50/100 tâm gần cạnh trên ảnh
    10.000 pixel ⇒ trượt; cổng cũ cho qua, lượt đỏ). Đột biến cục bộ (bản `git archive` ngoài worktree, `Frame::compare` loại
    thêm 50 trong 100 tâm gần cạnh đầu tiên), `pathb3-fix1-mut1` (`REMOTE_EXIT=101`): 1x loại 50/1.447 = 3,455 % tâm gần cạnh,
    toàn ảnh 50/9.600 = 0,521 %; cổng cũ `true`, cổng G-2 `false`, `path_cells_match_the_aliased_reference` đỏ.
  - **Mục 4 (I-P8 dịch lẻ): đúng (cần quyết định).** PM đã quyết 2026-12-18: chấp nhận, theo dõi bằng issue. Không sửa
    renderer; `fill_overlaps_at_odd_offsets_are_the_recorded_ones` giữ ba ca tái hiện và khẳng định đúng tập đó. Phạm vi bảo đảm
    ghi ở `SDK.md` và `RELEASE_NOTES.md`: I-P8 chỉ bảo đảm ở độ dịch 0. **Khác câu giao việc:** giao việc nêu "và mọi bội 1/256
    px ở nơi snap bảo đảm"; tài liệu **không** hứa I-P8 ở mọi bội 1/256 px vì `offset_pixels` luôn làm tròn dịch về bội 1/256 px
    và ba ca chồng đã biết xảy ra chính ở các bội đó. Điều mã bảo đảm ở các bội đó chỉ là snap giữ hướng tam giác (lọc tam giác
    lật vẫn đúng, trừ đỉnh đúng điểm giữa hai nút), và tài liệu ghi đúng như vậy.
  - **Mục 5 (tài liệu hứa hơn mã): đúng.** `SDK.md`, `RELEASE_NOTES.md`, rustdoc `PathPrimitive`: trần 8 MiB áp cho byte
    hạch toán của phần không ghim, tập của chính khung đang vẽ được vượt (`max(8 MiB, B_dùng)`, I-P6/Q-P19); path hoãn: hai bảo
    đảm của I-P11 (hội tụ có điều kiện trong `N` khung; số khung tự xin bị chặn không điều kiện) và giới hạn của van (hết lượt
    thì thôi tự xin dù còn path hoãn; path đó chờ khung do ứng dụng hay sự kiện xin).
  - **Mục 6 (sàng lọc hai lần): đúng.** `PathCache::draw` tách thành `screen` + `draw_screened`; `place_path` gọi `screen`
    một lần, rồi kiểm storage buffer và chỗ bản ghi của lớp, rồi `draw_screened` (thứ tự kiểm trước tessellation không đổi);
    `draw` còn lại chỉ cho test CPU. Bộ đếm chỉ test `PathCounters::screens`; `each_path_is_screened_once_per_frame` (GPU, 4 path:
    vẽ, nét, cull, dịch không hữu hạn): đỏ 6, xanh 4, hai khung.
  - **Lượt remote-check** (`REMOTE_EXIT` đọc ở log, lệnh nối bằng `&&`): `pathb3-fix1-red1` (101: 4 test đỏ, 3 đúng lý do, 1
    sai lý do như trên; test G-2 GPU vẫn xanh với cổng cũ), `pathb3-fix1-red2` (101, cây `git archive` `d7e6874`),
    `pathb3-fix1-green1` (0: fmt `--check`, clippy `-D warnings`, `--lib` 1.154 qua, 0 đỏ, 15 ignored, rồi ba test G-2/mục 1/mục
    6 với `--nocapture`), `pathb3-fix1-mut1` (101, đột biến mục 3), `pathb3-fix1-ab-main`, `pathb3-fix1-ab-head` (0, xem A/B), `pathb3-fix1-gate1` (0, gate dưới).
  - **Gate.** `pathb3-fix1-gate1` (`REMOTE_EXIT=0`, in `GATE_ALL_OK`; cây ở `f2bcc13` cộng mục này chưa commit, chỉ
    `changes/WP-PATH.md`): fmt `--check`, clippy `-D warnings`, doc `-D warnings`, `MACON_REQUIRE_GPU=1 cargo test --workspace
    --locked -- --nocapture`, boundaries ("Ranh giới kiến trúc: OK"), unittest `tools` (282 OK), CODEMAP `--check` (khớp),
    `check_user_docs` (OK), wasm `cargo check` với `-D warnings`, nối bằng `&&`, không lọc qua grep. 37 nhóm test: 1.520 qua (b3:
    1.515), 0 đỏ, 32 ignored; không dòng `FAILED`, không `Traceback`. 31 dòng `panicked` đều là test chủ ý gây panic có sẵn
    (`shadow_ref` 19, `gpu::targets` 6, `resource::table` 3, `offscreen::retained_tests` 3). Dòng "check_user_docs: 1 vi phạm" là
    ca thử của chính công cụ. `SKIPPED-CAPABILITY` chỉ là `msaa-scissor-leak` đã biết của llvmpipe và VRAM của adapter phần mềm.
    Test `gpu::lock` xanh ngay lượt đầu.
  - **A/B `rt1_ab` (I-P1), cùng cách chạy như b3:** hai cây `git archive` (`origin/main` `78b0fb4`, vẫn là main hiện tại sau
    `git fetch`, và HEAD `f2bcc13`; `rt1_ab.rs` giống nhau ở hai cây); lệnh `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked
    --test offscreen rt1_ab -- --ignored --nocapture --test-threads=1 && sha256sum target/tmp/rt1-ab/*`; cả hai `2 passed`,
    `REMOTE_EXIT=0`. **82/82 tệp giống từng SHA-256** (81 ảnh và `flood_first.err`). Không dùng bản `rt1_ab.rs` in số liệu tạm
    của b3 (không còn), nên lần này không so dòng `FrameStats`/`ResourceStats`.
  - **API công khai:** `git diff 6ff821b..HEAD` không có dòng `pub` nào thêm hay bỏ (trừ `pub(crate)`/`pub(super)`). Không đổi
    Cargo, deny, `.github`, golden.
  - **Chưa kiểm ở b3 fix1:** `instance_room` ở 4 mẫu trên GPU (test GPU chỉ ở `Off` với `R`; phần ô rảnh nhiều mẫu chỉ có
    test CPU của sổ pool); các mục "chưa kiểm" của b3 vẫn còn.
- 2026-12-18, **b3 fix2: vòng sửa sau review Codex pathb3-r2** ("CẦN SỬA TRƯỚC KHI MERGE", không chặn: 4 "nên sửa" + 3 nhỏ).
  Nhánh `feat/wp-path-b3` từ `ba46c40`, chưa push. Mỗi mục kiểm trên mã thật trước khi sửa: **cả bảy đúng** (mục 7 chỉ ghi chú).
  - **Commit.** Đỏ hay test: `0ed9f52` (mục 1), `bf60974` (mục 2, kèm móc chỉ test `PathState::buffer_limit`,
    `Gpu::set_path_buffer_limit`, `Gpu::probe_add_path`), `e48addd` (mục 5), `b79af15` (mục 3), `2c3df2a` (mục 4). Xanh: `84166e1`
    (mục 1), `29903f5` và `437898d` (mục 2; commit sau bỏ biến `vertices` thừa mà clippy bắt ở `pathb3-fix2-green1`), `74e1987`
    (mục 5). Tài liệu: `9a11e77` (mục 1: §3.5, I-P11, `SDK.md`, `RELEASE_NOTES.md`, rustdoc `PathPrimitive`), `5ae5fea` (mục 6),
    `3cb08ec` CODEMAP; commit ghi mục này.
  - **Mục 1 (van không mở chuỗi mới khi list đổi): đúng.** `RedrawValve::frame` chỉ đặt lại chuỗi khi khung trước không xin hay
    scale/cỡ đích đổi; list A hoãn 1 path rồi list B cùng scale, cùng cỡ có path hoãn thì `1 < 1` sai, van thôi xin ngay ở khung đầu
    của B, trái câu "mất một điều kiện thì đếm lại với `N` mới" của 3.5. **Quyết định:** trong một *đợt tự xin* (khung đầu không do
    bộ vẽ xin, rồi các khung tự xin liền sau, cùng scale và cỡ đích), khung có **tập khoá path khác khung trước** mở chuỗi mới với số
    path hoãn của khung đó, tối đa `MAX_CHAIN_RESTARTS` = 4 lần mỗi đợt. Tập khoá là multiset `PathKey` tới `draw_screened` trong khung,
    so bằng dấu cộng vòng của băm cố định (`DefaultHasher::new`, tất định, không phụ thuộc thứ tự; path bị cull không vào; trùng băm
    chỉ làm van chặt hơn). **Lý do:** (1) đổi `PathKey` (path, kiểu, scale) mới là điều làm mất điều kiện 1 của hội tụ với cùng scale
    và cỡ; đổi `offset` hay clip mà tập khoá không đổi thì tập path trượt không đổi nên hội tụ vẫn giữ; (2) cận không điều kiện vẫn
    còn: mỗi đợt ≤ `1 + MAX_CHAIN_RESTARTS` chuỗi, mỗi chuỗi ≤ số path hoãn ở khung đầu của nó; (3) **không** dùng cận hằng trên tổng
    số khung tự xin như đề xuất của giao việc: một chuỗi hợp lệ cần tới `N` khung và `N` (số path của list) không bị chặn bởi hằng
    nào, nên cận tổng bằng hằng sẽ cắt chuỗi hội tụ của list lớn; cận đặt trên số lần mở lại, không trên số khung. 4 là hằng mới
    (`pub(crate)`), không đổi API; chọn nhỏ vì list đổi đúng ở khung tự xin là hiếm (ứng dụng đổi list liên tục thường tự xin
    khung). Test: `a_new_list_opens_a_new_redraw_chain` (CPU qua `PathState`, công 0: A hoãn 1, B hoãn 3 ⇒ xin `[true, true, true,
    false]`; lượt đỏ `(3, false)` ở khung đầu của B), `a_new_list_on_a_requested_frame_is_drawn_to_completion` (headless: A = `k + 1`
    path nặng hoãn đúng 1, B = 40 path mới; ảnh cuối = offscreen của B, ≤ 1 + 40 khung; lượt đỏ dừng ở 2 khung),
    `new_paths_every_frame_still_stop_the_valve` (CPU: 3 `Path` mới mỗi khung, hoãn 2 ⇒ đợt đúng `1 + 4 + 2` khung),
    `reordering_the_same_paths_keeps_the_chain` (dấu không phụ thuộc thứ tự, bớt một path là list khác).
    `self_requested_redraws_stop_within_the_bound` đổi cận thành `1 + MAX_CHAIN_RESTARTS + d` (`d` = số path hoãn ở khung đầu chuỗi
    cuối) và khẳng định có mở chuỗi mới (số khung > `1 + d` khung đầu).
  - **Mục 2 (giới hạn buffer kiểm sau phép nhận chỗ): đúng.** `place_path` gọi `draw_screened` với `LayerRoom`, `admit` gọi
    `instance_fits` (có thể thả ô rảnh rồi `R`), rồi mới so buffer đỉnh/chỉ số với `max_buffer_size`. Sửa: `FrameRoom::fits`/`admit`
    nhận `(V, I)` thay byte; `LayerRoom` kiểm giới hạn buffer của lớp và chỉ số đỉnh `u32` **trước** phép nhận chỗ (chỉ đọc), vượt thì
    trả "không" và ghi `over_limit`; `place_path` đếm `Refused` vì giới hạn là `paths_dropped` + `room_drops`, không `over_budget`
    (như trước, 3.5). Cache coi lần từ chối này như từ chối chỗ (lưới thành mục cỡ cuối khung), khớp điều kiện 3 của hội tụ (3.5 đã
    tính `max_buffer_size`). Test `a_path_over_the_buffer_limit_releases_nothing` (GPU, `R` đang giữ, trần GPU chỉ vừa khi thả `R`,
    giới hạn buffer hạ dưới byte chỉ số: `(byte R, byte GPU giữ)` không đổi, `(paths_dropped, over_budget, room_drops)` tăng `(1, 0,
    1)`; đối chứng bỏ giới hạn thì vẽ và thả `R`). Lượt đỏ: `(0, 4194304)` thay `(6144, 4200448)`.
  - **Mục 3 (cận số khung lỏng): đúng.** Cận `≤ 1 + 40` cho qua ảnh đủ ở khung 41; nhưng với `heavy_list` (40 path, nhiều path chạy
    mỗi khung, hội tụ sau vài khung; số khung không in) cả cận `≤ 40` cũng không bắt được van xin thừa một khung. Sửa: fixture mới `over_budget_list`
    (`OVER_BUDGET_PATHS` = 4 đa giác 10.000 cạnh, mỗi path vượt `FRAME_TESSELLATION_UNITS`, khẳng định trong test), mỗi khung chỉ path
    trượt đầu tiên chạy nên hội tụ cần đúng `N` = 4 khung; test kiểm `images.len() ≤ OVER_BUDGET_PATHS`, giữ so ảnh cuối với
    offscreen một khung. `heavy_list` giữ cho các test khác. Đột biến (bản sao `git archive` ngoài worktree, `pathb3-fix2-mut1`,
    M1: van xin thêm một khung sau khi hết path hoãn) ⇒ đỏ "tối đa N = 4 khung kể cả khung đầu: 5 khung".
  - **Mục 4 (độ nhạy khoảng trộn không qua `Frame::compare`): đúng.** Tách phần CPU thành test riêng không cần adapter
    `faint_layer_interval_is_what_compare_accepts`: ảnh chính xác của tham chiếu 400 lớp mờ, đổi một kênh của pixel tâm thành cận
    khoảng trộn (lệch ảnh chính xác quá `PIXEL_TOLERANCE`) ⇒ `failures` rỗng, `interval_only = 1`; rồi cận ± 2 (vượt ± 1) ⇒
    `interval_only = 0`, `failures` đúng `(16, 16)`. Test GPU chỉ còn so ảnh và số lần trúng cache. Đột biến (`pathb3-fix2-mut1`):
    M3a bộ so bỏ nhánh khoảng trộn ⇒ đỏ (`[220, 89, 26, 255]` thay `[187, …]` bị từ chối); M3b nới cận thành ± 3 ⇒ đỏ (pixel ngoài
    cận được nhận).
  - **Mục 5 (ca dịch của toạ độ tràn bị loại ở bước dịch): đúng.** `(−9e5 + 2) × 20 = −1,8e7 px` bị `screen` loại vì độ dịch vượt
    `MAX_PIXEL_COORD`. Sửa dữ liệu: tam giác đỉnh 500.001 dp (10.000.020 px ở scale 20, vừa tràn), dịch −500.000 dp (−1e7 px, đúng
    trần, hợp lệ) đưa về 20 px. Lý do loại khẳng định bằng bộ đếm cache: path dịch tới cache và trúng lỗi đã lưu của cùng path ⇒
    `(misses, hits) = (2, 1)` (bị loại ở bước dịch thì không tới cache). Lượt đỏ (dữ liệu cũ): `(2, 0)`.
  - **Mục 6 (tài liệu): đúng.** `RELEASE_NOTES.md`: `macon.path_mesh` đăng ký khi cache có mục đầu tiên (path đầu tiên được
    tessellate, kể cả lỗi; path bị cull hay bị hoãn không tạo mục), khớp `PathState::report` (`entries > 0`). `display_list.rs`
    (`//!` "Cái bị bỏ thì đi đâu"): `Diagnostics` đọc qua `ResourceStats::diagnostics` từ `OffscreenRenderer::resource_stats` hay
    `Context::resource_stats`; bỏ câu "chưa lộ `Diagnostics` ra `Context`".
  - **Mục 7 (subject của `7ce55d1`): đúng, chỉ ghi chú.** Subject `Add red tests for drawing paths in the renderer` chỉ nêu test, nhưng
    commit đó gồm cả API công khai (`PathStyle`, `PathPrimitive`, `Primitive::Path`, `DisplayList::push_path`,
    `Diagnostics::paths_dropped`/`paths_deferred`, `#[non_exhaustive]` cho `FillRule`/`LineJoin`/`LineCap`) và phần CPU mà test cần
    để biên dịch, như mục b3 ở trên đã liệt kê. Commit đã push: không viết lại lịch sử.
  - **Lượt remote-check** (`REMOTE_EXIT` đọc ở log, lệnh nối bằng `&&` trừ lượt đột biến): `pathb3-fix2-red1` (101: 4 test đỏ đúng
    lý do như trên, các test mục 3, 4 và test có sẵn qua, fixture mục 3 qua tiền đề công), `pathb3-fix2-green1` (101: lỗi biên dịch
    `unused variable: vertices` dưới `-D warnings`, sửa ở `437898d`), `pathb3-fix2-green2` (0: fmt `--check`, clippy `-D warnings`,
    `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib`: 1.160 qua, 0 đỏ, 15 ignored), `pathb3-fix2-mut1` (0 là mã của lệnh `echo`
    cuối; nối bằng `;` có chủ ý, mã thật in ở dòng `MUT_EXITS m1=101 m2=101 m3a=101 m3b=101`: M1 như mục 3; M2 bỏ cận số lần mở lại
    chuỗi ⇒ `new_paths_every_frame_still_stop_the_valve` đỏ và `self_requested_redraws_stop_within_the_bound` chạy quá 60 s rồi bị
    watchdog dừng bằng SIGABRT, tức van không dừng; M3a, M3b như mục 4), `pathb3-fix2-ab-main`, `pathb3-fix2-ab-head` (0, A/B),
    `pathb3-fix2-gate1` (0, gate).
  - **Gate.** `pathb3-fix2-gate1` (`REMOTE_EXIT=0`, in `GATE_ALL_OK`; cây ở `3cb08ec`, trước commit ghi mục này, chỉ khác
    `changes/WP-PATH.md`): fmt `--check`, clippy `-D warnings`, doc `-D warnings`, `MACON_REQUIRE_GPU=1 cargo test --workspace
    --locked -- --nocapture`, boundaries ("Ranh giới kiến trúc: OK"), unittest `tools` (282 OK), CODEMAP `--check` (khớp),
    `check_user_docs` (OK), wasm `cargo check` với `-D warnings`, nối bằng `&&`, không lọc qua grep. 37 nhóm test: 1.526 qua (b3
    fix1: 1.520, cộng 6 test mới), 0 đỏ, 32 ignored; không dòng `FAILED`, không `Traceback`. 31 dòng `panicked` đều là test chủ ý
    gây panic có sẵn (`shadow_ref` 19, `gpu::targets` 6, `resource::table` 3, `offscreen::retained_tests` 3). Dòng
    "check_user_docs: 1 vi phạm" là ca thử của chính công cụ. `SKIPPED-CAPABILITY` chỉ là `msaa-scissor-leak` đã biết của llvmpipe
    và VRAM của adapter phần mềm. Test `gpu::lock` xanh ngay lượt đầu.
  - **A/B `rt1_ab` (I-P1), cùng cách chạy như b3 fix1:** hai cây `git archive` (`origin/main` `78b0fb4`, vẫn là main hiện tại sau
    `git fetch`, và HEAD `3cb08ec`; `rt1_ab.rs` giống nhau ở hai cây); lệnh `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked
    --test offscreen rt1_ab -- --ignored --nocapture --test-threads=1 && sha256sum target/tmp/rt1-ab/*`; cả hai `2 passed`,
    `REMOTE_EXIT=0`. **82/82 tệp giống từng SHA-256** (81 ảnh `.rgba` và `flood_first.err`).
  - **API công khai:** `git diff ba46c40..HEAD` không có dòng `pub` nào thêm hay bỏ (trừ `pub(crate)`/`pub(super)`). Không đổi
    Cargo, deny, `.github`, golden.
  - **Chưa kiểm ở b3 fix2:** van trên cửa sổ thật (đường `wants_path_frame` của cửa sổ chỉ biên dịch; test ở `PathState` và
    headless); giới hạn `max_buffer_size` thật của device (test hạ giới hạn bằng móc chỉ test, chưa dựng lớp vượt 256 MiB thật);
    `MAX_CHAIN_RESTARTS` = 4 là chọn, chưa đo trên ứng dụng thật; ca list đổi mà dấu băm trùng (chỉ làm van chặt hơn, không có test);
    các mục "chưa kiểm" của b3 và b3 fix1 vẫn còn.
- 2026-12-18, **b3 fix3: vòng sửa cuối sau review Codex pathb3-r3** ("CẦN SỬA TRƯỚC KHI MERGE", không chặn: 2 "nên sửa" + 3
  nhỏ). Nhánh `feat/wp-path-b3` từ `85be82b`, chưa push. Mỗi mục kiểm trên mã thật trước khi sửa: **cả năm đúng** (mục 4 chỉ ghi
  chú, mục 5 bổ sung bằng chứng).
  - **Commit.** `439813a` (mục 3), `6b9409e` (mục 1, tài liệu), `245182e` (mục 1, test), `6fe22e5` (mục 2), `92d37b6` CODEMAP;
    commit ghi mục này.
  - **Mục 1 (van thôi xin ở lần đổi list thứ 5): đúng.** `RedrawValve::frame` bỏ qua lần đổi tập khoá khi `restarts` đã bằng
    `MAX_CHAIN_RESTARTS`; chuỗi đang chạy bắt đầu với 1 path hoãn và đã xin 1 khung thì ở khung đầu của list mới `1 < 1` sai, van
    trả `false` dù list mới còn path hoãn, trái câu "list đổi ở khung tự xin rồi giữ nguyên thì vẽ xong trước khi chạm van" của
    3.5. **Quyết định PM: giữ hành vi** (trần 4 lần mở lại là cận trên bảo đảm đợt tự xin luôn dừng khi ứng dụng liên tục tạo
    `Path` mới), sửa tài liệu: ghi ngoại lệ ở 3.5, I-P11, rustdoc `PathPrimitive` (`display_list.rs`) và `RedrawValve`
    (`gpu/path.rs`). `SDK.md` và `RELEASE_NOTES.md` không đổi: cả hai chỉ hứa hội tụ khi list không đổi, và `SDK.md` ghi rằng ngoài
    điều kiện đó engine có thể hết lượt tự xin khi còn path hoãn. Test CPU `a_list_change_after_the_last_restart_waits_for_the_app`
    (`PathState`, công 0): khung đầu đợt và 4 lần mở lại, mỗi khung 2 `Path` mới ⇒ `(1, true)`; lần đổi thứ 5 (list C, 3 `Path`
    mới) ⇒ `(2, false)`; giữ C, khung do ứng dụng xin ⇒ `(1, true)` rồi `(0, false)`. Test kiểm hành vi đúng như tài liệu mới
    (mã không đổi) nên xanh ngay; tài liệu cũ hứa `(2, true)` ở khung đầu của C. Độ nhạy kiểm bằng đột biến bỏ trần (dưới).
  - **Mục 2 (test van chỉ kiểm số khung sau khi chạy xong): đúng.** `run_headless` nhận thêm `max_frames`; app test nhận
    `RedrawRequested` thứ `max_frames + 1` thì không vẽ, ghi cờ và `ctx.exit()`, vòng lặp headless dừng ngay tại khung đó rồi
    `run_headless` panic "có yêu cầu vẽ khung thứ …: vượt cận … khung, đã dừng vòng lặp headless tại khung đó". Cận theo cận tĩnh
    của từng test: `path_in_headless_matches_offscreen` 1, `deferred_paths_appear_within_the_bound` `OVER_BUDGET_PATHS`,
    `a_new_list_on_a_requested_frame_is_drawn_to_completion` 1 + 40, `self_requested_redraws_stop_within_the_bound`
    `1 + MAX_CHAIN_RESTARTS + 40` (`d` ≤ 40 path của `heavy_list`); các khẳng định sau khi chạy giữ nguyên.
  - **Đột biến** (`pathb3-fix3-mut1`, bản sao ngoài worktree, bỏ `&& self.restarts < MAX_CHAIN_RESTARTS`; lệnh nối bằng `;` có chủ
    ý, mã thật ở dòng `MUT_EXIT=101`): `a_list_change_after_the_last_restart_waits_for_the_app` đỏ (`(2, true)` thay `(2, false)`),
    `new_paths_every_frame_still_stop_the_valve` đỏ ("van không dừng"), `self_requested_redraws_stop_within_the_bound` đỏ "có yêu cầu
    vẽ khung thứ 46: vượt cận 45 khung, đã dừng vòng lặp headless tại khung đó"; cả ba trong 1,83 s, không watchdog, không SIGABRT
    (fix2: chạy quá 60 s rồi SIGABRT).
  - **Mục 3 (rustdoc lệch hành vi): đúng.** `TextPrimitive` còn câu "đường cửa sổ chưa lộ Diagnostics ra `Context`": sửa thành đọc
    qua `ResourceStats::diagnostics` từ `OffscreenRenderer::resource_stats` hay `Context::resource_stats`. `ClipGroup` liệt kê
    "rect, chữ và viewport" trong khi `draw.rs` truyền `clip` hiện hành vào `add_path` (lô `BatchKind::Path` mang clip): thêm path.
  - **Mục 4 (subject của `7ce55d1`): đúng, không làm gì thêm.** Đã ghi ở mục b3 fix2 (mục 7); PM ghi phạm vi API trong mô tả PR.
  - **Mục 5 (bộ đếm I-P1 chỉ có bằng chứng ở b3): đúng; đã so lại.** Kit ngoài repo `tmp-path-b3-ab` còn (`patch_ab.py` in
    `ABSTAT`/`ABDEBUG` từ `last_frame_stats()` và `resource_stats()` sau mỗi ca, không commit). Hai cây `git archive` (`origin/main`
    `78b0fb4`, vẫn là main sau `git fetch`, và HEAD `92d37b6`; `rt1_ab.rs` đã vá giống nhau ở hai cây); lệnh `MACON_REQUIRE_GPU=1
    cargo test -p macon-engine --locked --test offscreen rt1_ab -- --ignored --nocapture --test-threads=1 && sha256sum
    target/tmp/rt1-ab/*`; `pathb3-fix3-ab-main`, `pathb3-fix3-ab-head` chạy lần lượt, cả hai `2 passed`, `REMOTE_EXIT=0`. **82/82
    tệp giống từng SHA-256**; dòng số chọn lọc của 58 ca (`passes`, `batches`, `instance_bytes`, `bytes_uploaded`, `buffers_created`,
    `targets_created`, `gpu_bytes_held`): **58/58 giống**, và cũng 58/58 giống dòng của HEAD b3 trong kit; dòng `Debug` đủ hai
    struct: 58/58 giống sau khi bỏ hai trường mới của `Diagnostics` (`paths_dropped: 0, paths_deferred: 0` ở cả 58 ca của HEAD).
    Bộ đếm là số tất định, không phải phép đo thời gian; loadavg đầu hai lượt 1,26 và 2,98 (không kiểm có tiến trình khác của người
    dùng chung home1). Số submit và pipeline vẫn không có ở API công khai (như b3).
  - **Lượt remote-check** (`REMOTE_EXIT` đọc ở log): `pathb3-fix3-t1` (0: fmt `--check`, `MACON_REQUIRE_GPU=1 cargo test -p
    macon-engine --lib` lọc `gpu::path::tests` và `offscreen::path_tests`: 68 qua, không `SKIPPED`), `pathb3-fix3-mut1` (như trên),
    `pathb3-fix3-ab-main`, `pathb3-fix3-ab-head` (0, A/B), `pathb3-fix3-gate1` (0, gate).
  - **Gate.** `pathb3-fix3-gate1` (`REMOTE_EXIT=0`, in `GATE_ALL_OK`; cây ở `92d37b6`, trước commit ghi mục này, chỉ khác
    `changes/WP-PATH.md`): fmt `--check`, clippy `-D warnings`, doc `-D warnings`, `MACON_REQUIRE_GPU=1 cargo test --workspace
    --locked -- --nocapture`, boundaries ("Ranh giới kiến trúc: OK"), unittest `tools` (282 OK), CODEMAP `--check` (khớp),
    `check_user_docs` (OK), wasm `cargo check` với `-D warnings`, nối bằng `&&`, không lọc qua grep. 37 nhóm test: 1.527 qua (b3
    fix2: 1.526, cộng 1 test mới), 0 đỏ, 32 ignored; không dòng `FAILED`, không `Traceback`. 31 dòng `panicked` đều là test chủ ý
    gây panic có sẵn (`shadow_ref` 19, `gpu::targets` 6, `resource::table` 3, `offscreen::retained_tests` 3). Dòng
    "check_user_docs: 1 vi phạm" là ca thử của chính công cụ. `SKIPPED-CAPABILITY` chỉ là `msaa-scissor-leak` đã biết của llvmpipe
    và VRAM của adapter phần mềm. Test `gpu::lock` xanh ngay lượt đầu.
  - **API công khai:** `git diff 85be82b..HEAD` không có dòng `pub` nào thêm hay bỏ (trừ `pub(crate)`/`pub(super)`). Không đổi
    Cargo, deny, `.github`, golden.
  - **Chưa kiểm ở b3 fix3:** path trong `ClipGroup` chưa có test ảnh riêng (rustdoc dựa trên mã `draw.rs`: clip của lô path); van
    trên cửa sổ thật; `MAX_CHAIN_RESTARTS` = 4 vẫn là chọn, chưa đo trên ứng dụng thật; các mục "chưa kiểm" của b3, b3 fix1, b3
    fix2 vẫn còn.
- 2026-12-18, **b4: paint trên path (gradient cho tô và nét), 1 mẫu (`Off`)**. Nhánh `feat/wp-path-b4` từ `origin/main`
  `4a4ce94` (vẫn là main sau `git fetch`), chưa push.
  - **Commit.** `86ecccc` (test đỏ, commit riêng), `18469ad` (mã), `ab112df` (rustdoc, `SDK.md`, `RELEASE_NOTES.md`),
    `8902a07` CODEMAP; commit ghi mục này.
  - **Đỏ** (`pathb4-red2`, cây ở `86ecccc`): 6 test mới của hàng b4; 5 đỏ đúng lý do: `gradient_path_matches_the_reference`
    (1x: 1.476 pixel lệch, GPU tô `PATH_INK` thay gradient), `gradient_follows_the_offset` (offset (0,0): 652 pixel lệch, cùng
    lý do), `semi_transparent_gradient_stroke_crossing` (`(29,29)`: GPU `[242,140,26]`, mong đợi `[167,9,164]`),
    `path_gradient_falls_back_to_colour` và `paint_buffer_with_32_bytes_left_draws_a_solid_record` (bộ đếm lùi
    `FrameStopCap` 0, mong đợi 1). `paint_buffer_with_31_bytes_left_drops_the_path` **xanh ngay từ đỏ**: bước 2 của 3.8 (chỗ
    bản ghi 32 B, bỏ path trước tessellation) đã có từ b3; test giữ làm bảo vệ hồi quy, móc `byte_cap` là mới. Test b3
    `gradient_path_draws_its_colour_until_paint_lands` (khẳng định path gradient tô `color`) trái với b4: bỏ trong commit đỏ.
  - **Mã.** `place_path` (`gpu/draw.rs`) theo đúng thứ tự 3.8: (1) không storage ở fragment ⇒ bỏ path; (2) chỗ bản ghi 32 B;
    (3) gradient quy về pixel và dịch theo `offset` bằng `encode_translated` (hết `#[cfg(test)]`), dedupe trong lớp (phần dịch
    nằm trong header nên nằm trong khoá: khác `offset` tải hai lần), lùi `Unsupported`/`FrameStopCap` qua `paint_cap_fallback`
    dùng chung với hình chữ nhật (byte tính là `32 + byte gradient mới`); (4) ngân sách: `LayerRoom::admit` hỏi trước
    `12·V + 4·I + 32 + byte gradient mới`, không vừa thì hỏi lại không có phần gradient và ghi `paint_refused` ⇒ lùi `Budget`;
    không vừa cả hai ⇒ bỏ path như b3. Kiểm chỗ của path bị hoãn (`probe_path_room`) chỉ hỏi phần không có gradient. Lùi đếm
    `effects_skipped` và lý do ở `PaintState` chỉ khi path thật sự vẽ. `PaintState` tách `storage` (có storage buffer ở
    fragment) khỏi `supported` (thêm binding ≥ 656 B): b3 bỏ path khi `!supported`, b4 chỉ bỏ khi `!storage`, còn
    `storage && !supported` thì path vẽ, gradient lùi `Unsupported`. Shader `fs_path`: `kind == 1` ⇒ `gradient_color` của
    `paint_rect.wgsl` tại `position.xy` (tâm pixel, không sample shading). Không đổi `gpu/path.rs` (bản ghi và byte đã có từ b3).
  - **Quyết định.** (a) "Device không hỗ trợ" kiểm bằng device thật có giới hạn thật: móc chỉ-test
    `OffscreenRenderer::request_small_storage_binding` xin `max_storage_buffer_binding_size = 512` (< 656 B của gradient 32
    stop, > 32 B của bản ghi), không dùng cờ giả; ca không storage dùng móc có sẵn `request_no_storage_buffers`. (b) Móc
    `byte_cap`: `PaintState::set_byte_cap` qua `GpuContext::set_paint_byte_cap` (`#[cfg(test)]`). (c) Tham chiếu CPU
    (`graphics/path_ref.rs`, `#[cfg(test)]`): `path_source` (màu đặc hay `sample(tâm pixel)` trong toạ độ path), `compare_masked`
    (mặt nạ = hợp của mẫu không chắc và pixel sát gián đoạn của gradient, `ε_t = 1e-4·(1+|t|)`, WP-GRAD 2.6), `paint_cells`
    (6 ô của `golden_cpu::path_shapes` với paint của 6.2), `paint_cells_frame`; struct `PaintCell` riêng để `graphics` không
    phụ thuộc `display_list`.
  - **G-4 (6.1)** ở `gradient_path_matches_the_reference` (log gate): 1x so 9.583, loại 17 (0,177 %); 1,25x 14.980 / 20
    (0,133 %); 1,5x 21.575 / 25 (0,116 %); 2x 38.365 / 35 (0,091 %); mọi pixel loại đều là pixel sát gián đoạn của gradient
    (không pixel nào loại vì mẫu không chắc ở cảnh này), test đòi ≤ 1 %. Ảnh tham chiếu của test bằng đúng ảnh và mặt nạ của
    `paint_cells_frame` (tiền đề). G-3 (so tham chiếu 16 điểm) không áp dụng: không có golden 16 điểm cho cảnh paint.
  - **Đột biến** (`pathb4-mut1`, trên bản sao ở home1, khôi phục tệp sau mỗi đột biến; nối bằng `;` có chủ ý, mã thật ở dòng
    `MUT_EXIT`; trước đó `BASE_EXIT=0`): M1 `encode` thay `encode_translated` (bỏ dịch theo `offset`) ⇒
    `gradient_follows_the_offset`, `gradient_path_matches_the_reference` đỏ; M2 `paint_refused` luôn `false` ⇒
    `path_gradient_falls_back_to_colour` đỏ; M3 shader không nhận `kind = 1` ⇒ 4 test đỏ (gồm ca tự cắt); M4
    `paint_cap_fallback(build, 0, 0)` cho path ⇒ `paint_buffer_with_32_bytes_left_draws_a_solid_record`,
    `path_gradient_falls_back_to_colour` đỏ; M5 bỏ path khi `!supported` (hành vi b3) ⇒ `path_gradient_falls_back_to_colour`
    đỏ. 5/5 bị bắt, mỗi cái `MUT_EXIT=101`.
  - **Golden ứng viên #9–11 (6.2), CHƯA commit, chờ PM duyệt từng ảnh:** thư mục tạm ngoài repo (`README.md` mô tả sáu ô,
    `zoom_*.png` để xem); ba ảnh đã duyệt nằm ở commit golden `51df52a` (mục kế tiếp). Sinh từ `paint_cells_frame` bằng test tạm không commit trong lượt `pathb4-mut1`:
    `path_paint_msaa4_1x.png` 120×80, 5.038 B, SHA-256 `55e3c9a5…92ca41`, 19 pixel loại; `path_paint_msaa4_2x.png` 240×160,
    12.214 B, `f01a76f8…6fc5ad75`, 37; `path_paint_aliased_1x.png` 120×80, 3.567 B, `579d7bdc…ef7396887`, 17. Cỡ PNG (8.3):
    `tests/golden/cpu` từ 63.181 B lên 84.000 B nếu duyệt cả ba (< 100 KiB). Không ai chạy `MACON_UPDATE_GOLDEN`; test so ba
    golden này vào commit riêng cùng ảnh sau khi duyệt.
  - **A/B `rt1_ab` (I-P1):** hai cây `git archive` (`origin/main` `4a4ce94` và HEAD `8902a07`; `rt1_ab.rs` giống nhau); lệnh
    `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen rt1_ab -- --ignored --nocapture
    --test-threads=1 && sha256sum target/tmp/rt1-ab/*`; `pathb4-ab-main`, `pathb4-ab-head` chạy lần lượt, cả hai `2 passed`,
    `REMOTE_EXIT=0`. **82/82 tệp giống từng SHA-256.**
  - **Bộ đếm** (test, tất định): lùi `FrameStopCap` (2.048 gradient 32 stop khác nhau trên hình chữ nhật trước path, đủ 65.536
    stop của khung; hay còn đúng 32 B trong buffer paint), `Budget` (thiếu 1 B cho gradient), `Unsupported` (binding 512 B, 2 khung liền: không damage toàn khung):
    `effects_skipped` +1 mỗi path, `paths_dropped` 0, `over_budget` 0; hai lý do đầu damage toàn khung (`Dropped`). Thiếu cả
    phần lưới: `Err(Budget)`, `paths_dropped` và `over_budget` +1, `effects_skipped` không tăng. Không storage: hai path bỏ, `paths_dropped = 2`,
    `effects_skipped = 0`. Còn 31 B: bỏ path (cả màu đặc lẫn gradient), không tessellate (cache miss 0). `instance_bytes` =
    `2 · lưới + 64 + 76 · số gradient tải` (một lần khi cùng `offset`, hai lần khi khác). Đo thời gian mục 7: không cần cho b4
    (hàng "Bộ nhớ khung" là bộ đếm tất định, kiểm ở trên), không chạy.
  - **Lượt remote-check** (`REMOTE_EXIT` đọc ở log): `pathb4-red1` (lệnh sai: hai bộ lọc trước `--`, cargo từ chối, không có
    kết quả test; clippy ở cây đỏ `CLIPPY_EXIT=0`; `REMOTE_EXIT=0` là của `echo` cuối), `pathb4-red2` (101, đỏ như trên),
    `pathb4-green1` (0: fmt `--check`, clippy `-D warnings`, 118 test lọc `path_paint_tests`, `path_tests`, `paint_tests`,
    `gpu::paint`, `gpu::path`, `graphics::path_ref` đều qua), `pathb4-mut1` (0 là của `echo` cuối; như trên),
    `pathb4-ab-main`, `pathb4-ab-head` (0), `pathb4-gate1` (0).
  - **Gate.** `pathb4-gate1` (`REMOTE_EXIT=0`, in `GATE_ALL_OK`; cây ở `8902a07`, trước commit ghi mục này, chỉ khác
    `changes/WP-PATH.md`): fmt `--check`, clippy `--workspace --all-targets -D warnings`, doc `-D warnings`,
    `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture`, boundaries ("Ranh giới kiến trúc: OK"), unittest
    `tools` (282 OK), CODEMAP `--check` (khớp), `check_user_docs` (OK), wasm `cargo check` với `-D warnings`, nối bằng `&&`,
    không lọc qua grep. 37 nhóm test: 1.532 qua (b3 fix3: 1.527, cộng 6 test mới, bỏ 1 test b3), 0 đỏ, 32 ignored; không dòng
    `FAILED`, không `Traceback`. 31 dòng `panicked` đều là test chủ ý gây panic có sẵn (`shadow_ref` 19, `gpu::targets` 6,
    `resource::table` 3, `offscreen::retained_tests` 3). Dòng "check_user_docs: 1 vi phạm" là ca thử của chính công cụ.
    `SKIPPED-CAPABILITY` chỉ là `msaa-scissor-leak` đã biết của llvmpipe và VRAM của adapter phần mềm. 17 golden GPU và 8 golden
    CPU không đổi (không tệp golden nào trong diff) và qua. Test `gpu::lock` xanh ngay lượt đầu.
  - **API công khai:** `git diff origin/main` không có dòng `pub` nào thêm hay bỏ (trừ `pub(crate)`/`pub(super)`); `with_paint`
    của `PathPrimitive` đã có từ b3, chỉ đổi tài liệu. Không đổi Cargo, deny, `rust-toolchain.toml`, `.github`, golden.
  - **Test GPU không dựa vào làm tròn của rasterizer** (bài học WARP của b3): so ảnh GPU với tham chiếu bỏ qua mẫu không chắc;
    ca tự cắt chỉ đọc ba pixel trong lòng nét (bội đếm trên lưới thật ở tham chiếu CPU); ca lùi so ảnh GPU với ảnh GPU cùng lưới.
  - **Chưa kiểm ở b4:** ba golden `path_paint_*` (chờ PM) và test so chúng; chế độ `X4` của ca tự cắt và của cảnh paint (b5);
    WARP và GPU thật (CI Windows sẽ chạy); cửa sổ thật, trình duyệt; thời gian GPU của nhánh gradient trong `fs_path` (không
    đo); device thật thiếu storage hay binding nhỏ (chỉ qua móc chỉ-test trên llvmpipe); path hoãn được kiểm chỗ không có phần
    gradient nên khung sau có thể lùi `Budget` (đúng 3.8, chưa có test riêng); các mục "chưa kiểm" của b3 và các vòng sửa vẫn
    còn.
- 2026-12-18, **b4: golden #9–#11 (6.2) đã duyệt và commit.**
  - **PM đã xem và duyệt** đúng ba ảnh ứng viên ở thư mục tạm ngoài repo (mục trên). Trước khi chép kiểm SHA-256 từng tệp (Python
    `hashlib`, đọc nhị phân): khớp cả ba. Chép nhị phân (`shutil.copyfile`), kiểm lại sau chép và trên blob của commit
    (`git show HEAD:… | sha256sum`): khớp. Không ai chạy `MACON_UPDATE_GOLDEN`, không sinh lại.
    - #9 `path_paint_msaa4_1x.png`: 120×80, 5.038 B, `55e3c9a590319e1213c63c48b44c2507ad6ccb9ba5d03d85daa83bb42292ca41`.
    - #10 `path_paint_msaa4_2x.png`: 240×160, 12.214 B, `f01a76f8421ead4fdea542932c10d30655d3b480c9b6e2b6f93fe9fb6fc5ad75`.
    - #11 `path_paint_aliased_1x.png`: 120×80, 3.567 B, `579d7bdcd987a34c7f79121e673058137d08c16367da32d54abaa12ef7396887`.
  - `tests/golden/cpu/`: 18 tệp 63.181 B ⇒ 21 tệp **84.000 B** (82,0 KiB) < 100 KiB; `cpu_golden_files_stay_small` xanh.
  - **Commit `51df52a`** (ảnh, test, CODEMAP): test `path_reference_matches_paint_goldens` (`graphics/path_ref.rs`) so ảnh của
    `paint_cells_frame(scale, mode)` (1x/2x `Msaa4`, 1x `Aliased`) với ba golden như `path_reference_matches_msaa4_and_aliased_goldens`
    (`golden_cpu::check`, `CPU_TOLERANCE`, ngoại lệ 5‰); CPU so CPU nên không dùng mặt nạ gián đoạn. Tài liệu của
    `paint_cells_frame` bỏ chữ "ứng viên". CODEMAP: `graphics` 202 ⇒ 203 test đơn vị.
  - **Lượt remote-check** (`REMOTE_EXIT` đọc ở log): `pathb4-golden-red1` (101: test mới đỏ vì thiếu
    `path_paint_msaa4_1x.png`, "missing CPU golden"; hai test golden path cũ xanh), `pathb4-golden-green1` (0: sau khi chép
    ảnh, 3/3 test `path_reference_matches*` và 6/6 `offscreen::path_paint_tests` với `MACON_REQUIRE_GPU=1` qua).
  - **Gate.** `pathb4-golden-gate1` (`REMOTE_EXIT=0`, in `GATE_ALL_OK`; cây ở `51df52a`, trước commit ghi mục này, chỉ khác
    `changes/WP-PATH.md`): fmt `--check`, clippy `--workspace --all-targets --locked -D warnings`, doc `-D warnings`,
    `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture`, boundaries ("Ranh giới kiến trúc: OK"), unittest
    `tools` (282 OK), CODEMAP `--check` (khớp), `check_user_docs` (OK), wasm `cargo check` với `-D warnings`, nối bằng `&&`,
    không lọc qua grep. 37 nhóm test: 1.533 qua (b4: 1.532, cộng 1 test mới), 0 đỏ, 32 ignored; không dòng `FAILED`, không
    `Traceback`. 31 dòng `panicked`, cùng nơi và cùng số với `pathb4-gate1` (test chủ ý gây panic). Dòng "check_user_docs: 1
    vi phạm" là ca thử của chính công cụ. `SKIPPED-CAPABILITY` chỉ là `msaa-scissor-leak` đã biết của llvmpipe và VRAM của
    adapter phần mềm.
  - Không đổi Cargo, deny, `rust-toolchain.toml`, `.github`, API công khai; không đổi golden có sẵn nào.
  - Mục "chưa kiểm ở b4" ở trên: phần golden `path_paint_*` và test so đã xong; các phần còn lại giữ nguyên.
- 2026-12-18, **b4 fix1: vòng sửa sau Codex pathb4-r1** ("cần sửa trước khi merge", không chặn: 4 "nên sửa", 2 nhỏ). Nhánh
  `feat/wp-path-b4`, đầu trước vòng này `018badc`, chưa push. Cả 6 mục kiểm trên mã thật: **đúng cả 6**, không mục nào bác bỏ.
  - **Commit.** `98b7183` (test đỏ mục 1), `eec648f` (tiền đề ảnh màu đặc, mục 2), `863d5b1` (mã mục 1), `5c904c8` (mục 3),
    `cf6f604` (mục 5), `a57d0d5` (mục 6), `1ef8623` (mục 4), `6b90497` CODEMAP; commit ghi mục này.
  - **Mục 1 (đúng).** `LayerRoom::admit` gọi `instance_fits(bytes + paint_bytes)` trước: thiếu chỗ cho gradient vì CPU mà GPU
    cũng thiếu cho phần đó thì lần xin này thả ô rảnh của pool (nhánh `R` vắng, `release_next_idle`) hay thả `R` (nhánh `R`
    sống, `Admit::admit_with_scene`: `NoFit { scene_short }`), rồi vẫn thất bại; lần xin `bytes` sau đó lẽ ra vừa mà không thả
    gì. Sửa: kiểm chỉ đọc `instance_room(bytes + paint_bytes)` trước, chỉ khi vừa mới gọi `instance_fits` cho cả gradient; không
    vừa thì xin `bytes` như cũ. Test `a_cpu_short_gradient_releases_nothing_for_the_solid_record` (bộ vẽ giữ `R` 4.096 B, trần
    GPU vừa lưới + bản ghi khi vẫn giữ `R`, trần CPU vừa đúng lưới + bản ghi): path vẽ bằng `color` (`Budget` +1,
    `effects_skipped` +1, `paths_dropped` 0), `(byte R, byte GPU giữ)` không đổi; đối chứng CPU đủ cho cả gradient thì vẽ
    gradient và thả `R`. **Đỏ trước** (`pathb4f1-red1`, cây `eec648f`): `(0, 4194304)` thay vì `(4096, 4198400)` (`R` bị thả).
    Nhánh `R` vắng (ô rảnh của pool) đi cùng chỗ sửa nhưng chưa có test riêng.
  - **Mục 2 (đúng).** Ca binding 512 B lấy `want` và `got` từ cùng bộ vẽ bị giới hạn. Thêm tiền đề trước khi dùng `want`:
    `want` = tham chiếu CPU cùng lưới của hình vuông màu đặc (`assert_exact`), tâm hình vuông khác nền. Test xanh trên mã thật.
  - **Đột biến** (`pathb4f1-mut1`, bản sao ngoài worktree, hai đột biến độc lập cùng một lượt; một lệnh `cargo test` lọc hai
    test): M1 trả `LayerRoom::admit` về thứ tự cũ (bỏ `instance_room`) ⇒ test mục 1 đỏ (`(0, 4194304)`); M2 bỏ lệnh vẽ path ở
    encode khi device không hỗ trợ gradient (`(BatchKind::Path, ..) if self.paint.supported()`) ⇒
    `path_gradient_falls_back_to_colour` đỏ ở tiền đề mới ("binding nhỏ: màu đặc: 576 pixel lệch", ảnh là nền).
    `REMOTE_EXIT=101`, 2/2 bị bắt. Không chạy M2 trên bản test cũ (trước `eec648f`).
  - **Mục 3 (đúng).** `place_path` bỏ path (`paths_dropped`, không tô `color`) khi `!self.paint.storage()` hay khi buffer paint
    không còn 32 B cho bản ghi; chỉ lùi về `color` khi bản ghi vừa mà gradient không vẽ được (binding nhỏ, trần stop, trần byte
    của lớp, ngân sách). `paint_cap_fallback` trả cùng `FrameStopCap` cho trần stop và trần byte, và `drop_mark` tính
    `FrameStopCap`. Sửa `RELEASE_NOTES.md`, `SDK.md` (phương án lùi và "Khi path không được vẽ"), rustdoc `PathPrimitive`
    ("ba trường hợp sau" gồm trần stop) và rustdoc `place_path`.
  - **Mục 4 (đúng).** Bỏ đường dẫn tuyệt đối máy dev khỏi hai mục golden ở trên; giữ tên ảnh, SHA-256 và commit `51df52a`.
  - **Mục 5 (đúng).** Khoá dedupe là `PaintKey` (bảng stop, cờ, header đã mã hoá). Header tuyến tính phụ thuộc điểm đầu qua
    `t0` (`linear_header`), nên gradient ngang (`dy = 0`) với hai `offset` chỉ khác theo Y cho cùng header và tải một lần. Câu
    "khác `offset` tải hai lần" ở mục b4 trên là chưa chính xác (đúng với gradient xiên của test); sửa `SDK.md`, rustdoc
    `encode_translated`, `PaintKey` và tài liệu test `gradient_follows_the_offset`.
  - **Mục 6 (đúng).** So GPU với tham chiếu CPU có dung sai (3/255 mỗi kênh hay trong khoảng làm tròn khi trộn), bỏ pixel có mẫu
    sát cạnh; gradient (G-4) bỏ thêm pixel sát điểm gián đoạn, test đòi ≤ 1 %. Sửa `SDK.md` và `RELEASE_NOTES.md` (bỏ chữ
    "từng byte").
  - **A/B `rt1_ab` (I-P1):** hai cây `git archive` (`origin/main` `4a4ce94`, vẫn là main sau `git fetch`, và HEAD `6b90497`;
    `rt1_ab.rs` và `Cargo.lock` giống nhau); lệnh `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen
    rt1_ab -- --ignored --nocapture --test-threads=1 && sha256sum target/tmp/rt1-ab/*`; `pathb4f1-ab-main`, `pathb4f1-ab-head`
    chạy lần lượt, cả hai `2 passed`, `REMOTE_EXIT=0`, dòng `Compiling` nêu đúng thư mục của từng cây. **82/82 tệp giống từng
    SHA-256.**
  - **Lượt remote-check** (`REMOTE_EXIT` đọc ở log): `pathb4f1-red1` (101, đỏ như trên; test mục 2 xanh), `pathb4f1-mut1` (101,
    2/2 bị bắt), `pathb4f1-gate1` (0), `pathb4f1-ab-main`, `pathb4f1-ab-head` (0).
  - **Gate.** `pathb4f1-gate1` (`REMOTE_EXIT=0`, in `GATE_ALL_OK`; cây ở `6b90497`, trước commit ghi mục này, chỉ khác
    `changes/WP-PATH.md`): fmt `--check`, clippy `--workspace --all-targets --locked -D warnings`, doc `-D warnings`,
    `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture`, boundaries ("Ranh giới kiến trúc: OK"), unittest
    `tools` (282 OK), CODEMAP `--check` (khớp), `check_user_docs` (OK), wasm `cargo check` với `-D warnings`, nối bằng `&&`,
    không lọc qua grep. 37 nhóm test: 1.534 qua (b4 golden: 1.533, cộng 1 test mới), 0 đỏ, 32 ignored; không dòng `FAILED`,
    không `Traceback`. 31 dòng `panicked`, cùng nơi và cùng số với `pathb4-gate1` (test chủ ý gây panic). Dòng
    "check_user_docs: 1 vi phạm" là ca thử của chính công cụ. `SKIPPED-CAPABILITY` chỉ là `msaa-scissor-leak` đã biết của
    llvmpipe và VRAM của adapter phần mềm. Cargo in "unused workspace dependency `macon-engine`" (cảnh báo manifest, có từ
    trước, `Cargo.toml` không đổi).
  - **API công khai:** `git diff 018badc..HEAD` không có dòng `pub` nào thêm hay bỏ (trừ `pub(crate)`/`pub(super)`). Không đổi
    Cargo, deny, `rust-toolchain.toml`, `.github`, golden (ba ảnh `path_paint_*` giữ nguyên).
  - **Chưa kiểm ở b4 fix1:** nhánh `R` vắng của mục 1 (ô rảnh của pool) chưa có test riêng; hình chữ nhật gradient
    (`add_gradient_rect`, có từ WP-GRAD) và nhu cầu chung với bóng (`add_shadowed_rect`) vẫn gọi `instance_fits(quad + byte
    gradient)` trước `instance_fits(quad)`, cùng dạng với mục 1 nhưng ngoài phạm vi vòng này (không sửa); WARP và GPU thật (CI
    Windows); không khẳng định gì về cách bộ raster làm tròn. Các mục "chưa kiểm" của b4 vẫn còn.
- 2026-12-18, **b5: MSAA 4 mẫu cho path và `Msaa::Auto`** (Q-P3 đã duyệt; mặc định vẫn `Off`). Nhánh `feat/wp-path-b5` từ
  `origin/main` `8ae3e0c`, chưa push.
  - **Commit.** `d5e939a` (test đỏ, cùng biến thể `Auto` và hàm thuần ở dạng stub ≡ `Off`), `1c43be3` (sửa test snap 4 mẫu),
    `76cfaaa` (sửa cảnh test viewport), `6f14b05` (sửa bộ đếm của A/B `Auto`), `0ffceed` (mã), `7e4ce3e` (rustdoc), `3d51bd0`
    (`SDK.md`, `RELEASE_NOTES.md`), `5b9caad` CODEMAP; commit ghi mục này. Mã sản phẩm đổi khoảng 225 dòng (cả tài liệu trong
    mã), dưới trần 1.500.
  - **Quyết định.**
    - `Gpu` giữ `msaa: Msaa` (cấu hình) và `samples`: số mẫu của pass KHÔNG có path (1 ở `Off`/`Auto`, 4 ở `X4`), cũng là số mẫu
      của thang thả ô rảnh (`SceneHold`, `release_next_idle`). `Auto` dùng thang của `Off`, nên khung không path đi đúng các
      bước của `Off`. (Từ 2026-12-25 `Gpu` không còn `samples`: thang thả ô rảnh là một ở mọi mức MSAA.) `Gpu::set_msaa` thay `set_samples` ở `offscreen.rs` và `surface.rs`; `set_samples` còn lại chỉ cho test.
      `Msaa::samples()` của `Auto` là 4 (số mẫu lớn nhất).
    - Cờ "lớp có path" = `BatchPlan` của lớp có lượt `BatchKind::Path`: chỉ path được vẽ mới tính; path bị cull, bỏ hay hoãn
      không thêm lượt nên không tính.
    - Hàm thuần `requested_samples(msaa, has_path)` (`Off` 1; `X4` 4; `Auto` 4 chỉ khi có path) và `pass_samples(msaa, choice,
      has_path)` ở `gpu/samples.rs`. `draw.rs` gửi bộ chọn đường của `R` đúng `pass_samples` của pass lớp chính (I-9, 3.10).
    - `msaa_attachments`: chỉ các pass xin nhiều mẫu (`Gpu::msaa_layers`, theo chỉ số lớp) góp cỡ; danh sách rỗng thì không
      hỏi ngân sách, không đếm, không cấp gì. Có cỡ thì một lần xin cho cả nhóm (`choose_samples`, N1–N4). N4 (hay cấp lỗi) thì
      CẢ khung 1 mẫu, đếm `effects_degraded` một lần. `grant_attachments` nay trả `SampleChoice` thay cho số mẫu.
    - `frame_plan` chỉ gắn attachment cho pass trong `msaa_layers`: viewport không path cùng cỡ với viewport có path vẫn 1 mẫu.
    - Pipeline 4 mẫu tạo lười: `set_msaa(Auto)` chỉ tạo biến thể 1 mẫu; khung đầu tiên được cấp attachment gọi
      `ensure_scene_pipelines(4)` (hình, chữ, chữ màu, ghép); gradient, path, bóng vẫn tạo lười ở pass đầu cần chúng.
    - Clip 4 mẫu theo WP-MSAA 3.9: không luật riêng cho path; test mới in đúng một dòng `SKIPPED-CAPABILITY` khi phép dò báo
      lọt đã biết.
  - **Đỏ trước** (`pathb5-red1`, cây `d5e939a`; `REMOTE_EXIT=0` là mã của lệnh cuối, kết quả đọc trong log: 8 đỏ, 4 xanh ở
    thư viện). Đỏ đúng lý do (stub vẽ `Auto` 1 mẫu): `path_cells_match_the_msaa4_reference` (`Auto 1x: pass có path vẽ 4
    mẫu`, `[1]` thay vì `[4]`, sau khi phần `X4` qua cả bốn scale), `auto_gives_attachments_only_to_path_layers`,
    `auto_short_budget_draws_paths_aliased_and_counts_once`, `degrading_to_one_sample_redraws_every_path` (phần `Auto`),
    `path_clips_at_four_samples` (phần `Auto`), `root_samples_decide_the_retained_path` (`Auto`, path ở lớp chính, `Keep`: 1
    thay vì 4), `auto_path_only_in_a_child_viewport_keeps_the_root_single_sampled` (viewport con 1 thay vì 4).
    `half_snap_edge_matches_one_snap_state` đỏ vì lỗi của chính test: ở 4 mẫu cạnh `x = 10,5` không qua mẫu chuẩn nào, hai
    trạng thái snap cho cùng ảnh. Sửa test (`1c43be3`): cạnh quanh mẫu chuẩn `x = 10/16` (`10,625 + 1/512`); `pathb5-red2`: xanh
    ở `X4`, và phần `Auto` của test clip đỏ đúng lý do.
  - **Xanh ngay (ghi nhận trung thực).** Các ca `X4` xanh ngay ở bản đỏ: path ở `X4` đã chạy đúng từ WP-MSAA và b3/b4 (G-1 ở bốn
    scale, bốn ca cạnh, ca snap sau khi sửa, 20 cảnh clip). `auto_path_free_frames_equal_off` xanh ngay: stub `Auto` ≡ `Off`,
    test giữ cho bản xanh không đổi khung không path. `degrading_to_one_sample_redraws_every_path` ở `X4` xanh ngay, cả hai
    nhánh: với năng lực thật của sản phẩm (P, C tắt, E-D3a) mọi khung có `R` đi F nên ca "năng lực P tắt" không thể đỏ; ca bật P,
    C giả kiểm I-10 có sẵn từ WP-MSAA (khung đổi số mẫu đi F, `scene_seeds` +1, ảnh giống `Off` từng byte; khung 1 mẫu kế tiếp đi
    P). Canh chừng như WP-MSAA 6.5: khi E-D3b có đường P thật, ca "năng lực P tắt" phải được thay bằng năng lực thật.
  - **Sửa test ở lượt xanh** (`pathb5-green1`: 1.179/1.180 test thư viện qua, A/B `Auto` đỏ):
    - `auto_gives_attachments_only_to_path_layers`, khung 1 đi F thay vì P. Nguyên nhân ở cảnh test, không ở mã: phần rời của lớp
      chính so nguyên khối (`damage.rs`), nên viewport đổi ngoài segment làm bẩn biên của cả phần rời (hộp `(1,2)–(66,73)`,
      `a` = 0,307 ≥ `T_partial`). Đặt mỗi viewport và path ở lớp chính vào segment riêng (`76cfaaa`).
    - `auto_path_free_frames_equal_off`: `viewports_m15_2x` tạo 14 texture ở `Off` và 15 ở `Auto`. `render` dùng đồng hồ thật và
      ô rảnh hết tuổi sau `T_IDLE` = 1 s, nên hai lượt nối tiếp dùng lại pool khác nhau (test ngân sách đứng yên đồng hồ vì lẽ
      đó). Bỏ `buffers_created`, `targets_created` khỏi phép so (`6f14b05`), giữ pass, lượt, byte instance, đường của `R`. Suy
      luận từ mã, chưa chạy Off ↔ Off để thấy lệch tương tự.
    - `pathb5-green2` (cây có hai sửa trên và mã): clippy sạch; 103/103 test thư viện được lọc (`path_msaa_tests`,
      `retained::tests`, `msaa`) và 3/3 test `rt1_ab` qua.
  - **G-1 (6.1)** ở `X4` và `Auto`, số giống nhau từng chữ số (sáu ô golden; mẫu không chắc / mẫu gần cạnh; pixel loại / tổng;
    "chỉ qua nhờ khoảng trộn" 0 ở mọi scale): 1x 2/5.772 (0,035 %), 2/9.600; 1,25x 0/7.294, 0/15.000; 1,5x 0/8.840, 0/21.600;
    2x 3/11.940 (0,025 %), 3/38.400. 0 pixel ngoài dung sai.
  - **G-3 (6.1)**, thống kê so ảnh 16 điểm (`golden_cpu::render_paths`) trên tập P (pixel G-1 không loại); `X4` và `Auto` giống
    nhau. (a) 16 điểm phủ 0 hay 16 và 4 mẫu cùng phủ: lệch lớn nhất của GPU; (b) 16 điểm phủ một phần: trung bình và lớn nhất,
    GPU so với tham chiếu 4 mẫu. Mọi scale trong ngân sách (a ≤ 3; b: GPU ≤ ref4 + 3):

    | scale | pixel | loại | (a) số | (a) max | (b) số | (b) trung bình GPU / ref4 | (b) max GPU / ref4 |
    |---|---|---|---|---|---|---|---|
    | 1x | 9.600 | 2 | 8.927 | 1 | 671 | 21,92 / 21,74 | 154 / 153 |
    | 1,25x | 15.000 | 0 | 14.099 | 1 | 901 | 19,01 / 18,76 | 72 / 71 |
    | 1,5x | 21.600 | 0 | 20.505 | 1 | 1.095 | 19,52 / 19,28 | 91 / 90 |
    | 2x | 38.400 | 3 | 37.013 | 1 | 1.384 | 21,79 / 21,61 | 91 / 90 |

  - **Clip 4 mẫu (WP-MSAA 3.9)** trên home1, llvmpipe LLVM 15.0.7 (Mesa 23.2.1): `Off` 20 cảnh đúng từng pixel; phép dò
    `KnownLeak`; `X4` và `Auto` mỗi bên 20 cảnh path ở 4 mẫu, pixel sai chỉ ở hàng kề trên (531) và cột kề trái (375), góc 10;
    đúng một dòng `SKIPPED-CAPABILITY: msaa-scissor-leak test=offscreen::path_msaa_tests::path_clips_at_four_samples` kèm bằng
    chứng (1)–(4). Gate có 10 dòng `msaa-scissor-leak` (b5 thêm 1), tất cả trên adapter đó; nhánh `Clean` của test chưa chạy
    trên adapter nào ở vòng này (WARP của CI sẽ chạy).
  - **Đột biến** (`pathb5-mut1`, ba đột biến lần lượt trên bản chép ở home1, mỗi đột biến một lệnh `cargo test` lọc 4 test):
    PA-21 (`Auto` bỏ cờ, mọi pass 4 mẫu) ⇒ `auto_gives_attachments_only_to_path_layers` đỏ (cùng hai test CPU); PA-22 (`Auto`
    không đặt cờ) ⇒ `path_cells_match_the_msaa4_reference` đỏ (cùng ba test khác); PA-42 (ở `draw.rs`: số mẫu gửi bộ chọn là
    "có pass nào 4 mẫu", `pass_samples(msaa, choice, true)`) ⇒ chỉ `auto_gives_attachments_only_to_path_layers` đỏ (khung 1 đi
    F). Test CPU mà bảng 6.5 nêu cho PA-42 (`auto_path_only_in_a_child_viewport_keeps_the_root_single_sampled`) gọi thẳng hàm
    thuần nên KHÔNG bắt đột biến đặt ở `draw.rs`; test GPU bắt. 3/3 bị bắt.
  - **A/B `rt1_ab` (6.3):** ba cây `git archive` ngoài repo (`origin/main` `8ae3e0c`; HEAD `7e4ce3e` ở `Off`; HEAD `7e4ce3e` vá
    tạm `rt1_ab_images` và `rt1_ab_short_pool_quota` sang `Msaa::Auto`, không commit), lệnh `MACON_REQUIRE_GPU=1 cargo test
    -p macon-engine --locked --test offscreen -- --ignored --test-threads=1 rt1_ab_images rt1_ab_short_pool_quota && …
    sha256sum`, chạy lần lượt `pathb5-ab-main`, `pathb5-ab-off`, `pathb5-ab-auto`, cả ba `2 passed`, `REMOTE_EXIT=0` (main lọc
    ra 52 test, nhánh 53: đúng cây). **82/82 SHA-256 giống main ở `Off` và ở `Auto`.** Trong nhánh,
    `auto_path_free_frames_equal_off` so 82/82 ảnh `Auto` ↔ `Off` cùng pass, lượt, byte instance, đường của `R`, `effects_degraded`
    0; `x4_matches_off_in_every_ab_case` vẫn 82/82.
  - **Golden:** không thêm, không đổi golden nào (17 GPU, CPU giữ nguyên; không tệp golden trong diff); không có ảnh ứng viên.
  - **API công khai:** `git diff origin/main` không có dòng `pub` nào thêm hay bỏ; enum `Msaa` thêm đúng biến thể `Auto` và tài
    liệu của nó. Tài liệu của các mục công khai khác có nhắc `Auto` (`PathPrimitive`, `Msaa`, `with_msaa` ở ba cấu hình,
    `FrameStats::effects_degraded`/`targets_created`/`transient_peak_bytes`, `Diagnostics::effects_degraded`, `ResourceStats::
    gpu_bytes_held`, `Error::Unsupported`), không đổi chữ ký. Không đổi Cargo, deny, `rust-toolchain.toml`, `.github`.
  - **Lượt remote-check** (`REMOTE_EXIT` đọc ở log): `pathb5-red1` (0 do lệnh cuối; 8 đỏ như trên), `pathb5-red2` (101),
    `pathb5-green1` (101: 1 đỏ thư viện, 1 đỏ `rt1_ab`), `pathb5-readlog` (0, đọc log của lượt trước), `pathb5-dbg1` (0 do ống;
    in damage của khung 1, bản in đã bỏ), `pathb5-green2` (0), `pathb5-mut1` (0 do lệnh cuối; 3/3 bị bắt),
    `pathb5-ab-main`, `pathb5-ab-off`, `pathb5-ab-auto` (0), `pathb5-gate1` (0).
  - **Gate.** `pathb5-gate1` (`REMOTE_EXIT=0`, in `GATE_ALL_OK`; cây ở `5b9caad`, trước commit ghi mục này, chỉ khác
    `changes/WP-PATH.md`): fmt `--check`, clippy `--workspace --all-targets --locked -D warnings`, doc `-D warnings`,
    `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture`, boundaries ("Ranh giới kiến trúc: OK"), unittest
    `tools` (282 OK), CODEMAP `--check` (khớp), `check_user_docs` (OK), wasm `cargo check` với `-D warnings`, nối bằng `&&`,
    không lọc qua grep. 37 nhóm test: 1.547 qua (b4 fix1: 1.534, cộng 13 test mới), 0 đỏ, 32 ignored; không dòng `FAILED`,
    không `Traceback`. 31 dòng `panicked`, cùng nơi và cùng số với các vòng trước (`shadow_ref` 19, `gpu::targets` 6,
    `resource::table` 3, `offscreen::retained_tests` 3: test chủ ý gây panic). Dòng "check_user_docs: 1 vi phạm" là ca thử của
    chính công cụ. `SKIPPED-CAPABILITY`: 10 dòng `msaa-scissor-leak` và 1 dòng VRAM của adapter phần mềm. Cargo in "unused
    workspace dependency `macon-engine`" (cảnh báo manifest có từ trước).
  - **Chưa kiểm ở b5:** WARP và GPU thật (CI Windows sẽ chạy; nhánh `Clean` của test clip); `Auto` ở cửa sổ thật và ở headless
    (cùng `set_msaa`, chưa có test riêng); bề mặt `PostMultiplied` ở `Auto`; path tô gradient ở 4 mẫu (golden `path_paint_msaa4_*`
    là tham chiếu CPU, chưa so với GPU ở `X4`); chế độ `X4` của ca nét tự cắt; adapter có `TRANSIENT_ATTACHMENT`; thời gian CPU,
    GPU của `Auto` (không đo); đường P thật (E-D3b) với `Auto`; Off ↔ Off của bộ đếm tạo mới (suy luận ở trên). Không khẳng định
    gì về cách bộ raster làm tròn ngoài bốn vị trí mẫu chuẩn. Các mục "chưa kiểm" của b4 vẫn còn, trừ phần `X4` của path màu đặc.
- 2026-12-18, **b5 fix1: vòng sửa sau review Codex pathb5-r1** ("CẦN SỬA TRƯỚC KHI MERGE", không chặn: 3 "nên sửa" + 1 nhỏ).
  Nhánh `feat/wp-path-b5` từ `ae0a9f5`, chưa push. Mỗi mục kiểm trên mã thật trước khi sửa: **cả bốn đúng**.
  - **Commit.** `6d40878` (test đỏ mục 1, kèm bộ đếm chỉ test `Gpu::layer_flag_copies` và `Gpu::layer_flags_capacity`),
    `cbd856d` (mục 1, mã), `c3a81dc` (mục 1, rustdoc `Msaa`), `ec3af9e` (mục 3), `32f085a` (mục 4, `SDK.md`,
    `RELEASE_NOTES.md`), `6c290a9` và `40358ce` (mục 2, test), `76266b5` (mục 2, `RELEASE_NOTES.md`), `20d56ef` CODEMAP; commit
    ghi mục này.
  - **Mục 1 (đúng): chi phí CPU của `Off`.** Trước b5 `msaa_attachments` thoát ngay khi `samples != MSAA_SAMPLES`; ở b5 `Off`
    vẫn `extend` cờ cho mọi lớp và `frame_plan` luôn `clone()` vector cờ (cấp phát mỗi lần lập kế hoạch khi có lớp). Sửa: `Off`
    trả ngay (chỉ `clear`, không đặt cờ); `Gpu::layer_flags` trả `Vec::new()` khi khung không có attachment (`Off`, khung không
    path hay hạ 1 mẫu ở `Auto`), nên chỉ khung được cấp attachment mới chép cờ. Khung không path ở `Auto` vẫn đặt cờ cho từng lớp
    (cần để biết lớp nào có path; vector dùng lại qua khung). Rustdoc của `Msaa` bỏ câu "giữ nguyên chi phí của `Off`", thay bằng
    phần đã kiểm (ảnh, không attachment, không pipeline 4 mẫu) và việc thêm (một lượt duyệt lớp, thời gian chưa đo).
    Test `layer_flags_cost_nothing_without_attachments` quan sát cấu trúc nội bộ, không đo thời gian: `Off` (list có path và
    viewport, có `R`) giữ `(dung lượng vector cờ, số lần chép) = (0, 0)`; khung không path ở `Auto` không chép; khung có path
    ở `Auto` chép (bộ đếm sống). **Đỏ trước** (`pathb5f1-red1`, cây `6d40878`, `REMOTE_EXIT=101`): `Off, khung 0`, `(8, 1)` thay
    vì `(0, 0)`. Xanh sau sửa (`pathb5f1-ctl1`).
  - **Mục 2 (đúng): bộ đếm I-P1 còn thiếu trong A/B `Auto`.**
    - (a) Đối chứng `Off` ↔ `Off` (`pathb5f1-ctl1`, bản chép ngoài repo với một test thí nghiệm tạm, không commit, trong
      `rt1_ab.rs`; llvmpipe LLVM 15.0.7, home1): năm lượt 82 ca nối tiếp trong một tiến trình, so với lượt `Off` đầu:
      `Off`, `Off`, `Auto`, `Off` tự nhiên đều **0 lệch** ở pass, `buffers_created`, `targets_created` và `gpu_bytes_held`
      (58 ca có bộ vẽ offscreen); tổng 161 texture, 513 buffer; 58 ca ảnh mất khoảng 2,2 s mỗi lượt. Lượt `Off` chèn 1,1 s sau
      `viewports_m15_1x`: `viewports_m15_2x` tạo **15 texture thay vì 14** (đúng số lệch của `pathb5-green1`), `viewports_m16_1x`
      16 thay vì 1, `gpu_bytes_held` lệch ở 2 ca, tổng 177 texture; `buffers_created` và số pass không lệch. Vậy lệch của
      `pathb5-green1` là do đồng hồ thật (ô rảnh hết tuổi sau `T_IDLE`), không do `Auto`; ở lượt này máy rảnh nên không tự lệch.
    - (b) Cố định đồng hồ: test thư viện mới `auto_path_free_counters_equal_off_on_a_virtual_clock` vẽ 39 khung không path
      (hình; gradient, bóng và chữ ở lớp chính và trong viewport; 0, 1, 15, 16, 20 viewport ở 1x, 1,5x, 2x; ba khung rảnh; có và
      không `R`) bằng `render_attempt` (đường của `render`, chỉ khác nguồn thời gian), đồng hồ tiến đúng 600 ms mỗi khung, ở `Off`
      và `Auto`. Mỗi khung: ảnh giống từng byte và bằng nhau ở pass, lượt, byte instance, `buffers_created`, `targets_created`,
      **số submit** (`FrameWork::submits`, không có ở API công khai), đường của `R`, `transient_peak_bytes`, `effects_degraded`,
      `gpu_bytes_held`, số texture viewport giữ, byte `R`; cuối mỗi cặp: 0 pipeline 4 mẫu, không pipeline path, cùng pipeline
      gradient và bóng. Test đòi pool thả ô theo TUỔI ở khung rảnh thứ hai (luật thời gian có chạy). Số đo (`pathb5f1-ctl1`):
      39 khung, 132 texture tạo, 351 buffer, 39 submit, cả hai phía bằng nhau.
    - A/B tích hợp `auto_path_free_frames_equal_off` so lại `buffers_created` (không phụ thuộc đồng hồ: buffer instance tạo mới
      mỗi khung theo byte từng lớp; đối chứng có chèn trễ cũng không lệch). `targets_created` và `gpu_bytes_held` vẫn KHÔNG so ở
      đó (đồng hồ thật, xem (a)); chúng, số submit và pipeline được so ở (b). Mô tả pipeline đầy đủ không có ở API công khai:
      (b) kiểm bằng bộ đếm "pipeline đã tạo" nội bộ.
  - **Mục 3 (đúng): dò vị trí mẫu trước G-1.** `path_cells_match_the_msaa4_reference` và các ca cạnh, ca snap ở `X4` (hàm `x4`)
    nay gọi `require_standard_positions` trên chính device của bộ vẽ trước khi so với tham chiếu 4 mẫu: dùng lại phép dò
    `msaa-positions` của WP-MSAA b0 (`gpu::msaa_probe_tests::sample_positions_on`, tách từ `sample_positions`, không đổi thuật
    toán), in `MEASURED path-msaa-positions`, khác bảng chuẩn thì đỏ với lý do riêng "tiền đề 3.14 không đạt … không so G-1"
    (3.14 ghi "đỏ", nên không dùng `SKIPPED-CAPABILITY`). llvmpipe LLVM 15.0.7: 7 lần dò, cả 7 `standard=yes`. Không khẳng định
    gì về cách bộ raster làm tròn ngoài bốn vị trí mẫu.
  - **Mục 4 (đúng, nhỏ).** `RELEASE_NOTES.md`: "1 mẫu mỗi pixel" gắn với `Msaa::Off` (mặc định). `SDK.md`: biến thể 4 mẫu của
    pipeline cảnh (hình, chữ, chữ màu, ghép) được tạo khi LẦN ĐẦU cấp được attachment cho pass có path (`draw.rs` trả về ở
    `SampleChoice::Single` trước `ensure_scene_pipelines`), không ở khung đầu có path; gradient, path, bóng 4 mẫu tạo ở pass 4 mẫu
    đầu cần chúng. Sửa cùng câu trong rustdoc chỉ test `four_sample_pipelines`.
  - **Đột biến** (`pathb5f1-mut1`, bản chép ngoài repo, từng đột biến áp rồi hoàn trên home1, mỗi đột biến một lệnh `cargo test`
    lọc): M1 `Off` đặt cờ lại (bỏ thoát sớm) ⇒ `layer_flags_cost_nothing_without_attachments` đỏ `(8, 0)`; M2 luôn chép cờ ⇒
    cùng test đỏ `(0, 1)`; M3 (PA-21, `Auto` mọi pass 4 mẫu) ⇒ `auto_path_free_counters_equal_off_on_a_virtual_clock` đỏ ở khung 1
    (`targets_created` 0/1, `transient_peak_bytes`, `gpu_bytes_held`) và test cờ đỏ; M4 `Auto` tạo pipeline 4 mẫu ở `set_msaa` ⇒
    test đồng hồ ảo đỏ ("pipeline 4 mẫu" 4 thay vì 0); M5 giả vị trí mẫu khác bảng chuẩn (đổi chỗ hai mẫu đầu của kết quả dò) ⇒
    `path_cells_match_the_msaa4_reference` và `edge_through_a_standard_sample` đỏ với thông báo tiền đề 3.14. **5/5 bị bắt.**
  - **A/B `rt1_ab` (6.3):** ba cây `git archive` ngoài repo: `origin/main` `608305c` (main hiện tại; so với điểm rẽ `8ae3e0c` chỉ
    đổi test `gpu/lock.rs`), HEAD `20d56ef` ở `Off`, HEAD `20d56ef` vá tạm `rt1_ab_images` và `rt1_ab_short_pool_quota` sang
    `Msaa::Auto` (không commit); một lượt `pathb5f1-ab1` chạy lần lượt ba cây, mỗi cây `MACON_REQUIRE_GPU=1 cargo test -p
    macon-engine --locked --test offscreen -- --ignored --test-threads=1 rt1_ab_images rt1_ab_short_pool_quota && sha256sum`, cả ba
    `2 passed`, `REMOTE_EXIT=0`. **82/82 SHA-256 giống main ở `Off` và ở `Auto`** (`diff` rỗng hai lần). Bộ đếm: trong nhánh,
    `auto_path_free_frames_equal_off` so 82/82 `Auto` ↔ `Off` gồm `buffers_created`; I-P1 đủ ở (b) trên đồng hồ ảo.
  - **API công khai:** `git diff ae0a9f5..HEAD -- crates` không có dòng `pub` nào thêm hay bỏ (trừ `pub(crate)`/`pub(super)`;
    thêm chỉ trong `cfg(test)`). Không đổi Cargo, deny, `rust-toolchain.toml`, `.github`, golden.
  - **Lượt remote-check** (`REMOTE_EXIT` đọc ở log): `pathb5f1-red1` (101, đỏ đúng lý do), `pathb5f1-ctl1` (0; 25 test
    thư viện `path_msaa_tests`/`msaa_probe_tests` qua, 4 test `rt1_ab::` qua kể cả thí nghiệm), `pathb5f1-mut1` (0 do lệnh cuối;
    5/5 bị bắt), `pathb5f1-ab1` (0), `pathb5f1-gate1` (0).
  - **Gate.** `pathb5f1-gate1` (`REMOTE_EXIT=0`, in `GATE_ALL_OK`; cây ở `20d56ef`, trước commit ghi mục này, chỉ khác
    `changes/WP-PATH.md`): fmt `--check`, clippy `--workspace --all-targets --locked -D warnings`, doc `-D warnings`,
    `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture`, boundaries ("Ranh giới kiến trúc: OK"), unittest
    `tools` (282 OK), CODEMAP `--check` (khớp), `check_user_docs` (OK), wasm `cargo check` với `-D warnings`, nối bằng `&&`,
    không lọc qua grep. 37 nhóm test: 1.549 qua (b5: 1.547, cộng 2 test mới), 0 đỏ, 32 ignored; không dòng `FAILED`, không
    `Traceback`. 31 dòng `panicked`, cùng nơi và cùng số với b5 (test chủ ý gây panic). `error[E0639]` trong log là doctest
    `compile_fail` (qua). Dòng "check_user_docs: 1 vi phạm" là ca thử của chính công cụ. `SKIPPED-CAPABILITY`: 10 dòng
    `msaa-scissor-leak` và 1 dòng VRAM của adapter phần mềm. Cargo in "unused workspace dependency `macon-engine`" (cảnh báo
    manifest có từ trước). Unittest `tools` chạy trên máy dev Windows có 1 lỗi mã hoá console (`test_cli_help_…`, qua với
    `PYTHONUTF8=1`), không phải cổng.
  - **Chưa kiểm ở b5 fix1:** thời gian CPU của `Off` và `Auto` (mục 1 chỉ chứng minh bằng cấu trúc: không đặt, không chép cờ;
    không đo thời gian); đối chứng (a) chạy một lần trên một máy rảnh, không đo được tần suất lệch tự nhiên khi máy tải; test
    đồng hồ ảo dùng bộ cảnh riêng giống bố cục `rt1_ab`, không phải chính 82 ca (82 ca dùng `render` với đồng hồ thật, API công
    khai không cho tiêm đồng hồ); phép dò vị trí mẫu trên WARP và GPU thật (CI Windows sẽ chạy). Các mục "chưa kiểm" của b5 vẫn
    còn.
- 2026-12-18, **b5 fix2: vòng sửa sau review Codex pathb5-r2** ("CẦN SỬA TRƯỚC KHI MERGE", không chặn: 4 "nên sửa" + 1 nhỏ).
  Nhánh `feat/wp-path-b5` từ `b8e2056`, chưa push. Mỗi mục kiểm trên mã thật trước khi sửa: **cả năm đúng** (mục 1 với giới hạn
  ghi dưới).
  - **Commit.** `e81bbc2` (test đỏ mục 1, kèm móc chỉ test `Gpu::attachment_fault`), `dd9783d` (test đỏ mục 2: tách phép so
    thành `golden_cpu::standard_positions_match`, vẫn so theo chỉ số), `18da44f` (mục 3, ca khoá hành vi), `3f3fff1` (mục 1,
    mã và `SDK.md`), `aea237a` (mục 2), `31ecc7d` (mục 5), `4dfb556` CODEMAP; commit ghi mục này.
  - **Mục 1 (đúng): pipeline 4 mẫu trước khi cấp attachment.** `msaa_attachments` gọi `ensure_scene_pipelines` sau
    `grant_attachments` nhưng TRƯỚC vòng `targets.acquire`; nhánh `Err` của vòng trả `(Vec::new(), 1)` sau khi đã tạo bốn biến
    thể 4 mẫu. Giới hạn: nhánh thiếu ngân sách (`SampleChoice::Single`) đã trả về trước lời gọi đó nên không bị; nhánh `Err`
    (`TooLarge`) không xảy ra với cảnh thật (phép chọn đã cộng byte của mọi mô tả), nên lỗi chỉ ở thứ tự mã. Sửa: tạo pipeline
    SAU khi cấp được cả nhóm. Test `failed_attachment_creates_no_four_sample_pipeline` tiêm `TooLarge` qua trường chỉ test
    `Gpu::attachment_fault` (hàm `acquire_attachment`, dùng một lần) ở attachment duy nhất (`path_scene`) và ở attachment thứ hai
    của nhóm hai cỡ (path ở lớp chính và trong viewport A, attachment đầu đã cấp): mọi pass 1 mẫu, ảnh giống `Off` từng byte,
    `effects_degraded` (1, 1), 0 pipeline 4 mẫu; khung sau không lỗi vẽ 4 mẫu và tạo chúng. `pathb5f2-red1`: đỏ `left: 4,
    right: 0` ("pipeline 4 mẫu khi không cấp được attachment"). `auto_short_budget_draws_paths_aliased_and_counts_once` thêm
    khẳng định 0 pipeline 4 mẫu ở ca thiếu một byte (xanh cả trước sửa, như phân tích trên). `SDK.md`: "sau khi đã cấp được mọi
    attachment của khung"; rustdoc của `msaa_attachments` và `set_msaa` sửa cùng ý.
  - **Mục 2 (đúng): so vị trí mẫu theo tập.** Oracle G-1 không phụ thuộc chỉ số mẫu: `path_ref::resolve` lấy trung bình đều
    các mẫu của pixel, màu nguồn tính theo pixel, mẫu không chắc và mẫu gần cạnh gộp theo pixel (`any`), số lần trộn cũng vậy;
    phép so cạnh của WP-MSAA (`edges_match_the_cpu_reference_at_four_samples`) vẽ với mặt nạ `!0` và tham chiếu chỉ đếm số
    mẫu phủ. Sửa: `golden_cpu::standard_positions_match` so hai mảng sau khi sắp xếp; `require_standard_positions` và hai chỗ
    của `msaa_probe_tests` dùng nó, log vẫn in vị trí theo thứ tự gốc. Test đơn vị thuần
    `standard_positions_match_ignores_sample_indices`: hoán chỉ số và đảo thứ tự thì khớp; dời một toạ độ một đơn vị (8 ca)
    hay lặp một vị trí thì không. `pathb5f2-red1`: đỏ ở ca hoán chỉ số trước sửa.
  - **Mục 3 (đúng): ngân sách cho cả nhóm attachment.** Hai ca cũ không phân biệt xin theo nhóm với xin từng attachment. Ca mới
    `auto_short_budget_lowers_the_whole_attachment_group` (`layered(true, true)`: attachment 160 × 96 và 12 × 12): trần đo từ
    nhật ký nhận chỗ (`admit_log`, tổng GPU lúc cấp attachment thứ hai) của một bộ vẽ không trần, `pathb5f2-red1` in 4.580.328 B
    (attachment 245.760 + 2.304 B). Trần đúng bằng tổng: hai pass có path vẽ 4 mẫu, giữ hai attachment. Thiếu 1 byte: mỗi
    attachment riêng lẻ vẫn vừa (test khẳng định số học), nhưng mọi pass `[1, 1, 1, 1]` trong hai khung, ảnh giống `Off` từng
    byte, `effects_degraded` (1, khung), không giữ attachment, 0 pipeline 4 mẫu. **Ca khoá hành vi, không phải đỏ → xanh:**
    xanh ngay ở `pathb5f2-red1` vì mã đã xin theo nhóm.
  - **Mục 4 (đúng): đối chứng bộ đếm 82 ca với `main`.** Đã làm (rẻ: `rt1_ab.rs` của `main` giống nhánh ở 82 ca). Ba cây
    `git archive` ngoài repo: `origin/main` `4874ca1`, HEAD `31ecc7d` ở `Off`, HEAD `31ecc7d` vá `rt1_ab_images` và
    `rt1_ab_short_pool_quota` sang `Msaa::Auto`. Cả ba cây cùng một bản vá tạm (không commit): mỗi ca ghi thêm mọi trường của
    `FrameStats` trừ trường thời gian (`*_ns`, `gpu`): pass, lượt, primitive, `instance_bytes`, `bytes_uploaded`,
    `buffers_created`, `targets_created`, `transient_peak_bytes`, `effects_skipped`, `effects_degraded`, damage, đường và lý
    do của `R`, byte `R`, …; 58 ca `OffscreenRenderer` ghi thêm `ResourceStats` (gồm `Diagnostics`, `gpu_bytes_held`). Một lượt
    `pathb5f2-ab1` chạy lần lượt `main`, `off`, `auto`, rồi `main` lần hai, mỗi cây `MACON_REQUIRE_GPU=1 cargo test -p
    macon-engine --locked --test offscreen -- --ignored --test-threads=1 rt1_ab_images rt1_ab_short_pool_quota`, bốn lần `2
    passed`, dòng `Compiling` nêu đúng thư mục từng cây, `REMOTE_EXIT=0`. Kết quả: **82/82 SHA-256 giống main ở `Off` và ở
    `Auto`; 82/82 dòng `FrameStats` và 58/58 dòng `ResourceStats` giống main từng ký tự ở `Off` và ở `Auto`**; `main` lần hai
    cũng giống (lượt này không thấy lệch do đồng hồ). Tổng 82 ca: 416 pass, 778 lượt, 164.064 byte instance, 513 buffer, 161
    texture tạo, 0 hạ mẫu. Giới hạn: 58 ca `render` dùng đồng hồ thật, nên `targets_created` và `gpu_bytes_held` giống nhau ở đây
    là kết quả của một lượt trên máy rảnh, không phải bảo đảm tất định (đối chứng (a) của fix1); 24 khung headless dùng đồng hồ
    ảo. Số submit và bộ đếm pipeline không có ở API công khai, nên KHÔNG so với `main`; chúng chỉ được so `Off` ↔ `Auto` trong
    nhánh, trên đồng hồ ảo (`auto_path_free_counters_equal_off_on_a_virtual_clock`). Câu "82/82 SHA-256" của mục fix1 chỉ là
    ảnh; phần bộ đếm so với `main` có từ mục này.
  - **Mục 5 (đúng, nhỏ).** Mã sản phẩm không đặt hay kiểm vị trí mẫu; việc dò chỉ ở test. Rustdoc `PathPrimitive`: vị trí của
    bốn mẫu do adapter quyết định. `SDK.md`: kết quả so ảnh với tham chiếu CPU chỉ áp cho adapter mà phép dò của test cho đúng
    tập bốn vị trí chuẩn (llvmpipe đã kiểm); adapter khác vẫn vẽ 4 mẫu, chỉ mép khác đôi chút.
  - **Đột biến** (`pathb5f2-mut1`, bản chép ngoài repo, từng đột biến áp rồi hoàn trên home1): đối chứng không đột biến: 28 test
    `path_msaa_tests`/`standard_positions_match`/`msaa_probe_tests` qua (2 ignored); M1 đưa `ensure_scene_pipelines` về trước
    vòng cấp ⇒ `failed_attachment_creates_no_four_sample_pipeline` đỏ `left: 4, right: 0`; M2 so vị trí theo chỉ số ⇒
    `standard_positions_match_ignores_sample_indices` đỏ; M3 xin chỗ cho từng attachment riêng lẻ ⇒
    `auto_short_budget_lowers_the_whole_attachment_group` đỏ ở ca thiếu một byte (`[4, 1, 1, 4]` thay vì `[1, 1, 1, 1]`).
    **3/3 bị bắt.**
  - **API công khai:** `git diff b8e2056..HEAD -- crates` chỉ thêm hai dòng `pub(crate)`, đều chỉ test (`Gpu::attachment_fault`
    trong `cfg(test)`, `golden_cpu::standard_positions_match` trong module `cfg(test)`). Không đổi Cargo, deny,
    `rust-toolchain.toml`, `.github`, golden.
  - **Lượt remote-check** (`REMOTE_EXIT` đọc ở log): `pathb5f2-red1` (101, đỏ đúng lý do ở mục 1 và 2; ca mục 3 và ca ngân sách
    cũ xanh), `pathb5f2-mut1` (0 do lệnh cuối; đối chứng qua, 3/3 bị bắt), `pathb5f2-ab1` (0), `pathb5f2-gate1` (0).
  - **Gate.** `pathb5f2-gate1` (`REMOTE_EXIT=0`, in `GATE_ALL_OK`; cây ở `4dfb556`, trước commit ghi mục này, chỉ khác
    `changes/WP-PATH.md`): fmt `--check`, clippy `--workspace --all-targets --locked -D warnings`, doc `-D warnings`,
    `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture`, boundaries ("Ranh giới kiến trúc: OK"), unittest
    `tools` (282 OK), CODEMAP `--check` (khớp), `check_user_docs` (OK), wasm `cargo check` với `-D warnings`, nối bằng `&&`,
    không lọc qua grep. 37 nhóm test: 1.552 qua (b5 fix1: 1.549, cộng 3 test mới), 0 đỏ, 32 ignored; không dòng `FAILED`, không
    `Traceback`. 31 dòng `panicked`, cùng số với fix1 (test chủ ý gây panic). 17 dòng `error[E…]` (E0004, E0599, E0639) là
    doctest `compile_fail` (qua). Dòng "check_user_docs: 1 vi phạm" là ca thử của chính công cụ. `SKIPPED-CAPABILITY`: 11 dòng,
    như fix1. Phép dò vị trí mẫu: 8 dòng `standard=yes`, không dòng `standard=no`.
  - **Chưa kiểm ở b5 fix2:** nhánh `TooLarge` thật của `acquire` (chỉ qua lỗi tiêm); adapter đánh số vị trí mẫu khác thứ tự
    chuẩn (chưa gặp, phép so theo tập chỉ kiểm bằng test đơn vị); tần suất lệch `targets_created`/`gpu_bytes_held` do đồng hồ
    thật khi so với `main` lúc máy tải (một lượt, máy rảnh); số submit và pipeline so với `main`. Các mục "chưa kiểm" của b5 và
    b5 fix1 vẫn còn.
- 2026-12-18, **b5 fix3: vòng sửa sau review Codex pathb5-r3** ("CẦN SỬA TRƯỚC KHI MERGE", không chặn: 3 "nên sửa" + 1 nhỏ).
  Nhánh `feat/wp-path-b5` từ `ccf3e27`, chưa push. Mỗi mục kiểm trên mã thật trước khi sửa: **cả bốn đúng**. Mục 1 là lần thứ
  ba review nêu cùng loại ("đối chứng với `main` theo 6.3/I-P1 chưa đủ": r1 mục 2, r2 mục 4, r3 mục 1), nên vòng này không vá
  thêm từng bộ đếm mà lập **bảng đối chứng đầy đủ** (dưới), mỗi đại lượng của 6.3, I-P1 và hàng "Khung không path" của mục 7
  một dòng.
  - **Commit.** `8c1af77` (test đỏ mục 3: tách hàm quyết định `clip_outcomes`, vẫn theo quy tắc cũ), `e5f8436` (test đỏ mục
    4), `eda61db` (mục 2, ca khoá hành vi), `0e0208b` (mục 3), `ca7dfe4` (mục 4), `5951710` (mục 2, tài liệu), `c350c2f`
    (mục 4: hàm phụ `every_pass_requests` riêng trong `draw.rs`, không thêm dòng `pub` nào), `c455996` CODEMAP, `227564d`
    (`RELEASE_NOTES.md`: số submit không phụ thuộc đồng hồ, theo số đo của mục 1); commit ghi mục này.
  - **Mục 1 (đúng, loại lặp lần ba): bảng đối chứng với `main`.** Văn bản yêu cầu (đọc nguyên văn): 6.3 "SHA-256 từng ảnh:
    82/82 giống … ở b5 (cả `Off` và `Auto`) … Kèm so số pass, lượt, `instance_bytes`, `buffers_created`, submit,
    `targets_created`, byte giữ, và bộ đếm "pipeline đã tạo" (không pipeline path nào)"; I-P1 "ảnh, mô tả pipeline (không
    pipeline path nào được tạo), số pass, số submit, số lượt, `instance_bytes`, `buffers_created`, `targets_created`, byte
    giữ: giống hệt `main`, ở `Off` và ở `Auto`"; mục 7 hàng "Khung không path: ảnh, bộ đếm" (trỏ về 6.3/I-P1), "Khung không
    path: CPU `render` p50" (ghi b9), "Số draw call", "Số pass", "Bộ nhớ MSAA". Cộng các đại lượng PM liệt kê thêm (mọi trường
    `FrameStats`, mọi trường `ResourceStats`, buffer/texture tạo mới, `render_path`).
    - *Cách đo (lượt `pathb5f3-ab2`, `REMOTE_EXIT=0`).* Ba cây `git archive` ngoài repo: `origin/main` `4874ca1` (main hiện
      tại sau `git fetch`), HEAD `c455996` ở `Off`, HEAD `c455996` ở `Auto` (mã như `227564d`). Cả ba cây nhận CÙNG một bản vá
      đo tạm (không commit; `patch_ab.py`, áp trên home1): (a) mô-đun `ab_probe` mới bọc mọi lời gọi wgpu của engine có
      receiver `device`/`queue` (tạo pipeline, shader, layout, bind group, buffer, buffer có dữ liệu, texture, sampler, query
      set; `submit`, `write_texture`) và ghi một dòng mỗi lời gọi, theo thứ tự, với mô tả đầy đủ (pipeline: nhãn, số mẫu, mặt
      nạ, primitive, depth, entry point, layout đỉnh, mọi color target gồm blend; buffer có dữ liệu: độ dài, usage, FNV-64 của
      nội dung; texture: cỡ, số mẫu, định dạng, usage; `write_texture`: vùng, độ dài, FNV-64); phép đổi tên chạm đúng 81 chỗ
      gọi ở CẢ HAI cây, phần còn sót chỉ là `create_texture` của chính engine (không phải wgpu); (b) đồng hồ `tick` theo biến
      môi trường: mọi `Instant::now` của `src/` (trừ `time.rs`, `gpu/lock.rs`) thành `ab_probe::now`, ở chế độ `tick` chỉ tiến
      600 ms sau mỗi ca `render` (ô rảnh hết tuổi `T_IDLE` = 1 s sau hai ca, như đồng hồ ảo của fix1); 109 chỗ ở `main`, 110 ở
      nhánh (chỗ thêm nằm trong `path_msaa_tests.rs`, chỉ test, không biên dịch trong lượt này); (c) `rt1_ab.rs` ghi mỗi ca:
      ảnh hoặc lỗi, mọi trường `FrameStats` trừ thời gian (như fix2), `ResourceStats` (gồm `Diagnostics`) của CẢ 82 ca (58 ca
      `render` và 24 khung headless, đọc ở sự kiện hẹn giờ sau khung), và vết wgpu của ca (headless: vết của từng khung). Mỗi
      cây chạy `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen -- --ignored --test-threads=1
      rt1_ab_images rt1_ab_short_pool_quota`, thứ tự `main`, `off`, `auto`, `main` lần hai, trước ở đồng hồ thật rồi ở đồng
      hồ `tick`: tám lượt `2 passed`, `Compiling` nêu đúng thư mục từng cây. So bằng `diff` từng ký tự. Một dòng tổng hợp mỗi
      ca (`sum2.py`, lượt `pathb5f3-sum2`, `REMOTE_EXIT=0`) cũng giống ở mọi cặp. Lượt hỏng trước đó: `pathb5f3-ab1`
      (`REMOTE_EXIT=8`: bản vá đo không biên dịch, `submit` của wgpu 31 trả `Option` và một mô-đun lồng thiếu import; không
      có số), `pathb5f3-sum1` (7: thiếu tệp tổng hợp).
    - *Đồng hồ.* Ở `main`, đồng hồ thật và đồng hồ `tick` cho cùng ảnh, cùng số submit, pipeline, buffer, nhưng khác
      `targets_created` ở 11 ca (`viewports_m15/m16/m20` mọi scale, `retained_m20_*_first`) và khác `ResourceStats` (byte giữ,
      số texture viewport), vết có thêm texture và bind group `viewport`: chúng theo đồng hồ (ô rảnh hết tuổi). Vì vậy hai đại
      lượng đó được so CẢ HAI cách: đồng hồ thật (một lượt mỗi cây, máy rảnh, như fix2; không phải bảo đảm) và đồng hồ `tick`
      (tất định theo cấu tạo, và có hết tuổi thật). 24 khung headless dùng đồng hồ ảo của headless ở cả hai chế độ.

    | Đại lượng (nguồn) | Cách so với `main` | `Off` | `Auto` | Ghi chú |
    |---|---|---|---|---|
    | Ảnh, SHA-256 (6.3, I-P1) | `sha256sum` 82 tệp | 82/82 thật, 82/82 `tick` | 82/82, 82/82 | `main` lần hai giống |
    | Số pass (6.3, I-P1, mục 7 "Số pass") | dòng `FrameStats` | 82/82, 82/82 | 82/82, 82/82 | tổng 416 |
    | Số lượt (6.3, I-P1, mục 7 "Số draw call") | `FrameStats::batches` | 82/82, 82/82 | 82/82, 82/82 | tổng 778 |
    | `instance_bytes` (6.3, I-P1) | `FrameStats` và vết (độ dài + FNV-64 nội dung từng buffer instance) | 82/82, 82/82 | 82/82, 82/82 | 164.064 B, 513 buffer |
    | `buffers_created` (6.3, I-P1) | `FrameStats`, `ResourceStats`, vết | 82/82, 82/82 | 82/82, 82/82 | 513 instance; thêm 89 buffer khác (đọc về, timestamp), 9.594.496 B |
    | Số submit (6.3, I-P1) | vết (`submit`, số command buffer) | 82/82, 82/82 | 82/82, 82/82 | 82 submit, mỗi ca 1, 1 command buffer; không phụ thuộc đồng hồ |
    | `targets_created` (6.3, I-P1) | `FrameStats` | 82/82, 82/82 | 82/82, 82/82 | tổng 161 (thật), 261 (`tick`); phụ thuộc đồng hồ |
    | Byte giữ (6.3, I-P1) | `ResourceStats::gpu_bytes_held`, 82 ca | 82/82, 82/82 | 82/82, 82/82 | phụ thuộc đồng hồ |
    | Pipeline đã tạo, mô tả pipeline (6.3, I-P1) | vết: mô tả đầy đủ từng pipeline, theo thứ tự | 82/82, 82/82 | 82/82, 82/82 | 18 pipeline: `rect`, `text`, `text color`, `viewport blit` ở 1 mẫu cho mỗi bộ vẽ (4 bộ vẽ), `paint rect` và `shadow` ở 1 mẫu (ca `paint_1x`); **0 pipeline `path`, 0 pipeline 4 mẫu**; 18 shader, 18 pipeline layout, 9 bind group layout |
    | Texture tạo mới (PM) | vết (cỡ, số mẫu, định dạng, usage) | 82/82, 82/82 | 82/82, 82/82 | 247 (thật), 347 (`tick`); 0 texture nhiều mẫu (không attachment) |
    | Bind group, sampler, query set, `write_texture` (PM: "tạo mới") | vết | 82/82, 82/82 | 82/82, 82/82 | 173/273 bind group, 8 sampler, 4 query set, 1.351 `write_texture` (6.498.090 B, FNV-64 từng lần) |
    | Mọi trường `FrameStats` trừ thời gian (PM) | dòng `FrameStats` | 82/82, 82/82 | 82/82, 82/82 | gồm `render_path`, `direct_reason`, `effects_degraded` (0), `transient_peak_bytes`, damage, `R` |
    | Mọi trường `ResourceStats` gồm `Diagnostics` (PM) | `{:?}` của `ResourceStats` | 82/82, 82/82 | 82/82, 82/82 | fix2 chỉ có 58 ca; nay đủ 82 |
    | Bộ nhớ MSAA (mục 7) | `transient_peak_bytes`, texture nhiều mẫu trong vết | 82/82, 82/82 | 82/82, 82/82 | khung không path: 0 attachment |
    | Trường thời gian `*_ns`, `GpuTimings` | không so | — | — | thời gian, không tất định; không thuộc I-P1 |
    | CPU `render` p50 (mục 7) | không đo ở vòng này | — | — | theo mục 7 là ABBA của b9 (có một lượt `Auto`); chưa đo |

    "82/82, 82/82" là đồng hồ thật, đồng hồ `tick`. Giới hạn: vết chỉ gồm lời gọi wgpu của engine qua `device`/`queue`
    (không gồm `create_view`, lệnh trong render pass như `set_pipeline`, `draw`, hay cấp phát bên trong wgpu); số lượt vẽ dựa
    vào `FrameStats::batches`. Đồng hồ thật: một lượt mỗi cây trên máy rảnh. Bản vá đo không nằm trong repo; kit để lại ngoài
    repo trên máy dev (`patch_ab.py`, `ab_probe.rs`, `run.sh`, `sum2.py`).
  - **Mục 2 (đúng): pipeline 4 mẫu so với lỗi GPU bất đồng bộ.** Kiểm trên mã: `msaa_attachments` gọi
    `ensure_scene_pipelines` ngay khi mọi `acquire_attachment` trả `Ok` (pool nhận, `create_texture` đã trả về), trước khi
    encode; lỗi cấp phát thật của GPU chỉ đọc được ở error scope của lần thử (`offscreen.rs`: `pop` sau `end_attempt`), rồi
    `finish_attachments(scope_error)` thả attachment rảnh và đặt `AttachmentRetry`. Vậy khi GPU báo lỗi bất đồng bộ, pipeline 4
    mẫu đã có. Đây là hành vi hiện tại và **giữ lại**: pipeline không gắn với texture attachment nào, khung lỗi đã vẽ xong
    (offscreen trả `Err(Budget)` khi lỗi thật), các khung chờ vẽ 1 mẫu rồi lần thử lại dùng lại chính các pipeline đó; muốn 0
    pipeline sau lỗi scope thì phải tạo pipeline sau khi GPU xác nhận, tức là sau khi khung đã encode, không làm được mà không
    trì hoãn 4 mẫu sang khung sau. Test mới `async_attachment_error_keeps_the_four_sample_pipelines` (ca khoá hành vi, xanh ngay
    ở `pathb5f3-red1`) tiêm lỗi qua móc có sẵn `OffscreenRenderer::force_scope_error` (chỉ bật cờ lỗi của scope, ảnh vẫn trả):
    khung lỗi vẽ 4 mẫu, không đếm hạ mẫu, số loại pipeline 4 mẫu bằng bộ vẽ không lỗi, attachment bị thả;
    `RETRY_AFTER_FRAMES` khung sau 1 mẫu, giống `Off` từng byte, `effects_degraded` (1, i), không tạo target, cùng số pipeline;
    khung thử lại 4 mẫu, cùng số pipeline. Phân công: `failed_attachment_creates_no_four_sample_pipeline` khoá nhánh lỗi ĐỒNG
    BỘ (không pipeline nào), `auto_short_budget_*` khoá nhánh thiếu chỗ, test mới khoá nhánh lỗi BẤT ĐỒNG BỘ. Tài liệu: `SDK.md`
    nói "cấp được" là cấp đồng bộ, GPU chưa xác nhận, và pipeline đã tạo được giữ khi GPU báo lỗi sau đó; rustdoc
    `msaa_attachments`, `set_msaa`, `finish_attachments` và chú thích tại lời gọi nói cùng ý.
    **Đổi ở #493:** khung lỗi nay BỎ pipeline 4 mẫu (chính lần tạo pipeline có thể là chỗ lỗi, và wgpu không cho hỏi); lần
    thử lại tạo lại. Test đổi tên thành `async_attachment_error_drops_the_four_sample_pipelines`.
  - **Mục 3 (đúng): mỗi lượt clip theo phép dò của chính nó.** `path_clips_at_four_samples` lấy adapter, verdict và số dò của
    `runs[0]` rồi đòi mọi lượt cùng verdict. Sửa: hàm thuần `judge_clip_run`/`clip_outcomes` xét từng lượt theo verdict của
    chính device đã vẽ nó; mỗi lượt in một dòng `MEASURED path-msaa-clip` với adapter và số dò của chính nó; lượt `Clean` in
    `PASS`, các lượt `KnownLeak` gộp trong ĐÚNG MỘT dòng `SKIPPED-CAPABILITY: msaa-scissor-leak` nêu từng lượt (adapter, số dò),
    để số dòng của CI không đổi. Test thuần `clip_runs_are_judged_by_their_own_probe`: hai lượt khác verdict (sạch/lọt, cả hai
    thứ tự) đều đạt; lượt sai (sạch mà lọt, lọt mà không lọt đúng kiểu, `Other`) trả lỗi nêu đúng cấu hình và adapter của lượt
    đó. **Đỏ trước** (`pathb5f3-red1`, `REMOTE_EXIT=101`): `left: Err("Auto: cùng adapter, cùng kết quả dò")`, `right:
    Ok([Exact, KnownLeak])`. Chưa gặp hai lượt chọn hai adapter khác nhau trên máy thật.
  - **Mục 4 (đúng, nhỏ; đã làm).** `X4` xin 4 mẫu cho mọi pass nhưng vẫn đặt cờ từng lớp và chép cờ ở khung có attachment.
    Sửa: `every_pass_requests(msaa)` (= `requested_samples(msaa, false) > 1`, riêng trong `draw.rs`); `X4` không đặt cờ, mọi cỡ
    pass cần attachment, `layer_flags` trả rỗng và closure gắn attachment của `frame_plan` nhận mọi lớp. `Auto` không đổi. Test
    `layer_flags_cost_nothing_without_attachments` thêm `X4` (khung có path và không path): `[4, 4, 4, 4]`, (dung lượng cờ,
    số lần chép) = (0, 0). **Đỏ trước** (`pathb5f3-red1`): `(8, 1)` thay vì `(0, 0)`. A/B 82/82 ở mục 1 chạy trên mã đã sửa.
  - **Đột biến** (`pathb5f3-mut1`, bản chép ngoài repo của `5951710`, từng đột biến áp rồi hoàn trên home1; `REMOTE_EXIT=0` là
    mã của lệnh cuối). Đối chứng không đột biến: 82 test thư viện khớp `msaa` qua (2 ignored). M1 dùng verdict của `runs[0]`
    cho mọi lượt ⇒ `clip_runs_are_judged_by_their_own_probe` đỏ (`Err("Auto trên \"B\": dò sạch …")`); M2 `layer_flags` chép
    cờ ở `X4` ⇒ test cờ đỏ `(0, 1)`; M3 `X4` đặt cờ lại ⇒ `(8, 0)`; M4 bỏ `every` ở `frame_plan` ⇒ 9 test đỏ (`X4` vẽ `[1]`
    thay vì `[4]`); M5 `AttachmentRetry::end_attempt` bỏ qua lỗi scope ⇒ `async_attachment_error_keeps_the_four_sample_pipelines`
    đỏ ở "attachment lỗi phải bị thả". **5/5 bị bắt.** Lượt này chạy trước `c350c2f` (chỉ chuyển hàm phụ, không đổi logic).
  - **API công khai:** `git diff ccf3e27..HEAD -- crates` không thêm hay bỏ dòng `pub` nào (kể cả `pub(crate)`). Không đổi
    Cargo, deny, `rust-toolchain.toml`, `.github`, golden.
  - **Lượt remote-check** (`REMOTE_EXIT` đọc ở log): `pathb5f3-red1` (101: 2 đỏ đúng lý do, 14 qua gồm test mục 2),
    `pathb5f3-mut1` (0 do lệnh cuối; đối chứng qua, 5/5 bị bắt), `pathb5f3-ab1` (8, kit hỏng, không số), `pathb5f3-ab2` (0),
    `pathb5f3-sum1` (7, kit), `pathb5f3-sum2` (0), `pathb5f3-gate1` (0).
  - **Gate.** `pathb5f3-gate1` (`REMOTE_EXIT=0`, in `GATE_ALL_OK`; cây ở `227564d`, trước commit ghi mục này, chỉ khác
    `changes/WP-PATH.md`): fmt `--check`, clippy `--workspace --all-targets --locked -D warnings`, doc `-D warnings`,
    `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture`, boundaries ("Ranh giới kiến trúc: OK"), unittest
    `tools` (282 OK), CODEMAP `--check` (khớp), `check_user_docs` (OK), wasm `cargo check` với `-D warnings`, nối bằng `&&`,
    không lọc qua grep. 37 nhóm test: 1.554 qua (b5 fix2: 1.552, cộng 2 test mới), 0 đỏ, 32 ignored; không dòng `FAILED`,
    không `Traceback`. 31 dòng `panicked`, cùng số với fix2 (test chủ ý gây panic). 17 dòng `error[E…]` (E0004, E0599, E0639)
    là doctest `compile_fail` (qua). Dòng "check_user_docs: 1 vi phạm" là ca thử của chính công cụ. `SKIPPED-CAPABILITY`: 11
    dòng như fix2; dòng của `path_clips_at_four_samples` nay nêu hai lượt (`X4`, `Auto`), mỗi lượt với adapter và số dò của
    chính nó (llvmpipe LLVM 15.0.7, `KnownLeak` ở cả hai). Phép dò vị trí mẫu: 8 dòng `standard=yes`, không dòng
    `standard=no`.
  - **Chưa kiểm ở b5 fix3:** lỗi GPU bất đồng bộ THẬT của attachment (chỉ qua cờ tiêm; pipeline tạo trong một scope lỗi có
    hợp lệ không là vấn đề chung của mọi pipeline tạo lười, chưa kiểm); hai lượt clip trên hai adapter khác nhau (chỉ test
    thuần); đồng hồ thật khi máy tải (một lượt mỗi cây); thời gian CPU của `Off`/`Auto` (b9). Các mục "chưa kiểm" của b5, b5
    fix1 và b5 fix2 vẫn còn, trừ "số submit và pipeline so với `main`" của fix2 (nay đã so, mục 1).
- 2026-12-18, **b5 fix4: vòng cuối sau review Codex pathb5-r4** ("CẦN SỬA TRƯỚC KHI MERGE", không chặn: 3 "nên sửa" + 2
  nhỏ; toàn mức tài liệu, test, hợp đồng). Nhánh `feat/wp-path-b5` từ `1a39cd8`, chưa push. Mỗi mục kiểm trên mã thật trước
  khi sửa: **cả năm đúng**; không mục nào là lỗi hành vi. Mã sản phẩm chỉ đổi comment và rustdoc (`git diff 1a39cd8..HEAD`
  của các tệp không phải test chỉ có dòng `//`), nên **không chạy lại A/B `rt1_ab`**: số 82/82 của b5 fix3 vẫn áp cho mã này.
  - **Commit.** `2269d01` (test mục 1), `2c5fb34` (mục 1: điều kiện của I-P1, `SDK.md` "Giữ qua khung"), `d3f241c` (mục 2),
    `f2823b9` (mục 4), `fee6abd` (mục 5), `56f739f` CODEMAP; commit ghi mục này.
  - **Mục 1 (đúng về hợp đồng; không có rò rỉ).** Kiểm trên mã: khi `sizes.is_empty()`, `msaa_attachments` trả 1 mẫu mà không
    đụng pool, nên attachment của khung 4 mẫu trước ở lại như ô rảnh và `gpu_bytes_held` (cộng `targets.bytes()`) tính nó.
    Ô đó đi qua cùng thang thả ô rảnh với texture viewport: `PoolBook::end_frame` → `age_idle` (`idle > N_IDLE` = 2 hoặc tuổi
    `≥ T_IDLE` = 1 s), và `fit_to_quota` ở điểm kiểm ngoài khung (tuổi). Test mới
    `auto_attachments_after_a_path_frame_age_out_like_off` (`Off` và `Auto`, có `R`, `render_attempt` với đồng hồ ảo): một khung
    có path (viewport A và lớp chính, `[4, 1, 1, 4]`) rồi bốn khung không path. Bước 600 ms: sau khung có path và sau khung
    không path thứ nhất, pool còn attachment cỡ A và cỡ đích, `gpu_bytes_held` của `Auto` = `Off` + byte hai attachment đúng
    từng byte; từ cuối khung không path thứ hai (tuổi 1,2 s), không còn attachment, `gpu_bytes_held` bằng `Off`. Đồng hồ
    đứng yên: thả ở cuối khung không path thứ ba (luật số khung). Mọi khung: texture viewport, byte `R` bằng `Off`, không hạ
    mẫu; mọi khung không path: ảnh giống `Off` từng byte. Test **xanh ngay** (`pathb5f4-t1`): thang thả của `Auto` đưa byte
    giữ về bằng `Off`, không có lỗi để sửa; đây là ca khoá hành vi. I-P1 (mục 4) thêm câu điều kiện, nguyên văn: "*Điều kiện
    (b5 fix4):* ở `Auto`, I-P1 áp dụng cho chuỗi khung chưa từng có khung vẽ 4 mẫu. Sau một khung 4 mẫu, attachment của nó ở
    lại pool như ô rảnh, nên byte giữ cao hơn `Off` đúng bằng byte các attachment đó; chúng được thả theo thang thả ô rảnh
    chung với texture viewport (`idle > N_IDLE` = 2, tức cuối khung thứ ba không dùng nó, hoặc tuổi `≥ T_IDLE` = 1 s), và từ
    đó byte giữ bằng `Off` (test `auto_attachments_after_a_path_frame_age_out_like_off`, đồng hồ ảo)." Phần yêu cầu của I-P1
    không đổi. Ngoài byte giữ, chuyển tiếp còn khác `Off` ở chỗ đã ghi từ trước: pipeline 4 mẫu đã tạo được giữ, và bỏ path ở
    lớp chính vẽ lại toàn bộ `R` (I-10).
  - **Mục 2 (đúng): lời hứa về pipeline sau lỗi GPU bất đồng bộ vượt phần đã kiểm.** `SDK.md` mục 5 (`Auto`) nay nói: pipeline
    4 mẫu được giữ và dùng lại ở lần thử lại, phần này mới kiểm bằng test tiêm cờ lỗi của error scope (ảnh vẫn trả, GPU không
    lỗi thật); với lỗi GPU thật thì chưa kiểm. Rustdoc `msaa_attachments`, chú thích tại lời gọi `ensure_scene_pipelines` và
    rustdoc `finish_attachments` nói cùng giới hạn. Không thêm test: chưa có cách rẻ để GPU phần mềm báo lỗi cấp phát thật.
    **Rủi ro đã biết:** pipeline tạo trong một error scope mà GPU báo lỗi (vd. hết bộ nhớ thật) có hợp lệ để dùng lại không là
    vấn đề chung của mọi pipeline tạo lười của engine (path, gradient, bóng, 4 mẫu), chưa kiểm; nếu pipeline đó hỏng, lần thử
    lại có thể lỗi tiếp hay vẽ sai thay vì vẽ 4 mẫu.
  - **Mục 3 (đúng): bằng chứng A/B nằm ngoài repo.** Đã soạn `D:/maconsw/tmp/pathb5f3/EVIDENCE.md` (ngoài repo, 50.804 byte) để
    PM đăng lên PR: SHA đầy đủ (`origin/main` `4874ca116f08…`, nhánh `c455996698d3…` cho cả `Off` và `Auto`), lệnh tái lập
    từng bước, nguyên văn `patch_ab.py`, `ab_probe.rs`, `run.sh`, `summarize.py`, `go.sh`, `sum2.py`, bảng 82/82 và trích log.
    Hai điều mới thấy khi soạn, không đổi bảng: (1) trong lượt `pathb5f3-ab2`, `summarize.py` lỗi (`AttributeError`, 8 lần)
    nên tệp `sum` rỗng và các dòng `SAME … sum` của log đó không chứng minh gì; dòng tổng hợp mỗi ca là của `sum2.py` (lượt
    `pathb5f3-sum2`), như đã ghi ở b5 fix3; (2) log chỉ in số thô của `main` (đồng hồ `tick`); với `off`, `auto` chỉ có kết
    luận `SAME` của `diff` (bốn cột `sha`, `stats`, `res`, `gpu` không bị ảnh hưởng). Lệnh gọi `remote-check.sh` của lượt đo
    không được ghi lại; tệp ghi rõ lệnh là suy ra. Không sửa tệp nào trong repo cho mục này.
  - **Mục 4 (đúng, nhỏ).** Phép dò vị trí mẫu chỉ phân giải tới ô 1/16 px `[(k − 0,5)/16; (k + 0,5)/16)` mỗi trục. Đã ghi ở
    3.14 (tiền đề 1), rustdoc `sample_positions` và `golden_cpu::standard_positions_match`; phép dò không đổi.
  - **Mục 5 (đúng, nhỏ).** `SDK.md` "Bộ nhớ" và rustdoc `Msaa`: mỗi cỡ khác nhau của các pass XIN 4 mẫu cần một attachment
    (`X4`: mọi pass; `Auto`: chỉ pass có path, cỡ chỉ có ở pass không path không tính), khớp bộ lọc `every || flags[layer]`.
  - **Đột biến** (`pathb5f4-mut1`, bản chép ngoài repo, từng đột biến áp rồi hoàn; `REMOTE_EXIT=0` là mã của lệnh cuối). Đối
    chứng: test mới qua. M1 attachment không bao giờ già đi (`age_idle` bỏ qua ô nhiều mẫu) ⇒ đỏ (`[(12, 12), (160, 96)]`
    thay vì `[]` ở khung thả); M2 bỏ luật thời gian cho ô nhiều mẫu ⇒ đỏ ở bước 600 ms (còn attachment ở khung không path thứ
    hai); M3 thả attachment ngay ở khung không path (`release_idle_attachments` khi `sizes.is_empty()`) ⇒ đỏ (`[]` thay vì
    hai attachment ở khung không path thứ nhất: test khoá thiết kế hiện tại). **3/3 bị bắt.**
  - **API công khai:** `git diff 1a39cd8..HEAD -- crates` không thêm hay bỏ dòng `pub` nào (kể cả `pub(crate)`). Không đổi
    Cargo, deny, `rust-toolchain.toml`, `.github`, golden.
  - **Lượt remote-check** (`REMOTE_EXIT` đọc ở log): `pathb5f4-t1` (0; 17 test `path_msaa_tests` qua gồm test mới),
    `pathb5f4-mut1` (0 do lệnh cuối; đối chứng qua, 3/3 bị bắt), `pathb5f4-gate1` (0).
  - **Gate.** `pathb5f4-gate1` (`REMOTE_EXIT=0`, in `GATE_ALL_OK`; cây ở `56f739f`, trước commit ghi mục này, chỉ khác
    `changes/WP-PATH.md`): fmt `--check`, clippy `--workspace --all-targets --locked -D warnings`, doc `-D warnings`,
    `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture`, boundaries ("Ranh giới kiến trúc: OK"), unittest
    `tools` (282 OK), CODEMAP `--check` (khớp), `check_user_docs` (OK), wasm `cargo check` với `-D warnings`, nối bằng `&&`,
    không lọc qua grep. 37 nhóm test: 1.555 qua (b5 fix3: 1.554, cộng 1 test mới), 0 đỏ, 32 ignored; dòng tổng của nhóm
    doctest (17 qua) bị stderr của một doctest `compile_fail` chen vào giữa nên đọc tay. Không dòng `FAILED`, không
    `Traceback`. 31 dòng `panicked` như fix3 (test chủ ý gây panic). 17 dòng `error[E…]` là doctest `compile_fail` (qua).
    Dòng "check_user_docs: 1 vi phạm" là ca thử của chính công cụ. `SKIPPED-CAPABILITY`: 11 dòng như fix3. Phép dò vị trí
    mẫu: 8 dòng `standard=yes`, không dòng `standard=no`.
  - **Chưa kiểm ở b5 fix4:** lỗi GPU bất đồng bộ THẬT của attachment và tính hợp lệ của pipeline tạo trong scope lỗi (rủi ro
    đã biết ở mục 2); chuyển tiếp có path → không path ở cửa sổ và headless (test mới chỉ ở offscreen; pool dùng chung mã);
    điểm kiểm ngoài khung (`fit_to_quota`) thả attachment khi app không vẽ (chỉ đọc mã, test thả ở cuối khung); tọa độ mẫu
    chính xác dưới 1/16 px (mục 4). Các mục "chưa kiểm" của b5 tới b5 fix3 vẫn còn.
- 2026-12-19, **b6: damage và `R` phần còn lại (segment, `X4`, P, bộ đếm so nội dung).** Nhánh `feat/wp-path-b6` từ
  `origin/main` `fc9f00a` (đã có b0–b5 và `Msaa::Auto`), chưa push. Mặc định `Msaa` vẫn `Off`.
  - **Commit.** `3581a4d` (test segment), `c19a21b` (bộ đếm so nội dung và test lối tắt `Arc`), `aa760d9` (test `R` ở 4 mẫu
    và luật P), `6fb5bc9` (`SDK.md`), `eb94e73` CODEMAP, `3d2f942` (thêm lịch chuyển 1 → 4 mẫu vào test P, sau đột biến M4);
    commit ghi mục này. Mã sản phẩm chỉ đổi `Path::eq` (`graphics/path.rs`): cùng logic (cùng số nhận dạng thì bằng, khác thì
    so các đoạn), tách thành `if` để gọi bộ đếm dưới `#[cfg(test)]`. Không đổi hành vi nào.
  - **Quyết định.**
    - Bộ đếm so nội dung (3.12): mô-đun `#[cfg(test)] pub(crate) mod content_compares` trong `path.rs`, một `Cell<u64>` theo
      luồng, tăng mỗi lần `Path::eq` phải so các đoạn (hai path khác số nhận dạng); `take()` đọc rồi đặt lại. Cấu trúc nội bộ,
      không đo thời gian; bản build không phải test không có nó. Không thêm trường vào `FrameStats` hay API nào.
    - `changed_path_in_segment_damages_only_its_bounds` (`path_tests.rs`): scale 1,5; segment khoá 1 chứa path nét (rộng 6,
      polyline hở) đổi hình và đổi `offset` (3,25; 2,5), cùng một segment con khoá 10 và một segment anh em khoá 2 giữ nguyên
      `Arc`; phần rời của lớp chính giữ nguyên. Đòi: không damage toàn khung; damage trước gộp (`raw`) ĐÚNG BẰNG hai hộp lưới
      cũ và mới tính lại bằng hàm phụ `mesh_damage_box` (cùng phép tính float của `place_path`, rồi `quad_box`); tiền đề PA-19:
      hộp lưới rộng hơn hộp điểm điều khiển ≥ 2 px mỗi phía (nét); mọi pixel đổi nằm trong `damage.rects`; có mực.
    - `retained_equals_direct_with_paths_x4` (`path_msaa_tests.rs`): `X4` và `Auto`, scale 1,25, 15 khung (bảng khung xen
      "giữ nguyên" sau mỗi khung đổi phần rời, để không chạm chuỗi damage lớn `N_LARGE_STREAK`); segment khoá 11 (path
      zigzag), 13 (viewport có path), 12 (hình chữ nhật). Bộ vẽ D (không `R`) so với F (có `R`) **chỉ với năng lực thật của sản
      phẩm** (P, C tắt, E-D3a), nên F luôn `RetainedFull`. Đòi: ảnh F == D từng byte, cùng số mẫu của pass gốc (`X4`: 4 mọi
      khung; `Auto`: 4 khi lớp chính có path, 1 khi không), không hạ mẫu. Đo: số mẫu pass gốc của `Auto`
      `[4 × 11, 1 × 4]`.
    - `a_four_sample_root_pass_never_takes_the_partial_path`: cần thấy bộ chọn chọn P, nên dùng năng lực P giả (`partial`
      bật, `copy_only` tắt) trên cảnh đục, khớp pixel (`layered`, scale 1). Sáu lịch: `Off` path ở lớp chính; `Auto` path chỉ
      trong viewport; `X4` có và không có path ở lớp chính; `Auto` có path ở lớp chính; `Auto` chuyển (`[không, không, có, có,
      không, không]`). Mọi khung: ảnh F == D từng byte, đúng số mẫu pass gốc, không hạ mẫu, damage nhỏ (tiền đề); đường chờ đợi
      là F khi pass gốc 4 mẫu HOẶC số mẫu đổi so với khung trước (I-10), ngược lại P.
    - `unchanged_path_arc_skips_content_compare` (`path_tests.rs`): scale 1,25; một path tô ở phần rời và một path nét trong
      segment khoá 1; danh sách và segment dựng lại mỗi khung bằng `clone` của cùng `Path`. Khung 1–3: bộ đếm 0, damage rỗng,
      cache lưới (trúng, trượt, đơn vị lyon) = (2, 0, 0). Đối chứng: path dựng lại cùng nội dung (số nhận dạng mới) bị so ≥ 2 lần
      (đo: 2), damage vẫn rỗng, cache (0, 2). In `MEASURED path-content-compares unchanged=0 rebuilt=2`. Ghi chú: WP 3.5 không có
      "bước so nội dung" riêng; đơn vị lyon là công tessellate. Test còn cho thấy path giữ nguyên không bị tessellate lại.
  - **Đỏ trước / khoá hành vi (ghi nhận trung thực).** Cả bốn test **xanh trên mã sản phẩm có sẵn**: damage theo hộp lưới
    trong segment (b3 + `damage.rs`), `R` ở 4 mẫu (WP-MSAA, b5), luật P theo số mẫu pass gốc (b5, I-9/I-10) và lối tắt số
    nhận dạng của `Path::eq` đã đúng. Đây là bốn ca khoá hành vi; không có mã sửa để "làm xanh". Bằng chứng test bắt được
    lỗi là kit đột biến bên dưới. Bốn test chạy lần đầu ở `pathb6-red1`; test segment, test P và test bộ đếm qua ngay từ đó.
    Các lượt đỏ `pathb6-red1`–`red5` đều của `retained_equals_direct_with_paths_x4` và đều do chính test, không do sản phẩm:
    - red1, red2: F đi `Direct` ở bước 3. `pathb6-dbg1` in lý do `LargeDamageStreak` (damage toàn khung): bản đầu có bốn khung
      đổi phần rời liên tiếp; sau khi thêm khung "giữ nguyên" vẫn đỏ vì `SegmentKey(1)` trùng khoá 1 của `mark()` ⇒
      `DuplicateKeys` mỗi khung. Đổi khoá thành 11/12/13.
    - red3: hàm phụ đọc số mẫu pass gốc `expect` một pass; khung C (năng lực C giả) không vẽ pass nào. Đổi thành `Option`.
    - red4 (`pathb6-dbg2` in lý do): `PlanError { kind: UnusedTransient }` ở `sealed_plan` (`debug_assert`) khi C giả chạy ở
      `X4`. Bỏ C giả khỏi test (C không có trong sản phẩm, E-D3a); ghi thành phát hiện cho E-D3b bên dưới.
    - red5: `Auto`, P giả, bước 13 lệch 67/255 so với D. P giả vẽ lại cả danh sách với `Load` (không xoá), nên mép khử răng cưa
      bị trộn hai lần: tính chất của P giả, không phải lỗi sản phẩm. Test (2) chuyển sang chỉ năng lực thật; test (3) ghi rõ
      cảnh của nó đục và khớp pixel.
    - red6 (`REMOTE_EXIT=0`): clippy `-p macon-engine --all-targets -D warnings` sạch, 4/4 qua.
  - **Phát hiện cho E-D3b (không sửa ở b6, ngoài phạm vi).** (a) C giả ở 4 mẫu: kế hoạch copy-only không dùng attachment đã
    cấp ⇒ `UnusedTransient`; khi E-D3b làm C thật ở `X4`/`Auto` phải không cấp attachment cho khung C hoặc cho phép trong
    kiểm kế hoạch. (b) P giả hiện tại chỉ đúng ảnh với nội dung đục khớp pixel; test dùng nó để quan sát lựa chọn, không để
    so ảnh nội dung bán trong suốt. (c) Quan sát chi phí: path đổi trong segment có thể bị so nội dung hai lần (`==` của
    segment rồi `loose_eq`); chưa đo, không đổi.
  - **Đột biến** (bản chép ngoài repo, mã `crates` giống `3d2f942`; `mut.sh` chạy đối chứng rồi từng đột biến áp, chạy bốn test
    b6, hoàn; `REMOTE_EXIT=0` là mã của lệnh cuối; `ORIG_LEFT=0`). `pathb6-mut1` (trước `3d2f942`): đối chứng qua; 5/6 bị bắt,
    **M4 sống**. Phân tích M4 (`draw.rs` gửi bộ chọn số mẫu 1 dù pass gốc 4): ở khung 4 mẫu ổn định, `content_samples` của
    `R` ghi theo kế hoạch thật (4) nên luật I-10 (`content_samples != samples` ⇒ F) vẫn đúng; lỗi chỉ lộ ở khung chuyển 1 → 4
    mẫu. Thêm lịch "Auto, chuyển" vào test P (`3d2f942`). `pathb6-mut2`: đối chứng 4/4 qua; cả 6 làm test đỏ, nhưng theo
    6.5 chỉ **4/6 bị bắt bởi assertion của test** (M1, M2, M5, M6); M3, M4 chỉ bị `debug_assert` bắt, là **2 khoảng trống**
    (sửa ở b6 fix1; bản đầu ghi nhầm "6/6 bị bắt"; lượt release của fix1 cho thấy assertion của test bắt M3, M4):
    - M1 biên damage là hộp điểm điều khiển nhân scale (PA-19) ⇒ test segment đỏ: `raw` `[(11,11)–(49,31), (18,20)–(72,44)]`
      thay vì `[(7,7)–(53,38), (15,13)–(76,51)]`.
    - M2 segment đổi nội dung làm bẩn biên cả segment ⇒ test segment đỏ (`(7,4)–(125,38)`, `(15,4)–(125,51)`).
    - M3 bộ chọn bỏ điều kiện `samples > 1` ⇒ test P đỏ: P ở khung 4 mẫu bị kiểm kế hoạch từ chối (`LoadWithoutContent`,
      pass 3, `debug_assert` ở `sealed_plan`).
    - M4 (như trên) ⇒ test P đỏ ở lịch chuyển, cùng lời từ chối kế hoạch.
    - M5 `Path::eq` bỏ lối tắt số nhận dạng ⇒ test bộ đếm đỏ: "khung 1: path giữ nguyên bị so nội dung", 2 thay vì 0.
    - M6 bộ vẽ giữ `R` bỏ attachment (vẽ 1 mẫu) ⇒ test `R` 4 mẫu đỏ (`X4`, bước 1, lệch 204) và test P đỏ (`Auto`, path chỉ
      trong viewport, khung 1, lệch 178).
    Lưu ý: M3, M4 bị bắt qua `debug_assert` của kiểm kế hoạch trước khi tới phép so đường của test; ở bản build tắt
    `debug_assert` chưa kiểm test có bắt không (đã kiểm ở b6 fix1).
  - **A/B `rt1_ab` (6.3, I-P1)**, kit của b5 fix3 (chỉ đổi nhãn): ba cây `git archive` ngoài repo (`origin/main` `fc9f00a`;
    nhánh `3d2f942` ở `Off`; cùng commit vá hai dòng test đo sang `Auto`), mỗi cây hai đồng hồ (thật, `tick`) và một lượt
    `main` thứ hai; lượt `pathb6-ab1` (`REMOTE_EXIT=0`, 8/8 lượt `2 passed`). **Mọi cột giống `main` ở `Off` và `Auto`, cả hai
    đồng hồ**: 82/82 ảnh SHA-256; mọi trường `FrameStats` trừ thời gian; mọi trường `ResourceStats` gồm `Diagnostics`; vết
    wgpu. Số (giống ở ba cây, giống từng chữ số với b5 fix3): 416 pass; 778 lượt; `instance_bytes` 164.064 B trong 513 buffer;
    thêm 89 buffer khác, 9.594.496 B; 82 submit, 82 command buffer; `targets_created` 161 (thật) / 261 (`tick`); byte giữ
    tổng 347.568.100 / 346.925.304; 18 pipeline, 0 `path`, 0 pipeline 4 mẫu; 18 shader, 18 pipeline layout, 9 bind group
    layout; texture 247 / 347, 0 nhiều mẫu; bind group 173 / 273; 8 sampler; 4 query set; 1.351 `write_texture`,
    6.498.090 B; `effects_degraded` 0; `transient_peak_bytes` tổng 1.233.420. Không so thời gian, chưa đo CPU p50 (b9).
    Bằng chứng đầy đủ (SHA, lệnh, mã kit nguyên văn, trích log) soạn ngoài repo trong `EVIDENCE.md` để PM đăng.
  - **Golden:** không thêm, không đổi golden nào; không có ảnh ứng viên.
  - **API công khai:** `git diff fc9f00a..HEAD -- crates` không thêm hay bỏ dòng `pub` nào ngoài ba dòng của mô-đun chỉ test:
    `pub(crate) mod content_compares`, `pub(super) fn count`, `pub(crate) fn take` (cả ba dưới `#[cfg(test)]`). Không đổi
    Cargo, deny, `rust-toolchain.toml`, `.github`. `SDK.md`: ý "Damage" của Path nói rõ hộp lưới gồm bề rộng nét, segment con
    và anh em giữ nguyên không tính, lệnh rời cùng cấp so như một khối, F == D từng byte ở `Off`, `X4`, `Auto`; thêm ý "Chi
    phí so sánh" (giữ `Path`/`clone` thì không so theo đoạn; dựng lại cùng nội dung thì so theo đoạn và tessellate lại).
    `RELEASE_NOTES.md` không đổi (không đổi hành vi thấy được).
  - **Lượt remote-check** (`REMOTE_EXIT` đọc ở log): `pathb6-red1`–`red5` (101, lỗi của test như trên), `pathb6-dbg1`,
    `pathb6-dbg2` (101, bản in chẩn đoán, đã bỏ), `pathb6-red6` (0), `pathb6-mut1` (0 do lệnh cuối; 5/6 làm đỏ), `pathb6-mut2` (0 do
    lệnh cuối; 6/6 làm đỏ, 4/6 bởi assertion của test), `pathb6-ab1` (0), `pathb6-sum1` (0, chỉ đọc lại kết quả `ab1`), `pathb6-gate1` (0).
  - **Gate.** `pathb6-gate1` (`REMOTE_EXIT=0`, in `GATE_ALL_OK`; cây ở `3d2f942`, trước commit ghi mục này, chỉ khác
    `changes/WP-PATH.md`): fmt `--check`, clippy `--workspace --all-targets --locked -D warnings`, doc `-D warnings`,
    `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture`, boundaries ("Ranh giới kiến trúc: OK"), unittest
    `tools` (282 OK), CODEMAP `--check` (khớp), `check_user_docs` (OK), wasm `cargo check` và `cargo check --tests` với
    `-D warnings`, nối bằng `&&`, không lọc qua grep. 37 nhóm test: 1.559 qua (b5 fix4: 1.555, cộng 4 test mới, cả bốn `ok`),
    0 đỏ, 32 ignored. Không dòng `FAILED`, không `Traceback`. 31 dòng `panicked` như b5 fix4 (test chủ ý gây panic). 17 dòng
    `error[E…]` là doctest `compile_fail` (qua). Dòng "check_user_docs: 1 vi phạm" là ca thử của chính công cụ.
    `SKIPPED-CAPABILITY`: 11 dòng như b5 fix4. Phép dò vị trí mẫu: 8 dòng `standard=yes`, không dòng `standard=no`. Dòng đo
    của b6 trong gate: `path-content-compares unchanged=0 rebuilt=2`; `path-retained-x4` `X4` `[4 × 15]`, `Auto`
    `[4 × 11, 1 × 4]`. Cargo in "unused workspace dependency `macon-engine`" (cảnh báo manifest có từ trước).
  - **Chưa kiểm ở b6:** WARP và GPU thật (CI Windows sẽ chạy bốn test mới; không test nào khẳng định cách làm tròn của bộ
    raster hay vị trí mẫu riêng của adapter: test segment so hộp damage tính bằng float CPU và chỉ đòi pixel đổi nằm trong
    damage); đường P và C thật (E-D3b): test P dùng P giả, test `R` 4 mẫu chỉ năng lực thật (luôn F); damage của path trong
    segment ở cửa sổ và headless (test ở offscreen; `damage.rs` dùng chung); bộ đếm chỉ đếm `Path::eq`, không đếm so nội dung
    ở nơi khác; số lần so hai lần ở (c); bản build tắt `debug_assert` với M3, M4; thời gian (không đo). Các mục "chưa kiểm"
    của b5 tới b5 fix4 vẫn còn.
- 2026-12-19, **b6 fix1: sửa sau review Codex pathb6-r1** ("cần sửa trước khi merge", không chặn: 3 mục "nên sửa", mức
  test và tài liệu). Nhánh `feat/wp-path-b6` từ `328050f`, chưa push. Không đổi mã sản phẩm.
  - **Commit.** `51df9b0` (test chỉ đổi hình), `2fba365` (`SDK.md`), `4b0d417` CODEMAP, `dc98e07` (sửa số đột biến của b6),
    commit ghi mục này.
  - **Mục 1 (đúng).** `changed_path_in_segment_damages_only_its_bounds` đổi cùng lúc `Path` và `offset`, nên primitive khác
    nhau cả khi `Path::eq` sai: không cô lập PA-20. Ca "đổi path trong segment" của `retained_equals_direct_with_paths_x4`
    chỉ so ảnh và đòi `RetainedFull`, không khẳng định damage. Thêm `path_geometry_alone_damages_old_and_new_mesh_bounds`
    (`path_tests.rs`): cùng cảnh (tách thành hàm phụ `segment_paths`, `segment_path_scene`, `changed_pixels_in_damage`,
    test cũ dùng lại, không đổi khẳng định), `offset` (3,25; 2,5), kiểu nét và màu giữ nguyên, hai `Path` khác nội dung và
    khác số nhận dạng. Tiền đề không dùng `==` của `Path` (khác `id()`, khác `segment_count()`), để PA-20 đỏ ở damage, không
    ở tiền đề. Đòi: không damage toàn khung; `damage.raw` ĐÚNG BẰNG hai hộp lưới cũ và mới; mọi pixel đổi nằm trong damage;
    có mực. Ca khoá hành vi: xanh ngay trên mã có sẵn (đối chứng `pathb6-fix1-mut1`); bằng chứng là đột biến M7 bên dưới.
  - **Mục 2 (đúng).** Bản ghi b6 ghi "6/6 bị bắt" trong khi M3, M4 dừng ở `debug_assert!(injected, ..)` của bước kiểm kế
    hoạch (`gpu/draw.rs`), trước khẳng định của test; 6.5 không tính. Đã sửa số của b6 (`dc98e07`): 4/6 bởi assertion của
    test, 2 khoảng trống ở build dev. Không thêm được phép kiểm cho build dev: quyết định đường của `R` và kiểm kế hoạch
    nằm trong cùng lời gọi vẽ, test không quan sát được quyết định trước `debug_assert` mà không thêm móc vào mã sản phẩm
    (ngoài phạm vi). Thay vào đó chạy lượt đột biến ở release (`debug_assert` tắt) để trả lời câu hỏi.
  - **Đột biến** (`pathb6-fix1-mut1`, `REMOTE_EXIT=0` là mã của lệnh cuối, `ORIG_LEFT=0`; bản chép ngoài repo của cây làm
    việc sau `51df9b0`, kit của b6 thêm M7; năm test b6; lệnh mỗi lượt `MACON_REQUIRE_GPU=1 cargo test -p macon-engine
    --locked [--release] --lib -- --test-threads=1 <năm test>`):
    - Dev (`debug_assert` bật, như CI): đối chứng 5/5 qua. M1 (PA-19) đỏ ở cả hai test segment (`raw` của ca mới
      `[(15,14)–(54,35), (18,20)–(72,44)]` thay vì `[(12,11)–(58,42), (15,13)–(76,51)]`). M2 đỏ ở cả hai test segment. M3,
      M4: test P đỏ nhưng tại `debug_assert` (`LoadWithoutContent`, pass 3), không tới khẳng định của test. M5 đỏ ở test bộ
      đếm. M6 đỏ ở test `R` 4 mẫu và test P (lệch 204, 178). **M7 (PA-20: `Path::eq` trả `true` khi khác số nhận dạng, không
      so đoạn): test segment cũ VẪN XANH, test mới đỏ** (`raw` `[]` thay vì hai hộp lưới).
    - Release (`debug_assert` tắt): đối chứng 5/5 qua. M3 đỏ ở khẳng định so ảnh của test P (`X4`, khung 1: "khác ảnh Off
      từng byte", lệch 178); M4 đỏ cùng khẳng định (`Auto, chuyển`, khung 2, lệch 178). Kế hoạch bị từ chối lùi về đường
      dự phòng 1 mẫu, ảnh lệch so với D.
    - **Tổng (tiêu chí 6.5).** Bị bắt bởi assertion của test: 5/7 ở build dev (M1, M2, M5, M6, M7), cộng M3, M4 ở release:
      7/7 có bằng chứng assertion. Chỉ bị `debug_assert` bắt ở build dev: 2 (M3, M4). Trả lời câu hỏi: **có**, khi tắt
      `debug_assert` test P bắt M3 và M4 bằng phép so ảnh; ở build dev (CI) chúng vẫn dừng ở `debug_assert` trước đó.
  - **Mục 3 (đúng).** `SDK.md` ý "Chi phí so sánh" khái quát quá: `Path::eq` chỉ so đoạn khi được gọi với hai số nhận dạng
    khác nhau; damage không đi vào segment giữ cùng `Arc` (`damage.rs`, `pair`); path bị cull (`PathCache::screen`) hay bị bỏ
    trước tessellation thì không tessellate (`gpu/draw.rs`, `place_path`); số đo chỉ của một cảnh test. Viết lại theo đúng
    ba điều đó, nêu số đo chỉ có cho cảnh test (hai path được vẽ).
  - **API công khai:** `git diff 328050f..HEAD -- crates` không thêm hay bỏ dòng `pub` nào. Không đổi Cargo, deny,
    `rust-toolchain.toml`, `.github`, golden. Mã sản phẩm không đổi nên **không chạy A/B `rt1_ab`** (khung không path giữ
    nguyên số của b6).
  - **Lượt remote-check:** `pathb6-fix1-mut1` (0, như trên), `pathb6-fix1-gate1` (0).
  - **Gate.** `pathb6-fix1-gate1` (`REMOTE_EXIT=0`, in `GATE_ALL_OK`; cây ở `dc98e07`, trước commit ghi mục này, chỉ khác
    `changes/WP-PATH.md`): fmt `--check`, clippy `--workspace --all-targets --locked -D warnings`, doc `-D warnings`,
    `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture`, boundaries ("Ranh giới kiến trúc: OK"), unittest
    `tools` (282 OK), CODEMAP `--check` (khớp), `check_user_docs` (OK), wasm `cargo check` và `cargo check --tests` với
    `-D warnings`, nối bằng `&&`. 37 nhóm test: 1.560 qua (b6: 1.559, cộng một test mới, `ok`), 0 đỏ, 32 ignored. Không dòng
    `FAILED`, không `Traceback`; 31 dòng `panicked`, 17 dòng `error[E…]` (doctest `compile_fail`), 11 dòng
    `SKIPPED-CAPABILITY`, 8 dòng `standard=yes`, 0 dòng `standard=no`: như b6. Dòng đo: `path-content-compares unchanged=0
    rebuilt=2`; `path-retained-x4` `X4` `[4 × 15]`, `Auto` `[4 × 11, 1 × 4]`.
  - **Chưa kiểm ở fix1:** WARP và GPU thật; lượt release chỉ chạy đối chứng, M3, M4 (không chạy lại M1, M2, M5–M7 ở
    release); build dev vẫn có 2 khoảng trống (M3, M4) cho tới khi có cách quan sát quyết định đường trước kiểm kế hoạch.
    Các mục "chưa kiểm" của b6 vẫn còn.
- 2026-12-19, **b7: GPU ngẫu nhiên với oracle CPU (6.4, Oracle 1–4), chỉ test.** Nhánh `feat/wp-path-b7` từ `origin/main`
  `0ac4bac` (đã có b0–b6), chưa push. Không đổi mã sản phẩm, không golden mới, không đổi `ci.yml`.
  - **Commit.** `fb20dc3` (mô-đun `random` trong `src/offscreen/path_tests.rs`: bộ sinh, Oracle 1 trên GPU, Oracle 2 và 4
    trên CPU, Oracle 3 trong khung), `6e60d19` (`tests/offscreen/path_random.rs`: Oracle 3 ngoài miền qua API công khai, đăng
    ký trong `tests/offscreen.rs`), `fda4c77` CODEMAP, `791570f` (sau lượt đột biến: lỗi oracle thành `assert*!`, giới hạn
    phân loại pixel đỏ), commit ghi mục này.
  - **Lệch khỏi đề bài (PM duyệt).** Oracle 1, 2, 4 nằm trong lib (`offscreen::path_tests::random`), không ở
    `tests/offscreen/path_random.rs`: tham chiếu `graphics::path_ref`, lưới `Path::fill_mesh`/`stroke_mesh`, phép dò vị trí
    mẫu và phép dò lọt scissor đều là `#[cfg(test)]` hay `pub(crate)`, test tích hợp không thấy; đưa ra ngoài phải mở API
    (cấm). Móc test chỉ ở `path_tests.rs`. Test lib chạy trong `cargo test --workspace` và bước lib của job `gpu-linux`; tệp
    tích hợp nằm trong nhóm `offscreen` đã có ở `GPU_TESTS`, nên không sửa `ci.yml`.
  - **Bộ sinh (đúng danh sách 6.4).** Hạt `0x5eed_b007_0064_2000`, mỗi ca có hạt riêng theo (scale, chỉ số) nên tái hiện
    một mình: sao `{n/k}` tự cắt; lỗ lồng hai chiều (đa giác hay vòng Bézier); chuỗi Bézier bậc 2/3; đoạn độ dài 0, điểm lặp,
    gập ngược thẳng hàng, đường con một điểm; hình dưới 1 px; đa giác và polyline; nét 0,1–40 dp, mọi `LineJoin`/`LineCap`,
    miter limit 1–50; `offset` lẻ; clip lồng 1–3 mức; màu đặc đục và alpha, gradient tuyến tính/xuyên tâm; toạ độ giữa hai
    nút snap; cụm 100–250 lớp alpha nhỏ; lớp có trường `StrokeStyle` công khai gán NaN/∞/âm/0 hay `offset` tràn. Toạ độ tới
    `MAX_PATH_COORD` và scale đẩy tới `MAX_PIXEL_COORD` nằm ở tệp tích hợp (cần scale > 10). Cụm lớp mờ chỉ ở ca có chỉ số
    `≡ 25 (mod 100)`, 20 cụm: mỗi bản sao là một lần `Frame::draw` cả khung, phần tốn nhất; bản đầu (mỗi 50 ca, 100–300
    bản) mất 89–90 s. `random_generator_covers_the_6_4_list` đòi mỗi tính năng ≥ 10 lần (đo: ≥ 20, ít nhất `invalid-offset` 20, `miter-low` 31,
    `stroke-wide` 45) và cùng hạt cho cùng ca.
  - **Cập nhật 2026-12-25 (tên test).** Mỗi scale nay là một mô-đun cùng tên chứa bốn test `part_1`..`part_4`, tổng số ca
    không đổi; lệnh cả scale lọc theo `...::random_paths_match_the_reference_at_1_25x::`, không `--exact` (lệnh cũ dưới đây
    khớp 0 test). Lý do: một test cả scale vượt hạn 300 s của watchdog khi máy tải nặng.
  - **Oracle 1 (G-1/G-2/G-4).** Bốn test `random_paths_match_the_reference_at_{1x,1_25x,1_5x,2x}`: mỗi scale 500 ca, 8 ca
    mỗi `render` (ô 32 dp, canvas 128×64 dp), vẽ ở `Off` và `X4`; 8 lần vẽ đầu mỗi scale cũng ở `Auto` (64 ca mỗi scale).
    Tham chiếu `path_ref::Frame` của cùng lưới, cả khung theo thứ tự list. Mỗi test dò vị trí mẫu trên device trước khi so
    (đo: chuẩn) và dò lọt scissor (WP-MSAA 3.9): home1 `KnownLeak`, in đúng một dòng
    `SKIPPED-CAPABILITY: msaa-scissor-leak ...` mỗi test và loại hàng kề trên, cột kề trái của scissor ở 4 mẫu. Đồng hồ cố
    định (`START`), không thời gian thật trong ảnh. Số trên home1 (llvmpipe LLVM 15.0.7), lượt `b7-run5`:

    | Chế độ | Ca | Pixel so | Loại (gộp) | Chỉ qua nhờ khoảng trộn | Tỉ lệ loại lớn nhất một ca |
    |---|---|---|---|---|---|
    | `Off` | 2.000 (4 × 500) | 4.547.339 | 757 (0,017 %: không chắc 697, gradient 60) | 11.854 | 1/5 = 20 % (ca 3:114) |
    | `X4` | 2.000 (4 × 500) | 4.535.875 | 12.221 (0,269 %: không chắc 2.854, gradient 65, lọt scissor 9.305) | 12.577 | 1/18 = 5,556 % (ca 2:293) |
    | `Auto` | 256 (4 × 64) | 575.553 | 1.983 (0,343 %: không chắc 327, gradient 10, lọt scissor 1.647) | 3.541 | 4/246 = 1,626 % (ca 2:37) |

    Mẫu không chắc: `Off` 697/799.818 (0,087 %), `X4` 2.887/3.198.706 (0,090 %), `Auto` 330/405.534 (0,081 %). Ca có pixel
    mực được so: `Off` 1.754/2.000, `X4` 1.772/2.000 (sàn 85 %), `Auto` 229/256.
  - **Phát hiện A (mô hình 3.14, chờ PM; không nới, không sửa).** Đúng 42 pixel đỏ ở Oracle 1 trên home1 (13 `Off`, 29 `X4`,
    0 `Auto`). Phân loại cả 42: mọi pixel có một mẫu cách **dưới 1 nút** (1/256 px) một cạnh biên mà **đầu mút nằm ngoài
    đích**; 0 pixel gần cạnh nằm trọn trong đích, 0 pixel xa mọi cạnh. Giả thuyết: GPU cắt tam giác ra khỏi viewport (hoặc
    tính lại toạ độ sau cắt) rồi snap lại đỉnh mới; tham chiếu không mô hình bước này. 3.14 ghi "bộ ngẫu nhiên b7 mới là chỗ
    mô hình bị bác nếu sai": đây là chỗ đó. Test khẳng định **đúng tập** `KNOWN_LEAVING_EDGE_PIXELS` (scale, chế độ, `render`,
    x, y) trên adapter đã đo (`llvmpipe (LLVM 15.0.7, 256 bits)`); adapter khác in một dòng
    `UNMEASURED-MODEL-GAP: path-leaving-edge ...` cho lớp này; pixel đỏ lớp khác đỏ ở mọi adapter. Ca nhỏ nhất (một ca,
    `MACON_PATH_RANDOM_CASE`): `1:66` (1,25x `X4`, pixel (97, 0), mẫu 2 cách 0,182 nút cạnh [21627, 995] → [27243, −454] (nút);
    nét Bevel/Square rộng 22,86 dp của sao tam giác, `offset` (−0,654; 0,982)); `2:27` (1,5x `Off`, (191, 32), 0,358 nút, nét
    mảnh); `3:2` (2x `Off`, (135, 1), 0,071 nút); `0:118` (1x `Off`, (86, 60), 0,106 nút). Lệnh:
    `MACON_REQUIRE_GPU=1 MACON_PATH_RANDOM_CASE=1:66 cargo test -p macon-engine --lib --locked --
    offscreen::path_tests::random::random_paths_match_the_reference_at_1_25x --exact --nocapture`. Hai pixel của `render` 31
    ở 1x ((49, 4), (94, 15)) chỉ hiện khi chạy cả lô, không hiện khi chạy ca đó một mình. Quyết định cần: chấp nhận như lớp
    loại có tên (như lọt scissor) hay sửa mô hình tham chiếu (b8+). **Giải ở b7 fix1** (dưới): lỗi của mô hình tham chiếu
    (thiếu bước cắt theo khối cắt), không phải của renderer; tập `KNOWN_LEAVING_EDGE_PIXELS` đã bỏ, 42 → 0 pixel.
  - **Oracle 2 (`random_meshes_match_the_winding_oracle`, CPU).** Mọi lớp hợp lệ của 2.000 ca, `offset = 0`, lưới của cache,
    300 mẫu mỗi lưới: 2.574 lưới, 550.051 mẫu so, 142.649 mẫu trong khoảng an toàn (chỉ đếm), 265 nét không `Round/Round`
    có đường cong không so (như b1). Tô và nét kiểu khác khớp 100 %. **Phát hiện B** (cùng phát hiện lyon của b1 fix1, chờ
    PM): nét `Round/Round` lệch 22 mẫu, khẳng định đúng tập 7 lớp `KNOWN_ROUND_STROKE_MISMATCHES`; mới ở b7 là **chiều
    ngược**: ca `3:375` lớp 2 (polyline `Round/Round` rộng 38,99 dp ở 2x) có mẫu cách biên −0,1218 px (trong nét, khoảng an
    toàn 0,1156 px) mà lưới không phủ; b1 chỉ ghi mẫu phủ ra ngoài (tới 4,46 px). 22,3 s.
  - **Oracle 3.** Trong khung (lib): mỗi `render` cộng `paths_dropped` đúng số lớp sai của list, `over_budget`,
    `effects_skipped`, `effects_degraded`, `paths_deferred` không đổi, và `render` phải `Ok` (`assert!`). Ngoài miền (`path_random.rs`, hạt
    `0x5eed_b007_0003_0015`, 160 ca, mỗi ca ở `Off` và `X4`): nét sai, độ rộng tràn pixel, `offset` tràn, toạ độ tràn (scale
    10,5–20), độ phân giải tràn (scale 6/8, cỡ 1,06e7–1,6e7 px) ⇒ `Ok`, `paths_dropped += 1`, ảnh bằng list gốc từng byte;
    sao `{n/((n−1)/2)}` n lẻ 151–251 ⇒ `Err(Budget)`, `(paths_dropped, over_budget) += (1, 1)`; path hợp lệ cạnh tới
    `MAX_PATH_COORD` ⇒ vẽ, tâm ≈ màu mực ±3. 23 lượt mỗi lớp ở mỗi chế độ (path lớn hợp lệ 22; bản đầu ghi "46 lượt mỗi
    lớp và chế độ (44)" là tổng hai chế độ, sửa ở b7 fix1). `PathBuilder` từ chối toạ độ
    vượt `MAX_PATH_COORD`. 2/2 qua, 2,13 s.
  - **Oracle 4.** 0 lưới tô có mẫu bội > 1; lưới nét: 62,027 % mẫu phủ (4 mẫu) có bội > 1 (in, không cổng).
  - **Thời gian (home1, build dev).** Chín test của `random` 70,46 s (bốn test GPU chạy song song nhưng nối nhau qua khoá
    GPU: 1x 26,8 s, 1,5x 38,1 s, 2x 53,8 s, 1,25x 70,4 s tính cả chờ khoá; tham chiếu chiếm phần lớn), Oracle 2 22,3 s song
    song. Tệp tích hợp 2,13 s. Lệnh tái hiện in ở mọi dòng đỏ.
  - **Đột biến (6.5, kit thủ công vì `run.py` là việc của b8).** Bản chép ngoài repo (`git archive` của `6e60d19`, rồi chép
    hai tệp test của `791570f`); `mutate.py` vá đúng một chỗ khớp, `mut.sh` chạy đối chứng rồi từng đột biến: áp, chạy chín
    test `offscreen::path_tests::random::` (build dev như CI, `MACON_REQUIRE_GPU=1`), hoàn; PA-16 chạy thêm `--test offscreen
    -- path_random`. `REMOTE_EXIT=0` là mã của lệnh cuối; `ORIG_LEFT=0`. Lượt chốt `pathb7-mut3` (cây có `791570f`): đối
    chứng 9/9 và 2/2 qua; **9/9 đột biến bị bắt bởi dòng `assert*!` của tệp oracle b7** (không cái nào chỉ do
    `debug_assert` hay watchdog):
    - PA-1 (đổi `NonZero`/`EvenOdd`, `graphics/path.rs`): Oracle 2 đỏ (`assert!` mẫu lệch ở tô hay nét không `Round/Round`),
      18.953 mẫu; ca đầu `0:4` lớp 0 (sao, 1x, `X4` pixel (17, 49)). Oracle 1 xanh như dự kiến (tham chiếu dùng cùng lưới).
    - PA-2 (độ rộng nét không nhân `scale`): Oracle 2 đỏ, 33 mẫu, ca đầu `2:32` lớp 0 (1,5x, mẫu trong nét −0,157 px không
      được phủ); Oracle 1 đỏ ở 1,25x, 1,5x, 2x chỉ qua phép so đúng tập pixel cạnh ra ngoài đích (tập đổi); 1x xanh (scale 1).
    - PA-3 (bỏ `offset` khi ghi đỉnh, `gpu/path.rs`): Oracle 1 đỏ ở cả bốn scale; 1x 61.295 pixel, đầu tiên 1x `Off` render 0
      (73, 5).
    - PA-10 (màu bản ghi không nhân alpha, `gpu/draw.rs`): Oracle 1 bốn scale; 1x 126.970 pixel, đầu tiên `Off` render 0
      (72, 5) (ca 2).
    - PA-11 (`cull_mode: Back`, `gpu/pipeline.rs`): Oracle 1 bốn scale; 1x 3.028 pixel, đầu tiên `Off` render 1 (46, 42)
      (ca 13).
    - PA-12 (lượt `Path` không đặt scissor, `gpu/draw.rs`): Oracle 1 bốn scale; 1x 14.149 pixel, đầu tiên `Off` render 0
      (14, 39) (mực ngoài clip).
    - PA-16 (`InvalidPath` cộng `over_budget`, `gpu/draw.rs`): bốn test Oracle 1 đỏ ở `assert!` "render phải Ok" (Oracle 3
      trong khung, `Err(Budget)`); tệp tích hợp đỏ ở `assert_eq!` bộ đếm, ca 0 `Off` scale 1,25 `InvalidStroke` (miter +∞):
      `[1, 1, 0, 0, 0]` thay vì `[1, 0, 0, 0, 0]`.
    - PA-25 (NDC không lật y, `gpu/path.rs`): Oracle 1 bốn scale; 1x 439.951 pixel, đầu tiên `Off` render 0 (51, 4).
    - Thêm (ngoài bảng 6.5) đầu nét `Round` thành `Butt`: Oracle 2 đỏ ở `assert_eq!` tập lệch `Round/Round` đã ghi; ca đầu
      `0:20` lớp 0 (polyline `Round/Round` rộng 8,98 dp, 1x, mẫu trong nét −0,626 px không được phủ). Oracle 1 xanh (cùng lưới).
    Hai lượt trước: `pathb7-mut1` (cây `6e60d19`): 9/9 làm đỏ, nhưng PA-16 dừng ở `expect("render")`/`panic!` (không phải
    `assert*!`), Oracle 1 kết thúc bằng `panic!` sau `if`, và PA-25 bị watchdog 300 s abort (SIGABRT) ở 2x trước khi in thông
    báo: phân loại khoảng cách cạnh cho hàng trăm nghìn pixel đỏ quá chậm. `pathb7-mut2`: đổi hai kiểm `render` Ok thành
    `assert!` (tích hợp: kiểm bộ đếm trước), PA-16 bắt bởi `assert*!`; PA-25 vẫn SIGABRT. Sửa ở `791570f` (chỉ test): Oracle 1
    kết thúc bằng `assert!`; chỉ phân loại tối đa `CLASSIFY_LIMIT` = 2.000 pixel đỏ mỗi scale, pixel còn lại vẫn đỏ và được
    đếm ("pixel đỏ không phân loại"). Lượt xanh có 42 pixel đỏ đã ghi nên giới hạn không đổi kết quả xanh.
  - **API công khai:** `git diff 0ac4bac..HEAD -- crates` không thêm hay bỏ dòng `pub` công khai nào; chỉ một
    `pub(super) const SEED` trong mô-đun test (`#[cfg(test)]`). Không đổi Cargo, deny, `rust-toolchain.toml`, `.github`,
    golden. Mã sản phẩm không đổi nên không chạy A/B `rt1_ab`.
  - **Lượt remote-check** (`REMOTE_EXIT` là mã của lệnh cuối; khi lệnh có `| grep` thì là mã của grep, kết quả thật đọc ở
    dòng test): `b7-clippy1`–`clippy3` (clippy; một lượt đỏ vì mô-đun có cả `///` ngoài lẫn `//!` trong, đã gộp), `b7-run1`–`run4`,
    `b7-dbg1`, `b7-dbg2`, `b7-log4` (lượt phát triển và chẩn đoán dẫn tới phát hiện A), `b7-o2`, `b7-o2b`, `b7-o2c` (Oracle 2,
    dẫn tới phát hiện B), `b7-run5` (9/9 qua, số ở trên), `b7-int6` (2/2 qua), `pathb7-mut1`, `pathb7-mut2`, `pathb7-mut3` (0 do lệnh cuối; như
    trên), `pathb7-gate1`.
  - **Gate.** `pathb7-gate1` (`REMOTE_EXIT=0`, in `GATE_ALL_OK`; cây ở `791570f`, trước commit ghi mục này, chỉ khác
    `changes/WP-PATH.md`): fmt `--check`, clippy `--workspace --all-targets --locked -D warnings`, doc `-D warnings`,
    `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture`, unittest `tools` (282 OK), boundaries ("Ranh giới
    kiến trúc: OK"), CODEMAP `--check` (khớp), `check_user_docs` (OK), wasm `cargo check` và `cargo check --tests` với
    `-D warnings`, nối bằng `&&`, không lọc qua grep. 37 nhóm test: 1.571 qua (b6 fix1: 1.560, cộng 9 test lib và 2 test
    tích hợp mới), 0 đỏ, 32 ignored. Không dòng `FAILED`, không `Traceback`; 31 dòng `panicked`, 17 dòng `error[E…]` (doctest
    `compile_fail`): như b6 fix1. `SKIPPED-CAPABILITY`: 15 dòng (11 như trước, cộng 4 dòng `msaa-scissor-leak` của bốn test
    b7, mỗi test một dòng). Phép dò vị trí mẫu: 16 dòng `standard=yes` (8 như trước, cộng `X4` và `Auto` của bốn test b7),
    0 dòng `standard=no`. 0 dòng `UNMEASURED-MODEL-GAP`. Số Oracle 1–4 trong gate giống từng chữ số lượt `b7-run5`. Thời
    gian bốn test GPU trong gate (cả workspace chạy song song, gồm chờ khoá): 1x 73,8 s, 1,5x 79,6 s, 2x 92,6 s, 1,25x
    104,3 s.
  - **Chưa kiểm ở b7:** tập pixel cạnh ra ngoài đích trên lavapipe/WARP của CI (chưa đo: in `UNMEASURED-MODEL-GAP`, không đỏ
    lớp đó) và GPU thật; thời gian trên CI (bước lib của `gpu-linux` có timeout 10 phút; home1 thêm ~70 s); nét không
    `Round/Round` có đường cong (không so ở Oracle 2, như b1); Oracle 4 của nét không cổng; kit đột biến 6.5 (`run.py`, b8);
    build release. Các mục "chưa kiểm" của b6 fix1 vẫn còn.
- 2026-12-19, **b7 fix1: điều tra 42 pixel (mục chặn của review pathb7-r1) và sáu mục "nên sửa", chỉ test.** Nhánh
  `feat/wp-path-b7` tiếp `b3589bc`, chưa push. Mã sản phẩm không đổi: chỉ thêm `write_mesh` vào re-export `#[cfg(test)]`
  của `gpu/mod.rs` (cho test H3). Không golden mới, không đổi `ci.yml`, Cargo, deny, `rust-toolchain.toml`.
  - **b7 fix1: điều tra 42 pixel. Kết luận (a): lỗi của mô hình tham chiếu, GPU đúng.** llvmpipe cắt tam giác có đỉnh
    ngoài đích theo khối cắt NDC (`|x|, |y| ≤ 1`, viewport là cả đích) rồi snap các đỉnh mới; tham chiếu b7 rasterize tam
    giác nguyên. Phần cạnh trong đích của tam giác đã cắt dời dưới 1 nút so với cạnh gốc, đủ để đổi độ phủ của mẫu sát
    cạnh. Sửa ở tham chiếu (tiền đề 4 của 3.14: `path_ref::Clipping`, `CLIP_SLACK`, phép dò `clipping_on` trước mọi phép
    so): không nới dung sai, không loại ca khỏi bộ sinh, không đổi hành vi sản phẩm. Cổng G-1 vẫn là 0 pixel. Đã bỏ
    `KNOWN_LEAVING_EDGE_PIXELS`, `MEASURED_ADAPTER`, `check_leaving_edge` và dòng `UNMEASURED-MODEL-GAP`; pixel lớp
    "cạnh ra ngoài đích" đỏ như mọi lớp khác.
  - **Ca tối giản** (`random::leaving::leaving_edge_minimal_case`, một render `X4` 128 × 128, rút từ phép quét ở d = 0,5):
    MỘT tam giác tô mực đục (22,4072; 97,6299), (98,7549; 117,9619), (33,5869; −0,4990), đỉnh thứ ba cách mép trên
    0,499 px. Pixel (64, 56): GPU `[242, 140, 26, 255]`; tham chiếu không cắt `[213, 123, 26, 255]`; cắt `Exact` và
    `Float` `[242, 140, 26, 255]`. Số pixel ngoài dung sai cả ảnh (không cắt, `Exact`, `Float`) = (1, 0, 0). Test in giá
    trị từng mô hình, 4 mẫu, độ phủ từng mẫu, cạnh biên gần nhất và chuỗi biến đổi từng đỉnh (NDC `f32` theo bit → pixel
    → nút). Test khẳng định hai mô hình khác nhau ở pixel đó (CPU, mọi adapter) và ảnh GPU khớp đúng một nhóm mô hình.
    Lượt gate: mẫu 1 (nút [16608, 14432]) cách cạnh gốc `C–B` ([8598, −128] → [25281, 30198] nút) 0,1959 nút về phía
    ngoài, nên không cắt thì không phủ. Cắt ở mép trên sinh đỉnh mới (8669, 0) nút; cạnh mới [25281, 30198] → [8669, 0]
    cách mẫu 0,0714 nút về phía trong, nên phủ như GPU. Ba mẫu kia cách cạnh ≥ 81 nút, phủ ở cả ba mô hình. Ba đỉnh gốc
    có nút trùng nhau theo cả ba cách đổi: tham chiếu `f64`, viewport `f32` hai phép làm tròn, FMA.
  - **H1 (phép đổi viewport `f32` lệch theo độ lớn toạ độ): sai.** Phép quét `leaving_edge_distance_sweep` (`#[ignore]`,
    hạt cố định, 150 tam giác mỗi d; hai đỉnh trong đích, đỉnh thứ ba cách mép trên d px, toạ độ `(k + 1/4)/256`):

    | d (px) | `Off` không cắt (pixel, tam giác) | `X4` không cắt | `Exact`/`Float` `Off`, `X4` | Đối chứng trong đích |
    |---|---|---|---|---|
    | 0,5 | 13, 13 | 48, 37 | 0, 0 | 0 |
    | 2 | 13, 10 | 50, 44 | 0, 0 | 0 |
    | 10 | 16, 16 | 59, 45 | 0, 0 | 0 |
    | 100 | 13, 13 | 56, 49 | 0, 0 | 0 |
    | 1.000 | 15, 15 | 50, 37 | 0, 0 | không chạy (watchdog) |

    Sai số `f32` của phép đổi tăng khoảng 2.000 lần từ d = 0,5 đến 1.000, mà số lệch của mô hình không cắt không tăng.
    Đối chứng (cùng tam giác dời xuống nguyên px trên đích cao hơn, mọi đỉnh trong đích, d ≤ 100): 0 lệch. Lượt
    `pathb7f1-diag1` (d ≤ 100) và `pathb7f1-run2` (đủ năm d, có `CLIP_SLACK`); d = 10.000 không chạy (đối chứng quá watchdog
    300 s ở build dev, và mẫu phân biệt đều không chắc, xem dưới).
  - **H2 (GPU cắt tam giác, sinh đỉnh mới): đúng.** Trên cùng ảnh, hai mô hình cắt (`Exact`: giao điểm `f64` từ NDC `f32`;
    `Float`: mô phỏng phép cắt bằng `f32`) cho 0 pixel lệch ở mọi d (bảng trên). Oracle 1 đủ 2.000 ca (lượt
    `pathb7f1-diag1`, trước khi có `CLIP_SLACK`): không cắt 42 pixel (13 `Off`, 29 `X4`, đúng tập
    `KNOWN_LEAVING_EDGE_PIXELS` cũ); `Exact` 0; `Float` 0.
  - **H3 (đỉnh gửi lên GPU khác đỉnh tham chiếu): sai.** `random::leaving::product_vertices_equal_reference_ndc` (CPU):
    122.224 đỉnh của mọi lớp hợp lệ trong 2.000 ca, byte `write_mesh` của sản phẩm (cùng `offset_pixels` và đích như
    `gpu/draw.rs`) trùng từng bit với `path_ref::to_ndc`.
  - **Cận đỉnh mới.** GPU tính giao điểm bằng `f32` (8 phép làm tròn) ⇒ `CLIP_SLACK = 2^−19 × M` (3.14). Đỉnh mới cách
    điểm giữa hai nút dưới cận là không chắc. Ở d = 1.000 cận ≈ 0,5 nút: `Exact` vẫn 0 lệch, loại 228 pixel `Off`, 883
    `X4` (150 tam giác). Ở d = 10.000 (≈ 5 nút) phép dò không tìm được tam giác nào mà hai mô hình khác nhau ở mẫu chắc,
    nên `PROBE_DISTANCES` = [2, 1.000].
  - **Adapter.** home1 (llvmpipe LLVM 15.0.7): phép dò ra `Exact` ở cả bốn ô (d = 2 và 1.000, `Off` và `X4`), mỗi ô
    `failures(none,exact) = [1, 0]`; tam giác dò in ở dòng `MEASURED path-random-clipping`. lavapipe CI (llvmpipe LLVM
    22.1.2, Mesa 26.2.4; log CI của b7): dòng `path-random-leaving-edge` ở 1x (10 pixel) và 1,5x (21 pixel) trùng từng
    tuple với tập home1, tức cùng cách cắt. Dòng 1,25x và 2x không có trong log đã lưu vì log bị cắt. WARP (job `check`
    Windows): job chạy không `--nocapture` nên không có số; ở b7 bốn test báo `ok` (khi đó lớp này chỉ in, không đỏ ngoài
    home1). Từ fix1 phép dò chạy trên cả hai adapter CI: adapter không khớp đúng một mô hình ở cả bốn ô thì test **đỏ**.
  - **Oracle 1, trước và sau** (home1, 2.000 ca mỗi chế độ; trước: `b7-run5`; sau: `pathb7f1-run3`, lặp lại từng chữ số
    ở `pathb7f1-run5` sau khi tách mô-đun và trong gate):

    | Chế độ | Pixel đỏ | Pixel so | Loại (gộp) | Không chắc | Mẫu không chắc |
    |---|---|---|---|---|---|
    | `Off` trước | 13 (khẳng định tập) | 4.547.339 | 757 (0,017 %) | 697 | 697/799.818 (0,087 %) |
    | `Off` sau | **0** | 4.547.228 | 868 (0,019 %) | 808 | 808/805.332 (0,100 %) |
    | `X4` trước | 29 (khẳng định tập) | 4.535.875 | 12.221 (0,269 %) | 2.854 | 2.887/3.198.706 (0,090 %) |
    | `X4` sau | **0** | 4.535.485 | 12.611 (0,277 %) | 3.245 | 3.281/3.220.773 (0,102 %) |
    | `Auto` trước | 0 | 575.553 | 1.983 (0,343 %) | 327 | 330/405.534 (0,081 %) |
    | `Auto` sau | 0 | 575.560 | 1.976 (0,342 %) | 320 | 323/407.893 (0,079 %) |

    Gradient (60, 65, 10), lọt scissor (9.305 và 1.647), ca có mực (1.754, 1.772, 229) và "chỉ qua nhờ khoảng trộn" không
    đổi. Tăng ở "không chắc" là đỉnh mới của phép cắt (`CLIP_SLACK`); không có `CLIP_SLACK` (`Exact` của `pathb7f1-diag1`):
    `Off` 740, `X4` 12.160. Thời gian (`pathb7f1-run3`, gồm chờ khoá GPU): 1x 83,8 s, 1,5x 96,0 s, 2x 112,7 s, 1,25x
    128,2 s (b7: 26,8–70,4 s; thêm phép dò và phép cắt).
  - **Phát hiện B** (nét `Round/Round` của lyon, b1 fix1 và b7): không đổi, vẫn chờ PM. Chỉ đổi cách so (mục 3 dưới).
  - **Sáu mục "nên sửa" của review** (mỗi mục kiểm trên mã thật trước khi sửa; cả sáu đúng; mục 8 cũng làm):
    - Mục 2. `nearest_boundary` đo cạnh của mọi lớp, cả lớp có scissor rỗng hay không chứa pixel, nên có thể xếp pixel đỏ
      vào lớp "cạnh ra ngoài đích" nhờ một cạnh không vẽ gì ở đó. Sửa: chỉ lớp có scissor chứa pixel. Test
      `nearest_boundary_ignores_layers_clipped_away_from_the_pixel`.
    - Mục 3. Oracle 2 so số mẫu lệch theo lớp và chiều, nên một mẫu lệch dời sang mẫu khác cùng lớp, cùng chiều vẫn xanh.
      Sửa: `KNOWN_ROUND_STROKE_MISMATCHES` ghi 22 danh tính (scale, ca, lớp, chế độ, x, y, chỉ số mẫu, chiều), so theo tập
      (`check_known_mismatches`). Test `known_mismatches_compare_identities_not_counts`. Lượt gate: 22 mẫu, đúng tập.
    - Mục 4. `MACON_PATH_RANDOM_CASE` sai dạng hay ngoài miền làm `only_case` trả `None` (chạy cả lô) hay chọn ca không tồn
      tại (bốn test xanh mà không so). Sửa: `parse_only` từ chối (panic có lý do); chạy một ca thì khẳng định đã so đúng
      `[1, 1, Auto ? 1 : 0]` ca ở (`Off`, `X4`, `Auto`). Test `only_case_rejects_out_of_range_values`.
    - Mục 5. Nhãn kiểu và nguồn màu ghi lúc sinh, trước bước cụm lớp (ghi đè màu, bỏ gradient), và gradient bị constructor
      từ chối rơi về màu đặc mà vẫn mang nhãn gradient. Sửa: nhãn tính từ lớp hợp lệ cuối cùng (`layer_features`); gradient
      bị từ chối thì sinh lại ca. Bộ sinh không đổi kết quả (2.574 lưới, 550.051 mẫu so ở Oracle 2 như b7); phủ: `linear`
      242, `radial` 253.
    - Mục 6. `dump` (đắt) chạy trước khi kiểm `CLASSIFY_LIMIT` và không có giới hạn riêng. Sửa: kiểm giới hạn trước, `dump`
      tối đa `DUMP_LIMIT` = 20 pixel.
    - Mục 7. Test ngoài miền đếm `seen` gộp hai chế độ (sàn 2 × 20), nên một lớp chỉ chạy ở một chế độ vẫn qua. Sửa: đếm
      theo (lớp, chế độ), sàn 20 mỗi chế độ. Số thật: 23 mỗi lớp ở mỗi chế độ, path lớn hợp lệ 22 (mục b7 ở trên đã sửa câu
      "46 lượt").
    - Mục 8. Tách `mod random` nội tuyến (2.518 dòng trong `path_tests.rs`) thành `path_tests/random.rs` (1.489 dòng),
      `random/generator.rs` (748), `random/reference.rs` (279), cạnh `random/leaving.rs` (388, mới ở fix1). Chỉ đổi
      `pub(super)` và `use`. Hàm `reference` của `path_tests` và hàm `reference` của Oracle 1 cùng đến qua hai glob, nên
      `random.rs` import tường minh `reference::reference`. Ghép ba tệp lại rồi `rustfmt` thì trùng từng byte với commit
      trước (kiểm cục bộ).
  - **Đỏ trước, xanh sau.** Mỗi sửa có đột biến đưa lại hành vi cũ (dưới). Đột biến làm đỏ đúng test mới; trên mã cuối các
    test đó xanh. C2 (Oracle 1 so với mô hình không cắt) cho lại đúng 42 pixel của b7 (1x 10, 1,25x 7, 1,5x 21, 2x 4).
  - **Đột biến (kit thủ công như b7, lượt `pathb7f1-mut1`; cây chép từ worktree trước khi chia commit: mã như `48ad459`,
    chỉ khác một doc của `CLASSIFY_LIMIT`).** Bộ test chạy là `offscreen::path_tests::random::`, build dev. Đối chứng 14 qua, 1 ignored (lib `random::`), 2/2 (tích hợp). **14/14 đột biến làm đỏ**, `ORIG_LEFT=0`:
    - C1 (tham chiếu bỏ bước cắt ở mọi chế độ, `path_ref.rs`): `leaving_edge_minimal_case` đỏ ở `assert!` "ca tối giản phải
      phân biệt hai mô hình" (cả ba mô hình ra `[213, 123, 26, 255]`); bốn test Oracle 1 dừng ở `panic!` của phép dò
      ("không tìm được tam giác phân biệt ở d=2 Off"): đỏ có lý do, nhưng ở `panic!`, không ở `assert*!`.
    - C2 (Oracle 1 bỏ phán quyết phép dò, luôn so với mô hình không cắt): bốn test Oracle 1 đỏ ở `assert!` cuối, 42 pixel.
    - C3 (`nearest_boundary` không lọc theo scissor): test mục 2 đỏ ở `assert_eq!` ("scissor không chứa pixel": 0 thay vì
      ∞).
    - C4 (so tập lệch theo số lượng): test mục 3 đỏ ở `assert!` "đổi chỗ cùng lớp, cùng chiều".
    - C5 (`parse_only` không kiểm miền): test mục 4 đỏ ở `assert!` "phải bị từ chối".
    - PA-1, PA-2: Oracle 2 đỏ ở `assert!` mẫu lệch ở tô hay nét không `Round/Round` (18.953 và 33 mẫu, như b7). Oracle 1 nay
      xanh với PA-2 ở mọi scale (cùng lưới); ở b7 nó đỏ ở 1,25–2x chỉ vì tập pixel cạnh ra ngoài đích đổi.
    - PA-3: Oracle 1 bốn scale (1x 61.225 pixel), và H3 đỏ ở `assert_eq!` (1x ca 2 đỉnh 0).
    - PA-10: Oracle 1 bốn scale (1x 126.902 pixel). PA-11: Oracle 1 bốn scale (1x 3.013). PA-12: Oracle 1 bốn scale (1x
      14.132).
    - PA-16: bốn test Oracle 1 đỏ ở `assert!` "render phải Ok"; tích hợp đỏ ở `assert_eq!` bộ đếm `[1, 1, 0, 0, 0]`.
    - PA-25: phép dò cắt đỏ ở `assert!` (adapter không khớp một mô hình) ở 1,25x, 1,5x, 2x; 1x cũng đỏ (dòng panic bị
      giới hạn in của kit cắt); H3 đỏ ở `assert_eq!`; ca tối giản đỏ ở `assert!` thứ hai.
    - Thêm (đầu nét `Round` thành `Butt`): Oracle 2 đỏ ở `assert!` so danh tính.
  - **Từng commit trung gian** (`pathb7f1-stages1`): chép tệp đổi của từng commit từ `16bc9f8` đến `b5d21b8` lên cây
    `b3589bc`, rồi `cargo fmt --check` và `cargo clippy --workspace --all-targets --locked -D warnings`: 7/7 sạch
    (`STAGES_RC=0`).
  - **API công khai:** `git diff b3589bc -- crates` không thêm hay bỏ dòng `pub` công khai nào; chỉ `pub(crate)` trong
    `path_ref` (`cfg(test)`), re-export `cfg(test)` ở `gpu/mod.rs`, và `pub(super)` của các mô-đun test. Mã sản phẩm không
    đổi hành vi nên **không chạy A/B `rt1_ab`**.
  - **Lượt remote-check** (`REMOTE_EXIT` là mã của lệnh cuối; lệnh có `| grep` thì đọc kết quả ở dòng test):
    `pathb7f1-diag1` (quét và ba mô hình; HANG ở d = 1.000 do đối chứng), `pathb7f1-run2` (có `CLIP_SLACK`; HANG ở
    d = 10.000; phép dò ở d = 10.000 không phân biệt được), `pathb7f1-run3` (cổng nghiêm: 14 qua, 0 đỏ, 1 ignored; số ở
    trên), `pathb7f1-run4` (clippy đỏ sau khi tách: `reference` mơ hồ giữa hai glob; tích hợp 2/2), `pathb7f1-run5` (sau
    sửa: lib `offscreen::path_tests` 41 qua, 0 đỏ, 1 ignored; số Oracle 1 trùng `run3`), `pathb7f1-mut1` (0),
    `pathb7f1-stages1` (0), `pathb7f1-gate1` (0, `GATE_ALL_OK`).
  - **Gate.** `pathb7f1-gate1` (`REMOTE_EXIT=0`, in `GATE_ALL_OK`; cây ở `03672ed`, trước commit ghi mục này, chỉ khác
    `changes/WP-PATH.md`): fmt `--check`, clippy `--workspace --all-targets --locked -D warnings`, doc `-D warnings`,
    `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture`, boundaries ("Ranh giới kiến trúc: OK"), unittest
    `tools` (282 OK), CODEMAP `--check` (khớp), `check_user_docs` (OK), wasm `cargo check` và `cargo check --tests` với
    `-D warnings`, nối bằng `&&`, không lọc qua grep. 37 nhóm test: 1.576 qua (b7: 1.571, cộng 5 test lib mới), 0 đỏ, 33
    ignored (cộng phép quét). Không dòng `FAILED`, không `Traceback`; 31 dòng `panicked`, 17 dòng `error[E…]` (doctest
    `compile_fail`): như b7. `SKIPPED-CAPABILITY` 15, `standard=yes` 16, `standard=no` 0, `UNMEASURED-MODEL-GAP` 0; 16
    dòng `path-random-clipping` (4 test × 4 ô, mọi ô `Exact`). Số Oracle 1 giống từng chữ số `pathb7f1-run3`; Oracle 2:
    22 mẫu đúng tập, 21,5 s; H3 122.224 đỉnh; ngoài miền 23 mỗi lớp ở mỗi chế độ (path lớn hợp lệ 22). Thời gian bốn test
    Oracle 1 (cả workspace song song, gồm chờ khoá): 1x 101,9 s, 1,5x 116,0 s, 2x 133,3 s, 1,25x 149,8 s.
  - **Chưa kiểm ở fix1:** số của phép dò cắt trên lavapipe và WARP của CI (chạy, nhưng chỉ đọc được khi có log; WARP không
    `--nocapture`); GPU thật (RTX, #116); toạ độ đỉnh ngoài đích > 1.000 px (cận `CLIP_SLACK` lớn dần, phép dò không chạy
    ở đó; Oracle 1 dựa vào mẫu không chắc); mã Mesa của bước cắt không đọc được (mô hình rút từ số đo, không từ mã nguồn);
    C1 ở bốn test Oracle 1 dừng ở `panic!` của phép dò, không ở `assert*!`; thời gian trên CI của bước lib `gpu-linux`
    (home1 thêm khoảng 60 s mỗi test). Các mục "chưa kiểm" của b7 vẫn còn, trừ tập pixel cạnh ra ngoài đích (đã giải).
- 2026-12-19, **b7 fix2: bỏ `#[ignore]` của phép quét, `assert!` trong phép dò, dòng kết luận của phép dò; chỉ test.**
  Nhánh `feat/wp-path-b7` tiếp `b11365b`, chưa push. Chỉ đổi `random/leaving.rs` (cộng CODEMAP); mã sản phẩm không đổi,
  không golden mới, không đổi `ci.yml`, Cargo, deny, `rust-toolchain.toml`.
  - **Mục 1. Bỏ phép quét `leaving_edge_distance_sweep` (`#[ignore]`, chẩn đoán tạm của fix1).** Xoá test, `SWEEP`,
    `SWEEP_TRIANGLES`, `SWEEP_CONTROL_MAX` và tham số `dy` của `triangle_list` (chỉ đối chứng của phép quét dùng). Giữ
    `leaving_triangle`, `quarter`, `frame_of`, `gpu_pixels`, `MODELS`: phép dò và ca tối giản dùng chúng. H3
    (`product_vertices_equal_reference_ndc`) không dùng hàm nào của phép quét; không có phần chung nào phải tách. Số đo
    của phép quét ở mục b7 fix1 (bảng H1) không đổi. Số `ignored` của cổng: 33 (fix1) → **32**, như b7.
  - **Cách tái hiện phép quét H1** (dựng lại thành test tạm khi cần, không commit; mã gốc ở `random/leaving.rs` của
    commit `b11365b`):
    - Hai renderer `Msaa::Off` và `Msaa::X4` (`renderer_at`, `prefer_software`); đích 128 × 128, scale 1, nền
      `BACKGROUND`. Tham chiếu: `frame_of(list, 1.0, target, mode, clipping)` với `Mode::Aliased`/`Mode::Msaa4`, so bằng
      `Frame::compare` với ảnh GPU.
    - d (px trên mép trên) ∈ {0,5; 2; 10; 100; 1.000}; 150 tam giác mỗi d; hạt `Rng::new(0x5eed_b007_f1c0_0000 ^
      d.to_bits())` (PRNG của `random/generator.rs`), một luồng cho cả hai chế độ (mỗi tam giác vẽ ở `Off` rồi `X4`).
    - `leaving_triangle(rng, d)`: rút theo thứ tự `a.x`, `a.y`, `b.x`, `b.y`, `apex.x`; `a`, `b` =
      (`quarter(U[8, 120))`, `quarter(U[24, 120))`), đỉnh thứ ba = (`quarter(U[8, 120))`, `quarter(−d)`), với
      `quarter(v) = (⌊256·v⌋ + 0,25)/256` (cách nút và điểm giữa hai nút đúng 1/4 nút). Tô `FillRule::NonZero`, mực
      `golden_cpu::PATH_INK`, `polygon` ba đỉnh, toạ độ đổi sang `f32` (chính xác).
    - Mỗi tam giác, mỗi chế độ, mỗi mô hình (`Clipping::None`, `Exact`, `Float`): cộng số pixel ngoài dung sai, số tam
      giác có pixel ngoài dung sai và số pixel loại (`excluded`).
    - Đối chứng dời vào trong (chỉ d ≤ 100): cùng tam giác dời xuống `⌈d⌉ + 16` px (phép dời nguyên, chính xác) trên
      đích 128 × (128 + `⌈d⌉ + 16`), so với `Clipping::None`; mọi đỉnh trong đích nên phải 0 lệch.
    - Một dòng mỗi (d, chế độ): `MEASURED leaving-sweep d=… mode=… triangles=150 (fail_px, fail_triangles,
      excluded_px): none=… exact=… float=… control_inside_none=…`.
    - **Treo, đã bỏ:** đối chứng ở d = 1.000 (đích cao 1.144 px ở 4 mẫu) vượt watchdog 300 s ở build dev (lượt
      `pathb7f1-diag1`), nên đối chứng chỉ chạy d ≤ 100; d = 10.000 cũng vượt watchdog (`pathb7f1-run2`), và ở đó cận
      `CLIP_SLACK` làm mọi mẫu phân biệt thành không chắc, nên bỏ khỏi dải. Chạy lại phải giữ hai giới hạn này.
  - **Mục 2. Phép dò không tìm được tam giác thì đỏ ở `assert!`.** `unwrap_or_else(|| panic!(..))` thành
    `assert!(found.is_some(), "phép dò cắt: không tìm được tam giác phân biệt ở d=… …")` (cùng thông báo). Chạy lại riêng C1
    (lượt `pathb7f2-c1`; bản chép ngoài worktree của `d295591`, đột biến `if clipping == Clipping::None` thành `if true ||
    …` trong `Raster::from_pixels_clipped`; bộ `offscreen::path_tests::random::`, build dev): 9 qua, **5 đỏ, cả năm ở
    `assert!`**. Bốn test Oracle 1 dừng ở `leaving.rs:120` ("không tìm được tam giác phân biệt ở d=2 Off"); ca tối giản ở
    `leaving.rs:277` ("ca tối giản phải phân biệt hai mô hình ở (64, 56)"). Mục "chưa kiểm" tương ứng của fix1 đã giải.
  - **Mục 3. Dòng kết luận của phép dò trên mọi adapter.** `clipping_on` in, trước `assert!` cuối, một dòng
    `MEASURED path-clip-probe adapter="…" clips=<true|false|unknown> verdicts=[…] failures(none,exact)=[d=2/Off:[…] …]`
    (`true`: cắt theo khối cắt, `false`: không cắt, `unknown`: bốn phán quyết không cùng một mô hình, test đỏ ngay sau
    dòng đó). Không đổi logic chọn mô hình. Yêu cầu ghi `eprintln!`, nhưng kiểm trên mã thật thấy không đủ: job `check`
    Windows (WARP) chạy `cargo test --workspace --locked` không `--nocapture` (`ci.yml`), libtest giữ lại `eprintln!`
    của test qua, nên WARP sẽ vẫn không có số. Dòng này ghi thẳng vào stderr của tiến trình bằng `scissor_probe::line`
    (cách WP-MSAA b0 đã dùng cho cùng lý do); các dòng `MEASURED path-random-clipping` của từng ô vẫn là `eprintln!`.
    Bước tóm tắt của job `gpu-linux` gom mọi dòng `MEASURED` nên dòng mới cũng vào step summary của lavapipe. Kiểm
    `pathb7f2-run1` (lib `offscreen::path_tests::random::` **không** `--nocapture`): dòng hiện 4 lần (mỗi test Oracle 1
    một lần), `clips=true`, mọi ô `[1, 0]`; 14 qua, 0 đỏ, 0 ignored.
  - **Commit:** `828621e` (bỏ phép quét), `8f72ca7` (`assert!`), `d295591` (dòng kết luận), `96b817a` (CODEMAP), và
    commit ghi mục này. Ba commit đầu chia từ một lần sửa bằng cách stage bản trung gian; `pathb7f2-stages1` (cây
    `git archive 8f72ca7`, đặt lần lượt `leaving.rs` của `828621e` rồi của `8f72ca7`): fmt `--check` và clippy
    `--workspace --all-targets --locked -D warnings` sạch ở cả hai (`STAGE1_OK`, `STAGE2_OK`).
  - **API công khai:** `git diff b11365b -- crates` không thêm, bỏ hay đổi dòng nào có `pub` (kể cả `pub(super)`,
    `pub(crate)`). Mã sản phẩm không đổi nên **không chạy A/B `rt1_ab`**.
  - **Lượt remote-check:** `pathb7f2-run1` (0: fmt `--check`, clippy `-D warnings`, lib `random::` như trên;
    `REMOTE_EXIT` là của `grep` cuối, kết quả đọc ở dòng test), `pathb7f2-c1` (1: là của `grep -c` đếm 0 dòng
    `path-clip-probe`, đúng vì `assert!` của phép dò dừng trước dòng đó; 5 đỏ như trên), `pathb7f2-gate1` (0),
    `pathb7f2-stages1` (0).
  - **Gate.** `pathb7f2-gate1` (`REMOTE_EXIT=0`, in `GATE_ALL_OK`; cây ở `96b817a`, trước commit ghi mục này, chỉ khác
    `changes/WP-PATH.md`): fmt `--check`, clippy `--workspace --all-targets --locked -D warnings`, doc `-D warnings`,
    `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture`, boundaries, unittest `tools` (282 OK), CODEMAP
    `--check` (khớp), `check_user_docs` (OK), wasm `cargo check` và `cargo check --tests` với `-D warnings`, nối bằng `&&`.
    37 nhóm test: 1.576 qua (như fix1), 0 đỏ, **32 ignored** (fix1: 33). Không dòng `FAILED`, `Traceback`, `SKIPPED:`,
    `HANG:`, `UNMEASURED-MODEL-GAP`; 31 dòng `panicked`, 17 dòng `error[E…]` (doctest `compile_fail`): như fix1.
    `SKIPPED-CAPABILITY` 15; 16 dòng `path-random-clipping` (mọi ô `Exact`); 4 dòng `path-clip-probe`, cùng nội dung
    (`clips=true`). Ca tối giản `failures(none,exact,float)=[1, 0, 0]`, H3 122.224 đỉnh, như fix1. Các dòng
    `MEASURED path-random` đã xem (1x ba chế độ, 1,5x ba chế độ, 2x `Off`) đều `failures=0`; không so từng chữ số với
    `pathb7f1-run3`.
  - **Chưa kiểm ở fix2:** dòng `path-clip-probe` trong log CI thật của lavapipe và WARP (cần CI chạy sau khi push;
    WARP: dòng ghi thẳng phải hiện dù không `--nocapture`, đã kiểm cách đó trên home1 chứ chưa trên Windows); số Oracle 1
    của gate chưa so từng chữ số với fix1. Các mục "chưa kiểm" khác của fix1 vẫn còn.
- 2026-12-19, **b7 fix3: sửa theo review pathb7-r2 (1 chặn, 5 nên sửa, 4 nhỏ); chỉ test và tài liệu.** Nhánh
  `feat/wp-path-b7` tiếp `be9a29f`, chưa push. `graphics/path_ref.rs` là `#[cfg(test)]`, còn lại là module test, tài
  liệu và CODEMAP; mã sản phẩm không đổi, không golden mới, không đổi `ci.yml`, Cargo, deny, `rust-toolchain.toml`.
  Mỗi mục được kiểm trên mã thật trước khi sửa.
  - **Mục 1 (chặn): đúng, đã sửa.** `reference()` trộn mặt nạ `uncertain`/`near` của từng lớp trên cả đích, bỏ qua
    scissor của lớp: cạnh không chắc của một lớp nằm ngoài scissor vẫn loại pixel của lớp khác. Sửa: `Frame::draw_scissored`
    (`pub(crate)` trong module test) chỉ trộn mặt nạ trong scissor (nguồn ngoài scissor vẫn trong suốt như trước);
    `draw` gọi cùng thân với scissor rỗng. Test CPU hai lớp
    `uncertain_edges_outside_the_layer_scissor_do_not_mask_other_layers`: lớp A có cạnh không chắc ở x = 4,5 (`Off`) hoặc
    4,375 (`X4`) + 1/512, scissor [8, 0, 16, 16], đối chứng scissor cả đích; lớp B phủ kín. Cộng 10 vào kênh 0 của (4, 5):
    phán quyết phải là đúng [(4, 5)], pixel không bị loại. **Đỏ trước** (`pathb7f3-red1`: `X4` cho `[]` thay vì
    `[(4, 5)]`), xanh sau. Oracle 1, 2.000 ca, llvmpipe home1:

    | chế độ | excluded trước → sau | uncertain trước → sau | near_px trước → sau | pixel đỏ |
    |---|---|---|---|---|
    | `Off` | 868 → 812 | 808 → 752 | 805.332 → 738.318 | 0 → 0 |
    | `X4` | 12.611 → 12.401 | 3.245 → 3.031 | 993.673 → 910.782 | 0 → 0 |
    | `Auto` (256 ca) | 1.976 → 1.948 | 320 → 291 | 126.325 → 113.181 | 0 → 0 |

    `gradient` (60/65/10), `leak` (0/9.305/1.647), `inked`, `interval_only` (11.854/12.577/3.541) không đổi.
  - **Mục 2: mô tả đúng, cách sửa đề xuất bác.** `Clipper::triangle` coi đỉnh nằm trên mặt cắt (`d = 0`) là "khác phía"
    và sinh đỉnh trùng (t = 0 khi vào, t = 1 khi ra) cùng tam giác suy biến. Không đổi: dấu chép theo bộ cắt của thiết bị
    (`DIFFERENT_SIGNS` của Mesa, `x·y ≤ 0 && x − y ≠ 0`; **chưa đối chiếu mã nguồn Mesa**, không tải được), phủ không
    đổi (tam giác suy biến không phủ mẫu), đỉnh trùng mang `CLIP_SLACK` tính cả đỉnh cha vì GPU tính `out + 1·(in − out)`
    bằng `f32` có thể lệch; giá là thêm cạnh biên (thận trọng, chỉ loại thêm). Đếm tạm trong `pathb7f3-red1`: 2.574 lớp
    bị cắt, **0** lần đỉnh nằm đúng mặt cắt trong 2.000 ca. Ghi lý do vào rustdoc và thêm test mô tả hành vi
    `clipping_a_vertex_on_a_plane_keeps_the_coverage` (một đỉnh trên mặt x = W; hai tam giác chung cạnh cắt qua mặt: đỉnh
    chung một nút, cạnh chung vẫn `Interior`, bội phủ tối đa 1). Test xanh trên mã cũ (mô tả, không phải sửa lỗi); đột
    biến F2 (dấu nghiêm `d·d_prev < 0`) làm nó đỏ.
  - **Mục 3: đúng, đã sửa.** Test cũ qua cả khi bỏ `if !many`. Không dựng được ca thật (pha trong suốt giữ nguyên
    mid/lo/hi; ≤ 2 lần trộn thật cho ≤ 2 mã), nên test giả số lần trộn: khung gốc so thẳng không lỗi và `interval_only` =
    1, rồi `forged.blends[tâm] = MAX_BLENDS_AT_TOLERANCE` phải làm `judge` đỏ đúng ở (1, 4). Đột biến F3 (`if !many &&
    many`) bị bắt.
  - **Mục 4: đúng, đã sửa.** `run_scale` thoát sớm khi `MACON_PATH_RANDOM_CASE` chọn scale khác, nên `--exact …at_1x`
    với `1:66` xanh sau 0,00 s mà không vẽ gì (`pathb7f3-red1`). Bốn test scale nay bỏ qua bộ chọn (in một dòng nhắc) và
    luôn vẽ đủ 500 ca (`pathb7f3-green1`: 75,76 s); bộ chọn chỉ áp dụng cho test mới `random_selected_case` (không đặt
    biến thì in và về; `1:66` vẽ ca 66 ở 1,25x: `Off` 1 ca, `X4` 1 ca, `Auto` 0). Thông báo tái hiện ghi tên test này.
  - **Mục 5: đúng, đã sửa.** Thủ phạm lỗi render là `chunk[0]` dù đã chọn ca; nay là `Culprit::Render(ca đã vẽ)` (chỉ
    ca được chọn khi có bộ chọn), và lỗi `drawn_samples` cũng ghi thủ phạm. Test `render_failures_name_the_drawn_cases`.
    Không có lượt đỏ trước (hàm mới); F5a (`drawn[0]`, tức hành vi cũ) và F5b (bỏ lọc theo ca chọn) bị bắt. Mục 4 và 5
    cùng một commit (cùng hàm `run_scale`).
  - **Mục 6: đúng, đã sửa.** Nhãn `lattice` và `half-snap` gắn lúc sinh, trước khi biến đổi/lượng tử cuối, nên sai với
    điểm thật (ca 4 ở 1x, `Star`, gắn `lattice` mà điểm cuối không trên lưới). Nay tính từ đoạn cuối của lớp
    (`layer_features`, `counted_tags`). Test `quantization_tags_match_the_final_points`: **đỏ trước**, xanh sau. Đếm của
    bộ sinh: `half-snap` 201 → 252, `lattice` → 333 (số trước bị cắt trong log, không ghi được).
  - **Mục 7: đúng, đã sửa.** `only_case` coi `NotUnicode` như chưa đặt. Nay `only_from` trả lỗi và `only_case` panic.
    Test `only_case_rejects_non_unicode_values` (hàm mới, không có lượt đỏ trước); F7 (`Err(_) => Ok(None)`, hành vi cũ)
    bị bắt.
  - **Mục 8: đúng, đã sửa thông báo.** So `KNOWN` theo đa tập (giữ), nhưng thông báo chỉ liệt kê thừa/thiếu theo tập nên
    lệch số lần in "thừa [], thiếu []". Nay thêm `(id, số tìm thấy, số đã biết)`. Test
    `known_mismatches_report_count_differences`: **đỏ trước**, xanh sau.
  - **Mục 9: đúng, tài liệu.** 3.14 và rustdoc module `path_ref` nay nêu bốn tiền đề (bản trước ghi "ba"); tiền đề 4
    (cắt theo khối cắt) chọn bằng phép dò `clipping_on` và chỉ áp dụng cho Oracle 1; các tham chiếu khác (golden,
    `path_tests`, `path_paint_tests`) dùng `Clipping::None`. Đã đo: llvmpipe home1; WARP, lavapipe CI, RTX chưa đo số.
  - **Mục 10: đúng, tài liệu.** Miền chính xác "δ ≤ 2^−9 ở ≤ 2^13 px" chỉ đúng cho đỉnh gốc. Đỉnh cắt có
    `CLIP_SLACK = 2^−19·M` (M tính cả đỉnh cha): ở M = 2^13 là δ_cắt = 2^−6 px = 4 nút, bán kính 5√2 nút, không có bảo
    đảm "luôn chắc". Tách hai trường hợp ở 3.14 và rustdoc `CLIP_SLACK`.
  - **Commit:** `874dc1d` (1), `7a5f4dc` (3), `7151f37` (8), `e7a7537` (7), `b051b69` (6), `fb13fe9` (4, 5), `ea67a07` (2),
    `062a7e6` (9), `b5947a1` (10), `b3262d9` (CODEMAP), và commit ghi mục này. Các commit chia từ một lần sửa; lượt
    `pathb7f3-stages1` (`git archive` từng commit trung gian s1–s9): fmt `--check` và clippy `--workspace --all-targets
    -D warnings` sạch ở cả chín (`STAGE_OK_s1` … `STAGE_OK_s9`).
  - **API công khai:** `git diff be9a29f -- crates` chỉ thêm `pub(crate) fn draw_scissored` (`path_ref`, `#[cfg(test)]`)
    và `pub(super) fn only_from` (module test); không mục `pub` nào. Mã sản phẩm không đổi nên **không chạy A/B `rt1_ab`**.
  - **Kit đột biến** (`pathb7f3-mutAB1`, bản chép `git archive b3262d9` ngoài worktree, build dev,
    `MACON_REQUIRE_GPU=1`, áp/hoàn từng đột biến, `ORIG_LEFT=0`). Đối chứng xanh (lib `random::` 20 qua; tích hợp
    `path_random` 2 qua; bộ CPU 17 qua).
    - 14 đột biến của fix1, **cả 14 đỏ ở `assert*!`**: C1 (5 đỏ, `leaving.rs` 120, 277), C2 (4, Oracle 1), PA01, PA02, X1
      (oracle winding), PA03 (5, gồm H3), PA10, PA11, PA12 (4, Oracle 1), PA16 (4 lib ở Oracle 3 "render phải Ok" + tích hợp
      `out_of_domain_paths_are_dropped_and_counted`), PA25 (6), C3, C4, C5.
    - 10 đột biến mới có tên, **9 đỏ ở `assert*!`**: F1 (`*dst |= v || …`, bỏ lọc scissor), F2, F3, F5a, F5b, F6a, F6b
      (gắn lại nhãn lúc sinh), F7, F8 (đa tập thành tập); thứ mười là F4 (dưới). *Sửa ở b7 fix4 (review pathb7-r3 mục
      12):* bản đầu ghi "12 đột biến mới, 11 đỏ"; kit và log gốc không được lưu nên con số đó không đối chiếu được, danh
      sách có tên chỉ có 10.
    - **F4** (gắn lại lệnh thoát sớm vào `run_all_cases`): **chỉ bắt được qua log**, không qua `assert*!` (`1:66`,
      `--exact …at_1x`: đối chứng 95,77 s, có dòng `cases=500`; đột biến 0,00 s, không dòng đó). Test không đặt được biến
      môi trường (`std::env::set_var` là `unsafe` ở edition 2024, crate `forbid(unsafe_code)`).
  - **Lượt remote-check:** `pathb7f3-red1` (0; `REMOTE_EXIT` là của `grep` cuối, 3 đỏ như trên), `pathb7f3-green1` (0;
    21 qua), `pathb7f3-stages1` (0), `pathb7f3-mutAB1` (0), `pathb7f3-gate1` (0).
  - **Gate.** `pathb7f3-gate1` (`REMOTE_EXIT=0`, in `GATE_ALL_OK`; worktree ở `b3262d9`, trước commit ghi mục này, chỉ
    khác `changes/WP-PATH.md`): fmt `--check`, clippy `--workspace --all-targets --locked -D warnings`, doc `-D warnings`,
    `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture`, boundaries, unittest `tools` (282 OK), CODEMAP
    `--check`, `check_user_docs`, wasm `cargo check` và `cargo check --tests` với `-D warnings`, nối bằng `&&`. 37 nhóm
    test: **1.583 qua** (fix2: 1.576; thêm 7 test mới), 0 đỏ, **32 ignored**. 0 dòng `FAILED`, `Traceback`, `SKIPPED:`,
    `HANG:`, `UNMEASURED-MODEL-GAP`; 31 dòng `panicked`, 17 dòng `error[E…]` (doctest `compile_fail`),
    `SKIPPED-CAPABILITY` 15: như fix2. 16 dòng `path-random-clipping`, 4 dòng `path-clip-probe` (`clips=true`, mọi ô
    `[1, 0]`). Ba dòng Oracle 1 `scale=all` có cùng excluded/uncertain/near_px như `pathb7f3-green1` (bảng mục 1); trường
    `failures` bị cắt khỏi dòng in, nhưng bốn test Oracle 1 qua (chúng `assert!` không có pixel ngoài dung sai).
  - **Chưa kiểm ở fix3:** mã nguồn bộ cắt của Mesa (mục 2 dựa trên trí nhớ); dòng phép dò trên WARP và lavapipe CI (như
    fix2); F4 chỉ bắt bằng log; nhánh thủ phạm `drawn_samples` chưa gặp lỗi GPU thật; mục 5 và 7 không có lượt đỏ trước
    (bằng chứng là đột biến khôi phục hành vi cũ).
- 2026-12-19, **b7 fix4: vòng sửa cuối sau review Codex pathb7-r3** ("CẦN SỬA TRƯỚC KHI MERGE", không chặn: 8 nên sửa, 4
  nhỏ; mọi mục ở chất lượng test và oracle). Nhánh `feat/wp-path-b7` tiếp `bae59bd`, chưa push. Chỉ module test
  `offscreen/path_tests/random*`, tài liệu và CODEMAP; mã sản phẩm không đổi, không golden mới, không `#[ignore]` mới,
  không đổi `ci.yml`, Cargo, deny, `rust-toolchain.toml`. Mỗi mục kiểm trên mã thật trước khi sửa. Lượt đỏ-trước
  (`pathb7f4-red1`) chạy trên bản chép `bae59bd` ngoài worktree cộng test đỏ-trước tạm (không commit) và các đột biến
  "khoảng trống" G1, G2, M10 (áp lên mã cũ để đo khoảng trống của oracle cũ).
  - **Tách module (nhận xét bảo trì của Codex).** Oracle 2 và 4 (làm phẳng, khoảng cách, số vòng quấn, lưới tô/nét,
    `layer_bounds`) cùng hai test `known_mismatches_*` dời nguyên khối sang `random/winding_oracle.rs` (commit riêng, chỉ
    dời; năm hàm hình học và `Sub` thành `pub(super)` vì Oracle 1 và nhãn hình dùng chung). `random.rs`: 1.784 → 1.661
    dòng sau mọi mục.
  - **Mục 1: đúng, đã sửa.** Không có cổng "có pixel được so" cho từng ảnh, và khi chạy một ca cổng mực 85 % bị bỏ: G1
    (mặt nạ loại của `judge` thành `g || l || true`, mọi pixel bị loại) trên mã cũ với `1:66` **xanh** (`pathb7f4-run2`:
    `compared=0 excluded=12800` ở `Off` và `X4`). Sửa: `assert!(compared > 0)` cho mọi ảnh (cả lần chạy một ca), kèm
    lệnh tái hiện; khi chạy một ca in `MEASURED path-random-selected-ink … status=` `inked` / `no-ink` (tham chiếu không
    phủ mẫu nào của ca: ca rỗng hợp lệ) / `ink-all-excluded` (`case_ink`, `ink_status`, test
    `case_ink_tells_an_empty_case_from_a_masked_one`, hàm mới nên không có lượt đỏ trước). `1:66` báo `inked`
    (1.454/1.454 px ở `Off`, 1.498/1.498 ở `X4`); `0:3` báo `no-ink` ở cả ba chế độ.
  - **Lỗi test có sẵn từ b7, phát hiện khi làm mục 1.** `MACON_PATH_RANDOM_CASE=0:3 random_selected_case` đỏ ở
    `problems`: `Auto` của ca rỗng chạy riêng vẽ pass 1 mẫu, test đòi `[4]`. Đúng hành vi sản phẩm: `Auto` chỉ xin 4 mẫu
    cho lớp có lượt path (3.10, `requested_samples`), mà mọi path của `0:3` bị cull nên lần vẽ không có lô nào. Đỏ trên
    `bae59bd` (`pathb7f4-red1`, lượt G1 với `0:3`; G1 không chạm số mẫu) và trên cây mới trước sửa. Sửa trong test: số
    mẫu mong đợi của `Auto` là 1 khi `FrameWork::batches == 0` (`draw_list` trả thêm `FrameWork` của `render_attempt`).
    Sau sửa `0:3` xanh. Lô đủ 8 ca không gặp vì luôn có lô path.
  - **Mục 2: đúng, đã sửa.** Cổng cũ chỉ `tally[2].cases > 0` và cổng mực chỉ cho `Off`, `X4`: G2 (`Auto` 1 lần vẽ thay
    vì 8) trên mã cũ **xanh** (`pathb7f4-red1`). Sửa: `assert_eq!` số ca `[500, 500, AUTO_CASES]` với `AUTO_CASES =
    min(500, AUTO_RENDERS·PER_RENDER) = 64`, và cổng mực 85 % cho cả ba chế độ. Rustdoc `Tally::inked` ghi rõ đếm độ phủ
    của **tham chiếu CPU** không bị loại, không đo mực trên ảnh GPU. `Auto` inked theo scale: 56, 57, 58, 58 / 64 (1x là
    87,5 %, sát ngưỡng; seed cố định nên tất định, đổi bộ sinh thì phải xem lại).
  - **Mục 3: đúng, đã sửa.** `{n/k}` với `gcd(n, k) > 1` (vd. `{6/2}`: `0, 2, 4, 0, 2, 4`) đi lặp đa giác nhỏ, không tự
    cắt, mà vẫn gắn `star`. Đo trên mã cũ: 96/295 lớp đầu gắn `star` không tự cắt. Giữ hình (ca suy biến hợp lệ: cạnh
    trùng, số vòng quấn 2); nhãn tính từ hình học của đoạn cuối (`shape_tags`, `crosses_itself`): `star` hay
    `star-repeated`. Thứ tự đỉnh tách thành `star_order`. Test `shape_tags_follow_the_geometry`: **đỏ trước** (test tạm
    trên mã cũ), xanh sau.
  - **Mục 4: đúng, đã sửa.** Bán kính, số cạnh, góc quay của từng vòng của `Holes` chọn độc lập nên vòng trong có thể cắt
    vòng ngoài. Mã cũ: 73/301 lớp đầu gắn `holes` mà vòng không lồng (54 trong đó gắn cả `holes-both-directions`). Giữ
    hình; nhãn `holes` (+ `holes-both-directions` theo dấu diện tích) chỉ khi mỗi vòng nằm hẳn trong vòng trước
    (`rings_nested`: số vòng quấn ≠ 0, cách > `τ_o`, không cạnh nào cắt), không thì `holes-crossing`. Cùng test mục 3
    (**đỏ trước**). Đếm mọi lớp hợp lệ của 2.000 ca sau sửa: `holes` 289, `holes-both-directions` 179, `holes-crossing`
    96, `star` 251, `star-repeated` 124 (bộ sinh cũ gắn `holes` 385, `holes-both-directions` 248).
  - **Mục 5: đúng, đã sửa.** `render` lỗi chỉ in `{:?}` của lỗi. Nay `draw_checked` nhận `Drawing` (scale, chế độ, số
    lần vẽ, các ca đã vẽ) và đưa vào thông báo cùng `reproduce` (lệnh từng ca và lệnh cả scale). Test GPU
    `render_errors_carry_the_drawing_context`: lỗi thật của `render_attempt` (scale 0 ⇒ `Error::InvalidSize`), đối chứng
    cùng list ở scale của ca `Ok`. Hàm mới, không có lượt đỏ trước; bằng chứng là đột biến N5.
  - **Mục 6: đúng, đã sửa.** Pixel đỏ chỉ quy cho `hit.first()`. Nay `pixel_candidates` giữ mọi ca phủ pixel (không ai
    phủ: ca của ô, rồi cả lần vẽ), `Culprit::Cases` liệt kê lệnh từng ứng viên, và mọi phần tái hiện kèm lệnh cả scale
    (`repro_scale`, tên test `scale_test`, `--exact`) vì có lỗi chỉ hiện khi vẽ cả lô. `run_all_cases` bỏ tham số tên
    test (suy ra từ `scale_test`, nên lệnh cả scale luôn gọi đúng test). Mở rộng `render_failures_name_the_drawn_cases`.
  - **Mục 7: đúng, đã sửa.** `Reference::uncertain` cộng số của từng lớp nên mẫu thuộc hai lớp cùng ca bị đếm hai lần.
    Nay hợp mặt nạ theo mẫu (OR, như `Frame`) rồi mới đếm. Test `case_uncertainty_counts_overlapping_layers_once`:
    **đỏ trước** (`X4`: số của ca `(34, 554)` khi hợp mặt nạ là `(18, 338)`), xanh sau. Số này chỉ vào `worst_case` của
    dòng in, không vào phán quyết; `worst_case` của 2.000 ca không đổi (`Off` 1/5, `X4` 1/18, `Auto` 4/246).
  - **Mục 8: đúng, đã sửa.** `leaving_edge_minimal_case` chấp nhận khớp "một trong hai mô hình", không đối chiếu phép dò.
    Nay chạy tiền đề 1 (`require_standard_positions`) và `clipping_on` trên cùng device trước, rồi đòi ảnh khớp đúng mô
    hình phép dò chọn (3.14 đã cập nhật). **Ca khoá hành vi**: llvmpipe home1 cho phép dò và ca tối giản cùng `Exact`
    nên không có lượt đỏ thật; đột biến N8 (ép `Clipping::None`) bắt.
  - **Mục 9: đúng, tài liệu.** Mã nới `w·scale` mỗi phía (cả bề rộng nét), rustdoc ghi "nửa". Sửa rustdoc
    `layer_bounds` (dư cho đầu nét vuông `w/2·√2`); mã giữ.
  - **Mục 10: đúng, đã sửa.** `describe` chứa chỉ số ca nên `assert_ne!(describe(317), describe(318))` luôn đúng: M10
    (hạt bỏ chỉ số từ 300) trên mã cũ **xanh**. Thêm `Case::content()` (không chỉ số, không scale); test so `content` của
    317 với 325 (cùng ô, nên chỉ hạt làm chúng khác) và khẳng định cùng ô.
  - **Mục 11: đúng, đã sửa.** `Rng::new(seed | 1)` xoá bit 0 nên `^ m` cho `Off` và `X4` cùng một luồng. Nay `m` vào bit
    32 (`probe_seed`). Test `probe_modes_draw_from_independent_streams`: **đỏ trước** ("d = 2: hai chế độ cùng một
    luồng"), xanh sau. Phép dò nay vẽ ở `X4` tam giác khác `Off`; cả bốn phán quyết vẫn `Exact` (`clips=true`).
  - **Mục 12: đúng, tài liệu.** Sửa câu kit của fix3 (trên): danh sách có tên là 10 đột biến, 9 đỏ ở `assert*!`, F4 chỉ
    qua log; con số "12/11" không đối chiếu được vì kit và log gốc không lưu.
  - **Oracle 1** (2.000 ca, llvmpipe home1, `pathb7f4-red1` cây cũ và cây mới, `pathb7f4-run2` cây cuối): **0 pixel
    đỏ** ở cả ba chế độ; số loại không đổi trước → sau (không mục nào đổi phép so):

    | chế độ | excluded trước → sau | uncertain | inked | pixel đỏ |
    |---|---|---|---|---|
    | `Off` | 812 → 812 | 752 | 1.754/2.000 | 0 → 0 |
    | `X4` | 12.401 → 12.401 | 3.031 | 1.772/2.000 | 0 → 0 |
    | `Auto` (256 ca) | 1.948 → 1.948 | 291 | 229/256 | 0 → 0 |

  - **Thời gian** bộ `offscreen::path_tests::random::` (lib, llvmpipe home1, `--nocapture`): cũ 132,38 s (`bae59bd` cộng
    ba test đỏ-trước tạm, 23 test), mới 125,93 s (`pathb7f4-red1`) và 123,79 s (`pathb7f4-run2`, 25 test): không tăng.
    Test theo scale (cũ → mới, `red1`): 1x 87,8 → 79,5; 1,25x 132,4 → 125,9; 1,5x 99,4 → 92,2; 2x 118,6 → 112,7 s.
  - **Commit:** `4ebe5d3` (tách module), `68d3d60` (7), `dc7c2fa` (3, 4), `b74c25f` (10), `e0df8bb` (11), `3b0b1b9` (8),
    `1c5ab1c` (6), `7cd4c0a` (5), `2bd2993` (1, 2), `f53b74b` (lỗi `0:3`), `27aadea` (9), `e03025d` (CODEMAP), và commit
    ghi mục này; `8b3a9f9` (mục 10, sửa sau khi N10 sống sót, xem kit). Chia từ một lần sửa; lượt `pathb7f4-stages1`
    (`git archive` từng commit s01–s13): fmt `--check` và clippy `--workspace --all-targets --locked -D warnings` sạch ở
    cả 13 (`STAGE_OK_s01` … `STAGE_OK_s13`, `STAGES_ALL_OK`).
  - **API công khai:** `git diff bae59bd -- crates` chỉ thêm `pub(super)` trong module test (`Layer::kind`,
    `Case::content`, `star_order`, `Sub` và hai trường, `Sub::segments`, `flatten`, `segment_distance`, `distance_to`,
    `winding`); không mục `pub` nào. Mã sản phẩm không đổi nên **không chạy A/B `rt1_ab`**.
  - **Kit đột biến** (`pathb7f4-run2`, bản chép cây cuối trước khi chia commit, chỉ khác bản commit ở một dòng rustdoc
    gói lại và ở sửa N10 dưới; build dev, `MACON_REQUIRE_GPU=1`, áp/hoàn từng đột biến, mọi mẫu khớp đúng một chỗ,
    `ORIG_LEFT=0`). Đối chứng xanh: lib `random::` 25 qua (124,84 s), tích hợp `path_random` 2 qua. Phân loại theo chỗ
    panic trong `crates/macon-engine/src` của các test đỏ. 38 đột biến:
    - 14 của fix1, **13 `KILLED_ASSERT`**: C1 (`leaving.rs:128`, phép dò), C2, PA03, PA10, PA11, PA12 (`random.rs:809`,
      phán quyết Oracle 1; PA03 cả H3 `leaving.rs:353`), C3, C4, C5, PA01, PA02, X1 (`winding_oracle.rs` 455/476), PA25
      (H3 và phép dò). **PA16** ghi `KILLED_OTHER` chỉ do bộ phân loại: test lib đỏ ở `assert!` `random.rs:615` (render
      phải Ok, thông báo mục 5), còn test tích hợp `out_of_domain_paths_are_dropped_and_counted` đỏ ở
      `tests/offscreen/path_random.rs`, ngoài `src/` nên kit không ghi dòng. Lượt riêng
      `pathb7f4-pa16` (cây `8b3a9f9`): đỏ ở `assert_eq!` `tests/offscreen/path_random.rs:363` (bộ đếm `[1, 1, 0, 0, 0]`,
      mong đợi `[1, 0, 0, 0, 0]`). Vậy cả 14 đỏ ở `assert*!`.
    - 10 của fix3: 9 `KILLED_ASSERT` (F1, F2, F3, F5a, F5b, F6a, F6b, F7, F8); **F4 `SURVIVED`** như fix3 (chỉ bắt qua
      log: thời gian và dòng `cases=500`).
    - 14 mới của fix4 (mục 1, 2, 3, 4, 5, 6, 7, 8, 10, 11), **14 `KILLED_ASSERT`** sau sửa N10: N1 (G1 trên mã mới, cả
      `1x` và `1:66`: `random.rs:670`, "không pixel nào được so (12800 bị loại)"), N1b (`case_ink`), N1c (bỏ nhánh
      `Auto` không lô, `0:3`: "số mẫu của pass [1], mong đợi [4]"), N2 (G2 trên mã mới: `assert_eq!` số ca `random.rs:825`),
      N2b (`Auto` không ca mực: "chỉ 0/64 ca", `random.rs:831`), N3, N4 (`shape_tags`), N5, N6a, N6b, N7 ("mỗi mẫu của ca
      đếm một lần"), N8 ("phép dò chọn None nhưng ảnh GPU của ca tối giản không khớp"), N11, N10. **N10 sống sót ở lượt
      đầu** (`pathb7f4-run2`): test mục 10 so ca 317 với 325, mà 325 % `CLUSTER_EVERY` = 25 nên 325 là cụm, khác 317 vì
      loại chứ không vì hạt; câu "chỉ hạt làm chúng khác" của tôi sai. Sửa (`8b3a9f9`): so 317 với 333 (cùng ô, không cụm),
      khẳng định không ca nào là cụm, và đối chứng ca 333 dựng bằng hạt của 317 cho đúng nội dung ca 317. Lượt
      `pathb7f4-stages1` (cây `8b3a9f9`): đối chứng xanh; N10 đỏ ở `assert_eq!` `random.rs:1159` (dưới đột biến,
      `generate(2, 317)` dùng hạt của ca 300 nên khác ca dựng bằng hạt của 317).
    - Ngoài kit, khoảng trống của oracle cũ đo trên `bae59bd`: G1 (`1:66`), G2, M10 đều **xanh** (mục 1, 2, 10).
  - **Lượt remote-check** (`REMOTE_EXIT` đọc ở log; lệnh trong script nối bằng `;` có chủ đích nên mã là của lệnh
    cuối, kết quả đọc ở dấu `RC=`/`VERDICT`): `pathb7f4-red1` (0; 4 đỏ-trước như trên, G2/M10 xanh), `pathb7f4-run2`
    (0; fmt/clippy `CLIPPY_RC=0`, lib 25 qua, tích hợp 2 qua, `0:3` và `1:66` xanh, G1 cũ xanh, kit), `pathb7f4-stages1`
    (0), `pathb7f4-pa16` (0), `pathb7f4-gate1` (0).
  - **Gate.** `pathb7f4-gate1` (`REMOTE_EXIT=0`, in `GATE_ALL_OK`; worktree ở `8b3a9f9` cộng mục này chưa commit, chỉ khác
    `changes/WP-PATH.md`): fmt `--check`, clippy `--workspace --all-targets --locked -D warnings`, doc `-D warnings`,
    `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture`, boundaries, unittest `tools` (282 OK), CODEMAP
    `--check`, `check_user_docs`, wasm `cargo check` và `cargo check --tests` với `-D warnings`, nối bằng `&&`. 37 nhóm
    test: **1.588 qua** (fix3: 1.583; thêm 5 test mới), 0 đỏ, **32 ignored**. 0 dòng `FAILED`, `Traceback`, `SKIPPED:`,
    `HANG:`, `UNMEASURED-MODEL-GAP`; 31 dòng `panicked`, 17 dòng `error[E…]` (doctest `compile_fail`),
    `SKIPPED-CAPABILITY` 15: như fix3. 5 dòng `path-clip-probe` và 20 dòng `path-random-clipping` (fix3: 4 và 16; thêm
    một lần dò của ca tối giản), mọi dòng `clips=true`, mọi ô `[1, 0]`. Ba dòng Oracle 1 `scale=all`: excluded 812 /
    12.401 / 1.948, inked 1.754 / 1.772 / 229, `failures=0` (bảng trên).
  - **Chưa kiểm ở fix4:** mục 8 chỉ có llvmpipe (phép dò và ca tối giản cùng `Exact`); nhánh `Culprit::Cases` của pixel
    nhiều ca phủ và nhánh `draw_checked` chưa gặp lỗi GPU thật (chỉ test hàm thuần và lỗi `InvalidSize`); cổng mực
    `Auto` 1x sát ngưỡng (87,5 %); F4 vẫn chỉ bắt bằng log; các mục "chưa kiểm" của fix3 (mã nguồn Mesa, phép dò trên
    WARP và lavapipe CI) vẫn còn.
- 2026-12-19, **b8: kit đột biến (6.5).** Bảng đầy đủ, bản vá và chi tiết từng lần chạy:
  [`WP-PATH-mutations.md`](WP-PATH-mutations.md); kit [`WP-PATH-mutations/run.py`](WP-PATH-mutations/run.py), self-test
  [`WP-PATH-mutations/test_classify.py`](WP-PATH-mutations/test_classify.py) (34 test, không gọi cargo; 2 test dọn nhóm
  tiến trình chỉ chạy trên POSIX).
  - **Kit.** Tự chép cây vào thư mục tạm ngoài repo (bỏ `target`, `.git`), vá đúng một lần khớp mỗi điểm (kiểm mọi điểm
    trong bộ nhớ trước khi ghi), chạy riêng từng oracle dự kiến bằng `cargo test --exact` với `MACON_REQUIRE_GPU=1`,
    khôi phục và kiểm byte gốc, xoá bản chép. `KILLED` chỉ khi exit 101, đúng một test chạy và `FAILED`, panic ở dòng
    `assert!`/`assert_eq!`/`assert_ne!` trong mã test (mọi tệp `tests/`; ở `src/` phần `#[cfg(test)]` hay tệp có module
    khai dưới `#[cfg(test)]`, xét lên tới `lib.rs` bằng `tools/rust_scan.py`). `debug_assert*!` là `DEBUG_ASSERT_GAP`
    (không tính); `expect`/`panic!`, `assert*!` của mã sản phẩm, test in `SKIPPED` là `INFRA_ERROR`. Kit không có trong
    `ci.yml`.
  - **Đột biến:** 47 = 40 của bảng 6.5 (trừ PA-14, PA-27, PA-39, PA-41: lý do ở tệp kit, không kiểm ở b8) + 7 thêm
    (PA-45 đến PA-51). Đủ các vùng của nhiệm vụ: snap và luật hoà, vòng quấn và luật tô, ngân sách và cull
    (`paths_dropped`, `over_budget`), cache (trúng, thu hồi), `offset` và làm tròn 1/256, nét (join, cap, miter), gradient
    trên path, MSAA `X4`/`Auto` và đường P/F của `R`, bộ đếm so nội dung, scissor và clip.
  - **Kết quả** (home1, llvmpipe): `pathb8-mut3` và `pathb8-mut4` trên cây cuối: **47/47 `KILLED`**, nền 43/43 `PASS`, 51/51
    lần chạy oracle dự kiến `KILLED`, 0 `SURVIVED`, 0 `DEBUG_ASSERT_GAP`, 0 `INFRA_ERROR`, `KIT_STATUS=0`; 991 s và 948 s.
    `run.py --compare` hai log: `SAME=yes (0 differences)` (loại và chỗ panic của cả 94 lần chạy).

    | đột biến | vùng | oracle | kết quả |
    |---|---|---|---|
    | PA-31 | snap | `path_ref::tests::shared_diagonal_counts_each_centre_once` | `KILLED` |
    | PA-38 | snap | `path_ref::tests::edge_function_is_exact_at_the_coordinate_limit` | `KILLED` |
    | PA-45 | snap | `graphics::path::tests::fill_meshes_keep_one_orientation_after_snapping` | `KILLED` |
    | PA-37 | snap | `path_ref::tests::same_side_shared_edge_is_a_boundary_edge` | `KILLED` |
    | PA-11 | luật tô | `path_tests::folded_stroke_draws_triangles_of_both_orientations` (mới) | `KILLED` |
    | PA-1 | luật tô | `graphics::path::tests::even_odd_and_non_zero_differ_on_a_nested_same_direction_hole` | `KILLED` |
    | PA-2 | nét | `graphics::path::tests::stroke_width_scales_with_dpi_and_supports_thin_lines` | `KILLED` |
    | PA-46 | nét | `graphics::path::tests::stroke_line_area_depends_on_cap` | `KILLED` |
    | PA-47 | nét | `graphics::path::tests::miter_over_the_limit_becomes_a_bevel` | `KILLED` |
    | PA-5, PA-6 | cache | `gpu::path::tests::cache_key_separates_scale_and_style` | `KILLED` |
    | PA-7 | cache | `gpu::path::tests::cache_stays_within_cap_or_working_set` | `KILLED` |
    | PA-32 | cache | `gpu::path::tests::an_oversized_mesh_does_not_starve_the_next_path` | `KILLED` |
    | PA-29 | cache | `gpu::path::tests::failed_tessellation_is_cached_and_not_rerun` | `KILLED` |
    | PA-33 | cache | `gpu::path::tests::a_new_path_never_hits_a_dead_paths_entry` | `KILLED` |
    | PA-44 | cache | `gpu::path::tests::pinned_error_and_size_entries_are_charged` | `KILLED` |
    | PA-28 | ngân sách | `gpu::path::tests::frame_budget_defers_misses_and_counts_them` | `KILLED` |
    | PA-35 | ngân sách | `gpu::path::tests::a_changing_list_does_not_starve_an_old_miss` | `KILLED` |
    | PA-36 | ngân sách | `gpu::path::tests::new_paths_every_frame_still_stop_the_valve` | `KILLED` |
    | PA-17 | cull | `gpu::path::tests::culled_path_is_never_tessellated` | `KILLED` |
    | PA-18 | ngân sách | `gpu::path::tests::huge_path_gets_a_coarser_tolerance_not_an_error` | `KILLED` |
    | PA-34 | ngân sách | `graphics::path::tests::overlap_count_stops_at_the_remaining_budget` | `KILLED` |
    | PA-43 | ngân sách | `gpu::path::tests::a_miss_is_deferred_only_for_the_work_left` | `KILLED` |
    | PA-15, PA-16 | bộ đếm bỏ | `path_random::out_of_domain_paths_are_dropped_and_counted` (binary `offscreen`) | `KILLED` |
    | PA-3, PA-4 | offset | `gpu::path::tests::vertices_carry_the_offset_and_rebased_indices`, `path_tests::offset_moves_the_mesh_not_the_cache` | `KILLED` |
    | PA-48 | 1/256 | `path_ref::tests::fill_overlaps_at_odd_offsets_are_the_recorded_ones` | `KILLED` |
    | PA-25 | ghi đỉnh | `path_tests::path_cells_match_the_aliased_reference` | `KILLED` |
    | PA-8, PA-9 | ghi đỉnh | `path_tests::two_paths_share_one_draw_and_keep_colours` | `KILLED` |
    | PA-23 | gradient | `path_paint_tests::gradient_follows_the_offset` | `KILLED` |
    | PA-24 | gradient | `path_paint_tests::path_gradient_falls_back_to_colour` | `KILLED` |
    | PA-26 | gradient | `path_paint_tests::paint_buffer_with_31_bytes_left_drops_the_path` | `KILLED` |
    | PA-10 | màu | `path_tests::many_faint_layers_stay_in_the_blend_interval` | `KILLED` |
    | PA-40, PA-51 | tham chiếu trộn | `path_ref::tests::alpha_channel_is_stored_linear`, `path_ref::tests::blend_interval_contains_every_rounding` | `KILLED` |
    | PA-21, PA-42 | MSAA | `path_msaa_tests::auto_gives_attachments_only_to_path_layers` | `KILLED` |
    | PA-22 | MSAA | `path_msaa_tests::path_cells_match_the_msaa4_reference` | `KILLED` |
    | PA-49 | đường P/F | `gpu::retained::tests::root_samples_decide_the_retained_path`, `selector_branches` | `KILLED` |
    | PA-19 | damage | `path_tests::changed_path_in_segment_damages_only_its_bounds` | `KILLED` |
    | PA-20 | so nội dung | `path_tests::path_geometry_alone_damages_old_and_new_mesh_bounds`, `graphics::path::tests::equality_uses_the_id_first_then_the_content` | `KILLED` |
    | PA-50 | so nội dung | `path_tests::unchanged_path_arc_skips_content_compare` | `KILLED` |
    | PA-30 | damage | `path_tests::path_geometry_alone_damages_old_and_new_mesh_bounds` | `KILLED` |
    | PA-12, PA-13 | clip | `path_msaa_tests::path_clips_at_one_sample` (mới) | `KILLED` |

  - **Lượt trước và việc làm** (chi tiết ở tệp kit): `pathb8-mut1` nền đỏ vì oracle của PA-12 (bộ ngẫu nhiên 1x) in
    `SKIPPED-CAPABILITY` trên llvmpipe; `pathb8-mut2` 44/47, ba lần không `KILLED`:
    - PA-11 (`cull_mode: Back`) **sống** ở golden: lỗ test thật (chỉ bộ ngẫu nhiên bắt, lượt `pathb8-pa11`: bốn test
      `random_paths_match_the_reference_at_*` đỏ ở ca nét gập; 199 test khác của `offscreen::path`, `graphics::path`,
      `gpu::path` (lib) và 3 test `path` của binary `offscreen` qua). Thêm test
      `folded_stroke_draws_triangles_of_both_orientations` (nét trong suốt có lưới hai hướng, so tham chiếu cùng lưới): đỏ
      trước dưới đột biến (`pathb8-fold`, 36 pixel lệch), xanh trên cây gốc.
    - PA-30 **sống** với `retained_equals_direct_with_paths_off`: dự đoán sai (P chưa bật nên damage không đổi ảnh); đổi
      oracle sang test damage.
    - PA-49 chỉ `debug_assert!` (`draw.rs:907`) bắt trong test GPU: dự đoán sai, không phải khoảng trống; bộ chọn đường có
      test CPU đỏ ở `assert_eq!`. Đổi oracle.
    - PA-12, PA-13: thêm test `path_clips_at_one_sample` (`Off`, có hai clip liên tiếp cùng lớp), đỏ trước ở `pathb8-mut2`.
    Không đột biến nào xếp tương đương. Khoảng trống `debug_assert`: không còn (PA-49 ở trên có oracle khẳng định).
  - **Mã:** chỉ thêm hai test trong module test (`offscreen/path_msaa_tests.rs`, `offscreen/path_tests.rs`) và hàm phụ
    `path_clips_scene` (`path_clip_scene` gọi nó); mã sản phẩm không đổi, `git diff 0393e87 -- crates` không có dòng
    `pub` nào; không golden, không Cargo, không `.github`. CODEMAP sinh lại (2 test mới).
  - **Commit:** `0d751c5` (hai test, CODEMAP), `77e4481` (kit), và commit ghi mục này cùng tệp kit.
  - **Lượt remote-check** (`REMOTE_EXIT` đọc ở log): `pathb8-probe` (0), `pathb8-mut1` (1, nền đỏ như trên),
    `pathb8-mut2` (1, `KIT_STATUS=1`), `pathb8-pa11` (0), `pathb8-pa11b` (0), `pathb8-fold` (0), `pathb8-mut3` (0),
    `pathb8-mut4` (0), `pathb8-gate1` (0).
  - **Gate.** `pathb8-gate1` (`REMOTE_EXIT=0`, in `GATE_ALL_OK`; cây `77e4481` cộng tệp kit `WP-PATH-mutations.md` và
    mục này chưa commit, chỉ tài liệu): fmt `--check`, clippy `--workspace --all-targets --locked -D warnings`, doc
    `-D warnings`, `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture`, boundaries, unittest `tools` (282
    OK), unittest kit (34 OK), CODEMAP `--check`, `check_user_docs`, wasm `cargo check` và `cargo check --tests` với
    `-D warnings`, nối bằng `&&`. 37 nhóm test: **1.590 qua** (b7 fix4: 1.588; thêm 2 test mới), 0 đỏ, **32 ignored**.
    0 dòng `FAILED`, `Traceback`, `SKIPPED:`, `HANG:`, `UNMEASURED-MODEL-GAP`; 31 dòng `panicked`, `SKIPPED-CAPABILITY`
    15: như b7 fix4.
  - **Chưa kiểm ở b8:** PA-14, PA-27, PA-39, PA-41 (không có trong kit); kit chỉ chạy trên llvmpipe home1; unittest `tools`
    cục bộ trên Windows có 1 lỗi có sẵn (`test_cli_help_says_check_compares_files_on_disk`: stdout cp1252 không in được
    tiếng Việt của `--help`), không liên quan kit, trên home1 282 OK.
- 2026-12-19, **b8 fix1: vòng sửa sau Codex `pathb8-r1`** ("cần sửa trước khi merge", không chặn: 7 "nên sửa", 2 "nhỏ",
  đều ở mức kit và tài liệu). Mỗi mục kiểm trên mã thật trước khi sửa; mỗi sửa của kit có self-test đỏ trước (lượt
  `pathb8-fix1-red`, kit cũ) rồi xanh. Chi tiết, bảng mới và phân tích: [`WP-PATH-mutations.md`](WP-PATH-mutations.md).
  - **1. Cột panic (đúng).** Kit cũ tìm `assert*!` ở bất kỳ đâu trên dòng panic (chỉ bỏ `//`): `panic!("assert!(false)")`,
    comment khối, chuỗi thô có `//`, `unwrap()` trong biểu thức của `assert!` đều thành `KILLED` (đỏ trước: cây giả). Nay
    `macro_at`: macro phải BẮT ĐẦU đúng ở dòng và cột rustc báo, trên văn bản đã che chuỗi/comment (`rust_scan.mask`, gồm
    chuỗi thô và `/* */` lồng nhau); nhận `assert!`, `assert_eq!`, `assert_ne!`, `assert_matches!` (có thể kèm
    `std::`/`core::`), `debug_assert*!` (cả `_matches`) là khoảng trống. Trước khi sửa: cột của mọi chỗ panic trong 51
    lần chạy của `pathb8-mut3` trỏ đúng đầu macro (kể cả giữa dòng, cột 25, 31, 33), kiểm trên văn bản đã vá của từng
    đột biến; sau khi sửa: 53/53 lần chạy vẫn `KILLED` (dưới).
  - **2. Tệp oracle đã khai (đúng).** `ORACLE_SOURCES` chỉ dùng trong self-test; PA-23 đỏ ở `path_tests.rs:142` dù oracle ở
    `path_paint_tests.rs`. Nay `assertion_files`: tệp của hàm test cộng helper khai riêng (`ORACLE_HELPERS`:
    `path_tests.rs` cho `gradient_follows_the_offset`, `golden_cpu.rs` cho golden G-1/G-2); khẳng định của mã test ngoài
    danh sách là loại mới `FOREIGN_ASSERT` (báo riêng, không `KILLED`, đỏ cổng). Lượt mới: 0 `FOREIGN_ASSERT`.
  - **3. `--compare` (đúng).** Hai log rỗng, hai log cùng bị cắt cho `SAME=yes`; khoá trùng ghi đè; `KIT_STATUS` bị bỏ qua.
    Nay `check_log`: phải có dòng `KIT_STATUS`, không khoá trùng, đúng tập lần chạy dự kiến của tập đột biến của lượt (đầy
    đủ: 44 nền, 53 lần chạy đột biến), hai lượt cùng tập đột biến; `KIT_STATUS` khác là khác; không so được thì
    `INVALID`, `SAME=unknown`, mã 2.
  - **4. Symlink (đúng).** Bản chép giữ symlink và `write` đi theo liên kết. Nay `run_kit` từ chối (trước lượt nền, không
    ghi tệp nào) điểm vá có `realpath` ngoài bản chép, kể cả khi thư mục cha là liên kết. Cây hiện tại không có liên kết
    như vậy (lượt mới chạy bình thường).
  - **5. Thư mục tạm, dọn dẹp (đúng).** Nay kit dừng trước khi chép nếu `realpath` của thư mục tạm nằm trong repo; xoá bản
    chép lỗi thì in `CLEANUP_ERROR` và dòng cuối `KIT_STATUS=1 (cleanup failed)` (không còn `ignore_errors=True`).
  - **6. PA-1, PA-2 (đúng), PA-42 (sai).** PA-1/PA-2: thêm oracle golden G-1/G-2 của 6.2
    `path_reference_matches_msaa4_and_aliased_goldens`, cả hai `KILLED` (PA-1 ở `path_msaa4_1x.png`, PA-2 ở
    `path_msaa4_1_25x.png`). Test GPU G-1/G-2 so với tham chiếu dựng từ CÙNG lưới sản phẩm, nên về cấu trúc không thấy đột
    biến ở phép tessellation; không thêm làm oracle. PA-42: hằng `true` đúng là cờ "có pass nào xin 4 mẫu", vì dòng vá chỉ
    tới được khi có pass như vậy (`Off`, `sizes` rỗng, nhánh `Single` đều trả sớm; `X4` xin 4 ở mọi pass); không sửa bản
    vá, thêm self-test giữ các lối trả sớm. Oracle của 6.5 cho PA-42 gọi thẳng `pass_samples`, không qua `draw.rs`, nên
    không thấy đột biến; giữ oracle GPU `auto_gives_attachments_only_to_path_layers`.
  - **7. `CleanupTest` (đúng).** Test cũ để lại tiến trình `setsid` sống sau test và mở tệp PID vô điều kiện dù cháu chưa
    sẵn sàng (đỏ trước bằng hai probe tạm, không commit: `FileNotFoundError` khi cháu chậm 4 s; còn một tiến trình
    `setsid` sau test). Nay `Popen` của kit được bọc để chỉ trả khi cháu đã ghi PID (đồng hồ timeout chạy sau khi sẵn
    sàng), mỗi PID cháu được dọn ở cleanup (kể cả khi test đỏ), và cleanup cuối kiểm không còn tiến trình con.
  - **8. `--only` (đúng).** Tài liệu và docstring ghi rõ: lượt `--only` không áp ngưỡng 15, `KIT_STATUS=0` của nó không phải
    cổng 6.5; log in riêng `KILLED_MUTANTS` và `ORACLE_RUNS`. Dòng `pathb8-probe` sửa thành 2/2 đột biến (3/3 lần chạy).
  - **9. Comment nét gập (đúng).** Thu hẹp về kết quả thực nghiệm (`path_tests.rs`, chỉ comment của test), cùng câu tương
    tự trong phân tích PA-11 của tệp kit.
  - **Kit:** self-test **47 OK** (34 cũ + 13 mới). `pathb8-fix1-mut1` và `pathb8-fix1-mut2` (cây `68d1604`): **47/47
    `KILLED`**, nền 44/44 `PASS`, 53/53 lần chạy `KILLED`, 0 `FOREIGN_ASSERT`, 0 `DEBUG_ASSERT_GAP`, 0 `SURVIVED`, 0
    `INFRA_ERROR`, `KIT_STATUS=0`; 997 s và 953 s; `--compare`: `SAME=yes (0 differences)`. Không đột biến nào đổi trạng
    thái so với `pathb8-mut3`/`mut4`; thêm hai lần chạy (golden của PA-1, PA-2).
  - **Mã:** mã sản phẩm không đổi; trong `crates` chỉ đổi comment của một test (`path_tests.rs`); `git diff 61a754b --
    crates` không có dòng `pub`; không golden, không Cargo, không `.github`. CODEMAP `--check` khớp (không sinh lại).
  - **Commit:** `33c8cd0` (comment test), `68d1604` (kit, self-test), và commit ghi mục này cùng tệp kit.
  - **Lượt remote-check** (`REMOTE_EXIT` đọc ở log): `pathb8-fix1-red` (0; lệnh lọc bằng `grep`, kết quả thật: 16 đỏ,
    7 lỗi như dự kiến), `pathb8-fix1-green` (0; 2 đỏ của chính test mới, sửa test), `pathb8-fix1-selftest` (0, 47 OK),
    `pathb8-fix1-mut1` (0), `pathb8-fix1-report` (0), `pathb8-fix1-mut2` (0), `pathb8-fix1-compare` (0),
    `pathb8-fix1-gate1` (0).
  - **Gate.** `pathb8-fix1-gate1` (`REMOTE_EXIT=0`, in `GATE_ALL_OK`; cây `68d1604` cộng hai tệp tài liệu này chưa commit):
    fmt `--check`, clippy `--workspace --all-targets --locked -D warnings`, doc `-D warnings`, `MACON_REQUIRE_GPU=1 cargo
    test --workspace --locked -- --nocapture`, boundaries, unittest `tools` (282 OK), unittest kit (47 OK), CODEMAP
    `--check`, `check_user_docs`, wasm `cargo check` và `cargo check --tests` với `-D warnings`. 37 nhóm test: **1.590
    qua** (như b8), 0 đỏ, **32 ignored**. 0 dòng `FAILED`, `Traceback`, `SKIPPED:`, `HANG:`, `UNMEASURED-MODEL-GAP`; 31
    dòng `panicked`, `SKIPPED-CAPABILITY` 15: như b8. Hai bước unittest đi qua `| tail -3` nên mã thoát của chúng không
    chặn chuỗi `&&`; kết quả đọc ở log (`Ran 282 tests ... OK`, `Ran 47 tests ... OK`). Cargo in cảnh báo manifest
    `unused workspace dependency macon-engine` (`Cargo.toml`, không đổi ở nhánh này).
  - **Chưa kiểm ở b8 fix1:** PA-14, PA-27, PA-39, PA-41 vẫn không có trong kit; kit chỉ chạy trên llvmpipe home1; cột panic
    đếm theo ký tự (như `Location::column` của rustc) và chỉ kiểm trên dòng mà phần trước macro là ASCII (mọi chỗ panic
    thật của b8); test cột với ký tự nhiều byte trước macro trên cùng dòng chưa có.
- 2026-12-19, **b9: đo hiệu năng theo đăng ký 7.1** (bước cuối của WP-PATH). Số nguyên văn, lệnh, SHA hai cây, SHA-256 nhị
  phân, loadavg: [`WP-PATH-perf.md`](WP-PATH-perf.md). Số llvmpipe home1, KHÔNG phải ms GPU thật.
  - **Commit.** Trước khi đo: `57219d3` (chế độ `path` của `frame_report`, hình chung `frame_report/path_fixtures.rs`,
    dòng `SDK.md`), `8de3d95` (kit `changes/WP-PATH-perf/`, self-test), `5542440` (đăng ký 7.1). Sau khi đo: commit ghi
    `WP-PATH-perf.md`, cột "Trạng thái" của bảng mục 7 và mục này. Mã sản phẩm không đổi: `git diff 9e3c9eb --
    crates/macon-engine/src` rỗng; không dòng `pub` mới; không golden, Cargo, `.github`.
  - **Lượt thử kit trước đăng ký** (cây làm việc, chưa commit; số không dùng): `path-b9-dry1` (`REMOTE_EXIT=101`: clippy
    đỏ ở `type_complexity` của `hit_scenes` và `duplicate_mod` vì hai probe cùng nạp tệp hình; sửa: kiểu `HitScene`,
    `#[allow(clippy::duplicate_mod)]` ở hai probe); `path-b9-dry2` (`REMOTE_EXIT=7`: B4 làm `headless::run` trả
    `Err(Budget)` ở khung đầu, xem dưới; sửa: B4 đo ở offscreen, phần `reject`, ghi vào 7.1 trước commit); `path-b9-dry3`
    (`REMOTE_EXIT=0`, một vòng `path` đủ, parser đọc hết).
  - **Lượt đo** (home1, nối tiếp, `OTHERS_START=0`, `OTHERS_END=0`, `LOAD_WAIT=ok` ở mọi lượt): `path-b9-gauge`
    (`GAUGE=PASS`: k = 0 ⇒ 0,123 và 0,037; k = 1 ⇒ 1,128 và 1,047; k = 2 ⇒ 2,037 và 2,042 lõi), `path-b9-off1`,
    `path-b9-off2` (**bỏ**: vòng 14 và 15 có `tải_ngoài` 6,018 và 3,029 lõi, tức một tiến trình khác chạy giữa lượt mà
    không có lúc bắt đầu hay kết thúc; theo yêu cầu "lượt có tiến trình khác không dùng được", chạy lại), `path-b9-off2b`,
    `path-b9-auto1`, `path-b9-p1`, `path-b9-p2`; mọi lượt `REMOTE_EXIT=0`. `tải_ngoài` lớn nhất mỗi vòng của các lượt dùng:
    ABBA 1 0,044, ABBA 2 chạy lại 0,040, `Auto` 0,039, P1 0,047, P2 0,050 lõi.
  - **Từng hàng của mục 7** (ngưỡng / số đo / kết luận theo 7.1; "P1/P2" là trung vị qua 5 vòng sạch của hai lượt `path`,
    trong ngoặc là khoảng qua vòng):
    - *Khung không path, CPU `render` p50* (≤ +2 %, hai lượt `Off`): **CHƯA ĐỦ DỮ LIỆU** (`VERDICT=CHƯA ĐỦ DỮ LIỆU`; lượt 1
      `path-b9-off1`, lượt 2 `path-b9-off2b`). ĐẠT: `render:Off` (+0,63 / −0,65 %), `vp:render:M0` (−0,01 / +0,41 %),
      `vp:render:M15` (+0,40 / +0,95 %). Không đủ phân giải ở ít nhất một lượt: `render:Counters` (+0,09 / +0,81 %; IQR
      A/A' −0,94..+2,02 và −1,51..+2,30), `render:Timings` (−0,27 / −0,68 %; lượt 2 IQR −2,41..+1,03), `render:GpuTimings`
      (+0,12 / +1,25 %; lượt 2 IQR −2,41..+0,52), `vp:render:M4` (−0,08 / +1,65 %; lượt 2 chỉ 7 vòng sạch A/A' < 8). Không
      khoá nào KHÔNG ĐẠT (không trung vị > +2 % đủ phân giải, không hồi quy lớn). Hàng giữ ngưỡng +2 %, không tuyên bố đạt.
    - *Lượt `Auto`* (I-P1 về thời gian, một lượt, không đổi kết luận hàng trên): `VERDICT_ONE=CHƯA ĐỦ DỮ LIỆU`. ĐẠT:
      `render:Counters` −0,84 %, `vp:render:M0` −0,81 %, `vp:render:M15` −0,14 %; không đủ phân giải (IQR A/A' vượt ±2 %):
      `render:Off` −0,68 %, `render:Timings` +0,01 %, `render:GpuTimings` +0,27 %, `vp:render:M4` −0,44 %. Không khoá nào
      KHÔNG ĐẠT. Dòng "khung cuối" (primitive, lượt vẽ, pass, byte instance, byte tải lên) giống nhau ở A, A', B
      (`FRAME_COUNTERS_SAME=1`).
    - *Khung có path, cache trúng: CPU thêm* (≤ 0,1 µs = 100 ns/đỉnh): **ĐẠT**. Δ`encode_ns`/V: H1 (V = 6.400) 18,10
      [17,66..19,57] / 18,63 [17,82..19,33]; H2 (V = 10.000) 7,04 / 6,84; H3 (nét 10.000 đoạn, V = 22.754) 7,09 / 7,15
      ns/đỉnh. Δ`instance_bytes` = `12V + 4I + 32P` của probe ở cả ba cảnh (H1 154.400, H2 206.072, H3 517.904 B): hàng
      "Bộ nhớ khung của path" khớp. Báo thêm Δ(`encode_ns` + `upload_ns`)/V: 23,06 / 10,82 / 10,31 ns/đỉnh (P1).
    - *Tessellation khi trượt cache, nét Butt/Miter polyline* (≤ 2 µs/đoạn): **ĐẠT**. Δ`encode_ns`/đoạn: 1.000 đoạn 149,3
      [141,8..153,1] / 142,5; 10.000 đoạn 126,2 / 125,9 ns/đoạn; probe đo thẳng `tessellate`: 125,8 / 125,2 và 114,7 / 115,1.
      99.999 đoạn: **không áp dụng**, `U_PATH` từ chối ở mọi khung (`u` đầy đủ 20.008.000; kiểm trước tiêu 10.008.000 đơn
      vị, 23,4 ns/đoạn tới lúc từ chối); không tính là đạt.
    - *`ns ≤ u` (D-4)*: **ĐẠT**, 30/30 ca. 14 ca được nhận: ns/u trung vị 0,571–0,753 (lớn nhất `poly-round-10k-s2`, P1;
      P2 0,750), lớn nhất qua vòng 0,815 (P2). 16 ca bị từ chối (`result=err`), tỉ số so thời gian tới lúc từ chối với công
      đã tiêu: 0,230–0,760. Ca bị từ chối: tô biểu đồ 10.000 và 100.000 đoạn (`u` đầy đủ 92,7 triệu và 8,75 tỉ), nét
      100.000 đoạn Miter và Round, tô Bézier 1.000 cubic (`u` 68,8 / 96,9 triệu ở `s1` / `s2`), mọi ca Bézier 10.000 cubic
      (`work_split` lỗi ở kiểm trước: tô có 296.116 / 416.751 bước > `MAX_FLATTEN_STEPS` = 262.144), mỗi ca ở cả hai scale.
      Báo thêm (không kết luận, như b0): ns/u của lần lặp chậm nhất vượt 1 một lần, `poly-round-10k-s2` 1,012 ở P1 (P2:
      lớn nhất 0,979).
    - *Chi phí đếm `A`* (≤ `ACTIVITY_COUNT` = 170 ns/bước): **ĐẠT**, 13/13 ca. 60,1 (biểu đồ 1.000 đoạn) đến 127,0 / 127,2
      ns/bước (tô Bézier 10.000 cubic `s2`, 416.751 bước), lớn nhất qua vòng 128,5; vòng 99.999 đỉnh 112,4 / 112,5.
    - *Nhiều path trượt cache cùng khung*: **I-P9 ĐẠT** (tất định, giống nhau ở 10 vòng): công lớn nhất mỗi khung B1
      3.997.826, B2 3.955.800, B3 3.989.400, B4 749.300 đơn vị, đều ≤ ngân sách 4.000.000 (cận I-P9: 6.996.980 / 4.416.400
      / 8.947.700 / 36.000.000), 0 khung vượt. **I-P11 ĐẠT** (tất định): khung tới hết hàng B1 50, B2 6, B3 100 cho 100
      path; app tự xin 0; Σ hoãn 2.450 / 215 / 4.950; Σ bỏ 0. (b0 tính theo mô hình cũ 20 / 6 / 100 khung; B1 nay 50 khung, 2 path
      mỗi khung, với mô hình sau D-1: tổng `min(u, U_PATH)` của B1 là 143,3 triệu.) Báo số, không ngưỡng, P1 / P2: `frame_ns` lớn nhất B1 72,21 / 72,84 ms, B2 192,90 /
      181,78 ms, B3 917,24 / 906,37 ms (thời gian của llvmpipe cho cả khung); `encode_ns` lớn nhất B1 8,29 / 8,86, B2 8,78
      / 8,72, B3 85,49 / 90,57 ms; `upload_ns` lớn nhất 0,66 / 0,72, 1,75 / 1,51, 49,11 / 47,49 ms. B4 (offscreen, phần
      `reject`): 10/10 path bị bỏ ở 60/60 khung, p50 `encode_ns` 0,556 / 0,566 ms, p50 `render` 0,602 / 0,598 ms.
    - *`create_buffer_init`* (8.3, R-10; báo số): Δ`upload_ns` so nền H1 31,8 µs/khung (215,8 µs/MiB), H2 37,9 (193,0),
      H3 73,2 (148,2) (P1; P2 trong 1 %); +3 buffer tạo mỗi khung có path. Đợt B3 (khung cuối vẽ cả 100 lưới Bézier `s2`):
      `upload_ns` lớn nhất 47–49 ms, `encode_ns` 85–91 ms.
    - *Công của lyon tuyến tính* (8.3; báo số): ns/đoạn của probe gần như không đổi theo cỡ ở ca được nhận: nét Miter
      125,7 (1.000) / 114,7 (10.000), nét Round 240,5 / 238,5 (`s1`, P1); ns/u 0,571–0,753 ở mọi ca được nhận.
    - *GPU: biểu đồ 10.000 đoạn ≤ 0,5 ms trên RTX*: **chưa đo** (nợ #116).
  - **Không đo ở b9:** mọi số trên GPU thật (nợ #116, thêm vào danh sách nợ: biểu đồ 10.000 đoạn ≤ 0,5 ms; `path-clip-probe`
    trên adapter thật; GPU path ở `Off`, `X4`, `Auto`; `Msaa::Auto` làm mặc định); độ lệch trên các nét UI điển hình 1–4 px
    (PM b1 (b)): **chưa đo**, không có công cụ đo độ lệch trên nét tùy ý (oracle `path_ref` chỉ chạy bộ ca ngẫu nhiên cố
    định của b1), làm công cụ mới ngoài phạm vi b9; vòng lặp cửa sổ thật (burst chỉ chạy headless); web.
  - **Quan sát và đề xuất cho PM** (không sửa gì, không nới ngưỡng):
    1. Hàng CPU `render` p50 CHƯA ĐỦ DỮ LIỆU: 3/7 khoá ĐẠT, 4 khoá không phân giải được vì sàn nhiễu A/A' của
       llvmpipe home1 ở 24 vòng (IQR vượt ±2 % ở một lượt; nhiều vòng bị loại vì hai lần cùng loại chênh > 3 %, vd.
       `render:GpuTimings` lượt 2 còn 9 vòng sạch). Trung vị A/B mọi khoá −0,68..+1,65 %, không khoá nào vượt. Lượt bỏ
       `path-b9-off2` không được dùng. Đề xuất PM chọn: (a) đăng ký trước một cặp lượt mới với nhiều vòng hơn (vd. 48) ở
       bước sau; hoặc (b) chấp nhận hàng ở trạng thái "chưa đủ dữ liệu" kèm các số này. b9 không chạy thêm lượt ngoài
       đăng ký và không gọi hàng này là đạt.
    2. Lượt `Auto` CHƯA ĐỦ DỮ LIỆU (4/7 khoá không đủ phân giải, không khoá nào vượt): như mục 1.
    3. Path bị trần từ chối làm khung offscreen trả `Err(Budget)` (bảng 3.15, đúng thiết kế) và vì vậy `headless::run` dừng
       ở lỗi khung đầu (hành vi có sẵn của headless: lỗi khung là lỗi chạy, test `set_budget_is_applied_by_the_headless_driver`),
       trong khi cửa sổ bỏ path, đếm và vẫn present. "Headless chạy như cửa sổ" (3.13) nên không đúng ở ca này. Đề xuất PM
       quyết có ghi rõ ở `SDK.md` hay đổi headless ở bước sau; b9 không đổi.
    4. `U_PATH` (D-2) từ chối vùng tô biểu đồ 10.000 điểm (`u` 92,7 triệu: hạng cặp xa của đường nhiễu) và tô Bézier
       1.000 cubic ở tolerance của bộ vẽ. Đây là hành vi đã duyệt, nhưng chạm biểu đồ thật; đề xuất PM xem có cần đường
       khác cho tô biểu đồ dày (vd. dải hình thang, không qua lyon) ở WP sau.
    5. Khung trúng cache có nhiều đỉnh vẫn đắt trên CPU dù ≤ 0,1 µs/đỉnh: khung cuối của B3 (100 nét Bézier `s2`) tốn 85–91
       ms `encode_ns` và 47–49 ms `upload_ns`. Đề xuất ghi vào R-10 như số đo, không ngưỡng mới.
    6. Thêm công cụ đo độ lệch nét UI 1–4 px (PM b1 (b)) vào một bước sau, nếu PM còn cần số này.
  - **Gate cuối** (một lần, sau khi đo): `path-b9-gate1` (`REMOTE_EXIT=0`, in `GATE_ALL_OK`; cây `5542440` cộng
    `WP-PATH-perf.md` và mục này chưa commit, chỉ tài liệu): fmt `--check`, clippy `--workspace --all-targets --locked
    -D warnings`, doc `-D warnings`, `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture`, boundaries
    ("Ranh giới kiến trúc: OK"), unittest `tools` (282 OK), unittest kit `WP-PATH-perf` (97 OK), CODEMAP `--check`
    (khớp), `check_user_docs` (OK), wasm `cargo check` và `cargo check --tests` với `-D warnings`, nối bằng `&&`, không
    lọc qua `tail` hay `grep`. 37 nhóm test: **1.590 qua** (như b8 fix1; b9 không thêm test sản phẩm), 0 đỏ, **32
    ignored**. 0 dòng `FAILED`, `Traceback`, `SKIPPED:`, `HANG:`, `UNMEASURED-MODEL-GAP`; 31 dòng `panicked` (test chủ ý
    gây panic có sẵn), `SKIPPED-CAPABILITY` 15 (`msaa-scissor-leak` của llvmpipe và VRAM của adapter phần mềm): như b8.
    Dòng `error[E0639]`/`E0004`/`E0599` là 17 doctest `compile fail` (cả 17 `ok`); dòng "check_user_docs: 1 vi phạm" là
    đầu ra của unittest `tools`. Cargo in cảnh báo manifest `unused workspace dependency macon-engine` (`Cargo.toml`,
    không đổi).
- 2026-12-20, **b9 fix1: vòng sửa sau Codex `pathb9-r1`** ("cần sửa trước khi merge": 4 chặn, 7 nên sửa, 3 nhỏ; mọi
  mục ở kit đo và quy trình). Mã sản phẩm không đổi (`git diff 9e3c9eb -- crates/macon-engine/src` rỗng), không dòng `pub`
  mới, đăng ký 7.1, ngưỡng và quy tắc kết luận không đổi. Phần này ghi TRƯỚC khi đo lại; số và kết luận ở các ý sau.
  - **Sai lệch phương pháp của b9 (mục 4 của Codex, đúng).** 7.1 đăng ký hai khối `miss`/`hit` của phần trượt cache với
    "thứ tự đảo theo vòng". `run.sh` của b9 chạy mỗi vòng ngoài bằng một tiến trình mới `frame_report path --rounds 1`,
    nên vòng trong của ví dụ luôn là 0: ở cả 5 vòng của `path-b9-p1` và `path-b9-p2`, khối `miss` luôn chạy trước khối
    `hit`; thứ tự cảnh của phần `hit` (mã định xoay theo vòng, 7.1 không đăng ký) luôn là nền, H1, H2, H3. Hai lượt này
    **bỏ vì sai lệch thứ tự**: không dùng cho kết luận nào; số giữ nguyên văn ở `WP-PATH-perf.md`. Đăng ký 7.1 không sửa.
    Sửa kit: `frame_report path --first-round <vòng ngoài>` (chỉ nhận ở chế độ `path`, mặc định 0; sáu chế độ cũ không
    đổi), `run.sh` truyền `--first-round $i`, `parse.py` kiểm thứ tự khối, thứ tự cảnh và trường `round` mỗi vòng (sai ⇒
    `PARSE_ERROR`). Lượt ABBA `Off`/`Auto` và kiểm thước đo không dùng chế độ `path`: không bị ảnh hưởng, không đo lại vì
    mục này.
  - **Kế hoạch đo lại** (cùng quy tắc 7.1): hai lượt mới `path-b9-pfix1`, `path-b9-pfix2` (`MODE=path`, 5 vòng), cây
    `prepare.sh path` của commit kit đã sửa, home1 một mình (`OTHERS_START` = `OTHERS_END` = 0, `tải_ngoài` mỗi vòng; lượt
    có tải ngoài ⇒ bỏ, chạy lại tên mới). Mọi hàng của chế độ `path` ở mục 7 (cache trúng, trượt cache, `ns ≤ u`, đếm `A`,
    I-P9, I-P11, `create_buffer_init`) lấy theo hai lượt này, bằng `parse.py --path-verdict` đã sửa.
  - **Kết quả kiểm từng mục của Codex** (kiểm trên mã thật trước khi sửa; mọi mục đúng, không mục nào bác):
    1 `limit_verdict` bỏ khoá rỗng, `acount` lỗi vẫn ra ĐẠT (đúng); 2 `bframe`/`ip9` không đối chiếu tóm tắt (đúng); 3
    probe I-P9 bỏ qua lỗi `render` và không dừng khi không hội tụ (đúng); 4 thứ tự `miss`/`hit` cố định (đúng, ý trên); 5
    FAIL của trượt cache ghép chéo ca giữa Δ và probe (đúng); 6 lỗi `Budget` không tách khỏi lỗi khác, lỗi một phần không bị
    bắt (đúng); 7 `CLK_TCK` = 0, trường thiếu hay sai kiểu làm parser ngã bằng ngoại lệ Python (đúng); 8 `prepare.sh` chép
    probe từ worktree, không từ cây đã giải nén (đúng); 9 probe `tess` đo cả `format!`/`drop` (đúng); 10 fixture test không
    nhất quán với log thật (đúng); 11 số cache trúng không kiểm `hits` = số path, `misses` = 0, không path bị bỏ (đúng); 12
    biên dưới của dải gauge k = 0 (đúng, nay `≥ 0,25` là hở trên); 13 test đọc `NOISE`/`LOAD` bằng lát dòng `[43:45]` (đúng,
    nay đọc bằng AST theo tên); 14 cột "Cách đo" của mục 7 ghi sai nguồn số (đúng, sửa ở `e4c994d`).
  - **Commit** (nhánh `feat/wp-path-b9`, không push): `ff68ee1` (ví dụ `frame_report path`: `--first-round`, đếm lỗi
    `Budget`), `f84157a` (probe dừng khi lỗi, chỉ đo lời gọi), `5de6825` (`run.sh` truyền vòng ngoài, `prepare.sh` chép probe
    từ cây đã giải nén), `6dae9b9` (parser `path` dựng lại trên bảng khoá), `7fb3048` (định dạng probe `tess`), `e4c994d`
    (ghi sai lệch và kế hoạch đo lại), `eb573fc`, `e147729` (ghi số), `2f0e27d` (sửa clippy, ý gate dưới). `src/` không đổi; ví dụ `frame_report` là mã ví dụ.
  - **Bảng khoá của parser `path`** (chú thích ở đầu phần `path` của `parse.py`): mỗi hàng (cache trúng, trượt cache, `ns ≤
    u`, đếm `A`, I-P9, I-P11, `create_buffer_init`) có (a) khoá bắt buộc (H1..H3; `stroke1k`, `stroke10k`, `stroke100k` và
    khoá `:probe`; 30 ca `tess`; 13 ca `acount`; B1..B4), (b) số mẫu hợp lệ tối thiểu mỗi khoá (= `--rounds`, mặc định 5;
    tất định: mọi vòng giống nhau), (c) trường và miền giá trị bắt buộc (schema mỗi loại dòng `PATHM`/`PATHP`: thiếu, thừa,
    trùng, sai kiểu ⇒ `PARSE_ERROR`, mã 2), (d) điều kiện ĐẠT / KHÔNG ĐẠT / CHƯA ĐỦ DỮ LIỆU: khoá thiếu mẫu ⇒ CHƯA ĐỦ DỮ
    LIỆU, trừ khi khoá khác của hàng đã đủ mẫu và vượt ngưỡng (⇒ KHÔNG ĐẠT); FAIL của trượt cache chỉ khi Δ và probe của
    cùng một ca cùng vượt. Kiểm nhất quán thêm: thứ tự khối và cảnh theo vòng, trường `round`, 60 khung, `budget_errors ≤
    errors ≤ frames`, khung `ip9`/`bframe` 1..N liền và khớp tóm tắt (khung cuối hết hoãn, `over` tính lại), `hits` = số
    path, `misses` = 0, `dropped` = 0 ở khung trúng, `12V + 4I + 32P` = byte instance, B1..B3 `result=ok`.
  - **Test**: `test_parse.py` của kit 162 test (1 bỏ qua: đọc `/proc` chỉ có trên Linux). Chạy trên kit cũ (`bff410b`):
    `FAILED (failures=46, errors=33, skipped=1)`, tức 79 đỏ; trên kit mới: `OK (skipped=1)`. Phản ví dụ hành vi, parser cũ
    → mới: `acount` lỗi ĐẠT → CHƯA ĐỦ DỮ LIỆU; bỏ hết dòng `bframe`/`ip9` ĐẠT → `PARSE_ERROR`; khung `ip9` cuối còn hoãn ĐẠT
    → `PARSE_ERROR`; FAIL ghép chéo ca KHÔNG ĐẠT → CHƯA ĐỦ DỮ LIỆU; lỗi khác `Budget` ở `stroke10k` ĐẠT → CHƯA ĐỦ DỮ LIỆU;
    `CLK_TCK` = 0 và trường không phải số: ngoại lệ Python → `PARSE_ERROR` mã 2; `hits` = 0 ĐẠT → CHƯA ĐỦ DỮ LIỆU.
  - **Log cũ `path-b9-p1`/`p2` đọc bằng parser mới** (chi tiết: `WP-PATH-perf.md`, mục "b9 fix1"): nghiêm ngặt ⇒
    `PARSE_ERROR` (log cũ thiếu `budget_errors`, `culled`/`dropped`, `result`). Thêm ba trường theo giả định có bằng chứng
    (A1, A2) và một giả định không kiểm được (A3), kiểm thứ tự bật ⇒ `PARSE_ERROR` ở thứ tự cảnh `hit` vòng 1 (đúng sai lệch
    của mục 4); kiểm thứ tự tắt ⇒ 6 hàng ĐẠT, `create_buffer_init` BÁO SỐ, số giống từng chữ số. Kết luận cũ không bị lật
    bởi các kiểm mới, nhưng vẫn không dùng vì sai lệch thứ tự.
  - **Lượt đo lại** (home1, nối tiếp, chỉ `MODE=path bash changes/WP-PATH-perf/run.sh`): thử kit `path-b9f1-dry1`
    (`REMOTE_EXIT=1`: `rustfmt --check` báo một dòng probe `tess` có từ b9; sửa ở `7fb3048`), `path-b9f1-dry2`
    (`REMOTE_EXIT=0`, 2 vòng, không dùng số); `path-b9-pfix1` (17:36, loadavg 0,22 / 3,64) và `path-b9-pfix2` (18:00, 0,24 /
    3,52): `OTHERS_START=0`, `OTHERS_END=0`, `LOAD_WAIT=ok`, `PARSE_RC=0`, `REMOTE_EXIT=0`, 5/5 vòng sạch, `tải_ngoài` 0,043–0,051
    lõi; cùng SHA-256 `frame_report` (`e62d088c…aec0`). Kết luận hai lượt (`parse.py --path-verdict`, mã 0,
    `PATH_DETERMINISTIC_SAME=1`):
    - *Cache trúng* (≤ 100 ns/đỉnh): **ĐẠT**. Δ`encode_ns`/V pfix1 / pfix2: H1 18,08 [17,25..19,88] / 17,52 [17,10..18,80];
      H2 7,08 / 6,99; H3 7,15 / 7,03 ns/đỉnh. Byte instance = `12V + 4I + 32P` ở H1..H3 (154.400 / 206.072 / 517.904 B),
      mọi khung trúng `hits` = số path, `misses` = 0, 0 path bị bỏ. Báo thêm Δ(`encode_ns` + `upload_ns`)/V pfix1: 23,14 /
      10,90 / 10,37 ns/đỉnh.
    - *Trượt cache, nét Butt/Miter polyline* (≤ 2 µs/đoạn): **ĐẠT**. Δ`encode_ns`/đoạn: 1.000 đoạn 143,0 [141,8..152,9] /
      145,9 [142,0..148,4]; 10.000 đoạn 126,8 / 126,1; probe `tessellate`: 125,9 / 125,7 và 114,8 / 114,9 ns/đoạn. 99.999
      đoạn: **không áp dụng** (`U_PATH` từ chối, kiểm trước tiêu 10.008.000 đơn vị).
    - *`ns ≤ u` (D-4)*: **ĐẠT**, 30/30 ca ở cả hai lượt. 14 ca nhận: ns/u trung vị 0,571–0,751 / 0,570–0,751 (lớn nhất
      `poly-round-10k-s2`); lớn nhất qua vòng 0,928 / 0,815. 16 ca bị từ chối: 0,230–0,762. Báo thêm, không kết luận: ns/u
      của lần lặp chậm nhất trong 30 lần lặp vượt 1 ở pfix1 `poly-fill-1k-s2` 1,012, `poly-round-1k-s2` 1,022,
      `poly-round-10k-s2` 1,015, `bez-miter-10k-s2` 1,077, `bez-round-10k-s2` 1,040; pfix2 `poly-round-1k-s2` 1,014,
      `bez-miter-1k-s1` 1,015, `bez-miter-10k-s2` 1,075 (b9 cũ: một ca). Vì sao lần chậm nhất cao hơn b9 chưa rõ (không đo
      riêng); xem mục quan sát.
    - *Đếm `A`* (≤ 170 ns/bước): **ĐẠT**, 13/13 ca. 57,8 (`poly-fill-1k-s2`) đến 125,3 / 124,7 ns/bước (`bez-fill-10k-s2`),
      lớn nhất qua vòng 126,2 / 125,5; vòng 99.999 đỉnh 110,4 / 109,9.
    - *I-P9*: **ĐẠT** (tất định, giống nhau ở 10 vòng): công lớn nhất mỗi khung B1 3.997.826, B2 3.955.800, B3 3.989.400,
      B4 749.300 (cận 6.996.980 / 4.416.400 / 8.947.700 / 36.000.000), 0 khung vượt; mọi khung B1..B3 `render` `ok`.
      **I-P11 ĐẠT**: B1 50, B2 6, B3 100 khung cho 100 path, app tự xin 0, Σ hoãn 2.450 / 215 / 4.950, Σ bỏ 0. Báo số
      pfix1 / pfix2: `frame_ns` lớn nhất B1 74,37 / 71,38, B2 190,46 / 180,56, B3 906,08 / 918,04 ms; `encode_ns` lớn nhất
      B1 8,85 / 8,89, B2 11,24 / 9,28, B3 83,19 / 88,45 ms; `upload_ns` lớn nhất 0,69 / 0,68, 1,71 / 1,62, 47,50 / 47,96 ms.
      B4 (`reject`): 60/60 khung lỗi, cả 60 là `Budget`, 600 path bị bỏ; p50 `encode_ns` 0,549 / 0,537 ms, `render` 0,590 /
      0,590 ms.
    - *`create_buffer_init`* (báo số): Δ`upload_ns` H1 31,7 / 31,8 µs/khung (215,5 / 215,7 µs/MiB), H2 38,4 / 37,9 (195,3 /
      192,7), H3 73,6 / 73,0 (149,0 / 147,9); +3 buffer mỗi khung có path.
    - So với b9 cũ: mọi kết luận giữ nguyên; số trong khoảng dao động của b9 (vd. H1 18,1 / 17,5 so 18,1 / 18,6; nét
      1.000 đoạn 143,0 / 145,9 so 149,3 / 142,5).
  - **Giai đoạn C, hai hàng ABBA chưa đủ dữ liệu** (CPU `render` ở `Off`, lượt `Auto`): 9 cặp (lượt, khoá) không phân giải;
    8 cặp chỉ do (ii) IQR A/A' trên vòng sạch vượt ±2 % dù đủ ≥ 8 vòng sạch; 1 cặp (`vp:render:M4`, lượt 2: 7 vòng sạch
    A/A') có cả (i) thiếu vòng và (ii). Bề rộng IQR A/A' 2,40–3,88 điểm %, sát hoặc vượt 4 điểm của "±2 %"; 2–12 trong 24
    vòng mỗi nhãn có hai lần chạy cùng nhị phân chênh > 3 %. (ii) chiếm ưu thế ⇒ **không đăng ký, không đo thêm**; hai hàng
    giữ CHƯA ĐỦ DỮ LIỆU (bảng số: `WP-PATH-perf.md`, mục "b9 fix1"). Không nới `NOISE` hay IQR. Đề xuất PM: (a) chấp nhận
    hai hàng ở trạng thái chưa đủ dữ liệu kèm số này (trung vị A/B −0,68..+1,65 %, không khoá nào vượt); hoặc (b) đo ở
    máy/adapter có sàn nhiễu A/A' thấp hơn (GPU thật, nợ #116) thay vì thêm vòng trên llvmpipe home1.
  - **Quan sát thêm cho PM**: probe `tess` sau sửa (chỉ đo lời gọi) có lần lặp chậm nhất ns/u 1,01–1,08 ở 5 / 3 ca (hàng
    `ns ≤ u` kết luận theo trung vị như 7.1, nên vẫn ĐẠT). Nếu PM muốn biên an toàn cho cả lần lặp chậm, cần quyết ở bước
    sau (vd. hệ số của mô hình công), không sửa ở vòng này.
  - **Gate cuối** (sau khi đo): `pathb9f1-gate1` **đỏ** (`REMOTE_EXIT=101`): clippy `manual_is_multiple_of` ở
    `round % 2 == 0` của `frame_report path` (`ff68ee1`; hai lượt thử kit chỉ chạy clippy trên cây probe, không trên ví
    dụ). Sửa ở `2f0e27d` (`round.is_multiple_of(2)`, cùng nghĩa: thứ tự khối không đổi, nên số của `pfix1`/`pfix2`, đo bằng
    nhị phân trước sửa, vẫn dùng được; SHA-256 `frame_report` của cây mới sẽ khác `e62d088c…`). `pathb9f1-gate2` ở
    `2f0e27d` (`REMOTE_EXIT=0`, in `GATE_ALL_OK`): fmt `--check`, clippy `--workspace --all-targets --locked -D warnings`,
    doc `-D warnings`, `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture`, boundaries ("Ranh giới kiến
    trúc: OK"), unittest `tools` (282 OK), unittest kit `WP-PATH-perf` (162 OK), CODEMAP `--check` (khớp),
    `check_user_docs` (OK), wasm `cargo check` và `cargo check --tests` với `-D warnings`, nối bằng `&&`, không lọc qua
    `tail` hay `grep`. 37 nhóm test: **1.590 qua**, 0 đỏ, **32 ignored** (như b9). 0 dòng `FAILED`, `Traceback`,
    `SKIPPED:`, `HANG:`, `UNMEASURED-MODEL-GAP`; 31 `panicked` (test chủ ý gây panic có sẵn), 15 `SKIPPED-CAPABILITY`: như
    b9. 34 dòng `error` là 17 doctest `compile fail` (cả 17 `ok`). Commit này (chỉ tài liệu) ghi sau gate.
- 2026-12-20, **b9 fix2: vòng sửa sau Codex `pathb9-r2`** (không chặn; 6 nên sửa, 4 nhỏ; cùng một lớp lỗi: kit và parser
  nhận dữ liệu không nhất quán rồi vẫn kết luận ĐẠT). Mã sản phẩm, `Cargo.*`, `.github`, golden không đổi (`git diff
  74d539b -- crates/macon-engine/src Cargo.toml Cargo.lock .github` rỗng), không dòng `pub` mới; đăng ký 7.1, ngưỡng và
  quy tắc kết luận không đổi. **Không đo thêm**: không hàng nào thành KHÔNG ĐẠT hay CHƯA ĐỦ DỮ LIỆU khi đọc lại.
  - **Cách sửa: bảng ràng buộc chéo** (đầu phần "Chế độ `path`" của `parse.py`). Với mỗi loại dòng của log (`OTHERS_*`,
    ảnh chụp, `PATHM hit|miss|reject|bframe|bsum`, `PROBE hitv|tess|acount|ip9|ip9sum`) và mỗi trường: kiểu, miền, quan hệ
    với trường khác cùng dòng, với dòng khác (cùng vòng; chi tiết với tóm tắt; cùng ca qua các vòng), với đăng ký 7.1
    (scale, kịch bản, cận, số vòng). Mỗi ô có mã (`CROSS_RULES`, 56 ô: 42 E log sai ⇒ `PARSE_ERROR` mã 2; 10 D lệch tất
    định ⇒ mã 1, khoá CHƯA ĐỦ DỮ LIỆU; 3 I không dùng số ⇒ khoá CHƯA ĐỦ DỮ LIỆU; 1 V `--path-verdict` chỉ với 5 vòng) và
    đúng một đột biến trong `test_parse.py` (`CrossRuleTest`: đòi đúng mã thoát và đúng mã ô; kiểm phủ tập mã). Parser
    viết lại phần kiểm theo bảng, không vá từng chỗ.
  - **Kiểm từng mục của Codex** (trên mã thật trước khi sửa; không mục nào bác). Phản ví dụ trên parser cũ (`74d539b`,
    log dạng fix1): 1 `bound=999999999` ở mọi dòng `ip9`/`ip9sum` ⇒ mã 0, `ip9` ĐẠT (đúng); 2 `bframe` B3 `scale=1` ⇒ mã 0
    ĐẠT (đúng); 3 `poly-miter-1k-s2` `scale=1` ⇒ mã 0 ĐẠT (đúng); 4 probe `tess`/`acount` ghi đè `units`, kết quả, `A`
    mỗi lần lặp, không so (đúng, đọc mã); 5 `same()` trả `None` khi lệch, trùng với "không có số": V ví dụ H1 đổi ở một
    vòng ⇒ mã 1 nhưng `hit` vẫn ĐẠT (đúng); 6 `OTHERS_START=1` ⇒ mã 0 ĐẠT, parser không đọc dòng này (đúng); 7 `result=err
    verts=123 indices=-` ⇒ mã 0 ĐẠT (đúng); 8 trung vị probe `xs[len/2]` khác `statistics.median` của parser khi số lần
    chẵn (đúng, đọc mã); 9 test `run.sh` chỉ so chuỗi (đúng); 10 docstring "chép NGUYÊN" mâu thuẫn với sửa fix1 ở gauge
    (đúng).
  - **Sửa**: 1 probe in `cap1`, `cap2` (hai `min(u, U_PATH)` lớn nhất, hàm `top_two`), parser tính lại `bound = 4.000.000
    + cap1 + cap2` và kiểm `cap2 ≤ cap1 ≤ U_PATH`, `cap1 + cap2 ≤ sum_caps ≤ cap1 + (paths − 1)·cap2`; log fix1 (không cap)
    chỉ đọc với `--fix1-log`, khi đó cận phải nằm trong khoảng suy từ `sum_caps`. 2 scale đăng ký từng kịch bản
    (`BURST_SCALES`, B3 = 2), kiểm mọi `bframe`; fixture test B3 = 2. 3 scale `tess` = hậu tố `-s1`/`-s2`, scale, tol,
    verts, indices vào bộ tất định. 4 probe gom kết quả từng lần lặp sau `elapsed()`, `same_every_rep` panic khi khác
    (bản test thoát khác 0 ⇒ `RUN_FAILED` ⇒ `PARSE_ERROR`). 5 dấu lệch riêng `DIFF` (in `≠`), lệch ⇒ khoá CHƯA ĐỦ DỮ
    LIỆU và mã 1 (`hit`, `tess`, `acount`, `ip9` gồm cả chuỗi khung, `ip11` gồm cả Σ hoãn/bỏ). 6 `run.sh` ghi
    `OTHERS_START`/`OTHERS_END` vào log bench (đầu ra đầy đủ có đúng một dòng mỗi loại), in `RUN_ELIGIBLE=1` hay
    `RUN_ELIGIBLE=0 ...` và thoát mã 10 riêng trước parser ("chạy xong" `BENCH_RC=0` tách khỏi "dùng được"); parser kiểm
    (`machine_check`, mọi chế độ kể cả ABBA và gauge): đúng một dòng mỗi loại, START trước vòng đầu, END sau vòng cuối,
    cả hai 0; kiểm tải từng vòng giữ nguyên. 7 nhánh `ok`/`err` của `tess` kiểm riêng (ok: verts, indices > 0, indices
    chia hết cho 3, `u_full = units ≤ U_PATH`; err: cả hai `-`, `u_full` `-` hay > `U_PATH`). 8 trung vị probe = trung bình
    hai phần tử giữa khi chẵn, in số thực, parser nhận `ns_median` số thực; test Rust `kit_*`. 9 `run.sh` tách phần hàm
    (`RUN_SH_FUNCTIONS_ONLY=1 source run.sh` chỉ nạp hàm); test hành vi: lịch vòng bằng `parse.schedule`, `bench` phân
    loại thành công / `RUN_FAILED` / `RUN_TIMEOUT` (taskset giả, `RUN_TIMEOUT=1`), lọc tiến trình khác, đếm dòng, cổng
    `eligible`; mọi tiến trình con có hạn 60 s; giới hạn khung và phân loại kết quả I-P9 là hàm thuần `ip9_next`,
    `ip9_result` có test Rust. Test chuỗi còn giữ, có lý do ghi trong test: thân lượt đo (cần cây dựng, cargo, taskset,
    `/proc` của home1), `frame_report.rs` (ví dụ `test = false`, Cargo.toml không được đổi), khoảng đo của probe. 10
    docstring nêu phần kế thừa từ WP-MSAA và đúng hai chỗ khác (cận mở k = 0 ở fix1, `OTHERS_*` ở fix2). Thêm: lượt đo
    chạy bản test với `--skip kit_` để tiến trình đo vẫn chỉ gồm `perf_probe_tess`, `perf_probe_frame` như fix1.
  - **Tự soát `frame_report.rs` phần `path`** (Codex không xem vì diff bị cắt), theo bảng: `--first-round` chỉ nhận ở
    `path` (chế độ khác ⇒ lỗi tham số); `round = first_round + vòng trong` ở `hit`/`miss`/`reject`; thứ tự khối `miss`/`hit`
    theo `round.is_multiple_of(2)`, thứ tự cảnh xoay theo `round` (parser kiểm cả hai, ô `fr.order`); `errors` đếm mọi
    `Err`, `budget_errors` chỉ `Error::Budget` (ô `miss.errors`, `reject.errors`); khung khởi động bỏ qua lỗi (không vào
    số); không adapter: `renderer()` in `SKIPPED` và không in `PATHM done` (log sai), `path_bursts` in `SKIPPED` rồi
    `PATHM done` vẫn in nên log thiếu `bsum` (log sai) và nay còn bị ô `run.skipped` bắt trực tiếp; scale `bframe` in từ
    fixture (ô `bframe.scale`); V đóng của `hit` từ fixture (ô `hit.verts`); p50 qua `Percentiles` (hạng gần nhất).
    Không thấy lỗi mới; không sửa.
  - **Đọc lại log cũ bằng parser cuối** (chi tiết: `WP-PATH-perf.md`, mục "b9 fix2"). Log fix1 không có hai dòng `OTHERS_*`
    trong log bench (chỉ in ra stdout) và không có `cap1`, `cap2`: đọc đầu ra ĐẦY ĐỦ của `run.sh` (bằng chứng `OTHERS_START=0`,
    `OTHERS_END=0` nằm trong chính đầu ra gốc), với `--fix1-log`. `pfix1` + `pfix2`: mã 0, `PATH_DETERMINISTIC_SAME=1`, 6
    hàng **ĐẠT** và `create_buffer_init` **BÁO SỐ**, KHÔNG ĐỔI; mọi bảng giống từng dòng đầu ra parser fix1. Cận I-P9 của
    log thật nằm trong khoảng suy từ `sum_caps` ở cả bốn kịch bản; mọi ô E mới khác thoả không cần giả định. Log fix1
    không chứng minh được: trung vị probe là phần tử giữa trên (không nhỏ hơn trung vị mới, nên ĐẠT theo nó vẫn ĐẠT) và các
    lần lặp trong một vòng cùng kết quả (chỉ thấy lần cuối; giữa các vòng không lệch). ABBA `off1` + `off2b`, `auto1`,
    gauge (loader dùng chung thêm `machine_check`): đầu ra giống hệt parser fix1, `VERDICT=CHƯA ĐỦ DỮ LIỆU`,
    `VERDICT_ONE=CHƯA ĐỦ DỮ LIỆU`, `GAUGE=PASS`, như trước.
  - **Test**: kit `test_parse.py` 182 test (cục bộ Windows 1 bỏ qua: ảnh chụp `/proc` chỉ có trên Linux). Bộ test mới
    (176 test lúc đó, chưa có test hành vi `run.sh`) chạy trên parser cũ: `FAILED (failures=160, errors=4)` (phần lớn vì
    log giả nay có `cap1`, `cap2`); trên kit mới `OK (skipped=1)`. Test Rust
    `kit_*` (6) là mới cùng hàm thuần mới (không có bản đỏ riêng: hàm chưa tồn tại trước sửa).
  - **Commit** (nhánh `feat/wp-path-b9`, không push): `1fa24bd` (parser theo bảng, probe, `run.sh`, test), `9eff4ad` (lượt
    đo bỏ qua test `kit_`), `0dd9227` (test số đoạn `miss`/probe), và commit tài liệu này.
  - **Kiểm kit trên home1** (cây `prepare.sh path`, không đo): `pathb9-fix2-kit1` `REMOTE_EXIT=1` (`cargo fmt --check`: hai
    chỗ xuống dòng ở probe, sửa trước `1fa24bd`), `pathb9-fix2-kit2` và `pathb9-fix2-kit3` `REMOTE_EXIT=0` (fmt, clippy
    `-D warnings`, 6 `kit_` qua; bộ lọc của lượt đo liệt kê đúng 2 test).
  - **Gate cuối** (ở `19ad597`): `pathb9f2-gate1` dừng tay khi clippy còn dựng phụ thuộc (hạn giờ của lệnh nền cục bộ
    quá ngắn; chưa test nào chạy, kiểm sau đó không còn tiến trình cargo trên home1), không phải kết quả. `pathb9f2-gate2`
    (`REMOTE_EXIT=0`, in `GATE_ALL_OK`): fmt `--check`, clippy `--workspace --all-targets --locked -D warnings` (gồm
    `examples/`), doc `-D warnings`, `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture`, boundaries ("Ranh
    giới kiến trúc: OK"), unittest `tools` (282 OK), unittest kit `WP-PATH-perf` (182 OK, 0 bỏ qua trên Linux: test ảnh
    chụp `/proc` và test `bench` có chạy), CODEMAP `--check` (khớp), `check_user_docs` (OK), wasm `cargo check` và `cargo
    check --tests` với `-D warnings`, nối bằng `&&`, không lọc qua `tail` hay `grep`. 37 nhóm test: **1.590 qua**, 0 đỏ,
    **32 ignored** (như b9 fix1). 0 dòng `FAILED`, `Traceback`, `SKIPPED:`, `HANG:`, `UNMEASURED-MODEL-GAP`; 31 `panicked`,
    15 `SKIPPED-CAPABILITY`, 34 dòng `error` (17 doctest `compile fail`, cả 17 `ok`): như b9 fix1. Dòng `check_user_docs: 1
    vi phạm` giữa đầu ra là của test `tools` (dữ liệu giả), lượt kiểm thật in `OK`. Commit này (chỉ tài liệu) ghi sau gate.
- 2026-12-20, **b9 fix3: vòng sửa sau Codex `pathb9-r3`, thiết kế lại phần kiểm chứng** (1 chặn, 6 nên sửa, 3 nhỏ; cùng
  lớp lỗi với r1 và r2: kit hay parser nhận dữ liệu không hợp lệ rồi kết luận sai). Mã sản phẩm, `Cargo.*`, `.github`,
  golden không đổi (`git diff c206c01 -- crates/macon-engine/src Cargo.toml Cargo.lock .github` rỗng), không dòng `pub`
  mới; đăng ký 7.1, ngưỡng và quy tắc kết luận không đổi. **Không đo thêm.**
  - **Vì sao thiết kế lại.** Đây là vòng thứ ba của cùng một lớp lỗi. r1 vá từng chỗ; r2 thêm bảng ràng buộc chéo, mỗi ô
    một đột biến. Cả hai chỉ khoá đúng ca mà người viết nghĩ ra, nên mỗi vòng review lại tìm ra ca mới. Fix3 thêm một
    lớp kiểm không do người chọn ca (`test_property.py`):
    - bộ sinh log hợp lệ có đáp án biết trước, sinh ở dạng cấu trúc rồi mới in ra văn bản;
    - mô hình tham chiếu viết lại độc lập từ 7.1/7.3 và bảng ràng buộc chéo, không gọi mã parser;
    - đột biến hoá tự động, mỗi lần MỘT biến đổi (văn bản, trường, hai lượt), cộng lượt quét có hệ thống mọi lớp
      trường với giá trị đúng kiểu gần giá trị cũ;
    - định luật: (a) từ chối, (b) không tốt hơn gốc ở mọi hàng, (c) đúng kết luận gốc cho trường vô nghĩa; không lỗi nội
      bộ. Hai danh sách khai tường minh, mỗi mục có lý do, chờ PM duyệt: `MEANINGLESS` (25 trường chỉ báo số hay không
      dùng) và `LEGIT_BETTER` (8: bộ lọc nhiễu 7.3 của 7 số đo `render` ABBA; giá trị đầu của cột cây bench ở ảnh chụp
      start vòng đầu, không có mốc trước).
  - **Phần A, 10 mục của Codex: cả 10 ĐÚNG**, không mục nào bác; mỗi mục test đỏ trên mã cũ, xanh sau sửa. 1 `prepare.sh`
    từ chối thư mục ra rỗng, tương đối, `/`, trong repo, đã có, cha chưa có, trước mọi lệnh git; tạo bằng `mkdir` không
    `-p`; `rm -rf` chỉ dưới thư mục đã kiểm (`b01cd55`). 2 số học hữu tỉ chính xác ở mọi phép so với ngưỡng (`00b9ae5`).
    3 từ chối cùng một lượt truyền hai lần: cùng tệp, bản chép, cùng ảnh chụp start đầu [run.distinct] (`4f03d92`).
    4 dòng kết thúc theo từng nhóm probe [probe.order] (`0f13b06`). 5 tính nhất quán của probe trước hàng `miss`; probe
    lệch không xác nhận gì (`fc99409`). 6, 7 `run.sh` phân loại tiến trình theo tên chương trình từ `/proc`, không in dòng
    lệnh (`42fc9dc`). 8 `reps` lẻ ⇒ `ns_median` nguyên [tess.median, acount.median] (`3d4c55d`). 9 số tải của lượt dùng
    (`7b9b610`). 10 dòng máy đọc trong khối mã sau bảng, ở mọi chế độ và trong `WP-PATH-perf.md` (`c9fcb0e`, `372250e`).
  - **Phần B, kết quả** (seed `20261220`, in ra; seed 1, 2, 3 cũng sạch): parser = mô hình trên 350 log ABBA và 350 log
    `path`; 4.116 biến đổi (ABBA 1.085, `path` 1.220, quét `path` 1.811 trên 119 lớp trường), 0 vi phạm sau sửa.
    **Lỗi mới định luật tìm thấy: 2, đã sửa cả 2**:
    - dòng đầu phần ABBA nhân đôi vẫn mã 0 ⇒ `[abba.sections]` (`3faa18a`);
    - ảnh chụp hỏng mà đúng dạng làm kết luận TỐT LÊN (`CLK_TCK=1e30`, cột cây bench về 0, uptime lùi) ⇒ bốn ô E
      `[snap.clk]` (`CLK_TCK` = 100), `[snap.tree]` (Δcây ≤ Δbusy), `[snap.order]` (không lùi giữa hai vòng),
      `[snap.cpus]` (số CPU suy ra gần cùng một số nguyên ở mọi vòng) (`a544e93`).

    Bảng ràng buộc chéo: 64 ô (49 E, 10 D, 3 I, 2 V).
  - **Tái tạo lỗi cũ ⇒ định luật đỏ.** 19 lỗi của r1, r2, r3 (r1.1 tính hai lỗi) (mục 2, 3, 4, 5, 8) và 2 lỗi mới, mỗi lỗi dựng lại trong một bản
    chép `parse.py` ngoài repo, chạy cả `test_property.py` với `WP_PATH_PARSE`: mọi bản đều ĐỎ (bảng:
    `WP-PATH-perf.md`, mục "b9 fix3"). Một ngoại lệ có lý do: riêng phần "`main` không bắt mọi ngoại lệ" của r1.7 không
    quan sát được khi đứng riêng (parser hiện tại không còn lỗi nội bộ nào để bắt); lỗi gốc đầy đủ (`CLK_TCK` 0 không
    kiểm và không bắt) thì đỏ. Lượt đầu, r2.1 (cận I-P9) và r2.7 (`tess` `err` có số đỉnh) KHÔNG đỏ, vì đột biến ngẫu
    nhiên hiếm khi chạm hai trường đó. Đây là lỗ hổng của chính lớp kiểm; đã vá bằng lượt quét có hệ thống (`4346723`),
    sau đó cả hai đỏ.
  - **Đọc lại log cũ bằng parser cuối**: `pfix1` + `pfix2` (`--fix1-log`) mã 0, 6 hàng **ĐẠT**, `create_buffer_init`
    **BÁO SỐ**; ABBA `off1` + `off2b` CHƯA ĐỦ DỮ LIỆU; `auto1` CHƯA ĐỦ DỮ LIỆU; thước đo PASS. **KHÔNG ĐỔI**: mọi dòng máy
    đọc giống hệt parser ở `c206c01`. Luật ảnh chụp mới thoả trên log thật (`CLK_TCK` 100, số CPU suy ra 27,915..27,982).
  - **Gate cuối** (ở `4346723`): `pathb9f3-gate1` (`REMOTE_EXIT=0`, in `GATE_ALL_OK`): `cargo fmt --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo doc` với `-D warnings`, `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture`, `check_boundaries.py`, unittest `tools`, unittest kit `WP-PATH-perf` (gồm `test_property.py`), CODEMAP `--check`, `check_user_docs.py`, wasm `cargo check` và `cargo check --tests` với `-D warnings`, nối bằng `&&`, không lọc qua `tail` hay `grep`. 37 nhóm
    test: **1.590 qua**, 0 đỏ, **32 ignored** (như b9 fix2); unittest `tools` 282 OK, unittest kit 213 OK. 0 dòng `FAILED`,
    `Traceback`, `SKIPPED:`, `HANG:`, `UNMEASURED-MODEL-GAP`; 31 `panicked`, 15 `SKIPPED-CAPABILITY` như b9 fix2. Commit này
    (chỉ tài liệu) ghi sau gate.
  - **Commit** (nhánh `feat/wp-path-b9`, không push): `b01cd55`, `00b9ae5`, `4f03d92`, `0f13b06`, `fc99409`, `42fc9dc`,
    `3d4c55d`, `c9fcb0e`, `372250e`, `7b9b610` (phần A); `3faa18a`, `a544e93`, `dbfb626`, `4346723` (phần B); và commit
    tài liệu này.
- 2026-12-20, **b9 fix4: mục chặn của Codex `pathb9-r4`** (ĐÚNG: sau `git archive`, `changes` là symlink thì `rm -rf` của `remove_under` xoá ngoài cây đo): `prepare.sh` không còn lệnh xoá nào; kit của A loại ngay trong archive (`:(exclude)changes/WP-PATH-perf`), kit của HEAD giải nén vào thư mục riêng vừa tạo; trước mọi lệnh ghi, chép, vá, `guard` từ chối đường dẫn có thành phần symlink hay `realpath` ra ngoài thư mục ra; giữ mọi kiểm của fix3. `PrepareTreeTest` (repo git tạm, symlink tới thư mục có canary ngoài cây đo): 4 đỏ trên script cũ (canary bị xoá, `frame_report.rs` và probe ghi ra ngoài; `.bench` chỉ khác thông báo), xanh sau sửa. Các mục nên sửa, nhỏ của r4 chưa sửa (PM ghi thành giới hạn hay issue).
- 2026-12-20, **b9 fix5: hai mục chặn của Codex sau fix4** (cả hai ĐÚNG): định danh lượt lấy từ giá trị đã đọc của ảnh chụp (`472ca4c`); `run.sh` ghi dòng `KIT_META` (cấu hình, SHA A/B/công cụ, băm kit, số vòng) ở đầu log bench, `parse.py` đòi dòng này ở mọi chế độ, kiểm cấu hình theo kết luận và đòi hai lượt cùng metadata; log cũ chỉ đọc qua `--legacy-log`, ra dòng `LEGACY_`, không là bằng chứng nghiệm thu, nên mọi lượt đo b9 trước đó thành lịch sử và PM đo lại (`1959fd6`, `b494447`; chi tiết ở `WP-PATH-perf.md`, mục "b9 fix5").
- 2026-12-20, **b9 fix6, fix7: QC `pathb9-fix5`, `pathb9-fix6` r2** (chi tiết ở `WP-PATH-perf.md`, mục "b9 fix6" và "b9 fix7"). **Quy trình nghiệm thu** (fix7): kết luận của một hàng (7.1: "ĐẠT khi và chỉ khi `VERDICT=ĐẠT`") chạy bằng `parse.py` của kit ĐÃ ĐO, tức `parse.py` trong cây đo hay của worktree ở SHA `tools` của dòng `KIT_META` (`git -c core.autocrlf=false worktree add <thư mục> <tools>`); kit khác ⇒ [meta.kit]. Hai cách đọc chỉ để tham khảo, không bao giờ là kết luận: `--legacy-log` (dòng `LEGACY …`, mã 3/4) và `--allow-kit-mismatch` (fix7: dòng `KIT-MISMATCH …`, mã 5/6; fix6 còn in `VERDICT=` và trả 0). Fix7 thêm ô [snap.span] (bộ đếm liền với uptime qua khoảng giữa hai vòng: log ghép thật dịch uptime và cây một hằng không còn lọt).
- 2026-12-22, **b9 fix8: băm mọi đầu vào thật của lượt đo** (`WP-PATH-perf.md`, mục "b9 fix8"). `KIT_META` lên `meta=2`, thêm `inputs=` (bảng tự sinh từ dep-info của nhị phân được đo, cấu hình dựng, `rustc -vV`); `prepare.sh` so `rust-toolchain*`, `.cargo`, `build.rs` và ghi manifest; `run.sh` từ chối cây sai khác một byte. Không đo thêm. Số cũ còn hiệu lực (nhị phân dựng lại trùng từng byte); hai hàng CPU `Off`, `Auto` vẫn phải đo lại vì chưa đủ dữ liệu.
- 2026-12-22, **b9 fix9: năm mục của issue #176** (`WP-PATH-perf.md`, mục "b9 fix9"): thứ tự phần và vòng của log, số lần lặp của probe theo `TARGET_NS`, phân loại tiến trình theo `argv` thật và chọn lõi theo affinity, mỗi log đọc một lần, `U_PATH` dùng chung. Không đo thêm; parser mới cho đầu ra giống từng byte trên mọi log thật, nên số cũ giữ nguyên hiệu lực như ở fix8. `parse.py` đổi SHA-256: #203 phải ghim lại.
- 2026-12-23, **b9 đo lại hai hàng CPU `Off`, `Auto`: đăng ký, ghi TRƯỚC khi đo.** Quy tắc, ngưỡng, số vòng của 7.1 không đổi; kit là bản fix9, không sửa (bình luận PR #171 về `path_fixtures.rs` đã xử lý ở fix8: `inputs=`).
  - Bốn lượt, đúng thứ tự: `gauge-1` (6 vòng), `off-1`, `off-2` (24 vòng mỗi lượt), `auto-1` (24 vòng, MỘT lượt như 7.1). A `9e3c9eb`, B `78b0fb4`. Cả bốn cây dựng trước khi đo, từ chính commit ghi dòng này. Tên cổng có chữ `measure` (home1 chạy độc quyền), các lượt nối tiếp.
  - `gauge-1` không `GAUGE=PASS` ⇒ không chạy ABBA. Chỉ chạy lại một lượt khi nó không dùng được theo quy tắc sẵn có (`RUN_ELIGIBLE=0`, `RUN_FAILED`, lượt bị ngắt), không bao giờ vì kết luận; mọi lượt bỏ đều được ghi. `LOAD_WAIT=timeout` không tự nó loại lượt, nhưng phải nêu.
  - Kết luận chỉ từ các lượt mới, bằng `parse.py` trong cây đo: `--verdict off-1 off-2`, `--verdict-one auto-1`. Không gộp với lượt cũ. Dự kiến trước: phân tích giai đoạn C của fix1 cho thấy nhiễu A/A' của llvmpipe nằm sát biên ±2 %, nên CHƯA ĐỦ DỮ LIỆU vẫn là kết quả có thể xảy ra và sẽ được ghi đúng như vậy.
- 2026-12-23, **b9 đo lại: kết quả** (`WP-PATH-perf.md`, mục "b9 đo lại"). `GAUGE=PASS`. `Off` (`off-1c`, `off-2b`): `VERDICT=CHƯA ĐỦ DỮ LIỆU`, 5/7 khoá ĐẠT, còn `render:GpuTimings` (lượt 2) và `vp:render:M4` (lượt 1). `Auto` (`auto-1`): `VERDICT_ONE=CHƯA ĐỦ DỮ LIỆU`, 6/7 khoá ĐẠT, còn `render:GpuTimings`. Không khoá nào KHÔNG ĐẠT; không hàng nào được gọi là đạt.
  - Ba cặp (lượt, khoá) chưa phân giải đều đủ vòng sạch, chỉ hỏng ở IQR A/A' vượt ±2 %. Không chạy thêm lượt.
  - Bỏ ba lượt, đều vì lý do có trước khi thấy số: `off-1` (`OTHERS_START=17`), `off-1b` và `off-2` (PM dừng để nhường máy).
  - Còn chờ: PM quyết cách đóng hai hàng này; phần RTX (#116) chờ chủ dự án.

- 2026-12-25, **issue #462: path tô gộp nhiều tứ giác xoay nằm sát nhau.** Không trần nào được nới: `MAX_CROSSING_PAIRS`, `U_PATH`,
  `MAX_OVERLAP_TESTS`, `MAX_FLATTEN_STEPS` giữ nguyên.
  - **Trần chặn:** chỉ trần cặp. Cặp xa đếm trên hộp bao (lượt đỏ `e462-red1`), và số phép so:

    | Lưới, góc xoay 0,4 rad | 400 ô | 1.000 | 2.500 | 5.000 |
    |---|---|---|---|---|
    | hai ô chung đỉnh | 760 (80.349) | 1.936 (309.353) | 4.900 (1,24 triệu) | 9.858 (3,46 triệu) |
    | góc tính từ tâm từng ô | 3.287 (79.104) | 6.706 (306.699) | 13.870 (1,23 triệu) | 23.045 (3,46 triệu) |
    | có khe hở 1 px | 760 (68.600) | 1.936 (267.832) | 4.900 (1,08 triệu) | 9.858 (3,05 triệu) |

  - **Sửa:** path không vượt trần đi đúng đường cũ (`a_path_under_every_limit_is_not_split`). Path vượt trần cặp hay `U_PATH` thì
    `Prepared::split` tách thành phần có vùng trong rời nhau sau snap 1/256 px (hộp bao rời nhau, hoặc một cạnh ngăn được hai đa giác
    ≤ 16 cạnh, tính bằng số nguyên). Phần là một đa giác lồi thì chia quạt; phần khác qua lyon, chỉ bỏ khỏi phép đếm
    hai đoạn thẳng không chạm nhau (cặp có đường cong vẫn đếm theo hộp bao). Công
    của lần kiểm thất bại vẫn tính, tổng vẫn bị `U_PATH` chặn, và trần cặp tính trên cả path. Trọng số mới `CONTOUR` 1.200, `PART` 1.500.
  - **Kết quả**, đơn vị công của 5.000 ô: chung đỉnh 15,60 triệu, góc từ tâm 12,41 triệu, có khe 14,74 triệu, đều vẽ được. Thời gian
    (release, home1, cổng độc quyền, `NonZero`, nhỏ nhất của 60 lần, ba vòng; `e462b-measure`): 17,8–17,9 / 11,4–11,5 / 14,2–14,4 ms; 1.000 ô
    chung đỉnh đi đường cũ 4,0–4,4 ms. Hàng "một path ≤ 16 ms" **không đạt** ở 5.000 ô chung đỉnh (vượt khoảng 12 %), đạt ở hai lưới kia.
    Số cũ khi máy có việc khác là 18,0 / 17,7 / 21,5 ms (`e462-g4`); ước lượng 10 tới 12 ms quy từ đó đã bị bỏ. Lưới 6.000 ô: chỉ kiểu góc từ tâm còn vẽ được. Mũi tên lõm: 2.000 hình vẽ được, 3.000 thì không.
  - **Đúng luật tô:** lưới khớp từng mẫu với tô riêng từng ô, ở cả hai luật và hai chế độ mẫu. 2.000 path ngẫu nhiên, tô theo phần so với tô chung:
    lệch 3 mẫu mỗi luật, ở một path; số vòng quấn tính thẳng từ biên cho thấy cả 3 là lỗi của lượt lyon tô chung. 14 đột biến, xem lượt
    `e462-mut0`, `e462-mut1`.
  - **Chi phí path nhỏ:** path dưới trần không tách, tiêu đúng số đơn vị công như trước, chỉ thêm một phép so với `U_PATH`. **Chưa đếm được
    lệnh máy:** `perf stat` trên home1 không cho số (`e462-count`), và không cài thêm công cụ.
  - **Lỗi có sẵn, chưa sửa (issue #474):** 400 ô góc từ tâm, `EvenOdd`: lyon tô chung sai 41 pixel ở 1 mẫu (159 mẫu ở 4 mẫu). Path đó dưới
    mọi trần nên ảnh giữ như cũ. `NonZero` kín ở đúng lưới này nhưng **không** tránh được lỗi: khảo sát 150 góc 0,01–1,50 rad, góc từ tâm,
    100 ô ở 0,60 rad thiếu 81 pixel, 225 ô ở 0,51 rad thiếu 79. Dùng chung toạ độ đỉnh, hay có khe 1 px, thì 0 mẫu sai ở cả 150 góc, sáu cỡ
    lưới 100–1.200 ô, hai luật (`e462b-survey`, `e462b-survey2`).
  - **Với #175: không giải được phần nào.** Tô biểu đồ 10.000 điểm và chuỗi 1.000 cubic Bézier mỗi hình chỉ có một đường con (0 cặp xa ở
    chuỗi Bézier), nên không tách được và vẫn bị `U_PATH` từ chối.
  - **Đề xuất cho ứng dụng, không thêm API:** đọc `Diagnostics::paths_dropped` trước và sau khung; tìm đúng path bằng cách vẽ thử từng path
    qua `OffscreenRenderer::render`. Đã ghi ở `docs/SDK.md`, mục path.

- 2026-12-25, **issue #474 và #476: hàn đỉnh gần trùng, và tách trước khi đếm cặp.** Thay hai điều ở mục trên: "path không vượt trần đi
  đúng đường cũ" và "lỗi có sẵn, chưa sửa (issue #474)". Không trần nào đổi.
  - **Gốc của #474 là lượt quét của lyon**, không phải bộ lọc tam giác hay phép snap. Khảo sát 150 góc, bốn cỡ lưới (4, 100, 225, 400 ô), góc
    tính từ tâm, 4 mẫu mỗi pixel, tổng số mẫu sai (lượt `pf-red1`):

    | Cách tô | `NonZero` | `EvenOdd` |
    |---|---|---|
    | lyon, lưới thô | 4.478 | 1.111 |
    | như trước (có bộ lọc và tô lại biên) | 2.370 | 625 |
    | lyon, đầu vào snap về 1/256 px | 29 | 36 |
    | lyon, đỉnh gần trùng đã hàn | 31 | 31 |
    | tô theo phần | 7 | 11 |

    Đỉnh chung lệch nhau tối đa 6,1e-5 px. Lyon coi đỉnh cách cạnh không quá nửa tolerance (0,025 px) là nằm trên cạnh, nên cạnh gần
    trùng khít bị xếp sai thứ tự; đây là đọc từ mã lyon 1.0.23, chưa lần theo từng sự kiện. Ở các ca còn sai được in ra, mỗi ca một tới ba mẫu; hình đối chiếu
    của khảo sát dùng đỉnh chưa hàn nên tự nó cũng lệch một nút snap.
  - **Sửa:** (1) `Path::weld`: khi tô path nhiều đường con, đầu mút cách một đầu mút trước đó không quá `2^-21` lần toạ độ lớn nhất, và không
    quá 1/512 px, lấy đúng toạ độ của nó. (2) Path có từ hai đa giác lồi trở lên thử `Prepared::check_parts` trước; không vừa trần thì trả lại
    công của path (công của khung vẫn tính) và đi đường cũ, nên path trước đây tô được vẫn tô được. Trường hợp xấu nhất, một path bị từ chối
    sau khi tiêu tới hai lần `U_PATH`.
  - **#476, đếm công của 5.000 ô:** lượt đếm cặp đầu, luôn kết thúc bằng từ chối, là phần thừa. Lưới giờ không qua đếm cặp và không qua lyon:

    | Lưới | Đơn vị công trước | Sau | Phép so sau |
    |---|---|---|---|
    | hai ô chung đỉnh | 15,60 triệu | 11,38 triệu | 539.885 |
    | góc tính từ tâm từng ô | 12,41 triệu | 11,38 triệu | 539.878 |
    | có khe hở 1 px | 14,74 triệu | 11,03 triệu | 424.950 |

    Số ở cột "Sau" chưa gồm phép tìm đỉnh chữ T và công hàn đỉnh (mục 2026-12-26). **Còn nợ:** thời gian thật trên home1, chạy độc quyền, bằng
    `measure_merged_quads` (lệnh ở chú thích của test); chưa biết hàng "≤ 16 ms" có đạt không.
  - **Đổi thấy được:** lưới của ô kề nhau không còn chung đỉnh, 4 đỉnh mỗi ô thay vì khoảng 1.
  - **Kiểm:** lưới tứ giác ở 30 góc và lưới ô lõm ở 30 góc, hai luật, khớp từng mẫu với tô riêng từng ô, không mẫu nào phủ hai lần; 2.000 path ngẫu nhiên so
    với tô chung như trước. Bảy đột biến (`pf-m1`, `pf-mutall`, `pf-mutall2`) đều bị bắt; một cái (không tra ô bên cạnh khi hàn) chỉ bị bắt sau khi thêm ca đỉnh nằm hai bên biên ô.

- 2026-12-26, **sửa sau review của mục trên.**
  - **Miền toạ độ kiểm trước khi hàn** (`Path::prepare_fill`): ở scale cực lớn khoá ô bão hoà `i64`, mọi đỉnh dồn một ô và phép hàn tốn `n²`
    bước rồi path mới bị từ chối.
  - **Đỉnh chữ T (gạch so le) là lỗi do mục trên gây ra.** Tường 7 × 12 viên 16 × 8 px, 31 góc, hai luật, hai chế độ mẫu: tô như trước 0 mẫu
    hở, 0 phủ hai lần; tô theo phần 104 hở, 2 phủ hai lần. Snap làm cạnh dài lệch tới một nút so với hai cạnh ngắn bên kia. Nay lần tách đầu
    bỏ cuộc khi hai đa giác `meets_in_a_tee` (cách không quá 2 nút), và path đi đường tô chung. **Giới hạn còn lại, như trước mục trên:** tường vượt trần
    khi tô chung vẫn bị tách, nên vẫn có thể hở.
  - **Công hàn đỉnh:** `weights::WELD` = 100 mỗi đoạn cộng `TEST` mỗi đỉnh gốc phải xét, chỉ tính vào ngân sách khung, không vào `U_PATH`, để path sát
    trần không bị mất. 100 là ước lượng, **chưa đo**; đo cùng `measure_merged_quads` (nợ ở mục trên). Công ghi trong cache lưới nay là công tính vào khung.
  - Công của path 5.000 ô nay (gồm phép tìm đỉnh chữ T, chưa gồm công hàn): chung đỉnh 12,29 triệu đơn vị (843.677 phép so), góc tính từ tâm 12,29 triệu
    (843.670), có khe hở 11,27 triệu (503.814).

- 2026-12-26, **issue #482: hàn đỉnh chữ T của path vượt trần.** Thay "Giới hạn còn lại" ở mục trên. Không trần nào đổi.
  - **Gốc:** đỉnh chữ T lệch cạnh dài tới một nút sau snap, nên hai viên kề nhau lẹm nhau và bị gom vào một phần; mỗi chỗ lẹm là
    một cặp thật. Ở góc 0,4 rad tường 2.000 viên có 4.618 cặp, trên trần 4.096.
  - **Chọn hướng (a)**, trong `graphics/path/tees.rs`. (b) phải viết bộ quét mới. (c) bớt được cặp nhưng các viên vẫn chung một phần, phải qua
    lyon, và cạnh chung vẫn hở.
  - **Cách làm:** chỉ khi lần tách đầu dừng vì đỉnh chữ T **và** tô chung vượt trần. Đỉnh cách cạnh của đa giác lồi kế bên không quá
    1/512 px (đo trước snap) được chèn vào cạnh đó, nên hai phía có đúng cùng các cạnh. Viên có đỉnh chèn chia quạt từ tâm, không qua lyon.
  - **Khi nào bỏ cuộc** (rồi tách như trước, có thể hở): hai hình có hộp bao cách nhau không quá 5 nút mà không cùng là đa giác lồi (≤ 16 cạnh), chồng nhau quá
    1/512 px, hay có đỉnh cách cạnh hoặc cách đỉnh khác dưới 4 nút mà không phải chỗ chạm, hay một hình có hơn hai đỉnh chạm cùng một cạnh (hình mảnh dưới một nút: cạnh đi theo cả đỉnh ở phía xa nên lấn vào hình). Chèn và snap dời mỗi điểm chưa tới 1,3 nút, nên với
    khoảng 4 nút không đỉnh nào vượt qua cạnh nào. Đây là lập luận, test chỉ kiểm mẫu.
  - **Công của path** (trần 16 triệu), gồm lượt tô chung bị từ chối: 2.000 viên 5,62–6,30 triệu; 5.000 viên 13,85–15,08 triệu, nên 5.000 viên đã sát trần.
    Công tính vào khung: 6,63–7,32 triệu và 16,4–20,6 triệu, vì hai lần thử đầu cũng tính; các đường con chỉ dựng và tính vào khung một lần
    (trước khi dùng lại: 9,03–9,72 và 22,4–32,6 triệu). Trường hợp xấu nhất, một path tiêu tới ba lần `U_PATH` của khung (trước là hai).
  - **Kiểm từng mẫu**, 1 và 4 mẫu, hai luật: tường so le 7 × 12 và tường viên dài ngẫu nhiên ở 31 góc, chiều vẽ cùng và xen kẽ; 2.000 và 5.000 viên ở sáu góc. Ngoài
    dải 1/64 px quanh mạch: khớp tô riêng từng viên. Trong dải đó mốc tô riêng tự nó hở, nên đòi đúng một lần phủ ở mạch trong, không quá một ở mép ngoài.
  - **Đột biến:** 12 cái, 11 bị bắt (đảo hướng tam giác của quạt chỉ bị bắt sau khi thêm ca; bỏ phép kiểm hướng của quạt sau snap trong `fan_with_tees`
    bị bắt bằng hình mảnh năm đỉnh do review dựng). Một cái còn sống: bỏ khoảng 4 nút tính từ góc trong `join`: các ca gần góc đã thử vẫn bị cạnh kề
    góc từ chối, và theo lập luận thì đỉnh bị chèn vào cả hai cạnh sẽ bị phép kiểm hướng của quạt chặn.
  - **Còn nợ:** thời gian thật (release, home1, độc quyền), và trọng số `weights::TEE` = 50 mới là ước lượng. Đo thô `measure_tees` (release, home2, không độc quyền, tường 5.000 viên,
    19.602 đỉnh): khoảng 113 ns mỗi đỉnh chữ T, khoảng 250 ns mỗi đường con (`CONTOUR` tính 1.200). Vậy 50 là thấp khoảng hai lần, còn hai mục cộng lại
    tính khoảng 7,0 triệu đơn vị cho khoảng 3,5 ms. Giữ 50: riêng `TEE` quá khoảng 97 thì tường 5.000 viên lại bị từ chối, nên phải chốt cùng `CONTOUR`.

## Phụ lục A. Lệnh Python đã chạy (cục bộ, không ghi tệp)

Mỗi khối chạy bằng `python - <<'EOF' … EOF` ở gốc repo (khối có chữ tiếng Việt trong `print` cần
`PYTHONIOENCODING=utf-8` trên Windows). Kết quả in ngay dưới khối.

### A.1 Đếm pixel golden (2.3, 6.2)

Giải mã PNG RGBA8 bằng `zlib` (bỏ lọc 0–4 theo đặc tả PNG), đếm pixel đúng bằng nền `(26, 26, 26)`, đúng bằng mực
`(242, 140, 26)` (mã sRGB 8 bit của nền `Color::rgb(0.1, 0.1, 0.1)`, `golden_cpu.rs:26`, và mực
`Color::rgb(0.95, 0.55, 0.1)`, `:437`), còn lại là mép; cộng byte của bốn tệp và của cả thư mục.

```python
import struct, zlib, os
D='crates/macon-engine/tests/golden/cpu'
def png_rgba(path):
    d=open(path,'rb').read(); assert d[:8]==b'\x89PNG\r\n\x1a\n'
    i=8; idat=b''
    while i<len(d):
        n=struct.unpack('>I',d[i:i+4])[0]; t=d[i+4:i+8]; c=d[i+8:i+8+n]; i+=12+n
        if t==b'IHDR': w,h,bd,ct=struct.unpack('>IIBB',c[:10]); assert (bd,ct)==(8,6)
        elif t==b'IDAT': idat+=c
    raw=zlib.decompress(idat); bpp=4; stride=w*bpp; out=bytearray(); prev=bytearray(stride); p=0
    for _ in range(h):
        f=raw[p]; line=bytearray(raw[p+1:p+1+stride]); p+=1+stride
        for x in range(stride):
            a=line[x-bpp] if x>=bpp else 0; b=prev[x]; c=prev[x-bpp] if x>=bpp else 0
            if f==1: line[x]=(line[x]+a)&255
            elif f==2: line[x]=(line[x]+b)&255
            elif f==3: line[x]=(line[x]+(a+b)//2)&255
            elif f==4:
                pa,pb,pc=abs(b-c),abs(a-c),abs(a+b-2*c)
                line[x]=(line[x]+(a if pa<=pb and pa<=pc else b if pb<=pc else c))&255
        out+=line; prev=line
    return w,h,out
BG=(26,26,26); INK=(242,140,26); tot=0
for n in ['1x','1_25x','1_5x','2x']:
    f=f'{D}/path_{n}.png'; w,h,px=png_rgba(f)
    bg=ink=0
    for k in range(w*h):
        rgb=tuple(px[4*k:4*k+3])
        bg+=rgb==BG; ink+=rgb==INK
    edge=w*h-bg-ink; sz=os.path.getsize(f); tot+=sz
    print(f'path_{n}.png {w}x{h} bg={bg} ink={ink} edge={edge} ({100*edge/(w*h):.2f}%) bytes={sz}')
print('path_* total', tot, '; dir total', sum(os.path.getsize(os.path.join(D,f)) for f in os.listdir(D)))
```

Kết quả (máy dev, Python 3.10, 2026-12-16, chạy lại ở vòng sửa 1):

```text
path_1x.png 120x80 bg=7464 ink=1463 edge=673 (7.01%) bytes=2354
path_1_25x.png 150x100 bg=11731 ink=2368 edge=901 (6.01%) bytes=2950
path_1_5x.png 180x120 bg=17001 ink=3504 edge=1095 (5.07%) bytes=3613
path_2x.png 240x160 bg=30519 ink=6494 edge=1387 (3.61%) bytes=4779
path_* total 13696 ; dir total 45424
```

Tổng byte `2.354 + 2.950 + 3.613 + 4.779 = 13.696 B` (6.2); cả thư mục 45.424 B (2.1).

### A.2 Mô hình mép (2.4)

Chạy bằng `python - <<'EOF' … EOF` ở gốc repo; in ra đúng các số của bảng 2.4 (hàng `m4_16p`, `off_16p`: pixel mà 16
điểm phủ một phần; `m4_a`, `off_a`, `g_a`: so diện tích, mọi pixel bị cắt; `gpu`: GPU 4 mẫu lượng tử so tham chiếu 4 mẫu).

```python
import random, math
s2l = lambda c: c/12.92 if c <= 0.04045 else ((c+0.055)/1.055)**2.4
def l2s8(l):
    l=min(max(l,0.0),1.0); s=l*12.92 if l<=0.0031308 else 1.055*l**(1/2.4)-0.055
    return int(math.floor(s*255+0.5))
DEC=[s2l(i/255) for i in range(256)]
G16=[((i+.5)/4,(j+.5)/4) for j in range(4) for i in range(4)]
M4=[(6/16,2/16),(14/16,6/16),(2/16,10/16),(10/16,14/16)]
C1=[(.5,.5)]
def cov(pts,nx,ny,c): return sum(nx*x+ny*y<=c for x,y in pts)/len(pts)
def area(nx,ny,c):
    poly=[(0,0),(1,0),(1,1),(0,1)]; out=[]
    f=lambda p: nx*p[0]+ny*p[1]-c
    for i in range(4):
        a=poly[i]; b=poly[(i+1)%4]; fa=f(a); fb=f(b)
        if fa<=0: out.append(a)
        if (fa<=0)!=(fb<=0):
            t=fa/(fa-fb); out.append((a[0]+t*(b[0]-a[0]),a[1]+t*(b[1]-a[1])))
    s=0
    for i in range(len(out)):
        x1,y1=out[i]; x2,y2=out[(i+1)%len(out)]; s+=x1*y2-x2*y1
    return abs(s)/2
def run(ink,bg,N=200000,seed=0x5eed_9a7e):
    random.seed(seed)
    il=[s2l(v) for v in ink]; bl=[s2l(v) for v in bg]
    comp=lambda cv: [l2s8(cv*il[k]+(1-cv)*bl[k]) for k in range(3)]
    d=lambda a,b: max(abs(x-y) for x,y in zip(a,b))
    def gpu4(k):
        si=[l2s8(v) for v in il]; sb=[l2s8(v) for v in bl]
        return [l2s8((k*DEC[si[ch]]+(4-k)*DEC[sb[ch]])/4) for ch in range(3)]
    R={k:[] for k in ['m4_16p','off_16p','m4_a','off_a','g_a','gpu']}
    for _ in range(N):
        th=random.uniform(0,2*math.pi); nx,ny=math.cos(th),math.sin(th)
        vs=[nx*x+ny*y for x,y in [(0,0),(1,0),(0,1),(1,1)]]
        c=random.uniform(min(vs),max(vs))
        c16=cov(G16,nx,ny,c); c4=cov(M4,nx,ny,c); c1=cov(C1,nx,ny,c); ca=area(nx,ny,c)
        r16=comp(c16); r4=comp(c4); r1=comp(c1); ra=comp(ca)
        if 0<c16<1:
            R['m4_16p'].append(d(r4,r16)); R['off_16p'].append(d(r1,r16))
        R['m4_a'].append(d(r4,ra)); R['off_a'].append(d(r1,ra)); R['g_a'].append(d(r16,ra))
        R['gpu'].append(d(gpu4(round(c4*4)),r4))
    return R
def st(v):
    v=sorted(v); n=len(v)
    return f"n={n} >3={100*sum(x>3 for x in v)/n:.1f}% mean={sum(v)/n:.2f} p95={v[int(0.95*n)]} max={v[-1]}"
for name,ink in [('white',(1,1,1)),('ink',(0.95,0.55,0.1))]:
    R=run(ink,(0.1,0.1,0.1))
    print(name)
    for k,v in R.items(): print(' ',k,st(v))
```

Kết quả (máy dev, Python 3, 2026-12-16):

```text
white
  m4_16p n=149799 >3=74.7% mean=18.30 p95=50 max=76
  off_16p n=149799 >3=100.0% mean=69.39 p95=152 max=162
  m4_a n=200000 >3=78.8% mean=17.60 p95=58 max=97
  off_a n=200000 >3=86.6% mean=54.42 p95=150 max=162
  g_a n=200000 >3=50.6% mean=6.29 p95=22 max=76
  gpu n=200000 >3=0.0% mean=0.00 p95=0 max=0
ink
  m4_16p n=149799 >3=74.7% mean=17.09 p95=46 max=71
  off_16p n=149799 >3=100.0% mean=65.14 p95=143 max=153
  m4_a n=200000 >3=77.5% mean=16.48 p95=54 max=91
  off_a n=200000 >3=85.8% mean=51.01 p95=141 max=153
  g_a n=200000 >3=49.1% mean=5.89 p95=20 max=71
  gpu n=200000 >3=0.0% mean=0.17 p95=1 max=1
```

### A.3 Lượng tử theo mẫu, màu ngẫu nhiên (2.4, hàng cuối)

```python
import random, math
s2l = lambda c: c/12.92 if c <= 0.04045 else ((c+0.055)/1.055)**2.4
def l2s8(l):
    l=min(max(l,0.0),1.0); s=l*12.92 if l<=0.0031308 else 1.055*l**(1/2.4)-0.055
    return int(math.floor(s*255+0.5))
DEC=[s2l(i/255) for i in range(256)]
random.seed(7); hist={}
for _ in range(200000):
    ink=random.random(); bg=random.random(); a=random.random(); k=random.randint(0,4)
    il=s2l(ink); bl=s2l(bg); top=a*il+(1-a)*bl
    gpu=l2s8((k*DEC[l2s8(top)]+(4-k)*DEC[l2s8(bl)])/4)
    ref=l2s8((k/4)*top+(1-k/4)*bl)
    e=abs(gpu-ref); hist[e]=hist.get(e,0)+1
print(sorted(hist.items()))
```

Kết quả: `[(0, 177555), (1, 22445)]`.

Giới hạn của mô hình: một cạnh thẳng mỗi pixel (không góc, không đường cong, không nét mảnh hơn 1 px); GPU giả định lưu
đúng `l2s8` mỗi mẫu và resolve làm tròn đúng (WP-MSAA 2.4 đo một chỗ GPU làm tròn khác 1 mã). Số thật của 6 ô tính ở b1.

### A.4 Mẫu nằm trên cạnh, luật hoà, trần loại theo chế độ (3.14, vòng sửa 1)

In: (a) bốn phép thử "mẫu nằm đúng trên đoạn" bằng phân số chính xác, và các `k` dp nguyên cho cạnh đứng qua tâm pixel;
(b) top-left trên hai tam giác chung đường chéo (số tam giác phủ mỗi tâm); (c) quy tắc cũ (loại pixel có mẫu cách cạnh
< 2/256 px) trên mô hình 2.4; (d) quy tắc mới: tỉ lệ mẫu không chắc trên mẫu cách cạnh ≤ 1 px, từng chế độ, đoạn ngẫu
nhiên đầu mút thực, `b = 8`, `δ = 2^−22 × max(|x|, |y|, W)`; (e) đoạn có đầu mút dp nguyên × scale: đỉnh chắc chắn và số mẫu
nằm đúng trên cạnh.

```python
import random, math
from fractions import Fraction as F
def on_seg(s,a,b):
    cr=(b[0]-a[0])*(s[1]-a[1])-(b[1]-a[1])*(s[0]-a[0])
    return cr==0 and min(a[0],b[0])<=s[0]<=max(a[0],b[0]) and min(a[1],b[1])<=s[1]<=max(a[1],b[1])
q=lambda x,y:(F(x),F(y))
print('a1', on_seg(q(F(6,16),F(2,16)),q(F(1,4),0),q(F(1,2),F(1,4))))
print('a2', on_seg(q(F(6,16),F(2,16)),q(0,0),q(3,1)))
print('a3', on_seg(q(F(1,2),F(1,2)),q(0,0),q(1,1)))
for s in [F(1),F(5,4),F(3,2),F(2)]:
    print('a4 scale',s,'k:',[k for k in range(8) if (k*s)%1==F(1,2)])
def tl_inside(tri,p):
    a,b,c=tri
    if (b[0]-a[0])*(c[1]-a[1])-(b[1]-a[1])*(c[0]-a[0])<0: b,c=c,b
    for u,v in ((a,b),(b,c),(c,a)):
        e=(v[0]-u[0])*(p[1]-u[1])-(v[1]-u[1])*(p[0]-u[0]); dx,dy=v[0]-u[0],v[1]-u[1]
        if e<0 or (e==0 and not (dy<0 or (dy==0 and dx>0))): return False
    return True
T1=(q(0,0),q(2,0),q(2,2)); T2=(q(0,0),q(2,2),q(0,2))
print('b', [sum(tl_inside(t,q(F(2*i+1,2),F(2*j+1,2))) for t in (T1,T2)) for i in range(2) for j in range(2)])
M4=[(6/16,2/16),(14/16,6/16),(2/16,10/16),(10/16,14/16)]; C1=[(.5,.5)]
G16=[((i+.5)/4,(j+.5)/4) for j in range(4) for i in range(4)]
random.seed(0x5eed_9a7e); N=200000; ex4=ex1=part=ex4p=0
for _ in range(N):
    th=random.uniform(0,2*math.pi); nx,ny=math.cos(th),math.sin(th)
    vs=[nx*x+ny*y for x,y in [(0,0),(1,0),(0,1),(1,1)]]; c=random.uniform(min(vs),max(vs))
    near=lambda pts: any(abs(nx*x+ny*y-c)<2/256 for x,y in pts)
    c16=sum(nx*x+ny*y<=c for x,y in G16); p=0<c16<16; part+=p
    e4=near(M4); ex4+=e4; ex1+=near(C1); ex4p+=e4 and p
print(f'c cut={N}: X4 {100*ex4/N:.2f}%  Off {100*ex1/N:.2f}%  X4/edge16 {100*ex4p/part:.2f}% (n={part})')
STEP=2.0**-8; RF=math.sqrt(2)*STEP
def unsure(v,W):
    d=2.0**-22*max(abs(v[0]),abs(v[1]),W)
    return any(abs((c/STEP)%1-0.5)*STEP<d for c in v)
def dist(p,a,b):
    ax,ay=b[0]-a[0],b[1]-a[1]; t=((p[0]-a[0])*ax+(p[1]-a[1])*ay)/(ax*ax+ay*ay); t=min(max(t,0),1)
    return math.hypot(p[0]-a[0]-t*ax,p[1]-a[1]-t*ay)
def run(W,seed=11,N=6000):
    random.seed(seed); den={'X4':0,'Off':0}; flag={'X4':0,'Off':0}; nv=nu=0
    for _ in range(N):
        a=(random.uniform(8,W-48),random.uniform(8,W-48)); L=random.uniform(2,40); th=random.uniform(0,2*math.pi)
        b=(a[0]+L*math.cos(th),a[1]+L*math.sin(th))
        ua,ub=unsure(a,W),unsure(b,W); nv+=2; nu+=ua+ub; u=ua or ub
        for py in range(int(min(a[1],b[1]))-2,int(max(a[1],b[1]))+3):
            for px in range(int(min(a[0],b[0]))-2,int(max(a[0],b[0]))+3):
                for mode,pts in (('X4',M4),('Off',C1)):
                    for sx,sy in pts:
                        d=dist((px+sx,py+sy),a,b)
                        if d<=1: den[mode]+=1; flag[mode]+=u and d<RF
    return nu/nv, {m:100*flag[m]/den[m] for m in den}
for W in (1024,4096):
    fu,r=run(W); print(f'd W={W}: unsure vertices {100*fu:.1f}%  X4 {r["X4"]:.3f}%  Off {r["Off"]:.3f}%')
random.seed(5); on={'X4':0,'Off':0}; cert=tot=0
M4F=[(F(6,16),F(2,16)),(F(14,16),F(6,16)),(F(2,16),F(10,16)),(F(10,16),F(14,16))]; C1F=[(F(1,2),F(1,2))]
for _ in range(3000):
    s=random.choice([F(1),F(5,4),F(3,2),F(2)])
    a=(random.randint(1,200)*s,random.randint(1,200)*s); b=(a[0]+random.randint(-6,6)*s,a[1]+random.randint(-6,6)*s)
    if a==b: continue
    for v in (a,b):
        tot+=1; cert+=not unsure((float(v[0]),float(v[1])),4096)
    for py in range(int(min(a[1],b[1])),int(max(a[1],b[1]))+1):
        for px in range(int(min(a[0],b[0])),int(max(a[0],b[0]))+1):
            for mode,pts in (('X4',M4F),('Off',C1F)):
                for sx,sy in pts:
                    on[mode]+=on_seg((px+sx,py+sy),a,b)
print(f'e certain {cert}/{tot}; samples exactly on an edge: X4 {on["X4"]}, Off {on["Off"]}')
```

Kết quả (máy dev, Python 3.10, 2026-12-16):

```text
a1 True
a2 True
a3 True
a4 scale 1 k: []
a4 scale 5/4 k: [2, 6]
a4 scale 3/2 k: [1, 3, 5, 7]
a4 scale 2 k: []
b [1, 1, 1, 1]
c cut=200000: X4 4.90%  Off 1.19%  X4/edge16 6.51% (n=149799)
d W=1024: unsure vertices 23.3%  X4 0.212%  Off 0.201%
d W=4096: unsure vertices 74.0%  X4 0.474%  Off 0.484%
e certain 5972/5972; samples exactly on an edge: X4 2394, Off 3438
```

Giới hạn: (d) chỉ có đoạn thẳng rời, coi mọi đoạn là cạnh biên, `b = 8`; lưới thật (đường cong làm phẳng, nối, nét
mảnh) tính ở b1 (`uncertain_samples_stay_under_one_percent_per_mode`).

### A.5 Thống kê G-3 và ca nét gradient tự cắt (6.1, vòng sửa 1)

In: (a) trên mô hình 2.4 (mực golden, pixel 16 điểm phủ một phần): trung bình và lớn nhất của tham chiếu 4 mẫu so 16 điểm,
của GPU mô hình (lưu 8 bit mỗi mẫu) so 16 điểm, và hiệu từng pixel giữa hai số; (b) ca tự cắt của 6.1: bội ở bốn góc pixel,
`t` của gradient tại tâm, giá trị mong đợi (số thực), giá trị khi lưu 8 bit sau mỗi lần trộn, và giá trị theo cách cũ
`độ phủ × sample`.

```python
import random, math
s2l = lambda c: c/12.92 if c <= 0.04045 else ((c+0.055)/1.055)**2.4
def l2s8(l):
    l=min(max(l,0.0),1.0); s=l*12.92 if l<=0.0031308 else 1.055*l**(1/2.4)-0.055
    return int(math.floor(s*255+0.5))
DEC=[s2l(i/255) for i in range(256)]
G16=[((i+.5)/4,(j+.5)/4) for j in range(4) for i in range(4)]
M4=[(6/16,2/16),(14/16,6/16),(2/16,10/16),(10/16,14/16)]
il=[s2l(v) for v in (0.95,0.55,0.1)]; bl=[s2l(v) for v in (0.1,0.1,0.1)]
comp=lambda cv: [l2s8(cv*il[k]+(1-cv)*bl[k]) for k in range(3)]
d=lambda a,b: max(abs(x-y) for x,y in zip(a,b))
si=[l2s8(v) for v in il]; sb=[l2s8(v) for v in bl]
gpu4=lambda k: [l2s8((k*DEC[si[ch]]+(4-k)*DEC[sb[ch]])/4) for ch in range(3)]
random.seed(0x5eed_9a7e); a=[]; b=[]; dd=[]
for _ in range(200000):
    th=random.uniform(0,2*math.pi); nx,ny=math.cos(th),math.sin(th)
    vs=[nx*x+ny*y for x,y in [(0,0),(1,0),(0,1),(1,1)]]; c=random.uniform(min(vs),max(vs))
    c16=sum(nx*x+ny*y<=c for x,y in G16)/16; k=sum(nx*x+ny*y<=c for x,y in M4)
    if 0<c16<1:
        r16=comp(c16); r4=comp(k/4); g=gpu4(k)
        a.append(d(r4,r16)); b.append(d(g,r16)); dd.append(d(g,r16)-d(r4,r16))
n=len(a)
print(f'a n={n} ref4-16 mean={sum(a)/n:.3f} max={max(a)}; gpu-16 mean={sum(b)/n:.3f} max={max(b)}; diff min={min(dd)} max={max(dd)} mean={sum(dd)/n:.3f}')
A=[0.5,0,0,0.5]; B=[0,0,0.5,0.5]; bg=[s2l(0.1)]*3
def grad(x): t=min(max((x-10)/40,0),1); return [A[i]*(1-t)+B[i]*t for i in range(4)]
def blend(src,dst): return [src[i]+(1-src[3])*dst[i] for i in range(3)]
def dist_line(p,a,b):
    ax,ay=b[0]-a[0],b[1]-a[1]; return abs(ax*(p[1]-a[1])-ay*(p[0]-a[0]))/math.hypot(ax,ay)
for px,py in [(29,29),(19,19),(40,19)]:
    cx,cy=px+.5,py+.5
    m=[sum(dist_line((cx+sx,cy+sy),a,b)<4 for a,b in [((10,10),(50,50)),((50,10),(10,50))])
       for sx,sy in [(-.5,-.5),(.5,-.5),(-.5,.5),(.5,.5)]]
    src=grad(cx); mult=min(m); exact=bg; qv=[l2s8(c) for c in bg]
    for _ in range(mult):
        exact=blend(src,exact); qv=[l2s8(v) for v in blend(src,[DEC[c] for c in qv])]
    cov=[src[i]+(1-src[3])*bg[i] for i in range(3)]
    print('b pixel',(px,py),'corners',m,'t=%.4f'%((cx-10)/40),'exact',[l2s8(c) for c in exact],'8bit',qv,'old',[l2s8(c) for c in cov])
```

Kết quả (máy dev, Python 3.10, 2026-12-16):

```text
a n=149799 ref4-16 mean=17.091 max=71; gpu-16 mean=17.202 max=71; diff min=-1 max=1 mean=0.112
b pixel (29, 29) corners [2, 2, 2, 2] t=0.4875 exact [167, 8, 163] 8bit [167, 9, 164] old [140, 16, 137]
b pixel (19, 19) corners [1, 1, 1, 1] t=0.2375 exact [167, 16, 99] 8bit [167, 16, 99] old [167, 16, 99]
b pixel (40, 19) corners [1, 1, 1, 1] t=0.7625 exact [99, 16, 167] 8bit [99, 16, 167] old [99, 16, 167]
```

Giới hạn: (b) tính bội từ hình học hai dải nét thẳng (khoảng cách tới đường tâm < 4), không từ lưới lyon; bội ở bốn góc
bằng nhau nên mọi mẫu trong pixel cùng bội. b1 kiểm bội trên lưới thật (`per_sample_blend_counts_overlap_twice`).

### A.6 Phản ví dụ của tham chiếu và oracle (3.14, 6.4, sửa 2026-12-17)

In: (a) tỉ lệ loại của hình chữ nhật có cạnh trái giữa hai nút snap; (b) tỉ lệ mẫu so với tỉ lệ pixel trên mô hình A.4 (d);
(c) dải `[0; 3/16)` trên hai bảng vị trí mẫu, và cỡ tích của hàm cạnh; (d) bội hai bên cạnh chung cùng phía; (e) ngưỡng của
oracle 2.

```python
import math,random
M4=[(6/16,2/16),(14/16,6/16),(2/16,10/16),(10/16,14/16)]; C1=[(.5,.5)]; MODES=(('X4',M4),('Off',C1))
STEP=2.0**-8; R=math.sqrt(2)*STEP
delta=lambda v,W:2.0**-22*max(abs(v[0]),abs(v[1]),W)
unsure=lambda v,W:any(abs((c/STEP)%1-0.5)*STEP<delta(v,W) for c in v)
def dist(p,a,b):
    ax,ay=b[0]-a[0],b[1]-a[1]; t=((p[0]-a[0])*ax+(p[1]-a[1])*ay)/(ax*ax+ay*ay); t=min(max(t,0),1)
    return math.hypot(p[0]-a[0]-t*ax,p[1]-a[1]-t*ay)
def scan(edges,W,acc):
    xs=[v[0] for e in edges for v in e]; ys=[v[1] for e in edges for v in e]
    for m,pts in MODES:
        for py in range(int(min(ys))-2,int(max(ys))+3):
            for px in range(int(min(xs))-2,int(max(xs))+3):
                near=flag=0
                for sx,sy in pts:
                    d=[(dist((px+sx,py+sy),a,b),unsure(a,W) or unsure(b,W)) for a,b in edges]
                    near+=any(x<=1 for x,_ in d); flag+=any(u and x<R for x,u in d)
                c=acc[m]; c[0]+=near; c[1]+=flag; c[2]+=near>0; c[3]+=flag>0
new=lambda:{'X4':[0]*4,'Off':[0]*4}
show=lambda acc:'  '.join(f'{m}: samples {c[1]}/{c[0]} = {100*c[1]/c[0]:.3f}%, pixels {100*c[3]/c[2]:.3f}%' for m,c in acc.items())
for x in (10.5,10.375):
    v=[(x+1/512,0),(20,0),(20,1000),(x+1/512,1000)]; acc=new(); scan([(v[i],v[(i+1)%4]) for i in range(4)],4096,acc); print('a x0 =',x,'+ 1/512 ',show(acc))
for W in (1024,4096):
    random.seed(11); acc=new()
    for _ in range(6000):
        a=(random.uniform(8,W-48),random.uniform(8,W-48)); L=random.uniform(2,40); th=random.uniform(0,2*math.pi)
        scan([(a,(a[0]+L*math.cos(th),a[1]+L*math.sin(th)))],W,acc)
    print('b W =',W,show(acc))
G2=[(x,y) for x in (.25,.75) for y in (.25,.75)]
print('c strip: standard',sum(x<3/16 for x,_ in M4),' 2x2 grid',sum(x<3/16 for x,_ in G2)); D=2*10**7*256
print('c largest product',D*D,' i64 max',2**63-1,' 2*(2*(2^22-1)*256)^2 fits',2*(2*(2**22-1)*256)**2<2**63)
def inside(t,p):
    e=[(t[(i+1)%3][0]-t[i][0])*(p[1]-t[i][1])-(t[(i+1)%3][1]-t[i][1])*(p[0]-t[i][0]) for i in range(3)]
    return all(v>0 for v in e) or all(v<0 for v in e)
T=[((0,0),(1,0),(0,1)),((0,0),(1,0),(1,1))]
print('d multiplicity below/above AB',*[sum(inside(t,(.5,y)) for t in T) for y in (-.01,.01)])
print(f'e old threshold {0.05+R:.4f}  possible gap {0.05+0.01:.4f}  new threshold (fill) {0.05+0.01+R:.4f}')
```

Kết quả (máy dev, Python 3.10, 2026-12-17):

```text
a x0 = 10.5 + 1/512  X4: samples 0/16149 = 0.000%, pixels 0.000%  Off: samples 1000/4036 = 24.777%, pixels 24.777%
a x0 = 10.375 + 1/512  X4: samples 1000/16149 = 6.192%, pixels 19.849%  Off: samples 0/4038 = 0.000%, pixels 0.000%
b W = 1024 X4: samples 2284/1077094 = 0.212%, pixels 0.606%  Off: samples 542/269323 = 0.201%, pixels 0.201%
b W = 4096 X4: samples 5109/1077472 = 0.474%, pixels 1.357%  Off: samples 1303/269321 = 0.484%, pixels 0.484%
c strip: standard 1  2x2 grid 0
c largest product 26214400000000000000  i64 max 9223372036854775807  2*(2*(2^22-1)*256)^2 fits True
d multiplicity below/above AB 0 2
e old threshold 0.0555  possible gap 0.0600  new threshold (fill) 0.0655
```

### A.7 Sai số cộng dồn khi trộn nhiều lần (6.1, sửa 2026-12-17)

Một kênh, attachment sRGB 8 bit, trộn `m` lần cùng màu. `lo`, `mid`, `hi`: ngưỡng làm tròn dời −0,1, 0, +0,1 mã; `exact`: số thực,
không lượng tử. Cuối cùng: lệch lớn nhất `|mid − lo|`, `|hi − mid|` trên lưới 18 mực × 18 nền × 11 alpha.

```python
import math
s2l=lambda c:c/12.92 if c<=0.04045 else ((c+0.055)/1.055)**2.4
def code(l):
    l=min(max(l,0.0),1.0); return 255*(l*12.92 if l<=0.0031308 else 1.055*l**(1/2.4)-0.055)
DEC=[s2l(i/255) for i in range(256)]; EPS=0.1
q=lambda l,o=0.0:max(0,min(255,math.floor(code(l)+0.5+o)))
def run(a,m,ink,bg):
    lo=mid=hi=q(s2l(bg)); ex=s2l(bg); s=s2l(ink)*a
    for _ in range(m):
        lo=q(s+(1-a)*DEC[lo],-EPS); mid=q(s+(1-a)*DEC[mid]); hi=q(s+(1-a)*DEC[hi],EPS); ex=s+(1-a)*ex
    return lo,mid,hi,round(code(ex),1)
for a,m in ((.5,2),(.1,10),(.01,100)): print(f'factor a={a} m={m}: {(1-(1-a)**m)/a:.2f}')
for ink,bg in ((1.0,0.1),(0.1,1.0)):
    for a in (0.5,0.1,0.01): print('ink',ink,'bg',bg,'a',a,{m:run(a,m,ink,bg) for m in (1,2,10,100,400)})
G=range(0,256,15); A=(1/255,2/255,5/255,.05,.1,.2,.3,.5,.7,.9,1.0)
print('worst',{m:max(max(h-c,c-l) for i in G for b in G for a in A for l,c,h,_ in [run(a,m,i/255,b/255)]) for m in (1,2,3,4,8,16)})
```

Kết quả (máy dev, Python 3.10, 2026-12-17):

```text
factor a=0.5 m=2: 1.50
factor a=0.1 m=10: 6.51
factor a=0.01 m=100: 63.40
ink 1.0 bg 0.1 a 0.5 {1: (188, 188, 188, 188.4), 2: (225, 225, 225, 224.9), 10: (254, 255, 255, 254.9), 100: (254, 255, 255, 255.0), 400: (254, 255, 255, 255.0)}
ink 1.0 bg 0.1 a 0.1 {1: (93, 93, 93, 92.8), 2: (123, 123, 123, 123.0), 10: (211, 212, 212, 211.5), 100: (250, 251, 252, 255.0), 400: (250, 251, 252, 255.0)}
ink 1.0 bg 0.1 a 0.01 {1: (39, 39, 39, 38.6), 2: (48, 48, 49, 48.1), 10: (91, 91, 92, 91.0), 100: (204, 212, 219, 209.0), 400: (204, 212, 219, 253.0)}
ink 0.1 bg 1.0 a 0.5 {1: (188, 188, 188, 188.4), 2: (138, 139, 139, 138.8), 10: (27, 27, 27, 27.0), 100: (26, 26, 26, 25.5), 400: (26, 26, 26, 25.5)}
ink 0.1 bg 1.0 a 0.1 {1: (243, 244, 244, 243.6), 2: (232, 233, 233, 232.6), 10: (159, 161, 162, 160.8), 100: (29, 30, 32, 25.5), 400: (29, 30, 32, 25.5)}
ink 0.1 bg 1.0 a 0.01 {1: (254, 254, 254, 253.9), 2: (253, 253, 253, 252.8), 10: (245, 245, 245, 244.1), 100: (155, 155, 155, 164.2), 400: (91, 113, 135, 46.4)}
worst {1: 1, 2: 2, 3: 3, 4: 4, 8: 8, 16: 16}
```

Giới hạn: `±0,1` mã là giả định về phần cứng, không phải số đo; lưới thử không phải chứng minh cho mọi màu.

### A.8 Hội tụ của cache lưới (3.4, 3.5, sửa 2026-12-17)

Mỗi path là `(byte lưới, công)`, ngân sách khung 50 đơn vị, công mỗi path lớn 100 (vượt ngân sách). `old`: LRU theo byte, lưới
lớn hơn trần không vào cache (bản trước). `new`: mục dùng ở khung này không bị thu hồi. In khung đủ đầu tiên, số khung đủ trong
1.000, path không bao giờ được vẽ, đỉnh cache; rồi số phép so hộp bao của `s` cạnh chồng nhau trên trục quét.

```python
M=2**20; CAP=8*M; BUDGET=50
def run(paths,pin,frames=1000):
    cache={}; seen=set(); first=None; full=peak=0; tick=0
    for f in range(1,frames+1):
        used=0; drawn=[]
        def trim(keep):
            while sum(paths[k][0] for k in cache)>CAP:
                old=[k for k in cache if not keep(k)]
                if not old: break
                del cache[min(old,key=lambda k:cache[k][1])]
        for i,(size,u) in enumerate(paths):
            tick+=1
            if i in cache: cache[i]=(f,tick); drawn.append(i); continue
            if used>=BUDGET or (used>0 and used+u>BUDGET): continue
            used+=u; drawn.append(i)
            if pin or size<=CAP: cache[i]=(f,tick)
            if not pin: trim(lambda k: False)
        if pin: trim(lambda k: cache[k][0]==f)
        peak=max(peak,sum(paths[k][0] for k in cache)); seen|=set(drawn)
        if len(drawn)==len(paths): full+=1; first=first or f
    return first,full,[i for i in range(len(paths)) if i not in seen],round(peak/M,2)
for name,p in [('[9 MiB, small]',[(9*M,100),(1000,1)]),('3 x 5 MiB',[(5*M,100)]*3),('10 x 1 MiB',[(M,100)]*10),('8 x 1 MiB',[(M,100)]*8)]:
    print(name,'old',run(p,False),'new',run(p,True))
for s in (1000,2896,2897): print('tests',s,s*(s-1)//2,s*(s-1)//2<=4<<20)
```

Kết quả (máy dev, Python 3.10, 2026-12-17):

```text
[9 MiB, small] old (None, 0, [1], 0.0) new (2, 999, [], 9.0)
3 x 5 MiB old (None, 0, [2], 5.0) new (3, 998, [], 15.0)
10 x 1 MiB old (None, 0, [9], 8.0) new (10, 991, [], 10.0)
8 x 1 MiB old (8, 993, [], 8.0) new (8, 993, [], 8.0)
tests 1000 499500 True
tests 2896 4191960 True
tests 2897 4194856 False
```

Giới hạn: mô hình chỉ có quy tắc của 3.4 và 3.5 (không có `DEFER_MAX`, không có lỗi hay mục cỡ); b2 kiểm trên mã thật.

### A.9 Ngân sách chỉ so phần công chưa tính (3.5, vòng sửa 1 của 2026-12-17)

Mỗi path là `(tên, w_0 + w_n × n, w_t × tests, u_lyon)`. `old`: bước 3 so cả `u`; `new`: chỉ so `u_lyon`. In path chạy được và `used`.

```python
def frame(paths,budget,whole):
    used=0; ran=[]
    for name,flat,tests,tess in paths:
        free=used==0
        if not free and used+flat>budget: continue
        if not free and used+flat+tests>budget: used=budget; continue
        used+=flat+tests; left=flat+tests+tess if whole else tess
        if not free and used+left>budget: continue
        used+=tess; ran.append(name)
    return ''.join(ran),used
L=[('A',110,90,200),('B',110,190,300)]
for b in (1000,999): print('budget',b,'old',frame(L,b,True),'new',frame(L,b,False))
need=lambda whole:next(b for b in range(5000) if 'B' in frame(L,b,whole)[0])
print('smallest budget that runs B: old',need(True),'new',need(False))
```

Kết quả (máy dev, Python 3.10, 2026-12-17):

```text
budget 1000 old ('A', 700) new ('AB', 1000)
budget 999 old ('A', 700) new ('A', 700)
smallest budget that runs B: old 1300 new 1000
```

### A.10 Byte cache so với byte path của khung (3.4, vòng sửa 1 của 2026-12-17)

`E` = `PATH_ENTRY_BYTES`, giả định 64 như ở 3.4 (b2 chốt). In: một tam giác; các `V` mà cache tốn hơn byte khung; tập ghim toàn mục
lỗi (hay mục cỡ, cùng byte).

```python
E=64; CAP=8*2**20
cache=lambda V,I:8*V+4*I+E
admitted=lambda V,I:12*V+4*I+32
print('triangle: cache',cache(3,3),'admitted',admitted(3,3),'; cache > admitted for V =',[V for V in range(3,1000) if cache(V,0)>admitted(V,0)])
for n in (131072,131073,200000): print(n,'error entries:',n*E,'B =',round(n*E/2**20,2),'MiB, admitted 0, above cap',n*E>CAP)
```

Kết quả (máy dev, Python 3.10, 2026-12-17):

```text
triangle: cache 100 admitted 80 ; cache > admitted for V = [3, 4, 5, 6, 7]
131072 error entries: 8388608 B = 8.0 MiB, admitted 0, above cap False
131073 error entries: 8388672 B = 8.0 MiB, admitted 0, above cap True
200000 error entries: 12800000 B = 12.21 MiB, admitted 0, above cap True
```

### A.11 Điều kiện của hội tụ (3.5, I-P11, vòng sửa 1 của 2026-12-17)

Mỗi path là `(tên, byte cần)`; mỗi khung chỉ một path trượt chạy được (path nào cũng vượt ngân sách công). `state` là cache do list
trước để lại. In từng khung `(path vẽ được, số path trượt, số path hoãn)` tới khung không còn hoãn. `room 11`: không đủ chỗ cho cả
list; `room 18`: đủ. Dòng cuối: bốn path, kết quả mất ở khung 3 (đổi scale hoặc `Hidden`).

```python
def run(paths,room,state,frames=12,reset=None):
    out=[]
    for f in range(1,frames+1):
        if f==reset: state={}
        left=room; ran=False; miss=deferred=0; drawn=''
        for name,size in paths:
            s=state.get(name)
            if s=='size' and size>left: continue
            if s!='mesh':
                miss+=1
                if ran: deferred+=1; continue
                ran=True
            if size<=left: left-=size; state[name]='mesh'; drawn+=name
            else: state[name]='size'
        out.append((drawn,miss,deferred))
        if deferred==0 and (reset is None or f>=reset): return out
    return out
P=[('A',1),('B',6),('C',7),('D',4)]; OLD=lambda:{'C':'mesh','D':'size'}
print('room 11',run(P,11,OLD()))
print('room 18',run(P,18,OLD()))
Q=[(c,1) for c in 'ABCD']
print('same list:',len(run(Q,99,{})),'frames; results lost at frame 3:',len(run(Q,99,{},reset=3)),'frames')
```

Kết quả (máy dev, Python 3.10, 2026-12-17):

```text
room 11 [('AC', 2, 1), ('AB', 2, 1), ('ABD', 1, 0)]
room 18 [('AC', 3, 2), ('ABC', 2, 1), ('ABCD', 1, 0)]
same list: 4 frames; results lost at frame 3: 6 frames
```

`room 11` có 2 path trượt ở khung đầu mà cần 3 khung: ở khung 2, B có lưới làm C hết chỗ, và D (mục cỡ) lại vừa.
Khung đầu chỉ hoãn 1 path nên van redraw dừng sau khung 2: D hiện ở khung kế tiếp do bên ngoài xin, và tới đó `paths_deferred` = 1.

### A.12 Tính lại A.7 với `ε_q` đo ở b0 (6.1, 2026-12-18)

b0 đo `ε_q` = 0,3997 trên llvmpipe home1 (mục 10). Khối A.7 chạy lại, chỉ đổi `EPS = 0.1` thành `EPS = 0.4` (bỏ ba dòng
`factor`, không phụ thuộc `EPS`).

```python
import math
s2l=lambda c:c/12.92 if c<=0.04045 else ((c+0.055)/1.055)**2.4
def code(l):
    l=min(max(l,0.0),1.0); return 255*(l*12.92 if l<=0.0031308 else 1.055*l**(1/2.4)-0.055)
DEC=[s2l(i/255) for i in range(256)]; EPS=0.4
q=lambda l,o=0.0:max(0,min(255,math.floor(code(l)+0.5+o)))
def run(a,m,ink,bg):
    lo=mid=hi=q(s2l(bg)); ex=s2l(bg); s=s2l(ink)*a
    for _ in range(m):
        lo=q(s+(1-a)*DEC[lo],-EPS); mid=q(s+(1-a)*DEC[mid]); hi=q(s+(1-a)*DEC[hi],EPS); ex=s+(1-a)*ex
    return lo,mid,hi,round(code(ex),1)
for ink,bg in ((1.0,0.1),(0.1,1.0)):
    for a in (0.5,0.1,0.01): print('ink',ink,'bg',bg,'a',a,{m:run(a,m,ink,bg) for m in (1,2,10,100,400)})
G=range(0,256,15); A=(1/255,2/255,5/255,.05,.1,.2,.3,.5,.7,.9,1.0)
print('worst',{m:max(max(h-c,c-l) for i in G for b in G for a in A for l,c,h,_ in [run(a,m,i/255,b/255)]) for m in (1,2,3,4,8,16)})
```

Kết quả (máy dev, Python 3.10.11, 2026-12-18):

```text
ink 1.0 bg 0.1 a 0.5 {1: (188, 188, 189, 188.4), 2: (224, 225, 226, 224.9), 10: (254, 255, 255, 254.9), 100: (254, 255, 255, 255.0), 400: (254, 255, 255, 255.0)}
ink 1.0 bg 0.1 a 0.1 {1: (93, 93, 93, 92.8), 2: (123, 123, 124, 123.0), 10: (209, 212, 215, 211.5), 100: (247, 251, 255, 255.0), 400: (247, 251, 255, 255.0)}
ink 1.0 bg 0.1 a 0.01 {1: (39, 39, 39, 38.6), 2: (48, 48, 49, 48.1), 10: (89, 91, 94, 91.0), 100: (184, 212, 230, 209.0), 400: (184, 212, 246, 253.0)}
ink 0.1 bg 1.0 a 0.5 {1: (188, 188, 189, 188.4), 2: (138, 139, 140, 138.8), 10: (26, 27, 28, 27.0), 100: (25, 26, 27, 25.5), 400: (25, 26, 27, 25.5)}
ink 0.1 bg 1.0 a 0.1 {1: (243, 244, 244, 243.6), 2: (232, 233, 233, 232.6), 10: (158, 161, 164, 160.8), 100: (26, 30, 35, 25.5), 400: (26, 30, 35, 25.5)}
ink 0.1 bg 1.0 a 0.01 {1: (253, 254, 254, 253.9), 2: (251, 253, 253, 252.8), 10: (243, 245, 245, 244.1), 100: (153, 155, 204, 164.2), 400: (37, 113, 204, 46.4)}
worst {1: 1, 2: 2, 3: 3, 4: 4, 8: 8, 16: 16}
```

Lệch lớn nhất theo số lần trộn không đổi so với A.7 (1, 2, 3, 4 mã sau 1..4 lần), nên cổng 3/255 cho ≤ 2 lần trộn vẫn có bằng
chứng. Khoảng 400 lớp: trắng trên nền 0,1 là `[184, 246]` (số thực 253 ở ngoài); tối 0,1 trên trắng là `[37, 204]` (số thực 46,4
ở **trong**). Giới hạn: `ε_q` = 0,4 là số của một adapter (llvmpipe home1, một lần trộn; 256 hàng alpha: 32 hàng rất nhỏ, 32 hàng đều, 192 hàng ngẫu nhiên; 65.536 mã đích); lưới thử không phải
chứng minh cho mọi màu.
