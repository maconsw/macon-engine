# Clipboard văn bản trên Windows 11 — kiểm tay (E-TXT4)

- **Trạng thái: CẦN KIỂM TAY.** Chưa ai chạy thủ tục dưới đây trên cửa sổ thật. Chưa làm nghĩa là chưa kiểm, không phải đã đạt.
- Hợp đồng: ADR 0016 QĐ-8 (API, cổng cử chỉ + focus, giới hạn 16 MiB) và QĐ-9 (`arboard` 3.7, ngoại lệ BSL-1.0 cho `clipboard-win`, `error-code`).
- Test tự động (CPU, mọi nền, không chạm clipboard hệ thống): logic thuần ở `crates/macon-engine/src/runtime/clipboard.rs` (cổng cử chỉ/focus, lần cuối thắng, `TooLarge`, chuẩn hoá rỗng/quá lớn, `Debug` không lộ nội dung), đổi lỗi `arboard` ở `src/platform/clipboard.rs` (không tạo `arboard::Clipboard`), và `tests/headless_clipboard.rs` (clipboard bộ nhớ của headless). Lời gọi `arboard` thật trong `Runner::dispatch` chỉ kiểm được bằng tay.

## Thủ tục

Máy Windows 11 có màn hình. Chạy:

```sh
cargo run -p macon-engine --example clipboard_probe
```

Phím trong cửa sổ `Macon clipboard probe` (xem `//!` của `examples/clipboard_probe.rs`): `C` chép chuỗi Việt NFD, `L` chép 10 MiB, `V` hoặc nhả chuột giữa để dán, `T` đọc từ hẹn giờ 1 s, `Esc` thoát.

| # | Bước | Kỳ vọng | Kết quả |
|---|---|---|---|
| 1 | Nhấn `C`, dán vào Notepad | Notepad hiện "Tiếng Việt tổ hợp" đúng dấu | Cần kiểm tay |
| 2 | Trong Notepad gõ/chép lại đúng chuỗi ở bước 1 (chép từ chính Notepad), về cửa sổ probe nhấn `V` | In `đúng chuỗi NFD đã chép: true`; hex đầu bắt đầu `54 69 65 cc 82 cc 81` (byte giữ nguyên, Windows không chuẩn hoá sang NFC) | Cần kiểm tay |
| 3 | Chép một đoạn tiếng Việt dựng sẵn (NFC) từ Notepad, nhấn `V` | In đúng độ dài byte UTF-8 của đoạn đó | Cần kiểm tay |
| 4 | Nhấn `L` rồi `V` | In `dán 10485760 byte sau …`; thời gian < 1 s; cửa sổ không treo (kéo được ngay sau đó) | Cần kiểm tay |
| 5 | Nhấn `L`, dán vào Notepad | Notepad nhận 10 MiB (có thể chậm do Notepad) | Cần kiểm tay |
| 6 | Nhấn `T`, chờ 1 s | In `NotAllowed` (hẹn giờ không phải cử chỉ) | Cần kiểm tay |
| 7 | Nhả chuột giữa trong cửa sổ | Như `V`: in nội dung clipboard | Cần kiểm tay |
| 8 | Clipboard đang chứa ảnh (chụp màn hình bằng Win+Shift+S), nhấn `V` | In `NotText` | Cần kiểm tay |
| 9 | Clipboard rỗng/chuỗi rỗng, nhấn `V` | In `NotText` | Cần kiểm tay |
| 10 | Nhấn `T`, chuyển focus sang cửa sổ khác trước 1 s | In `focus: false` rồi `NotAllowed` | Cần kiểm tay |

Ghi kết quả vào cột cuối (kèm ngày, bản Windows, commit), dán nguyên văn dòng in của probe nếu khác kỳ vọng.

## Điều chưa kiểm

- Hành vi khi tiến trình khác giữ clipboard lâu (`arboard` thử mở lại vài lần cách 5 ms trên Windows, rồi trả `ClipboardOccupied`, engine đổi thành `ClipboardError::Os`).
- Linux X11/XWayland, macOS: chưa mở cửa sổ thật nào.
- Chép bằng `set_clipboard_text` ngay trước khi app thoát: trên Windows nội dung do hệ điều hành giữ; trên X11 có thể mất nếu không có clipboard manager.
