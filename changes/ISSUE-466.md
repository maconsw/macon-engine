# ISSUE-466: font CFF có chương trình con lồng nhau làm treo

Kết luận: treo được, đã chặn. Mã ở `crates/macon-engine/src/text/nesting/cff.rs`, nối vào bộ chặn của issue #460
(`changes/ISSUE-460.md`).

## 1. Bằng chứng

Font dựng trong test (`nesting/test_cff.rs`): mười tầng chương trình con, mỗi tầng gọi tầng dưới 16 lần, tầng cuối rỗng. Bảng CFF dưới
1024 byte. Vẽ glyph đó cần khoảng 16^9 lời gọi. Bỏ bộ chặn thì test không xong trong hạn 20 giây, với cả chương trình con cục bộ lẫn
chung, cả CFF lẫn CFF2.

Vì sao: `read-fonts` 0.41 (bản mà swash 0.2.10 dùng qua `skrifa` 0.44) chỉ chặn độ sâu 10, không chặn tổng số lệnh.

Lượt review sau tìm thêm các đường lách, tất cả đã dựng thành font trong `nesting/cff_tests.rs`. Trước khi sửa, 7 test quá hạn 20 giây, 1
test để trống chữ lành:

| Đường | Vì sao lọt | Test |
|---|---|---|
| Private DICT khai hai lần, lần đầu có cỡ âm | Bộ đếm coi là hỏng nên cho qua; `skrifa` lấy lần khai sau và vẽ. Lách cả phần xét hinting | `only_the_last_private_dict_counts`, `a_replaced_private_dict_does_not_keep_hinting_on` |
| `blend` 0 giá trị đích, 65535 vùng không có trục | Tính giá 0, trong khi `read-fonts` đi hết các vùng ở mỗi lệnh | `a_blend_without_targets_pays_for_every_region` |
| Nhiều `FontMatrix` trong một DICT dài | Mỗi lệnh đọc lại DICT, nên chi phí là bậc hai; Top DICT không có trần | `font_matrices_do_not_make_dicts_quadratic` |
| Nhiều nét CFF trong một emoji COLR v1 | Mỗi nét có trần riêng, không có trần tổng | `the_cff_clip_glyphs_of_one_emoji_share_a_limit` |
| Lệnh lạ dưới COLR v1 | Đường này chạy `read-fonts` 0.37, không xoá ngăn xếp ở lệnh lạ | `unknown_operators_keep_the_stack_under_a_colr_v1_paint` |
| `endchar` ghép lồng nhau dưới COLR v1 | Bản 0.37 cho lồng, bản 0.41 báo lỗi | `nested_accented_characters_under_a_colr_v1_paint_are_refused` |
| Font có `glyf` tốt kèm bảng CFF hỏng | Không phải lách: bị để trống oan | `a_cff_table_beside_good_glyf_outlines_is_ignored` |

## 2. Cách chặn

Một bộ đi charstring chạy trước khi giao glyph cho bộ vẽ. Nó chỉ theo dõi những gì quyết định lệnh kế tiếp: ngăn xếp, số nét gợi ý,
nhóm biến thiên. Nó không tính toạ độ. **Chỗ nào nó không đọc được thì glyph bị từ chối**, kể cả khi `read-fonts` cũng báo lỗi ở đó: glyph
ấy đằng nào cũng không vẽ được, nhưng nay được đếm ở `glyphs_unsupported`.

| Đường | Xử lý |
|---|---|
| Chương trình con cục bộ và chung, FDSelect, CFF2 `blend`/`vsindex` | Đi theo như `read-fonts`, kể cả số còn sót ở đáy ngăn xếp |
| `endchar` kiểu cũ và `seac` | Đi vào cả hai glyph được ghép; ghép lồng nhau và ghép trong CFF2 thì từ chối |
| DICT | Dài nhất 65536 byte; mỗi `FontMatrix` tính thêm cả cỡ DICT; Top DICT có phần công riêng |
| Hinting của CFF | Mỗi mặt nạ (`hintmask`, `cntrmask`) tính thêm 64 + n²/4 với n nét gợi ý (tối đa 96). Phần 64 là giá dựng lại `HintMap`, có cả khi n = 0; là ước lượng, đo thô ở mục 3 |
| Dựng hinting cho mọi Font DICT | Xét một lần cho mỗi font; quá trần hoặc có DICT không đọc được thì tắt hinting cho font đó |
| Lớp COLR v0 trên nền CFF | Mọi lớp dùng chung một phần công |
| Nét của COLR v1 trên nền CFF | Mỗi nét phải vừa trần theo luật của cả hai bản `read-fonts` (0.37 và 0.41), tính theo bản tốn hơn; cả emoji chung một trần 2^22 |
| VARC trên nền CFF | Glyph của VARC bị từ chối như trước; tắt hinting tự động cho cả font |
| Font có `glyf` đọc được | Không xét bảng CFF: cả hai bản `skrifa` chọn `glyf` trước, với cùng điều kiện đọc |
| Bảng CFF không đọc được ở đây, và không có `glyf` | Từ chối mọi glyph của font |

Trần: 1 048 576 đơn vị charstring cho một glyph được vẽ (một lệnh, một số, một byte DICT hay một vùng mà `blend` đi qua là một đơn vị; một
lời gọi thêm 8), và 65535 điểm dùng chung với nét `glyf`.

