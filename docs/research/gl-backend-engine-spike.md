# Spike: bỏ backend GL và bỏ khoá `lock_gpu` trong engine thật (kiểm giả thuyết QA)

Nhánh `e4-7-backends-spike` (từ main 58eea02), KHÔNG PR. Thay đổi chỉ để đo: `offscreen.rs`/`render.rs` dùng
`InstanceDescriptor::new_without_display_handle_from_env()` (đọc `WGPU_BACKEND`), `lock_gpu()` tắt được bằng
`MACON_SPIKE_NOLOCK=1`. Kịch bản: `spikes/backends/run.sh`. Máy: RTX 5060 + WARP, Windows 11, phiên làm việc
có thể là RDP, có tải nền từ session khác. MỘT máy, MỘT driver.

## Phương pháp
Mỗi lượt = chạy lần lượt 14 binary test GPU (budget, budget_final, budget_peak, budget_slots, budget_total,
hardening_repro, hardening_repro2, lifecycle, limits, offscreen, qa_p5_budget, resource_snapshot,
viewport_text, headless) với luồng test mặc định (song song trong tiến trình), `MACON_REQUIRE_GPU=1`, timeout
300 s/binary. 4 worker song song × 5 lượt = 20 lượt mỗi cấu hình. LƯU Ý: do lỗi thao tác, chuỗi đo được
khởi chạy HAI lần cùng lúc nên thực tế 8 worker song song mỗi cấu hình (tải nặng gấp đôi; 560 lần chạy
binary/cấu hình, 40 lượt). "Thất bại" = mã thoát khác 0 (Windows: crash/treo bị giết thành 127; không phân biệt
treo với crash trong số này).

| Cấu hình | WGPU_BACKEND | khoá | lần chạy binary | thất bại |
|---|---|---|---|---|
| A baseline | mặc định (Vulkan+DX12+GL) | bật | 560 | **0** |
| B | mặc định (có GL) | TẮT | 560 | **37** (offscreen 36, budget_final 1) |
| C | vulkan,dx12 (không GL) | TẮT | 556 | **1** (hardening_repro, mã 125, stderr rỗng) |

- B: tắt khoá mà còn GL → binary `offscreen` (nhiều test tạo device song song) hỏng 36 trên ~40 lần; chạy lại tay 3
  lần: 3/3 hỏng (một lần treo >60 s, hai lần dừng giữa chừng). Xác nhận giả thuyết QA trong engine thật.
- C: bỏ GL thì `offscreen` 0 hỏng trong 40 lần (so với 36/40 ở B). 1 thất bại duy nhất mã 125 (là mã lỗi của
  chính `timeout`, không phải của test), stderr rỗng, chạy lại `hardening_repro` 6 lần: 6/6 OK. Không giải thích
  được; ghi là sự kiện chưa rõ, KHÔNG gán cho engine hay cho backend.
- Cần cẩn trọng: một máy; 8 worker chồng nhau; chưa đo trên Linux/lavapipe; mẫu 40 lượt. Số này KHÔNG chứng
  minh "an toàn bỏ khoá".

## Chi phí/rủi ro của việc bỏ GL
Máy chỉ có GL (Linux cũ, VM không có Vulkan, một số RDP/bộ điều khiển ảo, driver cũ) sẽ không còn adapter →
`Error::NoAdapter`. Trên máy này chưa kiểm vì nó có Vulkan/DX12.

## Đề xuất cấu hình (cần quyết định của người dùng/ADR)
1. Mặc định `Backends::PRIMARY` (Vulkan|DX12|Metal), KHÔNG GL: loại tổ hợp "GL + backend khác trong một
   Instance" là nguồn treo theo QA.
2. Fallback GL chỉ khi `request_adapter` trên PRIMARY thất bại: tạo Instance thứ hai chỉ GL, tuần tự (không
   chung Instance với PRIMARY). Trong trường hợp GL, GIỮ `lock_gpu` (QA: GL đơn vẫn crash 1/8 ở 17 luồng).
   Tức khoá chỉ cần khi `adapter.get_info().backend == Gl`.
3. Cho phép ghi đè bằng biến môi trường (`WGPU_BACKEND`, đã có sẵn nếu dùng `_from_env`) cho CI/người dùng.
4. Chưa bỏ `lock_gpu` mặc định: cần bằng chứng thứ hai (CI lavapipe = Vulkan, bỏ `--test-threads=1`/khoá;
   qc-tools phối hợp: nhánh này có công tắc `MACON_SPIKE_NOLOCK=1` để chạy job thử mà không sửa mã).
