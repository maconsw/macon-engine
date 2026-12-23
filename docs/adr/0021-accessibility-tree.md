# ADR 0021 — Cây trợ năng: trình đọc màn hình đọc và điều khiển được ứng dụng Macon

- **Trạng thái: Đề xuất — 2026-12-23.** Chưa ai duyệt. Chưa có mã, chưa thêm phụ thuộc nào.
- **Ngày:** 2026-12-23
- **Issue:** #293 (đích: Production). Điều kiện xong của issue: (1) thiết kế được duyệt để công bố vai trò, tên, focus và hành động trên Windows; (2) widget chuẩn và ô nhập chữ của macon-ui đọc và thao tác được bằng Narrator và NVDA, kiểm tay.
- **Phạm vi:**
  - Hợp đồng cây trợ năng giữa macon-ui và engine, và cách engine nối cây đó với UI Automation (UIA) của Windows.
  - Danh sách gói việc ở cả hai repo.
  - **Ngoài phạm vi:** Linux (AT-SPI), macOS, Android, cầu nối DOM cho web (ADR 0018 QĐ-8 đã để thành ADR riêng); độ tương phản, cỡ chữ, chế độ tương phản cao, giảm chuyển động; nội dung bên trong terminal (`Canvas`).
- **Liên quan:** ADR 0016 (chữ, clipboard), ADR 0017 (định danh node, `UiHost`), ADR 0018 (web), ADR 0009 (UI phụ thuộc engine, một chiều; văn bản không có trong repo này).
- **Mốc mã đã đọc:** engine `cc482810`; macon-ui `93e1995`, riêng danh sách widget lấy theo `origin/main` `9efc612`. AccessKit đọc từ mã nguồn trên crates.io: `accesskit` 0.25.2, `accesskit_consumer` 0.39.3, `accesskit_windows` 0.35.3, `accesskit_winit` 0.34.3.
- **Mọi điều về AccessKit, Narrator và NVDA ở đây là đọc mã, chưa chạy.** Mọi con số ngân sách là đề xuất, chưa đo.

---

## 1. Bối cảnh

### 1.1 Hiện trạng

- Engine vẽ mọi thứ vào một cửa sổ. Với Windows, cửa sổ đó là một ô trống: không nút, không chữ, không focus bên trong. Thanh tiêu đề tự vẽ (`WindowFrame::Custom`) cũng vậy (`docs/SDK.md`).
- Engine chỉ biết `DisplayList`, tức hình và chữ. Nó không biết đâu là nút (ADR 0009). Chỉ macon-ui biết vai trò và focus, nên **cây phải do macon-ui dựng**.
- macon-ui đã có phần lớn dữ liệu cần: `LayoutTree` (vị trí, vùng cắt), chỉ mục input (`InputIndex`: hành vi, vô hiệu, focus được, phạm vi modal), `WidgetState` (focus, hàng hoạt động, soạn thảo).
- Thiếu tên cho thứ không có chữ. `Image` không có chữ thay thế, `Canvas` không có mô tả, nút chỉ có biểu tượng thì `label` là chính ký tự biểu tượng. `StatusBadge::label` có sẵn nhưng chưa ai đọc.

### 1.2 Chỗ gắn trong engine

| Điểm | Mã hiện tại | Ý nghĩa |
|---|---|---|
| Cửa sổ tạo ẩn, hiện sau lần thử khung đầu | `Runner::create_window` (`with_visible(false)`), `reveal_after` | AccessKit **panic** nếu gắn khi cửa sổ đã hiện. Chỗ gắn hợp lệ đã có sẵn: ngay sau `create_window` |
| Cửa sổ sống qua lần mất GPU | `Gfx { window, gpu }`, chỉ bộ vẽ được thay | Bộ nối trợ năng đi theo cửa sổ, không phải gắn lại khi GPU phục hồi |
| Lời gọi từ luồng khác | `Proxy` gộp lời đánh thức bằng bit | Yêu cầu trợ năng có thể tới từ luồng khác: thêm một bit và một hàng đợi có trần, giữ nguyên `EventLoop<()>` |
| Lệnh hoãn | `Commands`, áp sau `App::event` | Cây mới là một lệnh như `draw`: lần gọi cuối thắng |
| API của OS chỉ ở `platform` | `tools/check_boundaries.py` | Bộ nối nằm trong `platform/` |

