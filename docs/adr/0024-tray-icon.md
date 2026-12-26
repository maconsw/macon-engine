# ADR 0024 — Icon khay hệ thống: thư viện, ngoại lệ giấy phép, API

> **Nói ngắn gọn**
> 1. Ứng dụng đặt được một icon ở khay hệ thống, có tooltip và một menu nhỏ, kể cả khi tiến trình không có cửa sổ.
> 2. Windows dùng crate `tray-icon` và `winmsg-executor`. Linux dùng `ksni` 0.4.
> 3. `ksni` có giấy phép Unlicense, ngoài danh sách của `deny.toml`. Cần một ngoại lệ, **chỉ cho riêng crate đó**.
> 4. Nằm sau cờ `tray`, **tắt mặc định**: ứng dụng không dùng khay thì không kéo thêm crate nào.
> 5. Chưa làm: ẩn cửa sổ xuống khay trong cùng tiến trình, và macOS.

- **Trạng thái: Đề xuất — 2026-12-27**, chờ chủ dự án duyệt văn bản. Chủ dự án đã bảo làm theo đề xuất ở mục 8 của `changes/WP-TRAY.md`
  (Q1–Q5); ADR này chép phần đã chốt.
- **Bước thử trên khay thật (T1 của `changes/WP-TRAY.md`) đã bị bỏ qua**, vì chưa có người kiểm trên máy Windows. Kế hoạch định làm T1 trước khi viết mã; nay
  mã viết trước. Kết quả kiểm tay có thể buộc sửa ADR này, kể cả thư viện (QĐ-1) và cách chạy (QĐ-5).
- **Issue:** #500.
- **Thiết kế chi tiết, bảng so sánh thư viện, bước kiểm tay:** `changes/WP-TRAY.md`.
- **Liên quan:** ADR 0007 (giấy phép; văn bản không có trong repo này), ADR 0016 (clipboard: cùng kiểu ngoại lệ giấy phép theo tên crate), ADR 0018
  (web), ADR 0021 (trợ năng: cùng lý do không lộ kiểu của crate ngoài).
- **Nhãn nguồn:** hành vi của bốn crate ngoài là **đọc mã** của đúng bản nêu dưới đây. Chưa có dòng nào chạy trên khay thật.

---

## 1. Bối cảnh

- Issue đòi: icon có tooltip đổi được, bấm để mở ứng dụng, menu do ứng dụng định nghĩa, chạy trong tiến trình không có cửa sổ.
- Engine chưa có gì cho khay. `platform::run` luôn mở một cửa sổ, và winit chỉ cho tạo một vòng lặp sự kiện trong đời tiến trình.
- Ràng buộc: `unsafe_code = "forbid"`; một workspace, một crate; API của hệ điều hành chỉ ở `platform`; kiểu của crate ngoài không lộ ra API công khai;
  `deny.toml` chỉ nhận giấy phép dễ dãi.
- Win32 đòi luồng tạo icon phải chạy vòng thông điệp. Khay trên Linux là giao thức StatusNotifierItem qua D-Bus, không cần cửa sổ.

---

## 2. Quyết định

### QĐ-1 — Thư viện

| Nền | Crate | Giấy phép khai báo | Việc |
|---|---|---|---|
| Windows | `tray-icon` 0.29 (kèm `muda` 0.22), `default-features = false` | MIT OR Apache-2.0 | Icon, tooltip, menu; tự đăng ký lại khi Explorer khởi động lại |
| Windows | `winmsg-executor` 0.3.2 | MIT/Apache-2.0 | Vòng thông điệp, qua một hàm an toàn (`block_on`) |
| Linux | `ksni` 0.4, `default-features = false`, bật `blocking` và `zruntime` | **Unlicense** | Icon, tooltip, menu qua D-Bus, thuần Rust |

Loại, kèm lý do chính (đủ bảng ở mục 3 của `changes/WP-TRAY.md`):

- Tự viết bằng `windows-sys`, hoặc một crate riêng được phép `unsafe`: trái `unsafe_code = "forbid"` và luật một crate.
- Các crate khay khác cho Windows: ít người dùng, bỏ lâu, hoặc bắt phía gọi viết `unsafe`.
- `tray-icon` cho cả Linux: bản mặc định cần GTK 3 trên máy người dùng; bản nền `ksni` kéo `ksni` 0.3, kéo theo một crate có cảnh báo
  RUSTSEC-2026-0371.
