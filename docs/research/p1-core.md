# P1/P3 Core Hardening (checklist mới)

Nhánh `p1-core` (từ `hardening-core`). Mỗi mục: bằng chứng → test đỏ → sửa → xanh. Đo trên Windows,
WARP/RTX 5060, debug. Chưa chạy trên Linux/lavapipe.

## P1.1 Surface

Kiểm Lost/Outdated/Timeout/Validation/Occluded ở cả OnDemand và Continuous bằng mô phỏng `LoopState`
với nguồn lỗi liên tục (dùng chính `recovery_after`).

- OnDemand: PASS không cần sửa (H1): dừng sau `MAX_FRAME_RETRIES`.
- **Continuous: vòng retry vô hạn.** `MAX_FRAME_RETRIES` chỉ giới hạn yêu cầu vẽ lại do renderer; chế độ
  Continuous tự yêu cầu khung mới ở mọi sự kiện nên bề mặt luôn lỗi bị vẽ lại mãi (quay CPU, vì
  Lost/Outdated/Timeout trả về ngay không chờ vsync). ĐỎ: `a_permanently_failing_surface_never_causes_an_endless_retry_loop`
  → `Continuous/Lost: 1000 khung liên tiếp trên bề mặt luôn lỗi (giới hạn 4)`.
  Sửa: `LoopState.surface_stalled` (đặt từ `Renderer::surface_stalled()` = lỗi liên tiếp ≥ giới hạn) làm
  Continuous ngừng tự vẽ; sự kiện bên ngoài (resize/input) vẫn gây khung mới, thành công thì tự chạy lại.
- Minimize/restore/resize: PASS có sẵn (`needs_configure`, chuỗi minimize/khôi phục/resize, size 0 không
  vẽ, Continuous tạm dừng khi Occluded và đá lại khi hiện).
- BLOCKED (chỉ kiểm tay được): sleep/resume, đổi màn hình/đổi GPU, mất surface thật, Occluded thật.

## P1.3 Ngân sách tài nguyên

Thêm `ResourceBudget { max_gpu_bytes, max_cpu_bytes }` (mặc định 1 GiB mỗi loại: dưới nửa bộ nhớ GPU dùng
chung của máy tối thiểu 2 GiB, vẫn chứa cảnh 4,2 triệu hình 268 MB và ảnh 8000x8000; KHÔNG phải số đo trên
máy tham chiếu) và `OffscreenRenderer::set_budget` (cấu hình tối thiểu; đường cửa sổ dùng mặc định).
Ngân sách TỔNG gồm: đích + buffer đọc về + ảnh trả về + atlas 4 MiB + texture viewport + instance
(instance tính cả CPU lẫn GPU). Mọi phép nhân kích thước dùng `checked_mul/checked_add`. Vượt → `Error::Budget`
(biến thể mới của `Error`). Đường cửa sổ không có kênh lỗi: phần vượt bị bỏ và đếm trong `Diagnostics`; instance
vượt ngân sách bị chặn NGAY khi dựng (CPU không phình trước khi kiểm).
ĐỎ: API chưa tồn tại trước thay đổi (test không biên dịch); không có test hành vi cũ nào đỏ vì chưa có khái
niệm ngân sách — nêu rõ đây là bổ sung, không phải sửa lỗi có sẵn. XANH: `budget` 4 test ngân sách
(đích, CPU, instance, viewport) + phục hồi sau lỗi.
Tăng bộ nhớ qua 5000 khung (text + viewport đổi cỡ, WARP, debug): glyph cache 10, texture viewport 1 ở mọi
mẫu từ khung 500 đến 5000; byte GPU giữ dao động 4.195.904–4.197.024 theo chu kỳ cỡ viewport, KHÔNG tăng;
RAM tiến trình 251 MiB ở khung 1000 và 251 MiB ở khung 5000.

## P1.4 Cache glyph / font

