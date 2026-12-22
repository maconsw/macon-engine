# ISSUE-162: lưới tô chồng ở độ dịch lẻ (chẩn đoán và đề xuất)

Issue #162: I-P8 ("không mẫu nào của lưới tô bị phủ hai lần") chỉ được hứa ở `offset = 0`; bộ sinh của WP-PATH
b3 có ba ca chồng ở độ dịch lẻ (`KNOWN_ODD_OFFSET_OVERLAPS`, `graphics/path_ref.rs:2628`). Tài liệu này chỉ chẩn
đoán và đề xuất: chưa sửa mã sản phẩm, test hay golden. Số dòng đọc ở `23aa323`.

## 1. Kết luận

1. **Nguyên nhân gốc là bộ lọc I-P8, không phải độ dịch.** `drop_folded_triangles` (`graphics/path.rs:1257`, gọi ở
   `:1150`) bỏ tam giác mảnh bị lật khi snap, nhưng hai tam giác kề nó vẫn chồng nhau đúng ở vùng tam giác đó. Cả
   ba ca đã biết đều thuộc loại này, 100 % số nút chồng.
2. **`offset = 0` không an toàn hơn.** Bộ vẽ làm tròn độ dịch về bội 1/256 px, nên vùng chồng của lưới snap giữ
   nguyên hình ở mọi độ dịch; chỉ vị trí mẫu đổi. Trên 20.000 lưới ngẫu nhiên có 3 lưới chồng ở `X4` và 1 ở `Off`
   ngay tại dịch 0. Câu "phạm vi bảo đảm: chỉ ở độ dịch bằng 0" (`docs/SDK.md:333`) chỉ đúng với 2.000 lưới của test.
3. **Hiếm và nhỏ, trừ vài hình.** Trung bình 2,1e-4 lần vẽ có mẫu chồng ở `X4`. Mũi tên xoay góc bất kỳ là loại UI
   tệ nhất: 322/2.000 hình có vùng chồng, 3,1e-3 lần vẽ.
4. **Khuyến nghị: phương án A.** Khi bộ lọc có bỏ tam giác, tô lại biên của lưới đã snap. Bản thử còn 0 lưới chồng
   trên 1.141 lưới được tô lại, không đổi API; không lưới nào của golden path bị chạm.

## 2. Tái hiện

Khảo sát tạm nằm ngoài cây (`pm/tmp-inv162`, không commit), chạy trên home1 trong bản chép của `23aa323`.

- **CPU:** đếm trên lưới snap cho đúng ba bộ đã ghi: `(272, dịch 2, [1, 0])`, `(614, dịch 3, [1, 0])`,
  `(1623, dịch 1, [0, 1])`, theo `[X4, Off]`.
- **GPU (llvmpipe, LLVM 15.0.7):** đen alpha 0,5 trên nền trắng, vẽ qua `OffscreenRenderer`:

| Ca | Chế độ | Pixel bị chồng | Bình thường | Đọc được |
|---|---|---|---:|---:|
| 272 | `X4` | pixel mép, 1/4 mẫu phủ | 240 | 233 |
| 614 | `X4` | (35, 34), phủ đủ | 187 | 176 |
| 1623 | `Off` | (50, 28) | 187 | 136 |

Mỗi ca đúng một pixel sai. Với alpha 1 không pixel nào sai.

## 3. Nguyên nhân gốc

Xét tam giác mảnh T nằm giữa hai tam giác A và B:

1. GPU snap từng đỉnh về lưới 1/256 px. Một đỉnh của T có thể nhảy qua cạnh đối diện, nên T đổi hướng.
2. Khi T lật, A và B chồng nhau đúng trên vùng của T. Tính theo hướng: `+1 +1 −1 = 1`.
3. GPU không cull mặt, nên T cũng được vẽ: bội thật là 3. Bộ lọc bỏ T, bội còn 2, không phải 1.

Chú thích của bộ lọc chứng minh đúng rằng bỏ T **không làm thủng** lưới. Nó không chứng minh rằng phần còn lại
**không chồng**. Test nghiêm ngặt ở dịch 0 xanh vì vùng chồng rất hẹp và không mẫu nào của 2.000 lưới rơi vào. Bộ lọc vẫn có ích: tắt nó thì
số lưới có vùng chồng ở tập ngẫu nhiên tăng từ 243 lên 767.

| Ca | Cặp tam giác chồng | Rộng nhất | Diện tích trước snap | Sau snap (px²) |
|---|---:|---:|---:|---:|
| 272 | 1 | 1/256 px | 0 | 0,0121 |
| 614 | 2 | 2/256 px | 0 | 0,0064 và 0,0106 |
| 1623 | 1 | 2/256 px | 0 | 0,0019 |

Độ dịch chỉ quyết định mẫu có rơi vào vùng chồng hay không: `offset_pixels` (`graphics/path.rs:58`) làm tròn về bội
1/256 px, và bộ vẽ gọi nó ở `gpu/draw.rs:2110`.

**Điều chỉnh so với `WP-PATH.md` mục 10.** Mục đó ghi đây là "hai tam giác mảnh cùng hướng" mà lọc không bỏ được.
Quan sát đúng, nhưng thiếu nguyên nhân: chúng chồng nhau vì tam giác ở giữa đã lật.

**Loại thứ hai, rất hiếm:** lyon tự sinh lưới chồng ở `f32`, trước mọi snap.

