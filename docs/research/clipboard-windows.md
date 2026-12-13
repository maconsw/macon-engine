# Clipboard văn bản trên Windows 11 — kiểm tay (E-TXT4)

- **Trạng thái: đã có kết quả TỰ ĐỘNG cho 10/12 bước (Windows 11, 2026-12-13, mã `07961a3`); bước 7 và 10 chưa kiểm; chưa có kết quả TAY nào; việc coi bằng chứng tự động là đủ cho hai tiêu chí kiểm tay (NFD với Notepad, dán 10 MiB dưới 1 s) chờ chủ dự án xác nhận (xem dưới danh sách rút gọn).** Cột "Nguồn" của bảng ghi từng bước: **TỰ ĐỘNG** = script Python của PM (theo cho phép của chủ dự án) gửi phím vào cửa sổ probe và đóng vai "ứng dụng khác" qua clipboard THẬT của Windows (đọc/ghi `CF_UNICODETEXT`, `CF_DIB`); Notepad thật chỉ dùng làm cửa sổ đoạt focus ở bước 12. **TAY** = người ngồi máy thao tác và nhìn; hiện không bước nào có nguồn này. **Chưa quan sát:** Notepad hiển thị dấu (bước 1, 5), chép từ chính Notepad (bước 2, 3: Python thay Notepad), kéo cửa sổ bằng tay (bước 4: chỉ kiểm bằng `WM_NULL`), nhả chuột giữa (bước 7), chuyển focus bằng tay trước 1 s (bước 10), dán vào Notepad sau bước 12, ảnh chụp bằng Win+Shift+S thật (bước 8: dùng `CF_DIB` do script đặt). Các việc này nằm trong danh sách rút gọn bên dưới.
- Hợp đồng: ADR 0016 QĐ-8 (API, cổng cử chỉ + focus, giới hạn 16 MiB) và QĐ-9 (`arboard` 3.7, ngoại lệ BSL-1.0 cho `clipboard-win`, `error-code`).
- Test tự động (CPU, mọi nền, không chạm clipboard hệ thống): logic thuần ở `crates/macon-engine/src/runtime/clipboard.rs` (cổng cử chỉ/focus, lần cuối thắng, `TooLarge`, chuẩn hoá rỗng/quá lớn, `Debug` không lộ nội dung), đổi lỗi `arboard` ở `src/platform/clipboard.rs` (không tạo `arboard::Clipboard`), `tests/headless_clipboard.rs` (clipboard bộ nhớ của headless, qua API công khai; bỏ qua nếu máy không có font) cùng các test `clipboard_*` trong `src/headless.rs` (cùng hành vi qua driver với `TextSystem::deterministic`, chạy trên mọi máy, kèm đếm lời gọi backend), và vòng lặp cửa sổ mô phỏng ở `src/platform/mod.rs` (dùng đúng `deliver_to_app` và `dispatch_follow_ups` của `Runner::dispatch` với clipboard giả: thứ tự phản hồi khi cả `RedrawRequested` và `Frame` cùng xin đọc, `exit` (kể cả không phát `TextInput` của cùng phím và không đọc backend khi đã thoát), và cổng focus của đọc qua `FocusChanged(false/true)`). Lời gọi `arboard` thật trong `Runner::dispatch` chỉ kiểm được bằng tay.

## Thủ tục

Máy Windows 11 có màn hình. Chạy:

```sh
cargo run -p macon-engine --example clipboard_probe
```

Phím trong cửa sổ `Macon clipboard probe` (xem `//!` của `examples/clipboard_probe.rs`): `C` chép chuỗi Việt NFD, `L` chép 10 MiB, `V` hoặc nhả chuột giữa để dán, `T` đọc từ hẹn giờ 1 s, `W` chép chuỗi `GHI-TU-HEN-GIO` từ hẹn giờ 8 s (để chuyển focus trước khi đến hạn), `Esc` thoát. Kết quả mỗi phím hiện trong cửa sổ probe (dòng phím ở trên, 12 dòng kết quả, chuỗi vừa đọc ở dưới) và được in ra console; cột "Kỳ vọng" dưới đây dùng đúng các dòng đó.