### 1.3 Những điều đọc được từ mã AccessKit

| # | Phát hiện | Hệ quả cho thiết kế |
|---|---|---|
| F1 | Cây sai hình dạng (id trùng, con không tồn tại, focus không có trong cây) làm `accesskit_consumer` **panic** | Engine phải kiểm cây trước khi giao; ứng dụng sai thì nhận lỗi, không sập |
| F2 | Hàm xử lý `WM_GETOBJECT` mượn `RefCell` của bộ nối; `update_if_active` cũng mượn nó trong lúc chạy hàm dựng cây | Dựng cây xong **trước** khi gọi `update_if_active`; hàm truyền vào không được gọi API cửa sổ |
| F3 | Phát sự kiện (`QueuedEvents::raise`) có thể làm cửa sổ nhận `WM_GETOBJECT` lồng | Không giữ khoá hay mượn nào khi phát |
| F4 | Hàm nhận hành động có thể chạy ở luồng khác | Chỉ xếp hàng rồi đánh thức; không chạm trạng thái UI ở đó |
| F5 | Trên Windows không có tín hiệu "trình đọc đã tắt" (`accesskit_winit` bỏ qua hàm xử lý đó) | Đã bật thì bật tới khi cửa sổ đóng. Chi phí khi bật phải nhỏ |
| F6 | Chưa có `ScrollPattern`, `GridPattern`, `TablePattern`; có `ScrollItem`, `Invoke`, `Toggle`, `Value`, `Text`, `SelectionItem`, `ExpandCollapse`, `PositionInSet`, `SizeOfSet` | Danh sách đọc được "3 trên 200"; bảng chỉ đọc được theo hàng, không điều hướng theo ô |
| F7 | `character_lengths` là `u8` cho mỗi ký tự; ô nhập chữ chỉ có `TextPattern` khi có node `TextRun` | Grapheme dài hơn 255 byte phải được chia; ô nhập phải kèm `TextRun` |
| F8 | Bộ nối Windows không đòi mã `unsafe` ở phía gọi (`SubclassingAdapter::new`, `HWND(..)` đều là lời gọi an toàn) | Giữ được `unsafe_code = "forbid"` |

---

## 2. Quyết định đề xuất

### QĐ-1 — Dùng AccessKit

| Phương án | Kết luận |
|---|---|
| **(A) AccessKit** | **Chọn.** Đã có phần UIA, Rust, giấy phép hợp, không cần `unsafe` ở engine. Cùng một mô hình cây dùng lại được cho Linux và macOS về sau |
| (B) Tự viết provider UIA bằng crate `windows` | Loại: phải viết COM, cần `unsafe` (bị cấm ở workspace), và riêng `TextPattern` đã là việc lớn |
| (C) Chỉ báo bằng giọng đọc hay thông báo của ứng dụng | Loại: không có focus, vai trò hay hành động; không đạt issue |
| (D) Cây điều khiển Win32 ẩn chồng lên cửa sổ | Loại: hai nguồn sự thật cho focus và input |

### QĐ-2 — Phụ thuộc: `accesskit` và `accesskit_windows`, không dùng `accesskit_winit`

`accesskit_winit` trên Windows chỉ lấy `HWND` rồi gọi `SubclassingAdapter`, chừng vài chục dòng. Engine tự làm phần đó trong `platform/`.

| | Gắn thẳng `accesskit_windows` (**chọn**) | Qua `accesskit_winit` |
|---|---|---|
| Crate mới trong `Cargo.lock` | 4: `accesskit`, `accesskit_consumer`, `accesskit_windows`, `uuid` | Thêm chính nó và phần macOS, iOS; bật Linux thì thêm `accesskit_unix` cùng cây phụ thuộc của nó |
| Giấy phép | `MIT OR Apache-2.0` | `accesskit_winit` **chỉ Apache-2.0** |
| Ràng buộc bản `winit` | Không | Có (`winit` 0.30.5 trở lên) |

- Số 4 suy từ manifest và `Cargo.lock` hiện tại (`windows` 0.62.2, `windows-core`, `hashbrown` 0.17.2, `static_assertions` đã có). Chưa chạy `cargo tree`. `windows` sẽ bật thêm tính năng, nên thời gian biên dịch tăng: chưa đo.
- Đặt dưới `[target.'cfg(windows)'.dependencies]`. Nền khác không kéo gì.
- AccessKit đổi bản `0.x` phá API nhiều lần trong năm (0.24 ngày 2026-06-12, 0.25 ngày 2026-08-29). Vì vậy kiểu của nó không được lộ ra API công khai (QĐ-4).