- Ca 5869 của bộ sinh mở rộng: vùng chồng 3,26 px², lộ ở mọi độ dịch, bộ lọc không bỏ tam giác nào.
- Ca 17088: 0,16 px², bộ lọc có bỏ một tam giác.

## 4. Tần suất

Cách đo: với mỗi lưới, liệt kê mọi nút 1/256 px bị phủ hai lần rồi tính xác suất trên cả 256 × 256 pha dịch, thay cho
việc thử vài độ dịch. "Lần vẽ" là một lưới ở một pha dịch ngẫu nhiên đều.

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

## 6. Phương án

### A. Tô lại biên khi bộ lọc có bỏ tam giác (khuyến nghị)

Trong `tessellate_limited`, nếu bộ lọc bỏ ít nhất một tam giác:

1. Snap đỉnh của lưới **chưa lọc**, triệt tiêu cạnh trong để lấy biên có hướng.
2. Tô lại biên đó bằng lyon với `NonZero`, rồi lọc như cũ. Lỗi thì giữ lưới hiện nay.

| Bản thử | Lưới được tô lại | Lưới còn chồng | Mẫu mất / thêm so với hiện nay |
|---|---:|---:|---:|
| Ngẫu nhiên | 789 / 20.000 (3,9 %) | 0 | 69 / 15 trên 7,78 triệu |
| UI | 352 / 16.000 (2,2 %) | 0 | 24 / 0 trên 1,86 triệu |

- **Golden:** không đổi. Mọi lưới tô dựng trong 16 test golden/path được theo dõi (cả `path_*` 1 mẫu, 4 mẫu, alpha,
  extreme, paint) đều không bị bỏ tam giác nào, nên không vào nhánh mới.
- **API:** không đổi.
- **Hiệu năng:** lưới không bị bỏ tam giác không tốn thêm gì. Lưới được tô lại tốn thêm một lượt lyon và một lượt
  dựng biên, chỉ khi cache trượt. Thời gian chưa đo. Công thêm phải tính vào `WorkMeter`, nên cần khớp với WP-PATH-PERF2.
- **Test:** `KNOWN_ODD_OFFSET_OVERLAPS` thành rỗng; bộ sinh nên mở rộng và kiểm mọi pha thay cho 4 độ dịch.
- **Còn lại:** loại lyon tự chồng mà không có tam giác lật (1 trên 20.000 lưới). "0 lưới chồng" là số đo, không phải
  chứng minh.

Biến thể A+: dò cặp chồng trên mọi lưới thay cho điều kiện "có bỏ tam giác". Bản thử sửa cả ca 5869 (0 lưới chồng trên
36.000), nhưng mọi lần cache trượt phải trả phí dò cặp.

### B. GPU chỉ cho mỗi mẫu nhận màu một lần (stencil hoặc depth)

- Bảo đảm theo cấu trúc ở mọi độ dịch, và sửa luôn **nét** tự chồng (C-P7), thứ phương án A không chạm tới.
- **Bộ nhớ:** stencil 8 bit ở `X4` là 7,9 MiB cho 1080p, 31,6 MiB cho 4K; depth 32 bit gấp 4 lần (tính theo byte
  mỗi mẫu, adapter có thể cấp nhiều hơn). Phải vào sổ ngân sách.
- **Mã:** mọi pipeline hiện có `depth_stencil: None` (`gpu/pipeline.rs`); pipeline dùng chung pass đều cần biến thể mới.
  Mỗi path cần giá trị riêng để không tách lô.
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
- **Snap điểm vào trước khi gọi lyon:** hết chồng ở tập UI, nhưng tập ngẫu nhiên còn 91 lưới, và đổi độ phủ ở 2.155
  mẫu trên mọi loại lưới, nên có thể chạm golden.

## 7. Khuyến nghị

Làm **A** trong một PR nhỏ, kèm phần sửa câu chữ của **C** vì câu bảo đảm hiện nay sai. Để **B** cho lúc cần nét bán
trong suốt không tự chồng; chỉ riêng #162 thì chi phí của B quá lớn.

Cổng đề xuất cho PR của A: 0 lưới chồng trên bộ sinh 10 seed ở mọi pha (trừ ca lyon tự chồng, ghi tên); golden giống
từng byte; mẫu mất/thêm được đối chiếu với oracle số vòng quấn; đo thời gian của lưới được tô lại.

## 8. Câu hỏi cho chủ dự án

1. Duyệt A không, hay giữ mức chấp nhận của 2026-12-18 và chỉ làm C?
2. Nếu A: có chấp nhận còn lại loại lyon tự chồng (1 trên 20.000 lưới), hay muốn A+ với phí dò ở mọi lần cache trượt?
3. A đi trước hay sau WP-PATH-PERF2? Cả hai cùng chạm phần tessellation và cách tính công.
4. Nét bán trong suốt tự chồng có phải yêu cầu sản phẩm không? Nếu có, nên mở việc riêng cho B.

## 9. Chưa kiểm

- Chưa đo thời gian (không chạy phép đo độc quyền trên home1).
- Chưa phân loại 93 mẫu mất và 15 mẫu thêm của A: có thể là phần V0 phủ thừa ngoài biên, có thể là lyon phủ thiếu.
- GPU chỉ kiểm trên llvmpipe. GPU có độ chính xác snap khác 8 bit sẽ có tập ca khác.
- Hình UI là tám loại tự chọn, không phải thống kê từ ứng dụng thật.
- Mã thử của A chưa qua `WorkMeter`, giới hạn đỉnh/chỉ số của khung, hay review.
