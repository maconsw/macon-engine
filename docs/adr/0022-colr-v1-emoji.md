# ADR 0022 — Emoji màu COLR v1: vẽ trên CPU, không thêm crate

- **Trạng thái: ĐỀ NGHỊ (Đề xuất) — 2026-12-25. Chưa duyệt; chờ chủ dự án trả lời các câu ở mục 6.** Mã đã có ở PR nháp #437, chưa merge.
- **Issue:** #396. **Liên quan:** ADR 0016 (chữ), ADR 0015 (ngân sách tài nguyên).
- **Mốc mã:** nhánh `fix/text-followups` sau khi gộp `main` `fe7ee82e`; cosmic-text 0.19.0, `skrifa` 0.40.

## Tóm tắt cho chủ dự án

1. Có một kiểu font emoji (COLR v1, ví dụ bản mới của Noto Color Emoji) mà engine hiện để trống. Windows không bị, vì font emoji của Windows có kèm kiểu cũ.
2. Mã để vẽ kiểu này đã viết xong, không thêm thư viện nào, và không đổi cách vẽ các chữ và emoji khác.
3. Font hỏng hoặc cố tình phá không làm treo ứng dụng: emoji quá phức tạp thì để trống và được đếm.
4. Cái giá: phải tự giữ khoảng 1200 dòng mã, và lần đầu gặp một emoji lớn có thể làm chậm khung hình đó.
5. Đã thử với hai bản Noto COLRv1 thật của Google: vẽ được mọi emoji, hình gần như trùng Chrome (mục 5). Đề nghị: nhận.

## 1. Bối cảnh

COLR v1 mô tả emoji bằng nét, gradient và lớp trộn. Bộ rasterize đang dùng (swash) không vẽ được nó, nên trên `main` glyph chỉ có COLR v1 bị để
trống và đếm ở `Diagnostics::glyphs_unsupported`. Glyph có cả bản ghi v0 thì vẽ bằng lớp v0 (Segoe UI Emoji 1.70: đủ 3487 glyph).

cosmic-text 0.19 re-export `skrifa` (đi được cây vẽ), swash re-export `zeno` (tô được mặt nạ), nên không cần đổi `Cargo.toml`.

## 2. Quyết định đề nghị

Vẽ COLR v1 trên CPU trong `src/text/colr.rs`, rồi đưa ảnh vào atlas màu như emoji bitmap.

- **Trong phạm vi:** gradient thẳng, tròn, quét; biến đổi; vùng cắt; lớp trộn; bảng màu 0.
- **Ngoài phạm vi:** emoji SVG (vẫn để trống và đếm); chọn bảng màu khác; vẽ bằng GPU. "Màu chữ" bên trong emoji là xám cố định, như COLR v0.
- Glyph có cả v0 và v1 vẫn dùng v0. Không có API mới.

Font là dữ liệu bên ngoài, nên mỗi glyph có trần cứng. Vượt trần thì để trống và đếm.

| Giới hạn | Giá trị | Để làm gì |
|---|---|---|
| Bước đi trong cây vẽ, tính cả mốc màu (`MAX_STEPS`) | 16384 | Font vài trăm byte có thể đòi 2^64 bước. `skrifa` 0.50 cũng dùng số này |
| Công tô (`MAX_WORK`) | 2^28 (268 435 456) đơn vị | Chặn thời gian: khoảng nửa giây một glyph ở ca xấu nhất (ước từ một lượt đo thô trên laptop đang bận) |
| Lệnh vẽ cộng số điểm của nét (`MAX_COMMANDS`) | 2^18 | Chặn bộ nhớ |
| Lớp trộn lồng nhau (`MAX_LAYERS`) | 16 | Chặn bộ nhớ |
| Cạnh ảnh (`MAX_SIDE`) | 1024 px | Bằng cạnh atlas màu |

**Màu trong gradient làm theo Chrome, không theo chữ của đặc tả.** Đặc tả OpenType (bảng CPAL, "Interpolation of colors") đòi nội suy ở ánh sáng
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
- Atlas màu cố định 1024×1024: khoảng 25 emoji cỡ 200 px cùng lúc là đầy, và khi đó mọi khung đều vẽ lại. Lỗi có từ trước với mọi loại emoji màu, nhưng COLR
  v1 làm nó đắt hơn (`changes/ISSUE-396.md` mục 1).

