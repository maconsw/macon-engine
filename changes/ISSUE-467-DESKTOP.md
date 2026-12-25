# ISSUE-467: kéo thả tệp, mã ứng dụng, tệp từ clipboard

Ba mục đầu của issue #467. Tất cả **Experimental**, chỉ cộng thêm, không thêm phụ thuộc, không đổi `Cargo.toml`. Điều nói về winit và
`arboard` đọc từ mã `winit-0.30.13`, `arboard-3.7.0`; chưa chạy trên cửa sổ thật.

## 1. Kéo thả tệp

```rust
// PlatformEvent
FilesHovered { paths: Vec<PathBuf> }   // #[non_exhaustive], dựng bằng PlatformEvent::files_hovered(..)
FilesDropped { paths: Vec<PathBuf> }   // #[non_exhaustive], dựng bằng PlatformEvent::files_dropped(..)
FilesHoverCancelled
```

- **Gom.** winit phát mỗi tệp một sự kiện, liền nhau trong một lần xử lý thông điệp. `platform/file_drop.rs` gom lại và phát khi có sự kiện
  khác của cửa sổ hoặc ở `about_to_wait`. Không dùng hẹn giờ.
- **Không có vị trí.** winit 0.30 không đưa vị trí trong cả ba sự kiện, và trong lúc kéo không có `CursorMoved`. Tự hỏi hệ điều hành thì
  cần `unsafe`, mà crate cấm. Biến thể `#[non_exhaustive]` nên thêm trường vị trí sau này không phá mã dùng.
- **X11 lặp danh sách.** Con trỏ nhúc nhích trước khi ứng dụng nguồn trả danh sách thì winit phát danh sách hai lần: bỏ đường dẫn trùng và
  không báo lại danh sách đang rê.
- **X11 trả danh sách muộn.** Nguồn trả danh sách sau khi tệp đã rê ra hoặc đã thả thì winit phát `HoveredFile` muộn, không có kết thúc
  (`selection_notify` không kiểm lần kéo còn hay không). winit giữ danh sách đó, nên lần kéo sau có thể không có `FilesHovered` và khi thả
  thì đưa đường dẫn cũ. Engine chưa chặn được từ sự kiện của winit; rustdoc của `FilesHovered` đã cảnh báo.
- **Huỷ thừa.** X11 và macOS báo huỷ cả khi thứ rê qua không phải tệp: chỉ báo ứng dụng khi đã có `FilesHovered`.
- Headless: ba sự kiện đưa được vào `InputScript`, phát nguyên văn.

| Nền tảng | Kéo thả |
|---|---|
| Windows | Có |
| X11 | Có. winit bỏ cả danh sách nếu một tệp không tồn tại hoặc tên không phải UTF-8; liên kết tượng trưng đã được giải |
| macOS (chưa chạy) | Có |
| Wayland | Không: winit 0.30 chưa hỗ trợ. Chạy qua XWayland (bỏ biến `WAYLAND_DISPLAY`) thì theo đường X11, chưa thử |
| Web, Android, iOS | Không: winit không phát |

Ứng dụng không từ chối được lần kéo: winit luôn trả lời hệ thống là nhận tệp. Trước việc này cũng vậy, chỉ là tệp bị bỏ.

## 2. Mã ứng dụng

`WindowConfig::with_app_id("org.example.Viewer")`: `app_id` trên Wayland, cả hai phần của `WM_CLASS` trên X11. Mặc định `None`, như cũ: Wayland
không có mã, X11 dùng tên tệp chạy. Nền tảng khác bỏ qua.

Quy tắc theo tên tệp `.desktop`: các phần cách nhau bằng dấu chấm, mỗi phần có chữ ASCII, số, `-`, `_`, không rỗng, không bắt đầu bằng số; tối đa
255 byte. Sai thì `platform::run` trả `Error::Window` trước khi tạo vòng lặp, trên mọi nền tảng.

## 3. Tệp từ clipboard

`Context::request_clipboard_files()`, trả lời bằng `PlatformEvent::ClipboardFiles(Result<Vec<PathBuf>, ClipboardError>)`; lỗi mới
`ClipboardError::NoFiles`. Cùng cổng cử chỉ và focus với văn bản. Xin cả hai trong một sự kiện thì văn bản tới trước. Đường dẫn tương đối
bị bỏ: trên Linux `arboard` đổi `file://máy/tệp` thành `máy/tệp`. `arboard` cũng bỏ tên không phải UTF-8. Cả hai đều không báo; không còn tệp
nào thì là `NoFiles`. Danh sách không có trần số tệp. Không phân biệt chép với cắt.

Đọc đồng bộ trên luồng vòng lặp. Trên X11, `arboard` chờ tối đa khoảng 4 giây cho mỗi định dạng khi ứng dụng giữ clipboard không trả lời: danh
sách tệp có một định dạng, văn bản thử lần lượt sáu.

