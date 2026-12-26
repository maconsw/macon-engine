# WINDOW-STATE: khung cửa sổ lỗi không được làm hỏng các khung sau (W-2, W-4)

W-2 và W-4 là mã trong bản kiểm toán đường cửa sổ (`WINDOW-ERRORS.md`, nhánh khác). Bản sửa đặt trên nhánh của issue #202 (`FIX-202.md`).
Đường dẫn tính từ `crates/macon-engine/src/`.

## 1. Lỗi

- **W-2.** wgpu trả texture hỏng khi tạo lỗi, và engine giữ nó: texture viewport nằm lại trong pool, atlas màu nằm lại trong
  bộ vẽ chữ. `settle_frame` (`gpu/surface.rs`) chỉ thả đích trung gian `PostMultiplied` và attachment nhiều mẫu. Các khung
  sau dùng lại texture hỏng nên lỗi tiếp, dù GPU đã có chỗ.
- **W-4.** `frame_after_draw` (`gpu/frame.rs`) xét lỗi validation trước hết bộ nhớ. Texture không tạo được vì hết bộ nhớ
  làm lệnh dùng nó lỗi validation theo, nên ứng dụng nhận `GpuError(Device("GPU validation error…"))` thay vì
  `ResourceExhausted` như `docs/SDK.md` và ADR 0015 hứa.

## 2. Cách tái hiện

`gpu/window_fault_tests.rs` tiêm lỗi bằng `gpu/frame_fault.rs` vào khung đầu của một bộ vẽ mới, rồi vẽ thêm 5 khung không
tiêm gì. Mỗi ca kiểm loại kết quả của khung lỗi, byte GPU đang giữ sau khung lỗi, kết quả và ảnh của từng khung sau.

Trên mã sản phẩm cũ (`43b3039`, home1, llvmpipe) 4 test đỏ:

- viewport hỏng: 5/5 khung sau báo `GpuError` ("TextureView … is invalid"); byte đang giữ 4.194.304 trước, 4.199.104 sau;
- atlas màu hỏng: 5/5 khung sau báo `GpuError` ("BindGroup with 'color glyph atlas' label is invalid"); 4.194.304 trước,
  8.388.608 sau;
- hết bộ nhớ: khung lỗi báo `GpuError("GPU validation error…")`;
- test đơn vị của `frame_after_draw` cho cùng thứ tự.

**Bác bỏ một phần:** glyph nạp trong khung bị từ chối ở submit KHÔNG mất. Test
`glyphs_of_a_rejected_window_frame_are_drawn_later` xanh ngay trên mã cũ; giữ lại làm test chống hồi quy.

**Hết bộ nhớ thật.** Một phép dò tạm (không commit) đặt ngưỡng `memory_budget_thresholds` của instance, lấp bộ nhớ bằng
texture tới ngưỡng, vẽ một viewport 2048², trả bộ nhớ rồi vẽ tiếp 3 khung. Ở khung đầu cả hai scope đều báo lỗi.

| | Khung hết bộ nhớ | 3 khung sau khi đã trả bộ nhớ |
|---|---|---|
| Mã cũ | `GpuError("GPU validation error…")` | cả 3 báo `GpuError` |
| Mã mới | `ResourceExhausted` | cả 3 báo `Success` |

## 3. Sửa

- `settle_frame` gọi `Gpu::distrust_frame_resources` khi scope của khung báo lỗi: bỏ ô rảnh của pool, atlas màu, vị trí
  glyph, vòng timer. Khung sau tạo lại. Khung không lỗi không đi qua hàm này.
- `frame_after_draw` xét theo thứ tự: mất device, hết bộ nhớ, validation, vượt ngân sách. Thứ tự này cũng áp dụng cho lỗi
  `configure` lúc resize và lỗi trước khi lấy được texture bề mặt (`scope_failure`). Mất device vẫn đứng đầu ở cửa sổ;
  offscreen thì báo hết bộ nhớ trước.
- Test cũ `validation_beats_out_of_memory` chốt thứ tự sai, nay là `out_of_memory_beats_the_validation_error_it_causes`.

Không đổi API công khai, không thêm biến thể `Error`.

## 4. Hệ quả

- Khung vừa hết bộ nhớ vừa có lỗi validation không liên quan chỉ báo `ResourceExhausted`; thông báo validation bị bỏ, như
  offscreen.
- Khung lỗi ở mức `GpuTimings` không có mẫu thời gian GPU, và các mẫu của khung trước chưa thu cũng mất: vòng timer bị bỏ
  trước `end_attempt`. `gpu_samples_dropped` của khung lỗi đếm các mẫu này. `gpu_passes_untimed` của khung lỗi thì bằng 0,
  kể cả khi khung có pass không đo.
- Khung lỗi nào cũng bỏ mọi glyph đã nạp; khung sau nạp lại glyph nó cần.

## 5. Kết quả sau khi sửa

home1, llvmpipe, `MACON_REQUIRE_GPU=1`: 4 test của `window_fault_tests` và test đơn vị đều đạt. Gate đủ (fmt, clippy, doc,
test cả workspace trừ `offscreen_`, kiểm Python) chạy thành hai phần song song, cả hai in `GATE_ALL_OK`.

Vòng review 1 thêm: ca khung lỗi sau 2 khung tốt (viewport và submit, `GpuTimings`), kiểm số mẫu GPU (công bố + bị bỏ = đã
submit), kiểm cả hai tín hiệu lỗi của ca hết bộ nhớ, và lỗi không vào scope nào của cả lần thử. Trên mã chưa đếm mẫu bị bỏ, 2
trong 6 test đỏ (3 mẫu đã submit, 1 công bố, 0 bị bỏ); sau khi sửa cả 6 đạt, gate đủ in `GATE_ALL_OK`.

## 6. Chưa kiểm

- Cửa sổ thật. Test chạy các hàm mà `Renderer::render` gọi, trên texture đại diện cho bề mặt. Không test nào chạy chính
  `Renderer::render`; lời gọi `settle_frame` ở đó chỉ được kiểm bằng quét nguồn (`render_settles_the_frame_after_its_scopes`).
- Card thật và DX12. Mọi lượt chạy ở trên là llvmpipe (Vulkan). Trong test đã commit, texture hỏng là thật còn nhãn "hết bộ
  nhớ" là giả; phép dò dùng lỗi thật của ngưỡng cấp phát trong wgpu, không phải driver hết VRAM.
- Tài nguyên tạo lúc khởi tạo (atlas chữ một kênh, pipeline) mà hỏng thì vẫn không được tạo lại; đó là việc khác (W-6 của
  bản kiểm toán). Pipeline tạo lười: đã sửa ở #493.
