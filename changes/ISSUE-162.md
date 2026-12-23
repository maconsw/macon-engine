# ISSUE-162: lưới tô chồng ở độ dịch lẻ (chẩn đoán và đề xuất)

Issue #162: I-P8 ("không mẫu nào của lưới tô bị phủ hai lần") chỉ được hứa ở `offset = 0`; bộ sinh của WP-PATH
b3 có ba ca chồng ở độ dịch lẻ (`KNOWN_ODD_OFFSET_OVERLAPS`, `graphics/path_ref.rs:2628`). Tài liệu này chỉ chẩn
đoán và đề xuất: chưa sửa mã sản phẩm, test hay golden. Số dòng đọc ở `23aa323`. (Cập nhật: đã sửa theo phương án tô lại biên ở PR #261; phần dưới giữ làm hồ sơ chẩn đoán.)

## 1. Kết luận

Phạm vi của mọi kết luận dưới đây: mô hình "đỉnh snap về lưới 1/256 px" của tham chiếu CPU, đối chiếu GPU chỉ trên
llvmpipe. Backend khác chưa kiểm.

1. **Chồng do hình học của snap, và bộ lọc I-P8 không loại hết.** Snap có thể làm một tam giác mảnh đổi hướng; khi đó
   hai tam giác kề nó chồng nhau. `drop_folded_triangles` (`graphics/path.rs:1257`, gọi trong `tessellate_limited`) bỏ
   tam giác bị lật nhưng không sửa hai tam giác kề. Cả ba ca đã biết đều thuộc loại này, ở 100 % số nút chồng.
2. **Trong mô hình trên, `offset = 0` không an toàn hơn độ dịch khác.** Bộ vẽ làm tròn độ dịch về bội 1/256 px, nên lưới
   đã snap dời nguyên khối: vùng chồng giữ nguyên hình, chỉ vị trí mẫu đổi. Trên 20.000 lưới ngẫu nhiên có 3 lưới chồng ở
   `X4` và 1 ở `Off` ngay tại dịch 0. Riêng 2.000 lưới của test I-P8 có 21 lưới có vùng chồng, không mẫu nào rơi vào ở
   dịch 0. Vì vậy câu "phạm vi bảo đảm: chỉ ở độ dịch bằng 0" (`docs/SDK.md:333`) chỉ đúng cho đúng tập lưới của test.
3. **Hiếm và nhỏ, trừ vài hình.** Trung bình 2,1e-4 lần vẽ có mẫu chồng ở `X4` (tập ngẫu nhiên). Mũi tên xoay góc bất kỳ
   là loại UI tệ nhất: 322/2.000 hình có vùng chồng, 3,1e-3 lần vẽ.
4. **Khuyến nghị: phương án A.** Khi bộ lọc có bỏ tam giác, tô lại biên của lưới đã snap. Bản thử: 0 lưới chồng trên
   1.141 lưới được tô lại; trên toàn bộ 36.000 lưới còn 1 (ca 5869, loại lyon tự chồng). Không đổi API; không lưới nào
   của các test golden đã theo dõi đi vào nhánh mới.

## 2. Tái hiện

Mã khảo sát, seed, tham số, lệnh chạy và đầu ra: [`ISSUE-162-survey/`](ISSUE-162-survey/README.md). Mã đó ghép vào một
bản chép của cây, không vào crate. Chạy trên Linux, profile `test` (không tối ưu), llvmpipe (LLVM 15.0.7).

- **CPU:** đếm trên lưới snap cho đúng ba bộ đã ghi: `(272, dịch 2, [1, 0])`, `(614, dịch 3, [1, 0])`,
  `(1623, dịch 1, [0, 1])`, theo `[X4, Off]`.
- **GPU:** đen alpha 0,5 trên nền trắng, vẽ qua `OffscreenRenderer`. "Không chồng" và "đọc được" là mã sRGB của một kênh:

| Ca | Chế độ | Pixel bị chồng | Không chồng (CPU tính) | GPU đọc được |
|---|---|---|---:|---:|
| 272 | `X4` | (60, 20), 1/4 mẫu phủ | 240 | 233 |
| 614 | `X4` | (35, 34), phủ đủ | 188 | 176 |
| 1623 | `Off` | (50, 28) | 188 | 136 |

Ở độ dịch đã ghi, mỗi ca đúng một pixel sai. Với alpha 1 không pixel nào lệch độ phủ.

- **GPU ở độ dịch khác:** mỗi ca và chế độ vẽ thêm 64 độ dịch giả ngẫu nhiên và 64 độ dịch CPU dự đoán có chồng; cùng
  bốn lần vẽ ở dịch 0 của các lưới ngẫu nhiên chồng tại đó (4218, 5869, 17088 ở `X4`; 5869 ở `Off`). Cả 778 lần: GPU
  thấy chồng đúng khi CPU dự đoán, và mọi pixel lệch không quá 1 mã so với ảnh CPU dự đoán. Đây là bằng chứng cho mô hình
  trên llvmpipe, không phải cho mọi GPU.

## 3. Nguyên nhân

**Hình học.** Xét tam giác mảnh T nằm giữa hai tam giác A và B:

1. GPU snap từng đỉnh về lưới 1/256 px (mô hình; độ chính xác này tuỳ phần cứng). Một đỉnh của T có thể nhảy qua cạnh
   đối diện, nên T đổi hướng.
2. Khi T lật, A và B chồng nhau đúng trên vùng của T. Tính theo hướng: `+1 +1 −1 = 1`.
3. GPU không cull mặt, nên T cũng được vẽ: ở vùng đó bội là 3, số vòng quấn có trị tuyệt đối 1. Cả bốn cặp chồng của ba
   ca đã biết đo đúng như vậy.

**Giới hạn của bộ lọc.** Bộ lọc bỏ T, bội còn 2, không phải 1: chỉ bỏ tam giác thì không loại được phần A và B chồng nhau.
Chú thích của bộ lọc lập luận rằng bỏ T **không làm thủng** lưới, không phải rằng phần còn lại **không chồng**. Test ở
dịch 0 xanh vì không mẫu nào của 2.000 lưới rơi vào vùng chồng. Bộ lọc vẫn có ích: tắt nó thì số lưới có vùng chồng ở
tập ngẫu nhiên tăng từ 243 lên 767.

| Ca | Cặp tam giác chồng | Rộng nhất | Diện tích trước snap | Sau snap (px²) |
|---|---:|---:|---:|---:|
| 272 | 1 | 1/256 px | 0 | 0,0121 |
| 614 | 2 | 2/256 px | 0 | 0,0064 và 0,0106 |
| 1623 | 1 | 2/256 px | 0 | 0,0019 |

Độ dịch quyết định mẫu có rơi vào vùng chồng hay không: `offset_pixels` (`graphics/path.rs:58`) làm tròn về bội
1/256 px, và bộ vẽ gọi nó ở `gpu/draw.rs:2110`. Việc "dời nguyên khối" bỏ qua hai thứ có thể làm snap đổi theo độ dịch:
đỉnh nằm đúng giữa hai nút, và sai số `f32` khi đổi đỉnh sang NDC. Trong 778 lần vẽ ở mục 2 không thấy khác biệt.

**Điều chỉnh so với `WP-PATH.md` mục 10.** Mục đó ghi đây là "hai tam giác mảnh cùng hướng" mà lọc không bỏ được.
Quan sát đúng, nhưng thiếu nguyên nhân: chúng chồng nhau vì tam giác ở giữa đã lật.

**Loại thứ hai, rất hiếm:** lyon tự sinh lưới chồng ở `f32`, trước mọi snap.

- Ca 5869 của bộ sinh mở rộng: vùng chồng 3,26 px², mọi độ dịch đều có mẫu chồng, bộ lọc không bỏ tam giác nào.
- Ca 17088: 0,16 px², bộ lọc có bỏ một tam giác.

Ngoài hai ca này, mọi nút chồng đo được trên 36.000 lưới đều thuộc loại tam giác lật, trừ 1 nút của ca 14675.

## 4. Tần suất

Cách đo: với mỗi lưới, liệt kê mọi nút 1/256 px bị phủ hai lần rồi tính xác suất trên cả 256 × 256 pha dịch, thay cho
việc thử vài độ dịch. "Lần vẽ" là một lưới ở một pha dịch ngẫu nhiên đều; "có vùng chồng" là có ít nhất một nút như vậy.

| Tập | Lưới | Có vùng chồng | P(lần vẽ có mẫu chồng) `X4` | `Off` | Chồng ở dịch 0 `X4` / `Off` |
|---|---:|---:|---:|---:|---:|
| Ngẫu nhiên (bộ sinh của test, 10 seed) | 20.000 | 243 | 2,1e-4 | 9,2e-5 | 3 / 1 |
| Hình kiểu UI | 16.000 | 343 | 4,1e-4 | 1,0e-4 | 15 / 1 |
| Riêng mũi tên xoay | 2.000 | 322 | 3,1e-3 | 7,7e-4 | 13 / 1 |
| Riêng vành khuyên | 2.000 | 13 | 1,5e-4 | 3,9e-5 | 2 / 0 |
| Riêng vùng biểu đồ 40 điểm | 2.000 | 8 | 3,2e-5 | 8,0e-6 | 0 / 0 |

- Hình tròn, chữ nhật bo góc, sao, dấu tích, trái tim: 0 trên 2.000 lưới mỗi loại.
- Mũi tên tệ nhất có mẫu chồng ở 9 % số độ dịch; ở pha xấu nhất có 8 mẫu chồng cùng lúc (`X4`).
- Ca 5869 một mình đóng góp khoảng 1/4 xác suất `X4` của tập ngẫu nhiên.

## 5. Hệ quả nhìn thấy

Alpha 1 không đổi. Alpha `a` thành `1 − (1 − a)²` ở mẫu chồng. Bảng tính bằng công thức sRGB (mã 0–255), mực đen
trên nền trắng; GPU ở mục 2 khớp trong 1 mã.

| Alpha | Đúng | Chồng, `Off` (cả pixel) | Chồng, `X4` (1 trong 4 mẫu) |
|---:|---:|---:|---:|
| 0,1 | 243 | 232 | 241 |
| 0,3 | 218 | 186 | 210 |
| 0,5 | 188 | 137 | 177 |
| 0,7 | 149 | 85 | 136 |
| 0,9 | 89 | 25 | 79 |

Người dùng thấy một chấm đậm đơn lẻ, đổi chỗ hoặc nhấp nháy khi cuộn. Ở `X4` lệch tối đa 13 mã trong bảng; ở `Off`
lệch tới 64 mã nên dễ thấy hơn, dù hiếm hơn 2 đến 4 lần (mục 4).

Ca 5869 (lyon tự chồng, mục 3) là ngoại lệ, không phải một chấm: ở dịch 0, GPU cho 12 pixel lệch ở `X4` (tới 31 mã) và
5 pixel ở `Off` (tới 89 mã), ở alpha 0,5.

## 6. Phương án

### A. Tô lại biên khi bộ lọc có bỏ tam giác (khuyến nghị)

Trong `tessellate_limited`, nếu bộ lọc bỏ ít nhất một tam giác:

1. Snap đỉnh của lưới **chưa lọc**, triệt tiêu cạnh trong để lấy biên có hướng.
2. Tô lại biên đó bằng lyon với `NonZero`, rồi lọc như cũ. Lỗi thì giữ lưới hiện nay.

| Tập (bản thử A) | Lưới | Được tô lại | Còn chồng trong số được tô lại | Còn chồng toàn tập | Mẫu mất / thêm |
|---|---:|---:|---:|---:|---:|
| Ngẫu nhiên | 20.000 | 789 (3,9 %) | 0 | **1** (ca 5869) | 69 / 15 trên 7,78 triệu |
| UI | 16.000 | 352 (2,2 %) | 0 | 0 | 24 / 0 trên 1,86 triệu |

"Mẫu mất / thêm" so với lưới hiện nay, đếm ở `X4`, 5 độ dịch; mẫu số là mẫu phủ của riêng các lưới được tô lại. Sau A, xác
suất `X4` của tập ngẫu nhiên từ 2,1e-4 còn 5,0e-5, toàn bộ do ca 5869.

- **Golden:** dự kiến không đổi. Chạy 16 test (lọc `golden`, `path_cells_match`): 175 lần bộ lọc chạy, không lần nào bỏ
  tam giác, nên các lưới đó không vào nhánh mới. Chưa dựng lại golden bằng mã A.
- **API:** không đổi.
- **Hiệu năng:** lưới không bị bỏ tam giác không thực hiện lượt tô lại. Lưới được tô lại tốn thêm một lượt lyon và một
  lượt dựng biên, chỉ khi cache trượt. Chi phí thực tế chưa đo, để sau benchmark. Công thêm phải tính vào `WorkMeter`, nên
  cần khớp với WP-PATH-PERF2.
- **Test:** `KNOWN_ODD_OFFSET_OVERLAPS` thành rỗng, và kiểm "mọi pha" thay cho 4 độ dịch (cách làm ở mục 7).
- **Còn lại:** loại lyon tự chồng mà không có tam giác lật (1 trên 20.000 lưới). "0 lưới chồng" là số đo, không phải
  chứng minh.

Biến thể A+: dò cặp chồng trên mọi lưới thay cho điều kiện "có bỏ tam giác", tô lại khi còn nút chồng (tối đa 4 lượt;
bản thử chỉ cần 1). Kết quả riêng của A+: 0 lưới chồng trên 36.000, kể cả ca 5869; tô lại 243 lưới ngẫu nhiên (mất 6,
thêm 4 mẫu) và 343 lưới UI (mất 24, thêm 0). Đổi lại mọi lần cache trượt phải trả phí dò cặp, chưa đo.

### B. GPU chỉ cho mỗi mẫu nhận màu một lần (stencil hoặc depth)

- Bảo đảm theo cấu trúc ở mọi độ dịch, và sửa luôn **nét** tự chồng (C-P7), thứ phương án A không chạm tới.
- **Bộ nhớ:** stencil 8 bit ở `X4` là 7,9 MiB cho 1080p, 31,6 MiB cho 4K; depth 32 bit gấp 4 lần (tính theo byte
  mỗi mẫu, adapter có thể cấp nhiều hơn). Phải vào sổ ngân sách.
- **Mã:** mọi pipeline hiện có `depth_stencil: None` (`gpu/pipeline.rs`); pipeline dùng chung pass đều cần biến thể mới.
  Mỗi path cần giá trị tham chiếu riêng. Trong wgpu giá trị này là trạng thái của pass (`set_stencil_reference`), nên
  mỗi path là một lệnh vẽ riêng: lô path bị tách.
- **Hết giá trị:** stencil 8 bit chỉ cho 255 path khác nhau sau một lần xoá. Đến hạn phải xoá stencil (vẽ một hình phủ ghi
  0, hoặc đóng pass rồi mở pass mới) và dùng lại từ 1; mỗi lần xoá thêm một lệnh vẽ hoặc một lần nạp/lưu target 4 mẫu.
  Depth thay stencil thì giá trị có thể đi theo dữ liệu đỉnh, không cần tách lô vì giá trị tham chiếu, đổi lại bộ nhớ lớn
  hơn. Cả hai hướng chưa thử và chưa đo.
- **Golden:** ảnh có nét bán trong suốt tự chồng (`path_alpha_msaa4_1x`) sẽ đổi, tham chiếu CPU cũng vậy.
- **API:** không đổi chữ ký, nhưng hành vi của nét đổi.

### C. Giữ nguyên, sửa tài liệu

- Sửa `SDK.md:333`, `RELEASE_NOTES.md` và chú thích của `offset_pixels`, `drop_folded_triangles`: chồng hiếm khi xảy ra
  ở **mọi** độ dịch, kể cả 0.
- Không tốn hiệu năng, không đổi golden. Chấm đậm vẫn còn.
- Khi lớp thành API công khai (`LayerPrimitive::new` hiện là `pub(crate)`), ứng dụng có thể tránh chồng bằng cách vẽ path
  đục trong một lớp có opacity.

### Đã loại

- **Làm tròn độ dịch về pixel nguyên** (gợi ý trong issue): không sửa được, vì dịch 0 cũng chồng (mục 4). Chỉ làm chấm
  đứng yên, đổi lấy lệch tới 0,5 px khi cuộn.
- **Snap điểm vào trước khi gọi lyon:** hết chồng ở tập UI, nhưng tập ngẫu nhiên còn 91 lưới, và đổi độ phủ trên mọi
  loại lưới (hai tập, `X4`, 5 độ dịch: mất 5.919, thêm 5.976 mẫu), nên có thể chạm golden.

## 7. Khuyến nghị

Làm **A** trong một PR nhỏ, kèm phần sửa câu chữ của **C** vì câu bảo đảm hiện nay sai. Để **B** cho lúc cần nét bán
trong suốt không tự chồng; chỉ riêng #162 thì chi phí của B quá lớn.

Cổng đề xuất cho PR của A:

- **CI thường xuyên:** 0 lưới có nút chồng trên 2.000 lưới của test I-P8. Không cần duyệt 2.000 × 65.536 tổ hợp: mẫu dời
  theo từng nút 1/256 px, nên "không chồng ở mọi pha" tương đương "không có nút chồng", một lượt dò cặp mỗi lưới. Lưới hiện
  nay cho 21 lưới chồng, mất 0,21–0,23 s để dò (hai lần chạy, profile không tối ưu, không phải benchmark). Đề xuất trần 30 s
  cho test này trên CI; vượt thì xem lại cách dò.
- **Khảo sát mở rộng, chạy tay:** 10 seed và tập UI bằng mã ở `ISSUE-162-survey/` (ca còn lại ghi tên). Không đưa vào CI:
  các test khảo sát gồm cả GPU chạy khoảng 530 s ở cùng điều kiện.
- Golden giống từng byte; mẫu mất/thêm được đối chiếu với oracle số vòng quấn; đo thời gian của lưới được tô lại.

## 8. Câu hỏi cho chủ dự án

1. Duyệt A không, hay giữ mức chấp nhận của 2026-12-18 và chỉ làm C?
2. Nếu A: có chấp nhận còn lại loại lyon tự chồng (1 trên 20.000 lưới), hay muốn A+ với phí dò ở mọi lần cache trượt?
3. A đi trước hay sau WP-PATH-PERF2? Cả hai cùng chạm phần tessellation và cách tính công.
4. Nét bán trong suốt tự chồng có phải yêu cầu sản phẩm không? Nếu có, nên mở việc riêng cho B.

## 9. Chưa kiểm

- Chưa benchmark chi phí tessellate. Các thời gian ở mục 7 chỉ là thời gian chạy test trên máy dùng chung.
- Chưa phân loại 93 mẫu mất và 15 mẫu thêm của A: có thể là phần V0 phủ thừa ngoài biên, có thể là lyon phủ thiếu.
- GPU chỉ kiểm trên llvmpipe. Backend khác (D3D12/WARP, Metal, GPU thật) chưa kiểm: độ chính xác snap, luật làm tròn hay
  phép đổi toạ độ khác có thể cho tập ca khác, và có thể không giữ nguyên vùng chồng theo độ dịch.
- Hình UI là tám loại tự chọn, không phải thống kê từ ứng dụng thật.
- Mã thử của A chưa qua `WorkMeter`, giới hạn đỉnh/chỉ số của khung, hay review.