- winit làm vòng thông điệp cho khay: mỗi tiến trình chỉ có một vòng lặp winit, nên không dùng chung với `platform::run` được.

**Rủi ro nhận:** `winmsg-executor` là dự án nhỏ, một người giữ. Engine chỉ dùng `block_on`, nằm sau một trait nội bộ, nên thay được mà không
đổi API.

**Rủi ro nhận: crate quá mới.** `Cargo.lock` ghim các bản sau, chỉ được biên dịch trên Linux:

| Crate | Bản | Phát hành (UTC) |
|---|---|---|
| `ksni` | 0.4.0 | 2026-12-24 |
| `zbus`, `zbus_macros` | 6.9.0 | 2026-12-26 |
| `zocket` | 0.2.2 | 2026-12-26 |
| `async-trait` | 0.1.94 | 2026-12-26 |

- Bốn crate sau ra chưa tới một ngày trước khi vào `Cargo.lock`. OSV không có cảnh báo nào cho chúng, nhưng với bản mới như vậy thì điều đó chưa nói lên
  nhiều: lỗi hay mã độc có thể chưa ai phát hiện.
- `zbus_macros` và `async-trait` là macro thủ tục: mã của chúng chạy trên máy biên dịch, không chỉ trong ứng dụng.
- Trước khi công bố bản có cờ `tray`: chạy lại `cargo deny check`, và xem các bản này có bị rút hay có bản vá không.

### QĐ-2 — Ngoại lệ giấy phép: Unlicense, chỉ cho `ksni`

```toml
exceptions = [
    # ...
    { name = "ksni", allow = ["Unlicense"] },
]
```

- Unlicense **không** vào danh sách `allow` chung. Crate khác dùng Unlicense vẫn bị `cargo deny` chặn, như cách làm với BSL-1.0 (ADR 0016 QĐ-9).
- Unlicense đưa mã vào phạm vi công cộng, không bắt ghi công. Đây là cách đọc của người viết, không phải ý kiến pháp lý.
- Repo khác bật cờ `tray` và chạy `cargo deny` thì cần cùng dòng này trong `deny.toml` của mình.
- Đường lùi nếu không nhận: tự viết giao thức trên `zbus` (MIT), khối lượng lớn hơn. Phần Windows không bị ảnh hưởng.

### QĐ-3 — Cờ `tray`, tắt mặc định

- Ba crate trên là `optional`, chỉ bật bằng cờ `tray`, và chỉ có trên nền tảng của mình.
- Cờ tắt thì không có `platform::tray`. Cờ bật thì có trên **mọi** nền tảng, để mã ứng dụng không phải viết `cfg`; nền không hỗ trợ trả `Unsupported`.
- CI biên dịch và test cả hai cách.

### QĐ-4 — API công khai, mức Experimental

```rust
// macon_engine::platform::tray

#[non_exhaustive]
pub struct TrayConfig { pub id: String, pub icon: DecodedImage, pub tooltip: String, pub menu: TrayMenu }
// new(id, icon), with_tooltip(text), with_menu(menu)

pub struct TrayMenu { /* riêng */ }
// new(), item(id, label), check_item(id, label, checked), disabled_item(label), separator()

#[non_exhaustive]
pub enum TrayEvent {
    #[non_exhaustive] Activated { activation_token: Option<String> },
    #[non_exhaustive] MenuItem { id: String, activation_token: Option<String> },
    #[non_exhaustive] AvailabilityChanged { available: bool },
    #[non_exhaustive] Stopped { error: TrayError },
}

pub struct Tray { /* riêng */ }        // Send + Sync; thả ra là gỡ icon
impl Tray {
    pub fn new(config: TrayConfig, on_event: impl FnMut(TrayEvent) + Send + 'static) -> Result<Self, TrayError>;
    pub fn set_tooltip(&self, text: impl Into<String>) -> Result<(), TrayError>;
    pub fn set_icon(&self, icon: DecodedImage) -> Result<(), TrayError>;
    pub fn set_menu(&self, menu: TrayMenu) -> Result<(), TrayError>;
}

#[non_exhaustive]
pub enum TrayError { InvalidConfig(String), Unsupported, Unavailable(String), Closed }
```

- **Hàm gọi lại, không phải biến thể `PlatformEvent`:** khay phải dùng được khi không có vòng lặp cửa sổ. Tiến trình có cửa sổ thì gửi vào kênh rồi gọi
  `Proxy::wake`.