### QĐ-3 — Giấy phép

- `deny.toml` đã cho phép `MIT`, `Apache-2.0` và `BSD-3-Clause`. Không cần ngoại lệ mới theo manifest; `cargo deny` chưa chạy.
- **Điều `cargo deny` có thể không thấy:** `accesskit` và `accesskit_consumer` có phần lấy từ Chromium, ghi trong đầu tệp là theo giấy phép kiểu BSD ở tệp `LICENSE.chromium`. Manifest không khai điều này, và gói `.crate` đã tải không kèm tệp giấy phép nào.
- Giấy phép BSD 3 điều khoản đòi giữ dòng bản quyền khi phát hành bản nhị phân. Vì vậy WP thêm phụ thuộc phải lấy nguyên văn `LICENSE.chromium` từ kho AccessKit, thêm mục ghi công, và nói cho người dùng SDK biết ứng dụng của họ cũng phải kèm. Đây là cách đọc của người viết, không phải ý kiến pháp lý.

### QĐ-4 — Ranh giới

```text
macon-ui   dựng AccessTree từ cây widget      ← biết vai trò, tên, focus
   │  Context::set_accessibility_tree         ▲  PlatformEvent::AccessibilityAction
   ▼                                          │
engine     module `accessibility` (dữ liệu thuần, không OS) + kiểm hợp lệ + so khác
   ▼                                          │
engine     platform/accessibility: đổi sang AccessKit, gắn vào cửa sổ (chỉ Windows)
```

- Engine **không** suy ra vai trò từ `DisplayList` và không biết widget nào. Nó chỉ chuyển một cây mà ứng dụng đưa.
- Module mới `accessibility` là dữ liệu thuần như `resource`: `runtime`, `headless` và `platform` đều dùng được, không thêm vòng phụ thuộc.
- Kiểu của `accesskit` không lộ ở API công khai, cùng lý do với `wgpu` và `winit`. WP A1 thêm `accesskit` vào luật của `check_boundaries.py` (chỉ `platform/` được dùng, không ở chữ ký công khai).
- Ứng dụng dùng engine mà không dùng macon-ui vẫn tự đưa cây được.

### QĐ-5 — Bật theo nhu cầu

1. Engine luôn gắn bộ nối lúc tạo cửa sổ. Chưa ai hỏi thì không có cây, `Context::accessibility_active()` là `false`, macon-ui không dựng gì.
2. Có trình đọc hỏi (`WM_GETOBJECT`): bộ nối dùng cây giữ chỗ. Engine đánh thức vòng lặp và phát `PlatformEvent::AccessibilityRequested` **một lần**.
3. macon-ui dựng cây từ lần layout đã chốt gần nhất và gọi `set_accessibility_tree`. Chưa có layout thì đưa cây ngay sau khung đầu.
4. Từ đó, macon-ui gửi lại cây khi widget, layout, focus hay soạn thảo đổi. Không đổi thì không gửi.

AccessKit yêu cầu cây thật tới không muộn hơn lần làm tươi màn hình kế tiếp. Khi cửa sổ thu nhỏ hoặc GPU đang mất, engine không phát `RedrawRequested`; vì vậy việc gửi cây **không được phụ thuộc vào việc vẽ**.

Đây là hành vi mặc định, không có công tắc cho ứng dụng (Q3).

### QĐ-6 — Cây gửi trọn, engine tự so khác

- macon-ui gửi **toàn bộ** cây mỗi lần đổi. Engine so với cây trước và chỉ giao node đã đổi cho AccessKit.
- Lý do: giống `DisplayList` (ADR 0017 QĐ-7), không có trạng thái lệch giữa hai bên. Giao thức vá từng node để sau, khi số đo đòi.
- **Kiểm hợp lệ trước khi giao** (F1): gốc tồn tại, id không trùng, mọi con tồn tại và có đúng một cha, không vòng, không node mồ côi, focus có trong cây, số hữu hạn, không quá trần. Sai thì trả `Err`, cây cũ giữ nguyên, không panic.
- Toạ độ là dp như mọi API của engine. Engine đặt phép phóng ở node gốc, nên đổi DPI chỉ đổi một node.

