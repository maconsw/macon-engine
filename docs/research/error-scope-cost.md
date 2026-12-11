# Chi phí error scope đồng bộ mỗi khung (review PR #76, P2-f)

Câu hỏi: `with_frame_scopes` (push Validation + push OutOfMemory, chạy khung, `pop()` hai lần bằng `pollster::block_on`) có làm mất ngân sách 120–144 FPS (6.9–8.3 ms/khung) không?

## Phương pháp
- Spike độc lập `spikes/scope-cost` (wgpu 31 thuần, không dùng mã engine), `cargo run --release [-- --software]`.
- Mỗi khung: tạo encoder, N render pass clear 1280×720 Bgra8UnormSrgb, `queue.submit`. So sánh "không scope" với "2 scope + 2 pop đồng bộ", xen kẽ 3 vòng × 1500 khung mỗi tải (4500 mẫu mỗi nhánh), 1 / 20 / 200 pass mỗi khung.
- **Giới hạn:** offscreen, không có cửa sổ present thật (không có present/vsync trong số đo); một máy, **không phải máy chuẩn**: NVIDIA RTX 5060 (Vulkan/DX12 mặc định) và WARP (Microsoft Basic Render Driver). Chưa đo qua cửa sổ thật.

## Kết quả (ms/khung, thời gian CPU phía host)
| Adapter | pass/khung | không scope mean / p99 | 2 scope mean / p99 | chênh mean |
|---|---|---|---|---|
| RTX 5060 | 1 | 0.0377 / 0.0634 | 0.0367 / 0.0620 | −0.0010 |
| RTX 5060 | 20 | 0.1735 / 0.2501 | 0.1625 / 0.2536 | −0.0111 |
| RTX 5060 | 200 | 1.3825 / 2.1111 | 1.3908 / 2.1498 | +0.0083 |
| WARP | 1 | 0.1524 / 0.4050 | 0.1291 / 0.2639 | −0.0234 |
| WARP | 20 | 1.3237 / 2.2541 | 1.2196 / 2.0226 | −0.1042 |
| WARP | 200 | 12.5556 / 25.7776 | 11.0021 / 24.9300 | −1.5535 |

## Kết luận
- Chênh lệch nằm trong nhiễu đo (dấu âm/dương lẫn lộn, cỡ ≤ 0.01 ms trên GPU thật; chiếm < 0.2% ngân sách 6.9 ms). Với backend native, `pop()` hoàn tất ngay vì lỗi được ghi nhận phía host, không chờ GPU.
- Kết quả không cho thấy cần giảm tần suất scope. Điều này chưa chứng minh cho đường present qua cửa sổ thật hay backend GL; nếu sau này đo thấy khác, phương án giảm nhẹ là scope theo lô N khung hoặc chỉ giữ `on_uncaptured_error` ở chế độ release.
- Số liệu là một lần đo trên một máy, chỉ mang tính tham khảo.

## Giới hạn của error scope (hợp đồng `FrameOutcome`)
- `present` vẫn được gọi sau khung có validation/OOM (có chủ đích); khung lỗi có thể đã hiện ra.
- Scope không thấy device đã destroy: tạo texture trên device đã destroy không sinh lỗi. Device lost chỉ được biết qua callback `GpuHealth`; nếu callback chưa chạy, một khung có thể báo `Success`, khung kế tiếp báo `GpuError`.
