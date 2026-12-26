# WP-TRAY: icon khay hệ thống

- **Trạng thái:** đã viết mã cho Windows và Linux, 2026-12-27 (T2, T3, T4). Chủ dự án bảo làm theo đề xuất ở mục 8; ADR 0024 đang chờ duyệt.
  **Chưa ai chạy trên khay thật**: T1 bị bỏ qua vì chưa có người kiểm, nên các bước tay ở mục 6 còn nguyên. Mục 9 ghi kết quả và chỗ khác thiết kế.
- **Issue:** macon-engine#500. Chủ dự án đã nhận vào kế hoạch: làm sau Layer (#379) và mờ nền cơ bản; Windows trước, Linux sau.
- **Cần có (theo issue):** icon có tooltip đổi được; bấm để mở ứng dụng; menu nhỏ do ứng dụng định nghĩa; chạy được trong tiến trình
  không có cửa sổ.
- **Nhãn nguồn:** "đọc mã" là đọc mã nguồn trên crates.io, chưa chạy. "đã chạy" là chạy trên bản thử ngoài repo (mục 3.4). Chưa có dòng nào
  chạy trên khay thật.

## 1. Tóm tắt đề xuất

1. Kiểu mới `platform::tray::Tray`, **không đi qua `platform::run` hay `Context`**. Nó tự có một luồng nền nên dùng như nhau trong tiến trình có
   hoặc không có cửa sổ. Nó không tạo vòng lặp winit, GPU hay font.
2. Windows: crate `tray-icon` (icon, menu) và `winmsg-executor` (vòng thông điệp). Linux: crate `ksni` 0.4 (D-Bus). Engine không viết `unsafe`.
3. Bấm icon và chọn menu tới ứng dụng qua một hàm gọi lại, chạy trên luồng của khay.
4. Cần ADR mới (số kế tiếp là 0024) và chủ dự án duyệt phụ thuộc, vì `ksni` có giấy phép ngoài danh sách của `deny.toml`.

## 2. API công khai

### 2.1 Engine (phác thảo, chưa biên dịch; tất cả **Experimental**)

