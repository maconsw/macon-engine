# ISSUE-466: font CFF có chương trình con lồng nhau làm treo

Kết luận: treo được, đã chặn. Mã ở `crates/macon-engine/src/text/nesting/cff.rs`, nối vào bộ chặn của issue #460
(`changes/ISSUE-460.md`).

## 1. Bằng chứng

Font dựng trong test (`nesting/test_cff.rs`): mười tầng chương trình con, mỗi tầng gọi tầng dưới 16 lần, tầng cuối rỗng. Bảng CFF dưới
1024 byte. Vẽ glyph đó cần khoảng 16^9 lời gọi. Bỏ bộ chặn thì test không xong trong hạn 20 giây, với cả chương trình con cục bộ lẫn
chung, cả CFF lẫn CFF2.

Vì sao: `read-fonts` 0.41 (bản mà swash 0.2.10 dùng qua `skrifa` 0.44) chỉ chặn độ sâu 10, không chặn tổng số lệnh.

## 2. Cách chặn

Một bộ đi charstring chạy trước khi giao glyph cho swash. Nó chỉ theo dõi những gì quyết định lệnh kế tiếp: ngăn xếp, số nét gợi ý,
nhóm biến thiên. Nó không tính toạ độ. Các đường được phủ:

| Đường | Xử lý |
|---|---|
| Chương trình con cục bộ và chung, FDSelect, CFF2 `blend`/`vsindex` | Đi theo như `read-fonts`, kể cả số còn sót ở đáy ngăn xếp |
| `endchar` kiểu cũ và `seac` | Đi vào cả hai glyph được ghép; ở CFF2 thì từ chối |
| Hinting của CFF | Mỗi mặt nạ tính thêm n²/4 với n nét gợi ý (tối đa 96) |
| Dựng hinting cho mọi Font DICT | Xét một lần cho mỗi font; quá trần thì tắt hinting cho font đó |
| Lớp COLR v0 trên nền CFF | Mọi lớp dùng chung một phần công |
| VARC trên nền CFF | Glyph của VARC bị từ chối như trước; tắt hinting tự động cho cả font |
| Bảng CFF không đọc được ở đây | Từ chối mọi glyph của font |

Trần: 1 048 576 đơn vị charstring cho một glyph được vẽ (một lệnh, một số hay một byte DICT là một đơn vị; một lời gọi thêm 8), và
65535 điểm dùng chung với nét `glyf`.

Phần này chỉ chạy khi glyph chưa có trong atlas. Glyph bị từ chối được nhớ, nên cỡ chữ khác không phải đi lại.

## 3. Font thật

Quét ngày 2026-12-26 bằng một test tạm (không commit), đi mọi glyph của mọi font có bảng CFF hay CFF2:

- laptop: các thư mục `/usr`, `/opt`, `/home`, `/var/lib`, `/snap`;
- máy dev: `C:\Windows\Fonts`, `C:\Users\Q`, `C:\Program Files`, `C:\Program Files (x86)`, `C:\ProgramData`, ổ `D:`. 99 tệp, bỏ
  bản trùng còn 76.

| Số đo | Kết quả |
|---|---|
| Mặt font | 374 (15 mặt là CFF2) |
| Glyph | 4 587 711 |
| Glyph bị từ chối | 0 |
| Font bị tắt hinting | 0 |
| Glyph mà `skrifa` vẽ nhiều điểm hơn số đếm được | 0 |
| Phần công lớn nhất của một glyph | 188 883 (STIXMathJax Shapes), tức còn dư khoảng 5,5 lần |
| Số điểm lớn nhất của một glyph | 2929 |

Hàng "nhiều điểm hơn số đếm được" là phép đối chiếu độc lập: bộ đi dừng sớm hơn bộ vẽ thật thì số này khác 0. `skrifa` ở phép đối
chiếu là bản 0.40 của cosmic-text, không phải bản 0.44 mà swash dùng.

**Đột biến.** 33 đột biến (bỏ cả bộ chặn, bỏ từng loại lời gọi, đếm lệch mặt nạ, sai hệ số bù của chỉ mục, bỏ FDSelect, `blend`,
`vsindex`, từng thành phần của glyph ghép, từng loại chi phí...): test đỏ 33 trên 33.

## 4. Còn hở

- Chưa đo chi phí của bộ đi với font CFF thường, và chưa đo thời gian của glyph nằm ngay dưới trần ở bản release.
- Bộ đi chép lại hành vi của `read-fonts` 0.41. Nâng swash thì phải so lại với bản mới và quét lại font thật.
- Đường COLR v1 của PR #437 không qua swash. Hàm `Outlines::spend` nay đếm cả CFF, nên cách ghép ở mục 4 của `changes/ISSUE-460.md` phủ
  luôn CFF.