### QĐ-7 — Định danh

- `AccessNodeId(u64)` do macon-ui cấp từ một bộ đếm tăng dần, giữ trong bảng `(WidgetId, phần) → id`. Bảng chỉ tồn tại khi trợ năng đang bật.
- "Phần" dành cho vùng con không phải `Element`: từng tab, nút đóng tab, từng đoạn chữ.
- Id không dùng lại trong một đời cửa sổ. Widget bị gỡ rồi dựng lại là id mới. Nhờ vậy hành động tới muộn không trúng nhầm widget khác.
- Không dùng `widget_hash` (băm 64 bit): trùng băm là cây sai.

### QĐ-8 — Ánh xạ widget

| Widget | Vai trò | Tên | Trạng thái, hành động |
|---|---|---|---|
| `Label` | Nhãn | chữ | — |
| `Button` | Nút | `label`, hoặc tên ứng dụng đặt | Nhấn; vô hiệu |
| `Checkbox` | Ô đánh dấu | nhãn | Bật, tắt, lẫn; nhấn |
| `TabBar` | Danh sách tab, mỗi tab một node | nhãn tab cộng `StatusBadge::label` | Đang chọn, thứ mấy trên tổng; nhấn. Nút đóng là nút con |
| `List`, `VirtualList` | Danh sách và mục | chữ chính, phụ, huy hiệu, chữ cuối | Đang chọn, thứ mấy trên tổng; nhấn, cuộn tới. Tiêu đề nhóm: mở/thu |
| `Table` | Bảng, đọc theo hàng (F6) | các ô của hàng, kèm tên cột | Như danh sách |
| `Modal` | Hộp thoại, modal | tên ứng dụng đặt | Phần bên dưới không có trong cây khi modal mở |
| `TextInput`, `TextArea` | Ô nhập một dòng, nhiều dòng | tên ứng dụng đặt; `placeholder` là gợi ý, không thay tên | Giá trị, con trỏ, vùng chọn (QĐ-10) |
| `ScrollView` | Vùng cuộn | — | Con ngoài vùng nhìn vẫn có trong cây; cuộn tới |
| `Split` | Thanh chia | tên ứng dụng đặt | Giá trị, tăng, giảm |
| `Dock` | Nhóm các tab | tên tab | Như `TabBar` |
| `Image` | Ảnh | chữ thay thế; không có thì bỏ khỏi cây | — |
| `Canvas` | Canvas | tên ứng dụng đặt | Chỉ tên và focus |
| `Panel`, `Row`, `Column`, `Stack` | Không có node, con nối thẳng lên cha | — | — |

- **Focus:** danh sách đang focus thì báo focus ở **hàng hoạt động** (`active_item`), không phải ở danh sách. Trình đọc nhờ đó đọc từng hàng khi bấm mũi tên. Focus nằm ở widget không có node thì báo ở gốc.
- **Danh sách ảo:** chỉ các hàng đã dựng có node, kèm tổng số và thứ tự. Không dựng hàng ngoài khung chỉ để đọc.
- **Nút thanh tiêu đề tự vẽ** là `Button` thường. Ứng dụng phải đặt tên ("Đóng", "Thu nhỏ") vì nhãn chỉ là biểu tượng.
- Bảng này là một `match` đầy đủ trên `ElementKind`, như `classify` của ADR 0017 QĐ-2. Thêm widget mà quên trợ năng thì không biên dịch được.

### QĐ-9 — Hành động đi cùng đường với input

- Trình đọc yêu cầu, engine xếp hàng, vòng lặp phát `PlatformEvent::AccessibilityAction`. macon-ui đưa nó vào **cùng hàm xử lý** với chuột và bàn phím. Không có đường thứ hai làm đổi trạng thái ứng dụng.
- **Kiểm lại lúc nhận**, vì UI có thể đã đổi: node còn tồn tại, không vô hiệu, nằm trong modal trên cùng, hành động có trong danh sách node đã công bố. Không đạt thì bỏ và đếm.
- Hàng đợi tối đa 64 yêu cầu. Đầy thì bỏ yêu cầu mới và đếm.
- Hành động V1: nhấn, focus, cuộn tới, tăng, giảm, mở/thu, đặt giá trị, đặt vùng chọn, thay vùng chọn.
- Chữ do trình đọc đặt qua cùng bộ lọc và giới hạn (`max_len`, `max_bytes`) như chữ dán.
- Hành động trợ năng **không** tính là cử chỉ cho phép đọc clipboard (ADR 0016). Nút "Dán" bấm bằng trình đọc vì vậy nhận `NotAllowed`: giới hạn đã biết của V1.