- **Cache glyph trong một khung**: trước đây chỉ dọn ở đầu khung sau. ĐỎ (code hardening-core): 6000 cỡ chữ
  khác nhau trong MỘT khung → `glyph_cache_entries = 6000`, render trả `Ok` (không giới hạn, không báo).
  Sửa: ở mức đầy giữa khung, glyph mới bị bỏ, đếm vào `Diagnostics.glyphs_dropped`, khung kế tiếp xoá cache
  và render báo lỗi (không thành công giả). XANH: cache ≤ 4096, `glyphs_dropped = 3808`, kết quả `Err`.
- **Không mất glyph âm thầm**: mọi đường bỏ glyph (atlas đầy, cache đầy, vượt ngân sách) cộng vào
  `Diagnostics.glyphs_dropped`; offscreen trả lỗi.
- **SwashCache**: engine dùng `get_image_uncached` nên SwashCache không giữ ảnh. **Cache của cosmic-text**:
  `ShapeRunCache` không tự dọn (chỉ `trim` thủ công), nhưng đo 40.000 chuỗi khác nhau (`measure`, Shaping::Advanced)
  RAM không đổi (11 → 11 MiB): PASS, không sửa. Test giữ ở 10.000 chuỗi (< +32 MiB).
- Atlas overflow + recovery: PASS có sẵn (S6) + test mới ở trên; Unicode tiếng Việt NFC/NFD: PASS (cùng ảnh, 0
  glyph bị bỏ).

## P3.8 (tối thiểu)

- Vẽ ngoài `RedrawRequested` sau H2: kiểm lại, PASS (3 test `settle` + `input_events_never_present_a_frame_by_themselves`).
- Chuẩn hoá lỗi: `Error` có thêm `Budget`; mọi đường lỗi kích thước/ngân sách/font trả `Error` rõ ràng.
- Diagnostics: một struct đếm đơn giản (`Diagnostics`, trong `ResourceStats`). Chưa lộ ra `Context` (cửa sổ).
- Rustdoc ghi giới hạn nested viewport và các primitive chưa hỗ trợ (module `display_list`).

## Sau QA vòng 2 trên p1-core

1. **`glyphs_dropped` đếm đôi.** QA: 3808 thay vì 1904. Nguyên nhân: đường offscreen vẽ lại sau overflow nên đếm cả lần vẽ
   đầu (bị bỏ) lẫn lần vẽ lại. ĐỎ: `glyph_cache_is_capped...` `left: 3808 right: 1904`. Sửa: khôi phục bộ đếm về trước lần vẽ đầu
   khi vẽ lại (`restore_diagnostics`). XANH. Đường cửa sổ: mỗi khung đã present được đếm riêng (khung thử lại cũng thiếu
   glyph thật), không rollback.
2. **Emoji màu mất im lặng.** ĐỎ: `color_glyphs_are_never_lost_silently` → `emoji: 0 pixel sáng, glyphs_dropped: 0`. Sửa:
   `rasterize` trả `Raster::{Mask, Empty, Unsupported}`; glyph màu được đếm mỗi lần gặp trong
   `Diagnostics.glyphs_unsupported` và ghi rõ ở rustdoc (`TextSystem`, `display_list`). XANH: `glyphs_unsupported: 3` cho 3
   emoji; vẫn không vẽ emoji màu (không phải mục tiêu). Render vẫn `Ok` (một emoji không nên làm hỏng cả ảnh).