## 5. Thử với font thật (2026-12-25)

Hai bản Noto COLRv1 chính thức của Google (OFL), để ngoài repo: v2.051 (3993 emoji) và v2026-09-24 (4012 emoji). Test
`every_glyph_of_a_real_font_is_drawn` vẽ mọi glyph gốc của bảng COLR ở 16, 32, 64, 128 và 256 px.

- **Vẽ được hết:** 0 emoji bị từ chối, 0 lỗi, 0 panic, ở mọi cỡ trên và cả hai bản. Không phải nới trần nào.
- **Chuỗi** (cờ, màu da, ZWJ): 110 chuỗi thử đều ra đúng một glyph màu.

Mức dùng lớn nhất so với trần:

| Trần | Lớn nhất | Phần của trần | Glyph (v2.051 / v2026-09-24) |
|---|---|---|---|
| Bước, 16384 | 6688 | 41% | 3811 / 3830 |
| Công ở 128 px, 2^28 | 5 789 034 | 2,2% | 2636 / 2637 |
| Công ở 256 px, 2^28 | 22 792 879 | 8,5% | 2636 / 2637 |
| Lệnh, 2^18 | 62 982 | 24% | 3960 / 3979 |
| Lớp, 16 | 5 | 31% | 3811 / 3830 |
| Cạnh ở 256 px, 1024 | 304 | 30% | 4005 / 4024 |

Thời gian mỗi emoji, bản release, một luồng, đo một lượt trên laptop **đang bận** (tải khoảng 5 tới 8): chỉ để biết cỡ độ lớn.
Mỗi ô ghi hai bản font.

| Cỡ | Trung vị (ms) | p99 (ms) | Lớn nhất (ms) |
|---|---|---|---|
| 16 px | 0,09 / 0,09 | 0,7 / 0,7 | 5,4 / 5,4 |
| 32 px | 0,15 / 0,15 | 1,0 / 0,9 | 6,4 / 6,3 |
| 64 px | 0,33 / 0,28 | 1,4 / 1,3 | 6,6 / 7,3 |
| 128 px | 0,68 / 0,82 | 2,6 / 2,9 | 9,0 / 9,1 |
| 256 px | 2,2 / 2,3 | 7,4 / 7,6 | 16,8 / 18,0 |

**Đúng hình:** so từng glyph với Chrome 159 (bộ vẽ Skia) trên cùng máy, ở 128 px. So trung bình từng khối 4×4 px để bỏ qua khác biệt khử răng cưa.
Cả hai bản font cho cùng kết quả: lệch trung bình của một emoji có trung vị 0,25, p99 0,70, lớn nhất 1,24 (thang 255). Chỉ hai emoji có một khối
lệch quá 32 (lớn nhất 54): hai lá cờ có huy hiệu rất nhỏ, nơi nhiều hình chồng nhau trong một pixel. Lưới 110 emoji không có khối nào lệch quá 32.
Lần so đầu tiên lộ ra một lỗi, đã sửa: gradient có mốc trong suốt bị mất màu của mốc đó (bảng ở mục 2).

**Chưa kiểm chứng:** máy thật trên màn hình; font COLR v1 khác Noto; thời gian trên máy rảnh.

## 6. Còn mở — chủ dự án quyết

| # | Câu hỏi | Nếu có | Nếu không | Khuyến nghị |
|---|---|---|---|---|
| 1 | Đưa tính năng này vào bản Beta? | Ứng dụng dùng font chỉ có COLR v1 thấy emoji | Emoji đó để trống như trước, không ai phải bảo trì mã này | **Có**: điều kiện thử font thật đã đạt (mục 5) |
| 2 | Màu gradient theo Chrome thay vì theo chữ của đặc tả? | Emoji giống trên Chrome | Đúng đặc tả, nhưng vài emoji (ví dụ 🎃) khác Chrome thấy rõ | **Có** |
| 3 | Emoji quá phức tạp: vẽ hình một màu thay vì để trống? | Có hình, nhưng thường là khối đặc sai hình | Để trống và đếm, như SVG | **Không**: để trống và đếm. Chưa emoji Noto nào rơi vào ca này |
