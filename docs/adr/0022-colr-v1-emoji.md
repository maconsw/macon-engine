# ADR 0022 — Emoji màu COLR v1: vẽ trên CPU, không thêm crate

- **Trạng thái: Chấp nhận 2026-12-25: chủ dự án giao Opus soát, chấp nhận.** Bốn quyết định của review: mục 6. Mã ở PR #437.
- **Issue:** #396. **Liên quan:** ADR 0016 (chữ), ADR 0015 (ngân sách tài nguyên).
- **Mốc mã:** nhánh `fix/text-followups` sau khi gộp `main` `fe7ee82e`; cosmic-text 0.19.0, `skrifa` 0.40.

## Tóm tắt cho chủ dự án

1. Có một kiểu font emoji (COLR v1, ví dụ bản mới của Noto Color Emoji) mà engine hiện để trống. Windows không bị, vì font emoji của Windows có kèm kiểu cũ.
2. Mã để vẽ kiểu này đã viết xong, không thêm thư viện nào, và không đổi cách vẽ các chữ và emoji khác.
3. Mỗi emoji có trần thời gian và bộ nhớ: quá phức tạp thì để trống và được đếm. Trần tính cho từng emoji, không cho cả khung. Hình ghép
   lồng nhau trong font cố tình phá cũng bị chặn, cả nét TrueType (issue #460) lẫn CFF (issue #466).
4. Cái giá: phải tự giữ khoảng 1200 dòng mã, và lần đầu gặp một emoji lớn có thể làm chậm khung hình đó.
5. Đã thử với hai bản Noto COLRv1 thật của Google: vẽ được mọi emoji, hình gần như trùng Chrome (mục 5).

## 1. Bối cảnh

COLR v1 mô tả emoji bằng nét, gradient và lớp trộn. Bộ rasterize đang dùng (swash) không vẽ được nó, nên trên `main` glyph chỉ có COLR v1 bị để
trống và đếm ở `Diagnostics::glyphs_unsupported`. Glyph có cả bản ghi v0 thì vẽ bằng lớp v0 (Segoe UI Emoji 1.70: đủ 3487 glyph).

cosmic-text 0.19 re-export `skrifa` (đi được cây vẽ), swash re-export `zeno` (tô được mặt nạ), nên không cần đổi `Cargo.toml`.

## 2. Quyết định

Vẽ COLR v1 trên CPU trong `src/text/colr.rs`, rồi đưa ảnh vào atlas màu như emoji bitmap.

- **Trong phạm vi:** gradient thẳng, tròn, quét; biến đổi; vùng cắt; lớp trộn; bảng màu 0.
- **Ngoài phạm vi:** emoji SVG (vẫn để trống và đếm); chọn bảng màu khác; vẽ bằng GPU. "Màu chữ" bên trong emoji là xám cố định, như COLR v0.
- Glyph có cả v0 và v1 vẫn dùng v0. Không có API mới.

Font là dữ liệu bên ngoài, nên mỗi glyph có trần cứng. Vượt trần thì để trống và đếm. **Trần tính theo từng glyph, không theo khung:** khung có
nhiều emoji mới thì thời gian cộng lại.

| Giới hạn | Giá trị | Để làm gì |
|---|---|---|
| Bước đi trong cây vẽ, tính cả mốc màu (`MAX_STEPS`) | 16384 | Font vài trăm byte có thể đòi 2^64 bước. `skrifa` 0.50 cũng dùng số này |
| Công tô (`MAX_WORK`) | 56 120 512 đơn vị | Chặn thời gian và bộ nhớ tạm. Bằng bốn lần glyph nặng nhất đo được ở 200 px (mục 5) |
| Lệnh vẽ cộng số điểm của nét (`MAX_COMMANDS`) | 2^18 | Chặn bộ nhớ |
| Bước lấy nét, cả emoji (`MAX_PAINT_STEPS`, `nesting.rs`) | 65 536 | Chặn glyph ghép lồng nhau. Từng nét vẫn theo trần 4096 của chữ thường |
| Điểm của nét, cả emoji (`MAX_PAINT_POINTS`, `nesting.rs`) | 2^19 | Chặn thời gian và bộ nhớ đọc nét. Từng nét vẫn theo trần 65 535 |
| Lớp trộn lồng nhau (`MAX_LAYERS`) | 16 | Chặn bộ nhớ |
| Cạnh ảnh (`MAX_SIDE`) | 1024 px | Bằng cạnh atlas màu |

- **Bước 16384 giữ nguyên.** Bước lớn nhất đo được ở font thật là 6688, dưới mức 8192 mà review đòi.
- **Công tăng theo bình phương của cỡ.** Glyph nặng nhất của Noto chạm trần ở khoảng 400 px (pixel vật lý); lớn hơn nữa thì nó để trống. Ở 512 px
  có 2 emoji trống (trong 3993 và 4012 của hai bản) (mục 5).
- **Bộ nhớ tạm không nằm trong sổ ngân sách.** Các lớp trộn và mặt nạ của một glyph tốn nhiều nhất khoảng 70 MiB (tính từ trần công: mỗi đơn vị nhiều
  nhất một byte, cộng khung gốc 16 MiB), rồi trả lại ngay khi vẽ xong. Với trần công cũ 2^28, số này là khoảng 256 MiB.
- **Glyph ghép lồng nhau: đã chặn.** `skrifa` đi glyph ghép sâu 32 tầng và chỉ kiểm số điểm khi đã đi hết, nên một font nhỏ từng có thể làm treo. Nay
  `Recorder::push_clip_glyph` gọi phép đếm của issue #460 trước khi lấy nét. Trần cho cả emoji phải cao hơn trần của chữ thường: một emoji thật của
  Noto có 75 904 điểm nét, quá 65 535. Test: `nested_clip_glyphs_of_a_colr_v1_paint_are_refused`,
  `the_clip_glyphs_of_one_emoji_share_a_larger_limit`. Nét CFF cũng được đếm, với một trần
  chung cho mọi nét của emoji: `the_cff_clip_glyphs_of_one_emoji_share_a_limit` (issue #466).

**Atlas màu đầy.** Atlas màu là 1024×1024, chứa khoảng 25 emoji cỡ 200 px. Cảnh cần nhiều hơn thì atlas bị xoá và nạp lại ở mọi khung. Để không vẽ lại
COLR v1 mỗi khung, `gpu/glyph_images.rs` giữ ảnh đã vẽ ở CPU:

- Chỉ giữ khi atlas vừa đầy, và chỉ glyph COLR v1. Emoji bitmap và chữ thường đi đường cũ.
- Trần 16 MiB, đủ khoảng 70 emoji cỡ 200 px. Phần vượt trần thì vẽ lại mỗi khung.
- Ghi vào sổ bộ nhớ dưới tên `macon.glyph_image`. Thả hết ngay ở khung đầu tiên mà atlas chứa đủ, hoặc khi ứng dụng bị ẩn lâu.
- Emoji không còn chỗ trong atlas vẫn thiếu trên màn hình và được đếm, như trước.
- Emoji bị từ chối (vượt trần, hỏng) được nhớ qua lần xoá atlas, nên không bị đọc lại mỗi khung
  (`a_full_colour_atlas_does_not_read_unsupported_glyphs_every_frame`).

**Màu trong gradient làm theo Chrome, không theo chữ của đặc tả (mục 6).** Đặc tả OpenType (bảng CPAL, "Interpolation of colors") đòi nội suy ở ánh sáng
tuyến tính với alpha nhân trước. Chrome cho kết quả khớp với nội suy ở sRGB đã mã hoá, alpha thẳng. Đo trên cả 4012 emoji của bản
v2026-09-24 ở 128 px (0 là trùng, 255 là khác hẳn; trung bình trên cả ô của emoji):

| Cách nội suy | Lệch trung bình của emoji lệch nhất | Emoji có chỗ lệch thấy rõ (khối 4×4 px lệch quá 32) |
|---|---|---|
| sRGB, alpha thẳng (chọn) | 1,24 | 2, mỗi emoji đúng một khối |
| sRGB, alpha nhân trước (mã cũ của PR này) | 3,41 | 2, mỗi emoji đúng một khối |
| Tuyến tính, alpha nhân trước (đặc tả) | 5,31 | 8 |

## 3. Phương án khác

| Phương án | Vì sao không chọn |
|---|---|
| Chờ cosmic-text nâng `skrifa` | Emoji vẫn trống, chưa biết đến khi nào. Nhánh `main` của cosmic-text (2026-12-15) mới cho `skrifa` tới 0.44. Bản mới cũng chỉ thay được bộ đếm bước, không thay phần tô |
| Thêm `skrifa` 0.50 riêng | Bỏ được bộ đếm bước, nhưng ứng dụng mang hai bản `skrifa` |
| Không làm | Không phải bảo trì gì, nhưng ứng dụng dùng font chỉ có COLR v1 không thấy emoji |

## 4. Hệ quả

- Phải giữ `colr.rs` và `colr/walk.rs` (khoảng 1200 dòng). Bộ đếm bước phải khớp cách đi của `skrifa` 0.40; có test so hai bên. Nâng `skrifa` lên bản tự
  chặn số bước (0.50 có) thì xoá được `walk.rs`.
- Emoji được vẽ trên luồng vẽ ở lần đầu gặp, nên khung đó có thể chậm: xem thời gian ở mục 5. Nhiều emoji mới trong cùng một khung thì cộng lại.
- Khi atlas màu đầy, bộ vẽ giữ thêm tới 16 MiB ảnh emoji ở CPU (mục 2).

## 5. Thử với font thật (2026-12-25)

Hai bản Noto COLRv1 chính thức của Google (OFL), để ngoài repo: v2.051 (3993 emoji) và v2026-09-24 (4012 emoji). Test
`every_glyph_of_a_real_font_is_drawn` vẽ mọi glyph gốc của bảng COLR ở 16, 32, 40, 64, 128, 160, 200 và 256 px.

- **Vẽ được hết:** 0 emoji bị từ chối, 0 lỗi, 0 panic, ở mọi cỡ trên và cả hai bản, với các trần ở mục 2.
- **Quét lại sau khi gộp phép đếm của #460:** kết quả như trên, 0 emoji bị từ chối ở cả tám cỡ.
- **Ở 512 px (ngoài yêu cầu):** mỗi bản có đúng 2 emoji để trống, đều vì trần công: glyph 2636 và 3811 của v2.051, 2637 và 3830 của v2026-09-24.
- **Chuỗi** (cờ, màu da, ZWJ): 110 chuỗi thử đều ra đúng một glyph màu.

Mức dùng lớn nhất so với trần:

| Trần | Lớn nhất | Phần của trần | Glyph (v2.051 / v2026-09-24) |
|---|---|---|---|
| Bước, 16384 | 6688 | 41% | 3811 / 3830 |
| Công ở 200 px, 56 120 512 | 14 030 128 | 25% | 2636 / 2637 |
| Công ở 256 px, 56 120 512 | 22 792 879 | 41% | 2636 / 2637 |
| Công ở 512 px, 56 120 512 | 90 457 694 | **161%** | 2636 / 2637 |
| Bước lấy nét, 65 536 | 3282 | 5% | 3811 / 3830 |
| Điểm của nét, 2^19 | 75 904 | 14% | 3960 / 3979 |
| Lệnh, 2^18 | 62 982 | 24% | 3960 / 3979 |
| Lớp, 16 | 5 | 31% | 3811 / 3830 |
| Cạnh ở 256 px, 1024 | 304 | 30% | 4005 / 4024 |

Thời gian mỗi emoji, bản release, một luồng, đo một lượt trên laptop **đang bận** (tải khoảng 7 tới 11): chỉ để biết cỡ độ lớn.
Mỗi ô ghi hai bản font.

| Cỡ | Trung vị (ms) | p99 (ms) | Lớn nhất (ms) |
|---|---|---|---|
| 16 px | 0,13 / 0,11 | 1,3 / 0,87 | 7,0 / 6,9 |
| 32 px | 0,18 / 0,18 | 1,1 / 0,78 | 11,2 / 5,1 |
| 40 px | 0,27 / 0,17 | 2,0 / 0,85 | 12,4 / 5,2 |
| 64 px | 0,51 / 0,27 | 1,5 / 1,4 | 7,7 / 7,3 |
| 128 px | 0,70 / 0,68 | 2,7 / 2,6 | 8,5 / 8,9 |
| 160 px | 1,0 / 0,97 | 5,6 / 3,6 | 15,9 / 10,3 |
| 200 px | 1,9 / 1,4 | 8,8 / 5,4 | 25,0 / 12,7 |
| 256 px | 2,6 / 2,3 | 10,1 / 7,9 | 19,5 / 20,5 |

Ngưỡng của review ở 40, 160 và 200 px: p99 không quá 8 ms, lớn nhất không quá 33 ms. **Mọi ô đạt, trừ một:** p99 ở 200 px của bản v2.051 là 8,8 ms.
Lượt đo 25 phút trước đó, cùng mã vẽ và chỉ khác trần công, cho 5,1 / 5,7 ms (lớn nhất 13,2 / 14,1 ms). Đo lại ở 200 px sau khi gộp phép đếm của #460:

| Bản font | Tải máy trước → sau lượt đo | p99 (ms) | Lớn nhất (ms) |
|---|---|---|---|
| v2.051 | 10,9 → 6,7 | 6,3 | 19,2 |
| v2.051 | 2,98 → 3,69 | 7,0 | 14,1 |
| v2026-09-24 | 5,8 → 4,2 | 6,4 | 17,2 |
| v2026-09-24 | 2,77 → 7,04 | **12,8** | 31,9 |

v2.051 đạt khi máy gần rảnh. v2026-09-24 **chưa có lượt nào ở máy rảnh**: lượt vượt ngưỡng bị việc khác chen vào giữa chừng; ba lượt khác của bản này
đều dưới 8 ms.

**Đúng hình:** so từng glyph với Chrome 159 (bộ vẽ Skia) trên cùng máy, ở 128 px. So trung bình từng khối 4×4 px để bỏ qua khác biệt khử răng cưa.
Cả hai bản font cho cùng kết quả: lệch trung bình của một emoji có trung vị 0,25, p99 0,70, lớn nhất 1,24 (thang 255). Chỉ hai emoji có một khối
lệch quá 32 (lớn nhất 54): hai lá cờ có huy hiệu rất nhỏ, nơi nhiều hình chồng nhau trong một pixel. Lưới 110 emoji không có khối nào lệch quá 32.
Lần so đầu tiên lộ ra một lỗi, đã sửa: gradient có mốc trong suốt bị mất màu của mốc đó (bảng ở mục 2).

**Chưa kiểm chứng:** máy thật trên màn hình; font COLR v1 khác Noto; thời gian của bản v2026-09-24 trên máy rảnh.

## 6. Quyết định của review (2026-12-25)

| # | Câu hỏi | Quyết định |
|---|---|---|
| 1 | Nhận tính năng này, tự giữ khoảng 1200 dòng mã? | **Có**, khi đủ điều kiện merge: font thật (mục 5), atlas màu đầy không vẽ lại mỗi khung (mục 2), ADR nêu đúng giới hạn |
| 2 | Bắt buộc thử với font Noto thật? | **Có**. Đã thử (mục 5) |
| 3 | Emoji quá phức tạp: vẽ hình một màu thay vì để trống? | **Không**: để trống và đếm, như emoji SVG |
| 4 | Màu của gradient có mốc trong suốt: theo Chrome hay theo đặc tả? | **Theo Chrome** |

**Lý do của quyết định 4.** Lệch so với Chrome của emoji lệch nhất, ở 128 px, thang 255: 1,24 nếu
làm theo Chrome; 5,31 nếu làm theo đặc tả (bảng ở mục 2). Theo đặc tả thì vài emoji, ví dụ 🎃, khác Chrome thấy rõ.