3. **100.000 glyph khác nhau chậm.** Đo RELEASE (RTX 5060, `render` offscreen, mỗi primitive một cỡ chữ khác nhau):
   trước: 2000 prim = 0,32 s (0,16 ms/prim); 8000 = 2,16 s; 20000 = 6,72 s (0,34 ms/prim, có vẽ lại) → ngoại suy 100k ≈ 34 s
   (debug 490 s theo QA). Số đo chứng minh công việc phí: sau khi cache đầy (4096), mọi primitive vẫn bị dàn chữ để rồi bỏ.
   Sửa: cache đầy → bỏ nguyên primitive chữ không dàn, đếm `Diagnostics.texts_skipped`. SAU (release): 8000 = 0,96 s, 20000 = 0,95 s,
   100000 = 0,96 s (phẳng). Đổi hành vi: khi cache đầy, primitive chữ sau đó bị bỏ kể cả khi toàn glyph đã có trong cache (khung đó
   vốn đã thiếu glyph và được vẽ lại ở khung sau). Tổng `glyphs_dropped + texts_skipped` = đúng số vượt trần (1904 trong test).

4. **b1: 48 viewport 8192² (12 GiB) trên GPU 8 GB.** Ngân sách mặc định (1 GiB) chặn; nhưng ngân sách KHÔNG biết VRAM thật,
   nên đã ghi rõ trong rustdoc `ResourceBudget`. Thêm error scope (Validation + OutOfMemory) quanh `OffscreenRenderer::render`.
   ĐỎ (ngân sách đặt rất lớn, RTX 5060): `wgpu error: Out of Memory` panic. XANH: `Err(Budget("GPU out of memory: Out of Memory"))`,
   không panic. Phát hiện thêm khi viết test: sau lỗi, texture viewport rảnh của khung trước vẫn bị tính vào ngân sách (12 GiB
   "held") nên khung kế tiếp bị từ chối vô lý → nay trả texture rảnh (`release_idle`) trước khi kiểm ngân sách. XANH: sau OOM render nhỏ OK.
   Chưa làm: lớp bắt OOM cho đường cửa sổ (không có kênh lỗi; ghi trong rustdoc). Nếu adapter đủ bộ nhớ cho cả cảnh thì test coi render
   thành công là đạt.

Ghi chú hành vi (từ fail-fast): cảnh toàn khoảng trắng với hàng nghìn cỡ chữ khác nhau nay cũng làm cache đầy → các primitive chữ sau đó bị bỏ và render báo lỗi (trước đó Ok). Đã sửa test H8 `glyph_cache_stays_bounded...` chỉ còn kiểm cache bị chặn/xoá.

Ghi chú: giới hạn cache 4096 (`MAX_CACHE_ENTRIES`), việc bỏ text khi cache đầy và nghĩa vụ đọc `Diagnostics` nay nằm trong rustdoc công khai của `TextPrimitive`/`DisplayList`. Test H8 `glyph_cache_stays_bounded...` đã được nới (không còn đòi render Ok) vì hành vi fail-fast.

## P3.9 Modular features — đánh giá có số đo: KHÔNG làm (PASS "không làm")

Máy: Windows 11, Ryzen 7 5700X, RTX 5060; `--release`; một máy, một lần đo (thời gian build dao động).

**(a) Feature flags**
- Cây phụ thuộc thường (`cargo tree -e normal`): 124 crate duy nhất cho `macon-engine`.
  - `png`: 8 crate chỉ phục vụ nó (png, fdeflate, flate2, miniz_oxide x2, crc32fast, adler2, simd-adler32). Build sạch riêng `png`:
    7,4 s (~7% của ~100 s build sạch toàn cây, ước lượng cộng dồn png 7,4 + cosmic-text 40,7 + phần còn lại 51,5).
  - Kích thước binary: gỡ `png` + `Image::write_png` rồi build lại `examples/rects` (không dùng PNG): **9.965.056 byte
    trước và sau, giống hệt** — linker đã loại phần không dùng. Lợi ích binary = 0.
  - `cosmic-text`: 26 crate riêng, 40,7 s build sạch (~40%). NHƯNG text không tách được: `Primitive::Text`, `TextStyle`,
    `Context::measure_text`, `Renderer`, atlas đều dùng nó; làm feature `text` buộc cfg lan khắp display list/renderer/platform và
    chia đôi API — trái "không overengineering", và engine UI không có chữ thì vô nghĩa.
