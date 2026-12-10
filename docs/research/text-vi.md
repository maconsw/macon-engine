# WS-D: cosmic-text và tiếng Việt (spike)

Trạng thái: đã chạy trên **Windows 11 local** (203 face hệ thống). **Chưa chạy** trên Linux/macOS/CI.
Spike: `spikes/text-vi` (ngoài workspace). Phiên bản: `cosmic-text 0.19.0`, `unicode-normalization 0.1`. Shaping `Shaping::Advanced`, cỡ 16, line height 20 (đơn vị đo của cosmic-text, chưa quy đổi dp).

## Lệnh
```
cd spikes/text-vi
cargo test                      # 5 test
cargo run -q                    # bảng đo (sinh số liệu dưới đây)
cargo run -q --example fallback # font dự phòng
```

## Kết quả đo (họ font mặc định -> Segoe UI)

| Chuỗi | Glyph/cụm | `.notdef` | Bề rộng | Font |
|---|---|---|---|---|
| Ặ NFC (U+1EB6) | 1 | 0 | 10.3 | Segoe UI |
| Ặ NFD (A U+0323 U+0306) | 1 | 0 | 10.3 | Segoe UI |
| ữ NFC / NFD | 1 / 1 | 0 | 9.4 / 9.4 | Segoe UI |
| Đ / đ | 1 / 1 | 0 | 11.2 / 9.4 | Segoe UI |
| "Tiếng Việt" NFC / NFD | 10 / 10 | 0 | 71.1 / 71.1 | Segoe UI |
| "Nguyễn Thị Ánh Tuyết" | 20 | 0 | 157.5 | Segoe UI |
| Câu dài 66 ký tự | 66 | 0 | 473.5 | Segoe UI |
| Toàn bộ 178 chữ cái VN (thường + hoa, mỗi chữ có dấu là một ký tự NFC) | 178 | 0 | 1624.9 | Segoe UI |


Cùng bộ chuỗi với họ khác: Arial (Ặ 10.7, Đ 11.6, câu dài 479.7), Tahoma (Ặ 9.6, Đ 11.2, câu dài 480.7). Đủ bảng: `cargo run -q`.

## Phát hiện
- **NFC và NFD cho cùng số cụm và cùng bề rộng** (test `nfc_and_nfd_have_same_cluster_count_and_width`, sai số < 0.5). NFD được shaper ghép thành một cụm; không cần chuẩn hóa NFC trước khi vẽ để đo, nhưng nên chuẩn hóa ở tầng lưu/so sánh chuỗi (chưa thử con trỏ/chọn văn bản trên NFD, chưa nghiệm thu).
- **Không có `.notdef`** cho toàn bộ bộ chuỗi thử với Segoe UI, Arial, Tahoma.
- **Xuống dòng**: chuỗi dài, bề rộng 150 → nhiều dòng, không dòng nào vượt 150 (test `long_text_wraps_within_width`).
- **Font dự phòng** (`examples/fallback`): họ không tồn tại → Segoe UI. `Consolas` → tự dùng được. `MS Gothic` → trộn MS Gothic + Segoe UI (fallback theo từng glyph). `Wingdings` → trộn Wingdings + Segoe UI: các ký tự ASCII trong chuỗi bị vẽ bằng glyph biểu tượng, không `.notdef` nhưng **sai thị giác**; test `.notdef` không phát hiện lỗi loại này.
- Chưa thử: IME/Telex (thuộc input, ngoài phạm vi shaping), render ra ảnh và so mắt, font nhúng, hiệu năng shaping, Linux (không có font hệ thống trên runner trống ⇒ test sẽ fail ở `không tìm thấy font hệ thống nào`, đúng chủ ý — CI cần font nhúng hoặc cài font).

## Chuỗi lỗi
Không có chuỗi nào lỗi trên Windows với các font trên. Giới hạn đã biết: Wingdings ở trên.