**Quyền riêng tư:** clipboard có thể chứa dữ liệu riêng tư không liên quan tới probe. Mặc định probe chỉ in độ dài, thời gian và kết quả so khớp (đúng chuỗi NFD / đúng chuỗi hẹn giờ); cửa sổ chỉ hiện nội dung khi nó là chuỗi mẫu của probe, còn lại chỉ hiện độ dài ("nội dung khác"). Hex 64 byte đầu chỉ in khi chạy với `--hex` (hoặc `MACON_PROBE_HEX=1`); chế độ đó IN NỘI DUNG CLIPBOARD ra terminal, chỉ dùng khi clipboard chỉ chứa chuỗi thử, và đừng dán dòng hex vào tài liệu này khi chưa chắc nội dung. Các bước dưới đây không cần `--hex`: so khớp từng byte do probe làm (`text == NFD`).

| # | Bước | Kỳ vọng | Nguồn | Kết quả |
|---|---|---|---|---|
| 1 | Nhấn `C`, dán vào Notepad | Notepad hiện "Tiếng Việt tổ hợp" đúng dấu | TỰ ĐỘNG (2026-12-13) | Đạt (tự động): clipboard Windows chứa đúng chuỗi NFD sau `C`; chưa nhìn Notepad |
| 2 | Trong Notepad gõ/chép lại đúng chuỗi ở bước 1 (chép từ chính Notepad), về cửa sổ probe nhấn `V` | In `đúng chuỗi NFD đã chép: true` (so khớp từng byte, nên Windows không chuẩn hoá sang NFC; nếu `false` và muốn xem byte, chạy lại với `--hex` trên clipboard chỉ chứa chuỗi thử: hex đúng bắt đầu `54 69 65 cc 82 cc 81`) | TỰ ĐỘNG (2026-12-13) | Đạt (tự động): tiến trình Python ghi NFD, probe đọc `true` sau 4,0 ms (thay Notepad bằng Python) |
| 3 | Chép một đoạn tiếng Việt dựng sẵn (NFC) từ Notepad, nhấn `V` | In đúng độ dài byte UTF-8 của đoạn đó | TỰ ĐỘNG (2026-12-13) | Đạt (tự động): NFC, probe báo 25 byte đúng độ dài UTF-8 |
| 4 | Nhấn `L` rồi `V` | In `dán 10485760 byte sau …` (thời gian < 1 s) và `đúng mẫu 10 MiB đã chép: true` (probe so từng byte với mẫu của `L`; hai dòng ghi riêng); cửa sổ không treo (kéo được ngay sau đó) | TỰ ĐỘNG (2026-12-13) | Đạt (tự động): đọc 10485760 byte sau 158 ms; cửa sổ vẫn phản hồi (`WM_NULL`); chưa kéo cửa sổ bằng tay |
| 5 | Nhấn `L`, dán vào Notepad | Notepad nhận 10 MiB (có thể chậm do Notepad) | TỰ ĐỘNG (2026-12-13) | Đạt (tự động): tiến trình khác đọc đủ 10485760 byte; chưa thử Notepad |
| 6 | Nhấn `T`, chờ 1 s | In `NotAllowed` (hẹn giờ không phải cử chỉ) | TỰ ĐỘNG (2026-12-13) | Đạt (tự động): `NotAllowed` sau 9,2 µs |
| 7 | Nhả chuột giữa trong cửa sổ | Như `V`: in `dán N byte sau …` và hai dòng so khớp (độ dài, thời gian, kết quả so khớp; mặc định KHÔNG in nội dung clipboard, chỉ in hex khi chạy `--hex`) | Chưa kiểm (không có nguồn) | Chưa kiểm (không gửi được nhả chuột giữa) |
| 8 | Clipboard đang chứa ảnh (chụp màn hình bằng Win+Shift+S), nhấn `V` | In `NotText` | TỰ ĐỘNG (2026-12-13) | Đạt (tự động): `NotText` với ảnh `CF_DIB` do script đặt (không phải Win+Shift+S thật) |
| 9 | Clipboard rỗng/chuỗi rỗng, nhấn `V` | In `NotText` | TỰ ĐỘNG (2026-12-13) | Đạt (tự động): `NotText` với clipboard rỗng |
| 10 | Nhấn `T`, chuyển focus sang cửa sổ khác trước 1 s | In `focus: false` rồi `NotAllowed`. Lưu ý: bước này kiểm cổng "không phải cử chỉ" (đọc từ hẹn giờ bị từ chối cả khi có focus), KHÔNG chứng minh cổng focus của đọc; cổng đó do test tự động qua `FocusChanged(false/true)` kiểm (cửa sổ không focus không nhận được phím hay chuột thật để thử tay) | Chưa kiểm (không có nguồn) | Chưa kiểm riêng (bước 12 kiểm đường mất focus của lệnh ghi; đường đọc khi mất focus chưa có bước tự động) |
| 11 | Nhấn `C` (clipboard = chuỗi NFD), nhấn `W`, giữ focus ở probe 8 s | In `ghi từ hẹn giờ khi focus=true`; dán vào Notepad ra `GHI-TU-HEN-GIO` (ghi không cần cử chỉ, chỉ cần focus) | TỰ ĐỘNG (2026-12-13) | Đạt (tự động): clipboard thành `GHI-TU-HEN-GIO` khi giữ focus |
| 12 | Nhấn `C`, nhấn `W`, bấm sang Notepad ngay (trước 8 s), chờ quá 8 s | Probe in `focus: false` rồi `ghi từ hẹn giờ khi focus=false`; dán vào Notepad vẫn ra chuỗi NFD của `C`, KHÔNG phải `GHI-TU-HEN-GIO` (lệnh ghi lúc không focus bị bỏ) | TỰ ĐỘNG (2026-12-13) | Đạt (tự động): Notepad thật đoạt focus; sau 8 s clipboard vẫn là chuỗi NFD; log in `focus=false` |