- Kết luận: feature `png` chỉ tiết kiệm ~7 s build sạch, 0 byte binary, đổi lại thêm feature cho `Image::write_png`, test
  (cần `png` để đọc golden) và ví dụ. Không đáng; `text` không khả thi. Không thêm feature nào.
- Viewport/Diagnostics: viewport chỉ là một primitive + pipeline blit nhỏ; Diagnostics là vài số nguyên (không cấp phát). Không có gì để tắt.

**(b) Khởi tạo lười**
- Đo (3 lần, release): `OffscreenRenderer::new` (thiết bị + pipeline rect/text/viewport + atlas 4 MiB) = 430–580 ms, RAM 8 → 150–191 MiB
  (phần lớn là driver/thiết bị, không phải của ta). `TextSystem::new` = 15–20 ms (136 ms lần đầu nguội), RAM +0–1 MiB.
- Pool viewport ĐÃ lười ở phần đắt: 0 texture cho tới khi có viewport (`viewport_textures: 0` sau khi tạo renderer). Chỉ pipeline + sampler
  (nhỏ) tạo sẵn. Diagnostics không cấp phát. Atlas 4 MiB tạo sẵn (đúng `gpu_bytes_held = 4194304`).
- Làm lười `TextSystem` tiết kiệm ≤ 20 ms khởi động cho ứng dụng không có chữ (không tồn tại với UI); làm lười atlas tiết kiệm 4 MiB VRAM. Không đo được lợi ích đáng
  kể so với 430–580 ms tạo thiết bị. Không làm.

**(c)** Lợi ích không đo được → PASS "không làm". Engine vẫn độc lập Widget/State/Layout/Components; không thêm module/crate nào.

## Vòng 5 — ngân sách tổng qua nhiều lớp, cắt trước khi cấp phát

Kiểm tra (đọc code + test): ngân sách trước đây chỉ kiểm TỪNG giai đoạn:
- `room` của instance tính MỘT lần ở đầu lớp → texture viewport tạo sau đó (kể cả giữa lớp) không bị tính cho rect/glyph dựng tiếp;
  viewport mới không tính instance đã dựng; lớp trong (viewport) không biết lớp ngoài còn giữ bản sao CPU của instance.
- Glyph: `queue_text` dàn + ghi instance TOÀN BỘ rồi mới `truncate` → cấp phát trước, cắt sau.
- Đã đúng: đích + buffer đọc về + ảnh trả về được kiểm TRƯỚC khi tạo texture; viewport texture kiểm trước `acquire`; rect kiểm trước khi ghi.

ĐỎ (code cũ), `tests/budget_total.rs` + `tests/budget_peak.rs`:
- `rects_plus_viewport_textures_over_total_gpu_budget_is_an_error`: 140.000 rect (8,5 MiB, vừa riêng) + 2 viewport ~8 MiB, ngân sách GPU 20 MiB → trả `Ok` (phải `Err(Budget)`).
- `outer_layer_instances_count_while_a_nested_viewport_builds_its_own`: ngoài + trong mỗi lớp 100.000 rect (6,1 MiB), ngân sách CPU 10 MiB → `Ok` (phải `Err`).
- `a_million_glyphs_over_a_small_budget_never_allocate_past_it` (1.000.000 glyph, ngân sách CPU 8 MiB / GPU 16 MiB, RAM ĐỈNH đo bằng PeakWorkingSet64 trong tiến trình riêng): **+248 MiB**.
XANH (sau sửa): cả ba pass; RAM đỉnh **+34 MiB** (nền gồm dàn chữ phần được phép ~130k glyph); `total_just_under_budget_is_ok` xác nhận tổng sát ngân sách vẫn `Ok`.

