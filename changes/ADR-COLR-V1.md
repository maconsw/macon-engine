# ĐỀ NGHỊ: vẽ emoji màu COLR v1

**Trạng thái:** bản nháp, chờ chủ dự án quyết. Chưa phải ADR, chưa có số. Ngày 2026-12-25, PR #437, issue #396.

## Bối cảnh

COLR v1 là định dạng emoji màu bằng nét vẽ và gradient, dùng trong bản COLRv1 của Noto Color Emoji. Thư viện engine đang dùng (swash) không
vẽ được nó, nên trước đây các emoji này để trống. Windows không gặp vì Segoe UI Emoji có kèm dữ liệu kiểu cũ (COLR v0).

## Đề nghị

Nhận COLR v1, vẽ trên CPU trong `src/text/colr.rs`, không thêm crate.

**Trong phạm vi:** gradient thẳng, tròn, quét; biến đổi; vùng cắt; lớp trộn; bảng màu 0.

**Ngoài phạm vi:**
- Emoji SVG: vẫn để trống và được đếm.
- Chọn bảng màu khác (sáng/tối).
- "Màu chữ" bên trong emoji: là xám cố định, giống COLR v0.
- Vẽ bằng GPU.

## Giới hạn

Font là dữ liệu bên ngoài, nên mỗi glyph có trần cứng. Vượt trần thì để trống và đếm ở `glyphs_unsupported`.

| Giới hạn | Giá trị | Để làm gì |
|---|---|---|
| Bước đi trong cây vẽ, tính cả mốc màu | 16384 | Font vài trăm byte có thể đòi 2^64 bước. `skrifa` 0.50 cũng dùng số này |
| Công tô (`MAX_WORK`) | 2^28 đơn vị | Chặn thời gian vẽ một glyph: khoảng nửa giây ở ca xấu nhất (ước từ một lượt đo thô trên laptop đang bận) |
| Lệnh vẽ cộng số điểm của nét | 2^18 | Chặn bộ nhớ |
| Lớp trộn lồng nhau | 16 | Chặn bộ nhớ |
| Cạnh ảnh | 1024 px | Bằng cạnh atlas màu |

## Cái giá

- Phải tự giữ khoảng 1000 dòng mã vẽ. Bộ đếm bước (`colr/walk.rs`) phải khớp cách đi của `skrifa` 0.40; có test so hai bên. Khi cosmic-text
  nâng `skrifa` lên 0.49 trở lên thì xoá được tệp này.
- Emoji được vẽ trên luồng vẽ, lần đầu gặp. Emoji lớn và nhiều chi tiết có thể làm khung đó chậm.
- Atlas màu cố định 1024×1024: khoảng 25 emoji cỡ 200 px cùng lúc là đầy, và khi đó mọi khung đều vẽ lại (`ISSUE-396.md`).

## Chưa kiểm

Chưa thử với bản Noto COLRv1 thật: máy build không có. Mới kiểm bằng font tự dựng. Số bước và công của emoji thật vì vậy là suy ra.

## Phương án khác

- **Chờ cosmic-text nâng `skrifa`:** không tốn công giữ mã, nhưng emoji kiểu này vẫn trống và chưa biết đến khi nào.
- **Thêm `skrifa` 0.50 riêng:** bỏ được bộ đếm bước, nhưng ứng dụng mang thêm một bản `skrifa`.

## Câu hỏi cho chủ dự án

1. **Có đưa tính năng này vào bản Beta không?** Có: ứng dụng dùng font Noto COLRv1 sẽ thấy emoji. Không: emoji đó để trống như trước, và
   không ai phải bảo trì phần mã này. Đề nghị: có, sau khi đã thử với font Noto thật.
2. **Có bắt buộc thử font Noto COLRv1 thật trước khi merge không?** Cần cho phép tải font đó về máy build (không đưa vào repo). Đề nghị: có.
3. **Emoji quá phức tạp thì để trống như hiện nay, hay vẽ hình một màu?** Đề nghị: để trống và đếm, vì hình một màu thường sai.
