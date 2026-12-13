# Clipboard văn bản trên Windows 11 — kiểm tay (E-TXT4)

- **Trạng thái: CẦN KIỂM TAY.** Chưa ai chạy thủ tục dưới đây trên cửa sổ thật. Chưa làm nghĩa là chưa kiểm, không phải đã đạt.
- Hợp đồng: ADR 0016 QĐ-8 (API, cổng cử chỉ + focus, giới hạn 16 MiB) và QĐ-9 (`arboard` 3.7, ngoại lệ BSL-1.0 cho `clipboard-win`, `error-code`).
- Test tự động (CPU, mọi nền, không chạm clipboard hệ thống): logic thuần ở `crates/macon-engine/src/runtime/clipboard.rs` (cổng cử chỉ/focus, lần cuối thắng, `TooLarge`, chuẩn hoá rỗng/quá lớn, `Debug` không lộ nội dung), đổi lỗi `arboard` ở `src/platform/clipboard.rs` (không tạo `arboard::Clipboard`), `tests/headless_clipboard.rs` (clipboard bộ nhớ của headless), và vòng lặp cửa sổ mô phỏng ở `src/platform/mod.rs` (dùng đúng `deliver_to_app` và `dispatch_follow_ups` của `Runner::dispatch` với clipboard giả: thứ tự phản hồi khi cả `RedrawRequested` và `Frame` cùng xin đọc, `exit`, và cổng focus của đọc qua `FocusChanged(false/true)`). Lời gọi `arboard` thật trong `Runner::dispatch` chỉ kiểm được bằng tay.

## Thủ tục

Máy Windows 11 có màn hình. Chạy:

```sh
cargo run -p macon-engine --example clipboard_probe
```

Phím trong cửa sổ `Macon clipboard probe` (xem `//!` của `examples/clipboard_probe.rs`): `C` chép chuỗi Việt NFD, `L` chép 10 MiB, `V` hoặc nhả chuột giữa để dán, `T` đọc từ hẹn giờ 1 s, `W` chép chuỗi `GHI-TU-HEN-GIO` từ hẹn giờ 8 s (để chuyển focus trước khi đến hạn), `Esc` thoát. Kết quả mỗi phím hiện trong cửa sổ probe (dòng phím ở trên, 12 dòng kết quả, chuỗi vừa đọc ở dưới) và được in ra console; cột "Kỳ vọng" dưới đây dùng đúng các dòng đó.

**Quyền riêng tư:** clipboard có thể chứa dữ liệu riêng tư không liên quan tới probe. Mặc định probe chỉ in độ dài, thời gian và kết quả so khớp (đúng chuỗi NFD / đúng chuỗi hẹn giờ); cửa sổ chỉ hiện nội dung khi nó là chuỗi mẫu của probe, còn lại chỉ hiện độ dài ("nội dung khác"). Hex 64 byte đầu chỉ in khi chạy với `--hex` (hoặc `MACON_PROBE_HEX=1`); chế độ đó IN NỘI DUNG CLIPBOARD ra terminal, chỉ dùng khi clipboard chỉ chứa chuỗi thử, và đừng dán dòng hex vào tài liệu này khi chưa chắc nội dung. Các bước dưới đây không cần `--hex`: so khớp từng byte do probe làm (`text == NFD`).

