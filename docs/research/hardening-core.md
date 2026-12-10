# Core hardening review (nhánh `hardening-core`)

Mỗi mục: kết luận PASS/FAIL, bằng chứng, log test đỏ (mã cũ) và xanh (sau sửa). Chỉ sửa lỗi có bằng chứng.

## H1 — Phục hồi Surface Lost/Outdated trong chế độ OnDemand: **FAIL (đã sửa)**
**Lỗi:** `Renderer::render` khi `get_current_texture` trả `Lost`/`Outdated` chỉ `configure` lại rồi `return false` (không yêu cầu vẽ lại). Ở `RedrawMode::OnDemand` không ai yêu cầu khung tiếp theo, nên màn hình giữ nguyên (đen/cũ) tới sự kiện sau. `Timeout` cũng bị bỏ khung như vậy.
**Sửa:** `recovery_after(result, failures_before)`: `Lost/Outdated` → cấu hình lại **và** vẽ lại; `Timeout` → vẽ lại; `Occluded/Validation` → bỏ khung, không vẽ lại (tránh vòng lặp quay; cửa sổ hiện lại phát sự kiện vẽ); tối đa `MAX_FRAME_RETRIES = 3` lần liên tiếp (bề mặt hỏng hẳn không quay vô tận, vẫn cấu hình lại).
**Test hồi quy** (render.rs: 3 test; platform.rs: `dropped_frame_after_surface_loss_is_redrawn_in_on_demand_mode` chứng minh qua `LoopState` ở OnDemand).
**Giới hạn:** logic chứng minh bằng test thuần; mất bề mặt thật (đổi GPU/sleep-resume) vẫn chưa kích hoạt được trên máy.

Log ĐỎ (mã cũ, hành vi cũ giữ nguyên trong `recovery_after`):
```
Compiling thiserror v2.0.21
   Compiling thiserror-impl v2.0.21
test render::tests::recovery_gives_up_after_consecutive_failures ... FAILED
test platform::tests::dropped_frame_after_surface_loss_is_redrawn_in_on_demand_mode ... FAILED
test render::tests::timeout_retries_but_occluded_and_validation_do_not_spin ... FAILED
test render::tests::lost_and_outdated_request_a_redraw_after_reconfigure ... FAILED
thread 'render::tests::recovery_gives_up_after_consecutive_failures' (28564) panicked at crates\macon-engine\src\render.rs:757:9:
thread 'platform::tests::dropped_frame_after_surface_loss_is_redrawn_in_on_demand_mode' (9492) panicked at crates\macon-engine\src\platform.rs:656:9:
thread 'render::tests::timeout_retries_but_occluded_and_validation_do_not_spin' (26268) panicked at crates\macon-engine\src\render.rs:748:9:
thread 'render::tests::lost_and_outdated_request_a_redraw_after_reconfigure' (7212) panicked at crates\macon-engine\src\render.rs:738:13:
test result: FAILED. 0 passed; 4 failed; 0 ignored; 0 measured; 58 filtered out; finished in 0.00s
error: test failed, to rerun pass `-p macon-engine --lib`
```
Log XANH (sau sửa):
```
test platform::tests::dropped_frame_after_surface_loss_is_redrawn_in_on_demand_mode ... ok
test render::tests::lost_and_outdated_request_a_redraw_after_reconfigure ... ok
test render::tests::recovery_gives_up_after_consecutive_failures ... ok
test render::tests::occluded_is_dropped_and_timeout_is_retried ... ok
test render::tests::timeout_retries_but_occluded_and_validation_do_not_spin ... ok
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 57 filtered out; finished in 0.00s
```

## H2 — Hợp đồng Context vs Platform

