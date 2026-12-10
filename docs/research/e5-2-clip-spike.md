# E5.2 spike: clip bo góc, coverage mask hay stencil

Spike (không phải mã triển khai). Mã: `crates/macon-engine/examples/clip_spike.rs` (nhánh `e5-2-spike`).
Mọi số đo là **máy này (RTX 5060 + WARP "Microsoft Basic Render Driver"), không phải máy tham chiếu**,
wall-clock `submit` + `poll(wait)`, chưa lặp nhiều lần để lấy phân vị: chỉ để so sánh tương đối.

Cảnh: đích Rgba8Unorm; cạnh: một hình trắng phủ cả đích bị clip bởi rect bo góc r=40 (256x256), so với độ phủ giải tích lấy mẫu 16x16;
thời gian: 200 quad bán trong suốt lớn (fill-rate) nằm hoàn toàn trong K clip bo góc lồng nhau (xấu nhất cho coverage: mọi mảnh đều đánh giá đủ K clip).

- **Coverage**: SDF của K rect bo góc trong fragment shader (uniform), nhân độ phủ vào alpha.
- **Stencil**: Stencil8 (cùng sample count với màu); mỗi clip là một đa giác (16 đoạn/góc) vẽ với `Equal(level-1)` + `IncrementClamp`, nội dung vẽ với `Equal(K)`.

## Kết quả

Chất lượng cạnh (RTX 5060 và WARP cho cùng số):

| Cách | MSAA | sai số TB (x1e-3) | sai số lớn nhất | pixel cạnh trung gian |
|---|---|---|---|---|
| Coverage | 1x | 0,064 | 0,040 | 244 |
| Stencil | 1x | 0,849 | 0,469 | 0 (cạnh cứng) |
| Coverage | 4x | 0,064 | 0,040 | 244 |
| Stencil | 4x | 0,398 | 0,229 | 168 (4 mức) |

Thời gian khung (ms), RTX 5060 (độ sâu lồng K = số clip bo góc):

| Đích | MSAA | K | không clip | coverage | stencil |
|---|---|---|---|---|---|
| 1280x800 | 1 | 1 / 4 / 16 | 0,55 | 0,48 / 1,02 / 3,01 | 0,48 / 0,49 / 0,45 |
| 1280x800 | 4 | 1 / 4 / 16 | 0,59 | 0,57 / 1,00 / 3,03 | 0,74 / 0,72 / 0,69 |
| 3840x2160 | 1 | 1 / 4 / 16 | 3,25 | 3,22 / 6,74 / 22,84 | 3,06 / 3,08 / 3,02 |
| 3840x2160 | 4 | 1 / 4 / 16 | 3,49 | 3,46 / 6,81 / 23,25 | 4,84 / 4,89 / 5,15 |

WARP (CPU), 1280x800, MSAA 1x: không clip 17,4 ms; coverage K=1 144 ms, K=4 498 ms; stencil K=1 42,7 ms, K=4 38,3 ms
(chỉ phần đầu bảng chạy xong trong giới hạn thời gian; WARP hỗ trợ MSAA 4x cho cả RGBA8 và Stencil8).

Byte attachment thêm của stencil (1 B/mẫu): 1280x800 = 0,98 MiB (1x) / 3,91 MiB (4x); 3840x2160 = 7,91 MiB / 31,64 MiB. Mỗi texture viewport cần thêm stencil riêng.
Coverage không cần attachment (chỉ uniform nhỏ).

## Đánh giá

- **Chất lượng**: coverage cho cạnh mượt, sai số lớn nhất 0,04 ở cả 1x và 4x. Stencil 1x cạnh cứng (sai số lớn nhất 0,47); chỉ 4x mới có 4 mức trung gian (0,23). Yêu cầu của E5: golden ở 4 DPI và cạnh bo góc nhất quán với rect SDF hiện có (cũng mượt): coverage hợp hơn.
- **Chi phí GPU**: stencil gần như không đổi theo K (cộng ~1,4 ms ở 4K 4x); coverage tăng gần tuyến tính theo K (K=16 ở 4K: 22,8 ms so với 3,2 ms). Đây là trường hợp xấu nhất (mọi mảnh trong mọi clip). UI thực tế lồng 1-3 clip bo góc; K=1 coverage rẻ hơn hoặc bằng stencil.
- **Bộ nhớ**: coverage 0; stencil +1..32 MiB tuỳ đích/MSAA, phải tính vào `ResourceBudget` (phụ thuộc E4.3) và có attachment riêng cho từng texture viewport.
- **Độ phức tạp**: stencil buộc MỌI pipeline trong cùng pass (rect, text, blit, sau này ảnh/path) khai báo depth-stencil state tương thích, đổi `stencil reference` khi vào/ra nhóm, và vẽ đa giác ghi/xoá stencil (ra khỏi nhóm phải giảm lại); thêm các lượt vẽ phụ. Coverage buộc mọi fragment shader đánh giá clip, nhưng không đổi cấu trúc pass.
- **Phụ thuộc**: stencil kéo E4.3 (ngân sách attachment) vào E5.2; coverage không.
- **Clip theo path (tương lai)**: stencil phù hợp hơn; coverage không mở rộng sang path. Spec đã chừa chỗ: khi cần path clip sẽ làm riêng.

## Khuyến nghị (cần người duyệt, Q2)

Chọn **coverage mask** cho E5.2, với các biện pháp giữ chi phí:
1. Giới hạn số clip bo góc ĐANG HIỆU LỰC trong shader `MAX_ROUNDED_CLIPS` = 4 (đề xuất, chưa đo trên cảnh thật); vượt giới hạn khi dựng `ClipGroup`/vẽ thì `Err`/bỏ như quy tắc độ sâu (cần quyết định: `Err` khi dựng hay chỉ ở bộ vẽ).
2. CPU lược bớt clip thừa: clip rect thường chỉ dùng scissor (đã có ở E5.1); clip bo góc mà clip con nằm hoàn toàn trong vùng không bị bo của nó thì bỏ ở shader.
3. Tập clip bo góc đi theo từng batch (uniform có dynamic offset, bind group riêng cho rect/text/blit), không thêm trường vào instance; đổi clip vốn đã cắt batch.
4. Scissor của clip bo góc dùng bao ngoài (floor/ceil) để không cắt mất pixel cạnh khử răng cưa; rect clip thường vẫn dùng quy tắc round/ceil của E5.1.

Rủi ro còn lại: chi phí shader trên cảnh thật chưa đo (chỉ có cảnh tổng hợp), WARP rất chậm với SDF (golden CI chạy cảnh nhỏ nên chấp nhận được, cần kiểm khi làm), phép nhân độ phủ của các clip lồng nhau gần đúng (không chính xác tại giao điểm hai cạnh).
Nếu người dùng muốn stencil: cần E4.3 xong trước, MSAA 4x để cạnh bớt cứng, và ngân sách +1..32 MiB.
