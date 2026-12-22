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
- **Cửa sổ còn ẩn.** Cửa sổ chỉ hiện sau khung đầu (issue #252). Lệnh gửi trước đó được giữ lại, lần cuối thắng, và áp ngay sau
  `set_visible(true)`; ứng dụng `exit` trước đó thì bỏ. Áp sớm thì trên Windows `Maximize` nháy cửa sổ trắng, `Minimize` có thể mất.
- **Kéo.** Hệ thống nhận kéo thì ứng dụng nhận ngay một lần nhả nút trái (sau `ClipboardText` và `Frame` của cùng lần phát), và engine
  nuốt một lần nhả thật kế tiếp. Windows gửi lần nhả đó khi kéo xong; X11 và Wayland có thể không gửi, nên lần nhấn mới xoá cờ nuốt.
  Hệ thống từ chối thì không phát, không nuốt.
- **Di chuột giả.** winit gửi `WM_MOUSEMOVE` toạ độ 0 khi bắt đầu kéo bằng `HTCAPTION`. Engine bỏ lần di chuột đúng (0, 0) trong lúc còn chờ
  nuốt lần nhả, nếu không phần tử ở góc trên trái nháy hover.
- **`MaximizedChanged`.** Đọc ở `Resized`, và đọc lại một lần ở khung kế tiếp vì X11 cập nhật trễ. Đang thu nhỏ thì không đọc: winit đặt cờ
  phóng to về `false` lúc đó.
- **Cỡ khi thu nhỏ.** Engine coi cỡ có cạnh 0 là thu nhỏ. Windows báo 0 x 0 cho cửa sổ có khung hệ thống, nhưng 160 x 28 cho cửa sổ `Custom`
  (winit lấy cả khung ngoài làm vùng client ở `WM_NCCALCSIZE`). `FrameState::physical_size` và `resized` quy đổi về (0, 0) khi
  `is_minimized()`; mọi chỗ cần cỡ để vẽ hoặc báo ứng dụng đi qua đó. Chỉ hỏi `is_minimized()` với `Custom` trên Windows.
- **Giới hạn.** Hẹn giờ đứng khi menu hệ thống đang mở (issue #271).
- **Menu.** Mở menu thì mọi nút coi như không còn giữ: menu nuốt lần nhả của lần nhấn đã mở nó.

## 4. Dải đổi cỡ ở mép

Chỉ với `Custom` trên Windows và Linux (macOS tự lo). Dải 4 dp, phần gần góc 12 dp đổi cỡ hai chiều.

- **4 dp, không phải 6.** Thanh cuộn của UI rộng 6 dp sát mép phải: dải 6 dp làm nó không kéo được nữa. Với 4 dp, nội dung chừa lề phải 4 dp là
  thanh cuộn nằm ngoài dải.
- **Vào dải:** đổi hình con trỏ, ứng dụng nhận `PointerLeft` (một lần; rời cửa sổ sau đó không gửi nữa). **Rời dải:** áp lại hình ứng dụng xin cuối
  cùng, gửi `PointerMoved`. Hình ứng dụng xin trong lúc ở dải chỉ được ghi nhớ.
- **Nhấn trong dải:** ứng dụng không nhận lần nhấn lẫn lần nhả, với mọi nút; nút trái bắt đầu đổi cỡ. Cuộn cũng bị nuốt.
- **Không có dải** khi đang phóng to hoặc khi ứng dụng đang giữ một nút chuột.
- Dải được tính lại ở mỗi lần nhấn, vì cửa sổ có thể đổi cỡ mà con trỏ không di chuyển.

Bất biến (test 20.000 bước ngẫu nhiên): ứng dụng không bao giờ thấy nhả mà không thấy nhấn, không kẹt nút, và engine
không tự thêm `PointerLeft` thứ hai. Hệ thống báo con trỏ rời cửa sổ hai lần liền thì ứng dụng vẫn nhận cả hai, như trước.