### QĐ-10 — Ô nhập chữ

- Mỗi dòng nhìn thấy là một `TextRun`: chữ, độ dài từng ký tự, vị trí, độ rộng, đầu từ. Vị trí lấy từ bảng điểm dừng con trỏ mà macon-ui đã có (`CaretMetrics`), không dàn chữ lần nữa.
- "Ký tự" là grapheme, khớp cách con trỏ di chuyển. Grapheme dài hơn 255 byte được chia ở ranh giới `char` (F7).
- Ranh giới từ phải trùng với Ctrl+mũi tên của macon-ui, nếu không trình đọc đọc sai từ.
- **Đang gõ dở (IME preedit):** giữ nguyên giá trị đã chốt trong cây tới khi chốt chữ. Bộ gõ sửa chữ bằng phím xoá, không qua IME, thì mỗi lần sửa là một lần đổi giá trị thường. Trình đọc đọc tiếng Việt khi gõ ra sao là **chưa biết**, phải kiểm tay.
- `TextArea` lớn: V1 gửi mọi dòng tới trần ở mục 4. Vượt trần thì chỉ gửi đoạn quanh con trỏ; A4 phải đo và chốt cách này.

### QĐ-11 — Riêng tư

- Mọi chương trình cùng phiên đăng nhập có quyền dùng UIA đều đọc được cây, gồm cả chữ trong ô nhập. Đây là bản chất của trợ năng, và phải ghi trong `docs/SDK.md`.
- `Debug` của cây và của sự kiện không in tên, giá trị hay chữ, như clipboard hiện nay. Lỗi cũng không mang chúng.
- macon-ui chưa có ô mật khẩu. Khi có, node của nó không được mang giá trị.

### QĐ-12 — Kiểm chứng

| Lớp | Cách kiểm | Ở đâu |
|---|---|---|
| Kiểm hợp lệ và so khác | Test đơn vị; fuzz có seed: áp các phần khác nhau phải ra đúng cây gửi trọn | CI, mọi nền |
| Cây của từng widget | Ảnh chụp cây dạng chữ trong test của macon-ui, không cần GPU hay cửa sổ | CI |
| Hành động | `InputScript` đưa `AccessibilityAction` vào ứng dụng headless | CI |
| UIA thật | Kịch bản PowerShell dùng `System.Windows.Automation` đọc cây của một ví dụ và bấm một nút. Không cần `unsafe` trong repo | Máy Windows có màn hình. Chạy được trên CI hay không: chưa kiểm |
| Narrator và NVDA | Kiểm tay theo bảng trong WP A6 | Máy thật, do người làm |

Test tự động đạt **không** thay được kiểm tay. Issue chỉ đóng khi bảng kiểm tay có kết quả thật.

---

## 3. API công khai đề xuất — **CHƯA DUYỆT**

Mọi mục đều mới và là cộng thêm. Opus duyệt hình dạng trước WP A1.

```rust
// macon_engine::accessibility (module mới, dữ liệu thuần)
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct AccessNodeId(pub u64);

#[non_exhaustive]
pub enum AccessRole {
    Window, Label, Button, CheckBox, TabList, Tab, List, ListItem, Table, Row, Dialog,
    TextInput, MultilineTextInput, TextRun, ScrollView, Splitter, Image, Canvas, Group,
}

/// Dựng bằng `new(role)` và `with_*`: tên, mô tả, giá trị, khung (dp), con, trạng thái, hành động, chữ.
/// `Debug` không in nội dung.
pub struct AccessNode { /* riêng tư */ }

/// `new(root, focus)`, rồi `push(id, node)`.
pub struct AccessTree { /* riêng tư */ }

#[non_exhaustive]
pub enum AccessAction {
    Press, Focus, ScrollIntoView, Increment, Decrement, Expand, Collapse,
    SetValue(String), ReplaceSelection(String), SetSelection { /* chốt ở A4 */ },
}

// Context
pub fn accessibility_active(&self) -> bool;
/// Lệnh hoãn, lần gọi cuối thắng. Chưa bật thì bỏ qua và trả `Ok`.
pub fn set_accessibility_tree(&mut self, tree: AccessTree) -> Result<(), Error>;

// PlatformEvent (đã `#[non_exhaustive]`)
AccessibilityRequested,
AccessibilityAction { target: AccessNodeId, action: AccessAction },