Phần này chỉ chạy khi glyph chưa có trong atlas. Glyph bị từ chối được nhớ, nên cỡ chữ khác không phải đi lại.

## 3. Font thật và font ngẫu nhiên

Quét lại ngày 2026-12-26 sau khi mỗi mặt nạ tính thêm 64 đơn vị (`acfe89b7`), bằng một test tạm (không commit), đi mọi glyph theo luật của cả
hai bản `read-fonts`. Nguồn: các thư mục `/usr`, `/opt`, `/home`, `/var/lib`, `/snap` của laptop, và 76 tệp CFF không trùng nhau của máy dev.

| Số đo | Kết quả |
|---|---|
| Mặt font | 229 (5 mặt là CFF2), đã bỏ tệp trùng nội dung |
| Glyph | 2 939 592 |
| Glyph bị từ chối, theo luật 0.41 và 0.37 | 0 và 0 |
| Font bị tắt hinting | 0 |
| Glyph mà `skrifa` 0.40 vẽ nhiều điểm hơn số đếm được | 0 |
| Phần công lớn nhất của một glyph | 211 539 (glyph 48 của `STIXMathJax_Shapes-Regular.otf`), tức trần gấp khoảng 5,0 lần |
| Font nặng thứ nhì | 55 772 (glyph 61777 của `NotoSerifCJK-Bold.ttc`), trần gấp khoảng 19 lần |
| Số điểm lớn nhất của một glyph | 2929 |

Trước khi có phần 64, glyph nặng nhất cũng là glyph đó, với 188 883 đơn vị (trần gấp khoảng 5,5 lần). Không glyph nào bị từ chối nên giữ
nguyên trọng số 64.

Lượt quét đầu tiên, trước mọi sửa đổi của lượt review, có 374 mặt và 4 587 711 glyph, cũng 0 bị từ chối. Chưa rõ vì sao lượt này ít mặt
hơn; có thể do nay bỏ tệp trùng ở cả laptop.

**Đo thô thời gian vẽ font độc.** swash 0.2.10, bản release, trên laptop đang có thể bận việc khác, lấy lần nhanh nhất trong 2 hoặc 3 lần.
Chỉ là ước lượng; phép đo đúng cách còn nợ.

| Glyph | Phần công | Thời gian, có hinting |
|---|---|---|
| 1 triệu `cntrmask`, không nét gợi ý | Nay bị từ chối; trước `acfe89b7` được nhận | khoảng 80 ms (không hinting: 9 ms) |
| 16 130 `cntrmask`, không nét gợi ý: nhiều nhất còn được nhận | 1 048 469 | khoảng 1,3 ms |
| 3246 `cntrmask`, 32 nét gợi ý, cỡ chữ 200: chậm nhất trong các tổ hợp mặt nạ đã thử | 1 048 543 | khoảng 6,5 ms |
| 65 000 lệnh dời bút, không mặt nạ (đối chứng) | 130 017 | khoảng 1,2 ms |

Các tổ hợp đã thử: `hintmask` và `cntrmask`; 0, 1, 4, 8, 16, 32, 64, 96 nét gợi ý xếp lên hoặc xuống; sau mặt nạ là không gì, dời bút hay
đường thẳng; cỡ 32 và 200. Tính trên một đơn vị công, lệnh dời bút (khoảng 9 ns) còn đắt hơn mặt nạ (nhiều nhất khoảng 6 ns), nên 6,5 ms
không phải là cận trên cho mọi glyph được nhận.

**Fuzz** (`nesting/fuzz_tests.rs`): font CFF, CFF2 ngẫu nhiên có hạt giống. Cùng byte vào bộ đếm, vào swash (`skrifa` 0.44) và vào `skrifa` 0.40.
Bộ đếm cho qua thì bộ vẽ phải xong trong hạn; swash vẽ được mà bộ đếm coi là hỏng thì test đỏ. Bộ test chạy 3000 font. Trên mã trước khi sửa
nó báo 4 lệch. Lượt dài một phút sau khi sửa: khoảng 1 triệu font, 0 lệch, font được nhận chậm nhất 12 ms. Khoảng 8% số font được nhận;
phần còn lại hỏng hoặc quá trần.

**Đột biến.** 33 đột biến của bản đầu đều làm test đỏ; không chạy lại sau lượt sửa này. Lượt sửa có 11 đột biến mới (đọc số âm, giá của vùng
biến thiên, giá của `FontMatrix`, trần DICT, ba luật riêng của bản 0.37, trần chung của emoji, bỏ qua CFF khi có `glyf`, INDEX cụt, xét
hinting): đỏ 11 trên 11.

## 4. Còn hở

- Chưa đo chi phí của bộ đi với font CFF thường. Thời gian của glyph nằm ngay dưới trần mới đo thô, và chỉ với mặt nạ (mục 3).
- Bộ đi chép lại hành vi của `read-fonts` 0.37 và 0.41. Nâng swash hoặc cosmic-text thì phải so lại với bản mới và quét lại font thật.
- Fuzz hiếm khi sinh font gần trần; các font đó do test dựng tay phủ.
- Font có CFF2 không đọc được kèm một bảng CFF tốt vẫn bị để trống, dù `skrifa` dùng được bảng CFF. Chiều ngược lại cũng vậy: CFF2 tốt
  kèm một bảng CFF không đọc được thì để trống, vì bộ đếm đòi mọi bảng CFF có trong font phải đọc được (`Outlines::spend`).
