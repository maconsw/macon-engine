# ISSUE-WINDOW-OPTIONS: cỡ nhỏ nhất, không đổi cỡ, biểu tượng, theme hệ thống

Yêu cầu: maconsw/macon-sdk#46, mục E1 và E2 của `docs/P2-DESIGN.md` bên macon-sdk. Đường dẫn mã engine tính từ `crates/macon-engine/src/`.
Điều nói về winit đọc từ mã `winit-0.30.13`; chưa chạy trên cửa sổ thật thì ghi rõ. Chưa làm: vị trí, mở sẵn ở cỡ phóng to, cỡ lớn nhất.

## Quyết định

Chỉ cộng thêm, tất cả **Experimental**. Không `unsafe`, không thêm phụ thuộc.

```rust
// runtime/event.rs, WindowConfig (đã #[non_exhaustive])
pub min_size: Option<Size>,          // mặc định None
pub resizable: bool,                 // mặc định true
pub icon: Option<DecodedImage>,      // mặc định None
pub const fn with_min_size(self, min_size: Size) -> Self;
pub const fn with_resizable(self, resizable: bool) -> Self;
pub fn with_icon(self, icon: DecodedImage) -> Self;

// runtime/window.rs, xuất ở `platform`
#[non_exhaustive]
pub enum SystemTheme { Light, Dark }

// runtime/context.rs
pub fn system_theme(&self) -> Option<SystemTheme>;   // None: hệ thống không cho biết

// runtime/event.rs, PlatformEvent (đã #[non_exhaustive])
SystemThemeChanged { theme: SystemTheme },
```

Giá trị xấu trả lỗi từ `platform::run` (`android::run`, `run_on_canvas`) trước khi tạo vòng lặp, ở mọi nền tảng, kể cả nơi tuỳ chọn không có
tác dụng: lỗi lập trình lộ ra ngay trên máy của người viết. Hàm `with_*` không trả `Result`, giống các hàm sẵn có.

## 1. Cỡ nhỏ nhất và không đổi cỡ

`min_size` là cỡ vùng client, dp, cùng đơn vị với `size`.

| Giá trị | Kết quả |
|---|---|
| Cạnh NaN, vô hạn hoặc âm | `Error::InvalidSize` |
| Cạnh 0 | Không giới hạn chiều đó |
| Lớn hơn `size` | Cửa sổ mở ở cỡ nhỏ nhất (xét từng chiều). Engine tự nâng cỡ xin, vì winit trên Wayland không làm |
| Lớn hơn màn hình | Giao cho hệ điều hành, như `size` quá lớn hôm nay |
| Đổi màn hình khác tỷ lệ | Giới hạn giữ theo dp: winit nhân lại với tỷ lệ mới (Windows ở `WM_GETMINMAXINFO`) |

`min_size` là giới hạn cho người dùng, không phải lời hứa với ứng dụng: `Resized` vẫn có thể nhỏ hơn (thu nhỏ là 0, trình xếp ô của Linux).

`resizable = false`: người dùng không kéo mép và không phóng to được. winit trên Windows chỉ bỏ viền kéo, nút phóng to và nhấp đúp thanh
tiêu đề vẫn chạy; engine tắt thêm nút phóng to (`WindowButtons::MAXIMIZE`). Cỡ vẫn đổi khi sang màn hình khác tỷ lệ.

**Khung tự vẽ (`WindowFrame::Custom`)** trên Windows và Linux có đường kéo mép riêng (`platform/window_frame.rs`):

- Cỡ nhỏ nhất: engine chỉ gọi `drag_resize_window`, vòng kéo là của hệ điều hành, nên giới hạn nằm ở thuộc tính cửa sổ là đủ (Windows hỏi
  `WM_GETMINMAXINFO`, X11 dùng `WM_NORMAL_HINTS`, Wayland dùng `set_min_size`). Đọc từ mã, phải kiểm tay.
- Không đổi cỡ: `drag_resize_window` không hỏi cờ `resizable`, nên engine bỏ hẳn dải mép. Chuột ở mép khi đó thuộc về ứng dụng.
- `WindowCommand::Maximize` bị bỏ qua; `ToggleMaximize` chỉ còn bỏ phóng to. `Restore` vẫn chạy: trình quản lý cửa sổ có thể đã phóng to.
  Áp cả với khung hệ thống.

## 2. Biểu tượng

`with_icon` nhận `graphics::image::DecodedImage` (RGBA8, alpha thẳng) đã có; ứng dụng tự giải mã (vd. `decode_png`). Không thêm kiểu mới.

- Phải vuông, cạnh 16 đến 256 px, sai thì `Error::InvalidSize`. 256 là cỡ biểu tượng lớn nhất của Windows và giữ dữ liệu ở 256 KiB. Cận
  dưới: 16 là cỡ nhỏ nhất Windows dùng, và ảnh rộng 1 px làm `CreateIcon` đọc quá mặt nạ mà winit dựng (mỗi hàng của mặt nạ tròn lên
  16 bit). Nới giới hạn sau này không phá ai.
