# WIN-FRAME: thanh tiêu đề do ứng dụng tự vẽ (engine)

API công khai là **Experimental** và chỉ cộng thêm; mặc định `WindowFrame::System` giữ nguyên cửa sổ như trước.
Đường dẫn tính từ `crates/macon-engine/src/`.

## 1. API

`WindowFrame { System, Custom }`, `WindowConfig::with_frame`, `WindowCommand { Drag, Minimize, Maximize, Restore,
ToggleMaximize, ShowMenu }`, `WindowCommand::show_menu`, `Context::window_command`, `PlatformEvent::MaximizedChanged(bool)`.

## 2. Quyết định

| Câu hỏi | Chọn | Vì |
|---|---|---|
| Cờ `decorations: bool` hay `WindowFrame::Custom` | `Custom` | Trên macOS tắt khung là mất ba nút và góc bo; tên theo ý định để mỗi hệ làm đúng kiểu |
| Một lệnh `window_command(enum)` hay nhiều hàm | Một lệnh | Thêm lệnh không phá host của UI. Enum chỉ chứa hành động một lần, vì "lần cuối thắng" sẽ làm mất thuộc tính giữ lâu |
| Ai lo kéo cạnh | Engine | App nào cũng cần; quên thì cửa sổ không đổi cỡ được |
| Snap Layouts khi rê lên nút phóng to | Chưa làm | Cần trả `HTMAXBUTTON` cho `WM_NCHITTEST`, tức cần `unsafe`; engine giữ `unsafe_code = "forbid"` |
| Alt+Space | Engine không đụng | winit chuyển `WM_SYSCHAR` cho Windows, hệ tự mở menu; engine mở nữa là hai menu |
| Vạch 1 px ở mép trên (Windows) | Chấp nhận | Là giá của bóng đổ trên cửa sổ không khung (`with_undecorated_shadow`) |

Không thêm lệnh `Close` (đã có `Context::exit`) và không bật/tắt khung lúc đang chạy.

## 3. Áp lệnh và trạng thái phóng to (`platform/window_frame.rs`)

- **Thuộc tính.** Windows: tắt khung, xin lại bóng và góc bo. Linux: tắt khung. macOS: thanh gốc trong suốt, ẩn chữ, nội dung tràn lên
  (tắt khung thì mất ba nút). Web: không đổi.
- **Lúc áp.** Sau khi kiểm `exit`, trước các sự kiện đi kèm. Đang thu nhỏ thì chỉ nhận `Minimize`.
- **Kéo.** Hệ thống nhận kéo thì ứng dụng nhận ngay một lần nhả nút trái (sau `ClipboardText` và `Frame` của cùng lần phát), và engine
  nuốt một lần nhả thật kế tiếp. Windows gửi lần nhả đó khi kéo xong; X11 và Wayland có thể không gửi, nên lần nhấn mới xoá cờ nuốt.
  Hệ thống từ chối thì không phát, không nuốt.
- **Di chuột giả.** winit gửi `WM_MOUSEMOVE` toạ độ 0 khi bắt đầu kéo bằng `HTCAPTION`. Engine bỏ lần di chuột đúng (0, 0) trong lúc còn chờ
  nuốt lần nhả, nếu không phần tử ở góc trên trái nháy hover.
- **`MaximizedChanged`.** Đọc ở `Resized`, và đọc lại một lần ở khung kế tiếp vì X11 cập nhật trễ. Cỡ có cạnh 0 thì không đọc: winit đặt cờ
  phóng to về `false` khi thu nhỏ.