Bằng chứng: `Runner::dispatch` vẽ+present ở MỌI sự kiện có `draw/clear`, trái với tài liệu ("chỉ trong
RedrawRequested"). App vẽ ở mỗi sự kiện chuột/phím → 100 sự kiện = 100 present, 0 `RedrawRequested`.
Sửa: hàm thuần `settle`; lệnh vẽ ngoài RedrawRequested không present mà đặt `redraw=true`.

Log ĐỎ (code cũ, test mới):
```
test platform::tests::drawing_commands_are_only_rendered_during_redraw_requested ... FAILED
test platform::tests::drawing_outside_redraw_requested_is_not_swallowed_but_scheduled ... FAILED
test platform::tests::input_events_never_present_a_frame_by_themselves ... FAILED
assertion `left == right` failed: frames=0 renders=100
test result: FAILED. 12 passed; 3 failed
```
Log XANH (sau sửa): `test result: ok. 15 passed; 0 failed`.
Chưa kiểm thủ công trên cửa sổ thật.

## H3 — Kiểm tra kích thước / scale / cỡ chữ

Hai lỗi có bằng chứng (chạy trên WARP):

**H3a — đích offscreen không kiểm tra.** `render(size=100000x10)`, `1e9x1e9`, scale NaN/inf/0/âm,
size NaN/inf → wgpu `Validation Error` panic (ĐỎ: 3 test fail, `wgpu error: Validation Error` ở
`wgpu-core device/resource.rs:2265`). Sửa: `checked_target_size` (hữu hạn, dương, ≤
`max_texture_dimension_2d`) + kiểm `max_buffer_size` cho buffer đọc về. XANH: `limits` 3/3, renderer
vẫn dùng được sau khi từ chối.

**H3b — cỡ chữ độc hại** (`TextStyle.size`), mỗi giá trị chạy riêng với timeout 40–60 s:
| size | code cũ | sau sửa |
|---|---|---|
| NaN | Err "glyph atlas too small" (sai nguyên nhân) | Ok, không vẽ chữ |
| -5 | TREO (> 40 s, bị timeout) | Ok, không vẽ chữ |
| 0 | panic `cosmic-text buffer.rs:384` | Ok |
| 1e9 | panic `cosmic-text glyph_cache.rs:100` | Ok, chặn ở 512 px vật lý |
| inf, 1e-9 | Ok | Ok |
Sửa: `TextSystem::shape` trả `None` cho cỡ không hữu hạn/≤0 (không dàn, không vẽ), chặn
`MAX_FONT_PX = 512`; `max_width` NaN/âm bị bỏ.

Không đổi: viewport rect NaN/inf đã bị `viewport_placement` từ chối (test có sẵn + `as u32` bão hoà).
Chưa kiểm: đường cửa sổ với surface > giới hạn texture (không có bằng chứng, chưa sửa).

## H4 — Chữ trong viewport / viewport lồng nhau

Bằng chứng: `OffscreenRenderer::render` chỉ tìm `Text` ở tầng trên cùng; chữ trong viewport (một hoặc
hai tầng) khi thiếu `TextSystem` bị bỏ qua im lặng và trả `Ok`.
ĐỎ (code cũ): `text_inside_viewport_without_text_system_is_an_error` và
`text_inside_nested_viewport_without_text_system_is_an_error` FAILED (`Ok(())`).
XANH: `DisplayList::has_text` đệ quy → `Error::Font`; 3/3 `viewport_text`.
PASS không cần sửa: chữ trong viewport CÓ hiện khi có `TextSystem` (>20 pixel sáng trong vùng viewport,
nền ngoài viewport nguyên vẹn) — test `text_inside_viewport_is_drawn_with_a_text_system` xanh trên code cũ.
Viewport lồng nhau vẫn chỉ vẽ một tầng (ADR/giới hạn đã ghi), chữ ở tầng thứ hai không được vẽ.
Đường cửa sổ: `Context` luôn có `TextSystem` nên không có trường hợp thiếu.

## H8 — Vòng đời tài nguyên GPU (bộ đếm)

Thêm `ResourceStats` (qua `OffscreenRenderer::resource_stats`): số mục cache glyph, texture viewport
đang giữ / đã tạo, buffer instance đã tạo. Đo trên WARP, build debug.

| Kịch bản | Số đo |
|---|---|
| Cảnh viewport tĩnh, 100 khung | texture viewport giữ 1, tạo 1 (tái dùng 99/100); buffer instance tạo 300 (3/khung) |
| Viewport đổi cỡ mỗi khung, 100 khung | giữ 1 (không tích luỹ); tạo 100 (1/khung — chi phí đổi cỡ, không rò) |
| 5000 text khoảng trắng, mỗi cái một cỡ chữ khác nhau | TRƯỚC: cache glyph = 5000 mục, không bao giờ giảm. SAU: 0 mục ở khung kế tiếp (ngưỡng 4096) |

Lỗi có bằng chứng: **cache glyph (HashMap) phình vô hạn** vì glyph rỗng cũng được nhớ và atlas không
bao giờ "đầy" nên không bao giờ được xoá (cỡ chữ đổi liên tục, vd. animation phóng to chữ). ĐỎ:
`glyph_cache_stays_bounded_with_ever_changing_font_sizes` FAILED (`glyph_cache_entries: 5000`).
Sửa: `reset_if_overflowed` cũng xoá khi vượt `MAX_CACHE_ENTRIES = 4096` → XANH 3/3.

PASS không cần sửa: pool viewport không rò khi đổi cỡ liên tục; texture tái dùng khi cỡ không đổi.
Không sửa (chỉ báo số): buffer instance tạo mới 3/khung/lớp (churn cấp phát, không rò; tái dùng buffer
là tối ưu, chưa có bằng chứng ảnh hưởng nên không làm).
Chưa đo: bộ nhớ GPU thật (wgpu 31 không có generate_report; số liệu là bộ đếm của chính engine), đường
cửa sổ qua nhiều lần resize/mất surface.

## Bổ sung theo QA (c7, c8, d2) và GPU timestamp

- **c8 (99761c2)** gốc chữ 3e9 dp tràn i32 (`attempt to add with overflow`, text_render.rs:182 sau
  khi sửa dòng cũ). ĐỎ: `huge_text_origin_does_not_overflow` panic. Sửa: gốc không hữu hạn → bỏ chữ;
  còn lại chặn ±1e9 px. XANH 5/5 `limits`.
- **c7 (4ae855e)** 4.194.305 hình trong một list vượt `max_buffer_size` (256 MiB, 64 byte/hình): ĐỎ
  `wgpu error: Validation Error`. Sửa: instance chia nhiều buffer ≤ `max_buffer_size`, mỗi batch vẽ
  theo đoạn (`split_range`, có unit test); cùng `draw_layer` nên áp dụng cả đường cửa sổ. XANH: test mất
  ~34 s trên WARP (debug) vì dựng 268 MB instance — chậm có chủ ý, là cách duy nhất chạm giới hạn thật.
- **d2 (e500ea6)** viewport rỗng/quá lớn bị bỏ qua: CHỌN giữ hành vi (bỏ qua, phần còn lại vẫn vẽ) và
  ghi doc ở `ViewportPrimitive`, kèm test ghim hành vi. Lý do: đường cửa sổ không có kênh trả lỗi theo
  khung; một viewport hỏng không nên làm mất cả UI.
- **GPU timestamp**: `OffscreenRenderer::set_gpu_timing/take_gpu_time_ns`, mặc định TẮT, chỉ có khi
  adapter hỗ trợ `TIMESTAMP_QUERY` (không cần Cargo feature; không đổi API vẽ). Đo thời gian render
  pass của từng lớp (chờ GPU đồng bộ → chỉ benchmark), cộng dồn. Số đo `benchmark` (release):
  | Adapter | Tổng/khung (render+đọc về) 100%→200% | GPU render pass 100%→200% |
  |---|---|---|
  | RTX 5060 | 3.2 → 6.3 ms | 0.015 → 0.038 ms |
  | WARP | 40 → 97 ms | 23 → 75 ms |
  Lưu ý: GPU time chỉ gồm render pass, không gồm copy về CPU; với RTX phần lớn 3–6 ms là đọc về +
  chờ + CPU, không phải vẽ. Không phải số FPS của cửa sổ thật.

## Sau QA vòng 2

- **Kẹp cỡ chữ không nhất quán**: `MAX_FONT_PX=512` kẹp theo pixel vật lý nên `measure("Hello", 600dp)` =
  1179x750 (cao theo cỡ gốc) trong khi vẽ chỉ 512 px, và glyph "W" 300dp ở scale 2 nhỏ hơn thiết kế (tỉ
  lệ 2,87 thay vì 4). ĐỎ: `oversized_font_is_clamped_consistently_in_dp` — `left 1179.25x750` vs `right
  1179.25x640`. Sửa: kẹp theo dp (`MAX_FONT_DP = 256`, public, ghi ở doc `TextStyle.size`) TRƯỚC khi nhân
  scale, `measure` dùng cùng cỡ đã kẹp. XANH: scale 2 = 2× scale 1 (±0.1) và measure(600) = measure(256).
- **`ResourceStats` trong mod private**: kiểu đã được re-export `macon_engine::ResourceStats` (lib.rs) từ
  commit H8 (6a67e8c+); QA kiểm bản d44c17d vẫn thấy được vì re-export có từ trước, nên chọn GIỮ API công
  khai (cần cho test ngoài crate đo vòng đời) và thêm kiểm tra biên dịch bằng cách gọi tên kiểu từ test
  tích hợp. Không có bước đỏ (không có lỗi biên dịch trước đó); nếu QA thấy lỗi cụ thể xin gửi lại.