- Hàm gọi lại chạy trên luồng của khay, từng sự kiện một, ngoài hàm xử lý của hệ điều hành, không giữ khoá nào. Gọi `set_*` hay thả `Tray` trong đó là
  hợp lệ. Nó panic thì icon được gỡ và `set_*` trả `Closed`; phần còn lại của tiến trình chạy tiếp. Ứng dụng biên dịch với `panic = "abort"` thì cả tiến
  trình dừng, như mọi panic khác.
- Sai cấu hình trả `InvalidConfig` như nhau trên mọi nền tảng, trước khi tạo luồng. Icon theo luật của `WindowConfig::with_icon`, mã theo luật của
  `WindowConfig::with_app_id`.
- Dấu chọn trong menu do ứng dụng giữ: bấm vào không tự đổi dấu.
- Kiểu của `tray-icon`, `muda`, `winmsg-executor`, `ksni` không lộ ra API; `tools/check_boundaries.py` kiểm.
- `macon_engine::Error`, `Context`, `PlatformEvent` không đổi.

### QĐ-5 — Một luồng, một trạng thái mong muốn

- `Tray::new` tạo một luồng nền sở hữu icon. `set_*` chỉ ghi trạng thái mong muốn rồi đánh thức luồng; đổi nhiều lần liền nhau thì áp giá trị cuối.
- Trên Windows engine tự mở menu. Lời gọi đó chỉ trả về khi menu đóng, nên menu đang mở không bao giờ bị thay.
- Hệ điều hành từ chối một lần cập nhật thì engine dựng lại icon từ trạng thái mới nhất, một lần. Không dựng lại được thì ứng dụng nhận
  `Stopped { error }`, là sự kiện cuối cùng, và `set_*` trả `Closed`.
- **Giới hạn trên Linux:** mất kết nối D-Bus sau khi khay đã chạy thì engine không biết. `ksni` 0.4.0 bỏ qua lỗi gửi (đọc mã), nên icon mất mà `set_*` vẫn trả
  `Ok` và không có `Stopped`. Vì vậy việc dựng lại hầu như chỉ có tác dụng trên Windows.
- Thả `Tray` chờ luồng tối đa 1 giây; thả từ chính luồng khay thì không chờ.

### QĐ-6 — Ngoài phạm vi

- **Ẩn cửa sổ xuống khay trong cùng tiến trình.** Cần lệnh ẩn/hiện cửa sổ mà engine chưa có. Cách dùng hiện nay: tiến trình nền giữ khay, giao diện là
  tiến trình riêng.
- **macOS:** khay phải nằm ở luồng chính, trái với QĐ-5. `Tray::new` trả `Unsupported`, như web, Android và iOS.
- Thông báo nổi, menu con, icon trong menu, icon theo nền sáng/tối, icon nhấp nháy.

---

## 3. Hệ quả

- **Phụ thuộc:** bật cờ thì thêm khoảng 6 crate được biên dịch trên Windows và 22 trên Linux (đếm ở bản thử, `changes/WP-TRAY.md` mục 3.4).
  `Cargo.lock` của engine liệt kê tất cả kể cả khi cờ tắt.
- **Cờ tắt thì ứng dụng dùng engine không biên dịch crate nào trong số này.** Riêng khi test chính engine trên Linux, `zbus` và các crate nó kéo vẫn được biên
  dịch: đó là dev-dependency của `tests/tray_dbus.rs`.
- **GNOME không có khay sẵn.** Ứng dụng nhận `AvailabilityChanged { available: false }` và không được coi khay là đường duy nhất để mở lại giao diện.
- **Hàm nhận sự kiện của `tray-icon` và `muda` là toàn cục của tiến trình.** Ứng dụng tự dùng cùng bản hai crate đó có thể tranh sự kiện với engine;
  rustdoc nói rõ.
- **Windows có thể để lại icon chết** khi tiến trình bị giết, tới khi rê chuột qua.
- API Experimental: có thể đổi ở bản sau.

## 4. Còn mở

| Việc | Ai quyết |
|---|---|
| Duyệt văn bản này, gồm ngoại lệ Unlicense cho `ksni` | Chủ dự án |
| Ai kiểm tay trên Windows và trên Linux (KDE, GNOME). Chưa ai chạy icon trên khay thật, và kết quả có thể buộc sửa ADR này | Chủ dự án |
| Lệnh ẩn/hiện cửa sổ, để làm "ẩn xuống khay" trong một tiến trình | Chủ dự án, issue riêng khi cần |