- Một ảnh cho mọi chỗ, hệ thống tự thu phóng. Windows có hai biểu tượng: thanh tiêu đề (`ICON_SMALL`) và thanh tác vụ, Alt+Tab
  (`ICON_BIG`); `with_window_icon` của winit chỉ đặt cái đầu, nên engine đặt cả hai.
- Hệ thống từ chối ảnh hợp lệ (`CreateIcon` hỏng): `Error::Window`.

## 3. Theme hệ thống

- `Context::system_theme()` có giá trị ngay từ sự kiện đầu tiên. `SystemThemeChanged` chỉ phát khi giá trị khác giá trị đang có; `Context`
  trong sự kiện đó đã là giá trị mới. Không tự xin khung.
- `None` là "không biết", không phải "sáng": ứng dụng tự chọn mặc định.
- Engine chỉ báo: không đổi màu nền, chữ hay khung. Thanh tiêu đề của Windows vốn đã theo theme do winit, không đổi.
- Windows khi bật tương phản cao: winit báo `Light`.
- Theo sự kiện của winit, không hỏi lại mỗi lượt. Đọc giá trị đầu lúc phát `Resized` đầu tiên, nên lần đổi trong lúc chờ GPU (web) không mất.

## Nền tảng

| | Cỡ nhỏ nhất | Không đổi cỡ | Biểu tượng | Theme |
|---|---|---|---|---|
| Windows | Có | Có | Thanh tiêu đề và thanh tác vụ | Có, báo khi đổi |
| macOS (chưa chạy) | Có | Có | Không: biểu tượng lấy từ gói ứng dụng | Có, báo khi đổi |
| Linux X11 | Có, tuỳ trình quản lý cửa sổ | Có, trừ Xfwm4 (winit bỏ qua) | Có, tuỳ trình quản lý cửa sổ | `None` |
| Linux Wayland | Có | Có | Không: lấy từ tệp `.desktop` | `None` |
| Web | Không: trang đặt cỡ canvas bằng CSS | Không | Không: trang đặt favicon | Có, báo khi đổi |
| Android, iOS | Không: cửa sổ phủ màn hình | Không | Không | `None` |

Nơi tuỳ chọn không có tác dụng thì bỏ qua, không lỗi. Trên web engine không chuyển cỡ nhỏ nhất cho winit, vì winit sẽ ghi `min-width` lên canvas của
trang. Theme trên Linux cần đọc cổng XDG qua D-Bus (thêm phụ thuộc): để sau, không đổi chữ ký.

## Headless

Headless không có cửa sổ nên không dùng `WindowConfig`: cỡ nhỏ nhất, không đổi cỡ và biểu tượng không có gì để giả lập, `Resized` của kịch bản phát
nguyên văn. Theme: đưa `SystemThemeChanged` vào `InputScript`, `Context::system_theme` theo nó; trước đó là `None`. Đặt ở `Duration::ZERO` thì
tới ngay sau `Resized` đầu tiên. Phát nguyên văn, kể cả khi trùng giá trị cũ (như `SafeAreaChanged`).

## Test

| Test | Bắt lỗi |
|---|---|
| `platform::run` với cỡ nhỏ nhất NaN, vô hạn, âm; ảnh không vuông, 15 px, 257 px | không kiểm, hoặc kiểm sau khi đã mở vòng lặp |
| Cỡ xin khi mở: nhỏ nhất lớn hơn từng chiều | cửa sổ mở nhỏ hơn giới hạn |
| Thuộc tính winit cho cả hai kiểu khung: cỡ nhỏ nhất, `resizable`, nút phóng to, biểu tượng | khung tự vẽ làm mất tuỳ chọn |
| Khung tự vẽ không đổi cỡ: không có dải, lần nhấn ở mép tới ứng dụng, không `drag_resize` | đường kéo mép riêng bỏ qua `resizable` |
| `Maximize`, `ToggleMaximize`, `Restore` khi không đổi cỡ | phóng to bằng lệnh |
| Theme: không đổi thì không phát, đổi thì phát đúng một lần | phát lặp |
| Headless: `Context` theo sự kiện, giữ nguyên sau đó, mặc định `None` | kịch bản khác đường cửa sổ |

Phần chỉ thấy trên cửa sổ thật: các bước ở `docs/SDK.md` mục 9, "Cần kiểm tay".

## Điểm cần duyệt

1. Tên `SystemTheme`, `system_theme`, `SystemThemeChanged`; `Option` cho "không biết".
2. Biểu tượng bắt buộc vuông, 16 đến 256 px.
3. Giá trị xấu là lỗi của `platform::run`, không bị bỏ qua hay sửa âm thầm.
4. `resizable = false` chặn cả phóng to, gồm `WindowCommand::Maximize`.
5. Web bỏ qua `min_size`, dù `size` vẫn đặt cỡ CSS của canvas.
