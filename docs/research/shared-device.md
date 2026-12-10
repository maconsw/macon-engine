# Shared GPU Device: số đo cho điều kiện vào cửa (E4.5)

Phạm vi: nghiên cứu, **không đổi API công khai**, không đổi `OffscreenRenderer::new`; khoá toàn cục
`DEVICE_CREATION` giữ nguyên (workaround, chưa phải sửa gốc). Mã: `spikes/shared-device` (wgpu 31.0.1
thuần, ngoài workspace). Một máy: RTX 5060 + WARP, Windows 11, phiên Remote Desktop. Số là đo thật một
lần chạy, không phải ngân sách.

## Điều kiện 3: thông lượng và chi phí tạo device
- Tạo adapter+device (cùng Instance), 8 lần: RTX min/median/max 213/215/235 ms; WARP 174/180/187 ms.
  (`p2-perf.md` ghi 350–400 ms mỗi renderer gồm cả Instance và pipeline; số này chỉ là adapter+device.)
- Submit khung rỗng 512x512, 2000 khung mỗi luồng. **Chung một device/queue:** RTX 30292 / 27269 /
  28322 / 27297 khung/s cho 1 / 2 / 4 / 8 luồng; WARP ~9300–9800 khung/s, phẳng. Tức Queue chung bị tuần tự
  hoá: thêm luồng không tăng thông lượng, và không giảm đáng kể.
- **Mỗi luồng một device** (gồm cả thời gian tạo device trong luồng): RTX 6135 → 12939 khung/s, WARP
  4671 → 12063; lợi thế nằm ở việc song song hoá phần tạo, nhưng chỉ vì tổng thời gian bị chi phối bởi
  tạo device (~0.2 s/lần). Không so được công bằng nếu bỏ chi phí tạo; mô hình chia sẻ tiết kiệm tạo
  ~0.2 s mỗi renderer sau cái đầu.
- Kết luận: chia sẻ **bỏ được chi phí tạo device lặp (~0.2 s/renderer đo ở đây)**, không đổi thông lượng
  khung; nhiều luồng chung Queue chỉ giữ thông lượng của một luồng.

## Điều kiện 4: vòng đời huỷ
Sau khi bỏ `Arc<Shared>` cuối, texture/view còn sống vẫn dùng được và không panic (wgpu giữ device nội
bộ bằng đếm tham chiếu). Hệ quả thiết kế: `SharedGpu` có thể bỏ trước tài nguyên mà không UB, nhưng device
thực sự chỉ giải phóng khi tài nguyên cuối bị bỏ; cần quy ước ai là chủ cuối (renderer) và không giữ
`Arc` trong tài nguyên tĩnh toàn cục (tránh device sống đến hết tiến trình).

## Điều kiện 2: đường cửa sổ — CHƯA ĐO
Cần `Instance::create_surface` + `compatible_surface` từ cửa sổ thật và present; môi trường hiện chỉ có
Remote Desktop 32 Hz. Một device chọn bằng `compatible_surface` của cửa sổ đầu tiên có dùng được cho
offscreen không (và ngược lại): chưa thử. Cần máy có cửa sổ/GPU thật.

## Điều kiện 1
Đã đủ nhờ E4.1 (`GpuCore` tách khỏi `Gpu` theo renderer, PR #28).

## Kết luận
Điều kiện 3 và 4 có số liệu; điều kiện 2 còn chặn. Chưa đủ điều kiện cài đặt: vẫn giữ khoá toàn cục.