Sửa (một commit vì hai phần dùng chung hàm): `headroom(used_here)` tính lại mỗi lần, trừ đích/readback, atlas, texture viewport hiện có, instance của các lớp ngoài (`pending_instance`) và của lớp này; viewport mới kiểm TỔNG (texture mới + mọi thứ trên); `queue_text` nhận `max_bytes`, cắt chuỗi ở ranh giới ký tự TRƯỚC khi dàn và chặn ghi instance vượt ngân sách (không cấp phát rồi mới cắt). Phần bị cắt vẫn đếm vào `glyphs_dropped`/`over_budget`.

Phạm vi: toàn bộ chặn bằng `Error::Budget` chỉ ở ĐƯỜNG OFFSCREEN (`OffscreenRenderer::render` kiểm đích + so `over_budget`). Đường CỬA SỔ dùng cùng `draw_layer` nên cũng cắt/bỏ trước khi cấp phát, nhưng chỉ đếm vào `Diagnostics`, không báo lỗi; ngân sách mặc định của nó là 1 GiB (không cấu hình được) và `reserved_*` = 0 (chưa tính surface texture). Chưa đo RAM đỉnh ở đường cửa sổ.

## Sửa cuối ngân sách (PR #17, base cd8fd18)

**P1.1 — blit của viewport (4ac711e).** `fits()` khi vẽ viewport không tính 64 B instance blit (ghi vào `blit_bytes` SAU khi vẽ
viewport con) và không kiểm CPU. Sửa: kiểm cả GPU lẫn CPU với blit, và trong lúc vẽ lớp con, `pending_instance` giữ cả instance đã
dựng lẫn chỗ đã dành cho blit (lớp con không thể dùng 64 B đó).
ĐỎ (`tests/budget_final.rs`, đích 8x8 + viewport 16x16, số byte tính tay: GPU = 256+2048+4.194.304+1024+64 = 4.197.696, CPU = 256+64):
`viewport_blit_instance_gpu_budget_minus_one_byte_is_an_error` → `Ok(())` (phải Err(Budget)); `viewport_blit_instance_cpu_only_overflow_is_an_error`
→ `Ok(())`. XANH: cả bốn (đúng ngân sách GPU: Ok; −1 byte: Err; đúng CPU: Ok; CPU thiếu 1 byte với GPU rộng: Err).

**P1.2 — chỉ số slot viewport (commit kế).** `release_idle()` dùng `Vec::retain` dồn mục, làm lệch chỉ số slot đã lưu trong `viewport_slots`
của khung đang vẽ. Tái hiện: pool có texture rảnh 20x20 ở chỉ số 0; khung có viewport đỏ (mới, chỉ số 1) rồi viewport xanh buộc giải phóng texture
rảnh → mục đỏ dồn về chỉ số 0, slot đã lưu =1 trỏ nhầm texture xanh. ĐỎ: `viewport_slots_stay_valid_when_the_pool_evicts_idle_textures_mid_frame`
→ `khung 0: viewport đỏ vẽ sai texture, left [0,0,255] right [255,0,0]` (vẽ NHẦM texture, không panic). Sửa: `Vec<Option<Entry>>`; `release_idle` để chỗ trống
(chỉ số không đổi), `acquire` dùng lại chỗ trống, chỉ `end_frame` mới dồn. XANH: 9 khung đổi cỡ, ép giải phóng giữa khung bằng `ResourceBudget`, đúng màu từng viewport.
Quan sát (không sửa): kiểm ngân sách khi viewport TÁI DÙNG texture rảnh cùng cỡ vẫn cộng thêm cỡ đó (tính hai lần) nên ngân sách sát có thể làm pool tạo lại
texture mỗi khung — chỉ phí hiệu năng khi ngân sách rất chặt, không sai kết quả.

**P2 — tài liệu.** Rustdoc `ResourceBudget`: ngân sách là ước tính tài nguyên Engine quản lý, không phải giới hạn tuyệt đối RAM/VRAM tiến trình; đường cửa sổ chưa tính
texture surface và không cấu hình được.