```rust
// macon_engine::platform::tray

/// `#[non_exhaustive]`: build it with `new` and `with_*`.
pub struct TrayConfig { pub id: String, pub icon: DecodedImage, pub tooltip: String, pub menu: TrayMenu }
impl TrayConfig {
    /// `id` follows the rules of `WindowConfig::with_app_id`, e.g. "org.example.App".
    pub fn new(id: impl Into<String>, icon: DecodedImage) -> Self;
    pub fn with_tooltip(self, text: impl Into<String>) -> Self;
    pub fn with_menu(self, menu: TrayMenu) -> Self;
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TrayMenu { /* private */ }
impl TrayMenu {
    pub fn new() -> Self;
    pub fn item(self, id: impl Into<String>, label: impl Into<String>) -> Self;
    pub fn check_item(self, id: impl Into<String>, label: impl Into<String>, checked: bool) -> Self;
    /// An item that is shown but cannot be chosen, e.g. a status line.
    pub fn disabled_item(self, label: impl Into<String>) -> Self;
    pub fn separator(self) -> Self;
}

#[non_exhaustive]
pub enum TrayEvent {
    /// The user asked to open the application (a left click on Windows).
    #[non_exhaustive] Activated { activation_token: Option<String> },
    /// The user chose an item of the menu.
    #[non_exhaustive] MenuItem { id: String, activation_token: Option<String> },
    /// Whether the desktop can show the icon. Linux only.
    #[non_exhaustive] AvailabilityChanged { available: bool },
}

/// The icon. Dropping it removes the icon. `Send + Sync`.
pub struct Tray { /* private */ }
impl Tray {
    pub fn new(config: TrayConfig, on_event: impl FnMut(TrayEvent) + Send + 'static) -> Result<Self, TrayError>;
    pub fn set_tooltip(&self, text: impl Into<String>) -> Result<(), TrayError>;
    pub fn set_icon(&self, icon: DecodedImage) -> Result<(), TrayError>;
    pub fn set_menu(&self, menu: TrayMenu) -> Result<(), TrayError>;
}

#[non_exhaustive]
pub enum TrayError { InvalidConfig(String), Unsupported, Unavailable(String), Closed }
```

**Quy tắc:**

- **Icon** theo đúng luật của `WindowConfig::with_icon`: vuông, cạnh 16–256 pixel. Hệ điều hành tự thu nhỏ. Dùng chung hàm kiểm.
- **Tooltip** là chữ thuần. Windows chỉ giữ 128 đơn vị UTF-16 kể cả ký tự kết thúc, nên engine cắt ở 127, đúng ranh giới grapheme. Trên Linux,
  chữ đi vào trường tiêu đề của tooltip, không vào phần mô tả: phần mô tả cho phép thẻ HTML.
- **Nhãn menu** là chữ thuần. `&` (Windows) và `_` (Linux) là ký hiệu phím tắt của hệ thống, nên engine nhân đôi chúng.
- **Mã mục menu** rỗng hoặc trùng thì `InvalidConfig`. Không có menu con ở bản đầu; thêm sau không phá API.
- **Dấu chọn do ứng dụng giữ.** Trên Windows `muda` tự đảo dấu khi bấm, `ksni` thì không. Engine đặt lại dấu theo menu ứng dụng đưa; ứng dụng
  muốn đổi thì gọi `set_menu`.
- **Hàm gọi lại** chạy trên luồng của khay, lần lượt từng sự kiện. Phải trả về nhanh: gửi vào kênh rồi thôi. Gọi `set_*` hoặc thả `Tray` trong
  đó là hợp lệ, không khoá chết.
- **Luôn đặt mục "Mở" trong menu.** Một số desktop Linux mở menu khi bấm trái thay vì gửi `Activated`. Rustdoc phải nói rõ.
- **`activation_token`** (chỉ Linux): Wayland cần nó để đưa cửa sổ lên trước. Ứng dụng đặt vào biến `XDG_ACTIVATION_TOKEN` khi mở tiến trình
  giao diện. Windows luôn là `None`.

### 2.2 Tiến trình không cửa sổ

```rust
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (send, events) = std::sync::mpsc::channel();
    let menu = TrayMenu::new().item("open", "Open").separator().item("quit", "Quit");
    let tray = Tray::new(TrayConfig::new("org.example.App", icon()?).with_tooltip("Running").with_menu(menu), move |event| {
        let _ = send.send(event);
    })?;
    for event in events {
        match event {
            TrayEvent::Activated { .. } => open_window(),
            TrayEvent::MenuItem { id, .. } if id == "open" => open_window(),
            TrayEvent::MenuItem { id, .. } if id == "quit" => break,
            _ => {}
        }
    }
    drop(tray);
    Ok(())
}
```

Tiến trình đã có vòng lặp riêng thì gửi vào kênh của nó. Đây là lý do chọn hàm gọi lại thay vì `recv()` riêng của khay.

### 2.3 Tiến trình có cửa sổ

Hàm gọi lại gửi vào kênh rồi gọi `Proxy::wake`; ứng dụng đọc kênh khi nhận `PlatformEvent::Woken`. Không thêm biến thể `PlatformEvent`,
không đổi `Context`.

**Giới hạn phải ghi trong tài liệu:** đóng cửa sổ rồi mở lại **trong cùng tiến trình** là không được. `platform::run` trả về khi ứng dụng thoát, và
winit từ chối tạo vòng lặp thứ hai (`EventLoopError::RecreationAttempt`, đọc mã winit 0.30.13). Engine cũng chưa có lệnh ẩn cửa sổ. Hai
cách dùng được:

- tiến trình nền giữ khay, giao diện là tiến trình riêng: đúng yêu cầu của issue;
- một tiến trình, khi đóng thì thu nhỏ (`WindowCommand::Minimize`) thay vì thoát. Cửa sổ còn trên thanh tác vụ, và engine chưa có lệnh mở lại
  cửa sổ đã thu nhỏ.

"Ẩn xuống khay" trong một tiến trình cần thêm lệnh ẩn/hiện cửa sổ: Q5.

### 2.4 Lên macon-ui và macon-sdk

| Lớp | Việc | Đổi mã |
|---|---|---|
| macon-ui | Nâng rev engine. `pub use macon_engine as engine` đã đưa `engine::platform::tray` ra. Thêm ngoại lệ giấy phép của T4 vào `deny.toml` | Không có kiểu mới: khay không phải widget |
| macon-sdk | Module `macon::tray`, `pub use` **từng tên** qua `macon_ui::engine` kèm lý do (luật "Re-exports" của `API-POLICY.md`), bậc Experimental, không vào prelude. Ngoại lệ `deny.toml`. Một mục trong `GUIDE.md`, một ví dụ | Không bọc lại |
| Sau này | `Application::tray(config, map)` đổi `TrayEvent` thành `Msg` | Chỉ làm khi có ứng dụng cần khay trong tiến trình có cửa sổ (Q5) |

Tiến trình nền dùng macon-sdk vẫn liên kết cả thư viện đồ hoạ, nhưng `Tray::new` không khởi tạo phần nào của nó. Cỡ tệp chạy và RAM: chưa đo.

## 3. Phụ thuộc

Bản và giấy phép lấy từ API crates.io ngày 2026-12-26; hành vi lấy từ mã nguồn của đúng bản đó.

### 3.1 Windows: phần icon và menu

| Phương án | Giấy phép | Kết luận |
|---|---|---|
| **`tray-icon` 0.29.0** (kèm `muda` 0.22.3) | MIT OR Apache-2.0 | **Chọn.** Lời gọi an toàn; tự đăng ký lại khi Explorer khởi động lại (`TaskbarCreated`); phát hành ngày 2026-12-23, khoảng 29 triệu lượt tải trong 90 ngày |
| `betrayer` 0.4.1 | MIT | Loại: 265 lượt tải trong 90 ngày, bản cuối 2025-04 |
| `trayicon` 0.4.1 | MIT | Loại: dùng `winapi` cũ, khoảng 8 nghìn lượt tải |
| `tray-item` 0.10.0 | MIT | Loại: bản cuối 2024-04 |
| `notify-icon` 0.1.4 | MIT | Loại: chỉ bọc `Shell_NotifyIcon`; ta phải tự lo cửa sổ nhận thông điệp, tức là `unsafe` |
| `windows-tray` 0.0.0 (Microsoft) | MIT OR Apache-2.0 | Chưa dùng được: mới giữ tên. Xem lại khi có bản thật |
| Tự viết bằng `windows-sys` | — | Loại: `unsafe` bị cấm |
| Crate riêng của Macon được phép `unsafe` | — | Loại: phá luật "một crate" và `unsafe_code = "forbid"` của workspace |

### 3.2 Windows: vòng thông điệp

`tray-icon` đòi luồng tạo icon phải chạy vòng thông điệp Win32, và không tự chạy.

| Phương án | Kết luận |
|---|---|
| **`winmsg-executor` 0.3.2** (MIT/Apache-2.0) | **Chọn.** `block_on` là hàm an toàn; luồng khác đánh thức được bằng `Waker` chuẩn; vẫn chạy khi menu mở vì lời đánh thức gửi vào cửa sổ riêng |
| winit với `with_any_thread(true)` | Loại: mỗi tiến trình chỉ một vòng lặp winit, nên không dùng được khi có `platform::run`. Là **đường lùi** cho riêng tiến trình không cửa sổ |
| `windows-window` 0.101.0 (Microsoft) | Loại hiện nay: `run()` an toàn, nhưng không có cách an toàn để luồng khác đánh thức |
| `winsafe` 0.0.29 | Loại: `DispatchMessage` là `unsafe` |

**Rủi ro:** `winmsg-executor` là dự án nhỏ (khoảng 2,4 nghìn lượt tải trong 90 ngày, một kho cá nhân, còn hoạt động trong tháng 12-2026). Nó gọn (một tệp chính
589 dòng, quá nửa là test) nên soát được. Phần dùng tới chỉ là `block_on`, nằm sau trait nội bộ (4.1), nên thay được mà không đổi API.

### 3.3 Linux

Khay trên Linux là giao thức StatusNotifierItem qua D-Bus. Không có cửa sổ, không cần X11 hay Wayland.

| Phương án | Giấy phép | Kết luận |
|---|---|---|
| **`ksni` 0.4.0**, tắt mặc định, bật `blocking`, `zruntime` | **Unlicense** | **Chọn.** Rust thuần, không cần thư viện hệ thống; có token Wayland; báo khi desktop không có khay. Cần ngoại lệ trong `deny.toml` |
| `ksni` 0.3.9 | Unlicense | Loại: kéo `zbus` 5 và `zbus_names`, crate có cảnh báo RUSTSEC-2026-0371 (không còn bảo trì). `deny.toml` đặt `unmaintained = "all"` nên sẽ đỏ |
| `tray-icon` với `ksni` | MIT OR Apache-2.0, kéo `ksni` 0.3.9 | Loại: cùng cảnh báo trên, thêm một tầng và một luồng |
| `tray-icon` mặc định | MIT OR Apache-2.0 | Loại: cần GTK 3 và `libappindicator` trên máy build và máy người dùng |
| Tự viết trên `zbus` 6 | MIT | Dự phòng nếu không nhận Unlicense: phải tự viết cả giao thức icon và giao thức menu. Cỡ L thay vì M |

`ksni` 0.4.0 mới ra ngày 2026-12-24 và phá API so với 0.3. T4 làm sau Windows, nên đọc lại bản mới nhất lúc đó.

### 3.4 Kết quả bản thử

Bản thử là một crate nhỏ `unsafe_code = "forbid"` đặt cạnh engine với đúng `Cargo.lock` hiện tại, ngoài repo, không giữ lại.

| Kiểm | Kết quả |
|---|---|
| Phác thảo Linux với `ksni` 0.4.0 (icon, tooltip, menu, cập nhật, tắt) | **Đã chạy** `cargo check`: biên dịch sạch, không `unsafe`. Chưa chạy trên desktop |
| Phác thảo Windows với `tray-icon` và `winmsg-executor` | **Chưa biên dịch được:** máy kiểm không cài target Windows. "Không cần `unsafe`" là đọc chữ ký hàm. T1 kiểm trước tiên |
| Crate thêm vào `Cargo.lock` cho Windows | 7. Sáu crate được biên dịch: `tray-icon`, `muda`, `crossbeam-channel`, `keyboard-types`, `winmsg-executor`, `async-task`. `objc2-ui-kit` chỉ có tên trong lock |
| Crate thêm cho Linux với `ksni` 0.4.0 | 22, cộng vào phần Windows |
| Để so, thêm riêng từng thứ | `ksni` 0.3.9: 43. `tray-icon` với `ksni`: 48 |
| Giấy phép khai trên crates.io của 29 crate mới | 28 crate hợp với `deny.toml` hiện tại; chỉ `ksni` cần ngoại lệ |
| `cargo deny check` | **Chưa có kết quả:** lượt chạy chưa ra khỏi hàng đợi máy kiểm. Phải xanh ở T3 và T4; nó cũng kiểm cảnh báo bảo mật của các crate mới |

### 3.5 `deny.toml` và manifest

```toml
[target.'cfg(windows)'.dependencies]
tray-icon = { version = "0.29", default-features = false }
winmsg-executor = "0.3.2"

[target.'cfg(target_os = "linux")'.dependencies]
ksni = { version = "0.4", default-features = false, features = ["blocking", "zruntime"] }
```

- Nếu Q3 chọn cờ `tray` thì cả ba thêm `optional = true`.
- Windows: không cần sửa `deny.toml`, theo giấy phép khai trên crates.io.
- Linux: thêm `{ name = "ksni", allow = ["Unlicense"] }` vào `exceptions`, theo tên crate như hai ngoại lệ BSL-1.0 đang có. macon-ui và macon-sdk
  có `deny.toml` riêng nên phải thêm cùng dòng.
- Mọi kiểu của ba crate này không được lộ ra API: chúng đổi bản `0.x` thường xuyên.
- Cả ba chỉ có trên nền tảng của mình. Web, Android, iOS không kéo gì.

## 4. Cách chạy

### 4.1 Cấu trúc

| Tệp | Trách nhiệm |
|---|---|
| `platform/tray.rs` | API, kiểm cấu hình, hàng lệnh, thứ tự sự kiện. Không gọi hệ điều hành |
| `platform/tray/windows.rs` | Phần nối `tray-icon`, `winmsg-executor` |
| `platform/tray/linux.rs` | Phần nối `ksni` |
| `platform/tray/tests.rs` | Test với phần nối giả |

`tray.rs` nói với phần nối qua một trait nội bộ: dựng, áp trạng thái, mở menu, gỡ. Nền tảng khác không có phần nối: `Tray::new` trả `Unsupported`, biên
dịch được trên cả năm đích của CI.

### 4.2 Một luồng, một trạng thái mong muốn

- `Tray::new` kiểm cấu hình, tạo luồng `macon-tray`, chờ luồng báo dựng xong hoặc lỗi.
- `set_*` ghi vào **trạng thái mong muốn** rồi đánh thức luồng. Nhiều lần đổi trước khi luồng kịp chạy thì chỉ áp giá trị cuối. Vì vậy `set_*`
  không chặn và không có hàng đợi lớn dần.
- Sự kiện xếp hàng riêng, giữ đủ và đúng thứ tự, rồi luồng gọi hàm của ứng dụng **ngoài** hàm xử lý của hệ điều hành và không giữ khoá nào.
- Trên Linux cũng đi qua luồng này, không gọi thẳng từ `ksni`: `Handle::update` của `ksni` 0.4 panic nếu gọi trong hàm gọi lại của nó.

### 4.3 Windows

- **Engine tự mở menu.** Tắt việc tự mở của `tray-icon`; nhận bấm phải thì gọi `show_menu`. Lời gọi này chỉ trả về khi menu đóng, nên mọi thay đổi menu
  tự hoãn tới lúc đó. Không bao giờ thay menu đang mở.
- **Cập nhật khi Explorer vắng mặt.** `tray-icon` trả lỗi và **không** nhớ giá trị mới, nên khi Explorer trở lại nó hiện tooltip cũ (đọc mã). Gặp
  lỗi thì engine dựng lại icon từ trạng thái mong muốn; bản dựng lại tự hiện khi Explorer sẵn sàng.
- **Hàm nhận sự kiện là toàn cục của tiến trình.** Của `tray-icon` chỉ đặt được một lần, của `muda` thì thay được. Engine đặt một lần, phân sự kiện theo mã
  icon, và chuyển tiếp sự kiện menu không phải của mình cho hàm cũ. Ứng dụng tự dùng cùng bản `tray-icon` và đã đặt hàm trước thì engine
  không nhận được gì: ghi trong rustdoc.
- **Vòng lặp của cửa sổ không bị ảnh hưởng:** menu khay chạy vòng riêng trên luồng khay, khác menu hệ thống của cửa sổ (#297).
- **Quyền đưa cửa sổ lên trước:** người dùng vừa bấm vào tiến trình nền. Tiến trình giao diện **mới mở** thường lên trước được; giao diện **đang chạy** ở
  tiến trình khác có thể chỉ nháy trên thanh tác vụ. Chưa kiểm; T3 kiểm tay.

### 4.4 Linux

- Dùng `assume_sni_available(true)`: thiếu khay lúc khởi động không phải lỗi. Phát `AvailabilityChanged { available: false }`, rồi `true` khi có.
- GNOME không có khay sẵn; cần phần mở rộng AppIndicator. Vì vậy ứng dụng **không được** coi khay là đường duy nhất để mở lại: chỉ ẩn giao
  diện khi chưa nhận `available: false`.
- Trong Flatpak và Snap phải tắt tên D-Bus riêng (`disable_dbus_name`). `tray-icon` nhận biết bằng tệp
  `/.flatpak-info` và nội dung `/proc/<pid>/cgroup`; làm theo cách đó.

### 4.5 Thả và thoát

- Thả `Tray`: gỡ icon, chờ luồng kết thúc tối đa 1 giây (số đề xuất). Thả từ chính luồng khay thì không chờ.
- Menu Windows đang mở lúc thả: hết 1 giây thì trả về, icon mất khi menu đóng.
- Tiến trình bị giết thì Windows có thể để lại icon chết tới khi rê chuột qua. Không sửa được từ engine; ghi trong tài liệu.

## 5. Lỗi

| Tình huống | Kết quả |
|---|---|
| Mã, icon hoặc menu sai quy tắc | `InvalidConfig`, kiểm trước khi tạo luồng, giống nhau trên mọi nền tảng |
| Web, Android, iOS, macOS | `Unsupported` |
| Linux không có D-Bus phiên; không tạo được luồng hay cửa sổ ẩn | `Unavailable(lý do)` |
| Linux có D-Bus nhưng desktop chưa có khay | Không lỗi; `AvailabilityChanged` |
| Windows, Explorer chưa chạy | Không lỗi; icon hiện khi Explorer sẵn sàng. `tray-icon` không báo ra nên engine không biết |
| `set_*` sau khi luồng đã chết | `Closed` |
| Hàm của ứng dụng panic | Luồng khay dừng, icon được gỡ, `set_*` sau đó trả `Closed`. Phần còn lại của tiến trình không bị kéo theo, trừ khi ứng dụng biên dịch với `panic = "abort"` |
| Hệ thống từ chối cập nhật, rồi từ chối cả icon mới | `Stopped { error }` là sự kiện cuối, sau đó `Closed` |
| Linux, mất kết nối D-Bus khi khay đang chạy | **Không báo được:** `ksni` 0.4.0 bỏ qua lỗi gửi, nên `set_*` vẫn trả `Ok` |

`TrayError` là kiểu riêng, như `ClipboardError`; `macon_engine::Error` không đổi.

## 6. Test

**Tự động, không cần khay thật** (chạy trong `cargo test --workspace`, phần nối giả):

- cấu hình: mã rỗng/trùng, cạnh icon 15, 16, 256, 257, icon không vuông;
- tooltip: 127 và 128 đơn vị UTF-16, cắt giữa cặp thay thế, giữa chữ Việt tổ hợp và giữa emoji ghép;
- nhãn có `&`, `_`, `&&`;
- 1000 lần `set_tooltip` liền nhau: áp giá trị cuối, bộ nhớ không tăng;
- `set_menu` khi menu mở: chỉ áp sau khi đóng; bấm mục có dấu chọn thì dấu trở về giá trị của ứng dụng;
- phần nối báo lỗi khi cập nhật: dựng lại đúng một lần với trạng thái mới nhất;
- gọi `set_*` và thả `Tray` trong hàm gọi lại; hàm gọi lại panic; hai `Tray` cùng lúc không lẫn sự kiện.

**Tự động, theo hệ điều hành:**

- Windows CI: `block_on` trên luồng phụ nhận lệnh từ luồng khác rồi kết thúc, chạy cùng lúc một luồng khác. Icon thật được dựng, cập nhật và gỡ; không có Explorer thì
  `tray-icon` vẫn dựng được. Sự kiện của `tray-icon` và `muda` được gọi thẳng vào phần định tuyến với hai khay.
- Linux CI: chạy trong `dbus-run-session`, một khay giả đăng ký trên D-Bus và gọi `Activate`, bấm menu, rồi biến mất và trở lại. Cần
  `dbus-run-session` trên máy CI (chưa kiểm); thiếu thì test phải đỏ, không được bỏ qua im lặng.
- `check_boundaries.py`: thêm `tray_icon`, `muda`, `winmsg_executor`, `ksni` vào danh sách API chỉ dùng trong `platform`, và vào phép kiểm kiểu lộ ra API
  công khai. Có test cho cả hai.

**Kiểm tay.** Biên dịch trước, để mục "Mở" có gì mà mở:

```sh
cargo build -p macon-engine --example runtime_window
cargo run -p macon-engine --features tray --example tray
```

Mỗi sự kiện in một dòng ra terminal. Windows 10 và 11:

| # | Làm gì | Phải thấy |
|---|---|---|
| W1 | Nhìn khay (icon có thể nằm sau mũi tên), rê chuột lên icon và để yên | Hình tròn xanh viền trắng, nền trong suốt. Tooltip `Khay Macon: chạy được N giây`, đúng dấu, N tăng mỗi giây. Ghi lại độ nét ở tỷ lệ 100 %, 150 %, 200 % |
| W2 | Bấm trái một lần | Đúng một dòng `Activated`; `runtime_window` mở và lên trước |
| W3 | Bấm trái lần nữa khi cửa sổ đó còn mở | Thêm một cửa sổ. Ghi lại: lên trước, hay chỉ nháy trên thanh tác vụ |
| W4 | Nhấp đúp trái | Đúng một dòng `Activated` |
| W5 | Bấm phải; rồi bấm ra ngoài | Menu hiện cạnh icon: `Đang chạy & lắng nghe` mờ, `Mở`, `Tạm_dừng`, `Tooltip dài`, `Thoát`; đủ dấu `&` và `_`. Bấm ra ngoài thì đóng, không in gì |
| W6 | Làm lại W5 khi icon nằm trong vùng ẩn (mũi tên) | Menu vẫn mở |
| W7 | Chọn `Tạm_dừng`; mở lại menu; chọn lần nữa | Lần đầu: icon thành cam, menu có dấu chọn. Lần sau: icon xanh, mất dấu |
| W8 | Mở menu, giữ 10 giây, chọn `Tạm_dừng` | Không treo, lựa chọn được in ra. Đóng menu thì tooltip nhảy tới số giây mới nhất |
| W9 | Chọn `Tooltip dài`, rê lên icon | Tooltip bị cắt gọn, không có ký tự hỏng ở cuối |
| W10 | Task Manager: kết thúc Windows Explorer, đợi 5 giây, chạy lại `explorer.exe` | Chỉ một icon trở lại, tooltip đúng số giây hiện tại, menu còn dùng được |
| W11 | Chọn `Thoát` | Icon mất ngay, không cần rê chuột; chương trình kết thúc |
| W12 | Chạy lại với `-- --window`; mở menu khay rồi kéo cửa sổ; chọn `Tạm_dừng` | Màu cửa sổ không đứng khi menu mở; số khung in mỗi giây không tụt về 0. `Thoát` đóng cả cửa sổ |

Linux, cùng hai lệnh trên:

| # | Ở đâu | Làm gì | Phải thấy |
|---|---|---|---|
| L1 | KDE Plasma, Wayland rồi X11 | Rê chuột; bấm trái; bấm phải; `Tạm_dừng` hai lần | Như W1, W2, W5, W7. Ở Wayland dòng `Activated` có `activation_token: Some(..)`; cửa sổ có thể chưa lên trước vì engine chưa đọc token |
| L2 | KDE Plasma | `plasmashell --replace &` | In `AvailabilityChanged { available: false }` rồi `true`; icon trở lại với tooltip hiện tại |
| L3 | KDE Plasma | Chọn `Thoát` | Icon mất ngay |
| L4 | GNOME, chưa có phần mở rộng AppIndicator | Chạy ví dụ | Chương trình không lỗi, in `AvailabilityChanged { available: false }`, không có icon |
| L5 | GNOME, như trên | Bật phần mở rộng khi ví dụ đang chạy | In `available: true`, icon hiện. Ghi lại bấm trái cho `Activated` hay mở menu |
| L6 | GNOME, có phần mở rộng | Khoá màn hình rồi mở khoá | Icon còn hoặc trở lại; ghi lại các dòng in ra |

## 7. Các bước

Mỗi bước một PR. Cỡ theo số dòng mã kể cả test: S dưới 300, M 300–800, L trên 800 (ước lượng).

| Bước | Việc | Cỡ | Xong khi | Cần |
|---|---|---|---|---|
| **T0** | ADR 0024 từ mục 2–5 và câu trả lời mục 8 | S | chủ dự án duyệt | Q1–Q4 |
| **T1** | Thử Windows, bỏ đi sau khi dùng: mã mục 3.4 chạy thật trên khay, kiểm tay W2, W4–W6, W8, W10, W12 | S | cả bảy bước đạt; trượt thì sửa ADR trước khi viết mã thật | T0, **một người trên máy Windows** |
| **T2** | `platform/tray.rs`, phần nối giả, mọi test "không cần khay thật", luật `check_boundaries.py`. Còn `pub(crate)` | M | test xanh trên năm đích | T0 |
| **T3** | Phần nối Windows, manifest, ví dụ `tray`, công khai API, `SDK.md`, CODEMAP, ghi chú phát hành | M | CI xanh, kiểm tay Windows đủ W1–W12 | T1, T2 |
| **T4** | Phần nối Linux, ngoại lệ `deny.toml`, test D-Bus | M | CI xanh, kiểm tay KDE và GNOME đủ L1–L6 | T3, Q2 |
| **T5** | macon-ui nâng rev; macon-sdk mở `macon::tray`, ví dụ, `GUIDE.md` | S | CI hai repo xanh | T3 (Windows); lặp lại sau T4 |

- Đường găng: T0 → T1 → T3 → T5. T2 song song với T1. Sau T3 là dùng được trên Windows.
- **T2 tới T5 không đụng bộ vẽ**, nên về kỹ thuật không phải chờ #379. Thứ tự hiện nay là quyết định ưu tiên của chủ dự án.
- Đột biến phải bị test bắt: bỏ gộp cập nhật; áp menu khi đang mở; giữ khoá khi gọi hàm ứng dụng; chờ luồng khi thả từ chính nó; bỏ dựng
  lại sau lỗi; cắt tooltip theo byte; quên đặt lại dấu chọn; phân sự kiện không theo mã icon.

**Ngoài phạm vi:** macOS (khay phải ở luồng chính, trái với thiết kế một luồng riêng), thông báo nổi, menu con, icon trong menu, icon theo nền
sáng/tối, cuộn trên icon, icon nhấp nháy.

## 8. Cần chủ dự án quyết

| # | Câu hỏi | Đề xuất |
|---|---|---|
| Q1 | Nhận hai crate cho Windows: `tray-icon` và `winmsg-executor`? | Có. Điểm yếu là crate thứ hai nhỏ, ít người dùng (3.2) |
| Q2 | Nhận ngoại lệ giấy phép **Unlicense** cho riêng `ksni` ở cả ba repo? | Có. Đây là giấy phép "thuộc phạm vi công cộng", không bắt ghi công. Không nhận thì tự viết trên `zbus`, T4 thành cỡ L. **Không chặn Windows** |
| Q3 | Khay luôn có, hay nằm sau cờ `tray` (mặc định tắt)? | Cờ `tray`, tắt. Linux thêm nhiều crate mà đa số ứng dụng không dùng. Đổi lại: ui và sdk phải chuyển tiếp cờ, CI phải chạy cả hai cách |
| Q4 | Duyệt chữ ký API mục 2.1, dạng hàm gọi lại? | Có, mức Experimental |
| Q5 | Có cần "ẩn cửa sổ xuống khay" trong **một** tiến trình không? | Chưa. Issue chỉ đòi tiến trình nền. Cần thì mở issue riêng cho lệnh ẩn/hiện cửa sổ |
| Q6 | Ai kiểm tay trên Windows (T1, T3) và Linux (T4)? | Cần tên trước T1: máy không thay được |

**Có cần ADR không:** có. Việc này thêm phụ thuộc gốc hệ điều hành, một module công khai và một luồng nền sống lâu; clipboard (ADR 0016) và cây
trợ năng (ADR 0021) cũng đi qua ADR vì lý do tương tự. Tệp này là bản nháp nội dung, ADR chỉ chép phần đã chốt.

## 9. Kết quả làm (2026-12-27)

| Bước | Kết quả |
|---|---|
| T0 | ADR 0024, chờ chủ dự án duyệt |
| T1 | **Bị bỏ qua:** chưa có người kiểm trên máy Windows. Kết quả kiểm tay sau này có thể buộc sửa ADR |
| T2, T3, T4 | Đã viết. Các test tự động ở mục 6 có đủ; kiểm tay chưa ai làm |
| T5 | Chưa làm (repo khác) |

**Mức đã kiểm:**

- Linux: `tests/tray_dbus.rs` chạy `ksni` thật với một desktop giả trong `dbus-run-session`: icon, tooltip, menu, bấm, token, khay biến mất rồi trở lại, gỡ.
- Windows: `windows.rs` đã biên dịch thật, và test vòng thông điệp đã xanh ở CI (#521, bản trước lần soát). Máy kiểm không cài target Windows, nên phần thêm sau
  lần soát mới chạy trên Linux trong một cây tạm (`tray-icon` thật, `winmsg-executor` giả cùng chữ ký): test định tuyến xanh, và 10 bản sửa sai (đảo nút, gửi
  nhầm khay, tính cả lúc nhấn, không báo `Stopped`...) đều bị bắt. Test dựng icon thật chỉ có ở Windows: chạy lần đầu ở CI.
- `cargo deny`: máy kiểm không có; CI chạy. Đã tra tay 29 crate mới của `Cargo.lock`: giấy phép khai trên crates.io chỉ có `ksni` ngoài danh sách; cơ sở dữ
  liệu OSV không có cảnh báo nào cho đúng các bản đó (2026-12-27).
- Đột biến ở mục 7: 12 bản sửa sai `worker.rs` và `rules.rs` đều bị test bắt.

**Khác hoặc thêm so với thiết kế:**

- Nhấp đúp trái trên Windows chỉ tính một `Activated`: Windows gửi nhả, nhấp đúp, nhả.
- Ký tự điều khiển trong nhãn thành dấu cách (Windows coi phần sau dấu tab là phím tắt); ký tự NUL bị bỏ khỏi tooltip (D-Bus từ chối cả chuỗi).
- Luồng khay nhường vòng thông điệp một lượt sau mỗi bước. Windows gửi lựa chọn trong menu vào hàng đợi trước khi menu đóng; thay menu ngay lúc đó thì
  mất lựa chọn.
- Menu rỗng thì bấm phải không làm gì.
- Không dựng lại được icon sau khi hệ thống từ chối cập nhật thì khay đóng: ứng dụng nhận `Stopped { error }` (thêm sau lần soát), rồi `set_*` trả `Closed`.
- Cửa sổ của engine chưa đọc `XDG_ACTIVATION_TOKEN`, nên token mới có ích cho giao diện viết bằng thứ khác.
- Cờ tắt thì ứng dụng không biên dịch crate mới nào. Test chính engine trên Linux thì vẫn biên dịch `zbus`: dev-dependency của `tests/tray_dbus.rs`.
