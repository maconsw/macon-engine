# ISSUE-311, ISSUE-452: giá của cỡ khối bộ nhớ, có và không có vòng bộ đệm nạp

Bộ đo: `crates/macon-engine/src/gpu/block_measure_tests.rs` (chỉ test, `#[ignore = "đo"]`). Bốn lựa chọn:

| Tên | Cỡ khối | Vòng bộ đệm nạp |
|---|---|---|
| `performance` | mặc định của wgpu | không: engine trước issue #452 |
| `performance-2` | như trên | không: đối chứng, cho biết nhiễu |
| `performance-ring` | mặc định của wgpu | có: engine sau issue #452 |
| `usage-ring` | `MemoryUsage` (#446) | có: việc cần quyết |

`MemoryUsage` và `Manual` 32 đến 256 MiB khi KHÔNG có vòng đã đo ngày 2026-12-25 (`pm/macon-engine/results/gpu-blocks446.log`).

## Chạy trên card thật

Một lượt, dịch một lần, bản release. Kết quả ở `pm/macon-engine/results/gpu-ring452.log`.

```sh
bash /d/maconsw/pm/tools/gpu-run.sh /d/maconsw/wt/eng-upload-ring ring452 "MACON_BLOCKS_HARDWARE=1 bash changes/ISSUE-311-blocks/run.sh dx12 vulkan" 2700
```

Ước tính 30 đến 35 phút, gồm khoảng 8 phút dịch; suy từ thời gian của `gpu-blocks446.log`. Quá 45 phút thì lượt chạy bị ngắt.

Chỉ đo ba cảnh nạp ảnh và bộ nhớ lúc rảnh. Đã bỏ để vừa thời gian:

- cỡ 1440p, ở mọi phép đo. 1080p và 4K là hai đầu, và 4K 4 mẫu cũng có các khối 32 MiB đã thấy ở 1440p. Muốn đo lại: `MACON_BLOCKS_SIZES="1080p 1440p 4k"`;
- đổi cỡ, như lượt trước.

Thêm `MACON_BLOCKS_TESTS="resize_every_frame"` để đo đổi cỡ (vòng không giúp ca đó).

## Cách đọc

| Dòng | Nghĩa |
|---|---|
| `IDLE` | Một bộ vẽ đứng yên, mỗi ca một tiến trình: byte wgpu dành và dùng, VRAM và private tăng thêm. Dòng `không-bề-mặt` gần với cửa sổ thật hơn |
| `TIME` | Thời gian CPU mỗi khung, gộp mọi vòng |
| `BLOCKS` | Khối mới wgpu xin của driver (cận dưới), kèm tên phần cấp phát lớn nhất trong khối. `(wgpu internal) Staging` là bộ đệm tạm của `write_texture`, `upload ring` là vòng |
| `BURST` | Chỉ có ở `thư-viện-ảnh`: tổng thời gian CPU của năm khung nạp một loạt |
| `BUFFERS` | Bộ đệm tạm tạo cho các lần nạp lớn trong các khung được đo; hai lựa chọn `-ring` phải gần 0, trừ `thư-viện-ảnh`: ở đó vòng bị thả sau mỗi lần nghỉ nên phải tạo lại |
| `VERDICT` | Mức tăng của p95 và max so với `performance`. `ĐẠT` khi p95 tăng không quá 1 ms và max tăng không quá 4 ms |
| `IMAGE` | Số ảnh giống từng byte với ảnh đầu của ca; phải đủ, nếu không test đỏ |
| `STOPPED` | Vượt trần 1536 MiB: lựa chọn đó bị coi là `TRƯỢT` ở ca này |

1. Dòng cuối phải là `CASES_FAILED=0`.
2. Xem `performance-2` trước. Nó cùng cỡ khối với `performance`, nên nếu nó `TRƯỢT` thì ca đó nhiễu quá, không kết luận được. Khi chỉ max trượt, xem thêm "trung vị max mỗi vòng": một khung chậm đơn lẻ không làm đổi số này.
3. `usage-ring` `ĐẠT` ở mọi ca của cả ba cảnh: vòng đã bù được giá của khối nhỏ khi nạp ảnh. Đổi cỡ vẫn phải xét riêng. Nếu `TRƯỢT` mà `BUFFERS` gần 0, xem cỡ khối ở `BLOCKS`: đó là khối của texture (bộ đo tạo lại texture mỗi khung) hoặc của attachment 4 mẫu.
   `cập-nhật-ảnh` là ca công bằng nhất cho vòng, vì texture đứng yên. Chỉ trượt ở `nạp-ảnh` thì phần trượt là của texture.
4. `performance-ring` có p95 âm rõ hơn nhiễu của `performance-2`: vòng có ích cả khi giữ cỡ khối hiện nay. Nếu dòng `BURST` của nó
   lại dương rõ hơn nhiễu thì vòng làm chậm lúc mở thư viện ảnh: mỗi ảnh thêm một submit.
5. "khung chờ GPU" phải gần 0. Khung phải chờ thì phần dọn khối trong lúc chờ không được tính vào thời gian.

## Phép đo làm gì

- 4 vòng, mỗi vòng cả bốn lựa chọn theo thứ tự khác nhau (mỗi lựa chọn đứng mỗi vị trí một lần). Mỗi lượt là một device mới, 10 khung làm ấm, rồi 200 khung cách nhau 5 ms. Khung làm ấm của `nạp-ảnh` cũng nạp ảnh.
- `đổi-cỡ`: mỗi khung đổi 16x9 pixel, trong khoảng ±160x90 quanh 1080p, 1440p, 4K; 1 và 4 mẫu.
- `nạp-ảnh`: mỗi khung huỷ một texture 2048x2048 rồi tạo cái mới. Ca xấu nhất: cả texture cũng bị cấp lại.
- `cập-nhật-ảnh`: mỗi khung ghi đè một texture 2048x2048 cố định bằng `update_texture`, như video hay canvas.
- `thư-viện-ảnh`: một loạt 40 ảnh 1 đến 4 MiB (100 MiB) trong 5 khung, rồi nghỉ quá 1 giây và đóng thư viện. Mỗi lượt 10 loạt, 50 khung.
  Lúc nghỉ không chờ thật: đồng hồ của bộ vẽ được đẩy tới, và phép đo đòi vòng đã trả hết bộ đệm.

## Giới hạn

- **Chưa đo việc kéo cửa sổ thật.** Khung vẽ lên một texture thay cho bề mặt; không có `configure`, `acquire`, `present`.
- Ảnh của `thư-viện-ảnh` đã giải mã sẵn; thời gian giải mã không được tính.
- Texture đó lấy bộ nhớ của wgpu, còn bề mặt thật thì không. `đổi-cỡ` vì vậy xin thêm một texture cỡ cửa sổ mỗi khung, nặng hơn thật. Thời gian của riêng nó có trong dòng `TIME`.
- Trên lavapipe, attachment 4 mẫu ở 1440p và 4K được tạo lại mỗi khung cả khi cỡ không đổi, nên dòng `IDLE` 4 mẫu ở hai cỡ này không gồm attachment của cửa sổ.
- Số thời gian trên lavapipe không có giá trị; ở đó chỉ dùng số khối và việc so ảnh.