Ghi kết quả vào cột cuối (kèm ngày, bản Windows, commit) và ghi `TAY` vào cột "Nguồn" khi người chạy thao tác (không đổi các dòng `TỰ ĐỘNG` đã ghi; thêm dòng hoặc ghi chú riêng cho kết quả tay). Nếu khác kỳ vọng, dán dòng in của probe (mặc định chỉ có độ dài, thời gian, kết quả so khớp, không chứa nội dung clipboard); đừng dán dòng hex khi chưa chắc clipboard chỉ chứa chuỗi thử.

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

Hai việc đầu cho tiêu chí "trao đổi NFD với Notepad" và việc thứ ba cho "dán 10 MiB dưới 1 giây" của E-TXT4 (ADR 0016); ba việc còn lại kiểm cổng cử chỉ/focus và loại nội dung. **Trạng thái hiện tại:** đã có kết quả TỰ ĐỘNG 10/12 bước, bước 7 và 10 chưa kiểm. **Hai tiêu chí kiểm tay của E-TXT4 và bằng chứng hiện có:**

- "Trao đổi NFD với Notepad" (mục 1, 2): bằng chứng TỰ ĐỘNG trên Windows 11 (2026-12-13, `07961a3`): clipboard Windows chứa đúng chuỗi NFD sau `C` (bước 1); tiến trình Python ghi NFD thì probe đọc `đúng chuỗi NFD đã chép: true` sau 4,0 ms (bước 2); đoạn NFC đọc 25 byte, đúng độ dài UTF-8 (bước 3). Giới hạn: Python thay Notepad, nên chưa ai nhìn Notepad hiển thị dấu và chưa chép từ chính Notepad.
- "Dán 10 MiB dưới 1 giây" (mục 3): bằng chứng TỰ ĐỘNG: đọc 10485760 byte sau 158 ms (bước 4); tiến trình khác đọc đủ 10485760 byte (bước 5). Giới hạn: cửa sổ còn phản hồi được kiểm bằng `WM_NULL` thay cho kéo cửa sổ bằng tay; chưa dán vào Notepad thật.
- Ngoài hai tiêu chí: nhả chuột giữa (bước 7) và chuyển focus bằng tay (bước 10) chưa kiểm; ảnh dùng `CF_DIB` do script đặt, không phải Win+Shift+S thật (mục 6).

**Chờ chủ dự án xác nhận:** coi bằng chứng tự động trên là đủ cho hai tiêu chí, hay còn cần người nhìn Notepad và kéo cửa sổ theo danh sách trên, là quyết định của chủ dự án. Biên bản này không tự coi hai tiêu chí là đạt hay chưa đạt; kết quả TAY (nếu chủ dự án yêu cầu) ghi vào bảng ở trên.

## Điều chưa kiểm

- Hành vi khi tiến trình khác giữ clipboard lâu (`arboard` thử mở lại vài lần cách 5 ms trên Windows, rồi trả `ClipboardOccupied`, engine đổi thành `ClipboardError::Os`).
- Linux X11/XWayland, macOS: chưa mở cửa sổ thật nào.
- Chép bằng `set_clipboard_text` ngay trước khi app thoát: trên Windows nội dung do hệ điều hành giữ; trên X11 có thể mất nếu không có clipboard manager.