// Error (đã `#[non_exhaustive]`)
InvalidAccessibilityTree(String),   // nêu loại lỗi và id, không nêu nội dung
```

macon-ui:

```rust
impl<Msg> Element<Msg> {
    pub fn accessible_name(self, name: impl Into<String>) -> Self;
    pub fn accessible_description(self, text: impl Into<String>) -> Self;
}
// UiHost: hai phương thức mới, CÓ cài đặt mặc định (ADR 0017 H7)
fn accessibility_active(&self) -> bool { false }
fn set_accessibility_tree(&mut self, tree: AccessTree) -> Result<(), Error> { Ok(()) }
```

- `ElementKind` không đổi. Tên đặt bằng `accessible_name` thắng tên suy ra từ widget.
- Theo ADR 0018 QĐ-13, các API này thuộc nhóm đồng bộ. Trên web, `accessibility_active()` luôn `false` cho tới khi có cầu nối DOM.
- Nền chưa hỗ trợ cũng vậy: không lỗi, chỉ không bật.

## 4. Ngân sách đề xuất — **chưa đo**

| Mục | Trần đề xuất | Đo ở |
|---|---|---|
| Chưa có trình đọc: việc thêm mỗi khung | 0 node dựng, 0 cấp phát (đếm bằng bộ đếm, chặn merge) | A2, A3 |
| Chưa có trình đọc: thêm vào thời gian mở cửa sổ | 5 ms p95 | A0 |
| Đang bật: dựng, kiểm và so khác 1.000 node | 2 ms p95 trên luồng vòng lặp | A3 |
| Đang bật nhưng UI không đổi | 0 lần gửi cây | A3 |
| Số node mỗi cây | 10.000; vượt thì trả lỗi | A1 |
| Tổng chữ mỗi cây | 1 MiB; vượt thì trả lỗi | A1, A4 |
| Hành động chờ xử lý | 64 | A2 |
| Tăng cỡ bản nhị phân phát hành trên Windows | Chưa đặt trần: A0 đo rồi chủ dự án quyết | A0 |

Cây đang giữ là bộ nhớ CPU của engine. A2 đăng ký nó vào `MemoryLedger` loại `Other` (chỉ ghi nhận, ADR 0017 QĐ-12): không được đuổi cây khi trình đọc đang dùng.

## 5. Gói việc

Cỡ là so sánh giữa các gói với nhau, không phải ước lượng thời gian.

| WP | Repo | Nội dung | Phụ thuộc | Cỡ |
|---|---|---|---|---|
| **A0** Thử | nhánh bỏ đi | Cửa sổ engine thật với ba node (nhãn, nút, ô nhập) nối `accesskit_windows`. Trả lời: Narrator và NVDA có thấy không; gắn vào cửa sổ của `winit` có ổn không, kể cả lúc kéo cửa sổ và mở menu hệ thống; phát sự kiện có gọi lồng vào vòng lặp không; cỡ bản nhị phân; thời gian mở | Q1, Q5 | S |
| **A1** Dữ liệu | engine | Module `accessibility`, kiểm hợp lệ, so khác, luật ranh giới, headless và `InputScript` | duyệt API | M |
| **A2** Windows | engine | Phụ thuộc mới, bộ nối trong `platform/`, hàng đợi hành động, ghi công giấy phép, kịch bản UIA | A0 đạt, A1 | M |
| **A3** Widget | macon-ui | Dựng cây, định danh, tên, focus, hành động cho mọi widget trừ ô nhập chữ, bảng, dock và thanh chia | A1 (kiểm thật cần A2) | L |
| **A4** Ô nhập chữ | macon-ui | `TextInput`, `TextArea`: chữ, con trỏ, vùng chọn, đặt giá trị | A3 | L |
| **A5** Phần còn lại | macon-ui | `Table`, `Dock`, `Split`, tên cho `Canvas` | A3 | M |
| **A6** Kiểm tay và tài liệu | cả hai | Bảng Narrator và NVDA; sửa `docs/SDK.md`, `docs/RELEASE_NOTES.md` | A2–A5 | M |

- **A0 là cổng.** Không đạt thì dừng, sửa ADR này, chưa thêm API công khai nào.
- Bảng kiểm tay của A6, chạy với cả Narrator và NVDA: Tab qua mọi widget; mũi tên trong danh sách và tab; nhấn nút; đổi ô đánh dấu; mở và đóng hộp thoại; gõ, xoá, chọn, đọc từng ký tự và từng từ; gõ tiếng Việt; nút thanh tiêu đề tự vẽ; DPI khác 100 %; bật trình đọc sau khi ứng dụng đã mở; mất GPU rồi phục hồi.
- Mức tối thiểu để đóng #293: A0–A4 và A6. A5 thuộc mức nào là Q4.

## 6. Hệ quả

- Cộng thêm, không phá biên dịch ngoài crate: một module, hai phương thức `Context`, hai biến thể `PlatformEvent`, một biến thể `Error`. Trong crate, mọi `match` đầy đủ trên `PlatformEvent` phải thêm nhánh (vd. `engine_owned_name` ở `headless.rs`).
- Mọi ứng dụng Windows dùng engine có thêm 4 crate và một lớp chặn thông điệp của cửa sổ (window subclassing), kể cả khi không ai dùng trình đọc.
- Người viết ứng dụng có thêm việc: đặt tên cho nút biểu tượng, ô nhập, hộp thoại và ảnh.
- Widget mới từ nay phải khai vai trò và tên.
- macon-ui phải nâng `rev` của engine trước A3.

## 7. Còn mở

**Cần chủ dự án quyết:**

| # | Câu hỏi | Khuyến nghị |
|---|---|---|
| Q1 | Cho thêm `accesskit` và `accesskit_windows` (kéo theo `accesskit_consumer`, `uuid`), chỉ trên Windows? | Có. A0 dùng trên nhánh bỏ đi trước |
| Q2 | Production chỉ cần Windows? Linux và macOS ra ADR hoặc WP sau? | Có, đúng phạm vi của issue |
| Q3 | Luôn có sẵn, không cho ứng dụng tắt? | Có. Có công tắc thì sẽ có ứng dụng bị tắt mà không ai hay |
| Q4 | `Table`, `Dock`, `Split` có chặn Production không? | Không chặn. Ghi vào giới hạn đã biết nếu chưa xong |
| Q5 | Ai kiểm tay Narrator và NVDA, trên máy nào? Có mời được người dùng trình đọc thật không? NVDA phải cài thêm | Cần một người và một máy Windows 11 trước khi mở A0 |
| Q6 | Chấp nhận ghi công phần Chromium (QĐ-3) và yêu cầu người dùng SDK kèm theo? | Có |

**Opus quyết khi duyệt API:** hình dạng mục 3; engine tự so khác (QĐ-6); tên các vai trò và hành động.

**Để sau:** Linux qua `accesskit_unix` (kéo D-Bus và bộ chạy bất đồng bộ, cần xét riêng); macOS; cầu nối DOM; nội dung terminal; vùng đọc tự động (live region) cho thông báo; điều hướng bảng theo ô.

## 8. Chưa kiểm chứng

- Chưa chạy AccessKit với engine. Chưa thử Narrator hay NVDA.
- NVDA có dùng UIA cho cửa sổ do `winit` tạo hay không: chưa biết, A0 trả lời.
- Gắn lớp chặn thông điệp cùng với `winit` và khung tự vẽ: đọc mã thấy cách này được `accesskit_winit` dùng, nhưng chưa thử với vòng lặp của engine.
- Thứ tự huỷ: bộ nối nên bị huỷ trước cửa sổ. Chưa thử trường hợp mở cửa sổ thất bại giữa chừng.
- Toàn bộ số ở mục 4.
- Tìm kiếm trên web không dùng được khi soạn ADR này. Vì vậy chưa đối chiếu danh sách lỗi đã biết của AccessKit với Narrator và NVDA; A0 phải làm việc đó.

## Lịch sử

- 2026-12-23: Đề xuất, soạn trên engine `cc482810` cho issue #293.
