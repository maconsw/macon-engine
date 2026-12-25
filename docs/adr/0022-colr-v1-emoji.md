# ADR 0022 — Emoji màu COLR v1: vẽ trên CPU, không thêm crate

- **Trạng thái: ĐỀ NGHỊ (Đề xuất) — 2026-12-25. Chưa duyệt; chờ chủ dự án trả lời ba câu ở mục 5.** Mã đã có ở PR nháp #437, chưa merge.
- **Issue:** #396. **Liên quan:** ADR 0016 (chữ), ADR 0015 (ngân sách tài nguyên).
- **Mốc mã:** nhánh `fix/text-followups` sau khi gộp `main` `fe7ee82e`; cosmic-text 0.19.0, `skrifa` 0.40.

## Tóm tắt cho chủ dự án

1. Có một kiểu font emoji (COLR v1, ví dụ bản mới của Noto Color Emoji) mà engine hiện để trống. Windows không bị, vì font emoji của Windows có kèm kiểu cũ.
2. Mã để vẽ kiểu này đã viết xong, không thêm thư viện nào, và không đổi cách vẽ các chữ và emoji khác.
3. Font hỏng hoặc cố tình phá không làm treo ứng dụng: emoji quá phức tạp thì để trống và được đếm.
4. Cái giá: phải tự giữ khoảng 1200 dòng mã, và lần đầu gặp một emoji lớn có thể làm chậm khung hình đó.
5. Chưa thử với font Noto thật, mới thử với font tự dựng. Đề nghị: thử font thật trước, đạt thì nhận.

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
| Công tô (`MAX_WORK`) | 2^28 đơn vị | Chặn thời gian: khoảng nửa giây một glyph ở ca xấu nhất (ước từ một lượt đo thô trên laptop đang bận) |
| Lệnh vẽ cộng số điểm của nét (`MAX_COMMANDS`) | 2^18 | Chặn bộ nhớ |
| Lớp trộn lồng nhau (`MAX_LAYERS`) | 16 | Chặn bộ nhớ |
| Cạnh ảnh (`MAX_SIDE`) | 1024 px | Bằng cạnh atlas màu |

## 3. Phương án khác

| Phương án | Vì sao không chọn |
|---|---|
| Chờ cosmic-text nâng `skrifa` | Emoji vẫn trống, chưa biết đến khi nào. Nhánh `main` của cosmic-text (2026-12-15) mới cho `skrifa` tới 0.44. Bản mới cũng chỉ thay được bộ đếm bước, không thay phần tô |
| Thêm `skrifa` 0.50 riêng | Bỏ được bộ đếm bước, nhưng ứng dụng mang hai bản `skrifa` |
| Không làm | Không phải bảo trì gì, nhưng ứng dụng dùng font chỉ có COLR v1 không thấy emoji |

## 4. Hệ quả

- Phải giữ `colr.rs` và `colr/walk.rs` (khoảng 1200 dòng). Bộ đếm bước phải khớp cách đi của `skrifa` 0.40; có test so hai bên. Nâng `skrifa` lên bản tự
  chặn số bước (0.50 có) thì xoá được `walk.rs`.
- Emoji được vẽ trên luồng vẽ ở lần đầu gặp, nên khung đó có thể chậm. Chưa có số đo với emoji thật.
- Atlas màu cố định 1024×1024: khoảng 25 emoji cỡ 200 px cùng lúc là đầy, và khi đó mọi khung đều vẽ lại. Lỗi có từ trước với mọi loại emoji màu, nhưng COLR
  v1 làm nó đắt hơn (`changes/ISSUE-396.md` mục 1).

**Chưa kiểm chứng:** bản Noto COLRv1 thật. Hai máy build không có font này, nên số bước và công tô của emoji thật là suy ra.

## 5. Còn mở — chủ dự án quyết

| # | Câu hỏi | Nếu có | Nếu không | Khuyến nghị |
|---|---|---|---|---|
| 1 | Đưa tính năng này vào bản Beta? | Ứng dụng dùng font chỉ có COLR v1 thấy emoji | Emoji đó để trống như trước, không ai phải bảo trì mã này | **Có**, khi câu 2 đã đạt |
| 2 | Bắt buộc thử font Noto COLRv1 thật trước khi merge? | Cần cho phép tải font đó về máy build; không đưa vào repo | Merge ngay, rủi ro emoji thật bị sai hình hoặc vượt trần | **Có** |
| 3 | Emoji quá phức tạp: vẽ hình một màu thay vì để trống? | Có hình, nhưng thường là khối đặc sai hình | Để trống và đếm, như SVG | **Không**: để trống và đếm |
