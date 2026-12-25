# Ép hướng đoạn (`TextDirection`, ADR 0016 QĐ-15): có làm được trước khi cosmic-text hỗ trợ không?

Ngày 2026-12-25, issue #396. Khảo sát và bản thử trong test; **không mở API**.

## Kết luận

- **Tin mới:** cosmic-text đã nhận hướng đoạn từ ngoài: `Buffer::set_direction(Direction::{Auto, LeftToRight, RightToLeft})`, PR pop-os/cosmic-text#514, merge
  2026-06-27. Nó **chưa có trong bản phát hành nào**: bản mới nhất vẫn là 0.19.0 (2026-04-22), đúng bản đang ghim. Không cần gửi bản vá nữa.
- **Cách tạm làm được:** chèn LRM/RLM vào bản sao nội bộ của từng dòng cứng rồi ánh xạ chỉ số về chuỗi gốc. Con trỏ, `hit_test`, vùng chọn đúng trong mọi ca
  đã thử, trừ một chỗ hở ở khung rất hẹp.
- **Khuyến nghị: chờ bản cosmic-text kế tiếp**, không đưa cách tạm vào sản phẩm. Nếu cần sớm thì bản thử là điểm bắt đầu, và phải sửa ADR 0016 trước, vì
  QĐ-15 cấm chèn LRM/RLM. Lý do cấm (lệch chỉ số byte) giải được bằng ánh xạ; các rủi ro ở dưới thì còn.

## Bản 0.19.0

`ShapeLine::build` gọi `BidiInfo::new(line, None)` (`src/shape.rs:1348`). Kết quả shaping nằm trong trường riêng của `BufferLine`, không thay được từ ngoài.
Vậy chỉ còn cách đổi chuỗi đưa vào. LRM (U+200E) và RLM (U+200F) là ký tự có hướng mạnh, nên dấu đứng đầu dòng quyết định hướng của dòng đó.

## Bản thử

`src/text/caret/direction_trial.rs`, chỉ biên dịch trong test. Hai việc:

1. Chèn một dấu (3 byte) ở đầu mỗi dòng cứng, kể cả dòng trống, và dời span theo.
2. Dựng bảng điểm dừng bằng mã thật, bỏ điểm đứng trước dấu, trừ phần dời khỏi chỉ số. `caret_rect`, `hit_test`, `selection_rects` thật chạy trên bảng này.

| Kiểm | Kết quả |
|---|---|
| Ép đúng hướng tự dò: bảng điểm dừng và kích thước giống hệt khi không chèn (Latin, Do Thái, Ả Rập nối nét; 5 canh lề; có/không `max_width`; span đổi cỡ) | Đạt |
| `abc שלום` ép RTL, `שלום abc` ép LTR: vị trí đúng như tính tay | Đạt |
| Ép ngược hướng: con trỏ → `hit_test` → con trỏ về đúng chỗ; không ký tự nào mất | Đạt |
| Dòng trống theo hướng ép | Đạt |
| Chữ Hán, từ dài, dấu cách đầu dòng ở khung 17–80 dp: không thêm chỗ xuống dòng | Đạt |
| Khung hẹp hơn chính ký tự đầu | **Hở:** thừa một dòng trống |

## Rủi ro nếu đưa vào sản phẩm

| Phần | Rủi ro |
|---|---|
| Con trỏ | Chỉ trừ chỉ số là chưa đủ: cạnh cuối của dấu tạo thêm một chỗ đứng ở đầu dòng khi chữ đầu ngược hướng. Phải gán lại (bản thử có làm) |
| `hit_test` | Cùng nguyên nhân: không bỏ chỗ đứng đó thì bấm ở mép trái có thể trả về đầu dòng thay vì cuối chữ |
| Vùng chọn | Đúng khi bảng điểm dừng đúng. Mọi nơi khác đọc `glyph.start` (màu span, chọn font dự phòng, báo cáo glyph) cũng phải ánh xạ; bản thử chưa làm phần này |
| Chiều cao dòng | Dấu mang cỡ chữ của đoạn. Span nhỏ hơn ở đầu dòng phải phủ cả dấu, nếu không dòng có thể cao lên |
| Khung rất hẹp | Thừa một dòng trống, nên chiều cao sai |
| Bộ đếm và ngân sách | Thêm một glyph vô hình mỗi dòng cứng (`GlyphReport::glyphs`, chỗ trong ngân sách instance), phải lọc |
| Chi phí | Chép chuỗi mỗi lần shaping khi có ép hướng. Chưa đo |
| Vẽ | Chưa thử pixel |

## Khi cosmic-text ra bản mới

- Gọi `buffer.set_direction(..)` trong `shape_once`. Hướng cũng phải vào khoá bộ nhớ đệm (ADR 0016 QĐ-15).
- Bản đó cũng sửa lỗi mất chữ khi dòng chỉ có chữ RTL mà nền LTR và không có bề rộng (cùng PR #514), và sửa `Buffer::hit`.
- `empty_line_x` phải theo hướng ép, vì dòng trống không có glyph. Test của bản thử nêu sẵn kết quả cần có.
- Kiểm lại cả đường chữ: `main` của họ đã đổi `skrifa`, `harfrust`, `swash` và font dự phòng, nên vị trí glyph và golden có thể đổi.
- Xoá `direction_trial.rs`, giữ các ca kiểm và chạy chúng trên đường thật.
