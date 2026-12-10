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
