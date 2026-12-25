# ISSUE-311: giá của cỡ khối bộ nhớ

Bộ đo: `crates/macon-engine/src/gpu/block_measure_tests.rs` (chỉ test, `#[ignore = "đo"]`). So `MemoryUsage` (cỡ của sản phẩm) và `Manual` 32 đến 256 MiB với `Performance` (mặc định của wgpu).

## Chạy trên card thật

Một lượt, dịch một lần, bản release. Kết quả ở `pm/macon-engine/results/gpu-blocks446.log`.

```sh
bash /d/maconsw/pm/tools/gpu-run.sh /d/maconsw/wt/eng-blocks blocks446 "MACON_BLOCKS_HARDWARE=1 bash changes/ISSUE-311-blocks/run.sh dx12 vulkan" 2340
```

## Cách đọc

| Dòng | Nghĩa |
|---|---|
| `IDLE` | Một bộ vẽ đứng yên, mỗi ca một tiến trình: byte wgpu dành và dùng, VRAM và private tăng thêm. Dòng `không-bề-mặt` gần với cửa sổ thật hơn |
| `TIME` | Thời gian CPU mỗi khung, gộp mọi vòng |
| `BLOCKS` | Khối mới wgpu xin của driver (cận dưới) |
| `VERDICT` | Mức tăng của p95 và max so với `performance`. `ĐẠT` khi p95 tăng không quá 1 ms và max tăng không quá 4 ms |
| `IMAGE` | Số ảnh giống từng byte với ảnh đầu của ca; phải đủ, nếu không test đỏ |
| `STOPPED` | Vượt trần 1536 MiB: lựa chọn đó bị coi là `TRƯỢT` ở ca này |

1. Dòng cuối phải là `CASES_FAILED=0`.
2. Xem `performance-2` trước. Nó cùng cỡ khối với `performance`, nên nếu nó `TRƯỢT` thì ca đó nhiễu quá, không kết luận được. Khi chỉ max trượt, xem thêm "trung vị max mỗi vòng": một khung chậm đơn lẻ không làm đổi số này.
3. `usage` `ĐẠT` ở mọi ca `đổi-cỡ` và `nạp-ảnh`: giữ `MemoryUsage`.
4. `usage` `TRƯỢT` ở `đổi-cỡ`: xét `manual-32-256` ở cùng ca.
5. "khung chờ GPU" phải gần 0. Khung phải chờ thì phần dọn khối trong lúc chờ không được tính vào thời gian.

## Phép đo làm gì

- 4 vòng, mỗi vòng cả bốn lựa chọn theo thứ tự khác nhau (mỗi lựa chọn đứng mỗi vị trí một lần). Mỗi lượt là một device mới, 10 khung làm ấm, rồi 200 khung cách nhau 5 ms.
- `đổi-cỡ`: mỗi khung đổi 16x9 pixel, trong khoảng ±160x90 quanh 1080p, 1440p, 4K; 1 và 4 mẫu.
- `nạp-ảnh`: mỗi khung thay một ảnh 2048x2048, cùng các cỡ và số mẫu đó.

## Giới hạn

- **Chưa đo việc kéo cửa sổ thật.** Khung vẽ lên một texture thay cho bề mặt; không có `configure`, `acquire`, `present`.
- Texture đó lấy bộ nhớ của wgpu, còn bề mặt thật thì không. `đổi-cỡ` vì vậy xin thêm một texture cỡ cửa sổ mỗi khung, nặng hơn thật. Thời gian của riêng nó có trong dòng `TIME`.
- Trên lavapipe, attachment 4 mẫu ở 1440p và 4K được tạo lại mỗi khung cả khi cỡ không đổi, nên dòng `IDLE` 4 mẫu ở hai cỡ này không gồm attachment của cửa sổ.
- Số thời gian trên lavapipe không có giá trị; ở đó chỉ dùng số khối và việc so ảnh.