### Ảnh từ clipboard: hoãn (2026-12-26)

Hàm đọc ảnh của `arboard` (`Get::image`) nằm sau feature `image-data`, đang tắt có chủ đích trong `Cargo.toml`. Lý do hoãn:

- bật feature này kéo thêm crate `image` (và vài phần của `windows-sys`, `objc2` trên macOS); `Cargo.lock` đổi, phải chạy lại `cargo deny`;
- `arboard` giải mã trọn ảnh trên luồng vòng lặp trước khi engine kiểm được cỡ. Ảnh nén rất nhỏ có thể nở rất lớn trong bộ nhớ.

Làm lại khi có ứng dụng thật sự cần, và có cách giới hạn cỡ trước khi giải mã.

## 4. Hộp thoại chọn tệp: chưa làm, ba phương án

1. Crate `rfd` trong engine: đủ Windows, macOS, Linux; thêm phụ thuộc cho mọi ứng dụng, kể cả ứng dụng không cần hộp thoại.
2. Ứng dụng tự dùng `rfd`: engine không thêm gì, nhưng phải mở trên luồng khác và báo về bằng `Proxy::wake`; hộp thoại không gắn với cửa sổ cha.
3. Như 2, thêm API cho mượn handle cửa sổ để gắn hộp thoại với cửa sổ cha: không thêm phụ thuộc chạy, nhưng lộ kiểu `raw-window-handle`.

## 5. Kiểm tay

Chưa kiểm mục nào. Chạy `cargo run -p macon-engine --example clipboard_probe`. Cửa sổ hiện số tệp, console in đường dẫn.

**Kéo thả, Windows 11 (File Explorer):**

1. Chọn ba tệp, kéo vào cửa sổ, chưa thả: đúng một dòng `rê vào: 3 tệp`, hiện ngay dù chưa thả. Console có ba đường dẫn.
2. Kéo ra ngoài: đúng một dòng `rê ra`. Kéo vào lại: thêm một dòng `rê vào: 3 tệp`.
3. Thả: đúng một dòng `thả: 3 tệp`, không có `rê ra`.
4. Kéo một thư mục, và một tệp tên `Bản đồ số 1.txt`: đường dẫn đúng dấu tiếng Việt.
5. Kéo một đoạn chữ từ trình duyệt: không có dòng nào.
6. Kéo vào rồi nhấn Esc khi còn giữ chuột: một dòng `rê ra`; ứng dụng không thoát.
7. Sau khi thả, bấm chuột giữa và gõ `V`: vẫn chạy như trước.

**Kéo thả, Linux X11 (GNOME Files hoặc Dolphin):** bước 1 đến 6, rê con trỏ liên tục ở bước 1; vẫn chỉ một dòng `rê vào`. Thêm:

- X11-a. Rê ba tệp lướt nhanh qua cửa sổ rồi ra ngoài, làm vài lần; sau đó kéo một tệp KHÁC vào và thả. Ghi lại: có dòng `rê vào` nào không
  có `rê ra` theo sau không; lần kéo sau có dòng `rê vào` không; dòng `thả` có đúng tệp mới không.

**macOS (Finder):** bước 1 đến 6. **Wayland:** không có dòng nào là đúng.

**Mã ứng dụng, Linux:**

8. X11: chạy `xprop WM_CLASS` rồi bấm vào cửa sổ: `"dev.macon.ClipboardProbe", "dev.macon.ClipboardProbe"`. Ví dụ `runtime_window` (không đặt mã):
   `"runtime_window", "runtime_window"`.
9. Wayland, GNOME: Alt+F2, gõ `lg`, mở mục Windows: `wmclass` là `dev.macon.ClipboardProbe`. KDE: `kdotool` hoặc quy tắc cửa sổ, "Detect Window
   Properties".
10. Tạo `~/.local/share/applications/dev.macon.ClipboardProbe.desktop` có `Name`, `Exec` và `Icon` của một biểu tượng có sẵn: thanh tác vụ hiện
    biểu tượng đó.

**Tệp từ clipboard:**

11. Chép (Ctrl+C) hai tệp trong trình quản lý tệp, về cửa sổ nhấn `F`: `clipboard: 2 tệp`, đường dẫn đúng.
12. Chép một đoạn chữ, nhấn `F`: `NoFiles`. Chép hai tệp, nhấn `V`: không treo, không sập.
13. Chụp màn hình bằng Win+Shift+S, nhấn `F`: `NoFiles`.
14. Chỉ X11: tạo tệp có tên không phải UTF-8 (`touch "$(printf 'x\377.txt')"`), chép nó cùng một tệp tên thường, nhấn `F`: chỉ thấy tệp tên
    thường, không báo lỗi. Chép riêng nó: `NoFiles`.

Ghi kết quả kèm ngày, hệ điều hành và commit vào issue #467.