| # | Bước | Kỳ vọng | Kết quả |
|---|---|---|---|
| 1 | Nhấn `C`, dán vào Notepad | Notepad hiện "Tiếng Việt tổ hợp" đúng dấu | Cần kiểm tay |
| 2 | Trong Notepad gõ/chép lại đúng chuỗi ở bước 1 (chép từ chính Notepad), về cửa sổ probe nhấn `V` | In `đúng chuỗi NFD đã chép: true` (so khớp từng byte, nên Windows không chuẩn hoá sang NFC; nếu `false` và muốn xem byte, chạy lại với `--hex` trên clipboard chỉ chứa chuỗi thử: hex đúng bắt đầu `54 69 65 cc 82 cc 81`) | Cần kiểm tay |
| 3 | Chép một đoạn tiếng Việt dựng sẵn (NFC) từ Notepad, nhấn `V` | In đúng độ dài byte UTF-8 của đoạn đó | Cần kiểm tay |
| 4 | Nhấn `L` rồi `V` | In `dán 10485760 byte sau …`; thời gian < 1 s; cửa sổ không treo (kéo được ngay sau đó) | Cần kiểm tay |
| 5 | Nhấn `L`, dán vào Notepad | Notepad nhận 10 MiB (có thể chậm do Notepad) | Cần kiểm tay |
| 6 | Nhấn `T`, chờ 1 s | In `NotAllowed` (hẹn giờ không phải cử chỉ) | Cần kiểm tay |
| 7 | Nhả chuột giữa trong cửa sổ | Như `V`: in nội dung clipboard | Cần kiểm tay |
| 8 | Clipboard đang chứa ảnh (chụp màn hình bằng Win+Shift+S), nhấn `V` | In `NotText` | Cần kiểm tay |
| 9 | Clipboard rỗng/chuỗi rỗng, nhấn `V` | In `NotText` | Cần kiểm tay |
| 10 | Nhấn `T`, chuyển focus sang cửa sổ khác trước 1 s | In `focus: false` rồi `NotAllowed`. Lưu ý: bước này kiểm cổng "không phải cử chỉ" (đọc từ hẹn giờ bị từ chối cả khi có focus), KHÔNG chứng minh cổng focus của đọc; cổng đó do test tự động qua `FocusChanged(false/true)` kiểm (cửa sổ không focus không nhận được phím hay chuột thật để thử tay) | Cần kiểm tay |
| 11 | Nhấn `C` (clipboard = chuỗi NFD), nhấn `W`, giữ focus ở probe 8 s | In `ghi từ hẹn giờ khi focus=true`; dán vào Notepad ra `GHI-TU-HEN-GIO` (ghi không cần cử chỉ, chỉ cần focus) | Cần kiểm tay |
| 12 | Nhấn `C`, nhấn `W`, bấm sang Notepad ngay (trước 8 s), chờ quá 8 s | Probe in `focus: false` rồi `ghi từ hẹn giờ khi focus=false`; dán vào Notepad vẫn ra chuỗi NFD của `C`, KHÔNG phải `GHI-TU-HEN-GIO` (lệnh ghi lúc không focus bị bỏ) | Cần kiểm tay |

Ghi kết quả vào cột cuối (kèm ngày, bản Windows, commit). Nếu khác kỳ vọng, dán dòng in của probe (mặc định chỉ có độ dài, thời gian, kết quả so khớp, không chứa nội dung clipboard); đừng dán dòng hex khi chưa chắc clipboard chỉ chứa chuỗi thử.

## Danh sách rút gọn (~5 phút)

Dành cho chủ dự án chạy một lần trên Windows 11 có màn hình, cùng Notepad. Chạy `cargo run -p macon-engine --example clipboard_probe` (lần đầu biên dịch lâu, không tính vào 5 phút); kết quả hiện ngay trong cửa sổ probe (12 dòng mới nhất, xanh = đạt, đỏ = sai/lỗi, xám = thông tin; bên dưới là chuỗi clipboard vừa đọc để xem dấu tiếng Việt) và vẫn in ra terminal chạy lệnh (độ dài, thời gian, kết quả so khớp; không in nội dung). Màu là gợi ý theo kỳ vọng của từng bước, không thay cho việc ghi bảng. Ghi `Đạt`/`Không đạt` (kèm dòng in nếu không đạt) vào cột kết quả của bảng trên, theo số bước ở đây.

| Phút | Việc | Đạt khi | Bước đầy đủ |
|---|---|---|---|
| ~1 | Trong probe nhấn `C`, mở Notepad, dán (Ctrl+V) | Notepad hiện "Tiếng Việt tổ hợp" đúng dấu | 1 |
| ~1 | Trong Notepad chọn hết, chép (Ctrl+C), về probe nhấn `V` | In `đúng chuỗi NFD đã chép: true` | 2 |
| ~1 | Nhấn `L`, nhấn `V`; kéo thử cửa sổ probe | `dán 10485760 byte sau …` dưới 1 s; cửa sổ không treo | 4 |
| ~0,5 | Nhấn `T`, chờ 1 s | In `NotAllowed` | 6 |
| ~1 | Nhấn `C`, nhấn `W`, bấm sang Notepad ngay, chờ hơn 8 s, dán vào Notepad | Probe in `ghi từ hẹn giờ khi focus=false`; Notepad ra chuỗi NFD, không phải `GHI-TU-HEN-GIO` | 12 |
| ~0,5 | Chụp màn hình bằng Win+Shift+S rồi về probe nhấn `V` | In `NotText` | 8 |

Hai việc đầu cho tiêu chí "trao đổi NFD với Notepad" và việc thứ ba cho "dán 10 MiB dưới 1 giây" của E-TXT4 (ADR 0016); ba việc còn lại kiểm cổng cử chỉ/focus và loại nội dung. Chưa chạy xong cả sáu thì tiêu chí chưa đạt.

## Điều chưa kiểm

- Hành vi khi tiến trình khác giữ clipboard lâu (`arboard` thử mở lại vài lần cách 5 ms trên Windows, rồi trả `ClipboardOccupied`, engine đổi thành `ClipboardError::Os`).
- Linux X11/XWayland, macOS: chưa mở cửa sổ thật nào.
- Chép bằng `set_clipboard_text` ngay trước khi app thoát: trên Windows nội dung do hệ điều hành giữ; trên X11 có thể mất nếu không có clipboard manager.
